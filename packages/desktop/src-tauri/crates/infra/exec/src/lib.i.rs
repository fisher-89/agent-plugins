// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.Exec 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/exec/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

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

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 平台默认壳底座探测：Windows 扫 PATH 命中 Git 安装内的 `bash.exe` 形态即 GitBash、未命中退 PowerShell（System32 的 WSL bash 同名不在 Git 形态段内，天然排除）；unix 恒 Sh。纯探测零 spawn。
    fn resolve_shell() -> ShellBase;

    /// Windows shell 底座纯探测（`resolve_shell` 的可测缝）：按给定 PATH 原值扫描 git-bash 候选，未命中退 PowerShell。
    fn probe_windows_shell(path_var: serde_json::Value) -> ShellBase;

    /// 当前壳基座的追加可执行搜索目录（Windows GitBash 安装内的 `bin` / `usr/bin` / `mingw64/bin` 等——壳内可达但通常不在进程 PATH）；其余底座为空。供程序可达性前置检查复用壳的解析模型。
    fn shell_search_dirs() -> Vec<String>;

    /// 诊断文本 → 被锁文件路径清单（大小写不敏感的行内关键词匹配，源码摘录行先剔除；最多 8 条、去重）。
    fn locked_paths(diagnostics: &str) -> Vec<String>;

    /// 被锁路径的占用者清单（Windows 进程快照 / `lsof` 命令面；探测不可用或无可归因时为空）。
    fn lock_holders(paths: &[String]) -> Vec<LockHolder>;

    /// 锁占用归因文案（被锁文件 + 占用者）：诊断里读不到被锁路径时返回 null，调用方走各自兜底文案。
    fn attribution_text(diagnostics: &str) -> Option<String>;

    /// 瞬态签名判定（封闭签名表逐行包含匹配；`TimedOut` / `Cancelled` / 退出码 0 永不命中；rustc / clippy 诊断的源码摘录行先剔除）。返回命中的签名原文或 null。
    fn is_transient(report: RunReport) -> Option<String>;

    /// 一对输出字节里的「待编译」行计数（增量推进判据的单点口径）。
    fn compiling_count(stdout: &[i64], stderr: &[i64]) -> i64;

    /// 一次执行的待编译计数序列（按尝试序；与执行体卡死判定的计数口径同源）。
    fn progress_series(report: RunReport) -> Vec<i64>;

    /// 进度卡死判据（末两次计数非降且末值 > 0 = 同一批写不进去）：只用于提前放弃、MUST NOT 用于延长预算。
    fn is_progress_stalled(series: &[i64]) -> bool;

    /// 把一次执行的输出全量落盘到 change 报告目录树（与 `LiveExec` 同锚同口径：零截断零改写），返回可回查的 `exec_id`。
    fn record_exec_output(root: &str, change: &str, slot: &str, output: &[i64]) -> Result<String, String>;

    /// 命令 sidecar 回查（与输出日志同双锚探测：test 槽先 / baseline 槽后）；无 sidecar 的老记录返回 null（不是错误）。
    fn read_exec_command_in(change_dir: &str, exec_id: &str) -> Option<String>;

    /// 输出日志的绝对路径回查（双锚探测，返回首个命中槽位的路径）：供前端 watch 寻址——目录名知识 MUST NOT 下沉前端。
    fn exec_output_log_path_in(change_dir: &str, exec_id: &str) -> Option<String>;

    /// 增量读：自 `from_offset` 起的新增文本 + 下次游标（offset 唯一产出方在后端）。`from_offset = 0` 即全量；块末半字符留待下次（落 UTF-8 字符边界）；`from_offset` 超过文件长度夹 0 重读；空文件返回空文本（与文件缺失 → null 天然可分）。
    fn read_exec_output_delta_in(change_dir: &str, exec_id: &str, from_offset: u64) -> Option<ExecOutputDelta>;

    /// 按（workspace 根, change, exec_id）全量回查输出字节；双锚探测 test 槽先、baseline 槽后，miss 返回 null。
    fn read_exec_output(root: &str, change: &str, exec_id: &str) -> Option<Vec<i64>>;

    /// 同 change 目录双锚探测的全量回查（句柄与 `read_exec_output` 同一读法）。
    fn read_exec_output_in(change_dir: &str, exec_id: &str) -> Option<Vec<i64>>;

    /// 进程树击杀的幂等补刀面（Windows `taskkill /T /F`，unix `kill -9`；pid 为空即空操作）。Windows 的主回收手段是作业对象，本函数只作补刀与作业挂载失败的回落面。
    fn kill_tree(pid: Option<i64>) -> serde_json::Value;
}

impl Ops for () {
    fn resolve_shell() -> ShellBase {
        super::resolve_shell()
    }

    fn probe_windows_shell(path_var: serde_json::Value) -> ShellBase {
        super::probe_windows_shell(path_var)
    }

    fn shell_search_dirs() -> Vec<String> {
        super::shell_search_dirs()
    }

    fn locked_paths(diagnostics: &str) -> Vec<String> {
        super::locked_paths(diagnostics)
    }

    fn lock_holders(paths: &[String]) -> Vec<LockHolder> {
        super::lock_holders(paths)
    }

    fn attribution_text(diagnostics: &str) -> Option<String> {
        super::attribution_text(diagnostics)
    }

    fn is_transient(report: RunReport) -> Option<String> {
        super::is_transient(report)
    }

    fn compiling_count(stdout: &[i64], stderr: &[i64]) -> i64 {
        super::compiling_count(stdout, stderr)
    }

    fn progress_series(report: RunReport) -> Vec<i64> {
        super::progress_series(report)
    }

    fn is_progress_stalled(series: &[i64]) -> bool {
        super::is_progress_stalled(series)
    }

    fn record_exec_output(root: &str, change: &str, slot: &str, output: &[i64]) -> Result<String, String> {
        super::record_exec_output(root, change, slot, output)
    }

    fn read_exec_command_in(change_dir: &str, exec_id: &str) -> Option<String> {
        super::read_exec_command_in(change_dir, exec_id)
    }

    fn exec_output_log_path_in(change_dir: &str, exec_id: &str) -> Option<String> {
        super::exec_output_log_path_in(change_dir, exec_id)
    }

    fn read_exec_output_delta_in(change_dir: &str, exec_id: &str, from_offset: u64) -> Option<ExecOutputDelta> {
        super::read_exec_output_delta_in(change_dir, exec_id, from_offset)
    }

    fn read_exec_output(root: &str, change: &str, exec_id: &str) -> Option<Vec<i64>> {
        super::read_exec_output(root, change, exec_id)
    }

    fn read_exec_output_in(change_dir: &str, exec_id: &str) -> Option<Vec<i64>> {
        super::read_exec_output_in(change_dir, exec_id)
    }

    fn kill_tree(pid: Option<i64>) -> serde_json::Value {
        super::kill_tree(pid)
    }
}
