//! `commands::agents` 八管理命令的单元测试 + 「命令面 → 全局库持久化」组合
//! 关系（AC-2 / AC-3 承载；AC-4 / AC-5 / AC-9 命令面半边回溯）。默认选择
//! 命令按当前 workspace 库（root 寻址）另行覆盖。
//!
//! 装置沿 workspaces/mod_test.rs 既有先例：`#[tauri::command]` 保留原函数可
//! 直调，以 `tauri::test::mock_app()`（MockRuntime，无窗口无事件循环）manage
//! 真实 `WorkspaceStores`（tempdir 真开全局库）后经 `app.state()` 取 State，
//! 不启动真实 Tauri runtime。命令体恒经 `WorkspaceStores::global()` 真实组合
//! store crate（文件系统 / db 不 mock，引用阻止场景以真实 agent 记录引用
//! 构造）；组合链（save → list → set_default → default 解析 → 重开一致）
//! 在本文件承载，不设独立组合测试区。

use tauri::{App, Manager};

use store::{
    AgentEffortTiers, AgentEngineKind, AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol,
    AgentProviderRecord, WorkspaceStores, CLI_TENANT_RETIRED,
};

use super::{
    delete_agent_instance, delete_agent_provider, get_default_agent_instance, list_agent_instances,
    list_agent_providers, save_agent_instance, save_agent_provider, set_default_agent_instance,
    AgentProviderTuning,
};

// ---------------------------------------------------------------------------
// 装置：tempdir 数据根 + workspace 根 + mock app 托管真实 WorkspaceStores
// ---------------------------------------------------------------------------

/// 数据根 / workspace 根临时环境：tempfile RAII，测试结束自动清理。
struct Env {
    data_dir: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let data_dir = tempfile::Builder::new()
            .prefix(&format!("agents-cmd-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("agents-cmd-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self { data_dir, ws_root }
    }

    /// 当前 workspace root（默认选择命令的寻址入参）。
    fn root(&self) -> String {
        self.ws_root.path().to_string_lossy().into_owned()
    }
}

/// 以 MockRuntime 建测用 app，并在其中 manage 真实 WorkspaceStores（打开 env
/// 数据根的全局库——agent 管理七命令的数据面）。
fn app_with_stores(env: &Env) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试全局库失败");
    app.manage(stores);
    app
}

/// 三档模型 fixture（三档可区分值，供逐字段断言）。
fn fixture_tiers() -> AgentModelTiers {
    AgentModelTiers {
        high: "m-high".to_owned(),
        medium: "m-medium".to_owned(),
        low: "m-low".to_owned(),
    }
}

/// 摘 Err(String)（`AgentProviderRecord` 刻意不派生 Debug，expect_err 不可用，
/// 统一以 match 摘取）。
fn err_of<T>(result: Result<T, String>) -> String {
    match result {
        Err(message) => message,
        Ok(_) => panic!("期待 Err，实际 Ok"),
    }
}

