//! 架构域看护配置读取与校验：架构域根下的配置文件（经
//! [`foundation::layout::archi_config_path`] 定位——本 crate 零文件名字面量）。
//!
//! **归属面写死**：工作区配置（openspec 域根）管执行（命令 / scope / 阈值 /
//! 保护），本文件管看护策略（豁免 / 扫描排除）——MUST NOT 出现第三个配置文件，
//! MUST NOT 把 `architecture` 键塞进工作区配置。
//!
//! **缺失即空配置**：文件不存在视为 `{ ignore: [], exclude: [] }`（冷启动合法起点，
//! 零豁免、零报错），MUST NOT 报错。
//!
//! **`ignore` 两级锚点 + 必填 `checks`**：每条恰是单元素条目（`element`）或元素对条目
//! （`from` + `to`）之一（混写 / 缺边 / 缺锚点即 `Err`），`checks` 必填非空（22 值封闭
//! 词表 = 漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十二值，由两组 `ALL`
//! 拼出），且形态 × 检查项 arity 必须匹配；`reason` 必填非空白。
//!
//! 边界：纯读盘、零写盘、零 spawn。

use std::path::Path;

use serde::Deserialize;

use super::api_gen::{ArchiApiFindingKind, ArchiDriftKind};

// 两型的类型本体在协议文件里声明（`lib.i.rs`，手写侧零同名定义）：本模块只再导出
// 它们并补 `Default`（协议里的 struct 不 derive `Default`）。
pub use super::api_gen::{CheckConfig, IgnoreRule};

// 协议里的 struct 不 derive `Default`（协议是手写真相、类型本体不在本模块改），故手写
// 空配置实现；clippy 的 `derivable_impls` 只看字段形态、看不到「类型本体不可改」这一约束。
#[allow(clippy::derivable_impls)]
impl Default for CheckConfig {
    fn default() -> Self {
        Self {
            ignore: Vec::new(),
            exclude: Vec::new(),
        }
    }
}

/// 线面形态（严格性经 `deny_unknown_fields` 承载：拼错键即 `Err`，MUST NOT 静默
/// 忽略而让用户以为豁免生效；旧第三键已下线，写它即未知字段 `Err`）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default)]
    ignore: Vec<RawIgnoreRule>,
    #[serde(default)]
    exclude: Vec<String>,
}

/// 线面豁免条目（五字段皆 `Option` 以辨「缺」与「有」——锚点形态互斥、`checks` 必填
/// 非空、`reason` 必填，各是一条点名第 N 条的错误文案）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIgnoreRule {
    #[serde(default)]
    element: Option<String>,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    checks: Option<Vec<String>>,
    #[serde(default)]
    reason: Option<String>,
}

/// 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨——
/// 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非法中止。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// 配置文件 JSON 语法错（含 EOF 截断）——文案带路径与解析器行列
    Syntax(String),
    /// 配置语义 / 形态非法（未知键 / 锚点形态违例 / `checks` 缺失或为空 / 未知检查项 /
    /// 形态 × 检查项不匹配 / `reason` 缺失或空白 / 非法条目 / 读取失败）
    Invalid(String),
}

impl ConfigError {
    /// 错误面人读文案（两态各自透传内层）。
    pub fn message(&self) -> String {
        match self {
            ConfigError::Syntax(message) | ConfigError::Invalid(message) => message.clone(),
        }
    }
}

/// 读取并校验看护配置（契约签名：错误面取人读文案）：文件缺失 → 空配置
/// `{ ignore: [], exclude: [] }`；未知键 / 锚点形态违例 / `checks` 缺失或为空 /
/// `reason` 缺失或空白 / 锚点不在模型内 / 未知检查项 / 形态 × 检查项不匹配 /
/// 非法 `exclude` → `Err`（文案点名第 N 条）。
///
/// `known` 为模型内元素 FQN 清单（配置是声明，指向已删除元素即配置漂移 → 显式
/// `Err`）。根收 `&str`（入口一次 `Path::new`，`resolve` 先例）。
pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String> {
    load_config_classified(root, known).map_err(|error| error.message())
}

