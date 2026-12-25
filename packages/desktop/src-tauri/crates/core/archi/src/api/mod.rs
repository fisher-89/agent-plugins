//! 模块接口面：**协议文件**（包原生语言，手写真相：`.i.rs` / `.i.ts`）+ 纯散文
//! `<叶段>.md` → 判据的判定与装配层。
//!
//! **三资产分工**：拓扑在 `graph/model/*.toml`（谁在谁的里面、谁依赖谁）、协议在
//! **实现入口同级**的 `.i.*`（跨过这条边时接触面长什么样，**唯一凭据**，地址由模型
//! `api` 三态给出）、理由在同目录 `<叶段>.md`（纯散文、无结构、读面零解析）。
//!
//! **纯读盘、零写盘、零 spawn**（沿本 crate 既有纪律）：协议抽取、判据求值、格式化计划
//! 与对账全在这里。写盘单点在 `crates/infra/archi::api_artifacts`，两条 IPC（检查 /
//! 整理格式）与 agent 工具同源；本 crate 零写盘纪律 MUST NOT 反向稀释。写协议的 agent
//! 工具经 [`ArtifactWriter`] 端口委托同一写盘单点——**端口是类型，不是实现**。
//!
//! **零 md 回落**：读面只从协议文件取接口事实，MUST NOT 解析文档正文。协议地址可派生
//! 而 i 文件不在盘 ⇒ 判一条 `apiMissing`（warn）；`api = "none"` ⇒ 无协议面期望、零本值。
//!
//! 边界：零 UI 框架 / 零库句柄 / 零子进程 / 零工作流与编排 crate 依赖 / 零工作区
//! 配置读取。

#[path = "mod.i.rs"]
pub mod api_gen;

pub mod check;
pub mod extract;
pub mod format;
pub mod naming;
pub mod paths;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::drift::fact::ElementFacts;
use crate::drift::report::ArchiApiFinding;
use crate::dto::{
    ArchiApiRef, ArchiApiWriteOutcome, ArchiElement, ArchiReexportAlias, ArchiRelation,
};

use extract::{ApiSymbol, ApiSymbolKind, ProtocolSet};

/// 接口面错误面（封闭四值）：协议是判定的输入资产，资产坏了应「检查不执行、不产出半真
/// 报告」（[`crate::drift::check`] 把它映射进 `CheckError::Syntax` / `Config`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// 读盘失败（协议文件存在但不可读 / 被目录占位）
    Io(String),
    /// 协议命名 / 头注释块 / 模型面非法
    Contract(String),
    /// 元素入参非法（FQN 不存在 / 无可用入口 / 语言不可判）或元素表不可得
    Element(String),
    /// 协议文件语法错误（可定位行列；与语义非法的 `Contract` 可辨）
    Syntax(String),
}

impl ApiError {
    /// 错误面人读文案（透传内层原文；零包装、零补默认值）。
    pub fn message(&self) -> String {
        match self {
            ApiError::Io(message)
            | ApiError::Contract(message)
            | ApiError::Element(message)
            | ApiError::Syntax(message) => message.clone(),
        }
    }
}

/// 生成载元（`archi_api_check` 的 `meta` 面）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiMeta {
    /// 生成器版本（`CARGO_PKG_VERSION`）
    pub tool_version: &'static str,
    /// 规则管道资产摘要（`sha256:<hex>`；头注释常量 + 规则标识，D-3）
    pub common_digest: String,
}

/// 应写物（内存载体）：写盘归工具 crate，本类型只承载「应写什么」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// 目标路径（调用方以 root 锚定）
    pub path: PathBuf,
    /// 全文内容（含末尾换行）
    pub content: String,
}

/// 协议写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）。
pub trait ArtifactWriter: Send + Sync {
    /// 写一批应写物（字节相同者计入 `unchanged` 且不重写；只增只改、从不删）。
    fn write(&self, root: &Path, files: &[GeneratedFile]) -> Result<ArchiApiWriteOutcome, String>;
}

