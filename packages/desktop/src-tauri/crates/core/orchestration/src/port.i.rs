// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Port 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs 写 `#[path = "port.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// ToolStep 契约（进程内缝）：相位机四步由编排侧 [`crate::steps::LocalToolSteps`] 直调写面，static-check 委托注入的 [`StaticCheckRunner`]。 archi-check 门禁产出（`passed` 由 runner 侧从报告派生，判据是三合取：`errors` 空 ∧ `model.structuralErrors` 空 ∧ 零 `error` 档接口判据——`warnings` / `suppressed` / `warn` 档判据一律不影响通过判定）。**零 Serialize 不进 IPC**：只在进程内 walker 反馈边与步 detail 消费，全量明细留报告文件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ArchiCheckOutcome {
    /// 门禁结论（`errors` 空 ∧ 结构错空 ∧ 零 `error` 档接口判据）
    pub passed: bool,
    /// 诊断文本（runner 侧装配并**有界**：通过态为人读摘要、失败态为违例明细 + 按命中类别取舍的两类处置提示；整体不超过 `MAX_REPORT_CHARS` 量级）
    pub diagnostics: String,
    /// 执行面归因（生产路径恒 `None`——本 runner 零进程；字段保留以与既有三 outcome 同形，取消时落 `Some(RunFault::Stopped)`）
    pub fault: Option<RunFault>,
    /// 报告目录（`reports/archi`，经 layout 槽位单点派生）
    pub report_dir: String,
    /// 报告文件路径（`None` = 落盘失败——审计面降级不阻断结论）
    pub report_ref: Option<String>,
}

/// archi-check 门禁缝（infra 实现，`crates/infra/archi`；检查域家族第四成员， 与 [`MutationRunner`] 同式——**本 runner 零进程**，判定全部复用 `archi` 的 漂移判定纯函数）。产出契约同 `ToolStepOutput` 封闭集 （`ToolStepOutput::ArchiCheck`）。**三参显式化**：`root` = exec root （worktree / 主仓根——模型与源码同根）、`name` = change 磁盘名（报告目录 `change_reports(root, name, ReportSlot::Archi)` 派生）、末位取消信号。报告槽位不设 形参（恒 `ReportSlot::Archi`，runner 内部取用）——三处挂载点同树落 `reports/archi`， 靠报告体自述区分。**没有模式形参**：判定恒全仓、零 vcs 取数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiCheckRunner;

/// git 步执行缝（walker 第三执行缝）：归档相位的 git 步（commit / rebase / merge / finalize）与前置探测（current_branch / branch_merged）经本缝直调； port 定义落消费者（core/orchestration），实现驻 `crates/infra/vcs` （进程 spawn 不进 core）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveVcsPort;

/// 契约生成步产出载荷（`ToolStepOutput::ApiGenerate`）：**零产出是成功**（四类 跳过形态都记空 `written` / `unchanged`），内容失败只在 `diagnostics` 非空时表达 （走定向反馈边），执行面归因在 `fault`。 **零 `Serialize`、不出线**：不进 `RunUpdate` / `RunNodeRecord`、不改 `src/types/generated/bindings.ts`（与 [`RunFault`] 同口径）。节点 `detail` 只放 计数摘要（完整路径清单对读图的人是噪声，回查归 `git status` 与生成物检查）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGenerateOutcome {
    /// 本轮实际写入的生成物（repo 相对 POSIX 串）
    pub written: Vec<String>,
    /// 字节相同、未重写的目标（幂等面）
    pub unchanged: Vec<String>,
    /// 渲染 / 写盘失败诊断行（非空即走反馈边；零产出时为空）
    pub diagnostics: Vec<String>,
    /// 执行面归因（`None` = 结论本身有效）
    pub fault: Option<RunFault>,
}

