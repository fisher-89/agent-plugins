use agent::{
    AgentBlock, AgentEvent, AgentEventKind, AgentMessageRole, AgentPermissionMode, AgentRunStatus,
};
use native_model::native_model;

use workflow::model::{ChecklistItem, Verdict};

use crate::model::{
    pack_checklist_item_key, pack_session_event_key, AgentEffortTiers, AgentEngineKind,
    AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol, AgentProviderRecord,
    AgentProviderRecordV1, AgentProviderRecordV2, AgentProviderRecordV3, AgentProviderRecordV4,
    AgentRunRecord, AgentRunRecordV3, ChecklistItemRecord, PhaseRecord, SessionConfigSnapshot,
    SessionEventRecord, SessionRecord, WorkspaceRecord,
};
use crate::store::Store;

// ---------------------------------------------------------------------------
// 装置：固定时间戳事件构造（等值断言与钟面无关）
// ---------------------------------------------------------------------------

fn event(seq: u64, kind: AgentEventKind) -> AgentEvent {
    AgentEvent {
        turn_id: None,
        seq,
        timestamp_ms: 1727000000000 + seq as i64,
        kind,
    }
}

fn run_started(seq: u64) -> AgentEvent {
    event(
        seq,
        AgentEventKind::RunStarted {
            model: Some("claude-opus".to_owned()),
            session_id: Some("s-1".to_owned()),
            tools: vec!["Bash".to_owned()],
            mcp_servers: Vec::new(),
        },
    )
}

fn message(seq: u64) -> AgentEvent {
    event(
        seq,
        AgentEventKind::Message {
            role: AgentMessageRole::Assistant,
            blocks: vec![AgentBlock::Text {
                text: "你好，世界".to_owned(),
                citations: None,
            }],
            parent_tool_use_id: None,
        },
    )
}

fn system_notice(seq: u64) -> AgentEvent {
    event(
        seq,
        AgentEventKind::SystemNotice {
            subtype: "api_retry".to_owned(),
            payload: serde_json::json!({ "attempt": 2, "note": "重试中" }),
        },
    )
}

fn turn_done(seq: u64) -> AgentEvent {
    event(
        seq,
        AgentEventKind::TurnDone {
            subtype: "success".to_owned(),
            is_error: false,
            num_turns: Some(3),
            duration_ms: Some(1234),
            cost_usd: Some(0.5),
            usage: serde_json::json!({ "input_tokens": 10 }),
            session_id: Some("s-1".to_owned()),
        },
    )
}

fn raw(seq: u64) -> AgentEvent {
    event(
        seq,
        AgentEventKind::Raw {
            event_type: "mystery".to_owned(),
            raw_json: r#"{"type":"mystery"}"#.to_owned(),
        },
    )
}

/// native_model 封装内存往返（serde_json codec）：不经 db 文件。
fn roundtrip(record: &SessionEventRecord) -> SessionEventRecord {
    let bytes = native_model::encode(record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<SessionEventRecord>(bytes).expect("native_model decode 应成功");
    assert_eq!(version, 1, "native_model 版本封装为 version 1");
    decoded
}

// ---------------------------------------------------------------------------
// 键打包：同会话保序、跨会话隔离、极值不溢出（合成 u128 主键）
// ---------------------------------------------------------------------------

#[test]
fn 键打包同session内seq增大则event_key严格增大() {
    let keys: Vec<u128> = (0..5u64)
        .map(|seq| SessionEventRecord::new("ses-1", raw(seq)).event_key)
        .collect();

    for pair in keys.windows(2) {
        assert!(
            pair[0] < pair[1],
            "同 session 内 seq 增大则 event_key 严格增大（大端序字典序 = seq 序）: {keys:?}"
        );
    }
}

#[test]
fn 键打包不同session同seq经hash高64位隔离不串键() {
    let session_a = SessionEventRecord::new("ses-甲", raw(3)).event_key;
    let session_b = SessionEventRecord::new("ses-乙", raw(3)).event_key;

    assert_ne!(
        session_a, session_b,
        "不同 session_id 同 seq：键区间经 hash64 高 64 位隔离不串键"
    );
    // 高 64 位不同（隔离区间），低 64 位同 seq
    assert_eq!(
        session_a & (u64::MAX as u128),
        session_b & (u64::MAX as u128),
        "低 64 位为同源 seq"
    );
    assert_ne!(
        session_a >> 64,
        session_b >> 64,
        "高 64 位 hash64(session_id) 互异"
    );
}

#[test]
fn 键打包seq极值不溢出不回绕() {
    // 同会话内比较（高 64 位恒一致，序完全由 seq 决定）
    let min = pack_session_event_key("ses-x", 0);
    let max = pack_session_event_key("ses-x", u64::MAX);

    assert_eq!(min & (u64::MAX as u128), 0, "最小键低 64 位 seq=0");
    assert_eq!(
        max & (u64::MAX as u128),
        u64::MAX as u128,
        "seq=u64::MAX 极值不溢出（低 64 位满幅）"
    );
    assert!(min < max, "同会话 seq 极值保序（打包键低 64 位即 seq）");
    // 打包口径：高 64 位 hash、低 64 位 seq（组装点唯一）
    let packed = pack_session_event_key("ses-x", 7);
    assert_eq!(packed & (u64::MAX as u128), 7u128);
    // 同会话高 64 位恒一致
    assert_eq!(
        pack_session_event_key("ses-x", 0) >> 64,
        pack_session_event_key("ses-x", u64::MAX) >> 64,
        "同会话打包键高 64 位恒一致"
    );
}

#[test]
fn 记录构造event_key打包自session与seq且访问器与载荷同源() {
    let record = SessionEventRecord::new("ses-9", message(4));

    assert_eq!(
        record.event_key,
        pack_session_event_key("ses-9", 4),
        "event_key 打包口径"
    );
    assert_eq!(record.session_id(), "ses-9", "session_id 访问器");
    assert_eq!(record.seq(), 4, "seq 访问器与载荷 event.seq 同源");
}

// ---------------------------------------------------------------------------
// 嵌装往返：密封事件逐字段保真（native_model serde_json codec，serde flatten）
// ---------------------------------------------------------------------------

#[test]
fn 嵌装往返密封五变体各构造一条逐字段相等() {
    let session_id = "ses-nest";
    let seeded = [
        run_started(0),
        message(1),
        system_notice(2),
        turn_done(3),
        raw(4),
    ];

    for original in seeded {
        let record = SessionEventRecord::new(session_id, original.clone());
        let decoded = roundtrip(&record);

        assert_eq!(decoded, record, "变体 seq={} 往返逐字段相等", original.seq);
        assert_eq!(
            decoded.event().expect("载荷原文可解析为 AgentEvent"),
            original,
            "嵌装载荷与原密封事件逐字段相等（serde flatten 承载）"
        );
    }
}

#[test]
fn 嵌装往返raw逃生舱中文emoji引号原文保真() {
    let original = event(
        5,
        AgentEventKind::Raw {
            event_type: "外星事件".to_owned(),
            raw_json: "{\"kind\":\"外星事件\",\"note\":\"引号\\\"与emoji🚀\"}".to_owned(),
        },
    );
    let record = SessionEventRecord::new("ses-raw", original.clone());

    let decoded = roundtrip(&record);

    assert_eq!(decoded, record);
    let decoded_event = decoded.event().expect("载荷原文可解析为 AgentEvent");
    assert!(
        matches!(
            &decoded_event.kind,
            AgentEventKind::Raw { event_type, raw_json }
                if event_type == "外星事件"
                    && raw_json == "{\"kind\":\"外星事件\",\"note\":\"引号\\\"与emoji🚀\"}"
        ),
        "Raw 逃生舱原文（中文/emoji/引号）嵌装往返保真"
    );
}

#[test]
fn 嵌装往返大seq打包键经编解码不回绕且十六进制串serde() {
    // u128 打包键超 u64 上界：经 serde 十六进制字符串往返后仍还原一致
    let record = SessionEventRecord::new("ses-huge", raw(u64::MAX));

    let decoded = roundtrip(&record);

    assert_eq!(decoded.event_key, record.event_key, "最大打包键往返一致");
    assert_eq!(decoded.seq(), u64::MAX);

    // serde 线格式：eventKey 十六进制字符串（serde_json 无 u128 数字面）
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(
        value["eventKey"],
        serde_json::json!(format!("{:#034x}", record.event_key)),
        "eventKey 以十六进制字符串呈现（合法 JSON、无二进制）"
    );
    assert_eq!(value["sessionId"], serde_json::json!("ses-huge"));
    assert_eq!(value["event"]["seq"], serde_json::json!(u64::MAX));
}

/// 回归（删除进行中探索报 `db: 删除转录事件: Inccorect input data it does not
/// match the model`）：旧 schema 行（`text` 块缺 `citations` 键）经解码→重编码
/// 必须逐字节不变——native_db 的 `remove` 以「库内字节 == 当前重编码字节」严格
/// 判等，补默认值即误报 `IncorrectInputData`。反向判据：载荷改回类型化
/// `AgentEvent` 则重编码补出 `"citations":null`，本测的字节相等与 remove 一并
/// 失败。
#[test]
fn 旧schema转录行解码重编码逐字节不变且可被native_db删除() {
    // 2026-10-26 前的线格式：text 块无 citations 键
    let stored_event = concat!(
        r#"{"seq":0,"timestampMs":1727000000000,"kind":"message","role":"assistant","#,
        r#""blocks":[{"kind":"text","text":"旧行"}],"parentToolUseId":null}"#
    );
    let record = SessionEventRecord {
        event_key: pack_session_event_key("ses-legacy", 0),
        session_id: "ses-legacy".to_owned(),
        event: serde_json::value::RawValue::from_string(stored_event.to_owned())
            .expect("旧行原文为合法 JSON"),
    };
    let encoded = native_model::encode(&record).expect("encode 应成功");
    let (decoded, _) =
        native_model::decode::<SessionEventRecord>(encoded.clone()).expect("decode 应成功");
    assert_eq!(
        native_model::encode(&decoded).expect("reencode 应成功"),
        encoded,
        "旧 schema 行解码后重编码字节不变（缺键不得被补默认值改写）"
    );
    assert_eq!(decoded.seq(), 0, "seq 自打包键低 64 位读取");
    assert!(
        decoded.event().expect("类型化视图可解析").kind.is_sealed(),
        "旧行仍反序列化为当前 AgentEvent（新增字段按默认值补齐）"
    );

    // native_db 真库：insert → scan 解码 → remove 走严格字节判等
    let mut models = native_db::Models::new();
    models
        .define::<SessionEventRecord>()
        .expect("定义 SessionEventRecord");
    let db = native_db::Builder::new()
        .create_in_memory(&models)
        .expect("建内存库");
    let rw = db.rw_transaction().expect("写事务");
    rw.insert(record.clone()).expect("落旧行");
    rw.commit().expect("提交");
    let r = db.r_transaction().expect("读事务");
    let scanned: Vec<SessionEventRecord> = r
        .scan()
        .primary::<SessionEventRecord>()
        .expect("扫描")
        .all()
        .expect("迭代")
        .collect::<Result<Vec<_>, _>>()
        .expect("收集");
    drop(r);
    assert_eq!(scanned, vec![record], "旧行原样读出");
    let rw = db.rw_transaction().expect("写事务");
    rw.remove(scanned[0].clone())
        .expect("旧行可删（严格字节判等不误报）");
    rw.commit().expect("提交");
}

// ---------------------------------------------------------------------------
// SessionRecord / SessionConfigSnapshot：serde 线格式往返
// ---------------------------------------------------------------------------

#[test]
fn session_record全字段serde往返_camel_case线格式逐字段() {
    let record = SessionRecord {
        id: "ses-1-1727000000000".to_owned(),
        engine_session_id: Some("sdk-7-1727000000001".to_owned()),
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: None,
            model: Some("m-high".to_owned()),
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: "explore".to_owned(),
        source_ref: Some("42".to_owned()),
        created_at: 1727000000000,
        updated_at: 1727000005000,
    };

    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(value["id"], serde_json::json!("ses-1-1727000000000"));
    assert_eq!(
        value["engineSessionId"],
        serde_json::json!("sdk-7-1727000000001")
    );
    assert_eq!(
        value["configSnapshot"]["engine"],
        serde_json::json!("sdk"),
        "快照嵌套（engine/model/permission）"
    );
    assert_eq!(
        value["configSnapshot"]["model"],
        serde_json::json!("m-high")
    );
    assert_eq!(
        value["configSnapshot"]["permissionMode"],
        serde_json::json!("bypassPermissions")
    );
    assert_eq!(value["source"], serde_json::json!("explore"));
    assert_eq!(value["sourceRef"], serde_json::json!("42"));
    assert_eq!(value["createdAt"], serde_json::json!(1727000000000_i64));
    assert_eq!(value["updatedAt"], serde_json::json!(1727000005000_i64));

    let back: SessionRecord = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, record, "全字段往返逐字段相等");
}

#[test]
fn session_config_snapshot三字段往返且model_none与engine_session_id_none形态() {
    for (engine, model) in [
        (AgentEngineKind::Cli, None),
        (AgentEngineKind::Sdk, Some("m-high".to_owned())),
    ] {
        let snapshot = SessionConfigSnapshot {
            engine,
            agent_instance_id: None,
            model: model.clone(),
            permission_mode: AgentPermissionMode::AcceptEdits,
        };
        let value = serde_json::to_value(&snapshot).expect("序列化应成功");
        assert_eq!(
            value["engine"],
            serde_json::json!(if matches!(engine, AgentEngineKind::Cli) {
                "cli"
            } else {
                "sdk"
            })
        );
        let back: SessionConfigSnapshot = serde_json::from_value(value).expect("反序列化成功");
        assert_eq!(back, snapshot);
    }

    // session 行的 remote None 形态可区分
    let mut bare = SessionRecord {
        id: "ses-bare".to_owned(),
        engine_session_id: None,
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Cli,
            agent_instance_id: None,
            model: None,
            permission_mode: AgentPermissionMode::Default,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1,
        updated_at: 1,
    };
    let none_value = serde_json::to_value(&bare).expect("序列化应成功");
    assert_eq!(none_value["engineSessionId"], serde_json::Value::Null);
    let none_back: SessionRecord = serde_json::from_value(none_value).expect("反序列化成功");
    assert_eq!(none_back, bare);
    bare.engine_session_id = Some("sdk-1".to_owned());
    assert_ne!(
        serde_json::to_value(&bare).expect("序列化应成功")["engineSessionId"],
        serde_json::Value::Null
    );
}

// ---------------------------------------------------------------------------
// AgentRunRecord：native_model 版本 3→4 原地演进（v4 轮统计行化）
// ---------------------------------------------------------------------------

/// v4 轮统计行底座。
fn run_record_v4() -> AgentRunRecord {
    AgentRunRecord {
        id: 7,
        session_id: Some("ses-1-1727000000000".to_owned()),
        status: AgentRunStatus::Completed,
        started_at: 1727000000000,
        finished_at: Some(1727000004000),
        num_turns: Some(2),
        cost_usd: None,
        duration_ms: Some(4000),
        error: None,
    }
}

#[test]
fn agent_run_record_v4编解码版本断言4且往返逐字段相等() {
    let record = run_record_v4();

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<AgentRunRecord>(bytes).expect("native_model decode 应成功");
    assert_eq!(
        version, 4,
        "native_model 版本封装为 version 4（轮统计行化）"
    );
    assert_eq!(decoded, record, "v4 往返逐字段相等");
}

#[test]
fn v4线格式含session_id_option与统计字段且退役字段不在线格式() {
    let record = run_record_v4();
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");

    // 在场：sessionId Option / status / 起止时间戳 / 统计三字段 / error
    assert_eq!(
        value["sessionId"],
        serde_json::json!("ses-1-1727000000000"),
        "sessionId Option 承接"
    );
    for key in [
        "status",
        "startedAt",
        "finishedAt",
        "numTurns",
        "costUsd",
        "durationMs",
        "error",
    ] {
        assert!(value.get(key).is_some(), "v4 线格式含 {key}");
    }

    // 退役字段不在线格式（v3→v4 平移：来源归属主平移至 SessionRecord、链指针
    // 语义由会话归属取代）
    for retired in [
        "prompt",
        "cwd",
        "env",
        "permissionMode",
        "source",
        "sourceRef",
        "parentRunId",
    ] {
        assert!(
            value.get(retired).is_none(),
            "退役字段 {retired} 不在 v4 线格式"
        );
    }

    // session_id None 形态（孤儿轮行）往返
    let mut orphan = run_record_v4();
    orphan.session_id = None;
    let value = serde_json::to_value(&orphan).expect("序列化应成功");
    assert_eq!(value["sessionId"], serde_json::Value::Null);
    let back: AgentRunRecord = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, orphan);
}

#[test]
fn 存量v3行经版本机制自动升级为孤儿轮行_session_id置none统计保留() {
    // v3 历史形态（全平文字段，仅升级链解码目标）
    let legacy = AgentRunRecordV3 {
        id: 42,
        prompt: "存量首轮".to_owned(),
        cwd: "C:\\legacy".to_owned(),
        env: crate::model::AgentEnvModeLegacy::Default,
        permission_mode: AgentPermissionMode::BypassPermissions,
        status: AgentRunStatus::Completed,
        started_at: 1727000000000,
        finished_at: Some(1727000004000),
        num_turns: Some(2),
        cost_usd: Some(0.1),
        duration_ms: Some(4000),
        session_id: Some("s-legacy-cli".to_owned()),
        error: None,
        source: "debug".to_owned(),
        source_ref: None,
        parent_run_id: Some(41),
    };
    let legacy_bytes = native_model::encode(&legacy).expect("encode v3 应成功");
    // v3 载荷以 v3 模型 id 解出（版本机制识别 id=2 + version=3）
    let (legacy_decoded, legacy_version) =
        native_model::decode::<AgentRunRecordV3>(legacy_bytes.clone())
            .expect("v3 载荷可按 v3 模型解码");
    assert_eq!(legacy_version, 3, "存量形态封装为 version 3");
    assert_eq!(legacy_decoded, legacy, "v3 载荷按 v3 解码逐字段相等");

    // 同一载荷经版本机制自动升级为 v4：session_id 置 None（孤儿轮行）、统计与
    // 时间戳保留、退役字段不入（零迁移代码路径）
    let (upgraded, version) =
        native_model::decode::<AgentRunRecord>(legacy_bytes).expect("v3 载荷应经版本机制升级为 v4");
    assert_eq!(
        version, 3,
        "decode 返回载荷头版本（升级链源版本）；升级由值面承载（下方逐字段）"
    );
    assert_eq!(upgraded.id, 42);
    assert_eq!(
        upgraded.session_id, None,
        "存量行升级为无会话归属孤儿轮行（旧引擎侧会话 id 不平移）"
    );
    assert_eq!(upgraded.status, AgentRunStatus::Completed, "统计保留");
    assert_eq!(upgraded.started_at, 1727000000000, "时间戳保留");
    assert_eq!(upgraded.finished_at, Some(1727000004000));
    assert_eq!(upgraded.num_turns, Some(2));
    assert_eq!(upgraded.cost_usd, Some(0.1));
    assert_eq!(upgraded.duration_ms, Some(4000));
    assert_eq!(upgraded.error, None);
}

// ---------------------------------------------------------------------------
// agent 管理记录回归：构造语义、遮蔽 Debug、嵌装往返、serde 线格式（内存构造
// + native_model 封装内存往返，无 mock）
// ---------------------------------------------------------------------------

/// 三档模型 fixture（high / medium / low 三档可区分，消费半边断言取 high 档）。
fn tiers(high: &str, medium: &str, low: &str) -> AgentModelTiers {
    AgentModelTiers {
        high: high.to_owned(),
        medium: medium.to_owned(),
        low: low.to_owned(),
    }
}

#[test]
fn provider构造new五参载荷与三档models与context_length逐字段保真且id置0() {
    // 显式窗长：五参构造逐字段保真
    let windowed = AgentProviderRecord::new(
        "自建端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        None,
    );
    assert_eq!(windowed.id, 0, "new 构造 id 恒置 0");
    assert_eq!(windowed.name, "自建端点");
    assert_eq!(windowed.base_url, "https://api.example.com/v1");
    assert_eq!(windowed.api_key, "sk-live-1234567890");
    assert_eq!(
        windowed.models,
        tiers("m-high", "m-medium", "m-low"),
        "三档 models 逐字段保真（PartialEq）"
    );
    assert_eq!(
        windowed.context_length,
        Some(200_000),
        "context_length 逐字段保真（None = 未配置语义入存储层）"
    );

    // 未配置：None 语义入列（不落 0 / 128000 字面）
    let record = AgentProviderRecord::new(
        "自建端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        None,
        None,
    );
    assert_eq!(record.id, 0, "new 构造 id 恒置 0");
    assert_eq!(record.context_length, None, "未配置 None 原样承载");

    // Clone / PartialEq 保真
    let cloned = record.clone();
    assert_eq!(cloned, record, "Clone 后逐字段相等");
    assert_ne!(cloned, windowed, "context_length 双态记录可区分");
}

#[test]
fn provider手写遮蔽debug输出api_key位为末三字符遮蔽形态_全文不含明文key() {
    let record = AgentProviderRecord::new(
        "遮蔽回归".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        None,
        None,
    );

    let debug_text = format!("{record:?}");

    // 手写遮蔽 Debug：api_key 位呈现 sk-***abc 形态（前缀掩码 + 末 3 字符）
    assert!(
        debug_text.contains("sk-***890"),
        "Debug 输出 api_key 位为「sk-*** + 末 3 字符」遮蔽形态，实际: {debug_text}"
    );
    // 结构保证明文不进日志：完整 key 全文不出现
    assert!(
        !debug_text.contains("sk-live-1234567890"),
        "Debug 输出不得含 api_key 明文，实际: {debug_text}"
    );
    // 结构体名与字段名在位（字段面与 derive 形态对齐，仅 api_key 位遮蔽）
    assert!(debug_text.contains("AgentProviderRecord"));
    assert!(debug_text.contains("api_key"));
    assert!(debug_text.contains("base_url"));
}

#[test]
fn provider遮蔽debug在api_key空串或长度不足3字符时恒sk三星号全遮蔽兜底() {
    for api_key in ["", "a", "ab", "abc"] {
        let record = AgentProviderRecord::new(
            "过短兜底".to_owned(),
            AgentProviderProtocol::Openai,
            "https://api.example.com/v1".to_owned(),
            api_key.to_owned(),
            tiers("h", "m", "l"),
            None,
            None,
        );

        let debug_text = format!("{record:?}");

        assert!(
            debug_text.contains("sk-***"),
            "api_key={api_key:?} 过短时 Debug 恒含 sk-*** 掩码，实际: {debug_text}"
        );
        // 全遮蔽兜底：api_key 位恒为纯掩码（无末 3 字符回显，防 sk-***abc 恰为
        // 原文泄露——恰 3 字符时回显后缀即泄露原文）
        assert!(
            debug_text.contains("api_key: \"sk-***\""),
            "api_key={api_key:?} 过短时 api_key 位恒为 sk-*** 全遮蔽，实际: {debug_text}"
        );
    }
}

#[test]
fn provider构造特殊字符字段clone与partial_eq保真且models三档全空串构造合法() {
    let record = AgentProviderRecord::new(
        "名 字 中文 🎉 \"引号\"\n换行".to_owned(),
        AgentProviderProtocol::Openai,
        "https://例子.测试/v1 🚀".to_owned(),
        "带 空格 的 \"key\" 🎉\n".to_owned(),
        tiers("", "", ""),
        None,
        None,
    );

    // 模型层不做字段校验：三档全空串构造合法（校验单点在 store）
    assert_eq!(record.models.high, "");
    assert_eq!(record.models.medium, "");
    assert_eq!(record.models.low, "");

    let cloned = record.clone();
    assert_eq!(cloned, record, "特殊字符字段 Clone / PartialEq 保真");
}

