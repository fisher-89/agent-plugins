# desktop-ipc-type-bindings（delta）

> 基线：`openspec/specs/desktop-ipc-type-bindings/spec.md`。**本变更**：MODIFIED ×1（archi 模块三资产的出线 DTO 面——`categories` 键集合六键 → 八键；DTO 类型形状零变化）。归档时 MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## MODIFIED Requirements

### Requirement: archi 模块三资产的出线 DTO 面

`archi_module` 的响应体 SHALL 为出线 DTO `ArchiModulePage`（`{ detail, slice, rollup }` 三段嵌套，见 `desktop-archi-model`「IPC 命令面契约（七命令）」）——`detail` 段是既有 `ArchiModuleDetail`，本能力给它登记**三资产事实**字段与出线类型，并同批登记 `slice` / `rollup` 两段的出线类型；两份产物（`bindings.ts` / `bindings.zod.ts`）SHALL 经同一导出入口再生成：

| 项 | 形态 | 语义 |
|---|---|---|
| `ArchiModulePage` | `{ detail: ArchiModuleDetail, slice: { elements: ArchiElement[], relations: ArchiRelation[] }, rollup: { outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] } }` | `archi_module` 的返回页（本变更）：三段嵌套、不平铺；无 `counts` / 无 `truncated`；`slice` / `rollup` 容器为嵌套内联形状（只新增两个具名 DTO 类型） |
| `ArchiRollupGroup` | `{ target: String, description: String, apis: String[], types: String[], edges: { from: String, to: String }[] }` | 汇总组（本变更）：`apis` / `types` 为组内并集去重字典序；`edges` 为贡献叶子边（`(from, to)` 唯一） |
| `ArchiModuleDetail.assets` | `ArchiAssetSet` | 三份资产的结构面（拓扑 / 接口 / 文档），三段各自 `present` |
| `ArchiModuleDetail.reading` | `String` | 一句话读法指引（静态文本） |
| `ArchiAssetSet` | `{ topology: ArchiTopologyAsset, interface: ArchiInterfaceAsset, doc: ArchiDocAsset }` | 聚合类型 |
| `ArchiTopologyAsset` | `{ file, line, out, in }` | 模型声明位置与出入度数（本变更：`out` / `in` 语义换为汇总组数，形状不变） |
| `ArchiInterfaceAsset` | `{ path: String \| null, present: bool, bytes: u64, ops: String[], classes: String[], types: String[], reexports: String[], **categories: Record<String, number>**, abstract: String, reexportedAs: ArchiReexportAlias[] }` | 接口键名摘要（**零 content**）+ `$defs` 形状分布；`classes` 收带 `x-class` 的顶层内联与 `$defs` 条目；`ops` 收带 `x-function` 的键与 op reexport 键；`reexportedAs` 为一跳再导出别名（见「ArchiInterfaceAsset 再导出别名字段出线」） |
| `ArchiDocAsset` | `{ path: String \| null, present: bool, bytes: u64, lines: u32, headings: String[] }` | 文档段名与体量（**零正文**） |
| `ArchiResolvedEntry` | `{ path: String \| null, **absence: EntryAbsence \| null**, problem: String \| null }` | 入口三态的投影（本变更） |
| `EntryAbsence` | `"undeclared" \| "disabled"` | 新增出线枚举（本变更） |

