//! `sdk::archi_tool` 的单元测试：per-turn 上下文构造、`archi_detail`（纯 FQN +
//! 三资产）、`archi_search` 三 scope、`archi_resolve`（坐标切片）、`archi_trace`（四
//! 动作）、`archi_check`（问题 + 位置 + 原因）与 `archi_contract`（bootstrap 双草稿 /
//! generate 三字段），以及坏模型 / 参数缺失 / 未知 action 的 `Err` 回灌面与 L1 结果
//! 收口（30 KB 上限）。
//!
//! 零 mock：真实 tempdir 模型 + 真实 `archi::dto` 投影 + 真实 `tools::cap_result`
//! （30 KB 上限与留痕文案即被测契约，禁第二份上限实现）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};

use archi::dto::ElementKind;

use super::archi_tool::ArchiContext;
use crate::sdk::tools::{ARCHI_DETAIL_TOOL, ARCHI_SEARCH_TOOL, MAX_RESULT_BYTES};

// ---------------------------------------------------------------------------
// 装置
// ---------------------------------------------------------------------------

fn tempdir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("sdk-archi-tool-test-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败")
}

/// 落一个模型文件（`.dev-team/architecture/graph/model/`）。
fn write_model(root: &Path, name: &str, content: &str) {
    let dir = root.join(".dev-team/architecture/graph/model");
    fs::create_dir_all(&dir).expect("创建模型声明目录失败");
    fs::write(dir.join(name), content).expect("写模型文件失败");
}

/// 落一个 repo 相对文件。
fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建父目录失败");
    }
    fs::write(path, content).expect("写文件失败");
}

/// 健康模型：三元素（`App` / `App.Auth` / `App.Billing`）+ 一条关系 + 一份文档。
const CORE: &str = concat!(
    "# 核心包\n",
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "path = [\"./src/auth/\"]\n",
    "api = \"none\"\n",
    "doc = \"./src/auth/README.md\"\n",
    "summary = \"认证域\"\n",
    "metadata = { owner = \"core\" }\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Auth\"\n",
    "to = \"App.Billing\"\n",
    "desc = \"认证调用计费\"\n",
);

/// 健康合成根。
fn healthy(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(dir.path(), "01-core.toml", CORE);
    write_file(dir.path(), "src/auth/README.md", "# 认证说明\n\n正文\n");
    // 检索语料 = `path` 非空元素的在盘派生资产（两条固定规则），故落一份 `<叶段>.md`
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.md",
        "# App.Auth\n\n## 职能\n\n认证域。\n",
    );
    dir
}

/// 执行并解析 JSON 结果。
async fn execute_json(context: &ArchiContext, name: &str, input: Value) -> Value {
    let text = context
        .execute(name, &input)
        .await
        .unwrap_or_else(|error| panic!("{name} 应成功: {error}"));
    serde_json::from_str(&text).expect("结果为 JSON 串")
}

// ---------------------------------------------------------------------------
// 上下文构造
// ---------------------------------------------------------------------------

/// 正向 / 边界：tempdir 路径上下文可用；`root` 不存在 / 空白 → `execute` 返回
/// `Err`（不 panic）。
#[tokio::test]

async fn 上下文构造三形态() {
    let dir = healthy("new");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let detail = execute_json(&context, ARCHI_DETAIL_TOOL, json!({ "element": "App" })).await;
    assert_eq!(detail["element"]["fqn"], json!("App"), "tempdir 上下文可用");

    // root 不存在 / 空白：工具执行体不做 root 校验（该职责在命令层）→ 空模型形态
    // 的 Err（元素缺席），绝不 panic
    let missing = dir.path().join("no-such-root");
    let context = ArchiContext::new(missing);
    let error = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App" }))
        .await
        .expect_err("不存在的 root 视为空模型 ⇒ 元素缺席 Err（不 panic）");
    assert!(error.contains("元素不存在"), "文案点名缺席：{error}");

    let context = ArchiContext::new(PathBuf::from("   "));
    let result = context
        .execute(ARCHI_SEARCH_TOOL, &json!({ "query": "auth" }))
        .await;
    assert!(result.is_ok(), "空白 root 不 panic（空模型形态）");
}

// ---------------------------------------------------------------------------
// `archi_detail` 两形态
// ---------------------------------------------------------------------------

/// 正向：指定元素 → 元素全字段 + 邻接 / 子元素 / 文档，`modelFile` + `modelLine`
/// 可直接定位声明行。
#[tokio::test]

async fn archi_detail指定元素返回邻接与声明位置() {
    let dir = healthy("module");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let detail = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let element = &detail["element"];
    assert_eq!(element["fqn"], json!("App.Auth"));
    assert_eq!(element["kind"], json!("composite"));
    assert_eq!(element["summary"], json!("认证域"));
    assert_eq!(element["metadata"]["owner"], json!("core"));
    assert_eq!(
        element["modelFile"],
        json!(".dev-team/architecture/graph/model/01-core.toml")
    );
    let line = element["modelLine"].as_u64().expect("modelLine 为数字");
    assert!(line >= 1, "modelLine 可直接 edit 到声明行: {line}");

    assert_eq!(detail["dependsOn"][0]["target"], json!("App.Billing"));
    assert_eq!(
        detail["dependsOn"][0]["description"],
        json!("[App.Auth -> App.Billing]\n 认证调用计费\n")
    );
    assert_eq!(detail["dependedBy"], json!([]));
    assert_eq!(detail["children"], json!([]));
    assert_eq!(detail["doc"], json!("./src/auth/README.md"));
    assert_eq!(detail["api"]["status"], json!("none"));
    assert!(
        detail.get("docs").is_none() && detail.get("warnings").is_none(),
        "旧 `docs` / `warnings` 槽位已退役：{detail}"
    );

    // 子元素面
    let billing = execute_json(&context, ARCHI_DETAIL_TOOL, json!({ "element": "App" })).await;
    assert_eq!(billing["children"], json!(["App.Auth", "App.Billing"]));
}

/// 异常：元素不存在 → `Err` 含总量提示；坏模型（环 / 语法错）→ `Err` 含结构化
/// 诊断（`kind` + `file:line`），不 panic。
#[tokio::test]

async fn archi_detail异常三形态() {
    let dir = healthy("module-err");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let absent = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App.Missing" }))
        .await
        .expect_err("元素缺席应 Err");
    assert!(absent.contains("元素不存在"), "文案点名缺席: {absent}");
    assert!(absent.contains('3'), "文案含元素总数: {absent}");

    let cycle = tempdir("module-cycle");
    write_model(
        cycle.path(),
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.A\"]\nkind = \"module\"\n\n",
            "[element.\"App.B\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n",
            "[[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n",
        ),
    );
    let context = ArchiContext::new(cycle.path().to_path_buf());
    let error = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App.A" }))
        .await
        .expect_err("坏模型应 Err");
    assert!(error.contains("cycle"), "结构化诊断含 kind: {error}");
    assert!(error.contains("01.toml"), "结构化诊断含 file: {error}");
    assert!(error.contains('1'), "诊断条数在案: {error}");

    let syntax = tempdir("module-syntax");
    write_model(
        syntax.path(),
        "01.toml",
        "[element.\"App]\nkind = \"package\"\n",
    );
    let context = ArchiContext::new(syntax.path().to_path_buf());
    let error = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App" }))
        .await
        .expect_err("语法错应 Err");
    assert!(error.contains("syntaxError"), "语法错 kind 在案: {error}");
}

/// 异常：`element` 为非字符串（`1` / `null` / `[]`）或缺失键 → `Err`（必填，文案指路
/// `archi_resolve` / `archi_search`）；入参为 `null`（非对象）同样 `Err` 不 panic。
#[tokio::test]

async fn archi_detail参数形态() {
    let dir = healthy("module-args");
    let context = ArchiContext::new(dir.path().to_path_buf());

    for input in [
        json!({ "element": 1 }),
        json!({ "element": null }),
        json!({ "element": [] }),
        json!({}),
        Value::Null,
    ] {
        let error = context
            .execute(ARCHI_DETAIL_TOOL, &input.clone())
            .await
            .expect_err("element 必填：缺失 / 非字符串一律 Err");
        assert!(
            (error.contains("element") && error.contains("archi_resolve"))
                || error.contains("JSON 对象"),
            "文案点名必填键与坐标工具（非对象入参报对象形态）：{input} → {error}"
        );
    }

    assert!(
        context
            .execute(ARCHI_SEARCH_TOOL, &Value::Null)
            .await
            .is_err(),
        "search 侧 null 入参应 Err 不 panic"
    );
}

// ---------------------------------------------------------------------------
// `archi_search`
// ---------------------------------------------------------------------------

/// 正向：`query` + `scope` 三档透传；`scope` 缺省按 `all`。
#[tokio::test]

async fn archi_search三scope与缺省() {
    let dir = healthy("search");
    let context = ArchiContext::new(dir.path().to_path_buf());

    let all = execute_json(
        &context,
        ARCHI_SEARCH_TOOL,
        json!({ "query": "auth", "scope": "all" }),
    )
    .await;
    assert!(!all["elements"].as_array().expect("元素数组").is_empty());
    assert!(!all["doc"].as_array().expect("文档数组").is_empty());

    let default_scope = execute_json(&context, ARCHI_SEARCH_TOOL, json!({ "query": "auth" })).await;
    assert_eq!(default_scope, all, "scope 缺省按 all");

    let elements = execute_json(
        &context,
        ARCHI_SEARCH_TOOL,
        json!({ "query": "auth", "scope": "elements" }),
    )
    .await;
    assert_eq!(elements["doc"], json!([]), "elements 档 doc 为空数组");

    let docs = execute_json(
        &context,
        ARCHI_SEARCH_TOOL,
        json!({ "query": "auth", "scope": "doc" }),
    )
    .await;
    assert_eq!(docs["elements"], json!([]), "doc 档 elements 为空数组");
}

/// 异常：`query` 缺失 / `null` / 数字 → `Err`；空白 `query` → `Err`（透传参数
/// 校验）；`scope = "unknown"` → `Err` 列出三合法值。
#[tokio::test]

async fn archi_search参数异常五形态() {
    let dir = healthy("search-args");
    let context = ArchiContext::new(dir.path().to_path_buf());

    for input in [json!({}), json!({ "query": null }), json!({ "query": 1 })] {
        assert!(
            context.execute(ARCHI_SEARCH_TOOL, &input).await.is_err(),
            "query 缺失 / 非字符串应 Err: {input}"
        );
    }
    let empty = context
        .execute(ARCHI_SEARCH_TOOL, &json!({ "query": "   " }))
        .await
        .expect_err("空白 query 应 Err");
    assert!(empty.contains("query"), "文案点名 query: {empty}");

    let scope = context
        .execute(
            ARCHI_SEARCH_TOOL,
            &json!({ "query": "auth", "scope": "unknown" }),
        )
        .await
        .expect_err("非法 scope 应 Err");
    for legal in ["elements", "doc", "all"] {
        assert!(scope.contains(legal), "错误文案列出合法值 {legal}: {scope}");
    }
}

/// 异常：非两 archi 工具名的任意名 → `Err`（不误路由到通用工具执行体）。
#[tokio::test]

async fn 非archi工具名一律err() {
    let dir = healthy("unknown-name");
    let context = ArchiContext::new(dir.path().to_path_buf());
    for name in ["read", "archi_write", "", "bash"] {
        let error = context
            .execute(name, &json!({ "path": "README.md" }))
            .await
            .expect_err("非 archi 工具名应 Err");
        assert!(error.contains("未知架构工具"), "文案说明路由边界: {error}");
    }
}

// ---------------------------------------------------------------------------
// 词汇面等价（工具串 vs DTO 串）
// ---------------------------------------------------------------------------

/// 边界：同一全词汇语料下，工具输出串中的结构诊断词汇集与 `dto` 投影串相等
/// （补齐 `lib.rs` 章节「工具串一面」在本 crate 的等价断言，AC-7）。
#[tokio::test]

async fn 词汇面与dto投影串等价() {
    let dir = tempdir("vocabulary");
    write_model(
        dir.path(),
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.A\"]\nkind = \"module\"\n\n",
            "[element.\"App.B\"]\nkind = \"module\"\n\n",
            "[element.\"App.Ref\"]\nkind = \"module\"\n\n",
            "[element.\"App.Orphan.Child\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n",
            "[[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n\n",
            "[[relation]]\nfrom = \"App.Ref\"\nto = \"App.Missing\"\n",
        ),
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let tool_error = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App.A" }))
        .await
        .expect_err("坏模型应 Err");

    let dto_error = archi::dto::module_detail(dir.path(), "App.A").expect_err("dto 侧同样 Err");

    let vocabulary = ["cycle", "unknownReference", "orphanHierarchy"];
    for word in vocabulary {
        assert!(
            tool_error.contains(word),
            "工具串含词汇 {word}: {tool_error}"
        );
        assert!(
            dto_error.contains(word),
            "DTO 串含同一词汇 {word}: {dto_error}"
        );
    }
    // 词表外不出现第二种写法（大小写 / 下划线变体）
    for forbidden in ["Cycle", "unknown_reference", "orphan_hierarchy"] {
        assert!(
            !tool_error.contains(forbidden) && !dto_error.contains(forbidden),
            "两面均只用一份线值写法（{forbidden} 不出现）"
        );
    }
}

// ---------------------------------------------------------------------------
// 本批通用：全量字节快照（零写盘对拍）
// ---------------------------------------------------------------------------

/// 全量字节快照（零写盘对拍）。
fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(reader) = fs::read_dir(dir) else {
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
            out.push((relative, fs::read(&path).expect("读文件失败")));
        }
    }
    let mut entries = Vec::new();
    walk(root, root, &mut entries);
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

// ===========================================================================
// `doc` 单值响应形状（`archi_detail` / `archi_search` 消费侧）
// ===========================================================================
/// 留白 + 声明的两元素夹具（`App.Auth` 写 `doc`，`App.Billing` 为 `declared` 却写了 `doc`）。
fn doc_shape_dir(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-core.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "api = \"none\"\n",
            "path = [\"./src/auth/\"]\n",
            "doc = \"./src/auth/README.md\"\n",
            "\n",
            "[element.\"App.Billing\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/billing/\"]\n",
            "doc = \"./src/billing/README.md\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Auth\"\n",
            "to = \"App.Billing\"\n",
            "desc = \"认证调用计费\"\n",
        ),
    );
    write_file(dir.path(), "src/auth/README.md", "# 认证说明\n\n正文\n");
    write_file(dir.path(), "src/billing/README.md", "# 计费说明\n\n正文\n");
    // 检索语料 = `path` 非空元素的在盘派生文档（`<叶段>.md`）
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.md",
        "# App.Auth\n\n## 职能\n\n认证域。\n",
    );
    dir
}

/// 正向：`api = none` 的元素出模型原文（`./` 不剥）且与元素投影同源；`declared` 元素出
/// `null` 而元素投影保留原文（判据 ⑥ 的取数路不清零）。
#[tokio::test]

async fn archi_detail响应doc单值三组同源() {
    let dir = doc_shape_dir("doc-shape");
    let context = ArchiContext::new(dir.path().to_path_buf());

    let blank = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;
    assert_eq!(blank["doc"], json!("./src/auth/README.md"), "留白出原文");
    assert_eq!(
        blank["doc"], blank["element"]["doc"],
        "段与元素投影同源（不漂移）"
    );

    let declared = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Billing" }),
    )
    .await;
    assert_eq!(
        declared["doc"],
        json!("./src/billing/README.md"),
        "`declared` 也照原文出（`doc` 是零判据读者）"
    );
    assert_eq!(
        declared["doc"], declared["element"]["doc"],
        "段与元素投影同源（零抹平）"
    );
}

/// 异常：响应零 `docs` / 零 `warnings` 键；`doc` 为 `null` 时键仍显式在场。
#[tokio::test]

async fn archi_detail响应doc键面零旧槽位() {
    let dir = doc_shape_dir("doc-keys");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let declared = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Billing" }),
    )
    .await;
    let keys: Vec<&str> = declared
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert!(keys.contains(&"doc"), "`doc` 键显式在场：{keys:?}");
    assert!(!keys.contains(&"docs"), "零 `docs` 键：{keys:?}");
    assert!(!keys.contains(&"warnings"), "零 `warnings` 键：{keys:?}");

    let element_keys: Vec<&str> = declared["element"]
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert!(
        element_keys.contains(&"doc"),
        "元素投影的 `doc` 键不省略：{element_keys:?}"
    );
}

/// 边界：`archi_detail` 的 `doc` 为单值（缺席即 `null`，薄概览入口已删）；`archi_search` 的
/// `doc` 条目为路径串而非四字段对象；`scope = "docs"` 非法且文案列三合法值；`scope = "doc"`
/// 时元素侧空。
#[tokio::test]

async fn archi_tool_doc边界与scope异常() {
    let dir = doc_shape_dir("doc-bounds");
    let context = ArchiContext::new(dir.path().to_path_buf());

    // detail 是纯 FQN 工具：`doc` 为单值（缺席即 `null`），没有聚合面
    let detail = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;
    assert!(
        detail.get("doc").is_some(),
        "detail 的 `doc` 为单位（缺席为 null）：{detail}"
    );

    let hit = execute_json(&context, ARCHI_SEARCH_TOOL, json!({ "query": "auth" })).await;
    let docs = hit["doc"].as_array().expect("doc 数组");
    assert!(!docs.is_empty(), "语料非空：{hit}");
    for entry in docs {
        assert!(entry.is_string(), "条目为路径串而非对象：{entry}");
    }

    let doc_scope = execute_json(
        &context,
        ARCHI_SEARCH_TOOL,
        json!({ "query": "auth", "scope": "doc" }),
    )
    .await;
    assert_eq!(doc_scope["elements"], json!([]), "doc 档元素侧空");

    let error = context
        .execute(
            ARCHI_SEARCH_TOOL,
            &json!({ "query": "auth", "scope": "docs" }),
        )
        .await
        .expect_err("旧词 docs 应 Err");
    for legal in ["elements", "doc", "all"] {
        assert!(error.contains(legal), "文案列合法值 {legal}: {error}");
    }
}

// ===========================================================================
// `archi_check`：恒全量 + `elements` / `files` 范围过滤
// ===========================================================================
/// 漂移盘面：一元素认领 `src/auth/`，另有多处无主源文件（常态 unmatched）。
fn drift_dir(tag: &str, orphans: usize) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-drift.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    write_file(dir.path(), "src/auth/lib.rs", "pub fn login() {}\n");
    for index in 0..orphans {
        let relative = format!("src/loose/orphan{index}.ts");
        write_file(dir.path(), &relative, "export const x = 1;\n");
    }
    dir
}

/// 正向：恒全量——零参调用（`elements` / `files` 两键才做判定后过滤），响应零 `mode` /
/// 零 `change` / 零 `base` 槽位（范围轴撤线后无模式与 change 上下文）。
#[tokio::test]

async fn archi_check恒全量零change上下文() {
    let dir = drift_dir("drift-full", 3);
    let context = ArchiContext::new(dir.path().to_path_buf());
    let value = execute_json(&context, crate::sdk::tools::ARCHI_CHECK_TOOL, json!({})).await;
    assert!(
        value.get("mode").is_none(),
        "`mode` 槽位退役（模式轴撤线）：{}",
        value
    );
    assert!(value.get("change").is_none(), "payload 零 change 槽位");
    assert!(value.get("base").is_none(), "payload 零 base 槽位");
}

/// 边界：无模型仓库 → `status = "skipped"` 正常出（不报错）。
#[tokio::test]

async fn archi_check空架构域仍出报告() {
    let dir = tempdir("drift-skipped");
    write_file(dir.path(), "src/loose/orphan.ts", "export const x = 1;\n");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let value = execute_json(&context, crate::sdk::tools::ARCHI_CHECK_TOOL, json!({})).await;
    assert_eq!(value["status"], "skipped", "无模型即 skipped");
}

// ---------------------------------------------------------------------------
// 本变更：两写工具（`archi_element` / `archi_relation`）——响应面、E1 硬闸、
// E2 前置、保护闸、幂等与乐观锁闭环
// ---------------------------------------------------------------------------

use crate::sdk::mount::WRITE_LIMITS;
use crate::sdk::mount::{ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL};
use crate::sdk::protect::ProtectRules;

/// 带保护规则集的上下文（真实用户配置 + 真实 `ProtectRules::load`）。
fn with_protect(root: &Path) -> ArchiContext {
    ArchiContext::new(root.to_path_buf()).with_protect(ProtectRules::load(Some(root)))
}

/// 元素写的成功响应体（`archi_element` 的三通道面）。
async fn element_write(context: &ArchiContext, input: Value) -> Value {
    execute_json(context, ARCHI_ELEMENT_TOOL, input).await
}

/// 正向：upsert 新建 ⇒ 响应含 `warnings`（数组）/ `action = "upsert"` / `element` /
/// `file`（repo 相对 POSIX）/ `hash`（`sha256:`）/ `created = true` / `changed`（数组）/
/// `relations` 四计数 / `counts` / `model` / `reordered`（搬迁块）；盘上字节 ==
/// `plan_element_upsert` 的 `content`。
#[tokio::test]

