# desktop-archi-contract-panel Specification（delta: archi-model-path-entry）

## Purpose

契约面板的两条命令面口径随索引删除换面：**应生成集由三类收为两类**（`INDEX.toml` 删除），**冷启动 `missing` 由「含索引一条」改为空集**（应生成集为空 ⇒ 三列全空是正确读数）。同批删除面板里已不存在的 `enabled = false` 态（`enabled` 字段已退役，冷启动由判据轴 `schemaMissing` 表达）。命令面注释里的「冷启动态（应生成集只含 `INDEX.toml`）」是同批要修的**假陈述**（行为零改动）。

## MODIFIED Requirements

### Requirement: 检查命令契约（archi_api_check）

后端 SHALL 提供一条**零写入**的检查命令 `archi_api_check(root: String) -> Result<ArchiApiCheck, String>`，出参 SHALL 为「生成物新鲜度」一条轴的完整事实：

| 字段 | 类型 | 语义 |
|---|---|---|
| `meta` | `ArchiApiMeta` | 生成载元：`toolVersion`（生成器 crate 版本）+ `commonDigest`（映射规则资产摘要 `sha256:<hex>`，渲染侧截前 12 位）；取自 `api::meta()`，MUST NOT 在命令层重算摘要 |
| `mismatched` | `Vec<String>` | 内容不符：文件在盘但字节与渲染结果不同 |
| `orphaned` | `Vec<String>` | 应删未删：盘上存在、命名符合生成物判据、不在应生成集 |
| `missing` | `Vec<String>` | 应生成未生成 |

