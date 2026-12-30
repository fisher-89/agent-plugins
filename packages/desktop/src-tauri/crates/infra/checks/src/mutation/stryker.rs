use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use exec::SystemCommand;
use foundation::cancel::CancelFlag;

use super::report::{self, stryker_incremental_path, to_posix, STRYKER_TMP_DIR_NAME};
use super::{stryker_concurrency, SegmentFailure, SEGMENT_SPAWN_TIMEOUT_MS};

/// Stryker 单次执行的 spawn 硬超时**下限**（零文件 / 取不到单轮耗时时退回本值）。
const SPAWN_TIMEOUT_MS: u64 = SEGMENT_SPAWN_TIMEOUT_MS;

/// 单突变体测试耗时占单轮测试的比例：`coverageAnalysis: perTest` 下每个突变体
/// 只跑覆盖它的测试子集，平均约一成。
///
/// **业界通用值，不按仓库 calibrate**：perTest 的「覆盖子集规模」由测试与源码的
/// 覆盖关系决定，与仓库大小无关；改动本值只会让护栏变宽或变窄，不影响判定。
const PER_MUTANT_TEST_RATIO: f64 = 0.1;

/// js 族单文件行数密度（突变体 / 源码行）。
///
/// **业界通用值，不按仓库 calibrate**：Stryker 的突变是表达式级（条件取反、算术
/// 替换、字面量替换），密度由语法形态决定而非项目规模。本仓历史实测 0.603
/// （`stryker-mutation-cwd-lca`：3 文件 1243 行 → 750 个），与通用值吻合。
///
/// Stryker 无 `--list` 等价物，本密度是突变数的唯一可用来源；模块级突变范围展开
/// 的阈值判定复用同一口径（[`estimate_mutants`]）。
const MUTANTS_PER_LINE: f64 = 0.6;

/// 桌面内置 sandbox 排除面（恒注入，先于 workspace 定制项）：变更语料
/// （`openspec/`，archive 报告树可达数万文件）与架构域（`.dev-team/`）不属于
/// 被测代码树，复制进 sandbox 只增建置成本。
const DEFAULT_IGNORE_PATTERNS: [&str; 2] = ["openspec", ".dev-team"];

/// 突变体估算：清单内文件总行数 × [`MUTANTS_PER_LINE`]（读不到的文件不计行）。
///
/// 口径单点：Stryker 超时估算与模块级突变范围展开的阈值判定共用本函数。
pub(crate) fn estimate_mutants(project_root: &Path, files: &[String]) -> f64 {
    let total_lines: usize = files
        .iter()
        .filter_map(|file| std::fs::read_to_string(project_root.join(file)).ok())
        .map(|source| source.lines().count())
        .sum();
    total_lines as f64 * MUTANTS_PER_LINE
}

/// Stryker 单次执行的 spawn 硬超时。
///
/// 与 cargo-mutants 不同，Stryker **没有编译阶段**，单突变体的成本只由「覆盖它的
/// 测试子集」决定（`coverageAnalysis: perTest` 默认开着），不存在「每突变体撞满
/// per-mutant 超时」那种可折算的最坏上界。故按通用比例估算：
///
/// `超时 = max(下限, (单轮测试 + 突变体数 × 单轮测试 × PER_MUTANT_TEST_RATIO) × 2 × 1000)`
///
/// 单轮测试耗时取同 plan 的 test-execution `report.json` 的 `duration_ms`（那是
/// 一次真实全量测试的墙钟）；取不到时退回固定下限。
fn estimate_timeout_ms(mutants: f64, round_duration_ms: Option<f64>) -> u64 {
    let Some(round_ms) = round_duration_ms.filter(|value| *value > 0.0) else {
        return SPAWN_TIMEOUT_MS;
    };
    let estimated = (round_ms + mutants * round_ms * PER_MUTANT_TEST_RATIO) * 2.0;
    if !estimated.is_finite() || estimated <= 0.0 {
        return SPAWN_TIMEOUT_MS;
    }
    (estimated as u64).max(SPAWN_TIMEOUT_MS)
}

/// Windows 上补探测的可执行后缀（PATHEXT 主干；与 cmd 搜索口径一致——镜像
/// `testexec::runner` 的私有实现，不改其可见性）。
#[cfg(target_os = "windows")]
const WINDOWS_EXE_EXTS: [&str; 4] = [".com", ".exe", ".bat", ".cmd"];

