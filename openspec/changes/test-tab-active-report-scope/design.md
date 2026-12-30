# 设计: test-tab-active-report-scope

> **输入**：`proposal.md`（4 个涉及模块 / 4 个禁止修改模块 / AC-1…AC-7）、`specs/desktop-test-report-view/spec.md`（RENAMED + MODIFIED 一条需求 + Module Contract）与 `explore.md`（现状 / 目标态 / 决策点 / 退役连锁面）。
> **本相位落盘范围**：`design.md` + `tasks.md` + **契约资产同批**（协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 的 `FileTestReport` 同步、模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md` 两段改写）。**拓扑零改动**：不调 `archi_element` / `archi_relation`，模型声明（`.dev-team/architecture/models/**/*.toml`）逐字不动（零新元素 / 零新边 / 零 `kind` 变更；`FileTestReport` 不在任何 relation 的 `types` 列，已核 grep 零命中）。`archi_contract(action = "format")` 只刷协议头注释块（预期 `unchanged`）。**生成物**（`src/types/generated/`）本相位不动——实现相位经 `bindings:export` 重导（生成物不手改）。
> **改动性质**：Rust DTO 删字段（`FileTestReport.changed` 退役）+ 命令层去编辑集取数（读路径零 git 写副作用）+ 前端面板全量展示与空态两态 + 生成物随 DTO 重导 + 版本 patch；零新文件、零新类型、零配置键变化。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 4 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 读数，**无重分组**）：`Backend.Infra.ChecksRuntime`（package，`./packages/desktop/src-tauri/crates/infra/checks/`，入口 `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`，协议派生 `…/checks/src/lib.i.rs` 在盘）/ `Backend.Shell`（module，`./packages/desktop/src-tauri/src/`，入口 `packages/desktop/src-tauri/src/lib.rs`，协议派生 `packages/desktop/src-tauri/src/lib.i.rs` 在盘）/ `Desktop.Views.Changes.Report`（module，`./packages/desktop/src/views/changes/report/`，入口 `packages/desktop/src/views/changes/report/change-test-report-panel.tsx`，`api = "none"`）/ `Desktop.GeneratedBindings`（module，`./packages/desktop/src/types/generated/`，`entry = "none"`（disabled）、`api = "none"`）。proposal 的 `预期 path` 与模型声明值逐字一致。 |
| `### 禁止修改模块` 4 组 | 按 `archi_detail` / `archi_resolve` 覆盖翻成文件（见 `### 禁止修改文件`）；均不进变更清单，本变更对四者零改动（`Desktop.Views.Changes` 与 `Desktop.Views.Changes.Report` 的覆盖重叠面 `report/` 2 文件归涉及模块，其余 66 文件零改动）。 |
| 模型声明（`.dev-team/architecture/models/**/*.toml`） | **零改动**：零新元素 / 零新边 / 零 `kind` 变更 / 零 `api` 补写。起点 `archi_check`：`status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空；`undeclaredDependency`、`protocolUnlinked` 2 条（`Backend.Infra.ChecksRuntime` / `Backend.Shell`）、`suppressed` 2 条与 `artifacts.orphaned` 4 条均为在案存量债，不在本相位与实现相位补写；`artifacts.unformatted` 起点为空）。 |
| 契约资产（本相位同批写） | ① 协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`：`FileTestReport` 删 `pub changed: Option<bool>;` 及注释、`file` 注释改「执行根相对 POSIX 路径（归一不中时保留报告原样）。」（与 `design.md`「类型定义」同名同类型，T14 一致）；② 模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`：「变更范围与模块分组」→「模块分组」、「路径与筛选」两段改写（旧口径「只留本次变更 / 范围不可知 / 仅本次变更 / 本次变更未触及报告中的任何文件 / 工作区相对 POSIX 串」清零）。**零改动**：`src/lib.i.rs`（`get_change_test_report` 声明签名与返回 `serde_json::Value` 不变）、`ChecksRuntime.md` / `Shell.md` / `GeneratedBindings.md`（`changed` / `FileTestReport` / `annotate` grep 零命中）。 |
| 接口面状态 | `Backend.Infra.ChecksRuntime`：**有效契约**（`lib.i.rs` 在盘可解析，0 op / 11 具名类型）——类型定义 `FileTestReport` 修改已同批写进协议文件；`ChangeTestReport::annotate` 是类型固有方法、协议声明面只含类型（`trait Ops {}` 为空），不入协议文件（见 `### 公共函数 / API` 说明）。`Backend.Shell`：**接口面留白 / 无可用契约**（原因：`get_change_test_report` 签名与返回 DTO 类型名不变，仅私有 `annotate_report` 去参 + 去 `change_edit_set` 调用；`src/lib.i.rs` 与 `Shell.md` 零改动）。`Desktop.Views.Changes.Report` / `Desktop.GeneratedBindings`：**接口面留白 / 无可用契约**（原因：模型 `api = "none"`，前端模块与生成物目录无协议文件）。 |
| 规格文本面 | 能力 delta 已在 `openspec/changes/test-tab-active-report-scope/specs/desktop-test-report-view/spec.md` 定稿；全量合并进基线归归档 `spec_sync_prompt`（幂等）；实现相位 MUST NOT 手抄 delta 正文、不改 `openspec/specs/**`（`openspec/**` 在模型 exclude 清单）。 |
| 数据面 / 配置 | 零配置键 / 零默认值变化：`config.schema.json` 镜像与 `.dev-team/config.json` 逐字不动。 |
| 版本纪律 | `packages/desktop/package.json` `version` `0.8.30` → `0.8.31`（patch +1，实现相位；`packages/desktop/package.json` 无元素覆盖）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行不随动。 |
| 术语 / 文案影响面普查 | 在涉及模块覆盖内全仓 grep 旧术语 / 旧文案 / 旧 testid（`changed` / `changedKnown` / `changedOnly` / `仅本次变更` / `无法判定本次变更范围` / `本次变更未触及报告` / `test-report-no-changed` / `test-report-unknown-change` / `工作区相对 POSIX` / `change_edit_set`）：命中面 = `report_view.rs`（行 11 / 110 / 116-118 / 215 / 220-227 / 389 / 401）· `lib.i.rs`（行 103 / 112）· `commands/changes/mod.rs`（行 505-506 / 512 / 518-523 / 531-537 / 544）· `change-test-report-panel.tsx`（行 184-192 / 199-203 / 246-250 / 283 / 292 / 323 / 365 / 372 / 380-381 / 390）· `bindings.ts`（行 2238 / 2248）· `bindings.zod.ts`（行 1421）· 模块文档 `Report.md`（行 31-39）——全部逐条进变更清单（见下）。**不入清单的命中**：测试文件（`report_view_test.rs` / `lib_test.rs` / `commands/changes/mod_test.rs` / `change-detail-view.test.tsx`，归 test-design / test-gen 相位；后者落在禁止修改模块覆盖目录内、`**/*.test.tsx` 在模型 exclude 清单，记 Q-1）与 `openspec/specs/desktop-test-report-view/spec.md`（exclude，delta 覆盖、归档合并）。 |
| 生成物与写盘 | `bindings.ts` / `bindings.zod.ts` 随 `bindings:export` 产生 diff（`changed` 行消失 + `file` 注释更新）；`bindings.zod.check.ts` 零改动；读路径去掉一条隐式 git 写（`change_edit_set` 的 `.git/info/exclude` ensure 与 staged 重置不再经测试报告读路径触发）。 |
| 既有测试期望随基改 | 不入本清单、不写测试任务（proposal 风险）：`report_view_test.rs` 的 `annotate_*` 系列与 `report_view冻结面与死代码清理`（`changed` 注释断言删、`file` 注释断言改新口径）、`lib_test.rs` 的 `FileTestReport_camelCase序列化字段面逐字不变`（去 `changed` 键与三态断言）与 `FileTestReport_反序列化缺失必填字段返回错误`（payload 去 `changed` 键）；`commands/changes/mod_test.rs` 以编辑集 / `changed` 为断言的用例与 `annotate_report_归档短路…`（语义反转：active 也不再追加 exclude）与 `测试报告_active编辑集取数失败降级…`（→ 非 git 仓也能读报告）；前端 `change-detail-view.test.tsx` 测试页签 fixture（行 3938 / 3955 / 4005 / 4046）与旧提示 / 旧空态断言。归 test-design / test-gen 相位。 |

