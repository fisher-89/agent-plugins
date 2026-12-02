# desktop-workflow-write-face Specification（delta: archi-assets-phase-responsibility）

## Purpose

相位表的步序在两处各 +1 步：`dev-design` 与 test-only 的 `code-analyze` 在 `ApiGenerate` 之后、`Evaluator` 之前插入 `ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`，使「契约与登记定稿」与「机器判定」在同一个写权窗口内闭合。`StepNode` 词汇**二十三值冻结不变**（复用既有 `archi_check`），故本 delta 不动枚举、不动线词、不动前端与语料——只动两张表的 `steps`、步数合计与三处守卫断言。

## MODIFIED Requirements

### Requirement: 相位定义有序 step 序列与 artifact 清单

`PhaseDefinition` SHALL 扩展为计划图节点与产物清单的单源载体：

- `steps: [StepDefinition]`：相位内有序 step 序列；`StepDefinition` SHALL 为 `{ node: StepNode, on_fail: Option<OnFail> }` 两字段——`kind`（`exec` | `agent` | `gate` | `git` 四类封闭集）与 `role`（agent 步角色）经 `StepNode::group()` / `StepNode::role()` 派生，step MUST NOT 另持 prompt 引用字段（角色 prompt 归 `PhaseAgentSpec.prompt`）；`on_fail` 语义三变体（`FeedbackLoop { limit }` 定向反馈循环、`Terminal` 终态失败停给用户、`Escalate` 零会话落账升格交决策）；
- `prerequisites: &'static [&'static str]`：相位直接前置依赖（表内自描述，stale 传播与 allowed_backtrack 推导的唯一事实源；MUST NOT 存在第二份独立 match）；
- `backtrackable: bool`：相位回溯资格（表内自描述，沿 `prerequisites` 先例；`allowed_backtrack_phases` SHALL 按本属性过滤——`backtrackable=false` 的相位 MUST NOT 出现在任何相位的回溯白名单中，表头 initialize 恒 false（基线检查不可作为回溯目标），过滤 MUST NOT 以「跳过 idx==0」类位置推导实现——表结构变化即漂移）；白名单 SHALL 另按「可重做」裁定自身：`allowed_backtrack_phases` 中「当前相位自身在列」⟺ 该相位可重做（其 `steps` 含 `role()` 为 `Some` 的 agent 步）；零 agent 步的相位（test-execution / archive）自身 MUST NOT 入白名单——决策 agent 上下文里不存在「重做本相位」这个选项，判断 MUST NOT 以相位名硬编码；
- `artifact_manifest: [ArtifactSpec]`：相位声明产物清单；archive 相位 SHALL 无 `artifact_manifest`（不产文档）；requirement 表 test-design SHALL 声明 `markdown-doc·test-design.md`、implement SHALL 声明 `tasks-progress·tasks.md`（实现期进度视图，服务 phase_next 下发面——发现面同路径按首命中去重，tasks.md 出列为 dev-design 的 markdown-doc 单候选）；test-only 表 code-analyze SHALL 声明 `markdown-doc·design.md`（源码分析）；
- `executor` / `evaluator: Option<PhaseAgentSpec>`：initialize / test-execution / archive 三个确定性相位 SHALL 为 `None` / `None`。test-execution 的角色 spec 缺席后，其「首败即交决策」语义 SHALL 由门禁步声明 `OnFail::Escalate` 承载——`phase_next` 的决策分叉判据 SHALL 取「`evaluator.is_some()` 或 `steps` 含 `OnFail::Escalate` 步」，MUST NOT 以相位名硬编码，且在两表上须与原 `evaluator.is_some()` 单判据的相位集合等价。

