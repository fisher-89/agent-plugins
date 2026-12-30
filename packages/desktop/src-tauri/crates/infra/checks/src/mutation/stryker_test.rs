use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::super::mod_test::{wait_pid, wait_pid_gone, SpawnWindow};
use super::super::report::{stryker_incremental_path, stryker_jest_pin_path, to_posix};
use super::super::stryker_concurrency;
use super::super::{SegmentFailure, SEGMENT_SPAWN_TIMEOUT_MS};
use super::{
    build_config, ensure_on_path, estimate_mutants, jest_pin_hook_source, joined_node_path,
    node_path_entries, plugin_package, prepare_incremental_file, relative_to_cwd,
    resolve_stryker_entry, run_suite, test_runner, trim_incremental_scope, StrykerSegment,
    MUTANTS_PER_LINE,
};

/// Stryker 段报告 canned（metrics 面：9 killed + 1 survived / total 10——
/// score 90；假 spawn 经 `FAKE_SPAWN_REPORT` 直写段报告模拟 jsonReporter）。
const STRYKER_SEG_CANNED: &str =
    r#"{ "metrics": { "killed": 9, "survived": 1, "totalMutants": 10 }, "durationMs": 3000.0 }"#;

/// Stryker 段入参 fixture（sandbox 共享面与段标识全显式——各段仅 index /
/// files / 报告落位不同）。
fn segment<'a>(
    suite_cwd: &'a Path,
    mutation_dir: &'a Path,
    index: usize,
    files: &'a [String],
    project_root: &'a Path,
    framework: &'a str,
) -> StrykerSegment<'a> {
    StrykerSegment {
        suite_cwd,
        entry_cwd: suite_cwd,
        mutation_dir,
        index,
        files,
        project_root,
        framework,
        suite_config: None,
        ignore_patterns: None,
    }
}

#[test]
fn 临时config组装_共享sandbox与半cpu与json直写() {
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root/app");
    let mutation_dir = Path::new("/ws/root/reports/test/app_vite-plus/mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    let files = vec![
        "app/src/a.test.ts".to_owned(),
        "app/src/b.test.ts".to_owned(),
    ];

    let config = build_config(
        &segment(suite_cwd, mutation_dir, 0, &files, project, "vite-plus"),
        &report_path,
        true,
    );

    // mutate = 段清单逐项（cwd 相对化）
    assert_eq!(
        config["mutate"],
        serde_json::json!(["src/a.test.ts", "src/b.test.ts"]),
        "mutate = 段清单（suite cwd 相对 POSIX）"
    );
    // tempDirName = 共享 sandbox（全段共用同一路径——不随 index 变化）
    assert_eq!(
        config["tempDirName"],
        serde_json::json!("/ws/root/reports/test/app_vite-plus/mutation/_stryker-tmp"),
        "tempDirName = 共享 sandbox（全段同路径——D6）"
    );
    // concurrency = 半 CPU
    assert_eq!(
        config["concurrency"],
        serde_json::json!(stryker_concurrency()),
        "concurrency = max(1, CPU/2)"
    );
    // jsonReporter 直写段报告路径（jsonReporter 面——报告落位单点）
    assert_eq!(
        config["jsonReporter"]["fileName"],
        serde_json::json!("/ws/root/reports/test/app_vite-plus/mutation/mutation-seg-0.json"),
        "jsonReporter 直写段报告路径"
    );
    // 固定面：reporters / type checks / ignoreStatic / timeout
    assert_eq!(config["reporters"], serde_json::json!(["json"]));
    assert_eq!(config["disableTypeChecks"], serde_json::json!(true));
    assert_eq!(config["ignoreStatic"], serde_json::json!(true));
    assert_eq!(config["timeoutFactor"], serde_json::json!(1.5));
    assert_eq!(
        config["ignorePatterns"],
        serde_json::json!(["openspec", ".dev-team"]),
        "内置排除面恒注入（openspec / .dev-team 不复制进 sandbox）"
    );

    // 多段共享面：不同 index 的 tempDirName 逐字相同（sandbox 跨段复用锚）
    let seg1_report = mutation_dir.join("mutation-seg-1.json");
    let config1 = build_config(
        &segment(suite_cwd, mutation_dir, 1, &files, project, "vite-plus"),
        &seg1_report,
        true,
    );
    assert_eq!(
        config1["tempDirName"], config["tempDirName"],
        "多段共用同一 tempDirPath（段间不重建不重置——AC-5）"
    );
    assert_eq!(
        config1["jsonReporter"]["fileName"],
        serde_json::json!("/ws/root/reports/test/app_vite-plus/mutation/mutation-seg-1.json"),
        "jsonReporter 随段落位"
    );
}

/// 边界：内置排除面恒在；workspace `mutation.ignore_patterns` 原样追加其后
/// （保序、不 trim 不去重）。
#[test]
fn ignore_patterns_内置项恒在与workspace追加() {
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root/app");
    let mutation_dir = Path::new("/ws/reports/mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    let files = vec!["src/a.ts".to_owned()];
    let custom = vec!["legacy/**".to_owned(), "generated/**".to_owned()];
    let custom_segment = StrykerSegment {
        ignore_patterns: Some(&custom),
        ..segment(suite_cwd, mutation_dir, 0, &files, project, "vitest")
    };

    let config = build_config(&custom_segment, &report_path, true);

    assert_eq!(
        config["ignorePatterns"],
        serde_json::json!(["openspec", ".dev-team", "legacy/**", "generated/**"]),
        "workspace 值原样追加在内置项之后（保序）"
    );

    // 显式空数组 → 仅内置项
    let empty: Vec<String> = Vec::new();
    let empty_segment = StrykerSegment {
        ignore_patterns: Some(&empty),
        ..segment(suite_cwd, mutation_dir, 0, &files, project, "vitest")
    };
    assert_eq!(
        build_config(&empty_segment, &report_path, true)["ignorePatterns"],
        serde_json::json!(["openspec", ".dev-team"]),
        "显式空数组 → 仅内置项"
    );

    // 未设 → 仅内置项
    let default_segment = segment(suite_cwd, mutation_dir, 0, &files, project, "vitest");
    assert_eq!(
        build_config(&default_segment, &report_path, true)["ignorePatterns"],
        serde_json::json!(["openspec", ".dev-team"]),
        "未设 → 仅内置项"
    );
}

/// 正向 / 边界：本地 Stryker 入口解析——本包优先、祖先回溯、缺失显式 Err。
#[test]
fn 入口解析_本包祖先与缺失() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-entry-")
        .tempdir()
        .expect("创建临时目录失败");
    let root = tmp.path();
    let suite_cwd = root.join("app");
    std::fs::create_dir_all(&suite_cwd).expect("建 suite 目录");
    let write_package = |dir: &Path| {
        let package_dir = dir
            .join("node_modules")
            .join("@stryker-mutator")
            .join("core");
        std::fs::create_dir_all(package_dir.join("bin")).expect("建包目录");
        std::fs::write(
            package_dir.join("package.json"),
            r#"{ "name": "@stryker-mutator/core", "bin": { "stryker": "./bin/stryker.js" } }"#,
        )
        .expect("写 package.json");
        let entry = package_dir.join("bin").join("stryker.js");
        std::fs::write(&entry, "").expect("写入口占位");
        entry
    };

    // 祖先命中（依赖装在 workspace 根）
    let ancestor_entry = write_package(root);
    assert_eq!(
        resolve_stryker_entry(&suite_cwd).expect("祖先入口应命中"),
        ancestor_entry
    );

    // 本包优先（suite 自己的 node_modules 覆盖祖先）
    let local_entry = write_package(&suite_cwd);
    assert_eq!(
        resolve_stryker_entry(&suite_cwd).expect("本包入口应优先"),
        local_entry
    );

    // 缺失 → 显式 Err 携安装引导（独立临时根——避免祖先命中）
    let missing = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-entry-missing-")
        .tempdir()
        .expect("创建缺失 fixture 目录失败");
    let error = resolve_stryker_entry(missing.path()).expect_err("缺包应 Err");
    assert!(
        error.contains("突变执行器不可达") && error.contains("@stryker-mutator/core"),
        "Err 记因可修面: {error}"
    );
    assert!(error.contains("请先安装依赖"), "携修复引导: {error}");
}