/// Stryker 段执行入参（sandbox 共享面与段标识全显式——各段仅 `index` / `files`
/// / 报告落位不同，其余恒同）。
pub(crate) struct StrykerSegment<'a> {
    /// spawn cwd（mutation 沙箱根；`mutate` / `configFile` 的相对基准）
    pub suite_cwd: &'a Path,
    /// 入口 / 工具链 / jest 实例钉解析基准（测试执行目录；与沙箱根分离——
    /// LCA 可能高于它）
    pub entry_cwd: &'a Path,
    /// 突变报告子树（临时 config / 共享 sandbox / 段报告落位）
    pub mutation_dir: &'a Path,
    /// 段序号
    pub index: usize,
    /// 段清单（项目根相对 POSIX）
    pub files: &'a [String],
    /// 清单绝对化基准（workspace 根）
    pub project_root: &'a Path,
    /// 测试框架（jest / vitest / vite-plus）
    pub framework: &'a str,
    /// 框架配置文件（suite `tests[].config` 绝对路径；未设为 `None`）
    pub suite_config: Option<&'a Path>,
    /// workspace 定制 sandbox 排除面（`tests[].mutation.ignore_patterns`；
    /// 追加在内置 `openspec` / `.dev-team` 排除项之后——Stryker 规则按序生效、
    /// 后到者优先，workspace 可覆盖内置项；`None` 时仅内置项）
    pub ignore_patterns: Option<&'a [String]>,
}

