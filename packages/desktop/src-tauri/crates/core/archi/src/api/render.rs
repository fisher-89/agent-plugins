//! 应生成物的渲染单点：元素表 → 装载接口定义 → 装配**两类**生成物（`.i.rs` / `.i.ts`；
//! 手写的 `.schema.json` / `.md` 不是生成物）。
//!
//! **纯读盘、零写盘、零 spawn**：两条 IPC（检查 / 生成）与 agent 工具
//! （`archi_contract` 的 `generate` 支）共用本函数，MUST NOT 出现第二份 `collect`。
//!
//! fail-closed 只有一个来源，且先于读盘：模型含任一结构诊断 ⇒ [`super::elements_of`]
//! 返回 `ApiError::Element`。归属无唯一答案的形态（同根 / 同入口）已由装载期停摆判据
//! （`entryOutsidePath` / `duplicatePath`）拦下，故本层**不再有第二道闸**——`graph.diagnostics`
//! 是它的唯一实现点。
//!
//! 三处**故意不进闸**：`bootstrap`（起草契约不需要生成物，起草不许被模型错误阻断）、
//! `api_ref` / `api_ref_of`（投影面不 `Err`）、`render_all`（纯函数：输入快照、输出应生成
//! 集）。闸因此 MUST NOT 下沉进 `elements_of`，也 MUST NOT 晚于 `load_contracts`
//! （读一遍 schema 才发现模型坏是白读）。

use std::path::Path;

use super::{elements_of, load_contracts, render_all, ApiError, GeneratedFile};

/// 观察根下的应生成集（各元素 `.i.rs` / `.i.ts`）。
pub fn workspace_render(root: &Path) -> Result<Vec<GeneratedFile>, ApiError> {
    let elements = elements_of(root)?;
    let snapshot = load_contracts(root, &elements)?;
    render_all(root, &snapshot)
}
