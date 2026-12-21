## MODIFIED Requirements

### Requirement: Rust 取数面的模块路径表与 reexport 别名物化

Rust 取数器（`api/extract/rust.rs`）SHALL 让「重导出点改名」与「重导出不改名」都进入代码导出集：逻辑模块路径只能沿 `mod` 的 ident 从 crate 根拼出（`ApiSymbol.file`、文件名与 `#[path]` 都对不上逻辑名），故在 `walk_modules` 顺手建表，收集完成后一趟解析——`Rename` 叶物化、`Name` 叶原地升级。

- **模块表**：`Collected` SHALL 增 `modules: BTreeMap<String, ModuleEntry>`（crate 根键 = `""`）与 `use_facts: Vec<UseFact>`；`ModuleEntry` 记 `direct`（该模块直接声明符号在 `symbols` 里的下标，声明序稳定句柄）、`reachable`（经 `pub mod` 链含 glob 出线可达）、`in_test`（`#[cfg(test)]` 子树内）、`file`（定义所在文件，内联 mod 与父同）。`symbols` 只 push、不改序。
- **路径拼法**：`walk_modules` 增形参 `module_path: &str`；`join(parent, name) = if parent.is_empty() { name } else { format!("{parent}::{name}") }`；三形态（内联 `mod a { … }` / `mod op;` 文件 / `#[path = "x.rs"] mod api_gen;`）共用「child = 父路径 + `mod` 的 ident」（不取文件名）；内联 mod 的 `directory` 沿用父（既有行为不扩展）。
- **内联双递归清理**：`walk_items` SHALL 增 `descend_inline: bool`：`extract_file` 传 `true`，`extract_crate` 与 `walk_modules` 两处传 `false`（钉点：内联 mod 含两个 `pub fn` 时 `inner.len()` 由 2 → 1）。
- **`Rename` / `Name` 叶都保留原路径**：`flatten_use_tree` 的 `Rename` 叶 SHALL 产 `UseFact { module, reachable, in_test, public, segments, local, renamed: true }`（`segments` = `a::b::validate` 的原路径段、`local` = 别名），`Name` 叶 SHALL 产 `UseFact { …, renamed: false }`（`segments` = 原路径段、`local` = 本地名）；两类叶**都**走路径解析（Name 叶不再走按名升格）。`pub(crate) use` 暂不收（与今天 `collect_reexports` 的 `is_pub` 一致）。
- **解析与物化**：全部 walk 完成后 SHALL 跑 `resolve_aliases(&mut Collected)`，对每条 fact（**不按 `renamed` 设门槛**，两类叶都入解析）：① 路径归一（`crate::X` → 根；`self::X` → 当前模块；`super::X` → 当前模块逐段上溯；前导 `::` / 裸 `X` → 先试当前模块、再试 crate 根）→ ② 最长模块前缀命中 `modules` 的键 → ③ 余 1 段 `name` 查该模块的 exports（初值 = 各模块 `direct` 里 `owner == None` 的符号；glob 展开见「Rust 取数面的 glob 统一解析与导出展开」）→ ④ 命中后按叶型分两臂：
  - `renamed == true`（**克隆物化**）：**克隆**目标符号——`name = local`、`visibility` 按三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余（私有模块里的 `pub use` / `pub(crate) use`）→ `CrateOnly`）、`file` / `line` 取**目标定义处**、`owner = None`——追加进 `symbols` 并登记 `exports[(fact.module, local)]`。物化不区分 kind（全 kind）。
  - `renamed == false`（**Name 叶原地升级，不克隆**）：MUST NOT push 新符号——只登记 `exports[(fact.module, local)] = target_index`（供链式 fact 继续查）并原地把 `symbols[target_index].visibility` 按同一三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余 → `CrateOnly`）重设；`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处不动——`pub use` 的语义是「不创造名字，只改变名字对外可达的范围」。
  - 目标是 `mod` 不是符号（`pub use a::Sub;`）：`symbols` 里查不到 ⇒ 静默跳过——**设计留白，不猜**。
- **别名链与失败面**：别名链（`A as B` 再 `as C`）SHALL 多趟不动点 + `resolved` 防重；解析失败（目标模块不在表 / 目标名不在 exports / `super::` 越界）SHALL 静默跳过（零 finding、零 panic，与 TS 闭包「解析不到跳过」同口径）。链式 Name 叶（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage → parser::coverage::parse_coverage`）与经 glob 出线的目标（`pub use crate::{CheckConfig, IgnoreRule}`，真身在 `api_gen`）要 exports 登记与 glob 展开（见「Rust 取数面的 glob 统一解析与导出展开」）都到位才通。
- **边界命中（B1 前置）**：`nested_boundaries` 命中（后代元素的文件 / 目录）的模块 SHALL 把其声明的自由符号名**只读登记**进名字表供别名解析查，符号 MUST NOT 并入父导出集（子树仍不进模块表 ⇒ 边界命中别名不再一律解析失败）。
- **`upgrade_reexported` 退役与 owner 传播**：全局按名升级 MUST 整段退役——`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 的 `wildcards` 参数）一并删除，**不留按名残留**（唯一升级通道 = 按解析到的 index 原地升 `External`）。`owner` 二次传播 SHALL 在 `expand_inherited` 之后统一跑一遍：`external_types` = `visibility == External ∧ kind != Function` 的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`（幂等：多条 fact 指向同一 index 重复设 `External` 无害）。`pub use x::*` 的可达性 / 名字面 / exports 展开一律归「Rust 取数面的 glob 统一解析与导出展开」，不在本条另立通道。

