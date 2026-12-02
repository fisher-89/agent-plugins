# desktop-archi-api-check Specification（delta: archi-assets-phase-responsibility）

## Purpose

判据档位的来源从「人写的 `gate` + 判据级常量表」换成「**判据语义类别 × 元素是否有代码**」，因此本能力的三处核心措辞全部换面：档位不再是常量表（`severity()` 从查表变为派生函数，`Off` 档退役）、求值序不再是「按 `api` 状态分两支」而是「资产缺口各报一条 + 实现面单支首错」、纳管子集（「`api = declared` ∧ schema 在盘」）退役 ⇒ 全部判据参与 `status` / `passed`。同时新建 `schemaMissing`（基线明写「归后续 change」，本 delta 兑现），并把 `apiUndeclared` 由 `off` 转 P2 的 `warn`。

- **不变面**：判据条目形状 `{ kind, category, element, target, message, occurrences }`、`occurrences` 聚合、`(kind, element, target)` 稳定序、`error` 档修复路径（改代码追上契约 / 契约有错走 backtrack）、透传条目退出类型面、`apiEntryMissing` 的四理由同一值、`apiConstructorDeclared` 的射程，全部逐字保留。
- **两处「两份资产」纪律**：`docMissing` 与 `schemaMissing` **各自独立成条、互不遮蔽**（详见「十判据的定义与求值互斥顺序」）——本仓实测「有 schema 的元素必已有 md」，若把它们放进同一条首错链，33 条 `schemaMissing` 会把同 33 个元素的 `docMissing` 遮住（只剩 2 条 `api = none` 元素的文档债可见），文档债当场隐身。
- **一处主动收窄**：`ApiFindingSeverity` 由三值收为二值（`Off` 退役）——它唯一的持有者是 `apiUndeclared`，而该判据转 `warn` 后 `Off` 零成员；「登记但不上报」在新口径里没有合法形态。

## MODIFIED Requirements

### Requirement: 判据级档位与元素 gate 解耦

（标题沿用基线。本变更后 `gate` 连「档位候选」都不再是——判据面的档位唯一来源是 `severity(principle, element_fact)`，模型字段里没有任何一项能改变它。）

十条判据的档位 SHALL 由**判据语义类别（四原则）与元素事实**派生（`severity(kind, element_has_code) -> ApiFindingSeverity`），MUST NOT 读元素的 `gate`、MUST NOT 引入配置项、环境变量或命令行 flag：

| 原则 | 判据 | 元素有代码 | 元素无代码 |
|---|---|---|---|
| **P1 结构 / 自相矛盾** | `apiShadowing` / `apiRefMissing` / `apiNestedCrossCrate` / `apiConstructorDeclared` / `apiUnexpected` | `error` | `error` |
| **P2 有实现无声明** | `apiUndeclared` | `warn` | `warn` |
| **P3 声明有、实现无** | `apiMissing` / `apiSignatureMismatch` | **`error`** | `warn`（「未激活」） |
| **P4 声明有、资产无** | `docMissing` / `schemaMissing` | `warn` | `warn` |
| 判不了 | `apiEntryMissing` | `warn` | `warn` |

