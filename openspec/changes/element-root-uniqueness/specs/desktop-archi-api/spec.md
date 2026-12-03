# desktop-archi-api Specification（delta: element-root-uniqueness）

## Purpose

生成面新增一条**存储层前提**：两个元素 MUST NOT 声明同一条归一 `path`。它正是既有「入口跨元素 MUST NOT 解析到同一文件」判据在下游的成立前提——同根 + 同约定入口 ⇒ 入口候选集相同 ⇒ 双方互相判 `EntryState::Invalid(Duplicated)` ⇒ `render_all` 对双方都跳过 ⇒ 双双零生成物（契约面看着在、编译期看不到任何导出）。闸因此开在渲染批入口 `workspace_render`，位置在元素表之后、契约装载之前。

- **不变面**：入口解析链三态与四条判据、生成物落点（入口同级）与三候选并集归属、契约资产形态与写闸九道、`bootstrap` 双草稿、三类差异、`ApiError` 封闭三值、`paths.rs` 既有归一判据——全部逐字保留。
- **零外部面**：`duplicate_root` / `RootConflict` 为 `pub(crate)`，不进 schema、不进 IPC、不进绑定（先例：`is_rust_keyword` 同款登记、不计入公共 API）。
- **零存量红**：本仓 54 元素 / 52 条 `path`、归一后重复根 0 处 ⇒ 闸落地即绿，零迁移。

## ADDED Requirements

### Requirement: 元素根唯一（生成前置闸）

两个元素 MUST NOT 声明同一条归一根。判据 SHALL 由 `api::paths::duplicate_root` 单点给出（`pub(crate)`，不计入公共 API），签名 SHALL 泛化到「元素 FQN + `path` 列表」的迭代器，使两个调用方（元素表投影 / 写面已装载的模型）各投影一行即可复用，MUST NOT 为其中一方另建元素表：

```rust
pub(crate) struct RootConflict { pub path: String, pub fqns: Vec<String> }
pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict>
where I: IntoIterator<Item = (&'a str, &'a [String])>
```

