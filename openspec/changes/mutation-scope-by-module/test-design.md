# 测试设计: mutation-scope-by-module

> **输入**：`proposal.md`（3 个涉及模块 / 5 组禁止修改模块 / AC-1…AC-9）、`design.md`（对齐说明 / D-1…D-11 / C1–C5 / 变更清单 4 模块组 + `### 无归属` + `### 禁止修改文件` / 数据模型 / 依赖 / Q-1…Q-7）、能力 delta `specs/desktop-mutation-testing/spec.md`（MODIFIED 一条 + ADDED 一条 + `## Module Contract`）、`tasks.md`（阶段 0–5）。
> **范围**：只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**：2 处 Rust 源码行为改动（`mutation/mod.rs` 归桶测试文件分支升级为按架构归属展开模块源文件；`mutation/stryker.rs` 估算口径抽取 `pub(crate) estimate_mutants`）+ 1 处 crate 内可见性提级（`testexec/mod.rs` 的 `EXCLUDED_DIR_NAMES`）+ 1 处依赖声明（`checks/Cargo.toml` 加 `archi`）+ 1 处版本号 patch；零新文件、零新类型、零 DTO / 端口 / 协议变化、零前端改动、零配置键变化。
> **测试框架与测区（实测）**：后端 Rust workspace（`cargo nextest`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；`#![cfg_attr(test, allow(non_snake_case))]` 放行中文测试函数名（`crates/infra/checks/src/lib.rs` 第 1 行）；crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)]` 挂载（已实测：`checks/src/lib.rs` → `#[cfg(test)] mod lib_test;`；`checks/src/mutation/mod.rs` → `#[cfg(test)] mod mod_test;`；`checks/src/mutation/stryker.rs` 尾部 → `#[cfg(test)] #[path = "stryker_test.rs"] mod stryker_test;`）。入口同级测试文件在盘：`packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（11 具名类型公开面回归锚，271 行）。临时工作区用 `tempfile::TempDir`；架构模型夹具以真实 TOML 落盘（`<root>/.dev-team/architecture/models/<FQN 段链去叶段>/<叶段>.toml`，`foundation::layout::archi_models_dir` 派生）；端到端链路沿用 `mutation/mod_test.rs` 既有 `ChainWs` + `SpawnWindow`（假 node / cargo shim，`FAKE_SPAWN_*` 可编程，持 `crate::lock_test_env()`）。测试文件扩展名 `.rs`。
> **契约资产核对（`design.md` 变更清单；`archi_detail` / 实测）**：
> - 3 份协议文件**全部在盘可解析**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型）、`packages/desktop/src-tauri/crates/core/archi/src/dto.i.rs`（0 op / 36 具名类型）、`packages/desktop/src-tauri/crates/core/archi/src/scan/mod.i.rs`（0 op / 10 具名类型）；本次**零改动**（不写 `.i.*`，AC-8）。
> - 模块文档 `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md` **在盘且随动已落盘**（D-10：坑段 Stryker 三过滤句 + 不变量段新增「模块级突变面只扩测试文件变更（Stryker 桶）」与「都是代码常量」句补估算阈值；14 186 B / 149 行）；`Dto.md` / `Scan.md` 在盘、零改动。
> - 模型声明在盘：`.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml`（proposal 相位已落两条 `[[relation]]`：`→ Backend.Core.Archi.Dto` / `→ Backend.Core.Archi.Scan`，`apis` / `types` 留空，D-9；本相位零改动）、`Dto.toml` / `Scan.toml` / `Backend.toml` 零改动。
> - 契约资产**无缺失**（模块文档 / 协议文件 / 模型声明全部在盘）；无「以检查工具承接」的转交项。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**：
> - `design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**（改动全在私有函数与内部实现：`bucket_suites` 的 Stryker 测试文件分支、私有 `ModuleOwnership` / `load_module_ownership` / `owned_module_sources` / `stryker_bucket_for`、`stryker::estimate_mutants` 为 `pub(crate)`、`MODULE_MUTATION_ESTIMATE_LIMIT` 为代码常量）；三份协议文件本次**零新增 / 修改条目**（零 diff）⇒ 两侧零-vs-零，**一致性核对通过、无缺口**。
> - `design.md`「接口面留白 / 无可用契约」的语义 = **本次零接口面新增 / 修改条目**（不是协议文件不可用）：三份协议文件在盘可解析且有具名类型（过程 3「有效契约 = 协议文件可解析且有 op 或具名类型」成立）⇒ `Backend.Infra.ChecksRuntime` 的测试面取**协议文件 11 具名类型**（回归口径），**用例条件**取 `design.md`（C1 / C2 / D-1…D-8）与 delta spec 的 `#### Scenario:`（MUST NOT 用协议文件替代行为来源）。不以「无可用契约」静默降级，也不以检查工具承接。
> - 新增 `pub const MODULE_MUTATION_ESTIMATE_LIMIT` 与 `pub(crate) fn estimate_mutants` 不在协议面（与既有 `EST_MUTANTS_PER_FILE` / `MUTATION_JOBS_DIVISOR` / `MUTATION_TEST_THREADS` / `PER_MUTANT_TIMEOUT_SECS` / `SEGMENT_SPAWN_TIMEOUT_MS` 同为 `pub const` 但契约无常量位）⇒ 非协议缺口（`## 不可测试项` 10）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**：

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/infra/checks/` | **有效契约**（`lib.i.rs` 在盘可解析，0 op / 11 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议具名类型（回归口径）+ 行为条件取 design C1 / C2 / D-1…D-8 + `desktop-mutation-testing` delta 场景 + AC-1…AC-7 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（既有，回归锚）+ 既有 sidecar `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs`（新增 + 回归）+ `packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker_test.rs`（新增） |
| `Backend.Core.Archi.Dto`（module，修改意图 `内部实现`；零文件改动） | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（`resolvedEntry.path` 有值、`problem = null`）；覆盖 `dto.rs` + `dto_test.rs` | 协议 `dto.i.rs` 在盘（0 op / 36 具名类型）本批零写入；`design.md` 两表零本组行 ⇒ 公开面零变化 | **无测试变更**（三件套见 `## 不可测试项` 5） | 无落点（零文件改动；保留既有 `dto_test.rs` / `lib_test.rs`） |
| `Backend.Core.Archi.Scan`（module，修改意图 `内部实现`；零文件改动） | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（`resolvedEntry.path` 有值、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/core/archi/src/scan/` | 协议 `scan/mod.i.rs` 在盘（0 op / 10 具名类型）本批零写入；`design.md` 两表零本组行 ⇒ 公开面零变化 | **无测试变更**（三件套见 `## 不可测试项` 6） | 无落点（零文件改动；保留既有 `scan/*_test.rs`） |
| `Backend`（package，修改意图 `内部实现`；仅 `Cargo.lock` 机械更新） | `packages/desktop/src-tauri/src/main.rs`（`resolvedEntry.path` 有值）；覆盖 `./packages/desktop/src-tauri/`；`api = "none"` | 无协议面（`api = "none"`）；仅 `Cargo.lock` 机械更新，包根代码 / 公开面零变化 | **无测试变更**（`main.rs` 例外，见 `## 不可测试项` 7） | 无落点（不新建库目标） |
| `### 无归属`（`packages/desktop/package.json` / `ChecksRuntime.md` / `ChecksRuntime.toml` / `openspec/**`） | — | 无公开导出可测面（版本号 / 契约资产 / 语料）；产品测试零引用 `openspec/**` | **无测试单元**（见 `## 不可测试项` 1–4） | — |

