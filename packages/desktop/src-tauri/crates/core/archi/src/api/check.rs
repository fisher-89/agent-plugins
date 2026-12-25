//! 十二条接口判据的单点求值：`check(ApiCheckInput) -> Vec<ArchiApiFinding>`。
//!
//! **求值序固定：并列段三步 + 实现段首错 + 红线段两闸 + 接线段一闸**：
//!
//! ```text
//! 并列段（各报一条、不短路）
//!   ⓐ apiMissing     协议地址可派生而 i 文件不在盘（warn）
//!     apiUnexpected  `api = "none"` 而 i 文件在盘（自相矛盾）
//!   ⓑ docMissing      派生 `<叶段>.md` 不在盘（与 `api` 三态无关）
//!   ⓒ apiEntryMissing entry_state ∈ {未声明, Invalid}（`"none"` / 有值零条）
//!
//! 实现段（前置 = 协议地址可派生 ∧ i 文件在盘；单支首错）
//!   ① apiUnfulfilled 协议声明集有名字而实现导出集里没有
//!   ② apiUndeclared  实现 external 导出未在协议声明（只报非 Function）
//!
//! pair 锚点
//!   ⓐ apiNestedCrossCrate → ⓑ apiShadowing → ⓒ apiRelationMismatch
//!   ⓓ protocolForeignDep → ⓔ protocolUndeclaredDep（射程 = 收录集）
//!
//! 接线段（元素锚点、逐元素至多一条）
//!   protocolUnlinked  S1 接线 / S2 见证 / S3 class 构造面认领（warn）
//! ```
//!
//! **协议声明集是唯一凭据**：读面只从协议文件取接口事实，MUST NOT 并读文档正文。
//! **名字比较逐字相等**：协议即源码标识符，MUST NOT 大小写折叠或驼峰归一。
//!
//! **零第二份判定**：本文件是十二条判据的唯一实现，命令面（`archi_drift`）与门禁面
//! （`LocalArchiCheck`）都经 [`crate::api::check`] 抵达这里。
//!
//! 边界：纯读 `input`（零读盘、零写盘、零 spawn）。

use std::collections::BTreeSet;

use crate::drift::fact::ElementFacts;
use crate::drift::report::{
    severity, ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind, ArchiDriftOccurrence,
};
use crate::dto::{ArchiElement, EntryAbsence};

use super::extract::{ApiSymbol, ApiSymbolKind, ProtocolSet, SymbolFace, Visibility};
use super::paths::{self, EntryProblem, EntryState, Language};
use super::ApiCheckInput;

/// 开放分类的单点打标（八组）：`entry` / `contract` / `relation` / `reexport` /
/// `nesting` / `protocol` / `doc` / `api`。
pub fn category_of(kind: ArchiApiFindingKind) -> &'static str {
    match kind {
        ArchiApiFindingKind::ApiEntryMissing | ArchiApiFindingKind::ApiUnexpected => "entry",
        ArchiApiFindingKind::ApiUnfulfilled | ArchiApiFindingKind::ApiUndeclared => "contract",
        ArchiApiFindingKind::ApiRelationMismatch => "relation",
        ArchiApiFindingKind::ApiShadowing => "reexport",
        ArchiApiFindingKind::ApiNestedCrossCrate => "nesting",
        ArchiApiFindingKind::ProtocolForeignDep
        | ArchiApiFindingKind::ProtocolUndeclaredDep
        | ArchiApiFindingKind::ProtocolUnlinked => "protocol",
        ArchiApiFindingKind::DocMissing => "doc",
        ArchiApiFindingKind::ApiMissing => "api",
    }
}

