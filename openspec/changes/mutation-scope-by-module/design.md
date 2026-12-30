# 设计: mutation-scope-by-module

> **输入**：`proposal.md`（3 个涉及模块 / 5 组禁止修改模块 / AC-1…AC-9）、`specs/desktop-mutation-testing/spec.md`（MODIFIED 一条 + ADDED 一条 + Module Contract）与 `explore.md`（§B 方案数据 / 已定规则 / 落点）。
> **本相位落盘范围**：`design.md` / `tasks.md` + 模块文档 `ChecksRuntime.md` 随动（D-10，已落盘）。**拓扑零改动**：不调 `archi_element` / `archi_relation`（两条新边 proposal 相位已在案，`git status` 可见 `ChecksRuntime.toml` 的 2 条 `[[relation]]`）；**协议零改动**：不写 `.i.*`、不调 `archi_contract`（AC-8，接口面留白）；**不重导 bindings**（无 specta / DTO 变化）。
> **改动性质**：两处 Rust 源码改动（`mutation/mod.rs` 归桶展开 + `mutation/stryker.rs` 估算口径抽取）+ 一处 crate 内可见性提级（`testexec/mod.rs` 排除目录名）+ 一处依赖声明（`checks/Cargo.toml` 加 `archi`）+ 一处版本号 patch；零新文件、零新类型、零 DTO / 端口 / 协议变化、零前端改动、零配置键变化。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 3 组 + 1 组模型归属补充 | proposal 的 3 组与模型覆盖一致（`archi_detail` 读数）：`Backend.Infra.ChecksRuntime`（`./packages/desktop/src-tauri/crates/infra/checks/`，入口 `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`）/ `Backend.Core.Archi.Dto`（`./packages/desktop/src-tauri/crates/core/archi/src/dto.rs` + `dto_test.rs`，入口 `dto.rs`）/ `Backend.Core.Archi.Scan`（`./packages/desktop/src-tauri/crates/core/archi/src/scan/`，入口 `scan/mod.rs`）。proposal 的 `预期 path` 与模型声明值逐字一致。**补充分组 `Backend`（模型归属重分组，非 proposal 模块变更）**：`packages/desktop/src-tauri/Cargo.lock` 随 `archi` 依赖接入由 cargo 机械更新，`archi_resolve` 读数归属 `Backend`（via `packages/desktop/src-tauri`；包根覆盖 `./packages/desktop/src-tauri/`，已声明入口 `packages/desktop/src-tauri/src/main.rs`，`api = "none"`）——按模型归属挂入 `### 模块 Backend`，不落 `### 无归属`（覆盖内文件 MUST NOT 进无归属）。 |
| `### 禁止修改模块` 5 组 | 按 `archi_detail` 覆盖翻成文件（见 `### 禁止修改文件`）；均不进变更清单，本变更对五组覆盖内文件零改动。 |
| 模型声明（`.dev-team/architecture/models/**`） | **本相位零改动**：两条新边（`ChecksRuntime → Backend.Core.Archi.Dto` / `→ Backend.Core.Archi.Scan`）proposal 相位已落盘；`apis` / `types` **留空**（D-9，不声明粒度）。起点 `archi_check`：`status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空；`undeclaredDependency` 28 / `protocolUnlinked` 23 / `suppressed` 属存量；`unfulfilledDeclaration` 2 恰为本变更两条新边——实现落盘后由 `use` 导入兑现而消失；`artifacts.unformatted` 空 / `orphaned` 4 属存量）。 |
| 契约资产（本次 change） | 模块文档 `ChecksRuntime.md` **随动已落盘**（D-10，落点归 `### 无归属`）；协议文件 `crates/infra/checks/src/lib.i.rs` **零改动**（AC-8）；`dto.i.rs` / `scan/mod.i.rs` 零改动；模型声明见上一行。 |
| 接口面状态（留白 / 无可用契约） | 三个涉及模块**均记接口面留白 / 无可用契约**（见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）：「公共函数 / API」与「类型定义」两表零新增 / 零修改条目。 |
| 规格文本面 | 能力 delta 已在 `openspec/changes/mutation-scope-by-module/specs/desktop-mutation-testing/spec.md` 定稿，全量合并进基线归归档 `spec_sync_prompt`（幂等）；实现相位 MUST NOT 手抄 delta 正文、不改 `openspec/specs/**`（`openspec/**` 在模型 exclude 清单）。 |
| 数据面 / 配置 | 零配置键 / 默认值变化：`config.schema.json` 镜像与 `.dev-team/config.json` 逐字不动（阈值 3000 是代码常量，D-6）。 |
| 版本纪律 | `packages/desktop/package.json` `version` `0.8.27` → `0.8.28`（patch +1，实现相位；`archi_resolve`：`packages/desktop/package.json` 无元素覆盖）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 与 `crates/infra/checks/Cargo.toml` 的 crate 版本行（各 `0.1.0`）不随动。 |
| 术语 / 文案影响面普查 | 在三个涉及模块覆盖内 grep 旧口径（`测试文件`、`反推`、`判定 oracle`、`derive_source_file`、`突变面`）：命中面 = `crates/infra/checks/src/mutation/mod.rs` 的 4 处 doc / 行内注释（`is_test_file` doc 行 133-136、`derive_source_file` doc 行 145-148、`bucket_suites` 测试文件分支注释 行 519-520、`push_inferred_source` doc 行 557-559）+ `crates/infra/checks/src/mutation/stryker.rs` 的估算注释（行 129-136）+ 模块文档 `ChecksRuntime.md` 两处（「坑」段 Stryker 三过滤句 / 「不变量」段「都是代码常量」句，已随动落盘，D-10）。`Backend.Core.Archi.Dto` / `Backend.Core.Archi.Scan` 覆盖内零命中（不改口径）。`mod_test.rs` 的旧期望归测试相位（不入本清单）。 |
| 生成物与写盘 | `src/types/generated/` 零 diff（无 DTO / specta 变化）；零新写盘面——模块展开是只读模型 + 读盘（零 spawn、零写盘，AC-9 的「落盘后无新增 undeclaredDependency」由导入兑现）。 |
| 既有测试期望随基改 | 不入本清单、不写测试任务（测试归独立相位）：`mod_test.rs` 现有无模型 fixture 用例（`归桶反推_测试文件映射源码与i文件过滤` / `归桶_wpsweb同形_沙箱根共同祖先与反推源码` / `全桶滤空_emptydiff零spawn假绿防线` 等）继续成立——模型缺席 ⇒ 元素空 ⇒ 全部无主 ⇒ 现状路径（行为零回归）；模块展开 / 根兜底 / 阈值 / 无同名源码 / 源文件不展开 / 子元素不并入 / 过滤链 / rust 不受影响的新用例由 test-design / test-gen 相位承接。 |

