//! 静态护栏：真实客户端唯一触点与测试零构造 / Cargo 依赖面 / CI 守卫步与注入 /
//! 零第三方 HTTP mock 依赖与无真网 ignore 测试。
//!
//! 全部判据读真实文件（`include_str!` 与 `std::fs` 递归扫描）；扫描针以 `concat!`
//! 拼装，避免本文件自身命中。

use std::fs;
use std::path::{Path, PathBuf};

/// workspace 根（`CARGO_MANIFEST_DIR/../../..` = `packages/desktop/src-tauri`）：
/// 包内源码扫描与壳清单读取锚此处——cargo-mutants 副本只复制 workspace 根，
/// 同一相对路径仍可达 ⇒ 照常执行、不跳过。
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("定位 workspace 根失败")
}

/// 仓库根（仓库根资产读取用）：自 `CARGO_MANIFEST_DIR` 向上逐级找同时含
/// `.dev-team` 与 `openspec` 的祖先目录；副本内 `None` ⇒ 调用方跳过仓库根资产断言。
fn repo_root() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join(".dev-team").is_dir() && dir.join("openspec").is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// 递归收集 `.rs` 文件（跳过 `target` / `node_modules` / `.git`）。
fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name == "target" || name == "node_modules" || name == ".git" {
                continue;
            }
            collect_rs_files(&path, out);
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

fn is_test_file(path: &Path) -> bool {
    path.file_name()
        .map(|name| name.to_string_lossy().ends_with("_test.rs"))
        .unwrap_or(false)
}

/// 产品源码（排除 `*_test.rs` 与 `target`）。
fn product_rs_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rs_files(&workspace_root(), &mut files);
    files.retain(|path| !is_test_file(path));
    files
}

/// 本 crate 的 `*_test.rs`（真实传输构造针只扫本 crate：壳侧测试以源码自证
/// 断言引用该文本，字符串字面量不是构造）。
fn notify_channel_test_rs_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rs_files(
        &workspace_root().join("crates/infra/notify-channel"),
        &mut files,
    );
    files.retain(|path| is_test_file(path));
    files
}

/// 本变更三处测试源码（notify-channel / 壳 / store 的 `*_test.rs`）。
fn scoped_test_rs_files() -> Vec<PathBuf> {
    let root = workspace_root();
    let mut files = Vec::new();
    for scope in ["crates/infra/notify-channel", "crates/infra/store", "src"] {
        collect_rs_files(&root.join(scope), &mut files);
    }
    files.retain(|path| is_test_file(path));
    files
}

fn reqwest_prefix() -> &'static str {
    concat!("reqwest", "::")
}

fn reqwest_client_needle() -> &'static str {
    concat!("reqwest", "::", "Client")
}

fn reqwest_get_needle() -> &'static str {
    concat!("reqwest", "::", "get")
}

fn reqwest_transport_new_needle() -> &'static str {
    concat!("Reqwest", "Transport::new")
}

fn ignore_attr_needle() -> &'static str {
    concat!("#[", "ignore]")
}

fn wiremock_needle() -> &'static str {
    concat!("wire", "mock")
}

/// 异常（AC-6）：`reqwest` 类型只出现在 `reqwest_transport.rs`（全 crate 唯一触点）。
#[test]
fn 静态护栏_ReqwestTransport唯一触点() {
    let needle = reqwest_prefix();
    let mut hits: Vec<PathBuf> = Vec::new();
    for file in product_rs_files() {
        let source = fs::read_to_string(&file).unwrap_or_default();
        if source.contains(needle) {
            hits.push(file);
        }
    }

    assert_eq!(
        hits.len(),
        1,
        "reqwest 类型只出现在唯一真实传输实现文件，实际命中: {hits:?}"
    );
    assert!(
        hits[0].ends_with("crates/infra/notify-channel/src/reqwest_transport.rs"),
        "唯一触点为 reqwest_transport.rs，实际: {:?}",
        hits[0]
    );
}

