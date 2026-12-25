// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Model 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/model.rs 写 `#[path = "model.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 结构化诊断（`line == 0` 表示位置未知——serde 自定义错误无 span 时的表达）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// 诊断种类（封闭九值） —— 形状留白（`DiagnosticKind`）
    pub kind: serde_json::Value,
    /// 原文文案（parser 面零加工，含行 / 列 / 片段 / caret）
    pub message: String,
    /// 所在文件（repo 相对、`/` 分隔）
    pub file: String,
    /// 所在行（1 起始；0 = 位置未知）
    pub line: u32,
    /// 所在列（1 起始，按 char 计；未知即 `None`）
    pub column: Option<u32>,
}

/// 单个架构元素。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    /// 完整限定名（层级由 FQN 最长前缀推导）
    pub fqn: String,
    /// 元素种类
    pub kind: crate::dto::api_gen::ElementKind,
    /// 协议地址指针（**三态**，与 `entry` 同形）：`None` = 省略（由 `entry` 派生协议
    /// 默认地址）；`Some("none")` = 显式标记尚未定义 i 文件（零判据）；有值 = 单个 repo
    /// 相对 POSIX 源文件路径（显式协议地址）。
    ///
    /// **它不再兼任入口文档载体的开关**：文档（资产①）的落点恒为派生
    /// `<models>/<分层目录…>/<叶段>.md`，与 `api` 无关。协议正文 MUST NOT 进模型——签名 /
    /// 导出符号 / 接口定义写在**该元素协议地址的 `.i.*` 文件**里（包原生语言，手写真相）。
    pub api: Option<String>,
    /// 实现入口指针（**三态**）：`None` = 未声明（设计阶段）；`"none"` = 明说无入口 （合法终态）；有值 = 单个 repo 相对 POSIX 路径（与 `path` 同口径，`./` 前缀由 归一剥除、不参与身份）。 判据分工归 [`crate::api::paths`]：值面与存在判据是检查期 warn （`EntryProblem::Malformed` / `NotOnDisk`），落位（I4）与跨元素唯一（I8）是装载期 停摆（[`crate::graph::ModelGraph::diagnostics`]）。本字段只承载「入口在哪一扇门」， MUST NOT 承载协议正文。
    pub entry: Option<String>,
    /// 覆盖范围（原文，不归一）：这个元素持有 / 覆盖哪些代码，多值、目录型或文件型。 MUST NOT 参与入口推导（入口只由 `entry` 给出）；首条只经 [`crate::api::paths::main_root`] 作「根在哪」的取值（透传命名与 crate 名诊断）。 范围关系（包含 / 交叉 / 严格包含）归 [`crate::api::paths`] 的字符串原语。
    pub path: Vec<String>,
    /// 文档指针（**约定，非机械判据**）：单值、repo 相对 POSIX；约定只有 `api = none` 的元素会写（`declared` 元素的文档在派生落点）。 **零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它——写了不报、 指不到盘也不报（`apiUnexpected` 的形态② 已随字段惰性化删除）。保留它是为了外部 工作区写了 `doc` 不突然变成 `unknownField` 结构错；其值仅供 `archi_detail` 投影与 画布「入口文档」段呈现。
    pub doc: Option<String>,
    /// 一行摘要
    pub summary: Option<String>,
    /// 自由元数据表（字符串 → 字符串，未知键忽略）
    pub metadata: BTreeMap<String, String>,
    /// 声明所在文件（repo 相对、`/` 分隔；由聚合层回填）
    pub file: String,
    /// 声明所在行（1 起始；0 = 位置未知）
    pub line: u32,
}

/// 聚合后的完整模型（多文件合并，声明序保留）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// 元素（文件序 + 声明序）
    pub elements: Vec<Element>,
    /// 关系（文件序 + 声明序）
    pub relations: Vec<Relation>,
}

/// 单条关系（`from -> to`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    /// 起点元素 FQN
    pub from: String,
    /// 终点元素 FQN
    pub to: String,
    /// 关系说明
    pub description: Option<String>,
    /// 依赖 API 名清单（模型原文序；缺省空 = 不声明 API 粒度；去重 / 排序只在 判定侧的 `drift::api_buckets` 内做）
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（与 [`Self::apis`] 同纪律的**开放值集**：值域是任意代码 标识符，原文序、缺省空 = 不声明类型粒度；去重 / 排序只在判定侧做，本期无判定侧 读者）。 不进任何派生 `ALL` 常量、不进封闭词汇对拍、不进 drift 对账——「登记与呈现」是它 本期的全部射程。
    pub types: Vec<String>,
    /// 声明所在文件（repo 相对、`/` 分隔）
    pub file: String,
    /// 声明所在行（`from` 键行，1 起始；0 = 位置未知）
    pub line: u32,
    /// 声明源区间（占位：当前只消费行号，不消费列区间）
    pub span: Option<SourceSpan>,
}

/// 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParseOutcome {
    /// 聚合模型（有诊断时可能只含可解析部分）
    pub model: Model,
    /// 诊断清单（空即健康）
    pub diagnostics: Vec<Diagnostic>,
}

/// 源文本字节区间（进程内，不进线面、无 serde）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpan {
    /// 起始字节偏移
    pub start: u64,
    /// 结束字节偏移
    pub end: u64,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