**`steps` SHALL 只含真实业务步**：相位开相与落账是相位机的固定工程动作（`enter_phase` / `settle_phase`，见 desktop-change-orchestration「相位入口与收口内化（计划图仅含真实步）」），MUST NOT 以计划步表达——`PhaseStart` / `PhaseLog` / `VerdictGate` 三类步 SHALL NOT 出现在任一相位的 `steps` 内。`kind` 的四类封闭集（`exec` / `agent` / `gate` / `git`）SHALL 保持为封闭集，其中 `gate` 类在辅助步退场后**无任何相位声明**（其统计恒零），类目本身 MUST NOT 删除（`StepGroup::Gate` 与存量行的 `group()` 依赖）。

`StepNode` 词汇 SHALL 为二十三值（`executor` / `evaluator` / `decision` / `static_check` / `test_execution` / `mutation_test` / `archi_check` / `clean` / `phase_start` / `phase_log` / `verdict_gate` / `retry_gate` / `whitelist_gate` / `preflight` / `commit` / `rebase` / `resolve_conflicts` / `merge` / `spec_sync` / `cleanup` / `seal` / `finalize` / `api_generate`），与 `RunStepKind` / `ChangeStepKind` 同词面 1:1 全映射。**新增变体一律追加在末位**（`RunNodeRecord.step` 经 bincode 按下标编码 ⇒ 中间插入会让存量库行静默错位，MUST NOT 重排变体序、MUST NOT 复用既有下标）。**该二十三值 SHALL 冻结**：`phase_start` / `phase_log` / `verdict_gate` 三词转 **`decode-only`**（新表零引用、存量执行图节点行解码必需），MUST NOT 删除变体、MUST NOT 重排变体序、MUST NOT 删除 `StepGroup::Gate` 分支。**本变更零新增步词**：`archi_check` 已在册，四处挂载点复用同一变体——故 `RunStepKind` / `ChangeStepKind` 与前端步词汇、corpus 运行史语料**零 diff**（这是本变更刻意选择的形态：`StepNode` 经 bincode 按索引编码，复用比追加安全，而「合规检查」与「架构-代码检查」的区分已由报告内容自述）。`StepGroup` SHALL 保持四分类（`Exec` / `Agent` / `Gate` / `Git`），`mutation_test`、`archi_check` 与 `api_generate` 归 `Exec`、`cleanup` 与 `clean` 归 `Git`。两表表头 SHALL 声明共享 `INITIALIZE_STEPS`：`Clean → StaticCheck → ArchiCheck → TestExecution`（一次性基线检查相位——Clean 为 vcs 直调基线恢复步、三个检查步 `on_fail=Terminal`（失败即停，无反馈边——基线的债不属于本次变更）、`Clean` 步 `on_fail=None`；`ArchiCheck` 步 MUST 位于 `StaticCheck` 通过之后、`TestExecution` 之前——代价升序（秒级 lint / 毫秒级进程内架构判定 / 分钟级测试）且失败即停，让基线架构红在一次长测试跑之前露头；零 `artifact_manifest`——基线报告树非文档素材，checks 域两步回查经节点 `output_ref`、漂移报告回查经报告路径）。两表共享的 `TEST_EXECUTION_STEPS` SHALL 为 `TestExecution → MutationTest` 两步：两步 `on_fail=Escalate`（零 WorkerAgent 会话——首败即落账后回 `phase_next` 交决策面，见 `desktop-test-execution`「失败即升格交决策（零 agent 修复）」与 `desktop-mutation-testing`「失败升格交决策（报告指引式信息面）」）。**requirement 表的 dev-design 与 test-only 表的 code-analyze `PhaseDefinition` SHALL 各声明 4 步序列（本变更由 3 步扩为 4 步）**：`Executor → ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → Evaluator`——