### 契约资产与接口面处置（接口面留白 / 无可用契约）

**结论**：三个涉及模块的「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**——本变更全部改动落在私有实现内（`bucket_suites` 的 Stryker 测试文件分支 + 新增私有辅助函数 + 私有常量），对外导出名 / 签名 / 类型形状逐字不变 ⇒ 三组均记 **接口面留白 / 无可用契约**，本变更**不写 `.i.*`**、不改既有协议文件（AC-8）。

**原因**：

1. 无新增 / 修改的对外条目：`MutationRunner::run` 签名、`MutationTestOutcome`、`ProcessMutation`、`lib.i.rs` 的 11 个具名类型与零 op 面零变化（AC-8）；`Backend.Core.Archi.Dto` 的 `graph_view` / `ArchiGraph` / `ArchiElement` 与 `Backend.Core.Archi.Scan` 的 `OwnerIndex` / `Owner` 既有公开面被消费，零改动。
2. 新增辅助全为私有：`ModuleOwnership` / `load_module_ownership` / `owned_module_sources` / `stryker_bucket_for` 为 `mutation` 模块内私有；`stryker::estimate_mutants` 为 `pub(crate)`（crate 内面，跨元素零调用方）；`MODULE_MUTATION_ESTIMATE_LIMIT` 是代码常量（与既有 `EST_MUTANTS_PER_FILE` / `MUTATION_JOBS_DIVISOR` 同款——契约无常量位，模块文档「都是代码常量」段已明写不进 schema）。
3. 模块文档 `ChecksRuntime.md` 随动已落盘（D-10）；协议头注释块不刷（`artifacts.unformatted` 空，协议文件零改动）。
4. 新边的 `apis` / `types` 留空（D-9）——见决策留痕与 Q-1。

