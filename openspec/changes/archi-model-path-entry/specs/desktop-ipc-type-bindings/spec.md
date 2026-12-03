# desktop-ipc-type-bindings Specification（delta: archi-model-path-entry）

## Purpose

`archi_module` 的出线 DTO 随定义重塑做两处字段换面：`ArchiResolvedEntry.via`（`EntryVia`）→ `.absence`（`EntryAbsence`），`ArchiInterfaceAsset` 增 `categories`。两份产物（`bindings.ts` / `bindings.zod.ts`）经同一导出入口再生成；命令清单与 DTO 类型清单的**成员数不变**（`EntryVia` 离场 / `EntryAbsence` 进场，一个换一个；`ArchiInterfaceAsset` 是既有类型加字段）。

## MODIFIED Requirements

### Requirement: archi 模块三资产的出线 DTO 面

`archi_module` 的响应体是出线 DTO（`ArchiModuleDetail`），本能力给它登记**三资产事实**字段与出线类型，两份产物（`bindings.ts` / `bindings.zod.ts`）SHALL 经同一导出入口再生成：

| 项 | 形态 | 语义 |
|---|---|---|
| `ArchiModuleDetail.assets` | `ArchiAssetSet` | 三份资产的结构面（拓扑 / 接口 / 文档），三段各自 `present` |
| `ArchiModuleDetail.reading` | `String` | 一句话读法指引（静态文本） |
| `ArchiAssetSet` | `{ topology: ArchiTopologyAsset, interface: ArchiInterfaceAsset, doc: ArchiDocAsset }` | 聚合类型 |
| `ArchiTopologyAsset` | `{ file, line, out, in }` | 模型声明位置与出入度数 |
| `ArchiInterfaceAsset` | `{ path: String \| null, present: bool, bytes: u64, ops: String[], types: String[], reexports: String[], **categories: Record<String, number>**, abstract: String }` | 接口键名摘要（**零 content**）+ `$defs` 形状分布 |
| `ArchiDocAsset` | `{ path: String \| null, present: bool, bytes: u64, lines: u32, headings: String[] }` | 文档段名与体量（**零正文**） |
| `ArchiResolvedEntry` | `{ path: String \| null, **absence: EntryAbsence \| null**, problem: String \| null }` | 入口三态的投影（本变更） |
| `EntryAbsence` | `"undeclared" \| "disabled"` | 新增出线枚举（本变更） |

- **`via` → `absence`（本变更）**：`EntryVia`（`explicit` / `convention`）整枚举离场——`convention` 无产出者（约定候选已删）、`explicit` 退化为 `path.is_some()` 的同义反复。`ArchiResolvedEntry` 的字段名、三字段形状与「字段不省略」纪律不变；`absence` 只在「未声明」/「`"none"`」两态非 `null`，有值且形态合法时为 `null`（`path` 非空）。**前端当前不读该字段**（已核实），零渲染改动；3 处测试夹具的 `resolvedEntry` 字面量随动。
- **`ArchiInterfaceAsset.categories`（本变更）**：`$defs` 形状分布（键集合 `reexport` / `class` / `enum` / `variant` / `scalar` / `object`；零值键可省可留），与 `def_shape` **同源**（`api::mod` 内 `fn` → `pub(crate)`，消费者改为 `dto::interface_asset`）。它是 `INDEX.toml` 删除后唯一搬位的列：MUST NOT 以「前端暂不渲染」为由省略出线——绑定生成与 `archi_module` 都读它。
- **只增字段、不改既有字段**：`ArchiModuleDetail` 既有字段（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash`）的名字、类型、顺序 MUST NOT 变化；`ArchiApiRef` 四字段零变化。**`EntryVia` 的离场是唯一成员删减**，`EntryAbsence` 同批进场（`DTO_TYPES` / `ARCHI_DTO_TYPES` 的**成员数不变**，只换名）。
- **零新命令**：本变更不新增 IPC 命令——`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 三份清单 SHALL 零变化；`DTO_TYPES` 与 `ARCHI_DTO_TYPES` 的两份清单 SHALL 以 `EntryAbsence` 替换 `EntryVia`（字典序位置随名变化，断言同批核对；真实判据是「清单条目名与生成物逐名命中」）。
- **枚举面同批**：`ElementKind` 的联合由四值收为三值（`domain` 离场）；`ArchiApiFindingKind` 零变化（仍十一值）。两者 SHALL NOT 进两份 DTO 清单（它们不是 DTO 类型），其变化只体现在 `bindings.ts` / `bindings.zod.ts` 的联合成员上。
- **生成物零手改**：全部条目 SHALL 来自 `bindings:export`（提交前人工核对 `git diff`；`check` 链只前置重导出、不做生成物比对）。
- **zod 面同随**：`bindings.zod.ts` 的 `resultSchemas` / DTO schema SHALL 含新字段与新类型；`degraded(...)` 标记面零新增（`categories` 是 map、`EntryAbsence` 是二值枚举，全可表达）。

