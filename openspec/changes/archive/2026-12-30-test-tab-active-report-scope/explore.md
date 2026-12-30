# 变更进行中测试 tab 改从报告读取范围（同已归档一致）

workflow_type: requirement

## 一句话

active（进行中）change 的测试页签也改成「从报告读范围」：不再走 vcs 编辑集（`change_edit_set`）过滤，`changed` 整列留空，直接展示报告 `plan.files` 全量并集 —— 与已归档 change 的现状一致。

## 现状（0.8.23）

```
get_change_test_report(root, id)                      src/commands/changes/mod.rs:461
  → locate_change（active 树 / archive 树）              location.dir + location.source
  → read_change_test_report(location.dir, exec_root)   crates/infra/checks/src/report_view.rs:174
        summary.json → plans[] → report.json / mutation-seg-*.json
        merge_files(source_files ∪ 突变文件) → plan.files（执行根相对 POSIX，BTreeMap 排序）
  → annotate_report(report, root, exec_root, archived)  src/commands/changes/mod.rs:520
        archived == true  → changed = None（不调 change_edit_set）
        archived == false → changed = change_edit_set(exec_root.unwrap_or(root), "HEAD").ok()
        module = OwnerIndex(graph_view(anchor)).owner_of(file)   ← 两条路径相同
```

```
前端 change-test-report-panel.tsx
  visibleFiles(plan, query, mutationOnly)               行 182-194
    changedKnown = plan.files.some(f => f.changed !== null)   行 186
    changedKnown && f.changed !== true → 过滤掉            行 188
  PlanCard：!changedKnown → 提示「无法判定本次变更范围（如已归档 change），显示报告全量文件。」  行 246-250
  ReportBody：changedOnly = 有任意 changed !== null → toolbar「· 仅本次变更」 行 323 / 365
  空态「本次变更未触及报告中的任何文件。」（plans 全被滤掉时） 行 380-381
```

| 状态 | 后端 `changed` | 前端展示 |
|---|---|---|
| active（进行中） | `Some(true/false)`（vcs 编辑集命中） | 只留 `changed === true` 的行 |
| archived（已归档） | `None` | `plan.files` 全量并集 + 「无法判定本次变更范围」提示 |

## 目标态（同已归档一致）

```
annotate_report:
  changed = None 恒（不再调 change_edit_set；所有 change 读路径零 git 写副作用）
  module  = OwnerIndex(graph_view(anchor)) 原样（anchor = exec_root.unwrap_or(root)）

前端:
  changedKnown 恒 false → 不过滤 → plan.files 全量并集
```

## 由来（上一个 change 的遗留）

`openspec/changes/archive/2026-12-28-test-tab-mutation-score-invisible`（0.8.23 发布）：

- 只对**归档**做了短路（AC-1），active 保持编辑集过滤（AC-2）。
- proposal「风险」/ design Q-3 明列未决：**active 态 ③ 残留** —— 编辑集 ∩ 报告行 = ∅（test-only / 只改 `.i.ts` / 只改测试文件）时 0 行 ⇒ 整卡被滤（「本次变更未触及报告中的任何文件」）。本需求即该残留的处置方向：active 也走报告全量。
- 附带事实：`change_edit_set` 会 `ensure_mutation_artifact_exclude` / `ensure_windows_reserved_exclude`（写 `.git/info/exclude`）+ `reset_staged_mutation_artifacts`；active 测试 tab 每次打开都会走它。改成报告全量后，测试 tab 读路径对**所有** change 零 git 写副作用。

## 影响面

### 后端

| 文件 | 现状 | 需改 |
|---|---|---|
| `src-tauri/src/commands/changes/mod.rs:505-512` | `archived = record.status == Archived \|\| location.source == Archive` 传 `annotate_report` | `archived` 判据失去作用（两条路径同归 `None`）；`ChangeStatus` / `queries::ChangeSource` 在 `get_change_test_report_inner` 的这处使用可删；`location.source` 不再消费（`location.dir` 仍要） |
| `src-tauri/src/commands/changes/mod.rs:520-539` `annotate_report` | `changed = if archived { None } else { change_edit_set(anchor, "HEAD").ok() }` | `changed` 恒 `None`（或直接删参数）；`vcs_runtime::ProcessArchiveVcs` 在此处不再使用（`use` 行要清）；`anchor` / `graph_view` / `OwnerIndex` / `report.annotate` 的 module 回填**不动** |
| `crates/infra/checks/src/report_view.rs:109-120` `FileTestReport.changed` | `Option<bool>` 三态 | 决策点 D1（见下） |
| `crates/infra/checks/src/report_view.rs:212-230` `ChangeTestReport::annotate` | `annotate(changed: Option<&[String]>, owner)` | 若退役字段：签名去掉 `changed`；若保留：仍传 `None` |
| `crates/infra/checks/src/lib.i.rs:109` 协议声明 | `changed` 注释「本 change 编辑集是否含该文件；空 = 无法判定（如归档 change 读不到基础提交）」 | 若退役字段 → 必须改协议声明；若保留 → 注释语义已陈旧（上次 D-5 冻结的债） |

