//! Node 版本文件锚定单测：版本文件回溯 / fnm exec 形状 / 缺失面零变化。

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::SystemCommand;

use super::{fnm_program, node_version_file, wrap, wrap_with};

fn tempdir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("exec-node-version-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败")
}

fn touch(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().expect("占位路径应有父目录")).expect("创建父目录失败");
    std::fs::write(path, content).expect("落占位文件失败");
}

#[test]
fn 版本文件向上回溯且node_version优先() {
    let dir = tempdir("walk");
    let root = dir.path().join("repo");
    let child = root.join("client").join("app");
    std::fs::create_dir_all(&child).expect("建子目录");
    touch(&root.join(".node-version"), "16");
    assert_eq!(
        node_version_file(&child).expect("祖先 .node-version 应命中"),
        root.join(".node-version"),
        "从执行根向上回溯命中最近祖先"
    );

    touch(&child.join(".nvmrc"), "18");
    assert_eq!(
        node_version_file(&child).expect("执行根 .nvmrc 应命中"),
        child.join(".nvmrc"),
        "执行根自身命中优先于祖先"
    );

    touch(&child.join(".node-version"), "20");
    assert_eq!(
        node_version_file(&child).expect("执行根 .node-version 应命中"),
        child.join(".node-version"),
        ".node-version 优先于同目录 .nvmrc"
    );
}

#[test]
fn 无版本文件返回none() {
    let dir = tempdir("none");
    let child = dir.path().join("app");
    std::fs::create_dir_all(&child).expect("建子目录");
    assert!(
        node_version_file(&child).is_none(),
        "根与祖先均无版本文件 → None（合成目录祖先面零命中）"
    );
}

#[test]
fn wrap_with组装fnm_exec形状且原argv原位() {
    let command = SystemCommand::bare("node").arg("--version");
    let wrapped = wrap_with(
        command,
        PathBuf::from("D:\\fnm\\fnm.exe"),
        PathBuf::from("D:\\app\\.node-version"),
    );
    let wrapped = wrapped.into_std();

    assert_eq!(
        wrapped.get_program(),
        OsStr::new("D:\\fnm\\fnm.exe"),
        "program 换为 fnm"
    );
    assert_eq!(
        wrapped.get_args().collect::<Vec<_>>(),
        [
            OsStr::new("exec"),
            OsStr::new("--using=D:\\app\\.node-version"),
            OsStr::new("--"),
            OsStr::new("node"),
            OsStr::new("--version"),
        ],
        "fnm exec 形状：exec / --using=<绝对文件> / -- / 原 argv 原位"
    );
}

#[test]
fn wrap无版本文件零变化() {
    let dir = tempdir("noop");
    let command = SystemCommand::bare("node").arg("--version");
    let wrapped = wrap(command, dir.path()).into_std();
    assert_eq!(wrapped.get_program(), OsStr::new("node"));
    assert_eq!(
        wrapped.get_args().collect::<Vec<_>>(),
        [OsStr::new("--version")]
    );
}

#[test]
fn wrap有版本文件时按fnm可达性包装或零变化() {
    let dir = tempdir("versioned");
    touch(&dir.path().join(".node-version"), "16");
    let wrapped = wrap(SystemCommand::bare("node").arg("--version"), dir.path()).into_std();

    if fnm_program().is_some() {
        let expected = dir.path().join(".node-version");
        let args: Vec<OsString> = wrapped.get_args().map(OsStr::to_os_string).collect();
        assert_eq!(args[0], OsStr::new("exec"));
        assert_eq!(
            args[1].as_os_str(),
            OsStr::new(&format!("--using={}", expected.display())),
            "版本文件绝对路径入线"
        );
        assert_eq!(args[2], OsStr::new("--"));
        assert_eq!(args[3], OsStr::new("node"));
        assert_eq!(args[4], OsStr::new("--version"));
    } else {
        assert_eq!(
            wrapped.get_program(),
            OsStr::new("node"),
            "fnm 缺席 → 零变化"
        );
    }
}
