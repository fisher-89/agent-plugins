# 突变范围按模块划分
workflow_type: requirement

## 一句话

把突变范围的粒度从「变更文件（+ 同目录同名源码反推）」换成「变更文件所属的模块 → 模块内全部源码文件」。例：模块的测试文件变更时，突变该模块内所有源码文件。

## 现状：突变范围怎么算出来的

```
change_edit_set(root, HEAD)  ──► files  (变更文件清单：tracked diff + untracked)
change_edit_patch(root, HEAD) ──► patch  (unified diff)
                │
                ▼  bucket_suites(root, suites, files)   [infra/checks/src/mutation/mod.rs]
  excludes 全桶消费（任何 suite 排除 glob 命中 → 不入任何桶）
  最长前缀匹配 suite.root → bucket（jest/vitest/vite-plus → Stryker；rust → cargo-mutants）
  ├─ Stryker 桶：
  │     .i.* / 非可插桩扩展名 → 剔除
  │     测试文件（__tests__/ · .test. · .spec.）→ 剔除 + 反推同目录同名源码（a.test.ts → a.ts）
  │     其余源文件 → 入 mutate 面
  └─ rust 桶：文件照入（含 *_test.rs / tests/*.rs；无测试文件识别）
                │
                ▼  每桶一次 spawn（整体执行，不切段）
  ├─ Stryker:        mutate = bucket.files
  └─ cargo-mutants:  --in-diff slice_patch(patch, bucket.files)   ← 行级精度：只突变改动行
```

关键代码落点（`crates/infra/checks/src/mutation/mod.rs`）：
- `bucket_suites`：归桶 + 过滤 + `derive_source_file` 反推同目录同名源码
- `is_test_file`：只服务 Stryker 桶（`__tests__/`、`.test.`、`.spec.`）
- `execute_suite`：rust 走 `segments::slice_patch(patch, bucket.files, exec_rel)` + `cargo_mutants::run_suite`；Stryker 走 `stryker::run_suite`（`mutate` = bucket.files）
- `steps.rs`（core/orchestration）把 `change_edit_set` / `change_edit_patch` 注入 `MutationRunner::run(root, name, files, patch, ...)`

## 现状对「测试文件变更」的待遇（痛点实证）

| 侧 | 测试文件变更 → 突变什么 | 实测 |
|---|---|---|
| js (Stryker) | 只反推同目录同名源码（`a.test.ts` → `a.ts`）；无同名源码（如 `use-agent-session.throttle.test.tsx`）→ 全桶滤空 → EmptyDiff skip | 单文件 `src/lib/ipc.ts` = 105 mutants |
| rust (cargo-mutants) | `--in-diff` 补丁里测试文件的 hunk 被 cargo-mutants 自滤（`#[test]` / `#[cfg(test)]` 不产突变体）→ 0 突变体 → ZERO_MUTANTS_PAYLOAD → score 100 假绿 | 2026-12-28 那次：patch 4 文件（含 2 个 `*_test.rs`），19 个突变体全来自 2 个源文件（report_view.rs 13 + mod.rs 6），测试文件 0 |

⇒ 纯测试文件变更（test-only）在 rust 侧等价于「没跑突变」，在 js 侧只碰同名源码。

## 可选的「模块」边界（仓库里现成的三个候选 + 一个重方案）

### A. 目录 = 模块（机械）
- 前端已有「目录 = 模块」的成文约定（desktop-frontend-module-entry：每个目录型元素各持 index.ts 入口）
- 规模（非递归，源码/行数）：`src/views/changes/flow` 17 / 2143；`src/lib` 14 / 2139；`crates/core/archi/src` 22 / 5439；`crates/infra/agent/src/sdk` 28 / 7797；`crates/infra/store/src` 10 / 7511
- 优点：零新依赖、语言无关、不读 archi 模型
- 缺点：rust 的 `src/` 根目录往往就是整个 crate（`crates/core/checks/src` = 7 文件）；目录与 rust 的 `mod` 树不重合（file module `aggregate.rs` 与 `parser/` 目录混住）；递归 vs 非递归要定

