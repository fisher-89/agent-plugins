//! 更新命令轨道（check / download / install 三命令）：前端 `use-updater` 的
//! 唯一数据面。迁出 JS 插件 `check` / `downloadAndInstall` 的动机只有一条：
//! Windows 上插件在拉起安装器后直接 `std::process::exit(0)`，不经
//! `RunEvent::Exit`；命令面在 check 构建 updater 时经
//! `UpdaterBuilder::on_before_exit` 注入关库钩子，安装器接管进程前 redb 已完成
//! quick-repair commit。
//!
//! 三段式会话：`update_check` 把 `Update`（携带钩子上下文）存入托管状态，
//! `update_download` 下载并验签后存 bytes，`update_install` 在阻塞池调
//! `Update::install`。三命令互斥（busy 闸），锁 MUTEX 只在 clone 出入的短临界区
//! 持有，MUST NOT 跨 await。
//!
//! Windows：install 钩子执行后插件 `ShellExecuteW` 并 `process::exit(0)`，命令
//! 永不 resolve（与旧 JS 路径一致）；mac / linux：插件不触发钩子，install 返回
//! Ok，保持「用户手动重启」现状。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

#[cfg(test)]
#[path = "mod_test.rs"]
mod mod_test;

const LOCK_ERROR: &str = "更新会话状态锁不可恢复";
const BUSY_ERROR: &str = "更新操作进行中，请稍后重试";
const NO_UPDATE_ERROR: &str = "尚未检查到可用更新，请先检查更新";
const NO_BYTES_ERROR: &str = "更新包尚未下载，请先下载更新";

/// 更新会话（`setup_hook` 中 `Arc` 托管）：check 产出的 `Update`、download 产出
/// 的安装包与三命令互斥闸。`hook_ran` 记录安装器拉起前的关库钩子是否已执行，
/// 仅供 install 失败文案判定（库一旦关闭即不可重开）。
pub struct UpdateSession {
    inner: Mutex<SessionInner>,
    busy: AtomicBool,
    hook_ran: Arc<AtomicBool>,
}

#[derive(Default)]
struct SessionInner {
    /// check 产出的 Update（携带 `on_before_exit` 上下文，install 沿用）
    pending: Option<Update>,
    /// download 产出的安装包（插件的 `download` 已验签）
    bytes: Option<Vec<u8>>,
}

impl Default for UpdateSession {
    fn default() -> Self {
        Self {
            inner: Mutex::new(SessionInner::default()),
            busy: AtomicBool::new(false),
            hook_ran: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl UpdateSession {
    /// 三命令互斥：占闸失败即显式拒绝；guard Drop 复位（早退不卡闸）。
    fn try_begin(self: &Arc<Self>) -> Result<BusyGuard, String> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(BUSY_ERROR.to_owned());
        }
        Ok(BusyGuard(Arc::clone(self)))
    }

    /// 新一轮检查前清空整段会话（旧 Update / 旧 bytes / 钩子痕迹一并作废）。
    fn clear(&self) -> Result<(), String> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.pending = None;
        inner.bytes = None;
        drop(inner);
        self.hook_ran.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn store_pending(&self, update: Update) -> Result<(), String> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        inner.pending = Some(update);
        inner.bytes = None;
        Ok(())
    }

    /// 下载起点：取走 pending 的 clone 并作废旧 bytes（重下即重验）。
    fn begin_download(&self) -> Result<Update, String> {
        let mut inner = self.inner.lock().map_err(lock_error)?;
        let update = inner
            .pending
            .clone()
            .ok_or_else(|| NO_UPDATE_ERROR.to_owned())?;
        inner.bytes = None;
        Ok(update)
    }

    fn store_bytes(&self, bytes: Vec<u8>) -> Result<(), String> {
        self.inner.lock().map_err(lock_error)?.bytes = Some(bytes);
        Ok(())
    }

    /// 安装入参（clone 而非取走：安装失败可复用已验签的 bytes 重试）。
    fn install_payload(&self) -> Result<(Update, Vec<u8>), String> {
        let inner = self.inner.lock().map_err(lock_error)?;
        let update = inner
            .pending
            .clone()
            .ok_or_else(|| NO_UPDATE_ERROR.to_owned())?;
        let bytes = inner
            .bytes
            .clone()
            .ok_or_else(|| NO_BYTES_ERROR.to_owned())?;
        Ok((update, bytes))
    }

    fn hook_ran(&self) -> bool {
        self.hook_ran.load(Ordering::SeqCst)
    }
}

fn lock_error<T>(_: T) -> String {
    LOCK_ERROR.to_owned()
}

/// busy 闸的 RAII guard（持 `Arc<UpdateSession>`：命令在 await 前已取到所有权）。
struct BusyGuard(Arc<UpdateSession>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

/// 版本 brief（前端线面；body 为 release notes 原文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub body: Option<String>,
}

impl From<&Update> for UpdateInfo {
    fn from(update: &Update) -> Self {
        Self {
            version: update.version.clone(),
            body: update.body.clone(),
        }
    }
}