/// provider 记录的 native_model 内存往返（默认 bincode codec，不经 db 文件）。
fn provider_roundtrip(record: &AgentProviderRecord) -> AgentProviderRecord {
    let bytes = native_model::encode(record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("native_model decode 应成功");
    assert_eq!(
        version, 5,
        "native_model 版本封装为 version 5（efforts sibling 列演进落位）"
    );
    decoded
}

#[test]
fn provider嵌装往返v3含context_length双态逐字段相等() {
    for context_length in [Some(200_000u64), None] {
        let record = AgentProviderRecord::new(
            "往返回归".to_owned(),
            AgentProviderProtocol::Openai,
            "https://api.example.com/v1".to_owned(),
            "sk-live-1234567890".to_owned(),
            tiers("m-high", "m-medium", "m-low"),
            context_length,
            None,
        );

        let decoded = provider_roundtrip(&record);

        assert_eq!(
            decoded, record,
            "provider 记录（含三档 models + context_length {context_length:?}）往返逐字段相等"
        );
        assert_eq!(
            decoded.context_length, context_length,
            "context_length 双态经编解码不漂移"
        );
    }
}

#[test]
fn provider记录编解码版本断言2() {
    // envelope 版本演进落位：v3 编码载荷按 v3 解出（版本头 = 3）
    let record = AgentProviderRecord::new(
        "版本头".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        None,
    );
    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (_decoded, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("native_model decode 应成功");
    assert_eq!(
        version, 5,
        "native_model 版本封装为 version 5（efforts 列）"
    );
}

#[test]
fn 存量v1行经版本机制升级读入且context_length置none() {
    // v1 历史形态（无 context_length 列，仅升级链解码目标）
    let legacy = AgentProviderRecordV1 {
        id: 9,
        name: "存量供应".to_owned(),
        base_url: "https://legacy.example.com/v1".to_owned(),
        api_key: "sk-legacy-1234567890".to_owned(),
        models: tiers("v1-high", "v1-medium", "v1-low"),
    };
    let legacy_bytes = native_model::encode(&legacy).expect("encode v1 应成功");
    // v1 载荷以 v1 模型解出（版本机制识别 id=5 + version=1）
    let (legacy_decoded, legacy_version) =
        native_model::decode::<AgentProviderRecordV1>(legacy_bytes.clone())
            .expect("v1 载荷可按 v1 模型解码");
    assert_eq!(legacy_version, 1, "存量形态封装为 version 1");
    assert_eq!(legacy_decoded, legacy, "v1 载荷按 v1 解码逐字段相等");

    // 同一载荷经版本机制逐级自动升级至当前形态：context_length = None（旧记录
    // 缺列读兼容，v3→v4 先例同型），五字段原值保留
    let (upgraded, version) =
        native_model::decode::<AgentProviderRecord>(legacy_bytes).expect("v1 载荷应逐级升级");
    assert_eq!(
        version, 1,
        "decode 返回载荷头版本（升级链源版本）；升级由值面承载（下方逐字段）"
    );
    assert_eq!(upgraded.id, 9, "id 保留");
    assert_eq!(upgraded.name, "存量供应");
    assert_eq!(upgraded.base_url, "https://legacy.example.com/v1");
    assert_eq!(upgraded.api_key, "sk-legacy-1234567890");
    assert_eq!(upgraded.models, tiers("v1-high", "v1-medium", "v1-low"));
    assert_eq!(
        upgraded.context_length, None,
        "升级读入 context_length = None（未配置语义）"
    );
}

#[test]
fn v1_from双向upgrade补none与downgrade丢新字段无损() {
    // upgrade：V1 → 记录，补 context_length = None
    let legacy = AgentProviderRecordV1 {
        id: 3,
        name: "双向供应".to_owned(),
        base_url: "https://api.example.com/v1".to_owned(),
        api_key: "sk-live-1234567890".to_owned(),
        models: tiers("h", "m", "l"),
    };
    // 逐级链：v1 → v2（补 context_length）→ v3（补 protocol / max_tokens）→ v4
    // （补 web_search），无跳级 `From`（`ExploreRecord` V1 → V4 先例）
    let upgraded = AgentProviderRecord::from(AgentProviderRecordV4::from(
        AgentProviderRecordV3::from(AgentProviderRecordV2::from(legacy.clone())),
    ));
    assert_eq!(
        upgraded.context_length, None,
        "升级补 context_length = None（缺列读兼容）"
    );
    assert_eq!(upgraded.id, legacy.id);
    assert_eq!(upgraded.name, legacy.name);
    assert_eq!(upgraded.base_url, legacy.base_url);
    assert_eq!(upgraded.api_key, legacy.api_key);
    assert_eq!(upgraded.models, legacy.models);

    // downgrade：记录 → V1，丢新字段无损（五字段原形还原；id / name 对齐后比较）
    let mut record = AgentProviderRecord::new(
        "双向供应".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("h", "m", "l"),
        Some(200_000),
        None,
    );
    record.id = legacy.id;
    // 逆序逐级链：v4 → v3（丢 web_search）→ v2（丢 protocol / max_tokens）→ v1
    // （丢 context_length）
    let downgraded = AgentProviderRecordV1::from(AgentProviderRecordV2::from(
        AgentProviderRecordV3::from(AgentProviderRecordV4::from(record)),
    ));
    assert_eq!(downgraded, legacy, "降级还原五字段原形（新字段丢弃无损）");
}

#[test]
fn provider遮蔽debug补context_length位且api_key位仍遮蔽() {
    let record = AgentProviderRecord::new(
        "窗长遮蔽".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        None,
    );

    let debug_text = format!("{record:?}");

    // 字段清单对齐：context_length 字段位在 Debug 输出（含值）
    assert!(
        debug_text.contains("context_length: Some(200000)"),
        "Debug 输出含 context_length 字段位，实际: {debug_text}"
    );
    // api_key 位仍为遮蔽形态（明文不进 Debug，新字段不破坏既有遮蔽）
    assert!(debug_text.contains("sk-***890"));
    assert!(!debug_text.contains("sk-live-1234567890"));

    // None 形态同在位
    let none_record = AgentProviderRecord::new(
        "缺列遮蔽".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        None,
        None,
    );
    assert!(
        format!("{none_record:?}").contains("context_length: None"),
        "None 形态 context_length 位在 Debug 输出"
    );
}

#[test]
fn provider_serde线格式含context_length键且null与缺席均解为none() {
    let record = AgentProviderRecord::new(
        "线窗长".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        None,
    );
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(
        value["contextLength"],
        serde_json::json!(200_000),
        "serde camelCase 线格式含 contextLength 键"
    );

    // null 形态：解为 None
    let none_record = AgentProviderRecord::new(
        "线缺列".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        None,
        None,
    );
    let none_value = serde_json::to_value(&none_record).expect("序列化应成功");
    assert_eq!(none_value["contextLength"], serde_json::Value::Null);
    let none_back: AgentProviderRecord =
        serde_json::from_value(none_value.clone()).expect("反序列化成功");
    assert_eq!(none_back.context_length, None, "null 解为 None");

    // 缺席形态：serde default 承接（缺列读兼容的 serde 半边）
    let mut absent = none_value.clone();
    absent
        .as_object_mut()
        .expect("object 形态")
        .remove("contextLength");
    let absent_back: AgentProviderRecord =
        serde_json::from_value(absent).expect("缺席键反序列化成功");
    assert_eq!(
        absent_back.context_length, None,
        "缺席键经 serde default 解为 None（旧线格式读兼容）"
    );
    assert_eq!(absent_back, none_record, "缺席与 null 两形态等价 None");
}

#[test]
fn instance记录往返engine两变体与provider_id两态option语义经编解码不漂移() {
    for engine in [AgentEngineKind::Cli, AgentEngineKind::Sdk] {
        for provider_id in [None, Some(42)] {
            let record = AgentInstanceRecord::new(format!("实例-{engine:?}"), engine, provider_id);

            let bytes = native_model::encode(&record).expect("native_model encode 应成功");
            let (decoded, version) = native_model::decode::<AgentInstanceRecord>(bytes)
                .expect("native_model decode 应成功");
            assert_eq!(version, 2, "native_model 版本封装为 version 2");
            assert_eq!(decoded, record, "instance 记录往返保真");
            assert_eq!(
                decoded.provider_id, provider_id,
                "Option 语义经编解码不漂移（None / Some 两态）"
            );
        }
    }
}

#[test]
fn instance构造new恒id0且engine两变体与provider_id两态逐字段保真() {
    let cli_agent = AgentInstanceRecord::new("cli-甲".to_owned(), AgentEngineKind::Cli, None);
    assert_eq!(cli_agent.id, 0, "new 构造 id 恒置 0");
    assert_eq!(cli_agent.name, "cli-甲");
    assert_eq!(cli_agent.engine, AgentEngineKind::Cli);
    assert_eq!(cli_agent.provider_id, None, "cli 臂 provider 可空透传");

    let sdk_agent = AgentInstanceRecord::new("sdk-乙".to_owned(), AgentEngineKind::Sdk, Some(7));
    assert_eq!(sdk_agent.id, 0);
    assert_eq!(sdk_agent.engine, AgentEngineKind::Sdk);
    assert_eq!(sdk_agent.provider_id, Some(7), "provider_id Some 两态透传");

    // Clone / PartialEq 保真
    assert_eq!(sdk_agent.clone(), sdk_agent);
    assert_ne!(cli_agent, sdk_agent, "两形态记录不等");
}

#[test]
fn instance_v1升级v2丢弃默认标记且其余字段原样() {
    let legacy = crate::model::AgentInstanceRecordV1 {
        id: 9,
        name: "存量实例".to_owned(),
        engine: AgentEngineKind::Sdk,
        provider_id: Some(42),
        is_default: true,
    };
    let upgraded: AgentInstanceRecord = legacy.clone().into();
    assert_eq!(
        upgraded,
        AgentInstanceRecord {
            id: 9,
            name: "存量实例".to_owned(),
            engine: AgentEngineKind::Sdk,
            provider_id: Some(42),
        },
        "升级丢 is_default、其余字段逐字段原样"
    );

    let downgraded: crate::model::AgentInstanceRecordV1 = upgraded.into();
    assert!(!downgraded.is_default, "降级半边默认标记以 false 占位");
    assert_eq!(downgraded.id, 9);
    assert_eq!(downgraded.name, "存量实例");
}

#[test]
fn 管理记录serde线格式键名为小驼峰且engine出线cli与sdk串值() {
    let provider = AgentProviderRecord::new(
        "线格式".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        None,
        None,
    );
    let provider_value = serde_json::to_value(&provider).expect("serde 序列化应成功");
    assert_eq!(provider_value["name"], serde_json::json!("线格式"));
    assert_eq!(
        provider_value["baseUrl"],
        serde_json::json!("https://api.example.com/v1")
    );
    assert_eq!(
        provider_value["apiKey"],
        serde_json::json!("sk-live-1234567890")
    );
    assert_eq!(
        provider_value["models"]["high"],
        serde_json::json!("m-high")
    );
    assert_eq!(
        provider_value["models"]["medium"],
        serde_json::json!("m-medium")
    );
    assert_eq!(provider_value["models"]["low"], serde_json::json!("m-low"));

    let instance = AgentInstanceRecord::new("线格式实例".to_owned(), AgentEngineKind::Sdk, Some(7));
    let instance_value = serde_json::to_value(&instance).expect("serde 序列化应成功");
    assert_eq!(instance_value["engine"], serde_json::json!("sdk"));
    assert_eq!(instance_value["providerId"], serde_json::json!(7));
    assert!(
        instance_value.get("isDefault").is_none(),
        "默认选择不在 agent 记录出线面（workspace 维度独立命令）"
    );

    let cli = AgentInstanceRecord::new("线格式cli".to_owned(), AgentEngineKind::Cli, None);
    let cli_value = serde_json::to_value(&cli).expect("serde 序列化应成功");
    assert_eq!(
        cli_value["engine"],
        serde_json::json!("cli"),
        "engine 出线 \"cli\""
    );
    assert_eq!(cli_value["providerId"], serde_json::json!(null));

    // 反序列化 roundtrip 一致（线格式双向受控）
    let provider_back: AgentProviderRecord =
        serde_json::from_value(provider_value).expect("反序列化成功");
    assert_eq!(provider_back, provider);
    let instance_back: AgentInstanceRecord =
        serde_json::from_value(instance_value).expect("反序列化成功");
    assert_eq!(instance_back, instance);
}

#[test]
fn serde线格式非法engine串反序列化err() {
    // 受控值域拒绝：非 "cli"/"sdk" 串反序列化 Err（与既有三枚举线格式口径同型）
    let result = serde_json::from_value::<AgentEngineKind>(serde_json::json!("yolo"));
    assert!(result.is_err(), "非法 engine 串应 Err，实际: {result:?}");
}

// ---------------------------------------------------------------------------
// change 流程状态四模型（desktop-change-state-store）：打包键自然序 / 十六
// 进制 serde 出线 / 注册面零改动覆盖 / 缺省构造与 native_model 往返。纯内存
// 构造 + tempfile 真实 workspace db 注册（Env 装置先例，进程边界用真实临时
// 实例不 mock）；native_model 编解码自身语义不逐项验证（库语义），只测自研
// 打包键与注册面。
// ---------------------------------------------------------------------------

/// checklist 检查项 fixture（item / pass / evidence 三面可区分）。
fn checklist_item(item: &str, pass: bool) -> ChecklistItem {
    ChecklistItem {
        item: item.to_owned(),
        pass,
        evidence: format!("证据-{item}"),
    }
}

#[test]
fn checklist打包键同phase_id下item_index升序则item_key严格递增() {
    // 主键自然序 = item_index 升序 = evaluator 输出序（AC-1 打包键序半边）：
    // 高 64 位 phase_id 恒一致，序完全由低 64 位 item_index 决定
    let keys: Vec<u128> = (0..6u32)
        .map(|item_index| {
            ChecklistItemRecord::new(
                7,
                item_index,
                checklist_item(&format!("项-{item_index}"), true),
            )
            .item_key
        })
        .collect();

    for pair in keys.windows(2) {
        assert!(
            pair[0] < pair[1],
            "同 phase_id 下 item_index 升序则 item_key 严格递增（大端序字典序 = 数值序）: {keys:?}"
        );
    }
}

#[test]
fn checklist打包键组合不串位_还原往返与跨phase_id隔离() {
    // 打包口径：高 64 位 phase_id、低 64 位 item_index（组装点唯一）
    let packed = pack_checklist_item_key(7, 5);
    assert_eq!(packed & (u64::MAX as u128), 5u128, "低 64 位为 item_index");
    assert_eq!(packed >> 64, 7u128, "高 64 位为 phase_id（组合不串位）");

    // 打包 / 还原往返：(phase_id, item_index) 逐字段一致
    let record = ChecklistItemRecord::new(7, 5, checklist_item("项-5", false));
    assert_eq!(record.item_key, packed, "构造器与打包单点同源");
    assert_eq!(
        record.item_key & (u64::MAX as u128),
        5u128,
        "还原 item_index"
    );
    assert_eq!(record.item_key >> 64, 7u128, "还原 phase_id");

    // 跨 phase_id 隔离：同 item_index 高 64 位互异、低 64 位相等（互不串键）
    let phase_a = pack_checklist_item_key(7, 3);
    let phase_b = pack_checklist_item_key(8, 3);
    assert_ne!(phase_a >> 64, phase_b >> 64, "高 64 位 phase_id 隔离区间");
    assert_eq!(
        phase_a & (u64::MAX as u128),
        phase_b & (u64::MAX as u128),
        "低 64 位同源 item_index"
    );

    // 极值不溢出不回绕：phase_id 高位满幅 + item_index 低 64 位内最大仍保序
    let min = pack_checklist_item_key(0, 0);
    let max = pack_checklist_item_key(i64::MAX, u32::MAX);
    assert!(min < max, "极值组合保序");
    assert_eq!(max >> 64, i64::MAX as u128, "极值高 64 位不回绕");
    assert_eq!(
        max & (u64::MAX as u128),
        u32::MAX as u128,
        "极值低 64 位不回绕"
    );
}

#[test]
fn checklist_item_record_item_key十六进制串serde出线与反向解码往返无损() {
    let record = ChecklistItemRecord::new(7, 5, checklist_item("检查项", true));

    // serde 定制出线：itemKey 为 `{:#034x}` 十六进制字符串（serde_json 无
    // u128 数字面，信封 API 要把记录转 JSON——自研绕法与 event_key 同型）
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(
        value["itemKey"],
        serde_json::json!(format!("{:#034x}", record.item_key)),
        "itemKey 以 34 位（含 0x 前缀）十六进制字符串呈现（合法 JSON、无二进制）"
    );
    assert_eq!(value["phaseId"], serde_json::json!(7), "phaseId 常规数字面");
    assert_eq!(value["item"], serde_json::json!("检查项"));

    // 反向解码往返无损
    let back: ChecklistItemRecord = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, record, "十六进制串出线往返逐字段一致");
}

#[test]
fn 十四模型注册workspace组全覆盖_新id与既有id无冲突_list_models覆盖持衡() {
    let db_dir = tempfile::Builder::new()
        .prefix("store-test-model-registry-")
        .tempdir()
        .expect("创建临时目录失败");

    // 真实 workspace db：id 9 / 10 / 11 / 12 / 13 / 14 / 15 与既有 id
    // （1/2/4/5/6/7/8）无一冲突即打开点注册成功（Models::define 对同
    // id+版本 panic，打开成功即注册面无撞号）；id=3 历史退役空缺不复用（D3）
    let store = Store::open_workspace(&db_dir.path().join("ws.redb"))
        .unwrap_or_else(|e| panic!("open_workspace 应成功（十四模型注册无 id 冲突）: {e}"));

    // 注册面 = 十四模型（workspace 组）：逐类型 id / 版本与本组既有模型、全局组
    // 模型（1 / 5 / 6）全表无重复
    let workspace_group = [
        (
            <crate::model::AgentRunRecord as native_model::Model>::native_model_id(),
            <crate::model::AgentRunRecord as native_model::Model>::native_model_version(),
        ),
        (
            <SessionRecord as native_model::Model>::native_model_id(),
            <SessionRecord as native_model::Model>::native_model_version(),
        ),
        (
            <SessionEventRecord as native_model::Model>::native_model_id(),
            <SessionEventRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::ExploreRecord as native_model::Model>::native_model_id(),
            <crate::model::ExploreRecord as native_model::Model>::native_model_version(),
        ),
        (
            <ChangeRecord as native_model::Model>::native_model_id(),
            <ChangeRecord as native_model::Model>::native_model_version(),
        ),
        (
            <PhaseRecord as native_model::Model>::native_model_id(),
            <PhaseRecord as native_model::Model>::native_model_version(),
        ),
        (
            <ChecklistItemRecord as native_model::Model>::native_model_id(),
            <ChecklistItemRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::StepRecord as native_model::Model>::native_model_id(),
            <crate::model::StepRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::RunRecord as native_model::Model>::native_model_id(),
            <crate::model::RunRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::RunNodeRecord as native_model::Model>::native_model_id(),
            <crate::model::RunNodeRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::RunEdgeRecord as native_model::Model>::native_model_id(),
            <crate::model::RunEdgeRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::SessionPreambleRecord as native_model::Model>::native_model_id(),
            <crate::model::SessionPreambleRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::WorkspaceDefaultAgentRecord as native_model::Model>::native_model_id(),
            <crate::model::WorkspaceDefaultAgentRecord as native_model::Model>::native_model_version(),
        ),
        (
            <crate::model::StoreMetaRecord as native_model::Model>::native_model_id(),
            <crate::model::StoreMetaRecord as native_model::Model>::native_model_version(),
        ),
    ];
    assert_eq!(
        workspace_group.map(|(id, _)| id),
        [2, 7, 8, 4, 9, 10, 11, 12, 13, 16, 17, 19, 20, 15],
        "workspace 组注册：run 执行图节点 / 边两模型入册（id 14 RunStepRecord 退役，\n         id 16/17 增补；本变更 20 = workspace 默认 agent 选择，注册在 store_meta 之前）"
    );
    assert!(
        !workspace_group.iter().any(|(id, _)| *id == 14),
        "RunStepRecord 注册摘除（id 14 退役）"
    );
    assert!(
        !workspace_group.iter().any(|(id, _)| *id == 3),
        "historical id 3 空洞不复用（新模型取现役最大值 + 1）"
    );
    assert!(
        workspace_group.iter().any(|(id, _)| *id == 19),
        "会话系统提示词快照模型入册"
    );
    let mut ids: Vec<u32> = workspace_group
        .iter()
        .map(|(id, _)| *id)
        .chain([
            <WorkspaceRecord as native_model::Model>::native_model_id(),
            <AgentProviderRecord as native_model::Model>::native_model_id(),
            <AgentInstanceRecord as native_model::Model>::native_model_id(),
            <crate::model::NotificationRecord as native_model::Model>::native_model_id(),
            <crate::model::NotificationChannelRecord as native_model::Model>::native_model_id(),
        ])
        .collect();
    ids.sort_unstable();
    let mut deduped = ids.clone();
    deduped.dedup();
    assert_eq!(
        ids, deduped,
        "全册 id 无冲突（既有 1/2/4/5/6/7/8 + 9..17 + 18 通知 + 本变更 19 快照 + 21 渠道配置）"
    );

    // list_models 覆盖持衡：信封注册面每模型一行即可浏览（run 执行图三模型
    // 入册；空库计数 0 也列出；标记模型无查看面需求，不入注册表）
    let models = store.list_models().unwrap();
    assert_eq!(
        models
            .iter()
            .map(|model| model.name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "agent_run",
            "session",
            "session_event",
            "explore",
            "change",
            "phase",
            "checklist_item",
            "step",
            "run",
            "run_node",
            "run_edge",
            "session_preamble",
            "workspace_default_agent"
        ],
        "workspace 组信封注册面恰十三行（登记面 additive：默认 agent 选择表为末项）"
    );
    assert!(
        models.iter().all(|model| model.count == 0),
        "空库全部计数 0（注册面覆盖先于任何写入）"
    );
}

#[test]
fn phase_record_v2缺省构造三槽位与start_at与backtrack全none可落且往返保真() {
    // 缺省构造合法：三会话槽位 / start_at / backtrack 字段全 None（native_model
    // 平直字段无 flatten、默认 bincode——D3 附加约束的编译锚定）；归属列
    // change_id（10:v2 换锚）往返保真
    let record = PhaseRecord {
        id: 11,
        change_id: "chg-demo".to_owned(),
        phase: "proposal".to_owned(),
        attempt: 1,
        verdict: Verdict::Pass,
        report: "评估报告".to_owned(),
        skipped: false,
        stale: false,
        backtrack_to: None,
        backtrack_reason: None,
        executor_session_id: None,
        evaluator_session_id: None,
        decision_session_id: None,
        start_at: None,
        timestamp: 1727000000000,
    };

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<PhaseRecord>(bytes).expect("native_model decode 应成功");

    assert_eq!(
        version, 2,
        "native_model 10:v2 版本封装（归属列换锚 change_id）"
    );
    assert_eq!(
        decoded, record,
        "缺省构造记录往返逐字段相等（None 槽位不漂移）"
    );
    assert_eq!(decoded.change_id, "chg-demo", "归属列 change_id 往返保真");
}

/// StepRecord v2 往返（12:v2 归属列换锚）：id 主键 + change_id / run_id 归属列
/// 与七值步种逐字段保真。
#[test]
fn step_record_v2_change_id归属列往返逐字段保真() {
    let command = workflow::state::StepCommand {
        run_id: "run-1727000000000".to_owned(),
        change_id: "chg-step".to_owned(),
        step_kind: workflow::state::StepKind::PhaseNext,
        status: "ok".to_owned(),
        summary: "轮次推进".to_owned(),
        reference: Some("checks/reports".to_owned()),
        timestamp: 1_727_000_000_000,
    };
    let record = crate::model::StepRecord::new(&command);

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) = native_model::decode::<crate::model::StepRecord>(bytes)
        .expect("native_model decode 应成功");

    assert_eq!(
        version, 2,
        "native_model 12:v2 版本封装（归属列 change_id）"
    );
    assert_eq!(decoded, record, "StepRecord 往返逐字段相等");
    assert_eq!(decoded.change_id, "chg-step", "归属列 change_id 往返保真");
    assert_eq!(decoded.run_id, "run-1727000000000");
    assert_eq!(decoded.reference.as_deref(), Some("checks/reports"));
}

#[test]
fn checklist_item_record_native_model往返版本1逐字段保真() {
    // 独立版本链：checklist 子行与 PhaseRecord 解耦（evidence 长文本演进面）；
    // 本变更零触点——11:v1 持衡
    let record = ChecklistItemRecord::new(7, 2, checklist_item("往返检查项", false));

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<ChecklistItemRecord>(bytes).expect("native_model decode 应成功");

    assert_eq!(version, 1, "native_model 11:v1 版本封装（零改动）");
    assert_eq!(decoded, record, "打包键与三面载荷往返逐字段相等");
    assert_eq!(decoded.phase_id, 7, "二级索引列往返保真");
    assert!(!decoded.pass);
}

// ---------------------------------------------------------------------------
// ChangeRecord v3（身份锚换 id / test-design AC-1 · AC-8 模型面；9:v2 → 9:v3）：
// id 主键 + name 普通属性回环 / 身份面（同 name 异 id 合法不相等）/ new 携 id
// 构造 / 表名版本段公式锚。v1 解码链（`ChangeRecordV1` 与双向 `From`）随身份
// 换锚整体退役——旧形态数据零 decode 路径（D5：不可达或整体丢弃）。
// ---------------------------------------------------------------------------

use crate::model::{
    ChangeRecord, ChangeRecordV3, ChangeRecordV4, ExploreRecord, ExploreRecordV1, ExploreRecordV2,
    ExploreRecordV3,
};
use workflow::state::ChangeStatus;

// ---------------------------------------------------------------------------
// explore / change 模型 v3 / v4（desktop-test-only-flow）：explore 新增
// `workflow_type` 字段面（v2 → v3 decode-only 升级，缺列读出默认
// `"requirement"`）+ 升级链双向 `From`（v1 ⇄ v2 ⇄ v3）。
// ---------------------------------------------------------------------------

/// ExploreRecord v4 回环：title / workflow_type 两态（requirement 与
/// test-only）/ promoted_to 两态 / session_id 两态构造 → encode / decode 往返逐字段相等
///（版本头 = 4）。
#[test]
fn explore_record_v4回环_session_id两态逐字段相等() {
    for (workflow_type, promoted_to, session_id) in [
        ("requirement", None, None),
        (
            "test-only",
            Some("0198f7a0-0000-7000-8000-0000000000c9".to_owned()),
            Some("ses-3-1727000000000".to_owned()),
        ),
    ] {
        let record = ExploreRecord {
            id: 7,
            root: r"C:\ws\alpha".to_owned(),
            name: "api-retry".to_owned(),
            title: "接口重试策略".to_owned(),
            workflow_type: workflow_type.to_owned(),
            promoted_to: promoted_to.clone(),
            session_id: session_id.clone(),
            created_at: 1_727_000_000_000,
            updated_at: 1_727_000_090_000,
        };
        let bytes = native_model::encode(&record).expect("encode v4 应成功");
        let (decoded, version) =
            native_model::decode::<ExploreRecord>(bytes).expect("decode v4 应成功");
        assert_eq!(
            version, 4,
            "ExploreRecord 4:v4 版本头（session_id 字段面入册）"
        );
        assert_eq!(
            decoded, record,
            "v4 往返逐字段相等（workflow_type {workflow_type} / promoted_to {promoted_to:?} / session_id {session_id:?}）"
        );
        assert_eq!(decoded.id, 7, "id 主键往返保真（身份锚）");
        assert_eq!(decoded.name, "api-retry", "name 寻址键往返保真");
        assert_eq!(decoded.title, "接口重试策略", "title 独立字段往返保真");
        assert_eq!(
            decoded.workflow_type, workflow_type,
            "workflow_type 两态往返保真"
        );
        assert_eq!(decoded.promoted_to, promoted_to, "promoted_to 两态保真");
        assert_eq!(decoded.session_id, session_id, "session_id 两态保真");
    }
}

/// ExploreRecord V2 → V3 → V4 decode-only 升级：V2 形态记录 encode → 以 V4
/// 解码 → `workflow_type == "requirement"`、`session_id == None`（缺列读出默认），
/// 其余字段逐字直透；零 `migrate` 调用。
#[test]
fn explore_record_v2到v4_decode_only升级_workflow_type与session_id默认() {
    for promoted_to in [
        None,
        Some("0198f7a0-0000-7000-8000-0000000000d1".to_owned()),
    ] {
        let legacy = ExploreRecordV2 {
            id: 5,
            root: r"C:\ws\v2".to_owned(),
            name: "v2-topic".to_owned(),
            title: "存量标题".to_owned(),
            promoted_to: promoted_to.clone(),
            created_at: 1_700_000_000_000,
            updated_at: 1_710_000_000_000,
        };
        let legacy_bytes = native_model::encode(&legacy).expect("encode v2 应成功");
        // v2 载荷以 v2 模型解码逐字段相等（历史形态读出不变）
        let (legacy_decoded, legacy_version) =
            native_model::decode::<ExploreRecordV2>(legacy_bytes.clone()).expect("v2 解码应成功");
        assert_eq!(legacy_version, 2, "存量形态封装为 version 2");
        assert_eq!(legacy_decoded, legacy, "v2 载荷按 v2 解码逐字段相等");

        // 同一载荷经版本机制透明升级为 v4（零 migrate 调用）
        let (upgraded, version) =
            native_model::decode::<ExploreRecord>(legacy_bytes).expect("v2 载荷应升级为 v4");
        assert_eq!(version, 2, "decode 返回载荷头版本（升级链源版本）");
        assert_eq!(
            upgraded.workflow_type, "requirement",
            "缺列读兼容：存量记录读出默认 requirement（零迁移）"
        );
        assert_eq!(upgraded.session_id, None, "session_id 缺列读出默认 None");
        assert_eq!(upgraded.title, "存量标题", "title 直透（v2 已有列）");
        assert_eq!(upgraded.promoted_to, promoted_to, "promoted_to 直透");
        assert_eq!(upgraded.id, legacy.id, "id 主键逐字一致");
        assert_eq!(upgraded.root, legacy.root, "root 归属逐字一致");
        assert_eq!(upgraded.name, legacy.name, "name 寻址键逐字一致");
        assert_eq!(
            upgraded.created_at, legacy.created_at,
            "created_at 逐字一致"
        );
        assert_eq!(
            upgraded.updated_at, legacy.updated_at,
            "updated_at 逐字一致"
        );
        // 升级形态回环无损（v4 编码 → v4 解码）
        let round_trip = native_model::encode(&upgraded).expect("升级形态 encode 应成功");
        let (again, again_version) =
            native_model::decode::<ExploreRecord>(round_trip).expect("v4 回环解码应成功");
        assert_eq!(again_version, 4);
        assert_eq!(again, upgraded, "升级形态再编码回环逐字段相等");
    }
}

/// ExploreRecord native_model 元数据（边界）：`version = 4` 且升级链
/// `from = ExploreRecordV3`；物表名版本段随之升为 `4_4_id`（旧表 4_3_id 对新
/// 读面不可见）。
#[test]
fn explore_record_v4元数据_版本升四且升级链自v3() {
    assert_eq!(
        (
            <ExploreRecord as native_model::Model>::native_model_id(),
            <ExploreRecord as native_model::Model>::native_model_version()
        ),
        (4, 4),
        "ExploreRecord 4:v4（新增 session_id 列）"
    );
    assert_eq!(
        (
            <ExploreRecordV3 as native_model::Model>::native_model_id(),
            <ExploreRecordV3 as native_model::Model>::native_model_version()
        ),
        (4, 3),
        "中转形态 ExploreRecordV3 4:v3 入升级链"
    );
    assert_eq!(
        (
            <ExploreRecordV2 as native_model::Model>::native_model_id(),
            <ExploreRecordV2 as native_model::Model>::native_model_version()
        ),
        (4, 2),
        "中转形态 ExploreRecordV2 4:v2 入升级链"
    );
    assert_eq!(
        (
            <ExploreRecordV1 as native_model::Model>::native_model_id(),
            <ExploreRecordV1 as native_model::Model>::native_model_version()
        ),
        (4, 1),
        "链首 ExploreRecordV1 4:v1"
    );

    // 升级链 V1 → V2 → V3 → V4 全程可解码（逐跳 version 头可辨）
    let v1 = ExploreRecordV1 {
        id: 1,
        root: r"C:\ws\chain".to_owned(),
        name: "chain-topic".to_owned(),
        created_at: 1,
        updated_at: 2,
    };
    let (as_v2, v2_version) = native_model::decode::<ExploreRecordV2>(
        native_model::encode(&v1).expect("encode v1 应成功"),
    )
    .expect("v1 → v2 应可解码");
    assert_eq!(v2_version, 1, "解码返回源载荷版本");
    assert_eq!(as_v2.title, "chain-topic", "v1 → v2：title 兜底 name");
    assert_eq!(as_v2.promoted_to, None);

    let (as_v3, v3_version) = native_model::decode::<ExploreRecordV3>(
        native_model::encode(&as_v2).expect("encode v2 应成功"),
    )
    .expect("v2 → v3 应可解码");
    assert_eq!(v3_version, 2);
    assert_eq!(
        as_v3.workflow_type, "requirement",
        "升级链读出默认 requirement"
    );
    assert_eq!(as_v3.title, "chain-topic");

    let (as_v4, v4_version) = native_model::decode::<ExploreRecord>(
        native_model::encode(&as_v3).expect("encode v3 应成功"),
    )
    .expect("v3 → v4 应可解码");
    assert_eq!(v4_version, 3);
    assert_eq!(as_v4.workflow_type, "requirement");
    assert_eq!(
        as_v4.session_id, None,
        "升级链末端 session_id = None（缺列读兼容）"
    );
    assert_eq!(as_v4.title, "chain-topic");
    assert_eq!(as_v4.id, 1);
}

/// From<ExploreRecord> for ExploreRecordV2（边界）：降级半边形经 V3 中转丢弃
/// `session_id` 与 `workflow_type`，其余字段逐字一致（只保升级语义真实性，降级形态不作数据
/// 承诺）；降级后升级回来 workflow_type 归默认 `"requirement"`、session_id 归 None。
#[test]
fn explore_record_v4到v2降级半边经v3中转丢弃session_id与workflow_type() {
    let record = ExploreRecord {
        id: 11,
        root: r"C:\ws\down".to_owned(),
        name: "down-grade".to_owned(),
        title: "降级样本".to_owned(),
        workflow_type: "test-only".to_owned(),
        promoted_to: Some("chg-9".to_owned()),
        session_id: Some("ses-1-1700000000000".to_owned()),
        created_at: 1_727_000_000_000,
        updated_at: 1_727_000_080_000,
    };
    let downgraded = ExploreRecordV2::from(ExploreRecordV3::from(record.clone()));
    assert_eq!(downgraded.id, record.id);
    assert_eq!(downgraded.root, record.root);
    assert_eq!(downgraded.name, record.name);
    assert_eq!(downgraded.title, record.title);
    assert_eq!(downgraded.promoted_to, record.promoted_to);
    assert_eq!(downgraded.created_at, record.created_at);
    assert_eq!(downgraded.updated_at, record.updated_at);

    // 再降一跳：v2 → v1 丢弃 title / promoted_to
    let oldest = ExploreRecordV1::from(downgraded);
    assert_eq!(oldest.id, record.id);
    assert_eq!(oldest.name, record.name);
    assert_eq!(oldest.created_at, record.created_at);
    assert_eq!(oldest.updated_at, record.updated_at);

    // 升级回来：workflow_type 归默认 requirement、session_id 归 None（降级不保）
    let round_trip = ExploreRecord::from(ExploreRecordV3::from(ExploreRecordV2::from(
        ExploreRecordV1 {
            id: record.id,
            root: record.root.clone(),
            name: record.name.clone(),
            created_at: record.created_at,
            updated_at: record.updated_at,
        },
    )));
    assert_eq!(
        round_trip.workflow_type, "requirement",
        "降级丢弃后升级归默认 requirement"
    );
    assert_eq!(
        round_trip.session_id, None,
        "降级丢弃后升级 session_id 归 None"
    );
    assert_eq!(
        round_trip.title, record.name,
        "降级丢弃后升级兜底 title = name"
    );
    assert_eq!(
        round_trip.promoted_to, None,
        "降级丢弃后升级 promoted_to = None"
    );
}

/// ExploreRecordV2 历史形态（边界 / AC-9）：v2 恰七字段（无 `workflow_type`）；
/// `From<ExploreRecordV1>` 平移 title = name、promoted_to = None，其余字段直透。
#[test]
fn explore_record_v2历史形态七字段无workflow_type() {
    let v1 = ExploreRecordV1 {
        id: 9,
        root: r"C:\ws\hist".to_owned(),
        name: "hist-topic".to_owned(),
        created_at: 1_600_000_000_000,
        updated_at: 1_600_000_500_000,
    };
    let v2 = ExploreRecordV2::from(v1.clone());

    assert_eq!(v2.id, v1.id);
    assert_eq!(v2.root, v1.root);
    assert_eq!(v2.name, v1.name);
    assert_eq!(v2.title, v1.name, "v1 → v2：title 兜底 name");
    assert_eq!(v2.promoted_to, None, "v1 → v2：promoted_to 空起步");
    assert_eq!(v2.created_at, v1.created_at);
    assert_eq!(v2.updated_at, v1.updated_at);

    // v2 有 title / promoted_to、无 workflow_type：以 v2 解码读出的字段面即七字段
    let bytes = native_model::encode(&v2).expect("encode v2 应成功");
    let value = serde_json::to_value(&v2).expect("v2 出线应成功");
    let keys: Vec<String> = value
        .as_object()
        .expect("v2 线形应为对象")
        .keys()
        .cloned()
        .collect();
    assert_eq!(keys.len(), 7, "v2 恰七字段，实际: {keys:?}");
    assert!(
        !keys.iter().any(|key| key == "workflowType"),
        "v2 无 workflow_type 列（版本演进事实）"
    );
    let (back, version) = native_model::decode::<ExploreRecordV2>(bytes).expect("v2 回环应成功");
    assert_eq!(version, 2);
    assert_eq!(back, v2, "v2 回环逐字段相等");
}

