//! `api`（协议装载 / 投影 / 判据装配 / 载元）的单元测试：`load_contracts` 读协议声明集
//! 与实现导出集（排除协议文件）、`api_ref` / `api_ref_of` 两字段（在盘才给串）、
//! `reexport_aliases_of` 的祖先协议 reexport 别名、`meta` 摘要源（D-3）、`display`
//! 路径归一与 `findings` 装配单点。
//!
//! 零 mock：协议文件 / 实现入口 / 契约文档全落真实临时目录（本 crate 无 dev-dependency，
//! 故用 std 自建 RAII 目录）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::dto::{ArchiElement, ElementKind, NodeMark};

use super::format::{
    artifact_check, format_source, header_text, plans, protocol_addresses, HeaderSlots,
    HEADER_RUST, HEADER_TS, RULES_ID,
};
use super::naming::verify_protocol;
use super::paths::Language;
use super::ApiError;
use super::{api_ref, api_ref_of, display, findings, load_contracts, meta, reexport_aliases_of};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-mod-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 元素构造器（`api` 三态与 `entry` 原文直传——派生是 `paths` 的被测行为）。
fn element(fqn: &str, paths: &[&str], entry: Option<&str>, api: Option<&str>) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: api.map(str::to_owned),
        entry: entry.map(str::to_owned),
        path: paths.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: BTreeMap::new(),
        model_file: ".dev-team/architecture/models/App.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    }
}

/// 一份最小 TS 协议（导出 `load` + 类型 `Thing`）。
const TS_PROTOCOL: &str = "export declare function load(): Promise<string>;\n\
                           export interface Thing { id: string }\n";

// ---------------------------------------------------------------------------
// meta：摘要源 = format 头注释常量 + 规则标识（D-3）
// ---------------------------------------------------------------------------

/// 正向：`meta()` 的 `tool_version` 是包版本、`common_digest` 是 `sha256:<hex>` 且两次
/// 调用逐字相等（摘要源稳定）；摘要源指向 `api/format.rs` 的规则资产（`common.json` 已
/// 随渲染器退役）。
#[test]
fn meta摘要源是format规则资产() {
    let first = meta();
    let second = meta();
    assert_eq!(first, second, "`meta()` 两次调用逐字相等");
    assert_eq!(first.tool_version, env!("CARGO_PKG_VERSION"), "包版本");
    assert!(
        first.common_digest.starts_with("sha256:"),
        "摘要带 `sha256:` 前缀：{}",
        first.common_digest
    );
    assert_eq!(
        first.common_digest.len(),
        "sha256:".len() + 64,
        "摘要体是 64 位十六进制：{}",
        first.common_digest
    );

    let source = include_str!("mod.rs");
    for (label, needle) in [
        ("规则标识", "format::RULES_ID"),
        ("Rust 头注释常量", "format::HEADER_RUST"),
        ("TS 头注释常量", "format::HEADER_TS"),
    ] {
        assert!(
            source.contains(needle),
            "摘要源取 `{label}`（`{needle}` 在案）"
        );
    }
    assert!(
        !source.lines().any(|line| {
            let code = line.trim_start();
            !code.starts_with("//") && code.contains("common.json")
        }),
        "`api/common.json` 随渲染器退役（摘要源不再读它）"
    );
}

// ---------------------------------------------------------------------------
// load_contracts：协议声明集 / 协议地址 / 实现导出集 / 文档存在性 / 接线事实
// ---------------------------------------------------------------------------

/// 正向：协议在盘的 TS 元素 → `protocols` / `protocol_rel` / `symbols` / `wired` 四表
/// 各得一条；协议文件的 `export declare` 不进实现导出集（双集合互不重叠）。
#[test]
fn load_contracts读协议声明集与实现导出集() {
    let temp = TempDir::new("load-contracts");
    let fqn = "App.Core.Alpha";
    temp.write("src/alpha/index.ts", TS_PROTOCOL);
    temp.write("src/alpha/index.i.ts", TS_PROTOCOL);
    let elements = [element(
        fqn,
        &["src/alpha/"],
        Some("src/alpha/index.ts"),
        None,
    )];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.protocol_rel.get(fqn).map(String::as_str),
        Some("src/alpha/index.i.ts"),
        "协议地址由 `entry` 派生（入口同级 `<主干>.i.ts`）"
    );
    let protocol = snapshot.protocols.get(fqn).expect("协议声明集在案");
    let mut names = protocol.names();
    names.sort();
    assert!(
        names.contains(&"load".to_owned()) && names.contains(&"Thing".to_owned()),
        "协议声明集含 op 与 type：{names:?}"
    );
    let symbols = snapshot.symbols.get(fqn).expect("实现导出集在案");
    assert!(
        symbols.iter().all(|symbol| !symbol.file.ends_with(".i.ts")),
        "实现导出集排除协议文件：{:?}",
        symbols
            .iter()
            .map(|symbol| symbol.file.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        snapshot.wired.get(fqn).copied(),
        Some(false),
        "入口无 `import type * as _api` ⇒ 未接线（S1）"
    );
    assert_eq!(
        snapshot.doc_present.get(fqn).copied(),
        Some(false),
        "派生文档不在盘"
    );
}

/// 边界：`path` 空 / 协议地址派生不出（`api = "none"`）/ 协议文件不在盘 → `protocols`
/// 与 `protocol_rel` 零该元素（缺口由 `apiMissing` 判据报，不在装载面造半真条目）。
#[test]
fn load_contracts跳过无协议地址与缺盘元素() {
    let temp = TempDir::new("load-contracts-skip");
    let blank = "App.Core.Blank";
    let missing = "App.Core.Missing";
    let container = "App.Core";
    temp.write(
        "src/missing/index.ts",
        "export function go(): string { return ''; }\n",
    );
    let elements = [
        element(container, &[], None, Some("none")),
        element(
            blank,
            &["src/blank/"],
            Some("src/blank/index.ts"),
            Some("none"),
        ),
        element(
            missing,
            &["src/missing/"],
            Some("src/missing/index.ts"),
            None,
        ),
    ];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    for fqn in [container, blank, missing] {
        assert!(
            !snapshot.protocols.contains_key(fqn),
            "{fqn} 无在盘协议 ⇒ 不进协议声明集"
        );
        assert!(
            !snapshot.protocol_rel.contains_key(fqn),
            "{fqn} 无在盘协议 ⇒ 不进协议地址表"
        );
    }
    assert!(
        snapshot.symbols.contains_key(missing),
        "实现导出集照常取（协议缺席不影响代码侧事实）"
    );
    // D-12：协议装载清单由收录集单点 `format::addresses_of` 的 `fqn → ProtocolAddress`
    // 表驱动（纯函数零读模型，合成 elements 夹具照常）——地址在收录集而文件不在盘 ⇒
    // 不进 `protocols` / `protocol_rel`。
    let addresses = super::format::addresses_of(temp.root(), &elements);
    assert!(
        addresses.iter().any(|address| address.fqn == missing),
        "缺盘元素的地址仍在收录集（`apiMissing` 判据的事）：{addresses:?}"
    );
    assert!(
        addresses.iter().all(|address| address.fqn != blank),
        "`api = \"none\"` 不入收录集"
    );
}

/// 异常（语法错停摆）：协议文件语法坏 ⇒ `Err(ApiError::Syntax)`（不产半真快照）。
#[test]
fn load_contracts协议语法错停摆() {
    let temp = TempDir::new("load-contracts-syntax");
    let fqn = "App.Core.Broken";
    temp.write(
        "src/broken/index.ts",
        "export function go(): string { return ''; }\n",
    );
    temp.write("src/broken/index.i.ts", "export declare function (\n");
    let elements = [element(
        fqn,
        &["src/broken/"],
        Some("src/broken/index.ts"),
        None,
    )];

    let error = load_contracts(temp.root(), &elements).expect_err("语法错 MUST Err");
    assert!(
        matches!(error, super::ApiError::Syntax(_)),
        "语法错归 `ApiError::Syntax`：{error:?}"
    );
}

// ---------------------------------------------------------------------------
// load_contracts：D-8 已接线元素的协议类型声明并入实现导出集
// ---------------------------------------------------------------------------

/// 正向（D-8 · 已接线 Rust）：入口有 `#[path = "….i.rs"] mod _api;` ⇒ `wired = true`，
/// 协议声明集里的**非 Function** 类型（`pub struct/enum/type`）并入实现导出集（实现侧
/// 不重复声明同名类型，否则 `apiUnfulfilled` 全量误报）；`pub trait Ops` 方法 / 见证 /
/// 常量不并入（协议不自证）。
#[test]
fn load_contracts_d8已接线rust并入协议类型() {
    let temp = TempDir::new("load-contracts-d8-rust");
    let fqn = "App.Core.Archi";
    temp.write(
        "src/lib.rs",
        "#[path = \"lib.i.rs\"]\nmod _api;\npub use _api::*;\npub fn load() -> Item {\n    Item { id: 0 }\n}\n",
    );
    temp.write(
        "src/lib.i.rs",
        "pub trait Ops {\n\
         \x20   fn load() -> Item;\n\
         \x20   fn save(item: Item) -> bool;\n\
         }\n\
         pub struct Item {\n\
         \x20   pub id: u32,\n\
         }\n\
         pub enum Mode {\n\
         \x20   Fast,\n\
         }\n\
         pub type Alias = u32;\n\
         pub const LIMIT: u32 = 1;\n\
         impl Ops for () {\n\
         \x20   fn load() -> Item {\n\
         \x20       super::load()\n\
         \x20   }\n\
         \x20   fn save(item: Item) -> bool {\n\
         \x20       item.id == 0\n\
         \x20   }\n\
         }\n",
    );
    let elements = [element(fqn, &["src/"], Some("src/lib.rs"), None)];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.wired.get(fqn).copied(),
        Some(true),
        "入口 `#[path = \"lib.i.rs\"] mod _api;` ⇒ 已接线"
    );
    assert_eq!(
        snapshot.protocol_rel.get(fqn).map(String::as_str),
        Some("src/lib.i.rs"),
        "协议地址由 `entry` 派生（入口同级 `<主干>.i.rs`）"
    );
    let protocol = snapshot.protocols.get(fqn).expect("协议声明集在案");
    assert!(protocol.witnessed, "`impl Ops for ()` 见证在案");

    let symbols = snapshot.symbols.get(fqn).expect("实现导出集在案");
    for (name, kind) in [
        ("Item", super::extract::ApiSymbolKind::Type),
        ("Mode", super::extract::ApiSymbolKind::Enum),
        ("Alias", super::extract::ApiSymbolKind::Type),
    ] {
        let found = symbols
            .iter()
            .find(|symbol| symbol.name == name)
            .unwrap_or_else(|| {
                panic!("已接线元素的协议类型 `{name}` MUST 并入实现导出集：{symbols:?}")
            });
        assert_eq!(found.kind, kind, "`{name}` 形态随协议声明");
        assert_eq!(found.file, "src/lib.i.rs", "`{name}` 指回协议文件");
    }
    assert!(
        !symbols.iter().any(|symbol| {
            symbol.kind == super::extract::ApiSymbolKind::Function && symbol.file == "src/lib.i.rs"
        }),
        "`pub trait Ops` 方法 MUST NOT 并入（协议不自证）：{symbols:?}"
    );
    for absent in ["Ops", "save", "LIMIT"] {
        assert!(
            !symbols.iter().any(|symbol| symbol.name == absent),
            "`{absent}` MUST NOT 进实现导出集：{symbols:?}"
        );
    }
    assert_eq!(
        symbols
            .iter()
            .filter(|symbol| symbol.name == "load")
            .count(),
        1,
        "实现侧 `pub fn load` 恰一条（协议方法不并出副本）"
    );
}