/// 一次装载的只读快照（协议声明集 / 代码符号集 / 文档存在性 / 接线事实）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiSnapshot {
    /// FQN → 协议声明集（**只读协议文件**；在盘且可解析者）
    pub protocols: BTreeMap<String, ProtocolSet>,
    /// FQN → 协议地址（repo 相对；在盘者才入表）
    pub protocol_rel: BTreeMap<String, String>,
    /// FQN → 代码符号集（实现导出集，**排除协议文件**）
    pub symbols: BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（`docMissing` 的唯一来源）
    pub doc_present: BTreeMap<String, bool>,
    /// FQN → 是否接线（S1：实现入口里有 `#[path = "….i.rs"] mod api_gen` / TS
    /// `import type * as apiGen`）
    pub wired: BTreeMap<String, bool>,
}

/// 判据求值入参（全部借用；零 clone 大结构）。
pub struct ApiCheckInput<'a> {
    /// 观察根
    pub root: &'a Path,
    /// 模型元素表（`path` 非空者参与判据）
    pub elements: &'a [ArchiElement],
    /// 模型关系表（关系名字 / 类别判据的输入；空表 ⇒ 零条）
    pub relations: &'a [ArchiRelation],
    /// FQN → 协议声明集
    pub protocols: &'a BTreeMap<String, ProtocolSet>,
    /// FQN → 协议地址（repo 相对）
    pub protocol_rel: &'a BTreeMap<String, String>,
    /// FQN → 代码符号集
    pub symbols: &'a BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（check 侧唯一读取面：零读盘）
    pub doc_present: &'a BTreeMap<String, bool>,
    /// FQN → 是否接线（S1）
    pub wired: &'a BTreeMap<String, bool>,
    /// 元素事实（档位的第二入参；`drift` 侧同批构建的唯一一份）
    pub facts: &'a ElementFacts,
}

/// 生成载元单点（`CARGO_PKG_VERSION` + 规则管道资产摘要）。
///
/// 摘要源 = [`format::HEADER_RUST`] + [`format::HEADER_TS`] + [`format::RULES_ID`]
/// （D-3：映射规则资产随渲染器退役，摘要源已换头注释常量 + 规则标识）。
pub fn meta() -> ApiMeta {
    let mut hasher = Sha256::new();
    hasher.update(format::RULES_ID.as_bytes());
    hasher.update(format::HEADER_RUST.as_bytes());
    hasher.update(format::HEADER_TS.as_bytes());
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    ApiMeta {
        tool_version: env!("CARGO_PKG_VERSION"),
        common_digest: format!("sha256:{digest}"),
    }
}

/// 接口判据的**对外唯一入口**：委托 [`check::check`] 单点求值，再按
/// `(kind, element, target)` 稳定排序（可逐字 diff 的报告）。
pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding> {
    let mut findings = check::check(input);
    findings.sort_by(|left, right| {
        left.kind
            .as_str()
            .cmp(right.kind.as_str())
            .then_with(|| left.element.cmp(&right.element))
            .then_with(|| left.target.cmp(&right.target))
    });
    findings
}

/// 接口判据装配单点：一次装载 → 十二判据（稳定排序）。
///
/// [`crate::drift::check`] 与 agent 工具 `archi_check` 共用本函数，MUST NOT 出现第二份
/// 「接口输入装配」。
pub fn findings(
    root: &Path,
    elements: &[ArchiElement],
    relations: &[ArchiRelation],
    facts: &ElementFacts,
) -> Result<Vec<ArchiApiFinding>, ApiError> {
    let snapshot = load_contracts(root, elements)?;
    Ok(check(ApiCheckInput {
        root,
        elements,
        relations,
        protocols: &snapshot.protocols,
        protocol_rel: &snapshot.protocol_rel,
        symbols: &snapshot.symbols,
        doc_present: &snapshot.doc_present,
        wired: &snapshot.wired,
        facts,
    }))
}

/// 文档事实装配（**唯一装配点**）：派生 `<叶段>.md` 是否在盘，逐元素一次。
fn doc_presence(root: &Path, elements: &[ArchiElement]) -> BTreeMap<String, bool> {
    let mut present: BTreeMap<String, bool> = BTreeMap::new();
    for element in elements.iter().filter(|element| !element.path.is_empty()) {
        let exists = paths::contract_path(root, &element.fqn).is_some_and(|path| path.is_file());
        present.insert(element.fqn.clone(), exists);
    }
    present
}

