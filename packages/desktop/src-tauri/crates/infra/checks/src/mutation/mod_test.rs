use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use checks::model::MutationTool;
use config::{MutationConfig, TestFramework};
use orchestration::port::{
    ArchiCheckRunner, ArchiveVcsPort, BoxToolFuture, MutationRunner, MutationSkipReason,
    MutationTestConclusion, OutputRefSink, RebaseOutcome, RunFault, StaticCheckRunner,
    TestExecutionRunner, ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest,
    WorktreeSnapshot,
};
use orchestration::steps::LocalToolSteps;
use tempfile::TempDir;
use workflow::state::{
    BacktrackCommand, ChangeStateRecord, ChangeStateStore, ChangeStatus, PhaseLogCommand,
    PhaseStartState, PhaseStateRecord, RunEdgeStateRecord, RunFinishCommand, RunNodeStateRecord,
    RunStartCommand, RunStateRecord, StepCommand, StepStateRecord, StoreFault,
};
use workflow::write::SessionAnchors;

use super::report::to_posix;
use super::SegmentFailure;
use super::{
    bucket_suites, framework_name, mutation_tool, normalize_root, skip_outcome, ProcessMutation,
    EST_MUTANTS_PER_FILE, MUTATION_JOBS_DIVISOR, MUTATION_TEST_THREADS, PER_MUTANT_TIMEOUT_SECS,
    SEGMENT_SPAWN_TIMEOUT_MS,
};
use super::{
    load_module_ownership, owned_module_sources, push_inferred_source, stryker_bucket_for,
    MODULE_MUTATION_ESTIMATE_LIMIT,
};
use archi::scan::owner::Owner;

// ---------------------------------------------------------------------------
// 假 spawn 装置（test-design Mock 表三节共享：记录 argv / env / cwd + 可编程
// 输出、超时、非零退出、ENOENT）
// ---------------------------------------------------------------------------

/// 假 spawn 行记录（`--- spawn ---` 语义下的 argv 逐参 + cwd + env 键值——
/// 模板展开 / env 共享 / spawn cwd 断言的原料）。
#[derive(Debug, Clone)]
pub(super) struct SpawnRecord {
    /// 逐参 argv（程序首 token 在内：`mutants` / `node`）
    pub argv: Vec<String>,
    /// spawn cwd（平台原样：批处理 `%CD%` 反斜杠、`pwd -W` 正斜杠——断言侧归一）
    pub cwd: Option<String>,
    /// 环境面（`CARGO_TARGET_DIR` 等键值）
    pub env: Vec<(String, String)>,
}

/// 假 spawn 窗口：持 crate 级 `TEST_ENV_LOCK`（进程全局 env 串行化）+ PATH
/// 前置 shim 目录（Windows 附前置 msys 工具目录——假执行体外部件解析）+
/// `FAKE_SPAWN_*` 可编程键收口（Drop 恢复 PATH、摘除全部键、释放锁——与
/// testexec `PathWindowGuard` 同式先例）。
pub(super) struct SpawnWindow {
    /// 进 PATH 前原 PATH（Drop 还原面）
    original_path: Option<OsString>,
    /// shim 目录（假 cargo / node 与记录、canned 工件落位）
    shim: TempDir,
    /// crate 环境锁（字段序最后——Drop 后最后释放，PATH 先还原）
    _lock: MutexGuard<'static, ()>,
}

impl SpawnWindow {
    /// 进入窗口：锁 env、建 shim 目录并前置 PATH、开记录文件键。
    pub(super) fn enter(tag: &str) -> Self {
        let lock = crate::lock_test_env();
        let shim = tempfile::Builder::new()
            .prefix(&format!("checks-mutation-fake-spawn-{tag}-"))
            .tempdir()
            .expect("创建假 spawn shim 目录失败");
        let original_path = std::env::var_os("PATH");
        let mut entries: Vec<PathBuf> = vec![shim.path().to_path_buf()];
        // msys coreutils 目录（`cp` / `mkdir`）紧随 shim 前置：假执行体脚本的
        // 外部件解析不依赖宿主 PATH 是否含 Git usr/bin——桌面应用门禁进程
        // （GUI 拉起）PATH 无 usr/bin，裸 shim 前置下 `mkdir` / `cp` 恒
        // command not found，`mutants.out/outcomes.json` 静默缺位（stderr 随
        // 零突变体臂丢弃）→ 全零计数 → score 恒 100 假绿。定位失败跳过
        // （bash 落位失败随后显式 panic 报因，不在此静默吞错）。
        #[cfg(windows)]
        if let Some(tools) = msys_tool_dir() {
            entries.push(tools);
        }
        if let Some(value) = &original_path {
            entries.extend(std::env::split_paths(value));
        }
        let joined = std::env::join_paths(entries).expect("拼接 PATH 应成功");
        std::env::set_var("PATH", &joined);
        std::env::set_var("FAKE_SPAWN_LOG", shim.path().join("spawn.log"));
        Self {
            original_path,
            shim,
            _lock: lock,
        }
    }

    /// 假 `cargo` 落位 + suite 执行目录假执行体（`mutants`——两平台同构：记录
    /// `argv|mutants|…`、cwd、`CARGO_TARGET_DIR`；可编程输出 / ALT 匹配 / 自旋
    /// 挂起 / 退出码）。Windows：msys bash 拷贝为 `cargo.exe`（bare spawn 只认
    /// PE）读 cwd 脚本；unix：PATH shim 委派 cwd 脚本——内层 `$0` / `$@` 面逐字
    /// 同构。
    pub(super) fn install_fake_cargo(&self, exec_dir: &Path) {
        fs::create_dir_all(exec_dir).expect("建 suite 执行目录");
        #[cfg(windows)]
        {
            let target = self.shim.path().join("cargo.exe");
            if !target.is_file() {
                let (bash, dll) = msys_bash_sources();
                fs::copy(&bash, &target).expect("拷贝 msys bash 为假 cargo.exe");
                fs::copy(&dll, self.shim.path().join("msys-2.0.dll")).expect("拷贝 msys-2.0.dll");
            }
        }
        #[cfg(not(windows))]
        {
            let target = self.shim.path().join("cargo");
            if !target.is_file() {
                fs::write(&target, UNIX_CARGO_SHIM).expect("写假 cargo shim");
                set_executable(&target);
            }
        }
        write_mutants_script(exec_dir);
    }

    /// 假 `node` 落位（Git Bash 壳经 PATH 裸名解析本 shim——与旧假 npx 同式；
    /// 记录 `argv|node|…` + cwd，可编程自旋 / 输出 / 段报告 / 退出码）。
    pub(super) fn install_node(&self) {
        let target = self.shim.path().join("node");
        if !target.is_file() {
            fs::write(&target, UNIX_NODE_SHIM).expect("写假 node shim");
            set_executable(&target);
        }
    }

    /// 假 Stryker 装置：`node` shim + suite cwd 下的 `@stryker-mutator/core` 包
    /// （package.json + bin 入口占位——解析面需要真实文件；执行面由 shim 承接）。
    pub(super) fn install_stryker(&self, suite_cwd: &Path) {
        self.install_node();
        fs::create_dir_all(suite_cwd).expect("建 suite 执行目录");
        let package_dir = suite_cwd
            .join("node_modules")
            .join("@stryker-mutator")
            .join("core");
        let bin_dir = package_dir.join("bin");
        fs::create_dir_all(&bin_dir).expect("建假 Stryker 包目录");
        fs::write(
            package_dir.join("package.json"),
            r#"{ "name": "@stryker-mutator/core", "bin": { "stryker": "./bin/stryker.js" } }"#,
        )
        .expect("写假 Stryker package.json");
        fs::write(bin_dir.join("stryker.js"), "#!/bin/sh\nexit 0\n").expect("写假 Stryker 入口");
    }

    /// canned 输出源（stdout 面；段报告面在 `set_report` 时同源写出）。
    pub(super) fn set_out(&self, body: &str) -> PathBuf {
        let path = self.shim.path().join("fake-out.txt");
        fs::write(&path, body).expect("写 canned 输出");
        std::env::set_var("FAKE_SPAWN_OUT_SRC", &path);
        path
    }

    /// canned stderr 面（双管道大块并发用例的 stderr 源——stdout 面经
    /// [`Self::set_out`]，两路各由假执行体独立写出；未设 = stderr 零字节）。
    pub(super) fn set_err(&self, body: &str) -> PathBuf {
        let path = self.shim.path().join("fake-err.txt");
        fs::write(&path, body).expect("写 canned stderr 输出");
        std::env::set_var("FAKE_SPAWN_ERR_SRC", &path);
        path
    }

    /// canned ALT 面（argv 子串命中 → 换输出源与退出码——多 suite 差异编程）。
    pub(super) fn set_alt(&self, argv_match: &str, body: &str, exit: Option<i32>) {
        let path = self.shim.path().join("fake-out-alt.txt");
        fs::write(&path, body).expect("写 canned ALT 输出");
        std::env::set_var("FAKE_SPAWN_ARG_MATCH", argv_match);
        std::env::set_var("FAKE_SPAWN_OUT_ALT", &path);
        match exit {
            Some(code) => std::env::set_var("FAKE_SPAWN_EXIT_ALT", code.to_string()),
            None => std::env::remove_var("FAKE_SPAWN_EXIT_ALT"),
        }
    }

    /// 可编程非零退出（Stryker 面 / cargo 面共键）。
    pub(super) fn set_exit(&self, code: i32) {
        std::env::set_var("FAKE_SPAWN_EXIT", code.to_string());
    }

    /// 可编程超时：记录后自旋挂起（段 spawn 硬超时经虚拟时钟推进触发）。
    pub(super) fn set_sleep(&self, seconds: u64) {
        std::env::set_var("FAKE_SPAWN_SLEEP", seconds.to_string());
    }

    /// 可编程 pid 落位（假执行体记录自身 winpid——被杀后 pid 回收断言原料；
    /// 与取消 / 超时臂的「进程确已建立」握手面同源）。
    pub(super) fn set_pidfile(&self, path: &Path) {
        std::env::set_var("FAKE_SPAWN_PIDFILE", path);
    }

    /// 可编程 sandbox 创建路径（假 Stryker 在 spawn 期间建目录——区分「开始前
    /// 清场」与「本轮保留」的原料）。
    pub(super) fn set_sandbox(&self, path: &Path) {
        std::env::set_var("FAKE_SPAWN_SANDBOX", path);
    }

    /// 可编程段报告写出路径（Stryker jsonReporter 直写段报告面模拟）。
    pub(super) fn set_report(&self, path: &Path) {
        std::env::set_var("FAKE_SPAWN_REPORT", path);
    }

    /// cargo-mutants 段报告权威落位编程（真实工具在 cwd 重建
    /// `mutants.out/outcomes.json` 面模拟；缺省不写 = 真实工具 diff 零可突变交
    /// 叠 / 崩溃无报告面）。argv ALT 命中时不消费本源（换
    /// [`Self::set_cargo_outcomes_alt`]）。
    pub(super) fn set_cargo_outcomes(&self, body: &str) -> PathBuf {
        let path = self.shim.path().join("fake-cargo-outcomes.json");
        fs::write(&path, body).expect("写 canned cargo outcomes");
        std::env::set_var("FAKE_SPAWN_CARGO_OUTCOMES", &path);
        path
    }

    /// cargo-mutants 段报告 ALT 源（argv 子串命中 → 换 outcomes 源——多 suite
    /// 差异编程；与 [`Self::set_alt`] 共用 `FAKE_SPAWN_ARG_MATCH` 命中键，命中且
    /// 未设 ALT 源 = 不写报告，与真实工具零交叠面同形）。
    pub(super) fn set_cargo_outcomes_alt(&self, argv_match: &str, body: &str) {
        let path = self.shim.path().join("fake-cargo-outcomes-alt.json");
        fs::write(&path, body).expect("写 canned ALT cargo outcomes");
        std::env::set_var("FAKE_SPAWN_ARG_MATCH", argv_match);
        std::env::set_var("FAKE_SPAWN_CARGO_OUTCOMES_ALT", &path);
    }

    /// 记录清零（多 run 同窗序列化用例的记录分界）。
    pub(super) fn reset_records(&self) {
        let _ = fs::remove_file(self.log_path());
    }

    /// 记录回读（`argv|…` / `cwd|…` / `env|K=V` 行 → 逐段记录）。
    pub(super) fn records(&self) -> Vec<SpawnRecord> {
        let Ok(text) = fs::read_to_string(self.log_path()) else {
            return Vec::new();
        };
        let mut records: Vec<SpawnRecord> = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("argv|") {
                records.push(SpawnRecord {
                    argv: rest.split('|').map(str::to_owned).collect(),
                    cwd: None,
                    env: Vec::new(),
                });
            } else if let Some(cwd) = line.strip_prefix("cwd|") {
                if let Some(last) = records.last_mut() {
                    last.cwd = Some(cwd.to_owned());
                }
            } else if let Some(pair) = line.strip_prefix("env|") {
                if let Some((key, value)) = pair.split_once('=') {
                    if let Some(last) = records.last_mut() {
                        last.env.push((key.to_owned(), value.to_owned()));
                    }
                }
            }
        }
        records
    }

    fn log_path(&self) -> PathBuf {
        self.shim.path().join("spawn.log")
    }
}

impl Drop for SpawnWindow {
    fn drop(&mut self) {
        match &self.original_path {
            Some(value) => std::env::set_var("PATH", value),
            None => std::env::remove_var("PATH"),
        }
        for key in [
            "FAKE_SPAWN_LOG",
            "FAKE_SPAWN_OUT_SRC",
            "FAKE_SPAWN_ERR_SRC",
            "FAKE_SPAWN_OUT_ALT",
            "FAKE_SPAWN_ARG_MATCH",
            "FAKE_SPAWN_EXIT",
            "FAKE_SPAWN_EXIT_ALT",
            "FAKE_SPAWN_SLEEP",
            "FAKE_SPAWN_PIDFILE",
            "FAKE_SPAWN_SANDBOX",
            "FAKE_SPAWN_REPORT",
            "FAKE_SPAWN_CARGO_OUTCOMES",
            "FAKE_SPAWN_CARGO_OUTCOMES_ALT",
        ] {
            std::env::remove_var(key);
        }
    }
}

/// 假执行体落盘的 pid（winpid 口径——`tasklist` / `kill -0` 可探测）。
pub(super) fn read_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse().ok())
}

/// 等假执行体落 pid（真实时钟握手：虚拟时钟下进程启动不受影响，等待以真实
/// 睡眠 + 让出表达）。
pub(super) async fn wait_pid(path: &Path, budget: std::time::Duration) -> u32 {
    let deadline = std::time::Instant::now() + budget;
    loop {
        if let Some(pid) = read_pid(path) {
            return pid;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "等待假执行体落 pid 超时（{budget:?}）"
        );
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// pid 存活探测（Windows `tasklist`、unix `kill -0`）。
#[cfg(windows)]
fn pid_alive(pid: u32) -> bool {
    let output = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output();
    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn pid_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// 等待 pid 消失（杀树是尽力语义 + 平台回收时延，轮询到上界即判定仍存活）。
pub(super) fn wait_pid_gone(pid: u32, budget: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + budget;
    while std::time::Instant::now() < deadline {
        if !pid_alive(pid) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    !pid_alive(pid)
}

/// msys coreutils 目录（Git for Windows `usr/bin`——`cp` / `mkdir` 等 POSIX
/// 外部件所在；假执行体脚本外部件的可靠解析源，Windows PATH 前置消费）：
/// bash 直查目录已携该二件（完整 `usr/bin` 形态）即用之，否则回退
/// `..\usr\bin` 兄弟目录。探测失败返回 `None`——调用方跳过 PATH 前置，bash
/// 落位失败随后以显式 panic 报因（不在此静默吞错）。
#[cfg(windows)]
fn msys_tool_dir() -> Option<PathBuf> {
    let has_tools = |dir: &Path| dir.join("cp.exe").is_file() && dir.join("mkdir.exe").is_file();
    let bash = match exec::resolve_shell() {
        exec::ShellBase::GitBash(path) => path,
        _ => return None,
    };
    let dir = bash.parent()?.to_path_buf();
    if has_tools(&dir) {
        return Some(dir);
    }
    let sibling = dir.join("..").join("usr").join("bin");
    if has_tools(&sibling) {
        return Some(sibling);
    }
    None
}

/// Windows：定位 Git for Windows msys bash（`cargo.exe` 拷贝源）——`resolve_shell`
/// 探到的 `Git\bin\bash.exe` 为 47KB 壳时回退其 `..\usr\bin` 兄弟目录（bash.exe +
/// msys-2.0.dll 同目录为完整运行单元，实测可独立拷贝运行）。
#[cfg(windows)]
fn msys_bash_sources() -> (PathBuf, PathBuf) {
    let bash = match exec::resolve_shell() {
        exec::ShellBase::GitBash(path) => path,
        _ => panic!("假 spawn 装置需要 Git for Windows bash（resolve_shell 未探测到 GitBash）"),
    };
    let dir = bash.parent().expect("bash 路径应有父目录").to_path_buf();
    let direct = (dir.join("bash.exe"), dir.join("msys-2.0.dll"));
    if direct.0.is_file() && direct.1.is_file() {
        return direct;
    }
    let sibling_dir = dir.join("..").join("usr").join("bin");
    let sibling = (
        sibling_dir.join("bash.exe"),
        sibling_dir.join("msys-2.0.dll"),
    );
    if sibling.0.is_file() && sibling.1.is_file() {
        return sibling;
    }
    panic!(
        "未在 {} 及其 usr/bin 兄弟目录找到 bash.exe + msys-2.0.dll（Git for Windows 完整安装？）",
        dir.display()
    );
}

/// cwd 假执行体 `mutants` 落位（两平台共用同一脚本——记录面 / 可编程面逐字同
/// 构；bash / sh 双解释器皆按 POSIX 解释）。
pub(super) fn write_mutants_script(exec_dir: &Path) {
    fs::create_dir_all(exec_dir).expect("建 suite 执行目录");
    let path = exec_dir.join("mutants");
    fs::write(&path, MUTANTS_SCRIPT).expect("写假 mutants 执行体");
    set_executable(&path);
}

/// 执行位补齐（unix 面；Windows 由解释器直接读脚本，无需执行位）。
#[cfg(unix)]
fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("补执行位");
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) {}

/// 假 `mutants` 执行体
const MUTANTS_SCRIPT: &str = r#"#!/bin/sh
{
  printf 'argv'
  printf '|%s' "$0"
  for fake_arg in "$@"; do printf '|%s' "$fake_arg"; done
  printf '\n'
  if fake_win_cwd=$(pwd -W 2>/dev/null) && [ -n "$fake_win_cwd" ]; then
    printf 'cwd|%s\n' "$fake_win_cwd"
  else
    printf 'cwd|%s\n' "$(pwd)"
  fi
  printf 'env|CARGO_TARGET_DIR=%s\n' "${CARGO_TARGET_DIR:-<unset>}"
  printf 'env|TEMP=%s\n' "${TEMP:-<unset>}"
  printf 'env|TMP=%s\n' "${TMP:-<unset>}"
  printf 'env|TMPDIR=%s\n' "${TMPDIR:-<unset>}"
  printf 'env|GIT_CEILING_DIRECTORIES=%s\n' "${GIT_CEILING_DIRECTORIES:-<unset>}"
} >> "${FAKE_SPAWN_LOG:?}"
if [ -n "${FAKE_SPAWN_PIDFILE:-}" ]; then
  fake_winpid=$(cat "/proc/$$/winpid" 2>/dev/null || printf '%s' "$$")
  printf '%s' "$fake_winpid" > "$FAKE_SPAWN_PIDFILE"
fi
if [ -n "${FAKE_SPAWN_SLEEP:-}" ]; then
  while :; do :; done
fi
fake_matched=
if [ -n "${FAKE_SPAWN_ARG_MATCH:-}" ]; then
  case "$*" in
    *"$FAKE_SPAWN_ARG_MATCH"*) fake_matched=1 ;;
  esac
fi
fake_out=${FAKE_SPAWN_OUT_SRC:-}
fake_exit=${FAKE_SPAWN_EXIT:-0}
if [ -n "$fake_matched" ]; then
  if [ -n "${FAKE_SPAWN_OUT_ALT:-}" ]; then fake_out=$FAKE_SPAWN_OUT_ALT; fi
  if [ -n "${FAKE_SPAWN_EXIT_ALT:-}" ]; then fake_exit=$FAKE_SPAWN_EXIT_ALT; fi
fi
if [ -n "$fake_out" ] && [ -f "$fake_out" ]; then
  while IFS= read -r fake_line || [ -n "$fake_line" ]; do
    printf '%s\n' "$fake_line"
  done < "$fake_out"
  if [ -n "${FAKE_SPAWN_REPORT:-}" ]; then
    while IFS= read -r fake_line || [ -n "$fake_line" ]; do
      printf '%s\n' "$fake_line"
    done < "$fake_out" > "$FAKE_SPAWN_REPORT"
  fi
fi
if [ -n "${FAKE_SPAWN_ERR_SRC:-}" ] && [ -f "$FAKE_SPAWN_ERR_SRC" ]; then
  while IFS= read -r fake_line || [ -n "$fake_line" ]; do
    printf '%s\n' "$fake_line" >&2
  done < "$FAKE_SPAWN_ERR_SRC"
fi
fake_cargo_outcomes=${FAKE_SPAWN_CARGO_OUTCOMES:-}
if [ -n "$fake_matched" ]; then
  fake_cargo_outcomes=${FAKE_SPAWN_CARGO_OUTCOMES_ALT:-}
fi
if [ -n "$fake_cargo_outcomes" ] && [ -f "$fake_cargo_outcomes" ]; then
  mkdir -p mutants.out
  cp "$fake_cargo_outcomes" mutants.out/outcomes.json
fi
exit "$fake_exit"
"#;

/// Windows 假 `cargo.exe` 的 unix 对等物：`cargo mutants …` → 转交 cwd 假执行
/// 体（与 msys bash-as-cargo 同构——内层 `$0` = `mutants`、`$@` 其后 argv，记
/// 录格式跨平台一致）。
#[cfg(not(windows))]
const UNIX_CARGO_SHIM: &str = r#"#!/bin/sh
if [ "$1" = "mutants" ]; then shift; fi
exec sh mutants "$@"
"#;

/// 假 `node` 的 POSIX shim（记录 `argv|node|…`；Windows 壳为 Git Bash 时经
/// PATH 裸名解析本文件——bash 不认 PATHEXT，与旧假 npx 同式）。可编程面同
/// cargo 面：自旋挂起 / 输出 / 段报告 / 退出码。
const UNIX_NODE_SHIM: &str = r#"#!/bin/sh
{
  printf 'argv|node'
  for fake_arg in "$@"; do printf '|%s' "$fake_arg"; done
  printf '\n'
  if fake_win_cwd=$(pwd -W 2>/dev/null) && [ -n "$fake_win_cwd" ]; then
    printf 'cwd|%s\n' "$fake_win_cwd"
  else
    printf 'cwd|%s\n' "$(pwd)"
  fi
  printf 'env|NODE_PATH=%s\n' "${NODE_PATH:-<unset>}"
} >> "${FAKE_SPAWN_LOG:?}"
if [ -n "${FAKE_SPAWN_SANDBOX:-}" ]; then
  mkdir -p "$FAKE_SPAWN_SANDBOX"
fi
if [ -n "${FAKE_SPAWN_PIDFILE:-}" ]; then
  fake_winpid=$(cat "/proc/$$/winpid" 2>/dev/null || printf '%s' "$$")
  printf '%s' "$fake_winpid" > "$FAKE_SPAWN_PIDFILE"
fi
if [ -n "${FAKE_SPAWN_SLEEP:-}" ]; then
  while :; do :; done
fi
fake_out=${FAKE_SPAWN_OUT_SRC:-}
fake_exit=${FAKE_SPAWN_EXIT:-0}
if [ -n "$fake_out" ] && [ -f "$fake_out" ]; then
  while IFS= read -r fake_line || [ -n "$fake_line" ]; do
    printf '%s\n' "$fake_line"
  done < "$fake_out"
  if [ -n "${FAKE_SPAWN_REPORT:-}" ]; then
    while IFS= read -r fake_line || [ -n "$fake_line" ]; do
      printf '%s\n' "$fake_line"
    done < "$fake_out" > "$FAKE_SPAWN_REPORT"
  fi
fi
if [ -n "${FAKE_SPAWN_ERR_SRC:-}" ] && [ -f "$FAKE_SPAWN_ERR_SRC" ]; then
  while IFS= read -r fake_line || [ -n "$fake_line" ]; do
    printf '%s\n' "$fake_line" >&2
  done < "$FAKE_SPAWN_ERR_SRC"
fi
exit "$fake_exit"
"#;

// ---------------------------------------------------------------------------
// canned 面与 config fixture
// ---------------------------------------------------------------------------

/// rust suite（app 锚点、阈 80）单 suite config（复用门与组合根链路面共用）。
const RUST_APP_CONFIG: &str = r#"{ "tests": [ { "root": "app", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } } ] }"#;

/// 双 rust suite config（app 阈 80 / src-tauri 阈 70——多 suite 多阈值判定面）。
const TWO_RUST_CONFIG: &str = r#"{ "tests": [
  { "root": "app", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } },
  { "root": "src-tauri", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 70 } }
] }"#;