async fn 元素写响应三通道齐备且落盘同文本() {
    let dir = healthy("element-write-ok");
    let context = with_protect(dir.path());
    // 期望文本先在原地计算（同一引擎随后被工具调用消费；顺序颠倒会让「重放」变成
    // 「在案元素给 kind」）
    let mut spec = archi::edit::ElementSpec {
        fqn: "App.Auth.Token".to_owned(),
        ..Default::default()
    };
    spec.kind = Some(ElementKind::Module);
    spec.path = Some(vec!["./src/auth/token/".to_owned()]);
    spec.summary = Some(Some("令牌".to_owned()));
    let expected =
        archi::edit::plan_element_upsert(dir.path(), &spec).expect("同一规格的计划应成功");

    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth.Token",
            "kind": "module",
            "path": ["./src/auth/token/"],
            "summary": "令牌",
        }),
    )
    .await;

    assert_eq!(payload["action"], json!("upsert"), "动作回显");
    assert_eq!(payload["element"], json!("App.Auth.Token"), "元素回显");
    assert!(
        payload["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("01-core.toml")),
        "file 为 repo 相对 POSIX：{}",
        payload["file"]
    );
    assert!(
        payload["hash"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("sha256:")),
        "hash 形态 sha256:<hex>：{}",
        payload["hash"]
    );
    assert_eq!(payload["created"], json!(true), "首次新建");
    assert!(
        payload["warnings"].is_array(),
        "warnings 恒在场（空数组 = 无异常）"
    );
    assert_eq!(
        payload["relations"],
        json!({ "created": 0, "updated": 0, "deleted": 0, "unchanged": 0 }),
        "无内联边 ⇒ 四计数皆 0（不是省略）"
    );
    assert_eq!(
        payload["counts"],
        json!({ "elements": 4, "relations": 1 }),
        "本文件计数"
    );
    assert_eq!(
        payload["model"],
        json!({ "elements": 4, "relations": 1 }),
        "全模型计数"
    );
    let changed: Vec<&str> = payload["changed"]
        .as_array()
        .expect("changed 为数组")
        .iter()
        .map(|field| field.as_str().expect("字段名为串"))
        .collect();
    for field in &changed {
        assert!(
            ["kind", "api", "entry", "path", "doc", "summary", "metadata"].contains(field),
            "changed 是参数面字段名子集：{field}"
        );
    }

    // 落盘文本 == `plan_element_upsert` 的 content（同一引擎，零第二份渲染）
    assert_eq!(
        fs::read_to_string(&expected.write.file).expect("读目标失败"),
        expected.write.content,
        "盘上字节 == plan 的 content"
    );
}

/// 正向：`archi_relation` 薄形——`warnings` **恒空数组** / `action` / `from` / `to` /
/// `file` / `hash` / `created` / `changed` ⊆ {`desc`, `apis`} / `reordered`（搬迁块）；
/// 零 `counts` / `model` / `relations` 键。
#[tokio::test]

async fn 关系写薄形无计数() {
    let dir = healthy("relation-write-ok");
    let context = with_protect(dir.path());
    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({ "action": "upsert", "from": "App.Billing", "to": "App.Auth", "desc": "计费回调认证" }),
    )
    .await;

    let mut keys: Vec<&str> = payload
        .as_object()
        .expect("薄形为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "action",
            "changed",
            "created",
            "file",
            "from",
            "hash",
            "reordered",
            "to",
            "warnings"
        ],
        "薄形键面封闭（九项；零 counts / model / relations）"
    );
    assert_eq!(payload["warnings"], json!([]), "关系写 warnings 恒空数组");
    assert_eq!(payload["created"], json!(true), "新对 ⇒ created");
    assert!(
        payload["reordered"]["moved"].is_u64() && payload["reordered"]["blocks"].is_array(),
        "reordered 恒在场（moved 真值 + blocks 有界）：{}",
        payload["reordered"]
    );
    assert_eq!(
        payload["changed"],
        json!(["desc"]),
        "changed ⊆ {{desc, apis, types}}"
    );
    assert!(
        payload["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("01-core.toml")),
        "新增关系落 from 元素文件：{}",
        payload["file"]
    );
}

/// 异常（矩阵多形态）：值域 / 必填硬闸逐项拒绝并点名字段与合法值；多处违例
/// **一次报全**（`；` 分隔）。
#[allow(non_snake_case)]
#[tokio::test]

async fn E1值域一次报全() {
    let dir = healthy("element-e1-composite");
    let context = with_protect(dir.path());
    let long_fqn = "A".repeat(WRITE_LIMITS.fqn + 1);

    for (input, needle) in [
        (
            json!({ "action": "modify", "element": "App.Auth" }),
            "action",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "kind": "service" }),
            "kind",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "api": "partial" }),
            "api",
        ),
        (
            json!({ "action": "upsert", "element": "   " }),
            "element 不得为空白",
        ),
        (
            json!({ "action": "upsert", "element": long_fqn }),
            "element 超上限",
        ),
        (
            json!({
                "action": "upsert",
                "element": "App.Auth",
                "relations": [{ "to": "App.Billing", "action": "replace" }],
            }),
            "relations[1].action 非法值",
        ),
    ] {
        let error = context
            .execute(ARCHI_ELEMENT_TOOL, &input)
            .await
            .expect_err("值域违例必须 Err");
        assert!(error.contains(needle), "Err 应点名 {needle}：{error}");
    }

    // 一次报全：两处违例同批出现且以 `；` 分隔
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "modify", "element": "App.Auth", "kind": "service" }),
        )
        .await
        .expect_err("多处违例必须 Err");
    assert!(
        error.contains('；') && error.contains("action") && error.contains("kind"),
        "一次报全（两处违例同批）：{error}"
    );
    assert_eq!(error.lines().count(), 1, "违例串单行");
}

/// 异常（穷举上限）：逐字段超限各 `Err`，文案点名字段与上限（数字取自
/// `WRITE_LIMITS`）。
#[allow(non_snake_case)]
#[tokio::test]

async fn E1上限逐字段拒() {
    let dir = healthy("element-e1-limits");
    let context = with_protect(dir.path());
    let big = |limit: usize| "x".repeat(limit + 1);
    let too_many = |limit: usize| {
        (0..=limit)
            .map(|index| format!("p{index}"))
            .collect::<Vec<String>>()
    };
    let metadata: serde_json::Map<String, Value> = (0..=WRITE_LIMITS.metadata_items)
        .map(|index| (format!("k{index}"), json!("v")))
        .collect();
    let relations: Vec<Value> = (0..=WRITE_LIMITS.relations)
        .map(|index| json!({ "to": format!("App.E{index}") }))
        .collect();
    let long_key = big(WRITE_LIMITS.metadata_key);

    let cases: Vec<(Value, String)> = vec![
        (
            json!({ "action": "upsert", "element": "App.Auth", "path": too_many(WRITE_LIMITS.path_items) }),
            "path 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "path": [big(WRITE_LIMITS.path_item)] }),
            "path[0] 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "metadata": Value::Object(metadata) }),
            "metadata 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "metadata": { long_key: "v" } }),
            "metadata 键".to_owned(),
        ),
        (
            json!({
                "action": "upsert",
                "element": "App.Auth",
                "metadata": { "k": big(WRITE_LIMITS.metadata_value) },
            }),
            "metadata[\"k\"] 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "relations": relations }),
            "relations 超上限".to_owned(),
        ),
        (
            json!({
                "action": "upsert",
                "element": "App.Auth",
                "relations": [{ "to": "App.Billing", "apis": [big(WRITE_LIMITS.relation_api)] }],
            }),
            "relations[1].apis[0] 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "summary": big(WRITE_LIMITS.text) }),
            "summary 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "entry": big(WRITE_LIMITS.pointer) }),
            "entry 超上限".to_owned(),
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "file": big(WRITE_LIMITS.file) }),
            "file 超上限".to_owned(),
        ),
    ];
    for (input, needle) in cases {
        let error = context
            .execute(ARCHI_ELEMENT_TOOL, &input)
            .await
            .expect_err("超限必须 Err");
        assert!(error.contains(&needle), "Err 应点名 `{needle}`：{error}");
    }
}

/// 异常（矩阵形态）：类型面与跨字段互斥——`path` 非数组 / `metadata` 非对象 /
/// `relations` 非对象数组 / 项缺 `to` / `cascade = true` 配 `upsert`。
#[allow(non_snake_case)]
#[tokio::test]

async fn E1类型与跨字段互斥() {
    let dir = healthy("element-e1-types");
    let context = with_protect(dir.path());
    for (input, needle) in [
        (
            json!({ "action": "upsert", "element": "App.Auth", "path": "src/auth" }),
            "path 必须是字符串数组或 null",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "metadata": ["a"] }),
            "metadata 必须是对象或 null",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "relations": ["App.Billing"] }),
            "relations[1] 必须是对象",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "relations": [{}] }),
            "relations[1].to 必填",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "cascade": true }),
            "cascade 仅 action = delete",
        ),
    ] {
        let error = context
            .execute(ARCHI_ELEMENT_TOOL, &input)
            .await
            .expect_err("类型 / 互斥违例必须 Err");
        assert!(error.contains(needle), "Err 应含 `{needle}`：{error}");
    }
}

/// 异常（矩阵 2 入口）：模型含结构诊断 ⇒ 两写臂各 `Err`，文案 ==
/// `dto::graph_diagnostics_error` 全量形（含种类与 `file:line`）、零落盘。
#[tokio::test]

async fn 结构诊断前置零落盘() {
    let dir = tempdir("write-diagnostics");
    // `package` 两条 `path` ⇒ parser 结构诊断（模型停摆形态）
    write_model(
        dir.path(),
        "01-core.toml",
        "# 坏模型\n[element.\"App\"]\nkind = \"package\"\npath = [\"a\", \"b\"]\n",
    );
    let context = with_protect(dir.path());
    let expected = archi::dto::graph_diagnostics_error(
        &archi::dto::graph_view(dir.path())
            .expect("模型可读")
            .diagnostics,
    );
    let before = snapshot(dir.path());

    for (tool, input) in [
        (
            ARCHI_ELEMENT_TOOL,
            json!({ "action": "upsert", "element": "App.Auth", "kind": "module" }),
        ),
        (
            ARCHI_RELATION_TOOL,
            json!({ "action": "upsert", "from": "App", "to": "App.Auth" }),
        ),
    ] {
        let error = context
            .execute(tool, &input)
            .await
            .expect_err("结构诊断前置必须 Err");
        assert_eq!(
            error, expected,
            "{tool} 的文案 == graph_diagnostics_error 全量形"
        );
        assert!(error.contains("01-core.toml:"), "文案含 file:line：{error}");
    }
    assert_eq!(snapshot(dir.path()), before, "结构诊断前置零落盘");
}

/// 异常（矩阵形态）：`plan_*` 错误映射——元素缺席 / 落点非法 / `expect` 不匹配 /
/// 批量重复违例 ⇒ `Err` 以判据句起始，判据句与事实之间恰一个全角 `：`，首行自足。
#[tokio::test]

async fn 写面err即message且第一行自足() {
    let dir = healthy("element-plan-errors");
    let context = with_protect(dir.path());

    let cases = [
        (
            json!({ "action": "delete", "element": "App.Legacy" }),
            "元素不存在",
            "模型共 3 个元素",
        ),
        (
            json!({ "action": "upsert", "element": "Orphan", "kind": "module" }),
            "落点非法",
            "新建必须给出 file",
        ),
        (
            json!({ "action": "upsert", "element": "App.Auth", "summary": "x", "expect": "sha256:错值" }),
            "目标文件已变",
            "重读后再试",
        ),
        (
            json!({
                "action": "upsert",
                "element": "App.Auth",
                "relations": [{ "to": "App.Billing" }, { "to": "App.Billing" }],
            }),
            "同一批 relations 重复声明同一目标",
            "只出现一次",
        ),
    ];
    for (input, criterion, needle) in cases {
        let error = context
            .execute(ARCHI_ELEMENT_TOOL, &input)
            .await
            .expect_err("写面判据必须 Err");
        assert!(
            error.starts_with(criterion),
            "Err 以判据句起始（`{criterion}`）：{error}"
        );
        assert_eq!(
            error.matches('：').count(),
            1,
            "判据句与事实恰一个全角冒号分隔：{error}"
        );
        let first = error.lines().next().unwrap_or_default();
        assert_eq!(first, error, "判据串单行（第一行自足）");
        assert!(
            first.contains(needle),
            "首行自足（失败动作 / 出路 `{needle}`）：{first}"
        );
    }

    // 内联边已声明在别的文件 ⇒ 点名该文件并指向 `archi_relation`
    let dir = tempdir("element-owned-elsewhere");
    write_model(
        dir.path(),
        "01-app.toml",
        concat!(
            "# 01 · app
",
            "[element.\"App\"]
",
            "kind = \"package\"
",
            "
",
            "[element.\"App.Auth\"]
",
            "kind = \"composite\"
",
            "
",
            "[element.\"App.Billing\"]
",
            "kind = \"composite\"
",
        ),
    );
    write_model(
        dir.path(),
        "02-relations.toml",
        "# 02 · 关系
[[relation]]
from = \"App.Auth\"
to = \"App.Billing\"
",
    );
    let context = with_protect(dir.path());
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "App.Auth",
                "summary": "认证",
                "relations": [{ "to": "App.Billing" }],
            }),
        )
        .await
        .expect_err("内联边在他处必须 Err");
    assert!(
        error.contains("内联边声明在别的模型文件")
            && error.contains("02-relations.toml")
            && error.contains("改用 archi_relation"),
        "点名文件并给出改用路径：{error}"
    );
}

/// 异常（矩阵 2 形态）：用户规则 glob 命中**解析后的目标文件** ⇒ `Err` 为既有族拒串
/// （`%s` / `%t` 已替换）、零落盘；未命中 ⇒ 正常写入。
#[tokio::test]

async fn 命中用户规则即拒写() {
    let dir = healthy("element-protect");
    // 用户规则用**绝对 glob**（相对 glob 会按 `**/` 前缀归一，跨平台匹配面不稳）
    let root_text = dir.path().to_string_lossy().replace('\\', "/");
    let model_glob = format!("{root_text}/.dev-team/architecture/graph/model/**");
    let config = json!({
        "write_protection": {
            "files": [{ "glob": model_glob, "reason": "架构模型只经写工具" }]
        }
    });
    let config_path = foundation::layout::config_path(dir.path());
    fs::create_dir_all(config_path.parent().expect("配置有父目录")).expect("建配置目录失败");
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&config).expect("配置序列化"),
    )
    .expect("写配置文件失败");
    let context = with_protect(dir.path());
    let before = snapshot(dir.path());

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "upsert", "element": "App.Auth", "summary": "被拒" }),
        )
        .await
        .expect_err("命中用户规则必须拒写");
    assert!(
        error.contains("架构模型只经写工具") && !error.contains("%s") && !error.contains("%t"),
        "既有族拒串且占位已替换：{error}"
    );
    assert_eq!(snapshot(dir.path()), before, "拒写零落盘");

    // 未命中：另一个根无用户规则 ⇒ 正常写入
    let open_dir = healthy("element-protect-pass");
    let context = with_protect(open_dir.path());
    element_write(
        &context,
        json!({ "action": "upsert", "element": "App.Auth", "summary": "放行" }),
    )
    .await;
}

/// 异常：`ArchiContext::new(root)` 直接调写臂 ⇒ `Err` 并声明「生产不可达」（不静默
/// 放行）。
#[tokio::test]

async fn 未注入规则集不静默放行() {
    let dir = healthy("element-no-protect");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "upsert", "element": "App.Auth", "summary": "x" }),
        )
        .await
        .expect_err("未注入规则集必须 Err");
    assert!(
        error.contains("写入保护规则未装配") && error.contains("生产不可达"),
        "显式拒绝并声明生产不可达：{error}"
    );
}

/// 边界（矩阵 2 形态）：干净写 ⇒ `warnings == []`（键在场、零省略）；同值重复写 ⇒
/// `changed == []`、`created == false`、盘上字节与首次逐字节相等、两次 `hash` 相同。
#[tokio::test]

async fn warnings恒在场且幂等零字节变化() {
    let dir = healthy("element-idempotent");
    let context = with_protect(dir.path());
    write_file(dir.path(), "src/billing/README.md", "# 计费\n");
    let input = json!({
        "action": "upsert",
        "element": "App.Billing",
        "api": "none",
        "doc": "./src/billing/README.md",
    });
    let file = dir
        .path()
        .join(".dev-team/architecture/graph/model/01-core.toml");

    let first = element_write(&context, input.clone()).await;
    assert_eq!(first["warnings"], json!([]), "干净写 ⇒ 空数组（键仍在）");
    assert_eq!(first["changed"], json!(["api", "doc"]), "首次改动字段");
    assert_eq!(first["created"], json!(false), "在案元素不新建");
    let bytes_after_first = fs::read(&file).expect("读模型失败");

    let second = element_write(&context, input).await;
    assert_eq!(
        second["changed"],
        json!([]),
        "同值重放 ⇒ changed 空（幂等）"
    );
    assert_eq!(second["created"], json!(false));
    assert_eq!(first["hash"], second["hash"], "两次 hash 相同");
    assert_eq!(
        fs::read(&file).expect("读模型失败"),
        bytes_after_first,
        "同值重放零字节变化"
    );
}

/// 边界：满字段面 + 多条 warning 的成功响应 < `MAX_RESULT_BYTES`（未触达截断）。
#[tokio::test]

async fn 成功响应永不触达截断() {
    let dir = healthy("element-response-size");
    let context = with_protect(dir.path());
    write_file(dir.path(), "src/new/README.md", "# 新域\n");
    let long_text = "说".repeat(WRITE_LIMITS.text);
    let metadata: serde_json::Map<String, Value> = (0..WRITE_LIMITS.metadata_items)
        .map(|index| (format!("k{index}"), json!("v")))
        .collect();
    let input = json!({
        "action": "upsert",
        "element": "App.Core",
        "kind": "module",
        "path": ["./src/new/"],
        "summary": long_text,
        "metadata": Value::Object(metadata),
        "relations": [{ "to": "App.Auth", "desc": long_text }],
    });
    let text = context
        .execute(ARCHI_ELEMENT_TOOL, &input)
        .await
        .expect("满字段面写应成功");
    assert!(
        text.len() < MAX_RESULT_BYTES,
        "成功响应体量 {} B 应小于上限 {MAX_RESULT_BYTES} B",
        text.len()
    );
}

/// 边界（矩阵形态）：脏入参不 panic——`null` / 数字 / 数组 / 嵌套对象 / 多余键 ⇒
/// `Err` 或成功，零 panic；`relations: null` 与省略同义。
#[tokio::test]

async fn 脏入参不panic() {
    let dir = healthy("element-dirty-input");
    let context = with_protect(dir.path());
    for input in [
        Value::Null,
        json!(7),
        json!(["a"]),
        json!({ "action": "upsert", "element": "App.Auth", "path": { "nested": [1, 2] } }),
        json!({ "action": "upsert", "element": "App.Auth", "summary": "x", "unknown_field": "y" }),
    ] {
        let result = context.execute(ARCHI_ELEMENT_TOOL, &input).await;
        assert!(
            result.is_ok() || result.is_err(),
            "脏入参零 panic（只判返回形态）"
        );
    }
    let omitted = element_write(
        &context,
        json!({ "action": "upsert", "element": "App.Auth", "summary": "无 relations 键" }),
    )
    .await;
    let null_relations = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth",
            "summary": "无 relations 键",
            "relations": null,
        }),
    )
    .await;
    assert_eq!(
        omitted["hash"], null_relations["hash"],
        "relations: null 与省略同义（出边不动、文本同值）"
    );
}

/// 正向（组合：`archi_detail` → `archi_element` → 响应 `hash`）：`archi_detail(element)`
/// 取 `fileHash` → `archi_element { expect: fileHash }` 成功 → 响应 `hash` 作下一次
/// `expect` 再次成功；两次响应 `hash` 与盘面 `file_hash` 同值。
#[allow(non_snake_case)]
#[tokio::test]

async fn fileHash到expect到hash闭环() {
    let dir = healthy("element-expect-roundtrip");
    let context = with_protect(dir.path());
    let file = dir
        .path()
        .join(".dev-team/architecture/graph/model/01-core.toml");

    let detail = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;
    let file_hash = detail["fileHash"]
        .as_str()
        .expect("module 出参含 fileHash")
        .to_owned();
    assert_eq!(
        file_hash,
        archi::drift::file_hash(&file),
        "fileHash 与 drift::file_hash(声明文件) 逐字相等"
    );

    let first = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth",
            "summary": "认证域（改）",
            "expect": file_hash,
        }),
    )
    .await;
    let first_hash = first["hash"].as_str().expect("响应含 hash").to_owned();
    assert_eq!(
        first_hash,
        archi::drift::file_hash(&file),
        "响应 hash == 盘面 file_hash"
    );

    let second = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth",
            "summary": "认证域（再改）",
            "expect": first_hash,
        }),
    )
    .await;
    assert_eq!(
        second["hash"],
        json!(archi::drift::file_hash(&file)),
        "上一次响应的 hash 可作下一次 expect"
    );
}

/// 异常（矩阵 2 形态）：先写一次再以**旧** `expect` 写 ⇒ `ExpectMismatch` + 盘上零
/// 变化；写臂在 `plan_*` 之后才判保护闸（非法落点的 `Err` 来自 `plan_*` 而非保护串）。
#[tokio::test]

async fn 旧expect拒且保护闸后置() {
    let dir = healthy("element-stale-expect");
    let context = with_protect(dir.path());
    let file = dir
        .path()
        .join(".dev-team/architecture/graph/model/01-core.toml");
    let stale = archi::drift::file_hash(&file);

    element_write(
        &context,
        json!({ "action": "upsert", "element": "App.Auth", "summary": "第一改" }),
    )
    .await;
    let after_first = fs::read(&file).expect("读模型失败");

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "App.Auth",
                "summary": "第二改",
                "expect": stale,
            }),
        )
        .await
        .expect_err("旧 expect 必须 Err");
    assert!(
        error.starts_with("目标文件已变") && error.contains("重读后再试"),
        "文案点名判据与出路：{error}"
    );
    assert_eq!(
        fs::read(&file).expect("读模型失败"),
        after_first,
        "旧 expect 零落盘"
    );

    // 非法落点：Err 来自 plan（落点判据），不来自保护串
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "upsert", "element": "Orphan", "kind": "module" }),
        )
        .await
        .expect_err("非法落点必须 Err");
    assert!(
        error.contains("新建必须给出 file"),
        "落点判据先于保护闸：{error}"
    );
    assert!(
        !error.contains("写入保护") && !error.contains("配置权威"),
        "非保护串：{error}"
    );
}

