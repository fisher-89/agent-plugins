# Rust 取数器 Name 叶路径解析（D2）：统一 glob 解析与一次变更方案
workflow_type: requirement

> 本文件于 D1 合入后**整篇重写**：旧版写于 D1 之前，其「现状口径 / 成本估算 / 测试锚点」
> 已被 D1 的代码改动反写，数字与行号均不可再用。

## 0. 由来

主探索（现归档于 `openspec/changes/archive/2026-12-18-rust-reexport-alias-materialization/explore.md`
§9.7）的 D2：模块路径表（`walk_modules` 线程带路）落地后，**Rename 叶**（`pub use a::f as g`）
走路径解析物化，而 **Name 叶**（`pub use a::f`）仍走 `upgrade_reexported` 的**全局按名升级**。
本文件评估「Name 叶也切到路径解析」的成本与收益。

**前置变更 D1 已合入并归档**：`rust-reexport-alias-materialization`（合入 `310593f2d412` /
搬档 `c2dea836a8e8`；随后 `d8cafbd93408 doc(desktop): update reexport doc` 同步了 spec 与
Architecture 文档）。D1 的现行口径已写进 `openspec/specs/desktop-archi-api/spec.md`
「Rust 取数面的模块路径表与 reexport 别名物化」：Rename 叶物化 + **Name 叶维持既有按名升格
（不切路径解析，Name 叶路径解析另案）**。

**结论先行（全部已决）**：

- D1 已达成原目标 → D2 是**精度升级**（不是原目标必需）；D1 已把地基铺好（模块路径表、逐模块 `use` 事实、
  路径归一、exports 表、多趟不动点），D2 的增量缩水为：放行 Name 叶 + 把再导出名并进 exports +
  **统一 glob 解析** + 决定 Name 叶的物化语义 + 退役 `upgrade_reexported`；
- **一次变更做完，不拆步**（§6 / §7.1）：glob 名字面单独进 exports 没有消费者（本仓 4 条 `as`
  别名无一指向 glob 名）；`upgrade_reexported` 整段退役不能先于 D2 + glob 进 exports（否则
  `apiMissing` 开报 error）；spec / 版本号 / 源码锚只改一次；
- Name 叶命中后**不克隆符号**（§7.2 分叉 A）：只登记 exports + 原地升级目标符号；
- glob 的三条分散通道（可达性 / 名字面 / alias 解析空缺）**统一成一套解析**（§7.3）：
  `GlobFact`（留完整路径段）+ `resolve_module` + `ModEdge` + 可达闭包 + `declared_pub` 后提升 +
  exports 展开（全 kind；冲突规则：显式压 glob、两 glob 同名不登记）；
- `upgrade_reexported` **整段退役**（§7.4），owner 传播改为「External 非 Function 类型名集合 →
  owner 命中即 External」，在 `expand_inherited` 之后统一做；
- spec 与失准锚注释**随本变更一并改**（§7.5 / §7.6）；**存量报错先不管**（§7.7）——桌面端更新后
  由架构 Agent 补数据面；
- §7 已无开放项。

---

## 1. 现状口径（D1 合入后；行号以当前 master 的 `api/extract/rust.rs` 为准）

**采集面（两侧都已就绪）**

- `flatten_use_tree`（`:763`）：`Name` 叶**已保留 `segments`**（`UseLeaf { segments:
  leaf_segments(stack, &local), local, renamed: false }`）；`Rename` 叶 `renamed: true`；
  `Glob` 叶只登记模块末段进 `wildcards`。**Name 叶不再丢路径**（旧稿说「路径丢了」已不成立）。
- `collect_use_facts`（`:421`）：crate 根、内联模块、文件模块都调（边界命中模块除外，走
  `collect_boundary_symbols`），所有 `is_pub` 的 use 叶都进 `Collected.use_facts`
  （`UseFact` `:174`）——**Name 叶也进表**，只是 `renamed == false`。
- `walk_modules`（`:231`）/ `register_module`（`:363`）：模块路径只沿 `mod` ident 拼；
  `#[path]` 经 `path_attribute`（`:624`）；边界命中只进只读名字表。

**解析面（只对 Rename 叶开闸）**

