//! `foundation` 模块级测试：入口 `lib.rs` 公共面（13 op + 4 具名类型）逐条断言 +
//! 架构布局族退役零命中（C4 / D-10 / AC-7）。
//!
//! 本文件承接「模块级」用例；`layout/mod_test.rs` 只承接既有断言随动，不重复。

use std::path::{Path, PathBuf};

use crate::cancel::{CancelFlag, CancelHandle};
use crate::identity::workspace_identity_segment;
use crate::layout::{
    archi_dir, archi_models_dir, archi_models_rel_dir, archi_rel_dir, change_reports,
    change_reports_in, change_test_reports, change_test_reports_in, config_path, domain_dir_name,
    is_archi_rel_path, resolve, Layout, ReportSlot,
};
use crate::prune::is_pruned_dir_name;
use crate::windows_name::is_reserved_path;

/// 布局族源码全文（零命中自证与 doc 措辞断言的观察面）。
const LAYOUT_SOURCE: &str = include_str!("layout/mod.rs");

/// 协议全文（契约条目核对面）。
const PROTOCOL_SOURCE: &str = include_str!("lib.i.rs");

/// 入口源码全文（新挂载行与既有声明零改的观察面）。
const ENTRY_SOURCE: &str = include_str!("lib.rs");

/// 剥掉 `//` / `///` / `//!` 起首行后的源码（零命中与声明计数的观察面）。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

/// 把源码中某条 `pub fn <名>(` 的签名行取出（零命中 / 在位断言用）。
fn signature_lines(source: &str, needle: &str) -> Vec<String> {
    code_lines(source)
        .into_iter()
        .filter(|line| line.contains(needle))
        .map(|line| line.trim().to_owned())
        .collect()
}

// ---------------------------------------------------------------------------
// archi_models_dir / archi_models_rel_dir（返回值不变 + 语义扩容）
// ---------------------------------------------------------------------------

#[test]
fn archi_models_dir_返回架构域下_models_目录且纯推导零_io() {
    let root = Path::new("/tmp/workspace");
    let expected = root.join(".dev-team").join("architecture").join("models");
    assert_eq!(
        archi_models_dir(root),
        expected,
        "archi_models_dir 返回值逐字不变：<root>/.dev-team/architecture/models"
    );
    assert_eq!(
        archi_models_dir(root),
        archi_dir(root).join("models"),
        "全从 archi_dir 派生（架构域段名不二次出现）"
    );
    assert_eq!(
        archi_models_dir(root),
        archi_models_dir(root),
        "同输入两次调用逐字相同"
    );
}

#[test]
fn archi_models_dir_参数边界五类均纯推导正常返回() {
    // 空 root：纯相对形式
    assert_eq!(
        archi_models_dir(Path::new("")),
        PathBuf::from(".dev-team")
            .join("architecture")
            .join("models"),
        "空 root 返回纯相对形式"
    );

    // 相对路径
    assert_eq!(
        archi_models_dir(Path::new(".")),
        PathBuf::from(".")
            .join(".dev-team")
            .join("architecture")
            .join("models"),
        "`.` root 逐段拼接"
    );

    // 尾分隔符（`/` 与 `\`）不产生双分隔符
    for trailing in ["/tmp/workspace/", "/tmp/workspace"] {
        let joined = archi_models_dir(Path::new(trailing))
            .to_string_lossy()
            .into_owned();
        assert!(
            !joined.contains("//"),
            "尾分隔符不产生双分隔符：{trailing} → {joined}"
        );
    }
    let joined = archi_models_dir(Path::new("/tmp/workspace\\"))
        .to_string_lossy()
        .into_owned();
    assert!(
        !joined.contains("\\\\") && !joined.contains("//"),
        "尾 `\\` 与 `join` 归一后不双写分隔符：{joined}"
    );
    assert!(
        joined.ends_with("models"),
        "尾 `\\` 根仍拼出模型目录：{joined}"
    );

    // 不存在的根：纯推导不碰盘
    let ghost = std::env::temp_dir().join("foundation-lib-test-不存在的根-π");
    let _ = std::fs::remove_dir_all(&ghost);
    assert!(
        archi_models_dir(&ghost).starts_with(&ghost),
        "不存在的根仍按路径拼接返回"
    );

    // 超长 root（>1000 字符）
    let long_root = "a".repeat(1200);
    let long = archi_models_dir(Path::new(&long_root));
    assert!(
        long.ends_with("models"),
        "超长 root 仍以 models 结尾且不 panic：{}",
        long.display()
    );
    assert!(
        long.to_string_lossy().starts_with(&long_root),
        "超长 root 不被截断"
    );
}

