// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type IsArchiRelPath = fn(&str) -> bool;
pub type ArchiRelDir = fn() -> String;
pub type ArchiModelsRelDir = fn() -> String;
pub type ArchiGraphRelDir = fn() -> String;
pub type ArchiGraphModelRelDir = fn() -> String;
pub type WorkspaceIdentitySegment = fn(&str) -> String;
pub type IsPrunedDirName = fn(&str) -> bool;
pub type IsReservedPath = fn(&str) -> bool;
pub type IsSet = fn() -> bool;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: IsArchiRelPath = super::layout::is_archi_rel_path;
const _: ArchiRelDir = super::layout::archi_rel_dir;
const _: ArchiModelsRelDir = super::layout::archi_models_rel_dir;
const _: ArchiGraphRelDir = super::layout::archi_graph_rel_dir;
const _: ArchiGraphModelRelDir = super::layout::archi_graph_model_rel_dir;
const _: WorkspaceIdentitySegment = super::identity::workspace_identity_segment;
const _: IsPrunedDirName = super::prune::is_pruned_dir_name;
const _: IsReservedPath = super::windows_name::is_reserved_path;
const _: IsSet = super::CancelFlag::is_set;
