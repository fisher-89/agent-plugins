# desktop-test-execution Specification

## Purpose

Desktop 后端 test-execution 相位确定性门禁步：walker 经 `TestExecutionRunner` port（checks 边界 `crates/infra/checks` 实现）执行 jest / vitest / vite-plus / rust / node-test 五框架测试矩阵——绿跑零 WorkerAgent 会话、fail / error 走独立预算定向反馈边；报告恒落 change 报告目录、复用门幂等、结论与 CLI zod 权威 schema corpus 对拍。

## Requirements

### Requirement: test-execution 确定性门禁步与绿跑零 agent

Walker SHALL 在 test-execution 相位收敛点执行确定性 test-execution 门禁步（`ToolCommand::TestExecution`，经 `TestExecutionRunner` port 由 checks 边界 infra 实现；相位序由 `phase_table` 的 `TEST_EXECUTION_STEPS` 静态定义）。结论 pass 时相位 SHALL 以机械 eval checklist 代写 `phase_log`（verdict=pass）推进，全程 MUST NOT 发起任何 WorkerAgent 会话（「executor agent 驱动 CLI 子命令跑测试」的旧路径随插件退役删除，本条为**防回退护栏**（MUST NOT 因参照物消失而放宽为可选））；结论 fail / error 时 SHALL 走「失败即升格交决策（零 agent 修复）」requirement 的升格路径——首败即落账交决策，MUST NOT 在相位内发起修复会话。runner 以 `Err` 收场（程序不可达 / 配置不支持 / 写盘失败）SHALL 停给用户（显式失败，与 WorkerAgent 失败同等呈现）。

#### Scenario: 绿跑零 agent

- **WHEN** walker 走到 test-execution 相位且全部 suite 通过、覆盖率达阈值
- **THEN** 零 WorkerAgent 会话发起（该步 run 节点行 `session_id` 为空、无 provenance `source_ref` 为 `<change-id>/test-execution/<role>/<attempt>` 的会话记录），机械 checklist 代写 `phase_log` 落账 pass，相位推进

#### Scenario: runner 显式失败停给用户

- **WHEN** runner 以 `Err` 收场（测试程序不可达 / 配置声明不支持框架）
- **THEN** 图上 TestExecution 节点呈失败态（与 executor 会话失败同等可观测），run 不静默越过该节点、不产出部分结论

#### Scenario: 零会话面不因参照物退役而放宽

- **WHEN** 审查 test-execution 收敛点的会话发起面
- **THEN** 全档结论（pass / fail / error / `Err` 收场）均零 WorkerAgent 会话，相位序取自 `TEST_EXECUTION_STEPS` 静态表
- **AND** 无「对齐插件工作流相位语义」类外部参照断言或注释（参照物已删除）

### Requirement: 框架矩阵与显式报错

Test-execution SHALL 支持 jest / vitest / vite-plus（istanbul 族：`coverage-summary.json` 覆盖 + `--reporter=json` 结果报告）/ rust（单条 `cargo llvm-cov nextest …` 同产 JUnit 结果与覆盖率，见「rust suite 单构建（一条命令同产结果与覆盖率）」）/ node-test（`--test-reporter=spec` 文本结果）五框架的探测与执行；解析器 SHALL 为 node-test 文本分支（`parse_spec_report`）、rust JUnit 分支（`parse_junit`）与 istanbul 结果报告分支（`parse_istanbul_results`：`testResults[].assertionResults[]` → 用例行，`fullName` 保层级、`duration` 已为毫秒、`failureMessages[]` 首行拆 `错误类型: 消息`）。tests[] 声明 bun / go / pytest suite 时 runner SHALL 显式 `Err`（框架不被支持），MUST NOT 静默跳过该 suite；go-parser / coverage-py 不移植。

#### Scenario: 五框架探测产出 plan

- **WHEN** tests[] 声明五框架 suite（含 includes / excludes glob）
- **THEN** detect 逐 suite 产出 plan entry（root / cwd / id / files），排除过滤生效

#### Scenario: 不支持框架显式报错

- **WHEN** tests[] 声明 `framework: bun`（或 go / pytest）
- **THEN** runner 显式 `Err` 指明框架不被支持，不产出部分结论、不静默跳过

### Requirement: 执行链与报告落盘

执行链 SHALL 依序：detect（config tests[] + glob → plan entries）→ 完整性校验（字段 / 计数 / conclusion 一致性 checklist）→ 复用门 → 逐 suite 命令模板展开（`{results_file}` / `{report_dir}` / `{config_args}` / `{files}`）→ **展开长度预算裁决**（超平台预算 → 安全降级或环境归因，见「命令展开长度预算与安全降级」）→ spawn（超时 + 输出捕获）→ 报告写盘 → 聚合（**逐 suite 布尔归并 → conclusion**，见 desktop-checks-domain「汇总结论布尔归并与报告瘦身」）→ 诊断 findings。报告 SHALL 恒落 change 报告目录（`summary.json` + 逐 suite 子报告；路径经 foundation layout 推导，desktop 产品源码零磁盘路径字面量）；报告 MUST NOT 登记 file inventory / artifacts registry（MVP 口径）。突变面 SHALL 由独立 MutationTest 门禁步承载（见「MutationTest 确定性门禁步与时序」与 desktop-mutation-testing）：TestExecution 执行链不产突变结果；summary MUST NOT 携 `mutation` 位——突变结论的唯一载体是 `MutationTest` 步载荷（`conclusion` / `score` / `threshold` / `counts`）与机械 checklist 第三槽（见 desktop-mutation-testing「score 口径与逐 suite 阈值判定」与「机械 checklist 双槽与 evidence 三态」）。同样地 summary MUST NOT 携 `coverage` 位：覆盖率判定唯一在子报告层（逐 suite），跨 suite 只做布尔归并。

#### Scenario: 全链绿跑落盘

- **WHEN** 全部 suite 执行成功且覆盖率达阈值
- **THEN** summary.json 与逐 suite 子报告落 change 报告目录，聚合 conclusion=pass，机械 checklist 可静态判定

#### Scenario: 报告路径经 layout 推导

- **WHEN** runner 写盘且对 desktop 产品源码做命名隔离扫描
- **THEN** 报告目录取自 foundation layout 推导（`reports/test` 挂 change 目录），零硬编码磁盘路径字面量，双禁令扫描通过

#### Scenario: 突变面独立步承载

- **WHEN** TestExecution 全链绿跑完成进入 MutationTest
- **THEN** TestExecution 产出不含突变结果、summary 无 `mutation` 位；MutationTest 的 score / threshold / counts 只在步载荷与机械 checklist evidence 呈现，两步报告各落其位

#### Scenario: 展开预算裁决先于 spawn

- **WHEN** 某 suite 的 `{files}` 展开后命令串超平台预算
- **THEN** 该 suite 在 spawn **之前**被裁决为「安全降级」或「环境归因」两种结局之一，MUST NOT 以未经裁决的超长命令串直接 spawn；其余 suite 的链路步序零变

### Requirement: 覆盖率判定范围收敛到 suite 配置锚点

test-execution 门禁 SHALL 按**本 suite 工程锚点**（`tests[].root`）判定覆盖率，而不是测试框架配置的全域采集面（jest `collectCoverageFrom` / vitest `coverage.include` 可能覆盖整个工程，与阈值组合出结构性不可达的门限）。范围来源 MUST 只取工作区配置本身——MUST NOT 读取 `test-design.md` 等工作流文档、MUST NOT 新增 config 键、MUST NOT 修改项目测试配置或改写五框架命令模板（采集命令零变）。

判定语义：

- **istanbul 族按 root 重算**：仅 jest / vitest / vite-plus 的覆盖工件携带逐文件三维计数。累加项目相对路径落于 `tests[].root` 之下的命中文件 `covered / total`（lines / branches / functions）得 scoped measured，以该值判达阈；命中按路径段边界匹配（`app2` 不命中 `app`），分母为零的维度为 null（沿用 null 感知跳过）。
- **全工程锚与回落**：suite root 为 `.` / 空（锚定全工程）、root 内无任何逐文件计数条目、或非 istanbul 族（llvm-cov 逐文件工件不携分支 / 函数计数、node-test 无逐文件计数）时 SHALL 保留框架全域实测——initialize 基线检查与 `root: "."` 的工程零行为变化。
- **报告面**：`source_files` 保持工件全量保真，不收窄；覆盖率数值的唯一判定面仍是子报告 `coverage` 块（scoped measured + 重算 pass）。
- **复用门输入**：`tests[].root` 属工作区配置，config 已在复用门扫描根内——root / 阈值变更自动失效重跑。
- **生效边界**：root 必须比框架采集面更窄才产生收窄；`root` 等于框架采集面时判定数值与全域一致（需要模块级门禁时按模块 / 包粒度拆分 suite）。

#### Scenario: root 窄于框架采集面时按 root 判定

