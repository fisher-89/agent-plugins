#![cfg_attr(test, allow(non_snake_case))]

pub mod ask;
pub mod control;
pub mod finish;
pub mod port;
pub mod protocol;
pub mod run;
pub mod state;
pub mod steps;
pub mod transcript;

// 两个工具协议的同名函数（`description` / `parameters` / `validate`）在 crate 根面
// 以 `ask_*` / `finish_*` 别名并列导出（同名消歧）；子模块面各自保留原名。
pub use ask::description as ask_description;
pub use ask::parameters as ask_parameters;
pub use ask::validate as ask_validate;
pub use finish::description as finish_description;
pub use finish::parameters as finish_parameters;
pub use finish::validate as finish_validate;

#[cfg(test)]
mod ask_test;
#[cfg(test)]
mod finish_test;
#[cfg(test)]
mod port_test;
#[cfg(test)]
mod state_test;
#[cfg(test)]
mod steps_test;
#[cfg(test)]
mod transcript_test;