/// save_agent_provider 新建形态直调（id None）。
fn save_new_provider(
    state: &tauri::State<'_, WorkspaceStores>,
    name: &str,
    api_key: &str,
) -> Result<AgentProviderRecord, String> {
    save_agent_provider(
        state.clone(),
        None,
        name.to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        api_key.to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
}

/// save_agent_provider 更新形态直调（id Some，保留 name / base_url）。
fn save_provider_with_key(
    state: &tauri::State<'_, WorkspaceStores>,
    id: i64,
    name: &str,
    api_key: &str,
) -> Result<AgentProviderRecord, String> {
    save_agent_provider(
        state.clone(),
        Some(id),
        name.to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        api_key.to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
}

/// save_agent_instance 直调（provider_id 直通）。
fn save_agent(
    state: &tauri::State<'_, WorkspaceStores>,
    id: Option<i64>,
    name: &str,
    engine: AgentEngineKind,
    provider_id: Option<i64>,
) -> Result<AgentInstanceRecord, String> {
    save_agent_instance(state.clone(), id, name.to_owned(), engine, provider_id)
}

// ---------------------------------------------------------------------------
// 管理命令 → 全局库持久化（AC-2 组合链）：save → list → save(Some) → delete
// → WorkspaceStores 重开后状态一致
// ---------------------------------------------------------------------------

#[test]
fn 管理命令组合链save新建_list呈现_save更新_delete删除_重开后状态一致() {
    let env = Env::new("combined-chain");
    let list_snapshot;
    {
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        // save_agent_provider(None) 新建
        let created =
            save_new_provider(&state, "组合端点", "sk-live-1234567890").expect("新建应成功");
        assert_eq!(created.id, 1, "命令面新建经 global() 写事务内 max+1 分配");
        // list_agent_providers 清单呈现
        let listed = list_agent_providers(state.clone()).expect("list 应成功");
        assert_eq!(listed, vec![created.clone()], "清单呈现落库记录");

        // save_agent_provider(Some) 更新整行替换
        let updated = save_provider_with_key(&state, created.id, "组合端点", "sk-updated-999")
            .expect("更新应成功");
        assert_eq!(updated.id, created.id, "更新 id 不变");
        assert_eq!(updated.api_key, "sk-updated-999", "整行替换生效");

        // delete_agent_provider 删除
        let hit = delete_agent_provider(state.clone(), created.id).expect("删除应成功");
        assert!(hit, "命中删除返回 true");
        list_snapshot = list_agent_providers(state.clone()).unwrap();
        assert!(list_snapshot.is_empty(), "删除后清单为空");

        // list_agent_instances 同 list 模板（空库空数组）
        assert!(list_agent_instances(state.clone()).unwrap().is_empty());

        // tauri 托管值生命周期长于 App（redb 文件锁不随 App drop 释放）：
        // 显式取回注册表销毁，重开同一数据根才能拿到文件锁
        #[allow(deprecated)]
        let _stores = app.unmanage::<WorkspaceStores>().expect("应处于托管中");
    }

    // WorkspaceStores 重开后状态一致（命令面经 global() 真实组合 store crate）
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    assert_eq!(
        list_agent_providers(state.clone()).unwrap(),
        list_snapshot,
        "重开后 provider 清单与删除后状态一致"
    );
    assert!(list_agent_instances(state.clone()).unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// save_agent_provider 留空 key 回填（AC-2）：id 存在且入参 api_key 空串 →
// 读存量记录回填原值（留空 = 保持原值）
// ---------------------------------------------------------------------------

#[test]
fn save_agent_provider_id存在且api_key空串_读存量回填原值() {
    let env = Env::new("keep-key");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created =
        save_new_provider(&state, "保原值端点", "sk-live-1234567890").expect("新建应成功");

    // 编辑态 api_key 恒空提交：落库 key 与存量逐字段一致
    let saved =
        save_provider_with_key(&state, created.id, "保原值端点", "").expect("留空 key 提交应成功");

    assert_eq!(saved.id, created.id);
    assert_eq!(
        saved.api_key, "sk-live-1234567890",
        "留空 = 保持原值（命令层读存量回填，store 恒收全字段）"
    );
    // 落库复核
    assert_eq!(
        list_agent_providers(state.clone()).unwrap()[0].api_key,
        "sk-live-1234567890"
    );
}

#[test]
fn save_agent_provider_id存在且api_key非空_直接落新值_新建传空key空值落库() {
    let env = Env::new("key-boundary");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_new_provider(&state, "边界端点", "sk-live-1234567890").expect("新建应成功");

    // id 存在且 api_key 非空：显式换 key 不误回填
    let replaced = save_provider_with_key(&state, created.id, "边界端点", "sk-new-777")
        .expect("显式换 key 应成功");
    assert_eq!(replaced.api_key, "sk-new-777", "非空直接落新值");

    // id=None 新建传空 key：空值落库（新建语义无原值可保）
    let blank_new = save_new_provider(&state, "空key端点", "").expect("空 key 新建应成功");
    assert_eq!(blank_new.api_key, "", "新建空 key 原样落库");
}

// ---------------------------------------------------------------------------
// provider 命令校验与删除语义（AC-2 / AC-5）
// ---------------------------------------------------------------------------

#[test]
fn provider命令_重名保存err清单不变_更新miss_id_err_name空白err() {
    let env = Env::new("provider-reject");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_new_provider(&state, "占名端点", "sk-live-1234567890").expect("新建应成功");

    // 重名保存 reject：Err 且清单不变
    let dup = save_new_provider(&state, "占名端点", "sk-live-1234567890");
    let err = err_of(dup);
    assert!(err.contains("占名端点"), "错误串含 name 语境，实际: {err}");
    let listed = list_agent_providers(state.clone()).unwrap();
    assert_eq!(listed, vec![created], "清单不变（失败无副作用）");

    // 更新 miss id：Err（store 行存在校验统一报错）
    let miss = save_provider_with_key(&state, 999, "幽灵端点", "sk-live-1234567890");
    let err = err_of(miss);
    assert!(err.contains("999"), "错误串含 id 语境，实际: {err}");

    // name 空白：Err
    let blank = save_agent_provider(
        state.clone(),
        None,
        "   ".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    );
    assert!(blank.is_err(), "name 空白应 Err");
}

#[test]
fn provider删除语义_命中oktrue_被引用err透传_miss幂等okfalse_空库list空数组() {
    let env = Env::new("provider-delete");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 空库 list 空数组
    assert!(
        list_agent_providers(state.clone()).unwrap().is_empty(),
        "list_agent_providers 空库空数组"
    );

    // miss 幂等 Ok(false)
    assert!(
        !delete_agent_provider(state.clone(), 999).unwrap(),
        "delete miss 幂等返回 false"
    );

    // 命中 Ok(true)
    let provider = save_new_provider(&state, "可删端点", "sk-live-1234567890").expect("新建应成功");
    assert!(delete_agent_provider(state.clone(), provider.id).unwrap());

    // 被引用 Err 透传（引用阻止场景以真实 agent 记录引用构造）
    let referenced =
        save_new_provider(&state, "被引用端点", "sk-live-1234567890").expect("新建应成功");
    let agent = save_agent(
        &state,
        None,
        "引用方实例",
        AgentEngineKind::Sdk,
        Some(referenced.id),
    )
    .expect("sdk agent 新建应成功");
    let err = delete_agent_provider(state.clone(), referenced.id).expect_err("被引用删除应 Err");
    assert!(
        err.contains("引用方实例"),
        "引用阻止 Err 含引用方 name 提示，实际: {err}"
    );
    // 两类记录均原样（不级联不静默删除）
    assert_eq!(list_agent_providers(state.clone()).unwrap().len(), 1);
    assert_eq!(list_agent_instances(state.clone()).unwrap(), vec![agent]);
}

// ---------------------------------------------------------------------------
// agent 命令 engine 约束（AC-3 / AC-5）：sdk 必填与拒 Cli 校验单点在 store，
// 命令层零校验逻辑、Err(String) 透传
// ---------------------------------------------------------------------------

#[test]
fn agent命令_sdk新建携provider_ok_薄包装透传store落库记录() {
    let env = Env::new("agent-engine-ok");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // sdk 引擎选存量 provider：命令体平参直入 store（薄包装不加工）
    let provider = save_new_provider(&state, "引擎端点", "sk-live-1234567890").expect("新建应成功");
    let sdk = save_agent(
        &state,
        None,
        "sdk实例",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("sdk 新建应成功");
    assert_eq!(sdk.provider_id, Some(provider.id));
    assert_eq!(
        list_agent_instances(state.clone()).unwrap(),
        vec![sdk],
        "清单透传落库记录（薄包装不加工）"
    );
}

/// 预置存量 cli 实例行（native_db 裸构造绕过 store 写入口拒面——命令面「存量
/// 行更新拒」透传链的被测前提数据形态；须在 `app_with_stores` 之前落盘）。
fn preset_cli_row(env: &Env, id: i64, name: &str) {
    let path = env.data_dir.path().join("desktop-global.redb");
    let mut models = native_db::Models::new();
    models
        .define::<AgentInstanceRecord>()
        .expect("定义 AgentInstanceRecord 失败");
    let db = native_db::Builder::new()
        .create(&models, &path)
        .expect("预置存量全局库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    let mut instance = AgentInstanceRecord::new(name.to_owned(), AgentEngineKind::Cli, None);
    instance.id = id;
    rw.insert(instance).expect("写入存量 cli 行失败");
    rw.commit().expect("提交预置事务失败");
}

#[test]
fn save_agent_instance拒cli透传_新建与更新均逐字退役文案() {
    let env = Env::new("agent-cmd-reject-cli");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let provider = save_new_provider(&state, "拒面端点", "sk-live-1234567890").expect("新建应成功");

    // engine: Cli 新建 → Err（store 单点校验透传不吞不改写；除 StoreError::Db
    // 通用前缀外逐字 CLI_TENANT_RETIRED，DD3）
    let err = err_of(save_agent(
        &state,
        None,
        "cli新实例",
        AgentEngineKind::Cli,
        None,
    ));
    assert_eq!(
        err,
        format!("db: {CLI_TENANT_RETIRED}"),
        "命令面 Err 为 store 错误串原样透传，实际: {err}"
    );

    // engine: Cli 更新形态同拒（携存量 id 同样先过入参口）
    let created = save_agent(
        &state,
        None,
        "sdk在库",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("sdk 新建应成功");
    let err = err_of(save_agent(
        &state,
        Some(created.id),
        "更新为cli",
        AgentEngineKind::Cli,
        None,
    ));
    assert_eq!(err, format!("db: {CLI_TENANT_RETIRED}"), "更新臂同文案透传");

    // 拒后零写入：清单仅 sdk 在库行
    assert_eq!(
        list_agent_instances(state.clone()).unwrap(),
        vec![created],
        "失败无副作用：清单不变"
    );
}

#[test]
fn save_agent_instance存量cli行更新拒_含改engine整行透传store单点() {
    let env = Env::new("agent-cmd-reject-stored");
    preset_cli_row(&env, 7, "存量cli");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let provider = save_new_provider(&state, "整行端点", "sk-live-1234567890").expect("新建应成功");

    // 存量 cli 行整行更新（含「改 engine 为 sdk」）→ 拒——命令面 → store
    // 双拒透传组合链贯通（AC-5 全链锚）
    let err = err_of(save_agent(
        &state,
        Some(7),
        "存量cli改sdk",
        AgentEngineKind::Sdk,
        Some(provider.id),
    ));
    assert_eq!(
        err,
        format!("db: {CLI_TENANT_RETIRED}"),
        "存量行口透传，实际: {err}"
    );

    // 拒后零写入：存量行原样可读（list 呈现），并可删（可读可删不可改）
    let listed = list_agent_instances(state.clone()).unwrap();
    assert_eq!(listed.len(), 1, "拒后零写入");
    assert_eq!(listed[0].engine, AgentEngineKind::Cli, "存量行原样");
    assert_eq!(listed[0].name, "存量cli", "存量行整行不可改");
    assert!(
        delete_agent_instance(state.clone(), 7).unwrap(),
        "存量 cli 行可删（可读可删不可改的删半边）"
    );
}

#[test]
fn set_default_agent_instance拒cli目标_逐字透传且零写入() {
    let env = Env::new("agent-cmd-reject-default");
    preset_cli_row(&env, 9, "默认cli");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();

    // Cli 目标 id → Err（`validate_default_agent_instance` 单点校验透传），除
    // StoreError::Db 通用前缀外逐字 CLI_TENANT_RETIRED（DD3）
    let err = err_of(set_default_agent_instance(state.clone(), root.clone(), 9));
    assert_eq!(err, format!("db: {CLI_TENANT_RETIRED}"), "实际: {err}");

    // 零数据写入：workspace 默认选择未落
    assert_eq!(
        get_default_agent_instance(state.clone(), root).unwrap(),
        None,
        "Cli 目标拒收不写默认选择"
    );
}

#[test]
fn get_default_agent_instance_blank_root空读_非法root写err() {
    let env = Env::new("agent-cmd-default-root");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 读语义：blank root 空结果
    assert_eq!(
        get_default_agent_instance(state.clone(), "  ".to_owned()).unwrap(),
        None,
        "blank root 读命令空结果"
    );
    // 写语义：blank root 非法入参 Err
    let err = err_of(set_default_agent_instance(state.clone(), String::new(), 1));
    assert!(err.contains("非法 root"), "写命令 blank root 应 Err: {err}");
}

#[test]
fn save_agent边界_id零为新建_负数与i64max更新miss记因_name怪值透传() {
    let env = Env::new("agent-cmd-edge");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let provider = save_new_provider(&state, "边界端点", "sk-live-1234567890").expect("新建应成功");

    // id Some(0) 等价新建（命令体 id.unwrap_or(0) 平参口径零改动）
    let created = save_agent(
        &state,
        Some(0),
        "零号新建",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("Some(0) 新建应成功");
    assert!(created.id > 0, "Some(0) 走新建臂分配 id");

    // name 超长（>1000）/ 特殊字符（`\n` `\0` emoji）平参透传不加工
    for name in [
        format!("超长名{}", "名".repeat(1100)),
        "特殊\n名\u{0}😀".to_owned(),
    ] {
        let saved = save_agent(&state, None, &name, AgentEngineKind::Sdk, Some(provider.id))
            .expect("怪值 name 应成功");
        assert_eq!(saved.name, name, "name 平参透传不加工");
    }

    // 更新 miss（-1 / i64::MAX）→ 既有「agent 不存在」Err 透传携 id 语境
    for id in [-1_i64, i64::MAX] {
        let err = err_of(save_agent(
            &state,
            Some(id),
            "幽灵更新",
            AgentEngineKind::Sdk,
            Some(provider.id),
        ));
        assert!(err.contains(&id.to_string()), "Err 携 id 语境，实际: {err}");
    }
}

#[test]
fn agent命令_sdk缺provider与悬空引用reject_store校验单点透传() {
    let env = Env::new("agent-engine-reject");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // sdk 缺 provider：reject（store 校验单点透传，命令层不加重复校验）
    let missing = save_agent(&state, None, "sdk缺provider", AgentEngineKind::Sdk, None);
    let err = missing.expect_err("sdk 缺 provider 应 reject");
    assert!(
        err.contains("sdk缺provider"),
        "错误串含 name 语境，实际: {err}"
    );

    // 悬空引用（provider_id 指向不存在的 provider）：reject
    let dangling = save_agent(&state, None, "sdk悬空", AgentEngineKind::Sdk, Some(999));
    let err = dangling.expect_err("悬空引用应 reject");
    assert!(
        err.contains("999"),
        "错误串含 provider id 语境，实际: {err}"
    );

    assert!(
        list_agent_instances(state.clone()).unwrap().is_empty(),
        "失败无副作用：清单不变"
    );
}

// ---------------------------------------------------------------------------
// agent 命令删除与默认（AC-4 / AC-5）
// ---------------------------------------------------------------------------

#[test]
fn agent命令_删默认agent后workspace默认清none_set_default标记即切换() {
    let env = Env::new("agent-default-cmd");
    let root = env.root();
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let provider = save_new_provider(&state, "默认端点", "sk-live-1234567890").expect("新建应成功");
    let first = save_agent(
        &state,
        None,
        "甲实例",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("新建应成功");
    let second = save_agent(
        &state,
        None,
        "乙实例",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("第二实例新建应成功");
    assert_ne!(first.id, second.id);

    // 标记默认 → 删除默认 agent → 当前 workspace 默认清空（删除编排先行清理）
    set_default_agent_instance(state.clone(), root.clone(), first.id).expect("标记默认应成功");
    assert_eq!(
        get_default_agent_instance(state.clone(), root.clone()).unwrap(),
        Some(first.id)
    );
    assert!(delete_agent_instance(state.clone(), first.id).unwrap());
    assert_eq!(
        get_default_agent_instance(state.clone(), root.clone()).unwrap(),
        None,
        "删默认 agent 后当前 workspace 默认清空"
    );

    // set_default 标记即切换（单行覆盖）
    set_default_agent_instance(state.clone(), root.clone(), second.id).expect("标记即切换应成功");
    assert_eq!(
        get_default_agent_instance(state.clone(), root).unwrap(),
        Some(second.id),
        "切换后默认为乙"
    );
}

#[test]
fn agent命令_set_default_miss与拒cli透传_删除miss幂等okfalse() {
    let env = Env::new("agent-cmd-miss");
    let root = env.root();
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let provider = save_new_provider(&state, "miss端点", "sk-live-1234567890").expect("新建应成功");
    let agent = save_agent(
        &state,
        None,
        "在库实例",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("新建应成功");

    // set_default miss id（0 / -1 / i64::MAX）：既有「agent 不存在」Err 透传
    for id in [0_i64, -1, i64::MAX] {
        let err = set_default_agent_instance(state.clone(), root.clone(), id)
            .expect_err("miss id 应 Err");
        assert!(err.contains(&id.to_string()), "Err 携 id 语境，实际: {err}");
    }

    // delete miss 幂等 Ok(false)
    assert!(
        !delete_agent_instance(state.clone(), 999).unwrap(),
        "删除 miss 幂等返回 false"
    );

    // 既有默认选择不受 miss 影响（miss 前 set_default 一次复核）+ 已默认幂等
    set_default_agent_instance(state.clone(), root.clone(), agent.id).expect("标记应成功");
    set_default_agent_instance(state.clone(), root.clone(), agent.id).expect("重复标记幂等");
    let _ = set_default_agent_instance(state.clone(), root.clone(), 999);
    assert_eq!(
        get_default_agent_instance(state.clone(), root).unwrap(),
        Some(agent.id),
        "miss Err 后既有默认选择不变"
    );
}

// ---------------------------------------------------------------------------
// 错误串机密边界（AC-9）：全部 Err(String) 错误串不含 api_key 明文
// ---------------------------------------------------------------------------

#[test]
fn 全部命令面err错误串不含api_key明文_错误只含name与id语境() {
    let env = Env::new("err-secret");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    const SECRET: &str = "sk-live-secret-1234567890";

    let provider = save_new_provider(&state, "机密端点", SECRET).expect("新建应成功");
    save_agent(
        &state,
        None,
        "机密引用方",
        AgentEngineKind::Sdk,
        Some(provider.id),
    )
    .expect("sdk agent 新建应成功");

    // 收集全部 Err(String) 语境：重名 / 引用阻止 / 回填 miss / sdk 校验 / 默认 miss
    let errors: Vec<String> = vec![
        err_of(save_new_provider(&state, "机密端点", SECRET)),
        err_of(delete_agent_provider(state.clone(), provider.id)),
        err_of(save_provider_with_key(&state, 999, "机密端点", "")),
        err_of(save_agent(
            &state,
            None,
            "sdk缺provider",
            AgentEngineKind::Sdk,
            None,
        )),
        err_of(save_agent(
            &state,
            None,
            "sdk悬空",
            AgentEngineKind::Sdk,
            Some(999),
        )),
        err_of(set_default_agent_instance(state.clone(), env.root(), 999)),
    ];
    assert_eq!(errors.len(), 6, "六类 Err 场景全部在收集面");

    for err in &errors {
        assert!(
            !err.contains(SECRET),
            "错误串不得含 api_key 明文，实际: {err}"
        );
    }
    // 错误只含 name / id / 计数语境（非空可读）
    assert!(errors.iter().all(|err| !err.is_empty()));
}

// ---------------------------------------------------------------------------
// save_agent_provider context_length 平参（AC-9 命令面半边）：留空 = None
// 未配置语义（MUST NOT 落 0 / 128000 字面）；与 api_key 回填语义正交
// ---------------------------------------------------------------------------

#[test]
fn save携context_length落库且重开一致() {
    let env = Env::new("ctx-window");
    let list_snapshot;
    {
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        // 新建携 Some(200_000)：命令面平参直入记录构造
        let created = save_agent_provider(
            state.clone(),
            None,
            "窗长端点".to_owned(),
            AgentProviderProtocol::Openai,
            "https://api.example.com/v1".to_owned(),
            "sk-live-1234567890".to_owned(),
            fixture_tiers(),
            AgentProviderTuning {
                context_length: Some(200_000),
                max_tokens: None,
                web_search: false,
                efforts: AgentEffortTiers::default(),
            },
        )
        .expect("新建应成功");
        assert_eq!(created.context_length, Some(200_000), "命令面平参落记录");

        // list 读回一致（组合链扩字段）
        let listed = list_agent_providers(state.clone()).expect("list 应成功");
        assert_eq!(listed[0].context_length, Some(200_000), "清单读回一致");

        // tauri 托管值生命周期：显式 unmanage 后重开
        list_snapshot = listed;
        #[allow(deprecated)]
        let _stores = app.unmanage::<WorkspaceStores>().expect("应处于托管中");
    }

    // WorkspaceStores 重开后一致（可空列落全局库持久化）
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    assert_eq!(
        list_agent_providers(state.clone()).unwrap(),
        list_snapshot,
        "重开后 context_length 与删除前状态一致"
    );
}

#[test]
fn save留空context_length为none不落0或128000字面() {
    let env = Env::new("ctx-blank");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 留空提交 = None（未配置），非 0 非缺省字面
    let created = save_new_provider(&state, "留空端点", "sk-live-1234567890").expect("新建应成功");
    assert_eq!(created.context_length, None, "留空 = None 未配置语义");
    // 库中读回复核：无 0 / 128_000 字面
    let listed = list_agent_providers(state.clone()).unwrap();
    assert_eq!(listed[0].context_length, None, "库中无 0 / 128_000 字面");
}

#[test]
fn save编辑态context_length双向翻转按入参落库() {
    let env = Env::new("ctx-flip");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_new_provider(&state, "翻转端点", "sk-live-1234567890").expect("新建应成功");

    // None → Some(N)：编辑补窗长
    let with_window = save_agent_provider(
        state.clone(),
        Some(created.id),
        "翻转端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "".to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: Some(131_072),
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
    .expect("补窗长编辑应成功");
    assert_eq!(
        with_window.context_length,
        Some(131_072),
        "None → Some(N) 按入参落库"
    );

    // Some(N) → None：编辑清窗长（留空 = 未配置）
    let cleared = save_agent_provider(
        state.clone(),
        Some(created.id),
        "翻转端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "".to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
    .expect("清窗长编辑应成功");
    assert_eq!(
        cleared.context_length, None,
        "Some(N) → None 按入参落库（可空列双向翻转）"
    );
}

#[test]
fn save_api_key回填与新context_length参正交() {
    let env = Env::new("ctx-key-orthogonal");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_new_provider(&state, "正交端点", "sk-live-1234567890").expect("新建应成功");

    // 编辑态 api_key 传空（回填原值）+ context_length 传 Some(N)：两语义互不干扰
    let saved = save_agent_provider(
        state.clone(),
        Some(created.id),
        "正交端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "".to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: Some(200_000),
            max_tokens: None,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
    .expect("编辑应成功");

    assert_eq!(
        saved.api_key, "sk-live-1234567890",
        "api_key 留空回填原值语义不变"
    );
    assert_eq!(
        saved.context_length,
        Some(200_000),
        "context_length 无回填语义（有值即落，与 api_key 区分）"
    );
}

/// 留空 api_key 更新：回填存量原值（不覆写为空串——密钥一次填写后，前端
/// 后续更新不回传原文的契约半边）。
#[test]
fn save_agent_provider留空key更新回填原值不落空串() {
    let env = Env::new("key-backfill");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let created = save_new_provider(&state, "backfill-p", "secret-1").expect("新建应成功");
    let updated =
        save_provider_with_key(&state, created.id, &created.name, "").expect("留空 key 更新应成功");

    assert_eq!(
        updated.api_key, "secret-1",
        "空 key 回填原值（读存量记录半边）"
    );
    assert_ne!(updated.api_key, "", "不落空串");
    assert_eq!(
        list_agent_providers(state.clone())
            .expect("清单应成功")
            .into_iter()
            .find(|record| record.id == created.id)
            .expect("落库记录在场")
            .api_key,
        "secret-1",
        "回填值持久化（非仅返回面）"
    );
}

// ---------------------------------------------------------------------------
// save_agent_provider 保存期校验单点（AC-10）：模型名后缀复用引擎侧同一
// parse_model_spec（high → medium → low）+ max_tokens 下限 4096，错误串不含
// api_key；通过后落库（含 [1m] 原文与两新列）
// ---------------------------------------------------------------------------

/// 全参数直调（保存期校验面用例底座：三档 / 协议 / 双可空列全部显式）。
#[allow(clippy::too_many_arguments)]
fn save_full(
    state: &tauri::State<'_, WorkspaceStores>,
    id: Option<i64>,
    name: &str,
    protocol: AgentProviderProtocol,
    api_key: &str,
    high: &str,
    medium: &str,
    low: &str,
    context_length: Option<u64>,
    max_tokens: Option<u64>,
) -> Result<AgentProviderRecord, String> {
    save_agent_provider(
        state.clone(),
        id,
        name.to_owned(),
        protocol,
        "https://api.example.com/v1".to_owned(),
        api_key.to_owned(),
        AgentModelTiers {
            high: high.to_owned(),
            medium: medium.to_owned(),
            low: low.to_owned(),
        },
        AgentProviderTuning {
            context_length,
            max_tokens,
            web_search: false,
            efforts: AgentEffortTiers::default(),
        },
    )
}

#[test]
fn save合法形态_anthropic携后缀与下限上限逐字段保真且后缀原文落库() {
    let env = Env::new("save-legal");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let saved = save_full(
        &state,
        None,
        "合法端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-legal",
        "claude-sonnet-4-5[1m]",
        "claude-medium",
        "claude-haiku-4-5",
        Some(200_000),
        Some(4_096),
    )
    .expect("合法形态应保存成功");

    assert_eq!(saved.protocol, AgentProviderProtocol::Anthropic);
    assert_eq!(
        saved.max_tokens,
        Some(4_096),
        "恰下限放行（>= MIN_OUTPUT_TOKENS）"
    );
    assert_eq!(saved.context_length, Some(200_000));
    assert_eq!(
        saved.models.high, "claude-sonnet-4-5[1m]",
        "[1m] 原文原样落库（后缀摘除在引擎侧，保存期不归一化）"
    );
    // 回读一致性（真库往返）
    let listed = list_agent_providers(state.clone()).expect("list 应成功");
    assert_eq!(listed, vec![saved], "落库记录与返回记录一致");
}

#[test]
fn save未配置上限_两种协议均ok且不落缺省字面() {
    let env = Env::new("save-no-max-tokens");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let anthropic = save_full(
        &state,
        None,
        "未配置上限",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "claude-x",
        "claude-m",
        "claude-y",
        Some(200_000),
        None,
    )
    .expect("未配置上限应保存成功");
    assert_eq!(
        anthropic.max_tokens, None,
        "留空 = 未配置（存 null，不落 32000）"
    );

    // openai 协议同样不因协议差异拒收（字段照记，R10 边界）
    let openai = save_full(
        &state,
        None,
        "openai 未配置上限",
        AgentProviderProtocol::Openai,
        "sk-live-1234567890",
        "gpt-4o",
        "gpt-4o-mini",
        "gpt-4o-mini",
        None,
        None,
    )
    .expect("openai 协议未配置上限应保存成功");
    assert_eq!(openai.max_tokens, None);
    assert_eq!(openai.context_length, None);
}

#[test]
fn save非法后缀按档报错_high_medium_low三档均被校验() {
    let env = Env::new("save-illegal-suffix-tiers");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let cases: [(&str, &str, &str, &str); 3] = [
        ("x[2m]", "m", "l", "high"),
        ("h", "m[2m]", "l", "medium"),
        ("h", "m", "l[2m]", "low"),
    ];
    for (high, medium, low, tier) in cases {
        let error = err_of(save_full(
            &state,
            None,
            "非法后缀端点",
            AgentProviderProtocol::Anthropic,
            "sk-ant-x",
            high,
            medium,
            low,
            None,
            None,
        ));
        assert!(
            error.contains(tier),
            "{tier} 档非法应点名档位，实际: {error}"
        );
        assert!(error.contains("[2m]"), "错误串含模型名原文，实际: {error}");
        assert!(
            error.contains("模型名后缀非法"),
            "复用引擎侧 ModelSpecError 原文（无第二套规则），实际: {error}"
        );
    }

    // 失败无副作用：清单仍空
    assert!(
        list_agent_providers(state.clone()).unwrap().is_empty(),
        "校验失败零落库"
    );
}

#[test]
fn save非法后缀形态表复用引擎侧同一规则() {
    let env = Env::new("save-illegal-suffix-forms");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    for raw in ["[8k]", "[]", "[ 1m ]", "x[1m]y", "[1m]", "[2m]"] {
        let error = err_of(save_full(
            &state,
            None,
            &format!("非法形态 {raw}"),
            AgentProviderProtocol::Anthropic,
            "sk-ant-x",
            raw,
            "m",
            "l",
            None,
            None,
        ));
        assert!(
            error.contains(raw),
            "{raw} 的 Err 串与原串逐字对应，实际: {error}"
        );
    }

    // 与引擎侧同一函数同一结论（无第二套规则）
    for raw in ["[8k]", "x[1m]y", "[]"] {
        assert!(
            matches!(
                agent_runtime::parse_model_spec(raw),
                Err(agent_runtime::ModelSpecError { .. })
            ),
            "引擎侧同一函数对 {raw} 同判 Err"
        );
    }
}

#[test]
fn save上限下限_低于4096拒收且恰下限放行() {
    let env = Env::new("save-min-output");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    for tokens in [4_095_u64, 1, 0] {
        let error = err_of(save_full(
            &state,
            None,
            &format!("下限端点 {tokens}"),
            AgentProviderProtocol::Anthropic,
            "sk-ant-x",
            "claude-x",
            "m",
            "l",
            None,
            Some(tokens),
        ));
        assert!(
            error.contains("4096"),
            "下限 {tokens} 拒收且文案含 4096，实际: {error}"
        );
        assert!(
            error.contains(&tokens.to_string()),
            "文案含被拒取值，实际: {error}"
        );
    }

    // 恰下限放行
    let saved = save_full(
        &state,
        None,
        "下限放行端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "claude-x",
        "m",
        "l",
        None,
        Some(4_096),
    )
    .expect("恰 4096 应保存成功");
    assert_eq!(saved.max_tokens, Some(4_096));
}

#[test]
fn save错误串机密边界_任一err不含api_key明文() {
    let env = Env::new("save-secret-boundary");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    const CANARY: &str = "sk-ant-UNIQUE-LEAK-CANARY";

    let errors = vec![
        // 非法后缀（high 档）
        err_of(save_full(
            &state,
            None,
            "机密端点甲",
            AgentProviderProtocol::Anthropic,
            CANARY,
            "x[2m]",
            "m",
            "l",
            None,
            None,
        )),
        // 非法后缀（low 档）
        err_of(save_full(
            &state,
            None,
            "机密端点乙",
            AgentProviderProtocol::Anthropic,
            CANARY,
            "h",
            "m",
            "[1m]",
            None,
            None,
        )),
        // 上限过小
        err_of(save_full(
            &state,
            None,
            "机密端点丙",
            AgentProviderProtocol::Anthropic,
            CANARY,
            "h",
            "m",
            "l",
            None,
            Some(1),
        )),
        // store 侧拒绝（重名）
        {
            save_full(
                &state,
                None,
                "机密端点丁",
                AgentProviderProtocol::Anthropic,
                CANARY,
                "h",
                "m",
                "l",
                None,
                None,
            )
            .expect("首次保存应成功");
            err_of(save_full(
                &state,
                None,
                "机密端点丁",
                AgentProviderProtocol::Anthropic,
                CANARY,
                "h",
                "m",
                "l",
                None,
                None,
            ))
        },
    ];

    for error in errors {
        assert!(
            !error.contains(CANARY),
            "错误串不得含 api_key 明文，实际: {error}"
        );
        assert!(
            !error.contains("api_key"),
            "错误面只含档位名 / 模型名原文 / 数字下限，实际: {error}"
        );
    }
}

#[test]
fn save校验顺序_模型名先于上限且档序high先于low() {
    let env = Env::new("save-validation-order");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // ① 模型名非法 + 上限过小同时成立 → 返回模型名错误（① 先于 ②）
    let error = err_of(save_full(
        &state,
        None,
        "双非法端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "x[2m]",
        "m",
        "l",
        None,
        Some(1),
    ));
    assert!(
        error.contains("模型名后缀非法") && !error.contains("4096"),
        "模型名校验先于上限下限，实际: {error}"
    );

    // ② high 与 low 双非法 → 先报 high（档序 high → medium → low）
    let error = err_of(save_full(
        &state,
        None,
        "双档非法端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "high[2m]",
        "m",
        "low[2m]",
        None,
        None,
    ));
    assert!(
        error.contains("high") && error.contains("high[2m]") && !error.contains("low[2m]"),
        "档序 high 先行，实际: {error}"
    );

    // ③ 校验前置不产生库 IO 副作用
    assert!(
        list_agent_providers(state.clone()).unwrap().is_empty(),
        "失败后清单计数恒 0（无部分写入）"
    );
}

#[test]
fn save空模型名不新增拒收面_齐备性归启动期() {
    let env = Env::new("save-empty-model");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 三档全空：Ok（齐备性由启动期 ConfigMissing 承担）
    let all_blank = save_full(
        &state,
        None,
        "全空档端点",
        AgentProviderProtocol::Openai,
        "sk-live-1234567890",
        "",
        "",
        "",
        None,
        None,
    )
    .expect("三档全空应保存成功（不新增拒收面）");
    assert_eq!(
        all_blank.models,
        AgentModelTiers {
            high: String::new(),
            medium: String::new(),
            low: String::new(),
        }
    );

    // 单档空 + 其余带后缀：Ok
    let single_blank = save_full(
        &state,
        None,
        "单空档端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "",
        "claude-m[1m]",
        "claude-y",
        None,
        None,
    )
    .expect("单档空应保存成功");
    assert_eq!(single_blank.models.high, "");
    assert_eq!(single_blank.models.medium, "claude-m[1m]");
}

#[test]
fn save重复同id同载荷幂等_行数不增且后缀不叠加() {
    let env = Env::new("save-upsert-idempotent");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let first = save_full(
        &state,
        None,
        "幂等端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-original",
        "claude-sonnet-4-5[1m]",
        "claude-m",
        "claude-haiku-4-5",
        Some(200_000),
        Some(8_192),
    )
    .expect("首次保存应成功");
    let count_after_first = list_agent_providers(state.clone()).unwrap().len();
    assert_eq!(count_after_first, 1, "首次保存落一行");

    // 同 id 同载荷再存（写面为 upsert 整行替换，非 append）
    let second = save_full(
        &state,
        Some(first.id),
        "幂等端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-original",
        "claude-sonnet-4-5[1m]",
        "claude-m",
        "claude-haiku-4-5",
        Some(200_000),
        Some(8_192),
    )
    .expect("二次保存应成功");
    assert_eq!(second.id, first.id, "id 逐字相同（无新 id）");
    assert_eq!(second.protocol, first.protocol);
    assert_eq!(second.max_tokens, first.max_tokens);
    assert_eq!(
        second.models.high, "claude-sonnet-4-5[1m]",
        "后缀原文不叠加成 [1m][1m]"
    );
    assert_eq!(second.base_url, first.base_url);
    assert_eq!(second.name, first.name);
    assert_eq!(second.context_length, first.context_length);
    let listed = list_agent_providers(state.clone()).unwrap();
    assert_eq!(listed.len(), 1, "行数不增（无重复行）");
    assert_eq!(listed[0].id, first.id, "无新 id 分配");

    // 第三次把 api_key 留空：回填原值，仍一行
    let third = save_full(
        &state,
        Some(first.id),
        "幂等端点",
        AgentProviderProtocol::Anthropic,
        "",
        "claude-sonnet-4-5[1m]",
        "claude-m",
        "claude-haiku-4-5",
        Some(200_000),
        Some(8_192),
    )
    .expect("留空 key 再存应成功");
    assert_eq!(third.api_key, first.api_key, "回填原值后与首次逐字相同");
    assert_eq!(list_agent_providers(state.clone()).unwrap().len(), 1);
}

#[test]
fn save数值与字符串边界_上限不设拒收且双可空列独立组合() {
    let env = Env::new("save-numeric-boundary");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // max_tokens = u64::MAX：上限不设拒收
    let huge = save_full(
        &state,
        None,
        "极端上限端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        "claude-x",
        "m",
        "l",
        Some(u64::MAX),
        Some(u64::MAX),
    )
    .expect("上限极大应保存成功");
    assert_eq!(huge.max_tokens, Some(u64::MAX));
    assert_eq!(huge.context_length, Some(u64::MAX));

    // 双可空列四态独立组合（index 序号区分 name）
    for (index, (context_length, max_tokens)) in [
        (None, None),
        (Some(131_072), None),
        (None, Some(4_096)),
        (Some(200_000), Some(32_000)),
    ]
    .into_iter()
    .enumerate()
    {
        let saved = save_full(
            &state,
            None,
            &format!("双空列端点 {index}"),
            AgentProviderProtocol::Anthropic,
            "sk-ant-x",
            "claude-x",
            "m",
            "l",
            context_length,
            max_tokens,
        )
        .expect("双可空列组合应保存成功");
        assert_eq!(saved.context_length, context_length);
        assert_eq!(saved.max_tokens, max_tokens);
    }

    // 超长模型名（>1000 字符）带后缀 + emoji / \0 / 换行：Ok 且落库保真
    let long_model = format!("{}[1m]", "m".repeat(1_200));
    let special = save_full(
        &state,
        None,
        "怪值模型端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-x",
        &long_model,
        "claude-\u{0}-m",
        "claude\n-y🎉",
        None,
        Some(4_096),
    )
    .expect("怪值模型名应保存成功");
    assert_eq!(special.models.high, long_model, "超长模型名原文保真");
    assert_eq!(special.models.medium, "claude-\u{0}-m");
    assert_eq!(special.models.low, "claude\n-y🎉");
}

#[test]
fn 组合保存清单重开库_协议与上限与后缀原文三面一致() {
    let env = Env::new("save-list-reopen");
    let saved;
    {
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();
        saved = save_full(
            &state,
            None,
            "重开端点",
            AgentProviderProtocol::Anthropic,
            "sk-ant-reopen",
            "claude-sonnet-4-5[1m]",
            "claude-m[1m]",
            "claude-haiku-4-5",
            Some(200_000),
            Some(8_192),
        )
        .expect("保存应成功");

        // 清单回读逐字一致
        let listed = list_agent_providers(state.clone()).expect("list 应成功");
        assert_eq!(listed, vec![saved.clone()], "清单回读逐字一致");
        assert_eq!(listed[0].protocol, AgentProviderProtocol::Anthropic);
        assert_eq!(listed[0].max_tokens, Some(8_192));
        assert_eq!(listed[0].models.high, "claude-sonnet-4-5[1m]");

        // 显式取回托管值销毁（redb 文件锁不随 App drop 释放）
        #[allow(deprecated)]
        let _stores = app.unmanage::<WorkspaceStores>().expect("应处于托管中");
    }

    // WorkspaceStores 重开后三面仍一致（v3 版本链顺带落地）
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let reopened = list_agent_providers(state.clone()).expect("重开后 list 应成功");
    assert_eq!(reopened, vec![saved], "重开后记录逐字一致");
    assert_eq!(reopened[0].max_tokens, Some(8_192), "上限列持久");
    assert_eq!(
        reopened[0].models.medium, "claude-m[1m]",
        "后缀原文持久（不做归一化）"
    );
}

// ---------------------------------------------------------------------------
// save_agent_provider 第九参 web_search（AC-8 命令面）：零协议判定、值原样入库
// ---------------------------------------------------------------------------

/// 携第九参的保存直调（协议 / 开关显式；其余面与既有底座同款）。
fn save_with_switch(
    state: &tauri::State<'_, WorkspaceStores>,
    id: Option<i64>,
    name: &str,
    protocol: AgentProviderProtocol,
    api_key: &str,
    web_search: bool,
) -> Result<AgentProviderRecord, String> {
    save_agent_provider(
        state.clone(),
        id,
        name.to_owned(),
        protocol,
        "https://api.example.com/v1".to_owned(),
        api_key.to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search,
            efforts: AgentEffortTiers::default(),
        },
    )
}

#[test]
fn anthropic与true落库且list与重开库后回读均为true() {
    let env = Env::new("ws-true");
    let list_snapshot;
    {
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        let created = save_with_switch(
            &state,
            None,
            "搜索端点",
            AgentProviderProtocol::Anthropic,
            "sk-ant-1234567890",
            true,
        )
        .expect("保存应成功");
        assert!(created.web_search, "返回记录 webSearch = true");

        let listed = list_agent_providers(state.clone()).expect("list 应成功");
        assert!(listed[0].web_search, "list 回读 true（值原样入库）");
        list_snapshot = listed;
        #[allow(deprecated)]
        let _stores = app.unmanage::<WorkspaceStores>().expect("应处于托管中");
    }

    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    assert_eq!(
        list_agent_providers(state.clone()).expect("重开 list 应成功"),
        list_snapshot,
        "重开库后 webSearch 持久化一致"
    );
}

#[test]
fn openai与true无条件接受且不清零不报错() {
    let env = Env::new("ws-openai-true");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let saved = save_with_switch(
        &state,
        None,
        "openai 搜索端点",
        AgentProviderProtocol::Openai,
        "sk-live-1234567890",
        true,
    )
    .expect("openai + true 必须 Ok（零协议判定）");
    assert!(
        saved.web_search,
        "openai 下也原样入库 true（生效与否留给解析期）"
    );

    let listed = list_agent_providers(state.clone()).expect("list 应成功");
    assert!(listed[0].web_search, "回读仍为 true（不静默清零）");
}

#[test]
fn false两协议均ok且与未传无语义差别() {
    let env = Env::new("ws-false");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    for (protocol, name) in [
        (AgentProviderProtocol::Anthropic, "false-anthropic"),
        (AgentProviderProtocol::Openai, "false-openai"),
    ] {
        let saved = save_with_switch(&state, None, name, protocol, "sk-live-1234567890", false)
            .expect("保存应成功");
        assert!(!saved.web_search, "{protocol:?} + false → 存 false");
    }
    // bool 无三态：既有八参直调点（save_new_provider 恒传 false）与显式 false 同义
    let implicit =
        save_new_provider(&state, "默认关端点", "sk-live-1234567890").expect("保存应成功");
    assert!(!implicit.web_search, "既有调用点（false）与未传无语义差别");
}

#[test]
fn 编辑态三次翻转按入参落库且行数不增() {
    let env = Env::new("ws-flip");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_with_switch(
        &state,
        None,
        "翻转端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-1234567890",
        true,
    )
    .expect("新建应成功");

    for web_search in [false, true] {
        let saved = save_with_switch(
            &state,
            Some(created.id),
            "翻转端点",
            AgentProviderProtocol::Anthropic,
            "",
            web_search,
        )
        .expect("编辑应成功");
        assert_eq!(saved.web_search, web_search, "按入参落库（不粘滞、不累积）");
        assert_eq!(
            list_agent_providers(state.clone())
                .expect("list 应成功")
                .len(),
            1,
            "upsert 语义：行数不增"
        );
    }
}

#[test]
fn 留空api_key回填与web_search正交() {
    let env = Env::new("ws-key-orthogonal");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let created = save_with_switch(
        &state,
        None,
        "正交端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-original-890",
        false,
    )
    .expect("新建应成功");

    // 留空 key + 开关 true：原值回填且开关落 true
    let refilled = save_with_switch(
        &state,
        Some(created.id),
        "正交端点",
        AgentProviderProtocol::Anthropic,
        "",
        true,
    )
    .expect("编辑应成功");
    assert_eq!(refilled.api_key, "sk-ant-original-890", "留空 key 回填原值");
    assert!(refilled.web_search, "开关落 true");

    // 非空 key + 开关 false：两字段各自独立
    let replaced = save_with_switch(
        &state,
        Some(created.id),
        "正交端点",
        AgentProviderProtocol::Anthropic,
        "sk-ant-new-777",
        false,
    )
    .expect("编辑应成功");
    assert_eq!(replaced.api_key, "sk-ant-new-777", "非空 key 落新值");
    assert!(!replaced.web_search, "开关落 false");
}

#[test]
fn 第九参与既有失败面正交_四种err形态文案与开关取值无关() {
    for web_search in [true, false] {
        let env = Env::new("ws-error-face");
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        // 1) 空 name
        let blank = err_of(save_with_switch(
            &state,
            None,
            "",
            AgentProviderProtocol::Anthropic,
            "sk-ant-1234567890",
            web_search,
        ));
        // 2) 非法模型名后缀
        let bad_suffix = err_of(save_agent_provider(
            state.clone(),
            None,
            "后缀端点".to_owned(),
            AgentProviderProtocol::Anthropic,
            "https://api.example.com/v1".to_owned(),
            "sk-ant-1234567890".to_owned(),
            AgentModelTiers {
                high: "m-high[8k]".to_owned(),
                medium: "m-medium".to_owned(),
                low: "m-low".to_owned(),
            },
            AgentProviderTuning {
                context_length: None,
                max_tokens: None,
                web_search,
                efforts: AgentEffortTiers::default(),
            },
        ));
        // 3) max_tokens 低于下限
        let low_tokens = err_of(save_agent_provider(
            state.clone(),
            None,
            "下限端点".to_owned(),
            AgentProviderProtocol::Anthropic,
            "https://api.example.com/v1".to_owned(),
            "sk-ant-1234567890".to_owned(),
            fixture_tiers(),
            AgentProviderTuning {
                context_length: None,
                max_tokens: Some(4_095),
                web_search,
                efforts: AgentEffortTiers::default(),
            },
        ));
        // 4) 重名 provider（先落一行，再以同名新建）
        save_with_switch(
            &state,
            None,
            "重名端点",
            AgentProviderProtocol::Anthropic,
            "sk-ant-1234567890",
            web_search,
        )
        .expect("首个同名行应成功");
        let duplicate = err_of(save_with_switch(
            &state,
            None,
            "重名端点",
            AgentProviderProtocol::Anthropic,
            "sk-ant-1234567890",
            web_search,
        ));

        // 开关不参与校验：四种失败沿用既有文案（且不含 api_key 明文）
        assert!(blank.contains("名不得为空白"), "空 name 记因: {blank}");
        assert!(bad_suffix.contains("models.high"), "后缀记因: {bad_suffix}");
        assert!(low_tokens.contains("max_tokens"), "下限记因: {low_tokens}");
        assert!(duplicate.contains("重名端点"), "重名记因: {duplicate}");
        for message in [&blank, &bad_suffix, &low_tokens, &duplicate] {
            assert!(
                !message.contains("sk-ant-1234567890"),
                "错误串不含 api_key 明文: {message}"
            );
        }
        // 失败时库内无新行（仅上面预落的「重名端点」一行）
        assert_eq!(
            list_agent_providers(state.clone())
                .expect("list 应成功")
                .len(),
            1,
            "开关 {web_search}：失败面不落库"
        );
    }
}

// ---------------------------------------------------------------------------
// `save_agent_provider` 的 efforts 半面（AC-3）：两档各自 `trim()`、空串 =
// 留空、零值域校验、零协议门控；既有校验与错误面逐字保留。
// ---------------------------------------------------------------------------

/// 两档 effort fixture。
fn efforts_of(high: &str, low: &str) -> AgentEffortTiers {
    AgentEffortTiers {
        high: high.to_owned(),
        low: low.to_owned(),
    }
}

/// 携两档 effort 的保存直调（其余面同 `save_with_switch` 底座：固定
/// base_url / api_key / 三档模型 / 两空可空列）。
fn save_with_efforts(
    state: &tauri::State<'_, WorkspaceStores>,
    id: Option<i64>,
    name: &str,
    protocol: AgentProviderProtocol,
    efforts: AgentEffortTiers,
    web_search: bool,
) -> Result<AgentProviderRecord, String> {
    save_agent_provider(
        state.clone(),
        id,
        name.to_owned(),
        protocol,
        "https://api.example.com/v1".to_owned(),
        "sk-ant-1234567890".to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search,
            efforts,
        },
    )
}

#[test]
fn save_efforts两档各自trim且目录外取值零拒收() {
    let env = Env::new("efforts-trim");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let saved = save_with_efforts(
        &state,
        None,
        "裁剪端点",
        AgentProviderProtocol::Openai,
        efforts_of("  low  ", "ultra-thinking"),
        false,
    )
    .expect("目录外取值必须可存（零值域校验）");

    assert_eq!(saved.efforts.high, "low", "两侧空白裁剪后入库");
    assert_eq!(
        saved.efforts.low, "ultra-thinking",
        "目录外自定义值原样入库（不拒收、不清零）"
    );

    let listed = list_agent_providers(state.clone()).expect("list 应成功");
    assert_eq!(
        listed[0].efforts,
        efforts_of("low", "ultra-thinking"),
        "回读逐字段一致"
    );
}

#[test]
fn save_efforts两档纯空白回读空串即留空() {
    for (high, low) in [("   ", "\t"), ("\n", "  ")] {
        let env = Env::new("efforts-blank");
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        let saved = save_with_efforts(
            &state,
            None,
            "空白端点",
            AgentProviderProtocol::Anthropic,
            efforts_of(high, low),
            false,
        )
        .expect("纯空白保存应成功（= 留空）");

        assert_eq!(
            saved.efforts,
            AgentEffortTiers::default(),
            "纯空白 → 两档空串"
        );
        assert_eq!(saved.efforts.high, "", "不落 \"high\" 之类缺省字面");
        assert_eq!(saved.efforts.low, "");
    }
}

#[test]
fn save_efforts缺省两档与显式留空逐字段等价() {
    let env = Env::new("efforts-default");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let default_tiers =
        save_new_provider(&state, "缺省端点", "sk-live-1234567890").expect("保存应成功");
    assert_eq!(
        default_tiers.efforts,
        AgentEffortTiers::default(),
        "既有调用点（default）落两档空串"
    );

    let explicit = save_with_efforts(
        &state,
        None,
        "显式留空端点",
        AgentProviderProtocol::Openai,
        AgentEffortTiers::default(),
        false,
    )
    .expect("保存应成功");
    assert_eq!(
        explicit.efforts, default_tiers.efforts,
        "「显式留空」与「既有缺省」形态等价"
    );
}

#[test]
fn save_efforts两协议非空均原样入库零门控() {
    for protocol in [
        AgentProviderProtocol::Openai,
        AgentProviderProtocol::Anthropic,
    ] {
        let env = Env::new("efforts-protocol");
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        let saved = save_with_efforts(
            &state,
            None,
            "协议端点",
            protocol,
            efforts_of("max", "low"),
            false,
        )
        .expect("保存应成功");

        assert_eq!(
            saved.efforts,
            efforts_of("max", "low"),
            "{protocol:?}：零协议门控、零静默清零"
        );
    }
}

#[test]
fn save_efforts目录外自定义值可存可回读且重开库一致() {
    let env = Env::new("efforts-custom");
    let snapshot;
    {
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        for (index, value) in ["ultra-thinking", "none", "MAX"].iter().enumerate() {
            save_with_efforts(
                &state,
                None,
                &format!("自定义端点-{index}"),
                AgentProviderProtocol::Openai,
                efforts_of(value, ""),
                false,
            )
            .expect("不在任何建议清单里的值必须可存");
        }
        snapshot = list_agent_providers(state.clone()).expect("list 应成功");
        #[allow(deprecated)]
        let _stores = app.unmanage::<WorkspaceStores>().expect("应处于托管中");
    }

    let values: Vec<String> = snapshot
        .iter()
        .map(|row| row.efforts.high.clone())
        .collect();
    assert_eq!(
        values,
        vec![
            "ultra-thinking".to_owned(),
            "none".to_owned(),
            "MAX".to_owned()
        ],
        "三项目录外取值原样回读（零值域校验）"
    );

    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    assert_eq!(
        list_agent_providers(state.clone()).expect("重开 list 应成功"),
        snapshot,
        "重开库后 efforts 持久化一致"
    );
}

#[test]
fn save_efforts超长emoji与内部换行原样入库只裁两侧() {
    let env = Env::new("efforts-special");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let long = "e".repeat(1_200);

    for (index, value) in [long.as_str(), "thinking 🎉", "a\nb"].iter().enumerate() {
        let saved = save_with_efforts(
            &state,
            None,
            &format!("特殊端点-{index}"),
            AgentProviderProtocol::Openai,
            efforts_of(value, "  low  "),
            false,
        )
        .expect("保存应成功");

        assert_eq!(
            saved.efforts.high, *value,
            "超长 / emoji / 内部换行原样入库"
        );
        assert_eq!(saved.efforts.low, "low", "另一档各自裁剪");
    }
}

#[test]
fn save_efforts_id存在时按入参替换不粘滞() {
    let env = Env::new("efforts-update");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let created = save_with_efforts(
        &state,
        None,
        "更新端点",
        AgentProviderProtocol::Openai,
        efforts_of("max", "low"),
        false,
    )
    .expect("新建应成功");

    let replaced = save_with_efforts(
        &state,
        Some(created.id),
        "更新端点",
        AgentProviderProtocol::Openai,
        efforts_of("high", ""),
        false,
    )
    .expect("编辑应成功");
    assert_eq!(
        replaced.efforts,
        efforts_of("high", ""),
        "按入参整行替换（不累积、不粘滞）"
    );

    let cleared = save_with_efforts(
        &state,
        Some(created.id),
        "更新端点",
        AgentProviderProtocol::Openai,
        AgentEffortTiers::default(),
        false,
    )
    .expect("清空应成功");
    assert_eq!(
        cleared.efforts,
        AgentEffortTiers::default(),
        "清空即留空（可回未配置）"
    );
    assert_eq!(
        list_agent_providers(state.clone())
            .expect("list 应成功")
            .len(),
        1,
        "upsert 语义：行数不增"
    );
}

#[test]
fn save_efforts非空不改变既有校验面且错误串不含api_key明文() {
    let env = Env::new("efforts-error");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let secret = "sk-ant-secret-1234567890";

    // 1) 非法模型名后缀
    let bad_suffix = err_of(save_agent_provider(
        state.clone(),
        None,
        "后缀端点".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.example.com/v1".to_owned(),
        secret.to_owned(),
        AgentModelTiers {
            high: "m-high[2m]".to_owned(),
            medium: "m-medium".to_owned(),
            low: "m-low".to_owned(),
        },
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: efforts_of("max", "low"),
        },
    ));
    // 2) 上限低于下限
    let low_tokens = err_of(save_agent_provider(
        state.clone(),
        None,
        "下限端点".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.example.com/v1".to_owned(),
        secret.to_owned(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: Some(4_095),
            web_search: false,
            efforts: efforts_of("max", "low"),
        },
    ));

    assert!(
        bad_suffix.contains("m-high[2m]"),
        "非法后缀按档报错逐字保留，实际: {bad_suffix}"
    );
    assert!(
        low_tokens.contains("4095") && low_tokens.contains("4096"),
        "上限下限错误串逐字保留，实际: {low_tokens}"
    );
    for message in [&bad_suffix, &low_tokens] {
        assert!(
            !message.contains(secret),
            "错误串结构上不含 api_key 明文，实际: {message}"
        );
        assert!(
            !message.contains("effort"),
            "efforts 不参与任何校验，不进错误串，实际: {message}"
        );
    }
    assert!(
        list_agent_providers(state.clone())
            .expect("list 应成功")
            .is_empty(),
        "两次拒收均零落库"
    );
}

#[test]
fn save_留空api_key回填与efforts正交() {
    let env = Env::new("efforts-key-orthogonal");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    let created = save_with_efforts(
        &state,
        None,
        "正交端点",
        AgentProviderProtocol::Anthropic,
        efforts_of("max", "low"),
        false,
    )
    .expect("新建应成功");

    let refilled = save_agent_provider(
        state.clone(),
        Some(created.id),
        "正交端点".to_owned(),
        AgentProviderProtocol::Anthropic,
        "https://api.example.com/v1".to_owned(),
        String::new(),
        fixture_tiers(),
        AgentProviderTuning {
            context_length: None,
            max_tokens: None,
            web_search: false,
            efforts: efforts_of("high", ""),
        },
    )
    .expect("编辑应成功");

    assert_eq!(
        refilled.api_key, "sk-ant-1234567890",
        "留空 key 回填原值（既有语义不变）"
    );
    assert_eq!(
        refilled.efforts,
        efforts_of("high", ""),
        "回填与 efforts 两列正交"
    );
}

#[test]
fn save_web_search与efforts双向取值不串位() {
    for (web_search, efforts) in [
        (true, AgentEffortTiers::default()),
        (false, efforts_of("max", "low")),
    ] {
        let env = Env::new("efforts-position");
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        // 八形参逐位对齐：协议 / 可空列 / 开关 / efforts 各自落位（不串位）
        let saved = save_with_efforts(
            &state,
            None,
            "位置端点",
            AgentProviderProtocol::Anthropic,
            efforts.clone(),
            web_search,
        )
        .expect("保存应成功");

        assert_eq!(saved.web_search, web_search, "开关位落位");
        assert_eq!(saved.efforts, efforts, "efforts 位落位");
        assert_eq!(
            saved.protocol,
            AgentProviderProtocol::Anthropic,
            "协议位落位"
        );
        assert_eq!(
            saved.base_url, "https://api.example.com/v1",
            "base_url 位落位"
        );
        assert_eq!(saved.models, fixture_tiers(), "三档模型位落位");
    }
}

#[test]
fn list_model_catalog零参数直调返回两协议非空目录() {
    let catalog = super::list_model_catalog().expect("薄包装恒 Ok");

    assert!(!catalog.protocols.is_empty(), "目录 protocols 非空");
    let protocols: Vec<AgentProviderProtocol> = catalog
        .protocols
        .iter()
        .map(|entry| entry.protocol)
        .collect();
    for expected in [
        AgentProviderProtocol::Openai,
        AgentProviderProtocol::Anthropic,
    ] {
        assert!(
            protocols.contains(&expected),
            "协议段 {expected:?} 应在场，实际: {protocols:?}"
        );
    }
    for entry in &catalog.protocols {
        assert!(!entry.models.is_empty(), "{:?} 段模型非空", entry.protocol);
        assert!(
            !entry.efforts.is_empty(),
            "{:?} 段 effort 建议非空",
            entry.protocol
        );
    }
}

#[test]
fn list_model_catalog与运行时catalog逐字段相等且无加工() {
    let from_command = super::list_model_catalog().expect("薄包装恒 Ok");
    let from_runtime = agent_runtime::catalog();

    assert_eq!(
        from_command, from_runtime,
        "命令体零加工（直接返回 catalog()，无过滤 / 无排序 / 无缓存）"
    );

    let again = super::list_model_catalog().expect("第二次调用应成功");
    assert_eq!(
        again, from_command,
        "连续两次调用结果相等（零 IO、无缓存态）"
    );
}

#[test]
fn list_agent_providers带出efforts两态_清单语义零改动() {
    for efforts in [AgentEffortTiers::default(), efforts_of("max", "low")] {
        let env = Env::new("efforts-list");
        let app = app_with_stores(&env);
        let state = app.state::<WorkspaceStores>();

        let saved = save_with_efforts(
            &state,
            None,
            "清单端点",
            AgentProviderProtocol::Openai,
            efforts.clone(),
            false,
        )
        .expect("保存应成功");

        let listed = list_agent_providers(state.clone()).expect("list 应成功");
        assert_eq!(listed.len(), 1, "清单行数不变（删除 / 查询语义零改动）");
        assert_eq!(listed[0], saved, "清单记录与新列逐字段一致");
        assert_eq!(
            listed[0].efforts, efforts,
            "efforts={efforts:?} 随记录出线（空 / 非空两态均可辨）"
        );
    }
}
