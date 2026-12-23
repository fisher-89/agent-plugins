use std::path::{Path, PathBuf};

use agent::SessionInjections;
use serde_json::{json, Value};

use crate::sdk::mount::{definitions, EXPLORE_NOTE_TOOL, TOOL_NAMES};
use crate::sdk::sandbox::check;
use crate::sdk::tools::{execute, input_path};

fn tempdir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("sdk-tools-test-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败")
}

fn root_of(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().to_path_buf()
}

/// 以 root 内相对路径落盘（返回绝对路径供执行体消费）。
fn write_rel(root: &Path, rel: &str, content: &str) -> PathBuf {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("相对路径应有父目录")).expect("创建父目录失败");
    std::fs::write(&path, content).expect("写文件失败");
    path
}

/// 定义面取用单点：挂载清单 → 定义列表（合法注入面直接取值，断言体无需再解 Result）。
fn defs(injections: &SessionInjections, prompt: &str) -> Vec<rig::completion::ToolDefinition> {
    definitions(injections, prompt)
        .expect("合法注入面")
        .into_iter()
        .map(|mount| mount.definition)
        .collect()
}

/// 源码自证读产品源文件（`CARGO_MANIFEST_DIR` 相对）。
fn source_of(relative: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative))
        .unwrap_or_else(|error| panic!("读取 {relative} 失败: {error}"))
}

// ---------------------------------------------------------------------------
// 七工具定义面（正向 + 封闭性边界）
// ---------------------------------------------------------------------------

#[test]
fn 定义清单恰为七工具且名称_描述_schema齐全() {
    let defs = defs(&SessionInjections::default(), "");
    assert_eq!(defs.len(), 7, "恰为七工具（bash 入册后的封闭清单）");
    let names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();
    assert_eq!(names, TOOL_NAMES.to_vec(), "定义面与 TOOL_NAMES 同源同序");
    for def in defs.iter() {
        assert!(!def.description.is_empty(), "{} 描述非空", def.name);
        assert_eq!(
            def.parameters["type"],
            json!("object"),
            "{} 入参为 JSON schema object",
            def.name
        );
        assert!(
            def.parameters["properties"].is_object(),
            "{} 声明入参属性",
            def.name
        );
        assert!(
            def.parameters["required"]
                .as_array()
                .expect("required 数组")
                .iter()
                .all(Value::is_string),
            "{} required 为字符串数组",
            def.name
        );
    }
    // 关键入参形状抽查：glob 无 path 字段（pattern 驱动），其余六工具 path 必填
    let glob = defs
        .iter()
        .find(|def| def.name == "glob")
        .expect("glob 定义");
    assert!(glob.parameters["properties"]["pattern"].is_object());
    assert!(
        glob.parameters["properties"].get("path").is_none(),
        "glob 无 path 字段"
    );
    for name in ["read", "grep", "ls", "write", "edit"] {
        let def = defs.iter().find(|def| def.name == name).expect("定义在场");
        assert!(
            def.parameters["required"]
                .as_array()
                .expect("required 数组")
                .iter()
                .any(|value| value == "path"),
            "{name} 的 path 必填"
        );
    }
    let bash = defs
        .iter()
        .find(|def| def.name == "bash")
        .expect("bash 定义在场");
    let bash_required = bash.parameters["required"]
        .as_array()
        .expect("bash required 数组");
    assert!(
        bash_required.iter().any(|value| value == "command"),
        "bash 的 command 必填"
    );
    assert!(
        bash_required.iter().all(|value| value != "timeout_ms"),
        "bash 的 timeout_ms 可选（不入 required）"
    );
    assert!(
        bash.parameters["properties"]["timeout_ms"].is_object(),
        "bash 声明 timeout_ms 属性"
    );
    assert!(
        bash.parameters["properties"]["command"]["type"] == json!("string"),
        "bash 的 command 为字符串"
    );
    // 意图闸的必填面：`intent` 在场、为字符串、入 required；长度键一律缺席
    assert!(
        bash.parameters["properties"]["intent"].is_object(),
        "bash 声明 intent 属性: {}",
        bash.parameters["properties"]
    );
    assert_eq!(
        bash.parameters["properties"]["intent"]["type"],
        json!("string"),
        "intent 为字符串"
    );
    assert!(
        bash_required.iter().any(|value| value == "intent"),
        "bash 的 intent 必填: {bash_required:?}"
    );
    assert_eq!(
        bash_required.len(),
        2,
        "required 恰两值（command + intent）: {bash_required:?}"
    );
    for banned in ["maxLength", "minLength", "pattern", "enum"] {
        assert!(
            bash.parameters["properties"]["intent"]
                .get(banned)
                .is_none(),
            "intent 不得带 {banned}（长度不可升为协议约束）"
        );
    }

    // read schema：offset / limit 在场且描述承载截断语义
    let read = defs
        .iter()
        .find(|def| def.name == "read")
        .expect("read 定义");
    for field in ["offset", "limit"] {
        assert!(
            read.parameters["properties"][field].is_object(),
            "read 声明 {field} 属性"
        );
    }
    let read_desc = format!(
        "{} {}",
        read.description, read.parameters["properties"]["limit"]["description"]
    );
    assert!(
        read_desc.contains("2000") && read_desc.contains("截断") && read_desc.contains("offset"),
        "read 定义含 offset/limit 描述与截断语义（翻页口径）: {read_desc}"
    );

    // grep schema：context 参数在场、pattern 描述改正则口径
    let grep = defs
        .iter()
        .find(|def| def.name == "grep")
        .expect("grep 定义");
    assert!(
        grep.parameters["properties"]["context"].is_object(),
        "grep 声明 context 属性"
    );
    let grep_pattern_desc = grep.parameters["properties"]["pattern"]["description"]
        .as_str()
        .expect("pattern 描述");
    assert!(
        grep_pattern_desc.contains("正则"),
        "pattern 描述改正则口径（regex 语义）: {grep_pattern_desc}"
    );
    assert!(
        !TOOL_NAMES.contains(&"Bash"),
        "封闭清单精确匹配（大小写变体不在册）"
    );
}

// ---------------------------------------------------------------------------
// read 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn read返回中文与emoji保真() {
    let dir = tempdir("read-ok");
    let root = root_of(&dir);
    let path = write_rel(&root, "note.md", "第一行 中文\nsecond line 🎉\n第三行");

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功");
    let mut lines = output.lines();
    let first = lines.next().expect("首行");
    assert!(first.contains("第一行 中文"), "内容保真: {first}");
    for line in lines {
        assert!(
            line.contains("second line 🎉") || line.contains("第三行"),
            "{line}"
        );
    }
}

#[tokio::test]
async fn read_offset与limit截取行区间() {
    let dir = tempdir("read-window");
    let root = root_of(&dir);
    let path = write_rel(&root, "rows.txt", "一\n二\n三\n四\n五");

    // offset 1 起始：从第 2 行起取 2 行
    let output = execute(
        &root,
        "read",
        &json!({ "path": path, "offset": 2, "limit": 2 }),
    )
    .await
    .expect("读取成功");
    assert!(
        output.contains("二") && output.contains("三"),
        "实际: {output}"
    );
    assert!(
        !output.contains("一") && !output.contains("四"),
        "窗口外行不出现: {output}"
    );

    // 越界区间：不 panic，返回空区间占位
    let empty = execute(&root, "read", &json!({ "path": path, "offset": 99 })).await;
    assert!(empty.is_ok(), "越界区间显式占位不炸: {empty:?}");
}

#[tokio::test]
async fn read文件不存在返回is_error内容_root外路径可读() {
    let dir = tempdir("read-err");
    let root = root_of(&dir);
    let outside = tempdir("read-err-outside");
    let outside_file = outside.path().join("secret.txt");
    std::fs::write(&outside_file, "外部").expect("写外部文件");

    // 文件不存在 → Err(String)（is_error ToolResult 的内容来源）
    let missing = execute(&root, "read", &json!({ "path": root.join("no-such.txt") }))
        .await
        .expect_err("缺失文件必须 Err");
    assert!(missing.contains("读取失败"), "实际: {missing}");

    // root 外路径 → 只读工具不受工作区限制：经 resolve 解析后直读
    let input = json!({ "path": outside_file });
    let raw = input_path("read", &input).expect("path 字段在场");
    let resolved = crate::sdk::sandbox::resolve(&root, raw);
    let output = execute(&root, "read", &json!({ "path": resolved }))
        .await
        .expect("root 外路径读取成功");
    assert!(output.contains("外部"), "root 外文件内容可读: {output}");
}

// ---------------------------------------------------------------------------
// read：2000 行截断 + 翻页（AC-3 工具质量半边）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn read超2000行截断尾部留痕且offset翻页取回后续窗口() {
    let dir = tempdir("read-paginate");
    let root = root_of(&dir);
    // 短行 fixture：2000 行输出体积须低于 L1 单结果 30KB 上限（行截断半边
    // 独立可考，不被字节上限先行截断）
    let body: String = (1..=2001).map(|line| format!("L{line}\n")).collect();
    let path = write_rel(&root, "big.txt", &body);

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.len(),
        2001,
        "前 2000 行 + 1 行尾部留痕: {}",
        lines.len()
    );
    assert!(output.contains("L2000"), "第 2000 行在场: {output}");
    assert!(!output.contains("L2001"), "第 2001 行不在本段窗口");
    let tail = lines.last().expect("尾部留痕");
    assert!(
        tail.contains("已截断") && tail.contains("offset=2001"),
        "尾部留痕指明翻页 offset: {tail}"
    );

    // offset 翻页：取回第 2001 行窗口
    let paged = execute(&root, "read", &json!({ "path": path, "offset": 2001 }))
        .await
        .expect("翻页读取成功");
    assert!(paged.contains("L2001"), "offset 翻页取回后续窗口: {paged}");
    assert!(!paged.contains("L2000"), "翻页窗口不含前段行: {paged}");
}

#[tokio::test]
async fn read恰2000行不截断无留痕() {
    let dir = tempdir("read-exact");
    let root = root_of(&dir);
    let body: String = (1..=2000).map(|line| format!("L{line}\n")).collect();
    let path = write_rel(&root, "exact.txt", &body);

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 2000, "恰阈值全量返回");
    assert!(output.contains("L2000"), "末行在场（恰阈值过）: {output}");
    assert!(!output.contains("已截断"), "恰 2000 行无截断留痕");
}

#[tokio::test]
async fn readlimit缺省与显式2000行为一致() {
    let dir = tempdir("read-limit");
    let root = root_of(&dir);
    let body: String = (1..=2500).map(|line| format!("L{line}\n")).collect();
    let path = write_rel(&root, "long.txt", &body);

    let default_read = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("缺省读取成功");
    let explicit_read = execute(&root, "read", &json!({ "path": path, "limit": 2000 }))
        .await
        .expect("显式 limit 读取成功");

    assert_eq!(
        default_read, explicit_read,
        "缺省与显式 limit=2000 行为一致（缺省即上限口径，未触发大文件预览）"
    );
    assert!(default_read.contains("已截断"), "超限文件两形态均留痕");
}

// ---------------------------------------------------------------------------
// read：大文件预览（未给 offset / limit 且体量超阈值 → 前 100 行 + 分页提示）
// ---------------------------------------------------------------------------

/// 构造超 [`LARGE_FILE_BYTES`] 的行式文本（每行 200 字节，600 行 ≈ 120KB）。
fn large_file_body(lines: usize) -> String {
    (1..=lines).map(|line| format!("L{line:<199}\n")).collect()
}

#[tokio::test]
async fn read大文件未给分页参数时只预览前100行并提示分页() {
    let dir = tempdir("read-large-preview");
    let root = root_of(&dir);
    let body = large_file_body(600);
    assert!(body.len() as u64 > 100 * 1024, "fixture 越过大文件阈值");
    let path = write_rel(&root, "large.txt", &body);

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功");

    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.len(),
        101,
        "前 100 行 + 1 行预览留痕: {}",
        lines.len()
    );
    assert!(output.contains("L100"), "第 100 行在场");
    assert!(!output.contains("L101"), "第 101 行不在预览窗口");
    let tail = lines.last().expect("留痕尾行");
    assert!(
        tail.contains("大文件预览") && tail.contains("共 600 行"),
        "尾行明示总行数与预览语义: {tail}"
    );
    assert!(
        tail.contains("offset") && tail.contains("limit"),
        "尾行提示分页参数: {tail}"
    );
}

#[tokio::test]
async fn read大文件显式offset或limit时按调用方窗口读取() {
    let dir = tempdir("read-large-explicit");
    let root = root_of(&dir);
    let path = write_rel(&root, "large.txt", &large_file_body(600));

    // 显式 offset + limit：按调用方窗口读（预览收窄不生效；窗口 200 行约
    // 40KB，落在 L1 单结果上限内，不被字节层先行截断）
    let paged = execute(
        &root,
        "read",
        &json!({ "path": path, "offset": 300, "limit": 200 }),
    )
    .await
    .expect("翻页读取成功");
    assert!(paged.contains("L300"), "翻页起点行在场");
    assert!(paged.contains("L499"), "翻页窗口到达第 499 行");
    assert!(!paged.contains("L500"), "窗口外行不出现");
    assert!(!paged.contains("大文件预览"), "显式 offset 不走预览分支");

    // 显式 limit：从第 1 行起取 200 行（> 预览行数但 < 文件行数，窗口体量落在
    // L1 单结果上限内）
    let windowed = execute(&root, "read", &json!({ "path": path, "limit": 200 }))
        .await
        .expect("显式窗口读取成功");
    assert!(windowed.contains("L200"), "显式 limit 覆盖到第 200 行");
    assert!(!windowed.contains("L201"), "窗口外行不出现");
    assert!(!windowed.contains("大文件预览"), "显式 limit 不走预览分支");
}

#[tokio::test]
async fn read小文件未给分页参数时维持整读不回退为预览() {
    let dir = tempdir("read-small-whole");
    let root = root_of(&dir);
    // 高于预览触发的行数（>150 行）但体量远低于 100KB
    let body: String = (1..=150).map(|line| format!("L{line}\n")).collect();
    let path = write_rel(&root, "small.txt", &body);

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功");
    assert!(output.contains("L150"), "小文件整读到底: {output}");
    assert!(!output.contains("大文件预览"), "未过大文件阈值不预览");
}

// ---------------------------------------------------------------------------
// grep 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn grep多行多命中逐行返回且携路径行号() {
    let dir = tempdir("grep-ok");
    let root = root_of(&dir);
    let path = write_rel(
        &root,
        "code.rs",
        "fn main() {}\nlet 线索 = 1;\nfn helper() {}\n// 无关行\nlet 线索二 = 2;",
    );

    let output = execute(&root, "grep", &json!({ "path": path, "pattern": "fn " }))
        .await
        .expect("grep 成功");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 2, "两处命中逐行返回: {output}");
    let first = lines[0];
    let second = lines[1];
    assert!(
        first.contains("1: fn main() {}"),
        "携路径:行号: 内容 — {first}"
    );
    assert!(second.contains("3: fn helper() {}"), "{second}");
}

#[tokio::test]
async fn grep无命中与空文件返回非错误占位() {
    let dir = tempdir("grep-edge");
    let root = root_of(&dir);
    let path = write_rel(
        &root,
        "text.txt",
        "包含 正则元字符 (.) 与 emoji 🎉 的行\n普通行",
    );
    let empty_path = write_rel(&root, "empty.txt", "");

    // 无命中：空清单语义（非错误的占位文案）
    let none = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": "不存在的串" }),
    )
    .await
    .expect("无命中非错误");
    assert!(none.contains("无匹配行"), "实际: {none}");

    // 空文件：零命中非错误
    let on_empty = execute(
        &root,
        "grep",
        &json!({ "path": empty_path, "pattern": "任意" }),
    )
    .await
    .expect("空文件非错误");
    assert!(on_empty.contains("无匹配行"));

    // 空 pattern：显式拒绝（非静默全行匹配）
    assert!(
        execute(&root, "grep", &json!({ "path": path, "pattern": "" }))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn grep正则语义匹配替换子串字面_中文与emoji行内容保真() {
    let dir = tempdir("grep-regex");
    let root = root_of(&dir);
    let path = write_rel(
        &root,
        "code.rs",
        "fn main() {}\nfn helper() {}\n// 无关行\n包含 正则元字符 (.) 与 emoji 🎉 的行",
    );

    // 正则通配：`fn.m` 以 `.` 通配命中（字面子串 "fn.m" 不在文中——翻转旧
    // 「元字符按子串字面语义」断言，元字符按正则解释）
    let wildcard = execute(&root, "grep", &json!({ "path": path, "pattern": "fn.m" }))
        .await
        .expect("正则命中");
    assert!(wildcard.contains("1: fn main() {}"), "{wildcard}");
    assert!(
        !wildcard.contains("fn helper"),
        "通配窗仅覆盖通配符位（helper 行不含 fn.m 形态）: {wildcard}"
    );

    // 元字符 pattern 按正则解释命中（`.` 通配任意单字符；字面 "正则(.)字"
    // 不在文中——翻转旧「元字符按子串字面语义」断言）
    let metachar = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": "正则(.)字" }),
    )
    .await
    .expect("正则语义命中");
    assert!(metachar.contains("4: "), "元字符行命中: {metachar}");

    // 中文与 emoji 行内容保真不变
    let emoji = execute(&root, "grep", &json!({ "path": path, "pattern": "🎉" }))
        .await
        .expect("emoji 命中");
    assert!(
        emoji.contains("包含 正则元字符 (.) 与 emoji 🎉 的行"),
        "命中行内容保真: {emoji}"
    );

    // 非法正则：显式 Err（不静默空匹配）
    let invalid = execute(&root, "grep", &json!({ "path": path, "pattern": "[" }))
        .await
        .expect_err("非法正则必须 Err");
    assert!(invalid.contains("非法正则"), "记因指明非法正则: {invalid}");
}

#[tokio::test]
async fn grep_context上下文行窗口合并去重且组间以分隔符隔离() {
    let dir = tempdir("grep-context");
    let root = root_of(&dir);
    // 命中位：第 2、3 行（相邻窗口合并）与第 7 行（独立组）
    let path = write_rel(&root, "lines.txt", "L1\nM1\nM2\nL4\nL5\nL6\nM3\n");

    // context=1：命中行 ± 1；相邻命中窗口合并去重（每行恰一次）；不连续组间 `--`
    let with_context = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": "M\\d", "context": 1 }),
    )
    .await
    .expect("context 命中成功");
    let shown = path.to_string_lossy().into_owned();
    let expected: Vec<String> = vec![
        format!("{shown}:1: L1"),
        format!("{shown}:2: M1"),
        format!("{shown}:3: M2"),
        format!("{shown}:4: L4"),
        "--".to_owned(),
        format!("{shown}:6: L6"),
        format!("{shown}:7: M3"),
    ];
    assert_eq!(
        with_context.lines().collect::<Vec<_>>(),
        expected,
        "窗口合并去重 + 组间 -- 分隔: {with_context}"
    );
    assert_eq!(with_context.matches("--").count(), 1, "恰一组分隔（两组）");

    // context 缺省 0：维持逐行口径（无上下文行、无分隔符）
    let bare = execute(&root, "grep", &json!({ "path": path, "pattern": "M\\d" }))
        .await
        .expect("缺省 context 命中成功");
    let bare_expected: Vec<String> = vec![
        format!("{shown}:2: M1"),
        format!("{shown}:3: M2"),
        format!("{shown}:7: M3"),
    ];
    assert_eq!(
        bare.lines().collect::<Vec<_>>(),
        bare_expected,
        "context 缺省 0 维持逐行口径: {bare}"
    );
}

#[tokio::test]
async fn grep单文件context为0时窗口退化为裸命中行() {
    let dir = tempdir("grep-context-zero");
    let root = root_of(&dir);
    let path = write_rel(&root, "tiny.txt", "甲\n乙\n丙\n");
    let output = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": "乙", "context": 0 }),
    )
    .await
    .expect("context=0 显式传参成功");
    let shown = path.to_string_lossy().into_owned();
    assert_eq!(
        output.lines().collect::<Vec<_>>(),
        vec![format!("{shown}:2: 乙")],
        "context=0 与缺省同口径"
    );
}