- **WHEN** jest `collectCoverageFrom` 采集 `client/app` 全域，而 suite 配置 `root: "client/app/modules/mod"`
- **THEN** 子报告 `coverage.measured` 仅由 `client/app/modules/mod` 下文件的逐文件计数重算（如 39/40 分支 → 97.5%），按 suite 阈值判定；root 外文件不参与门禁

#### Scenario: 全工程锚回落全域

- **WHEN** suite 配置 `root: "."`（或空），或 root 内无任何覆盖条目
- **THEN** 保留框架全域实测与既有判定，零行为变化

#### Scenario: 非 istanbul 工件保持全域

- **WHEN** suite 为 rust（llvm-cov）或 node-test
- **THEN** 逐文件工件不携三维计数，保留框架全域实测；判定口径零变化

### Requirement: 复用门幂等

复用门 SHALL 以上次结论与输入新鲜度共同判定：仅当上次 `conclusion = Pass` **且**输入未变（mtime 递归比较）时复用上次 summary（零 spawn 零重跑、结论照旧）；`conclusion = Fail` / `Error` 一律不复用——失败结果不缓存，下一轮必须重新执行才能反映修复或波动。输入变化 SHALL 失效并全量重跑。复用门是 test-execution 相位自动化的幂等前提——**成功结果**的自动触发 MUST NOT 演变为反复全量跑。

#### Scenario: 输入未变且上次通过复用

- **WHEN** 同一 change 连续两次进入 test-execution 相位、工作区输入未变且上次 `conclusion = Pass`
- **THEN** 第二次复用上次 summary，零测试进程 spawn，结论一致

#### Scenario: 失败结果不复用

- **WHEN** 上次 summary 的 `conclusion` 为 `Fail`（含覆盖率缺失判红）或 `Error`，且输入未变
- **THEN** 复用门失效，全量重跑并重写 summary；MUST NOT 以旧 fail / error 结论顶替执行

#### Scenario: 输入变化失效重跑

- **WHEN** 上次报告之后任一输入文件 mtime 更新
- **THEN** 复用门失效，全量重跑产出新 summary 与新结论

### Requirement: 失败即升格交决策（零 agent 修复）

test-execution 相位两步（TestExecution / MutationTest）结论 fail / error 时 walker SHALL 立即以固定三段升格相位 fail：桌面代写一条 fail checklist（`phase_log` 落账）→ 截断本相位余下步（`StepFlow::Upgraded`）→ 回 `phase_next` 进决策分叉。升格全程 MUST NOT 发起任何 WorkerAgent 会话（不注入修复、不续注会话、不自走重跑循环），裁决权 SHALL 交回决策 agent（backtrack / stop / ask）。升格落账的 `report` SHALL 携完整失败明细（test-execution = `findings_detail`，上限 `MAX_REPORT_CHARS = 2000` 字符；原反馈边修复 prompt 的明细面转喂决策信息面），evidence SHALL 携诊断摘要（`diagnose_brief` 口径）与报告目录（`report_dir`）——决策 agent 据此判根因并可自行 `read` 报告文件取全量。fail 条目 MUST NOT 携 executor / evaluator 会话槽位（本相位零会话；决策会话槽位由 `decision-log` 单独挂账）。runner 以 `Err` 收场（环境 / 配置 / 写盘问题）SHALL 仍按「test-execution 确定性门禁步与绿跑零 agent」的 Terminal 语义停给用户，MUST NOT 升格进决策（环境问题不该由决策 agent 裁决）。

升格路径的落账形态 SHALL 与相位收口共用同一落账入口（`settle_phase(PhaseSettle::Fail(PhaseFail { item, report, evidence, executor_session }))`，见 desktop-change-orchestration「相位入口与收口内化（计划图仅含真实步）」）：升格时由门禁执行体以 `Fail` 形态落账、不走 `Pass` 的机械 checklist 三分流；相位正常 pass 收口时走 `Pass` 形态。落账产物（`PhaseRecord` + `ChecklistItemRecord`）形状与既有逐字一致。

#### Scenario: 首败即升格零会话

- **WHEN** test-execution 相位首次执行且 runner 结论 `conclusion=Fail`（或 `Error`）
- **THEN** 零 `WorkerRole::Executor` / `WorkerRole::Evaluator` 请求、恰一条 `verdict=Fail` PhaseRecord（`executor` / `evaluator` / `decision` 三槽位均 None）、`TestExecution` 节点呈失败态、余下步（MutationTest）不执行、`drive` 的 `PhaseSettle::Pass` 收口零调用（fail 已由门禁执行体经 `PhaseSettle::Fail` 落账）；run 回 `phase_next` 进决策分叉

#### Scenario: 升格落账的 report 与 evidence 分工

- **WHEN** runner 产出超 200 字的 findings 明细后升格
- **THEN** fail 条目 `report` 携完整明细文本（≤2000 字符，超长按上限截断并留省略号），`checklist` 恰一条 `pass=false`、evidence 为 `diagnose_brief` 摘要 + 报告目录路径；决策 prompt 的「失败相位报告」段取该 `report`

#### Scenario: 同相位每次失败各自升格

- **WHEN** 决策 backtrack 回前置相位、修复后再次进入 test-execution 且再次 fail
- **THEN** 新落一条 fail 条目（无决策槽位），照常升格并触发一次新的决策分叉（幂等闸只作用于单条目：已挂决策会话的条目不再重复分叉）

### Requirement: 步骤可观测与最小载荷

`ChangeStepKind::TestExecution` 与 `ChangeStepKind::MutationTest` SHALL 入步词汇封闭集（18→19，`mutation_test` 线词 1:1 全映射），门禁步状态经 `RunUpdate::Step` 上图（前端流程视图现有步骤渲染直接吃，零渲染改动）；IPC 类型随 bindings 再生成出线。`ToolStepOutput::TestExecution` 载荷面 SHALL 为 conclusion + 计数 + 诊断摘要 + 明细文本 + 报告路径：摘要面服务步状态 detail（`diagnose_brief` 口径截断），明细面服务升格 fail 条目的 `report`（有界装配、pass 态恒空串；原反馈边修复 prompt 的消费点退役后转喂决策信息面）。`ToolStepOutput::MutationTest` 载荷面 SHALL 为 conclusion + score / threshold + 计数 + 报告路径清单 + 反馈文本（结论摘要式，升格时同样转喂 `report`）。载荷 SHALL 零 Serialize 不进 IPC——明细文本 MUST NOT 经 bindings / `RunUpdate` 出线，只在进程内消费；全量 findings / 突变明细留报告文件，MUST NOT 经 IPC 面全量透传。

#### Scenario: 步骤上图零渲染改动

- **WHEN** 门禁步状态变化且 bindings 再生成
- **THEN** `RunUpdate::Step` 携 testExecution / mutationTest 步词汇流出，前端流程视图以既有步骤渲染直接消费

#### Scenario: 载荷双面各司其职

- **WHEN** 审查 `ToolStepOutput::TestExecution` 载荷
- **THEN** 无结构化 findings 全量数组字段：摘要面（`findings_brief`）走步 detail，明细面（`findings_detail`，有界文本）走升格 fail 条目的 `report`（供决策 prompt 的失败报告段）；两者均不进 bindings / IPC，全量以报告文件为权威（`report_dir` 定位）

### Requirement: 双实现对拍黄金语料

报告 schema 与聚合判定 SHALL 以**已固化 Rust 实现 + corpus 金样**为权威：`core/checks` 的解析与聚合实现为唯一权威源，`core/checks/tests/golden`（及 `tests/fixtures` 的 summary.json / report.json 真实样本）为冻结金样；原对齐源（CLI zod schema）已随插件退役删除，MUST NOT 再作为对齐目标或断言依据。金样对拍 SHALL 拦住实现漂移——金样变更必须经显式重写流程（与 `core/workflow` corpus golden 同款纪律），MUST NOT 以 `--force` / 全量重生成方式静默吞掉差异。

本变更（汇总层取消）是金样的**首次非零 diff 演进**，范围 SHALL 逐份可核：summary 面删 `coverage` / `mutation` 两键后，四份含 summary 面的 golden（`green-istanbul` / `green-llvm-cov` / `green-node-test` / `red-run`）的 `computedCoverage` 投影整块退役（`corpus_golden_test.rs` 的 `aggregate_coverage` 导入、投影段与三条 `computedCoverage.*` 断言一并退役），另四份（`mutation-block` / `unknown-fields` / `corrupt-invalid-json` / `corrupt-missing-required`）MUST 零 diff。重写 SHALL 逐份确认「预期差异 = 仅该键消失」，MUST NOT 顺手接受其他字段漂移。

#### Scenario: corpus 对拍拦截漂移