归一 SHALL 复用既有单点（`paths::normalize_root`，经 `checked_root` 取用）：`\` → `/`、剥前导 `./`、去尾 `/`，**MUST NOT 去扩展名**；MUST NOT 出现第二份 trim / 前缀判定。归组与排序：`root → FQN 集`（去重），收集 `len ≥ 2` 的项，按归一 `path` 字典序输出，两侧 FQN 字典序。

六条口径 SHALL 逐条成立：

| 口径 | 决定 | 理据 |
|---|---|---|
| 非法形态（`checked_root` 为 `None`） | **跳过** | 派生不出入口 ⇒ 既不产生成物也不产歧义，报它超射程 |
| 同元素重复声明同一条 `path` | **不报** | 归属索引按 FQN 去重 ⇒ 不产 `Ambiguous`，报它零收益 |
| 前缀嵌套（`a/` 与 `a/b/`） | **不报** | 合法父子形态，最长前缀本就能裁决 |
| 同 `path` 但两元素声明不同 `entry` | **仍报** | 归属坏了 design / test-design 就判不出模块；生成面侥幸能跑不是理由 |
| 三写法（`./x/` / `x\` / `x`） | **归一后同根即报** | 与归属面 / 文件树同源归一 |
| 目录型根与文件型根主干重合 | **不报** | 不同量纲，属归属面的 `Ambiguous`，不在根唯一面 |

闸位与错误面：

- 闸 SHALL 位于 `workspace_render` 的既有装配序——`elements_of`（模型结构诊断 fail-closed）**之后**、`load_contracts`（读接口定义）**之前**；冲突非空 ⇒ `Err(ApiError::Element(文案))`，MUST NOT 新增 `ApiError` 变体（封闭三值不动），MUST NOT 产出半真结果。
- 文案 SHALL 三行可读：首行「元素根重复（共 N 处）：」、逐处「`<path>` 由 `A` / `B` 同时声明」、末行给处置出口（「两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；改模型，不要改实现」）；MUST NOT 截断（重复根罕见，且口径已保证「同元素多 `path`」不误报）。
- 闸 SHALL 覆盖 `workspace_render` 的全部消费路径（agent 工具 `archi_generate`、`ApiGenerate` 步、`api::artifact_check` 的调用方、命令层生成）——因为它是全仓唯一的渲染批入口；MUST NOT 在任一消费面另判一次。
- 三处**故意不进闸**：`bootstrap`（起草契约不需要生成物，起草不能被模型错误阻断）、`api_ref` / `api_ref_of`（投影面不 `Err`）。MUST NOT 把闸下沉到 `elements_of`（那会让 `bootstrap` 与投影一并 `Err`）。
- `render_all` SHALL 保持纯函数（输入快照、输出应生成集），闸 MUST NOT 落在它内部；也 MUST NOT 落在 `load_contracts` 之后（白读一遍 schema 才发现模型坏）。

#### Scenario: 重复根即 Err 且零写盘

- **WHEN** 模型内两元素各声明同一归一根（`src/aa/` 与 `src/aa`），盘上有该模型、无任何 `.schema.json`，调用 `workspace_render`
- **THEN** 返回 `Err(ApiError::Element)`，文案含「元素根重复（共 1 处）」、两个 FQN 与归一 `path`；磁盘字节与所有目标 `mtime` 与调用前逐项相等（零生成物落盘），且接口定义的读盘次数为 0（闸在 `load_contracts` 之前）

#### Scenario: 单元素多 path 不 Err

- **WHEN** 模型内恰一个元素声明五条 `path`（同目录五文件，本仓 `Desktop.Shell` 形态），其余元素各一条互不相同
- **THEN** `workspace_render` 返回 `Ok`，本轮生成结果与不声明这五条 `path` 时逐项一致（闸只判跨元素）

#### Scenario: 三写法归一后同根

- **WHEN** `A` 声明 `./src/aa/`、`B` 声明 `src\aa`、`C` 声明 `src/aa/`（三者归一后同根）
- **THEN** 恰一处冲突，`fqns` 为三个 FQN 的字典序、`path` 为归一后的 `src/aa`；把 `C` 改成 `src/bb/` 后该冲突变为 `[A, B]` 两项

#### Scenario: 前缀嵌套与成因 2 不报

- **WHEN** 模型内 `A` 声明 `src/aa/`、`B` 声明 `src/aa/b/`（父子嵌套），另有一例目录型根 `views/welcome-view` 与文件型根 `views/welcome-view.tsx` 并存
- **THEN** `duplicate_root` 两处皆空、`workspace_render` 返回 `Ok`；目录 / 文件主干重合的归属不确定性仍由归属面的 `Ambiguous` 单点表达（MUST NOT 在根唯一面重复判定）

#### Scenario: bootstrap 不受闸影响

- **WHEN** 在同一个含重复根的模型上调用 `api::bootstrap`（或经 `archi_api` 的 `bootstrap` 动作）
- **THEN** 仍返回该元素的 schema / doc 双草稿，零 `Err`；同一 root 的 `workspace_render` 仍 `Err`——两者口径分叉是刻意的（起草不许被模型错误阻断）

## Module Contract

### Function: `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RootConflict` | 新增 | `pub(crate) struct { path: String, fqns: Vec<String> }`——归一后的根 + 字典序去重的 FQN 集；进程内类型，零 serde / 零 specta / 零线面 |
| `duplicate_root` | 新增 | `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>`：逐元素逐条 `path` → `checked_root` → 归组 → `len ≥ 2` → 按 `path` 字典序；非法形态与同元素重复跳过；归一复用既有单点（禁止第二份 trim） |
| `normalize_root` / `checked_root` / `entry_candidates` / `resolve` / `duplicate_of` | 零改动 | 归一、入口候选、入口解析、入口跨元素唯一的判据逐字不变；本变更只在它们之上加一层根唯一 |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/api/render.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `workspace_render` | 换面 | `(root) -> Result<Vec<GeneratedFile>, ApiError>`：`elements_of` → **`paths::duplicate_root`（冲突非空即 `Err(ApiError::Element)`）** → `load_contracts` → `render_all`；纯读盘、零写盘、零 spawn 逐字不变 |
| 模块文档头 | 换面 | 「fail-closed 来自 `elements_of`」改为两处（结构诊断 ∨ 元素根重复）；`bootstrap` 不在闸内的理由写入文档头 |

### API: 生成物驱动面（四条消费路径，签名零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `api::artifact_check` / `api::diff::compare` | 零改动 | 签名与装配不变；`Err` 面因 `workspace_render` 的闸多一个成因（元素根重复），错误类型仍为 `ApiError` 封闭三值 |
| `archi_generate` 工具 / `ApiGenerate` 步 / 命令层生成 | 零改动（调用点不变） | 三处都经 `workspace_render`，闸对它们自动生效；工具/步侧的失败呈现归 `desktop-archi-agent` 与 `desktop-change-orchestration` |
| `api::bootstrap` / `api::api_ref` / `api::api_ref_of` | 零改动 | 三处刻意不进闸（起草与投影不被模型错误阻断）；`bootstrap` 的入参形态与双草稿内容逐字不变 |
| `crates/core/archi/src/api/mod.rs` 的 `ApiError` | 零改动（仅 doc） | 仍封闭三值；`Element` 的 doc 补「∨ 元素根重复（见 `workspace_render`）」，MUST NOT 新增第四变体 |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` 的三条命令串 | 零改动 | `api:export` / `api:check` / `check` 逐字不变（`version` +1 patch 归 proposal 的版本纪律） |
| `.dev-team/architecture/models/**` 的两份 `.schema.json` | 零改动 | `duplicate_root` / `RootConflict` 是 `pub(crate)`，不跨元素边界、不进 `$defs`、不进任何操作签名 |
| 生成物（`.i.rs` / `.i.ts` / `INDEX.toml`） | 零改动 | 零导出变化 ⇒ 逐字节不变 |