/// ExploreRecord V1 → V4 decode-only 升级：V1 形态记录 encode → 以当前
/// 形态解码 → `title == name`、`promoted_to == None`、`workflow_type ==
/// "requirement"`、`session_id == None`、其余字段逐字一致；零 `migrate` 调用
///（升级由 native_model `from` 链 V1 → V2 → V3 → V4 在读取时透明完成）。
#[test]
fn explore_record_v1到v4_decode_only升级_title兜底name且零迁移() {
    let legacy = ExploreRecordV1 {
        id: 3,
        root: r"C:\ws\legacy".to_owned(),
        name: "legacy-topic".to_owned(),
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_500_000,
    };
    let legacy_bytes = native_model::encode(&legacy).expect("encode v1 应成功");
    // v1 载荷以 v1 模型解码逐字段相等
    let (legacy_decoded, legacy_version) =
        native_model::decode::<ExploreRecordV1>(legacy_bytes.clone()).expect("v1 解码应成功");
    assert_eq!(legacy_version, 1, "存量形态封装为 version 1");
    assert_eq!(legacy_decoded, legacy, "v1 载荷按 v1 解码逐字段相等");

    // 同一载荷经版本机制透明升级为 v4（零 migrate 调用）
    let (upgraded, version) =
        native_model::decode::<ExploreRecord>(legacy_bytes).expect("v1 载荷应升级为 v4");
    assert_eq!(version, 1, "decode 返回载荷头版本（升级链源版本）");
    assert_eq!(
        upgraded.title, upgraded.name,
        "升级半边补 title = name（旧记录无标题列，展示语义与现状一致）"
    );
    assert_eq!(upgraded.title, "legacy-topic");
    assert_eq!(
        upgraded.promoted_to, None,
        "升级半边 promoted_to = None（草稿态）"
    );
    assert_eq!(
        upgraded.workflow_type, "requirement",
        "升级末端 workflow_type = requirement（缺列读兼容）"
    );
    assert_eq!(
        upgraded.session_id, None,
        "升级末端 session_id = None（缺列读兼容）"
    );
    assert_eq!(upgraded.id, legacy.id, "id 主键逐字一致");
    assert_eq!(upgraded.root, legacy.root, "root 归属逐字一致");
    assert_eq!(upgraded.name, legacy.name, "name 寻址键逐字一致");
    assert_eq!(
        upgraded.created_at, legacy.created_at,
        "created_at 逐字一致"
    );
    assert_eq!(
        upgraded.updated_at, legacy.updated_at,
        "updated_at 逐字一致"
    );
}

/// ExploreRecord V2 → V1 降级半边（边界）：双向 `From` 的降级方向丢弃
/// `title` / `promoted_to`，剩余字段逐字一致（运行时无降级读取路径，仅
/// native_model `from` 属性的语义完备性）。
#[test]
fn explore_record_v2到v1降级半边丢弃新字段() {
    let record = ExploreRecord {
        id: 11,
        root: r"C:\ws\down".to_owned(),
        name: "down-grade".to_owned(),
        title: "降级样本".to_owned(),
        workflow_type: "requirement".to_owned(),
        promoted_to: Some("chg-9".to_owned()),
        session_id: None,
        created_at: 1_727_000_000_000,
        updated_at: 1_727_000_080_000,
    };
    let v2 = ExploreRecordV2::from(ExploreRecordV3::from(record.clone()));
    let downgraded = ExploreRecordV1::from(v2);
    assert_eq!(downgraded.id, record.id);
    assert_eq!(downgraded.root, record.root);
    assert_eq!(downgraded.name, record.name);
    assert_eq!(downgraded.created_at, record.created_at);
    assert_eq!(downgraded.updated_at, record.updated_at);
    // 再升级回来：新字段按升级语义兜底（title = name、promoted_to = None、
    // workflow_type = requirement、session_id = None）
    let round_trip = ExploreRecord::from(ExploreRecordV3::from(ExploreRecordV2::from(downgraded)));
    assert_eq!(
        round_trip.title, record.name,
        "降级丢弃后升级兜底 title = name"
    );
    assert_eq!(
        round_trip.promoted_to, None,
        "降级丢弃后升级 promoted_to = None"
    );
    assert_eq!(
        round_trip.workflow_type, "requirement",
        "降级丢弃后升级 workflow_type = requirement"
    );
    assert_eq!(
        round_trip.session_id, None,
        "降级丢弃后升级 session_id = None"
    );
    assert_eq!(round_trip.id, record.id);
}

/// ExploreRecord.new 默认 title = name（正向）：`new(root, name, now)` →
/// `title == name`、`workflow_type == "requirement"`、`promoted_to == None`、
/// `id == 0`、`created_at == updated_at == now`。
#[test]
fn explore_record_new默认title等于name且promoted_to为none() {
    let now = 1_727_000_000_000;
    let record = ExploreRecord::new(r"C:\ws\alpha", "api-retry", now);

    assert_eq!(
        record.title, record.name,
        "构造默认 title = name（恒非空不变量兜底）"
    );
    assert_eq!(record.title, "api-retry");
    assert_eq!(
        record.workflow_type, "requirement",
        "构造默认 workflow_type = requirement（缺省语义单点）"
    );
    assert_eq!(record.promoted_to, None, "构造默认草稿态");
    assert_eq!(record.id, 0, "id 置 0 由写事务 max+1 覆盖");
    assert_eq!(record.created_at, now);
    assert_eq!(record.updated_at, now, "新建语义 created_at = updated_at");
}

/// v5 回环：id 主键（身份锚）+ name 普通属性 + title 显式值 + worktree /
/// base_commit / exec_root 双态构造 → encode / decode 往返逐字段相等（版本头
/// = 5）。
#[test]
fn change_record_v5回环含title与worktree与exec_root双态逐字段相等() {
    for (worktree, base_commit, exec_root) in [
        (
            Some(r"C:\app-data\worktrees\seg\fix-bug".to_owned()),
            Some("0000000000000000000000000000000000000001".to_owned()),
            Some(r"C:\app-data\worktrees\seg\fix-bug\packages\desktop".to_owned()),
        ),
        (None, None, None),
    ] {
        let record = ChangeRecord {
            id: "chg-018f3a-0001".to_owned(),
            name: "fix-bug".to_owned(),
            title: "修复登录竞态".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 1_727_000_000_000,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: worktree.clone(),
            base_commit: base_commit.clone(),
            exec_root: exec_root.clone(),
        };
        let bytes = native_model::encode(&record).expect("encode v5 应成功");
        let (decoded, version) =
            native_model::decode::<ChangeRecord>(bytes).expect("decode v5 应成功");
        assert_eq!(
            version, 5,
            "ChangeRecord 9:v5 版本头（v5 新增 exec_root 列）"
        );
        assert_eq!(
            decoded, record,
            "v5 往返逐字段相等（worktree {worktree:?} / base_commit {base_commit:?} / \
             exec_root {exec_root:?}）"
        );
        assert_eq!(decoded.id, "chg-018f3a-0001", "id 主键往返保真（身份锚）");
        assert_eq!(
            decoded.name, "fix-bug",
            "name 普通属性往返保真（非主键，无唯一约束）"
        );
        assert_eq!(decoded.title, "修复登录竞态", "title 独立字段往返保真");
    }
}

/// ChangeRecord V3 → V4 decode-only 升级（AC-2）：V3 形态记录 encode → 以 V4
/// 解码 → `title == name`，其余字段（含 archived_at / active_phase / worktree
/// / base_commit 两态）逐字一致。
#[test]
fn change_record_v3到v4_decode_only升级_title兜底name且零迁移() {
    let legacy = ChangeRecordV3 {
        id: "chg-legacy-0001".to_owned(),
        name: "legacy-change".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_700_000_000_000,
        status: ChangeStatus::Archived,
        archived_at: Some(1_700_000_900_000),
        active_phase: None,
        worktree: None,
        base_commit: Some("0000000000000000000000000000000000000002".to_owned()),
    };
    let legacy_bytes = native_model::encode(&legacy).expect("encode v3 应成功");
    let (legacy_decoded, legacy_version) =
        native_model::decode::<ChangeRecordV3>(legacy_bytes.clone()).expect("v3 解码应成功");
    assert_eq!(legacy_version, 3, "存量形态封装为 version 3");
    assert_eq!(legacy_decoded, legacy, "v3 载荷按 v3 解码逐字段相等");

    let (upgraded, version) =
        native_model::decode::<ChangeRecord>(legacy_bytes).expect("v3 载荷应升级为 v4");
    assert_eq!(version, 3, "decode 返回载荷头版本（升级链源版本）");
    assert_eq!(
        upgraded.title, upgraded.name,
        "升级半边补 title = name（缺列读兼容）"
    );
    assert_eq!(upgraded.title, "legacy-change");
    assert_eq!(upgraded.id, legacy.id, "id 主键逐字一致（身份锚零换锚）");
    assert_eq!(upgraded.name, legacy.name);
    assert_eq!(upgraded.workflow_type, legacy.workflow_type);
    assert_eq!(upgraded.created_at, legacy.created_at);
    assert_eq!(upgraded.status, ChangeStatus::Archived);
    assert_eq!(upgraded.archived_at, legacy.archived_at);
    assert_eq!(upgraded.base_commit, legacy.base_commit);
}

/// ChangeRecord V4 → V5 升级链（正向）：`exec_root = None` 的 v5 记录经
/// `ChangeRecordV4::from` → `ChangeRecord::from` 两跳后与自身逐字段相等
/// （`ChangeRecordV4` 无该列，`None` 是唯一能无损穿过 v4 的取值）。
#[test]
fn change_record_v4到v5升级链_exec_root为none时逐字段相等() {
    let record = ChangeRecord {
        id: "chg-up-v5".to_owned(),
        name: "子目录 change".to_owned(),
        title: "子目录标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_727_000_000_000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: Some(r"C:\wt\subdir-change".to_owned()),
        base_commit: Some("0000000000000000000000000000000000000003".to_owned()),
        exec_root: None,
    };

    let upgraded = ChangeRecord::from(ChangeRecordV4::from(record.clone()));

    assert_eq!(
        upgraded.exec_root, None,
        "v4 无 exec_root 列，升级半边恒给 None"
    );
    assert_eq!(upgraded, record, "exec_root = None 时升级链逐字段相等");
}

/// ChangeRecord V4 存量行升级（正向）：V4 载荷字节经 native_model 版本机制解
/// 码 → 升为 v5 且 `exec_root` 读出 `None`、其余字段原值（零迁移代码路径）。
#[test]
fn change_record_v4存量行升级_exec_root为空且其余原值() {
    let stored = ChangeRecordV4 {
        id: "chg-stored-v4".to_owned(),
        name: "stored-change".to_owned(),
        title: "存量标题".to_owned(),
        workflow_type: "test-only".to_owned(),
        created_at: 1_700_000_000_123,
        status: ChangeStatus::Archived,
        archived_at: Some(1_700_000_900_000),
        active_phase: None,
        worktree: Some(r"C:\wt\stored-change".to_owned()),
        base_commit: Some("0000000000000000000000000000000000000004".to_owned()),
    };
    let bytes = native_model::encode(&stored).expect("encode v4 应成功");

    let (upgraded, version) =
        native_model::decode::<ChangeRecord>(bytes).expect("v4 载荷应升级为 v5");

    assert_eq!(version, 4, "decode 返回载荷头版本（升级链源版本）");
    assert_eq!(upgraded.exec_root, None, "存量行缺列读出 None");
    assert_eq!(upgraded.id, stored.id, "id 主键逐字一致（身份锚零换锚）");
    assert_eq!(upgraded.name, stored.name);
    assert_eq!(upgraded.title, stored.title, "title 列原值保真");
    assert_eq!(upgraded.workflow_type, stored.workflow_type);
    assert_eq!(upgraded.created_at, stored.created_at);
    assert_eq!(upgraded.status, ChangeStatus::Archived);
    assert_eq!(upgraded.archived_at, stored.archived_at);
    assert_eq!(upgraded.worktree, stored.worktree);
    assert_eq!(upgraded.base_commit, stored.base_commit);
}

/// ChangeRecord V5 → V4 降级（正向）：降级丢 `exec_root`、其余保真；再升级归
/// `None`。
#[test]
fn change_record_v5到v4降级丢exec_root其余保真() {
    let record = ChangeRecord {
        id: "chg-down-v5".to_owned(),
        name: "down-change".to_owned(),
        title: "降级标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_727_000_000_000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: Some(r"C:\wt\down-change".to_owned()),
        base_commit: None,
        exec_root: Some(r"C:\wt\down-change\rel".to_owned()),
    };

    let downgraded = ChangeRecordV4::from(record.clone());
    assert_eq!(downgraded.id, record.id);
    assert_eq!(downgraded.name, record.name);
    assert_eq!(downgraded.title, record.title, "降级保留 title 列");
    assert_eq!(downgraded.worktree, record.worktree);

    let round_trip = ChangeRecord::from(downgraded);
    assert_eq!(round_trip.exec_root, None, "降级丢弃后升级归 None");
    assert_eq!(round_trip.id, record.id, "身份锚零换锚");
    assert_eq!(round_trip.title, record.title);
}

/// 版本头锚点（边界）：现代形态 `native_model(id = 9, version = 5)`、
/// `ChangeRecordV4` 为 `version = 4` 且 `from = ChangeRecordV3`（同 id 无跳级）。
#[test]
fn change_record合版本头锚点_v5现代形态与v4历史形态同id() {
    assert_eq!(
        (
            <ChangeRecord as native_model::Model>::native_model_id(),
            <ChangeRecord as native_model::Model>::native_model_version()
        ),
        (9, 5),
        "现代形态 9:v5"
    );
    assert_eq!(
        (
            <ChangeRecordV4 as native_model::Model>::native_model_id(),
            <ChangeRecordV4 as native_model::Model>::native_model_version()
        ),
        (9, 4),
        "历史形态 9:v4（同 id 相邻版本，无跳级）"
    );

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("model.rs");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", path.display()));
    assert!(
        source.contains("#[native_model(id = 9, version = 5, from = ChangeRecordV4)]"),
        "现代形态 upgrade 源为 v4"
    );
    assert!(
        source.contains("#[native_model(id = 9, version = 4, from = ChangeRecordV3)]"),
        "历史形态 v4 upgrade 源为 v3"
    );
}

/// `ChangeRecord::new()`（正向，表驱动两态）：末位实参 `Some` 与 `None` 两态
/// 可构造，`exec_root` 落位正确、其余字段与 `title = name` 语义零改。
#[test]
fn change_record_new_exec_root末位实参两态() {
    for exec_root in [Some(r"C:\wt\a\packages\desktop".to_owned()), None] {
        let record = ChangeRecord::new(
            "chg-new-v5",
            "new-change",
            "requirement",
            1_727_000_000_000,
            Some(r"C:\wt\a".to_owned()),
            Some("0000000000000000000000000000000000000005".to_owned()),
            exec_root.clone(),
        );

        assert_eq!(record.exec_root, exec_root, "exec_root 落位正确");
        assert_eq!(record.title, record.name, "title = name 语义零改");
        assert_eq!(record.status, ChangeStatus::Active, "新建态 Active");
        assert_eq!(record.active_phase, None, "空态起步");
    }
}

/// `exec_root` 列 serde 面（边界，表驱动三形态）：`None` / `Some` 两态往返相
/// 等；缺列（JSON 无该键）→ `None`（`#[serde(default)]` 读兼容）。
#[test]
fn change_record_exec_root列serde往返两态与缺列读兼容() {
    let base = ChangeRecord {
        id: "chg-serde-v5".to_owned(),
        name: "serde-change".to_owned(),
        title: "序列化标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_727_000_000_000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: Some(r"C:\wt\serde-change".to_owned()),
        base_commit: None,
        exec_root: None,
    };

    for exec_root in [
        None,
        Some(r"C:\wt\serde-change\packages\desktop".to_owned()),
    ] {
        let record = ChangeRecord {
            exec_root: exec_root.clone(),
            ..base.clone()
        };
        let text = serde_json::to_string(&record).expect("序列化应成功");
        let decoded: ChangeRecord = serde_json::from_str(&text).expect("反序列化应成功");
        assert_eq!(decoded.exec_root, exec_root, "两态往返相等");
        assert_eq!(decoded, record, "整记录往返相等");
    }

    let mut value = serde_json::to_value(&base).expect("序列化应成功");
    value
        .as_object_mut()
        .expect("线形状为对象")
        .remove("execRoot");
    let decoded: ChangeRecord = serde_json::from_value(value).expect("缺列应读兼容");
    assert_eq!(decoded.exec_root, None, "缺列 → None（serde default）");
}

/// `exec_root` 列 serde 面（边界）：超长串（> 1000 字符）与分隔符混用（`\` 与
/// `/` 并存）原样保存往返、零归一。
#[test]
fn change_record_exec_root超长与分隔符混用原样往返() {
    let long = format!(r"C:\wt\{}", "seg/".repeat(300));
    assert!(long.len() > 1000, "夹具应超 1000 字符");
    for exec_root in [long, r"C:\wt\mix\sub/dir\leaf".to_owned()] {
        let record = ChangeRecord {
            id: "chg-len-v5".to_owned(),
            name: "len-change".to_owned(),
            title: "长度标题".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 1,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            base_commit: None,
            exec_root: Some(exec_root.clone()),
        };
        let text = serde_json::to_string(&record).expect("序列化应成功");
        let decoded: ChangeRecord = serde_json::from_str(&text).expect("反序列化应成功");
        assert_eq!(
            decoded.exec_root.as_deref(),
            Some(exec_root.as_str()),
            "原样往返零归一"
        );
    }
}

/// `exec_root` 列 serde 面（异常，表驱动三形态）：类型违例（数字 / 对象 / 数
/// 组，手改 payload 形态）→ 反序列化 `Err`（不静默吞、不猜形态）。
#[test]
fn change_record_exec_root类型违例_反序列化err() {
    let base = ChangeRecord {
        id: "chg-bad-v5".to_owned(),
        name: "bad-change".to_owned(),
        title: "违例标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        base_commit: None,
        exec_root: None,
    };
    let value = serde_json::to_value(&base).expect("序列化应成功");

    for bad in [
        serde_json::json!(42),
        serde_json::json!({"root": "x"}),
        serde_json::json!(["a", "b"]),
    ] {
        let mut mutated = value.clone();
        mutated["execRoot"] = bad.clone();
        let decoded = serde_json::from_value::<ChangeRecord>(mutated);
        assert!(
            decoded.is_err(),
            "exec_root 非字符串形态应 Err（实际载荷 {bad}）"
        );
    }
}

/// v3 → v4 → v5 三级链（边界）：v3 行（缺 `title` 与 `exec_root`）升级 →
/// `title = name`、`exec_root = None`。
#[test]
fn change_record_v3到v5三级链_title兜底name且exec_root为空() {
    let legacy = ChangeRecordV3 {
        id: "chg-chain-v3".to_owned(),
        name: "chain-change".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_600_000_000_000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        base_commit: None,
    };
    let bytes = native_model::encode(&legacy).expect("encode v3 应成功");

    let (upgraded, version) =
        native_model::decode::<ChangeRecord>(bytes).expect("v3 载荷应升级为 v5");

    assert_eq!(version, 3, "载荷头版本为链源版本");
    assert_eq!(upgraded.title, "chain-change", "缺 title 列兜底 name");
    assert_eq!(upgraded.exec_root, None, "缺 exec_root 列读出 None");
    assert_eq!(upgraded.id, legacy.id);
}

/// ChangeRecord V4 → V3 降级半边（边界）：双向 `From` 的降级方向丢弃
/// `title`，剩余字段逐字一致（运行时无降级读取路径）。
#[test]
fn change_record_v4到v3降级半边丢弃title() {
    let record = ChangeRecord {
        id: "chg-down-1".to_owned(),
        name: "down-change".to_owned(),
        title: "降级标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_727_000_000_000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: Some(r"C:\wt\down-change".to_owned()),
        base_commit: None,
        exec_root: None,
    };
    let downgraded = ChangeRecordV3::from(ChangeRecordV4::from(record.clone()));
    assert_eq!(downgraded.id, record.id);
    assert_eq!(downgraded.name, record.name);
    assert_eq!(downgraded.workflow_type, record.workflow_type);
    assert_eq!(downgraded.created_at, record.created_at);
    assert_eq!(downgraded.status, record.status);
    assert_eq!(downgraded.archived_at, record.archived_at);
    assert_eq!(downgraded.worktree, record.worktree);
    assert_eq!(downgraded.base_commit, record.base_commit);
    // 再升级回来：title 按升级语义兜底（= name）
    let round_trip = ChangeRecord::from(ChangeRecordV4::from(downgraded));
    assert_eq!(
        round_trip.title, record.name,
        "降级丢弃后升级兜底 title = name"
    );
    assert_eq!(round_trip.id, record.id);
}

/// title 非空不变量（边界）：构造与升级两路径下 title 恒非空（默认 = name
/// 兜底）；`promoted_to` 默认 None。
#[test]
fn title恒非空不变量_构造与升级两路径默认name兜底() {
    // 构造路径：name 非空 → title 非空同值
    let explore = ExploreRecord::new("C:\\ws\\alpha", "topic-a", 1);
    assert!(!explore.title.is_empty(), "构造路径 title 恒非空");
    assert_eq!(explore.title, explore.name);
    assert_eq!(explore.promoted_to, None);

    let change = ChangeRecord::new("chg-1", "change-a", "requirement", 1, None, None, None);
    assert!(!change.title.is_empty(), "构造路径 title 恒非空");
    assert_eq!(change.title, change.name);

    // 升级路径：V1 / V3 升级半边 title 亦非空（= name）
    let upgraded_explore = ExploreRecord::from(ExploreRecordV3::from(ExploreRecordV2::from(
        ExploreRecordV1 {
            id: 1,
            root: "C:\\ws\\alpha".to_owned(),
            name: "upgraded-topic".to_owned(),
            created_at: 1,
            updated_at: 2,
        },
    )));
    assert_eq!(upgraded_explore.title, "upgraded-topic");
    assert!(!upgraded_explore.title.is_empty());
    assert_eq!(upgraded_explore.promoted_to, None);
    assert_eq!(
        upgraded_explore.workflow_type, "requirement",
        "升级路径 workflow_type 默认 requirement"
    );

    let upgraded_change = ChangeRecord::from(ChangeRecordV4::from(ChangeRecordV3 {
        id: "chg-up".to_owned(),
        name: "upgraded-change".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        base_commit: None,
    }));
    assert_eq!(upgraded_change.title, "upgraded-change");
    assert!(!upgraded_change.title.is_empty());
}

/// 身份面（D11 模型面锚）：id 与 name 双字段独立可辨——同 name 不同 id 两条
/// 记录构造合法且不相等（name 非身份键）。
#[test]
fn change_record身份面同name不同id两记录合法且不相等() {
    let first = ChangeRecord::new("chg-甲", "同名档", "requirement", 1000, None, None, None);
    let second = ChangeRecord::new("chg-乙", "同名档", "requirement", 1000, None, None, None);

    assert_eq!(first.name, second.name, "同 name 合法（name 无唯一约束）");
    assert_ne!(first.id, second.id, "id 互异（身份锚独立可辨）");
    assert_ne!(
        first, second,
        "同 name 不同 id 两条记录不相等（name 非身份键）"
    );
    assert_eq!(first.clone(), first, "PartialEq / Clone 自反");
}

/// new 携 id 构造（重写）：`new(id, name, workflow_type, created_at, worktree,
/// base_commit)` 逐字段对位、title 默认 = name；status 恒 active 起步 /
/// archived_at / active_phase 空起步持衡。
#[test]
fn change_record_new携id构造逐字段对位_active与空态起步() {
    let worktree = r"C:\app-data\worktrees\seg\fix-bug".to_owned();
    let base = "0000000000000000000000000000000000000001".to_owned();
    let record = ChangeRecord::new(
        "chg-0001",
        "显式传入",
        "requirement",
        1_727_000_000_000,
        Some(worktree.clone()),
        Some(base.clone()),
        None,
    );
    assert_eq!(
        record.id, "chg-0001",
        "id 入参逐字段对位（身份锚随构造入列）"
    );
    assert_eq!(record.name, "显式传入", "name 入参逐字段对位（普通属性）");
    assert_eq!(
        record.title, record.name,
        "构造默认 title = name（恒非空不变量兜底）"
    );
    assert_eq!(record.title, "显式传入");
    assert_eq!(record.workflow_type, "requirement");
    assert_eq!(record.created_at, 1_727_000_000_000);
    assert_eq!(record.status, ChangeStatus::Active, "status 恒 active 起步");
    assert_eq!(record.archived_at, None, "archived_at 空起步持衡");
    assert_eq!(record.active_phase, None, "active_phase 空起步持衡");
    assert_eq!(record.worktree.as_deref(), Some(worktree.as_str()));
    assert_eq!(record.base_commit.as_deref(), Some(base.as_str()));

    let legacy_shape = ChangeRecord::new(
        "chg-legacy",
        "legacy形态",
        "requirement",
        1_727_000_000_000,
        None,
        None,
        None,
    );
    assert_eq!(legacy_shape.id, "chg-legacy");
    assert_eq!(legacy_shape.name, "legacy形态");
    assert_eq!(
        legacy_shape.title, "legacy形态",
        "legacy 形态 title 亦兜底 name"
    );
    assert_eq!(
        legacy_shape.worktree, None,
        "None 传入 = legacy 主 root 形态"
    );
    assert_eq!(legacy_shape.base_commit, None);
}

/// 身份锚不变（边界）：ExploreRecord.id 主键（i64 max+1 分配）与 ChangeRecord.id
/// 主键（UUID 形态）零换锚；name 均降为可变属性（无唯一约束）——同 name 不同
/// id 两条记录合法且不相等。
#[test]
fn 身份锚不变_explore与change主键零换锚且name为可变属性() {
    let explore_a = ExploreRecord::new("C:\\ws\\alpha", "同名-topic", 1);
    let mut explore_b = ExploreRecord::new("C:\\ws\\alpha", "同名-topic", 1);
    explore_b.id = 2;
    assert_eq!(explore_a.name, explore_b.name, "同 name 合法（无唯一约束）");
    assert_ne!(explore_a.id, explore_b.id, "id 互异（主键身份锚）");
    assert_eq!(
        explore_a.title, explore_b.title,
        "title 与 name 同源默认（同名同题）"
    );

    let change_a = ChangeRecord::new("chg-甲", "同名档", "requirement", 1000, None, None, None);
    let change_b = ChangeRecord::new("chg-乙", "同名档", "requirement", 1000, None, None, None);
    assert_eq!(
        change_a.name, change_b.name,
        "同 name 合法（change name 无唯一约束）"
    );
    assert_ne!(change_a.id, change_b.id, "id 互异（身份锚独立可辨）");
    assert_ne!(
        change_a, change_b,
        "同 name 不同 id 两条记录不相等（name 非身份键）"
    );

    // name 为可变属性：改 name 不换主键（in-place 语义的类型面）
    let mutated = ExploreRecord {
        name: "renamed-topic".to_owned(),
        ..explore_a.clone()
    };
    assert_eq!(mutated.id, explore_a.id, "改名不换主键（保会话链）");
    assert_eq!(
        mutated.title, explore_a.title,
        "title 随记录保留（改名不动 title）"
    );
}

/// 表名版本段公式锚（`{native_model_id}_{version}_{主键字段名小写}`——与
/// store_test 物表名常量同源）：ExploreRecord 4:v3 / ChangeRecord 9:v4 /
/// PhaseRecord 10:v2 / StepRecord 12:v2 / RunRecord 13:v2 / StoreMetaRecord 15:v1。
#[test]
fn 表名版本段_native_model_id与version断言_公式锚() {
    let table = |id: u32, version: u32, key_field: &str| format!("{id}_{version}_{key_field}");

    assert_eq!(
        (
            <ExploreRecord as native_model::Model>::native_model_id(),
            <ExploreRecord as native_model::Model>::native_model_version()
        ),
        (4, 4),
        "ExploreRecord 4:v4（新增 session_id 列——物表 4_3_id → 4_4_id）"
    );
    assert_eq!(
        table(4, 4, "id"),
        "4_4_id",
        "explore 物表名公式锚（旧表 4_3_id 对新读面不可见）"
    );

    assert_eq!(
        (
            <ChangeRecord as native_model::Model>::native_model_id(),
            <ChangeRecord as native_model::Model>::native_model_version()
        ),
        (9, 5),
        "ChangeRecord 9:v5（新增 exec_root 列——物表 9_4_id → 9_5_id）"
    );
    assert_eq!(
        table(9, 5, "id"),
        "9_5_id",
        "change 建档物表名公式锚（旧表 9_4_id / 9_3_id 对新读面不可见）"
    );

    // 旧形态类型（仅升级链解码目标，不注册）：版本段恒为历史值
    assert_eq!(
        (
            <ExploreRecordV1 as native_model::Model>::native_model_id(),
            <ExploreRecordV1 as native_model::Model>::native_model_version()
        ),
        (4, 1),
        "ExploreRecordV1 4:v1（pub(crate) 不注册进 workspace_models）"
    );
    assert_eq!(
        (
            <ChangeRecordV3 as native_model::Model>::native_model_id(),
            <ChangeRecordV3 as native_model::Model>::native_model_version()
        ),
        (9, 3),
        "ChangeRecordV3 9:v3（pub(crate) 不注册进 workspace_models）"
    );

    assert_eq!(
        (
            <crate::model::PhaseRecord as native_model::Model>::native_model_id(),
            <crate::model::PhaseRecord as native_model::Model>::native_model_version()
        ),
        (10, 2),
        "PhaseRecord 10:v2（归属列换锚 change → change_id）"
    );
    assert_eq!(table(10, 2, "id"), "10_2_id");
    assert_eq!(
        table(10, 2, "change_id"),
        "10_2_change_id",
        "归属列二级索引表名"
    );

    assert_eq!(
        (
            <crate::model::StepRecord as native_model::Model>::native_model_id(),
            <crate::model::StepRecord as native_model::Model>::native_model_version()
        ),
        (12, 2),
        "StepRecord 12:v2"
    );
    assert_eq!(table(12, 2, "id"), "12_2_id");
    assert_eq!(table(12, 2, "change_id"), "12_2_change_id");

    assert_eq!(
        (
            <crate::model::RunRecord as native_model::Model>::native_model_id(),
            <crate::model::RunRecord as native_model::Model>::native_model_version()
        ),
        (13, 2),
        "RunRecord 13:v2（主键 run_id）"
    );
    assert_eq!(table(13, 2, "run_id"), "13_2_run_id");
    assert_eq!(table(13, 2, "change_id"), "13_2_change_id");

    assert_eq!(
        (
            <crate::model::StoreMetaRecord as native_model::Model>::native_model_id(),
            <crate::model::StoreMetaRecord as native_model::Model>::native_model_version()
        ),
        (15, 1),
        "StoreMetaRecord 15:v1（库级格式版本标记，主键字段 key）"
    );
    assert_eq!(
        table(15, 1, "key"),
        "15_1_key",
        "标记物表名公式锚（表内固定单键行 `format`——单键值非表名成分）"
    );
}