/// 正向（D-8 · 已接线 TS）：入口有 `import type * as _api` ⇒ `wired = true`，协议声明
/// 集的 `export interface/type` / `export declare class` 并入实现导出集；`export declare
/// function` / `const`（Function）不并入。
#[test]
fn load_contracts_d8已接线ts并入协议类型() {
    let temp = TempDir::new("load-contracts-d8-ts");
    let fqn = "Desktop.Views.Alpha";
    temp.write(
        "src/alpha/index.ts",
        "import type * as _api from './index.i';\n\
         export function load(): string {\n\
         \x20   return '';\n\
         }\n\
         const folded = load satisfies typeof _api.load;\n",
    );
    temp.write(
        "src/alpha/index.i.ts",
        "export declare function load(): Promise<string>;\n\
         export declare const version: string;\n\
         export declare class Store {\n\
         \x20   public get(): string;\n\
         \x20   constructor();\n\
         }\n\
         export interface Thing {\n\
         \x20   id: string\n\
         }\n\
         export type Id = string;\n",
    );
    let elements = [element(
        fqn,
        &["src/alpha/"],
        Some("src/alpha/index.ts"),
        None,
    )];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.wired.get(fqn).copied(),
        Some(true),
        "入口 `import type * as _api` ⇒ 已接线"
    );
    let protocol = snapshot.protocols.get(fqn).expect("协议声明集在案");
    assert!(
        protocol.witnessed,
        "实现入口 `<名> satisfies typeof _api.<名>` 见证在案"
    );

    let symbols = snapshot.symbols.get(fqn).expect("实现导出集在案");
    for name in ["Store", "Thing", "Id"] {
        let found = symbols
            .iter()
            .find(|symbol| symbol.name == name)
            .unwrap_or_else(|| {
                panic!("已接线 TS 元素的协议类型 `{name}` MUST 并入实现导出集：{symbols:?}")
            });
        assert_ne!(
            found.kind,
            super::extract::ApiSymbolKind::Function,
            "`{name}` 为非 Function 协议类型"
        );
        assert_eq!(found.file, "src/alpha/index.i.ts", "`{name}` 指回协议文件");
    }
    assert!(
        !symbols.iter().any(|symbol| {
            symbol.kind == super::extract::ApiSymbolKind::Function
                && symbol.file == "src/alpha/index.i.ts"
        }),
        "`export declare function/const`（Function）MUST NOT 并入：{symbols:?}"
    );
    assert!(
        !symbols.iter().any(|symbol| symbol.name == "version"),
        "协议常量 MUST NOT 并入实现导出集：{symbols:?}"
    );
    assert_eq!(
        symbols
            .iter()
            .filter(|symbol| symbol.name == "load")
            .count(),
        1,
        "实现侧 `export function load` 恰一条（协议声明不并出副本）"
    );
}

/// 正向（S3）：TS 实现入口写 `export const Store: typeof _api.Store = class { … }` ⇒
/// `constructor_claimed = true`（类值侧认领）；S3 认领不置 S2 位（`satisfies` 才是 S2）。
#[test]
fn load_contracts_ts入口构造面认领() {
    let temp = TempDir::new("load-contracts-s3");
    let fqn = "Desktop.Views.Beta";
    temp.write(
        "src/beta/index.ts",
        "import type * as _api from './index.i';\n\
         export const Store: typeof _api.Store = class {\n\
         \x20   public get(): string {\n\
         \x20       return '';\n\
         \x20   }\n\
         };\n",
    );
    temp.write(
        "src/beta/index.i.ts",
        "export declare class Store {\n\
         \x20   public get(): string;\n\
         \x20   constructor();\n\
         }\n",
    );
    let elements = [element(
        fqn,
        &["src/beta/"],
        Some("src/beta/index.ts"),
        None,
    )];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let protocol = snapshot.protocols.get(fqn).expect("协议声明集在案");
    assert!(
        protocol.constructor_claimed,
        "入口 `export const Store: typeof _api.Store = class {{…}}` ⇒ S3 认领在案"
    );
    assert!(
        !protocol.witnessed,
        "S3 认领不置 S2 见证位（`satisfies typeof _api.x` 才是 S2）"
    );
}

/// 边界（D-8）：未接线元素（无 S1 接线事实）的协议类型**不**进实现导出集（导出集与声明集
/// 各算各的）；`wired` 是逐元素布尔事实。
#[test]
fn load_contracts_d8未接线不并入与wired逐元素() {
    let temp = TempDir::new("load-contracts-d8-boundary");
    let wired = "App.Core.Wired";
    let plain = "App.Core.Plain";
    temp.write(
        "src/wired/lib.rs",
        "#[path = \"lib.i.rs\"]\nmod _api;\npub use _api::*;\n",
    );
    temp.write("src/wired/lib.i.rs", "pub struct Shared;\n");
    temp.write(
        "src/plain/lib.rs",
        "pub fn go() -> String {\n    String::new()\n}\n",
    );
    temp.write("src/plain/lib.i.rs", "pub struct PlainOnly;\n");
    let elements = [
        element(wired, &["src/wired/"], Some("src/wired/lib.rs"), None),
        element(plain, &["src/plain/"], Some("src/plain/lib.rs"), None),
    ];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.wired.get(wired).copied(),
        Some(true),
        "Wired：接线事实为真"
    );
    assert_eq!(
        snapshot.wired.get(plain).copied(),
        Some(false),
        "Plain：无接线事实"
    );
    assert!(
        snapshot
            .symbols
            .get(wired)
            .is_some_and(|symbols| symbols.iter().any(|symbol| symbol.name == "Shared")),
        "已接线：协议类型并入实现导出集"
    );
    assert!(
        !snapshot
            .symbols
            .get(plain)
            .is_some_and(|symbols| symbols.iter().any(|symbol| symbol.name == "PlainOnly")),
        "未接线：协议类型 MUST NOT 并入实现导出集"
    );
    assert!(
        snapshot
            .protocols
            .get(plain)
            .is_some_and(|protocol| protocol.names().contains(&"PlainOnly".to_owned())),
        "未接线：协议声明集照算（两集合各算各的）"
    );
}

// ---------------------------------------------------------------------------
// api_ref / api_ref_of：两字段（在盘才给串）
// ---------------------------------------------------------------------------

/// 正向：`contractPath` / `apiPath` 各在**在盘**时给串（repo 相对 POSIX）；不在盘给
/// `None`——投影只报文件在案事实，不预测路径。
#[test]
fn api_ref两字段在盘才给串() {
    let temp = TempDir::new("api-ref");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    temp.write("src/alpha/index.ts", TS_PROTOCOL);

    let before = api_ref_of(temp.root(), &probe);
    assert_eq!(
        before.contract_path, None,
        "文档不在盘 ⇒ `contractPath` 为 None"
    );
    assert_eq!(before.api_path, None, "协议不在盘 ⇒ `apiPath` 为 None");

    temp.write("src/alpha/index.i.ts", TS_PROTOCOL);
    temp.write(
        ".dev-team/architecture/models/App/Core/Alpha.md",
        "# Alpha\n",
    );
    let after = api_ref_of(temp.root(), &probe);
    assert_eq!(
        after.contract_path.as_deref(),
        Some(".dev-team/architecture/models/App/Core/Alpha.md"),
        "文档在盘 ⇒ `contractPath` 给 repo 相对串"
    );
    assert_eq!(
        after.api_path.as_deref(),
        Some("src/alpha/index.i.ts"),
        "协议在盘 ⇒ `apiPath` 给 repo 相对串"
    );
}

/// 边界：`api_ref`（FQN 形态入口）对不在模型里的 FQN 只投影在盘文档（`apiPath` 恒
/// `None`）——不 panic、不造路径；同 FQN 的元素形态入口与它同值。
#[test]
fn api_ref元素缺席只投影文档() {
    let temp = TempDir::new("api-ref-absent");
    temp.write(
        ".dev-team/architecture/models/App/Core/Ghost.md",
        "# Ghost\n",
    );
    let absent = api_ref(temp.root(), "App.Core.Ghost");
    assert_eq!(
        absent.contract_path.as_deref(),
        Some(".dev-team/architecture/models/App/Core/Ghost.md"),
        "在盘文档照常投影"
    );
    assert_eq!(absent.api_path, None, "元素缺席 ⇒ 无协议地址可投影");

    let probe = element("App.Core.Ghost", &["src/ghost/"], None, Some("none"));
    assert_eq!(
        api_ref_of(temp.root(), &probe).api_path,
        None,
        "`api = \"none\"` ⇒ 无协议地址"
    );
}

