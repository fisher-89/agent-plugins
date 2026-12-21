# 任务: rust-extractor-name-leaf-path-resolution

> 依据 `design.md`（C1–C7 / DD1–DD10 / Q1–Q4）与 `proposal.md` 的验收标准（AC-1–AC-7）。**次序即依赖**：前置核对 → 退役与采集面（glob 事实 / `ModEdge` / `wildcards` 退场）→ 模块解析 + 可达闭包 + `declared_pub` 后提升 → exports 展开 glob → Name 叶路径解析 + owner 传播（含两入口接线）→ 既有锚 / 既有测试随动 → 版本 patch → 收口与交接。
> **契约资产全程零 diff**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `lib.i.rs`（生成物，MUST NOT 手改）/ `Archi.md` / `.dev-team/architecture/graph/model/*.toml` 逐字不动；**零 `archi_element` / `archi_relation` / `archi_contract(generate)` 写盘**（契约面零增量，Q4）。改动全部落 crate 内面（`api/extract/rust.rs` + 同批随动的 `rust_test.rs`）。
> **spec**：delta `specs/desktop-archi-api/spec.md` 已在盘（requirement 相位：MODIFIED + ADDED 两条）；本清单不重写、不手改 `openspec/specs/desktop-archi-api/spec.md`（归档时按 delta 合并）。
> 测试用例的编写由测试相位承接；本清单只含生产改动与**既有断言**的必改随动（不写 `cargo test` / 新增用例）。

## 0 · 前置核对（零落笔）

- [x] `archi_detail Backend.Core.Archi` 读四条：`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`assets.interface.present = true`（45 properties = 9 op + 36 类型导出 / `$defs` 157 项）；记录 `fileHash`
- [x] 记录 `archi_check` 基线：`status = warnings` / `passed = true` / `errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列全空；`warnings` 28（`undeclaredDependency`）/ `apiWarnings` `apiEntryMissing` 30 · `apiUndeclared` 1 · `docMissing` 23 · `schemaMissing` 21 / `modelWarnings.apiWithoutPath` 6 / `suppressed` 34（Q3）
- [x] 记录版本基线：`packages/desktop/package.json` `version = "0.8.0"`；`src-tauri/tauri.conf.json` `"version": "../package.json"`；`src-tauri/Cargo.toml` `version = "0.1.0"`（不随动）
- [x] 确认 `git status --porcelain` 起点：仅本 change 目录未跟踪（设计相位只落 `design.md` / `tasks.md`；契约资产 / 模型声明零 diff）
- [x] 确认待退役符号全仓引用仅两处（`rust_test.rs:1132` 的 `wildcards.push` 源码锚、`rust_test.rs:2234` 的「`Name` 叶不产 `UseFact`」失准注释）；`rust.rs` 内待改文案点就位（模块头「已知近似」段、`extract_crate` 注释、`trait_method_symbol` doc 的 `[upgrade_reexported]`、`walk_modules` / `flatten_use_tree` / `UseFact.renamed` doc）
- [x] 确认既有锚实测基线（实现前）：`rust.rs` 的 `Visibility::External` 6 / `CrateOnly` 5 / `TestOnly` 9（合计 20）、`syn::parse_file` 4、`file: file.to_owned()` 2 处、`fn walk_items(` 1、`fn function_symbol(` 1

## 1 · 退役与采集面改造（C1 · DD1 / DD8 · `api/extract/rust.rs`）

