//! 十一契约判据的单点求值：`check(ApiCheckInput) -> Vec<ArchiApiFinding>`。
//!
//! **求值序固定：资产段并列 + 实现段首错**（资产段不短路——两份资产是两个对象的两份
//! 缺口，让一方遮住另一方等于让债隐身；实现段是同一对象的缺口进阶，故首错）：
//!
//! ```text
//! 资产段（P4，并列、各报一条、不短路）
//!   ⓐ schemaMissing   `api = declared` 而派生 `<叶段>.schema.json` 不在盘
//!   ⓑ docMissing      派生 `<叶段>.md` 不在盘
//!
//! 实现段（单支首错；`api` 状态分两支）
//!   `api = declared`：
//!     ① schema 不在盘 ⇒ 短路（无声明集，后续无对象可判）
//!     ② apiEntryMissing entry_state = Absent / Invalid（code 面的结构前提）
//!     ③ apiMissing      schema 在盘时：接口声明 op / `$defs` 类型而代码导出集里没有
//!     ④ 一致性（首条命中即停）：apiSignatureMismatch → apiConstructorDeclared
//!     ⑤ 完备性 apiUndeclared（声明集前提 = schema 在盘；恒产出、每元素至多一条）
//!   `api = none`：
//!     ① apiUnexpected   `<叶段>.schema.json` 在盘 ⇒ 留白被违反（必须先判）
//!     ② docMissing      派生 `<叶段>.md` 不在盘
//!
//! pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
//!   ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing
//! ```
//!
//! **档位在构造期一次定死**（唯一来源 [`severity`]，入参是判据类别 × 元素事实）：P1 五
//! 项恒 `error`、P2 恒 `warn`、P3 两项随「元素是否有代码」两档、P4 两项恒 `warn`、
//! `apiEntryMissing`（判不了）恒 `warn`。**P3 两项另叠加一条降级**（只降不升）：该元素的
//! 引用方文件命中 `scan.unresolved[]` ⇒ `warn` 且文案点名成因（取数面是 under-approx，
//! 「代码里没有」是缺席证据而非反证）。漂移侧 ①/①ᵃ 的档位与降级 MUST NOT 在本文件出现
//! （归 `drift` 单点）。
//!
//! **不存在「接口面启用」这一层前置**：全元素参与，冷启动态由 `schemaMissing` 读数表达。
//!
//! **`$defs` 只读接口定义文件**（`input.schemas`），MUST NOT 并读文档正文：接口真相的
//! 唯一持有者是 `.schema.json`，文档无结构。
//!
//! **类型词汇与归一单点**（D43）：逻辑类型词汇、位置词汇与短形写出点各只有一份，全在
//! [`extract`] 内（本文件零位置表、零短形拼装）。接口侧签名经 [`extract::signature_of`]、
//! 代码侧经取数器的归一签名函数——两者同一短形词汇，本文件只调用不自建；「位置 × 语言 →
//! 文本形」的映射只在 [`super::emit`]。
//!
//! **零第二份判定**：本文件是十一条判据的唯一实现，命令面（`archi_drift`）与门禁面
//! （`LocalArchiCheck`）都经 [`crate::api::check`] 抵达这里。
//!
//! 边界：纯读 `input`（零读盘、零写盘、零 spawn）。

use std::collections::BTreeSet;

use serde_json::Value;

use crate::drift::fact::ElementFacts;
use crate::drift::report::{
    severity, ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind, ArchiDriftOccurrence,
};
use crate::dto::{ApiStatus, ArchiElement};

use super::contract::{is_constructor, is_reexport_entry, Contract};
use super::extract::{self, ApiSymbol, ApiSymbolKind};
use super::paths::{self, EntryProblem, EntryState};
use super::ApiCheckInput;

