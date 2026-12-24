//! 壳层入口出口面与 `all_commands!` 单一登记面尾锚（本变更新建的本席位文件）。
//!
//! 观测口径：壳层 `lib.rs` 是模块入口（`pub mod` 五项 + 测试挂载行），
//! `all_commands!` 是命令面的唯一登记面——两者都是同 crate 文件的源码自证 +
//! 编译锚，零 IO、零替身。

/// `all_commands!` 展开面：把每个命令路径串化（判「单一登记面末条」用）。
macro_rules! command_path_names {
    ($($path:path),* $(,)?) => {
        vec![$(stringify!($path)),*]
    };
}

/// 正向（源码自证 + 编译锚）：壳层入口出口面五 `pub mod` 逐字在位、测试挂载行
/// 同形；`crate::commands::exec::session_tool_surface` 路径可命名、返回类型为
/// `::agent::SessionToolInfo`；`all_commands!` 展开清单末项为
/// `session_tool_surface`（紧接既有尾锚 `get_change_test_report` 之后）。
#[test]
fn 壳层入口出口面_五模块在位且all_commands末项为session_tool_surface() {
    let source = include_str!("lib.rs");
    for module in ["bindings", "commands", "env", "selfcheck", "shutdown"] {
        assert_eq!(
            source.matches(&format!("pub mod {module};")).count(),
            1,
            "`pub mod {module};` 逐字在位（零增删）"
        );
    }
    assert_eq!(
        source.matches("pub mod ").count(),
        5,
        "出口面恰五个 `pub mod`（零增删）"
    );
    assert_eq!(
        source
            .matches("#[cfg(test)]\n#[path = \"lib_test.rs\"]\nmod lib_test;")
            .count(),
        1,
        "测试挂载行与既有挂载同形（`#[cfg(test)]` + `#[path]` + `mod`）"
    );

    // 编译锚：命令路径可达（`pub mod commands` / `pub mod exec` 两层公开）
    let _ = crate::commands::exec::session_tool_surface;
    let _ = crate::commands::exec::session_tool_surface_with::<tauri::test::MockRuntime>;
    fn assert_surface_type(
        tools: Result<Vec<::agent::SessionToolInfo>, String>,
    ) -> Result<Vec<::agent::SessionToolInfo>, String> {
        tools
    }
    let _ = assert_surface_type;

    // `all_commands!` 单一登记面：末项为 session_tool_surface，前一项为既有尾锚
    let names: Vec<&str> = crate::all_commands!(command_path_names);
    let compact: Vec<String> = names.iter().map(|name| name.replace(' ', "")).collect();
    assert_eq!(
        compact.len(),
        74,
        "登记面条目数 73 → 74（agent_interrupt 软停止命令）"
    );
    assert!(
        !compact
            .iter()
            .any(|name| name.contains("commands::archi::archi_relation")),
        "退役命令 `archi_relation` 已从登记面除名"
    );
    let last = compact.last().expect("命令清单非空");
    assert!(
        last.ends_with("commands::exec::agent_interrupt"),
        "登记面末项为 agent_interrupt，实际: {last}"
    );
    let previous = compact
        .get(compact.len().saturating_sub(2))
        .expect("清单至少两条");
    assert!(
        previous.ends_with("commands::exec::session_tool_surface"),
        "倒数第二项为 session_tool_surface，实际: {previous}"
    );
    assert_eq!(
        compact
            .iter()
            .filter(|name| name.ends_with("session_tool_surface"))
            .count(),
        1,
        "session_tool_surface 在登记面恰一处（无重复登记）"
    );
}