- **`enabled` 字段已退役**：`api::enabled` 删除后「接口面是否启用」这一概念不存在——判据面与命令面都不再有该前置，全部 `path` 非空元素恒参与。出参字段面为**四键**（`meta` + 三列）；「还没有任何接口定义」由判据轴的 `schemaMissing` 读数呈现。前端 MUST NOT 再按 `enabled` 分支。
- **应生成集只剩两类（本变更）**：`.i.rs` / `.i.ts`。`INDEX.toml` 已删除（MUST NOT 再出现于应生成集、孤儿扫描或任何差异列）；`<叶段>.schema.json` MUST NOT 进应生成集（它是手写真相），因此 MUST NOT 出现在 `mismatched` / `orphaned` / `missing` 任一列。
- **薄包装形态**：命令 SHALL 为薄包装（`check_root` → 调 `core/archi` 领域函数 → 映射错误），领域装配在 `archi_api_check_inner(root: &Path)` 内以便离 Tauri 测试；命令层 MUST NOT 承载渲染、比对或路径归一。
- **零写盘零 spawn**：命令 MUST NOT 创建 / 覆盖 / 删除任何文件，MUST NOT 派生进程，MUST NOT 引入 watch 或轮询。
- **两类差异即生成预览**：两列合起来 SHALL 恰好是「点生成会写什么」的完整清单（内容不符的会被覆盖、缺失的会被创建、孤儿不会被删）——面板据此先看清单再点生成。
- **零 schema 时仍照跑**：没有任何元素的 `<叶段>.schema.json` 在盘时命令 SHALL 返回 `Ok`（而非 `Err` 或空壳），**三列全空**（应生成集为空 ⇒ 没有可报告的差异）；MUST NOT 返回伪造的「`missing` 含索引一条」，MUST NOT 返回 `Err`。冷启动「接口面未就位」的结论由判据轴的 `schemaMissing` 给出（不在本命令的字段面里）。
- **路径串口径**：三列元素 SHALL 为 repo 相对 POSIX 串（剥 `root` 前缀、`\` → `/`、去前导 `./`），经 `archi::display` 单点产出；MUST NOT 在命令层或前端另写一份归一。
- **错误面**：空白 / 不可读 / 非目录 root、模型结构诊断非空（含 `entryOutsidePath` / `duplicatePath`）、接口文件非法 SHALL 以 `Result<T, String>` 的 `Err` 返回且零部分结果。
- **出线形状**：`ArchiApiCheck` / `ArchiApiMeta` SHALL 带 `specta::Type` 与 `serde(rename_all = "camelCase")`，字段序即声明序，经 `bindings:export` 生成到 `bindings.ts` / `bindings.zod.ts`；MUST NOT 手写前端类型镜像。本变更的绑定差异来自 `ArchiInterfaceAsset.categories` 与 `EntryAbsence`（见 `desktop-ipc-type-bindings`），本命令出参零字段变化。
- **`meta` 只带两项**：`ArchiApiMeta` SHALL 只含 `toolVersion` / `commonDigest`——`ApiMeta` 的 `schemaUri` / `common` 规则表 MUST NOT 出线。

#### Scenario: 零写盘且两类差异齐备

- **WHEN** 在本仓根分别于调用前后对工作树取字节快照并调用 `archi_api_check`
- **THEN** 两次快照完全相同；出参三列按「内容不符 / 应删未删 / 应生成未生成」分别列出条目（零差异时为三个空数组），`meta.toolVersion` 与生成器 crate 版本一致；出参无 `enabled` 键、无 `INDEX.toml` 条目

#### Scenario: 冷启动态照实报告

- **WHEN** 观察根的 `graph/model/` 含六个 `NN-<域>.toml`、`models/` 含一份 `notes.md` 与一份反查不中任何元素的 `*.schema.json`，且没有任何元素的 schema 在盘
- **THEN** 命令返回 `Ok`；`missing` / `mismatched` / `orphaned` **三列全空**（应生成集为空）；MUST NOT 返回 `Err`、MUST NOT 出现 `INDEX.toml` 条目；「接口面未就位」的结论由判据轴的 `schemaMissing` 给出；`archi_api_check_inner` 的注释零「应生成集只含 `INDEX.toml`」这类假陈述（应生成集为空是本仓的正常态）

#### Scenario: 手写接口文件不进三列

- **WHEN** 手改一份 `<叶段>.schema.json`（合法改动）后调用 `archi_api_check`
- **THEN** 三列中该文件零出现（既不 `mismatched` 也不 `orphaned`）；`.i.rs` / `.i.ts` 的随动差异（若有）照实列出

#### Scenario: 结构错与非法接口一律 Err

- **WHEN** 模型含任一结构诊断（含 `entryOutsidePath` / `duplicatePath`）后调用该命令，或把某份 schema 改成不可装载
- **THEN** 命令返回 `Err`（文案点名成因），三列不出线；磁盘字节零变化

#### Scenario: 三条路径串同源

- **WHEN** 审查出参三列的串形态与 `archi::display` 的输出
- **THEN** 逐条相等（反斜杠归一为 `/`、无前导 `./`、无绝对路径）；`orphaned` / `mismatched` 里出现的串形如 `packages/.../lib.i.rs`；源码内零第二份「strip 前缀」实现

### Requirement: 两轴并列呈现与状态矩阵

左栏第三视图 SHALL 把两个正交事实并列呈现，MUST NOT 混成一个「问题总数」：

| 轴 | 事实源 | 谁修 | 呈现 |
|---|---|---|---|
| **生成物新鲜度** | `archi_api_check`（新命令） | 机器（点生成） | 上区：**两类**差异分组 + 各自计数 |
| **契约 vs 代码** | 漂移报告的 `apiFindings`（既有取数，父级已取） | 人或 agent | 下区：按 `category` **七值** chip 筛选 + 各自计数 |

- **两轴分区独立计数**：两区各自呈现计数，MUST NOT 出现跨轴求和的总数。
- **`category` 词汇零新增（前端面）**：chip 取值 SHALL 取自报告既有开放值集——`entry` / `contract` / `signature` / `reexport` / `nesting` / `constructor` / `doc`（仍七组；`doc` 组只剩 `docMissing` 一个成员），chip 由 `apiFindings` 数据聚合、空组自然不渲，MUST NOT 在前端另立词表或类别常量。
- **词表收缩零前端硬编码**：前端 MUST NOT 残留任何按 `kind` 的分支或常量（已核实 `contract-panel.tsx` 零前端词表）。
- **条目点击 = 聚焦**：点击判据条目 SHALL 调既有 `onFocus(element)`（与元素树 / 文件树同一语义），MUST NOT 新增交互范式；`element` 为空的条目 SHALL 只呈文本、不聚焦。
- **「打开」走通用读面**：契约 md / schema / 生成物 / 入口文档的路径行 SHALL 经既有 `FileViewerDrawer` + `read_file` 打开，MUST NOT 为面板新增专用读命令。
- **四态全画（本变更删一态）**：

| 态 | 呈现 |
|---|---|
| `loading` | 「解析中…」（沿既有 loading 文案） |
| 零差异 + 零判据 | 「生成物最新，判据 0 条」 |
| 检查 invoke reject | 面板内行内错误（沿 `archi-file-tree-error` 形态），画布与元素信息面板照常可用 |
| 生成失败 | 错误回显在面板顶部，文案如实（非原子、失败点之前已写） |

  **`enabled = false` 态删除**：该字段已退役；冷启动的「应生成集为空」表现为**两列/三列全空 + 上区零差异**，接口面是否就位由下区 `schemaMissing` 的计数回答——MUST NOT 再渲「接口面未启用」或任何以 `INDEX.toml` 为内容的冷启动说明。
- **不阻断画布**：检查或生成失败 MUST NOT 阻断图渲染、MUST NOT 使画布进入停摆态（停摆态的唯一成因仍是模型结构错）。
- **`doc` 分组的呈现语义**：`doc` chip 下只剩 `docMissing`（`warn`）——表现为「该模块还没有文档」的迁移待办，永不纳管 `status`；`doc` 组 MUST NOT 被计入「生成物新鲜度」轴。

#### Scenario: 两轴并列且计数不合并

- **WHEN** 打开契约视图，检查返回 3 条差异（2 不符 + 1 缺失）且报告含 38 条 `docMissing`
- **THEN** 上区呈「差异 2 条不符 / 1 条缺失 / 0 条孤儿」、下区呈「判据 38 条」并按 `category` 分 chip 计数；界面上不出现跨轴汇总

#### Scenario: chip 过滤与聚焦

- **WHEN** 点下 `doc` chip 并点击其中一条 `docMissing` 条目
- **THEN** 列表只剩该 category 的条目（计数不变、只筛显示）；条目点击触发一次 `onFocus(element)`

#### Scenario: 冷启动态 = 三列空 + 判据债

- **WHEN** `archi_api_check` 返回三列全空且报告含每个 `api = declared` 元素一条 `schemaMissing`
- **THEN** 面板上区呈「零差异」（MUST NOT 渲「接口面未启用」或 `INDEX.toml` 说明），下区照实列出 `schemaMissing` 并按 `schema` chip 计数；MUST NOT 呈现为错误态、MUST NOT 阻断画布

#### Scenario: 检查失败不阻断画布

- **WHEN** `archi_api_check` 以 `Err` 返回（模型结构错 / 接口文件非法）
- **THEN** 面板呈行内错误并可重试；画布与元素信息面板照常渲染（图零降级），MUST NOT 进入停摆态

## Module Contract

### 模块增量：应生成集两类与冷启动空集（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/diff.rs` | 三列差异 | 应生成集两类；孤儿扫描「`.i.<ext>` 命名判据 + 全仓源文件遍历」；`INDEX.toml` 零枚举 |
| `crates/core/archi/src/api/render.rs` | 应生成集 | 只产 `.i.rs` / `.i.ts` |
| `src-tauri/src/commands/archi/mod.rs` | 命令面 | `archi_api_check` 出参四键不变；`Err` 面文案随结构诊断（`entryOutsidePath` / `duplicatePath`）；`archi_api_check_inner` 的冷启动注释**修正假陈述**：「应生成集只含 `INDEX.toml`」→「应生成集为空 ⇒ 三列全空是正确读数」；「三类差异」一词保留（差异列仍三列） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 呈现 | 上区「两类差异」；删 `enabled = false` 分支与 `INDEX.toml` 冷启动说明；零第二份判据 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx` | 测试面 | 冷启动用例由「`missing = ['INDEX.toml']` 列一条」改为「三列全空 + 下区 `schemaMissing` 计数」；`enabled` / 「接口面未启用」零命中断言保留 |

### API: 出线面（零字段变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiCheck` / `ArchiApiMeta` | 零改动 | 四键 / 两键；字段序不变 |
| `missing` 的语义 | 变化 | 冷启动为空集（不是「索引一条」） |
| `mismatched` / `orphaned` | 语义零改动 | 只含 `.i.rs` / `.i.ts` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 生成交互与模式权限 | 零改动（写要开 change 的同构纪律逐字保留） |
| 面板取数与成本纪律 | 零改动（父级已取报告，面板零新增 invoke） |
| 元素信息面板 | 契约段呈现零改动；`categories` 属接口资产的出线字段，面板暂不渲染 |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-contract-panel:21` / `:25` / `:39` / `:44` / `:54` | 三类 / `INDEX.toml` 冷启动一条 | 两类 / 三列全空 / 零索引串 |
| `desktop-archi-contract-panel:141` / `:166` / `:167` | `enabled = false` 态 | 删除（本 delta 已换面） |
| `desktop-archi-contract-panel:348` / `:349` / `:367`（Module Contract 历史行） | `INDEX.toml` / `enabled=false` 夹具 | 历史增量留档；本表为准 |