/// 正向：**依赖解析兜底目录**——安装目录祖先链的 `node_modules` 与 pnpm hoist
/// 目录按「深者在前」收集；无 `.pnpm` 的祖先只出 `node_modules`；零目录不注入
/// 环境变量。
#[test]
fn node_path兜底目录_祖先链深者在前与hoist优先() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-node-path-")
        .tempdir()
        .expect("创建临时目录失败");
    let root = tmp.path();
    let entry_cwd = root.join("app").join("jest");
    let hoisted = entry_cwd
        .join("node_modules")
        .join(".pnpm")
        .join("node_modules");
    fs::create_dir_all(&hoisted).expect("建 pnpm hoist 目录");
    fs::create_dir_all(root.join("node_modules")).expect("建 workspace node_modules");

    // 只断言 fixture 树内条目（系统临时目录的祖先不在本用例断言面）
    let entries: Vec<PathBuf> = node_path_entries(&entry_cwd)
        .into_iter()
        .filter(|path| path.starts_with(root))
        .collect();
    assert_eq!(
        entries,
        vec![
            hoisted.clone(),
            entry_cwd.join("node_modules"),
            root.join("node_modules"),
        ],
        "hoist 目录先于本层 node_modules；无 .pnpm 的祖先只出 node_modules"
    );

    assert!(joined_node_path(&[]).is_empty(), "零目录 → 零注入");
    let injected = joined_node_path(std::slice::from_ref(&hoisted));
    let value = &injected[0].1;
    assert_eq!(injected[0].0, std::ffi::OsString::from("NODE_PATH"));
    assert!(
        std::env::split_paths(value).any(|path| path == hoisted),
        "兜底目录进 NODE_PATH: {value:?}"
    );
}

/// 正向：runner / 插件包映射（CLI `resolveTestRunner` / `resolvePluginPackage`
/// 同语义）——jest → jest runner + jest 插件包；vitest / vite-plus 共用 vitest
/// runner + vitest 插件包（Stryker v9 注册名与包名错位口径）。
#[test]
fn runner与插件包映射_三框架封闭() {
    assert_eq!(test_runner("jest"), "jest");
    assert_eq!(test_runner("vitest"), "vitest");
    assert_eq!(
        test_runner("vite-plus"),
        "vitest",
        "vite-plus 共用 vitest runner"
    );
    // 兜底面：未知框架退 vitest（js 族三值封闭——非 js 不进 Stryker 面）
    assert_eq!(test_runner("unknown"), "vitest");

    assert_eq!(plugin_package("jest"), "@stryker-mutator/jest-runner");
    assert_eq!(plugin_package("vitest"), "@stryker-mutator/vitest-runner");
    assert_eq!(
        plugin_package("vite-plus"),
        "@stryker-mutator/vitest-runner",
        "非 jest 一律 vitest 插件包"
    );

    // config 内 testRunner / plugins 绑定面
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root");
    let mutation_dir = Path::new("/ws/reports/mutation");
    let files = vec!["src/a.test.ts".to_owned()];
    let jest_config = build_config(
        &segment(suite_cwd, mutation_dir, 0, &files, project, "jest"),
        &mutation_dir.join("mutation-seg-0.json"),
        true,
    );
    assert_eq!(jest_config["testRunner"], serde_json::json!("jest"));
    assert_eq!(
        jest_config["plugins"],
        serde_json::json!(["@stryker-mutator/jest-runner"]),
        "plugins = 对应 runner 插件包"
    );
}

/// 正向：清单项 → suite cwd 相对 POSIX（abs 归一后 strip cwd）；cwd 外文件退
/// 绝对路径 POSIX 形态（suite cwd 含空格 / 中文面不破坏）。
#[test]
fn 清单相对化_cwd内外与特殊目录名() {
    // cwd 内 → 相对 POSIX
    assert_eq!(
        relative_to_cwd(
            Path::new("/ws/root"),
            Path::new("/ws/root/app"),
            "app/src/x.ts"
        ),
        "src/x.ts",
        "cwd 内清单项相对化"
    );
    // cwd 外 → 绝对路径 POSIX 形态
    assert_eq!(
        relative_to_cwd(
            Path::new("/ws/root"),
            Path::new("/ws/root/app"),
            "other/lib.rs"
        ),
        "/ws/root/other/lib.rs",
        "cwd 外退绝对路径"
    );

    // suite cwd 含空格 / 中文（Windows 反斜杠入参归一 POSIX）
    let spaced_root = Path::new("C:\\ws\\工作 区");
    let spaced_cwd = Path::new("C:\\ws\\工作 区\\app 目录");
    let relative = relative_to_cwd(spaced_root, spaced_cwd, "app 目录\\src\\x.ts");
    assert_eq!(
        relative, "src/x.ts",
        "空格 / 中文 cwd 相对化 + 反斜杠归一: {relative}"
    );
}

/// 边界：`mutate` 空 / 单项 / 超大（1000 glob）清单均可组装（config 面不
/// 破坏）；suite_config 在位时 runner 配置块携 configFile 相对路径。
#[test]
fn 清单边界_空单超大与suite_config块() {
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root");
    let mutation_dir = Path::new("/ws/reports/mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");

    // 空清单
    let empty = build_config(
        &segment(suite_cwd, mutation_dir, 0, &[], project, "vitest"),
        &report_path,
        true,
    );
    assert_eq!(empty["mutate"], serde_json::json!([]), "空清单面");

    // 单项
    let single = vec!["src/only.test.ts".to_owned()];
    let config = build_config(
        &segment(suite_cwd, mutation_dir, 0, &single, project, "vitest"),
        &report_path,
        true,
    );
    assert_eq!(config["mutate"], serde_json::json!(["src/only.test.ts"]));

    // 超大清单（1000 glob）
    let huge: Vec<String> = (0..1000)
        .map(|index| format!("src/f{index:03}.test.ts"))
        .collect();
    let config = build_config(
        &segment(suite_cwd, mutation_dir, 0, &huge, project, "vitest"),
        &report_path,
        true,
    );
    assert_eq!(
        config["mutate"].as_array().expect("mutate 为数组").len(),
        1000,
        "超大清单（1000 glob）config 面不破坏"
    );

    // suite_config 在位 → runner 配置块携 configFile（suite cwd 相对）
    let suite_config: PathBuf = Path::new("/ws/root/app/vitest.workspace.ts").to_path_buf();
    let with_config = StrykerSegment {
        suite_config: Some(suite_config.as_path()),
        ..segment(
            Path::new("/ws/root/app"),
            mutation_dir,
            0,
            &single,
            project,
            "vitest",
        )
    };
    let config = build_config(&with_config, &report_path, true);
    assert_eq!(
        config["vitest"],
        serde_json::json!({ "configFile": "vitest.workspace.ts" }),
        "suite_config 相对 suite cwd 出线"
    );
}

/// `ensure_on_path` 前置（E5）：不可达程序名 → 显式 `Err` 携安装引导（环境
/// 缺工具是显式可修问题）；可达程序（PATH 真实探测）→ `Ok`。
#[test]
fn ensure_on_path_不可达显式err可达ok() {
    let error = ensure_on_path("definitely-not-a-real-program-xyz").expect_err("不可达程序应 Err");
    assert!(
        error.contains("突变执行器不可达") && error.contains("definitely-not-a-real-program-xyz"),
        "Err 记因可修面（E5）: {error}"
    );
    assert!(error.contains("请安装后重试"), "携修复引导: {error}");

    // 可达面：git 为 dev 环境必有程序（真实 PATH 探测）
    ensure_on_path("git").expect("git 应 PATH 可达（dev 环境恒装）");
}

// ---------------------------------------------------------------------------
// spawn 面（假 spawn）用例：模板展开 argv / 非零退出中断 / 超时中断
// ---------------------------------------------------------------------------

/// spawn 面 fixture：tempdir workspace（suite cwd 与突变报告目录在位——
/// `current_dir` spawn 前置与 config / 段报告写盘面）。
struct SpawnWs {
    _tmp: TempDir,
    root: PathBuf,
    suite_cwd: PathBuf,
    mutation_dir: PathBuf,
}

impl SpawnWs {
    fn new(tag: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("checks-mutation-stryker-{tag}-"))
            .tempdir()
            .expect("创建临时 workspace 失败");
        let root = tmp.path().to_path_buf();
        let suite_cwd = root.join("app");
        let mutation_dir = root
            .join("reports")
            .join("test")
            .join("app_vitest")
            .join("mutation");
        fs::create_dir_all(&suite_cwd).expect("建 suite 执行目录");
        fs::create_dir_all(&mutation_dir).expect("建突变报告目录");
        Self {
            _tmp: tmp,
            root,
            suite_cwd,
            mutation_dir,
        }
    }

    /// 段入参（恒 index 0 / vitest framework——各 spawn 用例共用形态）。
    fn segment<'a>(&'a self, files: &'a [String]) -> StrykerSegment<'a> {
        StrykerSegment {
            suite_cwd: &self.suite_cwd,
            entry_cwd: &self.suite_cwd,
            mutation_dir: &self.mutation_dir,
            index: 0,
            files,
            project_root: &self.root,
            framework: "vitest",
            suite_config: None,
            ignore_patterns: None,
        }
    }
}

