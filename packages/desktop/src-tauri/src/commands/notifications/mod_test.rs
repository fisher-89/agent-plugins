//! notifications 命令轨道的装配面与五命令行为面：扇出顺序（先落库后广播，
//! 渠道 sink 为旁路第三跳）/
//! 订阅四步顺序 / 收件箱读写口径 / 反馈落库的空白校验与不广播。
//!
//! 进程边界用真实 `tauri::test::mock_app()` + 真实 tempdir `WorkspaceStores`；
//! `Channel<Notification>` 用真实 `tauri::ipc::Channel::new` 捕获出线 JSON（不 mock
//! 转发任务）；广播等待取「最终态」轮询，不用固定 sleep 断言。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ::notification::{Notification, NotificationFeedbackInput, NotificationLevel};
use store::{Store, WorkspaceStores};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{App, AppHandle, Manager};

use super::{
    notification_list_with, notification_mark_all_read_with, notification_mark_read_with,
    notification_record_with, notification_subscribe_with, NotificationBus,
};

// ---------------------------------------------------------------------------
// 装置：tempdir 数据根 + mock app 托管两态
// ---------------------------------------------------------------------------

struct Env {
    data_dir: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let data_dir = tempfile::Builder::new()
            .prefix(&format!("notifications-cmd-test-{tag}-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        Self { data_dir }
    }

    /// workspace 维度库实例（跨维度故障注入面：收件箱只在全局库）。
    fn workspace(&self) -> Arc<Store> {
        Arc::new(
            Store::open_workspace(&self.data_dir.path().join("ws.redb"))
                .expect("open_workspace 应成功"),
        )
    }
}

/// 以 MockRuntime 建测用 app 并托管 `Arc<NotificationBus>`（数据根开全局库，
/// 与 `src/main.rs` 同序同构）。
fn app_with(env: &Env) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试数据根失败");
    let global = stores.global_shared();
    app.manage(stores);
    app.manage(Arc::new(NotificationBus::new(global)));
    app
}

/// 以显式 store（可为 workspace 维度）构造 bus 并托管的测用 app（故障注入）。
fn app_with_store(store: Arc<Store>) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    app.manage(Arc::new(NotificationBus::new(store)));
    app
}

fn handle_of(app: &App<tauri::test::MockRuntime>) -> AppHandle<tauri::test::MockRuntime> {
    app.handle().clone()
}

fn bus_of(app: &App<tauri::test::MockRuntime>) -> Arc<NotificationBus> {
    Arc::clone(app.state::<Arc<NotificationBus>>().inner())
}

fn global_store(app: &App<tauri::test::MockRuntime>) -> Arc<Store> {
    app.state::<WorkspaceStores>().global_shared()
}

/// 丢弃型 Channel（发送即弃）。
fn discarding_channel() -> Channel<Notification> {
    Channel::new(|_: InvokeResponseBody| Ok(()))
}

/// 捕获型 Channel：逐条解析出线 JSON（IPC 边界捕获），共享缓冲供断言。
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<Notification>>>);

impl Captured {
    fn new() -> Self {
        Self::default()
    }

    fn channel(&self) -> Channel<Notification> {
        let sink = Arc::clone(&self.0);
        Channel::new(move |body: InvokeResponseBody| {
            if let InvokeResponseBody::Json(text) = body {
                if let Ok(notification) = serde_json::from_str::<Notification>(&text) {
                    sink.lock().expect("捕获锁不可中毒").push(notification);
                }
            }
            Ok(())
        })
    }

    fn items(&self) -> Vec<Notification> {
        self.0.lock().expect("捕获锁不可中毒").clone()
    }

    fn len(&self) -> usize {
        self.0.lock().expect("捕获锁不可中毒").len()
    }
}

/// 轮询至谓词成立（后台转发任务的观测窗口；10s 上限防挂死）。
fn wait_for(what: &str, mut probe: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !probe() {
        assert!(Instant::now() < deadline, "等待{what}超时");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 事件型通知 fixture。
fn event(id: &str, message: &str) -> Notification {
    Notification {
        id: id.to_owned(),
        kind: ::notification::NotificationKind::Event,
        level: NotificationLevel::Warning,
        message: message.to_owned(),
        body: Some("设计相位产出。".to_owned()),
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at: 1_727_000_000_000,
    }
}

/// 反馈入参 fixture。
fn feedback_input(id: &str) -> NotificationFeedbackInput {
    NotificationFeedbackInput {
        id: id.to_owned(),
        level: NotificationLevel::Error,
        message: "保存 agent 配置失败".to_owned(),
        body: None,
    }
}

/// 落库 N 条未读事件（`run:r{n}:finished`）。
fn seed_events(store: &Store, count: usize) {
    for index in 0..count {
        store
            .publish_notification(&event(
                &format!("run:r{index}:finished"),
                &format!("变更「add-feature」已完成全部相位（{index}）"),
            ))
            .expect("落库应成功");
    }
}

// ---------------------------------------------------------------------------
// NotificationBus：装配序（先落库、后广播、再渠道旁路）
// ---------------------------------------------------------------------------

#[test]
fn bus_publish先落库再广播且三sink各恰一次() {
    let env = Env::new("bus-order");
    let app = app_with(&env);
    let captured = Captured::new();

    let initial =
        notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");
    assert_eq!(initial, 0, "空库初值 0");

    // 事件型 Warning 通知：渠道 sink 只转终态（Success / Error）⇒ 本例零入队，
    // 观测面仍只有落库与 in-app 两跳。
    bus_of(&app).publish(&event(
        "run:r1:finished",
        "变更「add-feature」已完成全部相位",
    ));

    wait_for("Channel 收到一条", || captured.len() == 1);
    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert_eq!(page.items.len(), 1, "落库 sink 恰一行");
    assert_eq!(
        captured.items()[0].id,
        "run:r1:finished",
        "in-app sink 恰一条"
    );
}

#[test]
fn bus_publish无订阅者时超容量连续投递零panic且落库全量() {
    let env = Env::new("bus-no-subscriber");
    let app = app_with(&env);
    let bus = bus_of(&app);

    for index in 0..200 {
        bus.publish(&event(
            &format!("run:r{index}:finished"),
            "变更「add-feature」已完成全部相位",
        ));
    }

    let page = notification_list_with(handle_of(&app), 0, 200).expect("列表应成功");
    assert_eq!(page.total, 200, "广播丢增量不落库");
    assert_eq!(page.items.len(), 200);
}

#[test]
fn bus_publish在workspace维度store上零落库但订阅端仍收到() {
    let env = Env::new("bus-workspace");
    let app = app_with_store(env.workspace());
    let bus = bus_of(&app);
    let captured = Captured::new();

    // 故障注入面：workspace 维度库缺收件箱表，落库 sink 必失败、订阅命令的未读
    // 计数也必 Err（同一维度判据）。故本行不经 `notification_subscribe_with`，
    // 直接取 bus 的 receiver + 生产转发任务，只观测 in-app sink 的投递面。
    super::spawn_notification_forward(captured.channel(), bus.subscribe());
    bus.publish(&event(
        "run:r1:finished",
        "变更「add-feature」已完成全部相位",
    ));

    wait_for("一 sink 失败不影响 in-app sink", || {
        captured.len() == 1
    });
    assert_eq!(captured.items()[0].id, "run:r1:finished");
    assert!(
        bus.store().list_notifications(0, 10).is_err(),
        "库面零行（跨维度即 Err，收件箱不可经 workspace 实例观测）"
    );
}

// ---------------------------------------------------------------------------
// NotificationBus::retire_run
// ---------------------------------------------------------------------------

#[test]
fn bus_retire_run只清同run的等待类未读() {
    let env = Env::new("retire");
    let app = app_with(&env);
    let store = global_store(&app);
    for id in [
        "run:r1:confirm:archive",
        "run:r1:ask:tool-A",
        "run:r1:finished",
        "run:r2:confirm:dev-design",
    ] {
        store
            .publish_notification(&event(id, "变更「add-feature」停在等你确认"))
            .expect("落库应成功");
    }
    store
        .publish_notification(&Notification {
            id: "uuid-1".to_owned(),
            kind: ::notification::NotificationKind::Feedback,
            level: NotificationLevel::Error,
            message: "保存失败".to_owned(),
            body: None,
            root: None,
            source_ref: None,
            created_at: 1,
        })
        .expect("落库应成功");

    bus_of(&app).retire_run("r1");

    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        2,
        "只 retire 两条等待类（finished / r2 各剩一条未读）"
    );
}

#[test]
fn bus_retire_run对未知run与空run_id零写入() {
    let env = Env::new("retire-miss");
    let app = app_with(&env);
    let store = global_store(&app);
    seed_events(&store, 3);

    bus_of(&app).retire_run("run-does-not-exist");
    bus_of(&app).retire_run("");

    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        3,
        "miss 即无操作（幂等）"
    );
}