/// StoreMetaRecord 单键固定形态往返：key="format" +
/// format_version=WORKSPACE_STORE_FORMAT_VERSION 编解码往返相等；常量口径
/// （探测判定源——D3）断言。
#[test]
fn store_meta_record往返_format单键与格式版本常量() {
    use crate::model::{
        StoreMetaRecord, WORKSPACE_STORE_FORMAT_KEY, WORKSPACE_STORE_FORMAT_VERSION,
    };

    assert_eq!(WORKSPACE_STORE_FORMAT_KEY, "format", "标记固定单键");
    assert_eq!(
        WORKSPACE_STORE_FORMAT_VERSION, 3,
        "当前格式版本 = 3（run 执行图节点 / 边两模型入册；2 = change 身份锚 id 形态）"
    );

    let record = StoreMetaRecord {
        key: WORKSPACE_STORE_FORMAT_KEY.to_owned(),
        format_version: WORKSPACE_STORE_FORMAT_VERSION,
    };
    let bytes = native_model::encode(&record).expect("encode 标记应成功");
    let (decoded, version) =
        native_model::decode::<StoreMetaRecord>(bytes).expect("decode 标记应成功");
    assert_eq!(version, 1, "StoreMetaRecord 15:v1 版本封装");
    assert_eq!(decoded, record, "单键固定形态往返逐字段相等");
    assert_eq!(decoded.key, "format");
    assert_eq!(decoded.format_version, 3);

    // serde camelCase 线格式（内部治理记录——不入信封注册表，无查看面）
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(value["key"], serde_json::json!("format"));
    assert_eq!(value["formatVersion"], serde_json::json!(3));
}

// ---------------------------------------------------------------------------
// run 运行史两模型（unify-run-state-persistence）：native_model 回环 + 打包键
// ---------------------------------------------------------------------------

use crate::model::{pack_run_seq_key, RunEdgeRecord, RunNodeRecord, RunRecord};
use workflow::state::{
    RunEdgeEntry, RunEdgeKind, RunNodeEntry, RunStartCommand, RunStatus, RunStepKind, RunStepStatus,
};

/// run 发起命令 fixture（RunRecord::new 组装面；change_id = 身份锚 id）。
fn run_start_command() -> RunStartCommand {
    RunStartCommand {
        run_id: "run-1727000000000".to_owned(),
        change_id: "chg-demo".to_owned(),
        started_at: 1_727_000_000_000,
    }
}

/// run 收口节点整包条目 fixture（稳定身份键：实例号显式注入）。
fn run_node_entry(step: RunStepKind, status: RunStepStatus, instance_no: u32) -> RunNodeEntry {
    RunNodeEntry {
        phase: "implement".to_owned(),
        attempt: 1,
        step,
        instance_no,
        status,
        session_id: None,
        detail: None,
        output_ref: None,
        started_at: 1_727_000_000_000,
        ended_at: Some(1_727_000_060_000),
        token_input: None,
        token_output: None,
    }
}

/// run 收口边整包条目 fixture（端点 = 节点身份串）。
fn run_edge_entry(kind: RunEdgeKind) -> RunEdgeEntry {
    RunEdgeEntry {
        from_node_key: "implement:1:executor:0".to_owned(),
        to_node_key: "implement:1:static_check:0".to_owned(),
        edge_kind: kind,
    }
}

/// RunRecord 写读回环逐字段一致：status 五值各一轮（native_model encode/decode
/// 往返）、reason / finished_at None 与 Some 两态（AC-1）；归属列 change_id
/// （13:v2 换锚）往返保真。
#[test]
fn run_record写读回环_status五值与两态字段() {
    // running 起步形态（RunRecord::new 命令组装：无 reason、无收口时刻）
    let running = RunRecord::new(&run_start_command());
    assert_eq!(running.status, RunStatus::Running);
    assert_eq!(running.reason, None, "running 恒无记因");
    assert_eq!(running.finished_at, None, "running 恒无收口时刻");
    assert_eq!(
        running.started_at, 1_727_000_000_000,
        "started_at 命令携带原值"
    );
    assert_eq!(running.change_id, "chg-demo", "归属列 = 命令载荷 change_id");

    for status in [
        RunStatus::Running,
        RunStatus::Completed,
        RunStatus::Stopped,
        RunStatus::Failed,
        RunStatus::Interrupted,
    ] {
        let record = RunRecord {
            run_id: format!("run-{status:?}"),
            change_id: "chg-demo".to_owned(),
            status,
            reason: Some("终态记因".to_owned()),
            started_at: 1_727_000_000_000,
            finished_at: Some(1_727_000_060_000),
        };
        let bytes = native_model::encode(&record).expect("native_model encode 应成功");
        let (decoded, version) =
            native_model::decode::<RunRecord>(bytes).expect("native_model decode 应成功");
        assert_eq!(
            version, 2,
            "native_model id=13 版本封装 version 2（归属列换锚）"
        );
        assert_eq!(decoded, record, "{status:?} 回环逐字段相等（AC-1）");
        assert_eq!(decoded.change_id, "chg-demo", "归属列 change_id 往返保真");
    }

    // reason / finished_at None 形态（running 行读回）
    let bare = RunRecord::new(&run_start_command());
    let bytes = native_model::encode(&bare).expect("encode 应成功");
    let (decoded, _) = native_model::decode::<RunRecord>(bytes).expect("decode 应成功");
    assert_eq!(decoded, bare, "None 两态回环不漂移");
}

/// RunNodeRecord 写读回环逐字段一致（**十值全词汇零过滤**）：step 十词汇、
/// status 四值、session_id / detail / output_ref 三态；`node_seq()` 读面 = 打包
/// 键低 64 位；`node_id()` 身份串 = 边表端点口径（AC-3）。
#[test]
fn run_node_record写读回环_十词汇与三态字段() {
    let all_kinds = [
        (RunStepKind::Executor, RunStepStatus::Passed),
        (RunStepKind::Evaluator, RunStepStatus::Failed),
        (RunStepKind::Decision, RunStepStatus::Passed),
        (RunStepKind::StaticCheck, RunStepStatus::Running),
        (RunStepKind::TestExecution, RunStepStatus::Stopped),
        (RunStepKind::PhaseStart, RunStepStatus::Passed),
        (RunStepKind::PhaseLog, RunStepStatus::Passed),
        (RunStepKind::VerdictGate, RunStepStatus::Failed),
        (RunStepKind::RetryGate, RunStepStatus::Passed),
        (RunStepKind::WhitelistGate, RunStepStatus::Passed),
    ];
    for (sequence, (kind, status)) in all_kinds.iter().enumerate() {
        let record = RunNodeRecord::new(
            "run-1727000000000",
            "chg-demo",
            sequence as u64,
            &run_node_entry(*kind, *status, 0),
            1_727_000_060_000,
        );
        assert_eq!(record.timestamp, 1_727_000_060_000, "整包同刻随构造注入");
        assert_eq!(
            record.node_seq(),
            sequence as u64,
            "node_seq() = 打包键低 64 位"
        );
        assert_eq!(record.change_id, "chg-demo", "归属列 change_id 随命令");

        let bytes = native_model::encode(&record).expect("encode 应成功");
        let (decoded, version) =
            native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
        assert_eq!(version, 1, "native_model id=16 版本封装 version 1");
        assert_eq!(decoded, record, "{kind:?}/{status:?} 回环逐字段相等");
        assert_eq!(
            decoded.step, *kind,
            "十值全词汇零过滤（流程面 / 三门亦落行）"
        );
        assert_eq!(decoded.status, *status);
    }

    // session_id / detail / output_ref 三态（None = 工具步 / Transient 形态）
    let bare = RunNodeRecord::new(
        "run-1",
        "chg-demo",
        0,
        &run_node_entry(RunStepKind::StaticCheck, RunStepStatus::Passed, 0),
        1_727_000_060_000,
    );
    assert_eq!(bare.session_id, None);
    assert_eq!(bare.detail, None);
    assert_eq!(bare.output_ref, None, "Transient 恒 None");
    let bytes = native_model::encode(&bare).expect("encode 应成功");
    let (decoded, _) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
    assert_eq!(decoded, bare, "None 三态回环不漂移");

    // Some 三态 + 稳定实例键（feedback 重跑递增实例）
    let mut entry = run_node_entry(RunStepKind::Executor, RunStepStatus::Passed, 1);
    entry.session_id = Some("ses-1".to_owned());
    entry.detail = Some("修复重跑".to_owned());
    entry.output_ref = Some("exec-1727000060000".to_owned());
    let record = RunNodeRecord::new("run-1", "chg-demo", 7, &entry, 1_727_000_060_000);
    assert_eq!(record.instance_no, 1, "实例号随整包落行");
    assert_eq!(
        record.node_id(),
        "implement:1:executor:1",
        "节点身份串 = phase:attempt:step:instance_no"
    );
    let bytes = native_model::encode(&record).expect("encode 应成功");
    let (decoded, _) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
    assert_eq!(decoded, record, "Some 三态 + 实例号回环不漂移");
}

/// RunEdgeRecord 写读回环逐字段一致（**四 kind 零过滤**）：`edge_kind` 四值、
/// 端点身份串（`node_id()` 口径）；`edge_seq()` 读面 = 打包键低 64 位；非法
/// kind 词反序列化拒绝（封闭集防线，AC-3）。
#[test]
fn run_edge_record写读回环_四kind与端点串() {
    for (sequence, kind) in [
        RunEdgeKind::Forward,
        RunEdgeKind::Feedback,
        RunEdgeKind::Retry,
        RunEdgeKind::Backtrack,
    ]
    .iter()
    .enumerate()
    {
        let record = RunEdgeRecord::new(
            "run-1727000000000",
            "chg-demo",
            sequence as u64,
            &run_edge_entry(*kind),
            1_727_000_060_000,
        );
        assert_eq!(record.edge_seq(), sequence as u64);
        assert_eq!(record.from_node_key, "implement:1:executor:0");
        assert_eq!(record.to_node_key, "implement:1:static_check:0");

        let bytes = native_model::encode(&record).expect("encode 应成功");
        let (decoded, version) =
            native_model::decode::<RunEdgeRecord>(bytes).expect("decode 应成功");
        assert_eq!(version, 1, "native_model id=17 版本封装 version 1");
        assert_eq!(decoded, record, "{kind:?} 回环逐字段相等");
        assert_eq!(decoded.edge_kind, *kind, "四 kind 零过滤回环保真");
    }

    // 非法 edge_kind 词反序列化拒绝（封闭集防线）
    let mut value = serde_json::to_value(RunEdgeRecord::new(
        "run-1",
        "chg-demo",
        0,
        &run_edge_entry(RunEdgeKind::Feedback),
        1_727_000_060_000,
    ))
    .expect("出线应成功");
    value["edgeKind"] = serde_json::json!("feed_back");
    let back: Result<RunEdgeRecord, _> = serde_json::from_value(value);
    assert!(back.is_err(), "边行非法 kind 词应拒绝");
}

/// 打包键数值序即分层序（AC-3 / AC-9 全史叠加库面前置）：同 run_id 下 seq 递增
/// 键严格递增；异 run_id 键域不相交（哈希高 64 位分域）；节点行 / 边行同族打包
/// （运行期零碰撞）。
#[test]
fn pack_run_seq_key数值序即分层序_异run键域不相交() {
    // 同 run_id：seq 递增键严格递增
    let mut keys: Vec<u128> = [0u64, 1, 2]
        .iter()
        .map(|seq| pack_run_seq_key("run-a", *seq))
        .collect();
    keys.sort();
    assert!(
        keys.windows(2).all(|w| w[0] < w[1]),
        "同 run 内 seq 递增键严格递增"
    );

    // 异 run_id：全键域不相交（高 64 位 = hash64(run_id) 分域）
    let run_a: Vec<u128> = (0..8u64)
        .map(|seq| pack_run_seq_key("run-a", seq))
        .collect();
    let run_b: Vec<u128> = (0..8u64)
        .map(|seq| pack_run_seq_key("run-b", seq))
        .collect();
    for key_a in &run_a {
        assert!(
            !run_b.contains(key_a),
            "异 run 键域不相交（{key_a} 不应撞 b 域）"
        );
    }
    // 同 run 内高 64 位一致（run 二级索引语义的键面）
    let high_a = run_a[0] >> 64;
    assert!(
        run_a.iter().all(|key| key >> 64 == high_a),
        "同 run 键高 64 位恒一致"
    );
    // 节点行 / 边行同族打包：同 run 同 seq 键相同（两表分治，零碰撞面）
    assert_eq!(
        pack_run_seq_key("run-a", 3),
        pack_run_seq_key("run-a", 3),
        "打包函数确定性（运行期零随机成分）"
    );
}

/// `node_key` / `edge_key` u128 经 event_key_serde 十六进制线面编码回环无损
///（serde_json 无 u128 数字面——hex 串线面，SessionEventRecord 先例同式，AC-3）。
#[test]
fn run_node_edge_key_hex线面编码回环无损() {
    let node = RunNodeRecord::new(
        "run-1727000000000",
        "chg-demo",
        u64::MAX,
        &run_node_entry(RunStepKind::Executor, RunStepStatus::Passed, u32::MAX),
        1_727_000_060_000,
    );
    let value = serde_json::to_value(&node).expect("serde_json 出线应成功");
    let hex = value["nodeKey"].as_str().expect("nodeKey 出 hex 串");
    assert!(hex.starts_with("0x"), "十六进制串线面（0x 前缀）: {hex}");
    assert_eq!(hex.len(), 34, "u128 满 32 位 hex + 0x 前缀");
    let back: RunNodeRecord = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, node, "hex 线面回环无损（node_seq 低 64 位全 1 边界）");
    assert_eq!(
        back.node_seq(),
        u64::MAX,
        "node_seq() 读面 = 低 64 位不截断"
    );
    assert_eq!(back.instance_no, u32::MAX, "实例号边界不截断");

    let edge = RunEdgeRecord::new(
        "run-1727000000000",
        "chg-demo",
        u64::MAX,
        &run_edge_entry(RunEdgeKind::Backtrack),
        1_727_000_060_000,
    );
    let value = serde_json::to_value(&edge).expect("serde_json 出线应成功");
    let hex = value["edgeKey"].as_str().expect("edgeKey 出 hex 串");
    assert!(hex.starts_with("0x"));
    assert_eq!(hex.len(), 34);
    let back: RunEdgeRecord = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, edge, "hex 线面回环无损（edge_seq 边界）");
    assert_eq!(back.edge_seq(), u64::MAX);
}

// ---------------------------------------------------------------------------
// CLI_TENANT_RETIRED 共享拒收文案（DD3）：四拒点逐字复用的常量内容面
// ---------------------------------------------------------------------------

use crate::model::{SessionConfigSnapshotV1, SessionRecordV1};

#[test]
fn cli_tenant_retired文案常量逐字锚_退役事实与引导齐备() {
    // 逐字锚：DD3 定稿文案（多处复用不拼接不加前后缀——防措辞漂移）
    assert_eq!(
        crate::model::CLI_TENANT_RETIRED,
        "CLI 租户已下线：请前往 Agent 管理页（/agents）新建或改用 sdk agent，并将其设为默认（存量 cli 实例可读可删不可改）"
    );
    let text = crate::model::CLI_TENANT_RETIRED;
    assert!(!text.is_empty(), "非空 &str");
    assert!(text.contains("CLI 租户已下线"), "退役事实在场");
    assert!(text.contains("/agents"), "管理页引导在场");
    assert!(text.contains("设为默认"), "改默认引导在场");
    assert!(
        text.contains("存量 cli 实例可读可删不可改"),
        "存量行口径在场"
    );
}

#[test]
fn cli_tenant_retired无格式化占位符残留() {
    let text = crate::model::CLI_TENANT_RETIRED;
    assert!(
        !text.contains("{}") && !text.contains("%s") && !text.contains("{0}"),
        "无格式化占位符残留（逐字复用，防多处措辞漂移），实际: {text}"
    );
    // 文案内中文 / /agents 路径 / 全角括号为固定字面（呈现面不转义不截断的
    // 前端半边断言挂 agent-panel 章节）
    assert!(text.contains('（') && text.contains('）'), "全角括号字面");
}

// ---------------------------------------------------------------------------
// AgentEngineKind 变体序号解码锚（AC-3）：bincode 字节级 0 / 1 钉死
// ---------------------------------------------------------------------------

/// bincode 序号锚定装置：以「engine 为首字段」的最小 native_model 记录直读
/// 变体序号（native_model header 8 字节 = id u32 小端 + version u32 小端，
/// bincode 1.3 体首 4 字节 = 枚举变体序号 u32 小端）。仅测试侧锚定，不注册
/// 进库模型组。
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[native_model::native_model(id = 700, version = 1)]
struct EngineOrdinalAnchor {
    engine: AgentEngineKind,
}

#[test]
fn agent_engine_kind变体序号锚_cli恰0_sdk恰1字节级() {
    let cli = native_model::encode(&EngineOrdinalAnchor {
        engine: AgentEngineKind::Cli,
    })
    .expect("encode Cli 锚");
    let sdk = native_model::encode(&EngineOrdinalAnchor {
        engine: AgentEngineKind::Sdk,
    })
    .expect("encode Sdk 锚");
    assert_eq!(
        &cli[8..12],
        &[0, 0, 0, 0],
        "Cli 编码恰序号 0（u32 小端，变体序号钉死）"
    );
    assert_eq!(
        &sdk[8..12],
        &[1, 0, 0, 0],
        "Sdk 编码恰序号 1（u32 小端，变体序号钉死）"
    );
}

#[test]
fn agent_engine_kind反向解码锚字节0与1命中_越界与空体拒解不panic() {
    let sdk = native_model::encode(&EngineOrdinalAnchor {
        engine: AgentEngineKind::Sdk,
    })
    .expect("encode Sdk 锚");

    // 字节 [1] → Sdk（正向回读）
    let (decoded, version) =
        native_model::decode::<EngineOrdinalAnchor>(sdk.clone()).expect("序号 1 解码应成功");
    assert_eq!(decoded.engine, AgentEngineKind::Sdk);
    assert_eq!(version, 1);

    // 字节 [0] → Cli（改写序号位反向锚）
    let mut cli_bytes = sdk.clone();
    cli_bytes[8..12].copy_from_slice(&[0, 0, 0, 0]);
    let (decoded, _) =
        native_model::decode::<EngineOrdinalAnchor>(cli_bytes).expect("序号 0 解码应成功");
    assert_eq!(decoded.engine, AgentEngineKind::Cli);

    // [2] 越界：两变体枚举无序号 2 → 拒解 Err 不 panic（防静默错位——两表报废级红线）
    let mut rogue = sdk.clone();
    rogue[8] = 2;
    assert!(
        native_model::decode::<EngineOrdinalAnchor>(rogue).is_err(),
        "序号 2 越界必须拒解"
    );

    // 空字节串 / 截断体：空体在 native_model header 解析段即 panic（第三方
    // 契约面 `Wrapper::deserialize` unwrap——非我方解码面可控）；截断体 header
    // 可读、体残缺走我方 `Err` 拒解。两者均不静默产出错位行。
    assert!(
        std::panic::catch_unwind(|| native_model::decode::<EngineOrdinalAnchor>(Vec::new()))
            .is_err(),
        "空字节串不静默解码（native_model header 解析 panic，非 Err 契约）"
    );
    assert!(
        native_model::decode::<EngineOrdinalAnchor>(sdk[..10].to_vec()).is_err(),
        "截断体拒解 Err"
    );
}

#[test]
fn agent_engine_kind两表载荷roundtrip逐字段一致() {
    // 含存量两变体行的库 roundtrip 照读零错位：AgentInstanceRecord.engine 与
    // SessionConfigSnapshot.engine（嵌于 SessionRecord）两表载荷 bincode
    // roundtrip 逐字段一致
    for engine in [AgentEngineKind::Cli, AgentEngineKind::Sdk] {
        let instance = AgentInstanceRecord {
            id: 3,
            name: "存量行".to_owned(),
            engine,
            provider_id: None,
        };
        let bytes = native_model::encode(&instance).expect("encode instance");
        let (decoded, version) =
            native_model::decode::<AgentInstanceRecord>(bytes).expect("decode instance");
        assert_eq!(version, 2, "实例行 v2 封装（默认标记退役）");
        assert_eq!(decoded, instance, "实例行 engine roundtrip 逐字段一致");

        let record = SessionRecord {
            id: "ses-engine-rt".to_owned(),
            engine_session_id: Some("h-1".to_owned()),
            config_snapshot: SessionConfigSnapshot {
                engine,
                agent_instance_id: Some(42),
                model: Some("m".to_owned()),
                permission_mode: AgentPermissionMode::Default,
            },
            source: "debug".to_owned(),
            source_ref: None,
            created_at: 1,
            updated_at: 2,
        };
        let bytes = native_model::encode(&record).expect("encode session");
        let (decoded, version) =
            native_model::decode::<SessionRecord>(bytes).expect("decode session");
        assert_eq!(version, 2, "会话行 v2 封装");
        assert_eq!(decoded, record, "会话行快照 engine roundtrip 逐字段一致");
    }
}

// ---------------------------------------------------------------------------
// SessionConfigSnapshot 实例外键与 SessionRecord v1→v2 演进链（DD6 / DD7 / AC-7）
// ---------------------------------------------------------------------------

#[test]
fn 存量v1会话行经版本机制升级_实例外键读none其余原样() {
    let v1 = SessionRecordV1 {
        id: "ses-v1-1727000000000".to_owned(),
        engine_session_id: Some("cli-3-1727000000001".to_owned()),
        config_snapshot: SessionConfigSnapshotV1 {
            engine: AgentEngineKind::Cli,
            model: None,
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1727000000000,
        updated_at: 1727000005000,
    };
    let legacy_bytes = native_model::encode(&v1).expect("encode v1");
    let (legacy_decoded, legacy_version) =
        native_model::decode::<SessionRecordV1>(legacy_bytes.clone()).expect("v1 载荷直解");
    assert_eq!(legacy_version, 1, "v1 封装");
    assert_eq!(legacy_decoded, v1, "v1 形态自身往返逐字段一致");

    let (upgraded, version) =
        native_model::decode::<SessionRecord>(legacy_bytes).expect("v1 载荷应经版本机制升级");
    assert_eq!(
        version, 1,
        "decode 返回载荷头版本（升级链源版本）；升级由值面承载（下方逐字段）"
    );
    assert_eq!(
        upgraded.config_snapshot.agent_instance_id, None,
        "旧快照实例外键读出 None（升级半边真实，零迁移代码路径）"
    );
    assert_eq!(upgraded.id, v1.id);
    assert_eq!(upgraded.engine_session_id, v1.engine_session_id);
    assert_eq!(upgraded.config_snapshot.engine, AgentEngineKind::Cli);
    assert_eq!(upgraded.config_snapshot.model, None);
    assert_eq!(
        upgraded.config_snapshot.permission_mode,
        AgentPermissionMode::BypassPermissions
    );
    assert_eq!(upgraded.source, v1.source);
    assert_eq!(upgraded.source_ref, v1.source_ref);
    assert_eq!(upgraded.created_at, v1.created_at);
    assert_eq!(upgraded.updated_at, v1.updated_at);
}

#[test]
fn v2新会话行快照实例外键some_roundtrip原样() {
    let v2 = SessionRecord {
        id: "ses-v2-1727000000000".to_owned(),
        engine_session_id: Some("sdk-9-1727000000001".to_owned()),
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: Some(1727),
            model: Some("m-high".to_owned()),
            permission_mode: AgentPermissionMode::AcceptEdits,
        },
        source: "explore".to_owned(),
        source_ref: Some("42".to_owned()),
        created_at: 1727000000000,
        updated_at: 1727000005000,
    };
    let bytes = native_model::encode(&v2).expect("encode v2");
    let (decoded, version) = native_model::decode::<SessionRecord>(bytes).expect("decode v2");
    assert_eq!(version, 2);
    assert_eq!(
        decoded.config_snapshot.agent_instance_id,
        Some(1727),
        "v2 新快照 agent_instance_id roundtrip 原样"
    );
    assert_eq!(decoded, v2, "全字段 roundtrip 一致");
}

#[test]
fn 会话记录降级半边from丢弃实例外键不panic() {
    let v2 = SessionRecord {
        id: "ses-downgrade".to_owned(),
        engine_session_id: None,
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: Some(9),
            model: Some("m".to_owned()),
            permission_mode: AgentPermissionMode::Default,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1,
        updated_at: 2,
    };
    // 降级半边（native_model `from` 双向 From 要求）：新增字段丢弃、缺省占位
    // ——只保升级语义真实性，降级形态不作数据承诺
    let v1: SessionRecordV1 = v2.clone().into();
    assert_eq!(v1.id, v2.id);
    assert_eq!(v1.engine_session_id, v2.engine_session_id);
    assert_eq!(v1.config_snapshot.engine, AgentEngineKind::Sdk);
    assert_eq!(v1.config_snapshot.model, Some("m".to_owned()));
    // 再升级：agent_instance_id 缺省 None（丢弃不回填）
    let back: SessionRecord = v1.into();
    assert_eq!(back.config_snapshot.agent_instance_id, None);
    assert_eq!(back.id, v2.id);
    assert_eq!(back.config_snapshot.model, v2.config_snapshot.model);
}

#[test]
#[allow(non_snake_case)]
fn 旧json形态缺agentInstanceId键经serde_default读none不炸() {
    // store_port 旧载荷 / 前端旧形态 JSON：缺新键经 `#[serde(default)]` 读 None
    let legacy = serde_json::json!({
        "engine": "sdk",
        "model": "m-high",
        "permissionMode": "acceptEdits"
    });
    let snapshot: SessionConfigSnapshot =
        serde_json::from_value(legacy).expect("旧三键 JSON 应可读");
    assert_eq!(snapshot.agent_instance_id, None, "缺键读 None 不炸");
    assert_eq!(snapshot.engine, AgentEngineKind::Sdk);
    assert_eq!(snapshot.model, Some("m-high".to_owned()));
    assert_eq!(snapshot.permission_mode, AgentPermissionMode::AcceptEdits);
}

#[test]
fn 实例外键serde边界_none与零与负与i64max线键camel_case不失真() {
    for id in [None, Some(0), Some(-1), Some(i64::MAX)] {
        let snapshot = SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: id,
            model: Some("m".to_owned()),
            permission_mode: AgentPermissionMode::Default,
        };
        let value = serde_json::to_value(&snapshot).expect("序列化应成功");
        assert!(
            value.get("agentInstanceId").is_some(),
            "线键恒在场（None 出线 null 不省略），实际: {value}"
        );
        assert_eq!(
            value["agentInstanceId"],
            serde_json::json!(id),
            "数值不失真（0 / -1 / i64::MAX）"
        );
        let back: SessionConfigSnapshot = serde_json::from_value(value).expect("反序列化应成功");
        assert_eq!(back.agent_instance_id, id, "回读原样");
    }
}

#[test]
fn v2快照bincode布局锚_实例外键紧随engine之后() {
    // DD7 定序回归钉：`agent_instance_id` 置 `engine` 之后（bincode 位置编码
    // ——布局重排即存量行解码错位）。以「engine 序号（Sdk=1）+ Some 标记 +
    // i64::MAX 小端」唯一组合窗口定位：engine 序号恰紧邻实例外键字节。
    let record = SessionRecord {
        id: "layout-anchor".to_owned(),
        engine_session_id: None,
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: Some(i64::MAX),
            model: None,
            permission_mode: AgentPermissionMode::Default,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 0,
        updated_at: 0,
    };
    let bytes = native_model::encode(&record).expect("encode v2");
    // i64::MAX 小端 = 7×0xFF + 0x7F；窗口 = engine 序号（Sdk=1，u32 小端）
    // + Some 标记 + i64::MAX 值
    let pattern: Vec<u8> = [1_u8, 0, 0, 0, 1]
        .into_iter()
        .chain(std::iter::repeat_n(0xFF_u8, 7))
        .chain([0x7F_u8])
        .collect();
    let hits: Vec<usize> = bytes
        .windows(pattern.len())
        .enumerate()
        .filter_map(|(index, window)| (window == pattern.as_slice()).then_some(index))
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "「engine 序号 1 + Some 标记 + i64::MAX」唯一落位（engine 之后紧邻居位），实际命中: {hits:?}"
    );
    // 同位反证：engine 置 Cli（序号 0）时组合窗口不再命中（engine 字节确属窗口）
    let cli_record = SessionRecord {
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Cli,
            ..record.config_snapshot.clone()
        },
        ..record.clone()
    };
    let cli_bytes = native_model::encode(&cli_record).expect("encode Cli 布局对照");
    assert!(
        !cli_bytes
            .windows(pattern.len())
            .any(|window| window == pattern.as_slice()),
        "engine 换 Cli 后窗口不再命中（engine 字节确属紧邻组合）"
    );
}

// ---------------------------------------------------------------------------
// RunNodeRecord.step 词汇随动（worktree-cleanup-and-active-cap / AC-9 +
// check-before-flow-start）：RunStepKind 二十一值封闭集白名单式扩展 + `cleanup`
// 与 `clean`（零迁移——native_model serde 编解码随枚举词面自然可用）
// ---------------------------------------------------------------------------

