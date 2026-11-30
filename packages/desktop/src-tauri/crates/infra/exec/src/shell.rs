use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// shell 底座探测产物（执行命令的组装形态）。
pub enum ShellBase {
    /// git-bash 可执行文件全路径（`bash -c`）
    GitBash(PathBuf),
    /// Windows 内置兜底（`powershell -NoProfile -NonInteractive -Command`）
    PowerShell,
    /// unix 底座（`sh -c`）
    #[cfg(not(windows))]
    Sh,
}

/// shell 底座解析：Windows 探测 git-bash（unix 语法成功率最高），未命中退
/// PowerShell 兜底（`-NoProfile`，不加载 profile）；unix `sh -c`。
pub fn resolve_shell() -> ShellBase {
    #[cfg(windows)]
    {
        match std::env::var_os("PATH") {
            Some(path_var) => probe_windows_shell(&path_var),
            None => ShellBase::PowerShell,
        }
    }
    #[cfg(not(windows))]
    {
        ShellBase::Sh
    }
}

/// Windows shell 底座纯探测：扫 `path_var` 的 PATH 条目，命中
/// `Git\bin\bash.exe` / `Git\usr\bin\bash.exe` 形态即返 `GitBash`（System32
/// 的 WSL bash 同名不在 Git 形态段内，天然排除）；未命中退 `PowerShell`。
/// 纯函数（fabricated PATH 可测，无进程 spawn）。
#[cfg(windows)]
pub fn probe_windows_shell(path_var: &OsStr) -> ShellBase {
    for dir in std::env::split_paths(path_var) {
        for candidate in git_bash_candidates(&dir) {
            if candidate.is_file() {
                return ShellBase::GitBash(candidate);
            }
        }
    }
    ShellBase::PowerShell
}

/// 当前壳基座的追加可执行搜索目录（Windows GitBash：其安装内 `bin` /
/// `usr/bin` / `mingw64/bin`——这些目录在壳内可达但通常不在进程 PATH）。
/// 供「程序可达性前置检查」复用壳的解析模型；其余底座为空。
pub fn shell_search_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        match resolve_shell() {
            ShellBase::GitBash(bash) => git_bash_search_dirs(&bash),
            ShellBase::PowerShell => Vec::new(),
        }
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// GitBash 安装内搜索目录：`<git>\bin\bash.exe` / `<git>\usr\bin\bash.exe`
/// 两形态均归一到 Git 根后的兄弟目录集。
#[cfg(windows)]
fn git_bash_search_dirs(bash: &Path) -> Vec<PathBuf> {
    let Some(parent) = bash.parent() else {
        return Vec::new();
    };
    let parent_is_usr_bin = parent.file_name().and_then(|name| name.to_str()) == Some("bin")
        && parent
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            == Some("usr");
    let git_root = if parent_is_usr_bin {
        parent.parent().and_then(Path::parent)
    } else {
        parent.parent()
    };
    let Some(git_root) = git_root else {
        return Vec::new();
    };
    vec![
        parent.to_path_buf(),
        git_root.join("usr").join("bin"),
        git_root.join("mingw64").join("bin"),
        git_root.join("bin"),
        git_root.join("cmd"),
    ]
}

/// 单个 PATH 条目的 git-bash 候选
#[cfg(windows)]
fn git_bash_candidates(dir: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let segment = dir.to_string_lossy().replace('/', "\\").to_lowercase();
    if segment.ends_with("\\git\\bin") || segment.ends_with("\\git\\usr\\bin") {
        candidates.push(dir.join("bash.exe"));
    }
    // `Git\cmd` 条目 → bash 落在兄弟 `bin` / `usr\bin`；`Git` 根条目 → 落在
    // 子 `bin` / `usr\bin`。两者统一为「Git 根目录」再拼子段。
    let git_root = if segment.ends_with("\\git\\cmd") {
        dir.parent().map(Path::to_path_buf)
    } else if segment.ends_with("\\git") {
        Some(dir.to_path_buf())
    } else {
        None
    };
    if let Some(root) = git_root {
        candidates.push(root.join("bin\\bash.exe"));
        candidates.push(root.join("usr\\bin\\bash.exe"));
    }
    candidates.push(dir.join("Git\\bin\\bash.exe"));
    candidates.push(dir.join("Git\\usr\\bin\\bash.exe"));
    candidates
}
