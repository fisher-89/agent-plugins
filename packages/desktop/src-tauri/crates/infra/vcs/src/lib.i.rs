// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.VcsRuntime 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/vcs/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// git 工作面进程执行器（无状态，组合根按需构造）：实现 `WorktreePort`——落位 / HEAD 在案判据 / 仓库探测 / 分支维护 / worktree 建域与两段式回收 / 安装命令执行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessWorktree;

/// git 归档工作面进程执行器（组合根按需构造）：实现 `ArchiveVcsPort`——脏探测 / worktree 全域提交 / 分支已合入判定 / rebase 重放与续走、abort / 主仓快进 / worktree 快照 / 圈定提交 / 改动集与补丁 / worktree 回收 / 基线恢复。`node_root` 为组合根注入的 Node 版本锚（change 执行根；未注入按各 git 步自身锚回溯）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessArchiveVcs;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// worktree 落位 + 偏移派生单点：一次 `rev-parse --show-toplevel --show-prefix` 探测 → `root = <git 根父目录>/_worktrees/<仓库目录名>`（与 workspace 在仓库内的位置无关），`rel = workspace root 相对 git 根的偏移`（`""` = git 根）。非 git 仓 / 裸仓 / 空输出显式失败。
    fn placement(workspace_root: &str) -> Result<serde_json::Value, String>;
}

impl Ops for () {
    fn placement(workspace_root: &str) -> Result<serde_json::Value, String> {
        super::placement(workspace_root)
    }
}