/// 段执行：jest 实例钉文件写盘（仅 jest runner；见 [`jest_pin_hook_source`]）→
/// 临时 config 写盘（`mutate` = 段清单、`tempDirName` = 共享 sandbox 全段共用、
/// `testRunnerNodeArgs` = 钉文件预载、`concurrency` = 半 CPU）→ 本地
/// `@stryker-mutator/core` 入口经 `node <entry> run <config>` 直启（不经 npx——
/// npx 对 pnpm sh shim 的裸名解析会把基于 cwd 的 `../@stryker-mutator/core` 指到
/// 错误的祖先目录）→
/// `exec::run_shell` 执行（超时 / 双管道 / 进程树击杀 / 取消单点驻 exec；spawn
/// 环境补 pnpm hoist 点的 `NODE_PATH` 兜底，见 [`node_path_env`]）→ 读回段原始
/// 报告（jsonReporter 直写段报告路径）。sandbox 清理归编排面（复用未命中时清上
/// 一轮、完整收束后清本轮；段间零清理）。
///
/// **入口解析基准与 spawn cwd 分离**：入口从测试执行目录（`entry_cwd`，依赖
/// 所在处）向上解析，spawn 却落在 `suite_cwd`（sandbox 根，可能高于测试目录）——
/// 对应 CLI `npx --prefix <suite cwd>` 的两层分工。node 版本锚定同用测试目录
/// （工具链版本文件在测试侧祖先链上）。
pub(crate) async fn run_suite(
    segment: &StrykerSegment<'_>,
    round_duration_ms: Option<f64>,
    cancel: CancelFlag,
    live: Option<exec::LiveSink>,
    on_command: Option<&(dyn Fn(&str) + Sync)>,
) -> Result<(String, bool, Vec<u8>), SegmentFailure> {
    // 程序解析前置（E5：node / 本地 Stryker 入口不可达显式 Err——壳会吞缺失
    // 程序，先查 PATH / node_modules）
    ensure_on_path("node").map_err(SegmentFailure::Fatal)?;
    let stryker_entry = resolve_stryker_entry(segment.entry_cwd).map_err(SegmentFailure::Fatal)?;
    let node_path = node_path_env(segment.entry_cwd);

    // jest 实例钉：worker 内把裸 `jest` 的解析结果钉到测试执行目录那份（与
    // config 钉定的 testEnvironment 汇合）；解析不到时钩子零操作。
    if test_runner(segment.framework) == "jest" {
        let pin_path = report::stryker_jest_pin_path(segment.mutation_dir, segment.index);
        let pin_source = jest_pin_hook_source(segment.entry_cwd);
        std::fs::write(&pin_path, &pin_source).map_err(|error| {
            SegmentFailure::Fatal(format!(
                "Stryker jest 解析钉文件写盘失败 {}: {error}",
                to_posix(&pin_path)
            ))
        })?;
    }

    // 突变数估算：文件总行数 × 密度（Stryker 无 `--list` 等价物，只能靠密度）。
    let estimated_mutants = estimate_mutants(segment.project_root, segment.files);
    let spawn_timeout_ms = estimate_timeout_ms(estimated_mutants, round_duration_ms);

    let report_path = report::segment_report_path(segment.mutation_dir, segment.index);
    let config_path = segment
        .mutation_dir
        .join(report::stryker_config_name(segment.index));
    let incremental = prepare_incremental_file(segment);
    let config = build_config(segment, &report_path, incremental);
    let config_json = serde_json::to_string_pretty(&config)
        .map_err(|error| SegmentFailure::Fatal(format!("Stryker config 序列化失败: {error}")))?;
    std::fs::write(&config_path, &config_json).map_err(|error| {
        SegmentFailure::Fatal(format!(
            "Stryker 临时 config 写盘失败 {}: {error}",
            to_posix(&config_path)
        ))
    })?;

    // 命令文本单点：同一份既喂 shell，也用于 `.cmd` sidecar 展示（面板「最上方
    // 显示执行的命令」面）——两处不可能漂移。入口为绝对路径，shell 不再经
    // npx / `.bin` shim 解析（pnpm sh shim 的裸名 basedir 缺陷不可达）。
    let command = format!(
        "node \"{}\" run \"{}\"",
        to_posix(&stryker_entry),
        to_posix(&config_path)
    );
    if let Some(on_command) = on_command {
        on_command(&command);
    }
    let run = exec::run_shell(
        SystemCommand::script(&command).with_node_version(segment.entry_cwd),
        exec::RunOptions {
            cwd: Some(segment.suite_cwd.to_path_buf()),
            env: node_path,
            timeout: Duration::from_millis(spawn_timeout_ms),
            cancel,
            // 突变面零重试（同 cargo-mutants 口径）
            retry: exec::RetryPolicy::none(),
            // 运行中 tee：进程未结束即可读（收口时同 id 覆盖为权威内容）
            live,
        },
    )
    .await;
    // 被杀两臂（超时 / 取消）同样交回已收字节：面板可读部分输出优于空面
    let merge_output = |report: exec::RunReport| {
        let mut output = report.stdout;
        output.extend_from_slice(&report.stderr);
        output
    };
    let (exit_code, output) = match run {
        Err(exec::RunError::Spawn(error)) => {
            return Err(SegmentFailure::Fatal(format!(
                "Stryker 命令拉起失败: {error}"
            )));
        }
        Err(exec::RunError::Wait(error)) => {
            return Err(SegmentFailure::Fatal(format!(
                "Stryker 段执行等待失败: {error}"
            )));
        }
        // 超时：整树已杀 + 收尸完成。Stryker 无增量成果文件（报告只在正常退出时
        // 由 jsonReporter 写），故无部分成果可回读——直接走中断面。
        Ok(report) if report.outcome == exec::RunOutcome::TimedOut => {
            return Err(SegmentFailure::Interrupted(format!(
                "Stryker 执行超时（{} 秒）强制终止",
                spawn_timeout_ms / 1000
            )));
        }
        // 取消：中断面（MUST NOT 走 Fatal——不把用户停止呈现为环境损坏）
        Ok(report) if report.outcome == exec::RunOutcome::Cancelled => {
            return Err(SegmentFailure::Cancelled("Stryker 执行已取消".to_owned()));
        }
        Ok(report) => (report.exit_code, merge_output(report)),
    };

    // 报告为权威：在位且可解析 → 完成（工具以非零退出表达未达标等语义不中断）；
    // 缺失 / 损坏 → 中断（错误摘要 + 输出尾部，即时反馈面）
    match std::fs::read_to_string(&report_path) {
        Ok(raw) if serde_json::from_str::<serde_json::Value>(&raw).is_ok() => {
            Ok((raw, false, output))
        }
        _ => Err(SegmentFailure::Interrupted(segment_failure_message(
            exit_code, &output,
        ))),
    }
}