### B. 架构模型元素 = 模块（FQN + path）
- 现成机制：`.dev-team/architecture/models/**/*.toml` 55 个 `kind = "module"` + package 元素；`archi::scan::owner::OwnerIndex` 最长前缀 file → FQN；报告页签已经按 FQN 分组（`report_view.rs::annotate` + 前端 `groupByModule`）
- 归属分布（源文件数，实测）：
  - 前端：`Desktop.Components.Ui` 45（已被 excludes 排除）、`Desktop.Views.Architecture` 32、**`Desktop` 25（根兜底：src/lib、src/hooks、src/types、welcome-view）**、`Desktop.Views.Changes.Flow` 17、`Desktop.Views.Explores` 12
  - rust：`Backend.Infra.AgentRuntime` 42、`Backend.Core.Workflow` 28、`Backend.Core.Archi` 17、`Backend.Infra.ChecksRuntime` 15、`Backend.Core.Checks` 13
- 优点：与设计 / test-design / 报告页签的「模块」同词同 FQN；边界是声明出来的（`Backend.Core.Orchestration.Steps` 甚至就是 steps.rs + steps_test.rs 两个文件）
- 缺点：根元素（`Desktop` / `Backend`）是兜底归属 → 改 `src/lib/ipc.test.ts` 会突变整个 `Desktop`（25 文件）；`checks-runtime` 现在不依赖 `archi`（要加 infra → core 依赖，或把展开放命令层/steps 层）；工作区没有模型时全部无主，需要兜底

### C. 语言内建的模块
- rust：`mod` 树（`parser/mod.rs` 目录 vs `aggregate.rs` 文件模块）；js：barrel 目录（含 index.ts 的最近祖先目录）
- 优点：语义最准；缺点：要 AST / mod 解析；js 的 `hooks/`、`lib/` 明确不 re-export（没有 index.ts）

### D. 配置声明（tests[].modules 之类）
- 新 config 键 + schema 镜像 + 校验 + 一致性测试；用户手写模块边界。最重，且没有迹象要求。

## 触发语义（要定的一件事）

1. 只有测试文件变更 → 扩到模块内全部源码；源文件变更仍走现状（js 变更文件 / rust `--in-diff` 行级）
2. 任何变更文件（源 or 测试）→ 所属模块全部源码（真正的「按模块划分」；行级精度消失）
3. 源文件变更 → 变更文件 + 模块内其它源码；测试文件变更 → 模块内全部源码

## rust `--in-diff` 的连带问题（最关键的技术岔路）

- `--in-diff <patch>` 是行级：补丁里没有的模块源文件根本不在突变面。要「模块内所有源码文件」全量突变：
  - 换 `cargo mutants --file <glob>`（可多次传，cargo-mutants 自带文件过滤）→ 不再需要补丁；`change_edit_patch` 在突变链路上唯一消费者消失，`segments.rs` 的 slice_patch / rewrite_section_paths 整套补丁切片逻辑（含大量测试）跟着退役或转作他用
  - 或生成「整文件都算改动」的伪补丁继续 `--in-diff`（把模块每个源文件全文当 added 行）——不自然，untracked / 编码细节易出错
- Stryker 侧零 CLI 改动：`mutate` 列表直接填模块源文件；现成过滤链（excludes / 可插桩 / `.i.*` / 测试文件剔除）照用
- rust 现在没有「测试文件」识别（`is_test_file` 只服务 Stryker 桶）——要判断「`*_test.rs` / `tests/*.rs` 变更」得补 rust 侧测试文件判据

## 成本（最大风险）

