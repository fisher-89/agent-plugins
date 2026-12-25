// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Checks 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/checks/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 汇总结论三值：`error` 优先于 `fail`，`fail` 优先于 `pass`——三值不是等价的枚举成员而是**优先级序**，判定只在一处收敛，消费方 MUST NOT 按计数自行重算结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Conclusion {
    /// 全部通过（含覆盖率达标）
    Pass,
    /// 有失败用例或覆盖未达标
    Fail,
    /// 执行面本身出了问题（框架拉不起来 / 工件不可解析）
    Error,
}

/// 单条用例状态三值：判定只区分「跑过且通过」「跑过且失败」「没跑」三类，跳过不算失败也不算通过——故它不从属于计数字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum TestCaseStatus {
    /// 通过
    Passed,
    /// 失败
    Failed,
    /// 跳过（未执行）
    Skipped,
}

/// 问题类别三值：分类只看「问题出在哪一类面」，不看严重程度——执行错误与测试失败的处置完全不同（一个要修环境、一个要修代码），故 MUST NOT 合并成一类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ProblemType {
    /// 用例失败
    TestFailure,
    /// 覆盖率未达标或采集缺失
    CoverageFailure,
    /// 执行面错误（进程 / 工件层面）
    ExecutionError,
}

/// 单条用例结果：`name` 与 `status` 是身份与判定，其余是可缺省的诊断面（失败三件套只在失败态填充）。诊断面字段名沿上游工件原样驼峰——它们是消费方直接展示的键，MUST NOT 归一成本模块的命名风格。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TestCaseResult {
    /// 用例全名（层级形态，如 `describe > it`）——它是用例的唯一标识，MUST NOT 截断成末段。
    #[serde(rename = "name")]
    pub name: String,
    /// 测试文件路径（相对项目根）；null = 工件未给。
    #[serde(rename = "file")]
    pub file: Option<String>,
    /// 执行耗时（毫秒）；null = 未给（不读作 0——0 是「快到测不出」）。
    #[serde(rename = "duration_ms")]
    pub duration_ms: Option<f64>,
    /// 用例状态
    #[serde(rename = "status")]
    pub status: TestCaseStatus,
    /// 失败用例行号；null = 工件未给。
    #[serde(rename = "line")]
    pub line: Option<f64>,
    /// 错误类型（仅失败态）
    #[serde(rename = "errorType")]
    pub error_type: Option<String>,
    /// 错误消息（仅失败态）——问题清单的人读文案从这里取，故缺省时由归并处补兜底措辞。
    #[serde(rename = "errorMessage")]
    pub error_message: Option<String>,
    /// 堆栈（仅失败态）
    #[serde(rename = "stackTrace")]
    pub stack_trace: Option<String>,
}

/// 一条问题：框架 + 类别 + 已成形的文案。`framework` 是**归因归属**（哪个 suite 出的问题），故覆盖问题也带具体框架、不存在「全局」归因；文案在本层定稿，消费方 MUST NOT 重写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// 出问题的测试框架（即该 suite 的框架标识）
    pub framework: String,
    /// 问题类别（处置分流依据）
    pub r#type: ProblemType,
    /// 人读问题描述（已成形，含必要数值与原值）
    pub message: String,
}

/// 覆盖率实测三维度：每一维都可缺席（框架不支持 / 无数据），缺席**不参与判定**——把 null 读成 0 会让不支持的维度恒判失败，读成 100 会让它静默放行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CoverageMeasured {
    /// 行覆盖百分点；null = 该维度不受支持或无数据。
    pub lines: Option<f64>,
    /// 分支覆盖百分点；null = 同上。
    pub branches: Option<f64>,
    /// 函数覆盖百分点；null = 同上。
    pub functions: Option<f64>,
}

/// 覆盖率阈值三维度（恒有值）：与实测三维度同序同义，判定按维度逐项配对——阈值侧不留 null，未设阈值早在上游配置层吃默认。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CoverageThresholds {
    /// 行覆盖率阈值（百分点）
    pub lines: f64,
    /// 分支覆盖率阈值（百分点）
    pub branches: f64,
    /// 函数覆盖率阈值（百分点）
    pub functions: f64,
}

