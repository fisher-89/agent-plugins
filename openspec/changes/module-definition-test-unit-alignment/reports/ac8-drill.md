# AC-8 演练: 模块层级重排与测试单元重判

> **对象**: `openspec/changes/archive/2026-12-02-archi-assets-phase-responsibility/`（既有 change，实现已落地）。
> **方法**: 用 `archi_module` 的读数把该 change 的 `design.md` 变更清单按本 delta 的模块层级（`### 模块 <FQN>` + `入口` / `覆盖` / `修改意图` + `### 无归属`）重新分组，逐文件判归属；再按其 `test-design.md` 的章节结构按新映射（契约面 × 入口）重判粒度与落点，逐条与 test-gen 的现状解析面（5 列用例表 / 与源文件同目录 / G1–G3）比对。
> **纪律**: 演练只读——archive 内文件零修改（`git status --porcelain` 不含 archive 路径），结论只落本文件。

---

## 一 · 读数来源（`archi_module` 实测）

| FQN | `覆盖`（模型声明） | 入口读数 | 契约面读数（`有效契约` 判据） |
|---|---|---|---|
| `Backend.Core.Archi` | `./packages/desktop/src-tauri/crates/core/archi/` | **已声明**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（显式，解析可用） | **有效契约**：`Archi.schema.json` 在盘 1819 B，op `is_identifier` / `is_fqn`，零具名类型 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | **已声明**：`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（显式，解析可用） | **有效契约**：`ArchiRuntime.schema.json` 在盘 1909 B，op `file_stem` + 具名类型 `LocalArchiCheck` |
| `Desktop.Views.Architecture` | `./packages/desktop/src/views/architecture/` | **未声明**（约定候选 `index.ts` 仅作阅读辅助，不构成声明） | 接口面留白：`Architecture.schema.json` 在盘 436 B，零 op / 零类型 ⇒ 非有效契约 |
| `Backend.Core.Orchestration` | `./packages/desktop/src-tauri/crates/core/orchestration/` | **未声明** | 接口定义不在盘（`schemaMissing`） |
| `Backend.Core.Workflow` | `./packages/desktop/src-tauri/crates/core/workflow/` | **未声明** | 接口定义不在盘（`schemaMissing`） |
| `Backend.Infra.AgentRuntime` | `./packages/desktop/src-tauri/crates/infra/agent/` | **未声明** | 接口定义不在盘 |
| `Backend.Infra.ChecksRuntime` | `./packages/desktop/src-tauri/crates/infra/checks/` | **未声明** | 接口定义不在盘 |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | **已声明但解析不可用**：`src/lib.rs` 的解析报告「与元素 `Backend` 是同一个文件」 | 接口定义不在盘 |
| `Desktop` | `./packages/desktop/src/` | **未声明**（约定候选皆不在盘） | 接口定义不在盘 |
| `Desktop.GeneratedBindings` | `./packages/desktop/src/types/generated/` | **显式「无入口」**（读数以「`none` 落在该元素的 `path` 之外」的成因呈现） | 接口定义不在盘（生成物面，`api = none`） |

---

## 二 · `design.md` 变更清单按模块层级重排

> 文件清单择要（与 archive `design.md`「变更清单」同源，只重排分组、不改条目内容）；`修改意图` 全部为 `修改行为`（该 change 全部条目都改变公开面或行为，无一模块是 `纯重构` / `内部实现`）。

### 模块 Backend.Core.Archi

- 入口：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`
- 覆盖：`./packages/desktop/src-tauri/crates/core/archi/`
- 修改意图：`修改行为`
- 新增文件：`src/drift/fact.rs`
- 修改文件：`src/drift/report.rs`、`src/drift/mod.rs`、`src/scan/owner.rs`、`src/scan/mod.rs`、`src/relation.rs`、`src/api/check.rs`、`src/api/mod.rs`、`src/api/paths.rs`、`src/dto.rs`、`src/lib.rs`、`src/edit/warnings.rs`
- 测试文件：`src/drift/report_test.rs`、`src/drift/mod_test.rs`、`src/drift/fact_test.rs`、`src/scan/owner_test.rs`、`src/scan/mod_test.rs`、`src/relation_test.rs`、`src/api/check_test.rs`、`src/api/mod_test.rs`、`src/api/paths_test.rs`、`src/api/emit/mod_test.rs`、`src/dto_test.rs`、`src/edit/warnings_test.rs`、`tests/vocabulary_test.rs`、`tests/perf.rs`、`tests/golden_test.rs`