/// 异常（旧字段离场）：`ArchiApiRef` 线面恰 `contractPath` / `apiPath` 两键（camelCase）；
/// 输出与源码零 `status` / `schema_path` / `generated_path`。
#[test]
fn api_ref旧字段零命中() {
    let temp = TempDir::new("api-ref-old-fields");
    let probe = element(
        "App.Core.Alpha",
        &["src/alpha/"],
        Some("src/alpha/index.ts"),
        None,
    );
    temp.write("src/alpha/index.ts", TS_PROTOCOL);
    temp.write("src/alpha/index.i.ts", TS_PROTOCOL);

    let value = serde_json::to_value(api_ref_of(temp.root(), &probe)).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["contractPath", "apiPath"],
        "两字段声明序（无 `status`）"
    );
    for retired in ["status", "schemaPath", "generatedPath"] {
        assert!(
            !value.as_object().expect("对象").contains_key(retired),
            "输出零旧字段 `{retired}`：{value}"
        );
    }

    let probe_of = include_str!("mod.rs");
    for retired in ["generated_path", "schema_path", "pub status"] {
        assert!(
            !probe_of.contains(retired),
            "`api/mod.rs` 源码零旧字段 `{retired}`"
        );
    }
    let dto_source = include_str!("../dto.rs");
    for retired in ["pub status", "schema_path", "generated_path"] {
        assert!(
            !dto_source.contains(retired),
            "`dto.rs` 源码零旧字段 `{retired}`"
        );
    }
}

// ---------------------------------------------------------------------------
// reexport_aliases_of：祖先协议的一跳别名
// ---------------------------------------------------------------------------

/// 正向：祖先协议里的 `export type { Thing as Alias } from './y.i'` 且 `Thing` 属于本
/// 元素（本元素协议声明面或实现导出面）⇒ `{ name, element: 祖先, alias }` 一条；无别名
/// 的 reexport 与不属于本元素的别名都不成条目。
#[test]
fn reexport_aliases_of祖先协议别名一跳() {
    let temp = TempDir::new("reexport-aliases");
    let parent = "App.Core";
    let child = "App.Core.Alpha";
    temp.write(
        "src/index.i.ts",
        "export type { Thing as Alias } from './alpha/index.i';\n\
         export type { Other as NotMine } from './alpha/index.i';\n\
         export type { Thing } from './alpha/index.i';\n",
    );
    temp.write("src/alpha/index.ts", TS_PROTOCOL);
    temp.write("src/alpha/index.i.ts", TS_PROTOCOL);
    let elements = [
        element(parent, &["src/"], Some("src/index.ts"), None),
        element(child, &["src/alpha/"], Some("src/alpha/index.ts"), None),
    ];

    let aliases = reexport_aliases_of(temp.root(), &elements, child);
    assert_eq!(
        aliases
            .iter()
            .map(|alias| (
                alias.name.as_str(),
                alias.element.as_str(),
                alias.alias.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![("Thing", parent, "Alias")],
        "一跳别名才成条目（`Thing` 属本元素，`Other` 不属）"
    );
}

// ---------------------------------------------------------------------------
// display / findings
// ---------------------------------------------------------------------------

/// 正向：`display` 剥 root 前缀、`\` → `/`、去前导 `./`（跨 crate 唯一单点）。
#[test]
fn display路径归一() {
    let root = Path::new("/ws");
    assert_eq!(
        display(root, Path::new("/ws/crates/core/archi/src/lib.rs")),
        "crates/core/archi/src/lib.rs",
        "剥 root 前缀"
    );
    assert_eq!(
        display(root, Path::new("/ws/./views\\x.tsx")),
        "views/x.tsx",
        "反斜杠归一 + 去前导 `./`"
    );
    assert_eq!(
        display(root, Path::new("/elsewhere/x.ts")),
        "/elsewhere/x.ts",
        "不在 root 下的路径原样（不 panic）"
    );
}

/// 正向（装配单点）：`findings` 一次装载 → `check` → 按 `(kind, element, target)` 稳定
/// 排序；同一输入两次调用逐字相等（模型目录缺席 ⇒ 空表 ⇒ 零 finding）。
#[test]
fn findings装配单点与稳定排序() {
    let temp = TempDir::new("findings");
    let facts = crate::drift::fact::ElementFacts::default();
    let first = findings(temp.root(), &[], &[], &facts).expect("装配应成功");
    assert!(first.is_empty(), "空元素表 ⇒ 零 finding：{first:?}");
    let second = findings(temp.root(), &[], &[], &facts).expect("装配应成功");
    assert_eq!(first, second, "同一输入两次调用逐字相等");

    let fqn = "App.Core.Alpha";
    let elements = [element(fqn, &["src/alpha/"], None, Some("none"))];
    let empty = Vec::new();
    let built = findings(temp.root(), &elements, &empty, &facts).expect("装配应成功");
    let mut keys: Vec<(String, String)> = built
        .iter()
        .map(|finding| {
            (
                finding.kind.as_str().to_owned(),
                finding.element.clone().unwrap_or_default(),
            )
        })
        .collect();
    let sorted = {
        let mut copy = keys.clone();
        copy.sort();
        copy
    };
    assert_eq!(keys, sorted, "输出按 (kind, element, target) 稳定排序");
    keys.dedup();
}

// ---------------------------------------------------------------------------
// api::format：收录集单点 / 规则管道 / 应写集 / 两列对账（C4）
// ---------------------------------------------------------------------------

/// 落模型：把夹具源**按元素拆分**为每元素一份
/// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（关系归其 `from` 元素的文件）——
/// 本变更的「文件即身份」形态；调用点的源文本形态零改。
fn write_model(temp: &TempDir, source: &str) {
    for (fqn, body) in split_model_source(source) {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn.as_str());
        let mut relative = String::from(".dev-team/architecture/models");
        for segment in &segments[..segments.len().saturating_sub(1)] {
            relative.push('/');
            relative.push_str(segment);
        }
        relative.push('/');
        relative.push_str(leaf);
        relative.push_str(".toml");
        temp.write(&relative, &body);
    }
}

/// 把一份（可能多元素的）模型源拆成 `(FQN, 该元素文件全文)` 清单。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.\"") {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let fqn = rest.split('"').next().unwrap_or_default().to_owned();
            let mut body = String::from("[element.\"");
            body.push_str(&fqn);
            body.push_str("\"]");
            body.push(char::from(10));
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((
                String::new(),
                String::from("[[relation]]")
                    + "
",
            ));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push(char::from(10));
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = \"") {
                from.push_str(rest.split('"').next().unwrap_or_default());
            }
            body.push_str(line);
            body.push(char::from(10));
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push(char::from(10));
            element_body.push_str(&body);
        }
    }
    elements
}

/// 正向：省略 `api` + `entry` 可用 ⇒ 派生 `<入口目录>/<入口主干>.i.<ext>`；显式 `api`
/// ⇒ 归一后的该路径；收录集按 `rel` 去重排序、`rel` 经 `display` 同源，槽位同出一趟。
#[test]
fn protocol_addresses收录集显式与派生() {
    let temp = TempDir::new("protocol-addresses");
    write_model(
        &temp,
        concat!(
            "[element.\"Alpha\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/alpha/\"]\n",
            "entry = \"src/alpha/index.ts\"\n\n",
            "[element.\"Beta\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/beta/\"]\n",
            "api = \"./src/beta/custom.i.ts\"\n",
        ),
    );

    let addresses = protocol_addresses(temp.root()).expect("收录集应成功");
    assert_eq!(addresses.len(), 2, "两元素各一条：{addresses:?}");
    assert_eq!(
        addresses[0].fqn, "Alpha",
        "按 rel 排序：src/alpha < src/beta"
    );
    assert_eq!(
        addresses[0].rel, "src/alpha/index.i.ts",
        "省略 api ⇒ 由 entry 派生 `<入口目录>/<入口主干>.i.<ext>`"
    );
    assert_eq!(
        addresses[0].slots.entry, "src/alpha/index.ts",
        "槽位 entry 取显式入口"
    );
    assert_eq!(addresses[0].slots.stem, "index", "槽位 stem 取入口主干");
    assert_eq!(
        addresses[0].slots.language,
        Language::TypeScript,
        "槽位语言按扩展名判定"
    );
    assert_eq!(addresses[1].fqn, "Beta");
    assert_eq!(
        addresses[1].rel, "src/beta/custom.i.ts",
        "显式 api 归一（剥 ./、POSIX）"
    );
    assert_eq!(
        addresses[1].slots.entry, "src/beta/custom.i.ts",
        "无 entry 时槽位入口取协议地址自身"
    );
    assert_eq!(
        addresses[1].slots.stem, "custom",
        "槽位 stem 取协议地址主干"
    );
    for address in &addresses {
        assert_eq!(
            address.rel,
            display(temp.root(), &address.path),
            "rel 经 display 同源：{address:?}"
        );
        assert_eq!(
            address.path,
            temp.root().join(&address.rel),
            "path 锚 root：{address:?}"
        );
        assert_eq!(address.slots.fqn, address.fqn, "槽位 fqn 同源");
    }
}

/// 边界：`path` 空 / `api = "none"` / 无 `entry` 派生不出 ⇒ 零出现；空模型 ⇒ `[]`。
#[test]
fn protocol_addresses跳过无地址与空模型() {
    let temp = TempDir::new("protocol-addresses-skip");
    assert!(
        protocol_addresses(temp.root())
            .expect("空模型应成功")
            .is_empty(),
        "空模型 ⇒ 空收录集"
    );

    write_model(
        &temp,
        concat!(
            "[element.\"Container\"]\n",
            "kind = \"package\"\n",
            "path = []\n\n",
            "[element.\"Disabled\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/disabled/\"]\n",
            "api = \"none\"\n",
            "entry = \"src/disabled/index.ts\"\n\n",
            "[element.\"Undeclared\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/undeclared/\"]\n",
        ),
    );
    let addresses = protocol_addresses(temp.root()).expect("收录集应成功");
    assert!(
        addresses.is_empty(),
        "path 空 / api=none / 无 entry 派生不出 ⇒ 零出现：{addresses:?}"
    );
}

/// 异常：模型结构错 ⇒ `Err(ApiError::Element)`（不 panic、不返回半截收录集）。
#[test]
fn protocol_addresses坏模型即err() {
    let temp = TempDir::new("protocol-addresses-bad");
    write_model(
        &temp,
        "[element.\"Broken\"]\nkind = \"module\"\npath = [\"src/broken/\"]\napi = \"declared\"\n",
    );
    let error = protocol_addresses(temp.root()).expect_err("模型结构错应 Err");
    assert!(
        matches!(error, ApiError::Element(_)),
        "结构错归 `ApiError::Element`：{error:?}"
    );
}