- [x] `flatten_use_tree` 第四参 `wildcards: &mut Vec<String>` → `globs: &mut Vec<Vec<String>>`；`syn::UseTree::Glob(_)` 分支改为 `if !stack.is_empty() { globs.push(stack.clone()); }`（留**完整路径段**，不再只留末段名；分支内记录动作为新源码锚 needle）
- [x] 新增 `struct GlobFact { module: String, segments: Vec<String>, in_test: bool, public: bool }` 与 `Collected.globs: Vec<GlobFact>`（私有，逐字段 doc）
- [x] `collect_use_facts`：局部 `globs` 不再丢弃——`for segments in globs { collected.globs.push(GlobFact { module: module.to_owned(), segments, in_test: is_test, public: true }) }`（根 / 内联 / 文件模块共用；边界命中模块仍走 `collect_boundary_symbols`，不产 glob 事实）
- [x] 新增 `struct ModEdge { parent: String, child: String, is_pub: bool, in_test: bool }` / `struct GlobEdge { parent: String, child: String }` 与 `Collected.mod_edges` / `Collected.glob_edges`
- [x] `walk_modules`：删 `wildcards: &[String]` 形参、`glob_exported` 变量与两处 `&[]` 递归实参；`inner_reachable = reachable && is_pub(&item_mod.vis)`（内联 / 文件两支同）；两支在 `register_module` 之后补记 `ModEdge { parent: module_path.to_owned(), child: child_path.clone(), is_pub: is_pub(&item_mod.vis), in_test: is_test }`（边界命中 / 定位失败 / 解析失败不进表也不记边）
- [x] 退役（DD8 整段删）：`upgrade_reexported`；`extract_crate` 的 `reexported` / `wildcards` 局部、`collect_reexports` 调用、`glob_types` 合并循环与 `upgrade_reexported` 调用；`collect_reexports` 函数；`Collected.glob_types` 与 `collect_glob_types`；`collect_use_facts` 的局部 `wildcards`
- [x] 同批改 `rust.rs` 内失准 doc / 注释：模块头「已知近似：通配升格只认 crate 根一层…」段与「通配前缀参与升格」句改 glob 统一解析口径；`visibility` 判据段改「经 `pub mod` 链或 glob 边出线可达」；`extract_crate` 注释改为新管线；`trait_method_symbol` doc 的 `[upgrade_reexported]` 引用改「解析到的下标原地升级 + [`propagate_owners`] 的 owner 传播」；`walk_modules` doc 删 `wildcards` 段；`flatten_use_tree` doc 改「留完整 `stack` 段进 `GlobFact`」

## 2 · 模块解析 + 可达闭包 + `declared_pub` 后提升（C1/C2 · DD2–DD4 · `api/extract/rust.rs`）

- [x] `normalized_bases` 参数泛化为 `fn normalized_bases(module: &str, segments: &[String]) -> Option<Vec<(String, Vec<String>)>>`（语义逐字保持：`crate::` 截根 / `self::` 当前 / 连续 `super::` 上弹越界 `None` / 前导 `::` 与裸名两候选；`crate` / `self` 余段空仍 `None`）；`lookup_alias_target` 调用点改传 `(fact.module, &fact.segments)`
- [x] 新增 `fn resolve_module(modules: &BTreeMap<String, ModuleEntry>, start: &str, segments: &[String]) -> Option<String>`：`normalized_bases(start, segments)?` 逐候选拼键（`base.is_empty()` → `path.join("::")`；否则 `format!("{base}::{}", path.join("::"))`）→ `modules.contains_key` 首个命中即返；只查 `modules`（边界模块不在表 ⇒ 自然 `None`），零 finding、零 panic
- [x] `walk_items` 增形参 `module: &str`（放在 `file` 之后、`descend_inline` 之前）：`extract_file` / `extract_crate` 根传 `""`；`walk_modules` 两处传 `&child_path`；`collect_boundary_symbols` 传 `module_path`
- [x] `push_type` 返回 `Option<usize>`（入表下标；`visibility_of` 为 `None` 时 `None`）；`Item::Trait` 分支仅在 `Some(index)` 时调 `record_trait(item_trait, index, reachable, in_test, file, collected)`；`TraitInfo` 增 `symbol_index: usize`
- [x] `Collected.declared_pub: Vec<(usize, String)>`：walk 各入表点按「`is_pub(vis) && !in_test`」登记 `(下标, module)`——`push_type`（struct / enum / trait）、自由 fn、inherent impl 方法（`trait_name.is_none()` 经 `function_symbol`；用 `method_test`）；**不记** trait impl 方法与 trait 自身方法
- [x] 新增 `fn resolve_glob_reachability(collected: &mut Collected)`，固定次序：① 解析 `Collected.globs` → `Collected.glob_edges`（`fact.public && !fact.in_test` 才解析；`resolve_module` 命中即 push；解析不到 / 边界目标无此边）；② 可达闭包不动点（种子 `""`；`ModEdge` 且 `is_pub && !in_test`：父可达 → 子可达；`GlobEdge`：源可达 → 目标可达）；③ 回写 `for (module, entry) in &mut collected.modules { entry.reachable = reachable.contains(module); }`；④ `declared_pub` 后提升（`modules.get(module).is_some_and(|e| e.reachable)` ∧ `visibility == CrateOnly` → `External`；只升不降）；⑤ 刷新 `TraitInfo.visibility = collected.symbols[info.symbol_index].visibility`（`expand_inherited` 之前）
- [x] `extract_crate` 接线：`walk_modules` 之后、`resolve_aliases` 之前调 `resolve_glob_reachability(&mut collected)`（`resolve_aliases` 的 `module.map_or(fact.reachable, |e| e.reachable)` 读回写后的 `reachable`）

