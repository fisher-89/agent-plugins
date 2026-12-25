//! 架构模型纯读域：解析 / 内存图 / 结构诊断 / 入口文档 / 检索 / 候选兜底 / 结构 diff /
//! 写回原语族（元素与关系的 upsert / delete）/ 三面共用投影 / 关系详情 / 架构漂移
//! 判定（scan + drift）。
//!
//! 消费面同源（进程内结构校验、agent 工具 `archi_*`、IPC 命令面、画布、架构漂移
//! 门禁），五条机械纪律：
//! 1. **单点构建**：`ModelGraph` 只在 [`graph`] 建一次（外部只经 [`dto`] 的
//!    投影入口消费），消费面 MUST NOT 各自再建图；
//! 2. **投影零改写**：投影只裁剪（1-hop / 字段子集），MUST NOT 重算、MUST NOT
//!    推导、MUST NOT 补默认值；
//! 3. **词汇全量对拍**：封闭词汇（元素种类 / 结构诊断 / 边标记 / 节点
//!    标记）只有一份定义（[`dto`]），三面覆盖同一词汇集；
//! 4. **判定单源**：架构漂移对账 / 定级 / 豁免 / `status` 推导只有一处实现
//!    （[`drift::check`]）——命令面与门禁面都调它，MUST NOT 各写一份；
//! 5. **协议面纯读**：模块协议面（[`api`] 全族）零写盘零 spawn——判定域只出应写物与
//!    两列对账（`unformatted` / `orphaned`）；写盘单点在
//!    `crates/infra/archi::api_artifacts`（两条 IPC 与 agent `format` 工具同源），判定域
//!    不得反向持写盘能力。写协议的 agent 工具只消费本 crate 的写盘端口类型
//!    （[`ArtifactWriter`]）——**端口是类型，不破本 crate 只读盘**。
//!
//! 边界：零 UI 框架 / 零库句柄 / 零子进程 / 零工作流与编排 crate 依赖 / 零工作区
//! 配置读取（工作区配置唯一出口纪律零变化）；本 crate 只读盘不写盘（唯一写动作
//! 在命令层）。

#![cfg_attr(test, allow(non_snake_case))]

// 协议文件落**实现入口同级**（本文件同目录的 `lib.i.rs`）：手写真相，只声明不实现。
// `#[path]` 的值是**字面量**（Rust 属性值不能由函数求值）；入口同级后该值**恒为文件名
// （零 `../`）**——等值性由 `paths_test` 断言「本行字面量 == `paths::api_rel(...)` 的
// 文件名」，MUST NOT 手写带目录段的形态。
// `allow(dead_code)`：协议含进程内类型的声明副本（真身在手写模块，名字被显式 `pub use`
// 遮住），它们在本 crate 没有构造点——声明面是接口真相，不是死代码。
#[path = "lib.i.rs"]
#[allow(dead_code)]
mod api_gen;
// 本 crate 各模块用 `crate::<类型名>` 取协议声明的类型（`lib.i.rs` 的 `pub struct/enum/type`
// 一族与 `impl Ops for () {}` 空见证行），本行是唯一的接线点。`clippy --fix` 会把未使用导入
// 当死代码删掉，而删除后接线静默失效，故显式 `allow`。
#[allow(unused_imports)]
pub use api_gen::*;

pub mod api;
pub mod diff;
pub mod drift;
pub mod dto;
pub mod edit;
pub mod graph;
pub mod model;
pub mod parse;
pub mod relation;
pub mod resolve;
pub mod scan;
pub mod search;
pub mod suggest;
pub mod trace;
pub mod tree;

