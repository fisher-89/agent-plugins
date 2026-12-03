//! 应生成物的渲染单点：元素表 → 装载接口定义 → 装配**三类**生成物（`INDEX.toml` / `.i.rs` /
//! `.i.ts`；手写的 `.schema.json` / `.md` 不是生成物）。
//!
//! **纯读盘、零写盘、零 spawn**：两条 IPC（检查 / 生成）与 agent 工具
//! （`archi_generate`）共用本函数，MUST NOT 出现第二份 `collect`。
//!
//! fail-closed 有两个来源，都在 [`super::elements_of`] 之后、`load_contracts` 之前成形：
//! ① 模型含任一结构诊断 ⇒ `ApiError::Element`；② 两个元素声明同一条归一 `path`
//! （[`paths::duplicate_root`]）⇒ 同样 `ApiError::Element`——坏模型不会被固化成入库生成物
//! （与 [`super::bootstrap`] 同口径）。② 的后果比 ① 更隐蔽：同根 + 同约定入口 ⇒ 入口候选
//! 集相同 ⇒ 双方互相判 `EntryState::Invalid(Duplicated)` ⇒ `render_all` 对双方都跳过 ⇒
//! **双双零生成物**（契约面看着在、编译期看不到任何导出），故必须在渲染批入口拦下。
//!
//! 三处**故意不进闸**：`bootstrap`（起草契约不需要生成物，起草不许被模型错误阻断）、
//! `api_ref` / `api_ref_of`（投影面不 `Err`）、`render_all`（纯函数：输入快照、输出应生成
//! 集）。闸因此 MUST NOT 下沉进 `elements_of`，也 MUST NOT 晚于 `load_contracts`
//! （读一遍 schema 才发现模型坏是白读）。

use std::path::Path;

use super::paths::{self, RootConflict};
use super::{elements_of, load_contracts, render_all, ApiError, GeneratedFile};

/// 观察根下的应生成集（各元素 `.i.rs` / `.i.ts` → `INDEX.toml` 末位）。
pub fn workspace_render(root: &Path) -> Result<Vec<GeneratedFile>, ApiError> {
    let elements = elements_of(root)?;
    let conflicts = paths::duplicate_root(
        elements
            .iter()
            .map(|element| (element.fqn.as_str(), element.path.as_slice())),
    );
    if !conflicts.is_empty() {
        return Err(ApiError::Element(root_conflict_message(&conflicts)));
    }
    let snapshot = load_contracts(root, &elements)?;
    render_all(root, &snapshot)
}

/// 根冲突的失败文案（三行可读、**不截断**——重复根罕见，且判据已保证「同元素多 `path`」
/// 不误报，故无需有界化）。
fn root_conflict_message(conflicts: &[RootConflict]) -> String {
    let mut text = format!("元素根重复（共 {} 处）：", conflicts.len());
    for conflict in conflicts {
        text.push_str(&format!(
            "\n- `{}` 由 {} 同时声明",
            conflict.path,
            conflict.fqns.join(" / ")
        ));
    }
    text.push_str(
        "\n两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；\
         改模型，不要改实现",
    );
    text
}
