## MODIFIED Requirements

### Requirement: archi 模块三资产的出线 DTO 面

`archi_module` 的响应体 SHALL 为出线 DTO `ArchiModulePage`（`{ detail, slice, rollup }` 三段嵌套）——`detail` 段是既有 `ArchiModuleDetail`，本能力给它登记**三资产事实**字段与出线类型，并同批登记 `slice` / `rollup` 两段的出线类型；两份产物（`bindings.ts` / `bindings.zod.ts`）SHALL 经同一导出入口再生成：

| 项 | 形态 | 语义 |
|---|---|---|
| `ArchiModulePage` | `{ detail, slice, rollup }` | 三段嵌套、不平铺；无 `counts` / 无 `truncated` |
| `ArchiRollupGroup` | `{ target, description, apis, types, edges }` | 汇总组（逐字沿用） |
| `ArchiModuleDetail.assets` | `ArchiAssetSet` | 三份资产的结构面（拓扑 / 接口 / 文档），三段各自 `present` |
| `ArchiModuleDetail.reading` | `String` | 一句话读法指引（静态文本） |
| `ArchiAssetSet` | `{ topology, interface, doc }` | 聚合类型 |
| `ArchiTopologyAsset` | `{ file, line, out, in }` | 模型声明位置与出入度数（`out` / `in` 为汇总组数） |
| `ArchiInterfaceAsset` | `{ path, present, bytes, ops, classes, types, reexports, abstract, reexportedAs }` | 接口键名摘要（**零 content**）；四数组来源换**协议声明集**（`ops` = `pub trait Ops` 方法 / `export declare function|const`；`classes` = `export declare class`（Rust 空数组）；`types` = `pub struct|enum|type` / `export interface|type`；`reexports` = `pub use` / `export type {…} from`）；`categories` **已删**（schema 形状词汇退役） |
| `ArchiDocAsset` | `{ path, present, bytes, lines, headings }` | 文档段名与体量（**零正文**） |
| `ArchiResolvedEntry` | `{ path, absence, problem }` | 入口三态的投影（逐字沿用） |
| `EntryAbsence` | `"undeclared" \| "disabled"` | 出线枚举（逐字沿用） |
| **`ArchiApiRef`**（换形） | **`{ contractPath: String \| null, apiPath: String \| null }`** | **两字段**（在盘才给串）；`status` / `schemaPath` / `generatedPath` 三字段离场（`ApiStatus` 枚举退休） |
| **`ArchiElement.api` / `ArchiModuleDetail.element.api`** | **`String \| null`** | 模型三态的投影（`null` = 省略 / `"none"` / 路径），与 `entry: Option<String>` 逐位同形 |

- **`ArchiApiRef` 的两字段**：`contractPath` = `<archi_models_dir>/<分层目录…>/<叶段>.md` 在盘才给串；`apiPath` = 协议地址（`api` 显式或 `entry` 派生）的文件在盘才给串（**协议文件**，手写真相）；两者各自独立按在盘事实出线，字段不省略（缺即 `null`）；路径派生全经 `api::paths` 单点后转 repo 相对形态。**旧三路径与 `status` 零命中**（`schemaPath` / `generatedPath` / `status` 三键在 `bindings.ts` / `bindings.zod.ts` 与前端零出现）；`ApiStatus` / `ApiStatus::ALL` 零命中。
- **`ArchiElement.api` 的类型换面**：`ApiStatus`（二值枚举）→ **`Option<String>`**（三态，与 `entry` 同形）；DTO 线字段名仍 `api`；`ArchiElementBrief.api` 同为 `Option<String>`；`ArchiModuleDetail.api`（`ArchiApiRef`）**不再**与 `element.api` 互为同义反复（一个答「协议地址在盘否」，一个答「模型写了什么」）。
- **`ArchiInterfaceAsset` 的换面**：`categories: Record<String, number>` 字段**删除**（schema 的 `def_shape` 词汇消失）；`abstract` 取值措辞换协议版（「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」）；`bytes` = 协议文件字节；`reexportedAs` 改读祖先协议文件的 reexport（见下条）；四数组仍 `String[]`。
- **三段嵌套、`detail` 字段面变化仅限上表两处**：`ArchiModuleDetail` 其余字段（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `resolvedEntry` / `fileHash`）名字、类型、顺序不变；`slice` / `rollup` 仍并列嵌套、MUST NOT 平铺。
- **枚举面同批**：`ElementKind` 三值不变；**`ArchiApiFindingKind` 十一值 → 十二值**（`apiRefMissing` / `apiConstructorDeclared` 删；`apiUnfulfilled` / 新 `apiMissing`；`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` 增）；`ArchiDriftKind` 仍十值；`DiagnosticKind` 十一值（`OutsidePath` 换名）。三者不进两份 DTO 清单（它们不是 DTO 类型），其变化只体现在两份产物联合成员与 `ArchApiCheck`/`ArchiApiFinding` 的 `kind` 上。
- **生成物零手改**：全部条目 SHALL 来自 `bindings:export`（提交前人工核对 `git diff`；`check` 链只前置重导出、不做生成物比对）。
- **zod 面同随**：`bindings.zod.ts` 的 `resultSchemas` / DTO schema SHALL 含新字段与新类型；`degraded(...)` 标记面零新增（`api: string | null` 可表达；`categories` 移除让 `ArchiInterfaceAsset` schema 少一键）。