/// 逐元素装载协议事实：`path` 空 / 无协议地址跳过；协议文件不在盘跳过（`apiMissing`
/// 判据的事）；在盘即经协议声明集读取（**语法错 ⇒ `Err` 停摆**，不产半真报告）。
///
/// **协议装载清单由收录集单点 `format::addresses_of` 的 `fqn → ProtocolAddress` 表
/// 驱动**（D-12）：只对表内且文件在盘的元素读协议文件，`protocols` / `protocol_rel` 只
/// 来自该表——两闸射程因此由构造恒等收录集（元素表为空 ⇒ 表空 ⇒ 零装载）。`symbols` /
/// `wired` / `doc_present` 的逐元素计算面不变（`path` 非空者全量产出）。
///
/// 同批产出实现导出集（排除协议文件）、文档存在性与接线事实（S1）。
pub fn load_contracts(root: &Path, elements: &[ArchiElement]) -> Result<ApiSnapshot, ApiError> {
    let docs = doc_presence(root, elements);
    let mut protocols: BTreeMap<String, ProtocolSet> = BTreeMap::new();
    let mut protocol_rel: BTreeMap<String, String> = BTreeMap::new();
    let mut symbols: BTreeMap<String, Vec<ApiSymbol>> = BTreeMap::new();
    let mut wired: BTreeMap<String, bool> = BTreeMap::new();
    let addresses: BTreeMap<String, format::ProtocolAddress> = format::addresses_of(root, elements)
        .into_iter()
        .map(|address| (address.fqn.clone(), address))
        .collect();

    for element in elements {
        if element.path.is_empty() {
            continue;
        }
        symbols.insert(
            element.fqn.clone(),
            element_symbols(root, elements, element),
        );
        wired.insert(element.fqn.clone(), is_wired(root, element));
        let Some(address) = addresses.get(&element.fqn) else {
            continue;
        };
        if !address.path.is_file() {
            continue;
        }
        let rel = &address.rel;
        let source = fs::read_to_string(&address.path)
            .map_err(|error| ApiError::Io(format!("协议文件读取失败（{rel}）：{error}")))?;
        let mut set = match address.slots.language {
            paths::Language::Rust => extract::rust::extract_protocol(rel, &source),
            paths::Language::TypeScript => extract::ts::extract_protocol(rel, &source),
            paths::Language::Unknown => Ok(ProtocolSet::default()),
        }?;
        // TS 认领写在**实现入口**（S2 `<名> satisfies typeof apiGen.<名>;` 与 S3
        // `export const X: typeof apiGen.X = class { … }`——声明面文件里写不出这些形态）：
        // 协议文件内那份由 `extract_protocol` 认，这里补认实现侧。
        let (witnessed, constructor_claimed) = entry_claims(root, element);
        if !set.witnessed && witnessed {
            set.witnessed = true;
        }
        if !set.constructor_claimed && constructor_claimed {
            set.constructor_claimed = true;
        }
        // 已接线元素把协议编进 crate（`#[path] mod api_gen; pub use api_gen::*;`）：协议里的
        // **类型声明**就是本元素的类型真身（实现文件不重复声明同名类型），故随实现导出集一并
        // 计入；协议自己的 `trait Ops` / 见证 / 常量不进导出集（否则协议自证）。
        if wired.get(&element.fqn).copied().unwrap_or(false) {
            if let Some(symbols) = symbols.get_mut(&element.fqn) {
                symbols.extend(
                    set.symbols
                        .iter()
                        .filter(|symbol| symbol.kind != ApiSymbolKind::Function)
                        .cloned(),
                );
            }
        }
        protocols.insert(element.fqn.clone(), set);
        protocol_rel.insert(element.fqn.clone(), rel.clone());
    }
    Ok(ApiSnapshot {
        protocols,
        protocol_rel,
        symbols,
        doc_present: docs,
        wired,
    })
}