#[tokio::test]
async fn grep目录路径递归匹配跨层级文件() {
    let dir = tempdir("grep-dir");
    let root = root_of(&dir);
    let top = write_rel(&root, "top.txt", "无关\n线索 here");
    let inner = write_rel(&root, "sub/inner.md", "线索 one\n无关");
    let leaf = write_rel(&root, "sub/deep/leaf.rs", "fn 线索() {}");

    let output = execute(&root, "grep", &json!({ "path": root, "pattern": "线索" }))
        .await
        .expect("目录递归非错误");
    // 目录分支输出路径统一 `/` 分隔（与 glob 工具同口径），期望值同步归一
    let flat = |path: &PathBuf| path.to_string_lossy().replace('\\', "/");
    assert!(
        output.contains(&format!("{}:2: 线索 here", flat(&top))),
        "顶层文件命中: {output}"
    );
    assert!(
        output.contains(&format!("{}:1: 线索 one", flat(&inner))),
        "子目录命中: {output}"
    );
    assert!(
        output.contains(&format!("{}:1: fn 线索() {{}}", flat(&leaf))),
        "深层目录命中: {output}"
    );
}

#[tokio::test]
async fn grep目录递归跳过二进制且命中上限截断留痕() {
    let dir = tempdir("grep-dir-edge");
    let root = root_of(&dir);
    // 205 行全命中的单文件：命中数越过上限，截断到 200 并留痕
    write_rel(&root, "bulk.txt", &"命中行\n".repeat(205));
    // 非 UTF-8 二进制：静默跳过不中断（glob 字典序下 blob.bin 先于 bulk.txt）
    let binary = root.join("blob.bin");
    std::fs::write(&binary, [0xFF, 0xFE, 0x00, 0x80]).expect("写二进制失败");

    let output = execute(&root, "grep", &json!({ "path": root, "pattern": "命中行" }))
        .await
        .expect("二进制在场不中断");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 201, "200 命中 + 1 截断留痕: {output}");
    assert!(lines.last().expect("末行").contains("已截断"), "{output}");
}

#[tokio::test]
async fn grep目录无命中返回占位_缺失路径回落文件读取错误() {
    let dir = tempdir("grep-dir-none");
    let root = root_of(&dir);
    write_rel(&root, "plain.txt", "无关内容");

    let none = execute(
        &root,
        "grep",
        &json!({ "path": root, "pattern": "不存在串" }),
    )
    .await
    .expect("目录无命中非错误");
    assert!(none.contains("无匹配行"), "实际: {none}");

    // metadata 失败（缺失路径）回落单文件分支：显式读取错误语义保留
    let missing = execute(
        &root,
        "grep",
        &json!({ "path": root.join("no-such"), "pattern": "x" }),
    )
    .await
    .expect_err("缺失路径必须 Err");
    assert!(missing.contains("读取失败"), "实际: {missing}");
}

// ---------------------------------------------------------------------------
// glob 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn glob命中单层与跨目录模式且路径字典序() {
    let dir = tempdir("glob-ok");
    let root = root_of(&dir);
    write_rel(&root, "a.rs", "a");
    write_rel(&root, "sub/b.rs", "b");
    write_rel(&root, "src/app.ts", "app");
    write_rel(&root, "src/lib/util.ts", "util");

    // 单层模式
    let flat = execute(&root, "glob", &json!({ "pattern": "*.rs" }))
        .await
        .expect("glob 成功");
    assert!(
        flat.contains("a.rs") && !flat.contains("b.rs"),
        "单层不跨目录: {flat}"
    );

    // 跨目录模式（** 形态）
    let deep = execute(&root, "glob", &json!({ "pattern": "src/**/*.ts" }))
        .await
        .expect("跨目录 glob 成功");
    assert!(
        deep.contains("app.ts") && deep.contains("util.ts"),
        "{deep}"
    );

    // 字典序
    let all = execute(&root, "glob", &json!({ "pattern": "**/*.rs" }))
        .await
        .expect("全量 glob 成功");
    let a_index = all.find("a.rs").expect("a.rs 在场");
    let b_index = all.find("b.rs").expect("b.rs 在场");
    assert!(a_index < b_index, "路径字典序输出");
}

#[tokio::test]
async fn glob尾段裸双星归一化_直属与深层文件命中() {
    let dir = tempdir("glob-recursive");
    let root = root_of(&dir);
    write_rel(&root, "changes/x/explore.md", "goal");
    write_rel(&root, "changes/x/specs/a.md", "a");

    // 回归锚（archive-merge-first proposal 探测假阴性现场）：glob crate 尾段
    // 裸 `**` 原生只命中后代目录，直属文件被遍历层丢弃；归一化后两者入场
    let direct = execute(&root, "glob", &json!({ "pattern": "changes/x/**" }))
        .await
        .expect("尾段裸 ** glob 成功");
    assert!(
        direct.contains("explore.md") && direct.contains("specs/a.md"),
        "直属与深层文件均命中: {direct}"
    );

    // 裸 **（root 全域）同口径
    let bare = execute(&root, "glob", &json!({ "pattern": "**" }))
        .await
        .expect("裸 ** glob 成功");
    assert!(bare.contains("explore.md"), "裸 ** 含直属文件: {bare}");

    // 无匹配回显原始 pattern（非归一化形）
    let none = execute(&root, "glob", &json!({ "pattern": "no-such/**" }))
        .await
        .expect("无匹配非错误");
    assert!(
        none.contains("无匹配: no-such/**"),
        "回显原 pattern: {none}"
    );
}

#[tokio::test]
async fn glob无匹配返回非错误_空模式行为锁定不炸() {
    let dir = tempdir("glob-edge");
    let root = root_of(&dir);
    write_rel(&root, "only.txt", "x");

    let none = execute(&root, "glob", &json!({ "pattern": "*.rs" }))
        .await
        .expect("无匹配非错误");
    assert!(none.contains("无匹配"), "实际: {none}");

    // 空模式：不炸（行为锁定为非错误返回）
    let empty = execute(&root, "glob", &json!({ "pattern": "" })).await;
    assert!(empty.is_ok(), "空模式行为锁定不炸: {empty:?}");

    // 非法模式（非法字符序列）：显式 Err
    assert!(
        execute(&root, "glob", &json!({ "pattern": "[" }))
            .await
            .is_err(),
        "非法 glob 模式显式失败"
    );
}

#[tokio::test]
async fn glob不限工作区_绝对模式与父段模式均可命中root外文件() {
    let dir = tempdir("glob-outside");
    let root = root_of(&dir);
    let outside = tempdir("glob-outside-out");
    write_rel(outside.path(), "secret.txt", "x");

    // 绝对模式：直查 root 外目录
    let absolute = format!("{}/**/*.txt", flat_path(outside.path()));
    let output = execute(&root, "glob", &json!({ "pattern": absolute }))
        .await
        .expect("绝对模式 glob 成功");
    assert!(
        output.contains("secret.txt"),
        "绝对模式命中 root 外文件: {output}"
    );

    // 相对模式带 `..` 段：基于 root 拼接后命中 root 外目录
    let relative = format!(
        "../{}/**/*.txt",
        outside.path().file_name().unwrap().to_string_lossy()
    );
    let output = execute(&root, "glob", &json!({ "pattern": relative }))
        .await
        .expect("父段模式 glob 成功");
    assert!(
        output.contains("secret.txt"),
        "`..` 模式命中 root 外文件: {output}"
    );
}

// ---------------------------------------------------------------------------
// ls 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ls列一级条目字母序且目录带斜杠后缀() {
    let dir = tempdir("ls-ok");
    let root = root_of(&dir);
    write_rel(&root, "zeta.txt", "z");
    write_rel(&root, "alpha.txt", "a");
    write_rel(&root, "dir/inner.txt", "i");

    let output = execute(&root, "ls", &json!({ "path": root }))
        .await
        .expect("列目录成功");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 3, "一级条目: {output}");
    assert_eq!(lines.first().copied(), Some("alpha.txt"));
    assert_eq!(lines.get(1).copied(), Some("dir/"), "目录条目带 / 后缀");
    assert_eq!(lines.get(2).copied(), Some("zeta.txt"));
}

#[tokio::test]
async fn ls空目录返回占位_目标非目录返回错误() {
    let dir = tempdir("ls-edge");
    let root = root_of(&dir);
    let empty_dir = root.join("empty-dir");
    std::fs::create_dir_all(&empty_dir).expect("创建空目录失败");
    let file = write_rel(&root, "plain.txt", "f");

    let empty = execute(&root, "ls", &json!({ "path": empty_dir }))
        .await
        .expect("空目录非错误");
    assert_eq!(empty, "(空目录)");

    let not_dir = execute(&root, "ls", &json!({ "path": file }))
        .await
        .expect_err("目标非目录必须 Err");
    assert!(not_dir.contains("读目录失败"), "实际: {not_dir}");
}

// ---------------------------------------------------------------------------
// write 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn write新建文件含缺失父目录自动创建_已有文件覆写替换() {
    let dir = tempdir("write-ok");
    let root = root_of(&dir);

    // 新文件 + 缺失父目录自动创建
    let output = execute(
        &root,
        "write",
        &json!({ "path": root.join("new/deep/file.txt"), "content": "内容 🎉" }),
    )
    .await
    .expect("写入成功");
    assert!(output.contains("已写入"), "实际: {output}");
    let written = std::fs::read_to_string(root.join("new/deep/file.txt")).expect("落盘读回");
    assert_eq!(written, "内容 🎉", "内容保真落盘");

    // 已有文件覆写替换
    execute(
        &root,
        "write",
        &json!({ "path": root.join("new/deep/file.txt"), "content": "替换后" }),
    )
    .await
    .expect("覆写成功");
    let overwritten = std::fs::read_to_string(root.join("new/deep/file.txt")).expect("读回");
    assert_eq!(overwritten, "替换后", "全量覆盖");
}

#[tokio::test]
async fn write_root外路径沙箱链拒绝_bypass下唯一护栏不旁路() {
    let dir = tempdir("write-deny");
    let root = root_of(&dir);
    let outside = tempdir("write-deny-outside");

    // BypassPermissions 默认档下 write 的唯一护栏是沙箱链：root 外写入在
    // 进入执行体前被拦截（loop 组合顺序：input_path 提取 → check 拒绝）
    let input = json!({
        "path": outside.path().join("escape.txt"),
        "content": "越界内容",
    });
    let raw = input_path("write", &input).expect("path 字段在场");
    let denied = check(&root, raw).expect_err("root 外写入必须被沙箱链拦截");
    assert!(denied.contains("越出 workspace root"), "实际: {denied}");
    assert!(
        !outside.path().join("escape.txt").exists(),
        "拦截后文件不得落盘"
    );
}

// ---------------------------------------------------------------------------
// edit 执行体
// ---------------------------------------------------------------------------

#[tokio::test]
async fn edit精确串替换成功含中文与emoji目标串且替换后落盘() {
    let dir = tempdir("edit-ok");
    let root = root_of(&dir);
    let path = write_rel(&root, "doc.md", "第一段 中文内容 🎉\n第二段");

    let output = execute(
        &root,
        "edit",
        &json!({
            "path": path,
            "old_string": "中文内容 🎉",
            "new_string": "替换后内容 🚀",
        }),
    )
    .await
    .expect("替换成功");
    assert!(output.contains("已替换 1 处"), "实际: {output}");
    let updated = std::fs::read_to_string(&path).expect("读回");
    assert!(updated.contains("替换后内容 🚀"), "替换后落盘: {updated}");
    assert!(!updated.contains("中文内容"), "原串移除");
}

#[tokio::test]
async fn edit目标串不存在返回错误且不落盘() {
    let dir = tempdir("edit-miss");
    let root = root_of(&dir);
    let path = write_rel(&root, "doc.md", "原文未动");

    let error = execute(
        &root,
        "edit",
        &json!({ "path": path, "old_string": "不存在的串", "new_string": "x" }),
    )
    .await
    .expect_err("未命中必须 Err");
    assert!(error.contains("未命中"), "实际: {error}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("读回"),
        "原文未动",
        "失败不落盘"
    );
}

#[tokio::test]
async fn edit旧串多处出现默认显式失败_replace_all全替换语义锁定() {
    let dir = tempdir("edit-multi");
    let root = root_of(&dir);
    let path = write_rel(&root, "doc.md", "重复-重复-重复");

    // 实现定稿锁定：多处出现且未传 replace_all → 显式失败（不静默首处替换）
    let multi = execute(
        &root,
        "edit",
        &json!({ "path": path, "old_string": "重复", "new_string": "新" }),
    )
    .await
    .expect_err("多处命中必须显式失败");
    assert!(multi.contains("3 处"), "报错指明命中数: {multi}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("读回"),
        "重复-重复-重复",
        "失败不落盘"
    );

    // replace_all=true → 全部替换
    let all = execute(
        &root,
        "edit",
        &json!({ "path": path, "old_string": "重复", "new_string": "新", "replace_all": true }),
    )
    .await
    .expect("全替换成功");
    assert!(all.contains("已替换 3 处"), "实际: {all}");
    assert_eq!(std::fs::read_to_string(&path).expect("读回"), "新-新-新");

    // 唯一命中 + replace_all 缺省：首处（唯一处）替换
    let single = execute(
        &root,
        "edit",
        &json!({ "path": path, "old_string": "新-新-新", "new_string": "终" }),
    )
    .await
    .expect("唯一命中替换成功");
    assert!(single.contains("已替换 1 处"));
}

// ---------------------------------------------------------------------------
// L1 单结果字节上限收口（AC-5：Ok / Err 双路截断留痕）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn execute_l1字节上限ok路截断留痕() {
    let dir = tempdir("l1-ok");
    let root = root_of(&dir);
    // 单行超 50KB 的文件（体量仍低于大文件预览阈值 100KB）：read 输出越过
    // 单结果上限
    let path = write_rel(&root, "huge-line.txt", &"a".repeat(60_000));

    let output = execute(&root, "read", &json!({ "path": path }))
        .await
        .expect("读取成功（L1 收口不炸）");

    assert!(
        output.contains("已截断：单结果超 50000 字节上限"),
        "截断留痕: {}",
        &output[output.len().saturating_sub(200)..]
    );
    assert!(
        output.len() < 50_000 + 200,
        "输出钳在 50KB 上限附近（含留痕）: {}",
        output.len()
    );
}

#[tokio::test]
async fn execute_l1字节上限err路截断留痕() {
    let dir = tempdir("l1-err");
    let root = root_of(&dir);
    // Err 内容超限载体：bash 臂产出 60KB stdout 后以非零码退出（错误串携带
    // 全部输出）；powershell 经 git-bash / cmd 两底座均在册可达
    let command = "powershell -NoProfile -Command \"Write-Output ('x' * 60000); exit 3\"";

    let error = execute(
        &root,
        "bash",
        &json!({ "command": command, "intent": "校验 L1 截断收口" }),
    )
    .await
    .expect_err("非零退出必须 Err（内容超限走同款收口）");

    assert!(
        error.contains("已截断：单结果超 50000 字节上限"),
        "Err 路同款截断留痕（Ok / Err 双路收口）: {}",
        &error[..error.len().min(400)]
    );
    assert!(
        error.len() < 50_000 + 200,
        "Err 内容钳在 50KB 上限附近: {}",
        error.len()
    );
}

// ---------------------------------------------------------------------------
// bash 臂分发接入（AC-4 / AC-10 翻转半边）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn bash臂分发接入_缺command报必填而非未知工具() {
    let dir = tempdir("bash-dispatch");
    let root = root_of(&dir);

    let output = execute(
        &root,
        "bash",
        &json!({ "command": "echo bash-arm-ok", "intent": "验证分发链路" }),
    )
    .await
    .expect("bash 臂真实执行成功");
    assert!(output.contains("bash-arm-ok"), "{output}");

    let missing = execute(&root, "bash", &json!({}))
        .await
        .expect_err("缺 command 必须 Err");
    assert!(
        missing.contains("command"),
        "记因指明 command 必填: {missing}"
    );
    assert!(
        !missing.contains("未知工具"),
        "bash 已入册：缺参错误非「未知工具」拒绝"
    );
}

#[tokio::test]
async fn bash臂分发接入_缺intent报必填而非未知工具() {
    let dir = tempdir("bash-dispatch-intent");
    let root = root_of(&dir);

    let missing = execute(&root, "bash", &json!({ "command": "echo x" }))
        .await
        .expect_err("缺 intent 必须 Err（意图闸经分发层透传生效）");
    assert!(
        missing.contains("intent"),
        "记因指明 intent 必填: {missing}"
    );
    assert!(
        !missing.contains("未知工具"),
        "分发层零字段感知：缺意图仍落 bash 臂的入参闸: {missing}"
    );
}

// ---------------------------------------------------------------------------
// 未知工具（执行体分发兜底）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 未知工具名执行分发显式拒绝() {
    let dir = tempdir("unknown-tool");
    let root = root_of(&dir);
    // 反例改用真实清单外名（bash 已入册，不再充当清单外反例）
    let error = execute(&root, "rm_rf", &json!({}))
        .await
        .expect_err("清单外工具显式拒绝");
    assert!(error.contains("未知工具"), "实际: {error}");
    assert!(
        !TOOL_NAMES.contains(&"rm_rf"),
        "前置：反例名确在封闭清单之外"
    );
}

// ---------------------------------------------------------------------------
// auto-named-explore：定义面按名字清单组装（defs(injections, prompt)）与
// create_explore_note 专用工具定义
// ---------------------------------------------------------------------------

/// `EXPLORE_NOTE_TOOL` 常量锚定：专用工具名逐字为 `create_explore_note`。
#[test]
fn explore_note_tool常量值为create_explore_note() {
    assert_eq!(EXPLORE_NOTE_TOOL, "create_explore_note");
}

/// explore 收窄：`tools` = 六名（无 `write`）+ `create_explore_note` → 定义不
/// 含 `write`、序同 `TOOL_NAMES` 保序过滤、末位为 `create_explore_note`。
#[test]
fn definitions_explore收窄_不含write_保序追加专用工具() {
    let six: Vec<String> = TOOL_NAMES
        .iter()
        .copied()
        .filter(|name| *name != "write")
        .map(str::to_owned)
        .collect();
    let mut names_injected = six;
    names_injected.push(EXPLORE_NOTE_TOOL.to_owned());
    let injections = SessionInjections {
        preamble: None,
        tools: Some(names_injected),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };

    let defs = defs(&injections, "");
    let names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();

    assert_eq!(
        names,
        vec![
            "read",
            "grep",
            "glob",
            "ls",
            "edit",
            "bash",
            "create_explore_note"
        ],
        "六名按 TOOL_NAMES 保序 + 末位追加专用工具，实际: {names:?}"
    );
    assert!(
        !names.contains(&"write"),
        "explore 工具面不含 write（AC-5 硬约束）"
    );
    assert_eq!(
        defs.last().expect("末位专用定义").name,
        EXPLORE_NOTE_TOOL,
        "专用工具以 EXPLORE_NOTE_TOOL 常量命名"
    );
}

