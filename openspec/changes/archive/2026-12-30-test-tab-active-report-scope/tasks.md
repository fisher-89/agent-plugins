# 任务: test-tab-active-report-scope

> 依据 `design.md`（对齐说明 / D-1…D-7 / C1–C5 / Q-1…Q-3）与 `proposal.md` 的验收标准（AC-1…AC-7）。**次序即依赖**：契约资产已在盘（本相位契约批次）→ 报告读面 DTO 退役（C1）→ 命令层零编辑集（C2）→ 前端面板全量展示与空态两态（C3）→ 生成物重导（C4）→ 版本与收口（C5）。
> **契约资产已在本相位落盘**：协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（`FileTestReport` 删 `changed`、`file` 注释改执行根相对）与模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`（「模块分组」「路径与筛选」两段改写）；实现相位只复核、不改写。**拓扑零改动**：不调 `archi_element` / `archi_relation` / `archi_contract`。既有测试期望随基改与用例编写由测试相位承接（proposal 风险）；本清单只含生产改动与收口自证，不写测试编写任务。

## 0 · 前置核对（零落笔）

- [x] 复核契约资产已在盘（本相位契约批次，逐字核对）：`packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 的 `FileTestReport` 无 `pub changed: Option<bool>;`、`file` 注释为「执行根相对 POSIX 路径（归一不中时保留报告原样）。」；`.dev-team/architecture/models/Desktop/Views/Changes/Report.md` 的「模块分组」「路径与筛选」两段已改写（旧口径「只留本次变更 / 范围不可知 / 仅本次变更 / 本次变更未触及报告中的任何文件 / 工作区相对 POSIX 串」零命中）；实现相位不再改这两处（与代码不一致时回 design 裁决，不静默改）
- [x] 记录版本基线：`packages/desktop/package.json` `version` = `0.8.30`（patch +1 → `0.8.31`）；`packages/desktop/src-tauri/tauri.conf.json` 仍 `"version": "../package.json"`；`packages/desktop/src-tauri/Cargo.toml` crate 版本行不随动
- [x] 记录起点：`git status --porcelain` 只含本 change 目录与契约批次（`lib.i.rs` / `Report.md`）；`archi_check` 起点读数 `status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 空；存量 `undeclaredDependency` / `protocolUnlinked` 2 / `suppressed` 2 / `artifacts.orphaned` 4 只记录、不处置）

## 1 · 报告读面 DTO 退役（C1 · AC-3）

- [x] `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` `FileTestReport`（行 107-120）：删 `changed: Option<bool>` 字段与两行 specta 注释（行 115-118）；`file` 的 specta 注释（行 110）改「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」（D-5）
- [x] `ChangeTestReport::annotate`（行 213-232）：签名改 `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`；删 `changed` 参数、`BTreeSet` 临时量与 `file.changed = …` 赋值；体内只 `file.module = owner(&file.file);`；doc 重述「回填归属模块列；只做映射，不重算归属」（D-1）
- [x] `merge_files`（行 375-408）：删两处 `changed: None` 初始化（行 389 / 401）
- [x] 自检：`read_change_test_report` 签名与路径归一四步（相对原样 / 执行根前缀剥离 / `/<suite root>/` 子串回退 / 均不中保留原串）零变化；`merge_files` 并集与 `BTreeMap` 排序零变化；`FileTestReport` 出线字段面为 5 项（file / coverage / mutationScore / mutationCounts / module）；模块头 doc「与编辑集、突变键同基准」保留

## 2 · 命令层零编辑集（C2 · AC-1 / AC-2 / AC-4）

- [x] `packages/desktop/src-tauri/src/commands/changes/mod.rs` `get_change_test_report_inner`（行 485-514）：删 `archived` 判据（行 505-506，`record.status == ChangeStatus::Archived || location.source == queries::ChangeSource::Archive`）与 `location.source` 消费；行 512 改 `annotate_report(&mut report, root, exec_root);`
- [x] `annotate_report`（行 516-548）：去 `archived: bool` 参数（三参：`report: &mut ChangeTestReport, root: &str, exec_root: Option<&Path>`）；删 `changed` 计算（行 531-537，含 `vcs_runtime::ProcessArchiveVcs::new().change_edit_set(anchor, "HEAD").ok()`）；`anchor = exec_root.unwrap_or_else(|| Path::new(root))`、`archi::dto::graph_view(anchor)`（`diagnostics.is_empty()` 过滤 + `unwrap_or_default`）、`OwnerIndex::build` 保留；行 544 改 `report.annotate(|file| match owners.owner_of(file) { … });`（D-2 / D-6）
- [x] `annotate_report` doc（行 516-523）重述：不取编辑集（零 git 写副作用），只回填归属；归属按执行根读取（归档回落主仓根），与报告路径同一坐标系
- [x] 导入面核查：`ChangeStatus` 仍被行 271 使用、`queries` 仍被 98 / 155 行使用、`ProcessWorktree` 仍被 584 / 710 行使用（`use` 行保留）；`ProcessArchiveVcs` 为全路径调用、删除后零 unused import；`location.source` 零消费（`location.dir` 仍用）
- [x] 自检：任意 change（active / 归档）读路径 `change_edit_set` 零调用（主仓 `.git/info/exclude` 零写入）；非 git 仓 / 无基础提交也能读报告（不再有编辑集取数失败降级分支）；`get_change_test_report` / `get_change_test_report_with` 签名与返回类型零变化；模型不可读时 `module` 全 `null` 的既有分支不变（AC-4）

## 3 · 前端面板全量展示与空态两态（C3 · AC-1 / AC-5）

- [x] `packages/desktop/src/views/changes/report/change-test-report-panel.tsx` `visibleFiles`（行 180-193）：返回 `FileTestReport[]`；删 `changedKnown` 计算与 `changed !== true` 过滤；保留 `mutationOnly`（`file.mutationCounts === null` 滤掉）与 `query` 子串过滤（`file.file.toLowerCase().includes(needle)`，`needle = query.trim().toLowerCase()`）；注释改「路径子串 + 仅有突变结果」（D-3）
- [x] `PlanCard`：去 `changedKnown` prop（行 199 / 203）与 `test-report-unknown-change` 提示块（行 246-250）
- [x] `ReportToolbar`：去 `changedOnly` prop（行 283 / 292）与 `{changedOnly && ' · 仅本次变更'}` 后缀（行 323）
- [x] `ReportBody`：`plans` memo 改 `report.plans.map((plan) => ({ plan, files: visibleFiles(plan, query, mutationOnly) })).filter((entry) => entry.files.length > 0 || entry.plan.error !== null)`；删 `changedOnly` 计算与传参（行 365 / 372）与 `PlanCard` 的 `changedKnown` 传参（行 390）；空态（行 379-382）改 `<div className="text-[13px] text-muted-foreground" data-testid="test-report-no-files">` + 两态文案：`query.trim() !== '' || mutationOnly` →「没有符合筛选条件的文件。」否则「报告中没有任何文件。」（旧 `test-report-no-changed` 退役）
- [x] 自检：`groupByModule` / `ModuleTable` / `ModuleSection` / `FileRows` 零改动（按 FQN 字典序、无主末组「（未归属模块）」）；`ChangeTestReportPanelProps` / `ChangeTestReportPanel` 导出面与 `use-change-test-report.ts` 零改动；无筛选且报告零文件 →「报告中没有任何文件。」；筛选无命中 →「没有符合筛选条件的文件。」；不渲染空 suite 卡

## 4 · 生成物重导（C4 · AC-3）

- [x] 运行 `pnpm run -C ./packages/desktop bindings:export`（含 `bindings:zod-check`），确认 `packages/desktop/src/types/generated/bindings.ts` 的 `FileTestReport` 无 `changed: boolean | null` 行、`file` 字段注释更新为「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」；`bindings.zod.ts` 的 `FileTestReportSchema` 无 `get changed() { return z.boolean().nullable(); },` 行；`bindings.zod.check.ts` 零改动
- [x] 核对生成物 diff 只含 `FileTestReport` 相关行（不手改生成物；如出现其它类型漂移，先查清原因再收口）

## 5 · 版本与收口（C5 · AC-6 / AC-7）

- [x] `packages/desktop/package.json` `version` `0.8.30` → `0.8.31`（patch +1）；`tauri.conf.json` 零改动（`"version": "../package.json"` 跟随）；`packages/desktop/src-tauri/Cargo.toml` 版本行零改动
- [x] 静态自证：`pnpm run -C ./packages/desktop check` 干净（内含 `bindings:export`——复跑后 `src/types/generated/` 零新 diff）；`cargo fmt --all --manifest-path packages/desktop/src-tauri/Cargo.toml -- --check` 与 `cargo clippy --workspace --all-targets --manifest-path packages/desktop/src-tauri/Cargo.toml` 干净（测试执行由测试相位与桌面端门禁承接，本清单不写 `cargo test`）
- [x] 收口对账：`git diff --stat` 只含清单内文件（`report_view.rs` / `lib.i.rs` / `commands/changes/mod.rs` / `change-test-report-panel.tsx` / `bindings.ts` / `bindings.zod.ts` / `package.json` + 契约批次 `Report.md` + 本 change 的 `design.md` / `tasks.md`；测试文件随基改归测试相位）；`use-change-test-report.ts`、`change-detail-view.tsx`、四个禁止修改模块覆盖内文件（`Backend.Infra.VcsRuntime` / `Backend.Core.Orchestration.Steps` / `Desktop.Views.Changes` 其余 66 文件 / `Backend.Core.Workflow`）、`.dev-team/architecture/models/**/*.toml`、`openspec/specs/**` 逐字不动；`archi_check` 维持起点读数（不新增 finding）
