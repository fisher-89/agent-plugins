// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Edit 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use crate::dto::api_gen::ElementKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 写面错误：失败的判据（封闭枚举）+ 当前事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditError {
    /// 失败的是哪条判据
    pub kind: EditErrorKind,
    /// 当前事实 + 下一步
    pub facts: String,
}

/// 写面判据（封闭二十值：前置组十八 + 自证组二）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum EditErrorKind {
    /// 模型结构诊断非空（写坏模型 = 读出错）
    ModelHasDiagnostics,
    /// 目标元素不在案
    ElementNotFound,
    /// 元素声明不是表形态
    ElementNotTable,
    /// 新建元素的父元素未声明（祖先须显式声明）
    ParentMissing,
    /// 关系端点元素未声明
    RelationEndpointMissing,
    /// 新建元素缺 `kind`
    ElementKindMissing,
    /// 元素已在案（给 `kind` 即新建意图，与在案冲突）
    ElementAlreadyExists,
    /// 新建元素的 FQN 形态非法（含空白 / 引号 / 方括号 / `#` / 换行，或不过 `is_fqn`：`/`、`\`、空段）
    FqnInvalid,
    /// 模型文件读取失败
    SourceReadFailed,
    /// 模型源不可解析
    SourceParseFailed,
    /// 模型源缺少 `element` 表
    ElementTableMissing,
    /// 目标文件已变（`expect` 乐观锁不匹配）
    ExpectMismatch,
    /// 元素仍有已声明子元素，拒绝删除
    DeleteHasChildren,
    /// 元素仍被入边引用，拒绝删除
    DeleteHasRelations,
    /// 目标关系不在案
    RelationNotFound,
    /// 同一 `(from, to)` 多处声明（模型面跨文件 / 文件面同源，fail-closed）
    RelationDuplicated,
    /// 内联删边项带了字段（删除动作与字段赋值互斥）
    RelationDeleteHasFields,
    /// 同一批 `relations` 重复声明同一目标（先 upsert 后 delete 取决于数组序）
    RelationDuplicateInBatch,
    /// 渲染后重解析出诊断（自证失败，零文本产出）
    RenderSelfCheck,
    /// 回读值与规格不一致（零文本产出）
    ReadBackMismatch,
}

/// 一条写面 warning：判据词 + 档位词 + 判据句与下一步。 `kind` / `severity` 存既有单点的 `as_str()` 返回值——字面量持有者仍是那两个枚举， 档位规则归 [`crate::drift::report::severity`]，写面 MUST NOT 新增第三份词表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditWarning {
    /// 判据词（`ArchiDriftKind` / `ArchiApiFindingKind` 的线格式词）
    pub kind: String,
    /// 档位词（`warn` / `error`）
    pub severity: String,
    /// 判据句 + 事实 + 下一步（不重复 `kind` 字面量）
    pub message: String,
}

/// 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 乐观锁（落点由 FQN 自动派生，无 `file` / `create` 参数）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementSpec {
    /// 目标元素完整限定名
    pub fqn: String,
    /// **新建意图**（新建必填）：在案元素给了即 `ElementAlreadyExists`
    pub kind: Option<ElementKind>,
    /// 协议地址指针：`Some(None)` 删键（回退由 `entry` 派生）；`Some(Some(v))` 写值（`"none"` ∨ repo 相对源文件路径）；`None` 不动
    pub api: Option<Option<String>>,
    /// 实现入口指针：`Some(None)` 删键
    pub entry: Option<String>,
    /// 覆盖路径：`Some(空集合)` 删键
    pub path: Option<Vec<String>>,
    /// 入口文档指针：`Some(None)` 删键
    pub doc: Option<String>,
    /// 一行摘要：`Some(None)` 删键
    pub summary: Option<String>,
    /// 自由元数据（内联表写出）：`Some(空集合)` 删键
    pub metadata: Option<BTreeMap<String, String>>,
    /// 内联出边（省略 / 空数组 = 出边不动；批量四条见模块 doc）
    pub relations: Vec<RelationSpec>,
    /// 目标文件**当前**内容哈希（`None` = 不校验）
    pub expect: Option<String>,
}

/// 待落盘产物（绝对路径 + 全文 + 写后内容哈希）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelWrite {
    /// 目标模型文件（绝对路径）
    pub file: String,
    /// 待落盘全文（自证与回读的对象逐字等于它）
    pub content: String,
    /// 写后内容哈希（与 [`crate::drift::file_hash`] 同口径，可直接作下一次 `expect`）
    pub hash: String,
}

/// 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RelationSpec {
    /// 目标元素 FQN
    pub to: String,
    /// 关系说明：`None` 不动、`Some(None)` 删键
    pub desc: Option<String>,
    /// 关系的 apis：`None` 不动、`Some(空集合)` 删键
    pub apis: Option<Vec<String>>,
    /// 关系的 types：`None` 不动、`Some(空集合)` 删键
    pub types: Option<Vec<String>>,
    /// 本条边的动作（缺省 `Upsert`）
    pub action: WriteAction,
}

/// 内联出边四态计数（四者之和恒等于入参 `relations` 长度）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RelationTally {
    /// 新建
    pub created: u64,
    /// 改值
    pub updated: u64,
    /// 删除
    pub deleted: u64,
    /// 值已相同（幂等）
    pub unchanged: u64,
}

/// 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum WriteAction {
    /// 建或改（缺省）
    Upsert,
    /// 删
    Delete,
}

/// 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteCounts {
    /// 元素条数
    pub elements: u64,
    /// 关系条数
    pub relations: u64,
}

/// 计划层产物：目标文件 + 删除标志 + 待落盘三元组（写回时 `Some`、删除时 `None`）+ 反馈面（`warnings` 恒在场，空数组 = 无异常）。写面回执 MUST NOT 再出现搬迁报告字段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteOutcome {
    /// 目标模型文件（写与删共用；实现面为绝对路径）
    pub file: std::path::PathBuf,
    /// 本次是否真删文件（`true` = 该元素 toml 已删、出边随文件同生共死；空目录不删）
    pub removed: bool,
    /// 待落盘产物（绝对路径 + 全文 + 写后哈希；写回时 `Some`，删除时 `None`——没有待写文本 / 没有写后哈希，响应 `hash = null`）
    pub write: Option<ModelWrite>,
    /// 已落盘、未阻断的事实（六条判据的子集；关系写面恒空）
    pub warnings: Vec<EditWarning>,
    /// 实际变化的参数面字段名（空 = 幂等）
    pub changed: Vec<String>,
    /// 本次是否新建（幂等凭据）
    pub created: bool,
    /// 内联出边四态计数
    pub relations: RelationTally,
    /// 写后本文件计数（重解析结果）
    pub counts: WriteCounts,
    /// 全模型计数（前值 ± 本次增量）
    pub model: WriteCounts,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