- rust 实测 ~10 s/mutant（SEC_PER_MUTANT），单次 spawn 固定开销 ~210 s（源码树复制 + 冷编）；cargo-mutants 无增量缓存
- 模块级全量突变估算（行数/12 或文件数×22）：
  - `crates/core/checks/src` 7 文件 ≈ 154 mutants ≈ 26 min
  - `crates/core/archi/src` 22 文件 5439 行 ≈ 450 mutants ≈ 75 min
  - `crates/infra/agent/src/sdk` 28 文件 7797 行 ≈ 650 mutants ≈ 110 min
  - `Backend.Infra.AgentRuntime`（archi 口径 42 文件）≈ 900+ mutants ≈ 2.5 h+
  - 超时估算 `max(3600s, mutants×10×2)` 会跟着变成几小时
- js（Stryker）：`src/lib/ipc.ts` 105 mutants 那次整跑 7m45s（含全量 dry run 2m56s）；`src/lib` 整目录 14 文件 ≈ 1280 mutants → 首次 30-60 min；但有 incremental（未变文件旧结果复用）+ perTest（只跑覆盖的测试），后续轮次只重跑变化部分
- 复用门现在扫 `suite_root`（整个 suite 递归 mtime）——已经是 suite 级不是模块级；按模块后是否要把复用粒度改成模块级（否则 A 模块改动会顺带作废 B 模块的复用）

## 落点

- 范围计算全在 `bucket_suites`（`crates/infra/checks/src/mutation/mod.rs`，纯 + 读盘）；`steps.rs` 把 `change_edit_set` / `change_edit_patch` 注入 `MutationRunner::run`
- 模块展开放哪：
  - 放 `bucket_suites`：runner 内自己读盘 / 读模型（目录方案零新依赖；archi 方案要给 `checks-runtime` 加 `archi` 依赖，或把 OwnerIndex 从命令层传进来——`MutationRunner::run` 只有四参，没有模块入参）
  - 放命令层 / steps：`steps.rs` 在 orchestration（core）不能依赖 infra；命令层 `src/commands/changes/mod.rs` 有 `archi::dto::graph_view` + `OwnerIndex::build` 先例，但突变步骤不在命令层
- spec 现写「全仓 MUST NOT 存在第二处取 diff / 反推突变文件的触点」——`derive_source_file` 升级为模块展开后，这条「反推」的落点要重新声明

## 决策记录

- 模块边界：**B（架构模型元素 = 模块）**
- 根元素兜底：**同名源码归属优先 + 根兜底不扩展**（顶层 FQN 无点的 `Desktop` / `Backend`）
- 触发语义：**1（只有测试文件变更扩到模块；源文件变更保持现状）**
- 生效范围：**仅 TS（Stryker 桶）**；rust 保持现状（`--in-diff` 行级，R1/R2/R3 岔路搁置）
- 大模块阈值：**单模块（排除子模块范围）估突变体 > 3000 → 保持现状文件级（不扩展）**（估 = 源文件总行数 × 0.6，复用 `MUTANTS_PER_LINE`；本仓当前无模块触阈）

### cargo-mutants 实测（27.1.0）

- `--in-diff <整文件替换补丁>` 与 `--file <file>` 的 `--list` 输出逐行相同（reuse.rs 9 个 mutant）
- `--in-diff` 校验新侧内容与源文件一致；同内容替换行（`-X`/`+X` 同文本）也算「触及」
- `--file` + `--in-diff` 同用是交集
- 测试代码零突变体：`--file crates/core/checks/src/reuse_test.rs` → 0；`--file crates/core/archi/tests/golden_test.rs` → 0；只碰 `reuse_test.rs` 的整文件补丁 `--in-diff` → `INFO No mutants to filter`
- 结论：cargo-mutants 无测试文件 ↔ 源码的关联分析（也无覆盖分析），「测试文件 → 模块 → 源码」只能由我们的代码做；rust 保持现状 ⇒ rust 纯测试变更仍是 0 突变体（score 100 假绿，已知缺口，未变）

---

## 已定规则（三步解析）

```
变更文件
  ├─ 是测试文件？→ 取同名源码 → 用源码的归属 FQN（修掉 12/15 对错配）
  ├─ 否则 → 用自己的归属 FQN
  └─ FQN 是根兜底（Desktop / Backend）或解析失败 → 不扩展，走现状（文件级 / 行级）
```

