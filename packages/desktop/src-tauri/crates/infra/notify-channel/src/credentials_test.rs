//! 构建期凭证读点与字面护栏：`builtin_credentials()` 未内置返回 `None`、两枚
//! 环境变量字面恰一处（`credentials.rs`）、`Credentials` 构造与 `Debug` 遮蔽。

use std::fs;
use std::path::{Path, PathBuf};

use crate::{builtin_credentials, Credentials};

/// workspace 根（`CARGO_MANIFEST_DIR/../../..` = `packages/desktop/src-tauri`；
/// cargo-mutants 副本只复制 workspace 根，同一相对路径仍可达 ⇒ 扫描照常执行、不跳过）。
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("定位 workspace 根失败")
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

/// 边界：测试构建未设 env（`option_env!` 编译期求值）⇒ 未内置 `None`，不 panic。
#[test]
fn builtin_credentials_测试构建未内置返回None() {
    assert!(
        builtin_credentials().is_none(),
        "测试构建未注入 WPS 凭证 ⇒ 未内置（None），不 panic、不读运行时 env"
    );
}

/// 异常（静态护栏）：产品源码（排除 `*_test.rs`）中两枚环境变量字面各恰一处且
/// 位于 `credentials.rs` 的 `option_env!`；全仓零真实 secret 字面。
#[test]
fn builtin_credentials_唯一读点与字面护栏() {
    let mut files = Vec::new();
    collect_rs_files(&workspace_root(), &mut files);

    let mut id_hits: Vec<(PathBuf, usize)> = Vec::new();
    let mut secret_hits: Vec<(PathBuf, usize)> = Vec::new();
    for file in &files {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with("_test.rs") {
            continue;
        }
        let source = fs::read_to_string(file).unwrap_or_default();
        let id_count = source.matches("WPS365_CLIENT_ID").count();
        if id_count > 0 {
            id_hits.push((file.clone(), id_count));
        }
        let secret_count = source.matches("WPS365_CLIENT_SECRET").count();
        if secret_count > 0 {
            secret_hits.push((file.clone(), secret_count));
        }
    }

    for (needle, hits) in [
        ("WPS365_CLIENT_ID", &id_hits),
        ("WPS365_CLIENT_SECRET", &secret_hits),
    ] {
        let total: usize = hits.iter().map(|(_, count)| count).sum();
        assert_eq!(
            total, 1,
            "`{needle}` 字面在产品源码中命中恰一处（含注释 / doc 零命中），实际: {hits:?}"
        );
        let (file, _) = &hits[0];
        assert!(
            file.ends_with("crates/infra/notify-channel/src/credentials.rs"),
            "`{needle}` 唯一读点应在 credentials.rs，实际: {file:?}"
        );
    }

    let source = include_str!("credentials.rs");
    assert!(
        source.contains("option_env!(\"WPS365_CLIENT_ID\")"),
        "CLIENT_ID 经 option_env! 编译期读取"
    );
    assert!(
        source.contains("option_env!(\"WPS365_CLIENT_SECRET\")"),
        "CLIENT_SECRET 经 option_env! 编译期读取"
    );
    assert!(
        !source.contains("std::env") && !source.contains("env::var"),
        "凭证读点不读运行时 env（构建期内置常量）"
    );
    // 全仓无真实 secret 字面：CLIENT_SECRET 只经 option_env! 赋值
    assert!(
        source
            .contains("const CLIENT_SECRET: Option<&str> = option_env!(\"WPS365_CLIENT_SECRET\");"),
        "CLIENT_SECRET 常量赋值为 option_env!（零硬编码 secret 字面）"
    );
}

/// 正向：`Credentials::new` 两字段 crate 内可读；`Debug` 手写遮蔽、不含原文。
#[test]
fn credentials_构造与Debug遮蔽() {
    let credentials = Credentials::new("fake-id", "fake-secret");
    assert_eq!(
        credentials.client_id, "fake-id",
        "client_id 可经 crate 内读取"
    );
    assert_eq!(
        credentials.client_secret, "fake-secret",
        "client_secret 可经 crate 内读取"
    );

    let debug = format!("{credentials:?}");
    assert!(
        debug.contains("<masked>"),
        "Debug 输出应为固定遮蔽串，实际: {debug}"
    );
    assert!(
        !debug.contains("fake-id") && !debug.contains("fake-secret"),
        "Debug 输出不得含凭证原文，实际: {debug}"
    );

    let source = include_str!("credentials.rs");
    assert!(
        !source.contains("derive(Debug"),
        "Credentials 不 derive Debug（手写 impl 遮蔽两字段）"
    );
    assert!(
        source.contains("impl fmt::Debug for Credentials"),
        "Debug 实现手写在 credentials.rs"
    );
}

/// 边界：空串 / 超长（>1000 字符）/ 特殊字符（`\n` `\0` emoji）凭证值构造不 panic、
/// `Debug` 恒遮蔽、字段逐字保真。
#[test]
fn credentials_值边界构造不panic且Debug恒遮蔽() {
    let long_id = "i".repeat(1200);
    let long_secret = "s".repeat(1200);
    let special = "a\nb\0c😀";
    let cases: [(&str, &str); 3] = [
        ("", ""),
        (long_id.as_str(), long_secret.as_str()),
        (special, special),
    ];

    for (client_id, client_secret) in cases {
        let credentials = Credentials::new(client_id, client_secret);
        assert_eq!(credentials.client_id, client_id, "client_id 逐字保真");
        assert_eq!(
            credentials.client_secret, client_secret,
            "client_secret 逐字保真"
        );

        let debug = format!("{credentials:?}");
        assert!(debug.contains("<masked>"), "Debug 恒遮蔽");
        if !client_id.is_empty() {
            assert!(
                !debug.contains(client_id),
                "Debug 不得含 client_id 原文（len={}）",
                client_id.chars().count()
            );
        }
        if !client_secret.is_empty() {
            assert!(
                !debug.contains(client_secret),
                "Debug 不得含 client_secret 原文（len={}）",
                client_secret.chars().count()
            );
        }
    }
}