// ---------------------------------------------------------------------------
// 本变更（D-19）：值域查表单源与写面口径单源
// ---------------------------------------------------------------------------
/// 异常（源码锚，D-19 ①）：值域查表唯一核——`fn domain_value` 恰一处、查表动作（`find`）
/// 只在该核内；两词表只以实参形态下发（`kind` / `api` 各一处 = E1），
/// 零第二份 `ElementKind::ALL` 查表；旧文案零残留。
#[test]

fn 值域查表一处() {
    let source = include_str!("archi_tool.rs");
    assert_eq!(
        source.matches("fn domain_value<").count(),
        1,
        "值域核恰一处"
    );
    assert_eq!(
        source.matches("find(|candidate|").count(),
        1,
        "查表动作只在该私有核内"
    );
    assert_eq!(
        source.matches("ElementKind::ALL").count(),
        1,
        "kind 词表只经 E1 一处实参下发（草稿工具已退役）"
    );
    {
        let vocabulary = "ApiStatus::ALL";
        assert_eq!(
            source.matches(vocabulary).count(),
            1,
            "{vocabulary} 只经 E1 一处实参下发"
        );
    }
    let legacy = ["非法 ", "kind:"].concat();
    assert!(!source.contains(&legacy), "旧文案零残留（D-19 ①）");
}

/// 正向（AC-2 / AC-9）：`archi_element` 参数面的三处措辞——`kind` 三值（enum 与
/// `ElementKind::ALL` 同序）、`entry` 三态（省略 / `null` / 值，含 `"none"`）与落位约束、
/// `path` 覆盖范围（不承载入口推导、`composite` 选填）；三处与定义面 `domain` 零命中。
#[test]

fn archi_element参数面三值三态与覆盖范围() {
    let definition = crate::sdk::mount::lookup(crate::sdk::mount::ARCHI_ELEMENT_TOOL)
        .expect("archi_element 定义在案");
    let properties = &definition.parameters["properties"];

    let kinds: Vec<&str> = properties["kind"]["enum"]
        .as_array()
        .expect("`kind` enum 为数组")
        .iter()
        .map(|value| value.as_str().expect("enum 元素为字符串"))
        .collect();
    assert_eq!(
        kinds,
        ElementKind::ALL.map(ElementKind::as_str).to_vec(),
        "`kind` 词表由 `ElementKind::ALL` 派生"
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
    for needle in ["覆盖范围", "不承载入口推导", "composite 选填", "目录尾 `/`"] {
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

// ---------------------------------------------------------------------------
// 三资产（`assets`）与读法（`reading`）：`archi_detail` 单元素响应面
// ---------------------------------------------------------------------------

/// 三资产夹具根：`App.Auth`（`path` 非空 + 入口在盘），两份资产由用例各自落盘。
fn assets_root(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-assets.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"src/auth/\"]\n",
        ),
    );
    write_file(dir.path(), "src/auth/src/lib.rs", "pub fn f() {}\n");
    dir
}

/// 异常 / 边界（AC-6 · 三态一：两份资产都不在盘）：三段 `present` 全假、接口三数组空、
/// 文档 `headings` 空；`topology` 恒给（file / line 来自模型）；`reading` 非空。
#[tokio::test]

async fn archi_detail三资产皆缺() {
    let dir = assets_root("assets-none");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let assets = &payload["assets"];
    assert_eq!(assets["interface"]["present"], json!(false), "接口不在盘");
    assert_eq!(assets["interface"]["bytes"], json!(0), "零字节");
    assert_eq!(assets["interface"]["ops"], json!([]), "零 op 键");
    assert_eq!(assets["interface"]["types"], json!([]), "零类型键");
    assert_eq!(assets["interface"]["reexports"], json!([]), "零透传键");
    assert_eq!(
        assets["interface"]["categories"],
        json!({}),
        "不在盘 ⇒ 形状分布空表：{assets}"
    );
    assert_eq!(assets["doc"]["present"], json!(false), "文档不在盘");
    assert_eq!(assets["doc"]["headings"], json!([]), "零段名");
    assert!(
        assets["topology"]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("01-assets.toml")),
        "拓扑取模型声明文件：{assets}"
    );
    assert_eq!(assets["topology"]["out"], json!(0));
    assert_eq!(assets["topology"]["in"], json!(0));
    assert!(
        payload["reading"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "读法非空：{}",
        payload["reading"]
    );
}

/// 正向（AC-6 · 三态二：只有接口）：接口在盘 ⇒ `present = true`、键名三数组落位、判读按
/// 六形态取；文档段仍 `present = false`（两段独立）。
#[tokio::test]

async fn archi_detail只有接口文件() {
    let dir = assets_root("assets-interface");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Auth.schema.json\",\n",
            "  \"title\": \"App.Auth\",\n",
            "  \"$defs\": { \"Local\": { \"type\": \"object\", \"properties\": {} } },\n",
            "  \"properties\": {\n",
            "    \"run\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } },\n",
            "    \"Local\": { \"$ref\": \"#/$defs/Local\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let interface = &payload["assets"]["interface"];
    assert_eq!(interface["present"], json!(true), "接口在盘");
    assert_eq!(interface["ops"], json!(["run"]), "op 键落位");
    assert_eq!(interface["types"], json!(["Local"]), "类型键落位");
    assert_eq!(
        interface["categories"],
        json!({ "object": 1 }),
        "形状分布与 `$defs` 同源（一处 `object`）：{interface}"
    );
    assert!(
        interface["abstract"]
            .as_str()
            .is_some_and(|text| text.contains("既有操作也有类型")),
        "判读按六形态：{interface}"
    );
    assert_eq!(
        payload["assets"]["doc"]["present"],
        json!(false),
        "文档段仍不在盘（两段独立）"
    );
}

/// 正向（AC-6 · 三态三：只有文档）：文档在盘 ⇒ `present = true`、段名按文件序、行数照实；
/// 接口段仍 `present = false` 且判读仍是「接口未写」；零正文外溢（`headings` 只给段名）。
#[tokio::test]

async fn archi_detail只有文档() {
    let dir = assets_root("assets-doc");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.md",
        "# App.Auth\n\n## 职能\n\n认证域。\n\n## 不变量\n\n令牌不过期。\n",
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let doc = &payload["assets"]["doc"];
    assert_eq!(doc["present"], json!(true), "文档在盘");
    assert_eq!(doc["headings"], json!(["职能", "不变量"]), "段名按文件序");
    assert_eq!(doc["lines"], json!(9), "行数照实");
    assert!(
        doc.get("content").is_none(),
        "只给段名与体量，零正文：{doc}"
    );
    assert_eq!(
        payload["assets"]["interface"]["present"],
        json!(false),
        "接口段仍不在盘"
    );
    assert!(
        payload["assets"]["interface"]["abstract"]
            .as_str()
            .is_some_and(|text| text.contains("接口未写")),
        "接口判读不因文档在盘而变：{}",
        payload["assets"]["interface"]["abstract"]
    );
}

/// 入口三态夹具根：一个未声明 / 一个 `entry = "none"` / 一个显式在盘入口。
fn entry_state_root(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-entry.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Undeclared\"]\nkind = \"module\"\npath = [\"src/undeclared/\"]\n\n",
            "[element.\"App.Disabled\"]\nkind = \"module\"\npath = [\"src/disabled/\"]\n",
            "entry = \"none\"\n\n",
            "[element.\"App.Resolved\"]\nkind = \"module\"\npath = [\"src/resolved/\"]\n",
            "entry = \"./src/resolved/lib.rs\"\n",
        ),
    );
    write_file(dir.path(), "src/resolved/lib.rs", "pub fn f() {}\n");
    dir
}

/// 正向（AC-9）：`archi_detail` 的 `resolvedEntry` 三态投影——未声明 ⇒ `absence:
/// "undeclared"` + `problem` 非空 + `path` 为空；`entry = "none"` ⇒ `absence: "disabled"` +
/// 零 `problem`（合法终态）；有值且在盘 ⇒ `path` 非空 + `absence` / `problem` 皆空。
#[tokio::test]

async fn archi_detail入口三态投影() {
    let dir = entry_state_root("entry-state");
    let context = ArchiContext::new(dir.path().to_path_buf());

    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Undeclared" }),
    )
    .await;
    let undeclared = payload["resolvedEntry"].clone();
    assert_eq!(undeclared["path"], Value::Null, "未声明 ⇒ 无入口路径");
    assert_eq!(
        undeclared["absence"],
        json!("undeclared"),
        "缺席第一态取线值 `undeclared`：{undeclared}"
    );
    assert!(
        undeclared["problem"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "未声明有可读成因（设计阶段口径）：{undeclared}"
    );

    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Disabled" }),
    )
    .await;
    let disabled = payload["resolvedEntry"].clone();
    assert_eq!(disabled["path"], Value::Null, "明说无入口 ⇒ 无路径");
    assert_eq!(
        disabled["absence"],
        json!("disabled"),
        "缺席第二态取线值 `disabled`：{disabled}"
    );
    assert_eq!(
        disabled["problem"],
        Value::Null,
        "合法终态零成因（两态可辨）：{disabled}"
    );

    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Resolved" }),
    )
    .await;
    let resolved = payload["resolvedEntry"].clone();
    assert_eq!(
        resolved["path"],
        json!("src/resolved/lib.rs"),
        "有值 ⇒ 归一路径（`./` 已剥）：{resolved}"
    );
    assert_eq!(resolved["absence"], Value::Null, "有值 ⇒ 无缺席态");
    assert_eq!(resolved["problem"], Value::Null, "有值 ⇒ 无成因");

    let keys: Vec<&str> = resolved
        .as_object()
        .expect("三态对象")
        .keys()
        .map(String::as_str)
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        vec!["absence", "path", "problem"],
        "三键恒在场（零 `via`）"
    );
}

/// 接口形状分布夹具根：六类 `$defs`（透传 / 类 / 封闭枚举 / 带负载 union / 标量 / 对象）。
fn six_shape_root(tag: &str) -> tempfile::TempDir {
    let dir = assets_root(tag);
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Auth.schema.json\",\n",
            "  \"title\": \"App.Auth\",\n",
            "  \"$defs\": {\n",
            "    \"Alpha\": { \"$ref\": \"../App.Core.Other/App.Core.Other.schema.json#/$defs/Alpha\" },\n",
            "    \"Beta\": { \"x-class\": true, \"type\": \"object\", \"properties\": {} },\n",
            "    \"Gamma\": { \"oneOf\": [{ \"const\": \"a\" }, { \"const\": \"b\" }] },\n",
            "    \"Delta\": { \"oneOf\": [{ \"$ref\": \"#/$defs/Beta\" }, { \"type\": \"string\" }] },\n",
            "    \"Epsilon\": { \"type\": \"string\" },\n",
            "    \"Zeta\": { \"type\": \"object\", \"properties\": {} }\n",
            "  },\n",
            "  \"properties\": {}\n",
            "}\n",
        ),
    );
    dir
}

/// 正向（AC-8）：`assets.interface.categories` 六键分布——`$defs` 六种形状各一条 ⇒
/// 六个键值全 1（键序 = 字典序），且与 `reexports` 的透传条目同源（同一份 `$defs` 遍历）。
#[tokio::test]

async fn archi_detail接口形状分布六键() {
    let dir = six_shape_root("assets-categories");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let interface = &payload["assets"]["interface"];
    assert_eq!(interface["present"], json!(true), "接口在盘：{interface}");
    assert_eq!(
        interface["categories"],
        json!({
            "class": 1,
            "enum": 1,
            "object": 1,
            "reexport": 1,
            "scalar": 1,
            "variant": 1,
        }),
        "六键形状分布逐值（零值键省略、字典序）：{interface}"
    );
    assert_eq!(
        interface["reexports"],
        json!(["Alpha"]),
        "透传键与形状分布同一次 `$defs` 遍历：{interface}"
    );
    let keys: Vec<&str> = interface["categories"]
        .as_object()
        .expect("形状分布为对象")
        .keys()
        .map(String::as_str)
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "键序为字典序：{keys:?}");
}

// ---------------------------------------------------------------------------
// 本变更：写入序规范化（两写工具响应面的 `reordered`）
// ---------------------------------------------------------------------------
/// 关系组分裂夹具（R1 违例）：`A` 组被 `B → Y` 切开，新增 `A → Z` 即并回。
const RELATIONS_DIRTY: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"X\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Y\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Z\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"X\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"Y\"\n",
);

/// 九块错位模型（子块在前、父块在后）：一次写即报九块（`blocks` 截到 8 项）。
fn nine_block_model() -> String {
    let mut source = String::new();
    for index in 0..9 {
        source.push_str(&format!("[element.\"P{index}.C\"]\nkind = \"module\"\n\n"));
    }
    for index in 0..9 {
        source.push_str(&format!("[element.\"P{index}\"]\nkind = \"module\"\n\n"));
    }
    source
}

/// 单模型文件的合成根（`01-core.toml`）。
fn model_root(tag: &str, source: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(dir.path(), "01-core.toml", source);
    dir
}

/// 模型文件绝对路径（`01-core.toml`）。
fn core_model_path(root: &Path) -> PathBuf {
    root.join(".dev-team/architecture/graph/model/01-core.toml")
}

/// 正向（AC-8 / C4）：元素写成功响应键面不变 + `reordered` 恒在场且零值形态恰
/// `{"moved":0,"blocks":[]}`（MUST NOT 因零值省略）。
#[tokio::test]

async fn 元素写响应reordered零值形态() {
    let dir = healthy("reorder-element-zero");
    let context = with_protect(dir.path());
    let payload = element_write(
        &context,
        json!({ "action": "upsert", "element": "App.Auth", "api": "declared" }),
    )
    .await;

    assert_eq!(
        payload["reordered"],
        json!({ "moved": 0, "blocks": [] }),
        "零值也写两字段（键恒在场）"
    );
    let mut keys: Vec<&str> = payload
        .as_object()
        .expect("响应为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "action",
            "changed",
            "counts",
            "created",
            "element",
            "file",
            "hash",
            "model",
            "relations",
            "reordered",
            "warnings",
        ],
        "元素面键面 10 → 11（既有十键逐字不变）"
    );
}

/// 正向（AC-1 / AC-8）：新建元素落在父子树中段 ⇒ `moved >= 1` 且 `blocks` 含该 FQN，
/// 盘上文本的子树连续与之一致。
#[tokio::test]

async fn 元素写响应reordered非零形态() {
    let dir = healthy("reorder-element-moved");
    let context = with_protect(dir.path());
    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth.Token",
            "kind": "module",
            "path": ["./src/auth/token/"],
        }),
    )
    .await;

    assert_eq!(payload["created"], json!(true), "新建分支");
    assert_eq!(
        payload["reordered"],
        json!({ "moved": 1, "blocks": ["App.Auth.Token"] }),
        "新元素收进父的子树区间即一块"
    );
    let text = fs::read_to_string(core_model_path(dir.path())).expect("读模型失败");
    let token = text
        .find("[element.\"App.Auth.Token\"]")
        .expect("新元素在盘");
    let billing = text.find("[element.\"App.Billing\"]").expect("兄弟在盘");
    assert!(token < billing, "盘上文本子树连续：\n{text}");
}

/// 正向（AC-3）：对写后文件重放同值 upsert ⇒ `reordered.moved = 0` 且盘上字节零变化。
#[tokio::test]

async fn 元素写同值重放零搬迁() {
    let dir = healthy("reorder-element-replay");
    let context = with_protect(dir.path());
    let first = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth.Token",
            "kind": "module",
            "path": ["./src/auth/token/"],
        }),
    )
    .await;
    assert_eq!(first["reordered"]["moved"], json!(1));
    let bytes = fs::read(core_model_path(dir.path())).expect("读模型失败");

    // 重放省去 kind（在案元素给 kind 即 Err），其余字段同值
    let second = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth.Token",
            "path": ["./src/auth/token/"],
        }),
    )
    .await;
    assert_eq!(
        second["reordered"],
        json!({ "moved": 0, "blocks": [] }),
        "重放 ⇒ 零搬迁"
    );
    assert_eq!(second["changed"], json!([]), "重放 ⇒ 零字段变化");
    assert_eq!(
        fs::read(core_model_path(dir.path())).expect("读模型失败"),
        bytes,
        "重放零字节变化"
    );
}

/// 正向（AC-5 / AC-8）：关系写造成 `from` 组分裂并回 ⇒ `moved >= 1`、`blocks` 为该
/// `from`，组连续化后文本序与 `reordered` 一致。
#[tokio::test]

async fn 关系写reordered搬迁语义() {
    let dir = model_root("reorder-relation", RELATIONS_DIRTY);
    let context = with_protect(dir.path());
    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({ "action": "upsert", "from": "A", "to": "Z" }),
    )
    .await;

    assert_eq!(
        payload["reordered"],
        json!({ "moved": 1, "blocks": ["A"] }),
        "组并回即一块"
    );
    let text = fs::read_to_string(core_model_path(dir.path())).expect("读模型失败");
    let z = text.find("to = \"Z\"").expect("新边在盘");
    let y = text.find("to = \"Y\"").expect("B 组在盘");
    assert!(z < y, "A 组连续（新边紧随 A 组组尾）：\n{text}");
}

/// 边界（AC-8 / D-3）：>8 块搬迁夹具 ⇒ `moved` 为真值 `> 8`、`blocks` 恰 8 项、成功响应
/// 未触截断且 < 3 KB。
#[tokio::test]

async fn reordered块数上限与响应体量未触截断() {
    let dir = model_root("reorder-cap", &nine_block_model());
    let context = with_protect(dir.path());
    let text = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "upsert", "element": "P0", "api": "declared" }),
        )
        .await
        .expect("写应成功");
    assert!(!text.contains("已截断"), "成功响应未触截断留痕：{text}");
    assert!(text.len() < 3 * 1024, "成功响应 < 3 KB：{} B", text.len());

    let payload: Value = serde_json::from_str(&text).expect("结果为 JSON 串");
    assert_eq!(
        payload["reordered"]["moved"],
        json!(9),
        "moved 为块数真值（不截断）"
    );
    let blocks = payload["reordered"]["blocks"]
        .as_array()
        .expect("blocks 为数组");
    assert_eq!(blocks.len(), 8, "blocks 恰 8 项");
    assert_eq!(blocks[0], json!("P0"), "按交付文本序");
    assert!(
        text.len() < MAX_RESULT_BYTES,
        "仍经 cap_result 收口（未触上限）"
    );
}

/// 异常（AC-8 异常面）：各 `Err` 响应（值域 / 必填 / 端点 / 落点 / 乐观锁 / 保护闸）不
/// 出现 `reordered` 键。
#[tokio::test]

async fn 失败路径零reordered键() {
    let dir = healthy("reorder-errors");
    let context = with_protect(dir.path());
    for (tool, input) in [
        (
            ARCHI_ELEMENT_TOOL,
            json!({ "action": "modify", "element": "App.Auth" }),
        ),
        (ARCHI_ELEMENT_TOOL, json!({ "action": "upsert" })),
        (
            ARCHI_ELEMENT_TOOL,
            json!({ "action": "upsert", "element": "Orphan", "kind": "module" }),
        ),
        (
            ARCHI_ELEMENT_TOOL,
            json!({ "action": "upsert", "element": "App.Auth", "summary": "x", "expect": "sha256:错值" }),
        ),
        (
            ARCHI_RELATION_TOOL,
            json!({ "action": "upsert", "from": "App.Auth", "to": "App.Legacy" }),
        ),
        (
            ARCHI_RELATION_TOOL,
            json!({ "action": "delete", "from": "App.Billing", "to": "App.Auth" }),
        ),
    ] {
        let error = context
            .execute(tool, &input)
            .await
            .expect_err("失败路径必须 Err");
        assert!(
            !error.contains("reordered"),
            "失败响应零 reordered 键（{tool}）：{error}"
        );
    }
}

/// 异常（AC-6）：脏夹具搬迁（`moved > 0`）的 `warnings` 与搬前同形——关系面恒空数组，
/// 元素面非 `path` / `api` 诱发的改动也不加项。
#[tokio::test]

async fn 搬迁不新增warnings条目() {
    let dir = model_root("reorder-warnings", RELATIONS_DIRTY);
    let context = with_protect(dir.path());
    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({ "action": "upsert", "from": "A", "to": "Z" }),
    )
    .await;
    assert_eq!(payload["reordered"]["moved"], json!(1), "确有搬迁");
    assert_eq!(payload["warnings"], json!([]), "关系面 warnings 恒空数组");

    let element = element_write(
        &context,
        json!({ "action": "upsert", "element": "A", "api": "declared" }),
    )
    .await;
    assert_eq!(
        element["warnings"],
        json!([]),
        "只改 api ⇒ 零 warning（搬迁不诱发判据）"
    );
    assert_eq!(
        element["reordered"],
        json!({ "moved": 0, "blocks": [] }),
        "搬前已合规 ⇒ 本次零搬迁"
    );
}

/// 正向（组合链路，入口 = 工具执行体）：`archi_relation` upsert → `plan_relation_upsert`
/// → `layout::normalize` → 保护闸 → 原子写；盘上字节 == 计划的 `content` == 规范化序，
/// 响应 `moved` 与计划同源；再重放一次 ⇒ `moved = 0` 且盘上字节零变化。
#[tokio::test]

async fn 组合链路盘上文本等于计划文本且重放零搬迁() {
    let dir = model_root("reorder-chain", RELATIONS_DIRTY);
    let context = with_protect(dir.path());
    let file = core_model_path(dir.path());
    let source_before = fs::read_to_string(&file).expect("读模型失败");

    let planned = archi::edit::plan_relation_upsert(dir.path(), "A", "Z", None, None, None, None)
        .expect("同一计划应成功");
    assert!(planned.reordered.moved >= 1, "计划面已报搬迁");

    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({ "action": "upsert", "from": "A", "to": "Z" }),
    )
    .await;
    assert_eq!(
        payload["reordered"]["moved"],
        json!(planned.reordered.moved),
        "响应 moved 与计划同源"
    );
    let after = fs::read_to_string(&file).expect("读模型失败");
    assert_eq!(after, planned.write.content, "盘上字节 == 计划的 content");
    assert_ne!(after, source_before, "首次规范化确实改了文本");

    let replay = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({ "action": "upsert", "from": "A", "to": "Z" }),
    )
    .await;
    assert_eq!(
        replay["reordered"],
        json!({ "moved": 0, "blocks": [] }),
        "重放零搬迁"
    );
    assert_eq!(
        fs::read_to_string(&file).expect("读模型失败"),
        after,
        "重放零字节变化"
    );
}