### 前端 `src/views/changes/report/change-test-report-panel.tsx`

- `visibleFiles` 行 182-194：`changedKnown` / `changed !== true` 过滤 → 不再需要（或恒 false 保留）。
- `PlanCard` 行 246-250：`test-report-unknown-change` 提示「无法判定本次变更范围（如已归档 change），显示报告全量文件。」→ 若所有 change 都全量，提示恒显且语义错位（不再是「无法判定」），需删或改文案。
- `ReportToolbar` 行 323：`changedOnly && ' · 仅本次变更'` → 恒不出现，可删。
- `ReportBody` 行 365：`changedOnly` 计算 → 可删。
- 行 380-381：`test-report-no-changed`「本次变更未触及报告中的任何文件。」→ 该空态不再可达（不过滤了）；但 `plans` 过滤 `files.length > 0 || error !== null` 在「报告里一个文件都没有」时仍会把卡滤掉，需决定是否保留一个空态文案（如「报告中没有任何文件」）。

### 测试

- 后端 `src-tauri/src/commands/changes/mod_test.rs`：
  - `测试报告_变更集与模块归属回填`（active 编辑集命中/未命中断言）
  - `测试报告_active编辑集取数失败降级为变更缺席且不报错`
  - `测试报告_active空编辑集全判未变更`
  - `annotate_report_归档短路零编辑集副作用且active分支原样`（断言 active 分支走 `change_edit_set` + `.git/info/exclude` 被 ensure）
  - 归档短路相关（不调 change_edit_set / changed 全 None）—— 可推广为「所有 change」
- 后端 `crates/infra/checks/src/report_view_test.rs`：`annotate_回填变更范围与模块归属`；D-5 的字段注释冻结断言（若动注释）；`FileTestReport_camelCase序列化字段面逐字不变`（lib_test.rs，若退役字段）
- 前端 `src/views/changes/change-detail-view.test.tsx` 测试页签：
  - 「应在切换页签时取数一次并渲染 suite 汇总与逐文件行」——断言只留 1 行（changed=true）
  - 「变更范围不可知时显示全量文件并给出提示」——提示恒显后的期望
  - 「本次变更未触及报告文件时应呈空态而非空卡」——空态不再可达

### 规格 / 文档

- `openspec/specs/desktop-test-report-view/spec.md` 的 Requirement「仅展示本次变更触及的文件并按模块分组」：active 编辑集过滤 / 「变更范围不可知」/「全被过滤时的空态」三条 Scenario 与正文要重写；Module Contract 的 `annotate_report` 行要改。
- `.dev-team/architecture/models/Desktop/Views/Changes/Report.md:31-34`「变更范围与模块分组」段（「只留本次变更」「范围不可知」两句）要改。
- 版本纪律：`packages/desktop/package.json` patch +1（0.8.23 → 0.8.24）。

## 决策点

- **D1 · `changed` 字段去留**
  - A 保留字段、恒 `None`：后端改动最小（`annotate_report` 一行），DTO / bindings / zod / 协议文件零改动；但字段永远 null 是死列，前端 `changedKnown` 死代码、提示文案需重写。
  - B 退役字段（`FileTestReport.changed` 删除，`annotate` 只留 owner）：干净，但 DTO 变化 → 重导 bindings（`src/types/generated/` diff）+ 改 `lib.i.rs` 协议声明 + `lib_test.rs` 字段面断言 + `bindings/mod_test.rs`。
- **D2 · 提示文案与空态**
  - `test-report-unknown-change` 恒显文案是删掉（全量成为常态、无需提示）还是改成中性说明？
  - `test-report-no-changed`「本次变更未触及报告中的任何文件」空态名不副实：删掉，还是改写成「报告中没有任何文件」（报告本身无文件时）。
- **D3 · 「范围」= 报告 `plan.files` 全量并集**
  - 不按 suite root 收窄（沿用上一 change 的「不收窄」定案：样本 1579 行）；范围 = `source_files` ∪ 突变文件（执行根相对 POSIX）。
- **D4 · `module` 归属回填不动**
  - `anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex` 与 `changed` 无关，原样保留（归档回落主仓根，active 用 worktree）。
- **D5 · 是否同步清掉 `.i.rs` / 模块文档的陈旧注释**
  - 上次 D-5 冻结的 `FileTestReport.file`（「工作区相对 POSIX 路径」）/ `changed` 两处 specta 注释与协议声明注释，本 change 若动 DTO 就顺带对齐。

## 代码锚点速查

