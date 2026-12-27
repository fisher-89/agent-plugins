//! TOML 实现：`toml` + span 反序列化（字段面严格）+ 封闭枚举值域 + parser 错误
//! → 结构化诊断（原文文案与行列零加工）。
//!
//! 行 / 列换算只做字节偏移的后处理（[`line_of`] / [`column_of`]），MUST NOT 二次
//! 扫文本反推行列——span 由反序列化同时产出。
//!
//! `path` 的基数随 `kind`（[`validate_path`]）：`package` 至多一条包根，
//! `module` / `composite` 不设上界。
//!
//! `entry` / `api` 的值面（[`validate_entry`] / [`validate_api`]）：三态之一是唯一合法
//! 形态——省略（未声明）/ `"none"`（明说无入口 / 尚未定义 i 文件）/ 单个 repo 相对
//! POSIX 且以源文件扩展名结尾的路径。两个字段共用一份判据（[`validate_pointer`]）。
//!
//! 关系的两张名字清单（`apis` / `types`）：同一份值面五拒（[`validate_apis`]）按清单名出
//! 文案，外加第六拒「跨清单同名」（[`cross_list_duplicates`]）。两层都用
//! `Option<Vec<Spanned<String>>>` 承载——`Option` 让「省略该键」与「显式 `[]`」可辨，
//! 逐项 `span` 让每个拒收报到列。

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::dto::{DiagnosticKind, ElementKind};
use crate::model::{Diagnostic, Element, Model, ParseOutcome, Relation, SourceSpan};

use super::SourceParser;

/// 顶层文档形态：`element` 为「一元素一表头、键为带引号的完整 FQN 单键」的
/// 扁平表；`relation` 为条目数组。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDocument {
    #[serde(default)]
    element: BTreeMap<::toml::Spanned<String>, RawElement>,
    #[serde(default)]
    relation: Vec<RawRelation>,
}

/// 元素表字段面（未知字段拒绝；`metadata` 内未知键由 map 语义接受）。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawElement {
    kind: ElementKind,
    /// 协议地址指针（**三态**，与 `entry` 同形）：省略 = 由 `entry` 派生协议默认地址；
    /// `"none"` = 显式标记尚未定义 i 文件（零判据）；有值 = 单个 repo 相对源文件路径
    #[serde(default)]
    api: Option<String>,
    /// 实现入口指针（缺省 `None`）：数组 / 内联表形态由 serde `invalid type` 归
    /// `invalidValue`（`entry` 是单值），拼错的键仍由 `deny_unknown_fields` 归
    /// `unknownField`
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    path: Vec<::toml::Spanned<String>>,
    /// 入口文档指针（缺省 `None`）：`doc` 是单值，数组形态由 serde `invalid type` 归
    /// `invalidValue`（MUST NOT 静默取首条）；旧的多值文档字段已出白名单，写了即
    /// `unknownField`
    #[serde(default)]
    doc: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    metadata: BTreeMap<String, String>,
}

/// 元素表字段面清单（机器可读副本）：顺序 = `RawElement` 声明序。
///
/// 权威仍是 `RawElement` 的字段定义；两者同批维护（`toml_test` 的源码自证对拍同序同集），
/// 消费侧（`archi_element` 参数面的字段全集断言）遍历本常量、MUST NOT 手抄字段名字面量。
/// 命名带元素前缀：`parse` 命名空间里裸 `FIELD_NAMES` 指代不明。
pub const ELEMENT_FIELD_NAMES: [&str; 7] =
    ["kind", "api", "entry", "path", "doc", "summary", "metadata"];

/// 关系条目字段面（`from` / `to` 必填，`desc` / `apis` / `types` 可选）。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRelation {
    from: ::toml::Spanned<String>,
    to: ::toml::Spanned<String>,
    #[serde(default)]
    desc: Option<String>,
    /// 依赖 API 名清单（选填；值面五拒在 [`to_model`] 校验并出 `invalidValue`——
    /// 只有在落模型期才拿得到逐项的 `span`）
    #[serde(default)]
    apis: Option<Vec<::toml::Spanned<String>>>,
    /// 依赖类型 / 定义名清单（选填；与 `apis` 同一份值面判据 + 跨清单同名）。
    ///
    /// `Option` 而非 `Vec`：省略（不声明类型粒度）与显式 `types = []`（值面违例）必须可辨，
    /// `#[serde(default)] Vec<_>` 会把两者折成同一形态。
    #[serde(default)]
    types: Option<Vec<::toml::Spanned<String>>>,
}

/// TOML 源解析器（[`SourceParser`] 的唯一实现）。
pub struct TomlParser;

