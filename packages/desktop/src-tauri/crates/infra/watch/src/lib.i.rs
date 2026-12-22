// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// 失效信号：仅「目标文件被修改」事实，无任何内容字节（serde camelCase）。信号通道不是数据通道——消费侧收到信号后自行防抖并显式取数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileWatchSignal {
    /// 被修改目标的订阅路径（订阅时原样回传，供消费侧区分订阅）。
    pub path: String,
}

/// 订阅失败面两分：`Notify` = notify 初始化或挂载失败（携带底层 notify 错误）；`ParentUnavailable` = 目标父目录缺失（携带缺失父目录路径）——本次订阅不可能生效，不预建目录、不递归挂祖先、不重试。目标**文件**缺失不算失败（父目录在时事件在目标出现后生效）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WatchError;

/// 订阅句柄：持 notify 监听器与信号发送端——句柄存活即信号流通；drop 即停流退订（OS 监听释放 + 通道发送端关闭）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Watcher;

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type Subscribe = fn(&str, serde_json::Value) -> Result<Watcher, WatchError>;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: Subscribe = super::subscribe;
