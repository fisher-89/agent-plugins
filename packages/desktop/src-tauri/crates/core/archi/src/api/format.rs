//! 协议格式化管线：**TOML 收录集单点** + 规则管道 + 头注释文本常量 + 两列对账。
//!
//! **纯读盘、零写盘、零 `std::process`**（沿本 crate 纪律）：写出 `Vec<GeneratedFile>` 是
//! 本模块的出口，写盘单点在 `crates/infra/archi::api_artifacts::write_artifacts`。
//!
//! **收录集单点**（[`protocol_addresses`] / 纯核心 `addresses_of`）：共用这一份遍历——
//! `archi_api_format`、判据面红线段两闸（`protocolForeignDep` / `protocolUndeclaredDep`）与
//! 契约装配面 `api::load_contracts` 的协议装载清单。
//! 源码内 MUST NOT 出现第二份「遍历模型求协议地址」的实现。
//!
//! **头注释文本是常量单点**：实现侧须知（接线 / 见证写法 / lint 陷阱 / 跨元素纪律）只写在
//! 下面两段常量里，`archi-knowledge.md` MUST NOT 抄第二份；改知识 = 改常量 + 跑一次
//! `archi_api_format` ⇒ 全仓同步。
//!
//! **缺盘不造 / 孤儿不删**：收录集里地址在盘缺失 ⇒ 不进 [`plans`]（由 `apiMissing` 判据
//! 报）；盘上不在收录集的 `.i.*` ⇒ 不改写、不删除（[`artifact_check`] 的 `orphaned` 只报）。

use std::fs;
use std::path::{Path, PathBuf};

use crate::dto::{ArchiApiCheck, ArchiElement};

use super::paths::{self, Language};
use super::{ApiError, GeneratedFile};

/// 头注释块的起始标记行（R0 的幂等锚）。
const HEADER_START: &str = "// >>> archi-protocol-header";
/// 头注释块的结束标记行。
const HEADER_END: &str = "// <<<";

/// Rust 协议头注释文本（`{fqn}` / `{entry}` / `{stem}` 槽位）——实现侧须知的**唯一来源**。
pub(crate) const HEADER_RUST: &str = "\
// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：{fqn} 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 {entry} 写 `#[path = \"{stem}.i.rs\"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<";

/// TS 协议头注释文本（`{fqn}` / `{entry}` / `{stem}` 槽位）——实现侧须知的**唯一来源**。
pub(crate) const HEADER_TS: &str = "\
// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：{fqn} 的公共面。公共面判据：`export declare function|const` = op、
// `export declare class` = class、`export interface|type` = type；不写 `export` = 内部。
// 接线：在 {entry} 写 `import type * as apiGen from './{stem}.i';`。
// 见证：`<名> satisfies typeof apiGen.<名>;`（`const _: T = x` 撞 TS6133）；async 写 `Promise<T>`（TS1040）。
// 跨元素：只用 `import type { X } from './y.i';` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `import` 实现文件；成员写 `public`、constructor 不写 `public`；本块由 `archi_api_format` 幂等替换。
// <<<";

/// 规则管道标识（`meta().common_digest` 的摘要源之一）。
pub(crate) const RULES_ID: &str = "R0:header-block";

/// 规则管道的一环：槽位 + 原文 → 改写后的全文。
type Rule = fn(&HeaderSlots, &str) -> Result<String, ApiError>;

/// 规则管道（顺序执行）。**现在只 R0 头注释块**；R1 `use` 归组 / R2 定义按类别固定序 /
/// R3 `trait Ops` 方法按声明序 / R4 TS imports 归 `vp fmt` 都在未来位，本变更 MUST NOT
/// 实现。
const RULES: &[Rule] = &[header_block];

/// 头注释槽位（`{fqn}` / `{entry}` / `{stem}`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderSlots {
    /// 元素 FQN
    pub fqn: String,
    /// 元素实现入口（repo 相对）
    pub entry: String,
    /// 协议文件主干（`<入口主干>`）
    pub stem: String,
    /// 语言（决定用哪段头文本）
    pub language: Language,
}

impl HeaderSlots {
    /// 无元素上下文的占位槽位（`{fqn}` / `{entry}` / `{stem}` 原样保留：`replace` 成
    /// 自己是 no-op）——只供 [`format_source`] 这条无上下文的管道入口使用。
    fn placeholder() -> Self {
        HeaderSlots {
            fqn: "{fqn}".to_owned(),
            entry: "{entry}".to_owned(),
            stem: "{stem}".to_owned(),
            language: Language::Rust,
        }
    }
}

