use std::io;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use exec::SystemCommand;
#[cfg(windows)]
use exec::{resolve_shell, ShellBase};
use foundation::windows_name::is_reserved_path;
use orchestration::port::{IndexEntry, RebaseOutcome, StatusEntry, WorktreeSnapshot};
use workflow::write::RepoProbe;

/// 一次 git 子命令执行（stdout 捕获；stdin 关闭）
pub(crate) fn git(main_root: &Path, args: &[&str]) -> Result<String, String> {
    git_impl(main_root, args, None, None, &[])
}

/// Node 版本锚定版 git 子命令执行：git 锚（`-C` / cwd / 提交范围）仍为
/// `main_root`，仅 `with_node_version` 的版本文件回溯根换成 `node_root`——
/// `main_root` 为 worktree 落位（git 根）而 `.node-version` 所在 workspace
/// 是其子目录时，按 git 根向上回溯命不中，git hooks 会退到进程 PATH 默认
/// 的 node/pnpm（见 [`commit_all`]）。
fn git_with_node(
    main_root: &Path,
    node_root: &Path,
    envs: &[(&str, &str)],
    args: &[&str],
) -> Result<String, String> {
    git_impl(main_root, args, None, Some(node_root), envs)
}

/// stdin 载荷版 git 子命令执行：海量 pathspec 清单经
/// `--pathspec-from-file=- --pathspec-file-nul` 入线（git ≥ 2.25），规避
/// argv 展开——Windows CreateProcess 命令行 32767 上限在海量 untracked
/// 清单（test-execution 遗留 llvm-cov 产物 500+ 路径 ≈ 70KB）下 spawn 直接
/// os error 206（「文件名或扩展名太长」）。
pub(crate) fn git_stdin(
    main_root: &Path,
    args: &[&str],
    stdin_payload: &[u8],
) -> Result<String, String> {
    git_impl(main_root, args, Some(stdin_payload), None, &[])
}

