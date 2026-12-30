# 提案：测试 tab 的 active change 也改从报告读范围（与已归档一致）

## 问题

**进行中（active）change 的测试页签仍按 vcs 编辑集过滤文件行，两个后果：**

1. **active 态「编辑集 ∩ 报告行 = ∅」时整卡消失**（上一个 change 的未决残留 ③）：test-only / 只改 `.i.ts` / 只改测试文件的 change，编辑集与报告文件零交集 ⇒ 0 行 ⇒ suite 卡被滤光 ⇒ 页签呈「本次变更未触及报告中的任何文件。」空态。`openspec/changes/archive/2026-12-28-test-tab-mutation-score-invisible` 只对**归档**做了短路（AC-1），active 保持编辑集过滤（AC-2）；其 proposal「风险」/ design Q-3 明列该残留未决——本需求即该残留的处置方向：active 也走报告全量。
2. **active 测试 tab 每次打开都调 `change_edit_set`，读路径带 git 写副作用**：`change_edit_set` 会 `ensure_mutation_artifact_exclude` / `ensure_windows_reserved_exclude`（写 `.git/info/exclude`）+ `reset_staged_mutation_artifacts`；active 读路径每打开一次页签就走一遍。

现状（归档短路已落地）：

| 状态 | 后端 `changed` | 前端展示 |
|---|---|---|
| active（进行中） | `Some(true/false)`（vcs 编辑集命中） | 只留 `changed === true` 的行 |
| archived（已归档） | `None` | `plan.files` 全量并集 +「无法判定本次变更范围」提示 |

附带事实：在「全量展示」定案后 `FileTestReport.changed` 成为永远 `null` 的死列；前端 `changedKnown` / `changedOnly` 计算、toolbar「· 仅本次变更」后缀、卡内「无法判定本次变更范围」提示与「本次变更未触及报告中的任何文件」空态全部名不副实。

## 提案

定案（用户裁决 D1–D3）：**active 也走报告全量**——`changed` 列退役，所有 change 的读路径不取编辑集，前端恒展示 `plan.files` 全量并集并按模块分组。

1. **`changed` 字段退役（D1）**：`FileTestReport.changed` 删除（Rust DTO + 协议文件 `lib.i.rs` 声明 + 重导 bindings 三处同步）；`ChangeTestReport::annotate` 签名去 `changed` 参数，体内只回填 `module`。顺带对齐上次 D-5 冻结的 `FileTestReport.file` 陈旧注释（「工作区相对 POSIX 路径」→「执行根相对 POSIX 路径」）。
2. **命令层零编辑集**：`annotate_report` 去 `archived` 判据与 `changed` 计算——所有 change 恒不调 `change_edit_set`（读路径零 git 写副作用）；`anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex` 的模块归属回填原样保留（D4）。
3. **前端全量展示**：`visibleFiles` 去 `changedKnown` / `changed !== true` 过滤，只留路径子串与「仅有突变结果」两项筛选；删 `changedKnown` / `changedOnly` prop、toolbar「· 仅本次变更」后缀与卡内「无法判定本次变更范围」提示；空态按 D2 拆两态——无筛选（查询串为空且未勾选「仅有突变结果」）「报告中没有任何文件。」/ 有筛选「没有符合筛选条件的文件。」，testid 改 `test-report-no-files`。
4. **范围（D3）**：`plan.files` 全量并集（`source_files` ∪ 突变文件，执行根相对 POSIX），不按 suite root 收窄（沿用上一 change 定案）。
5. **明确不做**：`change_edit_set` 实现不动（突变门禁仍用）；`read_change_test_report` 路径归一（执行根相对）与 `merge_files` 并集口径不动；`module` 归属回填不动；报告树 JSON schema / `get_change_test_report` 签名 / `use-change-test-report.ts` / `change-detail-view.tsx` 的 `testReportRevision` 不动；既有 Requirement「逐文件覆盖与突变合并」不改（基准仍是执行根相对 POSIX，与编辑集同坐标系）；架构模型拓扑零改动。

## 能力

本变更涉及既有能力 **1 个（修改）**，无新增能力：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-test-report-view` | 修改 | Requirement「仅展示本次变更触及的文件并按模块分组」重命名并重写为「展示报告全量文件并按模块分组」：active / 归档同一口径全量并集；所有 change 读路径不取编辑集（零 git 写副作用）；`FileTestReport.changed` 退役；删「无法判定本次变更范围」提示与「· 仅本次变更」后缀；空态拆两态（报告零文件 / 筛选无命中，testid `test-report-no-files`）；模块分组不变。Module Contract 同步更新 |

不受影响（零改动，不列 delta）：`desktop-mutation-testing`（`change_edit_set` 取数入口与突变门禁不动）、`desktop-test-execution`、`desktop-change-orchestration`（`steps.rs` 突变步编辑集取数不动）、`desktop-ipc-type-bindings`（绑定导出规则面不变，生成物随 DTO 退役重导）、`desktop-archi-*`、`desktop-workspace-config`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve` 取归属（`coverage.files = 7`、`owned = 7`、`unowned = 0`、无 `gaps`）：