/// `RunStepKind::Clean` 节点构造 / 序列化 / 反序列化往返等值（正向，
/// check-before-flow-start）：serde 线词 `"clean"` 白名单式扩展可用——native_model
/// encode/decode 回环逐字段相等、serde_json 线面 step 词逐字、`node_id()` 身份串
/// 含 clean 词面（initialize 基线恢复步落库面）。
#[test]
fn run_node_record_clean词节点往返等值() {
    let record = RunNodeRecord::new(
        "run-1727000000000",
        "chg-demo",
        7,
        &run_node_entry(RunStepKind::Clean, RunStepStatus::Passed, 0),
        1_727_000_060_000,
    );
    assert_eq!(record.step, RunStepKind::Clean, "构造直入 clean 词");

    // native_model encode/decode 回环（serde 词面承载——零迁移）
    let bytes = native_model::encode(&record).expect("encode 应成功");
    let (decoded, version) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
    assert_eq!(version, 1, "native_model id=16 版本封装 version 1 持衡");
    assert_eq!(decoded, record, "clean 词节点回环逐字段相等");
    assert_eq!(decoded.step, RunStepKind::Clean);

    // serde_json 线面：step 词 `clean` 逐字（与 cleanup 词面可辨）+ node_id()
    let value = serde_json::to_value(&record).expect("serde_json 出线应成功");
    assert_eq!(
        value["step"],
        serde_json::json!("clean"),
        "线词白名单扩展在案"
    );
    assert_eq!(
        record.node_id(),
        "implement:1:clean:0",
        "身份串 = 边表端点口径（clean 词面在案——fixture 相位随行）"
    );

    // serde_json 反序列化回环（同词面）
    let back: RunNodeRecord = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, record, "serde_json 回环逐字段相等");
}

/// `RunStepKind::Cleanup` 节点构造 / 序列化 / 反序列化往返等值（正向）：serde
/// 线词 `"cleanup"` 白名单式扩展可用——native_model encode/decode 回环逐字段
/// 相等、serde_json 线面 step 词逐字（`node_id()` 身份串含 cleanup 词面）。
#[test]
fn run_node_record_cleanup词节点往返等值() {
    let record = RunNodeRecord::new(
        "run-1727000000000",
        "chg-demo",
        7,
        &run_node_entry(RunStepKind::Cleanup, RunStepStatus::Passed, 0),
        1_727_000_060_000,
    );
    assert_eq!(record.step, RunStepKind::Cleanup, "构造直入 cleanup 词");

    // native_model encode/decode 回环（serde 词面承载——零迁移）
    let bytes = native_model::encode(&record).expect("encode 应成功");
    let (decoded, version) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
    assert_eq!(version, 1, "native_model id=16 版本封装 version 1 持衡");
    assert_eq!(decoded, record, "cleanup 词节点回环逐字段相等");
    assert_eq!(decoded.step, RunStepKind::Cleanup);

    // serde_json 线面：step 词 `cleanup` 逐字 + node_id() 身份串含词面
    let value = serde_json::to_value(&record).expect("serde_json 出线应成功");
    assert_eq!(
        value["step"],
        serde_json::json!("cleanup"),
        "线词白名单扩展在案"
    );
    assert_eq!(
        record.node_id(),
        "implement:1:cleanup:0",
        "身份串 = 边表端点口径（cleanup 词面在案）"
    );

    // serde_json 反序列化回环（同词面）
    let back: RunNodeRecord = serde_json::from_value(value).expect("反序列化应成功");
    assert_eq!(back, record, "serde_json 回环逐字段相等");
}

/// 二十一值全词汇封闭集（边界）：既有二十值词汇断言扩为二十一值——全枚举经
/// native_model 回环逐值相等（len 与词面互异持衡；旧值 round-trip 兼容读不破
/// ——零迁移面，cleanup / clean 仅白名单式追加，行内词面扩展旧库可读）。
#[test]
fn run_node_record_step二十一值全词汇回环与词面互异() {
    let all = [
        RunStepKind::Executor,
        RunStepKind::Evaluator,
        RunStepKind::Decision,
        RunStepKind::StaticCheck,
        RunStepKind::TestExecution,
        RunStepKind::MutationTest,
        RunStepKind::Clean,
        RunStepKind::PhaseStart,
        RunStepKind::PhaseLog,
        RunStepKind::VerdictGate,
        RunStepKind::RetryGate,
        RunStepKind::WhitelistGate,
        RunStepKind::Preflight,
        RunStepKind::Commit,
        RunStepKind::Rebase,
        RunStepKind::ResolveConflicts,
        RunStepKind::Merge,
        RunStepKind::SpecSync,
        RunStepKind::Cleanup,
        RunStepKind::Seal,
        RunStepKind::Finalize,
    ];
    assert_eq!(all.len(), 21, "二十一值封闭集全枚举（20 → 21 扩位）");

    // 词面互异（封闭集防线：无两词同形）
    let mut words: Vec<&str> = all.iter().map(|kind| kind.as_str()).collect();
    let total = words.len();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), total, "二十一值词面互异: {words:?}");
    assert!(
        words.contains(&"clean") && words.contains(&"cleanup"),
        "clean 与 cleanup 两词面同集可辨"
    );

    // 全枚举 native_model 回环逐值相等（旧二十值兼容读 + clean 新值在案）
    for (sequence, kind) in all.iter().enumerate() {
        let record = RunNodeRecord::new(
            "run-1727000000000",
            "chg-demo",
            sequence as u64,
            &run_node_entry(*kind, RunStepStatus::Passed, 0),
            1_727_000_060_000,
        );
        let bytes = native_model::encode(&record).expect("encode 应成功");
        let (decoded, _) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
        assert_eq!(decoded, record, "{kind:?} 回环逐字段相等（零迁移）");
        assert_eq!(decoded.step, *kind);
    }
}

/// 越集词反序列化拒绝持衡（异常）：封闭集防线不松动——`RunStepKind` serde
/// Deserialize 面对越集词形（camel 近似 / kebab / 空串 / cleanup 变体词 / clean
/// 近似词与大写词形）一律 Err（扩词不改变拒绝面——"clean" 本词已合法入集）。
#[test]
fn run_node_record_step越集词反序列化拒绝持衡() {
    for illegal in [
        "cleanUp",
        "clean-up",
        "cleanups",
        "Cleanup",
        "clear",
        "clean step",
        "Clean",
        "mutationTest",
        "resolveConflicts",
        "archive_stage",
        "",
    ] {
        let back: Result<RunStepKind, _> = serde_json::from_value(serde_json::json!(illegal));
        assert!(back.is_err(), "RunStepKind 越集词 {illegal:?} 应拒绝");
    }
}

// ---------------------------------------------------------------------------
// desktop-step-running-snapshot（AC-1 / AC-5）：RunNodeRecord::new 四字段直复制
// ——旧行 serde(default) 兼容 / wire 面 / 防御值 / 写幂等 / 真件回环
// ---------------------------------------------------------------------------

/// 四字段全值节点条目 fixture（D10 词面同源定值：started 1_727_000_000_000 /
/// ended +200_000 / token 12_000 与 3_400）。
fn full_metrics_entry() -> RunNodeEntry {
    RunNodeEntry {
        started_at: 1_727_000_000_000,
        ended_at: Some(1_727_000_200_000),
        token_input: Some(12_000),
        token_output: Some(3_400),
        ..run_node_entry(RunStepKind::Executor, RunStepStatus::Passed, 0)
    }
}

/// 正向：entry 四字段全值 → record 四列逐字段等值；timestamp 参数独立赋值
///（与 started_at 不混淆——timestamp 语义保留锚）。
#[test]
fn run_node_record四字段全值直复制与timestamp独立() {
    let record = RunNodeRecord::new(
        "run-1727000000000",
        "chg-demo",
        3,
        &full_metrics_entry(),
        1_727_000_300_000,
    );
    assert_eq!(record.started_at, 1_727_000_000_000, "started_at 直复制");
    assert_eq!(record.ended_at, Some(1_727_000_200_000), "ended_at 直复制");
    assert_eq!(record.token_input, Some(12_000), "token_input 直复制");
    assert_eq!(record.token_output, Some(3_400), "token_output 直复制");
    // timestamp 独立赋值：与 started_at 语义分立（整包同刻 = finished_at）
    assert_eq!(record.timestamp, 1_727_000_300_000);
    assert_ne!(
        record.timestamp, record.started_at,
        "timestamp 与 started_at 不混淆"
    );
}

/// 正向：native_model 编码 → decode 回环四列逐字段一致（id=16 version=1 编解码
/// 回归——加列后 codec 面）。
#[test]
fn run_node_record四列编解码回环逐字段一致() {
    let record = RunNodeRecord::new(
        "run-1727000000000",
        "chg-demo",
        0,
        &full_metrics_entry(),
        1_727_000_300_000,
    );
    let bytes = native_model::encode(&record).expect("encode 应成功");
    let (decoded, version) = native_model::decode::<RunNodeRecord>(bytes).expect("decode 应成功");
    assert_eq!(version, 1, "id=16 version=1 持衡");
    assert_eq!(decoded.started_at, record.started_at);
    assert_eq!(decoded.ended_at, record.ended_at);
    assert_eq!(decoded.token_input, record.token_input);
    assert_eq!(decoded.token_output, record.token_output);
    assert_eq!(decoded, record, "回环全字段一致");
}

/// 边界：entry token 两值 / ended_at None → 列 None 直透（缺席合法缺省）。
#[test]
fn run_node_record_none列直透() {
    let entry = run_node_entry(RunStepKind::StaticCheck, RunStepStatus::Passed, 0);
    assert_eq!(entry.ended_at, Some(1_727_000_060_000));
    let mut bare = entry.clone();
    bare.ended_at = None;
    bare.token_input = None;
    bare.token_output = None;
    let record = RunNodeRecord::new("run-1", "chg-demo", 0, &bare, 1_727_000_300_000);
    assert_eq!(record.ended_at, None, "ended None 直透");
    assert_eq!(record.token_input, None);
    assert_eq!(record.token_output, None);
}

/// 边界：旧 JSON 形态（无四新键、仅既有键）反序列化 → started_at=0 /
/// ended_at=None / token None，零报错零迁移（`#[serde(default)]` 锚，AC-5）。
#[test]
fn run_node_record旧json形态缺四新键解码零报错零迁移() {
    let record = RunNodeRecord::new(
        "run-legacy",
        "chg-demo",
        0,
        &run_node_entry(RunStepKind::Executor, RunStepStatus::Passed, 0),
        1_727_000_300_000,
    );
    let mut value = serde_json::to_value(&record).expect("出线应成功");
    // 剥离四新键 → 旧形态 wire 面（既有键原样保留）
    let object = value.as_object_mut().expect("对象线面");
    for key in ["startedAt", "endedAt", "tokenInput", "tokenOutput"] {
        assert!(object.remove(key).is_some(), "新键 {key} 在案可剥离");
    }
    let legacy: RunNodeRecord = serde_json::from_value(value).expect("旧形态解码应成功");
    assert_eq!(legacy.started_at, 0, "旧行 started 缺省 0 = 步级时间缺席");
    assert_eq!(legacy.ended_at, None);
    assert_eq!(legacy.token_input, None);
    assert_eq!(legacy.token_output, None);
    // 既有列零迁移原样（身份面 / 载荷面持衡）
    assert_eq!(legacy.run_id, record.run_id);
    assert_eq!(legacy.node_key, record.node_key);
    assert_eq!(legacy.step, record.step);
    assert_eq!(legacy.status, record.status);
    assert_eq!(legacy.timestamp, record.timestamp);
}

/// 边界：同 run 多行 node_seq 递增 → node_key 打包不撞键；node_id() /
/// node_seq() 身份面不因新列漂移。
#[test]
fn run_node_record同run多行node_seq递增不撞键身份面持衡() {
    let entry = full_metrics_entry();
    let keys: Vec<u128> = (0..5u64)
        .map(|seq| RunNodeRecord::new("run-same", "chg-demo", seq, &entry, 1).node_key)
        .collect();
    for pair in keys.windows(2) {
        assert!(
            pair[0] < pair[1],
            "同 run node_seq 递增 → node_key 严格增大"
        );
    }
    let record = RunNodeRecord::new("run-same", "chg-demo", 7, &entry, 1);
    assert_eq!(record.node_seq(), 7, "node_seq() = 打包键低 64 位");
    assert_eq!(
        record.node_id(),
        "implement:1:executor:0",
        "身份串 = 边表端点口径（不因新列漂移）"
    );
}

/// 边界：序列化 wire 面：camelCase 四新键 `startedAt` / `endedAt` /
/// `tokenInput` / `tokenOutput` 在案。
#[test]
fn run_node_record_wire面camelcase四新键在案() {
    let value = serde_json::to_value(RunNodeRecord::new(
        "run-wire",
        "chg-demo",
        0,
        &full_metrics_entry(),
        1,
    ))
    .expect("出线应成功");
    assert_eq!(value["startedAt"], serde_json::json!(1_727_000_000_000_i64));
    assert_eq!(value["endedAt"], serde_json::json!(1_727_000_200_000_i64));
    assert_eq!(value["tokenInput"], serde_json::json!(12_000));
    assert_eq!(value["tokenOutput"], serde_json::json!(3_400));
    // timestamp 既有键语义保留
    assert_eq!(value["timestamp"], serde_json::json!(1));
}

/// 异常：entry 载荷防御形态值（started_at 负值 / token 接近 u64::MAX）→ 直复
/// 制不 panic 不钳制。
#[test]
fn run_node_record防御形态值直复制不钳制() {
    let mut defensive = full_metrics_entry();
    defensive.started_at = -1;
    defensive.token_input = Some(u64::MAX);
    defensive.token_output = Some(u64::MAX - 1);
    let record = RunNodeRecord::new("run-def", "chg-demo", 0, &defensive, 1);
    assert_eq!(record.started_at, -1, "负值原样（载荷面零校验零钳制）");
    assert_eq!(record.token_input, Some(u64::MAX));
    assert_eq!(record.token_output, Some(u64::MAX - 1));
}

/// 边界（写幂等锚一）：同一 entry 连续两次 `new` → 两产物 `PartialEq` 全等
///（纯构造可重复调用、零副作用累积——AC-5 加列后构造面稳定性）。
#[test]
fn run_node_record重复构造幂等两产物全等() {
    let entry = full_metrics_entry();
    let first = RunNodeRecord::new("run-idem", "chg-demo", 0, &entry, 1_727_000_300_000);
    let second = RunNodeRecord::new("run-idem", "chg-demo", 0, &entry, 1_727_000_300_000);
    assert_eq!(first, second, "连续两次 new 逐字段全等（零副作用累积）");
}

/// 边界（写幂等锚二）：native_model 编码 → 解码 → 再编码，两次编码字节形态
/// 一致（version=1 additive 加列不引入重编码漂移，重复落读不累积改写）。
#[test]
fn run_node_record编解码再编码字节形态一致() {
    let record = RunNodeRecord::new(
        "run-encode-idem",
        "chg-demo",
        2,
        &full_metrics_entry(),
        1_727_000_300_000,
    );
    let first = native_model::encode(&record).expect("首次 encode 应成功");
    let (decoded, version) =
        native_model::decode::<RunNodeRecord>(first.clone()).expect("decode 应成功");
    assert_eq!(version, 1);
    let second = native_model::encode(&decoded).expect("再 encode 应成功");
    assert_eq!(first, second, "两次编码字节形态一致（无重编码漂移）");
}