fn git_impl(
    main_root: &Path,
    args: &[&str],
    stdin_payload: Option<&[u8]>,
    node_root: Option<&Path>,
    envs: &[(&str, &str)],
) -> Result<String, String> {
    let mut command = git_command(main_root, args, node_root);
    command.envs(envs.iter().copied());
    command
        .env("GIT_EDITOR", "true")
        .stdin(if stdin_payload.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        format!(
            "git 不可用（PATH 未发现 git）: {error}；change worktree 建域依赖 git，\
             请安装 git 并确认 PATH 可达后重试"
        )
    })?;
    if let Some(payload) = stdin_payload {
        // 尽力写 + drop 关管道（EOF 信号）。写错吞——git 提前退出（非法
        // pathspec 等）时管道断，退出码 / stderr 面已足；add 读 stdin 期间
        // stdout / stderr 输出近零，无管道互锁
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload);
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("git {} 收敛失败: {error}", args.join(" ")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let code = output.status.code().unwrap_or(-1);
        if git_not_found(code, &stderr) {
            return Err(git_missing_message());
        }
        return Err(format!(
            "git {} 失败（退出码 {}）: {}",
            args.join(" "),
            code,
            stderr.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// shell 包装层「git 未找到」哨兵（bash / PowerShell 两壳同文案）。与退出码
/// 127 联判——git 自身 stderr 偶然含该串或业务命令退出 127 时不误判环境缺失。
const GIT_NOT_FOUND: &str = "GIT_NOT_FOUND";

/// shell 包装层「git 未找到」判据
fn git_not_found(code: i32, stderr: &str) -> bool {
    code == 127 && stderr.contains(GIT_NOT_FOUND)
}

/// 「git 不可发现」统一文案（与 spawn 失败同口径：环境缺失，不是 git 业务失败）
fn git_missing_message() -> String {
    "git 不可用（PATH 未发现 git）：Git Bash / PowerShell 均未能定位 git；\
     change worktree 建域依赖 git，请安装 git 并确认 PATH 可达后重试"
        .to_owned()
}

/// git 子进程组装：Windows 经 shell 执行（Git Bash 优先、PowerShell 兜底），
/// 其余平台直 spawn `git`。`-C <root>` 由本函数统一追加。
///
/// Windows 壳探测沿 [`exec::resolve_shell`]（与 agent bash 工具同一底座：
/// PATH 命中 `Git\bin\bash.exe` / `Git\usr\bin\bash.exe` 等形态）；未探测到
/// Git Bash 时降级 PowerShell。两壳都不加载 profile（`bash -c` 不设
/// `BASH_ENV`、非 `-l` / `-i`，故不读 `~/.bashrc`；PowerShell `-NoProfile`），
/// 保持既有命令执行面的干净 stdout 与确定性，也不改写退出码：bash 以
/// `exec` 收口、PowerShell 以 `exit $LASTEXITCODE` 透传，三态判据面
/// （0 / 1 / 其余）语义不变。shell 进程以 git 根（worktree / 主仓根）为 cwd
/// 启动——与 `-C <root>` 同锚；`-C` 保留，相对 pathspec 与错误语境不变。
///
/// 不加载 `~/.bashrc` 的取舍：应用式持久 PATH 已含工具链（fnm aliases 等），
/// rc 不提供 git 所需环境；加载它反而每次调用 +~180ms、铸一个 fnm
/// multishell，且用户 rc 的 stdout 输出会污染字节级解析的 git 输出。
///
/// 参数一律以单引号 token 嵌入 `-c` 脚本而非走 bash 位置参数：Tauri 是原生
/// Windows 父进程，MSYS 运行时会对 bash 的 argv 先做 glob 展开与夹带引号的
/// 重解析（`-e .*` 被展开成 `.` `..` …、`\"$@\"` 被拆坏）；脚本整体作为
/// 单个 argv 不含可命中的通配形态，bash 侧再按 POSIX 单引号逐字还原。
///
/// 已知限制：MSYS 命令行解析会把 `\\` 折叠成 `\`，故 UNC 路径
/// （`\\server\share\…`）与含连续反斜杠的参数不经 bash 臂保真（不在支持面，
/// 见 desktop-crate-layout「vcs git 子进程的 Windows 壳执行基座」）。
fn git_command(main_root: &Path, args: &[&str], node_root: Option<&Path>) -> std::process::Command {
    #[cfg(windows)]
    let command = match resolve_shell() {
        shell @ ShellBase::GitBash(_) => {
            SystemCommand::script_with(&shell, &bash_git_script(main_root, args))
        }
        _ => SystemCommand::script_with(
            &ShellBase::PowerShell,
            &powershell_git_script(main_root, args),
        ),
    };
    #[cfg(not(windows))]
    let command = SystemCommand::bare("git")
        .arg("-C")
        .arg(main_root)
        .args(args);
    let mut command = command
        .with_node_version(node_root.unwrap_or(main_root))
        .into_std();
    command.current_dir(main_root);
    command
}

/// `bash -c` 脚本：git 不可发现时写哨兵退 127；否则 `exec` 让 git 接管进程
/// （stdin / stdout / stderr / 退出码全沿用 git 自身）。哨兵字面量与
/// [`GIT_NOT_FOUND`] 同值（const 不能拼进 const 脚本文本）。
#[cfg(windows)]
fn bash_git_script(main_root: &Path, args: &[&str]) -> String {
    let mut tokens: Vec<String> = Vec::with_capacity(args.len() + 2);
    tokens.push("-C".to_owned());
    tokens.push(main_root.to_string_lossy().into_owned());
    tokens.extend(args.iter().map(|arg| (*arg).to_owned()));
    let mut script = String::from(
        "command -v git >/dev/null 2>&1 || { echo GIT_NOT_FOUND >&2; exit 127; }; exec git",
    );
    for token in &tokens {
        script.push(' ');
        script.push_str(&sh_quote(token));
    }
    script
}

/// POSIX 单引号串转义（零插值形态：内嵌 `'` 写 `'\''`）
#[cfg(windows)]
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// PowerShell 兜底脚本：`Get-Command` 预检（缺失写同一哨兵退 127），命中后
/// 逐参单引号入线（PowerShell 单引号串零插值，内嵌 `'` 以 `''` 转义）并
/// `exit $LASTEXITCODE` 透传退出码。`-C <root>` 与 args 同序拼装。
#[cfg(windows)]
fn powershell_git_script(main_root: &Path, args: &[&str]) -> String {
    let mut tokens: Vec<String> = Vec::with_capacity(args.len() + 2);
    tokens.push("-C".to_owned());
    tokens.push(main_root.to_string_lossy().into_owned());
    tokens.extend(args.iter().map(|arg| (*arg).to_owned()));
    let mut script = format!(
        "$ErrorActionPreference='Stop'; \
         if($null -eq (Get-Command git -ErrorAction SilentlyContinue)) \
         {{[Console]::Error.WriteLine('{}'); exit 127}}; & git",
        GIT_NOT_FOUND
    );
    for token in &tokens {
        script.push(' ');
        script.push_str(&powershell_quote(token));
    }
    script.push_str("; exit $LASTEXITCODE");
    script
}

/// PowerShell 单引号串转义（零插值形态：内嵌 `'` 写 `''`）
#[cfg(windows)]
fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// untracked 清单（gitignore 面不入）：`ls-files --others --exclude-standard -z`
/// 的 NUL 分段（裸路径、原序）。
fn untracked_paths(root: &Path) -> Result<Vec<String>, String> {
    let raw = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    Ok(raw
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect())
}

/// 按 Windows 保留设备名分流：返回 (可索引, 保留名)。保留名跳过显式留痕——
/// git 枚举本身成功，跳过不是 git 失败；真实 git 失败仍由调用方 Err 上抛
///（`steps.rs` 的“取数失败显式传播、MUST NOT 降级”不因本过滤而改变）。
fn partition_windows_reserved(entries: Vec<String>, operation: &str) -> (Vec<String>, Vec<String>) {
    if !cfg!(windows) {
        return (entries, Vec::new());
    }
    let mut indexable = Vec::with_capacity(entries.len());
    let mut reserved = Vec::new();
    for entry in entries {
        if is_reserved_path(&entry) {
            reserved.push(entry);
        } else {
            indexable.push(entry);
        }
    }
    if !reserved.is_empty() {
        eprintln!(
            "[vcs] {operation} 跳过 Windows 保留设备名路径（git 无法索引；\
             如为误建文件请在 Git Bash 中删除）: {}",
            reserved.join(", ")
        );
    }
    (indexable, reserved)
}

/// 退出码通道（`git()` 的「非零即 Err」之外，需要**区分**退出 0 / 1 / 其余
/// 的判据面专用）：返回 `(退出码, stdout, stderr)`，spawn 失败仍 `Err`。
fn git_raw(main_root: &Path, args: &[&str]) -> Result<(i32, String, String), String> {
    let output = git_command(main_root, args, None)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| format!("git 不可用（PATH 未发现 git）: {error}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let code = output.status.code().unwrap_or(-1);
    if git_not_found(code, &stderr) {
        return Err(git_missing_message());
    }
    Ok((
        code,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr,
    ))
}

/// 落位 + 偏移一次派生：`rev-parse --show-toplevel --show-prefix` 一次 spawn
/// 两值——首行 = git 根、次行 = workspace root 相对 git 根的偏移（根 workspace
/// 为空行）。偏移取 git 自身的路径表示（`trim_end_matches('/')` 归一尾分隔符），
/// MUST NOT 由 canonicalize 路径 `strip_prefix` 重建（`\\?\` 前缀 / 真实大小写 /
/// `\` vs `/` 三坑）。toplevel 转本机分隔符（git 恒输出 `/`，Windows 亦然）——
/// 它直接进入落位目录拼装与记录持久化，不转会留下 `D:/x\_worktrees\…` 混式；
/// `rel` 保持 `/`（`HEAD:<rel>` 判据与 `WorktreePlacement` 契约要求 POSIX
/// 形式）。非 git 仓 / 裸仓 / 空输出映射显式引导（与 [`probe`] 同口径）。
pub(crate) fn placement(main_root: &Path) -> Result<(PathBuf, String), String> {
    let raw = git(
        main_root,
        &["rev-parse", "--show-toplevel", "--show-prefix"],
    )
    .map_err(|error| {
        if error.contains("not a git repository") || error.contains("must be run in a work tree") {
            format!(
                "主仓 {} 为非 git 仓：change worktree 落位需要 git 仓库，\
                 请先 git init 并提交",
                main_root.display()
            )
        } else {
            error
        }
    })?;
    let mut lines = raw.lines();
    let toplevel = lines.next().unwrap_or("").trim();
    if toplevel.is_empty() {
        return Err(format!(
            "主仓 {} 的 git 工作树根解析为空（rev-parse --show-toplevel 无输出）",
            main_root.display()
        ));
    }
    let rel = lines.next().unwrap_or("").trim_end_matches('/').to_owned();
    let toplevel = PathBuf::from(toplevel.replace('/', std::path::MAIN_SEPARATOR_STR));
    Ok((toplevel, rel))
}

/// `HEAD:<rel>` 在案判据：`rev-parse --verify --quiet HEAD:<rel>`——退出 0 =
/// 在案 true、1 = 缺席 false、其余 / spawn 失败 Err（fail-closed：「问不出来」
/// 与「不在案」显式可分）。`rel` 空（workspace root 即 git 根）零 spawn 直返
/// true。
pub(crate) fn tracked_at_head(main_root: &Path, rel: &str) -> Result<bool, String> {
    if rel.is_empty() {
        return Ok(true);
    }
    let reference = format!("HEAD:{rel}");
    let (code, _stdout, stderr) =
        git_raw(main_root, &["rev-parse", "--verify", "--quiet", &reference])?;
    match code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(format!(
            "git rev-parse --verify {reference} 失败（退出码 {code}）: {}",
            stderr.trim()
        )),
    }
}

/// 探测三连（git 可用 + git 仓 + HEAD + 脏仓单点）：`rev-parse
/// --is-inside-work-tree` → `rev-parse HEAD` → `status --porcelain`。非 git
/// 仓 / 空仓（无 HEAD）各映射显式引导文案（不静默）。
pub(crate) fn probe(main_root: &Path) -> Result<RepoProbe, String> {
    let inside = git(main_root, &["rev-parse", "--is-inside-work-tree"]).map_err(|error| {
        // 「fatal: not a git repository」语境 → 非 git 仓引导（与 git 缺失可辨）
        if error.contains("not a git repository") {
            format!(
                "主仓 {} 为非 git 仓：change worktree 建域需要 git 仓库（不回退主 root 创建），\
                 请先 git init 并提交",
                main_root.display()
            )
        } else {
            error
        }
    })?;
    if inside.trim() != "true" {
        return Err(format!(
            "主仓 {} 为非 git 仓（rev-parse --is-inside-work-tree 非 true）：\
             change worktree 建域需要 git 仓库（不回退主 root 创建）",
            main_root.display()
        ));
    }
    let head = git(main_root, &["rev-parse", "HEAD"]).map_err(|error| {
        // 空仓：HEAD 引用不存在（unknown revision 语境）→ 先提交引导
        if error.contains("unknown revision") || error.contains("ambiguous argument") {
            format!(
                "主仓 {} 为空 git 仓（无任何提交，HEAD 不存在）：请先提交再开新 change",
                main_root.display()
            )
        } else {
            error
        }
    })?;
    let head = head.trim().to_owned();
    let status = git(main_root, &["status", "--porcelain"])?;
    Ok(RepoProbe {
        head,
        dirty: !status.trim().is_empty(),
    })
}

/// 分支在案校验：`show-ref --verify --quiet refs/heads/<branch>`（退出 0 =
/// 在案 true；退出 1 = miss false；其余 Err）。
pub(crate) fn branch_exists(main_root: &Path, branch: &str) -> Result<bool, String> {
    let reference = format!("refs/heads/{branch}");
    let (code, _stdout, stderr) =
        git_raw(main_root, &["show-ref", "--verify", "--quiet", &reference])?;
    match code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(format!(
            "git show-ref --verify {reference} 失败（退出码 {code}）: {}",
            stderr.trim()
        )),
    }
}

/// worktree 建域：`git worktree add -b <branch> <path>`——基线恒主仓 HEAD
/// 检出（主仓未提交改动不进入 worktree），branch 于建域时铸出。建域前先装
/// Windows 保留名 ignore 规则（失败即零 worktree，保持 create 补偿语义
/// “失败面零残留”——worktree add 之后才失败会留下未补偿目录）。
pub(crate) fn add_worktree(main_root: &Path, worktree: &Path, branch: &str) -> Result<(), String> {
    // 先装 Windows 保留名 ignore 规则：失败即零 worktree，保持 create 补偿
    // 语义“失败面零残留”（worktree add 之后才失败会留下未补偿目录）。
    ensure_windows_reserved_exclude(main_root)?;
    git(
        main_root,
        &["worktree", "add", "-b", branch, &worktree.to_string_lossy()],
    )
    .map(|_| ())
}

/// worktree 回收单点（两段式）：`git worktree remove --force <path>` 成功即
/// `Ok`；该调用失败则以 **OS 层删除**兜底（目录已不在场 → `git worktree
/// prune` → `Ok`；目录在场 → 删该目录树 → `prune` → `Ok`），两段皆失败才
/// `Err`。`Ok` 语义统一为「磁盘已无该目录」（含缺席幂等）。三处消费：create
/// 树写出补偿、删除面「同时清空 worktree」、归档相位 Cleanup 步——`WorktreePort`
/// 与 `ArchiveVcsPort` 两缝委托本实现，同一 `Err` 文案。
///
/// 存在理由：git 的删除序是**先拆登记（admin 目录 + 登记表条目）、再删文件**
/// （`--force` 与否一致），故任何一次删除失败都留下「git 已注销」的孤儿目录
/// ——`git worktree list` 不显示、`prune` 无事可做、`remove` 报
/// `not a working tree`。不存在「失败即回滚、可安全重试」的路径，OS 层兜底
/// 因此是唯一的自愈手段。
///
/// 失败面（两段皆失败）携路径 / 原 git 错误 / OS 错误 / 占用成因清单 / 双源
/// 对账指引；`prune` 仅在目标目录已不在场之后调用（登记仍有效的活 worktree
/// 不受波及），失败静默吞；零重试零退避。兜底成功而 git 段失败时原 `git` 错误
/// 以 `[vcs]` 前缀 stderr 留痕（`commit_all` 同一先例）。
pub(crate) fn remove_worktree(main_root: &Path, worktree: &Path) -> Result<(), String> {
    if is_protected_path(main_root, worktree) {
        return Err(format!(
            "拒绝回收 worktree {}：该路径为主仓 {} 自身、其祖先、其子目录或文件系统根\
             （护栏，磁盘零变化）",
            worktree.display(),
            main_root.display()
        ));
    }
    let git_error = match git(
        main_root,
        &["worktree", "remove", "--force", &worktree.to_string_lossy()],
    ) {
        Ok(_) => return Ok(()),
        Err(error) => error,
    };
    // 第二段只看目录生死（git 段失败即「已注销」，MUST NOT 依 git 状态再判）
    let root_hint = worktree.parent().map_or_else(
        || "（未知：worktree 路径无父目录）".to_owned(),
        |parent| parent.display().to_string(),
    );
    match delete_tree(worktree) {
        Ok(()) => eprintln!(
            "[vcs] git worktree remove 失败，已以 OS 层兜底回收 {}: {git_error}",
            worktree.display()
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => eprintln!(
            "[vcs] git worktree remove 失败且目录不在场（按幂等成功收口）{}: {git_error}",
            worktree.display()
        ),
        Err(io_error) => {
            return Err(format!(
                "worktree 回收失败（{}）：git 与 OS 层删除均失败；原 git 错误: {git_error}；\
                 OS 删除错误: {io_error}；常见占用源: {WT_HOLDERS_HINT}——释放占用后重试即收敛\
                 （强杀占用进程后立即释放，无需等待）；残留对账须双源: ① git worktree list；\
                 ② 直接检查 worktree 落位根 {root_hint} 下的子目录——删除失败留下的残留不在\
                 git 登记面（git 已注销: list 不显示、prune 无事可做、remove 报 not a \
                 working tree），直接删除该子目录即可",
                worktree.display()
            ));
        }
    }
    let _ = prune_worktrees(main_root);
    Ok(())
}

/// 两段式皆失败时的常见占用源（固定短语——失败面是「目录树里某个未知文件被
/// 锁」，目录规模下逐文件点名不可行，故给可执行的排除动作而非假精确的占用
/// 者）。
const WT_HOLDERS_HINT: &str = "终端 cwd（终端或子进程在 worktree 内）、\
    编辑器打开的文件、常驻子进程（dev server / watcher）、杀毒实时扫描、云同步客户端";

/// 兜底护栏：拒绝回收主仓自身、其祖先、其子目录与文件系统根（空路径同拒）。
/// 「子目录」判据不会误伤合法 worktree——落位根 `<git 根父目录>/` 与 git 根
/// 同级，主仓（git 根或其子目录）不包含 `_worktrees` 子树。
fn is_protected_path(main_root: &Path, worktree: &Path) -> bool {
    if worktree.as_os_str().is_empty() {
        return true;
    }
    let main = comparable_path(main_root);
    let target = comparable_path(worktree);
    // path == main_root 被 main.starts_with(&target) 涵盖
    target.parent().is_none() || main.starts_with(&target) || target.starts_with(&main)
}

/// 护栏用的路径可比形态：能 canonicalize 则取其（存在路径的唯一真相，同时消解
/// 符号链接与 Windows 大小写差异），失败退 `std::path::absolute`（缺席路径——
/// 此时删除本就无对象，误判无害），再剥 Windows 扩展前缀并在 Windows 小写化。
fn comparable_path(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy();
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if cfg!(windows) {
        PathBuf::from(stripped.to_lowercase())
    } else {
        PathBuf::from(stripped)
    }
}

/// OS 层兜底删除（绕过 git 登记语义）：Windows 对**盘符绝对路径**包一层 `\\?\`
/// 扩展前缀（超长路径面），UNC（`\\server\share`，需 `\\?\UNC\…` 形态）与已带
/// 前缀的路径直删；POSIX 直删。零重试、零属性清理——只读 / 保留名 / ADS / 符号
/// 链接目标失败即 `Err`（诚实上报）。
fn delete_tree(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        // 前缀只对盘符路径有意义：`\\` 开头的 UNC / 已扩展形态加了反而失真，
        // 直删即可（超长 UNC 属未覆盖面，失败照 Err 上报而非静默留残）
        if path.is_absolute() && !text.starts_with(r"\\") {
            return std::fs::remove_dir_all(PathBuf::from(format!(r"\\?\{}", text)));
        }
    }
    std::fs::remove_dir_all(path)
}

/// `git worktree prune`（清「目录已不存在」的残留 admin）：**仅在目标目录已不
/// 在场之后**调用——登记仍有效且目录在场的活 worktree 不受波及。失败由调用点
/// 静默吞（目录已回收即主目标达成）。
fn prune_worktrees(main_root: &Path) -> Result<String, String> {
    git(main_root, &["worktree", "prune"])
}

/// 分支补偿删除：`git branch -D <branch>`（补偿面；不触碰主仓工作区）。
pub(crate) fn delete_branch(main_root: &Path, branch: &str) -> Result<(), String> {
    git(main_root, &["branch", "-D", branch]).map(|_| ())
}

// ---------------------------------------------------------------------------
// 归档子命令族（design desktop-archive-change D8/D9 + archive-rebase-merge）：
// 归档链的提交 / 合入（worktree 内 rebase 重放 + 主仓 ff-only 快进——线性历
// 史零 merge commit，冲突态保留在 worktree）/ 快照 / 代续走 / abort / pathspec
// 提交 / 探测面——全部 `git -C <root>` 同步 spawn、argv 直传零 shell 包装（提
// 交信息引号形态不适用——R7 留痕）；清单 / 快照读取全线 `-z`（NUL 分隔零引号
// 形态——路径引号与非 ASCII 形态免疫，R6）
// ---------------------------------------------------------------------------

/// 脏探测：`status --porcelain [-- pathspec…]` 非空即真（空 paths = 全域；
/// gitignore 面不计）。探测失败（git 不可用等）映射 false——调用方以「干净」
/// 幂等跳过，失败面由后续显式 git 段（合入 / 提交）承载。
pub(crate) fn dirty(root: &Path, paths: &[&str]) -> bool {
    let mut args: Vec<&str> = vec!["status", "--porcelain"];
    if !paths.is_empty() {
        args.push("--");
        args.extend_from_slice(paths);
    }
    git(root, &args)
        .map(|output| !output.trim().is_empty())
        .unwrap_or(false)
}

/// 归档提交的 husky 旁路环境：husky 4 认 `HUSKY_SKIP_HOOKS`、husky 5+ 认
/// `HUSKY=0`（两代开关并存，跨版本零探测）。只关 husky 钩子——`commit-msg`
/// 等非 husky 钩子照常执行（Gerrit Change-Id 等提交信息面不能被吞）。
const COMMIT_HUSKY_BYPASS: [(&str, &str); 2] = [("HUSKY_SKIP_HOOKS", "1"), ("HUSKY", "0")];

/// worktree 全域提交：`add -A` + `commit -m`——add 范围 = worktree 全域
///（worktree 为 change 私有执行锚，全域即本 change 编辑集与 spec 同步产物；
/// `add -A` 尊重 .gitignore，bootstrap 的 node_modules 不进提交）。
/// Windows 保留设备名先由 [`ensure_windows_reserved_exclude`] 归入 ignore
/// 面；pattern 漏网时由 [`add_all_skipping_reserved`] 精确判出并从 pathspec
/// 排除。若排除后索引面为空（仅剩保留名），按幂等成功收口——生产侧 archive
/// Commit 步本就以 `dirty` 探测跳过，此支路只覆盖探测后 pattern 漏网的竞态。
///
/// `node_root`：提交进程的 Node 版本锚（`Some` = change 执行根；`None` =
/// 回落 worktree）。提交以 worktree 落位根为 git 锚，而子目录 workspace 的
/// `.node-version` / `.nvmrc` 位于其下 workspace 子目录——按 git 根向上回溯
/// 命不中，git hooks（husky 等）会退到进程 PATH 的默认 node/pnpm，husky 4
/// 的 `pnpx --no-install` 在 pnpm 7+ 已移除，提交直接失败；显式锚定后
/// `fnm exec` 前缀 PATH，其余 git 钩子与子进程同享 workspace 工具链。git 锚
/// 与提交范围 MUST NOT 随 `node_root` 变化（`add -A` 仍是 worktree 全域）。
///
/// 提交进程以 [`COMMIT_HUSKY_BYPASS`] 旁路 husky 钩子：worktree 的依赖引导
/// 是「失败仅告警」的尽力语义，husky pre-commit（lint-staged 等）依赖完整
/// `node_modules`，缺件时归档会卡在最后一步；校验面由工作流自身的
/// static-analysis / test 相位承担。MUST NOT 以 `--no-verify` 整体旁路——
/// 那会连 commit-msg 一并吞掉。
pub(crate) fn commit_all(
    worktree: &Path,
    node_root: Option<&Path>,
    message: &str,
) -> Result<(), String> {
    ensure_windows_reserved_exclude(worktree)?;
    let reserved = add_all_skipping_reserved(worktree, &[], "commit_all")?;
    if !reserved.is_empty() {
        let staged = git(worktree, &["diff", "--cached", "--name-only", "-z"])?;
        if staged.split('\0').all(|entry| entry.is_empty()) {
            eprintln!(
                "[vcs] commit_all 无索引面改动（仅剩已排除的 Windows 保留设备名路径）\
                 ——按幂等成功收口: {}",
                reserved.join(", ")
            );
            return Ok(());
        }
    }
    git_with_node(
        worktree,
        node_root.unwrap_or(worktree),
        &COMMIT_HUSKY_BYPASS,
        &["commit", "-m", message],
    )
    .map(|_| ())
}

/// `git add -A` 的保留名避让（返回被排除的保留名）。无 reserved 时 argv 与
/// 旧行为逐字一致（POSIX 恒走此分支，零额外 git spawn）；有 reserved 时把
/// 正值 pathspec 与 `:(exclude,literal)<path>` 经 stdin NUL 入线——数量不可
/// 控，沿用既有 `--pathspec-from-file` 形态规避 Windows argv 上限。保留名
/// 只可能来自 pattern 漏网（大小写配置 / ADS / 尾随空格等），plain 形态已被
/// `.git/info/exclude` 剔除。
fn add_all_skipping_reserved(
    root: &Path,
    positive: &[&str],
    operation: &str,
) -> Result<Vec<String>, String> {
    let reserved = if cfg!(windows) {
        partition_windows_reserved(untracked_paths(root)?, operation).1
    } else {
        Vec::new()
    };
    if reserved.is_empty() {
        let mut args: Vec<&str> = vec!["add", "-A"];
        if !positive.is_empty() {
            args.push("--");
            args.extend_from_slice(positive);
        }
        git(root, &args)?;
        return Ok(reserved);
    }
    let mut payload = Vec::new();
    if positive.is_empty() {
        payload.extend_from_slice(b".\0");
    }
    for path in positive {
        payload.extend_from_slice(path.as_bytes());
        payload.push(0);
    }
    for path in &reserved {
        payload.extend_from_slice(format!(":(exclude,literal){path}").as_bytes());
        payload.push(0);
    }
    git_stdin(
        root,
        &["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"],
        &payload,
    )?;
    Ok(reserved)
}

/// 祖先判定：`merge-base --is-ancestor <branch> HEAD`——退出 0 = 分支已合入
/// true、1 = 未合入 false、其余（分支缺失等）Err（与 miss 可辨）。
pub(crate) fn branch_merged(main_root: &Path, branch: &str) -> Result<bool, String> {
    let (code, _stdout, stderr) =
        git_raw(main_root, &["merge-base", "--is-ancestor", branch, "HEAD"])?;
    match code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(format!(
            "git merge-base --is-ancestor {branch} HEAD 失败（退出码 {code}）: {}",
            stderr.trim()
        )),
    }
}

/// worktree 内分支重放（冲突态保留语义）
pub(crate) fn rebase_branch(worktree: &Path, onto: &str) -> Result<RebaseOutcome, String> {
    match git(worktree, &["rebase", "--empty=drop", onto]) {
        Ok(_) => Ok(RebaseOutcome::Rebased),
        Err(error) => match unmerged_files(worktree) {
            Ok(files) if !files.is_empty() => Ok(RebaseOutcome::Conflicted(files)),
            _ => {
                // 尽力收口（冲突态恢复干净；失败如「无 rebase 可 abort」静默忽略）
                let _ = git(worktree, &["rebase", "--abort"]);
                Err(format!(
                    "{error}；归档合入失败（分支重放至 {onto} 冲突或 worktree 状态不允许），\
                     已尽力执行 git rebase --abort 收口：请手动处置冲突（在 worktree 内自行\
                     rebase 解冲突或调整 worktree 状态）后重试归档"
                ))
            }
        },
    }
}

/// 主仓快进（重放的后半段）
pub(crate) fn ff_merge(main_root: &Path, branch: &str) -> Result<(), String> {
    git(main_root, &["merge", "--ff-only", branch])
        .map(|_| ())
        .map_err(|error| {
            format!(
                "{error}；主仓快进失败（分支重放已完成，快进前主仓前进或主仓状态不允许）：\
                 请重试归档（重试将重放至主仓新 tip）或手动 git merge --ff-only {branch} 收口"
            )
        })
}

/// unmerged 清单（冲突判据读取面）：`diff --name-only --diff-filter=U -z`——
/// NUL 分隔零引号形态（Windows 路径引号 / 非 ASCII 形态免疫，R6）。
fn unmerged_files(main_root: &Path) -> Result<Vec<String>, String> {
    let raw = git(main_root, &["diff", "--name-only", "--diff-filter=U", "-z"])?;
    Ok(raw
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect())
}

pub(crate) fn worktree_snapshot(root: &Path) -> Result<WorktreeSnapshot, String> {
    let head = git(root, &["rev-parse", "HEAD"])?.trim().to_owned();
    let rebase_head = rebase_head_sha(root)?;
    let status = parse_status_z(&git(root, &["status", "--porcelain", "-z"])?);
    let index = parse_ls_files_z(&git(root, &["ls-files", "-s", "-z"])?);
    Ok(WorktreeSnapshot {
        head,
        rebase_head,
        status,
        index,
    })
}

fn rebase_head_sha(root: &Path) -> Result<Option<String>, String> {
    let state_dir = git(root, &["rev-parse", "--git-path", "rebase-merge"])?;
    if !Path::new(state_dir.trim()).exists() {
        return Ok(None);
    }
    let (code, stdout, stderr) = git_raw(root, &["rev-parse", "-q", "--verify", "REBASE_HEAD"])?;
    match code {
        0 => Ok(Some(stdout.trim().to_owned())),
        1 => Ok(Some("<rebase-merge>".to_owned())),
        _ => Err(format!(
            "git rev-parse -q --verify REBASE_HEAD 失败（退出码 {code}）: {}",
            stderr.trim()
        )),
    }
}

/// `status --porcelain -z` 解析：条目 = XY + 空格 + 路径，NUL 分隔；rename /
/// copy（X ∈ {R, C}）条目后随第二个 NUL 段（原路径）——跳过并记新路径（
/// `-z` 下路径裸出，零引号形态）。
fn parse_status_z(raw: &str) -> Vec<StatusEntry> {
    let segments: Vec<&str> = raw
        .split('\0')
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut entries = Vec::new();
    let mut iter = segments.into_iter().peekable();
    while let Some(segment) = iter.next() {
        let bytes = segment.as_bytes();
        if bytes.len() < 3 {
            continue; // 畸形段（XY + 空格 + 至少一路径字符）——跳过
        }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        if x == 'R' || x == 'C' {
            iter.next(); // rename 双段：第二段为原路径，跳过（记新路径）
        }
        entries.push(StatusEntry {
            x,
            y,
            path: segment[3..].to_owned(),
        });
    }
    entries
}

/// `ls-files -s -z` 解析：条目 = `<mode> <hash> <stage>\t<path>`，NUL 分隔。
fn parse_ls_files_z(raw: &str) -> Vec<IndexEntry> {
    raw.split('\0')
        .filter(|segment| !segment.is_empty())
        .filter_map(|segment| {
            let (meta, path) = segment.split_once('\t')?;
            let mut fields = meta.split_whitespace();
            Some(IndexEntry {
                mode: fields.next()?.to_owned(),
                hash: fields.next()?.to_owned(),
                stage: fields.next()?.parse::<u8>().ok()?,
                path: path.to_owned(),
            })
        })
        .collect()
}

/// rebase 续走收口：`git rebase --continue`——沿用重放提交既定信息（GIT_EDITOR
/// 已在 `git()` 钉死——零交互面）；多提交分支逐个重放，下一个提交冲突 → 非
/// 零退出且 unmerged 非空 → [`RebaseOutcome::Conflicted`]（调用方循环解算）；
/// 清单空 = 非冲突失败 → `Err` 带 git 语境（链侧附人工收口引导——解算成果
/// 已验，不自动 abort）。
pub(crate) fn rebase_continue(worktree: &Path) -> Result<RebaseOutcome, String> {
    match git(worktree, &["rebase", "--continue"]) {
        Ok(_) => Ok(RebaseOutcome::Rebased),
        Err(error) => match unmerged_files(worktree) {
            Ok(files) if !files.is_empty() => Ok(RebaseOutcome::Conflicted(files)),
            _ => Err(error),
        },
    }
}

/// lean 收口面：`git rebase --abort`——worktree 恢复重放前干净态；Err 上抛由
/// 链侧附注呈现（不静默吞二次失败）。
pub(crate) fn rebase_abort(worktree: &Path) -> Result<(), String> {
    git(worktree, &["rebase", "--abort"]).map(|_| ())
}

/// 主仓当前分支名：`branch --show-current`（空输出 = detached HEAD → 显式
/// Err 引导——重放与快进目标 = HEAD 所在分支，detached 无从合入）。
pub(crate) fn current_branch(main_root: &Path) -> Result<String, String> {
    let branch = git(main_root, &["branch", "--show-current"])?
        .trim()
        .to_owned();
    if branch.is_empty() {
        return Err(format!(
            "主仓 {} 处于 detached HEAD（branch --show-current 空输出）：归档合入目标不明确，\
             请先切换到目标分支后重试",
            main_root.display()
        ));
    }
    Ok(branch)
}

/// pathspec 圈定提交：`add -A -- <paths…>` + `commit -m <msg> -- <paths 各自
/// "/**" 形态>`——commit pathspec 用 glob 形态覆盖已删除路径（裸目录 pathspec
/// 对已删除目录报 "did not match"），且不受 index 干净度约束；无关 staged /
/// untracked 条目在 pathspec 圈外原样保留（不吞并纪律的机械保证）。Windows
/// 保留设备名先归 ignore 面，pattern 漏网时经 [`add_all_skipping_reserved`]
/// 精确排除；若圈内仅剩保留名则显式 `Err`（不伪装提交成功）。
pub(crate) fn commit_paths(main_root: &Path, paths: &[&str], message: &str) -> Result<(), String> {
    ensure_windows_reserved_exclude(main_root)?;
    let reserved = add_all_skipping_reserved(main_root, paths, "commit_paths")?;
    let globs: Vec<String> = paths.iter().map(|path| format!("{path}/**")).collect();
    if !reserved.is_empty() {
        // 与 commit 同用 `path/**` glob 探测（裸目录 pathspec 对已删除目录报
        // "did not match"）；圈内仅剩保留名时显式 Err，不伪装成功。
        let mut diff_args: Vec<&str> = vec!["diff", "--cached", "--name-only", "-z", "--"];
        diff_args.extend(globs.iter().map(String::as_str));
        let staged = git(main_root, &diff_args)?;
        if staged.split('\0').all(|entry| entry.is_empty()) {
            return Err(format!(
                "归档提交失败：路径圈内仅剩 Windows 保留设备名文件（git 无法索引）: {}；\
                 请在 Git Bash 中删除这些文件（勿使用 `2>nul` 重定向）后重试",
                reserved.join(", ")
            ));
        }
    }
    let mut commit_args: Vec<&str> = vec!["commit", "-m", message, "--"];
    commit_args.extend(globs.iter().map(String::as_str));
    git(main_root, &commit_args).map(|_| ())
}

// ---------------------------------------------------------------------------
// 基线恢复（initialize 相位 Clean 步 spawn 单点；经 ArchiveVcsPort 缝消费——
// 排除面组装驻 walker 调用方，infra 无状态）
// ---------------------------------------------------------------------------

/// worktree 基线恢复
pub(crate) fn restore_baseline(worktree: &Path, exclusions: &[&str]) -> Result<String, String> {
    // fail-closed 护栏：workspace 自身必须是 git 仓根（`rev-parse --show-toplevel`
    // 与 canonicalize(worktree) 等值）。git 对非仓目录向上回溯，普通目录落在某仓内
    // （如 mutation 重定向后的 TEMP 落在真 worktree 的 `target/mutants-scratch`）时
    // `reset --hard` / `clean` 命中的是外层仓——把「路径不是仓库根」的输入放大成对
    // 外层仓的破坏性 reset。不等即 Err，零副作用（在任何写盘 / git 变更之前判定）。
    let toplevel = git(worktree, &["rev-parse", "--show-toplevel"])?;
    let toplevel = toplevel.trim();
    if toplevel.is_empty() {
        return Err(format!(
            "worktree {} 的 git 工作树根解析为空（rev-parse --show-toplevel 无输出）",
            worktree.display()
        ));
    }
    let toplevel_path = PathBuf::from(toplevel.replace('/', std::path::MAIN_SEPARATOR_STR));
    if comparable_path(&toplevel_path) != comparable_path(worktree) {
        return Err(format!(
            "拒绝恢复基线 {0}：该路径不是 git 仓根（git 工作树根为 {1}）；\
             请确认传入的是 worktree 根目录，主仓未受影响",
            worktree.display(),
            toplevel_path.display()
        ));
    }
    // 先装 ignore 规则再 reset：失败发生在丢弃改动之前（避免半恢复态）。
    // ensure 后 `clean -fd`（不带 -x）会跳过被忽略的保留名文件。
    ensure_windows_reserved_exclude(worktree)?;
    git(worktree, &["reset", "--hard"])?;
    let mut clean_args: Vec<&str> = vec!["clean", "-fd"];
    for pattern in exclusions {
        clean_args.push("-e");
        clean_args.push(pattern);
    }
    git(worktree, &clean_args)?;
    Ok(format!(
        "已恢复基线（reset --hard + clean -fd，排除面 {0} 项）",
        exclusions.len()
    ))
}

// ---------------------------------------------------------------------------
// 变更文件清单 / 补丁（突变范围唯一入口——`change_edit_set` 是全仓取 diff /
// 列清单的单点封装，`change_edit_patch` 与其同居；checks-runtime 依赖面零 vcs，
// 清单与补丁经 `ArchiveVcsPort` 缝注入 MutationRunner）
// ---------------------------------------------------------------------------

/// 变更文件清单唯一入口
///
/// `git diff` 默认以**仓库根**为路径基准；workspace 为仓库子目录时（worktree
/// 落位 `host/<rel>`）会出 `client/app/...` 前缀，与 `tests[].root` 的 workspace
/// 相对坐标系错位——归桶零命中会静默走 EmptyDiff 零突变。`--relative` 把 diff
/// 面收敛到 cwd（= workspace 根）并以它为基准；根 workspace 下零变化。
pub(crate) fn change_edit_set(root: &Path, base: &str) -> Result<Vec<String>, String> {
    validate_base(base)?;
    ensure_mutation_artifact_exclude(root)?;
    ensure_windows_reserved_exclude(root)?;
    let tracked = git(root, &["diff", base, "--name-only", "-z", "--relative"])?;
    let (untracked, _) = partition_windows_reserved(untracked_paths(root)?, "change_edit_set");
    let mut files = std::collections::BTreeSet::new();
    for entry in tracked.split('\0').filter(|entry| !entry.is_empty()) {
        files.insert(entry.replace('\\', "/"));
    }
    for entry in untracked {
        files.insert(entry.replace('\\', "/"));
    }
    Ok(files.into_iter().collect())
}

/// mutation 调试产物忽略规则（`.git/info/exclude` 追加面；basename 语义任意
/// 深度命中——`_stryker-tmp/` 目录段 / `mutation-stryker-seg-*.conf.json` /
/// `mutation-stryker-seg-*.pin.cjs` / 常驻增量结果 `stryker-incremental.json`）。
/// 一次 ensure 三覆盖：`commit_all` 的 `add -A`、`dirty` 的 `status --porcelain`、
/// 本清单的 `ls-files --others --exclude-standard` 全自动剔除——失败段调试产物
/// 留盘复现与常驻增量文件均 MUST NOT 进归档提交。Windows 保留设备名走同文件、
/// 独立 ensure（[`ensure_windows_reserved_exclude`]）；两者共用
/// [`ensure_exclude_patterns`] 的幂等写盘语义。
const MUTATION_EXCLUDE_PATTERNS: [&str; 4] = [
    "_stryker-tmp/",
    "mutation-stryker-seg-*.conf.json",
    "mutation-stryker-seg-*.pin.cjs",
    "stryker-incremental.json",
];

/// Windows 保留设备名忽略规则（`.git/info/exclude` 追加面；任意深度命中）。
/// Git for Windows 的路径校验拒绝这些名字入索引——untracked 面混入一条即令
/// `add -N`（`invalid path`）/ `add -A`（`unable to index file`）整批 abort
///（退出 128）。与
/// [`MUTATION_EXCLUDE_PATTERNS`] 同走 [`ensure_exclude_patterns`]，但只在
/// Windows 安装（POSIX 的 `nul` 是合法文件名）。`lpt[0-9]` 覆盖 LPT0（git
/// 拒绝）；`com[1-9]` 不覆盖 COM0（git 允许）。大小写形态依赖
/// `core.ignorecase=true`（Windows 仓默认）。
const WINDOWS_RESERVED_EXCLUDE_PATTERNS: [&str; 16] = [
    "nul",
    "nul.*",
    "con",
    "con.*",
    "prn",
    "prn.*",
    "aux",
    "aux.*",
    "conin$",
    "conin$.*",
    "conout$",
    "conout$.*",
    "com[1-9]",
    "com[1-9].*",
    "lpt[0-9]",
    "lpt[0-9].*",
];

/// 幂等确保 mutation 调试产物忽略规则写入 workspace `.git/info/exclude`：
/// 已全在 → 零写盘；缺任一 → 补齐（`.git/info` 目录缺失则创建；行终止符跟随
/// 既有内容——CRLF 仓不写裸 LF）。配套撤出 staged 面残留（修复前 `git add -N`
/// 的 intent-to-add——tracked 面 ignore 盖不住，`add -A` 会真正收录；文件留
/// 盘只撤索引）。写盘 / git 失败显式 `Err`（保证优先：排除写不进就别让
/// mutation 继续跑）。经 `git rev-parse --git-path` 解析——linked worktree 返回
/// 主仓 common-dir 绝对路径（主仓 + 全部 worktree 共享一份）。
pub(crate) fn ensure_mutation_artifact_exclude(root: &Path) -> Result<(), String> {
    ensure_exclude_patterns(root, &MUTATION_EXCLUDE_PATTERNS)?;
    reset_staged_mutation_artifacts(root)
}

/// 幂等确保 Windows 保留设备名忽略规则写入共享 `.git/info/exclude`（非
/// Windows 零动作、零 git spawn）。不触发 staged reset——保留名本就无法入
/// 索引，不存在 intent-to-add 残留。
pub(crate) fn ensure_windows_reserved_exclude(root: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Ok(());
    }
    ensure_exclude_patterns(root, &WINDOWS_RESERVED_EXCLUDE_PATTERNS)
}

