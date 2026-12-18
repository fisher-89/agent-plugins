//! 十一契约判据的单点求值：`check(ApiCheckInput) -> Vec<ArchiApiFinding>`。
//!
//! **求值序固定：并列段三步 + 实现段首错**（并列段各报一条、互不短路——三份资产是三个
//! 对象的三份缺口，让一方遮住另一方等于让债隐身；实现段是同一对象的缺口进阶，故首错）：
//!
//! ```text
//! 并列段（各报一条、不短路）
//!   ⓐ schemaMissing   `api = declared` 而派生 `<叶段>.schema.json` 不在盘
//!     apiUnexpected   `api = none` 而派生 `<叶段>.schema.json` 在盘（留白被违反）
//!   ⓑ docMissing      派生 `<叶段>.md` 不在盘（与 `api` 状态无关）
//!   ⓒ apiEntryMissing entry_state ∈ {未声明, Invalid}（`"none"` / 有值零条）
//!
//! 实现段（前置 = `api = declared` ∧ schema 在盘；**不读 `entry_state`**；单支首错）
//!   ① apiMissing     接口声明 op / 类型 / 公共 class 成员而代码导出集里没有
//!   ② 一致性（首条命中即停）：apiConstructorDeclared
//!   ③ 完备性 apiUndeclared（恒产出、每元素至多一条；导出集为空时自然归零）
//!
//! pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
//!   ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing → ⓓ apiRelationMismatch
//! ```
//!
//! **签名不在此判**：class 成员 / 签名由生成的 `<C>Protocol` trait 交给编译器
//! （`E0046` / `E0053`），function 签名由生成的签名见证交给编译器（`E0308`）；脚本只判
//! 存在性 / 身份 / 可见性。`apiSignatureMismatch` 已随本规则退役。
//!
//! **`api = none` 不再豁免入口判据**：`api` 与 `entry` 正交，「无入口」只有
//! `entry = "none"` 一条表达路径。入口不可用时导出集为空，实现段照判——那是「声明了、
//! 导出集里没有」的读数，入口债 MUST NOT 遮蔽实现债。
//!
//! **档位在构造期一次定死**（唯一来源 [`severity`]，入参是判据类别 × 元素事实）：P1 六
//! 项恒 `error`、P2 恒 `warn`、P3 随「元素是否有代码」两档、P4 两项恒 `warn`、
//! `apiEntryMissing`（判不了）恒 `warn`。**P3 另叠加一条降级**（只降不升）：该元素的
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
use crate::dto::{ApiStatus, ArchiElement, EntryAbsence};

use super::contract::{
    is_constructor, is_reexport_entry, op_reexport_fragment, Contract, ExportKind, X_CONSTRUCTOR,
    X_STATIC,
};
use super::extract::{self, ApiSymbol, ApiSymbolKind};
use super::naming;
use super::paths::{self, EntryProblem, EntryState, Language};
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
        ArchiApiFindingKind::ApiRelationMismatch => "relation",
        ArchiApiFindingKind::ApiShadowing | ArchiApiFindingKind::ApiRefMissing => "reexport",
        ArchiApiFindingKind::ApiNestedCrossCrate => "nesting",
        ArchiApiFindingKind::ApiConstructorDeclared => "constructor",
        ArchiApiFindingKind::DocMissing => "doc",
        ArchiApiFindingKind::SchemaMissing => "schema",
    }
}