/// 上一轮过程产物清场（sandbox `_stryker-tmp/` + 临时 config + jest 实例钉；
/// 报告工件不触碰）。
///
/// 调用点由编排面收窄——复用命中零 spawn MUST NOT 调用；完整收束后同一函数
/// 再清本轮产物，失败 / 中断 / 取消面保留证据。
pub(crate) fn cleanup_stale_artifacts(mutation_dir: &Path) {
    report::cleanup_stryker_artifacts(mutation_dir);
}

/// 执行失败面（非零退出 / 无报告；错误信息 + 输出末尾双段——exec
/// `ProcessOutput` 统一装配，报告文件面归因原料交反馈边取摘要）。
fn segment_failure_message(exit_code: i32, output: &[u8]) -> String {
    let head = format!("Stryker 执行失败（退出码 {exit_code}，未产出可解析报告）");
    exec::ProcessOutput::new(exit_code, output.to_vec()).failure_message(&head)
}

/// 本地 Stryker CLI 入口解析（Node 模块解析语义：从测试执行目录向上逐级查找
/// `node_modules/@stryker-mutator/core/package.json`，再按 `bin` 声明定位入口）。
/// 不经 npx / package manager shim：pnpm 的 sh shim 在裸名调用下会把 basedir
/// 定位到 cwd，拼出错误的祖先路径。找不到 → 显式 `Err`（E5：依赖未安装是可修
/// 环境问题，停给用户）。
fn resolve_stryker_entry(entry_cwd: &Path) -> Result<PathBuf, String> {
    let mut current = Some(entry_cwd);
    while let Some(dir) = current {
        let package_dir = dir
            .join("node_modules")
            .join("@stryker-mutator")
            .join("core");
        let package_json = package_dir.join("package.json");
        if package_json.is_file() {
            let raw = std::fs::read_to_string(&package_json).map_err(|error| {
                format!(
                    "Stryker 包清单读取失败 {}: {error}",
                    to_posix(&package_json)
                )
            })?;
            let package: serde_json::Value = serde_json::from_str(&raw).map_err(|error| {
                format!(
                    "Stryker 包清单解析失败 {}: {error}",
                    to_posix(&package_json)
                )
            })?;
            let bin = &package["bin"];
            let relative = bin
                .as_str()
                .or_else(|| bin.get("stryker").and_then(serde_json::Value::as_str))
                .ok_or_else(|| {
                    format!(
                        "Stryker 入口不可用：{} 未声明 stryker bin",
                        to_posix(&package_json)
                    )
                })?;
            // bin 声明惯用 `./bin/stryker.js`：剥前导 `./`，避免入口路径出现
            // `/./` 伪段（spawn argv / sidecar 文本面不携多余段）。
            let entry = package_dir.join(relative.strip_prefix("./").unwrap_or(relative));
            if !entry.is_file() {
                return Err(format!(
                    "Stryker 入口不可用：{} 不存在（依赖安装不完整，请重装）",
                    to_posix(&entry)
                ));
            }
            return Ok(entry);
        }
        current = dir.parent();
    }
    Err(format!(
        "突变执行器不可达：未在 {} 及祖先 node_modules 中找到 @stryker-mutator/core，请先安装依赖（pnpm install / npm install）后重试",
        to_posix(entry_cwd)
    ))
}

/// spawn 依赖解析环境（`NODE_PATH`）：Stryker 的测试运行器以 `process.cwd()`
/// 为基准做裸名解析（jest-runner 的 `require.resolve(<testEnvironment>,
/// { paths: [cwd] })`；vitest-runner 的 `createRequire(cwd/package.json)` 同型），
/// 而 spawn cwd 是 sandbox 根、不一定是依赖安装处。pnpm 隔离布局把项目未直接
/// 声明的包只挂在虚拟仓 hoist 目录 `node_modules/.pnpm/node_modules`——它不在
/// cwd 的 `node_modules` 祖先链上，裸名解析得 `MODULE_NOT_FOUND`
/// （`jest-environment-jsdom` 实测）。包管理器生成的 `.bin` 垫片正是靠注入同款
/// `NODE_PATH` 兜底（`npx --prefix <测试目录>` 可跑通即此因）；本函数按安装目录
/// 祖先链重建该兜底面。`NODE_PATH` 只参与常规查找失败后的全局兜底序（深者在前），
/// 不改变 `node <entry>` 直启形态。
fn node_path_env(entry_cwd: &Path) -> Vec<(OsString, OsString)> {
    joined_node_path(&node_path_entries(entry_cwd))
}

