//! `mount.rs`（工具挂载单源）的单元测试：十九项静态清单 / 名字查表 / 非法名
//! `Err` / `finish` 位置位铸造 / `lookup` 单点 / 夹具形态 / 类型派生面。
//!
//! 不 mock：`registry()` / `definitions` / `lookup` 全为进程内纯函数
//!（`OnceLock` 一次性静态表，无 IO / 无 spawn / 无网络）；`prompt` 用内存合成
//! 静态清单字符串；`orchestration::finish::{description, parameters}` 真实调用
//!（铸造内容即被测面，替身会掩盖 enum 对拍）。

use agent::{AskMode, FinishSpec, SessionInjections};
use archi::dto::{ApiStatus, ElementKind, GateTier};

use crate::sdk::archi_tool::ArchiContext;
use crate::sdk::mount::{
    builtin, definitions, injected, injected_finish, lookup, registry, ToolExec, ToolMount,
    ToolTier, ARCHI_API_TOOL, ARCHI_DRIFT_TOOL, ARCHI_ELEMENT_TOOL, ARCHI_GENERATE_TOOL,
    ARCHI_MODULE_TOOL, ARCHI_RELATION_TOOL, ARCHI_SCAFFOLD_TOOL, ARCHI_SEARCH_TOOL, DB_QUERY_TOOL,
    DB_TABLES_TOOL, EXPLORE_NOTE_TOOL, TOOL_NAMES, WRITE_LIMITS,
};

/// 十九项名字的期望序（前七恰七内建，五 archi 只读居中，三 archi 写随后，
/// 末三项为两只只读 DB 工具 + 提案工具）。
const EXPECTED_NAMES: [&str; 19] = [
    "read",
    "grep",
    "glob",
    "ls",
    "write",
    "edit",
    "bash",
    "create_explore_note",
    "archi_module",
    "archi_search",
    "archi_api",
    "archi_drift",
    "archi_scaffold",
    "archi_element",
    "archi_relation",
    "archi_generate",
    "db_tables",
    "db_query",
    "propose_config",
];

/// 名字投影（顺序断言面）。
fn names(mounts: &[ToolMount]) -> Vec<String> {
    mounts
        .iter()
        .map(|mount| mount.definition.name.clone())
        .collect()
}

/// 两行静态清单 prompt（动态 enum 对拍用例的合成语料）。
fn prompt_of(ids: &[&str]) -> String {
    let mut text = String::from("## Check List\n\n| ID | 检查项 | 判断依据 |\n|---|---|---|\n");
    for id in ids {
        text.push_str(&format!("| {id} | 检查项 {id} | 依据 |\n"));
    }
    text
}

/// 源码自证读产品源文件（`CARGO_MANIFEST_DIR` 相对）。
fn source_of(relative: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
        .unwrap_or_else(|error| panic!("读取 {relative} 失败: {error}"))
}

/// 旧立场的禁止短语（按片段拼接：产品源码面对这些整串零字面命中——AC-12a 含测试
/// 夹具面；判据仍在，禁的是「字面持有」）。
fn stale_stances() -> Vec<String> {
    vec![
        ["无专用", "写工具"].concat(),
        ["不设专用", "写工具"].concat(),
        ["MUST NOT 存在", "专用写"].concat(),
        // 本变更退役的三词：索引生成物、入口三态的旧字段名（`via`）、四值词表（`domain`）
        "INDEX.toml".to_owned(),
        "via".to_owned(),
        "domain".to_owned(),
    ]
}

// ---------------------------------------------------------------------------
// 正向：registry 十九项
// ---------------------------------------------------------------------------

#[test]
fn registry十九项名字唯一且有序且前七恰内建() {
    let names = names(registry());
    assert_eq!(names, EXPECTED_NAMES.to_vec(), "十九项名字逐值有序");
    assert_eq!(names.len(), 19, "十九项");

    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 19, "无重复名: {names:?}");

    assert_eq!(
        registry()[..7]
            .iter()
            .map(|mount| mount.definition.name.as_str())
            .collect::<Vec<_>>(),
        TOOL_NAMES.to_vec(),
        "前七项恰为七内建（`tools: None` 的语义载体）"
    );
    assert_eq!(builtin(), TOOL_NAMES.as_slice(), "内建名字清单同源");
}

#[test]
fn registry的tier归属逐项对应改造前三张常量表() {
    let expected: [(&str, ToolTier); 19] = [
        ("read", ToolTier::Read),
        ("grep", ToolTier::Read),
        ("glob", ToolTier::Read),
        ("ls", ToolTier::Read),
        ("write", ToolTier::Write),
        ("edit", ToolTier::Write),
        ("bash", ToolTier::Execute),
        ("create_explore_note", ToolTier::Write),
        ("archi_module", ToolTier::Read),
        ("archi_search", ToolTier::Read),
        ("archi_api", ToolTier::Read),
        ("archi_drift", ToolTier::Read),
        ("archi_scaffold", ToolTier::Read),
        ("archi_element", ToolTier::Write),
        ("archi_relation", ToolTier::Write),
        ("archi_generate", ToolTier::Write),
        ("db_tables", ToolTier::Read),
        ("db_query", ToolTier::Read),
        ("propose_config", ToolTier::Read),
    ];
    for (name, tier) in expected {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .unwrap_or_else(|| panic!("挂载清单应含 {name}"));
        assert_eq!(mount.tier, tier, "工具 {name} 的 tier 归属");
    }
    // 计数面：Read 十二 / Write 六 / Execute 一 / Protocol 零
    let count = |tier: ToolTier| registry().iter().filter(|mount| mount.tier == tier).count();
    assert_eq!(
        count(ToolTier::Read),
        12,
        "Read 十二项（五 archi + 两 DB + 四内建 + propose_config）"
    );
    assert_eq!(
        count(ToolTier::Write),
        6,
        "Write 六项（两内建 + 探索笔记 + 两模型写 + 一生成物写）"
    );
    assert_eq!(count(ToolTier::Execute), 1, "Execute 一项");
    assert_eq!(
        count(ToolTier::Protocol),
        0,
        "静态表零 Protocol（finish_step 不入表）"
    );
}

#[test]
fn registry的exec归属且finish_step不入静态表() {
    for name in TOOL_NAMES {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .expect("内建名在表内");
        assert_eq!(mount.exec, ToolExec::Pure, "内建 {name} 走纯函数执行体");
    }
    assert_eq!(
        registry()
            .iter()
            .find(|mount| mount.definition.name == EXPLORE_NOTE_TOOL)
            .expect("专用工具在表内")
            .exec,
        ToolExec::ExploreNote
    );
    for name in [
        ARCHI_MODULE_TOOL,
        ARCHI_SEARCH_TOOL,
        ARCHI_API_TOOL,
        ARCHI_DRIFT_TOOL,
        ARCHI_SCAFFOLD_TOOL,
        ARCHI_ELEMENT_TOOL,
        ARCHI_RELATION_TOOL,
        ARCHI_GENERATE_TOOL,
    ] {
        assert_eq!(
            registry()
                .iter()
                .find(|mount| mount.definition.name == name)
                .expect("archi 工具在表内")
                .exec,
            ToolExec::Archi
        );
    }
    // 两 DB 工具共用一个执行体（`ToolExec::Db`），名字由 loop 侧传入
    for name in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
        assert_eq!(
            registry()
                .iter()
                .find(|mount| mount.definition.name == name)
                .expect("DB 工具在表内")
                .exec,
            ToolExec::Db
        );
    }
    assert_eq!(
        registry()
            .iter()
            .filter(|mount| mount.exec == ToolExec::Db)
            .map(|mount| mount.definition.name.as_str())
            .collect::<Vec<_>>(),
        vec![DB_TABLES_TOOL, DB_QUERY_TOOL],
        "`ToolExec::Db` 的成员恰两工具（序即静态表序）"
    );
    assert!(
        !registry()
            .iter()
            .any(|mount| matches!(mount.exec, ToolExec::FinishStep(_))),
        "静态表内零 FinishStep（收口工具按注入面动态铸造）"
    );
}

#[test]
fn registry定义面完整十九项定义形状与非空() {
    for mount in registry() {
        let definition = &mount.definition;
        assert!(
            !definition.description.trim().is_empty(),
            "工具 {} 定义描述非空",
            definition.name
        );
        assert_eq!(
            definition.parameters["type"], "object",
            "工具 {} 参数 schema 为对象",
            definition.name
        );
    }
}

#[test]
fn registry惰性单点_两次调用同一指针且内容相等() {
    let first = registry();
    let second = registry();
    assert!(
        std::ptr::eq(first, second),
        "`OnceLock` 单点语义：两次调用返回同一指针"
    );
    assert_eq!(
        names(first).len(),
        names(second).len(),
        "同一次 get_or_init 不重建"
    );
}

// ---------------------------------------------------------------------------
// bash 定义面：`intent` 进必填 + 工具级追加强制句（长度不升为约束）
// ---------------------------------------------------------------------------

/// `intent` 字段描述必须承载的四个取值要素（分工单点：只在这一处出现）。
const INTENT_DESCRIPTION_PIECES: [&str; 4] = ["一句话", "折叠状态", "30 字", "复述命令"];

#[test]
fn bash定义required逐值为command与intent且timeout_ms仍可选() {
    let definition = lookup("bash").expect("bash 定义在案");
    let required = definition.parameters["required"]
        .as_array()
        .expect("required 数组");
    let values: Vec<&str> = required
        .iter()
        .map(|value| value.as_str().expect("字符串"))
        .collect();

    assert_eq!(
        values,
        vec!["command", "intent"],
        "逐值有序：command 先、intent 后"
    );
    assert_eq!(required.len(), 2, "恰两值（不多不少）");
    assert!(
        !values.contains(&"timeout_ms"),
        "timeout_ms 仍可选（不入 required）: {values:?}"
    );
}

#[test]
fn bash定义intent属性为字符串且长度类约束键缺席() {
    let definition = lookup("bash").expect("bash 定义在案");
    let intent = definition.parameters["properties"]["intent"]
        .as_object()
        .unwrap_or_else(|| panic!("intent 属性对象在场: {}", definition.parameters));

    assert_eq!(
        intent.get("type"),
        Some(&serde_json::json!("string")),
        "intent 为字符串"
    );
    let mut keys: Vec<&str> = intent.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["description", "type"],
        "键集恰为 type + description"
    );
    for banned in ["maxLength", "minLength", "pattern", "enum"] {
        assert!(
            intent.get(banned).is_none(),
            "intent 不得带 {banned}（长度只软提示，不升为协议约束）"
        );
    }
}

#[test]
fn bash定义intent描述四要素齐全() {
    let definition = lookup("bash").expect("bash 定义在案");
    let description = definition.parameters["properties"]["intent"]["description"]
        .as_str()
        .expect("intent 描述为字符串");

    for piece in INTENT_DESCRIPTION_PIECES {
        assert!(
            description.contains(piece),
            "字段描述缺要素 `{piece}`: {description}"
        );
    }
}

#[test]
fn bash工具级描述前缀逐字不动且末尾追加强制句() {
    let definition = lookup("bash").expect("bash 定义在案");

    assert!(
        definition
            .description
            .starts_with("执行 shell 命令并返回合并输出"),
        "既有三段描述前缀零改（追加句只能落末尾）: {}",
        definition.description
    );
    assert!(
        definition
            .description
            .ends_with("；每次调用必须给 intent（缺失或空白即拒绝执行）"),
        "末尾追加强制与后果句: {}",
        definition.description
    );
    for piece in ["30 字", "复述命令"] {
        assert!(
            !definition.description.contains(piece),
            "工具级只讲强制与后果，取值纪律 `{piece}` 只在字段描述出现: {}",
            definition.description
        );
    }
}

#[test]
fn bash定义属性键集恰为command与intent与timeout_ms() {
    let definition = lookup("bash").expect("bash 定义在案");
    let properties = definition.parameters["properties"]
        .as_object()
        .expect("properties 对象");

    let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["command", "intent", "timeout_ms"],
        "无缺失、无多余属性"
    );
}

// ---------------------------------------------------------------------------
// 正向：definitions 名字查表
// ---------------------------------------------------------------------------

#[test]
fn definitions内建七件_tools为none即七内建且零finish_step() {
    let mounts = definitions(&SessionInjections::default(), "").expect("缺省注入面合法");
    assert_eq!(mounts.len(), 7, "`tools: None` = 内建七件");
    assert_eq!(names(&mounts), TOOL_NAMES.to_vec(), "名字序 == TOOL_NAMES");
    assert!(
        !names(&mounts).contains(&"finish_step".to_owned()),
        "finish 位缺席时零 finish_step"
    );
}

#[test]
fn definitions名字清单收窄且按registry序() {
    // 入参序与 registry 序相反 → 输出按 registry 序
    let mounts = definitions(&injected(&["archi_module", "read"]), "").expect("合法名");
    assert_eq!(
        names(&mounts),
        vec!["read".to_owned(), "archi_module".to_owned()],
        "按 registry 序过滤（不按入参序）"
    );
    let mounts = definitions(&injected(&["bash", "read"]), "").expect("合法名");
    assert_eq!(
        names(&mounts),
        vec!["read".to_owned(), "bash".to_owned()],
        "read 先于 bash（registry 序）"
    );

    // 三个专用工具以名字进清单后定义由 registry 提供
    for special in [EXPLORE_NOTE_TOOL, ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL] {
        let mounts = definitions(&injected(&[special]), "").expect("专用名合法");
        assert_eq!(
            names(&mounts),
            vec![special.to_owned()],
            "专用名 {special} 可下发"
        );
    }
}

#[test]
fn definitions重复名与空清单与空串元素三形态() {
    // 重复名 → 一份（不重复下发）
    let mounts = definitions(&injected(&["read", "read"]), "").expect("重复名合法");
    assert_eq!(names(&mounts), vec!["read".to_owned()], "重复名去重下发");

    // 空清单 → 合法空面（与 None = 七件语义可辨）
    let mounts = definitions(&injected(&[]), "").expect("空清单合法");
    assert!(mounts.is_empty(), "`Some([])` = 零下发");

    // 空串元素 → 非法名
    let error = definitions(&injected(&["read", ""]), "").expect_err("空串是非法名");
    assert!(
        error.contains("注入面非法工具名"),
        "空串 Err 文案携前缀: {error}"
    );
}

#[test]
fn definitions非法名err且不返回部分清单() {
    let error =
        definitions(&injected(&["read", "no_such_tool"]), "").expect_err("清单外名字应 Err");
    assert!(
        error.contains("no_such_tool"),
        "文案携非法名（可归因）: {error}"
    );

    let error = definitions(&injected(&["README"]), "").expect_err("大小写漂移应 Err");
    assert!(error.contains("README"), "大小写漂移同样 Err: {error}");

    // 对照臂：合法单名 Ok（Err 不是「滤过后的子集」，与改造前静默滤过显式不同）
    assert!(
        definitions(&injected(&["read"]), "").is_ok(),
        "对照：合法单名 Ok"
    );
}

// ---------------------------------------------------------------------------
// 正向：finish 位铸造
// ---------------------------------------------------------------------------

#[test]
fn definitions的finish位缺席时零追加() {
    for tools in [None, Some(vec!["read".to_owned()]), Some(vec![])] {
        let injections = SessionInjections {
            preamble: None,
            tools,
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        };
        let mounts = definitions(&injections, "## Check List\n| C1 | 项 | 据 |\n").expect("合法");
        assert!(
            !names(&mounts).contains(&"finish_step".to_owned()),
            "finish 位缺席零追加，实际: {:?}",
            names(&mounts)
        );
    }
}

