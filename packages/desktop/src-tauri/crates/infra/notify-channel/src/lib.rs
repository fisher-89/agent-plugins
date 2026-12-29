//! WPS 协作（WPS 365 应用机器人）外部 IM 通知渠道：通知旁路的第二个真实渠道实现。
//!
//! # 三条不变量（写在 crate doc 而不靠调用方自觉）
//!
//! 1. **旁路**：投递同步、无返回、无错误外抛；队列容量 64，满则丢弃并留一行
//!    `eprintln!`；失败不外抛、不重发通知、不为自身失败再发通知。
//! 2. **不递归**：通知 MUST NOT 为自己的失败再发一条通知。
//! 3. **只投一次**：core 只保证投递一次；重试 / 退避 / 排队归本 crate 内部，单
//!    worker FIFO、跨 sink 不保证顺序。
//!
//! # 边界
//!
//! 零 Tauri / 零子进程 / 零配置：spawn 由壳侧做（crate 本体不认异步运行时宿主），
//! 不建子进程（无 `wps365-cli`），不读配置键（渠道配置落全局库、凭证为构建期内置
//! 常量）。渠道配置归 `store`、通知词表与投递缝归 `notification`；本 crate 只实现
//! 投递缝与外部 HTTP 调用。
//!
//! # 契约面
//!
//! 导出名与签名只写在入口同级协议文件 `lib.i.rs`（本文件逐名再导出，不用 glob）。

#![cfg_attr(test, allow(non_snake_case))]

mod api;
mod credentials;
mod protocol;
mod reqwest_transport;
mod sink;
mod transport;
mod worker;

pub use api::{
    poll_device_authorization, request_device_code, send_test_message, DeviceCode, ReceiverInfo,
};
pub use credentials::{builtin_credentials, Credentials};
pub use protocol::ChannelError;
pub use reqwest_transport::ReqwestTransport;
pub use sink::{channel_sink, ChannelSink};
pub use transport::{HttpRequest, HttpResponse, HttpTransport, TransportError};
pub use worker::run_worker;

#[cfg(test)]
mod api_test;
#[cfg(test)]
mod credentials_test;
#[cfg(test)]
mod lib_test;
#[cfg(test)]
mod protocol_test;
#[cfg(test)]
mod sink_test;
#[cfg(test)]
mod static_guard_test;
#[cfg(test)]
mod worker_test;
