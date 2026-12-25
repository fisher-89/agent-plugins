// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Transcript 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/transcript.rs 写 `#[path = "transcript.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 密封转录 → 末条 assistant 消息的文本块拼接（trim 后为空即不取）：收口判定读「agent 最后说了什么」的一条路径，调用方 MUST NOT 自己扫事件。
    fn final_assistant_text(transcript: &[serde_json::Value]) -> Option<String>;

    /// 密封转录 → 失败成因（人读一句话）：末条 `api_error` 记因通知的 `error` 载荷，兜底 `TurnDone.subtype`；只在失败收敛语境调用，成因缺席为 None（调用点回落通用文案）。
    fn failure_reason(transcript: &[serde_json::Value]) -> Option<String>;
}

impl Ops for () {
    fn final_assistant_text(transcript: &[serde_json::Value]) -> Option<String> {
        super::transcript::final_assistant_text(transcript)
    }

    fn failure_reason(transcript: &[serde_json::Value]) -> Option<String> {
        super::transcript::failure_reason(transcript)
    }
}
