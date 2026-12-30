# desktop-test-report-view Specification

## Purpose

定义 change 详情页「测试」页签：以 change 报告树（`reports/test`）中**最近一次** test-execution / mutation-test 的落盘结果为唯一数据源，逐 suite 呈现覆盖率判定与突变得分，并逐文件给出覆盖与突变计数。只读、零执行、零跨轮次历史聚合。

## Requirements

### Requirement: 页签挂载与取数时机

change 详情页右栏 SHALL 在「流程 / 架构」之外提供第三个并行页签「测试」（`TabsTrigger` 值 `tests`，缺省仍为 `flow`）。页签内容 SHALL 只在激活时挂载，首次激活发起一次取数；重取键 SHALL 由 detail 的 run 史中 `testExecution` / `mutationTest` 门禁步的 `(runId, phase, attempt, step, instanceNo, status, endedAt)` 派生——门禁步收口 / 新增 attempt 才重取。MUST NOT 随统一视图 `refreshTick`（会话与通知事件）逐条重读报告树。

#### Scenario: 未激活零取数

- **WHEN** 打开 change 详情页且停留在「流程」页签
- **THEN** 零 `get_change_test_report` 调用；切到「测试」页签恰发起一次

#### Scenario: 门禁步收口才重取

- **WHEN** 测试页签已挂载，随后 test-execution 或 mutation-test 步结束并触发详情重查
- **THEN** 重取键变化，页签发一次新取数；若只有聊天 / 通知事件变化而门禁步身份与收口时刻不变，MUST NOT 重取

#### Scenario: 页签切换卸载

- **WHEN** 从「测试」切回「流程」或「架构」
- **THEN** 测试页签组件卸载，其取数结果不再常驻

### Requirement: 数据源与空态语义

后端 SHALL 以 change id → db 记录 → `locate_change`（active 与 archive 两树）解析 change 目录，再经 `foundation::layout` 派生 `reports/test` 目录读取：`summary.json`（结论、计数、plans 索引）、逐 suite `report.json`（`coverage` 块与 `source_files[]`）、逐 suite `mutation/mutation.json`（总分）、逐 suite `mutation/mutation-seg-*.json`（逐文件原始报告）。MUST NOT 读 `reports/baseline`（initialize 基线检查不是 run 结果），MUST NOT 聚合跨轮次历史。

空态与错误 SHALL 分流：无报告目录 / 无 `summary.json` → `None`（页签呈「尚无测试执行报告」空态，非错误）；`summary.json` 非法或读失败 → `Err`（页签呈错误态）；单 suite `report.json` 缺失 / 损坏 → 该 suite 带 `error` 行内呈现，其余 suite 照常。

#### Scenario: 未跑过是空态

- **WHEN** change 目录下无 `reports/test/summary.json`
- **THEN** 命令回 `None`，页签呈「该 change 尚无测试执行报告」，不报错

#### Scenario: 单 suite 错误隔离

- **WHEN** `summary.json` 列两个 suite，其中一个缺 `report.json`
- **THEN** 该 suite 携 `error` 并在卡内行内呈现；另一 suite 的覆盖、用例与文件行照常返回

#### Scenario: 归档 change 可达

- **WHEN** change 已归档且报告树位于 archive 树的日期前缀目录下
- **THEN** 按 id 寻址仍命中并正常读取

### Requirement: 展示报告全量文件并按模块分组

文件行 SHALL 为 `plan.files` 全量并集（`source_files` ∪ 突变文件，执行根相对 POSIX，不做任何收窄）——active 与归档 change 同一口径，MUST NOT 按 change 编辑集过滤。后端读路径 MUST NOT 取编辑集：所有 change 的测试报告读取不调 `change_edit_set`（读路径零 git 写副作用），`FileTestReport` MUST NOT 携带 `changed` 字段（该列已退役）。文件行 SHALL 按**归属模块**分组呈现：组头为该文件的架构元素 FQN（最长前缀归属，读报告同一执行根的架构模型），组按 FQN 字典序、无主文件归末组「（未归属模块）」；架构模型不可读时 `module` 全部为 `null`，文件落「未归属模块」组，MUST NOT 因此隐藏文件。

