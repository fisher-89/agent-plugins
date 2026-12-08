//! 工作区配置文件（仓库根 `.dev-team` 下，路径经 `foundation::layout` 解析）的读取、
//! 校验与文件面投影。
//!
//! 三件事先讲清，后面所有规则都由它们推出：
//!
//! 1. **两副面孔**：`WorkspaceConfig` 挂 `#[serde(rename_all = "camelCase")]`，故
//!    `serde_json::to_value` 产出的是 *wire* 面孔（`staticAnalysis` /
//!    `writeProtection` / `dependsOn`，且未知字段收在 `extra: [{key,value}]` 包装里）；
//!    磁盘上的 *file* 面孔是 snake_case 且 `extra` 展开回顶层。两者不同名，
//!    **落盘只经 `to_file_value`**——直接用 wire 面孔落盘会让写保护规则与项目依赖
//!    在下次读取时落进 passthrough（静默失效）。
//! 2. **`null` 位语义**：`Option` 字段在线面序列化为 `null`，而组装层对可选字段位的
//!    显式 `null` 与键缺失同处置（都是「未设」）——这正是自洽不变量（组装产物回写
//!    后再组装零诊断）不需要任何特例的原因。
//! 3. **未知键口径**：顶层未知键无条件 passthrough 进 `extra`（key + 原文值，无诊断）；
//!    元素（suite / project / 写保护规则）内的未知子键在组装路径上静默丢弃。

#![cfg_attr(test, allow(non_snake_case))]

use std::{
    fs,
    path::{Path, PathBuf},
};

use foundation::layout::config_path;
use serde::Serialize;
use serde_json::{Map, Value};
use specta::Type;

/// `schema` 字段固定字面量 `spec-driven`
const SCHEMA_LITERAL: &str = "spec-driven";

/// suite 执行目录默认值（缺省为仓库根 `.`）
const SUITE_CWD_DEFAULT: &str = ".";

/// 行覆盖率阈值默认值（70）
const COVERAGE_LINES_DEFAULT: f64 = 70.0;

/// 分支覆盖率阈值默认值（60）
const COVERAGE_BRANCHES_DEFAULT: f64 = 60.0;

/// 函数覆盖率阈值默认值（65）
const COVERAGE_FUNCTIONS_DEFAULT: f64 = 65.0;

/// 变异测试得分阈值默认值（60）
const MUTATION_SCORE_DEFAULT: f64 = 60.0;

/// 顶层已知字段集合：其余键全部 passthrough 进 [`WorkspaceConfig::extra`]。
const KNOWN_KEYS: [&str; 8] = [
    "$schema",
    "schema",
    "context",
    "rules",
    "static_analysis",
    "projects",
    "tests",
    "write_protection",
];

/// 顶层已知字段集合的只读出口（八键；知识派生段与写入器 P2 锚的唯一持有者）。
pub fn known_keys() -> &'static [&'static str] {
    &KNOWN_KEYS
}

/// 测试框架八值枚举（wire 串逐变体显式 rename 对位，声明序同 wire 序）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub enum TestFramework {
    #[serde(rename = "jest")]
    Jest,
    #[serde(rename = "vitest")]
    Vitest,
    #[serde(rename = "vite-plus")]
    VitePlus,
    #[serde(rename = "bun")]
    Bun,
    #[serde(rename = "rust")]
    Rust,
    #[serde(rename = "node-test")]
    NodeTest,
    #[serde(rename = "go")]
    Go,
    #[serde(rename = "pytest")]
    Pytest,
}

impl TestFramework {
    /// 八值枚举清单（与 [`parse_framework`] 双向互证；知识派生段与写入器 P2 锚共用）
    pub const ALL: &'static [TestFramework; 8] = &[
        TestFramework::Jest,
        TestFramework::Vitest,
        TestFramework::VitePlus,
        TestFramework::Bun,
        TestFramework::Rust,
        TestFramework::NodeTest,
        TestFramework::Go,
        TestFramework::Pytest,
    ];

    /// 值 → 文件面字面量（与 [`parse_framework`] 的 match 逐值对位）
    pub fn as_str(&self) -> &'static str {
        match self {
            TestFramework::Jest => "jest",
            TestFramework::Vitest => "vitest",
            TestFramework::VitePlus => "vite-plus",
            TestFramework::Bun => "bun",
            TestFramework::Rust => "rust",
            TestFramework::NodeTest => "node-test",
            TestFramework::Go => "go",
            TestFramework::Pytest => "pytest",
        }
    }
}

/// 覆盖率阈值（百分点 0–100）：三阈值恒有值——文件显式设值原样保留，
/// 未设 / 非法吃默认（70 / 60 / 65）。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CoverageThresholds {
    /// 行覆盖率阈值（默认 70）
    pub lines: f64,
    /// 分支覆盖率阈值（默认 60）
    pub branches: f64,
    /// 函数覆盖率阈值（默认 65）
    pub functions: f64,
}

impl Default for CoverageThresholds {
    /// 全默认基线：70 / 60 / 65。
    fn default() -> Self {
        Self {
            lines: COVERAGE_LINES_DEFAULT,
            branches: COVERAGE_BRANCHES_DEFAULT,
            functions: COVERAGE_FUNCTIONS_DEFAULT,
        }
    }
}