/// 空 `tools` 边界：`tools = Some([])` → 零定义（含 `finish` 位缺席面）。
#[test]
fn definitions空tools子集_零定义() {
    let empty_tools = SessionInjections {
        preamble: None,
        tools: Some(Vec::new()),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    assert!(
        defs(&empty_tools, "").is_empty(),
        "Some([]) = 空子集：零定义（None 才是全七默认面）"
    );
}

/// 单工具子集：`tools = Some(["read"])` → 恰单条 `read` 定义。
#[test]
fn definitions单工具子集恰产出对应单定义() {
    let injections = crate::sdk::mount::injected(&["read"]);
    let defs = defs(&injections, "");
    assert_eq!(defs.len(), 1, "恰单定义，实际: {}", defs.len());
    assert_eq!(defs[0].name, "read");
}

/// 非法名：`tools` 含挂载清单外名字 → 显式 `Err`（文案携非法名），零工具下发。
#[test]
fn definitions非法名显式err携非法名() {
    let injections = SessionInjections {
        preamble: None,
        tools: Some(vec![
            "read".to_owned(),
            "hacker".to_owned(),
            "grep".to_owned(),
        ]),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    let error = definitions(&injections, "").expect_err("清单外名字应 Err");
    assert!(error.contains("hacker"), "文案携非法名: {error}");
}

/// 定义面迁出（AC-1 / 源码自证）：`tools.rs` 内定义面四函数（`definitions` /
/// `generic_definition` / `vocabulary` / 两 archi 定义）与四常量（`TOOL_NAMES` /
/// 三专用名）的**定义式**零命中——原文已整体迁入 `mount.rs`，不留副本；
/// 迁出侧以 `use crate::sdk::mount::{…}` 引用在场（零命中的反面判据：若整块
/// 删除而非迁出，引用行同样会缺，本断言即刻红）。
#[test]
fn 定义面迁出_tools零定义式且经mount引用() {
    let own = source_of("src/sdk/tools.rs");

    // 定义式零命中（迁出后不留副本）
    for definition in [
        "fn definitions",
        "fn generic_definition",
        "fn vocabulary",
        "fn archi_detail_definition",
        "fn archi_search_definition",
    ] {
        assert!(
            !own.contains(definition),
            "tools.rs 内 {definition} 零命中（定义面已迁出至 mount.rs）"
        );
    }
    for constant in [
        "const TOOL_NAMES",
        "const EXPLORE_NOTE_TOOL",
        "const ARCHI_DETAIL_TOOL",
        "const ARCHI_SEARCH_TOOL",
    ] {
        assert!(
            !own.contains(constant),
            "tools.rs 内 {constant} 零命中（常量作者单点在 mount.rs）"
        );
    }

    // 迁出侧引用面在场：执行体与名字读取经挂载清单单点
    assert!(
        own.contains("use crate::sdk::mount::{"),
        "tools.rs 经 `use crate::sdk::mount::{{…}}` 引用迁出后的定义面 / 常量"
    );

    // 迁入侧自证：同一批定义式在 mount.rs 各恰一处（迁出而非删除）
    let registry_source = source_of("src/sdk/mount.rs");
    for definition in [
        "fn definitions",
        "fn generic_definition",
        "fn vocabulary",
        "fn archi_detail_definition",
        "fn archi_search_definition",
        "const TOOL_NAMES",
        "const EXPLORE_NOTE_TOOL",
        "const ARCHI_DETAIL_TOOL",
        "const ARCHI_SEARCH_TOOL",
    ] {
        assert_eq!(
            registry_source.matches(definition).count(),
            1,
            "mount.rs 内 {definition} 恰一处（迁出后的唯一副本）"
        );
    }
}

/// `create_explore_note` 定义形状：入参仅 `name` / `content`（无 `path` 字段）、
/// description 非空且注明无路径参数、required 齐备（服务端按会话解析、返回
/// repo 相对路径的语义以描述文案承载）。
#[test]
fn create_explore_note定义形状_name_content双参且无path字段() {
    let injections = SessionInjections {
        preamble: None,
        tools: Some(vec![EXPLORE_NOTE_TOOL.to_owned()]),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    let defs = defs(&injections, "");
    let note = defs
        .iter()
        .find(|def| def.name == EXPLORE_NOTE_TOOL)
        .expect("Explore 注入下专用定义在场");

    assert!(!note.description.is_empty(), "description 非空");
    assert!(
        note.description.contains("无路径参数"),
        "description 注明无路径参数（服务端按会话解析）: {}",
        note.description
    );
    assert!(
        note.description.contains("repo 相对"),
        "description 注明返回 repo 相对路径: {}",
        note.description
    );
    assert!(
        note.description.contains("edit"),
        "description 注明路径供 edit 续用: {}",
        note.description
    );

    let properties = &note.parameters["properties"];
    assert!(
        properties.get("name").is_some_and(|v| v.is_object()),
        "name 属性在场: {properties}"
    );
    assert!(
        properties.get("content").is_some_and(|v| v.is_object()),
        "content 属性在场: {properties}"
    );
    assert!(
        properties.get("path").is_none(),
        "无 path 字段（与六通用工具的关键形态区分）"
    );
    let required = note.parameters["required"]
        .as_array()
        .expect("required 数组");
    assert!(
        required.iter().any(|v| v == "name") && required.iter().any(|v| v == "content"),
        "name / content 均必填: {required:?}"
    );
}

/// 七通用定义体逐字回归快照：各定义 name / description / required 与参数化
/// 前字面量逐字一致（`generic_definition` 重构零内容漂移——描述串逐字锚定）。
#[test]
fn 七通用定义体逐字快照_描述与required面零漂移() {
    let defs = defs(&SessionInjections::default(), "");
    let by_name = |name: &str| {
        defs.iter()
            .find(|def| def.name == name)
            .unwrap_or_else(|| panic!("{name} 定义应在场"))
    };

    // (name, required, description 逐字前缀锚)
    let expected: [(&str, &[&str], &str); 7] = [
        ("read", &["path"], "读取文件内容（行号前缀输出）"),
        ("grep", &["path", "pattern"], "行级正则匹配"),
        ("glob", &["pattern"], "按 glob 模式列出匹配文件"),
        ("ls", &["path"], "列目录：一级条目（目录带 / 后缀），字母序"),
        (
            "write",
            &["path", "content"],
            "覆写文件（全量覆盖；缺失父目录自动创建）",
        ),
        (
            "edit",
            &["path", "old_string", "new_string"],
            "精确串替换：old_string 在文件中必须唯一命中（多处需 replace_all）",
        ),
        (
            "bash",
            &["command", "intent"],
            "执行 shell 命令并返回合并输出",
        ),
    ];
    assert_eq!(expected.len(), TOOL_NAMES.len(), "快照面与封闭清单同宽");
    for (name, required, description_head) in expected {
        let def = by_name(name);
        assert_eq!(def.name, name, "定义名逐字");
        // 描述逐字锚（read / grep / bash 描述更长，锚定前缀段；glob / ls /
        // write / edit 的锚即全串——starts_with 判定下两者等价成立）
        assert!(
            def.description.starts_with(description_head),
            "{name} 描述须与既有字面量逐字一致，实际: {}",
            def.description
        );
        let actual_required = def.parameters["required"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} required 数组"));
        let actual: Vec<&str> = actual_required
            .iter()
            .map(|v| v.as_str().expect("字符串"))
            .collect();
        assert_eq!(actual, required, "{name} required 面逐字一致");
        assert_eq!(
            def.parameters["type"],
            json!("object"),
            "{name} schema object 类型锚"
        );
    }

    // glob 无 path 属性（快照半边）；read 的 offset/limit 属性仍在
    assert!(by_name("glob").parameters["properties"]
        .get("path")
        .is_none());
    assert!(by_name("read").parameters["properties"]["offset"].is_object());
    assert!(by_name("read").parameters["properties"]["limit"].is_object());
}

/// 非期望形态判据（表驱动三组反形态）：`intent` 一旦带上长度类约束键，或
/// `required` 含 `timeout_ms` / 长度偏离两值，即等于把长度升为协议约束。
#[test]
fn bash定义不出现长度约束类非期望形态() {
    let defs = defs(&SessionInjections::default(), "");
    let bash = defs
        .iter()
        .find(|def| def.name == "bash")
        .expect("bash 定义应在场");
    let intent = &bash.parameters["properties"]["intent"];
    let required = bash.parameters["required"]
        .as_array()
        .expect("required 数组");

    let unexpected = [
        ("intent 带 maxLength", intent.get("maxLength").is_some()),
        ("intent 带 minLength", intent.get("minLength").is_some()),
        (
            "required 含 timeout_ms 或长度偏离 2",
            required.iter().any(|value| value == "timeout_ms") || required.len() != 2,
        ),
    ];
    for (label, hit) in unexpected {
        assert!(!hit, "非期望形态命中：{label}");
    }
}

// ---------------------------------------------------------------------------
// 架构只读工具面（archi 章节）：两布尔位子集表达 + schema + 沙箱面 + L1 收口
// ---------------------------------------------------------------------------

/// 三个架构只读工具名（与 `tools` 常量同源口径；坐标层替代了旧的接口面工具）。
const ARCHI_NAMES: [&str; 3] = [
    crate::sdk::mount::ARCHI_DETAIL_TOOL,
    crate::sdk::mount::ARCHI_SEARCH_TOOL,
    crate::sdk::mount::ARCHI_RESOLVE_TOOL,
];

/// 注入面构造：七工具名 + 按位的 archi 工具名。
fn archi_injections(module: bool, search: bool) -> SessionInjections {
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    if module {
        names.push(crate::sdk::mount::ARCHI_DETAIL_TOOL.to_owned());
    }
    if search {
        names.push(crate::sdk::mount::ARCHI_SEARCH_TOOL.to_owned());
    }
    SessionInjections {
        preamble: None,
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 正向：`Archi` 两布尔位四组合逐一（子集表达即被测语义）。
#[test]
fn archi四组合按位追加两工具() {
    for (module, search) in [(true, true), (true, false), (false, true), (false, false)] {
        let defs = defs(&archi_injections(module, search), "");
        let names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();

        assert_eq!(
            names[..7].to_vec(),
            TOOL_NAMES.to_vec(),
            "七通用工具恒在场且序不变（{:?}）",
            (module, search)
        );
        let archi_present: Vec<&str> = names
            .iter()
            .copied()
            .filter(|name| ARCHI_NAMES.contains(name))
            .collect();
        let mut expected: Vec<&str> = Vec::new();
        if module {
            expected.push(crate::sdk::mount::ARCHI_DETAIL_TOOL);
        }
        if search {
            expected.push(crate::sdk::mount::ARCHI_SEARCH_TOOL);
        }
        assert_eq!(
            archi_present,
            expected,
            "按位追加（{:?}）",
            (module, search)
        );
        assert_eq!(names.len(), 7 + expected.len(), "不追加第三工具");
    }
}

/// 正向：两工具定义 schema 面（`element` 必填 / `query` 必填 + `scope` 三值）。
#[test]
fn archi两工具定义schema面() {
    let defs = defs(&archi_injections(true, true), "");
    let module = defs
        .iter()
        .find(|def| def.name == crate::sdk::mount::ARCHI_DETAIL_TOOL)
        .expect("archi_detail 定义在场");
    assert_eq!(module.parameters["type"], json!("object"));
    assert!(
        module.parameters["properties"]["element"]["type"] == json!("string"),
        "element 为 string"
    );
    assert_eq!(
        module.parameters["required"],
        json!(["element"]),
        "element 必填（纯 FQN 工具）"
    );
    assert!(!module.description.is_empty(), "描述非空");

    let search = defs
        .iter()
        .find(|def| def.name == crate::sdk::mount::ARCHI_SEARCH_TOOL)
        .expect("archi_search 定义在场");
    assert_eq!(
        search.parameters["properties"]["query"]["type"],
        json!("string"),
        "query 为 string"
    );
    assert_eq!(
        search.parameters["required"],
        json!(["query"]),
        "query 必填"
    );
    assert_eq!(
        search.parameters["properties"]["scope"]["enum"],
        json!(["elements", "doc", "all"]),
        "scope 三值描述"
    );
    assert!(!search.description.is_empty(), "描述非空");
}

/// 回归：`None` 臂逐字不变；`tools` 子集收窄仍按清单序过滤。
#[test]
fn 既有注入臂零回归() {
    let none = defs(&SessionInjections::default(), "");
    assert_eq!(
        none.iter().map(|def| def.name.as_str()).collect::<Vec<_>>(),
        TOOL_NAMES.to_vec(),
        "缺省会话零追加"
    );

    let narrowed = defs(
        &SessionInjections {
            preamble: None,
            tools: Some(vec!["bash".to_owned(), "read".to_owned()]),
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        "",
    );
    assert_eq!(
        narrowed
            .iter()
            .map(|def| def.name.as_str())
            .collect::<Vec<_>>(),
        vec!["read", "bash"],
        "子集按清单序过滤"
    );
}

/// 正向：三 archi 工具恒不进路径沙箱（`input_path` → `None`，即便入参含 `path`）。
#[test]
fn archi工具不参与路径沙箱() {
    let input = json!({ "element": "App.Auth", "path": "src/auth/README.md" });
    for name in ARCHI_NAMES {
        assert_eq!(
            input_path(name, &input),
            None,
            "{name} 不进路径沙箱（无路径参数）"
        );
    }
    assert_eq!(input_path("read", &input), Some("src/auth/README.md"));
    assert_eq!(
        input_path("glob", &json!({ "pattern": "src/**/*.rs" })),
        Some("src/**/*.rs"),
        "glob 取 pattern"
    );
}

/// 边界：`TOOL_NAMES` 封闭集仍恰 7 名且序不变（两 archi 名不在封闭集内）。
#[test]
fn tool_names封闭集不含archi名() {
    assert_eq!(TOOL_NAMES.len(), 7, "封闭集恰七名");
    assert_eq!(
        TOOL_NAMES.to_vec(),
        vec!["read", "grep", "glob", "ls", "write", "edit", "bash"]
    );
    for name in ARCHI_NAMES {
        assert!(
            !TOOL_NAMES.contains(&name),
            "{name} 只经注入面名字清单下发，不入七内建封闭集"
        );
    }
}

/// 正向 / 边界：`cap_result` 50 KB 收口——恰 50 000 字节原样、50 001 字节截断留痕、
/// 空串原样、多字节中文 / emoji 按 char 边界回退不回退到 0。
#[test]
fn cap_result四形态() {
    use crate::sdk::tools::cap_result;

    let exact = "a".repeat(50_000);
    assert_eq!(cap_result(exact.clone()), exact, "恰上限原样返回");

    let over = "a".repeat(50_001);
    let capped = cap_result(over);
    assert!(
        capped.starts_with(&"a".repeat(50_000)),
        "只保留前 50000 字节"
    );
    assert!(
        capped.contains("已截断：单结果超 50000 字节上限，仅保留前 50000 字节"),
        "留痕文案逐字: {capped}"
    );

    assert_eq!(cap_result(String::new()), "", "空串原样返回");

    // 多字节面：三字节字符铺到上限之后 → 截断点回退到 char 边界（不 panic）
    let chinese = "中".repeat(20_000); // 60000 字节
    let capped = cap_result(chinese);
    assert!(
        capped.starts_with(&"中".repeat(16_666)),
        "50000 / 3 = 16666 个完整字符（余 2 字节回退）"
    );
    assert!(capped.contains("已截断"), "多字节面亦留痕");

    let emoji = "🚀".repeat(15_000); // 60000 字节
    let capped = cap_result(emoji);
    assert!(!capped.is_empty(), "截断结果非空（char 边界不回退到 0）");
    assert!(capped.contains("已截断"));
}

/// 边界：`cap_result` 复用面——`tools::execute` 与 archi 工具执行体共用同一实现
/// （同一超长文本经两路逐字节相同，禁第二份上限实现）。
#[tokio::test]
async fn cap_result两条调用点共用同一实现() {
    let dir = tempdir("cap-reuse");
    // 让 `read` 输出与 archi 工具输出都超过 50 KB（同时低于 100KB 大文件预览
    // 阈值，落到 L1 收口而非预览分支）
    let long_line = "x".repeat(200);
    let mut content = String::new();
    for _ in 0..300 {
        content.push_str(&long_line);
        content.push('\n');
    }
    // 执行体消费绝对路径（相对形态由 loop 侧沙箱改写，本断面直调不经沙箱）
    let path = write_rel(&root_of(&dir), "big.txt", &content);

    let read_result = execute(&root_of(&dir), "read", &json!({ "path": path }))
        .await
        .expect("read 应成功");
    assert!(
        read_result.contains("已截断：单结果超 50000 字节上限"),
        "通用工具路径经同一上限收口"
    );

    let expected_marker_line = read_result.lines().last().expect("留痕尾行").to_owned();
    let direct = crate::sdk::tools::cap_result("y".repeat(51_000));
    assert_eq!(
        direct.lines().last().expect("留痕尾行"),
        expected_marker_line,
        "两路留痕尾行逐字相同（同一实现）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`archi_resolve` 的名字再导出与沙箱面（零路径分支）
// ---------------------------------------------------------------------------

/// 正向（AC-15 / 事实校准 2）：`tools::ARCHI_RESOLVE_TOOL == "archi_resolve"`，与
/// `mount::ARCHI_RESOLVE_TOOL` 为同一常量（值相等）。
#[test]
fn archi_resolve名字再导出可见() {
    assert_eq!(
        crate::sdk::tools::ARCHI_RESOLVE_TOOL,
        "archi_resolve",
        "线值"
    );
    assert_eq!(
        crate::sdk::tools::ARCHI_RESOLVE_TOOL,
        crate::sdk::mount::ARCHI_RESOLVE_TOOL,
        "两处同一常量（再导出，零第二份字面量）"
    );
}

/// 边界（AC-15）：`input_path("archi_resolve", …)` 在多种入参形态下恒 `None`（脏入参不
/// panic）；元素名与文件清单不得被当作路径入参外泄。
#[test]
fn archi_resolve的input_path恒none() {
    for input in [
        json!({}),
        json!({ "action": "expand" }),
        json!({ "element": "/etc/passwd" }),
        json!({ "action": "bootstrap", "element": "App.Auth", "path": "src/a.ts" }),
        json!(null),
        json!({ "file_path": 123 }),
    ] {
        assert_eq!(
            crate::sdk::tools::input_path(crate::sdk::tools::ARCHI_RESOLVE_TOOL, &input),
            None,
            "archi_resolve 恒不进路径沙箱：{input}"
        );
    }
    // 反向判据：它不在七内建封闭集内（不是路径型工具）
    assert!(
        !TOOL_NAMES.contains(&"archi_resolve"),
        "archi_resolve 不在七内建名单"
    );
    let tier = crate::sdk::mount::registry()
        .iter()
        .find(|mount| mount.definition.name == "archi_resolve")
        .map(|mount| mount.tier);
    assert_eq!(
        tier,
        Some(crate::sdk::mount::ToolTier::Read),
        "挂载表内档位为 Read（非 Write）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：两 DB 只读工具的路径沙箱面（`input_path` 恒 `None`）
// ---------------------------------------------------------------------------

/// 六名统一参数化（三 archi 只读 + 两 DB + 生成物写）→ `input_path` 全 `None`；基准对照
/// `read` → `Some(path)`、`glob` → `Some(pattern)` 不变（判据是精确名，不是
/// 「非路径类工具」嗅探）。
#[test]
fn 五名扩六名专用工具统一不进路径沙箱且基准对照不变() {
    let input = json!({
        "path": "src/auth/README.md",
        "file": "a.txt",
        "pattern": "src/**/*.rs",
        "element": "App.Auth",
        "query": "auth",
        "action": "expand",
        "table": "phase",
        "where": [],
    });
    let mut special: Vec<&str> = ARCHI_NAMES.to_vec();
    special.push(crate::sdk::mount::DB_TABLES_TOOL);
    special.push(crate::sdk::mount::DB_QUERY_TOOL);
    special.push(crate::sdk::mount::ARCHI_CONTRACT_TOOL);
    assert_eq!(special.len(), 6, "六名专用工具");
    for name in &special {
        assert_eq!(
            input_path(name, &input),
            None,
            "{name} 不进路径沙箱（无路径参数）"
        );
    }
    assert_eq!(
        input_path("read", &input),
        Some("src/auth/README.md"),
        "基准对照：read 仍取 path"
    );
    assert_eq!(
        input_path("glob", &input),
        Some("src/**/*.rs"),
        "基准对照：glob 仍取 pattern"
    );
}

/// 边界：脏入参（空对象 / 非对象 / `path` 非字符串 / 空串）两 DB 名恒 `None`，
/// 零 panic；窄路径入参（仅 `path`）亦不因入参缺失 `table` 而落到路径分支。
#[test]
fn db两工具input_path脏入参恒none() {
    for input in [
        json!({}),
        json!(null),
        json!([]),
        json!("str"),
        json!(1),
        json!({ "path": 1 }),
        json!({ "path": {} }),
        json!({ "path": ["a"] }),
        json!({ "path": "" }),
        json!({ "table": 123, "scope": "user" }),
        json!({ "path": "src/a.ts", "table": "phase" }),
    ] {
        for name in [
            crate::sdk::mount::DB_TABLES_TOOL,
            crate::sdk::mount::DB_QUERY_TOOL,
        ] {
            assert_eq!(
                input_path(name, &input),
                None,
                "{name} 恒不进路径沙箱：{input}"
            );
        }
    }
}

/// 边界：极端名形态落默认 `path` 分支（`Some` / `None` 取决于入参）——判据是
/// 精确名而非前缀 / 大小写嗅探。
#[test]
fn db近似名落默认path分支() {
    let input = json!({ "path": "src/a.ts" });
    for name in [
        "db_query ",
        "DB_TABLES",
        "db_tables_db_query",
        " db_query",
        "db-query",
    ] {
        assert_eq!(
            input_path(name, &input),
            Some("src/a.ts"),
            "近似名 {name:?} 走默认 path 分支（非精确名不命中专用臂）"
        );
        assert_eq!(
            input_path(name, &json!({})),
            None,
            "近似名 {name:?} 无 path 字段 → None"
        );
    }
}

// ===========================================================================
// 工具 description 的 `doc` 纪律（`archi_detail` / `archi_search`）
// ===========================================================================

/// 正向（AC-8）：`archi_detail` 描述点名三资产分工（`doc` 单值 + 接口以 `.schema.json`
/// 为唯一凭据 + 生成物两条路径）；`archi_search` 描述点名检索语料是两条固定派生规则。
#[test]
fn archi_detail描述含doc纪律两半() {
    let defs = defs(&archi_injections(true, true), "");
    let module = defs
        .iter()
        .find(|def| def.name == crate::sdk::mount::ARCHI_DETAIL_TOOL)
        .expect("archi_detail 定义在场");
    for piece in [
        "doc 单值",
        "键名即定义",
        "文档（.md）无结构",
        "resolvedEntry 给入口三态",
    ] {
        assert!(
            module.description.contains(piece),
            "描述含三资产分工片段 {piece:?}：{}",
            module.description
        );
    }

    let search = defs
        .iter()
        .find(|def| def.name == crate::sdk::mount::ARCHI_SEARCH_TOOL)
        .expect("archi_search 定义在场");
    assert!(
        search
            .description
            .contains("派生 <叶段>.md 与 <叶段>.schema.json 两条固定规则"),
        "检索描述点名两条固定派生规则：{}",
        search.description
    );
}

/// 异常：两工具 description 零旧词（`docs` 复数 / `findings` 槽位 / `warnings` 数组）。
#[test]
fn archi工具描述零旧多值词() {
    let defs = defs(&archi_injections(true, true), "");
    for def in &defs {
        for stale in ["docs", "findings", "warnings"] {
            assert!(
                !def.description.contains(stale),
                "{} 描述零旧词 {stale:?}：{}",
                def.name,
                def.description
            );
        }
    }
}

/// 边界：`scope` 枚举是单值词 `doc`（不是 `docs`），且描述写「缺省 all」。
#[test]
fn archi_search_scope单值词且缺省all() {
    let defs = defs(&archi_injections(true, true), "");
    let search = defs
        .iter()
        .find(|def| def.name == crate::sdk::mount::ARCHI_SEARCH_TOOL)
        .expect("archi_search 定义在场");
    assert_eq!(
        search.parameters["properties"]["scope"]["enum"],
        json!(["elements", "doc", "all"]),
        "三值单数形态"
    );
    assert!(
        search.parameters["properties"]["scope"]["description"]
            .as_str()
            .is_some_and(|description| description.contains("缺省 all")),
        "缺省档写进描述：{}",
        search.parameters["properties"]["scope"]
    );
}

// ---------------------------------------------------------------------------
// 本变更：`propose_config` 的无路径参数白名单（`input_path` 恒 None）
// ---------------------------------------------------------------------------

/// 正向：入参含 `path` 与 `candidate` → `None`（候选里的 `path` 是数据键，
/// 改写它等于篡改用户配置）。
#[test]
fn 提案工具input_path恒none_候选内path不被当路径() {
    let input = json!({
        "path": "src/a.ts",
        "candidate": {"path": "src/a.ts", "schema": "spec-driven"},
    });
    assert_eq!(
        input_path(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL, &input),
        None,
        "propose_config 不进路径沙箱改写面"
    );
}

/// 正向：三 archi + 两 DB + 提案工具共六名同一入参全 `None`；基准对照 `read` /
/// `glob` 的取值分支不变。
#[test]
fn 六名专用工具统一不进路径沙箱且基准对照不变() {
    let input = json!({
        "path": "src/auth/README.md",
        "pattern": "src/**/*.rs",
        "element": "App.Auth",
        "query": "auth",
        "action": "expand",
        "table": "phase",
        "candidate": {"schema": "spec-driven"},
    });
    let mut special: Vec<&str> = ARCHI_NAMES.to_vec();
    special.push(crate::sdk::mount::DB_TABLES_TOOL);
    special.push(crate::sdk::mount::DB_QUERY_TOOL);
    special.push(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL);
    assert_eq!(special.len(), 6, "六名专用工具");
    for name in &special {
        assert_eq!(
            input_path(name, &input),
            None,
            "{name} 不进路径沙箱（无路径参数）"
        );
    }
    assert_eq!(
        input_path("read", &input),
        Some("src/auth/README.md"),
        "基准对照：read 仍取 path"
    );
    assert_eq!(
        input_path("glob", &input),
        Some("src/**/*.rs"),
        "基准对照：glob 仍取 pattern"
    );
}

/// 异常（矩阵 7 形态）：脏入参恒 `None`、零 panic。
#[test]
fn 提案工具input_path脏入参恒none() {
    for input in [
        json!({}),
        json!(null),
        json!([]),
        json!("str"),
        json!(1),
        json!({"path": 1}),
        json!({"path": ""}),
    ] {
        assert_eq!(
            input_path(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL, &input),
            None,
            "脏入参恒不进路径沙箱：{input}"
        );
    }
}

/// 边界（矩阵 4 形态）：近似名落默认 `path` 分支（精确名判据）。
#[test]
fn 提案工具近似名落默认path分支() {
    let input = json!({"path": "src/a.ts"});
    for name in [
        "propose_config ",
        "PROPOSE_CONFIG",
        "propose-config",
        "propose_config_x",
    ] {
        assert_eq!(
            input_path(name, &input),
            Some("src/a.ts"),
            "近似名 {name:?} 走默认 path 分支（非精确名不命中专用臂）"
        );
        assert_eq!(
            input_path(name, &json!({})),
            None,
            "近似名 {name:?} 无 path 字段 → None"
        );
    }
}

/// 正向：候选含顶层未知键 `path` 的入参经沙箱面零改写、零拒绝（`input_path`
/// 返回 `None` 时沙箱链不被触发）。
#[test]
fn 提案工具候选内path经沙箱面零改写零拒绝() {
    let input = json!({"candidate": {"path": "../escape/a.ts"}});
    let extracted = input_path(crate::sdk::config_propose::PROPOSE_CONFIG_TOOL, &input);
    assert_eq!(extracted, None, "提取面 None（沙箱链不被触发）");
    // 对照：同一路径值若挂在写面工具上会被沙箱拒绝（提取面是唯一触发点）
    let dir = tempdir("propose-sandbox");
    let root = root_of(&dir);
    let write_input = json!({"path": "../escape/a.ts"});
    let escape = input_path("write", &write_input).expect("write 取 path");
    assert!(
        check(&root, escape).is_err(),
        "对照：逃逸路径经 write 面必被沙箱拒绝（证明提取面即闸门）"
    );
}

/// 边界：`MAX_RESULT_BYTES == 50_000` 口径不变，提案输出复用同一收口（禁第二份
/// 上限实现）。
#[test]
fn 提案输出复用同一上限常量() {
    assert_eq!(
        crate::sdk::tools::MAX_RESULT_BYTES,
        50_000,
        "L1 上限口径不变"
    );
    let huge = "x".repeat(crate::sdk::tools::MAX_RESULT_BYTES + 10);
    let capped = crate::sdk::tools::cap_result(huge);
    assert!(
        capped.contains("已截断"),
        "提案工具输出与全工具同走 cap_result 收口"
    );
}

// ---------------------------------------------------------------------------
// 本变更：两写工具的路径沙箱面（`input_path` 恒 `None`）与常量同源再导出
// ---------------------------------------------------------------------------

/// 八 archi 工具名（五只读 + 三写）：三写工具虽有 `file` 入参或写盘端口，但
/// `input_path` 恒 `None`（不进路径沙箱改写面）。
const ARCHI_EIGHT: [&str; 8] = [
    crate::sdk::mount::ARCHI_DETAIL_TOOL,
    crate::sdk::mount::ARCHI_SEARCH_TOOL,
    crate::sdk::mount::ARCHI_RESOLVE_TOOL,
    crate::sdk::mount::ARCHI_TRACE_TOOL,
    crate::sdk::mount::ARCHI_CHECK_TOOL,
    crate::sdk::mount::ARCHI_ELEMENT_TOOL,
    crate::sdk::mount::ARCHI_RELATION_TOOL,
    crate::sdk::mount::ARCHI_CONTRACT_TOOL,
];

/// 正向（穷举 8 名）：八 archi 名逐一 + 入参含 `path` / `file` ⇒ 全 `None`（`file`
/// 不被当作 `path` 提取，不进路径沙箱）。
#[test]
fn 八archi名恒不进沙箱() {
    let input = json!({
        "element": "App.Auth",
        "path": "src/auth/README.md",
        "file": "01-app.toml",
        "from": "App.Auth",
        "to": "App.Billing",
        "action": "upsert",
    });
    assert_eq!(ARCHI_EIGHT.len(), 8, "八 archi 名");
    for name in ARCHI_EIGHT {
        assert_eq!(
            input_path(name, &input),
            None,
            "{name} 不进路径沙箱（落点由 file / 父元素推得）"
        );
        assert_eq!(
            input_path(name, &json!({ "file": "01-app.toml" })),
            None,
            "{name} 的 file 入参不被当作 path 提取"
        );
    }
}

/// 异常（矩阵 3 形态）：非 archi 名仍按原分派——`read` / `write` / `edit` 取 `path`、
/// 缺 `path` 时 `None`、`glob` 取 `pattern`；两写名之外零语义变化。
#[test]
fn 非archi分派零变化() {
    let input = json!({ "path": "src/a.rs", "pattern": "src/**/*.rs" });
    for name in ["read", "write", "edit"] {
        assert_eq!(input_path(name, &input), Some("src/a.rs"), "{name} 取 path");
        assert_eq!(
            input_path(name, &json!({ "pattern": "src/**/*.rs" })),
            None,
            "{name} 缺 path ⇒ None"
        );
    }
    assert_eq!(
        input_path("glob", &input),
        Some("src/**/*.rs"),
        "glob 仍取 pattern"
    );
    assert_eq!(
        input_path("bash", &json!({ "command": "cargo test" })),
        None,
        "bash 的真实入参无 `path` 键 ⇒ None（命令面另判，分派臂零变化）"
    );
}

/// 边界：两常量经 `tools` 再导出可达且逐字等于 `mount` 常量；`input_path` doc 的
/// 「五个架构只读工具」旧措辞零命中（八个 archi 工具：五只读 + 三写：两模型写 + 一生成物写）。
#[test]
fn 常量同源且doc随动() {
    assert_eq!(
        crate::sdk::tools::ARCHI_ELEMENT_TOOL,
        crate::sdk::mount::ARCHI_ELEMENT_TOOL,
        "元素写常量同源"
    );
    assert_eq!(
        crate::sdk::tools::ARCHI_RELATION_TOOL,
        crate::sdk::mount::ARCHI_RELATION_TOOL,
        "关系写常量同源"
    );
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/tools.rs"),
    )
    .expect("读 tools.rs 失败");
    assert!(
        !source.contains("五个架构只读工具"),
        "旧措辞「五个架构只读工具」零命中"
    );
    assert!(
        source.contains("八个 archi 工具"),
        "doc 措辞随动为八个 archi 工具"
    );
    assert!(
        source.contains("五只读 + 三写：两模型写 + 一契约产物写"),
        "doc 点名三写的构成（两模型写 + 一契约产物写）"
    );
    assert!(
        !source.contains("七个架构工具"),
        "旧措辞「七个架构工具」零命中"
    );
    assert!(
        !source.contains("五只读 + 两写"),
        "旧三写口径「五只读 + 两写」零命中"
    );
}

// ---------------------------------------------------------------------------
// 接口定义写闸（`write` / `edit` → `archi::validate_schema`，AC-4 / AC-5）
//
// 射程只有 `<archi_models_dir>/**/<叶段>.schema.json`：命中即校验候选正文、失败零落盘
// （父目录也不建）、成功回执追加「接口已校验」；其余路径的写盘语义逐字不变。
// ---------------------------------------------------------------------------

/// 被测元素 FQN（`$id` / `title` 两处同源；文件名只取叶段）。
const SCHEMA_FQN: &str = "App.Auth";

/// 接口文件在 root 内的规范相对路径（`<archi_models_rel_dir>/App/Auth.schema.json`）。
fn interface_rel(fqn: &str) -> String {
    format!(
        "{}/App/{}.schema.json",
        foundation::layout::archi_models_rel_dir(),
        fqn.rsplit('.').next().unwrap_or(fqn)
    )
}

/// 合法接口定义：1 op `sign` + 1 类型 `Token`（带自我镜像 `$ref`），可过九道闸。
fn interface_schema(fqn: &str) -> String {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": { "Token": { "type": "object", "properties": {} } },
        "properties": {
            "sign": {
                "x-function": {
                    "owner": "AuthApi",
                    "params": [{ "name": "raw", "schema": { "type": "string" } }],
                    "returns": { "type": "string" }
                }
            },
            "Token": { "$ref": "#/$defs/Token" }
        }
    })
    .to_string()
}

/// 坏输入 ①：文本层重复键（`serde_json` 会折叠成「后者胜」⇒ 必须在解析前抓）。
fn duplicate_key_schema(fqn: &str) -> String {
    format!(
        "{{\n  \"$id\": \"{fqn}.schema.json\",\n  \"title\": \"{fqn}\",\n  \
         \"$comment\": \"先写的一句\",\n  \"$comment\": \"后写的一句\",\n  \
         \"$defs\": {{}},\n  \"properties\": {{}}\n}}\n"
    )
}

/// 坏输入 ②：`$id` 与文件名不符（三处持有同一事实，逐字相等才成立）。
fn wrong_id_schema(fqn: &str) -> String {
    json!({
        "$id": format!("{fqn}.other.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {}
    })
    .to_string()
}

/// 坏输入 ③：`properties` 的 op 键与 `$defs` 键撞名（同名不成两用）。
fn colliding_schema(fqn: &str) -> String {
    json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": { "Token": { "type": "object", "properties": {} } },
        "properties": {
            "Token": { "x-function": { "params": [], "returns": { "type": "string" } } }
        }
    })
    .to_string()
}

/// 异常（AC-4 ① ② ③）：三类坏输入各一条 `Err`，文案点名接口文件名 + 判据；盘面字节零
/// 变化——文件不落盘，父目录也未被创建（`create_dir_all` 排在闸之后）。
#[tokio::test]
async fn 接口文件写闸三类坏输入零落盘() {
    let dir = tempdir("gate-bad");
    let root = root_of(&dir);
    let path = root.join(interface_rel(SCHEMA_FQN));
    let parent = path.parent().expect("父目录").to_path_buf();
    let cases = [
        ("重复键", duplicate_key_schema(SCHEMA_FQN), "重复声明"),
        (
            "$id不符",
            wrong_id_schema(SCHEMA_FQN),
            "期望 `App.Auth.schema.json`",
        ),
        ("键空间撞名", colliding_schema(SCHEMA_FQN), "同时是操作"),
    ];
    for (label, content, needle) in cases {
        let error =
            match execute(&root, "write", &json!({ "path": path, "content": content })).await {
                Ok(text) => panic!("{label} 必须被写闸拒收，实际通过: {text}"),
                Err(error) => error,
            };
        assert!(
            error.contains("校验失败"),
            "{label} 文案点明校验失败：{error}"
        );
        assert!(
            error.contains("Auth.schema.json"),
            "{label} 文案点名接口文件：{error}"
        );
        assert!(error.contains(needle), "{label} 判据文案：{error}");
        assert!(!path.exists(), "{label} 失败后文件零落盘");
        assert!(!parent.exists(), "{label} 失败后父目录未被创建");
    }
}

/// 正向（AC-4 尾段）：合法接口定义写入成功、落盘字节与入参逐字相等，回执追加
/// 「接口已校验」。
#[tokio::test]
async fn 合法接口文件过闸并回执已校验() {
    let dir = tempdir("gate-ok");
    let root = root_of(&dir);
    let path = root.join(interface_rel(SCHEMA_FQN));
    let content = interface_schema(SCHEMA_FQN);

    let output = execute(&root, "write", &json!({ "path": path, "content": content }))
        .await
        .expect("合法接口定义应过闸");
    assert!(output.contains("已写入"), "既有写入回执：{output}");
    assert!(
        output.contains("接口已校验"),
        "接口文件回执追加「接口已校验」：{output}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("落盘读回"),
        content,
        "落盘字节 == 入参 content（写闸不改写正文）"
    );
}

/// 边界（AC-4 边界形态）：空内容 `Err` 零落盘；缺失多层父目录的合法内容自动建目录并
/// 落盘；1 MB 合法内容（`$comment` 填充）照实落盘；已有文件由合法内容覆写为另一份合法
/// 内容。
#[tokio::test]
async fn 接口文件写闸边界形态() {
    let dir = tempdir("gate-edge");
    let root = root_of(&dir);
    let path = root.join(interface_rel(SCHEMA_FQN));

    let empty = execute(&root, "write", &json!({ "path": path, "content": "" }))
        .await
        .expect_err("空内容不是合法 JSON ⇒ Err");
    assert!(empty.contains("不是合法 JSON"), "空文本文案：{empty}");
    assert!(!path.exists(), "空内容零落盘");

    // 缺失多层父目录（`models` / `App` 两级皆不存在）：合法内容自动建目录并落盘
    let content = interface_schema(SCHEMA_FQN);
    execute(&root, "write", &json!({ "path": path, "content": content }))
        .await
        .expect("缺失父目录自动创建");
    assert!(path.is_file(), "父目录创建后落盘");

    // 1 MB 超长但合法的正文：写闸只判契约，不设体量上限
    let huge = json!({
        "$id": format!("{SCHEMA_FQN}.schema.json"),
        "title": SCHEMA_FQN,
        "$comment": "x".repeat(1024 * 1024),
        "$defs": {},
        "properties": {}
    })
    .to_string();
    let output = execute(&root, "write", &json!({ "path": path, "content": huge }))
        .await
        .expect("超长合法正文应落盘");
    assert!(output.contains("接口已校验"), "合法即过闸：{output}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("读回"),
        huge,
        "1 MB 正文逐字落盘"
    );

    // 覆写：已有的合法上文被另一份合法内容全量替换
    execute(&root, "write", &json!({ "path": path, "content": content }))
        .await
        .expect("覆写成功");
    assert_eq!(
        std::fs::read_to_string(&path).expect("读回"),
        content,
        "覆写为全量替换"
    );
}

/// 边界（射程封闭）：同目录 `<叶段>.md`、`<models>` 外的 `<X>.schema.json`、`<root>` 内
/// 他处的 `schema.json` 一律原样落盘、零校验、回执零「接口已校验」。
#[tokio::test]
async fn 非接口路径零校验零回执() {
    let dir = tempdir("gate-scope");
    let root = root_of(&dir);
    let models = foundation::layout::archi_models_dir(&root);
    let cases = [
        models.join("App").join("Auth.md"),
        root.join(".dev-team/architecture/models-x")
            .join("Auth.schema.json"),
        root.join("schema.json"),
    ];
    for path in cases {
        let output = match execute(
            &root,
            "write",
            &json!({ "path": path, "content": "不是 JSON {" }),
        )
        .await
        {
            Ok(text) => text,
            Err(error) => panic!("{} 不在射程内，不应校验: {error}", path.display()),
        };
        assert!(
            !output.contains("接口已校验"),
            "{} 不在射程内，回执零校验注记: {output}",
            path.display()
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("落盘读回"),
            "不是 JSON {",
            "非接口路径原样落盘"
        );
    }
}

/// 边界（命中判定五形态）：`<models>/**/<叶段>.schema.json` 命中（坏正文即 `Err`）；
/// `<models>` 之外的另一棵树、大写后缀 `.schema.JSON`、`<models>` 的兄弟目录同名文件皆不
/// 命中（坏正文照常落盘）；命中判据是**相对路径**（`archi::schema_fqn` 反查：分层目录段
/// + 无点叶段），不预判叶段是否为模型里的元素——元素身份由闸 ③ 的 `$id` 期望值兜住。
#[tokio::test]
async fn 写闸命中判定五形态() {
    let dir = tempdir("gate-hit");
    let root = root_of(&dir);
    let models = foundation::layout::archi_models_dir(&root);

    let deep = models.join("Deep").join("Dir").join("Auth.schema.json");
    let error = execute(&root, "write", &json!({ "path": deep, "content": "{" }))
        .await
        .expect_err("目录深处的接口文件同属射程");
    assert!(error.contains("接口定义文件"), "命中判据不看层级：{error}");

    let outside_dir = tempdir("gate-hit-outside");
    let outside = outside_dir.path().join("Auth.schema.json");
    let miss = [
        outside,
        models.join("App").join("Auth.schema.JSON"),
        root.join(".dev-team/architecture/models.schema.json"),
    ];
    for path in miss {
        match execute(&root, "write", &json!({ "path": path, "content": "{" })).await {
            Ok(_) => {}
            Err(error) => panic!("{} 不命中射程，应原样落盘: {error}", path.display()),
        }
        assert_eq!(
            std::fs::read_to_string(&path).expect("落盘读回"),
            "{",
            "{} 未过闸、原样落盘",
            path.display()
        );
    }

    // 叶段只要无点即可反查（`is_fqn` 只封路径分隔与空段）：带空格的叶段仍是接口文件，
    // 坏正文被拒。
    let non_fqn = models.join("App").join("weird name.schema.json");
    let error = execute(&root, "write", &json!({ "path": non_fqn, "content": "{" }))
        .await
        .expect_err("叶段可反查即仍是接口文件，坏正文即 Err");
    assert!(error.contains("不是合法 JSON"), "判据文案：{error}");
}

/// 异常 / 正向（`edit`）：校验对象是 `old → new` 替换后的**候选正文**——候选非法则 `Err`
/// 且原文零变化；候选合法则写回并回执；`old_string` 未命中仍走既有文案（闸前）；非接口
/// 路径零回执。
#[tokio::test]
async fn edit校验替换后正文() {
    let dir = tempdir("gate-edit");
    let root = root_of(&dir);
    let path = root.join(interface_rel(SCHEMA_FQN));
    let content = interface_schema(SCHEMA_FQN);
    execute(&root, "write", &json!({ "path": path, "content": content }))
        .await
        .expect("先落一份合法接口定义");

    // 候选非法：把 `$id` 改成与文件名不符
    let broken = execute(
        &root,
        "edit",
        &json!({
            "path": path,
            "old_string": format!("\"$id\":\"{SCHEMA_FQN}.schema.json\""),
            "new_string": format!("\"$id\":\"{SCHEMA_FQN}.other.schema.json\""),
        }),
    )
    .await
    .expect_err("候选正文非法 ⇒ Err");
    assert!(broken.contains("校验失败"), "候选正文过闸：{broken}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("读回"),
        content,
        "候选非法时原文零变化"
    );

    // 候选合法：补一条顶层 `$comment`（合法键，白名单内）。锚点是「键名 + 值」的唯一串，
    // 与 `json!` 的键序无关——`serde_json` 开着 `preserve_order`，按片段猜顺序会脆断。
    let marker = "候选正文已过闸";
    let updated = execute(
        &root,
        "edit",
        &json!({
            "path": path,
            "old_string": format!("\"title\":\"{SCHEMA_FQN}\""),
            "new_string": format!("\"title\":\"{SCHEMA_FQN}\",\"$comment\":\"{marker}\""),
        }),
    )
    .await
    .expect("候选正文合法 ⇒ 写回");
    assert!(updated.contains("接口已校验"), "写回回执：{updated}");
    assert!(
        std::fs::read_to_string(&path)
            .expect("读回")
            .contains(marker),
        "候选正文已落盘"
    );

    // 未命中：既有错误面在闸之前（与接口无关）
    let missing = execute(
        &root,
        "edit",
        &json!({ "path": path, "old_string": "不存在的串", "new_string": "x" }),
    )
    .await
    .expect_err("未命中原样报错");
    assert!(missing.contains("未命中"), "既有文案：{missing}");

    // 非接口路径：零校验零回执
    let plain = write_rel(&root, "notes/todo.md", "接口外的正文");
    let output = execute(
        &root,
        "edit",
        &json!({ "path": plain, "old_string": "正文", "new_string": "不是 JSON {" }),
    )
    .await
    .expect("非接口路径替换成功");
    assert!(!output.contains("接口已校验"), "射程外零回执：{output}");
}

/// 边界（写闸非保护面）：`<archi_models>` 外路径仍由沙箱链拒绝；档位面零变化（`default`
/// 拒 `write`、`acceptEdits` 放行）；源码零 `protect::` 调用（写闸不并入保护面）。
#[test]
fn 写闸非保护面且档位不变() {
    let dir = tempdir("gate-tier");
    let root = root_of(&dir);
    let outside = tempdir("gate-tier-outside");
    let input = json!({
        "path": outside.path().join(format!("{SCHEMA_FQN}.schema.json")),
        "content": interface_schema(SCHEMA_FQN),
    });
    let raw = input_path("write", &input).expect("path 字段在场");
    let denied = check(&root, raw).expect_err("root 外接口文件写入必须被沙箱链拦截");
    assert!(denied.contains("越出 workspace root"), "实际: {denied}");

    let write_tier = crate::sdk::mount::registry()
        .iter()
        .find(|mount| mount.definition.name == "write")
        .expect("write 在挂载清单内")
        .tier;
    assert_eq!(
        write_tier,
        crate::sdk::mount::ToolTier::Write,
        "write 仍 Write 档"
    );
    assert!(
        !crate::sdk::policy::allows(agent::AgentPermissionMode::Default, write_tier),
        "default 档仍拒写"
    );
    assert!(
        crate::sdk::policy::allows(agent::AgentPermissionMode::AcceptEdits, write_tier),
        "acceptEdits 档放行写"
    );

    let source = source_of("src/sdk/tools.rs");
    assert!(
        !source.contains("protect::"),
        "写闸不并入保护面（零 protect 调用）"
    );
}

/// 边界（签名与接线）：`execute` 对外签名逐字不变；`write` / `edit` 调用点各恰一处且传
/// `root`；校验与反查各只有一份（`archi::validate_schema` / `archi::schema_fqn`）。
#[test]
fn 写闸接线单点且对外签名零改() {
    let source = source_of("src/sdk/tools.rs");
    assert!(
        source.contains(
            "pub async fn execute(root: &Path, name: &str, input: &Value) -> Result<String, String>"
        ),
        "execute 对外签名逐字不变"
    );
    assert_eq!(
        source
            .matches("\"write\" => write(root, input).await")
            .count(),
        1,
        "write 调用点恰一处且传 root"
    );
    assert_eq!(
        source
            .matches("\"edit\" => edit(root, input).await")
            .count(),
        1,
        "edit 调用点恰一处且传 root"
    );
    assert_eq!(
        source.matches("archi::validate_schema(").count(),
        1,
        "校验单点（与装载期同一函数）"
    );
    assert_eq!(
        source.matches("archi::schema_fqn(").count(),
        1,
        "文件名反查单点（零第二份后缀切分）"
    );
    assert_eq!(
        source
            .matches("validate_interface(root, &path, &content)")
            .count(),
        1,
        "write 侧过闸恰一处（校验入参正文）"
    );
    assert_eq!(
        source
            .matches("validate_interface(root, &path, &updated)")
            .count(),
        1,
        "edit 侧过闸恰一处（校验的是替换后的候选正文）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：生成物写工具的路径沙箱面（`input_path` 恒 `None`）与常量再导出单点
// ---------------------------------------------------------------------------

/// 生成物写工具名（本体驻 `mount`，本模块经再导出消费）。
const GENERATE_TOOL: &str = crate::sdk::mount::ARCHI_CONTRACT_TOOL;

/// 正向：`input_path(archi_contract, {})` ⇒ `None`（无参数工具：root 取会话 cwd，入参
/// 里不带任何路径类字段）；对照 `read` 的基准臂不被改写。
#[test]
fn 生成物写工具input_path恒none() {
    assert_eq!(
        input_path(GENERATE_TOOL, &json!({})),
        None,
        "无参数工具的提取面恒 None（不进路径沙箱改写面）"
    );
    assert_eq!(
        input_path("read", &json!({"path": "a.md"})),
        Some("a.md"),
        "基准臂不被改写：read 仍取 path"
    );
}

/// 边界：幻觉入参四形态均 `None`——显式 `None` 臂**先于**通用 `path` 提取（否则入参会走
/// 沙箱改写 / 被拒）。
#[test]
fn 生成物写工具幻觉入参恒none() {
    for input in [
        json!({ "path": "src/a.ts" }),
        json!({ "path": 123 }),
        json!({ "file": "a.txt" }),
        json!({ "targeT": null, "path": "" }),
    ] {
        assert_eq!(
            input_path(GENERATE_TOOL, &input),
            None,
            "幻觉入参不进路径沙箱：{input}"
        );
    }
    // 脏入参面（零 panic）：空对象 / 非对象 / 空串
    for input in [json!({}), json!(null), json!([]), json!("str"), json!(0)] {
        assert_eq!(
            input_path(GENERATE_TOOL, &input),
            None,
            "脏入参恒不进路径沙箱：{input}"
        );
    }
}

/// 异常：近名不享豁免——`archi_contract_x` / `archi_contract ` / `ARCHI_CONTRACT` /
/// `archi_contrac` 仍走通用臂（含 `path` 时返回 `Some`，即精确名比较、零前缀嗅探）。
#[test]
fn 生成物写工具近似名落默认path分支() {
    let input = json!({ "path": "src/a.ts" });
    for name in [
        "archi_contract_x",
        "archi_contract ",
        "ARCHI_CONTRACT",
        "archi_contrac",
    ] {
        assert_eq!(
            input_path(name, &input),
            Some("src/a.ts"),
            "近似名 {name:?} 走默认 path 分支（非精确名不命中专用臂）"
        );
        assert_eq!(
            input_path(name, &json!({})),
            None,
            "近似名 {name:?} 无 path 字段 → None"
        );
    }
}

/// 正向：常量同源单点——`crate::sdk::tools::ARCHI_CONTRACT_TOOL` 与
/// `crate::sdk::mount::ARCHI_CONTRACT_TOOL` 同值同源（再导出，零第二份字面）。
#[test]
fn 生成物写工具常量同源再导出() {
    assert_eq!(
        crate::sdk::tools::ARCHI_CONTRACT_TOOL,
        crate::sdk::mount::ARCHI_CONTRACT_TOOL,
        "再导出同源（常量单点）"
    );
    assert_eq!(GENERATE_TOOL, "archi_contract", "线值逐字");
}

/// 异常（源码锚）：`tools.rs` doc 由「七个架构工具（五只读 + 两写）」改「八个 archi 工具
/// （五只读 + 三写：两模型写 + 一生成物写）」，「七个架构工具」零命中；再导出名单含该名且与
/// `mount` 名单逐字一致（同名单，零第二份）。
#[test]
fn 生成物写工具再导出名单与doc同源() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/tools.rs"),
    )
    .expect("读 tools.rs 失败");
    assert!(
        !source.contains("七个架构工具"),
        "旧 doc 措辞「七个架构工具」零命中"
    );
    assert!(
        source.contains("八个 archi 工具"),
        "doc 措辞随动为八个 archi 工具"
    );

    let block_start = source
        .find("pub(crate) use crate::sdk::mount::{")
        .expect("再导出块在案");
    let block_end = block_start + source[block_start..].find("};").expect("再导出块收口");
    let block = &source[block_start..block_end];
    assert!(
        block.contains("ARCHI_CONTRACT_TOOL"),
        "再导出名单含生成物写常量：{block}"
    );
    for name in [
        "ARCHI_DETAIL_TOOL",
        "ARCHI_SEARCH_TOOL",
        "ARCHI_RESOLVE_TOOL",
        "ARCHI_TRACE_TOOL",
        "ARCHI_CHECK_TOOL",
        "ARCHI_ELEMENT_TOOL",
        "ARCHI_RELATION_TOOL",
        "ARCHI_CONTRACT_TOOL",
        "DB_TABLES_TOOL",
        "DB_QUERY_TOOL",
        "PROPOSE_CONFIG_TOOL",
    ] {
        assert!(block.contains(name), "再导出名单含 `{name}`：{block}");
    }
}

// ---------------------------------------------------------------------------
// 射程陈述随动（C13 / AC-7）：`INDEX.toml` 从射程句离场
// ---------------------------------------------------------------------------

/// 正常（源码锚）：`validate_interface` 的射程说明零 `INDEX.toml` 一词，且五类路径
/// （源码 / 文档 / 模型 TOML / `.i.rs` / `.i.ts`）逐类在场——索引退役后射程句仍封闭。
#[test]
fn 射程说明零索引字面且五类在场() {
    let source = source_of("src/sdk/tools.rs");
    assert!(
        !source.contains("INDEX"),
        "索引生成物整批退役：`tools.rs` 全文零 `INDEX` 字面"
    );

    let start = source.find("/// 接口定义写闸").expect("射程说明段在场");
    let doc = source[start..]
        .split("\nfn validate_interface(")
        .next()
        .expect("射程说明段收口");
    assert!(doc.contains("射程封闭"), "射程封闭承诺逐字保留：{doc}");
    for needle in ["源码", "文档", "模型 TOML", "`.i.rs`", "`.i.ts`"] {
        assert!(
            doc.contains(needle),
            "射程句点名五类路径之一 `{needle}`：{doc}"
        );
    }
    assert!(
        doc.contains("校验单点") && doc.contains("archi::validate_schema"),
        "校验单点承诺逐字保留：{doc}"
    );
}

// ---------------------------------------------------------------------------
// 名清单换面（八名再导出 · 旧名零命中）
// ---------------------------------------------------------------------------

/// 正向（名清单换面）：五个新名的常量在 `tools.rs` 再导出可见（编译期即判——名字不存在
/// 本用例不成立），五个旧名的符号在**代码面**零命中（旧名不得留兼容壳 / 转发别名）；
/// `input_path` 对八名恒 `None`（沙箱改写面原样返回，八名都不带路径参数）。
#[test]
fn tools再导出五新名且五旧名零命中() {
    for (constant, value) in [
        ("ARCHI_DETAIL_TOOL", crate::sdk::tools::ARCHI_DETAIL_TOOL),
        ("ARCHI_CHECK_TOOL", crate::sdk::tools::ARCHI_CHECK_TOOL),
        (
            "ARCHI_CONTRACT_TOOL",
            crate::sdk::tools::ARCHI_CONTRACT_TOOL,
        ),
        ("ARCHI_RESOLVE_TOOL", crate::sdk::tools::ARCHI_RESOLVE_TOOL),
        ("ARCHI_TRACE_TOOL", crate::sdk::tools::ARCHI_TRACE_TOOL),
    ] {
        assert!(
            value.starts_with("archi_"),
            "{constant} 的线值形如 `archi_*`：{value}"
        );
        let definition =
            crate::sdk::mount::lookup(value).unwrap_or_else(|| panic!("{constant} 应在挂载清单内"));
        assert_eq!(
            definition.name, value,
            "{constant} 与挂载清单同源（零第二份字面量）"
        );
    }

    let source = source_of("src/sdk/tools.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for tail in ["MODULE", "DRIFT", "GENERATE", "API", "SCAFFOLD"] {
        let retired = ["ARCHI_", tail, "_TOOL"].concat();
        assert!(
            !code.iter().any(|line| line.contains(&retired)),
            "旧名零命中：{retired}"
        );
    }
    assert_eq!(
        ARCHI_EIGHT.len(),
        8,
        "input_path 的穷举面仍是八名（换面不增不减）"
    );
    for name in ARCHI_EIGHT {
        assert_eq!(
            input_path(name, &json!({ "path": "src/a.ts" })),
            None,
            "{name} 的 input_path 恒 None"
        );
    }
}

// ===========================================================================
// 本变更：grep 目录分支的有界枚举 / `.gitignore` 屏蔽链 / 双阈值扫描闸
//
// 全部目录分支行为经 `execute(root, "grep", input)` 分发观测：`grep_dir` 与九个
// 辅助函数均私有，`GrepWalk` / `GrepCandidate` / `GrepGate` 不导出。夹具一律真实
// 落盘（无 fs 替身）：文件海用 0 字节空文件，阈值级大文件用 `File::set_len` 稀疏
// 文件（只提供 `metadata().len()` 读数）。`read_dir` 枚举序 OS 相关，故全部断言
// 只用 `contains` / 行数计数 / 逐行集合，不按输出序、不用顺序相关夹具。
// ===========================================================================

/// 各用例统一的命中探针串。
const NEEDLE: &str = "NEEDLE";

/// 路径归一为 `/` 分隔（目录分支 `display_base` 与命中行同口径）。
fn flat_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 稀疏文件：只落 `metadata().len()` 读数，不写真字节。
fn sparse_file(path: &Path, len: u64) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建稀疏文件父目录失败");
    }
    let file = std::fs::File::create(path).expect("创建稀疏文件失败");
    file.set_len(len).expect("设置稀疏文件长度失败");
}

/// 在 `dir` 下落编号 `from..to` 的 0 字节空文件（文件闸夹具）。
fn bulk_empty_files(dir: &Path, from: usize, to: usize) {
    std::fs::create_dir_all(dir).expect("创建批量目录失败");
    for index in from..to {
        std::fs::File::create(dir.join(format!("f{index:05}.txt"))).expect("创建空文件失败");
    }
}

/// 在 `dir` 下落 `count` 个 1 MB 稀疏文件（字节闸夹具）。
fn bulk_megabyte_files(dir: &Path, count: usize) {
    std::fs::create_dir_all(dir).expect("创建批量目录失败");
    for index in 0..count {
        sparse_file(&dir.join(format!("m{index:05}.bin")), 1_048_576);
    }
}

/// 目录分支执行入口（pattern 固定为 [`NEEDLE`]）。
async fn grep_dir_of(root: &Path, target: &Path) -> Result<String, String> {
    execute(root, "grep", &json!({ "path": target, "pattern": NEEDLE })).await
}

/// 屏蔽首部行逐字构造（`n ∈ 1..=20` 形态）。
fn mask_header(entries: &[&str]) -> String {
    format!(
        "（已按 .gitignore 屏蔽 {} 个路径：{}）",
        entries.len(),
        entries.join("、")
    )
}

/// grep 目录分支区域（`struct GrepWalk` 至 `fn hits_body` 之间）：私有结构、九个
/// 辅助与重写后的 `grep_dir` 全在其中。
fn grep_dir_region(source: &str) -> &str {
    let start = source.find("struct GrepWalk").expect("GrepWalk 定义在案");
    let end = source.find("fn hits_body(").expect("hits_body 定义在案");
    &source[start..end]
}

/// 尽力创建文件符号链接（无权限平台返回 false，用例据此降级该半断言）。
fn try_symlink_file(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        false
    }
}

/// 尽力创建目录符号链接（无权限平台返回 false）。
fn try_symlink_dir(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(target, link).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        false
    }
}

// ---------------------------------------------------------------------------
// 常量真值与源码定义行（`design.md` 公共函数 / API 两行）
// ---------------------------------------------------------------------------

#[test]
fn 扫描闸两常量真值与源码定义行锚定() {
    let files: usize = crate::sdk::tools::MAX_GREP_SCAN_FILES;
    let bytes: u64 = crate::sdk::tools::MAX_GREP_SCAN_BYTES;
    assert_eq!(files, 10_000, "文件闸上限 10000");
    assert_eq!(bytes, 50 * 1024 * 1024, "字节闸上限 50MB（1024² 基数）");
    assert_eq!(bytes, 52_428_800, "50MB 的字面读数");

    let source = source_of("src/sdk/tools.rs");
    let results = "const MAX_GREP_RESULTS: usize = 200;";
    let scan_files = "pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;";
    let scan_bytes = "pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;";
    let result_bytes = "pub(crate) const MAX_RESULT_BYTES: usize = 50_000;";
    for line in [results, scan_files, scan_bytes, result_bytes] {
        assert_eq!(
            source.matches(line).count(),
            1,
            "定义行恰一处且逐字（含 pub(crate) 可见性）：{line}"
        );
    }
    let results_at = source.find(results).expect("MAX_GREP_RESULTS 定义在案");
    let scan_at = source
        .find(scan_files)
        .expect("MAX_GREP_SCAN_FILES 定义在案");
    assert!(
        results_at < scan_at,
        "两扫描闸常量位于 MAX_GREP_RESULTS 之后"
    );
}

// ---------------------------------------------------------------------------
// 目录分支走法（源码自证 · AC-3）
// ---------------------------------------------------------------------------

#[test]
fn 目录分支走法零glob零walkbuilder且枚举区零内容读取() {
    let source = source_of("src/sdk/tools.rs");
    assert_eq!(
        source.matches("glob::glob(").count(),
        1,
        "全文件 `glob::glob(` 恰一处（glob 工具内），grep 目录分支零枚举命中"
    );

    let region = grep_dir_region(&source);
    assert!(
        !region.contains("glob::glob"),
        "grep 目录分支不再用 glob 枚举"
    );
    assert!(
        !region.contains("WalkBuilder"),
        "不用 ignore::WalkBuilder 整包"
    );
    assert!(!region.contains("ignore::Walk"), "不用 ignore 的 Walk 整包");
    assert!(
        region.contains("std::fs::read_dir("),
        "目录枚举走 read_dir 递归"
    );
    assert!(
        region.contains("entry.metadata()"),
        "条目走 DirEntry::metadata"
    );
    assert!(
        source.contains("use ignore::gitignore::{Gitignore, GitignoreBuilder};"),
        "gitignore 模块引用在场"
    );
    assert!(source.contains("use ignore::Match;"), "Match 引用在场");
    assert!(
        region.contains("Match::Ignore(") && region.contains("Match::Whitelist("),
        "匹配链三态（Ignore / Whitelist / None）在场"
    );

    let walk_start = region
        .find("fn walk_grep_dir(")
        .expect("walk_grep_dir 在案");
    let walk_end = region
        .find("fn ancestor_layers(")
        .expect("ancestor_layers 在案");
    assert!(
        !region[walk_start..walk_end].contains("read_to_string"),
        "枚举阶段（walk_grep_dir / walk_dir）零内容读取"
    );
    let gate_start = region.find("fn gate_error(").expect("gate_error 在案");
    let grep_dir_start = region.find("async fn grep_dir(").expect("grep_dir 在案");
    assert!(
        !region[gate_start..grep_dir_start].contains("read_to_string"),
        "闸文案区（gate_error）零内容读取"
    );

    let body = &region[grep_dir_start..];
    let gate_at = body
        .find("if let Some(cause) = walk.gate")
        .expect("闸早退在案");
    let read_at = body.find("read_to_string").expect("内容读取在案");
    assert!(
        gate_at < read_at,
        "越闸早退位于内容读取循环之前（源码位置序）"
    );

    assert!(
        source.contains(
            "async fn grep_dir(dir: &str, matcher: &Regex, context: usize) -> Result<String, String> {"
        ),
        "grep_dir 签名逐字不变"
    );
}

// ---------------------------------------------------------------------------
// 目录分支正常面：空目录 / 仅目录 / 符号链接
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 空目录与仅目录零文件均返回无匹配行() {
    let dir = tempdir("grep-empty-dir");
    let root = root_of(&dir);
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).expect("创建空目录失败");
    let nested = root.join("nested");
    std::fs::create_dir_all(nested.join("a/b/c")).expect("创建嵌套空目录失败");

    for target in [&empty, &nested] {
        let output = grep_dir_of(&root, target).await.expect("空目录非 Err");
        assert_eq!(
            output,
            format!("无匹配行: {NEEDLE}"),
            "空目录不撞闸、零首部：{output}"
        );
        assert!(
            !output.contains("已按 .gitignore 屏蔽"),
            "无屏蔽零首部：{output}"
        );
    }
}

#[tokio::test]
async fn 符号链接条目不跟随不计数且静默跳过() {
    let dir = tempdir("grep-symlink");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, "plain.txt", NEEDLE);

    let outside = tempdir("grep-symlink-out");
    let target = outside.path().join("target.txt");
    std::fs::write(&target, NEEDLE).expect("写链接目标失败");
    let link_file = scan.join("link.txt");
    let file_link = try_symlink_file(&target, &link_file);
    let link_dir = scan.join("linkdir");
    let dir_link = try_symlink_dir(outside.path(), &link_dir);

    let output = grep_dir_of(&root, &scan).await.expect("符号链接不中断扫描");
    assert!(
        output.contains(&format!("{}/plain.txt:1: {NEEDLE}", flat_path(&scan))),
        "普通文件照常命中：{output}"
    );
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "符号链接不记屏蔽：{output}"
    );
    if file_link {
        assert!(
            !output.contains("link.txt"),
            "文件符号链接不跟随、不命中：{output}"
        );
    }
    if dir_link {
        assert!(!output.contains("linkdir"), "目录符号链接不递归：{output}");
    }
}