impl SourceParser for TomlParser {
    fn parse(source: &str) -> ParseOutcome {
        match ::toml::from_str::<RawDocument>(source) {
            Ok(raw) => {
                let (model, diagnostics) = to_model(raw, source);
                ParseOutcome { model, diagnostics }
            }
            Err(error) => {
                let span = error.span();
                ParseOutcome {
                    model: Model::empty(),
                    diagnostics: vec![Diagnostic {
                        kind: classify(error.message()),
                        // 文案原样：parser 自带行 / 列、源码片段与 caret 指示
                        message: error.to_string(),
                        file: String::new(),
                        line: span.as_ref().map_or(0, |span| line_of(source, span.start)),
                        column: span.map(|span| column_of(source, span.start)),
                    }],
                }
            }
        }
    }
}

/// 反序列化产物 → 格式无关 AST（`file` 留空由聚合层回填；行号取自 span）。
///
/// 关系 `apis` / `types` 的值面校验（[`validate_apis`]）与跨清单同名（[`cross_list_duplicates`]）
/// 在此产出带位置的 `invalidValue`——serde 层只能给类型错的位置，拿不到逐项 `span`。
fn to_model(raw: RawDocument, source: &str) -> (Model, Vec<Diagnostic>) {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    if raw.element.len() > 1 {
        let mut declared: Vec<(&str, std::ops::Range<usize>)> = raw
            .element
            .keys()
            .map(|key| (key.get_ref().as_str(), key.span()))
            .collect();
        declared.sort_by_key(|(_, span)| span.start);
        let fqns: Vec<&str> = declared.iter().map(|(fqn, _)| *fqn).collect();
        let second = declared[1].1.clone();
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::MultipleElementsInFile,
            message: format!(
                "单文件多于一个元素（文件即身份：每元素一份 toml）：{}——一个文件只许一个元素表",
                fqns.join(" / ")
            ),
            file: String::new(),
            line: line_of(source, second.start),
            column: Some(column_of(source, second.start)),
        });
    }
    let mut elements: Vec<Element> = Vec::with_capacity(raw.element.len());
    for (key, raw_element) in raw.element {
        let span = key.span();
        let fqn = key.into_inner();
        diagnostics.extend(validate_path(
            source,
            &fqn,
            raw_element.kind,
            &raw_element.path,
        ));
        // `entry` 值面：解析期一道（非法形态让整份源停摆，MUST NOT 留给检查期分流）
        if let Some(message) = validate_entry(&fqn, raw_element.entry.as_deref()) {
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::InvalidValue,
                message,
                file: String::new(),
                line: line_of(source, span.start),
                column: Some(column_of(source, span.start)),
            });
        }
        // `api` 值面：三态与 `entry` 同族（同一份归一口径与扩展名白名单）
        if let Some(message) = validate_api(&fqn, raw_element.api.as_deref()) {
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::InvalidValue,
                message,
                file: String::new(),
                line: line_of(source, span.start),
                column: Some(column_of(source, span.start)),
            });
        }
        elements.push(Element {
            fqn,
            kind: raw_element.kind,
            api: raw_element.api,
            entry: raw_element.entry,
            path: raw_element
                .path
                .into_iter()
                .map(::toml::Spanned::into_inner)
                .collect(),
            doc: raw_element.doc,
            summary: raw_element.summary,
            metadata: raw_element.metadata,
            file: String::new(),
            line: line_of(source, span.start),
        });
    }
    let mut relations: Vec<Relation> = Vec::with_capacity(raw.relation.len());
    for raw_relation in raw.relation {
        let span = raw_relation.from.span();
        let from = raw_relation.from.into_inner();
        let to = raw_relation.to.into_inner();
        let apis = raw_relation.apis;
        let types = raw_relation.types;
        // 缺省（未写该键）与显式空数组必须可辨：前者是「不声明该种粒度」，后者是
        // 值面违例（`invalidValue`）。两张清单共用同一份判据，逐项拒与跨清单同名同批出
        if let Some(items) = &apis {
            diagnostics.extend(validate_apis(
                source,
                &from,
                &to,
                span.clone(),
                "apis",
                items,
            ));
        }
        if let Some(items) = &types {
            diagnostics.extend(validate_apis(
                source,
                &from,
                &to,
                span.clone(),
                "types",
                items,
            ));
        }
        if let (Some(apis), Some(types)) = (&apis, &types) {
            diagnostics.extend(cross_list_duplicates(source, &from, &to, apis, types));
        }
        relations.push(Relation {
            from,
            to,
            description: raw_relation.desc,
            apis: apis
                .unwrap_or_default()
                .into_iter()
                .map(::toml::Spanned::into_inner)
                .collect(),
            types: types
                .unwrap_or_default()
                .into_iter()
                .map(::toml::Spanned::into_inner)
                .collect(),
            file: String::new(),
            line: line_of(source, span.start),
            span: Some(SourceSpan::from(span)),
        });
    }
    (
        Model {
            elements,
            relations,
        },
        diagnostics,
    )
}

