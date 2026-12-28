# 测试 tab 突变得分不可见 —— 根因与定案设计（jest / 归档 change / 子目录 root）

workflow_type: requirement

> 状态：探索定稿（第六轮修正）。最终方案：**② 键基准统一 exec_root 相对** + **① 归档短路**
> （归档不调 `change_edit_set` → `changed = None` → 显示 `plan.files` 全量并集）+ **并集口径**
> = `source_files` ∪ 突变文件（见 §5）。**不新写 scope.json、不做「范围推断」**。
>
> 修正记录：第四轮曾定「新增 `<plan>/scope.json`（生效源文件范围），建议 test-execution 也写一份」；
> 第五轮用户指出 **test-execution 是全量执行**（`detect_plans` 按 glob 发现全部测试文件、整包跑，不吃编辑集）
> → 撤回 scope.json，改成从既有报告推断；第六轮用户定：**并集** = `source_files` ∪ 突变文件
> （不是只取突变文件）→ 「推断范围只含突变文件」也撤回，回到「不过滤即并集」。

## 1. 现象

- 项目 `wpsweb`（`D:\Projects\wpsweb\client\app`），jest suite：`tests[].root = applications/spreadsheet/core/app`
  （**子目录**）、`cwd = ../../../../jest`、`config = ../../../../jest/projects/spreadsheet/core/jest.config.js`、
  `mutation.score = 10`。
- change `test-core-app-perf`（test-only，**已归档**）；`mutation-test` 门禁真的跑了（有耗时、状态成功）。
- 测试 tab：卡头「得分 94.83% (≥ 10.00%)」+「突变 达标」徽章**在**；文件表**只有 2 行**
  （`hyperlinks.ts` / `worksheet.i.ts`），覆盖列有值、**突变列全是 `—`**。

## 2. 实测数据（归档样本，逐项核对）

`D:\Projects\wpsweb\client\app\openspec\changes\archive\2026-12-28-test-core-app-perf\reports\test\`

| 工件 | 内容 |
|---|---|
| `summary.json` | plan `applications_spreadsheet_core_app_jest` / root `applications/spreadsheet/core/app` / framework `jest` |
| `<plan>/report.json` | 1579 条 `source_files`（绝对路径 `D:\Projects\_worktrees\wpsweb\test-core-app-perf\client\app\…`）；`perfLog.ts` 在列（行 22%、分支 2.08、函数 8.1） |
| `<plan>/mutation/mutation.json` | `{"pass":true,"score":94.83,"threshold":10.0,"measured":{"killed":304,"survived":17,"timeout":8,"noCoverage":0,"compileError":0,"runtimeError":0,"ignored":0,"total":329,"detected":312,"undetected":17}}` |
| `<plan>/mutation/mutation-seg-0.json` | `files` 仅 **1 个键** `applications/spreadsheet/core/app/perfLog.ts`（329 mutants：Killed 304 / Survived 17 / Timeout 8）；`projectRoot = …\test-core-app-perf\client\app` |

(304+8)/329 = 94.83%，与 `mutation.json` 逐位一致 → **报告数据完好**。问题在读取后的「变更范围」判定。

## 3. 根因：三层错位

```
① 归档态 annotate：把「主仓此刻的未提交 diff」当成这个 change 的编辑集
     set_change_archived 清 worktree / exec_root（store.rs）
     → record.exec_root() = None；annotate_report 的 anchor = exec_root.unwrap_or(root) → 主工作区
     → change_edit_set(主工作区, "HEAD") = git diff HEAD --relative + untracked = 31 个（与 change 无关）
     → 对 1579 行逐行 contains：撞上 2 行（hyperlinks.ts / worksheet.i.ts，偶然）→ 目录只显示这 2 行
       （无突变数据 → 突变列 —）；唯一有突变的 perfLog.ts → changed=false → 被滤
     → 主仓干净时：Some([]) → 0 行 → 整卡被 plans 过滤 → 「本次变更未触及报告中的任何文件」
     附带：change_edit_set 会 ensure 主仓 .git/info/exclude（读路径带写副作用）