/// 开放分类的单点打标（八值）：新增分类只改本函数，不动枚举、不动 `ALL`、不动金样
/// 词汇对拍。
///
/// **`doc` / `schema` 各自单成员**（`docMissing` / `schemaMissing`）：两份资产是两个
/// 对象的两份缺口，分组随资产分立——MUST NOT 为「只剩一个成员的分组」做合并或改名。
pub fn category_of(kind: ArchiApiFindingKind) -> &'static str {
    match kind {
        ArchiApiFindingKind::ApiEntryMissing | ArchiApiFindingKind::ApiUnexpected => "entry",
        ArchiApiFindingKind::ApiMissing | ArchiApiFindingKind::ApiUndeclared => "contract",
        ArchiApiFindingKind::ApiSignatureMismatch => "signature",
        ArchiApiFindingKind::ApiShadowing | ArchiApiFindingKind::ApiRefMissing => "reexport",
        ArchiApiFindingKind::ApiNestedCrossCrate => "nesting",
        ArchiApiFindingKind::ApiConstructorDeclared => "constructor",
        ArchiApiFindingKind::DocMissing => "doc",
        ArchiApiFindingKind::SchemaMissing => "schema",
    }
}

/// 十一判据求值（单点实现；返回前不做排序——排序在 [`crate::api::check`] 的对外入口）。
///
/// 资产段并列（`schemaMissing` / `docMissing` 各报一条、不短路）；实现段首错（`api =
/// declared` 支四步、`api = none` 支两步）；三条 pair 锚点在元素循环之外，与元素锚点互不
/// 挤占。推入序不承载语义（对外入口按 `(kind, element, target)` 稳定排序），「先算谁」只
/// 约束短路关系。
pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding> {
    let mut findings: Vec<ArchiApiFinding> = Vec::new();
    let facts = input.facts;
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        // 资产事实由装载期 / 派生路径一次取（check 侧零读盘）
        let doc_present = input
            .doc_present
            .get(&element.fqn)
            .copied()
            .unwrap_or(false);
        let schema_present =
            paths::schema_path(input.root, &element.fqn).is_some_and(|path| path.is_file());
        match element.api {
            ApiStatus::None => {
                // ① 留白被违反：派生接口路径上冒出接口定义（与 `doc` 无关，必须先判）
                if schema_present {
                    findings.push(finding(
                        ArchiApiFindingKind::ApiUnexpected,
                        element,
                        None,
                        format!(
                            "元素 {} 声明 `api = none`（本模块无接口面），但派生路径上存在接口定义文件——要么删掉 `{}`，要么把模型改成 `declared`",
                            element.fqn,
                            paths::schema_rel(&element.fqn)
                                .unwrap_or_else(|| format!("{}.schema.json", element.fqn))
                        ),
                        Vec::new(),
                        facts,
                    ));
                    continue;
                }
                // ② 派生文档不在盘（P4，恒 warn）
                if !doc_present {
                    findings.push(doc_missing(input.root, element, facts));
                }
                continue;
            }
            ApiStatus::Declared => {}
        }
        // 资产段（并列、各报一条、不短路）：接口定义与文档是两个对象的两份缺口
        if !schema_present {
            findings.push(schema_missing(input.root, element, facts));
        }
        if !doc_present {
            findings.push(doc_missing(input.root, element, facts));
        }
        // 实现段 ①：schema 不在盘 ⇒ 无声明集，`apiEntryMissing` / `apiMissing` / 一致性
        // / 完备性都无对象可判（省下的不是真问题，而是尚不存在的对象）
        if !schema_present {
            continue;
        }
        // 实现段 ②：code 面的结构前提（`entry_state` 非 `Resolved` ⇒ 导出集为空）
        let state = paths::entry_state(input.root, input.elements, element);
        if !matches!(state, EntryState::Resolved { .. }) {
            findings.push(finding(
                ArchiApiFindingKind::ApiEntryMissing,
                element,
                None,
                entry_missing_message(element, &state),
                Vec::new(),
                facts,
            ));
            continue;
        }
        let contract = input
            .contracts
            .iter()
            .find(|contract| contract.fqn == element.fqn);
        let schema = input.schemas.get(&element.fqn);
        let symbols = input
            .symbols
            .get(&element.fqn)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        // 实现段 ③ 接口 → 代码缺失（只剩「有约定无兑现」形态）
        if let Some(found) = missing_contracts(element, contract, schema, symbols, facts) {
            findings.push(found);
            continue;
        }
        // 实现段 ④ 一致性（首条命中即停）：签名 → 构造器
        if let Some(found) = signature_mismatch(element, contract, symbols, facts) {
            findings.push(found);
            continue;
        }
        if let Some(found) = constructor_declared(element, contract, facts) {
            findings.push(found);
            continue;
        }
        // 实现段 ⑤ 完备性判据（恒产出、每元素至多一条；档位 P2 恒 warn）
        if let Some(found) = undeclared(schema, symbols, element, facts) {
            findings.push(found);
        }
    }

    // pair 锚点（不进元素循环、不吃元素名额）：结构前提 → 目标可达性 → 命名冲突
    nested_cross_crate(&input, &mut findings);
    ref_missing(&input, &mut findings);
    shadowing(&input, &mut findings);
    findings
}