/// 关系名清单的值面五拒（空串 / 含空白 / 含 `::` / 同名重复 / 显式空数组），逐条出带位置
/// 的 `invalidValue`。
///
/// `field` 取清单名（`"apis"` / `"types"`）：两张清单共用这一份判据，MUST NOT 为 `types`
/// 复制第二份——文案里的清单名取 `field`，粒度词取 [`granularity_word`]。
///
/// 纪律：MUST NOT 静默去重、MUST NOT 静默截断、MUST NOT 把空数组当省略——「写重了」
/// 与「写对了」、「声明了零项」与「没声明」必须可辨。
fn validate_apis(
    source: &str,
    from: &str,
    to: &str,
    relation_span: std::ops::Range<usize>,
    field: &str,
    items: &[::toml::Spanned<String>],
) -> Vec<Diagnostic> {
    let diagnostic = |message: String, span: Option<std::ops::Range<usize>>| Diagnostic {
        kind: DiagnosticKind::InvalidValue,
        message,
        file: String::new(),
        line: span.as_ref().map_or(0, |span| line_of(source, span.start)),
        column: span.map(|span| column_of(source, span.start)),
    };
    if items.is_empty() {
        return vec![diagnostic(
            format!(
                "关系 {from} → {to} 的 {field} 是空数组：空数组与省略同义（不声明该种依赖粒度：\
                 {}）——删掉该键，或写入至少一个名字",
                granularity_word(field)
            ),
            Some(relation_span),
        )];
    }
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for item in items {
        let span = item.span();
        let name = item.get_ref();
        if name.is_empty() {
            diagnostics.push(diagnostic(
                format!("关系 {from} → {to} 的 {field} 含空串：只写名字（不得为空）"),
                Some(span),
            ));
            continue;
        }
        if name.chars().any(char::is_whitespace) {
            diagnostics.push(diagnostic(
                format!(
                    "关系 {from} → {to} 的 {field} 项 \"{name}\" 含空白：只写名字——不写签名 / \
                     参数 / 类型形状"
                ),
                Some(span),
            ));
            continue;
        }
        if name.contains("::") {
            diagnostics.push(diagnostic(
                format!(
                    "关系 {from} → {to} 的 {field} 项 \"{name}\" 含 `::`：只写名字，不写限定路径"
                ),
                Some(span),
            ));
            continue;
        }
        if !seen.insert(name) {
            diagnostics.push(diagnostic(
                format!("关系 {from} → {to} 的 {field} 项 \"{name}\" 重复：不重复（不做静默去重）"),
                Some(span),
            ));
            continue;
        }
    }
    diagnostics
}

/// 粒度词（`apis` 借值 / `types` 借类型）：只用于第五拒（显式空数组）的文案。
fn granularity_word(field: &str) -> &'static str {
    match field {
        "types" => "类型",
        _ => "API",
    }
}

/// 第六拒：同一条关系内 `types` 与 `apis` 的同名项即拒收（位置取 `types` 侧该项的
/// `span`）。
///
/// 拒绝而不是静默去重：同一个名字同时出现在两张清单，会让「这条边借了什么粒度」不可判；
/// MUST NOT 从任一张清单删掉同名项（那是对调用方的静默裁决）。
fn cross_list_duplicates(
    source: &str,
    from: &str,
    to: &str,
    apis: &[::toml::Spanned<String>],
    types: &[::toml::Spanned<String>],
) -> Vec<Diagnostic> {
    let declared: std::collections::BTreeSet<&str> =
        apis.iter().map(|item| item.get_ref().as_str()).collect();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for item in types {
        let name = item.get_ref().as_str();
        if !declared.contains(name) {
            continue;
        }
        let span = item.span();
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::InvalidValue,
            message: format!(
                "关系 {from} → {to} 的 types 项 \"{name}\" 与 apis 同名：同一个名字不能同时\
                 出现在 apis 与 types——同名只能留在其中一张清单"
            ),
            file: String::new(),
            line: line_of(source, span.start),
            column: Some(column_of(source, span.start)),
        });
    }
    diagnostics
}