② active 态键基准：覆盖侧 suite 相对 vs 突变侧 exec_root 相对
     覆盖绝对路径 strip(exec_root + plan.root) → "perfLog.ts"
     Stryker 键（path.relative(projectRoot=exec_dir)，exec_dir=LCA(suite root,test cwd,config dir)=exec_root）
       → "applications/spreadsheet/core/app/perfLog.ts"
     → 覆盖行 / 突变行裂成两行、不合并

③ 设计级：编辑集 ∩ 报告行 = ∅（test-only / 改 .i.ts / 改测试文件的 change 天然如此）
     真实编辑集（归档提交 b42fb7daed54「archive: test-core-app-perf」，父 e8d32153f8ba）：
       Perf.md · applications/spreadsheet/core/app/perfLog.i.ts · …/perfLog.test.ts
     报告行（source_files ∪ 突变键）：无 perfLog.i.ts / .test.ts / Perf.md
       （perfLog.ts 是 bucket_suites 对 perfLog.test.ts 做 derive_source_file 反推出来的突变源）
     → 即便 ① ② 修好、changed 用真编辑集 → 0 行 → 卡消失
```

### 现存「范围」有三个，彼此不等（本案实测）

| 范围 | 定义 | 本案值 | 谁能拿到 |
|---|---|---|---|
| 编辑集 | `change_edit_set(exec_root,"HEAD")` | Perf.md · perfLog.i.ts · perfLog.test.ts（3） | `steps.rs` MutationTest 分支已取；TestExecution 分支没取（port 无 files 参） |
| **生效源文件范围** | `bucket.files`（编辑集经 mutate 面过滤） | `perfLog.ts`（1） | `mutation/mod.rs` `run_suite` 内 |
| test 覆盖面 | `report.json.source_files`（全量，spec 明确不收窄） | 1579 | testexec |

`bucket_suites` 过滤口径（`mutation/mod.rs`）：excludes 全桶；Stryker 桶专属 —— 可插桩扩展名 allowlist、
`.i.*` 剔除（`is_interface_file`）、测试文件剔除并**反推同目录源码**（`derive_source_file`，`a.test.ts → a.ts`）；
rust 桶只看 root 前缀、不过滤。

「测试与突变范围一致」**只在编辑集层成立**（同相位连续两步、同一次 `change_edit_set` 取数）；
过滤后的**生效源文件范围** = `bucket.files` 才是突变侧真正共用的那一份。
**test-execution 没有范围概念**：它按 glob 全量发现测试文件并整包执行（`detect_plans` + 模板 `{files}` 是
全部测试文件，不是编辑集），覆盖面 `source_files` 是全量，不存在「test 的生效源文件范围」。

## 4. 定案

| 编号 | 内容 | 作用 |
|---|---|---|
| ② | `normalize_path` 覆盖侧 base 由 `exec_root + plan.root` 改 **`exec_root`** → `file.file` 统一 **exec_root 相对 POSIX** | 三基准同形：file.file ↔ Stryker 键 ↔ 编辑集（`/plan.root/` 子串回退分支保留） |
| ① | 归档短路：归档 change **不调** `change_edit_set`（现状拿主工作区此刻的 git diff——bug，也是读路径写 `.git/info/exclude` 的来源）→ `changed = None` | 修 ①；前端 `changedKnown=false` → 显示 `plan.files` 全量 + 「无法判定本次变更范围」提示 |
| 并集 | **不做「范围推断」**：`plan.files` 本身 = `merge_files(source_files, mutation files)` 的**并集**（`source_files` ∪ 突变文件）；归档不过滤 = 显示这个并集 | 解 ③：perfLog.ts 行（覆盖 + 突变）不会被 `changed` 滤掉；test-only change 也能看见突变分 |

本案落地后：`plan.files` 并集 = 1579 行（`perfLog.ts` 已在 `source_files` 里 → 并集 = 1579，不是 1580）
→ tab 显示 1579 行 + 提示「无法判定本次变更范围」；perfLog.ts 行：覆盖 22% + 突变 94.83%（k304 / s17 / t329）。
**不做收窄**（用户定）：并集按字面 = `source_files` 全量 ∪ 突变文件，不按 suite root 收窄 `source_files`
（170 行口径留作将来可选项，见 §5 / §9）。

## 5. 可见范围：`source_files` ∪ 突变文件（并集）

**并集的来源**（两侧都在既有报告里，零新增 IO）

| 来源 | 内容 | reader |
|---|---|---|
| `<plan>/report.json` `source_files[]` | 覆盖采集面（全量，含 `3rdparty/` 等全工程） | `read_plan` 已在读（`merge_files` 一侧） |
| `<plan>/mutation/mutation-seg-*.json` `files{}` 键（cargo-mutants 走 `outcomes[].scenario.Mutant.file`） | 有 mutant 的源文件 | `read_file_mutations` 已在读（`merge_files` 另一侧） |

**这两侧的并集就是 `merge_files(...)` 产出的 `plan.files`** —— 并集本身不需任何新代码；
归档视图要做的只是**不套 `changed` 过滤**（`changed = None` → 前端 `changedKnown=false` → 显示 `plan.files` 全量）。

**并集口径的实测大小**（本案，`applications_spreadsheet_core_app_jest`）

| 口径 | 行数 |
|---|---|
| `source_files` 全量（覆盖采集面：含 `3rdparty/`、`applications/spreadsheet/...` 等全工程） | 1579 |
| `source_files` 收窄到 suite root（`applications/spreadsheet/core/app/` 内，同 `testexec/scope.rs` 判定范围口径） | 170 |
| 突变文件（mutation-seg `files{}`） | 1（`perfLog.ts`，**已在 source_files 内**） |
| 并集 · 全量口径 | 1579 |
| 并集 · suite root 内口径 | 170（mutant 已包含） |

→ **全量并集 = `plan.files` 全部**（1579 行）= ① 的 `changed = None` 路径，两者合一。
**已定：不做收窄**（用户定，先不做）。备选（留作将来）：按 suite root 收窄 `source_files` 到 170 行再并。

- **采用：全量并集（1579 行）**：按字面「source_files ∪ mutant」，零推断风险；代价是 ModuleTable 无虚拟滚动。
- 备选（未采用）：**suite root 内并集（170 行）**——套用 `testexec/scope.rs` 的既有口径（`report.json.root` 匹配）
  再与突变文件并；更像「这个 suite 的覆盖面」，行数可控。

**annotate 逻辑**

```
commands 层：
  archived → changed = None                        （①：不调 change_edit_set；读面零写副作用）
  active   → changed = change_edit_set(exec_root,"HEAD").ok()   （原路）

