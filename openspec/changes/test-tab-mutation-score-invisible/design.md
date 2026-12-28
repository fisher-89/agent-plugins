# 设计: test-tab-mutation-score-invisible

> **输入**：`proposal.md`（2 个涉及模块 / 6 个禁止修改模块 / AC-1…AC-6）、`specs/desktop-test-report-view/spec.md`（MODIFIED 两条需求 + Module Contract）与 `explore.md`（§3 三层根因 / §4 定案 / §5 并集口径 / §6 关键代码位置 / §7 测试影响 / §9 未决）。
> **本相位落盘范围**：只产出本 `design.md` 与 `tasks.md`。**拓扑零改动**：不调 `archi_element` / `archi_relation`，模型声明（`.dev-team/architecture/graph/model/*.toml`）逐字不动（零新元素 / 零新边 / 零 `kind` 变更）。**契约资产零改动**：不写 `.i.*`（AC-6）、不更新模块文档（既有 `ChecksRuntime.md` / `Shell.md` 不描述读面路径基准与回填短路，已核零命中）、不重导 bindings（AC-5）；不调 `archi_contract`。**接口面处置**：两个涉及模块均记 **接口面留白 / 无可用契约**（见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。
> **改动性质**：两处 Rust 源码改动（报告读面路径归一基准 + 命令层归档短路）+ 一处版本号 patch；零新文件、零新类型、零 DTO 形状变化、零前端改动、零配置键变化。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 2 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 读数，**无重分组**）：`Backend.Infra.ChecksRuntime`（`./packages/desktop/src-tauri/crates/infra/checks/`，入口 `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`）/ `Backend.Shell`（`./packages/desktop/src-tauri/src/`，入口 `packages/desktop/src-tauri/src/lib.rs`）。proposal 的 `预期 path` 与模型声明值逐字一致。 |
| `### 禁止修改模块` 6 组 | 按 `archi_detail` 覆盖翻成文件（见 `### 禁止修改文件`）；均不进变更清单，本变更对六者零改动。 |
| 模型声明（`.dev-team/architecture/graph/model/*.toml`） | **零改动**：零新元素 / 零新边 / 零 `kind` 变更 / 零 `api` 补写；`path` / `entry` / `api` 三态与代码磁盘事实一致（两模块 `resolvedEntry` 可用，派生协议文件均在盘）。起点 `archi_check`：`status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空；存量 `undeclaredDependency` 1（`Backend.Shell → Backend`，`bindings/zod.rs:27`）、`protocolUnlinked` 2（两涉及模块）、`suppressed` 2 与 `artifacts.unformatted` 23 / `orphaned` 4 属存量读数，本相位与实现相位均不处置）。 |
| 契约资产（本次 change） | **零改动**：两份既有协议文件（`crates/infra/checks/src/lib.i.rs` / `src/lib.i.rs`）与两份既有模块文档（`ChecksRuntime.md` / `Shell.md`）在盘、零改动；不写新 `.i.*`；协议头注释块不刷（`artifacts.unformatted` / `orphaned` 是存量读数）。**三处陈旧文案冻结**（D-5 / D-6 → Q-1）。 |
| 接口面状态（留白 / 无可用契约） | 两个涉及模块**均记接口面留白 / 无可用契约**：「公共函数 / API」与「类型定义」两表零新增 / 零修改条目（改动全在私有函数与内部实现：`read_plan` 的 base 派生、`normalize_path` 的回退匹配、私有 `annotate_report` 增参 + 归档短路）；既有协议文件无条目需要对齐。 |
| 规格文本面 | 能力 delta 已在 `openspec/changes/test-tab-mutation-score-invisible/specs/desktop-test-report-view/spec.md` 定稿，全量合并进基线归归档 `spec_sync_prompt`（幂等）；实现相位 MUST NOT 手抄 delta 正文、不改 `openspec/specs/**`（`openspec/**` 在模型 exclude 清单）。 |
| 数据面 / 配置 | 零配置键 / 默认值变化：`config.schema.json` 镜像与 `.dev-team/config.json` 逐字不动。 |
| 版本纪律 | `packages/desktop/package.json` `version` `0.8.22` → `0.8.23`（patch +1，实现相位；`archi_resolve` 读数：`packages/desktop/package.json` 无元素覆盖）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行（`0.1.0`）不随动（两文件均归 `Backend` 包覆盖，零改动）。 |
| 术语 / 文案影响面普查 | 在两涉及模块覆盖内 grep 旧口径（`工作区相对`、`suite 相对`、`join_plan_root`、`change_edit_set`、`annotate`）：命中面 = `report_view.rs` 的 7 处 doc 注释（行 10 / 109 / 115-116 / 169 / 214 / 370 / 410）与 2 处实现（行 242 `read_plan` base 派生、行 446-451 `join_plan_root`）与 `commands/changes/mod.rs` 的 `annotate_report`（行 510 / 514-539）；测试文件（`report_view_test.rs` / `commands/changes/mod_test.rs`）的旧期望归测试相位（不入本清单）。**落在本清单文件之外的三个陈旧面（冻结 → Q-1）**：协议文件 `crates/infra/checks/src/lib.i.rs:101 / 109`（`FileTestReport.file` / `changed` 声明注释）；`report_view.rs:109 / 115-116` 两处 **specta DTO 字段注释**（随 `bindings:export` 进 `packages/desktop/src/types/generated/bindings.ts:2195 / 2202`，改它会把生成物推出 diff，违 AC-5，D-5）；`Desktop.Views.Changes.Report` 的模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`（「变更范围与模块分组」与「路径与筛选」两段；属禁止修改模块，D-6）。`openspec/specs/desktop-test-report-view/spec.md` 的旧口径由 delta 覆盖（归档合并，不在实现相位改）。 |
| 生成物与写盘 | `src/types/generated/` 零 diff（D-5；`pnpm run check` 内含 `bindings:export`，复跑后对拍）；零新写盘面（归档读面反而去掉一条隐式 git 写）。 |
| 既有测试期望随基改 | 不入本清单、不写测试任务（proposal §7）：`report_view_test.rs` 两条以 suite 相对为期望的用例（`读面_覆盖与突变按归一路径合并` / `读面_路径归一大小写不敏与反斜杠`）与 `annotate_回填变更范围与模块归属` 随 ② 改基；`commands/changes/mod_test.rs` 的 `测试报告_变更集与模块归属回填` 复核 + 新增归档短路用例；corpus golden 不动。归 test-design / test-gen 相位。 |

### 契约资产与接口面处置（接口面留白 / 无可用契约）

**结论**：两个涉及模块的「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**——本变更两处代码改动全在私有函数与内部实现（`read_plan` 的 base 派生、`normalize_path` 的子串回退匹配、私有 `annotate_report` 增 `archived: bool` 参数 + 归档短路），对外导出名 / 签名 / 类型形状逐字不变 ⇒ 两组均记 **接口面留白 / 无可用契约**，本变更**不写 `.i.*`**、不改既有协议文件与模块文档（AC-6）。

**原因**：

1. 无新增 / 修改的对外条目：无 op 增删、无类型形状 / 字段变化、无 relation 变化；`read_change_test_report` / `ChangeTestReport::annotate` 的签名与出参零变化，`get_change_test_report` 签名与返回 DTO 零变化。
2. 既有模块文档（`ChecksRuntime.md` / `Shell.md`）不描述报告读面的路径基准或回填短路（已核 `工作区相对` / `suite 相对` / `change_edit_set` 零命中），无陈旧口径需随动 ⇒ 零改动。
3. 协议文件是手写真相；本变更无对外面变化 ⇒ 协议文件零改动、`archi_contract(action = "format")` 不调用（`unformatted` / `orphaned` 存量读数归下游契约相位）。
4. 三处**已存在但本次冻结**的陈旧文案（协议声明注释 / specta 字段注释与生成绑定 / 禁止修改模块的模块文档）见 Q-1——不在本变更处置，MUST NOT 静默纳入清单。
5. T14 一致性核对对本变更**无新增 / 修改条目可对**（两表零条目，降级路径成立）。

| 模块 FQN | 协议文件（在盘） | 接口面处置 | 原因 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型） | **接口面留白 / 无可用契约** | 报告读面路径基准改动在私有函数与内部实现；`FileTestReport` / `PlanTestReport` / `ChangeTestReport` 字段名与形状逐字不变；协议文件零改动（AC-6） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/lib.i.rs`（既有命令面 ops / 28 具名类型） | **接口面留白 / 无可用契约** | 仅私有 `annotate_report` 增参 + 归档短路；`get_change_test_report` 签名与返回 DTO 零变化；协议文件零改动（AC-6） |

### 决策留痕（本相位裁定）

| # | 议题 | 裁定 |
|---|---|---|
| **D-1** | 归档判据取哪个信号（`record.status` / `location.source` / `exec_root` 为空） | **双信号并集**：`archived = record.status == ChangeStatus::Archived \|\| location.source == queries::ChangeSource::Archive`。仅看 `location.source` 会被 D11 同名共存场景盖掉（`locate_change` 先探 active 树，归档记录 + 同名 active 目录会返回 `Active`）；仅看 `exec_root` 空会漏存量归档行（旧归档记录 `worktree` 列仍携路径，见 `mod_test.rs:1563 / 2899`）。`ChangeStatus` 已在 `use workflow::state::ChangeStatus;`，`ChangeSource` 经 `queries::ChangeSource` 取（`queries` 已 `self` 导入，`queries/mod.rs` 再导出），零新 `use`。 |
| **D-2** | 归档短路的作用面 | 只短路 `changed` 一列：`owner` 归属回填照旧（`anchor = exec_root.unwrap_or(root)`，归档回落主仓根，与 `archi::dto::graph_view(anchor)` 同一锚）；`archi` 模型不可读时 `module` 整列缺席的既有降级不变。 |
| **D-3** | `/<suite root>/` 子串回退的大小写口径 | **改大小写不敏感**（ASCII 折叠，与 `strip_prefix_ignore_case` 同口径；新增私有 `find_substring_ignore_case(haystack: &str, needle: &str) -> Option<usize>`，窗口经 `str::get` 对齐 char 边界，避免多字节中间切片）。理由：AC-3 / delta Scenario「含 `/<suite root>/` 段且大小写不一致」要求仍能回退；现状 `posix.find(&needle)` 是大小写敏感的，不满足。原「反斜杠形式 needle」在 `replace('\\', "/")` 之后恒不命中，随本次删去（零行为变化）。 |
| **D-4** | `normalize_path` / `merge_files` 签名 | 均**不变**：`merge_files(base: Option<&Path>, plan_root: &str, …)` 由 `read_plan` 直接传 `exec_root`（删 `let base = exec_root.map(… join_plan_root(…))` 派生）；删私有 `join_plan_root`（不再有消费者，留着会 dead_code 告警；`PathBuf` 导入仍被 `read_file_mutations` 使用）。 |
| **D-5** | `report_view.rs` 两处 specta DTO 字段注释（`FileTestReport.file` 行 109「工作区相对 POSIX 路径」/ `changed` 行 115-116「例如归档 change 的主仓 diff 读不到基础提交」）是否随语义更新 | **不更新（冻结）**：specta 把字段 doc 注释带进生成绑定（`bindings.ts:2195 / 2202`），改它就得重导、把 `bindings.ts` 推出 diff，违 AC-5「`src/types/generated/` 零 diff」。只改**不出线**的注释（模块头、`read_change_test_report`、`annotate`、`merge_files`、`normalize_path`）。陈旧口径记 Q-1。 |
| **D-6** | 协议声明注释与模块文档的陈旧口径 | 协议文件 `lib.i.rs:101 / 109` 两处声明注释同属陈旧口径，但 AC-6 禁写 `.i.*` ⇒ 零改动；模块文档 `Report.md` 属禁止修改模块 `Desktop.Views.Changes.Report` ⇒ 零改动。两者记 Q-1，MUST NOT 静默纳入。 |
| **D-7** | 前端是否需要改动 | **零改动**（已核现状）：`change-test-report-panel.tsx:186` 的 `changedKnown = plan.files.some((file) => file.changed !== null)` 在 `changed` 全 `null` 时为 `false` ⇒ 行 188 不过滤、行 246 出 `test-report-unknown-change` 提示、行 365 的 `changedOnly` 为 `false`；`plans` 过滤（行 362：`files.length > 0 \|\| error !== null`）在不过滤时不会把 suite 卡滤掉。归档态行为完全由后端 `changed = None` 驱动（AC-1）。 |
| **D-8** | `read_plan` 的 `base` 与 `root` 关系 | `root` 仍传 `merge_files` 与 `PlanTestReport.root`：子串回退（`/<suite root>/`）与出线 `root` 继续需要它；`base` 只服务「绝对路径前缀剥离」，基准换执行根 ⇒ `file.file` = 执行根相对 POSIX，与 Stryker 键（exec_dir 实测 = exec_root）、编辑集（`change_edit_set(exec_root, "HEAD")`）、归属模型（`graph_view(exec_root)` 的 path 基准）同形。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 归档短路（①） | C2（`annotate_report` 归档短路 → `changed = None`、零 `change_edit_set` 调用）+ C1（归档 `exec_root = None` 走 `/<suite root>/` 子串回退 → `perfLog.ts` 归一为 `applications/spreadsheet/core/app/perfLog.ts`，与 Stryker 键合并成一行）；前端零改动已核（D-7：`changedKnown = false` ⇒ 不过滤 + `test-report-unknown-change` 提示） |
| AC-2 active 不受影响 | C2（非归档分支原样 `change_edit_set(anchor, "HEAD").ok()`，`anchor = exec_root.unwrap_or(root)`；`report.annotate` 三态语义不动） |
| AC-3 键基准统一（②） | C1（`read_plan` base = `exec_root`；`normalize_path` 按执行根前缀剥离 + `/<suite root>/` 子串回退（大小写不敏感，D-3）+ 均不中保留原串；root 空 / `.` 行为不变） |
| AC-4 并集完整 | C1（`merge_files` 并集与排序不变：`source_files` 与 mutations 各按归一后键进同一 `BTreeMap`，同键合并不重复计行；无 `mutation-seg` 时仅 `source_files`） |
| AC-5 DTO / 前端零变化 | D-5（冻结 specta 字段注释）；「公共函数 / API」与「类型定义」零条目；`src/types/generated/` 零 diff（`pnpm run check` 复跑对拍）；前端文件零改动（禁止修改模块） |
| AC-6 架构与版本纪律 | C3（`package.json` `0.8.22` → `0.8.23`）；模型声明 / `.i.*` / 模块文档零改动（对齐说明 / 禁止修改文件）；`tasks.md` 阶段 3 收口对账 |

## 架构组件 (Architecture Components)

### C1 · 报告读面路径归一基准改执行根（`packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs`）

- **职责**：② 键基准统一——覆盖侧绝对路径改按**执行根**前缀剥离（不再拼 suite root），`file.file` 统一为**执行根相对 POSIX**，与编辑集 / Stryker 键 / 归属模型同形；`/<suite root>/` 子串回退保留并改大小写不敏感（归档 / 旧 worktree 路径）；并集口径（`source_files` ∪ 突变文件）不变。
- **具体改动**：
  1. `read_plan`（行 242）：删 `let base = exec_root.map(|exec_root| join_plan_root(exec_root, root));`；行 264 改 `let files = merge_files(exec_root, root, &source_files, &file_mutations);`（`merge_files` 签名不变，第一参收发 `exec_root: Option<&Path>`）。
  2. 删私有 `join_plan_root`（行 446-451，行 445 的 doc 同删）；`std::path::PathBuf` 导入保留（`read_file_mutations` 仍用）。
  3. `normalize_path`（行 416-434）：步骤 2 的 base 含义由「执行根 + suite root」改「执行根」（调用方已改）；步骤 3 的 `/<suite root>/` 子串匹配由 `posix.find(&needle)`（大小写敏感）改**大小写不敏感**（新增私有 `find_substring_ignore_case(haystack: &str, needle: &str) -> Option<usize>`，按 `char_indices` 滑窗 + `str::get(index..index + needle.len())` 对齐 char 边界 + `eq_ignore_ascii_case`；D-3）；删去 POSIX 化后恒不命中的反斜杠 needle（单一 needle `/{plan_root}/`）；`plan_root` 空 / `.` 不生效与「均不中保留 POSIX 化原串」两条逐字保留。
  4. 不出线 doc 注释随动（行 10 模块头 / 行 167-169 `read_change_test_report` / 行 212-216 `ChangeTestReport::annotate` / 行 370 `merge_files` / 行 410-415 `normalize_path`）改「执行根相对 POSIX」口径。
- **不变量**：`FileTestReport` / `PlanTestReport` / `ChangeTestReport` / `FileCoverageView` / `MutationCountsView` 等类型形状与字段名逐字不变（AC-5）；`merge_files` 的并集、排序与 `annotate` 的映射语义不变；**`FileTestReport.file`（行 109）与 `changed`（行 115-116）的 specta 字段注释 MUST NOT 改**（D-5）。
- **依赖**：无新依赖（`checks::aggregate::mutation_score` / `checks::model::*` / `foundation::layout` 既有使用不动）。
- **技术**：Rust 私有函数改动；纯读、零写盘、零 spawn。

### C2 · 命令层归档短路（`packages/desktop/src-tauri/src/commands/changes/mod.rs`）

- **职责**：① 归档短路——归档 change 的报告回填**不调** `change_edit_set`（读路径零 git 写副作用）⇒ `changed = None`（整列留空）；active 仍走原路（`change_edit_set(exec_root.unwrap_or(root), "HEAD").ok()`）。
- **具体改动**：
  1. `get_change_test_report_inner`（行 485-512）：`locate_change` 命中后求 `let archived = record.status == ChangeStatus::Archived || location.source == queries::ChangeSource::Archive;`（D-1），改调 `annotate_report(&mut report, root, exec_root, archived)`（行 510）。
  2. `annotate_report`（行 520-539）：签名增 `archived: bool`；`let changed = if archived { None } else { vcs_runtime::ProcessArchiveVcs::new().change_edit_set(anchor, "HEAD").ok() };`；`anchor`、`archi::dto::graph_view(anchor)`、`OwnerIndex::build` 与 `report.annotate(...)` 回填原样不动（D-2）。
  3. `annotate_report` 的 doc（行 514-519）重述：归档 change 不取编辑集（主仓此刻 diff 与归档 change 无关，且取数会写主仓 `.git/info/exclude`）⇒ `changed` 整列留空；取数失败仍降级为未标注而非报错；归属按执行根读取（归档回落主仓根），与报告路径同一坐标系。
- **不变量**：`get_change_test_report` / `get_change_test_report_with` 签名与返回 DTO 零变化（AC-5）；active `changed` 三态语义（`Some(true)` / `Some(false)` / `None`）不变（AC-2）；owner 回填不变。
- **依赖**：`workflow::queries::ChangeSource`（经既有 `queries` 导入路径取）、`workflow::state::ChangeStatus`（已在 `use` 行）、`vcs_runtime::ProcessArchiveVcs`（既有使用）；零新依赖。
- **技术**：Rust 私有函数增参与条件分支；零新 IO（归档路径反而少一次 git 调用）。

### C3 · 版本与收口（`packages/desktop/package.json`）

- **职责**：AC-6 版本纪律——`version` `0.8.22` → `0.8.23`（patch +1）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动。
- **依赖**：AGENT.md 版本纪律。
- **技术**：JSON 一行改动；收口 `git diff --stat` 对账（`src/types/generated/` 零 diff）。

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**；路径均为 repo 相对。`### 模块 <FQN>` 的 `入口` / `覆盖` 取 `archi_detail` 读数、`修改意图` 取单值四态；**子表不含「测试单元」列**。**契约资产**：本变更零改动（接口面留白 / 无可用契约），不入文件表。**测试文件**：不入本清单（proposal §7：测试由 test-design 章节定义），既有测试期望随基改在模块下以注记说明。`### 禁止修改文件` 不进清单。

### 模块 `Backend.Infra.ChecksRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/checks/`（单条）
- **修改意图**：`修改行为`（逐文件路径基准由 suite 相对改执行根相对；`/<suite root>/` 子串回退改大小写不敏感；公开类型 / 签名 / 字段面零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：无导出签名与类型形状变化，改动全在私有函数与内部实现；`lib.i.rs` 与 `ChecksRuntime.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | ② 键基准统一（C1）：`read_plan` 删 `base = exec_root.map(join_plan_root(exec_root, root))`（行 242），`merge_files` 直收 `exec_root`（行 264）；删私有 `join_plan_root`（行 445-451）；`normalize_path`（行 416-434）按执行根前缀剥离（`strip_prefix_ignore_case` 不动），`/<suite root>/` 子串回退改大小写不敏感（新增私有 `find_substring_ignore_case`，ASCII 折叠），删死反斜杠 needle（D-3）；不出线 doc 注释随动（行 10 / 167-169 / 212-216 / 370 / 410-415）；**MUST NOT 改**行 109 / 115-116 两处 specta 字段注释（D-5） | AC-3 / AC-4（并集口径零变化） |

**既有测试期望随基改（不入本清单，归测试相位）**：`report_view_test.rs` 的 `读面_覆盖与突变按归一路径合并`（`src/a.ts` → `app/src/a.ts` 形态）、`读面_路径归一大小写不敏与反斜杠`（→ `App/src/a.ts` 形态）、`annotate_回填变更范围与模块归属`（`root="app"` + 手写 `src/a.ts` 掩盖错位 → 同步改）；归档（`changed = None` → 全 `None`）新用例由测试相位承接；corpus golden 不动。

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/src/`（单条）
- **修改意图**：`修改行为`（归档 change 的报告回填短路：不调 `change_edit_set`、`changed = None`；active 路径与公开面零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：`get_change_test_report` 签名与返回 DTO 零变化，仅私有 `annotate_report` 增参 + 归档短路；`src/lib.i.rs` 与 `Shell.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/changes/mod.rs` | ① 归档短路（C2）：`get_change_test_report_inner`（行 485-512）增 `archived = record.status == ChangeStatus::Archived \|\| location.source == queries::ChangeSource::Archive`（D-1）；`annotate_report`（行 520-539）签名增 `archived: bool`，`changed` 改 `if archived { None } else { change_edit_set(anchor, "HEAD").ok() }`（锚点、`archi::dto::graph_view` 与 `OwnerIndex` 回填不动，D-2）；`annotate_report` doc（行 514-519）重述归档短路与归属锚 | AC-1 / AC-2 |

**既有测试期望随基改（不入本清单，归测试相位）**：`commands/changes/mod_test.rs` 的 `测试报告_变更集与模块归属回填`（`root="src-tauri"` + 相对路径 `src/a.ts`，按新基准复核）；归档短路（不调 `change_edit_set`、`.git/info/exclude` 零写入、`changed` 全 `None`）新用例由测试相位承接。

### 无归属

不属于任何模块分组的文件：

| 路径 | 原因 | 具体修改 / 零动作 |
|---|---|---|
| `packages/desktop/package.json` | 无元素覆盖（`archi_resolve`：`element = null`，`Desktop` 只覆盖 `packages/desktop/src/`） | 实现相位 `version` patch +1：`0.8.22` → `0.8.23`；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动（AC-6） |
| `openspec/specs/desktop-test-report-view/spec.md` | `openspec/**` 在模型 exclude 清单（`archi_resolve` excluded = `openspec/**`） | **零改动**：基线仍为旧口径（`工作区相对 POSIX 路径` / `执行根 + suite root` 剥离），由 change 目录 delta 覆盖；全量合并进基线归归档 `spec_sync_prompt`（幂等），实现相位 MUST NOT 手抄 delta 正文 |
| `openspec/changes/test-tab-mutation-score-invisible/**` | `openspec/**` exclude | change 自己的文稿：`proposal.md` / `explore.md` / `specs/**` 已定稿（只读）；本相位产出 `design.md` / `tasks.md`；实现相位零改动 |
| `.dev-team/architecture/**`（`graph/model/*.toml` / `models/**/*.md` / 协议文件） | `.dev-team/**` 无元素覆盖（`archi_resolve`：`element = null`） | **零改动**（拓扑零改动、契约资产零改动；不调 `archi_element` / `archi_relation` / `archi_contract`；三处陈旧文案见 Q-1） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（均**零改动**；确需改动须回 proposal 裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Infra.VcsRuntime` | `./packages/desktop/src-tauri/crates/infra/vcs/` | 该目录下全部 8 个文件：`Cargo.toml`、`src/lib.rs`、`src/lib.i.rs`、`src/lib_test.rs`、`src/git.rs`、`src/git_test.rs`、`src/bootstrap.rs`、`src/bootstrap_test.rs` —— `change_edit_set`（含 `.git/info/exclude` ensure）是突变门禁与 active 读面共用入口；本变更只让归档读面不再调用它，不改实现 |
| `Backend.Infra.Store` | `./packages/desktop/src-tauri/crates/infra/store/` | 该目录下全部 18 个文件：`Cargo.toml`、`src/{lib.rs, lib.i.rs, store.rs, store_test.rs, model.rs, model_test.rs, query.rs, query_test.rs, envelope.rs, envelope_test.rs, describe.rs, describe_test.rs, canonical.rs, change_port.rs, change_port_test.rs, notification.rs, notification_test.rs}` —— `set_change_archived` 清 `worktree` / `exec_root` 是既有归档语义，不改 |
| `Backend.Core.Orchestration.Steps` | `./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`、`.../steps_test.rs` | 2 文件 —— 突变门禁 MutationTest 分支的编辑集取数（编辑集传入 `files`）不变 |
| `Backend.Core.Workflow` | `./packages/desktop/src-tauri/crates/core/workflow/` | 该目录下全部 77 个文件（`Cargo.toml` 1 + `src/**` 64：`artifacts/`、`model/`、`prompts/` 14 份 md、`queries/`、`write/`、`state.rs`、`lib.rs` / `lib.i.rs` / `lib_test.rs` + `tests/**` 12：`corpus_golden_test.rs`、`fixtures/README.md`、`golden/README.md` 与 9 份 golden json） —— `locate_change` 的 archive 日期前缀目录定位不变 |
| `Desktop.Views.Changes.Report` | `./packages/desktop/src/views/changes/report/` | 2 文件：`change-test-report-panel.tsx`、`use-change-test-report.ts` —— 前端零改动：`visibleFiles` 的 `changedKnown`（`plan.files.some((file) => file.changed !== null)`，行 186）与 `test-report-unknown-change` 提示（行 246-250）已支持 `changed = null` 全量展示（D-7） |
| `Desktop.Views.Changes` | `./packages/desktop/src/views/changes/` | 该目录下全部 68 个文件（含 Report 子模块 2 份；`change-detail-view.tsx` 的 `testReportRevision` 重取键不变） |

<!-- 公共函数 / API：本变更零新增 / 零修改的模块级导出（改动全在私有函数与内部实现：`read_plan` 的 base 派生、`normalize_path` 的回退匹配、私有 `annotate_report` 增 `archived: bool` 与归档短路；`read_change_test_report` / `ChangeTestReport::annotate` / `get_change_test_report` 签名与出参逐字不变），子表整段省略；接口面留白 / 无可用契约（见上文 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。 -->
<!-- 类型定义：本变更零新增 / 零修改类型（`FileTestReport` / `PlanTestReport` / `ChangeTestReport` 等既有 DTO 字段名与形状逐字不变），子表整段省略。 -->
<!-- 配置：本变更零配置键 / 零默认值变化（`config.schema.json` 与 `.dev-team/config.json` 逐字不动），子表整段省略。 -->
<!-- 契约资产：本变更零改动（不写 `.i.*` / 不改模块文档 / 不改模型声明 / 不重导 bindings），不入文件表；见 `### 无归属` 与 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`。 -->

## 数据模型 (Data Model)

**零持久化结构改动**（无库表、无 wire / 文件格式变化）。本变更的「数据面」是报告视图里一个路径字段的语义基准与 `changed` 三态的取数口径：

| 载体 | 形态 | 本次语义 | 落点 |
|---|---|---|---|
| `FileTestReport.file` | `String`（DTO 字段，camelCase 出线；`bindings.ts` 零 diff） | 基准统一为**执行根相对 POSIX**（与编辑集 / Stryker 键同形）；归一四步：① 相对路径原样 ② 绝对路径按执行根前缀剥离（大小写不敏感） ③ 否则按 `/<suite root>/` 子串回退（大小写不敏感） ④ 均不中保留 POSIX 化原串 | C1 · `report_view.rs` |
| `FileTestReport.changed` | `Option<bool>`（三态） | 语义不变：`Some(true/false)` = active 编辑集命中 / 未命中；`None` = 无法判定（**归档 change 不取编辑集**，或 active 编辑集取数失败） | C2 · `commands/changes/mod.rs` 装配 + C1 的 `annotate` |
| `plan.files` | `Vec<FileTestReport>`（并集） | 不变：`merge_files(source_files, mutations)` 按归一后键合并（覆盖 ∪ 突变，`BTreeMap` 按路径排序）；归档不过滤 = 并集全量可见 | C1 |
| 报告工件（`report.json` / `summary.json` / `mutation-seg-*.json` / `mutation.json`） | 磁盘 JSON | 零改动（schema 不变、零新增文件、黄金样本不动） | — |

**状态 / 枚举 / 配置**：零取值全集变化、零默认值变化（`ChangeStatus` / `ChangeSource` 词表不动；`.dev-team/config.json` 与 `config.schema.json` 零 diff）。

## 依赖 (Dependencies)

### 运行时依赖

零新增：仅用既有引用（`workflow::queries::ChangeSource` / `workflow::state::ChangeStatus` / `vcs_runtime::ProcessArchiveVcs` / `archi::*` / `checks::*` / `foundation::layout`），无新 crate / 无新 npm 包、无新 IO；归档路径少一次 git 调用。

### 构建 / 测试依赖

零新增。既有命令（仅作落点，执行归测试相位 / 桌面端门禁）：

- `cargo nextest run --workspace --manifest-path packages/desktop/src-tauri/Cargo.toml` —— C1 / C2 的既有用例与随基改期望
- `pnpm run -C ./packages/desktop check` —— 静态分析 + `bindings:export`（对拍 `src/types/generated/` 零 diff，AC-5）

## 待决问题 (Open Questions)

- **Q-1 · 三处陈旧文案冻结（跨本变更约束，留待后续）**：
  - `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs:101 / 109`（`FileTestReport.file`「工作区相对 POSIX 路径」/ `changed`「归档 change 读不到基础提交」）—— AC-6 禁写 `.i.*`；
  - `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs:109 / 115-116` 两处 specta 字段注释（随 `bindings:export` 进 `packages/desktop/src/types/generated/bindings.ts:2195 / 2202`）—— AC-5 要求 `src/types/generated/` 零 diff；
  - `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`「变更范围与模块分组」段（「归档 change 读不到基础提交时」）与「路径与筛选」段（「工作区相对 POSIX 串」）—— 属禁止修改模块 `Desktop.Views.Changes.Report`。
  处置建议：下一个允许改协议 / 重导绑定的 change 同批把三处文案对齐到「执行根相对 POSIX」与「归档 change 不取编辑集 / `changed` 恒 null」；本 change 不改，MUST NOT 静默纳入。
- **Q-2 · `mutation.cwd` 显式配置时 exec_dir ≠ exec_root（proposal 风险，未决）**：Stryker 键相对 exec_dir 而非 exec_root，与覆盖键不齐；本变更不处理，兜底为「两侧各行保留（不静默丢行），只是不合并」；若要做，用 seg 报告 `projectRoot` 归一（或按 plan.root 补前缀）另开 change。
- **Q-3 · active 态 ③ 残留（proposal 风险，未决）**：active change 的编辑集 ∩ `plan.files` = ∅（test-only / 只改 `.i.ts` / 只改测试文件）时仍 0 行 ⇒ 整卡被滤；本变更不解决（是否对 active 也「交集为空回退全量 + 提示」或「有突变数据的行不受 `changed` 过滤」留待后续）。
- **Q-4 · 绝对路径前缀剥离无路径边界守卫（观察项）**：既有 `strip_prefix_ignore_case` 只比前缀串、不查后续边界；② 之后 base 变短（= 执行根），相邻前缀目录（如 `…/wt` 与 `…/wt-old`）可能被误剥。本仓既有形态（worktree 目录名含 change 名）不触发；本变更保留既有行为、不改写，记为观察项。
- **Q-5 · llvm-cov 输出绝对路径时的 cargo-mutants 键不齐（观察项）**：若某工程 llvm-cov 工件给绝对路径（`<exec_root>/src-tauri/…`），② 后剥成 `src-tauri/crates/…`，与 cargo-mutants 的 cargo workspace 相对键（`crates/…`）不齐（两侧各留一行、不合并）。本仓既有工件样本与 fixtures 为相对形态（`crates/core/checks/src/lib.rs`），不触发；统一方案（按 plan.root 补前缀 / 按 seg `projectRoot` 归一）留待后续。

<!-- 路由 / API 设计：本变更零端点 / 零 IPC 命令 / 零出线形状变化（`get_change_test_report` 签名与返回 DTO 逐字不变），整段省略。 -->
