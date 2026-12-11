//! `lib.rs` 的入口同级 sidecar：模块边界五项出口面与测试挂载行的**代码面**读数 +
//! 8 份角色提示词经 `write::phase_table` 公开入口的**可达面**（工具行与本批矩阵一致、
//! 五个旧名零命中、6 份零涉及 md 仍零 archi 字样）+ 入口装配确定性。
//!
//! 零 mock：真实 `include_str!` 装配的相位表 + 真实提示词文本（替身会让「零旧名命中」
//! 与「工具行逐格一致」失去可判形态）。矩阵常量 × md 的跨模块硬断仍在
//! `write/phase_table_test.rs`，本文件只承载入口级读数（MUST NOT 搬过来）。

use std::collections::BTreeSet;
use std::path::Path;

use crate::write::{phase_table, PhaseAgentSpec, PhaseDefinition};

/// 本批八名 archi 工具（序即矩阵列序）。
static ARCHI_TOOLS: [&str; 8] = [
    "archi_detail",
    "archi_search",
    "archi_resolve",
    "archi_trace",
    "archi_check",
    "archi_contract",
    "archi_element",
    "archi_relation",
];

/// 已下线 / 已改名的五个旧名（按片段拼接：源码与提示词面对每个整串零字面命中）。
fn retired_archi_tools() -> Vec<String> {
    ["module", "drift", "api", "scaffold", "generate"]
        .into_iter()
        .map(|tail| ["archi_", tail].concat())
        .collect()
}

#[derive(Clone, Copy)]
enum Role {
    Executor,
    Evaluator,
}

/// 相位表内某相位的某角色 prompt（缺席即断言失败：表结构漂移应红灯）。
fn spec(table: &'static [PhaseDefinition], id: &str, role: Role) -> &'static PhaseAgentSpec {
    let phase = table
        .iter()
        .find(|phase| phase.id == id)
        .unwrap_or_else(|| panic!("相位 {id} 应在表内"));
    match role {
        Role::Executor => phase
            .executor
            .as_ref()
            .unwrap_or_else(|| panic!("{id} 的 executor prompt 应在场")),
        Role::Evaluator => phase
            .evaluator
            .as_ref()
            .unwrap_or_else(|| panic!("{id} 的 evaluator prompt 应在场")),
    }
}

fn prompt_of(workflow_type: &str, id: &str, role: Role) -> &'static str {
    let table =
        phase_table(workflow_type).unwrap_or_else(|| panic!("{workflow_type} 相位表应在盘"));
    spec(table, id, role).prompt
}

/// 文本内命中的 archi 工具名集合（八名）。
fn present_tools(text: &str) -> BTreeSet<&'static str> {
    ARCHI_TOOLS
        .iter()
        .filter(|name| text.contains(**name))
        .copied()
        .collect()
}

