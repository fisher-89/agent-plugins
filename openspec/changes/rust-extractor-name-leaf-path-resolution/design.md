# 设计: rust-extractor-name-leaf-path-resolution

> **输入**：`proposal.md`（范围 / 决策表 / AC-1…AC-7）+ `explore.md`（§0–§7 全部已决）+ 能力 delta `specs/desktop-archi-api/spec.md`（MODIFIED 一条「Rust 取数面的模块路径表与 reexport 别名物化」+ ADDED 一条「Rust 取数面的 glob 统一解析与导出展开」）。
> **本相位落盘**：本 change 的 `design.md` + `tasks.md`（仅此两件）。**零源码、零模型声明、零接口定义、零生成物、零模块文档改动**：`.dev-team/architecture/graph/model/*.toml` 逐字不动（零 `archi_element` / `archi_relation`）；`Archi.schema.json` 逐字不动（**契约面零增量**：`properties` 45 键 = 9 op + 36 类型导出、`$defs` 157 项零增删）；`lib.i.rs` 不重生成（源未变，本相位实测 `archi_contract(action = "generate")`：`written = []` / `conflicts = []` / `unchanged` 16 份）；`Archi.md` 零改动（已核对全文：文中「通配 / glob」两处只讲配置 exclude 的 glob 与 `globImport` 判据，与取数器 glob 无关；「再导出」段讲 `drift::report` 的 crate 根遮罩，本次语义不变）。
> **代码锚点已复核**（`archi_detail` / `archi_resolve` / 实测计数）：改动落 `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs`（1419 行）+ 同批既有断言随动 `rust_test.rs`（2279 行）；两文件 `archi_resolve` 均落 `Backend.Core.Archi`（via path，`matched = packages/desktop/src-tauri/crates/core/archi`，`owned = 2 / unowned = 0`）。

## 与 proposal 的对齐说明

| 项 | proposal | 模型 / 磁盘读数（实测） | 处置 |
|---|---|---|---|
| `### 涉及模块` | `Backend.Core.Archi`（修改；`path = ./packages/desktop/src-tauri/crates/core/archi/`；graph 沿用；doc 无；api 无键名增删） | `archi_detail`：`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`api = declared`、`Archi.schema.json` 在盘且非空（45 properties / 157 `$defs`）、`doc = 无（null）`、无子元素 | 一致，**零重分组**；入变更清单（模块组 `Backend.Core.Archi`） |
| `### 禁止修改模块`（8 组） | `Backend.Core.Checks` / `Orchestration` / `Workflow`、`Backend.Infra.AgentRuntime` / `ArchiRuntime` / `Exec` / `Store`、`Backend.Shell` | 经 `archi_detail` 覆盖范围翻译为文件（见 `### 禁止修改文件`） | **全部零改动**，不进变更清单；这些 crate 的 `pub use` 是取数对象的**输入**，不是改动面 |
| 拓扑零改动 | 不新建元素、不新增 / 改动边，不引入新依赖 | `archi_check` 当前：`status = warnings` / `passed = true` / `errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列全空；`warnings` 28（全 `undeclaredDependency`）/ `modelWarnings.apiWithoutPath` 6 / `suppressed` 34；apiFindings 75（`apiEntryMissing` 30 / `docMissing` 23 / `schemaMissing` 21 / `apiUndeclared` 1） | 本相位拓扑写面为零：零 `archi_element` / `archi_relation`；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`（AC-6） |
| 接口面口径 | api 列：「受影响操作（行为层）：`extract_crate` 的导出集与 `visibility` 结果；无键名增删、无类型形状变化。接口定义（`.schema.json`）本相位不写——行为变化由实现相位落」 | `Archi.schema.json` 的 `properties` 45 键 = 9 个只读 op（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）+ 36 个类型导出；**`extract_crate` / `extract_file` 不是接口键面上的 op**（`properties` 无同名 `x-function` 键、无同名 `$ref` 导出） | **契约面零增量**：`Archi.schema.json` / `lib.i.rs` 全程零 diff（本相位实测 `archi_contract(action = "generate")`：`written = []` / `conflicts = []` / `unchanged` 16 份）；改动全部落 **crate 内面（非契约面）**——「公共函数 / API」与「类型定义」两表只留契约面条目（本次为空），crate 内面条目移入独立小节「crate 内面改动（非契约面）」逐条登记并写明原因（不在 `properties` 导出面 ⇒ 协议无对应 op / 具名类型 ⇒ 无契约增量，**不是**「接口面留白 / 缺行」——协议在盘且非空） |
| 契约资产 | doc：无（不在本相位更新）；接口定义不写；模型声明零改动 | `Archi.md` 全文已读，无与本次行为变更冲突的表述（见文首）；`Archi.schema.json` 45 / 157 逐字不动；`02-backend-core.toml` 逐字不动 | 三件契约资产均零 diff（见「契约资产」表） |
| spec | AC-4：「`desktop-archi-api` spec 两处改写同批落档」 | delta `specs/desktop-archi-api/spec.md` 已在盘（requirement 相位产物：`## MODIFIED` 一条 + `## ADDED` 一条 + `## Module Contract`）；`openspec/specs/desktop-archi-api/spec.md:1142` 仍是 D1「Name 叶维持按名升格」旧口径 | 两处改写即本 delta；**归档时按 delta 合并进 `openspec/specs/`**；设计 / 实现批不手改主 spec |
| 存量读数 | 「28 条既存 warnings 全为 `apiWithoutPath` / `undeclaredDependency`、1 条 `apiUndeclared`、34 条 `suppressed`」 | 与 `reports/archi/20261221T0633307754232Z.json` 一致（28 为 `warnings` 的 `undeclaredDependency`，另有 `model.warnings.apiWithoutPath` 6）；apiFindings 明细见上 | 实现相位以本基线比对「不新增」；存量读数涨跌不进验收条件（AC-5，proposal 已决） |
| 版本基线 | AC-7：`package.json` patch +1 | `packages/desktop/package.json` `version = "0.8.0"`；`src-tauri/tauri.conf.json` = `"version": "../package.json"`；`src-tauri/Cargo.toml` 不随动 | 实现相位 `0.8.0` → `0.8.1` |

### 验收标准落点（AC-1–AC-7）

