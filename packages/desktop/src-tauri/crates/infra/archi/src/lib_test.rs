//! crate 根模块级测试（`Backend.Infra.ArchiRuntime`）：契约 op `file_stem` 与零字段
//! 类型 `LocalArchiCheck` 的形态锚、执行体反馈文本的登记类清单（六项 `types`）、
//! `FIX_HINT` 的单源两段锚，以及零改动回归（`ArchiDriftKind::ALL` 10 /
//! `FixScope::ALL` 9 / 本 crate 零判据分支）。
//!
//! 零 mock：`run` 走真实 `TempDir` 工作区（模型 + 报告槽位），取消信号用真实
//! `CancelFlag`，报告落盘真实 fs；单源锚经 `include_str!` 读真实源文件。

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use archi::drift::report::FixScope;
use archi::ArchiDriftKind;
use foundation::cancel::CancelFlag;
use orchestration::port::{ArchiCheckOutcome, ArchiCheckRunner, ToolStepOutput};
use tempfile::TempDir;

use crate::LocalArchiCheck;

// ---------------------------------------------------------------------------
// 最小执行器（本 crate 零 tokio 依赖，故手写 noop-waker block_on）
// ---------------------------------------------------------------------------

fn block_on<F: Future>(future: F) -> F::Output {
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// ---------------------------------------------------------------------------
// 工作区夹具
// ---------------------------------------------------------------------------

/// 落一个 repo 相对文件（自动建父目录）。
fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建父目录失败");
    }
    fs::write(&path, content).expect("写文件失败");
}

/// 模型文本里的元素 FQN（`[element."FQN"]` 头逐行抽取）。
fn element_fqns(model: &str) -> Vec<String> {
    model
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("[element.\"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_owned)
        })
        .collect()
}

/// 落模型 + 每个元素的契约文档骨架（契约判据面静音：`api` / `entry` 皆显式 `none`）。
fn write_quiet_workspace(root: &Path, model: &str) {
    write(
        root,
        ".dev-team/architecture/graph/model/01-test.toml",
        model,
    );
    for fqn in element_fqns(model) {
        let path = archi::api::paths::contract_path(root, &fqn).expect("测试 FQN 恒合法");
        let relative = path
            .strip_prefix(root)
            .expect("repo 相对")
            .to_string_lossy()
            .replace('\\', "/");
        write(root, &relative, "# 模块文档（占位）\n");
    }
}

/// 跑一次门禁执行体（产出类型漂移即断言失败）。
fn run(root: &Path, name: &str) -> ArchiCheckOutcome {
    let runner = LocalArchiCheck::new();
    let output = block_on(runner.run(&root.to_string_lossy(), name, CancelFlag::never()))
        .expect("runner 不 Err");
    match output {
        ToolStepOutput::ArchiCheck(outcome) => outcome,
        other => panic!("产出类型漂移（期望 ArchiCheck）：{other:?}"),
    }
}

/// 只含登记层判据的语料：`Auth` 有代码、`Ghost` 的 `path` 不在盘 ⇒ 一条 `pathNotFound`。
const GHOST_MODEL: &str = concat!(
    "[element.\"Auth\"]\nkind = \"module\"\napi = \"none\"\nentry = \"none\"\n",
    "path = [\"./src/auth/\"]\n\n",
    "[element.\"Ghost\"]\nkind = \"module\"\napi = \"none\"\nentry = \"none\"\n",
    "path = [\"./src/ghost/\"]\n",
);

/// 反馈文本的登记段（与 `FIX_HINT` 逐字对齐：六项登记字段清单）。
const REGISTRY_SEGMENT: &str = "登记类（entry / path / apis / types / api / doc）";
/// 反馈文本的拓扑段（本期零改动）。
const TOPOLOGY_SEGMENT: &str = "拓扑类（缺元素 / 缺边 / kind 错）";

// ---------------------------------------------------------------------------
// 契约 op：`file_stem`
// ---------------------------------------------------------------------------

/// 回归（契约 op）：时间戳 → 报告文件名主干，只留 ASCII 数字与 `T` / `Z`。
#[test]
fn file_stem时间戳只留数字与tz() {
    assert_eq!(
        LocalArchiCheck::file_stem("2026-10-20T08:31:12Z"),
        "20261020T083112Z",
        "冒号被剔、`T` / `Z` 保留"
    );
}