- **`via` → `absence`（本变更）**：`EntryVia`（`explicit` / `convention`）整枚举离场——`convention` 无产出者（约定候选已删）、`explicit` 退化为 `path.is_some()` 的同义反复。`ArchiResolvedEntry` 的字段名、三字段形状与「字段不省略」纪律不变；`absence` 只在「未声明」/「`"none"`」两态非 `null`，有值且形态合法时为 `null`（`path` 非空）。**前端当前不读该字段**（已核实），零渲染改动；3 处测试夹具的 `resolvedEntry` 字面量随动。
- **`ArchiInterfaceAsset.categories`（本变更）**：`$defs` 形状分布（键集合八键 `reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`；零值键可省可留），与 `def_shape` **同源**（`api::mod` 内 `fn` → `pub(crate)`，消费者改为 `dto::interface_asset`）。它是 `INDEX.toml` 删除后唯一搬位的列：MUST NOT 以「前端暂不渲染」为由省略出线——绑定生成与 `archi_module` 都读它。**键集合由六键扩为八键（+ `array` / `map`）**：DTO 类型形状零变化（仍 `Record<string, number>`），`bindings:export` 重导只让 `ArchiInterfaceAsset` 的文档注释行随动（`dto.rs` 文档列举随动）。
- **三段嵌套、`detail` 字段面零变化（本变更）**：`ArchiModuleDetail` 既有字段（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash`）的名字、类型、顺序 MUST NOT 变化（只成为 `ArchiModulePage.detail` 段）；`slice` / `rollup` 与 `detail` **并列嵌套**，MUST NOT 平铺进 `ArchiModuleDetail`；`ArchiApiRef` 四字段零变化。**`EntryVia` 的离场是 `resolvedEntry` 面的唯一成员删减**，`EntryAbsence` 同批进场；本变更的 DTO 成员变化为删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`（见「archi_module 返回页与新出线 DTO 的清单随动」）。
- **命令面换数（本变更）**：本变更命令面 8 → 7（`archi_relation` 退役、零新增命令）——`COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7；`DTO_TYPES` / `ARCHI_DTO_TYPES` 删 `ArchiRelationDetail`、按字典序增 `ArchiModulePage` / `ArchiRollupGroup`（121 → 122 / 26 → 27，断言同批核对；真实判据是「清单条目名与生成物逐名命中」）。
- **枚举面同批**：`ElementKind` 的联合由四值收为三值（`domain` 离场）；`ArchiApiFindingKind` 零变化（仍十一值）；`ArchiDriftKind` 零变化（仍十值）。三者 SHALL NOT 进两份 DTO 清单（它们不是 DTO 类型），其变化只体现在 `bindings.ts` / `bindings.zod.ts` 的联合成员上。
- **生成物零手改**：全部条目 SHALL 来自 `bindings:export`（提交前人工核对 `git diff`；`check` 链只前置重导出、不做生成物比对）。
- **zod 面同随**：`bindings.zod.ts` 的 `resultSchemas` / DTO schema SHALL 含新字段与新类型；`degraded(...)` 标记面零新增（`categories` 是 map、`EntryAbsence` 是二值枚举、`edges` 是对象数组，全可表达）。

#### Scenario: 两处字段换面在案

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查两份产物
- **THEN** `bindings.ts` 含 `export type EntryAbsence =` 且 `ArchiResolvedEntry` 含 `absence`、不含 `via`；`ArchiInterfaceAsset` 含 `categories: Record<string, number>`；`bindings.zod.ts` 含对应 schema 且挂在 `archi_module` 的 `resultSchemas` 表项（`ArchiModulePage` 的 `detail` 字段）上

#### Scenario: 清单守卫对拍

- **WHEN** 运行 `bindings/mod_test.rs` 的清单守卫
- **THEN** `COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27（删 `ArchiRelationDetail`、按字典序增 `ArchiModulePage` / `ArchiRollupGroup`，以实测核对）；`ElementKind` 联合三值（`domain` 零命中）；删掉任一在册条目即红并点名

#### Scenario: 重导出幂等

- **WHEN** 连续两次执行导出入口而不改任何 Rust 类型
- **THEN** 第二次导出后 `git diff` 为空；生成目录只含本变更产生的可归因差异（`ArchiModulePage` / `ArchiRollupGroup` 进场、`ArchiRelationDetail` / `commands.archiRelation` 离场）

#### Scenario: 前端零渲染改动

- **WHEN** 审查 `use-archi-module.ts` 与契约面板对 `resolvedEntry` 的消费
- **THEN** 两者零命中 `via` / `absence`（当前不读该字段）；画布与面板渲染零 diff；唯一随动是测试夹具的类型字面量

## Module Contract

本能力**仅规格表述随动**：DTO 类型形状零变化，绑定生成物零类型差异。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Core.Archi`（`crates/core/archi/src/dto.rs`） | 出线类型 | `ArchiInterfaceAsset.categories: BTreeMap<String, usize>` 形状逐字不变；文档注释六形状列举改八形状（+ `array` / `map`） |
| `Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/bindings.ts`） | 生成物再生 | `bindings:export` 重导后仅 `ArchiInterfaceAsset` 文档注释行随动；`Record<string, number>` 类型面与 `bindings.zod.ts` 零差异 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|------|------|------|
| `DTO_TYPES` / `ARCHI_DTO_TYPES` / `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` | 零改动 | 零新类型、零新命令（`categories` 键集合是取值域，不进类型成员） |
| `bindings.zod.ts` | 零改动 | `categories` 是 `Record<string, number>`，键集合不编码进 schema |