/// 契约生成缝（infra 实现，`crates/infra/archi`）：**独立** trait，MUST NOT 并进 [`ArchiCheckRunner`]——一个 runner 一件事（那是只读判定，这是写盘动作）。 实现 MUST 委托既有单点（渲染 `archi::api::workspace_render` + 写盘 `api_artifacts::write_artifacts`），MUST NOT 重实现渲染 / 比对 / 写盘、MUST NOT 出现第二份 `fs::write` 生成物。形参不收 `name`（生成物零报告槽位），但收 `cancel`：`fault = Stopped` 只能由本 runner 产生（walker 无法凭空造它）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGenerateRunner;

/// ask 编排状态面（实现驻壳层 sink）：`ask_started` 广播「本条 ask 已开始」 （携完整载荷——`question` / `options` / `tool_call_id` / `session_id`）， `ask_resolved` 表达「本条 ask 结束」（停等态清理单点触发）。 与 [`RunEventSink`] 分立：前者是 `RunUpdate` 六变体的通用出口，本 trait 是 ask 语义的收窄面（两方法），非 change 来源可由空实现满足。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskPort;

/// git diff 变更文件上下文缝（infra 实现；W5——git diff 是进程 spawn，落 infra）。产出为拼接好的上下文文本（porcelain 清单 + diff HEAD 补丁）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DiffContextPort;

/// `ls-files -s` 解析像（stage 0 = 正常条目；1/2/3 = unmerged 三方）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    /// 文件模式（如 `100644`）
    pub mode: String,
    /// blob sha
    pub hash: String,
    /// stage 号（unmerged 三方为 1/2/3）
    pub stage: i64,
    /// 路径
    pub path: String,
}

/// 突变归并计数载荷（`MutationMeasured` 计数面的 port 流量像——载荷类型自持， core/orchestration 零 checks 依赖）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationCounts {
    pub killed: u64,
    pub survived: u64,
    pub timeout: u64,
    pub compile_error: u64,
    pub runtime_error: u64,
    pub ignored: u64,
    pub total: u64,
}

/// mutation-test spawn 缝（checks 边界 infra 实现；检查域家族第三成员，W4 红线 与 [`TestExecutionRunner`] 同型——spawn 不进 core）。产出契约同 `ToolStepOutput` 封闭集（`ToolStepOutput::MutationTest`）。**四参显式化**（E3）：`root` = exec root（worktree）、`name` = change 磁盘名（报告目录 `change_test_reports(root, name)` 派生）、`files` = 突变面清单入参、`patch` = `--in-diff` 补丁入参—— 两者同经 vcs 缝（[`ArchiveVcsPort::change_edit_set`] / [`change_edit_patch`]） 取数后由 `steps.rs` 注入，checks-runtime 依赖面零 vcs（清单 / 补丁唯一入口在 vcs 边界）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationRunner;

/// 突变跳过因两值（`Option` 缺省 = 已执行；线格式 snake_case 词）： `EmptyDiff` = 突变面为空（diff 空跳过）、`NoExecutor` = 全部 suite 无突变 执行器（框架设计上无执行器，与「工具没装」语义不同）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum MutationSkipReason {
    /// 突变面为空（编辑集无可突变文件落入任何 suite 桶）
    EmptyDiff,
    /// 全部 suite 无突变执行器（node-test 等）
    NoExecutor,
}

/// mutation-test 门禁结论三值（`TestExecutionConclusion` 同型；线格式小写词）： `Pass` = 逐 suite 全达标（含跳过面——null 观察期不判 fail）、`Fail` = 全部段 跑完但有 suite 未达标、`Error` = 段中断（段执行 error / harness 崩 / 超时）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum MutationTestConclusion {
    /// 逐 suite 全部达标 / 跳过面收口
    Pass,
    /// 全部段跑完但有 suite 未达标
    Fail,
    /// 段中断（错误摘要随 `feedback_text` 即时反馈，不等汇总）
    Error,
}