### 契约资产与接口面处置

| 模块 FQN | 协议文件（在盘） | 接口面处置 | 原因 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型） | **有效契约**：`FileTestReport` 类型定义修改**已同批写进协议文件**（删 `pub changed: Option<bool>;`、`file` 注释改执行根相对）；`ChangeTestReport::annotate` 签名变更**不属协议声明面**（类型固有方法，协议只承载类型，`trait Ops {}` 为空） | 删字段是类型形状变化，协议是手写真相 ⇒ 必须同步；方法签名在契约词汇里无落点（与 `ChecksRuntime.md`「契约面 · 端口方法留白」同源） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/lib.i.rs`（75 op / 28 具名类型） | **接口面留白 / 无可用契约**（本变更零条目） | 仅私有 `annotate_report` 去 `archived` 参数与 `changed` 计算；`get_change_test_report` 签名与返回 DTO 类型名不变；`src/lib.i.rs` 与 `Shell.md` 零改动 |
| `Desktop.Views.Changes.Report` | 无（模型 `api = "none"`） | **接口面留白 / 无可用契约** | 前端模块无协议文件；面板对外 props（`ChangeTestReportPanelProps`）不变，改动全在模块内私有函数与组件 |
| `Desktop.GeneratedBindings` | 无（模型 `api = "none"`） | **接口面留白 / 无可用契约** | 生成物目录无协议文件；产物随 `bindings:export` 重导，不手改 |

**一致性核对（契约 ⇄ `design.md`）**：`design.md`「类型定义」标记为修改的 `FileTestReport`（Rust 协议面）与 `lib.i.rs` 同批同名同类型；`design.md`「公共函数 / API」标记为修改的 `ChangeTestReport::annotate` 明写「协议声明面只含类型、不承载方法」，两侧无口径分叉。

### 决策留痕（本相位裁定）

| # | 议题 | 裁定 |
|---|---|---|
| **D-1** | `changed` 退役的落点（proposal D1 的展开） | `FileTestReport` 删 `changed` 字段（含 specta 字段注释）；`merge_files` 两处 `changed: None` 初始化删；`ChangeTestReport::annotate` 签名改 `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`，体内只 `file.module = owner(&file.file);`（`BTreeSet` 临时量删）；`mut owner` 为循环内调用 `FnMut` 所需。协议文件同批删字段、`file` 注释对齐。 |
| **D-2** | 命令层零编辑集的作用面 | `get_change_test_report_inner` 删 `archived` 判据（`record.status == ChangeStatus::Archived \|\| location.source == queries::ChangeSource::Archive`）→ `annotate_report(&mut report, root, exec_root)`；`annotate_report` 删 `archived: bool` 参数与 `changed` 计算（含 `vcs_runtime::ProcessArchiveVcs::new().change_edit_set(anchor, "HEAD").ok()`）；`anchor = exec_root.unwrap_or(root)` + `archi::dto::graph_view(anchor)` + `OwnerIndex` + `report.annotate(...)` 原样保留（proposal D4）。导入面：`ChangeStatus` 仍被 `mod.rs:271` 使用、`queries` 仍被 98 / 155 行使用、`ProcessWorktree` 仍被 584 / 710 行使用（`use` 全保留）；`ProcessArchiveVcs` 是全路径调用无 `use` 行；`location.source` 不再消费（`location.dir` 仍用）。 |
| **D-3** | 前端 `visibleFiles` 的返回形态与空态判据（proposal D2 的展开） | `visibleFiles(plan, query, mutationOnly) -> FileTestReport[]`（只留 `mutationOnly` 与路径子串两项筛选，去 `changedKnown` / `changed !== true`）；`PlanCard` 去 `changedKnown` prop 与 `test-report-unknown-change` 提示块；`ReportToolbar` 去 `changedOnly` prop 与「· 仅本次变更」后缀；`ReportBody` 去 `changedOnly` 计算与传参，`plans` 过滤后为空时按 `query.trim() !== '' \|\| mutationOnly` 拆两态——无筛选「报告中没有任何文件。」/ 有筛选「没有符合筛选条件的文件。」，两态共用 testid `test-report-no-files`（旧 `test-report-no-changed` 退役）；不渲染空 suite 卡。 |
| **D-4** | 协议文件与模块文档的落盘时机 | 本相位（契约批次）同批写：`lib.i.rs` 的 `FileTestReport` 与 `Report.md` 两段改写；实现相位不再回头改这两处（只改源码 + 重导 bindings + 版本）。模型声明 `.toml` 零改动（拓扑零改动）。 |
| **D-5** | `FileTestReport.file` 注释口径（上次 Q-1 冻结面的解冻） | `report_view.rs` specta 字段注释 →「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」（经 `bindings:export` 带进 `bindings.ts` 的 `file` 注释）；协议声明 `lib.i.rs` →「执行根相对 POSIX 路径（归一不中时保留报告原样）。」。两处只换基准词（「工作区相对」→「执行根相对」），括号内措辞各自保留。 |
| **D-6** | `ChangeTestReport::annotate` 的协议承载 | 不写进协议文件：协议是类型面（`trait Ops {}` 空、11 具名类型），固有方法在契约词汇里无落点；`design.md`「公共函数 / API」逐条给出完整签名，实现相位照此改（`Backend.Shell` 调用点同步改单回调）。 |
| **D-7** | 明确不动面（proposal 第 5 条） | `change_edit_set` 实现（`Backend.Infra.VcsRuntime`）不动；`read_change_test_report` 路径归一（执行根相对 POSIX）与 `merge_files` 并集口径不动；`module` 归属回填不动；报告树 JSON schema 不动；`get_change_test_report` 签名不动；`use-change-test-report.ts` 与 `change-detail-view.tsx`（`testReportRevision` / 面板挂载 props）不动；`desktop-mutation-testing` / `desktop-test-execution` 零改动。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 active 同样全量并集 | C2（`annotate_report` 去 `archived` 判据与 `changed` 计算 ⇒ `changed` 恒缺席、零编辑集过滤）+ C1（`FileTestReport` 无 `changed` 字段）+ C3（`visibleFiles` 只留两项筛选 ⇒ `plan.files` 全量呈现；无「· 仅本次变更」后缀与「无法判定本次变更范围」提示） |
| AC-2 所有 change 读路径零 git 写副作用 | C2（`annotate_report` 零 `change_edit_set` 调用；非 git 仓 / 无基础提交不再有降级分支——报告读取不依赖 vcs）；D-7（`change_edit_set` 实现保留给突变门禁） |
| AC-3 `changed` 字段退役 | C1（`report_view.rs` 删字段 + `annotate` 去参 + `merge_files` 初始化删；`file` 注释口径）+ 契约批次（`lib.i.rs` 删字段）+ C4（`bindings.ts` / `bindings.zod.ts` 重导）；`get_change_test_report` 签名与 `ChangeTestReport` 其余字段面不变 |
| AC-4 模块归属回填照常 | C2（`anchor = exec_root.unwrap_or(root)` + `graph_view` + `OwnerIndex` 最长前缀 + 模型不可读全 `null` 的既有分支原样）+ C3（`groupByModule` / `ModuleTable` 不动：按 FQN 字典序、无主末组「（未归属模块）」） |
| AC-5 空态两态 | C3（`ReportBody` 空态按 `query.trim() !== '' \|\| mutationOnly` 拆两态，testid `test-report-no-files`，不渲染空 suite 卡）+ 契约批次（`Report.md`「路径与筛选」段对齐） |
| AC-6 明确不动面 | D-7 + `### 禁止修改文件`（四模块逐文件零改动）；`use-change-test-report.ts` / `change-detail-view.tsx` / `change_edit_set` 零 diff |
| AC-7 架构与版本纪律 | 拓扑零改动（不调 `archi_element` / `archi_relation`；`.toml` 逐字不动）；契约批次只动 `lib.i.rs` 与 `Report.md`（协议头注释块经 `archi_contract(action = "format")` 刷、预期 `unchanged`）；C5（`package.json` `0.8.30` → `0.8.31`，`tauri.conf.json` 跟随、`Cargo.toml` 不随动）；收口 `archi_check` 维持起点读数 |

