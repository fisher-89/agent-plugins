## ADDED Requirements

### Requirement: ArchiInterfaceAsset 再导出别名字段出线

`archi_module` / `archi_detail` 共用的出线 DTO `ArchiInterfaceAsset` SHALL 增 `reexportedAs` 字段并新增出线类型 `ArchiReexportAlias`，两份产物（`bindings.ts` / `bindings.zod.ts`）经同一导出入口再生成（本要求对「archi 模块三资产的出线 DTO 面」是**纯增量**：只增字段与类型，既有字段名、类型、顺序 MUST NOT 变化）：

| 项 | 形态 | 语义 |
|---|---|---|
| `ArchiInterfaceAsset.reexportedAs` | `ArchiReexportAlias[]`（字段不省略；`present = false` 时为空数组） | 接口面的一跳再导出别名（父链扫描；定义与算法归 `desktop-archi-agent`） |
| `ArchiReexportAlias` | `{ name: String, element: String, alias: String }`（`specta::Type` + `serde(rename_all = "camelCase")`） | `name` 本元素内的名字（op 名或 `$defs` 名）、`element` 再导出方 FQN、`alias` 再导出名 |

- **只增不改**：`ArchiInterfaceAsset` 既有字段（`path` / `present` / `bytes` / `ops` / `classes` / `types` / `reexports` / `categories` / `abstract`）的名字、类型、顺序逐字不变；`reexportedAs` 声明序在 `abstract` 之后。`ops` 的**收集口径**扩到「带 `x-function` ∨ op reexport」是后端投影面的事，DTO 形状不变（仍 `String[]`）。
- **清单守卫同批随动**：`bindings/mod_test.rs` 的 `DTO_TYPES` 与 `ARCHI_DTO_TYPES` SHALL 各 +1（`ArchiReexportAlias` 按字典序插入，邻位以清单实际字面为准）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 三份清单 SHALL 零变化（零新 IPC 命令）；长度断言与新条目名断言同批更新，尾部追加序断言不动（不是尾部追加）；「清单条目名与生成物逐名命中」仍是真实判据。
- **生成物零手改**：`bindings.ts` / `bindings.zod.ts` 全部条目 SHALL 来自 `bindings:export`（提交前人工核对 `git diff`；`check` 链只前置重导出、不做生成物比对）；`bindings.zod.ts` 的 `resultSchemas` 表项挂在 `archi_module` 上，`degraded(...)` 标记面零新增。
- **零新命令 / 零新枚举**：不新增 IPC 命令；`ArchiApiFindingKind`（十一值）与 `ArchiDriftKind`（九值）零变化；`DTO_TYPES` / `ARCHI_DTO_TYPES` 之外的清单零变化。

#### Scenario: 两处字段在导出产物在场

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查两份产物
- **THEN** `bindings.ts` 含 `export type ArchiReexportAlias =` 且 `ArchiInterfaceAsset` 含 `reexportedAs: ArchiReexportAlias[]`；`bindings.zod.ts` 含 `ArchiReexportAlias` 的具名 schema 与 `ArchiInterfaceAsset` 对应的 `reexportedAs` 字段 schema，并挂在 `archi_module` 的 `resultSchemas` 表项上；既有字段定义逐字不变

#### Scenario: 清单守卫对拍

- **WHEN** 运行 `bindings/mod_test.rs` 的清单守卫
- **THEN** `DTO_TYPES` 与 `ARCHI_DTO_TYPES` 各 +1 且 `ArchiReexportAlias` 按字典序落位；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化；删掉任一新条目即红并点名；长度断言只作连带核对（语义判据仍是逐名命中）

#### Scenario: 重导出幂等

- **WHEN** 连续两次执行导出入口而不改任何 Rust 类型
- **THEN** 第二次导出后 `git diff` 为空；生成目录只含本次变更产生的可归因差异（`ArchiReexportAlias` / `reexportedAs`）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/dto.rs` | 出线 DTO 定义单点 | 新增 `ArchiReexportAlias { name, element, alias }`（`specta::Type` + `rename_all = "camelCase"`）；`ArchiInterfaceAsset` 增 `reexportedAs: Vec<ArchiReexportAlias>`（声明序在 `abstract` 之后）；既有字段零改动 |
| `packages/desktop/src/types/generated/bindings.ts` | 生成物（入库，勿手改） | 新类型 `ArchiReexportAlias` + `ArchiInterfaceAsset.reexportedAs`；随 `bindings:export` 再生 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | 第二产物（入库，勿手改） | `ArchiReexportAlias` 具名 schema 与 `reexportedAs` 字段 schema，挂 `archi_module` 的 `resultSchemas` |