| 模块 FQN | 协议文件（在盘） | 接口面处置 | 原因 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型） | **接口面留白 / 无可用契约** | 改动全在私有 `bucket_suites` 分支与私有辅助；端口与类型面零变化；`lib.i.rs` 零改动（AC-8） |
| `Backend.Core.Archi.Dto` | `packages/desktop/src-tauri/crates/core/archi/src/dto.i.rs`（0 op / 36 具名类型） | **接口面留白 / 无可用契约** | 零代码改动；`graph_view` 既有公开面被消费 |
| `Backend.Core.Archi.Scan` | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.i.rs`（0 op / 10 具名类型） | **接口面留白 / 无可用契约** | 零代码改动；`OwnerIndex` / `Owner` 既有公开面被消费 |

### 决策留痕（本相位裁定）

| # | 议题 | 裁定 |
|---|---|---|
| **D-1** | 模型读取与归属上下文装配 | 沿用 `commands/changes/mod.rs::annotate_report` 同款形态：`archi::dto::graph_view(root_path).ok().filter(\|g\| g.diagnostics.is_empty()).map(\|g\| g.elements).unwrap_or_default()` + `archi::scan::owner::OwnerIndex::build(&elements)`。上下文在 `bucket_suites` 一次调用内**惰性构建一次**（`Option<ModuleOwnership>`，首次遇到 Stryker 桶测试文件变更时建，整个归桶循环复用），不逐文件重建、也不在无测试文件变更的调用（纯 rust / 纯源文件变更）付读模型成本。模型不可读 / 诊断非空 ⇒ 空元素表 ⇒ `owner_of` 恒 `None` ⇒ 全部无主 ⇒ 现状（零回归）。 |
| **D-2** | 测试文件 → 归属 FQN 的选取 | `let fqn = source(在盘).and_then(owner_of).or_else(|| owner_of(test_file))`：`derive_source_file` 反推出同名源码且源码**在盘**且 `owner_of` 有主（`Owner::Element`）→ 取源码归属；否则（无同名源码 / 源码不在盘 / 源码无主）→ 取测试文件自身归属。`Desktop` 根兜底场景（`ipc.test.ts` → `ipc.ts` 属 `Desktop`）按 D-3 落到「不展开 → 现状」，与 AC-3 一致。 |
| **D-3** | 根兜底判据 | 按 spec 的封闭判据取「FQN 是否含点」：`fqn.contains('.')` 为真才可展开；顶层 FQN（`Desktop` / `Backend`，无点）一律按根兜底 → 不展开，走现状（仅同名源码反推）。不读元素 `kind` / `metadata`（不造第二套判据）。 |
| **D-4** | 模块源文件枚举 | 按元素 `path` 条目枚举（文件型条目直接为候选；目录型条目递归走盘），再按 `owner_of(candidate) == fqn` 过滤（最长前缀归属天然排除子元素 `path` 内文件，AC-6）。走盘剪枝 = dot 目录 + `node_modules` / `dist` / `build` / `target` / `coverage` / `_stryker-tmp`（复用 `testexec::EXCLUDED_DIR_NAMES`，提为 `pub(crate)`，零行为变化）；不引新 crate（不引 `ignore` / `walkdir`）。`path` 条目归一为 repo 相对 POSIX（剥前导 `./`、去尾 `/`、`\`→`/`），与 `OwnerIndex` 归一口径同形。不按整仓遍历（成本高且要复刻 gitignore 语义）。 |
| **D-5** | 过滤链单点（模块文件经「同一过滤链」） | 把 `push_inferred_source` 的判定体提取为私有谓词 `stryker_bucket_for(root_path, suites, buckets, file) -> Option<usize>`：excludes 全桶消费 → 在盘 → 最长前缀归桶 → 桶必须是 Stryker → `.i.*` → 可插桩 allowlist → 非测试文件；命中返回桶下标。`push_inferred_source` 改调该谓词（签名与行为逐字不变，仍承担根兜底 / 无主 / 阈值超限的现状路径），模块展开共用同一谓词——「同一过滤链」不写第二份。 |
| **D-6** | 阈值口径与常量 | 候选集 = 经 D-5 过滤链的模块文件（= 真正会进 mutate 面的那份清单）；`est = stryker::estimate_mutants(root_path, &candidates)`（文件总行数 × `MUTANTS_PER_LINE` 0.6，与 Stryker 超时估算同一函数，C2）；`est > MODULE_MUTATION_ESTIMATE_LIMIT`（`3000.0`）→ 不展开，走现状（仅同名源码反推）。理由：被 excludes / 不可插桩 / `.i.*` / 测试标记挡掉的文件不产生突变体，计进估算只会无谓封死展开；本仓最大模块 `Desktop.Views.Architecture` 32 文件 4081 行 × 0.6 = 2448 ≤ 3000（无 excludes / 非插桩文件，两种口径同值）。阈值与密度均为代码常量，MUST NOT 进 `suite.mutation` / config schema（AC-4）。 |
| **D-7** | 模块文件的入桶范围 | 只入 Stryker 桶（经 D-5 谓词，各文件按各自 `best_bucket_index` 定桶；非 Stryker 桶文件跳过）——rust 桶零变化（AC-7）。模块展开只取 `owner_of == fqn` 的源文件，子元素不并入（AC-6）。 |
| **D-8** | 删除面与「无同名源码且无模块可展开」 | 保留既有 `root_path.join(&normalized).is_file()` 守卫：测试文件已不在盘（删除面）不驱动任何源码突变（模块展开同受该守卫）。无同名源码的测试文件（`__tests__/` 形态 / `x.throttle.test.tsx`）走自身归属展开；展开后仍无候选（根兜底 / 无主 / 阈值超限且无同名源码）→ 全桶滤空 → `EmptyDiff` skip（既有路径，AC-3）。 |
| **D-9** | 两条新边的 `apis` / `types` 留空（不声明粒度） | 留空。① `graph_view` 不在 `Backend.Core.Archi.Dto` 协议声明集（`dto.i.rs` 的 `Ops` 为空，只有类型面）⇒ 声明它必新增 `apiRelationMismatch`；② `OwnerIndex` 在实现里是值使用（`OwnerIndex::build(…)`），`Owner` 只在模式位出现——Rust 名字种类须以落盘后 `archi_trace(edge)` 实测为准，本相位不猜；③ 空清单的语义是「不声明粒度」（`drift` 跳过名字级两桶），实现落盘后 `unfulfilledDeclaration` 由导入兑现而消失、不新增 warn。补名字清单须先给 Dto 子协议补 `graph_view` 的 op 声明（另一件事，Q-1）。 |
| **D-10** | 模块文档随动 | `ChecksRuntime.md` 两处随本变更改口径（**已落盘**）：「坑」段 Stryker 三过滤句（测试文件 → 按架构归属展开模块源文件；根兜底 / 无主 / 超阈回退同名源码反推；删除面不入）与「不变量」段（新增「模块级突变面只扩测试文件变更（Stryker 桶）」一条 + 「都是代码常量」句补模块展开估算阈值）。协议文件零改动（D-9 与接口面留白）。 |
| **D-11** | 版本纪律 | `packages/desktop/package.json` `0.8.27` → `0.8.28`（patch +1，实现相位）；`tauri.conf.json` 零改动（`"version": "../package.json"` 跟随）；`src-tauri/Cargo.toml` / `crates/infra/checks/Cargo.toml` 的 crate 版本行不随动。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 测试文件变更展开所属模块（js） | C1：`bucket_suites` 测试文件分支 —— `derive_source_file` → 同名源码归属优先（D-2）→ 非根兜底（D-3）→ 模块源文件经同一过滤链（D-5）入 Stryker 桶；测试文件自身永不入面（既有剔除分支保留） |
| AC-2 无同名源码走自身归属 | C1：D-2 的 `or_else(owner_of(test_file))`；`__tests__/` 形态 `derive_source_file` 返回 `None` 直接落到自身归属 |
| AC-3 根兜底 / 无主不扩展 | C1：D-1（模型不可读 / 诊断非空 ⇒ 元素空 ⇒ 无主）+ D-3（`contains('.')` 判根兜底）→ 回退 `push_inferred_source(source)`（在盘且过同一过滤才入）；无同名源码则不驱动（D-8）→ `EmptyDiff` skip |
| AC-4 阈值安全网 | C2 `stryker::estimate_mutants`（复用 `MUTANTS_PER_LINE` 0.6）+ C1 `MODULE_MUTATION_ESTIMATE_LIMIT = 3000.0`（D-6）；`est > 3000` → 回退现状（仅同名源码）；阈值是代码常量，不进 `suite.mutation` / config schema |
| AC-5 源文件变更不扩展 | C1：非测试文件分支逐字保留（`buckets[index].files.push(normalized)`，只入变更文件本身） |
| AC-6 子元素不并入 / 过滤链不变 | C1：`owned_module_sources` 的 `owner_of == fqn` 过滤（D-4）+ `stryker_bucket_for` 谓词（D-5，excludes / 可插桩 / `.i.*` / 测试剔除 / 各按 `best_bucket_index` 入桶） |
| AC-7 rust 桶零变化 | C1：模块展开只在 Stryker 桶测试文件分支内、只入 Stryker 桶（D-7）；`segments.rs` / `cargo_mutants.rs` / rust 桶分支逐字不动 |
| AC-8 端口与协议面零变化 | 接口面留白 / 无可用契约（三组）；`MutationRunner::run` / `MutationTestOutcome` / `lib.i.rs` 零改动；不写 `.i.*` |
| AC-9 架构与版本纪律 | C3（`checks/Cargo.toml` 加 `archi = { workspace = true }` + `Cargo.lock` 机械更新，落 `### 模块 Backend`）→ 实现落盘后两条 `unfulfilledDeclaration` 消失、无新增 `undeclaredDependency`（D-9）；C5 `package.json` `0.8.27` → `0.8.28`（D-11） |

