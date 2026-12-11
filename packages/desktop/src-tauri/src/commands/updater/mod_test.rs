//! `commands::updater` 测试：三命令的闸/会话守卫、安装器拉起前的关库钩子与
//! 线面形态。网络与真实安装器不可单测（Windows 上 install 会 `process::exit`），
//! 故不触发 `Update::install` 成功路径。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::json;
use tauri::Manager;

use store::{StoreError, WorkspaceStores};

use super::{
    run_before_install_exit, update_install_offloaded, update_install_with, UpdateDownloadEvent,
    UpdateInfo, UpdateSession, BUSY_ERROR, NO_UPDATE_ERROR,
};

/// 以 MockRuntime 建测用 app 并托管两级库（数据根 / workspace 根均 tempdir）。
fn app_with_stores() -> (
    tauri::App<tauri::test::MockRuntime>,
    tempfile::TempDir,
    tempfile::TempDir,
) {
    let data_dir = tempfile::Builder::new()
        .prefix("updater-test-data-")
        .tempdir()
        .expect("创建数据根临时目录失败");
    let ws_root = tempfile::Builder::new()
        .prefix("updater-test-root-")
        .tempdir()
        .expect("创建 workspace 根临时目录失败");
    let stores = WorkspaceStores::open(data_dir.path()).expect("打开测试全局库失败");
    let app = tauri::test::mock_app();
    app.manage(stores);
    (app, data_dir, ws_root)
}

#[test]
fn busy闸互斥且guard释放后重开() {
    let session = Arc::new(UpdateSession::default());
    let guard = session.try_begin().expect("首次占闸应成功");
    let rejected = session.try_begin().err().expect("并发占闸应拒绝");
    assert_eq!(rejected, BUSY_ERROR);
    drop(guard);
    assert!(session.try_begin().is_ok(), "guard 释放后应可重新占闸");
}

#[test]
fn 未检查时会话显式拒绝下载与安装() {
    let session = Arc::new(UpdateSession::default());
    assert_eq!(
        session.begin_download().err().expect("无 pending 应拒绝"),
        NO_UPDATE_ERROR
    );
    assert_eq!(
        session.install_payload().err().expect("无 pending 应拒绝"),
        NO_UPDATE_ERROR
    );
}

#[test]
fn busy占用时安装命令前置拒绝() {
    let session = Arc::new(UpdateSession::default());
    let guard = session.try_begin().expect("占闸应成功");
    let error = update_install_with(Arc::clone(&session)).expect_err("busy 应拒绝");
    assert_eq!(error, BUSY_ERROR);
    drop(guard);
}

#[test]
fn 安装命令首poll为Pending() {
    let session = Arc::new(UpdateSession::default());
    crate::commands::assert_offloaded(update_install_offloaded(Arc::clone(&session)));
}

/// 关库钩子：全局库与已缓存 workspace 库均关闭、for_root 拒绝新开、痕迹置位。
#[test]
fn 安装前钩子关闭两级库并置位hook_ran() {
    let (app, _data_dir, ws_root) = app_with_stores();
    let root = ws_root.path().to_string_lossy().into_owned();
    let workspace = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("预开 workspace 库失败");
    let hook_ran = AtomicBool::new(false);

    run_before_install_exit(&hook_ran, app.handle());

    assert!(hook_ran.load(Ordering::SeqCst), "钩子应留下执行痕迹");
    assert!(
        matches!(
            app.state::<WorkspaceStores>().global().list_workspaces(),
            Err(StoreError::Closed)
        ),
        "全局库应已关闭"
    );
    assert!(
        matches!(workspace.list_change_records(), Err(StoreError::Closed)),
        "已缓存 workspace 库应已关闭（外部 Arc 持有不阻止关库）"
    );
    assert!(
        matches!(
            app.state::<WorkspaceStores>().for_root(&root),
            Err(StoreError::Closed)
        ),
        "关库后 for_root 不应再开新库"
    );
}

#[test]
fn 线面_更新信息与下载事件camelCase() {
    let info = UpdateInfo {
        version: "0.7.69".to_owned(),
        body: None,
    };
    assert_eq!(
        serde_json::to_value(&info).expect("序列化 UpdateInfo 失败"),
        json!({ "version": "0.7.69", "body": null })
    );
    assert_eq!(
        serde_json::to_value(UpdateDownloadEvent::Started {
            content_length: Some(128)
        })
        .expect("序列化 Started 失败"),
        json!({ "event": "started", "contentLength": 128 })
    );
    assert_eq!(
        serde_json::to_value(UpdateDownloadEvent::Progress { chunk_length: 7 })
            .expect("序列化 Progress 失败"),
        json!({ "event": "progress", "chunkLength": 7 })
    );
    assert_eq!(
        serde_json::to_value(UpdateDownloadEvent::Finished).expect("序列化 Finished 失败"),
        json!({ "event": "finished" })
    );
}

/// 钩子顺序是硬约束：先关库，后 cleanup（其后不得再调 Tauri API）。
#[test]
fn 关库调用先于cleanup() {
    let source = include_str!("mod.rs");
    let shutdown = source
        .find("crate::shutdown::shutdown_stores(app);")
        .expect("钩子应调用 shutdown_stores");
    let cleanup = source
        .find("app.cleanup_before_exit();")
        .expect("钩子应调用 cleanup_before_exit");
    assert!(shutdown < cleanup, "关库必须先于 Tauri 清理");
}

/// 登记面反向锚：三命令与模块声明在 `all_commands!` 清单面在册。
#[test]
fn 更新命令在册() {
    let source = include_str!("../mod.rs");
    for name in ["update_check", "update_download", "update_install"] {
        assert!(
            source.contains(&format!("commands::updater::{name}")),
            "命令 {name} 应登记在 all_commands!"
        );
    }
    assert!(source.contains("pub mod updater;"), "模块声明应在册");
}