// ===========================================================================
// 本变更：`archi_contract(generate)` 执行链（渲染 → 逐份保护 → 端口写盘）
//
// 零框架级 mock：渲染（`archi::workspace_render`）、保护判定（真实 `ProtectRules`）与
// 模型 / 接口 / 入口源文全为真件；**唯一替身是端口 `archi::ArtifactWriter`**（显式注入
// 依赖，只记录入参与回传构造值，不复制渲染 / 比对 / 写盘）。
// ===========================================================================

/// 端口应答形态（`Ok` 两列按需构造 / `Err` 原文）。
enum WriterResponse {
    /// `written` = 全部应生成物
    WrittenAll,
    /// `unchanged` = 全部应生成物
    UnchangedAll,
    /// 预置结果（越根错 / 写盘失败等）
    Fixed(Result<archi::ArchiApiWriteOutcome, String>),
}

/// 记录型端口替身：`Mutex` 记录每次 `(root, files)`，按应答队列回传（队列空 = `WrittenAll`）。
struct RecordingWriter {
    calls: std::sync::Mutex<Vec<(PathBuf, Vec<archi::GeneratedFile>)>>,
    responses: std::sync::Mutex<std::collections::VecDeque<WriterResponse>>,
}

impl RecordingWriter {
    fn new() -> Self {
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
            responses: std::sync::Mutex::new(std::collections::VecDeque::new()),
        }
    }

    fn with_responses(responses: Vec<WriterResponse>) -> Self {
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
            responses: std::sync::Mutex::new(responses.into()),
        }
    }

    fn calls(&self) -> Vec<(PathBuf, Vec<archi::GeneratedFile>)> {
        self.calls.lock().expect("替身锁未中毒").clone()
    }

    fn call_count(&self) -> usize {
        self.calls.lock().expect("替身锁未中毒").len()
    }

    /// 交出的应生成物（repo 相对 POSIX 串，序即端口收到序）。
    fn handed(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .flat_map(|(root, files)| {
                files
                    .into_iter()
                    .map(move |file| archi::display(&root, &file.path))
                    .collect::<Vec<String>>()
            })
            .collect()
    }
}

impl archi::ArtifactWriter for RecordingWriter {
    fn write(
        &self,
        root: &Path,
        files: &[archi::GeneratedFile],
    ) -> Result<archi::ArchiApiWriteOutcome, String> {
        self.calls
            .lock()
            .expect("替身锁未中毒")
            .push((root.to_path_buf(), files.to_vec()));
        let relative = |file: &archi::GeneratedFile| archi::display(root, &file.path);
        let response = self
            .responses
            .lock()
            .expect("替身锁未中毒")
            .pop_front()
            .unwrap_or(WriterResponse::WrittenAll);
        match response {
            WriterResponse::WrittenAll => Ok(archi::ArchiApiWriteOutcome {
                written: files.iter().map(relative).collect(),
                unchanged: Vec::new(),
            }),
            WriterResponse::UnchangedAll => Ok(archi::ArchiApiWriteOutcome {
                written: Vec::new(),
                unchanged: files.iter().map(relative).collect(),
            }),
            WriterResponse::Fixed(result) => result,
        }
    }
}

/// 接入替身端口的上下文（真实规则集 + 显式注入的端口）。
fn with_writer(root: &Path, writer: &Arc<RecordingWriter>) -> ArchiContext {
    with_protect(root).with_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>))
}

/// 接口定义语料（1 op `file_stem` + 1 类型 `LocalGate`，带自我镜像 `$ref`：可过九道闸）。
const GENERATE_SCHEMA: &str = r##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "App.Api.Subject.schema.json",
  "title": "App.Api.Subject",
  "$comment": "手写接口真相：本文件是接口的唯一凭据，不是生成物",
  "$defs": { "LocalGate": { "type": "object", "properties": {} } },
  "properties": {
    "file_stem": {
      "x-function": {
        "owner": "LocalGate",
        "params": [{ "name": "timestamp", "schema": { "type": "string" } }],
        "returns": { "type": "string" }
      }
    },
    "LocalGate": { "$ref": "#/$defs/LocalGate" }
  }
}
"##;

/// 接口面留白的接口定义（`$defs` 与 `properties` 皆空 ⇒ 零 `.i.*` 产出）。
const EMPTY_SCHEMA: &str = concat!(
    "{\n",
    "  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n",
    "  \"$id\": \"App.Api.Subject.schema.json\",\n",
    "  \"title\": \"App.Api.Subject\",\n",
    "  \"$defs\": {},\n",
    "  \"properties\": {}\n",
    "}\n",
);

/// 入口源文（`pub fn file_stem` 与接口的 op 同名 ⇒ 抽取面与接口面可对拍）。
const GENERATE_ENTRY: &str = "pub fn file_stem(timestamp: &str) -> String { String::new() }\n";

/// 健康生成根：模型（容器 + 域 + 叶元素带 `path`）+ 接口定义 + 入口源文。
fn generate_root(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-api.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Api\"]\nkind = \"composite\"\n\n",
            "[element.\"App.Api.Subject\"]\nkind = \"module\"\n",
            "path = [\"./crates/api/subject/\"]\n",
            "entry = \"./crates/api/subject/src/lib.rs\"\n",
        ),
    );
    write_file(dir.path(), "crates/api/subject/src/lib.rs", GENERATE_ENTRY);
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Api/Subject.schema.json",
        GENERATE_SCHEMA,
    );
    dir
}

/// 两份应生成物的健康根：同上加一个同形叶元素（`App.Api.Other`），单次渲染出两份 `.i.rs`
/// （入口同级，两类生成物里只有 Rust 侧实例）。
fn two_generated_root(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-api.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Api\"]\nkind = \"composite\"\n\n",
            "[element.\"App.Api.Subject\"]\nkind = \"module\"\n",
            "path = [\"./crates/api/subject/\"]\n",
            "entry = \"./crates/api/subject/src/lib.rs\"\n\n",
            "[element.\"App.Api.Other\"]\nkind = \"module\"\n",
            "path = [\"./crates/api/other/\"]\n",
            "entry = \"./crates/api/other/src/lib.rs\"\n",
        ),
    );
    write_file(dir.path(), "crates/api/subject/src/lib.rs", GENERATE_ENTRY);
    write_file(dir.path(), "crates/api/other/src/lib.rs", GENERATE_ENTRY);
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Api/Subject.schema.json",
        GENERATE_SCHEMA,
    );
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Api/Other.schema.json",
        &GENERATE_SCHEMA.replace("App.Api.Subject", "App.Api.Other"),
    );
    dir
}

/// 落一份用户写保护规则（绝对 glob：相对 glob 会按 `**/` 前缀归一，跨平台匹配面不稳）。
fn write_user_rules(root: &Path, rules: &[(&str, &str)]) {
    let root_text = root.to_string_lossy().replace('\\', "/");
    let files: Vec<Value> = rules
        .iter()
        .map(|(relative, reason)| {
            json!({ "glob": format!("{root_text}/{relative}"), "reason": reason })
        })
        .collect();
    let config = json!({ "write_protection": { "files": files } });
    let config_path = foundation::layout::config_path(root);
    fs::create_dir_all(config_path.parent().expect("配置有父目录")).expect("建配置目录失败");
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&config).expect("配置序列化"),
    )
    .expect("写配置文件失败");
}

/// 生成物写工具名（本体驻挂载清单）。
const GENERATE_TOOL: &str = crate::sdk::mount::ARCHI_CONTRACT_TOOL;

/// 正向（AC-3）：健康根 → 响应三键齐备；替身端口收到的 `root` 与 `files` 与
/// `archi::workspace_render(root)` 的产出**逐字相等**（执行体零重渲染 / 零改写 / 零重排），
/// `written` 与端口回传值相等、`conflicts` 空。
#[tokio::test]

async fn 生成物写执行链三键齐备且渲染同源() {
    let dir = generate_root("generate-ok");
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let expected = archi::workspace_render(dir.path()).expect("渲染应成功");
    assert!(!expected.is_empty(), "健康根应有应生成物");

    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;

    for key in ["written", "unchanged", "conflicts"] {
        assert!(
            value.get(key).is_some(),
            "响应三键齐备（含 `{key}`）：{value}"
        );
    }
    assert_eq!(value["conflicts"], json!([]), "无规则命中 ⇒ 冲突空");

    let calls = writer.calls();
    assert_eq!(calls.len(), 1, "端口恰被调用一次");
    assert_eq!(
        calls[0].0,
        dir.path(),
        "端口收到的 root = 上下文 root（会话 cwd）"
    );
    assert_eq!(
        calls[0].1, expected,
        "交端口的应生成物与 workspace_render 逐项逐字相等"
    );

    let expected_written: Vec<String> = expected
        .iter()
        .map(|file| archi::display(dir.path(), &file.path))
        .collect();
    assert_eq!(
        value["written"],
        json!(expected_written),
        "written 与端口回传值相等（执行体零改写）"
    );
    assert_eq!(value["unchanged"], json!([]), "首轮零 unchanged");
}

/// 边界（AC-7）：应生成集只有入口同级 `.i.rs` / `.i.ts` 两类——① 无 `.schema.json` 的模型根
/// ⇒ `files` 空集（接口面无声明 ⇒ 零生成物；零产出是正常）；② 三元素模型（一元素有 op /
/// 一元素接口留白 / 一元素无接口文件）⇒ `files` 恰一份 `.i.rs`，后两元素零条目；两例端口
/// 均被调用一次。
#[tokio::test]

async fn 生成物应生成集两形态() {
    // ① 无接口文件
    let bare = tempdir("generate-bare");
    write_model(
        bare.path(),
        "01-api.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Api\"]\nkind = \"composite\"\n\n",
            "[element.\"App.Api.Subject\"]\nkind = \"module\"\n",
            "path = [\"./crates/api/subject/\"]\n",
        ),
    );
    write_file(bare.path(), "crates/api/subject/src/lib.rs", GENERATE_ENTRY);
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(bare.path(), &writer);
    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    assert_eq!(writer.call_count(), 1, "端口被调用一次");
    let handed = writer.handed();
    assert!(handed.is_empty(), "零 schema ⇒ 应生成集为空集：{handed:?}");
    assert_eq!(value["written"], json!([]), "零产出如实转出：{value}");
    assert_eq!(value["conflicts"], json!([]), "无规则命中");

    // ② 三元素：有 op / path 空 / 接口留白
    let mixed = tempdir("generate-mixed");
    write_model(
        mixed.path(),
        "01-api.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.One\"]\nkind = \"module\"\npath = [\"./crates/api/one/\"]\n",
            "entry = \"./crates/api/one/src/lib.rs\"\n\n",
            "[element.\"App.Two\"]\nkind = \"module\"\npath = [\"./crates/api/two/\"]\n",
            "entry = \"./crates/api/two/src/lib.rs\"\n\n",
            "[element.\"App.Three\"]\nkind = \"module\"\npath = [\"./crates/api/three/\"]\n",
            "entry = \"./crates/api/three/src/lib.rs\"\n",
        ),
    );
    for name in ["one", "two", "three"] {
        write_file(
            mixed.path(),
            &format!("crates/api/{name}/src/lib.rs"),
            GENERATE_ENTRY,
        );
    }
    // One：有 op 的接口（产 `.i.rs`）；Two：接口留白（零 `.i.*`）；Three：无接口文件
    write_file(
        mixed.path(),
        ".dev-team/architecture/models/App/One.schema.json",
        &GENERATE_SCHEMA.replace("App.Api.Subject", "App.One"),
    );
    write_file(
        mixed.path(),
        ".dev-team/architecture/models/App/Two.schema.json",
        &EMPTY_SCHEMA.replace("App.Api.Subject", "App.Two"),
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(mixed.path(), &writer);
    let _ = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await;
    let handed = writer.handed();
    assert_eq!(
        handed.len(),
        1,
        "恰一份 `.i.rs`（两类生成物，零索引）：{handed:?}"
    );
    assert_eq!(
        handed
            .iter()
            .filter(|path| path.contains("/src/lib.i.rs"))
            .count(),
        1,
        "只有有 op 的元素产 `.i.rs`：{handed:?}"
    );
    assert!(
        handed
            .iter()
            .any(|path| path.ends_with("crates/api/one/src/lib.i.rs")),
        "有 op 的元素产 `.i.rs`：{handed:?}"
    );
    assert!(
        !handed.iter().any(|path| path.contains("api/two/")),
        "接口留白的元素零条目：{handed:?}"
    );
    assert!(
        !handed.iter().any(|path| path.contains("api/three/")),
        "无接口文件的元素零条目：{handed:?}"
    );
}

/// 异常：装配缺失两态——① `with_writer(None)` ⇒ `Err` 且文案点名装配缺失；②
/// `protect == None` ⇒ `Err`（fail-closed：无规则集不等于无规则）；两例端口零调用、磁盘
/// 零变化。
#[tokio::test]

async fn 生成物写装配缺失两态() {
    let dir = generate_root("generate-unwired");
    let before = snapshot(dir.path());

    // ① 端口缺席（规则集仍在）
    let error = with_protect(dir.path())
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("端口未装配必须 Err");
    assert!(
        error.contains("写盘端口未装配") && error.contains(GENERATE_TOOL),
        "文案点名装配缺失与工具名：{error}"
    );

    // ② 规则集缺席（端口仍在）
    let writer = Arc::new(RecordingWriter::new());
    let unwired = ArchiContext::new(dir.path().to_path_buf())
        .with_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>));
    let error = unwired
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("规则集缺席必须 Err（fail-closed）");
    assert!(
        error.contains("写入保护规则未装配"),
        "文案点名规则集缺失：{error}"
    );
    assert_eq!(writer.call_count(), 0, "两例端口零调用");
    assert_eq!(snapshot(dir.path()), before, "两例磁盘零变化");
}

/// 正向（AC-15）：同一根连续两次 `execute`——两次交给端口的 `files` 逐项字节相等（执行体零
/// 缓存、零跨调用状态）；替身第一次回 `written = all`、第二次回 `unchanged = all`，两轮响应
/// 如实转出（幂等判据单点归写盘实现，执行体不做第二份字节比对）。
#[tokio::test]

async fn 生成物写两次调用字节相同且幂等如实转出() {
    let dir = generate_root("generate-idempotent");
    let writer = Arc::new(RecordingWriter::with_responses(vec![
        WriterResponse::WrittenAll,
        WriterResponse::UnchangedAll,
    ]));
    let context = with_writer(dir.path(), &writer);
    let expected = archi::workspace_render(dir.path()).expect("渲染应成功");

    let first = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    let second = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;

    let calls = writer.calls();
    assert_eq!(calls.len(), 2, "两次调用各交端口一次");
    assert_eq!(calls[0].1, calls[1].1, "两次交给端口的 files 逐项相等");
    assert_eq!(calls[0].1, expected, "执行体零重渲染（与渲染单点同源）");

    assert!(
        !first["written"].as_array().expect("数组").is_empty(),
        "第一轮如实转出 written：{first}"
    );
    assert_eq!(first["unchanged"], json!([]), "第一轮零 unchanged");
    assert_eq!(second["written"], json!([]), "第二轮零 written（如实转出）");
    assert!(
        !second["unchanged"].as_array().expect("数组").is_empty(),
        "第二轮全部 unchanged：{second}"
    );
}

/// 边界（AC-15）：生成物已被手改成旧内容（盘上字节 ≠ 应生成物）⇒ 执行体不预判「已新鲜」、
/// 仍整批交端口（比对权只在写盘单点）。
#[tokio::test]

async fn 生成物写不预判新鲜度仍整批交端口() {
    let dir = generate_root("generate-stale");
    let stale = "// 手改过的旧内容\n";
    write_file(dir.path(), "crates/api/subject/src/lib.i.rs", stale);
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);

    let expected = archi::workspace_render(dir.path()).expect("渲染应成功");
    let _ = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;

    let calls = writer.calls();
    assert_eq!(calls.len(), 1, "仍整批交端口一次");
    assert_eq!(calls[0].1, expected, "旧内容的文件亦在批内（零预判）");
    assert!(
        calls[0]
            .1
            .iter()
            .any(|file| file.path.ends_with("lib.i.rs")),
        "旧内容的该份在批内"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("crates/api/subject/src/lib.i.rs"))
            .expect("读生成物失败"),
        stale,
        "执行体不写盘（写盘归端口实现）"
    );
}

/// 异常（AC-15）：端口返回 `Err("写入失败（…）不回滚")` ⇒ 工具 `Err`（`is_error`）、响应不
/// 出现三键；端口恰一次调用（`Err` 前无第二次写盘尝试）。
#[tokio::test]

async fn 生成物写端口err原文透传且零重试() {
    let dir = generate_root("generate-port-err");
    let message = "写入失败（crates/api/subject/src/lib.i.rs）：父路径被同名文件占位，此前已写入 1 份，不回滚";
    let writer = Arc::new(RecordingWriter::with_responses(vec![
        WriterResponse::Fixed(Err(message.to_owned())),
    ]));
    let context = with_writer(dir.path(), &writer);

    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("端口 Err ⇒ 工具 Err（不吞、不改写成 Ok 冲突）");
    assert_eq!(error, message, "Err 原文透传（执行体零包装）");
    assert!(
        !error.contains("conflicts"),
        "Err 路径不产出三键响应：{error}"
    );
    assert_eq!(writer.call_count(), 1, "Err 前无第二次写盘尝试");
}

// ---------------------------------------------------------------------------
// 逐份保护判定与整批拒绝
// ---------------------------------------------------------------------------

/// 正向：用户规则命中应生成的一份 `.i.rs` ⇒ `conflicts` 恰含该项（`path` 为 repo 相对
/// POSIX、`reason` 取用户规则文案且 `%t` = 工具名），`written` / `unchanged` 皆空数组、端口
/// 零调用、工具仍 `Ok`、磁盘零变化。
#[tokio::test]

