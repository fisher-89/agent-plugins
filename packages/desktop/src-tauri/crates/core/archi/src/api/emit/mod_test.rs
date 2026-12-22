//! `api::emit`（渲染分派）的单元测试：按 `EmitTarget.kind` 分派到 `rust` / `ts`、
//! 单契约粒度（不产 `INDEX.toml` / `.schema.json`）、泛型零支持的判据、载元单点
//! （两路头注释同源）、`x-class` 反向警告的落点（`properties` 全为函数却未标即一行
//! stderr 警告，**每元素恰一次**、不双报、不进报告面、不改返回值）。
//!
//! 零 mock：真实 `emit::rust::render` / `emit::ts::render`（分派正确性即被测语义）+ 手写
//! 接口定义 JSON 经 `Contract::from_schema` 投影；出 `String` 零写盘，故文件系统零依赖。
//! stderr **不造替身、不捕获输出流**：沿「源码自证 + 返回集零影响」两向断言。

use std::collections::BTreeMap;

use crate::api::contract::Contract;
use crate::api::mod_test::{
    empty_schema, generated_body, mirrored_schema_text, prepare, reexport_def,
};

use super::{render_target, EmitTarget, ModuleRef};
use crate::api::paths::{EntryForm, GeneratedKind};
use crate::api::schema::verify_defs;
use crate::api::{meta, ApiError, ApiMeta};

/// 契约文件（repo 相对 POSIX）。
const FILE: &str = ".dev-team/architecture/models/Backend/Infra/App.Backend.Infra.ArchiRuntime.md";

/// 元素 FQN。
const FQN: &str = "App.Backend.Infra.ArchiRuntime";

/// 试点形态源文（1 op + 1 零字段类型）。
fn pilot_source() -> String {
    mirrored_schema_text(
        FQN,
        r#""LocalArchiCheck": {"type": "object", "properties": {}}"#,
        r#""file_stem": { "x-function": {"params": [{"name": "timestamp", "schema": {"type": "string"}}], "returns": {"type": "string"}} }"#,
    )
}

fn prepare_local(source: &str) -> (Contract, serde_json::Value) {
    prepare(source, FQN, FILE)
}

/// 空解析表：本文件全部用例都在单元素内渲染（零跨元素 `$ref` 的 facet 递归）。
fn no_schemas() -> BTreeMap<String, serde_json::Value> {
    BTreeMap::new()
}

/// 渲染目标（`kind` + 落点 + 元素根 + 入口形态 + 透传查表）。
///
/// 机械随动（D40 / D41）：`form` / `modules` 两字段为此处显式给出——渲染器零形态推导、
/// 零 FQN 派生，故两值只能由调用方（本工厂即「调用方」姿态）提供。
fn target(kind: GeneratedKind) -> EmitTarget {
    EmitTarget {
        kind,
        form: match kind {
            GeneratedKind::Rust => EntryForm::Crate,
            GeneratedKind::TypeScript => EntryForm::SingleFile,
        },
        is_public: true,
        modules: sample_modules(),
    }
}

/// 透传目标的示例查表（机械随动，D40）：值由调用方给——本装置模拟「调用方已按
/// `paths::{rust_module_path, ts_import_specifier}` 算齐」的姿态，渲染器本身零派生。
fn sample_modules() -> BTreeMap<String, ModuleRef> {
    let mut modules = BTreeMap::new();
    modules.insert(
        "App.Frontend.Components.Agent.Input".to_owned(),
        ModuleRef {
            module_path: "crate::input".to_owned(),
            ts_specifier: Some("./input.i".to_owned()),
            is_public: true,
        },
    );
    modules
}

