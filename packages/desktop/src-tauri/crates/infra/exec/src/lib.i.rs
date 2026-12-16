// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// spawn 命令规格（程序 + 逐参 argv + 壳基座自带环境）：`bare` 直传 argv；`script` / `script_with` 走平台壳包装（Windows GitBash `bash -c` / PowerShell `-NoProfile -NonInteractive -Command`、unix `sh -c`）；`with_node_version` 在执行根或最近祖先命中 `.node-version` / `.nvmrc` 且 PATH 可发现 `fnm` 时包成 `fnm exec`；`into_std` / `into_tokio` 物化并统一施加平台标志（Windows 抑制控制台窗口）。命令规格本身与目标机无关，cwd 与调用方 env 由 `RunOptions` 施加。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SystemCommand;

/// spawn 产物的两种输出记录模式：`Transient` 即弃（无 id，全量不进库、不落盘引用）；`Recorded` 把输出全量落盘 change 报告目录树（`<report_dir>/exec-outputs/<exec_id>.log`）并携回查 id（`RunNodeRecord.output_ref` 载体，MUST NOT 全文进节点行）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecOutput;

/// 实时输出落盘口（`RunOptions` 可选面；两路管道 drain 共用同一实例）：按「一批就绪字节」粒度投递，空批不投递。写失败静默置失效（观测面 MUST NOT 打断检查主流程）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveSink;

/// 运行中可回查的输出记录：`begin` 先建目录与空 `.log`（文件与父目录 MUST 先于 `exec_id` 对外可见——watch 订阅生效的前提）→ 边跑边追加 → `commit` 用**同一** `exec_id` 覆盖为权威内容（MUST NOT 另铸新 id，否则运行中拍与终态拍引用不相等）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveExec;

/// 增量读产物：自 `from_offset` 起的新增文本（UTF-8 字符边界收口）+ 下次调用应传的游标。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ExecOutputDelta {
    /// 自 `from_offset` 起的新增文本（块末不完整字符留待下次）。
    pub text: String,
    /// 下次调用应传的游标（跨调用单调不减且不超过文件长度；越界输入夹 0 重读）。
    pub next_offset: u64,
}

/// 占用者清单项（进程名 + pid，去重后一条）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LockHolder {
    /// 进程名（Windows 进程快照 / `lsof` 命令名）。
    pub name: String,
    /// 进程 id。
    pub pid: u32,
}

/// 进程输出解读面：退出码 + 合并 stdout/stderr 原始字节（零截断零改写）。`error_excerpt` 取前 10 组错误行（错误行 + 至多 3 行续行）、`tail` 取末尾 50 行、`failure_message` 把两者拼成失败归因文本——各调用点不自截尾部。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ProcessOutput {
    /// 进程退出码（超时等缺码场景记 -1 哨兵，MUST NOT 回落 0 吞成假绿）。
    pub exit_code: i64,
}

/// 执行入参：工作目录 / 环境变量 / **必填**超时 / 取消信号 / 重试策略 / 实时观察者。刻意无缺省——超时必填是本执行体的守门约束。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunOptions {
    /// 子进程工作目录（null = 继承当前进程 cwd）。
    pub cwd: Option<String>,
    /// 追加 / 覆盖的环境变量对（key, value）；空 = 全继承。
    pub env: Vec<Vec<String>>,
    pub timeout: serde_json::Value,
    pub cancel: serde_json::Value,
    /// 重试策略（缺省语义是单次执行）。
    pub retry: RetryPolicy,
    /// 实时输出观察者（null = 纯内存）；同一实例交给每次尝试。
    pub live: Option<LiveSink>,
}

/// 执行结局封闭三值：`Completed` 进程自然退出；`TimedOut` 预算到期强杀；`Cancelled` 取消置位强杀（含入口即已置位的零 spawn 短路）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RunOutcome {
    /// 进程自然退出（退出码可读或不可读）
    Completed,
    /// 预算到期强杀
    TimedOut,
    /// 取消置位强杀（含入口零 spawn 短路）
    Cancelled,
}

/// 单次执行的内存产出（不持久化；输出零改写零截断、不预合流）。`stdout` / `stderr` 是**末次**尝试的原始字节；此前各次只在 `retried` 中可读。`TimedOut` / `Cancelled` 两臂的输出不保证完整（排水有界截断）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunReport {
    /// 结局。
    pub outcome: RunOutcome,
    /// 退出码（`TimedOut` / `Cancelled` 与「无可读退出码」同记 -1 哨兵）。
    pub exit_code: i64,
    /// 末次尝试的 stdout 原始字节。
    pub stdout: Vec<i64>,
    /// 末次尝试的 stderr 原始字节。
    pub stderr: Vec<i64>,
    /// 本命令实际尝试次数（≥ 1）。
    pub attempts: i64,
    /// 此前各次尝试的留痕（末次不入；未命中瞬态签名时为恒空）。
    pub retried: Vec<AttemptTrace>,
}