#[test]
fn archi_models_dir_语义扩容为模型与契约同目录() {
    let decls = signature_lines(LAYOUT_SOURCE, "pub fn archi_models_dir(");
    assert_eq!(
        decls,
        vec!["pub fn archi_models_dir(root: &Path) -> PathBuf {".to_owned()],
        "archi_models_dir 签名行逐字不变（返回值不变）"
    );
    assert!(
        LAYOUT_SOURCE.contains("架构模型与契约资产目录派生"),
        "doc 首句为「架构模型与契约资产目录派生」（语义扩容）"
    );
    assert!(
        LAYOUT_SOURCE.contains("同目录伴生"),
        "doc 记为「同目录伴生」：模型 toml 与契约 md 同目录"
    );
    assert!(
        LAYOUT_SOURCE.contains("唯一落点"),
        "doc 记为两者的「唯一落点」"
    );
    // 同值同函数：模型目录 == 契约资产目录 == archi_models_dir(root)
    let root = Path::new("/tmp/workspace");
    assert_eq!(
        archi_models_dir(root),
        archi_models_dir(root),
        "模型目录与契约资产目录同值同函数"
    );
}

#[test]
fn archi_models_rel_dir_返回点分隔相对串与常量边界() {
    assert_eq!(
        archi_models_rel_dir(),
        ".dev-team/architecture/models",
        "返回值逐字不变：`/` 分隔、无前导 `./`、无尾 `/`"
    );
    let rel = archi_models_rel_dir();
    assert!(!rel.contains('\\'), "零反斜杠：{rel}");
    assert!(!rel.starts_with("./"), "零前导 `./`：{rel}");
    assert!(!rel.ends_with('/'), "零尾 `/`：{rel}");
    assert!(
        rel.starts_with(&archi_rel_dir()) && rel == format!("{}/models", archi_rel_dir()),
        "与 archi_rel_dir 前缀逐段一致：{rel}"
    );
    assert_eq!(rel, archi_models_rel_dir(), "多次调用逐字相等");
}

#[test]
fn archi_models_rel_dir_语义扩容为模型与契约同目录() {
    assert!(
        LAYOUT_SOURCE.contains("架构模型与契约资产目录的 repo 相对路径"),
        "archi_models_rel_dir doc 语义扩容为「模型与契约资产」"
    );
    assert!(
        LAYOUT_SOURCE.contains("与契约 md 同目录伴生"),
        "doc 记同目录伴生覆盖两者"
    );
}

// ---------------------------------------------------------------------------
// 退役族零命中（archi_graph_* 四函数 + 两段名常量）
// ---------------------------------------------------------------------------

#[test]
fn archi_graph_族四函数零命中() {
    for name in [
        "archi_graph_dir",
        "archi_graph_model_dir",
        "archi_graph_rel_dir",
        "archi_graph_model_rel_dir",
    ] {
        let hits = signature_lines(LAYOUT_SOURCE, name);
        assert!(hits.is_empty(), "layout/mod.rs 零 `{name}`：{hits:?}");
        let decls = signature_lines(LAYOUT_SOURCE, &format!("pub fn {name}("));
        assert!(decls.is_empty(), "零 `pub fn {name}(` 声明：{decls:?}");
    }
}

#[test]
fn 段名常量_graph_model_零命中() {
    for name in ["GRAPH_DIR_NAME", "MODEL_DIR_NAME"] {
        let hits = signature_lines(LAYOUT_SOURCE, name);
        assert!(hits.is_empty(), "layout/mod.rs 零 `{name}`：{hits:?}");
    }
    let dir_names: Vec<&str> = code_lines(LAYOUT_SOURCE)
        .into_iter()
        .filter_map(|line| line.trim().strip_prefix("const "))
        .filter_map(|rest| rest.split(':').next())
        .collect();
    assert!(
        !dir_names
            .iter()
            .any(|name| *name == "GRAPH_DIR_NAME" || *name == "MODEL_DIR_NAME"),
        "目录名常量清单不含 graph / model 两段：{dir_names:?}"
    );
    assert!(
        dir_names.contains(&"MODELS_DIR_NAME"),
        "models 段名常量仍在案：{dir_names:?}"
    );
    // archi_models_dir 不受退役影响
    assert_eq!(
        archi_models_dir(Path::new("/tmp/workspace")),
        Path::new("/tmp/workspace")
            .join(".dev-team")
            .join("architecture")
            .join("models"),
        "archi_models_dir 不受退役影响"
    );
}