## 架构组件 (Architecture Components)

### C1 · 报告读面 DTO 退役与 annotate 简化（`packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` + 协议 `lib.i.rs`）

- **职责**：`changed` 列退役的读面落点——`FileTestReport` 删字段、`merge_files` 初始化随动、`ChangeTestReport::annotate` 只回填 `module`；`file` 字段注释口径对齐「执行根相对 POSIX 路径」。
- **具体改动**：
  1. `FileTestReport`（行 107-120）：删 `changed: Option<bool>` 字段与两行 specta 注释（行 115-118）；`file` 的 specta 注释（行 110）「工作区相对 POSIX 路径（归一失败时保留工具报告原样）」→「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」。
  2. `ChangeTestReport::annotate`（行 213-232）：签名改 `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`；删 `changed` 参数、`BTreeSet` 临时量与 `file.changed = …` 赋值；体内只 `file.module = owner(&file.file);`；doc 重述为「回填归属模块列；只做映射，不重算归属」。
  3. `merge_files`（行 375-408）：删两处 `changed: None` 初始化（行 389 / 401）。
  4. 协议文件 `lib.i.rs`（行 102-114）：`FileTestReport` 删 `pub changed: Option<bool>;` 与注释（行 111-112）；`file` 注释（行 103）→「执行根相对 POSIX 路径（归一不中时保留报告原样）。」（本相位已落盘）。