// ---------------------------------------------------------------------------
// 双阈值扫描闸（AC-1 / AC-2）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 文件闸恰阈通过且越阈拒绝() {
    let dir = tempdir("grep-file-gate");
    let root = root_of(&dir);
    let scan = root.join("scan");
    let scan_files = crate::sdk::tools::MAX_GREP_SCAN_FILES;
    assert_eq!(scan_files, 10_000, "常量真值与文案阈值互证");
    bulk_empty_files(&scan, 0, scan_files);

    let ok = grep_dir_of(&root, &scan)
        .await
        .expect("恰 10000 个文件必须 Ok");
    assert_eq!(
        ok,
        format!("无匹配行: {NEEDLE}"),
        "恰阈过闸（零命中非错误）：{ok}"
    );

    bulk_empty_files(&scan, scan_files, scan_files + 1);
    let error = grep_dir_of(&root, &scan)
        .await
        .expect_err("第 10001 个文件必须撞闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 {}；请缩小 path 到更具体子目录，或先用 glob 定位文件",
            flat_path(&scan)
        ),
        "文件闸 Err 文案逐字"
    );
    assert!(
        error.len() < 50_000,
        "Err 经 cap_result 后原样（未触 50KB 上限）：{}",
        error.len()
    );
}

#[tokio::test]
async fn 目录不计数() {
    let dir = tempdir("grep-dir-not-counted");
    let root = root_of(&dir);

    let mixed = root.join("mixed");
    bulk_empty_files(&mixed, 0, 10_000);
    for index in 0..100 {
        std::fs::create_dir_all(mixed.join(format!("d{index:03}"))).expect("创建空子目录失败");
    }
    let ok = grep_dir_of(&root, &mixed)
        .await
        .expect("10000 文件 + 100 空目录仍 Ok");
    assert_eq!(
        ok,
        format!("无匹配行: {NEEDLE}"),
        "目录不入 file_count（总条目 10100 不撞闸）：{ok}"
    );

    let dirs_only = root.join("dirs-only");
    std::fs::create_dir_all(dirs_only.join("a/b")).expect("创建空子目录失败");
    std::fs::create_dir_all(dirs_only.join("c")).expect("创建空子目录失败");
    let ok = grep_dir_of(&root, &dirs_only)
        .await
        .expect("0 文件 + 若干空目录不撞闸");
    assert_eq!(ok, format!("无匹配行: {NEEDLE}"));
}