annotate 每 plan：
  if let Some(edit_set) = changed → file.changed = Some(edit_set.contains(file.file))
  else                            → file.changed = None   （changedKnown=false → 全量并集 + 「无法判定本次变更范围」提示）
```

- **前端零改动**：`file.changed` 直接喂 `visibleFiles`（`changedKnown` / `changed === true`）；DTO 不加字段、bindings 不重导。
- 「无法判定本次变更范围」提示（`test-report-unknown-change`）已存在，正好表达归档态的语义。

**与 ② 的衔接**

- 覆盖侧：base = exec_root（不再含 plan.root）；归档 `exec_root=None` 走 `/plan.root/` 子串回退，结果同为 exec_root 相对。
  本案已验：覆盖 → `applications/spreadsheet/core/app/perfLog.ts`，mutation 键 → 逐字相等 ✓（并集行合并成一行，不再裂两行）。
- 突变侧：Stryker 键已是 exec_root 相对（exec_dir 实测 = exec_root）；若显式配了 `tests[].mutation.cwd` 导致
  exec_dir ≠ exec_root，键相对 exec_dir —— 可用段报告 `projectRoot` 归一（或按 plan.root 补前缀）。cargo-mutants 键 workspace 相对 ✓。
- `file.file`、编辑集、Stryker 键 ⇒ 全部 exec_root 相对 POSIX，字符串直接可比。

**边界**

- mutation 未跑 / `EmptyDiff` / `NoExecutor` 跳过 → 无 mutation-seg → 并集 = 仅 source_files（归档：全量 + 提示）。
- 复用门命中不重写报告 → 旧 seg 仍在 → 并集照旧可用。
- 归档 + 1579 行渲染：`ModuleTable` 无虚拟滚动（**已定：先不做收窄**，接受 1579 行渲染）。
- ② 之后：active 态 `changed` 过滤仍在（edit set ∩ plan.files）——test-only change（编辑集 ∩ 报告行 = ∅）在
  **active** 下仍会 0 行 → 整卡被滤（③ 在 active 的残留，见 §9-1）。

## 6. 关键代码位置

- `crates/infra/checks/src/report_view.rs`：`read_plan`（`base = join_plan_root(exec_root, root)` → 改 exec_root）、
  `read_merged_mutation` / `read_file_mutations` / `merge_files`、`normalize_path`、`ChangeTestReport::annotate`（回填）
- `src/commands/changes/mod.rs`：`get_change_test_report_inner`（`record.exec_root()` / `location.source` / `record.status`）、`annotate_report`（archived 短路）
- `crates/infra/checks/src/mutation/mod.rs`：`bucket_suites`（过滤/反推单点）、`suite_mutation_cwd`（exec_dir）
- `crates/core/orchestration/src/steps.rs`：MutationTest 分支（`vcs.change_edit_set` 取 `files` 入参）
- `crates/infra/vcs/src/git.rs`：`change_edit_set`（含 `.git/info/exclude` ensure 副作用）
- `crates/infra/store/src/store.rs::set_change_archived`（清 worktree / exec_root）
- `crates/core/workflow/src/queries/mod.rs::locate_change`（archive 日期前缀目录）
- `src/views/changes/report/change-test-report-panel.tsx`：`visibleFiles`、`plans` 过滤、`PlanCard`
- `src/views/changes/change-detail-view.tsx::testReportRevision`（重取键）

## 7. 测试影响

- `report_view_test.rs`：两条期望改基（`src/a.ts` → `app/src/a.ts` 形态，plan.root="app" 用例）；
  `annotate_回填变更范围与模块归属`（用 `root="app"` + 手写 `src/a.ts` 恰好掩盖错位）→ 同步改；新增归档（`changed = None` → 全 `None`）用例。
- `commands/changes/mod_test.rs`：`测试报告_变更集与模块归属回填`（root="src-tauri"）；归档短路（不调 change_edit_set）用例。
- corpus golden：不改 summary/report schema（无新文件、无 schema 变更），黄金样本不动。

## 8. spec 影响

- `desktop-test-report-view`：「仅展示本次变更触及的文件」改口径：
  active = 编辑集（现状）；归档 / edit set 不可得 = `changed` 全 `null` → 显示 `plan.files` 全量并集
  （= `source_files` ∪ 突变文件）+ 「无法判定本次变更范围」提示（**即 spec 既有条款，无需新增概念**）。
- `desktop-mutation-testing` / `desktop-test-execution`：**零改动**（无新 artifact、不碰 test-execution）。

## 9. 未决取舍（留给 implement）

1. **active 态的 ③ 残留**：`edit set ∩ plan.files = ∅`（test-only change）→ 0 行 → 整卡被滤。
   要不要给 active 也加一条规则（有突变数据的行不受 changed 过滤 / 交集为空回退全量 + 提示）？
2. ~~`source_files` 收窄~~ —— **已定：不做收窄**（并集按字面全量 1579 行；suite root 收窄 170 行留作将来可选项）。
3. `mutation.cwd` 显式配置时 Stryker 键基准 = exec_dir（可用 seg 的 `projectRoot` 归一）——待定。
4. `changed` 的语义文案 / 「无法判定本次变更范围」提示在归档态恒显——纯文案。