/// vitest suite（app 锚点、阈 80、workspace 排除面显式配置）——js 族 Stryker
/// 全链面。
const VITEST_CONFIG: &str = r#"{ "tests": [ { "root": "app", "framework": "vitest", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80, "ignore_patterns": ["workspace-skip/**"] } } ] }"#;

/// Stryker 段报告 canned（metrics 面：9 killed + 1 survived / 10 → score 90）。
const STRYKER_SEG_PASS: &str =
    r#"{ "metrics": { "killed": 9, "survived": 1, "totalMutants": 10 }, "durationMs": 3000.0 }"#;

/// 段中断 canned（非 JSON 损坏输出——harness 崩面）。
const SEG_INTERRUPT_GARBAGE: &str = "harness crashed: boom-marker";

/// cargo-mutants 段报告 fixture（`mutants.out/outcomes.json` 真实形态——运行
/// 面计数面：9 caught + 1 missed / total 10 → score 90）。
const CARGO_SEG_PASS: &str = r#"{
  "outcomes": [],
  "total_mutants": 10,
  "missed": 1,
  "caught": 9,
  "timeout": 0,
  "unviable": 0,
  "success": true,
  "cargo_mutants_version": "27.1.0"
}"#;

/// cargo-mutants 段报告 fixture（5 caught + 5 missed / total 10——score 50 未达
/// 80 阈）。
const CARGO_SEG_FAIL: &str = r#"{
  "outcomes": [],
  "total_mutants": 10,
  "missed": 5,
  "caught": 5,
  "timeout": 0,
  "unviable": 0,
  "success": false,
  "cargo_mutants_version": "27.1.0"
}"#;

/// cargo-mutants 段报告 canned（`killed` caught + `survived` missed；score =
/// killed / total 两位舍入）。
fn cargo_seg(killed: usize, survived: usize) -> String {
    format!(
        r#"{{ "outcomes": [], "total_mutants": {total}, "missed": {survived}, "caught": {killed}, "timeout": 0, "unviable": 0, "success": true }}"#,
        total = killed + survived,
    )
}

/// 组合根链路 change **id**（≠ name——id → 记录 → name 解析面可辨）。
const COMBO_CHANGE_ID: &str = "combo-change-0001";

/// 组合根链路 fake vcs 补丁（单文件段；清单匹配用项目根相对路径）。
const COMBO_PATCH: &str = "diff --git a/app/src/lib.rs b/app/src/lib.rs\n--- a/app/src/lib.rs\n+++ b/app/src/lib.rs\n@@ -1 +1 @@\n-old\n+new\n";

/// 组合根链路段补丁期望（vcs 补丁切片 + suite 根 `app/` 前缀剥离——落盘面路径
/// 相对 suite 执行目录，cargo mutants `--in-diff` 源树匹配口径）。
const COMBO_PATCH_STRIPPED: &str = "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-old\n+new\n";

// ---------------------------------------------------------------------------
// 装置：workspace fixture
// ---------------------------------------------------------------------------

/// workspace fixture：config（suite 锚点 + 逐 suite 阈值）+ 可选段报告预置
/// （AC-8 复用门——零 spawn 路径）+ 可选 summary.json。
struct ChainWs {
    _tmp: TempDir,
    root: PathBuf,
    change: &'static str,
}

impl ChainWs {
    /// 复用门装置：rust suite（app 锚点、阈 80）+ 预置段报告（mtime 晚于输入
    /// 即复用——suite root 不存在 → newest_input 缺席 → 在位即复用）。
    fn new(tag: &str, seg_report: &str) -> Self {
        let ws = Self::with_config(tag, RUST_APP_CONFIG);
        let seg_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
            .join("app_rust")
            .join("mutation");
        fs::create_dir_all(&seg_dir).expect("建突变报告目录");
        fs::write(seg_dir.join("mutation-seg-0.json"), seg_report).expect("写段报告");
        ws
    }

    /// 执行链装置：任意 config、零预置段报告（段复用门失效 → 假 spawn 真执行）。
    fn with_config(tag: &str, config_json: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("checks-mutation-mod-test-{tag}-"))
            .tempdir()
            .expect("创建临时 workspace 失败");
        let root = tmp.path().to_path_buf();
        let change = "demo-change";

        let config_dir = root.join(".dev-team");
        fs::create_dir_all(&config_dir).expect("建 .dev-team 目录");
        fs::write(config_dir.join("config.json"), config_json).expect("写 config");

        Self {
            _tmp: tmp,
            root,
            change,
        }
    }

    /// 预置 summary.json（零回写判据面：执行前后字节逐字相等）。
    fn with_summary(self) -> Self {
        let reports = foundation::layout::change_test_reports(&self.root, self.change);
        fs::create_dir_all(&reports).expect("建报告目录");
        fs::write(
            reports.join("summary.json"),
            r#"{ "phase": "test-execution", "total": 3, "passed": 3, "failed": 0, "skipped": 0, "mutation": null }"#,
        )
        .expect("写 summary");
        self
    }

    fn root_str(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }
}

/// 经 `MutationRunner` trait 面驱动（生产装配同路径）。
async fn run(ws: &ChainWs, files: &[String]) -> Result<ToolStepOutput, String> {
    let runner = ProcessMutation::new();
    runner
        .run(
            &ws.root_str(),
            ws.change,
            files,
            "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
}

/// 产出窄化：MutationTest 变体载荷提取。
fn outcome_of(output: ToolStepOutput) -> orchestration::port::MutationTestOutcome {
    match output {
        ToolStepOutput::MutationTest(outcome) => outcome,
        other => panic!("产出变体漂移: {other:?}"),
    }
}

/// summary.json 路径（零回写字节判据面）。
fn summary_path(ws: &ChainWs) -> PathBuf {
    foundation::layout::change_test_reports(&ws.root, ws.change).join("summary.json")
}

/// summary.json 回读（零回写断言面：值索引 + 字节比对双重判据）。
fn read_summary(ws: &ChainWs) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(summary_path(ws)).expect("summary 在盘"))
        .expect("summary 可解析")
}

/// summary.json 原始字节（「零回写」只由字节比对证明）。
fn read_summary_bytes(ws: &ChainWs) -> Vec<u8> {
    fs::read(summary_path(ws)).expect("summary 在盘")
}

/// 正向：`ProcessMutation::new` 与 `Default::default()` 等价可用（无状态空
/// 类型——可重复构造即断言面）。
#[test]
fn 构造等价_new与default可重复() {
    let a = ProcessMutation::new();
    let b = ProcessMutation;
    let c = ProcessMutation::new();
    // 零字段无状态：类型层等值面（构造零副作用由 move 语义承载）
    let _ = (a, b, c);
}

/// 正向：rust suite 复用门全链（组合：run → 归桶 → 复用零 spawn → 解析 →
/// 归并 → 阈值判定 → outcome 装配）——Pass 面：score 90 ≥ 80、counts 七字段、
/// report_paths 携段级 + 归并报告、feedback_text 恒空（AC-4 / AC-8）。
#[tokio::test]
async fn 复用门全链_rust_suite_pass面装配() {
    let ws = ChainWs::new("pass", CARGO_SEG_PASS);
    let files = vec!["app/src/lib.rs".to_owned()];

    let output = run(&ws, &files).await.expect("全链应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    assert_eq!(outcome.skip, None, "已执行形态 skip 恒 None");
    assert_eq!(outcome.score, 90.0, "归并块口径得分（9/10）");
    assert_eq!(outcome.threshold, 80.0, "首块阈值 = suite 配置阈值");
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.timeout,
            outcome.counts.compile_error,
            outcome.counts.runtime_error,
            outcome.counts.ignored,
            outcome.counts.total,
        ),
        (9, 1, 0, 0, 0, 0, 10),
        "归并计数七字段"
    );
    assert!(
        outcome.feedback_text.is_empty(),
        "Pass 恒空串（达标零反馈）"
    );
    // report_paths 携段级 + 归并报告（POSIX 形态）
    assert_eq!(outcome.report_paths.len(), 2, "段级 + 归并报告路径清单");
    assert!(
        outcome.report_paths.iter().all(|path| !path.contains('\\')),
        "报告路径 POSIX 形态"
    );
    assert!(
        outcome.report_paths[0].contains("mutation-seg-0.json"),
        "段级报告在案: {:?}",
        outcome.report_paths
    );
    assert!(
        outcome.report_paths[1].ends_with("mutation.json"),
        "归并块报告在案: {:?}",
        outcome.report_paths
    );

    // 归并块真实落盘（mutation.json serde 回读等值）
    let merged_path = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_rust")
        .join("mutation")
        .join("mutation.json");
    let merged: checks::model::MutationBlock =
        serde_json::from_str(&fs::read_to_string(&merged_path).expect("归并块在盘"))
            .expect("归并块可回读");
    assert_eq!(merged.score, 90.0, "归并块落盘分值一致");
    assert!(merged.pass, "90.0 >= 80");
}

/// 异常（失败结果不缓存）：完整段报告但未达阈 → 不复用，重跑；两轮各一次真实
/// spawn；`feedback_text` 仍为报告指引式——score / threshold 结论摘要 + 未达标
/// suite 明细 + 报告路径清单（MUST NOT 内联存活突变体清单）。
#[tokio::test]
async fn 复用门全链_未达阈不复用且反馈文本报告指引式() {
    let window = SpawnWindow::enter("fail-rerun");
    let ws = ChainWs::with_config("fail-rerun", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_cargo_outcomes(CARGO_SEG_FAIL);
    let files = vec!["app/src/lib.rs".to_owned()];

    let outcome = outcome_of(run(&ws, &files).await.expect("Fail 面应 Ok"));
    assert_eq!(outcome.conclusion, MutationTestConclusion::Fail);
    assert_eq!(outcome.score, 50.0, "5/10 = 50.0");
    assert_eq!(outcome.threshold, 80.0);
    assert_eq!(window.records().len(), 1, "首跑恰一次 spawn");

    let feedback = &outcome.feedback_text;
    assert!(
        feedback.contains("score 50") && feedback.contains("threshold 80"),
        "feedback_text 携 score / threshold 结论摘要: {feedback}"
    );
    assert!(
        feedback.contains("app_rust") && feedback.contains("未达标 suite"),
        "携未达标 suite 明细: {feedback}"
    );
    assert!(
        feedback.contains("原始报告路径") && feedback.contains("mutation.json"),
        "携报告路径清单（报告指引式）: {feedback}"
    );
    // MUST NOT 内联存活突变体清单——零 mutant 体明细词面
    assert!(
        !feedback.contains("\"outcome\": \"missed\"") && !feedback.contains("mutant #"),
        "零存活突变体内联: {feedback}"
    );

    // 第二轮：上一轮 fail 报告在盘且新鲜，但失败结果不缓存 → 仍真实重跑
    let second = outcome_of(run(&ws, &files).await.expect("第二跑仍 Ok"));
    assert_eq!(second.conclusion, MutationTestConclusion::Fail);
    assert_eq!(
        window.records().len(),
        2,
        "未达标报告不复用（第二次真实 spawn）"
    );
}

/// 复用候选判据（失败结果不缓存）的纯判定面：完整且达标 → `Some`；未达标 /
/// `partial` 部分成果 / 语义不可解析 / 文件缺失 → `None`（调用方清旧报告重跑）。
/// 文件新鲜度以 `newest_input = None`（在位即新鲜）注入，聚判据落在完整性 /
/// 语义 / 阈值三面。
#[test]
fn 复用候选_仅完整且达标结果可复用() {
    let dir = tempfile::Builder::new()
        .prefix("checks-mutation-reusable-report-")
        .tempdir()
        .expect("创建临时目录失败");
    let path = dir.path().join("mutation-seg-0.json");

    fs::write(&path, CARGO_SEG_PASS).expect("写完整达标报告");
    assert!(
        super::reusable_report(&path, None, MutationTool::CargoMutants, 80.0).is_some(),
        "完整且达标（90 ≥ 80）→ 复用候选"
    );

    fs::write(&path, CARGO_SEG_FAIL).expect("写未达标报告");
    assert!(
        super::reusable_report(&path, None, MutationTool::CargoMutants, 80.0).is_none(),
        "未达标（50 < 80）→ 不复用（失败结果不缓存）"
    );

    // 部分成果：即便计数面达标也 MUST NOT 复用
    fs::write(
        &path,
        r#"{ "caught": 9, "missed": 1, "total_mutants": 10, "partial": true }"#,
    )
    .expect("写部分成果报告");
    assert!(
        super::reusable_report(&path, None, MutationTool::CargoMutants, 80.0).is_none(),
        "partial 部分成果不复用（下一轮重跑）"
    );

    // JSON 合法但无计数面 → 语义不可解析 → 不复用
    fs::write(&path, r#"{ "hello": 1 }"#).expect("写语义非法报告");
    assert!(
        super::reusable_report(&path, None, MutationTool::CargoMutants, 80.0).is_none(),
        "语义不可解析不复用"
    );

    // 文件缺失 → 不复用
    assert!(
        super::reusable_report(
            &dir.path().join("absent-seg.json"),
            None,
            MutationTool::CargoMutants,
            80.0,
        )
        .is_none(),
        "文件缺失不复用"
    );
}

/// 正向：跳过面 `EmptyDiff`——files 空清单 → `skip = EmptyDiff`、结论恒 Pass、
/// score / threshold 0.0 占位、feedback_text 空、MUST NOT Err（AC-7 null 观察
/// 期）；桶外文件不突变（全桶空同样 EmptyDiff——E10 桶外面）。
#[tokio::test]
async fn 跳过面_empty_diff空清单与桶外文件() {
    let ws = ChainWs::new("empty", CARGO_SEG_PASS);

    // 空清单
    let outcome = outcome_of(run(&ws, &[]).await.expect("EmptyDiff 面恒 Ok"));
    assert_eq!(outcome.skip, Some(MutationSkipReason::EmptyDiff));
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Pass,
        "null 观察期不判 fail"
    );
    assert_eq!((outcome.score, outcome.threshold), (0.0, 0.0), "0.0 占位");
    assert!(outcome.report_paths.is_empty() && outcome.feedback_text.is_empty());
    assert!(
        outcome.exec_id.is_empty(),
        "跳过面零 spawn ⇒ 不建 live 记录（空串）"
    );
    assert!(
        !foundation::layout::change_test_reports(&ws.root, ws.change)
            .join("exec-outputs")
            .exists(),
        "跳过面零 exec-outputs（与 static-check「零 spawn 不建记录」同口径）"
    );

    // 桶外文件（不落 app 桶——零突变面同样 EmptyDiff）
    let outside = vec!["other/lib.rs".to_owned()];
    let outcome = outcome_of(run(&ws, &outside).await.expect("桶外面恒 Ok"));
    assert_eq!(
        outcome.skip,
        Some(MutationSkipReason::EmptyDiff),
        "桶外文件不突变（E10）"
    );
}

/// 正向：跳过面 `NoExecutor`——node-test suite（框架无突变执行器）+ 落桶
/// 文件 → `skip = NoExecutor` 记 evidence 不 Err（AC-4：「框架设计上无执行
/// 器」与「工具没装」语义不同）。
#[tokio::test]
async fn 跳过面_no_executor_无执行器框架记evidence不err() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-mod-test-noexec-")
        .tempdir()
        .expect("建临时 workspace");
    let root = tmp.path();
    let config_dir = root.join(".dev-team");
    fs::create_dir_all(&config_dir).expect("建 .dev-team");
    fs::write(
        config_dir.join("config.json"),
        r#"{ "tests": [ { "root": "app", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } } ] }"#,
    )
    .expect("写 config");

    let runner = ProcessMutation::new();
    let files = vec!["app/src/add.test.mjs".to_owned()];
    let output = runner
        .run(
            &root.to_string_lossy(),
            "demo-change",
            &files,
            "patch",
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
        .expect("NoExecutor 面恒 Ok");
    let outcome = outcome_of(output);
    assert_eq!(outcome.skip, Some(MutationSkipReason::NoExecutor));
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Pass,
        "跳过面不判 fail"
    );
    assert_eq!(outcome.fault, None, "跳过面 fault = None（字面量随动锚）");
    assert!(
        outcome.feedback_text.is_empty(),
        "NoExecutor evidence 记 PhaseLog 面（本载荷零反馈）"
    );
    assert!(outcome.exec_id.is_empty(), "跳过面不建 live 记录");
}

/// 异常：E5 显式 Err 面——报告目录不可建（`openspec/changes/<change>` 被文件
/// 占位）→ 写盘失败显式 `Err` 停给用户（不静默跳过不部分结论）。
#[tokio::test]
async fn 显式err面_写盘失败停给用户() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-mod-test-e5-")
        .tempdir()
        .expect("建临时 workspace");
    let root = tmp.path();
    let config_dir = root.join(".dev-team");
    fs::create_dir_all(&config_dir).expect("建 .dev-team");
    fs::write(
        config_dir.join("config.json"),
        r#"{ "tests": [ { "root": "app", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } } ] }"#,
    )
    .expect("写 config");
    // `openspec/changes/<change>` 占位为文件 → 报告目录 create_dir_all 必败
    let changes_dir = root.join("openspec").join("changes");
    fs::create_dir_all(&changes_dir).expect("建 changes 目录");
    fs::write(changes_dir.join("demo-change"), "占位文件").expect("写占位文件");

    let runner = ProcessMutation::new();
    let files = vec!["app/src/lib.rs".to_owned()];
    let error = runner
        .run(
            &root.to_string_lossy(),
            "demo-change",
            &files,
            "patch",
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
        .expect_err("写盘失败应显式 Err");
    assert!(
        error.contains("突变报告目录创建失败"),
        "E5 写盘失败记因可修面: {error}"
    );
}

