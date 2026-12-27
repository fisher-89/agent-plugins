//! `preclose`（收口前架构判据自检钩子）的单元测试：`ArchiPreclose` 三面
//! （`start` 起点哈希 / `observe_tool` 写面观测 / `before_done` 的 T1 / T2 触发与
//! notice 文案面）、`touched` 的写面三支判据，以及 fail-open 三面。
//!
//! 会话判定已不在本模块——判据是装配层的 `SessionInjections.before_done` 档位
//! （装配 / loop 挂点归 `compose_test` / `loop_test`）；本文件只测实现自身。
//!
//! Mock 只发生在进程边界：`Sender` 用真实 `tokio::sync::mpsc::channel`（「发了什么、
//! 发了几条」即被测面）；`spawn_blocking` / `assets_hash` / `drift::check` /
//! `protect::written_paths` 全部真实——替身会掩盖真实报告形态与真实写面提取面。

use std::path::{Path, PathBuf};

use agent::{AgentEventKind, AgentPermissionMode};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::sdk::archi_drift_view::check_problems;
use crate::sdk::before_done::BeforeDoneHook;
use crate::sdk::preclose;
use crate::sdk::protect::ProtectRules;
use crate::sdk::r#loop::{LoopTurn, StreamLiveness, StreamRetry};

// ---------------------------------------------------------------------------
// 装置：真实 tempdir 盘面 + 真实 LoopTurn
// ---------------------------------------------------------------------------

/// 落一个 repo 相对文件（自动建父目录）。
fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录失败");
    }
    std::fs::write(path, content).expect("写文件失败");
}

/// 落模型声明：把夹具源**按元素拆分**为每元素一份
/// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（关系归其 `from` 元素的文件）。
fn write_model(root: &Path, content: &str) {
    for (fqn, body) in split_model_source(content) {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn.as_str());
        let mut path = foundation::layout::archi_models_dir(root);
        for segment in &segments[..segments.len().saturating_sub(1)] {
            path = path.join(segment);
        }
        std::fs::create_dir_all(&path).expect("创建模型分段目录失败");
        std::fs::write(path.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
    }
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.") {
            let Some(fqn) = rest
                .trim_start_matches('"')
                .split('"')
                .next()
                .map(str::to_owned)
            else {
                continue;
            };
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let body = format!("[element.\"{fqn}\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((String::new(), String::from("[[relation]]\n")));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = ") {
                from.push_str(rest.trim_matches('"'));
            }
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push('\n');
            element_body.push_str(&body);
        }
    }
    elements
}

/// 健康盘面：一元素认领 `src/auth/`，另有一处无主源文件。
fn healthy_root(tag: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("sdk-preclose-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败");
    write_model(
        dir.path(),
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    write_file(dir.path(), "src/auth/lib.rs", "pub fn login() {}\n");
    write_file(dir.path(), "src/loose/orphan.ts", "export const x = 1;\n");
    dir
}

/// 轮参数（钩子实现不读 `injections` / `before_done` 位——装配归 runner）。
fn loop_turn(cwd: &Path) -> LoopTurn {
    LoopTurn {
        question: "把模型补一下".to_owned(),
        cwd: cwd.to_path_buf(),
        permission_mode: AgentPermissionMode::Default,
        model_name: "rig-test-model".to_owned(),
        session_id: "sdk-preclose-0".to_owned(),
        defense: crate::sdk::context::ContextDefense::resolve(None),
        liveness: StreamLiveness::default(),
        retry: StreamRetry::default(),
        injections: agent::SessionInjections::default(),
        explore_note: None,
        archi: None,
        db: None,
        ask: None,
        config: None,
        protect: ProtectRules::load(None),
        web_search: false,
        effort_params: None,
        before_done: None,
    }
}

/// 跑一次钩子全生命周期并取空事件流：`touched` 表示起手后是否经 `observe_tool`
/// 观测一次架构域写入（T1）；`mutate` 在起手与收口之间改动盘面（T2）。
async fn drive(
    hook: &preclose::ArchiPreclose,
    turn: &LoopTurn,
    touched: bool,
    mutate: impl FnOnce(&Path),
) -> Vec<AgentEventKind> {
    hook.start(turn).await;
    if touched {
        let input = serde_json::json!({ "path": new_model_file(&turn.cwd).to_string_lossy() });
        hook.observe_tool("write", &input, &turn.cwd);
    }
    mutate(&turn.cwd);
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(32);
    hook.before_done(&sender, turn).await;
    drop(sender);
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    events
}

/// 事件流里的 notice 清单（`(subtype, payload)`）。
fn notices(events: &[AgentEventKind]) -> Vec<(&str, &Value)> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::SystemNotice { subtype, payload } => Some((subtype.as_str(), payload)),
            _ => None,
        })
        .collect()
}