/// mutation-test 门禁产出载荷（**零 Serialize 不进 IPC**：只在进程内 walker 反馈边②与机械 checklist 消费，MUST NOT 经 bindings / `RunUpdate` 出线—— 全量明细留报告文件）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationTestOutcome {
    /// 聚合结论
    pub conclusion: MutationTestConclusion,
    /// 跳过因（`None` = 已执行）
    pub skip: Option<MutationSkipReason>,
    /// 归并块口径得分（skip 时 0.0 占位）
    pub score: f64,
    /// 归并块口径阈值（首块阈值；skip 时 0.0 占位）
    pub threshold: f64,
    /// 归并计数
    pub counts: MutationCounts,
    /// 段级 + 归并报告路径清单（POSIX）
    pub report_paths: Vec<String>,
    /// 反馈文本（反馈边②报告指引式：结论摘要 + 报告路径清单；pass 恒空串； MUST NOT 内联存活突变体清单——明细由 executor 自行读报告）
    pub feedback_text: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `conclusion` 不参与门禁分派—— walker 先查 `fault`。mutation 面只产 `Stopped`：段超时仍走 `Interrupted` + `conclusion = Error`，有意不进 fault）
    pub fault: Option<RunFault>,
    /// 输出记录引用（`ExecOutput::Recorded { exec_id }`；跳过面 / 记录面降级 为空串 = 未记录——与 `TestExecutionOutcome.exec_id` 同口径，报告文件仍为 全量权威）
    pub exec_id: String,
}

/// 输出引用上抛回调：脚本步在 `exec_id` 铸造（且 live 记录文件已创建）后立即触发 一次，使运行中的节点即可携 `output_ref` 进入 stdout 面板。 `Clone` 派生 + 手写 `Debug` / `PartialEq` / `Eq`（`Arc<dyn Fn>` 不实现后两者）： `Eq` 语义为**身份比较**（同一底层闭包才相等，沿 [`CancelFlag`] 的「同一底层对象 才相等」先例），故 [`ToolStepRequest`] 的 `derive(PartialEq, Eq)` 保持不变。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OutputRefSink;

/// rebase 结果：冲突语义 = 冲突态保留、不 abort——收口归调用方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RebaseOutcome {
    /// 重放完成（分支已立于 onto 之上——等待主仓 ff-only 快进）。
    Rebased,
    /// 冲突（unmerged 清单非空；`-z` 归一路径；冲突态保留在 worktree）。
    Conflicted,
}

/// run 状态流出口：命令层桥接到 Channel 与 broadcast（walker 只认本缝）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunEventSink;

/// 执行面归因（检查结论**之外**的原因；`None` 侧 = 结论本身有效）。 `Stopped` = 用户停止（cancel 置位 → 进程树击杀 → `Terminal::stopped`）； `Environment(String)` = 环境错误摘要（瞬态锁耗尽 / 超时——相位重试必然再失败， MUST NOT 注回 executor、MUST NOT 升格相位 fail）。 **零 `Serialize`——不出线**：不进 `RunUpdate` / `RunNodeRecord` 载荷、不改 `src/types/generated/bindings.ts`（三 outcome 均只在进程内 walker 消费）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RunFault {
    /// 用户停止（节点 `stopped`、run `stopped`）
    Stopped,
    /// 环境错误摘要（节点 `failed`、run `failed`；不注回 executor）
    Environment,
}

/// run 运行史落库缝（unify-run-state-persistence）：walker 侧两写（起点第 一写 running 行 / 终态出口第二写终态 + 步整包）的唯一通道。sync 签名零 tokio（walker 调用点均在 async 语境但写面同步——store 同步调用惯例）； `Err` 串语义与既有 port 同型（`Display` 记因）。实现驻 `crate::run_history::StoreRunHistory`（组合根装配，core 零 infra 依赖）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunHistoryPort;