- `resolve_aliases`（`:458`，D1 的落地名，**不是**旧稿写的 `resolve_use_facts`）：
  - exports 表是**局部变量** `BTreeMap<(module, name), usize>`，初值 = 各模块 `ModuleEntry.direct`
    里 `owner == None` 的符号（**不是** `Collected` 字段）；
  - 多趟不动点 + `resolved: BTreeSet<usize>` 防重；
  - 循环开头 `if !fact.renamed || resolved.contains(&position) { continue; }` —— **Name 叶卡在这里**；
  - 命中即克隆目标符号（全 kind）：`name = local`、`owner = None`、`file` / `line` 取目标定义处、
    `visibility` 三判（`in_test` → `TestOnly`；`public ∧ module.reachable` → `External`；其余 →
    `CrateOnly`），追加进 `symbols` 并 `exports.insert((fact.module, fact.local), index)`。
- `lookup_alias_target`（`:511`）：先查 exports，未命中回退 `boundary_symbols`（边界名字表）。
- `normalized_bases`（`:539`）：`crate::` → 根；`self::` → 当前模块；`super::` 连续上弹
  （越界 ⇒ `None`）；前导 `::` / 裸名 → 「先当前模块、再 crate 根」两候选。
  `module_and_name`（`:575`）把余下段末段当名字、前缀并进模块键（即「最长模块前缀」的实现形态）。

**升格面（Name 叶仍走这里）**

- `upgrade_reexported`（`:819`）：**全局按名**。`external_types` = 「名在 `reexported` ∧
  `kind != Function`」的符号名；然后凡 `symbol.name ∈ reexported` → `External`；
  凡 `symbol.owner ∈ external_types` → `External`（inherent 方法可达性按接收类型判）。
  不看路径 → 同名符号会被一起升（潜在假阳性）。
- `reexported` 名单（`extract_crate` `:87`）= `collect_reexports`（`:720`，只扫 **crate 根**具名
  `pub use` 的 local 名）+ `Collected.glob_types`（`collect_glob_types` `:606`：`glob_exported`
  模块里声明的**非 Function** 符号名）。
- glob 的「可达」另有通道：`walk_modules` 里 `glob_exported` 直接让该模块 `reachable = true`，
  模块内 `pub` 声明在 `walk_items` 时就已 `External`（`visibility_of` `:1264`）；
  `glob_types` 进 `reexported` 主要是为 owner 传播。

**glob 的三条分散通道（现状，§7.3 要统一的就是它们）**

同一条 `pub use api_gen::*` 事实今天在三处各写了一套近似、彼此不通：

```
                 crate 根  pub use api_gen::*
                              │
                   collect_reexports → flatten_use_tree
                              │  Glob 分支（:796）：wildcards.push(stack.last()) ← 只留末段名
                  ┌───────────┴────────────┐
                  ▼                        ▼
      通道① 可达性                    通道② 名字面（只给 owner 传播）
      walk_modules: glob_exported      collect_glob_types: 该模块里「非 Function」的名字
      = wildcards 含子模块 ident       → glob_types → reexported → upgrade_reexported
      → inner_reachable = true           → owner == 该名 的方法也 External
      → 声明处 visibility_of 落 External
      （递归传 &[]：:279 / :344，只对根直接子模块生效）
                  │                        │
                  ▼                        ▼
          symbols 各自 External        （无别的消费者）

      通道③ alias 解析：无 —— collect_use_facts 的局部 wildcards（:438）收集后直接丢弃，
      resolve_aliases 的 exports 只来自 direct + Rename 叶 → pub use crate::{CheckConfig,
      IgnoreRule}（drift/config.rs:26）静默跳过
```

- 三条通道的近似点：① 按 **ident 名** 撞（`pub use a::b::*` 的 `wildcards` 只有 `"b"` → 任意
  叫 `b` 的 mod 被命中）、只对根的直接子模块生效（递归清空）；② 按**全局名字**（错到别处同名
  符号）；③ 完全空缺（连根级 glob 也进不了 exports）。
- TS 侧 `export * from` 是「递归物化进 `out` + `dedupe(out)`」（`extract/mod.rs:431` / `:705`）——
  它能这么做是因为目标解析为**文件路径**；Rust 目标是有路径表才刚建起来的模块。

**判据面**

- `apiMissing` 只看 `visibility != TestOnly`（`api/check.rs:305`）→ `CrateOnly` 也算实现；
- `apiUndeclared` 只数 `visibility == External`（`api/check.rs:583`）。

---

## 2. 全仓量化（`core/*` + `infra/*`，可复算）

口径：`crates/core` + `crates/infra` 的生产 `.rs`（排除 `*_test.rs`），去注释，`pub use`
语句按 use tree 展开到叶（含 group 与 `as` 别名）。D1 合入未增删任何生产 `pub use`
（`32ea32e8..HEAD` 只动过 `core/archi/src/lib.rs` 一个名字：`+ArchiModulePage` / `−relation_detail`，
两者都在根叶里，净数不变），所以这组数字 D1 前后一致。