## 3 · exports 展开 glob（C3 · DD5 · `api/extract/rust.rs` · `resolve_aliases`）

- [x] 新增 `enum GlobClaim { Unique(usize), Conflict }` 与局部侧表 `glob_claims: BTreeMap<(String, String), GlobClaim>`；`exports` 显式表维持（初值 = 各模块 `direct` 里 `owner == None` 的符号；fact 命中登记沿用 `insert`）
- [x] 不动点每轮**先** glob 展开（后 facts 解析）：对每条 `collected.glob_edges` 的 `GlobEdge { parent, child }`，取 `child` 当前可用导出名（`exports` 中 `module == child` 的键 ∪ `glob_claims` 中 `module == child` 且 `Unique` 的键；**全 kind**）逐名写 `parent` 侧表：`exports.contains_key(&(parent, name))` ⇒ 跳过（显式压 glob，`or_insert` 语义）；侧表空 ⇒ `Unique(index)`；同 index ⇒ 无变化；异 index ⇒ 覆写 `Conflict`（**不登记**，lookup 未命中）；任一变化/新增置 `progressed`
- [x] `lookup_alias_target` 增 `glob_claims` 参数：查表序 显式 `exports` → `glob_claims` 的 `Unique`（`Conflict` 视为未命中）→ `boundary_symbols` 同键回退；**不做** lookup 递归回退
- [x] 复核门控：`#[cfg(test)]` glob 不产边（DD3）⇒ 不进闭包、不展开；边界目标无 glob 边 ⇒ 跳过；两 glob 同名异 index ⇒ 零 panic、零 finding、其余名字照常展开

## 4 · Name 叶路径解析 + owner 传播 + 两入口接线（C3/C4 · DD6 / DD7 / DD9 · `api/extract/rust.rs`）

- [x] 新增 `enum AliasTarget { Indexed(usize), Boundary(ApiSymbol) }`；`lookup_alias_target` 返回 `Option<AliasTarget>`（exports / glob `Unique` 命中 → `Indexed(index)`；`boundary_symbols` 命中 → `Boundary(symbol.clone())`）
- [x] 新增三判定单点 `fn resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility`（`if in_test { TestOnly } else if public && reachable { External } else { CrateOnly }`）；Rename 克隆臂改调该单点（原三处 `Visibility::*` 字面量原位搬入，不增减）
- [x] `resolve_aliases` 去掉 `if !fact.renamed || resolved.contains(&position)` 的 `renamed` 门槛（`resolved` 防重留）；每轮 fact 分支：
  - [x] `renamed == true`：`Indexed(i)` → `collected.symbols[i].clone()`、`Boundary(s)` → `s` → 既有克隆流程（`name = local`、`owner = None`、`visibility = resolved_visibility(...)`、push、`exports.insert`、`resolved`、`progressed`）零改动
  - [x] `renamed == false`：仅 `AliasTarget::Indexed(index)` 可解——`exports.insert((fact.module.clone(), fact.local.clone()), index)` + `collected.symbols[index].visibility = resolved_visibility(in_test, fact.public, reachable)`（`file` / `line` / `kind` / `params` / `returns` / `owner` 不动）+ `resolved.insert(position)` + `progressed`；**MUST NOT push 符号**；`AliasTarget::Boundary(_)` 命中 ⇒ 记 `resolved` 后静默跳过（不并入父导出集）
  - [x] 目标为 `mod`（`pub use a::Sub;`）走 lookup `None` 自然静默跳过（设计留白，不猜、不加特判）