/// 幂等追加 pattern 到 `.git/info/exclude`：已全在 → 零写盘；缺任一 → 补齐
/// （`.git/info` 目录缺失则创建；行终止符跟随既有内容——CRLF 仓不写裸 LF）。
/// 写盘 / git 失败显式 `Err`（排除规则写不进时调用链显式失败，不静默降级）。
fn ensure_exclude_patterns(root: &Path, patterns: &[&str]) -> Result<(), String> {
    let exclude_path = resolve_info_exclude(root)?;
    let existing = std::fs::read_to_string(&exclude_path).unwrap_or_default();
    if patterns
        .iter()
        .all(|pattern| exclude_line_present(&existing, pattern))
    {
        return Ok(());
    }
    if let Some(parent) = exclude_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("git 忽略目录创建失败 {}: {error}", parent.display()))?;
    }
    let newline = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut updated = existing.clone();
    for pattern in patterns {
        if !exclude_line_present(&existing, pattern) {
            if !updated.is_empty() && !updated.ends_with(newline) {
                updated.push_str(newline);
            }
            updated.push_str(pattern);
            updated.push_str(newline);
        }
    }
    std::fs::write(&exclude_path, updated)
        .map_err(|error| format!("git 忽略规则写盘失败 {}: {error}", exclude_path.display()))?;
    Ok(())
}