- `packages/desktop/src-tauri/src/commands/changes/mod.rs` → `Backend.Shell`（module）
- `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs`、`lib.i.rs` → `Backend.Infra.ChecksRuntime`（package）
- `packages/desktop/src/views/changes/report/change-test-report-panel.tsx`、`use-change-test-report.ts` → `Desktop.Views.Changes.Report`（module）
- `packages/desktop/src/views/changes/change-detail-view.tsx` → `Desktop.Views.Changes`（module，零改动）
- `packages/desktop/src-tauri/crates/infra/vcs/src/git.rs` → `Backend.Infra.VcsRuntime`（package，零改动）
- `packages/desktop/src/types/generated/bindings.ts`、`bindings.zod.ts` → `Desktop.GeneratedBindings`（module，生成物重导）

无新增元素（全部锚点落在既有元素 `path` 内，MUST NOT 新建元素）。**拓扑零改动**：不新建元素、不新增 / 改动 / 删除边、不改 `kind`——`FileTestReport` 不在任何 relation 的 `types` 列（已核）；`Backend.Shell → Backend.Infra.VcsRuntime` 保留（`ProcessWorktree` 仍在用、`ProcessArchiveVcs` 仍在 change_flow 轨用）；`Backend.Shell → Backend.Infra.ChecksRuntime` 保留（报告读面与三类门禁装配仍在用）；`Desktop.Views.Changes.Report → Desktop.GeneratedBindings` 保留。本相位不落 `archi_element` / `archi_relation`，模型声明文件逐字不动；`archi_check` 对受影响元素的读数为 `status = warnings` / `passed = true`（`errors` / `apiErrors` 全空；`undeclaredDependency`（`Backend.Shell → Backend` 等）、`protocolUnlinked` 2 条（`Backend.Infra.ChecksRuntime` / `Backend.Shell`）、`suppressed` 2 条与 `artifacts.orphaned` 4 条均为在案存量债，不在本相位补写）。**文档初稿：无**（无新建元素；既有 `ChecksRuntime.md` / `Shell.md` / `Report.md` / `GeneratedBindings.md` 在案，本相位不更新——探索所列 `Report.md`「变更范围与模块分组」段改写归下游实现轮）。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | 修改：逐文件行的 `changed` 列退役（`FileTestReport` 删字段）；`ChangeTestReport::annotate` 只回填模块归属；`file` 字段注释口径对齐「执行根相对 POSIX 路径」 | `./packages/desktop/src-tauri/crates/infra/checks/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `ChecksRuntime.md` 在案，本相位不更新） | 受影响类型键名：`FileTestReport`（删 `changed` 字段、`file` 注释更新）；`ChangeTestReport::annotate` 签名去 `changed` 参数（协议声明面只含类型，`annotate` 不属协议 op）；本相位不写协议文件 `.i.*` |
| `Backend.Shell` | 修改：报告回填装配面不再取编辑集——去 `archived` 判据与 `changed` 计算（所有 change 读路径零 git 写副作用）；执行根锚 + 架构模型的归属回填保留 | `./packages/desktop/src-tauri/src/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（`Backend.Shell → Backend.Infra.VcsRuntime` / `→ Backend.Infra.ChecksRuntime` 均保留） | 无（既有 `Shell.md` 在案） | 无受影响的操作或类型键名（`get_change_test_report` 签名与返回 DTO 类型名不变）；本相位不写协议文件 `.i.*` |
| `Desktop.Views.Changes.Report` | 修改：测试页签面板全量展示（去编辑集过滤、去「无法判定变更范围」提示与「· 仅本次变更」后缀）；空态拆两态（报告零文件 / 筛选无命中） | `./packages/desktop/src/views/changes/report/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（依赖 `Desktop.GeneratedBindings` / `Desktop.Components.Ui` 不变） | 无（既有 `Report.md` 在案；段改写归下游实现轮） | 接口面留白 / 无可用契约（模型 `api = "none"`：前端模块无协议文件） |
| `Desktop.GeneratedBindings` | 修改（生成物随动）：`bindings:export` 重导 `bindings.ts` / `bindings.zod.ts`（`changed` 行消失、`file` 注释更新；生成物不手改） | `./packages/desktop/src/types/generated/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（入边不变） | 无（既有 `GeneratedBindings.md` 在案） | 接口面留白 / 无可用契约（模型 `api = "none"`：生成物目录无协议文件） |

