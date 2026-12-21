# DD10 过渡期快照对拍（rust-extractor-name-leaf-path-resolution）

> 目的（design DD10 / AC-4 / AC-5）：改动前后各对同一份模型语料跑一次 `extract_element`
> （Rust 分支即 `rust::extract_crate`），逐元素比 `(name, kind, visibility, owner)` 集合，
> 每条差异归 ① 真链式再导出修好 / ② 真同名误升修好 / ③ 其余（应回改实现）。
> 对拍手段为**临时用例**（跑完已删除、不入仓）：在 `api` 模块下临时挂 `tmp_dd10_test.rs`
> （`#[cfg(test)] mod tmp_dd10_test;`），逐元素调 `api::extract::extract_element`——与
> `api/api/mod.rs::element_symbols`（`api/check.rs` 判据取数面）逐字同一条调用。

## 语料与基线

| 项 | 值 |
|---|---|
| 语料 | 模型 `elements` 里 `path` 非空的 **49** 个元素（`element_symbols` 的射程门：空 `path` 不进接口面） |
| 其中入口可解析（`EntryState::Resolved`） | **18**（全部 Rust 入口 `.rs`） |
| 其中产出 ≥1 符号 | **16**（`Backend` / `Backend.Tools.ExportBindings` 入口仅 `main.rs`，两侧均 0 符号；其余 31 个无入口元素两侧均空集） |
| 基线（改动前） | HEAD `7d6a85bf679e`，另建临时 git worktree 检出后跑（同一份临时用例） |
| 改动后 | 当前工作区（`rust.rs` / `rust_test.rs` / `package.json` 的改动面） |
| 读数落盘 | `before.tsv` / `after.tsv`（每行 `ELEMENT <fqn> <count>` 或 `SYMBOL <fqn> <name> <kind> <visibility> <owner>`，集合去重后字典序；末行 `CORPUS <元素数> <可解析入口数>`） |

## 对拍读数

- 逐元素符号数：**16 个元素全部 before == after**（零增零减；`symbols` 无克隆新增，`Name` 叶分叉 A 成立）。
- 元素集合差：**56 条 `(name, kind, visibility, owner)` 差异**（`name` / `kind` / `owner` 逐字不变，
  **只有 `visibility` 变了**：50 + 4 + 2）。无 `External → CrateOnly` 掉级、无符号丢失
  （AC-5「不砍 External、不造 apiMissing error」在语料面成立）。
- 差异分布（3 个元素）：

| 元素 | 差异条数 | 变动 | 归类 |
|---|---|---|---|
| `Backend.Core.Workflow` | 50 | `CrateOnly → External`（41 个具名符号：23 Type / 1 Enum / 1 Trait / 16 自由 fn；+ 9 个 owner 成员：`WorktreePort::{add_worktree, branch_exists, delete_branch, placement, probe, remove_worktree, run_install, tracked_at_head}` 与 `SessionAnchors::new`） | **①** |
| `Backend.Infra.Exec` | 2 | `CrateOnly → External`（`LiveSink::new` / `LiveSink::absorb`） | **①**（owner 传播，见下） |
| `Backend.Core.Orchestration` | 4 | `External → TestOnly`（`deliver` 的 4 个 test impl 方法：`GuardNotifier` / `RecordingNotifier` / `SwallowingNotifier` / `WalkerNotifier`） | **②** |
| 其余 13 个有符号元素（含 `Backend.Core.Archi` 420 条、`Backend.Shell` 216 条、`Backend.Infra.Store` 244 条…） | 0 | 零 diff | — |

### ① 真链式再导出修好（50 + 2 = 52 条）

`Backend.Core.Workflow`（50）：`write/mod.rs`（`pub mod write`）的 `pub use phase_table::{phase_table,
PhaseDefinition, …}` / `pub use archive::{archive, …}` / `pub use worktree::{WorktreePort, InstallRun, …}`
等**具名 `pub use` 链**指向私有文件模块（`mod archive;` / `mod phase_table;` / `mod worktree;` …）里的
`pub` 项。旧实现只按名升级（`upgrade_reexported`）且名字面只覆盖 crate 根一层 → 这些符号停在
`CrateOnly`；新管线走 Name 叶路径解析原地升级（`resolve_aliases`）→ `External`，其成员的 9 条由
`propagate_owners`（`WorktreePort` / `SessionAnchors` 变 `External` 后同步出线）一并修好。

`Backend.Infra.Exec`（2）：`LiveSink` 是 crate 根 `pub struct`（`External`），`new` / `absorb` 为
`impl LiveSink` 的 `pub(crate) fn`（walk 时 `CrateOnly`）。旧 `upgrade_reexported` 的 owner 臂只认
「名字在 `reexported` 里的非函数符号」，`LiveSink` 不在 `pub use` 名字表里 ⇒ 其成员停在 `CrateOnly`。
新 `propagate_owners`（DD7 / delta spec 明文：`external_types` = `External ∧ kind != Function` 的符号名，
`owner ∈ external_types ⇒ External`）按接收类型判可达性 ⇒ 2 条出线。契约未对成员自身声明可见性设门槛
（`Visibility::CrateOnly` 同时覆盖 `pub(crate)` 与私有模块 `pub`——与设计为类型那一侧引入 `declared_pub`
要解决的同一个不可分辨问题一致，本相位按契约实现、不改契约）。

### ② 真同名误升修好（4 条）

`Backend.Core.Orchestration`（4）：`lib.rs:24 pub use notify::{deliver, …}` 让旧 `upgrade_reexported`
的**按全局名**把仓内所有叫 `deliver` 的符号一起升 `External`——连 `control_test.rs`（`#[cfg(test)] mod
control_test;`）里 `impl RunNotifier for GuardNotifier` 等 4 个测试替身的方法也被误升。新规则下按名升级
整段退役：真 `deliver`（自由 fn）由 Name 叶路径解析原地升 `External`（零 diff，前后皆 `External`）、
`RunNotifier::deliver`（trait 方法）同前，4 个 test impl 方法回到 `TestOnly`（`propagate_owners` 对
`TestOnly` 不下沉）。这是修正，**不是回归、不回改**。

### ③ 其余 → 回改实现

**0 条**。

## 与判据读数的一致性

`reports/archi/` 前后两份读数（`20261221T0633307754232Z.json` 基线 / `20261221T0714045364899Z.json`
实现后）的 `apiFindings` 逐 kind 计数一致（75 条 = `apiEntryMissing` 30 / `apiUndeclared` 1 /
`docMissing` 23 / `schemaMissing` 21）：`External` 只增不减（+52）而无新 `apiUndeclared`／`apiMissing`，
与 AC-5 口径相符。