| AC | 落点（设计 / 文件 / 任务） |
|---|---|
| AC-1 glob 统一解析 | **DD1–DD5** + `api/extract/rust.rs`：`GlobFact { module, segments, in_test, public }`（`flatten_use_tree` 留完整 `stack`，`Collected.globs`）；`resolve_module`（整段模块路径、复用泛化后的 `normalized_bases`）；`ModEdge { parent, child, is_pub, in_test }` + 可达闭包（种子根；`pub mod` 边父可达 → 子可达，test 边不传染；glob 边源可达 ∧ 非 test → 目标出线）回写 `modules[*].reachable`；`declared_pub` 后提升（只提 `pub` ∧ 非 test 的 `CrateOnly`，`pub(crate)` 不提）+ `TraitInfo.visibility` 同批刷新（`expand_inherited` 之前）；exports 展开 glob（全 kind；显式压 glob；两 glob 同名不同 index 不登记；test glob 不喂生产面；边界目标跳过；不做 lookup 递归回退）。任务 Step 1–3 |
| AC-2 Name 叶路径解析（分叉 A） | **DD6** + `resolve_aliases`：去掉 `renamed` 门槛；Name 叶命中不 push——只 `exports.insert((fact.module, local), target_index)` + 原地 `resolved_visibility(in_test, public, reachable)` 重设 `symbols[target_index].visibility`（`file` / `line` / `kind` / `params` / `returns` / `owner` 不动）；符号数不变（`validate` 恰 1 条 / `symbols.len() == 3` 等既有锚不破）；私有模块里的 `pub use` → `CrateOnly`；`#[cfg(test)]` → `TestOnly`；链式 Name 叶经 exports 登记 + glob 展开接通（`drift::config::{CheckConfig, IgnoreRule}`、`drift::report::ArchiDriftKind` 等）；`pub use a::Sub;`（目标为 `mod`）静默跳过（设计留白，不猜） |
| AC-3 退役与 owner 传播 | **DD7 / DD8**：`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports`（连名字半边整函数）、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 参数与测试标签）全仓零命中；`expand_inherited` 之后统一 `propagate_owners`（`external_types` = `visibility == External ∧ kind != Function` 的符号名 → `owner ∈ external_types` → `External`，幂等）；同名符号不再被全局误升 |
| AC-4 锚 / 测试 / spec 同批验证 | **C5** + `rust_test.rs` 六条既有锚 / 既有测试随动（见变更清单）；**DD10** 过渡期快照对拍口径（49 元素语料 `(name, kind, visibility, owner)` 逐元素 diff，差异只允许 ①/② 两类）；delta spec 已在盘（两处改写），归档合并 |
| AC-5 判据面零改动与存量口径 | `api/check.rs` 零改动（`apiMissing` 只看 `visibility != TestOnly`、`apiUndeclared` 只数 `External`）；设计自检：后提升与 owner 传播**只升不降**（`CrateOnly → External` / 幂等设 `External`），Name 叶三判定可降级的形态在 49 元素语料快照对拍里逐条归 ②/③（DD10）——本变更不造 `apiMissing` error、不砍 `External`；不改 schema 数据、不加 `ignore`、不回写基线表；`reports/archi/` 读数留痕 |
| AC-6 架构模型零改动 | 模型声明文件逐字不动；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列空（任务 Step 7 复读） |
| AC-7 版本纪律 | `packages/desktop/package.json` `version` `0.8.0` → `0.8.1`（唯一改动键）；`tauri.conf.json` 跟随 `"../package.json"`（字节不变）；`src-tauri/Cargo.toml` crate 版本行不随动 |

## 架构组件 (Architecture Components)

| 组件 | 职责 | 文件位置 | 依赖 | 技术 |
|---|---|---|---|---|
| C1 glob 事实采集与模块解析 | `GlobFact` 留完整路径段落 `Collected.globs`；`resolve_module` 整段模块路径解析；`ModEdge` 补记 | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | `syn`（既有 AST 遍历）、`BTreeMap`（既有模块表）、`normalized_bases`（既有路径归一，参数泛化） | 纯 AST walk + 表查（零正则、零读盘新面、零新依赖） |
| C2 可达闭包与 `declared_pub` 后提升 | glob 边解析 → 可达闭包不动点 → 回写 `modules[*].reachable` → `declared_pub && CrateOnly` 后提升 → `TraitInfo.visibility` 同批刷新（`expand_inherited` 之前） | 同上 | C1 的 `modules` / `mod_edges` / `globs` / `declared_pub` / `traits` | 不动点循环（`Vec` / `BTreeSet` 有序容器） |
| C3 exports 展开 glob + Name 叶路径解析 | `resolve_aliases` 显式 exports 表 + `glob_claims` 侧表；glob 展开全 kind、显式压 glob、同名异 index 不登记；Name 叶命中只登记 exports + 原地三判定重设 `visibility`（不克隆） | 同上 | C2 回写的 `reachable`、C1 的 `glob_edges` | 多趟不动点 + `resolved` 防重（沿用既有骨架） |
| C4 owner 传播与退役 | `propagate_owners`（`expand_inherited` 之后统一跑，幂等）；`upgrade_reexported` / `reexported` / `collect_reexports` / `glob_types` / `collect_glob_types` / `wildcards` 整段退役；`rust.rs` 内失准 doc 同批改 | 同上 | 既有 `expand_inherited`、`ApiSymbol`（形状零改动） | 遍历 + 集合判（零新类型进线面） |
| C5 既有锚 / 既有语义测试随动 | `rust_test.rs` 六条既有锚 / 既有测试按新事实复核重冻（不新增用例，不设「测试单元」列） | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` | `include_str!("rust.rs")` 源码锚（既有形态） | 断言值重数 + 注释改口 |
| C6 版本纪律与收口 | `package.json` patch +1；49 元素快照对拍（DD10）；`archi_check` 复读与零改动核对 | `packages/desktop/package.json`；收口验证 | 既有 `extract_crate` 取数面 | JSON patch；本地临时对拍（脚本不入仓） |
| C7 契约资产零增量确认 | 接口定义 / 生成物 / 模块文档 / 模型声明逐字不动 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`、`.dev-team/architecture/models/Backend/Core/Archi.md`、`.dev-team/architecture/graph/model/02-backend-core.toml` | — | 零 diff 核对（`archi_check` 的 `artifacts` 三列） |

## 关键设计决策（DD）