- **`error` 档由三项收为四项（本变更）**：`apiMissing` / `apiSignatureMismatch` / ① 家族的 `unfulfilledDeclaration` / `unusedDeclaration`（后两条为**漂移条目**，档位推导同源同函数，见 `desktop-archi-drift`「三类漂移与定级只看引入方」；其**语料单点归 `drift/mod_test.rs`**，本能力的 `api/check_test.rs` MUST NOT 重复）。**结构性安全网仍在**：P3 的 `error` 只在「元素有代码」时成立——新模块 / 预留元素恒 `warn`，契约先行的中间态不会被判红。
- **元素事实的判据 SHALL 单点**：`element_has_code` = 元素 `path` 下存在至少一个源文件（与扫描面同源：`walk_source_files` + 既有归属逻辑）。两条 MUST NOT：**MUST NOT 用 `entry` 可解析**（契约先行的新模块预声明 `entry` 时生成面会 `Resolved` 而文件不在盘）；**MUST NOT 包含「能编过」**（编译错归 `StaticCheck`，两个检查各管一段，否则同一缺陷在两处各报一次且 `ArchiCheck` 隐式依赖静态检查的结论）。
- **「判不了」的降级信号**：P3 判据的取数面是 under-approx，「代码里没有」是缺席证据而非反证（宏 / 动态 import / glob / 内联限定路径 / 泛型 bound / 间接装配）。引用方文件的扫描命中 `scan.unresolved[]` ⇒ 该条 SHALL 降 `warn` 并在 `message` 点名命中的 file / message；与 `apiEntryMissing` 报「判不了」同构。
- **`ApiFindingSeverity` 由三值收为二值**：`Warn` / `Error`（`ALL` 长度 3 → 2，`as_str` 词面不变）；`Off` 退役——它的唯一成员 `apiUndeclared` 已归 P2，「登记但不上报」不再有合法形态。**「收紧路径」随之消失**：不再需要「一类判据一个 change 收紧 `severity()`」，收紧只能通过改判据的**语义类别**（那是一次设计决策，不是一个档位开关）。
- **零运行时开关**：判据档位无配置键、无环境变量、无 flag；模型里也没有能改档位的字段（`gate` 在本变更起零定级消费者，其退役归 `archi-model-field-shrink`）。
- **`warn` 报告即迁移 backlog**：`docMissing` / `schemaMissing` 的条数即「还差多少份资产」，每消一条减一，可单调验证。

#### Scenario: 元素事实的两档（P3）

- **WHEN** 同一份模型里两个元素各声明一个代码中不存在的 op：`A` 的 `path` 下有源文件、`B` 的 `path` 指向空目录（新模块预留）
- **THEN** `A` 得一条 `apiMissing`（`error` 档）⇒ `status = errors`、`passed = false`；`B` 得一条 `apiMissing`（`warn` 档、`message` 含「未激活」）⇒ 只把 `status` 抬到 `warnings`，`passed` 仍 `true`

#### Scenario: 档位不读 gate

- **WHEN** 把某元素 `gate` 从 `off` 改成 `strict`（模型其余字节不变）后重跑检查
- **THEN** `apiFindings` 的条数、`kind`、档位与 `status` / `passed` 逐字相同——`severity()` 的入参只有判据类别与元素事实

#### Scenario: 不可判降级

- **WHEN** 某元素声明 `foo`、代码未导出 `foo`，而该元素的引用方文件命中 `scan.unresolved[]`（宏生成 `mod`）
- **THEN** 该条落 `warn`（`message` 点名 `unresolved` 的 file 与 message），`passed` 不因它变假；去掉该 `unresolved` 后同一条转 `error`

#### Scenario: 完备性判据转 warn

- **WHEN** 某元素 schema 在盘、声明了 2 个 op，代码额外导出 3 个未声明 op
- **THEN** 产出 1 条 `apiUndeclared`（`warn` 档，`occurrences` 聚合三处），`status = warnings`、`passed = true`；同一元素第二次运行读数相同

#### Scenario: 零运行时开关

- **WHEN** 审查判据档位的来源
- **THEN** 唯一来源是 `severity(kind, element_has_code)`；无配置键、无环境变量、无命令行 flag、无模型字段可改档位；`ApiFindingSeverity` 恰二值（`Warn` / `Error`），`Off` 零命中

### Requirement: 契约判据词汇封闭十值与开放分类

契约判据 SHALL 归入**平行封闭枚举** `ArchiApiFindingKind`（**十一值**，线格式 camelCase），MUST NOT 并入既有 `ArchiDriftKind`：

