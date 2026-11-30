# desktop-workflow-write-face（delta）

> 基线：`openspec/specs/desktop-workflow-write-face/spec.md`。**本变更**：MODIFIED ×1（`StepNode` 二十三值 + `DEV_DESIGN_STEPS` 三步序列 + requirement 表步数合计 31）。归档时 ADDED 原样并入基线、MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## MODIFIED Requirements

### Requirement: 相位定义有序 step 序列与 artifact 清单

`PhaseDefinition` SHALL 扩展为计划图节点与产物清单的单源载体：

- `steps: [StepDefinition]`：相位内有序 step 序列；`StepDefinition` SHALL 为 `{ node: StepNode, on_fail: Option<OnFail> }` 两字段——`kind`（`exec` | `agent` | `gate` | `git` 四类封闭集）与 `role`（agent 步角色）经 `StepNode::group()` / `StepNode::role()` 派生，step MUST NOT 另持 prompt 引用字段（角色 prompt 归 `PhaseAgentSpec.prompt`）；`on_fail` 语义三变体（`FeedbackLoop { limit }` 定向反馈循环、`Terminal` 终态失败停给用户、`Escalate` 零会话落账升格交决策）；
- `prerequisites: &'static [&'static str]`：相位直接前置依赖（表内自描述，stale 传播与 allowed_backtrack 推导的唯一事实源；MUST NOT 存在第二份独立 match）；
- `backtrackable: bool`：相位回溯资格（表内自描述，沿 `prerequisites` 先例；`allowed_backtrack_phases` SHALL 按本属性过滤——`backtrackable=false` 的相位 MUST NOT 出现在任何相位的回溯白名单中，表头 initialize 恒 false（基线检查不可作为回溯目标），过滤 MUST NOT 以「跳过 idx==0」类位置推导实现——表结构变化即漂移）；白名单 SHALL 另按「可重做」裁定自身：`allowed_backtrack_phases` 中「当前相位自身在列」⟺ 该相位可重做（其 `steps` 含 `role()` 为 `Some` 的 agent 步）；零 agent 步的相位（test-execution / archive）自身 MUST NOT 入白名单——决策 agent 上下文里不存在「重做本相位」这个选项，判断 MUST NOT 以相位名硬编码；
- `artifact_manifest: [ArtifactSpec]`：相位声明产物清单；archive 相位 SHALL 无 `artifact_manifest`（不产文档）；requirement 表 test-design SHALL 声明 `markdown-doc·test-design.md`、implement SHALL 声明 `tasks-progress·tasks.md`（实现期进度视图，服务 phase_next 下发面——发现面同路径按首命中去重，tasks.md 出列为 dev-design 的 markdown-doc 单候选）；test-only 表 code-analyze SHALL 声明 `markdown-doc·design.md`（源码分析）；
- `executor` / `evaluator: Option<PhaseAgentSpec>`：initialize / test-execution / archive 三个确定性相位 SHALL 为 `None` / `None`。test-execution 的角色 spec 缺席后，其「首败即交决策」语义 SHALL 由门禁步声明 `OnFail::Escalate` 承载——`phase_next` 的决策分叉判据 SHALL 取「`evaluator.is_some()` 或 `steps` 含 `OnFail::Escalate` 步」，MUST NOT 以相位名硬编码，且在两表上须与原 `evaluator.is_some()` 单判据的相位集合等价。

**`steps` SHALL 只含真实业务步**：相位开相与落账是相位机的固定工程动作（`enter_phase` / `settle_phase`，见 desktop-change-orchestration「相位入口与收口内化（计划图仅含真实步）」），MUST NOT 以计划步表达——`PhaseStart` / `PhaseLog` / `VerdictGate` 三类步 SHALL NOT 出现在任一相位的 `steps` 内。`kind` 的四类封闭集（`exec` / `agent` / `gate` / `git`）SHALL 保持为封闭集，其中 `gate` 类在辅助步退场后**无任何相位声明**（其统计恒零），类目本身 MUST NOT 删除（`StepGroup::Gate` 与存量行的 `group()` 依赖）。