> **测试面与落点的唯一表达**：proposal `### 涉及模块` 的 3 个模块中，仅 `Backend.Infra.ChecksRuntime` 有可测行为变更且入口已声明 ⇒ **恰一个模块级章节**，右侧首项为入口同级 `lib_test.rs`（既有，回归锚），并含本次新增 / 回归用例落点的既有 sidecar `mutation/mod_test.rs` 与 `mutation/stryker_test.rs`（`mutation/mod.rs` / `mutation/stryker.rs` / `testexec/mod.rs` 为模块内文件，登记 `## 间接覆盖`，**零文件级章节**）。`Backend.Core.Archi.Dto` / `Backend.Core.Archi.Scan` / `Backend` 三组均 `无测试变更`（不占 `## 单元测试` 章节，三件套见 `## 不可测试项` 5 / 6 / 7）。本变更**零文件级章节**（无入口未声明 / 显式无入口模块）。
> **范围越界面**：proposal `### 涉及模块` 3 组 = 1 个模块级章节 + 2 个无测试变更（被依赖方零改动）；`Backend` 组为模型归属重分组（`Cargo.lock` 落点，非 proposal 模块变更）⇒ 无测试单元；`### 禁止修改模块` 5 组零测试单元（`## 不可测试项` 8）；`## 间接覆盖` 覆盖本次修改的全部 3 个模块内源码文件 + `Cargo.toml`。
> **迭代类型词汇**：`新增`（本变更引入的断言面）/ `修改`（既有断言换面）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**：`正向` / `边界` / `异常` / `回归`。
> **边界 / 异常系统化映射**：各 `#### 用例` 对参数类型逐类布边界——`str`（`""` / 超长 >1000 字符 / emoji·空格·反斜杠·前导斜杠 / `None`）、`bool`（true / false）、`list`（`[]` / 单元素 / 多元素 / 超大 / `None`）、`dict`（缺失必填字段 / 字段类型错）、`Optional[T]`（`None`）、`int`（`0` / 大值 `u64::MAX`）、`f64`（`0.0` / `100.0` / 阈值边界 `3000.0` 与 `3000.6`）。**协议类型形态边界**：`Option<bool>`（`FileTestReport.changed`）三态 `Some(true)` / `Some(false)` / `None`；`bool`（`PlanCoverageView.pass` / `PlanMutationView.pass`）两态；`Option<T>` 全部补 `None`（JSON `null`）态；`Vec<T>`（`PlanTestReport.files` / `ChangeTestReport.plans`）空 / 单 / 多三态；协议**无 enum 类型**（Enum N+1 不适用）；协议 `trait Ops` 为空（0 op，无 `Result` 返回签名）。**并列多非法条件**的用例逐条独立成例。**负向路径零副作用**：`EmptyDiff` skip 行断言零 spawn、零写盘、`summary.json` 字节零回写。
> **写操作面**：本变更零写盘（模块展开为只读模型 + 读盘，零 spawn、零写盘）⇒ 幂等性面无独立用例；`EmptyDiff` skip 与 `bucket_suites` 纯函数行承担零副作用反向锚。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **测试文件变更展开所属模块（js）**：编辑集含 `combobox.test.tsx`（同目录 `combobox.tsx` 在盘、归属 `Desktop.Components.Standard.Combobox`）→ 归属取**同名源码的 FQN**（不落 `Desktop` 根兜底）→ 该模块拥有的全部源文件经同一过滤链入 Stryker 桶 mutate 面；测试文件自身不入面 | `Backend.Infra.ChecksRuntime`（模块级：`packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs` 的 `bucket_suites()` combobox 形态行 / 源码在盘但无主回退行 + `ProcessMutation::run()` 端到端行） |
| AC-2 | **无同名源码走自身归属**：测试文件无同名源码（如 `use-agent-session.throttle.test.tsx`、`__tests__/` 形态）→ 取测试文件自身归属 FQN；非根兜底且未触阈 → 展开该模块源文件 | `Backend.Infra.ChecksRuntime`（模块级：`mutation/mod_test.rs` 的 `bucket_suites()` 无同名源码行 / `__tests__/` 形态行 / `.spec.` 形态行） |
| AC-3 | **根兜底 / 无主不扩展**：FQN 为顶层元素（无点：`Desktop` / `Backend`）或归属失败（模型不可读 / 无模型 / `graph_view` 诊断非空 ⇒ 元素空）→ 保持现状：js 仍走同名源码反推（在盘且过同一过滤才入）；无同名源码则不驱动突变（全桶滤空走 `EmptyDiff` skip） | `Backend.Infra.ChecksRuntime`（模块级：`mutation/mod_test.rs` 的 `bucket_suites()` 根兜底行 / 无模型行 / 诊断非空行 + `ProcessMutation::run()` `EmptyDiff` skip 行） |
| AC-4 | **阈值安全网**：`est = Σ(owner_of == fqn 的源文件行数) × MUTANTS_PER_LINE(0.6)`；`est > 3000` → 不扩展（保持现状：仅同名源码入面）；本仓当前无模块触阈；阈值是代码常量，MUST NOT 进 `suite.mutation` / config schema | `Backend.Infra.ChecksRuntime`（模块级：`mutation/stryker_test.rs` 的 `estimate_mutants()` 各行 + `mutation/mod_test.rs` 的 `bucket_suites()` 阈值超限 / 恰不超 / 超限无同名源码 / 候选集口径行 + `MODULE_MUTATION_ESTIMATE_LIMIT` 常量锚定行） |
| AC-5 | **源文件变更不扩展**：源文件变更只入变更文件本身（现状） | `Backend.Infra.ChecksRuntime`（模块级：`mutation/mod_test.rs` 的 `bucket_suites()` 源文件变更不扩展行 / 源文件变更不受模型状态影响行） |
| AC-6 | **子元素不并入 / 过滤链不变**：模块展开只取 `owner_of == fqn` 的源文件（最长前缀归属天然排除子元素 `path` 内文件）；模块文件经 excludes 全桶消费 / 可插桩 allowlist / `.i.*` / 测试文件剔除同一过滤链，按各自 `best_bucket_index` 入桶 | `Backend.Infra.ChecksRuntime`（模块级：`mutation/mod_test.rs` 的 `owned_module_sources()` 过滤与走盘剪枝行 + `bucket_suites()` 过滤链五行 + 跨桶入桶行 + `stryker_bucket_for()` 各行） |
| AC-7 | **rust 桶零变化**：`--in-diff` 行级切片、`change_edit_patch` 消费、`segments.rs` 切片逻辑原样；rust 测试文件变更仍为 0 突变体（已知缺口未变） | `Backend.Infra.ChecksRuntime`（模块级：`mutation/mod_test.rs` 的 `bucket_suites()` rust 桶行 / node-test 桶行 + `ProcessMutation::run()` rust 桶端到端回归行） |
| AC-8 | **端口与协议面零变化**：`MutationRunner::run` 签名、`MutationTestOutcome`、`lib.i.rs` 契约声明零变化；本相位不写协议文件 `.i.*` | `Backend.Infra.ChecksRuntime`（模块级：`packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs` 的 11 具名类型回归 / 边界 / 异常行 + `mutation/mod_test.rs` 的 `ProcessMutation::run()` 空编辑集行）；协议文件零 diff 与不写 `.i.*` 为静态读数（`## 不可测试项` 9） |
| AC-9 | **架构与版本纪律**：模型新增两条边（`ChecksRuntime → Archi.Dto` / `→ Archi.Scan`），实现落盘后 `archi_check` 无新增 `undeclaredDependency`（新边由代码导入兑现）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动 | —（版本号 / `Cargo.toml` / `Cargo.lock` / 模型与 `archi_check` 读数，见 `## 不可测试项` 1 / 3 / 7 / 9） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `Backend.Infra.ChecksRuntime` 章的 `bucket_suites()` combobox 形态行 / 源码在盘但无主回退行 / `ProcessMutation::run()` 端到端行。
> - **AC-2** → 同章 `bucket_suites()` 无同名源码行 / `__tests__/` 形态行 / `.spec.` 形态行。
> - **AC-3** → 同章 `bucket_suites()` 根兜底两行 / 无模型行 / 诊断非空行 + `load_module_ownership()` 异常行 + `ProcessMutation::run()` `EmptyDiff` skip 行。
> - **AC-4** → 同章 `estimate_mutants()` 各行 + `MUTANTS_PER_LINE` 行 + `MODULE_MUTATION_ESTIMATE_LIMIT` 行 + `bucket_suites()` 阈值超限 / 恰不超 / 超限无同名源码 / 候选集口径行。
> - **AC-5** → 同章 `bucket_suites()` 源文件变更不扩展行 / 源文件变更不受模型状态影响行。
> - **AC-6** → 同章 `owned_module_sources()` 归一 / 剪枝 / `owner_of == fqn` 过滤行 + `bucket_suites()` 子元素不并入行 / 过滤链五行 / 跨桶入桶行 / 只入 Stryker 桶行 + `stryker_bucket_for()` 各行。
> - **AC-7** → 同章 `bucket_suites()` rust 桶两行 / node-test 桶行 + `ProcessMutation::run()` rust 桶端到端回归行。
> - **AC-8** → 同章 `lib_test.rs` 的 11 具名类型行（含 `changed` 三态 / `pass` 两态 / `Vec` 三态 / `Option` null 态 / 反序列化异常行）+ `ProcessMutation::run()` 空编辑集行；协议零 diff 与不写 `.i.*` → `## 不可测试项` 9。
> - **AC-9** → `## 不可测试项` 1 / 3 / 7 / 9（无单元测试面）。

