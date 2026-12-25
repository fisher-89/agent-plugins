// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Config 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/config/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 测试框架八值（wire 串逐变体显式对位；`vite-plus` / `node-test` 带连字符，故容器级 `rename_all` 表达不了，产物按逐项 rename 落地）。变体序冻结——它同时是框架全集的声明序，知识派生段按此序展开，重排即派生文本错位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum TestFramework {
    /// Jest（js 族）
    #[serde(rename = "jest")]
    Jest,
    /// Vitest（js 族）
    #[serde(rename = "vitest")]
    Vitest,
    /// vite-plus（js 族；本仓前端测试用它）
    #[serde(rename = "vite-plus")]
    VitePlus,
    /// bun 自带测试器
    #[serde(rename = "bun")]
    Bun,
    /// cargo test（rust 族）
    #[serde(rename = "rust")]
    Rust,
    /// node:test（node 内置）
    #[serde(rename = "node-test")]
    NodeTest,
    /// go test
    #[serde(rename = "go")]
    Go,
    /// pytest（python 族）
    #[serde(rename = "pytest")]
    Pytest,
}

/// 覆盖率三阈值（百分点 0–100，恒有值）：文件显式设值原样保留，未设 / 非法一律吃默认（70 / 60 / 65）。消费方拿到的永远是可用数值，故 MUST NOT 再为「未设」留分支——「这个数是默认值还是用户设的」只由诊断承载。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CoverageThresholds {
    /// 行覆盖率阈值（默认 70）
    pub lines: f64,
    /// 分支覆盖率阈值（默认 60）
    pub branches: f64,
    /// 函数覆盖率阈值（默认 65）
    pub functions: f64,
}

/// 变异测试配置（`score` 恒有值，另两项无默认）：三档的区别是**缺省语义不同**——阈值缺省吃 60，执行目录缺省即「不注入」、排除面缺省时执行侧仍注入内置项，故后者是可空而非带默认值。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationConfig {
    /// 突变执行目录（相对该 suite 的 `root`）；null = 未设，由执行侧自行推算并夹回 workspace 根。
    pub cwd: Option<String>,
    /// 变异测试得分阈值（百分点，默认 60）
    pub score: f64,
    /// 突变工具 sandbox 的复制排除 glob（相对突变执行目录，原样追加、不 trim 不去重）；执行侧恒注入内置排除项 `openspec` / `.dev-team`，本字段值追加其后；null = 无 workspace 定制项（仅内置项）。
    pub ignore_patterns: Option<Vec<String>>,
}

/// 一个测试 suite（一套框架在一处根上的执行配置）。元素身份只由 `root` 与 `framework` 决定：这两项违例即整条剔除而非吃默认——没有锚点或没有框架的 suite 无法执行，留着只会让执行侧凭空猜。其余字段违例都吃默认并留诊断。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TestSuite {
    /// suite 锚点（相对项目根的非空路径，MUST NOT 含通配符）；同一 suite 的 cwd / glob 都以它为基准，报告目录名也从它派生。
    pub root: String,
    /// 执行该 suite 的测试框架（决定命令形态与结果工件格式）。
    pub framework: TestFramework,
    /// suite 执行目录（相对 `root`，默认 `.`）
    pub cwd: String,
    /// 框架配置文件（相对 `root`）；null = 用框架自身的默认发现。
    pub config: Option<String>,
    /// 用例筛选 glob（相对 `root`）；null = 走框架默认。
    pub includes: Option<Vec<String>>,
    /// 用例 / 文件排除 glob（相对 `root`）；null = 不排除。它同时是「文件是否属于本 suite」的判据来源。
    pub excludes: Option<Vec<String>>,
    /// 本 suite 的覆盖率阈值（恒有值）。
    pub coverage: CoverageThresholds,
    /// 本 suite 的变异测试配置。
    pub mutation: MutationConfig,
}

/// 按工作流阶段分组的自定义规则（人读文本，原样交给阶段提示词，本模块不解释内容）。两阶段各自可缺省：未设即该阶段无自定义规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RulesConfig {
    /// 提案阶段的自定义规则；null = 未设。
    pub proposal: Option<Vec<String>>,
    /// 任务阶段的自定义规则；null = 未设。
    pub tasks: Option<Vec<String>>,
}

/// 写入保护面（拒绝写入的路径规则集）。外层在场而规则集缺省（null）与规则集为空列表是两种读数：前者是「配了保护面但没给规则」，后者是「显式无规则」——消费方 MUST NOT 把两者当同一件事处理。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteProtection {
    /// 受保护目标规则集；null = 未设（不产生保护面）。
    pub files: Option<Vec<WriteProtectionFile>>,
}

/// 一条写入保护规则。glob 违例（空串 / 非字符串）即整条剔除并留诊断；`reason` 只判类型、不影响去留。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteProtectionFile {
    /// 受保护路径 glob；null 的规则原样保留（不剔除），由消费侧决定「无 glob 的规则」如何处置。
    pub glob: Option<String>,
    /// 自定义拒绝原因文案；null = 由消费侧取默认文案。
    pub reason: Option<String>,
}