async fn 生成物写命中保护即整批拒绝() {
    let dir = generate_root("generate-conflict");
    write_user_rules(
        dir.path(),
        &[("crates/api/subject/src/lib.i.rs", "生成物只经 %t 写（%s）")],
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let before = snapshot(dir.path());

    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;

    let conflicts = value["conflicts"].as_array().expect("冲突为数组");
    assert_eq!(conflicts.len(), 1, "恰一条冲突：{value}");
    assert_eq!(
        conflicts[0]["path"],
        json!("crates/api/subject/src/lib.i.rs"),
        "路径为 repo 相对 POSIX"
    );
    let reason = conflicts[0]["reason"].as_str().expect("reason 为字符串");
    assert!(
        reason.contains("生成物只经") && reason.contains(GENERATE_TOOL),
        "拒串取用户文案且 %t 已替换为工具名：{reason}"
    );
    assert!(
        reason.contains("crates/api/subject/src/lib.i.rs"),
        "拒串含被拒路径（%s 已替换）：{reason}"
    );
    assert!(
        !reason.contains("%s") && !reason.contains("%t"),
        "零占位残留"
    );
    assert_eq!(value["written"], json!([]), "written 空数组");
    assert_eq!(value["unchanged"], json!([]), "unchanged 空数组");
    assert_eq!(writer.call_count(), 0, "整批拒绝 ⇒ 端口零调用");
    assert_eq!(snapshot(dir.path()), before, "磁盘零变化");
}

/// 边界：两份 `.i.rs` 各自命中 ⇒ `conflicts` 两条且序与 `files` 序一致（不排序、不去重）；
/// 同 fixture 去规则 ⇒ 零 `conflicts`、端口被调用（射程不误伤）。
#[tokio::test]

async fn 生成物写冲突序与两份命中形态() {
    let dir = two_generated_root("generate-conflict-order");
    let expected: Vec<String> = archi::workspace_render(dir.path())
        .expect("渲染应成功")
        .iter()
        .map(|file| archi::display(dir.path(), &file.path))
        .collect();
    assert_eq!(expected.len(), 2, "两份 `.i.rs`：{expected:?}");
    write_user_rules(
        dir.path(),
        &[
            ("crates/api/subject/src/lib.i.rs", "写保护甲"),
            ("crates/api/other/src/lib.i.rs", "写保护乙"),
        ],
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    let paths: Vec<String> = value["conflicts"]
        .as_array()
        .expect("数组")
        .iter()
        .map(|entry| entry["path"].as_str().expect("path").to_owned())
        .collect();
    assert_eq!(paths, expected, "冲突序与 files 序一致（不排序、不去重）");
    assert_eq!(writer.call_count(), 0, "两份命中 ⇒ 整批零写盘");

    // 同 fixture 去规则：射程不误伤
    let clean = two_generated_root("generate-conflict-clean");
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(clean.path(), &writer);
    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    assert_eq!(value["conflicts"], json!([]), "无规则 ⇒ 零冲突");
    assert_eq!(writer.call_count(), 1, "无规则 ⇒ 端口被调用");
}

/// 异常（反向锚）：`archi_contract` 无 `path` 入参仍须在保护射程内——拒绝串含工具名与路径
/// （证明判定不靠入参 `path`）；保护判定零第二份规则集（源码锚：执行体内只出现
/// `evaluate_target`，零自建 glob / 零自拼 reason）。
#[tokio::test]

async fn 生成物写保护判定不靠入参且单点() {
    let dir = generate_root("generate-conflict-tool-name");
    write_user_rules(
        dir.path(),
        &[("crates/api/subject/src/lib.i.rs", "仅 %t 可写：%s")],
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);

    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    let reason = value["conflicts"][0]["reason"]
        .as_str()
        .expect("reason 为字符串")
        .to_owned();
    assert!(
        reason.contains(GENERATE_TOOL) && reason.contains("crates/api/subject/src/lib.i.rs"),
        "拒串含工具名与路径（判定不靠入参 path）：{reason}"
    );

    let source = include_str!("archi_tool.rs");
    let start = source
        .find("fn generate_artifacts(")
        .expect("生成支在执行体在案");
    let body = source[start..]
        .split("\n    /// ")
        .next()
        .expect("函数体收口");
    assert_eq!(
        body.matches("evaluate_target(").count(),
        1,
        "保护判定只经单点 evaluate_target"
    );
    for stray in ["globset", "Glob::new", "match_glob", "%s", "%t"] {
        assert!(
            !body.contains(stray),
            "零第二份规则集 / 零自拼 reason：`{stray}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 零产出三成因（AC-5 校准口径）+ 响应形状 + 写作范围封闭
// ---------------------------------------------------------------------------

/// 判定「两列里零 `.i.*` 条目」（零产出的可断言形态：应生成集为空集，两列亦为空）。
fn assert_no_incremental_generated(written: &Value, unchanged: &Value) {
    for column in [written, unchanged] {
        for entry in column.as_array().expect("两列恒为数组") {
            let path = entry.as_str().expect("条目为字符串");
            assert!(
                !path.contains(".i.rs") && !path.contains(".i.ts"),
                "零产出成因下 `.i.*` 零条目：{path}"
            );
        }
    }
}

/// 正向（AC-5 校准口径）：三例各自调用——① 未写 `.schema.json`；② 接口面留白
/// （`$defs {}` + `properties {}`）；③ 有 op 但入口未解析（`entry` 未声明）：三例
/// `is_error` 均为假、两列零 `.i.*` 条目（应生成集为空集，零索引）、磁盘零变化（替身不触盘）。
#[tokio::test]

async fn 零产出三成因均为正常() {
    // ① 未写接口定义
    let no_schema = tempdir("generate-zero-no-schema");
    write_model(
        no_schema.path(),
        "01-api.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Api\"]\nkind = \"composite\"\n\n\
         [element.\"App.Api.Subject\"]\nkind = \"module\"\npath = [\"./crates/api/subject/\"]\n",
    );
    write_file(
        no_schema.path(),
        "crates/api/subject/src/lib.rs",
        GENERATE_ENTRY,
    );

    // ② 接口面留白
    let blank = generate_root("generate-zero-blank");
    write_file(
        blank.path(),
        ".dev-team/architecture/models/App/Api/Subject.schema.json",
        EMPTY_SCHEMA,
    );

    // ③ 有 op 但入口未解析（`entry` 未声明 ⇒ 生成面判定 `Absent(Undeclared)`）
    let no_entry = tempdir("generate-zero-no-entry");
    write_model(
        no_entry.path(),
        "01-api.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Api\"]\nkind = \"composite\"\n\n\
         [element.\"App.Api.Subject\"]\nkind = \"module\"\npath = [\"./crates/api/subject/\"]\n",
    );
    write_file(
        no_entry.path(),
        ".dev-team/architecture/models/App/Api/Subject.schema.json",
        GENERATE_SCHEMA,
    );

    for (label, dir) in [
        ("未写 .schema.json", no_schema),
        ("接口面留白", blank),
        ("入口未解析", no_entry),
    ] {
        let writer = Arc::new(RecordingWriter::new());
        let context = with_writer(dir.path(), &writer);
        let before = snapshot(dir.path());
        let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;

        assert_eq!(
            value["conflicts"],
            json!([]),
            "{label}：零冲突（零产出不是冲突）"
        );
        assert_no_incremental_generated(&value["written"], &value["unchanged"]);
        assert_eq!(writer.call_count(), 1, "{label}：端口被调用一次");
        assert_eq!(
            snapshot(dir.path()),
            before,
            "{label}：磁盘零变化（替身不触盘）"
        );
        let handed = writer.handed();
        assert!(
            handed.is_empty(),
            "{label}：应生成集为空集（零索引、零 `.i.*`）：{handed:?}"
        );
    }
}

/// 边界：三类成因同株并存（三元素各占一因）⇒ 一份 `.i.*` 都不产生、零 `Err`、`conflicts`
/// 空；零元素模型根 ⇒ `files` 落回空集（零入口元素 ⇒ 零生成物）。
#[tokio::test]

async fn 零产出同株并存与零元素根() {
    let dir = tempdir("generate-zero-mixed");
    write_model(
        dir.path(),
        "01-api.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            // ① 未写接口定义
            "[element.\"App.One\"]\nkind = \"module\"\npath = [\"./crates/api/one/\"]\n",
            "entry = \"./crates/api/one/src/lib.rs\"\n\n",
            // ② 接口面留白
            "[element.\"App.Two\"]\nkind = \"module\"\npath = [\"./crates/api/two/\"]\n",
            "entry = \"./crates/api/two/src/lib.rs\"\n\n",
            // ③ 有 op 但入口未解析（`entry` 未声明）
            "[element.\"App.Three\"]\nkind = \"module\"\npath = [\"./crates/api/three/\"]\n",
        ),
    );
    for name in ["one", "two"] {
        write_file(
            dir.path(),
            &format!("crates/api/{name}/src/lib.rs"),
            GENERATE_ENTRY,
        );
    }
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Two.schema.json",
        &EMPTY_SCHEMA.replace("App.Api.Subject", "App.Two"),
    );
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Three.schema.json",
        &GENERATE_SCHEMA.replace("App.Api.Subject", "App.Three"),
    );

    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let value = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    assert_no_incremental_generated(&value["written"], &value["unchanged"]);
    assert_eq!(value["conflicts"], json!([]), "零冲突");
    let handed = writer.handed();
    assert!(handed.is_empty(), "三因同株 ⇒ 应生成集为空集：{handed:?}");

    // 零元素模型根
    let empty = tempdir("generate-zero-empty");
    write_model(
        empty.path(),
        "01-api.toml",
        "[element.\"App\"]\nkind = \"package\"\n",
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(empty.path(), &writer);
    let _ = execute_json(&context, GENERATE_TOOL, json!({ "action": "generate" })).await;
    let handed = writer.handed();
    assert!(handed.is_empty(), "零元素根同样零生成物：{handed:?}");
}

/// 异常：坏模型（TOML 语法错）⇒ `Err` 且诊断带 `file:line`（与「零产出」严格可分）、端口
/// 零调用、磁盘零变化。
#[tokio::test]

async fn 坏模型与零产出严格可分() {
    let dir = tempdir("generate-broken-model");
    write_model(
        dir.path(),
        "01-broken.toml",
        "[element.\"App]\nkind = \"package\"\n",
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let before = snapshot(dir.path());

    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("坏模型必须 Err（零产出才是正常）");
    assert!(
        error.contains("01-broken.toml:") || error.contains("01-broken.toml @ "),
        "诊断带 file:line：{error}"
    );
    assert_eq!(writer.call_count(), 0, "渲染失败 ⇒ 端口零调用");
    assert_eq!(snapshot(dir.path()), before, "磁盘零变化");
}

/// 正向：三键恒在场（`conflicts` 非空时 `written` / `unchanged` 仍在且为 `[]`）；
/// `written` / `unchanged` 串均 repo 相对 POSIX（无 root 前缀、无反斜杠、无 `./` 前缀）。
#[test]

fn 响应形状三字段且路径相对形态() {
    // 该用例的断言面纯字符串形态（不触盘）：以渲染单点的产出形态为准
    let dir = generate_root("generate-shape");
    let files = archi::workspace_render(dir.path()).expect("渲染应成功");
    assert!(!files.is_empty(), "夹具应有应生成物");
    for file in &files {
        let display = archi::display(dir.path(), &file.path);
        assert!(!display.contains('\\'), "无正斜杠归一后的反斜杠：{display}");
        assert!(!display.starts_with("./"), "无 `./` 前缀：{display}");
        let root_text = dir.path().to_string_lossy().replace('\\', "/");
        assert!(
            !display.starts_with(&root_text),
            "无 root 前缀（repo 相对）：{display}"
        );
        assert!(
            display.ends_with(".i.rs") || display.ends_with(".i.ts"),
            "条目恒为两类生成物之一（`.i.rs` / `.i.ts`，零索引）：{display}"
        );
    }
}

/// 边界：空结果序列化为 `[]` 而非 `null`；`conflicts` 每项恒含 `path` + `reason` 两键（零
/// 第三键、零嵌套 DTO）。
#[tokio::test]

async fn 响应形状空数组与冲突两键() {
    let dir = generate_root("generate-shape-empty");
    write_user_rules(
        dir.path(),
        &[("crates/api/subject/src/lib.i.rs", "形状面拒绝串")],
    );
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);
    let text = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect("冲突不是 Err");
    let value: Value = serde_json::from_str(&text).expect("JSON 串");
    assert!(
        text.contains("\"written\":[]") && text.contains("\"unchanged\":[]"),
        "空结果序列化为 `[]` 而非 `null`：{text}"
    );
    let conflict = value["conflicts"][0].as_object().expect("冲突为对象");
    let mut keys: Vec<&str> = conflict.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["path", "reason"], "冲突项恒两键（零第三键）");
    assert!(
        conflict.values().all(|value| !value.is_object()),
        "零嵌套 DTO：{conflict:?}"
    );
}

/// 异常：端口返回越根错（`Err`）⇒ 工具 `Err` 原文透传（执行体不吞错、不改写为 `Ok` 冲突）；
/// 输出仍过 `tools::cap_result` 单点（源码锚：零第二份截断实现）。
#[tokio::test]

async fn 响应形状越根错透传且过同一收口() {
    let dir = generate_root("generate-shape-escape");
    let message = "写入失败（../outside.i.rs）：目标越出观察根（/repo），零写盘";
    let writer = Arc::new(RecordingWriter::with_responses(vec![
        WriterResponse::Fixed(Err(message.to_owned())),
    ]));
    let context = with_writer(dir.path(), &writer);

    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("越根错必须 Err");
    assert_eq!(error, message, "原文透传（零改写为 Ok 冲突）");
    assert!(!error.contains("conflicts"), "不被包装成三键响应：{error}");

    let source = include_str!("archi_tool.rs");
    assert_eq!(
        source.matches("tools::cap_result(").count(),
        1,
        "输出收口单点（零第二份截断实现）"
    );
}

// ---------------------------------------------------------------------------
// 写作范围封闭与零第二份实现（源码锚）
// ---------------------------------------------------------------------------
/// 正向：`archi_tool.rs` 内零 `fs::write` / 零 `std::process` / 零 `Command::new`（写盘消费面
/// 唯一的建目录点 `create_dir_all` 及其位次由 `建目录锚唯一且位于保护闸与写盘之间` 守）；生成臂只
/// 串接 `archi::workspace_render` → `ProtectRules::evaluate_target` → `writer.write` 三个既有
/// 单点（零 TOML 拼接、零模型写回、零契约写入）。
#[test]

fn 生成臂写作范围封闭源码锚() {
    let source = include_str!("archi_tool.rs");
    // 文档注释里的禁令句（「MUST NOT 出现第二份生成物 `fs::write`」）不计入代码面判据
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for forbidden in ["fs::write", "std::process", "Command::new"] {
        assert!(
            !code.contains(forbidden),
            "执行体零写盘 / 零 spawn：`{forbidden}`"
        );
    }
    let start = source
        .find("fn generate_artifacts(")
        .expect("生成支在执行体在案");
    let body = source[start..]
        .split("\n    /// ")
        .next()
        .expect("函数体收口");
    for single_point in [
        "archi::workspace_render(",
        ".evaluate_target(",
        "writer.write(",
    ] {
        assert_eq!(
            body.matches(single_point).count(),
            1,
            "三个既有单点各恰一处：`{single_point}`"
        );
    }
    for stray in [
        "plan_element_upsert",
        "plan_relation_upsert",
        "toml::",
        "validate_schema(",
    ] {
        assert!(
            !body.contains(stray),
            "零 TOML 拼接 / 零模型写回 / 零契约写入：`{stray}`"
        );
    }
}

/// 边界：模块头与 `execute` doc 的臂清单计数为「八支 / 五只读 + 三写（两模型写 + 一契约
/// 产物写）」，且与 `execute` match 的实际臂数一致（八臂 + `other` 兜底）。
#[test]

fn 生成臂计数与doc一致() {
    let source = include_str!("archi_tool.rs");
    assert!(
        source.contains("五只读 + 三写（两模型写 + 一契约产物写）"),
        "模块头口径随动"
    );
    assert!(
        source.contains("八支共用同一 per-turn 上下文"),
        "模块头臂数随动"
    );
    assert!(
        !source.contains("五只读 + 两写"),
        "旧口径「五只读 + 两写」零命中"
    );

    let start = source
        .find("pub(crate) async fn execute(")
        .expect("execute 在案");
    let body = source[start..]
        .split("\n    /// ")
        .next()
        .expect("函数体收口");
    assert_eq!(
        body.matches("=> self.").count(),
        8,
        "match 实际八臂（五只读 + 三写）：{body}"
    );
    assert!(
        body.contains("other => return Err("),
        "未知名兜底臂在场：{body}"
    );
}

/// 异常：未知名仍 `Err`（第八臂不吞 `archi_contract_x` / 空串）；`archi_contract` 不写
/// `<叶段>.schema.json` / `<叶段>.md`（写前写后两文件字节与 `mtime` 逐字不变）。
#[tokio::test]

async fn 生成物写不动契约资产且未知名仍err() {
    let dir = generate_root("generate-scope");
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);

    for unknown in ["archi_contract_x", "", "archi_contrac"] {
        let error = context
            .execute(unknown, &json!({}))
            .await
            .expect_err("未知名必须 Err");
        assert!(
            error.contains("未知架构工具") && error.contains(unknown),
            "文案含未知名 `{unknown}`：{error}"
        );
    }
    assert_eq!(writer.call_count(), 0, "未知名零端口调用");

    let schema = dir
        .path()
        .join(".dev-team/architecture/models/App/Api/Subject.schema.json");
    let doc = dir
        .path()
        .join(".dev-team/architecture/models/App/Api/Subject.md");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Api/Subject.md",
        "# App.Api.Subject\n\n## 职能\n\n生成器械语料。\n",
    );
    let schema_before = fs::read(&schema).expect("读接口定义失败");
    let doc_before = fs::read(&doc).expect("读文档失败");
    let schema_mtime = fs::metadata(&schema)
        .expect("接口元数据")
        .modified()
        .expect("mtime");
    let doc_mtime = fs::metadata(&doc)
        .expect("文档元数据")
        .modified()
        .expect("mtime");

    let _ = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect("生成应 Ok");

    assert_eq!(
        fs::read(&schema).expect("读接口定义失败"),
        schema_before,
        "接口字节不变"
    );
    assert_eq!(
        fs::read(&doc).expect("读文档失败"),
        doc_before,
        "文档字节不变"
    );
    assert_eq!(
        fs::metadata(&schema)
            .expect("接口元数据")
            .modified()
            .expect("mtime"),
        schema_mtime,
        "接口 mtime 不变"
    );
    assert_eq!(
        fs::metadata(&doc)
            .expect("文档元数据")
            .modified()
            .expect("mtime"),
        doc_mtime,
        "文档 mtime 不变"
    );
}

// ---------------------------------------------------------------------------
// 元素根重复的工具面（AC-9）：两个工具同文案源 / 零写盘 / 写面第六种 warning
// ---------------------------------------------------------------------------

/// 重复根模型（`App` 包 + 两模块同一条 `path`）。
fn duplicate_root_model() -> String {
    concat!(
        "[element.\"App\"]\nkind = \"package\"\n\n",
        "[element.\"App.Api\"]\nkind = \"composite\"\n\n",
        "[element.\"App.Api.Subject\"]\nkind = \"module\"\n",
        "path = [\"./crates/shared/\"]\n\n",
        "[element.\"App.Api.Fixture\"]\nkind = \"module\"\n",
        "path = [\"crates/shared\"]\n",
    )
    .to_owned()
}

/// 异常（AC-9）：`archi_contract` 在重复根模型下 `Err`（`is_error`）——文案含「元素根重复」
/// 与两侧 FQN；注入的 `ArtifactWriter` 端口零回传、盘面字节快照前后相等（零写盘）；错误串
/// 里零 `written` 形载荷（不是「空数组」）。
#[tokio::test]

async fn archi_contract重复根即err且零写盘() {
    let dir = tempdir("generate-duplicate-root");
    write_model(dir.path(), "01-api.toml", &duplicate_root_model());
    write_file(dir.path(), "crates/shared/src/lib.rs", GENERATE_ENTRY);
    let writer = Arc::new(RecordingWriter::new());
    let context = with_writer(dir.path(), &writer);

    let before = snapshot(dir.path());
    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "generate" }))
        .await
        .expect_err("重复根 ⇒ Err（is_error）");
    // 结构诊断单点（`dto::graph_diagnostics_error`）的线形：`duplicatePath` + 位置
    assert!(
        error.contains("模型结构错") && error.contains("duplicatePath"),
        "文案点名结构诊断与 `duplicatePath`：{error}"
    );
    assert!(
        error.contains("01-api.toml"),
        "文案给声明位置（冲突组字典序首个 FQN 的 file:line）：{error}"
    );
    assert_eq!(writer.call_count(), 0, "端口零回传（渲染未到写盘一步）");
    assert_eq!(
        before,
        snapshot(dir.path()),
        "运行前后盘面字节相等（零写盘）"
    );
    for absent in ["written", "unchanged", "conflicts"] {
        assert!(
            !error.contains(absent),
            "错误面零 `{absent}` 形载荷（不是空数组）：{error}"
        );
    }
}

/// 正向（AC-9 零裁剪）：在模型里已有共根元素的前提下 upsert 造成跨元素同根 ⇒ 响应
/// `warnings[]` 出现第六种 `kind`（`duplicatePath`）、`severity == "warn"`（工具面零裁剪
/// 零重定档）。
#[tokio::test]

async fn archi_element跨元素同根出第六种warning() {
    let dir = tempdir("element-duplicate-root");
    write_model(
        dir.path(),
        "01-core.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\npath = [\"./src/auth/\"]\n\n",
            "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
        ),
    );
    let context = with_protect(dir.path());
    let payload = element_write(
        &context,
        json!({ "action": "upsert", "element": "App.Billing", "path": ["./src/auth/"] }),
    )
    .await;

    let warnings = payload["warnings"].as_array().expect("warnings 为数组");
    let ambiguous: Vec<&Value> = warnings
        .iter()
        .filter(|warning| warning.get("kind").and_then(Value::as_str) == Some("duplicatePath"))
        .collect();
    assert_eq!(ambiguous.len(), 1, "恰一条 duplicatePath：{warnings:?}");
    assert_eq!(
        ambiguous[0]["severity"],
        json!("warn"),
        "写面只提示不阻断（工具面零重定档）：{:?}",
        ambiguous[0]
    );
    let message = ambiguous[0]["message"].as_str().expect("message 为字符串");
    assert!(message.contains("App.Auth"), "点名对端 FQN：{message}");
    assert!(message.contains("App.Billing"), "点名本元素 FQN：{message}");
    assert!(message.contains("src/auth"), "给出归一根：{message}");
    assert_eq!(
        payload["changed"],
        json!(["path"]),
        "只 `path` 一项变化（其余判据不触发）"
    );
}

/// 异常（AC-9 两种边界）：①对端 `path` 是非法形态（`/abs` / `..`）⇒ 零 `duplicatePath`，
/// 既有判据照常；②写闸拒收（必填字段缺失）⇒ 工具 `Err` 且模型字节零变化（写没发生 ⇒ 无
/// 第 6 条可报）。
#[tokio::test]

async fn archi_element非法形态与写闸拒收() {
    for (tag, illegal) in [("abs", "/abs"), ("dotdot", "..")] {
        let dir = tempdir(&format!("element-illegal-{tag}"));
        write_model(
            dir.path(),
            "01-core.toml",
            &format!(
                "[element.\"App\"]\nkind = \"package\"\n\n\
                 [element.\"App.Auth\"]\nkind = \"composite\"\npath = [\"{illegal}\"]\n\n\
                 [element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n"
            ),
        );
        let context = with_protect(dir.path());
        let payload = element_write(
            &context,
            json!({ "action": "upsert", "element": "App.Billing", "path": ["./src/auth/"] }),
        )
        .await;
        let warnings = payload["warnings"].as_array().expect("warnings 为数组");
        assert!(
            !warnings.iter().any(
                |warning| warning.get("kind").and_then(Value::as_str) == Some("duplicatePath")
            ),
            "对端非法形态 {illegal:?} ⇒ 零 duplicatePath：{warnings:?}"
        );
    }

    let dir = tempdir("element-write-gate");
    write_model(
        dir.path(),
        "01-core.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\npath = [\"./src/auth/\"]\n",
        ),
    );
    let model_file = core_model_path(dir.path());
    let before = fs::read(&model_file).expect("读模型失败");
    let context = with_protect(dir.path());
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({ "action": "upsert", "element": "App.New" }),
        )
        .await
        .expect_err("新建缺 `kind` ⇒ 写闸拒收");
    assert!(!error.is_empty(), "错误串非空：{error}");
    assert_eq!(
        fs::read(&model_file).expect("读模型失败"),
        before,
        "写没发生 ⇒ 模型字节零变化（无第 6 条可报）"
    );
}

// ===========================================================================
// 本变更：两处参数面的 `types`（三态 / E1 上限 / 幂等重放）与草稿载体
// ===========================================================================

/// 正向 / 边界：`archi_relation` 的 `types` 三态——给值设值（原文序）、省略不动、
/// `[]` 与 `null` 同义清键（磁盘零 `types` 行，MUST NOT 渲染空数组）。
#[tokio::test]

