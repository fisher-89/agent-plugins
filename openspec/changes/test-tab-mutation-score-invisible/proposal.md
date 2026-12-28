# 提案：测试 tab 突变得分不可见 —— 键基准统一执行根相对 + 归档短路

## 问题

**归档 change 的测试 tab 卡头有分（94.83% ≥ 10.00%，「突变 达标」徽章在场），文件表却只剩 2 行、突变列全是 `—`，唯一有突变数据的文件（`perfLog.ts`）被整行滤掉。** 报告数据完好（`mutation-seg-0.json` 329 mutants：Killed 304 / Survived 17 / Timeout 8，`(304+8)/329 = 94.83%` 与 `mutation.json` 逐位一致）——错在读取后的「变更范围」判定。

实测样本（`wpsweb` jest suite，`tests[].root = applications/spreadsheet/core/app` 子目录、`cwd = ../../../../jest`、`config = ../../../../jest/projects/.../jest.config.js`、`mutation.score = 10`；change `test-core-app-perf`，test-only、已归档）：

1. **① 归档态 annotate 把主仓此刻的未提交 diff 当成 change 的编辑集** —— 归档时 `set_change_archived` 清空 `worktree` / `exec_root` ⇒ `record.exec_root() = None` ⇒ `annotate_report` 的 anchor 回落页面 root（主工作区）⇒ `change_edit_set(主工作区, "HEAD")` = 主仓 `git diff HEAD` + untracked（31 个，与 change 无关）⇒ 对 1579 行 `source_files` 逐行 contains 只偶然撞上 2 行（`hyperlinks.ts` / `worksheet.i.ts`，无突变数据 → 突变列 `—`）⇒ 唯一有突变的 `perfLog.ts` 判 `changed=false` 被滤。主仓干净时更糟：`Some([])` ⇒ 0 行 ⇒ 整卡被 plans 过滤 ⇒「本次变更未触及报告中的任何文件」。附带：`change_edit_set` 会 ensure 主仓 `.git/info/exclude` —— 读路径带 git 写副作用。
2. **② active 态键基准错位** —— 覆盖侧绝对路径 strip(`exec_root + plan.root`) ⇒ `perfLog.ts`；Stryker 突变键按 `exec_dir`（= exec_root）相对 ⇒ `applications/spreadsheet/core/app/perfLog.ts` ⇒ 覆盖行与突变行裂成两行、不合并。
3. **③ 设计级：编辑集 ∩ 报告行 = ∅** —— test-only / 只改 `.i.ts` / 只改测试文件的 change 天然如此（归档提交的真实编辑集 = `Perf.md · perfLog.i.ts · perfLog.test.ts`，报告行里一个都没有；`perfLog.ts` 是 `bucket_suites` 对 `perfLog.test.ts` 做 `derive_source_file` 反推出来的突变源）⇒ 即便 ①② 修好、changed 用真编辑集仍是 0 行。

现存「范围」有三个且彼此不等：编辑集（`change_edit_set(exec_root, "HEAD")`）、生效源文件范围（`bucket.files`，编辑集经 mutate 面过滤：excludes 全桶 + `.i.*` 剔除 + 测试文件剔除并反推同目录源码）、test 覆盖面（`report.json` 的 `source_files[]` 全量，spec 明确不收窄）。test-execution 按 glob 全量发现测试文件、整包跑，**没有范围概念**。

## 提案

定案 = **② 键基准统一 exec_root 相对** + **① 归档短路** + **并集口径**（`source_files` ∪ 突变文件）。不新写 `scope.json`、不做「范围推断」。

1. **② 键基准统一 exec_root 相对**（`Backend.Infra.ChecksRuntime` 的报告读面）：覆盖侧路径归一的 base 由「执行根 + suite root」（`join_plan_root(exec_root, root)`）改 **执行根** ⇒ `file.file` 统一为**执行根相对 POSIX**，与 Stryker 键（exec_dir 实测 = exec_root）、编辑集三者同形、字符串直接可比。`/<suite root>/` 子串回退分支保留（归档 / 旧 worktree 的绝对路径照旧可归一，结果同为执行根相对）。
2. **① 归档短路**（`Backend.Shell` 的报告回填装配面）：归档 change **不调** `change_edit_set` ⇒ `changed = None`（读路径零 git 写副作用）；active change 仍走 `change_edit_set(exec_root, "HEAD")` 原路。前端 `changedKnown = false` ⇒ 不过滤 ⇒ 显示 `plan.files` 全量 +「无法判定本次变更范围」提示（既有文案 `test-report-unknown-change`，正好表达归档态语义）。
3. **并集口径**：`plan.files` 本身已是 `merge_files(source_files, 突变文件)` 的并集（两侧都在既有报告里，零新增 IO）；归档不过滤即显示这个并集。**不做收窄**（用户定）：`source_files` 不按 suite root 收窄（样本 1579 行，而非 170 行）；suite root 内并集留作将来备选。
4. **前端零改动**：`visibleFiles` 的 `changedKnown` / `changed === true` 判定与提示已存在；DTO 不加字段、bindings 不重导。
5. **明确不做**：不收窄 `source_files`；不解决 active 态的 ③ 残留（test-only change 在 active 下仍 0 行，见风险）；`mutation.cwd` 显式配置导致 exec_dir ≠ exec_root 的归一（未决，见风险）；不写协议文件 `.i.*`；不改 `desktop-mutation-testing` / `desktop-test-execution`。