| 枚举值 | 线格式词 | 语义 | 类别 |
|---|---|---|---|
| `ApiEntryMissing` | `apiEntryMissing` | **该元素没有可用入口**：无候选（未声明 `entry` 且无语言约定默认）**或**候选被判不可用（形态非法 / 落在元素 `path` 之外 / 文件不在盘上 / 与另一元素同一入口）。解析链与四条判据见 `desktop-archi-api`「生成物落点与入口查找」 | `entry` |
| `ApiMissing` | `apiMissing` | **有约定无兑现**：接口定义的 `properties` / `$defs` 声明的 op / 类型在代码里不存在 | `contract` |
| `ApiUndeclared` | `apiUndeclared` | 代码有 `external` 面但接口未声明（**唯一完备性判据**；本变更起 `warn`，见「判据级档位」） | `contract` |
| `ApiSignatureMismatch` | `apiSignatureMismatch` | 接口签名与代码签名（归一后）不一致 | `signature` |
| `ApiUnexpected` | `apiUnexpected` | 留白被违反（**单形态**）：`api = none` 而 `<叶段>.schema.json` 在盘 | `entry` |
| `ApiShadowing` | `apiShadowing` | 父 `$defs` 与子元素 `$defs` 类型名交集非空 | `reexport` |
| `ApiRefMissing` | `apiRefMissing` | 跨模块 `$ref` 目标缺失 / 目标未 `declared` / 非直接子元素 | `reexport` |
| `ApiNestedCrossCrate` | `apiNestedCrossCrate` | 嵌套元素父子分属不同 crate | `nesting` |
| `ApiConstructorDeclared` | `apiConstructorDeclared` | **模块级**接口的 `properties` 声明了构造器名（构造器由生成器产出：零字段 `object` 自动 `new()`、类型级走 `$defs.<T>.x-constructor`；`$defs` 内的构造入口 MUST NOT 触发本值） | `constructor` |
| `DocMissing` | `docMissing` | **文档未就位**（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘 | `doc` |
| `SchemaMissing` | `schemaMissing` | **接口未就位**（本变更新建，单成因）：`api = declared` 而其 `<叶段>.schema.json` 不在盘。「留白」的正规形态是空 schema（`$defs {}` + `properties {}`）⇒ 「已声明的空」不触发本值；`api = none` 元素无接口面期望 ⇒ 零本值 | `schema` |

- **`schemaMissing` 的三条边界（防与留白混淆）**：① 空 schema 在盘 ⇒ `present = true`、零判据（它是「看过、确实没有要声明的接口」的机器可读版本）；② 文件缺 ⇒ 本值一条（不再以「零判据」表达，基线「schemaMissing 归后续 change，本期以停摆 / 跳过表达」的口径**作废**）；③ schema 在盘但装载校验失败 ⇒ 仍是 `ApiError` **停摆**（整份报告不产出），MUST NOT 产出半真 `apiFindings`。
- **`docMissing` 与 `schemaMissing` 各自独立成条**：同一元素可同时报两条（两份资产的独立缺口），MUST NOT 互相遮蔽、MUST NOT 合并为一条；这一条是本变更对「同元素只一条」纪律的**显式豁免点**，理由是该纪律服务「同一个缺口不双报」（对象唯一），而文档与接口是两个对象。
- **`apiUnexpected` 保留**：`api` 二值字段本变更不动，故「声明无接口面却在盘」仍是自相矛盾（P1、恒 `error`）；其退役随 `api` 字段收缩（`archi-model-field-shrink`）。
- **`category` SHALL 仍为开放值集字符串（MUST NOT 设枚举、MUST NOT 设 `ALL`）**，取值集**扩为八值**：`entry`（`apiEntryMissing` / `apiUnexpected`）/ `contract`（`apiMissing` / `apiUndeclared`）/ `signature`（`apiSignatureMismatch`）/ `reexport`（`apiShadowing` / `apiRefMissing`）/ `nesting`（`apiNestedCrossCrate`）/ `constructor`（`apiConstructorDeclared`）/ `doc`（`docMissing`）/ **`schema`（`schemaMissing`）**。MUST NOT 把 `schemaMissing` 塞进 `doc` 组（两组由前端 chip 聚合，混组会让「接口债」被读成「文档债」）。
- **`ALL` 与 `as_str` / `severity` 三方对拍**：`ArchiApiFindingKind::ALL: [Self; 11]` SHALL 与 `as_str` 逐值对拍、与 `severity(kind, _)` 的取值面相容（每个变体都有派生结果）；新增变体未补入 `ALL`（长度断言）即测试红。
- **条目形状**：`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变（`occurrences` 复用 `ArchiDriftOccurrence`）。

#### Scenario: 十一值词汇三方对拍

- **WHEN** 遍历 `ArchiApiFindingKind::ALL`、`as_str` 与 `severity(kind, _)`
- **THEN** 十一项一一对应、线格式词唯一且与语料词一致；从 `ALL` 删掉一项或新增变体未补 `ALL` 时测试红；`ALL` 长度恰 11

#### Scenario: schemaMissing 与留白可分

- **WHEN** 三个 `api = declared` 元素：一为派生 md 与 schema 都在盘且 schema 为空（`$defs {}` + `properties {}`）、一为 md 在盘而 schema 缺、一为 `api = none` 且 schema 缺
- **THEN** 前者零判据；中者恰一条 `schemaMissing`（`category = schema`）；后者零 `schemaMissing`（无接口面期望）

#### Scenario: 两份资产的缺口并存

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘
- **THEN** `apiFindings` 内恰两条：一条 `docMissing` + 一条 `schemaMissing`（各有自己的 `message`），MUST NOT 合并、MUST NOT 只留一条

#### Scenario: category 八值无空组

- **WHEN** 遍历十一判据值并取 `category_of`
- **THEN** 八组各自至少一个成员（`doc` 只剩 `docMissing`、`schema` 只有 `schemaMissing`）；无第九值、无空串、无空组；`apiUnexpected` 仍落 `entry`、`apiConstructorDeclared` 仍落 `constructor`

#### Scenario: 与既有漂移词汇互不混用

- **WHEN** 审查 `ArchiApiFindingKind` 与 `ArchiDriftKind` / `ArchiCheckStatus`
- **THEN** 三组词汇各自单点定义、互不复用；`ArchiDriftKind::ALL` 为七值（两新值为 `unfulfilledDeclaration` / `unusedDeclaration`，见 `desktop-archi-drift`）

### Requirement: 十判据的定义与求值互斥顺序

检查 SHALL 对每个 **`path` 非空**的元素求值，顺序固定、分两段——**资产段（并列，不短路）+ 实现段（单支首错）**：

```text
资产段（P4；两步并列、各报一条、互不遮蔽）
  ⓐ schemaMissing   `api = declared` 且 `<叶段>.schema.json` 不在盘
  ⓑ docMissing      派生 `<叶段>.md` 不在盘