（本节四个 FQN 是涉及的模块全集 = 能力 `desktop-test-report-view` 的 `## Module Contract` 模块集合。）

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Infra.VcsRuntime` | `change_edit_set` 仍为突变门禁的编辑集唯一入口；本变更只停测试报告读路径的调用，不改实现 |
| `Backend.Core.Orchestration.Steps` | 突变门禁的编辑集取数不变 |
| `Desktop.Views.Changes` | 详情页第三页签挂载与 `testReportRevision` 重取键不变（面板对外 props 不变） |
| `Backend.Core.Workflow` | `locate_change` 的 active / archive 两树定位不变 |

## 验收标准

- **AC-1 active 同样全量并集**：active change 的报告含 10 个文件、本 change 编辑集只触及其中 2 个 ⇒ 文件表呈现全部 10 行（不按编辑集过滤）；页面无「· 仅本次变更」后缀、无「无法判定本次变更范围」提示。
- **AC-2 所有 change 读路径零 git 写副作用**：读取任意 change（active / archived）的测试报告 ⇒ `change_edit_set` 零调用、主仓 `.git/info/exclude` 零写入；非 git 仓 / 无基础提交同样能读报告（不再有「编辑集取数失败降级」分支）。
- **AC-3 `changed` 字段退役**：`FileTestReport` 无 `changed` 字段（Rust DTO + 协议声明 + 生成物 `bindings.ts` / `bindings.zod.ts` 同步）；`ChangeTestReport::annotate` 只收 owner 回调；`get_change_test_report` 签名与 `ChangeTestReport` 其余字段面不变；`FileTestReport.file` 注释口径为「执行根相对 POSIX 路径」。
- **AC-4 模块归属回填照常**：`module` 仍按 `anchor = exec_root.unwrap_or(root)` 读架构模型（`graph_view` + `OwnerIndex` 最长前缀）回填；模型不可读时全 `null` → 落「（未归属模块）」组，不隐藏文件；分组按 FQN 字典序。
- **AC-5 空态两态**：无筛选（查询串为空且未勾选「仅有突变结果」）且报告无任何文件 ⇒ 「报告中没有任何文件。」；有筛选且无命中 ⇒ 「没有符合筛选条件的文件。」；testid `test-report-no-files`；不渲染空 suite 卡。
- **AC-6 明确不动面**：`change_edit_set` 实现不动；`read_change_test_report` 路径归一（执行根相对 POSIX）与 `merge_files` 并集口径不动；报告树 JSON schema 不动；`use-change-test-report.ts` 与 `change-detail-view.tsx` 的 `testReportRevision` 不动；`desktop-mutation-testing` / `desktop-test-execution` 零改动。
- **AC-7 架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更；本相位不写 `.i.*` 与协议文件）；`packages/desktop/package.json` `version` patch +1（0.8.30 → 0.8.31），`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动。

## 风险

- **大列表渲染**：上一 change 定案的「不按 suite root 收窄」在 active 态同样生效——大 suite（样本 1579 行）全量渲染，`ModuleTable` 无虚拟滚动，接受大列表渲染（与归档态现状一致）。
- **active 态「只看本次变更」能力消失**：不再区分「本次变更触及的文件」，用户只能靠路径子串过滤；这是 D1/D3 的既定取舍（报告数据面本身无「本次变更」概念，编辑集口径与报告行口径本来就常不交）。
- **DTO 退役连锁**：`changed` 字段删除会推 `src/types/generated/` diff（bindings.ts / bindings.zod.ts）；实现轮 MUST 走 `bindings:export` 重导而非手改，并随同改协议声明 `lib.i.rs` 与字段面断言（归下游契约 / 实现相位）；生成物与 DTO 同包同版本发布，无跨版本兼容承诺。
- **文档口径随动**：模块文档 `Report.md`「变更范围与模块分组」「路径与筛选」两段需在实现轮随代码对齐；本相位不更新既有文档。
- **既有测试期望随基改**（explore「测试（随基改）」）：以 `changed` / 编辑集为断言的 Rust 用例与前端测试页签用例需随新语义重写（含「active 子目录执行根」「编辑集取数失败降级」等以编辑集为前提的用例）；测试由 test-design 章节定义，本相位不列测试文件。
- **本相位架构写面**：拓扑零改动 ⇒ 不落 `archi_element` / `archi_relation`、无文档初稿；两涉及模块的存量欠账（`protocolUnlinked` 等）属存量债，MUST NOT 在此补写。