- **WHEN** 以真实 fixtures 驱动 `core/checks` 解析与聚合
- **THEN** 字段 / 计数 / conclusion 与金样逐项一致；实现语义漂移被测试显式指认（差异须以显式金样重写 + spec delta 提出）

#### Scenario: 权威源单点

- **WHEN** 审查 corpus 测试的权威断言来源
- **THEN** 权威只指向 `core/checks` 实现与 `tests/golden` 金样；无「与 CLI 实现一致 / 以 zod schema 为权威」类残留断言（参照物已删除）

#### Scenario: 金样演进范围可核

- **WHEN** 以 `DESKTOP_GOLDEN_REWRITE=1` 重写并 review `git diff` 于 `tests/golden/`
- **THEN** 恰四份含 summary 面的 golden 发生差异，且差异仅为 `computedCoverage` 键消失；另四份零 diff；`corpus_golden_test.rs` 无 `aggregate_coverage` 残留引用

### Requirement: V1 范围与边界留痕

以下边界 SHALL 作为 V1 显式限制留痕（后续切片偿还，不由实现隐式吸收）：

1. **mutation 已移植（本变更偿还）**：突变由独立 MutationTest 步承载（js=Stryker / rust=cargo-mutants，见 desktop-mutation-testing）；summary 无 `mutation` 位（突变结论由该步载荷与机械 checklist 第三槽承载），「未跑 / diff 空跳过不判 fail」的观察期语义不收紧——观察结果后再决定是否升格 error。
2. **agent 修复能力不进本期**：修阻塞错误（Step1b）与根因唯一性裁决（T4）不实现——红跑以 findings 摘要 + 报告呈现升格相位 fail，根因裁决交决策 agent（本变更进一步明确：相位内零修复会话）。
3. **net-zero 去噪不适用**：突变范围 = change 编辑集（`git diff HEAD` + untracked，`change_edit_set` 单点）；清单反推与 net-zero 去噪（CLI 先例）不移植——diff 面天然无「与 HEAD 同内容」噪音。
4. **无-change 场景不实现**：CLI `<root>/reports/test/` 分支桌面不实现（恒有 change）。
5. **报告不进 file inventory**：不做 artifacts registry 登记。

#### Scenario: 留痕可考

- **WHEN** 查阅本 spec
- **THEN** 五条边界均可考（含 null 观察期与「相位内零修复会话、根因交决策」的明知接受），后续变更无需重新论证是否知情

### Requirement: 输出记录为脚本真实输出

test-execution 的输出记录 SHALL 由 summary JSON 重序列化改为**脚本真实输出**：runner 捕获的 `stdout_bytes + stderr_bytes` 合并流（不加 `2>&1`——`2>&1` 会让 stderr（编译错误 / 人读报告）与 stdout 交错，破坏「`output` = stdout 前缀 + stderr 后缀」的确定性顺序。rust 档模板 `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"` 已把结果工件（JUnit XML）与覆盖率工件都做成**文件产物**，stdout 无承载，故 record 内容以 stderr 为主）。`PlanExecution` SHALL 增 `output` 字段承载该合并流（当前 stdout_bytes / stderr_bytes 是局部变量、只进 error 尾部）；`mod.rs` 聚合各 suite `output` 按 plan 序（字典序稳定）拼接，经运行中记录链（`LiveExec::begin` → 逐 plan `write_command` → `commit(&merged)`，同 id 收口——见 desktop-checks-domain「输出记录收敛到 infra/exec」与 desktop-exec-runtime「运行中实时输出记录与增量回查」）落单一 `.log` 并回填 `exec_id`；`record_exec_output` 的等价语义（单一 `.log`、零截断零改写、同锚槽位派生）由该链的 `begin + commit` 保持。全量结构化报告（`summary.json` + 逐 suite 子报告）仍留 report_dir 子树，各框架 report 工件各自为政，MUST NOT 强行统一各框架脚本输出格式。

**命令 sidecar（本变更新增，元数据面）**：每个 plan 展开命令后、spawn 之前 SHALL 把 `=== plan {id} · {framework} ===
{展开后的命令}` 追加进同 id 的 `<exec_id>.cmd`（纯文本，与 `.log` 同目录）——命令文本**不进** `.log`（`.log` 的内容口径仍是「脚本真实输出 + plan 分隔头」，零变化），也 MUST NOT 进 `SubReport` / `summary`。写入失败 SHALL 静默降级（面板呈「命令未记录」，不阻断执行）。

**plan 分隔头（既有，元数据面）**：`mod.rs` 聚合时 SHALL 在每个**已执行** plan 的 `output` 之前写入一行
`=== plan {id} ({framework}) · files={n} · argv={len} 字符 ===`（plan 序稳定、以换行起手与收尾）；该 plan 发生 `{files}` 省略降级时 SHALL 紧随一行 `[argv] {降级说明}`（展开长度 / 平台预算 / 文件数 / 已降级为框架自发现）。分隔头与 `[argv]` 行为**记录元数据**，MUST NOT 被视为脚本输出，故不与本条首句「内容为脚本真实输出」冲突：去掉这些行后，记录正文 MUST 与各 suite 脚本输出逐字节一致、按 plan 序保序。零 plan 执行的复用分支记录仍为空。降级说明 MUST NOT 进入 `SubReport.findings` / `summary.findings`（`collect_problems` 会把「`failed == 0` 且 findings 非空」判成 `execution_error`，绿跑降级会因此翻红——信息面单点在本条记录头）。

#### Scenario: rust 套件不加 2>&1

- **WHEN** test-execution 执行 rust 套件（模板为单条 `cargo llvm-cov nextest … -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`）
- **THEN** spawn 不施加 `2>&1`；record 内容为 stderr（人读 PASS/Summary 行与编译错误面），`junit.xml` 与 `coverage-summary.json` 由 nextest / llvm-cov 直接写进报告树（不经 stdout），不强行 tee

#### Scenario: 各 suite 输出按 plan 序聚合

- **WHEN** 一次 test-execution 含多个 suite（如 jest 与 rust），各 suite 脚本分别产出 stdout / stderr
- **THEN** record 落单一 `.log`，内容为各 suite 合并输出按 plan 序拼接（每段前有该 plan 的分隔头）；`exec::read_exec_output` 回查内容（命令面经 `exec_output_path` + `read_file`）在去掉分隔头与 `[argv]` 行后与脚本真实输出逐字节一致，MUST NOT 是 summary JSON 重序列化

#### Scenario: 结构化报告仍为全量权威

- **WHEN** record 改为脚本输出后 fail / error 收场
- **THEN** `summary.json` 与逐 suite 子报告仍落 report_dir 子树（全量结构化结论权威），`findings_detail` / 报告目录兜底语义不变，record 只作人工回查的终端还原

#### Scenario: 分隔头消歧与留痕

- **WHEN** 一次执行含 vp / rust 两 plan，其中 vp plan 展开后被降级
- **THEN** record 中两段输出各以自身 plan 头起手（`=== plan … · files=N · argv=M 字符 ===`），降级 plan 头后紧跟 `[argv]` 行；人工回查无需反推模板即可判定「哪段输出属于哪个 plan」「哪个 plan 发生过降级」

#### Scenario: 空输出多 plan 仍有头

- **WHEN** 各 plan 脚本未产出任何 stdout / stderr（如程序未拉起即被拒绝）
- **THEN** record 内容为各 plan 的分隔头序列（非空、plan 序稳定），仍可经 `exec_id` 回查；零 plan 执行的复用分支记录仍为空串

#### Scenario: 逐 plan 命令落 sidecar 而不进 log

- **WHEN** 一次 test-execution 含 rust 与 vite-plus 两 suite，两 plan 均 spawn
- **THEN** `<exec_id>.cmd` 含两段（各以 `=== plan <id> · <framework> ===` 起手并紧随该 plan 展开后的命令）；`.log` 不含命令文本（内容仍是脚本真实输出 + plan 分隔头），去掉头行后与脚本输出逐字节一致的口径不变

#### Scenario: 运行中即可读且同 id 收口

- **WHEN** 多 plan 执行中读取 `<exec_id>.log`，与执行结束后再读并比对 `TestExecutionOutcome.exec_id`
- **THEN** 运行中读到迄今已写字节（连续读单调增长）；终态覆盖为 `merged_output` 且 `exec_id` 与运行中同一 id（不另铸新 id）

#### Scenario: 复用门零 spawn 仍回填引用

- **WHEN** 复用门命中（既有 summary 齐整、输入未变且上次 `conclusion = Pass`），本次零 spawn
- **THEN** 仍产生一条 `.log` 记录（空内容）并回填 `exec_id`；`<exec_id>.cmd` 可为缺省（无命令可记 ⇒ 面板呈「命令未记录」），零 spawn 语义不变

### Requirement: MutationTest 确定性门禁步与时序