实现段（单支首错；资产不在盘则相应步骤无对象）
  ① schema 不在盘 ⇒ 实现段短路（无声明集可判；MUST NOT 报 apiMissing / apiSignatureMismatch）
  ② apiEntryMissing entry_state = Absent / Invalid（code 面的结构前提）
  ③ apiMissing      schema 在盘时：接口声明 op / `$defs` 类型而代码导出集里没有
  ④ 一致性判据      schema 在盘时：apiSignatureMismatch / apiConstructorDeclared
  ⑤ apiUnexpected   `api = none` 而 `<叶段>.schema.json` 在盘（P1，排在该支第一位）

pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
  ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing
```

- **`api = none` 元素的求值链**：`apiUnexpected`（P1，在盘即报）→ `docMissing`（P4）。它 MUST NOT 报 `apiEntryMissing` / `apiMissing` / `schemaMissing`（无接口面期望、无声明集）。
- **资产段并列的理由（本变更的次序裁决）**：`docMissing` 与 `schemaMissing` 是两个对象的两份缺口，短路任一方都会让另一方的债**结构性隐身**——本仓实测「有 schema 的元素必已有 md」，若按单链先判 `schemaMissing`，同 33 个元素的 `docMissing` 会被遮（只剩 2 条 `api = none` 元素的可见）。故资产段 MUST NOT 短路、MUST NOT 与实现段共用一个「同元素只一条」的名额。
- **实现段单支首错**：同一元素在该段内只产一条（②优先于③④、③优先于④）——因为它们判的是**同一个对象的同一类缺口进阶**。`apiEntryMissing` 仍 MUST NOT 收紧为 `error`：它报的是「判不了」而不是「判错了」。
- **⑤ 的位置**：`apiUnexpected` 与文档 / 接口是否在盘无关，恒 `error`；它在 `api = none` 支内排第一，理由与基线一致——不让「没文档」遮住「放错位置的接口」。
- **⑤ 的判定 SHALL 单点取自 `paths::entry_state`**：`Resolved` ⇒ 继续 ③④；`Absent` / `Invalid(_)` ⇒ 一条 `apiEntryMissing`；判据面 MUST NOT 自行判文件存在性、MUST NOT 保留第二份入口探测。
- **③ 的声明集 / 导出集口径**：声明集 = 接口 `properties` 的 `x-function` 键集（**构造器双向都不参与比对**；schema 不在盘 ⇒ 无声明集 ⇒ ③④ 零判据）；导出集 = 元素的 `external` 代码导出（Rust 经 `pub mod` 链或 `pub use` 白名单可达的 `pub fn`；TS 经**入口导出闭包**可达的导出，定义见 `desktop-archi-api`「TS 导出闭包的取数面」，本能力 MUST NOT 另立第二份口径）。签名比对 SHALL 在**归一后**进行（AST 归一单行、参数名与空白不参与）。
- **`apiUndeclared` 只读 `<叶段>.schema.json` 的 `$defs` 键集**，MUST NOT 并读 markdown（markdown 无结构）；其声明集前提依赖 schema 在盘。
- **pair 锚点的形状与内部序**逐字不变（nested → ref → shadowing）；pair 锚点 MUST NOT 引用 `Model.relations`。
- **零第二份判定**：十一条判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置（本变更移除）**：判据面 MUST NOT 有「接口面是否启用」这一层——`api::enabled` 退役，全部 `path` 非空元素**恒参与**判据（本仓 48 个），不存在「部分元素豁免」的中间态，也不设白名单或开关。冷启动态由 `schemaMissing` / `docMissing` 的读数表达（`enabled = false` 这一呈现口径随之消失）。

#### Scenario: 资产段并列

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘
- **THEN** 恰两条（`docMissing` + `schemaMissing`）；同元素零 `apiEntryMissing` / 零 `apiMissing`（实现段短路）

#### Scenario: 实现段首错

- **WHEN** 某元素 schema 在盘、派生 md 也在盘，入口缺失且 `properties` 声明了 2 个 op
- **THEN** 只报一条 `apiEntryMissing`；同元素不出现 `apiMissing` / `apiUndeclared` / `apiSignatureMismatch`

#### Scenario: 接口未写即实现段短路

- **WHEN** 某 `api = declared` 元素的派生 md 在盘而 schema 不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `schemaMissing`，零 `apiMissing` / 零 `apiSignatureMismatch`（无声明集）

#### Scenario: none 支与 apiUnexpected 前置

- **WHEN** 构造两个 `api = none` 元素：一为派生目录里有 `<叶段>.schema.json` 且 md 不在盘；一为派生目录干净且 md 也不在盘
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `schemaMissing`

#### Scenario: 接口声明 op 而代码无

- **WHEN** 元素 schema 在案、入口存在，`properties` 声明 `parse` 与 `all_conclusions` 两个 op，代码只有 `parse`
- **THEN** 报一条 `apiMissing`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: 全文零启用前置

- **WHEN** 在「无任何元素 schema 在盘」的冷启动根上跑一次全量检查
- **THEN** 全部 `path` 非空元素参与判据：每个 `api = declared` 元素各一条 `schemaMissing`（并各自按 md 在盘与否决定 `docMissing`）；MUST NOT 出现「`apiFindings = []` 因为接口面未启用」这一旧口径

### Requirement: 报告并列槽位 apiFindings

`ArchiDriftReport` SHALL 保留**并列**字段 `api_findings: Vec<ArchiApiFinding>`（线格式 `apiFindings`），MUST NOT 与 `errors` / `warnings` 混装：

- **纳管子集退役（本变更唯一的 `status` 推导换面）**：判据不再分区——**全部** `apiFindings` 条目参与 `status`：任一 `error` 档 ⇒ `status = errors`；全为 `warn` 且有条目 ⇒ `status = warnings`；空 ⇒ 不抬状态。理由：`error` 档的触发条件本身已蕴含「该元素接口 / 代码都在位」（P3 的 `error` 需要元素有代码 ∧ schema 在盘），故不需要第二层「承诺是否成立」的筛选；而 `docMissing` 也不再需要「永不纳管」这一豁免（它的档位是 `warn`，抬不动 `passed`）。
- **`passed` 判据（含义换面，形状不变）**：

  ```text
  passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空
  ```

  三个合取项逐字保留；变的只是 `error` 档的成员（P3 家族四条）。`warn` 档条目（含 `docMissing` / `schemaMissing` / `apiUndeclared`）MUST NOT 影响 `passed`。
  - **不变量**：`status == errors ⟺ passed == false` SHALL 恒成立——`apiFindings` 的 `error` 档是唯一能把 `status` 抬到 `errors` 的契约面路径，且它同时进 `passed`（无旁路）。
- **`derive_status` 分档**：`warnings` 分支条件收为「`warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档」；`errors` 分支为「`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档」；`skipped` / `noChanges` 的先后序与语义逐字不变。
- **聚合与稳定序**：`apiFindings` SHALL 按 `(kind, element, target)` 稳定排序（同 `kind` 内按元素 FQN 字典序），使报告可逐字 diff；命中点复用 `occurrences` 聚合。
- **词汇组表述校准**：报告自带封闭词汇仍三组（`status` / 漂移条目 `kind` / 契约判据 `kind`）——**观察项组随 `observations` 字段退役**（见 `desktop-archi-drift`「报告结构与 status 五值」）；`ArchiApiFindingKind` 由十值扩为**十一值**。
- **判定单源**：`api_findings` 的装配 SHALL 在 `crates/core/archi/src/drift/mod.rs` 的 `check()` 内单点完成（调 `api::findings`）；命令面（`archi_drift`）与门禁面（`LocalArchiCheck`）产出 SHALL 逐字段相等（除 `timestamp` / `change` 与落盘路径）。
- **呈现面**：`apiFindings` SHALL 经架构页左栏「契约」视图与元素信息面板「契约」段呈现（`desktop-archi-contract-panel`），两处 MUST NOT 重算判据、MUST NOT 对同一报告二次 invoke。
- **`REPORT_VERSION` 4**：本条登记报告的契约判据槽位随 `version 4`（字段面净删除 `observations`，见 `desktop-archi-drift`）。

#### Scenario: 存量资产债只抬黄灯

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`（全 `warn`）、`errors` 为空且无结构错
- **THEN** `status = warnings`、`passed = true`；MUST NOT 把 `status` 抬成 `errors`、MUST NOT 阻断门禁