- **不变量**：`read_change_test_report` 签名与路径归一四步、`merge_files` 并集 / `BTreeMap` 排序、`FileTestReport` 其余字段名与 camelCase 出线面、`PlanTestReport` / `ChangeTestReport` / 其余 7 个协议类型形状逐字不变；模块头 doc（行 10-12「与编辑集、突变键同基准」）保留（路径基准未变）。
- **依赖**：无新依赖（`checks::aggregate` / `checks::model` / `foundation::layout` 既有使用不动）。
- **技术**：Rust DTO 字段删除 + 私有函数体简化；纯读、零写盘、零 spawn。

### C2 · 命令层零编辑集（`packages/desktop/src-tauri/src/commands/changes/mod.rs`）

- **职责**：报告回填装配面不再取编辑集——所有 change（active / 归档）恒不调 `change_edit_set`（读路径零 git 写副作用）；执行根锚 + 架构模型归属回填保留。
- **具体改动**：
  1. `get_change_test_report_inner`（行 485-514）：删 `archived` 判据（行 505-506）与 `location.source` 消费；行 512 改 `annotate_report(&mut report, root, exec_root);`。
  2. `annotate_report`（行 516-548）：签名去 `archived: bool`（三参：`report: &mut ChangeTestReport, root: &str, exec_root: Option<&Path>`）；删 `changed` 计算（行 531-537，含 `vcs_runtime::ProcessArchiveVcs::new().change_edit_set(anchor, "HEAD").ok()`）；`anchor = exec_root.unwrap_or_else(|| Path::new(root))`、`archi::dto::graph_view(anchor)`（`diagnostics.is_empty()` 过滤 + `unwrap_or_default`）、`OwnerIndex::build` 保留；行 544 改 `report.annotate(|file| match owners.owner_of(file) { … });`。
  3. `annotate_report` doc（行 516-523）重述：不取编辑集（零 git 写副作用），只回填归属；归属按执行根读取（归档回落主仓根），与报告路径同一坐标系。
- **不变量**：`get_change_test_report` / `get_change_test_report_with` 签名与返回类型 `Result<Option<checks_runtime::report_view::ChangeTestReport>, String>` 零变化；blank root / 未知 id / 无报告 → `Ok(None)`、`store_task` 阻塞池投递不变；导入面零增删（`ChangeStatus` 仍被行 271 用、`queries` 仍被 98 / 155 用、`ProcessWorktree` 仍被 584 / 710 用）。
- **依赖**：`archi::dto` / `archi::scan::owner` / `checks_runtime::report_view`（既有）；`vcs_runtime::ProcessArchiveVcs` 调用点消失（crate 依赖保留——`ProcessWorktree` 仍用）；零新依赖。
- **技术**：Rust 私有函数去参 + 分支删除；读路径少一次 git 调用与一次 `.git/info/exclude` 写。

### C3 · 前端面板全量展示与空态两态（`packages/desktop/src/views/changes/report/change-test-report-panel.tsx`）

- **职责**：测试页签面板恒展示 `plan.files` 全量并集（按模块分组），删除「仅本次变更」概念相关的过滤、prop、提示与后缀；空态拆两态。
- **具体改动**：
  1. `visibleFiles`（行 180-193）：返回 `FileTestReport[]`；删 `changedKnown` 计算与 `changed !== true` 过滤；保留 `mutationOnly`（`file.mutationCounts === null` 滤掉）与 `query`（`file.file.toLowerCase().includes(needle)`，`needle = query.trim().toLowerCase()`）；注释改「路径子串 + 仅有突变结果」。
  2. `PlanCard`（行 196-…）：去 `changedKnown` prop（行 199 / 203）与 `test-report-unknown-change` 提示块（行 246-250）。
  3. `ReportToolbar`（行 279-…）：去 `changedOnly` prop（行 283 / 292）与 `{changedOnly && ' · 仅本次变更'}` 后缀（行 323）。
  4. `ReportBody`（行 347-…）：`plans` memo 改 `report.plans.map((plan) => ({ plan, files: visibleFiles(plan, query, mutationOnly) })).filter((entry) => entry.files.length > 0 \|\| entry.plan.error !== null)`；删 `changedOnly` 计算与传参（行 365 / 372）；`plans.length === 0` 时渲染 `<div data-testid="test-report-no-files">{query.trim() !== '' \|\| mutationOnly ? '没有符合筛选条件的文件。' : '报告中没有任何文件。'}</div>`（行 379-382 原 `test-report-no-changed` 块改写）；`PlanCard` 调用去 `changedKnown={entry.changedKnown}`（行 390）。