/// 边界（AC-10）：summary 零回写——summary 在位 → 执行前后字节逐字相等（读
/// `Value` 索引分不出「零回写」与「回写后又清空」，字节比对才证得住回填面
/// 不存在），预置 `mutation` 值未被归并块覆盖；summary 缺席 → run 仍 `Ok` 且
/// 不新建该文件。
#[tokio::test]
async fn summary零回写_在位不改写不在位不新建() {
    let ws = ChainWs::new("no-backfill", CARGO_SEG_PASS).with_summary();
    let before = read_summary_bytes(&ws);
    let files = vec!["app/src/lib.rs".to_owned()];

    let outcome = outcome_of(run(&ws, &files).await.expect("执行链应成功"));
    assert_eq!(
        (outcome.score, outcome.threshold),
        (90.0, 80.0),
        "载荷展示口径（score / threshold）"
    );
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.timeout,
            outcome.counts.compile_error,
            outcome.counts.runtime_error,
            outcome.counts.ignored,
            outcome.counts.total,
        ),
        (9, 1, 0, 0, 0, 0, 10),
        "载荷计数七字段"
    );

    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "执行前后 summary.json 字节逐字相等（MUST NOT 落盘归并块）"
    );
    let summary = read_summary(&ws);
    assert!(
        summary["mutation"].is_null(),
        "预置 mutation 值未被归并块覆盖: {summary}"
    );
    assert!(
        !summary
            .as_object()
            .expect("顶层对象")
            .contains_key("coverage"),
        "summary 面零 coverage 键: {summary}"
    );

    // 缺席面：ChainWs 无 summary → 不新建该文件
    let ws = ChainWs::new("no-summary", CARGO_SEG_PASS);
    run(&ws, &files).await.expect("summary 不在位不崩");
    assert!(!summary_path(&ws).exists(), "summary 缺席面零写入");
}

// ---------------------------------------------------------------------------
// 执行链（假 spawn）用例：js suite 全链 / 段中断 / 多 suite 多阈值 / 组合根链路
// ---------------------------------------------------------------------------

/// 正向：**js suite 全链（Stryker）**——vitest suite 零预置段报告（不走复用门）
/// 经假 spawn 真执行 node 直启段 → `ToolStepOutput::MutationTest` 载荷全字段 +
/// 段级 / 归并报告落盘，summary 面零回写（AC-10 字节判据）；记录面 argv 逐参
///（`node <本地 Stryker 入口> run <config>`）与 spawn cwd 断言（AC-4 js 族 →
/// Stryker；执行链按 Mock 表走假 spawn）。
#[tokio::test]
async fn 执行链js_suite全链stryker假spawn产出() {
    let window = SpawnWindow::enter("js-chain");
    let ws = ChainWs::with_config("js-chain", VITEST_CONFIG).with_summary();
    let before = read_summary_bytes(&ws);
    let suite_cwd = ws.root.join("app");
    window.install_stryker(&suite_cwd);
    let reports = foundation::layout::change_test_reports(&ws.root, ws.change);
    let mutation_dir = reports.join("app_vitest").join("mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    window.set_out(STRYKER_SEG_PASS);
    window.set_report(&report_path);

    let files = vec!["app/src/a.ts".to_owned()];
    let output = run(&ws, &files).await.expect("js 全链应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    assert_eq!(outcome.skip, None, "已执行形态 skip 恒 None");
    assert_eq!((outcome.score, outcome.threshold), (90.0, 80.0));
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.timeout,
            outcome.counts.compile_error,
            outcome.counts.runtime_error,
            outcome.counts.ignored,
            outcome.counts.total,
        ),
        (9, 1, 0, 0, 0, 0, 10),
        "Stryker metrics 面归位计数"
    );
    assert!(
        outcome.feedback_text.is_empty(),
        "Pass 恒空串（达标零反馈）"
    );
    assert_eq!(outcome.report_paths.len(), 2, "段级 + 归并报告");
    assert!(
        outcome.report_paths[0].ends_with("app_vitest/mutation/mutation-seg-0.json"),
        "段级报告落位: {:?}",
        outcome.report_paths
    );
    assert!(
        outcome.report_paths[1].ends_with("app_vitest/mutation/mutation.json"),
        "归并块报告落位: {:?}",
        outcome.report_paths
    );
    assert!(
        outcome.report_paths.iter().all(|path| !path.contains('\\')),
        "报告路径 POSIX 形态"
    );

    // summary 面零回写（AC-10）：字节判据 + 预置 mutation 值未被覆盖
    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "js 全链执行前后 summary.json 字节逐字相等"
    );
    let summary = read_summary(&ws);
    assert!(
        summary["mutation"].is_null(),
        "载荷归并块 MUST NOT 落 summary.json: {summary}"
    );

    // 假 spawn 执行链证据：恰一次 spawn（非复用门路径）+ argv 逐参 + cwd
    let records = window.records();
    assert_eq!(records.len(), 1, "js 段恰一次假 spawn（执行链非复用门）");
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    let entry = suite_cwd.join("node_modules/@stryker-mutator/core/bin/stryker.js");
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
    assert_eq!(cwd, to_posix(&suite_cwd), "spawn cwd = suite 执行目录");
}

/// 异常：**段中断 → `conclusion = Error`**（双时点②即时反馈面）——suite1
/// （app）经假 spawn 正常完成产报告，suite2（src-tauri）假 spawn 非零退出且无
/// JSON 段报告 → 中断：错误摘要 + 已产报告路径清单进 `feedback_text`、不等汇总
/// （summary mutation 位保持 null、部分结论不落位）（AC-6 / AC-7）。
#[tokio::test]
async fn 段中断_conclusion_error即时反馈不等汇总() {
    let window = SpawnWindow::enter("interrupt");
    let ws = ChainWs::with_config("interrupt", TWO_RUST_CONFIG).with_summary();
    let before = read_summary_bytes(&ws);
    window.install_fake_cargo(&ws.root.join("app"));
    window.install_fake_cargo(&ws.root.join("src-tauri"));
    window.set_cargo_outcomes(CARGO_SEG_PASS); // suite1 面：90 ≥ 80 达标完成（报告文件落位）
    window.set_alt("src-tauri_rust", SEG_INTERRUPT_GARBAGE, Some(101)); // suite2 面：非零退出 + 零段报告（ALT 命中不写 outcomes）

    let files = vec![
        "app/src/lib.rs".to_owned(),
        "src-tauri/src/main.rs".to_owned(),
    ];
    let output = run(&ws, &files).await.expect("中断面产 Ok 载荷（非 Err）");
    let outcome = outcome_of(output);

    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Error,
        "段中断即时收束（不等汇总）"
    );
    assert_eq!(outcome.skip, None, "中断面非跳过");
    assert_eq!(
        (outcome.score, outcome.threshold),
        (90.0, 80.0),
        "已产部分仅 suite1 归并块、阈值取首块"
    );
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.total,
        ),
        (9, 1, 10)
    );

    let feedback = &outcome.feedback_text;
    assert!(
        feedback.contains("突变执行中断"),
        "错误摘要在案: {feedback}"
    );
    assert!(
        feedback.contains("退出码 101") && feedback.contains("未产出可解析 JSON 报告"),
        "记因面（非零退出 + 无段报告）: {feedback}"
    );
    assert!(
        feedback.contains("已产报告路径")
            && feedback.contains("mutation-seg-0.json")
            && feedback.contains("mutation.json"),
        "已产报告路径清单（报告指引式）: {feedback}"
    );

    // report_paths 恰为 suite1 的段级 + 归并报告（suite2 中断不产）
    assert_eq!(outcome.report_paths.len(), 2, "{:?}", outcome.report_paths);
    assert!(
        outcome.report_paths.iter().all(|path| !path.contains('\\')),
        "报告路径 POSIX 形态"
    );

    // 不等汇总：summary 零回写（字节判据）——部分结论不落位
    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "中断面 summary.json 字节逐字相等（无回填动作）"
    );
    assert!(
        read_summary(&ws)["mutation"].is_null(),
        "中断面 MUST NOT 落归并块"
    );
    // rust 桶中断零保留（保留面只属 Stryker 失败桶的临时产物）
    assert!(
        !outcome.feedback_text.contains("保留的失败段"),
        "rust 中断无保留段: {}",
        outcome.feedback_text
    );

    // 假 spawn 执行链证据：两 suite 各一次、argv 携各自 plan 段补丁路径
    let records = window.records();
    assert_eq!(records.len(), 2, "两 suite 各恰一次假 spawn");
    assert_eq!(records[0].argv[0], "mutants");
    assert_eq!(
        records[0].argv[1], "--test-tool=nextest",
        "测试工具档（测试框架统一为 nextest）"
    );
    assert_eq!(
        records[0].argv[2], "--workspace",
        "workspace 突变面（混合 workspace 全成员）"
    );
    assert!(
        records[0].argv[4].contains("app_rust"),
        "suite1 段补丁路径: {:?}",
        records[0].argv
    );
    assert!(
        records[1].argv[4].contains("src-tauri_rust"),
        "suite2 段补丁路径: {:?}",
        records[1].argv
    );
}

/// 边界：**多 suite 多阈值（80 / 70）逐 suite 判定**——全过 → `Pass` 零反馈；
/// 有败 → `Fail` 即使归并块（24/30 = 80 ≥ 首块阈值 80）判 pass（门禁结论以逐
/// suite 全过为准，风险 6 留痕）；归并块阈值取首块（AC-4 / AC-5 归并口径）。
#[tokio::test]
async fn 逐suite多阈值判定_全过pass有败fail首块阈值() {
    let window = SpawnWindow::enter("multi-threshold");
    let files = vec![
        "app/src/lib.rs".to_owned(),
        "src-tauri/src/main.rs".to_owned(),
    ];

    // run1：全过（app 90 ≥ 80、src-tauri 75 ≥ 70）
    let ws1 = ChainWs::with_config("all-pass", TWO_RUST_CONFIG).with_summary();
    let ws1_before = read_summary_bytes(&ws1);
    window.install_fake_cargo(&ws1.root.join("app"));
    window.install_fake_cargo(&ws1.root.join("src-tauri"));
    window.set_cargo_outcomes(CARGO_SEG_PASS); // 90
    window.set_cargo_outcomes_alt("src-tauri_rust", &cargo_seg(15, 5)); // 75
    let all_pass = outcome_of(run(&ws1, &files).await.expect("全过面应 Ok"));
    assert_eq!(all_pass.conclusion, MutationTestConclusion::Pass);
    assert!(
        all_pass.feedback_text.is_empty(),
        "达标零反馈: {}",
        all_pass.feedback_text
    );
    assert_eq!(
        (all_pass.score, all_pass.threshold),
        (80.0, 80.0),
        "归并 (24+6)/30 = 80.0、阈值取首块 80"
    );
    assert_eq!(
        (
            all_pass.counts.killed,
            all_pass.counts.survived,
            all_pass.counts.total,
        ),
        (24, 6, 30),
        "归并计数 = 段计数求和"
    );
    assert_eq!(all_pass.report_paths.len(), 4, "两 suite 各段级 + 归并报告");
    assert_eq!(window.records().len(), 2, "两 suite 各一次假 spawn");
    assert_eq!(
        read_summary_bytes(&ws1),
        ws1_before,
        "多 suite 归并块 MUST NOT 落 summary.json（字节判据）"
    );
    assert!(
        read_summary(&ws1)["mutation"].is_null(),
        "预置 mutation 值未被归并块覆盖"
    );

    // run2：app 50 < 80 → Fail（src-tauri 95 ≥ 70 过）
    window.reset_records();
    let ws2 = ChainWs::with_config("has-fail", TWO_RUST_CONFIG).with_summary();
    let ws2_before = read_summary_bytes(&ws2);
    window.install_fake_cargo(&ws2.root.join("app"));
    window.install_fake_cargo(&ws2.root.join("src-tauri"));
    window.set_cargo_outcomes(CARGO_SEG_FAIL); // 50
    window.set_cargo_outcomes_alt("src-tauri_rust", &cargo_seg(19, 1)); // 95
    let has_fail = outcome_of(run(&ws2, &files).await.expect("有败面应 Ok"));
    assert_eq!(
        has_fail.conclusion,
        MutationTestConclusion::Fail,
        "逐 suite 有败即 Fail"
    );
    assert_eq!((has_fail.score, has_fail.threshold), (80.0, 80.0));
    assert!(
        has_fail.score >= has_fail.threshold,
        "归并块判 pass 却仍 Fail——门禁以逐 suite 全过为准（风险 6 留痕）"
    );
    let feedback = &has_fail.feedback_text;
    assert!(
        feedback.contains("- app_rust: score 50 < threshold 80"),
        "未达标 suite 明细: {feedback}"
    );
    assert!(
        !feedback.contains("- src-tauri_rust"),
        "达标 suite 不入未达标清单: {feedback}"
    );
    assert!(
        feedback.contains("原始报告路径"),
        "报告路径清单: {feedback}"
    );
    assert_eq!(window.records().len(), 2, "两 suite 各一次假 spawn");
    assert_eq!(
        read_summary_bytes(&ws2),
        ws2_before,
        "未达阈面同样零回写（结论只走逐 suite 门禁）"
    );
}

// ---------------------------------------------------------------------------
// 组合根链路（LocalToolSteps → vcs 假件 → ProcessMutation 假 spawn）
// ---------------------------------------------------------------------------

/// 组合链路假 vcs（`ArchiveVcsPort` 进程内假件——记录 `(方法, root, base)` 双参
/// 透传，清单 / 补丁可编程产出；归档 git 缝不触即炸）。
struct FakeVcs {
    files: Vec<String>,
    patch: String,
    calls: Mutex<Vec<(&'static str, String, String)>>,
}

impl FakeVcs {
    fn new(files: Vec<String>, patch: &str) -> Self {
        Self {
            files,
            patch: patch.to_owned(),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// 调用记录快照（方法名 / root POSIX / base 透传断言面）。
    fn calls(&self) -> Vec<(&'static str, String, String)> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl ArchiveVcsPort for FakeVcs {
    fn change_edit_set(&self, root: &Path, base: &str) -> Result<Vec<String>, String> {
        self.calls.lock().expect("calls 锁不可中毒").push((
            "change_edit_set",
            to_posix(root),
            base.to_owned(),
        ));
        Ok(self.files.clone())
    }

    fn change_edit_patch(&self, root: &Path, base: &str) -> Result<String, String> {
        self.calls.lock().expect("calls 锁不可中毒").push((
            "change_edit_patch",
            to_posix(root),
            base.to_owned(),
        ));
        Ok(self.patch.clone())
    }

    fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn commit_paths(
        &self,
        _main_root: &Path,
        _paths: &[&str],
        _message: &str,
    ) -> Result<(), String> {
        unimplemented!("组合根链路不触归档 git缝")
    }
    fn remove_worktree(&self, _main_root: &Path, _worktree: &Path) -> Result<(), String> {
        unimplemented!("组合根链路不触归档 git 缝")
    }
    fn restore_baseline(&self, _worktree: &Path, _exclusions: &[&str]) -> Result<String, String> {
        unimplemented!("组合根链路不触基线恢复缝")
    }
}

/// 组合链路假 store（`ChangeStateStore` 进程内假件——MutationTest 分支只触
/// `get_change`（id → 记录 → name 解析）与 `append_step`（审计落行）两缝，
/// 其余读写面触发即用例错位显式炸出）。
struct FakeStore {
    change: Mutex<Option<ChangeStateRecord>>,
    steps: Mutex<Vec<StepStateRecord>>,
}

impl FakeStore {
    fn new() -> Self {
        Self {
            change: Mutex::new(None),
            steps: Mutex::new(Vec::new()),
        }
    }

    /// 建档种子（id 归键、name 独立展示——id ≠ name 形态下解析面可辨）。
    fn seed_change(&self, id: &str, name: &str) {
        *self.change.lock().expect("change 锁不可中毒") = Some(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 0,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        });
    }

    /// 审计行回读（`append_step` 捕获面）。
    fn audit_rows(&self) -> Vec<StepStateRecord> {
        self.steps.lock().expect("steps 锁不可中毒").clone()
    }
}

impl ChangeStateStore for FakeStore {
    fn get_change(&self, id: &str) -> Result<Option<ChangeStateRecord>, StoreFault> {
        Ok(self
            .change
            .lock()
            .expect("change 锁不可中毒")
            .clone()
            .filter(|record| record.id == id))
    }

    fn append_step(&self, command: &StepCommand) -> Result<(), StoreFault> {
        let mut steps = self.steps.lock().expect("steps 锁不可中毒");
        let id = steps.len() as i64 + 1;
        steps.push(StepStateRecord {
            id,
            run_id: command.run_id.clone(),
            change_id: command.change_id.clone(),
            step_kind: command.step_kind,
            status: command.status.clone(),
            timestamp: command.timestamp,
            summary: command.summary.clone(),
            reference: command.reference.clone(),
        });
        Ok(())
    }

    fn list_change_records(&self) -> Result<Vec<ChangeStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn list_phase_records(&self, _change_id: &str) -> Result<Vec<PhaseStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn list_steps(
        &self,
        _change_id: &str,
        _run_id: Option<&str>,
    ) -> Result<Vec<StepStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn create_change_record(&self, _record: ChangeStateRecord) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn delete_change_record(&self, _id: &str) -> Result<bool, StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }

    fn delete_change_cascade(&self, _id: &str) -> Result<bool, StoreFault> {
        Ok(false)
    }
    fn start_phase(
        &self,
        _change_id: &str,
        _phase: &str,
        _now: i64,
    ) -> Result<PhaseStartState, StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn log_phase(&self, _command: &PhaseLogCommand) -> Result<u32, StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn apply_backtrack(&self, _command: &BacktrackCommand) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn amend_decision_session(
        &self,
        _change_id: &str,
        _phase: &str,
        _session_id: &str,
    ) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn set_archived(&self, _id: &str, _archived_at: i64) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn list_runs(&self, _change_id: &str) -> Result<Vec<RunStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn list_run_nodes(&self, _run_id: &str) -> Result<Vec<RunNodeStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn list_run_edges(&self, _run_id: &str) -> Result<Vec<RunEdgeStateRecord>, StoreFault> {
        unimplemented!("组合根链路不触该读面")
    }
    fn run_start(&self, _command: &RunStartCommand) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
    fn run_finish(&self, _command: &RunFinishCommand) -> Result<(), StoreFault> {
        unimplemented!("组合根链路不触该写面")
    }
}

/// 组合链路未触缝占位假件（MutationTest 分支不触发 static-check /
/// test-execution 两缝——触发即用例错位显式炸出）。
struct UnusedSeamRunner;

/// 组合链路未触缝占位假件（本变更新形参的编译级补位：MutationTest 分支不触发
/// archi 门禁缝——触发即用例错位显式炸出）。
struct UnusedArchiSeam;

impl ArchiCheckRunner for UnusedArchiSeam {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _cancel: foundation::cancel::CancelFlag,
    ) -> BoxToolFuture {
        let error = "组合根链路不触架构漂移门禁缝".to_owned();
        Box::pin(async move { Err::<ToolStepOutput, String>(error) })
    }
}

impl StaticCheckRunner for UnusedSeamRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: foundation::cancel::CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        let error = "组合根链路不触静态检查缝".to_owned();
        Box::pin(async move { Err::<ToolStepOutput, String>(error) })
    }
}

impl TestExecutionRunner for UnusedSeamRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: foundation::cancel::CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        let error = "组合根链路不触测试执行缝".to_owned();
        Box::pin(async move { Err::<ToolStepOutput, String>(error) })
    }
}