/// `docMissing` 的唯一文案（单因单义）：派生 `<叶段>.md` 不在盘，两支同义。
///
/// **不含「入口文档」一类指针措辞**——文档就是文档（产品面内容），与 `api` 状态、
/// 模型 `doc` 字段无关；「接口未写」不归本值。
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
            "元素 {} 的派生文档不在盘：{expected}——文档写理由（为什么这样切 / 有什么坑 / 什么不归它管），接口写同目录的 `.schema.json`",
            element.fqn
        ),
        Vec::new(),
        facts,
    )
}

/// `schemaMissing` 的唯一文案（P4「声明有、资产无」，恒 `warn`）：`api = declared` 而派生
/// 的 `<叶段>.schema.json` 不在盘。
///
/// **「留白」与「文件缺」必须可分**：留白 = 空 schema 在盘（`$defs {}` + `properties {}`），
/// 文件不在盘是缺口——两者都能被装载期跳过，但只有后者该报。
fn schema_missing(
    root: &std::path::Path,
    element: &ArchiElement,
    facts: &ElementFacts,
) -> ArchiApiFinding {
    let expected = paths::schema_path(root, &element.fqn)
        .map(|path| super::display(root, &path))
        .unwrap_or_else(|| format!("<无法派生：FQN `{}` 形态非法>", element.fqn));
    finding(
        ArchiApiFindingKind::SchemaMissing,
        element,
        None,
        format!(
            "元素 {} 声明 `api = declared` 但接口定义不在盘：{expected}——接口写跨过这条边时\n\
             的接触面（导出名 / 签名 / 类型）；本模块确实没有接口面就改成 `api = none`，\n\
             有面但暂时没有导出就写空 schema（`$defs {{}}` + `properties {{}}`）",
            element.fqn
        ),
        Vec::new(),
        facts,
    )
}