| # | 决策 | 落点 |
|---|---|---|
| DD1 | **glob 事实采集**：`flatten_use_tree` 第四参由 `wildcards: &mut Vec<String>` 改为 `globs: &mut Vec<Vec<String>>`；`syn::UseTree::Glob(_)` 分支改为 `if !stack.is_empty() { globs.push(stack.clone()); }`（**完整路径段**，不再只留末段名）。`collect_use_facts` 的局部 `globs` 不再丢弃：逐段转 `GlobFact { module: module.to_owned(), segments, in_test: is_test, public: true }` 进 `Collected.globs: Vec<GlobFact>`（`is_test = in_test \|\| has_cfg_test(&item_use.attrs)`）。根 / 内联 / 文件模块都调 `collect_use_facts` ⇒ 全部进表；边界命中模块仍走 `collect_boundary_symbols`（不产 glob 事实）。`walk_modules` 删 `wildcards: &[String]` 形参与 `glob_exported` 变量、两处 `&[]` 递归实参取消：`inner_reachable = reachable && is_pub(&item_mod.vis)`（内联 / 文件两支同） | `api/extract/rust.rs` |
| DD2 | **模块解析**：`normalized_bases` 参数泛化为 `fn normalized_bases(module: &str, segments: &[String]) -> Option<Vec<(String, Vec<String>)>>`，语义逐字保持（`crate::` 截断到根、`self::` 当前模块、连续 `super::` 上弹（越界 `None`）、前导 `::` / 裸名「先当前模块、再 crate 根」两候选；`crate` / `self` 余段空 ⇒ `None` 原判保留——`pub use crate::*` 一类零余段形态静默跳过，方向安全）。新增 `fn resolve_module(modules: &BTreeMap<String, ModuleEntry>, start: &str, segments: &[String]) -> Option<String>`：`for (base, path) in normalized_bases(start, segments)?` → 候选键 = `if base.is_empty() { path.join("::") } else { format!("{base}::{}", path.join("::")) }` → `modules.contains_key(&candidate)` 首个命中即返。**整段都是模块路径**（不像 `module_and_name` 留末段当名字）；**只查 `modules`**（不回退 `boundary_symbols`——边界模块不在表 ⇒ 自然跳过，零 finding、零 panic） | 同上 |
| DD3 | **`ModEdge` + glob 边 + 可达闭包**：`struct ModEdge { parent: String, child: String, is_pub: bool, in_test: bool }`，`Collected.mod_edges: Vec<ModEdge>`——`walk_modules` 在内联 / 文件模块两支 `register_module` 之后补记（`parent = module_path`、`child = child_path`、`is_pub = is_pub(&item_mod.vis)`、`in_test = is_test`）；边界命中 / 定位失败 / 解析失败不进表也不记边。`struct GlobEdge { parent: String, child: String }`，`Collected.glob_edges: Vec<GlobEdge>`——`resolve_glob_reachability` 由 `Collected.globs` 解析产出：`fact.public && !fact.in_test` 才解析（**`#[cfg(test)]` 的 glob 不喂生产面**、不产边），`resolve_module` 命中即 push（解析不到 / 边界目标 ⇒ 跳过）。可达闭包（不动点）：种子 `""`（crate 根）；`ModEdge` 且 `is_pub && !in_test`：父可达 → 子可达；`GlobEdge`：源（`parent`）可达 → 目标（`child`）可达（「公开面出线」）；直到没有新增；回写 `for (module, entry) in &mut collected.modules { entry.reachable = reachable.contains(module); }`。调用点：`walk_modules` 之后、`resolve_aliases` 之前（`resolve_aliases` 的 `module.map_or(fact.reachable, \|e\| e.reachable)` 读它） | 同上 |
| DD4 | **`declared_pub` 后提升 + `TraitInfo` 刷新**：`walk_items` 增形参 `module: &str`（当前逻辑模块路径）：`extract_file` / crate 根传 `""`，`walk_modules` 两处传 `&child_path`，`collect_boundary_symbols` 传 `module_path`（其私有 `Collected` 只取 `symbols`，`declared_pub` 不被消费）。`Collected.declared_pub: Vec<(usize, String)>`（声明序）——walk 时逐符号按「声明 `pub`（`is_pub(vis)`）∧ 非 test（`!in_test`；impl 方法用 `method_test`）」登记 `(符号下标, 模块)`：`push_type`（struct / enum / trait）与自由 fn、inherent impl 方法（`trait_name.is_none()` 经 `function_symbol` 入表者）；**trait impl 方法**（`trait_method_symbol` 无可见性限定词）与 **trait 自身方法**（`record_trait` 入表者）不登记——前者出线走 impl 类型的 owner 传播，后者走 trait 符号（trait 是 `direct`，本就被后提升）+ owner 传播。`push_type` 返回 `Option<usize>`（入表下标；私有 / `pub(super)` 等 `visibility_of` 为 `None` 时 `None`），`Item::Trait` 分支仅在 `Some(index)` 时调 `record_trait(item_trait, index, …)`，`TraitInfo` 增 `symbol_index: usize`。后提升（在 `resolve_glob_reachability` 内）：对每个 `(index, module) ∈ declared_pub`，若 `modules.get(module).is_some_and(\|e\| e.reachable)` 且 `symbols[index].visibility == Visibility::CrateOnly` ⇒ 置 `Visibility::External`（`pub(crate)` 在 `declared_pub` 外；`TestOnly` 天然不命中——`declared_pub` 已排 test）。随后、`expand_inherited` 之前刷新快照：`for info in &mut collected.traits { info.visibility = collected.symbols[info.symbol_index].visibility; }`（`expand_trait_supertraits` 的 `inherited.visibility = info.visibility` 因此同批拿到新值） | 同上 |
| DD5 | **exports 展开 glob**：`resolve_aliases` 内 `exports: BTreeMap<(String, String), usize>` 保持「显式表」（初值 = 各模块 `direct` 里 `owner == None` 的符号；fact 命中登记沿用 `insert`）；新增侧表 `glob_claims: BTreeMap<(String, String), GlobClaim>`，`enum GlobClaim { Unique(usize), Conflict }`。不动点每轮次序：① **先** glob 展开——对每条 `GlobEdge { parent, child }`，取 `child` 的当前可用导出名（`exports` 里 `module == child` 的键 ∪ `glob_claims` 里 `module == child` 且 `Unique` 的键；**全 kind**，不按 `symbol.kind` 过滤），逐名写 `parent` 的 `glob_claims`：`exports` 已有 `(parent, name)` ⇒ 跳过（**显式（`direct` / 具名 `pub use`）压 glob**，`or_insert` 语义）；侧表空 ⇒ `Unique(index)`；同 index ⇒ 无变化；不同 index ⇒ 覆写成 `Conflict`（**两条 glob 同名不同 index ⇒ 不登记**，lookup 视为未命中，零 panic、零 finding）；② **后** facts 解析（现状 + DD6）。不动点以「任一步有新增 / 变化」判 `progressed`；`progressed == false` 收敛。lookup 顺序：显式 `exports` → `glob_claims` 的 `Unique`（`Conflict` 视为未命中）→ `boundary_symbols` 同键回退；**不做 lookup 递归回退**（`lookup_alias_target` 不改递归形态，只在两种表上各查一次）。`#[cfg(test)]` 的 glob 在 DD3 已不产边 ⇒ 不进闭包也不展开；边界目标无 glob 边 ⇒ 跳过 | 同上 |
| DD6 | **Name 叶入 resolve（分叉 A）**：`resolve_aliases` 去掉 `if !fact.renamed` 门槛（`resolved: BTreeSet<usize>` 防重留）。新增 `enum AliasTarget { Indexed(usize), Boundary(ApiSymbol) }`，`lookup_alias_target(collected, exports, glob_claims, fact) -> Option<AliasTarget>`：exports 命中 ⇒ `Indexed`；`glob_claims` 的 `Unique` 命中 ⇒ `Indexed`；`boundary_symbols` 命中 ⇒ `Boundary(symbol.clone())`。三判定抽单点 `fn resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility`（`if in_test { TestOnly } else if public && reachable { External } else { CrateOnly }`；原 `resolve_aliases` 的三处 `Visibility::*` 字面量原位搬进单点），Rename 臂与 Name 臂共用。每轮 fact（`in_test = fact.in_test \|\| module.in_test`、`reachable = module.map_or(fact.reachable, \|e\| e.reachable)` 保持现状）：`renamed == true` ⇒ 取目标符号（`Indexed(i)` → `collected.symbols[i].clone()`；`Boundary(s)` → `s`）走既有克隆流程（`name = local`、`owner = None`、`visibility = resolved_visibility(...)`、push、`exports.insert`、`resolved`）；`renamed == false` ⇒ **不 push 符号**：仅 `AliasTarget::Indexed(index)` 可解——`exports.insert((fact.module.clone(), fact.local.clone()), index)` + `collected.symbols[index].visibility = resolved_visibility(in_test, fact.public, reachable)`（`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处不动）+ `resolved.insert(position)`；`AliasTarget::Boundary(_)`（边界符号无 `symbols` 下标可改）⇒ 静默跳过（记 `resolved`，不重试、不并入父导出集）。目标为 `mod`（`pub use a::Sub;`）：`mod` 不在 `exports` / `glob_claims` / `symbols` ⇒ lookup `None` ⇒ 静默跳过（**设计留白，不猜**） | 同上 |
| DD7 | **owner 传播**：新增 `fn propagate_owners(symbols: &mut [ApiSymbol])`：`external_types: BTreeSet<String>` = `symbols` 中 `visibility == Visibility::External && kind != ApiSymbolKind::Function` 的 `name` 集合；然后凡 `symbol.owner` 命中 `external_types` ⇒ `symbol.visibility = Visibility::External`。幂等（多条 fact 指向同一 index 重复设 `External` 无害）。调用点：`extract_crate` 与 `extract_file` 的 `expand_inherited` 之后**统一跑一遍**（继承默认方法 / supertrait 方法此时才存在）；接替 `upgrade_reexported` 的 owner 臂 | 同上 |
| DD8 | **退役清单与同批文案**：删除 `upgrade_reexported`（全文）；`extract_crate` 的 `reexported` / `wildcards` 局部、`collect_reexports` 调用、`glob_types` 合并循环；`collect_reexports` 函数（名字半边 + 通配半边整函数退场）；`Collected.glob_types` 与 `collect_glob_types`；`walk_modules` 的 `wildcards` 形参 / `glob_exported`；`collect_use_facts` / `flatten_use_tree` 的 `wildcards` 局部与形参。同批改 `rust.rs` 内文案：模块头 doc（删「已知近似：通配升格只认 crate 根一层…」段与「通配前缀参与升格」句，改写为 glob 统一解析口径；`visibility` 判据段改「经 `pub mod` 链或 glob 边出线可达」）；`extract_crate` 注释（升格只走 `upgrade_reexported` 一处 → 新管线 `resolve_glob_reachability → resolve_aliases → expand_inherited → propagate_owners`）；`trait_method_symbol` doc 的 `[upgrade_reexported]` 引用 → 「解析到的下标原地升级 + [`propagate_owners`] 的 owner 传播」；`walk_modules` doc 的 `wildcards` 段删；`flatten_use_tree` doc 的 `UseTree::Glob` 段改「留完整 `stack` 段进 `GlobFact`」；`UseFact.renamed` doc 改「`Rename` 叶克隆物化、`Name` 叶原地升级（不克隆）」；`Collected` / `ModuleEntry` 字段 doc 随动 | 同上 |
| DD9 | **管线与入口接线（顺序不可换）**：`extract_crate` = `walk_items(root, "", reachable=true, …, descend_inline=false)` → `register_module("")` → `collect_use_facts(root, "")` → `walk_modules(…, module_path="")` → **`resolve_glob_reachability(&mut collected)`** → `resolve_aliases(&mut collected)` → `expand_inherited(&mut collected)` → **`propagate_owners(&mut collected.symbols)`**。`extract_file` = `walk_items(…, module = "")` → `register_module("")` → `collect_use_facts` → **不调 `resolve_glob_reachability`**（无 `walk_modules` ⇒ 无模块树 / 无边；`walk_items(descend_inline=true)` 内联体 `reachable` 在 walk 时已按 `reachable && is_pub` 判；跑后提升会把私有内联 `mod` 的 `pub` 符号按根可达误提 ⇒ MUST NOT 调）→ `resolve_aliases`（`glob_edges` 空 ⇒ glob 展开空转）→ `expand_inherited` → `propagate_owners`。约束：`resolve_glob_reachability` 必须早于 `resolve_aliases`（后者读回写后的 `reachable` 做三判定）且早于 `expand_inherited`（`TraitInfo.visibility` 刷新先行）；`propagate_owners` 必须晚于 `expand_inherited` | 同上 |
| DD10 | **过渡期快照对拍（DD10，AC-4 / AC-5）**：改动前用当前 `extract_crate` 对 49 个有入口元素（模型 `elements` 里 `entry` 可用的元素）逐元素提取 `(name, kind, visibility, owner)` 集合留快照；改动后同语料再跑逐元素 diff；每条差异归三类：**① 真链式再导出修好**（链式 Name 叶目标 `CrateOnly → External`；经 glob 展开新解析出的 Rename 别名克隆符号，如 `dto::DiagnosticKind ← ArchiDiagnosticKind`、`drift::report::Report ← ArchiDriftReport`）；**② 真同名误升修好**（旧 `upgrade_reexported` 按全局名误伤者的 `External → CrateOnly` 掉级，是修正不是回归，MUST NOT 当回归回改）；**③ 其余 → 回改实现**。自检口径：后提升只升不降；Name 叶三判定的潜在降级面（不可达模块里的 Name 叶指向公共符号）若在快照出现即归 ③ 处理。对拍用临时脚本 / 临时用例（不入仓，不新增产品代码）；测试相位的正式用例另立 | 收口验证（任务 Step 7） |

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**。路径均为 repo 相对；`### 模块 <FQN>` 的字段取 `archi_detail` 读数（`入口` / `覆盖`）与单值四态 `修改意图`；`*_test.rs` 是文件范围登记的一部分——**既有断言**的机械随动写进所在模块的文件表（不新增用例），**新增用例**归独立测试相位、本清单不列。不含任何「测试单元」列。
> **边界四态**：模块分组（`Backend.Core.Archi`）= 实现相位要改的文件；`### 无归属` = 不属任何模块分组的文件；`### 禁止修改文件` = proposal 禁令经覆盖范围翻译的文件（全部零改动）；`### 公共函数 / API` 与 `### 类型定义` = 契约面（接口协议 `properties` 导出面）的跨组签名 / 类型汇总表（本次为空）；`### crate 内面改动（非契约面）` = 协议无对应 op / 具名类型的 crate 内面条目（按无契约增量口径移出契约两表，原因见该节）。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry.path` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`修改行为`（Rust 取数器精度升级：Name 叶路径解析原地升级、glob 统一解析、按名升级退役、owner 传播迁移；**公开签名零变化、契约面零增量**——`Archi.schema.json` / `lib.i.rs` 逐字不动）
- **接口面**：**契约面零增量**——接口定义 `Archi.schema.json` 在盘且非空（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项），本次零新 op、零 `$defs` 增删 / 形状变化（逐字不动）；改动全部落在 **crate 内面（非 `properties` 导出面）**，逐条见「crate 内面改动（非契约面）」

**新增文件**

<!-- 本模块零新增源文件：全部改动落在既有 `api/extract/rust.rs` 与同批随动的 `api/extract/rust_test.rs` 内；拓扑零改动、无新模块。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | ① **采集面（DD1）**：`flatten_use_tree` 第四参 `wildcards: &mut Vec<String>` → `globs: &mut Vec<Vec<String>>`，`UseTree::Glob` 分支记完整 `stack`（`globs.push(stack.clone())`）；新增 `struct GlobFact { module: String, segments: Vec<String>, in_test: bool, public: bool }` 与 `Collected.globs: Vec<GlobFact>`；`collect_use_facts` 产 `GlobFact`（`in_test = is_test`、`public: true`）；`walk_modules` 删 `wildcards` 形参 / `glob_exported` / 两处 `&[]` 实参，`inner_reachable = reachable && is_pub(&item_mod.vis)`。② **模块解析与边（DD2 / DD3）**：`normalized_bases` 参数泛化为 `(module: &str, segments: &[String])`；新增 `fn resolve_module(modules: &BTreeMap<String, ModuleEntry>, start: &str, segments: &[String]) -> Option<String>`；新增 `struct ModEdge { parent: String, child: String, is_pub: bool, in_test: bool }` / `struct GlobEdge { parent: String, child: String }` 与 `Collected.mod_edges` / `Collected.glob_edges`；`walk_modules` 登记 `ModEdge`（内联 / 文件两支）。③ **可达闭包与后提升（DD3 / DD4）**：新增 `fn resolve_glob_reachability(collected: &mut Collected)`（解析 glob 边（`public && !in_test`）→ 闭包（`ModEdge` `is_pub && !in_test` + `GlobEdge`，种子 `""`）→ 回写 `modules[*].reachable` → `declared_pub` 后提升（`reachable` 模块里 `declared_pub && CrateOnly → External`）→ 刷新 `TraitInfo.visibility`）；`walk_items` 增形参 `module: &str`，`push_type` 返回 `Option<usize>`，`record_trait` 记 `TraitInfo.symbol_index: usize`，新增 `Collected.declared_pub: Vec<(usize, String)>` 并在 walk 五类入表点登记（struct / enum / trait / 自由 fn / inherent impl 方法；trait impl 方法与 trait 方法不记）。④ **exports 展开 glob（DD5）**：`resolve_aliases` 新增侧表 `glob_claims: BTreeMap<(String, String), GlobClaim>`（`enum GlobClaim { Unique(usize), Conflict }`）；每轮先 glob 展开（全 kind、显式压 glob、同 index 幂等、异 index → `Conflict` 不登记）后 facts 解析；`lookup_alias_target` 增 `glob_claims` 参数并改返回 `Option<AliasTarget>`（查表序：显式 exports → glob `Unique` → `boundary_symbols`；不做递归回退）。⑤ **Name 叶路径解析（DD6）**：`resolve_aliases` 去 `!fact.renamed` 门槛；新增 `enum AliasTarget { Indexed(usize), Boundary(ApiSymbol) }` 与 `fn resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility`（三判定单点，Rename / Name 共用）；Name 叶命中 `Indexed` 只 `exports.insert` + 原地重设 `symbols[index].visibility`，不 push；`Boundary` 命中静默跳过；目标为 `mod` 自然 lookup `None` 静默跳过。⑥ **owner 传播与退役（DD7 / DD8）**：新增 `fn propagate_owners(symbols: &mut [ApiSymbol])`（`expand_inherited` 之后统一跑，`external_types = External ∧ kind != Function` → `owner` 命中即 `External`）；删 `upgrade_reexported` / `reexported` / `collect_reexports` / `Collected.glob_types` / `collect_glob_types` / `wildcards`（含局部与形参）；`extract_crate` / `extract_file` 按 DD9 接线（`extract_file` 不调 `resolve_glob_reachability`）；同批改模块头 doc、`extract_crate` 注释、`trait_method_symbol` doc、`walk_modules` / `flatten_use_tree` / `UseFact.renamed` / `Collected` 字段 doc 的失准表述 | C1–C4；DD1–DD9；AC-1 / AC-2 / AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` | **同批随动（既有断言 / 既有测试复核，不新增用例）**：① `rust侧visibility值域三值且零unused`：三值合计按实测重冻（本设计预期合计 **20 不变**——`External` 6 / `CrateOnly` 5 / `TestOnly` 9：退休 `upgrade_reexported` −2 `External`、`declared_pub` 后提升 +1、owner 传播 +1、三判定搬 `resolved_visibility` 原位不增减；注释的产出点分组说明同步改口）；② `rust侧走ast不截行且零正则`：`syn::parse_file` 4 处复核不变（无新 parse 点）；③ `file形参保持私有`：`file: file.to_owned()` 2 处 / `fn walk_items(` 1 / `fn function_symbol(` 1 与四条 `pub fn` 禁词复核不变；④ `extract_crate补两处取数面后基线不漂移`：`UseTree::Glob` 分支锚 `wildcards.push` 随 glob 事实改（改指新分支内记录完整段的动作，如 `glob_branch.contains("globs.push")` / `stack.clone()`，按实现定形），文案改「分支内记完整 `stack` 段」；⑤ 会改语义的既有测试复核通过（断言不动、注释改口）：`extract_crate的pub_use白名单升级`（Name 叶原地升级 + owner 传播仍出 `Runner` / `run` 双 `External`）、`extract_crate的pub_use通配升格`（`symbols.len() == 3` 与 `External` / `CrateOnly` 分布不变）、`pub_use通配升格只对通配前缀生效`（三组断言不变；`TempDir::new("crate-two-wildcards")` 标签更名以免 `wildcards` 子串残留，AC-3 全仓零命中）、`模块表与use事实采集的可观察面`（失准注释「`Name` 叶不产 `UseFact`」改为「Name 叶走路径解析但不克隆符号：`validate` 恰 1 条、原地 External」；`validates == 1` / `flow_run` 断言不变） | C5；DD10；AC-3 / AC-4 |