- 触发：**只有测试文件变更**才把所属模块的全部源文件拉进突变面；源文件变更保持现状（js 变更文件；rust `--in-diff` 行级）
- **生效范围：仅 TS（Stryker 桶）。rust 保持现状**（`--in-diff` 行级不动，R1/R2/R3 岔路搁置）
  - rust 侧已知缺口（未变）：纯测试文件变更 → `--in-diff` 只碰 `*_test.rs` → cargo-mutants 自滤 → 0 突变体 → `ZERO_MUTANTS_PAYLOAD` → score 100 假绿
- 根兜底判定：顶层元素（FQN 无点）：`Desktop`（path `./packages/desktop/src/`）、`Backend`（path `./packages/desktop/src-tauri/`）
- js 侧无冲突：`mutate` = 测试变更模块的源文件 ∪ 变更源文件（Stryker 没有 in-diff）

### TS 桶的归桶逻辑（改后）

```
for file in change_edit_set:
  excluded（任何 suite excludes 命中）→ 跳过
  bucket = best_bucket_index(file)（最长前缀 suite.root）
  Stryker 桶：
    .i.* / 非可插桩扩展名 → 跳过
    是测试文件（__tests__/ · .test. · .spec.）:
       source = derive_source_file(file)          // a.test.ts → a.ts（现有）
       fqn = owner_of(source) 优先，否则 owner_of(file)
       fqn 存在且不是根兜底:
           module_files = 该 FQN 拥有的源文件（owner_of == fqn，天然不含子元素——最长前缀）
           est_mutants = Σ 行数 × MUTANTS_PER_LINE(0.6)   // 复用 stryker.rs 现有估算口径
           est_mutants > 3000 → 不扩展（保持现状：push_inferred_source(source)）
           否则 → module_files（同一过滤链）入 bucket.files
       fqn 是根兜底 / 无主 → 保持现状：push_inferred_source(source)（在盘才入）
       跳过（测试文件自身永不入 mutate 面）
    否则（源文件）：bucket.files.push(file)       // 现状，只改这一文件
```

- **阈值：单模块（排除子模块范围）估突变体 > 3000 → 保持现状文件级（不扩展）**
  - 口径 = 该 FQN `owner_of == fqn` 的源文件总行数 × 0.6（复用 `MUTANTS_PER_LINE`）；「排除子模块」天然成立（最长前缀归属已把子元素 path 内的文件分给子元素）
  - 本仓当前无模块触阈：最大 `Desktop.Views.Architecture` 4081 行 × 0.6 = 2448；`Desktop.Views.Changes.Flow` 2143 × 0.6 = 1285 → 阈值是安全网

### TS 模块全量的真实成本（归档实测折算）

| 归档实测（同机制） | 文件 | 突变体 | 相关测试 | 墙钟 |
|---|---|---|---|---|
| 2026-12-21 archi-detail | 13 | 1074 | 543 | 9.2 min |
| 2026-12-24 retire-schema | 15 | 1098 | 2987 | 14.7 min |
| 2026-11-12 ask-tool-in-flow | 11 | 1317 | 814 | 23.5 min |
| 2026-11-17 session-midturn | 5 | 1060 | 1049 | 15.4 min |
| 2026-12-27 archi-model | 1 | 105 | 2872 | 7.8 min |

