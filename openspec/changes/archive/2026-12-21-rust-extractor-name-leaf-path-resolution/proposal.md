# 提案：Rust 取数器 Name 叶路径解析 + 统一 glob 解析 + upgrade_reexported 退役

## 问题

**Name 叶仍走全局按名升级**：D1（`rust-reexport-alias-materialization`，已合入并归档）只把 **Rename 叶**（`pub use a::f as g`）切到路径解析物化；**Name 叶**（`pub use a::f`）仍走 `upgrade_reexported` 的**全局按名升级**——不看路径、同名符号一起被升 `External`（潜在假阳性）；Name 叶不解析也不进 exports ⇒ 链式再导出（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage → parser::coverage::parse_coverage`）与经 glob 出线的目标（`drift/config.rs:26` 的 `pub use crate::{CheckConfig, IgnoreRule}`，真身在 `api_gen`，靠根 `pub use api_gen::*` 出线）断在第一跳、静默跳过。

**glob 三条通道各写近似、彼此不通**：同一条 `pub use api_gen::*` 事实今天在三处各写一套——① 可达性按 **ident 名**撞（`pub use a::b::*` 的 `wildcards` 只有末段 `"b"` → 任意叫 `b` 的 mod 被命中）且只对根的直接子模块生效（递归传 `&[]`）；② 名字面按**全局名字**（`collect_glob_types` 的非 Function 名进 `reexported` → `upgrade_reexported` owner 传播，错到别处同名符号）；③ alias 解析完全空缺（`collect_use_facts` 的局部 `wildcards` 收集后丢弃）。真实 Rust glob 连 `pub fn` 一起出线、可多段、可嵌套——三处近似都不可靠。

**退役不能先于本变更**：`upgrade_reexported` 整段退役不能先于 D2 + glob 进 exports 单独做（否则 `Runner` / `run` 掉回 `CrateOnly` ⇒ `apiMissing` 开报 error）；glob 名字面单独进 exports 也没有消费者（本仓 4 条 `as` 别名无一指向 glob 名）。故三块工作一次变更做完，不拆步。

**全仓量化**（explore §2）：9 个 crate 340 条根 `pub use` 叶，21 条链式叶（≈6%），37 条中间模块 `pub use`，2 处 glob（`core/archi/src/lib.rs:40`、`infra/archi/src/lib.rs:20`，都是 `pub use api_gen::*`），4 条 `as` 别名。变更落 `api/extract/rust.rs` + `rust_test.rs`，仓内其它源码零引用。

## 提案

一次变更做完（不拆步）：D2（D1 的精度升级）+ 统一 glob 解析 + `upgrade_reexported` 整段退役，全部落在 `api/extract/rust.rs`：

1. **glob 事实采集**：`flatten_use_tree` 的 `Glob` 分支留**完整 `stack`**（路径段，不再只留末段名）→ `GlobFact { module, segments, in_test, public }` 落 `Collected.globs`；根 / 内联 / 文件模块的 `pub use x::*` 都进表（边界命中模块仍走 `collect_boundary_symbols`）；`walk_modules` 递归传 `&[]` 取消。
2. **模块解析 + 可达闭包**：`resolve_module(start, segments)` 复用 `normalized_bases` 的路径归一（`crate::` / `self::` / `super::` / 裸名）但**整段都是模块路径**；`ModEdge { parent, child, is_pub, in_test }` 补记；可达闭包不动点（种子根可达；`pub mod` 边父可达 → 子可达；glob 边 源可达 ∧ 非 test → 目标模块出线）回写 `modules[*].reachable`。
3. **`declared_pub` 后提升**：walk 时记 `declared_pub: bool`（`pub` ∧ 非 test）；闭包算完后对新可达模块里 `declared_pub && CrateOnly` 的符号改 `External`；`TraitInfo.visibility` 与继承方法同批刷新（在 `expand_inherited` 之前）。
4. **exports 展开 glob**：`resolve_aliases` 的 exports 不动点加入 glob 边展开（父的 glob 目标子的 exports 名字，**全 kind**）；显式（`direct` / 具名 `pub use`）压 glob；两条 glob 带同名不同 index ⇒ **不登记**（静默跳过，零 panic）；`#[cfg(test)]` 的 glob 不喂生产面；glob 目标命中边界模块 → 跳过；不做 lookup 递归回退（exports 只建一次表）。
5. **Name 叶入 resolve（分叉 A）**：去掉 `if !fact.renamed` 门槛（`resolved` 防重留）。Name 叶命中**不克隆符号**：只 `exports.insert((fact.module, fact.local), target_index)` + 原地按三判定整 `symbols[target_index].visibility`（`in_test` → `TestOnly`；`public ∧ module.reachable` → `External`；其余 → `CrateOnly`），`file` / `line` / `kind` / `params` / `returns` / `owner` 不动。`pub use a::Sub;`（目标是 `mod` 不是符号）在 `symbols` 里查不到 → 静默跳过（设计留白，不猜）。
6. **owner 传播**：`expand_inherited` 之后统一跑一遍：`external_types` = `visibility == External ∧ kind != Function` 的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`（幂等：多条 fact 指向同一 index 重复设 `External` 无害）。
7. **「按名」整段退役**：删 `upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types` / `collect_glob_types`、`wildcards`（含 `walk_modules` 的 `wildcards` 参数）；`extract_crate` 注释与 `trait_method_symbol` doc 的引用同批改。
8. **锚 / 测试 / spec 同批改**：源码锚重数（`rust侧visibility值域三值且零unused` 抽掉 `upgrade_reexported` 两处 `External` 后重数；`rust_test.rs:1097` 的 `wildcards.push` 锚随 glob 事实改）；既有语义测试同批复核（`extract_crate的pub_use白名单升级` / `extract_crate的pub_use通配升格` / `pub_use通配升格只对通配前缀生效` / `模块表与use事实采集的可观察面` 的失准注释修正）；`desktop-archi-api` spec 同批改写。

**明确不做**：不改判据语义（`apiMissing` / `apiUndeclared` 口径与 `api/check.rs` 零改动）；不改架构模型 / 存量 schema 数据 / `config.json`（不加 `ignore` 豁免、不回写基线表）；不做跨 crate 别名解析（`orchestration/state.rs:4` 维持静默跳过）；不猜 `pub use a::Sub;`（mod 目标）。

## 决策

关键决策（explore §7，全部已决、无开放项；每条含被拒备选）：

| # | 决策 | 理由 | 被拒备选 |
|---|---|---|---|
| 1 | 一次变更做完（D2 + glob 统一解析 + 退役），不拆步 | glob 名字面单独进 exports 无消费者（本仓 4 条 `as` 别名无一指向 glob 名）；退役不能先于 D2 + glob 进 exports（否则 `Runner` / `run` 掉回 `CrateOnly` → `apiMissing` error）；spec / 锚 / `reports/` 只改一次；三块工作全在同一文件、别处零引用 | 三步推进（过渡期绿不了）；先合「行为不变的小 PR」（唯一干净分割点 DD1–DD2，其余三块必须一起） |
| 2 | Name 叶命中**不克隆符号**（分叉 A）：只登记 exports + 原地重设 `visibility` | `pub use` 的语义是「不创造名字，只改变名字对外可达的范围」；克隆会造同名副本，撞 `validate` 恰 1 条断言与 `schema_draft` 不去重（重复 `$defs` / `properties` 键），破坏「一名一条」口径 | 分叉 B：克隆影子符号（语义错位 + 撞三个面） |
| 3 | 三条 glob 通道统一成一套解析（GlobFact + 模块解析 + 可达闭包 + `declared_pub` 后提升 + exports 展开） | 一处采集、一张表、一次闭包，三处都是同一解析结果的消费方；名字面含全 kind（真实 glob 连 `pub fn` 一起出线）；冲突规则：显式压 glob、两 glob 同名不登记 | 保留按 ident 名撞 / 按全局名字 / lookup 递归回退 / 只给 Function 展开 |
| 4 | `upgrade_reexported` **整段退役**（不留按名半段）；owner 传播搬 `expand_inherited` 之后统一做 | 唯一升级通道 = 按解析到的 index 升 `External`；继承出来的默认方法那时才存在；幂等 | 保留「按名只做 owner 传播」的半段（按名残留 = 假阳性残留） |
| 5 | spec 与失准锚注释**随本变更一并改**（非 spec 先行） | 一次变更一个口径 | 单独修注释 / 先改 spec |
| 6 | 存量报错**先不管**：本变更引起的判据读数变化（`apiUndeclared` 名单 / 存量债）不进验收条件 | 桌面端更新后由架构 Agent 补数据面（schema `properties` 等）；本变更只对自身行为负责（不造 `apiMissing` error、不砍 `External`） | 同批改 schema 数据 / 加 `ignore` / 回写基线表（把规则改动与数据面债混批） |

## 能力

盘点 `openspec/specs/`：无新增能力，唯一**修改**既有能力 `desktop-archi-api`（Rust 取数面归属其 spec；`api/check.rs` 判据面、`scan/rust.rs` 值引用扫描面等其余能力零改动）。

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-api` | 修改 | 「Rust 取数面的模块路径表与 reexport 别名物化」改写（Name 叶走路径解析 + 原地升级不克隆、`upgrade_reexported` 退役 + owner 传播、`pub use a::Sub;` 静默留白）+ 新增「Rust 取数面的 glob 统一解析与导出展开」（GlobFact / `resolve_module` / ModEdge / 可达闭包 / `declared_pub` 后提升 / exports 展开 / 冲突规则 / test 与边界门控） |

