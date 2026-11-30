//! Node 版本文件锚定（fnm 委托）：执行根或最近祖先存在 `.node-version` /
//! `.nvmrc`，且 PATH 上可达 `fnm` 时，把命令包成
//! `fnm exec --using=<版本文件> -- <原 program> <args…>`；任一缺失零变化。
//!
//! 版本文件解析与版本匹配（UTF-16 BOM / major / alias / lts）SHALL 委托 fnm，
//! 桌面端不自行实现；不加载任何 shell profile，不产生 fnm multishell
//! （`fnm exec` 只做 PATH 前缀注入）。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::SystemCommand;

/// 版本文件名（与 fnm 的本地策略同序：`.node-version` 优先于 `.nvmrc`）。
const VERSION_FILES: [&str; 2] = [".node-version", ".nvmrc"];

/// 执行根或最近祖先的 Node 版本文件（向上回溯至文件系统根；不存在 `None`）。
fn node_version_file(root: &Path) -> Option<PathBuf> {
    let start = std::path::absolute(root).ok()?;
    let mut current: Option<&Path> = Some(start.as_path());
    while let Some(dir) = current {
        for name in VERSION_FILES {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        current = dir.parent();
    }
    None
}

/// PATH 上可执行的 fnm（Windows 认 `fnm.exe`，其余认 `fnm`）。
fn fnm_program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "fnm.exe" } else { "fnm" };
    std::env::var_os("PATH").and_then(|entries| {
        std::env::split_paths(&entries)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

/// 版本文件与 fnm 双命中时包装（否则原样返回）。
pub(crate) fn wrap(command: SystemCommand, root: &Path) -> SystemCommand {
    let Some(version_file) = node_version_file(root) else {
        return command;
    };
    let Some(fnm) = fnm_program() else {
        return command;
    };
    wrap_with(command, fnm, version_file)
}

/// 纯组装：`fnm exec --using=<文件> -- <原 argv…>`。版本文件用绝对路径——祖先
/// 回溯命中的文件可能不在子进程 cwd 下。
fn wrap_with(command: SystemCommand, fnm: PathBuf, version_file: PathBuf) -> SystemCommand {
    let SystemCommand {
        program,
        args,
        envs,
    } = command;
    let mut wrapped = Vec::with_capacity(args.len() + 4);
    wrapped.push(OsString::from("exec"));
    let mut using = OsString::from("--using=");
    using.push(version_file.as_os_str());
    wrapped.push(using);
    wrapped.push(OsString::from("--"));
    wrapped.push(program);
    wrapped.extend(args);
    SystemCommand {
        program: fnm.into_os_string(),
        args: wrapped,
        envs,
    }
}

#[cfg(test)]
#[path = "node_version_test.rs"]
mod node_version_test;
