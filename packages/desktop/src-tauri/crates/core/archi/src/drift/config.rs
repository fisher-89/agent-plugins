//! 架构域看护配置读取与校验：架构域根下的配置文件（经
//! [`foundation::layout::archi_config_path`] 定位——本 crate 零文件名字面量）。
//!
//! **归属面写死**：工作区配置（openspec 域根）管执行（命令 / scope / 阈值 /
//! 保护），本文件管看护策略（豁免 / 扫描排除）——MUST NOT 出现第三个配置文件，
//! MUST NOT 把 `architecture` 键塞进工作区配置。
//!
//! **缺失即空配置**：文件不存在视为 `{ ignore: [], exclude: [], pathRules: { disabled: [] } }`
//! （冷启动合法起点，即范围判据全开），MUST NOT 报错。

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use super::report::ArchiDriftKind;

/// 架构域看护配置（三键封闭）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckConfig {
    /// 元素对豁免（第 2 层忽略规则；粒度封闭——只允许 `(from 元素, to 元素)`）
    pub ignore: Vec<IgnoreRule>,
    /// 文件级排除 glob（**追加**于七条默认约定之后，不替换）
    pub exclude: Vec<String>,
    /// 范围判据的关闭集（缺省全开）
    pub path_rules: PathRules,
}

/// 范围判据开关（减项：只关报告，不改归属）。
///
/// `disabled` 为空即全开——本仓存量零违例，故看护配置文件无需改动。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathRules {
    /// 被关闭的规则（每条带理由）
    pub disabled: Vec<PathRule>,
}

/// 一条被关闭的范围判据（`rule` 只收两新值，`reason` 必填非空白）。
///
/// `rule` 复用 [`ArchiDriftKind`]（值域与漂移词表逐字同名），MUST NOT 造第二个封闭枚举；
/// 只接受 `SiblingOverlap` / `AncestorContainment` 两值，其余值按「不在可关闭集」拒收。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathRule {
    /// 被关闭的判据（恰 `SiblingOverlap` / `AncestorContainment`）
    pub rule: ArchiDriftKind,
    /// 关闭理由（必填非空白——「为什么这条范围写得可以」必须可审计）
    pub reason: String,
}

/// 元素对豁免条目（`from` / `to` 均为模型内元素 FQN；`reason` 必填非空白）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoreRule {
    /// 引入方元素 FQN
    pub from: String,
    /// 被引入元素 FQN
    pub to: String,
    /// 豁免理由（必填非空白——「为什么这条依赖是对的」必须可审计）
    pub reason: String,
}

/// 线面形态（严格性经 `deny_unknown_fields` 承载：拼错键即 `Err`，MUST NOT 静默
/// 忽略而让用户以为豁免生效）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default)]
    ignore: Vec<RawIgnoreRule>,
    #[serde(default)]
    exclude: Vec<String>,
    #[serde(default, rename = "pathRules")]
    path_rules: RawPathRules,
}

/// 线面 `pathRules` 形态（`disabled` 条目逐条校验）。
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPathRules {
    #[serde(default)]
    disabled: Vec<RawPathRule>,
}

/// 线面 `pathRules.disabled[]` 条目（`rule` / `reason` 缺失可辨）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPathRule {
    #[serde(default)]
    rule: Option<String>,
    #[serde(default)]
    reason: Option<String>,
}

/// 线面豁免条目（`to` / `reason` 缺失可辨——分别是「元素对不完整」与「豁免必须
/// 带理由」两条错误文案）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIgnoreRule {
    from: String,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    reason: Option<String>,
}

/// 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨——
/// 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非法中止。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// 配置文件 JSON 语法错（含 EOF 截断）——文案带路径与解析器行列
    Syntax(String),
    /// 配置语义 / 形态非法（未知键 / `reason` 缺失 / 非法条目 / 读取失败）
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