pub use api::format::{
    artifact_check, format_source, plans, protocol_addresses, HeaderSlots, ProtocolAddress,
};
pub use api::naming::verify_protocol;
pub use api::paths::{api_path, api_rel, is_fqn};
pub use api::{
    api_ref, api_ref_of, check as api_check, findings, load_contracts, meta, ApiCheckInput,
    ApiError, ApiMeta, ApiSnapshot, ArtifactWriter, GeneratedFile,
};
// 跨 crate 单点出口：工具 crate 的唯一调用面（AC-32 的判据锚这一行形态）。
pub use api::display;
pub use drift::config::{load_config, CheckConfig, IgnoreRule};
pub use drift::fact::{element_has_code, has_import_facts, ElementFacts};
pub use drift::report::{
    api_fix_scope, drift_fix_scope, drift_severity, severity, ApiFindingSeverity, ArchiApiFinding,
    ArchiApiFindingKind, ArchiCheckStatus, ArchiDriftEntry, ArchiDriftKind, ArchiDriftReport,
};
pub use drift::{check, file_hash, file_hash_of, CheckError, CheckInput};
pub use dto::{
    graph_diagnostics_error, ArchiApiCheck, ArchiApiMeta, ArchiApiWriteOutcome, ArchiChangeSummary,
    ArchiFileEntry, ArchiFileTree, ArchiGraph, ArchiModuleDetail, ArchiModulePage,
    ArchiSearchResult, DiagnosticKind, EdgeMark, ElementKind, FileEntryKind, FileTreeMark,
    NodeMark, SearchScope,
};
pub use edit::{
    apply_element_delete, apply_element_spec, apply_relation_delete, apply_relation_upsert,
    delete_warnings, plan_element_delete, plan_element_upsert, plan_relation_delete,
    plan_relation_upsert, upsert_warnings, DeleteSet, EditError, EditErrorKind, EditWarning,
    ElementSpec, ModelWrite, RelationSpec, RelationTally, Reorder, WriteAction, WriteCounts,
    WriteOutcome, REORDER_BLOCKS_CAP,
};
pub use model::{Diagnostic, Element, Model, Relation};
// 六个契约内 op 的跨 crate 单点出口（`resolve` / `edge_facts` / 四个 `trace_*`）；
// 它们的响应类型经上面的 `api_gen` glob 出线，MUST NOT 逐个 `pub use` 手写名。
pub use relation::edge_facts;
pub use resolve::resolve;
pub use scan::{is_generated_file_name, scan, ScanInput, ScanOutcome};
pub use trace::{trace_edge, trace_expand, trace_path, trace_subtree};
pub use tree::file_tree;
// 子元素协议面的一跳再导出（拆分后各面协议落在实现入口同级；crate 根保持拆分前的
// 名字全集——原 `pub use api_gen::*` 摊平的那批名字逐声明显式再导出）。
pub use model::api_gen::{ParseOutcome, SourceSpan};
pub use parse::api_gen::{SourceParser, TomlParser};
pub use graph::api_gen::{
    ModelGraph, Neighborhood, RollupEdge, RollupGroup, SubtreeRollup, SubtreeSlice,
};
pub use dto::api_gen::{
    ArchiApiRef, ArchiAssetSet, ArchiDependedBy, ArchiDependsOn, ArchiDiagnostic,
    ArchiDiagnosticKind, ArchiDocAsset, ArchiElement, ArchiElementBrief, ArchiInterfaceAsset,
    ArchiModuleRollup, ArchiModuleSlice, ArchiReexportAlias, ArchiRelation, ArchiResolvedEntry,
    ArchiRollupEdge, ArchiRollupGroup, ArchiTopologyAsset, EntryAbsence,
};
pub use diff::api_gen::ModelDiff;
pub use search::api_gen::SearchOutcome;
pub use resolve::api_gen::{
    RegionEntry, RegionPartial, ResolveAsset, ResolveAssetFile, ResolveAssetFiles, ResolveAssets,
    ResolveCoverage, ResolveElement, ResolveEntry, ResolveGaps, ResolveInput, ResolveMatch,
    ResolveModel, ResolveNeighbor, ResolveNeighbors, ResolveRegion, ResolveReport,
};
pub use trace::api_gen::{
    EdgeReport, EdgeRequest, ExpandReport, ExpandRequest, FrontierNode, PathReport, PathRequest,
    SubtreeCounts, SubtreeEdges, SubtreeReport, SubtreeRequest, TopologyEdge, TraceCounts,
    TraceDirection, TraceNode, TraceOccurrence,
};
pub use relation::api_gen::{PairDeclared, PairFacts};
pub use scan::api_gen::{
    DependencyEdge, ExcludeSet, ImportFact, Owner, OwnerIndex, RustError, RustResolver, TsResolver,
};
pub use drift::api_gen::{
    ArchiDriftModel, ArchiDriftOccurrence, ArchiDriftSuppressedEntry, ArchiExcludedFile,
    ArchiMatchedElement, ArchiScanReport, ArchiUnresolvedFile, ConfigError, FixScope, Report,
};
pub use api::api_gen::{
    Ancestor, ApiParam, ApiSymbol, ApiSymbolKind, ApiType, EntryForm, EntryProblem, EntryState,
    ExportKind, ExportSurface, GeneratedKind, ImportBinding, Language, ModuleRef, NamedExport,
    Position, ProtocolImport, ProtocolReexport, ProtocolSet, StarExport, SymbolFace, TypeDecl,
    Visibility,
};

#[cfg(test)]
mod diff_test;
#[cfg(test)]
mod dto_test;
#[cfg(test)]
mod graph_test;
#[cfg(test)]
mod lib_test;
#[cfg(test)]
mod model_test;
#[cfg(test)]
mod relation_test;
#[cfg(test)]
mod resolve_test;
#[cfg(test)]
mod search_test;
#[cfg(test)]
mod suggest_test;
#[cfg(test)]
mod trace_test;
#[cfg(test)]
mod tree_test;