- [x] 新增 `fn propagate_owners(symbols: &mut [ApiSymbol])`：`external_types: BTreeSet<String>` = `visibility == External && kind != ApiSymbolKind::Function` 的符号名；`owner ∈ external_types` ⇒ `symbol.visibility = Visibility::External`（幂等）
- [x] `extract_crate` 与 `extract_file` 在 `expand_inherited` **之后**统一调用 `propagate_owners(&mut collected.symbols)`（继承默认方法 / supertrait 方法此时才存在）
- [x] `extract_file` 管线：`walk_items(descend_inline=true, module="")` → `register_module("")` → `collect_use_facts` → `resolve_aliases`（`glob_edges` 空 ⇒ glob 展开空转）→ `expand_inherited` → `propagate_owners`；**不调** `resolve_glob_reachability`（无模块树；避免私有内联 `mod` 的 `pub` 符号被后提升误提）——加一行注释说明原因
- [x] 收尾自查（代码面）：`rust.rs` 内 `upgrade_reexported` / `reexported`（标识符）/ `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` 零命中；`Visibility::*` 三值产出点合计 20（预期 `External` 6 / `CrateOnly` 5 / `TestOnly` 9：退休 −2、后提升 +1、owner 传播 +1、三判定搬单点不增减）；`syn::parse_file` 4 处；`file: file.to_owned()` 2 处；`fn walk_items(` 1；`fn function_symbol(` 1；无 `pub fn walk_items/push_type/function_symbol/walk_modules`（**实测重冻**：三值合计 **23** = `External` 7 / `CrateOnly` 6 / `TestOnly` 10——除「退休 −2、后提升 +1、owner 传播 +1、三判定搬单点」外，后提升的 `== Visibility::CrateOnly` 判据 +1、owner 传播的 `Visibility::External` 筛选 +1、owner 传播的 `== Visibility::TestOnly` 不下沉保护 +1）

## 5 · 既有源码锚 / 既有语义测试同批随动（C5 · DD10 · `api/extract/rust_test.rs`）

- [x] `rust侧visibility值域三值且零unused`：三值合计按实测重冻（实测 **23**：`External` 7 / `CrateOnly` 6 / `TestOnly` 10）；注释的产出点分组说明改口（删「按名升级」旧叙述，写新的产出点分组）；`Visibility::Unused` 零命中 / `.test.` 零命中断言保留
- [x] `rust侧走ast不截行且零正则`：`syn::parse_file` 4 处复核（本轮不新增 parse 点，预期值不变）
- [x] `file形参保持私有`：`file: file.to_owned()` 2 处 / `fn walk_items(` 1 / `fn function_symbol(` 1 / 四条 `pub fn` 禁词复核（预期全部不变）
- [x] `extract_crate补两处取数面后基线不漂移`：`UseTree::Glob` 分支源码锚 `glob_branch.contains("wildcards.push")` 改指新分支内记录完整段的动作（如 `glob_branch.contains("globs.push")` 或等价 needle，按实现定形），文案改「分支内记完整 `stack` 段」；行为面断言（`LocalArchiCheck` / `file_stem` `External`）复核不变
- [x] `extract_crate的pub_use白名单升级`：复核通过（断言不变：`Runner` 与 `run` 均 `External`——Name 叶原地升级 + owner 传播）；注释改口（「白名单升级」→ 路径解析原地升级 + owner 传播）
- [x] `extract_crate的pub_use通配升格`：复核通过（断言不变：`LocalArchiCheck` / `file_stem` `External`、`helper` `CrateOnly`、`symbols.len() == 3`；机制改为 glob 闭包 + `declared_pub` 后提升）；注释按新机制改口
- [x] `pub_use通配升格只对通配前缀生效`：复核通过（三组断言不变）；`TempDir::new("crate-two-wildcards")` 标签更名为 `crate-two-globs`（AC-3 `wildcards` 全仓零命中，Q2）
- [x] `模块表与use事实采集的可观察面`：失准注释「`Name` 叶不产 `UseFact`」改为「Name 叶走路径解析但不克隆符号（原地升级 `validate`）；`validate` 仍恰 1 条」；`validates == 1` / `flow_run` `External` 断言不变
- [x] 其它含 `pub use` / glob 夹具的既有测试逐条复核通过（不改断言）：`extract_element整元素导出集含子模块op`（`mod_test.rs`：`mod op; pub use op::run;` 仍 `External` 且 `symbols == from_crate`）、`别名链两跳与环收敛` / `路径归一五形态` / `不可解析路径静默跳过` / `边界名字表可解而不并入父导出集` / `私有模块内的pub_use别名为crateonly` / `pubcrate_use不登记别名` / `cfg_test树内别名为testonly` / `物化全kind` / `extract_crate根别名物化` / `extract_crate模块entry别名` / `内联mod逻辑路径拼法与根别名` / `extract_crate的path模块别名` / `extract_crate目录mod别名` / `extract_crate与extract_file逐字段同源`

## 6 · 版本纪律（C6 · AC-7）

