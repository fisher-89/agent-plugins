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
async fn read文件不存在返回is_error内容_root外路径经沙箱链拒绝() {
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

    // root 外路径 → 沙箱链拒绝（loop 以 input_path 提取 + check 校验的同一
    // 组合顺序；执行体本身不内嵌检查，拦截半边归沙箱链）
    let input = json!({ "path": outside_file });
    let raw = input_path("read", &input).expect("path 字段在场");
    let denied = check(&root, raw).expect_err("root 外路径必须被沙箱链拦截");
    assert!(denied.contains("越出 workspace root"), "实际: {denied}");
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
        (
            "glob",
            &["pattern"],
            "按 glob 模式列出 workspace 内匹配文件（root 相对模式，上限 200 条）",
        ),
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
    // 对照：同一路径值若挂在 read 上会被沙箱拒绝（提取面是唯一触发点）
    let dir = tempdir("propose-sandbox");
    let root = root_of(&dir);
    let read_input = json!({"path": "../escape/a.ts"});
    let escape = input_path("read", &read_input).expect("read 取 path");
    assert!(
        check(&root, escape).is_err(),
        "对照：逃逸路径经 read 面必被沙箱拒绝（证明提取面即闸门）"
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
