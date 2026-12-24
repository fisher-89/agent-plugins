//! 架构漂移门禁执行面（crate 裸名 `archi-runtime`）：只做「取输入 → 调
//! [`archi::drift::check`] 判定 → 落 `reports/archi` 报告 → 派生 outcome」，并与报告
//! 落盘并列承载**协议写盘单点**（[`api_artifacts::write_artifacts`]，两条 IPC 与
//! agent `format` 工具同源）。两处写盘都只是 dumb IO，零判定。
//!
//! **零第二套判定**：归属匹配、定级分支与 `status` 推导全部在 `crates/core/archi`
//! （判定单源）；本层零 `owner_of` / 零 `ArchiDriftKind` 分支。
//!
//! 边界：零 Tauri / 零 spawn（无 `std::process` / `tokio::process` / shell）/ 零
//! vcs（无变更集概念：判定恒全仓）/ 零 store / 零 config / 零 workflow。

#![cfg_attr(test, allow(non_snake_case))]

// 协议文件落**实现入口同级**（本文件同目录的 `lib.i.rs`）：手写真相，只声明不实现。
// `#[path]` 的值是**字面量**，入口同级落点 ⇒ 该值**恒为文件名**（零 `../`）。
#[path = "lib.i.rs"]
mod api_gen;
pub use api_gen::*;

mod report;
mod runner;

pub mod api_artifacts;

#[cfg(test)]
mod api_artifacts_test;

#[cfg(test)]
mod lib_test;

#[cfg(test)]
mod report_test;

#[cfg(test)]
mod runner_test;