#### Scenario: 根与模块 entry 的别名均物化为 External

- **WHEN** 夹具 A 写 `mod ask; pub use ask::validate as ask_validate;`（`ask.rs` 有 `pub fn validate(args: &Value) -> Result<AskQuestion, String>`）；夹具 B 写 `pub mod ask;` 且 `ask.rs` 内 `mod inner; pub use inner::validate as x;`
- **THEN** 两者导出集各含 `ask_validate` / `x`（`visibility = External`），`params` / `returns` 与目标 `validate` 相同（克隆），`file` / `line` 指向目标定义处、`owner = None`

#### Scenario: 契约反证不按名撞运

- **WHEN** 同一夹具上另写契约 op `validate`（代码只有别名 `ask_validate`），再写一份声明 op reexport 键 `ask_validate` 的契约
- **THEN** 前者报一条 `apiMissing`（点名 `validate`）；后者零 `apiMissing`（`ask_validate` 在导出集里）；两次都只用 `extract_element` 的真实抽取结果

#### Scenario: 内联 mod、`#[path]` 与目录 mod 的路径拼法

- **WHEN** 分别构造 `pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;`、`#[path = "x.rs"] mod api_gen;` + `pub use api_gen::foo as bar;`、目录模块 `mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;`
- **THEN** 三个别名均物化为 External；把中间 `mod` 的 `pub` 去掉（私有模块）后三者变 `CrateOnly`

#### Scenario: 不可解析路径静默跳过

- **WHEN** 写 `pub use ghost::f as g;`（目标模块不在表）与 `pub use ask::missing as m;`（目标名不在 exports）
- **THEN** 两次均零符号、零 finding、零 panic，其余符号不受影响

#### Scenario: 别名链与路径归一

- **WHEN** 夹具含两跳别名链（`pub use a::f as g;` 后 `pub use g as h;` 于不同模块）、`super::` / `self::` / 前导 `::` 三种归一形态，以及一个环（产物里 `A as B` 与 `B as A` 互指）
- **THEN** 链式别名解析到目标定义；四种归一形态都命中正确模块；环由 visited 收敛、不 panic、不无限循环

#### Scenario: `#[cfg(test)]` 树内是 TestOnly

- **WHEN** 写 `#[cfg(test)] mod tests { pub use super::f as g; }`
- **THEN** `g` 的 `visibility = TestOnly`：`apiMissing` 的存在性判定看不见它（不计入实现存在性）

#### Scenario: 边界名字表可解而不并入父导出集

- **WHEN** 某模块文件命中后代元素边界（不进 `modules` 表），父元素再写 `pub use <该模块>::validate as ask_validate;`
- **THEN** 边界命中使该模块的自由符号名进入只读名字表 ⇒ `ask_validate` 可物化为 External；同时父导出集 MUST NOT 含该子模块声明的其它符号（未写别名者零命中）

