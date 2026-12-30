# 任务: mutation-scope-by-module

> 依据 `design.md`（对齐说明 / D-1…D-11 / C1–C5 / Q-1…Q-7）与 `proposal.md` 的验收标准（AC-1…AC-9）。**次序即依赖**：依赖接入（C3）→ 估算口径复用（C2）→ 归桶模块展开（C1）→ 契约资产核对（C4，文档已落盘）→ 版本与收口（C5）。
> **本变更零协议改动**（接口面留白 / 无可用契约，AC-8）：不写 `.i.*`、不改既有协议文件、不调 `archi_contract`；**拓扑零改动**：两条新边 proposal 相位已在案，不调 `archi_element` / `archi_relation`。`src/types/generated/` 零 diff。既有测试期望随基改与用例编写由测试相位承接；本清单只含生产改动与收口自证，不写测试编写任务。

## 0 · 前置核对（零落笔）

- [x] `archi_detail` 读齐 3 个涉及模块（`Backend.Infra.ChecksRuntime` / `Backend.Core.Archi.Dto` / `Backend.Core.Archi.Scan`）、模型归属补充分组 `Backend`（`Cargo.lock` 落点，`design.md` `### 模块 Backend`：入口 `packages/desktop/src-tauri/src/main.rs` / 覆盖 `./packages/desktop/src-tauri/`）与 5 组禁止修改模块的 `entry` / `path` 覆盖读数（`design.md` 对齐说明与 `### 禁止修改文件` 逐项对拍）；记录 `archi_check` 起点读数（`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；存量 `undeclaredDependency` 28 / `protocolUnlinked` 23 / `suppressed`；`unfulfilledDeclaration` 2 = 本变更两条新边；`artifacts.unformatted` 空 / `orphaned` 4）
- [x] 记录版本基线：`packages/desktop/package.json` `version` = `0.8.27`（patch +1 → `0.8.28`）；`packages/desktop/src-tauri/tauri.conf.json` 仍 `"version": "../package.json"`；`packages/desktop/src-tauri/Cargo.toml` 与 `packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` 的 crate 版本行 `0.1.0`（不随动）
- [x] 记录起点：`git status --porcelain` 只有 `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml`（proposal 相位两条新边）与 `openspec/changes/mutation-scope-by-module/`；确认模块文档 `ChecksRuntime.md` 随动已落盘（D-10）

## 1 · 依赖接入（C3 · AC-9）

- [x] `packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` `[dependencies]` 增 `archi = { workspace = true }`（按字母序置于 `checks` 之前；workspace 根 `Cargo.toml` 的 `[workspace.dependencies]` 已有 `archi = { path = "crates/core/archi" }`，零改动）
- [x] 确认无环：`archi`（`crates/core/archi`）不依赖 `checks-runtime`（infra → core 单向）；`cargo check --workspace --manifest-path packages/desktop/src-tauri/Cargo.toml` 通过
- [x] `packages/desktop/src-tauri/Cargo.lock` 随 cargo 机械更新：`checks-runtime` 的 `dependencies` 增一条 `"archi"`（只允许这一条；`archi` 包条目已在 lock 内，不引新第三方 crate；归属 `Backend` 包根覆盖，见 `design.md` `### 模块 Backend`）

## 2 · 估算口径复用（C2 · AC-4）

- [x] `packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker.rs`：把 `run_suite`（行 129-136）内联的行数求和 × `MUTANTS_PER_LINE` 提取为 `pub(crate) fn estimate_mutants(project_root: &Path, files: &[String]) -> f64`（`filter_map(read_to_string ok) → lines().count() → sum` 逐字搬入，读不到的文件不计行）；`run_suite` 改调 `estimate_mutants(segment.project_root, segment.files)`，局部变量名与用法不变
- [x] `MUTANTS_PER_LINE`（行 29）doc 补一句「模块展开阈值复用本口径」；`MUTANTS_PER_LINE = 0.6` 与超时估算逻辑逐字不变
- [x] 自检：`estimate_mutants` 对同一文件清单的返回值与改前 `total_lines as f64 * MUTANTS_PER_LINE` 逐位相等（同公式同读取方式）

## 3 · 归桶模块展开（C1 · AC-1 ~ AC-7）