/// 一个项目锚点（依赖引导与拓扑序安装的寻址单位）。元素身份只由 `root` 决定：它非法即整条剔除——该路径会成为安装命令的进程 cwd，逃出执行根即逃出沙箱。其余三项只判类型、不参与去留，且内容零校验（脏数据免疫责任在消费侧）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    /// 项目目录（相对执行根：非空、非绝对、无 `..` 段 / 盘符 / 通配符）。
    pub root: String,
    /// 编码语言标注（开放字符串：零白名单、零归一、不与测试框架交叉校验）；null = 未标注。
    pub language: Option<String>,
    /// 依赖的项目根列表（值宜为另一个项目的 `root`，但零引用校验：悬空 / 自引用 / 成环 / 重复一律原样保留）；null = 无依赖声明。
    pub depends_on: Option<Vec<String>>,
    /// 依赖引导安装命令覆盖（非空字符串；配了它即替代该项目的 lockfile 扫描）；null = 走默认发现。
    pub install: Option<String>,
}

/// 顶层未知字段的 passthrough 载体：写入方 MUST 原样回写，读取方 MUST NOT 把它当已知字段解释。它是「配置文件的键集比本模块认识的宽」的唯一出口——没有它，用户的未知字段会在下一次写回时静默消失。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigExtraField {
    /// 未知字段名（原样，不改大小写）。
    pub key: String,
    /// 该字段的原文值：任意 JSON，嵌套形态无损保留，出线为不透明值（绑定侧 `unknown`）——本模块不解释、不加工、不校验。
    pub value: serde_json::Value,
}

/// 诊断五类：前端状态面按它分流（空态 / inline 错误 / 警示条目），故它是**呈现分流的唯一依据**，消费方 MUST NOT 另按 `path` 或文案特征猜类别。四档语义按「问题出在哪一层」切分，不是按严重程度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticKind {
    /// 配置文件不存在：多数工作区的常态，空态来源，不是错误。
    FileMissing,
    /// 文件在但读不出来（权限 / IO）：inline 错误来源。
    ReadFailed,
    /// 文件不是合法 JSON：inline 错误来源。
    JsonInvalid,
    /// 字段违例、已按规则处置（吃默认或整条剔除）：警示条目，也是写回被拒的唯一理由集。
    InvalidValue,
    /// 字段未设、吃了默认值：正常形态，不阻断写回。
    DefaultApplied,
}

/// 一条诊断：类别 + 可对位的点路径 + 已成形的人读文案。本模块把「违例原值 → 该走哪一档」的判断与文案拼装一次做完，消费方 MUST NOT 重新解释原值或另写一份措辞。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDiagnostic {
    /// 诊断类别（呈现分流的唯一依据）。
    pub kind: DiagnosticKind,
    /// 违例或吃默认字段的点路径：文件级为 `$`，suite 内形如 `tests[0].coverage.lines`——它可对位配置字段，前端据此定位呈现位置。
    pub path: String,
    /// 中文人读文案（含违例原值与所落默认值），前端直接呈现，MUST NOT 二次套模板。
    pub message: String,
}

/// 配置报告信封（core 域类型，命令线面另有平移 DTO）：`config` 永远合法， `diagnostics` 与 config 同一次组装产出、`path` 可对位 config 字段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigReport {
    /// 永远合法的完整配置
    pub config: WorkspaceConfig,
    /// 逐条诊断（文件态 / 违例 / 吃默认）
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// 写面规划产物（写面内部数据：不出线、不落库）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigWrite {
    /// 目标文件绝对路径（`foundation::layout::config_path`）
    pub file: String,
    /// 已规范化字节（pretty + 尾换行）
    pub content: String,
}

/// 永远合法的完整工作区配置：合法字段原样保留、违例字段吃默认、未知字段 进 `extra`。只序列化方向（组装层 `assemble` 从原文 `Value` 逐字段判定 处置，本类型从不反序列化）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConfig {
    /// 模式标识，固定为 `spec-driven`（未设 / 非法吃默认）
    pub schema: String,
    /// 项目上下文描述（未设为 `None`）
    pub context: Option<String>,
    /// 自定义规则配置（未设为 `None`）
    pub rules: Option<RulesConfig>,
    /// 静态分析工具配置（未设为 `None`）
    pub static_analysis: Option<String>,
    /// 依赖引导项目锚点列表（元素携可选 `language` / `depends_on` / `install`； 保序；未设 / 显式 null → 空列表且无诊断）
    pub projects: Vec<ProjectConfig>,
    /// 测试 suite 配置列表（保序；违例 suite 剔除）
    pub tests: Vec<TestSuite>,
    /// 写入保护配置（未设为 `None`）
    pub write_protection: Option<WriteProtection>,
    /// 顶层未知字段 passthrough（key + 原文值）
    pub extra: Vec<ConfigExtraField>,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {}

impl Ops for () {}