/// 正向：增量结果项——`incremental` 开时临时 config 携 `incremental: true` 与
/// 绝对 POSIX 的 `incrementalFile`；关（损坏文件删不掉）时两键俱缺。
#[test]
fn 增量项_incrementalFile路径与关闭面() {
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root/app");
    let mutation_dir = Path::new("/ws/root/reports/test/app/mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    let files = vec!["app/src/a.ts".to_owned()];

    let enabled = build_config(
        &segment(suite_cwd, mutation_dir, 0, &files, project, "vitest"),
        &report_path,
        true,
    );
    assert_eq!(enabled["incremental"], serde_json::json!(true));
    assert_eq!(
        enabled["incrementalFile"],
        serde_json::json!("/ws/root/reports/test/app/mutation/stryker-incremental.json"),
        "incrementalFile 指向 mutation 目录下的常驻增量文件（POSIX 绝对路径）"
    );

    let disabled = build_config(
        &segment(suite_cwd, mutation_dir, 0, &files, project, "vitest"),
        &report_path,
        false,
    );
    assert!(disabled.get("incremental").is_none());
    assert!(disabled.get("incrementalFile").is_none());
}

/// 裁剪：只留本轮 `mutate` 范围内的 `files` 键（归一 `./` 与反斜杠）；
/// `testFiles` 原样保留；缺 `files` 对象 → `None`（视为损坏）。
#[test]
fn 增量裁剪_范围外剔除与testFiles保留() {
    let value = serde_json::json!({
        "schemaVersion": "1.0",
        "files": {
            "src/in.ts": { "source": "a", "mutants": [] },
            ".\\src\\win.ts": { "source": "b", "mutants": [] },
            "src/out.ts": { "source": "c", "mutants": [] }
        },
        "testFiles": {
            "src/in.test.ts": { "tests": [] },
            "src/out.test.ts": { "tests": [] }
        }
    });
    let in_scope: std::collections::HashSet<String> =
        ["src/in.ts".to_owned(), "src/win.ts".to_owned()]
            .into_iter()
            .collect();

    let trimmed = trim_incremental_scope(value, &in_scope).expect("files 对象在位");
    let files = trimmed["files"].as_object().expect("files 保持对象");
    assert!(files.contains_key("src/in.ts"), "范围内保留");
    assert!(files.contains_key(".\\src\\win.ts"), "反斜杠键归一后命中");
    assert!(!files.contains_key("src/out.ts"), "范围外剔除");
    assert_eq!(
        trimmed["testFiles"].as_object().map(|map| map.len()),
        Some(2),
        "testFiles 原样保留"
    );
    assert_eq!(trimmed["schemaVersion"], serde_json::json!("1.0"));

    assert!(
        trim_incremental_scope(serde_json::json!({ "schemaVersion": "1.0" }), &in_scope).is_none(),
        "缺 files 对象 → 损坏（None）"
    );
}

/// 增量准备面（真盘）：无文件 → 启用增量；合法文件被裁剪并写回；损坏文件被
/// 删除后启用增量（Stryker 缺失会降级全量）。
#[test]
fn 增量准备_裁剪写回与损坏删除() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-incremental-")
        .tempdir()
        .expect("创建临时目录失败");
    let root = tmp.path().to_path_buf();
    let suite_cwd = root.join("app");
    let mutation_dir = root.join("reports").join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建 mutation 目录");
    let files = vec!["app/src/in.ts".to_owned()];
    let seg = StrykerSegment {
        suite_cwd: &suite_cwd,
        entry_cwd: &suite_cwd,
        mutation_dir: &mutation_dir,
        index: 0,
        files: &files,
        project_root: &root,
        framework: "vitest",
        suite_config: None,
        ignore_patterns: None,
    };
    let incremental_path = stryker_incremental_path(&mutation_dir);

    // 无文件 → 启用增量（Stryker 见缺降级全量并重建）
    assert!(prepare_incremental_file(&seg), "无增量文件 → 启用增量");

    // 合法文件：范围外剔除写回、范围内保留
    fs::write(
        &incremental_path,
        serde_json::json!({
            "files": { "src/in.ts": {}, "src/out.ts": {} },
            "testFiles": { "src/out.test.ts": {} }
        })
        .to_string(),
    )
    .expect("写增量文件");
    assert!(prepare_incremental_file(&seg), "合法文件 → 启用增量");
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&incremental_path).expect("写回后在盘"))
            .expect("写回 JSON 可解析");
    assert_eq!(
        written["files"].as_object().map(|map| map.len()),
        Some(1),
        "范围外剔除写回"
    );
    assert!(written["files"].get("src/in.ts").is_some());
    assert!(written["testFiles"].get("src/out.test.ts").is_some());
    assert_eq!(
        fs::read_dir(&mutation_dir)
            .expect("读目录")
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count(),
        0,
        "临时文件不残留"
    );

    // 损坏文件 → 删除后启用增量
    fs::write(&incremental_path, "not json{{{").expect("写损坏增量文件");
    assert!(prepare_incremental_file(&seg), "损坏文件删除后启用增量");
    assert!(!incremental_path.exists(), "损坏文件已删除（缺失走全量）");
}

/// 正向：**spawn 模板展开**——argv 逐参等值（`node <本地 Stryker 入口> run
/// <config>`，config = `mutation-stryker-seg-0.conf.json`）+ spawn cwd 捕获 + 段
/// 报告经假 spawn `jsonReporter` 面直写落位（假 spawn 记录面——Mock 表装置，
/// 执行链真实组合）；临时 config 携 `incremental` 项（常驻增量文件）。
#[tokio::test]
async fn spawn模板展开_argv逐参等值与cwd捕获() {
    let ws = SpawnWs::new("argv");
    let files = vec![
        "app/src/a.test.ts".to_owned(),
        "app/src/b.test.ts".to_owned(),
    ];
    let window = SpawnWindow::enter("stryker-argv");
    window.install_stryker(&ws.suite_cwd);
    window.set_out(STRYKER_SEG_CANNED);
    let report_path = ws.mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);

    let (raw, _, _) = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("假 spawn 段执行应 Ok");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("段报告可解析");
    assert_eq!(parsed["metrics"]["killed"], 9, "段报告 = canned 原样");

    let records = window.records();
    assert_eq!(records.len(), 1, "恰一次假 spawn");
    let config_path = ws.mutation_dir.join("mutation-stryker-seg-0.conf.json");
    let entry = ws
        .suite_cwd
        .join("node_modules/@stryker-mutator/core/bin/stryker.js");
    assert_eq!(
        records[0].argv,
        vec![
            "node".to_owned(),
            to_posix(&entry),
            "run".to_owned(),
            to_posix(&config_path),
        ],
        "spawn 模板展开 argv 逐参等值"
    );
    let cwd = records[0]
        .cwd
        .clone()
        .expect("spawn cwd 捕获")
        .replace('\\', "/");
    assert_eq!(cwd, to_posix(&ws.suite_cwd), "spawn cwd = suite 执行目录");

    // config 写盘面（spawn 前置产物）：mutate = 段清单逐项（cwd 相对化）
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).expect("config 在盘"))
            .expect("config 可解析");
    assert_eq!(
        config["mutate"],
        serde_json::json!(["src/a.test.ts", "src/b.test.ts"])
    );
    assert_eq!(config["incremental"], serde_json::json!(true));
    assert_eq!(
        config["incrementalFile"],
        serde_json::json!(to_posix(&stryker_incremental_path(&ws.mutation_dir))),
        "incrementalFile = mutation 目录下常驻增量文件"
    );
}