页面 MUST NOT 出现「无法判定本次变更范围」提示与「· 仅本次变更」后缀（全量展示是常态，无「变更范围」概念）。筛选（路径子串 / 「仅有突变结果」）后 plans 过滤（有文件行或带 suite 错误）为空时 SHALL 呈空态且 MUST NOT 留空卡：无筛选（查询串为空且未勾选「仅有突变结果」）呈「报告中没有任何文件。」；有筛选呈「没有符合筛选条件的文件。」（testid `test-report-no-files`）。

#### Scenario: active change 同样全量并集

- **WHEN** active change 的报告含 10 个文件，本 change 编辑集只触及其中 2 个
- **THEN** 文件表呈现全部 10 行（不按编辑集过滤）；页面无「· 仅本次变更」后缀、无「无法判定本次变更范围」提示

#### Scenario: 所有 change 读路径零 git 写副作用

- **WHEN** 读取任意 change（active 或归档）的测试报告
- **THEN** 报告读取 MUST NOT 调用 `change_edit_set`；主仓 `.git/info/exclude` 零写入（读路径不触 git 写操作）

#### Scenario: 归档 change 全量并集可见

- **WHEN** change 已归档（记录 `worktree` / `exec_root` 均空）且报告树位于 archive 树的日期前缀目录下（样本：`source_files` 1579 行）
- **THEN** 报告读取 MUST NOT 调用 `change_edit_set`；文件表呈现 `plan.files` 全量并集（1579 行）；有突变数据的文件行（覆盖与突变得分并列）可见

#### Scenario: `changed` 字段退役

- **WHEN** 命令返回测试报告载荷
- **THEN** `plan.files[]` 无 `changed` 键（`FileTestReport` 只有 file / coverage / mutationScore / mutationCounts / module）；前端只按路径子串与「仅有突变结果」筛选

#### Scenario: 按模块分组

- **WHEN** 报告文件分属 `Backend.Core.Checks` 与 `Desktop.Views.Changes.Report` 两元素，另有一个无主文件
- **THEN** 文件表出两个模块组头（按 FQN 字典序）+ 末尾无主组，文件行各自归组

#### Scenario: 架构模型不可读不隐藏文件

- **WHEN** 报告同一执行根读不到架构模型（或模型诊断非空）
- **THEN** `module` 全部为 `null`，所有文件行落「（未归属模块）」组照常呈现

#### Scenario: 报告零文件空态

- **WHEN** 报告读取成功但所有 suite 均无文件行且无 suite 错误，且无筛选（查询串为空、未勾选「仅有突变结果」）
- **THEN** 页签呈「报告中没有任何文件。」（testid `test-report-no-files`），不渲染空 suite 卡

#### Scenario: 筛选无命中空态

- **WHEN** 路径子串过滤或「仅有突变结果」把全部 suite 的文件行滤掉（且无 suite 错误行）
- **THEN** 页签呈「没有符合筛选条件的文件。」（testid `test-report-no-files`），不渲染空 suite 卡

### Requirement: 逐文件覆盖与突变合并

逐文件行 SHALL 为「覆盖文件 ∪ 突变文件」的并集：`source_files[]` 提供覆盖计数，工具原始突变报告提供逐文件突变计数（`mutation.json` 只有汇总，MUST NOT 作为逐文件来源）。两侧路径 SHALL 先归一到同一基准——**执行根相对 POSIX 路径**（与编辑集同基准）——再按同一键合并：覆盖侧绝对路径按**执行根**前缀剥离（MUST NOT 再拼 suite root 后剥离），失败时按 `/<suite root>/` 子串回退（归档 / 旧 worktree 路径），大小写不敏感；突变侧为执行根相对（Stryker，执行目录 = 执行根）或 workspace 相对（cargo-mutants）。归一不中时保留 POSIX 化原串，MUST NOT 静默丢行。

逐文件突变得分 SHALL 与聚合公式一致：`(killed + timeout) / (total - ignored - compileError - runtimeError)`；分母为 0 → `None`（页面呈 `—`），MUST NOT 显示 100。suite 总分仍取 `mutation.json` 的 `score` / `threshold` / `pass`。