<!-- 公共函数 / API：本模块本次零契约面公共函数增量——接口定义在盘且非空（9 op / 36 类型导出 / 157 $defs / 45 properties），本变更零键名增删、零签名 / 类型变化（契约面零增量）。表内为空；crate 内面条目见「crate 内面改动（非契约面）」。 -->

**公共函数 / API**

| 标识符 | 所在文件 | 新增 / 修改 | 完整签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| —（空） | — | — | — | 本变更零契约面（`properties` 导出面）公共函数新增 / 修改：9 个只读 op 逐字不变，改动全在 crate 内面（见下节） | 契约面零增量（`Archi.schema.json` 逐字不动） |

<!-- 类型定义：本模块本次零契约面类型增量——Archi.schema.json 的 $defs 157 项零增删、零形状变化。表内为空；crate 内面类型见「crate 内面改动（非契约面）」。 -->

**类型定义**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| —（空） | — | — | 本变更零契约面类型新增 / 修改（`ApiSymbol` / `Visibility` / `ApiSymbolKind` 等既有 `$defs` 类型形状逐字不变） | 契约面零增量 |

### crate 内面改动（非契约面）

> **为何不入「公共函数 / API」与「类型定义」两表（原因）**：模型的「公共面」只看接口定义的 `properties` 键（`properties` 的键就是唯一导出面）。`Backend.Core.Archi` 的接口定义 `Archi.schema.json` 在盘、可解析且非空（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项）——本变更**契约面零增量**（零新 op、零新 `$defs`、零签名 / 类型变化，协议逐字不动）。下列条目的改动只发生在 **crate 内面**：既不是 `x-function` op，也不是 `properties.<k>` 导出的 `$defs` 具名类型 ⇒ 协议里没有可对齐的 op / 具名类型 ⇒ 按无契约增量口径从契约两表移出、在此登记。这是「契约面零增量」，**不是**「接口面留白 / 无可用契约」——协议在盘且非空。