#[test]
fn bus_retire_run在workspace维度store上零上抛() {
    let env = Env::new("retire-workspace");
    let app = app_with_store(env.workspace());

    // 失败降级为一行 eprintln!：不 panic、零上抛
    bus_of(&app).retire_run("r1");
}

// ---------------------------------------------------------------------------
// notification_subscribe_with：四步顺序与初值不丢
// ---------------------------------------------------------------------------

#[test]
fn subscribe返回当前未读且此后增量经通道不丢() {
    let env = Env::new("subscribe-initial");
    let app = app_with(&env);
    seed_events(&global_store(&app), 3);
    let captured = Captured::new();

    let initial =
        notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");
    assert_eq!(initial, 3, "返回当前未读数作徽标初值");

    bus_of(&app).publish(&event(
        "run:r9:ask:tool-Z",
        "变更「add-feature」在等你的回答",
    ));
    wait_for("增量到达", || captured.len() == 1);

    let unread = global_store(&app)
        .unread_notification_count()
        .expect("计数应成功");
    assert_eq!(
        initial as usize + captured.len(),
        unread as usize,
        "初值 + 收到条数 == 真实未读（不丢）"
    );
    assert_eq!(unread, 4);
}

#[test]
fn subscribe两次的初值差等于其间发布条数() {
    let env = Env::new("subscribe-delta");
    let app = app_with(&env);
    seed_events(&global_store(&app), 2);

    let first = notification_subscribe_with(handle_of(&app), discarding_channel())
        .expect("第一次订阅应成功");
    for index in 0..3 {
        bus_of(&app).publish(&event(
            &format!("run:r{index}:ask:A"),
            "变更「add-feature」在等你的回答",
        ));
    }
    let second = notification_subscribe_with(handle_of(&app), discarding_channel())
        .expect("第二次订阅应成功");

    assert_eq!(first, 2);
    assert_eq!(second, first + 3, "对照读数取再次订阅的初值");
}

#[test]
fn subscribe空库返回零且订阅前已落库的通知不补投() {
    let env = Env::new("subscribe-empty");
    let app = app_with(&env);
    let store = global_store(&app);
    let captured = Captured::new();

    let initial =
        notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");
    assert_eq!(initial, 0);

    seed_events(&store, 3);
    assert_eq!(captured.len(), 0, "订阅前已落库的通知不补投（补拉走列表）");
    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert_eq!(page.total, 3, "权威读数在列表");
}

#[test]
fn subscribe超容量滞后后仍不断流() {
    let env = Env::new("subscribe-lag");
    let app = app_with(&env);
    let captured = Captured::new();
    notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");

    let bus = bus_of(&app);
    for index in 0..200 {
        bus.publish(&event(
            &format!("run:r{index}:finished"),
            "变更「add-feature」已完成全部相位",
        ));
    }
    wait_for("滞后后仍收到至少一条", || captured.len() >= 1);

    bus.publish(&event(
        "run:r-last:finished",
        "变更「add-feature」已完成全部相位",
    ));
    wait_for("滞后不断流（后续仍收到）", || {
        captured
            .items()
            .iter()
            .any(|notification| notification.id == "run:r-last:finished")
    });
}

#[test]
fn subscribe在workspace维度store上返回err不建半成品订阅() {
    let env = Env::new("subscribe-workspace");
    let app = app_with_store(env.workspace());
    let captured = Captured::new();

    let outcome = notification_subscribe_with(handle_of(&app), captured.channel());

    let error = outcome.expect_err("计数读取失败应整体 Err");
    assert!(!error.is_empty(), "错误映射为 String（单点 .to_string()）");
    assert_eq!(captured.len(), 0, "不返回半成品订阅");
}

// ---------------------------------------------------------------------------
// notification_list_with
// ---------------------------------------------------------------------------

#[test]
fn list逐值透传且只含event() {
    let env = Env::new("list");
    let app = app_with(&env);
    let store = global_store(&app);
    seed_events(&store, 3);
    store
        .publish_notification(&Notification {
            id: "uuid-1".to_owned(),
            kind: ::notification::NotificationKind::Feedback,
            level: NotificationLevel::Error,
            message: "保存失败".to_owned(),
            body: None,
            root: None,
            source_ref: None,
            created_at: 9,
        })
        .expect("落库应成功");

    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert_eq!(page.items.len(), 3, "反馈不进列表");
    assert_eq!(page.total, 3, "total = Event 全量");
    assert!(
        page.items
            .iter()
            .all(|notification| notification.kind == ::notification::NotificationKind::Event),
        "只 kind = Event"
    );

    let narrowed = notification_list_with(handle_of(&app), 1, 1).expect("分页应成功");
    assert_eq!(narrowed.items.len(), 1, "limit 透传");
    assert_eq!(narrowed.total, 3, "total 不受页界影响");
}

#[test]
fn list对limit上界钳位与越界offset返回空页() {
    let env = Env::new("list-bounds");
    let app = app_with(&env);
    seed_events(&global_store(&app), 205);

    let clamped = notification_list_with(handle_of(&app), 0, 500).expect("列表应成功");
    assert_eq!(clamped.items.len(), 200, "IPC 滥用兜底：钳位 200");
    assert_eq!(clamped.total, 205);

    let beyond = notification_list_with(handle_of(&app), u32::MAX, 10).expect("列表应成功");
    assert!(beyond.items.is_empty(), "越界 offset 返回空页");
    assert_eq!(beyond.total, 205, "total 不变");
}

#[test]
fn list在workspace维度store上返回err() {
    let env = Env::new("list-workspace");
    let app = app_with_store(env.workspace());

    let outcome = notification_list_with(handle_of(&app), 0, 10);
    assert!(outcome.is_err(), "跨维度读应 Err");
}

// ---------------------------------------------------------------------------
// notification_mark_read_with
// ---------------------------------------------------------------------------

#[test]
fn mark_read返回剩余未读且幂等() {
    let env = Env::new("mark-read");
    let app = app_with(&env);
    seed_events(&global_store(&app), 3);
    let ids = vec!["run:r0:finished".to_owned()];

    let remaining =
        notification_mark_read_with(handle_of(&app), ids.clone()).expect("置已读应成功");
    assert_eq!(remaining, 2);

    let again = notification_mark_read_with(handle_of(&app), ids).expect("置已读应成功");
    assert_eq!(again, 2, "重复标记幂等");
}

#[test]
fn mark_read对空集合与未知id与反馈id零变化() {
    let env = Env::new("mark-read-edges");
    let app = app_with(&env);
    let store = global_store(&app);
    seed_events(&store, 2);
    store
        .publish_notification(&Notification {
            id: "uuid-1".to_owned(),
            kind: ::notification::NotificationKind::Feedback,
            level: NotificationLevel::Error,
            message: "保存失败".to_owned(),
            body: None,
            root: None,
            source_ref: None,
            created_at: 9,
        })
        .expect("落库应成功");

    assert_eq!(
        notification_mark_read_with(handle_of(&app), Vec::new()).expect("空集合应成功"),
        2,
        "空 ids 零变化、返回当前未读"
    );
    assert_eq!(
        notification_mark_read_with(handle_of(&app), vec!["run:missing".to_owned()])
            .expect("未知 id 应成功"),
        2,
        "未知 id 忽略"
    );
    assert_eq!(
        notification_mark_read_with(handle_of(&app), vec!["uuid-1".to_owned()])
            .expect("反馈 id 应成功"),
        2,
        "反馈行不计未读、标记亦不改未读"
    );
}

#[test]
fn mark_read在workspace维度store上返回err() {
    let env = Env::new("mark-read-workspace");
    let app = app_with_store(env.workspace());

    assert!(
        notification_mark_read_with(handle_of(&app), vec!["run:r0:finished".to_owned()]).is_err(),
        "跨维度写应 Err"
    );
}

// ---------------------------------------------------------------------------
// notification_mark_all_read_with
// ---------------------------------------------------------------------------

#[test]
fn mark_all_read返回零且含未加载页() {
    let env = Env::new("mark-all");
    let app = app_with(&env);
    seed_events(&global_store(&app), 12);

    assert_eq!(
        notification_mark_all_read_with(handle_of(&app)).expect("全部已读应成功"),
        0,
        "返回剩余未读（恒 0）"
    );

    let page = notification_list_with(handle_of(&app), 0, 5).expect("列表应成功");
    assert_eq!(page.items.len(), 5, "首屏一页");
    // 未加载页同样置已读：未读口径不再剩行
    assert_eq!(
        notification_mark_all_read_with(handle_of(&app)).expect("全部已读应成功"),
        0,
        "幂等（已读行不重复改写）"
    );
}