#### Scenario: 两侧同键合并

- **WHEN** 执行根为工作区根、suite root 为子目录 `applications/spreadsheet/core/app`，覆盖条目是绝对路径 `…/applications/spreadsheet/core/app/perfLog.ts`、突变报告键同为 `applications/spreadsheet/core/app/perfLog.ts`
- **THEN** 覆盖侧按执行根前缀剥离得 `applications/spreadsheet/core/app/perfLog.ts`（与突变键逐字相等，不再剥成 `perfLog.ts`），两侧合并为同一文件行，覆盖与突变得分并列

#### Scenario: 归档路径按 suite root 子串回退

- **WHEN** 覆盖条目的绝对路径不以当前执行根起手（归档 / 旧 worktree 路径），但含 `/<suite root>/` 段且大小写不一致
- **THEN** 按该子串回退得执行根相对形态（与突变键同形），并入同一文件行

#### Scenario: 单侧缺席留空

- **WHEN** 某文件只在覆盖报告出现，或只在突变报告出现
- **THEN** 该行保留，缺席侧呈 `—`，MUST NOT 丢掉该行

#### Scenario: 无可判突变体不显示满分

- **WHEN** 某文件突变计数全部落在 ignored / compileError / runtimeError
- **THEN** 该行突变得分为 `—`；suite 总分仍按 `mutation.json` 既有口径呈现

### Requirement: 展示面与筛选

每个 suite SHALL 呈现：plan id / framework / root、覆盖达阈徽章、突变达阈徽章（无突变报告时呈「无突变报告」并单独提示未产出原因）、用例计数、子报告与突变报告时间戳、覆盖三维（与阈值）、突变计数（killed / survived / timeout / noCoverage / compileError / ignored / total）、逐文件表（文件 / 行 / 分支 / 函数 / 突变得分 / 突变计数）。页面 SHALL 提供按路径子串过滤与「仅有突变结果」筛选；筛选后无命中的 suite 整卡隐藏。

#### Scenario: 筛选生效

- **WHEN** 在搜索框输入某路径子串，或勾选「仅有突变结果」
- **THEN** 文件表只保留命中行；某 suite 全部行被滤掉时该卡不渲染

#### Scenario: 无突变报告显式提示