/// 组合：**组合根链路**——`LocalToolSteps` MutationTest 分支 → fake vcs（清单 /
/// 补丁唯一入口假件，`base` 恒 `HEAD`）→ 真实 `ProcessMutation::run` 四参（假
/// spawn 主链）→ outcome 载荷逐字段断言；id → 记录 → name 解析（报告目录携
/// `demo-change`）、vcs 补丁切片 + suite 根前缀剥离注入 `--in-diff` 段补丁、
/// 审计行落账（AC-3 / E3 / E11）。
#[tokio::test]
async fn 组合根链路_localtoolsteps_vcs假件_processmutation假spawn() {
    let window = SpawnWindow::enter("combo-root");
    let ws = ChainWs::with_config("combo-root", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_cargo_outcomes(CARGO_SEG_PASS);
    // canned stdout：假 spawn 向 stdout 吐进度行（记录正文的「脚本真实输出」面）
    window.set_out(
        "mutation progress line
",
    );

    let vcs = Arc::new(FakeVcs::new(vec!["app/src/lib.rs".to_owned()], COMBO_PATCH));
    let store = Arc::new(FakeStore::new());
    store.seed_change(COMBO_CHANGE_ID, "demo-change");
    let steps = LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(UnusedSeamRunner),
        Arc::new(UnusedSeamRunner),
        Arc::new(ProcessMutation::new()),
        Arc::new(UnusedArchiSeam),
        None,
        Arc::clone(&vcs) as Arc<dyn ArchiveVcsPort>,
        Arc::clone(&store) as Arc<dyn ChangeStateStore>,
        "run-combo-0001".to_owned(),
    );

    // 上抛录制：`ProcessMutation` → `execute` 在 live `.log` 创建后 emit 一次
    let seen: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorder = Arc::clone(&seen);
    let sink = OutputRefSink::new(move |exec_id: &str| {
        recorder
            .lock()
            .expect("上抛记录锁不可中毒")
            .push(exec_id.to_owned());
    });
    let output = steps
        .run(ToolStepRequest {
            root: ws.root_str(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::MutationTest {
                change_id: COMBO_CHANGE_ID.to_owned(),
            },
            on_output_ref: Some(sink),
        })
        .await
        .expect("组合根链路应成功");
    let outcome = outcome_of(output);

    // outcome 载荷逐字段（真实 execute 主链 + 假 spawn）
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    assert_eq!(outcome.skip, None, "fake vcs 清单入桶——非 EmptyDiff");
    assert_eq!((outcome.score, outcome.threshold), (90.0, 80.0));
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.timeout,
            outcome.counts.compile_error,
            outcome.counts.runtime_error,
            outcome.counts.ignored,
            outcome.counts.total,
        ),
        (9, 1, 0, 0, 0, 0, 10)
    );
    assert!(outcome.feedback_text.is_empty(), "Pass 恒空串");
    assert_eq!(outcome.report_paths.len(), 2, "段级 + 归并报告");

    // name 解析：报告目录经记录 name（demo-change）派生（id ≠ name 可辨）
    let reports = foundation::layout::change_test_reports(&ws.root, "demo-change");
    assert!(
        outcome.report_paths[0].starts_with(&to_posix(&reports))
            && outcome.report_paths[0].contains("/demo-change/"),
        "报告目录携 name: {:?}",
        outcome.report_paths
    );

    // vcs 双参透传（清单 / 补丁唯一入口、base 恒 HEAD，各恰一次）
    let root_posix = to_posix(&ws.root);
    assert_eq!(
        vcs.calls(),
        vec![
            ("change_edit_set", root_posix.clone(), "HEAD".to_owned()),
            ("change_edit_patch", root_posix, "HEAD".to_owned()),
        ],
        "vcs 取数双缝按序各一次"
    );

    // 段补丁 = vcs 补丁切片 + suite 根前缀剥离（清单匹配恒项目根相对、落盘段
    // 补丁路径剥 suite 根——cargo mutants 以 spawn cwd 相对路径匹配 `--in-diff`）
    let seg_patch = reports
        .join("app_rust")
        .join("mutation")
        .join("mutation-seg-0.patch");
    assert_eq!(
        fs::read_to_string(&seg_patch).expect("段补丁在盘"),
        COMBO_PATCH_STRIPPED,
        "vcs 补丁经切片 + suite 根前缀剥离注入 --in-diff 段补丁"
    );

    // 假 spawn 主链在位（执行链按 Mock 表走假 spawn）
    let records = window.records();
    assert_eq!(records.len(), 1, "真实 execute 主链恰一次假 spawn");
    assert_eq!(records[0].argv[0], "mutants", "argv 首 token");
    assert_eq!(
        records[0].argv[1], "--test-tool=nextest",
        "测试工具档（测试框架统一为 nextest）"
    );
    assert_eq!(records[0].argv[2], "--workspace", "workspace 突变面");
    assert_eq!(records[0].argv[3], "--in-diff", "段补丁入参位");

    // 输出记录面：上抛恰一次且与终态 exec_id 同值（同 id 收口）；`.log` 在案、
    // 内容含桶分隔头 + 假 spawn 的真实输出；`.cmd` sidecar 携展开后的命令
    let emitted = seen.lock().expect("上抛记录锁不可中毒").clone();
    assert_eq!(
        emitted.len(),
        1,
        "上抛恰一次（跳过面之后、逐桶 spawn 之前）: {emitted:?}"
    );
    assert_eq!(
        emitted[0], outcome.exec_id,
        "运行中上抛 id 与终态 exec_id 同值（同 id 收口）"
    );
    let exec_dir = reports.join("exec-outputs");
    let log_path = exec_dir.join(format!("{}.log", outcome.exec_id));
    let log = fs::read_to_string(&log_path).expect("输出记录在案");
    assert!(
        log.contains("=== app_rust (rust) · files=1 ==="),
        "记录正文携桶分隔头: {log}"
    );
    assert!(
        log.contains("mutation progress line"),
        "记录正文 = 假 spawn 真实输出（stdout + stderr 合并流）: {log}"
    );
    let cmd = fs::read_to_string(exec_dir.join(format!("{}.cmd", outcome.exec_id)))
        .expect("命令 sidecar 在案");
    assert!(
        cmd.contains("=== app_rust (rust) · files=1 ===")
            && cmd.contains("cargo mutants --test-tool=nextest"),
        "sidecar 携桶段头 + 展开后的命令: {cmd}"
    );

    // 审计行（StepKind::MutationTest，摘要携 conclusion / score / threshold）
    let rows = store.audit_rows();
    assert_eq!(rows.len(), 1, "恰一条审计行");
    assert_eq!(rows[0].step_kind.as_str(), "mutation_test");
    assert_eq!(rows[0].status, "ok");
    assert_eq!(rows[0].run_id, "run-combo-0001");
    assert_eq!(rows[0].change_id, COMBO_CHANGE_ID);
    assert!(
        rows[0]
            .summary
            .contains("mutation_test conclusion=pass score=90 threshold=80"),
        "审计摘要: {}",
        rows[0].summary
    );
}

/// 边界（E10）：suite 归桶——文件按 suite.root POSIX 前缀归桶（最长前缀匹
/// 配）、跨 suite 文件只归一桶、桶外文件不入桶、全空桶 → EmptyDiff 判定归
/// 调用方；锚点归一（`.` / 空串 = 全匹配锚）。
#[test]
fn suite归桶_前缀匹配与跨桶单归与锚点归一() {
    let root = Path::new("/ws");
    let suites = vec![
        config::TestSuite {
            root: "app".to_owned(),
            framework: TestFramework::Rust,
            cwd: ".".to_owned(),
            config: None,
            includes: None,
            excludes: None,
            coverage: config::CoverageThresholds {
                lines: 80.0,
                branches: 70.0,
                functions: 75.0,
            },
            mutation: MutationConfig {
                cwd: None,
                score: 80.0,
                ignore_patterns: None,
            },
        },
        config::TestSuite {
            root: "app/nested".to_owned(),
            framework: TestFramework::Vitest,
            cwd: ".".to_owned(),
            config: None,
            includes: None,
            excludes: None,
            coverage: config::CoverageThresholds {
                lines: 80.0,
                branches: 70.0,
                functions: 75.0,
            },
            mutation: MutationConfig {
                cwd: None,
                score: 70.0,
                ignore_patterns: None,
            },
        },
    ];
    let files = vec![
        "app/src/lib.rs".to_owned(),
        "app/nested/deep.ts".to_owned(),
        "outside/other.rs".to_owned(),
        // Windows 反斜杠入参归一 POSIX 后归桶
        "app\\src\\win.rs".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);

    // 最长前缀匹配：app/nested/deep.ts 归 nested 桶（最具体）、app/src/* 归 app 桶
    assert_eq!(
        buckets[0].files,
        vec!["app/src/lib.rs", "app/src/win.rs"],
        "app 桶（POSIX 归一后排序去重）"
    );
    assert_eq!(
        buckets[1].files,
        vec!["app/nested/deep.ts"],
        "nested 桶（最长前缀）"
    );
    // plan id / 框架 / 阈值 / 执行器绑定面
    assert_eq!(
        buckets[0].plan_id, "app_rust",
        "plan id = derive_plan_id(root, framework)"
    );
    assert_eq!(buckets[1].plan_id, "app_nested_vitest");
    assert_eq!(buckets[0].threshold, 80.0, "逐 suite 阈值");
    assert_eq!(buckets[1].threshold, 70.0);
    assert_eq!(
        buckets[0].tool,
        Some(MutationTool::CargoMutants),
        "rust → cargo-mutants"
    );
    assert_eq!(
        buckets[1].tool,
        Some(MutationTool::Stryker),
        "vitest → Stryker"
    );

    // 全空桶 → 调用方判 EmptyDiff（桶外文件不突变）
    let outside_buckets = bucket_suites(root, &suites, &["ghost/x.rs".to_owned()]);
    assert!(
        outside_buckets.iter().all(|bucket| bucket.files.is_empty()),
        "桶外文件零归桶（E10）"
    );

    // 锚点归一：`.` / 空串 / 尾斜杠 → 全匹配锚
    assert_eq!(normalize_root("."), ".", "`.` 恒全匹配锚");
    assert_eq!(normalize_root(""), ".", "空串归一 `.`");
    assert_eq!(normalize_root("app/"), "app", "尾斜杠剥离");
    assert_eq!(normalize_root("app\\"), "app", "反斜杠归一 POSIX");
}

/// 边界（AC-4）：突变执行框架矩阵——rust → cargo-mutants、js 族（jest /
/// vitest / vite-plus）→ Stryker、node-test / bun / go / pytest → None（跳过
/// 记 evidence 不 Err）；框架线格式名逐字。
#[test]
fn 执行框架矩阵_三族封闭() {
    assert_eq!(
        mutation_tool(&TestFramework::Rust),
        Some(MutationTool::CargoMutants)
    );
    assert_eq!(
        mutation_tool(&TestFramework::Jest),
        Some(MutationTool::Stryker)
    );
    assert_eq!(
        mutation_tool(&TestFramework::Vitest),
        Some(MutationTool::Stryker)
    );
    assert_eq!(
        mutation_tool(&TestFramework::VitePlus),
        Some(MutationTool::Stryker)
    );
    for framework in [
        TestFramework::NodeTest,
        TestFramework::Bun,
        TestFramework::Go,
        TestFramework::Pytest,
    ] {
        assert_eq!(
            mutation_tool(&framework),
            None,
            "{framework:?} 无突变执行器（跳过记 evidence 不 Err）"
        );
    }
    // 框架线格式名逐字（CLI 注册表键同串）
    assert_eq!(framework_name(&TestFramework::Rust), "rust");
    assert_eq!(framework_name(&TestFramework::VitePlus), "vite-plus");
    assert_eq!(framework_name(&TestFramework::NodeTest), "node-test");
}

/// 边界（E9）：突变常量值锚定（`MutationConfig` 三字段穷尽解构——workspace
/// 定制 `ignore_patterns` 经该字段进 sandbox 排除面）；模块级突变范围展开的
/// 估算阈值 `MODULE_MUTATION_ESTIMATE_LIMIT` 同点锚定（代码常量，MUST NOT 进
/// `suite.mutation` / config schema——穷尽解构零新字段即其反向锚）。
#[test]
fn 突变常量锚定与config字段穷尽解构() {
    assert_eq!(
        MUTATION_JOBS_DIVISOR, 4,
        "worker 并发除数 4（每份 worker 吃 4 核）"
    );
    assert_eq!(MUTATION_TEST_THREADS, 4, "单 worker 内测试线程 4");
    assert_eq!(PER_MUTANT_TIMEOUT_SECS, 300, "per-mutant 超时 300 秒");

    assert_eq!(
        EST_MUTANTS_PER_FILE, 22,
        "单文件突变体密度（实测 21.6 取上界）"
    );
    assert_eq!(
        MODULE_MUTATION_ESTIMATE_LIMIT, 3000.0,
        "模块级突变范围展开估算阈值 = 3000.0 突变体（代码常量，不进 config schema）"
    );

    // MutationConfig 三字段穷尽解构（无 `..`——新增字段须同步本断言）
    let config = MutationConfig {
        cwd: None,
        score: 80.0,
        ignore_patterns: Some(vec!["legacy/**".to_owned()]),
    };
    let MutationConfig {
        cwd,
        score,
        ignore_patterns,
    } = config;
    assert_eq!(cwd, None);
    assert_eq!(score, 80.0);
    assert_eq!(
        ignore_patterns.as_deref(),
        Some(&["legacy/**".to_owned()][..])
    );
}

/// 跳过面产出形态（`skip_outcome` 直测）：结论恒 Pass、0.0 占位、零清单零
/// 反馈（null 观察期载荷面单点）。
#[test]
fn 跳过面产出形态_恒pass零占位() {
    for reason in [
        MutationSkipReason::EmptyDiff,
        MutationSkipReason::NoExecutor,
    ] {
        let output = skip_outcome(reason);
        let outcome = outcome_of(output);
        assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
        assert_eq!(outcome.skip, Some(reason));
        assert_eq!((outcome.score, outcome.threshold), (0.0, 0.0));
        assert!(outcome.report_paths.is_empty() && outcome.feedback_text.is_empty());
    }
}

/// 段级解析路由（`parse_seg` 消费面）与产出模型面：`MutationSegReport` 三字段
/// / `MutationTool` 两值自持（纯层 fixtures 直驱——E4 零 spawn 零 Tauri）。
#[test]
fn 段级解析路由与产出模型面() {
    let cargo =
        super::parse_seg(MutationTool::CargoMutants, CARGO_SEG_PASS).expect("cargo 段解析应成功");
    assert_eq!(cargo.tool, MutationTool::CargoMutants);
    assert_eq!(cargo.measured.killed, 9);
    // 真实 outcomes.json 无 durationMs 键 → 0.0（自适应速率回落静态初值——
    // run_suite「工具未携 → 静态初值续用」既有口径）
    assert_eq!(cargo.duration_ms, 0.0);

    let stryker_raw = r#"{ "metrics": { "killed": 3, "survived": 1, "totalMutants": 4 } }"#;
    let stryker =
        super::parse_seg(MutationTool::Stryker, stryker_raw).expect("stryker 段解析应成功");
    assert_eq!(stryker.tool, MutationTool::Stryker);
    assert_eq!(stryker.measured.total, 4);

    // 解析失败显式 Err（结构面严格——路由不吞）
    assert!(super::parse_seg(MutationTool::CargoMutants, "broken").is_err());
}

// ---------------------------------------------------------------------------
// 归桶过滤（mutate 清单消费面）：excludes 全桶 + Stryker 桶可插桩/测试文件
// 两规则（tool-scoped）——空桶跳过语义与假绿防线
// ---------------------------------------------------------------------------

/// 夹具小助手：suite 构造（excludes 缺省 None）。
fn filter_suite(root: &str, framework: TestFramework, excludes: Vec<&str>) -> config::TestSuite {
    config::TestSuite {
        root: root.to_owned(),
        framework,
        cwd: ".".to_owned(),
        config: None,
        includes: None,
        excludes: (!excludes.is_empty()).then(|| excludes_into_strings(excludes)),
        coverage: config::CoverageThresholds {
            lines: 80.0,
            branches: 70.0,
            functions: 75.0,
        },
        mutation: MutationConfig {
            cwd: None,
            score: 80.0,
            ignore_patterns: None,
        },
    }
}

/// `Vec<&str>` → `Vec<String>`。
fn excludes_into_strings(values: Vec<&str>) -> Vec<String> {
    values.into_iter().map(str::to_owned).collect()
}

/// 纯层：可插桩扩展名 allowlist + 测试文件剔除**仅 Stryker 桶**生效——vitest
/// 桶滤掉不可插桩扩展名与 `.test./.spec./__tests__` 标记，源文件留桶；rust 桶
///（cargo-mutants `--in-diff` 切片自滤）不受扩展名/测试文件约束。
#[test]
fn 归桶过滤_可插桩扩展名与测试文件仅stryker桶剔除() {
    let root = Path::new("/ws");
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec![
        "app/src/a.ts".to_owned(),
        "app/src/b.tsx".to_owned(),
        "app/src/c.vue".to_owned(),
        "app/README.md".to_owned(),
        "app/package.json".to_owned(),
        "app/src/styles.css".to_owned(),
        "app/src/logo.png".to_owned(),
        "app/src/a.test.ts".to_owned(),
        "app/src/b.spec.tsx".to_owned(),
        "app/src/__tests__/helper.ts".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);
    assert_eq!(
        buckets[0].files,
        vec![
            "app/src/a.ts".to_owned(),
            "app/src/b.tsx".to_owned(),
            "app/src/c.vue".to_owned(),
        ],
        "可插桩源文件留桶、不可插桩扩展名与测试文件剔除"
    );

    // rust 桶不受约束（`.rs` / 测试文件照入——cargo-mutants --in-diff 自滤）
    let suites = vec![filter_suite("app", TestFramework::Rust, Vec::new())];
    let files = vec![
        "app/src/lib.rs".to_owned(),
        "app/README.md".to_owned(),
        "app/tests/x.rs".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);
    assert_eq!(
        buckets[0].files,
        vec![
            "app/README.md".to_owned(),
            "app/src/lib.rs".to_owned(),
            "app/tests/x.rs".to_owned(),
        ],
        "rust 桶零扩展名/测试文件约束"
    );
}

/// 纯层：测试文件按 `.test` / `.spec` 标记反推同目录源码入 Stryker 桶；测试
/// 文件自身 / `.i.*` 生成物 / 盘上无对应源码的测试文件不入面。
#[test]
fn 归桶反推_测试文件映射源码与i文件过滤() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-infer-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path();
    for relative in [
        "app/src/a.ts",
        "app/src/a.test.ts",
        "app/src/b.tsx",
        "app/src/b.spec.tsx",
        "app/src/c.ts",
        "app/src/gen.i.ts",
        "app/src/gen.i.test.ts",
    ] {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录");
        fs::write(&path, "").expect("写源文件");
    }

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec![
        "app/src/a.test.ts".to_owned(),
        "app/src/b.spec.tsx".to_owned(),
        "app/src/c.ts".to_owned(),
        "app/src/gen.i.ts".to_owned(),
        "app/src/gen.i.test.ts".to_owned(),
        "app/src/missing.test.ts".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);
    assert_eq!(
        buckets[0].files,
        vec![
            "app/src/a.ts".to_owned(),
            "app/src/b.tsx".to_owned(),
            "app/src/c.ts".to_owned(),
        ],
        "测试文件反推同目录源码入面；测试文件自身 / `.i.*` / 无源码的反推不入"
    );
}

/// 纯层：Stryker 沙箱根取 LCA(suite root, test cwd, config 目录) 并夹回
/// workspace root；`mutation.cwd` 覆盖相对 suite root；rust 桶保持 test cwd。
#[test]
fn 归桶_lca沙箱根与测试cwd分离() {
    let root = Path::new("/ws");
    let mut suite = filter_suite("app/dbsheet", TestFramework::Jest, Vec::new());
    suite.cwd = "../../jest".to_owned();
    suite.config = Some("../../jest/projects/core/jest.config.js".to_owned());

    let buckets = bucket_suites(root, &[suite.clone()], &[]);
    assert_eq!(
        buckets[0].test_cwd,
        Path::new("/ws/jest"),
        "test cwd = suite root / suite.cwd"
    );
    assert_eq!(
        buckets[0].exec_dir,
        Path::new("/ws"),
        "沙箱根 = root / test cwd / config 目录的 LCA"
    );

    // 显式覆盖相对 suite root（tests[].root）：`../..` → /ws
    let mut overridden = suite.clone();
    overridden.mutation.cwd = Some("../..".to_owned());
    let buckets = bucket_suites(root, &[overridden], &[]);
    assert_eq!(
        buckets[0].exec_dir,
        Path::new("/ws"),
        "mutation.cwd 相对 suite root 解析"
    );

    // config 目录越出 workspace → LCA 夹回 workspace root
    let mut escaped = suite.clone();
    escaped.config = Some("../../../outside/jest.config.js".to_owned());
    let buckets = bucket_suites(root, &[escaped], &[]);
    assert_eq!(
        buckets[0].exec_dir,
        Path::new("/ws"),
        "LCA 越出 workspace → 夹回 root"
    );

    // rust 桶保持 test cwd（LCA 只服务 Stryker 沙箱）
    let mut rust = filter_suite("src-tauri", TestFramework::Rust, Vec::new());
    rust.cwd = "../jest".to_owned();
    let buckets = bucket_suites(root, &[rust], &[]);
    assert_eq!(
        buckets[0].exec_dir,
        Path::new("/ws/jest"),
        "rust 桶执行目录 = test cwd（--in-diff 相对匹配基准不变）"
    );
}

/// 现场同形（wpsweb dbsheet）：suite root 在 `applications/...` 深层，cwd 上溯
/// 五级到 workspace 根的 `jest/`——沙箱根 = 共同祖先（workspace root）；测试
/// 反推同目录源码入面、`.i.*` 与测试文件自身剔除。
#[test]
fn 归桶_wpsweb同形_沙箱根共同祖先与反推源码() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-mutation-wpsweb-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path();
    let suite_root = "applications/spreadsheet/core/app/dbsheet";
    for relative in [
        "applications/spreadsheet/core/app/dbsheet/dbUtil.ts",
        "applications/spreadsheet/core/app/dbsheet/dbUtil.test.ts",
        "applications/spreadsheet/core/app/dbsheet/dbUtil.i.ts",
        "applications/spreadsheet/core/app/dbsheet/utils/db_active_sheet.ts",
        "applications/spreadsheet/core/app/dbsheet/utils/db_active_sheet.test.ts",
    ] {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录");
        fs::write(&path, "").expect("写源文件");
    }

    let mut suite = filter_suite(suite_root, TestFramework::Jest, Vec::new());
    suite.cwd = "../../../../../jest".to_owned();
    suite.config = Some("../../../../../jest/projects/spreadsheet/core/jest.config.js".to_owned());

    let files = vec![
        "applications/spreadsheet/core/app/dbsheet/dbUtil.i.ts".to_owned(),
        "applications/spreadsheet/core/app/dbsheet/dbUtil.test.ts".to_owned(),
        "applications/spreadsheet/core/app/dbsheet/utils/db_active_sheet.test.ts".to_owned(),
    ];
    let buckets = bucket_suites(root, &[suite], &files);

    assert_eq!(
        buckets[0].test_cwd,
        root.join("jest"),
        "测试目录 = workspace root/jest（五级上溯）"
    );
    assert_eq!(
        buckets[0].exec_dir, root,
        "沙箱根 = 共同祖先（workspace root）"
    );
    assert_eq!(
        buckets[0].files,
        vec![
            "applications/spreadsheet/core/app/dbsheet/dbUtil.ts".to_owned(),
            "applications/spreadsheet/core/app/dbsheet/utils/db_active_sheet.ts".to_owned(),
        ],
        "测试文件反推源码入面；.i.* 与测试文件自身剔除"
    );
}

/// 纯层：`suite.excludes` 全桶消费（CLI `isFileExcluded` 口径）——vitest 与
/// rust 桶各自的 excludes 命中即不入桶。
#[test]
fn 归桶过滤_excludes全桶消费() {
    let root = Path::new("/ws");
    let suites = vec![
        filter_suite("app", TestFramework::Vitest, vec!["src/generated/**"]),
        filter_suite("src-tauri", TestFramework::Rust, vec!["**/*_schema.rs"]),
    ];
    let files = vec![
        "app/src/keep.ts".to_owned(),
        "app/src/generated/bindings.ts".to_owned(),
        "src-tauri/src/keep.rs".to_owned(),
        "src-tauri/src/foo_schema.rs".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);
    assert_eq!(
        buckets[0].files,
        vec!["app/src/keep.ts".to_owned()],
        "vitest 桶 excludes 命中剔除"
    );
    assert_eq!(
        buckets[1].files,
        vec!["src-tauri/src/keep.rs".to_owned()],
        "rust 桶 excludes 命中剔除（全桶口径）"
    );
}