#[test]
fn definitions的finish位置位时末尾追加finish_step() {
    let prompt = prompt_of(&["C1", "C2"]);
    let mounts = definitions(
        &injected_finish(&[], Some(FinishSpec::EvaluatorChecklist)),
        &prompt,
    )
    .expect("finish 位合法");

    assert_eq!(mounts.len(), 1, "空名字清单 + finish 位 = 恰一项");
    let finish = mounts.last().expect("末项为收口工具");
    assert_eq!(finish.definition.name, "finish_step", "工具名");
    assert_eq!(finish.tier, ToolTier::Protocol, "收口档位为 Protocol");
    assert_eq!(
        finish.exec,
        ToolExec::FinishStep(FinishSpec::EvaluatorChecklist),
        "执行体携带收口档位"
    );
    assert_eq!(
        finish.definition.description,
        orchestration::finish::description(FinishSpec::EvaluatorChecklist),
        "描述取 description 单点"
    );

    // 追加在末尾：前七项逐名不变（`tools: None` 的正向面）
    let mounts = definitions(
        &injected_finish(&[], Some(FinishSpec::EvaluatorChecklist)),
        &prompt,
    )
    .expect("finish 位合法");
    let _ = mounts;
    let injections = SessionInjections {
        preamble: None,
        tools: None,
        finish: Some(FinishSpec::EvaluatorChecklist),
        ask: None,
        protect: None,
        before_done: None,
    };
    let mounts = definitions(&injections, &prompt).expect("finish 位置位合法");
    assert_eq!(mounts.len(), 8, "七内建 + finish_step");
    assert_eq!(
        mounts[..7]
            .iter()
            .map(|mount| mount.definition.name.as_str())
            .collect::<Vec<_>>(),
        TOOL_NAMES.to_vec(),
        "前七项逐名不变（RunStarted.tools 其余名单不变）"
    );
    assert_eq!(mounts[7].definition.name, "finish_step", "末项为收口工具");
}

#[test]
fn definitions动态enum逐值等于prompt清单id序() {
    let cases: [(&str, Vec<&str>); 3] = [
        ("C1", vec!["C1", "C2", "C3"]),
        ("A1", vec!["A1"]),
        ("R1", vec!["R1", "R2", "R3", "R4"]),
    ];
    for (_, expected_ids) in cases {
        let prompt = prompt_of(&expected_ids);
        let expected: Vec<String> = expected_ids.into_iter().map(str::to_owned).collect();
        let mounts = definitions(
            &injected_finish(&[], Some(FinishSpec::EvaluatorChecklist)),
            &prompt,
        )
        .expect("合法");
        let enum_values = mounts.last().expect("末项").definition.parameters["properties"]["items"]
            ["items"]["properties"]["id"]["enum"]
            .as_array()
            .unwrap_or_else(|| panic!("enum 数组在场，实际 prompt: {prompt}"))
            .iter()
            .map(|value| value.as_str().expect("枚举元素为字符串").to_owned())
            .collect::<Vec<_>>();
        assert_eq!(enum_values, expected, "enum 逐值有序等于 prompt ID 序");
    }

    // 退化面：prompt 为空 → enum 键缺失且其余结构在
    let mounts = definitions(
        &injected_finish(&[], Some(FinishSpec::EvaluatorChecklist)),
        "",
    )
    .expect("合法");
    let id_schema = &mounts.last().expect("末项").definition.parameters["properties"]["items"]
        ["items"]["properties"]["id"];
    assert!(id_schema.get("enum").is_none(), "空 ID 集省略 enum");
    assert_eq!(id_schema["type"], "string", "其余结构在（退化面不 panic）");
}

#[test]
fn definitions的decision形态与prompt无关() {
    let decision = |prompt: &str| {
        definitions(&injected_finish(&[], Some(FinishSpec::Decision)), prompt)
            .expect("合法")
            .last()
            .expect("末项")
            .clone()
    };
    let first = decision("");
    let second = decision(&prompt_of(&["C1"]));

    assert_eq!(first.definition.name, "finish_step");
    assert_eq!(
        first.definition.description,
        orchestration::finish::description(FinishSpec::Decision),
        "描述取 decision 形态单点"
    );
    assert_ne!(
        first.definition.description,
        orchestration::finish::description(FinishSpec::EvaluatorChecklist),
        "两形态描述不相等"
    );
    let actions: Vec<&str> = first.definition.parameters["properties"]["action"]["enum"]
        .as_array()
        .expect("action 枚举")
        .iter()
        .map(|value| value.as_str().expect("字符串"))
        .collect();
    assert_eq!(
        actions,
        vec!["backtrack", "stop"],
        "decision 形态两动作（ask 已迁出为独立阻塞工具）"
    );
    assert_eq!(
        first.definition.parameters, second.definition.parameters,
        "decision 形态参数与 prompt 无关"
    );
}

#[test]
fn definitions非法名与finish并存时err优先() {
    let error = definitions(
        &injected_finish(&["no_such_tool"], Some(FinishSpec::Decision)),
        "",
    )
    .expect_err("非法名先于铸造 Err");
    assert!(
        error.contains("no_such_tool"),
        "不静默降级为「只下发 finish_step」: {error}"
    );
}

// ---------------------------------------------------------------------------
// 边界：lookup
// ---------------------------------------------------------------------------

#[test]
fn lookup十九项命中四类未命中() {
    for name in EXPECTED_NAMES {
        let definition = lookup(name).unwrap_or_else(|| panic!("{name} 应命中"));
        assert_eq!(definition.name, name, "命中项名与入参相等");
    }
    for miss in ["", "Read", "read ", "no_such_tool"] {
        assert!(
            lookup(miss).is_none(),
            "未命中形态 {miss:?} 应 None（精确匹配、零归一化）"
        );
    }
}

#[test]
fn lookup与registry同源_定义逐字段相等() {
    for mount in registry() {
        let looked = lookup(&mount.definition.name).expect("挂载清单内名可查");
        assert_eq!(
            looked.name, mount.definition.name,
            "lookup 不改名（克隆出口）"
        );
        assert_eq!(
            looked.description, mount.definition.description,
            "lookup 不产第二份定义（描述同源）"
        );
        assert_eq!(
            looked.parameters, mount.definition.parameters,
            "lookup 不产第二份定义（参数同源）"
        );
    }
}

// ---------------------------------------------------------------------------
// 边界：测试夹具形态
// ---------------------------------------------------------------------------

#[test]
fn 夹具形态_injected与injected_finish四断言() {
    let injections = injected(&["read", "archi_module"]);
    assert_eq!(
        injections.tools,
        Some(vec!["read".to_owned(), "archi_module".to_owned()]),
        "名字清单透传"
    );
    assert_eq!(injections.preamble, None, "preamble 缺省 None");
    assert_eq!(injections.finish, None, "finish 缺省 None");

    assert_eq!(
        injected(&[]).tools,
        Some(Vec::new()),
        "空清单表达「显式空」而非 None"
    );
    assert_eq!(
        injected_finish(&["read"], Some(FinishSpec::Decision)).finish,
        Some(FinishSpec::Decision),
        "finish 位透传"
    );
    assert_eq!(
        injected(&["read"]),
        injected_finish(&["read"], None),
        "两夹具产出可等值比较（Eq 链）"
    );
}

// ---------------------------------------------------------------------------
// 边界：类型派生面
// ---------------------------------------------------------------------------

#[test]
fn 类型派生面_tier与exec可复制且mount可克隆() {
    // Copy：赋值后原值仍可用
    let tier = ToolTier::Read;
    let copied = tier;
    assert_eq!(tier, copied, "ToolTier Copy + Eq");

    let exec = ToolExec::FinishStep(FinishSpec::Decision);
    let copied_exec = exec;
    assert_eq!(exec, copied_exec, "ToolExec Copy + Eq");

    for tier in [
        ToolTier::Read,
        ToolTier::Write,
        ToolTier::Execute,
        ToolTier::Protocol,
    ] {
        assert_eq!(tier, tier, "四 tier 全值域可判等");
    }

    // ToolMount：Debug + Clone
    let mount = registry().first().expect("非空").clone();
    assert!(!format!("{mount:?}").is_empty(), "ToolMount Debug 非空");
    assert_eq!(
        mount.clone().definition.name,
        mount.definition.name,
        "clone 后定义名相等"
    );

    // 源码自证（D1 显式留白）：`ToolMount` 的 derive 行不含 `PartialEq` / `Eq`
    // ——内含 `serde_json::Value` 无 `Eq`，本类型驻 infra 不承担 `Eq` 链
    let own = source_of("src/sdk/mount.rs");
    let struct_at = own
        .find("pub(crate) struct ToolMount")
        .expect("ToolMount 定义在场");
    let head = &own[..struct_at];
    let derive_at = head.rfind("#[derive(").expect("derive 行在场");
    let derive_line = head[derive_at..]
        .split(')')
        .next()
        .expect("derive 行以 `)` 收尾");
    let derived: Vec<&str> = derive_line
        .trim_start_matches("#[derive(")
        .split(',')
        .map(str::trim)
        .collect();
    assert!(
        derived.contains(&"Debug") && derived.contains(&"Clone"),
        "ToolMount 派生 Debug + Clone，实际: {derived:?}"
    );
    assert!(
        !derived.contains(&"PartialEq") && !derived.contains(&"Eq"),
        "ToolMount derive 行不含 PartialEq / Eq（D1 显式留白），实际: {derived:?}"
    );
}

// ---------------------------------------------------------------------------
// 异常：工具名作者单点（源码自证）
// ---------------------------------------------------------------------------