/// 十二判据求值（单点实现；返回前不做排序——排序在 [`crate::api::check`] 的对外入口）。
pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding> {
    let mut findings: Vec<ArchiApiFinding> = Vec::new();
    let facts = input.facts;
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let doc_present = input
            .doc_present
            .get(&element.fqn)
            .copied()
            .unwrap_or(false);
        let protocol_rel = input.protocol_rel.get(&element.fqn).cloned();
        let protocol = input.protocols.get(&element.fqn);
        let disabled = element.api.as_deref() == Some(paths::ENTRY_NONE);
        let address = paths::api_rel(element);
        // 并列段 ⓐ：协议在盘与否 × `api` 三态（两个方向的同一份资产缺口）
        if disabled {
            // `api = "none"`：协议地址由 `entry` 派生（模型改了 `api` 但文件仍在盘）
            let derived = paths::api_rel(&ArchiElement {
                api: None,
                ..element.clone()
            });
            if derived
                .as_ref()
                .is_some_and(|rel| input.root.join(rel).is_file())
            {
                findings.push(finding(
                    ArchiApiFindingKind::ApiUnexpected,
                    element,
                    None,
                    format!(
                        "元素 {} 声明 `api = \"none\"`（尚未定义 i 文件），但协议地址上存在 i 文件——要么删该协议文件，要么改 `api`（去掉 `\"none\"`）",
                        element.fqn
                    ),
                    Vec::new(),
                    facts,
                ));
            }
        } else if address.is_some() && protocol_rel.is_none() {
            findings.push(api_missing(element, facts));
        }
        // 并列段 ⓑ：派生文档不在盘（与 `api` 三态无关）
        if !doc_present {
            findings.push(doc_missing(input.root, element, facts));
        }
        // 并列段 ⓒ：入口债
        let state = paths::entry_state(input.root, element);
        if matches!(
            state,
            EntryState::Absent(EntryAbsence::Undeclared) | EntryState::Invalid(_)
        ) {
            findings.push(finding(
                ArchiApiFindingKind::ApiEntryMissing,
                element,
                None,
                entry_missing_message(element, &state),
                Vec::new(),
                facts,
            ));
        }
        // 接线段：有协议文件才判（无协议 ⇒ 无「接线」这一说）
        let Some(protocol) = protocol else {
            continue;
        };
        let language = paths::entry_language(&state);
        let symbols = input
            .symbols
            .get(&element.fqn)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let rel = protocol_rel.clone().unwrap_or_default();
        // 实现段 ① 协议 → 代码缺失
        if let Some(found) = unfulfilled(element, protocol, symbols, &rel, facts, language) {
            findings.push(found);
            continue;
        }
        // 实现段 ② 完备性
        if let Some(found) = undeclared(element, protocol, symbols, &rel, facts) {
            findings.push(found);
        }
    }

    // pair 锚点
    nested_cross_crate(&input, &mut findings);
    shadowing(&input, &mut findings);
    relation_mismatches(&input, &mut findings);
    foreign_deps(&input, &mut findings);
    undeclared_deps(&input, &mut findings);
    // 接线段（元素锚点、逐元素至多一条）
    unlinked(&input, &mut findings);
    findings
}

/// `docMissing` 的唯一文案：派生 `<叶段>.md` 不在盘。
fn doc_missing(
    root: &std::path::Path,
    element: &ArchiElement,
    facts: &ElementFacts,
) -> ArchiApiFinding {
    let expected = paths::contract_path(root, &element.fqn)
        .map(|path| super::display(root, &path))
        .unwrap_or_else(|| format!("<无法派生：FQN `{}` 形态非法>", element.fqn));
    finding(
        ArchiApiFindingKind::DocMissing,
        element,
        None,
        format!(
            "元素 {} 的派生文档不在盘：{expected}——文档写理由（为什么这样切 / 有什么坑 / 什么不归它管），协议写入口同级的 `<入口主干>.i.<ext>`",
            element.fqn
        ),
        Vec::new(),
        facts,
    )
}

/// `apiMissing`：协议地址可派生而 i 文件不在盘（warn）。
fn api_missing(element: &ArchiElement, facts: &ElementFacts) -> ArchiApiFinding {
    let expected = paths::api_rel(element).unwrap_or_else(|| "<派生不出>".to_owned());
    finding(
        ArchiApiFindingKind::ApiMissing,
        element,
        None,
        format!(
            "元素 {} 应有一份协议而 i 文件不在盘：{expected}——按该包原生语言手写协议（Rust `trait Ops` 默认体 + `pub struct/enum/type`；TS `export declare`）；本模块确实无公共 API 就写 `api = \"none\"`",
            element.fqn
        ),
        Vec::new(),
        facts,
    )
}

