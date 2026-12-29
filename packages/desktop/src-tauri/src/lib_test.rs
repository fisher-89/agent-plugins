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
/// `::agent::SessionToolInfo`；`all_commands!` 展开清单共 79 条，末四项为通知
/// 渠道四命令（authorize / test / save / get），原末项 `agent_queue_prompt`
/// 退位且仍在册，`notification_` 前缀命令恰 9 处。
#[test]
fn 壳层入口出口面_五模块在位且all_commands末项为notification_channel_authorize() {
    let source = include_str!("lib.rs");
    for module in [
        "bindings",
        "commands",
        "crash",
        "env",
        "selfcheck",
        "shutdown",
    ] {
        assert_eq!(
            source.matches(&format!("pub mod {module};")).count(),
            1,
            "`pub mod {module};` 逐字在位（零增删）"
        );
    }
    assert_eq!(
        source.matches("pub mod ").count(),
        6,
        "出口面恰六个 `pub mod`（零增删）"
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
    assert_eq!(compact.len(), 79, "登记面条目数 75 → 79（通知渠道四命令）");
    assert!(
        !compact
            .iter()
            .any(|name| name.contains("commands::archi::archi_relation")),
        "退役命令 `archi_relation` 已从登记面除名"
    );
    let last = compact.last().expect("命令清单非空");
    assert!(
        last.ends_with("commands::notifications::notification_channel_authorize"),
        "登记面末项为 notification_channel_authorize，实际: {last}"
    );
    let previous = compact
        .get(compact.len().saturating_sub(2))
        .expect("清单至少两条");
    assert!(
        previous.ends_with("commands::notifications::notification_channel_test"),
        "倒数第二项为 notification_channel_test，实际: {previous}"
    );
    let third = compact
        .get(compact.len().saturating_sub(3))
        .expect("清单至少三条");
    assert!(
        third.ends_with("commands::notifications::notification_channel_save"),
        "倒数第三项为 notification_channel_save，实际: {third}"
    );
    let fourth = compact
        .get(compact.len().saturating_sub(4))
        .expect("清单至少四条");
    assert!(
        fourth.ends_with("commands::notifications::notification_channel_get"),
        "倒数第四项为 notification_channel_get，实际: {fourth}"
    );
    assert!(
        compact
            .iter()
            .any(|name| name.ends_with("commands::exec::agent_queue_prompt")),
        "原末项 agent_queue_prompt 退一位且仍在册"
    );
    assert_eq!(
        compact
            .iter()
            .filter(|name| name.contains("notification_"))
            .count(),
        9,
        "notification_ 前缀命令恰 9 处（既有 5 + 通知渠道 4）"
    );
    assert_eq!(
        compact
            .iter()
            .filter(|name| name.ends_with("session_tool_surface"))
            .count(),
        1,
        "session_tool_surface 在登记面恰一处（无重复登记）"
    );
    assert!(
        compact[0].ends_with("commands::changes::list_changes"),
        "首锚仍为 list_changes（既有 75 条零位移），实际: {}",
        compact[0]
    );

    // 模块登记面：`pub mod notifications;` 恰一处（漏登记即命令不可达）
    let commands_mod = include_str!("commands/mod.rs");
    assert_eq!(
        commands_mod.matches("pub mod notifications;").count(),
        1,
        "commands/mod.rs 中 `pub mod notifications;` 恰一处"
    );
}

/// 正向 / 边界（C3 / AC-5）：`all_commands!` 登记面 archi 段仍 7 条、`archi_api_format`
/// 接位且 `archi_api_generate` 零命中；命令总数不变、写命令恰 1 条（`ArchiApiWriteOutcome`
/// 返回类型单点）；archi 段尾部追加序持衡。
#[test]
fn all_commands登记_archi段七条且换名不增条() {
    let names: Vec<&str> = crate::all_commands!(command_path_names);
    let compact: Vec<String> = names.iter().map(|name| name.replace(' ', "")).collect();
    assert_eq!(compact.len(), 79, "登记面条目数持衡（换名不增条）");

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