/// 边界：空输入退化为 `report`（调用方 MUST NOT 另设分支）。
#[test]
fn file_stem空输入退化report() {
    assert_eq!(LocalArchiCheck::file_stem(""), "report", "空时间戳退化");
    assert_eq!(
        LocalArchiCheck::file_stem("---"),
        "report",
        "剔除后为空同样退化"
    );
}

/// 边界：含 `:` / `-` / `/` / 中文 / emoji 的输入 ⇒ 输出字符集 ⊆ `[0-9TZ]`。
#[test]
fn file_stem特殊字符字符集受限() {
    for input in [
        "2026:10:20T08/31/12Z",
        "2026-10-20",
        "2026/10/20",
        "中文2026",
        "🎉2026Z",
    ] {
        let stem = LocalArchiCheck::file_stem(input);
        assert!(!stem.is_empty(), "{input:?} 不应退化为空");
        assert!(
            stem.chars().all(|character| character.is_ascii_digit()
                || character == 'T'
                || character == 'Z'),
            "{input:?} → {stem}"
        );
        assert!(!stem.contains(':'), "冒号在 Windows 文件名非法：{stem}");
    }
}

// ---------------------------------------------------------------------------
// 契约 type：`LocalArchiCheck`（零字段）
// ---------------------------------------------------------------------------

/// 回归：零字段构造可用、`Default` 与装箱为端口实现均可编译（形态锚）。
#[test]
fn 局部执行体零字段可装箱为端口() {
    let check = LocalArchiCheck::new();
    assert_eq!(std::mem::size_of_val(&check), 0, "零字段（ZST）");
    assert_eq!(LocalArchiCheck, check, "`Default` 与 `new` 等价");
    let boxed: Arc<dyn ArchiCheckRunner> = Arc::new(check);
    assert_eq!(std::mem::size_of_val(&*boxed), 0, "装箱为端口后仍零字段");
}

// ---------------------------------------------------------------------------
// 执行体反馈文本：登记段六项清单
// ---------------------------------------------------------------------------

/// 正向：只命中登记层（`pathNotFound`）⇒ 反馈文本含六项清单的登记段全串，拓扑段零命中。
#[test]
fn 反馈文本登记段为六项清单() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_quiet_workspace(temp.path(), GHOST_MODEL);
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );

    let outcome = run(temp.path(), "demo");
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        1,
        "登记段恰一次且为六项清单：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        0,
        "只命中登记层 ⇒ 拓扑段零命中：{}",
        outcome.diagnostics
    );
    assert!(
        outcome.report_ref.is_some(),
        "报告应落盘（审计面不阻断结论）"
    );
    let report: PathBuf = outcome.report_ref.clone().expect("报告在案").into();
    let text = fs::read_to_string(&report).expect("读报告失败");
    assert!(
        text.contains("pathNotFound"),
        "报告正文含登记层判据：{}",
        text.chars().take(120).collect::<String>()
    );
}

// ---------------------------------------------------------------------------
// `FIX_HINT` 单源锚（一个常量、两段以 `\n` 分隔的可选句）
// ---------------------------------------------------------------------------

/// 边界：源码自证——`const FIX_HINT` 恰一处、按 `\n` 切段恰两段、拓扑段逐字不变、
/// 登记段为六项清单；零第二份提示常量。
#[test]
fn 处置提示单源两段锚() {
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("const FIX_HINT").count(),
        1,
        "`FIX_HINT` 常量单点定义"
    );
    assert_eq!(
        source.matches("FIX_HINT.split('\\n')").count(),
        1,
        "切段只此一处"
    );
    assert!(
        !source.contains("const FIX_HINT_TOPOLOGY") && !source.contains("const FIX_HINT_REGISTRY"),
        "MUST NOT 拆成两个常量"
    );

    let start = source.find("const FIX_HINT").expect("常量在案");
    let end = start + source[start..].find(';').expect("常量声明以 `;` 收尾");
    let constant = &source[start..end];
    let segments: Vec<&str> = constant.split("\\n").collect();
    assert_eq!(segments.len(), 2, "常量恰两段（`\\n` 分隔）");
    assert!(
        segments[0].contains(TOPOLOGY_SEGMENT),
        "首段为拓扑段：{}",
        segments[0]
    );
    assert!(
        segments[1].contains(REGISTRY_SEGMENT),
        "次段为六项清单的登记段：{}",
        segments[1]
    );
}

// ---------------------------------------------------------------------------
// 零改动回归：判据词汇与「本 crate 零判定」
// ---------------------------------------------------------------------------