/// 正向（D-12 纯核心）：`addresses_of` 零读模型——合成 elements 夹具照常命中显式与派生
/// 地址：省略 `api` + `entry` 可用 ⇒ 派生地址；显式 `api` ⇒ 归一后地址；`rel` 经
/// `display` 同源；按 `rel` 去重排序；`protocol_addresses` = `elements_of` + `addresses_of`
/// （行为不变）；坏模型仍 `ApiError::Element`。
#[test]
fn addresses_of纯核心命中显式与派生地址() {
    let temp = TempDir::new("addresses-of");
    let elements = vec![
        element("App.Beta", &["src/beta/"], Some("src/beta/index.ts"), None),
        element(
            "App.Alpha",
            &["src/alpha/"],
            Some("src/alpha/index.ts"),
            None,
        ),
        element(
            "App.OnlyApi",
            &["src/only/"],
            None,
            Some("./src/only/custom.i.ts"),
        ),
        // 同 rel 两元素 ⇒ 去重一条（排序后保留首个 fqn）
        element("App.DupB", &["shared/"], Some("shared/lib.rs"), None),
        element("App.DupA", &["shared/"], Some("shared/lib.rs"), None),
    ];
    let addresses = super::format::addresses_of(temp.root(), &elements);
    let pairs: Vec<(&str, &str)> = addresses
        .iter()
        .map(|address| (address.fqn.as_str(), address.rel.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("App.DupA", "shared/lib.i.rs"),
            ("App.Alpha", "src/alpha/index.i.ts"),
            ("App.Beta", "src/beta/index.i.ts"),
            ("App.OnlyApi", "src/only/custom.i.ts"),
        ],
        "显式与派生地址皆命中、按 rel 排序、同 rel 去重"
    );
    for address in &addresses {
        assert_eq!(
            address.rel,
            display(temp.root(), &address.path),
            "`rel` 经 `display` 同源：{address:?}"
        );
        assert_eq!(
            address.path,
            temp.root().join(&address.rel),
            "`path` 锚 root：{address:?}"
        );
    }
    assert_eq!(
        addresses[3].slots.entry, "src/only/custom.i.ts",
        "显式 api 无 entry ⇒ 槽位入口取协议地址自身"
    );
    assert_eq!(
        addresses[3].slots.language,
        Language::TypeScript,
        "槽位语言按扩展名判定"
    );

    // 行为不变：`protocol_addresses` = `elements_of` + `addresses_of`（同输入同输出）
    write_model(
        &temp,
        concat!(
            "[element.\"Alpha\"]\nkind = \"module\"\npath = [\"src/alpha/\"]\nentry = \"src/alpha/index.ts\"\n\n",
            "[element.\"Beta\"]\nkind = \"module\"\npath = [\"src/beta/\"]\nentry = \"src/beta/index.ts\"\n\n",
            "[element.\"OnlyApi\"]\nkind = \"module\"\npath = [\"src/only/\"]\napi = \"./src/only/custom.i.ts\"\n",
        ),
    );
    let model_elements =
        super::elements_of(temp.root()).expect("模型元素表应可读（纯核心零读模型不在此）");
    assert_eq!(
        protocol_addresses(temp.root()).expect("收录集应成功"),
        super::format::addresses_of(temp.root(), &model_elements),
        "`protocol_addresses` = `elements_of` + `addresses_of`（行为不变）"
    );

    // 坏模型仍 `ApiError::Element`
    let bad = TempDir::new("addresses-of-bad");
    write_model(
        &bad,
        "[element.\"Broken\"]\nkind = \"module\"\npath = [\"src/broken/\"]\napi = \"declared\"\n",
    );
    let error = super::elements_of(bad.root()).expect_err("模型结构错应 Err");
    assert!(
        matches!(error, ApiError::Element(_)),
        "坏模型仍归 `ApiError::Element`：{error:?}"
    );
}

/// 边界（D-12 跳过面）：`path` 空 / `api = "none"` / 派生不出 / 空 elements ⇒ 零出现；
/// `elements.is_empty()` ⇒ 表空 ⇒ 零装载（`load_contracts` 五表皆空——盘上协议文件不读）。
#[test]
fn addresses_of跳过面与空元素零装载() {
    let temp = TempDir::new("addresses-of-skip");
    let elements = vec![
        element("App.Container", &[], Some("src/container/index.ts"), None),
        element(
            "App.Disabled",
            &["src/disabled/"],
            Some("src/disabled/index.ts"),
            Some("none"),
        ),
        element("App.NoEntry", &["src/noentry/"], None, None),
    ];
    assert!(
        super::format::addresses_of(temp.root(), &elements).is_empty(),
        "path 空 / api=none / 派生不出 ⇒ 零出现"
    );
    assert!(
        super::format::addresses_of(temp.root(), &[]).is_empty(),
        "空 elements ⇒ 零出现"
    );

    // 表空 ⇒ 零装载：盘上即便有协议文件也不读（五表皆为空）
    temp.write("src/anything/lib.i.ts", TS_PROTOCOL);
    let snapshot = load_contracts(temp.root(), &[]).expect("空元素装载应成功");
    assert!(snapshot.protocols.is_empty(), "protocols 空");
    assert!(snapshot.protocol_rel.is_empty(), "protocol_rel 空");
    assert!(snapshot.symbols.is_empty(), "symbols 空");
    assert!(snapshot.doc_present.is_empty(), "doc_present 空");
    assert!(snapshot.wired.is_empty(), "wired 空");
}

/// 正向 / 异常（D-12 单点接线）：`load_contracts` 经 `addresses_of` 表驱动——表内且在盘
/// 才读协议文件；地址在收录集而文件不在盘 ⇒ 不进 `protocols` / `protocol_rel`；不在收录
/// 集（`path` 空）而文件在盘 ⇒ 同样零装载。源码自证：`load_contracts` 零 `paths::api_rel`
/// 调用；`check.rs` 两闸射程 = `input.protocols`（零第二份遍历）。
#[test]
fn addresses_of单点接线_load_contracts表驱动与两闸同源() {
    let temp = TempDir::new("addresses-of-single");
    let declared = "App.Core.Declared";
    let missing = "App.Core.Missing";
    let outside = "App.Core.Outside";
    temp.write("src/declared/index.i.ts", TS_PROTOCOL);
    temp.write("src/declared/index.ts", TS_PROTOCOL);
    temp.write("src/missing/index.ts", TS_PROTOCOL);
    temp.write("src/outside/index.i.ts", TS_PROTOCOL);
    let elements = vec![
        element(
            declared,
            &["src/declared/"],
            Some("src/declared/index.ts"),
            None,
        ),
        element(
            missing,
            &["src/missing/"],
            Some("src/missing/index.ts"),
            None,
        ),
        element(outside, &[], Some("src/outside/index.ts"), None),
    ];

    let addresses = super::format::addresses_of(temp.root(), &elements);
    assert!(
        addresses.iter().any(|address| address.fqn == declared),
        "表内且在盘：{addresses:?}"
    );
    assert!(
        addresses.iter().any(|address| address.fqn == missing),
        "地址在收录集（文件缺盘仍在表内）：{addresses:?}"
    );
    assert!(
        addresses.iter().all(|address| address.fqn != outside),
        "`path` 空不入收录集：{addresses:?}"
    );

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert!(
        snapshot.protocols.contains_key(declared) && snapshot.protocol_rel.contains_key(declared),
        "表内且在盘 ⇒ 进协议声明集与地址表"
    );
    for fqn in [missing, outside] {
        assert!(
            !snapshot.protocols.contains_key(fqn),
            "{fqn} 不进协议声明集（缺盘 / 非收录集）"
        );
        assert!(
            !snapshot.protocol_rel.contains_key(fqn),
            "{fqn} 不进协议地址表（缺盘 / 非收录集）"
        );
    }

    // 源码自证（D-12）：`load_contracts` 的表只来自 `format::addresses_of`
    let mod_source = include_str!("mod.rs");
    let start = mod_source
        .find("pub fn load_contracts(")
        .expect("load_contracts 在案");
    let rest = &mod_source[start..];
    let end = rest.find("\n}\n").expect("load_contracts 函数体应闭合");
    let body = &rest[..end];
    assert!(
        body.contains("format::addresses_of("),
        "协议装载清单由 `format::addresses_of` 表驱动"
    );
    assert!(
        !body.contains("paths::api_rel("),
        "`load_contracts` 零 `paths::api_rel` 调用（D-12）"
    );
    assert!(
        !body.contains("protocol_addresses("),
        "零第二次收录集遍历（不重读模型）"
    );

    let check_source = include_str!("check.rs");
    for forbidden in ["protocol_addresses(", "addresses_of(", "elements_of("] {
        assert!(
            !check_source.contains(forbidden),
            "`check.rs` 零第二份收录集遍历：`{forbidden}`"
        );
    }
    assert!(
        check_source.matches("input.protocols.get(").count() >= 2,
        "两闸射程只读 `input.protocols`（构造恒等收录集 ∩ 在盘）"
    );
}

/// 正向：无标记 ⇒ 最前 prepend 一块 + 空行；有标记 ⇒ 整段替换（含两行标记）。
#[test]
fn format_source无标记prepend有标记替换() {
    let plain = "pub trait Ops { fn a(); }\n";
    let formatted = format_source(plain).expect("无标记应成功");
    assert_eq!(
        formatted,
        format!("{}\n\n{plain}", HEADER_RUST),
        "无标记 ⇒ 最前 prepend 一块 + 空行"
    );

    let marked = "// >>> archi-protocol-header\n// 旧内容\n// <<<\npub trait Ops { fn a(); }\n";
    let replaced = format_source(marked).expect("有标记应成功");
    assert_eq!(
        replaced,
        format!("{}\npub trait Ops {{ fn a(); }}\n", HEADER_RUST),
        "有标记 ⇒ 整段替换（含两行标记）"
    );
}

/// 边界：对已格式化文本再跑一次 ⇒ 逐字节相等（幂等）。
#[test]
fn format_source幂等() {
    let once = format_source("pub struct Thing;\n").expect("首次应成功");
    let twice = format_source(&once).expect("二次应成功");
    assert_eq!(twice, once, "对已格式化文本再跑逐字节相等");
    let third = format_source(&twice).expect("三次应成功");
    assert_eq!(third, once, "连续多次稳定");
}