/// 十一判据求值（单点实现；返回前不做排序——排序在 [`crate::api::check`] 的对外入口）。
///
/// 并列段三步（`schemaMissing` / `apiUnexpected` → `docMissing` → `apiEntryMissing`，
/// 各报一条、不短路，与 `api` 状态无关）+ 实现段首错（前置 = `declared` ∧ schema 在盘，
/// 不读 `entry_state`）；三条 pair 锚点在元素循环之外，与元素锚点互不挤占。推入序不承载
/// 语义（对外入口按 `(kind, element, target)` 稳定排序），「先算谁」只约束短路关系。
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
        // 并列段 ⓐ：接口定义在盘与否 × `api` 状态（两个方向的同一份资产缺口）
        match element.api {
            ApiStatus::None if schema_present => {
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
            }
            ApiStatus::Declared if !schema_present => {
                findings.push(schema_missing(input.root, element, facts));
            }
            ApiStatus::None | ApiStatus::Declared => {}
        }
        // 并列段 ⓑ：派生文档不在盘（与 `api` 状态无关）
        if !doc_present {
            findings.push(doc_missing(input.root, element, facts));
        }
        // 并列段 ⓒ：入口债（`"none"` 与有值零条）——`api` 状态不豁免本判据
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
        // 实现段前置：`api = declared` ∧ schema 在盘（**不读 `entry_state`**——入口不可用
        // 时导出集为空集，`apiMissing` / `apiUndeclared` 照判，入口债不遮蔽实现债）
        if element.api != ApiStatus::Declared || !schema_present {
            continue;
        }
        // 语言只服务实现形态的出路文案（取数面已分派）；入口不可用 → Unknown 措辞
        let language = paths::entry_language(&state);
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
        // 实现段 ① 接口 → 代码缺失（只剩「有约定无兑现」形态）
        if let Some(found) = missing_contracts(element, contract, schema, symbols, facts, language)
        {
            findings.push(found);
            continue;
        }
        // 实现段 ② 一致性：构造器声明（签名归编译器，脚本不比较）
        if let Some(found) = constructor_declared(element, contract, facts) {
            findings.push(found);
            continue;
        }
        // 实现段 ③ 完备性判据（恒产出、每元素至多一条；档位 P2 恒 warn）
        if let Some(found) = undeclared(contract, schema, symbols, element, facts) {
            findings.push(found);
        }
    }

    // pair 锚点（不进元素循环、不吃元素名额）：结构前提 → 目标可达性 → 命名冲突 →
    // 关系名字 / 类别
    nested_cross_crate(&input, &mut findings);
    ref_missing(&input, &mut findings);
    shadowing(&input, &mut findings);
    relation_mismatches(&input, &mut findings);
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