async fn 关系写types三态与省略不动() {
    let dir = healthy("relation-types-three-state");
    let context = with_protect(dir.path());
    let file = core_model_path(dir.path());

    let written = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "types": ["TypeB", "TypeA"],
        }),
    )
    .await;
    assert_eq!(written["changed"], json!(["types"]), "只改 types");
    let text = fs::read_to_string(&file).expect("读模型失败");
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("types = "))
        .unwrap_or_else(|| panic!("`types` 行应在案：\n{text}"))
        .to_owned();
    let first = line.find("\"TypeB\"").expect("首项在案");
    let second = line.find("\"TypeA\"").expect("次项在案");
    assert!(first < second, "原文序落盘（零归一）：{line}");

    let omitted = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "desc": "认证调用计费",
        }),
    )
    .await;
    assert_eq!(
        omitted["changed"],
        json!([]),
        "省略 types 且 desc 同值 ⇒ changed 空"
    );
    let kept = fs::read_to_string(&file).expect("读模型失败");
    assert!(
        kept.contains("TypeB") && kept.contains("TypeA"),
        "省略 ⇒ 磁盘 types 不变"
    );

    let cleared = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "types": [],
        }),
    )
    .await;
    assert_eq!(cleared["changed"], json!(["types"]), "清键算变化");
    let text = fs::read_to_string(&file).expect("读模型失败");
    assert!(!text.contains("types"), "零 types 行：\n{text}");

    let nulled = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "types": null,
        }),
    )
    .await;
    assert_eq!(nulled["changed"], json!([]), "null 与 [] 同义（已是空态）");
    assert_eq!(
        nulled["hash"], cleared["hash"],
        "两态响应面逐字一致（同文本同哈希）"
    );
}

/// 边界：`changed` 是 `desc` / `apis` / `types` 的完整子集面——只改 `apis` ⇒ `["apis"]`、
/// 三字段同改 ⇒ 恰三项（序 `desc` / `apis` / `types`）、同值重放 ⇒ 空数组。
#[tokio::test]

async fn 关系写changed子集三态() {
    let dir = healthy("relation-changed-subset");
    let context = with_protect(dir.path());

    let only_apis = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "apis": ["Token"],
        }),
    )
    .await;
    assert_eq!(only_apis["changed"], json!(["apis"]), "只改 apis ⇒ 恰一项");

    let all_three = json!({
        "action": "upsert",
        "from": "App.Auth",
        "to": "App.Billing",
        "desc": "新的说明",
        "apis": ["Token", "Session"],
        "types": ["TypeA"],
    });
    let all = execute_json(&context, ARCHI_RELATION_TOOL, all_three.clone()).await;
    assert_eq!(
        all["changed"],
        json!(["desc", "apis", "types"]),
        "三字段同改 ⇒ 恰三项且零越界项"
    );

    let same = execute_json(&context, ARCHI_RELATION_TOOL, all_three).await;
    assert_eq!(same["changed"], json!([]), "同值重放 ⇒ changed 空");
}

/// 正向 + 异常（E1）：`apis` / `types` 条数不设上限（100 项照常落盘）；单项 129 字符 /
/// 元素非字符串各 `Err`，文案点名字段与上限（数字取自 `WRITE_LIMITS`），失败面磁盘零改动。
#[tokio::test]

async fn 关系写依赖清单条数不设上限且单项与类型面仍拒() {
    let dir = healthy("relation-types-limits");
    let context = with_protect(dir.path());
    let apis: Vec<String> = (0..100).map(|index| format!("A{index}")).collect();
    let types: Vec<String> = (0..100).map(|index| format!("T{index}")).collect();
    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "apis": apis,
            "types": types,
        }),
    )
    .await;
    assert_eq!(
        payload["changed"],
        json!(["apis", "types"]),
        "超过旧 32 项上限的清单照常落盘"
    );
    let file = core_model_path(dir.path());
    let after_success = fs::read_to_string(&file).expect("读模型失败");
    assert!(
        after_success.contains("\"A0\"")
            && after_success.contains("\"A99\"")
            && after_success.contains("\"T0\"")
            && after_success.contains("\"T99\""),
        "清单逐项入盘：\n{after_success}"
    );

    let long = "x".repeat(WRITE_LIMITS.relation_api + 1);
    let error = context
        .execute(
            ARCHI_RELATION_TOOL,
            &json!({
                "action": "upsert",
                "from": "App.Auth",
                "to": "App.Billing",
                "types": [long],
            }),
        )
        .await
        .expect_err("单项超长必须 Err");
    assert!(
        error.contains("types[0] 超上限"),
        "单项长度复用 `relation_api`：{error}"
    );
    assert!(
        error.contains(&format!(
            "{} > {}",
            WRITE_LIMITS.relation_api + 1,
            WRITE_LIMITS.relation_api
        )),
        "单一阈值来源：{error}"
    );

    for element in [json!(1), json!({}), json!(null)] {
        let error = context
            .execute(
                ARCHI_RELATION_TOOL,
                &json!({
                    "action": "upsert",
                    "from": "App.Auth",
                    "to": "App.Billing",
                    "types": [element.clone()],
                }),
            )
            .await
            .expect_err("元素非字符串必须 Err");
        assert!(
            error.contains("types[0] 必须是字符串"),
            "类型面违例点名到项（{element}）：{error}"
        );
    }

    assert_eq!(
        fs::read_to_string(&file).expect("读模型失败"),
        after_success,
        "失败面零落盘"
    );
}

/// 正向：内联出边两键并存（`apis` + `types`）——落盘两键同在，四计数记 `updated`；
/// `changed` 面只列元素字段（关系改值经 `relations` 四计数报出，零越界项）。
#[tokio::test]

async fn 内联出边types与apis并存() {
    let dir = healthy("element-inline-types");
    let context = with_protect(dir.path());
    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth",
            "relations": [{ "to": "App.Billing", "apis": ["Token"], "types": ["TypeA"] }],
        }),
    )
    .await;

    let changed: Vec<&str> = payload["changed"]
        .as_array()
        .expect("changed 为数组")
        .iter()
        .map(|field| field.as_str().expect("字段名为串"))
        .collect();
    assert!(
        changed
            .iter()
            .all(|field| !["apis", "types"].contains(field)),
        "`changed` 只列元素字段：{changed:?}"
    );
    assert_eq!(
        payload["relations"],
        json!({ "created": 0, "updated": 1, "deleted": 0, "unchanged": 0 }),
        "既有边改值 ⇒ updated 一条"
    );
    let text = fs::read_to_string(core_model_path(dir.path())).expect("读模型失败");
    assert!(
        text.contains("apis = [\"Token\"]") && text.contains("types = [\"TypeA\"]"),
        "两键并存落盘：\n{text}"
    );
}

/// 异常：内联 `action = delete` 带 `types` ⇒ `Err`，文案含三字段（互斥判据仍在
/// `archi::edit`，工具面零复写）。
#[tokio::test]

async fn 内联删边带types被拒() {
    let dir = healthy("element-inline-types-delete");
    let context = with_protect(dir.path());
    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "App.Auth",
                "relations": [{ "to": "App.Billing", "action": "delete", "types": ["TypeA"] }],
            }),
        )
        .await
        .expect_err("删边带字段必须 Err");
    assert!(
        error.contains("desc / apis / types"),
        "文案互斥扩到三字段：{error}"
    );
}

/// 边界：两处参数面同规——`relations[].types` 与 `archi_relation` 的 `types` 条数均不设
/// 上限（100 项照常落盘），单项长度同限（同阈值串、同一份 `WRITE_LIMITS`）。
#[tokio::test]

async fn 两处types参数面条数不设上限且单项同限() {
    let dir = healthy("relation-types-same-limit");
    let context = with_protect(dir.path());
    let first: Vec<String> = (0..100).map(|index| format!("T{index}")).collect();
    let second: Vec<String> = (100..200).map(|index| format!("T{index}")).collect();

    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "App.Auth",
            "relations": [{ "to": "App.Billing", "types": first }],
        }),
    )
    .await;
    assert_eq!(
        payload["relations"],
        json!({ "created": 0, "updated": 1, "deleted": 0, "unchanged": 0 }),
        "内联面 100 项 types 照常落盘"
    );

    let payload = execute_json(
        &context,
        ARCHI_RELATION_TOOL,
        json!({
            "action": "upsert",
            "from": "App.Auth",
            "to": "App.Billing",
            "types": second,
        }),
    )
    .await;
    assert_eq!(
        payload["changed"],
        json!(["types"]),
        "顶层面 100 项 types 照常落盘"
    );

    let long = "x".repeat(WRITE_LIMITS.relation_api + 1);
    let from_element = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "App.Auth",
                "relations": [{ "to": "App.Billing", "types": [long.clone()] }],
            }),
        )
        .await
        .expect_err("内联单项超长必须 Err");
    assert!(
        from_element.contains("relations[1].types[0] 超上限"),
        "内联面单项点名：{from_element}"
    );
    // 单项长度阈值复用 `relation_api`（与 `apis` 同阈值，零第二份数字）
    let length_threshold = format!(
        "{} > {} 字符",
        WRITE_LIMITS.relation_api + 1,
        WRITE_LIMITS.relation_api
    );
    assert!(
        from_element.contains(&length_threshold),
        "内联面单项同字符阈值串 `{length_threshold}`：{from_element}"
    );

    let from_relation = context
        .execute(
            ARCHI_RELATION_TOOL,
            &json!({
                "action": "upsert",
                "from": "App.Auth",
                "to": "App.Billing",
                "types": [long],
            }),
        )
        .await
        .expect_err("顶层单项超长必须 Err");
    assert!(
        from_relation.contains("types[0] 超上限") && from_relation.contains(&length_threshold),
        "顶层面与内联面同字符阈值串 `{length_threshold}`：{from_relation}"
    );
}

/// 异常：形态越界只由 parser 自证——`types` 含空白与跨清单同名都是「写后重解析」出的
/// `invalidValue`，工具面零形态判据。
#[tokio::test]

async fn 关系写types形态越界由重解析自证() {
    let dir = healthy("relation-types-self-check");
    let context = with_protect(dir.path());
    let file = core_model_path(dir.path());
    let before = fs::read_to_string(&file).expect("读模型失败");

    let error = context
        .execute(
            ARCHI_RELATION_TOOL,
            &json!({
                "action": "upsert",
                "from": "App.Auth",
                "to": "App.Billing",
                "types": ["a b"],
            }),
        )
        .await
        .expect_err("含空白应被写后重解析拒收");
    assert!(
        error.contains("invalidValue"),
        "自证文案列出诊断种类：{error}"
    );

    let error = context
        .execute(
            ARCHI_RELATION_TOOL,
            &json!({
                "action": "upsert",
                "from": "App.Auth",
                "to": "App.Billing",
                "apis": ["Token"],
                "types": ["Token"],
            }),
        )
        .await
        .expect_err("跨清单同名应被写后重解析拒收");
    assert!(
        error.contains("invalidValue"),
        "同类自证（第六拒只在 parser）：{error}"
    );

    assert_eq!(
        fs::read_to_string(&file).expect("读模型失败"),
        before,
        "自证失败零落盘"
    );
}

/// 边界：`types` 连写两次即幂等——第二轮 `changed` 空、`created` false、
/// `reordered` 零值形态、盘上字节与首轮逐字节相等。
#[tokio::test]

async fn 关系写types连写两次即幂等() {
    let dir = healthy("relation-types-idempotent");
    let context = with_protect(dir.path());
    let file = core_model_path(dir.path());
    let input = json!({
        "action": "upsert",
        "from": "App.Auth",
        "to": "App.Billing",
        "types": ["TypeA"],
    });

    let first = execute_json(&context, ARCHI_RELATION_TOOL, input.clone()).await;
    assert_eq!(first["changed"], json!(["types"]), "首轮改值");
    assert_eq!(first["created"], json!(false), "既有边不是新建");
    let after_first = fs::read_to_string(&file).expect("读模型失败");

    let second = execute_json(&context, ARCHI_RELATION_TOOL, input).await;
    assert_eq!(second["changed"], json!([]), "重放 ⇒ changed 空");
    assert_eq!(second["created"], json!(false), "重放仍非新建");
    assert_eq!(
        second["reordered"],
        json!({ "moved": 0, "blocks": [] }),
        "重放零搬迁"
    );
    assert_eq!(second["hash"], first["hash"], "同文本同哈希");
    assert_eq!(
        fs::read_to_string(&file).expect("读模型失败"),
        after_first,
        "重放零字节变化"
    );
}

// ---------------------------------------------------------------------------
// 本批新增面：`archi_detail` 的纯 FQN 边界 / `archi_resolve` / `archi_trace` /
// `archi_check` 的范围与退役键 / `archi_contract` 的两动作面
// ---------------------------------------------------------------------------

const RESOLVE_TOOL: &str = crate::sdk::tools::ARCHI_RESOLVE_TOOL;
const TRACE_TOOL: &str = crate::sdk::tools::ARCHI_TRACE_TOOL;
const CHECK_TOOL: &str = crate::sdk::tools::ARCHI_CHECK_TOOL;

/// 异常：`element` 空白（`""` / `"   "`）与三组坐标键（`file` / `files` / `dirs`）一律
/// `Err` —— 文案同时指路 `archi_resolve`（坐标）与 `archi_search`（发现），三例零写盘。
#[tokio::test]

async fn archi_detail空白与坐标键一律拒() {
    let dir = healthy("detail-pure-fqn");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let before = snapshot(dir.path());

    for input in [
        json!({}),
        json!({ "element": "" }),
        json!({ "element": "   " }),
    ] {
        let error = context
            .execute(ARCHI_DETAIL_TOOL, &input.clone())
            .await
            .expect_err("element 空白 / 缺席即 Err");
        assert!(
            error.contains("archi_resolve") && error.contains("archi_search"),
            "文案同时指路坐标与发现（{input}）：{error}"
        );
    }

    for (input, key) in [
        (
            json!({ "element": "App", "file": "src/auth/lib.rs" }),
            "file",
        ),
        (json!({ "files": ["src/auth/lib.rs"] }), "files"),
        (json!({ "dirs": ["src/auth"] }), "dirs"),
    ] {
        let error = context
            .execute(ARCHI_DETAIL_TOOL, &input.clone())
            .await
            .expect_err("词汇外键必须显式点名拒绝");
        assert!(error.contains(key), "文案点名非法键 {key}：{error}");
        assert!(
            error.contains("archi_resolve"),
            "文案指路 archi_resolve：{error}"
        );
    }
    assert_eq!(snapshot(dir.path()), before, "三例零写盘、零副作用");
}

/// 边界：同一 `element` 下 `archi_detail` 输出 == `dto::module_detail` 投影（执行体
/// 零拼装、零二次投影——同一份 `Value` 逐键相等）。
#[tokio::test]

async fn archi_detail与dto投影单点等价() {
    let dir = healthy("detail-dto-equiv");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;
    let expected = serde_json::to_value(
        archi::dto::module_detail(dir.path(), "App.Auth").expect("投影应成功"),
    )
    .expect("序列化应成功");
    assert_eq!(payload, expected, "同一份投影逐键相等（零二次投影）");
}

/// 正向：`archi_resolve` 把入参原样喂给 `archi::resolve` 并透传响应（键集与 core
/// `ResolveReport` 同构、零改写零重排）。
#[tokio::test]

async fn archi_resolve透传入参与校验() {
    let dir = healthy("resolve-payload");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let root = dir.path().to_string_lossy().into_owned();
    let payload = execute_json(
        &context,
        RESOLVE_TOOL,
        json!({ "files": ["src/auth/README.md"] }),
    )
    .await;
    let expected = serde_json::to_value(
        archi::resolve(
            &root,
            archi::ResolveInput {
                files: vec!["src/auth/README.md".to_owned()],
                dirs: Vec::new(),
                elements: Vec::new(),
                include_files: false,
            },
        )
        .expect("core 切片应成功"),
    )
    .expect("序列化应成功");
    assert_eq!(payload, expected, "透传 core 响应（零改写零重排）");
    assert_eq!(payload["matches"][0]["element"], "App.Auth", "归属读数在案");

    let error = context
        .execute(RESOLVE_TOOL, &json!({}))
        .await
        .expect_err("三键全缺即 Err");
    assert!(error.contains("至少给一个"), "文案点名至少一键：{error}");

    let error = context
        .execute(RESOLVE_TOOL, &json!({ "file": "src/auth/lib.rs" }))
        .await
        .expect_err("词汇外键即 Err");
    assert!(
        error.contains("file") && error.contains("files") && error.contains("includeFiles"),
        "文案点名非法键与合法键集：{error}"
    );

    let error = context
        .execute(
            RESOLVE_TOOL,
            &json!({ "files": ["src/auth/lib.rs"], "includeFiles": "yes" }),
        )
        .await
        .expect_err("includeFiles 非 bool 即 Err");
    assert!(
        error.contains("includeFiles"),
        "文案点名 includeFiles：{error}"
    );

    // 形态闸透传：仓库外形态的 files 由 core 拒（本层不静默改写、不吞成空切片）
    let error = context
        .execute(RESOLVE_TOOL, &json!({ "files": ["../outside/lib.rs"] }))
        .await
        .expect_err("非 repo 相对路径透传 core 的 Err");
    assert!(
        error.contains("repo 相对"),
        "文案透传 core 的形态闸：{error}"
    );
}

/// 边界（C1 / Q-16 ①）：`elements` 超 100 **不在执行体判 Err** —— core 截断后原样透传
/// （`coverage.truncated = true`）；`includeFiles = true` 时 `elements[].files` 非 null。
#[tokio::test]

async fn archi_resolve上限走截断而非err() {
    let dir = tempdir("resolve-caps");
    let mut model = String::new();
    for index in 0..101 {
        model.push_str(&format!(
            "[element.\"E{index:03}\"]
kind = \"module\"

"
        ));
    }
    write_model(dir.path(), "01-many.toml", &model);
    let context = ArchiContext::new(dir.path().to_path_buf());
    let elements: Vec<String> = (0..101).map(|index| format!("E{index:03}")).collect();
    let payload = execute_json(
        &context,
        RESOLVE_TOOL,
        json!({ "elements": elements, "includeFiles": true }),
    )
    .await;

    assert_eq!(
        payload["coverage"]["truncated"],
        json!(true),
        "超限走 coverage.truncated（不是 Err）"
    );
    assert_eq!(
        payload["elements"].as_array().map(Vec::len),
        Some(100),
        "出线元素截断至上限"
    );
    assert!(
        payload["elements"][0]["files"].is_array(),
        "includeFiles = true ⇒ elements[].files 非 null"
    );
    assert!(
        payload["region"].is_object(),
        "响应仍是合法 JSON（零半截结果）"
    );
}

/// 正向：`archi_trace` 四臂逐格分派到四个 `archi::trace_*`，响应以 `action` 打标，四臂
/// 键集各自完整（`expand` 有 `frontier`、`edge` 有 `declared`）。
#[tokio::test]

async fn archi_trace四臂各自键集完整() {
    let dir = drift_dir("trace-arms", 0);
    let context = ArchiContext::new(dir.path().to_path_buf());

    let expand = execute_json(
        &context,
        TRACE_TOOL,
        json!({ "action": "expand", "element": "App.Auth", "direction": "in", "depth": 2 }),
    )
    .await;
    assert_eq!(expand["action"], "expand", "响应以 action 打标");
    assert!(expand["nodes"].is_array() && expand["frontier"].is_array());
    assert!(expand["counts"]["frontier"].is_i64(), "expand 臂带 counts");

    let path = execute_json(
        &context,
        TRACE_TOOL,
        json!({ "action": "path", "from": "App", "to": "App.Auth", "direction": "out" }),
    )
    .await;
    assert_eq!(path["action"], "path");
    assert!(path["found"].is_boolean(), "path 臂带 found（缺席是事实）");

    let subtree = execute_json(
        &context,
        TRACE_TOOL,
        json!({ "action": "subtree", "element": "App" }),
    )
    .await;
    assert_eq!(subtree["action"], "subtree");
    assert!(
        subtree["counts"]["internal"].is_i64(),
        "subtree 臂带三类计数"
    );

    let edge = execute_json(
        &context,
        TRACE_TOOL,
        json!({ "action": "edge", "from": "App", "to": "App.Auth" }),
    )
    .await;
    assert_eq!(edge["action"], "edge");
    assert!(
        edge.as_object()
            .is_some_and(|object| object.contains_key("declared")),
        "edge 臂必带 declared 键（可 null）"
    );
}

/// 异常：`action` 词汇外、各动作必填缺失、`depth` 越界一律 `Err`（不按缺省静默执行）。
#[tokio::test]

async fn archi_trace参数校验逐项拒() {
    let dir = drift_dir("trace-args", 0);
    let context = ArchiContext::new(dir.path().to_path_buf());

    let error = context
        .execute(TRACE_TOOL, &json!({ "action": "nope" }))
        .await
        .expect_err("词汇外 action 即 Err");
    for needle in ["expand", "path", "subtree", "edge"] {
        assert!(error.contains(needle), "文案点名四值 {needle}：{error}");
    }

    for input in [
        json!({ "action": "expand" }),
        json!({ "action": "subtree" }),
        json!({ "action": "path", "to": "App.Auth" }),
        json!({ "action": "path", "from": "App" }),
        json!({ "action": "edge", "from": "App" }),
    ] {
        let error = context
            .execute(TRACE_TOOL, &input.clone())
            .await
            .expect_err("各动作必填缺失即 Err");
        assert!(!error.is_empty(), "Err 文案非空（{input}）");
    }

    for depth in [json!(0), json!(4)] {
        let error = context
            .execute(
                TRACE_TOOL,
                &json!({ "action": "expand", "element": "App", "depth": depth }),
            )
            .await
            .expect_err("depth 越界即 Err");
        assert!(error.contains("depth"), "文案点名 depth：{error}");
    }
}

/// 异常（`PathRequest` 的 `direction` 只收 `in` / `out`）：`action = "path"` 给
/// `direction = "both"` ⇒ 执行体 `Err` 并点名只收 `in` / `out`（MUST NOT 静默按出向执行）；
/// 同动作的 `in` / `out` 两值照常取链。
#[tokio::test]