/// 全链：Stryker 桶全滤空（只喂不可插桩文件 / 盘上无对应源码的测试文件——fixture
/// 不建 `app/src/a.ts`，反推源不存在）→ `EmptyDiff` skip（Pass、mutation 位
/// null、**零 spawn**——dry-run 0 mutant → score 100.0 假绿路径不可达）。
#[tokio::test]
async fn 全桶滤空_emptydiff零spawn假绿防线() {
    let window = SpawnWindow::enter("filter-empty");
    let ws = ChainWs::with_config("filter-empty", VITEST_CONFIG).with_summary();
    let before = read_summary_bytes(&ws);
    let files = vec![
        "app/README.md".to_owned(),
        "app/package.json".to_owned(),
        "app/src/a.test.ts".to_owned(),
    ];
    let output = run(&ws, &files).await.expect("空突变面产 Ok 载荷");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Pass,
        "跳过面恒 Pass"
    );
    assert_eq!(
        outcome.skip,
        Some(MutationSkipReason::EmptyDiff),
        "全滤空 → EmptyDiff（mutation 位 null 观察期）"
    );
    assert_eq!(
        (outcome.score, outcome.threshold),
        (0.0, 0.0),
        "跳过面占位计"
    );
    assert!(
        outcome.report_paths.is_empty(),
        "零段零报告: {:?}",
        outcome.report_paths
    );
    assert!(window.records().is_empty(), "零 spawn（假绿路径不可达）");
    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "跳过面 summary.json 字节逐字相等（零回写）"
    );
    assert!(
        read_summary(&ws)["mutation"].is_null(),
        "跳过面 MUST NOT 落归并块"
    );
}

/// 全链：单桶滤空掉出 runnable（vitest 桶滤空、rust 桶照跑）——spawn 恰一次
/// 且 argv 只含 cargo mutants 面。
#[tokio::test]
async fn 单桶滤空掉出runnable_余桶照跑() {
    let window = SpawnWindow::enter("filter-partial");
    let config = r#"{ "tests": [
  { "root": "app", "framework": "vitest", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } },
  { "root": "src-tauri", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 70 } }
] }"#;
    let ws = ChainWs::with_config("filter-partial", config).with_summary();
    window.install_fake_cargo(&ws.root.join("src-tauri"));
    window.set_cargo_outcomes(CARGO_SEG_PASS);

    // vitest 桶只喂不可插桩文件（滤空）；rust 桶正常
    let files = vec![
        "app/styles.css".to_owned(),
        "src-tauri/src/main.rs".to_owned(),
    ];
    let output = run(&ws, &files).await.expect("余桶照跑应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    assert_eq!(outcome.skip, None, "有可跑桶非跳过");
    assert_eq!(
        (outcome.score, outcome.threshold),
        (90.0, 70.0),
        "rust 桶归并"
    );

    let records = window.records();
    assert_eq!(records.len(), 1, "恰一次 spawn（vitest 桶滤空零 spawn）");
    assert_eq!(
        records[0].argv[0], "mutants",
        "唯一 spawn 为 cargo-mutants 面"
    );
}

/// 全链：**Stryker 段失败 → 失败桶临时面保留**——临时 config + `_stryker-tmp`
/// 在盘、反馈面附保留段与两条路径（供单段复现）。
#[tokio::test]
async fn 中断保留失败段产物_反馈附路径() {
    let window = SpawnWindow::enter("retain-failure");
    let ws = ChainWs::with_config("retain-failure", VITEST_CONFIG).with_summary();
    window.install_stryker(&ws.root.join("app"));
    // 假 node 非零退出 + 无段报告（run_segment 写盘 config 后 spawn 崩面）
    window.set_out(SEG_INTERRUPT_GARBAGE);
    window.set_exit(101);
    // 预置上一轮残留 + 本轮 spawn 期间新建 sandbox（区分开始前清场与失败保留）
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_vitest")
        .join("mutation");
    let sandbox = mutation_dir.join("_stryker-tmp");
    fs::create_dir_all(sandbox.join("stale-marker")).expect("预置上一轮 sandbox");
    window.set_sandbox(&sandbox.join("current-run"));

    let files = vec!["app/src/a.ts".to_owned()];
    let output = run(&ws, &files).await.expect("中断面产 Ok 载荷");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Error,
        "段中断收束"
    );

    // 临时面在盘（config 由 run_segment 写盘、sandbox 由本轮 spawn 新建——cleanup
    // 跳过保留）；上一轮残留已在开始前清掉
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    assert!(
        config_path.is_file(),
        "失败段临时 config 在盘: {}",
        to_posix(&config_path)
    );
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).expect("失败段临时 config 可读"))
            .expect("失败段临时 config 可解析");
    assert_eq!(
        written["ignorePatterns"],
        serde_json::json!(["openspec", ".dev-team", "workspace-skip/**"]),
        "内置排除项在前，workspace ignore_patterns 经 bucket → segment → build_config 追加"
    );
    assert!(
        sandbox.join("current-run").is_dir(),
        "失败桶本轮 sandbox 在盘: {}",
        to_posix(&sandbox)
    );
    assert!(
        !sandbox.join("stale-marker").exists(),
        "上一轮 sandbox 残留已在开始前清场"
    );
    // 反馈面：保留段 + 两条路径（sandbox 在前 + config）
    let feedback = &outcome.feedback_text;
    assert!(
        feedback.contains("保留的失败段调试产物"),
        "保留段在案: {feedback}"
    );
    assert!(
        feedback.contains("_stryker-tmp") && feedback.contains("mutation-stryker-seg-0.conf.json"),
        "保留产物路径清单: {feedback}"
    );
    assert!(
        feedback.contains("已产报告路径"),
        "已产报告路径段保留: {feedback}"
    );
}

/// 全链：成功收束照清（保留面反面）——全段成功后临时 config 与 `_stryker-tmp`
/// 不在盘、报告工件原样在位。
#[tokio::test]
async fn 成功全段_临时产物照清() {
    let window = SpawnWindow::enter("retain-clean");
    let ws = ChainWs::with_config("retain-clean", VITEST_CONFIG);
    window.install_stryker(&ws.root.join("app"));
    window.set_out(STRYKER_SEG_PASS);
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_vitest")
        .join("mutation");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    window.set_report(&report_path);
    // 上一轮残留 + 本轮 spawn 期间新建 sandbox（成功后两者都应被清理）
    let sandbox = mutation_dir.join("_stryker-tmp");
    fs::create_dir_all(sandbox.join("stale-marker")).expect("预置上一轮 sandbox");
    window.set_sandbox(&sandbox.join("current-run"));
    // 常驻增量文件（状态文件——清理面之外，成功后仍在盘）
    fs::write(
        mutation_dir.join("stryker-incremental.json"),
        r#"{"files":{"src/a.ts":{}},"testFiles":{}}"#,
    )
    .expect("预置增量文件");

    let files = vec!["app/src/a.ts".to_owned()];
    let output = run(&ws, &files).await.expect("成功面应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);

    assert!(!sandbox.exists(), "成功收束 sandbox 照清（含本轮新建）");
    let leftover: Vec<_> = std::fs::read_dir(&mutation_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("mutation-stryker-seg-")
        })
        .collect();
    assert!(leftover.is_empty(), "成功收束临时 config 照清");
    let incremental: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(mutation_dir.join("stryker-incremental.json")).expect("增量文件在盘"),
    )
    .expect("增量文件可解析");
    assert!(
        incremental["files"].get("src/a.ts").is_some(),
        "常驻增量文件不在清理面且已按本轮范围裁剪保留: {incremental}"
    );
    assert!(report_path.is_file(), "段级报告工件原样在位");
    assert!(
        mutation_dir.join("mutation.json").is_file(),
        "归并报告工件原样在位"
    );
}

/// 全链：**复用命中零清理**——上一轮残留的 sandbox / 临时 config 原样保留，
/// 报告工件复用、零 spawn。
#[tokio::test]
async fn 复用命中_不清理上一轮产物() {
    let window = SpawnWindow::enter("reuse-no-cleanup");
    let ws = ChainWs::with_config("reuse-no-cleanup", VITEST_CONFIG).with_summary();
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_vitest")
        .join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建突变报告目录");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    fs::write(&report_path, STRYKER_SEG_PASS).expect("写新鲜段报告");
    let sandbox = mutation_dir.join("_stryker-tmp");
    fs::create_dir_all(sandbox.join("stale")).expect("预置上一轮 sandbox");
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    fs::write(&config_path, "{}").expect("预置上一轮临时 config");

    let files = vec!["app/src/a.ts".to_owned()];
    let output = run(&ws, &files).await.expect("复用命中应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);

    assert!(window.records().is_empty(), "复用命中零 spawn");
    assert!(
        sandbox.join("stale").is_dir(),
        "复用命中 MUST NOT 清理上一轮 sandbox"
    );
    assert!(
        config_path.is_file(),
        "复用命中 MUST NOT 清理上一轮临时 config"
    );
    assert!(report_path.is_file(), "段报告在位");
    assert!(mutation_dir.join("mutation.json").is_file(), "归并报告在位");
}

/// 全链：**完整成功后即时清理过程产物**——`mutants.out` 与 scratch 不在盘，
/// 报告工件在位；最后一轮成功后不会再有下一次运行，故不能依赖下一轮清场。
#[tokio::test]
async fn 完整成功_过程产物即时清理() {
    let window = SpawnWindow::enter("success-cleanup");
    let ws = ChainWs::with_config("success-cleanup", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_cargo_outcomes(CARGO_SEG_PASS);
    let exec_dir = ws.root.join("app");
    let scratch = exec_dir.join("target").join("mutants-scratch");
    fs::create_dir_all(scratch.join("stale")).expect("预置 scratch");
    fs::write(exec_dir.join("target").join("keep.txt"), "keep").expect("预置 target 哨兵");

    let files = vec!["app/src/lib.rs".to_owned()];
    let output = run(&ws, &files).await.expect("成功面应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);

    assert!(
        !exec_dir.join("mutants.out").exists(),
        "成功后 mutants.out 即时清理"
    );
    assert!(!scratch.join("stale").exists(), "成功后 scratch 即时清理");
    assert!(
        exec_dir.join("target").join("keep.txt").is_file(),
        "target 其他内容不触碰"
    );
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_rust")
        .join("mutation");
    assert!(
        mutation_dir.join("mutation-seg-0.json").is_file(),
        "段报告在位"
    );
    assert!(mutation_dir.join("mutation.json").is_file(), "归并报告在位");
}

/// 全链：**未达阈值的完整执行同样清理过程产物**——「成功」按执行完整性判定，
/// 不按门禁 pass/fail。
#[tokio::test]
async fn 完整执行未达阈值_过程产物照清() {
    let window = SpawnWindow::enter("threshold-fail-cleanup");
    let ws = ChainWs::with_config("threshold-fail-cleanup", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_cargo_outcomes(CARGO_SEG_FAIL);
    let exec_dir = ws.root.join("app");

    let files = vec!["app/src/lib.rs".to_owned()];
    let output = run(&ws, &files).await.expect("完整执行应产 Ok 载荷");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "score 未达阈值"
    );

    assert!(
        !exec_dir.join("mutants.out").exists(),
        "完整执行（Fail 结论）也清理 mutants.out"
    );
}

/// 全链：**cargo-mutants 复用命中零清理**——`mutants.out` / scratch 原样保留，
/// 报告工件复用、零 spawn。
#[tokio::test]
async fn cargo复用命中_不清理过程产物() {
    let window = SpawnWindow::enter("cargo-reuse-no-cleanup");
    let ws = ChainWs::with_config("cargo-reuse-no-cleanup", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    let exec_dir = ws.root.join("app");
    let stale_out = exec_dir.join("mutants.out");
    fs::create_dir_all(&stale_out).expect("预置 mutants.out");
    fs::write(stale_out.join("outcomes.json"), CARGO_SEG_FAIL).expect("写上一轮 outcomes");
    let scratch = exec_dir.join("target").join("mutants-scratch");
    fs::create_dir_all(scratch.join("stale")).expect("预置 scratch");

    // 复用门口径是 mtime：段报告必须比预置过程产物新
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_rust")
        .join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建突变报告目录");
    let report_path = mutation_dir.join("mutation-seg-0.json");
    fs::write(&report_path, CARGO_SEG_PASS).expect("写新鲜段报告");

    let files = vec!["app/src/lib.rs".to_owned()];
    let output = run(&ws, &files).await.expect("复用命中应成功");
    let outcome = outcome_of(output);
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);

    assert!(window.records().is_empty(), "复用命中零 spawn");
    assert!(
        stale_out.join("outcomes.json").is_file(),
        "复用命中 MUST NOT 清理 mutants.out"
    );
    assert!(
        scratch.join("stale").is_dir(),
        "复用命中 MUST NOT 清理 scratch"
    );
    assert!(report_path.is_file(), "段报告在位");
}

/// 全链：**中断回读的部分成果保留证据**——超时后从增量成果回读（`recovered`），
/// 过程产物 MUST NOT 清理；部分成果报告照常落盘并携 `partial` 标记。
#[tokio::test(start_paused = true)]
async fn 部分回读_过程产物保留() {
    let window = SpawnWindow::enter("partial-recovery");
    let ws = ChainWs::with_config("partial-recovery", RUST_APP_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_sleep(1);
    let pid_file = ws.root.join("cargo-partial-recovery-pid.txt");
    window.set_pidfile(&pid_file);
    let exec_dir = ws.root.join("app");

    let files = vec!["app/src/lib.rs".to_owned()];
    let ws_root = ws.root_str();
    let ws_change = ws.change;
    let runner = tokio::spawn(async move {
        ProcessMutation::new()
            .run(
                &ws_root,
                ws_change,
                &files,
                "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    });

    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    // 增量成果在执行过程中产生（spawn 已过开始前清场，不会误删）
    let out = exec_dir.join("mutants.out");
    fs::create_dir_all(&out).expect("建 mutants.out");
    fs::write(
        out.join("caught.txt"),
        "src/a.rs:1:1: replace x with 0\nsrc/a.rs:2:1: replace y with 1\n",
    )
    .expect("写 caught");
    fs::write(out.join("missed.txt"), "src/b.rs:3:1: replace z with 2\n").expect("写 missed");
    tokio::time::advance(std::time::Duration::from_millis(
        SEGMENT_SPAWN_TIMEOUT_MS + 60_000,
    ))
    .await;
    let _ = pid;

    let output = runner
        .await
        .expect("运行任务应正常结束")
        .expect("回读成功应产 Ok 载荷");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "2 caught / 1 missed 未达 80 阈值"
    );
    assert!(
        out.join("caught.txt").is_file() && out.join("missed.txt").is_file(),
        "部分回读的过程产物 MUST NOT 清理（证据保留）"
    );
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_rust")
        .join("mutation");
    let raw =
        fs::read_to_string(mutation_dir.join("mutation-seg-0.json")).expect("部分成果段报告在盘");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("部分成果报告可解析");
    assert_eq!(
        value["partial"],
        serde_json::json!(true),
        "部分成果报告携 partial 标记: {raw}"
    );
}

// ---------------------------------------------------------------------------
// 取消面（test-design「mutation/mod.rs -> mod_test.rs」节，AC-7 / D17）：
// `SegmentFailure::Cancelled` 第三变体（`Display` 三臂同型）+ 取消 → 执行面归因
// `fault = Some(RunFault::Stopped)` + `conclusion = Fail` 占位 + `feedback_text`
// 空串（stopped 面不被误读为「需修复」）。取消不走 `Fatal`（不把用户停止呈现为
// 「环境坏了停给用户」），也不走 `Interrupted` 的 `conclusion = Error` + 「突变
// 执行中断」文案（变体独立，两套文案互不混用）。
// ---------------------------------------------------------------------------

/// 经 `MutationRunner` trait 面带取消信号驱动（生产装配同路径，仅 flag 不同）。
async fn run_with_cancel(
    ws: &ChainWs,
    files: &[String],
    cancel: foundation::cancel::CancelFlag,
) -> Result<ToolStepOutput, String> {
    let runner = ProcessMutation::new();
    runner
        .run(
            &ws.root_str(),
            ws.change,
            files,
            "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
            cancel,
            None,
        )
        .await
}

/// 正向（AC-7 / 类型定义表 `SegmentFailure` 行，遍历枚举 3 变体）：`Display` 三臂
/// 同型——逐个 `to_string()` 等于载荷串（单串同型，无变体前缀）。
#[test]
fn segment_failure_display三臂同型() {
    let cases = [
        SegmentFailure::Fatal("a".to_owned()),
        SegmentFailure::Interrupted("b".to_owned()),
        SegmentFailure::Cancelled("c".to_owned()),
    ];
    for failure in cases {
        let expected = match &failure {
            SegmentFailure::Fatal(message)
            | SegmentFailure::Interrupted(message)
            | SegmentFailure::Cancelled(message) => message.clone(),
        };
        assert_eq!(
            failure.to_string(),
            expected,
            "Display 只呈现载荷串（无变体前缀，三臂同型）"
        );
    }
    // 空载荷边界：三臂一致地呈现空串（无 panic / 无占位改写）
    assert_eq!(SegmentFailure::Cancelled(String::new()).to_string(), "");
}

/// 正向（AC-7 组合锚，旧「收敛 failed / Error」断言随裁决改写）：取消 →
/// `fault = Some(RunFault::Stopped)` + `conclusion = Fail` 占位 + `feedback_text`
/// 空串（stopped 面不被误读为「需修复」）——自旋假 spawn 运行中置位；非 Fatal
/// `Err` 面，段报告 / summary 面不落位（零回写）。
#[tokio::test]
async fn 取消_fault为stopped且结论占位fail() {
    let window = SpawnWindow::enter("cancel-run");
    let ws = ChainWs::with_config("cancel-run", RUST_APP_CONFIG).with_summary();
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_sleep(1); // 记录后自旋挂起（段执行体恒活）

    let files = vec!["app/src/lib.rs".to_owned()];
    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    // 报告树锚与执行根提前取：`ws` 本体留在测试作用域（tempdir 随它存活——
    // 移进 spawn 任务会在任务结束后删除整棵 workspace，记录面无从回查）
    let reports = foundation::layout::change_test_reports(&ws.root, ws.change);
    let ws_root = ws.root_str();
    let ws_change = ws.change;
    let runner_task = tokio::spawn(async move {
        ProcessMutation::new()
            .run(
                &ws_root,
                ws_change,
                &files,
                "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
                cancel,
                None,
            )
            .await
    });

    // 等假 spawn 记录出现（运行中窗口）后置位取消
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while window.records().is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "等待假 spawn 记录超时（20s）"
        );
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    handle.set();

    let output = runner_task
        .await
        .expect("run 任务应正常结束")
        .expect("取消面产 Ok 载荷（非 Err）");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "取消 → 执行面归因 `Stopped`（节点 stopped、run stopped）"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "结论取 `Fail` 占位（MUST NOT 取 Error / Pass；fault 在位不参与门禁分派）"
    );
    assert_eq!(outcome.skip, None, "取消面非跳过");
    assert!(
        outcome.feedback_text.is_empty(),
        "stopped 面清空反馈文本（不误读为需修复）: {:?}",
        outcome.feedback_text
    );
    assert!(
        outcome.report_paths.is_empty(),
        "取消段零段块产出 → 无归并报告路径: {:?}",
        outcome.report_paths
    );
    // 取消面不 commit（`live` 已把段字节边跑边落盘）：终态 exec_id 仍在上抛 id
    // 上（节点可回看），`.log` 保留段的部分输出而非被覆盖为空
    let records = window.records();
    assert_eq!(records.len(), 1, "取消前恰一次假 spawn");
    let log_path = reports
        .join("exec-outputs")
        .join(format!("{}.log", outcome.exec_id));
    let listing: Vec<String> = std::fs::read_dir(log_path.parent().unwrap())
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        log_path.is_file(),
        "取消面记录在位（live 已创建）: {} / 目录内容 {listing:?} / exec_id {:?}",
        log_path.display(),
        outcome.exec_id
    );
}

/// 边界（AC-7 入口短路）：已置位 cancel 再 `run` → 首段即 `Cancelled`、
/// `fault = Some(Stopped)` + `conclusion = Fail` 占位、假 spawn 零记录（入口
/// 短路不 spawn）、段串行 break（后续桶不执行）。
#[tokio::test]
async fn 已置位cancel_入口短路零spawn且收敛stopped() {
    let window = SpawnWindow::enter("cancel-pre");
    let ws = ChainWs::with_config("cancel-pre", TWO_RUST_CONFIG);
    window.install_fake_cargo(&ws.root.join("app"));
    window.install_fake_cargo(&ws.root.join("src-tauri"));

    let files = vec![
        "app/src/lib.rs".to_owned(),
        "src-tauri/src/main.rs".to_owned(),
    ];
    let cancel = foundation::cancel::CancelFlag::never();
    cancel.handle().set();
    let output = run_with_cancel(&ws, &files, cancel)
        .await
        .expect("取消面产 Ok 载荷");
    let outcome = outcome_of(output);

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "首段即取消 → fault = Stopped"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "结论占位 Fail（不取 Error）"
    );
    assert!(
        outcome.feedback_text.is_empty(),
        "stopped 面反馈文本清空: {:?}",
        outcome.feedback_text
    );
    assert!(
        window.records().is_empty(),
        "入口短路零 spawn（取消不拉起进程）"
    );
}

/// 边界：跳过面顺序零改——`EmptyDiff` 先于取消判定返回 `skip`（取消已置位也
/// 不影响空 diff 的跳过语义）。
#[tokio::test]
async fn 已置位cancel但空diff仍先返回skip() {
    let _window = SpawnWindow::enter("cancel-skip");
    let ws = ChainWs::with_config("cancel-skip", RUST_APP_CONFIG);

    let cancel = foundation::cancel::CancelFlag::never();
    cancel.handle().set();
    let output = run_with_cancel(&ws, &[], cancel)
        .await
        .expect("空清单应 Ok");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.skip,
        Some(MutationSkipReason::EmptyDiff),
        "跳过面先于取消判定（顺序零改）"
    );
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
}

/// 双桶 config（rust app + vitest web——多桶中途取消面：第 1 桶 rust 走段级
/// 复用门零 spawn，第 2 桶 vitest 走 Stryker 假 spawn 自旋）。
const RUST_AND_VITEST_CONFIG: &str = r#"{ "tests": [
  { "root": "app", "framework": "rust", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } },
  { "root": "web", "framework": "vitest", "coverage": { "lines": 80, "branches": 70, "functions": 75 }, "mutation": { "score": 80 } }
] }"#;