/// static-check 门禁产出（passed=false 走定向反馈边）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StaticCheckOutcome {
    pub passed: bool,
    pub diagnostics: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `passed` 不参与门禁分派—— walker 先查 `fault`）
    pub fault: Option<RunFault>,
    /// 全量输出引用（`ExecOutput::Recorded { exec_id }`；默认 recorded → 恒回填 `Some(exec_id)`，落盘失败降级 `None`——不阻断检查主流程；反馈边仍只消费 `diagnostics`，全量经本引用回查）
    pub output_ref: Option<String>,
    /// 报告目录（按槽位经 layout 单点派生，pass / fail / 无配置直过三分支均携 ——baseline Terminal 文案供给面，与 `TestExecutionOutcome.report_dir` 对称）
    pub report_dir: String,
}

/// static-check spawn 缝（infra 实现；W4——static-check 非 agent 会话，独立 port 不并入 [`WorkerAgentPort`]）。产出契约与 [`ToolStepPort`] 同封闭集 （`ToolStepOutput::StaticCheck`）。**磁盘面 port 收 name**（报告目录 `change_reports(root, name, slot)` 为 name 化磁盘面、按槽位派生，infra 侧零 store 依赖）；id → 记录 → name 的解析在 `steps.rs` 消费点（与 [`TestExecutionRunner`] 同式）。`slot` 报告槽位：test 缺省 / baseline 基线 检查——报告锚点与 exec-outputs 记录同锚派生，执行语义零分叉。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StaticCheckRunner;

/// `status --porcelain -z` 解析像（XY = index / worktree 状态码；untracked 为 "?","?"；rename 条目记新路径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StatusEntry {
    /// index 侧状态码
    pub x: String,
    /// worktree 侧状态码（' ' = 工作区对 index 干净）
    pub y: String,
    /// 路径（rename / copy 条目记新路径）
    pub path: String,
}

/// test-execution 门禁结论三值（checks 域聚合 `Conclusion` 的 port 映射像； 线格式小写词，`WorkerRole` 先例同型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum TestExecutionConclusion {
    /// 全部 suite 通过且覆盖达阈
    Pass,
    /// 存在测试失败 / 覆盖或突变未达阈
    Fail,
    /// 存在执行错误（命令非零退出且结果不可解析 / 超时等）
    Error,
}

/// test-execution 门禁产出载荷
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct TestExecutionOutcome {
    /// 聚合结论
    pub conclusion: TestExecutionConclusion,
    /// 用例总数
    pub total: u64,
    /// 通过数
    pub passed: u64,
    /// 失败数
    pub failed: u64,
    /// 跳过数
    pub skipped: u64,
    /// 诊断摘要（单条截断 + 至多 10 条，walker `diagnose_brief` 口径）
    pub findings_brief: String,
    /// 修复边明细文本（fail / error 非空、pass 恒空串）
    pub findings_detail: String,
    /// 报告目录（change 报告树，全量 findings 所在）
    pub report_dir: String,
    /// 输出记录引用（`ExecOutput::Recorded { exec_id }`，经 `exec::read_exec_output` 回查；与 `report_dir` 同锚同口径，落盘失败空串 = 未记录——`report_dir` 报告仍为全量权威）
    pub exec_id: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `conclusion` 不参与门禁分派—— walker 先查 `fault`）
    pub fault: Option<RunFault>,
}

/// test-execution spawn 缝（checks 边界 infra 实现；W4 红线与 [`StaticCheckRunner`] 同型——检查域家族第二成员，spawn 不进 core）。产出 契约同 `ToolStepOutput` 封闭集（`ToolStepOutput::TestExecution`）。**磁盘面 port 收 name**（报告目录 `change_reports(root, name, slot)` 为 name 化磁盘面、 按槽位派生，infra 侧零 store 依赖）；id → 记录 → name 的解析在 `steps.rs` 消费点（D7）。`slot` 报告槽位：test 缺省（既有 `reports/test` 语义零改动）/ baseline 基线检查（`reports/baseline` 分树隔离）——复用门按本槽位报告树判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TestExecutionRunner;

