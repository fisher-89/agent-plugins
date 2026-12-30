# 提案：突变范围按模块划分（测试文件变更 → 所属模块全部源码）

## 问题

**突变范围以「变更文件」为粒度，测试文件变更时无法触及其被测模块的其它源码。**

现状（`crates/infra/checks/src/mutation/mod.rs::bucket_suites`）：

- **js 族（Stryker 桶）**：测试文件（`__tests__/` / `.test.` / `.spec.`）被剔除后只经 `derive_source_file` 反推**同目录同名源码**（`a.test.ts` → `a.ts`）；无同名源码（如 `use-agent-session.throttle.test.tsx`）→ 该文件不驱动任何源码 → 全桶滤空 → `EmptyDiff` skip。改一个测试文件实际只覆盖一个同名源文件，模块内其余源码不进入突变面。
- **rust 桶**：`--in-diff` 行级切片，补丁里测试文件的 hunk 被 cargo-mutants 自滤（`#[test]` / `#[cfg(test)]` 零突变体）→ 纯测试文件变更产出 0 突变体 → `ZERO_MUTANTS_PAYLOAD` → score 100 假绿（已知缺口，见风险，本变更不处理）。

实测（explore）：单文件 `src/lib/ipc.ts` = 105 mutants；2026-12-28 一次 patch 4 文件（含 2 个 `*_test.rs`），19 个突变体全部来自 2 个源文件（`report_view.rs` 13 + `mod.rs` 6），测试文件 0 个。

**测试文件与同名源码的归属错配（实测 15 对 / 13 组）**：单文件元素（如 `Desktop.Components.Standard.Combobox` 的 `path` 只有 `combobox.tsx`）不覆盖自己的测试文件 → 测试文件掉进 `Desktop` 根兜底。若直接用「测试文件自己的归属」当模块，改 `combobox.test.tsx` 会落进 `Desktop`（25 源文件 / ~2447 est mutants）而非它真正测的 `Combobox`（1 文件）——「测试文件 → 同名源码 → 源码的归属」这一级优先能修掉 12/15 对。

**成本约束**：模块级全量突变有墙钟成本（`Desktop.Views.Architecture` 32 文件 / 4081 行 ≈ 2448 est mutants ≈ 30–50 min；`Desktop.Views.Changes.Flow` 17 / 2143 ≈ 1285 → 15–25 min），需要阈值安全网。

## 提案

TS（Stryker 桶）的突变面：**测试文件变更 → 用同名源码的架构归属 FQN 定位模块 → 把该模块拥有的全部源文件拉进 mutate 面**；源文件变更、根兜底归属、rust 桶一律保持现状。

规则（逐条）：

1. **模块边界**：架构模型元素（`.dev-team/architecture/models/**/*.toml` 的 `path` + `OwnerIndex` 最长前缀归属，FQN 为身份）。
2. **测试文件 → 模块**：`derive_source_file`（`a.test.ts` → `a.ts`）优先取**同名源码的归属 FQN**；无同名源码（或源码不在盘）时取测试文件自身的归属 FQN。
3. **根兜底不扩展**：FQN 为顶层元素（无点：`Desktop` / `Backend`）或无主（含模型不可读 / 无模型 / 模型诊断非空）→ 保持现状（js 仍走同名源码反推）。
4. **触发**：只有测试文件变更扩到模块；源文件变更只入变更文件本身。
5. **阈值**：单模块（`owner_of == fqn` 的源文件，最长前缀归属天然不含子元素）总行数 × `MUTANTS_PER_LINE`（0.6，复用 `stryker.rs` 现有估算口径）> 3000 → 保持现状文件级（不扩展）；本仓当前无模块触阈（最大 `Desktop.Views.Architecture` 2448）。
6. **生效范围**：仅 Stryker 桶（jest / vitest / vite-plus）；rust 桶不动（`--in-diff` 行级、`change_edit_patch` 消费者原样）。
7. **过滤链照旧**：excludes 全桶消费 / 可插桩扩展名 allowlist / `.i.*` / 测试文件不入 mutate 面；模块文件按各自 `best_bucket_index` 入桶。
8. **落点**：`crates/infra/checks/src/mutation/mod.rs::bucket_suites`；`crates/infra/checks/Cargo.toml` 加 `archi = { workspace = true }`（infra → core，无环）；模型补关系 `Backend.Infra.ChecksRuntime → Backend.Core.Archi.Dto` / `→ Backend.Core.Archi.Scan`（见「关系变更」）。
9. **明确不做**：rust 侧测试文件 → 源码关联（已知缺口未变）；`src/lib` / `src/hooks` 根兜底面的模型治理（另立变更）；复用门粒度（仍为 suite 级）；配置新键（阈值是代码常量）。

