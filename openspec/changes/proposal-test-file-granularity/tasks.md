# 任务: proposal-test-file-granularity

> 依据 `design.md`（C1–C6 / D-1–D-9）与 `proposal.md` 的验收标准（AC-1–AC-5）。**次序即依赖**：先定条款正文（唯一一处文本改动），再核 spec delta 的三处 diff，然后登记断言面契约（移交测试相位）与版本 patch；架构面零 delta 复核与收口在后。测试编写 / 用例施工由测试相位承接，本清单不含任何测试编写任务——§3 只做断言面登记（同源锚与移交边界），§6 只做零改动核对与收口交接（编译闭合由桌面端静态检查承接）。

## 0 · 前置核对（零落笔）

- [x] `archi_drift`（summary）实测与 design 头注一致：54 元素 / 142 关系、`structuralErrors = []`、`byGate = { off: 54 }`、`warnings = 27` / `suppressed = 1`、`apiFindings = { apiEntryMissing 41, docMissing 35, schemaMissing 33, apiUndeclared 4 }`、`passed = true`
- [x] `archi_module Backend.Core.Workflow` 核对：`kind = package`、`path` = `./packages/desktop/src-tauri/crates/core/workflow/`（覆盖 `prompts/proposal-planner.md` 与 `write/phase_table_test.rs`）、`entry` **未声明**（41/48 之一，本 change 不补、MUST NOT 编造）、`Workflow.schema.json` / `Workflow.md` 均不在盘（本 change 零产出）
- [x] `archi_module Desktop` 核对 `path` = `./packages/desktop/src/` —— 确认 `packages/desktop/package.json` 不在任何元素覆盖范围内（`无归属` 的判据，非图省事）
- [x] `archi_api check` 读数：`mismatched` / `orphaned` / `missing` 三类差异全空（生成物本就新鲜 ⇒ 本 change MUST NOT 调 `archi_generate`）
- [x] 确认 `specs/desktop-phase-prompts/spec.md` 在盘且形态为「1 个能力目录 + `## MODIFIED Requirements` ×1 + 22 条 `#### Scenario:`」；基线 requirement 段为 `openspec/specs/desktop-phase-prompts/spec.md:73`–`:240`（168 行 / 21 条 scenario）
- [x] 确认版本基线 `packages/desktop/package.json` = `0.7.42`；`packages/desktop/src-tauri/tauri.conf.json` 为 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 crate 版本行现值记录在案（收口对照）
- [x] 确认 `reports/baseline/summary.json` = 11679 pass / 0 fail（改动前基线）；`reports/archi/20261204T0937331769356Z.json` 的 `modelHash` 与当前 `archi_drift` 读数一致（模型零字节）
- [x] 确认工作树干净：`git status --porcelain` 仅 `?? openspec/changes/proposal-test-file-granularity/`（本 change 目录，销账面外）

## 1 · prompt 条款（C1 · 唯一一处文本改动）

- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`：在 `:39`「理由文档的落点」与 `:40`「叙事内容用简体中文」之间插入一条 bullet，**逐字**照 design C1 的代码块（含 `模块 -> 文件` 两侧反引号与 `**模块**` / `**该模块的接口协议**` 的加粗）；插入后文件由 40 行变 41 行
- [x] 自检·六串在场（AC-1）：`以**模块**为计量单位` / `接口协议` / `` `模块 -> 文件` 二级从属 `` / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级`
- [x] 自检·四串零命中（AC-1）：`dev-design` / `相位落地` / `后续相位` / `backtrack`
- [x] 自检·既有守卫相容（C1 的相容性清单）：全文零 `archi_api`、零 `archi_generate`、零 `契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 `` / `测试向工作流没有`；零 `.dev-team` / `architecture/models` / `models/` 路径模板
- [x] 自检·定位串仍唯一：`archi_generate` 的首个命中行仍是 `:36`「两条禁令」行（供 `起草相位工具行零死指代与路径模板` 的 `line_with` 定位）；`lines().find("架构契约资产清单")` 仍唯一命中 `:20`（供 `提案规划者契约资产清单责任`）；`lines().find("自查边界")` 仍唯一命中 `:38`（供 `提案规划者自查边界只到拓扑类`）
- [x] 自检·句界不破：`split('。')` 中含「理由文档的落点」的句段仍止于「（导出名归接口定义）」，新 bullet 自成一句（`起草相位md责任句零手拼路径` 的定位不被吞并）
- [x] 记录 `git diff` 该文件只有一处新增行（+1 / -0），`:20` / `:34`–`:39` 逐字不变（`:40` 语言纪律行仅行号后移）

## 2 · spec delta 对齐核对（C2 · 零改动）

- [x] 取基线 `openspec/specs/desktop-phase-prompts/spec.md` 的 `:73`–`:240` 与 delta 的 requirement 整段（`:15`–`:189`）逐行对拍，确认 **diff 恰三处**：① `:107` 计数 `五件事` → `七件事`；② 插入新第 6 条「测试范围的计量单位」+ 原第 6 条「自查」顺延第 7 条；③ 新增 `#### Scenario: 测试范围按模块计量`（+6 行）
- [x] 反向锚核对（AC-4 / R9）：基线 `:114`「`dev-design-planner` / `code-analyze-planner` … SHALL 指示五件事」在 delta 内**逐字不变**，且该段仍实列 5 条
- [x] 形态核对（AC-2）：requirement 标题与基线 `:73` 逐字一致；delta 内 22 条 `#### Scenario:`（含新增 1 条）、标记恰 4 个 `#`；每条 requirement 带 SHALL / MUST 且至少一条 scenario
- [x] 确认 `openspec/specs/**` 基线零 diff（`git status --porcelain` 该前缀零行）