/// 一条协议地址（收录集条目）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolAddress {
    /// 元素 FQN
    pub fqn: String,
    /// 协议文件绝对路径
    pub path: PathBuf,
    /// 协议文件 repo 相对 POSIX 串（经 [`super::display`] 同源）
    pub rel: String,
    /// 头注释槽位（收录集同一趟求出的唯一来源）
    pub slots: HeaderSlots,
}

/// **收录集单点**：`elements_of(root)?` → `addresses_of`（两闸与 `archi_api_format` 的
/// 入口；`load_contracts` 直接调纯核心 `addresses_of` 表驱动装载）。
///
/// 源码内 MUST NOT 出现第二份「遍历模型求协议地址」的实现。
pub fn protocol_addresses(root: &Path) -> Result<Vec<ProtocolAddress>, ApiError> {
    let elements = super::elements_of(root)?;
    Ok(addresses_of(root, &elements))
}

/// 收录集的**纯核心**（零读模型）：遍历模型元素 → 跳过 `path` 空 / `api = "none"` / 派生
/// 不出的 → 取显式 `api` 或 `entry` 派生 → 去重排序。
///
/// 调用面：`protocol_addresses`（`plans` / `artifact_check` 经它）与
/// `api::load_contracts`（协议装载清单的 `fqn → ProtocolAddress` 表）——三处共用这一份
/// 遍历，两闸射程因此由构造恒等收录集。
pub(crate) fn addresses_of(root: &Path, elements: &[ArchiElement]) -> Vec<ProtocolAddress> {
    let mut addresses: Vec<ProtocolAddress> = Vec::new();
    for element in elements {
        if element.path.is_empty() {
            continue;
        }
        let Some(rel) = paths::api_rel(element) else {
            continue;
        };
        // `api` 显式时无 `entry` 也成立：接线提示以协议地址自身为入口
        let entry = match element.entry.as_deref() {
            Some(declared) if declared != paths::ENTRY_NONE => declared.to_owned(),
            _ => rel.clone(),
        };
        let Some(stem) = stem_of(&rel) else {
            continue;
        };
        let language = paths::language_of(&rel);
        addresses.push(ProtocolAddress {
            fqn: element.fqn.clone(),
            path: root.join(&rel),
            rel: rel.clone(),
            slots: HeaderSlots {
                fqn: element.fqn.clone(),
                entry,
                stem,
                language,
            },
        });
    }
    addresses.sort_by(|left, right| left.rel.cmp(&right.rel).then(left.fqn.cmp(&right.fqn)));
    addresses.dedup_by(|left, right| left.rel == right.rel);
    addresses
}

/// 协议文件名主干（`<stem>.i.<ext>` 的 `<stem>`）。
fn stem_of(rel: &str) -> Option<String> {
    let file = rel.rsplit('/').next()?;
    let (stem, _) = file.rsplit_once(".i.")?;
    (!stem.is_empty()).then(|| stem.to_owned())
}

/// 规则管道入口（design 公共函数表的 `format_source(source)`）：顺序过 [`RULES`]。
///
/// **无元素上下文**：槽位 `{fqn}` / `{entry}` / `{stem}` 原样保留（不做替换）——写盘面
/// 按元素刷头注释块走 [`format_protocol`]，那里槽位由 [`ProtocolAddress`] 的收录集条目
/// 给出（`{fqn}` / `{entry}` / `{stem}` 的唯一来源）。
pub fn format_source(source: &str) -> Result<String, ApiError> {
    format_protocol(&HeaderSlots::placeholder(), source)
}

/// 带槽位的规则管道（**写盘面与对账面的入口**：`plans` / `artifact_check` 消费）。
///
/// 槽位上下文是 R0 的必需输入（`{fqn}` / `{entry}` / `{stem}`）——头文本不带槽位就
/// 无从按元素刷。
pub(crate) fn format_protocol(slots: &HeaderSlots, source: &str) -> Result<String, ApiError> {
    let mut text = source.to_owned();
    for rule in RULES {
        text = rule(slots, &text)?;
    }
    Ok(text)
}