/// 下载进度线面（tag `event`；`Finished` 在 `download` 返回并验签通过后才发）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateDownloadEvent {
    Started { content_length: Option<u64> },
    Progress { chunk_length: u64 },
    Finished,
}

/// 检查更新：构建带关库钩子的 updater → 拉取远端版本。无更新返回 `None`，
/// 有新版本则把 `Update` 留在会话里供 download / install 使用。
#[tauri::command]
#[specta::specta]
pub async fn update_check(
    app: AppHandle,
    session: State<'_, Arc<UpdateSession>>,
) -> Result<Option<UpdateInfo>, String> {
    update_check_with(app, Arc::clone(session.inner())).await
}

/// [`update_check`] 的泛型测试缝（生产注入 Wry 句柄、测试可注入 MockRuntime）。
pub(crate) async fn update_check_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    session: Arc<UpdateSession>,
) -> Result<Option<UpdateInfo>, String> {
    let _busy = session.try_begin()?;
    session.clear()?;
    let update = updater_with_hook(&app, &session)?
        .check()
        .await
        .map_err(|error| format!("检查更新失败: {error}"))?;
    match update {
        Some(update) => {
            let info = UpdateInfo::from(&update);
            session.store_pending(update)?;
            Ok(Some(info))
        }
        None => Ok(None),
    }
}

/// 下载更新：进度经 `Channel` 逐块出线；`Finished` 只在 `download` 成功返回
/// （= 验签通过）后发送——插件自身的 `on_finish` 早于验签，不能据此进安装态。
#[tauri::command]
#[specta::specta]
pub async fn update_download(
    session: State<'_, Arc<UpdateSession>>,
    on_event: Channel<UpdateDownloadEvent>,
) -> Result<(), String> {
    update_download_with(Arc::clone(session.inner()), on_event).await
}

/// [`update_download`] 的泛型测试缝。
pub(crate) async fn update_download_with(
    session: Arc<UpdateSession>,
    on_event: Channel<UpdateDownloadEvent>,
) -> Result<(), String> {
    let _busy = session.try_begin()?;
    let update = session.begin_download()?;
    let mut started = false;
    let bytes = update
        .download(
            |chunk_length, content_length| {
                if !started {
                    started = true;
                    let _ = on_event.send(UpdateDownloadEvent::Started { content_length });
                }
                let _ = on_event.send(UpdateDownloadEvent::Progress {
                    chunk_length: chunk_length as u64,
                });
            },
            || {},
        )
        .await
        .map_err(|error| format!("下载更新失败: {error}"))?;
    let _ = on_event.send(UpdateDownloadEvent::Finished);
    session.store_bytes(bytes)?;
    Ok(())
}

/// 安装更新：落阻塞池（验签是 CPU 工作；Windows 上进程就在本任务内退出）。
/// install 失败若发生在关库钩子之后，补一句「库已关闭需重启」的显式提示。
#[tauri::command]
#[specta::specta]
pub async fn update_install(session: State<'_, Arc<UpdateSession>>) -> Result<(), String> {
    update_install_offloaded(Arc::clone(session.inner())).await
}

/// [`update_install`] 的阻塞池包装（首 poll 必为 Pending）。
pub(crate) async fn update_install_offloaded(session: Arc<UpdateSession>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || update_install_with(session))
        .await
        .map_err(|error| format!("安装任务失败: {error}"))?
}

/// [`update_install`] 的同步测试缝。
pub(crate) fn update_install_with(session: Arc<UpdateSession>) -> Result<(), String> {
    let _busy = session.try_begin()?;
    let (update, bytes) = session.install_payload()?;
    update.install(&bytes).map_err(|error| {
        let mut message = format!("安装更新失败: {error}");
        if session.hook_ran() {
            message.push_str("；数据库已在安装器拉起前关闭，请重启应用后重试");
        }
        message
    })
}

/// 构建带关库钩子的 updater：插件默认的 `on_before_exit` 只是
/// `cleanup_before_exit`，此处整体替换，故钩子内必须显式补调。
fn updater_with_hook<R: tauri::Runtime>(
    app: &AppHandle<R>,
    session: &Arc<UpdateSession>,
) -> Result<tauri_plugin_updater::Updater, String> {
    let hook_ran = Arc::clone(&session.hook_ran);
    let handle = app.clone();
    app.updater_builder()
        .on_before_exit(move || run_before_install_exit(&hook_ran, &handle))
        .build()
        .map_err(|error| format!("构建更新器失败: {error}"))
}

/// 安装器拉起前的关库钩子（Windows 插件在 `ShellExecuteW` 之前同步调用）：
/// 先 `shutdown_stores`（有界 3s，让 redb 落 quick-repair commit），后
/// `cleanup_before_exit`（其后不得再调 Tauri API，插件随即退出进程）。
fn run_before_install_exit<R: tauri::Runtime>(hook_ran: &AtomicBool, app: &AppHandle<R>) {
    hook_ran.store(true, Ordering::SeqCst);
    crate::shutdown::shutdown_stores(app);
    app.cleanup_before_exit();
}