Walker SHALL 在 test-execution 相位以独立 MutationTest 门禁步（`ToolCommand::MutationTest`，经 `MutationRunner` port 由 checks 边界 infra 实现）承接突变测试，步序列为 `TestExecution → MutationTest`（开相与相位收口由相位机固定动作承载，不计入 `steps`，见 desktop-change-orchestration「相位入口与收口内化（计划图仅含真实步）」）：TestExecution 结论 pass（测试 / 覆盖率修绿）后才执行 MutationTest——「修复后再执行突变」由 walker 顺序执行天然保证；TestExecution fail / error 首败即升格（见「失败即升格交决策（零 agent 修复）」），相位内 MUST NOT 修复重入，只有决策 backtrack 重入并真重跑（失败结果不进入复用门，重入必重跑）后才可能走到 MutationTest。MutationTest 绿跑零 WorkerAgent 会话；结论 pass 时相位以机械 checklist 由相位收口落账（verdict=pass）推进；中断（段执行 error / 超时）与未达标两时点均以升格收场（失败步 `on_fail=Escalate`，零会话，见 desktop-mutation-testing「失败升格交决策（报告指引式信息面）」）。runner 以 `Err` 收场（突变程序不可达 / 配置不支持 / 写盘失败）SHALL 停给用户（显式失败，与 WorkerAgent 失败同等呈现）。MutationTest 载荷 `ToolStepOutput::MutationTest` SHALL 为 conclusion + score / threshold + 计数 + 报告路径清单 + 反馈文本，载荷零 Serialize 不进 IPC（与 TestExecution 同式）；`ChangeStepKind::MutationTest` SHALL 入步词汇封闭集（18→19），经 `RunUpdate::Step` 上图（前端流程视图现有步骤渲染直接吃，零渲染改动）。

#### Scenario: 绿后才跑突变

- **WHEN** TestExecution 首次 fail（升格交决策）后经决策 backtrack 修复重入并 pass，walker 走到 MutationTest
- **THEN** MutationTest 在 TestExecution pass 后才执行（决策等待与修复期零突变 spawn）；MutationTest 节点随 `RunUpdate::Step` 上图；重入的 TestExecution 节点为独立 attempt / `instance_no`

#### Scenario: runner 显式失败停给用户

- **WHEN** cargo-mutants / 本地 Stryker 入口（`node`）不可达或配置不支持
- **THEN** runner 显式 `Err`，图上 MutationTest 节点呈失败态，run 不静默越过、不产出部分结论

#### Scenario: 相位内两节点无辅助步

- **WHEN** test-execution 相位一次绿跑收口后查询执行图
- **THEN** 该相位恰两个 step 节点（`TestExecution` / `MutationTest`）+ 串行 forward 边；无 `phaseStart` / `phaseLog` 节点，相位落账体现为 `PhaseRecord`（机械 checklist）与 `active_phase` 清位

### Requirement: 机械 checklist 双槽与 evidence 三态

相位收口的机械 checklist 产物面 SHALL 挂 `test_outcome` + `mutation_outcome` 双槽（两步结论独立成槽）。机械 checklist 第 3 条「突变缺失自动通过」判定语义 SHALL 保留（未跑 / 跳过观察期不收紧），但 evidence SHALL 区分三态：「跑过且达标（score / threshold）/ diff 空跳过（突变面为空）/ null（未跑）」。`mutation_outcome` 槽缺省 SHALL 保持合法（diff 空跳过 / 未跑场景不判 fail）——该槽取自 MutationTest 步载荷，与 summary 位无关（summary 已无 `mutation` 位）。机械 checklist 的构造与落账由相位收口动作承载（`settle_phase` 的三分流之一），MUST NOT 依赖任何计划步节点。

#### Scenario: 三态 evidence 落账

- **WHEN** MutationTest 跑过且达标后相位收口代写机械 checklist
- **THEN** 第 3 条 pass、evidence 为「跑过且达标（score X ≥ threshold Y）」形态；diff 空跳过场景 evidence 为「diff 空跳过」、null 场景为「null（未跑）」，三态可辨

#### Scenario: null 合法不判 fail

- **WHEN** 突变面为空（change 编辑集不含可突变文件）或 MutationTest 未执行
- **THEN** `mutation_outcome` 槽为空，机械 checklist 第 3 条 pass（观察期语义不变），相位照常推进

#### Scenario: 落账不依赖辅助步节点

- **WHEN** test-execution 相位绿跑后审查图节点与落账产物
- **THEN** 机械 checklist 由相位收口一次落账（`PhaseRecord` + 三条 `ChecklistItemRecord`）；图上零 `phase_log` 节点、零 `StepKind::PhaseLog` 审计行；结论与 evidence 内容与本变更前逐字一致

### Requirement: baseline 报告槽位与树隔离

initialize 相位（desktop-change-orchestration「initialize 基线检查相位执行体」）的 test-execution 基线检查 SHALL 与 run 内 test-execution 相位的报告**分树隔离**：基线检查的 summary 与逐 suite 子报告 SHALL 落该 change 目录的 `reports/baseline` 子树（路径经 foundation layout 的 baseline 变体单点推导，见 desktop-checks-domain「baseline 报告槽位参数化」），run 内 test-execution 相位报告仍恒落 `reports/test`（零改动）——两树零混居，MUST NOT 以 exec_id / 时间戳在同目录内区分。基线检查 MUST NOT 执行 mutation（initialize 步序列无 MutationTest 步；summary 已无 `mutation` 位，该位在 run 内相位报告中同样不复存在——突变结论只走 MutationTest 步载荷）。

复用门 SHALL 按报告树各自判定：`reports/baseline` 树自身的 summary 可在输入未变且上次结论为 `Pass` 时复用（失败结论不缓存；clean 后输入 mtime 推进自动失效、语义正确）；run 内 test-execution 相位步 MUST NOT 复用 baseline 树的 summary（决策：不做跨树复用红利），`reports/test` 树的复用门语义零改动。static-check 基线执行的输出记录（exec-outputs）SHALL 同锚落 baseline 树；`read_exec_output` 回查面 SHALL 覆盖 baseline 树（exec_id 跨树唯一，查找策略由 design 定稿——槽位参数或跨树查找，回查 MUST 可达）。基线检查结论 fail / error 时 SHALL NOT 走「失败即升格交决策（零 agent 修复）」的升格路径（initialize 语义：Terminal 停止 + Error / Fail 分文案，见 desktop-change-orchestration）——同一 TestExecution 步词在 initialize 表项为 `Terminal`、在 test-execution 表项为 `Escalate`，语义由表项声明承载。

#### Scenario: 基线报告落 baseline 树

- **WHEN** initialize 相位的 test-execution 基线检查执行完毕（绿或红）
- **THEN** summary.json 与逐 suite 子报告、exec-outputs 落 `openspec/changes/<name>/reports/baseline/` 子树（layout 单点推导）；run 内 test-execution 相位后续执行时其报告仍落 `reports/test`，两树互不串扰

#### Scenario: 跨树零复用

- **WHEN** initialize 基线检查全绿（baseline 树 summary=pass）后 run 推进至 test-execution 相位
- **THEN** 相位步照常全量执行（或依 `reports/test` 树自身复用门判定），MUST NOT 复用 baseline 树的 summary 零 spawn 跳过

#### Scenario: baseline 树自身复用与失效

- **WHEN** initialize 基线检查 Terminal 失败后再发起（Clean 步恢复基线）重跑基线检查，与 worktree 输入未变且上次 baseline summary 为 `Pass` 时重跑两种情形
- **THEN** 前者失败结果不缓存（且 Clean 可能触碰输入 mtime）→ 全量重跑；后者输入未变时复用 baseline 树上次 pass summary（零 spawn、结论一致）

#### Scenario: 基线回查可达

- **WHEN** 前端打开 initialize 相位 test-execution 节点的 stdout 面板（`outputRef` 回查）
- **THEN** `exec_output_path` 命中 baseline 树的 exec-outputs，`read_file` 读回脚本真实输出，miss 仍为 `None` 非错误

### Requirement: rust suite 单构建（一条命令同产结果与覆盖率）