/// 模型声明目录内某 `.toml` 的绝对路径。
fn model_file(root: &Path) -> PathBuf {
    foundation::layout::archi_models_dir(root).join("01-test.toml")
}

/// 模型声明目录内新文件（T1 观测的写入目标）的绝对路径。
fn new_model_file(root: &Path) -> PathBuf {
    foundation::layout::archi_models_dir(root).join("02-new.toml")
}

/// 契约资产目录内某 `.md` 的绝对路径。
fn contract_file(root: &Path) -> PathBuf {
    foundation::layout::archi_models_dir(root).join("App/Auth.md")
}

// ---------------------------------------------------------------------------
// `touched`
// ---------------------------------------------------------------------------

/// 正向（表驱动）：`write` / `edit` 的 `path` 落在两个架构子目录内 → `true`。
#[test]
fn touched_write与edit命中两目录() {
    let root = healthy_root("touched-write");
    let model = model_file(root.path());
    let contract = contract_file(root.path());
    for path in [model, contract] {
        let input = serde_json::json!({ "path": path.to_string_lossy() });
        assert!(
            preclose::touched("write", &input, root.path()),
            "write 命中 {path:?}"
        );
        assert!(
            preclose::touched("edit", &input, root.path()),
            "edit 命中 {path:?}"
        );
    }
}

/// 边界（表驱动）：`path` 恰为架构域根 / `graph` / `models` 目录本身（不带尾随文件
/// 名）→ `false`（判据是目录前缀）。
#[test]
fn touched目录本身不算命中() {
    let root = healthy_root("touched-dir");
    let archi = foundation::layout::archi_dir(root.path());
    let models = foundation::layout::archi_models_dir(root.path());
    for path in [archi, models] {
        let input = serde_json::json!({ "path": path.to_string_lossy() });
        assert!(
            !preclose::touched("write", &input, root.path()),
            "目录本身不命中：{path:?}"
        );
    }
}

/// 边界（表驱动）：`path` 缺失 / 非字符串（`null` / 数字）→ `false`，零 panic。
#[test]
fn touched非法path一律false() {
    let root = healthy_root("touched-invalid");
    for input in [
        serde_json::json!({}),
        serde_json::json!({ "path": null }),
        serde_json::json!({ "path": 42 }),
    ] {
        assert!(
            !preclose::touched("write", &input, root.path()),
            "非法入参 fail-open：{input}"
        );
        assert!(
            !preclose::touched("edit", &input, root.path()),
            "非法入参 fail-open（edit）：{input}"
        );
    }
}

/// 边界（表驱动）：`path` 落在项目其他目录（`src/` / `openspec/`）→ `false`。
#[test]
fn touched其他目录不命中() {
    let root = healthy_root("touched-other");
    for relative in ["src/auth/lib.rs", "openspec/specs/x/spec.md"] {
        let path = root.path().join(relative);
        let input = serde_json::json!({ "path": path.to_string_lossy() });
        assert!(
            !preclose::touched("write", &input, root.path()),
            "非架构域路径不命中：{relative}"
        );
    }
}

/// 正向（表驱动）：`bash` 写面命令（重定向 / `tee` / 追加）指向模型路径 → `true`
/// （与保护闸同一写面提取面）。
#[test]
fn touched_bash写面命中() {
    let root = healthy_root("touched-bash-write");
    let model = model_file(root.path()).to_string_lossy().into_owned();
    for command in [
        format!("cat > {model}"),
        format!("tee {model}"),
        format!("echo 'kind = \"module\"' >> {model}"),
    ] {
        let input = serde_json::json!({ "command": command });
        assert!(
            preclose::touched("bash", &input, root.path()),
            "写面命令应命中：{command}"
        );
    }
}