/// 组合（AC-5 写读同字段集）：真件 Store 经 finish_change_run 单事务落库后
/// `list_run_nodes` 读回四列逐字段一致（写读同字段集锚；读面半边见
/// store_test.rs 节）。
#[test]
fn run_node_record真件落库读回四列逐字段一致() {
    use workflow::state::{
        ChangeStateRecord, ChangeStatus, RunFinishCommand, RunNodeEntry as Entry, RunStartCommand,
        RunStatus,
    };

    let db_dir = tempfile::Builder::new()
        .prefix("store-test-run-node-record-roundtrip-")
        .tempdir()
        .expect("创建临时目录失败");
    let store = Store::open_workspace(&db_dir.path().join("ws.redb"))
        .unwrap_or_else(|e| panic!("open_workspace 应成功: {e}"));
    store
        .create_change_record(ChangeStateRecord {
            id: "chg-roundtrip".to_owned(),
            name: "roundtrip".to_owned(),
            title: "roundtrip".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 1_000,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档种子应成功");
    store
        .start_change_run(&RunStartCommand {
            run_id: "run-roundtrip".to_owned(),
            change_id: "chg-roundtrip".to_owned(),
            started_at: 1_727_000_000_000,
        })
        .expect("发起应成功");

    let command = RunFinishCommand {
        run_id: "run-roundtrip".to_owned(),
        change_id: "chg-roundtrip".to_owned(),
        status: RunStatus::Completed,
        reason: None,
        finished_at: 1_727_000_300_000,
        nodes: vec![
            Entry {
                phase: "implement".to_owned(),
                attempt: 1,
                step: RunStepKind::Executor,
                instance_no: 0,
                status: RunStepStatus::Passed,
                session_id: Some("ses-1".to_owned()),
                detail: Some("实现完成".to_owned()),
                output_ref: None,
                started_at: 1_727_000_000_000,
                ended_at: Some(1_727_000_200_000),
                token_input: Some(12_000),
                token_output: Some(3_400),
            },
            Entry {
                phase: "implement".to_owned(),
                attempt: 1,
                step: RunStepKind::StaticCheck,
                instance_no: 0,
                status: RunStepStatus::Passed,
                session_id: None,
                detail: None,
                output_ref: None,
                started_at: 1_727_000_200_000,
                ended_at: None,
                token_input: None,
                token_output: None,
            },
        ],
        edges: Vec::new(),
    };
    store
        .finish_change_run(&command)
        .expect("finish_change_run 应成功");

    let rows = store
        .list_run_nodes("run-roundtrip")
        .expect("list_run_nodes 应成功");
    assert_eq!(rows.len(), 2);
    // 四列逐字段与命令载荷一致（写读同字段集——node_key 主键防重不窜行）
    assert_eq!(rows[0].started_at, 1_727_000_000_000);
    assert_eq!(rows[0].ended_at, Some(1_727_000_200_000));
    assert_eq!(rows[0].token_input, Some(12_000));
    assert_eq!(rows[0].token_output, Some(3_400));
    assert_eq!(rows[1].started_at, 1_727_000_200_000);
    assert_eq!(rows[1].ended_at, None, "None 列读回原样");
    assert_eq!(rows[1].token_input, None);
    assert_eq!(rows[1].token_output, None);
    assert_eq!(rows[0].timestamp, 1_727_000_300_000, "整包同刻读回");
}

// ---------------------------------------------------------------------------
// run 节点行 v1 线格式冻结守卫（bincode 非自描述：字段顺序 / 枚举下标即协议）
// ---------------------------------------------------------------------------

mod frozen_run_node_key_serde {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &u128, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{value:#034x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u128, D::Error> {
        let text = String::deserialize(deserializer)?;
        u128::from_str_radix(text.trim_start_matches("0x"), 16).map_err(serde::de::Error::custom)
    }
}

/// 冻结的 v1 步词汇（与 `RunStepKind` 当前 21 值顺序逐位一致）。新增变体只能
/// 追加在本枚举尾部；中插 / 重排会令 `run_node_record_v1线格式冻结守卫` 失败。
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum FrozenRunStepKind {
    Executor,
    Evaluator,
    Decision,
    StaticCheck,
    TestExecution,
    MutationTest,
    Clean,
    PhaseStart,
    PhaseLog,
    VerdictGate,
    RetryGate,
    WhitelistGate,
    Preflight,
    Commit,
    Rebase,
    ResolveConflicts,
    Merge,
    SpecSync,
    Cleanup,
    Seal,
    Finalize,
}

/// 冻结的 v1 步状态（四值顺序）。
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum FrozenRunStepStatus {
    Running,
    Passed,
    Failed,
    Stopped,
}

/// 冻结的 v1 `RunNodeRecord` 字段面：与当前结构逐字段同序（含 `node_key`
/// serde 定制）。本副本刻意不复用 `RunNodeRecord`，否则扩字段 / 改枚举时
/// 「新旧两侧一起漂移」，守卫即失效。
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[native_model(id = 16, version = 1)]
struct RunNodeRecordV1Frozen {
    #[serde(with = "frozen_run_node_key_serde")]
    node_key: u128,
    run_id: String,
    change_id: String,
    phase: String,
    attempt: u32,
    step: FrozenRunStepKind,
    instance_no: u32,
    status: FrozenRunStepStatus,
    session_id: Option<String>,
    detail: Option<String>,
    output_ref: Option<String>,
    started_at: i64,
    ended_at: Option<i64>,
    token_input: Option<u64>,
    token_output: Option<u64>,
    timestamp: i64,
}

/// v1 线格式冻结守卫：以冻结副本编码，按现模型解码须逐字段还原。
///
/// 该用例失败即代表 bincode 线格式发生了**未版本化**的原地变更：
/// 字段中插 / 枚举中插 → 存量行整体错位或 EOF 解码失败。修复范式：
/// bump `RunNodeRecord` 的 `native_model` version 并配 `from` 升级链（或显式
/// 迁移），MUST NOT 只加 `#[serde(default)]`（bincode 不兜底缺字段）。
#[test]
fn run_node_record_v1线格式冻结守卫_未版本化字段或枚举中插即失败() {
    let node_key = pack_run_seq_key("run-frozen", 7);
    let frozen = RunNodeRecordV1Frozen {
        node_key,
        run_id: "run-frozen".to_owned(),
        change_id: "change-frozen".to_owned(),
        phase: "implement".to_owned(),
        attempt: 2,
        step: FrozenRunStepKind::PhaseLog,
        instance_no: 3,
        status: FrozenRunStepStatus::Passed,
        session_id: Some("session-frozen".to_owned()),
        detail: Some("详情".to_owned()),
        output_ref: Some("exec-frozen".to_owned()),
        started_at: 1_727_000_000_000,
        ended_at: Some(1_727_000_060_000),
        token_input: Some(12_000),
        token_output: Some(3_400),
        timestamp: 1_727_000_300_000,
    };
    let bytes = native_model::encode(&frozen).expect("冻结 v1 编码应成功");
    let (decoded, version) =
        native_model::decode::<RunNodeRecord>(bytes).expect("现模型必须可解码 v1 行");
    assert_eq!(version, 1);
    assert_eq!(decoded.node_key, node_key);
    assert_eq!(decoded.run_id, "run-frozen");
    assert_eq!(decoded.change_id, "change-frozen");
    assert_eq!(decoded.phase, "implement");
    assert_eq!(decoded.attempt, 2);
    assert_eq!(
        decoded.step,
        RunStepKind::PhaseLog,
        "步词汇枚举顺序漂移（中插 / 重排）——bincode 按下标编码，存量行会错位"
    );
    assert_eq!(decoded.instance_no, 3);
    assert_eq!(decoded.status, RunStepStatus::Passed);
    assert_eq!(decoded.session_id.as_deref(), Some("session-frozen"));
    assert_eq!(decoded.detail.as_deref(), Some("详情"));
    assert_eq!(decoded.output_ref.as_deref(), Some("exec-frozen"));
    assert_eq!(decoded.started_at, 1_727_000_000_000);
    assert_eq!(decoded.ended_at, Some(1_727_000_060_000));
    assert_eq!(decoded.token_input, Some(12_000));
    assert_eq!(decoded.token_output, Some(3_400));
    assert_eq!(decoded.timestamp, 1_727_000_300_000);
}

// ---------------------------------------------------------------------------
// provider 协议 / 输出上限两列演进（AC-1 / AC-2 / AC-3）：七参构造、v2→v3
// 升级链、降级半边、版本头、变体序号锚、模型组注册、serde 线值与拒收面、
// 遮蔽 Debug 扩位
// ---------------------------------------------------------------------------

/// 变体序号锚载体（bincode 尾随 u32 变体序号，字节级钉死）。
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[native_model::native_model(id = 701, version = 1)]
struct ProtocolOrdinalAnchor {
    protocol: AgentProviderProtocol,
}

#[test]
fn provider构造new七参载荷协议与上限逐字段保真且id置0() {
    // anthropic 臂：七字段逐字段保真（protocol 紧跟 name）
    let anthropic = AgentProviderRecord::new(
        "端点".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-ant-x".to_owned(),
        tiers("claude-x", "claude-m", "claude-y"),
        Some(200_000),
        Some(8192),
    );
    assert_eq!(anthropic.id, 0, "new 构造 id 恒置 0（写事务内 max+1 覆盖）");
    assert_eq!(anthropic.name, "端点");
    assert_eq!(
        anthropic.protocol,
        AgentProviderProtocol::Anthropic,
        "protocol 逐字段保真"
    );
    assert_eq!(anthropic.base_url, "https://api.anthropic.com");
    assert_eq!(anthropic.api_key, "sk-ant-x");
    assert_eq!(anthropic.models, tiers("claude-x", "claude-m", "claude-y"));
    assert_eq!(anthropic.context_length, Some(200_000));
    assert_eq!(anthropic.max_tokens, Some(8192), "max_tokens 逐字段保真");

    // openai 臂 + max_tokens = None（未配置语义，不落缺省字面）
    let openai = AgentProviderRecord::new(
        "端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    );
    assert_eq!(openai.protocol, AgentProviderProtocol::Openai);
    assert_eq!(openai.max_tokens, None, "None = 按协议缺省");
    assert_ne!(openai, anthropic, "协议 / 上限不同两记录可区分");
}

#[test]
fn provider构造可空列四组合逐字段透传零校验零缺省字面() {
    for (context_length, max_tokens) in [
        (None, None),
        (Some(0), None),
        (None, Some(0)),
        (Some(u64::MAX), Some(u64::MAX)),
    ] {
        let record = AgentProviderRecord::new(
            "可空列组合".to_owned(),
            AgentProviderProtocol::Anthropic,
            "https://api.anthropic.com".to_owned(),
            "sk-x".to_owned(),
            tiers("h", "m", "l"),
            context_length,
            max_tokens,
        );
        assert_eq!(
            record.context_length, context_length,
            "context_length 原样透传（组合 {context_length:?} / {max_tokens:?}）"
        );
        assert_eq!(
            record.max_tokens, max_tokens,
            "max_tokens 原样透传（构造侧零校验、不落 0 / 32000 缺省字面）"
        );
        // 往返保真（两列经编解码不漂移）
        assert_eq!(provider_roundtrip(&record), record);
    }
}

#[test]
fn provider构造字符串边界保真且不新增拒收面() {
    let long_url = format!("https://例子.测试/{}/v1", "x".repeat(1_200));
    // 空串 name / base_url / api_key + 三档全空串：构造合法（保存期拒收面在命令层）
    let blank = AgentProviderRecord::new(
        String::new(),
        AgentProviderProtocol::Anthropic,
        String::new(),
        String::new(),
        tiers("", "", ""),
        None,
        None,
    );
    assert_eq!(blank.name, "", "空 name 构造合法");
    assert_eq!(blank.base_url, "");
    assert_eq!(blank.api_key, "");
    assert_eq!(blank.models, tiers("", "", ""));

    // 超长 base_url + 特殊字符字段：构造合法且保真
    let special = AgentProviderRecord::new(
        "名 字\n\u{0}🎉".to_owned(),
        AgentProviderProtocol::Anthropic,
        long_url.clone(),
        "sk-带 空格 🎉".to_owned(),
        tiers("模型-🎉[1m]", "模型 [1m]", "claude-y"),
        Some(1),
        Some(4_096),
    );
    assert_eq!(special.base_url, long_url, "超长 base_url 不截断");
    assert_eq!(special.models.high, "模型-🎉[1m]", "[1m] 原文原样保存");
    assert_eq!(
        special.clone(),
        special,
        "特殊字符字段 Clone / PartialEq 保真"
    );
}

#[test]
fn provider_v2载荷升级为v3_protocol缺省openai与max_tokens缺省none() {
    let v2 = AgentProviderRecordV2 {
        id: 12,
        name: "存量 v2 供应".to_owned(),
        base_url: "https://legacy.example.com/v1".to_owned(),
        api_key: "sk-legacy-1234567890".to_owned(),
        models: tiers("v2-high", "v2-medium", "v2-low"),
        context_length: Some(131_072),
    };
    let bytes = native_model::encode(&v2).expect("encode v2 应成功");

    // v2 载荷可按 v2 形态解出（版本头 2）
    let (decoded_v2, version) =
        native_model::decode::<AgentProviderRecordV2>(bytes.clone()).expect("v2 载荷可按 v2 解码");
    assert_eq!(version, 2, "v2 形态封装为 version 2");
    assert_eq!(decoded_v2, v2);

    // 同一载荷逐级升级至 v3：协议缺省 openai、上限未配置，其余逐字段相等
    let (upgraded, _) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("v2 载荷应升级为 v3");
    assert_eq!(
        upgraded.protocol,
        AgentProviderProtocol::Openai,
        "存量行协议缺省 openai（行为零变化）"
    );
    assert_eq!(upgraded.max_tokens, None, "存量行上限未配置");
    assert_eq!(
        upgraded.context_length,
        Some(131_072),
        "已有 context_length 保留"
    );
    assert_eq!(upgraded.id, 12);
    assert_eq!(upgraded.name, "存量 v2 供应");
    assert_eq!(upgraded.base_url, "https://legacy.example.com/v1");
    assert_eq!(upgraded.api_key, "sk-legacy-1234567890");
    assert_eq!(upgraded.models, tiers("v2-high", "v2-medium", "v2-low"));
}

#[test]
fn provider_v1载荷经两级链升级读入且新列全缺省() {
    let v1 = AgentProviderRecordV1 {
        id: 13,
        name: "存量 v1 供应".to_owned(),
        base_url: "https://legacy.example.com/v1".to_owned(),
        api_key: "sk-legacy-v1-1234567890".to_owned(),
        models: tiers("v1-high", "v1-medium", "v1-low"),
    };
    let bytes = native_model::encode(&v1).expect("encode v1 应成功");

    // v1 → v2 → v3 → v4 逐级链（无跳级 From impl）
    let via_steps = AgentProviderRecord::from(AgentProviderRecordV4::from(
        AgentProviderRecordV3::from(AgentProviderRecordV2::from(v1.clone())),
    ));
    let (via_decode, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("v1 载荷应逐级升级");
    assert_eq!(version, 1, "decode 返回载荷头版本（升级链源版本）");
    assert_eq!(via_decode, via_steps, "版本机制升级与逐级 From 链产物一致");
    assert_eq!(via_decode.protocol, AgentProviderProtocol::Openai);
    assert_eq!(via_decode.max_tokens, None);
    assert_eq!(via_decode.context_length, None);
    assert_eq!(via_decode.id, 13);
    assert_eq!(via_decode.models, tiers("v1-high", "v1-medium", "v1-low"));
}

#[test]
fn provider_v2直达升级与降级半边逐字段对位() {
    let v1 = AgentProviderRecordV1 {
        id: 14,
        name: "直达供应".to_owned(),
        base_url: "https://api.example.com/v1".to_owned(),
        api_key: "sk-live-1234567890".to_owned(),
        models: tiers("h", "m", "l"),
    };

    // V1 → V2：补 context_length = None
    let v2 = AgentProviderRecordV2::from(v1.clone());
    assert_eq!(v2.id, v1.id);
    assert_eq!(v2.name, v1.name);
    assert_eq!(v2.base_url, v1.base_url);
    assert_eq!(v2.api_key, v1.api_key);
    assert_eq!(v2.models, v1.models);
    assert_eq!(v2.context_length, None, "V1→V2 补 context_length = None");

    // V2 → V3：补 protocol = Openai 与 max_tokens = None
    let v3 = AgentProviderRecord::from(AgentProviderRecordV4::from(AgentProviderRecordV3::from(
        v2.clone(),
    )));
    assert_eq!(v3.protocol, AgentProviderProtocol::Openai, "V2→V3 补协议");
    assert_eq!(v3.max_tokens, None, "V2→V3 补上限");
    assert_eq!(v3.context_length, v2.context_length);

    // 降级半边：V3 → V2 丢 protocol / max_tokens，其余保真
    let mut record = v3.clone();
    record.protocol = AgentProviderProtocol::Anthropic;
    record.max_tokens = Some(8192);
    let downgraded_v2 = AgentProviderRecordV2::from(AgentProviderRecordV3::from(
        AgentProviderRecordV4::from(record.clone()),
    ));
    assert_eq!(
        downgraded_v2, v2,
        "V3→V2 丢两新列后与升级源等值（其余保真）"
    );

    // V2 → V1 再丢 context_length
    let downgraded_v1 = AgentProviderRecordV1::from(downgraded_v2);
    assert_eq!(
        downgraded_v1, v1,
        "V2→V1 再丢 context_length（不承诺降级数据真实性）"
    );
}

#[test]
fn provider版本头五层逐字为5与4与3与2与1() {
    let record = AgentProviderRecord::new(
        "版本头".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        None,
        Some(8192),
    );
    let (_, version) = native_model::decode::<AgentProviderRecord>(
        native_model::encode(&record).expect("encode v4"),
    )
    .expect("decode v5");
    assert_eq!(version, 5, "当前形态版本头 5（efforts 列演进落位）");

    // v4 中转形态版本头 4（efforts 缺列，仅升级链解码目标）
    let v4 = AgentProviderRecordV4 {
        id: 1,
        name: "v4".to_owned(),
        protocol: AgentProviderProtocol::Anthropic,
        base_url: "u".to_owned(),
        api_key: "k".to_owned(),
        models: tiers("h", "m", "l"),
        context_length: None,
        max_tokens: Some(8192),
        web_search: false,
    };
    let (_, version) = native_model::decode::<AgentProviderRecordV4>(
        native_model::encode(&v4).expect("encode v4"),
    )
    .expect("decode v4");
    assert_eq!(version, 4, "v4 中转形态版本头 4（v3 → v4 升级链中段）");

    // v3 中转形态版本头 3（web_search 缺列，仅升级链解码目标）
    let v3 = AgentProviderRecordV3 {
        id: 1,
        name: "v3".to_owned(),
        protocol: AgentProviderProtocol::Anthropic,
        base_url: "u".to_owned(),
        api_key: "k".to_owned(),
        models: tiers("h", "m", "l"),
        context_length: None,
        max_tokens: Some(8192),
    };
    let (_, version) = native_model::decode::<AgentProviderRecordV3>(
        native_model::encode(&v3).expect("encode v3"),
    )
    .expect("decode v3");
    assert_eq!(version, 3, "v3 中转形态版本头 3");

    let v2 = AgentProviderRecordV2 {
        id: 1,
        name: "v2".to_owned(),
        base_url: "u".to_owned(),
        api_key: "k".to_owned(),
        models: tiers("h", "m", "l"),
        context_length: None,
    };
    let (_, version) = native_model::decode::<AgentProviderRecordV2>(
        native_model::encode(&v2).expect("encode v2"),
    )
    .expect("decode v2");
    assert_eq!(version, 2, "v2 中转形态版本头 2");

    let v1 = AgentProviderRecordV1 {
        id: 1,
        name: "v1".to_owned(),
        base_url: "u".to_owned(),
        api_key: "k".to_owned(),
        models: tiers("h", "m", "l"),
    };
    let (_, version) = native_model::decode::<AgentProviderRecordV1>(
        native_model::encode(&v1).expect("encode v1"),
    )
    .expect("decode v1");
    assert_eq!(version, 1, "v1 历史形态版本头 1");
}

#[test]
fn agent_provider_protocol变体序号锚_openai恰0_anthropic恰1字节级() {
    let openai = native_model::encode(&ProtocolOrdinalAnchor {
        protocol: AgentProviderProtocol::Openai,
    })
    .expect("encode Openai 锚");
    let anthropic = native_model::encode(&ProtocolOrdinalAnchor {
        protocol: AgentProviderProtocol::Anthropic,
    })
    .expect("encode Anthropic 锚");
    assert_eq!(
        &openai[8..12],
        &[0, 0, 0, 0],
        "Openai 编码恰序号 0（u32 小端，变体声明序即解码锚）"
    );
    assert_eq!(
        &anthropic[8..12],
        &[1, 0, 0, 0],
        "Anthropic 编码恰序号 1（重排即存量行协议读错）"
    );

    // 反向解码锚：序号字节 1 → Anthropic 命中
    let (decoded, _) =
        native_model::decode::<ProtocolOrdinalAnchor>(anthropic).expect("序号 1 解码应成功");
    assert_eq!(decoded.protocol, AgentProviderProtocol::Anthropic);
    // 越界序号拒解不 panic（防静默错位）
    let mut rogue = native_model::encode(&ProtocolOrdinalAnchor {
        protocol: AgentProviderProtocol::Openai,
    })
    .expect("encode 锚");
    rogue[8] = 2;
    assert!(
        native_model::decode::<ProtocolOrdinalAnchor>(rogue).is_err(),
        "序号 2 越界必须拒解"
    );
}

#[test]
fn provider模型组注册_当前形态id5版本5且中转形态不入库模型组() {
    // 注册锚：当前形态 id 5 / version 5（`efforts` 列演进落位）；四条中转
    // 形态同 id 不同版本，仅作升级链解码目标（无 `#[native_db]` 派生 → 结构上
    // 不可注册进库模型组）
    assert_eq!(
        <AgentProviderRecord as native_model::Model>::native_model_id(),
        5
    );
    assert_eq!(
        <AgentProviderRecord as native_model::Model>::native_model_version(),
        5,
        "当前形态版本头逐字 5（v4 → v5 升级链顶，efforts 列在此落位）"
    );
    // 升级链逐级锚：v1 = 1 → v2 = 2 → v3 = 3 → v4 = 4 → v5 = 5（同 id、无跳级）
    assert_eq!(
        <AgentProviderRecordV4 as native_model::Model>::native_model_version(),
        4,
        "v4 中转形态版本头逐字 4（efforts 缺列）"
    );
    assert_eq!(
        <AgentProviderRecordV4 as native_model::Model>::native_model_id(),
        5,
        "v4 中转形态与当前形态同 id"
    );
    assert_eq!(
        <AgentProviderRecordV3 as native_model::Model>::native_model_version(),
        3,
        "v3 中转形态版本头逐字 3（v2 → v3 升级链中段）"
    );
    assert_eq!(
        <AgentProviderRecordV3 as native_model::Model>::native_model_id(),
        5,
        "v3 中转形态与当前形态同 id（同一 provider 记录的版本链）"
    );
    assert_eq!(
        <AgentProviderRecordV2 as native_model::Model>::native_model_version(),
        2,
        "v2 中转形态版本头逐字 2"
    );
    assert_eq!(
        <AgentProviderRecordV1 as native_model::Model>::native_model_version(),
        1,
        "v1 历史形态版本头逐字 1"
    );

    // 全局库（user 维度）以当前形态落库可读：模型组注册成功的运行时半边
    let dir = tempfile::Builder::new()
        .prefix("store-test-provider-group-")
        .tempdir()
        .expect("创建临时目录失败");
    let stores = crate::store::WorkspaceStores::open(dir.path()).expect("打开全局库应成功");
    let record = AgentProviderRecord::new(
        "组注册".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        Some(200_000),
        Some(8192),
    );
    let stored = stores
        .global()
        .upsert_agent_provider(record)
        .expect("provider 落库应成功（模型组注册面）");
    let listed = stores.global().list_agent_providers().expect("清单应成功");
    assert_eq!(listed, vec![stored.clone()], "清单回读落库记录");
    assert_eq!(
        listed[0].protocol,
        AgentProviderProtocol::Anthropic,
        "新列经真库往返不漂移"
    );
    assert_eq!(listed[0].max_tokens, Some(8192));
}

#[test]
fn provider_serde线值协议小驼峰与上限键在案() {
    let record = AgentProviderRecord::new(
        "线值".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        Some(200_000),
        Some(8192),
    );
    let value = serde_json::to_value(&record).expect("serialize 应成功");
    assert_eq!(
        value["protocol"],
        serde_json::json!("anthropic"),
        "协议线值逐字 anthropic（camelCase 值域）"
    );
    assert_eq!(
        value["maxTokens"],
        serde_json::json!(8192),
        "maxTokens 键在线且携数值"
    );

    let openai = AgentProviderRecord {
        protocol: AgentProviderProtocol::Openai,
        ..record.clone()
    };
    assert_eq!(
        serde_json::to_value(&openai).expect("serialize")["protocol"],
        serde_json::json!("openai"),
        "协议线值逐字 openai"
    );

    // None → null，反序列化后与 PartialEq 相等
    let none_tokens = AgentProviderRecord {
        max_tokens: None,
        ..record.clone()
    };
    let none_value = serde_json::to_value(&none_tokens).expect("serialize");
    assert_eq!(none_value["maxTokens"], serde_json::Value::Null);
    let back: AgentProviderRecord = serde_json::from_value(value).expect("deserialize 应成功");
    assert_eq!(back, record, "线值往返逐字段相等");
}

#[test]
fn provider_serde缺列兼容_协议缺省openai与上限缺省none() {
    let record = AgentProviderRecord::new(
        "缺列".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    );
    let value = serde_json::to_value(&record).expect("serialize");

    // protocol 键缺席 → Openai（#[serde(default)]）
    let mut no_protocol = value.clone();
    no_protocol
        .as_object_mut()
        .expect("object 形态")
        .remove("protocol");
    let back: AgentProviderRecord = serde_json::from_value(no_protocol).expect("缺协议键可读");
    assert_eq!(
        back.protocol,
        AgentProviderProtocol::Openai,
        "缺列读兼容：协议缺省 openai"
    );

    // maxTokens 键缺席 → None
    let mut no_tokens = value.clone();
    no_tokens
        .as_object_mut()
        .expect("object 形态")
        .remove("maxTokens");
    let back: AgentProviderRecord = serde_json::from_value(no_tokens).expect("缺上限键可读");
    assert_eq!(back.max_tokens, None, "缺列读兼容：上限未配置");

    // 两键同时缺席（v2 线格式）→ 记录可读且语义等于升级结果
    let mut v2_wire = value;
    {
        let object = v2_wire.as_object_mut().expect("object 形态");
        object.remove("protocol");
        object.remove("maxTokens");
    }
    let back: AgentProviderRecord = serde_json::from_value(v2_wire).expect("v2 线格式可读");
    assert_eq!(back.protocol, AgentProviderProtocol::Openai);
    assert_eq!(back.max_tokens, None);
    assert_eq!(back.name, "缺列");
    assert_eq!(back.models, tiers("h", "m", "l"));
}

#[test]
fn provider_serde非法载荷拒收不静默兜底() {
    let base = serde_json::to_value(AgentProviderRecord::new(
        "非法载荷".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-x".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    ))
    .expect("serialize");

    // 协议非法线值（大小写变体 / 未知枚举 / 空串 / null）→ Err
    for illegal in [
        serde_json::json!("Openai"),
        serde_json::json!("claude"),
        serde_json::json!(""),
        serde_json::Value::Null,
    ] {
        let mut value = base.clone();
        value
            .as_object_mut()
            .expect("object 形态")
            .insert("protocol".to_owned(), illegal.clone());
        assert!(
            serde_json::from_value::<AgentProviderRecord>(value).is_err(),
            "协议非法线值 {illegal} 必须拒收（值域受控，不静默兜底）"
        );
    }

    // 上限非法形态（负值 / 小数 / 字符串 / 超 u64 上界）→ Err
    for illegal in [
        serde_json::json!(-1),
        serde_json::json!(1.5),
        serde_json::json!("8192"),
        // u64::MAX + 1（超出 u64 上界，serde_json 以 f64 承载后仍须拒解）
        serde_json::from_str::<serde_json::Value>("18446744073709551616").expect("JSON 数值解析"),
    ] {
        let mut value = base.clone();
        value
            .as_object_mut()
            .expect("object 形态")
            .insert("maxTokens".to_owned(), illegal.clone());
        assert!(
            serde_json::from_value::<AgentProviderRecord>(value).is_err(),
            "上限非法形态 {illegal} 必须拒收"
        );
    }
}

#[test]
fn provider遮蔽debug含协议与上限两位且api_key位仍遮蔽() {
    for protocol in [
        AgentProviderProtocol::Openai,
        AgentProviderProtocol::Anthropic,
    ] {
        let record = AgentProviderRecord::new(
            "遮蔽扩位".to_owned(),
            protocol,
            "https://api.example.com/v1".to_owned(),
            "sk-live-1234567890".to_owned(),
            tiers("h", "m", "l"),
            None,
            Some(8192),
        );
        let debug_text = format!("{record:?}");
        assert!(
            debug_text.contains(&format!("protocol: {protocol:?}")),
            "Debug 输出含 protocol 位（{protocol:?}），实际: {debug_text}"
        );
        assert!(
            debug_text.contains("max_tokens: Some(8192)"),
            "Debug 输出含 max_tokens 位，实际: {debug_text}"
        );
        assert!(
            debug_text.contains("api_key: \"sk-***890\""),
            "api_key 位仍为 sk-***abc 遮蔽形态，实际: {debug_text}"
        );
        assert!(
            !debug_text.contains("sk-live-1234567890"),
            "全文不含明文 key，实际: {debug_text}"
        );
    }

    // 两列 None 形态：位不缺失（呈现 None）
    let none_record = AgentProviderRecord::new(
        "遮蔽缺列".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    );
    let debug_text = format!("{none_record:?}");
    assert!(
        debug_text.contains("context_length: None") && debug_text.contains("max_tokens: None"),
        "两列 None 时位不缺失，实际: {debug_text}"
    );
}

#[test]
fn provider遮蔽debug兜底与极端上限位面且不改partial_eq() {
    // api_key 空串 / 长度 < 3：恒 sk-*** 全遮蔽（既有兜底不回归）
    for api_key in ["", "a", "ab", "abc"] {
        let record = AgentProviderRecord::new(
            "兜底".to_owned(),
            AgentProviderProtocol::Anthropic,
            "https://api.anthropic.com".to_owned(),
            api_key.to_owned(),
            tiers("h", "m", "l"),
            None,
            Some(0),
        );
        let debug_text = format!("{record:?}");
        assert!(
            debug_text.contains("api_key: \"sk-***\""),
            "api_key={api_key:?} 时全遮蔽，实际: {debug_text}"
        );
        assert!(
            debug_text.contains("max_tokens: Some(0)"),
            "max_tokens = Some(0) 位面原样呈现，实际: {debug_text}"
        );
    }

    let huge = AgentProviderRecord::new(
        "极端上限".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("h", "m", "l"),
        Some(u64::MAX),
        Some(u64::MAX),
    );
    assert!(
        format!("{huge:?}").contains("max_tokens: Some(18446744073709551615)"),
        "u64::MAX 位面原样呈现"
    );

    // Debug 不改变 PartialEq：同内容两记录相等；仅协议不同则不等
    let twin = huge.clone();
    assert_eq!(twin, huge, "同内容两记录相等");
    let flipped = AgentProviderRecord {
        protocol: AgentProviderProtocol::Openai,
        ..huge
    };
    assert_ne!(flipped, twin, "仅 protocol 不同则不等");
}

// ---------------------------------------------------------------------------
// provider v4：web_search 列（AC-8 / AC-2 存储面）
// ---------------------------------------------------------------------------

/// `with_web_search` 构造载荷底（七参 new + 链式开关）。
fn provider_with_switch(web_search: bool) -> AgentProviderRecord {
    AgentProviderRecord::new(
        "开关供应".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-ant-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        Some(8192),
    )
    .with_web_search(web_search)
}

#[test]
fn with_web_search构造置位且其余七字段逐字段保真() {
    for web_search in [true, false] {
        let record = provider_with_switch(web_search);

        assert_eq!(record.web_search, web_search, "链式开关按入参置位");
        assert_eq!(record.id, 0, "id 仍置 0（写事务内分配）");
        assert_eq!(record.name, "开关供应");
        assert_eq!(record.protocol, AgentProviderProtocol::Anthropic);
        assert_eq!(record.base_url, "https://api.anthropic.com");
        assert_eq!(record.api_key, "sk-ant-1234567890");
        assert_eq!(record.models, tiers("m-high", "m-medium", "m-low"));
        assert_eq!(record.context_length, Some(200_000));
        assert_eq!(record.max_tokens, Some(8192));
    }
}

#[test]
fn new不带构造器时web_search缺省关且链式覆盖无累积() {
    let plain = AgentProviderRecord::new(
        "缺省供应".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    );
    assert!(
        !plain.web_search,
        "new 缺省 false（38 处调用点零改的语义依据）"
    );
    assert_eq!(plain.id, 0, "id 仍置 0");

    let toggled = provider_with_switch(true).with_web_search(false);
    assert!(!toggled.web_search, "true → false：后者覆盖");
    let toggled_back = provider_with_switch(false).with_web_search(true);
    assert!(toggled_back.web_search, "false → true：后者覆盖");
}

#[test]
fn v3到v4升级读入web_search为false且其余字段逐字段相等() {
    let legacy = AgentProviderRecordV3 {
        id: 21,
        name: "存量三重".to_owned(),
        protocol: AgentProviderProtocol::Anthropic,
        base_url: "https://api.anthropic.com".to_owned(),
        api_key: "sk-legacy-1234567890".to_owned(),
        models: tiers("v3-high", "v3-medium", "v3-low"),
        context_length: Some(131_072),
        max_tokens: Some(8192),
    };
    let bytes = native_model::encode(&legacy).expect("encode v3 应成功");
    let (upgraded, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("v3 载荷应逐级升级至 v4");

    assert_eq!(version, 3, "decode 返回载荷头源版本 3");
    assert!(
        !upgraded.web_search,
        "存量行升级 web_search = false（行为零变化）"
    );
    assert_eq!(upgraded.id, legacy.id);
    assert_eq!(upgraded.name, legacy.name);
    assert_eq!(upgraded.protocol, legacy.protocol);
    assert_eq!(upgraded.base_url, legacy.base_url);
    assert_eq!(upgraded.api_key, legacy.api_key);
    assert_eq!(upgraded.models, legacy.models);
    assert_eq!(upgraded.context_length, legacy.context_length);
    assert_eq!(upgraded.max_tokens, legacy.max_tokens);
}

#[test]
fn v1到v2到v3到v4三级链升级对齐_web_search关且协议缺省openai() {
    let legacy = AgentProviderRecordV1 {
        id: 33,
        name: "四级链".to_owned(),
        base_url: "https://legacy.example.com/v1".to_owned(),
        api_key: "sk-legacy-1234567890".to_owned(),
        models: tiers("v1-high", "v1-medium", "v1-low"),
    };
    let bytes = native_model::encode(&legacy).expect("encode v1 应成功");
    let (upgraded, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("v1 载荷应逐级升级至 v4");

    assert_eq!(version, 1, "decode 返回载荷头源版本 1");
    assert!(!upgraded.web_search, "web_search = false（缺列读兼容）");
    assert_eq!(
        upgraded.protocol,
        AgentProviderProtocol::Openai,
        "protocol 缺省 openai（v2→v3 升级档）"
    );
    assert_eq!(upgraded.max_tokens, None, "v3 补列的 max_tokens 为 None");
    assert_eq!(
        upgraded.context_length, None,
        "v2 补列的 context_length 为 None"
    );
    assert_eq!(upgraded.id, legacy.id);
    assert_eq!(upgraded.name, legacy.name);
    assert_eq!(upgraded.base_url, legacy.base_url);
    assert_eq!(upgraded.api_key, legacy.api_key);
    assert_eq!(upgraded.models, legacy.models);

    // 逐级链 From 与版本机制同口径（无跳级 From）
    let by_chain = AgentProviderRecord::from(AgentProviderRecordV4::from(
        AgentProviderRecordV3::from(AgentProviderRecordV2::from(legacy.clone())),
    ));
    assert_eq!(by_chain, upgraded, "逐级链与版本机制产出逐字段一致");
}

#[test]
fn 降级半边_v4到v3丢web_search其余保真且降级产物不作数据承诺() {
    let record = provider_with_switch(true);
    let v3 = AgentProviderRecordV3::from(AgentProviderRecordV4::from(record.clone()));

    assert_eq!(v3.id, record.id);
    assert_eq!(v3.name, record.name);
    assert_eq!(v3.protocol, record.protocol);
    assert_eq!(v3.base_url, record.base_url);
    assert_eq!(v3.api_key, record.api_key);
    assert_eq!(v3.models, record.models);
    assert_eq!(v3.context_length, record.context_length);
    assert_eq!(v3.max_tokens, record.max_tokens);

    // 降级再升级回来：新字段归缺省（可逆性不成立）
    let roundtripped = AgentProviderRecord::from(AgentProviderRecordV4::from(
        AgentProviderRecordV3::from(AgentProviderRecordV2::from(AgentProviderRecordV1 {
            id: record.id,
            name: record.name.clone(),
            base_url: record.base_url.clone(),
            api_key: record.api_key.clone(),
            models: record.models.clone(),
        })),
    ));
    assert!(
        !roundtripped.web_search,
        "降级再升级后 web_search 归 false（降级形态不作数据承诺）"
    );
    assert_eq!(roundtripped.protocol, AgentProviderProtocol::Openai);
    assert_eq!(roundtripped.max_tokens, None);
}

#[test]
fn web_search的serde线格式与缺列兼容() {
    let record = provider_with_switch(true);
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(
        value["webSearch"],
        serde_json::json!(true),
        "线键 webSearch 为布尔"
    );

    let back: AgentProviderRecord = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, record, "webSearch: true 往返相等");

    let off_value = serde_json::to_value(provider_with_switch(false)).expect("序列化成功");
    assert_eq!(off_value["webSearch"], serde_json::json!(false));
    let off_back: AgentProviderRecord = serde_json::from_value(off_value).expect("反序列化成功");
    assert!(!off_back.web_search, "webSearch: false 往返相等");

    // 旧 JSON 缺 webSearch 键 → false（#[serde(default)]）
    let mut legacy = serde_json::to_value(provider_with_switch(true)).expect("序列化成功");
    legacy
        .as_object_mut()
        .expect("object 形态")
        .remove("webSearch");
    let legacy_back: AgentProviderRecord =
        serde_json::from_value(legacy).expect("缺列反序列化成功");
    assert!(
        !legacy_back.web_search,
        "缺 webSearch 键解为 false（旧线格式读兼容）"
    );
}

#[test]
fn web_search非法载荷拒收_字符串与数字与null均err() {
    for invalid in [
        serde_json::json!("true"),
        serde_json::json!(1),
        serde_json::Value::Null,
    ] {
        let mut value = serde_json::to_value(provider_with_switch(true)).expect("序列化成功");
        value
            .as_object_mut()
            .expect("object")
            .insert("webSearch".to_owned(), invalid.clone());
        assert!(
            serde_json::from_value::<AgentProviderRecord>(value).is_err(),
            "webSearch = {invalid} 必须 Err（值域受控、null 不静默兜底为 false）"
        );
    }
}

#[test]
fn 遮蔽debug补齐web_search位且api_key位仍遮蔽() {
    let on = format!("{:?}", provider_with_switch(true));
    assert!(
        on.contains("web_search: true"),
        "Debug 含 web_search 位，实际: {on}"
    );
    assert!(on.contains("sk-***890"), "api_key 位仍为遮蔽形态");
    assert!(!on.contains("sk-ant-1234567890"), "全文无明文 key");

    let off = format!("{:?}", provider_with_switch(false));
    assert!(off.contains("web_search: false"), "false 形态同在位");

    // 空串 / 长度 < 3 的 key 仍全遮蔽（既有兜底不回归）
    for api_key in ["", "ab"] {
        let record = AgentProviderRecord::new(
            "短键".to_owned(),
            AgentProviderProtocol::Openai,
            "https://api.example.com/v1".to_owned(),
            api_key.to_owned(),
            tiers("h", "m", "l"),
            None,
            None,
        )
        .with_web_search(true);
        let debug_text = format!("{record:?}");
        assert!(
            debug_text.contains("sk-***"),
            "短键全遮蔽形态（key={api_key:?}）: {debug_text}"
        );
    }
}

#[test]
fn 含web_search块的session_event_record往返保真且无schema版本升级() {
    use agent::{AgentCitation, WebSearchSource};

    let raw_use = serde_json::json!({
        "type": "server_tool_use",
        "id": "srvtoolu_1",
        "name": "web_search",
        "input": { "query": "今日汇率" },
        "encrypted_content": "use 加密索引 🎉",
    });
    let raw_result = serde_json::json!({
        "type": "web_search_tool_result",
        "tool_use_id": "srvtoolu_1",
        "content": [{ "type": "web_search_result", "url": "https://a/1" }],
        "encrypted_content": "结果加密索引",
    });
    let citation_raw = serde_json::json!({ "url": "https://cite/1", "encrypted_index": "x" });

    let record = SessionEventRecord::new(
        "ses-web-search",
        event(
            0,
            AgentEventKind::Message {
                role: AgentMessageRole::Assistant,
                blocks: vec![
                    AgentBlock::WebSearch {
                        id: "srvtoolu_1".to_owned(),
                        query: "今日汇率".to_owned(),
                        results: vec![WebSearchSource {
                            url: "https://a/1".to_owned(),
                            title: Some("甲".to_owned()),
                            page_age: None,
                        }],
                        error: None,
                        raw_use: Some(raw_use.clone()),
                        raw_result: Some(raw_result.clone()),
                    },
                    AgentBlock::Text {
                        text: "带引用正文".to_owned(),
                        citations: Some(vec![AgentCitation {
                            url: Some("https://cite/1".to_owned()),
                            title: None,
                            cited_text: None,
                            raw: citation_raw.clone(),
                        }]),
                    },
                ],
                parent_tool_use_id: None,
            },
        ),
    );

    let back = roundtrip(&record);

    assert_eq!(back, record, "含新块的记录往返逐字段相等");
    let back_event = back.event().expect("载荷原文可解析为 AgentEvent");
    let AgentEventKind::Message { blocks, .. } = &back_event.kind else {
        panic!("应为 Message 事件");
    };
    let AgentBlock::WebSearch {
        raw_use: back_use,
        raw_result: back_result,
        ..
    } = &blocks[0]
    else {
        panic!("首块应为 WebSearch");
    };
    assert_eq!(
        serde_json::to_string(back_use.as_ref().expect("rawUse 在场")).expect("序列化成功"),
        serde_json::to_string(&raw_use).expect("序列化成功"),
        "raw_use 逐字节不变"
    );
    assert_eq!(
        serde_json::to_string(back_result.as_ref().expect("rawResult 在场")).expect("序列化成功"),
        serde_json::to_string(&raw_result).expect("序列化成功"),
        "raw_result 逐字节不变"
    );
    let AgentBlock::Text { citations, .. } = &blocks[1] else {
        panic!("第二块应为 Text");
    };
    assert_eq!(
        citations.as_ref().expect("citations 在场")[0].raw,
        citation_raw,
        "citations 原样往返"
    );

    // 事件 payload 为自描述 JSON：store 转录模型版本头不变（无 schema 升级）
    let (_, version) = native_model::decode::<SessionEventRecord>(
        native_model::encode(&record).expect("encode 成功"),
    )
    .expect("decode 成功");
    assert_eq!(
        version, 1,
        "SessionEventRecord 版本头仍为 1（事件 payload 自描述，无 schema 版本升级）"
    );

    // 旧 Text JSON（无 citations）反序列化读出 None
    let legacy_text: AgentBlock =
        serde_json::from_value(serde_json::json!({ "kind": "text", "text": "旧正文" }))
            .expect("旧 JSON 可读");
    assert!(matches!(&legacy_text, AgentBlock::Text { citations, .. } if citations.is_none()));
}

// ---------------------------------------------------------------------------
// 信封新增字段的零迁移口径（agent-event-turn-id）
//
// `model.rs` 与 `store.rs` 零改动（design D6）：本组用例是「零改动仍然成立」的
// 回归判据——新字段随载荷自然落键（`turnId`）、旧行缺键读出 `None`、**记录层**
// decode→encode 逐字节不变（缺键不被补成显式 `"turnId":null`），且字段面 / 版本
// 头 / 打包键零变化（AC-5 / AC-6）。
//
// 两层不可混：记录层（`Box<RawValue>` 原文，字节判等）与类型层（`AgentEvent`
// 往返，缺键补默认值）是同一机制的两个层级——D6 明令 MUST NOT 读出类型后重写
// 存量行，故两条路径的字节形态差异本身即是判据。
// ---------------------------------------------------------------------------

/// 指定轮归属的事件（新写入行形态）。
fn turn_event(seq: u64, turn_id: Option<i64>, kind: AgentEventKind) -> AgentEvent {
    let mut event = AgentEvent::stamp(turn_id, seq, kind);
    // 固定时间戳：等值断言与钟面无关（沿既有 `event()` 装置口径）
    event.timestamp_ms = 1727000000000 + seq as i64;
    event
}

/// 六变体各一枚（含永不由 `append_session_events` 写入的 `MessageDelta`——
/// `new()` 不看 `kind`，记录层零业务判别）。
fn six_variant_kinds() -> Vec<AgentEventKind> {
    vec![
        run_started(0).kind,
        AgentEventKind::MessageDelta {
            parent_tool_use_id: Some("tu-1".to_owned()),
            delta: agent::AgentDelta::Text {
                text: "增量".to_owned(),
            },
        },
        message(2).kind,
        system_notice(3).kind,
        turn_done(4).kind,
        raw(5).kind,
    ]
}

/// 存量载荷形态：当前线格式删去 `turnId` 键后的原文（旧行无该键）。
fn legacy_payload(event: &AgentEvent) -> String {
    let mut value = serde_json::to_value(event).expect("序列化应成功");
    assert!(
        value
            .as_object_mut()
            .expect("顶层为对象")
            .remove("turnId")
            .is_some(),
        "前置：当前线格式含 turnId 键"
    );
    serde_json::to_string(&value).expect("序列化应成功")
}

/// 以原文直构记录（绕过 `new()` 的类型化序列化，模拟存量行）。
fn legacy_record(session_id: &str, event_key_seq: u64, payload: &str) -> SessionEventRecord {
    SessionEventRecord {
        event_key: pack_session_event_key(session_id, event_key_seq),
        session_id: session_id.to_owned(),
        event: serde_json::value::RawValue::from_string(payload.to_owned())
            .expect("原文为合法 JSON"),
    }
}

#[test]
fn 新行载荷原文含turn_id键且打包键字段零变化() {
    let record = SessionEventRecord::new("ses-turn", turn_event(5, Some(7), message(5).kind));

    let payload: serde_json::Value =
        serde_json::from_str(record.event.get()).expect("载荷原文可解析");
    assert_eq!(payload["turnId"], serde_json::json!(7), "新字段随载荷落键");
    assert_eq!(
        record.event_key,
        pack_session_event_key("ses-turn", 5),
        "event_key 仍打包自 (hash64(session_id), seq)——新字段不进键"
    );
    assert_eq!(record.seq(), 5);
    assert_eq!(record.session_id(), "ses-turn");
}

#[test]
fn 新行经native_model往返逐字段保真且轮归属回读相等() {
    let record = SessionEventRecord::new("ses-turn", turn_event(5, Some(7), message(5).kind));

    let decoded = roundtrip(&record);

    assert_eq!(decoded, record, "记录层往返相等（版本头恒 1）");
    let event = decoded.event().expect("载荷原文可解析为 AgentEvent");
    assert_eq!(event.turn_id, Some(7), "轮归属回读相等");
    assert_eq!(
        event,
        turn_event(5, Some(7), message(5).kind),
        "整条事件逐字段等于写入值（AC-6 新行往返保真）"
    );
}

#[test]
fn 记录构造对六变体零业务判别且轮归属逐字相等() {
    for kind in six_variant_kinds() {
        let original = turn_event(3, Some(7), kind);
        let record = SessionEventRecord::new("ses-six", original.clone());

        let payload: serde_json::Value =
            serde_json::from_str(record.event.get()).expect("载荷原文可解析");
        assert_eq!(
            payload["turnId"],
            serde_json::json!(7),
            "变体 {:?} 的轮归属逐字落键",
            original.kind
        );
        assert_eq!(
            record.event().expect("类型化视图可解析").turn_id,
            Some(7),
            "new() 不看 kind，六变体一律回读"
        );
    }
}

#[test]
fn 轮归属四形态落库回读逐字相等不截断不改符号() {
    for turn_id in [Some(0_i64), Some(-1), Some(i64::MIN), Some(i64::MAX)] {
        let original = turn_event(1, turn_id, message(1).kind);
        let record = SessionEventRecord::new("ses-extremes", original.clone());

        let decoded = roundtrip(&record);
        let event = decoded.event().expect("载荷原文可解析");
        assert_eq!(event.turn_id, turn_id, "轮归属回读逐字相等: {turn_id:?}");

        let payload: serde_json::Value =
            serde_json::from_str(record.event.get()).expect("载荷原文可解析");
        assert_eq!(
            payload["turnId"],
            serde_json::to_value(turn_id).expect("Option<i64> 可 JSON 化"),
            "载荷原文数字不截断、不改符号: {turn_id:?}"
        );
    }
}

#[test]
fn 轮归属none落库时载荷原文仍留显式null键() {
    let record = SessionEventRecord::new("ses-none", turn_event(0, None, message(0).kind));

    let payload: serde_json::Value = serde_json::from_str(record.event.get()).expect("可解析");
    let object = payload.as_object().expect("顶层为对象");
    assert!(
        object.contains_key("turnId"),
        "键恒在纪律在落库原文层同样成立（不因存储面省略键），实际: {object:?}"
    );
    assert_eq!(payload["turnId"], serde_json::Value::Null);
    assert_eq!(
        record.event().expect("类型化视图可解析").turn_id,
        None,
        "null 回读为 None"
    );
}

#[test]
fn 旧行缺turn_id键经类型化视图读出none其余字段逐字不变() {
    for kind in six_variant_kinds() {
        let current = turn_event(2, Some(7), kind);
        let payload = legacy_payload(&current);
        let record = legacy_record("ses-legacy-turn", 2, &payload);

        let event = record
            .event()
            .expect("旧行必须可读（缺键不使整条事件解码失败）");
        assert_eq!(event.turn_id, None, "缺键读出 None");
        assert_eq!(event.seq, current.seq, "seq 逐字段不变");
        assert_eq!(event.timestamp_ms, current.timestamp_ms, "时间戳逐字段不变");
        assert_eq!(event.kind, current.kind, "kind 与变体字段逐字段不变");
        assert!(
            !payload.contains("turnId"),
            "前置：旧行原文不含 turnId 键，实际: {payload}"
        );
    }
}

#[test]
fn 旧行非法turn_id形态经类型化视图返回err() {
    let base = legacy_payload(&turn_event(0, None, message(0).kind));
    for invalid in ["\"x\"", "7.5", "[7]"] {
        let payload = base.replacen('{', &format!("{{\"turnId\":{invalid},"), 1);
        let record = legacy_record("ses-bad-turn", 0, &payload);

        assert!(
            record.event().is_err(),
            "非法 turnId 原文 {invalid} 必须 Err（default 只放行缺键、不吞类型错）"
        );
    }
    // 对照组：缺键可读
    assert!(legacy_record("ses-bad-turn", 0, &base).event().is_ok());
}

#[test]
fn 载荷原文为非对象合法json时类型化视图返回err() {
    for payload in ["null", "[]", "42"] {
        let record = legacy_record("ses-non-object", 0, payload);
        assert!(
            record.event().is_err(),
            "非对象原文 {payload} 必须 Err（新字段不改变既有错误面）"
        );
    }
}

#[test]
fn 旧行记录层解码重编码逐字节不变且原文不含turn_id() {
    let payload = legacy_payload(&turn_event(0, Some(7), message(0).kind));
    let record = legacy_record("ses-bytes", 0, &payload);

    let encoded = native_model::encode(&record).expect("encode 应成功");
    let (decoded, version) =
        native_model::decode::<SessionEventRecord>(encoded.clone()).expect("decode 应成功");
    assert_eq!(version, 1);
    assert_eq!(
        native_model::encode(&decoded).expect("reencode 应成功"),
        encoded,
        "旧行解码重编码逐字节不变（缺键不得被补成显式 turnId:null）"
    );
    assert!(
        !decoded.event.get().contains("turnId"),
        "重编码文本不含 turnId（缺键未被补默认值），实际: {}",
        decoded.event.get()
    );
}

#[test]
fn 类型层补默认值与记录层字节面不可混() {
    let payload = legacy_payload(&turn_event(0, Some(7), message(0).kind));
    let record = legacy_record("ses-layers", 0, &payload);

    let event = record.event().expect("类型化视图可解析");
    let retyped = serde_json::to_string(&event).expect("序列化应成功");

    assert_ne!(
        retyped, payload,
        "类型层往返会落出显式 turnId:null（MUST NOT 读出 AgentEvent 后重写存量行）"
    );
    assert!(retyped.contains("\"turnId\":null"), "差异键即 turnId");
    assert_eq!(
        record.event.get(),
        payload,
        "记录层原文保持未动（两条路径不互相污染）"
    );
}

#[test]
fn 旧行可被native_db删除_严格字节判等不误报() {
    let payload = legacy_payload(&turn_event(1, None, message(1).kind));
    let record = legacy_record("ses-turn-remove", 1, &payload);

    let mut models = native_db::Models::new();
    models
        .define::<SessionEventRecord>()
        .expect("定义 SessionEventRecord");
    let db = native_db::Builder::new()
        .create_in_memory(&models)
        .expect("建内存库");
    let rw = db.rw_transaction().expect("写事务");
    rw.insert(record.clone()).expect("落旧行");
    rw.commit().expect("提交");

    let r = db.r_transaction().expect("读事务");
    let scanned: Vec<SessionEventRecord> = r
        .scan()
        .primary::<SessionEventRecord>()
        .expect("扫描")
        .all()
        .expect("迭代")
        .collect::<Result<Vec<_>, _>>()
        .expect("收集");
    drop(r);
    assert_eq!(scanned, vec![record], "旧行原样读出（新字段不参与键）");
    assert_eq!(
        scanned[0].event().expect("类型化视图可解析").turn_id,
        None,
        "库里旧行回读仍为 None"
    );

    let rw = db.rw_transaction().expect("写事务");
    rw.remove(scanned[0].clone())
        .expect("旧行可删（严格字节判等不误报 IncorrectInputData）");
    rw.commit().expect("提交");
}

#[test]
fn 模型元数据与字段面零变化_无新列() {
    assert_eq!(
        <SessionEventRecord as native_model::Model>::native_model_id(),
        8,
        "native_model id 不变"
    );
    assert_eq!(
        <SessionEventRecord as native_model::Model>::native_model_version(),
        1,
        "版本头不变（零迁移：新字段只在 JSON 载荷内，不进 bincode 结构）"
    );

    // 字段面判据：serde 线格式顶层键恰三枚（无新列）
    let record = SessionEventRecord::new("ses-face", turn_event(0, Some(7), message(0).kind));
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("顶层为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["event", "eventKey", "sessionId"],
        "SessionEventRecord 字段面仍为三列（新字段只随 event 载荷透出）"
    );
}

#[test]
fn 新旧行混存同一会话按seq升序返回且各自轮归属两形态共存() {
    // 预置库：直写旧行（无 turnId）+ 当前格式标记，随后经 Store 追加新行
    let db_dir = tempfile::Builder::new()
        .prefix("store-test-turn-id-mixed-")
        .tempdir()
        .expect("创建临时目录失败");
    let path = db_dir.path().join("ws.redb");
    let legacy_payload_text = legacy_payload(&turn_event(0, Some(7), message(0).kind));
    let legacy = legacy_record("ses-mixed", 0, &legacy_payload_text);
    {
        let db = native_db::Builder::new()
            .create(crate::store::workspace_models(), &path)
            .expect("预置库失败");
        let rw = db.rw_transaction().expect("开启写事务失败");
        rw.insert(legacy.clone()).expect("写入旧行失败");
        rw.insert(crate::model::StoreMetaRecord {
            key: crate::model::WORKSPACE_STORE_FORMAT_KEY.to_owned(),
            format_version: crate::model::WORKSPACE_STORE_FORMAT_VERSION,
        })
        .expect("写入格式标记失败");
        rw.commit().expect("提交预置事务失败");
    }

    let store = Store::open_workspace(&path).expect("打开 workspace 库应成功");
    let fresh = turn_event(1, Some(7), turn_done(1).kind);
    store
        .append_session_events("ses-mixed", std::slice::from_ref(&fresh))
        .expect("追加新行应成功");

    let replayed = store
        .list_session_events("ses-mixed")
        .expect("转录重放应成功");
    assert_eq!(replayed.len(), 2, "新旧行共存于同一转录");
    assert_eq!(
        replayed.iter().map(|event| event.seq).collect::<Vec<_>>(),
        vec![0, 1],
        "排序仍按 (session_id, seq)——新字段不进键"
    );
    assert_eq!(replayed[0].turn_id, None, "旧行读出 None");
    assert_eq!(replayed[1].turn_id, Some(7), "新行读出轮归属");
    assert_eq!(replayed[1], fresh, "新行逐字段等于写入值");
}

// ---------------------------------------------------------------------------
// 本变更：字段 `///` 补齐 与 `#[specta(type = String)]` 三处的线面 / 类型图锚定
//
// 观测口径：`///` 不进落库编码（bincode 按字段序 / 枚举下标，注释无位面），故
// 「补 doc 后编解码逐字节不变」；`#[specta(type = String)]` 只改类型图、不改
// wire，故「serde JSON 仍给十六进制串」+「类型图字段类型为 string」两侧同断。
// ---------------------------------------------------------------------------

use specta::datatype::{DataType, Fields, Primitive};
use specta::{Format, Type};

/// 编码 → 解码 → 再编码三态字节相等（注释不入编码、字段序 / 枚举下标不变）。
fn assert_encode_stable<T>(record: &T, tag: &str)
where
    T: native_model::Model + serde::Serialize + std::fmt::Debug,
{
    let encoded = native_model::encode(record)
        .unwrap_or_else(|error| panic!("{tag}: encode 应成功: {error}"));
    let (decoded, _) = native_model::decode::<T>(encoded.clone())
        .unwrap_or_else(|error| panic!("{tag}: decode 应成功: {error}"));
    let reencoded = native_model::encode(&decoded)
        .unwrap_or_else(|error| panic!("{tag}: reencode 应成功: {error}"));
    assert_eq!(encoded, reencoded, "{tag}: 解码重编码逐字节相等");
}

/// 类型图字段面（**必须经 `specta_serde::Format`**：`serde(rename_all)` 在裸类型图
/// 里只是运行期属性，不应用即得源码名 `item_key`，与落库线名 `itemKey` 对不上）。
/// 返回格式化后的类型图与逐字段（线名 + 字段类型 `DataType`）。
fn specta_record_fields<T: Type>() -> (specta::Types, Vec<(String, DataType)>) {
    let mut types = specta::Types::default();
    let root = T::definition(&mut types);
    let types = specta_serde::Format
        .map_types(&types)
        .expect("Format 应用应成功")
        .into_owned();
    let DataType::Reference(specta::datatype::Reference::Named(reference)) = root else {
        panic!("记录模型根类型应为命名引用");
    };
    let named = types.get(&reference).expect("命名类型在类型图内");
    let Some(DataType::Struct(struct_type)) = named.ty.as_ref() else {
        panic!("记录模型应为命名结构体");
    };
    let Fields::Named(named_fields) = &struct_type.fields else {
        panic!("记录模型应有命名字段");
    };
    let fields = named_fields
        .fields
        .iter()
        .map(|(wire, field)| {
            (
                wire.to_string(),
                field
                    .ty
                    .clone()
                    .unwrap_or(DataType::Primitive(Primitive::str)),
            )
        })
        .collect();
    (types, fields)
}

/// 正向（AC-2）：三模型补 `///` 后 `encode → decode → encode` 三态字节相等。
#[test]
fn 补doc后三模型编解码逐字节稳定() {
    let phase = PhaseRecord {
        id: 7,
        change_id: "chg-doc".to_owned(),
        phase: "dev-design".to_owned(),
        attempt: 2,
        verdict: Verdict::Fail,
        report: "评估报告（带括号）".to_owned(),
        skipped: true,
        stale: false,
        backtrack_to: Some("dev-design".to_owned()),
        backtrack_reason: Some("回跳记因".to_owned()),
        executor_session_id: Some("ses-exec".to_owned()),
        evaluator_session_id: None,
        decision_session_id: None,
        start_at: Some(1),
        timestamp: 2,
    };
    assert_encode_stable(&phase, "PhaseRecord");

    let checklist = ChecklistItemRecord::new(
        7,
        3,
        ChecklistItem {
            item: "检查项".to_owned(),
            pass: false,
            evidence: "证据".to_owned(),
        },
    );
    assert_encode_stable(&checklist, "ChecklistItemRecord");

    let node = RunNodeRecord::new(
        "run-doc",
        "chg-doc",
        4,
        &workflow::state::RunNodeEntry {
            phase: "dev-design".to_owned(),
            attempt: 1,
            step: workflow::state::RunStepKind::Executor,
            instance_no: 0,
            status: workflow::state::RunStepStatus::Passed,
            session_id: Some("ses-exec".to_owned()),
            detail: Some("记因".to_owned()),
            output_ref: None,
            started_at: 1,
            ended_at: Some(2),
            token_input: Some(10),
            token_output: Some(20),
        },
        3,
    );
    assert_encode_stable(&node, "RunNodeRecord");
}

/// 正向（AC-2）：三处 `#[specta(type = String)]` 落地后线与类型图两侧一致——
/// serde JSON 仍给 `0x` 前缀十六进制串，类型图字段类型为 `string`（无该属性即
/// `u128` → number）。
#[test]
fn 三处specta字符串属性线面与类型图双侧一致() {
    let checklist = ChecklistItemRecord::new(
        1,
        0,
        ChecklistItem {
            item: "项".to_owned(),
            pass: true,
            evidence: "据".to_owned(),
        },
    );
    let node = RunNodeRecord::new(
        "run-specta",
        "chg-specta",
        0,
        &workflow::state::RunNodeEntry {
            phase: "dev-design".to_owned(),
            attempt: 1,
            step: workflow::state::RunStepKind::Executor,
            instance_no: 0,
            status: workflow::state::RunStepStatus::Running,
            session_id: None,
            detail: None,
            output_ref: None,
            started_at: 0,
            ended_at: None,
            token_input: None,
            token_output: None,
        },
        0,
    );
    let edge = RunEdgeRecord::new(
        "run-specta",
        "chg-specta",
        0,
        &workflow::state::RunEdgeEntry {
            from_node_key: "a".to_owned(),
            to_node_key: "b".to_owned(),
            edge_kind: workflow::state::RunEdgeKind::Feedback,
        },
        0,
    );

    for (wire, expected_keys) in [
        (
            serde_json::to_value(&checklist).expect("checklist 序列化"),
            vec!["evidence", "item", "itemKey", "pass", "phaseId"],
        ),
        (
            serde_json::to_value(&node).expect("node 序列化"),
            vec![
                "attempt",
                "changeId",
                "detail",
                "endedAt",
                "instanceNo",
                "nodeKey",
                "outputRef",
                "phase",
                "runId",
                "sessionId",
                "startedAt",
                "status",
                "step",
                "timestamp",
                "tokenInput",
                "tokenOutput",
            ],
        ),
        (
            serde_json::to_value(&edge).expect("edge 序列化"),
            vec![
                "changeId",
                "edgeKey",
                "edgeKind",
                "fromNodeKey",
                "runId",
                "timestamp",
                "toNodeKey",
            ],
        ),
    ] {
        let mut keys: Vec<&str> = wire
            .as_object()
            .expect("线格式为对象")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        let mut expected = expected_keys.clone();
        expected.sort();
        assert_eq!(keys, expected, "线格式键集与该模型字段面逐一对应");
        // 三处主键字段的线格式：`0x` 前缀十六进制串（属性不改 wire）
        let primary = ["itemKey", "nodeKey", "edgeKey"]
            .into_iter()
            .find(|key| wire.get(*key).is_some())
            .unwrap_or_else(|| panic!("三模型应各含一打包主键: {wire}"));
        let text = wire[primary]
            .as_str()
            .unwrap_or_else(|| panic!("{primary} 线格式为字符串: {wire}"));
        assert!(text.starts_with("0x"), "{primary} 十六进制前缀: {text}");
        assert!(
            text[2..].chars().all(|char| char.is_ascii_hexdigit()),
            "{primary} `0x` 后全十六进制: {text}"
        );
    }

    // 类型图侧：三处字段类型收敛为 string（`u128` 缺属性时为 number）。判定经
    // `describe::render_type`——与 `db_tables` 下钻输出 / 查询值校验同一分类器
    //（`String` 在 specta 里是「具名 + 内联」引用，只有渲染单点能读到 string）
    for (field, (types, fields)) in [
        ("itemKey", specta_record_fields::<ChecklistItemRecord>()),
        ("nodeKey", specta_record_fields::<RunNodeRecord>()),
        ("edgeKey", specta_record_fields::<RunEdgeRecord>()),
    ] {
        let ty = fields
            .iter()
            .find(|(name, _)| name == field)
            .unwrap_or_else(|| panic!("类型图应含字段 {field}"))
            .1
            .clone();
        assert_eq!(
            crate::describe::render_type(&ty, &types),
            "string",
            "{field} 的类型图渲染为 string（`#[specta(type = String)]` 生效）"
        );
    }
}

/// 正向（AC-2 反向锚）：`SessionEventRecord` **不** derive `Type`（属性在场即编译
/// 错误），落库与 JSON 线格式仍为十六进制串 + 三字段键集——线名说明由
/// `describe::schema_session_event` 手写 schema 供给（与 `describe_test` 互为反向
/// 锚）。
#[test]
fn session_event记录无线面属性且三字段十六进制主键() {
    let record = SessionEventRecord::new("ses-wire", raw(0));
    let wire = serde_json::to_value(&record).expect("序列化应成功");
    let mut keys: Vec<&str> = wire
        .as_object()
        .expect("线格式为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["event", "eventKey", "sessionId"],
        "三字段键集（手写 schema 与之 ratchet 对齐）"
    );
    let key = wire["eventKey"].as_str().expect("主键为十六进制串");
    assert!(key.starts_with("0x"), "十六进制前缀: {key}");
    assert!(
        key[2..].chars().all(|char| char.is_ascii_hexdigit()),
        "`0x` 后全十六进制: {key}"
    );
    assert_eq!(
        wire["sessionId"],
        serde_json::json!("ses-wire"),
        "会话归属列线名与值"
    );
    assert!(
        wire["event"].is_object(),
        "载荷为对象（可点号下钻）: {}",
        wire["event"]
    );

    // 编解码三态稳定（补 doc 不改 wire）
    let encoded = native_model::encode(&record).expect("encode 应成功");
    let (decoded, _) =
        native_model::decode::<SessionEventRecord>(encoded.clone()).expect("decode 应成功");
    assert_eq!(
        native_model::encode(&decoded).expect("reencode 应成功"),
        encoded,
        "落库编码逐字节不变"
    );
}

// ---------------------------------------------------------------------------
// AgentRunRecord 五值落库面（session-midturn-history-overwrite AC-2）：
// `interrupted` 往返保真，`#[native_model(id = 2, version = 4)]` 与两向 `From`
// 零改动（旧行零迁移）
// ---------------------------------------------------------------------------

/// 标定记因定式（与 store.rs 同文，逐字断言用）。
const TURN_CALIBRATION_REASON: &str = "重启标定：桌面进程中断，会话轮客观已终止";

/// `interrupted` 形态 v4 往返（正向）：版本仍为 4（零版本递增、零迁移）、
/// 逐字段相等、`error` 携标定记因、统计随行。
#[test]
fn agent_run_record_interrupted往返保真且版本仍为4() {
    let record = AgentRunRecord {
        status: AgentRunStatus::Interrupted,
        finished_at: Some(1727000009000),
        error: Some(TURN_CALIBRATION_REASON.to_owned()),
        ..run_record_v4()
    };

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) =
        native_model::decode::<AgentRunRecord>(bytes).expect("native_model decode 应成功");
    assert_eq!(version, 4, "零版本递增（旧行解码值不位移）");
    assert_eq!(decoded, record, "五值原样往返逐字段相等");
    assert_eq!(decoded.status, AgentRunStatus::Interrupted);
    assert_eq!(
        decoded.error.as_deref(),
        Some(TURN_CALIBRATION_REASON),
        "记因随行"
    );
    assert_eq!(decoded.num_turns, Some(2), "统计随行");
    assert_eq!(decoded.duration_ms, Some(4000));
}

/// 五值逐一往返（正向）：既有四值往返不变，`Interrupted` 并入循环后逐值绿。
#[test]
fn agent_run_record五值逐一往返保真() {
    for status in [
        AgentRunStatus::Running,
        AgentRunStatus::Completed,
        AgentRunStatus::Failed,
        AgentRunStatus::Stopped,
        AgentRunStatus::Interrupted,
    ] {
        let record = AgentRunRecord {
            status,
            ..run_record_v4()
        };
        let bytes = native_model::encode(&record).expect("native_model encode 应成功");
        let (decoded, version) =
            native_model::decode::<AgentRunRecord>(bytes).expect("native_model decode 应成功");
        assert_eq!(version, 4, "{status:?} 载荷版本仍为 4");
        assert_eq!(decoded, record, "{status:?} 往返逐字段相等");
        assert_eq!(decoded.status, status, "{status:?} 状态逐值保真");
    }
}

/// 落库 tag 字节面（边界）：`Interrupted` 与 `Stopped` 编码字节可辨、各自解码回
/// 自身（新值不覆盖既有 tag、旧值不位移）。
#[test]
fn agent_run_record_interrupted与stopped落库tag可辨() {
    let interrupted = AgentRunRecord {
        status: AgentRunStatus::Interrupted,
        ..run_record_v4()
    };
    let stopped = AgentRunRecord {
        status: AgentRunStatus::Stopped,
        ..run_record_v4()
    };

    let interrupted_bytes = native_model::encode(&interrupted).expect("encode 应成功");
    let stopped_bytes = native_model::encode(&stopped).expect("encode 应成功");
    assert_ne!(
        interrupted_bytes, stopped_bytes,
        "末位追加的变体 tag 与既有值字节可辨"
    );

    let (back_interrupted, _) =
        native_model::decode::<AgentRunRecord>(interrupted_bytes).expect("decode 应成功");
    let (back_stopped, _) =
        native_model::decode::<AgentRunRecord>(stopped_bytes).expect("decode 应成功");
    assert_eq!(back_interrupted.status, AgentRunStatus::Interrupted);
    assert_eq!(back_stopped.status, AgentRunStatus::Stopped, "旧值不位移");
}

/// 线格式与孤儿轮行组合（边界）：`status` 线值为 `interrupted` 逐字；
/// `sessionId = None` 的孤儿行 + `Interrupted` 组合往返逐字段相等。
#[test]
fn agent_run_record_interrupted线格式与孤儿轮行组合往返() {
    let orphan = AgentRunRecord {
        session_id: None,
        status: AgentRunStatus::Interrupted,
        started_at: 1727000000000,
        finished_at: Some(1727000009000),
        num_turns: None,
        cost_usd: None,
        duration_ms: None,
        error: Some(TURN_CALIBRATION_REASON.to_owned()),
        ..run_record_v4()
    };

    let value = serde_json::to_value(&orphan).expect("序列化应成功");
    assert_eq!(
        value["status"],
        serde_json::json!("interrupted"),
        "线值逐字"
    );
    assert_eq!(
        value["sessionId"],
        serde_json::Value::Null,
        "孤儿轮行 sessionId 为 null"
    );
    let back: AgentRunRecord = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, orphan, "孤儿行 + interrupted 往返逐字段相等");
}

// ---------------------------------------------------------------------------
// provider 记录 v5：`efforts` sibling 列（AC-1 存储演进一条链 / AC-2 构造器面
// 不动）。全内存构造：`native_model::{encode,decode}` 与 `serde_json` 不触 db
// 文件，v4 载荷由真实 `AgentProviderRecordV4` 结构体编码产出（不手搓字节）。
// ---------------------------------------------------------------------------

/// 两档 effort fixture（high / low 可区分取值）。
fn efforts_of(high: &str, low: &str) -> AgentEffortTiers {
    AgentEffortTiers {
        high: high.to_owned(),
        low: low.to_owned(),
    }
}

/// 携两档 effort 的 provider fixture（其余字段同 `provider_with_switch` 底座）。
fn provider_with_efforts(high: &str, low: &str) -> AgentProviderRecord {
    provider_with_switch(false).with_efforts(efforts_of(high, low))
}

#[test]
fn with_efforts构造置位且两档逐字段保真其余字段不受影响() {
    let record = provider_with_switch(true).with_efforts(efforts_of("max", "low"));

    assert_eq!(record.efforts, efforts_of("max", "low"), "两档逐字段保真");
    assert_eq!(record.efforts.high, "max", "high 档原值承载");
    assert_eq!(record.efforts.low, "low", "low 档原值承载");
    // 其余字段不受链式缝影响（store 层无条件接受、无协议门控）
    assert!(record.web_search, "web_search 位不被 efforts 覆盖");
    assert_eq!(record.context_length, Some(200_000));
    assert_eq!(record.max_tokens, Some(8192));
    assert_eq!(record.protocol, AgentProviderProtocol::Anthropic);
    assert_eq!(record.id, 0);
}

#[test]
fn with_efforts两档全空与未装配逐字段相等() {
    let plain = provider_with_switch(false);
    let explicit_empty = provider_with_switch(false).with_efforts(AgentEffortTiers::default());

    assert_eq!(
        explicit_empty, plain,
        "显式两档空串与未装配逐字段相等（空串 = 留空，无第三条「未配置」态）"
    );
    assert_eq!(explicit_empty.efforts.high, "");
    assert_eq!(explicit_empty.efforts.low, "");
}

#[test]
fn with_efforts超长与特殊字符原样承载且store层零校验() {
    let long = "e".repeat(1_200);
    for effort in [long.as_str(), "含 空格 与 \"引号\"\n换行 🎉", "a b"] {
        let record = provider_with_switch(false).with_efforts(efforts_of(effort, effort));
        assert_eq!(
            record.efforts,
            efforts_of(effort, effort),
            "effort={effort:?} 原样承载（store 层零校验、零裁剪）"
        );
    }
}

#[test]
fn with_efforts与with_web_search两种次序组合互不覆盖() {
    for web_search in [true, false] {
        let efforts_first = provider_with_switch(false)
            .with_efforts(efforts_of("max", "low"))
            .with_web_search(web_search);
        let switch_first = provider_with_switch(false)
            .with_web_search(web_search)
            .with_efforts(efforts_of("max", "low"));

        for (label, record) in [
            ("efforts 先", efforts_first),
            ("web_search 先", switch_first),
        ] {
            assert_eq!(record.web_search, web_search, "{label}：开关按入参置位");
            assert_eq!(
                record.efforts,
                efforts_of("max", "low"),
                "{label}：两档 effort 不被开关覆盖"
            );
        }
    }
}

#[test]
fn new七参构造两档effort皆空串且id置零() {
    let record = AgentProviderRecord::new(
        "七参供应".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        tiers("m-high", "m-medium", "m-low"),
        Some(200_000),
        Some(8192),
    );

    assert_eq!(
        record.efforts,
        AgentEffortTiers::default(),
        "new 不新增参数：两档缺省空串"
    );
    assert_eq!(record.efforts.high, "", "high 档缺省空串");
    assert_eq!(record.efforts.low, "", "low 档缺省空串");
    assert_eq!(record.id, 0, "id 仍置 0（写事务内分配）");
    assert!(!record.web_search, "web_search 仍缺省关");
}

#[test]
#[allow(clippy::type_complexity)]
fn new七参签名零改锚定函数指针可达() {
    // 44 处既有调用点零改的编译面证据：签名逐字为七参（末两项 Option<u64>）
    let signature: fn(
        String,
        AgentProviderProtocol,
        String,
        String,
        AgentModelTiers,
        Option<u64>,
        Option<u64>,
    ) -> AgentProviderRecord = AgentProviderRecord::new;

    let record = signature(
        "指针供应".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.anthropic.com".to_owned(),
        "sk-ant-1234567890".to_owned(),
        tiers("h", "m", "l"),
        None,
        None,
    );
    assert_eq!(
        record.efforts,
        AgentEffortTiers::default(),
        "签名面不携 effort"
    );
}

#[test]
fn v5记录编解码往返version为五且efforts三态保真() {
    for (high, low) in [("", ""), ("max", "low"), ("max", "")] {
        let record = provider_with_efforts(high, low);

        let decoded = provider_roundtrip(&record);

        assert_eq!(
            decoded, record,
            "efforts=({high:?}, {low:?}) 往返逐字段相等"
        );
        assert_eq!(
            decoded.efforts,
            efforts_of(high, low),
            "两档经 bincode 尾部嵌套不漂移"
        );
    }
}

#[test]
fn v5版本头锚点id与version均为五且v4中转形为四() {
    assert_eq!(
        <AgentProviderRecord as native_model::Model>::native_model_id(),
        5,
        "id 仍为 5（同一条版本链，不新增第二条）"
    );
    assert_eq!(
        <AgentProviderRecord as native_model::Model>::native_model_version(),
        5,
        "版本头 4 → 5（efforts sibling 列）"
    );
    assert_eq!(
        <AgentProviderRecordV4 as native_model::Model>::native_model_version(),
        4,
        "v4 中转形态版本头仍为 4"
    );
    assert_eq!(
        <AgentProviderRecordV4 as native_model::Model>::native_model_id(),
        5,
        "中转形态与当前形态同 id（升级链同源）"
    );
}

#[test]
fn efforts线格式含camel_case两键且缺键解为两档空串() {
    let record = provider_with_efforts("max", "low");
    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    assert_eq!(
        value["efforts"],
        serde_json::json!({ "high": "max", "low": "low" }),
        "serde camelCase 线格式含 efforts 两键"
    );

    // 缺 efforts 键 → 两档空串（`#[serde(default)]` 只兜 JSON 面；bincode 升级
    // 语义由 `From<V4>` 承担）
    let mut absent = value.clone();
    absent
        .as_object_mut()
        .expect("object 形态")
        .remove("efforts");
    let back: AgentProviderRecord = serde_json::from_value(absent).expect("缺键反序列化成功");
    assert_eq!(
        back.efforts,
        AgentEffortTiers::default(),
        "缺键解为两档空串"
    );
    assert_eq!(
        back,
        provider_with_efforts("", ""),
        "缺键形态与显式留空等价"
    );
}

#[test]
fn efforts非法载荷拒收不静默补值() {
    let base = serde_json::to_value(provider_with_efforts("max", "low")).expect("序列化成功");
    for invalid in [
        serde_json::json!("max"),
        serde_json::json!({ "high": "max" }),
    ] {
        let mut value = base.clone();
        value
            .as_object_mut()
            .expect("object 形态")
            .insert("efforts".to_owned(), invalid.clone());
        assert!(
            serde_json::from_value::<AgentProviderRecord>(value).is_err(),
            "efforts = {invalid} 必须 Err（两档皆是必填子键，不静默补值）"
        );
    }
}

#[test]
fn agent_effort_tiers默认两档空串且partial_eq区分两档交换() {
    let default = AgentEffortTiers::default();
    assert_eq!(default.high, "", "Default 两档空串语义是「留空」");
    assert_eq!(default.low, "");

    assert_ne!(
        efforts_of("max", "low"),
        efforts_of("low", "max"),
        "PartialEq 区分两档交换（不做无序比较）"
    );
    assert_eq!(efforts_of("max", "low"), efforts_of("max", "low"));
    assert_ne!(efforts_of("max", "low"), efforts_of("max", ""));
}

#[test]
fn v4升级到v5补空efforts且其余字段逐字段相等() {
    let record = provider_with_switch(true);
    let v4 = AgentProviderRecordV4::from(record.clone());

    let upgraded = AgentProviderRecord::from(v4.clone());

    assert_eq!(
        upgraded.efforts,
        AgentEffortTiers::default(),
        "升级补两档空串（缺列读兼容、无迁移脚本）"
    );
    assert_eq!(upgraded.id, v4.id);
    assert_eq!(upgraded.name, v4.name);
    assert_eq!(upgraded.protocol, v4.protocol);
    assert_eq!(upgraded.base_url, v4.base_url);
    assert_eq!(upgraded.api_key, v4.api_key);
    assert_eq!(upgraded.models, v4.models);
    assert_eq!(upgraded.context_length, v4.context_length);
    assert_eq!(upgraded.max_tokens, v4.max_tokens);
    assert_eq!(upgraded.web_search, v4.web_search, "web_search 位原样搬运");
}

#[test]
fn v4载荷字节经版本机制升级为v5且efforts为空() {
    let v4 = AgentProviderRecordV4::from(provider_with_switch(true));
    let bytes = native_model::encode(&v4).expect("encode v4 应成功");

    let (upgraded, version) =
        native_model::decode::<AgentProviderRecord>(bytes).expect("v4 载荷应经版本机制升级");

    assert_eq!(version, 4, "decode 返回载荷头源版本 4");
    assert_eq!(
        upgraded.efforts,
        AgentEffortTiers::default(),
        "存量行读出即留空"
    );
    assert_eq!(upgraded.web_search, v4.web_search);
    assert_eq!(upgraded.name, v4.name);
    assert_eq!(upgraded.models, v4.models);

    // 升级形态再编码为 v5 载荷（新写入面）
    let v5_bytes = native_model::encode(&upgraded).expect("encode v5 应成功");
    let (_back, v5_version) =
        native_model::decode::<AgentProviderRecord>(v5_bytes).expect("v5 载荷回环解码应成功");
    assert_eq!(v5_version, 5, "新写入面版本头为 5");
}

#[test]
fn v1到v5四级链与直接构造v5逐字段一致() {
    let legacy = AgentProviderRecordV1 {
        id: 41,
        name: "四级链供应".to_owned(),
        base_url: "https://legacy.example.com/v1".to_owned(),
        api_key: "sk-legacy-1234567890".to_owned(),
        models: tiers("v1-high", "v1-medium", "v1-low"),
    };

    let by_chain = AgentProviderRecord::from(AgentProviderRecordV4::from(
        AgentProviderRecordV3::from(AgentProviderRecordV2::from(legacy.clone())),
    ));

    let mut direct = AgentProviderRecord::new(
        legacy.name.clone(),
        AgentProviderProtocol::Openai,
        legacy.base_url.clone(),
        legacy.api_key.clone(),
        legacy.models.clone(),
        None,
        None,
    );
    direct.id = legacy.id;

    assert_eq!(by_chain, direct, "四级链产物与直接构造 v5 逐字段一致");
    assert_eq!(
        by_chain.efforts,
        AgentEffortTiers::default(),
        "四级链补两档空串"
    );
    assert_eq!(
        by_chain.protocol,
        AgentProviderProtocol::Openai,
        "v2→v3 补协议"
    );
    assert_eq!(by_chain.max_tokens, None, "v3 补上限");
    assert_eq!(by_chain.context_length, None, "v2 补窗长");
    assert!(!by_chain.web_search, "v3→v4 补开关");
}

#[test]
fn v5降级到v4丢efforts其余保真且再升级归空() {
    let record = provider_with_efforts("max", "low");

    let v4 = AgentProviderRecordV4::from(record.clone());

    assert_eq!(v4.id, record.id);
    assert_eq!(v4.name, record.name);
    assert_eq!(v4.protocol, record.protocol);
    assert_eq!(v4.base_url, record.base_url);
    assert_eq!(v4.api_key, record.api_key);
    assert_eq!(v4.models, record.models);
    assert_eq!(v4.context_length, record.context_length);
    assert_eq!(v4.max_tokens, record.max_tokens);
    assert_eq!(v4.web_search, record.web_search);

    // 降级再升级：efforts 归缺省（降级形态不作数据承诺）
    let roundtripped = AgentProviderRecord::from(v4);
    assert_eq!(
        roundtripped.efforts,
        AgentEffortTiers::default(),
        "降级再升级后两档归空串"
    );
    assert_ne!(roundtripped, record, "降级往返不可逆（efforts 已丢）");
}

#[test]
fn 手写遮蔽debug补efforts位且api_key位仍遮蔽() {
    let record = provider_with_efforts("max", "low");

    let debug_text = format!("{record:?}");

    assert!(
        debug_text.contains("efforts: AgentEffortTiers"),
        "Debug 含 efforts 字段位（值可读），实际: {debug_text}"
    );
    assert!(
        debug_text.contains("high: \"max\"") && debug_text.contains("low: \"low\""),
        "两档取值在 Debug 输出可读，实际: {debug_text}"
    );
    assert!(debug_text.contains("sk-***890"), "api_key 位仍为遮蔽形态");
    assert!(
        !debug_text.contains("sk-ant-1234567890"),
        "Debug 输出不得含 api_key 明文，实际: {debug_text}"
    );
}

#[test]
fn agent_model_tiers三档结构零改动且与efforts为兄弟列() {
    let record = provider_with_efforts("max", "low");

    assert_eq!(
        record.models,
        tiers("m-high", "m-medium", "m-low"),
        "三档 models 结构零改动（efforts 不嵌入该 struct）"
    );
    assert_eq!(
        record.models.medium, "m-medium",
        "medium 档仍在（本期只存不选）"
    );

    let decoded = provider_roundtrip(&record);
    assert_eq!(decoded.models, record.models, "三档往返保真");
    assert_eq!(decoded.efforts, record.efforts, "两档与三档各自独立往返");
    assert_eq!(decoded, record);
}

// ---------------------------------------------------------------------------
// NotificationRecord（desktop-notification-hub）：九字段线形 / id 18 / 枚举交叉
// 编码 / 解码拒绝 / 结构锚
// ---------------------------------------------------------------------------

/// 通知记录 fixture（事件轨，四 Option 字段中三者在场、`read_at` 未读）。
fn fixture_notification_record(id: &str) -> crate::model::NotificationRecord {
    crate::model::NotificationRecord {
        id: id.to_owned(),
        kind: ::notification::NotificationKind::Event,
        level: ::notification::NotificationLevel::Warning,
        message: format!("变更「add-feature」停在 dev-design 前等你确认（{id}）"),
        body: Some("设计相位产出。".to_owned()),
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at: 1_727_000_000_000,
        read_at: None,
    }
}

/// 正向：serde 线形九字段（多词键 camelCase），编码 → 解码逐字段相等。
#[test]
fn 通知记录线形九字段camelcase且往返相等() {
    let record = fixture_notification_record("run:r1:confirm:dev-design");
    let value = serde_json::to_value(&record).expect("序列化应成功");
    let object = value.as_object().expect("线形为对象");

    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "body",
            "createdAt",
            "id",
            "kind",
            "level",
            "message",
            "readAt",
            "root",
            "sourceRef",
        ],
        "九字段且多词键为 camelCase"
    );

    let back: crate::model::NotificationRecord = serde_json::from_value(value).expect("解码应成功");
    assert_eq!(back, record, "编解码往返逐字段相等");
}

/// 正向：`native_model` id 18 / version 1（现役最大值 +1，不复用历史空洞）。
#[test]
fn 通知记录native_model_id为十八且版本一() {
    assert_eq!(
        <crate::model::NotificationRecord as native_model::Model>::native_model_id(),
        18,
        "id 取现役最大值 + 1（= 18），不复用历史空洞 3 / 14"
    );
    assert_eq!(
        <crate::model::NotificationRecord as native_model::Model>::native_model_version(),
        1
    );
}

/// 边界：四 Option 字段的 None / Some("") 组合与 `created_at` 三档边界。
#[test]
fn 通知记录四option字段组合与时间边界原样() {
    type OptionCase = (Option<String>, Option<String>, Option<String>, Option<i64>);
    let option_cases: Vec<OptionCase> = vec![
        (None, None, None, None),
        (
            Some(String::new()),
            Some(String::new()),
            Some(String::new()),
            Some(0),
        ),
        (None, Some("/ws/beta".to_owned()), None, Some(i64::MAX)),
        (
            Some("副文案".to_owned()),
            None,
            Some("fix-bug".to_owned()),
            Some(-1),
        ),
    ];
    for (body, root, source_ref, read_at) in option_cases {
        for created_at in [0i64, -1, i64::MAX] {
            let record = crate::model::NotificationRecord {
                body: body.clone(),
                root: root.clone(),
                source_ref: source_ref.clone(),
                read_at,
                created_at,
                ..fixture_notification_record("run:r1:finished")
            };
            let value = serde_json::to_value(&record).expect("序列化应成功");
            let back: crate::model::NotificationRecord =
                serde_json::from_value(value).expect("解码应成功");
            assert_eq!(back, record, "Some(\"\") 不折成 None、时间不钳位");
        }
    }
}

/// 边界：`kind` × `level` 交叉编码往返同值（变体序冻结的反向锚）。
#[test]
fn 通知记录枚举交叉编码往返同值() {
    for (kind, level) in [
        (
            ::notification::NotificationKind::Event,
            ::notification::NotificationLevel::Warning,
        ),
        (
            ::notification::NotificationKind::Feedback,
            ::notification::NotificationLevel::Error,
        ),
    ] {
        let record = crate::model::NotificationRecord {
            kind,
            level,
            ..fixture_notification_record("uuid-1")
        };
        let value = serde_json::to_value(&record).expect("序列化应成功");
        assert_eq!(
            value["kind"],
            serde_json::json!(match kind {
                ::notification::NotificationKind::Event => "event",
                ::notification::NotificationKind::Feedback => "feedback",
            })
        );
        let back: crate::model::NotificationRecord =
            serde_json::from_value(value).expect("解码应成功");
        assert_eq!(back.kind, kind);
        assert_eq!(back.level, level);
    }
}

/// 异常：缺 `id` / 缺 `kind` / 非法 `kind` / 非法 `level` 一律解码 `Err`。
#[test]
fn 通知记录解码拒绝缺字段与非法枚举线值() {
    let full =
        serde_json::to_value(fixture_notification_record("run:r1:finished")).expect("序列化应成功");

    let mut without_id = full.as_object().expect("对象").clone();
    without_id.remove("id");
    let mut without_kind = full.as_object().expect("对象").clone();
    without_kind.remove("kind");
    let mut bad_kind = full.as_object().expect("对象").clone();
    bad_kind.insert("kind".to_owned(), serde_json::json!("unknown"));
    let mut bad_level = full.as_object().expect("对象").clone();
    bad_level.insert("level".to_owned(), serde_json::json!("debug"));

    for (label, value) in [
        ("缺 id", serde_json::Value::Object(without_id)),
        ("缺 kind", serde_json::Value::Object(without_kind)),
        ("kind 非法", serde_json::Value::Object(bad_kind)),
        ("level 非法", serde_json::Value::Object(bad_level)),
    ] {
        let decoded: Result<crate::model::NotificationRecord, _> = serde_json::from_value(value);
        assert!(decoded.is_err(), "{label}：应拒绝而非静默产出空记录");
    }
}

/// 结构锚：`native_model(id = 18, version = 1)` 恰一处、`NotificationRecord` 的
/// `id` 带 `#[primary_key]`、九字段的 `///` doc 齐备（表与字段说明的唯一派生源）。
#[test]
fn 通知记录结构锚_id属性与字段doc齐备() {
    let source = include_str!("model.rs");

    assert_eq!(
        source
            .matches("#[native_model(id = 18, version = 1)]")
            .count(),
        1,
        "id 18 的模型声明恰一处"
    );

    let start = source
        .find("pub struct NotificationRecord {")
        .expect("model.rs 应含 NotificationRecord 声明");
    let body = &source[start..];
    let end = body.find("\n}").expect("结构体应有闭合行");
    let block = &body[..end];

    assert_eq!(
        block.matches("#[primary_key]").count(),
        1,
        "九字段中恰 id 为主键"
    );
    let mut documented = 0usize;
    for field in [
        "pub id: String,",
        "pub kind: NotificationKind,",
        "pub level: NotificationLevel,",
        "pub message: String,",
        "pub body: Option<String>,",
        "pub root: Option<String>,",
        "pub source_ref: Option<String>,",
        "pub created_at: i64,",
        "pub read_at: Option<i64>,",
    ] {
        let position = block
            .find(field)
            .unwrap_or_else(|| panic!("结构体缺字段：{field}"));
        let before = &block[..position];
        let previous_line = before
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default()
            .trim();
        assert!(
            previous_line.starts_with("///") || previous_line.starts_with("#[primary_key]"),
            "字段 {field} 的上一行应为 doc 注释，实际：{previous_line}"
        );
        documented += 1;
    }
    assert_eq!(documented, 9, "九字段逐字段说明齐备");
}

// ---------------------------------------------------------------------------
// session-preamble-snapshot：`SessionPreambleRecord`（id 19 新增模型）
// ---------------------------------------------------------------------------

/// 快照记录底座（三字段显式固定值）。
fn preamble_record() -> crate::model::SessionPreambleRecord {
    crate::model::SessionPreambleRecord {
        session_id: "ses-preamble-1".to_owned(),
        content: "知识\n\n<agent_md path=\"/ws/AGENT.md\">\n约定\n</agent_md>\n\n指引".to_owned(),
        saved_at: 1727000000000,
    }
}

#[test]
fn session_preamble_record_native_model_id为十九且版本一() {
    assert_eq!(
        <crate::model::SessionPreambleRecord as native_model::Model>::native_model_id(),
        19,
        "取现役最大值 + 1（不补历史空洞 3 / 14）"
    );
    assert_eq!(
        <crate::model::SessionPreambleRecord as native_model::Model>::native_model_version(),
        1,
        "新增模型首版"
    );
}

/// 源码自证（边界）：新增模型而非字段演进 ⇒ 零版本链 struct、`native_model(id = 19`
/// 恰一处、其属性块内零 `from =`。
#[test]
fn session_preamble_record零版本链_单一定义且属性块无from链() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/model.rs"),
    )
    .expect("读取 model.rs");

    assert!(
        !own.contains("SessionPreambleRecordV"),
        "零版本链形态（无 V1/V2 旧形态 struct）"
    );
    assert_eq!(
        own.matches("native_model(id = 19").count(),
        1,
        "id 19 属性恰一处（单一定义）"
    );

    // 属性块内零 `from =`：新增模型无迁移路径
    let marker = own.find("native_model(id = 19").expect("属性在场");
    let block_start = own[..marker]
        .rfind("pub struct SessionPreambleRecord")
        .map_or(marker, |index| index);
    let block_end = own[marker..]
        .find("pub struct SessionPreambleRecord {")
        .map(|offset| marker + offset)
        .expect("结构体定义在场");
    let attribute_block = &own[block_start..block_end];
    assert!(
        !attribute_block.contains("from ="),
        "属性块零 from 链，实际: {attribute_block}"
    );
    assert!(
        !own.contains("impl From<SessionPreambleRecord"),
        "零升级实现（无迁移代码路径）"
    );
}

#[test]
fn session_preamble_record编解码往返逐字段且返回版本一() {
    let record = preamble_record();

    let bytes = native_model::encode(&record).expect("native_model encode 应成功");
    let (decoded, version) = native_model::decode::<crate::model::SessionPreambleRecord>(bytes)
        .expect("native_model decode 应成功");

    assert_eq!(version, 1, "native_model 19:v1 版本封装");
    assert_eq!(decoded, record, "三字段往返逐字段相等");
    assert_eq!(decoded.session_id, "ses-preamble-1", "主键往返保真");
    assert_eq!(decoded.saved_at, 1727000000000);
}

#[test]
fn session_preamble_record载荷以session_record解码err_不跨界吞错() {
    let bytes = native_model::encode(&preamble_record()).expect("encode 应成功");
    let result = native_model::decode::<crate::model::SessionRecord>(bytes);
    assert!(
        result.is_err(),
        "会话记录形态远比快照宽（七字段 vs 三字段）⇒ 必拒解，实际: {result:?}"
    );
}

#[test]
fn session_preamble_record边界组合编解码往返逐字() {
    let contents = [
        String::new(),
        "含换行\n与空字节\0与 emoji 🎉".to_owned(),
        "中".repeat(12000),
    ];
    let saved_ats = [0, -1, i64::MAX, 1_727_000_000_000];
    let session_ids = [
        String::new(),
        "长".repeat(1100),
        "含换行\n与空字节\0的主键".to_owned(),
    ];

    let mut combinations = 0;
    for content in &contents {
        for saved_at in saved_ats {
            let record = crate::model::SessionPreambleRecord {
                session_id: "ses-boundary".to_owned(),
                content: content.clone(),
                saved_at,
            };
            let (decoded, version) = native_model::decode::<crate::model::SessionPreambleRecord>(
                native_model::encode(&record).expect("encode 应成功"),
            )
            .expect("decode 应成功");
            assert_eq!(version, 1);
            assert_eq!(decoded, record, "content×saved_at 组合往返逐字");
            combinations += 1;
        }
    }
    assert_eq!(combinations, 12, "3 内容形态 × 4 时刻形态全覆盖");

    for session_id in &session_ids {
        let record = crate::model::SessionPreambleRecord {
            saved_at: 1,
            session_id: session_id.clone(),
            ..preamble_record()
        };
        let (decoded, _) = native_model::decode::<crate::model::SessionPreambleRecord>(
            native_model::encode(&record).expect("encode 应成功"),
        )
        .expect("decode 应成功");
        assert_eq!(decoded.session_id, *session_id, "主键形态不校验、往返保真");
    }
}

#[test]
fn session_preamble_record线名三键驼峰且往返等值() {
    let record = preamble_record();

    let value = serde_json::to_value(&record).expect("serde 序列化应成功");
    let mut keys: Vec<&String> = value.as_object().expect("对象形态").keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["content", "savedAt", "sessionId"],
        "键集恰三键，主键线名为 sessionId"
    );
    assert_eq!(value["savedAt"], serde_json::json!(1727000000000_i64));
    assert_eq!(value["sessionId"], serde_json::json!("ses-preamble-1"));

    let back: crate::model::SessionPreambleRecord =
        serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, record, "线面往返等值");
}