/// 读取并校验看护配置：文件缺失 → 空配置；未知键 / `reason` 缺失或空白 /
/// `from` / `to` 不在模型内 / 非法 `exclude` → `Err`（文案指明条目）。
///
/// `known` 为模型内元素 FQN 集合（配置是声明，指向已删除元素即配置漂移 → 显式
/// `Err`）。
pub fn load_config(root: &Path, known: &BTreeSet<String>) -> Result<CheckConfig, ConfigError> {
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
fn validate(raw: RawConfig, known: &BTreeSet<String>) -> Result<CheckConfig, String> {
    let mut ignore: Vec<IgnoreRule> = Vec::new();
    for (index, entry) in raw.ignore.into_iter().enumerate() {
        let position = index + 1;
        let to = entry.to.ok_or_else(|| {
            format!(
                "架构域配置 ignore 第 {position} 条缺 `to`：豁免只允许 (元素, 元素) 元素对，\
                 MUST NOT 支持 glob 或单边形态"
            )
        })?;
        let reason = entry.reason.unwrap_or_default();
        if reason.trim().is_empty() {
            return Err(format!(
                "架构域配置 ignore 第 {position} 条（{} → {}）缺 `reason`：豁免必须带理由",
                entry.from, to
            ));
        }
        if !known.contains(&entry.from) {
            return Err(format!(
                "架构域配置 ignore 第 {position} 条的 `from` 不是模型内元素 FQN：\"{}\"\
                 （只允许 (元素, 元素) 元素对，`src/legacy/**` 一类 glob 形态被拒）",
                entry.from
            ));
        }
        if !known.contains(&to) {
            return Err(format!(
                "架构域配置 ignore 第 {position} 条的 `to` 不是模型内元素 FQN：\"{to}\"\
                 （只允许 (元素, 元素) 元素对，`src/legacy/**` 一类 glob 形态被拒）"
            ));
        }
        ignore.push(IgnoreRule {
            from: entry.from,
            to,
            reason: reason.trim().to_owned(),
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

    let path_rules = parse_path_rules(raw.path_rules)?;

    Ok(CheckConfig {
        ignore,
        exclude: raw.exclude,
        path_rules,
    })
}

/// `pathRules.disabled[]` 的校验（`rule` 恰两值、`reason` 必填非空白）。
///
/// 值域不另造封闭枚举：合法值清单由 [`ArchiDriftKind::as_str`] 拼出，只放行两条范围判据
/// ——把别的判据名写进来不是「拼错了」，而是「这条判据没有开关」。
fn parse_path_rules(raw: RawPathRules) -> Result<PathRules, String> {
    let closable = [
        ArchiDriftKind::SiblingOverlap,
        ArchiDriftKind::AncestorContainment,
    ];
    let allowed = closable
        .iter()
        .map(|kind| kind.as_str())
        .collect::<Vec<&str>>()
        .join(" / ");
    let mut disabled: Vec<PathRule> = Vec::new();
    for (index, entry) in raw.disabled.into_iter().enumerate() {
        let position = index + 1;
        let rule = entry.rule.ok_or_else(|| {
            format!(
                "架构域配置 pathRules.disabled 第 {position} 条缺 `rule`：范围判据开关只收 {allowed}"
            )
        })?;
        let matched = closable
            .iter()
            .find(|kind| kind.as_str() == rule.trim())
            .copied()
            .ok_or_else(|| {
                format!(
                    "架构域配置 pathRules.disabled 第 {position} 条的 `rule` 不是可关闭的范围判据：\"{rule}\"（只收 {allowed}）"
                )
            })?;
        let reason = entry.reason.unwrap_or_default();
        if reason.trim().is_empty() {
            return Err(format!(
                "架构域配置 pathRules.disabled 第 {position} 条（{}）缺 `reason`：关闭一条判据必须带理由",
                matched.as_str()
            ));
        }
        disabled.push(PathRule {
            rule: matched,
            reason: reason.trim().to_owned(),
        });
    }
    Ok(PathRules { disabled })
}