## 3 · 断言面契约登记（C3 · 本相位零 diff，移交测试相位）

- [x] 确认 design 的「prompt 文本契约（needle 表）」六串与 §1 落地文本逐字对拍一致（同源锚；断言集 MUST NOT 超出该表，D-9）
- [x] 登记移交内容：`.../workflow/src/write/phase_table_test.rs` 新增用例 `提案规划者测试范围按模块计量`，追加在 `提案规划者自查边界只到拓扑类` 之后，断言 §1 的六串在场、**零 retired 断言**（D-3）
- [x] 登记零改动面：既有三条用例 `提案规划者只写拓扑且两条禁令在场` / `提案规划者契约资产清单责任` / `提案规划者自查边界只到拓扑类` 逐字零 diff；`ARCHI_PROMPT_MATRIX` / `stale_stances()` / `prompt_names()` 零改动
- [x] 确认该文件位于 `Backend.Core.Workflow` 的覆盖范围内（归属无争议，与 `### 无归属` 零交叉）
- [x] 确认本相位对该文件零 diff（用例施工归测试相位；AC-3 的「全仓测试全绿 + 计数 11679 → 11680」在测试相位闭环后成立）

## 4 · 版本（C4）

- [x] `packages/desktop/package.json`：`version` `0.7.42` → `0.7.43`（以实读基线为准，MUST NOT 照抄 explore 已过期的 `0.7.43` → `0.7.44`）
- [x] 确认 `packages/desktop/src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（跟随，不手改数值）、`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行逐字不变

## 5 · 架构登记面复核（C5 · 一处声明 + 两份资产落盘）

- [x] `.dev-team/architecture/**` 的落盘与 design C5 一致：`02-backend-core.toml` 只加 `entry` 一行（`./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`，crate 根在盘）；`Backend/Core/Workflow.schema.json` 写留白空 schema（`$defs {}` + `properties {}`）；`Backend/Core/Workflow.md` 写五段模块文档；生成物 `.i.*` 逐字节不变
- [x] 确认写面只到 `archi_element` 的 `entry` 一个字段（零拓扑：零元素 / 零关系 / 零 `kind` / 零层级），**未**调 `archi_generate`（生成物零刷新）
- [x] 复读读数按 C5 的替代口径：54 元素 / 142 关系、`structuralErrors = []`、`apiEntryMissing` 41 → 40 / `docMissing` 35 → 34 / `schemaMissing` 33 → 32 / `apiUndeclared` 4 → 5（`apiFindings.total` 113 → 111）、三类生成物差异全空
- [x] 确认 `relation.apis` / `path` 零改动；`entry` 由「未声明」变为**按代码事实声明**（不是按语言约定推定，也不是 `none`）——proposal「零产出」表按 C5 的「留白与文档落盘、导出面债不补」口径读

## 6 · 收口（AC-5）与编译闭合交接

- [x] `git status --porcelain` 逐行销账：⊆ `prompts/proposal-planner.md` + `packages/desktop/package.json` + `write/phase_table_test.rs` + C5 的三项架构落盘 + 本 change 目录（销账面外）；表外文件按 spec delta 逐条对照——delta 要求改的补登，未要求的判误改
- [x] 零 diff 核对（AC-4 / AC-5）：`openspec/specs/**`、`proposal-evaluator.md`、`test-design-planner.md` / `test-design-evaluator.md`、`code-analyze-planner.md`、其余 9 份角色 md、`.../workflow/src/write/phase_table.rs`、`.../core/orchestration/src/finish.rs` / `finish_test.rs` / `prompt_test.rs`、`.../infra/agent/src/compose.rs` / `compose_test.rs` / `archi_knowledge_test.rs`、`src/types/generated/**`、`src-tauri/src/bindings/**`、`src-tauri/Cargo.toml`；`.dev-team/architecture/**` 只含 C5 的三项落盘（见 §5）
- [x] 编译面静态条件：① `.../workflow/src/write/phase_table.rs`（非 `_test.rs`）零 diff，14 条 `include_str!` 字面路径（`:79`–`:92`，`../prompts/*.md`）逐字未变；② 新增 bullet 只含 md 文本与行内 code span（零反斜杠 / 零双引号 / 零 `r#"` / 零代码块围栏），经 `include_str!` 嵌入不引入任何 Rust 字面量；③ 新用例只做正向 `assert!(text.contains(..))`，零新依赖。三项以 `git diff` / `grep` 核对，并由桌面端实跑闭合
- [x] 测试相位落地与实跑闭合：`write/phase_table_test.rs` 新增 `提案规划者测试范围按模块计量`（`write::phase_table_test` 下通过）；`cargo fmt --all -- --check` 无输出、`cargo clippy --workspace --all-targets` 零告警、`cargo nextest run --workspace` **7656 passed / 0 failed**（基线 `reports/baseline` 的 Rust 面 7655 → 7656，+1 即本用例）
- [x] 交接说明：AC-1 / AC-2 / AC-3 / AC-5 已闭合；AC-4 的零 diff 面以 `git diff` 核对；`openspec/specs/**` 的 delta 应用与 change 目录归档由收口动作（`openspec archive`）完成
