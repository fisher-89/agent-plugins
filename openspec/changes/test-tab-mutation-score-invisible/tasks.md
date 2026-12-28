# 任务: test-tab-mutation-score-invisible

> 依据 `design.md`（对齐说明 / D-1…D-8 / C1–C3 / Q-1…Q-5）与 `proposal.md` 的验收标准（AC-1…AC-6）。**次序即依赖**：报告读面路径基准（C1 · ②）→ 命令层归档短路（C2 · ①）→ 版本与收口（C3）。
> **本变更零契约资产落盘**：不写 `.i.*`、不改模块文档（`ChecksRuntime.md` / `Shell.md` 零改动）；**拓扑零改动**：不调 `archi_element` / `archi_relation` / `archi_contract`。`src/types/generated/` 零 diff（AC-5）。既有测试期望随基改与用例编写由测试相位承接（proposal §7）；本清单只含生产改动与收口自证，不写测试编写任务。

## 0 · 前置核对（零落笔）

- [x] `archi_detail` 读齐 2 个涉及模块与 6 个禁止修改模块的 `entry` / `path` 覆盖读数（`design.md` 对齐说明逐项对拍）；记录 `archi_check` 起点读数（`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；存量 `undeclaredDependency` 1 / `protocolUnlinked` 2 / `suppressed` 2 与 `artifacts.unformatted` 23 / `orphaned` 4 只记录、不处置）
- [x] 记录版本基线：`packages/desktop/package.json` `version` = `0.8.22`（patch +1 → `0.8.23`）；`packages/desktop/src-tauri/tauri.conf.json` 仍 `"version": "../package.json"`；`packages/desktop/src-tauri/Cargo.toml` crate 版本行 `0.1.0`（不随动）
- [x] 记录起点：`git status --porcelain` 只有 `openspec/changes/test-tab-mutation-score-invisible/`；`packages/desktop/src/types/generated/bindings.ts` 的 `FileTestReport` 注释面（行 2195 / 2202）现状存档（收口零 diff 的锚）

## 1 · 报告读面路径基准统一执行根（C1 · AC-3 / AC-4）

- [x] `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` `read_plan`（行 242）：删 `let base = exec_root.map(|exec_root| join_plan_root(exec_root, root));`；行 264 改 `let files = merge_files(exec_root, root, &source_files, &file_mutations);`（`merge_files` 签名不变，第一参收发 `exec_root: Option<&Path>`，D-4）
- [x] 删除私有 `join_plan_root`（行 445-451，已无消费者）；确认 `std::path::PathBuf` 导入仍被 `read_file_mutations` 使用（不动）
- [x] `normalize_path`（行 416-434）：`/<suite root>/` 子串回退改**大小写不敏感**（新增私有 `find_substring_ignore_case(haystack: &str, needle: &str) -> Option<usize>`：`char_indices` 滑窗 + `str::get(index..index + needle.len())` 对齐 char 边界 + `eq_ignore_ascii_case`，与 `strip_prefix_ignore_case` 同口径，D-3）；删去 POSIX 化后恒不命中的反斜杠 needle（单一 needle `/{plan_root}/`）；`plan_root` 空 / `.` 不生效与「均不中保留 POSIX 化原串」两分支逐字保留
- [x] 不出线 doc 注释随动（行 10 模块头 / 行 167-169 `read_change_test_report` / 行 212-216 `annotate` / 行 370 `merge_files` / 行 410-415 `normalize_path`）改为「执行根相对 POSIX」口径；**MUST NOT 改 `FileTestReport.file`（行 109）与 `changed`（行 115-116）的 specta 字段注释**（会经 `bindings:export` 推进 `bindings.ts:2195 / 2202`，违 AC-5，D-5）
- [x] 自检：`root` 为空 / `.` 时行为与改前一致；绝对路径以执行根起手剥离得执行根相对（如 `applications/spreadsheet/core/app/perfLog.ts`）且与 Stryker 键逐字相等；`exec_root = None`（归档）走 `/<suite root>/` 子串回退且大小写不一致仍可归一；均不中保留 POSIX 化原串不丢行；`merge_files` 并集 / 排序与 `annotate` 映射语义零变化

## 2 · 命令层归档短路（C2 · AC-1 / AC-2）

- [x] `packages/desktop/src-tauri/src/commands/changes/mod.rs` `get_change_test_report_inner`（行 485-512）：`locate_change` 命中后求 `let archived = record.status == ChangeStatus::Archived || location.source == queries::ChangeSource::Archive;`（D-1），行 510 改调 `annotate_report(&mut report, root, exec_root, archived)`
- [x] `annotate_report`（行 520-539）：签名增 `archived: bool`；`let changed = if archived { None } else { vcs_runtime::ProcessArchiveVcs::new().change_edit_set(anchor, "HEAD").ok() };`；`anchor`（`exec_root.unwrap_or(root)`）、`archi::dto::graph_view(anchor)` 与 `OwnerIndex` 回填原样不动（D-2）
- [x] `annotate_report` 的 doc（行 514-519）重述：归档 change 不取编辑集（主仓此刻 diff 与归档 change 无关，且取数带 `.git/info/exclude` 写副作用）⇒ `changed` 整列留空；取数失败仍降级为未标注；归属按执行根读取（归档回落主仓根），与报告路径同一坐标系
- [x] 自检：归档路径 `change_edit_set` 零调用（读路径零 git 写副作用）；active 仍经 `change_edit_set(anchor, "HEAD")` 且 `changed` 三态语义不变；`get_change_test_report` / `get_change_test_report_with` 签名与返回 DTO 零变化

## 3 · 版本与收口（C3 · AC-5 / AC-6）

- [x] `packages/desktop/package.json` `version` `0.8.22` → `0.8.23`（patch +1）；`tauri.conf.json` 零改动（`"version": "../package.json"` 跟随）；`packages/desktop/src-tauri/Cargo.toml` 版本行零改动
- [x] 静态自证：`pnpm run -C ./packages/desktop check` 干净（内含 `bindings:export`——复跑后 `src/types/generated/` 零 diff）；`cargo fmt --all --manifest-path packages/desktop/src-tauri/Cargo.toml -- --check` 与 `cargo clippy --workspace --all-targets --manifest-path packages/desktop/src-tauri/Cargo.toml` 干净（测试执行由测试相位与桌面端门禁承接，本清单不写 `cargo test`）
- [x] 收口对账：`git diff --stat` 只含清单内文件（`packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` / `packages/desktop/src-tauri/src/commands/changes/mod.rs` / `packages/desktop/package.json` + 本 change 的 `design.md` / `tasks.md`）；`src/types/generated/`、`.dev-team/**`（模型声明 / 模块文档 / `.i.*`）、`openspec/specs/**`、六个禁止修改模块覆盖内文件逐字不动；`archi_check` 维持起点读数（不新增 finding）