#[tokio::test]
async fn 字节闸恰阈通过且越阈按MB一位小数格式化() {
    let dir = tempdir("grep-byte-gate");
    let root = root_of(&dir);
    let scan = root.join("scan");
    let max_bytes = crate::sdk::tools::MAX_GREP_SCAN_BYTES;
    let megabyte_files = (max_bytes / 1_048_576) as usize;
    assert_eq!(megabyte_files, 50, "常量真值与文案阈值互证（50 MB）");
    bulk_megabyte_files(&scan, megabyte_files);

    let ok = grep_dir_of(&root, &scan).await.expect("恰 50MB 必须 Ok");
    assert_eq!(
        ok,
        format!("无匹配行: {NEEDLE}"),
        "累计恰 MAX_GREP_SCAN_BYTES 过闸：{ok}"
    );

    sparse_file(&scan.join("tiny.bin"), 1);
    let error = grep_dir_of(&root, &scan)
        .await
        .expect_err("50 MB + 1 B 必须撞闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：累计已读 50.0 MB（上限 50 MB）——路径 {}；请缩小 path 或改用 glob 定位文件",
            flat_path(&scan)
        ),
        "字节闸 Err 文案逐字（{{:.1}} 一位小数）"
    );

    std::fs::remove_file(scan.join("tiny.bin")).expect("移除 1 字节文件失败");
    sparse_file(&scan.join("half.bin"), 512 * 1024);
    sparse_file(&scan.join("tiny.bin"), 1);
    let error = grep_dir_of(&root, &scan)
        .await
        .expect_err("50.5 MB 必须撞闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：累计已读 50.5 MB（上限 50 MB）——路径 {}；请缩小 path 或改用 glob 定位文件",
            flat_path(&scan)
        ),
        "50.5 MB 舍入读数（1024² 基数锚）"
    );
}