/// 边界（表驱动）：只读命令（`ls` / `cat x` / `grep -n x y`）→ `false`。
#[test]
fn touched_bash只读命令不命中() {
    let root = healthy_root("touched-bash-read");
    for command in [
        "ls src",
        "cat src/auth/lib.rs",
        "grep -n login src/auth/lib.rs",
    ] {
        let input = serde_json::json!({ "command": command });
        assert!(
            !preclose::touched("bash", &input, root.path()),
            "只读命令不命中：{command}"
        );
    }
}

/// 边界（表驱动）：空命令串 / 空白串 → `false`（`written_paths` 空数组）。
#[test]
fn touched_bash空命令不命中() {
    let root = healthy_root("touched-bash-empty");
    for command in ["", "   \t\n"] {
        let input = serde_json::json!({ "command": command });
        assert!(
            !preclose::touched("bash", &input, root.path()),
            "空命令不命中：{command:?}"
        );
    }
}

/// 边界（表驱动）：命名工具非 `write` / `edit` / `bash` → 恒 `false`，即便入参带
/// `path`（射程由名字白名单表达）。
#[test]
fn touched其他工具名恒false() {
    let root = healthy_root("touched-names");
    let input = serde_json::json!({ "path": model_file(root.path()).to_string_lossy() });
    for name in ["read", "archi_detail", "finish_step"] {
        assert!(
            !preclose::touched(name, &input, root.path()),
            "工具 {name} 不在写面射程内"
        );
    }
}

/// 异常（表驱动）：大小写 / 盘符与 `cwd` 前缀失配的绝对路径 → `false`（假阴由 T2 兜底，
/// 不为它扩提取面、不加路径折叠）。
#[test]
fn touched前缀失配假阴不命中() {
    let root = healthy_root("touched-case");
    let relative = foundation::layout::archi_models_rel_dir();
    let upper = root
        .path()
        .join(relative.to_uppercase())
        .join("x.toml")
        .to_string_lossy()
        .into_owned();
    let other_drive = format!("Z:/project/{relative}/x.toml");
    for path in [upper, other_drive] {
        let input = serde_json::json!({ "path": path });
        assert!(
            !preclose::touched("write", &input, root.path()),
            "前缀失配即假阴：{path}"
        );
    }
}

/// 异常：`bash` 写目标的不可解析形态（含 `~` 变量 / 空目标）→ 该 op 跳过、其余照判，
/// 零 panic。
#[test]
fn touched不可解析写目标跳过() {
    let root = healthy_root("touched-unparsable");
    for command in [
        "cat > ~/archi-graph-model.toml".to_owned(),
        "cat > $TARGET".to_owned(),
        "tee ''".to_owned(),
    ] {
        let input = serde_json::json!({ "command": command });
        assert!(
            !preclose::touched("bash", &input, root.path()),
            "不可解析目标不 panic 且不命中：{command}"
        );
    }
}

// ---------------------------------------------------------------------------
// `start` / `before_done`：触发面
// ---------------------------------------------------------------------------

/// 正向：T1 命中（`observe_tool` 观测到架构域写入）且盘面未变 → 发一条
/// `archi_preclose`，payload 含 `status` / `passed` / 五条目槽 / `truncated` /
/// `artifacts` / `changedAssets = false`（零 `counts` / `durationMs`）。
#[tokio::test]
async fn t1命中发notice() {
    let root = healthy_root("run-t1");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;

    let notices = notices(&events);
    assert_eq!(notices.len(), 1, "恰一条 notice");
    let (subtype, payload) = notices[0];
    assert_eq!(subtype, "archi_preclose");
    assert!(payload["status"].is_string(), "payload 含 status");
    assert!(payload["passed"].is_boolean(), "payload 含 passed");
    assert!(
        payload.get("counts").is_none() && payload.get("durationMs").is_none(),
        "计数键与耗时退役（耗时只进引擎日志）"
    );
    assert!(
        payload.get("truncated").is_some(),
        "payload 含 truncated（与 archi_check 同形）"
    );
    assert!(
        payload["artifacts"].is_object(),
        "payload 含 artifacts 三列"
    );
    assert_eq!(
        payload["changedAssets"],
        Value::Bool(false),
        "盘面未变即 changedAssets = false"
    );
}