Test-execution 的 rust 档 SHALL 以**单条命令**执行测试并采集覆盖率：注册表 shell 臂与 cmd 臂模板 SHALL 逐字同串，形如 `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`。结果工件 SHALL 为 nextest 的 **JUnit XML**（`profile.<name>.junit` 产物，`--no-fail-fast` 使红跑产出全量用例集）：runner SHALL 在 spawn 前把运行期配置写进 `{report_dir}/nextest.toml`——专属 profile `wps-desktop-gate`（`inherits = "default"`）、`junit.path` 为报告树内绝对路径、`report-skipped = "ignored"`（缺省 `none` 会把 `#[ignore]` 用例整条丢弃，使 skipped 计数失真）；配置 MUST NOT 落在仓库树，MUST NOT 复用 `profile.default`（避免与仓库自带 `.config/nextest.toml` 互相覆盖）。命令 SHALL 用 `-P`（nextest profile 短旗）而非 `--profile`（后者归 `cargo-llvm-cov` 的构建 profile）；JUnit 无命令行参数（`--junit-path` 不存在），故 MUST 经 `--tool-config-file` 注入。MUST NOT 使用 `--message-format libtest-json`——该格式受 `NEXTEST_EXPERIMENTAL_LIBTEST_JSON=1` 实验开关门禁，本档 MUST NOT 依赖任何 nextest 实验特性。runner MUST NOT 对展开后的命令串做任何拼装改写——rust 档 MUST NOT 残留 `; _X=$?; … ; exit $_X` 形态的退出码搬运、MUST NOT 残留 `&`（cmd 无条件顺序分隔符）链式分隔、MUST NOT 由 runner 侧插入结果重定向（JUnit 由 nextest 直接写文件，stdout 无承载）。suite 退出码 SHALL 直继承该单条命令的退出码（MUST NOT 被链中后段命令洗 0）：`cargo llvm-cov` 失败（测试红 / 覆盖率工件未产出 / 环境文件锁）即 suite 非零退出，经 `execution_error` 定型为 `conclusion=Error`——「覆盖率工件缺失而结论 pass」的假绿路径 MUST NOT 可达。结果工件 SHALL 由 `parse_junit` 单一读取（逐 `<testcase>` 产用例行：`<skipped>` → skipped、`<failure>` 或 `<error>` → failed、两者皆无 → passed；`time` 属性为秒，换算毫秒，skipped 用例不记耗时；名称按 `classname$name` 合成；失败面取 `<failure>` 正文并沿用 libtest 的 panic 定位行跳过口径，无正文形态（进程退出码类）退化为 `type` / `message` 属性），覆盖率工件 SHALL 由同一命令的 `--output-path` 落位，采集范围 SHALL 为 cargo workspace 全成员（`--workspace`）——结果工件与覆盖率工件 SHALL 由同一批用例产出，MUST NOT 出现「门禁判定的覆盖率数字来自与门禁测试集不同的一批用例」。test-execution 的 rust 档 MUST NOT 写 / 清 `target/debug`（llvm-cov 走 `target/llvm-cov-target`），跨相位（static-check 的 `cargo clippy` / `cargo run`）的 target 清理冲突 MUST NOT 由本相位引入。覆盖率口径与阈值 SHALL 与现行工作区配置一致：沿现网形态（不排除 `*_test.rs`）、阈值取 lines 85 / branches 75 / functions 80（`.dev-team/config.json` 两 suite 的现行 `coverage` 值），`--workspace` 带来的分母扩大由真件回归证据承接；口径收紧（排除 `*_test.rs`）MUST NOT 在本变更内发生；本 spec 的阈值数字与 `.dev-team/config.json` MUST NOT 分叉。

#### Scenario: 单条命令两臂同串

- **WHEN** 审查 rust 档注册表条目与 runner 展开结果
- **THEN** shell / cmd 模板逐字同串且为单条 `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`；命令串不含 `cargo test`、不含 ` & `、不含 `; _X=$?`、不含 `--message-format`、不含 `{results_file}`；runner 展开后的命令与模板展开逐字一致（零追加改写）；写出的 `nextest.toml` 含专属 profile、绝对 `junit.path` 与 `report-skipped = "ignored"`

#### Scenario: 退出码直继承不假绿

- **WHEN** `cargo llvm-cov` 因环境文件锁 / 覆盖率工件未产出以非零退出收场，而同批测试用例本身全绿
- **THEN** suite `exit_code` 非零 → summary `problems` 记 `execution_error`（携命令输出尾段）、`conclusion=Error`；MUST NOT 判 `pass`、MUST NOT 静默降级为「覆盖面无数据但通过」

#### Scenario: 覆盖率与结果同批用例产出

- **WHEN** rust 档真件执行完毕（工作区含 `crates/**` 多成员加根包）
- **THEN** `junit.xml` 的用例覆盖全 workspace 成员（子报告 `summary.total` 与 nextest 汇总的 `tests run` 同量级）、`coverage-summary.json` 覆盖文件数 ≥ 200（含 `crates/core` / `crates/infra` / `crates/tools` / `src-tauri/src`），二者由同一次命令产出；子报告 `source_files` 不再局限于根包 25 个文件

#### Scenario: 不触碰 target/debug

- **WHEN** 同一 run 内 static-check 相位与本相位先后执行（前者 `cargo clippy` / `cargo run` 写 `target/debug`）
- **THEN** 本相位对 `target/debug` 零写入零清理（覆盖率构建落 `target/llvm-cov-target`），跨相位 `failed to remove …\target\debug\deps\*.rcgu.o (os error 32)` 冲突形态不可达

#### Scenario: 阈值零调整达标与红跑覆盖缺失

- **WHEN** 真件回归聚合 summary，及测试红跑时 llvm-cov 不产覆盖率工件两种情形
- **THEN** 前者 lines / functions 均达阈值（实测 96.64 % / 90.22 %）、conclusion=pass；后者子报告 `coverage=null`，该 suite 覆盖判定按「采集缺席」判非通过（工件缺席即不可测，见 desktop-checks-domain「覆盖率采集完整性（缺测不假通过）」），结论仍由 `failed>0` / `execution_error` 定型为 fail / error——两情形均不产生假绿

#### Scenario: 阈值数字与工作区配置现行值一致

- **WHEN** 对照本 spec 的 rust 档阈值数字与 `.dev-team/config.json` 的 `tests[].coverage`
- **THEN** 前者为 lines 85 / branches 75 / functions 80，与后者的两 suite 值逐值相等；本 spec 的 rust 档阈值数字只有这一组（无第二组并存）；`.dev-team/config.json` 零 diff

### Requirement: 结果工件零用例即执行错误

结果工件解析 SHALL 区分三种成品形态：工件缺失、工件为空（零字节 / 纯空白）、工件在场但**产不出任何用例行**。三者 MUST NOT 落入 pass：

- 工件缺失 → `结果工件缺失: {name}`；
- 工件为空 → `结果工件为空: {name}`；
- 解析成功但用例集为空 → `结果工件零用例: {name}`；报告器侧完全读不出事件行（如纯噪声）时由解析器自身 `Err`（`不含任何事件行`）。

三条 finding 均进 `SubReport.findings` → `collect_problems` 判 `ExecutionError` → `conclusion=Error`。理由：工件在场而零用例是报告器参数漂移 / 写空 / 格式错配的强信号，与「真的没有用例」不可区分，此时判 pass 即假绿。三档解析器（rust JUnit / node-test spec / istanbul 报告）共用本守卫。

istanbul 族另有两条**文件级**归因，与零用例守卫共用 `findings` 通道但措辞不同（MUST NOT 混成「报告器写空」）：文件 `status == "failed"` 而 `assertionResults` 为空（转译失败 / 顶层抛错）→ `测试文件失败: {file}（{message 首行}）`；`numTotalTests` 与解析出的用例行数不一致 → `istanbul 结果计数漂移: numTotalTests = N，用例行 = M`。两者都表示「报告与读侧口径已不一致」，按保守方向由 `collect_problems` 定型为 `execution_error`（此时「全绿」的计数不可信）。

#### Scenario: 空工件与零用例分别定型

- **WHEN** rust 档命令退出 0，但 `junit.xml` 分别是零字节、只有空 `<testsuites/>` 汇总、只有无 `<testcase>` 的 `<testsuite>`、或纯噪声
- **THEN** 前两种退化为「结果工件为空」/「结果工件零用例」finding，纯噪声由 `parse_junit` 返回 `不含任何 testsuites / testcase 元素`；四种情形 `conclusion=Error`、`cases` 为空，MUST NOT 判 pass

#### Scenario: istanbul 文件级失败单列

- **WHEN** istanbul 族结果报告含一个转译失败文件（`assertionResults` 为空、`message` 非空）与一个正常文件
- **THEN** 正常文件的用例照常解析；转译失败文件产一条 `测试文件失败: {file}（{首行}）` finding，`summary.total` 只计解析出的用例行，MUST NOT 把该文件误报成零用例 / 报告器写空

#### Scenario: 正常事件流不受守卫误伤

- **WHEN** 结果工件含至少一条 `{"type":"test","event":"ok|failed|ignored"}` 事件
- **THEN** 解析产用例行、`error` 面为空，守卫不介入（`failed > 0` 由既有 `test_failure` 归因定型）

### Requirement: suite 执行超时预算与取消

test-execution suite 命令的执行 SHALL 经 `exec::run_shell`（见 desktop-exec-runtime），并把 suite 命令预算常量 `SUITE_COMMAND_TIMEOUT` 由 **600 s 提升到 1200 s**（取值口径：rust suite 实测 340–393 s 的约 3 倍余量；原 600 s 仅 1.7 倍，热态正常、冷态或多 change 并发即触线）。