#### Scenario: 两处字段换面在案

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查两份产物
- **THEN** `bindings.ts` 含 `export type EntryAbsence =` 且 `ArchiResolvedEntry` 含 `absence`、不含 `via`；`ArchiInterfaceAsset` 含 `categories: Record<string, number>`；`bindings.zod.ts` 含对应 schema 且挂在 `archi_module` 的 `resultSchemas` 表项上

#### Scenario: 清单守卫对拍

- **WHEN** 运行 `bindings/mod_test.rs` 的清单守卫
- **THEN** `DTO_TYPES` / `ARCHI_DTO_TYPES` 的成员数**不变**（`EntryAbsence` 替换 `EntryVia`，按字典序落位）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化；`ElementKind` 联合三值（`domain` 零命中）；删掉任一新条目即红并点名

#### Scenario: 重导出幂等

- **WHEN** 连续两次执行导出入口而不改任何 Rust 类型
- **THEN** 第二次导出后 `git diff` 为空；生成目录只含本次变更产生的可归因差异（`absence` / `categories` / `ElementKind`）

#### Scenario: 前端零渲染改动

- **WHEN** 审查 `use-archi-module.ts` 与契约面板对 `resolvedEntry` 的消费
- **THEN** 两者零命中 `via` / `absence`（当前不读该字段）；画布与面板渲染零 diff；唯一随动是测试夹具的类型字面量

## Module Contract

### 模块增量：两处 DTO 换面（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/dto.rs` | 出线类型 | `EntryAbsence`（`undeclared` / `disabled`，`specta::Type` + `ALL` + `as_str`）；`ArchiResolvedEntry.absence` 替换 `.via`；`ArchiInterfaceAsset.categories: BTreeMap<String, usize>`；`ElementKind` 三值 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 清单守卫 | `DTO_TYPES` / `ARCHI_DTO_TYPES` 以 `EntryAbsence` 换 `EntryVia`（成员数不变、字典序落位）；`ElementKind` 联合三值 |
| `packages/desktop/src/types/generated/bindings.ts` / `.zod.ts` | 生成物 | 重导；`EntryVia` 零命中、`EntryAbsence` 与 `categories` 在场 |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.ts` 与测试夹具 | 消费面 | 零逻辑改动；3 处 `resolvedEntry` 字面量补 `absence: null` |

### API: 出线类型（两处）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiResolvedEntry` | `via` → `absence` | 三字段形状不变；`absence` 两值 + `null` |
| `ArchiInterfaceAsset` | + `categories` | `$defs` 形状分布 |
| `EntryAbsence` | 新增 / `EntryVia` 删除 | 成员数一换一 |
| `ElementKind` | 4 → 3 | `domain` 离场 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 命令清单 | 九命令零变化 |
| IPC 信封 / zod prelude | 零改动 |
| 前端渲染 | 零改动（当前不读 `resolvedEntry` / `categories`） |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-ipc-type-bindings:303` 行内的 `ArchiInterfaceAsset` 形态 | 七字段（无 `categories`） | 八字段（含 `categories`） |
| `desktop-ipc-type-bindings` 同 requirement 的「只增字段、不改既有字段」句 | `resolvedEntry` 零变化 | `resolvedEntry` 的 `via` → `absence` 是本变更唯一换面 |
| `desktop-ipc-type-bindings:363+` Module Contract 历史行 | 清单长度历史读数 | 历史增量留档 |