/// `entry` 的值面判据：三态里的「有入口」一支 MUST 是 repo 相对 POSIX 且以源文件
/// 扩展名结尾的路径。
///
/// 判序固定（MUST NOT 交换）：**先比原文 `"none"` 再归一**——`"./none"` 归一后也是
/// `"none"`，先归一等于给「明说无入口」开出第二种写法。其余情形一律按路径判：归一后
/// 形态非法（绝对前缀 / 盘符 / `..` / 空段 / 空串）或末段不在源文件扩展名白名单内即
/// `invalidValue`，文案并列三态与五个扩展名。
///
/// 归一与形态判据全部经既有单点（[`crate::api::paths::checked_root`] 与
/// [`crate::scan::is_source_file`]），MUST NOT 在本层另写 `./` 剥离或第二份扩展名清单。
fn validate_entry(fqn: &str, entry: Option<&str>) -> Option<String> {
    validate_pointer(fqn, "entry", entry)
}

/// `api` 的值面判据：与 `entry` 逐位同形（同一个 [`validate_pointer`] 判据，零第二份）。
fn validate_api(fqn: &str, api: Option<&str>) -> Option<String> {
    validate_pointer(fqn, "api", api)
}

/// 指针字段（`entry` / `api`）的三态值面判据：省略 / `"none"` / repo 相对源文件路径。
///
/// 判序固定（MUST NOT 交换）：**先比原文 `"none"` 再归一**——`"./none"` 归一后也是
/// `"none"`，先归一等于给「明说无入口」开出第二种写法。
fn validate_pointer(fqn: &str, field: &str, value: Option<&str>) -> Option<String> {
    let value = value?;
    if value == crate::api::paths::ENTRY_NONE {
        return None;
    }
    let valid = crate::api::paths::checked_root(value)
        .is_some_and(|normalized| crate::scan::is_source_file(&normalized));
    if valid {
        return None;
    }
    Some(format!(
        "元素 {fqn} 的 {field} 值非法：`{value}`——三态只有三种写法：省略（未声明）/ \
         \"none\"（{noun}）/ 单个 repo 相对路径且以源文件扩展名结尾\
         （rs / ts / tsx / js / jsx）",
        noun = if field == "api" {
            "显式标记尚未定义 i 文件"
        } else {
            "明说无入口"
        }
    ))
}

/// `path` 的基数判据：`package` 至多一条包根（0 条 = 纯容器合法，1 条 = 包根
/// 目录），其余 kind 不设上界。
///
/// 越界出带位置的 `invalidValue`，位置取第 2 条 `path` 的 `span`（比元素表头更准）；
/// 元素照常入模型、诊断照常累积——「不跳过」的纪律在 `dto::graph_view` 的停摆分支，
/// 不在本层。
fn validate_path(
    source: &str,
    fqn: &str,
    kind: ElementKind,
    path: &[::toml::Spanned<String>],
) -> Option<Diagnostic> {
    if kind.allows_multiple_paths() || path.len() < 2 {
        return None;
    }
    let span = path[1].span();
    Some(Diagnostic {
        kind: DiagnosticKind::InvalidValue,
        message: format!(
            "元素 {fqn} 是 package：一个包至多一条包根目录（纯容器可留空）——多条 path 属 module"
        ),
        file: String::new(),
        line: line_of(source, span.start),
        column: Some(column_of(source, span.start)),
    })
}

/// parser / serde 错误 → 诊断种类（判定只看文案前缀；分类学需要机器可辨，文案
/// 本身零加工）。
///
/// `invalid type` 归 `invalidValue`（值域违例）：`kind` 非法取值与
/// `metadata` 非字符串值同属「值不合法」，不是语法面失败（spec 明写非字符串
/// metadata 值即 `invalidValue`）。
fn classify(message: &str) -> DiagnosticKind {
    if message.contains("unknown variant") || message.contains("invalid type") {
        DiagnosticKind::InvalidValue
    } else if message.contains("unknown field") {
        DiagnosticKind::UnknownField
    } else if message.contains("missing field") {
        DiagnosticKind::MissingField
    } else if message.contains("duplicate key") {
        DiagnosticKind::DuplicateElement
    } else {
        DiagnosticKind::SyntaxError
    }
}

/// 字节偏移 → 行号（1 起始；char 边界安全回退）。
pub(crate) fn line_of(source: &str, byte: usize) -> u32 {
    let end = boundary_before(source, byte);
    1 + source[..end].matches('\n').count() as u32
}

/// 字节偏移 → 列（1 起始，按 **char** 计——与 parser 的 caret 同单位）。
pub(crate) fn column_of(source: &str, byte: usize) -> u32 {
    let end = boundary_before(source, byte);
    let line_start = source[..end].rfind('\n').map_or(0, |index| index + 1);
    1 + source[line_start..end].chars().count() as u32
}

/// 偏移裁到 ≤ 源长的最近 char 边界（越界 / 落在多字节中间均回退）。
fn boundary_before(source: &str, byte: usize) -> usize {
    let mut end = byte.min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    end
}