/// 异常（AC-6）：测试源码零真实客户端构造（客户端 / 快捷函数 / 真实传输构造），
/// 无真网 ignore 测试，无第三方 HTTP mock 依赖。
#[test]
fn 静态护栏_测试零真实客户端构造与无ignore真网() {
    let needles = [
        reqwest_client_needle(),
        reqwest_get_needle(),
        ignore_attr_needle(),
    ];
    for file in scoped_test_rs_files() {
        let source = fs::read_to_string(&file).unwrap_or_default();
        for needle in needles {
            assert!(
                !source.contains(needle),
                "测试文件不得含 `{needle}`（零真实客户端构造 / 无 ignore 真网测试）: {file:?}"
            );
        }
    }
    for file in notify_channel_test_rs_files() {
        let source = fs::read_to_string(&file).unwrap_or_default();
        assert!(
            !source.contains(reqwest_transport_new_needle()),
            "测试文件不得含 `{}`（真实传输构造只在壳侧装配点）: {file:?}",
            reqwest_transport_new_needle()
        );
    }

    let dev_deps = include_str!("../Cargo.toml");
    assert!(
        !dev_deps.contains(wiremock_needle()),
        "dev-deps 零第三方 HTTP mock 依赖"
    );
    assert!(
        !dev_deps.contains("TcpListener"),
        "notify-channel 测试不引本地 mock 服务"
    );
}

/// 异常（AC-10 / AC-11）：Cargo 依赖面——notify-channel workspace 内依赖恰
/// `notification` + `store`，零 Tauri / 配置 / 编排 / 子进程；壳依赖含
/// `notify-channel = { workspace = true }`（带用途注释）；workspace 成员与依赖面在场；
/// 壳 crate 版本行不随动。
#[test]
fn 静态护栏_Cargo依赖面() {
    let manifest = include_str!("../Cargo.toml");
    let dependencies_block = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("notify-channel Cargo.toml 应有 [dependencies] 段");
    let dep_names: Vec<&str> = dependencies_block
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && line.contains(" = "))
        .filter_map(|line| line.split(" = ").next())
        .map(str::trim)
        .collect();
    assert_eq!(
        dep_names,
        vec![
            "notification",
            "store",
            "reqwest",
            "serde_json",
            "serde_urlencoded",
            "tokio"
        ],
        "workspace 内依赖恰 notification + store；外部 reqwest / serde_json / serde_urlencoded / tokio"
    );
    assert!(
        dependencies_block.contains("tokio = { workspace = true, features = [\"time\"] }"),
        "tokio 特性含 time（虚拟时间退避）"
    );
    for forbidden in [
        "tauri",
        "config",
        "workflow",
        "orchestration",
        "std::process",
    ] {
        assert!(
            !manifest.contains(forbidden),
            "notify-channel 零 `{forbidden}` 依赖（零 Tauri / 零配置 / 零编排 / 零子进程）"
        );
    }
    let dev_block = manifest
        .split("[dev-dependencies]")
        .nth(1)
        .expect("notify-channel Cargo.toml 应有 [dev-dependencies] 段");
    assert!(
        dev_block.contains(
            "tokio = { workspace = true, features = [\"rt\", \"macros\", \"test-util\"] }"
        ),
        "dev-deps 含 tokio(rt/macros/test-util)（虚拟时间）"
    );
    assert!(
        dev_block.contains("tempfile = { workspace = true }"),
        "dev-deps 含 tempfile"
    );
    assert!(
        manifest.contains("version = \"0.1.0\""),
        "notify-channel crate 版本行为 0.1.0"
    );

    let shell_manifest = fs::read_to_string(workspace_root().join("Cargo.toml"))
        .expect("读壳 Cargo.toml 失败（workspace 根内，副本内仍在）");
    assert!(
        shell_manifest.contains("notify-channel = { workspace = true }"),
        "壳依赖含 notify-channel = {{ workspace = true }}"
    );
    let notify_line = shell_manifest
        .lines()
        .position(|line| line.trim() == "notify-channel = { workspace = true }")
        .expect("壳依赖行应在场");
    let previous_line = shell_manifest
        .lines()
        .nth(notify_line.saturating_sub(1))
        .unwrap_or_default();
    assert!(
        previous_line.trim_start().starts_with('#') && previous_line.contains("通知渠道"),
        "壳依赖带用途注释（渠道 sink / worker 装配与命令面），实际上一行: {previous_line}"
    );

    assert!(
        shell_manifest.contains("\"crates/infra/notify-channel\""),
        "workspace members 含 crates/infra/notify-channel"
    );
    assert!(
        shell_manifest.contains("notify-channel = { path = \"crates/infra/notify-channel\" }"),
        "workspace deps 含 notify-channel 路径项"
    );
    assert!(
        shell_manifest.contains("reqwest = \"0.12\"")
            && shell_manifest.contains("serde_urlencoded = \"0.7\""),
        "workspace deps 含 reqwest / serde_urlencoded（取锁内既有版本）"
    );
    assert!(
        !shell_manifest.contains("crates/infra/api"),
        "infra/ 无 api 成员（既有六者 + notify-channel）"
    );

    // 壳 crate 版本行不随动（package.json 的 patch +1 不外溢到 Cargo.toml）。
    // 按行定位 `[package]` 段：文件头注释里也出现 `[package]` 字样，不能按子串切。
    let package_lines: Vec<&str> = shell_manifest
        .lines()
        .skip_while(|line| line.trim() != "[package]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .collect();
    assert!(!package_lines.is_empty(), "壳 Cargo.toml 应有 [package] 段");
    let package_block = package_lines.join("\n");
    assert!(
        package_block.contains("version = \"0.1.0\""),
        "壳 crate 版本行不随动（仍 0.1.0）"
    );
}