/// 正向：T2 命中（零 `observe_tool`、盘面在两测点之间被改）→ 同样发 notice 且
/// `changedAssets = true`（起点哈希由 `start` 记录）。
#[tokio::test]
async fn t2命中发notice() {
    let root = healthy_root("run-t2");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, false, |cwd| {
        write_model(
            cwd,
            concat!(
                "[element.\"App\"]\n",
                "kind = \"package\"\n",
                "\n",
                "[element.\"App.Auth\"]\n",
                "kind = \"module\"\n",
                "path = [\"./src/auth/\"]\n",
                "summary = \"认证模块\"\n",
            ),
        );
    })
    .await;

    let notices = notices(&events);
    assert_eq!(notices.len(), 1, "恰一条 notice");
    assert_eq!(notices[0].0, "archi_preclose");
    assert_eq!(
        notices[0].1["changedAssets"],
        Value::Bool(true),
        "盘面变化即 changedAssets = true"
    );
}

/// 边界：T1、T2 皆假 → 接收端零事件（纯问答不产生转录噪声，只留引擎日志）。
#[tokio::test]
async fn 双假零notice() {
    let root = healthy_root("run-skip");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, false, |_| {}).await;
    assert!(events.is_empty(), "零事件，实际: {events:?}");
}

/// 边界：未 `start`（无起点哈希）→ `before_done` 静默早退：零事件、零 panic
/// （起手任务失败的 fail-open 同臂）。
#[tokio::test]
async fn 未起手直接收口静默() {
    let root = healthy_root("run-no-start");
    let turn = loop_turn(root.path());
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(32);
    preclose::ArchiPreclose::new()
        .before_done(&sender, &turn)
        .await;
    drop(sender);
    assert!(
        receiver.recv().await.is_none(),
        "无起点哈希即零事件（fail-open 早退）"
    );
}

/// 边界：空盘（三处资产根皆不存在）→ `start` 不报错、T1/T2 皆假时零事件。
#[tokio::test]
async fn 空盘起手稳定零事件() {
    let root = tempfile::Builder::new()
        .prefix("sdk-preclose-baseline-empty-")
        .tempdir()
        .expect("创建合成目录失败");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, false, |_| {}).await;
    assert!(events.is_empty(), "空盘起手稳定且零事件，实际: {events:?}");
}

/// 异常：`drift::check` 返回 `CheckError`（架构域配置非法）→ 发
/// `archi_preclose_skipped` 且 `reason` 含成因，函数正常返回（不抛错、不阻断收口）。
#[tokio::test]
async fn 配置非法fail_open() {
    let root = healthy_root("run-config-error");
    let config = foundation::layout::archi_config_path(root.path());
    std::fs::create_dir_all(config.parent().expect("父目录")).expect("建架构域目录");
    std::fs::write(&config, "{ \"unknownKey\": [] }").expect("写配置");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;

    let notices = notices(&events);
    assert_eq!(notices.len(), 1, "fail-open 仍恰一条 notice");
    let (subtype, payload) = notices[0];
    assert_eq!(subtype, "archi_preclose_skipped");
    assert!(
        payload["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("unknownKey")),
        "reason 携成因：{payload}"
    );
}

/// 边界：零请求增量 / 零历史追加——函数发出的事件种类集合 ⊆ `{SystemNotice}`（不回灌
/// 模型、不催轮次）。
#[tokio::test]
async fn 事件种类只有notice() {
    let root = healthy_root("run-only-notice");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    assert!(!events.is_empty(), "触发面应有事件");
    for event in &events {
        assert!(
            matches!(event, AgentEventKind::SystemNotice { .. }),
            "只发 SystemNotice，实际: {event:?}"
        );
    }
}

/// 边界：空架构域（无模型）→ notice `status = "skipped"` 照常发出，`passed` 与
/// `report.passed()` 一致。
#[tokio::test]
async fn 空架构域仍发notice() {
    let root = tempfile::Builder::new()
        .prefix("sdk-preclose-run-empty-")
        .tempdir()
        .expect("创建合成目录失败");
    write_file(root.path(), "src/loose/orphan.ts", "export const x = 1;\n");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    let notices = notices(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].1["status"], "skipped", "无模型即 skipped");
    assert_eq!(
        notices[0].1["passed"],
        Value::Bool(true),
        "skipped 报告零 errors 即 passed"
    );
}