#[test]
fn 工具名作者单点与字面量归属() {
    let own = source_of("src/sdk/mount.rs");
    for constant in [
        "pub(crate) const TOOL_NAMES",
        "pub(crate) const EXPLORE_NOTE_TOOL",
        "pub(crate) const ARCHI_MODULE_TOOL",
        "pub(crate) const ARCHI_SEARCH_TOOL",
    ] {
        assert!(
            own.contains(constant),
            "常量定义只在 mount.rs 一处: {constant}"
        );
    }
    assert!(
        !own.contains("\"finish_step\""),
        "mount.rs 内 `finish_step` 字面量零命中（经 orchestration::finish::TOOL_NAME 引用）"
    );

    // `TOOL_NAMES` 不参与任何判定：policy / loop 内零命中
    for relative in ["src/sdk/policy.rs", "src/sdk/loop.rs"] {
        let text = source_of(relative);
        assert!(
            !text.contains("TOOL_NAMES"),
            "{relative} 内 TOOL_NAMES 零命中（准入与成员校验全查挂载清单）"
        );
    }
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`ask` 位铸造（挂载项 / 四组合独立 / 追加序 / 定义单源）
// ---------------------------------------------------------------------------

/// ask 位夹具：名字清单 + ask 档位 + 收口档位（三面正交的构造面）。
fn injected_ask(
    names: &[&str],
    ask: Option<AskMode>,
    finish: Option<FinishSpec>,
) -> SessionInjections {
    SessionInjections {
        preamble: None,
        tools: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        finish,
        ask,
        protect: None,
        before_done: None,
    }
}

/// `Some(Generic)` 追加（正向，AC-1 / AC-6）：挂载项数 = 七 + 1；末项名称 /
/// tier / exec；`description` / `parameters` 与 `orchestration::ask::{description,
/// parameters}` **逐字节相等**（同名覆盖的定义单源判据）。
#[test]
fn definitions的ask位generic档追加且定义与ask模块逐字节相等() {
    let mounts = definitions(
        &injected_ask(&EXPECTED_NAMES[..7], Some(AskMode::Generic), None),
        "",
    )
    .expect("ask 位置位合法");

    assert_eq!(mounts.len(), 8, "七内建 + ask_user_question");
    let ask = mounts.last().expect("末项为 ask 工具");
    assert_eq!(
        ask.definition.name, "ask_user_question",
        "工具名取 TOOL_NAME"
    );
    assert_eq!(ask.tier, ToolTier::Protocol, "ask 档位为 Protocol");
    assert_eq!(ask.exec, ToolExec::Ask(AskMode::Generic), "执行体携档位");
    assert_eq!(
        ask.definition.description,
        orchestration::ask::description(),
        "描述取 ask 模块单点（逐字节相等）"
    );
    assert_eq!(
        ask.definition.parameters,
        orchestration::ask::parameters(),
        "参数取 ask 模块单点（逐字节相等）"
    );
}

/// `Some(Flow)` 档位可辨（正向，AC-2）：名称 / 描述 / schema 三项与 `Generic`
/// 形态逐字相同（模型视角零差异），唯一差异是 `exec`。
#[test]
fn definitions的ask位两档位模型视角零差异仅执行体不同() {
    let generic = definitions(&injected_ask(&[], Some(AskMode::Generic), None), "").expect("合法");
    let flow = definitions(&injected_ask(&[], Some(AskMode::Flow), None), "").expect("合法");

    assert_eq!(generic.len(), 1, "空名字清单 + ask 位 = 恰一项");
    assert_eq!(flow.len(), 1);
    assert_eq!(
        generic[0].definition.name, flow[0].definition.name,
        "名称逐字相同"
    );
    assert_eq!(
        generic[0].definition.description, flow[0].definition.description,
        "描述逐字相同"
    );
    assert_eq!(
        generic[0].definition.parameters, flow[0].definition.parameters,
        "schema 逐字相同"
    );
    assert_eq!(generic[0].tier, flow[0].tier, "档位相同");
    assert_eq!(generic[0].exec, ToolExec::Ask(AskMode::Generic));
    assert_eq!(flow[0].exec, ToolExec::Ask(AskMode::Flow));
    assert_ne!(generic[0].exec, flow[0].exec, "唯一差异为执行体");
}

/// 追加序（正向，DD14）：`ask: Some` + `finish: Some(Decision)` → 名单尾两项
/// 依次 `ask_user_question`、`finish_step`（ask 先、finish 保持末位）。
#[test]
fn definitions的ask位追加在finish之前() {
    let mounts = definitions(
        &injected_ask(&[], Some(AskMode::Generic), Some(FinishSpec::Decision)),
        "",
    )
    .expect("两位并存合法");

    assert_eq!(mounts.len(), 2, "空名字清单 + 两位 = 两项");
    let tail: Vec<&str> = mounts
        .iter()
        .map(|mount| mount.definition.name.as_str())
        .collect();
    assert_eq!(
        tail,
        vec!["ask_user_question", "finish_step"],
        "追加序为 ask 先、finish 后（finish 保持末位）"
    );
}

/// 名字清单不收窄 ask（正向）：`tools: Some([六件名])`（explore 面）+ ask 位
/// → ask 仍追加（按位追加的基线工具，不占名字清单、不被清单过滤碰到）。
#[test]
fn definitions的ask位不被名字清单过滤() {
    let explore_names = [
        "read",
        "grep",
        "glob",
        "ls",
        "write",
        "edit",
        "create_explore_note",
    ];
    let mounts = definitions(
        &injected_ask(&explore_names, Some(AskMode::Generic), None),
        "",
    )
    .expect("explore 面 + ask 合法");

    let projected = names(&mounts);
    assert_eq!(projected.len(), explore_names.len() + 1, "清单 + ask 一项");
    assert_eq!(
        projected.last().map(String::as_str),
        Some("ask_user_question")
    );
    assert!(
        !explore_names.contains(&"ask_user_question"),
        "ask 不占名字清单（清单本身不含该名）"
    );
}

/// 四组合独立（异常，AC-3 / AC-4，核心判据）：`(ask, finish)` 四组合 → 名单
/// 投影逐一断言，证两分支无合取判据。
#[test]
fn definitions的ask与finish四组合互相独立() {
    let combinations: [(Option<AskMode>, Option<FinishSpec>, [bool; 2]); 4] = [
        (
            Some(AskMode::Generic),
            Some(FinishSpec::Decision),
            [true, true],
        ),
        (Some(AskMode::Generic), None, [true, false]),
        (None, Some(FinishSpec::Decision), [false, true]),
        (None, None, [false, false]),
    ];
    for (ask, finish, [expect_ask, expect_finish]) in combinations {
        let mounts = definitions(&injected_ask(&[], ask, finish), "").expect("四组合均合法");
        let projected = names(&mounts);
        assert_eq!(
            projected.contains(&"ask_user_question".to_owned()),
            expect_ask,
            "(ask={ask:?}, finish={finish:?}) 的 ask 项在场性"
        );
        assert_eq!(
            projected.contains(&"finish_step".to_owned()),
            expect_finish,
            "(ask={ask:?}, finish={finish:?}) 的 finish 项在场性"
        );
    }
}

/// `ask: None` 零追加（异常，AC-3）：七件名清单 + `ask: None` → 挂载项数恰 7、
/// 名单内零 `ask_user_question`。
#[test]
fn definitions的ask位缺席时零追加() {
    for tools in [
        Some(
            EXPECTED_NAMES[..7]
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>(),
        ),
        None,
    ] {
        let injections = SessionInjections {
            preamble: None,
            tools,
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        };
        let mounts = definitions(&injections, "").expect("合法");
        assert_eq!(mounts.len(), 7, "ask_user_question 不追加到内建七件");
        assert!(
            !names(&mounts).contains(&"ask_user_question".to_owned()),
            "ask = None 时名单零该名（RunStarted.tools 随名单派生）"
        );
    }
}

/// `tools` 三形态 × ask 两位（边界，组合）：`None`（内建七件）/ `Some(vec![])`
/// / `Some(含 archi 名)` 配 `ask: None` / `Some(Generic)` → 七件底座形态零改动；
/// ask 追加与 `tools` 形态无关（唯一依赖 = ask 位）。
#[test]
fn definitions的tools三形态与ask两位组合() {
    let archi_names = ["read", "archi_module", "archi_search", "archi_api"];
    let tool_shapes: [Option<Vec<String>>; 3] = [
        None,
        Some(Vec::new()),
        Some(archi_names.iter().map(|name| (*name).to_owned()).collect()),
    ];
    for tools in &tool_shapes {
        for ask in [None, Some(AskMode::Generic)] {
            let injections = SessionInjections {
                preamble: None,
                tools: tools.clone(),
                finish: None,
                ask,
                protect: None,
                before_done: None,
            };
            let mounts = definitions(&injections, "").expect("组合合法");
            let projected = names(&mounts);
            let expect_ask = ask.is_some();
            assert_eq!(
                projected.contains(&"ask_user_question".to_owned()),
                expect_ask,
                "tools={tools:?} 与 ask={ask:?} 组合下 ask 追加只依赖 ask 位"
            );
            if tools.is_none() {
                assert_eq!(
                    projected.len(),
                    if expect_ask { 8 } else { 7 },
                    "内建七件底座 + ask 一位"
                );
            }
        }
    }
}

/// `prompt` 无关性（边界，参数化 2 形态）：ask 位置位时 `parameters()` 不依赖
/// prompt 文本（`prompt: ""` 与长清单产出逐字节相等）；对照臂 =
/// `finish: Some(EvaluatorChecklist)` 的 schema 随 prompt 变化（证明本行非空转）。
#[test]
fn definitions的ask位参数与prompt无关而对照片随prompt变化() {
    let long_prompt = prompt_of(&["C1", "C2", "C3", "C4", "C5"]);
    let ask_empty = definitions(&injected_ask(&[], Some(AskMode::Generic), None), "")
        .expect("合法")
        .pop()
        .expect("末项")
        .definition
        .parameters;
    let ask_long = definitions(
        &injected_ask(&[], Some(AskMode::Generic), None),
        &long_prompt,
    )
    .expect("合法")
    .pop()
    .expect("末项")
    .definition
    .parameters;
    assert_eq!(ask_empty, ask_long, "ask schema 与 prompt 无关");

    let finish_empty = definitions(
        &injected_ask(&[], None, Some(FinishSpec::EvaluatorChecklist)),
        "",
    )
    .expect("合法")
    .pop()
    .expect("末项")
    .definition
    .parameters;
    let finish_long = definitions(
        &injected_ask(&[], None, Some(FinishSpec::EvaluatorChecklist)),
        &long_prompt,
    )
    .expect("合法")
    .pop()
    .expect("末项")
    .definition
    .parameters;
    assert_ne!(
        finish_empty, finish_long,
        "对照臂：evaluator schema 随 prompt 变化（本行非空转）"
    );
}

/// 五臂可辨（边界，参数化 5 臂）：`ToolExec` 五值两两 `!=`；
/// `Ask(Generic) != Ask(Flow)`（档位参与 `Eq`）。
#[test]
fn tool_exec五臂两两可辨且ask档位参与相等语义() {
    let arms = [
        ToolExec::Pure,
        ToolExec::ExploreNote,
        ToolExec::Archi,
        ToolExec::FinishStep(FinishSpec::Decision),
        ToolExec::Ask(AskMode::Generic),
    ];
    for outer in 0..arms.len() {
        for inner in (outer + 1)..arms.len() {
            assert_ne!(arms[outer], arms[inner], "五臂 {outer} 与 {inner} 两两可辨");
        }
    }
    assert_ne!(
        ToolExec::Ask(AskMode::Generic),
        ToolExec::Ask(AskMode::Flow),
        "档位参与 Eq（执行体可辨）"
    );
    assert_eq!(
        ToolExec::Ask(AskMode::Generic),
        ToolExec::Ask(AskMode::Generic)
    );
}

/// 无合取自证（异常，源码自证，AC-4）：`mount.rs` 代码行内零合取形态；两处
/// `if` 分别只读 `injections.ask` 与 `injections.finish`。
#[test]
fn mount_rs的ask与finish两分支无合取判据() {
    let own = source_of("src/sdk/mount.rs");
    let code_only = own
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("///") || trimmed.starts_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n");

    for forbidden in [
        "ask.is_some() &&",
        "&& injections.ask",
        "&& injections.finish",
    ] {
        assert!(
            !code_only.contains(forbidden),
            "mount.rs 代码行内零合取形态 {forbidden}（两分支独立）"
        );
    }
    assert!(
        code_only.contains("if let Some(mode) = injections.ask"),
        "ask 分支只读 injections.ask"
    );
    assert!(
        code_only.contains("if let Some(spec) = injections.finish"),
        "finish 分支只读 injections.finish"
    );
}

/// 工具名字面量单点（异常，源码自证，AC-4 延伸）：`mount.rs` 全文零
/// `"ask_user_question"` 字面量（经 `orchestration::ask::TOOL_NAME` 引用）；
/// `TOOL_NAMES` 常量内亦不含该名（它不是七件之一）。
#[test]
fn mount_rs零ask工具名字面量且不在静态清单() {
    let own = source_of("src/sdk/mount.rs");
    assert!(
        !own.contains("\"ask_user_question\""),
        "mount.rs 零工具名字面量（经 TOOL_NAME 单点引用）"
    );
    assert!(
        own.contains("orchestration::ask::TOOL_NAME"),
        "工具名经 ask 模块单点引用"
    );
    assert!(
        !TOOL_NAMES.contains(&"ask_user_question"),
        "ask_user_question 不在十九项静态清单（按位追加的基线工具）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`archi_api` 只读工具的档位 / 路由 / 入参 schema
// ---------------------------------------------------------------------------

/// 正向（AC-15 / D14 / AC-1）：`lookup("archi_api")` 命中且 `tier == Read` / `exec == Archi`；
/// 执行体 `ToolExec::Archi` 的成员恰八工具（五只读 + 三写：两模型写 + 一生成物写），分发臂在
/// loop 侧单处。
#[test]
fn archi_api的档位与执行路由() {
    let mount = registry()
        .iter()
        .find(|mount| mount.definition.name == ARCHI_API_TOOL)
        .expect("archi_api 在静态表内");
    assert_eq!(mount.tier, ToolTier::Read, "只读档位");
    assert_eq!(mount.exec, ToolExec::Archi, "执行路由 Archi");
    assert_eq!(ARCHI_API_TOOL, "archi_api", "常量值");

    // 执行路由面：恰八工具走 `ToolExec::Archi`（名字清单即八常量），
    // 分发臂在 loop 侧按执行体路由（零按名分支）
    let archi_mounts: Vec<&str> = registry()
        .iter()
        .filter(|mount| mount.exec == ToolExec::Archi)
        .map(|mount| mount.definition.name.as_str())
        .collect();
    assert_eq!(
        archi_mounts,
        vec![
            ARCHI_MODULE_TOOL,
            ARCHI_SEARCH_TOOL,
            ARCHI_API_TOOL,
            ARCHI_DRIFT_TOOL,
            ARCHI_SCAFFOLD_TOOL,
            ARCHI_ELEMENT_TOOL,
            ARCHI_RELATION_TOOL,
            ARCHI_GENERATE_TOOL,
        ],
        "`ToolExec::Archi` 的成员恰八工具（序即静态表序）"
    );

    let loop_source = source_of("src/sdk/loop.rs");
    assert_eq!(
        loop_source.matches("ToolExec::Archi =>").count(),
        1,
        "分发臂恰一处（零第二份按名分支）"
    );
    assert!(
        loop_source.contains("ctx.execute(&name, &input)"),
        "分发臂按执行体路由（零按工具名 match）"
    );
}

/// 正向（AC-15）：`policy::allows` 对 `Read` 档在 `AgentPermissionMode` 全部三档恒放行
/// （`archi_api` 属 Read 档，故零放行名单变化）。
#[test]
fn archi_api三档恒放行() {
    use agent::AgentPermissionMode;

    use crate::sdk::policy;

    // `AgentPermissionMode` 封闭三值：Default 拒绝写 / 执行，其余两档全放行；Read 三档恒放行
    for mode in [
        AgentPermissionMode::Default,
        AgentPermissionMode::AcceptEdits,
        AgentPermissionMode::BypassPermissions,
    ] {
        assert!(
            policy::allows(mode, ToolTier::Read),
            "{mode:?} 档对 Read 恒放行"
        );
    }
}

/// 正向（AC-7 / AC-9）：`archi_api` 的入参 schema 形态——`action` 为封闭三值
/// （`check` / `bootstrap` / `link`）、`element` / `from` / `to` / `name` 均可选字符串、
/// `required == ["action"]`；描述含 bootstrap 指路（`第一步`）、两类生成物点名
/// （`.i.rs` / `.i.ts`，`INDEX.toml` 零命中）、手写真相（`.schema.json` 不是生成物）与冷启动
/// 口径（`schemaMissing`，零 `enabled` 前置）。
#[test]
fn archi_api入参schema形态() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    let parameters = &definition.parameters;
    assert_eq!(parameters["type"], "object", "对象形态");
    assert_eq!(
        parameters["properties"]["action"]["enum"],
        serde_json::json!(["check", "bootstrap", "link"]),
        "action 为封闭三值"
    );
    for key in ["from", "to", "name"] {
        assert_eq!(
            parameters["properties"][key]["type"], "string",
            "link 形态的参数 `{key}` 为字符串（可选）"
        );
    }
    assert_eq!(
        parameters["properties"]["element"]["type"], "string",
        "element 为字符串（可选）"
    );
    assert_eq!(
        parameters["required"],
        serde_json::json!(["action"]),
        "仅 action 必填"
    );
    for piece in [
        "MUST NOT",
        "手改生成物",
        "重生成",
        "第一步",
        ".schema.json",
        "生成物两类",
        ".i.rs",
        ".i.ts",
        "应生成集为空",
        "schemaMissing",
    ] {
        assert!(
            definition.description.contains(piece),
            "描述含要点 `{piece}`：{}",
            definition.description
        );
    }
}

/// 正向（AC-20 ①）：`archi_api` 的冷启动句——按 `。` 切句后，含 `schemaMissing` 的那一段
/// 同时含「`api = declared`」与「不阻断」（拆成两句即红）；反向断言：描述内零 `enabled`
/// 前置、零「不等于零问题」旧措辞、零 `artifacts.enabled`（判据面同向换面）。
#[test]
fn archi_api冷启动句() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    let description = &definition.description;
    let sentence = description
        .split('。')
        .find(|sentence| sentence.contains("schemaMissing"))
        .unwrap_or_else(|| panic!("描述缺 `schemaMissing` 冷启动句：{description}"));
    assert!(
        sentence.contains("api = declared"),
        "同句点明适用面 `api = declared`：{sentence}"
    );
    assert!(
        sentence.contains("不阻断"),
        "同句点明 `warn` 档不阻断：{sentence}"
    );

    for stale in [
        "enabled",
        "不等于零问题",
        "artifacts.enabled",
        "接口面未启用",
    ] {
        assert!(
            !description.contains(stale),
            "描述零旧口径 `{stale}`（冷启动由 `schemaMissing` 表达）：{description}"
        );
    }
}

/// 正向（AC-9）：首句语义对齐「两轴事实 + 起草与引用」，旧单义括号形态 `（自检）` 零残留。
#[test]
fn archi_api首句自检与草稿() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    assert!(
        definition.description.contains("两轴事实"),
        "首句取两轴口径：{}",
        definition.description
    );
    assert!(
        definition.description.contains("起草与引用"),
        "首句点明起草与引用两件算数：{}",
        definition.description
    );
    assert!(
        !definition.description.contains("（自检）"),
        "旧单义括号形态零残留：{}",
        definition.description
    );
}

/// 边界（AC-7）：落位与尾句——`bootstrap` → `第一步` → `生成物两类` → `schemaMissing`
/// 下标单调，诊断收尾句仍占末位（冷启动句不越位）。
#[test]
fn archi_api描述落位与尾句() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    let description = &definition.description;
    let positions: Vec<usize> = [
        "两轴事实",
        "bootstrap",
        "第一步",
        "生成物两类",
        "schemaMissing",
    ]
    .iter()
    .map(|needle| {
        description
            .find(needle)
            .unwrap_or_else(|| panic!("描述缺 `{needle}`：{description}"))
    })
    .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "下标单调（两轴事实 → bootstrap → 第一步 → 生成物两类 → schemaMissing），实际 {positions:?}"
    );
    assert!(
        description.trim_end().ends_with("（先修模型）"),
        "诊断收尾句仍在末位：{description}"
    );
    let schema_missing = positions[4];
    let closing = description.find("（先修模型）").expect("诊断收尾句在案");
    assert!(
        schema_missing < closing,
        "`schemaMissing` 段落在诊断收尾句之前（不越位）：{description}"
    );
}

/// 边界：工具描述是**产品通用文本**——对 agent 可见的描述面 MUST NOT 携带本仓的
/// 专用命令名（产品对任意 workspace 生效，生成命令归属各自仓库的文档面）。
#[test]
fn 工具描述零项目专用命令() {
    for mount in registry() {
        for piece in ["pnpm", "cargo run", "api:export", "archi-api-gen"] {
            assert!(
                !mount.definition.description.contains(piece),
                "{} 的描述 MUST NOT 含本仓专用命令 `{piece}`：{}",
                mount.definition.name,
                mount.definition.description
            );
        }
    }
}

/// 异常（AC-15 / 回归登记）：未知名 `"archi_write"` / 尾空格 / 空串 → `lookup` 均 `None`
/// （成员校验 fail-closed）；既有十项全 `Some`。
#[test]
fn archi_api非法名与既有查表语义() {
    for miss in ["archi_write", "archi_api ", "", "ARCHI_API"] {
        assert!(lookup(miss).is_none(), "非法名 {miss:?} → None");
    }
    for name in [
        "read",
        "grep",
        "glob",
        "ls",
        "write",
        "edit",
        "bash",
        "create_explore_note",
        "archi_module",
        "archi_search",
        ARCHI_API_TOOL,
    ] {
        assert!(lookup(name).is_some(), "在册名 {name} 应 Some");
    }
}