- **不变量**：`groupByModule` / `ModuleTable` / `ModuleSection` / `FileRows` 不变（模块分组按 FQN 字典序、无主末组「（未归属模块）」）；`useChangeTestReport` / `use-change-test-report.ts` 零改动；`ChangeTestReportPanel` 与 `ChangeTestReportPanelProps` 导出面（`root` / `changeId` / `revision` / `running`）零变化；`ReportPlaceholder`、`CoverageMetrics`、`MutationMetrics`、`ResultBadge` 不变。
- **依赖**：`Desktop.Components.Ui`（表格 / 徽章 / 输入 / 复选框 / 按钮原语）、`Desktop.GeneratedBindings`（`ChangeTestReport` / `FileTestReport` 等类型）不变。
- **技术**：React/TSX 组件内部重构；零新依赖、零新状态。

### C4 · 生成物重导（`packages/desktop/src/types/generated/`）

- **职责**：`FileTestReport` 退役在 TypeScript 投影面的随动——经 `bindings:export` 重导，不手改。
- **具体改动**：
  1. `bindings.ts`：`FileTestReport`（行 2237-2250）的 `changed: boolean \| null` 行（2248）与两行 JSDoc 注释消失；`file` 字段注释（2238）随 specta 注释更新为「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」。
  2. `bindings.zod.ts`：`FileTestReportSchema`（行 1416-1424）的 `get changed() { return z.boolean().nullable(); },` 行（1421）消失。
- **不变量**：`bindings.zod.check.ts` 零改动；`getChangeTestReport` 包装签名与 `ChangeTestReport` / `PlanTestReport` 等其余类型零 diff；`bindings:export` 顺带跑 `bindings:zod-check`。
- **依赖**：`Backend.Tools.ExportBindings`（`pnpm run -C ./packages/desktop bindings:export`）。
- **技术**：生成物，零手改。

### C5 · 版本与收口（`packages/desktop/package.json`）

- **职责**：AC-7 版本纪律——`version` `0.8.30` → `0.8.31`（patch +1）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动。
- **依赖**：AGENT.md 版本纪律。
- **技术**：JSON 一行改动；收口 `git diff --stat` 对账。

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**；路径均为 repo 相对。`### 模块 <FQN>` 的 `入口` / `覆盖` 取 `archi_detail` 读数、`修改意图` 取单值四态；**子表不含「测试单元」列**。**契约资产**（协议文件 / 模块文档）列入本清单（协议在模块分组内、模块文档在 `### 无归属`）。**测试文件**：不入本清单（proposal：测试由 test-design 章节定义），既有测试期望随基改在各模块下以注记说明。`### 禁止修改文件` 不进清单。

### 模块 `Backend.Infra.ChecksRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/checks/`（单条）
- **修改意图**：`修改行为`（`FileTestReport` 删 `changed` 字段、`file` 注释口径对齐；`ChangeTestReport::annotate` 去 `changed` 参数、只回填 `module`；协议声明同批同步）
- **接口面**：**有效契约**（`lib.i.rs` 在盘，0 op / 11 具名类型）——`FileTestReport` 类型修改已同批写进协议文件；`annotate` 为类型固有方法、不属协议声明面

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | C1：`FileTestReport` 删 `changed: Option<bool>` 与注释（行 115-118）、`file` specta 注释改「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」（行 110）；`ChangeTestReport::annotate`（行 213-232）签名改 `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`、体内只 `file.module = owner(&file.file)`（删 `BTreeSet` 与 `changed` 赋值）、doc 重述；`merge_files` 删两处 `changed: None` 初始化（行 389 / 401） | AC-3 / AC-1（DTO 面） |
| `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` | **契约资产（本相位已落盘）**：`FileTestReport` 删 `pub changed: Option<bool>;` 与注释（行 111-112）；`file` 注释改「执行根相对 POSIX 路径（归一不中时保留报告原样）。」（行 103）；头注释块由 `archi_contract(action = "format")` 刷 | AC-3 / AC-7（协议同步） |