- [x] `packages/desktop/package.json` `version`：`"0.8.0"` → `"0.8.1"`（唯一改动键）；确认 `src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（字节不变）、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变

## 7 · 收口与交接（C6 / C7 · AC-4 / AC-5 / AC-6）

- [x] 全仓 grep 退役符号零命中（源码面 + 测试面）：`upgrade_reexported` / `reexported`（作为 Rust 标识符）/ `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards`（含测试标签）；`rust.rs` 内 `Visibility::*` 三值合计 20、`syn::parse_file` 4（实测：三值合计 **23** = `External` 7 / `CrateOnly` 6 / `TestOnly` 10，见上文注记；`syn::parse_file` 4 不变）
- [x] 过渡期快照对拍（DD10）：改动前（`git stash` 或基线提交）与改动后各跑一次 49 个有入口元素的 `extract_crate`，逐元素 diff `(name, kind, visibility, owner)` 集合；每条差异归 ① 真链式再导出修好 / ② 真同名误升修好（`External → CrateOnly` 掉级，MUST NOT 当回归回改）/ ③ 其余 → 回改实现；对拍用临时手段（脚本 / 临时用例，不入仓）（已执行并留痕：`reports/dd10/{before.tsv,after.tsv,summary.md}`——49 元素语料 / 18 可解析入口 / 16 个有符号元素逐元素集合对拍，零符号数变化，56 条差异全为 visibility 变动：① 52（Workflow 50 + Exec 2）· ② 4（Orchestration test `deliver` 误升回落 `TestOnly`）· ③ 0）
- [x] AC-5 口径复核：`apiMissing` 读数不新增（`CrateOnly` / `External` 均计实现存在性）；`External` 不掉到丢实现；`api/check.rs` 逐字不动；不改存量 schema 数据、不加 `ignore`、不回写基线表
- [x] `archi_check` 全仓复读并记录（`reports/archi/` 照常留痕）：`errors` / `apiErrors` / `structuralErrors` 空；`artifacts` 三列全空（若 `lib.i.rs` 出现 mismatched 即 `archi_contract(action = "generate")` 刷新，MUST NOT 手改）；`archi_check` 不新增 errors / apiErrors / structuralErrors（AC-6）；`apiUndeclared` 名单涨跌照实留档、不进验收条件
- [x] 零改动面逐行核对（design「契约资产」与「无归属」表）：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`、`.dev-team/architecture/models/Backend/Core/Archi.md`、`.dev-team/architecture/graph/model/*.toml`、`.dev-team/architecture/config.json`、`crates/core/archi/src/api/{check.rs,mod.rs,schema.rs,contract.rs,naming.rs,paths.rs,render.rs}`、`api/extract/{mod.rs,ts.rs}`、`crates/infra/**`（含 `crates/infra/archi/src/lib.rs:20` 的 glob 输入）、`packages/desktop/src-tauri/src/**`、`openspec/specs/desktop-archi-api/spec.md`
- [x] `git status --porcelain` 逐行销账：应恰为 `api/extract/rust.rs` + `api/extract/rust_test.rs` + `package.json` + 本 change 目录（`design.md` / `tasks.md` / proposal / explore / specs / reports）；表外文件零出现
- [x] 交接测试相位（只列面，不写用例）：`api/extract/rust_test.rs`（glob 事实完整段与多段 / 嵌套 / 非根直接子模块解析；`ModEdge` 与可达闭包三夹具；`declared_pub` 后提升区分 `pub` / `pub(crate)` 与 `TraitInfo.visibility` 刷新时序；exports 展开 glob（全 kind / 显式压 glob / 两 glob 同名不登记 / test glob / 边界跳过）；Name 叶原地升级不克隆（同名符号不再按名误升 / 私有模块 CrateOnly / `#[cfg(test)]` TestOnly / 链式 Name 叶经 glob 接通 / `pub use a::Sub;` 静默跳过）；owner 传播在 `expand_inherited` 之后（默认方法 / 继承方法））；`api/extract/rust_test.rs` 既有锚复核（步骤 5 已随动，测试相位只补新用例）；`api/check_test.rs`（`apiMissing` 存在性读数的 Name 叶场景正反例，按需新增）
- [x] 静态条件交接：`cargo check -p archi --all-targets` 与 `cargo clippy -p archi --all-targets` 由后续相位承接；`rust_test.rs` 若出现仅测试可见的新导出（`knip` 不涉 Rust）或死代码 warning 按实修