- **WHEN** 某 suite 无 `mutation/mutation.json`
- **THEN** 该卡呈「该 suite 未产出突变报告（未执行 / 无可突变文件 / 无执行器）」，覆盖与用例面照常呈现

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/checks/src/model.rs` | 逐文件突变解析（纯层） | `parse_stryker_seg_files(raw)`（`files{}` 逐 mutant status，未知值计 runtimeError，零突变体文件略过）；`parse_cargo_mutants_seg_files(raw)`（真实 `outcomes[]`，`scenario.Mutant.file`，`Baseline` 跳过，无 `outcomes` → 空列表）；`FileMutationEntry { file, measured }` |
| `crates/core/checks/src/aggregate.rs` | 得分纯函数 | `mutation_score(&MutationMeasured) -> Option<f64>`（与 `build_mutation_block` 同公式同分母；分母 0 → `None`，后者仍回 100.0） |
| `crates/infra/checks/src/report_view.rs`（新） | 报告读面 | `read_change_test_report(change_dir, exec_root) -> Result<Option<ChangeTestReport>, String>`；DTO `ChangeTestReport` / `PlanTestReport` / `PlanCoverageView` / `PlanMutationView` / `MutationCountsView` / `CaseCountsView` / `FileTestReport` / `FileCoverageView`（`serde + specta::Type`）；路径归一抽纯函数 |
| `src/commands/changes/mod.rs` | IPC 命令 | `get_change_test_report(root, id) -> Result<Option<ChangeTestReport>, String>`；blank root / 未知 id / 无报告 → `Ok(None)`；命令体落 `store_task` 阻塞池 |
| `src/commands/mod.rs` | 登记面 | `all_commands!` 尾部追加 `get_change_test_report`（既有前缀零位移） |
| `src/views/changes/hooks/use-change-test-report.ts`（新） | 取数 hook | 依赖 `[root, id, revision]` + 手动刷新 tick；`loading` / `error` / `report` |
| `src/views/changes/report/change-test-report-panel.tsx`（新） | 页签主体 | 顶栏（时间 / 结论 / 过滤 / 刷新，`ReportToolbar`）+ suite 卡列表；文件按 `module` 分组（`groupByModule` / `ModuleTable`）；变更范围可知时只留 `changed === true`；空态 / 错误态 / 执行中提示 |
| `src/commands/changes/mod.rs`（`annotate_report`） | 变更集与归属回填 | 编辑集经 `ArchiveVcsPort::change_edit_set(anchor, "HEAD")` 取数（`anchor` = 执行根，缺省回落页面 root）；归属经 `archi::dto::graph_view` + `OwnerIndex::owner_of`；任一取数失败降级为 `None`，不阻断报告读取 |
| `crates/infra/checks/src/report_view.rs`（`ChangeTestReport::annotate`） | 回填入口 | 变更集转 `BTreeSet` 后逐文件命中；`owner` 回调按文件给出模块 FQN；`changed = None` 时整列留空 |
| `src/views/changes/change-detail-view.tsx` | 第三页签与重取键 | `DetailTabs` 增 `tests` 页签；`testReportRevision` 只取两道门禁步身份与收口时刻 |

### 模块增量：测试 tab 突变得分不可见（test-tab-mutation-score-invisible）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | 覆盖侧归一基准 = 执行根（`read_plan` 不再用 `join_plan_root(exec_root, root)` 拼 suite root；`normalize_path` 按执行根前缀剥离，`/<suite root>/` 子串回退保留，均不中保留 POSIX 化原串）；`file.file` 统一执行根相对 POSIX（与 Stryker 键、编辑集同形）；`ChangeTestReport::annotate` 在 `changed = None` 时整列留空（`plan.files` 并集原样可见）；`ChangeTestReport` / `PlanTestReport` / `FileTestReport` 等 DTO 形状与字段名零变化 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `annotate_report` 归档短路：归档 change（archive 树定位 / 记录 `status = archived`）MUST NOT 调 `change_edit_set`，`changed = None`（读路径零 git 写副作用）；active 路径仍经 `change_edit_set(exec_root, "HEAD")` 取编辑集；`get_change_test_report` 签名与返回 DTO 零变化 |

### 模块增量：测试 tab 的 active change 也改从报告读范围（test-tab-active-report-scope）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | `FileTestReport` 删 `changed` 字段（`file` 字段注释口径对齐「执行根相对 POSIX 路径」）；`ChangeTestReport::annotate` 去 `changed` 参数，只回填 `module`；`merge_files` 并集口径与路径归一（执行根相对 POSIX）不变；协议文件 `lib.i.rs` 的 `FileTestReport` 声明同步删字段（下游契约相位） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `annotate_report` 去 `archived` 参数与 `changed` 计算：所有 change MUST NOT 调 `change_edit_set`（读路径零 git 写副作用）；`anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex` 归属回填保留；`get_change_test_report` 签名与返回 DTO 类型名不变 |
| `Desktop.Views.Changes.Report` | `packages/desktop/src/views/changes/report/change-test-report-panel.tsx` | `visibleFiles` 只留路径子串与「仅有突变结果」筛选（去 `changedKnown` / `changed !== true`）；删 `changedKnown` / `changedOnly` prop、「· 仅本次变更」后缀与「无法判定本次变更范围」提示；空态拆两态（无筛选「报告中没有任何文件。」/ 有筛选「没有符合筛选条件的文件。」，testid `test-report-no-files`）；`use-change-test-report.ts` 取数 hook 与模块分组（`groupByModule` / `ModuleTable`）不变 |
| `Desktop.GeneratedBindings` | `packages/desktop/src/types/generated/` | `bindings:export` 重导：`bindings.ts` 的 `FileTestReport.changed` 行消失、`file` 字段注释更新；`bindings.zod.ts` 的 `FileTestReportSchema` 去 `changed` 校验行；生成物不手改 |