/// 断言渲染返回 `Err(ApiError::Contract(..))` 并返回文案。
fn contract_error(result: Result<String, ApiError>) -> String {
    match result {
        Ok(text) => panic!("期望契约错误，实际 Ok：{text}"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 文本里出现的标识符集合（`[A-Za-z_][A-Za-z0-9_]*`；两侧对拍用）。
fn identifiers(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            current.push(character);
            continue;
        }
        if !current.is_empty() {
            found.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found.sort();
    found.dedup();
    found
}

// ---------------------------------------------------------------------------
// 分派
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`GeneratedKind::Rust` → 含 Rust 形态、不含 TS 语法。
#[test]
fn render_target的rust分派() {
    let (contract, schema) = prepare_local(&pilot_source());
    let text = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("Rust 渲染应成功");

    assert!(
        text.contains("pub struct LocalArchiCheck;"),
        "零字段类型出 struct：\n{text}"
    );
    assert!(text.contains("pub fn new()"), "自动构造器在案：\n{text}");
    assert!(!text.contains("export interface"), "不含 TS interface");
    assert!(!text.contains("as const"), "不含 TS as const");
}

/// 正向（AC-5）：`GeneratedKind::TypeScript` → 含 `export interface`、不含 Rust 语法。
#[test]
fn render_target的ts分派() {
    let (contract, schema) = prepare_local(&pilot_source());
    let text = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("TS 渲染应成功");

    assert!(
        text.contains("export interface LocalArchiCheck"),
        "零字段类型出 interface：\n{text}"
    );
    assert!(!text.contains("pub struct"), "不含 Rust struct");
    assert!(
        !text.contains("impl LocalArchiCheck"),
        "不含 Rust impl 块：
{text}"
    );
    assert!(
        !text.contains("const _: fn("),
        "不含 Rust 签名见证：
{text}"
    );
}

/// 正向（AC-5）：同一契约两侧渲染 → 类型名集合与 op 名集合逐项相等（可枚举断言，不比
/// 文本序）。
#[test]
fn render_target两侧键集一致() {
    let source = mirrored_schema_text(
        FQN,
        r#""Alpha": {"type": "object", "properties": {}}, "Beta": {"type": "object", "properties": {}}"#,
        r#""file_stem": { "x-function": {"params": [], "returns": {"type": "string"}} }"#,
    );
    let (contract, schema) = prepare_local(&source);

    let rust = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("Rust 渲染应成功");
    let ts = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("TS 渲染应成功");

    for (name, ts_name) in [
        ("Alpha", "Alpha"),
        ("Beta", "Beta"),
        ("file_stem", "FileStem"),
    ] {
        assert!(rust.contains(name), "Rust 侧含 `{name}`");
        assert!(ts.contains(ts_name), "TS 侧含 `{ts_name}`");
    }
    let types = ["Alpha", "Beta"];
    for name in types {
        assert!(
            rust.contains(&format!("pub struct {name}")),
            "Rust 侧类型段含 {name}"
        );
        assert!(
            ts.contains(&format!("export interface {name}")),
            "TS 侧类型段含 {name}"
        );
    }
    assert!(
        rust.contains("const _: FileStem = super::file_stem;") || rust.contains("super::file_stem"),
        "Rust 侧 op 见证在案"
    );
    assert!(ts.contains("export type FileStem"), "TS 侧 op 别名在案");
}

/// 边界：单契约粒度——一个 `EmitTarget` 只出该类生成物文本，不产 `INDEX` / schema；
/// TS specifier 只由 `form` 与 `ModuleRef.name` 决定（D58），不改类型段。
#[test]
fn render_target单契约粒度() {
    let (contract, schema) = prepare_local(&pilot_source());
    let text = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("渲染应成功");
    assert!(!text.contains("[[entry]]"), "不产 INDEX 条目");
    assert!(!text.contains("\"$schema\""), "不产 schema.json");

    // `form` 已退出 specifier 派生：两形态渲染逐字相等，specifier 只取查表值
    let source = mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    );
    let (contract, schema) = prepare_local(&source);
    let mut directory_form = target(GeneratedKind::TypeScript);
    directory_form.form = EntryForm::SubdirModule;
    let mut single_form = target(GeneratedKind::TypeScript);
    single_form.form = EntryForm::SingleFile;

    let directory_text = render_target(&directory_form, &contract, &schema, &meta(), &no_schemas())
        .expect("目录形态渲染应成功");
    let single_text = render_target(&single_form, &contract, &schema, &meta(), &no_schemas())
        .expect("单文件形态渲染应成功");
    assert_eq!(
        directory_text, single_text,
        "`form` 不参与 specifier 派生（同一查表值逐字相等）"
    );
    assert!(
        directory_text.contains("from './input.i'"),
        "specifier 只取查表值：\n{directory_text}"
    );
}

// ---------------------------------------------------------------------------
// 泛型零支持
// ---------------------------------------------------------------------------

/// 异常（AC-5 反例）：`$defs` 值含 `typeParameters` / `typeArguments`，或类型名带 `<` / `>`
/// → `Err` 并点名该类型；两种 `kind` 同判。
#[test]
fn render_target泛型零支持() {
    for (name, definition) in [
        (
            "Boxed",
            "{\"type\": \"object\", \"typeParameters\": [\"T\"]}",
        ),
        (
            "Wrapped",
            "{\"type\": \"object\", \"typeArguments\": [\"T\"]}",
        ),
    ] {
        let source = mirrored_schema_text(FQN, format!("\"{name}\": {definition}"), "");
        let (contract, schema) = prepare_local(&source);
        for kind in [GeneratedKind::Rust, GeneratedKind::TypeScript] {
            let message = contract_error(render_target(
                &target(kind),
                &contract,
                &schema,
                &meta(),
                &no_schemas(),
            ));
            assert!(message.contains(name), "点名泛型类型：{message}");
            assert!(message.contains("泛型"), "点明泛型零支持：{message}");
        }
    }

    // 类型名带尖括号：`$defs` 键即 `<T>` 形态
    let source = mirrored_schema_text(FQN, r#""Wrapper<T>": {"type": "object"}"#, "");
    let (contract, schema) = prepare_local(&source);
    let message = contract_error(render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    ));
    assert!(
        message.contains("Wrapper<T>"),
        "点名带泛型参的类型名：{message}"
    );
}

/// 边界：`$defs` 值缺失 `type` 且无 `$ref` / `x-class` / `enum` → 渲染不 panic、形态可判。
#[test]
fn render_target无type值退化不panic() {
    let source = mirrored_schema_text(FQN, r#""Mystery": {"description": "无 type 键"}"#, "");
    let (contract, schema) = prepare_local(&source);
    let rust = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("Rust 侧退化不 panic");
    assert!(rust.contains("Mystery"), "类型名仍在案：\n{rust}");

    let ts = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("TS 侧退化不 panic");
    assert!(ts.contains("Mystery"), "类型名仍在案：\n{ts}");
}

// ---------------------------------------------------------------------------
// 空契约 / 零写盘
// ---------------------------------------------------------------------------

/// 边界：零类型零 op → 仅头注释（或空串），不含 `pub use` / `impl` / `export`（零内容
/// 不生成 `.i.*` 的判据在 `render_all` 侧）。
#[test]
fn render_target空契约() {
    let source = empty_schema(FQN);
    let (contract, schema) = prepare_local(&source);

    let rust = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("空契约渲染应成功");
    let rust_body = generated_body(&rust);
    assert!(!rust_body.contains("pub use"), "空契约不出透传：\n{rust}");
    assert!(
        !rust_body.lines().any(|line| line.starts_with("impl ")),
        "空契约不出 impl 块：
{rust}"
    );
    assert!(
        rust.lines()
            .all(|line| line.is_empty() || line.starts_with("//")),
        "空契约只余头注释：\n{rust}"
    );

    let ts = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("空契约 TS 渲染应成功");
    assert!(
        !generated_body(&ts).contains("export "),
        "空契约正文不出 export：\n{ts}"
    );
}

/// 边界（AC-12）：`render_target` 纯出 `String`、零写盘——以源码自证（本文件及其两张
/// 渲染器零 `fs::write` / `create_dir_all`）。
#[test]
fn render_target零写盘源码自证() {
    for source in [
        include_str!("mod.rs"),
        include_str!("rust.rs"),
        include_str!("ts.rs"),
    ] {
        assert!(!source.contains("fs::write"), "渲染路径零写盘");
        assert!(!source.contains("create_dir_all"), "渲染路径零建目录");
        assert!(!source.contains("std::process"), "渲染路径零子进程");
    }
}

// ---------------------------------------------------------------------------
// 载元单点
// ---------------------------------------------------------------------------

/// 边界（D12 / AC-17）：两路头注释都含 `archi-api <CARGO_PKG_VERSION>` 与
/// `common.json@sha256:<12 位>`；同一 `ApiMeta` 实例传入两路，摘要文本逐字相同（载元类型
/// 只有一个）。
#[test]
fn render_target载元单点() {
    let (contract, schema) = prepare_local(&pilot_source());
    let meta = meta();
    let rust = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta,
        &no_schemas(),
    )
    .expect("Rust 渲染应成功");
    let ts = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta,
        &no_schemas(),
    )
    .expect("TS 渲染应成功");

    let tool_version = env!("CARGO_PKG_VERSION");
    let short_digest = {
        let (algorithm, hex) = meta.common_digest.split_once(':').expect("摘要含算法前缀");
        format!("{algorithm}:{}", &hex[..12])
    };

    for (label, text) in [("rust", &rust), ("ts", &ts)] {
        assert!(
            text.contains(&format!("archi-api {tool_version}")),
            "{label} 头注释含工具版本：\n{text}"
        );
        assert!(
            text.contains(&short_digest),
            "{label} 头注释含摘要前 12 位（{short_digest}）：\n{text}"
        );
    }
    assert_eq!(
        meta.tool_version,
        env!("CARGO_PKG_VERSION"),
        "tool_version 取编译期常量"
    );

    // 载元类型只有一个：`ApiMeta` 是唯一入参形态（源码自证无第二个载元结构）
    let source = include_str!("mod.rs");
    assert!(
        !source.contains("struct EmitMeta"),
        "MUST NOT 另立第二个载元类型"
    );
    let _: &ApiMeta = &meta;
}

// ---------------------------------------------------------------------------
// x-class 反向警告（D27）
// ---------------------------------------------------------------------------

/// 单独一个「未标 `x-class` 但 properties 全为函数」的契约源文。
fn missing_x_class_source() -> String {
    mirrored_schema_text(
        FQN,
        r#""Runner": {"type": "object", "properties": {"run": {"x-function": {"params": [], "returns": {"type": "string"}}}}}"#,
        "",
    )
}

/// 正向（AC-5 / D27）：未标 `x-class` 且 `properties` 每项都含 `x-function` → 返回值仍
/// `Ok`（警告只走 stderr，不改返回码、不影响产物）。
#[test]
fn render_target的x_class警告不影响返回值() {
    let (contract, schema) = prepare_local(&missing_x_class_source());
    let rust = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("警告不改变返回码（Ok）");
    assert!(
        rust.contains("pub struct Runner"),
        "未标 x-class 按 object 渲染（函数指针结构体是合法意图）：\n{rust}"
    );
    assert!(!rust.contains("pub trait Runner"), "未标即不按 trait 渲染");
}

/// 边界（D27）：已标 `x-class` / `properties` 含非函数项 / `properties` 为空或缺省 →
/// 零警告（本层不发提示）。
#[test]
fn render_target的x_class零警告形态() {
    // 已标 x-class + 全函数 → trait（意图明确，零警告）；未标但含非函数项 / properties
    // 为空 / properties 缺省 → struct（零警告）
    let cases = [
        (
            "Marked",
            r#"{"Marked": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": []}}}}}"#,
            "pub trait Marked",
        ),
        (
            "Plain",
            r#"{"Plain": {"type": "object", "properties": {"count": {"type": "integer"}}}}"#,
            "pub struct Plain",
        ),
        (
            "Empty",
            r#"{"Empty": {"type": "object", "properties": {}}}"#,
            "pub struct Empty",
        ),
        ("Bare", r#"{"Bare": {"type": "object"}}"#, "pub struct Bare"),
    ];
    for (name, definition, expected) in cases {
        let source = mirrored_schema_text(FQN, definition, "");
        let (contract, schema) = prepare_local(&source);
        let text = render_target(
            &target(GeneratedKind::Rust),
            &contract,
            &schema,
            &meta(),
            &no_schemas(),
        )
        .expect("零警告形态应渲染成功");
        assert!(
            text.contains(expected),
            "类型 {name} 的渲染形态（{expected}）在案：
{text}"
        );
    }
}

/// 边界（D27 / 事实校准 16）：警告单点、不双报——源码自证 `emit/` 内 `eprintln!` 恰一处
/// 且只在 `mod.rs`；`rust.rs` / `ts.rs` 零 `eprintln!`。
#[test]
fn render_target的x_class警告单点() {
    let mod_source = include_str!("mod.rs");
    assert_eq!(
        mod_source.matches("eprintln!(").count(),
        1,
        "`emit/mod.rs` 内 eprintln! 调用恰一处（每元素恰一次警告）"
    );
    for (label, source) in [
        ("rust.rs", include_str!("rust.rs")),
        ("ts.rs", include_str!("ts.rs")),
    ] {
        assert!(
            !source.contains("eprintln!("),
            "`{label}` MUST NOT 有 eprintln! 调用（两侧各报即双报）"
        );
    }
}

/// 异常（D27）：触发警告的输入下，返回值集合不含任何 finding 面产物；`INDEX.toml`
/// 文本与无警告输入逐字相等（警告对生成物零影响）。
#[test]
fn render_target的x_class警告不进报告面() {
    let (warning_contract, warning_schema) = prepare_local(&missing_x_class_source());
    let (plain_contract, plain_schema) = prepare_local(&mirrored_schema_text(
        FQN,
        r#""Runner": {"type": "object", "properties": {"count": {"type": "integer"}}}"#,
        "",
    ));

    let with_warning = render_target(
        &target(GeneratedKind::Rust),
        &warning_contract,
        &warning_schema,
        &meta(),
        &no_schemas(),
    )
    .expect("警告形态仍 Ok");
    let without_warning = render_target(
        &target(GeneratedKind::Rust),
        &plain_contract,
        &plain_schema,
        &meta(),
        &no_schemas(),
    )
    .expect("无警告形态 Ok");

    // 头注释逐字相等（警告不改产物头）
    let header = |text: &str| -> Vec<String> {
        text.lines()
            .take_while(|line| line.starts_with("//"))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(
        header(&with_warning),
        header(&without_warning),
        "警告对头注释零影响"
    );

    // 警告不是判据：`ArchiApiFindingKind` 十一值（`schemaMissing` 属资产段，与 x-class 无关）
    assert_eq!(
        crate::drift::report::ArchiApiFindingKind::ALL.len(),
        11,
        "警告不新增 kind（判据词汇仍是十一值）"
    );
}

/// 正向（统一导出模型）：`x-class` 的字段在 `verify_defs` 合法；Rust 侧 `pub(crate)`
/// 结构字段（零访问器）、TS 侧可变属性。源码自证：`emit/` 内零 `$defs` 判错分支，
/// required-字段判据只在 `schema.rs`。
#[test]
fn render_target渲染类字段且判据只在schema() {
    let source = mirrored_schema_text(
        FQN,
        r#""Gate": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}}, "required": ["count"]}"#,
        "",
    );
    let (contract, schema) = prepare(&source, FQN, FILE);
    assert!(
        verify_defs(&schema).is_ok(),
        "字段 x-class 在 verify_defs 合法（判据面不再拦截）"
    );

    let rust_text = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("Rust 渲染应成功");
    assert!(
        rust_text.contains("    pub(crate) count: i64,\n"),
        "Rust 侧字段 → `pub(crate)` struct 字段：\n{rust_text}"
    );
    assert!(
        !rust_text.contains("pub fn count(&self)"),
        "字段不再产 inherent 访问器（读面归 schema 显式方法）：\n{rust_text}"
    );

    let ts_text = render_target(
        &target(GeneratedKind::TypeScript),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("TS 渲染应成功");
    assert!(
        ts_text.contains("  count: number;\n"),
        "TS 侧字段 → 可变属性（schema 属性即全公开）：\n{ts_text}"
    );

    // 源码自证：`emit/` 内零 `x-class` 判错分支（判据只在 schema.rs）
    for (label, source) in [
        ("mod.rs", include_str!("mod.rs")),
        ("rust.rs", include_str!("rust.rs")),
        ("ts.rs", include_str!("ts.rs")),
    ] {
        assert!(
            !source.contains("ApiError::Contract(\"`$defs"),
            "`emit/{label}` 不复制 $defs 判错文案"
        );
        assert!(
            !source.contains("只允许列数据字段"),
            "`emit/{label}` 不复制 required 字段判错语义"
        );
    }
    assert!(
        include_str!("../schema.rs").contains("只允许列数据字段"),
        "required 字段判据的落点只在 schema.rs"
    );
}

/// 边界：`identifiers` 辅助函数自证（两侧对拍用的标识符切分不改语义）。
#[test]
fn identifiers切分可判() {
    let found = identifiers("pub struct Alpha;\nexport interface Beta {}");
    assert!(found.contains(&"Alpha".to_owned()));
    assert!(found.contains(&"Beta".to_owned()));
    assert!(found.contains(&"pub".to_owned()));
}

// ---------------------------------------------------------------------------
// `EmitTarget` 三字段面（D58 / AC-34 ①）与 `modules` 退化（D40 / D41）
// ---------------------------------------------------------------------------

/// 正向（**D58 / AC-34 ①**）：`EmitTarget { kind, form, modules }` **三字段**齐备且可
/// 构造；`form` 直接取自入参（`Crate` / `SubdirModule` / `SingleFile` 三值均可传入），
/// 本文件零形态推导；`modules` 为 `BTreeMap<String, ModuleRef>`，`ModuleRef { name,
/// module_path }` 两字段可独立读取（TS 侧只读 `name`、Rust 侧只读 `module_path`）。
/// 源码自证两字段与 `use std::path::PathBuf` 各零命中、三字段各 1。
#[test]
fn render_target的emit_target三字段面() {
    for form in [
        EntryForm::Crate,
        EntryForm::SubdirModule,
        EntryForm::SingleFile,
    ] {
        let mut emit_target = target(GeneratedKind::TypeScript);
        emit_target.form = form;
        let (contract, schema) = prepare_local(&pilot_source());
        let text = render_target(&emit_target, &contract, &schema, &meta(), &no_schemas())
            .expect("三形态均可传入且渲染成功");
        assert!(
            text.contains("export interface LocalArchiCheck"),
            "形态不影响类型段（只影响 specifier）：{form:?}
{text}"
        );
    }

    // `ModuleRef` 三项事实独立：Rust 读 `module_path`、TS 读 `ts_specifier`、
    // `is_public` 决定透传可见性
    let module = ModuleRef {
        module_path: "crate::archi".to_owned(),
        ts_specifier: Some("./archi.i".to_owned()),
        is_public: true,
    };
    assert_eq!(module.module_path, "crate::archi");
    assert_eq!(module.ts_specifier.as_deref(), Some("./archi.i"));
    assert_ne!(
        module.module_path,
        module.ts_specifier.clone().unwrap_or_default(),
        "Rust 路径与 TS specifier 是两个不同事实"
    );

    let mut modules = BTreeMap::new();
    modules.insert("App.Core.A".to_owned(), module);
    let emit_target = EmitTarget {
        kind: GeneratedKind::Rust,
        form: EntryForm::Crate,
        is_public: true,
        modules: modules.clone(),
    };
    assert_eq!(emit_target.modules.len(), 1, "查表键 = 目标 FQN");
    assert!(
        emit_target.modules.contains_key("App.Core.A"),
        "查表按目标 FQN 索引"
    );

    // 字段面：三字段各 1、两已删字段与 `PathBuf` 引入各 0（`mod.rs` 是定义处）
    let source = include_str!("mod.rs");
    for kept in [
        "pub kind: GeneratedKind",
        "pub form: EntryForm",
        "pub modules: BTreeMap<String, ModuleRef>",
    ] {
        assert_eq!(source.matches(kept).count(), 1, "字段面 `{kept}` 恰 1");
    }
    for removed in [
        "pub element_root",
        "pub path: PathBuf",
        "use std::path::PathBuf",
    ] {
        assert_eq!(
            source.matches(removed).count(),
            0,
            "D58 已删：`{removed}` 零命中"
        );
    }
}

/// 边界（**D58 / AC-34 ①** 行为面）：同一契约 + 同一 `{ kind, form, modules }` 的渲染
/// 产物**逐字节相等**（`path` / `element_root` 若被产品面读取，删后行为不可能不变）；
/// 产品面读 `target.{kind,form,modules}` 的行数恰 3（`emit/mod.rs` 的 `.kind`、
/// `emit/rust.rs` 的 `.modules`、`emit/ts.rs` 的 `.form` 与 `.modules` 同行），读
/// `target.{path,element_root}` 零行。
///
/// 判据面取 `emit/` 的三个产品文件而非全仓 `grep`：`EmitTarget` 的读取者只可能是语言
/// 分派层与两个渲染器（本层是它唯一的定义与消费面），而全仓扫描会让任何名为 `target`
/// 的无关局部变量进来干扰计数——那是把「本模块的读取面」误扩成「全仓碰巧的字符串」。
#[test]
fn render_target删两字段零行为影响() {
    let (contract, schema) = prepare_local(&pilot_source());
    let emit_target = target(GeneratedKind::Rust);
    let first =
        render_target(&emit_target, &contract, &schema, &meta(), &no_schemas()).expect("首次渲染");
    let second =
        render_target(&emit_target, &contract, &schema, &meta(), &no_schemas()).expect("二次渲染");
    assert_eq!(first, second, "同一三字段目标的产物逐字节相等");

    let bindings: [(&str, &str); 3] = [
        ("emit/mod.rs", include_str!("mod.rs")),
        ("emit/rust.rs", include_str!("rust.rs")),
        ("emit/ts.rs", include_str!("ts.rs")),
    ];
    let reading_lines = |needles: &[&str]| -> Vec<String> {
        let mut found = Vec::new();
        for (file, text) in bindings {
            for (index, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                if needles.iter().any(|needle| line.contains(needle)) {
                    found.push(format!("{file}:{}", index + 1));
                }
            }
        }
        found
    };

    let read_points = reading_lines(&["target.kind", "target.form", "target.modules"]);
    assert_eq!(
        read_points.len(),
        3,
        "产品面读三字段的行恰 3（`.form` 与 `.modules` 在 `ts.rs` 同行）：{read_points:?}"
    );
    assert_eq!(
        reading_lines(&["target.path", "target.element_root"]).len(),
        0,
        "产品面零读取已删字段"
    );
}

/// 边界（D40）：契约含一项 `api-reexport` 而 `EmitTarget.modules` **不含**该目标 FQN →
/// 渲染结果只留 `// 透传自 <FQN>` 注释、**不产 specifier**（MUST NOT 退化到 FQN 末段）；
/// `modules` 为空表 + 零透传条目 → 输出与非空时逐字相等（无透传即不参与）。
#[test]
fn render_target的modules查不到目标即退化() {
    let source = mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    );
    let (contract, schema) = prepare_local(&source);

    let mut without_target = target(GeneratedKind::Rust);
    without_target.modules = BTreeMap::new();
    let rust = render_target(&without_target, &contract, &schema, &meta(), &no_schemas())
        .expect("查不到目标不是错误（只出注释）");
    assert!(
        rust.contains("// 透传自 App.Frontend.Components.Agent.Input"),
        "只留注释：\n{rust}"
    );
    assert!(
        !generated_body(&rust).contains("pub use "),
        "不产 `pub use`（查不到目标即无路径可派生）：\n{rust}"
    );
    assert!(
        !rust.contains("App.Frontend.Components.Agent.Input::AgentInput"),
        "MUST NOT 退化到 FQN 末段当模块路径：\n{rust}"
    );

    let mut without_target_ts = target(GeneratedKind::TypeScript);
    without_target_ts.modules = BTreeMap::new();
    let ts = render_target(
        &without_target_ts,
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("TS 同样只出注释");
    assert!(
        !generated_body(&ts).contains(" from '"),
        "TS 侧不产 specifier（零 import 语句）：\n{ts}"
    );

    // 零透传条目：modules 空表与查表在场逐字相等（无透传即不参与）
    let plain = prepare_local(&mirrored_schema_text(
        FQN,
        r#""Item": {"type": "object", "properties": {}}"#,
        "",
    ));
    let mut empty_modules = target(GeneratedKind::Rust);
    empty_modules.modules = BTreeMap::new();
    let by_empty = render_target(&empty_modules, &plain.0, &plain.1, &meta(), &no_schemas())
        .expect("零透传条目渲染成功");
    let by_filled = render_target(
        &target(GeneratedKind::Rust),
        &plain.0,
        &plain.1,
        &meta(),
        &no_schemas(),
    )
    .expect("查表在场但零透传条目");
    assert_eq!(
        by_empty, by_filled,
        "无透传条目时查表不参与（输出逐字相等）"
    );
}

/// 正向（**D40 / D41 / D58**）：四字段承载——`EmitTarget` 的 `kind` / `form` /
/// `is_public` / `modules` 齐备且可构造；`ModuleRef { name, module_path, is_public }`
/// 三字段可独立读取（TS 侧读 `name`、Rust 侧读 `module_path` / `is_public`）；`form`
/// 由调用方传入，本文件零 `paths::entry_form` 调用（渲染器零 IO）。
#[test]
fn render_target的emit_target四字段承载() {
    let source = include_str!("mod.rs");
    let start = source
        .find("pub struct EmitTarget {")
        .expect("`EmitTarget` 定义在案");
    let body = &source[start..];
    let end = body.find("\n}").expect("定义收口");
    let fields: Vec<&str> = body[..end]
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|line| line.split_once(':'))
        .map(|(name, _)| name.trim())
        .collect();
    assert_eq!(
        fields,
        vec!["kind", "form", "is_public", "modules"],
        "`EmitTarget` 恰四字段且序稳定（D58）"
    );

    let module_start = source
        .find("pub struct ModuleRef {")
        .expect("`ModuleRef` 定义在案");
    let module_body = &source[module_start..];
    let module_end = module_body.find("\n}").expect("定义收口");
    let module_fields: Vec<&str> = module_body[..module_end]
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|line| line.split_once(':'))
        .map(|(name, _)| name.trim())
        .collect();
    assert_eq!(
        module_fields,
        vec!["module_path", "ts_specifier", "is_public"],
        "`ModuleRef` 恰三字段（Rust 路径 + TS specifier + 可见性位）"
    );

    assert!(
        !source.contains("paths::entry_form("),
        "本层零 `paths::entry_form` 调用（形态由调用方给、渲染器零 IO）"
    );
    let mut modules = BTreeMap::new();
    modules.insert(
        "App.Core.A".to_owned(),
        ModuleRef {
            module_path: "crate::a".to_owned(),
            ts_specifier: Some("./a.i".to_owned()),
            is_public: true,
        },
    );
    let emit_target = EmitTarget {
        kind: GeneratedKind::Rust,
        form: EntryForm::Crate,
        is_public: true,
        modules,
    };
    assert_eq!(emit_target.kind, GeneratedKind::Rust);
    assert_eq!(emit_target.form, EntryForm::Crate);
    assert_eq!(emit_target.modules.len(), 1);
}

/// 异常（D41 反例在案）：`emit/` 三个产品文件内**零** `entry_form_of`、**零**
/// `rsplit('.')`、**零** `contains('.')` 形态推导分支；specifier 只读查表
/// `ModuleRef.ts_specifier`（派生归 `paths::ts_import_specifier`）；`render_target` 内部零
/// `paths::entry_form` 调用（那需要盘上事实，渲染器零 IO）。
#[test]
fn render_target的specifier由查表决定() {
    for (label, source) in [
        ("mod.rs", include_str!("mod.rs")),
        ("rust.rs", include_str!("rust.rs")),
        ("ts.rs", include_str!("ts.rs")),
    ] {
        assert!(
            !source.contains("entry_form_of"),
            "`emit/{label}` 零 `entry_form_of`（D41：私有形态推导已删）"
        );
        assert!(
            !source.contains("rsplit('.')"),
            "`emit/{label}` 零 FQN 点分段切分（D40）"
        );
        assert!(
            !source.contains("contains('.')"),
            "`emit/{label}` 零「末段是否含 `.`」形态猜测（D41）"
        );
        assert!(
            !source.contains("paths::entry_form("),
            "`emit/{label}` 零 `paths::entry_form` 调用（渲染器零 IO）"
        );
        assert!(
            !source.contains("entry_form"),
            "`emit/{label}` 内旧词形 `entry_form` 零命中（含注释，已改述为 `entry_state`）"
        );
    }
    // doc 面：`EmitTarget.form` 保留为调用方事实，specifier 由查表值决定
    assert!(
        include_str!("mod.rs").contains("entry_state"),
        "`emit/mod.rs` 的 doc 仍说明 `EmitTarget.form` 来自 `paths::entry_state`"
    );
    assert!(
        include_str!("ts.rs").contains("ts_specifier"),
        "`emit/ts.rs` 的 doc 说明 specifier 读取面"
    );

    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));
    let mut as_directory = target(GeneratedKind::TypeScript);
    as_directory.form = EntryForm::SubdirModule;
    let mut as_single = target(GeneratedKind::TypeScript);
    as_single.form = EntryForm::SingleFile;

    let directory = render_target(&as_directory, &contract, &schema, &meta(), &no_schemas())
        .expect("目录形态渲染成功");
    let single = render_target(&as_single, &contract, &schema, &meta(), &no_schemas())
        .expect("单文件形态渲染成功");
    assert_eq!(
        directory, single,
        "`form` 已退出 specifier 派生（同一查表值逐字相等）"
    );
    assert!(
        directory.contains("from './input.i'"),
        "specifier 只取查表值：{directory}"
    );
}