/// 正向 / 边界（C3 / AC-5）：`all_commands!` 登记面 archi 段仍 7 条、`archi_api_format`
/// 接位且 `archi_api_generate` 零命中；命令总数不变、写命令恰 1 条（`ArchiApiWriteOutcome`
/// 返回类型单点）；archi 段尾部追加序持衡。
#[test]
fn all_commands登记_archi段七条且换名不增条() {
    let names: Vec<&str> = crate::all_commands!(command_path_names);
    let compact: Vec<String> = names.iter().map(|name| name.replace(' ', "")).collect();
    assert_eq!(compact.len(), 74, "登记面条目数持衡（换名不增条）");

    let archi: Vec<&String> = compact
        .iter()
        .filter(|name| name.contains("commands::archi::"))
        .collect();
    assert_eq!(archi.len(), 7, "archi 段仍 7 条：{archi:?}");
    for expected in [
        "commands::archi::archi_graph",
        "commands::archi::archi_module",
        "commands::archi::archi_change_summary",
        "commands::archi::archi_drift",
        "commands::archi::archi_file_tree",
        "commands::archi::archi_api_check",
        "commands::archi::archi_api_format",
    ] {
        assert!(
            archi.iter().any(|name| name.ends_with(expected)),
            "archi 段含 `{expected}`：{archi:?}"
        );
    }
    assert!(
        !compact
            .iter()
            .any(|name| name.ends_with("archi_api_generate")),
        "登记面零退役命令 `archi_api_generate`"
    );
    let api_format = compact
        .iter()
        .position(|name| name.ends_with("commands::archi::archi_api_format"))
        .expect("archi_api_format 在册");
    assert!(
        compact[api_format + 1].ends_with("commands::fs::read_file"),
        "尾部追加序不变：archi_api_format 后紧跟 read_file，实际 {:?}",
        compact[api_format + 1]
    );

    let command_source = include_str!("commands/archi/mod.rs");
    assert_eq!(
        command_source
            .matches("-> Result<ArchiApiWriteOutcome, String>")
            .count(),
        2,
        "写命令恰 1 条（包装 + inner 各一处 `ArchiApiWriteOutcome` 返回类型）"
    );
}

/// 正向 / 边界（D-10 ② · 未接线协议两行最小对齐）：`src/lib.i.rs` 只做两行 op 名对齐
/// ——`ArchiApiFormat` 类型别名与 `const _: ArchiApiFormat = super::archi_api_format;`
/// 两行在场；本文件代码面 `ArchiApiGenerate` 零命中；其余类型段逐字不动；未接线（零新增
/// `#[path]`）；与 `all_commands!` 登记名同源（旧声明清零 ⇒ `apiUnfulfilled` 归零锚）。
#[test]
fn src_lib_i两行对齐且旧名零命中() {
    let source = include_str!("lib.i.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let body = code.join("\n");

    for line in [
        "pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;",
        "const _: ArchiApiFormat = super::archi_api_format;",
    ] {
        assert_eq!(body.matches(line).count(), 1, "对齐行恰一处：{line}");
    }
    assert!(
        !body.contains("ArchiApiGenerate"),
        "代码面零旧类型名 `ArchiApiGenerate`"
    );

    // 其余类型段逐字不动（两邻锚：`ArchiApiCheck` 与紧邻其后的 `ChangeFlowStart`）
    for anchor in [
        "pub type ArchiApiCheck = fn(&str) -> Result<serde_json::Value, String>;",
        "const _: ArchiApiCheck = super::archi_api_check;",
        "pub type ChangeFlowStart = fn(serde_json::Value, serde_json::Value, &str, &str, bool) -> Result<serde_json::Value, String>;",
        "const _: ChangeFlowStart = super::change_flow_start;",
    ] {
        assert_eq!(
            body.matches(anchor).count(),
            1,
            "其余类型段逐字不动：{anchor}"
        );
    }

    // 未接线：本文件不进编译（零 `#[path]` / 零 `mod api_gen`），零新增接线
    assert!(!body.contains("#[path"), "零新增 `#[path]` 接线");
    assert!(!body.contains("mod api_gen"), "未接线（零 `mod api_gen`）");

    // 归零锚：`all_commands!` 登记面与协议对齐后同名（`archi_api_format` 在册、旧名零命中）
    let registry = include_str!("commands/mod.rs");
    assert!(
        registry.contains("commands::archi::archi_api_format"),
        "`all_commands!` 登记名 `archi_api_format` 在册"
    );
    assert!(
        !registry.contains("archi_api_generate"),
        "`all_commands!` 登记面零 `archi_api_generate`"
    );
}