- **瞬态重试**：suite 命令 SHALL 以 `RetryPolicy::transient()` 执行（见 desktop-exec-runtime「瞬态签名字典与有限重试策略」——构建产物被安全软件占用时的 `os error 32` / `failed to rename archive file` 等签名）——重试利用 cargo 增量进度自愈（已建成 crate 不重建，剩余待写文件递减）；`TimedOut` / `Cancelled` 零重试。
- **超时语义（本变更改判为执行面归因）**：`RunOutcome::TimedOut` SHALL 映射为 `fault = Some(RunFault::Environment("测试命令超时（1200 秒）强制终止"))`，`exit_code` 仍取 `EXIT_CODE_NO_STATUS`（`-1`）哨兵、`output` 为空；该 plan MUST NOT 记 `execution_error`（超时不是被测代码问题），summary MUST NOT 因此产 `conclusion = error` 的假失败归因；MUST NOT 因超时改判 pass。
- **瞬态耗尽**：重试耗尽且末次仍命中瞬态签名 → `fault = Some(RunFault::Environment(…))`（文本含占用者点名 / 被锁文件 / 已重试次数 / 处理指引）；该 plan MUST NOT 记 `execution_error`（同上，环境面不落「被测代码问题」归因）。
- **取消语义（本变更改判）**：`cancel: CancelFlag` 由 port 透传；`RunOutcome::Cancelled` SHALL 使 runner 以 `fault = Some(RunFault::Stopped)` 正常返回（MUST NOT 返回 `Err("执行已取消")`），MUST NOT 落为 suite 级 `execution_error`、MUST NOT 继续跑余下 plan。
- **`conclusion = Error` 收窄**：成因面 SHALL 仅限「结果工件解析失败 / harness 崩溃 / 框架探测失败 / 程序不可达及配置不支持（后者仍为 `Err`）」；超时与瞬态耗尽 MUST 由 fault 承载（fault 在位时 `conclusion` 值不参与门禁分派）。
- **合并流顺序零变**：`PlanExecution.output` 仍为「stdout 前缀 + stderr 后缀」；重试场景下 SHALL 为各次尝试按序拼接、每段前加分隔头 `===== attempt N/5 · exit=C · transient=<命中签名> =====`（审计不丢上下文）；MUST NOT 加 `2>&1`（会破坏「stdout 前缀 + stderr 后缀」的确定性顺序）。
- 私有管道排水助手（`read_all`）SHALL 随迁移退役，管道排水单点驻 `exec`。

#### Scenario: 超时预算常量锚定

- **WHEN** 审查 `runner.rs` 的 `SUITE_COMMAND_TIMEOUT`
- **THEN** 值为 1200 s，且单元测试以常量断言钉住（原「与 CLI `runCommand(cmd, cwd, 600000)` 同值」的锚定口径退役，改为「实测 340–393 s × 3 倍余量」）

#### Scenario: 超时入 fault 而不再落 execution_error

- **WHEN** suite 命令超过预算未退出
- **THEN** 该 plan 的 `exit_code == -1`、`output` 为空、`fault == Some(Environment(超时文案))`，`error` 面不含「被测代码」归因、summary 不记 `execution_error`；`TestExecutionOutcome.fault` 上抛，`conclusion` 值不构成门禁结论

#### Scenario: 瞬态耗尽入 fault

- **WHEN** 某 suite 命令连续 5 次以锁文本退出 1（重试耗尽）
- **THEN** `fault == Some(Environment(…))` 且文本含占用者点名与已重试次数；`PlanExecution.output` 含 5 段 attempt 分隔头的输出；summary 不记 `execution_error`

#### Scenario: 取消返回 fault 而非 Err

- **WHEN** 用户停止 run 期间 suite 命令正在执行
- **THEN** 执行体终止进程树并返回 `Cancelled`，runner 以 `fault = Some(Stopped)` 正常返回；MUST NOT 落为某 plan 的 `execution_error`，MUST NOT 继续跑余下 plan，MUST NOT 返回 `Err`

#### Scenario: 真红零变

- **WHEN** suite 命令以真实测试失败退出（输出无瞬态签名）
- **THEN** `attempts == 1`、`fault == None`、`conclusion == Fail`，既有 `execution_error` / 用例行解析链与升格路径逐字不变

#### Scenario: 合并流与工件解析不受影响

- **WHEN** rust 档模板把 stdout 重定向进结果工件、编译错误留在 stderr
- **THEN** `PlanExecution.output` 仍为 stdout + stderr 前后拼接（编译错误面进 record 可回查），结果工件解析仍只读 stdout 面；解析器零改动

### Requirement: 命令展开长度预算与安全降级

test-execution 的命令展开 SHALL 受平台命令行长度预算约束（「命令行超平台上限」不再由 shell 层拒绝来表达）：

- **预算常量**：Windows 臂 SHALL 取 `SHELL_LINE_BUDGET: usize = 7000`（字符口径，`chars().count()`）。Windows 壳为 Git Bash / PowerShell（CreateProcess 32767 字符上限），本值沿用 cmd 时代的保守值（壳前缀 + 引号转义放大 + 版本差异的余量）；扩额需重测壳前缀 / 转义与文件数口径，属独立变更。非 Windows 臂 SHALL 无预算（`line_budget() == None`）——`ARG_MAX` 为 2 MB 量级，MUST NOT 为它引入第二套降级语义。预算与 `SUITE_COMMAND_TIMEOUT` / `TESTEXEC_TOTAL_BUDGET` 同性质，为**代码常量**，MUST NOT 进 config schema。
- **判定时点与对象**：裁决 SHALL 在逐 suite 模板展开之后、程序可达性检查之前单点执行，判定对象为 `WithFiles` 展开后的命令串字符数；边界 MUST 为「`len <= 预算` 不降级 / `len > 预算` 进入降级或拒绝」。
- **三臂裁决**：

  | 展开长度 | 降级安全 | 结局 |
  |---|---|---|
  | `<= 预算` | — | 原样执行（命令与改造前逐字符一致，零降级痕迹） |
  | `> 预算` | 安全 | `OmitFiles` 重新展开后执行 + `argv_note` 留痕 |
  | `> 预算` | 不安全 | `RunFault::Environment(…)`（不 spawn） |
  | `OmitFiles` 展开后仍 `> 预算` | 任意 | `RunFault::Environment(…)`（降级无效，文案载原始与降级后两次长度） |

- **降级安全判据（集合相等，MUST NOT 模式文本比较）**：`TestPlan` SHALL 携 detect 期一次算定的 `omit_files_safe`——判据为「以该框架 `default_glob` + 同一剪枝管线（dot 目录 / 依赖与产物目录，**MUST NOT 施加 suite `excludes`**——框架自发现不认这套 excludes）枚举出的集合」**等于** `plan.files` 集合。`includes` 未设 / 与 `default_glob` 等价 → 相等（省略 `{files}` 跑的还是同一批）；`includes` 为真子集 → 不等 → MUST 拒绝降级；`excludes` 实际剔掉了某个文件 → 对照面仍含该文件 → 不等 → MUST 拒绝（保守：否则降级会跑出被 excludes 挡掉的文件）。MUST NOT 在 runner 侧二次自建 glob 枚举（方言与剪枝单点驻 `detect`）。
- **`OmitFiles` 展开语义**：`{files}` 占位符 SHALL 连其前导空白一并剥离（与 `{config_args}` 未注入时的既有语义对齐）；其余四个占位符（`{report_dir}` / `{results_file}` / `{coverage_file}` / `{config_args}`）逐字不变；模板不含 `{files}` 时（rust 档）两态展开 MUST 逐字相同。
- **环境归因**：拒绝降级时 runner SHALL 以 `fault = Some(RunFault::Environment(argv_budget_text(…)))` 正常返回（MUST NOT 返回 `Err`），该 plan MUST NOT 记 `execution_error`（命令行超限不是被测代码问题）、MUST NOT 写 summary / 子报告（半套报告不进复用门，沿既有 fault 收口）；walker 侧按既有「执行面归因 RunFault 与门禁步分派」收敛 `Terminal::failed`——MUST NOT 升格相位 fail、MUST NOT 进决策分叉、MUST NOT 发起 WorkerAgent 会话。文案三要点（定性 / 数字 / 动作）见 desktop-checks-domain「命令行超限归因文案单点装配」。
- **留痕**：`PlanExecution` SHALL 增 `argv_len: usize`（`WithFiles` 展开长度）与 `argv_note: Option<String>`（降级说明，文本由 `environment::argv_degrade_note(…)` 单点装配；未降级为 `None`），供 `mod.rs` 装配记录 plan 头（见「输出记录为脚本真实输出」）。降级说明 MUST NOT 进入 `SubReport.findings` / `summary.findings`——纯降级场景的 `conclusion` / `problems` MUST 零变化。
- **零扩面约束**：MUST NOT 传 glob 给框架（`vp` / `vitest` 位置参数不认 glob）、MUST NOT 写临时 `.cmd` / 响应文件、MUST NOT 走分块重跑（报告合并成本高于收益）、MUST NOT 改五框架模板文本、MUST NOT 加 `2>&1`。