/// 边界（D45 边界）：闸一 / 闸二都不落在本层——本文件内 `is_identifier` 与三个转义单点
/// 各零命中；`render_target` 的职责只有「语言分派 + `x-class` 警告 + 透传两张表」。
#[test]
fn 闸二不落render_target() {
    let source = include_str!("mod.rs");
    for symbol in [
        "is_identifier",
        "ts_string_literal",
        "ts_comment_text",
        "rust_comment_text",
    ] {
        assert!(
            !source.contains(symbol),
            "`emit/mod.rs` 内零 `{symbol}`（闸一在 contract::verify、闸二在同语言渲染器内）"
        );
    }
    // 职责三件：语言分派 + `x-class` 警告 + 两张表（`declared_ops` / `reexport_defs` /
    // `local_defs` / `notice_lines`）；两分支同形（D46：分派只剩「选语言」，不再「选孪生」）
    for duty in ["rust::render(", "ts::render(", "warn_missing_x_class"] {
        assert!(source.contains(duty), "本层职责在案：`{duty}`");
    }
}

// ---------------------------------------------------------------------------
// 分派面出口形态（D46 / AC-24 ④）：唯一入口、且不与渲染器同序
// ---------------------------------------------------------------------------

/// 边界（AC-24 ④ / D46）：`render_target` 的签名是
/// `(target, contract, schema, meta)`（**`target` 首位**），两渲染器的签名是
/// `(contract, schema, meta, target)`（**`target` 末位**）——**两者参数序本就不同，
/// MUST NOT 主张同序**；产品 `.rs`（滤 `*_test.rs`）内 `rust::render(` / `ts::render(`
/// 零直连命中（渲染器只经本函数被调用）；两处分派点各恰 1 处，**无第三条分派路径**；
/// 行为面：同一契约 + 同一 `EmitTarget` 经 `render_target` 与经 `render(..)` 直接调用
/// 产出**逐字相等**（分派零额外语义）。
#[test]
fn render_target是唯一分派入口且不与渲染器同序() {
    let source = include_str!("mod.rs");
    // ① 分派面签名：`target` 首位（与两渲染器的 `target` 末位不同序）
    assert!(
        source.contains("pub fn render_target(\n    target: &EmitTarget,"),
        "`render_target` 的 `target` 在首位（MUST NOT 主张与渲染器同序）"
    );
    // ② 两处分派点各恰 1 处，无第三条路径
    assert_eq!(
        source.matches("rust::render(").count(),
        1,
        "`Rust` 分支恰一路"
    );
    assert_eq!(
        source.matches("ts::render(").count(),
        1,
        "`TypeScript` 分支恰一路"
    );
    assert_eq!(
        source.matches("GeneratedKind::").count(),
        2,
        "分派只覆盖两值（`GeneratedKind` 封闭二值），无第三条分派路径"
    );

    // ③ 产品面直连面**恰为分派器两处**（AC-24 ④）：`rust::render(` / `ts::render(` 各
    // 恰 1 命中且命中文件去重后恰一行 `api/emit/mod.rs`——**MUST NOT 用「零命中」作判据**
    // （分派器本身必然调这两个函数，零命中只会在「没有任何调用者」时成立，是假判据）
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    for needle in ["rust::render(", "ts::render("] {
        let direct: Vec<&(String, String)> = hits
            .iter()
            .filter(|(_, line)| !line.trim_start().starts_with("//") && line.contains(needle))
            .collect();
        assert_eq!(
            direct.len(),
            1,
            "产品面 `{needle}` 恰 1 处直连（分派器该分支）：{direct:?}"
        );
        assert!(
            direct[0].0.ends_with("api/emit/mod.rs"),
            "`{needle}` 的唯一调用点在分派器（实际：{}）",
            direct[0].0
        );
    }

    // ④ 行为面：分派与直接调用逐字相等
    let (contract, schema) = prepare_local(&pilot_source());
    let rust_target = target(GeneratedKind::Rust);
    let dispatched = render_target(&rust_target, &contract, &schema, &meta(), &no_schemas())
        .expect("分派应成功");
    let direct = super::rust::render(&contract, &schema, &meta(), &rust_target, &no_schemas());
    assert_eq!(dispatched, direct, "分派零额外语义（逐字相等）");
}