#### Scenario: 内联 mod 双递归钉点翻转

- **WHEN** 对含内联 mod 两函数的夹具跑 `extract_crate` / `extract_file`
- **THEN** `inner.len()` 由 2 → 1（`extract_file` 仍 `descend_inline = true`，`extract_crate` / `walk_modules` 为 `false`），符号集不重不漏

#### Scenario: Name 叶走路径解析原地升级（不克隆符号）

- **WHEN** 夹具写 `mod ask { pub fn validate() {} }` + 根 `pub use ask::validate;`
- **THEN** `symbols` 里 `validate` 恰 1 条（MUST NOT 出现同名副本）；该条 `visibility` 由 `CrateOnly` 原地变 `External`（`public` ∧ `module.reachable`）；`file` / `line` / `owner` 保持定义处不动；`exports[("", "validate")]` 指向该符号

#### Scenario: 同名符号不再按名误升

- **WHEN** 夹具写两个私有模块各含 `pub fn run() {}`（`a::run` 与 `b::run`），根只写 `pub use a::run;`
- **THEN** `a::run` 原地升 `External`；`b::run` 维持 `CrateOnly`（旧 `upgrade_reexported` 会按全局名把两条一起升——已退役，零按名残留）

#### Scenario: 链式 Name 叶经 exports 与 glob 展开接通

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub struct CheckConfig`）+ 根 `pub use api_gen::*;`，另一模块写 `pub use crate::CheckConfig;`
- **THEN** 根 exports 收 `CheckConfig`（glob 展开全 kind）；另一模块的 Name 叶经 exports 命中并原地升级；`symbols` 里 `CheckConfig` 恰 1 条、`visibility = External`

#### Scenario: 目标为 `mod` 的 `pub use` 静默跳过

- **WHEN** 写 `pub mod a { }` + 根 `pub use a;`（目标是 `mod` 不是符号）
- **THEN** `symbols` 里查不到 ⇒ 零新符号、零 finding、零 panic，其余符号不受影响（设计留白，不猜）

#### Scenario: owner 传播在 expand_inherited 之后统一生效

- **WHEN** 夹具有 trait `T`（`pub trait T { fn m(&self) {} }` 默认方法）与 `impl T for S { … }`，根 `pub use ask::S;` 把 `S` 原地升 `External`
- **THEN** `expand_inherited` 之后统一 owner 传播：`owner = S` 的成员（含继承来的默认方法 `m`）变 `External`；仅 `CrateOnly` 的类型名不在 `external_types` 里，其 owner 成员不被误升

## ADDED Requirements

### Requirement: Rust 取数面的 glob 统一解析与导出展开

`pub use x::*` 的三条分散近似通道（可达性按 ident 名撞且只对根的直接子模块生效、名字面按全局名字、alias 解析空缺）SHALL 统一成**一套**解析：一条 `GlobFact` + 一张模块表 + 一次可达闭包；可达性 / 名字面 / exports 展开三处都成为同一解析结果的消费方。

- **Glob 事实采集**：`flatten_use_tree` 的 `Glob` 分支 SHALL 把**完整 `stack`**（`Vec<String>` 路径段，不再只留末段名）作为 glob 目标段收集 → `GlobFact { module, segments, in_test, public }` 落 `Collected.globs`；`collect_use_facts` 的局部 `wildcards` 不再丢弃。根 / 内联 / 文件模块的 `pub use x::*` 全部进表；边界命中模块仍走 `collect_boundary_symbols`（不产 glob 事实）。`walk_modules` 递归传 `&[]` 取消——glob 不再只对根的直接子模块生效。
- **模块解析**：`resolve_module(start, segments) -> Option<module_key>` SHALL 复用 `normalized_bases` 的路径归一（`crate::` → 根；`self::` → 当前模块；`super::` 逐级上弹（越界 ⇒ `None`）；前导 `::` / 裸名 → 先当前模块、再 crate 根），但**整段都是模块路径**（不像 `module_and_name` 把末段当名字）；解析不到（不在 `modules` 表）或命中边界模块 ⇒ 跳过（零 finding、零 panic）。
- **`ModEdge`**：`walk_modules` SHALL 补记父子边 `ModEdge { parent, child, is_pub, in_test }`。
- **可达闭包（不动点）**：种子 = crate 根可达；`ModEdge` 的 `pub` 边：父可达 → 子可达（`in_test` 边不传染生产面）；glob 边：源可达 ∧ 非 `in_test` → 目标模块「公开面出线」（并入可达闭包）；回写 `modules[*].reachable`（`resolve_aliases` 的 `module.map_or(fact.reachable, |e| e.reachable)` 读它）。
- **`declared_pub` 位 + 后提升**：`walk_items` SHALL 记 `declared_pub: bool`（`pub` ∧ 非 test）；可达闭包算完后，对「新可达模块里 `declared_pub && CrateOnly`」的符号改 `External`；`TraitInfo.visibility`（`record_trait` 的快照）与继承方法的可见性同批刷新（在 `expand_inherited` 之前）。`CrateOnly` 同时覆盖 `pub`（私有模块）与 `pub(crate)`，光凭现有 `Visibility` 分不出该不该提——这是 `declared_pub` 存在的唯一理由。
- **exports 展开 glob**：`resolve_aliases` 的 exports 不动点加入 glob 边展开：`parent` 的 glob 目标 `child` 的 exports 名字（**全 kind**，Rust glob 连 `pub fn` 一起）并入 `parent`。
  - 优先级：显式（`direct` / 具名 `pub use`）压 glob（先 direct 后 glob，`or_insert` 语义）；
  - 两条 glob 带同名不同 index ⇒ **不登记**（lookup 不到就静默跳过，零 panic）——不用表结构表达歧义，在展开时判；
  - `#[cfg(test)]` 的 glob（`in_test`）不喂生产面；
  - glob 目标若命中边界模块（不在 `modules` 表）→ 跳过（「边界名字表可解而不并入父导出集」的锚不变）。