/// 元素的代码符号集（实现导出集；无可用入口 → 空集，缺口由 `apiEntryMissing` 报）。
fn element_symbols(
    root: &Path,
    elements: &[ArchiElement],
    element: &ArchiElement,
) -> Vec<ApiSymbol> {
    let paths::EntryState::Resolved { entry, .. } = paths::entry_state(root, element) else {
        return Vec::new();
    };
    extract::extract_element(root, elements, element, &entry)
}

/// 接线事实（S1）：实现入口里有没有 `#[path = "….i.rs"] mod api_gen;`（Rust）或
/// `import type * as apiGen`（TS）。读不到入口 ⇒ `false`。
fn is_wired(root: &Path, element: &ArchiElement) -> bool {
    let Some(entry) = element.entry.as_deref() else {
        return false;
    };
    if entry == paths::ENTRY_NONE {
        return false;
    }
    let Some(normalized) = paths::checked_root(entry) else {
        return false;
    };
    let Ok(source) = fs::read_to_string(root.join(&normalized)) else {
        return false;
    };
    match paths::language_of(&normalized) {
        paths::Language::TypeScript => source.contains("apiGen"),
        _ => {
            source.lines().any(|line| {
                let trimmed = line.trim();
                trimmed.contains("#[path") && trimmed.contains("api_gen")
            }) || source.contains("mod api_gen;")
        }
    }
}

/// 实现入口里的 TS 认领：`(S2 见证, S3 构造面认领)`。
///
/// S2 = 一行同时含 `satisfies` / `typeof` / `apiGen`（`<名> satisfies typeof apiGen.<名>;`）；
/// S3 = 一行同时含 `typeof` / `apiGen` / `class`（`export const X: typeof apiGen.X = class {…}`）。
/// 读不到入口 / 非 TS ⇒ 双 `false`。
fn entry_claims(root: &Path, element: &ArchiElement) -> (bool, bool) {
    let Some(entry) = element.entry.as_deref() else {
        return (false, false);
    };
    if entry == paths::ENTRY_NONE {
        return (false, false);
    }
    let Some(normalized) = paths::checked_root(entry) else {
        return (false, false);
    };
    if paths::language_of(&normalized) != paths::Language::TypeScript {
        return (false, false);
    }
    let Ok(source) = fs::read_to_string(root.join(&normalized)) else {
        return (false, false);
    };
    let mut witnessed = false;
    let mut constructor_claimed = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.contains("satisfies") && trimmed.contains("typeof") && trimmed.contains("apiGen")
        {
            witnessed = true;
        }
        if trimmed.contains("typeof") && trimmed.contains("apiGen") && trimmed.contains("class") {
            constructor_claimed = true;
        }
    }
    (witnessed, constructor_claimed)
}

/// 协议地址与文档路径的并列投影（**只报文件在案事实**）：`apiPath` 在盘才给串。
///
/// 模型结构坏（[`elements_of`] 的停摆态）⇒ 取不到元素表，按「元素缺席」投影。
pub fn api_ref(root: &Path, fqn: &str) -> ArchiApiRef {
    let elements = elements_of(root).unwrap_or_default();
    match elements.iter().find(|candidate| candidate.fqn == fqn) {
        Some(element) => api_ref_of(root, element),
        None => ArchiApiRef {
            contract_path: paths::contract_path(root, fqn)
                .filter(|path| path.is_file())
                .map(|path| display(root, &path)),
            api_path: None,
        },
    }
}

/// 同一投影的元素形态入口（消费方已有元素时用，省一次模型查找）。
pub fn api_ref_of(root: &Path, element: &ArchiElement) -> ArchiApiRef {
    ArchiApiRef {
        contract_path: paths::contract_path(root, &element.fqn)
            .filter(|path| path.is_file())
            .map(|path| display(root, &path)),
        api_path: paths::api_path(root, element)
            .filter(|path| path.is_file())
            .map(|path| display(root, &path)),
    }
}