**既有测试期望随基改（不入本清单，归测试相位）**：`report_view_test.rs` 的 `annotate_回填变更范围与模块归属`（→ 只测 `module`）/ `annotate_变更集缺席整列留空且模块仍回填` / `annotate_空编辑集全判未变更` / `annotate_非归一形态路径不误命中` / `annotate_无主文件module为None行保留` 去 `changed` 断言；`report_view冻结面与死代码清理`（`changed` 注释断言删、`file` 注释断言改新口径）；`lib_test.rs` 的 `FileTestReport_camelCase序列化字段面逐字不变`（去 `changed` 键与三态断言）与 `FileTestReport_反序列化缺失必填字段返回错误`（payload 去 `changed` 键）。

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/src/`（单条）
- **修改意图**：`修改行为`（所有 change 的报告回填不调 `change_edit_set`：去 `archived` 判据与 `changed` 计算；公开面零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：`get_change_test_report` 签名与返回 DTO 类型名不变，仅私有 `annotate_report` 去参 + 去编辑集取数；`src/lib.i.rs` 与 `Shell.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/changes/mod.rs` | C2：`get_change_test_report_inner`（行 485-514）删 `archived` 判据（行 505-506）与 `location.source` 消费，行 512 改 `annotate_report(&mut report, root, exec_root)`；`annotate_report`（行 516-548）去 `archived: bool` 参数、删 `changed` 计算（行 531-537，含 `ProcessArchiveVcs::change_edit_set` 调用），`anchor` / `graph_view` / `OwnerIndex` 保留，行 544 改 `report.annotate(\|file\| …)`；doc（行 516-523）重述「不取编辑集、只回填归属」 | AC-1 / AC-2 / AC-4 |

**既有测试期望随基改（不入本清单，归测试相位）**：`commands/changes/mod_test.rs` 以 `changed` / 编辑集为断言的用例（`测试报告_变更集与模块归属回填` / `测试报告_active子目录执行根_编辑集与报告键逐字相等` / `测试报告_active只留变更文件的数据面_两行命中八行未命中` / `测试报告_active空编辑集全判未变更` / `测试报告_归档短路反证_主仓未提交改动不进编辑集` 等）重写为全量口径；`annotate_report_归档短路零编辑集副作用且active分支原样` 语义反转（active 也不再追加 exclude）；`测试报告_active编辑集取数失败降级为变更缺席且不报错` → 非 git 仓也能读报告；保留：`测试报告_执行根记录按id寻址命中` / `测试报告_归档目录按id寻址命中` / `测试报告_空态与异常分流` / `测试报告_归档短路下归属回填照常` / `测试报告_按模块分组回填面_两元素各归其FQN且无主文件为None`。

### 模块 `Desktop.Views.Changes.Report`

- **入口**：`packages/desktop/src/views/changes/report/change-test-report-panel.tsx`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src/views/changes/report/`（单条）
- **修改意图**：`修改行为`（测试页签面板全量展示：去编辑集过滤、去「· 仅本次变更」后缀与「无法判定本次变更范围」提示；空态拆两态）
- **接口面**：**接口面留白 / 无可用契约**（原因：模型 `api = "none"`，前端模块无协议文件；`ChangeTestReportPanelProps` 与 `ChangeTestReportPanel` 导出面不变）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/views/changes/report/change-test-report-panel.tsx` | C3：`visibleFiles`（行 180-193）改返回 `FileTestReport[]`、删 `changedKnown` / `changed !== true` 过滤（行 184-192）；`PlanCard` 去 `changedKnown` prop（行 199 / 203）与 `test-report-unknown-change` 提示块（行 246-250）；`ReportToolbar` 去 `changedOnly` prop（行 283 / 292）与「· 仅本次变更」后缀（行 323）；`ReportBody` 去 `changedOnly`（行 365 / 372）与 `changedKnown` 传参（行 390），空态（行 379-382）改 `data-testid="test-report-no-files"` + 两态文案（无筛选「报告中没有任何文件。」/ 有筛选「没有符合筛选条件的文件。」，判据 `query.trim() !== '' \|\| mutationOnly`） | AC-1 / AC-5 / AC-4（分组不动） |

`use-change-test-report.ts` 零改动（AC-6）。**既有测试期望随基改（不入本清单，归测试相位）**：`change-detail-view.test.tsx` 测试页签 fixture 删 `changed` 两行（行 3938 / 3955）与 `file.changed = null/false` 赋值（行 4005 / 4046）；「切换页签…渲染 suite 汇总与逐文件行」改断言全量行；「变更范围不可知…提示」删 / 改「恒全量零提示」；「本次变更未触及报告文件…空态」改「报告零文件 → 空态」；路径过滤 / 仅有突变两条保留并断言新文案与 `test-report-no-files`（该文件在禁止修改模块覆盖目录内、`**/*.test.tsx` 在模型 exclude 清单，见 Q-1）。

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型 `entry = "none"`，`resolvedEntry.absence = disabled`；未声明入口 MUST NOT 编造）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`修改行为`（生成物随 `FileTestReport` 字段退役重导：`changed` 行消失、`file` 注释更新；不手改）
- **接口面**：**接口面留白 / 无可用契约**（原因：模型 `api = "none"`，生成物目录无协议文件）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | C4：`bindings:export` 重导——`FileTestReport`（行 2237-2250）的 `changed: boolean \| null` 行（2248）与 JSDoc 注释消失；`file` 字段注释（2238）更新为「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」 | AC-3（生成物） |
| `packages/desktop/src/types/generated/bindings.zod.ts` | C4：`bindings:export` 重导——`FileTestReportSchema`（行 1416-1424）的 `get changed() { return z.boolean().nullable(); },` 行（1421）消失 | AC-3（生成物） |

`bindings.zod.check.ts` 零改动。

### 无归属

不属于任何模块分组的文件：

| 路径 | 原因 | 具体修改 / 零动作 |
|---|---|---|
| `packages/desktop/package.json` | 无元素覆盖（`archi_resolve`：`element = null`，`Desktop` 只覆盖 `packages/desktop/src/`） | 实现相位 `version` patch +1：`0.8.30` → `0.8.31`；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动（AC-7） |
| `.dev-team/architecture/models/Desktop/Views/Changes/Report.md` | 无元素覆盖（`.dev-team/**` 无元素覆盖；`archi_resolve`：`element = null`）——`Desktop.Views.Changes.Report` 的模块文档（契约资产） | **本相位已落盘**：C3 文档面——「变更范围与模块分组」段改名「模块分组」并改写（全量并集同一口径、读路径不取编辑集零 git 写副作用、无「仅本次变更」后缀与「无法判定本次变更范围」提示；模块分组口径保留）；「路径与筛选」段改写（执行根相对 POSIX 串、两项筛选、空态两态文案与 testid `test-report-no-files`） |
| `.dev-team/architecture/models/**/*.toml` | 无元素覆盖（`.dev-team/**`） | **零改动**（拓扑零改动：不调 `archi_element` / `archi_relation`） |
| `openspec/specs/desktop-test-report-view/spec.md` | `openspec/**` 在模型 exclude 清单（`archi_resolve` excluded = `openspec/**`） | **零改动**：基线仍为旧口径，由 change 目录 delta 覆盖；全量合并进基线归归档 `spec_sync_prompt`（幂等），实现相位 MUST NOT 手抄 delta 正文 |
| `openspec/changes/test-tab-active-report-scope/**` | `openspec/**` exclude | change 自己的文稿：`proposal.md` / `explore.md` / `specs/**` 已定稿（只读）；本相位产出 `design.md` / `tasks.md`；实现相位零改动 |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` / `archi_resolve` 覆盖范围翻译（均**零改动**；确需改动须回 proposal 裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Infra.VcsRuntime` | `./packages/desktop/src-tauri/crates/infra/vcs/` | 该目录下全部 8 个文件：`Cargo.toml`、`src/lib.rs`、`src/lib.i.rs`、`src/lib_test.rs`、`src/git.rs`、`src/git_test.rs`、`src/bootstrap.rs`、`src/bootstrap_test.rs` —— `change_edit_set`（含 `.git/info/exclude` ensure）是突变门禁的编辑集唯一入口；本变更只停测试报告读路径的调用，不改实现 |
| `Backend.Core.Orchestration.Steps` | `./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`、`.../steps_test.rs` | 2 文件（派生协议 `steps.i.rs` 同不动）—— 突变门禁 MutationTest 分支的编辑集取数不变 |
| `Desktop.Views.Changes` | `./packages/desktop/src/views/changes/` | 该目录下 68 个文件（`agent/` 6 · `components/` 4 · `flow/` 30 · `hooks/` 9 · 根 4（`change-detail-view.tsx` / `change-detail-view.test.tsx` / `change-list-view.tsx` / `change-list-view.test.tsx`）· `index.ts` 1 · `renderers/` 12 · `report/` 2）；其中 `report/` 2 文件归 `Desktop.Views.Changes.Report`（涉及模块，见其分组），其余 66 文件零改动 —— `change-detail-view.tsx` 的第三页签挂载与 `testReportRevision` 重取键不变（面板对外 props 不变）；前端测试文件 `**/*.test.tsx` 在模型 exclude 清单（其随基改见 Q-1） |
| `Backend.Core.Workflow` | `./packages/desktop/src-tauri/crates/core/workflow/` | 该目录下全部 77 个文件（`Cargo.toml` 1 + `src/**` 64：`artifacts/` 8、`lib.i.rs` / `lib.rs` / `lib_test.rs` 3、`model/` 5、`prompts/` 14 份 md、`queries/` 8、`state.rs` / `state_test.rs` 2、`write/` 24 + `tests/**` 12：`corpus_golden_test.rs`、`fixtures/README.md`、`golden/README.md` 与 9 份 golden json）—— `locate_change` 的 active / archive 两树定位不变 |

### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `ChangeTestReport::annotate` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | 修改 | `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)` | 去掉 `changed: Option<&[String]>` 参数与 `BTreeSet` 临时量；体内只 `file.module = owner(&file.file);`；`owner` 回调按文件路径给出模块 FQN，本函数只做映射、不重算归属。**协议承载**：无——类型固有方法，协议声明面只含类型（`lib.i.rs` 的 `trait Ops {}` 为空）；调用方 `Backend.Shell` 的 `annotate_report` 同步改单回调调用 |

零新增；除上表外无其它模块级导出函数 / 公共方法签名变化（`read_change_test_report`、`get_change_test_report`、`get_change_test_report_with`、`ChangeTestReportPanel` 签名 / props 逐字不变）。

### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `FileTestReport`（Rust DTO） | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs`（行 107-120） | 修改 | 删 `pub changed: Option<bool>` 字段与 specta 注释；`file` 字段注释改「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」。字段面变为 5 项：`file: String` / `coverage: Option<FileCoverageView>` / `mutation_score: Option<f64>` / `mutation_counts: Option<MutationCountsView>` / `module: Option<String>`（camelCase 出线：`file` / `coverage` / `mutationScore` / `mutationCounts` / `module`） |
| `FileTestReport`（协议声明） | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（行 102-114） | 修改（本相位已落盘） | 删 `pub changed: Option<bool>;` 与注释；`file` 注释改「执行根相对 POSIX 路径（归一不中时保留报告原样）。」；其余字段与 `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]` / `#[serde(rename_all = "camelCase")]` 不动 |
| `FileTestReport`（TS 生成物） | `packages/desktop/src/types/generated/bindings.ts`（行 2237-2250） | 修改（生成物重导） | `changed: boolean \| null` 行与 JSDoc 注释消失；`file` 注释更新；不手改 |
| `FileTestReportSchema`（zod 生成物） | `packages/desktop/src/types/generated/bindings.zod.ts`（行 1416-1424） | 修改（生成物重导） | 删 `get changed() { return z.boolean().nullable(); },` 行；不手改 |

`ChangeTestReport` / `PlanTestReport` / `FileCoverageView` / `MutationCountsView` / `PlanCoverageView` / `PlanMutationView` / `CaseCountsView` 与前端 `ChangeTestReportPanelProps` 等其余类型零变化。

<!-- 配置：本变更零配置键 / 零默认值变化（`config.schema.json` 与 `.dev-team/config.json` 逐字不动），子表整段省略。 -->
<!-- 契约资产：协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 已列于 `Backend.Infra.ChecksRuntime` 分组修改表；模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md` 已列于 `### 无归属`；模型声明 `.toml` 零改动。 -->

## 数据模型 (Data Model)

**零持久化结构改动**（无库表、无报告树文件格式变化）。本变更的「数据面」是报告视图 DTO 的字段面与空态口径：

| 载体 | 形态 | 本次语义 | 落点 |
|---|---|---|---|
| `FileTestReport` | DTO 五字段（camelCase 出线） | `changed` 退役（出线无该键）；`file` 为**执行根相对 POSIX**（归一四步不变：相对原样 → 执行根前缀剥离（大小写不敏感）→ `/<suite root>/` 子串回退（大小写不敏感）→ 均不中保留 POSIX 化原串）；`module` 为归属模块 FQN（无主 / 模型不可读为 `null`） | C1 · `report_view.rs` + `lib.i.rs` + C4 |
| `plan.files` | `Vec<FileTestReport>`（并集） | 不变：`merge_files(source_files, mutations)` 按归一后键合并（覆盖 ∪ 突变，`BTreeMap` 按路径排序）；active 与归档同一口径全量可见（零收窄） | C1 |
| 模块归属 `module` | `Option<String>` | 不变：命令层 `anchor = exec_root.unwrap_or(root)` 读架构模型（`graph_view` + `OwnerIndex` 最长前缀）；模型不可读 / 诊断非空 → 全 `null` → 前端落「（未归属模块）」末组，不隐藏文件 | C2 + C3 |
| 前端筛选与空态状态 | 组件内 `query: string` / `mutationOnly: boolean`（无持久化） | 两项筛选；`plans` 过滤后为空时按 `query.trim() !== '' \|\| mutationOnly` 区分「报告中没有任何文件。」（无筛选）/「没有符合筛选条件的文件。」（有筛选），testid `test-report-no-files` | C3 |
| 报告工件（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json`） | 磁盘 JSON | 零改动（schema 不变、零新增文件、黄金样本不动） | — |

**状态 / 枚举 / 配置**：零取值全集变化、零默认值变化（`ChangeStatus` / `ChangeSource` 词表不动；`.dev-team/config.json` 与 `config.schema.json` 零 diff）。

<!-- 路由 / API 设计：本变更零端点 / 零 IPC 命令签名变化（`get_change_test_report` 签名与返回 DTO 类型名逐字不变，仅出线 DTO `FileTestReport` 删字段），整段省略。 -->

## 依赖 (Dependencies)

### 运行时依赖

零新增：仅用既有引用（`archi::dto::graph_view` / `archi::scan::owner::OwnerIndex` / `checks_runtime::report_view` / `checks::*` / `foundation::layout`），无新 crate / 无新 npm 包、无新 IO；读路径少一次 git 调用（`change_edit_set`）与一次 `.git/info/exclude` 写。`Backend.Shell` 的 `vcs_runtime` crate 依赖保留（`ProcessWorktree` 仍在 change 写面使用）。

### 构建 / 测试依赖

零新增。既有命令（仅作落点，执行归测试相位 / 桌面端门禁）：

- `pnpm run -C ./packages/desktop bindings:export` —— C4 重导 `bindings.ts` / `bindings.zod.ts`（含 `bindings:zod-check`）
- `pnpm run -C ./packages/desktop check` —— 静态分析 + `bindings:export` 复跑对拍
- `cargo nextest run --workspace --manifest-path packages/desktop/src-tauri/Cargo.toml` —— C1 / C2 的既有用例与随基改期望

## 待决问题 (Open Questions)

- **Q-1 · 禁止修改模块 `Desktop.Views.Changes` 覆盖目录内的前端测试文件需随基改**：`packages/desktop/src/views/changes/change-detail-view.test.tsx` 的测试页签 fixture 含 `changed: true/false` 字面量（行 3938 / 3955）与 `file.changed = null/false` 赋值（行 4005 / 4046），并断言旧 testid / 旧文案（`test-report-unknown-change` / `test-report-no-changed`）——`changed` 从生成物退役后该文件不能通过 `tsc`，断言也与新语义不符。测试文件不入本变更清单（proposal：测试由 test-design 章节定义），且 `**/*.test.tsx` 在模型 exclude 清单（不属 owned 文件），但它物理位于禁止修改模块的覆盖目录。处置：由 test-design / test-gen 相位承接重写；本清单不静默纳入，若归档前需要豁免口径请回 proposal 裁决。
- **Q-2 · `Report.md` 部件地图的存量错名（观察项，不在本变更范围）**：`Report.md`「部件地图」写「文件表 `FileTable`」「取数 `hooks/use-change-test-report.ts`」，实际实现是 `ModuleTable` 与 `report/use-change-test-report.ts`。本变更只改写「变更范围与模块分组」「路径与筛选」两段（proposal 明列），该错名不在处置面，留待后续文档轮。
- **Q-3 · `change_edit_set` 的其它调用方（观察项）**：本变更只停测试报告读路径对 `change_edit_set` 的调用（`Backend.Infra.VcsRuntime` 实现不动，突变门禁 `Backend.Core.Orchestration.Steps` 仍用）。若后续要求门禁步也零 git 写副作用，另开 change。