/// 一个 per-suite 覆盖率分组的判定结果：它的存在只为**解析保真**（上游工具按组产出），汇总层 MUST NOT 再生产这一层——跨 suite 数值加权属被禁面，逐组结论才是判定单位。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct CoverageOverride {
    /// 本组适用的 glob（即该 suite 的根）
    pub glob: String,
    /// 本组阈值
    pub thresholds: CoverageThresholds,
    /// 本组实测
    pub measured: CoverageMeasured,
    /// 本组是否达阈（判定由产出方给出，消费方 MUST NOT 用 measured / thresholds 自行重算）。
    pub pass: bool,
    /// 命中文件数
    pub file_count: u64,
    /// 逐文件达阈数
    pub passed_count: u64,
}

/// 覆盖率结论块（子报告与汇总共用）：`pass` 是**唯一判定位**，数值只用于呈现与归因——下游 MUST NOT 用 measured 与 thresholds 再算一遍通过与否，否则同一事实两个判定点必然分叉。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CoverageBlock {
    /// 是否达阈（null 维度感知跳过：缺席的维度不参与判定）。
    pub pass: bool,
    /// 实测三维度
    pub measured: CoverageMeasured,
    /// 阈值三维度
    pub thresholds: CoverageThresholds,
    /// per-suite 分组的解析保真面；null = 上游工具未产组（不是「零组」）。
    pub overrides: Option<Vec<CoverageOverride>>,
}

/// 突变测量计数十项：分类计数与两组合计并列，全部恒有值（缺面即 0，不区分「没有」与「没数到」——突变面没有 null 语义）。分数的分母口径由计数导出，故计数 MUST NOT 在别处再被改写或归并成新口径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationMeasured {
    /// 被测试杀死的突变体数
    pub killed: u64,
    /// 存活突变体数（测试没发现）
    pub survived: u64,
    /// 超时突变体数（按被杀死计）
    pub timeout: u64,
    /// 未被任何用例覆盖到的突变体数
    pub no_coverage: u64,
    /// 突变体本身编译失败数（不计入分数分母）
    pub compile_error: u64,
    /// 突变体运行期错误数（不计入分数分母；未知分类也落这里，宽进不丢数）
    pub runtime_error: u64,
    /// 被忽略的突变体数（不计入分数分母）
    pub ignored: u64,
    /// 突变体总数
    pub total: u64,
    /// 被检出合计（kill + timeout 口径）
    pub detected: u64,
    /// 未被检出合计（survived + noCoverage 口径）
    pub undetected: u64,
}

/// 一个 per-suite 突变分组的结果（解析保真面，同覆盖率分组）：分组的 score 与 threshold 由产出方给出，汇总层不再按组加权。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationOverride {
    /// 本组适用的 glob（即该 suite 的根）
    pub glob: String,
    /// 本组得分（百分点）
    pub score: f64,
    /// 本组阈值（百分点）
    pub threshold: f64,
    /// 本组是否达阈
    pub pass: bool,
    /// 命中文件数
    pub file_count: u64,
    /// 逐文件达阈数
    pub passed_count: u64,
}

/// 突变结论块：**不落汇总报告**——它的权威面是逐 suite 子报告与对应的执行步载荷，汇总面只做布尔归并。`score` 与 `threshold` 是判定结果的两个分量，`pass` 由它们导出且只由一处计算（分数公式是单点的，MUST NOT 引入百分比平均等新口径）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationBlock {
    /// 是否达阈（由 score 与 threshold 导出）
    pub pass: bool,
    /// 得分（百分点，两位舍入；分母排除 ignored / 编译失败 / 运行期错误，分母为零时按满分）
    pub score: f64,
    /// 阈值（百分点）
    pub threshold: f64,
    /// 计数面（分数与判定的唯一输入）
    pub measured: MutationMeasured,
    /// per-suite 分组保真面；null = 未产组。
    pub overrides: Option<Vec<MutationOverride>>,
}

/// 单文件的覆盖结果：百分点与原始计数并列（一个给判定与呈现、一个给核对）。`lines` 恒有值——行覆盖是最低共识面；其余维度可缺席，缺席即该维度不受支持。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct FileCoverageEntry {
    /// 行覆盖百分点
    pub lines: f64,
    /// 分支覆盖百分点；null = 不受支持。
    pub branches: Option<f64>,
    /// 函数覆盖百分点；null = 不受支持。
    pub functions: Option<f64>,
    /// 可执行行总数；null = 未采集。
    pub total_lines: Option<u64>,
    /// 覆盖行数；null = 未采集。
    pub covered_lines: Option<u64>,
    /// 分支总数；null = 未采集。
    pub total_branches: Option<u64>,
    /// 覆盖分支数；null = 未采集。
    pub covered_branches: Option<u64>,
    /// 函数总数；null = 未采集。
    pub total_functions: Option<u64>,
    /// 覆盖函数数；null = 未采集。
    pub covered_functions: Option<u64>,
}