| 指标 | 数字 |
|---|---|
| crate 根 `pub use` 叶子（9 个 crate 有根 `pub use`；8 个带具名叶，`infra/archi` 仅 glob） | **340**（core/agent 51、core/archi 99、core/checks 46、core/orchestration 57、infra/agent 18、infra/checks 3、infra/exec 20、infra/store 46） |
| 其中目标名在所属模块文件内被**再导出**（链式） | **21**（≈6%） |
| 中间模块的 `pub use` 语句 | **37** 行（`workflow/write` 14、`checks/parser` 5、`workflow/queries` 3、`archi/edit` 3、`workflow/model` 2、`workflow/artifacts` 2、`drift/report` 2、`drift/mod` 2、其余各 1） |
| glob 形态 `pub use x::*` | **2** 处：`core/archi/src/lib.rs:40`、`infra/archi/src/lib.rs:20`，都是 `pub use api_gen::*`（`#[path = "lib.i.rs"] mod api_gen;`） |
| `as` 别名（全仓 4 条；其中只有 1 条在根叶名单内） | `archi/drift/mod.rs:64` `Report`、`archi/drift/report.rs:622` `Report`、`archi/dto.rs:126` `DiagnosticKind`（←根叶 `dto::DiagnosticKind`）、`orchestration/state.rs:4` `EdgeKind`（跨 crate → 解析失败跳过） |

> 旧稿记「349 叶 / 38 条中间语句」复算不出（现为 340 / 37）；21 / 2 / 4 三项复算一致。

### 21 个链式叶的分布（成本的全部来源）

```
archi/lib.rs
  drift::config::{CheckConfig, IgnoreRule}     ← drift/config.rs:26  pub use crate::{CheckConfig, IgnoreRule}
                                                  （名字本体在 api_gen/lib.i.rs，靠根 pub use api_gen::* 出线）
  drift::report::ArchiDriftKind                ← drift/report.rs:35  pub use crate::{ArchiDriftKind, …}
  dto::DiagnosticKind                          ← dto.rs:126  pub use ArchiDiagnosticKind as DiagnosticKind;
  edit::{Reorder, REORDER_BLOCKS_CAP,
         EditError, EditErrorKind, EditWarning,
         delete_warnings, upsert_warnings}     ← edit/mod.rs 64-66  pub use layout::… / messages::… / warnings::…
checks/lib.rs
  parser::{parse_coverage, parse_coverage_measured,
           parse_istanbul_results, parse_istanbul_summary,
           parse_junit, parse_llvm_cov, parse_spec_report,
           CoverageFormat, IstanbulResults}    ← checks/parser/mod.rs 7-11  pub use coverage::… / js::… / junit::…
orchestration/lib.rs
  state::EdgeKind                              ← state.rs:4  pub use workflow::state::RunEdgeKind as EdgeKind;（跨 crate）
```

（`drift/mod.rs:65` 也 `pub use report::{…}`，但那是 `drift` 模块的再导出，不影响上表按
「叶所属模块文件内是否再导出」的判定。）

---

## 3. D1 之后 D2 的成本：地基已落，收口在三处

`extract_crate` 的现行管线（三处收口对应 §4 的 DD 编号）：

```
collect_reexports(根 pub use → reexported / wildcards)       ← 只有名字，无路径
walk_items(根)  register_module("")  collect_use_facts(根)
walk_modules ─► register_module / collect_use_facts / collect_glob_types（每模块，含 #[path]）
resolve_aliases ─► exports: (module,name)->idx   多趟不动点   ✗ 只放行 renamed==true
expand_inherited
reexported += glob_types
upgrade_reexported(symbols, reexported)                     ← Name 叶仍在这里按名升格
```

旧稿三样「新东西」的现状：