/// 双桶中途取消装置：第 1 桶（rust）预置新鲜段报告走复用门（零 spawn），第 2
/// 桶（vitest）假 `node` 自旋挂起并落 pid——返回（workspace、pid 落位路径）。
fn two_bucket_ws(tag: &str) -> (ChainWs, PathBuf) {
    let ws = ChainWs::with_config(tag, RUST_AND_VITEST_CONFIG).with_summary();
    let rust_seg_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_rust")
        .join("mutation");
    fs::create_dir_all(&rust_seg_dir).expect("建 rust 突变报告目录");
    fs::write(rust_seg_dir.join("mutation-seg-0.json"), CARGO_SEG_PASS)
        .expect("写第 1 桶复用段报告");
    // 第 2 桶 suite 执行目录（spawn cwd 前置——`current_dir` 施加面）
    fs::create_dir_all(ws.root.join("web")).expect("建 web suite 执行目录");
    let pid_file = ws.root.join("node-pid.txt");
    (ws, pid_file)
}

/// 正反向组合锚（AC-7 / D17）：**多桶中途取消**——第 1 桶（rust 复用门）完成
/// 后置位 → 第 2 桶（Stryker 假 spawn 自旋）观测取消 → 整体
/// `fault = Some(Stopped)` + `conclusion = Fail` 占位、`feedback_text` 空、
/// 第 1 桶报告路径仍在 `report_paths`、`summary.json` 字节零改动（取消面与
/// `Interrupted` 同型：不落部分结论）+ 第 2 桶进程被回收（pid 消失）。
#[tokio::test]
async fn 多桶中途取消_第二桶取消且首桶报告路径在案() {
    let window = SpawnWindow::enter("cancel-multi-bucket");
    window.set_sleep(1); // 第 2 桶自旋挂起（第 1 桶零 spawn，不受此键影响）
    let (ws, pid_file) = two_bucket_ws("cancel-multi-bucket");
    window.install_stryker(&ws.root.join("web"));
    window.set_pidfile(&pid_file);
    let before = read_summary_bytes(&ws);

    let files = vec!["app/src/lib.rs".to_owned(), "web/src/panel.ts".to_owned()];
    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    let ws_root = ws.root_str();
    let ws_change = ws.change;
    let runner = tokio::spawn(async move {
        ProcessMutation::new()
            .run(
                &ws_root,
                ws_change,
                &files,
                "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
                cancel,
                None,
            )
            .await
    });

    // 第 2 桶进程建立（落 pid）后置位——此时第 1 桶（复用门，零 spawn）已完成
    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    handle.set();

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消面产 Ok 载荷（非 Err）");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "第 2 桶取消 → fault = Stopped"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "结论占位 Fail（不取 Error）"
    );
    assert!(
        outcome.feedback_text.is_empty(),
        "stopped 面反馈文本清空: {:?}",
        outcome.feedback_text
    );
    assert!(
        outcome
            .report_paths
            .iter()
            .any(|path| path.contains("app_rust")),
        "第 1 桶已完成段的报告路径保留在案（中断不回滚已产报告）: {:?}",
        outcome.report_paths
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "第 2 桶进程被回收（pid {pid} 消失——kill_tree 生效）"
    );
    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "取消面 summary.json 字节逐字相等（零回写，部分结论不落位）"
    );
    assert!(
        read_summary(&ws)["mutation"].is_null(),
        "取消面 MUST NOT 落归并块"
    );
    assert!(
        !foundation::layout::change_test_reports(&ws.root, ws.change)
            .join("web_vitest")
            .join("mutation")
            .join("mutation-seg-0.json")
            .exists(),
        "取消段零段报告落位（未产出被误读为段完成）"
    );
}

/// 边界（AC-7 逐层下传锚）：**循环内 clone 共享同一原子**——`execute →
/// run_suite → execute_segment → stryker::run_segment` 四层形参皆经
/// `cancel.clone()` 下传；置位后链尾执行体（`exec::run_shell`）观测到同一原子并
/// 杀树。若任一层退化为重新铸造（`never()`），段进程将不受置位影响（pid 存活至
/// 自旋自然结束、段报告落位）——故 pid 消失 + 零段报告即「同一原子逐层可见」的
/// 行为面证据。
#[tokio::test]
async fn 循环内clone共享原子_置位在链尾执行体可见() {
    let window = SpawnWindow::enter("cancel-clone-identity");
    window.set_sleep(1);
    let (ws, pid_file) = two_bucket_ws("cancel-clone-identity");
    window.install_stryker(&ws.root.join("web"));
    window.set_pidfile(&pid_file);

    let files = vec!["app/src/lib.rs".to_owned(), "web/src/panel.ts".to_owned()];
    let cancel = foundation::cancel::CancelFlag::never();
    let probe = cancel.clone(); // 置位后仍与链内各层持有者同一原子（身份可观测面）
    let handle = cancel.handle();
    let started = std::time::Instant::now();
    let ws_root = ws.root_str();
    let ws_change = ws.change;
    let runner = tokio::spawn(async move {
        ProcessMutation::new()
            .run(
                &ws_root,
                ws_change,
                &files,
                "diff --git a/app/src/lib.rs b/app/src/lib.rs\n",
                cancel,
                None,
            )
            .await
    });

    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    handle.set();

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消面产 Ok 载荷");
    let elapsed = started.elapsed();
    let outcome = outcome_of(output);

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "链尾观测到置位 → fault = Stopped"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "结论占位 Fail"
    );
    assert!(probe.is_set(), "置位对外部 clone 可见（同一原子）");
    assert!(
        elapsed < std::time::Duration::from_secs(30),
        "秒级收敛（不等段自旋自然结束，实际 {elapsed:?}）"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "链尾执行体观测到置位并杀树（pid {pid} 消失——任一层重新铸造则不会消失）"
    );
}

/// 正向（D17 保留纪律）：**取消后 Stryker 临时面保留**——Stryker 桶段取消 →
/// `fault = Some(Stopped)` + `conclusion = Fail` 占位 + `feedback_text` 空串（保留
/// 清单的呈现面由 `Interrupted` 分支承载，取消面不写反馈文本），但 `_stryker-tmp`
/// 与临时 config 仍留在盘上（与 `Interrupted` 保留纪律同型：取消不清理失败桶
/// 临时面，供单段复现）。
#[tokio::test]
async fn 取消后stryker临时面保留_保留段与路径在案() {
    let window = SpawnWindow::enter("cancel-retain");
    let ws = ChainWs::with_config("cancel-retain", VITEST_CONFIG).with_summary();
    window.install_stryker(&ws.root.join("app"));
    window.set_sleep(1); // 记录后自旋挂起（段执行体恒活，运行中窗口可置位）
    let pid_file = ws.root.join("node-cancel-retain-pid.txt");
    window.set_pidfile(&pid_file);
    // 预置上一轮残留 + 本轮 spawn 期间新建 sandbox（区分开始前清场与失败保留）
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_vitest")
        .join("mutation");
    let sandbox = mutation_dir.join("_stryker-tmp");
    fs::create_dir_all(sandbox.join("stale-marker")).expect("预置上一轮 sandbox");
    window.set_sandbox(&sandbox.join("current-run"));

    let files = vec!["app/src/a.ts".to_owned()];
    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    let started = std::time::Instant::now();
    let ws_root = ws.root_str();
    let ws_change = ws.change;
    let runner = tokio::spawn(async move {
        ProcessMutation::new()
            .run(
                &ws_root,
                ws_change,
                &files,
                "diff --git a/app/src/a.ts b/app/src/a.ts\n",
                cancel,
                None,
            )
            .await
    });

    // 段进程建立（落 pid）后置位——取消发生在段执行体运行中
    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    handle.set();

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消面产 Ok 载荷（非 Err）");
    let outcome = outcome_of(output);
    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "取消 → fault = Stopped（非 Fatal Err 面）"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Fail,
        "结论占位 Fail（不取 Error）"
    );
    assert!(
        outcome.feedback_text.is_empty(),
        "stopped 面反馈文本清空: {:?}",
        outcome.feedback_text
    );

    // 临时面在盘（保留纪律：取消不清理失败桶临时 config 与 sandbox）
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    assert!(
        config_path.is_file(),
        "取消段临时 config 在盘: {}",
        to_posix(&config_path)
    );
    assert!(
        sandbox.join("current-run").is_dir(),
        "取消桶本轮 sandbox 在盘: {}",
        to_posix(&sandbox)
    );
    assert!(
        !sandbox.join("stale-marker").exists(),
        "上一轮 sandbox 残留已在开始前清场"
    );

    // 保留纪律与 `Interrupted` 同型：临时面在盘（供单段复现），stopped 面不写
    // 反馈文本（保留清单的呈现面由 `Interrupted` 分支承载）
    assert!(
        !outcome.feedback_text.contains("突变执行中断"),
        "取消不混用中断文案: {:?}",
        outcome.feedback_text
    );
    assert!(
        outcome.report_paths.is_empty(),
        "取消段零归并报告（已产路径仅为完成段）: {:?}",
        outcome.report_paths
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "取消强杀后段进程 pid {pid} 应消失（kill_tree 生效）"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(30),
        "秒级收敛（不等段自旋自然结束，实际 {:?}）",
        started.elapsed()
    );
}

// ---------------------------------------------------------------------------
// 零重试与 `fault: None` 字面量面（AC-2 / AC-8）
// ---------------------------------------------------------------------------

/// 边界（AC-2）：段零重试——段输出含瞬态签名（`os error 32`）+ 非零退出 →
/// **假 spawn 记录恰 1 次**（段层 `RetryPolicy::none()` 语义：签名命中不追加
/// 尝试）、分流仍为既有 `Interrupted`（`conclusion = Error` + 中断文案）、
/// `fault == None`（段层无 fault——`Interrupted` 是产品语义，不是环境坏）。
#[tokio::test]
async fn 段输出含签名不触发段重试() {
    let window = SpawnWindow::enter("segment-no-retry");
    let ws = ChainWs::with_config("segment-no-retry", RUST_APP_CONFIG).with_summary();
    window.install_fake_cargo(&ws.root.join("app"));
    window.set_out("error: failed to rename archive file: /t/liba.rlib: os error 32\n");
    window.set_exit(1);

    let files = vec!["app/src/lib.rs".to_owned()];
    let output = run(&ws, &files).await.expect("中断面产 Ok 载荷（非 Err）");
    let outcome = outcome_of(output);

    assert_eq!(
        window.records().len(),
        1,
        "段层零重试：签名命中也不追加尝试（spawn 恰 1 次）"
    );
    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Error,
        "分流仍为既有 Interrupted（非 fault）"
    );
    assert_eq!(
        outcome.fault, None,
        "段层不产 fault（段超时 / 非零退出属 Interrupted 产品语义）"
    );
    assert!(
        outcome.feedback_text.contains("突变执行中断"),
        "中断文案在案: {}",
        outcome.feedback_text
    );
}

/// 边界（AC-8，表驱动 4 形态）：`skip_outcome` / pass / fail / `EmptyDiff` 四
/// 形态产出经穷尽解构断言 `fault == None`（字面量随动 + 运行期锚）。
#[tokio::test]
async fn 四形态产出fault均为none() {
    // 形态一：EmptyDiff 跳过面
    {
        let _window = SpawnWindow::enter("fault-none-empty-diff");
        let ws = ChainWs::with_config("fault-none-empty-diff", RUST_APP_CONFIG);
        let output = run(&ws, &[]).await.expect("空清单应 Ok");
        let outcome = outcome_of(output);
        assert_eq!(outcome.skip, Some(MutationSkipReason::EmptyDiff));
        assert_eq!(outcome.fault, None, "跳过面 fault = None");
        assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    }

    // 形态二：全过（pass）
    {
        let window = SpawnWindow::enter("fault-none-pass");
        let ws = ChainWs::with_config("fault-none-pass", RUST_APP_CONFIG).with_summary();
        window.install_fake_cargo(&ws.root.join("app"));
        window.set_cargo_outcomes(CARGO_SEG_PASS);
        let output = run(&ws, &["app/src/lib.rs".to_owned()])
            .await
            .expect("达标段应 Ok");
        let outcome = outcome_of(output);
        assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
        assert_eq!(outcome.fault, None, "pass 面 fault = None");
    }

    // 形态三：未达标（fail）
    {
        let window = SpawnWindow::enter("fault-none-fail");
        let ws = ChainWs::with_config("fault-none-fail", RUST_APP_CONFIG).with_summary();
        window.install_fake_cargo(&ws.root.join("app"));
        window.set_cargo_outcomes(CARGO_SEG_FAIL);
        let output = run(&ws, &["app/src/lib.rs".to_owned()])
            .await
            .expect("未达标段应 Ok");
        let outcome = outcome_of(output);
        assert_eq!(outcome.conclusion, MutationTestConclusion::Fail);
        assert_eq!(outcome.fault, None, "fail 面 fault = None");
    }

    // 形态四：无执行器跳过面（NoExecutor）——由既有
    // `跳过面_no_executor_无执行器框架记evidence不err` 用例的 `fault == None`
    // 断言承接（同一 `skip_outcome` 装配面，避免重复装置）
}

// ---------------------------------------------------------------------------
// 模块级突变范围展开（mutation-scope-by-module）：归桶 / 模块源枚举 / Stryker 桶
// 谓词 / 模型归属上下文 / 常量锚定 / 端到端
// ---------------------------------------------------------------------------

/// 临时工作区（归桶夹具：零 config、零模型——模型由各用例自行声明）。
fn workspace(tag: &str) -> TempDir {
    tempfile::Builder::new()
        .prefix(&format!("checks-mutation-scope-{tag}-"))
        .tempdir()
        .expect("创建临时 workspace 失败")
}

/// 落一组空文件（父目录自动建）。
fn touch(root: &Path, relatives: &[&str]) {
    for relative in relatives {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录");
        fs::write(&path, "").expect("写源文件");
    }
}

/// 落一份 N 行文件（`str::lines()` 口径——`estimate_mutants` 的计行基准）。
fn write_line_file(root: &Path, relative: &str, lines: usize) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录");
    fs::write(&path, "line\n".repeat(lines)).expect("写行文件");
}

/// 元素声明文件路径：`<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（文件即
/// 身份——路径由 FQN 派生，否则 `misfiledElement` 诊断让 `graph_view` 停摆）。
fn model_file_path(root: &Path, fqn: &str) -> PathBuf {
    let segments: Vec<&str> = fqn.split('.').collect();
    let leaf = segments.last().copied().unwrap_or(fqn);
    let mut dir = foundation::layout::archi_models_dir(root);
    for segment in &segments[..segments.len().saturating_sub(1)] {
        dir = dir.join(segment);
    }
    dir.join(format!("{leaf}.toml"))
}

/// 单元素声明落盘（`path` 条目用 TOML 字面量串——反斜杠形态原样入模型）。
fn write_element_file(path: &Path, fqn: &str, kind: &str, paths: &[&str]) {
    fs::create_dir_all(path.parent().expect("模型文件父目录")).expect("建模型声明目录");
    let mut body = format!("[element.\"{fqn}\"]\nkind = \"{kind}\"\n");
    if !paths.is_empty() {
        let entries: Vec<String> = paths.iter().map(|path| format!("'{path}'")).collect();
        body.push_str(&format!("path = [{}]\n", entries.join(", ")));
    }
    fs::write(path, body).expect("写模型声明");
}

/// 架构模型声明（健康夹具）：祖先缺失时自动补 `composite` 无 path 声明——
/// 避免 `orphanHierarchy` 诊断让 `graph_view` 停摆（祖先无 path 即不参与归属）。
fn declare_element(root: &Path, fqn: &str, kind: &str, paths: &[&str]) {
    let segments: Vec<&str> = fqn.split('.').collect();
    for depth in 1..segments.len() {
        let ancestor = segments[..depth].join(".");
        let path = model_file_path(root, &ancestor);
        if !path.is_file() {
            write_element_file(&path, &ancestor, "composite", &[]);
        }
    }
    write_element_file(&model_file_path(root, fqn), fqn, kind, paths);
}

/// 停摆模型（诊断非空）：非法 `kind` 让 `graph_view` 返回诊断与空元素表。
fn declare_broken_model(root: &Path) {
    let dir = foundation::layout::archi_models_dir(root);
    fs::create_dir_all(&dir).expect("建模型声明目录");
    fs::write(
        dir.join("Broken.toml"),
        "[element.\"Broken\"]\nkind = \"pakage\"\n",
    )
    .expect("写非法模型声明");
}

/// 工作区文件树快照（repo 相对 POSIX、字典序）——零副作用（零写盘）判据原料。
fn tree_snapshot(root: &Path) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(relative) = path.strip_prefix(root) {
                files.push(to_posix(relative));
            }
        }
    }
    files.sort();
    files
}

/// 正向（AC-1）：测试文件变更展开所属模块源文件——归属取**同名源码的 FQN**
///（不落顶层 `Desktop` 根兜底），模块全部源文件经同一过滤链入 Stryker 桶 mutate
/// 面；测试文件自身与模块外文件不入面。
#[test]
fn 归桶模块展开_combobox形态取同名源码归属与模块全部源文件() {
    let tmp = workspace("combobox");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/components/standard/combobox.tsx",
            "packages/desktop/src/components/standard/combobox-view.tsx",
            "packages/desktop/src/components/standard/combobox.test.tsx",
            "packages/desktop/src/lib/ipc.ts",
        ],
    );
    declare_element(root, "Desktop", "package", &["./packages/desktop/src/"]);
    declare_element(
        root,
        "Desktop.Components.Standard.Combobox",
        "module",
        &[
            "./packages/desktop/src/components/standard/combobox.tsx",
            "./packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let files = vec!["packages/desktop/src/components/standard/combobox.test.tsx".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec![
            "packages/desktop/src/components/standard/combobox-view.tsx".to_owned(),
            "packages/desktop/src/components/standard/combobox.tsx".to_owned(),
        ],
        "归属取同名源码 FQN（非 Desktop 根兜底）→ 模块全部源文件字典序入面；测试文件自身与 src/lib/ipc.ts 不入"
    );
}

/// 边界（D-2）：同名源码在盘但**无主**（不被任何元素覆盖）→ 回退取测试文件自身
/// 归属（含点）并展开该模块源文件；测试文件被测试标记过滤、无主源码不属该模块。
#[test]
fn 归桶模块展开_同名源码在盘但无主回退测试文件自身归属() {
    let tmp = workspace("owner-fallback");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/components/standard/combobox.tsx",
            "packages/desktop/src/components/standard/combobox-view.tsx",
            "packages/desktop/src/components/standard/combobox.test.tsx",
        ],
    );
    // 模块 path 不含 combobox.tsx（同名源码在盘但无主）
    declare_element(
        root,
        "Desktop.Components.Standard.Combobox",
        "module",
        &[
            "./packages/desktop/src/components/standard/combobox.test.tsx",
            "./packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let files = vec!["packages/desktop/src/components/standard/combobox.test.tsx".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec!["packages/desktop/src/components/standard/combobox-view.tsx".to_owned()],
        "回退取测试文件自身归属 → 该模块源文件；测试文件被测试标记过滤、无主源码不属该模块"
    );
}

/// 正向（AC-2）：测试文件**无同名源码**（反推出的 `use-agent-session.throttle.tsx`
/// 不在盘）→ 取测试文件自身归属并展开该模块源文件。
#[test]
fn 归桶模块展开_无同名源码取测试文件自身归属() {
    let tmp = workspace("no-source");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/hooks/use-agent-session.ts",
            "packages/desktop/src/hooks/use-agent-session-state.ts",
            "packages/desktop/src/hooks/use-agent-session.throttle.test.tsx",
        ],
    );
    declare_element(root, "Desktop", "composite", &[]);
    declare_element(
        root,
        "Desktop.Hooks.AgentSession",
        "module",
        &["./packages/desktop/src/hooks/"],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let files = vec!["packages/desktop/src/hooks/use-agent-session.throttle.test.tsx".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec![
            "packages/desktop/src/hooks/use-agent-session-state.ts".to_owned(),
            "packages/desktop/src/hooks/use-agent-session.ts".to_owned(),
        ],
        "取测试文件自身归属 → 模块全部源文件字典序入面；测试文件自身不入"
    );
}

/// 正向（AC-2）：`__tests__/` 形态（`derive_source_file` 返回 `None`）→ 取测试
/// 文件自身归属并展开该模块源文件。
#[test]
fn 归桶模块展开_双下划线tests形态取自身归属() {
    let tmp = workspace("dunder-tests");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/b.tsx",
            "app/src/__tests__/helper.ts",
        ],
    );
    declare_element(root, "App", "composite", &[]);
    declare_element(root, "App.Components", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec!["app/src/__tests__/helper.ts".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned(), "app/src/b.tsx".to_owned()],
        "取测试文件自身归属 → 模块全部源文件；`__tests__/` 内测试文件不入面"
    );
}

/// 正向（AC-2）：`.spec.` 形态——反推同名源码（`b.tsx`）在盘且有主 → 取该源码
/// 归属并展开模块全部源文件。
#[test]
fn 归桶模块展开_spec形态反推同名源码归属() {
    let tmp = workspace("spec-marker");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/b.tsx",
            "app/src/b.spec.tsx",
            "app/src/form-a.tsx",
            "app/src/form-b.tsx",
        ],
    );
    declare_element(root, "App", "composite", &[]);
    declare_element(root, "App.Views", "composite", &[]);
    declare_element(root, "App.Views.Form", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec!["app/src/b.spec.tsx".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec![
            "app/src/b.tsx".to_owned(),
            "app/src/form-a.tsx".to_owned(),
            "app/src/form-b.tsx".to_owned(),
        ],
        "`.spec.` 形态归属取 App.Views.Form → 模块全部源文件；测试文件自身不入"
    );
}