- `ApiGenerate` MUST 位于 executor 之后、evaluator 之前（生成物是 evaluator 的输入：evaluator 要能对着新鲜生成物判「变更清单与 tasks 一致」，故机械生成 MUST NOT 落在末尾）；其 `on_fail` SHALL 为 `FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`（与 implement 的 archi-check 同源同预算：生成失败 = 契约过不了写闸或 IO 失败，正是写权相位该修的东西）。
- `ArchiCheck` MUST 位于 `ApiGenerate` **之后**（生成物先落盘，判据才对着新鲜的接口面判）、`Evaluator` **之前**（评估面只看已过门禁的产物）；其 `on_fail` SHALL 为 `FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`——**检查点必须落在写权窗口的末端**：这两个相位是登记面与接触面的写权相位（`entry` / `path` / `apis` / schema / doc / 生成物），违例在还能改的时候被检出，反馈边落在同一个 executor 会话里。test-only 无 dev-design，code-analyze 是该表的契约作者，此步 MUST 与之同式，MUST NOT 因相位名不同而缺省。

requirement 表的 implement `PhaseDefinition` SHALL 声明 4 步序列：`Executor → StaticCheck(FeedbackLoop{5}) → ArchiCheck(FeedbackLoop{3}) → Evaluator`（逐字不变）——`ArchiCheck` 步 MUST 位于 static-check 通过之后、evaluator 之前，其 `on_fail` SHALL 为 `FeedbackLoop { limit: 3 }`（与 `ARCHI_FEEDBACK_LIMIT` 同值，两处常量相等由测试守卫）。evaluator 步的 `on_fail` SHALL 为 `None`。同一步词在不同表项语义不同，语义由表项声明承载，MUST NOT 由相位名推导；`Escalate` 归属 SHALL 由表测试守卫（只允许出现在 TestExecution / MutationTest 步上）；`Terminal` 归属 SHALL 同样由表测试守卫（只允许出现在 initialize 表头的 StaticCheck / TestExecution / ArchiCheck 三步上）；`FeedbackLoop` 归属 SHALL 由表测试守卫（只允许出现在 implement / test-gen 的 StaticCheck、implement / dev-design / code-analyze 的 ArchiCheck 与 dev-design / code-analyze 的 ApiGenerate 上）。`REQUIREMENT_TABLE` 的 archive `PhaseDefinition` SHALL 声明 9 步序列：`Preflight → Commit → Rebase → ResolveConflicts → Merge → SpecSync → Cleanup → Seal → Finalize`（逐字不变）。`TEST_ONLY_TABLE` SHALL 复用 requirement 同名 step 静态（initialize / proposal / test-design / test-gen / test-execution / archive），并新增 `CODE_ANALYZE_STEPS`：`Executor → ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → Evaluator`（test-only 的契约作者形态）；其 initialize 表头与 requirement 共享同一 `INITIALIZE_STEPS` static，故基线 `ArchiCheck` 在两表天然同式（MUST NOT 为 test-only 另写一份表头步序列）。

各表相位的步数 SHALL 为：requirement 表 initialize 4 / proposal 2 / dev-design **4** / test-design 2 / implement 4 / test-gen 3 / test-execution 2 / code-review 1 / acceptance 1 / archive 9（合计 **32** = 4+2+4+2+4+3+2+1+1+9；基线 31 只由 dev-design 的 3 → 4 步加一）；test-only 表 initialize 4 / proposal 2 / code-analyze **4** / test-design 2 / test-gen 3 / test-execution 2 / archive 9（合计 **26** = 4+2+4+2+3+2+9；基线 25 由 code-analyze 的 3 → 4 步加一）。两表的 +1 各在自己的表内，MUST NOT 把 code-analyze 的步并计到 requirement 表。

`steps` SHALL 全静态声明（const 表内联；角色 prompt 归 `PhaseAgentSpec.prompt`，step 不携带 prompt 引用）；MUST NOT 将 prompt 文本收进 db 定义表、MUST NOT 经 port 缝做运行时定义加载。`artifact_manifest` 为「相对路径 → phase」归属的权威来源，前端 `docColumn` 静态映射退役后 MUST NOT 在 core/workflow 之外再保留第二份 phase 归属表。

#### Scenario: 步序列全静态声明