#### Scenario: 预算边界两臂

- **WHEN** 展开长度恰等于预算，及恰为预算 + 1
- **THEN** 前者不降级（命令原样执行、`argv_note == None`），后者进入降级 / 拒绝裁决；边界口径由表驱动单元测试钉住（预算作纯函数入参，全平台可测）

#### Scenario: 未超预算零变化（本仓现状）

- **WHEN** 以收窄后的 `includes`（87 个测试文件）执行 vite-plus 档
- **THEN** 展开长度约 4527 字符 < 7000，命令串与改造前**逐字符一致**、无 `[argv]` 行、`argv_note == None`；record 头载实际长度（`argv=…`），结论与改造前一致

#### Scenario: 安全降级跑同一批且不翻红

- **WHEN** 展开长度超预算且 `omit_files_safe == true`（`includes` 等价 `default_glob`）
- **THEN** runner 以 `OmitFiles` 重新展开（`{files}` 与前导空白一并剥离）执行成功，`exit_code == 0`、`argv_note` 在场；`conclusion` 与 `problems` 零变化（绿跑仍绿）；record 中该 plan 头后跟 `[argv]` 行（长度 / 预算 / 文件数 / 已降级）

#### Scenario: 收窄集拒绝降级并显式报环境错误

- **WHEN** 展开长度超预算且 `omit_files_safe == false`（`includes` 为真子集）
- **THEN** 该 plan 不 spawn、`fault == Some(Environment(…))`、`error == None`；不写 summary / 子报告、`problems` 无 `execution_error`；文案含展开长度 / 平台预算 / 文件数与「收窄 includes 或拆分 suite」动作；walker 收敛 `Terminal::failed`（零 agent、零决策分叉）

#### Scenario: 降级无效仍拒绝

- **WHEN** `OmitFiles` 展开后长度仍超预算
- **THEN** 走与不安全臂相同的拒绝路径，文案附原始长度与降级后长度两个数字，MUST NOT 降级执行

#### Scenario: unix 臂零降级

- **WHEN** 在非 Windows 平台执行任意 suite（含超长展开）
- **THEN** `line_budget() == None`，裁决恒为原样执行，零降级零拒绝，行为与本变更前逐字一致

#### Scenario: 降级说明不污染结论