/// 结构独立性（边界）：与 `SessionRecord` 各自独立——三字段字面构造即可编译，
/// 快照加列不牵动会话模型版本、会话加列不牵动本模型。
#[test]
fn session_preamble_record与session_record结构独立_三字段字面构造() {
    let record = crate::model::SessionPreambleRecord {
        session_id: "ses-independent".to_owned(),
        content: String::new(),
        saved_at: 0,
    };
    assert_eq!(record.session_id, "ses-independent");
    assert_eq!(record.content, "", "空串正文 = 快照成立但无正文");
    assert_eq!(record.saved_at, 0);

    assert_eq!(
        <SessionRecord as native_model::Model>::native_model_version(),
        2,
        "会话模型版本不因新增快照模型而变"
    );
    assert_ne!(
        <SessionRecord as native_model::Model>::native_model_id(),
        <crate::model::SessionPreambleRecord as native_model::Model>::native_model_id(),
        "两模型 id 互异（独立模型、各自版本链）"
    );
}

// ---------------------------------------------------------------------------
// session-preamble-snapshot：`SessionPreambleRecord` 的 crate 根出口面
//（`pub use model::{…, SessionPreambleRecord, …}`；compose 读 `content` / `saved_at`
//  经根路径）
// ---------------------------------------------------------------------------