/// `.git/info/exclude` 路径解析（`git rev-parse --git-path`——相对输出对
/// root 绝对化；linked worktree 返回主仓绝对路径直接可用）。
fn resolve_info_exclude(root: &Path) -> Result<PathBuf, String> {
    let raw = git(root, &["rev-parse", "--git-path", "info/exclude"])?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("mutation 调试产物忽略规则定位失败：git-path info/exclude 输出为空".to_owned());
    }
    let path = Path::new(trimmed);
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    })
}

/// 行级存在判定（剥 `\r` 后整行相等——避免子串误命中注释行）。
fn exclude_line_present(content: &str, pattern: &str) -> bool {
    content
        .split('\n')
        .any(|line| line.trim_end_matches('\r') == pattern)
}

/// staged 条目是否 mutation 调试产物（路径含 `_stryker-tmp` 段，或 basename
/// 匹配临时 config / jest 实例钉命名前缀与后缀）。
fn is_mutation_artifact_entry(entry: &str) -> bool {
    let segments: Vec<&str> = entry.split('/').collect();
    if segments
        .iter()
        .take(segments.len().saturating_sub(1))
        .any(|segment| *segment == "_stryker-tmp")
    {
        return true;
    }
    segments
        .last()
        .copied()
        .unwrap_or(entry)
        .starts_with("mutation-stryker-seg-")
        && (entry.ends_with(".conf.json") || entry.ends_with(".pin.cjs"))
}