## 能力

本变更涉及既有能力 **1 个（修改）**，无新增能力：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-mutation-testing` | 修改 | 「突变执行框架矩阵与映射表」的 Stryker 桶过滤段：测试文件剔除并反推同目录源码 → 反推模块全部源码文件；新增「模块级突变范围展开（测试文件变更）」要求：同名源码归属优先 / 根兜底与无主不扩展 / 阈值 3000 / 仅 Stryker 桶 / 过滤链与入桶规则不变 |

不受影响（零改动，不列 delta）：`desktop-checks-domain`（`is_file_excluded` 复用不改）、`desktop-archi-*`（模型读取面既有公开面零变化）、`desktop-change-orchestration`（`MutationRunner::run` 四参签名与 steps 取数零变化）、`desktop-test-execution`、`desktop-workspace-config`（config schema 零扩展）。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve` 取归属（`coverage.owned` 全命中、`unowned = 0`）：

- `crates/infra/checks/src/mutation/{mod.rs,stryker.rs,segments.rs,mod_test.rs}`、`crates/infra/checks/Cargo.toml` → `Backend.Infra.ChecksRuntime`（package，`./packages/desktop/src-tauri/crates/infra/checks/`）
- `crates/core/archi/src/dto.rs` → `Backend.Core.Archi.Dto`（module）
- `crates/core/archi/src/scan/owner.rs` → `Backend.Core.Archi.Scan`（module）
- `crates/core/checks/src/aggregate.rs` → `Backend.Core.Checks`（package，复用 `is_file_excluded`，零改动）
- `crates/core/orchestration/src/steps.rs` → `Backend.Core.Orchestration.Steps`（module，零改动）

无新增元素（全部锚点落在既有元素 `path` 内，MUST NOT 新建元素）。拓扑变更 = 两条新边（见「关系变更」）；本相位已落 `archi_element` 写面（`Backend/Infra/ChecksRuntime.toml` 增 2 条 `[[relation]]`），`archi_check` 对受影响元素的读数为 `status = warnings` / `passed = true`（`errors` / `apiErrors` 全空）；两条新边的 `unfulfilledDeclaration` 提示档（实现落盘前的计划读数，见风险）与存量欠账不在本相位补写。**文档初稿：无（无新建元素；既有 `ChecksRuntime.md` 在案，本相位不更新）**。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | 修改：`bucket_suites` 的 Stryker 桶测试文件分支改为「按架构归属模块展开」；`Cargo.toml` 加 `archi = { workspace = true }` | `./packages/desktop/src-tauri/crates/infra/checks/`（模型声明值） | **新增边**（依赖方 → 被依赖方）：`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Dto`（模型图投影取元素清单）、`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Scan`（归属索引把源文件归到模块 FQN）；名字清单为预测：Dto 侧 `apis = [graph_view]`、Scan 侧 `types = [Owner, OwnerIndex]` | 无（既有 `ChecksRuntime.md` 在案，本相位不更新） | 无受影响的操作或类型键名（`MutationRunner` / `ProcessMutation` 端口面与 `lib.i.rs` 契约声明零变化，展开全在私有 `bucket_suites` 内部）；本相位不写协议文件 `.i.*` |
| `Backend.Core.Archi.Dto` | 沿用（被依赖方，零代码改动）：`graph_view` 既有公开面被消费 | `./packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（模型声明值） | 新入边：`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Dto` | 无 | 无（`graph_view` 既有公开面零变化） |
| `Backend.Core.Archi.Scan` | 沿用（被依赖方，零代码改动）：`OwnerIndex` / `Owner` 既有公开面被消费 | `./packages/desktop/src-tauri/crates/core/archi/src/scan/`（模型声明值） | 新入边：`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Scan` | 无 | 无（`OwnerIndex` / `Owner` 既有公开面零变化） |

（本节三个 FQN 是涉及的模块全集 = 能力 `desktop-mutation-testing` 的 `## Module Contract` 模块集合。）