/// 变异测试配置：`score` 恒有值（未设 / 非法吃默认 60）；`cwd` 无默认；
/// `ignore_patterns` 无默认（执行侧恒注入内置排除项，未设时仅内置项）。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationConfig {
    /// 突变执行目录（相对 `tests[].root`；未设为 `None`，Stryker 由消费者按
    /// LCA(suite root, 测试执行目录, config 文件目录) 计算并夹回 workspace root）
    pub cwd: Option<String>,
    /// 变异测试得分阈值（默认 60）
    pub score: f64,
    /// sandbox 复制排除 glob（相对 mutation 执行目录；`Some` 原样追加在
    /// 执行侧内置 `openspec` / `.dev-team` 排除项之后，`None` 时仅内置项）
    pub ignore_patterns: Option<Vec<String>>,
}

impl Default for MutationConfig {
    /// 全默认基线：`cwd` 未设、score 60、排除面无（仅执行侧内置项）。
    fn default() -> Self {
        Self {
            cwd: None,
            score: MUTATION_SCORE_DEFAULT,
            ignore_patterns: None,
        }
    }
}

/// 测试 suite 配置（合法 suite 原样保留 + 默认值填充；`root` / `framework`
/// 非法的 suite 整体剔除并记 diagnostics）
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TestSuite {
    /// suite 锚点路径（相对项目根，非空且无 glob 通配符）
    pub root: String,
    /// 测试框架
    pub framework: TestFramework,
    /// 执行目录（相对 root，默认 `.`）
    pub cwd: String,
    /// 框架配置文件路径（相对 root；未设为 `None`）
    pub config: Option<String>,
    /// 匹配 glob 列表（相对 root；未设为 `None`）
    pub includes: Option<Vec<String>>,
    /// 排除 glob 列表（相对 root；未设为 `None`）
    pub excludes: Option<Vec<String>>,
    /// 覆盖率阈值（三阈值恒有值）
    pub coverage: CoverageThresholds,
    /// 变异测试配置（score 恒有值）
    pub mutation: MutationConfig,
}

/// 自定义规则配置，按工作流阶段分组；子字段为字符串列表或未设。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RulesConfig {
    /// 提案阶段的自定义规则列表（未设为 `None`）
    pub proposal: Option<Vec<String>>,
    /// 任务阶段的自定义规则列表（未设为 `None`）
    pub tasks: Option<Vec<String>>,
}

/// 写入保护配置。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteProtection {
    /// 需要保护的文件 glob 模式列表（未设为 `None`）
    pub files: Option<Vec<WriteProtectionFile>>,
}

/// 单条写入保护规则；`glob` 非空串或非字符串的整条剔除并记 diagnostics。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteProtectionFile {
    /// 文件路径 glob 模式（未设为 `None`）
    pub glob: Option<String>,
    /// 自定义拒绝原因（未设为 `None`）
    pub reason: Option<String>,
}

/// 项目配置（依赖引导项目锚点）：`root` 为目录锚点，`language` /
/// `depends_on` / `install` 为软规则字段。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    /// 项目目录（非空、非绝对、无 `..` 段 / glob 通配符）
    pub root: String,
    /// 编码语言标注（开放字符串：零白名单 / 零归一 / 不与 `tests[].framework`
    /// 交叉校验；未设为 `None`）——声明型字段，消费侧归一单点见
    /// desktop-workspace-config
    pub language: Option<String>,
    /// 依赖的项目根（保序、不去重、零引用校验；未设为 `None`）——唯一消费者为
    /// bootstrap 拓扑序安装（见 desktop-change-worktree「确定性依赖 bootstrap」）
    pub depends_on: Option<Vec<String>>,
    /// 依赖引导安装命令覆盖（非空字符串；未设为 `None`）——配置时替代该项目根的
    /// lockfile 扫描，cwd 仍为项目目录
    pub install: Option<String>,
}

/// 顶层未知字段 passthrough 载体：key + 原文值原样保留、无诊断。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigExtraField {
    /// 未知字段名
    pub key: String,
    /// 原文值（嵌套形态无损保留；出线 TS `unknown`）
    pub value: Value,
}

/// 永远合法的完整工作区配置：合法字段原样保留、违例字段吃默认、未知字段
/// 进 `extra`。只序列化方向（组装层 `assemble` 从原文 `Value` 逐字段判定
/// 处置，本类型从不反序列化）。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConfig {
    /// schema 规则文件引用（线面字段名 `$schema`）
    #[serde(rename = "$schema")]
    pub schema_ref: Option<String>,
    /// 模式标识，固定为 `spec-driven`（未设 / 非法吃默认）
    pub schema: String,
    /// 项目上下文描述（未设为 `None`）
    pub context: Option<String>,
    /// 自定义规则配置（未设为 `None`）
    pub rules: Option<RulesConfig>,
    /// 静态分析工具配置（未设为 `None`）
    pub static_analysis: Option<String>,
    /// 依赖引导项目锚点列表（元素携可选 `language` / `depends_on` / `install`；
    /// 保序；未设 / 显式 null → 空列表且无诊断）
    pub projects: Vec<ProjectConfig>,
    /// 测试 suite 配置列表（保序；违例 suite 剔除）
    pub tests: Vec<TestSuite>,
    /// 写入保护配置（未设为 `None`）
    pub write_protection: Option<WriteProtection>,
    /// 顶层未知字段 passthrough（key + 原文值）
    pub extra: Vec<ConfigExtraField>,
}