`StepNode` 词汇 SHALL 为二十三值（`executor` / `evaluator` / `decision` / `static_check` / `test_execution` / `mutation_test` / `archi_check` / `clean` / `phase_start` / `phase_log` / `verdict_gate` / `retry_gate` / `whitelist_gate` / `preflight` / `commit` / `rebase` / `resolve_conflicts` / `merge` / `spec_sync` / `cleanup` / `seal` / `finalize` / `api_generate`），与 `RunStepKind` / `ChangeStepKind` 同词面 1:1 全映射（`mutation_test`、`cleanup`、`clean`、`archi_check` 与 `api_generate` 线词入封闭集，18→19、19→20、20→21、21→22 与 22→23 均为白名单式扩展）。**新增变体一律追加在末位**（`RunNodeRecord.step` 经 bincode 按下标编码 ⇒ 中间插入会让存量库行静默错位，MUST NOT 重排变体序、MUST NOT 复用既有下标）。**该二十三值 SHALL 冻结**：`phase_start` / `phase_log` / `verdict_gate` 三词转 **`decode-only`**（新表零引用、存量执行图节点行解码必需），MUST NOT 删除变体、MUST NOT 重排变体序（`RunNodeRecord.step` 经 bincode 按下标编码）、MUST NOT 删除 `StepGroup::Gate` 分支——辅助步退场后 `verdict_gate` / `retry_gate` / `whitelist_gate` 三词已不出现在任何相位的 `steps` 内，其 `group()` 分支与 `StepGroup::Gate` 枚举值 MUST 保留（存量执行图节点行的 `group()` 仍需可算）。`StepGroup` SHALL 保持四分类（`Exec` / `Agent` / `Gate` / `Git`），`mutation_test`、`archi_check` 与 `api_generate` 归 `Exec`、`cleanup` 与 `clean` 归 `Git`。两表表头 SHALL 声明共享 `INITIALIZE_STEPS`：`Clean → StaticCheck → ArchiCheck → TestExecution`（一次性基线检查相位——Clean 为 vcs 直调基线恢复步、三个检查步 `on_fail=Terminal`（失败即停，无反馈边——基线的债不属于本次变更）、`Clean` 步 `on_fail=None`；`ArchiCheck` 步 MUST 位于 `StaticCheck` 通过之后、`TestExecution` 之前——代价升序（秒级 lint / 毫秒级进程内架构判定 / 分钟级测试）且失败即停，让基线架构红在一次长测试跑之前露头；`ArchiCheck` 在该表项的观察口径为**全量**（`ArchiCheckMode::Full`），见 desktop-archi-gate「门禁挂载点」；零 `artifact_manifest`——基线报告树非文档素材，checks 域两步回查经节点 `output_ref`、漂移报告回查经报告路径）。两表共享的 `TEST_EXECUTION_STEPS` SHALL 为 `TestExecution → MutationTest` 两步：两步 `on_fail=Escalate`（零 WorkerAgent 会话——首败即落账后回 `phase_next` 交决策面，见 desktop-test-execution「失败即升格交决策（零 agent 修复）」与 desktop-mutation-testing「失败升格交决策（报告指引式信息面）」）。requirement 表的 dev-design `PhaseDefinition` SHALL 声明 3 步序列：`Executor → ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → Evaluator`——`ApiGenerate` MUST 位于 executor 之后、evaluator 之前（生成物是 evaluator 的输入：evaluator 要能对着新鲜生成物判「变更清单与 tasks 一致」，故机械生成 MUST NOT 落在末尾；顺序倒置会让 evaluator 刚判过的清单因后续修生成而失效），其 `on_fail` SHALL 为 `FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`（与 implement 的 archi-check 同源同预算：生成失败 = 契约过不了写闸或 IO 失败，正是写权相位该修的东西）；test-only 表无 dev-design 相位，本步 MUST NOT 出现在 test-only 表。requirement 表的 implement `PhaseDefinition` SHALL 声明 4 步序列：`Executor → StaticCheck(FeedbackLoop{5}) → ArchiCheck(FeedbackLoop{3}) → Evaluator`——`ArchiCheck` 步 MUST 位于 static-check 通过之后、evaluator 之前（先修机器能判的，再让评估面看已过门禁的产物），其 `on_fail` SHALL 为 `FeedbackLoop { limit: 3 }`（架构违例的反馈边上限独立于 static-check 的 5 次，两段计数互不占用；见 desktop-change-orchestration「ArchiCheck 步接线与反馈边」）。evaluator 步的 `on_fail` SHALL 为 `None`（verdict 裁决在步内闭合，缺失即终态，无反馈边）。同一步词在不同表项语义不同（initialize 表项的 TestExecution 与 ArchiCheck 为 `Terminal`、test-execution 表项的 TestExecution 与 implement 表项的 ArchiCheck 各有其声明），语义由表项声明承载，MUST NOT 由相位名推导；`Escalate` 归属 SHALL 由表测试守卫（只允许出现在 TestExecution / MutationTest 步上——四个执行体只按 `on_fail` 分派，误声明会静默失效）；`Terminal` 归属 SHALL 同样由表测试守卫（只允许出现在 initialize 表头的 StaticCheck / TestExecution / ArchiCheck 三步上——执行体按 `on_fail` 分派，`Terminal` 误落到 agent 步或其它相位即执行体缺失）。`REQUIREMENT_TABLE` 的 archive `PhaseDefinition` SHALL 声明 9 步序列：`Preflight → Commit → Rebase → ResolveConflicts → Merge → SpecSync → Cleanup → Seal → Finalize`（`ResolveConflicts` 为条件执行步，`Cleanup` 为尽力步——清理失败仅 step detail 警告、步恒 `passed`，见 desktop-change-archive「Cleanup 步与 worktree 自动清理」；其余步 `on_fail=None`——步失败即 Terminal；落账由相位收口承载，不在 `steps` 内）。`TEST_ONLY_TABLE` SHALL 复用 requirement 同名 step 静态（initialize / proposal / test-design / test-gen / test-execution / archive），并新增 `CODE_ANALYZE_STEPS`：`Executor → Evaluator`（P→E）；`ArchiCheck` 步 MUST NOT 出现在 `TEST_ONLY_TABLE` 的 **initialize 表头之外**任何相位（该表无 implement 相位，代码改动落在 code-analyze；且测试文件被架构扫描全排除，除基线全量检查外的挂载只会空转）；其 initialize 表头与 requirement 共享同一 `INITIALIZE_STEPS` static，故基线 `ArchiCheck` 在两表天然同式（MUST NOT 为 test-only 另写一份表头步序列）。