/// 并列段 ⓒ 的文案：**按三态与 `EntryProblem` 分列理由**，MUST NOT 只写通用「无入口」。
///
/// 三态与两值同报一个 finding kind、同档同分类（入口面因此不需要第 12 个值）；理由只能
/// 落在文案里，故必须点名具体对象——未声明的事实 / 形态非法的声明值 / 尚未落地的文件。
/// `Absent(Disabled)` 与 `Resolved` 零条（本函数对它们只留「已解析」一句，实际不可达）。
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
            "元素 {} 声明的入口 `{entry}` 尚未落地（契约先行中间态）——生成面已按声明派生落点；源文件落地后本条自动消失",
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
    language: Language,
) -> Option<ArchiApiFinding> {
    let contract = contract?;
    // `#[cfg(test)]` 子树里的 `pub fn` / `pub struct` 只在测试编译单元存在，不是实现；
    // 它们与生产实现同名时会遮住缺实现。TestOnly 是抽取面的既有档，不在判据侧另判。
    let symbols: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.visibility != extract::Visibility::TestOnly)
        .collect();
    // 存在性按 `kind + name` 判、**不按 face 分叉**：type-only 导出路径把面收窄为
    // `Type`（符号不消失），声明面接受同 kind 的类型面到达——实现存在性由编译器 /
    // 契约单测兜底（TS 侧记为已知缺口，见能力文档）。
    let exports: Vec<&ApiSymbol> = symbols
        .iter()
        .copied()
        .filter(|symbol| symbol.kind == ApiSymbolKind::Function)
        .filter(|symbol| !is_constructor(&symbol.name))
        .collect();
    let types: Vec<&ApiSymbol> = symbols
        .iter()
        .copied()
        .filter(|symbol| is_type_symbol(symbol.kind))
        .filter(|symbol| !is_constructor(&symbol.name))
        .collect();
    let mut occurrences: Vec<ArchiDriftOccurrence> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut missing_functions = false;
    let mut missing_classes = false;
    for op in &contract.ops {
        if is_constructor(&op.id) {
            continue;
        }
        // 存在性按名字判：`owner` 在契约里是**见证路径限定词**（模块段或类型名，
        // 生成的见证行据此写 `super::<owner>::<op>`），不是符号身份键——真实契约大量使用
        // 模块名作 owner（自由函数），代码侧符号的 `owner` 只记声明容器（Rust impl 接收
        // 类型 / TS class 名）。签名与归属由见证 / 编译器判，脚本只验「代码导出集里有这个
        // 名字」。
        if exports
            .iter()
            .any(|symbol| symbol.name == code_ident(language, &op.id))
        {
            continue;
        }
        missing_functions = true;
        missing.push(op.id.clone());
        occurrences.push(ArchiDriftOccurrence {
            file: contract.file.clone(),
            line: op.line,
            specifier: Some(op.id.clone()),
            type_only: false,
        });
    }
    for name in declared_types(schema) {
        // class 面（含 `$defs` 里的类条目）走 `public_classes` 的成员判据，不在类型
        // 存在性判据里重复计名。
        if contract.classes.contains_key(&name) {
            continue;
        }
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
    // class 导出：生成物（struct / trait）由 `.i.rs` 承担；判据只验**公共** class 的手写
    // 成员 / 构造器 / 静态是否在代码导出集里（成员声明即存在性——`abstract` / 可选声明
    // 同样算；签名与成员完整性归编译器）。内部 class 不跑公共 API 检查（编译器兜底）。
    for name in &contract.public_classes {
        let Some(definition) = contract.classes.get(name) else {
            continue;
        };
        let members = class_members(definition, language);
        let implemented = members.iter().all(|member| {
            symbols.iter().any(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(name.as_str())
                    && symbol.name == *member
            })
        });
        if implemented {
            continue;
        }
        missing_classes = true;
        missing.push(name.clone());
        occurrences.push(ArchiDriftOccurrence {
            file: contract.file.clone(),
            line: 0,
            specifier: Some(name.clone()),
            type_only: false,
        });
    }
    if missing.is_empty() {
        return None;
    }
    let mut message = format!(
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
    );
    // 出路只补「实现方写哪儿、谁兜底」两句；具体形态按入口语言分派，判据结论不分叉。
    let remedies = remedies(language, missing_functions, missing_classes);
    if !remedies.is_empty() {
        message.push_str("——出路：");
        message.push_str(&remedies.join("；"));
    }
    Some(finding(
        ArchiApiFindingKind::ApiMissing,
        element,
        Some(missing.join(" / ")),
        message,
        occurrences,
        facts,
    ))
}

/// 实现形态的出路文案（**按入口语言分派**；判据结论、档位与首错序不分叉）。
///
/// 语言事实只来自 [`paths::entry_language`]，本函数不读源码、不做第二份语言判定。
fn remedies(
    language: Language,
    missing_functions: bool,
    missing_classes: bool,
) -> Vec<&'static str> {
    let mut remedies: Vec<&'static str> = Vec::new();
    match language {
        Language::Rust => {
            if missing_functions {
                remedies.push("function 手写 `pub fn`（签名照抄见证行，不符即 E0308）");
                remedies.push(
                    "父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集",
                );
            }
            if missing_classes {
                remedies.push(
                    "class 手写 `impl <C>Protocol for <C>`（成员签名照抄生成的 trait，缺成员 / \
                     签名不符由编译器 E0046 / E0053 报）",
                );
            }
        }
        Language::TypeScript => {
            if missing_functions {
                remedies.push(
                    "function 写 `export function <f>`，或 `export const <f>: apiGen.<F> = \
                     <函数表达式>`（签名由生成的类型别名交 tsc 检查；类型面用命名空间 \
                     type 导入 `import type * as apiGen`，具名 type 导入与同名 `export const` \
                     合并即 TS2395）",
                );
            }
            if missing_classes {
                remedies.push(
                    "class 写 `export class <C> { … }` 或 `export const <C>: apiGen.<C>Constructor = \
                     class { … }`（方法名与 schema 键一致、构造器写 `constructor`；成员完整性由 \
                     tsc 对生成的 interface 检查；类型面用命名空间 type 导入）",
                );
            }
        }
        Language::Unknown => {
            if missing_functions {
                remedies.push("function 按元素语言的公开导出形态补实现（本元素未解析出入口语言）");
            }
            if missing_classes {
                remedies.push("class 按元素语言的公开导出形态补实现（本元素未解析出入口语言）");
            }
        }
    }
    remedies
}

