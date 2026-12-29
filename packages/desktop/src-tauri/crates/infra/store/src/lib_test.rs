//! 入口同级测试：`NotificationChannelRecord` 出口再导出 / `dimension_of()` /
//! `global_models()` 注册与 `list_models` / `MODEL_ENTRIES` 注册行 /
//! `DbDimension::User` doc 随动 / 协议一致性。
//!
//! 本地库用真实 `tempfile::TempDir` + `Store::open_global` / `Store::open_workspace`
//! （不替身 `Store`）；出口面与协议一致性为源码自证 + 编译锚。

use crate::describe;
use crate::envelope::{entries, entry};
use crate::store::DbDimension;
use crate::{dimension_of, NotificationChannelRecord, Store};

/// 临时库环境：tempfile RAII，测试结束自动清理。
struct TempDb {
    dir: tempfile::TempDir,
}

impl TempDb {
    fn new(tag: &str) -> TempDb {
        let dir = tempfile::Builder::new()
            .prefix(&format!("store-lib-test-{tag}-"))
            .tempdir()
            .expect("创建临时目录失败");
        TempDb { dir }
    }

    fn global(&self) -> Store {
        Store::open_global(&self.dir.path().join("global.redb"))
            .unwrap_or_else(|e| panic!("open_global 应成功: {e}"))
    }

    fn workspace(&self) -> Store {
        Store::open_workspace(&self.dir.path().join("workspace.redb"))
            .unwrap_or_else(|e| panic!("open_workspace 应成功: {e}"))
    }
}

/// 回归：`NotificationChannelRecord` 经 `pub use model::{…}` 出口可命名（编译锚），
/// 协议与 `model.rs` 字段面 / camelCase / Option 一致，`dimension_of` op 签名不变。
#[test]
fn lib出口再导出与协议一致性() {
    let source = include_str!("lib.rs");
    let model_reexport = source
        .split("pub use model::{")
        .nth(1)
        .and_then(|rest| rest.split("};").next())
        .expect("lib.rs 应有 `pub use model::{…}` 出口");
    assert!(
        model_reexport.contains("NotificationChannelRecord"),
        "NotificationChannelRecord 经 `pub use model::{{…}}` 出口再导出"
    );

    // 编译锚：类型经 crate 根可命名、默认构造可用
    let record: NotificationChannelRecord = NotificationChannelRecord::default_wps();
    assert_eq!(record.id, "wpsCollaboration");

    let model_source = include_str!("model.rs");
    let protocol_source = include_str!("lib.i.rs");
    for field in [
        "id",
        "kind",
        "enabled",
        "receiver_type",
        "receiver_id",
        "receiver_name",
        "updated_at",
    ] {
        assert!(
            model_source.contains(&format!("pub {field}:")),
            "model.rs 应含字段 `{field}`"
        );
        assert!(
            protocol_source.contains(&format!("pub {field}:")),
            "协议应含字段 `{field}`（与 model.rs 逐名一致）"
        );
    }
    assert!(
        model_source.contains("#[serde(rename_all = \"camelCase\")]"),
        "model.rs 线名为 camelCase"
    );
    let protocol_record_start = protocol_source
        .find("pub struct NotificationChannelRecord {")
        .expect("协议应含 NotificationChannelRecord 声明");
    let protocol_record = &protocol_source[protocol_record_start..];
    assert!(
        protocol_record.contains("pub receiver_name: Option<String>"),
        "协议中 receiver_name 为 Option<String>（可空态一致）"
    );
    assert!(
        protocol_source.contains("fn dimension_of(table: &str) -> Option<DbDimension>;"),
        "dimension_of op 签名不变"
    );
}

/// 正向：`dimension_of("notification_channel")` → `Some(DbDimension::User)`；
/// 既有映射（notification / workspace）回归不变。
#[test]
fn dimension_of_渠道表归user维度且既有映射不变() {
    assert_eq!(
        dimension_of("notification_channel"),
        Some(DbDimension::User),
        "通知渠道配置归 user 维度（全局库）"
    );
    assert_eq!(
        dimension_of("notification"),
        Some(DbDimension::User),
        "通知收件箱既有映射不变"
    );
    assert_eq!(
        dimension_of("workspace"),
        Some(DbDimension::User),
        "workspace 注册表落全局库，既有映射不变"
    );
}