/// 工具步命令封闭集（相位机四步 + 四检查门禁 + 归档内联三步；写通道唯一—— 相位机载荷直载写面输入类型，进程内直调 `workflow::write`）。各变体定位载荷 为 change **id**（一切寻址以 id 为准；磁盘面 name 由消费点经记录解析）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ToolCommand {
    /// 相位路由（read-only；run_id 为会话窗口标识）
    PhaseNext,
    /// 开启阶段（attempt 计时）
    PhaseStart,
    /// 评估落账（桌面代写）
    PhaseLog,
    /// 回溯落账（白名单自决策输出来源随行，写面二次校验兜底）
    Backtrack,
    /// 决策会话槽位挂账（该相位最新 eval 条目定点改写，幂等覆写）
    DecisionLog,
    /// static-check 门禁（`change_id` 归键：审计行按 change 可枚举；`slot` 报告 槽位——test 缺省 / baseline 基线检查，报告落点经 layout 槽位单点派生）
    StaticCheck,
    /// test-execution 门禁（确定性测试执行链；id 定位写面与记录，报告目录 派生经记录 name 解析；`slot` 报告槽位——test 缺省 / baseline 基线检查）
    TestExecution,
    /// mutation-test 门禁（确定性突变执行链；清单 / 补丁经 vcs 缝取数注入， 报告目录派生经记录 name 解析）
    MutationTest,
    /// archi-check 门禁（架构漂移判定，三处挂载：initialize 基线 / code-analyze / implement；报告槽位恒 `ReportSlot::Archi` 由 runner 单点取用 ——不设 slot 字段，避免出现恒一值的形参；三处同树落 `reports/archi`。 **零 vcs 触碰、恒全仓口径**：判据面是位置无关的幂等快照，没有模式与变更集）
    ArchiCheck,
    /// 归档前置只读载荷（store 读 + vcs 探测；请求 root 恒主 workspace root ——layout 解析与主仓分支探测锚）
    ArchivePreflight,
    /// 归档忽略面搬运（`openspec/changes/*` 由 gitignore 排除时，change 目录 不随合入进入主仓——自执行根复制 active 目录，供 SpecSync 的 delta 读取 与 Seal 的目录改名消费；请求 root 恒主 workspace root，执行根自记录 解析；复制面仍被排除面覆盖，零提交动作）
    ArchiveStage,
    /// 归档双写收口（写面 `archive` 单点复用：目录改名 + db 翻转；请求 root 恒主 workspace root）
    ArchiveSeal,
    /// 契约生成步（确定性渲染 + 写盘；`dev-design` 相位在 evaluator 之前机械生成 一轮）。`change_id` 只作同形寻址锚——本臂不读 store、不落审计行。
    ApiGenerate,
}

/// 工具步产出（封闭集，载荷 = 写面原生类型；PhaseNext 体量最大（白名单 + prompt 双 Vec），Box 收敛变体尺寸差）。`MutationTestOutcome` 载荷携 f64 （score / threshold）——本枚举只派生 `PartialEq`（零 `Eq`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ToolStepOutput {
    PhaseNext,
    PhaseStart,
    PhaseLog,
    Backtrack,
    DecisionLog,
    StaticCheck,
    TestExecution,
    MutationTest,
    ArchiCheck,
    ArchivePreflight,
    ArchiveStage,
    ArchiveSeal,
    ApiGenerate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolStepPort;

/// 工具步请求：workspace 根 + 步命令 + 取消信号 + 输出引用上抛回调。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ToolStepRequest {
    /// workspace 根（写面 layout 解析与 spawn cwd）
    pub root: String,
    pub command: ToolCommand,
    /// 取消信号（run 级进程面标志；walker `run_tool` 单点从 `guard.cancel_flag()` 取值填充，各步函数不各自取值。缺省 `CancelFlag::never()` = 永不取消—— 非取消路径行为零变化）。`Eq` 语义为**身份比较**（同一底层原子才相等）， 故本载荷 derive 保持不变。 —— 形状留白（`CancelFlag`）
    pub cancel: serde_json::Value,
    /// 输出引用上抛回调（缺省 `None` = 老行为：running 拍不带输出引用，终态拍按 产出回填）。在位时 runner 须在 live 记录文件**已创建之后**调用一次。
    pub on_output_ref: Option<OutputRefSink>,
}