/// 正向：jest 实例钉——`testRunnerNodeArgs` 仅 jest runner 携 `--require` 钩子
/// 路径；vitest runner 零该键。钩子源把测试执行目录以 JSON 字符串嵌入
/// （反斜杠归一 POSIX、空格 / 中文不破坏），只重定向裸 `jest` 请求。
#[test]
fn jest实例钉_仅jest携钩子与源转义() {
    let project = Path::new("/ws/root");
    let suite_cwd = Path::new("/ws/root");
    let mutation_dir = Path::new("/ws/reports/mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    let files = vec!["src/a.ts".to_owned()];

    let jest_config = build_config(
        &segment(suite_cwd, mutation_dir, 0, &files, project, "jest"),
        &report_path,
        true,
    );
    let pin_path = stryker_jest_pin_path(mutation_dir, 0);
    assert_eq!(
        jest_config["testRunnerNodeArgs"],
        serde_json::json!(["--require", to_posix(&pin_path)]),
        "jest runner 以 worker execArgv 预载钩子"
    );

    for framework in ["vitest", "vite-plus"] {
        assert!(
            build_config(
                &segment(suite_cwd, mutation_dir, 0, &files, project, framework),
                &report_path,
                true,
            )
            .get("testRunnerNodeArgs")
            .is_none(),
            "{framework} runner 不注入钩子"
        );
    }

    // 钩子源：基准路径 JSON 化（Windows 反斜杠归一 + 空格 / 中文原样）；只拦
    // 裸 `jest` 与测试环境包加载点的裸包名，其余请求走原解析器。
    let source = jest_pin_hook_source(Path::new("C:\\ws\\工作 区\\jest"));
    let base_marker = "path.join(";
    let start = source.find(base_marker).expect("含 path.join") + base_marker.len();
    let rest = &source[start..];
    let end = rest.find(", 'noop.cjs')").expect("含 noop.cjs 调用");
    let base: String = serde_json::from_str(rest[..end].trim()).expect("基准为合法 JSON 字符串");
    assert_eq!(base, "C:/ws/工作 区/jest", "反斜杠归一 POSIX、空格中文原样");
    assert!(
        source.contains("resolve('jest')"),
        "从测试执行目录解析 jest 实例"
    );
    assert!(
        source.contains("request === 'jest'"),
        "只重定向裸 jest 请求"
    );
    assert!(
        source.contains("Module._resolveFilename"),
        "经 CJS 解析器补丁生效"
    );
    assert!(
        source.contains("catch {}"),
        "解析不到 jest 时零操作（回退默认行为）"
    );
    assert!(
        source.contains("import-jest-environment"),
        "测试环境包加载点以父模块识别"
    );
    assert!(
        source.contains("resolveEnvironmentPackage"),
        "环境包解析走测试执行目录优先的辅助函数"
    );
    assert!(
        source.contains("!request.startsWith('.')") && source.contains("!path.isAbsolute(request)"),
        "只重定向裸包名（相对路径 / 绝对路径请求不动）"
    );
}

/// 正向（行为面）：钩子把测试环境包加载点的裸包名请求解析到**测试执行目录**
/// 的商店（配置显式写出的包名 / Stryker 归一化后的 `jest-environment-*` 同此
/// 路径），sandbox 根里的同名包不被选中；绝对路径请求原样返回。
#[test]
fn jest实例钉_测试环境包从测试cwd解析() {
    if ensure_on_path("node").is_err() {
        return;
    }
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-env-pin-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path();
    let test_cwd = root.join("jest");
    let sandbox = root.join("app");

    let write_package = |dir: &Path, name: &str, main_content: &str| {
        let package_dir = dir.join(name);
        fs::create_dir_all(package_dir.join("build")).expect("建包目录");
        fs::write(
            package_dir.join("package.json"),
            format!(r#"{{ "name": "{name}", "main": "build/index.js" }}"#),
        )
        .expect("写 package.json");
        fs::write(package_dir.join("build").join("index.js"), main_content).expect("写入口");
    };

    // 测试执行目录：jest 实例 + 测试侧环境包（同一商店）
    let test_modules = test_cwd.join("node_modules");
    write_package(
        &test_modules,
        "jest",
        r#"module.exports = { version: "26.6.3" };"#,
    );
    write_package(
        &test_modules,
        "jest-environment-jsdom",
        "module.exports = 'test-store';",
    );
    // sandbox 根：另一份同名包（错误商店诱饵）
    let sandbox_modules = sandbox.join("node_modules");
    write_package(
        &sandbox_modules,
        "jest-environment-jsdom",
        "module.exports = 'sandbox-store';",
    );
    // 模拟 Stryker 的环境加载点（父模块文件名匹配钩子判定）
    let loader = sandbox.join("import-jest-environment.cjs");
    fs::write(
        &loader,
        r#"const path = require('node:path');
module.exports = (name) => require(name);
"#,
    )
    .expect("写假环境加载点");
    fs::write(sandbox.join("local-env.js"), "module.exports = 'local';").expect("写本地环境");

    let pin_path = root.join("pin.cjs");
    fs::write(&pin_path, jest_pin_hook_source(&test_cwd)).expect("写钉文件");

    let script = format!(
        r#"
const loader = require({loader});
const path = require('node:path');
const out = {{
  env: loader('jest-environment-jsdom'),
  local: loader('./local-env.js'),
  absolute: loader(path.join({sandbox}, 'local-env.js')),
}};
console.log(JSON.stringify(out));
"#,
        loader = serde_json::Value::String(to_posix(&loader)),
        sandbox = serde_json::Value::String(to_posix(&sandbox)),
    );
    let output = std::process::Command::new("node")
        .arg("--require")
        .arg(&pin_path)
        .arg("-e")
        .arg(script)
        .current_dir(&sandbox)
        .output()
        .expect("运行 node 行为验证");
    assert!(
        output.status.success(),
        "node 行为验证应成功: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("输出可解析");
    assert_eq!(
        parsed["env"],
        serde_json::json!("test-store"),
        "裸包名请求从测试执行目录商店解析（不落 sandbox 同名包）"
    );
    assert_eq!(
        parsed["local"],
        serde_json::json!("local"),
        "相对路径请求不被重定向"
    );
    assert_eq!(
        parsed["absolute"],
        serde_json::json!("local"),
        "绝对路径请求不被重定向"
    );
}

/// 正向：jest 桶段执行写钉文件——spawn 前落盘于 mutation 目录、config 携
/// `testRunnerNodeArgs` 指向该文件；钩子以测试执行目录（非沙箱根）为解析基准。
#[tokio::test]
async fn jest桶_pin钩子写盘且config引用() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-jest-pin-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path().to_path_buf();
    let sandbox = root.join("app");
    let test_cwd = sandbox.join("jest");
    fs::create_dir_all(&test_cwd).expect("建测试执行目录");
    let mutation_dir = root.join("reports").join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建突变报告目录");

    let window = SpawnWindow::enter("stryker-jest-pin");
    window.install_stryker(&test_cwd);
    window.set_out(STRYKER_SEG_CANNED);
    let report_path = mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);

    let files: Vec<String> = Vec::new();
    let segment = StrykerSegment {
        suite_cwd: &sandbox,
        entry_cwd: &test_cwd,
        mutation_dir: &mutation_dir,
        index: 0,
        files: &files,
        project_root: &root,
        framework: "jest",
        suite_config: None,
        ignore_patterns: None,
    };
    run_suite(
        &segment,
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("假 spawn 段执行应 Ok");

    // 钉文件在盘，基准 = 测试执行目录（与沙箱根分离）
    let pin_path = stryker_jest_pin_path(&mutation_dir, 0);
    let source = fs::read_to_string(&pin_path).expect("jest 钉文件在盘");
    assert!(
        source.contains(&format!("\"{}\"", to_posix(&test_cwd))),
        "钩子以测试执行目录为解析基准: {source}"
    );

    // 临时 config 引用钉文件（worker fork execArgv 预载）
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).expect("config 在盘"))
            .expect("config 可解析");
    assert_eq!(
        config["testRunnerNodeArgs"],
        serde_json::json!(["--require", to_posix(&pin_path)]),
        "config 的 testRunnerNodeArgs 指向钉文件"
    );
}