关键变量是「多少测试覆盖该模块」（perTest 下每个突变体只跑覆盖它的测试子集）。折算：
- `Desktop.Views.Architecture` 32 文件 4081 行 → est 2448 → ~30–50 min（最大）
- `Desktop.Views.Changes.Flow` 17 / 2143 → est 1285 → ~15–25 min
- `Desktop.Views.Changes` 9 / 2096 → est 1257 → ~15–25 min
- `Desktop.Views.Explores` 12 / 1596 → est 957 → ~12–18 min
- `Desktop.Views.Agents` 8 / 1548 → est 928 → ~12–18 min
- 其余 ≤10 文件 → ≤12 min
- 超时估算不卡：`estimate_timeout_ms`（`round_ms` 实测 79.8 s）给 Flow 级模块 ~5.7 h 上限
- incremental 只对「连续同模块」有效（增量文件每轮按 `mutate` 裁剪，换模块后旧模块记录被裁掉）
- 目录退化对大模块基本无效：`Desktop.Views.Changes.Flow` 是单层平目录（目录 = 模块）
- 依赖与落点：`checks-runtime` 加 `archi = { workspace = true }`（infra → core，无环）；模型关系同步补 `Backend/Infra/ChecksRuntime.toml` → `[[relation]]` to `Backend.Core.Archi`；`archi::dto::graph_view(root)` 模型诊断非空 → elements 空 → 全部无主 → 走现状
- spec 影响：`desktop-mutation-testing`「突变执行框架矩阵与映射表」的 Stryker 桶过滤段（测试文件剔除并反推同目录源码 → 反推模块全部源码文件）；「全仓 MUST NOT 存在第二处…反推突变文件的触点」的落点仍为 `bucket_suites`

---

## B 方案的实地数据（已选）

### 模块规模（源码文件，不含测试；est = rust 行数/12，js 行数×0.6）

| 模块 | 语言 | 源文件 | 行数 | 估算突变体 |
|---|---|---|---|---|
| Backend.Infra.AgentRuntime | rust | 42 | 11363 | ~946 |
| Backend.Core.Archi.Api | rust | 9 | 7628 | ~635 |
| Backend.Infra.Store | rust | 10 | 7511 | ~625 |
| Backend.Shell | rust | 28 | 7014 | ~584 |
| Backend.Core.Workflow | rust | 28 | 6213 | ~517 |
| Backend.Infra.ChecksRuntime | rust | 15 | 5699 | ~474 |
| Desktop.Components.Ui | js | 45 | 5456 | （被 excludes 排除） |
| Desktop.GeneratedBindings | js | 3 | 4572 | （被 excludes 排除） |
| Desktop.Views.Architecture | js | 32 | 4081 | ~2448 |
| **Desktop（根兜底）** | js | 25 | 4079 | ~2447 |
| **Backend（根兜底）** | rust | 10 | 4025 | ~335 |
| Backend.Core.Checks | rust | 13 | 3001 | ~250 |
| Desktop.Views.Changes.Flow | js | 17 | 2143 | ~1285 |
| Desktop.Views.Changes | js | 9 | 2096 | ~1257 |

（`Desktop.Components.Ui` 45 文件与 `Desktop.GeneratedBindings` 3 文件已被 suite `excludes` 挡住，不进突变面。）

### 根元素兜底明细

`Desktop`（kind=package，path `packages/desktop/src/`）是兜底归属，共 56 文件（25 src / 31 test）：
- 源文件：`src/lib/*` 14 个（ipc.ts / parse.ts / diff.ts / token.ts / notify.ts / highlighter.tsx / explore-*.ts / agent-*.ts）、`src/hooks/*` 6 个、`src/components/file/file-viewer.tsx`、`src/components/standard/hooks/use-open.ts`、`src/components/standard/progress-overlay.tsx`、`src/types/dto.ts`、`src/test-setup.ts`
- 测试文件 31 个：含 `src/lib/*.test.ts`（14）、`src/hooks/*.test.ts`（6），**以及一批「同名源码属单文件元素」的测试**（combobox / dailog / drawer / pagination / select / tooltip / app / app-sidebar / notification-bell 的 test）

`Backend`（kind=package，path `packages/desktop/src-tauri/`）兜底 10 文件（全 src）：`build.rs` + `crates/tools/specta-zod-patched/src/*` 8 个 + 1。

### 测试文件与同名源码的归属错配（实测 15 对 / 13 组）

单文件元素（`Desktop.Components.Standard.Combobox` path 只有 `combobox.tsx`）不覆盖自己的测试文件 → 测试掉进 `Desktop`：