/// 执行失败面（进程没跑起来 / 收尸失败——与三值结局正交：结局表达「跑起来之后怎么结束」，本类型表达「根本没建立或无法收敛」）：`Spawn` = 进程未能建立；`Wait` = 收尸失败。只提供类别词与 io 错误原文，调用点保留各自前缀。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunError;

/// shell 底座探测产物：`GitBash(路径)`（`bash -c`，Windows 优先）、`PowerShell`（Windows 未命中 Gitbash 的兜底，`-NoProfile -NonInteractive -Command`）、`Sh`（unix 底座，`sh -c`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ShellBase;

/// 重试策略（构造面经 `none` / `transient` 收口；三参数是**代码常量**，MUST NOT 进 config schema——「本机实测标定」的数一旦可配即变成承诺口径）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RetryPolicy {
    /// 尝试次数上限（≥ 1；1 = 单次执行）。
    pub max_attempts: i64,
    /// 逐次重试前的退避时长（四段；索引 attempts-1 取档，越界退化到末档）。
    pub backoff: Vec<serde_json::Value>,
    pub total_budget: serde_json::Value,
}

/// 此前各次尝试的留痕（末次不入——末次结果仍在 `RunReport` 四个既有字段上；本类型只承载「重试过什么」的审计面）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct AttemptTrace {
    /// 该次尝试的退出码（被杀两臂不入 retried，故不为 -1 哨兵）。
    pub exit_code: i64,
    /// 命中的瞬态签名原文（null = 未命中；单独留痕便于审计「为何重试」）。
    pub transient: Option<String>,
    /// 该次尝试的 stdout 原始字节。
    pub stdout: Vec<i64>,
    /// 该次尝试的 stderr 原始字节。
    pub stderr: Vec<i64>,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type ResolveShell = fn() -> ShellBase;
pub type ProbeWindowsShell = fn(serde_json::Value) -> ShellBase;
pub type ShellSearchDirs = fn() -> Vec<String>;
pub type LockedPaths = fn(&str) -> Vec<String>;
pub type LockHolders = fn(&[String]) -> Vec<LockHolder>;
pub type AttributionText = fn(&str) -> Option<String>;
pub type IsTransient = fn(RunReport) -> Option<String>;
pub type CompilingCount = fn(&[i64], &[i64]) -> i64;
pub type ProgressSeries = fn(RunReport) -> Vec<i64>;
pub type IsProgressStalled = fn(&[i64]) -> bool;
pub type RecordExecOutput = fn(&str, &str, &str, &[i64]) -> Result<String, String>;
pub type ReadExecCommandIn = fn(&str, &str) -> Option<String>;
pub type ExecOutputLogPathIn = fn(&str, &str) -> Option<String>;
pub type ReadExecOutputDeltaIn = fn(&str, &str, u64) -> Option<ExecOutputDelta>;
pub type ReadExecOutput = fn(&str, &str, &str) -> Option<Vec<i64>>;
pub type ReadExecOutputIn = fn(&str, &str) -> Option<Vec<i64>>;
pub type KillTree = fn(Option<i64>) -> serde_json::Value;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: ResolveShell = super::resolve_shell;
const _: ProbeWindowsShell = super::probe_windows_shell;
const _: ShellSearchDirs = super::shell_search_dirs;
const _: LockedPaths = super::locked_paths;
const _: LockHolders = super::lock_holders;
const _: AttributionText = super::attribution_text;
const _: IsTransient = super::is_transient;
const _: CompilingCount = super::compiling_count;
const _: ProgressSeries = super::progress_series;
const _: IsProgressStalled = super::is_progress_stalled;
const _: RecordExecOutput = super::record_exec_output;
const _: ReadExecCommandIn = super::read_exec_command_in;
const _: ExecOutputLogPathIn = super::exec_output_log_path_in;
const _: ReadExecOutputDeltaIn = super::read_exec_output_delta_in;
const _: ReadExecOutput = super::read_exec_output;
const _: ReadExecOutputIn = super::read_exec_output_in;
const _: KillTree = super::kill_tree;