## 架构组件 (Architecture Components)

### C1 · 归桶时刻的模块级突变范围展开（`packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs`）

- **职责**：把 Stryker 桶「测试文件变更」分支从「只反推同目录同名源码」升级为「按架构归属定位模块 → 把该模块拥有的全部源文件拉进 mutate 面」；根兜底 / 无主 / 阈值超限回退现状。
- **具体改动**：
  1. `bucket_suites`（行 468）测试文件分支（行 519-528）：保留 `root_path.join(&normalized).is_file()` 守卫（删除面不驱动，D-8）→ 求 `source = derive_source_file(&normalized)` → 求 `fqn`（D-2：`source` 在盘且 `owner_of` 有主取源码归属，否则取 `owner_of(&normalized)`）→ `fqn` 缺失或 `!fqn.contains('.')`（根兜底，D-3）→ `push_inferred_source(source)` 现状路径 → 否则取元素 `path`（按 FQN 在元素表里查）→ 枚举候选 `owned_module_sources` → 逐候选过 `stryker_bucket_for` 谓词得 `(file, bucket_index)` 列表 → `stryker::estimate_mutants(root_path, &candidate_files)`（D-6）→ `> MODULE_MUTATION_ESTIMATE_LIMIT` 回退 `push_inferred_source(source)`，否则把候选按各自桶下标入 `buckets[index].files`。
  2. 新增私有 `struct ModuleOwnership { elements: Vec<ArchiElement>, owners: OwnerIndex }` + `fn load_module_ownership(root_path: &Path) -> ModuleOwnership`（D-1 形态）；`bucket_suites` 内 `let mut ownership: Option<ModuleOwnership> = None;` 惰性初始化一次。
  3. 新增私有 `fn owned_module_sources(root_path: &Path, element: &ArchiElement, owners: &OwnerIndex) -> Vec<String>`（D-4）：`path` 条目归一 → 文件型条目即候选、目录型条目递归走盘（剪枝 dot 目录 + `testexec::EXCLUDED_DIR_NAMES`）→ 逐候选 `owner_of == fqn` 过滤 → 排序去重（repo 相对 POSIX）。
  4. 新增私有 `fn stryker_bucket_for(root_path: &Path, suites: &[TestSuite], buckets: &[SuiteBucket], file: &str) -> Option<usize>`（D-5）：把 `push_inferred_source`（行 560）的判定体原样提取为谓词；`push_inferred_source` 改调它（签名 / 行为不变，`root_path.join(source).is_file()` 等判据逐条保留）。
  5. 新增代码常量 `pub const MODULE_MUTATION_ESTIMATE_LIMIT: f64 = 3000.0;`（与 `EST_MUTANTS_PER_FILE` 同区、同风格；代码常量，不进 schema，D-6）。
  6. 注释随动：`is_test_file` doc（行 133-136）、`derive_source_file` doc（行 145-148）、`bucket_suites` 测试文件分支行内注释（行 519-520）、`push_inferred_source` doc（行 557-559）改「按归属展开模块 / 回退同名源码」口径。
- **不变量**：`is_test_file` / `derive_source_file` / `is_interface_file` / `is_stryker_instrumentable` 的判据逐字不变；源文件分支与 rust 桶分支逐字不变；`SuiteBucket` 结构不变；`execute` / `run_suite` / `execute_suite` 流程不变；模块展开零 spawn、零写盘（只读模型 + 读盘）。
- **依赖**：`archi::dto::{graph_view, ArchiElement}`、`archi::scan::owner::{Owner, OwnerIndex}`（C3）；`super::stryker::estimate_mutants`（C2）；`crate::testexec::EXCLUDED_DIR_NAMES`。
- **技术**：Rust 私有函数 + 惰性上下文；纯读盘。

### C2 · 突变体估算口径单点复用（`packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker.rs`）

- **职责**：把 `run_suite` 内联的「文件总行数 × `MUTANTS_PER_LINE`」估算抽成 crate 内函数，供模块展开阈值复用（AC-4「复用 Stryker 现有估算口径」）。
- **具体改动**：`run_suite` 行 129-136 的行数求和 + 密度乘积提取为 `pub(crate) fn estimate_mutants(project_root: &Path, files: &[String]) -> f64`（读不到的文件不计行，口径逐字不变）；`run_suite` 改调 `estimate_mutants(segment.project_root, segment.files)`；`MUTANTS_PER_LINE`（行 29）doc 补一句「模块展开阈值复用本口径」。
- **不变量**：`estimated_mutants` 数值逐位不变（同一公式、同一读取方式）；`MUTANTS_PER_LINE = 0.6` 不变；超时估算逻辑不变。
- **依赖**：无新依赖。
- **技术**：Rust 纯函数抽取。