---

## 单元测试

### Backend.Infra.ChecksRuntime -> packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs / packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`，模型声明值；`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`mutation/mod.rs` / `mutation/stryker.rs` / `testexec/mod.rs` / `Cargo.toml` 为模块内文件（本次修改），**不另立文件级章节**（登记 `## 间接覆盖`）；其行为用例落既有同 crate sidecar `mutation/mod_test.rs`（`mutation/mod.rs` 第 6–7 行 `#[cfg(test)] mod mod_test;` 挂载，子模块可直调私有 `bucket_suites` / `owned_module_sources` / `stryker_bucket_for` / `load_module_ownership`）与 `mutation/stryker_test.rs`（`mutation/stryker.rs` 尾部 `#[cfg(test)] #[path = "stryker_test.rs"] mod stryker_test;` 挂载，可直调 `pub(crate) estimate_mutants` 与 `super::MUTANTS_PER_LINE`）。本章标题即本批测试文件清单的唯一表达（3 份均既有：入口同级 `lib_test.rs` 回归锚 + 2 份改 / 新增 sidecar）。

**测试面**：协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 在盘可解析（0 op / 11 具名类型），本次零 diff；`design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目** ⇒ 一致性核对零-vs-零通过；测试面取协议文件 11 具名类型（回归口径）+ 行为条件取 `design.md` C1 / C2 / D-1…D-8 + `desktop-mutation-testing` delta 的 `#### Scenario:`（测试文件变更展开所属模块 / 无同名源码取测试文件自身归属 / 根兜底不展开 / 阈值超限保持文件级 / 源文件变更不展开 / 子元素范围不并入 / 模块文件经同一过滤链 / rust 桶不受影响）+ AC-1…AC-7。协议无 enum 类型、`trait Ops` 为空（0 op）⇒ 枚举 N+1 与 op `Result` 异常面不适用。**协议文件是手写真相，未用 grep 源文件导出声明替代**；新增 `pub const MODULE_MUTATION_ESTIMATE_LIMIT` / `pub(crate) fn estimate_mutants` / `pub(crate) EXCLUDED_DIR_NAMES` 不在协议面，按 `design.md` C1 / C2 列入模块内面条目（非协议缺口）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（入口同级；既有，回归锚） | 11 具名类型公开面回归 / 边界 / 异常行（`ProcessStaticCheck` / `ProcessTestExecution` / `ProcessMutation` / `CaseCountsView` / `PlanCoverageView` / `MutationCountsView` / `PlanMutationView` / `FileCoverageView` / `FileTestReport` / `PlanTestReport` / `ChangeTestReport`） |
| `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs`（既有 sidecar；新增 + 回归） | `bucket_suites()` / `owned_module_sources()` / `stryker_bucket_for()` / `push_inferred_source()` / `load_module_ownership()` / `MODULE_MUTATION_ESTIMATE_LIMIT` / `EXCLUDED_DIR_NAMES` / `ProcessMutation::run()` 全部行为、边界与异常行（含 AC-1…AC-7） |
| `packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker_test.rs`（既有 sidecar；新增） | `estimate_mutants()` 各行（正向 / 边界 / 异常）+ `MUTANTS_PER_LINE` 常量锚定行 |

#### 待测功能

**契约面（`lib.i.rs`，本批零改动 · 回归锚）**

- `ProcessStaticCheck`: 协议类型（静态检查门禁执行体：零字段、无状态；按配置起一次子进程，结论只取退出码为零）
- `ProcessTestExecution`: 协议类型（测试与覆盖率门禁执行体：零字段、无状态；逐 suite 探测执行、落分报告与汇总、带复用门）
- `ProcessMutation`: 协议类型（突变门禁执行体：零字段、无状态；按 suite 桶分派 cargo-mutants / Stryker，空面跳过）
- `CaseCountsView`: 协议类型（用例计数四项：total / passed / failed / skipped）
- `PlanCoverageView`: 协议类型（suite 覆盖率判定视图：pass + 三维实测 `Option<f64>` + 三维阈值）
- `MutationCountsView`: 协议类型（突变计数八项：killed / survived / timeout / noCoverage / compileError / runtimeError / ignored / total）
- `PlanMutationView`: 协议类型（suite 突变判定视图：pass / score / threshold / counts）
- `FileCoverageView`: 协议类型（单文件覆盖视图：三维百分点 + 三维原始计数，九字段全 `Option`）
- `FileTestReport`: 协议类型（单文件测试结果：file / coverage / mutationScore / mutationCounts / changed 三态 / module）
- `PlanTestReport`: 协议类型（单 suite 报告视图：id / framework / root / timestamp / tests / coverage / mutation / mutationUpdatedAt / files / error）
- `ChangeTestReport`: 协议类型（变更最近一次 test-execution 聚合视图：generatedAt / conclusion / durationSeconds / tests / plans）

**本次变更的模块内面（`design.md` C1 / C2 / D-1…D-8 + delta spec + AC-1…AC-7）**