/// 模型元素表（`path` 非空判据的输入；模型目录缺席 → 空表）。
///
/// **取材单点**：经 [`crate::dto::graph_view`]（画布 / 漂移门禁 / 工具侧同一入口），
/// MUST NOT 自行 `parse_dir` 再抄一份元素投影。结构诊断 ⇒ `Err(ApiError::Element)`。
pub(crate) fn elements_of(root: &Path) -> Result<Vec<ArchiElement>, ApiError> {
    let graph = crate::dto::graph_view(root)
        .map_err(|_| ApiError::Element("模型读取失败（接口面的元素表来源）".to_owned()))?;
    if !graph.diagnostics.is_empty() {
        return Err(ApiError::Element(crate::dto::graph_diagnostics_error(
            &graph.diagnostics,
        )));
    }
    Ok(graph.elements)
}

/// 父链一跳再导出别名（DD10）：按 `.` 逐级截 `target_fqn` 的祖先前缀，对每个在模型里
/// 且协议在盘的祖先读协议声明集——祖先的协议 reexport 带别名且被再导出的名字属于本元素
/// （本元素协议声明面或实现导出面）⇒ `{ name, element: 祖先, alias }`。结果按
/// `(name, element, alias)` 字典序（确定性）。一跳、零全仓扫描。
pub(crate) fn reexport_aliases_of(
    root: &Path,
    elements: &[ArchiElement],
    target_fqn: &str,
) -> Vec<ArchiReexportAlias> {
    let Some(target) = elements.iter().find(|element| element.fqn == target_fqn) else {
        return Vec::new();
    };
    let mut own: BTreeSet<String> = element_symbols(root, elements, target)
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    if let Some(rel) = paths::api_rel(target) {
        if let Ok(source) = fs::read_to_string(root.join(&rel)) {
            let set = match paths::language_of(&rel) {
                paths::Language::Rust => extract::rust::extract_protocol(&rel, &source),
                paths::Language::TypeScript => extract::ts::extract_protocol(&rel, &source),
                paths::Language::Unknown => Ok(ProtocolSet::default()),
            };
            if let Ok(set) = set {
                own.extend(set.names());
            }
        }
    }
    let segments: Vec<&str> = target_fqn.split('.').collect();
    let mut aliases: Vec<ArchiReexportAlias> = Vec::new();
    for depth in 1..segments.len() {
        let ancestor = segments[..depth].join(".");
        let Some(element) = elements.iter().find(|element| element.fqn == ancestor) else {
            continue;
        };
        let Some(rel) = paths::api_rel(element) else {
            continue;
        };
        let Ok(source) = fs::read_to_string(root.join(&rel)) else {
            continue;
        };
        let set = match paths::language_of(&rel) {
            paths::Language::Rust => extract::rust::extract_protocol(&rel, &source),
            paths::Language::TypeScript => extract::ts::extract_protocol(&rel, &source),
            paths::Language::Unknown => Ok(ProtocolSet::default()),
        };
        let Ok(set) = set else {
            continue;
        };
        for reexport in set.reexports {
            let Some(alias) = reexport.alias.clone() else {
                continue;
            };
            if !own.contains(&reexport.name) {
                continue;
            }
            aliases.push(ArchiReexportAlias {
                name: reexport.name,
                element: ancestor.clone(),
                alias,
            });
        }
    }
    aliases.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.element.cmp(&right.element))
            .then_with(|| left.alias.cmp(&right.alias))
    });
    aliases
}

/// `EntryProblem` 的一句话理由（「为什么这个入口不可用」）——与 `check` 的入口文案同源
/// （同一 `EntryProblem` 两值，零第二份判据）。`dto` 的 `resolvedEntry.problem` 复用本函数。
pub(crate) fn entry_problem_reason(problem: &paths::EntryProblem) -> String {
    match problem {
        paths::EntryProblem::Malformed { entry } => {
            format!("`{entry}` 形态非法（MUST 是 repo 相对 POSIX 路径）")
        }
        paths::EntryProblem::NotOnDisk { entry } => format!("`{entry}` 不在盘上"),
    }
}

/// 绝对路径 → repo 相对 POSIX 串（剥 root 前缀、`\` → `/`）。
///
/// **跨 crate 唯一单点**（D55）：`archi-runtime` 经 `archi::display` 生成 repo
/// 相对串；其它 crate MUST NOT 再持一份逐字实现。
pub fn display(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_owned()
}

#[cfg(test)]
mod check_test;
#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod paths_test;
