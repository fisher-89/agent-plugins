// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Finish 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/finish.rs 写 `#[path = "finish.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 收口载荷（`SystemNotice{finish_step}.payload` 的线形态）：外部 tag，线值为 `{"evaluator": {...}}` / `{"decision": {...}}`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FinishPayload {
    /// evaluator 步：逐项 checklist（verdict 由 checklist 推导）
    Evaluator,
    /// 决策步：两动作封闭集之一
    Decision,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// `finish_step` 工具描述（按收口档位两形态，均 <500 字）：evaluator 形态给 checklist / report 参数契约，decision 形态给两动作封闭集参数契约。
    fn description(spec: serde_json::Value) -> String;

    /// `finish_step` 工具参数 JSON schema（按收口档位两形态）：evaluator 形态的 `items[].id.enum` 由本轮 prompt 文本现场解析派生——校验的 ID 集与模型眼前那份 prompt 的 ID 集天然自一致。
    fn parameters(spec: serde_json::Value, prompt: &str) -> serde_json::Value;

    /// `finish_step` 参数校验（两形态）：evaluator 形态走评估清单校验（`validate_checklist`），decision 形态走决策动作校验（`validate_decision`）；合格即返 `FinishPayload`，失败返自足错误串（工具体当场回灌）。
    fn validate(spec: serde_json::Value, args: serde_json::Value, prompt: &str) -> serde_json::Value;
}

impl Ops for () {
    fn description(spec: serde_json::Value) -> String {
        super::finish::description(spec)
    }

    fn parameters(spec: serde_json::Value, prompt: &str) -> serde_json::Value {
        super::finish::parameters(spec, prompt)
    }

    fn validate(spec: serde_json::Value, args: serde_json::Value, prompt: &str) -> serde_json::Value {
        super::finish::validate(spec, args, prompt)
    }
}