**crate 内面函数（`pub` 且不在 `properties` 导出面）**

| 标识符 | 所在文件 | 改动 | 签名 | 说明 |
|---|---|---|---|---|
| `extract_crate` | `.../api/extract/rust.rs` | 修改（行为；签名不变） | `pub fn extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol>` | 管线按 DD9：`walk_items(root, module="")` → `register_module("")` → `collect_use_facts(root)` → `walk_modules` → `resolve_glob_reachability` → `resolve_aliases` → `expand_inherited` → `propagate_owners`；`collect_reexports` / `reexported` / `glob_types` / `upgrade_reexported` 全退场（DD8） |
| `extract_file` | 同上 | 修改（行为；签名不变） | `pub fn extract_file(file: &str, source: &str, crate_name: &str) -> Vec<ApiSymbol>` | `walk_items(descend_inline=true, module="")` → `register_module("")` → `collect_use_facts` → `resolve_aliases` → `expand_inherited` → `propagate_owners`；**不调** `resolve_glob_reachability`（DD9） |

**crate 内面函数（私有接线面；登记落位与签名，防实现分叉）**

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 |
|---|---|---|---|---|
| `resolve_glob_reachability` | `.../api/extract/rust.rs` | 新增（私有） | `fn resolve_glob_reachability(collected: &mut Collected)` | DD3 / DD4：解析 glob 边（`public && !in_test`）→ 闭包不动点（`ModEdge` `is_pub && !in_test` + `GlobEdge`，种子 `""`）→ 回写 `modules[*].reachable` → `declared_pub` 后提升 → 刷新 `TraitInfo.visibility` |
| `resolve_module` | 同上 | 新增（私有） | `fn resolve_module(modules: &BTreeMap<String, ModuleEntry>, start: &str, segments: &[String]) -> Option<String>` | DD2：整段模块路径 → `modules` 键；只查 `modules`（边界模块自然跳过），首个命中即返，否则 `None` |
| `normalized_bases` | 同上 | 修改（私有；参数泛化、语义不变） | `fn normalized_bases(module: &str, segments: &[String]) -> Option<Vec<(String, Vec<String>)>>` | DD2：`lookup_alias_target` 传 `(fact.module, &fact.segments)`，`resolve_module` 传 `(start, segments)`（不再依赖 `UseFact`） |
| `propagate_owners` | 同上 | 新增（私有） | `fn propagate_owners(symbols: &mut [ApiSymbol])` | DD7：`external_types` = `External ∧ kind != Function` 的符号名集合；`owner ∈ external_types` → `External`（幂等） |
| `resolved_visibility` | 同上 | 新增（私有） | `fn resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility` | DD6：三判定单点（`in_test → TestOnly`；`public && reachable → External`；其余 `CrateOnly`），Rename / Name 两臂共用 |
| `resolve_aliases` | 同上 | 修改（私有；签名不变） | `fn resolve_aliases(collected: &mut Collected)` | DD5 / DD6：去 `renamed` 门槛；exports 侧表 `glob_claims` 展开 glob；Name 叶命中只登记 exports + 原地重设 `visibility`（不 push）；`resolved` 防重与多趟不动点保留 |
| `lookup_alias_target` | 同上 | 修改（私有；返回类型与方法面变化） | `fn lookup_alias_target(collected: &Collected, exports: &BTreeMap<(String, String), usize>, glob_claims: &BTreeMap<(String, String), GlobClaim>, fact: &UseFact) -> Option<AliasTarget>` | DD5 / DD6：查表序 显式 exports → glob `Unique`（`Conflict` 未命中）→ `boundary_symbols`；不做递归回退 |
| `walk_items` | 同上 | 修改（私有；增 `module: &str`） | `fn walk_items(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, file: &str, descend_inline: bool, collected: &mut Collected)` | DD4：登记 `declared_pub`（下标, 模块）；`extract_file` / crate 根传 `""`，`walk_modules` 两处传 `&child_path`；`fn walk_items(` 定义仍恰 1 处（`file形参保持私有` 锚） |
| `push_type` | 同上 | 修改（私有；返回 `Option<usize>`） | `fn push_type(vis: &syn::Visibility, ident: &syn::Ident, span: Span, kind: ApiSymbolKind, reachable: bool, in_test: bool, file: &str, out: &mut Vec<ApiSymbol>) -> Option<usize>` | DD4：入表下标供 `declared_pub` 登记与 `record_trait` 的 `symbol_index` |
| `record_trait` | 同上 | 修改（私有；增 `symbol_index`） | `fn record_trait(item_trait: &syn::ItemTrait, symbol_index: usize, reachable: bool, in_test: bool, file: &str, collected: &mut Collected)` | DD4：`TraitInfo` 记 `symbol_index: usize`（trait 符号下标），后提升后据此刷新 `visibility` |
| `walk_modules` | 同上 | 修改（私有；删 `wildcards: &[String]`） | `fn walk_modules(items: &[syn::Item], root: &Path, directory: &str, file: &str, reachable: bool, in_test: bool, boundaries: &[String], module_path: &str, collected: &mut Collected)` | DD1 / DD3：glob 不再按 ident 名撞；登记 `ModEdge`（内联 / 文件两支） |
| `collect_use_facts` | 同上 | 修改（私有；签名不变，行为扩 glob 事实） | `fn collect_use_facts(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, collected: &mut Collected)` | DD1：局部 `globs` 逐条转 `GlobFact` 进 `Collected.globs` |
| `flatten_use_tree` | 同上 | 修改（私有；第四参改 `globs: &mut Vec<Vec<String>>`） | `fn flatten_use_tree(tree: &syn::UseTree, stack: &mut Vec<String>, leaves: &mut Vec<UseLeaf>, globs: &mut Vec<Vec<String>>)` | DD1：`Glob` 分支记完整 `stack` 段（`stack` 非空才收） |
| `upgrade_reexported` / `collect_reexports` / `collect_glob_types` | 同上 | 删除（私有） | — | DD8：按名升级与 glob 名字面整段退役（全仓零命中）；owner 传播由 `propagate_owners` 接替 |