/// 撤出索引面的 mutation 调试产物（`git reset -q --` 只撤索引、文件留盘——
/// 用户不会主动 stage 这两个自有命名，安全）。探测面用 `ls-files --cached`
///（索引清单）：intent-to-add 条目不出现在 `diff --cached`（实测），但确在
/// 索引里、`add -A` / `commit` 会真正收录——升级残留场景靠本面撤出。
fn reset_staged_mutation_artifacts(root: &Path) -> Result<(), String> {
    let staged = git(root, &["ls-files", "--cached", "-z"])?;
    let matches: Vec<&str> = staged
        .split('\0')
        .filter(|entry| !entry.is_empty() && is_mutation_artifact_entry(entry))
        .collect();
    if matches.is_empty() {
        return Ok(());
    }
    let mut args: Vec<&str> = vec!["reset", "-q", "--"];
    args.extend(matches.iter().copied());
    git(root, &args).map(|_| ())
}

/// `--in-diff` 补丁唯一入口：untracked 面先行 `git add -N`（intent-to-add——不改
/// 文件内容、不改 worktree 语义：worktree 为 change 私有执行锚，归档 `commit_all`
/// 本就 `add -A` 收编；重复执行幂等，不回退标记）再 `git diff <base>` 输出
/// unified diff 文本。与 [`change_edit_set`] 同居 vcs 单点，checks 侧零 git spawn。
/// untracked 面与 [`change_edit_set`] 同源同集：Windows 保留设备名经
/// [`partition_windows_reserved`] 剔除后再重建 NUL 载荷（逐项原始字节 + 尾
/// NUL，与 `ls-files -z` 原样回喂逐字等价）；全被过滤则不 spawn `add -N`。
pub(crate) fn change_edit_patch(root: &Path, base: &str) -> Result<String, String> {
    validate_base(base)?;
    ensure_windows_reserved_exclude(root)?;
    // 仅对 untracked 清单面做 intent-to-add（与 change_edit_set 的 untracked 口径
    // 同源同集——gitignore 面不入）
    let (untracked, _) = partition_windows_reserved(untracked_paths(root)?, "change_edit_patch");
    if !untracked.is_empty() {
        // 清单经 stdin NUL 入线：argv 展开面在海量 untracked（llvm-cov 产物等
        // 500+ 路径）下超 Windows CreateProcess 命令行 32767 上限——spawn 直接
        // os error 206
        let mut payload: Vec<u8> =
            Vec::with_capacity(untracked.iter().map(|entry| entry.len() + 1).sum());
        for entry in &untracked {
            payload.extend_from_slice(entry.as_bytes());
            payload.push(0);
        }
        git_stdin(
            root,
            &["add", "-N", "--pathspec-from-file=-", "--pathspec-file-nul"],
            &payload,
        )?;
    }
    // 与 change_edit_set 同坐标系：`--relative` 让补丁的 a/ b/ 路径以 workspace
    // 根为基准（workspace 为仓库子目录时补丁才与 `tests[].root` 相对清单对得上，
    // cargo-mutants `--in-diff` 切片与贴补丁都在 workspace 根）
    git(root, &["diff", base, "--relative"])
}

/// base 入参前置校验（空白 base 显式 Err——`git diff ""` 的歧义语境不可辨，
/// 显式拒绝优于 git 半途报错；含换行 / 超长等非法 rev 交 git 失败显式 Err）。
fn validate_base(base: &str) -> Result<(), String> {
    if base.trim().is_empty() {
        return Err("变更文件清单取数失败：base 为空（期望 rev 形态如 \"HEAD\"）".to_owned());
    }
    Ok(())
}
