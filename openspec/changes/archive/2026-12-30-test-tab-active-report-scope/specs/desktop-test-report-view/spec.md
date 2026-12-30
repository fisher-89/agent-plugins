## RENAMED Requirements

- FROM: `### Requirement: 仅展示本次变更触及的文件并按模块分组`
- TO: `### Requirement: 展示报告全量文件并按模块分组`

## MODIFIED Requirements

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

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | `FileTestReport` 删 `changed` 字段（`file` 字段注释口径对齐「执行根相对 POSIX 路径」）；`ChangeTestReport::annotate` 去 `changed` 参数，只回填 `module`；`merge_files` 并集口径与路径归一（执行根相对 POSIX）不变；协议文件 `lib.i.rs` 的 `FileTestReport` 声明同步删字段（下游契约相位） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `annotate_report` 去 `archived` 参数与 `changed` 计算：所有 change MUST NOT 调 `change_edit_set`（读路径零 git 写副作用）；`anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex` 归属回填保留；`get_change_test_report` 签名与返回 DTO 类型名不变 |
| `Desktop.Views.Changes.Report` | `packages/desktop/src/views/changes/report/change-test-report-panel.tsx` | `visibleFiles` 只留路径子串与「仅有突变结果」筛选（去 `changedKnown` / `changed !== true`）；删 `changedKnown` / `changedOnly` prop、「· 仅本次变更」后缀与「无法判定本次变更范围」提示；空态拆两态（无筛选「报告中没有任何文件。」/ 有筛选「没有符合筛选条件的文件。」，testid `test-report-no-files`）；`use-change-test-report.ts` 取数 hook 与模块分组（`groupByModule` / `ModuleTable`）不变 |
| `Desktop.GeneratedBindings` | `packages/desktop/src/types/generated/` | `bindings:export` 重导：`bindings.ts` 的 `FileTestReport.changed` 行消失、`file` 字段注释更新；`bindings.zod.ts` 的 `FileTestReportSchema` 去 `changed` 校验行；生成物不手改 |