/// ① 的文案（R-3）：**按 `EntryProblem` 分列理由**，MUST NOT 只写通用「无入口」。
///
/// 四条判据同报一个 finding kind、同档同分类（入口面因此不需要第 11 个值）；理由只能
/// 落在文案里，故必须点名具体对象——越界目标 / 缺失文件 / 冲突方 FQN / 形态非法的声明值。
fn entry_missing_message(element: &ArchiElement, state: &EntryState) -> String {
    match state {
        EntryState::Resolved { entry, .. } => {
            format!("元素 {} 已解析出可用入口 {entry}", element.fqn)
        }
        EntryState::Absent => {
            let candidates = paths::entry_candidates(element);
            let expected = if candidates.is_empty() {
                "（`path` 为空或形态非法，无候选可派生）".to_owned()
            } else {
                format!(
                    "约定候选 {} 皆不在盘",
                    candidates
                        .iter()
                        .map(|candidate| format!("`{candidate}`"))
                        .collect::<Vec<String>>()
                        .join(" / ")
                )
            };
            format!(
                "元素 {} 无可用入口：未声明 `entry`，且{expected}（目录型根缺 \
                 `index.ts(x)`、或该元素本就没有门）——补约定入口、显式声明 `entry`，\
                 或判 `api = none`",
                element.fqn
            )
        }
        EntryState::Invalid(EntryProblem::Malformed { entry }) => format!(
            "元素 {} 声明的入口 `{entry}` 形态非法：入口 MUST 是 repo 相对 POSIX 路径\
             （无绝对前缀 / 盘符 / `..` 段 / 空段）",
            element.fqn
        ),
        EntryState::Invalid(EntryProblem::OutsidePath { entry }) => format!(
            "元素 {} 声明的入口 `{entry}` 落在该元素的 `path` 之外：入口 MUST 等于某条 \
             `path` 条目，或落在某条目录型 `path` 之内",
            element.fqn
        ),
        EntryState::Invalid(EntryProblem::NotOnDisk { entry }) => format!(
            "元素 {} 声明的入口 `{entry}` 尚未落地（契约先行中间态）——生成面已按声明派生\
             落点；源文件落地后本条自动消失",
            element.fqn
        ),
        EntryState::Invalid(EntryProblem::Duplicated { entry, other_fqn }) => format!(
            "元素 {} 声明的入口 `{entry}` 与元素 {other_fqn} 是同一个文件——\
             一个入口只能属于一个模块",
            element.fqn
        ),
    }
}

/// `apiMissing`：只剩「有约定无兑现」（接口声明了代码里没有的实现）。
///
/// **`$defs` 类型面与 op 面同一条判据、同一次求值**（D44）：两类都**只判存在**（签名
/// 归一致性第一步），共同排除面两条——**构造器双向排除**（`is_constructor` 既不进声明集也
/// 不进导出集）、**透传条目排除**（透传条目在本模块无本地定义，其实现由目标元素承担；判据即
/// [`super::contract::is_reexport_entry`]，不另写一份）。签名不在此判。
/// `ApiSymbolKind::{Type, Trait, Enum}` 与 `Function` 各归各自的面，MUST NOT 交叉。
///
/// **`occurrences.line` 恒 `0`**（D51）：接口定义文件没有 op 级行号
/// （[`ArchiDriftOccurrence::line`] 的既有「位置未知」口径，见 [`declared_types`] 的
/// doc）。
///
/// [`ArchiDriftOccurrence::line`]: crate::drift::report::ArchiDriftOccurrence::line
///
/// **接口文件缺失不归本判据**：装载期不装配该元素的 `Contract`（schema 不在盘即跳过），
/// 故本函数拿到 `None` 直接零命中——「接口未写」由资产段的 `schemaMissing` 报。
fn missing_contracts(
    element: &ArchiElement,
    contract: Option<&Contract>,
    schema: Option<&Value>,
    symbols: &[ApiSymbol],
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let contract = contract?;
    let exports: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.kind == ApiSymbolKind::Function)
        .filter(|symbol| !is_constructor(&symbol.name))
        .collect();
    let types: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| is_type_symbol(symbol.kind))
        .filter(|symbol| !is_constructor(&symbol.name))
        .collect();
    let mut occurrences: Vec<ArchiDriftOccurrence> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for op in &contract.ops {
        if is_constructor(&op.id) {
            continue;
        }
        if exports.iter().any(|symbol| symbol.name == op.id) {
            continue;
        }
        missing.push(op.id.clone());
        occurrences.push(ArchiDriftOccurrence {
            file: contract.file.clone(),
            line: op.line,
            specifier: Some(op.id.clone()),
            type_only: false,
        });
    }
    for name in declared_types(schema) {
        if is_constructor(&name) {
            continue;
        }
        if types.iter().any(|symbol| symbol.name == name) {
            continue;
        }
        missing.push(name.clone());
        occurrences.push(ArchiDriftOccurrence {
            file: contract.file.clone(),
            line: 0,
            specifier: Some(name),
            type_only: false,
        });
    }
    if missing.is_empty() {
        return None;
    }
    Some(finding(
        ArchiApiFindingKind::ApiMissing,
        element,
        Some(missing.join(" / ")),
        format!(
            "接口定义 {} 声明了 {} 但代码导出集里没有实现（代码导出集：{}）",
            contract.file,
            missing.join(" / "),
            if exports.is_empty() {
                "空".to_owned()
            } else {
                exports
                    .iter()
                    .map(|symbol| symbol.name.as_str())
                    .chain(types.iter().map(|symbol| symbol.name.as_str()))
                    .collect::<Vec<&str>>()
                    .join(" / ")
            }
        ),
        occurrences,
        facts,
    ))
}