/// 逐文件覆盖的条目（子报告的保真面）：汇总层不消费它——文件级明细只服务呈现与核对，故它是可缺省块而非必带块。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceFileEntry {
    /// 源文件路径
    pub file: String,
    /// 该文件覆盖计数；缺席 = 未采集。
    pub coverage: Option<FileCoverageEntry>,
}

/// 用例计数四元：判定的输入之一。四计数与明细各自独立（明细可以更少——`error_cases` 只是失败集的呈现面），故对账以本形状为准。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CaseSummary {
    /// 用例总数
    pub total: u64,
    /// 通过数
    pub passed: u64,
    /// 失败数
    pub failed: u64,
    /// 跳过数
    pub skipped: u64,
}

/// 单个 suite 的子报告（报告树里每 plan 一份）：执行面事实 + 覆盖 / 突变的**权威**结论。它是覆盖率与突变数值的唯一权威载体——汇总报告 MUST NOT 携带这两类数值块，故想取数值只能读它。`root` 与 `framework` 共同决定 plan 目录名（两者的组合即 plan 身份）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SubReport {
    /// 测试框架标识（与工作区配置的框架词同串）
    pub framework: String,
    /// suite 锚点（即该 plan 的根；plan 身份的一半）
    pub root: String,
    /// 报告生成时刻（ISO 8601）——复用的新鲜度判据比较它，故格式不可换。
    pub timestamp: String,
    /// 测试命令退出码（零为正常）
    pub exit_code: i32,
    /// 执行耗时（毫秒）
    pub duration_ms: f64,
    /// 用例计数四元
    pub summary: CaseSummary,
    /// 失败 / 超时用例集（问题清单的明细来源，非全量用例集）。
    pub error_cases: Vec<TestCaseResult>,
    /// 涉及的测试文件清单
    pub test_files: Vec<String>,
    /// 逐文件覆盖原始计数（保真面，汇总层不消费）
    pub source_files: Vec<SourceFileEntry>,
    /// 覆盖率结论；缺席 = 采集失败或未采集（**不可测不等于达标**：缺席会被归因为覆盖问题，故调用方 MUST NOT 把缺席当通过）。
    pub coverage: Option<CoverageBlock>,
    /// 突变结论；缺席 = 跳过或不支持（跳过按通过处置）。
    pub mutation: Option<MutationBlock>,
    /// 执行期诊断行（人读）；null = 无。
    pub findings: Option<Vec<String>>,
}

/// 汇总报告里的 plan 路径索引条目：无成败字段——成败在子报告里，索引只回答「报告树里有哪些 plan、各在哪」。`id` 由根与框架导出，故它是索引与子报告的唯一对账键。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanIndexEntry {
    /// plan 目录 id（报告树子目录名；由根与框架导出）
    pub id: String,
    /// 测试框架标识
    pub framework: String,
    /// suite 锚点（与 id 同基准）
    pub root: String,
    /// 工件目录路径（相对 change 目录的 POSIX 串；磁盘写盘路径仍由布局单点推导，本字段只做索引展示）。
    pub path: String,
}

/// 汇总报告（报告树根的那份 JSON）：计数求和 + problems 归并 + plans 索引 + 结论布尔归并。它**只做布尔面**——MUST NOT 携带覆盖率 / 突变的数值块（那是子报告与本模块判定函数的领地），也 MUST NOT 为诊断再存一份明细。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SummaryReport {
    /// 产出本报告的流程相位（固定串，消费方按它认报告类型）。
    pub phase: String,
    /// 产出本报告的命令描述（留痕用，不参与判定）
    pub command: String,
    /// 报告生成时刻（ISO 8601）：复用门与新鲜度判据比较它。
    pub timestamp: String,
    /// 总耗时（整秒；墙钟差取整，负差收敛为 0）
    pub duration_seconds: f64,
    /// 聚合用例总数（子报告求和）
    pub total: u64,
    /// 聚合通过数
    pub passed: u64,
    /// 聚合失败数
    pub failed: u64,
    /// 聚合跳过数
    pub skipped: u64,
    /// 聚合结论（计数 + 逐 suite 覆盖判定布尔 + 执行错误问题的归并结果；重算必须走同一判定函数，MUST NOT 就地另写一套）。
    pub conclusion: Conclusion,
    /// 问题清单（失败用例逐条 + 逐 suite 覆盖归因 + 执行错误；每 suite 至多一条覆盖条目）。
    pub problems: Vec<Problem>,
    /// 尝试过的 plan 索引（与子报告双向一一对应——缺一侧即报告完整性问题）。
    pub plans: Vec<PlanIndexEntry>,
    /// 执行期诊断行（人读）；null = 无。
    pub findings: Option<Vec<String>>,
}

