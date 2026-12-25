// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Scan 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）。 `from` 可以是任一 `path` 非空元素——归属不看 `path` 之外任何字段，定级在 [`crate::drift`] 侧按判据类别 × 元素事实处理。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct DependencyEdge {
    /// 引入方元素 FQN
    pub from: String,
    /// 被引入元素 FQN
    pub to: String,
    /// 命中文件（repo 相对 POSIX）
    pub file: String,
    /// 命中行（1 起始）
    pub line: u32,
    /// 原文 specifier
    pub specifier: String,
    /// 是否 type-only
    pub type_only: bool,
    /// 被引入的符号名（[`ImportFact::names`] 原样透传；空 = 取不到名字）
    pub names: Vec<String>,
    /// 名字中按消费侧形态判为类型依赖的子集（[`ImportFact::type_names`] 原样透传）
    pub type_names: Vec<String>,
    /// 名字不可枚举（[`ImportFact::name_blind`] 原样透传）
    pub name_blind: bool,
    /// 可见性重导出（[`ImportFact::reexport`] 原样透传）
    pub reexport: bool,
}

/// 编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；规则 原文表与 `GlobSet` 命中下标一一对齐（最小下标优先 = 默认规则优先，确定性）。 非 `Clone`：编译产物只构建一次（`scan` 入口单点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExcludeSet;

/// 两套解析器的共同产出形状（单条 import 事实）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ImportFact {
    /// import 声明原文 specifier（Rust 为规范化后的 use 路径；显式 crate 引用保留 前导 `::`）
    pub specifier: String,
    /// 声明起始行（1 起始）
    pub line: u32,
    /// 语句级 type-only 标注（`import type` / 全部 specifier 带 `type`；只标注， MUST NOT 因它豁免——逐名种类读 [`Self::type_names`]）
    pub type_only: bool,
    /// 被引入的符号名（去重 + 字典序；空 = 取不到名字——glob / `self` / default / namespace / `export *` 都不产名）
    pub names: Vec<String>,
    /// [`Self::names`] 中按**消费侧形态**判为类型依赖的子集（去重 + 字典序）： TS 读逐名 `type` 标记；Rust 是「未出现值引用」的名字。`names ∖ type_names` 即值依赖。
    pub type_names: Vec<String>,
    /// 名字不可枚举（Rust glob / TS namespace import / `export *`）：对账时按 「粒度不可判」处理——该元素对抑制 `declared ∖ used` 并产一条 `globImport`。
    pub name_blind: bool,
    /// 可见性重导出（Rust `pub use` / `pub(crate) use`；TS `export … from`）。Rust 重导出默认按值依赖归档（伴生类型名由 drift 侧按 `companion_map` 翻成类型）。
    pub reexport: bool,
}

/// 归属结果（封闭二值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum Owner {
    /// 唯一命中（最长前缀或入口派生路径恒等命中） 元素 FQN
    Element,
    /// 无元素认领
    None,
}

/// 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OwnerIndex;

/// Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨 ——语法错在门禁面转为失败结论，语义错仍归扫描硬失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RustError {
    /// 清单 TOML 语法错（含 EOF 截断）——文案带 repo 相对路径与解析器行列
    Syntax,
    /// 清单语义 / 读取失败（缺 `[package] name` / 无入口 / `members` 非法 / 非法 glob）
    Invalid,
}

/// Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RustResolver;

/// 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）。 `elements` 由调用方（[`crate::drift::check`]）经 `dto::graph_view` 单点取来后 传入——扫描面 MUST NOT 二次读模型、二次建图（图单点构建纪律）。 `files` 是**扫描范围白名单**（`None` = 全仓，判定面的唯一口径；`Some(list)` = 只扫 清单内的源文件，供 `relation` 的按需事实取样）。它不是第二个模式轴：不进报告、不参与 定级、不由版本控制派生。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanInput {
    /// 观察根（模型与源码同根）
    pub root: String,
    /// 扫描范围白名单（`None` = 全仓）
    pub files: Option<Vec<String>>,
    /// 架构域配置的 `exclude` 追加项（默认约定之外的追加，不替换）
    pub exclude: Vec<String>,
    /// 模型元素表（归属索引构建源）
    pub elements: Vec<crate::dto::api_gen::ArchiElement>,
    /// 取消标志（枚举与解析循环内轮询） —— 形状留白（`CancelFlag`）
    pub cancel: serde_json::Value,
}

/// 扫描产出（事实面）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanOutcome {
    /// 扫描面事实
    pub report: crate::drift::api_gen::ArchiScanReport,
    /// 跨元素依赖事实（已剔除同元素内边）
    pub edges: Vec<DependencyEdge>,
}

/// TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TsResolver;

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