| 旧项 | D1 后 |
|---|---|
| ① exports 表含再导出 + 不动点 + visited | **骨架已落地**（`resolve_aliases`：exports / 不动点 / `resolved` 防重 / 路径归一）；**缺**：exports 只吸收 `direct` 与物化出的 Rename 叶，Name 叶不解析也不入 exports → 链式（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage → parser::coverage::parse_coverage`）仍断在第一跳 → **DD5**。 |
| ② glob 展开接上 exports 表 | **原封未动 → §7.3 已定为统一 glob 解析（DD1–DD4）**：今天三条分散通道（见 §1 末）：`glob_types` 只进 `reexported`（全局按名），`wildcards` 只按 ident 名匹配根的直接子模块，`collect_use_facts` 的局部 `wildcards` 收集后直接丢弃。exports 里没有 `("", "CheckConfig")` 这类根导出名——`CheckConfig` 真身在 `api_gen`（`#[path = "lib.i.rs"]` 私有模块），其 `direct` 记在模块键 `"api_gen"` 下，不并进根 exports 就无法按 `crate::CheckConfig` 命中（`drift/config.rs:26` 因此静默跳过）。 |
| ③ `upgrade_reexported` 的 owner 传播 | **仍成立**（`:819` 的 `external_types` 非 Function 名字集 → `owner` 命中即 External）；改成按下标升级后，owner 二次传播仍要留（`expand_inherited` 的默认方法靠它）→ **DD6**。 |

**新增第④件（D1 之后才显形）**：Name 叶命中后要不要克隆符号？——见 §4「分叉 A/B」，已定 A（§7.2）。

---

## 4. 要改的源码点（一次变更 · DD 列表）

变更落在 `api/extract/rust.rs`（1419 行）+ `rust_test.rs`（2279 行）；仓内别的文件零引用
（`wildcards` / `glob_types` / `collect_reexports` / `upgrade_reexported` / `collect_glob_types`
在别处零命中，唯一源码锚在 `rust_test.rs:1132`）。

**不用改的（旧稿已作废的项）**

- `flatten_use_tree`：Name 叶已带 `segments`（旧稿「也保留 segments」已由 D1 做掉）；
- `collect_use_facts`：Name 叶已在 `use_facts` 里；
- `Collected`：**不用加 exports 字段**（exports 是 `resolve_aliases` 的局部变量）。

**DD1 · glob 事实采集（统一的前提）**

- `flatten_use_tree` 的 `Glob` 分支（`:796`）现在只 `wildcards.push(stack.last())`——**丢前缀**。
  改为把**完整 `stack`** 作为 glob 目标段收集（`UseTree::Glob` 的 `segments: Vec<String>` 存进
  `GlobFact { module, segments, in_test, public }`，落 `Collected.globs`）。
- `collect_use_facts`（`:438`）里那个局部 `wildcards` 不再丢弃：所有模块（根 / 内联 / 文件模块，
  边界命中模块仍走 `collect_boundary_symbols`）的 `pub use x::*` 都进 `Collected.globs`。
- `walk_modules` 递归传 `&[]`（`:279` / `:344`）取消——glob 不再只对根的直接子模块生效。

**DD2 · 模块解析 + 可达闭包（替掉 `glob_exported` 的 ident 名匹配）**

- `resolve_module(start, segments) -> Option<module_key>`：复用 `normalized_bases`（`:539`）的
  路径归一（`crate::` → 根、`self::` → 当前、`super::` 上弹、裸名 local-then-root），但**整段都是
  模块路径**（不像 `module_and_name` `:575` 把末段当名字）。`["api_gen"]` → `"api_gen"`（根起）。
- `ModEdge { parent, child, is_pub, in_test }`：`walk_modules` 目前只算 `inner_reachable` 布尔、
  不记父子边 → 补记，供 glob 后的模块再 `pub mod` 下去的子模块被传染。
- **可达闭包**（不动点）：种子 = crate 根可达；`ModEdge` 的 `pub` 边：父可达 → 子可达；
  glob 边：源可达 ∧ 非 `in_test` → 目标模块「公开面出线」（并入可达闭包）。
- 回写 `modules[*].reachable`（`resolve_aliases` 的 `module.map_or(fact.reachable, |e| e.reachable)`
  读它）。

**DD3 · `declared_pub` 位 + 后提升（时机）**

`visibility_of`（`:1264`）在 `walk_items` 时就把 `External/CrateOnly` 定死了，而 glob 目标要收完
模块树才知道 → 两选一：**后提升**（推荐）——walk 时记 `declared_pub: bool`（`pub` ∧ 非 test），
可达闭包算完后对「新可达模块里 `declared_pub && CrateOnly`」的符号改 `External`；
`TraitInfo.visibility`（`record_trait` 的快照）与继承方法的可见性同批刷新（在 `expand_inherited`
之前）。`CrateOnly` 同覆盖 `pub`（私有模块）与 `pub(crate)`，光凭现有 `Visibility` 分不出该不该提，
这就是 `declared_pub` 存在的唯一理由。

**DD4 · exports 展开 glob（冲突规则）**