- **WHEN** 一次安全降级的绿跑完成报告写盘
- **THEN** `SubReport.findings` 与 `summary.findings` 均不含降级说明（findings 非空 + `failed == 0` 会被 `collect_problems` 判成 `execution_error`），`conclusion` 仍为 pass；说明只出现在输出记录的 plan 头

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/checks/src/testexec/mod.rs` | 记录生命周期与命令 sidecar | `execute()` 入口 `LiveExec::begin` → 上抛 `exec_id`（`on_output_ref`）→ 逐 plan spawn 前 `write_command` 追加一段 `=== plan <id> · <framework> ===` + 换行 + 展开命令 → `commit(&merged_output)`（`outcome` / `fault_outcome` / 复用门三分支同 id）；`.log` 内容口径零变（脚本真实输出 + plan 分隔头），命令文本只进 `.cmd` |
| `crates/infra/checks/src/testexec/scope.rs` | 覆盖率判定范围 | 以 `tests[].root` 为唯一范围锚点（只读工程配置，零工作流文档依赖）：istanbul 族对 root 内命中文件累加重算 measured / pass（路径段边界；root `.` / 无命中 / 非 istanbul 回落全域）；config 已在复用门输入内；零 config 键 / 模板改动 |
| `crates/infra/checks/src/testexec/runner.rs` | 只透传 sink | `execute_plan(plan, report_dir, cancel, live)` 把 `live` 交给 `run_shell`；MUST NOT 自持记录生命周期、MUST NOT 自写 `.cmd` |
| `crates/infra/exec/src/lib.rs` | 记录单点（跨域） | `LiveExec::{begin, write_command, commit}` 与 `read_exec_command_in`（见 desktop-exec-runtime / desktop-checks-domain）；本域零私有落盘分支 |
| `crates/core/orchestration/src/port.rs` | port 契约三件套 | `ToolCommand::TestExecution { change, … }` / `ToolStepOutput::TestExecution(载荷双面：摘要 + 明细文本)` / `TestExecutionRunner` port（W4：spawn 不进 core）；载荷类型定义于 port 本地 |
| `crates/core/orchestration/src/state.rs` | 步词汇扩展 | `ChangeStepKind::TestExecution` 入封闭集；`ChangeStepState` / `RunUpdate::Step` 形态不变（白名单式扩展） |
| `crates/core/orchestration/src/walker.rs` | 门禁步接入 | test-execution 相位收敛点执行 runner；`Escalate` 前置分支（零会话落账 → `StepFlow::Upgraded` → 回 `phase_next` 交决策），相位内零反馈边（原独立计数器与上限 5 预算删除） |
| `crates/core/checks`（aggregate / diagnose / reuse） | 纯层判定 | 聚合 conclusion、完整性校验 + 诊断树确定性分支、复用门结论 + mtime 判定；fixtures + corpus 黄金可测 |
| `crates/infra/checks/src/testexec/` | 进程执行 | detect（五框架注册表 + glob）/ runner（模板展开 + spawn + 超时 + 捕获）/ report（summary + 子报告写盘）；bun / go / pytest 显式 Err |
| `crates/core/foundation/src/layout/mod.rs` | 报告路径推导 | change 报告目录（reports/test）常量组扩展；命名隔离双禁令唯一触点纪律不变 |
| `src/types/generated/bindings.ts`（重导） | IPC 类型跟随 | ChangeStepKind 新变体出线；生成物随前置重导出更新，过期由提交前人工核对 |
| `crates/infra/checks/src/testexec/mod.rs` | 报告槽位参数化消费 | 报告目录经槽位（test 缺省 / baseline）派生；复用门按各自报告树判定（baseline 树内结论 + mtime 判定复用，跨树零复用）；聚合与诊断链零改动 |
| `crates/core/foundation/src/layout/mod.rs` | baseline 目录变体单点 | `reports/baseline` 后缀与 `reports/test` 同源派生（root / change 目录两变体）；零磁盘路径字面量扩散 |
| `crates/infra/exec/src/lib.rs` | 输出记录同锚 | `record_exec_output` / `read_exec_output`（库函数）按槽位锚定 exec-outputs；exec_id 跨树唯一，回查覆盖两树 |
| `crates/core/workflow/src/state.rs` | `OnFail` 变体面 | `OnFail::{ FeedbackLoop { limit }, Terminal, Escalate }`（`Escalate` 无载荷，语义 = 落账后交决策） |
| `crates/core/workflow/src/write/phase_table.rs` | 步声明单源 | `TEST_EXECUTION_STEPS` 两步 `on_fail = Some(OnFail::Escalate)`（零 agent、零反馈边） |
| `crates/core/orchestration/src/walker.rs`（`step_test_execution` / `step_mutation_test`） | 门禁步执行体 | 删 `loop { run_tool; run_worker }`；`Escalate` 前置分支（保留 `Terminal` 前置分支与 runner `Err → Terminal`）；零 WorkerAgent 请求 |
| `crates/core/orchestration/src/walker.rs`（升格落账） | 机械 fail 落账 | `report` = 完整明细（≤2000）、`checklist` 一条 `pass=false`、evidence = `diagnose_brief` + `report_dir`、三会话槽位 None |
| `crates/core/orchestration/src/port.rs` | 载荷语义（字段面不变） | `TestExecutionOutcome.findings_detail` / `MutationTestOutcome.feedback_text` 消费者由「反馈边修复 prompt」改为「升格 report」 |
| `crates/core/orchestration/src/decision.rs` + `prompt.rs` | 决策输入面 | `DecisionInput.fail_report: String`（取升格条目 report）；决策 prompt 增失败报告段与读报告文件指引 |
| `crates/infra/checks/src/testexec/detect.rs` | rust 档注册表模板单源 | `shell_template` / `cmd_template` 逐字同串 = `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`；注册表条目以 `results_format = ResultsFormat::JunitXml` 声明格式（`env` 字段随实验开关一并退役）；`coverage_format = LlvmCov`、工件名 `coverage-summary.json` / `junit.xml`；注释留痕「rust 档单条命令有意偏离 CLI 双段链」「JUnit 经配置注入，命令行无对应参数」 |
| `crates/infra/checks/src/testexec/runner.rs` | 进程执行（零注入） | 删 `applyResultsRedirect` 分支与 `native_output_file` 助手——命令串展开后零改写；spawn / 超时 / 输出捕获 / `PlanExecution.output` 合并流 / 工件解析面不变 |
| `crates/infra/checks/src/testexec/`（detect / runner / report） | 五框架注册表与执行链 | 其余四档模板（jest / vitest / vite-plus / node-test）零改动；`{report_dir}` / `{results_file}` / `{coverage_file}` / `{config_args}` / `{files}` 占位符语义零改动；`mod.rs` 报告组装与复用门零改动 |
| `crates/core/checks`（parser / aggregate） | 纯层判定 | `parse_junit`（JUnit XML → 用例行；`<skipped>` / `<failure>` / `<error>` 三态、秒→毫秒、`classname$name` 合成、根计数不符与零元素 `Err`）、`parse_llvm_cov` 逐文件条目、`coverage_meets_thresholds` 的 null 维度感知、`compute_overrides` 语义均不变——本变更只换工件产出方与格式，不换判定口径 |
| `crates/infra/checks/src/testexec/runner.rs` | suite 执行与归因 | `SUITE_COMMAND_TIMEOUT: Duration = 1200 s`；`execute_plan(plan, report_dir, cancel)` 经 `run_shell`（`timeout` / `cancel` / `retry = RetryPolicy::transient()`）；`TimedOut` / 瞬态耗尽 → `fault = Environment(…)`（不产 plan `execution_error`）；`Cancelled` → `fault = Stopped`；`PlanExecution { …, fault: Option<RunFault> }`；尝试分隔头拼接 |
| `crates/infra/checks/src/testexec/mod.rs` | runner port 实现 | `impl TestExecutionRunner for ProcessTestExecution`：`run(root, name, slot, cancel)` 签名加 `cancel: CancelFlag` 并透传 `execute_plan`；多 plan fault 聚合（`Stopped` 优先于 `Environment`）；`TestExecutionOutcome.fault`；`conclusion = Error` 成因面收窄 |
| `crates/core/orchestration/src/port.rs` | 载荷 | `TestExecutionOutcome { conclusion, total, passed, failed, skipped, findings_brief, findings_detail, report_dir, exec_id, fault: Option<RunFault> }` |
| `crates/core/orchestration/src/walker.rs` | 步分派 | fault 前置分支（见 desktop-change-orchestration「执行面归因 RunFault 与门禁步分派」）；`conclusion` 三分支仅在 `fault == None` 时命中 |
| `crates/core/orchestration/src/port.rs` | port 契约 | `TestExecutionRunner::run(&self, root: &str, name: &str, slot: ReportSlot, cancel: CancelFlag) -> BoxToolFuture` |
| `crates/core/checks` | 纯层 | 零改动（解析 / 聚合 / 复用门 / 阈值判定不变） |
| `crates/core/checks`（解析与聚合） | 报告语义权威 | 唯一权威源；金样（`tests/golden` + `tests/fixtures`）为冻结比对面 |
| `crates/core/checks/tests/corpus_golden_test.rs` | 金样对拍载体 | 头注释与断言语改为「已固化 Rust 实现 + corpus 金样」权威口径；行为零改 |
| `crates/core/checks/tests/fixtures/README.md` | 语料说明 | 去「CLI zod schema 形态」溯源措辞（语料本身原样保留，含旧路径样本） |
| `crates/infra/checks/src/testexec/runner.rs` | 预算裁决与展开 | `const CMD_LINE_BUDGET: usize = 7000`（`cfg(windows)`）+ `line_budget() -> Option<usize>`；`expand_template(template, report_dir, results_file, coverage_file, config_args, files, expand_mode: ExpandMode)`（`ExpandMode::{WithFiles, OmitFiles}`——`OmitFiles` 剥 `{files}` 前导空白，其余占位符同义）；纯函数 `decide_argv(...) -> ArgvDecision::{Keep{command}, Omit{command, note}, Reject{message}}`；`execute_plan` 在 `expand_template` 之后、`ensure_program_resolvable` 之前裁决；`PlanExecution { …, argv_len: usize, argv_note: Option<String> }` |
| `crates/infra/checks/src/testexec/detect.rs` | 降级安全判据 | `TestPlan.omit_files_safe: bool`——`default_glob` 集合（同一剪枝管线、**不施加 suite excludes**）== `plan.files` 集合；glob 方言与枚举逻辑零新增（复用 `detect_files` 既有函数） |
| `crates/infra/checks/src/testexec/mod.rs` | 记录头装配 | 逐 plan 写 `=== plan {id} ({framework}) · files={n} · argv={len} 字符 ===`（降级再补 `[argv] {note}`），plan 序稳定；复用分支（零 plan）零改动；`build_sub_report` MUST NOT 注入 `argv_note` 到 `findings` |
| `crates/infra/checks/src/testexec/runner.rs` | 归因出口 | 拒绝降级 → `fault = Some(RunFault::Environment(environment::argv_budget_text(…)))`，`error` 恒 `None`、工件解析跳过（沿既有 fault 早返分支） |
| `crates/core/workflow/src/write/phase_table.rs`（`TEST_EXECUTION_STEPS`） | 步序列收窄 | `TestExecution → MutationTest` 两步（删两端 `PhaseStart` / `PhaseLog`）；`on_fail=Escalate` 逐字不变；两表共用同一 static |
| `crates/core/orchestration/src/walker.rs`（`step_test_execution_escalate` / `step_mutation_test_escalate`） | 升格落账入口 | 改调 `settle_phase(PhaseSettle::Fail(PhaseFail { item, report, evidence, executor_session: None }))`（原 `step_test_execution_upgraded_phase_log` / `step_mutation_test_upgraded_phase_log` 退役）；report / evidence 装配文案逐字不变；随后 `StepFlow::Upgraded` |
| `crates/core/orchestration/src/walker.rs`（`settle_phase`） | 机械 checklist 落账 | `test_outcome` + `mutation_outcome` 双槽分支（`test_execution_phase_log_input` 逐字搬入）；三条目 pass、evidence 三态语义零变 |
| `crates/core/checks` / `crates/infra/checks`（**零改动**） | runner 面 | 三 runner 签名、报告槽位、`fault` 归因逐字不变 |

### Function: `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `build_summary_report` 调用点 | 改 | 去 `suites` 入参（该入参的唯一消费者 `aggregate_coverage` 已退役）；`build_sub_report` 的覆盖块判定（`coverage_meets_thresholds` + `suite_thresholds` 四档）**零改动**——它仍是「判定点在子报告层」的表达 |
| `coverage_brief` / `findings_detail` / `outcome` / `fault_outcome` | **零改动** | 逐 suite 覆盖对照、明细面与载荷装配仍从子报告 / summary 的计数与 problems 取数；载荷字段面零变化 |

### Function: `packages/desktop/src-tauri/crates/core/checks`（纯层）

| 项 | 变化 | 描述 |
|---|---|---|
| `aggregate.rs`（汇总组装 / 结论判定） | 改 | 计数求和 + 布尔归并；`determine_conclusion` 只读布尔（含「任一 suite 覆盖判定非通过」）；覆盖未达阈 / 采集缺席的问题条目逐 suite 产出（`framework` = 该 suite 框架）；加权 / override / 突变归并整链退役（清单见 desktop-checks-domain「聚合链退役清单与解析保真面保留」） |
| `diagnose.rs` | 改 | `check_integrity` ③ 以子报告布尔重算（①② 零改动）；`diagnose_findings` 4c 改读 `problems` 的 `CoverageFailure`、4d / 4f 退役、4a / 4b / 4e 逐字保留 |
| `model.rs` / `lib.rs` | 改 | `SummaryReport` 删 `coverage` / `mutation` 两字段；再导出收窄 |

### Test: corpus 金样

| 项 | 变化 | 描述 |
|---|---|---|
| `crates/core/checks/tests/corpus_golden_test.rs` | 改 | 删 `aggregate_coverage` 导入、`computedCoverage` 投影段与三条 `computedCoverage.*` 断言；其余投影（subReport / summary 的 conclusion / counts / integrity / diagnose）零改动 |
| `crates/core/checks/tests/golden/{green-istanbul,green-llvm-cov,green-node-test,red-run}.json` | 改 | `DESKTOP_GOLDEN_REWRITE=1` 显式重写，差异 = 仅 `computedCoverage` 键消失 |
| `crates/core/checks/tests/golden/{mutation-block,unknown-fields,corrupt-invalid-json,corrupt-missing-required}.json` | **零改动** | 无 summary 聚合面 |

### 模块增量：测试环节 prompt-only 第一批（test-phase-prompt-only-batch）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| （无代码模块；仅 spec 文本） | `openspec/specs/desktop-test-execution/spec.md` | rust 档阈值数字改现行值 lines 85 / branches 75 / functions 80（与 `.dev-team/config.json` 一致）；判定链、命令模板与 `.dev-team/config.json` 零改动 |
