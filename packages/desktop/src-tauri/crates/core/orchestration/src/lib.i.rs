// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// ask 工具描述（<300 字：何时问 / 单问一次 / name 契约 / 非空选项 / 应答形状与阻塞）。静态措辞，零入参零动态段。
    fn ask_description() -> String;

    /// ask 工具参数 JSON schema（静态：无 prompt 依赖，故零参）：name（模式与 `validate` 共用同一字面量）/ question / options（至少一项）。
    fn ask_parameters() -> serde_json::Value;

    /// ask 参数校验：形状 → name 模式 → question 非空 → options 非空；合格即返 `AskQuestion`，失败返自足错误串（工具体当场回灌，同一 turn 内可纠）。
    fn ask_validate(args: serde_json::Value) -> serde_json::Value;

    /// `finish_step` 工具描述（按收口档位两形态，均 <500 字）：evaluator 形态给 checklist / report 参数契约，decision 形态给两动作封闭集参数契约。
    fn finish_description(spec: serde_json::Value) -> String;

    /// `finish_step` 工具参数 JSON schema（按收口档位两形态）：evaluator 形态的 `items[].id.enum` 由本轮 prompt 文本现场解析派生——校验的 ID 集与模型眼前那份 prompt 的 ID 集天然自一致。
    fn finish_parameters(spec: serde_json::Value, prompt: &str) -> serde_json::Value;

    /// `finish_step` 参数校验（两形态）：evaluator 形态走评估清单校验（`validate_checklist`），decision 形态走决策动作校验（`validate_decision`）；合格即返 `FinishPayload`，失败返自足错误串（工具体当场回灌）。
    fn finish_validate(spec: serde_json::Value, args: serde_json::Value, prompt: &str) -> serde_json::Value;
}

impl Ops for () {
    fn ask_description() -> String {
        super::ask_description()
    }

    fn ask_parameters() -> serde_json::Value {
        super::ask_parameters()
    }

    fn ask_validate(args: serde_json::Value) -> serde_json::Value {
        super::ask_validate(args)
    }

    fn finish_description(spec: serde_json::Value) -> String {
        super::finish_description(spec)
    }

    fn finish_parameters(spec: serde_json::Value, prompt: &str) -> serde_json::Value {
        super::finish_parameters(spec, prompt)
    }

    fn finish_validate(spec: serde_json::Value, args: serde_json::Value, prompt: &str) -> serde_json::Value {
        super::finish_validate(spec, args, prompt)
    }
}