`resolve_aliases` 的 exports 不动点里加入 glob 边展开：`parent` 的 glob 目标 `child` 的 exports
名字（**全 kind**，Rust glob 连 `pub fn` 一起）并入 `parent`。

- 优先级：显式（`direct` / 具名 `pub use`）压 glob（先 direct 后 glob，`or_insert` 语义）；
- 两条 glob 带同名不同 index ⇒ **不登记**（lookup 不到就静默跳过，零 panic）——不用表结构表达歧义，
  在展开时判；
- `#[cfg(test)]` 的 glob（`in_test`）不喂生产面；glob 目标若命中边界模块（不在 `modules` 表）→
  跳过（`边界名字表可解而不并入父导出集` 的锚不变）。

**DD5 · Name 叶入 resolve（分叉 A，§7.2）**

- `resolve_aliases`（`:458`）的循环去掉 `if !fact.renamed || …` 的 `renamed` 门槛（`resolved` 防重留）。
- Name 叶命中后**不 push**：只 `exports.insert((fact.module, fact.local), target_index)` + 原地
  把 `symbols[target_index].visibility` 按三判定重设（`in_test` → `TestOnly`；`public ∧
  module.reachable` → `External`；其余 `CrateOnly`），`file` / `line` / `owner` 不动。
- 现有锚不破：`模块表与use事实采集的可观察面`（`rust_test.rs:2219`）断言 `validate` 恰 **1** 条；
  `extract_crate的pub_use通配升格`（`:997`）断言 `symbols.len() == 3`；`api/mod.rs:641`
  `schema_draft` 不去重，无同名副本则无重复键。
- `pub use a::Sub;`（目标是 `mod` 不是符号）在 `symbols` 里查不到 → 静默跳过，写进 spec（不猜）。

**DD6 · owner 传播（接替 upgrade）**

