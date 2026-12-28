## MODIFIED Requirements

### Requirement: 仅展示本次变更触及的文件并按模块分组

active change 的文件行 SHALL 只保留**本 change 编辑集**内的文件（编辑集经 `ArchiveVcsPort::change_edit_set` 取数，与突变门禁同一入口、同一基准，锚点为执行根）；**归档 change MUST NOT 取编辑集**——不调 `change_edit_set`（读路径零 git 写副作用），其 `changed` 列 SHALL 为 `null`。文件行 SHALL 按**归属模块**分组呈现：组头为该文件的架构元素 FQN（最长前缀归属，读报告同一执行根的架构模型），组按 FQN 字典序、无主文件归末组「（未归属模块）」。

归档短路或变更集取数失败时，该列 SHALL 为 `null`（而非全判未变更）——此时退回展示 `plan.files` 全量并集（`source_files` ∪ 突变文件，不做任何收窄），并在 suite 卡内明示「无法判定本次变更范围」。架构模型不可读时 `module` 全部为 `null`，文件落「未归属模块」组，MUST NOT 因此隐藏文件。active change 筛选后无任何文件时 SHALL 呈「本次变更未触及报告中的任何文件」空态，MUST NOT 留空卡。

#### Scenario: 只留变更文件

- **WHEN** active change 的报告含 10 个文件，本 change 编辑集只触及其中 2 个
- **THEN** 文件表只呈现这 2 行；其余 8 行不出现

#### Scenario: 归档 change 不取编辑集全量并集可见

- **WHEN** change 已归档（记录 `worktree` / `exec_root` 均空）且报告树位于 archive 树的日期前缀目录下
- **THEN** 报告读取 MUST NOT 调用 `change_edit_set`；返回的 `plan.files[].changed` 全为 `null`；文件表呈现 `plan.files` 全量并集（`source_files` ∪ 突变文件）+「无法判定本次变更范围」提示；有突变数据的文件行（覆盖与突变得分并列）可见

#### Scenario: 归档读面零 git 写副作用

- **WHEN** 读取归档 change 的测试报告
- **THEN** 主仓 `.git/info/exclude` 零写入（读路径不触 git 写操作）

#### Scenario: 按模块分组

- **WHEN** 变更文件分属 `Backend.Core.Checks` 与 `Desktop.Views.Changes.Report` 两元素，另有一个无主文件
- **THEN** 文件表出两个模块组头（按 FQN 字典序）+ 末尾无主组，文件行各自归组

#### Scenario: 变更范围不可知

- **WHEN** active change 的编辑集取数失败（如无基础提交可比）
- **THEN** 文件行 `changed` 为 `null`，页面展示 `plan.files` 全量并集，并在卡内提示无法判定变更范围

#### Scenario: 全被过滤时的空态

- **WHEN** active change 的编辑集与报告文件零交集（未触及报告中的任何文件）
- **THEN** 页签呈「本次变更未触及报告中的任何文件」，不渲染空 suite 卡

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

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | 覆盖侧归一基准 = 执行根（`read_plan` 不再用 `join_plan_root(exec_root, root)` 拼 suite root；`normalize_path` 按执行根前缀剥离，`/<suite root>/` 子串回退保留，均不中保留 POSIX 化原串）；`file.file` 统一执行根相对 POSIX（与 Stryker 键、编辑集同形）；`ChangeTestReport::annotate` 在 `changed = None` 时整列留空（`plan.files` 并集原样可见）；`ChangeTestReport` / `PlanTestReport` / `FileTestReport` 等 DTO 形状与字段名零变化 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `annotate_report` 归档短路：归档 change（archive 树定位 / 记录 `status = archived`）MUST NOT 调 `change_edit_set`，`changed = None`（读路径零 git 写副作用）；active 路径仍经 `change_edit_set(exec_root, "HEAD")` 取编辑集；`get_change_test_report` 签名与返回 DTO 零变化 |