### 模块 Backend.Infra.ArchiRuntime

- 入口：`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`
- 覆盖：`./packages/desktop/src-tauri/crates/infra/archi/`
- 修改意图：`修改行为`
- 修改文件：`src/runner.rs`、`src/lib.rs`
- 测试文件：`src/report_test.rs`、`src/runner_test.rs`

### 模块 Backend.Infra.AgentRuntime

- 入口：（未声明——模型未给出，MUST NOT 编造）
- 覆盖：`./packages/desktop/src-tauri/crates/infra/agent/`
- 修改意图：`修改行为`
- 修改文件：`src/compose.rs`、`src/archi_knowledge.rs`、`src/archi-knowledge.md`、`src/sdk/mount.rs`、`src/sdk/archi_tool.rs`、`src/sdk/preclose.rs`、`src/sdk/archi_drift_view.rs`
- 测试文件：`src/compose_test.rs`、`src/archi_knowledge_test.rs`、`src/sdk/mount_test.rs`、`src/sdk/archi_tool_test.rs`、`src/sdk/preclose_test.rs`、`src/sdk/archi_drift_view_test.rs`

### 模块 Backend.Core.Orchestration

- 入口：（未声明）
- 覆盖：`./packages/desktop/src-tauri/crates/core/orchestration/`
- 修改意图：`修改行为`
- 修改文件：`src/port.rs`、`src/steps.rs`、`src/walker.rs`、`src/decision.rs`、`src/prompt.rs`
- 测试文件：`src/port_test.rs`、`src/steps_test.rs`、`src/walker_test.rs`、`src/decision_test.rs`、`src/prompt_test.rs`

### 模块 Backend.Core.Workflow

- 入口：（未声明）
- 覆盖：`./packages/desktop/src-tauri/crates/core/workflow/`
- 修改意图：`修改行为`
- 修改文件：`src/write/phase_table.rs`、`src/prompts/proposal-planner.md`、`src/prompts/dev-design-planner.md`、`src/prompts/code-analyze-planner.md`
- 测试文件：`src/write/phase_table_test.rs`（三个 md 的 prose 断言落点）

### 模块 Backend.Infra.ChecksRuntime

- 入口：（未声明）
- 覆盖：`./packages/desktop/src-tauri/crates/infra/checks/`
- 修改意图：`修改行为`
- 修改文件：`src/mutation/mod.rs`
- 测试文件：`src/mutation/mod_test.rs`

### 模块 Backend.Shell

- 入口：（模型声明为 `packages/desktop/src-tauri/src/lib.rs`，但解析不可用——与元素 `Backend` 同一个文件；按「入口读数不可用 ⇒ 不写出推定值」处理，降级由测试设计承接）
- 覆盖：`./packages/desktop/src-tauri/src/`
- 修改意图：`修改行为`
- 修改文件：`commands/archi/mod.rs`、`commands/change_flow/mod.rs`、`bindings/mod.rs`
- 测试文件：`commands/archi/mod_test.rs`、`commands/change_flow/mod_test.rs`、`bindings/mod_test.rs`

### 模块 Desktop

- 入口：（未声明）
- 覆盖：`./packages/desktop/src/`
- 修改意图：`修改行为`
- 修改文件：`lib/ipc.ts`
- 测试文件：`lib/ipc.test.ts`