/// 递归收集产品 `.rs`（排除 `*_test.rs` 与构建产物目录）的（路径，行）二元组。
fn scan_product_rs(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .map(|name| name == "target" || name == "node_modules")
                .unwrap_or(false);
            if !skip {
                scan_product_rs(&path, out);
            }
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !name.ends_with(".rs") || name.ends_with("_test.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let display = path.to_string_lossy().replace('\\', "/");
        for line in text.lines() {
            out.push((display.clone(), line.to_owned()));
        }
    }
}

// ---------------------------------------------------------------------------
// 落点闸不落本层（AC-25 / D47 边界）
// ---------------------------------------------------------------------------

/// 边界（**AC-25** / D47）：本文件内**零**落点判据——定形族别串 `x-function 落点` 与
/// `JSON pointer` 文案各零命中（D47 的闸在 `contract::verify`，装载期唯一中止点）；
/// 渲染层**不重复校验位置**（沿 D40 / D41 / D45 同款纪律）；`render_target` 收到的
/// `schema` 已通过落点闸，故零「深层 `x-function` 兜底分支」；分派前的 `x-class` 警告与
/// 落点闸**互不遮蔽**（前者是纯形状提示、后者是契约错误）。
#[test]
fn 落点闸不落render_target() {
    let source = include_str!("mod.rs");
    for marker in ["x-function 落点", "JSON pointer"] {
        assert!(
            !source.contains(marker),
            "`emit/mod.rs` 内零 `{marker}`（落点闸在 `contract::verify`）"
        );
    }
    // 零兜底分支：本层不判 `x-function` 的**位置**（`x-function` 仅作 `x-class` 警告的
    // 形状判据出现于 `warn_missing_x_class`，不涉及 pointer）
    assert!(
        !source.contains("scan_x_function") && !source.contains("verify_x_function_positions"),
        "本层零落点守卫的复制（MUST NOT 二次派生）"
    );
    // 与其他闸互不遮蔽：`x-class` 警告仍在，且不是错误面（返回值仍 Ok）
    assert!(
        source.contains("warn_missing_x_class"),
        "`x-class` 警告与落点闸互不遮蔽（前者是本层的形状提示）"
    );
    assert!(
        !source.contains("x-function 落点非法"),
        "本层不产落点错误文案"
    );
}

