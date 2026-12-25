// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Run 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/run/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// [`RunHistoryPort`] 的 store 适配器（组合根装配）：写面校验与落库全归 `workflow::write` 单点（run_start / run_finish），本适配器零业务逻辑。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreRunHistory;

/// db 快照源：绑定 workspace 根与 store 缝（组合根装配）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreSnapshot {
    /// 绑定的 workspace 根
    pub root: String,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 相位循环主入口：起点第一写（running 行，失败 fail-fast 收口）→ 计划步循环（emit 节点 + 边经 control 累积、Notice 广播）→ 终态出口单点第二写（节点整包 + 边整包 → 运行史组装 → best-effort 落包）→ 终态收口。返回值与广播终态同值；四个执行缝与快照 / 运行史 / 注册表 / 控制柄由组合根注入。
    fn walk_run(worker: WorkerAgentPort, tools: ToolStepPort, vcs: ArchiveVcsPort, snapshot: WorkflowSnapshotPort, history: RunHistoryPort, control: ChangeFlowControl, guard: RunGuard, request: RunRequest, notifier: Option<RunNotifier>) -> ChangeRunStatus;

    /// 铸造一次运行的串链标识（`run-<毫秒时戳>`）：每发起一次取一个，运行史的节点行与边行按它归组。它只用于串链与展示，不是身份锚——一切寻址恒用 change id；同一毫秒内的两次发起会得到同一串，故任何消费方 MUST NOT 假设它全局唯一，也不得用它去查别的 change。
    fn new_run_id() -> String;
}

impl Ops for () {
    fn walk_run(worker: WorkerAgentPort, tools: ToolStepPort, vcs: ArchiveVcsPort, snapshot: WorkflowSnapshotPort, history: RunHistoryPort, control: ChangeFlowControl, guard: RunGuard, request: RunRequest, notifier: Option<RunNotifier>) -> ChangeRunStatus {
        super::walker::walk_run(worker, tools, vcs, snapshot, history, control, guard, request, notifier)
    }

    fn new_run_id() -> String {
        super::walker::new_run_id()
    }
}
