// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.Watch 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/watch/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod _api;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::_api::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// 失效信号：仅「目标文件被修改」事实，无任何内容字节（serde camelCase）。信号通道不是数据通道——消费侧收到信号后自行防抖并显式取数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileWatchSignal {
    /// 被修改目标的订阅路径（订阅时原样回传，供消费侧区分订阅）。
    pub path: String,
}

/// 订阅失败面两分：`Notify` = notify 初始化或挂载失败（携带底层 notify 错误）；`ParentUnavailable` = 目标父目录缺失（携带缺失父目录路径）——本次订阅不可能生效，不预建目录、不递归挂祖先、不重试。目标**文件**缺失不算失败（父目录在时事件在目标出现后生效）。
#[derive(Debug)]
pub enum WatchError {
    /// notify 初始化或挂载失败。
    Notify(notify::Error),
    /// 目标父目录缺失：本次订阅不可能生效（不预建目录、不递归挂祖先、不重试）。
    ParentUnavailable(PathBuf),
}

/// 订阅句柄：持 notify 监听器与信号发送端——句柄存活即信号流通；drop 即停流退订（OS 监听释放 + 通道发送端关闭）。字段为内部状态（`pub(crate)`）：构造在实现侧、外部不可触及。
pub struct Watcher {
    /// notify 监听器（drop 即解除 OS 监听；存活价值即持有的释放语义，无读取方）。
    #[allow(dead_code)]
    pub(crate) inner: notify::RecommendedWatcher,
    /// 信号 Sender 存根：保住通道发送端不因回调闭包独占而提前关闭。
    pub(crate) _sender: Sender<FileWatchSignal>,
    /// 退订闸门（与回调闭包共享）：drop 时同步置位，回调投递前检查——notify 的
    /// `Action::Stop` 异步送达，封住 drop 返回后到监听真正解除之间的在途事件。
    pub(crate) gate: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// 本元素的公共操作面（只声明不实现）。
#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 订阅单个文件的修改信号：事件经 `sender` 逐条投递，接收端消失时发送静默失败，退订由 [`Watcher`] drop 承载。目标文件缺失不报错（父目录存在时事件在目标出现后生效）；父目录亦缺失返回 `Err(WatchError::ParentUnavailable)`——MUST NOT 返回一个永不产信号的 `Ok` 订阅。同一路径重复订阅各自独立，幂等由壳层按 canonical path 键承载。
    fn subscribe(path: PathBuf, sender: Sender<FileWatchSignal>) -> Result<Watcher, WatchError> {
        super::subscribe(path, sender)
    }
}

impl Ops for () {}