各表相位的步数 SHALL 为：requirement 表 initialize 4 / proposal 2 / dev-design 3 / test-design 2 / implement 4 / test-gen 3 / test-execution 2 / code-review 1 / acceptance 1 / archive 9（合计 31）；test-only 表 initialize 4 / proposal 2 / code-analyze 2 / test-design 2 / test-gen 3 / test-execution 2 / archive 9（合计 24）。

`steps` SHALL 全静态声明（const 表内联；角色 prompt 归 `PhaseAgentSpec.prompt`，step 不携带 prompt 引用）；MUST NOT 将 prompt 文本收进 db 定义表、MUST NOT 经 port 缝做运行时定义加载。`artifact_manifest` 为「相对路径 → phase」归属的权威来源，前端 `docColumn` 静态映射退役后 MUST NOT 在 core/workflow 之外再保留第二份 phase 归属表。

#### Scenario: 步序列全静态声明

- **WHEN** 审查 `phase_table.rs` 的 `PhaseDefinition` 表条目（含 initialize、implement、archive、test-execution 与 code-analyze）
- **THEN** 每相位 `steps` 为编译期 const 有序序列（kind / role 派生齐备、on_fail 声明齐备），initialize 相位 4 步在案（`Clean → StaticCheck → ArchiCheck → TestExecution`，表头 `INITIALIZE_STEPS` 两表共享且指针等值）且 `executor=None` / `evaluator=None` / `backtrackable=false`，dev-design 相位 3 步在案（`Executor → ApiGenerate → Evaluator`，中间步 `on_fail=FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`），implement 相位 4 步在案（`ArchiCheck` 位于 StaticCheck 与 Evaluator 之间、`on_fail=FeedbackLoop{3}`），archive 相位 9 步在案且 `executor=None` / `evaluator=None`，test-execution 2 步在案（TestExecution / MutationTest 两步 `on_fail=Escalate`），code-analyze 2 步在案（P→E）；无 db 定义表、无 port 缝定义读、无运行时文件 IO