**crate 内面类型（私有）**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 |
|---|---|---|---|
| `GlobFact` | `.../api/extract/rust.rs` | 新增（私有） | `struct GlobFact { module: String, segments: Vec<String>, in_test: bool, public: bool }`——一条 `pub use x::*` 事实（完整路径段，不再只留末段名） |
| `ModEdge` | 同上 | 新增（私有） | `struct ModEdge { parent: String, child: String, is_pub: bool, in_test: bool }`——`walk_modules` 补记的父子模块边 |
| `GlobEdge` | 同上 | 新增（私有） | `struct GlobEdge { parent: String, child: String }`——已解析的 glob 边（`in_test` glob 不产边；解析不到 / 边界目标无此边） |
| `GlobClaim` | 同上 | 新增（私有） | `enum GlobClaim { Unique(usize), Conflict }`——exports 侧表值：唯一声明 / 两 glob 同名不同 index 的冲突（`Conflict` 不登记、lookup 未命中） |
| `AliasTarget` | 同上 | 新增（私有） | `enum AliasTarget { Indexed(usize), Boundary(ApiSymbol) }`——别名解析命中目标（`symbols` 下标 / 边界名字表符号） |
| `Collected` | 同上 | 修改（私有） | 增 `globs: Vec<GlobFact>` / `mod_edges: Vec<ModEdge>` / `glob_edges: Vec<GlobEdge>` / `declared_pub: Vec<(usize, String)>`；删 `glob_types: Vec<String>`；`symbols` / `traits` / `impls` / `modules` / `use_facts` / `boundary_symbols` 留 |
| `TraitInfo` | 同上 | 修改（私有） | 增 `symbol_index: usize`（trait 符号下标；后提升后刷新 `visibility` 快照） |
| `ModuleEntry` / `UseFact` | 同上 | 修改（私有；字段零增删，doc 随动） | `ModuleEntry.reachable` 由闭包回写；`UseFact.renamed` doc 改「`Rename` 叶克隆物化、`Name` 叶原地升级」 |