### 模块 Desktop.Views.Architecture

- 入口：（未声明）
- 覆盖：`./packages/desktop/src/views/architecture/`
- 修改意图：`修改行为`
- 修改文件：`lib/drift-marks.ts`、`hooks/use-archi-drift.ts`、`components/architecture-panel.tsx`、`components/dashboard/contract-panel.tsx`
- 测试文件：`lib/drift-marks.test.ts`、`hooks/use-archi-drift.test.ts`、`hooks/use-archi-api-check.test.ts`、`components/architecture-panel.test.tsx`、`components/dashboard/contract-panel.test.tsx`

### 模块 Desktop.GeneratedBindings

- 入口：（显式「无入口」）
- 覆盖：`./packages/desktop/src/types/generated/`
- 修改意图：`修改行为`
- 修改文件：`**`（`bindings:export` 重生成，MUST NOT 手改）

### 无归属

| 文件 | 原因 |
|---|---|
| `packages/desktop/package.json` | 不在任何模块的覆盖范围内（`Desktop` 覆盖 `./packages/desktop/src/`，包清单在 `src/` 之外） |
| `.dev-team/architecture/config.json` | 不在任何模块的覆盖范围内（架构域配置属登记面，未被任何元素的覆盖范围认领） |

**归属核对结论**: archive `design.md` 的实现文件 / 测试文件条目**全部**能落到某一模块分组（9 个模块 + 2 条无归属），零「模块覆盖内的文件被塞进无归属」、零「覆盖外的文件被挂进模块」——即 D10 判据①②在该 change 上通过。

---

## 三 · 按其 `test-design.md` 重判粒度与落点

| 模块 | 契约面 · 意图 | 入口读数 | 新映射判定 | 派生测试文件落点 | 章节数（现状 → 重判） |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 有效契约 · 修改行为 | 已声明 | **模块级** | `packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs`（`<入口目录>/lib` + `_test.rs`） | 15 → 1 |
| `Backend.Infra.ArchiRuntime` | 有效契约 · 修改行为 | 已声明 | **模块级** | `packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs` | 2 → 1 |
| `Desktop.Views.Architecture` | 接口面留白（非有效契约）· 有公共 API 表 · 修改行为 | **未声明** | **文件级**（降级：有公共 API 表但入口未声明 ⇒ 其余 ⇒ 文件级） | 按文件约定：每个源文件旁的 `<主干>.test.ts(x)`（与现状一致） | 5 → 5 |
| `Backend.Core.Workflow` | 无契约（`schemaMissing`）· 修改行为 | **未声明** | **文件级（被迫降级）** | `src/write/phase_table_test.rs`（`phase_table.rs` 的 sidecar）；三个 md 的 prose 断言同落该文件 | 4 → 4 |
| `Backend.Core.Orchestration` | 无契约 · 修改行为 | 未声明 | 文件级 | `<主干>_test.rs` | 5 → 5 |
| `Backend.Infra.AgentRuntime` | 无契约 · 修改行为 | 未声明 | 文件级 | `<主干>_test.rs` | 7 → 7 |
| `Backend.Infra.ChecksRuntime` | 无契约 · 修改行为 | 未声明 | 文件级 | `src/mutation/mod_test.rs` | 1 → 1 |
| `Backend.Shell` | 无契约 · 修改行为 | 已声明但**解析不可用** | **文件级**（入口读数不可用按未声明处置，见 W-1） | `<主干>_test.rs` | 3 → 3 |
| `Desktop` | 无契约 · 修改行为 | 未声明 | 文件级 | `src/lib/ipc.test.ts` | 1 → 1 |
| `Desktop.GeneratedBindings` | 无契约 · 显式「无入口」 | 显式无入口 | 文件级（生成物面；断言挂 `ipc.test.ts`） | —（无独立章节） | 0 → 0 |