#### Scenario: 架构门禁步的两个挂载点

- **WHEN** 遍历 requirement 表与 test-only 表全部相位的 `steps`
- **THEN** `ArchiCheck` 步恰在三处出现：requirement 表 initialize 表头（序在 StaticCheck 之后、TestExecution 之前，`on_fail=Terminal`）、requirement 表 implement 相位（序在其 StaticCheck 之后、Evaluator 之前，`on_fail=FeedbackLoop{3}`）、test-only 表 initialize 表头（与 requirement 共享同一 static，`on_fail=Terminal`）；acceptance / archive / test-gen / test-execution / dev-design / proposal / test-design / code-analyze 与 test-only 表 initialize 之外的相位零 `ArchiCheck` 步

#### Scenario: on_fail 归属守卫（Escalate 与 Terminal 两条）

- **WHEN** 遍历两表全部相位的步声明
- **THEN** `Escalate` 只出现在 TestExecution / MutationTest 步（archi-check 步上出现即测试红）；`Terminal` 只出现在 initialize 表头的 StaticCheck / TestExecution / ArchiCheck 三步（agent 步或其它相位出现即测试红）；`FeedbackLoop` 只出现在 implement / test-gen 的 StaticCheck、implement 的 ArchiCheck 与 **dev-design 的 `ApiGenerate`**；其余步 `on_fail=None`

#### Scenario: 回溯白名单按 backtrackable 过滤

- **WHEN** 对两表任一非表头相位调用 `allowed_backtrack_phases`
- **THEN** 白名单为其前序相位（含自身）中 `backtrackable=true` 者的集合，initialize 恒不在白名单（`backtrackable=false`）；过滤依据为表内显式属性，无「跳过 idx==0」位置推导；自身是否在列另由「可重做」裁定（见下条 scenario）

#### Scenario: 白名单自含即重做、零 agent 步自排除

- **WHEN** 分别对 implement 与 test-execution 调用 `allowed_backtrack_phases`
- **THEN** implement 的白名单含 implement 自身（`steps` 含 agent 步 ⇒ 可重做，「重做本相位」经回溯到自身表达）；test-execution 的白名单不含自身（`steps` 全为确定性步 ⇒ 不可重做，决策上下文无「重做本相位」选项），其余前序 `backtrackable` 相位照常在列

#### Scenario: 决策分叉响应携白名单

- **WHEN** `phase_next` 以 `VerdictFail` / `MaxRetriesExceeded` 返回决策分叉错误，且该轮是本 run 的第一次调用（无任何前置正常路由响应）
- **THEN** 错误响应的 `allowed_backtrack_phases` 为该失败相位的 `backtrack_options`（非空、与正常路由同一推导单点，含「可重做」自排除语义）；消费方据此组装的决策输入白名单与写面二次校验载荷均非空，backtrack 决议可正常兑现——MUST NOT 返回空集要求消费方自行缓存前序响应