- **WHEN** 审查 `phase_table.rs` 的 `PhaseDefinition` 表条目（含 initialize、implement、archive、test-execution、dev-design 与 code-analyze）
- **THEN** 每相位 `steps` 为编译期 const 有序序列（kind / role 派生齐备、on_fail 声明齐备），initialize 相位 4 步在案（`Clean → StaticCheck → ArchiCheck → TestExecution`，表头 `INITIALIZE_STEPS` 两表共享且指针等值）且 `executor=None` / `evaluator=None` / `backtrackable=false`，dev-design 相位 4 步在案（`Executor → ApiGenerate → ArchiCheck → Evaluator`，中间两步 `on_fail=FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`），code-analyze 相位 4 步同式在案，implement 相位 4 步在案（`ArchiCheck` 位于 StaticCheck 与 Evaluator 之间、`on_fail=FeedbackLoop{3}`），archive 相位 9 步在案且 `executor=None` / `evaluator=None`，test-execution 2 步在案；无 db 定义表、无 port 缝定义读、无运行时文件 IO

#### Scenario: 架构门禁步的四处挂载（本变更扩面）

- **WHEN** 遍历 requirement 表与 test-only 表全部相位的 `steps`
- **THEN** `ArchiCheck` 步恰在**四处不同相位**出现：requirement 表 initialize 表头（`Terminal`）、requirement 表 dev-design（`FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`，序在 `ApiGenerate` 之后、`Evaluator` 之前）、requirement 表 implement（`FeedbackLoop{3}`）、test-only 表 code-analyze（`FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`，与 dev-design 同式），test-only 表 initialize 与 requirement 共享同一 static；proposal / test-design / test-gen / test-execution / code-review / acceptance / archive 相位零 `ArchiCheck` 步

#### Scenario: on_fail 归属守卫（三条）

- **WHEN** 遍历两表全部相位的步声明
- **THEN** `Escalate` 只出现在 TestExecution / MutationTest 步（archi-check 步上出现即测试红）；`Terminal` 只出现在 initialize 表头的 StaticCheck / TestExecution / ArchiCheck 三步；`FeedbackLoop` 只出现在 implement / test-gen 的 StaticCheck、implement / dev-design / code-analyze 的 ArchiCheck 与 dev-design / code-analyze 的 ApiGenerate；其余步 `on_fail=None`

#### Scenario: 回溯白名单按 backtrackable 过滤

- **WHEN** 对两表任一非表头相位调用 `allowed_backtrack_phases`
- **THEN** 白名单为其前序相位（含自身）中 `backtrackable=true` 者的集合，initialize 恒不在白名单；过滤依据为表内显式属性，无「跳过 idx==0」位置推导；自身是否在列另由「可重做」裁定

#### Scenario: 白名单自含即重做、零 agent 步自排除

- **WHEN** 分别对 implement 与 test-execution 调用 `allowed_backtrack_phases`
- **THEN** implement 的白名单含 implement 自身；test-execution 的白名单不含自身；其余前序 `backtrackable` 相位照常在列

#### Scenario: 决策分叉响应携白名单

- **WHEN** `phase_next` 以 `VerdictFail` / `MaxRetriesExceeded` 返回决策分叉错误，且该轮是本 run 的第一次调用（无任何前置正常路由响应）
- **THEN** 错误响应的 `allowed_backtrack_phases` 为该失败相位的 `backtrack_options`（非空、与正常路由同一推导单点，含「可重做」自排除语义）；MUST NOT 返回空集要求消费方自行缓存前序响应

#### Scenario: artifact 清单权威归属