/// 逐文件突变计数：单个文件的八类计数与总数。`mutation.json` 归并块只携汇总，逐文件面只能回到工具原始报告取；文件路径为工具报告原样（Stryker 为 suite 相对、cargo-mutants 为 workspace 相对），路径归一归消费面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileMutationEntry {
    /// 文件路径（工具报告原样）。
    pub file: String,
    /// 该文件计数。
    pub measured: MutationMeasured,
}

/// 覆盖格式三值（V1 支持面封闭集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum CoverageFormat {
    /// istanbul 族（jest / vitest / vite-plus，`coverage-summary.json`）
    Istanbul,
    /// llvm-cov（cargo llvm-cov `--json`）
    LlvmCov,
    /// node-test 文本表格（`--experimental-test-coverage` spec 输出）
    NodeTest,
}

/// 解析 istanbul 族（jest / vitest / vite-plus）`--reporter=json` 的 `results.json` 为用例行。 读侧契约（jest 兼容 JSON 报告器，三家同形；样本见 `tests/fixtures/istanbul/results.json`）： - `testResults[]` 每个元素是一个测试文件：`name` 为绝对路径、`status` 为文件级结论、`assertionResults[]` 为该文件的用例行； - 用例行 `fullName` 是 `ancestorTitles + title` 的空格拼接（与 JUnit 的 `{classname}${test}` 同理，保留层级以便失败归因定位）； - `status` 四值 → 三态：`passed` → Passed、`failed` → Failed、 `pending` / `skipped` / `todo` / `disabled` → Skipped； - `duration` 已是毫秒（不是 JUnit 的秒）； - `failureMessages[]` 每条是一段多行文本：首行 `错误类型: 消息`，全量入 `stack_trace`。 两条不并入用例行的**文件级失败**必须单独暴露，否则「加载即炸」的测试文件 （ts 转译失败 / 顶层抛错，`assertionResults` 为空）只会表现为零用例——这在 runner 的零用例守卫下会变成「工件零用例」的误归因，把「文件跑不起来」说成 「报告器写空」： - 文件 `status == "failed"` 且 `message` 非空 → [`IstanbulResults::file_failures`]； - 文件 `status == "failed"` 但零用例且无 message → 同样记一条（兜底措辞）。 顶层 `numTotalTests` 与逐用例计数对账：[`IstanbulResults::mismatch`] 非空 表示报告自相矛盾（用例行数 ≠ 汇总数），交调用方记 finding。调用方按保守 方向定型为 `execution_error`——计数漂移说明读侧与报告器口径已不一致， 此时「全绿」的计数不可信，宁可判不可测（119 份归档真件与现网报告均一致， 该分支只在格式漂移时触发）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct IstanbulResults {
    /// 用例行（全量，按报告顺序）
    pub cases: Vec<TestCaseResult>,
    /// 文件级失败（加载 / 转译 / 顶层抛错）：`（文件路径, 首行消息）`
    pub file_failures: Vec<serde_json::Value>,
    /// 报告自相矛盾说明（`numTotalTests` ≠ 用例数）；`None` = 对账一致
    pub mismatch: Option<String>,
}

/// 段级报告解析纯层模型：`mutation-seg-<i>.json`（工具原始输出）经宽容解析后 的计数像。`MutationMeasured` / `MutationBlock` 既有字段**零扩展**（schema 双侧对齐不变）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationSegReport {
    /// 执行器标识
    pub tool: MutationTool,
    /// 段计数（outcome 映射表归位后的测量面）
    pub measured: MutationMeasured,
    /// 段耗时毫秒（工具报告未携时 0.0）
    pub duration_ms: f64,
}