/// 兜底目录 → spawn 环境：拼接既有 `NODE_PATH`（保序在前——`.bin` 垫片同式：先
/// 环境值、后补目录）；零目录不注入。
fn joined_node_path(entries: &[PathBuf]) -> Vec<(OsString, OsString)> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut paths: Vec<PathBuf> = std::env::var_os("NODE_PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    paths.extend(entries.iter().cloned());
    std::env::join_paths(paths)
        .map(|value| vec![(OsString::from("NODE_PATH"), value)])
        .unwrap_or_default()
}

/// 安装目录祖先链上的解析兜底目录（深者在前）：每层 `node_modules` 及其 pnpm
/// 虚拟仓 hoist 目录 `node_modules/.pnpm/node_modules`（仅取在盘项）。
fn node_path_entries(entry_cwd: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = Vec::new();
    for dir in entry_cwd.ancestors() {
        let node_modules = dir.join("node_modules");
        if !node_modules.is_dir() {
            continue;
        }
        let hoisted = node_modules.join(".pnpm").join("node_modules");
        if hoisted.is_dir() {
            entries.push(hoisted);
        }
        entries.push(node_modules);
    }
    entries
}

/// jest 实例钉文件源（test-runner worker 的 `--require` 预载；仅 jest runner）。
///
/// **为什么需要**：Stryker 的 jest-runner 在 worker 内以 `process.cwd()`（sandbox
/// 根 = spawn cwd 的镜像）为基准 `require.resolve('jest', { paths: [cwd] })`，而
/// 测试配置里的 `testEnvironment: require.resolve(...)` 相对**配置文件**解析。
/// 二者不在同一 node_modules 树时（monorepo 把 jest 工具链独立成一个商店目录、
/// 工作区根另有自己的 `jest`），runtime 取工作区根那份、environment 取配置侧
/// 那份——两份 `@jest/fake-timers` 会让 `jest.setSystemTime` 的 instanceof 判定
/// 失效。spawn cwd 同时是 sandbox 复制根（Stryker 无独立复制根配置），无法靠
/// cwd 对齐；故在 worker 进程内把裸 `jest` 的解析结果钉到**测试执行目录**那份
/// ——即 testexec 选择测试实例的同一基准，其依赖链随之整体来自该商店。
///
/// **测试环境包同源**：Stryker 在 dry-run / mutant run 时把 jest 配置的
/// `testEnvironment`（未显式声明时按 jest 版本取默认：`<27` → `jsdom`，`>=27` →
/// `node`；短名归一为 `jest-environment-<name>`）换成自己的 generic 包装环境，
/// 再在测试子进程里以 `require.resolve(name, { paths: [cwd] })` 加载真实环境包。
/// 该请求仍以 `process.cwd()` 为基准，pnpm 严格布局下会落到错误的 store（或经
/// `NODE_PATH` 兜底到另一棵树的同名包）——与 runtime 的 `@jest/fake-timers`
/// 再次分裂。钩子把该加载点（父模块 `import-jest-environment*.cjs|js`）的裸包名
/// 请求改由**测试执行目录**解析；配置显式写出的包名 / 短名同样经此解析，绝对
/// 路径与相对路径请求不动。
///
/// 钩子只拦截 `request === 'jest'` 与测试环境包加载点的裸包名，其余解析原样；
/// 解析不到时零操作（回退默认行为）。经 `testRunnerNodeArgs` 以 `--require` 传给
/// test-runner worker（`process.execArgv` 会继续传给 jest 的测试子进程），MUST NOT
/// 用 `NODE_OPTIONS`（会波及主进程与无关子进程）。
fn jest_pin_hook_source(entry_cwd: &Path) -> String {
    let base = serde_json::Value::String(to_posix(entry_cwd)).to_string();
    format!(
        r#"'use strict';
const path = require('node:path');
const Module = require('node:module');
const {{ createRequire }} = require('node:module');

const testRequire = createRequire(path.join({base}, 'noop.cjs'));
let pinnedJest = null;
try {{
  pinnedJest = testRequire.resolve('jest');
}} catch {{}}

const jestRequire = pinnedJest ? createRequire(pinnedJest) : null;
const environmentLoader = /[\\/]import-jest-environment[^\\/]*\.(cjs|js)$/;

function resolveEnvironmentPackage(request) {{
  for (const resolver of [jestRequire, testRequire]) {{
    if (!resolver) {{
      continue;
    }}
    try {{
      return resolver.resolve(request);
    }} catch {{}}
  }}
  return null;
}}

if (pinnedJest) {{
  const resolveFilename = Module._resolveFilename;
  Module._resolveFilename = function (request, parent, isMain, options) {{
    if (request === 'jest') {{
      return resolveFilename.call(this, pinnedJest, parent, isMain, options);
    }}
    const parentFile = parent && parent.filename;
    if (
      typeof request === 'string' &&
      !request.startsWith('.') &&
      !path.isAbsolute(request) &&
      parentFile &&
      environmentLoader.test(parentFile)
    ) {{
      const resolved = resolveEnvironmentPackage(request);
      if (resolved) {{
        return resolveFilename.call(this, resolved, parent, isMain, options);
      }}
    }}
    return resolveFilename.call(this, request, parent, isMain, options);
  }};
}}
"#
    )
}

