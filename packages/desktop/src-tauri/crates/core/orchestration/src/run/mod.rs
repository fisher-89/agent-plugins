//! 运行主线（Run）：相位循环与归档链（walker）、运行史组装（run_history）、
//! 重挂快照适配（snapshot）。

pub mod run_history;
pub mod snapshot;
pub mod walker;

#[cfg(test)]
mod run_history_test;
#[cfg(test)]
mod snapshot_test;
#[cfg(test)]
mod walker_test;