/// R0：头注释块（标记围栏 `// >>> archi-protocol-header … // <<<`）。
///
/// 三种形态：① 有标记 → 整段替换（含两行标记）；② 无标记 → 文件最前 prepend 一块 + 空行；
/// ③ start 多处 / 缺 end / end 在 start 前 → `ApiError::Contract`（坏块不猜）。
fn header_block(slots: &HeaderSlots, source: &str) -> Result<String, ApiError> {
    let block = header_text(slots);
    let lines: Vec<&str> = source.split('\n').collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_end() == HEADER_START)
        .map(|(index, _)| index)
        .collect();
    let ends: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_end() == HEADER_END)
        .map(|(index, _)| index)
        .collect();
    if starts.is_empty() && ends.is_empty() {
        return Ok(format!("{block}\n\n{source}"));
    }
    if starts.len() != 1 || ends.len() != 1 || ends[0] < starts[0] {
        return Err(ApiError::Contract(format!(
            "头注释块标记坏（`{HEADER_START}` {} 处 / `{HEADER_END}` {} 处 / 或结束标记在起始前）——\
             修成一对标记后重跑，或整段删掉让 `format` 重新 prepend",
            starts.len(),
            ends.len()
        )));
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    out.extend(lines[..starts[0]].iter().map(|line| (*line).to_owned()));
    out.push(block);
    out.extend(lines[ends[0] + 1..].iter().map(|line| (*line).to_owned()));
    Ok(out.join("\n"))
}

/// 头注释文本（槽位替换后的常量切片）——[`HEADER_RUST`] / [`HEADER_TS`] 是唯一来源。
pub(crate) fn header_text(slots: &HeaderSlots) -> String {
    let template = match slots.language {
        Language::TypeScript => HEADER_TS,
        _ => HEADER_RUST,
    };
    template
        .replace("{fqn}", &slots.fqn)
        .replace("{entry}", &slots.entry)
        .replace("{stem}", &slots.stem)
}

/// 应写集：收录集 × `format_source` → **只含在盘的文件**（缺盘不造）。
///
/// 盘上未变者也在清单里（内容 = 原文格式化结果）：`write_artifacts` 比字节后计入
/// `unchanged` 且不重写。模型结构错 / 地址非法 ⇒ `Err` 零写盘。
pub fn plans(root: &Path) -> Result<Vec<GeneratedFile>, ApiError> {
    let mut files: Vec<GeneratedFile> = Vec::new();
    for address in protocol_addresses(root)? {
        if !address.path.is_file() {
            continue;
        }
        let source = fs::read_to_string(&address.path).map_err(|error| {
            ApiError::Io(format!("协议文件读取失败（{}）：{error}", address.rel))
        })?;
        let content =
            format_protocol(&address.slots, &source).map_err(|error| wrap(&address.rel, error))?;
        files.push(GeneratedFile {
            path: address.path,
            content,
        });
    }
    Ok(files)
}

/// 两列对账（`archi_api_check` 的零写盘面）：
/// - `unformatted` = `format_source(原文) != 原文`（头注释块未刷 / 过旧）；
/// - `orphaned` = 盘上命名符合 `.i.*` 判据且**不在收录集**（不删只报）。
///
/// 缺协议文件不进任何列（归 `apiMissing` 判据）。
pub fn artifact_check(root: &Path) -> Result<ArchiApiCheck, ApiError> {
    let addresses = protocol_addresses(root)?;
    let included: std::collections::BTreeSet<&str> = addresses
        .iter()
        .map(|address| address.rel.as_str())
        .collect();
    let mut unformatted: Vec<String> = Vec::new();
    for address in &addresses {
        if !address.path.is_file() {
            continue;
        }
        let source = fs::read_to_string(&address.path).map_err(|error| {
            ApiError::Io(format!("协议文件读取失败（{}）：{error}", address.rel))
        })?;
        let formatted =
            format_protocol(&address.slots, &source).map_err(|error| wrap(&address.rel, error))?;
        if formatted != source {
            unformatted.push(address.rel.clone());
        }
    }
    let mut orphaned: Vec<String> = Vec::new();
    for entry in crate::scan::walk_source_files(root) {
        let Ok(relative) = entry.strip_prefix(root) else {
            continue;
        };
        let rel = super::display(root, relative);
        let name = rel.rsplit('/').next().unwrap_or(rel.as_str());
        if !crate::scan::is_generated_file_name(name) {
            continue;
        }
        if included.contains(rel.as_str()) {
            continue;
        }
        orphaned.push(rel);
    }
    unformatted.sort();
    unformatted.dedup();
    orphaned.sort();
    orphaned.dedup();
    let meta = super::meta();
    Ok(ArchiApiCheck {
        meta: crate::dto::ArchiApiMeta {
            tool_version: meta.tool_version.to_owned(),
            common_digest: meta.common_digest,
        },
        unformatted,
        orphaned,
    })
}

/// 错误文案补上文件位置（`format_source` 不带路径入参，`Contract` 一支在此点名文件）。
fn wrap(rel: &str, error: ApiError) -> ApiError {
    match error {
        ApiError::Contract(message) => ApiError::Contract(format!("{rel}: {message}")),
        other => other,
    }
}