| 锚点 | 位置 |
|---|---|
| `get_change_test_report` / `_with` / `_inner` | `packages/desktop/src-tauri/src/commands/changes/mod.rs:461-512` |
| `annotate_report` | `packages/desktop/src-tauri/src/commands/changes/mod.rs:520-539` |
| `FileTestReport` / `annotate` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs:109-120 / 212-230` |
| 协议声明 | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs:102-120` |
| `change_edit_set`（写副作用） | `packages/desktop/src-tauri/crates/infra/vcs/src/git.rs:883-897` |
| 前端面板 | `packages/desktop/src/views/changes/report/change-test-report-panel.tsx` |
| 取数 hook | `packages/desktop/src/views/changes/report/use-change-test-report.ts` |
| 页签挂载与重取键 | `packages/desktop/src/views/changes/change-detail-view.tsx:255-315 / 401-440` |
| 规格 | `openspec/specs/desktop-test-report-view/spec.md` |
| 模块文档 | `.dev-team/architecture/models/Desktop/Views/Changes/Report.md:31-34` |
| 上次 change 存档 | `openspec/changes/archive/2026-12-28-test-tab-mutation-score-invisible/`（proposal 风险 / design Q-3） |

## 裁定（用户裁决 + 文案裁定）

- **D1 字段退役**：`FileTestReport.changed` 删除，`ChangeTestReport::annotate` 只留 owner 回填。
- **D2 文案由我裁定**（见下表）。
- **D3 范围**：报告 `plan.files` 全量并集（`source_files` ∪ 突变文件，执行根相对 POSIX），不按 suite root 收窄。

### 文案裁定

| 位置 | 现状 | 裁定 |
|---|---|---|
| 卡内提示 `test-report-unknown-change`（面板行 246-250） | 「无法判定本次变更范围（如已归档 change），显示报告全量文件。」 | **删除**：全量成为常态，没有「无法判定」需要解释 |
| 整片空态 `test-report-no-changed`（面板行 380-381） | 「本次变更未触及报告中的任何文件。」 | **拆两态**：无筛选（`query.trim() === '' && !mutationOnly`）→「报告中没有任何文件。」；有筛选 →「没有符合筛选条件的文件。」；testid 改 `test-report-no-files` |
| toolbar 后缀（面板行 323） | `{changedOnly && ' · 仅本次变更'}` | **删除**（连同 `changedOnly` 计算与 prop） |

空态两态的判据：`ReportBody` 的 `plans` 过滤 `files.length > 0 || error !== null` 后为空；此时看 `query.trim() !== '' || mutationOnly` 区分「报告本身无文件」与「筛选无命中」。

## 退役连锁面（已核实）

### 后端 Rust

| 文件 | 改动 |
|---|---|
| `crates/infra/checks/src/report_view.rs` | `FileTestReport` 删 `changed` 字段（行 115-116 字段 + specta 注释）；`merge_files` 两处 `changed: None` 初始化删（行 390 / 402 附近）；`ChangeTestReport::annotate` 签名改 `annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`，体内只 `file.module = owner(&file.file);`（`BTreeSet` 临时量删）；`annotate` doc 改。**顺带对齐上次 Q-1 冻结的陈旧注释**：`FileTestReport.file` 的 specta 注释「工作区相对 POSIX 路径（归一失败时保留工具报告原样）」→「执行根相对 POSIX 路径（…）」 |
| `crates/infra/checks/src/lib.i.rs`（手写协议文件） | `FileTestReport` 删 `pub changed: Option<bool>;` 及其注释（行 111-112）；`file` 字段注释同改「执行根相对 POSIX 路径（归一不中时保留报告原样）」（行 103） |
| `src/commands/changes/mod.rs` | `get_change_test_report_inner`：删 `archived` 判据（`record.status == ChangeStatus::Archived \|\| location.source == queries::ChangeSource::Archive`，行 505-506）→ `annotate_report(&mut report, root, exec_root)`；`annotate_report` 删 `archived: bool` 参数与 `changed` 计算（行 528-537），`anchor` / `graph_view` / `OwnerIndex` / `report.annotate(...)` 保留，doc 重述「不取编辑集（零 git 写副作用），只回填归属」 |

导入核查：`ChangeStatus` 仍在 271 行用（`use` 保留）；`queries` 仍在 98 / 155 行用（保留）；`ProcessArchiveVcs` 是全路径调用无 `use` 行，删除后零 unused import；`vcs_runtime` crate 仍用 `ProcessWorktree`（依赖保留）。`location.source` 不再读（`location.dir` 仍用）。

### 生成物