#### Scenario: 两处字段换面在案

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查两份产物
- **THEN** `bindings.ts` 的 `ArchiApiRef = { contractPath: string | null; apiPath: string | null }`、`ArchiElement.api: string | null`、`ArchiInterfaceAsset` 含 `reexportedAs` 且**不含** `categories`；`bindings.zod.ts` 含对应 schema 且挂在 `archi_module` 的 `resultSchemas` 表项上；`schemaPath` / `generatedPath` / `ApiStatus` 两份产物零命中

#### Scenario: 清单守卫对拍

- **WHEN** 运行 `bindings/mod_test.rs` 的清单守卫
- **THEN** `COMMAND_NAMES` / `COMMAND_WRAPPERS` 长度不变（`archi_api_generate` → `archi_api_format` 换名接位，`archiFormat` 形同）；`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测核对（`ApiStatus` 若在册则删）；删掉任一在册条目即红并点名

#### Scenario: 重导出幂等

- **WHEN** 连续两次执行导出入口而不改任何 Rust 类型
- **THEN** 第二次导出后 `git diff` 为空；生成目录只含本变更产生的可归因差异（`ArchiApiRef` 换形、`api` 换类型、`categories` 离场、`ArchiApiFindingKind` 12 值、`archiApiFormat` 进场 / `archiApiGenerate` 离场）

#### Scenario: 前端零 enabled / status 分支

- **WHEN** 审查契约面板、元素信息面板与公共面分段的取数面
- **THEN** 三处零 `enabled` 读取、零 `api.status` 读取、零 `schemaPath` / `generatedPath` 读取

### Requirement: ArchiInterfaceAsset 再导出别名字段出线

`archi_module` / `archi_detail` 共用的出线 DTO `ArchiInterfaceAsset` SHALL 保留 `reexportedAs` 字段与出线类型 `ArchiReexportAlias`，**来源换协议 reexport**（本要求对「archi 模块三资产的出线 DTO 面」是纯增量：只增字段与类型，既有字段名、类型、顺序 MUST NOT 变化）：

| 项 | 形态 | 语义 |
|---|---|---|
| `ArchiInterfaceAsset.reexportedAs` | `ArchiReexportAlias[]`（字段不省略；`present = false` 时为空数组） | 接口面的一跳再导出别名（**协议 reexport 的父链扫描**：祖先元素的协议文件 `pub use …::X;` / `export type { X } from './y.i'` 且别名为 `as <alias>` 时命中；定义与算法归 `desktop-archi-agent` 的投影面） |
| `ArchiReexportAlias` | `{ name: String, element: String, alias: String }` | `name` 本元素协议内的名字（op 名或 type 名）、`element` 再导出方 FQN、`alias` 再导出名 |

- **只增不改**：`ArchiInterfaceAsset` 其余字段（`path` / `present` / `bytes` / `ops` / `classes` / `types` / `reexports` / `abstract`）与 `reexportedAs` 声明序逐字不变；**`categories` 整字段离场**（本条不改它，见「archi 模块三资产的出线 DTO 面」）。
- **来源换面**：`reexportedAs` 的判定面从「schema `properties` 的 op 指针 / `$defs` 的 `$ref` 透传」换「**协议文件的 reexport 声明**」（Rust `pub use …::X;` / TS `export type { X } from './y.i'`）；一跳别名（`as <alias>`）才成条目，无别名不算。**协议无 reexport 语法位时（如 `pub trait` 内无 `as`）即空数组**——Rust A 形态不向超 trait 自动产别名（model 关系名单为 `description` / `parameters` / `validate`），`reexportedAs` 以 TS 侧与显式 `pub use … as …` 为来源。
- **清单守卫同批随动**：`DTO_TYPES` 与 `ARCHI_DTO_TYPES` 若含 `ApiStatus` 则删（按实测核对）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 三份清单 SHALL 零变化（**命令数仍是 7**：`archi_api_generate` → `archi_api_format` 换名接位，不是删增）。
- **生成物零手改**：`bindings.ts` / `bindings.zod.ts` 全部条目 SHALL 来自 `bindings:export`；`degraded(...)` 标记面零新增。
- **零新命令 / 零新枚举**：不新增 IPC 命令；`ArchiDriftKind`（十值）与 `ArchiApiFindingKind`（十二值）之外的封闭词汇零变化。

#### Scenario: 字段在导出产物在场

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查两份产物
- **THEN** `bindings.ts` 含 `export type ArchiReexportAlias =` 且 `ArchiInterfaceAsset` 含 `reexportedAs: ArchiReexportAlias[]`；`categories` 零命中；`bindings.zod.ts` 含 `ArchiReexportAlias` 的具名 schema，并挂在 `archi_module` 的 `resultSchemas` 表项上

#### Scenario: 来源换协议 reexport

- **WHEN** 祖先协议写 `pub use crate::ask::api_gen::validate as ask_validate;`，本元素协议声明 `pub trait Ops { fn validate(); }`
- **THEN** 本元素 `assets.interface.reexportedAs` 含 `{ name: "validate", element: <祖先 FQN>, alias: "ask_validate" }`；协议无 reexport 时为空数组（字段不省略）

#### Scenario: 重导出幂等

- **WHEN** 连续两次执行导出入口而不改任何 Rust 类型
- **THEN** 第二次导出后 `git diff` 为空；生成目录只含本变更产生的可归因差异

### Requirement: archi_module 返回页与新出线 DTO 的清单随动

`bindings/mod_test.rs` 的清单守卫 SHALL 在本 change 内随**命令换名 + DTO 换形**同批随动（长度断言只作「清单被同步过」的连带核对，MUST NOT 被当作语义判据；真实判据是清单条目名与生成物逐名命中）：

| 清单 | 变化 | 依据 |
|---|---|---|
| `COMMAND_NAMES` | **长度不变（7 — `archi_api_generate` → `archi_api_format` 换名）** | 命令面 7 条不变；换名发生在原先位置（`archi_api_generate` 邻位），`read_file` 仍为尾条 |
| `COMMAND_WRAPPERS` | **长度不变（7）** | `archiApiGenerate` → `archiApiFormat`，两清单持衡 |
| `DTO_TYPES` | **长度按实测（删 `ApiStatus` 若在册）** | 新出线类型如 `ArchiProtocolAddress` 等按实测登记；`ArchiApiStatus`（若在场）离场；首锚仍 `ActivePhase`、尾锚仍 `FileCoverageView` |
| `ARCHI_COMMANDS` | **长度不变（7）** | `("archi_api_generate", "archiApiGenerate")` → `("archi_api_format", "archiApiFormat")`；余六条零位移 |
| `ARCHI_DTO_TYPES` | **长度按实测** | 随 `ApiStatus` 删与新增类型（按字典序落位） |

- **尾部追加序断言 SHALL 同步**：`all_commands!` 的 archi 段期望 vec 由七项换为含 `archi_api_format`（`archi_api_generate` 缺席，其余前缀零位移）——命令登记面不得插到既有 element 之间。
- **生成物零手改**：`bindings.ts` / `bindings.zod.ts` 的 `archiApiFormat` 包装、`ArchiApiCheck = { meta: ArchiApiMeta; unformatted: string[]; orphaned: string[] }`、`ArchiApiRef` 两字段、`ArchiElement.api: string | null`、`ArchiInterfaceAsset` 换面、`ArchiApiFindingKind` 12 值 SHALL 全部来自 `bindings:export`；`archi_api_check` 的入参键（`root`）与其余命令签名逐字不变。
- **零新命令 / 零新枚举**：命令数仍 7（净 0：改名接位）；`ArchiDriftKind`（十值）、`ElementKind`（三值）、`EdgeMark`（四值）等封闭词汇零变化。
- **`bindings.zod.ts` 同随**：`resultSchemas` 的 `archi_api_check` 表项换 `{ meta, unformatted, orphaned }`；`argsSchemas` 的 `archiApiFormat` 表项入场、`archiApiGenerate` 离场；`degraded(...)` 标记面零新增。
- **前端载荷语料同随**：`ipc-contract.test.ts` 的载荷语料换 `ArchiApiCheck` 新形状与 `ArchiApiRef` 两字段（字段面随动，零新增判据语言）。

#### Scenario: 四处计数按实测持衡

- **WHEN** 运行 `bindings/mod_test.rs` 的清单守卫
- **THEN** `COMMAND_NAMES.len() == COMMAND_WRAPPERS.len() == ARCHI_COMMANDS.len() == 7`；`archi_api_generate` / `archiApiGenerate` 零命中；`archi_api_format` / `archiApiFormat` 逐名在场；`DTO_TYPES` 与 `ARCHI_DTO_TYPES` 长度与实测登记一致；首锚 / 尾锚逐字不变

#### Scenario: 生成物含新区块且退役项离场

- **WHEN** 跑一次 `pnpm run bindings:export` 后审查 `bindings.ts` / `bindings.zod.ts`
- **THEN** 生成物含 `export type ArchiApiCheck = { meta: ArchiApiMeta; unformatted: string[]; orphaned: string[] }` 与 `archiApiFormat(root)` 包装；`archiApiGenerate`、`ArchiApiCheck.mismatched` / `.missing`、`ApiStatus` 零命中；`git diff` 显示这些行只由重导出产生

#### Scenario: 清单不同步即红

- **WHEN** 只改命令登记面一行而不同步 `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS`，或只换 DTO 而不同步两份 DTO 清单
- **THEN** 清单守卫报红并点名缺失 / 多余条目，MUST NOT 静默通过

## ADDED Requirements

### Requirement: archi_api_format 命令与 ArchiApiCheck 出线换面

命令清单与出线 DTO 清单 SHALL 在本变更内记入 `archi_api_format` 与 `ArchiApiCheck` 的新形状：

- **`archi_api_format`**：`(root: String) -> Result<ArchiApiWriteOutcome, String>`，出线类型 `ArchiApiWriteOutcome` 形状不变（`written` / `unchanged` 两列）；`archi_api_generate` 从命令清单与两份产物零命中。
- **`ArchiApiCheck` 换面**：`{ meta: ArchiApiMeta, unformatted: string[], orphaned: string[] }`（三键；`mismatched` / `missing` 零命中）；`ArchiApiMeta` 两字段（`toolVersion` / `commonDigest`）不变。
- **`ArchiApiFindingKind` 十二值**：`bindings.ts` / `bindings.zod.ts` 的联合成员恰 12 值（`apiUnfulfilled` / 新 `apiMissing` / 三协议判据进场，`apiRefMissing` / `apiConstructorDeclared` 离场）。
- **`ArchiElement.api` 与 `ArchiApiRef` 的类型换面**：`api: string | null`；`ArchiApiRef = { contractPath, apiPath }`。
- **前端零手写镜像**：全部条目经 `bindings:export` 生成（提交前人工核对 `git diff`）；`ipc-contract.test.ts` 与 `bindings.zod.check.ts` 的语料随动。

#### Scenario: 换名与换形同批可验

- **WHEN** 跑一次 `pnpm run bindings:export` 并检查两份产物
- **THEN** `bindings.ts` 含 `archiApiFormat` 包装、`ArchiApiCheck` 三键、`ArchiApiFindingKind` 12 值、`ArchiApiRef` 两字段、`api: string | null`；`archiApiGenerate` / `mismatched` / `missing` / `schemaPath` / `generatedPath` / `ApiStatus` 零命中

#### Scenario: 删除即红

- **WHEN** 从 `ARCHI_COMMANDS` 删 `("archi_api_format", "archiApiFormat")` 一行，或从 `ArchiApiFindingKind` 联合删任一协议判定值
- **THEN** 清单守卫 / 词汇断言报红并点名缺失条目；MUST NOT 静默通过

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 清单守卫 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 各 7 条（`archi_api_format` 接位、`archi_api_generate` 零命中）；`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测（`ApiStatus` 若在册则删）；尾部追加序断言换 `archi_api_format` |
| `packages/desktop/src-tauri/src/bindings/mod.rs` + `zod.rs` | 导出入口 | 单 builder 两次导出逐字不变；`resultSchemas` 的 `archi_api_check` 表项换三键、`argsSchemas` 换 `archiApiFormat` |
| `packages/desktop/src/types/generated/bindings.ts` + `bindings.zod.ts` | 生成物（入库） | 全部差异来自 `bindings:export`（零手改）；`ArchiApiCheck` 三键、`ArchiApiRef` 两字段、`ArchiElement.api: string \| null`、`ArchiInterfaceAsset` 无 `categories`、`ArchiApiFindingKind` 12 值、`archiApiFormat` 在场 |
| `packages/desktop/src/lib/ipc.ts` + `ipc-contract.test.ts` + `bindings.zod.check.ts` | 消费面与语料 | 键遍历自动覆盖 `archiApiFormat`；载荷语料换 `ArchiApiCheck` 新形状与 `ArchiApiRef` 两字段 |
| `crates/core/archi/src/dto.rs` | DTO 定义 | `ArchiApiRef { contractPath, apiPath }`；`ArchiElement.api: Option<String>`；`ArchiInterfaceAsset` 删 `categories`；`ArchiApiCheck { meta, unformatted, orphaned }`；`ArchiApiFindingKind` 12 值 |