// ---------------------------------------------------------------------------
// 本变更：两 DB 只读工具的挂载面（定义形状 / tier / 下发面 / 词表同源）
// ---------------------------------------------------------------------------

/// 正向（AC-9 / AC-1）：两 DB 工具在静态表末两位且 `tier == Read`、
/// `exec == ToolExec::Db`；名字常量取线值。
#[test]
fn db两工具在静态表末两位且档位与路由() {
    let tail: Vec<&str> = registry()
        .iter()
        .rev()
        .take(3)
        .map(|mount| mount.definition.name.as_str())
        .collect();
    assert_eq!(
        tail,
        vec![
            crate::sdk::config_propose::PROPOSE_CONFIG_TOOL,
            DB_QUERY_TOOL,
            DB_TABLES_TOOL
        ],
        "末三位为两 DB 工具 + 提案工具（序 = 登记序 db_tables → db_query → propose_config）"
    );
    for name in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .expect("DB 工具在表内");
        assert_eq!(mount.tier, ToolTier::Read, "{name} 为只读档位");
        assert_eq!(mount.exec, ToolExec::Db, "{name} 执行路由 Db");
    }
    assert_eq!(DB_TABLES_TOOL, "db_tables", "常量线值");
    assert_eq!(DB_QUERY_TOOL, "db_query", "常量线值");

    // 分发臂在 loop 侧单处（零按工具名分支）
    let loop_source = source_of("src/sdk/loop.rs");
    assert_eq!(
        loop_source.matches("ToolExec::Db =>").count(),
        1,
        "Db 分发臂恰一处"
    );
    assert!(
        loop_source.contains("专用工具执行上下文未装配"),
        "上下文缺席以 is_error 回灌（与 explore / archi 同文案）"
    );
}

/// 正向（AC-1）：`db_tables` 定义描述覆盖两形态语义 + scope 缺省口径；
/// 参数 shape 为两属性 + `required == []`。
#[test]
fn db_tables定义描述与参数形状() {
    let definition = lookup(DB_TABLES_TOOL).expect("定义在案");
    assert_eq!(definition.name, DB_TABLES_TOOL);
    let parameters = &definition.parameters;
    assert_eq!(parameters["type"], "object", "对象形态");
    assert_eq!(
        parameters["required"],
        serde_json::json!([]),
        "无必填参数（两形态皆可省略 table）"
    );
    assert_eq!(
        parameters["properties"]["scope"]["enum"],
        serde_json::json!(["user", "workspace"]),
        "scope 为两值 enum"
    );
    assert_eq!(
        parameters["properties"]["table"]["type"], "string",
        "table 为字符串"
    );
    for piece in [
        "table",
        "summary",
        "dimension",
        "count",
        "scope",
        "user",
        "workspace",
        "db_query",
        "落库线名",
        "keyFields",
        "任意字段",
    ] {
        assert!(
            definition.description.contains(piece),
            "描述含要点 `{piece}`：{}",
            definition.description
        );
    }
    // scope 缺省口径两处都得写（省略 = 两库全列；描述与参数 schema 同源）
    for text in [
        definition.description.as_str(),
        parameters["properties"]["scope"]["description"]
            .as_str()
            .expect("scope 参数说明为字符串"),
    ] {
        assert!(
            text.contains("缺省"),
            "scope 缺省口径（省略 = 两库全列）不可缺: {text}"
        );
    }
}

/// 正向（AC-4 / AC-6 / AC-7）：`db_query` 定义描述与 `QUERY_OPS` 同源（10 词逐
/// 词）、覆盖 scope / limit 缺省与上限 / 预算实际生效 / 自读警示；参数七属性 +
/// `required == ["table"]`。
#[test]
fn db_query定义描述与参数形状() {
    let definition = lookup(DB_QUERY_TOOL).expect("定义在案");
    assert_eq!(definition.name, DB_QUERY_TOOL);
    let parameters = &definition.parameters;
    assert_eq!(parameters["type"], "object", "对象形态");
    assert_eq!(
        parameters["required"],
        serde_json::json!(["table"]),
        "仅 table 必填"
    );
    for property in [
        "table", "scope", "where", "order", "select", "offset", "limit",
    ] {
        assert!(
            parameters["properties"].get(property).is_some(),
            "参数含 {property}：{parameters}"
        );
    }
    assert_eq!(
        parameters["properties"]["scope"]["enum"],
        serde_json::json!(["user", "workspace"]),
        "scope 为两值 enum"
    );
    assert_eq!(
        parameters["properties"]["where"]["items"]["properties"]["op"]["enum"],
        serde_json::json!(store::QUERY_OPS),
        "op 词表与 `QUERY_OPS` 同一份清单"
    );

    for word in store::QUERY_OPS {
        assert!(
            definition.description.contains(word),
            "描述含 op 词表逐词 `{word}`：{}",
            definition.description
        );
    }
    for piece in [
        "user",
        "workspace",
        "limit 缺省 20",
        "上限 1000",
        "40 KB",
        "实际生效值",
        "db_tables",
        "select",
        "任意字段",
        "offset",
        "session_event",
        "本会话自身转录",
    ] {
        assert!(
            definition.description.contains(piece),
            "描述含要点 `{piece}`：{}",
            definition.description
        );
    }
    // scope 缺省口径（缺省 workspace）——描述与参数 schema 两处都得写
    assert!(
        definition.description.contains("缺省"),
        "描述含 scope 缺省语义：{}",
        definition.description
    );
    let scope_doc = parameters["properties"]["scope"]["description"]
        .as_str()
        .expect("scope 参数说明为字符串");
    assert!(
        scope_doc.contains("缺省 workspace"),
        "scope 参数说明写明缺省 workspace：{scope_doc}"
    );
}

/// 正向（AC-8）：两 DB 工具 `tier = Read` → 三档全放行（无单独放行名单）。
#[test]
fn db两工具三档恒放行() {
    use agent::AgentPermissionMode;

    use crate::sdk::policy;

    for name in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
        let tier = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .expect("DB 工具在表内")
            .tier;
        for mode in [
            AgentPermissionMode::Default,
            AgentPermissionMode::AcceptEdits,
            AgentPermissionMode::BypassPermissions,
        ] {
            assert!(
                policy::allows(mode, tier),
                "{name} 在 {mode:?} 档放行（Read 恒放行）"
            );
        }
    }
}

/// 正向（AC-9）：两 DB 名进清单即下发，序按 registry（清单序不决定下发序）；
/// `tools = None` 仍恰前七项（不含两 DB 名）。
#[test]
fn definitions_db名下发按registry序且tools_none零db名() {
    let mounts = definitions(&injected(&["db_tables", "read"]), "").expect("合法名");
    assert_eq!(
        names(&mounts),
        vec!["read", DB_TABLES_TOOL],
        "清单序不决定下发序（`read` 在前）"
    );
    let reversed = definitions(&injected(&["db_query", "db_tables"]), "").expect("合法名");
    assert_eq!(
        names(&reversed),
        vec![DB_TABLES_TOOL, DB_QUERY_TOOL],
        "两 DB 名同下发时按 registry 序"
    );

    let base = definitions(&SessionInjections::default(), "").expect("缺省注入面合法");
    for name in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
        assert!(
            !names(&base).contains(&name.to_owned()),
            "`tools: None` 不含 {name}（内建七件语义零改动）"
        );
    }
    // 两 DB 名 + finish 位：收口工具仍尾追加（两分支互不依赖）
    let with_finish = definitions(
        &injected_finish(
            &["db_tables", "db_query"],
            Some(agent::FinishSpec::Decision),
        ),
        "## Check List\n",
    )
    .expect("合法名 + 收口位");
    assert_eq!(
        names(&with_finish),
        vec![
            DB_TABLES_TOOL,
            DB_QUERY_TOOL,
            orchestration::finish::TOOL_NAME
        ],
        "收口工具尾追加"
    );
}

/// 异常（AC-11）：未知名仍 `Err` 携非法名，不返回部分清单。
#[test]
fn definitions_db近似名仍err() {
    for miss in ["db_query2", "DB_QUERY", "db tables"] {
        let error = definitions(&injected(&["read", miss]), "").expect_err("未知名应 Err");
        assert!(error.contains(miss), "文案携非法名 {miss:?}: {error}");
    }
}

// ===========================================================================
// `archi_module` 描述的 `doc` 纪律（源码自证：旧关联面词汇零命中）
// ===========================================================================

/// 异常：`mount.rs` 内旧关联面词汇零命中——「关联文档」「四字段条目」「`docNotFound` 警告」
/// 与 `WarningKind` 引用一律退场（`doc` 纪律两半由 `tools_test.rs` 的行为面承载）。
#[test]
fn mount描述零旧关联面词汇() {
    let source = include_str!("mount.rs");
    for stale in [
        "关联文档",
        "四字段条目",
        "docNotFound",
        "WarningKind",
        "docs",
    ] {
        assert!(
            !source.contains(stale),
            "`mount.rs` 内旧关联面词汇零命中：{stale}"
        );
    }
}

/// 正向：`archi_module` / `archi_search` 的描述点名三资产分工——`doc` 单值、
/// `.schema.json` 是接口的唯一凭据（手写真相）、检索语料是两条固定派生规则。
#[test]
fn mount描述含doc纪律两半() {
    let source = include_str!("mount.rs");
    for piece in [
        "单值 doc",
        "入口文档单值 doc",
        "api.schemaPath",
        "手写真相",
        "派生 <叶段>.md 与 <叶段>.schema.json 两条固定规则",
    ] {
        assert!(
            source.contains(piece),
            "`mount.rs` 内三资产分工片段在案：{piece}"
        );
    }
}

/// 边界：三工具的 `enum` 词面零 `docs`（`search` 的 scope 三值单数形态），零
/// `findings` 槽位词进描述。
#[test]
fn mount描述enum词面零旧值() {
    let source = include_str!("mount.rs");
    assert!(
        source.contains("\"elements\", \"doc\", \"all\""),
        "scope 三值单数形态：{source}"
    );
    assert!(!source.contains("\"docs\""), "零旧词 \"docs\"");
}

// ---------------------------------------------------------------------------
// 本变更：`archi_drift` / `archi_scaffold` 定义面与 `archi_module` 描述改述
// ---------------------------------------------------------------------------

/// 正向（AC-20 ①）：`archi_drift` 描述的归属与读数句——四要素：归属面覆盖全部、`
/// unmatchedFiles` 只剩真无主、三桶非空即逐条修、`warn` 档不阻断；反向断言：旧口径
/// 「`gate` 全 `off` 时 `unmatchedFiles`」与「常态不是错误」逐句离场。
#[test]
fn archi_drift归属与读数句() {
    let definition = lookup(ARCHI_DRIFT_TOOL).expect("定义在案");
    assert_eq!(ARCHI_DRIFT_TOOL, "archi_drift", "常量值");
    let description = &definition.description;
    for piece in [
        "归属面覆盖全部",
        "unmatchedFiles 只剩真无主",
        "errors / warnings / apiFindings 非空即逐条修",
        "warn 档不阻断",
    ] {
        assert!(
            description.contains(piece),
            "描述含归属与读数要素 `{piece}`：{description}"
        );
    }
    for stale in [
        "gate 全 off 时 unmatchedFiles",
        "常态不是错误",
        "gate 全 off",
    ] {
        assert!(
            !description.contains(stale),
            "描述零旧口径 `{stale}`（`gate` 不再参与归属匹配）：{description}"
        );
    }
}

/// 保留（AC-20 ①）：`archi_drift` 的三句读数口径逐字保留——「恒全量、零写盘」「`files`
/// 只在排查归属问题时用」「`durationMs` 让重复调用的浪费可见」（改描述面不得顺手删读数）。
#[test]
fn archi_drift保留三句() {
    let description = lookup(ARCHI_DRIFT_TOOL).expect("定义在案").description;
    for piece in [
        "恒全量、零写盘",
        "files 只在排查归属问题时用",
        "durationMs",
        "重复调用的浪费可见",
    ] {
        assert!(
            description.contains(piece),
            "读数口径 `{piece}` 逐字保留：{description}"
        );
    }
}

/// 边界：`archi_drift` 的 `scope` enum 逐值等于 `DRIFT_SCOPES`、`required` 为空数组、
/// 零 `mode` / 零 `root` 参数（恒全量的协议面）。
#[test]
fn archi_drift定义scope词表单点且零多余参数() {
    let definition = lookup(ARCHI_DRIFT_TOOL).expect("定义在案");
    let parameters = &definition.parameters;
    let scope = &parameters["properties"]["scope"];
    let enum_values: Vec<&str> = scope["enum"]
        .as_array()
        .expect("enum 为数组")
        .iter()
        .map(|value| value.as_str().expect("enum 元素为字符串"))
        .collect();
    assert_eq!(
        enum_values,
        crate::sdk::archi_drift_view::DRIFT_SCOPES.to_vec(),
        "enum 与 `DRIFT_SCOPES` 逐值相等（词表单源）"
    );
    assert_eq!(scope["type"], "string");
    assert_eq!(
        parameters["required"],
        serde_json::json!([]),
        "required 为空数组（零必填参数）"
    );
    let keys: Vec<&str> = parameters["properties"]
        .as_object()
        .expect("properties 为对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, vec!["scope"], "零 mode / 零 root 参数（恒全量）");
}

/// 正向：`archi_scaffold` 描述改词典措辞——含「字段词典 / 逐字段一行纪律 / 值域 /
/// 关系五键 / `kind` 省略取 `composite` / 只读零写盘 / 本工具只出模板」；旧标签（字段序枚举 /
/// 内联 `metadata` / `path` 必填提示 / 关系模板）**零命中**（正反两向同批落地，R-4），
/// 写面指路为两个写工具（AC-12a 的 scaffold doc 面）。
#[test]
fn archi_scaffold定义描述要素() {
    let definition = lookup(ARCHI_SCAFFOLD_TOOL).expect("定义在案");
    assert_eq!(ARCHI_SCAFFOLD_TOOL, "archi_scaffold", "常量值");
    let description = &definition.description;
    for piece in [
        "字段词典",
        "逐字段一行纪律",
        "值域",
        "关系五键",
        "kind 省略取 composite",
        "只读零写盘",
        "本工具只出模板",
    ] {
        assert!(
            description.contains(piece),
            "描述含词典要素 `{piece}`：{description}"
        );
    }
    for stale in [
        "字段序",
        "内联 metadata",
        "path 必填提示",
        "关系模板",
        "四值",
    ] {
        assert!(
            !description.contains(stale),
            "描述零旧标签 `{stale}`（去枚举后不再点名）：{description}"
        );
    }
    assert!(
        description.contains("草稿可直接抄改") && description.contains("archi_drift"),
        "行为指引两句保留（去枚举只删字段名清单）：{description}"
    );
}

/// 边界：描述单行散文形态——非空、零换行、零代码围栏、零裸 TOML 行（`[element.`）；
/// `concat!` 三行拼接后仍是单行（工具清单里的可读形态）。
#[test]
fn archi_scaffold描述单行散文形态() {
    let description = lookup(ARCHI_SCAFFOLD_TOOL).expect("定义在案").description;
    assert!(!description.trim().is_empty(), "描述非空");
    assert!(
        !description.contains('\n'),
        "`concat!` 三行拼接后零换行：{description}"
    );
    assert!(!description.contains("```"), "零代码围栏：{description}");
    assert!(
        !description.contains("[element."),
        "零裸 TOML 行（示例 TOML 归草稿正文，不进描述）：{description}"
    );
}

/// 正向：定义面同源——挂载清单内恰一项、`lookup` 与下发路径 `definitions` 的描述逐字相等
///（零「清单里存一份、执行体另写一份」）；参数面属性键集恰 `["kind"]`，且该属性的描述
/// 与其 enum 长度一致（描述与词表不脱耦）。
#[test]
fn archi_scaffold定义单源且零新参数() {
    let mounts: Vec<&ToolMount> = registry()
        .iter()
        .filter(|mount| mount.definition.name == ARCHI_SCAFFOLD_TOOL)
        .collect();
    assert_eq!(mounts.len(), 1, "挂载清单内恰一项");
    let mount = mounts[0];
    assert_eq!(mount.tier, ToolTier::Read, "只读档位（三档恒放行）");

    let by_lookup = lookup(ARCHI_SCAFFOLD_TOOL).expect("`lookup` 单点可取");
    assert_eq!(
        mount.definition.description, by_lookup.description,
        "`lookup` 与挂载清单描述同源"
    );

    let dispatched =
        definitions(&injected_ask(&[ARCHI_SCAFFOLD_TOOL], None, None), "").expect("名字清单合法");
    assert_eq!(dispatched.len(), 1, "下发清单恰一项");
    assert_eq!(
        dispatched[0].definition.description, mount.definition.description,
        "下发路径与挂载清单描述逐字相等（零第二份描述）"
    );
    assert_eq!(
        dispatched[0].definition.parameters, mount.definition.parameters,
        "下发路径与挂载清单参数面同源"
    );

    let properties = mount.definition.parameters["properties"]
        .as_object()
        .expect("properties 为对象");
    let keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["kind"], "零新参数（无 mode / field / root）");
    let kind = &properties["kind"];
    assert!(
        kind["description"]
            .as_str()
            .unwrap_or_default()
            .contains("元素 kind 三值之一（省略取 composite）"),
        "`kind` 的属性描述在场：{}",
        kind["description"]
    );
    assert_eq!(
        kind["enum"].as_array().map(Vec::len),
        Some(archi::dto::ElementKind::ALL.len()),
        "属性描述与实际 enum 长度一致（描述与词表不脱耦）"
    );
    assert_eq!(
        mount.definition.parameters["required"],
        serde_json::json!([]),
        "`required` 为空数组（零必填参数）"
    );
}