/// 突变执行器标识两值（段级解析分支与 evidence 归因用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum MutationTool {
    /// cargo-mutants（rust 档，`--in-diff` 行级精度）
    CargoMutants,
    /// Stryker（js 族 jest / vitest / vite-plus，`mutate` 面 = diff 文件清单）
    Stryker,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 由 suite 根与框架导出 plan 目录 id：分隔符归一为下划线、根为 `.` 时退化为空、再接框架名。它是**唯一实现**——产出侧（写目录）、对账侧（索引与子报告一一对应）、诊断侧三处共用，MUST NOT 各算一份：两处算法分叉会让「报告缺失」变成恒真的误报。
    fn derive_plan_id(root: &str, framework: &str) -> String;

    /// 路径是否命中 glob（判据面，按不命中收敛）：无通配符的模式按**目录前缀**语义（相等或以 `模式/` 起手），带通配符的模式按通配符全匹配；`{}` 交替与 `*` 不跨分隔符、dot 文件可匹配沿同一份方言。展开超限或模式非法一律判不命中——抛错会让一个坏 pattern 连累整批判定。
    fn match_glob(path: &str, pattern: &str) -> bool;

    /// 把带 `{}` 交替的模式展开成无括号变体（嵌套组随之生效；无逗号的组与未闭合花括号按字面保留）。枚举面（列出某 suite 的文件）用它、匹配面则内部调用并**吞掉超限错误**：同一方言两个面，一个要报错一个要收敛。
    fn try_expand_braces(pattern: &str) -> Result<Vec<String>, String>;

    /// 逐文件 / 单块突变得分：与归并块同一公式与分母口径，分母为 0 时回空——逐文件面用空表达「无可判突变体」，MUST NOT 把「一件都没判」显示成满分（归并块仍保留满分承诺）。
    fn mutation_score(measured: MutationMeasured) -> Option<f64>;

    /// Stryker 原始报告 → 逐文件突变计数：读 `files{}` 的逐 mutant status，未知值计运行错误不丢数据；无突变体的文件不出行（零计数行无意义）。无 `files` 对象即结构非法。
    fn parse_stryker_seg_files(raw: &str) -> Result<Vec<FileMutationEntry>, String>;

    /// cargo-mutants `outcomes.json` → 逐文件突变计数：只读真实 `outcomes[]`（既有段解析认的是计数面，给不出逐文件面）；场景为基线 / 失败的条目不是突变体，跳过；无 `outcomes` 数组（中断回读的合成计数面）回空列表而不报错。
    fn parse_cargo_mutants_seg_files(raw: &str) -> Result<Vec<FileMutationEntry>, String>;

    /// 突变块的 score 公式单点：`score = (killed + timeout) / (total - ignored - compileError - runtimeError)`（分母为 0 记 100，两位舍入），`pass = score >= threshold`。调用方 MUST NOT 另立百分比平均等新口径。
    fn build_mutation_block(measured: MutationMeasured, threshold: f64) -> MutationBlock;

    /// 汇总报告组装（CLI `generateSummaryReport` 同语义）：计数求和、problems 归并（含逐 suite 覆盖归因）、plans 路径索引、conclusion 布尔归并；`command` 是命令描述固定串、`started_at` 是链路起点（耗时取墙钟差整秒）。MUST NOT 产 `coverage` / `mutation` 块——覆盖率数值的唯一权威面是逐 suite 子报告。
    fn build_summary_report(sub_reports: &[SubReport], command: &str, started_at: &str) -> SummaryReport;

    /// 覆盖实测块是否达阈：null 维度（缺测）不参与判定。
    fn coverage_meets_thresholds(measured: CoverageMeasured, thresholds: CoverageThresholds) -> bool;

    /// 段计数求和归并（段当子报告）：计数求和后交 `build_mutation_block` 重算 score、阈值取首块；空 slice 返回空（不产块）。MUST NOT 新增归并公式。
    fn merge_mutation_blocks(blocks: &[MutationBlock]) -> Option<MutationBlock>;

    /// 完整性 checklist：三项全过 → 空集（无违例）。① 聚合计数与子报告计数之和恒等；② `plans[]` 与子报告按 planId 双向一一对应；③ 聚合结论与「计数 + 逐 suite 覆盖判定 + execution_error 问题面」的重算结果恒等（与门禁同一个 `determine_conclusion`，MUST NOT 就地另写一套）。
    fn check_integrity(summary: SummaryReport, sub_reports: &[SubReport]) -> Vec<String>;

    /// 诊断树确定性分支：按 4a → 4b → 4c → 4e 顺序产出 findings；全绿时产单条正向 finding（零误报）。
    fn diagnose_findings(summary: SummaryReport) -> Vec<String>;

    /// 复用门判定：① 结论为 `Pass`（失败 / Error 结论不缓存）② 时间戳可解析 ③ 时间戳不早于最新输入 mtime（无输入可比较视为新鲜）——三条件全过才复用上次 summary（零 spawn 零重跑）。
    fn is_reusable(summary: SummaryReport, newest_input_mtime_ms: Option<i64>) -> bool;

    /// 按覆盖格式路由到子解析器，产出逐文件覆盖原始计数条目：istanbul 走 `parse_istanbul_summary`、llvm-cov 走 `parse_llvm_cov`、node-test 无逐文件计数恒空集。路由层不吞错不换语义——结构残缺样本的 `Err` 原样上抛。
    fn parse_coverage(format: CoverageFormat, text: &str) -> Result<Vec<SourceFileEntry>, String>;

    /// 按覆盖格式提取全局实测块（子报告 coverage 块的 measured 半边）：istanbul 取三维度 pct，llvm-cov 取 totals 三维度 percent（缺维度为空），node-test 自文本表格汇总行提取。提取不出（结构残缺 / 无汇总行）→ 空（覆盖采集失败语义，判定按 null 感知跳过）。
    fn parse_coverage_measured(format: CoverageFormat, text: &str) -> Option<CoverageMeasured>;

    /// 解析 istanbul 族结果报告：语法 / 必需键错误 → `Err`；语义面见 `IstanbulResults`。
    fn parse_istanbul_results(text: &str) -> Result<IstanbulResults, String>;

    /// 解析 cargo-nextest `profile.<name>.junit` 产出的 JUnit XML 为用例行。
    fn parse_junit(text: &str) -> Result<Vec<TestCaseResult>, String>;

    /// 解析 node-test `--test-reporter=spec` 文本输出为用例行。
    fn parse_spec_report(text: &str) -> Result<Vec<TestCaseResult>, String>;
}