#[tokio::test]
async fn 同文件双跨时文件闸胜出() {
    let dir = tempdir("grep-double-gate");
    let root = root_of(&dir);
    let scan = root.join("scan");
    // 10001 个等大文件：任取 10000 个的字节和 52_420_000（未越 52_428_800），
    // 第 10001 个文件同时在文件计数与字节和上双跨 —— 判定序固定下无论枚举序都
    // 由文件闸先停。
    for index in 0..10_001 {
        sparse_file(&scan.join(format!("f{index:05}.bin")), 5_242);
    }

    let error = grep_dir_of(&root, &scan).await.expect_err("必须撞闸");
    assert!(
        error.contains("已枚举 10001 个文件（上限 10000）"),
        "同文件双跨 → 文件闸胜出：{error}"
    );
    assert!(!error.contains("累计已读"), "不落字节闸文案：{error}");
    assert!(!error.contains("MB"), "全文零 MB 读数：{error}");
}

#[tokio::test]
async fn 越闸不返回任何部分结果() {
    let dir = tempdir("grep-gate-no-partial");
    let root = root_of(&dir);
    let scan = root.join("scan");
    for index in 0..10_000 {
        write_rel(&scan, &format!("f{index:05}.txt"), &format!("{NEEDLE}\n"));
    }
    write_rel(&scan, "f10000.txt", "");

    let error = grep_dir_of(&root, &scan).await.expect_err("越闸必须 Err");
    assert!(
        error.contains("已枚举 10001 个文件（上限 10000）"),
        "撞文件闸：{error}"
    );
    assert!(!error.contains("无匹配行"), "不含占位：{error}");
    assert!(!error.contains("已截断"), "不含截断尾注：{error}");
    assert!(!error.contains(NEEDLE), "不含任何命中行：{error}");
}

#[tokio::test]
async fn 拒绝面零内容读取() {
    let dir = tempdir("grep-gate-no-read");
    let root = root_of(&dir);
    let scan = root.join("scan");
    bulk_megabyte_files(&scan, 51);

    let error = grep_dir_of(&root, &scan)
        .await
        .expect_err("越字节闸必须 Err");
    assert!(
        error.starts_with("扫描范围过大：累计已读"),
        "撞字节闸：{error}"
    );
    assert!(!error.contains(NEEDLE), "零命中行：{error}");
    assert!(!error.contains("无匹配行"), "零占位：{error}");
    assert!(!error.contains("已截断"), "零截断尾注：{error}");

    // 带可命中内容的文件混在越闸目录树：内容阶段未运行、无部分命中
    write_rel(&scan, "hit.txt", NEEDLE);
    let error = grep_dir_of(&root, &scan)
        .await
        .expect_err("混入命中内容仍 Err");
    assert!(
        error.starts_with("扫描范围过大：累计已读"),
        "仍撞字节闸：{error}"
    );
    assert!(!error.contains("hit.txt"), "零部分命中：{error}");
    assert!(!error.contains("已截断"), "零截断尾注：{error}");
}

// ---------------------------------------------------------------------------
// `.gitignore` 屏蔽语义（AC-4 / AC-5）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 被屏蔽条目不计数() {
    let dir = tempdir("grep-masked-not-counted");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "node_modules/\nbig.bin\n");
    bulk_empty_files(&scan.join("node_modules"), 0, 10_001);
    sparse_file(&scan.join("big.bin"), 51 * 1024 * 1024);
    write_rel(&scan, "visible.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan)
        .await
        .expect("屏蔽条目不计数 → 两闸均不撞");
    let mut lines = output.lines();
    assert_eq!(
        lines.next().expect("首部行"),
        "（已按 .gitignore 屏蔽 2 个路径：big.bin、node_modules/）",
        "先屏蔽后计数：首部逐字（字典序）"
    );
    assert_eq!(
        lines.next().expect("命中行"),
        format!("{}/visible.txt:1: {NEEDLE}", flat_path(&scan)),
        "命中仅来自 visible.txt"
    );
    assert_eq!(lines.next(), None, "无多余行：{output}");
}

#[tokio::test]
async fn 非git目录gitignore生效且点条目照扫() {
    let dir = tempdir("grep-gitignore-nogit");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "secret.txt\n");
    write_rel(&scan, "keep.txt", NEEDLE);
    write_rel(&scan, "secret.txt", NEEDLE);
    write_rel(&scan, ".hidden.txt", NEEDLE);
    write_rel(&scan, ".dev-team/visible.txt", NEEDLE);
    write_rel(&scan, ".tsbuildinfo/cache.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan)
        .await
        .expect("非 git 目录 .gitignore 照样生效");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some("（已按 .gitignore 屏蔽 1 个路径：secret.txt）"),
        "首部行逐字：{output}"
    );
    assert_eq!(
        lines
            .get(1)
            .map(|line| line.contains(&format!(":1: {NEEDLE}"))),
        Some(true),
        "首部行后直接接命中行：{output}"
    );
    for rel in [
        "keep.txt",
        ".hidden.txt",
        ".dev-team/visible.txt",
        ".tsbuildinfo/cache.txt",
    ] {
        assert!(
            output.contains(&format!("{}/{rel}:1: {NEEDLE}", flat_path(&scan))),
            "{rel} 应命中（点文件 / 点目录照扫）：{output}"
        );
    }
    assert!(
        !output.contains(&format!("{}/secret.txt", flat_path(&scan))),
        "被屏蔽文件零命中：{output}"
    );
}

#[tokio::test]
async fn hidden为false且git目录无特判() {
    let dir = tempdir("grep-hidden-false");
    let root = root_of(&dir);

    let open = root.join("open");
    write_rel(&open, ".git/needle.txt", NEEDLE);
    write_rel(&open, ".claude/a.txt", NEEDLE);
    write_rel(&open, ".eslintrc.js", NEEDLE);
    let output = grep_dir_of(&root, &open).await.expect("点条目照扫");
    for rel in [".git/needle.txt", ".claude/a.txt", ".eslintrc.js"] {
        assert!(
            output.contains(&format!("{}/{rel}:1: {NEEDLE}", flat_path(&open))),
            "{rel} 无规则时照扫命中：{output}"
        );
    }
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "无屏蔽零首部：{output}"
    );

    let gated = root.join("gated");
    write_rel(&gated, ".gitignore", ".git/\n");
    write_rel(&gated, ".git/needle.txt", NEEDLE);
    write_rel(&gated, ".claude/a.txt", NEEDLE);
    let output = grep_dir_of(&root, &gated).await.expect("规则可挡 .git");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：.git/）"),
        ".git/ 一条、带 / 尾缀：{output}"
    );
    assert!(
        !output.contains(".git/needle.txt"),
        ".git 内零命中：{output}"
    );
    assert!(
        output.contains(&format!("{}/.claude/a.txt:1: {NEEDLE}", flat_path(&gated))),
        "点目录两形态下均照扫：{output}"
    );
}

#[tokio::test]
async fn 否定规则与最深优先() {
    let dir = tempdir("grep-negation");
    let root = root_of(&dir);

    let same = root.join("same");
    write_rel(&same, ".gitignore", "*.log\n!important.log\n");
    write_rel(&same, "a.log", NEEDLE);
    write_rel(&same, "important.log", NEEDLE);
    let output = grep_dir_of(&root, &same).await.expect("同层否定生效");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：a.log）"),
        "首部仅列 a.log：{output}"
    );
    assert!(
        output.contains(&format!("{}/important.log:1: {NEEDLE}", flat_path(&same))),
        "`!` 否定行命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/a.log:1:", flat_path(&same))),
        "a.log 被屏蔽：{output}"
    );

    let deep = root.join("deep");
    write_rel(&deep, ".gitignore", "*.log\n");
    write_rel(&deep, "sub/.gitignore", "!keep.log\n");
    write_rel(&deep, "sub/keep.log", NEEDLE);
    write_rel(&deep, "sub/drop.log", NEEDLE);
    let output = grep_dir_of(&root, &deep).await.expect("深层否定胜出");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：sub/drop.log）"),
        "深层 Whitelist 停、不再问外层：{output}"
    );
    assert!(
        output.contains(&format!("{}/sub/keep.log:1: {NEEDLE}", flat_path(&deep))),
        "sub/keep.log 命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/sub/drop.log:1:", flat_path(&deep))),
        "sub/drop.log 被外层屏蔽：{output}"
    );
}

#[tokio::test]
async fn 目录型规则整目录一条且否定翻不了案() {
    let dir = tempdir("grep-dir-rule");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(
        &scan,
        ".gitignore",
        "node_modules/\n!node_modules/keep.txt\n",
    );
    write_rel(&scan, "node_modules/keep.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("目录型规则生效");
    assert_eq!(
        output,
        format!("（已按 .gitignore 屏蔽 1 个路径：node_modules/）\n无匹配行: {NEEDLE}"),
        "整目录一条、不下降、否定翻不了案：{output}"
    );
}

#[tokio::test]
async fn 带路径规则按锚点相对路径匹配() {
    let dir = tempdir("grep-path-rule");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "/top.txt\nsub/deep/secret.txt\n");
    write_rel(&scan, "top.txt", NEEDLE);
    write_rel(&scan, "other/top.txt", NEEDLE);
    write_rel(&scan, "sub/deep/secret.txt", NEEDLE);
    write_rel(&scan, "other/secret.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("带路径规则生效");
    let expected_header = mask_header(&["sub/deep/secret.txt", "top.txt"]);
    assert_eq!(
        output.lines().next(),
        Some(expected_header.as_str()),
        "首部列两条锚点相对路径：{output}"
    );
    assert!(
        output.contains(&format!("{}/other/top.txt:1: {NEEDLE}", flat_path(&scan))),
        "other/top.txt 不被 /top.txt 命中：{output}"
    );
    assert!(
        output.contains(&format!(
            "{}/other/secret.txt:1: {NEEDLE}",
            flat_path(&scan)
        )),
        "other/secret.txt 不被带路径规则命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/top.txt:1:", flat_path(&scan))),
        "top.txt 被屏蔽：{output}"
    );
    assert!(
        !output.contains(&format!("{}/sub/deep/secret.txt:1:", flat_path(&scan))),
        "sub/deep/secret.txt 被屏蔽：{output}"
    );
}

#[tokio::test]
async fn 父级链与嵌套gitignore同时生效() {
    let dir = tempdir("grep-ancestor-nested");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "app/openspec.txt\n");
    let anchor = proj.join("app");
    write_rel(&anchor, "openspec.txt", NEEDLE);
    write_rel(&anchor, "sub/.gitignore", "nested_secret.txt\n");
    write_rel(&anchor, "sub/nested_secret.txt", NEEDLE);
    write_rel(&anchor, "plain.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor)
        .await
        .expect("父级链 + 嵌套同时生效");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 2 个路径：openspec.txt、sub/nested_secret.txt）"),
        "两条规则同列首部（锚点相对、字典序）：{output}"
    );
    assert!(
        output.contains(&format!("{}/plain.txt:1: {NEEDLE}", flat_path(&anchor))),
        "其余文件命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/openspec.txt:1:", flat_path(&anchor))),
        "父级规则命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/sub/nested_secret.txt:1:", flat_path(&anchor))),
        "嵌套规则命中：{output}"
    );

    // `.gitignore` 文件自身不被规则屏蔽（可见、可扫）
    let visible = execute(
        &root,
        "grep",
        &json!({ "path": anchor, "pattern": "nested_secret" }),
    )
    .await
    .expect("grep 成功");
    assert!(
        visible.contains(&format!(
            "{}/sub/.gitignore:1: nested_secret.txt",
            flat_path(&anchor)
        )),
        ".gitignore 自身可见：{visible}"
    );
}

#[tokio::test]
async fn 多级祖先链逐级生效且深层否定胜出() {
    let dir = tempdir("grep-ancestor-chain");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "a.tmp\nkeep.tmp\n");
    std::fs::create_dir_all(proj.join("mid")).expect("创建中间层失败");
    write_rel(&proj, "mid/near/.gitignore", "c.tmp\n!keep.tmp\n");
    let anchor = proj.join("mid/near/app");
    write_rel(&anchor, "a.tmp", NEEDLE);
    write_rel(&anchor, "c.tmp", NEEDLE);
    write_rel(&anchor, "keep.tmp", NEEDLE);
    write_rel(&anchor, "b.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor).await.expect("祖先链逐级生效");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 2 个路径：a.tmp、c.tmp）"),
        "两层规则全部生效（字典序）：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.tmp:1: {NEEDLE}", flat_path(&anchor))),
        "深层 `!` 行胜出（浅层规则被翻案）：{output}"
    );
    assert!(
        output.contains(&format!("{}/b.txt:1: {NEEDLE}", flat_path(&anchor))),
        "其余文件命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/a.tmp:1:", flat_path(&anchor))),
        "浅层规则屏蔽 a.tmp：{output}"
    );
    assert!(
        !output.contains(&format!("{}/c.tmp:1:", flat_path(&anchor))),
        "深层规则屏蔽 c.tmp：{output}"
    );
}

#[tokio::test]
async fn 不读git_exclude与git索引_屏蔽源只认gitignore() {
    let dir = tempdir("grep-no-git-exclude");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".git/info/exclude", "secret.txt\n");
    write_rel(&scan, "secret.txt", NEEDLE);
    write_rel(&scan, "keep.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan)
        .await
        .expect("屏蔽源只认 .gitignore 文件链");
    assert!(
        output.contains(&format!("{}/secret.txt:1: {NEEDLE}", flat_path(&scan))),
        ".git/info/exclude 不是屏蔽源：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&scan))),
        "其余文件命中：{output}"
    );
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "无 .gitignore → 零首部：{output}"
    );
    assert_eq!(output.lines().count(), 2, "仅两条命中行：{output}");
}