| 测试属 | 源码属 | 例 |
|---|---|---|
| Desktop | Desktop.Shell | app.test.tsx → app.tsx（3 对） |
| Desktop.Components.Agent | Desktop.Components.Agent.AgentError / AgentInput / AgentMessages / AgentSessionView / SessionPanel / AgentBlocks / ToolCards | 7 对 |
| Desktop | Desktop.Components.Standard.Combobox / Dailog / Drawer / Pagination / Select / Tooltip | 6 对 |

⇒ 若直接用「测试文件自己的归属」当模块，改 `combobox.test.tsx` 会落进 `Desktop`（25 src 文件 / ~2447 mutants），而不是它真正测的 `Combobox`（1 文件）。**「测试文件 → 同名源码 → 源码的归属」这一级优先**能修掉 12/15 对；剩 3 对（app / app-sidebar / notification-bell）源码属 `Desktop.Shell`。

### 无同名源码的测试文件

`use-agent-session.throttle.test.tsx`（→ `use-agent-session.throttle.tsx` 不存在）、`__tests__/` 形态（js）、`ipc-contract.test.ts` / `ipc-drift.test.ts`（测的是契约，不是同名文件）等，只能落自己的归属：`Desktop`（兜底）。

### 根兜底可选处置

1. **回退目录**（非递归）：`Desktop` 兜底文件 → `src/lib`（14 文件 ~1283 js mutants）、`src/hooks`（6 文件 ~933）、`specta-zod-patched/src`（8 文件 ~331）。成本可控，语义接近「目录 = 模块」
2. **不扩展**（现状文件级）：只突变变更文件本身（js 再走同名反推）——`src/lib` / `src/hooks` 的纯测试变更仍然不突变
3. **整模块接受**：`Desktop` 25 src → ~2447 js mutants（首次约 1.8 h）——不现实
4. **模型治理**：给 `src/lib`、`src/hooks` 等兜底面新建架构元素（另一件事，改模型 + 文档 + 关系）

### 落点与依赖

- `OwnerIndex::owner_of` / `OwnerIndex::build` 公开（`archi::scan::owner`），`archi::dto::graph_view(root)` 公开（模型诊断非空 → elements 空 → 全部无主，要兜底）
- `checks-runtime` 目前**不依赖** `archi`；若在 `bucket_suites` 里展开，要加 `archi = { workspace = true }`（infra → core 方向允许，archi 只依赖 foundation + 外部 crate，无环）——但**模型关系要同步补**：`Backend/Infra/ChecksRuntime.toml` 加一条 `[[relation]]` 到 `Backend.Core.Archi`，否则 archi 漂移门禁红
- 模块源文件枚举：`archi::scan::walk_source_files` 是 `pub(crate)`，`resolve::owned_files` 私有（且有 `MAX_ELEMENT_FILES=40` 截断）→ `checks-runtime` 要自己走一遍源文件（可用 std fs 或现成的 `glob` 依赖）再按 `owner_of == fqn` 过滤
- 模型文件入库（`.dev-team/architecture/models` 154 个文件 tracked）→ worktree 里也在；无模型的工作区全部无主

### rust 执行路线（cargo-mutants 27.1.0 已装，实测 `--help`）

- `-f, --file <FILE>`：glob 过滤要检查的文件（含 `/` 的 glob 匹配整条路径；可与 `--exclude` 并用）
- `-D, --in-diff <IN_DIFF>`：只突变 diff 触及的代码（现在的行级路线）
- `--iterate`：跳过此前已 caught 的突变体（**未探索**：落盘位置/是否依赖 `mutants.out` 被我们的清场删掉）
- `--list` / `--list-files`：可精确枚举突变体数（现在代码里没接，只有密度兜底）
- 模块全量 → 用 `--file` 且不带 `--in-diff`；`change_edit_patch` 在突变链路上就没有消费者了（`segments.rs` 的 slice_patch / rewrite_section_paths 整套补丁切片逻辑 + 测试跟着退役）
- Stryker 侧零 CLI 改动：`mutate` 列表直接填模块源文件；incremental 已经能「未改源码 + 未变测试的旧结果复用，只重跑变化部分」——正好配「测试文件变更 → 模块全量」这个场景