impl Ops for () {
    fn derive_plan_id(root: &str, framework: &str) -> String {
        super::derive_plan_id(root, framework)
    }

    fn match_glob(path: &str, pattern: &str) -> bool {
        super::globmatch::match_glob(path, pattern)
    }

    fn try_expand_braces(pattern: &str) -> Result<Vec<String>, String> {
        super::globmatch::try_expand_braces(pattern)
    }

    fn mutation_score(measured: MutationMeasured) -> Option<f64> {
        super::aggregate::mutation_score(measured)
    }

    fn parse_stryker_seg_files(raw: &str) -> Result<Vec<FileMutationEntry>, String> {
        super::parse_stryker_seg_files(raw)
    }

    fn parse_cargo_mutants_seg_files(raw: &str) -> Result<Vec<FileMutationEntry>, String> {
        super::parse_cargo_mutants_seg_files(raw)
    }

    fn build_mutation_block(measured: MutationMeasured, threshold: f64) -> MutationBlock {
        super::aggregate::build_mutation_block(measured, threshold)
    }

    fn build_summary_report(sub_reports: &[SubReport], command: &str, started_at: &str) -> SummaryReport {
        super::aggregate::build_summary_report(sub_reports, command, started_at)
    }

    fn coverage_meets_thresholds(measured: CoverageMeasured, thresholds: CoverageThresholds) -> bool {
        super::aggregate::coverage_meets_thresholds(measured, thresholds)
    }

    fn merge_mutation_blocks(blocks: &[MutationBlock]) -> Option<MutationBlock> {
        super::aggregate::merge_mutation_blocks(blocks)
    }

    fn check_integrity(summary: SummaryReport, sub_reports: &[SubReport]) -> Vec<String> {
        super::diagnose::check_integrity(summary, sub_reports)
    }

    fn diagnose_findings(summary: SummaryReport) -> Vec<String> {
        super::diagnose::diagnose_findings(summary)
    }

    fn is_reusable(summary: SummaryReport, newest_input_mtime_ms: Option<i64>) -> bool {
        super::reuse::is_reusable(summary, newest_input_mtime_ms)
    }

    fn parse_coverage(format: CoverageFormat, text: &str) -> Result<Vec<SourceFileEntry>, String> {
        super::parser::parse_coverage(format, text)
    }

    fn parse_coverage_measured(format: CoverageFormat, text: &str) -> Option<CoverageMeasured> {
        super::parser::parse_coverage_measured(format, text)
    }

    fn parse_istanbul_results(text: &str) -> Result<IstanbulResults, String> {
        super::parser::parse_istanbul_results(text)
    }

    fn parse_junit(text: &str) -> Result<Vec<TestCaseResult>, String> {
        super::parser::parse_junit(text)
    }

    fn parse_spec_report(text: &str) -> Result<Vec<TestCaseResult>, String> {
        super::parser::parse_spec_report(text)
    }
}