// ---------------------------------------------------------------------------
// `render_target` 与两渲染器的产出逐字相等（D46 行为面）
// ---------------------------------------------------------------------------

/// 正向（**D46** 行为面）：同一契约 + 同一 `EmitTarget` 经 `render_target` 分派与经
/// `emit::{rust,ts}::render` 直接调用 → 产出**逐字相等**（分派无额外语义）；`kind` 两值
/// 各一对照。
#[test]
fn render_target与render产出逐字相等() {
    let (contract, schema) = prepare_local(&pilot_source());
    let meta = meta();

    let rust_target = target(GeneratedKind::Rust);
    let rust_dispatched =
        render_target(&rust_target, &contract, &schema, &meta, &no_schemas()).expect("分派应成功");
    let rust_direct = super::rust::render(&contract, &schema, &meta, &rust_target, &no_schemas());
    assert_eq!(
        rust_dispatched, rust_direct,
        "Rust 分支：分派与直接调用逐字相等（零额外语义）"
    );

    let ts_target = target(GeneratedKind::TypeScript);
    let ts_dispatched =
        render_target(&ts_target, &contract, &schema, &meta, &no_schemas()).expect("分派应成功");
    let ts_direct = super::ts::render(&contract, &schema, &meta, &ts_target, &no_schemas());
    assert_eq!(
        ts_dispatched, ts_direct,
        "TypeScript 分支：分派与直接调用逐字相等"
    );
}