/// 边界：常态大报告（数百条 unmatched）→ payload 零 unmatched 路径串（明细不上线，
/// 归属面读数走 `archi_check` 的 `scope = files`）。
#[tokio::test]
async fn 常态大报告只出计数() {
    let root = tempfile::Builder::new()
        .prefix("sdk-preclose-run-scale-")
        .tempdir()
        .expect("创建合成目录失败");
    write_model(
        root.path(),
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    write_file(root.path(), "src/auth/lib.rs", "pub fn login() {}\n");
    let mut orphans: Vec<String> = Vec::new();
    for index in 0..302 {
        let relative = format!("src/loose/orphan{index}.ts");
        write_file(root.path(), &relative, "export const x = 1;\n");
        orphans.push(relative);
    }
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    let notices = notices(&events);
    assert_eq!(notices.len(), 1);
    let payload = notices[0].1;
    let text = payload.to_string();
    assert!(
        payload.get("counts").is_none(),
        "计数键退役：数量由调用方数 items 得出"
    );
    for orphan in &orphans {
        assert!(
            !text.contains(orphan.as_str()),
            "notice payload MUST NOT 出现 unmatched 路径串 {orphan}"
        );
    }
}

/// 组合：notice payload = `check_problems(report, artifacts, None)` 逐字段 + 追加
/// `changedAssets`（投影单点，零第二份装配；耗时只进引擎日志）。
#[tokio::test]
async fn payload与check_problems同源() {
    let root = healthy_root("run-same-source");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    let payload = notices(&events)[0].1;

    let report = archi::drift::check(archi::drift::CheckInput {
        root: root.path(),
        change: None,
        cancel: foundation::cancel::CancelFlag::never(),
    })
    .expect("同一盘面应判定成功");
    let artifacts = archi::artifact_check(root.path()).expect("生成物比对应成功");
    let problems = check_problems(&report, &artifacts, None);
    let mut expected = problems.as_object().expect("投影为对象").clone();
    expected.insert("changedAssets".to_owned(), Value::Bool(false));
    assert_eq!(
        payload.as_object().expect("payload 为对象"),
        &expected,
        "payload 与 check_problems 逐字段相等（+ changedAssets）"
    );
}

/// 异常（C11 / Q-16 ③）：坏模型（`dependsOnAncestor` 结构错）→ 生成物比对的元素表
/// 来源拒绝带结构诊断的模型（`artifact_check` 即 `Err`）⇒ 本钩子走
/// `archi_preclose_skipped`（`drift::check` 与 `artifact_check` 任一 `Err` 同走 skipped
/// 臂），`reason` 携结构错成因；MUST NOT `.ok()` 吞成空三列（skipped 载荷无
/// `artifacts` 键）、MUST NOT panic、MUST NOT 改 `TurnDone`。
#[tokio::test]
async fn 坏模型走skipped臂而非空报告() {
    let root = tempfile::Builder::new()
        .prefix("sdk-preclose-bad-model-")
        .tempdir()
        .expect("创建合成目录失败");
    write_model(
        root.path(),
        concat!(
            "[element.\"Root\"]\n",
            "kind = \"package\"\n",
            "path = [\"./src/\"]\n",
            "\n",
            "[element.\"Root.Child\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "\n",
            "[[relation]]\n",
            "from = \"Root.Child\"\n",
            "to = \"Root\"\n",
        ),
    );
    write_file(
        root.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;

    let notices = notices(&events);
    assert_eq!(
        notices.len(),
        1,
        "坏模型也恰一条 notice（fail-open 不 panic）"
    );
    let (subtype, payload) = notices[0];
    assert_eq!(
        subtype, "archi_preclose_skipped",
        "生成物比对在坏模型上失败 ⇒ skipped 臂（不是半真报告）：{payload}"
    );
    let reason = payload["reason"].as_str().expect("skipped 臂携成因文案");
    assert!(
        reason.contains("dependsOnAncestor"),
        "成因点名结构错条目：{reason}"
    );
    assert!(
        payload.get("artifacts").is_none(),
        "MUST NOT `.ok()` 吞成空三列（skipped 载荷零 artifacts 键）：{payload}"
    );
}

/// 异常（AC-4 / D8 第二行）：`drift::check` 返回 `CheckError::Scan`（看护配置
/// `exclude` 含语法非法 glob）→ 发 `archi_preclose_skipped`，`reason` 含非法条目原文，
/// 函数正常返回（不阻断收口）。
#[tokio::test]
async fn 扫描面检查错误跳过并携成因() {
    let root = healthy_root("run-scan-error");
    let config = foundation::layout::archi_config_path(root.path());
    std::fs::create_dir_all(config.parent().expect("父目录")).expect("建架构域目录");
    std::fs::write(&config, "{ \"exclude\": [\"src/[legacy\"] }").expect("写配置");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;

    let notices = notices(&events);
    assert_eq!(notices.len(), 1, "fail-open 仍恰一条 notice");
    let (subtype, payload) = notices[0];
    assert_eq!(subtype, "archi_preclose_skipped");
    assert!(
        payload["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("src/[legacy")),
        "reason 携扫描面成因原文：{payload}"
    );
}

/// 异常（AC-4 / D8 第三面）：`spawn_blocking` 任务失败（`JoinError`）分支发
/// `archi_preclose_skipped` 且 `reason` 含「自检任务失败」。
///
/// 该分支是阻塞池 panic / 取消的 fail-open 兜底：真实 `drift::check` 全程无 panic
/// 点，无法从公共入参确定性地注入一次 `JoinError`，故以源码锚守住分支文案与子类
/// （与 `run` 内三臂一一对应）。
#[test]
fn 自检任务失败分支带成因文案() {
    let source = include_str!("preclose.rs");
    assert!(
        source.contains("Err(join_error) =>"),
        "JoinError 分支在场（spawn_blocking 失败面）"
    );
    assert!(
        source.contains("自检任务失败: {join_error}"),
        "reason 文案含「自检任务失败」并携 JoinError"
    );
    assert!(
        source.contains("ARCHI_PRECLOSE_SKIPPED"),
        "失败面走 archi_preclose_skipped 子类"
    );
}

/// 异常（fail-open ②③）：**不改 `TurnDone`、不可阻断收敛**——触发面（T1 命中）与失败
/// 面（`CheckError`）两形态的事件种类集合都 ⊆ `{SystemNotice}`（零 `TurnDone`、零
/// `api_error`、零 `Message` / `MessageDelta`）；`before_done` 三臂一律正常返回
/// （返回 `()`）；接收端先行关闭仍不 panic、不阻断收敛。
///
/// `JoinError` 臂不造人为崩溃——以「两个 match 臂共用同一 `archi_preclose_skipped`
/// 常量」的源码锚覆盖（常量单点、字面量单处、`TurnDone` 只出现在 doc 禁令里）。
#[tokio::test]
async fn fail_open不改trundone且不可阻断收敛() {
    // ① 触发面（T1 命中）：事件流恰一条 SystemNotice，零其它事件种类
    let root = healthy_root("run-fail-open-trigger");
    let turn = loop_turn(root.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    assert_eq!(events.len(), 1, "触发面事件流只有一条，实际: {events:?}");
    assert!(
        matches!(events[0], AgentEventKind::SystemNotice { .. }),
        "唯一事件是 SystemNotice（零 TurnDone）：{events:?}"
    );

    // ② 失败面（`CheckError`）：同样只有一条 SystemNotice，subtype 为 skipped
    let broken = healthy_root("run-fail-open-error");
    let config = foundation::layout::archi_config_path(broken.path());
    std::fs::create_dir_all(config.parent().expect("父目录")).expect("建架构域目录");
    std::fs::write(&config, "{ \"unknownKey\": [] }").expect("写配置");
    let broken_turn = loop_turn(broken.path());
    let failed = drive(&preclose::ArchiPreclose::new(), &broken_turn, true, |_| {}).await;
    assert_eq!(failed.len(), 1, "失败面事件流只有一条，实际: {failed:?}");
    let failed_notices = notices(&failed);
    assert_eq!(failed_notices.len(), 1, "恰一条 notice");
    assert_eq!(
        failed_notices[0].0, "archi_preclose_skipped",
        "失败面走 skipped 子类（不改 TurnDone 的 subtype / is_error）"
    );
    assert!(
        failed_notices[0].1.get("reason").is_some(),
        "payload 只有成因（不回灌模型、不携历史）：{:?}",
        failed_notices[0].1
    );

    // ③ 接收端先行关闭（sender 侧 send 失败）：`before_done` 仍返回 `()`、零 panic
    let closed_root = healthy_root("run-fail-open-closed");
    let closed_turn = loop_turn(closed_root.path());
    let hook = preclose::ArchiPreclose::new();
    hook.start(&closed_turn).await;
    let input = serde_json::json!({ "path": new_model_file(&closed_turn.cwd).to_string_lossy() });
    hook.observe_tool("write", &input, &closed_turn.cwd);
    let (sender, receiver) = mpsc::channel::<AgentEventKind>(1);
    drop(receiver);
    hook.before_done(&sender, &closed_turn).await;
    drop(sender);
    // 到达此处即「不可阻断收敛」：三臂签名返回 `()`，零 `Err` 上抛

    // 源码锚：常量单点 + 字面量单处 + 零 TurnDone 代码面 + 失败面日志一行
    let source = include_str!("preclose.rs");
    assert_eq!(
        source.matches("const ARCHI_PRECLOSE_SKIPPED").count(),
        1,
        "skipped 常量单点定义"
    );
    assert_eq!(
        source.matches("\"archi_preclose_skipped\"").count(),
        1,
        "字面量只在常量定义处（零第二份副本）"
    );
    assert_eq!(
        source.matches("ARCHI_PRECLOSE_SKIPPED").count(),
        3,
        "常量三处：定义 + 两个 match 臂（共用同一子类）"
    );
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("TurnDone") && !code.contains("api_error"),
        "代码面零 TurnDone / 零 api_error（本钩子不改终态事件）"
    );
    assert!(
        !code.contains("Message"),
        "代码面零 Message / MessageDelta（payload 不回灌模型）"
    );
    assert!(
        source.contains("收口自检失败"),
        "失败面在引擎日志留一行（可观测但不成事件）"
    );
}

// ---------------------------------------------------------------------------
// 协议面两槽与 `CheckError::Syntax` 文案（本变更）
// ---------------------------------------------------------------------------

/// 正向 / 异常：notice 的 `artifacts` 恰 `unformatted` / `orphaned` 两槽（旧三列零）；
/// 协议文件语法错 ⇒ `drift::check` 归 `CheckError::Syntax`，钩子走 `archi_preclose_skipped`
/// 臂且 `reason` 携带语法错文案（不吞成空两列、不改 `TurnDone`）。
#[tokio::test]
async fn artifacts两槽且协议语法错走skipped() {
    let healthy = healthy_root("syntax-slots");
    let turn = loop_turn(healthy.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    let (subtype, payload) = notices(&events)[0];
    assert_eq!(subtype, "archi_preclose", "健康盘面发 archi_preclose");
    let artifacts = payload["artifacts"].as_object().expect("artifacts 为对象");
    let keys: Vec<&str> = artifacts.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec!["unformatted", "orphaned"],
        "协议面对账两槽恒在场（旧 mismatched / missing 零）"
    );

    let broken = tempfile::Builder::new()
        .prefix("sdk-preclose-syntax-")
        .tempdir()
        .expect("创建合成目录失败");
    write_model(
        broken.path(),
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"src/auth/lib.rs\"\n",
        ),
    );
    write_file(broken.path(), "src/auth/lib.rs", "pub fn login() {}\n");
    write_file(broken.path(), "src/auth/lib.i.rs", "pub trait Ops {\n");
    let turn = loop_turn(broken.path());
    let events = drive(&preclose::ArchiPreclose::new(), &turn, true, |_| {}).await;
    let (subtype, payload) = notices(&events)[0];
    assert_eq!(
        subtype, "archi_preclose_skipped",
        "协议语法错走 skipped 臂（不产半真两槽）：{payload}"
    );
    let reason = payload["reason"].as_str().expect("skipped 携 reason 串");
    assert!(
        reason.contains("语法"),
        "reason 携带 CheckError::Syntax 文案：{reason}"
    );
    assert!(
        payload.get("artifacts").is_none(),
        "skipped 载荷零 artifacts 键（不吞成空两槽）：{payload}"
    );
}