- **不做 lookup 递归回退**：exports 只建一次表；`lookup_alias_target` MUST NOT 改递归形态。

#### Scenario: 根 glob 展开让链式再导出可解

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub struct CheckConfig`）+ 根 `pub use api_gen::*;`，另一模块写 `pub use crate::CheckConfig;`
- **THEN** glob 边使 `api_gen` 出线（`reachable` 回写为 true）、`CheckConfig` 经 `declared_pub` 后提升为 `External`；exports 根展开出 `("", "CheckConfig")`；另一模块的 Name 叶命中并原地升级；`symbols` 里 `CheckConfig` 恰 1 条

#### Scenario: 多段与嵌套 glob 按完整模块路径解析

- **WHEN** 夹具写 `mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::*;`，另有无关的 `mod b { pub fn g() {} }`
- **THEN** 只有完整段 `a::b` 被解析并展开（`f` 出线）；无关的 `mod b` 不因 ident 名 `b` 被命中（`g` 无变化）；glob 目标在任意模块（不限根的直接子模块）同样生效（递归 `&[]` 已取消）

#### Scenario: 可达闭包由 `pub mod` 边与 glob 边共同构成

- **WHEN** 夹具 A 写 `pub mod a { pub mod b { pub fn f() {} } }`；夹具 B 把 `mod b` 改私有（`mod b { pub fn f() {} }`）；夹具 C 在 B 上加根 `pub use a::b::*;`
- **THEN** A：`f` 经 `pub mod` 边可达（`External`）；B：`f` 为 `CrateOnly`（私有模块里的 `pub` 未出线）；C：glob 边让 `a::b` 出线（`reachable = true`），`f` 经后提升变 `External`

#### Scenario: 冲突规则——显式压 glob、两 glob 同名不登记

- **WHEN** 夹具 A 写根 `pub fn f() {}` 与 `mod a { pub fn f() {} pub fn g() {} }` + 根 `pub use a::*;`；夹具 B 写 `mod a { pub fn x() {} }`、`mod b { pub fn x() {} }` + 根同时 `pub use a::*; pub use b::*;`
- **THEN** A：`("", "f")` 指向显式声明（direct 压 glob，glob 不覆盖），`g` 正常展开；B：`x` 不登记（两条 glob 同名不同 index 视为歧义，lookup 不到就静默跳过，零 panic、零 finding），其余名字照常展开

#### Scenario: `#[cfg(test)]` glob 与边界模块跳过