impl Default for WorkspaceConfig {
    /// 全默认基线：`schema` 为 `spec-driven`、
    /// `tests` 为空列表、其余可选字段未设；供文件级四分支与组装层复用。
    fn default() -> Self {
        Self {
            schema_ref: None,
            schema: SCHEMA_LITERAL.to_owned(),
            context: None,
            rules: None,
            static_analysis: None,
            projects: Vec::new(),
            tests: Vec::new(),
            write_protection: None,
            extra: Vec::new(),
        }
    }
}

/// 诊断类别（前端状态面映射口径）：`fileMissing` → 空态；
/// `readFailed` / `jsonInvalid` → inline 错误；`invalidValue` /
/// `defaultApplied` → 警示区条目。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticKind {
    /// 配置文件不存在（多数 workspace 常态，空态来源、非错误）
    FileMissing,
    /// 配置文件存在但不可读（inline 错误来源）
    ReadFailed,
    /// JSON 语法非法（inline 错误来源）
    JsonInvalid,
    /// 字段违例（已按规则处置）
    InvalidValue,
    /// 字段未设、吃默认值
    DefaultApplied,
}

/// 单条诊断：`path` 为点路径（文件级 `$`，suite 内形如
/// `tests[0].coverage.lines`），`message` 为中文人读文案（含违例原值与
/// 所落默认值）。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDiagnostic {
    /// 诊断类别
    pub kind: DiagnosticKind,
    /// 违例 / 吃默认字段的点路径
    pub path: String,
    /// 中文人读文案
    pub message: String,
}

/// 配置报告信封（core 域类型，命令线面另有平移 DTO）：`config` 永远合法，
/// `diagnostics` 与 config 同一次组装产出、`path` 可对位 config 字段。
#[derive(Debug, Clone)]
pub struct ConfigReport {
    /// 永远合法的完整配置
    pub config: WorkspaceConfig,
    /// 逐条诊断（文件态 / 违例 / 吃默认）
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// 原文值人读片段（进 message 的违例原值）：字符串带引号、复合类型只报类型名。
fn describe_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => format!("{b}"),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("\"{s}\""),
        Value::Array(_) => "数组".to_owned(),
        Value::Object(_) => "对象".to_owned(),
    }
}

fn invalid(path: &str, message: String) -> ConfigDiagnostic {
    ConfigDiagnostic {
        kind: DiagnosticKind::InvalidValue,
        path: path.to_owned(),
        message,
    }
}

fn defaulted(path: &str, message: String) -> ConfigDiagnostic {
    ConfigDiagnostic {
        kind: DiagnosticKind::DefaultApplied,
        path: path.to_owned(),
        message,
    }
}