/// 正向：**入口解析基准与沙箱 cwd 分离**——测试执行目录（依赖所在处）与
/// mutation 沙箱根（LCA，可能高于测试目录）不同时，入口仍从测试目录向上命中，
/// spawn 落在沙箱根（CLI `npx --prefix <suite cwd>` 的两层分工）。
#[tokio::test]
async fn 入口解析用测试cwd_spawn用沙箱cwd() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-stryker-split-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path().to_path_buf();
    let sandbox = root.join("app");
    let test_cwd = sandbox.join("jest");
    fs::create_dir_all(&test_cwd).expect("建测试执行目录");
    let mutation_dir = root.join("reports").join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建突变报告目录");
    // pnpm 虚拟仓 hoist 目录：测试环境包（如 jest-environment-jsdom）只挂这里，
    // 不在 sandbox cwd 的 node_modules 祖先链上
    let hoisted = test_cwd
        .join("node_modules")
        .join(".pnpm")
        .join("node_modules");
    fs::create_dir_all(&hoisted).expect("建 pnpm hoist 目录");

    let window = SpawnWindow::enter("stryker-split");
    window.install_stryker(&test_cwd);
    window.set_out(STRYKER_SEG_CANNED);
    let report_path = mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);

    let files: Vec<String> = Vec::new();
    let segment = StrykerSegment {
        suite_cwd: &sandbox,
        entry_cwd: &test_cwd,
        mutation_dir: &mutation_dir,
        index: 0,
        files: &files,
        project_root: &root,
        framework: "jest",
        suite_config: None,
        ignore_patterns: None,
    };
    run_suite(
        &segment,
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("假 spawn 段执行应 Ok");

    let records = window.records();
    assert_eq!(records.len(), 1, "恰一次假 spawn");
    let entry = test_cwd.join("node_modules/@stryker-mutator/core/bin/stryker.js");
    assert_eq!(
        records[0].argv[1],
        to_posix(&entry),
        "入口从测试 cwd 解析（依赖所在处）"
    );
    let cwd = records[0]
        .cwd
        .clone()
        .expect("spawn cwd 捕获")
        .replace('\\', "/");
    assert_eq!(cwd, to_posix(&sandbox), "spawn cwd = 沙箱根（非测试 cwd）");

    // 依赖解析兜底：安装目录祖先链的 node_modules 与 pnpm hoist 目录进 NODE_PATH
    let node_path = records[0]
        .env
        .iter()
        .find(|(key, _)| key == "NODE_PATH")
        .map(|(_, value)| value.clone())
        .expect("spawn 环境携 NODE_PATH");
    let normalized = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let entries: Vec<String> = std::env::split_paths(std::ffi::OsStr::new(&node_path))
        .map(|path| normalized(&path))
        .collect();
    assert!(
        entries.iter().any(|entry| entry == &normalized(&hoisted)),
        "hoist 目录进 NODE_PATH（测试环境包兜底解析）: {entries:?}"
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry == &normalized(&test_cwd.join("node_modules"))),
        "安装处 node_modules 进 NODE_PATH: {entries:?}"
    );
}

/// 异常：**非零退出 → 输出捕获 + 中断**——假 spawn 可编程非零退出（退出码 3）
/// 且零段报告 → `SegmentFailure::Interrupted` 携退出码与合并输出有界尾部（双时
/// 点②中断面原料）。
#[tokio::test]
async fn 非零退出中断_携退出码与输出尾部捕获() {
    let ws = SpawnWs::new("exit3");
    let files = vec!["app/src/a.test.ts".to_owned()];
    let window = SpawnWindow::enter("stryker-exit");
    window.install_stryker(&ws.suite_cwd);
    window.set_out("stryker harness boom-marker"); // 非 JSON 损坏输出（零段报告面）
    window.set_exit(3);

    let result = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await;
    match result {
        Err(SegmentFailure::Interrupted(message)) => {
            assert!(message.contains("退出码 3"), "携退出码: {message}");
            assert!(
                message.contains("未产出可解析报告"),
                "记因无段报告: {message}"
            );
            assert!(
                message.contains("stryker harness boom-marker"),
                "输出捕获（合并输出有界尾部）: {message}"
            );
        }
        Err(SegmentFailure::Fatal(message)) => {
            panic!("非零退出应 Interrupted 而非 Fatal: {message}")
        }
        Err(SegmentFailure::Cancelled(message)) => {
            panic!("非零退出应 Interrupted 而非 Cancelled: {message}")
        }
        Ok((raw, _, _)) => panic!("零段报告应中断，实际 Ok: {raw}"),
    }

    // 假 spawn 记录面（模板展开同装置承接）
    let records = window.records();
    assert_eq!(records.len(), 1, "恰一次假 spawn");
    assert_eq!(records[0].argv[0], "node");
    assert!(
        records[0]
            .argv
            .get(1)
            .is_some_and(|entry| entry.ends_with("stryker.js")),
        "第二参为本地 Stryker 入口: {:?}",
        records[0].argv
    );
    assert_eq!(records[0].argv.get(2).map(String::as_str), Some("run"));
}

/// 异常：**超时 → 中断不挂死 + pid 回收**——假 spawn 可编程自旋挂起（管道恒
/// 开、读挂起）+ 虚拟时钟推进越过段 spawn 硬超时（`start_paused` + 手动
/// `advance`——子进程管道读挂起时暂停时钟不自动推进，手动推进触发超时臂）→
/// `kill_tree` 强制终止 + `Interrupted` 超时文案 + 目标 pid 消失，墙钟上界断言
/// 不挂死。
#[tokio::test(start_paused = true)]
async fn 超时中断_强制终止且pid消失不挂死() {
    let ws = SpawnWs::new("timeout");
    let window = SpawnWindow::enter("stryker-timeout");
    window.install_stryker(&ws.suite_cwd);
    window.set_sleep(1); // 记录后自旋挂起（stdout/stderr 恒开）
    let pid_file = ws.mutation_dir.join("stryker-timeout-pid.txt");
    window.set_pidfile(&pid_file);

    // 段执行在任务内（主任务负责「等 pid 落盘 → 推进虚拟时钟」的握手）
    let suite_cwd = ws.suite_cwd.clone();
    let mutation_dir = ws.mutation_dir.clone();
    let project_root = ws.root.clone();
    let runner = tokio::spawn(async move {
        let task_files = vec!["app/src/a.test.ts".to_owned()];
        let segment = StrykerSegment {
            suite_cwd: &suite_cwd,
            entry_cwd: &suite_cwd,
            mutation_dir: &mutation_dir,
            index: 0,
            files: &task_files,
            project_root: &project_root,
            framework: "vitest",
            suite_config: None,
            ignore_patterns: None,
        };
        run_suite(
            &segment,
            None,
            foundation::cancel::CancelFlag::never(),
            None,
            None,
        )
        .await
    });
    let pid = wait_pid(&pid_file, Duration::from_secs(60)).await;

    let started = Instant::now();
    tokio::time::advance(Duration::from_millis(SEGMENT_SPAWN_TIMEOUT_MS + 60_000)).await;
    let result = runner.await.expect("段任务应正常结束");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(30),
        "超时中断不挂死（墙钟上界 {elapsed:?}）"
    );
    assert!(
        wait_pid_gone(pid, Duration::from_secs(15)),
        "超时强杀后段进程 pid {pid} 应消失（kill_tree 生效）"
    );
    match result {
        Err(SegmentFailure::Interrupted(message)) => {
            assert!(
                message.contains("Stryker 执行超时（3600 秒）强制终止"),
                "超时中断文案（双时点②即时反馈面）: {message}"
            );
        }
        Err(SegmentFailure::Fatal(message)) => panic!("应超时中断而非 Fatal: {message}"),
        Err(SegmentFailure::Cancelled(message)) => {
            panic!("时钟推进应超时中断而非 Cancelled: {message}")
        }
        Ok((raw, _, _)) => panic!("自旋挂起应超时中断，实际 Ok: {raw}"),
    }
}

// ---------------------------------------------------------------------------
// 取消臂（test-design「mutation/stryker.rs -> stryker_test.rs」节，AC-4 / D13）
// ---------------------------------------------------------------------------