- `ProcessMutation::run()`: 端口入口（`MutationRunner` 实现；签名 `run(&self, root, name, files, patch, cancel, on_output_ref)` 与 `execute` 流程零变化；端到端归桶 → 段执行 → 归并链路）
- `bucket_suites()`: 归桶入口（`mutation/mod.rs`）；本次变更面：Stryker 桶测试文件分支由「仅反推同目录同名源码」升级为「按架构归属展开所属模块源文件」；根兜底 / 无主 / 阈值超限 / 删除面回退现状；源文件分支与 rust 桶分支逐字不变
- `owned_module_sources()`: 新增私有辅助（D-4）：元素 `path` 条目归一 → 文件型条目直取、目录型条目递归走盘（剪枝 dot 目录 + `EXCLUDED_DIR_NAMES`）→ 逐候选 `owner_of == fqn` 过滤 → 排序去重（repo 相对 POSIX）
- `stryker_bucket_for()`: 新增私有谓词（D-5）：excludes 全桶消费 → 在盘 → 最长前缀桶 → 桶为 Stryker → `.i.*` → 可插桩 allowlist → 非测试文件；命中返回桶下标
- `push_inferred_source()`: 现状路径（根兜底 / 无主 / 阈值超限）：改调 `stryker_bucket_for()` 同一谓词，签名与行为逐字不变
- `load_module_ownership()`: 新增私有上下文装配（D-1）：`graph_view(root).ok().filter(diagnostics 空).map(elements).unwrap_or_default()` + `OwnerIndex::build(&elements)`；`bucket_suites` 一次调用内惰性构建一次（`ModuleOwnership`）
- `MODULE_MUTATION_ESTIMATE_LIMIT`: 新增代码常量（`pub const f64 = 3000.0`）：模块候选估算突变体数 > 本值 → 不展开；代码常量，MUST NOT 进 `suite.mutation` / config schema
- `estimate_mutants()`: 新增 `pub(crate)` 估算口径（C2）：`project_root` 下逐文件读行数求和 × `MUTANTS_PER_LINE`（读不到的文件不计行）；`run_suite` 与模块展开阈值共用同一函数
- `MUTANTS_PER_LINE`: 既有私有常量（0.6，口径不变；经 `estimate_mutants()` 单点复用）
- `EXCLUDED_DIR_NAMES`: `testexec` 的走盘剪枝目录名集合（`pub(crate)` 提级，零行为变化；六项：node_modules / dist / build / target / coverage / _stryker-tmp）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `bucket_suites()` | 正向 | **AC-1 combobox 形态**：vitest suite root `packages/desktop`；模型 `Desktop`（`path = ["./packages/desktop/src/"]`，顶层无点）与 `Desktop.Components.Standard.Combobox`（`path = ["./packages/desktop/src/components/standard/combobox.tsx", "./packages/desktop/src/components/standard/combobox-view.tsx"]`）；编辑集仅 `packages/desktop/src/components/standard/combobox.test.tsx`（在盘，同目录 `combobox.tsx` 在盘）；另在 `Desktop` 覆盖内落 `packages/desktop/src/lib/ipc.ts` | 归属取同名源码的 FQN `Desktop.Components.Standard.Combobox`（不落 `Desktop` 根兜底）；`buckets[0].files == ["packages/desktop/src/components/standard/combobox-view.tsx", "packages/desktop/src/components/standard/combobox.tsx"]`（模块全部源文件、字典序）；测试文件自身不在；`src/lib/ipc.ts` 不在 | 新增 |
| `bucket_suites()` | 边界 | **D-2 源码在盘但无主回退**：模型 `Desktop.Components.Standard.Combobox` 的 `path` 仅含 `combobox.test.tsx` 与 `combobox-view.tsx`（不含 `combobox.tsx`）；编辑集 `.../combobox.test.tsx`（同名源码 `combobox.tsx` 在盘但不被任何元素覆盖） | 回退取测试文件自身归属 `Desktop.Components.Standard.Combobox`（含点）；展开该模块源文件得 `combobox-view.tsx`（测试文件被测试标记过滤、`combobox.tsx` 不属该模块）⇒ `buckets[0].files == [".../combobox-view.tsx"]` | 新增 |
| `bucket_suites()` | 正向 | **AC-2 无同名源码**：编辑集 `packages/desktop/src/hooks/use-agent-session.throttle.test.tsx`（`derive_source_file` 得 `use-agent-session.throttle.tsx` 不在盘）；模型顶层 `Desktop` + 模块 `Desktop.Hooks.AgentSession`（`path = ["./packages/desktop/src/hooks/"]`）；目录内 `use-agent-session.ts` / `use-agent-session-state.ts` 在盘 | 取测试文件自身归属 `Desktop.Hooks.AgentSession`；`buckets[0].files == ["packages/desktop/src/hooks/use-agent-session-state.ts", "packages/desktop/src/hooks/use-agent-session.ts"]`（模块全部源文件、字典序）；测试文件自身不在 | 新增 |
| `bucket_suites()` | 正向 | **AC-2 `__tests__/` 形态**：编辑集 `app/src/__tests__/helper.ts`（`derive_source_file` 返回 `None`）；模型 `App`（顶层）+ `App.Components`（`path = ["./app/src/"]`）；目录内 `app/src/a.ts` / `app/src/b.tsx` 在盘 | 取测试文件自身归属 `App.Components`；`buckets[0].files == ["app/src/a.ts", "app/src/b.tsx"]` | 新增 |
| `bucket_suites()` | 正向 | **`.spec.` 形态**：编辑集 `app/src/b.spec.tsx`（同目录 `b.tsx` 在盘）；模型 `App.Views.Form`（`path = ["./app/src/"]`，含 `form-a.tsx` / `form-b.tsx` / `b.tsx`） | 归属取 `App.Views.Form`；桶内为该模块全部源文件（含 `b.tsx` / `form-a.tsx` / `form-b.tsx`），测试文件自身不在 | 新增 |
| `bucket_suites()` | 边界 | 同一次调用多个测试文件变更：`a.test.ts` 与 `c.test.ts`（同属 `App.Alpha`）+ `b.test.ts`（`App.Beta`） | 桶内 = `App.Alpha` 源文件 ∪ `App.Beta` 源文件，字典序去重无重复；结果与逐文件独立调用并集一致（上下文一次构建、全循环复用） | 新增 |
| `bucket_suites()` | 边界 | 测试文件变更 + 同模块源文件变更同批：编辑集 `a.test.ts`（`App.Alpha`）+ `a2.ts`（同模块源文件） | 桶内 = `App.Alpha` 全部源文件（`a.ts` / `a2.ts` / …），无重复项 | 新增 |
| `bucket_suites()` | 边界 | 三个 js 框架桶逐一：`TestFramework::Jest` / `Vitest` / `VitePlus` 同形夹具 | 三种框架 `mutation_tool` 均 `Some(Stryker)`，模块展开同口径生效（桶内为模块源文件） | 新增 |
| `bucket_suites()` | 异常 | **D-8 删除面**：编辑集 `.../combobox.test.tsx` 不在盘（已删除），模型与模块源文件齐备 | `root_path.join(&normalized).is_file()` 守卫拦下 ⇒ 不展开、不反推 ⇒ `buckets[0].files` 为空（全桶滤空 ⇒ 下游 `EmptyDiff` skip） | 新增 |
| `bucket_suites()` | 回归 | 无模型：工作区无 `.dev-team/architecture/models/`；编辑集 `app/src/a.test.ts`（同目录 `a.ts` 在盘）+ `app/src/x.test.ts`（无同名源码） | 元素空 ⇒ 全部无主 ⇒ 现状：`a.ts` 经同名反推入面、`x.test.ts` 不驱动（既有 `归桶反推_测试文件映射源码与i文件过滤` 形态原样成立） | 回归 |
| `bucket_suites()` | 异常 | 模型诊断非空：`.dev-team/architecture/models/Broken.toml` 写非法 `kind = "pakage"`；编辑集 `app/src/a.test.ts`（`a.ts` 与模块源 `a2.ts` 在盘） | `graph_view` 诊断非空 ⇒ 过滤后元素空 ⇒ 全部无主 ⇒ 现状：仅 `a.ts` 入面，`a2.ts` 不入面 | 新增 |
| `bucket_suites()` | 异常 | **AC-3 根兜底 + 无同名源码**：模型顶层 `Desktop`（`path = ["./packages/desktop/src/"]`，无点）+ 模块 `Desktop.Hooks`；编辑集 `packages/desktop/src/lib/ipc-contract.test.ts`（同名源码 `ipc-contract.ts` 不在盘，自身归属 `Desktop` 顶层）；另一形态顶层 `Backend`（无点）同判 | 不展开（FQN 无点）；无同名源码 ⇒ 不驱动突变 ⇒ `buckets[0].files` 空（全桶滤空 ⇒ `EmptyDiff` skip） | 新增 |
| `bucket_suites()` | 边界 | **AC-3 根兜底 + 有同名源码**：编辑集 `packages/desktop/src/lib/ipc.test.ts`（`ipc.ts` 在盘，两者均归 `Desktop` 无点）；同目录 `other.ts` 在盘 | 不展开；走现状 `push_inferred_source`：`buckets[0].files == ["packages/desktop/src/lib/ipc.ts"]`；`other.ts` 不入面 | 新增 |
| `bucket_suites()` | 边界 | **AC-4 阈值超限**：模块 `App.Heavy`（目录 `path = ["./app/src/"]`）含 `heavy.ts` 5000 行 + `heavy-view.ts` 1 行（合计 5001 行，est = 3000.6 > 3000）；编辑集 `app/src/heavy.test.ts`（`heavy.ts` 在盘） | 不展开；回退现状 ⇒ `buckets[0].files == ["app/src/heavy.ts"]`（仅同名源码；`heavy-view.ts` 不入面） | 新增 |
| `bucket_suites()` | 边界 | **AC-4 阈值恰不超**：同形夹具但 `heavy.ts` 4999 行 + `heavy-view.ts` 1 行（合计 5000 行，est = 3000.0，`> 3000.0` 为假） | 展开；`buckets[0].files == ["app/src/heavy-view.ts", "app/src/heavy.ts"]`（模块全部候选源文件） | 新增 |
| `bucket_suites()` | 边界 | **AC-4 超限 + 无同名源码**：模块候选 5001 行；编辑集 `app/src/__tests__/helper.ts` | 回退现状无同名源码 ⇒ 不驱动 ⇒ `buckets[0].files` 空（全桶滤空 ⇒ `EmptyDiff` skip） | 新增 |
| `bucket_suites()` | 边界 | **D-6 候选集口径**：模块目录 `app/src/` 含 5001 行 `docs/big.md`（不可插桩）+ 1 行 `a.ts`；编辑集 `app/src/a.test.ts`（`a.ts` 在盘） | 估算只取经 D-5 过滤链后的候选（1 行 × 0.6 = 0.6 ≤ 3000）⇒ 展开；`buckets[0].files == ["app/src/a.ts"]`；`big.md` 不入面 | 新增 |
| `bucket_suites()` | 正向 | **AC-5 源文件变更不扩展**：编辑集 `packages/desktop/src/components/standard/combobox.tsx`（归属 `Desktop.Components.Standard.Combobox`，模块另有 `combobox-view.tsx`） | 只入 `combobox.tsx` 本身：`buckets[0].files == [".../combobox.tsx"]`；`combobox-view.tsx` 不入面 | 新增 |
| `bucket_suites()` | 回归 | **AC-5 + 模型异常 / 无模型**：编辑集源文件 `app/src/a.ts` | 源文件照常入桶（不读模型、不受模型状态影响）：`buckets[0].files == ["app/src/a.ts"]` | 回归 |
| `bucket_suites()` | 正向 | **AC-6 子元素不并入**：模型 `App.Components`（`path = ["./app/src/components/"]`）+ 子元素 `App.Components.Combobox`（`path = ["./app/src/components/combobox.tsx"]`）；目录内 `button.tsx` / `combobox.tsx` / `list.tsx`；编辑集 `app/src/components/list.test.tsx`（`list.tsx` 在盘） | 展开 `App.Components` 只取 `owner_of == App.Components` 的源文件：`buckets[0].files == [".../button.tsx", ".../list.tsx"]`；子元素文件 `combobox.tsx` 不入面 | 新增 |
| `bucket_suites()` | 正向 | **AC-6 过滤链 · excludes 全桶消费**：模块目录 `app/src/` 含 `a.ts` / `generated/bindings.ts`；任一 suite `excludes = ["**/generated/**"]`；编辑集 `app/src/a.test.ts`（`a.ts` 在盘） | `a.ts` 入面；`app/src/generated/bindings.ts` 被 excludes 命中不入任何桶 | 新增 |
| `bucket_suites()` | 正向 | **AC-6 过滤链 · `.i.*`**：模块目录含 `a.ts` / `gen.i.ts` / `gen.i.tsx`；编辑集 `a.test.ts` | 仅 `a.ts` 入面；`.i.*` 不入面 | 新增 |
| `bucket_suites()` | 正向 | **AC-6 过滤链 · 可插桩 allowlist**：模块目录含 `a.ts` / `README.md` / `styles.css` / `package.json` / `logo.png` / 无扩展名 `Makefile`；编辑集 `a.test.ts` | 仅 `a.ts` 入面；白名单外扩展名与无扩展名文件不入面 | 新增 |
| `bucket_suites()` | 正向 | **AC-6 过滤链 · 测试文件剔除**：模块目录含 `a.ts` / `a.test.ts` / `b.spec.tsx` / `__tests__/helper.ts`；编辑集 `a.test.ts` | 仅 `a.ts` 入面；其余测试文件不入面（不触发二次展开） | 新增 |
| `bucket_suites()` | 正向 | **AC-6 各按 `best_bucket_index` 入桶**：模块目录跨两 suite（`app` vitest root + `app/admin` jest root）；模块源 `app/src/a.ts` 与 `app/admin/b.ts`；编辑集 `app/src/a.test.ts` | vitest 桶 `files == ["app/src/a.ts"]`；jest 桶 `files == ["app/admin/b.ts"]`（各按最长前缀桶入桶） | 新增 |
| `bucket_suites()` | 边界 | **D-7 只入 Stryker 桶**：模型 `App.Root`（`path = ["./"]`）；盘上 `app/src/a.ts` 与 `src-tauri/src/lib.rs`；suite `app` vitest + `src-tauri` rust；编辑集 `app/src/a.test.ts` | vitest 桶含 `app/src/a.ts`；rust 桶 `files` 为空（模块展开只入 Stryker 桶，rust 桶只收变更文件本身） | 新增 |
| `bucket_suites()` | 边界 | 模块 `path` 列出盘上不存在的文件（`app/src/missing.ts`）与在盘 `a.ts`；编辑集 `a.test.ts` | 不存在文件不入面（谓词 `is_file()` 拦下）；`buckets[0].files == ["app/src/a.ts"]` | 新增 |
| `bucket_suites()` | 边界 | 重复命中：编辑集含同模块源 `a.ts` 与其测试 `a.test.ts`（两者展开后同得 `a.ts`） | `buckets[0].files == ["app/src/a.ts"]`（排序去重，恰一条） | 新增 |
| `bucket_suites()` | 边界 | 空输入：`files = []`；另一例 `suites = []` | 各桶 `files` 为空（`suites = []` 时 `buckets` 空）；不 panic、不读模型 | 边界 |
| `bucket_suites()` | 边界 | 路径形态归一：编辑集含空串 `""`、反斜杠 `app\\src\\a.test.ts`、前导斜杠 `/app/src/b.test.ts` | 反斜杠与前导 `/` 归一为 POSIX 后照常归桶（`a.ts` / `b.ts` 入面）；空串不 panic 且不入桶 | 边界 |
| `bucket_suites()` | 边界 | 超长 / 特殊字符路径：超长测试文件路径（>1000 字符，无匹配桶）；含空格与 emoji 的 `app/src/变更 表😀.test.ts`（同名源码在盘） | 均不 panic；超长路径无桶匹配不入面；emoji / 空格路径按同口径归一后展开入面 | 边界 |
| `bucket_suites()` | 边界 | 超大编辑集（200 个测试文件跨 50 模块） | 不 panic；桶内为各模块源文件并集、字典序去重 | 边界 |
| `bucket_suites()` | 回归 | **AC-7 rust 桶零变化**：编辑集 `crates/core/checks/src/reuse_test.rs`（rust suite root `crates/core/checks`） | rust 桶照入该测试文件（`--in-diff` 自滤 ⇒ 0 突变体现状不变）；模块展开不适用 | 回归 |
| `bucket_suites()` | 回归 | **AC-7 rust 桶不受扩展名 / 测试文件约束**（既有 `归桶过滤_可插桩扩展名与测试文件仅stryker桶剔除` rust 段原样复跑） | `app/src/lib.rs` / `app/README.md` / `app/tests/x.rs` 全部照入 rust 桶 | 回归 |
| `bucket_suites()` | 回归 | node-test 桶（`TestFramework::NodeTest`，`tool = None`）：编辑集 `app/src/a.test.ts` + `app/src/a.ts` | 测试文件照入桶（过滤 tool-scoped），不触发模块展开：`buckets[0].files == ["app/src/a.test.ts", "app/src/a.ts"]` | 回归 |
| `bucket_suites()` | 回归 | 既有 `suite归桶_前缀匹配与跨桶单归与锚点归一` 原样复跑（无模型 fixture） | 跨桶单归、锚点归一、配置序保序逐字不变 | 回归 |
| `owned_module_sources()` | 正向 | **D-4 `path` 条目归一 + 目录递归**：元素 `path = ["./app/src/standard/", "app\\src\\shared\\"]`（剥 `./`、去尾 `/`、`\`→`/`）；两目录各落文件 | 返回 repo 相对 POSIX 候选并集、字典序去重（`app/src/shared/...` 与 `app/src/standard/...`） | 新增 |
| `owned_module_sources()` | 正向 | 文件型条目：元素 `path = ["./app/src/a.ts"]` | 候选直接为 `app/src/a.ts`（不经目录枚举） | 新增 |
| `owned_module_sources()` | 边界 | 走盘剪枝：目录下含 `.hidden/x.ts`、`node_modules/x.ts`、`dist/x.ts`、`build/x.ts`、`target/x.ts`、`coverage/x.ts`、`_stryker-tmp/x.ts`、`src/keep.ts` | 仅 `src/keep.ts` 进候选（dot 目录 + `EXCLUDED_DIR_NAMES` 六名剪枝）；只收普通文件 | 新增 |
| `owned_module_sources()` | 边界 | **AC-6 `owner_of == fqn` 过滤**：元素 `App.Root`（`path = ["./app/"]`）+ 子元素 `App.Root.Child`（`path = ["./app/child/"]`）+ 兄弟 `App.Other`（`path = ["./app/other/"]`）；盘上 `app/a.ts` / `app/child/c.ts` / `app/other/o.ts` | 仅 `app/a.ts` 保留（子元素 / 兄弟元素文件排除） | 新增 |
| `owned_module_sources()` | 异常 | 路径条目指向不存在的文件（`app/src/missing.ts` 不在盘） | 候选为空（不 panic、不 Err）；零副作用（零写盘、零 spawn、不修改工作区） | 新增 |
| `owned_module_sources()` | 异常 | 路径条目指向空目录（目录在盘但无任何文件） | 候选为空（不 panic、不 Err）；零副作用（零写盘、零 spawn、不修改工作区） | 新增 |
| `owned_module_sources()` | 异常 | 路径条目指向不可读目录 | 候选为空（不 panic、不 Err）；零副作用（零写盘、零 spawn、不修改工作区） | 新增 |
| `owned_module_sources()` | 边界 | 超长路径条目（>1000 字符）与含空格 / emoji 的路径条目 | 不 panic；归一与排序结果确定（repo 相对 POSIX） | 边界 |
| `stryker_bucket_for()` | 正向 | 合法模块源文件（在盘、过 excludes / 可插桩 / 非 `.i.*` / 非测试） | 返回 `Some(index)`（该文件 `best_bucket_index` 桶下标） | 新增 |
| `stryker_bucket_for()` | 异常 | excludes 命中（任一 suite 的 excludes glob） | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | 文件不在盘 | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | 文件不落任何 suite 桶（无最长前缀匹配） | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | 最长前缀桶非 Stryker（rust 桶） | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | `.i.*` 生成物（`app/src/gen.i.ts`） | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | 不可插桩扩展名（`app/src/a.md`） | 返回 `None` | 新增 |
| `stryker_bucket_for()` | 异常 | 测试文件（`app/src/a.test.ts` 与 `app/src/__tests__/helper.ts`） | 返回 `None` | 新增 |
| `push_inferred_source()` | 回归 | 改调 `stryker_bucket_for()` 后签名与行为逐字不变：excludes / 在盘 / 桶 / Stryker / `.i.*` / 可插桩 / 测试标记逐条判据同前（既有 `归桶反推_测试文件映射源码与i文件过滤` / `归桶_wpsweb同形_沙箱根共同祖先与反推源码` 原样复跑） | 入面文件集合与改前逐字一致 | 回归 |
| `push_inferred_source()` | 异常 | 反推源码不在盘（测试文件在盘、同名源码缺失） | 不入面（零 push、零 panic） | 回归 |
| `push_inferred_source()` | 异常 | 反推源码为 `.i.*` 生成物（`gen.i.ts`） | 不入面（谓词拦下，零 push）；零副作用（零写盘、零 spawn） | 回归 |
| `push_inferred_source()` | 异常 | 反推源码为不可插桩扩展名（`a.md`） | 不入面（谓词拦下，零 push）；零副作用（零写盘、零 spawn） | 回归 |
| `load_module_ownership()` | 正向 | 健康模型（含多元素 + path） | 返回元素清单（`graph_view` 元素，FQN 序）与非空 `OwnerIndex`（`owner_of` 按最长前缀命中） | 新增 |
| `load_module_ownership()` | 异常 | 无模型目录（工作区无 `.dev-team/architecture/models/`） | 元素表空 + `OwnerIndex` 空（`owner_of` 恒 `Owner::None`）；不 panic、不 Err；零副作用（零写盘、零 spawn） | 新增 |
| `load_module_ownership()` | 异常 | 模型诊断非空（模型目录含非法声明，如 `kind = "pakage"`） | 元素表空 + `OwnerIndex` 空（`owner_of` 恒 `Owner::None`）；不 panic、不 Err；零副作用（零写盘、零 spawn） | 新增 |
| `load_module_ownership()` | 边界 | 模型目录存在但为空目录（无 toml 文件） | 元素空 + 空索引（等价无主） | 边界 |
| `MODULE_MUTATION_ESTIMATE_LIMIT` | 正向 | 常量锚定（并入既有 `突变常量锚定与config字段穷尽解构`） | `MODULE_MUTATION_ESTIMATE_LIMIT == 3000.0`（f64）；`MutationConfig` 三字段穷尽解构零新字段（阈值不进 `suite.mutation` / config schema） | 新增 |
| `MUTANTS_PER_LINE` | 回归 | 密度常量锚定（既有私有常量，口径不变） | `MUTANTS_PER_LINE == 0.6`；`estimate_mutants` 与超时估算同一口径 | 回归 |
| `estimate_mutants()` | 正向 | 多文件：`[a.ts(10 行), b.ts(5 行)]` | 返回 `9.0`（15 × 0.6，与 `run_suite` 原内联公式逐位相等） | 新增 |
| `estimate_mutants()` | 边界 | 空清单 `[]`；单文件（1 行） | `0.0`；`0.6` | 边界 |
| `estimate_mutants()` | 边界 | 空文件（0 行）/ 仅换行 / 无尾换行文件 | 按 `str::lines()` 口径计行（0 / 1 / 1），口径逐字不变 | 边界 |
| `estimate_mutants()` | 边界 | 阈值边界：5000 行与 5001 行 | `3000.0` 与 `3000.6`；`5000 行` 不误判超限、`5001 行` 判超限 | 边界 |
| `estimate_mutants()` | 异常 | 清单含不在盘文件（`missing.ts`） | 该文件不计行、不 panic；其余照算；零副作用（零写盘、零 spawn） | 新增 |
| `estimate_mutants()` | 异常 | 清单含目录路径（`app/src/`） | 该目录不计行、不 panic；其余照算；零副作用（零写盘、零 spawn） | 新增 |
| `estimate_mutants()` | 异常 | 清单含不可读文件（其余可读） | 该文件不计行、不 panic；其余照算；零副作用（零写盘、零 spawn） | 新增 |
| `estimate_mutants()` | 异常 | 清单全部为不可读文件 | 返回 `0.0`（不计行、不 panic）；零副作用（零写盘、零 spawn） | 新增 |
| `estimate_mutants()` | 边界 | 超大清单（100 文件各 10 行） | 返回 `600.0`（线性求和） | 边界 |
| `EXCLUDED_DIR_NAMES` | 回归 | C1 可见性提级后集合与行为逐字不变；`testexec` 既有复用门剪枝用例原样复跑 | 六项恰为 `node_modules` / `dist` / `build` / `target` / `coverage` / `_stryker-tmp`（零行为变化） | 回归 |
| `ProcessMutation::run()` | 正向 | **AC-1 / AC-2 端到端（组合链路挂靠本入口模块）**：vitest suite（`app`）+ 模型顶层 `App`（`path = ["./app/"]`）+ 模块 `App.Combobox`（`path = ["./app/src/combobox.tsx", "./app/src/combobox-view.tsx"]`）+ 编辑集 `app/src/combobox.test.tsx`（`combobox.tsx` 在盘）+ 假 spawn 装置（Stryker 段报告 canned 9 killed / 1 survived） | 不走 `EmptyDiff` skip（`skip = None`）；Stryker 段 spawn 发生（假 node 记录 argv 含 `run <config>`）；归并 `MutationTestOutcome` 按段报告（score 90）；测试文件自身不入面 | 新增 |
| `ProcessMutation::run()` | 异常 | **AC-3 端到端**：模型仅顶层 `Desktop`（无点）+ 编辑集 `app/src/__tests__/helper.ts`（无同名源码）+ `summary.json` 预置 | `EmptyDiff` skip：`conclusion = Pass`、`skip = Some(EmptyDiff)`、`score = 0.0`、`threshold = 0.0`、`counts` 全零、`report_paths` 空、零 spawn（spawn log 零记录）、`summary.json` 字节零回写 | 新增 |
| `ProcessMutation::run()` | 回归 | **AC-7 rust 桶端到端**：编辑集 `app/src/lib.rs`（rust suite） | 走 cargo-mutants 段（现状，零变化）；既有 `全桶滤空_emptydiff零spawn假绿防线` / 段级解析路由行原样复跑 | 回归 |
| `ProcessMutation::run()` | 回归 | **AC-8 空编辑集**：`files = []` | `EmptyDiff` skip（零 spawn、零写盘）；`MutationRunner::run` 签名（`root` / `name` / `files` / `patch` / `cancel` / `on_output_ref`）与 `MutationTestOutcome` 形状零变化 | 回归 |
| `ProcessStaticCheck` | 回归 | 零字段无状态（`size_of == 0`、`new()` / 默认构造可重复）——既有 `执行体三类型零字段无状态` 原样复跑 | 断言逐字不变（该类型无输入面，无异常路径） | 回归 |
| `ProcessTestExecution` | 回归 | 同上 | 断言逐字不变（无输入面，无异常路径） | 回归 |
| `ProcessMutation` | 回归 | 零字段无状态；`MutationRunner::run` 签名（`root` / `name` / `files` / `patch` / `cancel` / `on_output_ref`）与返回 `BoxToolFuture<Result<MutationTestOutcome, RunFault>>` 不变（AC-8） | 断言逐字不变 | 回归 |
| `CaseCountsView` | 回归 | camelCase 四字段序列化字段面逐字不变（既有断言复跑）；边界：全 0（空 suite）与 `u64::MAX` | 字段名与值逐字对拍；边界不 panic、字段不丢 | 回归 |
| `CaseCountsView` | 异常 | 反序列化缺失必填字段（缺 `total`） | `serde_json::from_value::<CaseCountsView>` 返回 `Err`（不静默补 0、不 panic）；零副作用（输入 JSON 不变、零写盘） | 新增 |
| `CaseCountsView` | 异常 | 反序列化字段类型错（`total: "x"`） | `serde_json::from_value::<CaseCountsView>` 返回 `Err`（不静默补 0、不 panic）；零副作用（输入 JSON 不变、零写盘） | 新增 |
| `PlanCoverageView` | 回归 | camelCase 七字段序列化字段面逐字不变；边界：`pass` 两态（true / false）；`lines` / `branches` / `functions` 的 `None`（null）态与 `Some(0.0)` / `Some(100.0)`；阈值 `0.0` | 字段名与值逐字对拍；三态齐全 | 回归 |
| `PlanCoverageView` | 异常 | 反序列化缺失必填字段（缺 `pass`） | `serde_json::from_value::<PlanCoverageView>` 返回 `Err` | 新增 |
| `MutationCountsView` | 回归 | camelCase 八字段序列化字段面逐字不变；边界：全 0 与 `u64::MAX` | 字段名与值逐字对拍 | 回归 |
| `MutationCountsView` | 异常 | 反序列化缺失必填字段（缺 `total`） | `serde_json::from_value::<MutationCountsView>` 返回 `Err` | 新增 |
| `PlanMutationView` | 回归 | camelCase 四字段序列化字段面逐字不变；边界：`pass` 两态（true / false）、`score` `0.0` / `100.0`、`threshold` `0.0` / `60.0`、`counts` 内嵌 `MutationCountsView` 全 0 | 字段名与值逐字对拍 | 回归 |
| `PlanMutationView` | 异常 | 反序列化缺失必填字段（缺 `counts`） | `serde_json::from_value::<PlanMutationView>` 返回 `Err` | 新增 |
| `FileCoverageView` | 回归 | camelCase 九字段序列化字段面逐字不变；边界：全部 `Option` 为 `None`（全 null）与全部 `Some` 两态 | 字段名与值逐字对拍；`None` 出线为 `null` | 回归 |
| `FileCoverageView` | 异常 | 反序列化字段类型错（`lines: "x"`） | `serde_json::from_value::<FileCoverageView>` 返回 `Err` | 新增 |
| `FileTestReport` | 回归 | camelCase 六字段序列化字段面逐字不变；边界：`changed: Option<bool>` 三态（`Some(true)` → `true`、`Some(false)` → `false`、`None` → `null`）；`coverage` / `mutationScore` / `mutationCounts` / `module` 的 `None` 态 | 字段名与值逐字对拍；三态可辨 | 回归 |
| `FileTestReport` | 异常 | 反序列化缺失必填字段（缺 `file`） | `serde_json::from_value::<FileTestReport>` 返回 `Err` | 新增 |
| `PlanTestReport` | 回归 | camelCase 十字段序列化字段面逐字不变；边界：`files: Vec<FileTestReport>` 空 / 单 / 多三态；`timestamp` / `coverage` / `mutation` / `mutationUpdatedAt` / `error` 的 `None` 态 | 字段名与值逐字对拍；`files` 三态齐全 | 回归 |
| `PlanTestReport` | 异常 | 单 suite 读取失败态：`error = Some("原因")`、`coverage = None`、`mutation = None`、`files = []` | 序列化出线 `error` 为原因串、其余缺席为 `null` / `[]`，不 panic | 新增 |
| `PlanTestReport` | 异常 | 反序列化缺失必填字段（缺 `tests`） | `serde_json::from_value::<PlanTestReport>` 返回 `Err` | 新增 |
| `ChangeTestReport` | 回归 | camelCase 五字段序列化字段面逐字不变；边界：`plans: Vec<PlanTestReport>` 空 / 单 / 多三态；`generatedAt` / `conclusion` / `durationSeconds` 的 `None` 态 | 字段名与值逐字对拍；`plans` 三态齐全 | 回归 |
| `ChangeTestReport` | 异常 | 无报告空态：`generatedAt = None` / `conclusion = None` / `durationSeconds = None` / `tests` 全 0 / `plans = []` | 序列化出线全 null / 0 / []，不 panic、不误填默认结论 | 新增 |
| `ChangeTestReport` | 异常 | 反序列化缺失必填字段（缺 `tests`） | `serde_json::from_value::<ChangeTestReport>` 返回 `Err` | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实临时工作区 + 真实架构模型 TOML） | `tempfile::TempDir` 真实落盘：源码 / 测试文件、suite 配置、架构模型声明（`<root>/.dev-team/architecture/models/<FQN 段链去叶段>/<叶段>.toml`，经 `foundation::layout::archi_models_dir` 派生）；模型夹具须**祖先显式声明**（祖先用 `kind = "composite"` 无 path）、**每元素一份 toml 且路径由 FQN 派生**、`path` 为 repo 相对（`./app/...`）——避免 `orphanHierarchy` / `misfiledElement` / `outsidePath` 诊断（诊断非空会让 `graph_view` 停摆、元素空）；零 spawn、零 Tauri、零 env 注入 | `bucket_suites()` / `owned_module_sources()` / `stryker_bucket_for()` / `load_module_ownership()` / `estimate_mutants()` 全部行 |
| 无 mock（模型读取真实组合） | 模型读取经真实 `archi::dto::graph_view` + `archi::scan::owner::OwnerIndex`（不替身——内部协作模块按最小 mock 原则必须真实组合） | `load_module_ownership()` 行、全部模块展开行 |
| 无 mock（协议类型序列化） | 纯构造 + `serde_json::to_value` / `from_value` 断言字段面与边界态；零替身 | 11 具名类型回归 / 边界 / 异常行 |
| 进程边界 · 子进程 spawn（假 node / cargo shim） | 沿用既有 `SpawnWindow` + `UNIX_NODE_SHIM` / `UNIX_CARGO_SHIM`（`FAKE_SPAWN_*` 可编程；记录 argv / cwd / env），零真实 Stryker / cargo-mutants 进程 | `ProcessMutation::run()` 端到端行（含 `EmptyDiff` skip 零 spawn 对照） |
| 运行环境 · 进程全局 env（PATH） | 既有 `SpawnWindow` 持 crate 级 `TEST_ENV_LOCK`（`crate::lock_test_env()`）串行化 PATH 前置与 `FAKE_SPAWN_*` 收口（Drop 还原） | `ProcessMutation::run()` 端到端行 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs` | `bucket_suites()` 全部行为行（AC-1…AC-7）、`owned_module_sources()` 各行、`stryker_bucket_for()` 各行、`push_inferred_source()` 回归行、`load_module_ownership()` 各行、`MODULE_MUTATION_ESTIMATE_LIMIT` 行、`ProcessMutation::run()` 端到端行 | `design.md` C1 / D-1…D-8 / 变更清单 `mutation/mod.rs` 行 + 入口实现调用链：`ProcessMutation::run` → `execute` → `bucket_suites` → `load_module_ownership` / `owned_module_sources` / `stryker_bucket_for` / `push_inferred_source` |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/mutation/stryker.rs` | `estimate_mutants()` 各行（正向 / 边界 / 异常）+ `MUTANTS_PER_LINE` 行 + `bucket_suites()` 阈值超限 / 恰不超 / 候选集口径行 | `design.md` C2 / 变更清单 `mutation/stryker.rs` 行 + 调用链：`bucket_suites` → `stryker::estimate_mutants`；`run_suite` → `estimate_mutants`（同一估算口径） |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs` | `owned_module_sources()` 走盘剪枝行 + `EXCLUDED_DIR_NAMES` 回归行 | `design.md` 变更清单 `testexec/mod.rs` 行（`EXCLUDED_DIR_NAMES` 提为 `pub(crate)`，零行为变化）+ D-4 走盘剪枝复用 |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` | 全部模块展开行 + `load_module_ownership()` 行（`archi` 依赖是编译与运行前提） | `design.md` C3 / 变更清单 `Cargo.toml` 行（`archi = { workspace = true }`，infra → core 无环） |

---

## 不可测试项

1. **无归属 · `packages/desktop/package.json`（C5 / AC-9）**：`version` `0.8.27` → `0.8.28`（patch +1）；`packages/desktop/src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`packages/desktop/src-tauri/Cargo.toml` 与 `packages/desktop/src-tauri/crates/infra/checks/Cargo.toml` 的 crate 版本行（各 `0.1.0`）不随动——JSON 静态读数，无单元测试单元（全仓无版本号断言约定）。
2. **无归属 · `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md`（C4 / D-10，已落盘）**：模块文档随动（「坑」段 Stryker 三过滤句改模块展开口径；「不变量」段新增「模块级突变面只扩测试文件变更（Stryker 桶）」一条 + 「都是代码常量」句补模块展开估算阈值）——契约资产在盘（14 186 B / 149 行），产品测试零引用 `.dev-team/**`，无单元测试落点。
3. **无归属 · `.dev-team/architecture/models/Backend/Infra/ChecksRuntime.toml`（模型声明，已在案）**：proposal 相位已落两条 `[[relation]]`（`→ Backend.Core.Archi.Dto` / `→ Backend.Core.Archi.Scan`，`apis` / `types` 留空，D-9），本相位零改动。`archi_check` 读数（起点 `status = warnings` / `passed = true`；`unfulfilledDeclaration` 2 恰为本变更两条新边，实现落盘后由导入兑现而消失；无新增 `undeclaredDependency` / `undeclaredApi` / `apiRelationMismatch`；存量 `undeclaredDependency` 28 / `protocolUnlinked` 23 / `suppressed` / `orphaned` 4 只记录不处置）属仓库静态读数，无单元测试单元。
4. **无归属 · `openspec/specs/desktop-mutation-testing/spec.md` 与 `openspec/changes/mutation-scope-by-module/**`**：`openspec/**` 在模型 exclude 清单；基线 `spec.md` 本变更零改动（全量合并归归档 `spec_sync_prompt`，实现相位 MUST NOT 手抄 delta）；change 自身文稿非产品面——无测试单元。
5. **`Backend.Core.Archi.Dto` — 无测试变更（内部实现，公开面不变，零文件改动）**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`，`resolvedEntry.path` 有值、`problem = null`），修改意图 `内部实现` ⇒ 按过程不设测试单元、不出章节。三件套：① **修改意图**：proposal「沿用（被依赖方，零代码改动）」——`graph_view` / `ArchiGraph` / `ArchiElement` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费（新入边 `ChecksRuntime → Dto` 已在案），本变更对其零文件改动；② **公开面未变的证据**：`design.md` 变更清单本组「新增文件」「修改文件」两表皆空（零文件）；协议文件 `packages/desktop/src-tauri/crates/core/archi/src/dto.i.rs`（0 op / 36 具名类型）在盘、本批零改动；`graph_view(root: &Path) -> Result<ArchiGraph, String>` 签名与 `ArchiElement` 字段形状逐字不变；③ **保留的既有测试**：`packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`（既有投影入口 / 封闭词汇 / 线形测试）与 `crates/core/archi/src/lib_test.rs` 原样保留、零改写、零新增用例。
6. **`Backend.Core.Archi.Scan` — 无测试变更（内部实现，公开面不变，零文件改动）**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`，`resolvedEntry.path` 有值、`problem = null`），修改意图 `内部实现`。三件套：① **修改意图**：沿用（被依赖方，零代码改动）——`Owner` / `OwnerIndex` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费（新入边已在案）；② **公开面未变的证据**：`design.md` 变更清单本组两表皆空；协议文件 `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.i.rs`（0 op / 10 具名类型）在盘、本批零改动；`Owner` 二值（`Element { fqn }` / `None`）与 `OwnerIndex::build` / `owner_of` 签名逐字不变；③ **保留的既有测试**：`crates/core/archi/src/scan/{mod_test.rs, owner_test.rs, exclude_test.rs, rust_test.rs, ts_test.rs}` 原样保留、零改写、零新增用例。
7. **`Backend` — 无测试变更（内部实现，仅 `Cargo.lock` 机械更新；`main.rs` 例外）**：入口已声明（`packages/desktop/src-tauri/src/main.rs`，`resolvedEntry.path` 有值），`api = "none"`，模型归属重分组（非 proposal `### 涉及模块` 成员，不在测试范围上限内）。三件套：① **修改意图**：仅 `packages/desktop/src-tauri/Cargo.lock` 随 `archi` 依赖接入由 cargo 机械更新（`checks-runtime` 的 `dependencies` 增 `"archi"` 一条；不引新第三方 crate）；② **公开面未变的证据**：`api = "none"`（无协议文件）、包根代码零改动、`Cargo.lock` 非源码；③ **保留的既有测试**：`packages/desktop/src-tauri/src/lib_test.rs` 与 `src/commands/**` 等既有测试原样保留。`main.rs` 无库目标（`main.rs` 例外：走内联 `#[cfg(test)]` 或记本项，MUST NOT 为凑落点新建库目标）；本组无行为变更 ⇒ 不设测试单元。
8. **`### 禁止修改文件`（proposal `### 禁止修改模块` 5 组 + 其余 archi 子面）**：`Backend.Core.Checks`（61 文件）/ `Backend.Core.Orchestration.Steps`（2）/ `Backend.Core.Orchestration.Port`（2）/ `Backend.Infra.VcsRuntime`（8）/ `Backend.Core.Archi.Api`（15）/ `.Drift`（9）/ `.Resolve`（2）/ `.Tree`（2）/ 其余 archi 子面（包根 `Cargo.toml` / `src/{lib.rs, lib.i.rs, lib_test.rs}` / `tests/**` 154 文件 + `.Diff` / `.Edit` / `.Graph` / `.Model` / `.Parse` / `.Relation` / `.Search` / `.Suggest` / `.Trace`）——本变更零改动，不进测试面、无测试单元（既有测试原样保留）。
9. **静态读数与门禁（AC-8 / AC-9）**：`lib.i.rs` / `dto.i.rs` / `scan/mod.i.rs` 逐字零 diff、不写 `.i.*`；`src/types/generated/` 零 diff；`cargo fmt --check` / `cargo clippy` / `pnpm run -C ./packages/desktop check`；`archi_check` 复核（两条 `unfulfilledDeclaration` 消失、无新增 warn）——桌面端门禁 / 静态检查步骤，非单元测试单元；本设计不复制命令串。
10. **术语澄清（非缺口登记）**：`design.md` 把三个涉及模块记「接口面留白 / 无可用契约」，其义为本次**零接口面新增 / 修改条目**（`design.md`「公共函数 / API」与「类型定义」两表零行）；三份协议文件在盘可解析且有具名类型（`checks/src/lib.i.rs` 0 op / 11 类型、`archi/src/dto.i.rs` 0 op / 36 类型、`archi/src/scan/mod.i.rs` 0 op / 10 类型），本次零 diff ⇒ 一致性核对两侧零-vs-零、无缺口 ⇒ `Backend.Infra.ChecksRuntime` 测试面按过程 3 / 4b 取协议具名类型（回归口径），**未静默降级**。新增 `pub const MODULE_MUTATION_ESTIMATE_LIMIT` 与 `pub(crate) fn estimate_mutants` 为代码常量 / crate 内面（与既有 `EST_MUTANTS_PER_FILE` / `MUTATION_JOBS_DIVISOR` / `MUTATION_TEST_THREADS` / `PER_MUTANT_TIMEOUT_SECS` / `SEGMENT_SPAWN_TIMEOUT_MS` 同为 `pub const` 但不在协议面）⇒ 不构成协议缺口。契约资产在盘（无缺失项）。
11. **既有测试期望随基改（非缺口，设计说明）**：`mutation/mod_test.rs` 的既有无模型 fixture 用例（`归桶过滤_可插桩扩展名与测试文件仅stryker桶剔除` / `归桶反推_测试文件映射源码与i文件过滤` / `归桶_wpsweb同形_沙箱根共同祖先与反推源码` / `归桶过滤_excludes全桶消费` / `suite归桶_前缀匹配与跨桶单归与锚点归一` / `全桶滤空_emptydiff零spawn假绿防线`）继续成立（模型缺席 ⇒ 元素空 ⇒ 全部无主 ⇒ 现状路径，行为零回归），以**回归**行承接、零期望改写；`mutation/stryker_test.rs` 既有 `临时config组装_共享sandbox与半cpu与json直写` / `清单相对化_cwd内外与特殊目录名` / `清单边界_空单超大与suite_config块` 等原样复跑（`run_suite` 改调 `estimate_mutants` 后数值逐位不变）。
12. **观察项与明确不做（proposal 风险 + Q-1…Q-7，非本变更加盖）**：rust 纯测试文件变更仍 0 突变体假绿（Q-2，AC-7 明确不改）；根兜底面的测试变更不扩展（Q-3）；大模块墙钟成本与阈值 3000 观察（Q-4，代码常量不进 schema）；剩余归属错配 3 对扩展 `Desktop.Shell`（Q-5）；复用门仍扫 `suite_root`（Q-6）；同名源码在盘但无主 / 测试文件自身有主的边角按 D-2 固定序处理（Q-7，已由 `bucket_suites()` 回退行承接）；两条新边 `apis` / `types` 留空（Q-1，D-9）——均无独立单元测试单元。