/// 并列段 ⓒ 的文案：按三态与 `EntryProblem` 分列理由。
fn entry_missing_message(element: &ArchiElement, state: &EntryState) -> String {
    match state {
        EntryState::Resolved { entry, .. } => {
            format!("元素 {} 已解析出可用入口 {entry}", element.fqn)
        }
        EntryState::Absent(EntryAbsence::Undeclared) => format!(
            "元素 {} 未声明 `entry`（设计阶段，warn）——补显式 `entry`，或写 `entry = \"none\"` 明说无入口",
            element.fqn
        ),
        EntryState::Absent(EntryAbsence::Disabled) => format!(
            "元素 {} 写了 `entry = \"none\"`（明说无入口）——本判据零条",
            element.fqn
        ),
        EntryState::Invalid(EntryProblem::Malformed { entry }) => format!(
            "元素 {} 声明的入口 `{entry}` 形态非法：入口 MUST 是 repo 相对 POSIX 路径且以源文件扩展名结尾（无绝对前缀 / 盘符 / `..` 段 / 空段）",
            element.fqn
        ),
        EntryState::Invalid(EntryProblem::NotOnDisk { entry }) => format!(
            "元素 {} 声明的入口 `{entry}` 尚未落地（契约先行中间态）——源文件落地后本条自动消失",
            element.fqn
        ),
    }
}

/// `apiUnfulfilled`：协议声明集有名字而实现导出集里没有。
///
/// 存在性按 `kind + name` 判、**不按 face 分叉**；`#[cfg(test)]` 子树里的符号不进实现面
/// （[`Visibility::TestOnly`]）。
fn unfulfilled(
    element: &ArchiElement,
    protocol: &ProtocolSet,
    symbols: &[ApiSymbol],
    rel: &str,
    facts: &ElementFacts,
    language: Language,
) -> Option<ArchiApiFinding> {
    let symbols: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.visibility != Visibility::TestOnly)
        .collect();
    let mut missing: Vec<String> = Vec::new();
    let mut occurrences: Vec<ArchiDriftOccurrence> = Vec::new();
    for declared in &protocol.symbols {
        // 存在性按名字判：签名与归属由见证（`impl Ops for ()` / `satisfies`）与编译器判，
        // 本判据只问「实现导出集里有没有这个名字」——Rust 关联函数（`owner` 非空）同样算数。
        let present = symbols.iter().any(|symbol| symbol.name == declared.name);
        if present {
            continue;
        }
        missing.push(declared.name.clone());
        occurrences.push(ArchiDriftOccurrence {
            file: rel.to_owned(),
            line: declared.line,
            specifier: Some(declared.name.clone()),
            type_only: false,
        });
    }
    if missing.is_empty() {
        return None;
    }
    let mut message = format!(
        "协议 {rel} 声明了 {} 但实现导出集里没有（实现导出集：{}）",
        missing.join(" / "),
        if symbols.is_empty() {
            "空".to_owned()
        } else {
            symbols
                .iter()
                .map(|symbol| symbol.name.as_str())
                .collect::<Vec<&str>>()
                .join(" / ")
        }
    );
    let remedies = remedies(language);
    if !remedies.is_empty() {
        message.push_str("——出路：");
        message.push_str(&remedies.join("；"));
    }
    Some(finding(
        ArchiApiFindingKind::ApiUnfulfilled,
        element,
        Some(missing.join(" / ")),
        message,
        occurrences,
        facts,
    ))
}

/// 实现形态的出路文案（按入口语言分派；原生协议口径，零旧 IDL 词汇）。
fn remedies(language: Language) -> Vec<&'static str> {
    match language {
        Language::Rust => vec![
            "实现侧写 `pub fn` / `pub struct`（签名照抄协议）；元素对外面经 `#[path = \"<入口主干>.i.rs\"] pub mod api_gen;` 接线",
            "签名写在 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；`impl Ops for () {}` 是空见证",
        ],
        Language::TypeScript => vec![
            "实现侧写 `export function` / `export const`",
            "见证写 `<名> satisfies typeof apiGen.<名>;`（先 `import type * as apiGen from './x.i'`）",
        ],
        Language::Unknown => vec!["按元素语言的公开导出形态补实现（本元素未解析出入口语言）"],
    }
}