/// 边界：未知表（空串 / 近似名 / 大小写不符）→ `None`，不 panic。
#[test]
fn dimension_of_未知表返回None() {
    for table in [
        "",
        "notifications",
        "NotificationChannel",
        "notificationChannel",
    ] {
        assert_eq!(
            dimension_of(table),
            None,
            "未知表 `{table}` 应返回 None（封闭表注册清单唯一查询入口）"
        );
    }
}

/// 正向：`global_models()` 注册与 `list_models`——全局库五行（含 notification_channel，
/// 空库计数 0 也列出）；workspace 库仍十三行且零 `notification_channel`。
#[test]
fn global_models注册与list_models() {
    let temp = TempDb::new("registry");

    let global = temp.global();
    let global_models = global.list_models().expect("全局库 list_models 应成功");
    let global_names: Vec<&str> = global_models
        .iter()
        .map(|model| model.name.as_str())
        .collect();
    assert_eq!(
        global_names,
        vec![
            "workspace",
            "agent_provider",
            "agent_instance",
            "notification",
            "notification_channel"
        ],
        "全局库模型名序列恰五行（notification_channel 置末）"
    );
    assert!(
        global_models.iter().all(|model| model.count == 0),
        "空库计数 0 也列出"
    );
    drop(global);

    let workspace = temp.workspace();
    let workspace_models = workspace
        .list_models()
        .expect("workspace 库 list_models 应成功");
    assert_eq!(workspace_models.len(), 13, "workspace 库仍十三行");
    assert!(
        !workspace_models
            .iter()
            .any(|model| model.name == "notification_channel"),
        "workspace 库零 notification_channel（维度隔离）"
    );
}

/// 正向：`MODEL_ENTRIES` 注册行——条目 17 → 18、user 段五行含 `notification_channel`
/// （置末）、维度 User、key_fields `["id"]`、schema = `describe::schema_of::<NotificationChannelRecord>`。
#[test]
fn MODEL_ENTRIES注册行() {
    let all = entries();
    assert_eq!(
        all.len(),
        18,
        "注册表恰十八行（17 → 18 增 notification_channel）"
    );

    let names: Vec<&str> = all.iter().map(|model| model.name).collect();
    assert_eq!(
        names[..5].to_vec(),
        vec![
            "workspace",
            "agent_provider",
            "agent_instance",
            "notification",
            "notification_channel"
        ],
        "user 段五行在前且 notification_channel 置末"
    );

    let channel = entry("notification_channel").expect("注册表应含 notification_channel 行");
    assert_eq!(channel.name, "notification_channel");
    assert_eq!(channel.dimension, DbDimension::User, "维度 User");
    assert_eq!(
        channel.key_fields,
        ["id"].as_slice(),
        "key_fields 为 [\"id\"]"
    );

    let expected: crate::envelope::SchemaFn = describe::schema_of::<NotificationChannelRecord>;
    assert_eq!(
        channel.schema as usize, expected as usize,
        "schema 与 describe::schema_of::<NotificationChannelRecord> 同源"
    );
}

/// 正向（修改）：`DbDimension::User` doc 增「通知渠道配置」措辞；枚举两值线名不变。
#[test]
fn DbDimension_User_doc含通知渠道配置且线名不变() {
    for (name, source) in [
        ("store.rs", include_str!("store.rs")),
        ("lib.i.rs", include_str!("lib.i.rs")),
    ] {
        let start = source
            .find("pub enum DbDimension")
            .unwrap_or_else(|| panic!("{name} 应含 DbDimension 声明"));
        let rest = &source[start..];
        let end = rest.find("\n}").expect("DbDimension 应有闭合行");
        let block = &rest[..end];
        assert!(
            block.contains("通知渠道配置"),
            "{name} 的 DbDimension::User doc 应含「通知渠道配置」措辞"
        );
    }

    assert_eq!(
        serde_json::to_string(&DbDimension::User).expect("序列化应成功"),
        "\"user\"",
        "User 线名不变"
    );
    assert_eq!(
        serde_json::to_string(&DbDimension::Workspace).expect("序列化应成功"),
        "\"workspace\"",
        "Workspace 线名不变"
    );
}