不受影响（零改动，不列 delta）：`desktop-archi-api-check`（判据语义与词汇零改动，只是取数面读数的涨跌——不进验收条件）、`desktop-archi-drift`（`scan/rust.rs` 值引用判据不动）、`desktop-archi-model`、`desktop-archi-agent`、`desktop-archi-canvas`、`desktop-ipc-type-bindings`、`desktop-crate-layout`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的两个代码锚点（`api/extract/rust.rs` 与 `api/extract/rust_test.rs`）经 `archi_resolve` 均落 `Backend.Core.Archi`（via path，matched = `packages/desktop/src-tauri/crates/core/archi`，`owned = 2 / unowned = 0`）；`archi_detail` 核对无子元素、path 覆盖完整。explore 中作为读面引用的 `api/check.rs`、`api/mod.rs` 同样在 `Backend.Core.Archi` 内（只读、不改）。无候选新模块。

**拓扑零改动**：不新建元素、不新增 / 改动边（改动全在元素内部；不引入新依赖——glob 解析复用既有 `normalized_bases` 与 `syn` 遍历，依赖清单不动）。`archi_check` 当前 `errors = 0`（28 条既存 warnings 全为 `apiWithoutPath` / `undeclaredDependency`、1 条 `apiUndeclared`、34 条 suppressed，均在案）；本相位拓扑写面为零，不落 `archi_element` / `archi_relation`。explore §7 无开放项，无待决拓扑。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：Rust 取数器——glob 事实采集、模块解析 + 可达闭包、`declared_pub` 后提升、exports 展开 glob、Name 叶路径解析（原地升级）、owner 传播、`upgrade_reexported` 整段退役 | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内；不引入新依赖） | 无（既有 `Backend/Core/Archi.md` 在案，不在本相位更新） | 受影响操作（行为层）：`extract_crate` 的导出集与 `visibility` 结果（Name 叶按路径精确命中、glob 统一解析、按名升级退役）；无键名增删、无类型形状变化。接口定义（`.schema.json`）本相位不写——行为变化由实现相位落 |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Checks`、`Backend.Core.Orchestration`、`Backend.Core.Workflow` | 这三处的 `pub use`（21 个链式叶的 `checks/parser/mod.rs` 再导出、跨 crate 别名 `orchestration/state.rs:4`、`workflow/write` 14 条中间 `pub use`）是取数对象的**输入**，不是本变更的改动面；跨 crate 别名按「解析不到静默跳过」维持 |
| `Backend.Infra.ArchiRuntime`、`Backend.Infra.AgentRuntime`、`Backend.Infra.Exec`、`Backend.Infra.Store` | 根 `pub use` 的分布 crate 是取数对象（`infra/archi/src/lib.rs:20` 的 glob 是 infra 侧唯一 glob 输入）；本变更不改其代码、不改 schema 数据、不加 `ignore`、不回写基线表 |
| `Backend.Shell` | IPC 命令面 / 壳零改动（取数行为变化经既有判据面读数流出，无新命令、无 DTO 形状变化） |

## 验收标准

- **AC-1 glob 统一解析**：`pub use api_gen::*`（`#[path = "lib.i.rs"] mod api_gen;`）的完整段进 `GlobFact`；`pub use a::b::*` 按完整模块路径解析（不按 ident 名撞 `mod b`）、多段 / 嵌套 / 非根直接子模块的 glob 均生效；可达闭包由 `pub mod` 边与 glob 边（源可达 ∧ 非 test）共同构成并回写 `modules[*].reachable`；`declared_pub` 后提升只提 `pub` ∧ 非 test 的 `CrateOnly` 符号（`pub(crate)` 不提），`TraitInfo.visibility` 与继承方法同批刷新（在 `expand_inherited` 之前）；exports 展开 glob 含全 kind；显式（`direct` / 具名 `pub use`）压 glob；两条 glob 同名不同 index ⇒ 不登记（静默跳过零 panic）；`#[cfg(test)]` 的 glob 不喂生产面；glob 目标命中边界模块跳过；不做 lookup 递归回退。
- **AC-2 Name 叶路径解析（分叉 A）**：`resolve_aliases` 去掉 `renamed` 门槛；Name 叶命中不 push 符号——只登记 exports + 原地按三判定重设 `visibility`（`file` / `line` / `kind` / `params` / `returns` / `owner` 不动）；符号数不变（`validate` 恰 1 条 / `symbols.len() == 3` 等既有锚不破）；私有模块里的 `pub use` → `CrateOnly`；`#[cfg(test)]` → `TestOnly`；链式 Name 叶与经 glob 出线的目标（新建可解的 3 个链式叶：`drift::config::{CheckConfig, IgnoreRule}`、`drift::report::ArchiDriftKind`）可解；`pub use a::Sub;`（目标为 mod）静默跳过。
- **AC-3 退役与 owner 传播**：`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 参数）全仓零命中；`expand_inherited` 之后统一 owner 传播（`external_types` = `visibility == External ∧ kind != Function` 的符号名 → `owner ∈ external_types` 的符号 → `External`，幂等）；同名符号不再被全局误升。
- **AC-4 锚 / 测试 / spec 同批验证**：源码锚重数（`rust侧visibility值域三值且零unused` 抽掉两处 `External` 后重数；`wildcards.push` 锚随 glob 事实改；`syn::parse_file` 4 处、`file形参保持私有` 等不动）；会改语义的既有测试复核通过（`extract_crate的pub_use白名单升级` / `extract_crate的pub_use通配升格` / `pub_use通配升格只对通配前缀生效` / `模块表与use事实采集的可观察面` 的失准注释修正）；过渡期快照对拍：改动前后 49 元素语料的 `(name, kind, visibility, owner)` 集合逐元素 diff，差异只允许 ① 真链式再导出修好 ② 真同名误升修好 ③ 其余回改；`desktop-archi-api` spec 两处改写同批落档。
- **AC-5 判据面零改动与存量口径**：`api/check.rs` 零改动（`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`）；本变更不造 `apiMissing` error、不砍 `External`；存量报错（本变更引起的 `apiUndeclared` 名单涨跌 / 存量债）不进验收条件——不改 schema 数据、不加 `ignore`、不回写基线表；change `reports/` 读数照常留痕。
- **AC-6 架构模型零改动**：模型声明文件逐字不动（无新元素 / 无新边 / 无 `kind` 改动）；`archi_check` 不新增 errors / apiErrors / structuralErrors。
- **AC-7 版本纪律**：`packages/desktop/package.json` `version` 按 patch +1；`tauri.conf.json` 跟随（`"version": "../package.json"`）；`src-tauri/Cargo.toml` 的 crate 版本行不随动。

## 风险

- **分叉 A 的连带义务**：owner 传播必须在 `expand_inherited` 之后（继承默认方法那时才存在）、幂等；漏做或时机错会让 trait 默认方法 / impl 方法掉回 `CrateOnly` → `apiMissing` error。
- **存量判据读数变化（已决：不进验收条件）**：`apiUndeclared` 名单 / 存量债可能涨跌（3 个新链式叶升 `External`、同名误升回退）。桌面端更新后由架构 Agent 补数据面（schema `properties` 等）；本变更不改 schema 数据、不加 `ignore`、不回写基线表。change `reports/` 读数留痕供后续取用。
- **`pub use a::Sub;`（目标是 `mod`）**：`symbols` 里查不到 → 静默跳过，是设计留白（写入 spec，不猜）；若未来出现真实需求另行设计。
- **跨 crate 别名**：`orchestration/state.rs:4` `pub use workflow::state::RunEdgeKind as EdgeKind;` 跨 crate 解析失败静默跳过（既有行为，能力范围不变）；方向安全——漏解析只是少报 / 少升，不假红（`apiMissing` 只看存在性、`apiUndeclared` 只数 `External`）。
- **glob 冲突歧义**：两条 glob 带同名不同 index ⇒ 不登记（静默跳过）；后果是少一枚导出名而非报错。由 spec 锁定行为（零 panic、零 finding），不引入表结构表达歧义。
- **`declared_pub` 后提升的时机**：必须在可达闭包之后、`expand_inherited` 之前刷新 `TraitInfo.visibility` 快照；错过时机，继承方法的可见性会滞留旧值。
- **过渡期快照 diff 的判读**：逐元素 diff 需人工归三类；② 同名误升修好是预期内的「掉级」（`External → CrateOnly`），MUST NOT 当回归回改。
- **既有基线噪声非本变更引入**：`archi_check` 当前 28 warnings / 34 suppressed / 1 `apiUndeclared` 在案；本变更拓扑零改动，不顺手补历史边 / 资产债。
- **既有测试锚的失准**：`rust_test.rs:2219` 注释在 D1 后已与代码不符（explore §7.6），随本变更一并修正，不单独修。
- **未决项**：explore §7 无开放项；本变更无待决拓扑（拓扑定稿面为零改动）。