/// 异常：start 多处 / 缺 end / end 在 start 前 ⇒ `ApiError::Contract`。
#[test]
fn format_source坏块归contract() {
    for (label, source) in [
        (
            "start 多处",
            "// >>> archi-protocol-header\n// >>> archi-protocol-header\n// <<<\n",
        ),
        ("缺 end", "// >>> archi-protocol-header\n// 正文\n"),
        ("end 在 start 前", "// <<<\n// >>> archi-protocol-header\n"),
    ] {
        let error = format_source(source).expect_err(&format!("{label} 应 Err"));
        assert!(
            matches!(error, ApiError::Contract(_)),
            "{label} 归 `ApiError::Contract`：{error:?}"
        );
    }
}

/// 边界：空串输入 ⇒ 无标记 prepend 合法（不 panic）。
#[test]
fn format_source空串无标记合法() {
    let formatted = format_source("").expect("空串应成功");
    assert_eq!(
        formatted,
        format!("{}\n\n", HEADER_RUST),
        "空串 ⇒ 仅头注释块 + 空行（不 panic）"
    );
}

/// 正向：收录集 × 规则管道 → 应写集只含在盘文件（缺盘不造），槽位来自收录集条目。
#[test]
fn plans只含在盘且槽位同源() {
    let temp = TempDir::new("plans");
    let source = "// TS 协议\n";
    temp.write("src/alpha/index.i.ts", source);
    write_model(
        &temp,
        concat!(
            "[element.\"Alpha\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/alpha/\"]\n",
            "entry = \"src/alpha/index.ts\"\n\n",
            "[element.\"Beta\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/beta/\"]\n",
            "entry = \"src/beta/index.ts\"\n",
        ),
    );

    let files = plans(temp.root()).expect("应写集应成功");
    assert_eq!(files.len(), 1, "缺盘不造（只含在盘文件）：{files:?}");
    let slots = HeaderSlots {
        fqn: "Alpha".to_owned(),
        entry: "src/alpha/index.ts".to_owned(),
        stem: "index".to_owned(),
        language: Language::TypeScript,
    };
    assert_eq!(
        files[0].path,
        temp.root().join("src/alpha/index.i.ts"),
        "目标路径锚 root"
    );
    assert_eq!(
        files[0].content,
        format!("{}\n\n{source}", header_text(&slots)),
        "头注释块槽位来自收录集条目"
    );
    assert!(
        !temp.root().join("src/beta/index.i.ts").exists(),
        "缺盘不造：Beta 协议文件未被创建"
    );
    let second = plans(temp.root()).expect("二次应写集应成功");
    assert_eq!(files, second, "连续两次应写集逐字相等");
}

/// 边界 / 异常：盘上零协议文件 ⇒ `[]`；模型结构错 ⇒ `Err` 零写盘。
#[test]
fn plans空盘零产出与坏模型即err() {
    let temp = TempDir::new("plans-empty");
    write_model(
        &temp,
        "[element.\"Alpha\"]\nkind = \"module\"\npath = [\"src/alpha/\"]\nentry = \"src/alpha/index.ts\"\n",
    );
    assert!(
        plans(temp.root()).expect("缺盘不造应成功").is_empty(),
        "盘上零协议文件 ⇒ []"
    );

    let bad = TempDir::new("plans-bad");
    write_model(
        &bad,
        "[element.\"Broken\"]\nkind = \"module\"\npath = [\"src/broken/\"]\napi = \"declared\"\n",
    );
    let error = plans(bad.root()).expect_err("模型结构错应 Err");
    assert!(
        matches!(error, ApiError::Element(_)),
        "坏模型归 `ApiError::Element`：{error:?}"
    );
    assert!(!bad.root().join("src").exists(), "Err 零写盘");
}

/// 正向：`unformatted` = `format_source(原文) != 原文`；`orphaned` = 盘上 `.i.*` 不在
/// 收录集（不删只报）；缺协议文件不进任何列；`meta` 两字段与 `meta()` 同源。
#[test]
fn artifact_check两列与meta同源() {
    let temp = TempDir::new("artifact-check");
    temp.write(
        "src/alpha/index.i.ts",
        "export declare function load(): string;\n",
    );
    let beta_slots = HeaderSlots {
        fqn: "Beta".to_owned(),
        entry: "src/beta/index.ts".to_owned(),
        stem: "index".to_owned(),
        language: Language::TypeScript,
    };
    temp.write(
        "src/beta/index.i.ts",
        &format!(
            "{}\n\nexport declare function go(): string;\n",
            header_text(&beta_slots)
        ),
    );
    temp.write(
        "src/loose/ghost.i.ts",
        "export declare function ghost(): void;\n",
    );
    write_model(
        &temp,
        concat!(
            "[element.\"Alpha\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/alpha/\"]\n",
            "entry = \"src/alpha/index.ts\"\n\n",
            "[element.\"Beta\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/beta/\"]\n",
            "entry = \"src/beta/index.ts\"\n\n",
            "[element.\"Gamma\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/gamma/\"]\n",
            "entry = \"src/gamma/index.ts\"\n",
        ),
    );

    let check = artifact_check(temp.root()).expect("两列对账应成功");
    assert_eq!(
        check.unformatted,
        vec!["src/alpha/index.i.ts".to_owned()],
        "未刷头注释块进 `unformatted`"
    );
    assert_eq!(
        check.orphaned,
        vec!["src/loose/ghost.i.ts".to_owned()],
        "收录集外 `.i.*` 进 `orphaned`"
    );
    assert_eq!(
        check.meta.tool_version,
        meta().tool_version,
        "`meta.toolVersion` 与 `meta()` 同源"
    );
    assert_eq!(
        check.meta.common_digest,
        meta().common_digest,
        "`meta.commonDigest` 与 `meta()` 同源"
    );
    assert!(
        temp.root().join("src/loose/ghost.i.ts").is_file(),
        "孤儿不删只报"
    );
    assert!(
        !temp.root().join("src/gamma/index.i.ts").exists(),
        "缺协议文件不进任何列、不造盘"
    );
}

/// 边界：零收录集 / 零 `.i.*` ⇒ 两列 `[]`。
#[test]
fn artifact_check空仓两列为空() {
    let temp = TempDir::new("artifact-check-empty");
    let check = artifact_check(temp.root()).expect("空仓应成功");
    assert!(
        check.unformatted.is_empty(),
        "零收录集 ⇒ `unformatted` 为空：{check:?}"
    );
    assert!(
        check.orphaned.is_empty(),
        "零 `.i.*` ⇒ `orphaned` 为空：{check:?}"
    );
}

// ---------------------------------------------------------------------------
// api::naming::verify_protocol：语法 + 命名单文件闸（C5）
// ---------------------------------------------------------------------------

/// 正向：`pub trait Ops` + `impl Ops for ()` 见证 + `pub struct` 过闸。
#[test]
fn verify_protocolrust正向() {
    let source = concat!(
        "pub trait Ops {\n",
        "    fn load(&self, id: String) -> String;\n",
        "}\n",
        "pub struct Session;\n",
        "impl Ops for () {\n",
        "    fn load(&self, id: String) -> String {\n",
        "        super::load(id)\n",
        "    }\n",
        "}\n",
    );
    assert!(
        verify_protocol(Language::Rust, source).is_ok(),
        "合法 Rust 协议应过闸"
    );
}

/// 异常：trait 名非 `Ops` / 顶层自由 fn（无 `pub trait Ops`、带体、已有 `pub trait Ops` 三
/// 形态一律拒，D-14）/ 类型非 PascalCase / 方法非 snake_case / 文件内重名 ⇒
/// `ApiError::Contract`；语法错（含顶层无体 `fn f();`——`syn::ItemFn` 必带函数体）⇒
/// `ApiError::Syntax`。
#[test]
fn verify_protocolrust负向归contract与syntax() {
    for (label, source) in [
        (
            "trait 名非 Ops",
            "pub trait Protocol {\n    fn load(&self);\n}\n",
        ),
        ("有 fn 无 pub trait Ops", "fn helper() {}\n"),
        (
            "有 pub trait Ops 仍拒顶层自由 fn",
            "pub trait Ops {\n    fn load(&self);\n}\nfn helper() {}\n",
        ),
        (
            "顶层 pub fn 同样拒",
            "pub trait Ops {\n    fn load(&self);\n}\npub fn helper() {}\n",
        ),
        (
            "类型非 PascalCase",
            "pub trait Ops {\n    fn load(&self);\n}\npub struct lower_case;\n",
        ),
        (
            "方法非 snake_case",
            "pub trait Ops {\n    fn Load(&self);\n}\n",
        ),
        ("文件内重名", "pub struct Dup;\npub enum Dup {\n    A,\n}\n"),
    ] {
        let error = verify_protocol(Language::Rust, source).expect_err(&format!("{label} 应 Err"));
        assert!(
            matches!(error, ApiError::Contract(_)),
            "{label} 归 `ApiError::Contract`：{error:?}"
        );
    }
    for (label, source) in [
        ("未闭合 trait", "pub trait Ops {\n"),
        (
            "顶层无体 fn",
            "pub trait Ops {\n    fn load(&self);\n}\nfn f();\n",
        ),
    ] {
        let syntax = verify_protocol(Language::Rust, source).expect_err(&format!("{label} 应 Err"));
        assert!(
            matches!(syntax, ApiError::Syntax(_)),
            "{label} 归 `ApiError::Syntax`：{syntax:?}"
        );
    }
}

/// 边界（D-14 顶层自由 fn 命名闸）：有 / 无 `pub trait Ops` 两形态的顶层自由 fn（带体）
/// 同判 `Contract`，拒因点名 `pub trait Ops` 与 `impl Ops for ()`；顶层无体 `fn f();`
/// 归 `Syntax`（parser 先判）；`impl Ops for ()` 的带体方法不误报。
#[test]
fn verify_protocol顶层自由fn拒因点名且见证不误报() {
    for source in [
        "fn helper() {}\n",
        "pub fn helper() {}\n",
        "pub trait Ops {\n    fn load(&self);\n}\nfn helper() {}\n",
    ] {
        let error = verify_protocol(Language::Rust, source).expect_err("顶层自由 fn 应 Err");
        let message = error.message();
        assert!(
            matches!(error, ApiError::Contract(_)),
            "顶层自由 fn 归 `Contract`：{error:?}"
        );
        assert!(
            message.contains("trait Ops") && message.contains("impl Ops for ()"),
            "拒因点名两个合法出路：{message}"
        );
    }

    let bodyless = verify_protocol(
        Language::Rust,
        "pub trait Ops { fn load(&self); }\nfn f();\n",
    )
    .expect_err("顶层无体 fn 应 Err");
    assert!(
        matches!(bodyless, ApiError::Syntax(_)),
        "顶层无体 `fn f();` 归 `Syntax`（parser 先判）：{bodyless:?}"
    );

    let witnessed = concat!(
        "pub trait Ops {\n",
        "    fn load(&self) -> String;\n",
        "}\n",
        "impl Ops for () {\n",
        "    fn load(&self) -> String {\n",
        "        super::load()\n",
        "    }\n",
        "}\n",
    );
    assert!(
        verify_protocol(Language::Rust, witnessed).is_ok(),
        "`impl Ops for ()` 的带体方法不误报"
    );
}