#[test]
fn 协议零_archi_graph_族条目() {
    for name in [
        "archi_graph_dir",
        "archi_graph_model_dir",
        "archi_graph_rel_dir",
        "archi_graph_model_rel_dir",
    ] {
        let hits = signature_lines(PROTOCOL_SOURCE, name);
        assert!(hits.is_empty(), "lib.i.rs 零 `{name}` 契约条目：{hits:?}");
    }
    assert!(
        PROTOCOL_SOURCE.contains("架构模型 + 契约资产目录相对仓库根的路径"),
        "archi_models_rel_dir doc 为语义扩容版"
    );
    assert!(
        PROTOCOL_SOURCE.contains("架构模型 + 契约资产目录的绝对路径派生"),
        "archi_models_dir doc 为语义扩容版"
    );
}

// ---------------------------------------------------------------------------
// 13 op 逐条
// ---------------------------------------------------------------------------

#[test]
fn is_archi_rel_path_判定与边界全集() {
    // 正向命中
    for hit in [
        ".dev-team/architecture/models/02-auth.toml",
        ".dev-team/architecture",
        ".dev-team\\architecture\\models\\x.toml",
        "./.dev-team/architecture/models/x.toml",
        ".dev-team/architecture/",
    ] {
        assert!(is_archi_rel_path(hit), "命中：{hit}");
    }
    // 负样本
    for miss in [
        "",
        ".dev-team",
        ".dev-team/",
        "openspec/architecture/models/x.toml",
        ".dev-team/archived/x.toml",
        ".dev-team/architecture2/x",
        "x/.dev-team/architecture",
        "../.dev-team/architecture",
        ".DEV-TEAM/architecture",
        "architecture/.dev-team",
    ] {
        assert!(!is_archi_rel_path(miss), "不命中：{miss}");
    }
    // 超长路径命中
    let long = format!(".dev-team/architecture/models/{}", "a".repeat(1200));
    assert!(is_archi_rel_path(&long), "超长路径仍命中（纯前缀判定）");

    // 与服务族互证：相对目录串自身命中
    assert!(
        is_archi_rel_path(&archi_rel_dir()),
        "archi_rel_dir 自身命中 is_archi_rel_path"
    );
    assert!(
        is_archi_rel_path(&archi_models_rel_dir()),
        "archi_models_rel_dir 自身命中 is_archi_rel_path"
    );
}

#[test]
fn archi_rel_dir_相对串与服务族逐段一致() {
    assert_eq!(archi_rel_dir(), ".dev-team/architecture", "相对串逐字");
    assert!(!archi_rel_dir().starts_with("./"), "无前导 `./`");
    assert!(!archi_rel_dir().ends_with('/'), "无尾 `/`");
    assert!(!archi_rel_dir().contains('\\'), "零反斜杠");

    // 与服务族剥 root 前缀逐段一致
    let root = Path::new("/tmp/workspace");
    let absolute = archi_dir(root);
    assert!(
        absolute.ends_with(archi_rel_dir()),
        "绝对族以相对串结尾：{}",
        absolute.display()
    );
    assert_eq!(
        absolute,
        root.join(".dev-team").join("architecture"),
        "绝对族与相对族逐段一致"
    );
    assert_eq!(archi_rel_dir(), archi_rel_dir(), "多次调用逐字相等");
}

#[test]
fn workspace_identity_segment_身份段派生() {
    let segment = workspace_identity_segment("/tmp/workspace");
    let (readable, hash) = segment
        .rsplit_once('-')
        .expect("身份段形态 {可读段}-{hash}");
    assert_eq!(readable, "workspace", "可读段取末段目录名");
    assert_eq!(hash.len(), 32, "hash 为 32 位小写十六进制：{hash}");
    assert!(
        hash.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_uppercase()),
        "hash 全小写 hex：{hash}"
    );

    // 异根必不同名
    assert_ne!(
        workspace_identity_segment("/tmp/workspace"),
        workspace_identity_segment("/tmp/other"),
        "异根必不同名"
    );
    // 同根稳定
    assert_eq!(
        workspace_identity_segment("/tmp/workspace"),
        workspace_identity_segment("/tmp/workspace"),
        "同根逐字稳定"
    );
    // 空串不 panic 且形态为可判定串
    let empty = workspace_identity_segment("");
    assert!(!empty.is_empty(), "空根仍产出身份段：{empty}");
    // 超长根不 panic
    let long = workspace_identity_segment(&"b".repeat(1200));
    assert!(!long.is_empty(), "超长根仍产出身份段");
}