/// 类型类符号的形态判据（`Type` / `Trait` / `Enum` 同列类型面，D44；`Function` 不在此列）。
fn is_type_symbol(kind: ApiSymbolKind) -> bool {
    matches!(
        kind,
        ApiSymbolKind::Type | ApiSymbolKind::Trait | ApiSymbolKind::Enum
    )
}

/// 接口声明的类型名清单（`$defs` 键集，**透传条目排除**，D44）。
///
/// 取数面是**已装载的接口定义**（`input.schemas`）：它的 `$defs` 恰是本模块自有类型与透传
/// 条目的装配结果——文档无结构、MUST NOT 并读（D17：同一事实的第二个来源必然漂移）。
/// **排除面即 [`super::contract::is_reexport_entry`]**（唯一判据）：透传条目在本模块无本地
/// 定义、其实现由目标元素承担，参与 `apiMissing` 会让每个父子接口恒报缺失。
///
/// **行号取 `0`（位置未知，D51）**：接口定义文件没有条目级行号（`$defs` 是裸 `Map`），
/// 而 [`ArchiDriftOccurrence::line`] 的既有口径已用 `0` 表达「位置未知」（`drift/mod.rs`
/// / `parse/mod.rs` / `scan/mod.rs` 三处先例）——MUST NOT 为凑行号扫文本去数行（那是第二
/// 套解析），也 MUST NOT 为它新增只此一处消费的字段。
///
/// [`ArchiDriftOccurrence::line`]: crate::drift::report::ArchiDriftOccurrence::line
fn declared_types(schema: Option<&Value>) -> Vec<String> {
    let Some(defs) = schema
        .and_then(|value| value.get("$defs"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    defs.iter()
        .filter(|(_, definition)| !is_reexport_entry(definition))
        .map(|(name, _)| name.clone())
        .collect()
}

/// 完备性判据 `apiUndeclared`：代码 `external` 导出集 − 接口 `$defs` 键集（P2 恒
/// `warn`，每元素至多一条、多处名字由 `target` 承载）。
fn undeclared(
    schema: Option<&Value>,
    symbols: &[ApiSymbol],
    element: &ArchiElement,
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let declared: BTreeSet<&str> = schema
        .and_then(|value| value.get("$defs"))
        .and_then(Value::as_object)
        .map(|defs| defs.keys().map(String::as_str).collect())
        .unwrap_or_default();
    let mut undeclared: Vec<&str> = symbols
        .iter()
        .filter(|symbol| symbol.visibility == extract::Visibility::External)
        .filter(|symbol| symbol.kind != ApiSymbolKind::Function)
        .filter(|symbol| !is_constructor(&symbol.name))
        .map(|symbol| symbol.name.as_str())
        .filter(|name| !declared.contains(name))
        .collect();
    undeclared.sort_unstable();
    if undeclared.is_empty() {
        return None;
    }
    Some(finding(
        ArchiApiFindingKind::ApiUndeclared,
        element,
        Some(undeclared.join(" / ")),
        format!(
            "元素 {} 有 external 导出未在接口声明：{}",
            element.fqn,
            undeclared.join(" / ")
        ),
        Vec::new(),
        facts,
    ))
}

/// 一致性第一序 `apiSignatureMismatch`（归一后比对；参数名 / 空白 / 多行排列不参与）。
fn signature_mismatch(
    element: &ArchiElement,
    contract: Option<&Contract>,
    symbols: &[ApiSymbol],
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let contract = contract?;
    let mut occurrences: Vec<ArchiDriftOccurrence> = Vec::new();
    let mut details: Vec<String> = Vec::new();
    for op in &contract.ops {
        if is_constructor(&op.id) {
            continue;
        }
        let Some(symbol) = symbols
            .iter()
            .find(|symbol| symbol.name == op.id && symbol.kind == ApiSymbolKind::Function)
        else {
            continue;
        };
        let declared = extract::signature_of(&op.signature);
        let actual = extract::normalize_signature(symbol);
        if declared == actual {
            continue;
        }
        details.push(format!("{}：接口 {declared} / 代码 {actual}", op.id));
        occurrences.push(ArchiDriftOccurrence {
            file: contract.file.clone(),
            line: op.line,
            specifier: Some(op.id.clone()),
            type_only: false,
        });
    }
    if details.is_empty() {
        return None;
    }
    Some(finding(
        ArchiApiFindingKind::ApiSignatureMismatch,
        element,
        Some(contract.fqn.clone()),
        format!(
            "元素 {} 的接口签名与代码不一致（归一后仍需相等）：{}",
            element.fqn,
            details.join("；")
        ),
        occurrences,
        facts,
    ))
}

/// 一致性第三序 `apiConstructorDeclared`：**模块级** `properties` 声明了构造器（自身矛盾
/// ——构造器由生成器产出：零字段 `object` 自动产 `new()`，类型级构造写进 `$defs.<T>.x-constructor`）。
/// 射程只有 `contract.ops`（模块级 `properties` 的投影）——`$defs` 条目里的类型级构造入口
/// MUST NOT 触发本判据。
fn constructor_declared(
    element: &ArchiElement,
    contract: Option<&Contract>,
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let contract = contract?;
    let op = contract.ops.iter().find(|op| is_constructor(&op.id))?;
    Some(finding(
        ArchiApiFindingKind::ApiConstructorDeclared,
        element,
        Some(op.id.clone()),
        format!(
            "接口定义 {} 的模块级 `properties` 声明了构造器 `{}`——零字段 `object` 由生成器自动产 `new()`，类型级构造写进 `$defs.<T>.x-constructor`；模块级 `properties` MUST NOT 声明它（否则必然误报实现缺失）",
            contract.file, op.id
        ),
        Vec::new(),
        facts,
    ))
}

/// pair 锚点 ⓒ `apiShadowing`：父 `$defs` 键集 ∩ 任一直接子元素 `$defs` 键集非空。
fn shadowing(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(parent_defs) = def_names(input.schemas.get(&element.fqn)) else {
            continue;
        };
        for child in children_of(element, input.elements) {
            let Some(child_defs) = def_names(input.schemas.get(&child.fqn)) else {
                continue;
            };
            let shared: Vec<&str> = parent_defs
                .iter()
                .copied()
                .filter(|name| child_defs.contains(*name))
                .collect();
            if shared.is_empty() {
                continue;
            }
            findings.push(finding(
                ArchiApiFindingKind::ApiShadowing,
                element,
                Some(child.fqn.clone()),
                format!(
                    "父接口 {} 与子元素 {} 的类型名交集非空：{}——父子 `$defs` 名字必须互斥\
                     （glob 重复定义编译器只给 warning，MUST NOT 依赖它兜底）",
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

/// pair 锚点 ⓑ `apiRefMissing`：跨模块 `$ref` 目标的三种问题（文件不存在 / 未 declared / 非直接
/// 子元素）。
fn ref_missing(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(schema) = input.schemas.get(&element.fqn) else {
            continue;
        };
        for (name, reference) in cross_file_refs(schema) {
            let Some(target) = reference_target(&element.fqn, &reference) else {
                continue;
            };
            let target_element = input
                .elements
                .iter()
                .find(|candidate| candidate.fqn == target);
            let adjacent = children_of(element, input.elements)
                .iter()
                .any(|child| child.fqn == target);
            let message = match target_element {
                None => format!(
                    "元素 {} 的 `$ref`（{name}）指向 {target}，但模型里没有该元素",
                    element.fqn
                ),
                Some(candidate) if candidate.api == ApiStatus::None => format!(
                    "元素 {} 的 `$ref`（{name}）指向 {target}，但目标元素声明 `api = none`\
                     （无接口可引用）",
                    element.fqn
                ),
                Some(_) if !adjacent => format!(
                    "元素 {} 的 `$ref`（{name}）指向 {target}，但目标不是**直接子元素**——\
                     跨层引用架空了层级语义",
                    element.fqn
                ),
                Some(candidate)
                    if !paths::contract_path(input.root, &candidate.fqn)
                        .is_some_and(|path| path.is_file()) =>
                {
                    format!(
                        "元素 {} 的 `$ref`（{name}）指向 {target}，但目标元素的接口定义文件不在盘",
                        element.fqn
                    )
                }
                Some(_) => continue,
            };
            findings.push(finding(
                ArchiApiFindingKind::ApiRefMissing,
                element,
                Some(target.to_owned()),
                message,
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// pair 锚点 ⓐ `apiNestedCrossCrate`：父子元素的 crate 根不同（嵌套元素必须同属一个 crate）。
fn nested_cross_crate(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(parent_crate) = crate_root(element) else {
            continue;
        };
        for child in children_of(element, input.elements) {
            let Some(child_crate) = crate_root(child) else {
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
                    "父元素 {} 与子元素 {} 的所属包根不同（{parent_crate} vs {child_crate}）——\
                     嵌套元素父子必须同属一个包，跨包不可表达",
                    element.fqn, child.fqn
                ),
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// 元素的包根（`crates/{core,infra,tools}/<dir>` 前三段；非该形态 → `None`）。
fn crate_root(element: &ArchiElement) -> Option<String> {
    let normalized = paths::normalize_root(element.path.first()?);
    let segments: Vec<&str> = normalized.split('/').collect();
    if segments.len() < 3 || segments[0] != "crates" {
        return None;
    }
    Some(segments[..3].join("/"))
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

/// `$defs` 键集（缺 schema / 缺 `$defs` → `None`）。
fn def_names(schema: Option<&Value>) -> Option<BTreeSet<&str>> {
    schema
        .and_then(|value| value.get("$defs"))
        .and_then(Value::as_object)
        .map(|defs| defs.keys().map(String::as_str).collect())
}

/// schema 内的跨文件 `$ref`（引用含 `.schema.json#` 形态的条目）。
fn cross_file_refs(schema: &Value) -> Vec<(String, String)> {
    let mut refs: Vec<(String, String)> = Vec::new();
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        for (name, definition) in defs {
            let Some(reference) = definition.get("$ref").and_then(Value::as_str) else {
                continue;
            };
            if reference.contains(".schema.json#") {
                refs.push((name.clone(), reference.to_owned()));
            }
        }
    }
    refs
}

/// 跨文件 `$ref` → 目标元素 FQN（[`super::reexport_target`] 的单点封装；本文件零
/// 第二份切分逻辑）。目标靠本元素 FQN 解相对前缀（文件名只剩叶段）。
fn reference_target(from_fqn: &str, reference: &str) -> Option<String> {
    super::reexport_target(from_fqn, reference)
}

/// 条目构造（`category` 只经 [`category_of`] 打标、档位只经 [`severity`] 派生——本文件
/// 零分类字面量、零档位表）。
///
/// **P3 家族的「不可判」降级在这里叠加一次**（只降不升）：该元素的引用方文件命中
/// `scan.unresolved[]` ⇒ `warn`，文案点名命中的 file / message。档位在构造期定死，报告
/// 落盘后不再重算（`has_error_tier` 只读字段）。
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
    let declared_unbuilt = matches!(
        kind,
        ArchiApiFindingKind::ApiMissing | ArchiApiFindingKind::ApiSignatureMismatch
    );
    if declared_unbuilt && facts.unresolved(&element.fqn) {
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
