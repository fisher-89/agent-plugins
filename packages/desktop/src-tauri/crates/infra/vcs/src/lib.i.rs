// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// git 工作面进程执行器（无状态，组合根按需构造）：实现 `WorktreePort`——落位 / HEAD 在案判据 / 仓库探测 / 分支维护 / worktree 建域与两段式回收 / 安装命令执行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessWorktree;

/// git 归档工作面进程执行器（组合根按需构造）：实现 `ArchiveVcsPort`——脏探测 / worktree 全域提交 / 分支已合入判定 / rebase 重放与续走、abort / 主仓快进 / worktree 快照 / 圈定提交 / 改动集与补丁 / worktree 回收 / 基线恢复。`node_root` 为组合根注入的 Node 版本锚（change 执行根；未注入按各 git 步自身锚回溯）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessArchiveVcs;

impl ProcessWorktree {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type Placement = fn(&str) -> Result<serde_json::Value, String>;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: Placement = super::placement;
const _: fn() -> super::ProcessWorktree = super::ProcessWorktree::new;