`expand_inherited` 之后统一跑一遍：`external_types` = `visibility == External ∧ kind != Function`
的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`。幂等（多条 fact 指向同一 index
重复设 External 无害）。

**DD7 · 退休清单（§7.4）**

- 删 `upgrade_reexported`（`:819`，含 `:831` / `:835` 两处 `Visibility::External`）；
- 删 `reexported: Vec<String>`（`extract_crate` `:98`）、`collect_reexports` 的「名字」半边
  （`:720`）；`Collected.glob_types`（`:145`）与 `collect_glob_types`（`:606`）随 §7.4 退休；
  `wildcards` / 根级 `collect_reexports` 作为「只留末段名的近似」一并消失；
- 改 `extract_crate` 注释 `:126-134`（「升格只走 upgrade_reexported 一处」）与
  `trait_method_symbol` doc 的 `[upgrade_reexported]` 引用（`:1200`）；
- `walk_modules` 的 `wildcards` 参数退场（glob 改由 `Collected.globs` + 解析承载）。

**DD8 · 锚 / 测试 / spec 同批改（§7.5 / §7.6）**

- 源码锚（D1 后实测数字）：
  - `rust_test.rs:867` `rust侧visibility值域三值且零unused`：三值合计 **20**（External 6 /
    CrateOnly 5 / TestOnly 9）→ 退休抽掉 `:831` / `:835` 两处，重数；
  - `rust_test.rs:838` `rust侧走ast不截行且零正则`：`syn::parse_file` **4 处**；
  - `rust_test.rs:1641` `file形参保持私有`：`file: file.to_owned(),` 2 处、`fn walk_items(` 1、
    `fn function_symbol(` 1；禁 `pub fn walk_items` / `push_type` / `function_symbol` / `walk_modules`；
  - `rust_test.rs:1097` `extract_crate补两处取数面后基线不漂移`：`UseTree::Glob` 分支后 400 字节内
    `wildcards.push` → **这条锚随 DD1/DD7 必改**（Glob 分支改成记 `segments`）；
- 会被改语义的既有测试（同批复核）：
  - `rust_test.rs:556` `extract_crate的pub_use白名单升级`（Name 叶靠按名升级：`Runner` + 其 `run` 都 External）；
  - `rust_test.rs:997` `extract_crate的pub_use通配升格`、`rust_test.rs:1035` `pub_use通配升格只对通配前缀生效`；
  - `rust_test.rs:2219` `模块表与use事实采集的可观察面`——注释「`Name` 叶不产 `UseFact`」在 D1 后
    已与代码不符，随本变更修正；
- spec：`openspec/specs/desktop-archi-api/spec.md`「Rust 取数面的模块路径表与 reexport 别名物化」里
  「`Name` 叶维持既有按名升格（`upgrade_reexported` 不动），**不**切路径解析（Name 叶路径解析另案）」
  改写为：Name 叶走路径解析、命中后只登记 exports + 原地升级、`upgrade_reexported` 退役、
  glob 统一解析（glob 事实 / 冲突规则 / 设计留白）。

**估（合并后）**：+250–400 行生产代码（DD1–DD6）、+400 行上下测试、约 +6–10 条新用例；
来源见 §2 与 §7.3（本仓 glob 只有 2 处 `pub use api_gen::*`，无嵌套无多段 → 行为变化只有
「以前静默跳过、现在能解」的 3 个链式叶：`drift::config::{CheckConfig, IgnoreRule}`、
`drift::report::ArchiDriftKind`）。

---

## 5. 失败模式：静默，但方向安全

解析不到就跳过（不猜）；漏掉的后果是**少报 / 少升**，不是假红：

- `apiMissing` 只看 `visibility != TestOnly`（`api/check.rs:305`）→ `CrateOnly` 也算实现，漏解析不造 error；
- `apiUndeclared` 只数 `External`（`api/check.rs:583`）→ 漏解析只是少报一条 warn；
- 旧断言的 `visibility == External` 语义单测会挂（§4 DD8）；
- 旧做法是**全局按名升级**（别处同名符号也被误升 External）→ D2 按路径精确命中可顺手修掉这类假阳性；
- D2 新风险：若选分叉 B（Name 叶克隆），`symbols` 会多出同名重复条目，直接污染 `apiUndeclared`
  与符号集口径。分叉 A 无此风险（已定分叉 A，§7.2）。

**存量报错的处理（已决）**：本变更引起的判据读数变化（新 `apiUndeclared` 名字 / 现有存量债的
涨跌）**不进验收条件**——桌面端更新后由架构 Agent 补目标 schema 的 `properties` 等数据面去修。
本变更只对自身行为负责（不造 `apiMissing` error、不砍 External），**不**改 schema 数据、
**不**加 `ignore` 豁免、**不**回写基线表（spec 已注「基线表是历史快照」）。change 的
`reports/` 读数照常留痕，供后续架构 Agent 取用。

---

## 6. 分期（已合并为一次变更）

| 步 | 内容 | 状态 |
|---|---|---|
| 第一步（D1） | 模块路径表 + **只 Rename 叶**路径解析物化；Name 叶维持 `upgrade_reexported` 按名 | ✔ 已合入并归档（`openspec/changes/archive/2026-12-18-rust-reexport-alias-materialization/`） |
| 第二步（D2 + 统一 glob，**一次变更**） | DD1–DD8（§4）：glob 事实采集 → 模块解析 + 可达闭包 → `declared_pub` 后提升 → exports 展开 glob → Name 叶（分叉 A）→ owner 传播 → `upgrade_reexported` 整段退役 → 锚 / spec 同批改 | ✔ 已决：**不拆步**（§7.1）；设计已定（§7.2–§7.7） |

**为什么合并**：① glob 名字面单独进 exports 没有消费者（本仓 4 条 `as` 别名无一指向 glob 名）；
② `upgrade_reexported` 整段退役不能先于 D2 + glob 进 exports（否则 `Runner` / `run` 掉回
`CrateOnly` → `apiMissing` 开报 error）；③ spec / 版本号 / 源码锚 / change `reports/` 都只改一次；
④ 三块工作全在同一文件（`rust.rs` + `rust_test.rs`），别处零引用。

**过渡期判据（改为改动前后快照对拍，不靠生产代码 A/B）**：

```
改动前：用当前 extract_crate 在 49 个元素语料上跑一遍 → 存每元素 (name, kind, visibility, owner) 集合
改动后：同一份语料再跑 → 逐元素 diff
        每条差异归三类之一：① 真链式再导出修好（drift::config::{CheckConfig, IgnoreRule}、
        drift::report::ArchiDriftKind 等 3 个）② 真同名误升修好（按名升级误伤的别处同名掉回
        CrateOnly）③ 不该有的差异 → 回改
```

---

## 7. 全部已决

> 无开放项。1 / 3 本轮决，2 / 4 / 5 / 6 / 7 此前已决。

1. **是否启动 D2：已决——启动，并与统一 glob 解析合并为一次变更**（§4 DD1–DD8 / §6）。
   - 技术依赖上没有非拆不可的步骤：三块工作全落 `rust.rs` + `rust_test.rs`，别处唯一引用
     `rust_test.rs:1132`（源码锚 `glob_branch.contains("wildcards.push")`，随 DD8 改）。
   - 若团队要一个「行为不变的小 PR」作缓冲，**唯一干净的分割点**是 DD1–DD2（把 ident 名匹配换成
     解析出的 glob 边，行为等价、顺手修多段 glob 撞名与嵌套 glob 丢失）；P2（glob 进 exports）/
     D2 / 退役三块必须一起。

2. **Name 叶命中后的物化语义：已决——分叉 A（不克隆符号）**。理由：

   **分岔的由来**：D1 的 `resolve_aliases` 对 Rename 叶的物化是「克隆目标 → `name = local` →
   `symbols.push` → `exports.insert`」（`rust.rs:478-500`）。它能成立是因为 Rename 叶的 `local`
   是 `as` 别名（`pub use ask::run as flow_run`），`flow_run` 不在 `symbols` 里，必须造一条新符号
   契约才按名字判得到存在。Name 叶的 `local` **就是**目标名（`pub use ask::validate` →
   `local == "validate"`），目标符号已在 `symbols` 里——照抄克隆会造出同名副本。

   ```
   分叉 A（已定）                            分叉 B（否决）
   ask.rs   pub fn validate()  #3            ask.rs   pub fn validate()  #3  ← 仍 CrateOnly
   lib.rs   pub use ask::validate;           lib.rs   pub use ask::validate;
    #3.visibility = External                  push #7 { name:"validate", External } ← 影子副本
    exports[("", "validate")] = #3            exports[("", "validate")] = #7
   symbols 里 validate 仍 1 条               symbols 里 validate 2 条（#3 CrateOnly + #7 External）
   ```

   - **分叉 A**：命中后**不 push**，只 ① `exports.insert((fact.module, fact.local), target_index)`
     （供链式 fact 继续查）；② 原地把 `symbols[target_index].visibility` 按三判定整成
     `in_test` → `TestOnly`；`public ∧ module.reachable` → `External`；其余 `CrateOnly`。
     `file` / `line` / `kind` / `params` / `returns` 保持定义处，`owner` 仍 `None`——这正是 `pub use`
     的语义：**不创造名字，只改变名字对外可达的范围**。
   - **分叉 B（否决）**：语义错位（`pub use` 没有让目标可达，只造了个影子替它过判据），并撞三个面：
     ① `rust_test.rs:2219 模块表与use事实采集的可观察面` 断言 `validate` 恰 1 条；
     ② `api/mod.rs:641 schema_draft` **不去重**，两条同名会拼出重复的 `$defs` / `properties` 键；
     ③ 符号集「一名一条」的口径被破坏，面板计数与 bootstrap 草稿都要另加去重。
     （`apiUndeclared` 有 `sort_unstable + dedup`、`apiMissing` 按 name 判存在——两面不敏感，
     但「不敏感」不等于「可接受」。）

   **分叉 A 的连带义务**（不是白拿的）：

   - `upgrade_reexported`（`:819`）按名全局升级退役（§7.4 已决：**整段**退役），换成「按解析到的 index
     升 External + `owner == 类型名` 的二次传播」；
   - **owner 二次传播在 `expand_inherited` 之后统一做一遍**（继承出来的默认方法那时才存在），
     不散进解析循环；幂等：多条 fact 指向同一 index 重复设 `External` 无害；
   - `pub use a::Sub;`（目标是 `mod` 不是符号）在 `symbols` 里查不到 → 静默跳过，是设计留白，
     须写进 spec（不猜）；
   - 链式（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage →
     parser::coverage::parse_coverage`）要等 exports 登记 + §7.3 的 glob 展开都到位才通。

3. **glob 怎么解析：已决——三条分散通道统一成一套解析**（取代原「导出进表 vs lookup 回退」二选一）。

   **现状三条通道**（§1 末）：① 可达性按 ident 名撞 `mod b`、只对根直接子模块生效；
   ② `collect_glob_types` 收非 Function 名 → 全局按名 `upgrade_reexported`；③ alias 解析空缺
   （`collect_use_facts` 的局部 `wildcards` 丢弃）。

   **统一后**（DD1–DD4）：一条 glob 事实 + 一张表 + 一次闭包，三处都变成同一解析结果的消费方：

   ```
   采集（一处）   GlobFact { module, segments, in_test, public }   （flatten_use_tree 留完整 stack）
                  ModEdge  { parent, child, is_pub, in_test }
                  ModuleEntry.direct + declared_pub
                         │
   ① 路径归一 + 模块解析  resolve_module：crate:: / self:: / super:: / 裸名 → 模块键
                         │  （整段都是模块路径，末段不是名字）
   ② glob 边 source → target（解析不到 / 边界命中 → 跳过）
                         │
   ③ 可达闭包（不动点）   种子根可达；pub mod 边：父可达 → 子可达；
                         glob 边：源可达 ∧ 非 test → 目标模块出线 → 回写 modules[*].reachable
                         │
   ④ 符号可见性后提升     declared_pub ∧ CrateOnly → External；TraitInfo.visibility 同批刷新
                         │
   ⑤ exports 展开 glob    子模块 exports 名字（全 kind）并入父（不动点）
                         │
   ┌─────────────────────┼──────────────────────┐
   别名 / Name 叶解析     owner 传播              （退役）
   ```

   - **名字面含全 kind**：`collect_glob_types` 今天排除 Function，真实 Rust glob 连 `pub fn` 一起
     出线；统一后无此排除（`pub fn` 现在靠 `glob_exported ⇒ reachable` 在声明处拿 `External`，
     本来就不经 upgrade）。
   - **冲突规则**：显式（`direct` / 具名 `pub use`）压 glob；两条 glob 带同名不同 index ⇒ **不登记**
     （lookup 不到就静默跳过，零 panic）。在原「A 平表 / B 递归回退」之外第三条路：展开时判歧义，
     不用表结构表达。
   - **不做 lookup 递归回退**：exports 只建一次表；`lookup_alias_target` 不改递归形态。
   - **`#[cfg(test)]` 与边界**：test 树里的 glob 不喂生产面；glob 目标命中边界模块（不在
     `modules` 表）→ 跳过（`边界名字表可解而不并入父导出集` 的锚不变）。
   - 本仓只有 2 处 glob（`core/archi/lib.rs:40`、`infra/archi/lib.rs:20`，都是
     `pub use api_gen::*`，无嵌套无多段）→ 统一后行为变化只有「以前静默跳过、现在能解」的
     3 个链式叶。

4. **`upgrade_reexported`：已决——整段退役**（不留「按名只做 owner 传播」的半段）。
   - 唯一升级通道变成「按解析到的 index 升 `External`」；`owner == 类型名` 的二次传播搬到
     `expand_inherited` 之后统一做一遍（DD6；继承出来的默认方法那时才存在），幂等（多条 fact
     指向同一 index 重复设 `External` 无害）。
   - 退休清单见 §4 DD7：`upgrade_reexported` 本体、`reexported: Vec<String>`、`collect_reexports`
     的名字半边、`Collected.glob_types` / `collect_glob_types`、`wildcards`（随 DD1 改由
     `Collected.globs` + 解析承载）、`walk_modules` 的 `wildcards` 参数；`extract_crate` 注释
     （`:126-134`）与 `trait_method_symbol` doc（`:1200`）同批改；`rust侧visibility值域三值且零
     unused` 的 20 处锚要重数（抽掉 `:831` / `:835` 两处）。
   - 退休**不**单独切：与 D2、glob 统一解析、owner 传播同一变更（否则 `Runner` / `run` 掉回
     `CrateOnly` → `apiMissing` 开报 error）。
   - 这一条也把 §7.2 分叉 A 的连带义务钉死：**没有「按名」的任何残留**。

5. **spec 改写时机：已决——随本变更一并修改**（非 spec 先行）。
   `openspec/specs/desktop-archi-api/spec.md`「Rust 取数面的模块路径表与 reexport 别名物化」中
   「`Name` 叶维持既有按名升格（`upgrade_reexported` 不动），**不**切路径解析（Name 叶路径解析另案）」
   在同一批里改写为：Name 叶走路径解析、命中后只登记 exports + 原地升级（分叉 A）、
   `upgrade_reexported` 退役（owner 传播改为 External 非 Function 类型名集合）、glob 统一解析
   （GlobFact / 可达闭包 / exports 展开 / 冲突规则 / test 与边界门控）、`pub use a::Sub;`
   （目标为 `mod`）静默跳过为设计留白。

6. **`rust_test.rs:2219` 那条锚的注释失准：已决——随本变更一并修正**（不单独修）。

7. **存量报错：已决——先不管**。本变更引起的判据读数变化（`apiUndeclared` 名单 / 存量债）
   不进验收条件；桌面端更新后由架构 Agent 补数据面（schema `properties` 等）去修。
   本变更不改 schema 数据、不加 `ignore`、不回写基线表；change `reports/` 读数留痕供后续取用
   （细节见 §5）。