#### Scenario: P3 的 error 档进 status 与 passed

- **WHEN** 报告含 1 条 `apiMissing`（该元素 schema 在案、`path` 下有源文件）、`errors` 为空且无结构错
- **THEN** `status = errors`、门禁步 `passed = false`（不变量保持）；把该元素 `path` 指向空目录（元素无代码）后同一条降 `warn` ⇒ `status = warnings`、`passed = true`

#### Scenario: 纳管退役的双向对拍

- **WHEN** 对同一份报告分别取 `status`、`passed` 与 `apiFindings` 的档位分布
- **THEN** 「含 `error` 档」⟺`status = errors`⟺`passed = false` 三向同真同假；两次运行逐字相同；源码内零 `gating_findings` 符号

#### Scenario: 稳定序与聚合

- **WHEN** 同一元素对的三处签名不一致被三处命中，另有两处 `schemaMissing` 命中不同元素
- **THEN** 签名条目恰一条（`occurrences` 含 3 项），`schemaMissing` 各元素一条；整体排序为 `(kind, element, target)` 稳定序，两次运行逐字相同

#### Scenario: 命令面与门禁面同源

- **WHEN** 以同一 root 分别经 `archi_drift` 命令与门禁 runner 触发检查
- **THEN** 两份报告的 `apiFindings` / `status` / `passed` 逐字段相等（含排序、`category` 与档位）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 判据词汇与档位 | `ArchiApiFindingKind`（**十一值** + `ALL: [Self; 11]` + `as_str` + `category_of`）；`ApiFindingSeverity`（**二值** `Warn` / `Error`）；`severity(kind, element_has_code)` 派生函数（**不再有**三值常量表）；`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变 |
| `crates/core/archi/src/api/check.rs` | 判据单点求值 | 资产段（`schemaMissing` / `docMissing` 并列）+ 实现段（`apiEntryMissing` → `apiMissing` / 一致性，首错）+ pair 锚点；`api = none` 支（`apiUnexpected` → `docMissing`）；`schemaMissing` 新建；`apiUndeclared` 转 `warn`；零 `enabled` 前置；P3 的 `warn` 降级读 `scan.unresolved` |
| `crates/core/archi/src/edit/warnings.rs` | 写面档位同源（`contract_severity` 的取值来源） | `contract_severity(kind)` 改调 `report::severity(kind, true)`——写面只报 `docMissing`（P4）与 `apiUnexpected`（P1），任一元素事实都得同一档；`EditWarning` 的 `kind` / `severity` 词面不变 |
| `crates/core/archi/src/api/mod.rs` | 装配单点 | `enabled` **删除**；`gating_findings` **删除**；`findings` 输入不再分桶（全元素一次求值） |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | 十一判据正反例（新用例落既有 sidecar，**MUST NOT 新增 `api/**` 文件**）；资产段并列 / 实现段首错；**P3 契约家族**（`apiMissing` / `apiSignatureMismatch`）两档（元素事实 + `unresolved` 降级）；`apiUndeclared` 转 `warn` 读数；`enabled` 相关用例删除。漂移侧 ①/①ᵃ（`unfulfilledDeclaration` / `unusedDeclaration`）的档位语料归 `desktop-archi-drift`（`drift/mod_test.rs`），本文件 MUST NOT 重复 |
| `crates/core/archi/src/drift/report_test.rs` | 档位语料（契约侧） | `severity(kind, element_has_code)` 逐值对拍（P1 恒 `error` / P2 恒 `warn` / P3 随元素事实两档 / P4 恒 `warn` / `apiEntryMissing` 恒 `warn`）；`ApiFindingSeverity` 二值（`Off` 零命中）；`ALL` 长度 11；drift 侧的词汇与 ①/①ᵃ 档位语料归 `desktop-archi-drift`（两侧互不重复） |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 报告面语料 | 金样随 `version 4` / 十一值 / 单支求值显式重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`api-mismatch` case 仍非空 `apiFindings`；`DRIFT_CASES` 登记面零改动 |

### 模块增量：基线读数与两处函数删除（archi-assets-phase-responsibility）

主基线「契约判据的验证语料与报告数基线」的**三项性质、历史链、语料守护、末行归零前提**逐字沿用；本变更只改读数与两处函数面：

| 项 | 变化 | 描述 |
|---|---|---|
| 基线读数（spec 面） | **重测替换** | 分母 **48**（`path` 非空元素）= 13（文档 + 接口都在盘）+ 33（`api = declared` 而接口定义缺）+ 2（`api = none`）；`docMissing` **35**（48 − 13）、`schemaMissing` **33**（新建，46 `api = declared` − 13 在盘）、`apiUndeclared` **12**（13 份 schema 在盘、12 个元素各一条——声明集完整者零条；每元素至多一条）、`apiEntryMissing` / `apiMissing` / `apiSignatureMismatch` / `apiUnexpected` / 其余各 0，`apiFindings` 合计 **80**；**`status = warnings`、`passed = true`**（存量无 `error` 档）。旧口径的两条断言作废：「`apiFindings = []` 因为接口面未启用」与「`docMissing` 38 条且永不纳管」 |
| 读数留痕 | **新增** | 一次全量 `archi_drift` 的逐 `kind` 计数表写进 change `reports/`（与基线表逐项相等）+ `git status` 显示 `reports/archi/` 未入库；MUST NOT 写入 crate 语料，MUST NOT 在断言里硬编码历史值 |
| `api::enabled` | **删除** | 判据面与 `archi_api check` 都不再有「接口面是否启用」这一层；`enabled` 的三条后果（冷启动态判据 / 本仓读数为 true / 与判据面同源）随函数消失，冷启动态由 `schemaMissing` 读数表达 |
| `api::gating_findings` | **删除** | 纳管子集退役后零调用点；`drift/mod.rs` 的 `derive_status` 直接吃全量 `apiFindings` |
| `ApiFindingSeverity::ALL` | **长度 3 → 2** | `Off` 退役；`as_str` 词面不变（`warn` / `error`） |
| 首错顺序的论证 | **改口** | 基线「优先级由『原则 4 先于原则 3』决定」保留；新增「资产段两项并列」的论证（两份资产两个对象，短路会让另一方隐身），并删去「`docMissing` 是 `apiMissing` 的可达性上界」这一旧推论（`error` 档现在要求元素有代码，上界改由元素事实承担） |