/// 回归：`ArchiDriftKind::ALL` 10、`FixScope::ALL` 9；本 crate 零判据分支
/// （`types` 不进任何漂移判据）。
#[test]
fn 零漂移判据新增() {
    assert_eq!(ArchiDriftKind::ALL.len(), 10, "漂移判据十值");
    assert_eq!(FixScope::ALL.len(), 9, "处置落点仍九值");
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("ArchiDriftKind::").count(),
        0,
        "本 crate 零判据分支（判定单源在 core/archi）"
    );
}

// ---------------------------------------------------------------------------
// 本变更（C14 / AC-1）：`lib.i.rs` 协议重写与 `lib.rs` 出口面自证
// ---------------------------------------------------------------------------

/// 修改（C14 · `lib.i.rs` 生成物形态）：旧规则生成物形态——函数类型别名
/// `pub type <F> = fn(…)` + 签名见证 `const _: <F> = super::…;`（A 形态 `pub trait Ops`
/// 与 `impl Ops for ()` 零命中）；两类型声明保留；退役名零命中。
#[test]
fn lib协议文件按a形态重写() {
    let source = include_str!("lib.i.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let body = code.join(
        "
",
    );

    assert_eq!(
        body.matches("pub trait Ops").count(),
        0,
        "A 形态 `pub trait Ops` 零命中（旧规则生成物形态）"
    );
    assert_eq!(
        body.matches("impl Ops for ()").count(),
        0,
        "A 形态见证 `impl Ops for ()` 零命中"
    );
    assert!(
        body.contains("pub type FileStem = fn(&str) -> String;"),
        "function 类型别名在案：{body}"
    );
    assert!(
        body.contains("const _: FileStem = super::LocalArchiCheck::file_stem;"),
        "签名见证在案（转发 `super::…`，签名不符由编译器报 E0308）：{body}"
    );
    for needle in [
        "pub struct LocalArchiCheck;",
        "pub struct LocalArtifactGenerate;",
    ] {
        assert_eq!(
            code.iter().filter(|row| row.trim() == needle).count(),
            1,
            "类型声明保留且恰一处：{needle}"
        );
    }
    for retired in [
        "ApiStatus",
        "BootstrapDrafts",
        "ArtifactDiff",
        "validate_schema",
        "render_all",
        "bootstrap",
    ] {
        assert!(!source.contains(retired), "`lib.i.rs` 零退役名：{retired}");
    }
}

/// 修改 / 回归（C14 / AC-1 · `lib.rs 出口面`）：接线三行逐字不动且各恰一处（`#[path =
/// "lib.i.rs"]` / `mod api_gen;` / `pub use api_gen::*;`）；`#[path]` 值与入口同级协议
/// 文件同名（零 `../`）；出口面零退役名（`ApiStatus` / `validate_schema` / `bootstrap` /
/// `render_all`）。
#[test]
fn lib出口面接线逐字不动与零退役名() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for line in [
        "#[path = \"lib.i.rs\"]",
        "mod api_gen;",
        "pub use api_gen::*;",
    ] {
        assert_eq!(
            code.iter().filter(|row| row.trim() == line).count(),
            1,
            "接线行逐字不动且恰一处：{line}"
        );
    }

    let attribute = code
        .iter()
        .map(|row| row.trim())
        .find(|row| row.starts_with("#[path = "))
        .expect("`#[path]` 属性在案");
    let declared = attribute
        .strip_prefix("#[path = \"")
        .and_then(|rest| rest.strip_suffix("\"]"))
        .unwrap_or_else(|| panic!("`#[path]` 形态应逐字为 `#[path = \"…\"]`：{attribute}"));
    assert_eq!(
        declared.rsplit('/').next(),
        Some("lib.i.rs"),
        "`#[path]` basename 与入口同级协议文件同名：{declared}"
    );
    assert!(
        !declared.contains(".."),
        "入口同级落点 ⇒ 该值恒为文件名（零 `../`）：{declared}"
    );
    assert!(
        include_str!("lib.i.rs").contains("pub type FileStem = fn(&str) -> String;"),
        "同目录 `lib.i.rs` 在盘且为旧规则生成物形态（`include_str!` 编译期取证）"
    );

    for retired in ["ApiStatus", "validate_schema", "render_all", "bootstrap"] {
        assert!(
            !source.contains(retired),
            "`lib.rs` 出口面零退役名：{retired}"
        );
    }
}