/// 读取并校验看护配置（错误面二态可辨：JSON 语法错归 `Syntax`、语义 / 形态错与读取
/// 失败归 `Invalid`）。参数与校验面同 [`load_config`]。
pub(crate) fn load_config_classified(
    root: &str,
    known: &[String],
) -> Result<CheckConfig, ConfigError> {
    let root = Path::new(root);
    let path = foundation::layout::archi_config_path(root);
    if !path.is_file() {
        return Ok(CheckConfig::default());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("架构域配置读取失败（{}）：{error}", path.display()))
        .map_err(ConfigError::Invalid)?;
    let relative = crate::api::display(root, &path);
    let raw: RawConfig = serde_json::from_str(&text).map_err(|error| {
        let syntax = matches!(
            error.classify(),
            serde_json::error::Category::Syntax | serde_json::error::Category::Eof
        );
        if syntax {
            ConfigError::Syntax(format!(
                "架构域配置语法错误（{relative}）：{error}——修复该文件语法后重新运行架构检查"
            ))
        } else {
            ConfigError::Invalid(format!("架构域配置解析失败（{relative}）：{error}"))
        }
    })?;
    validate(raw, known).map_err(ConfigError::Invalid)
}

/// 配置条目语义校验（`load_config` 的形态层；所有失败归 `ConfigError::Invalid`）。
fn validate(raw: RawConfig, known: &[String]) -> Result<CheckConfig, String> {
    let entries = check_entries();
    let all_checks: Vec<&str> = entries.iter().map(|(word, _)| *word).collect();
    let mut ignore: Vec<IgnoreRule> = Vec::new();
    for (index, entry) in raw.ignore.into_iter().enumerate() {
        let position = index + 1;

        // 1. 锚点形态：单元素（`element`）与元素对（`from` + `to`）互斥
        let (element, from, to, arity) = match (entry.element, entry.from, entry.to) {
            (Some(element), None, None) => (Some(element), None, None, CheckArity::Element),
            (None, Some(from), Some(to)) => (None, Some(from), Some(to), CheckArity::Pair),
            (Some(_), _, _) => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条同时写了 `element` 与 `from` / `to`：\
                     锚点恰一种形态（单元素写 `element`、成对写 `from` + `to`），MUST NOT 混写"
                ))
            }
            (None, Some(_), None) => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条缺 `to`：元素对锚点须同时写 `from` 与 \
                     `to`（单元素锚点请写 `element`）"
                ))
            }
            (None, None, Some(_)) => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条缺 `from`：元素对锚点须同时写 `from` 与 \
                     `to`（单元素锚点请写 `element`）"
                ))
            }
            (None, None, None) => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条缺锚点：须写 `element`（单元素检查）或 \
                     `from` + `to`（成对检查）"
                ))
            }
        };
        let anchor = match (&element, &from, &to) {
            (Some(element), _, _) => element.clone(),
            (_, Some(from), Some(to)) => format!("{from} → {to}"),
            _ => String::new(),
        };

        // 2. `checks`：必填且非空（缺省不是「全免」）
        let checks = match entry.checks {
            None => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条（{anchor}）缺 `checks`：必填且非空，\
                     缺省不是「全免」"
                ))
            }
            Some(checks) if checks.is_empty() => {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条（{anchor}）的 `checks` 不得为空：\
                     至少列出一项要免的检查项"
                ))
            }
            Some(checks) => checks,
        };

        // 3. `reason`：必填非空白
        let reason = entry.reason.unwrap_or_default();
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(format!(
                "架构域配置 ignore 第 {position} 条（{anchor}）缺 `reason`：豁免必须带理由"
            ));
        }

        // 4. 锚点 FQN 存在性（粒度封闭：只允许模型内元素 FQN）
        if let Some(element) = &element {
            if !known.contains(element) {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条的 `element` 不是模型内元素 FQN：\
                     \"{element}\"（只允许模型内元素 FQN，`src/legacy/**` 一类 glob 形态被拒）"
                ));
            }
        }
        if let Some(from) = &from {
            if !known.contains(from) {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条的 `from` 不是模型内元素 FQN：\
                     \"{from}\"（只允许模型内元素 FQN，`src/legacy/**` 一类 glob 形态被拒）"
                ));
            }
        }
        if let Some(to) = &to {
            if !known.contains(to) {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条的 `to` 不是模型内元素 FQN：\
                     \"{to}\"（只允许模型内元素 FQN，`src/legacy/**` 一类 glob 形态被拒）"
                ));
            }
        }

        // 5. `checks` 逐项：封闭 22 值词表 + 形态 × arity 匹配，存词表规范词
        let mut words: Vec<String> = Vec::with_capacity(checks.len());
        for value in &checks {
            let trimmed = value.trim();
            let Some((word, entry_arity)) = entries.iter().find(|(word, _)| *word == trimmed)
            else {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条的 `checks` 含未知检查项 \"{trimmed}\"\
                     （合法值：{}）",
                    all_checks.join(" / ")
                ));
            };
            if *entry_arity != arity {
                return Err(format!(
                    "架构域配置 ignore 第 {position} 条的 `checks` 含 \"{word}\"，它须配{}锚点\
                     （本形态可用检查项：{}）",
                    arity.label(),
                    allowed_checks(arity).join(" / ")
                ));
            }
            words.push((*word).to_owned());
        }

        ignore.push(IgnoreRule {
            element,
            from,
            to,
            checks: words,
            reason: reason.to_owned(),
        });
    }

    for entry in &raw.exclude {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            return Err("架构域配置 exclude 含空白条目（文件级 glob 不得为空）".to_owned());
        }
        if !trimmed.contains('*') && !trimmed.contains('?') && !trimmed.contains('[') {
            return Err(format!(
                "架构域配置 exclude 条目不是文件级 glob：\"{trimmed}\"（目录请写 \
                 \"{trimmed}/**\" 形态）"
            ));
        }
    }

    Ok(CheckConfig {
        ignore,
        exclude: raw.exclude,
    })
}