/// 正向 / 异常：CI 守卫步与注入（build job 缺 secret 即失败、tauri-action env 含两枚
/// secret；日志零泄漏——无 echo env 值、无 `set -x`、无 dev 侧参数）。
#[test]
fn 静态护栏_CI守卫步与注入() {
    let Some(root) = repo_root() else {
        return;
    };
    let Ok(workflow) = fs::read_to_string(root.join(".github/workflows/desktop-release.yml"))
    else {
        return;
    };

    assert!(
        workflow.contains("[ -n \"$WPS365_CLIENT_ID\" ]"),
        "守卫步应判 WPS365_CLIENT_ID 非空"
    );
    assert!(
        workflow.contains("[ -n \"$WPS365_CLIENT_SECRET\" ]"),
        "守卫步应判 WPS365_CLIENT_SECRET 非空"
    );
    assert!(workflow.contains("exit 1"), "缺 secret 即 exit 1 失败");
    assert_eq!(
        workflow
            .matches("WPS365_CLIENT_ID: ${{ secrets.WPS365_CLIENT_ID }}")
            .count(),
        2,
        "守卫步 env 与 tauri-action env 两处注入 client id"
    );
    assert_eq!(
        workflow
            .matches("WPS365_CLIENT_SECRET: ${{ secrets.WPS365_CLIENT_SECRET }}")
            .count(),
        2,
        "守卫步 env 与 tauri-action env 两处注入 client secret"
    );

    // 日志零泄漏 / 无 dev 侧参数（注释行不参与判据——注释里明记「不 echo / 不 set -x」）
    let code_lines: Vec<&str> = workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    for line in &code_lines {
        for forbidden in [
            "echo $WPS",
            "echo \"$WPS",
            "set -x",
            "--debug",
            "--no-bundle",
            "CARGO_TARGET_DIR",
            "DEV_TEAM_DATA_ROOT",
        ] {
            assert!(
                !line.contains(forbidden),
                "CI 日志零泄漏 / 无 dev 侧参数：命中 `{forbidden}` 于 `{line}`"
            );
        }
    }
}