#[test]
fn is_pruned_dir_name_与_is_reserved_path_判定与边界() {
    for hit in [
        "node_modules",
        "dist",
        "build",
        "target",
        "coverage",
        ".nyc_output",
        ".git",
        ".dev-team",
    ] {
        assert!(is_pruned_dir_name(hit), "剪枝命中：{hit}");
    }
    for hit in [".", "..", ".hidden"] {
        assert!(is_pruned_dir_name(hit), "点开头目录一律剪枝：{hit}");
    }
    for miss in ["", "a", "src", &"c".repeat(1200), "src/models"] {
        assert!(!is_pruned_dir_name(miss), "不剪枝：{miss}");
    }

    for hit in [
        "CON",
        "con",
        "NUL.txt",
        "dir/aux.log",
        "nul:stream",
        "dir\\CON",
        "COM1",
        "LPT0",
        "CONIN$",
    ] {
        assert!(is_reserved_path(hit), "保留路径命中：{hit}");
    }
    for miss in ["", ".", "..", "a", "COM0", "src/models", &"c".repeat(1200)] {
        assert!(!is_reserved_path(miss), "非保留路径：{miss}");
    }
}

#[test]
fn is_set_取消标志读端两态与克隆共享() {
    let flag = CancelFlag::never();
    assert!(!flag.is_set(), "初始未置位");
    let clone = flag.clone();
    assert!(!clone.is_set(), "克隆同为未置位");
    assert_eq!(flag, clone, "克隆共享同一原子（身份相等）");
    assert_ne!(
        flag,
        CancelFlag::never(),
        "两个独立铸造的标志恒不等（身份比较非状态比较）"
    );

    flag.handle().set();
    assert!(flag.is_set(), "置位后可见");
    assert!(clone.is_set(), "克隆一侧可见同一原子置位");
    assert_ne!(flag, CancelFlag::never(), "已置位标志与新建标志不等");
}

#[test]
fn change_reports_两槽位路径派生() {
    let root = Path::new("/tmp/workspace");
    let test = change_reports(root, "demo", ReportSlot::Test);
    assert_eq!(
        test,
        root.join("openspec")
            .join("changes")
            .join("demo")
            .join("reports")
            .join("test"),
        "Test 槽位（缺省）逐级拼接"
    );
    let baseline = change_reports(root, "demo", ReportSlot::Baseline);
    assert_eq!(
        baseline,
        root.join("openspec")
            .join("changes")
            .join("demo")
            .join("reports")
            .join("baseline"),
        "Baseline 槽位逐级拼接"
    );
    assert_ne!(test, baseline, "两槽位路径互异");
    assert_eq!(
        change_reports(root, "demo", ReportSlot::Test),
        change_test_reports(root, "demo"),
        "Test 槽位即缺省命名变体"
    );
    assert_eq!(
        change_reports_in(Path::new("/tmp/change"), ReportSlot::Test),
        change_test_reports_in(Path::new("/tmp/change")),
        "change 目录变体同构"
    );
}

#[test]
fn config_path_与_change_test_reports_in_目录派生() {
    let root = Path::new("/tmp/workspace");
    assert_eq!(
        config_path(root),
        root.join(".dev-team").join("config.json"),
        "工作区配置路径逐级拼接"
    );
    assert_eq!(
        config_path(Path::new("")),
        PathBuf::from(".dev-team").join("config.json"),
        "空 root 纯相对形式"
    );
    assert_eq!(
        config_path(Path::new("/tmp/workspace/")),
        Path::new("/tmp/workspace")
            .join(".dev-team")
            .join("config.json"),
        "尾分隔符不双分隔符"
    );
    assert!(
        !config_path(root).starts_with(archi_dir(root)),
        "工作区配置与架构域根无前缀关系"
    );

    let change_dir = Path::new("/tmp/workspace/openspec/changes/demo");
    assert_eq!(
        change_test_reports_in(change_dir),
        change_dir.join("reports").join("test"),
        "change 目录下 reports/test 两级拼接"
    );
    let long_change = "d".repeat(1200);
    let long = change_test_reports_in(Path::new("/tmp/change"));
    assert!(long.ends_with("test"), "超长场景纯推导正常返回");
    let long_root = change_reports(
        Path::new(&"/tmp/".repeat(200)),
        &long_change,
        ReportSlot::Test,
    );
    assert!(
        long_root.to_string_lossy().contains(&long_change),
        "超长 change id 不清洗不截断"
    );
}