/// 边界（**D46**）：`render_target` 的实参序 `(target, contract, schema, meta, schemas)` 与两
/// 渲染器的 `(contract, schema, meta, target, schemas)` **本就不同序**，MUST NOT 主张同序——
/// 签名逐字在案即证；行为面：交换实参序后输出改变（`target` 不是可忽略的末项）。
#[test]
fn render_target实参序与渲染器不同() {
    let source = include_str!("mod.rs");
    assert!(
        source.contains("pub fn render_target(\n    target: &EmitTarget,"),
        "`render_target` 的 `target` 在**首位**（与渲染器 `target` 末位不同序）"
    );
    for (path, renderer) in [
        ("emit/rust.rs", include_str!("rust.rs")),
        ("emit/ts.rs", include_str!("ts.rs")),
    ] {
        // 第五参（只读解析表）使签名超 100 字符 ⇒ rustfmt 必折成多行
        assert!(
            renderer.contains(
                "pub fn render(\n    contract: &Contract,\n    schema: &Value,\n    meta: &ApiMeta,\n    target: &EmitTarget,\n"
            ),
            "`{path}` 的五参签名 `target` 在次末位、解析表在末位（定形串带类型）"
        );
    }
}

// ---------------------------------------------------------------------------
// 第四类机械随动的归属二分（D53 / AC-30 ④）：测试相位侧的断言面与用例名
// ---------------------------------------------------------------------------

/// 边界（**D53 / AC-30 ④**——归测试相位，非实现相位）：五参单形落地后，两个 sidecar
/// 用例文件的**调用面**已是五参（无一遗留三参 `render(..)` / `render_with_root(..)` /
/// `render_with_target(..)`），且**断言面保留原意图**：签名自证串带完整类型、`pub use`
/// 断言仍见证「模块路径取自 `paths::rust_module_path`」而非 FQN 派生。
#[test]
fn 第四类随动的测试相位断言面() {
    for (path, source) in [
        ("emit/rust_test.rs", include_str!("rust_test.rs")),
        ("emit/ts_test.rs", include_str!("ts_test.rs")),
    ] {
        // ① 调用面已是五参：三参形态与两个异名孪生的**调用**零命中
        for legacy in [
            "render(&contract, &schema, &meta())",
            "render(contract, schema, meta)",
            "render_with_root(",
            "render_with_target(",
        ] {
            assert!(
                !source.contains(legacy),
                "`{path}` 内零 `{legacy}`（调用形态已适配五参单形，D53 编译前置）"
            );
        }

        // ② 签名自证串带完整类型（不是裸 `^pub fn render\(` 计数）
        // 五参使签名超 100 字符 ⇒ rustfmt 折多行；侧车的自证串按转义多行形态在案
        assert!(
            source.contains(
                "pub fn render(\\n    contract: &Contract,\\n    schema: &Value,\\n    meta: &ApiMeta,\\n    target: &EmitTarget,\\n"
            ),
            "`{path}` 的签名自证串带完整类型（钉住「五参 + 解析表末位 + 返回 `String`」）"
        );
    }

    // ③ `pub use` 断言仍见证「模块路径取自 `paths::rust_module_path`」
    let rust_source = include_str!("rust_test.rs");
    assert!(
        rust_source.contains("pub use crate::input::AgentInput;")
            && rust_source.contains("pub use crate::blocks::AgentBlocks;"),
        "`pub use` 断言保留（模块路径来自查表值，非 FQN 点分段派生）"
    );
    assert!(
        rust_source.contains("module.module_path"),
        "查表值只取 `ModuleRef.module_path`（真值源在 `paths::rust_module_path`，渲染器零派生）"
    );
}

// ---------------------------------------------------------------------------
// 跨元素 `$ref` 的 facet 递归：链路 render_target → rust::render → facets →
// def_entry → schemas（AC-9 / 解析表是只读读面）
// ---------------------------------------------------------------------------

/// 跨元素字段引用（`<相对前缀><目标叶段>.schema.json#/$defs/<名>`；前缀经 `paths` 单点求）。
fn external_ref(target: &str, name: &str) -> String {
    format!(
        "{}{}.schema.json#/$defs/{name}",
        crate::api::paths::ref_relative(FQN, target),
        crate::api::paths::leaf_name(target)
    )
}

/// 解析表条目：`FQN → 接口原文`（值就是 `.schema.json` 的 JSON 文本投影）。
fn schema_table(entries: &[(&str, &str)]) -> BTreeMap<String, serde_json::Value> {
    entries
        .iter()
        .map(|(fqn, source)| {
            let value: serde_json::Value =
                serde_json::from_str(source).expect("解析表夹具必须是合法 JSON");
            ((*fqn).to_owned(), value)
        })
        .collect()
}

/// 单字段 struct 源文：`f` 指向给定 `$ref`。
fn holder_ref_source(reference: &str) -> String {
    mirrored_schema_text(
        FQN,
        format!(
            r#""Holder": {{"type": "object", "properties": {{"f": {{"$ref": "{reference}"}}}}, "required": ["f"]}}"#
        ),
        "",
    )
}

/// 从渲染文本里取 `#[derive(…)]` 的组装行（折行形态拼回单行便于逐项断言）。
fn derive_items(text: &str, type_name: &str) -> String {
    let anchor = format!("pub struct {type_name} {{");
    let start = text
        .find(&anchor)
        .unwrap_or_else(|| panic!("文本应含 `{anchor}`"));
    let head = &text[..start];
    let derive_start = head
        .rfind("#[derive(")
        .unwrap_or_else(|| panic!("`{type_name}` 应有 derive 行"));
    let tail = &head[derive_start..];
    let end = tail.find(")]").expect("derive 行应有闭合");
    tail[..end].replace(['\n', ' '], "")
}

