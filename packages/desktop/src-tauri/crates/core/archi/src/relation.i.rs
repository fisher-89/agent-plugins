// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Relation 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/relation.rs 写 `#[path = "relation.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小。与边事实查询同一份对账，MUST NOT 另算一份。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PairFacts {
    /// 模型声明；未声明为 `null`。
    pub declared: Option<PairDeclared>,
    /// 代码实际用到的名字（并集，去重）。
    pub used: Vec<String>,
    /// 用了但没声明的名字（严格种类桶的并集）。
    pub used_not_declared: Vec<String>,
    /// 声明了但没用到的名字（严格种类桶的并集）。
    pub declared_not_used: Vec<String>,
    /// 元素对里存在名字不可枚举的 import（glob / namespace / `export *`）：为真时 `declaredNotUsed` 不可判——判定面对该元素对抑制 `declared ∖ used` 并产 `globImport`。
    pub name_blind: bool,
    /// 命中点。
    pub occurrences: Vec<crate::trace::api_gen::TraceOccurrence>,
    /// 本次取样面大小（起点元素拥有的源文件数）。
    pub scanned_files: i64,
}

/// 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PairDeclared {
    /// 关系说明；模型未写为 `null`。
    pub description: Option<String>,
    /// 依赖 API 名清单（模型原文序）。
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（模型原文序）。
    pub types: Vec<String>,
    /// 声明所在文件（repo 相对）。
    pub model_file: String,
    /// 声明所在行（`from` 键行，1 起始）。
    pub model_line: i64,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 元素对的边事实：模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小。未声明的元素对同样是有效查询对象——「代码有依赖、模型未声明」正是要靠它看出来的；起点元素不存在才拒绝。两桶与命中点的判定是本元素唯一一份，调用方 MUST NOT 另算。
    fn edge_facts(root: &str, r#from: &str, to: &str) -> Result<PairFacts, String> {
        super::edge_facts(root, r#from, to)
    }
}

impl Ops for () {}