fn tools(names: &[&'static str]) -> BTreeSet<&'static str> {
    names.iter().copied().collect()
}

/// 代码行（剔 `//` / `///` / `//!` 起首行）：出口面与挂载行断言只看代码面。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

// ---------------------------------------------------------------------------
// 入口出口面与测试挂载行
// ---------------------------------------------------------------------------

/// 边界（Q-14「零产品代码面」）：**代码面** `pub mod` 五项逐字在位、零 `pub use` 增删、
/// 模块边界五块清单与五项逐条对应；`#[cfg(test)] mod lib_test;` 与既有
/// `#[cfg(test)] mod state_test;` 各一行且同形。
#[test]
fn workflow入口出口面与挂载行逐字不动() {
    let source = include_str!("lib.rs");
    let code = code_lines(source);

    for module in ["artifacts", "model", "queries", "state", "write"] {
        let line = format!("pub mod {module};");
        assert_eq!(
            code.iter().filter(|row| row.trim() == line).count(),
            1,
            "`pub mod {module};` 恰一行且逐字在位"
        );
    }
    assert_eq!(
        code.iter()
            .filter(|row| row.trim_start().starts_with("pub mod "))
            .count(),
        5,
        "`pub mod` 恰五项（零增删）"
    );
    assert_eq!(
        code.iter()
            .filter(|row| row.trim_start().starts_with("pub use "))
            .count(),
        0,
        "入口零 `pub use`：出口面不在本相位变化"
    );

    // 模块边界 doc 的五块清单与五项逐条对应
    let doc = source
        .lines()
        .filter(|line| line.trim_start().starts_with("//!"))
        .collect::<Vec<&str>>()
        .join("\n");
    for module in ["model", "state", "queries", "artifacts", "write"] {
        assert!(
            doc.contains(&format!("`{module}`：")),
            "模块边界清单应含 `{module}`："
        );
    }

    // 挂载行：本文件与既有 sidecar 同形
    let attach = |name: &str| format!("#[cfg(test)]\nmod {name};");
    assert!(
        source.contains(&attach("lib_test")),
        "`#[cfg(test)] mod lib_test;` 挂载行在位"
    );
    assert!(
        source.contains(&attach("state_test")),
        "既有 `#[cfg(test)] mod state_test;` 挂载行同形在位"
    );
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/lib_test.rs")
            .is_file(),
        "入口同级 sidecar 在盘（本文件可编译即接线在位）"
    );
}

// ---------------------------------------------------------------------------
// 8 份受改 md 经公开入口的可达面
// ---------------------------------------------------------------------------

/// 正向：8 份受改 md 的 prompt 经 `PhaseAgentSpec.prompt` 逐个可达，且各自的新工具行
/// 与本批矩阵逐格一致；`code-analyze` 只在 `test-only` 表出线、`dev-design` 只在
/// `requirement` 表。
#[test]
fn 八份提示词经公开入口工具行逐格一致() {
    let requirement = phase_table("requirement").expect("requirement 相位表应在盘");
    let test_only = phase_table("test-only").expect("test-only 相位表应在盘");

    let cases: Vec<(&str, &str, Role, &'static [&'static str])> = vec![
        (
            "requirement",
            "proposal",
            Role::Executor,
            &[
                "archi_detail",
                "archi_search",
                "archi_resolve",
                "archi_check",
                "archi_element",
                "archi_relation",
            ][..],
        ),
        (
            "requirement",
            "dev-design",
            Role::Executor,
            &ARCHI_TOOLS[..],
        ),
        (
            "test-only",
            "code-analyze",
            Role::Executor,
            &ARCHI_TOOLS[..],
        ),
        (
            "requirement",
            "test-design",
            Role::Executor,
            &["archi_detail", "archi_search", "archi_resolve"][..],
        ),
        (
            "requirement",
            "implement",
            Role::Executor,
            &["archi_detail", "archi_resolve", "archi_check"][..],
        ),
        (
            "requirement",
            "dev-design",
            Role::Evaluator,
            &["archi_detail", "archi_search", "archi_resolve"][..],
        ),
        (
            "test-only",
            "code-analyze",
            Role::Evaluator,
            &["archi_detail", "archi_search", "archi_resolve"][..],
        ),
        (
            "requirement",
            "code-review",
            Role::Evaluator,
            &["archi_detail", "archi_resolve"][..],
        ),
    ];

    for (workflow_type, id, role, expected) in cases {
        let table = match workflow_type {
            "requirement" => requirement,
            _ => test_only,
        };
        let text = match role {
            Role::Executor => spec(table, id, Role::Executor).prompt,
            Role::Evaluator => spec(table, id, Role::Evaluator).prompt,
        };
        assert_eq!(
            present_tools(text),
            tools(expected),
            "{workflow_type}/{id} 的工具行应与矩阵逐格一致"
        );
    }

    assert!(
        !requirement.iter().any(|phase| phase.id == "code-analyze"),
        "code-analyze 只在 test-only 表出线"
    );
    assert!(
        !test_only.iter().any(|phase| phase.id == "dev-design"),
        "dev-design 只在 requirement 表出线"
    );
}