/// 盘面快照（repo 相对路径 → 字节）：只读判据的机械面。
fn snapshot_dir(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(reader) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in reader.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
                continue;
            }
            let relative = path
                .strip_prefix(base)
                .expect("相对路径")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, std::fs::read(&path).expect("读文件失败")));
        }
    }
    let mut entries = Vec::new();
    walk(root, root, &mut entries);
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

/// 执行 `archi_scaffold` 并取 `{ draft }` 内的草稿正文：响应是紧凑 JSON，草稿里的
/// `kind = "composite"` 到响应原文已转义成 `kind = \"composite\"`，故必须解 JSON 后断
/// `draft` 字段（对原文 `contains` 恒假）。
async fn scaffold_draft(context: &ArchiContext, input: serde_json::Value) -> String {
    let text = context
        .execute(ARCHI_SCAFFOLD_TOOL, &input)
        .await
        .unwrap_or_else(|error| panic!("{input} 入参应成稿: {error}"));
    let value: serde_json::Value = serde_json::from_str(&text).expect("响应为 JSON 串");
    value["draft"]
        .as_str()
        .expect("响应形状为 { draft: <TOML> }")
        .to_owned()
}

/// 组合：描述与执行行为同源——省略 `kind` 回 `composite`、显式 `kind = "module"` 回 `module`
///（省略态若回别的值，描述句 `kind 省略取 composite` 即与执行体错位）；调用前后盘面字节快照
/// 相同（只读零写盘，写面仍走 `write` / `edit`）。
#[tokio::test]
async fn archi_scaffold描述与执行体同源() {
    let dir = tempfile::Builder::new()
        .prefix("sdk-mount-scaffold-behavior-")
        .tempdir()
        .expect("创建合成目录失败");
    std::fs::write(dir.path().join("seed.txt"), "seed\n").expect("写种子文件失败");
    let before = snapshot_dir(dir.path());

    let context = ArchiContext::new(dir.path().to_path_buf());
    for (input, expected) in [
        (serde_json::json!({}), archi::dto::ElementKind::Composite),
        (
            serde_json::json!({ "kind": "module" }),
            archi::dto::ElementKind::Module,
        ),
    ] {
        let draft = scaffold_draft(&context, input.clone()).await;
        assert!(
            draft.contains(&format!("kind = \"{}\"", expected.as_str())),
            "{} 入参回 {} 实值行：{draft}",
            input,
            expected.as_str()
        );
    }

    assert_eq!(before, snapshot_dir(dir.path()), "只读草稿零写盘");
}

// ---------------------------------------------------------------------------
// 本变更：`propose_config` 挂载面（定义单源 / tier 与执行体 / 源码结构锚）
// ---------------------------------------------------------------------------

/// 正向：末项 `tier == Read` / `exec == ToolExec::Config`，定义与执行体模块
/// 同源（名字在挂载清单、描述在执行体模块的两处分叉由本断言堵住）。
#[test]
fn 提案工具在末项且档位与路由与定义同源() {
    let mount = registry()
        .iter()
        .find(|mount| mount.definition.name == crate::sdk::config_propose::PROPOSE_CONFIG_TOOL)
        .expect("提案工具在表内");
    assert_eq!(mount.tier, ToolTier::Read, "只读档位（三档恒放行）");
    assert_eq!(mount.exec, ToolExec::Config, "执行路由 Config");
    let expected = crate::sdk::config_propose::definition();
    assert_eq!(mount.definition.name, expected.name, "定义名同源");
    assert_eq!(
        mount.definition.parameters, expected.parameters,
        "参数面同源（定义单源在 config_propose）"
    );
    assert_eq!(
        mount.definition.description, expected.description,
        "描述同源（无「名字在清单、描述在执行体」分叉）"
    );
}

/// 边界：源码结构锚——`Vec::with_capacity(19)` 恰一处、两段 doc 的「十九项」在场。
#[test]
fn 提案工具挂载面的源码结构锚() {
    let source = source_of("src/sdk/mount.rs");
    assert_eq!(
        source.matches("Vec::with_capacity(19)").count(),
        1,
        "构造容量随末项随动（恰一处）"
    );
    assert_eq!(
        source.matches("with_capacity(18)").count(),
        0,
        "旧容量字面零命中"
    );
    assert_eq!(
        source.matches("十九项静态挂载清单").count(),
        1,
        "registry 段 doc 的「十九项静态挂载清单」在场"
    );
    assert_eq!(
        source.matches("十九个字面构造项按序").count(),
        1,
        "build_registry 段 doc 的项数随动（十九个字面构造项）"
    );
    assert_eq!(
        source.matches("十八项").count(),
        0,
        "旧项数措辞「十八项」零命中"
    );
    assert_eq!(
        source.matches("PROPOSE_CONFIG_TOOL").count(),
        1,
        "再导出恰一处（常数本体驻执行体模块）"
    );
}

/// 边界：`registry()` 两次调用字符串序相同（`OnceLock` 单次构建，构造函数零随机序）。
#[test]
fn registry两次调用名字序相同() {
    let first = names(registry());
    let second = names(registry());
    assert_eq!(first, second, "同一份静态表（OnceLock 单次构建）");
    assert!(
        std::ptr::eq(registry(), registry()),
        "两次调用返回同一份切片内存"
    );
}