### C3 · 依赖接入（`packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` + `Cargo.lock`）

- **职责**：`checks-runtime` 增 `archi` 依赖（infra → core，单向无环），兑现两条新边（AC-9）。
- **具体改动**：`[dependencies]` 增 `archi = { workspace = true }`（按字母序置于 `checks` 之前；workspace 根 `Cargo.toml` 的 `[workspace.dependencies]` 已有 `archi = { path = "crates/core/archi" }`，零改动）；`packages/desktop/src-tauri/Cargo.lock` 由 cargo 机械更新（`checks-runtime` 的 `dependencies` 增一条 `"archi"`，`archi` 包条目已在 lock 内）。
- **不变量**：不引入新的第三方 crate；`archi` 不依赖 `checks-runtime`（无环）；`crates/core/archi/Cargo.toml` 零改动。
- **依赖**：workspace 既有依赖声明。
- **技术**：Cargo 清单一行 + lock 一条。

### C4 · 契约资产：模块文档随动（`.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md`）

- **职责**：把模块文档里已变陈旧的「Stryker 三过滤 / 测试文件只能反推同名源码」口径与代码常量清单对齐到本变更（D-10，**已落盘**）。
- **具体改动**：「坑」段 Stryker 三过滤句改为「测试文件按架构归属展开到所属模块的源文件；根兜底 / 无主 / 超阈回退同目录同名源码反推；删除面不入」；「不变量」段新增「模块级突变面只扩测试文件变更（Stryker 桶）」一条，并把「模块展开的估算阈值」补进「都是代码常量」句。
- **不变量**：协议文件 `lib.i.rs` 零改动（接口面留白）；文档其余段逐字不动（含契约面段的存量表述——不属本变更）。
- **依赖**：无。
- **技术**：Markdown 文案随动。

### C5 · 版本与收口（`packages/desktop/package.json`）

- **职责**：AC-9 版本纪律——`version` `0.8.27` → `0.8.28`（patch +1）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行不随动。
- **依赖**：AGENT.md 版本纪律。
- **技术**：JSON 一行改动；收口 `git diff --stat` 对账（`src/types/generated/` 零 diff）。

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**；路径均为 repo 相对。`### 模块 <FQN>` 的 `入口` / `覆盖` 取 `archi_detail` 读数、`修改意图` 取单值四态；**子表不含「测试单元」列**。**契约资产**同批改动已落盘（行内注明「**已落盘**」）：模块文档归本相位，协议 / 模型声明零改动。**测试文件**不入本清单（既有期望随基改与新用例归 test-design / test-gen 相位）。`### 禁止修改文件` 不进清单。**分组按模型归属登记**：`Cargo.lock` 的机械更新落在 `Backend` 包根覆盖内（`archi_resolve` 读数），挂 `### 模块 Backend` 而非 `### 无归属`（见对齐说明）。

### 模块 `Backend.Infra.ChecksRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/checks/`（单条）
- **修改意图**：`修改行为`（Stryker 桶测试文件变更按架构归属展开到模块源文件；根兜底 / 无主 / 阈值回退现状；公开面 / 端口 / 协议零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：改动全在私有 `bucket_suites` 分支与新增私有辅助；`MutationRunner::run` / `MutationTestOutcome` / `ProcessMutation` 与 `lib.i.rs` 零变化；`lib.i.rs` 与协议头块零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs` | C1：`bucket_suites`（行 468）Stryker 测试文件分支（行 519-528）改为模块展开（同名源码归属优先 D-2 → 根兜底 D-3 → `owned_module_sources` D-4 → `stryker_bucket_for` 过滤链 D-5 → `estimate_mutants` 阈值 D-6 → 入桶 / 回退 `push_inferred_source`）；新增私有 `ModuleOwnership` / `load_module_ownership`（D-1，惰性一次）/ `owned_module_sources` / `stryker_bucket_for`（`push_inferred_source` 行 560 委托同一谓词）；新增 `pub const MODULE_MUTATION_ESTIMATE_LIMIT: f64 = 3000.0`；`is_test_file`（行 133-136）/ `derive_source_file`（行 145-148）/ 分支注释（行 519-520）/ `push_inferred_source`（行 557-559）注释随动 | AC-1 ~ AC-7 |
| `packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker.rs` | C2：抽出 `pub(crate) fn estimate_mutants(project_root: &Path, files: &[String]) -> f64`（`run_suite` 行 129-136 的求和 × `MUTANTS_PER_LINE` 原样搬入），`run_suite` 改调该函数；`MUTANTS_PER_LINE`（行 29）doc 补「模块展开阈值复用本口径」 | AC-4（同一估算口径） |
| `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs` | C1：`EXCLUDED_DIR_NAMES`（行 712）提为 `pub(crate)`（零行为变化），供模块源文件枚举的走盘剪枝复用（dot 目录同剪，D-4） | AC-6（走盘剪枝同源） |
| `packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` | C3：`[dependencies]` 增 `archi = { workspace = true }`（置于 `checks` 前，infra → core 无环） | AC-9 |

**契约资产**

| 类型 | 路径 | 状态 | 修改 |
|---|---|---|---|
| 模块文档 | `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md` | 随动（**已落盘**，落点归 `### 无归属`） | C4 / D-10：「坑」段 Stryker 三过滤句改模块展开口径；「不变量」段新增模块级展开一条 + 「都是代码常量」句补估算阈值 |
| 协议文件 | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` | 零改动 | 接口面留白（AC-8） |
| 模型声明 | `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml` | 已在案（proposal 相位落两条 `[[relation]]`），本相位零改动 | `apis` / `types` 留空（D-9 / Q-1） |

**既有测试期望随基改（不入本清单，归测试相位）**：`mod_test.rs` 现有无模型 fixture 用例（`归桶反推_测试文件映射源码与i文件过滤` / `归桶_wpsweb同形_沙箱根共同祖先与反推源码` / `全桶滤空_emptydiff零spawn假绿防线`）继续成立（模型缺席 ⇒ 全部无主 ⇒ 现状）；模块展开（同名源码归属优先 / 无同名源码走自身归属 / 根兜底 / 阈值 / 源文件不展开 / 子元素不并入 / 过滤链 / rust 不受影响）新用例由测试相位承接。

### 模块 `Backend.Core.Archi.Dto`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/dto.rs`、`./packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`
- **修改意图**：`内部实现`（**本组零文件改动**：`graph_view` / `ArchiGraph` / `ArchiElement` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费，签名与形状零变化；新入边已在案）
- **接口面**：**接口面留白 / 无可用契约**（原因：零代码改动；`dto.i.rs` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