/// 异常：五个旧名（`module` / `drift` / `api` / `scaffold` / `generate` 五尾经
/// `retired_archi_tools()` 片段拼出）、旧模板常量与四个模板占位前缀在两表全部 prompt 内
/// 零命中。
#[test]
fn 提示词面旧名与占位符零命中() {
    let mut prompts: Vec<&'static str> = Vec::new();
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应在盘");
        for phase in table {
            if let Some(spec) = &phase.executor {
                prompts.push(spec.prompt);
            }
            if let Some(spec) = &phase.evaluator {
                prompts.push(spec.prompt);
            }
        }
    }
    assert!(prompts.len() >= 20, "两表 prompt 面应被完整遍历");

    for text in prompts {
        for retired in retired_archi_tools() {
            assert!(
                !text.contains(&retired),
                "旧工具名 {retired} 应零命中（prompt 前 40 字：{}）",
                text.lines().next().unwrap_or("")
            );
        }
        let retired_template = ["SCAFFOLD", "_TEMPLATE"].concat();
        assert!(
            !text.contains(&retired_template),
            "旧模板常量 {retired_template} 应零命中"
        );
        for banned in ["__MCP:", "__DEV_TEAM_ROOT__", "__INCLUDE:", "__MODEL_"] {
            assert!(!text.contains(banned), "占位符 {banned} 应零命中");
        }
    }
}

/// 回归：6 份零涉及 md 经同一入口读到的 prompt 内零 archi 工具字样（八新名与五旧名）。
#[test]
fn 六份零涉及提示词经入口零archi字样() {
    let cases = [
        ("requirement", "acceptance", Role::Evaluator),
        ("requirement", "proposal", Role::Evaluator),
        ("requirement", "implement", Role::Evaluator),
        ("requirement", "test-design", Role::Evaluator),
        ("requirement", "test-gen", Role::Executor),
        ("requirement", "test-gen", Role::Evaluator),
    ];
    for (workflow_type, id, role) in cases {
        let text = prompt_of(workflow_type, id, role);
        assert!(
            present_tools(text).is_empty(),
            "{id} 的 prompt 不应点名任何 archi 工具"
        );
        for retired in retired_archi_tools() {
            assert!(
                !text.contains(&retired),
                "{id} 的 prompt 不应含旧名 {retired}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 入口装配确定性
// ---------------------------------------------------------------------------

/// 边界：同一 `workflow_type` 连续两次返回同一 `&'static [PhaseDefinition]`（指针相等）
/// 且 prompt 文本逐字节相等（`include_str!` 编译期装配，零运行时拼装）；词汇外
/// `workflow_type`（含 `""`）⇒ `None`（零 panic、零空表回退）。
#[test]
fn workflow入口装配确定性与none面() {
    for workflow_type in ["requirement", "test-only"] {
        let first = phase_table(workflow_type).expect("相位表应在盘");
        let second = phase_table(workflow_type).expect("相位表应在盘");
        assert!(
            std::ptr::eq(first, second),
            "{workflow_type} 两次调用返回同一静态相位表"
        );
        assert!(!first.is_empty(), "相位表非空");
        for (left, right) in first.iter().zip(second.iter()) {
            assert_eq!(left.id, right.id, "相位 id 逐字节相等");
            assert_eq!(
                left.executor.as_ref().map(|spec| spec.prompt),
                right.executor.as_ref().map(|spec| spec.prompt),
                "executor prompt 编译期装配后逐字节相等"
            );
            assert_eq!(
                left.evaluator.as_ref().map(|spec| spec.prompt),
                right.evaluator.as_ref().map(|spec| spec.prompt),
                "evaluator prompt 编译期装配后逐字节相等"
            );
        }
    }

    for unknown in ["", "  ", "bug-fix", "requirement-x", "testonly"] {
        assert!(
            phase_table(unknown).is_none(),
            "词汇外 workflow_type {unknown:?} ⇒ None（零空表回退）"
        );
    }
}
