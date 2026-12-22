// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// 静态检查门禁的执行体：零字段、无状态，按工作区配置的静态分析命令起一次子进程，把交错输出原样作为诊断交回，结论只取退出码为零。无配置 / 空命令即直过且不起进程——这是正常路径，调用方 MUST NOT 为它另设分支。超时 / 取消 / 瞬态耗尽记在执行面归因里而非错误，`Err` 只表示进程拉不起这类基础设施失败。`archi` 报告槽位归架构门禁，本执行体拒收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessStaticCheck;

/// 测试与覆盖率门禁的执行体：零字段、无状态，按工作区配置逐 suite 探测并执行、解析结果工件、落分报告与汇总。带复用门——上次结论为通过且输入未变即零执行复用；失败与错误结果一律不缓存，下一轮必须重跑。任一 suite 出现执行面归因即整体按归因收口、不写半套报告（半套报告会被复用门当权威长期复用），`Error` 结论的成因面因此收窄为结果工件解析失败 / harness 崩 / 框架探测失败。`archi` 槽位同样拒收。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessTestExecution;

/// 突变门禁的执行体：零字段、无状态，按 suite 桶分派突变工具（cargo-mutants / Stryker），段化执行并把段报告与归并块落进报告树。突变面为空或无可执行器即跳过——结论为通过、不起进程、突变位留空，跳过不是失败。工具不可达 / 配置不支持 / 写盘失败以错误停给用户；段中断按执行错误即时反馈；用户取消以执行面归因正常返回，MUST NOT 表达成错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessMutation;

/// 用例计数四项：总数与通过 / 失败 / 跳过。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CaseCountsView {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
}

/// suite 覆盖率判定：三维实测（缺省维度为空）+ 三维阈值 + 达阈布尔。实测已按 suite 根收窄。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanCoverageView {
    /// 是否达阈。
    pub pass: bool,
    /// 行覆盖百分点。
    pub lines: Option<f64>,
    /// 分支覆盖百分点（不受支持为空）。
    pub branches: Option<f64>,
    /// 函数覆盖百分点（不受支持为空）。
    pub functions: Option<f64>,
    /// 行覆盖阈值。
    pub threshold_lines: f64,
    /// 分支覆盖阈值。
    pub threshold_branches: f64,
    /// 函数覆盖阈值。
    pub threshold_functions: f64,
}

/// 突变计数八项：分类计数与总数（与归并块逐项同口径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationCountsView {
    pub killed: u64,
    pub survived: u64,
    pub timeout: u64,
    pub no_coverage: u64,
    pub compile_error: u64,
    pub runtime_error: u64,
    pub ignored: u64,
    pub total: u64,
}

/// suite 突变判定：得分、阈值、达阈与计数。得分是展示口径，门禁判据恒为逐 suite 布尔。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanMutationView {
    /// 是否达阈。
    pub pass: bool,
    /// 突变得分（百分点）。
    pub score: f64,
    /// 该 suite 阈值。
    pub threshold: f64,
    /// 计数面。
    pub counts: MutationCountsView,
}

/// 单文件覆盖：三维百分点（缺省维度为空）+ 三维原始计数（工具未携时空）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileCoverageView {
    pub lines: Option<f64>,
    pub branches: Option<f64>,
    pub functions: Option<f64>,
    pub total_lines: Option<u64>,
    pub covered_lines: Option<u64>,
    pub total_branches: Option<u64>,
    pub covered_branches: Option<u64>,
    pub total_functions: Option<u64>,
    pub covered_functions: Option<u64>,
}

/// 单文件测试结果：覆盖与突变两侧都可能缺席（文件集合是两侧并集）；突变得分为空表示无可判突变体或该文件不在突变报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileTestReport {
    /// 工作区相对 POSIX 路径（归一不中时保留报告原样）。
    pub file: String,
    /// 覆盖计数。
    pub coverage: Option<FileCoverageView>,
    /// 突变得分（百分点）。
    pub mutation_score: Option<f64>,
    /// 突变计数。
    pub mutation_counts: Option<MutationCountsView>,
    /// 本 change 编辑集是否含该文件；空 = 无法判定（如归档 change 读不到基础提交），此时不按未变更过滤。
    pub changed: Option<bool>,
    /// 归属模块 FQN（架构模型最长前缀归属）；无主 / 模型不可读为空——文件按此分组。
    pub module: Option<String>,
}

/// 单 suite 报告视图：身份、用例计数、覆盖与突变判定、逐文件行；单个 suite 的子报告损坏只让本 suite 带错误，不阻断其余。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTestReport {
    /// plan 目录 id。
    pub id: String,
    /// 测试框架线词。
    pub framework: String,
    /// suite 锚点（相对工作区根）。
    pub root: String,
    /// 子报告生成时刻（ISO）。
    pub timestamp: Option<String>,
    /// 本 suite 用例计数。
    pub tests: CaseCountsView,
    /// 覆盖率判定（未采集为空）。
    pub coverage: Option<PlanCoverageView>,
    /// 突变判定（未跑突变 / 无可突变文件为空）。
    pub mutation: Option<PlanMutationView>,
    /// 突变报告文件更新时间（ISO）。
    pub mutation_updated_at: Option<String>,
    /// 逐文件行（覆盖 ∪ 突变，按路径排序）。
    pub files: Vec<FileTestReport>,
    /// 本 suite 读取失败原因。
    pub error: Option<String>,
}

/// 变更最近一次 test-execution 的测试报告视图：生成的聚合结论、用例计数与逐 suite 明细。只读报告树的当前快照，不聚合跨轮次历史；无报告即整体缺席（缺席是正常空态，不是错误）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeTestReport {
    /// 汇总报告生成时刻（ISO）；报告缺失时空。
    pub generated_at: Option<String>,
    /// 聚合结论线格式词（pass / fail / error）；无报告时空。
    pub conclusion: Option<String>,
    /// 本次执行总墙钟秒数。
    pub duration_seconds: Option<f64>,
    /// 聚合用例计数。
    pub tests: CaseCountsView,
    /// 逐 suite 明细（汇总索引序）。
    pub plans: Vec<PlanTestReport>,
}

impl ProcessStaticCheck {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

impl ProcessTestExecution {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

impl ProcessMutation {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: fn() -> super::ProcessStaticCheck = super::ProcessStaticCheck::new;
const _: fn() -> super::ProcessTestExecution = super::ProcessTestExecution::new;
const _: fn() -> super::ProcessMutation = super::ProcessMutation::new;