#[tokio::test]
async fn gitignore形态边界四形态() {
    let dir = tempdir("grep-gitignore-shapes");
    let root = root_of(&dir);

    // ① 0 字节与仅注释 + 空行的 .gitignore → 无屏蔽、零首部
    let zero = root.join("zero");
    write_rel(&zero, ".gitignore", "");
    write_rel(&zero, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &zero)
        .await
        .expect("零字节 .gitignore 不炸");
    assert_eq!(
        output,
        format!("{}/keep.txt:1: {NEEDLE}", flat_path(&zero)),
        "零字节 .gitignore 零首部：{output}"
    );

    let comment_only = root.join("comment-only");
    write_rel(&comment_only, ".gitignore", "# 注释\n\n");
    write_rel(&comment_only, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &comment_only)
        .await
        .expect("纯注释 .gitignore 不炸");
    assert_eq!(
        output,
        format!("{}/keep.txt:1: {NEEDLE}", flat_path(&comment_only)),
        "纯注释 .gitignore 零首部：{output}"
    );

    // ② CRLF 行尾规则仍屏蔽
    let crlf = root.join("crlf");
    write_rel(&crlf, ".gitignore", "secret.txt\r\n");
    write_rel(&crlf, "secret.txt", NEEDLE);
    write_rel(&crlf, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &crlf).await.expect("CRLF 规则生效");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：secret.txt）"),
        "CRLF 行尾仍屏蔽：{output}"
    );
    assert!(
        !output.contains(&format!("{}/secret.txt:1:", flat_path(&crlf))),
        "被屏蔽文件零命中：{output}"
    );

    // ③ 中文 / 空格 / emoji 文件名精确匹配、首部逐字保留
    let special = root.join("special");
    write_rel(&special, ".gitignore", "中文 文件.txt\nemoji 🎉.txt\n");
    write_rel(&special, "中文 文件.txt", NEEDLE);
    write_rel(&special, "emoji 🎉.txt", NEEDLE);
    write_rel(&special, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &special).await.expect("特殊字符名匹配");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 2 个路径：emoji 🎉.txt、中文 文件.txt）"),
        "名称逐字保留（字典序）：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&special))),
        "其余文件命中：{output}"
    );

    // ④ 注释行与转义 `\#` 行：零 panic、零 Err
    let escape = root.join("escape");
    write_rel(&escape, ".gitignore", "# 注释行\n\\#literal.txt\n");
    write_rel(&escape, "#literal.txt", NEEDLE);
    write_rel(&escape, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &escape)
        .await
        .expect("转义行与注释行不炸");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：#literal.txt）"),
        "`\\#` 字面行生效：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&escape))),
        "其余文件命中：{output}"
    );
}

#[tokio::test]
async fn gitignore非文件与读失败静默忽略() {
    let dir = tempdir("grep-gitignore-not-file");
    let root = root_of(&dir);

    // ① 名为 `.gitignore` 的目录 → 不建规则层、不崩溃，其余文件照常命中、无首部
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore/inner.txt", NEEDLE);
    write_rel(&scan, "keep.txt", NEEDLE);
    let output = grep_dir_of(&root, &scan)
        .await
        .expect("目录型 .gitignore 不炸");
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "不建规则层、零首部：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&scan))),
        "其余文件照常命中：{output}"
    );
    assert!(
        output.contains(&format!(
            "{}/.gitignore/inner.txt:1: {NEEDLE}",
            flat_path(&scan)
        )),
        "同名目录按其普通目录照扫：{output}"
    );

    // ② `.gitignore` 不可读（unix 权限位构造；进程仍可读时只保 ①）
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let gated = root.join("unreadable");
        let gitignore = write_rel(&gated, ".gitignore", "secret.txt\n");
        write_rel(&gated, "secret.txt", NEEDLE);
        write_rel(&gated, "keep.txt", NEEDLE);
        std::fs::set_permissions(&gitignore, std::fs::Permissions::from_mode(0o000))
            .expect("降低 .gitignore 权限失败");
        if std::fs::read_to_string(&gitignore).is_err() {
            let output = grep_dir_of(&root, &gated).await.expect("读失败仍 Ok");
            assert!(
                !output.contains("已按 .gitignore 屏蔽"),
                "读失败静默不建层、不记屏蔽：{output}"
            );
            assert!(
                output.contains(&format!("{}/secret.txt:1: {NEEDLE}", flat_path(&gated))),
                "扫描不中断：{output}"
            );
        }
        std::fs::set_permissions(&gitignore, std::fs::Permissions::from_mode(0o644))
            .expect("恢复 .gitignore 权限失败");
    }
}

#[test]
fn 依赖接入ignore紧跟glob之后且workspace根已声明() {
    let manifest = source_of("Cargo.toml");
    let lines: Vec<&str> = manifest.lines().map(str::trim).collect();

    let glob_at = lines
        .iter()
        .position(|line| *line == "glob = { workspace = true }")
        .expect("glob 依赖行保留在案");
    assert_eq!(
        lines
            .iter()
            .filter(|line| **line == "glob = { workspace = true }")
            .count(),
        1,
        "glob 依赖行恰一处（glob 工具仍用）"
    );
    let ignore_at = lines
        .iter()
        .position(|line| *line == "ignore = { workspace = true }")
        .expect("ignore 依赖行在案");
    assert_eq!(
        lines
            .iter()
            .filter(|line| **line == "ignore = { workspace = true }")
            .count(),
        1,
        "ignore 依赖行恰一处"
    );
    assert!(glob_at < ignore_at, "ignore 排在 glob 之后");
    let between = &lines[glob_at + 1..ignore_at];
    assert!(
        between
            .iter()
            .all(|line| line.starts_with('#') || line.is_empty()),
        "ignore 紧跟 glob 之后（行间仅注释）：{between:?}"
    );

    let workspace_manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.toml"))
            .expect("读取 workspace 根 Cargo.toml 失败");
    assert!(
        workspace_manifest
            .lines()
            .any(|line| line.trim() == "ignore = \"0.4\""),
        "workspace 根 ignore 版本行在盘（零新增包）"
    );
}

// ---------------------------------------------------------------------------
// 锚点豁免 L1（AC-5）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 锚点自身免屏蔽且首部不含锚点路径() {
    let dir = tempdir("grep-anchor-exempt");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "ignored_dir/\n");
    let anchor = proj.join("ignored_dir");
    write_rel(&anchor, "inside.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor)
        .await
        .expect("显式 ignored 锚点仍可扫");
    let expected_hit = format!("{}/inside.txt:1: {NEEDLE}", flat_path(&anchor));
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines,
        vec![expected_hit.as_str()],
        "锚点自身从不参与匹配（零首部）：{output}"
    );
}

#[tokio::test]
async fn 祖先gitignore对锚点内子路径仍生效() {
    let dir = tempdir("grep-anchor-l1-subpaths");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(
        &proj,
        ".gitignore",
        "ignored_dir/\n*.log\nlogs_dir/\nignored_dir/notes/outer_hidden.txt\n",
    );
    let anchor = proj.join("ignored_dir");
    write_rel(&anchor, "x.log", NEEDLE);
    write_rel(&anchor, "logs_dir/a.txt", NEEDLE);
    write_rel(&anchor, "notes/outer_hidden.txt", NEEDLE);
    write_rel(&anchor, "notes/visible.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor).await.expect("祖先规则仍生效");
    let expected_header = mask_header(&["logs_dir/", "notes/outer_hidden.txt", "x.log"]);
    assert_eq!(
        output.lines().next(),
        Some(expected_header.as_str()),
        "三条祖先规则同列首部（字典序）：{output}"
    );
    assert!(
        output.contains(&format!(
            "{}/notes/visible.txt:1: {NEEDLE}",
            flat_path(&anchor)
        )),
        "未命中规则的文件照常命中：{output}"
    );
    for masked in ["x.log", "logs_dir/a.txt", "notes/outer_hidden.txt"] {
        assert!(
            !output.contains(&format!("{}/{masked}:1:", flat_path(&anchor))),
            "{masked} 被祖先规则屏蔽：{output}"
        );
    }
}

#[tokio::test]
async fn 锚点自己的gitignore与嵌套gitignore仍生效() {
    let dir = tempdir("grep-anchor-own-gitignore");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "ignored_dir/\n");
    let anchor = proj.join("ignored_dir");
    write_rel(&anchor, ".gitignore", "inner_secret.txt\n");
    write_rel(&anchor, "inner_secret.txt", NEEDLE);
    write_rel(&anchor, "sub/.gitignore", "nested_secret.txt\n");
    write_rel(&anchor, "sub/nested_secret.txt", NEEDLE);
    write_rel(&anchor, "keep.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor).await.expect("锚点内规则生效");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 2 个路径：inner_secret.txt、sub/nested_secret.txt）"),
        "锚点层与嵌套层同列首部：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&anchor))),
        "其余文件命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/inner_secret.txt:1:", flat_path(&anchor))),
        "锚点层规则命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/sub/nested_secret.txt:1:", flat_path(&anchor))),
        "嵌套层规则命中：{output}"
    );

    // 两份 `.gitignore` 自身可见（可被扫描）
    let visible = execute(
        &root,
        "grep",
        &json!({ "path": anchor, "pattern": "secret" }),
    )
    .await
    .expect("grep 成功");
    assert!(
        visible.contains(&format!(
            "{}/.gitignore:1: inner_secret.txt",
            flat_path(&anchor)
        )),
        "锚点 .gitignore 可见：{visible}"
    );
    assert!(
        visible.contains(&format!(
            "{}/sub/.gitignore:1: nested_secret.txt",
            flat_path(&anchor)
        )),
        "嵌套 .gitignore 可见：{visible}"
    );
}

#[tokio::test]
async fn 显式文件锚点无屏蔽层无闸无首部() {
    let dir = tempdir("grep-file-anchor");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "secret.txt\n");
    let secret = write_rel(&scan, "secret.txt", NEEDLE);

    let output = execute(&root, "grep", &json!({ "path": secret, "pattern": NEEDLE }))
        .await
        .expect("显式 ignored 文件照常命中");
    assert_eq!(
        output,
        format!("{}:1: {NEEDLE}", secret.display()),
        "单文件分支无屏蔽层、无首部（路径沿用入参原样）：{output}"
    );

    let huge = root.join("huge.bin");
    sparse_file(&huge, 51 * 1024 * 1024);
    let output = execute(&root, "grep", &json!({ "path": huge, "pattern": NEEDLE }))
        .await
        .expect("显式文件无扫描闸");
    assert_eq!(
        output,
        format!("无匹配行: {NEEDLE}"),
        "51 MB 单文件仍 Ok：{output}"
    );

    let missing = execute(
        &root,
        "grep",
        &json!({ "path": root.join("no-such"), "pattern": NEEDLE }),
    )
    .await
    .expect_err("缺失路径必须 Err");
    assert!(
        missing.contains("读取失败"),
        "既有单文件读取错误语义保留：{missing}"
    );
}

// ---------------------------------------------------------------------------
// 路径形态与显示基座（DD2）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 路径形态与显示基座归一() {
    let dir = tempdir("grep-path-shape");
    let root = root_of(&dir);
    let scan = root.join("dir");
    write_rel(&scan, ".gitignore", "hidden.txt\n");
    write_rel(&scan, "hidden.txt", NEEDLE);
    write_rel(&scan, "hit.txt", NEEDLE);

    let bare = grep_dir_of(&root, &scan).await.expect("不带尾斜杠");
    let with_slash = execute(
        &root,
        "grep",
        &json!({ "path": format!("{}/", flat_path(&scan)), "pattern": NEEDLE }),
    )
    .await
    .expect("带尾斜杠");
    assert_eq!(bare, with_slash, "两形态输出一致（display_base 去尾斜杠）");
    assert!(!bare.contains("//"), "无双斜杠：{bare}");
    assert!(!bare.contains('\\'), "无反斜杠：{bare}");
    assert_eq!(
        bare.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：hidden.txt）"),
        "屏蔽条目为锚点相对路径（无 display_base 前缀）：{bare}"
    );
    assert!(
        bare.contains(&format!("{}/hit.txt:1: {NEEDLE}", flat_path(&scan))),
        "命中行路径归一：{bare}"
    );

    let special = root.join("中文 目录 🎉");
    write_rel(&special, ".gitignore", "skip.txt\n");
    write_rel(&special, "skip.txt", NEEDLE);
    write_rel(&special, "hit.txt", NEEDLE);
    let output = grep_dir_of(&root, &special).await.expect("特殊目录名");
    assert_eq!(
        output.lines().next(),
        Some("（已按 .gitignore 屏蔽 1 个路径：skip.txt）"),
        "屏蔽条目无 display_base 前缀、无反斜杠：{output}"
    );
    assert!(
        output.contains(&format!("{}/hit.txt:1: {NEEDLE}", flat_path(&special))),
        "命中行逐字保留目录名与 / 分隔：{output}"
    );
    assert!(!output.contains('\\'), "无反斜杠：{output}");
}

// ---------------------------------------------------------------------------
// 锚点根 `*` 独立豁免（AC-6）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 锚点根gitignore含星则整份跳过且零提示() {
    let dir = tempdir("grep-root-star-skip");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "*\n");
    write_rel(&scan, "a.txt", NEEDLE);
    write_rel(&scan, "sub/b.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("根 * 整份跳过");
    assert_eq!(output.lines().count(), 2, "两文件均可见可扫：{output}");
    assert!(
        output.contains(&format!("{}/a.txt:1: {NEEDLE}", flat_path(&scan))),
        "a.txt 命中：{output}"
    );
    assert!(
        output.contains(&format!("{}/sub/b.txt:1: {NEEDLE}", flat_path(&scan))),
        "sub/b.txt 命中：{output}"
    );
    assert!(!output.contains("屏蔽"), "零首部、零屏蔽提示：{output}");
    assert!(!output.contains("豁免"), "零豁免提示：{output}");
}

#[tokio::test]
async fn 星号线trim形态与混写规则均触发整份跳过() {
    let dir = tempdir("grep-star-trim");
    let root = root_of(&dir);

    for (index, content) in ["  *  \n", "*\t\n", " *\n"].iter().enumerate() {
        let scan = root.join(format!("trim-{index}"));
        write_rel(&scan, ".gitignore", content);
        write_rel(&scan, "a.txt", NEEDLE);
        let output = grep_dir_of(&root, &scan)
            .await
            .unwrap_or_else(|error| panic!("形态 {content:?} 不应 Err：{error}"));
        assert_eq!(
            output,
            format!("{}/a.txt:1: {NEEDLE}", flat_path(&scan)),
            "trim 形态 {content:?} 触发整份跳过（零屏蔽）：{output}"
        );
    }

    let mixed = root.join("mixed");
    write_rel(&mixed, ".gitignore", "*.log\n*\n");
    write_rel(&mixed, "a.log", NEEDLE);
    let output = grep_dir_of(&root, &mixed).await.expect("混写整份跳过");
    assert_eq!(
        output,
        format!("{}/a.log:1: {NEEDLE}", flat_path(&mixed)),
        "含 * 即整份跳过（*.log 亦不生效）：{output}"
    );

    let interleaved = root.join("interleaved");
    write_rel(&interleaved, ".gitignore", "# 头注\n*\n# 尾注\n");
    write_rel(&interleaved, "a.txt", NEEDLE);
    let output = grep_dir_of(&root, &interleaved)
        .await
        .expect("夹行形态触发");
    assert_eq!(
        output,
        format!("{}/a.txt:1: {NEEDLE}", flat_path(&interleaved)),
        "* 位于注释之间同样触发：{output}"
    );
}

#[tokio::test]
async fn 星号加否定行副作用按已接受语义生效() {
    let dir = tempdir("grep-star-negate");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "*\n!keep.txt\n");
    write_rel(&scan, "keep.txt", NEEDLE);
    write_rel(&scan, "other.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan)
        .await
        .expect("整份跳过 → 两文件都可见");
    assert_eq!(
        output.lines().count(),
        2,
        "keep.txt 与 other.txt 均命中（副作用按 spec 认账）：{output}"
    );
    assert!(
        output.contains(&format!("{}/keep.txt:1: {NEEDLE}", flat_path(&scan))),
        "keep.txt 命中：{output}"
    );
    assert!(
        output.contains(&format!("{}/other.txt:1: {NEEDLE}", flat_path(&scan))),
        "other.txt 亦命中：{output}"
    );
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "无首部行：{output}"
    );
}

#[tokio::test]
async fn 根星豁免后外层与嵌套规则仍生效() {
    let dir = tempdir("grep-root-star-others");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "*.log\n");
    let anchor = proj.join("app");
    write_rel(&anchor, ".gitignore", "*\n");
    write_rel(&anchor, "x.log", NEEDLE);
    write_rel(&anchor, "a.txt", NEEDLE);
    write_rel(&anchor, "nested/.gitignore", "*\n");
    write_rel(&anchor, "nested/b.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor)
        .await
        .expect("外层与嵌套规则仍生效");
    // nested 层的 `*` 也匹配 `.gitignore` 自身，故清单三条（字典序）
    let expected_header = mask_header(&["nested/.gitignore", "nested/b.txt", "x.log"]);
    assert_eq!(
        output.lines().next(),
        Some(expected_header.as_str()),
        "祖先层与嵌套层照建：{output}"
    );
    assert!(
        output.contains(&format!("{}/a.txt:1: {NEEDLE}", flat_path(&anchor))),
        "a.txt 命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/nested/b.txt:1:", flat_path(&anchor))),
        "嵌套 `*` 仍屏蔽：{output}"
    );
    assert!(
        !output.contains(&format!("{}/x.log:1:", flat_path(&anchor))),
        "祖先规则仍屏蔽：{output}"
    );
}

#[tokio::test]
async fn 祖先层星不豁免且零文件可扫收敛一句() {
    let dir = tempdir("grep-ancestor-star");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "*\n");
    let anchor = proj.join("app");
    write_rel(&anchor, "a.txt", NEEDLE);
    write_rel(&anchor, "sub/b.txt", NEEDLE);

    let output = grep_dir_of(&root, &anchor)
        .await
        .expect("祖先 * 全屏蔽仍是 Ok");
    assert_eq!(
        output,
        format!(
            "（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）\n无匹配行: {NEEDLE}"
        ),
        "收敛一句、不逐条列：{output}"
    );
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "不逐条列屏蔽清单：{output}"
    );
}

#[tokio::test]
async fn 嵌套层星不豁免且首部为常规形态() {
    let dir = tempdir("grep-nested-star");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, "a.txt", NEEDLE);
    write_rel(&scan, "nested/.gitignore", "*\n");
    write_rel(&scan, "nested/b.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("嵌套 * 照建层");
    let expected_header = mask_header(&["nested/.gitignore", "nested/b.txt"]);
    assert_eq!(
        output.lines().next(),
        Some(expected_header.as_str()),
        "常规形态首部（非收敛句）：{output}"
    );
    assert!(
        output.contains(&format!("{}/a.txt:1: {NEEDLE}", flat_path(&scan))),
        "a.txt 命中：{output}"
    );
    assert!(
        !output.contains(&format!("{}/nested/b.txt:1:", flat_path(&scan))),
        "nested/b.txt 被屏蔽：{output}"
    );
    assert!(
        !output.contains("0 文件可扫"),
        "files 非空 → 不走收敛句：{output}"
    );
}

// ---------------------------------------------------------------------------
// 屏蔽路径回报与结果拼接（AC-7）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 首部行六条样本逐字() {
    let dir = tempdir("grep-mask-six");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(
        &scan,
        ".gitignore",
        ".tsbuildinfo/\n_stryker-tmp/\ndist/\nnode_modules/\nopenspec/\npnpm-lock.yaml\n",
    );
    for dirname in [
        ".tsbuildinfo",
        "_stryker-tmp",
        "dist",
        "node_modules",
        "openspec",
    ] {
        write_rel(&scan, &format!("{dirname}/x.txt"), NEEDLE);
    }
    write_rel(&scan, "pnpm-lock.yaml", NEEDLE);
    write_rel(&scan, "hit.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("六条样本");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some("（已按 .gitignore 屏蔽 6 个路径：.tsbuildinfo/、_stryker-tmp/、dist/、node_modules/、openspec/、pnpm-lock.yaml）"),
        "目录带 / 尾缀、文件无尾缀、字典序：{output}"
    );
    let expected_hit = format!("{}/hit.txt:1: {NEEDLE}", flat_path(&scan));
    assert_eq!(
        lines.get(1).copied(),
        Some(expected_hit.as_str()),
        "首部后接命中行：{output}"
    );
    assert_eq!(lines.len(), 2, "首部 + 一条命中：{output}");
}