/// 正向 / 异常：`export declare function` + `export declare class`（成员 `public`、
/// constructor 不写 `public`）+ `Promise<T>` 过；`declare async` / 缺 `public` /
/// constructor 写 `public` / 文件内重名 ⇒ `Err`。
#[test]
fn verify_protocolts正向负向() {
    let good = concat!(
        "export declare function load(id: string): Promise<string>;\n",
        "export declare class Widget {\n",
        "  public kind: string;\n",
        "  public run(): void;\n",
        "  constructor();\n",
        "}\n",
    );
    assert!(
        verify_protocol(Language::TypeScript, good).is_ok(),
        "合法 TS 协议应过闸"
    );

    for (label, source) in [
        (
            "成员缺 public",
            "export declare class Widget {\n  kind: string;\n}\n",
        ),
        (
            "constructor 写 public",
            "export declare class Widget {\n  public constructor();\n}\n",
        ),
        (
            "文件内重名",
            "export declare function load(): string;\nexport declare function load(): number;\n",
        ),
    ] {
        let error =
            verify_protocol(Language::TypeScript, source).expect_err(&format!("{label} 应 Err"));
        assert!(
            matches!(error, ApiError::Contract(_)),
            "{label} 归 `ApiError::Contract`：{error:?}"
        );
    }
    // `declare async` 语法非法（TS1040）：命名闸或语法闸任一 Err 即可（均零落盘）
    let declare_async = verify_protocol(
        Language::TypeScript,
        "export declare async function load(): Promise<string>;\n",
    );
    assert!(
        declare_async.is_err(),
        "`declare async` 必须 Err：{declare_async:?}"
    );
    let syntax = verify_protocol(Language::TypeScript, "export declare function (\n")
        .expect_err("语法错应 Err");
    assert!(
        matches!(syntax, ApiError::Syntax(_)),
        "语法错归 `ApiError::Syntax`：{syntax:?}"
    );
}

/// 边界：空串与纯注释文件（两语言）⇒ 不 panic、按语法判据给结论。
#[test]
fn verify_protocol空串与纯注释() {
    for language in [Language::Rust, Language::TypeScript] {
        assert!(
            verify_protocol(language, "").is_ok(),
            "{language:?} 空串不 panic"
        );
        assert!(
            verify_protocol(language, "// 只有注释\n").is_ok(),
            "{language:?} 纯注释不 panic"
        );
    }
}

// ---------------------------------------------------------------------------
// api::format 常量 / 纯读盘自证与 api 模块退役面零命中
// ---------------------------------------------------------------------------

/// 正向 / 边界：Rust / TS 两段头注释常量含 `{fqn}` / `{entry}` / `{stem}` 槽位与两行
/// 标记；实现侧须知唯一来源（`archi-knowledge.md` 零第二份，源码自证）。
#[test]
fn format头注释常量与知识零第二份() {
    for (label, constant) in [("Rust", HEADER_RUST), ("TS", HEADER_TS)] {
        for slot in ["{fqn}", "{entry}", "{stem}"] {
            assert!(constant.contains(slot), "{label} 头注释常量含槽位 `{slot}`");
        }
        assert!(
            constant.contains("// >>> archi-protocol-header"),
            "{label} 常量含起始标记行"
        );
        assert!(constant.contains("// <<<"), "{label} 常量含结束标记行");
    }
    assert!(!RULES_ID.is_empty(), "规则管道标识在案：{RULES_ID:?}");

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut repo = manifest.to_path_buf();
    for _ in 0..6 {
        repo = repo
            .parent()
            .expect("archi crate 应位于仓库内六层深处")
            .to_path_buf();
    }
    let knowledge =
        repo.join("packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md");
    let text = fs::read_to_string(&knowledge).expect("读 archi-knowledge.md 失败");
    for needle in ["archi-protocol-header", "幂等替换"] {
        assert!(
            !text.contains(needle),
            "知识不得抄第二份实现侧须知：`{needle}`"
        );
    }
    // D-13 句干面禁针：实现侧须知（编译器错误号 / lint 陷阱 / 转发句 / 跨元素纪律 /
    // 接线安装句 / `const _: T = x`）只在两段常量与协议文件头注释，知识零第二份
    for forbidden in [
        "E0053",
        "E0308",
        "TS6133",
        "TS6192",
        "TS6196",
        "super::…",
        "MUST NOT `use` 实现文件",
        "MUST NOT `import` 实现文件",
        "relation 的 `apis ∪ types`",
        "pub mod _api;",
        "import type * as _api from",
        "const _: T = x",
    ] {
        assert!(
            !text.contains(forbidden),
            "知识零第二份实现侧须知（D-13 句干面禁针）：`{forbidden}`"
        );
    }
}

/// 异常：源码自证——`api/format.rs` 零 `fs::write` / 零 `create_dir_all` / 零
/// `std::process`；收录集单点（D-12）：`api/format.rs` 为唯一遍历求协议地址点
/// （`protocol_addresses` 委托纯核心 `addresses_of`；`load_contracts` 零 `paths::api_rel`
/// 调用、零第二份遍历）。
#[test]
fn format纯读盘自证() {
    let source = include_str!("format.rs");
    for (label, needle) in [
        ("fs::write", "fs::write"),
        ("create_dir_all", "create_dir_all"),
        ("std::process", "std::process"),
    ] {
        assert!(
            source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .all(|line| !line.contains(needle)),
            "api/format.rs 零 `{label}`（纯读盘纪律）"
        );
    }
    assert_eq!(
        source.matches("pub(crate) fn addresses_of(").count(),
        1,
        "纯核心 `addresses_of` 单点在 format.rs"
    );
    assert!(
        source.contains("Ok(addresses_of(root, &elements))"),
        "`protocol_addresses` 只委托纯核心（零第二份遍历）"
    );
    let mod_source = include_str!("mod.rs");
    let start = mod_source
        .find("pub fn load_contracts(")
        .expect("load_contracts 在案");
    let rest = &mod_source[start..];
    let end = rest.find("\n}\n").expect("load_contracts 函数体应闭合");
    let body = &rest[..end];
    assert!(
        !body.contains("paths::api_rel("),
        "`load_contracts` 零 `paths::api_rel` 调用（表驱动，D-12）"
    );
    assert!(
        body.contains("format::addresses_of("),
        "`load_contracts` 的协议装载清单来自 `format::addresses_of`"
    );
}

/// 回归：`api::artifact_check` 旧路径零导出（职责只在 `format.rs`）；`schema_path` /
/// `schema_rel` / `schema_fqn` / `validate_schema` 等退役名零命中。
#[test]
fn api模块零旧artifact_check与退役名() {
    let api_mod = include_str!("mod.rs");
    assert!(
        !api_mod.contains("artifact_check"),
        "api/mod.rs 零 `artifact_check`（职责只在 format.rs）"
    );
    assert!(
        include_str!("format.rs").contains("pub fn artifact_check("),
        "`artifact_check` 单点在 format.rs"
    );
    let lib = include_str!("../lib.rs");
    for retired in [
        "schema_path",
        "schema_rel",
        "schema_fqn",
        "validate_schema",
        "render_all",
        "workspace_render",
    ] {
        assert!(!lib.contains(retired), "lib.rs 出口面零 `{retired}`");
    }
    let paths = include_str!("paths.rs");
    for retired in ["fn schema_path(", "fn schema_rel(", "fn schema_fqn("] {
        assert!(!paths.contains(retired), "api/paths.rs 零 `{retired}`");
    }
}

// ---------------------------------------------------------------------------
// load_contracts：盘上旧 `.schema.json` 死文件不改变结果（协议声明集取代 schema 面）
// ---------------------------------------------------------------------------

/// 正向：盘上放一份 `.schema.json` 不改变装载结果（协议声明集只读协议文件）。
#[test]
fn load_contracts忽略schema死文件() {
    let temp = TempDir::new("load-contracts-schema");
    let fqn = "App.Core.Alpha";
    temp.write("src/alpha/index.ts", TS_PROTOCOL);
    temp.write("src/alpha/index.i.ts", TS_PROTOCOL);
    temp.write(
        ".dev-team/architecture/models/App/Core/Alpha.schema.json",
        "{\"$defs\":{\"Ghost\":{\"type\":\"string\"}}}",
    );
    let elements = [element(
        fqn,
        &["src/alpha/"],
        Some("src/alpha/index.ts"),
        None,
    )];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.protocol_rel.get(fqn).map(String::as_str),
        Some("src/alpha/index.i.ts"),
        "协议地址仍由 `entry` 派生"
    );
    let mut names = snapshot.protocols.get(fqn).expect("协议声明集在案").names();
    names.sort();
    assert!(
        names.contains(&"load".to_owned()) && names.contains(&"Thing".to_owned()),
        "协议声明集来自协议文件：{names:?}"
    );
    assert!(
        !names.iter().any(|name| name == "Ghost"),
        "旧 `.schema.json` 的 `$defs` 不进口协议声明集"
    );
}

// ---------------------------------------------------------------------------
// interface_asset 投影：四数组来源协议声明集、abstract 三句结构（经 module_detail 公开面）
// ---------------------------------------------------------------------------