/// 增量结果文件的启动前准备：裁剪上一轮记录的 `files` 到本轮 `mutate` 范围
/// （范围外的旧记录会被 Stryker 收尾循环回流进新报告，见 [`trim_incremental_scope`]）；
/// 不可读 / 不可解析 → 删除（Stryker 对损坏文件直接 throw，缺失反而降级全量）；
/// 删除失败 → 本轮不启用增量。返回是否把增量项写进临时 config。
fn prepare_incremental_file(segment: &StrykerSegment<'_>) -> bool {
    let incremental_path = stryker_incremental_path(segment.mutation_dir);
    let Ok(raw) = std::fs::read_to_string(&incremental_path) else {
        return true;
    };
    let in_scope: HashSet<String> = segment
        .files
        .iter()
        .map(|file| relative_to_cwd(segment.project_root, segment.suite_cwd, file))
        .collect();
    let trimmed = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|value| trim_incremental_scope(value, &in_scope));
    let Some(trimmed) = trimmed else {
        return std::fs::remove_file(&incremental_path).is_ok();
    };
    let temp_path =
        incremental_path.with_file_name(format!("{}.tmp", report::STRYKER_INCREMENTAL_NAME));
    if std::fs::write(&temp_path, trimmed.to_string()).is_ok()
        && std::fs::rename(&temp_path, &incremental_path).is_ok()
    {
        return true;
    }
    let _ = std::fs::remove_file(&temp_path);
    // 裁剪结果写不回原路径：删掉旧文件以全量跑（Stryker 会重建），删除也失败则禁用增量
    std::fs::remove_file(&incremental_path).is_ok()
}

/// 裁剪增量报告的 `files` 键到本轮 `mutate` 范围（键基准一致：相对 `suite_cwd`
/// 的 POSIX 路径，归一 `./` 与反斜杠）；`testFiles` 原样保留（`killedBy` 映射
/// 测试 key 依赖它，裁掉会让 `Killed` 全部失效）。顶层缺 `files` 对象 → 视为
/// 损坏。
fn trim_incremental_scope(
    mut value: serde_json::Value,
    in_scope: &HashSet<String>,
) -> Option<serde_json::Value> {
    let files = value
        .get_mut("files")
        .and_then(serde_json::Value::as_object_mut)?;
    files.retain(|key, _| {
        let normalized = key.replace('\\', "/");
        let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);
        in_scope.contains(normalized)
    });
    Some(value)
}