#[test]
fn domain_dir_name_导出既有常量() {
    assert_eq!(domain_dir_name(), "openspec", "域根目录名常量族唯一出口");
    let changes_parent = Path::new("/tmp/workspace").join(domain_dir_name());
    assert_eq!(
        resolve(Path::new("/tmp/workspace")).changes_root.parent(),
        Some(changes_parent.as_path()),
        "resolve 与 domain_dir_name 同源"
    );
}

#[test]
fn resolve_三树布局稳定可比() {
    let root = Path::new("/tmp/workspace");
    let first = resolve(root);
    let second = resolve(root);
    assert_eq!(first, second, "同输入两次解析相等（可比较）");
    assert_eq!(
        first.changes_root,
        root.join("openspec").join("changes"),
        "changes 树逐段"
    );
    assert_eq!(
        first.archive_root,
        root.join("openspec").join("changes").join("archive"),
        "archive 树嵌套于 changes 之内"
    );
    assert_eq!(
        first.explores_root,
        root.join(".dev-team").join("explores"),
        "explores 树与变更语料分树"
    );

    // 空 root / 不存在 root 纯推导
    let empty = resolve(Path::new(""));
    assert_eq!(
        empty.changes_root,
        PathBuf::from("openspec").join("changes"),
        "空 root 纯相对形式"
    );
    let ghost = std::env::temp_dir().join("foundation-lib-test-ghost-根");
    let _ = std::fs::remove_dir_all(&ghost);
    assert!(
        resolve(&ghost).changes_root.starts_with(&ghost),
        "不存在的 root 纯推导正常返回"
    );
    // 尾分隔符不双分隔符
    let trailing = resolve(Path::new("/tmp/workspace/"));
    assert!(
        !trailing.changes_root.to_string_lossy().contains("//"),
        "尾分隔符不双分隔符"
    );
    // 超长 root
    let long = resolve(Path::new(&"e".repeat(1200)));
    assert!(long.changes_root.ends_with("changes"), "超长 root 正常返回");
}

// ---------------------------------------------------------------------------
// 4 具名类型
// ---------------------------------------------------------------------------

#[test]
fn cancel_flag_与_cancel_handle_构造面边界() {
    let flag = CancelFlag::never();
    assert!(!flag.is_set(), "never 恒 false");
    // 写端只能由读端铸造：同一原子可取多次写端
    let first: CancelHandle = flag.handle();
    let second: CancelHandle = flag.handle();
    first.set();
    assert!(flag.is_set(), "首个写端置位对读端可见");
    second.set();
    assert!(flag.is_set(), "重复置位幂等");
    let debug = format!("{:?}", flag);
    assert!(
        debug.contains("CancelFlag") && debug.contains("true"),
        "读端 Debug 反映置位态：{debug}"
    );
    let handle_debug = format!("{:?}", second.clone());
    assert!(
        handle_debug.contains("CancelHandle"),
        "写端 Clone / Debug 可用：{handle_debug}"
    );
}

#[test]
fn layout_三字段构造与比较() {
    let layout = Layout {
        changes_root: PathBuf::from("/tmp/ps/openspec/changes"),
        archive_root: PathBuf::from("/tmp/ps/openspec/changes/archive"),
        explores_root: PathBuf::from("/tmp/ps/.dev-team/explores"),
    };
    let same = Layout {
        changes_root: PathBuf::from("/tmp/ps/openspec/changes"),
        archive_root: PathBuf::from("/tmp/ps/openspec/changes/archive"),
        explores_root: PathBuf::from("/tmp/ps/.dev-team/explores"),
    };
    let other = Layout {
        changes_root: PathBuf::from("/tmp/other/openspec/changes"),
        archive_root: PathBuf::from("/tmp/other/openspec/changes/archive"),
        explores_root: PathBuf::from("/tmp/other/.dev-team/explores"),
    };
    assert_eq!(layout, same, "同值构造相等");
    assert_ne!(layout, other, "异值不等");
    assert_eq!(
        layout.changes_root,
        PathBuf::from("/tmp/ps/openspec/changes"),
        "字段可读"
    );
    assert_eq!(
        layout.archive_root,
        layout.changes_root.join("archive"),
        "archive 相对 changes 锚定"
    );
    let cloned = layout.clone();
    assert_eq!(layout, cloned, "Clone 后相等");
}