/// 正向（AC-4）：运行中 cancel——自旋假 `node` 运行中置位 → `Cancelled` 文案
///「Stryker 执行已取消」+ 临时 config 已写盘（取消不清理临时面，交由调用方
/// 保留纪律）+ 墙钟上界。
#[tokio::test]
async fn 运行中cancel_段取消变体且临时config保留() {
    let ws = SpawnWs::new("cancel");
    let window = SpawnWindow::enter("stryker-cancel");
    window.install_stryker(&ws.suite_cwd);
    window.set_sleep(1);
    let pid_file = ws.mutation_dir.join("stryker-cancel-pid.txt");
    window.set_pidfile(&pid_file);
    let files = vec!["app/src/add.test.mjs".to_owned()];

    // 段入参以自有路径在任务内重建（TempDir 归测试侧持有——临时面保留断言在
    // 任务结束后仍可观测）
    let mutation_dir = ws.mutation_dir.clone();
    // 任务内用的副本（保留断言仍读测试侧句柄）
    let task_mutation_dir = mutation_dir.clone();
    let suite_cwd = ws.suite_cwd.clone();
    let project_root = ws.root.clone();
    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    let runner = tokio::spawn(async move {
        let segment = StrykerSegment {
            suite_cwd: &suite_cwd,
            entry_cwd: &suite_cwd,
            mutation_dir: &task_mutation_dir,
            index: 0,
            files: &files,
            project_root: &project_root,
            framework: "vitest",
            suite_config: None,
            ignore_patterns: None,
        };
        run_suite(&segment, None, cancel, None, None).await
    });

    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    let started = std::time::Instant::now();
    handle.set();

    let result = runner.await.expect("段任务应正常结束");
    let elapsed = started.elapsed();
    match result {
        Err(SegmentFailure::Cancelled(message)) => {
            assert_eq!(message, "Stryker 执行已取消", "取消文案逐字");
        }
        Err(SegmentFailure::Interrupted(message)) => {
            panic!("置位取消应为 Cancelled，实际 Interrupted: {message}")
        }
        Err(SegmentFailure::Fatal(message)) => {
            panic!("置位取消应为 Cancelled，实际 Fatal: {message}")
        }
        Ok((raw, _, _)) => panic!("取消应中断，实际 Ok: {raw}"),
    }
    assert!(
        mutation_dir.exists(),
        "取消不清理临时面（config / sandbox 保留，交由调用方纪律）"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(20),
        "取消秒级收敛（墙钟 {elapsed:?}）"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "取消强杀后段进程 pid {pid} 应消失（kill_tree 生效）"
    );
}

/// 正向（AC-4 / D4）：已置位 cancel 的入口短路——临时 config 已写盘但进程未
/// 拉起（假 `node` 零记录），直接 `Cancelled("Stryker 执行已取消")`。
#[tokio::test]
async fn 已置位cancel_入口短路零spawn且临时config在位() {
    let ws = SpawnWs::new("cancel-pre");
    let window = SpawnWindow::enter("stryker-cancel-pre");
    window.install_stryker(&ws.suite_cwd);
    let files = vec!["app/src/add.test.mjs".to_owned()];

    let cancel = foundation::cancel::CancelFlag::never();
    cancel.handle().set();
    let result = run_suite(&ws.segment(&files), None, cancel, None, None).await;

    match result {
        Err(SegmentFailure::Cancelled(message)) => {
            assert_eq!(message, "Stryker 执行已取消", "取消文案逐字");
        }
        Err(SegmentFailure::Interrupted(message)) => {
            panic!("已置位 cancel 应为 Cancelled，实际 Interrupted: {message}")
        }
        Err(SegmentFailure::Fatal(message)) => {
            panic!("已置位 cancel 应为 Cancelled，实际 Fatal: {message}")
        }
        Ok((raw, _, _)) => panic!("已置位 cancel 应中断，实际 Ok: {raw}"),
    }
    assert!(
        window.records().is_empty(),
        "入口短路零 spawn（取消不拉起 node）"
    );
    assert!(
        ws.mutation_dir
            .join("mutation-stryker-seg-0.conf.json")
            .is_file(),
        "临时 config 已写盘（写盘先于 spawn，取消不清理临时面）"
    );
}

// ---------------------------------------------------------------------------
// 合并流与大输出（test-design「mutation/stryker.rs -> stryker_test.rs」节「合并流与
// 大输出 | 边界 | 双管道各 >64 KiB → `output` 全长「stdout ++ stderr」逐字节 |
// 表驱动（2 形态：空 / 大块）」）：`Completed` 臂的合并输出面（`stdout` 前缀 +
// `stderr` 后缀）经段中断错误文案（`exec::ProcessOutput` 的输出末尾段——行数
// ≤ 50 时不截断）逐字节观测。
// ---------------------------------------------------------------------------

/// 边界（表驱动 2 形态）：段合并输出的「空」与「大块」两形态——空 → 裸 head
/// （无尾部段）；双管道各 >64 KiB → `output` 全长「stdout ++ stderr」逐字节
/// （零丢字节、零重排、零截断），且并发排水不互锁（墙钟上界）。
#[tokio::test]
async fn 合并流与大输出_双管道大块逐字节() {
    let files = vec!["app/src/a.test.ts".to_owned()];

    // 形态一：双空输出（非零退出且无段报告 → 合并输出为空 → 裸 head）
    {
        let ws = SpawnWs::new("merge-empty");
        let window = SpawnWindow::enter("stryker-merge-empty");
        window.install_stryker(&ws.suite_cwd);
        window.set_exit(1);

        let result = tokio::time::timeout(
            Duration::from_secs(60),
            run_suite(
                &ws.segment(&files),
                None,
                foundation::cancel::CancelFlag::never(),
                None,
                None,
            ),
        )
        .await
        .expect("空输出形态不应挂死（墙钟上界 60s）");
        match result {
            Err(SegmentFailure::Interrupted(message)) => {
                assert_eq!(
                    message, "Stryker 执行失败（退出码 1，未产出可解析报告）",
                    "空输出 → 裸 head（无「错误信息」/「输出末尾」段）"
                );
            }
            Err(SegmentFailure::Fatal(message)) => {
                panic!("非零退出应 Interrupted 而非 Fatal: {message}")
            }
            Err(SegmentFailure::Cancelled(message)) => {
                panic!("非零退出应 Interrupted 而非 Cancelled: {message}")
            }
            Ok((raw, _, _)) => panic!("零段报告应中断，实际 Ok: {raw}"),
        }
        assert_eq!(window.records().len(), 1, "空形态恰一次假 spawn");
    }

    // 形态二：双管道各 >64 KiB（单路一行超管道缓冲——顺序读会互锁/丢字节）
    {
        // 管道缓冲上限 64 KiB：单路 70_000 字节显著越过
        const BIG: usize = 70_000;
        let stdout_line = "S".repeat(BIG);
        let stderr_line = "E".repeat(BIG);

        let ws = SpawnWs::new("merge-big");
        let window = SpawnWindow::enter("stryker-merge-big");
        window.install_stryker(&ws.suite_cwd);
        window.set_out(&format!("{stdout_line}\n"));
        window.set_err(&format!("{stderr_line}\n"));
        window.set_exit(101);

        let started = Instant::now();
        let result = tokio::time::timeout(
            Duration::from_secs(60),
            run_suite(
                &ws.segment(&files),
                None,
                foundation::cancel::CancelFlag::never(),
                None,
                None,
            ),
        )
        .await
        .expect("双管道大块输出不应互锁（并发排水，墙钟上界 60s）");
        let elapsed = started.elapsed();

        let message = match result {
            Err(SegmentFailure::Interrupted(message)) => message,
            Err(SegmentFailure::Fatal(message)) => {
                panic!("非零退出应 Interrupted 而非 Fatal: {message}")
            }
            Err(SegmentFailure::Cancelled(message)) => {
                panic!("非零退出应 Interrupted 而非 Cancelled: {message}")
            }
            Ok((raw, _, _)) => panic!("零段报告应中断，实际 Ok: {raw}"),
        };
        // 行数 = 2 ≤ 50 → 输出末尾段逐字全量（逐字节等值即「不丢字节」）
        let expected = format!(
            "Stryker 执行失败（退出码 101，未产出可解析报告）\n输出末尾（50 行）：\n{stdout_line}\n{stderr_line}"
        );
        assert_eq!(
            message, expected,
            "output = 「stdout 前缀 + stderr 后缀」全长逐字节（两路各 {BIG} 字节）"
        );
        assert_eq!(
            message.len(),
            expected.len(),
            "输出全量在案（零截断：stdout {BIG} + stderr {BIG} + head 段）"
        );
        assert!(
            elapsed < Duration::from_secs(40),
            "双管道并发排水不互锁（墙钟 {elapsed:?}）"
        );
        assert_eq!(window.records().len(), 1, "大块形态恰一次假 spawn");
    }
}

/// 正向（AC-2）：零重试——`node` 输出含瞬态签名（`resource busy or locked`）+
/// `exit 1` → 段尝试次数恰 1（假 spawn 记录仅一条）、分流仍为 `Interrupted`
///（段层 `RetryPolicy::none()`：签名命中不追加尝试）。
#[tokio::test]
async fn 输出含瞬态签名不触发段重试() {
    let ws = SpawnWs::new("no-retry");
    let window = SpawnWindow::enter("stryker-no-retry");
    window.install_stryker(&ws.suite_cwd);
    window.set_out("Error: resource busy or locked");
    window.set_exit(1);

    let files = vec!["app/src/a.ts".to_owned()];
    let result = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await;

    assert!(
        matches!(result, Err(SegmentFailure::Interrupted(_))),
        "签名命中不改变分流（仍 Interrupted）: {result:?}"
    );
    assert_eq!(
        window.records().len(),
        1,
        "段层零重试：签名命中也不追加尝试（spawn 恰 1 次）"
    );
}