/// 临时 config 组装（CLI `generateTempConfig` 口径的桌面段化形态：`mutate` = 段
/// 清单、`tempDirName` = 共享 sandbox（全段共用同一路径——sandbox 建置只发生一
/// 次）、`jsonReporter` 直写段报告路径、`concurrency` = 半 CPU、
/// `ignorePatterns` = 内置排除项 + workspace 定制项、jest runner 另携
/// `testRunnerNodeArgs` 预载实例钉文件，见 [`jest_pin_hook_source`]；
/// `incremental` 开时 `incrementalFile` 指向常驻增量结果文件）。
fn build_config(
    segment: &StrykerSegment<'_>,
    report_path: &Path,
    incremental: bool,
) -> serde_json::Value {
    let runner = test_runner(segment.framework);
    let mutate: Vec<String> = segment
        .files
        .iter()
        .map(|file| relative_to_cwd(segment.project_root, segment.suite_cwd, file))
        .collect();
    let temp_dir = segment.mutation_dir.join(STRYKER_TMP_DIR_NAME);
    let mut config = serde_json::json!({
        "mutate": mutate,
        "testRunner": runner,
        "plugins": [plugin_package(runner)],
        "disableTypeChecks": true,
        "ignoreStatic": true,
        "reporters": ["json"],
        "jsonReporter": { "fileName": to_posix(report_path) },
        "tempDirName": to_posix(&temp_dir),
        "concurrency": stryker_concurrency(),
        "timeoutFactor": 1.5,
        "timeoutMS": 10000,
    });
    if incremental {
        config["incremental"] = serde_json::json!(true);
        config["incrementalFile"] =
            serde_json::json!(to_posix(&stryker_incremental_path(segment.mutation_dir)));
    }
    // sandbox 排除面：内置项恒在，workspace 定制项随后原样追加（Stryker 规则
    // 按序生效、后到者优先——workspace 可用否定模式覆盖内置项）。
    let mut ignore_patterns: Vec<String> = DEFAULT_IGNORE_PATTERNS
        .iter()
        .map(|pattern| (*pattern).to_owned())
        .collect();
    if let Some(workspace_patterns) = segment.ignore_patterns {
        ignore_patterns.extend(workspace_patterns.iter().cloned());
    }
    config["ignorePatterns"] = serde_json::json!(ignore_patterns);
    // jest 实例钉：worker fork 的 execArgv 预载钩子（只进 test-runner 子进程）。
    if runner == "jest" {
        let pin_path = report::stryker_jest_pin_path(segment.mutation_dir, segment.index);
        config["testRunnerNodeArgs"] = serde_json::json!(["--require", to_posix(&pin_path)]);
    }
    if let Some(suite_config) = segment.suite_config {
        let config_file = suite_config
            .strip_prefix(segment.suite_cwd)
            .map(to_posix)
            .unwrap_or_else(|_| to_posix(suite_config));
        config[runner] = serde_json::json!({ "configFile": config_file });
    }
    config
}

/// 测试框架 → Stryker runner（CLI `resolveTestRunner` 同语义；js 族三值封闭）。
fn test_runner(framework: &str) -> &'static str {
    match framework {
        "jest" => "jest",
        // vitest / vite-plus 共用 vitest runner（CLI 现状口径）
        _ => "vitest",
    }
}

/// runner → npm 插件包名（Stryker v9 vitest runner 注册名与包名错位——CLI
/// `resolvePluginPackage` 同口径）。
fn plugin_package(runner: &str) -> String {
    match runner {
        "jest" => "@stryker-mutator/jest-runner".to_owned(),
        _ => "@stryker-mutator/vitest-runner".to_owned(),
    }
}

/// 清单项 → suite cwd 相对 POSIX（abs 归一后 strip cwd；cwd 外文件退绝对路径
/// POSIX 形态）。
fn relative_to_cwd(project_root: &Path, suite_cwd: &Path, file: &str) -> String {
    let absolute = project_root.join(file);
    absolute
        .strip_prefix(suite_cwd)
        .map(to_posix)
        .unwrap_or_else(|_| to_posix(&absolute))
}

/// 程序 PATH 可达前置检查（裸名查 PATH，Windows 补可执行后缀候选）：不可达 →
/// `Err`（E5——环境缺工具是显式可修问题，停给用户）。
fn ensure_on_path(program: &str) -> Result<(), String> {
    let dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    if dirs.iter().any(|dir| reachable_in(dir, program)) {
        return Ok(());
    }
    Err(format!(
        "突变执行器不可达：程序 \"{program}\" 未找到（PATH 上无对应可执行），请安装后重试"
    ))
}

/// 目录内程序可达性探测（裸名直接命中，Windows 补可执行后缀候选）。
fn reachable_in(dir: &Path, program: &str) -> bool {
    if dir.join(program).is_file() {
        return true;
    }
    #[cfg(target_os = "windows")]
    for ext in WINDOWS_EXE_EXTS {
        if dir.join(format!("{program}{ext}")).is_file() {
            return true;
        }
    }
    false
}

#[cfg(test)]
#[path = "stryker_test.rs"]
mod stryker_test;
