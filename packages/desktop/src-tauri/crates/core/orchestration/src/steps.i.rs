// >>> archi-protocol-header
// 协议（手写真相，只声明不实现）：Backend.Core.Orchestration.Steps 的公共面。公共面判据：`pub trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部；async 声明写 `-> impl Future<Output = T> + Send`。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs 写 `#[path = "steps.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 见证：`impl Ops for ()` 转发到 `super::…`（签名不符由编译器报 E0053 / E0308）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 进程内工具步骤
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalToolSteps;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 归档分支名单点：`branch = change/<name>`（name 恒自记录供给）。
    fn change_branch(name: &str) -> String;

    /// rebase 半程检出：`worktree_snapshot` 的 `rebase_head` 在场即上一次归档失败留下的 rebase 中间态 → Err 挡回重跑；探测自身失败亦 Err（fail-closed）。前置：调用方须先确认 worktree 目录在场。
    fn check_rebase_halfway(vcs: ArchiveVcsPort, worktree: &str) -> Option<String>;

    /// 归档失败文案按字符上限截断（超限即截至上限，尾部以 `…` 留痕）。
    fn clip_reason(message: &str) -> String;
}

impl Ops for () {
    fn change_branch(name: &str) -> String {
        super::steps::change_branch(name)
    }

    fn check_rebase_halfway(vcs: ArchiveVcsPort, worktree: &str) -> Option<String> {
        super::steps::check_rebase_halfway(vcs, worktree)
    }

    fn clip_reason(message: &str) -> String {
        super::steps::clip_reason(message)
    }
}