/// class 条目的实现成员（代码侧期望名）：`properties` 方法 + `x-constructor` 的 `new` +
/// `x-static` 成员。数据字段不出现在这里（状态由 struct 承担）。
///
/// schema 符号键即元素语言的源码标识符，逐字比对；Rust 只把关键字位归一为 `r#` 形态
/// （[`naming::field_ident`]），MUST NOT 做跨语言大小写转换。
fn class_members(definition: &Value, language: Language) -> Vec<String> {
    let mut members: Vec<String> = Vec::new();
    if let Some(properties) = definition.get("properties").and_then(Value::as_object) {
        for (member, schema) in properties {
            if schema.get("x-function").is_some() {
                members.push(code_ident(language, member));
            }
        }
    }
    if definition.get(X_CONSTRUCTOR).is_some() {
        members.push("new".to_owned());
    }
    if let Some(statics) = definition.get(X_STATIC).and_then(Value::as_object) {
        members.extend(statics.keys().map(|member| code_ident(language, member)));
    }
    members
}

/// 契约符号键 → 代码侧期望标识符：schema 键即元素语言的源码标识符，逐字比对；Rust
/// 关键字位归一为 `r#` 形态（[`naming::field_ident`]），MUST NOT 做大小写转换。
fn code_ident(language: Language, name: &str) -> String {
    if language == Language::Rust {
        naming::field_ident(name)
    } else {
        name.to_owned()
    }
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
    contract: Option<&Contract>,
    schema: Option<&Value>,
    symbols: &[ApiSymbol],
    element: &ArchiElement,
    facts: &ElementFacts,
) -> Option<ArchiApiFinding> {
    let mut declared: BTreeSet<String> = BTreeSet::new();
    if let Some(defs) = schema
        .and_then(|value| value.get("$defs"))
        .and_then(Value::as_object)
    {
        declared.extend(defs.keys().cloned());
    }
    // 顶层 class 的 struct / `<C>Protocol` / `<C>Constructor` 与函数类型别名 `<F>` 是
    // 生成物，属于声明面；不进 `$defs`，故在此补入（伴生名单点在 `naming`）。
    if let Some(contract) = contract {
        for name in contract.classes.keys() {
            declared.insert(name.clone());
            declared.insert(naming::protocol_trait(name));
            declared.insert(naming::constructor_interface(name));
        }
        for op in &contract.ops {
            if !is_constructor(&op.id) {
                declared.insert(naming::function_alias(&op.id));
            }
        }
    }
    let mut undeclared: Vec<&str> = symbols
        .iter()
        .filter(|symbol| symbol.visibility == extract::Visibility::External)
        // type-only 来源的符号是面收窄的产物（值符号不再消失），不是新的对外承诺：
        // 把它算进「导出未声明」会把 `export type {…}` 的既有引用当成新债。
        .filter(|symbol| !symbol.type_only)
        .filter(|symbol| symbol.kind != ApiSymbolKind::Function)
        .filter(|symbol| !is_constructor(&symbol.name))
        .map(|symbol| symbol.name.as_str())
        .filter(|name| !declared.contains(*name))
        .collect();
    undeclared.sort_unstable();
    undeclared.dedup();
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

/// 一致性 `apiConstructorDeclared`：**模块级** `properties` 声明了构造器（自身矛盾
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

/// pair 锚点 ⓑ `apiRefMissing`：跨模块 `$ref` 目标的五类问题（模型里没有 / `api = none` /
/// 指向自身或祖先 / 跨 crate / 接口文件不在盘），以及目标未导出公共定义。
///
/// **同 crate 是唯一可表达性边界**：`rust_module_path` 按路径段派生后，同 crate 的兄弟、
/// 更深与旁支元素都有可编译的模块路径；跨 crate 没有（模块路径不能表达另一个 crate 的
/// 模块），指向祖先则违反「子元素不得依赖父元素」。目标仍须是公共导出。
fn ref_missing(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for element in input.elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(schema) = input.schemas.get(&element.fqn) else {
            continue;
        };
        for (name, reference, op_pointer) in cross_file_refs(schema) {
            let Some(target) = reference_target(&element.fqn, &reference) else {
                continue;
            };
            let Some(message) = ref_problem(input, element, &name, &reference, &target, op_pointer)
            else {
                continue;
            };
            findings.push(finding(
                ArchiApiFindingKind::ApiRefMissing,
                element,
                Some(target),
                message,
                Vec::new(),
                input.facts,
            ));
        }
    }
}