/// 完备性判据 `apiUndeclared`：实现 external 导出集 − 协议声明集（**只报非 Function**，
/// 且 type-only 来源的符号不算新的对外承诺）。
fn undeclared(
    element: &ArchiElement,
    protocol: &ProtocolSet,
    symbols: &[ApiSymbol],
    rel: &str,
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let declared: BTreeSet<String> = protocol.names().into_iter().collect();
    let mut undeclared: Vec<&str> = symbols
        .iter()
        .filter(|symbol| symbol.visibility == Visibility::External)
        .filter(|symbol| !symbol.type_only)
        .filter(|symbol| symbol.kind != ApiSymbolKind::Function)
        .filter(|symbol| symbol.owner.is_none())
        .map(|symbol| symbol.name.as_str())
        .filter(|name| !declared.contains(*name))
        .collect();
    undeclared.sort_unstable();
    undeclared.dedup();
    if undeclared.is_empty() {
        return None;
    }
    let _ = (element, rel);
    Some(finding(
        ArchiApiFindingKind::ApiUndeclared,
        element,
        Some(undeclared.join(" / ")),
        format!(
            "元素 {} 有 external 导出未在协议声明：{}——把它们写进协议（`pub struct/enum/type` / `export interface|type`），或降为内部（去 `pub` / 去 `export`）",
            element.fqn,
            undeclared.join(" / ")
        ),
        Vec::new(),
        facts,
    ))
}