/// 正向：根路径可构造三字段字面值，且 `native_model_id` 走根路径取真值。
#[test]
fn crate根路径session_preamble_record可构造且id为十九() {
    let record = crate::SessionPreambleRecord {
        session_id: "ses-root".to_owned(),
        content: "根路径正文".to_owned(),
        saved_at: 1727000000000,
    };
    assert_eq!(record.session_id, "ses-root", "主键字段可读");
    assert_eq!(record.content, "根路径正文", "正文字段可读");
    assert_eq!(
        <crate::SessionPreambleRecord as native_model::Model>::native_model_id(),
        19,
        "根路径取到真值（非仿造类型）"
    );
}

/// 异常（否证）：根路径值可传给形参为 `crate::model::SessionPreambleRecord` 的
/// 函数——根导出是 re-export 而非另立的仿造 struct。
#[test]
fn crate根路径session_preamble_record与模块路径同一类型() {
    fn takes_module_type(record: crate::model::SessionPreambleRecord) -> String {
        record.content
    }
    let via_root = crate::SessionPreambleRecord {
        session_id: "ses-same".to_owned(),
        content: "同一实现".to_owned(),
        saved_at: 1,
    };
    assert_eq!(
        takes_module_type(via_root),
        "同一实现",
        "根路径与 model 模块路径是同一类型（无包装层）"
    );
    assert_eq!(
        <crate::SessionPreambleRecord as native_model::Model>::native_model_version(),
        1,
        "版本面同样同一实现"
    );
}

/// 边界：根路径实例参与编解码往返逐字段相等（根导出不改编解码面）。
#[test]
fn crate根路径session_preamble_record编解码往返逐字段() {
    let record = crate::SessionPreambleRecord {
        session_id: "ses-round".to_owned(),
        content: "".to_owned(),
        saved_at: -1,
    };
    let (decoded, version) = native_model::decode::<crate::SessionPreambleRecord>(
        native_model::encode(&record).expect("encode 应成功"),
    )
    .expect("decode 应成功");
    assert_eq!(version, 1);
    assert_eq!(decoded, record, "根路径实例往返逐字段相等");
    assert_eq!(decoded.content, "", "空串正文保真（快照成立但无正文）");
}

// ---------------------------------------------------------------------------
// notify-wps-collab：`NotificationChannelRecord`（id 21 新增模型）
// ---------------------------------------------------------------------------

/// 正向：`native_model` id 21 / version 1（现役最大值 +1，不复用历史空洞）。
#[test]
fn notification_channel_record_native_model_id为二十一且版本一() {
    assert_eq!(
        <crate::model::NotificationChannelRecord as native_model::Model>::native_model_id(),
        21,
        "id 取现役最大值 + 1（= 21），不复用历史空洞 3 / 14"
    );
    assert_eq!(
        <crate::model::NotificationChannelRecord as native_model::Model>::native_model_version(),
        1,
        "新增模型首版"
    );
}

/// 正向：`default_wps()` 七字段默认值与 serde 线形（camelCase、无凭证字段）。
#[test]
fn notification_channel_record默认构造与线形七字段无凭证() {
    let record = crate::model::NotificationChannelRecord::default_wps();
    assert_eq!(record.id, "wpsCollaboration");
    assert_eq!(record.kind, "wpsCollaboration");
    assert!(!record.enabled, "未配置默认不启用");
    assert_eq!(record.receiver_type, "user");
    assert_eq!(record.receiver_id, "");
    assert_eq!(record.receiver_name, None);
    assert_eq!(record.updated_at, 0);

    let value = serde_json::to_value(&record).expect("序列化应成功");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("线形为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "enabled",
            "id",
            "kind",
            "receiverId",
            "receiverName",
            "receiverType",
            "updatedAt",
        ],
        "七字段且多词键为 camelCase（无凭证字段）"
    );
    let back: crate::model::NotificationChannelRecord =
        serde_json::from_value(value).expect("解码应成功");
    assert_eq!(back, record, "编解码往返逐字段相等");
}

/// 结构锚：`native_model(id = 21, version = 1)` 恰一处、`id` 为唯一主键、七字段
/// doc 齐备（表与字段说明的唯一派生源）。
#[test]
fn notification_channel_record结构锚_id属性与字段doc齐备() {
    let source = include_str!("model.rs");
    assert_eq!(
        source
            .matches("#[native_model(id = 21, version = 1)]")
            .count(),
        1,
        "id 21 的模型声明恰一处"
    );
    let start = source
        .find("pub struct NotificationChannelRecord {")
        .expect("model.rs 应含 NotificationChannelRecord 声明");
    let body = &source[start..];
    let end = body.find("\n}").expect("结构体应有闭合行");
    let block = &body[..end];
    assert_eq!(
        block.matches("#[primary_key]").count(),
        1,
        "七字段中恰 id 为主键"
    );
    let mut documented = 0usize;
    for field in [
        "pub id: String,",
        "pub kind: String,",
        "pub enabled: bool,",
        "pub receiver_type: String,",
        "pub receiver_id: String,",
        "pub receiver_name: Option<String>,",
        "pub updated_at: i64,",
    ] {
        let position = block
            .find(field)
            .unwrap_or_else(|| panic!("结构体缺字段：{field}"));
        let before = &block[..position];
        let previous_line = before
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default()
            .trim();
        assert!(
            previous_line.starts_with("///") || previous_line.starts_with("#[primary_key]"),
            "字段 {field} 的上一行应为 doc 注释，实际：{previous_line}"
        );
        documented += 1;
    }
    assert_eq!(documented, 7, "七字段逐字段说明齐备");
}

/// 边界：`receiver_id` / `receiver_name` / `updated_at` / `enabled` 的边界取值经
/// serde 与 `native_model` 往返逐字保真、不 panic、不截断（纯字段模型零校验）。
#[test]
fn notification_channel_record字段边界往返逐字保真() {
    let long_receiver_id = "r".repeat(1200);
    let long_receiver_name = "名".repeat(1200);

    let receiver_ids = ["", long_receiver_id.as_str(), "😀🧑‍💻", "a\nb"];
    let receiver_names = [None, Some(String::new()), Some(long_receiver_name.clone())];
    let updated_ats = [0i64, -1, i64::MAX];

    for (index, receiver_id) in receiver_ids.iter().enumerate() {
        for receiver_name in &receiver_names {
            let updated_at = updated_ats[index % updated_ats.len()];
            for enabled in [true, false] {
                let record = crate::model::NotificationChannelRecord {
                    id: "wpsCollaboration".to_owned(),
                    kind: "wpsCollaboration".to_owned(),
                    enabled,
                    receiver_type: "user".to_owned(),
                    receiver_id: (*receiver_id).to_owned(),
                    receiver_name: receiver_name.clone(),
                    updated_at,
                };

                let json = serde_json::to_string(&record).expect("序列化应成功");
                let back: crate::model::NotificationChannelRecord =
                    serde_json::from_str(&json).expect("反序列化应成功");
                assert_eq!(
                    back,
                    record,
                    "serde 往返逐字段保真（receiver_id 字符数 {} / enabled={enabled}）",
                    receiver_id.chars().count()
                );
                assert_eq!(
                    back.receiver_id, *receiver_id,
                    "receiver_id 逐字保真、不截断"
                );
                assert_eq!(
                    back.receiver_name, *receiver_name,
                    "receiver_name 逐字保真（含 None 态）"
                );
                assert_eq!(back.updated_at, updated_at, "updated_at 逐值保真");
                assert_eq!(back.enabled, enabled, "enabled 两态保真");

                let bytes = native_model::encode(&record).expect("native_model encode 应成功");
                let (decoded, version) =
                    native_model::decode::<crate::model::NotificationChannelRecord>(bytes)
                        .expect("native_model decode 应成功");
                assert_eq!(version, 1, "native_model 21:v1 版本封装");
                assert_eq!(decoded, record, "native_model 往返逐字段相等");
            }
        }
    }

    // `updated_at` 三边界值逐值覆盖（不依赖上面按索引取模的组合）
    for updated_at in updated_ats {
        let mut record = crate::model::NotificationChannelRecord::default_wps();
        record.updated_at = updated_at;
        let json = serde_json::to_string(&record).expect("序列化应成功");
        let back: crate::model::NotificationChannelRecord =
            serde_json::from_str(&json).expect("反序列化应成功");
        assert_eq!(
            back.updated_at, updated_at,
            "updated_at 边界值逐值保真（{updated_at}）"
        );
    }
}