/// 单条跨元素 `$ref` 的问题判定（`Some(文案)` = 一条 `apiRefMissing`；`None` = 合法）。
///
/// 判序固定（先结构后资产，先身份后可达）：模型缺失 → `api = none` → 自身 → 祖先 →
/// crate 归属 → 接口文件在盘 → 公共导出（op 指针另判目标类别须 Function）。
fn ref_problem(
    input: &ApiCheckInput<'_>,
    element: &ArchiElement,
    name: &str,
    reference: &str,
    target: &str,
    op_pointer: bool,
) -> Option<String> {
    let Some(candidate) = input
        .elements
        .iter()
        .find(|candidate| candidate.fqn == target)
    else {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向 {target}，但模型里没有该元素",
            element.fqn
        ));
    };
    if candidate.api == ApiStatus::None {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向 {target}，但目标元素声明 `api = none`\
             （无接口可引用）",
            element.fqn
        ));
    }
    if candidate.fqn == element.fqn {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向自身——同一文件的类型复用写 `#/$defs/<name>`，\
             跨元素串只用于其他元素",
            element.fqn
        ));
    }
    if element.fqn.starts_with(&format!("{}.", candidate.fqn)) {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向祖先 {target}——跨元素 `$ref` 只许指向同 crate 的\
             兄弟 / 更深元素（子元素不得依赖父元素）",
            element.fqn
        ));
    }
    let (Some(source_crate), Some(target_crate)) = (
        paths::crate_root(&element.path),
        paths::crate_root(&candidate.path),
    ) else {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向 {target}，但引用方或目标的 `path` 不在 crate \
             `src/` 布局内，无法确定 crate 归属",
            element.fqn
        ));
    };
    if source_crate != target_crate {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向 {target}，但目标与引用方不在同一 crate\
             （{source_crate} vs {target_crate}）——跨 crate 引用无法用 Rust 模块路径表达",
            element.fqn
        ));
    }
    if !paths::contract_path(input.root, &candidate.fqn).is_some_and(|path| path.is_file()) {
        return Some(format!(
            "元素 {} 的 `$ref`（{name}）指向 {target}，但目标元素的接口定义文件不在盘",
            element.fqn
        ));
    }
    // 跨元素 `$ref` 只许指向目标元素的**公共导出**：目标 `$defs.<名>` 必须经其
    // `properties.<名>` 导出（同名 `$ref`）；未导出的内部定义不可跨元素使用——使用方
    // 会拿到目标语言里不可见的名字。op 指针（`properties` 层外部指针）另判目标键类别：
    // 只能指向 op 导出（Function）。
    let referenced = super::ref_name(reference);
    let op_pointer = op_pointer || op_reexport_fragment(reference).is_some();
    if let Some(contract) = input
        .contracts
        .iter()
        .find(|contract| contract.fqn == target)
    {
        match contract.public_surface.get(&referenced) {
            None => {
                return Some(format!(
                    "元素 {} 的 `$ref`（{name}）指向目标 {target} 的 `$defs.{referenced}`，但该条目\
                     未在目标 `properties` 导出（内部定义）——跨元素使用 MUST 先导出：补 \
                     `\"{referenced}\": {{ \"$ref\": \"#/$defs/{referenced}\" }}`，或改引公共导出\
                     的名字",
                    element.fqn
                ));
            }
            Some(kind) if op_pointer && *kind != ExportKind::Function => {
                return Some(format!(
                    "元素 {} 的 `$ref`（{name}）指向 `{target}`，但目标 `{target}` 的 `{referenced}` \
                     类别不是 Function（op 指针只能指向 op 导出）",
                    element.fqn
                ));
            }
            Some(_) => {}
        }
    }
    None
}