#[tokio::test]
async fn 屏蔽清单条数边界零一二十与二十一() {
    let dir = tempdir("grep-mask-count");
    let root = root_of(&dir);

    let zero = root.join("zero");
    write_rel(&zero, "a.txt", NEEDLE);
    let output = grep_dir_of(&root, &zero).await.expect("零屏蔽");
    assert_eq!(
        output,
        format!("{}/a.txt:1: {NEEDLE}", flat_path(&zero)),
        "0 条无首部：{output}"
    );

    let one = root.join("one");
    write_rel(&one, ".gitignore", "a.txt\n");
    write_rel(&one, "a.txt", NEEDLE);
    let output = grep_dir_of(&root, &one).await.expect("1 条屏蔽");
    assert_eq!(
        output,
        format!("（已按 .gitignore 屏蔽 1 个路径：a.txt）\n无匹配行: {NEEDLE}"),
        "1 条逐字：{output}"
    );

    let names: Vec<String> = (0..20).map(|index| format!("f{index:02}.txt")).collect();
    let twenty = root.join("twenty");
    write_rel(&twenty, ".gitignore", &format!("{}\n", names.join("\n")));
    for name in &names {
        write_rel(&twenty, name.as_str(), NEEDLE);
    }
    let output = grep_dir_of(&root, &twenty).await.expect("20 条屏蔽");
    assert_eq!(
        output,
        format!(
            "（已按 .gitignore 屏蔽 20 个路径：{}）\n无匹配行: {NEEDLE}",
            names.join("、")
        ),
        "20 条全列、无省略：{output}"
    );
    assert!(!output.contains("..."), "20 条不省略：{output}");

    let names21: Vec<String> = (0..21).map(|index| format!("f{index:02}.txt")).collect();
    let many = root.join("many");
    write_rel(&many, ".gitignore", &format!("{}\n", names21.join("\n")));
    for name in &names21 {
        write_rel(&many, name.as_str(), NEEDLE);
    }
    let output = grep_dir_of(&root, &many).await.expect("21 条屏蔽");
    assert_eq!(
        output,
        format!(
            "（已按 .gitignore 屏蔽：{}、...）\n无匹配行: {NEEDLE}",
            names.join("、")
        ),
        "21 条只列前 20 条 + ASCII 三点：{output}"
    );
    assert!(!output.contains("21 个路径"), "不写总数：{output}");
    assert!(!output.contains("…"), "省略号为 ASCII 三点：{output}");
}

#[tokio::test]
async fn 无屏蔽时结果零首部() {
    let dir = tempdir("grep-no-mask");
    let root = root_of(&dir);

    let plain = root.join("plain");
    write_rel(&plain, "hit.txt", NEEDLE);
    let output = grep_dir_of(&root, &plain).await.expect("无 .gitignore");
    assert_eq!(
        output,
        format!("{}/hit.txt:1: {NEEDLE}", flat_path(&plain)),
        "首行即命中行：{output}"
    );

    let idle = root.join("idle");
    write_rel(&idle, ".gitignore", "nothing-here.txt\n");
    write_rel(&idle, "hit.txt", NEEDLE);
    let output = grep_dir_of(&root, &idle).await.expect("规则零命中");
    assert_eq!(
        output,
        format!("{}/hit.txt:1: {NEEDLE}", flat_path(&idle)),
        ".gitignore 零命中 → 零首部：{output}"
    );
    assert!(
        !output.contains("已按 .gitignore 屏蔽"),
        "全文零首部：{output}"
    );
}

#[tokio::test]
async fn 首部行拼接序三形态() {
    let dir = tempdir("grep-header-order");
    let root = root_of(&dir);

    let empty = root.join("empty");
    write_rel(&empty, ".gitignore", "masked.txt\n");
    write_rel(&empty, "masked.txt", NEEDLE);
    let output = grep_dir_of(&root, &empty).await.expect("有屏蔽无命中");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 2, "首部 + 占位：{output}");
    assert_eq!(lines[0], "（已按 .gitignore 屏蔽 1 个路径：masked.txt）");
    assert_eq!(lines[1], format!("无匹配行: {NEEDLE}"));

    let bulk = root.join("bulk");
    write_rel(&bulk, ".gitignore", "masked.txt\n");
    write_rel(&bulk, "masked.txt", NEEDLE);
    write_rel(&bulk, "bulk.txt", &"NEEDLE\n".repeat(205));
    let output = grep_dir_of(&root, &bulk).await.expect("有屏蔽 + 截断");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.len(),
        202,
        "首部 + 200 命中 + 尾注（共 202 行）：{}",
        lines.len()
    );
    assert_eq!(lines[0], "（已按 .gitignore 屏蔽 1 个路径：masked.txt）");
    assert_eq!(lines[201], "（结果超过 200 条已截断）", "末行尾注逐字");

    let small = root.join("small");
    write_rel(&small, ".gitignore", "masked.txt\n");
    write_rel(&small, "masked.txt", NEEDLE);
    write_rel(&small, "hit.txt", NEEDLE);
    let output = grep_dir_of(&root, &small).await.expect("有屏蔽 + 命中");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 2, "首部后直接命中行：{output}");
    assert_eq!(lines[0], "（已按 .gitignore 屏蔽 1 个路径：masked.txt）");
    assert_eq!(
        lines[1],
        format!("{}/hit.txt:1: {NEEDLE}", flat_path(&small))
    );
}

#[tokio::test]
async fn 屏蔽清单去重且目录不展开() {
    let dir = tempdir("grep-mask-dedupe");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(
        &scan,
        ".gitignore",
        "node_modules/\nnode_modules\nnode_modules/\n",
    );
    write_rel(&scan, "node_modules/.pnpm/a.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("去重后恰一条");
    assert_eq!(
        output,
        format!("（已按 .gitignore 屏蔽 1 个路径：node_modules/）\n无匹配行: {NEEDLE}"),
        "去重 + 目录不展开：{output}"
    );
    assert!(!output.contains(".pnpm"), "内部文件不额外列出：{output}");
}

#[tokio::test]
async fn 超闸err携屏蔽段两模板() {
    let dir = tempdir("grep-gate-masked");
    let root = root_of(&dir);

    // ① 文件闸：祖先 .gitignore 屏蔽 `app/dist/`
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "app/dist/\n");
    let anchor = proj.join("app");
    write_rel(&anchor, "dist/a.txt", NEEDLE);
    bulk_empty_files(&anchor, 0, 10_001);
    let error = grep_dir_of(&root, &anchor).await.expect_err("越文件闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 {}；已按 .gitignore 屏蔽 1 个路径：dist/；请缩小 path 到更具体子目录，或先用 glob 定位文件",
            flat_path(&anchor)
        ),
        "文件闸 + 屏蔽段（无括号、以 ； 分隔）"
    );

    // ② 字节闸：同构目录换 51 个 1 MB 稀疏文件（越闸读数确定）
    let proj2 = root.join("proj2");
    write_rel(&proj2, ".gitignore", "app/dist/\n");
    let anchor2 = proj2.join("app");
    write_rel(&anchor2, "dist/a.txt", NEEDLE);
    bulk_megabyte_files(&anchor2, 51);
    let error = grep_dir_of(&root, &anchor2).await.expect_err("越字节闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：累计已读 51.0 MB（上限 50 MB）——路径 {}；已按 .gitignore 屏蔽 1 个路径：dist/；请缩小 path 或改用 glob 定位文件",
            flat_path(&anchor2)
        ),
        "字节闸 + 屏蔽段（无括号、以 ； 分隔）"
    );
}

#[tokio::test]
async fn 超闸err无屏蔽时无空屏蔽段与多余分隔符() {
    let dir = tempdir("grep-gate-plain");
    let root = root_of(&dir);
    let scan = root.join("scan");
    bulk_megabyte_files(&scan, 51);

    let error = grep_dir_of(&root, &scan).await.expect_err("越字节闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：累计已读 51.0 MB（上限 50 MB）——路径 {}；请缩小 path 或改用 glob 定位文件",
            flat_path(&scan)
        ),
        "无屏蔽时段直接相接"
    );
    assert!(!error.contains("屏蔽"), "无空屏蔽段：{error}");
    assert!(!error.contains("；；"), "无多余分隔符：{error}");
    assert!(!error.contains("（）"), "无括号残留：{error}");
}

#[tokio::test]
async fn 显式ignored目录照样撞文件闸() {
    let dir = tempdir("grep-ignored-anchor-files");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "ignored_dir/\n");
    let anchor = proj.join("ignored_dir");
    bulk_empty_files(&anchor, 0, 10_001);

    let error = grep_dir_of(&root, &anchor)
        .await
        .expect_err("显式 ignored 目录不免闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 {}；请缩小 path 到更具体子目录，或先用 glob 定位文件",
            flat_path(&anchor)
        ),
        "锚点豁免仅免屏蔽、不免闸（屏蔽段不含 ignored_dir/）"
    );
    assert!(!error.contains("屏蔽"), "锚点自身不参与匹配：{error}");
}

#[tokio::test]
async fn 显式ignored目录照样撞字节闸() {
    let dir = tempdir("grep-ignored-anchor-bytes");
    let root = root_of(&dir);
    let proj = root.join("proj");
    write_rel(&proj, ".gitignore", "ignored_dir/\n");
    let anchor = proj.join("ignored_dir");
    bulk_megabyte_files(&anchor, 51);

    let error = grep_dir_of(&root, &anchor)
        .await
        .expect_err("显式 ignored 目录不免字节闸");
    assert_eq!(
        error,
        format!(
            "扫描范围过大：累计已读 51.0 MB（上限 50 MB）——路径 {}；请缩小 path 或改用 glob 定位文件",
            flat_path(&anchor)
        ),
        "51 个 1 MB 文件（< 10000 个）→ 字节闸"
    );
}

// ---------------------------------------------------------------------------
// 上限、定义与既有面零改动（AC-9）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 命中上限与context展开行不计入命中数() {
    let dir = tempdir("grep-hit-cap");
    let root = root_of(&dir);

    let exact = root.join("exact");
    write_rel(&exact, "bulk.txt", &"NEEDLE\n".repeat(200));
    let output = grep_dir_of(&root, &exact).await.expect("恰 200 命中");
    assert_eq!(output.lines().count(), 200, "恰 200 命中无尾注：{output}");
    assert!(!output.contains("已截断"), "无截断尾注：{output}");

    let over = root.join("over");
    write_rel(&over, "bulk.txt", &"NEEDLE\n".repeat(201));
    let output = grep_dir_of(&root, &over).await.expect("201 命中截断");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 201, "200 命中 + 尾注：{}", lines.len());
    assert_eq!(lines.last().copied(), Some("（结果超过 200 条已截断）"));

    let ctx = root.join("ctx");
    let mut body = String::new();
    for _ in 0..199 {
        body.push_str("NEEDLE\n");
        body.push_str("filler\n");
    }
    write_rel(&ctx, "lines.txt", &body);
    let output = execute(
        &root,
        "grep",
        &json!({ "path": ctx, "pattern": NEEDLE, "context": 1 }),
    )
    .await
    .expect("context 展开成功");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines.len(),
        398,
        "199 命中 × ±1 窗口合并后 398 行：{}",
        lines.len()
    );
    assert!(
        !output.contains("已截断"),
        "context 展开行不计入命中数：{output}"
    );

    let clamp = root.join("clamp");
    write_rel(&clamp, "tiny.txt", &format!("{NEEDLE}\nfiller\n{NEEDLE}\n"));
    let default_out = grep_dir_of(&root, &clamp).await.expect("缺省 context");
    let zero_out = execute(
        &root,
        "grep",
        &json!({ "path": clamp, "pattern": NEEDLE, "context": 0 }),
    )
    .await
    .expect("context=0");
    assert_eq!(default_out, zero_out, "缺省与显式 0 同口径");
    let one_out = execute(
        &root,
        "grep",
        &json!({ "path": clamp, "pattern": NEEDLE, "context": 1 }),
    )
    .await
    .expect("context=1");
    assert_eq!(
        one_out.lines().count(),
        3,
        "两命中窗口合并覆盖三行：{one_out}"
    );
    // 极大 context：窗口被总行数 clamp（取值落在 usize 加法安全域内）
    let huge = execute(
        &root,
        "grep",
        &json!({ "path": clamp, "pattern": NEEDLE, "context": u64::from(u32::MAX) }),
    )
    .await
    .expect("极大 context 不 panic");
    assert_eq!(huge.lines().count(), 3, "窗口 clamp 到总行数：{huge}");
}

#[tokio::test]
async fn grep目录命中体超字节墙仍由cap_result兜底() {
    let dir = tempdir("grep-byte-wall");
    let root = root_of(&dir);
    let scan = root.join("scan");
    let line = format!("{NEEDLE}{}\n", "x".repeat(293));
    write_rel(&scan, "big.txt", &line.repeat(200));

    let output = grep_dir_of(&root, &scan).await.expect("目录分支成功");
    assert!(
        output.ends_with("（已截断：单结果超 50000 字节上限，仅保留前 50000 字节）"),
        "L1 字节墙留痕尾行逐字：{}",
        &output[output.len().saturating_sub(120)..]
    );
    assert!(
        output.len() < 50_000 + 200,
        "钳在 50KB 上限附近：{}",
        output.len()
    );
    assert!(
        !output.contains("（结果超过 200 条已截断）"),
        "恰 200 命中不触发条数截断尾注：{}",
        &output[output.len().saturating_sub(120)..]
    );
}

#[test]
fn mount内grep定义零扫描闸新判定词() {
    let mount = source_of("src/sdk/mount.rs");
    let start = mount
        .find("\"grep\" => ToolDefinition {")
        .expect("grep 定义在案");
    let tail = &mount[start..];
    let end = tail
        .find("\"glob\" => ToolDefinition {")
        .expect("grep 定义收口");
    let definition = &tail[..end];

    for banned in [
        "扫描范围",
        "扫描闸",
        ".gitignore",
        "屏蔽",
        "10000",
        "50MB",
        "50 MB",
        "MAX_GREP",
    ] {
        assert!(
            !definition.contains(banned),
            "grep 定义零新判定词 `{banned}`：{definition}"
        );
    }
    assert!(
        definition.contains("\"required\": [\"path\", \"pattern\"]"),
        "required 恰 [path, pattern] 逐字不变：{definition}"
    );
    assert!(
        definition.contains("行级正则匹配"),
        "描述前缀逐字不变：{definition}"
    );
    assert!(
        definition.contains("\"context\""),
        "context 属性在场：{definition}"
    );
    assert!(
        definition.contains("正则"),
        "pattern 描述含「正则」：{definition}"
    );
}

// ---------------------------------------------------------------------------
// 入参形态与边界（不变面）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn grep入参形态与边界不变面() {
    let dir = tempdir("grep-input-shape");
    let root = root_of(&dir);
    let path = write_rel(&root, "a.txt", &format!("{NEEDLE}\nfiller\n{NEEDLE}\n"));

    for input in [
        json!({ "pattern": NEEDLE }),
        json!({ "path": 1, "pattern": NEEDLE }),
        json!({ "path": null, "pattern": NEEDLE }),
        json!({ "path": {}, "pattern": NEEDLE }),
    ] {
        let error = execute(&root, "grep", &input)
            .await
            .expect_err("缺失或非字符串 path 必须 Err");
        assert_eq!(error, "入参缺失或非字符串字段: path", "文案逐字：{error}");
    }
    for input in [
        json!({ "path": path }),
        json!({ "path": path, "pattern": 1 }),
        json!({ "path": path, "pattern": null }),
        json!({ "path": path, "pattern": {} }),
    ] {
        let error = execute(&root, "grep", &input)
            .await
            .expect_err("缺失或非字符串 pattern 必须 Err");
        assert_eq!(
            error, "入参缺失或非字符串字段: pattern",
            "文案逐字：{error}"
        );
    }

    let empty = execute(&root, "grep", &json!({ "path": path, "pattern": "" }))
        .await
        .expect_err("空 pattern 必须 Err");
    assert_eq!(empty, "pattern 不得为空", "文案逐字：{empty}");

    let baseline = execute(&root, "grep", &json!({ "path": path, "pattern": NEEDLE }))
        .await
        .expect("基线成功");
    assert_eq!(baseline.lines().count(), 2, "两条命中行：{baseline}");

    for bad in [json!(-1), json!("1"), json!(null)] {
        let output = execute(
            &root,
            "grep",
            &json!({ "path": path, "pattern": NEEDLE, "context": bad }),
        )
        .await
        .expect("非 u64 context 视作 0、不 panic");
        assert_eq!(output, baseline, "context={bad} 视作 0：{output}");
    }

    let extra = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": NEEDLE, "unexpected": 1, "扫描闸": true }),
    )
    .await
    .expect("多余键忽略");
    assert_eq!(extra, baseline, "多余键忽略：{extra}");

    let long_pattern = "a".repeat(1200);
    let long_out = execute(
        &root,
        "grep",
        &json!({ "path": path, "pattern": long_pattern }),
    )
    .await
    .expect("超长 pattern 是合法正则");
    assert!(long_out.contains("无匹配行"), "零命中占位逐字：{long_out}");

    let emoji_out = execute(&root, "grep", &json!({ "path": path, "pattern": "🎉" }))
        .await
        .expect("emoji pattern 不炸");
    assert!(
        emoji_out.contains("无匹配行: 🎉"),
        "特殊字符 pattern 回显保真：{emoji_out}"
    );
}

// ---------------------------------------------------------------------------
// 私有结构与九辅助函数（无导出直测，经行为面 + 源码自证）
// ---------------------------------------------------------------------------

#[test]
fn 私有结构与九辅助函数零导出且各恰一处() {
    let source = source_of("src/sdk/tools.rs");

    for name in ["GrepWalk", "GrepCandidate", "GrepGate"] {
        let kind = if name == "GrepGate" { "enum" } else { "struct" };
        assert_eq!(
            source.matches(&format!("{kind} {name}")).count(),
            1,
            "{name} 定义恰一处"
        );
        for visibility in ["pub ", "pub(crate) "] {
            assert!(
                !source.contains(&format!("{visibility}{kind} {name}")),
                "{name} 不导出（零 {visibility} 可见性）"
            );
        }
    }

    for helper in [
        "walk_grep_dir",
        "walk_dir",
        "ancestor_layers",
        "build_gitignore_layer",
        "has_star_rule",
        "match_mask",
        "masked_segment",
        "masked_header",
        "gate_error",
    ] {
        assert_eq!(
            source.matches(&format!("fn {helper}(")).count(),
            1,
            "{helper} 定义恰一处"
        );
        for visibility in ["pub ", "pub(crate) "] {
            assert!(
                !source.contains(&format!("{visibility}fn {helper}(")),
                "{helper} 私有（零 {visibility} 可见性）"
            );
        }
    }
}

#[tokio::test]
async fn 私有结构经目录分支行为间接可见() {
    let dir = tempdir("grep-internal-shape");
    let root = root_of(&dir);
    let scan = root.join("scan");
    write_rel(&scan, ".gitignore", "skip.txt\n");
    write_rel(&scan, "skip.txt", NEEDLE);
    write_rel(&scan, "sub/hit.txt", NEEDLE);

    let output = grep_dir_of(&root, &scan).await.expect("行为面可见");
    assert_eq!(
        output,
        format!(
            "（已按 .gitignore 屏蔽 1 个路径：skip.txt）\n{}/sub/hit.txt:1: {NEEDLE}",
            flat_path(&scan)
        ),
        "首部（masked）与 display 前缀（GrepCandidate.display）逐字：{output}"
    );
}

// ---------------------------------------------------------------------------
// 跨层 Err 形态与 run 不中断（工具层契约）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 撞闸err形态经分发层原样返回() {
    let dir = tempdir("grep-gate-err-shape");
    let root = root_of(&dir);
    let scan = root.join("scan");
    bulk_megabyte_files(&scan, 51);

    let outcome = execute(&root, "grep", &json!({ "path": scan, "pattern": NEEDLE })).await;
    let error = outcome.expect_err("撞闸必须 Err(String) 而非 Ok / panic");
    assert!(
        error.starts_with("扫描范围过大：累计已读 "),
        "Err 为闸门文案（is_error ToolResult 正文来源）：{error}"
    );
    assert!(
        error.ends_with("请缩小 path 或改用 glob 定位文件"),
        "指路句收口（cap_result 原样）：{error}"
    );
    assert!(
        error.len() < 50_000,
        "Err 经 cap_result 后原样（未触 50KB 上限）：{}",
        error.len()
    );
    assert!(!error.contains("已截断"), "未附加 L1 截断留痕：{error}");
}