- **WHEN** 夹具 A 写 `#[cfg(test)] mod tests { pub use super::f::*; }`；夹具 B 的 glob 目标文件命中后代元素边界（不进 `modules` 表）
- **THEN** A：test 树里的 glob 不喂生产面（目标模块不出线、不参与 exports 展开）；B：跳过、零 finding、零 panic；「边界名字表可解而不并入父导出集」的口径不变

#### Scenario: `declared_pub` 后提升区分 `pub` 与 `pub(crate)`

- **WHEN** 私有模块内同时有 `pub fn a() {}` 与 `pub(crate) fn b() {}`，该模块经 `pub mod` 链或 glob 边变为可达
- **THEN** `a` 由 `CrateOnly` 升 `External`、`b` 维持 `CrateOnly`（`declared_pub` 只记 `pub` ∧ 非 test）；`TraitInfo.visibility` 与继承方法的可见性同批刷新（在 `expand_inherited` 之前）

## Module Contract

涉及模块：`Backend.Core.Archi`（模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`）。本变更的改动面落在其内部 Rust 声明抽取器（`api/extract/rust.rs`）与同批测试锚；其余模块零改动。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/extract/rust.rs` | Rust 声明抽取（本变更：Name 叶路径解析 + glob 统一解析 + `upgrade_reexported` 退役） | `flatten_use_tree` 的 `Glob` 分支留完整 `segments` → `GlobFact { module, segments, in_test, public }` 落 `Collected.globs`（`wildcards` 退役）；`collect_use_facts` 不再丢 glob、`walk_modules` 递归 `&[]` 取消且补记 `ModEdge { parent, child, is_pub, in_test }`；新增 `resolve_module(start, segments)`（整段模块路径，复用 `normalized_bases`）、可达闭包不动点、`declared_pub: bool` 位与后提升（`TraitInfo.visibility` 与继承方法同批刷新，在 `expand_inherited` 之前）；`resolve_aliases` 去掉 `renamed` 门槛（Name 叶命中只登记 exports + 原地三判定重设 `visibility`、不 push 符号；目标为 `mod` 的 `pub use` 静默跳过）；exports 不动点展开 glob（全 kind、显式压 glob、两 glob 同名不同 index 不登记、`in_test` 不喂生产面、边界模块跳过、不做 lookup 递归回退）；`expand_inherited` 之后统一 owner 传播（`external_types` = `visibility == External ∧ kind != Function` 的符号名，`owner ∈ external_types` → `External`，幂等）；`upgrade_reexported` / `reexported` / `collect_reexports` 名字半边 / `Collected.glob_types` / `collect_glob_types` / `wildcards` 与 `walk_modules` 的 `wildcards` 参数整体删除；`extract_crate` 注释与 `trait_method_symbol` doc 同批改 |
| `crates/core/archi/src/api/check.rs` | 判据面（零改动） | `apiMissing`（只看 `visibility != TestOnly`）与 `apiUndeclared`（只数 `External`）口径逐字不变；本变更不造 `apiMissing` error、不砍 `External`；读数涨跌不进验收条件 |

### Function

| 函数 | 变化 | 语义 |
|---|---|---|
| `resolve_aliases` | 改 | 去 `renamed` 门槛；Name 叶原地升级（不克隆）；exports 不动点展开 glob（冲突规则）；其余不动点 / `resolved` 防重保留 |
| `resolve_module` | 新增 | 路径归一 + 整段模块路径 → `modules` 键；解析不到 / 边界命中 → 跳过 |
| `upgrade_reexported` / `collect_glob_types` / `collect_reexports`（名字半边） | 删除 | 按名升级与 glob 名字面两面全员退场；owner 传播迁到 `expand_inherited` 之后统一跑 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `ApiSymbol` / `Visibility` / `extract_element` 签名 | 零改动 | 无键名增删、无类型形状变化；导出集与 `visibility` 的取值分布随行为变化（实现相位落） |
| 契约资产 / 架构模型 / `config.json` | 零改动 | 不改存量 schema 数据、不加 `ignore` 豁免、不回写基线表；模型声明文件逐字不动 |
| IPC 命令面 / 前端 | 零改动 | 无新命令、无 DTO 形状变化、无组件改动 |
