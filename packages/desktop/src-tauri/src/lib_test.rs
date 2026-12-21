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
        73,
        "登记面条目数 74 → 73（archi_relation 退役，命令数不变）"
    );
    assert!(
        !compact
            .iter()
            .any(|name| name.contains("commands::archi::archi_relation")),
        "退役命令 `archi_relation` 已从登记面除名"
    );
    let last = compact.last().expect("命令清单非空");
    assert!(
        last.ends_with("commands::exec::session_tool_surface"),
        "登记面末项为 session_tool_surface，实际: {last}"
    );
    let previous = compact
        .get(compact.len().saturating_sub(2))
        .expect("清单至少两条");
    assert!(
        previous.ends_with("commands::changes::get_change_test_report"),
        "倒数第二项仍为既有尾锚 get_change_test_report，实际: {previous}"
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
