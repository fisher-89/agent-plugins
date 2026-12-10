// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: fn(&str) -> bool = super::layout::is_archi_rel_path;
const _: fn() -> String = super::layout::archi_rel_dir;
const _: fn() -> String = super::layout::archi_models_rel_dir;
const _: fn() -> String = super::layout::archi_graph_rel_dir;
const _: fn() -> String = super::layout::archi_graph_model_rel_dir;
const _: fn(&str) -> String = super::identity::workspace_identity_segment;
const _: fn(&str) -> bool = super::prune::is_pruned_dir_name;
const _: fn(&str) -> bool = super::windows_name::is_reserved_path;
const _: fn() -> bool = super::CancelFlag::is_set;