/// 正向：`definitions(tools: Some(六名))` → 恰 6 项，序与清单序一致、逐项路由对位。
#[test]
fn 提案工具在六名注入面下按清单序下发() {
    let injections = SessionInjections {
        preamble: None,
        tools: Some(
            [
                "read",
                "grep",
                "glob",
                "ls",
                "bash",
                crate::sdk::config_propose::PROPOSE_CONFIG_TOOL,
            ]
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
        ),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    let mounts = definitions(&injections, "").expect("config 六名装配应成功");
    assert_eq!(names(&mounts).len(), 6, "恰六项");
    let names = names(&mounts);
    assert_eq!(
        names,
        vec!["read", "grep", "glob", "ls", "bash", "propose_config"],
        "序与挂载清单序一致（read → grep → glob → ls → bash → propose_config）"
    );
    let last = mounts.last().expect("末项在场");
    assert_eq!(last.tier, ToolTier::Read);
    assert_eq!(last.exec, ToolExec::Config);
    for mount in &mounts[..5] {
        assert_eq!(
            mount.exec,
            ToolExec::Pure,
            "{} 走纯函数执行体",
            mount.definition.name
        );
    }
}

/// 边界：`tools: None` 仍只取前七内建（`propose_config` 不进 `tools: None` 语义）；
/// `ask = Generic` 末尾追加 ask 工具、`finish = None` 不追加 `finish_step`。
#[test]
fn 提案工具不进tools_none语义且ask位独立追加() {
    let injections = SessionInjections {
        preamble: None,
        tools: None,
        finish: None,
        ask: Some(AskMode::Generic),
        protect: None,
        before_done: None,
    };
    let mounts = definitions(&injections, "").expect("内建名单装配应成功");
    let mut expected: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    expected.push("ask_user_question".to_owned());
    assert_eq!(names(&mounts), expected, "七内建 + ask 工具（末位）");
    assert!(
        !names(&mounts).iter().any(|name| name == "propose_config"),
        "`tools: None` 语义载体仍是七内建（提案工具不入）"
    );
    assert!(
        !names(&mounts).iter().any(|name| name == "finish_step"),
        "finish = None → 不追加收口工具"
    );
}

/// 正向：`lookup(\"propose_config\")` 命中且定义名逐字相同。
#[test]
fn lookup命中提案工具名() {
    let definition =
        lookup(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL).expect("在册名应 Some");
    assert_eq!(
        definition.name,
        crate::sdk::config_propose::PROPOSE_CONFIG_TOOL
    );
    assert_eq!(
        definition.parameters,
        crate::sdk::config_propose::definition().parameters
    );
}

/// 异常（矩阵 4 形态）：近似名全 `None`（精确名判据，非前缀 / 大小写 / 空白嗅探）。
#[test]
fn lookup提案工具近似名全none() {
    for name in [
        "propose-config",
        "ProposeConfig",
        "propose_config ",
        " propose_config",
        "propose_configx",
    ] {
        assert!(
            lookup(name).is_none(),
            "近似名 {name:?} 必须 miss（精确名判据）"
        );
    }
}

/// 边界：`archi_scaffold` 的 `kind` enum 与 `ElementKind::ALL.map(as_str)` 逐值相等
/// （长度 4、序一致，零第二份字面量）。
#[test]
fn archi_scaffold定义kind词表派生() {
    let definition = lookup(ARCHI_SCAFFOLD_TOOL).expect("定义在案");
    let enum_values: Vec<&str> = definition.parameters["properties"]["kind"]["enum"]
        .as_array()
        .expect("enum 为数组")
        .iter()
        .map(|value| value.as_str().expect("enum 元素为字符串"))
        .collect();
    let expected = archi::dto::ElementKind::ALL
        .map(archi::dto::ElementKind::as_str)
        .to_vec();
    assert_eq!(enum_values, expected, "kind enum 由词表派生");
    assert_eq!(enum_values.len(), 3, "三值封闭（`domain` 退役）");
    assert_eq!(
        definition.parameters["required"],
        serde_json::json!([]),
        "kind 可选（省略取 composite）"
    );
}

/// 正向（表驱动）：`archi_module` 描述改述后的三句 + 第四句——`hasPath` 判缺 `path`、
/// 入口三态随响应给出（`resolvedEntry` 的 `path` / `absence` / `problem` 三分）、新元素字段
/// 形态用 `archi_scaffold`，以及三条路径各自独立出线的指路。
#[test]
fn archi_module描述补三句指路() {
    let definition = lookup(ARCHI_MODULE_TOOL).expect("定义在案");
    let description = &definition.description;
    for piece in [
        "hasPath",
        "resolvedEntry",
        "archi_scaffold",
        "schemaPath",
        "generatedPath",
        "contractPath",
        "三条路径各自独立出线",
    ] {
        assert!(
            description.contains(piece),
            "描述含新指路 `{piece}`：{description}"
        );
    }
    let sentence = description
        .split('。')
        .find(|sentence| sentence.contains("resolvedEntry"))
        .unwrap_or_else(|| panic!("描述缺 `resolvedEntry` 句：{description}"));
    for needle in ["入口三态", "path 有值", "undeclared", "disabled", "problem"] {
        assert!(
            sentence.contains(needle),
            "`resolvedEntry` 句含 `{needle}`：{sentence}"
        );
    }
    assert!(
        !sentence.contains("via") && !sentence.contains("约定默认"),
        "旧字段名 / 旧入口候选口径零命中：{sentence}"
    );
}

/// 正向（AC-8）：`archi_module` 描述的 `categories` 句——接口资产段点名 `categories`
/// 形状分布并说明其与键名摘要同源（一次 `$defs` 遍历）；两块资产段的三段 `present` 独立句
/// 仍在同段。
#[test]
fn archi_module描述categories句() {
    let definition = lookup(ARCHI_MODULE_TOOL).expect("定义在案");
    let description = &definition.description;
    let sentence = description
        .split('。')
        .find(|sentence| sentence.contains("categories"))
        .unwrap_or_else(|| panic!("描述缺 `categories` 句：{description}"));
    for needle in ["categories", "形状分布", "接口"] {
        assert!(
            sentence.contains(needle),
            "`categories` 句含 `{needle}`：{sentence}"
        );
    }
    assert!(
        sentence.contains("三段各自 present"),
        "三段资产各自独立句仍在同一段：{sentence}"
    );
    assert!(
        description.contains("资产") || description.contains("assets"),
        "资产段在案：{description}"
    );
}

/// 边界（AC-6）：第四句落位——`archi_scaffold` 一句之后、诊断收尾句之前（放段首或段尾
/// 即红）。
#[test]
fn archi_module描述第四句落位() {
    let definition = lookup(ARCHI_MODULE_TOOL).expect("定义在案");
    let description = &definition.description;
    let scaffold = description
        .find("archi_scaffold")
        .unwrap_or_else(|| panic!("描述缺 archi_scaffold：{description}"));
    let schema = description
        .find("schemaPath")
        .unwrap_or_else(|| panic!("描述缺 schemaPath：{description}"));
    let tail = description
        .find("模型写坏时")
        .unwrap_or_else(|| panic!("描述缺诊断收尾句：{description}"));
    assert!(schema > 0, "`schemaPath` 不在段首：{schema}");
    assert!(
        scaffold < schema,
        "第四句在 `archi_scaffold` 一句之后：{scaffold} vs {schema}"
    );
    assert!(schema < tail, "第四句在诊断收尾句之前：{schema} vs {tail}");
}

/// 边界：`archi_module` 描述删除字段形态教学——零代码围栏、零 `entry` 三档表；
/// `modelFile` + `modelLine` 可直接 `edit` 的句子保留。
#[test]
fn archi_module描述零字段形态教学() {
    let definition = lookup(ARCHI_MODULE_TOOL).expect("定义在案");
    let description = &definition.description;
    assert!(
        !description.contains("```"),
        "零代码围栏（示例 TOML 归 archi_scaffold）：{description}"
    );
    assert!(
        !description.contains("entry 三档") && !description.contains("三档"),
        "零 entry 三档表：{description}"
    );
    assert!(
        description.contains("modelFile") && description.contains("modelLine"),
        "声明位置可直接 edit 的句子保留：{description}"
    );
    assert!(description.contains("edit"), "edit 指路在场");
}

/// 边界：`injected_finish` 夹具的 `SessionInjections` 含 `protect: None`（第五位机械
/// 闭合，编译期 + 断言双守）。
#[test]
fn 夹具injected_finish第五位protect为none() {
    let injections = injected_finish(&["read"], Some(agent::FinishSpec::EvaluatorChecklist));
    assert!(
        injections.protect.is_none(),
        "夹具不引入会话规则（第五位显式 None）"
    );
}

/// 异常：清单含未知名 → `Err` 文案前缀逐字不变（末项不改变该判据）。
#[test]
fn 清单含未知名err文案前缀不变() {
    let injections = SessionInjections {
        preamble: None,
        tools: Some(vec!["propose_config".to_owned(), "config_write".to_owned()]),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    let error = definitions(&injections, "").expect_err("未知名必须 Err");
    assert!(
        error.starts_with("注入面非法工具名"),
        "文案前缀逐字不变，实际 {error}"
    );
    assert!(error.contains("config_write"), "文案携非法名，实际 {error}");
}

/// 边界：`TOOL_NAMES` 仍七件且逐字不变（`tools: None` 面契约零位移）。
#[test]
fn 内建七名逐字不变() {
    assert_eq!(
        TOOL_NAMES.to_vec(),
        vec!["read", "grep", "glob", "ls", "write", "edit", "bash"]
    );
    assert_eq!(builtin(), TOOL_NAMES.as_slice());
    assert_eq!(builtin().len(), 7, "内建封闭七件");
}

// ---------------------------------------------------------------------------
// 本变更：两写工具（`archi_element` / `archi_relation`）的档位、schema 与描述面
// ---------------------------------------------------------------------------

/// 正向（矩阵 2 名）：两写工具命中且 `tier == Write` / `exec == Archi`；下发面按清单序
/// 出两份定义（两写工具的档位与执行路由与只读面可辨）。
#[test]
fn 两写工具写档archi执行体() {
    for name in [ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL] {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .unwrap_or_else(|| panic!("{name} 应在挂载清单内"));
        assert_eq!(
            mount.tier,
            ToolTier::Write,
            "{name} 为写档（default 档拒绝）"
        );
        assert_eq!(mount.exec, ToolExec::Archi, "{name} 走 archi 执行体");
    }
    assert_eq!(ARCHI_ELEMENT_TOOL, "archi_element", "常量值单点");
    assert_eq!(ARCHI_RELATION_TOOL, "archi_relation", "常量值单点");

    let dispatched = definitions(
        &injected_ask(
            &[ARCHI_MODULE_TOOL, ARCHI_RELATION_TOOL, ARCHI_ELEMENT_TOOL],
            None,
            None,
        ),
        "",
    )
    .expect("名字清单合法");
    assert_eq!(
        names(&dispatched),
        vec![
            ARCHI_MODULE_TOOL.to_owned(),
            ARCHI_ELEMENT_TOOL.to_owned(),
            ARCHI_RELATION_TOOL.to_owned(),
        ],
        "下发序随静态清单序（写入参序不生效）"
    );
}

/// 正向（穷举）：两份定义 schema 的 `maxLength` / `maxItems` / `maxProperties` 逐字段
/// 等于 `WRITE_LIMITS`（13 项上限）；`enum` 逐字段等于四份封闭词表的 `as_str` 序。
#[test]
fn schema上限与enum全由常量派生() {
    let element = lookup(ARCHI_ELEMENT_TOOL)
        .expect("元素写在案")
        .parameters
        .clone();
    let relation = lookup(ARCHI_RELATION_TOOL)
        .expect("关系写在案")
        .parameters
        .clone();
    let element_properties = &element["properties"];
    let relation_properties = &relation["properties"];

    // 上限 13 项：元素面 9 + 关系面 4（`relation_apis` / `relation_api` / `relation_types` / `text` 两面共值）。
    assert_eq!(element_properties["element"]["maxLength"], WRITE_LIMITS.fqn);
    assert_eq!(
        element_properties["path"]["maxItems"],
        WRITE_LIMITS.path_items
    );
    assert_eq!(
        element_properties["path"]["items"]["maxLength"],
        WRITE_LIMITS.path_item
    );
    assert_eq!(
        element_properties["metadata"]["maxProperties"],
        WRITE_LIMITS.metadata_items
    );
    assert_eq!(
        element_properties["metadata"]["additionalProperties"]["maxLength"],
        WRITE_LIMITS.metadata_value
    );
    assert_eq!(
        element_properties["relations"]["maxItems"],
        WRITE_LIMITS.relations
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["apis"]["maxItems"],
        WRITE_LIMITS.relation_apis
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["apis"]["items"]["maxLength"],
        WRITE_LIMITS.relation_api
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["desc"]["maxLength"],
        WRITE_LIMITS.text
    );
    assert_eq!(
        element_properties["summary"]["maxLength"],
        WRITE_LIMITS.text
    );
    assert_eq!(
        element_properties["entry"]["maxLength"],
        WRITE_LIMITS.pointer
    );
    assert_eq!(element_properties["doc"]["maxLength"], WRITE_LIMITS.pointer);
    assert_eq!(element_properties["file"]["maxLength"], WRITE_LIMITS.file);
    assert_eq!(relation_properties["from"]["maxLength"], WRITE_LIMITS.fqn);
    assert_eq!(relation_properties["to"]["maxLength"], WRITE_LIMITS.fqn);
    assert_eq!(relation_properties["desc"]["maxLength"], WRITE_LIMITS.text);
    assert_eq!(
        relation_properties["apis"]["maxItems"],
        WRITE_LIMITS.relation_apis
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["types"]["maxItems"],
        WRITE_LIMITS.relation_types
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["types"]["items"]["maxLength"],
        WRITE_LIMITS.relation_api
    );
    assert_eq!(
        relation_properties["types"]["maxItems"],
        WRITE_LIMITS.relation_types
    );
    assert_eq!(
        relation_properties["types"]["items"]["maxLength"],
        WRITE_LIMITS.relation_api
    );

    // enum 四面：`action`（两处）/ `kind` / `gate` / `api` 逐值等于 `as_str` 序。
    let expected = |values: Vec<&'static str>| serde_json::json!(values);
    let actions = || {
        expected(
            archi::edit::WriteAction::ALL
                .iter()
                .map(|action| action.as_str())
                .collect(),
        )
    };
    for properties in [element_properties, relation_properties] {
        assert_eq!(
            properties["action"]["enum"],
            actions(),
            "action 二值词表全由 WriteAction::ALL 派生"
        );
    }
    assert_eq!(
        element_properties["kind"]["enum"],
        expected(ElementKind::ALL.iter().map(|kind| kind.as_str()).collect()),
        "kind 四值"
    );
    assert_eq!(
        element_properties["gate"]["enum"],
        expected(GateTier::ALL.iter().map(|tier| tier.as_str()).collect()),
        "gate 三值"
    );
    assert_eq!(
        element_properties["api"]["enum"],
        expected(
            ApiStatus::ALL
                .iter()
                .map(|status| status.as_str())
                .collect()
        ),
        "api 二值"
    );
    assert_eq!(
        element_properties["relations"]["items"]["properties"]["action"]["enum"],
        actions(),
        "内联边 action 与顶层共用一份词表"
    );
}

/// 边界：数字单点——十三个限额数字各只在 `WRITE_LIMITS` 构造处出现；schema 的限位键
/// 零裸数字（全由 `WRITE_LIMITS.<字段>` 引用）。
#[test]
fn 限额数字单点() {
    let source = source_of("src/sdk/mount.rs");
    assert_eq!(
        source
            .matches("pub(crate) const WRITE_LIMITS: WriteLimits = WriteLimits {")
            .count(),
        1,
        "上限常量声明恰一处"
    );
    for (field, value) in [
        ("fqn", 256usize),
        ("path_items", 32),
        ("path_item", 1024),
        ("metadata_items", 32),
        ("metadata_key", 64),
        ("metadata_value", 512),
        ("relations", 64),
        ("relation_apis", 32),
        ("relation_api", 128),
        ("relation_types", 32),
        ("text", 512),
        ("pointer", 1024),
        ("file", 256),
    ] {
        assert_eq!(
            source.matches(&format!("    {field}: {value},")).count(),
            1,
            "`{field}` 的数字只在常量构造处出现一次"
        );
        assert!(
            source.contains(&format!("WRITE_LIMITS.{field}")),
            "`{field}` 经常量引用（schema 面不写第二份数字）"
        );
    }
    for bare in ["\"maxLength\": ", "\"maxItems\": ", "\"maxProperties\": "] {
        for line in source.lines() {
            if let Some(rest) = line.trim().strip_prefix(bare) {
                assert!(
                    rest.starts_with("WRITE_LIMITS."),
                    "限位键取值必须是常量引用：{line}"
                );
            }
        }
    }
}

/// 边界（矩阵 2 份定义）：描述面零字段形态教学（不写 `kind = ` / `[[relation]]` /
/// `path = [` / `metadata = {` 一类示例），四事齐备（原子写坏文本不可产出 / `expect`
/// ↔ `hash` 闭环 / `cascade` 只同一模型文件内 / 写入归一到规范序 + `reordered`）。
#[test]
fn 描述不复述字段形态长表() {
    for name in [ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL] {
        let description = lookup(name).expect("定义在案").description.clone();
        for stale in ["kind = ", "[[relation]]", "path = [", "metadata = {"] {
            assert!(
                !description.contains(stale),
                "{name} 描述零形态示例 `{stale}`：{description}"
            );
        }
        for piece in ["坏文本不可产出", "expect", "hash"] {
            assert!(
                description.contains(piece),
                "{name} 描述含 `{piece}`：{description}"
            );
        }
        for piece in ["归一到规范序", "reordered"] {
            assert!(
                description.contains(piece),
                "{name} 描述含第四件事 `{piece}`：{description}"
            );
        }
        for algorithm in ["DFS", "position", "ArrayOfTables"] {
            assert!(
                !description.contains(algorithm),
                "{name} 描述不教算法（零 `{algorithm}`）：{description}"
            );
        }
    }
    assert!(
        lookup(ARCHI_ELEMENT_TOOL)
            .expect("定义在案")
            .description
            .contains("同一模型文件内"),
        "元素写描述写明 cascade 射程"
    );
}

/// 异常：`archi_scaffold` 常量 doc 由旧立场句改写为「模型写面是两个写工具，本工具只出
/// 模板」，三段旧立场句在 `mount.rs` 零命中。
#[test]
fn scaffold文档句改写() {
    let source = source_of("src/sdk/mount.rs");
    for stale in stale_stances() {
        assert!(
            !source.contains(stale.as_str()),
            "mount.rs 零旧立场句 `{stale}`"
        );
    }
    assert!(
        !source.contains("不在专用写工具之列"),
        "mount.rs 零 scaffold 旧措辞"
    );
    assert!(
        source.contains("模型写面是两个写工具"),
        "scaffold doc 改写为「模型写面是两个写工具」"
    );
    assert!(
        source.contains("本工具只出模板"),
        "scaffold doc 点明「本工具只出模板」"
    );
}

/// 正向（AC-2 / AC-9）：`archi_element` 参数面三处措辞——`kind` 三值（enum 与
/// `ElementKind::ALL` 同序）、`entry` 三态（省略 = 不动 / `null` = 清键 / 值 = 设值，含
/// `"none"`）与落位约束（`MUST 落在 path 覆盖范围内`）、`path` 覆盖范围语义（不承载入口
/// 推导、`composite` 选填）；定义面与参数面 `domain` 零命中。
#[test]
fn archi_element参数面三值三态与覆盖范围() {
    let definition = lookup(ARCHI_ELEMENT_TOOL).expect("定义在案");
    let properties = &definition.parameters["properties"];

    let kinds: Vec<&str> = properties["kind"]["enum"]
        .as_array()
        .expect("`kind` enum 为数组")
        .iter()
        .map(|value| value.as_str().expect("enum 元素为字符串"))
        .collect();
    assert_eq!(
        kinds,
        ElementKind::ALL
            .iter()
            .map(|kind| kind.as_str())
            .collect::<Vec<_>>(),
        "`kind` 词表由 `ElementKind::ALL` 派生且同序"
    );
    assert_eq!(kinds.len(), 3, "三值封闭（`domain` 退役）");

    let entry = properties["entry"]["description"]
        .as_str()
        .expect("`entry` 描述为字符串");
    for needle in [
        "三态",
        "省略 = 不动",
        "null = 清键",
        "repo 相对 POSIX",
        "\"none\"",
        "MUST 落在 path 覆盖范围内",
    ] {
        assert!(
            entry.contains(needle),
            "`entry` 参数描述含 `{needle}`：{entry}"
        );
    }

    let path = properties["path"]["description"]
        .as_str()
        .expect("`path` 描述为字符串");
    for needle in ["覆盖范围", "不承载入口推导", "composite 选填"] {
        assert!(
            path.contains(needle),
            "`path` 参数描述含 `{needle}`：{path}"
        );
    }

    assert!(
        !definition.description.contains("domain"),
        "定义描述零旧四值 `domain`：{}",
        definition.description
    );
    assert!(
        !serde_json::to_string(&definition.parameters)
            .expect("参数面可序列化")
            .contains("domain"),
        "参数面零旧四值 `domain`"
    );
}

/// 边界（矩阵 2 形态）：未知名查空（`archi_elementx` / 空串）且十九项名字零重复登记。
#[test]
fn 未知名查空且零重复() {
    for unknown in ["archi_elementx", "", "archi_relation ", "Archi_Element"] {
        assert!(lookup(unknown).is_none(), "未知名 {unknown:?} 不在清单内");
    }
    let all = names(registry());
    let mut unique = all.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), all.len(), "十九项零重复登记：{all:?}");
}

/// 正向（AC-6 / C12）：`archi_module` 描述面的三资产三句在场——① 三份资产一次给全且三段
/// `present` 各自独立（缺一份不影响另两份）；② 接口文件是**唯一凭据**、键名即定义、不必
/// 整读；③ 文档无结构 ⇒ 正文 `MUST 用 read 整读`、`MUST NOT` 用 `grep` / `offset` 拼凑。
#[test]
fn 描述随三资产改写() {
    let definition = lookup(ARCHI_MODULE_TOOL).expect("定义在案");
    let description = &definition.description;

    assert!(
        description.contains("三份资产") && description.contains("三段各自 present"),
        "三份资产一次给全且 present 各自独立：{description}"
    );
    assert!(
        description.contains("缺一份不影响另两份"),
        "present 互不牵连的判读在描述面：{description}"
    );
    assert!(
        description.contains("唯一凭据") && description.contains("不必整读"),
        "接口是唯一凭据且不必整读：{description}"
    );
    assert!(
        description.contains("用 read 整读")
            && description.contains("MUST NOT 用 grep / offset 拼凑"),
        "文档正文整读纪律（禁分段拼凑）：{description}"
    );
}

// ---------------------------------------------------------------------------
// 本变更：两写工具描述面的第四件事（写入归一到规范序 + `reordered` 回报）
// ---------------------------------------------------------------------------

/// 两写工具的描述面文本（`registry()` 的真实定义，零替身）。
fn write_descriptions() -> [String; 2] {
    [ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL].map(|name| {
        lookup(name)
            .unwrap_or_else(|| panic!("{name} 定义在案"))
            .description
            .clone()
    })
}