/// pair 锚点 `apiShadowing`：父协议类型名集 ∩ 直接子元素协议类型名集非空。
fn shadowing(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(parent) = input.protocols.get(&element.fqn) else {
            continue;
        };
        let parent_names: BTreeSet<String> = parent.type_names().into_iter().collect();
        if parent_names.is_empty() {
            continue;
        }
        for child in children_of(element, input.elements) {
            let Some(child_set) = input.protocols.get(&child.fqn) else {
                continue;
            };
            let shared: Vec<String> = child_set
                .type_names()
                .into_iter()
                .filter(|name| parent_names.contains(name))
                .collect();
            if shared.is_empty() {
                continue;
            }
            findings.push(finding(
                ArchiApiFindingKind::ApiShadowing,
                element,
                Some(child.fqn.clone()),
                format!(
                    "父协议 {} 与子元素 {} 的类型名交集非空：{}——父子协议的类型名必须互斥",
                    element.fqn,
                    child.fqn,
                    shared.join(" / ")
                ),
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// pair 锚点 `apiRelationMismatch`：关系 `apis` / `types` 的每个名字 MUST 在目标元素的
/// **协议声明集**里；目标无协议地址（`api = "none"` / `path` 空 / 派生不出）时判不了、不报。
fn relation_mismatches(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for relation in input.relations {
        let Some(target) = input.protocols.get(&relation.to) else {
            continue;
        };
        let Some(from) = input
            .elements
            .iter()
            .find(|element| element.fqn == relation.from)
        else {
            continue;
        };
        let declared: BTreeSet<String> = target.names().into_iter().collect();
        let lists: [(&str, &[String]); 2] = [
            ("apis", relation.apis.as_slice()),
            ("types", relation.types.as_slice()),
        ];
        for (list, names) in lists {
            for name in names {
                if declared.contains(name) {
                    continue;
                }
                findings.push(finding(
                    ArchiApiFindingKind::ApiRelationMismatch,
                    from,
                    Some(relation.to.clone()),
                    format!(
                        "关系 {} → {} 的 `{list}` 名单 `{name}` 不在目标元素的协议声明集（`trait Ops` 方法 / `pub` 类型 / 协议 reexport）——先在目标协议声明，或改引已声明的名字",
                        relation.from, relation.to
                    ),
                    Vec::new(),
                    input.facts,
                ));
            }
        }
    }
}

/// pair 锚点 `apiNestedCrossCrate`：父子元素的 crate 根不同。
fn nested_cross_crate(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(parent_crate) = paths::crate_root(&element.path) else {
            continue;
        };
        for child in children_of(element, input.elements) {
            let Some(child_crate) = paths::crate_root(&child.path) else {
                continue;
            };
            if child_crate == parent_crate {
                continue;
            }
            findings.push(finding(
                ArchiApiFindingKind::ApiNestedCrossCrate,
                element,
                Some(child.fqn.clone()),
                format!(
                    "父元素 {} 与子元素 {} 的所属包根不同（{parent_crate} vs {child_crate}）——嵌套元素父子必须同属一个包，跨包不可表达",
                    element.fqn, child.fqn
                ),
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// 红线 R1a（pair 锚点 `protocolForeignDep`）：协议的 `use` / `import` 只能指向**别的元素
/// 的协议文件**（+ std / 外部类型库）。
///
/// **射程 = TOML 收录集**（`input.protocols` 只含收录集内且协议在盘的元素）；盘上其他
/// `*.i.*` 零 finding。
fn foreign_deps(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        let Some(protocol) = input.protocols.get(&element.fqn) else {
            continue;
        };
        let rel = input
            .protocol_rel
            .get(&element.fqn)
            .cloned()
            .unwrap_or_default();
        for import in &protocol.imports {
            if import.protocol || is_external_path(&import.path) {
                continue;
            }
            findings.push(finding(
                ArchiApiFindingKind::ProtocolForeignDep,
                element,
                Some(import.path.clone()),
                format!(
                    "协议 {rel} 的 `use` / `import` 指向非协议文件 `{}`（第 {} 行）——协议的依赖只能是别的元素的协议文件（`…::api_gen::X` / `'./y.i'`）与 std / 外部类型库；签名见证写 `super::…`（那是路径引用，不是 `use`）",
                    import.path, import.line
                ),
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// 红线 R1b（pair 锚点 `protocolUndeclaredDep`）：协议的 `use` / `import` 到的
/// `(目标元素, 名字)` MUST 在 relation 的 `apis ∪ types` 里（手写名单 = oracle，D11）。
fn undeclared_deps(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        let Some(protocol) = input.protocols.get(&element.fqn) else {
            continue;
        };
        let rel = input
            .protocol_rel
            .get(&element.fqn)
            .cloned()
            .unwrap_or_default();
        let mut listed: BTreeSet<&str> = BTreeSet::new();
        for relation in input
            .relations
            .iter()
            .filter(|relation| relation.from == element.fqn)
        {
            listed.extend(relation.apis.iter().map(String::as_str));
            listed.extend(relation.types.iter().map(String::as_str));
        }
        for import in &protocol.imports {
            if !import.protocol {
                continue;
            }
            for name in &import.names {
                if listed.contains(name.as_str()) {
                    continue;
                }
                findings.push(finding(
                    ArchiApiFindingKind::ProtocolUndeclaredDep,
                    element,
                    Some(name.clone()),
                    format!(
                        "协议 {rel} 第 {} 行 `use` / `import` 了 `{name}`（来自 `{}`），但 relation 的 `apis ∪ types` 未列该名——把 `{name}` 补进对应关系的名单，或改引已声明的名字",
                        import.line, import.path
                    ),
                    Vec::new(),
                    input.facts,
                ));
            }
        }
    }
}

/// 接线段（元素锚点 `protocolUnlinked`、逐元素至多一条）：软性继承三条链接。
///
/// S1 use/import 接线 → S2 见证（Rust `impl Ops for ()` / TS `satisfies typeof apiGen.x`）
/// → S3 TS class 构造面认领（`export const X: typeof apiGen.X = class { … }`，仅当协议
/// 声明了 class 时才有这一面）。缺失链接合并成一条，`message` 逐条点名缺哪条与期望落点
/// 文件；恒 `warn`。
fn unlinked(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        let Some(protocol) = input.protocols.get(&element.fqn) else {
            continue;
        };
        let rel = input
            .protocol_rel
            .get(&element.fqn)
            .cloned()
            .unwrap_or_default();
        let wired = input.wired.get(&element.fqn).copied().unwrap_or(false);
        let state = paths::entry_state(input.root, element);
        let language = paths::entry_language(&state);
        let entry = element
            .entry
            .clone()
            .filter(|entry| entry != paths::ENTRY_NONE)
            .unwrap_or_else(|| "<入口>".to_owned());
        let basename = rel
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("<协议>");
        let mut missing: Vec<String> = Vec::new();
        if !wired {
            missing.push(format!(
                "元素 {} 的协议 {rel} 未接线（S1）：在实现入口 {entry} 写 `#[path = \"{basename}\"] pub mod api_gen;`（Rust）/ `import type * as apiGen from './{basename}';`（TS）——不新增接线时本条为真实债读数",
                element.fqn
            ));
        }
        if !protocol.witnessed {
            missing.push(format!(
                "元素 {} 的协议 {rel} 缺见证（S2）：Rust 写 `impl Ops for () {{}}`（空见证；签名在 `trait Ops` 默认体里转发 `super::` 同名实现）；TS 写 `<名> satisfies typeof apiGen.<名>;`——见证是可选的门，缺它时签名不符不会被编译器捕获",
                element.fqn
            ));
        }
        if language == Language::TypeScript
            && protocol_has_class(protocol)
            && !protocol.constructor_claimed
        {
            missing.push(format!(
                "元素 {} 的协议 {rel} 缺构造面认领（S3 constructor）：TS 类协议在实现入口 {entry} 写 `export const <类名>: typeof apiGen.<类名> = class {{ … }}`——类值侧认领可选，缺它时构造面不符不会被编译器捕获",
                element.fqn
            ));
        }
        if missing.is_empty() {
            continue;
        }
        let message = if missing.len() == 1 {
            missing.remove(0)
        } else {
            format!(
                "元素 {} 的协议 {rel} 软性继承缺多条链接（逐元素至多一条）：{}",
                element.fqn,
                missing.join("；")
            )
        };
        findings.push(finding(
            ArchiApiFindingKind::ProtocolUnlinked,
            element,
            None,
            message,
            Vec::new(),
            input.facts,
        ));
    }
}

/// 协议声明集是否含 class（`export declare class` = `Type` + `face = Both`）。
fn protocol_has_class(protocol: &ProtocolSet) -> bool {
    protocol
        .symbols
        .iter()
        .any(|symbol| symbol.kind == ApiSymbolKind::Type && symbol.face == SymbolFace::Both)
}

/// 外部路径判据（std / 外部类型库）：Rust 非 `crate::` / `self::` / `super::` 前缀的模块
/// 路径一律视为外部；TS 不以 `.` 起手的 specifier 为外部包。
fn is_external_path(path: &str) -> bool {
    if path.is_empty() {
        return true;
    }
    if path.starts_with('.') {
        return false;
    }
    let head = path.split("::").next().unwrap_or(path);
    !matches!(head, "crate" | "self" | "super")
}

/// 直接子元素（FQN 前缀相邻：`<父>.<末段>` 且无更深的点）。
fn children_of<'a>(parent: &ArchiElement, elements: &'a [ArchiElement]) -> Vec<&'a ArchiElement> {
    let prefix = format!("{}.", parent.fqn);
    elements
        .iter()
        .filter(|candidate| {
            candidate
                .fqn
                .strip_prefix(&prefix)
                .is_some_and(|tail| !tail.is_empty() && !tail.contains('.'))
        })
        .collect()
}

/// 条目构造（`category` 只经 [`category_of`] 打标、档位只经 [`severity`] 派生）。
///
/// **P3 家族的「不可判」降级在这里叠加一次**（只降不升）：该元素的引用方文件命中
/// `scan.unresolved[]` ⇒ `warn`，文案点名命中的 file / message。
fn finding(
    kind: ArchiApiFindingKind,
    element: &ArchiElement,
    target: Option<String>,
    message: String,
    occurrences: Vec<ArchiDriftOccurrence>,
    facts: &ElementFacts,
) -> ArchiApiFinding {
    let mut tier = severity(kind, facts.has_code(&element.fqn));
    let mut message = message;
    if matches!(kind, ArchiApiFindingKind::ApiUnfulfilled) && facts.unresolved(&element.fqn) {
        tier = ApiFindingSeverity::Warn;
        message.push_str(&format!(
            "（不可判降级：该元素的引用方文件命中 unresolved——{}）",
            facts.unresolved_notes(&element.fqn).join("；")
        ));
    }
    ArchiApiFinding {
        kind,
        category: category_of(kind).to_owned(),
        element: Some(element.fqn.clone()),
        target,
        message,
        occurrences,
        tier,
    }
}