/// 检查项的锚点形态（私有辅助，非词汇枚举）：单元素锚点 / 元素对锚点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckArity {
    /// 无 `to` 的单元素检查（条目写 `element`）
    Element,
    /// 成对检查（条目写 `from` + `to`）
    Pair,
}

impl CheckArity {
    /// 人读形态词（错误文案用）。
    fn label(self) -> &'static str {
        match self {
            CheckArity::Element => "单元素",
            CheckArity::Pair => "元素对",
        }
    }
}

/// 漂移判据的锚点形态（穷尽 `match`：新增 `ArchiDriftKind` 变体编译期红）。
fn drift_arity(kind: ArchiDriftKind) -> CheckArity {
    match kind {
        ArchiDriftKind::PathNotFound | ArchiDriftKind::NoPath | ArchiDriftKind::ApiWithoutPath => {
            CheckArity::Element
        }
        ArchiDriftKind::UndeclaredDependency
        | ArchiDriftKind::UndeclaredApi
        | ArchiDriftKind::UnfulfilledDeclaration
        | ArchiDriftKind::UnusedDeclaration
        | ArchiDriftKind::SiblingOverlap
        | ArchiDriftKind::AncestorContainment
        | ArchiDriftKind::GlobImport => CheckArity::Pair,
    }
}

/// 契约判据的锚点形态（穷尽 `match`：新增 `ArchiApiFindingKind` 变体编译期红）。
fn api_arity(kind: ArchiApiFindingKind) -> CheckArity {
    match kind {
        ArchiApiFindingKind::ApiEntryMissing
        | ArchiApiFindingKind::ApiMissing
        | ArchiApiFindingKind::ApiUnfulfilled
        | ArchiApiFindingKind::ApiUndeclared
        | ArchiApiFindingKind::ApiUnexpected
        | ArchiApiFindingKind::ProtocolUnlinked
        | ArchiApiFindingKind::DocMissing => CheckArity::Element,
        ArchiApiFindingKind::ApiShadowing
        | ArchiApiFindingKind::ApiNestedCrossCrate
        | ArchiApiFindingKind::ApiRelationMismatch
        | ArchiApiFindingKind::ProtocolForeignDep
        | ArchiApiFindingKind::ProtocolUndeclaredDep => CheckArity::Pair,
    }
}

/// 22 值词表（漂移 `ALL` 序 + 契约 `ALL` 序，不去重——两组词无重名）：`checks` 的
/// 唯一来源，MUST NOT 另列第二份字符串清单。
fn check_entries() -> Vec<(&'static str, CheckArity)> {
    ArchiDriftKind::ALL
        .iter()
        .map(|kind| (kind.as_str(), drift_arity(*kind)))
        .chain(
            ArchiApiFindingKind::ALL
                .iter()
                .map(|kind| (kind.as_str(), api_arity(*kind))),
        )
        .collect()
}

/// 某锚点形态可用的检查项（词表序过滤）：单元素 10 值 / 成对 12 值。
fn allowed_checks(arity: CheckArity) -> Vec<&'static str> {
    check_entries()
        .into_iter()
        .filter(|(_, entry_arity)| *entry_arity == arity)
        .map(|(word, _)| word)
        .collect()
}