**章节总数**: 43 → 28（两个模块级单元各合并若干 per-file 章节：`Backend.Core.Archi` 15 → 1、`Backend.Infra.ArchiRuntime` 2 → 1）。

**两个必测场景的落点实测**:

- 「有效契约 + 入口已声明 ⇒ 模块级」：`Backend.Core.Archi` —— 派生出 `crates/core/archi/src/lib_test.rs`。该文件**当前不在盘**（`crates/core/archi/src/` 下零 `lib_test.rs`），而同仓已有 7 份 `lib_test.rs`（`core/agent` / `core/config` / `core/notification` / `infra/agent` / `infra/exec` / `infra/vcs` / `infra/watch`）⇒ 命名规则与本仓既有约定一致，但该模块的既有语料是 15 份 per-file sidecar，模块级落点意味着「聚合到一个新文件」。这是本 delta 未明写的实际代价（见 W-3）。
- 「入口未声明 ⇒ 被迫降级」：`Backend.Core.Workflow` —— 该 change 改的正是 `phase_table.rs` 与三份角色 md；`schemaMissing` + 入口未声明 ⇒ 章节仍按源文件出，落 `phase_table_test.rs`，并记「建议上游补入口」。**与 archive 现状一致**（该 change 的 test-design 本就把这 4 份文件落同一测试文件），说明降级路径不会破坏既有产物。

---

## 四 · 与 test-gen 现状解析面的逐条比对

test-gen 的解析面来自 `test-gen-generator.md` 的过程 2 / 6 与 `test-gen-evaluator.md` 的 G1–G3（本 change 逐字不改）。

| # | test-gen 现状口径 | 新设计侧产物 | 命中情况 |
|---|---|---|---|
| C-1 | 过程 2 解析 `用例` 表**五列**（`测试文件` / 测试对象 / 路径类型 / 测试条件 / 迭代类型） | `#### 用例` 表 4 列，**无 `测试文件` 列**（T8-U4 明写「无 `测试文件` 列」） | **冲突（现状即存在，模块级后影响放大）**：现状 per-file 章节的 `###` 右侧可反推测试文件，五列表里缺列不影响；模块级章节下测试文件只剩 `###` 右侧一个来源，test-gen 的「按 `测试文件` 列落盘」这条引导彻底失效 |
| C-2 | 过程 6 + G2：测试文件**与每个源文件同目录共存**（按源文件主干命名） | 模块级落点由**入口**派生（`<入口目录>/<入口主干>_test.rs`），与模块内其余源文件无关 | **冲突**：`lib_test.rs` 与 `lib.rs` 同目录 ⇒ G2 对该文件**恰好 pass**，但 test-gen 仍会为模块内其余源文件各生成 `<主干>_test.rs`，与本 delta 的「模块级单章节」背离（同一模块的用例被拆到 15 个文件） |
| C-3 | G1：源码中每个公开方法均被测试覆盖（按源文件枚举） | 模块级 `#### 待测功能` 只锚接口定义的 op / 具名类型（`Backend.Core.Archi` 只有 2 个 op） | **冲突（最硬一条）**：`Backend.Core.Archi` 的 15 个源文件里的公开项远超 2 个 op ⇒ G1 判 fail；除非既有 15 份 sidecar 被保留并计入覆盖（本 delta 未规定其去留） |
| C-4 | G3：`用例` 表每行已生成对应骨架（`测试文件` 已创建 / `测试对象` 已生成 / `测试条件` 已生成） | 模块级章节无 `测试文件` 列，`测试对象` 是接口 op 名（`is_identifier`）而非源文件方法名 | **冲突**：`测试文件` 一栏无输入 ⇒ 该行无法机械对拍；`测试对象` 与生成代码里的 `describe` 名易错位 |
| C-5 | 过程 3：直接读**受影响源文件**取签名 | 模块级章节的左侧是模块 FQN，**不是路径** | **冲突**：test-gen 无法据左侧定位源文件 ⇒ 要么回落到旧的 per-file 生成，要么按 `###` 右侧猜一个文件 |