/// 可选字符串字段通用组装：缺失 / 显式 null → `None` 无诊断；字符串 →
/// `Some`；其余非字符串 → `None` + `InvalidValue`。
fn opt_string(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<String> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(other) => {
            diagnostics.push(invalid(
                path,
                format!(
                    "字段 {key} 必须为字符串（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    }
}

/// 可选非空字符串字段通用组装：缺失 / 显式 null → `None` 无诊断；非空字符串 →
/// `Some`；空串 / 非字符串 → `None` + `InvalidValue`（空命令会 spawn 成空 shell
/// 行，按未设处置）。
fn opt_nonempty_string(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<String> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
        Some(other) => {
            diagnostics.push(invalid(
                path,
                format!(
                    "字段 {key} 必须为非空字符串（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    }
}

/// 可选字符串列表字段通用组装：缺失 / 显式 null → `None` 无诊断；全字符串
/// 数组 → `Some`；非数组或元素混入非字符串 → `None` + `InvalidValue`。
fn opt_string_list(
    map: &Map<String, Value>,
    key: &str,
    path: &str,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<Vec<String>> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => {
            let mut list = Vec::with_capacity(items.len());
            let mut valid = true;
            for item in items {
                match item.as_str() {
                    Some(entry) => list.push(entry.to_owned()),
                    None => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid {
                Some(list)
            } else {
                diagnostics.push(invalid(
                    path,
                    format!("字段 {key} 必须为字符串数组（存在非字符串元素），已按未设处理。"),
                ));
                None
            }
        }
        Some(other) => {
            diagnostics.push(invalid(
                path,
                format!(
                    "字段 {key} 必须为字符串数组（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    }
}

/// 数值阈值字段通用组装：缺失 → 默认 + `DefaultApplied`；0–100 内数值原样；
/// 越界或非数值 → 默认 + `InvalidValue`。
fn threshold(
    map: &Map<String, Value>,
    key: &str,
    default: f64,
    path: &str,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> f64 {
    match map.get(key) {
        None => {
            diagnostics.push(defaulted(
                path,
                format!("阈值 {key} 未设置，使用默认值 {default}。"),
            ));
            default
        }
        Some(value) => match value.as_f64() {
            Some(number) if (0.0..=100.0).contains(&number) => number,
            _ => {
                diagnostics.push(invalid(
                    path,
                    format!(
                        "阈值 {key} 必须为 0–100 的数值（原值 {}），使用默认值 {default}。",
                        describe_value(value)
                    ),
                ));
                default
            }
        },
    }
}

/// wire 串 → 框架枚举（八值逐一对位）。
fn parse_framework(value: &str) -> Option<TestFramework> {
    match value {
        "jest" => Some(TestFramework::Jest),
        "vitest" => Some(TestFramework::Vitest),
        "vite-plus" => Some(TestFramework::VitePlus),
        "bun" => Some(TestFramework::Bun),
        "rust" => Some(TestFramework::Rust),
        "node-test" => Some(TestFramework::NodeTest),
        "go" => Some(TestFramework::Go),
        "pytest" => Some(TestFramework::Pytest),
        _ => None,
    }
}

/// suite 元素组装：`root` / `framework` 必需字段缺失或非法 → 整 suite 剔除
/// （`None`）+ `InvalidValue`；其余字段按 prefault / 类型规则逐字段处置。
fn assemble_suite(
    item: &Value,
    index: usize,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<TestSuite> {
    let suite_path = format!("tests[{index}]");
    let Some(map) = item.as_object() else {
        diagnostics.push(invalid(
            &suite_path,
            format!(
                "suite 必须为对象（原值 {}），该 suite 已被剔除。",
                describe_value(item)
            ),
        ));
        return None;
    };

    // 必需字段 root：非空且无 glob 通配符（`*` `?` `{` `[`），违例剔除整 suite
    let root_path = format!("{suite_path}.root");
    let root = match map.get("root") {
        None => {
            diagnostics.push(invalid(
                &root_path,
                "suite 必需字段 root 缺失，该 suite 已被剔除。".to_owned(),
            ));
            return None;
        }
        Some(Value::String(root)) if !root.is_empty() && !root.contains(['*', '?', '{', '[']) => {
            root.clone()
        }
        Some(other) => {
            diagnostics.push(invalid(
                &root_path,
                format!(
                    "suite root 必须为非空字符串且不含 glob 通配符（原值 {}），该 suite 已被剔除。",
                    describe_value(other)
                ),
            ));
            return None;
        }
    };

    // 必需字段 framework：八值枚举，违例剔除整 suite
    let framework_path = format!("{suite_path}.framework");
    let framework = match map.get("framework") {
        None => {
            diagnostics.push(invalid(
                &framework_path,
                "suite 必需字段 framework 缺失，该 suite 已被剔除。".to_owned(),
            ));
            return None;
        }
        Some(value @ Value::String(_)) => match value.as_str().and_then(parse_framework) {
            Some(framework) => framework,
            None => {
                diagnostics.push(invalid(
                    &framework_path,
                    format!(
                        "suite framework 必须为受支持的框架枚举值（原值 {}），该 suite 已被剔除。",
                        describe_value(value)
                    ),
                ));
                return None;
            }
        },
        Some(other) => {
            diagnostics.push(invalid(
                &framework_path,
                format!(
                    "suite framework 必须为受支持的框架枚举值（原值 {}），该 suite 已被剔除。",
                    describe_value(other)
                ),
            ));
            return None;
        }
    };

    // cwd：prefault('.')——缺失吃默认 + DefaultApplied，非法吃默认 + InvalidValue
    let cwd_path = format!("{suite_path}.cwd");
    let cwd = match map.get("cwd") {
        None => {
            diagnostics.push(defaulted(
                &cwd_path,
                format!("suite cwd 未设置，使用默认值 \"{SUITE_CWD_DEFAULT}\"。"),
            ));
            SUITE_CWD_DEFAULT.to_owned()
        }
        Some(Value::String(cwd)) => cwd.clone(),
        Some(other) => {
            diagnostics.push(invalid(
                &cwd_path,
                format!(
                    "suite cwd 必须为字符串（原值 {}），使用默认值 \"{SUITE_CWD_DEFAULT}\"。",
                    describe_value(other)
                ),
            ));
            SUITE_CWD_DEFAULT.to_owned()
        }
    };

    // config：nonempty 可选——空串或非字符串 → None + InvalidValue，缺失 / null 无诊断
    let config_path = format!("{suite_path}.config");
    let config = match map.get("config") {
        None | Some(Value::Null) => None,
        Some(Value::String(config)) if !config.is_empty() => Some(config.clone()),
        Some(other) => {
            diagnostics.push(invalid(
                &config_path,
                format!(
                    "suite config 必须为非空字符串（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    };

    let includes_path = format!("{suite_path}.includes");
    let includes = opt_string_list(map, "includes", &includes_path, diagnostics);
    let excludes_path = format!("{suite_path}.excludes");
    let excludes = opt_string_list(map, "excludes", &excludes_path, diagnostics);

    // coverage：对象级 prefault({})——缺失三阈值逐字段 DefaultApplied；
    // 非对象三阈值全默认 + InvalidValue；对象内逐阈值走 threshold 组装
    let coverage_path = format!("{suite_path}.coverage");
    let coverage = match map.get("coverage") {
        None => {
            for (key, default) in [
                ("lines", COVERAGE_LINES_DEFAULT),
                ("branches", COVERAGE_BRANCHES_DEFAULT),
                ("functions", COVERAGE_FUNCTIONS_DEFAULT),
            ] {
                diagnostics.push(defaulted(
                    &format!("{coverage_path}.{key}"),
                    format!("覆盖率阈值 {key} 未设置，使用默认值 {default}。"),
                ));
            }
            CoverageThresholds::default()
        }
        Some(Value::Object(coverage_map)) => CoverageThresholds {
            lines: threshold(
                coverage_map,
                "lines",
                COVERAGE_LINES_DEFAULT,
                &format!("{coverage_path}.lines"),
                diagnostics,
            ),
            branches: threshold(
                coverage_map,
                "branches",
                COVERAGE_BRANCHES_DEFAULT,
                &format!("{coverage_path}.branches"),
                diagnostics,
            ),
            functions: threshold(
                coverage_map,
                "functions",
                COVERAGE_FUNCTIONS_DEFAULT,
                &format!("{coverage_path}.functions"),
                diagnostics,
            ),
        },
        Some(other) => {
            diagnostics.push(invalid(
                &coverage_path,
                format!(
                    "coverage 必须为对象（原值 {}），三个覆盖率阈值均使用默认值。",
                    describe_value(other)
                ),
            ));
            CoverageThresholds::default()
        }
    };

    // mutation：对象级 prefault({})——缺失 cwd None（无诊断）+ score 默认
    // DefaultApplied；非对象同缺失处置 + InvalidValue；对象内逐字段组装
    let mutation_path = format!("{suite_path}.mutation");
    let score_defaulted = |diagnostics: &mut Vec<ConfigDiagnostic>| {
        diagnostics.push(defaulted(
            &format!("{mutation_path}.score"),
            format!("变异测试得分阈值 score 未设置，使用默认值 {MUTATION_SCORE_DEFAULT}。"),
        ));
    };
    let mutation = match map.get("mutation") {
        None => {
            score_defaulted(diagnostics);
            MutationConfig::default()
        }
        Some(Value::Object(mutation_map)) => MutationConfig {
            cwd: opt_string(
                mutation_map,
                "cwd",
                &format!("{mutation_path}.cwd"),
                diagnostics,
            ),
            score: threshold(
                mutation_map,
                "score",
                MUTATION_SCORE_DEFAULT,
                &format!("{mutation_path}.score"),
                diagnostics,
            ),
            ignore_patterns: opt_string_list(
                mutation_map,
                "ignore_patterns",
                &format!("{mutation_path}.ignore_patterns"),
                diagnostics,
            ),
        },
        Some(other) => {
            diagnostics.push(invalid(
                &mutation_path,
                format!(
                    "mutation 必须为对象（原值 {}），得分阈值使用默认值。",
                    describe_value(other)
                ),
            ));
            score_defaulted(diagnostics);
            MutationConfig::default()
        }
    };

    Some(TestSuite {
        root,
        framework,
        cwd,
        config,
        includes,
        excludes,
        coverage,
        mutation,
    })
}

/// 写入保护规则组装：元素非对象或 `glob` 非空串违例 → 该条剔除 + `InvalidValue`；
/// `reason` 非字符串 → `None` + `InvalidValue`；合法条目原样保留。
fn assemble_file_rule(
    item: &Value,
    index: usize,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<WriteProtectionFile> {
    let rule_path = format!("write_protection.files[{index}]");
    let Some(map) = item.as_object() else {
        diagnostics.push(invalid(
            &rule_path,
            format!(
                "写入保护规则必须为对象（原值 {}），该条规则已被剔除。",
                describe_value(item)
            ),
        ));
        return None;
    };

    let glob = match map.get("glob") {
        None | Some(Value::Null) => None,
        Some(Value::String(glob)) if !glob.is_empty() => Some(glob.clone()),
        Some(other) => {
            diagnostics.push(invalid(
                &format!("{rule_path}.glob"),
                format!(
                    "写入保护规则 glob 必须为非空字符串（原值 {}），该条规则已被剔除。",
                    describe_value(other)
                ),
            ));
            return None;
        }
    };
    let reason = opt_string(map, "reason", &format!("{rule_path}.reason"), diagnostics);
    Some(WriteProtectionFile { glob, reason })
}

/// 项目 `root` 合法性：非空白、非绝对、无 `..` 段 / 盘符 / glob 通配符。
///
/// 该路径会成为依赖引导安装命令的进程 cwd——绝对路径与 `..` 会逃出
/// 执行根，故在解析期词法拒绝（`:` 一并拒绝：Windows 盘符与 ADS 形式，
/// 同时使判定跨平台一致）。
fn is_valid_project_root(root: &str) -> bool {
    if root.trim().is_empty() || root.contains(['*', '?', '{', '[', ':']) {
        return false;
    }
    if root.split(['/', '\\']).any(|segment| segment == "..") {
        return false;
    }
    let path = Path::new(root);
    if path.is_absolute() {
        return false;
    }
    path.components().all(|component| {
        matches!(
            component,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    })
}

/// 项目元素组装：非对象 / `root` 缺失或非法 → 整条剔除 + `InvalidValue`；
/// 合法条目原样保留（`language` / `depends_on` / `install` 只判类型、不参与去留；其余
/// 未知子键忽略，对齐 suite 元素处置）。
fn assemble_project(
    item: &Value,
    index: usize,
    diagnostics: &mut Vec<ConfigDiagnostic>,
) -> Option<ProjectConfig> {
    let project_path = format!("projects[{index}]");
    let Some(map) = item.as_object() else {
        diagnostics.push(invalid(
            &project_path,
            format!(
                "项目必须为对象（原值 {}），该项目已被剔除。",
                describe_value(item)
            ),
        ));
        return None;
    };

    let root_path = format!("{project_path}.root");
    let root = match map.get("root") {
        None => {
            diagnostics.push(invalid(
                &root_path,
                "项目必需字段 root 缺失，该项目已被剔除。".to_owned(),
            ));
            return None;
        }
        Some(Value::String(root)) if is_valid_project_root(root) => root.clone(),
        Some(other) => {
            diagnostics.push(invalid(
                &root_path,
                format!(
                    "项目 root 必须为非空相对路径字符串（不得为绝对路径、\
                     包含 \"..\" 段 / \":\" 或 glob 通配符；原值 {}），该项目已被剔除。",
                    describe_value(other)
                ),
            ));
            return None;
        }
    };
    let language = opt_string(
        map,
        "language",
        &format!("{project_path}.language"),
        diagnostics,
    );
    let depends_on = opt_string_list(
        map,
        "depends_on",
        &format!("{project_path}.depends_on"),
        diagnostics,
    );
    let install = opt_nonempty_string(
        map,
        "install",
        &format!("{project_path}.install"),
        diagnostics,
    );
    Some(ProjectConfig {
        root,
        language,
        depends_on,
        install,
    })
}

/// 组装校验纯函数（design「配置语义移植对照」表逐行落地）：对顶层对象逐字段
/// 判定处置——合法字段原样保留、违例字段按行处置（有默认者吃默认 +
/// `InvalidValue`；suite 必需字段非法剔除整个 suite）、缺失 prefault 字段逐
/// 字段 `DefaultApplied`、顶层未知键收进 `extra`（key + 原文值）。
///
/// 自洽不变量：产出 config 经 `serde_json::to_value` 回写后再过同一
/// [`assemble`]，diagnostics 必为空——`None` 字段线面序列化为 `null`，组装
/// 层对可选字段位的 null 与键缺失同处置（见模块 doc「null 位语义」）。
fn assemble(map: &Map<String, Value>) -> (WorkspaceConfig, Vec<ConfigDiagnostic>) {
    let mut diagnostics: Vec<ConfigDiagnostic> = Vec::new();

    let schema_ref = opt_string(map, "$schema", "$schema", &mut diagnostics);

    // schema 字面量端口：非 `"spec-driven"`（含缺失）一律落默认
    let schema = match map.get("schema") {
        None => {
            diagnostics.push(defaulted(
                "schema",
                format!("schema 字段未设置，使用默认值 \"{SCHEMA_LITERAL}\"。"),
            ));
            SCHEMA_LITERAL.to_owned()
        }
        Some(Value::String(schema)) if schema == SCHEMA_LITERAL => schema.clone(),
        Some(other) => {
            diagnostics.push(invalid(
                "schema",
                format!(
                    "schema 字段必须为字面量 \"{SCHEMA_LITERAL}\"（原值 {}），使用默认值。",
                    describe_value(other)
                ),
            ));
            SCHEMA_LITERAL.to_owned()
        }
    };

    let context = opt_string(map, "context", "context", &mut diagnostics);
    let static_analysis = opt_string(map, "static_analysis", "static_analysis", &mut diagnostics);

    // rules：非对象 → 整体 None + InvalidValue（显式 null 同缺失，无诊断）；
    // 对象内子字段非字符串数组 → 该子字段 None + InvalidValue（path 形如 rules.proposal）
    let rules = match map.get("rules") {
        None | Some(Value::Null) => None,
        Some(Value::Object(rules_map)) => Some(RulesConfig {
            proposal: opt_string_list(rules_map, "proposal", "rules.proposal", &mut diagnostics),
            tasks: opt_string_list(rules_map, "tasks", "rules.tasks", &mut diagnostics),
        }),
        Some(other) => {
            diagnostics.push(invalid(
                "rules",
                format!(
                    "rules 字段必须为对象（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    };

    // projects：静默空列表——缺失 / 显式 null 无诊断（「有配置才按项目根扫描」，
    // 不吃 DefaultApplied 噪音）；非数组 → 空列表 + InvalidValue；元素逐个
    // 组装，违例剔除、合法保序
    let projects = match map.get("projects") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| assemble_project(item, index, &mut diagnostics))
            .collect(),
        Some(other) => {
            diagnostics.push(invalid(
                "projects",
                format!(
                    "projects 字段必须为数组（原值 {}），使用空项目列表 []。",
                    describe_value(other)
                ),
            ));
            Vec::new()
        }
    };

    // tests：prefault([])——缺失吃默认 + DefaultApplied；非数组吃默认 +
    // InvalidValue；元素逐个组装，违例 suite 剔除、合法 suite 保序保留
    let tests = match map.get("tests") {
        None => {
            diagnostics.push(defaulted(
                "tests",
                "tests 字段未设置，使用空 suite 列表 []。".to_owned(),
            ));
            Vec::new()
        }
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| assemble_suite(item, index, &mut diagnostics))
            .collect(),
        Some(other) => {
            diagnostics.push(invalid(
                "tests",
                format!(
                    "tests 字段必须为数组（原值 {}），使用空 suite 列表 []。",
                    describe_value(other)
                ),
            ));
            Vec::new()
        }
    };

    // write_protection：非对象 → None + InvalidValue（显式 null 同缺失）；对象内
    // files 非数组 → files None + InvalidValue（path write_protection.files）；逐条规则组装
    let write_protection = match map.get("write_protection") {
        None | Some(Value::Null) => None,
        Some(Value::Object(protection_map)) => match protection_map.get("files") {
            None | Some(Value::Null) => Some(WriteProtection { files: None }),
            Some(Value::Array(items)) => Some(WriteProtection {
                files: Some(
                    items
                        .iter()
                        .enumerate()
                        .filter_map(|(index, item)| {
                            assemble_file_rule(item, index, &mut diagnostics)
                        })
                        .collect(),
                ),
            }),
            Some(other) => {
                diagnostics.push(invalid(
                    "write_protection.files",
                    format!(
                        "write_protection.files 必须为数组（原值 {}），已按未设处理。",
                        describe_value(other)
                    ),
                ));
                Some(WriteProtection { files: None })
            }
        },
        Some(other) => {
            diagnostics.push(invalid(
                "write_protection",
                format!(
                    "write_protection 字段必须为对象（原值 {}），已按未设处理。",
                    describe_value(other)
                ),
            ));
            None
        }
    };

    // 顶层未知字段 passthrough：key + 原文值原样保留，无诊断
    let extra = map
        .iter()
        .filter(|(key, _)| !KNOWN_KEYS.contains(&key.as_str()))
        .map(|(key, value)| ConfigExtraField {
            key: key.clone(),
            value: value.clone(),
        })
        .collect();

    (
        WorkspaceConfig {
            schema_ref,
            schema,
            context,
            rules,
            static_analysis,
            projects,
            tests,
            write_protection,
            extra,
        },
        diagnostics,
    )
}

/// 配置文件读取单点（`load` 与 [`load_file_face`] 共用）：文件态四分支——
/// 缺失 `FileMissing` / 读取失败 `ReadFailed` / 语法非法 `JsonInvalid` / 顶层
/// 非对象 `InvalidValue`——一律以 `Err(单条诊断)` 收场；成功臂交出顶层对象。
fn read_document(root: &Path) -> Result<Map<String, Value>, Vec<ConfigDiagnostic>> {
    let path = config_path(root);
    match fs::read_to_string(&path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(vec![ConfigDiagnostic {
            kind: DiagnosticKind::FileMissing,
            path: "$".to_owned(),
            message: "工作区配置文件不存在，呈现全部默认值。".to_owned(),
        }]),
        Err(err) => Err(vec![ConfigDiagnostic {
            kind: DiagnosticKind::ReadFailed,
            path: "$".to_owned(),
            message: format!("工作区配置文件读取失败（{err}），呈现全部默认值。"),
        }]),
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Err(err) => Err(vec![ConfigDiagnostic {
                kind: DiagnosticKind::JsonInvalid,
                path: "$".to_owned(),
                message: format!("工作区配置文件不是合法 JSON（{err}），呈现全部默认值。"),
            }]),
            Ok(Value::Object(map)) => Ok(map),
            Ok(other) => Err(vec![invalid(
                "$",
                format!(
                    "工作区配置顶层必须为对象（原值 {}），呈现全部默认值。",
                    describe_value(&other)
                ),
            )]),
        },
    }
}

/// 配置语义唯一入口：经 `foundation::layout::config_path` 取配置文件路径
/// → 文件态四分支全走默认值报告（缺失 `FileMissing` / 读取失败 `ReadFailed`
/// / 语法非法 `JsonInvalid` / 顶层非对象 `InvalidValue`）→ [`assemble`]
/// 逐字段组装校验。任意输入不失败收场；不校验 root 有效性（命令层职责）。
pub fn load(root: &Path) -> ConfigReport {
    let (config, diagnostics) = match read_document(root) {
        Ok(map) => assemble(&map),
        // 文件态诊断不再过 `assemble`：否则顶层非对象会凭空多出 `schema` /
        // `tests` 的 `defaultApplied`（行为变化）
        Err(diagnostics) => (WorkspaceConfig::default(), diagnostics),
    };
    ConfigReport {
        config,
        diagnostics,
    }
}

/// 对任意 JSON 值跑同一套校验（与 [`load`] 的组装语义同源）：对象走
/// [`assemble`]，其余落 `InvalidValue($)` + 全默认。
pub fn validate(value: &Value) -> ConfigReport {
    match value.as_object() {
        Some(map) => {
            let (config, diagnostics) = assemble(map);
            ConfigReport {
                config,
                diagnostics,
            }
        }
        None => ConfigReport {
            config: WorkspaceConfig::default(),
            diagnostics: vec![invalid(
                "$",
                format!(
                    "工作区配置顶层必须为对象（原值 {}），呈现全部默认值。",
                    describe_value(value)
                ),
            )],
        },
    }
}

/// 盘面 file face 投影（= `to_file_value(assemble(盘上值).config, 盘上值)`）+ 同一次
/// 装配的诊断：文件缺失 / 不可读 / 语法错 / 顶层非对象 → `(空对象, 该条诊断)`；
/// 键冲突（不可达）→ `Err`。
pub fn load_file_face(root: &Path) -> Result<(Value, Vec<ConfigDiagnostic>), String> {
    match read_document(root) {
        Ok(map) => {
            let (config, diagnostics) = assemble(&map);
            let projected = to_file_value(&config, &Value::Object(map))?;
            Ok((projected, diagnostics))
        }
        Err(diagnostics) => Ok((Value::Object(Map::new()), diagnostics)),
    }
}

/// 递归重命名（`dependsOn` 在 `projects[i]` 内，故须穿透全层级）。
fn rename_in_place(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::Object(map) => {
            if let Some(inner) = map.remove(from) {
                map.insert(to.to_owned(), inner);
            }
            for child in map.values_mut() {
                rename_in_place(child, from, to);
            }
        }
        Value::Array(items) => {
            for item in items {
                rename_in_place(item, from, to);
            }
        }
        _ => {}
    }
}

/// 数值整数化：`fract() == 0.0` 且绝对值不超过 `2^53` 出 `i64`，否则保留浮点
/// （否则用户写的 `90` 会变 `90.0`）。
fn integerize(value: &mut Value) {
    match value {
        Value::Number(number) => {
            let Some(float) = number.as_f64() else {
                return;
            };
            if float.fract() == 0.0 && float.abs() <= 9_007_199_254_740_992.0 {
                *value = Value::from(float as i64);
            }
        }
        Value::Object(map) => {
            for child in map.values_mut() {
                integerize(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                integerize(item);
            }
        }
        _ => {}
    }
}

/// `extra: [{key, value}]` 展开回顶层：键冲突显式 `Err`（`Map::insert` 会静默
/// 覆盖，那意味着写保护规则或依赖边凭空消失）；`null` 值条目照插。
fn expand_extra(value: &mut Value) -> Result<(), String> {
    let Value::Object(map) = value else {
        return Ok(());
    };
    let Some(Value::Array(entries)) = map.remove("extra") else {
        return Ok(());
    };
    for entry in entries {
        let Some(object) = entry.as_object() else {
            continue;
        };
        let Some(key) = object.get("key").and_then(Value::as_str) else {
            continue;
        };
        let entry_value = object.get("value").cloned().unwrap_or(Value::Null);
        if map.contains_key(key) {
            return Err(format!("extra 键与已知字段冲突：{key}"));
        }
        map.insert(key.to_owned(), entry_value);
    }
    Ok(())
}

/// 模板裁剪：对象只保留 `template` 出现过的键（值递归）；数组按下标配对
/// （`template[i]` 缺席则整值保留）；其余取规范化侧。只裁顶层会让最小候选写出
/// 整套默认字段，等于变相「写全」——故必须逐层递归。
fn trim(normalized: Value, template: &Value) -> Value {
    match (normalized, template) {
        (Value::Object(map), Value::Object(template_map)) => Value::Object(
            map.into_iter()
                .filter_map(|(key, value)| {
                    template_map
                        .get(&key)
                        .map(|template_value| (key, trim(value, template_value)))
                })
                .collect(),
        ),
        (Value::Array(items), Value::Array(template_items)) => Value::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(index, item)| match template_items.get(index) {
                    Some(template_item) => trim(item, template_item),
                    None => item,
                })
                .collect(),
        ),
        (normalized, _) => normalized,
    }
}

/// 模板驱动的 file face 投影（**落盘与提案输出的唯一投影口**）：结构变换而非手拼
/// 字段名清单——`to_value` → 三处递归重命名 → 数值整数化 → `extra` 展开 →
/// 模板裁剪。顺序固定：整数化先于 `extra` 展开，使 `extra` 的原文值不被二次加工
/// （passthrough 保真优先于规整）。
pub fn to_file_value(config: &WorkspaceConfig, template: &Value) -> Result<Value, String> {
    let mut value = serde_json::to_value(config).map_err(|e| format!("配置序列化失败：{e}"))?;
    rename_in_place(&mut value, "staticAnalysis", "static_analysis");
    rename_in_place(&mut value, "writeProtection", "write_protection");
    rename_in_place(&mut value, "dependsOn", "depends_on");
    rename_in_place(&mut value, "ignorePatterns", "ignore_patterns");
    integerize(&mut value);
    expand_extra(&mut value)?;
    Ok(trim(value, template))
}

/// 写面规划产物（写面内部数据：不出线、不落库）。
#[derive(Debug, Clone)]
pub struct ConfigWrite {
    /// 目标文件绝对路径（`foundation::layout::config_path`）
    pub file: PathBuf,
    /// 已规范化字节（pretty + 尾换行）
    pub content: String,
}

/// 纯函数写面规划（零 IO）：零 `InvalidValue` 门 → file face 投影 → pretty +
/// 尾换行。`defaultApplied` 是正常形态，不拦写回。
pub fn plan_apply_config(root: &Path, candidate: &Value) -> Result<ConfigWrite, String> {
    let report = validate(candidate);
    let violations: Vec<&ConfigDiagnostic> = report
        .diagnostics
        .iter()
        .filter(|diagnostic| matches!(diagnostic.kind, DiagnosticKind::InvalidValue))
        .collect();
    if !violations.is_empty() {
        let mut message = violations
            .iter()
            .map(|diagnostic| format!("{}: {}", diagnostic.path, diagnostic.message))
            .collect::<Vec<String>>()
            .join("\n");
        message.push_str("\n请修正后重新提交完整候选（一次全量，不接受片段）。");
        return Err(message);
    }
    let value = to_file_value(&report.config, candidate)?;
    let json = serde_json::to_string_pretty(&value).map_err(|e| format!("配置序列化失败：{e}"))?;
    Ok(ConfigWrite {
        file: config_path(root),
        content: format!("{json}\n"),
    })
}

#[cfg(test)]
mod lib_test;