/// WorkerAgent 会话执行契约（假引擎缝）：infra 内核适配实现，测试以预录 事件序列的假引擎直驱 walker。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkerAgentPort;

/// WorkerAgent 角色（source_ref 定式的第三段；D3）。归档相位的两 agent 步各 占一词（`spec_sync` / `resolve_conflicts`）——同 phase 同 attempt 内 source_ref 唯一，不撞号。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum WorkerRole {
    Executor,
    Evaluator,
    Decision,
    /// 归档 delta specs 同步会话（SpecSync 步）
    SpecSync,
    /// 归档合入冲突解算会话（ResolveConflicts 步）
    ResolveConflicts,
}

/// WorkerAgent 会话产出：密封事件全集（提取器输入）+ 终态 + 最终消息载体 所属会话 id + 收口载荷（`finish_step` 的工具协议产物；缺席 = 本步未收口）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorkerTurnOutcome {
    pub session_id: String,
    /// 形状留白（`AgentRunStatus`）
    pub status: serde_json::Value,
    pub final_message: Option<String>,
    pub transcript: Vec<serde_json::Value>,
    /// 收口载荷（转录末条 `SystemNotice{finish_step}` 反序列化；缺失 / 损坏即 `None`——提取单点在 [`crate::transcript::finish_payload`]）
    pub finalized: Option<FinishPayload>,
}

/// WorkerAgent 会话执行请求：一轮新会话（walker 恒 New——每步每会话独立， static-check 反馈边经 `continue_session` 同会话续注）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorkerTurnRequest {
    /// workspace 根（会话 cwd）
    pub root: String,
    /// 组装好的轮 prompt
    pub prompt: String,
    /// 来源归属（source 恒 "change"，source_ref = change id / 相位 / 角色 / attempt 四段） —— 形状留白（`SessionProvenance`）
    pub provenance: serde_json::Value,
    /// permission 档（run 恒 bypassPermissions） —— 形状留白（`AgentPermissionMode`）
    pub permission: serde_json::Value,
    /// 模型等级 —— 形状留白（`ModelLevel`）
    pub model_level: serde_json::Value,
    /// 同会话续注（static-check 定向反馈边注入同一 executor 会话）
    pub continue_session: Option<String>,
    /// agent 实例 id（None 走默认解析）
    pub agent: Option<i64>,
    /// 角色（provenance sourceRef 组装面）
    pub role: WorkerRole,
}

/// 只读快照契约：`ChangeDetail` 只读装配（决策输入与前置校验的输入面；读、 写是两个关注点——写触点唯一经 `workflow::write` 写面）。第二参为 change **id**（经 queries id 寻址）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSnapshotPort;

/// worktree 工作区快照（合入冲突后验的 A/B 对比基面，锚 = worktree）：A = 冲突 即时、B = 解冲突收口前各取一次，由归档链纯函数逐字对比。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorktreeSnapshot {
    /// HEAD（A 时点 = 重放停止时的 HEAD——rebase 半程不前移分支引用）。
    pub head: String,
    /// rebase 目标分支或commit
    pub rebase_head: Option<String>,
    /// porcelain 状态条目（`-z` 归一）。
    pub status: Vec<StatusEntry>,
    /// 索引条目（`ls-files -s -z` 归一）。
    pub index: Vec<IndexEntry>,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {}

impl Ops for () {}

/// WorkerAgent 轮 future 别名（std-only）。
pub type BoxTurnFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<WorkerTurnOutcome, String>> + Send>>;

/// ToolStep future 别名（std-only；失败统一 `Err` 串——显式失败停给用户）。
pub type BoxToolFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<ToolStepOutput, String>> + Send>>;

/// git diff 变更文件上下文 future 别名（std-only）。
pub type BoxDiffFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, String>> + Send>>;