**契约资产**

| 资产 | 路径 | 新增 / 修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零改动** | `properties` 45 键（9 op + 36 类型导出）/ `$defs` 157 项逐字不动（契约面零增量；AC-5 / 行为变化不经 schema 键面流出） |
| 生成物 | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **零改动**（不重生成） | 源未变 ⇒ `archi_contract(action = "generate")` 幂等零写；MUST NOT 手改 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi.md` | **零改动** | 全文已核对：无与本次取数器行为变更冲突的表述（「通配 / glob」两处只讲配置 exclude 与 `globImport` 判据；「再导出」段讲 `drift::report` 的 crate 根遮罩，语义不变）；proposal `doc` 列明写不在本相位更新 |
| 模型声明 | `.dev-team/architecture/graph/model/02-backend-core.toml` | **零改动** | 拓扑零改动（无新元素 / 无新边 / 无 `kind` 改动；`archi_element` / `archi_relation` 零调用） |
| spec（delta） | `openspec/changes/rust-extractor-name-leaf-path-resolution/specs/desktop-archi-api/spec.md` | 已在盘（requirement 相位产物） | 两处改写（MODIFIED「Rust 取数面的模块路径表与 reexport 别名物化」+ ADDED「Rust 取数面的 glob 统一解析与导出展开」）；归档时合并进 `openspec/specs/desktop-archi-api/spec.md`；设计 / 实现批不手改主 spec |

<!-- 配置：本变更不涉及配置键——`src-tauri/crates/core/config/config.schema.json`（KNOWN_KEYS / TestFramework）与工作区配置零改动，`.dev-team/architecture/config.json`（ignore / exclude）零改动。 -->

### 无归属

| 路径 | 原因 | 本批动作 |
|---|---|---|
| `packages/desktop/package.json` | 不在任何元素的 `path` 覆盖内（`Desktop` 只覆盖 `src/`；`packages/desktop` 根无主） | 实现相位改 `version` patch +1（`0.8.0` → `0.8.1`，唯一改动键，C6）；`tauri.conf.json` 跟随（字节不变）、`src-tauri/Cargo.toml` 版本行不随动 |
| `openspec/specs/desktop-archi-api/spec.md` | 能力基线（`openspec/specs/**` 不在任何元素覆盖内） | **本批不动**：归档时按 delta 合并（AC-4 的「spec 两处改写」由 change 内 delta 承载） |
| `openspec/changes/rust-extractor-name-leaf-path-resolution/**` | change 自己的文稿（默认 `exclude: openspec/**`） | 只读 / 本设计产物（`design.md` / `tasks.md`）；`reports/archi/*.json` 读数照常留痕（AC-5） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（**全部零改动**；确需改动走「待决问题」裁决，MUST NOT 静默纳入变更清单）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Core.Checks` | `./packages/desktop/src-tauri/crates/core/checks/` | 该目录下全部 61 个文件（含 `src/parser/mod.rs` 的 5 条再导出 `pub use coverage::…` / `js::…` / `junit::…`——取数对象的**输入**，不是改动面） |
| `Backend.Core.Orchestration` | `./packages/desktop/src-tauri/crates/core/orchestration/` | 该目录下全部 31 个文件（含 `src/state.rs:4` 的跨 crate 别名 `pub use workflow::state::RunEdgeKind as EdgeKind;`——跨 crate 别名维持「解析不到静默跳过」） |
| `Backend.Core.Workflow` | `./packages/desktop/src-tauri/crates/core/workflow/` | 该目录下全部 77 个文件（含 `src/write/mod.rs` 的 14 条中间 `pub use`、`src/queries/mod.rs` / `src/artifacts/mod.rs` / `src/model/mod.rs` 等链式输入） |
| `Backend.Infra.AgentRuntime` | `./packages/desktop/src-tauri/crates/infra/agent/` | 该目录下全部 83 个文件（含 `src/archi-knowledge.md`——零改动） |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 该目录下全部 10 个文件（含 `src/lib.rs:20` 的 `pub use api_gen::*;`——infra 侧唯一 glob 输入；不改其代码、不改 schema 数据、不加 `ignore`、不回写基线表） |
| `Backend.Infra.Exec` | `./packages/desktop/src-tauri/crates/infra/exec/` | 该目录下全部 17 个文件 |
| `Backend.Infra.Store` | `./packages/desktop/src-tauri/crates/infra/store/` | 该目录下全部 18 个文件 |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | 该目录下全部 51 个文件（IPC 命令面 / 壳零改动：无新命令、无 DTO 形状变化） |

## 数据模型 (Data Model)

**零持久化改动**（无库表 / 无文件格式变化；无 `config.json` 变更）。本变更改变的是 Rust 取数器**进程内的模块 / 导出事实数据**与**符号 `visibility` 的取值分布**：

### `Collected` 累加面（`api/extract/rust.rs`，进程内私有）

| 字段 | 变更 | 语义 |
|---|---|---|
| `globs: Vec<GlobFact>` | 新增 | 所有模块（根 / 内联 / 文件）的 `pub use x::*` 事实；`GlobFact { module, segments, in_test, public }`——`segments` 为**完整**路径段（含 `crate` / `self` / `super` 前缀段） |
| `mod_edges: Vec<ModEdge>` | 新增 | 模块父子边（内联 / 文件两支登记）：`is_pub` = `pub mod` 声明，`in_test` = `#[cfg(test)]` 子树 |
| `glob_edges: Vec<GlobEdge>` | 新增 | `resolve_glob_reachability` 解析出的生产 glob 边（源模块 → 目标模块）；`in_test` glob 与解析不到 / 边界目标不产边 |
| `declared_pub: Vec<(usize, String)>` | 新增 | 声明 `pub` ∧ 非 test 的符号下标 + 所在模块路径（`declared_pub` 后提升的唯一依据） |
| `glob_types: Vec<String>` | **删除** | 旧「glob 名字面（仅非 Function）」近似退场（DD8） |
| `modules` / `use_facts` / `traits` / `impls` / `boundary_symbols` / `symbols` | 留（`TraitInfo` 增 `symbol_index: usize`） | 模块表 / `use` 事实 / trait 继承事实 / 边界名字表 / 符号集 |

### 符号 `visibility` 判定与迁移

| 触发 | 结果 | 备注 |
|---|---|---|
| walk 时 `visibility_of(vis, reachable, in_test)` | `pub` ∧ 链可达（walk 时）→ `External`；`pub` 不可达 → `CrateOnly`；`pub(crate)` → `CrateOnly`；`#[cfg(test)]` ∧ `pub` → `TestOnly`；私有 → 不入表 | 既有判据零改动 |
| 可达闭包回写 `modules[*].reachable` 后（`declared_pub` 后提升） | `declared_pub` ∧ 所在模块 `reachable` ∧ `CrateOnly` → `External`（只升不降；`pub(crate)` 不提） | 后提升之后 `TraitInfo.visibility` 以 `symbols[symbol_index].visibility` 重刷（`expand_inherited` 之前） |
| `resolve_aliases`：`Rename` 叶命中 | 克隆符号的 `visibility = resolved_visibility(in_test, public, reachable)`（三判定），`file` / `line` 取定义处 | D1 既有行为；三判定抽单点 |
| `resolve_aliases`：`Name` 叶命中 | **原地** `symbols[target_index].visibility = resolved_visibility(in_test, public, reachable)`；`file` / `line` / `kind` / `params` / `returns` / `owner` 不动；符号数不变 | 分叉 A（DD6）；私有模块里的 `pub use` → `CrateOnly`；`#[cfg(test)]` → `TestOnly` |
| `propagate_owners`（`expand_inherited` 之后） | `owner ∈ external_types`（`External ∧ kind != Function` 的符号名）→ `External`（幂等） | 继承默认方法 / inherent 方法 / trait 方法同批出线 |

### 解析表的形状与冲突规则（`resolve_aliases` 局部）

| 表 | 键 → 值 | 写入规则 |
|---|---|---|
| `exports`（显式表） | `(module, name) → symbol index` | 初值 = 各模块 `direct` 里 `owner == None` 的符号；`Rename` 克隆 / `Name` 登记 `insert`；`Name` 叶命中只登记 `(fact.module, fact.local)` |
| `glob_claims`（侧表） | `(module, name) → GlobClaim` | `Unique(index)` = 单一 glob 来源；`Conflict` = 两条 glob 同名不同 index（**不登记**，lookup 未命中）；显式 `exports` 键存在时跳过（显式压 glob，`or_insert` 语义） |
| `boundary_symbols`（只读回退） | `module → Vec<ApiSymbol>` | 既有；`resolve_aliases` 查表第三顺位；`Name` 叶命中边界符号无下标可改 ⇒ 静默跳过（不并入父导出集） |

### 失败 / 留白口径（零 finding、零 panic）

| 条件 | 反应 |
|---|---|
| glob 目标解析不到（不在 `modules` 表）/ 目标命中边界模块 | 不产 `GlobEdge`；不进闭包、不展开 exports（静默跳过） |
| 两条 glob 同名不同 index | `glob_claims` 记 `Conflict` → lookup 未命中 → 静默跳过（其余名字照常展开） |
| `#[cfg(test)]` 的 glob | 不产边（不喂生产面：不进闭包、不参与 exports 展开） |
| Name 叶目标为 `mod`（`pub use a::Sub;`） | lookup `None` → 静默跳过（**设计留白，不猜**） |
| Name 叶命中边界名字表 | 无 `symbols` 下标可改 → 静默跳过（边界符号不并入父导出集） |
| 跨 crate 别名（`orchestration/state.rs:4`） | 目标模块不在本 crate `modules` 表 → 静默跳过（既有行为，不变） |
| `super::` 越界 / 目标名不在 exports | 静默跳过（既有行为，不变） |

## 路由 / API 设计 (Route / API Design)

不涉及：本变更零 HTTP 端点、零 IPC 命令、零 agent 工具面改动（`archi_detail` / `archi_check` 等命令面响应形状不变；取数行为变化只影响判据读数的取值分布，不进验收条件——AC-5）。

## 依赖 (Dependencies)

### 运行时依赖

- 无新增（`core/archi` 只用 `std` + 既有 `syn` / `proc-macro2` / `BTreeMap` / `BTreeSet`；glob 解析复用既有 `normalized_bases` 与 `syn` 遍历）。
- 既有依赖用途不变：`syn`（AST 归一与 `mod` / `use` 树遍历）、`BTreeMap`（模块表 / exports 表 / 边界名字表确定性序）。

### 构建 / 测试依赖

- 无新增第三方依赖、无新 crate 依赖。
- 收口验证沿用既有形态：`cargo check -p archi --all-targets`（或既有 workspace 构建命令）、`archi_check` 复读；`reports/archi/*.json` 留痕；`archi_contract(action = "generate")` 幂等复核（源未变，零写）。

## 待决问题 (Open Questions)

- **无开放项**（explore §7 全部已决；拓扑定稿面零改动，无待决拓扑）。以下为已裁定 / 记录项留痕：
- **Q1（记录）· Name 叶命中边界名字表**：边界符号不在 `symbols`（无下标可原地改），且「边界名字表可解而不并入父导出集」口径要求其不得并入父导出集 ⇒ 按不可解析静默跳过（同「目标为 `mod`」留白口径；spec 未列该面，实现按此执行，不猜、不克隆）。
- **Q2（记录）· `wildcards` 子串残留**：`rust_test.rs` 的 `TempDir::new("crate-two-wildcards")` 标签含 `wildcards` 子串——AC-3 要求 `wildcards` 全仓零命中，实现批同批更名为 `crate-two-globs`（断言零改动）。
- **Q3（记录）· 存量判据读数口径**：本相位 `archi_check` 实测 `warnings` 28（全 `undeclaredDependency`）/ `modelWarnings.apiWithoutPath` 6 / `suppressed` 34 / apiFindings 75（`apiEntryMissing` 30 / `docMissing` 23 / `schemaMissing` 21 / `apiUndeclared` 1）；与 proposal 的概述句一致（`docMissing` 23 与 `archi-named-array-type-export` 设计记的 24 是时点差异，非本变更引入）。实现相位以实测为基线比对「不新增」；本变更引起的 `apiUndeclared` 名单涨跌 / 存量债不进验收条件（proposal 决策 6）。
- **Q4（记录）· 契约面处置**：`Archi.schema.json` 在盘且非空（9 op / 36 类型导出 / 157 `$defs` / 45 `properties`），本变更**契约面零增量**；「公共函数 / API」与「类型定义」两表只留契约面条目（为空），crate 内面条目在独立小节逐条登记并写明原因（T14 对齐口径；不是「接口面留白」，协议在盘且非空）。实现相位 MUST NOT 顺手改 `.schema.json` / `lib.i.rs` / `Archi.md` / 模型声明 TOML。