- [x] `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs`：`EXCLUDED_DIR_NAMES`（行 712）提为 `pub(crate) const`（零行为变化）
- [x] `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs`：新增 `pub const MODULE_MUTATION_ESTIMATE_LIMIT: f64 = 3000.0;`（与 `EST_MUTANTS_PER_FILE` 同区；doc 写明「模块候选源文件估突变体数 > 本值 → 不展开；代码常量，MUST NOT 进 `suite.mutation` / config schema」，D-6）
- [x] 新增私有 `struct ModuleOwnership { elements: Vec<ArchiElement>, owners: OwnerIndex }` 与 `fn load_module_ownership(root_path: &Path) -> ModuleOwnership`（D-1：`archi::dto::graph_view(root_path).ok().filter(|g| g.diagnostics.is_empty()).map(|g| g.elements).unwrap_or_default()` + `archi::scan::owner::OwnerIndex::build(&elements)`）；`use` 面补 `archi::dto::ArchiElement` 与 `archi::scan::owner::{Owner, OwnerIndex}`
- [x] 新增私有 `fn owned_module_sources(root_path: &Path, element: &ArchiElement, owners: &OwnerIndex) -> Vec<String>`（D-4）：元素 `path` 条目归一（剥前导 `./`、去尾 `/`、`\`→`/`）→ 文件型条目即候选、目录型条目递归走盘（剪枝 dot 目录 + `crate::testexec::EXCLUDED_DIR_NAMES`，只收普通文件）→ 逐候选 `owners.owner_of(candidate)` 为 `Owner::Element { fqn }` 且 `fqn == element.fqn` 才保留 → 排序去重（repo 相对 POSIX）
- [x] 把 `push_inferred_source`（行 560）的判定体提取为私有 `fn stryker_bucket_for(root_path: &Path, suites: &[TestSuite], buckets: &[SuiteBucket], file: &str) -> Option<usize>`（D-5：excludes 全桶消费 → `root_path.join(file).is_file()` → `best_bucket_index` → 桶必须是 Stryker → `is_interface_file` → `is_stryker_instrumentable` → `is_test_file` 剔除）；`push_inferred_source` 改调该谓词并 `buckets[index].files.push(source.to_owned())`（签名与行为逐字不变）
- [x] `bucket_suites`（行 468）测试文件分支（行 519-528）改为（D-2 / D-3 / D-6 / D-8）：
  - [x] 保留 `if root_path.join(&normalized).is_file()` 守卫（删除面不驱动任何源码突变）
  - [x] `let source = derive_source_file(&normalized);`；惰性构建 `ModuleOwnership`（`Option<ModuleOwnership>` 首次用到时建一次，全循环复用，D-1）
  - [x] `fqn = source（在盘）.and_then(owner_of).or_else(|| owner_of(&normalized))`；`fqn` 缺失或 `!fqn.contains('.')`（根兜底，D-3）→ `push_inferred_source(source)`（现状路径）
  - [x] 否则在 `ownership.elements` 查该 FQN 的元素 → `owned_module_sources` → 逐候选过 `stryker_bucket_for` 得 `(file, bucket_index)` 列表 → `stryker::estimate_mutants(root_path, &候选文件名列表)` → `> MODULE_MUTATION_ESTIMATE_LIMIT` 回退 `push_inferred_source(source)`，否则把候选按各自桶下标 push 进 `buckets[index].files`（D-7：只入 Stryker 桶）
  - [x] 测试文件自身继续 `continue`（永不入 mutate 面）
- [x] 注释随动（术语 / 文案影响面，design.md 对齐说明已登记）：`is_test_file` doc（行 133-136）、`derive_source_file` doc（行 145-148）、`bucket_suites` 测试文件分支行内注释（行 519-520）、`push_inferred_source` doc（行 557-559）改「按架构归属展开模块 / 根兜底与超阈回退同名源码」口径
- [x] 自检（逐条对照 AC）：同名源码归属优先且不落 `Desktop` 根兜底（AC-1）；无同名源码 / `__tests__/` 走自身归属（AC-2）；根兜底（无点 FQN）/ 无主（模型不可读 / 诊断非空 / 无模型）/ 超阈回退同名源码反推，无同名源码则全桶滤空走 `EmptyDiff`（AC-3 / AC-4）；源文件分支与 rust 桶分支逐字不动（AC-5 / AC-7）；模块文件经同一过滤链、按各自 `best_bucket_index` 入桶、`owner_of == fqn` 排除子元素（AC-6）；模块展开零 spawn、零写盘

## 4 · 契约资产核对（C4 · AC-8 / D-9 / D-10）

- [x] 模块文档 `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md` 随动已在盘（**本相位已落盘**，实现相位零改动）：坑段 Stryker 三过滤句 + 不变量段（「模块级突变面只扩测试文件变更（Stryker 桶）」一条 + 「都是代码常量」句补估算阈值）
- [x] 协议文件零改动：`crates/infra/checks/src/lib.i.rs` / `crates/core/archi/src/dto.i.rs` / `crates/core/archi/src/scan/mod.i.rs` 逐字不动（接口面留白 / 无可用契约，AC-8）；不调 `archi_contract`
- [x] 模型声明零改动：`.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml` 保持 proposal 相位形态（两条新边，`apis` / `types` 留空，D-9）；不调 `archi_element` / `archi_relation`

## 5 · 版本与收口（C5 · AC-8 / AC-9）

- [x] `packages/desktop/package.json` `version` `0.8.27` → `0.8.28`（patch +1）；`tauri.conf.json` 零改动（`"version": "../package.json"` 跟随）；`src-tauri/Cargo.toml` 与 `crates/infra/checks/Cargo.toml` 的 crate 版本行零改动
- [x] 静态自证：`cargo fmt --all --manifest-path packages/desktop/src-tauri/Cargo.toml -- --check` 与 `cargo clippy --workspace --all-targets --manifest-path packages/desktop/src-tauri/Cargo.toml` 干净；`pnpm run -C ./packages/desktop check` 干净（内含 `bindings:export`——复跑后 `src/types/generated/` 零 diff）
- [x] `archi_check` 复核：两条 `unfulfilledDeclaration`（`ChecksRuntime → Archi.Dto` / `→ Archi.Scan`）由导入兑现而消失；无新增 `undeclaredDependency` / `undeclaredApi` / `apiRelationMismatch`（新边 `apis` / `types` 留空，D-9）；存量读数只记录不处置
- [x] 收口对账：`git diff --stat` 只含清单内文件（`crates/infra/checks/src/mutation/mod.rs` / `mutation/stryker.rs` / `testexec/mod.rs` / `crates/infra/checks/Cargo.toml` / `packages/desktop/src-tauri/Cargo.lock` / `packages/desktop/package.json` + 已落盘的 `ChecksRuntime.md` 与本 change 的 `design.md` / `tasks.md`）；`src/types/generated/`、`.dev-team/**`（除已落盘的 `ChecksRuntime.md` 外：模型声明与协议文件逐字不动）、`openspec/specs/**`、五组禁止修改模块覆盖内文件逐字不动