- `src/types/generated/bindings.ts`：`FileTestReport` 的 `changed: boolean | null` 行消失；`file` 字段注释更新。
- `src/types/generated/bindings.zod.ts`：`FileTestReportSchema` 的 `get changed() { return z.boolean().nullable(); },` 行消失。
- 重导：`pnpm run -C ./packages/desktop bindings:export`（含 `bindings:zod-check`）。
- `bindings/mod_test.rs` 类型名清单含 `FileTestReport`（名仍在，无字段断言 → 零改）。

### 前端 `src/views/changes/report/change-test-report-panel.tsx`

- `visibleFiles`（行 182-194）：返回 `FileTestReport[]`，删 `changedKnown` 与 `changed !== true` 过滤；只留 `mutationOnly` 与 `query`。
- `PlanCard`（行 196-203 / 246-250）：删 `changedKnown` prop 与 `test-report-unknown-change` 提示块。
- `ReportToolbar`（行 283 / 292 / 323）：删 `changedOnly` prop 与「· 仅本次变更」。
- `ReportBody`（行 365 / 372 / 380-381 / 390）：删 `changedOnly` 计算与传参；空态拆两态 + testid 改 `test-report-no-files`。

### 测试（随基改）

- `crates/infra/checks/src/report_view_test.rs`：
  - `annotate_回填变更范围与模块归属` → 只测 module（改名）
  - `annotate_变更集缺席整列留空且模块仍回填` → 删 / 并入上条
  - `annotate_空编辑集全判未变更` → 删
  - `annotate_非归一形态路径不误命中` → 删
  - `annotate_无主文件module为None行保留` → 去 `changed` 断言
  - `report_view冻结面与死代码清理`：D-5 的 `FileTestReport.changed` 注释断言删；`file` 注释断言改新口径
- `crates/infra/checks/src/lib_test.rs`：`FileTestReport_camelCase序列化字段面逐字不变` 去 `changed` 键
- `src/commands/changes/mod_test.rs`：
  - 删 / 改（changed 或编辑集断言）：`测试报告_变更集与模块归属回填`、`测试报告_归档组合样本_并集1579行且突变分可见且changed整列缺席`、`测试报告_状态已归档但worktree树仍在时仍短路`、`测试报告_仅归档树定位时仍短路`、`测试报告_归档短路反证_主仓未提交改动不进编辑集`、`测试报告_归档读路径零git写副作用且active对照组被追加`（**语义反转**：active 也不再追加 exclude）、`测试报告_active子目录执行根_编辑集与报告键逐字相等`、`测试报告_active只留变更文件的数据面_两行命中八行未命中`、`测试报告_active编辑集取数失败降级为变更缺席且不报错`（→ 非 git 仓也能读报告）、`测试报告_active空编辑集全判未变更`、`annotate_report_归档短路零编辑集副作用且active分支原样`
  - 保留：`测试报告_执行根记录按id寻址命中`、`测试报告_归档目录按id寻址命中`、`测试报告_空态与异常分流`、`测试报告_归档短路下归属回填照常`、`测试报告_按模块分组回填面_两元素各归其FQN且无主文件为None`
- 前端 `change-detail-view.test.tsx` 测试页签：fixture 删 `changed` 两行（3938 / 3955）；「切换页签…渲染 suite 汇总与逐文件行」改断言 2 行全量；「变更范围不可知…提示」删 / 改「恒全量零提示」；「本次变更未触及报告文件…空态」改「报告零文件 → 空态」；路径过滤 / 仅有突变两条保留（断言新文案与 testid）

### 规格 / 文档 / 版本

- `openspec/specs/desktop-test-report-view/spec.md`：Requirement「仅展示本次变更触及的文件并按模块分组」重写（去编辑集过滤 / `changed` / 「范围不可知」/「全被过滤空态」；保留模块分组；新增报告零文件空态与筛选无命中空态）；Module Contract 三行（`annotate_report` / `annotate` / `change-test-report-panel.tsx`）与「模块增量」小节更新；「数据源与空态语义」的「归档 change 可达」保留。
- `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`：「变更范围与模块分组」段 → 「模块分组」（删「只留本次变更」「范围不可知」两句）；「路径与筛选」段改「执行根相对 POSIX 串」、两项筛选、新空态文案。
- `ChecksRuntime.md` / `Shell.md`：零相关描述（零改动）。
- `packages/desktop/package.json`：`0.8.23` → `0.8.24`（patch +1）；`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 不随动。

### 明确不动

- `change_edit_set` 实现（突变门禁 `steps.rs:251` 仍用，`git.rs:883` 零改）。
- `read_change_test_report` 路径归一（执行根相对，上次已定）与 `merge_files` 并集口径。
- `module` 归属回填（`anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex`）。
- 报告树 JSON schema / `get_change_test_report` 签名 / `use-change-test-report.ts` / `change-detail-view.tsx` 的 `testReportRevision`。
- 架构模型拓扑（`FileTestReport` 不在任何 relation 的 `types` 列，零拓扑改动）。
