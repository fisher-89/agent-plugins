//! 协议域（Protocol）：决策 / 评估 / 提示词的文本与校验单一出处——纯函数、零 IO、
//! 零运行时状态。工具协议（ask / finish）与转录提取（transcript）是同级的独立
//! 子元素，不在此列。

pub mod decision;
pub mod prompt;
pub mod verdict;

#[cfg(test)]
mod decision_test;
#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod prompt_test;
#[cfg(test)]
mod verdict_test;