#[test]
fn mark_all_read对空库与反馈行零影响() {
    let env = Env::new("mark-all-empty");
    let app = app_with(&env);

    assert_eq!(
        notification_mark_all_read_with(handle_of(&app)).expect("空库应成功"),
        0
    );

    let store = global_store(&app);
    store
        .publish_notification(&Notification {
            id: "uuid-1".to_owned(),
            kind: ::notification::NotificationKind::Feedback,
            level: NotificationLevel::Error,
            message: "保存失败".to_owned(),
            body: None,
            root: None,
            source_ref: None,
            created_at: 9,
        })
        .expect("落库应成功");
    assert_eq!(
        notification_mark_all_read_with(handle_of(&app)).expect("仅反馈行应成功"),
        0
    );
    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert!(page.items.is_empty(), "列表与未读数均不变");
}

#[test]
fn mark_all_read在workspace维度store上返回err() {
    let env = Env::new("mark-all-workspace");
    let app = app_with_store(env.workspace());

    assert!(notification_mark_all_read_with(handle_of(&app)).is_err());
}

// ---------------------------------------------------------------------------
// notification_record_with：反馈落库（不广播）
// ---------------------------------------------------------------------------

#[test]
fn record落库为反馈且不入列表不计未读不广播() {
    let env = Env::new("record");
    let app = app_with(&env);
    let captured = Captured::new();
    notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");

    notification_record_with(handle_of(&app), feedback_input("uuid-1")).expect("落库应成功");

    let store = global_store(&app);
    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        0,
        "反馈不计未读"
    );
    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert!(page.items.is_empty(), "反馈不进列表");

    // 反馈不入 Hub：直接核库中行的域语义（落库命令直写 store、不广播）
    let records = store.scan("notification", 0, 10).expect("扫描应成功");
    assert_eq!(records.records.len(), 1, "库中恰一行");
    let row = &records.records[0].value;
    assert_eq!(row["kind"], serde_json::json!("feedback"));
    assert_eq!(row["id"], serde_json::json!("uuid-1"));
    assert_eq!(row["message"], serde_json::json!("保存 agent 配置失败"));
    assert_eq!(row["body"], serde_json::Value::Null);
    assert_eq!(row["root"], serde_json::Value::Null);
    assert_eq!(row["sourceRef"], serde_json::Value::Null);
    assert!(
        row["createdAt"].as_i64().unwrap_or(0) > 0,
        "服务端补 created_at"
    );
    assert_eq!(captured.len(), 0, "不广播");
}

#[test]
fn record的body三形态与超长字段落库保真() {
    let env = Env::new("record-body");
    let app = app_with(&env);
    let store = global_store(&app);
    let long = "文".repeat(1200);
    let cases: Vec<(Option<String>, serde_json::Value)> = vec![
        (None, serde_json::Value::Null),
        (Some(String::new()), serde_json::json!("")),
        (Some(long.clone()), serde_json::json!(long)),
    ];

    for (index, (body, expected)) in cases.into_iter().enumerate() {
        let id = format!("uuid-{index}");
        notification_record_with(
            handle_of(&app),
            NotificationFeedbackInput {
                id: id.clone(),
                level: NotificationLevel::Info,
                message: "写契约文件完成".to_owned(),
                body,
            },
        )
        .expect("落库应成功");

        let records = store.scan("notification", 0, 10).expect("扫描应成功");
        let row = records
            .records
            .iter()
            .find(|record| record.value["id"] == serde_json::json!(id))
            .unwrap_or_else(|| panic!("库中缺 {id} 行"));
        assert_eq!(row.value["body"], expected, "空串不折成 null（{id}）");
    }
}

#[test]
fn record对空白id与空白message显式err且零行写入() {
    let env = Env::new("record-blank");
    let app = app_with(&env);
    let store = global_store(&app);

    for (id, message) in [
        (String::new(), "文案".to_owned()),
        ("  ".to_owned(), "文案".to_owned()),
        ("\n".to_owned(), "文案".to_owned()),
        ("uuid-1".to_owned(), String::new()),
        ("uuid-1".to_owned(), "   ".to_owned()),
    ] {
        let outcome = notification_record_with(
            handle_of(&app),
            NotificationFeedbackInput {
                id: id.clone(),
                level: NotificationLevel::Error,
                message,
                body: None,
            },
        );
        assert!(outcome.is_err(), "空白入参应显式 Err（id={id:?}）");
    }

    let records = store.scan("notification", 0, 10).expect("扫描应成功");
    assert_eq!(records.total, 0, "空白入参不进入库链路");
}

#[test]
fn record在workspace维度store上返回err() {
    let env = Env::new("record-workspace");
    let app = app_with_store(env.workspace());

    assert!(
        notification_record_with(handle_of(&app), feedback_input("uuid-1")).is_err(),
        "store 失败上抛为命令错误"
    );
}

#[test]
fn record与list与count共用同一过滤口径() {
    let env = Env::new("record-filter");
    let app = app_with(&env);
    seed_events(&global_store(&app), 3);
    notification_record_with(handle_of(&app), feedback_input("uuid-1")).expect("落库应成功");
    notification_record_with(handle_of(&app), feedback_input("uuid-2")).expect("落库应成功");

    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert_eq!(page.items.len(), 3, "列表只 3 条事件");
    assert_eq!(page.total, 3);

    assert_eq!(
        notification_mark_all_read_with(handle_of(&app)).expect("全部已读应成功"),
        0
    );
    let records = global_store(&app)
        .scan("notification", 0, 10)
        .expect("扫描应成功");
    assert_eq!(records.total, 5, "两行反馈仍在库（不受置已读影响）");
    let unread_feedback: Vec<&serde_json::Value> = records
        .records
        .iter()
        .map(|record| &record.value)
        .filter(|value| value["kind"] == serde_json::json!("feedback"))
        .collect();
    assert_eq!(unread_feedback.len(), 2);
    for value in unread_feedback {
        assert_eq!(value["readAt"], serde_json::Value::Null, "反馈行读状态不变");
    }
}

// ---------------------------------------------------------------------------
// NotificationBridge：core 的 `RunNotifier` 出口实现（落库 + 广播 + 终态清理
// 三面各一行转发——接住 core 与 store 之间的最后一跳）
// ---------------------------------------------------------------------------

use orchestration::control::notify::{NotifyContext, RunNotifier};

use super::NotificationBridge;

/// 库内通知行原始 JSON（`readAt` 只在记录面可见——列表载荷不带读状态）。
fn notification_rows(store: &Store) -> Vec<serde_json::Value> {
    store
        .scan("notification", 0, 200)
        .expect("扫描应成功")
        .records
        .into_iter()
        .map(|record| record.value)
        .collect()
}

/// 指定主键的通知行原始 JSON。
fn notification_row(store: &Store, id: &str) -> serde_json::Value {
    notification_rows(store)
        .into_iter()
        .find(|value| value["id"] == serde_json::json!(id))
        .unwrap_or_else(|| panic!("库中缺通知行 {id}"))
}

/// bridge 的 run 级上下文 fixture（五值由发起侧装配）。
fn context(run_id: &str) -> NotifyContext {
    NotifyContext {
        root: "/ws/alpha".to_owned(),
        change_id: "add-feature".to_owned(),
        change_name: "新增特性".to_owned(),
        run_id: run_id.to_owned(),
        workflow_type: "requirement".to_owned(),
    }
}

/// 正向：真实 bus（tempdir 全局库）构造 bridge → `deliver(event)` → 库恰一行
/// （字段逐项一致）+ 已订阅 Channel 恰收一条（`deliver` → `bus.publish` → Hub
/// 两 sink 的接线闭环；渠道 sink 为旁路、Warning 不入队）。
#[test]
fn bridge_deliver落库并入广播各一次() {
    let env = Env::new("bridge-deliver");
    let app = app_with(&env);
    let captured = Captured::new();
    notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");

    let bridge = NotificationBridge::new(context("run-b1"), bus_of(&app));
    let notification = event("run:run-b1:finished", "变更「新增特性」已完成全部相位");
    bridge.deliver(&notification);

    let page = global_store(&app)
        .list_notifications(0, 10)
        .expect("列表应成功");
    assert_eq!(page.total, 1, "库恰一行");
    let row = &page.items[0];
    assert_eq!(row, &notification, "字段与载荷逐项一致");

    wait_for("广播抵达订阅端", || captured.len() == 1);
    assert_eq!(
        captured.items()[0],
        notification,
        "Channel 恰收一条同源通知"
    );
}