### 关系变更

- **新增**：`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Dto` — 突变归桶读架构模型图投影取元素清单（`archi::dto::graph_view`，模块归属展开的输入）。方向：依赖方 `ChecksRuntime` → 被依赖方 `Dto`。
- **新增**：`Backend.Infra.ChecksRuntime → Backend.Core.Archi.Scan` — 归属索引把源文件归到模块 FQN（`archi::scan::owner::OwnerIndex`，测试文件变更按模块展开突变面）。方向：依赖方 `ChecksRuntime` → 被依赖方 `Scan`。
- 说明：explore 记的是「补一条到 `Backend.Core.Archi`」；实际导入面落在两个子面（`archi::dto::graph_view` 在 `dto.rs` → `Dto`；`archi::scan::owner::OwnerIndex` 在 `scan/owner.rs` → `Scan`），漂移门禁按 `(from, to)` 元素对对账，故定稿为两条子面边（与 `commands/changes/mod.rs` 既有导入形态同源）。名字清单本相位只做预测（见上表），不落 `apis` / `types`。
- 无删除 / 无移动 / 无元素新增。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Checks` | `is_file_excluded` 的 excludes 全桶口径单点是复用对象，零改动 |
| `Backend.Core.Orchestration.Steps` | 突变步把 `change_edit_set` / `change_edit_patch` 注入 `MutationRunner::run` 的调用面不变（端口签名不变） |
| `Backend.Core.Orchestration.Port` | `MutationRunner` / `MutationTestOutcome` 端口契约零改动（模块展开在 runner 实现内） |
| `Backend.Infra.VcsRuntime` | `change_edit_set` / `change_edit_patch` 取数入口不变（rust 桶仍消费补丁） |
| `Backend.Core.Archi.Api` / `Backend.Core.Archi.Drift` / `Backend.Core.Archi.Resolve` / `Backend.Core.Archi.Tree` 等其余 archi 子面 | 模型读取面只消费既有公开面（`graph_view` / `OwnerIndex` / `Owner`），零改动 |

## 验收标准

- **AC-1 测试文件变更展开所属模块（js）**：编辑集含 `combobox.test.tsx`（同目录 `combobox.tsx` 在盘、归属 `Desktop.Components.Standard.Combobox`）→ 归属取**同名源码的 FQN**（不落 `Desktop` 根兜底）→ 该模块拥有的全部源文件经同一过滤链入 Stryker 桶 mutate 面；测试文件自身不入面。
- **AC-2 无同名源码走自身归属**：测试文件无同名源码（如 `use-agent-session.throttle.test.tsx`、`__tests__/` 形态）→ 取测试文件自身归属 FQN；非根兜底且未触阈 → 展开该模块源文件。
- **AC-3 根兜底 / 无主不扩展**：FQN 为顶层元素（无点：`Desktop` / `Backend`）或归属失败（模型不可读 / 无模型 / `graph_view` 诊断非空 ⇒ 元素空）→ 保持现状：js 仍走同名源码反推（在盘且过同一过滤才入）；无同名源码则不驱动突变（全桶滤空走 `EmptyDiff` skip）。
- **AC-4 阈值安全网**：`est = Σ(owner_of == fqn 的源文件行数) × MUTANTS_PER_LINE(0.6)`；`est > 3000` → 不扩展（保持现状：仅同名源码入面）。本仓当前无模块触阈（`Desktop.Views.Architecture` 4081 × 0.6 = 2448）。阈值是代码常量，MUST NOT 进 `suite.mutation` / config schema。
- **AC-5 源文件变更不扩展**：源文件变更只入变更文件本身（现状）。
- **AC-6 子元素不并入 / 过滤链不变**：模块展开只取 `owner_of == fqn` 的源文件（最长前缀归属天然排除子元素 `path` 内文件）；模块文件经 excludes 全桶消费 / 可插桩 allowlist / `.i.*` / 测试文件剔除同一过滤链，按各自 `best_bucket_index` 入桶。
- **AC-7 rust 桶零变化**：`--in-diff` 行级切片、`change_edit_patch` 消费、`segments.rs` 切片逻辑原样；rust 测试文件变更仍为 0 突变体（已知缺口未变）。
- **AC-8 端口与协议面零变化**：`MutationRunner::run` 签名、`MutationTestOutcome`、`lib.i.rs` 契约声明零变化；本相位不写协议文件 `.i.*`。
- **AC-9 架构与版本纪律**：模型新增两条边（`ChecksRuntime → Archi.Dto` / `→ Archi.Scan`），实现落盘后 `archi_check` 无新增 `undeclaredDependency`（新边由代码导入兑现）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动。

## 风险

- **rust 纯测试文件变更仍是 0 突变体假绿**（已知缺口未变）：cargo-mutants `--in-diff` 只认补丁触及行，测试代码零突变体（实测 `--file reuse_test.rs` 0、`tests/golden_test.rs` 0）；本变更仅 TS 侧，rust 侧不处理。
- **根兜底面的测试变更不扩展**：`src/lib` / `src/hooks`（`Desktop`）等测试文件 → 不扩展 → 现状（`ipc.test.ts` → 同名 `ipc.ts`；`ipc-contract.test.ts` 无同名 → EmptyDiff）；模型治理（给 `src/lib` / `src/hooks` 建元素）是另一件事。
- **大模块墙钟成本**：`Desktop.Views.Architecture`（32 文件 / 2448 est）首次全量 ~30–50 min；`Desktop.Views.Changes.Flow`（17 / 1285）~15–25 min；incremental 只对「连续同模块」有效（增量文件每轮按 `mutate` 裁剪，换模块后旧模块记录被裁掉）。
- **剩余归属错配 3 对**：`app` / `app-sidebar` / `notification-bell` 的测试同名源码属 `Desktop.Shell`（5 文件，规模小）——测试变更会扩展 `Desktop.Shell` 模块（可接受）。
- **复用门粒度未改**：仍扫 `suite_root`（整个 suite 递归 mtime）——A 模块改动会顺带作废 B 模块的复用（explore 提出未决，本变更不改）。
- **模型不可读 / 无模型的工作区**：`graph_view` 失败或诊断非空 ⇒ 元素空 ⇒ 全部无主 ⇒ 走现状（行为与今天一致，无回归）。
- **新边在实现落盘前未兑现**：`archi_check` 现报两条 `unfulfilledDeclaration` 提示档（`ChecksRuntime → Archi.Dto` / `→ Archi.Scan`）——实现引入 `archi` 依赖与导入后兑现，属计划读数而非缺陷。
- **阈值常数观察**：3000 为代码常量（与 `MUTANTS_PER_LINE` 同款观察口径）；观察期后如需用户可配另立 schema 变更。
- **本相位架构写面**：仅落两条新边（`archi_element` 内联 relations）；无新元素、无文档初稿；存量欠账（`protocolUnlinked` 等）属存量债，MUST NOT 在此补写。