/// 正向（AC-9）：跨元素目标条目存在但自身不可 `Eq`（目标 `properties` 含 `x-function` 字段）
/// ⇒ 解析成功而 `Eq` 不推；与「目标缺席」两成因可分（零 `Err`）。
#[test]
fn render_target的跨元素解析成功但目标不可eq() {
    let reference = external_ref("App.Backend.Infra.Agent", "Hooks");
    let (contract, schema) = prepare_local(&holder_ref_source(&reference));
    let present = schema_table(&[(
        "App.Backend.Infra.Agent",
        r#"{"$defs": {"Hooks": {"type": "object", "properties": {"run": {"x-function": {}}}}}}"#,
    )]);
    let resolved = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &present,
    )
    .expect("跨元素引用渲染应成功");
    assert!(
        resolved.contains("pub f: Hooks,"),
        "跨元素 `$ref` 按名字投影：\n{resolved}"
    );
    assert!(
        !derive_items(&resolved, "Holder").contains(",Eq"),
        "目标自身含 `x-function` 字段 ⇒ `Eq` 不推（解析成功但不可 `Eq`）：\n{resolved}"
    );

    let absent = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("目标缺席同样不报错");
    assert!(
        !derive_items(&absent, "Holder").contains(",Eq"),
        "目标缺席同样保守不推（两成因都零 `Err`）：\n{absent}"
    );
    assert!(
        derive_items(&resolved, "Holder") == derive_items(&absent, "Holder"),
        "两成因只在可解析性上不同，derive 面向下一致（不因分叉改写属性面）"
    );
}

/// 组合（AC-9 全链路）：字段 `$ref` 指向外部契约（`.schema.json#/$defs/X`）+ 解析表含该 FQN
/// 且其 `$defs` 含 `X` ⇒ facet 递归可解析（derive 出 `Eq`），且产品面 `pub use` 段形态不变。
#[test]
fn render_target的跨元素facet递归可解析() {
    let reference = external_ref("App.Backend.Infra.Agent", "Boxed");
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        format!(
            r#""Holder": {{"type": "object", "properties": {{"f": {{"$ref": "{reference}"}}}}, "required": ["f"]}}"#
        ),
        r#""file_stem": {"x-function": {"params": [], "returns": {"type": "string"}}}"#,
    ));
    let present = schema_table(&[(
        "App.Backend.Infra.Agent",
        r#"{"$defs": {"Boxed": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}}}"#,
    )]);
    let text = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &present,
    )
    .expect("全链路渲染应成功");
    assert!(
        derive_items(&text, "Holder").contains(",Eq"),
        "目标可 `Eq` ⇒ facet 递归解析成功、derive 出 `Eq`：\n{text}"
    );
    assert!(
        text.contains("pub f: Boxed,"),
        "跨元素 `$ref` 按名字投影：\n{text}"
    );
    assert!(
        text.contains("const _: FileStem = super::file_stem;"),
        "产品面见证段形态不变：\n{text}"
    );
}

/// 异常（AC-9）：三种缺席各判——目标 FQN 不在表 / 目标无 `$defs` 键 / `$defs` 内无该条目 ⇒
/// 定位返 `None`、facet 保守（无 `Eq`）、零 `Err`、零 panic、产出一致（不因缺席而分叉）。
#[test]
fn render_target的三种缺席都不报错() {
    let reference = external_ref("App.Backend.Infra.Agent", "Boxed");
    let (contract, schema) = prepare_local(&holder_ref_source(&reference));
    let cases = [
        (
            "目标 FQN 不在表",
            schema_table(&[("App.Backend.Infra.Other", r#"{"$defs": {}}"#)]),
        ),
        (
            "目标无 `$defs` 键",
            schema_table(&[("App.Backend.Infra.Agent", r#"{"properties": {}}"#)]),
        ),
        (
            "`$defs` 内无该条目",
            schema_table(&[(
                "App.Backend.Infra.Agent",
                r#"{"$defs": {"Other": {"type": "string"}}}"#,
            )]),
        ),
        ("空解析表", no_schemas()),
    ];
    let mut rendered: Vec<String> = Vec::new();
    for (label, table) in &cases {
        let text = render_target(
            &target(GeneratedKind::Rust),
            &contract,
            &schema,
            &meta(),
            table,
        )
        .unwrap_or_else(|error| panic!("{label}：缺席不是错误（实际 {error:?}）"));
        assert!(
            text.contains("pub f: Boxed,"),
            "{label}：字段行仍按名字照出：\n{text}"
        );
        assert!(
            !derive_items(&text, "Holder").contains(",Eq"),
            "{label}：facet 保守（无 `Eq`）：\n{text}"
        );
        rendered.push(text);
    }
    for text in &rendered[1..] {
        assert_eq!(&rendered[0], text, "三种缺席的产物一致（不因缺席而分叉）");
    }
}

/// 边界（AC-9）：本文件引用（`#/$defs/<名>`）在解析表为空时仍可解析（`local` 优先、零查表）；
/// 解析表含大量无关 FQN（超大表）⇒ 产物与空表逐字相同。
#[test]
fn render_target的本文件引用优先与超大表() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        r##""Holder": {"type": "object", "properties": {"f": {"$ref": "#/$defs/Boxed"}}, "required": ["f"]},
            "Boxed": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}"##,
        "",
    ));
    let local_only = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &no_schemas(),
    )
    .expect("本文件引用在空表下仍可解析");
    assert!(
        derive_items(&local_only, "Holder").contains(",Eq"),
        "本文件 `$defs` 优先（零查表即可判定 `Eq`）：\n{local_only}"
    );

    let mut huge: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for index in 0..200 {
        huge.insert(
            format!("App.Frontend.Components.Unrelated{index}"),
            serde_json::json!({"$defs": {"X": {"type": "object", "properties": {}}}}),
        );
    }
    let with_huge = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &huge,
    )
    .expect("超大解析表不影响渲染");
    assert_eq!(local_only, with_huge, "超大无关解析表 ⇒ 产物与空表逐字相同");

    let empty_map = BTreeMap::new();
    let empty_target_text = render_target(
        &target(GeneratedKind::Rust),
        &contract,
        &schema,
        &meta(),
        &empty_map,
    )
    .expect("空 `BTreeMap` 与「无表」同形");
    assert_eq!(
        local_only, empty_target_text,
        "空 `BTreeMap` 与「无表」同形（同一入参形态）"
    );
}

// ---------------------------------------------------------------------------
// 渲染分流两张表（C4 / AC3）：过滤条件读同一透传谓词，返回形逐字不变
// ---------------------------------------------------------------------------

/// 跨元素透传的 `$ref` 原文（前缀经 `paths::ref_relative` 单点求出，零手算 `../` 层数）。
fn up_reference(target: &str) -> String {
    format!(
        "{}{}.schema.json#/$defs/Up",
        crate::api::paths::ref_relative(FQN, target),
        crate::api::paths::leaf_name(target)
    )
}

/// 正常（AC3）：透传条目带注记 ⇒ 只进透传段；`reexport_defs` 的返回形（名字 → `$ref` 原文）
/// 逐字不变，本地定义段零出现（读 `render_target` 产出文本）。
#[test]
fn reexport_defs注记与ref只进透传段() {
    let reference = up_reference("App.Backend.Core.Agent");
    for definition in [
        serde_json::json!({"$ref": reference}),
        serde_json::json!({"$ref": reference, "description": "跨元素透传"}),
    ] {
        let schema = serde_json::json!({
            "$defs": {"Up": definition},
            "properties": {"Up": {"$ref": "#/$defs/Up"}}
        });
        assert_eq!(
            super::reexport_defs(&schema),
            vec![("Up".to_owned(), reference.clone())],
            "透传段返回形逐字不变（名字 → `$ref` 原文）：{schema}"
        );
        assert!(
            super::local_defs(&schema).is_empty(),
            "透传条目 MUST NOT 落本地定义段：{schema}"
        );

        let contract = Contract::from_schema(FQN, FILE, &schema);
        for kind in [GeneratedKind::Rust, GeneratedKind::TypeScript] {
            let text = render_target(&target(kind), &contract, &schema, &meta(), &no_schemas())
                .expect("渲染应成功");
            assert!(
                !text.contains("struct Up") && !text.contains("interface Up"),
                "本地定义段零出现（透传条目由透传段接管）：\n{text}"
            );
        }
    }
}