/// 正向（AC-11 / C5）：两写工具 `description` 各含第四件事的三句要点——写入归一到规范
/// 序（元素面子树连续 + 关系组连续 / 关系面同一 `from` 组连续）、手改拆开的会在下一次
/// 工具写时被合回、搬迁块经响应 `reordered` 报出（`moved` 真值、`blocks` 有界）；既有三
/// 条要点（坏文本不可产出 / `expect` ↔ `hash` / `cascade` 射程）逐字保留。
#[test]
fn 描述面第四件事三句齐备() {
    let [element, relation] = write_descriptions();
    for description in [&element, &relation] {
        for piece in [
            "归一到规范序",
            "下一次工具写时被",
            "reordered",
            "moved 为块数真值",
            "blocks 至多 8 项",
        ] {
            assert!(
                description.contains(piece),
                "描述含第四件事 `{piece}`：{description}"
            );
        }
        for legacy in ["坏文本不可产出", "expect", "hash"] {
            assert!(
                description.contains(legacy),
                "既有要点 `{legacy}` 未丢：{description}"
            );
        }
        assert_eq!(
            description.matches("reordered").count(),
            1,
            "第四件事一句话（不拆多句）：{description}"
        );
    }

    assert!(
        element.contains("子树连续") && element.contains("关系组连续"),
        "元素面口径写明两条不变量：{element}"
    );
    assert!(
        element.contains("同一模型文件内"),
        "元素面 `cascade` 射程句未丢：{element}"
    );
    assert!(
        relation.contains("同一 from 的关系条目连续"),
        "关系面口径写同一 `from` 组连续：{relation}"
    );
}

/// 边界（C5 / Q-4）：两 `description` 零实现词与零字段形态示例——不教算法、不举字段形态。
#[test]
fn 描述面零实现词与零形态示例() {
    for (name, description) in [ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL]
        .into_iter()
        .zip(write_descriptions())
    {
        for algorithm in [
            "DFS",
            "position",
            "ArrayOfTables",
            "LCS",
            "truncate",
            "最长公共子序列",
            "排序算法",
        ] {
            assert!(
                !description.contains(algorithm),
                "{name} 描述零实现词 `{algorithm}`：{description}"
            );
        }
        for example in ["kind = ", "[[relation]]", "path = [", "metadata = {"] {
            assert!(
                !description.contains(example),
                "{name} 描述零形态示例 `{example}`：{description}"
            );
        }
    }
}

/// 边界（AC-11 / C5）：函数 doc 随动——`archi_element_definition` 的「只答三件事」改
/// 「四件事」、`archi_relation_definition` 的「同四件事」，与描述面同批对齐（不得只改
/// 一处）。
#[test]
fn 函数doc随动四件事() {
    let source = source_of("src/sdk/mount.rs");
    assert_eq!(
        source.matches("描述面只答四件事").count(),
        1,
        "元素定义 doc 说四件事"
    );
    assert_eq!(
        source.matches("同四件事").count(),
        1,
        "关系定义 doc 说同四件事"
    );
    for stale in ["只答三件事", "同三件事", "三件事（形态归"] {
        assert!(!source.contains(stale), "旧 doc 句零命中 `{stale}`");
    }
    assert!(
        source.contains("写入把目标文件归一"),
        "元素 doc 的第四件事句在案"
    );
    assert!(
        source.contains("同 `from` 组连续"),
        "关系 doc 的第四件事句在案"
    );
}