/// 正向 / 边界：协议缺席 / 留白 / 不可解析 / 合法四态——`abstract` 三句结构不变、四数组
/// 来源协议声明集、`bytes` = 协议文件字节、`path` 为协议地址。
#[test]
fn interface_asset四数组来自协议声明集与三态判读() {
    let temp = TempDir::new("interface-asset");
    write_model(
        &temp,
        concat!(
            "[element.\"Alpha\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/alpha/\"]\n",
            "entry = \"src/alpha/index.rs\"\n",
        ),
    );

    let absent = crate::dto::module_detail(temp.root(), "Alpha").expect("详情应成功");
    let interface = &absent.assets.interface;
    assert!(!interface.present, "协议不在盘 ⇒ present = false");
    assert_eq!(
        interface.abstract_note, "协议未写（i 文件不在盘）",
        "缺席判读句"
    );
    assert!(
        interface.ops.is_empty()
            && interface.classes.is_empty()
            && interface.types.is_empty()
            && interface.reexports.is_empty(),
        "缺席 ⇒ 四数组为空"
    );
    assert!(interface.path.is_some(), "派生地址仍投影 path");

    temp.write("src/alpha/index.i.rs", "// 空白协议\n");
    let blank = crate::dto::module_detail(temp.root(), "Alpha").expect("详情应成功");
    assert!(blank.assets.interface.present, "协议在盘 ⇒ present = true");
    assert_eq!(
        blank.assets.interface.abstract_note, "协议留白（i 文件在盘且无 op / 无类型）",
        "留白判读句"
    );

    temp.write("src/alpha/index.i.rs", "pub trait Ops {\n");
    let broken = crate::dto::module_detail(temp.root(), "Alpha").expect("详情应成功");
    assert_eq!(
        broken.assets.interface.abstract_note, "协议不可解析（用 `archi_check` 看诊断）",
        "不可解析判读句"
    );
    assert!(
        broken.assets.interface.present,
        "坏协议仍在盘 ⇒ present = true"
    );
    assert!(broken.assets.interface.bytes > 0, "坏协议 bytes 照实");

    let source = concat!(
        "pub trait Ops {\n",
        "    fn load(&self, id: String) -> String;\n",
        "}\n",
        "pub struct Session {\n",
        "    pub id: String,\n",
        "}\n",
        "pub enum Mode {\n",
        "    A,\n",
        "}\n",
        "impl Ops for () {\n",
        "    fn load(&self, id: String) -> String {\n",
        "        super::load(id)\n",
        "    }\n",
        "}\n",
        "pub use crate::other::_api::Shared;\n",
    );
    temp.write("src/alpha/index.i.rs", source);
    let full = crate::dto::module_detail(temp.root(), "Alpha").expect("详情应成功");
    let interface = &full.assets.interface;
    assert_eq!(
        interface.path.as_deref(),
        Some("src/alpha/index.i.rs"),
        "path 为协议地址"
    );
    assert_eq!(interface.bytes, source.len() as u64, "bytes = 协议文件字节");
    assert_eq!(
        interface.ops,
        vec!["load".to_owned()],
        "ops 来源协议声明集（`pub trait Ops` 方法）"
    );
    assert_eq!(
        interface.types,
        vec!["Mode".to_owned(), "Session".to_owned()],
        "types 来源协议声明集（`pub struct/enum`，字典序）"
    );
    assert!(interface.classes.is_empty(), "Rust 协议 classes 恒空数组");
    assert_eq!(
        interface.reexports,
        vec!["Shared".to_owned()],
        "reexports 来源协议 `pub use`"
    );
    assert_eq!(
        interface.abstract_note, "含透传",
        "有 reexport 时判读优先「含透传」"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-6）：接口面具名类型的线格式与往返（13 类 + 枚举非法值拒绝）
// ---------------------------------------------------------------------------

use super::api_gen::{
    ApiMeta, ApiParam, ApiSnapshot, ApiSymbol, ApiSymbolKind, ApiType, ArtifactWriter, ExportKind,
    ExportSurface, GeneratedFile, ImportBinding, ModuleRef, NamedExport, Position,
    ProtocolReexport, ProtocolSet, StarExport, SymbolFace, TypeDecl, Visibility,
};

/// 正向：`ExportKind` 三值线格式逐字，序列化往返相等。
#[test]
fn ExportKind三值线格式与往返() {
    for (value, wire) in [
        (ExportKind::Class, "Class"),
        (ExportKind::Function, "Function"),
        (ExportKind::Type, "Type"),
    ] {
        let text = serde_json::to_string(&value).expect("序列化成功");
        assert_eq!(text, format!("\"{wire}\""), "线格式逐字");
        let back: ExportKind = serde_json::from_str(&text).expect("反序列化成功");
        assert_eq!(back, value, "往返相等");
    }
}

/// 异常：`ExportKind` 以非法线词（空串 / 未知词 / 大小写错写）反序列化 ⇒ `Err`，
/// MUST NOT 静默回落缺省。
#[test]
fn ExportKind非法值反序列化拒绝() {
    for bad in [
        "\"\"",
        "\"class\"",
        "\"function\"",
        "\"FUNCTION\"",
        "\"Unknown\"",
        "0",
    ] {
        assert!(
            serde_json::from_str::<ExportKind>(bad).is_err(),
            "非法线词 {bad} 反序列化必须 Err"
        );
    }
}

/// 正向：`ModuleRef` 三字段（Rust 侧 `ts_specifier = None` / TS 侧 `module_path` 空串、
/// `is_public` 两态）序列化往返逐字段相等。
#[test]
fn ModuleRef三字段往返() {
    let cases = [
        ModuleRef {
            module_path: "crate::auth".to_owned(),
            ts_specifier: None,
            is_public: true,
        },
        ModuleRef {
            module_path: String::new(),
            ts_specifier: Some("./auth/index".to_owned()),
            is_public: false,
        },
    ];
    for value in cases {
        let json = serde_json::to_value(&value).expect("序列化成功");
        for key in ["module_path", "ts_specifier", "is_public"] {
            assert!(json.get(key).is_some(), "键 `{key}` 在场：{json}");
        }
        let back: ModuleRef = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "三字段往返相等");
    }
}

/// 正向：`ApiMeta` 两字段构造与取值（`tool_version` / `common_digest`），`PartialEq` 可比。
#[test]
fn ApiMeta两字段构造与投影() {
    let meta = ApiMeta {
        tool_version: "0.1.0",
        common_digest: "sha256:abc".to_owned(),
    };
    assert_eq!(meta.tool_version, "0.1.0");
    assert_eq!(meta.common_digest, "sha256:abc");
    assert_eq!(
        meta,
        ApiMeta {
            tool_version: "0.1.0",
            common_digest: "sha256:abc".to_owned(),
        },
        "同值可比"
    );
}

/// 正向（矩阵 3 态）：`ApiSnapshot` 五表空 / 单元素 / 多元素三态构造与读取。
#[test]
fn ApiSnapshot五表三态() {
    let empty = ApiSnapshot {
        protocols: BTreeMap::new(),
        protocol_rel: BTreeMap::new(),
        symbols: BTreeMap::new(),
        doc_present: BTreeMap::new(),
        wired: BTreeMap::new(),
    };
    for table in [
        empty.protocols.len(),
        empty.protocol_rel.len(),
        empty.symbols.len(),
        empty.doc_present.len(),
        empty.wired.len(),
    ] {
        assert_eq!(table, 0, "空态五表皆空");
    }

    let mut protocols: BTreeMap<String, ProtocolSet> = BTreeMap::new();
    protocols.insert(
        "App.Auth".to_owned(),
        ProtocolSet {
            symbols: vec![sample_symbol()],
            reexports: Vec::new(),
            imports: Vec::new(),
            witnessed: true,
            constructor_claimed: false,
        },
    );
    let mut protocol_rel: BTreeMap<String, String> = BTreeMap::new();
    protocol_rel.insert("App.Auth".to_owned(), "src/auth/lib.i.rs".to_owned());
    let mut symbols: BTreeMap<String, Vec<ApiSymbol>> = BTreeMap::new();
    symbols.insert("App.Auth".to_owned(), vec![sample_symbol()]);
    let mut doc_present: BTreeMap<String, bool> = BTreeMap::new();
    doc_present.insert("App.Auth".to_owned(), true);
    let mut wired: BTreeMap<String, bool> = BTreeMap::new();
    wired.insert("App.Auth".to_owned(), false);
    let single = ApiSnapshot {
        protocols,
        protocol_rel,
        symbols,
        doc_present,
        wired,
    };
    assert_eq!(single.protocols.len(), 1, "单元素：协议表恰一项");
    assert_eq!(
        single.protocol_rel.get("App.Auth").map(String::as_str),
        Some("src/auth/lib.i.rs"),
        "单元素：协议地址可读"
    );
    assert_eq!(
        single.symbols.get("App.Auth").map(Vec::len),
        Some(1),
        "单元素：代码符号表可读"
    );
    assert_eq!(
        single.doc_present.get("App.Auth"),
        Some(&true),
        "单元素：文档存在性可读"
    );
    assert_eq!(
        single.wired.get("App.Auth"),
        Some(&false),
        "单元素：接线事实可读"
    );

    let mut multi = single.clone();
    for fqn in ["App.Billing", "App.Order", "App.Pay"] {
        multi
            .protocol_rel
            .insert(fqn.to_owned(), "src/x/lib.i.rs".to_owned());
        multi.doc_present.insert(fqn.to_owned(), false);
        multi.wired.insert(fqn.to_owned(), true);
    }
    assert_eq!(multi.protocol_rel.len(), 4, "多元素：协议地址表四行");
    assert_eq!(multi.doc_present.len(), 4, "多元素：文档存在性表四行");
    assert_eq!(multi.wired.len(), 4, "多元素：接线事实表四行");
    assert!(
        single.protocol_rel.len() == 1,
        "多元素构造不污染单元素快照（值语义克隆）"
    );
}

/// 正向：`ArtifactWriter` 纯类型——序列化往返为零值单元体，且 `core/archi` 零写盘
/// （源码零 `fs::write` / `std::process`）。
#[test]
fn ArtifactWriter纯类型与零写盘() {
    let text = serde_json::to_string(&ArtifactWriter).expect("序列化成功");
    assert_eq!(text, "null", "单元体序列化为 null");
    let back: ArtifactWriter = serde_json::from_str("null").expect("反序列化成功");
    assert_eq!(back, ArtifactWriter, "往返相等");

    for source in [
        include_str!("mod.rs"),
        include_str!("format.rs"),
        include_str!("naming.rs"),
        include_str!("paths.rs"),
    ] {
        for forbidden in [
            "fs::write",
            "std::process::Command",
            "Command::new",
            "std::fs::",
        ] {
            assert!(
                !source.contains(forbidden),
                "`core/archi` 的 api 面零 `{forbidden}`（写盘端口只是类型）"
            );
        }
    }
}

/// 正向：`GeneratedFile` 两字段（`path` / `content`，含末尾换行）序列化往返逐字。
#[test]
fn GeneratedFile两字段往返() {
    let value = GeneratedFile {
        path: "src/auth/lib.i.rs".to_owned(),
        content: "pub trait Ops {}\n".to_owned(),
    };
    let json = serde_json::to_value(&value).expect("序列化成功");
    assert_eq!(json["path"], serde_json::json!("src/auth/lib.i.rs"));
    assert_eq!(
        json["content"],
        serde_json::json!("pub trait Ops {}\n"),
        "末尾换行逐字保留"
    );
    let back: GeneratedFile = serde_json::from_value(json).expect("反序列化成功");
    assert_eq!(back, value, "两字段往返相等");
}

/// 正向：`ImportBinding` 三字段（`imported` None ↔ 有值、`namespace` 两态、`specifier`）
/// 序列化往返。
#[test]
fn ImportBinding三字段往返() {
    let cases = [
        ImportBinding {
            imported: Some("alpha".to_owned()),
            namespace: false,
            specifier: "./token".to_owned(),
        },
        ImportBinding {
            imported: None,
            namespace: true,
            specifier: "../auth/index".to_owned(),
        },
    ];
    for value in cases {
        let json = serde_json::to_value(&value).expect("序列化成功");
        for key in ["imported", "namespace", "specifier"] {
            assert!(json.get(key).is_some(), "键 `{key}` 在场：{json}");
        }
        let back: ImportBinding = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "三字段往返相等");
    }
}