/// 边界：同一 bridge 连续 `deliver` 同主键两条（`message` 不同）→ 库仍一行、
/// `message` 取后者、`read_at` 保持（幂等归 store，bridge 零状态、不去重）。
#[test]
fn bridge_deliver同主键二次仍一行且读状态保持() {
    let env = Env::new("bridge-idempotent");
    let app = app_with(&env);
    let bridge = NotificationBridge::new(context("run-b2"), bus_of(&app));

    let first = event("run:run-b2:confirm:archive", "第一次文案");
    bridge.deliver(&first);
    global_store(&app)
        .mark_notifications_read(std::slice::from_ref(&first.id))
        .expect("置已读应成功");
    let read_at = notification_row(&global_store(&app), &first.id)["readAt"].clone();
    assert!(!read_at.is_null(), "首条置已读后 readAt 在场");

    let mut second = first.clone();
    second.message = "第二次文案".to_owned();
    bridge.deliver(&second);

    let page = global_store(&app)
        .list_notifications(0, 10)
        .expect("列表应成功");
    assert_eq!(page.total, 1, "同主键仍一行");
    assert_eq!(page.items[0].message, "第二次文案", "message 取后者");
    assert_eq!(
        notification_row(&global_store(&app), &first.id)["readAt"],
        read_at,
        "读状态保持（不复活已读）"
    );
}

/// 异常：bridge 持 workspace 维度 store 的 bus → `deliver` 不 panic、零上抛、
/// 全局库零行，订阅端仍收到该条（一 sink 失败不影响 in-app sink）。
#[test]
fn bridge_deliver库不可用时零上抛且广播照常() {
    let env = Env::new("bridge-unavailable");
    let app = app_with_store(env.workspace());
    let captured = Captured::new();
    // 计数读取在 workspace 维度库上必失败（订阅命令整体 Err），故直接取
    // broadcast 端起转发——本用例只观察 in-app sink 那一跳
    let bus = bus_of(&app);
    super::spawn_notification_forward(captured.channel(), bus.subscribe());
    let bridge = NotificationBridge::new(context("run-b3"), Arc::clone(&bus));

    bridge.deliver(&event("run:run-b3:finished", "故障注入下仍应广播"));

    wait_for("广播抵达订阅端", || captured.len() == 1);
    assert_eq!(
        captured.items()[0].id,
        "run:run-b3:finished",
        "落库 sink 失败不影响 in-app sink"
    );
}

/// 正向：`retire()` 的 `run_id` 取自 `context()`——预置同 run 两条等待类未读 +
/// 他 run 一条 → 同 run 转已读、他 run 不变。
#[test]
fn bridge_retire只清同run等待类未读() {
    let env = Env::new("bridge-retire");
    let app = app_with(&env);
    let store = global_store(&app);
    for id in [
        "run:run-b4:confirm:archive",
        "run:run-b4:ask:tool-A",
        "run:run-other:confirm:archive",
    ] {
        store
            .publish_notification(&event(id, "等待中"))
            .expect("落库应成功");
    }
    assert_eq!(store.unread_notification_count().expect("计数应成功"), 3);

    let bridge = NotificationBridge::new(context("run-b4"), bus_of(&app));
    bridge.retire();

    let read_of = |id: &str| !notification_row(&store, id)["readAt"].is_null();
    assert!(read_of("run:run-b4:confirm:archive"), "同 run 停等转已读");
    assert!(read_of("run:run-b4:ask:tool-A"), "同 run ask 转已读");
    assert!(!read_of("run:run-other:confirm:archive"), "他 run 不受影响");
}

/// 边界：未知 run 与空 `run_id` → 零写入零 panic（R-14：miss 即无操作）。
#[test]
fn bridge_retire未知run与空run_id零写入() {
    let env = Env::new("bridge-retire-miss");
    let app = app_with(&env);
    let store = global_store(&app);
    store
        .publish_notification(&event("run:run-b5:confirm:archive", "等待中"))
        .expect("落库应成功");

    for run_id in ["run-unknown", ""] {
        NotificationBridge::new(context(run_id), bus_of(&app)).retire();
    }

    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        1,
        "零写入（未读数不变）"
    );
}

/// 正向：`context()` 返回构造时的五字段逐字相等，且不随 `deliver` / `retire`
/// 变化（自持一份）。
#[test]
fn bridge_context五字段自持不随转发变化() {
    let env = Env::new("bridge-context");
    let app = app_with(&env);
    let expected = context("run-b6");
    let bridge = NotificationBridge::new(expected.clone(), bus_of(&app));

    assert_eq!(bridge.context(), &expected, "构造值逐字相等");

    bridge.deliver(&event("run:run-b6:finished", "文案"));
    bridge.retire();

    assert_eq!(bridge.context(), &expected, "转发后不变（自持单份）");
}

/// 异常（结构锚）：`mod.rs` 内 `RunUpdate::` 零命中（壳层零按变体过滤，白名单
/// 只在 `notify::project`）；`fn retire_run(` / `fn retire(` / 对 `.retire_run(`
/// 的调用各恰 1 处（终态清理的唯一实现面）。
#[test]
fn 接线结构锚_壳层零变体过滤与唯一清理面() {
    let source = include_str!("mod.rs");
    assert!(
        !source.contains("RunUpdate::"),
        "壳层零按变体过滤（白名单只在 notify::project）"
    );
    for needle in ["fn retire_run(", "fn retire(", ".retire_run("] {
        assert_eq!(
            source.matches(needle).count(),
            1,
            "终态清理唯一实现面：{needle}"
        );
    }
}

// ---------------------------------------------------------------------------
// notify-wps-collab：NotificationBus 三 sink 装配（落库 → in-app → 渠道旁路）
// ---------------------------------------------------------------------------

/// 正向：真实 bus 三 sink 行为——投递 `Event + Success`：落库 1 行、in-app 订阅端
/// 1 条；渠道 worker 静默丢弃（测试构建凭证未内置 ⇒ 零网络、零 panic）；bus 释放后
/// worker 随队列关闭退出（不挂起）。
#[test]
fn bus_publish终态事件三sink各一跳且渠道静默丢弃() {
    let env = Env::new("bus-three-sinks");
    let app = app_with(&env);
    let captured = Captured::new();
    notification_subscribe_with(handle_of(&app), captured.channel()).expect("订阅应成功");

    let mut terminal = event("run:r1:finished", "变更「add-feature」已完成全部相位");
    terminal.level = NotificationLevel::Success;
    bus_of(&app).publish(&terminal);

    wait_for("in-app 收到终态事件", || captured.len() == 1);
    let page = notification_list_with(handle_of(&app), 0, 10).expect("列表应成功");
    assert_eq!(page.total, 1, "落库 sink 恰一行");
    assert_eq!(
        captured.items()[0].id,
        "run:r1:finished",
        "in-app sink 恰一条"
    );

    // 渠道 worker 由壳侧 spawn、凭证未内置 ⇒ 静默丢弃（零网络、零 panic）：判据取
    // 「后续发布照常、进程不崩」
    let mut second = event("run:r2:finished", "第二条终态");
    second.level = NotificationLevel::Error;
    bus_of(&app).publish(&second);
    wait_for("第二条 in-app 到达", || captured.len() == 2);
    assert_eq!(
        notification_list_with(handle_of(&app), 0, 10)
            .expect("列表应成功")
            .total,
        2,
        "终态事件照常落库"
    );
}

/// 正向（源码自证）：三 sink 装配顺序（落库 → in-app → 渠道）与 worker spawn 单点；
/// `NotificationBus` 不加泛型；`ReqwestTransport::new()` / `builtin_credentials()` 只在
/// 壳侧装配点（crate 本体零 Tauri）。
#[test]
fn 装配结构锚_三sink顺序与worker_spawn单点() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("channel_sink()").count(),
        1,
        "`channel_sink()` 调用恰一处（容量 64 单点在 crate）"
    );
    assert_eq!(
        source.matches("run_worker(").count(),
        1,
        "`run_worker(...)` 调用恰一处"
    );
    assert_eq!(
        source.matches("ReqwestTransport::new()").count(),
        1,
        "真实传输构造只在壳侧装配点"
    );
    assert_eq!(
        source.matches("builtin_credentials()").count(),
        1,
        "凭证读取只在壳侧装配点"
    );
    assert!(
        source.contains("pub struct NotificationBus {"),
        "NotificationBus 不加泛型"
    );

    let sinks_start = source.find("let sinks:").expect("mod.rs 应含 sinks 装配块");
    let sinks_block = &source[sinks_start..];
    let store_at = sinks_block
        .find("StoreNotificationSink::new")
        .expect("落库 sink 在装配中");
    let in_app_at = sinks_block.find("InAppSink").expect("in-app sink 在装配中");
    let channel_at = sinks_block
        .find("Arc::new(channel_sink)")
        .expect("渠道 sink 在装配中");
    assert!(
        store_at < in_app_at && in_app_at < channel_at,
        "sinks 顺序 = 落库 → in-app → 渠道（不可颠倒）"
    );

    let bus_start = source.find("impl NotificationBus").expect("impl 块应在场");
    let bus_block = &source[bus_start..];
    let new_start = bus_block.find("pub fn new(").expect("new 应在场");
    let new_block = &bus_block[new_start..];
    assert!(
        new_block.contains("tauri::async_runtime::spawn(run_worker("),
        "worker 由壳侧异步运行时 spawn（crate 本体零 Tauri）"
    );
    assert!(
        new_block.contains("pub fn new(store: Arc<Store>) -> Self"),
        "NotificationBus::new 签名不变（单参 Arc<Store>，6 处既有调用点零改）"
    );
}