落地后（样本）：`plan.files` 并集 = 1579 行（`perfLog.ts` 已在 `source_files` 内 ⇒ 并集不是 1580）⇒ tab 显示 1579 行 + 「无法判定本次变更范围」提示；`perfLog.ts` 行：覆盖 22% + 突变 94.83%（k304 / s17 / t329）。

## 能力

本变更涉及既有能力 **1 个（修改）**，无新增能力（`openspec/specs/desktop-test-report-view/` 已有同名能力）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-test-report-view` | 修改 | 「仅展示本次变更触及的文件并按模块分组」：归档 change 不取编辑集、`changed` 整列 `null` → 退回 `plan.files` 全量并集 +「无法判定本次变更范围」提示；active 维持编辑集过滤。「逐文件覆盖与突变合并」：两侧路径归一基准由「执行根 + suite root / suite 相对」改**执行根相对 POSIX**（覆盖侧剥离执行根前缀、不再拼 suite root；`/<suite root>/` 子串回退保留），与编辑集同基准 |

不受影响（零改动，不列 delta）：`desktop-mutation-testing`（`change_edit_set` 取数入口、exclude 幂等确保、突变执行面全不动）、`desktop-test-execution`（全量执行、无范围概念）、`desktop-workspace-config`、`desktop-archi-*`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的 9 个代码锚点经 `archi_resolve` 一次取归属（`coverage.owned = 9`、`unowned = 0`、无 `gaps`）：`report_view.rs` / `mutation/mod.rs` → `Backend.Infra.ChecksRuntime`（package）；`src/commands/changes/mod.rs` → `Backend.Shell`（module）；`steps.rs` → `Backend.Core.Orchestration.Steps`；`git.rs` → `Backend.Infra.VcsRuntime`；`store.rs` → `Backend.Infra.Store`；`workflow/src/queries/mod.rs` → `Backend.Core.Workflow`；`change-test-report-panel.tsx` → `Desktop.Views.Changes.Report`；`change-detail-view.tsx` → `Desktop.Views.Changes`。无新增模块（全部锚点落在既有元素 `path` 内，MUST NOT 新建元素）；一跳邻域后无新增 / 改动边的需要。

**拓扑零改动**：本变更不新建元素、不新增 / 改动边、不改 `kind`；写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 对两个受影响元素的读数为 `status = warnings` / `passed = true`（`errors` / `apiErrors` 全空；存量 `undeclaredDependency`（`Backend.Shell → Backend`，bindings 侧）与两条 `protocolUnlinked` 是在案存量债，不在本相位补写；`artifacts.unformatted` / `orphaned` 是协议面存量读数，归下游契约相位）。**文档初稿：无（无新建元素；既有文档在案，本相位不更新）**。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | 修改：报告读面的路径归一基准改**执行根相对**（覆盖侧剥离执行根前缀、不再拼 suite root；`/<suite root>/` 子串回退保留；`plan.files` 并集口径不变） | `./packages/desktop/src-tauri/crates/infra/checks/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `ChecksRuntime.md` 在案，本相位不更新） | 无受影响的操作或类型键名（`ChangeTestReport` / `PlanTestReport` / `FileTestReport` 类型声明形状与字段零变化，`file.changed` 三态语义不变）；本相位不写协议文件 `.i.*` |
| `Backend.Shell` | 修改：报告回填装配面归档短路——归档 change 不调 `change_edit_set` → `changed = None`（读路径零 git 写副作用）；active 路径保持取编辑集 | `./packages/desktop/src-tauri/src/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边 | 无（既有 `Shell.md` 在案） | 无受影响的操作或类型键名（`get_change_test_report` 签名与返回 DTO 零变化）；本相位不写协议文件 `.i.*` |

（本节两个 FQN 是涉及的模块全集 = 能力 `desktop-test-report-view` 的 `## Module Contract` 模块集合。）

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Infra.VcsRuntime` | `change_edit_set` 的取数与 `.git/info/exclude` ensure 是突变门禁与 active 读面共用入口；本变更只让归档读面不再调用它，不改实现 |
| `Backend.Infra.Store` | `set_change_archived` 清空 `worktree` / `exec_root` 是既有归档语义（归档目录经 archive 树定位），不改 |
| `Backend.Core.Orchestration.Steps` | 突变门禁 MutationTest 分支的编辑集取数（编辑集传入 `files`）不变 |
| `Backend.Core.Workflow` | `locate_change` 的 archive 日期前缀目录定位不变 |
| `Desktop.Views.Changes.Report` | 前端零改动：`visibleFiles` 的 `changedKnown` 判定与「无法判定本次变更范围」提示已支持 `changed = null` 全量展示 |
| `Desktop.Views.Changes` | `testReportRevision` 重取键不变 |

## 验收标准

- **AC-1 归档短路（①）**：归档 change（`worktree` / `exec_root` 皆空的记录）读取测试报告时，回填 MUST NOT 调 `change_edit_set`（主仓 `.git/info/exclude` 零写入）；返回 `plan.files[].changed` 全为 `null`；前端 `changedKnown = false` ⇒ 文件表呈现 `plan.files` 全量并集 +「无法判定本次变更范围」提示。样本回归：文件表 1579 行（不是 2 行、不是 0 行），`perfLog.ts` 行覆盖 22% + 突变 94.83%（k304 / s17 / t329）。
- **AC-2 active 不受影响**：active change 仍经 `change_edit_set(exec_root, "HEAD")` 取编辑集，`changed` 三态语义（`Some(true)` / `Some(false)` / `None`）不变；「只留变更文件」过滤与「本次变更未触及报告中的任何文件」空态不变。
- **AC-3 键基准统一（②）**：suite root 为子目录时，覆盖侧绝对路径按执行根前缀剥离得执行根相对形态（如 `applications/spreadsheet/core/app/perfLog.ts`，不再剥成 `perfLog.ts`），与 Stryker 突变键逐字相等、合并为同一文件行（覆盖 + 突变同列）；root 为空 / `.` 时行为不变；绝对路径不以执行根起手时保留 `/<suite root>/` 子串回退（大小写不敏感）；均不中时保留 POSIX 化原串不丢行。
- **AC-4 并集完整**：归档态行数 = `plan.files` 全长（`source_files` ∪ 突变文件）；突变键已在 `source_files` 内时不重复计行；无 `mutation-seg` 时并集 = 仅 `source_files`（归档态全量 + 提示）。
- **AC-5 DTO / 前端零变化**：`get_change_test_report` 签名、`ChangeTestReport` 系列 DTO 字段名与形状零变化；`src/types/generated/` 零 diff；前端视图组件零改动。
- **AC-6 架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更，本相位不写 `.i.*` 与协议文件）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动。

## 风险

- **active 态 ③ 残留（explore §9-1，未决）**：active change 的编辑集 ∩ `plan.files` = ∅（test-only / 只改 `.i.ts` / 只改测试文件）时仍 0 行 ⇒ 整卡被滤。本变更不解决（要不要对 active 也「交集为空回退全量 + 提示」或「有突变数据的行不受 changed 过滤」是 explore 明列未决项）。若 active 下再出现整卡消失，属该残留而非本变更回归。
- **`mutation.cwd` 显式配置时 Stryker 键基准 = exec_dir（explore §9-3，未决）**：常态 exec_dir = exec_root；若 `tests[].mutation.cwd` 使 exec_dir ≠ exec_root，Stryker 键相对 exec_dir，与执行根相对的覆盖键不齐。可选用段报告 `projectRoot` 归一（或按 plan.root 补前缀）——留给 design / implement 定夺；不处理时兜底为「两侧各行保留（不静默丢行），只是不合并」。
- **不按 suite root 收窄（explore §9-2，已定：不做）**：归档显示 `source_files` 全量并集（样本 1579 行）；`ModuleTable` 无虚拟滚动，接受大列表渲染。备选「suite root 内并集（样本 170 行）」留作将来。
- **归档态路径归一依赖 `/<plan.root>/` 子串回退**：归档 `exec_root = None` ⇒ ② 的执行根前缀剥离不生效，走既有子串回退（依赖 `plan.root` 非空且与路径段一致）；root 为空 / `.` 时无子串回退、保留原串（既有行为）。样本已验证回退结果与 Stryker 键逐字相等（`applications/spreadsheet/core/app/perfLog.ts`）。
- **读路径副作用消除范围有限**：本变更只消除归档读面的 `change_edit_set` 调用；active 读面仍调 `change_edit_set`（其 ensure `.git/info/exclude` 副作用沿共用入口保留），不在本变更处置。
- **既有测试期望随基改**（explore §7）：以 plan.root = `app` 为例、期望键为 `src/a.ts` 的旧期望随 ② 改为执行根相对形态（`app/src/a.ts`）；以 `root="app"` + 手写 `src/a.ts` 恰好掩盖错位的回填用例同步改。测试由 test-design 章节定义，本相位不列测试文件。
- **文案（explore §9-4）**：归档态「无法判定本次变更范围」提示恒显——沿既有文案不改，纯文案问题。
- **本相位架构写面**：拓扑零改动（无新元素 / 无新边 / 无 `kind` 变更）⇒ 不落 `archi_element` / `archi_relation`、无文档初稿；两个受影响模块的存量欠账（`undeclaredDependency` 1 / `protocolUnlinked` 2 与 suppressed 清单）属存量债，MUST NOT 在此补写。