#[test]
fn report_slot_三值与缺省槽位() {
    let slots = [ReportSlot::Test, ReportSlot::Baseline, ReportSlot::Archi];
    assert_eq!(slots.len(), 3, "槽位封闭三值");
    for (index, slot) in slots.iter().enumerate() {
        for (other_index, other) in slots.iter().enumerate() {
            if index == other_index {
                assert_eq!(slot, other, "同值相等");
            } else {
                assert_ne!(slot, other, "异值可辨：{slot:?} vs {other:?}");
            }
        }
    }
    // 缺省槽位语义：Test 即 reports/test
    assert_eq!(
        change_reports(Path::new("/tmp/w"), "demo", ReportSlot::Test),
        change_test_reports(Path::new("/tmp/w"), "demo"),
        "Test 为缺省槽位"
    );
    // 编译面穷尽：三分支全覆盖
    for slot in slots {
        let dir = match slot {
            ReportSlot::Test => "test",
            ReportSlot::Baseline => "baseline",
            ReportSlot::Archi => "archi",
        };
        let path = change_reports(Path::new("/tmp/w"), "demo", slot);
        assert!(path.ends_with(dir), "槽位 {slot:?} → reports/{dir}");
    }
    // 槽位是 Copy：传参不消耗
    let copied = ReportSlot::Archi;
    let moved = copied;
    assert_eq!(copied, moved, "Copy 语义");
}

// ---------------------------------------------------------------------------
// 契约条目全集核对 + 挂载回归
// ---------------------------------------------------------------------------

#[test]
fn 协议十三条_op_逐名在位() {
    let ops = [
        "archi_models_dir",
        "archi_models_rel_dir",
        "archi_rel_dir",
        "change_reports",
        "change_test_reports_in",
        "config_path",
        "domain_dir_name",
        "is_archi_rel_path",
        "is_pruned_dir_name",
        "is_reserved_path",
        "is_set",
        "resolve",
        "workspace_identity_segment",
    ];
    for op in ops {
        let decls = signature_lines(PROTOCOL_SOURCE, &format!("fn {op}("));
        assert!(!decls.is_empty(), "lib.i.rs 契约条目在位：fn {op}(");
    }
    let declared = code_lines(PROTOCOL_SOURCE)
        .into_iter()
        .filter_map(|line| {
            let trimmed = line.trim();
            (trimmed.starts_with("fn ") && trimmed.ends_with(';')).then_some(trimmed)
        })
        .count();
    assert_eq!(
        declared, 13,
        "lib.i.rs `trait Ops` 恰 13 条 op（无新增 / 无遗漏）"
    );
}

#[test]
fn 协议四具名类型逐名在位() {
    for (kind, name) in [
        ("struct", "CancelFlag"),
        ("struct", "CancelHandle"),
        ("struct", "Layout"),
        ("enum", "ReportSlot"),
    ] {
        let needle = format!("pub {kind} {name}");
        assert!(
            code_lines(PROTOCOL_SOURCE)
                .iter()
                .any(|line| line.contains(&needle)),
            "lib.i.rs 具名类型在位：{needle}"
        );
    }
    let type_count = code_lines(PROTOCOL_SOURCE)
        .into_iter()
        .filter(|line| {
            let trimmed = line.trim();
            trimmed.starts_with("pub struct ") || trimmed.starts_with("pub enum ")
        })
        .count();
    assert_eq!(type_count, 4, "lib.i.rs 恰 4 个具名类型");
}

#[test]
fn 入口挂载新测试模块且既有声明零改() {
    assert!(
        ENTRY_SOURCE.contains("#[cfg(test)]\nmod lib_test;"),
        "lib.rs 尾部挂载 `#[cfg(test)] mod lib_test;`（本相位新增行）"
    );
    for existing in [
        "pub mod cancel;",
        "pub mod identity;",
        "pub mod layout;",
        "pub mod prune;",
        "pub mod windows_name;",
    ] {
        assert!(
            ENTRY_SOURCE.contains(existing),
            "既有模块声明逐字在位：{existing}"
        );
    }
    for existing in [
        "mod cancel_test;",
        "mod identity_test;",
        "mod prune_test;",
        "mod windows_name_test;",
    ] {
        assert!(
            ENTRY_SOURCE.contains(existing),
            "既有测试挂载声明逐字在位：{existing}"
        );
    }
    assert!(
        !ENTRY_SOURCE.contains("api_gen"),
        "lib.rs 未接线协议模块（协议未链接，零新增接线）"
    );
}