/// 正向（源码自证）：扇出点构造函数在壳 crate 恰 6 处调用点（既有装配点零增删，
/// 签名不变使既有调用点无需改动）。
#[test]
fn 装配结构锚_NotificationBus_new调用点恰六处() {
    fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else if path
                .file_name()
                .map(|name| name.to_string_lossy().ends_with(".rs"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }

    let src_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect(&src_root, &mut files);

    // 扫描针以 concat! 拼装，避免本文件自身命中
    let needle = concat!("NotificationBus", "::new(");
    let mut total = 0usize;
    for file in &files {
        let source = std::fs::read_to_string(file).unwrap_or_default();
        total += source.matches(needle).count();
    }
    assert_eq!(total, 6, "扇出点构造函数调用点恰 6 处（既有装配点零增删）");
}

// ---------------------------------------------------------------------------
// notify-wps-collab：通知渠道四命令（get / save / test / authorize）与出线类型
// ---------------------------------------------------------------------------

use std::collections::VecDeque;
use std::future::Future;

use notify_channel::{
    ChannelError, Credentials, HttpRequest, HttpResponse, HttpTransport, TransportError,
};
use store::NotificationChannelRecord;

use super::channel::{
    notification_channel_authorize_with, notification_channel_get_with,
    notification_channel_save_with, notification_channel_test_with,
};
use super::{ChannelReceiver, DeviceAuthEvent, NotificationChannelView};

// 装置：脚本化假传输（FIFO 应答 + 请求记录）+ 授权事件捕获 Channel

enum ChannelReply {
    Response { status: u16, body: String },
    Network { message: String },
}

fn channel_ok(body: &str) -> ChannelReply {
    ChannelReply::Response {
        status: 200,
        body: body.to_owned(),
    }
}

fn channel_status(status: u16, body: &str) -> ChannelReply {
    ChannelReply::Response {
        status,
        body: body.to_owned(),
    }
}

#[derive(Clone)]
struct ChannelFakeTransport {
    replies: Arc<Mutex<VecDeque<ChannelReply>>>,
    requests: Arc<Mutex<Vec<HttpRequest>>>,
}

impl ChannelFakeTransport {
    fn new() -> ChannelFakeTransport {
        ChannelFakeTransport {
            replies: Arc::new(Mutex::new(VecDeque::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn push(&self, reply: ChannelReply) {
        self.replies
            .lock()
            .expect("应答队列锁不可中毒")
            .push_back(reply);
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.requests.lock().expect("请求记录锁不可中毒").clone()
    }

    fn request_count(&self) -> usize {
        self.requests.lock().expect("请求记录锁不可中毒").len()
    }
}

impl HttpTransport for ChannelFakeTransport {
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
            .unwrap_or(ChannelReply::Network {
                message: "fake 传输应答已耗尽".to_owned(),
            });
        async move {
            match reply {
                ChannelReply::Response { status, body } => Ok(HttpResponse {
                    status,
                    body: body.into_bytes(),
                }),
                ChannelReply::Network { message } => Err(TransportError { message }),
            }
        }
    }
}

fn channel_credentials() -> Credentials {
    Credentials::new("fake-id", "fake-secret")
}

fn device_code_json() -> String {
    serde_json::json!({
        "device_code": "dc-1",
        "user_code": "ABCD-EFGH",
        "verification_uri": "https://openapi.wps.cn/verify",
        "verification_uri_complete": "https://openapi.wps.cn/verify?code=dc-1",
        "interval": 1,
        "expires_in": 600,
    })
    .to_string()
}

fn app_token_json() -> String {
    serde_json::json!({ "access_token": "app-token", "expires_in": 7200 }).to_string()
}

fn user_token_json() -> String {
    serde_json::json!({ "access_token": "user-token", "token_type": "bearer" }).to_string()
}

fn users_current_json() -> String {
    serde_json::json!({ "data": { "id": "open-1", "user_name": "张三" } }).to_string()
}

/// 全局库实例（数据根 + `desktop-global.redb`，与 `WorkspaceStores::open` 同形）。
fn global_store_of(env: &Env) -> Arc<Store> {
    Arc::new(
        Store::open_global(&env.data_dir.path().join("desktop-global.redb"))
            .expect("open_global 应成功"),
    )
}

/// 授权事件捕获 Channel：逐条解析出线 JSON（IPC 边界捕获）。
#[derive(Clone, Default)]
struct AuthEvents(Arc<Mutex<Vec<DeviceAuthEvent>>>);

impl AuthEvents {
    fn new() -> AuthEvents {
        AuthEvents::default()
    }

    fn channel(&self) -> Channel<DeviceAuthEvent> {
        let sink = Arc::clone(&self.0);
        Channel::new(move |body: InvokeResponseBody| {
            if let InvokeResponseBody::Json(text) = body {
                if let Ok(event) = serde_json::from_str::<DeviceAuthEvent>(&text) {
                    sink.lock().expect("捕获锁不可中毒").push(event);
                }
            }
            Ok(())
        })
    }

    fn items(&self) -> Vec<DeviceAuthEvent> {
        self.0.lock().expect("捕获锁不可中毒").clone()
    }
}

// ---------------------------------------------------------------------------
// notification_channel_get
// ---------------------------------------------------------------------------

/// 边界：未配置 → 默认值（`enabled=false` / `receiverId=""` / `receiverName=null` /
/// `updatedAt=0` / `id=kind=wpsCollaboration`）；`credentialsBuiltin` 反映构建期
/// 凭证是否内置；读面不写库。
#[test]
fn notification_channel_get未配置返回默认且不写库() {
    let env = Env::new("channel-get-default");
    let store = global_store_of(&env);

    let view = notification_channel_get_with(&store).expect("读面应成功");

    assert_eq!(view.channel, NotificationChannelRecord::default_wps());
    assert_eq!(view.channel.id, "wpsCollaboration");
    assert_eq!(view.channel.kind, "wpsCollaboration");
    assert!(!view.channel.enabled, "默认未启用");
    assert_eq!(view.channel.receiver_id, "", "默认空接收人");
    assert_eq!(view.channel.receiver_name, None, "默认无接收人姓名");
    assert_eq!(view.channel.updated_at, 0, "默认未更新过");
    assert_eq!(
        view.credentials_builtin,
        notify_channel::builtin_credentials().is_some(),
        "凭证状态行反映构建期常量是否内置"
    );
    assert_eq!(
        view.credentials_builtin,
        notify_channel::builtin_credentials().is_some(),
        "未内置态由构建期常量派生（测试构建默认未注入）"
    );
    assert_eq!(
        store
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        0,
        "读面不写库（不补默认行）"
    );
}

/// 正向：已配置 → 逐字段读回 + `credentialsBuiltin` 两态；出线记录无凭证字段。
#[test]
fn notification_channel_get已配置读取与凭证状态() {
    let env = Env::new("channel-get-configured");
    let store = global_store_of(&env);
    let record = NotificationChannelRecord {
        enabled: true,
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
        updated_at: 1_727_000_000_000,
        ..NotificationChannelRecord::default_wps()
    };
    store
        .save_notification_channel(record.clone())
        .expect("保存应成功");

    let view = notification_channel_get_with(&store).expect("读面应成功");
    assert_eq!(view.channel, record, "逐字段读回");
    assert_eq!(
        view.credentials_builtin,
        notify_channel::builtin_credentials().is_some()
    );

    let value = serde_json::to_value(&view).expect("序列化应成功");
    let channel = value["channel"].as_object().expect("channel 应为对象");
    assert_eq!(channel.len(), 7, "记录恰七字段");
    assert!(
        !channel.keys().any(
            |key| key.to_lowercase().contains("secret") || key.to_lowercase().contains("token")
        ),
        "记录零凭证字段: {:?}",
        channel.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        value["credentialsBuiltin"],
        serde_json::json!(notify_channel::builtin_credentials().is_some()),
        "线面 credentialsBuiltin 与构建期常量一致"
    );
}

/// 异常：workspace 维度库实例 → 显式 `Err`（db 错误串），MUST NOT 静默回默认值。
#[test]
fn notification_channel_get维度隔离_workspace库Err() {
    let env = Env::new("channel-get-workspace");
    let workspace = env.workspace();

    let error = notification_channel_get_with(&workspace).expect_err("workspace 维度应 Err");
    assert!(
        error.starts_with("db:"),
        "跨维度读应 db 错误串，实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// notification_channel_save
// ---------------------------------------------------------------------------

/// 正向：保存与读取闭环（`id` / `kind` / `receiverType` 固定，`updatedAt` 非零）；
/// 再次保存同主键单行覆盖。
#[test]
fn notification_channel_save保存与读取闭环() {
    let env = Env::new("channel-save-roundtrip");
    let store = global_store_of(&env);

    let saved =
        notification_channel_save_with(&store, true, "open-1", Some("张三")).expect("保存应成功");
    assert_eq!(saved.id, "wpsCollaboration");
    assert_eq!(saved.kind, "wpsCollaboration");
    assert_eq!(saved.receiver_type, "user");
    assert!(saved.enabled);
    assert_eq!(saved.receiver_id, "open-1");
    assert_eq!(saved.receiver_name, Some("张三".to_owned()));
    assert!(saved.updated_at > 0, "updatedAt 由服务端铸造");

    assert_eq!(
        notification_channel_get_with(&store)
            .expect("读取应成功")
            .channel,
        saved,
        "保存 → 读取闭环逐字段相等"
    );

    let second =
        notification_channel_save_with(&store, false, "open-2", None).expect("二次保存应成功");
    assert_eq!(second.receiver_id, "open-2");
    assert_eq!(second.receiver_name, None);
    assert!(
        second.updated_at >= saved.updated_at,
        "updatedAt 不倒退（{0} >= {1}）",
        second.updated_at,
        saved.updated_at
    );

    let page = store
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    assert_eq!(page.total, 1, "单行单键（upsert 不增行）");
    assert_eq!(
        notification_channel_get_with(&store)
            .expect("读取应成功")
            .channel,
        second,
        "后值覆盖前值"
    );
}

/// 异常：`enabled = true` 而接收人为空串 / 空白串 / 换行 → 显式 `Err`（指引串）、
/// 零写入。
#[test]
fn notification_channel_save启用须有接收人() {
    let env = Env::new("channel-save-requires-receiver");
    let store = global_store_of(&env);

    for receiver_id in ["", "   ", "\n", "\t "] {
        let error = notification_channel_save_with(&store, true, receiver_id, Some("张三"))
            .expect_err("启用无接收人应 Err");
        assert_eq!(
            error, "启用渠道前请先授权获取接收人",
            "接收人 `{receiver_id:?}` 应显式 Err"
        );
    }
    assert_eq!(
        store
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        0,
        "校验失败零写入"
    );
}

/// 边界：`receiver_id` 首尾空白被 trim 后落库（`updatedAt` 由服务端铸造）。
#[test]
fn notification_channel_save_receiver_id首尾空白trim() {
    let env = Env::new("channel-save-trim-id");
    let store = global_store_of(&env);

    let saved = notification_channel_save_with(&store, true, "  open-1  ", None)
        .expect("trim 后非空应成功");
    assert_eq!(saved.receiver_id, "open-1", "receiver_id 首尾空白 trim");
    assert!(saved.updated_at > 0);
    assert_eq!(saved.receiver_name, None);
}

/// 边界：`receiver_name` 归一化——空白串 / 空串 / `None` → `None`；非空串 trim 后保真。
#[test]
fn notification_channel_save_receiver_name归一化() {
    let env = Env::new("channel-save-name");
    let store = global_store_of(&env);

    for (input, expected) in [
        (Some("   "), None),
        (Some(""), None),
        (None, None),
        (Some("  张三  "), Some("张三".to_owned())),
    ] {
        let saved =
            notification_channel_save_with(&store, false, "open-1", input).expect("保存应成功");
        assert_eq!(
            saved.receiver_name, expected,
            "receiver_name 入参 {input:?} 应归一为 {expected:?}"
        );
    }
}

/// 边界：`enabled = false` 且接收人为空串 → 合法保存（关闭渠道不需要接收人）。
#[test]
fn notification_channel_save未启用允许空接收人() {
    let env = Env::new("channel-save-disabled-empty");
    let store = global_store_of(&env);

    let saved =
        notification_channel_save_with(&store, false, "", None).expect("未启用 + 空接收人应成功");
    assert!(!saved.enabled);
    assert_eq!(saved.receiver_id, "");
    assert_eq!(saved.receiver_name, None);
    assert!(saved.updated_at > 0);
}

/// 异常（AC-10）：save 无凭证入参、落库记录无凭证字段（命令签名与行字段双证）。
#[test]
fn notification_channel_save无凭证入参与记录无凭证字段() {
    let env = Env::new("channel-save-no-credentials");
    let store = global_store_of(&env);
    notification_channel_save_with(&store, true, "open-1", Some("张三")).expect("保存应成功");

    let page = store
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    let row = page.records[0].value.as_object().expect("行应为对象");
    assert_eq!(row.len(), 7, "落库行恰七字段");
    for key in row.keys() {
        let lowered = key.to_lowercase();
        assert!(
            !lowered.contains("secret")
                && !lowered.contains("token")
                && !lowered.contains("credential"),
            "落库行不得含凭证字段 `{key}`"
        );
    }

    let source = include_str!("channel.rs");
    let save_start = source
        .find("pub fn notification_channel_save(")
        .expect("channel.rs 应含 notification_channel_save");
    let save_block = &source[save_start..];
    let save_end = save_block.find(") -> Result<").expect("签名应有返回类型");
    let signature = &save_block[..save_end];
    assert!(
        signature.contains("enabled: bool")
            && signature.contains("receiver_id: &str")
            && signature.contains("receiver_name: Option<&str>"),
        "save 签名参数面 = stores + enabled + receiver_id + receiver_name"
    );
    assert!(
        !signature.contains("secret")
            && !signature.contains("credential")
            && !signature.contains("token"),
        "save 签名无凭证入参: {signature}"
    );
}

/// 异常：workspace 维度库实例 → save 显式 `Err`（db 错误串）。
#[test]
fn notification_channel_save维度隔离_workspace库Err() {
    let env = Env::new("channel-save-workspace");
    let workspace = env.workspace();

    let error = notification_channel_save_with(&workspace, false, "open-1", None)
        .expect_err("workspace 维度应 Err");
    assert!(
        error.starts_with("db:"),
        "跨维度写应 db 错误串，实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// notification_channel_test
// ---------------------------------------------------------------------------

/// 异常：未配置接收人 → 显式 `Err`（引导先授权）、零请求。
#[tokio::test]
async fn notification_channel_test未配置接收人显式Err且零请求() {
    let env = Env::new("channel-test-no-receiver");
    let store = global_store_of(&env);
    let fake = ChannelFakeTransport::new();

    let error =
        notification_channel_test_with(store.as_ref(), fake.clone(), Some(channel_credentials()))
            .await
            .expect_err("未配置接收人应 Err");

    assert_eq!(error, "尚未配置接收人：请先点击「授权获取」");
    assert_eq!(fake.request_count(), 0, "前置校验先于网络：零请求");
}

/// 异常（AC-10）：凭证未内置 → 显式 `Err`（`CredentialsAbsent` 指引串）、零请求、
/// 错误串不含凭证。
#[tokio::test]
async fn notification_channel_test凭证未内置显式Err且零请求() {
    let env = Env::new("channel-test-no-credentials");
    let store = global_store_of(&env);
    notification_channel_save_with(&store, true, "open-1", Some("张三")).expect("保存应成功");
    let fake = ChannelFakeTransport::new();

    let error = notification_channel_test_with(store.as_ref(), fake.clone(), None)
        .await
        .expect_err("凭证未内置应 Err");

    assert_eq!(error, ChannelError::CredentialsAbsent.to_string());
    assert!(error.contains("未内置 WPS 应用凭证"), "实际: {error}");
    assert!(
        error.contains("env") && error.contains("正式版"),
        "指引「设 env 再构建或装正式版」，实际: {error}"
    );
    assert!(!error.contains("fake-secret") && !error.contains("fake-id"));
    assert_eq!(fake.request_count(), 0, "凭证未内置先于网络：零请求");
}

/// 正向：成功发送（不要求 `enabled = true`）——应用身份取 token → 固定文本发消息；
/// 请求形状逐项核对；不写库。
#[tokio::test]
async fn notification_channel_test成功发送不要求enabled且不写库() {
    let env = Env::new("channel-test-success");
    let store = global_store_of(&env);
    notification_channel_save_with(&store, false, "open-1", Some("张三")).expect("保存应成功");
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&app_token_json()));
    fake.push(channel_ok(r#"{"code":0}"#));

    notification_channel_test_with(store.as_ref(), fake.clone(), Some(channel_credentials()))
        .await
        .expect("测试发送应成功");

    let requests = fake.requests();
    assert_eq!(requests.len(), 2, "token → messages/create");
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].url, "https://openapi.wps.cn/oauth2/token");
    let token_body = String::from_utf8(requests[0].body.clone()).expect("表单应为 UTF-8");
    assert!(
        token_body.contains("grant_type=client_credentials")
            && token_body.contains("client_id=fake-id")
            && token_body.contains("client_secret=fake-secret"),
        "应用身份 token 表单: {token_body}"
    );
    assert_eq!(requests[1].method, "POST");
    assert_eq!(requests[1].url, "https://openapi.wps.cn/v7/messages/create");
    let payload: serde_json::Value =
        serde_json::from_slice(&requests[1].body).expect("请求体应为 JSON");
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
        serde_json::json!("【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。"),
        "固定测试文本逐字"
    );

    let page = store
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    assert_eq!(page.total, 1, "测试发送不增行");
    assert_eq!(
        page.records[0].value["enabled"],
        serde_json::json!(false),
        "测试发送不写库（enabled 仍 false）"
    );
}

/// 异常：失败分类映射为中文指引串（`no valid receiver` / `invalid_scope` /
/// `ErrPrivileges` / `invalid_client`），串内不含凭证。
#[tokio::test]
async fn notification_channel_test失败映射为指引串() {
    let env = Env::new("channel-test-failures");
    let store = global_store_of(&env);
    notification_channel_save_with(&store, true, "open-1", Some("张三")).expect("保存应成功");

    let cases = [
        (r#"{"error":"no valid receiver"}"#, "可用范围"),
        (r#"{"error":"invalid_scope"}"#, "权限"),
        (r#"{"error":"ErrPrivileges"}"#, "企业套餐权益"),
        (r#"{"error":"invalid_client"}"#, "凭证无效"),
    ];
    for (body, hint) in cases {
        let fake = ChannelFakeTransport::new();
        fake.push(channel_ok(&app_token_json()));
        fake.push(channel_status(400, body));

        let error =
            notification_channel_test_with(store.as_ref(), fake, Some(channel_credentials()))
                .await
                .expect_err("应返回指引串");
        assert!(
            error.contains(hint),
            "错误串应含指引 `{hint}`，实际: {error}"
        );
        assert!(
            !error.contains("fake-secret") && !error.contains("fake-id"),
            "错误串不得含凭证原文，实际: {error}"
        );
    }
}

/// 正向（签名锚）：`notification_channel_test` 为 `pub async fn`（留 tokio 运行时、
/// 不落阻塞池），`#[tauri::command]` + `#[specta::specta]` 双标记，返回 `Result<(), String>`。
#[test]
fn notification_channel_test异步形态与不落阻塞池() {
    let source = include_str!("channel.rs");
    assert!(
        source.contains("pub async fn notification_channel_test(stores: State<'_, WorkspaceStores>) -> Result<(), String>"),
        "命令签名应为 async、返回 Result<(), String>"
    );
    assert!(
        source.contains("pub(crate) async fn notification_channel_test_with<T: HttpTransport>("),
        "测试缝为 async 泛型（传输不装箱）"
    );
    assert!(
        !source.contains("spawn_blocking") && !source.contains("store_task"),
        "渠道命令不落阻塞池（留 tokio 运行时）"
    );
    assert_eq!(
        source.matches("#[tauri::command]").count(),
        4,
        "四命令各一条 #[tauri::command]"
    );
    assert_eq!(
        source.matches("#[specta::specta]").count(),
        4,
        "四命令各一条 #[specta::specta]"
    );
}

// ---------------------------------------------------------------------------
// notification_channel_authorize
// ---------------------------------------------------------------------------

/// 正向：授权事件流——先经 `on_event` 下发一条事件（含完整链接 / 用户码 / 有效期），
/// 随后轮询拿 token → `users/current` 取接收人；用户 token 不落库。
#[tokio::test]
async fn notification_channel_authorize授权事件流与回填() {
    let env = Env::new("channel-authorize-flow");
    let store = global_store_of(&env);
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&device_code_json()));
    fake.push(channel_ok(r#"{"error":"authorization_pending"}"#));
    fake.push(channel_ok(&user_token_json()));
    fake.push(channel_ok(&users_current_json()));
    let captured = AuthEvents::new();

    let receiver = notification_channel_authorize_with(
        captured.channel(),
        fake.clone(),
        Some(channel_credentials()),
    )
    .await
    .expect("授权应成功");

    assert_eq!(
        receiver,
        ChannelReceiver {
            receiver_id: "open-1".to_owned(),
            receiver_name: Some("张三".to_owned()),
        }
    );

    let events = captured.items();
    assert_eq!(events.len(), 1, "先经 on_event 下发恰一条事件");
    assert_eq!(
        events[0].verification_uri_complete,
        "https://openapi.wps.cn/verify?code=dc-1"
    );
    assert_eq!(events[0].user_code, "ABCD-EFGH");
    assert_eq!(events[0].expires_in, 600);

    let requests = fake.requests();
    assert_eq!(
        requests.len(),
        4,
        "device/authorize → token(pending) → token → users/current"
    );
    assert_eq!(
        requests[0].url,
        "https://openapi.wps.cn/oauth2/device/authorize"
    );
    assert_eq!(requests[3].url, "https://openapi.wps.cn/v7/users/current");
    assert_eq!(
        store
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        0,
        "授权命令本身不写库（用户 token 用完即弃）"
    );
}

/// 异常（AC-10）：凭证未内置 → 显式 `Err`（`CredentialsAbsent` 指引串）、零请求、
/// `on_event` 零事件。
#[tokio::test]
async fn notification_channel_authorize凭证未内置显式Err() {
    let fake = ChannelFakeTransport::new();
    let captured = AuthEvents::new();

    let error = notification_channel_authorize_with(captured.channel(), fake.clone(), None)
        .await
        .expect_err("凭证未内置应 Err");

    assert_eq!(error, ChannelError::CredentialsAbsent.to_string());
    assert!(error.contains("未内置 WPS 应用凭证"), "实际: {error}");
    assert_eq!(fake.request_count(), 0, "零请求");
    assert_eq!(captured.items().len(), 0, "on_event 零事件");
}

/// 异常：授权事件下发失败（前端通道已关）→ 立即中止、不进入轮询（仅一次首跳请求）。
#[tokio::test]
async fn notification_channel_authorize事件通道关闭即中止不进入轮询() {
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&device_code_json()));
    let closed: Channel<DeviceAuthEvent> = Channel::new(|_: InvokeResponseBody| {
        Err(tauri::Error::AssetNotFound("前端通道已关闭".to_owned()))
    });

    let error =
        notification_channel_authorize_with(closed, fake.clone(), Some(channel_credentials()))
            .await
            .expect_err("事件下发失败应中止");

    assert_eq!(error, "授权已取消：前端通道已关闭");
    assert_eq!(
        fake.request_count(),
        1,
        "仅 device/authorize 一次、零 token 轮询"
    );
    assert_eq!(
        fake.requests()[0].url,
        "https://openapi.wps.cn/oauth2/device/authorize"
    );
}

/// 异常：授权失败分类映射为指引串（`access_denied` / `expired_token` /
/// `users/current` 网络层错误），串内不含凭证。
#[tokio::test]
async fn notification_channel_authorize失败映射为指引串() {
    // access_denied（终态）
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&device_code_json()));
    fake.push(channel_status(400, r#"{"error":"access_denied"}"#));
    let error = notification_channel_authorize_with(
        AuthEvents::new().channel(),
        fake,
        Some(channel_credentials()),
    )
    .await
    .expect_err("用户拒绝应 Err");
    assert!(error.contains("拒绝"), "实际: {error}");
    assert!(!error.contains("fake-secret"));

    // expired_token（终态）
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&device_code_json()));
    fake.push(channel_status(400, r#"{"error":"expired_token"}"#));
    let error = notification_channel_authorize_with(
        AuthEvents::new().channel(),
        fake,
        Some(channel_credentials()),
    )
    .await
    .expect_err("设备码过期应 Err");
    assert!(error.contains("过期"), "实际: {error}");
    assert!(!error.contains("fake-secret"));

    // users/current 网络层错误
    let fake = ChannelFakeTransport::new();
    fake.push(channel_ok(&device_code_json()));
    fake.push(channel_ok(&user_token_json()));
    fake.push(ChannelReply::Network {
        message: "连接超时".to_owned(),
    });
    let error = notification_channel_authorize_with(
        AuthEvents::new().channel(),
        fake,
        Some(channel_credentials()),
    )
    .await
    .expect_err("网络错误应 Err");
    assert!(error.contains("网络请求失败"), "实际: {error}");
    assert!(!error.contains("fake-secret"));
}

/// 正向（签名锚）：`notification_channel_authorize` 为 `pub async fn` 且以
/// `Channel<DeviceAuthEvent>` 为形参（async 命令 + 事件流双证）。
#[test]
fn notification_channel_authorize异步形态与Channel形参() {
    let source = include_str!("channel.rs");
    assert!(
        source.contains(
            "pub async fn notification_channel_authorize(\n    on_event: Channel<DeviceAuthEvent>,\n) -> Result<ChannelReceiver, String>"
        ),
        "命令签名应为 async + Channel<DeviceAuthEvent> 形参"
    );
    assert!(
        source
            .contains("pub(crate) async fn notification_channel_authorize_with<T: HttpTransport>("),
        "测试缝为 async 泛型（传输不装箱）"
    );
    assert!(
        !source.contains("spawn_blocking") && !source.contains("store_task"),
        "授权命令不落阻塞池（留 tokio 运行时）"
    );
}

// ---------------------------------------------------------------------------
// 出线类型：ChannelReceiver / DeviceAuthEvent / NotificationChannelView
// ---------------------------------------------------------------------------

/// 生成绑定产物运行期读取（仓库根资产：`CARGO_MANIFEST_DIR` 上级 + `src/types/generated`）。
/// 文件不存在（cargo-mutants 副本只复制 workspace 根）返回 `None`，调用方跳过该
/// 断言块——MUST NOT `include_str!` 跨出 workspace 根（副本内会整包编译失败）。
fn generated_bindings_file(name: &str) -> Option<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .join("src/types/generated")
        .join(name);
    std::fs::read_to_string(path).ok()
}

/// 正向：`ChannelReceiver` 线面（camelCase 两键）——`receiverName` 非空往返保真，
/// 生成绑定与 zod 产物均在册。
#[test]
fn ChannelReceiver_线面与生成绑定在册() {
    let receiver = ChannelReceiver {
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
    };
    let value = serde_json::to_value(&receiver).expect("序列化应成功");
    assert_eq!(value["receiverId"], serde_json::json!("open-1"));
    assert_eq!(value["receiverName"], serde_json::json!("张三"));
    assert_eq!(value.as_object().expect("对象").len(), 2, "线面恰两键");
    let back: ChannelReceiver = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, receiver, "往返保真");

    if let Some(bindings) = generated_bindings_file("bindings.ts") {
        assert!(
            bindings.contains("export type ChannelReceiver"),
            "bindings.ts 应含 ChannelReceiver 类型"
        );
    }
    if let Some(zod) = generated_bindings_file("bindings.zod.ts") {
        assert!(
            zod.contains("export const ChannelReceiverSchema"),
            "bindings.zod.ts 应含 ChannelReceiverSchema"
        );
    }
}

/// 边界：`ChannelReceiver.receiver_name: Option<String>` 的 `None` 态线面
/// （`receiverName: null` 键仍在）往返保真。
#[test]
fn ChannelReceiver_receiver_name的None态线面() {
    let receiver = ChannelReceiver {
        receiver_id: "open-1".to_owned(),
        receiver_name: None,
    };
    let value = serde_json::to_value(&receiver).expect("序列化应成功");
    assert_eq!(value["receiverName"], serde_json::Value::Null);
    assert!(
        value
            .as_object()
            .expect("对象")
            .contains_key("receiverName"),
        "None 态键仍在（线面 null）"
    );
    let back: ChannelReceiver = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back.receiver_name, None);
}

/// 边界：`ChannelReceiver` 字段边界（空串 / 超长 / 特殊字符）往返保真。
#[test]
fn ChannelReceiver_字段边界往返() {
    let long = "r".repeat(1200);
    for receiver_id in ["", long.as_str(), "x\ny\0😀"] {
        for receiver_name in [None, Some(String::new()), Some(long.clone())] {
            let receiver = ChannelReceiver {
                receiver_id: receiver_id.to_owned(),
                receiver_name: receiver_name.clone(),
            };
            let value = serde_json::to_value(&receiver).expect("序列化应成功");
            let back: ChannelReceiver = serde_json::from_value(value).expect("反序列化应成功");
            assert_eq!(back, receiver, "边界值往返保真");
        }
    }
}

/// 正向：`DeviceAuthEvent` 线面（camelCase 三键）往返保真，生成绑定与 zod 产物在册。
#[test]
fn DeviceAuthEvent_线面与生成绑定在册() {
    let event = DeviceAuthEvent {
        verification_uri_complete: "https://openapi.wps.cn/verify?code=dc-1".to_owned(),
        user_code: "ABCD-EFGH".to_owned(),
        expires_in: 600,
    };
    let value = serde_json::to_value(&event).expect("序列化应成功");
    assert_eq!(
        value["verificationUriComplete"],
        serde_json::json!("https://openapi.wps.cn/verify?code=dc-1")
    );
    assert_eq!(value["userCode"], serde_json::json!("ABCD-EFGH"));
    assert_eq!(value["expiresIn"], serde_json::json!(600));
    assert_eq!(value.as_object().expect("对象").len(), 3, "线面恰三键");
    let back: DeviceAuthEvent = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, event, "往返保真");

    if let Some(bindings) = generated_bindings_file("bindings.ts") {
        assert!(
            bindings.contains("export type DeviceAuthEvent"),
            "bindings.ts 应含 DeviceAuthEvent 类型"
        );
    }
    if let Some(zod) = generated_bindings_file("bindings.zod.ts") {
        assert!(
            zod.contains("export const DeviceAuthEventSchema"),
            "bindings.zod.ts 应含 DeviceAuthEventSchema"
        );
        assert!(
            zod.contains("get \"onEvent\"() { return z.lazy(() => DeviceAuthEventSchema); }"),
            "authorize 的信封面键 onEvent 绑定 DeviceAuthEventSchema"
        );
    }
}

/// 边界：`DeviceAuthEvent` 字段边界（空串 / 超长 / 特殊字符；`expiresIn` 0 / -1 / i64::MAX）。
#[test]
fn DeviceAuthEvent_字段边界往返() {
    let long = "e".repeat(1200);
    for text in ["", long.as_str(), "x\ny\0😀"] {
        for expires_in in [0i64, -1, i64::MAX] {
            let event = DeviceAuthEvent {
                verification_uri_complete: text.to_owned(),
                user_code: text.to_owned(),
                expires_in,
            };
            let value = serde_json::to_value(&event).expect("序列化应成功");
            let back: DeviceAuthEvent = serde_json::from_value(value).expect("反序列化应成功");
            assert_eq!(back, event, "边界值往返保真");
        }
    }
}

/// 正向：`NotificationChannelView` 线面（`channel` + `credentialsBuiltin`）两态往返，
/// `channel` 为 camelCase 记录（七键）、生成绑定与 zod 产物在册。
#[test]
fn NotificationChannelView_线面与生成绑定在册() {
    let record = NotificationChannelRecord {
        enabled: true,
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
        updated_at: 1_727_000_000_000,
        ..NotificationChannelRecord::default_wps()
    };
    for credentials_builtin in [true, false] {
        let view = NotificationChannelView {
            channel: record.clone(),
            credentials_builtin,
        };
        let value = serde_json::to_value(&view).expect("序列化应成功");
        assert_eq!(
            value["credentialsBuiltin"],
            serde_json::json!(credentials_builtin),
            "credentialsBuiltin 两态逐值保真"
        );
        assert_eq!(
            value["channel"]["id"],
            serde_json::json!("wpsCollaboration")
        );
        assert_eq!(value["channel"]["receiverId"], serde_json::json!("open-1"));
        assert_eq!(value["channel"]["receiverName"], serde_json::json!("张三"));
        assert_eq!(
            value.as_object().expect("对象").len(),
            2,
            "线面恰 channel + credentialsBuiltin 两键"
        );
        let back: NotificationChannelView = serde_json::from_value(value).expect("反序列化应成功");
        assert_eq!(back, view, "往返保真");
    }

    if let Some(bindings) = generated_bindings_file("bindings.ts") {
        assert!(
            bindings.contains("export type NotificationChannelView"),
            "bindings.ts 应含 NotificationChannelView 类型"
        );
        assert!(
            bindings.contains("notificationChannelGet: () => __TAURI_INVOKE<NotificationChannelView>(\"notification_channel_get\")"),
            "notificationChannelGet 结果面为 NotificationChannelView"
        );
    }
    if let Some(zod) = generated_bindings_file("bindings.zod.ts") {
        assert!(
            zod.contains("export const NotificationChannelViewSchema"),
            "bindings.zod.ts 应含 NotificationChannelViewSchema"
        );
    }
}

/// 边界：`NotificationChannelView.credentials_builtin: bool` 的 `true` / `false` 两态。
#[test]
fn NotificationChannelView_credentials_builtin两态() {
    for builtin in [true, false] {
        let view = NotificationChannelView {
            channel: NotificationChannelRecord::default_wps(),
            credentials_builtin: builtin,
        };
        let value = serde_json::to_value(&view).expect("序列化应成功");
        assert_eq!(value["credentialsBuiltin"], serde_json::json!(builtin));
        let back: NotificationChannelView = serde_json::from_value(value).expect("反序列化应成功");
        assert_eq!(back.credentials_builtin, builtin);
        assert_eq!(back.channel, NotificationChannelRecord::default_wps());
    }
}