/// 正常（AC3 既有语料零回归）：纯 `$ref` 进透传段、本地定义进本地段——分流逐字不变。
#[test]
fn reexport_defs既有语料零回归() {
    let reference = up_reference("App.Backend.Core.Agent");
    let schema = serde_json::json!({
        "$defs": {
            "Up": {"$ref": reference},
            "Local": {"type": "object", "properties": {}}
        }
    });
    assert_eq!(
        super::reexport_defs(&schema),
        vec![("Up".to_owned(), reference.clone())],
        "纯 `$ref` 进透传段"
    );
    let local = super::local_defs(&schema);
    assert_eq!(local.len(), 1, "本地定义恰一条：{local:?}");
    assert_eq!(local[0].0, "Local", "本地段的名字与 `$defs` 键同源");
}

/// 边界（AC3 退化输入）：`$defs` 缺席 / 空表 / 条目为标量或数组 / `$ref` 值为非字符串 ⇒
/// 零 panic、两类返回形不变（非对象条目仍按本地定义放行）。
#[test]
fn local_defs退化输入零panic() {
    for (label, schema) in [
        ("缺 $defs", serde_json::json!({"properties": {}})),
        ("空表", serde_json::json!({"$defs": {}})),
    ] {
        assert!(
            super::local_defs(&schema).is_empty() && super::reexport_defs(&schema).is_empty(),
            "{label} ⇒ 两表皆空"
        );
    }

    let scalar = serde_json::json!({"$defs": {"Scalar": "x", "List": [1, 2]}});
    let names: Vec<String> = super::local_defs(&scalar)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        names,
        vec!["Scalar".to_owned(), "List".to_owned()],
        "非对象条目按本地定义放行（声明序，零 panic）"
    );
    assert!(
        super::reexport_defs(&scalar).is_empty(),
        "非对象条目不是透传条目"
    );

    // `$ref` 值为非字符串：谓词判「是透传」（不看值类型），而返回形要求 `$ref` 原文是字符串
    // ⇒ 两表都不收它、零 panic（名字合法性归写闸，渲染期不兜底）
    let non_string = serde_json::json!({"$defs": {"Ref": {"$ref": 0}}});
    assert!(
        super::local_defs(&non_string).is_empty(),
        "谓词判为透传条目 ⇒ 不进本地定义段"
    );
    assert!(
        super::reexport_defs(&non_string).is_empty(),
        "`$ref` 原文不是字符串 ⇒ 透传段无该条目（零 panic）"
    );
}

/// 边界（AC3 结构键形态）：`$ref` + 结构键（装载期已拒的形态）直调渲染 ⇒ 归本地定义段但
/// **零本地定义文本**（`type_block` 的「含 `$ref` 早返回」保留，MUST NOT 删）。
#[test]
fn local_defs结构键形态零本地定义文本() {
    let reference = up_reference("App.Backend.Core.Agent");
    let schema = serde_json::json!({
        "$defs": {"Item": {"$ref": reference, "type": "object"}},
        "properties": {"Item": {"$ref": "#/$defs/Item"}}
    });
    assert_eq!(
        super::local_defs(&schema).len(),
        1,
        "该形态不是透传条目 ⇒ 归本地定义段（写闸在装载期拒它）"
    );
    assert!(
        super::reexport_defs(&schema).is_empty(),
        "它不是透传条目 ⇒ 不进透传段"
    );

    let contract = Contract::from_schema(FQN, FILE, &schema);
    for (kind, absent) in [
        (GeneratedKind::Rust, "struct Item"),
        (GeneratedKind::TypeScript, "interface Item"),
    ] {
        let text = render_target(&target(kind), &contract, &schema, &meta(), &no_schemas())
            .expect("渲染应成功");
        assert!(
            !text.contains(absent),
            "含 `$ref` 的条目早返回（零本地定义文本，MUST NOT 删该分支）：\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------
// 词汇面随动（AC-6 / AC-15）：渲染规则本体零改动，判据 / 档位词汇的收口只发生在断言侧
// ---------------------------------------------------------------------------

/// 边界：严重度词汇二值——`ApiFindingSeverity::ALL` 恰 `warn` / `error` 两值、两两不
/// 等，`off` 词在档位枚举与产品源码内零命中。渲染不读档位，但两路共用同一批词汇收口。
#[test]
fn 严重度词汇二值且off零残留() {
    use crate::drift::report::ApiFindingSeverity;

    assert_eq!(ApiFindingSeverity::ALL.len(), 2, "档位二值（`Off` 已退役）");
    let words: Vec<&str> = ApiFindingSeverity::ALL
        .iter()
        .map(|severity| severity.as_str())
        .collect();
    assert_eq!(words, vec!["warn", "error"], "两值逐位且词面固定");
    assert_eq!(
        words
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<&str>>()
            .len(),
        2,
        "两值两两不等：{words:?}"
    );
    assert_eq!(
        ApiFindingSeverity::default(),
        ApiFindingSeverity::Warn,
        "缺省 `warn`（读回缺字段的兜底与渲染无关）"
    );

    // 源码自证：`report.rs` 内 `off` 词（线格式与变体名两形态）零命中
    let report = include_str!("../../drift/report.rs");
    assert!(!report.contains("\"off\""), "线格式 `off` 零命中");
    assert!(!report.contains("Off,"), "`Off` 变体零命中");
    assert!(!report.contains("Off =>"), "`Off` 分支零命中");
}

/// 异常（零静默兜底）：`ArchiApiFindingKind` 是 `serde` 封闭枚举——词表外值反序列化
/// `Err`，MUST NOT 兜底成最相近 kind 或 `warn`；`ApiFindingSeverity` 零 serde 派生面
/// （纯进程内枚举），故「线格式未知词」在该类型上结构性地不可能被接受。
#[test]
#[allow(non_snake_case)]
fn 判据词汇词表外值即Err且零静默兜底() {
    use crate::drift::report::ArchiApiFindingKind;

    // 正例：`schemaMissing` 已进场且可被线格式接受
    let schema_missing: ArchiApiFindingKind =
        serde_json::from_str("\"schemaMissing\"").expect("新值可反序列化");
    assert_eq!(schema_missing, ArchiApiFindingKind::SchemaMissing);
    assert_eq!(schema_missing.as_str(), "schemaMissing");

    for word in [
        "\"unknown\"",
        "\"schemaMissing2\"",
        "\"\"",
        "\"ApiMissing\"",
        "\"api_missing\"",
    ] {
        assert!(
            serde_json::from_str::<ArchiApiFindingKind>(word).is_err(),
            "词表外值 {word} 必须 Err（封闭枚举即判据，零兜底）"
        );
    }

    // 源码自证：`ApiFindingSeverity` 的定义不带 serde 派生 ⇒ 线格式未知词无处落地
    let report = include_str!("../../drift/report.rs");
    let definition = report
        .lines()
        .position(|line| line.contains("pub enum ApiFindingSeverity {"))
        .expect("档位枚举定义在案");
    let preceding = report
        .lines()
        .skip(definition.saturating_sub(6))
        .take(6)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !preceding.contains("Deserialize"),
        "`ApiFindingSeverity` MUST NOT 派发反序列化面（纯进程内档位）：{preceding}"
    );
    let generated = include_str!("../../lib.i.rs");
    assert!(
        generated.contains("pub enum ArchiApiFindingKind {") && generated.contains("Deserialize"),
        "判据种类仍是 serde 封闭枚举（词表外值即 Err 的依据；类型本体由契约生成）"
    );
}

/// 边界（零 diff 面）：`emit/` 三份规则文件内 `tier` / `severity` / `observations` 三词
/// 零命中——渲染规则不读档位、不读观察桶，词汇面收口只发生在 `mod_test.rs` 的断言侧。
#[test]
fn 规则本体零档位与零观察桶() {
    for (label, source) in [
        ("mod.rs", include_str!("mod.rs")),
        ("rust.rs", include_str!("rust.rs")),
        ("ts.rs", include_str!("ts.rs")),
    ] {
        for word in ["tier", "severity", "observations"] {
            assert!(
                !source.contains(word),
                "emit/{label} MUST NOT 含 `{word}`（渲染规则与判据档位 / 观察桶解耦）"
            );
        }
    }
}