#### Scenario: artifact 清单权威归属

- **WHEN** 查阅 requirement 与 test-only 工作流各相位的 `artifact_manifest`
- **THEN** proposal.md / specs/** 属 proposal、design.md / tasks.md 属 dev-design、test-design.md 属 test-design、test-reports/** 属 test-execution（以清单声明为准）；implement 声明 `tasks-progress·tasks.md`（下发面，发现面同路径首命中去重不重复出列）；test-only 下 code-analyze 声明 design.md、test-design 声明 test-design.md；initialize 与 archive 相位零 artifact_manifest（`reports/archi` 的漂移报告同理不入清单）；清单之外文档不挂 phase 列

#### Scenario: PhaseAgentSpec 静态化不翻案

- **WHEN** 审查 `PhaseDefinition` 扩展后的 executor / evaluator spec
- **THEN** 仍为 `{ prompt: &'static str, model_level }`（`include_str!` 产物；唯一模板槽位 `{{change}}` 在写面渲染），无 `agent_type` / `__CALL_AGENT__` / `interpolate` 残留；initialize / test-execution / archive 三确定性相位 executor / evaluator 均 None（initialize 多一个检查步不引入任何会话槽位）

#### Scenario: 辅助步零声明

- **WHEN** 遍历两表全部相位的 `steps`，统计 `PhaseStart` / `PhaseLog` / `VerdictGate` 出现次数
- **THEN** 三者合计为 0 次；各相位步数与「31 / 24」逐相位断言一致（requirement 表 dev-design 由 2 改 3）；总步数 31（requirement）与 24（test-only）

#### Scenario: StepNode 二十三值冻结与四分类分组

- **WHEN** 审查 `StepNode` / `RunStepKind` / `StepGroup` 定义与三处 `decode-only` 注释
- **THEN** 词汇为二十三值：前二十二词的相对序逐字不变（`phase_start` / `phase_log` / `verdict_gate` 三词仍标 `decode-only`），`api_generate` 在**末位**；`StepGroup::Gate` 枚举值与 `group()` 的三词分支均在案；`StepGroup` 含 Git，commit / rebase / merge / cleanup / finalize / clean 归 Git、preflight / seal / mutation_test / archi_check / **api_generate** 归 Exec、spec_sync / resolve_conflicts 归 Agent；`StepNode` / `RunStepKind` / `ChangeStepKind` 三处 23 值且 `as_str()` 逐字同为 `"api_generate"`；code-analyze 零新步词

## Module Contract

### CLI / Component: 相位表

| 项 | 变化 | 描述 |
|---|---|---|
| `crates/core/workflow/src/write/phase_table.rs`（`DEV_DESIGN_STEPS`） | 改 | `[Executor, ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}), Evaluator]`；其余 static（`INITIALIZE_STEPS` / `PROPOSAL_STEPS` / `TEST_DESIGN_STEPS` / `IMPLEMENT_STEPS` / `TEST_GEN_STEPS` / `TEST_EXECUTION_STEPS` / `CODE_REVIEW_STEPS` / `ACCEPTANCE_STEPS` / `ARCHIVE_STEPS` / `CODE_ANALYZE_STEPS`）逐字不变 |
| `crates/core/workflow/src/state.rs`（`StepNode`） | 改 | 末位追加 `ApiGenerate` + `as_str() = "api_generate"`；`group()` 落 `StepGroup::Exec` |
| `crates/core/workflow/src/state.rs`（`RunStepKind`） | 改 | 末位追加 `ApiGenerate` + `as_str() = "api_generate"`（与 `StepNode` 1:1 同词面） |
| `crates/core/workflow/src/write/phase_table_test.rs` | 改 | 4 处 `steps.len()` 硬断言、步数合计 31/24、dev-design 三步序、`on_fail` 归属守卫、23 值冻结五组断言同批更新 |