/// 边界：同一次调用多个测试文件变更（跨两模块）——桶内 = 两模块源文件并集，
/// 字典序去重，且与逐文件独立调用的并集一致（归属上下文一次构建、全循环复用）。
#[test]
fn 归桶模块展开_多测试文件变更取各模块并集且与逐文件调用一致() {
    let tmp = workspace("multi-files");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/alpha/a.ts",
            "app/alpha/c.ts",
            "app/alpha/a.test.ts",
            "app/alpha/c.test.ts",
            "app/beta/b.ts",
            "app/beta/b.test.ts",
        ],
    );
    declare_element(root, "App", "composite", &[]);
    declare_element(root, "App.Alpha", "module", &["./app/alpha/"]);
    declare_element(root, "App.Beta", "module", &["./app/beta/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec![
        "app/alpha/a.test.ts".to_owned(),
        "app/alpha/c.test.ts".to_owned(),
        "app/beta/b.test.ts".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec![
            "app/alpha/a.ts".to_owned(),
            "app/alpha/c.ts".to_owned(),
            "app/beta/b.ts".to_owned(),
        ],
        "两模块源文件并集、字典序去重无重复"
    );

    let mut union: Vec<String> = Vec::new();
    for file in &files {
        union.extend(
            bucket_suites(root, &suites, std::slice::from_ref(file))[0]
                .files
                .clone(),
        );
    }
    union.sort();
    union.dedup();
    assert_eq!(
        union, buckets[0].files,
        "批量结果与逐文件独立调用并集一致（上下文一次构建、全循环复用）"
    );
}

/// 边界：测试文件变更 + 同模块源文件变更同批——桶内 = 该模块全部源文件，无重复项。
#[test]
fn 归桶模块展开_测试文件与同模块源文件同批不重复() {
    let tmp = workspace("mixed-batch");
    let root = tmp.path();
    touch(
        root,
        &["app/alpha/a.ts", "app/alpha/a2.ts", "app/alpha/a.test.ts"],
    );
    declare_element(root, "App.Alpha", "module", &["./app/alpha/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec![
        "app/alpha/a.test.ts".to_owned(),
        "app/alpha/a2.ts".to_owned(),
    ];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec!["app/alpha/a.ts".to_owned(), "app/alpha/a2.ts".to_owned()],
        "模块全部源文件、排序去重恰两条"
    );
}

/// 边界：三个 js 框架桶（Jest / Vitest / VitePlus）同形夹具——`mutation_tool`
/// 均 `Some(Stryker)`，模块展开同口径生效。
#[test]
fn 归桶模块展开_三js框架同口径生效() {
    let tmp = workspace("js-frameworks");
    let root = tmp.path();
    touch(root, &["app/src/a.ts", "app/src/a.test.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let files = vec!["app/src/a.test.ts".to_owned()];
    for framework in [
        TestFramework::Jest,
        TestFramework::Vitest,
        TestFramework::VitePlus,
    ] {
        assert_eq!(
            mutation_tool(&framework),
            Some(MutationTool::Stryker),
            "{framework:?} → Stryker"
        );
        let suites = vec![filter_suite("app", framework, Vec::new())];
        let buckets = bucket_suites(root, &suites, &files);
        assert_eq!(
            buckets[0].tool,
            Some(MutationTool::Stryker),
            "桶执行器 = Stryker"
        );
        assert_eq!(
            buckets[0].files,
            vec!["app/src/a.ts".to_owned()],
            "{:?} 桶模块展开同口径",
            buckets[0].framework
        );
    }
}

/// 异常（D-8 删除面）：测试文件已不在盘 → `is_file()` 守卫拦下，不展开也不反推
/// ⇒ 全桶滤空（下游 `EmptyDiff` skip）。
#[test]
fn 归桶模块展开_测试文件已删除不展开也不反推() {
    let tmp = workspace("deleted");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/components/standard/combobox.tsx",
            "packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );
    declare_element(
        root,
        "Desktop.Components.Standard.Combobox",
        "module",
        &[
            "./packages/desktop/src/components/standard/combobox.tsx",
            "./packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let files = vec!["packages/desktop/src/components/standard/combobox.test.tsx".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert!(
        buckets[0].files.is_empty(),
        "已删除测试文件不驱动任何源码突变: {:?}",
        buckets[0].files
    );
}

/// 异常：模型诊断非空（非法 `kind`）→ `graph_view` 诊断非空 ⇒ 元素表空 ⇒ 全部
/// 无主 ⇒ 现状路径：仅同名源码入面，模块其余源文件不入面。
#[test]
fn 归桶模块展开_模型诊断非空走现状路径() {
    let tmp = workspace("broken-model");
    let root = tmp.path();
    touch(
        root,
        &["app/src/a.ts", "app/src/a2.ts", "app/src/a.test.ts"],
    );
    declare_element(root, "App.Mod", "module", &["./app/src/"]);
    declare_broken_model(root);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let files = vec!["app/src/a.test.ts".to_owned()];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "诊断非空 → 无主 → 现状：仅同名源码入面，a2.ts 不入面"
    );
}

/// 异常（AC-3 根兜底）：FQN 为顶层元素（无点）+ 无同名源码 → 不展开、不驱动
/// 突变 ⇒ 桶空（全桶滤空 ⇒ `EmptyDiff` skip）；`Desktop` 与 `Backend` 两形态同判。
#[test]
fn 归桶模块展开_根兜底且无同名源码不驱动() {
    let tmp = workspace("root-fallback-desktop");
    let root = tmp.path();
    touch(root, &["packages/desktop/src/lib/ipc-contract.test.ts"]);
    declare_element(root, "Desktop", "package", &["./packages/desktop/src/"]);
    declare_element(
        root,
        "Desktop.Hooks",
        "module",
        &["./packages/desktop/src/hooks/"],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let buckets = bucket_suites(
        root,
        &suites,
        &["packages/desktop/src/lib/ipc-contract.test.ts".to_owned()],
    );
    assert!(
        buckets[0].files.is_empty(),
        "顶层 Desktop（无点）+ 无同名源码 → 不驱动: {:?}",
        buckets[0].files
    );

    let tmp = workspace("root-fallback-backend");
    let root = tmp.path();
    touch(root, &["app/src/lib/ipc-contract.test.ts"]);
    declare_element(root, "Backend", "package", &["./app/src/"]);
    declare_element(root, "Backend.Hooks", "module", &["./app/src/hooks/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(
        root,
        &suites,
        &["app/src/lib/ipc-contract.test.ts".to_owned()],
    );
    assert!(
        buckets[0].files.is_empty(),
        "顶层 Backend（无点）+ 无同名源码 → 不驱动: {:?}",
        buckets[0].files
    );
}

/// 边界（AC-3 根兜底 + 有同名源码）：顶层 FQN 不展开，走现状
/// `push_inferred_source`——仅同名源码入面，同目录其余文件不入。
#[test]
fn 归桶模块展开_根兜底有同名源码走反推() {
    let tmp = workspace("root-fallback-source");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/lib/ipc.ts",
            "packages/desktop/src/lib/other.ts",
            "packages/desktop/src/lib/ipc.test.ts",
        ],
    );
    declare_element(root, "Desktop", "package", &["./packages/desktop/src/"]);

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let buckets = bucket_suites(
        root,
        &suites,
        &["packages/desktop/src/lib/ipc.test.ts".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec!["packages/desktop/src/lib/ipc.ts".to_owned()],
        "顶层 FQN 不展开 → 仅同名源码入面；other.ts 不入面"
    );
}

/// 边界（AC-4 阈值超限）：模块候选 5001 行（est = 3000.6 > 3000）→ 不展开，
/// 回退现状仅同名源码入面。
#[test]
fn 归桶模块展开_估算阈值超限不展开回退同名源码() {
    let tmp = workspace("limit-over");
    let root = tmp.path();
    write_line_file(root, "app/src/heavy.ts", 5000);
    write_line_file(root, "app/src/heavy-view.ts", 1);
    touch(root, &["app/src/heavy.test.ts"]);
    declare_element(root, "App.Heavy", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/heavy.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/heavy.ts".to_owned()],
        "est 3000.6 > 3000 → 不展开；仅同名源码入面（heavy-view.ts 不入面）"
    );
}

/// 边界（AC-4 阈值恰不超）：候选 5000 行（est = 3000.0，`> 3000.0` 为假）→ 展开，
/// 模块全部候选源文件入面。
#[test]
fn 归桶模块展开_估算阈值恰不超照常展开() {
    let tmp = workspace("limit-equal");
    let root = tmp.path();
    write_line_file(root, "app/src/heavy.ts", 4999);
    write_line_file(root, "app/src/heavy-view.ts", 1);
    touch(root, &["app/src/heavy.test.ts"]);
    declare_element(root, "App.Heavy", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/heavy.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec![
            "app/src/heavy-view.ts".to_owned(),
            "app/src/heavy.ts".to_owned(),
        ],
        "est 3000.0 不超阈 → 展开（模块全部候选源文件）"
    );
}

/// 边界（AC-4 超限 + 无同名源码）：候选 5001 行超阈 → 回退现状，但无同名源码可
/// 反推 ⇒ 不驱动 ⇒ 桶空（全桶滤空 ⇒ `EmptyDiff` skip）。
#[test]
fn 归桶模块展开_超限且无同名源码不驱动() {
    let tmp = workspace("limit-no-source");
    let root = tmp.path();
    write_line_file(root, "app/src/heavy.ts", 5000);
    write_line_file(root, "app/src/heavy-view.ts", 1);
    touch(root, &["app/src/__tests__/helper.ts"]);
    declare_element(root, "App.Heavy", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/__tests__/helper.ts".to_owned()]);

    assert!(
        buckets[0].files.is_empty(),
        "超限 + 无同名源码 → 不驱动突变: {:?}",
        buckets[0].files
    );
}

/// 边界（D-6 候选集口径）：估算只取经同一过滤链后的候选——不可插桩的 5001 行
/// `big.md` 不进候选集，故 1 行 `a.ts`（est = 0.6）照常展开。
#[test]
fn 归桶模块展开_估算候选集只取过滤链后的文件() {
    let tmp = workspace("limit-candidate");
    let root = tmp.path();
    write_line_file(root, "app/src/docs/big.md", 5001);
    write_line_file(root, "app/src/a.ts", 1);
    touch(root, &["app/src/a.test.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "候选集只含过滤链后的 a.ts（0.6 ≤ 3000）→ 展开；big.md 不入面"
    );
}

/// 正向（AC-5）：源文件变更不扩展——只入变更文件本身。
#[test]
fn 归桶_源文件变更不扩展() {
    let tmp = workspace("source-no-expand");
    let root = tmp.path();
    touch(
        root,
        &[
            "packages/desktop/src/components/standard/combobox.tsx",
            "packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );
    declare_element(
        root,
        "Desktop.Components.Standard.Combobox",
        "module",
        &[
            "./packages/desktop/src/components/standard/combobox.tsx",
            "./packages/desktop/src/components/standard/combobox-view.tsx",
        ],
    );

    let suites = vec![filter_suite(
        "packages/desktop",
        TestFramework::Vitest,
        Vec::new(),
    )];
    let buckets = bucket_suites(
        root,
        &suites,
        &["packages/desktop/src/components/standard/combobox.tsx".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec!["packages/desktop/src/components/standard/combobox.tsx".to_owned()],
        "源文件变更只入自身；同模块 combobox-view.tsx 不入面"
    );
}

/// 回归（AC-5）：源文件变更不读模型、不受模型状态影响（模型停摆同样照常入桶）。
#[test]
fn 归桶_源文件变更不受模型状态影响() {
    let tmp = workspace("source-model-agnostic");
    let root = tmp.path();
    touch(root, &["app/src/a.ts"]);
    declare_broken_model(root);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "源文件照常入桶（不读模型、不受模型状态影响）"
    );
}

/// 正向（AC-6）：子元素不并入——展开只取 `owner_of == fqn` 的源文件（最长前缀
/// 归属天然排除子元素 `path` 内文件）。
#[test]
fn 归桶模块展开_子元素源文件不并入() {
    let tmp = workspace("child-excluded");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/components/button.tsx",
            "app/src/components/combobox.tsx",
            "app/src/components/list.tsx",
            "app/src/components/list.test.tsx",
        ],
    );
    declare_element(root, "App", "composite", &[]);
    declare_element(root, "App.Components", "module", &["./app/src/components/"]);
    declare_element(
        root,
        "App.Components.Combobox",
        "module",
        &["./app/src/components/combobox.tsx"],
    );

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(
        root,
        &suites,
        &["app/src/components/list.test.tsx".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec![
            "app/src/components/button.tsx".to_owned(),
            "app/src/components/list.tsx".to_owned(),
        ],
        "展开 App.Components 只取 owner_of == App.Components；子元素文件 combobox.tsx 不入面"
    );
}

/// 正向（AC-6 过滤链 · excludes 全桶消费）：模块展开的候选同样过 excludes。
#[test]
fn 归桶模块展开_过滤链excludes全桶消费() {
    let tmp = workspace("chain-excludes");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/a.test.ts",
            "app/src/generated/bindings.ts",
        ],
    );
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite(
        "app",
        TestFramework::Vitest,
        vec!["**/generated/**"],
    )];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "generated/bindings.ts 被 excludes 命中不入任何桶"
    );
}

/// 正向（AC-6 过滤链 · `.i.*`）：生成物不入面。
#[test]
fn 归桶模块展开_过滤链i文件不入面() {
    let tmp = workspace("chain-interface");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/a.test.ts",
            "app/src/gen.i.ts",
            "app/src/gen.i.tsx",
        ],
    );
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "`.i.*` 生成物不入面"
    );
}

/// 正向（AC-6 过滤链 · 可插桩 allowlist）：白名单外扩展名与无扩展名文件不入面。
#[test]
fn 归桶模块展开_过滤链可插桩allowlist() {
    let tmp = workspace("chain-allowlist");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/a.test.ts",
            "app/README.md",
            "app/styles.css",
            "app/package.json",
            "app/logo.png",
            "app/Makefile",
        ],
    );
    declare_element(root, "App.Mod", "module", &["./app/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "白名单外扩展名与无扩展名文件不入面"
    );
}

/// 正向（AC-6 过滤链 · 测试文件剔除）：模块目录内的其余测试文件不入面（也不触发
/// 二次展开）。
#[test]
fn 归桶模块展开_过滤链测试文件剔除() {
    let tmp = workspace("chain-test-files");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/a.test.ts",
            "app/src/b.spec.tsx",
            "app/src/__tests__/helper.ts",
        ],
    );
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "测试文件全部剔除（含 `__tests__/` 形态）"
    );
}

/// 正向（AC-6 各按 `best_bucket_index` 入桶）：跨两 suite 的模块源文件各按最长
/// 前缀落各自桶。
#[test]
fn 归桶模块展开_跨桶按最长前缀各自入桶() {
    let tmp = workspace("chain-cross-bucket");
    let root = tmp.path();
    touch(
        root,
        &["app/src/a.ts", "app/src/a.test.ts", "app/admin/b.ts"],
    );
    declare_element(root, "App.Module", "module", &["./app/"]);

    let suites = vec![
        filter_suite("app", TestFramework::Vitest, Vec::new()),
        filter_suite("app/admin", TestFramework::Jest, Vec::new()),
    ];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "vitest 桶按最长前缀收 app/src/a.ts"
    );
    assert_eq!(
        buckets[1].files,
        vec!["app/admin/b.ts".to_owned()],
        "jest 桶按最长前缀收 app/admin/b.ts"
    );
}

/// 边界（D-7）：模块展开只入 Stryker 桶——rust 桶只收变更文件本身。
#[test]
fn 归桶模块展开_只入stryker桶() {
    let tmp = workspace("stryker-only");
    let root = tmp.path();
    touch(
        root,
        &["app/src/a.ts", "app/src/a.test.ts", "src-tauri/src/lib.rs"],
    );
    declare_element(root, "App.Root", "module", &["./app/", "./src-tauri/"]);

    let suites = vec![
        filter_suite("app", TestFramework::Vitest, Vec::new()),
        filter_suite("src-tauri", TestFramework::Rust, Vec::new()),
    ];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "vitest 桶含模块源文件"
    );
    assert!(
        buckets[1].files.is_empty(),
        "rust 桶不收模块展开面（只收变更文件本身）: {:?}",
        buckets[1].files
    );
}

/// 边界：模块 `path` 列出盘上不存在的文件 → 谓词 `is_file()` 拦下，不入面。
#[test]
fn 归桶模块展开_path列不存在文件不入面() {
    let tmp = workspace("missing-path-entry");
    let root = tmp.path();
    touch(root, &["app/src/a.ts", "app/src/a.test.ts"]);
    declare_element(
        root,
        "App.Mod",
        "module",
        &["./app/src/missing.ts", "./app/src/a.ts"],
    );

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &["app/src/a.test.ts".to_owned()]);

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "不存在文件不入面"
    );
}

/// 边界：重复命中（同模块源文件与其测试文件同批）→ 排序去重恰一条。
#[test]
fn 归桶模块展开_重复命中排序去重() {
    let tmp = workspace("dedup");
    let root = tmp.path();
    touch(root, &["app/src/a.ts", "app/src/a.test.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(
        root,
        &suites,
        &["app/src/a.ts".to_owned(), "app/src/a.test.ts".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned()],
        "排序去重恰一条"
    );
}

/// 边界：空输入——`files = []` 各桶为空；`suites = []` 时 `buckets` 空；均不
/// panic 且不读模型（停摆模型在盘也不影响）。
#[test]
fn 归桶_空输入不panic且不读模型() {
    let tmp = workspace("empty-input");
    let root = tmp.path();
    declare_broken_model(root);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);
    assert_eq!(buckets.len(), 1, "一 suite 一桶");
    assert!(buckets[0].files.is_empty(), "空编辑集 → 桶内为空");

    let none = bucket_suites(root, &[], &["app/src/a.test.ts".to_owned()]);
    assert!(none.is_empty(), "suites = [] → buckets 空");
}

/// 边界：路径形态归一——反斜杠与前导 `/` 归一 POSIX 后照常归桶；空串不 panic
/// 且不入桶。
#[test]
fn 归桶_路径形态归一含空串反斜杠与前导斜杠() {
    let tmp = workspace("path-shapes");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/src/a.ts",
            "app/src/a.test.ts",
            "app/src/b.ts",
            "app/src/b.test.ts",
        ],
    );
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(
        root,
        &suites,
        &[
            String::new(),
            "app\\src\\a.test.ts".to_owned(),
            "/app/src/b.test.ts".to_owned(),
        ],
    );

    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.ts".to_owned(), "app/src/b.ts".to_owned()],
        "反斜杠与前导 `/` 归一后照常归桶；空串不 panic 且不入桶"
    );
}