/// pair 锚点 ⓓ `apiRelationMismatch`：关系 `apis` / `types` 的每个名字 MUST 在目标元素的
/// **接口协议公共导出面**（`Contract::public_surface` = `.schema.json` 的 `properties` 键）；
/// 未导出的内部定义（含内部 class）与协议里完全缺席的名字一律报。
///
/// 公共导出名可进任一清单——值 / 类型由**消费侧**种类判据决定（`desktop-archi-drift`
/// 「消费侧依赖种类与严格对账」），本判据 MUST NOT 做提供方 symbol 类别上的单侧限制。
///
/// **只读契约面**：公共 / 内部由 `Contract::public_surface` 决定，MUST NOT 读 `symbols` 的
/// value/type face——值 / 类型不是本判据的轴（归漂移面的严格对账）。
///
/// **判不了不报**：目标无 `Contract`（`api = none` / `path` 空 / schema 不在盘）时跳过；
/// 留白面（空 `properties` 但有 `Contract`）照报。
fn relation_mismatches(input: &ApiCheckInput<'_>, findings: &mut Vec<ArchiApiFinding>) {
    for relation in input.relations {
        let Some(contract) = input
            .contracts
            .iter()
            .find(|contract| contract.fqn == relation.to)
        else {
            continue;
        };
        let Some(from) = input
            .elements
            .iter()
            .find(|element| element.fqn == relation.from)
        else {
            continue;
        };
        let lists: [(&str, &[String]); 2] = [
            ("apis", relation.apis.as_slice()),
            ("types", relation.types.as_slice()),
        ];
        for (list, names) in lists {
            for name in names {
                if contract.public_surface.contains_key(name) {
                    continue;
                }
                let message = format!(
                    "关系 {} → {} 的 `{list}` 名单 `{name}` 不在目标元素接口协议的公共导出面\
                     （`properties` 键）——先在目标接口导出，或改引公共导出名",
                    relation.from, relation.to
                );
                findings.push(finding(
                    ArchiApiFindingKind::ApiRelationMismatch,
                    from,
                    Some(relation.to.clone()),
                    message,
                    Vec::new(),
                    input.facts,
                ));
            }
        }
    }
}

/// pair 锚点 ⓐ `apiNestedCrossCrate`：父子元素的 crate 根不同（嵌套元素必须同属一个 crate）。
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
///
/// 两个落点：`$defs.<name>` 的透传条目（第三位 `op_pointer = false`）与 `properties.<k>`
/// 的外部 `$ref`（第三位标记它是否 op 指针——[`op_reexport_fragment`] 单点判）。
fn cross_file_refs(schema: &Value) -> Vec<(String, String, bool)> {
    let mut refs: Vec<(String, String, bool)> = Vec::new();
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        for (name, definition) in defs {
            let Some(reference) = definition.get("$ref").and_then(Value::as_str) else {
                continue;
            };
            if reference.contains(".schema.json#") {
                refs.push((name.clone(), reference.to_owned(), false));
            }
        }
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            let Some(reference) = property.get("$ref").and_then(Value::as_str) else {
                continue;
            };
            if reference.contains(".schema.json#") {
                let op_pointer = op_reexport_fragment(reference).is_some();
                refs.push((name.clone(), reference.to_owned(), op_pointer));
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
    let declared_unbuilt = matches!(kind, ArchiApiFindingKind::ApiMissing);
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