---

## 结论（最终方案）

### 一句话

TS（Stryker 桶）的突变面：**测试文件变更 → 用同名源码的架构归属 FQN 定位模块 → 把该模块拥有的全部源文件拉进 mutate 面**；源文件变更、根兜底归属、rust 桶一律保持现状。

### 规则（逐条）

1. **模块边界**：架构模型元素（`.dev-team/architecture/models/**/*.toml` 的 `path` + `archi::scan::owner::OwnerIndex` 最长前缀归属，FQN 为身份）
2. **测试文件 → 模块**：`derive_source_file`（`a.test.ts` → `a.ts`）优先取**同名源码的归属**；无同名源码时取测试文件自身归属
3. **根兜底不扩展**：FQN 为顶层元素（无点：`Desktop` / `Backend`）或无主 → 保持现状（js 仍走同名源码反推）
4. **触发**：只有测试文件变更扩到模块；源文件变更只入变更文件本身
5. **阈值**：单模块（`owner_of == fqn` 的源文件，天然不含子元素）总行数 × `MUTANTS_PER_LINE(0.6)` > 3000 → 保持现状文件级（本仓当前无模块触阈，最大 Architecture 2448）
6. **生效范围**：仅 Stryker 桶（jest / vitest / vite-plus）；rust 桶不动
7. **过滤链照旧**：excludes 全桶消费 / 可插桩扩展名 / `.i.*` / 测试文件不入 mutate 面；模块文件按各自 `best_bucket_index` 入桶

### 落点（实现面）

| 落点 | 改动 |
|---|---|
| `crates/infra/checks/src/mutation/mod.rs`（`bucket_suites`） | 测试文件分支：反推源码 → `owner_of` → 根兜底 / 阈值判定 → 模块源文件入桶；模块枚举（源文件 walk + `owner_of == fqn` + 过滤链） |
| `crates/infra/checks/Cargo.toml` | 加 `archi = { workspace = true }`（infra → core，无环） |
| `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml` | 补 `[[relation]]` → `Backend.Core.Archi`（否则 archi 漂移门禁红） |
| `openspec/specs/desktop-mutation-testing/spec.md` | Stryker 桶过滤段（测试文件剔除并反推同目录源码 → 反推模块全部源码文件 + 阈值 + 根兜底） |
| 测试 | `mutation/mod_test.rs` 归桶用例：测试变更扩模块 / 根兜底不扩 / 阈值不扩 / 无同名源码走自身归属 / 源文件变更不扩 |

### 已知缺口（未变，本轮不做）

- **rust 纯测试文件变更 → 0 突变体 → score 100 假绿**：cargo-mutants `--in-diff` 只认补丁触及行，测试代码零突变体（实测：`--file reuse_test.rs` 0、`tests/golden_test.rs` 0、只碰 `reuse_test.rs` 的补丁 `INFO No mutants to filter`），且无测试↔源码关联分析
- **`src/lib` / `src/hooks` 的测试变更**：归 `Desktop` 根兜底 → 不扩展 → 现状（`ipc.test.ts` → 同名 `ipc.ts`；`ipc-contract.test.ts` 无同名 → EmptyDiff）
- **大模块成本**：`Desktop.Views.Architecture`（32 文件 / 2448 est）首次全量 ~30–50 min；incremental 只对「连续同模块」有效
- **单文件元素的测试归属错配**（15 对）：靠「同名源码归属优先」修掉 12/15；剩 3 对（app / app-sidebar / notification-bell）源码属 `Desktop.Shell`

### 未探索线索

- cargo-mutants `--iterate`（跳过此前已 caught）的落盘位置与清场冲突
- cargo-mutants `--list` 精确枚举突变体数（现在只接密度兜底）
- 模型治理：给 `src/lib` / `src/hooks` 建元素（可让根兜底面也纳入模块）