/// 边界：超长测试文件路径（>1000 字符、无匹配桶）与含空格 / emoji 的路径——均
/// 不 panic；超长无桶匹配不入面，emoji / 空格路径按同口径归一后展开入面。
#[test]
fn 归桶_超长与特殊字符路径不panic() {
    let tmp = workspace("long-special");
    let root = tmp.path();
    touch(root, &["app/src/变更 表😀.ts", "app/src/变更 表😀.test.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let long_path = format!("{}/a.test.ts", "z".repeat(1200));
    let buckets = bucket_suites(
        root,
        &suites,
        &[long_path.clone(), "app/src/变更 表😀.test.ts".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec!["app/src/变更 表😀.ts".to_owned()],
        "超长路径无桶匹配不入面；emoji / 空格路径归一后展开入面"
    );
    assert!(!buckets[0].files.contains(&long_path), "超长路径不入面");
}

/// 边界：超大编辑集（200 个测试文件跨 50 模块）——不 panic；桶内为各模块源文件
/// 并集、字典序去重。
#[test]
fn 归桶_超大编辑集跨五十模块并集字典序去重() {
    let tmp = workspace("large-input");
    let root = tmp.path();
    let mut files: Vec<String> = Vec::new();
    let mut expected: Vec<String> = Vec::new();
    for index in 0..50 {
        let dir = format!("app/m{index:02}");
        let paths: Vec<String> = vec![
            format!("{dir}/src.ts"),
            format!("{dir}/t0.test.ts"),
            format!("{dir}/t1.test.ts"),
            format!("{dir}/t2.test.ts"),
            format!("{dir}/t3.test.ts"),
        ];
        for path in &paths {
            touch(root, &[path.as_str()]);
        }
        let module_entry = format!("./{dir}/");
        declare_element(
            root,
            &format!("App.M{index:02}"),
            "module",
            &[module_entry.as_str()],
        );
        files.extend(paths[1..].iter().cloned());
        expected.push(format!("{dir}/src.ts"));
    }
    expected.sort();

    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &files);

    assert_eq!(files.len(), 200, "200 个测试文件");
    assert_eq!(
        buckets[0].files, expected,
        "桶内为 50 模块源文件并集、字典序去重"
    );
}

/// 回归（AC-7）：rust 桶零变化——rust 测试文件照入桶（`--in-diff` 自滤 ⇒ 0 突变
/// 体现状不变），模块展开不适用。
#[test]
fn 归桶_rust桶测试文件照入零变化() {
    let tmp = workspace("rust-bucket");
    let root = tmp.path();
    touch(root, &["crates/core/checks/src/reuse_test.rs"]);
    declare_element(
        root,
        "Crates.Core.Checks",
        "module",
        &["./crates/core/checks/"],
    );

    let suites = vec![filter_suite(
        "crates/core/checks",
        TestFramework::Rust,
        Vec::new(),
    )];
    let buckets = bucket_suites(
        root,
        &suites,
        &["crates/core/checks/src/reuse_test.rs".to_owned()],
    );

    assert_eq!(
        buckets[0].files,
        vec!["crates/core/checks/src/reuse_test.rs".to_owned()],
        "rust 桶照入测试文件（模块展开不适用）"
    );
}

/// 回归（AC-7）：node-test 桶（`tool = None`）不受 Stryker 桶过滤约束——测试文件
/// 照入桶、不触发模块展开。
#[test]
fn 归桶_node_test桶测试文件照入不展开() {
    let tmp = workspace("node-test-bucket");
    let root = tmp.path();
    touch(root, &["app/src/a.test.ts", "app/src/a.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/"]);

    let suites = vec![filter_suite("app", TestFramework::NodeTest, Vec::new())];
    let buckets = bucket_suites(
        root,
        &suites,
        &["app/src/a.test.ts".to_owned(), "app/src/a.ts".to_owned()],
    );

    assert_eq!(buckets[0].tool, None, "node-test 无突变执行器");
    assert_eq!(
        buckets[0].files,
        vec!["app/src/a.test.ts".to_owned(), "app/src/a.ts".to_owned()],
        "过滤 tool-scoped：测试文件照入桶、不触发模块展开"
    );
}

// ---------------------------------------------------------------------------
// `owned_module_sources()`：元素 `path` 展开 + 走盘剪枝 + `owner_of == fqn` 过滤
// ---------------------------------------------------------------------------

/// 夹具：取模型里的元素并枚举其拥有的源文件。
fn owned_sources_of(root: &Path, fqn: &str) -> Vec<String> {
    let ownership = load_module_ownership(root);
    let element = ownership
        .elements
        .iter()
        .find(|element| element.fqn == fqn)
        .unwrap_or_else(|| panic!("模型缺元素 {fqn}"));
    owned_module_sources(root, element, &ownership.owners)
}

/// 正向（D-4）：`path` 条目归一（剥 `./`、去尾 `/`、`\` → `/`）+ 目录递归 → repo
/// 相对 POSIX 候选并集、字典序去重。
#[test]
fn owned_module_sources_条目归一与目录递归() {
    let tmp = workspace("owned-normalize");
    let root = tmp.path();
    touch(root, &["app/src/standard/x.ts", "app/src/shared/y.ts"]);
    declare_element(
        root,
        "App.Root",
        "module",
        &["./app/src/standard/", "app\\src\\shared\\"],
    );

    assert_eq!(
        owned_sources_of(root, "App.Root"),
        vec![
            "app/src/shared/y.ts".to_owned(),
            "app/src/standard/x.ts".to_owned(),
        ],
        "两目录候选并集、字典序去重（repo 相对 POSIX）"
    );
}

/// 正向：文件型条目直取（不经目录枚举）。
#[test]
fn owned_module_sources_文件型条目直取() {
    let tmp = workspace("owned-file-entry");
    let root = tmp.path();
    touch(root, &["app/src/a.ts"]);
    declare_element(root, "App.Mod", "module", &["./app/src/a.ts"]);

    assert_eq!(
        owned_sources_of(root, "App.Mod"),
        vec!["app/src/a.ts".to_owned()],
        "文件型条目即候选"
    );
}

/// 边界：走盘剪枝——dot 目录与 `EXCLUDED_DIR_NAMES` 六名皆剪，只收普通文件。
#[test]
fn owned_module_sources_走盘剪枝dot与排除目录名() {
    let tmp = workspace("owned-prune");
    let root = tmp.path();
    touch(
        root,
        &[
            "app/.hidden/x.ts",
            "app/node_modules/x.ts",
            "app/dist/x.ts",
            "app/build/x.ts",
            "app/target/x.ts",
            "app/coverage/x.ts",
            "app/_stryker-tmp/x.ts",
            "app/src/keep.ts",
        ],
    );
    declare_element(root, "App.Root", "module", &["./app/"]);

    assert_eq!(
        owned_sources_of(root, "App.Root"),
        vec!["app/src/keep.ts".to_owned()],
        "dot 目录 + EXCLUDED_DIR_NAMES 六名剪枝；只收普通文件"
    );
}

/// 边界（AC-6）：`owner_of == fqn` 过滤——子元素与兄弟元素 `path` 内的文件排除。
#[test]
fn owned_module_sources_只保留owner_of等于本fqn的文件() {
    let tmp = workspace("owned-filter");
    let root = tmp.path();
    touch(root, &["app/a.ts", "app/child/c.ts", "app/other/o.ts"]);
    declare_element(root, "App", "composite", &[]);
    declare_element(root, "App.Root", "module", &["./app/"]);
    declare_element(root, "App.Root.Child", "module", &["./app/child/"]);
    declare_element(root, "App.Other", "module", &["./app/other/"]);

    assert_eq!(
        owned_sources_of(root, "App.Root"),
        vec!["app/a.ts".to_owned()],
        "仅 app/a.ts 保留（子元素 / 兄弟元素文件排除）"
    );
}

/// 异常：路径条目指向不存在的文件 → 候选为空，不 panic、不 Err，零副作用。
#[test]
fn owned_module_sources_不存在文件候选为空() {
    let tmp = workspace("owned-missing");
    let root = tmp.path();
    declare_element(root, "App.Mod", "module", &["./app/src/missing.ts"]);
    let before = tree_snapshot(root);

    assert!(
        owned_sources_of(root, "App.Mod").is_empty(),
        "不存在文件候选为空（不 panic、不 Err）"
    );
    assert_eq!(tree_snapshot(root), before, "零写盘（工作区文件树零变化）");
}

/// 异常：路径条目指向空目录 → 候选为空，不 panic、不 Err，零副作用。
#[test]
fn owned_module_sources_空目录候选为空() {
    let tmp = workspace("owned-empty-dir");
    let root = tmp.path();
    fs::create_dir_all(root.join("app/src/empty")).expect("建空目录");
    declare_element(root, "App.Mod", "module", &["./app/src/empty/"]);
    let before = tree_snapshot(root);

    assert!(
        owned_sources_of(root, "App.Mod").is_empty(),
        "空目录候选为空（不 panic、不 Err）"
    );
    assert_eq!(tree_snapshot(root), before, "零写盘");
}

/// 异常：路径条目指向不可读目录（文件下的伪子路径，`is_dir()` / `read_dir()`
/// 皆不可达）→ 候选为空，不 panic、不 Err，零副作用。
#[test]
fn owned_module_sources_不可读目录候选为空() {
    let tmp = workspace("owned-unreadable-dir");
    let root = tmp.path();
    touch(root, &["app/src/keep.ts"]);
    declare_element(
        root,
        "App.Mod",
        "module",
        &["./app/src/keep.ts/sub", "./app/src/keep.ts"],
    );
    let before = tree_snapshot(root);

    assert_eq!(
        owned_sources_of(root, "App.Mod"),
        vec!["app/src/keep.ts".to_owned()],
        "不可读目录条目跳过（不 panic、不 Err），在盘条目照常入列"
    );
    assert_eq!(tree_snapshot(root), before, "零写盘");
}

/// 边界：超长路径条目（>1000 字符）与含空格 / emoji 的路径条目——不 panic，归一
/// 与排序结果确定（repo 相对 POSIX）。
#[test]
fn owned_module_sources_超长与特殊字符条目结果确定() {
    let tmp = workspace("owned-long-special");
    let root = tmp.path();
    touch(root, &["app/src/变更 表😀/x.ts"]);
    let long_dir = format!("./{}/", "a".repeat(1200));
    declare_element(root, "App.Long", "module", &[long_dir.as_str()]);
    declare_element(root, "App.Emoji", "module", &["./app/src/变更 表😀/"]);

    assert!(
        owned_sources_of(root, "App.Long").is_empty(),
        "超长条目候选为空且不 panic"
    );
    assert_eq!(
        owned_sources_of(root, "App.Emoji"),
        vec!["app/src/变更 表😀/x.ts".to_owned()],
        "含空格 / emoji 条目归一为 repo 相对 POSIX"
    );
}

// ---------------------------------------------------------------------------
// `stryker_bucket_for()`：Stryker 桶过滤链单点
// ---------------------------------------------------------------------------

/// 正向：合法模块源文件（在盘、过 excludes / 可插桩 / 非 `.i.*` / 非测试）→
/// 返回该文件 `best_bucket_index` 桶下标。
#[test]
fn stryker_bucket_for_合法模块源文件返回桶下标() {
    let tmp = workspace("sbf-ok");
    let root = tmp.path();
    touch(root, &["app/src/a.ts"]);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/a.ts"),
        Some(0),
        "合法模块源文件 → Some(桶下标)"
    );
}

/// 异常：excludes 命中（任一 suite 的 excludes glob）→ `None`。
#[test]
fn stryker_bucket_for_excludes命中返回none() {
    let tmp = workspace("sbf-excludes");
    let root = tmp.path();
    touch(root, &["app/src/generated/bindings.ts"]);
    let suites = vec![filter_suite(
        "app",
        TestFramework::Vitest,
        vec!["**/generated/**"],
    )];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/generated/bindings.ts"),
        None,
        "excludes 命中 → None"
    );
}

/// 异常：文件不在盘 → `None`（空 mutate 清单会走 dry-run 0 mutant 假 Pass 路径）。
#[test]
fn stryker_bucket_for_不在盘返回none() {
    let tmp = workspace("sbf-absent");
    let root = tmp.path();
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/missing.ts"),
        None,
        "不在盘 → None"
    );
}

/// 异常：文件不落任何 suite 桶（无最长前缀匹配）→ `None`。
#[test]
fn stryker_bucket_for_不落任何桶返回none() {
    let tmp = workspace("sbf-outside");
    let root = tmp.path();
    touch(root, &["other/x.ts"]);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "other/x.ts"),
        None,
        "无最长前缀匹配 → None"
    );
}

/// 异常：最长前缀桶非 Stryker（rust 桶）→ `None`。
#[test]
fn stryker_bucket_for_非stryker桶返回none() {
    let tmp = workspace("sbf-rust");
    let root = tmp.path();
    touch(root, &["app/src/lib.rs"]);
    let suites = vec![filter_suite("app", TestFramework::Rust, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/lib.rs"),
        None,
        "rust 桶 → None（模块展开只入 Stryker 桶）"
    );
}

/// 异常：`.i.*` 生成物 → `None`。
#[test]
fn stryker_bucket_for_i文件返回none() {
    let tmp = workspace("sbf-interface");
    let root = tmp.path();
    touch(root, &["app/src/gen.i.ts"]);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/gen.i.ts"),
        None,
        "`.i.*` 生成物 → None"
    );
}

/// 异常：不可插桩扩展名 → `None`。
#[test]
fn stryker_bucket_for_不可插桩扩展名返回none() {
    let tmp = workspace("sbf-ext");
    let root = tmp.path();
    touch(root, &["app/src/a.md"]);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/a.md"),
        None,
        "不可插桩扩展名 → None"
    );
}

/// 异常：测试文件（`.test.` 与 `__tests__/` 两形态）→ `None`。
#[test]
fn stryker_bucket_for_测试文件返回none() {
    let tmp = workspace("sbf-test-file");
    let root = tmp.path();
    touch(root, &["app/src/a.test.ts", "app/src/__tests__/helper.ts"]);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let buckets = bucket_suites(root, &suites, &[]);

    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/a.test.ts"),
        None,
        "`.test.` 标记 → None"
    );
    assert_eq!(
        stryker_bucket_for(root, &suites, &buckets, "app/src/__tests__/helper.ts"),
        None,
        "`__tests__/` 目录 → None"
    );
}

// ---------------------------------------------------------------------------
// `push_inferred_source()`：现状路径改调同一谓词后行为逐字不变
// ---------------------------------------------------------------------------

/// 异常：反推源码不在盘 / 为 `.i.*` 生成物 / 为不可插桩扩展名 → 不入面（零 push、
/// 零 panic、零写盘）。
#[test]
fn push_inferred_source_三种异常面均不入面() {
    let tmp = workspace("push-inferred");
    let root = tmp.path();
    touch(root, &["app/src/gen.i.ts", "app/src/a.md"]);
    let before = tree_snapshot(root);
    let suites = vec![filter_suite("app", TestFramework::Vitest, Vec::new())];
    let mut buckets = bucket_suites(root, &suites, &[]);

    for source in ["app/src/missing.ts", "app/src/gen.i.ts", "app/src/a.md"] {
        push_inferred_source(root, &suites, &mut buckets, source);
        assert!(
            buckets[0].files.is_empty(),
            "{source} 不入面（谓词拦下，零 push）"
        );
    }
    assert_eq!(tree_snapshot(root), before, "零副作用（零写盘）");
}

// ---------------------------------------------------------------------------
// `load_module_ownership()`：模型归属上下文装配
// ---------------------------------------------------------------------------

/// 正向：健康模型（多元素 + path）→ 元素清单（FQN 序）+ 非空 `OwnerIndex`
///（`owner_of` 按最长前缀命中）。
#[test]
fn load_module_ownership_健康模型返回元素与归属索引() {
    let tmp = workspace("ownership-healthy");
    let root = tmp.path();
    declare_element(root, "App", "package", &["./app/"]);
    declare_element(root, "App.Alpha", "module", &["./app/alpha/"]);
    declare_element(root, "App.Beta", "module", &["./app/beta/"]);

    let ownership = load_module_ownership(root);
    let fqns: Vec<&str> = ownership
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    assert_eq!(fqns, vec!["App", "App.Alpha", "App.Beta"], "元素按 FQN 序");

    assert_eq!(
        ownership.owners.owner_of("app/alpha/x.ts"),
        Owner::Element {
            fqn: "App.Alpha".to_owned()
        },
        "最长前缀命中子模块"
    );
    assert_eq!(
        ownership.owners.owner_of("app/other.ts"),
        Owner::Element {
            fqn: "App".to_owned()
        },
        "模块外但包内 → 包级归属"
    );
    assert_eq!(
        ownership.owners.owner_of("outside/x.ts"),
        Owner::None,
        "覆盖范围外 → 无主"
    );
}

/// 异常：无模型目录 → 元素表空 + 索引空（`owner_of` 恒 `Owner::None`）；不
/// panic、不 Err、零副作用。
#[test]
fn load_module_ownership_无模型目录为空且零副作用() {
    let tmp = workspace("ownership-absent");
    let root = tmp.path();
    let before = tree_snapshot(root);

    let ownership = load_module_ownership(root);
    assert!(ownership.elements.is_empty(), "无模型 → 元素表空");
    assert_eq!(
        ownership.owners.owner_of("app/src/a.ts"),
        Owner::None,
        "空索引 → owner_of 恒 None"
    );
    assert_eq!(
        tree_snapshot(root),
        before,
        "零写盘（零 spawn 由纯函数面保证）"
    );
}

/// 异常：模型诊断非空（非法 `kind`）→ 元素表空 + 索引空；不 panic、不 Err、
/// 零副作用。
#[test]
fn load_module_ownership_诊断非空为空且零副作用() {
    let tmp = workspace("ownership-broken");
    let root = tmp.path();
    declare_element(root, "App.Mod", "module", &["./app/src/"]);
    declare_broken_model(root);
    let before = tree_snapshot(root);

    let ownership = load_module_ownership(root);
    assert!(ownership.elements.is_empty(), "诊断非空 → 元素表空");
    assert_eq!(
        ownership.owners.owner_of("app/src/a.ts"),
        Owner::None,
        "空索引 → owner_of 恒 None"
    );
    assert_eq!(tree_snapshot(root), before, "零写盘");
}

/// 边界：模型目录存在但为空目录（无 toml）→ 元素空 + 空索引（等价无主）。
#[test]
fn load_module_ownership_空模型目录等价无主() {
    let tmp = workspace("ownership-empty-dir");
    let root = tmp.path();
    fs::create_dir_all(foundation::layout::archi_models_dir(root)).expect("建空模型目录");

    let ownership = load_module_ownership(root);
    assert!(ownership.elements.is_empty(), "空目录 → 元素表空");
    assert_eq!(
        ownership.owners.owner_of("app/src/a.ts"),
        Owner::None,
        "空索引 → 等价无主"
    );
}

// ---------------------------------------------------------------------------
// 常量锚定：模块展开估算阈值 + 走盘剪枝目录名集合
// ---------------------------------------------------------------------------

/// 回归：走盘剪枝目录名集合逐字不变（六项；`pub(crate)` 提级后行为零变化）。
#[test]
fn EXCLUDED_DIR_NAMES_六项集合逐字不变() {
    assert_eq!(
        crate::testexec::EXCLUDED_DIR_NAMES,
        [
            "node_modules",
            "dist",
            "build",
            "target",
            "coverage",
            "_stryker-tmp",
        ],
        "依赖与工具产物目录名六项逐字不变"
    );
}

// ---------------------------------------------------------------------------
// 端到端：模块展开驱动 Stryker 段 / 根兜底走 EmptyDiff skip
// ---------------------------------------------------------------------------

/// 正向（AC-1 / AC-2 端到端）：测试文件变更经模块展开驱动 Stryker 段（不走
/// `EmptyDiff` skip）——假 node 记录 argv 含 `run <config>`、归并按段报告 90；
/// mutate 面 = 模块源文件（测试文件自身不入面，由常驻增量文件的裁剪结果证明）。
#[tokio::test]
async fn 端到端_模块展开驱动stryker段且测试文件不入mutate面() {
    let window = SpawnWindow::enter("scope-e2e");
    let ws = ChainWs::with_config("scope-e2e", VITEST_CONFIG).with_summary();
    touch(
        &ws.root,
        &[
            "app/src/combobox.tsx",
            "app/src/combobox-view.tsx",
            "app/src/combobox.test.tsx",
        ],
    );
    declare_element(&ws.root, "App", "package", &["./app/"]);
    declare_element(
        &ws.root,
        "App.Combobox",
        "module",
        &["./app/src/combobox.tsx", "./app/src/combobox-view.tsx"],
    );

    let suite_cwd = ws.root.join("app");
    window.install_stryker(&suite_cwd);
    let mutation_dir = foundation::layout::change_test_reports(&ws.root, ws.change)
        .join("app_vitest")
        .join("mutation");
    fs::create_dir_all(&mutation_dir).expect("建突变报告目录");
    window.set_out(STRYKER_SEG_PASS);
    window.set_report(&mutation_dir.join("mutation-seg-0.json"));
    // 常驻增量文件预置三键（含测试文件自身）——段执行的裁剪结果即 mutate 面
    let incremental_path = super::report::stryker_incremental_path(&mutation_dir);
    fs::write(
        &incremental_path,
        r#"{"files":{"src/combobox.tsx":{},"src/combobox-view.tsx":{},"src/combobox.test.tsx":{}},"testFiles":{}}"#,
    )
    .expect("预置增量文件");

    let files = vec!["app/src/combobox.test.tsx".to_owned()];
    let outcome = outcome_of(run(&ws, &files).await.expect("端到端应成功"));

    assert_eq!(outcome.skip, None, "模块展开驱动非跳过面");
    assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
    assert_eq!(
        (outcome.score, outcome.threshold),
        (90.0, 80.0),
        "归并按段报告（9 killed / 1 survived → 90）"
    );

    let records = window.records();
    assert_eq!(records.len(), 1, "Stryker 段恰一次假 spawn");
    assert_eq!(records[0].argv[0], "node", "假 node shim 承接");
    assert_eq!(records[0].argv[2], "run", "argv 含 run <config>");
    let config_path = mutation_dir.join("mutation-stryker-seg-0.conf.json");
    assert_eq!(
        records[0].argv[3],
        to_posix(&config_path),
        "argv 末位为临时 config 绝对路径"
    );

    let incremental: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&incremental_path).expect("常驻增量文件在盘"))
            .expect("增量文件可解析");
    let mut keys: Vec<&str> = incremental["files"]
        .as_object()
        .expect("files 对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["src/combobox-view.tsx", "src/combobox.tsx"],
        "mutate 面 = 模块源文件（测试文件自身不入面）"
    );
}

/// 异常（AC-3 端到端）：模型仅顶层 `Desktop`（无点）+ 编辑集 `__tests__/helper.ts`
///（无同名源码）→ `EmptyDiff` skip：Pass / 0.0 占位 / 计数全零 / 零 spawn /
/// `summary.json` 字节零回写。
#[tokio::test]
async fn 端到端_根兜底无同名源码走emptydiff零spawn() {
    let window = SpawnWindow::enter("scope-e2e-empty");
    let ws = ChainWs::with_config("scope-e2e-empty", VITEST_CONFIG).with_summary();
    touch(&ws.root, &["app/src/__tests__/helper.ts"]);
    declare_element(&ws.root, "Desktop", "package", &["./app/src/"]);
    let before = read_summary_bytes(&ws);

    let files = vec!["app/src/__tests__/helper.ts".to_owned()];
    let outcome = outcome_of(run(&ws, &files).await.expect("EmptyDiff 面恒 Ok"));

    assert_eq!(
        outcome.conclusion,
        MutationTestConclusion::Pass,
        "跳过面恒 Pass"
    );
    assert_eq!(
        outcome.skip,
        Some(MutationSkipReason::EmptyDiff),
        "根兜底 + 无同名源码 → EmptyDiff skip"
    );
    assert_eq!(
        (outcome.score, outcome.threshold),
        (0.0, 0.0),
        "跳过面占位计"
    );
    assert_eq!(
        (
            outcome.counts.killed,
            outcome.counts.survived,
            outcome.counts.timeout,
            outcome.counts.compile_error,
            outcome.counts.runtime_error,
            outcome.counts.ignored,
            outcome.counts.total,
        ),
        (0, 0, 0, 0, 0, 0, 0),
        "跳过面计数全零"
    );
    assert!(
        outcome.report_paths.is_empty(),
        "零报告路径: {:?}",
        outcome.report_paths
    );
    assert!(window.records().is_empty(), "零 spawn（spawn log 零记录）");
    assert_eq!(
        read_summary_bytes(&ws),
        before,
        "跳过面 summary.json 字节零回写"
    );
}