/// 异常（AC-11 旧句判据）：`mount.rs` 内「重排文件」零命中（只在禁令句允许；实现在
/// `edit/layout` 侧，挂载面 MUST NOT 持旧措辞），两 `description` 也零「重排」。
#[test]
fn 旧句零正面表述() {
    let source = source_of("src/sdk/mount.rs");
    assert!(
        !source.contains("重排文件"),
        "mount.rs 内零「重排文件」（旧句零残留）"
    );
    for description in write_descriptions() {
        assert!(
            !description.contains("重排"),
            "描述面零「重排」措辞：{description}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：`archi_generate` 挂载面（档位 / 执行体 / 定义 / 连续成组与插入位）
// ---------------------------------------------------------------------------

/// `archi_generate` 的挂载项（静态表真值，零替身）。
fn generate_mount() -> &'static ToolMount {
    registry()
        .iter()
        .find(|mount| mount.definition.name == ARCHI_GENERATE_TOOL)
        .unwrap_or_else(|| panic!("{ARCHI_GENERATE_TOOL} 应在挂载清单内"))
}

/// 生成物写工具在清单内的下标（插入位与连续性的判据锚）。
fn generate_index() -> usize {
    registry()
        .iter()
        .position(|mount| mount.definition.name == ARCHI_GENERATE_TOOL)
        .expect("生成物写工具在表内")
}

/// 正向：该挂载项 `tier == ToolTier::Write`、`exec == ToolExec::Archi`——与 `write` /
/// `edit` / 两模型写同档（写档的准入读数由 policy 单点给出：`default` 拒、其余两档放行）。
#[test]
fn 生成物写工具写档且archi执行体() {
    let mount = generate_mount();
    assert_eq!(ARCHI_GENERATE_TOOL, "archi_generate", "常量值单点");
    assert_eq!(mount.tier, ToolTier::Write, "生成物写属写档");
    assert_eq!(mount.exec, ToolExec::Archi, "走 archi 执行体");

    use agent::AgentPermissionMode;

    use crate::sdk::policy;

    let readings = [
        AgentPermissionMode::Default,
        AgentPermissionMode::AcceptEdits,
        AgentPermissionMode::BypassPermissions,
    ]
    .map(|mode| policy::allows(mode, mount.tier));
    assert_eq!(readings, [false, true, true], "写档三档读数（default 拒）");

    for name in ["write", "edit", ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL] {
        let peer = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .unwrap_or_else(|| panic!("{name} 在表内"));
        assert_eq!(peer.tier, mount.tier, "{name} 与生成物写同档");
    }
}

/// 边界：五 archi 只读项档位逐字不变（全 `Read`）、两模型写仍 `Write`；`ToolExec::Archi`
/// 成员由七项变八项，其余分类（`Pure` / `ExploreNote` / `Db` / `Config`）成员数不变。
#[test]
fn 生成物写工具不扰动其余档位与执行体分类() {
    for name in [
        ARCHI_MODULE_TOOL,
        ARCHI_SEARCH_TOOL,
        ARCHI_API_TOOL,
        ARCHI_DRIFT_TOOL,
        ARCHI_SCAFFOLD_TOOL,
    ] {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .expect("只读 archi 工具在表内");
        assert_eq!(mount.tier, ToolTier::Read, "{name} 仍 Read");
    }
    for name in [ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL] {
        let mount = registry()
            .iter()
            .find(|mount| mount.definition.name == name)
            .expect("模型写在表内");
        assert_eq!(mount.tier, ToolTier::Write, "{name} 仍 Write");
    }

    let count = |exec: ToolExec| registry().iter().filter(|mount| mount.exec == exec).count();
    assert_eq!(count(ToolExec::Archi), 8, "Archi 成员八项（七 → 八）");
    assert_eq!(count(ToolExec::Pure), 7, "Pure 成员数不变");
    assert_eq!(count(ToolExec::ExploreNote), 1, "ExploreNote 成员数不变");
    assert_eq!(count(ToolExec::Db), 2, "Db 成员数不变");
    assert_eq!(count(ToolExec::Config), 1, "Config 成员数不变");
}

/// 异常（反向锚）：该名不得落 `Read`（`archi_api` 仍 `Read`，两者不同臂）、不得落
/// `Protocol`（收口 / ask 位专属）。
#[test]
fn 生成物写工具不落只读与协议臂() {
    let mount = generate_mount();
    assert_ne!(mount.tier, ToolTier::Read, "写工具不得落只读臂");
    assert_ne!(mount.tier, ToolTier::Protocol, "不得落协议臂（收口专属）");
    let api = registry()
        .iter()
        .find(|mount| mount.definition.name == ARCHI_API_TOOL)
        .expect("archi_api 在表内");
    assert_eq!(api.tier, ToolTier::Read, "archi_api 仍只读");
    assert_ne!(api.tier, mount.tier, "只读与生成物写分属两臂");
    assert!(
        !registry()
            .iter()
            .any(|mount| mount.tier == ToolTier::Protocol),
        "静态表零 Protocol 成员"
    );
}

/// 正向：`lookup("archi_generate")` 的 `parameters` 为 `{"type":"object","properties":{}}`
/// （零属性、零 `required` 键）；描述五句逐句在场——① 用法与三字段 + 幂等 + 无参数；
/// ② 零产出三成因 + 「零产出是正常，不是失败」；③ 孤儿永不删除 + `orphaned` 非空属常态；
/// ④ 覆盖同名 `<入口主干>.i.*` + 调用前先 `git status`；⑤ `conflicts` 非空即整批零写盘。
#[test]
fn 生成物写工具定义零属性且五句齐备() {
    let definition = lookup(ARCHI_GENERATE_TOOL).expect("定义在案");
    assert_eq!(
        definition.parameters,
        serde_json::json!({ "type": "object", "properties": {} }),
        "零属性（无参数：root 取会话 cwd）"
    );
    assert!(
        definition.parameters.get("required").is_none(),
        "零 `required` 键：{}",
        definition.parameters
    );

    let description = &definition.description;
    for piece in [
        // ① 用法与三字段 + 幂等 + 无参数
        "written, unchanged, conflicts",
        "幂等",
        "mtime",
        "无参数",
        "root 取本会话 cwd",
        // ② 零产出三成因不是失败
        "入口未解析",
        "接口面留白",
        ".schema.json",
        "零产出是正常，不是失败",
        // ③ 孤儿永不删除
        "从不删除孤儿生成物",
        "`orphaned` 非空属常态",
        "MUST NOT 为了清空它去手改生成物",
        // ④ 覆盖风险与 git 止损
        "生成会覆盖同名",
        ".i.*",
        "`git status`",
        "`git restore` 回滚",
        // ⑤ 冲突处置
        "conflicts",
        "整批零写盘",
        "报告给用户处置",
        "MUST NOT 换工具重试",
    ] {
        assert!(
            description.contains(piece),
            "描述含要点 `{piece}`：{description}"
        );
    }
}

/// 边界：描述零本仓命令名（`api:export` / `pnpm` / `bindings:export` 一类零命中）；
/// `.schema.json` 出现处均与「未写 / 手写 / 不是生成物」同句（MUST NOT 说成生成物）；两类
/// 生成物点名齐备（`.i.rs` / `.i.ts`），`INDEX.toml` 零命中。
#[test]
fn 生成物写工具描述零本仓命令名与schema同句纪律() {
    let definition = lookup(ARCHI_GENERATE_TOOL).expect("定义在案");
    let description = &definition.description;
    for command in [
        "api:export",
        "pnpm",
        "bindings:export",
        "api:check",
        "cargo run",
    ] {
        assert!(
            !description.contains(command),
            "描述零本仓命令名 `{command}`：{description}"
        );
    }
    for sentence in description
        .split('。')
        .filter(|sentence| sentence.contains(".schema.json"))
    {
        assert!(
            ["未写", "手写", "不是生成物"]
                .iter()
                .any(|piece| sentence.contains(piece)),
            "`.schema.json` 所在句须与「未写 / 手写 / 不是生成物」同句：{sentence}"
        );
    }
    assert!(
        description.contains("两类生成物"),
        "生成物分类句在案：{description}"
    );
    for kind in [".i.rs", ".i.ts"] {
        assert!(
            description.contains(kind),
            "两类生成物点名 `{kind}`：{description}"
        );
    }
    assert!(
        !description.contains("INDEX"),
        "索引生成物整批退役（零 `INDEX` 字面）：{description}"
    );
}

/// 异常（反向禁句）：描述内零「MUST NOT 存在专用写生成物工具」一类旧绝对句、零「本仓」/
/// 「生成命令」死指代；该名不进 `TOOL_NAMES` 七通用封闭集（长度与逐值不变）。
#[test]
fn 生成物写工具描述零旧绝对句且不入通用封闭集() {
    let definition = lookup(ARCHI_GENERATE_TOOL).expect("定义在案");
    let description = &definition.description;
    for stale in [
        ["MUST NOT 存在", "专用写"].concat().as_str(),
        "无专用写工具",
        "不设专用写工具",
        "本仓",
        "生成命令",
        "重排文件",
    ] {
        assert!(
            !description.contains(stale),
            "描述零旧绝对句 / 死指代 `{stale}`：{description}"
        );
    }
    assert_eq!(TOOL_NAMES.len(), 7, "七通用封闭集长度不变");
    assert_eq!(
        TOOL_NAMES.to_vec(),
        vec!["read", "grep", "glob", "ls", "write", "edit", "bash"],
        "七通用封闭集逐值不变"
    );
    assert!(
        !TOOL_NAMES.contains(&ARCHI_GENERATE_TOOL),
        "生成物写不属七通用封闭集"
    );
}

/// 正向：`registry()` 中 archi 八项在序列上连续（无 DB / config 项插入其间）：连续区间
/// 长度 8、首项 `archi_module`、末项 `archi_generate`。
#[test]
fn archi八项连续成组且首尾() {
    let all = names(registry());
    let first = all
        .iter()
        .position(|name| name == ARCHI_MODULE_TOOL)
        .expect("首项在案");
    let archi: Vec<&str> = all[first..]
        .iter()
        .take_while(|name| name.starts_with("archi_"))
        .map(String::as_str)
        .collect();
    assert_eq!(archi.len(), 8, "连续区间长度 8：{archi:?}");
    assert_eq!(archi.first(), Some(&ARCHI_MODULE_TOOL), "首项 archi_module");
    assert_eq!(
        archi.last(),
        Some(&ARCHI_GENERATE_TOOL),
        "末项 archi_generate"
    );
    assert_eq!(
        archi,
        vec![
            ARCHI_MODULE_TOOL,
            ARCHI_SEARCH_TOOL,
            ARCHI_API_TOOL,
            ARCHI_DRIFT_TOOL,
            ARCHI_SCAFFOLD_TOOL,
            ARCHI_ELEMENT_TOOL,
            ARCHI_RELATION_TOOL,
            ARCHI_GENERATE_TOOL,
        ],
        "八项按序"
    );
}

/// 边界：插入位 = `archi_relation` 之后、`db_tables` 之前；`definitions(Some(names))` 按
/// 清单序过滤时新名随位次出线（序即 `RunStarted.tools` 序）。
#[test]
fn archi八项插入位在relation之后db之前() {
    let all = names(registry());
    let index_of = |name: &str| {
        all.iter()
            .position(|candidate| candidate == name)
            .unwrap_or_else(|| panic!("{name} 在表内"))
    };
    assert_eq!(
        index_of(ARCHI_GENERATE_TOOL),
        index_of(ARCHI_RELATION_TOOL) + 1,
        "紧随 archi_relation"
    );
    assert_eq!(
        index_of(DB_TABLES_TOOL),
        index_of(ARCHI_GENERATE_TOOL) + 1,
        "紧接 db_tables"
    );

    // 下发面：入参序不生效，序恒随静态清单序（生成物写落在 archi 段末、DB 段前）
    let mounts = definitions(
        &injected_ask(
            &[
                DB_QUERY_TOOL,
                ARCHI_GENERATE_TOOL,
                ARCHI_MODULE_TOOL,
                DB_TABLES_TOOL,
            ],
            None,
            None,
        ),
        "",
    )
    .expect("名字清单合法");
    assert_eq!(
        names(&mounts),
        vec![
            ARCHI_MODULE_TOOL.to_owned(),
            ARCHI_GENERATE_TOOL.to_owned(),
            DB_TABLES_TOOL.to_owned(),
            DB_QUERY_TOOL.to_owned(),
        ],
        "下发序 = 静态清单序（生成物写在 archi 段末、DB 段前）"
    );
}

/// 异常（反向）：不得落在七内建之前（`definitions(tools: None)` 仍取前七项）；不得落在
/// `propose_config` 之后（末项单一性）。
#[test]
fn archi八项不落内建段与提案之后() {
    let index = generate_index();
    assert!(index >= 7, "不得落在七内建之前（下标 {index}）");
    let all = names(registry());
    assert_eq!(
        all.last().map(String::as_str),
        Some(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL),
        "末项仍是提案工具"
    );
    assert!(
        index < all.len() - 1,
        "不得落在 propose_config 之后（下标 {index}）"
    );

    // `tools: None` 语义载体仍是前七项（内建七件）
    let builtin_only = definitions(
        &SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        "",
    )
    .expect("tools: None 合法");
    assert_eq!(
        names(&builtin_only),
        TOOL_NAMES.to_vec(),
        "`tools: None` 仍取前七项（新名不侵入内建段）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`archi_api` 描述换指（生成物过期调 `archi_generate` 重生成）
// ---------------------------------------------------------------------------

/// 正向：`lookup("archi_api")` 描述第 ③ 句含 `archi_generate`（「过期调 `archi_generate`
/// 重生成」）与「MUST NOT 手改生成物」，两类生成物点名仍在。
#[test]
fn archi_api描述换指生成物写工具() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    let description = &definition.description;
    let sentence = description
        .split('。')
        .find(|sentence| sentence.contains("生成物两类"))
        .unwrap_or_else(|| panic!("描述缺第 ③ 句：{description}"));
    assert!(
        sentence.contains("archi_generate") && sentence.contains("重生成"),
        "第 ③ 句换指专用写工具：{sentence}"
    );
    assert!(
        sentence.contains("MUST NOT 手改生成物"),
        "手改禁令仍在同句：{sentence}"
    );
    for kind in [".i.rs", ".i.ts"] {
        assert!(
            sentence.contains(kind),
            "两类生成物点名 `{kind}`：{sentence}"
        );
    }
    assert!(
        !sentence.contains("INDEX"),
        "索引已退役（同句零 `INDEX`）：{sentence}"
    );
}

/// 边界：描述内零「既有生成命令」/「本仓的生成命令」字面；`archi_api` 仍
/// `ToolTier::Read` 且换指后零写盘条款仍在。
#[test]
fn archi_api描述零旧生成命令措辞且仍只读() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    for stale in ["既有生成命令", "本仓的生成命令", "既有命令"] {
        assert!(
            !definition.description.contains(stale),
            "描述零旧指代 `{stale}`：{}",
            definition.description
        );
    }
    let mount = registry()
        .iter()
        .find(|mount| mount.definition.name == ARCHI_API_TOOL)
        .expect("archi_api 在表内");
    assert_eq!(mount.tier, ToolTier::Read, "换指不改档位");
    assert!(
        definition.description.contains("三个动作都零写盘"),
        "零写盘条款仍在：{}",
        definition.description
    );
}

/// 异常：`.schema.json` 仍被明写为手写真相（不得因换指变成生成物）；三动作封闭
/// （`check` / `bootstrap` / `link`）enum 与 `required: ["action"]` 逐字不变（零第 4 动作）。
#[test]
fn archi_api换指不改手写真相与动作封闭() {
    let definition = lookup(ARCHI_API_TOOL).expect("定义在案");
    assert!(
        definition.description.contains("手写真相"),
        "`.schema.json` 仍写作手写真相：{}",
        definition.description
    );
    assert!(
        definition.description.contains("不是生成物"),
        "明写它不是生成物：{}",
        definition.description
    );
    assert_eq!(
        definition.parameters["properties"]["action"]["enum"],
        serde_json::json!(["check", "bootstrap", "link"]),
        "三动作封闭（零第 4 动作）"
    );
    assert_eq!(
        definition.parameters["required"],
        serde_json::json!(["action"]),
        "仅 action 必填"
    );
}

// ---------------------------------------------------------------------------
// 本变更：源码锚（计数、doc 措辞与名字字面单点）
// ---------------------------------------------------------------------------

/// 正向：`include_str!("mount.rs")`——`Vec::with_capacity(19)` 恰一处、`with_capacity(18)`
/// 零命中；两段 doc 的「十九项静态挂载清单」「十九个字面构造项」在场、含「十八项」者零命中。
#[test]
fn 源码锚计数与doc措辞随动() {
    let source = include_str!("mount.rs");
    assert_eq!(
        source.matches("Vec::with_capacity(19)").count(),
        1,
        "构造容量恰一处"
    );
    assert_eq!(
        source.matches("with_capacity(18)").count(),
        0,
        "旧容量零命中"
    );
    for piece in ["十九项静态挂载清单", "十九个字面构造项按序"] {
        assert!(source.contains(piece), "doc 措辞随动：`{piece}`");
    }
    assert_eq!(source.matches("十八项").count(), 0, "零旧项数措辞");
    assert_eq!(source.matches("十八个字面").count(), 0, "零旧构造项数措辞");
}

/// 边界：`ToolTier::Write` doc 名单含 `archi_generate`（三写：两模型写 + 一生成物写）、
/// `ToolTier::Read` doc 名单逐字不变；`ToolExec::Archi` doc 由「七个 archi 工具（五只读 +
/// 两写）」改「八个（五只读 + 三写）」且计数与成员一致。
#[test]
fn 源码锚tier与exec的doc名单随动() {
    let source = include_str!("mount.rs");
    let write_doc_start = source.find("/// 写面（write").expect("Write doc 在案");
    let write_doc = source[write_doc_start..]
        .lines()
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    for name in [
        "write",
        "edit",
        "create_explore_note",
        "archi_element",
        "archi_relation",
    ] {
        assert!(
            write_doc.contains(name),
            "Write doc 仍点名 `{name}`：{write_doc}"
        );
    }
    assert!(
        write_doc.contains("archi_generate"),
        "Write doc 含生成物写：{write_doc}"
    );

    assert!(
        source.contains(
            "只读面（read / grep / glob / ls / archi_module / archi_search / archi_api /"
        ),
        "Read doc 名单逐字不变"
    );

    assert_eq!(
        source
            .matches("八个 archi 工具（五只读 + 三写：两模型写 + 一生成物写）")
            .count(),
        1,
        "ToolExec::Archi doc 计数与成员一致"
    );
    assert_eq!(
        source.matches("七个 archi 工具（五只读 + 两写）").count(),
        0,
        "旧计数零命中"
    );
    assert_eq!(
        registry()
            .iter()
            .filter(|mount| mount.exec == ToolExec::Archi)
            .count(),
        8,
        "doc 的「八」与成员数一致"
    );
}

/// 异常（反向）：`ARCHI_API_TOOL` 常量 doc 内「重生成仍由会话经既有 `bash` 命令完成」整句
/// 零命中（已换指 `archi_generate`）；`mount.rs` 零第二份名字字面（除常量定义处外无
/// `"archi_generate"` 硬编码）。
#[test]
fn 源码锚旧重生成措辞零残留与名字字面单点() {
    let source = include_str!("mount.rs");
    assert!(
        !source.contains("重生成仍由会话经既有"),
        "旧句整句零命中（换指完成）"
    );
    assert!(source.contains("委托同一单点完成"), "常量 doc 改指端口委托");
    assert_eq!(
        source.matches("\"archi_generate\"").count(),
        1,
        "带引号的名字字面恰一处（常量定义处）"
    );
    assert_eq!(
        source
            .matches("pub(crate) const ARCHI_GENERATE_TOOL")
            .count(),
        1,
        "常量定义恰一处"
    );
}

// ---------------------------------------------------------------------------
// AC-20 ①：承载面收口（三处工具描述与判据面同向）
// ---------------------------------------------------------------------------

/// 正向（AC-20 ①）：`archi_scaffold` 的 `bootstrap` 指路限定——指路句与「只在已下发
/// 它的会话（登记与接触面的写权会话）可用」限定同句（拆到两段即红：读者会把 `archi_api`
/// 当全相位可用）。
#[test]
fn archi_scaffold的bootstrap限定同句() {
    let description = lookup(ARCHI_SCAFFOLD_TOOL).expect("定义在案").description;
    let sentence = description
        .split('。')
        .find(|sentence| sentence.contains("bootstrap"))
        .unwrap_or_else(|| panic!("描述缺 `bootstrap` 指路句：{description}"));
    assert!(
        sentence.contains("已下发它"),
        "限定与指路同句（零无限定指路）：{sentence}"
    );
    assert!(
        sentence.contains("登记与接触面的写权会话"),
        "同句点名会话限定（两格例外）：{sentence}"
    );
    assert!(
        sentence.contains("archi_api"),
        "同句点名 `archi_api`（例外工具单点）：{sentence}"
    );
    let limited = description.find("已下发它").expect("限定句在案");
    let pointer = description.find("bootstrap").expect("指路句在案");
    assert!(
        pointer < limited,
        "先指路后限定（同句内顺序固定）：{description}"
    );
}

/// 异常（AC-6 / AC-7 / AC-9）：词面集合封闭——十九项工具的描述与参数面、以及合成 prompt
/// 文本对 `stale_stances()` 全表零命中（`INDEX.toml` / `via` / `domain` 三词随本变更整面
/// 离场，旧立场句同样零残留）。
#[test]
fn 描述与prompt词面集合封闭() {
    let prompt = prompt_of(&["C1", "C2"]);
    for stale in stale_stances() {
        assert!(
            !prompt.contains(&stale),
            "prompt 文本零旧词 `{stale}`：{prompt}"
        );
        for mount in registry() {
            let definition = &mount.definition;
            assert!(
                !definition.description.contains(&stale),
                "{} 描述零旧词 `{stale}`：{}",
                definition.name,
                definition.description
            );
            let parameters = serde_json::to_string(&definition.parameters).expect("参数面可序列化");
            assert!(
                !parameters.contains(&stale),
                "{} 参数面零旧词 `{stale}`：{parameters}",
                definition.name
            );
        }
    }
}

/// 异常（AC-20 ① / ③）：**旧口径整面离场**——对 `registry()` 全量描述做反向断言：六串
/// 旧口径零命中（不只三处目标描述：兄弟描述函数被误改或旧句被顺手回填即红），且
/// `mount.rs` 源码内这六串零第二份副本（描述文案单点）。
#[test]
fn 旧口径整面离场且兄弟描述零波及() {
    let stale: [&str; 6] = [
        "artifacts.enabled",
        "enabled = false",
        "接口面未启用",
        "不等于零问题",
        "gate 全 off 时",
        "常态不是错误",
    ];
    for mount in registry() {
        for piece in stale {
            assert!(
                !mount.definition.description.contains(piece),
                "描述面 ``{}`` 零旧口径 `{piece}`：{}",
                mount.definition.name,
                mount.definition.description
            );
        }
    }

    // 三处旧句逐句零命中（回填即红）
    for sentence in [
        "artifacts.enabled = false",
        "gate 全 off 时 unmatchedFiles",
        "接口面未启用",
    ] {
        for mount in registry() {
            assert!(
                !mount.definition.description.contains(sentence),
                "旧句 `{sentence}` 已整句离场：{}",
                mount.definition.name
            );
        }
    }

    // 源码锚：三处目标描述之外零第二份旧串副本
    let source = source_of("src/sdk/mount.rs");
    for piece in stale {
        assert!(
            !source.contains(piece),
            "mount.rs MUST NOT 保留旧口径字面量 `{piece}`（承载面单点）"
        );
    }
    // 目标描述与执行体同源：`lookup` 命中的即挂载清单里那一份
    for name in [ARCHI_API_TOOL, ARCHI_DRIFT_TOOL, ARCHI_SCAFFOLD_TOOL] {
        let by_lookup = lookup(name).expect("`lookup` 单点可取");
        let mounts: Vec<&ToolMount> = registry()
            .iter()
            .filter(|mount| mount.definition.name == name)
            .collect();
        assert_eq!(mounts.len(), 1, "{name} 在挂载清单内恰一项");
        assert_eq!(
            mounts[0].definition.description, by_lookup.description,
            "{name} 描述单源（清单与 `lookup` 零第二份）"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：两处参数面的 `types`（上限单点 + 描述三态 + 只写名字）
// ---------------------------------------------------------------------------

/// 正向：两处参数面的 `types` 形状与描述——`array` + `maxItems` 取
/// `WRITE_LIMITS.relation_types` + `items.maxLength` 取 `WRITE_LIMITS.relation_api`，
/// 描述写明「只写名字」与「省略 = 不动，[] = 清键」。
#[test]
fn schema两处types形状与描述同源() {
    let element = lookup(ARCHI_ELEMENT_TOOL)
        .expect("元素写在案")
        .parameters
        .clone();
    let relation = lookup(ARCHI_RELATION_TOOL)
        .expect("关系写在案")
        .parameters
        .clone();

    let inline = element["properties"]["relations"]["items"]["properties"]["types"].clone();
    let top = relation["properties"]["types"].clone();
    for (label, property) in [("relations[].types", &inline), ("types", &top)] {
        assert_eq!(
            property["type"],
            serde_json::json!("array"),
            "{label} 是数组"
        );
        assert_eq!(
            property["maxItems"],
            serde_json::json!(WRITE_LIMITS.relation_types),
            "{label} 的条数上限取 `relation_types`"
        );
        assert_eq!(
            property["items"]["maxLength"],
            serde_json::json!(WRITE_LIMITS.relation_api),
            "{label} 的单项长度复用 `relation_api`"
        );
        let description = property["description"]
            .as_str()
            .unwrap_or_else(|| panic!("{label} 描述为字符串"));
        for piece in ["只写名字", "省略 = 不动，[] = 清键"] {
            assert!(
                description.contains(piece),
                "{label} 描述含 `{piece}`：{description}"
            );
        }
    }

    // 属性位置：`types` 落在 `apis` 之后（同一份 schema 字面量的书写序）
    let source = source_of("src/sdk/mount.rs");
    let apis_at = source.find("\"apis\": {").expect("`apis` 属性在案");
    let types_at = source.find("\"types\": {").expect("`types` 属性在案");
    assert!(apis_at < types_at, "`types` 书写在 `apis` 之后");
}

/// 正向：`relations` 描述的三态与三句纪律——「action = delete 项不得带 desc / apis /
/// types」+「省略 / [] = 出边不动」+「同批 to 唯一」+「只作用于目标文件」逐字保留。
#[test]
fn relations描述扩到三字段且既有三句逐字保留() {
    let element = lookup(ARCHI_ELEMENT_TOOL)
        .expect("元素写在案")
        .parameters
        .clone();
    let description = element["properties"]["relations"]["description"]
        .as_str()
        .expect("relations 描述为字符串")
        .to_owned();
    for piece in [
        "不得带 desc / apis / types",
        "省略 / [] = 出边不动",
        "同批 to 唯一",
        "只作用于目标文件",
    ] {
        assert!(
            description.contains(piece),
            "描述含 `{piece}`：{description}"
        );
    }
}

/// 正向：`archi_scaffold` 描述由「关系四键模板」改「关系五键模板」，其余语义逐字不变。
#[test]
fn archi_scaffold描述改关系五键() {
    let description = lookup(ARCHI_SCAFFOLD_TOOL)
        .expect("定义在案")
        .description
        .clone();
    assert!(
        description.contains("关系五键"),
        "描述改五键：{description}"
    );
    assert!(
        !description.contains("关系四键"),
        "旧四键措辞零命中：{description}"
    );
    for piece in [
        "字段词典",
        "只读零写盘",
        "本工具只出模板",
        "kind 省略取 composite",
    ] {
        assert!(
            description.contains(piece),
            "既有词典要素保留 `{piece}`：{description}"
        );
    }
}