<!-- 本模块零修改文件：被依赖方，零代码改动（新入边 ChecksRuntime → Dto 已在案）。 -->

**契约资产**

| 类型 | 路径 | 状态 | 修改 |
|---|---|---|---|
| 协议文件 | `packages/desktop/src-tauri/crates/core/archi/src/dto.i.rs` | 零改动 | 既有公开面零变化 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi/Dto.md` | 零改动 | 不描述突变归桶 |
| 模型声明 | `.dev-team/architecture/models/Backend/Core/Archi/Dto.toml` | 零改动 | 新入边由 `ChecksRuntime.toml` 声明（出边归属 from 元素） |

### 模块 `Backend.Core.Archi.Scan`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/scan/`（单条）
- **修改意图**：`内部实现`（**本组零文件改动**：`OwnerIndex` / `Owner` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费，签名与形状零变化；新入边已在案）
- **接口面**：**接口面留白 / 无可用契约**（原因：零代码改动；`scan/mod.i.rs` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

<!-- 本模块零修改文件：被依赖方，零代码改动（新入边 ChecksRuntime → Scan 已在案）。 -->

**契约资产**

| 类型 | 路径 | 状态 | 修改 |
|---|---|---|---|
| 协议文件 | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.i.rs` | 零改动 | 既有公开面零变化（`Owner` / `OwnerIndex` 已在 `types` 清单） |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi/Scan.md` | 零改动 | 不描述突变归桶 |
| 模型声明 | `.dev-team/architecture/models/Backend/Core/Archi/Scan.toml` | 零改动 | 新入边由 `ChecksRuntime.toml` 声明 |

### 模块 `Backend`

> 模型归属重分组（非 proposal `### 涉及模块` 成员）：`packages/desktop/src-tauri/Cargo.lock` 随 `archi` 依赖接入由 cargo 机械更新，`archi_resolve` 读数归属 `Backend`（via `packages/desktop/src-tauri`）——覆盖内文件 MUST NOT 进 `### 无归属`，故按模型归属挂入本组。

- **入口**：`packages/desktop/src-tauri/src/main.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/`（单条）
- **修改意图**：`内部实现`（仅 `Cargo.lock` 机械更新，包根公开面 / 代码 / 协议零变化；`api = "none"`）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Backend` 包根 `api = "none"` 无协议文件；`Cargo.lock` 为 cargo 机械更新，零导出面变化）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/Cargo.lock` | C3：随 `archi` 依赖接入由 cargo 机械更新——`checks-runtime` 的 `dependencies` 增一条 `"archi"`（只允许这一条；`archi` 包条目已在 lock 内，不引新第三方 crate） | AC-9 |

**契约资产**

| 类型 | 路径 | 状态 | 修改 |
|---|---|---|---|
| 协议文件 | —（`api = "none"`，无协议文件） | 零改动 | 无协议面 |
| 模块文档 | `.dev-team/architecture/models/Backend.md` | 零改动 | 不描述突变归桶 |
| 模型声明 | `.dev-team/architecture/models/Backend.toml` | 零改动 | 本变更两条新边由 `ChecksRuntime.toml` 声明 |

### 无归属

不属于任何模块分组的文件：