**可解析性判定**:

- **结构上可解析**：`### <左侧> -> <测试文件>` 仍是同一个分隔形态，左侧两形态（模块 FQN / 文件路径）不需新语法；`## 验收范围` 仍 3 列（T8-G1 不变）。
- **语义上不可解析**：test-gen 缺「模块 FQN → 源文件集合」的解析步骤，其引导全部锚在「源文件 → 同名测试文件」上。模块级章节会让它**丢源文件锚点**（C-5）、**G1 必 fail**（C-3）、**G3 无法对拍**（C-1 / C-4），并触发**per-file 重复生成**（C-2）。
- **结论**: 模块级产物「产物形态可读、生成语义不可读」——与 proposal「已知窗口期」的判断一致，不得在本 change 修复（test-gen 不同批）。

---

## 五 · 窗口期清单（演练发现，逐条记账）

| ID | 发现 | 影响 | 处置 |
|---|---|---|---|
| W-1 | **入口已声明但解析不可用**：`Backend.Shell` 的入口读数带「与元素 `Backend` 是同一个文件」的成因 | 本 delta 的映射只区分「已声明 / 未声明 / 显式无入口」，未钉死「已声明但不可用」 | 演练按「**读数不可用 ⇒ 等同未声明（文件级）+ 建议上游补入口**」处置；建议后续 proposal 在映射表补该行（本 change 不改 spec） |
| W-2 | **显式「无入口」在读数里以成因形态出现**（`Desktop.GeneratedBindings`：`none` 落在该元素的覆盖范围之外） | 若 planner 把成因当成「解析失败」⇒ 可能误记 `## 不可测试项`（应记文件级） | 条款已覆盖第 4 行（「入口声明为『无入口』⇒ 文件级」），演练确认该形态需按「显式无入口」读；追加提示属后续治理 |
| W-3 | **`Desktop.Views.Architecture` 口径反转**：archive 的 test-design 把它当「模块根」分章（旧口径），但它是「接口面留白 + 入口未声明」 | 新映射下必须降为文件级；同一 change 的「模块根章节」从 3 个降到 2 个 | 属本 delta 的有意换面（决策 D-3 / D-4）；演练已确认降级后 5 个章节原样保留、零破坏 |
| W-4 | **模块级落点是新文件**：`crates/core/archi/src/lib_test.rs` 不在盘，既有语料是 15 份 per-file sidecar | 模块级「聚合到一个入口同级文件」与既有语料布局并存，既有测试的去留本 delta 未规定 | 记入窗口期；test-gen 对齐（G1 / G2 / G3 与列数）时一并定（proposal「不含 ①」） |
| W-5 | **test-gen 五条冲突**（C-1…C-5，其中 C-3「G1 必 fail」为硬冲突） | 模块级设计产物在 test-gen 侧可能被判 fail 或落错目录 | 已知窗口期，由后续变更承接；本 change 只对齐设计侧 |
| W-6 | **断言面窗口**：`phase_table_test.rs` 的 `evaluator语料逐份项数与id序列守卫` 期望 `test-design` 恰 11 项（T1–T11），换面后为 13 项 | 换面落地到测试相位闭环前该断言红 | 属 D-7 的已知窗口期（断言面移交测试相位）；以本 change 的 needle 表为同源锚同批更新 |

**演练结论**: 模块层级可无损重排该既有 change 的变更清单（9 个模块 + 2 条无归属，归属零冲突）；新映射把 43 个 per-file 章节收敛为 28 个（2 个模块级 + 26 个文件级），两个必测场景（`Backend.Core.Archi` 模块级 / `Backend.Core.Workflow` 被迫降级）均派生出确定的测试文件路径；与 test-gen 现状解析面的 5 条冲突全部落在「生成语义」而非「产物结构」，与 proposal 的窗口期判断一致。