/// 正向：`NamedExport` 四字段（`type_only` 两态、`local` / `exported` / `specifier`）往返。
#[test]
fn NamedExport四字段往返() {
    let cases = [
        NamedExport {
            local: "alpha".to_owned(),
            exported: "beta".to_owned(),
            specifier: "./token".to_owned(),
            type_only: true,
        },
        NamedExport {
            local: "gamma".to_owned(),
            exported: "gamma".to_owned(),
            specifier: "../auth/index".to_owned(),
            type_only: false,
        },
    ];
    for value in cases {
        let json = serde_json::to_value(&value).expect("序列化成功");
        for key in ["local", "exported", "specifier", "type_only"] {
            assert!(json.get(key).is_some(), "键 `{key}` 在场：{json}");
        }
        let back: NamedExport = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "四字段往返相等");
    }
}

/// 正向：`ProtocolReexport` 四字段（`alias` None ↔ 有值）构造与逐字段读取。
#[test]
fn ProtocolReexport四字段() {
    let aliased = ProtocolReexport {
        name: "Token".to_owned(),
        alias: Some("AuthToken".to_owned()),
        target: "crate::auth".to_owned(),
        line: 3,
    };
    assert_eq!(aliased.name, "Token");
    assert_eq!(aliased.alias.as_deref(), Some("AuthToken"), "别名有值");
    assert_eq!(aliased.target, "crate::auth");
    assert_eq!(aliased.line, 3, "声明行 1 起始");

    let bare = ProtocolReexport {
        name: "Session".to_owned(),
        alias: None,
        target: "./auth/index".to_owned(),
        line: 1,
    };
    assert!(bare.alias.is_none(), "无别名 ⇒ None");
    assert_ne!(bare, aliased, "别名两态可辨");
}

/// 正向：`StarExport` 二字段（`type_only` 两态）序列化往返。
#[test]
fn StarExport二字段往返() {
    for type_only in [true, false] {
        let value = StarExport {
            specifier: "./token".to_owned(),
            type_only,
        };
        let json = serde_json::to_value(&value).expect("序列化成功");
        assert_eq!(json["specifier"], serde_json::json!("./token"));
        assert_eq!(json["type_only"], serde_json::json!(type_only));
        let back: StarExport = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "二字段往返相等");
    }
}

/// 正向：`TypeDecl` 七字段（`is_interface` / `declares_constructor` 两态、`ancestors` /
/// `members` 空与非空、`type_only` 两态）序列化往返。
#[test]
fn TypeDecl七字段往返() {
    let bare = TypeDecl {
        name: "Token".to_owned(),
        line: 4,
        is_interface: false,
        declares_constructor: true,
        ancestors: Vec::new(),
        members: Vec::new(),
        type_only: false,
    };
    let rich = TypeDecl {
        name: "Session".to_owned(),
        line: 9,
        is_interface: true,
        declares_constructor: false,
        ancestors: vec![
            super::api_gen::Ancestor {
                namespace: Some("ns".to_owned()),
                name: "Base".to_owned(),
            },
            super::api_gen::Ancestor {
                namespace: None,
                name: "Root".to_owned(),
            },
        ],
        members: vec![sample_symbol()],
        type_only: true,
    };
    for value in [bare, rich] {
        let json = serde_json::to_value(&value).expect("序列化成功");
        for key in [
            "name",
            "line",
            "is_interface",
            "declares_constructor",
            "ancestors",
            "members",
            "type_only",
        ] {
            assert!(json.get(key).is_some(), "键 `{key}` 在场：{json}");
        }
        let back: TypeDecl = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "七字段往返相等");
    }
}

/// 回归：`Position` 三值（位置词汇唯一落点）线格式逐字 + 序列化往返相等；非法线词
/// （空串 / 未知词 / 大小写错写 / 数字）反序列化 ⇒ `Err`（不静默回落缺省）。
#[test]
fn Position三值线格式与往返() {
    for (value, wire) in [
        (Position::Param, "Param"),
        (Position::Return, "Return"),
        (Position::Field, "Field"),
    ] {
        let text = serde_json::to_string(&value).expect("序列化成功");
        assert_eq!(
            text,
            format!("\"{wire}\""),
            "线格式逐字（PascalCase）：{wire}"
        );
        let back: Position = serde_json::from_str(&text).expect("反序列化成功");
        assert_eq!(back, value, "往返相等：{wire}");
    }
    for bad in [
        "\"\"",
        "\"param\"",
        "\"RETURN\"",
        "\"Field \"",
        "\"Unknown\"",
        "0",
    ] {
        assert!(
            serde_json::from_str::<Position>(bad).is_err(),
            "非法线词 {bad} 反序列化必须 Err"
        );
    }
}

/// 回归：`ExportSurface` 六字段（`symbols` / `named` / `star` / `declarations` /
/// `imports` / `default_declaration`）——空面与多符号两态、`default_declaration` 两态
/// 序列化往返逐字段相等。
#[test]
fn ExportSurface六字段往返() {
    let mut imports: BTreeMap<String, ImportBinding> = BTreeMap::new();
    imports.insert(
        "Token".to_owned(),
        ImportBinding {
            imported: Some("Token".to_owned()),
            namespace: false,
            specifier: "./token".to_owned(),
        },
    );
    imports.insert(
        "ns".to_owned(),
        ImportBinding {
            imported: None,
            namespace: true,
            specifier: "../auth/index".to_owned(),
        },
    );

    let empty = ExportSurface {
        symbols: Vec::new(),
        named: Vec::new(),
        star: Vec::new(),
        declarations: Vec::new(),
        imports: BTreeMap::new(),
        default_declaration: None,
    };
    let rich = ExportSurface {
        symbols: vec![sample_symbol()],
        named: vec![NamedExport {
            local: "alpha".to_owned(),
            exported: "beta".to_owned(),
            specifier: "./token".to_owned(),
            type_only: true,
        }],
        star: vec![StarExport {
            specifier: "./session".to_owned(),
            type_only: false,
        }],
        declarations: vec![TypeDecl {
            name: "Store".to_owned(),
            line: 12,
            is_interface: false,
            declares_constructor: true,
            ancestors: vec![super::api_gen::Ancestor {
                namespace: None,
                name: "Base".to_owned(),
            }],
            members: vec![sample_symbol()],
            type_only: false,
        }],
        imports: imports.clone(),
        default_declaration: Some("Store".to_owned()),
    };

    let empty_json = serde_json::to_value(&empty).expect("空面序列化成功");
    assert_eq!(
        empty_json["symbols"],
        serde_json::json!([]),
        "空面 `symbols` 为空数组：{empty_json}"
    );
    assert_eq!(
        empty_json["imports"],
        serde_json::json!({}),
        "空面 `imports` 为空表：{empty_json}"
    );
    assert_eq!(
        empty_json["default_declaration"],
        serde_json::Value::Null,
        "`default_declaration` 缺席态序列化为 null：{empty_json}"
    );

    for value in [empty.clone(), rich.clone()] {
        let json = serde_json::to_value(&value).expect("序列化成功");
        for key in [
            "symbols",
            "named",
            "star",
            "declarations",
            "imports",
            "default_declaration",
        ] {
            assert!(json.get(key).is_some(), "键 `{key}` 在场：{json}");
        }
        let back: ExportSurface = serde_json::from_value(json).expect("反序列化成功");
        assert_eq!(back, value, "六字段往返相等");
    }

    let rich_json = serde_json::to_value(&rich).expect("多符号面序列化成功");
    assert_eq!(
        rich_json["default_declaration"],
        serde_json::json!("Store"),
        "`default_declaration` 有值态逐字：{rich_json}"
    );
    assert_eq!(
        rich_json["symbols"].as_array().map(Vec::len),
        Some(1),
        "多符号面 `symbols` 一条：{rich_json}"
    );
    let back: ExportSurface = serde_json::from_value(rich_json).expect("反序列化成功");
    assert_eq!(
        back.default_declaration.as_deref(),
        Some("Store"),
        "`default_declaration` 有值态往返保真"
    );
    assert_eq!(back.imports.len(), 2, "`imports` 两条绑定往返保真");
    assert_eq!(back, rich, "多符号面六字段往返相等");
}

/// 夹具：一个全字段的候选符号（`TypeDecl.members` 与 `ApiSnapshot.symbols` 共用）。
fn sample_symbol() -> ApiSymbol {
    ApiSymbol {
        name: "load".to_owned(),
        owner: Some("Token".to_owned()),
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params: vec![ApiParam {
            name: "raw".to_owned(),
            ty: ApiType::Str,
            optional: false,
        }],
        returns: ApiType::Bool,
        throw: Some(ApiType::Named),
        is_async: false,
        line: 7,
        file: "src/auth/lib.rs".to_owned(),
        visibility: Visibility::External,
    }
}