- **WHEN** 查阅 requirement 与 test-only 工作流各相位的 `artifact_manifest`
- **THEN** proposal.md / specs/** 属 proposal、design.md / tasks.md 属 dev-design、test-design.md 属 test-design、test-reports/** 属 test-execution（以清单声明为准）；implement 声明 `tasks-progress·tasks.md`；test-only 下 code-analyze 声明 design.md、test-design 声明 test-design.md；initialize 与 archive 相位零 artifact_manifest；清单之外文档不挂 phase 列

#### Scenario: PhaseAgentSpec 静态化不翻案

- **WHEN** 审查 `PhaseDefinition` 扩展后的 executor / evaluator spec
- **THEN** 仍为 `{ prompt: &'static str, model_level }`（`include_str!` 产物；唯一模板槽位 `{{change}}` 在写面渲染），无 `agent_type` / `__CALL_AGENT__` / `interpolate` 残留；initialize / test-execution / archive 三确定性相位 executor / evaluator 均 None

#### Scenario: 辅助步零声明

- **WHEN** 遍历两表全部相位的 `steps`，统计 `PhaseStart` / `PhaseLog` / `VerdictGate` 出现次数
- **THEN** 三者合计为 0 次；各相位步数与「32 / 26」逐相位断言一致（requirement 表 dev-design 与 test-only 表 code-analyze 均为 4 步）；总步数 32（requirement，31 → 32）与 26（test-only，25 → 26）

#### Scenario: StepNode 二十三值冻结与四分类分组

- **WHEN** 审查 `StepNode` / `RunStepKind` / `StepGroup` 定义与三处 `decode-only` 注释
- **THEN** 词汇为二十三值且相对序逐字不变（本变更零新增变体；`api_generate` 仍在末位）；`StepGroup::Gate` 枚举值与 `group()` 的三词分支均在案；`StepGroup` 含 Git，commit / rebase / merge / cleanup / finalize / clean 归 Git、preflight / seal / mutation_test / archi_check / api_generate 归 Exec、spec_sync / resolve_conflicts 归 Agent；`StepNode` / `RunStepKind` / `ChangeStepKind` 三处 23 值且 `as_str()` 逐字一致

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/write/phase_table.rs` | 步序列单源 | `DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各 4 步（`Executor → ApiGenerate → ArchiCheck → Evaluator`，两中间步 `on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`）；`INITIALIZE_STEPS` / `IMPLEMENT_STEPS` / `TEST_EXECUTION_STEPS` / `ARCHIVE_STEPS` 逐字不变 |
| `crates/core/workflow/src/state.rs` | 步词枚举 | `StepNode` / `RunStepKind` / `ChangeStepKind` 二十三值**冻结**（零新增变体、零重排）；`as_str()` 逐字不变 |
| `crates/core/workflow/src/write/phase_table_test.rs` | 步序守卫 | 步数 32 / 26 与逐相位断言；`ArchiCheck` 四处挂载的序断言；`on_fail` 三条守卫（`Escalate` / `Terminal` / `FeedbackLoop` 允许集）；`StepNode` 冻结断言逐字不变 |
| `packages/desktop/src/views/changes/flow/**` | 前端步词汇（零改动） | 二十三值映射、`STEP_LABEL`、`normalizeKind` 逐字不变（无新步词） |
| `.../workflow/tests/{corpus_golden_test.rs,fixtures/**}` | run 运行史语料（零改动） | 全词汇样本不变（无新步词 ⇒ golden 零 diff） |

### 模块增量：两相位各加一个门禁步（archi-assets-phase-responsibility）

| 项 | 变化 | 描述 |
|---|---|---|
| `DEV_DESIGN_STEPS` | 3 → 4 步 | 尾部 `Evaluator` 之前插入 `ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`，位于 `ApiGenerate` 之后 |
| `CODE_ANALYZE_STEPS` | 3 → 4 步 | 与 dev-design 同式（test-only 的契约作者） |
| 步数合计 | 31 → 32 / 25 → 26 | `phase_table_test.rs` 的逐相位断言与合计断言同批更新（requirement 表 +1 步只来自 dev-design；code-analyze 的 +1 记在 test-only 表） |
| `on_fail` 归属守卫 | 扩允许集 | `FeedbackLoop` 新允许 dev-design / code-analyze 的 `ArchiCheck`；`Terminal` / `Escalate` 归属逐字不变 |
| `StepNode` 变体序 | 零改动 | 复用既有 `archi_check`（`RunNodeRecord.step` 经 bincode 按下标编码，新增变体只能末位追加 ⇒ 复用是零风险形态） |