async fn archi_trace_path方向只收in与out() {
    let dir = drift_dir("trace-path-direction", 0);
    let context = ArchiContext::new(dir.path().to_path_buf());

    let error = context
        .execute(
            TRACE_TOOL,
            &json!({
                "action": "path",
                "from": "App",
                "to": "App.Auth",
                "direction": "both"
            }),
        )
        .await
        .expect_err("path 动作的 direction 不收 both");
    assert!(
        error.contains("in") && error.contains("out"),
        "文案点名合法值 in / out：{error}"
    );

    for direction in ["in", "out"] {
        let payload = execute_json(
            &context,
            TRACE_TOOL,
            json!({
                "action": "path",
                "from": "App",
                "to": "App.Auth",
                "direction": direction
            }),
        )
        .await;
        assert_eq!(payload["action"], "path", "两合法值照常分派到 path 臂");
        assert!(
            payload["found"].is_boolean(),
            "path 臂带 found（缺席是事实）：{direction}"
        );
    }
}

/// 边界：同一入参连续两次调用逐字节相等（执行体零重排、零缓存）。
#[tokio::test]

async fn archi_trace同入参两次逐字节相等() {
    let dir = drift_dir("trace-repeat", 1);
    let context = ArchiContext::new(dir.path().to_path_buf());
    let input =
        json!({ "action": "expand", "element": "App.Auth", "direction": "both", "depth": 3 });
    let first = context
        .execute(TRACE_TOOL, &input)
        .await
        .expect("首轮应成功");
    let second = context
        .execute(TRACE_TOOL, &input)
        .await
        .expect("第二轮应成功");
    assert_eq!(first, second, "同入参两次逐字节相等");
}

/// 正向（AC-5 / AC-6）：零参键集齐备且零计数键；`elements` 范围只减不增而 `passed` /
/// `status` 与零参逐例相等（判定恒按全量）；同一轮内两次零参调用逐字节相等。
#[tokio::test]

async fn archi_check范围过滤与重复调用() {
    let dir = drift_dir("check-scope", 2);
    let context = ArchiContext::new(dir.path().to_path_buf());
    let full = execute_json(&context, CHECK_TOOL, json!({})).await;

    let mut expected_keys = vec![
        "passed",
        "status",
        "errors",
        "apiErrors",
        "warnings",
        "apiWarnings",
        "modelWarnings",
        "structuralErrors",
        "suppressed",
        "truncated",
        "artifacts",
    ];
    expected_keys.sort_unstable();
    let mut keys: Vec<&str> = full
        .as_object()
        .expect("响应是对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, expected_keys, "零参键集恰十一项");
    for retired in ["counts", "model", "modelHash", "durationMs"] {
        assert!(
            full.as_object()
                .is_some_and(|object| !object.contains_key(retired)),
            "零计数键：{retired}"
        );
    }

    let scoped = execute_json(&context, CHECK_TOOL, json!({ "elements": ["App.Auth"] })).await;
    assert_eq!(scoped["passed"], full["passed"], "passed 恒按全量");
    assert_eq!(scoped["status"], full["status"], "status 恒按全量");
    let full_warnings = full["warnings"].as_array().map(Vec::len).unwrap_or(0);
    let scoped_warnings = scoped["warnings"].as_array().map(Vec::len).unwrap_or(0);
    assert!(
        scoped_warnings <= full_warnings,
        "范围只减不增（{scoped_warnings} ≤ {full_warnings}）"
    );

    let first = context
        .execute(CHECK_TOOL, &json!({}))
        .await
        .expect("零参应成功");
    let second = context
        .execute(CHECK_TOOL, &json!({}))
        .await
        .expect("零参应成功");
    assert_eq!(first, second, "零时间量、零跨调用缓存");
}

/// 异常：退役键（`scope` / `mode` / `root`）各 `Err` 并点名合法键 `elements` / `files`
/// ——MUST NOT 静默忽略、MUST NOT 按缺省执行。
#[tokio::test]

async fn archi_check退役键显式拒() {
    let dir = drift_dir("check-retired", 0);
    let context = ArchiContext::new(dir.path().to_path_buf());
    for (input, key) in [
        (json!({ "scope": "summary" }), "scope"),
        (json!({ "mode": "full" }), "mode"),
        (json!({ "root": "/tmp/elsewhere" }), "root"),
    ] {
        let error = context
            .execute(CHECK_TOOL, &input.clone())
            .await
            .expect_err("退役键即 Err");
        assert!(error.contains(key), "文案点名退役键 {key}：{error}");
        assert!(
            error.contains("elements") && error.contains("files"),
            "文案点名合法键 elements / files：{error}"
        );
    }
}

/// 异常（C8 / C9 / Q-16 ②③）：`archi::api::artifact_check` 失败 ⇒ 本工具 `Err` 透传诊断
/// （MUST NOT `.ok()` 吞成空三列）；`check_problems` 的 `artifacts` 形参非 `Option`。
#[tokio::test]

async fn archi_check生成物比对失败即err() {
    let dir = generate_root("check-artifacts-err");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Api/Subject.schema.json",
        "{ not a json",
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let error = context
        .execute(CHECK_TOOL, &json!({}))
        .await
        .expect_err("坏接口定义 ⇒ 工具 Err（不 fail-open）");
    assert!(!error.is_empty(), "Err 文案非空：{error}");

    let source = include_str!("archi_drift_view.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        code.iter()
            .any(|line| line.contains("artifacts: &archi::ArchiApiCheck")),
        "`check_problems` 的 artifacts 形参非 Option（本层不做 fail-open）"
    );
    assert!(
        !code
            .iter()
            .any(|line| line.contains("Option<&archi::ArchiApiCheck>")),
        "零可空形参"
    );
}

/// 正向（AC-8 起草支）：`action = "bootstrap"` 出 `{ schema, doc }` 两段——`schema` 含
/// `$id` / `title` / `properties` / `$defs`，`doc` 只有 H1 + 一句指引；调用前后架构域
/// 字节逐字不变（零写盘）。
#[tokio::test]

async fn archi_contract起草双草稿零写盘() {
    let dir = generate_root("contract-bootstrap");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let before = snapshot(dir.path());
    let payload = execute_json(
        &context,
        GENERATE_TOOL,
        json!({ "action": "bootstrap", "element": "App.Api.Subject" }),
    )
    .await;

    let mut keys: Vec<&str> = payload
        .as_object()
        .expect("响应是对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["doc", "schema"], "双草稿两段");
    let schema = payload["schema"].as_str().expect("schema 是字符串");
    for needle in ["\"$id\"", "\"title\"", "\"properties\"", "\"$defs\""] {
        assert!(schema.contains(needle), "草稿含 {needle}");
    }
    let doc = payload["doc"].as_str().expect("doc 是字符串");
    assert!(doc.starts_with("# App.Api.Subject"), "doc 首行是 H1");
    assert!(!doc.contains("##"), "doc 只有 H1 + 一句指引（零段模板）");
    assert_eq!(snapshot(dir.path()), before, "起草零写盘");
}

/// 异常：`action` 词汇外 / `generate` 带 `element` / `bootstrap` 缺 `element` 三例各 `Err`
/// 且零写盘。
#[tokio::test]

async fn archi_contract动作与互斥() {
    let dir = generate_root("contract-actions");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let before = snapshot(dir.path());

    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "check" }))
        .await
        .expect_err("词汇外 action 即 Err");
    assert!(
        error.contains("bootstrap") && error.contains("generate"),
        "文案点名两动作：{error}"
    );
    assert!(
        error.contains("archi_check"),
        "文案指路 archi_check：{error}"
    );

    let error = context
        .execute(
            GENERATE_TOOL,
            &json!({ "action": "generate", "element": "App.Api.Subject" }),
        )
        .await
        .expect_err("generate 不接受 element");
    assert!(error.contains("互斥"), "文案点名两动作互斥：{error}");

    let error = context
        .execute(GENERATE_TOOL, &json!({ "action": "bootstrap" }))
        .await
        .expect_err("bootstrap 缺 element 即 Err");
    assert!(error.contains("element"), "文案点名必填：{error}");

    assert_eq!(snapshot(dir.path()), before, "三例零写盘");
}

/// 边界（政策位退役）：`ArchiContext` 零 `generate` 字段与 `with_generate` 构造器
/// （**代码面**自证）、响应零 `remedy` 键、五个旧符号零命中。
#[test]
fn archi_contract政策位退役() {
    let tool_source = include_str!("archi_tool.rs");
    let runner_source = include_str!("runner.rs");
    for source in [tool_source, runner_source] {
        let code: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        assert!(
            !code.iter().any(|line| line.contains("with_generate")),
            "`with_generate` 零命中（生成开关退役）"
        );
    }
    let mut retired_symbols: Vec<String> = [
        "scaffold_draft",
        "scaffold_payload",
        "api_payload",
        "link_payload",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    retired_symbols.push(["SCAFFOLD", "_TEMPLATE"].concat());
    for retired in retired_symbols {
        assert!(!tool_source.contains(&retired), "旧符号 {retired} 零命中");
    }
    assert!(!tool_source.contains("\"remedy\""), "响应零 remedy 政策位");
}

/// 异常：坏模型 / 配置非法各 `Err` 并携具体条目（`file:line` / 第 N 条），MUST NOT 返回
/// 部分结果、MUST NOT panic。
#[tokio::test]

async fn archi_check坏输入面透传诊断() {
    let bad = tempdir("check-bad-model");
    write_model(
        bad.path(),
        "01.toml",
        concat!(
            "[element.\"App]
",
            "kind = \"package\"
"
        ),
    );
    let context = ArchiContext::new(bad.path().to_path_buf());
    let error = context
        .execute(CHECK_TOOL, &json!({}))
        .await
        .expect_err("坏模型即 Err");
    assert!(error.contains("01.toml"), "Err 携声明位置：{error}");

    let bad_config = drift_dir("check-bad-config", 0);
    write_file(
        bad_config.path(),
        ".dev-team/architecture/config.json",
        "{\"ignore\": [{\"from\": \"App.Auth\", \"reason\": \"夹具\"}]}",
    );
    let context = ArchiContext::new(bad_config.path().to_path_buf());
    let error = context
        .execute(CHECK_TOOL, &json!({}))
        .await
        .expect_err("配置非法即 Err");
    assert!(
        error.contains("ignore") && error.contains("第 1 条"),
        "Err 携具体条目：{error}"
    );
}

// ===========================================================================
// 批一 · 冷启动矩阵（模型声明目录缺席按 `create` 分叉）
// ===========================================================================

/// 正向（AC-3 / DD1 / DD2）：bare 根（无 `.dev-team`）+ 单段 FQN + 显式 `file` +
/// `create = true` ⇒ 写盘消费面建出模型声明目录并落首个元素；盘上首行表头 + `[element.*]`
/// + `kind`；响应 `created = true` / `changed` 含 `kind` / `hash` 与盘面哈希同值 /
/// 三通道计数 `1 元素 / 0 关系`；`warnings` 不阻断（含 `docMissing` 与 `noPath`）。
#[tokio::test]
async fn 冷启动目录缺席create为真建目录并落盘() {
    let dir = tempdir("cold-start-ok");
    let context = with_protect(dir.path());
    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "Backend",
            "kind": "package",
            "file": "01-backend.toml",
            "create": true,
        }),
    )
    .await;

    let model_dir = foundation::layout::archi_graph_model_dir(dir.path());
    assert!(model_dir.is_dir(), "模型声明目录被写盘消费面建出");
    let file = model_dir.join("01-backend.toml");
    assert!(file.is_file(), "首个元素落在显式 file");
    let content = fs::read_to_string(&file).expect("读落盘文件失败");
    assert_eq!(
        content.lines().next(),
        Some("# 01-backend（1 元素 / 0 关系）"),
        "首行表头（stem + 写后计数）：{content}"
    );
    assert!(
        (content.contains("[element.Backend]") || content.contains("[element.\"Backend\"]"))
            && content.contains("kind = \"package\""),
        "元素表与 kind 在盘上文本内：{content}"
    );

    assert_eq!(payload["element"], json!("Backend"), "元素回显");
    assert_eq!(payload["created"], json!(true), "冷启动首个元素是新建");
    assert_eq!(
        payload["changed"],
        json!(["kind"]),
        "changed 覆盖给予的字段"
    );
    let hash = payload["hash"].as_str().expect("hash 为串");
    assert!(hash.starts_with("sha256:"), "hash 形态：{hash}");
    assert_eq!(
        hash,
        archi::drift::file_hash(&file),
        "响应 hash 与盘面 file_hash 同值"
    );

    let kinds: Vec<&str> = payload["warnings"]
        .as_array()
        .expect("warnings 恒为数组（不阻断）")
        .iter()
        .map(|warning| warning["kind"].as_str().expect("kind 为串"))
        .collect();
    assert!(
        kinds.contains(&"docMissing"),
        "新建元素报 docMissing：{kinds:?}"
    );
    assert!(
        kinds.contains(&"noPath"),
        "package 空 path 报 noPath：{kinds:?}"
    );

    assert_eq!(
        payload["counts"],
        json!({ "elements": 1, "relations": 0 }),
        "本文件计数"
    );
    assert_eq!(
        payload["model"],
        json!({ "elements": 1, "relations": 0 }),
        "全模型计数"
    );
}

/// 异常（AC-3 / delta 场景「模型声明目录缺席按 create 分叉」拒半）：bare 根上 `create`
/// 省略（缺省 `false`）与显式 `false` 两形态 ⇒ 一律 `Err`：文案含「不存在」并指路
/// `create = true`；目录未被建出，全量快照与调用前逐字节一致。
#[tokio::test]
async fn 冷启动create缺席或为假仍拒且零落盘() {
    for (label, payload) in [
        (
            "省略 create",
            json!({
                "action": "upsert",
                "element": "Backend",
                "kind": "package",
                "file": "01-backend.toml",
            }),
        ),
        (
            "create = false",
            json!({
                "action": "upsert",
                "element": "Backend",
                "kind": "package",
                "file": "01-backend.toml",
                "create": false,
            }),
        ),
    ] {
        let dir = tempdir("cold-start-no-create");
        let context = with_protect(dir.path());
        let before = snapshot(dir.path());

        let error = context
            .execute(ARCHI_ELEMENT_TOOL, &payload)
            .await
            .expect_err("模型声明目录缺席且无 create 必须拒");
        assert!(
            error.contains("不存在") && error.contains("create = true"),
            "{label}：Err 点名目录缺席并指路 create = true：{error}"
        );
        assert!(
            !foundation::layout::archi_graph_model_dir(dir.path()).exists(),
            "{label}：拒时目录未被建出"
        );
        assert_eq!(snapshot(dir.path()), before, "{label}：零落盘");
    }
}

/// 异常（AC-3）：`create = true` 不放宽既有形态约束——多段 FQN 无父 ⇒ `Err` 含
/// 「祖先须显式声明」；单段 FQN 省略 `file` ⇒ `Err` 含「单段 FQN」与「必须给出 file」；
/// 两例目录均未被建出。
#[tokio::test]
async fn 冷启动形态约束不变多段无父与单段缺file() {
    let dir = tempdir("cold-start-shape");
    let context = with_protect(dir.path());

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "Backend.Core",
                "kind": "module",
                "file": "01-backend.toml",
                "create": true,
            }),
        )
        .await
        .expect_err("多段 FQN 无父 ⇒ ParentMissing（不先报目录缺席）");
    assert!(
        error.contains("祖先须显式声明"),
        "Err 点名父元素前置：{error}"
    );

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "Backend",
                "kind": "package",
                "create": true,
            }),
        )
        .await
        .expect_err("单段 FQN 省略 file ⇒ TargetInvalid");
    assert!(
        error.contains("单段 FQN") && error.contains("必须给出 file"),
        "Err 逐字点名需给 file：{error}"
    );

    assert!(
        !foundation::layout::archi_graph_model_dir(dir.path()).exists(),
        "两例均零落盘（目录未被建出）"
    );
}

/// 回归（AC-3）：模型声明目录在盘但为空（零 `*.toml`）⇒ 单段 FQN + `file` +
/// `create = true` 照常 `Ok`、`created = true`、文件落盘；`warnings` 不拦截。
#[tokio::test]
async fn 冷启动空模型目录照常Ok() {
    let dir = tempdir("cold-start-empty-dir");
    let model_dir = foundation::layout::archi_graph_model_dir(dir.path());
    fs::create_dir_all(&model_dir).expect("预建空的模型声明目录");
    let context = with_protect(dir.path());

    let payload = element_write(
        &context,
        json!({
            "action": "upsert",
            "element": "Backend",
            "kind": "package",
            "file": "01-backend.toml",
            "create": true,
        }),
    )
    .await;
    assert_eq!(
        payload["created"],
        json!(true),
        "空模型目录上的首个元素是新建"
    );
    assert!(
        model_dir.join("01-backend.toml").is_file(),
        "文件落盘（文件缺席且给了 create ⇒ 新建落点 Ok）"
    );
    assert!(
        payload["warnings"].is_array(),
        "warnings 恒在场且不拦截写入"
    );
}

/// 异常（AC-2 / DD2）：建目录失败点名——模型声明目录位置被**普通文件**占位（跨平台确定的
/// 失败构造）⇒ `Err` 文案为「目录创建失败（路径）：错误」，MUST NOT 退到「写入临时文件
/// 失败」；盘上零临时文件残留。
#[tokio::test]
async fn 建目录失败文案点名且不落为写入临时文件失败() {
    let dir = tempdir("cold-start-mkdir-fail");
    let model_dir = foundation::layout::archi_graph_model_dir(dir.path());
    fs::create_dir_all(model_dir.parent().expect("模型声明目录有父")).expect("建父目录失败");
    fs::write(&model_dir, "占位普通文件").expect("占位落盘失败");
    let context = with_protect(dir.path());
    let before = snapshot(dir.path());

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "Backend",
                "kind": "package",
                "file": "01-backend.toml",
                "create": true,
            }),
        )
        .await
        .expect_err("模型声明目录被普通文件占位 ⇒ create_dir_all 必失败");
    let model_dir_text = model_dir.display().to_string();
    assert!(
        error.contains("目录创建失败（")
            && error.contains(&model_dir_text)
            && error.contains("）："),
        "Err 逐字点名建目录失败与路径：{error}"
    );
    assert!(
        !error.contains("写入临时文件失败"),
        "MUST NOT 退到写入临时文件失败：{error}"
    );
    assert_eq!(snapshot(dir.path()), before, "零临时文件残留");
}

/// 异常（AC-4）：保护闸判定**先于**建目录——目录缺席根 + 用户规则命中
/// `…/graph/model/**` ⇒ `Err` 为既有族拒串（含规则 reason、占位已替换），且目录未被建出。
#[tokio::test]
async fn 保护闸判定先于建目录() {
    let dir = tempdir("cold-start-protect-first");
    write_user_rules(
        dir.path(),
        &[(
            ".dev-team/architecture/graph/model/**",
            "架构模型只经写工具",
        )],
    );
    let context = with_protect(dir.path());
    let before = snapshot(dir.path());

    let error = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &json!({
                "action": "upsert",
                "element": "Backend",
                "kind": "package",
                "file": "01-backend.toml",
                "create": true,
            }),
        )
        .await
        .expect_err("命中用户规则必须拒写");
    assert!(
        error.contains("架构模型只经写工具") && !error.contains("%s") && !error.contains("%t"),
        "既有族拒串且占位已替换：{error}"
    );
    assert!(
        !foundation::layout::archi_graph_model_dir(dir.path()).exists(),
        "保护闸先于建目录 ⇒ 目录未被建出"
    );
    assert_eq!(snapshot(dir.path()), before, "拒写零落盘（零副作用）");
}

/// 修改（AC-6 / DD4）：`mount::lookup(ARCHI_ELEMENT_TOOL)` 的 `file` / `create` 描述末尾/// 各补「；模型声明目录不存在时也自动建出（冷启动首个元素）」，前缀逐字保留；两参数
/// `type`（`string` / `boolean`）与 `file` 的 `maxLength` 零变化。
#[test]
fn archi_element两参数描述补冷启动句() {
    let definition =
        crate::sdk::mount::lookup(ARCHI_ELEMENT_TOOL).expect("`archi_element` 定义在案");
    let properties = definition.parameters["properties"]
        .as_object()
        .expect("properties 为对象");
    let suffix = "；模型声明目录不存在时也自动建出（冷启动首个元素）";

    let file = &properties["file"];
    assert_eq!(
        file["description"],
        json!(format!(
            "新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）{suffix}"
        )),
        "`file` 描述前缀逐字保留 + 末尾补冷启动句"
    );
    assert_eq!(file["type"], json!("string"), "`file` 类型零变化");
    assert_eq!(
        file["maxLength"],
        json!(WRITE_LIMITS.file),
        "`file` 的 maxLength 零变化"
    );

    let create = &properties["create"];
    assert_eq!(
        create["description"],
        json!(format!(
            "新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false{suffix}"
        )),
        "`create` 描述前缀逐字保留 + 末尾补冷启动句"
    );
    assert_eq!(create["type"], json!("boolean"), "`create` 类型零变化");
    assert!(
        create.get("maxLength").is_none(),
        "`create` 仍无 maxLength（布尔位）"
    );
}

/// 异常（AC-2 / DD1 · 源码锚）：`sdk/archi_tool.rs` 的 `create_dir_all` 恰一处，位次固定
/// 在 `commit` 内的 `evaluate_target` 之后、`write_atomic` 之前（拒写零副作用 + 建目录只
/// 到父目录一级）；`sdk/atomic.rs` 零建目录（「父目录缺失即 Err」语义不变）。
#[test]
fn 建目录锚唯一且位于保护闸与写盘之间() {
    let source = include_str!("archi_tool.rs");
    assert_eq!(
        source.matches("create_dir_all").count(),
        1,
        "`sdk/archi_tool.rs` 的 `create_dir_all` 恰一处"
    );
    let commit = source
        .find("fn commit(&self, tool: &str, outcome: &WriteOutcome)")
        .expect("`commit` 在案");
    let body = &source[commit..];
    let guard = body
        .find("evaluate_target")
        .expect("保护闸判定在 `commit` 内");
    let mkdir = body.find("create_dir_all").expect("建目录在 `commit` 内");
    let write = body.find("write_atomic").expect("落盘单点在 `commit` 内");
    assert!(
        guard < mkdir && mkdir < write,
        "位次恒为 保护闸 → 建目录 → 落盘（{guard} / {mkdir} / {write}）"
    );
    assert!(
        source.contains("目录创建失败（{}）：{error}"),
        "建目录失败文案单点在场（DD2）"
    );

    let atomic = include_str!("atomic.rs");
    assert!(
        !atomic.contains("create_dir_all"),
        "`sdk/atomic.rs` 零建目录（父目录缺失即 Err 零改动）"
    );
}