// ---------------------------------------------------------------------------
// 段执行体的 live 形参（`RunOptions.live` 透传面）：缺省 `None` 时报告树
// `reports/<slot>/exec-outputs/` **零新增**——记录生命周期（`begin` / `commit`）
// 归 `execute` 单点。
// ---------------------------------------------------------------------------

/// 正向：`live: Some(..)` 与 `on_command` 透传——段执行体把 tee 口交给
/// `run_shell`（假 spawn 的 stdout 落进 sink），并在 spawn 前恰一次回吐展开后的
/// 命令串；返回值第三位 = 本次 spawn 的合并输出（stdout 前缀 + stderr 后缀）。
#[tokio::test]
async fn live透传_字节落sink且命令回吐恰一次() {
    let ws = SpawnWs::new("live");
    let files = vec!["app/src/a.test.ts".to_owned()];
    let window = SpawnWindow::enter("stryker-live");
    window.install_stryker(&ws.suite_cwd);
    // 假执行体的 stdout 源同时充当段报告源（`FAKE_SPAWN_REPORT` 拷贝同内容到
    // 报告路径）——故以合法报告体作输出面，断言取其中的文本片段
    window.set_out(STRYKER_SEG_CANNED);
    window.set_report(&ws.mutation_dir.join("mutation-seg-0.json"));

    // 段层构造面是 crate 内的 `LiveExec::sink`；此处以真实 `LiveExec` 取 sink，
    // 顺带验证「先建文件再写字节」的落盘契约
    let live = exec::LiveExec::begin(
        &ws.root,
        "demo-change",
        foundation::layout::ReportSlot::Test,
    )
    .expect("建 live 记录");
    let commands: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let on_command = |command: &str| {
        commands
            .lock()
            .expect("命令记录锁不可中毒")
            .push(command.to_owned());
    };

    let (_, _, output) = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        Some(live.sink()),
        Some(&on_command),
    )
    .await
    .expect("假 spawn 段执行应 Ok");

    let log = fs::read_to_string(live.log_path()).expect("live 记录已落盘");
    assert!(
        log.contains("\"totalMutants\": 10"),
        "sink 收到假 spawn 字节: {log}"
    );
    assert_eq!(
        String::from_utf8_lossy(&output),
        log,
        "返回的合并输出与 live tee 到的字节一致（stdout 前缀 + stderr 后缀）"
    );
    let recorded = commands.lock().expect("命令记录锁不可中毒").clone();
    assert_eq!(recorded.len(), 1, "命令回吐恰一次");
    assert!(
        recorded[0].starts_with("node \"") && recorded[0].contains(" run \""),
        "命令串 = node 直启形态: {}",
        recorded[0]
    );
}

/// 报告树文件名词表（相对路径排序——「零新增」的稳定快照面）。
fn tree_names(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            out.push(relative.to_string_lossy().replace('\\', "/"));
            if path.is_dir() {
                walk(&path, root, out);
            }
        }
    }
    let mut names = Vec::new();
    walk(root, root, &mut names);
    names.sort();
    names
}

/// 正向：**端到端跑通 + 段执行体零记录面**——假 `node` 直写段报告（`jsonReporter`
/// 面）→ 段执行 `Ok` 且载荷为 canned 原样；`live: None`（缺省调用形态）下报告树
/// （`reports/test/<planId>/`）与兄弟槽位 `exec-outputs/` 均不新建、`mutation/`
/// 内零 `.log` / `.cmd` 新增（记录生命周期归 `execute` 单点）。
#[tokio::test]
async fn 端到端跑通且段执行体零exec_outputs() {
    let ws = SpawnWs::new("no-live");
    let files = vec!["app/src/a.test.ts".to_owned()];
    let window = SpawnWindow::enter("stryker-no-live");
    window.install_stryker(&ws.suite_cwd);
    window.set_out(STRYKER_SEG_CANNED);
    let report_path = ws.mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);
    let report_root = ws.mutation_dir.parent().expect("报告树根").to_path_buf();
    let before = tree_names(&report_root);

    let (raw, _, _) = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("假 spawn 段执行应 Ok");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("段报告可解析");
    assert_eq!(
        parsed["metrics"]["killed"], 9,
        "段报告 = canned 原样（跑通）"
    );
    assert_eq!(window.records().len(), 1, "恰一次假 spawn");

    assert!(
        !report_root.join("exec-outputs").exists(),
        "Stryker 段零 live 记录面（{} 不应新建）",
        report_root.join("exec-outputs").display()
    );
    let slot_root = report_root.parent().expect("槽位根（reports/test）");
    assert!(
        !slot_root.join("baseline").join("exec-outputs").exists(),
        "兄弟槽位亦零 exec-outputs"
    );
    let after = tree_names(&report_root);
    let added: Vec<&String> = after.iter().filter(|name| !before.contains(name)).collect();
    assert!(
        added
            .iter()
            .all(|name| !name.ends_with(".log") && !name.ends_with(".cmd")),
        "报告树零 .log / .cmd 新增（实际新增: {added:?}）"
    );
}

/// 边界：**写操作幂等**——同一 `mutation_dir` / 同一段序（index 0）连续两次段执行
/// → 临时 config 按**同一路径**覆写为等价内容（零残留累积、不产生第二份 config）、
/// 报告路径逐次重写为当次权威（摘除后重跑即重建）。`live: None` 在两次执行中都未
/// 改道输出，故报告树亦零 `.log` / `.cmd` 新增。
#[tokio::test]
async fn 同段两跑幂等_临时config同路径覆写且零残留() {
    let ws = SpawnWs::new("idempotent");
    let files = vec!["app/src/a.test.ts".to_owned()];
    let window = SpawnWindow::enter("stryker-idempotent");
    window.install_stryker(&ws.suite_cwd);
    window.set_out(STRYKER_SEG_CANNED);
    let report_path = ws.mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);
    let config_path = ws.mutation_dir.join("mutation-stryker-seg-0.conf.json");

    let (first, _, _) = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("首跑应 Ok");
    let config_first = fs::read(&config_path).expect("首跑临时 config 在盘");
    let report_first = fs::read(&report_path).expect("首跑段报告在盘");
    let tree_first = tree_names(&ws.mutation_dir);

    // 报告面摘除（真实工具每次运行重建段报告）——第二跑必须重建为当次权威
    fs::remove_file(&report_path).expect("摘除首跑段报告");
    assert!(!report_path.exists(), "摘除后段报告不在盘");

    let (second, _, _) = run_suite(
        &ws.segment(&files),
        None,
        foundation::cancel::CancelFlag::never(),
        None,
        None,
    )
    .await
    .expect("同段再跑应 Ok");
    assert_eq!(
        second, first,
        "两次载荷同源（当次权威 = 同一 canned 段报告）"
    );
    assert_eq!(
        fs::read(&config_path).expect("第二跑临时 config 同路径在盘"),
        config_first,
        "临时 config 按同一路径覆写为等价内容（同 index → 同路径）"
    );
    assert_eq!(
        fs::read(&report_path).expect("第二跑段报告在盘"),
        report_first,
        "报告路径逐次重写为当次权威（摘除后重建）"
    );

    let configs: Vec<String> = tree_names(&ws.mutation_dir)
        .into_iter()
        .filter(|name| name.ends_with(".conf.json"))
        .collect();
    assert_eq!(
        configs,
        vec!["mutation-stryker-seg-0.conf.json".to_owned()],
        "只存在一份临时 config（不产生第二份）"
    );
    assert_eq!(
        tree_names(&ws.mutation_dir),
        tree_first,
        "报告目录零残留累积（两次执行后条目面同值）"
    );
    assert_eq!(
        window.records().len(),
        2,
        "两次各 spawn 一次（段层零重试：幂等由覆写承载，不靠追加）"
    );
    assert!(
        !ws.mutation_dir.join("exec-outputs").exists(),
        "两次执行均零 live 记录面（无 exec-outputs 目录）"
    );
}

// ---------------------------------------------------------------------------
// `estimate_mutants()`：突变体估算口径（行数 × `MUTANTS_PER_LINE`）
// ---------------------------------------------------------------------------

