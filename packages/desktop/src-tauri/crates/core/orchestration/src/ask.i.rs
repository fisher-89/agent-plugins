// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Ask 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/ask.rs 写 `#[path = "ask.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// ask 参数校验产物。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskQuestion {
    /// 本问标识：应答 map 的键（`^[A-Za-z][A-Za-z0-9_-]{0,63}$`）
    pub name: String,
    /// 要问用户的问题（单问；多问经多次调用）
    pub question: String,
    /// 候选选项（非空；用户也可自由作答）
    pub options: Vec<String>,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// ask 工具描述（<300 字：何时问 / 单问一次 / name 契约 / 非空选项 / 应答形状与阻塞）。静态措辞，零入参零动态段。
    fn description() -> String;

    /// ask 工具参数 JSON schema（静态：无 prompt 依赖，故零参）：name（模式与 `validate` 共用同一字面量）/ question / options（至少一项）。
    fn parameters() -> serde_json::Value;

    /// ask 参数校验：形状 → name 模式 → question 非空 → options 非空；合格即返 `AskQuestion`，失败返自足错误串（工具体当场回灌，同一 turn 内可纠）。
    fn validate(args: serde_json::Value) -> serde_json::Value;
}

impl Ops for () {
    fn description() -> String {
        super::ask::description()
    }

    fn parameters() -> serde_json::Value {
        super::ask::parameters()
    }

    fn validate(args: serde_json::Value) -> serde_json::Value {
        super::ask::validate(args)
    }
}