// ---------------------------------------------------------------------------
// `archi_detail` 读面增量：`interface.ops` 扩面与 `reexportedAs`（DD11 / AC-6）
// ---------------------------------------------------------------------------

/// 父链再导出夹具根：`App.Core.Orchestration` 的接口定义里 `properties.ask_validate`
/// 指向子元素 `App.Core.Orchestration.Ask` 的 op `validate`。
fn reexport_root(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-reexport.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core.Orchestration\"]\nkind = \"module\"\npath = [\"src/orchestration/\"]\n\n",
            "[element.\"App.Core.Orchestration.Ask\"]\nkind = \"module\"\npath = [\"src/orchestration/ask/\"]\n",
        ),
    );
    write_file(
        dir.path(),
        "src/orchestration/src/lib.rs",
        "pub fn f() {}\n",
    );
    write_file(
        dir.path(),
        "src/orchestration/ask/src/lib.rs",
        "pub fn g() {}\n",
    );
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Core/Orchestration.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Orchestration.schema.json\",\n",
            "  \"title\": \"App.Core.Orchestration\",\n",
            "  \"$defs\": {},\n",
            "  \"properties\": {\n",
            "    \"ask_validate\": { \"$ref\": \"./Orchestration/Ask.schema.json#/properties/validate\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    // 子元素自身的接口定义也在盘：`present = false` 时 `reexportedAs` 按 DD11 恒空数组，
    // 正例因此必须先让被查询元素的接口文件在盘
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Core/Orchestration/Ask.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Orchestration.Ask.schema.json\",\n",
            "  \"title\": \"App.Core.Orchestration.Ask\",\n",
            "  \"$defs\": { \"AskQuestion\": { \"type\": \"object\", \"properties\": {} } },\n",
            "  \"properties\": {\n",
            "    \"validate\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } },\n",
            "    \"AskQuestion\": { \"$ref\": \"#/$defs/AskQuestion\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    dir
}

/// 子元素接口文件不在盘的夹具根：模型与父元素 schema 在盘，子元素
/// `App.Core.Orchestration.Ask` 的 `.schema.json` 缺席（`present = false` 形态）。
fn reexport_root_without_child_schema(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_model(
        dir.path(),
        "01-reexport.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core.Orchestration\"]\nkind = \"module\"\npath = [\"src/orchestration/\"]\n\n",
            "[element.\"App.Core.Orchestration.Ask\"]\nkind = \"module\"\npath = [\"src/orchestration/ask/\"]\n",
        ),
    );
    write_file(
        dir.path(),
        "src/orchestration/src/lib.rs",
        "pub fn f() {}\n",
    );
    write_file(
        dir.path(),
        "src/orchestration/ask/src/lib.rs",
        "pub fn g() {}\n",
    );
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Core/Orchestration.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Orchestration.schema.json\",\n",
            "  \"title\": \"App.Core.Orchestration\",\n",
            "  \"$defs\": {},\n",
            "  \"properties\": {\n",
            "    \"ask_validate\": { \"$ref\": \"./Orchestration/Ask.schema.json#/properties/validate\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    dir
}

/// 正向（AC-6）：`archi_detail` 响应 `assets.interface.ops` 含 op reexport 键——与
/// `x-function` 键同列；`classes` / `types` / `reexports` / `categories` 逐字不变。
#[tokio::test]
async fn archi_detail的interface_ops含op_reexport键() {
    let dir = assets_root("detail-ops-reexport");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Auth.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Auth.schema.json\",\n",
            "  \"title\": \"App.Auth\",\n",
            "  \"$defs\": { \"Local\": { \"type\": \"object\", \"properties\": {} } },\n",
            "  \"properties\": {\n",
            "    \"parse\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } },\n",
            "    \"ask_validate\": { \"$ref\": \"./Orchestration/Ask.schema.json#/properties/validate\" },\n",
            "    \"Local\": { \"$ref\": \"#/$defs/Local\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;

    let interface = &payload["assets"]["interface"];
    let ops = interface["ops"].as_array().expect("`ops` 为数组");
    let names: Vec<&str> = ops.iter().filter_map(Value::as_str).collect();
    assert!(
        names.contains(&"parse") && names.contains(&"ask_validate"),
        "op reexport 键与 `x-function` 键同列：{names:?}"
    );
    assert_eq!(interface["types"], json!(["Local"]), "`types` 逐字不变");
    assert_eq!(interface["classes"], json!([]), "`classes` 逐字不变");
    assert_eq!(interface["reexports"], json!([]), "`reexports` 逐字不变");
    assert_eq!(
        interface["categories"],
        json!({ "object": 1 }),
        "`categories` 逐字不变：{interface}"
    );
}

/// 正向（AC-6 / DD10）：`assets.interface.reexportedAs` 一跳父链——子元素详情的别名由
/// 祖先 schema 的 op 指针给（`{ name, element, alias }`）。
#[tokio::test]
async fn archi_detail的reexportedAs一跳父链() {
    let dir = reexport_root("detail-reexported");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration.Ask" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([{
            "name": "validate",
            "element": "App.Core.Orchestration",
            "alias": "ask_validate",
        }]),
        "祖先 op 指针一跳别名进 `reexportedAs`：{payload}"
    );
}

/// 边界（AC-6）：`reexportedAs` 空数组三形态——祖先自身无再导出 ⇒ `[]`；父 schema 缺席
/// ⇒ `[]`（零报错）；`interface.present = false` ⇒ `[]`（字段不省略、不出 `null`）。
#[tokio::test]
async fn archi_detail的reexportedAs空数组三形态() {
    // ① 祖先自身无祖先再导出
    let dir = reexport_root("detail-reexported-empty");
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([]),
        "无祖先再导出 ⇒ 空数组"
    );

    // ② 父 schema 缺席（子元素在盘、父 schema 无文件）
    let absent = tempdir("detail-reexported-absent-parent");
    write_model(
        absent.path(),
        "01-reexport.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core.Orchestration\"]\nkind = \"module\"\npath = [\"src/orchestration/\"]\n\n",
            "[element.\"App.Core.Orchestration.Ask\"]\nkind = \"module\"\npath = [\"src/orchestration/ask/\"]\n",
        ),
    );
    write_file(
        absent.path(),
        "src/orchestration/src/lib.rs",
        "pub fn f() {}\n",
    );
    write_file(
        absent.path(),
        "src/orchestration/ask/src/lib.rs",
        "pub fn g() {}\n",
    );
    let context = ArchiContext::new(absent.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration.Ask" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([]),
        "父 schema 缺席 ⇒ 空数组（零报错）"
    );

    // ③ `interface.present = false`（本元素接口文件不在盘）
    let no_schema = reexport_root_without_child_schema("detail-reexported-no-schema");
    let context = ArchiContext::new(no_schema.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration.Ask" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["present"],
        json!(false),
        "子元素接口不在盘"
    );
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([]),
        "`present = false` ⇒ 空数组（字段不省略、不出 `null`）"
    );
}

/// 边界（AC-6 / DD10）：`$defs` 类型透传与 op 指针同表命中；同 crate 非祖先兄弟再导出
/// 零命中（父链外，已知边界）。
#[tokio::test]
async fn archi_detail的reexportedAs含defs透传且兄弟零命中() {
    let dir = reexport_root("detail-reexported-defs");
    write_file(
        dir.path(),
        ".dev-team/architecture/models/App/Core/Orchestration.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Orchestration.schema.json\",\n",
            "  \"title\": \"App.Core.Orchestration\",\n",
            "  \"$defs\": {\n",
            "    \"Y\": { \"$ref\": \"./Orchestration/Ask.schema.json#/$defs/Y\" }\n",
            "  },\n",
            "  \"properties\": {\n",
            "    \"Y\": { \"$ref\": \"#/$defs/Y\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration.Ask" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([{
            "name": "Y",
            "element": "App.Core.Orchestration",
            "alias": "Y",
        }]),
        "`$defs` 纯透传条目与 op 指针同表命中：{payload}"
    );

    // 兄弟再导出：父链外（非祖先）⇒ 零命中
    let sibling = tempdir("detail-reexported-sibling");
    write_model(
        sibling.path(),
        "01-reexport.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core\"]\nkind = \"package\"\n\n",
            "[element.\"App.Core.Orchestration\"]\nkind = \"module\"\npath = [\"src/orchestration/\"]\n\n",
            "[element.\"App.Core.Orchestration.Ask\"]\nkind = \"module\"\npath = [\"src/orchestration/ask/\"]\n\n",
            "[element.\"App.Core.Sibling\"]\nkind = \"module\"\npath = [\"src/sibling/\"]\n",
        ),
    );
    write_file(
        sibling.path(),
        "src/orchestration/src/lib.rs",
        "pub fn f() {}\n",
    );
    write_file(
        sibling.path(),
        "src/orchestration/ask/src/lib.rs",
        "pub fn g() {}\n",
    );
    write_file(sibling.path(), "src/sibling/src/lib.rs", "pub fn h() {}\n");
    write_file(
        sibling.path(),
        ".dev-team/architecture/models/App/Core/Orchestration/Ask.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Orchestration.Ask.schema.json\",\n",
            "  \"title\": \"App.Core.Orchestration.Ask\",\n",
            "  \"$defs\": {},\n",
            "  \"properties\": {\n",
            "    \"validate\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } }\n",
            "  }\n",
            "}\n",
        ),
    );
    write_file(
        sibling.path(),
        ".dev-team/architecture/models/App/Core/Sibling.schema.json",
        concat!(
            "{\n",
            "  \"$id\": \"App.Core.Sibling.schema.json\",\n",
            "  \"title\": \"App.Core.Sibling\",\n",
            "  \"$defs\": {},\n",
            "  \"properties\": {\n",
            "    \"ask_validate\": { \"$ref\": \"../Orchestration/Ask.schema.json#/properties/validate\" }\n",
            "  }\n",
            "}\n",
        ),
    );
    let context = ArchiContext::new(sibling.path().to_path_buf());
    let payload = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Core.Orchestration.Ask" }),
    )
    .await;
    assert_eq!(
        payload["assets"]["interface"]["reexportedAs"],
        json!([]),
        "兄弟元素不在父链上 ⇒ 零命中：{payload}"
    );
}

// ---------------------------------------------------------------------------
// 跨面同源（AC-2 / AC-3）：`archi_module.rollup` / `archi_detail` / `archi_resolve.neighbors`
// ---------------------------------------------------------------------------

/// 组清单 → `(target, description)` 对表（三面同源的比对口径）。
fn group_pairs(groups: &Value) -> Vec<(String, String)> {
    groups
        .as_array()
        .expect("组清单是数组")
        .iter()
        .map(|group| {
            (
                group["target"]
                    .as_str()
                    .expect("target 是字符串")
                    .to_owned(),
                group["description"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// 新增（AC-2 / AC-3）：同一临时根、同一元素上三面逐组同源——`archi_detail` 的
/// `dependsOn` / `dependedBy` 与 `archi::dto::module_page(...).rollup` 的 `outgoing` /
/// `incoming` 同目标、同拼接 `description`；`archi_resolve` 的 `neighbors` 与同一组清单
/// 一致（截断前）。三面均零第二份分组 / 拼接（`subtree_rollup` 单点）。
#[tokio::test]

async fn 跨面同源_archi_detail与module_page与resolve邻域逐组相等() {
    let dir = healthy("cross-face");
    let before = snapshot(dir.path());
    let context = ArchiContext::new(dir.path().to_path_buf());

    let page = archi::dto::module_page(dir.path(), "App.Auth").expect("module_page 应 Ok");
    let page_value = serde_json::to_value(&page).expect("序列化应成功");
    let rollup_outgoing = group_pairs(&page_value["rollup"]["outgoing"]);
    let rollup_incoming = group_pairs(&page_value["rollup"]["incoming"]);
    assert_eq!(
        rollup_outgoing,
        vec![(
            "App.Billing".to_owned(),
            "[App.Auth -> App.Billing]\n 认证调用计费\n".to_owned()
        )],
        "出向一组，description 为贡献子边拼接串"
    );

    // 面一：agent 工具 `archi_detail`（形态裁剪为两键，零 apis / types / edges）
    let detail = execute_json(
        &context,
        ARCHI_DETAIL_TOOL,
        json!({ "element": "App.Auth" }),
    )
    .await;
    for entry in detail["dependsOn"]
        .as_array()
        .expect("dependsOn 是数组")
        .iter()
        .chain(
            detail["dependedBy"]
                .as_array()
                .expect("dependedBy 是数组")
                .iter(),
        )
    {
        let mut keys: Vec<String> = entry
            .as_object()
            .expect("组条目是对象")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        let target_key = if keys.iter().any(|key| key == "target") {
            "target"
        } else {
            "source"
        };
        assert_eq!(
            keys,
            vec!["description".to_owned(), target_key.to_owned()],
            "组条目键集恰两键（零 apis / types / edges）：{entry}"
        );
    }
    let detail_outgoing = group_pairs(&detail["dependsOn"]);
    assert_eq!(
        detail_outgoing, rollup_outgoing,
        "`archi_detail.dependsOn` 与 `module_page.rollup.outgoing` 逐组同源"
    );
    let detail_incoming: Vec<(String, String)> = detail["dependedBy"]
        .as_array()
        .expect("dependedBy 是数组")
        .iter()
        .map(|entry| {
            (
                entry["source"].as_str().expect("source").to_owned(),
                entry["description"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        detail_incoming, rollup_incoming,
        "`archi_detail.dependedBy` 与 `module_page.rollup.incoming` 逐组同源"
    );

    // 面二：`archi_resolve` 的 `neighbors` 与同一组清单一致（截断前）
    let resolve = execute_json(
        &context,
        RESOLVE_TOOL,
        json!({ "elements": ["App.Auth"], "includeFiles": false }),
    )
    .await;
    let element = &resolve["elements"][0];
    assert_eq!(
        group_pairs(&element["neighbors"]["dependsOn"]),
        rollup_outgoing,
        "`archi_resolve.neighbors.dependsOn` 与同源组一致"
    );
    assert_eq!(
        group_pairs(&element["neighbors"]["dependedBy"]),
        rollup_incoming,
        "`archi_resolve.neighbors.dependedBy` 与同源组一致"
    );
    assert_eq!(
        element["neighbors"]["truncated"],
        json!(false),
        "组数未超上限 ⇒ truncated = false"
    );
    assert_eq!(
        element["children"],
        json!([]),
        "children 仍直接子元素（App.Auth 无子元素）"
    );
    assert_eq!(snapshot(dir.path()), before, "三面读命令零写盘");
}

// ---------------------------------------------------------------------------
// 本变更：`archi_detail` 汇总组投影 / `archi_resolve` 组粒度截断 / 模块头措辞
// （AC-2 / AC-3 / AC-7）
// ---------------------------------------------------------------------------

/// 修改（AC-2）：两条子边贡献同一入向组 ⇒ `dependedBy` 恰一条 `{source, description}`，
/// `description` 为按 `(from, to)` 序拼接串（`desc` 缺省子边只出头行）；条目键集恰
/// 两键（零 `apis` / `types` / `edges`）；同一响应连续两次调用逐字节相等。
#[tokio::test]
async fn archi_detail汇总组投影与形态裁剪() {
    let dir = tempdir("rollup-shape");
    write_model(
        dir.path(),
        "01-core.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\n\n",
            "[element.\"App.Billing\"]\nkind = \"module\"\n\n",
            "[element.\"Ext\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Ext\"\nto = \"App.Auth\"\ndesc = \"甲依赖\"\n\n",
            "[[relation]]\nfrom = \"Ext\"\nto = \"App.Billing\"\n",
        ),
    );
    let context = ArchiContext::new(dir.path().to_path_buf());
    let first = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App" }))
        .await
        .expect("archi_detail 应成功");
    let second = context
        .execute(ARCHI_DETAIL_TOOL, &json!({ "element": "App" }))
        .await
        .expect("archi_detail 应成功");
    assert_eq!(first, second, "同一响应连续两次调用逐字节相等");

    let detail: Value = serde_json::from_str(&first).expect("结果为 JSON");
    assert_eq!(detail["dependsOn"], json!([]), "无出向组");
    let depended_by = detail["dependedBy"].as_array().expect("dependedBy 为数组");
    assert_eq!(
        depended_by.len(),
        1,
        "两条子边贡献同一入向组 ⇒ 恰一条组记录：{depended_by:?}"
    );
    let entry = &depended_by[0];
    let mut keys: Vec<String> = entry
        .as_object()
        .expect("组条目是对象")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["description".to_owned(), "source".to_owned()],
        "组条目键集恰两键（零 apis / types / edges）：{entry}"
    );
    assert_eq!(entry["source"], json!("Ext"));
    assert_eq!(
        entry["description"],
        json!("[Ext -> App.Auth]\n 甲依赖\n[Ext -> App.Billing]\n"),
        "description 为按 (from, to) 序拼接串（desc 缺省子边只出头行）"
    );
}

/// 修改（AC-3）：`archi_resolve` 的 `neighbors` 走 rollup——21 个出向对端 ⇒
/// `dependsOn` 恰 20 组 + `truncated = true`；三条子边贡献同一组只计 1 组、
/// `description` 按 `(from, to)` 序拼接；直接子元素之间的关系为 `internal` 不计组；
/// `children` 仍直接子元素。
#[tokio::test]
async fn archi_resolve邻居走汇总组截断() {
    let dir = tempdir("resolve-rollup");
    let mut model = String::from(concat!(
        "[element.\"Hub\"]\nkind = \"package\"\n\n",
        "[element.\"Hub.A\"]\nkind = \"composite\"\n\n",
        "[element.\"Hub.B\"]\nkind = \"module\"\n\n",
        "[element.\"Core\"]\nkind = \"package\"\n\n",
        "[element.\"Core.Shared\"]\nkind = \"module\"\n\n",
    ));
    for index in 0..20 {
        model.push_str(&format!(
            "[element.\"Ext{index:02}\"]\nkind = \"module\"\n\n"
        ));
    }
    model.push_str("[[relation]]\nfrom = \"Hub.A\"\nto = \"Hub.B\"\ndesc = \"子模块依赖\"\n\n");
    for index in 0..20 {
        model.push_str(&format!(
            "[[relation]]\nfrom = \"Hub\"\nto = \"Ext{index:02}\"\n\n"
        ));
    }
    model.push_str(concat!(
        "[[relation]]\nfrom = \"Hub\"\nto = \"Core.Shared\"\ndesc = \"主线依赖\"\n\n",
        "[[relation]]\nfrom = \"Hub.A\"\nto = \"Core.Shared\"\ndesc = \"子线一\"\n\n",
        "[[relation]]\nfrom = \"Hub.B\"\nto = \"Core.Shared\"\ndesc = \"子线二\"\n",
    ));
    write_model(dir.path(), "01-core.toml", &model);

    let context = ArchiContext::new(dir.path().to_path_buf());
    let resolve = execute_json(
        &context,
        RESOLVE_TOOL,
        json!({ "elements": ["Hub"], "includeFiles": false }),
    )
    .await;
    let element = &resolve["elements"][0];
    let neighbors = &element["neighbors"];
    assert_eq!(
        neighbors["truncated"],
        json!(true),
        "21 组超 MAX_NEIGHBORS = 20 ⇒ truncated = true"
    );
    let depends_on = neighbors["dependsOn"].as_array().expect("dependsOn 为数组");
    assert_eq!(depends_on.len(), 20, "按组数截断：恰 20 组");
    assert_eq!(
        depends_on[0]["target"],
        json!("Core.Shared"),
        "组序按对端 FQN 字典序（Core.Shared 最前）"
    );
    assert_eq!(
        depends_on[0]["description"],
        json!(
            "[Hub -> Core.Shared]\n 主线依赖\n[Hub.A -> Core.Shared]\n 子线一\n\
             [Hub.B -> Core.Shared]\n 子线二\n"
        ),
        "一条组由 3 条子边贡献只计 1 组，description 按 (from, to) 序拼接"
    );
    for excluded in ["Hub.A", "Hub.B"] {
        assert!(
            depends_on
                .iter()
                .all(|group| group["target"] != json!(excluded)),
            "直接子元素之间的关系为 internal，不计入出向组：{excluded}"
        );
    }
    assert_eq!(neighbors["dependedBy"], json!([]), "无入向组");
    assert_eq!(
        element["children"],
        json!(["Hub.A", "Hub.B"]),
        "children 仍直接子元素（字典序）"
    );
}

/// 修改（AC-7）：`archi_tool.rs` 模块头无「缺口 · 一跳」残留、改汇总组语义；执行体
/// 零 `relation_detail` 引用、零分组 / 排序 / 拼接（`subtree_rollup` 单点在 core）。
#[test]
fn archi_tool模块头措辞改汇总组且零relation_detail引用() {
    let source = include_str!("archi_tool.rs");
    let header: String = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !header.contains("缺口 · 一跳"),
        "模块头零「缺口 · 一跳」残留：\n{header}"
    );
    assert!(
        header.contains("邻居汇总组"),
        "模块头改汇总组语义：\n{header}"
    );
    assert!(
        !source.contains("relation_detail"),
        "archi_tool.rs 零 relation_detail 引用"
    );
    for stray in ["sort_by", "dedup"] {
        assert!(
            !source.contains(stray),
            "执行体零第二套分组 / 排序实现：`{stray}`"
        );
    }
}