/// 估算夹具工作区（零 spawn、零写盘副作用——只读盘计行）。
fn estimate_workspace(tag: &str) -> TempDir {
    tempfile::Builder::new()
        .prefix(&format!("checks-mutation-estimate-{tag}-"))
        .tempdir()
        .expect("创建临时 workspace 失败")
}

/// 落一份 N 行文件（`str::lines()` 口径）。
fn write_lines(root: &Path, relative: &str, lines: usize) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录");
    fs::write(&path, "line\n".repeat(lines)).expect("写行文件");
}

/// 正向：多文件按行数求和 × 密度——[10 行, 5 行] → 15 × 0.6 = 9.0（与 `run_suite`
/// 原内联公式逐位相等）。
#[test]
fn estimate_mutants_多文件按总行数乘密度() {
    let tmp = estimate_workspace("multi");
    let root = tmp.path();
    write_lines(root, "app/src/a.ts", 10);
    write_lines(root, "app/src/b.ts", 5);
    let files = vec!["app/src/a.ts".to_owned(), "app/src/b.ts".to_owned()];

    assert_eq!(estimate_mutants(root, &files), 9.0, "15 行 × 0.6 = 9.0");
}

/// 边界：空清单 → 0.0；单文件 1 行 → 0.6。
#[test]
fn estimate_mutants_空清单与单文件() {
    let tmp = estimate_workspace("empty-single");
    let root = tmp.path();
    write_lines(root, "app/src/one.ts", 1);

    assert_eq!(estimate_mutants(root, &[]), 0.0, "空清单 → 0.0");
    assert_eq!(
        estimate_mutants(root, &["app/src/one.ts".to_owned()]),
        0.6,
        "单文件 1 行 → 0.6"
    );
}

/// 边界：空文件 / 仅换行 / 无尾换行——按 `str::lines()` 口径计行（0 / 1 / 1）。
#[test]
fn estimate_mutants_空文件与仅换行与无尾换行按lines口径计行() {
    let tmp = estimate_workspace("line-shapes");
    let root = tmp.path();
    fs::create_dir_all(root.join("app/src")).expect("建源码目录");
    fs::write(root.join("app/src/empty.ts"), "").expect("写空文件");
    fs::write(root.join("app/src/newline.ts"), "\n").expect("写仅换行文件");
    fs::write(root.join("app/src/no-trailing.ts"), "x").expect("写无尾换行文件");

    assert_eq!(
        estimate_mutants(root, &["app/src/empty.ts".to_owned()]),
        0.0,
        "空文件 0 行"
    );
    assert_eq!(
        estimate_mutants(root, &["app/src/newline.ts".to_owned()]),
        0.6,
        "仅换行按 lines() 计 1 行"
    );
    assert_eq!(
        estimate_mutants(root, &["app/src/no-trailing.ts".to_owned()]),
        0.6,
        "无尾换行按 lines() 计 1 行"
    );
}

/// 边界：阈值边界——5000 行 → 3000.0（不误判超限）、5001 行 → 3000.6（判超限）。
#[test]
fn estimate_mutants_阈值边界五千与五千零一行() {
    let tmp = estimate_workspace("threshold");
    let root = tmp.path();
    write_lines(root, "app/src/at.ts", 5000);
    write_lines(root, "app/src/over.ts", 5001);

    let at = estimate_mutants(root, &["app/src/at.ts".to_owned()]);
    assert_eq!(at, 3000.0, "5000 行 → 3000.0（恰等于阈值）");
    assert!(
        at <= 3000.0,
        "3000.0 不误判超限（模块展开判据为严格 `> 3000.0`）"
    );

    let over = estimate_mutants(root, &["app/src/over.ts".to_owned()]);
    assert!(
        (over - 3000.6).abs() < 1e-9,
        "5001 行 → 3000.6，实得 {over}"
    );
    assert!(over > 3000.0, "3000.6 判超限");
}

/// 异常：清单含不在盘文件 → 该文件不计行、不 panic；其余照算、零副作用。
#[test]
fn estimate_mutants_不在盘文件不计行() {
    let tmp = estimate_workspace("missing");
    let root = tmp.path();
    write_lines(root, "app/src/a.ts", 10);
    let before = fs::read(root.join("app/src/a.ts")).expect("源文件在盘");

    let estimate = estimate_mutants(
        root,
        &["app/src/missing.ts".to_owned(), "app/src/a.ts".to_owned()],
    );
    assert_eq!(estimate, 6.0, "缺失文件不计行，10 行照算 → 6.0");
    assert_eq!(
        fs::read(root.join("app/src/a.ts")).expect("源文件在盘"),
        before,
        "零副作用（源文件字节零变化）"
    );
}

/// 异常：清单含目录路径 → 该目录不计行、不 panic；其余照算、零副作用。
#[test]
fn estimate_mutants_目录路径不计行() {
    let tmp = estimate_workspace("dir-entry");
    let root = tmp.path();
    write_lines(root, "app/src/a.ts", 10);
    fs::create_dir_all(root.join("app/empty-dir")).expect("建空目录");
    let before = fs::read(root.join("app/src/a.ts")).expect("源文件在盘");

    let estimate = estimate_mutants(
        root,
        &["app/empty-dir/".to_owned(), "app/src/a.ts".to_owned()],
    );
    assert_eq!(estimate, 6.0, "目录不计行，10 行照算 → 6.0");
    assert_eq!(
        fs::read(root.join("app/src/a.ts")).expect("源文件在盘"),
        before,
        "零副作用"
    );
}

/// 异常：清单含不可读文件（其余可读）→ 该文件不计行、不 panic；其余照算、零副作用。
#[test]
fn estimate_mutants_不可读文件不计行() {
    let tmp = estimate_workspace("unreadable");
    let root = tmp.path();
    write_lines(root, "app/src/a.ts", 10);
    let before = fs::read(root.join("app/src/a.ts")).expect("源文件在盘");
    // 路径内嵌 NUL：两平台皆不可读（读盘恒 Err）——「不可读文件」的确定性替身
    let unreadable = "app/src/bad\u{0}.ts".to_owned();

    let estimate = estimate_mutants(root, &[unreadable, "app/src/a.ts".to_owned()]);
    assert_eq!(estimate, 6.0, "不可读文件不计行，10 行照算 → 6.0");
    assert_eq!(
        fs::read(root.join("app/src/a.ts")).expect("源文件在盘"),
        before,
        "零副作用"
    );
}

/// 异常：清单全部为不可读文件 → 返回 0.0（不计行、不 panic）；零副作用。
#[test]
fn estimate_mutants_全部不可读返回零() {
    let tmp = estimate_workspace("all-unreadable");
    let root = tmp.path();
    let unreadable = vec![
        "app/src/bad\u{0}.ts".to_owned(),
        "app/src/worse\u{0}.tsx".to_owned(),
    ];

    assert_eq!(
        estimate_mutants(root, &unreadable),
        0.0,
        "全不可读 → 0.0（不 panic）"
    );
    assert!(
        fs::read_dir(root).expect("工作区可读").next().is_none(),
        "零副作用（零写盘：工作区仍为空）"
    );
}

/// 边界：超大清单（100 文件各 10 行）→ 线性求和 1000 行 × 0.6 = 600.0。
#[test]
fn estimate_mutants_超大清单线性求和() {
    let tmp = estimate_workspace("large");
    let root = tmp.path();
    let mut files: Vec<String> = Vec::new();
    for index in 0..100 {
        let relative = format!("app/src/f{index:03}.ts");
        write_lines(root, &relative, 10);
        files.push(relative);
    }

    assert_eq!(
        estimate_mutants(root, &files),
        600.0,
        "100 文件 × 10 行 = 1000 行 × 0.6 = 600.0"
    );
}

/// 回归：密度常量锚定——`MUTANTS_PER_LINE == 0.6`（口径不变；`run_suite` 超时
/// 估算与模块展开阈值判定共用同一函数同一口径）。
#[test]
fn MUTANTS_PER_LINE_密度常量锚定与单点复用() {
    assert_eq!(MUTANTS_PER_LINE, 0.6, "js 族单文件行数密度 0.6");

    let tmp = estimate_workspace("density");
    let root = tmp.path();
    write_lines(root, "app/src/a.ts", 100);
    let estimate = estimate_mutants(root, &["app/src/a.ts".to_owned()]);
    assert_eq!(
        estimate,
        100.0 * MUTANTS_PER_LINE,
        "估算口径 = 行数 × MUTANTS_PER_LINE（单点复用）"
    );
    assert_eq!(estimate, 60.0, "100 行 → 60.0 突变体");
}