| 路径 | 原因 | 具体修改 / 零动作 |
|---|---|---|
| `packages/desktop/package.json` | 无元素覆盖（`archi_resolve`：`element = null`，`Desktop` 只覆盖 `packages/desktop/src/`） | 实现相位 `version` patch +1：`0.8.27` → `0.8.28`；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动（AC-9） |
| `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md` | 契约资产（模块文档），不在任何元素 `path` 覆盖范围内（`archi_resolve`：`element = null`） | 随动（**已落盘**，D-10）：坑段 Stryker 三过滤句 + 不变量段（模块级展开规则 / 3000 阈值代码常量） |
| `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml` | 契约资产（模型声明），不在任何元素 `path` 覆盖范围内 | **已在案**（proposal 相位落两条 `[[relation]]`：`→ Backend.Core.Archi.Dto` / `→ Backend.Core.Archi.Scan`）；本相位零改动（`apis` / `types` 留空，D-9） |
| `openspec/specs/desktop-mutation-testing/spec.md` | `openspec/**` 在模型 exclude 清单（`archi_resolve`：`excluded = openspec/**`） | **零改动**：基线仍为旧口径，由 change 目录 delta 覆盖；全量合并进基线归归档 `spec_sync_prompt`（幂等），实现相位 MUST NOT 手抄 delta 正文 |
| `openspec/changes/mutation-scope-by-module/**` | `openspec/**` exclude | change 自己的文稿：`proposal.md` / `explore.md` / `specs/**` 已定稿（只读）；本相位产出 `design.md` / `tasks.md`；实现相位零改动 |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（均**零改动**；确需改动须回 proposal 裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Core.Checks` | `./packages/desktop/src-tauri/crates/core/checks/` | 该目录下全部 61 个文件：`Cargo.toml`、`src/{lib.rs, lib.i.rs, aggregate.rs, aggregate_test.rs, diagnose.rs, diagnose_test.rs, globmatch.rs, globmatch_test.rs, model.rs, model_test.rs, reuse.rs, reuse_test.rs}`、`src/parser/{mod.rs, coverage.rs, coverage_test.rs, js.rs, js_test.rs, junit.rs, junit_test.rs, rust.rs, rust_test.rs, text.rs, text_test.rs}`、`tests/{corpus_golden_test.rs, golden-mutation-seg/**, golden/**, fixtures/**}` —— `is_file_excluded`（`aggregate.rs`）的 excludes 全桶口径单点是复用对象，零改动 |
| `Backend.Core.Orchestration.Steps` | `./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`、`.../steps_test.rs` | 2 文件 —— 突变步把 `change_edit_set` / `change_edit_patch` 注入 `MutationRunner::run` 的调用面不变（端口签名不变） |
| `Backend.Core.Orchestration.Port` | `./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`、`.../port_test.rs` | 2 文件 —— `MutationRunner` / `MutationTestOutcome` 端口契约零改动 |
| `Backend.Infra.VcsRuntime` | `./packages/desktop/src-tauri/crates/infra/vcs/` | 该目录下全部 8 个文件：`Cargo.toml`、`src/{lib.rs, lib.i.rs, lib_test.rs, git.rs, git_test.rs, bootstrap.rs, bootstrap_test.rs}` —— `change_edit_set` / `change_edit_patch` 取数入口不变（rust 桶仍消费补丁） |
| `Backend.Core.Archi.Api` | `./packages/desktop/src-tauri/crates/core/archi/src/api/` | 该目录下全部 15 个文件：`check.rs`、`check_test.rs`、`extract/{mod.rs, mod_test.rs, rust.rs, rust_test.rs, ts.rs, ts_test.rs}`、`format.rs`、`mod.i.rs`、`mod.rs`、`mod_test.rs`、`naming.rs`、`paths.rs`、`paths_test.rs` |
| `Backend.Core.Archi.Drift` | `./packages/desktop/src-tauri/crates/core/archi/src/drift/` | 该目录下全部 9 个文件：`config.rs`、`config_test.rs`、`fact.rs`、`fact_test.rs`、`mod.i.rs`、`mod.rs`、`mod_test.rs`、`report.rs`、`report_test.rs` |
| `Backend.Core.Archi.Resolve` | `./packages/desktop/src-tauri/crates/core/archi/src/resolve.rs`、`.../resolve_test.rs` | 2 文件 |
| `Backend.Core.Archi.Tree` | `./packages/desktop/src-tauri/crates/core/archi/src/tree.rs`、`.../tree_test.rs` | 2 文件 |
| 其余 archi 子面（proposal「等」的展开） | `Backend.Core.Archi` 包根 `./packages/desktop/src-tauri/crates/core/archi/`（扣掉 Dto / Scan 与上列子面） | `Cargo.toml`、`src/{lib.rs, lib.i.rs, lib_test.rs}`、`tests/**`（154 文件：`README.md`、`golden_test.rs`、`perf.rs`、`vocabulary_test.rs`、`corpus/**`）；`Backend.Core.Archi.Diff`（`diff.rs` / `diff_test.rs`）、`.Edit`（`edit/` 9 文件）、`.Graph`（`graph.rs` / `graph_test.rs`）、`.Model`（`model.rs` / `model_test.rs`）、`.Parse`（`parse/` 5 文件）、`.Relation`（`relation.rs` / `relation_test.rs`）、`.Search`（`search.rs` / `search_test.rs`）、`.Suggest`（`suggest.rs` / `suggest_test.rs`）、`.Trace`（`trace.rs` / `trace_test.rs`）—— 模型读取面只消费既有公开面（`graph_view` / `OwnerIndex` / `Owner`），零改动 |

<!-- 公共函数 / API：本变更零新增 / 零修改的模块级导出（改动全在私有函数与内部实现：`bucket_suites` 的 Stryker 测试文件分支、新增私有 `ModuleOwnership` / `load_module_ownership` / `owned_module_sources` / `stryker_bucket_for`、`stryker::estimate_mutants` 为 pub(crate) crate 内面、`MODULE_MUTATION_ESTIMATE_LIMIT` 为代码常量），子表整段省略；接口面留白 / 无可用契约（见上文 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。 -->
<!-- 类型定义：本变更零新增 / 零修改公共类型（`ModuleOwnership` 为私有结构；`ArchiGraph` / `ArchiElement` / `Owner` / `OwnerIndex` / `SuiteBucket` 既有形状逐字不变），子表整段省略。 -->
<!-- 配置：本变更零配置键 / 零默认值变化（阈值 3000 是代码常量；`config.schema.json` 与 `.dev-team/config.json` 逐字不动），子表整段省略。 -->
<!-- 契约资产：模块文档随动已落盘（见模块组与 `### 无归属`）；协议文件 / 模型声明零改动（见 `### 契约资产与接口面处置`）。 -->

## 数据模型 (Data Model)

**零持久化结构改动**（无库表、无 wire / 文件格式变化、无 config schema 变化）。本变更的「数据面」是归桶时刻的进程内集合与一条新代码常量：

| 载体 | 形态 | 本次语义 | 落点 |
|---|---|---|---|
| `SuiteBucket.files` | `Vec<String>`（项目根相对 POSIX，排序去重） | Stryker 桶：变更源文件 ∪ 测试文件变更展开的模块源文件（经同一过滤链、按各自 `best_bucket_index` 入桶）；rust 桶语义不变（文件照入，`--in-diff` 切片自滤） | C1 · `bucket_suites` |
| `ModuleOwnership`（私有，进程内） | `{ elements: Vec<ArchiElement>, owners: OwnerIndex }` | `graph_view(root)` 的元素清单 + `OwnerIndex::build`；模型不可读 / 诊断非空 ⇒ 空表 ⇒ 全部无主；`bucket_suites` 一次调用内惰性建一次 | C1 |
| `MODULE_MUTATION_ESTIMATE_LIMIT` | `f64 = 3000.0`（代码常量） | 模块展开阈值：`est = Σ(候选文件行数) × MUTANTS_PER_LINE(0.6) > 3000` → 不展开；MUST NOT 进 `suite.mutation` / config schema | C1 |
| `MUTANTS_PER_LINE` | `f64 = 0.6`（`stryker.rs` 既有私有常量） | 口径不变；经 `stryker::estimate_mutants` 单点复用（超时估算与模块阈值同一函数） | C2 |
| Stryker 临时 config `mutate` | JSON 数组（`relative_to_cwd` 转换） | 零格式变化（清单仍来自 `bucket.files`） | — |

**状态 / 枚举 / 配置**：零取值全集变化、零默认值变化（`MutationTool` / `MutationSkipReason` / `TestFramework` 词表不动；`.dev-team/config.json` 与 `config.schema.json` 零 diff）。

## 依赖 (Dependencies)

### 运行时依赖

- **新增 1 条 crate 依赖**：`archi = { workspace = true }`（`packages/desktop/src-tauri/Cargo.toml` `[workspace.dependencies]` 已有 `archi = { path = "crates/core/archi" }`）——提供 `archi::dto::graph_view`（模型图投影取元素清单）与 `archi::scan::owner::{Owner, OwnerIndex}`（最长前缀归属把源文件归到模块 FQN）。方向 infra → core，无环（`archi` 只依赖 foundation 与外部 crate）。
- 零新外部 crate、零新 npm 包、零新 IO 通道（模块展开只读模型与读盘，零 spawn、零写盘）。

### 构建 / 测试依赖

零新增。既有命令（仅作落点，执行归测试相位 / 桌面端门禁）：

- `cargo nextest run --workspace --manifest-path packages/desktop/src-tauri/Cargo.toml` —— C1 / C2 的既有用例与新增用例（新增用例归测试相位）
- `cargo fmt --all --manifest-path packages/desktop/src-tauri/Cargo.toml -- --check` 与 `cargo clippy --workspace --all-targets --manifest-path packages/desktop/src-tauri/Cargo.toml`
- `pnpm run -C ./packages/desktop check` —— 静态分析 + `bindings:export`（对拍 `src/types/generated/` 零 diff）

## 待决问题 (Open Questions)

- **Q-1 · 两条新边 `apis` / `types` 留空（D-9，留待后续）**：`ChecksRuntime → Backend.Core.Archi.Dto` 的 `graph_view` 不在 Dto 协议声明集（`dto.i.rs` 的 `Ops` 为空，只有类型面）⇒ 现在声明会新增 `apiRelationMismatch`；`ChecksRuntime → Backend.Core.Archi.Scan` 的 `OwnerIndex` 在实现里是值使用（`OwnerIndex::build(…)`）、`Owner` 在模式位——名字种类须落盘后 `archi_trace(edge)` 实测。处置建议：实现落盘后 `archi_check` 复核（两条 `unfulfilledDeclaration` 应消失、无新增 warn）；要补名字清单须先给 Dto 子协议补 `graph_view` 的 op 声明（另一件事）。本 change 不改，MUST NOT 静默纳入。
- **Q-2 · rust 纯测试文件变更仍 0 突变体假绿（proposal 风险，未变）**：cargo-mutants `--in-diff` 只认补丁触及行，测试代码零突变体；本变更只做 TS 侧（AC-7），rust 侧不处理。
- **Q-3 · 根兜底面的测试变更不扩展**：`src/lib` / `src/hooks`（`Desktop`）等测试文件 → 不扩展 → 现状（`ipc.test.ts` → 同名 `ipc.ts`；`ipc-contract.test.ts` 无同名 → `EmptyDiff`）；给 `src/lib` / `src/hooks` 建元素（模型治理）是另一件事。
- **Q-4 · 大模块墙钟成本与阈值观察**：`Desktop.Views.Architecture`（32 文件 / 2448 est）首次全量 ~30–50 min、`Desktop.Views.Changes.Flow`（17 / 1285）~15–25 min；incremental 只对「连续同模块」有效；阈值 3000 为观察期代码常量，若需用户可配另立 schema 变更。
- **Q-5 · 剩余归属错配 3 对**：`app` / `app-sidebar` / `notification-bell` 的测试同名源码属 `Desktop.Shell`（5 文件，规模小）——测试变更会扩展 `Desktop.Shell` 模块（可接受，观察）。
- **Q-6 · 复用门粒度未改**：仍扫 `suite_root`（整个 suite 递归 mtime）——A 模块改动会顺带作废 B 模块的复用（explore 提出未决，本变更不改）。
- **Q-7 · 同名源码在盘但无主、测试文件自身有主（或反之）的边角形态**：按 D-2 固定序（源码在盘且有主取源码归属，否则测试文件自身归属）处理；源码归属根兜底时不扩展（现状），不另设第三优先级。

<!-- 路由 / API 设计：本变更零端点 / 零 IPC 命令 / 零出线形状变化（`MutationRunner::run` 签名、`MutationTestOutcome`、`lib.i.rs` 契约声明零变化），整段省略。 -->
