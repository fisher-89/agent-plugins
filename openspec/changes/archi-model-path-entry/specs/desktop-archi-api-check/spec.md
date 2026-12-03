# desktop-archi-api-check Specification（delta: archi-model-path-entry）

## Purpose

判据面只改一件事：**删除 `api = none` 对入口判据的静默豁免**。`api` 答「有无公共 API 契约」、`entry` 答「有无模块入口」，两者正交；「无入口」的表达权收归 `entry = "none"`（三态第二态）。连带三处口径更新：入口判据对**所有 `path` 非空元素**执行，`apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ（否则实现段 ① 的短路会遮住 `schemaMissing` 元素的入口债，本仓 41 条读数不成立）；`EntryProblem` 收缩为两值（`OutsidePath` / `Duplicated` 已搬装载期，检查期不可达）；基线内部的编号错指（`⑤` / `④` → `②`）随本 delta 修正。

## MODIFIED Requirements

### Requirement: 十判据的定义与求值互斥顺序

检查 SHALL 对每个 **`path` 非空**的元素求值，顺序固定、分两段——**并列段（不短路）+ 实现段（单支首错）**：

```text
并列段（两步资产判据 + 一条入口判据；三步并列、各报一条、互不遮蔽）
  ⓐ schemaMissing   `api = declared` 且 `<叶段>.schema.json` 不在盘
  ⓑ docMissing      派生 `<叶段>.md` 不在盘
  ⓒ apiEntryMissing entry_state = Absent(Undeclared) / Invalid(_)
                     （**本变更：由实现段 ② 提升为并列段 ⓒ**）

实现段（单支首错；资产不在盘则相应步骤无对象）
  ① schema 不在盘 ⇒ 实现段短路（无声明集可判；MUST NOT 报 apiMissing / apiSignatureMismatch）
  ② apiMissing      schema 在盘时：接口声明 op / `$defs` 类型而代码导出集里没有
  ③ 一致性判据      schema 在盘时：apiSignatureMismatch / apiConstructorDeclared
  ④ apiUnexpected   `api = none` 而 `<叶段>.schema.json` 在盘（P1，排在该支第一位）

pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
  ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing
```

- **`api = none` 元素的求值链（本变更重写）**：`apiUnexpected`（P1，在盘即报）→ `docMissing`（P4，并列段 ⓑ）→ `apiEntryMissing`（并列段 ⓒ，入口不可用时一条，warn）。它 MUST NOT 报 `apiMissing` / `schemaMissing`（无接口面期望、无声明集）；MUST NOT 因「无公共 API」跳过入口判据。
- **`apiEntryMissing` 的触发面 = 所有 `path` 非空元素（本变更）**：`entry` 三态里只有「未声明」与「形态非法 / 不在盘」产这一条；`entry = "none"` 产 **零** finding。`api = none` 元素 MUST NOT 再被豁免——「没有门」与「明说无公共 API」是两个事实，前者只能由 `entry = "none"` 表达。这条同时删掉 `check.rs` 里 `match element.api { ApiStatus::None => continue }` 的分支：`api = none` 元素照常过入口判据，再走自己的 `apiUnexpected` / `docMissing` 支。
- **`entry = "none"` 的求值链**：入口判据零条目；其余判据（`apiUnexpected` / `docMissing` / `schemaMissing`）照常按 `api` / 资产事实求值。`entry = "none"` MUST NOT 被读成 `Absent(Undeclared)`——三态的第二态在判据面是「零 finding」，第一态是「一条 warn」。
- **`EntryProblem` 恰两值（本变更收缩）**：`Malformed`（I2 形态非法）与 `NotOnDisk`（存在判据，契约先行合法），两者同属 warn 面。`OutsidePath` / `Duplicated` 已搬装载期为 `DiagnosticKind::entryOutsidePath` / `duplicatePath`——检查期根本看不到那样的图，MUST NOT 在判据面保留第二份入口越界 / 重复探测。
- **并列段并列的理由（本变更扩充）**：`docMissing` 与 `schemaMissing` 是两个对象的两份缺口，短路任一方都会让另一方的债**结构性隐身**——本仓实测「有 schema 的元素必已有 md」，若按单链先判 `schemaMissing`，同 33 个元素的 `docMissing` 会被遮（只剩 2 条 `api = none` 元素的可见）。故并列段 MUST NOT 短路、MUST NOT 与实现段共用一个「同元素只一条」的名额。`apiEntryMissing` 与它们并列而不互遮：一个元素可以同时缺入口、缺 schema、缺文档，三条各报；更硬的理由是同一份实测——`schemaMissing` 的 33 个元素里绝大多数未声明 `entry`，若入口判据留在实现段 ②，① 的短路会让这些入口债同样隐身，`api = none` 豁免一删就会出现「参与面扩大、命中面反而缩小」的假读数。
- **实现段单支首错**：同一元素在该段内只产一条（②优先于③④、③优先于④）——因为它们判的是**同一个对象的同一类缺口进阶**。`apiEntryMissing` 仍 MUST NOT 收紧为 `error`：它报的是「判不了」而不是「判错了」（设计阶段的半成品是合法状态）；41 条 warn 不阻断 `passed`。
- **④ 的位置**：`apiUnexpected` 与文档 / 接口是否在盘无关，恒 `error`；它在 `api = none` 支内排第一，理由与基线一致——不让「没文档」遮住「放错位置的接口」。
- **ⓒ 的判定 SHALL 单点取自 `paths::entry_state`**：`Resolved` ⇒ 入口成立（零条）；`Absent(Undeclared)` / `Invalid(_)` ⇒ 一条 `apiEntryMissing`；`Absent(Disabled)` ⇒ 零条。判据面 MUST NOT 自行判文件存在性、MUST NOT 保留第二份入口探测、MUST NOT 由 `path` 类型推入口。
- **③ 的声明集 / 导出集口径（逐字保留）**：声明集 = 接口 `properties` 的 `x-function` 键集（**构造器双向都不参与比对**；schema 不在盘 ⇒ 无声明集 ⇒ ②③ 零判据）；导出集 = 元素的 `external` 代码导出（Rust 经 `pub mod` 链或 `pub use` 白名单可达的 `pub fn`；TS 经**入口导出闭包**可达的导出，定义见 `desktop-archi-api`「TS 导出闭包的取数面」，本能力 MUST NOT 另立第二份口径）。签名比对 SHALL 在**归一后**进行（AST 归一单行、参数名与空白不参与）。
- **`apiUndeclared` 只读 `<叶段>.schema.json` 的 `$defs` 键集**，MUST NOT 并读 markdown（markdown 无结构）；其声明集前提依赖 schema 在盘。
- **pair 锚点的形状与内部序**逐字不变（nested → ref → shadowing）；pair 锚点 MUST NOT 引用 `Model.relations`。
- **零第二份判定**：十一条判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置（逐字保留）**：判据面 MUST NOT 有「接口面是否启用」这一层——`api::enabled` 退役，全部 `path` 非空元素**恒参与**判据（本仓 48 个），不存在「部分元素豁免」的中间态，也不设白名单或开关。冷启动态由 `schemaMissing` / `docMissing` 的读数表达。

#### Scenario: 接口声明 op 而代码无

- **WHEN** 元素 schema 在案、入口存在，`properties` 声明 `parse` 与 `all_conclusions` 两个 op，代码只有 `parse`
- **THEN** 报一条 `apiMissing`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: 签名归一后比对

- **WHEN** 接口声明 `parse_cargo_test(input: string) -> SummaryReport`，代码把签名排成多行且参数名不同但类型序列相同
- **THEN** 归一后判定一致、零 `apiSignatureMismatch`；把返回类型改为 `Vec<SummaryReport>` 时报一条并给出两侧归一签名

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** 接口 `properties` 声明 `new`（`x-function`）而代码的 `new()` 由生成器产出
- **THEN** 报一条 `apiConstructorDeclared`，**不**同时报 `apiMissing`

#### Scenario: pair 锚点不引用 relations

- **WHEN** 构造「父 `$defs` 与子元素 `$defs` 类型名交集非空」且父子在模型里没有 `[[relation]]` 边
- **THEN** 仍报一条 `apiShadowing`（`element` = 父、`target` = 子）；模型零结构诊断

#### Scenario: entry 三态在判据面的三读数

- **WHEN** 分别对「`path` 非空、未声明 `entry`」「`entry = "none"`」「`entry` 命中在盘文件」三元素跑一次全量检查
- **THEN** 依次为：一条 `apiEntryMissing`（warn）；零 `apiEntryMissing`；零 `apiEntryMissing`。三例的 `status` 均不被 `apiEntryMissing` 抬成 `errors`（warn 档）

#### Scenario: api = none 不再豁免入口判据（本变更核心）

- **WHEN** 构造一个 `api = none`、`path` 非空、未声明 `entry` 的元素
- **THEN** 它产一条 `apiEntryMissing`（warn）与一条 `docMissing`（warn），并按其资产事实任产 `apiUnexpected`；MUST NOT 出现「`api = none` ⇒ 入口判据整支跳过」的旧读数；给它写 `entry = "none"` 后该条消失（零 finding）

#### Scenario: 入口不可用不遮蔽实现段（原「entry 优先互斥」换面）

- **WHEN** 某 `api = declared` 元素无可用入口，schema 在案且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 恰两条：`apiEntryMissing`（ⓒ，warn）+ `apiMissing`（实现段 ②，`error` 档，点名缺的 op）；同元素不出现 `apiUndeclared` / `apiSignatureMismatch`；入口债不再遮住实现债，反之亦然

#### Scenario: 并列段并列

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘、入口未声明
- **THEN** 恰三条（`docMissing` + `schemaMissing` + `apiEntryMissing`）；把它写成 `entry = "none"` 后回到两条；同元素零 `apiMissing`（实现段短路）

#### Scenario: 实现段首错

- **WHEN** 某元素 schema 在盘、派生 md 也在盘，入口可用且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 只按实现段报首错（`apiMissing` 一条）；同元素不出现 `apiUndeclared` / `apiSignatureMismatch`，也不出现 `apiEntryMissing`（入口可用）

#### Scenario: 接口未写即实现段短路

- **WHEN** 某 `api = declared` 元素的派生 md 在盘而 schema 不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `schemaMissing`，零 `apiMissing` / 零 `apiSignatureMismatch`（无声明集）

#### Scenario: none 支与 apiUnexpected 前置

- **WHEN** 构造两个 `api = none` 元素：一为派生目录里有 `<叶段>.schema.json` 且 md 不在盘；一为派生目录干净且 md 也不在盘；两者都声明 `entry = "none"`
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `schemaMissing`

#### Scenario: 越界与重复在检查期不可达

- **WHEN** 构造 `entry` 落在 `path` 之外、或两元素声明同一 `entry` 的模型，调检查面
- **THEN** 模型在装载期即停摆（`entryOutsidePath` / `duplicatePath`），检查面不产出任何 `apiFindings`；判据面 MUST NOT 存在 `EntryProblem::OutsidePath` / `Duplicated` 两个分支（源码零命中）

#### Scenario: 全文零启用前置

- **WHEN** 在「无任何元素 schema 在盘」的冷启动根上跑一次全量检查
- **THEN** 全部 `path` 非空元素参与判据：每个 `api = declared` 元素各一条 `schemaMissing`（并各自按 md 在盘与否决定 `docMissing`），每个未声明 `entry` 的元素各一条 `apiEntryMissing`；MUST NOT 出现「`apiFindings = []` 因为接口面未启用」这一旧口径

## Module Contract

### 模块增量：`api = none` 豁免删除与入口三态（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | 判据单点（本变更 −1 分支、+1 并列项） | 删除 `match element.api { ApiStatus::None => continue }` 对入口判据的豁免；`apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ（`entry_state` 的三态映射：`Undeclared` / `Invalid` ⇒ 一条 warn，`Disabled` ⇒ 零条）；`entry_missing_message` 按三态重写（`Undeclared` 去掉「补约定入口」措辞）；`EntryProblem` 恰两值（`Malformed` / `NotOnDisk`） |
| `crates/core/archi/src/api/paths.rs` | 入口三态（见 `desktop-archi-api`） | `EntryState::Absent(EntryAbsence)`；`EntryProblem` 两值；`entry_state` 只读显式 `entry` |
| `crates/core/archi/src/graph.rs` | 装载期停摆（见 `desktop-archi-model`） | `entryOutsidePath` / `duplicatePath`：检查期不可达的两条判据在此断 |
| `crates/infra/agent/src/sdk/archi_tool.rs`（`archi_api` 描述） | 描述面随动 | 「冷启动 ⇒ 每个 `api = declared` 元素一条 `schemaMissing`」句保留；补「`api = none` 不再豁免入口判据、无入口请写 `entry = "none"`」一句 |

### API: 判据面（零新 kind、零档位变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFindingKind` | 零改动 | 仍十一值；`apiEntryMissing` 的触发面扩到 `api = none` 元素，词面与档位（warn）不变 |
| `ArchiApiFinding.category` | 零改动 | 仍七组；`apiEntryMissing` 仍归 `entry` 组 |
| `EntryProblem` | 4 → 2 | `Malformed` / `NotOnDisk`；`OutsidePath` / `Duplicated` 零命中 |
| 求值顺序 | 一处分段换位 | `apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ；实现段编号 ②③④ 随之（`apiMissing` / 一致性 / `apiUnexpected`） |
| 判据面读数 | 变化 | 本仓 `apiEntryMissing` 由 0 → **41**（全 warn、不纳管）；`status` = `warnings`（41 条 `warn` 叠加存量 92 条 `warn`）、`passed` = `true` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 报告结构 / `status` / `passed` | 三合取形状与五值推导逐字不变；`warn` 不抬 `passed`，非空 `apiFindings` 按推导序必抬 `warnings`，MUST NOT 写成 `clean` |
| 前端契约面板 | 判据 chips 与计数零改动；`entry` 组的条目数变化属报告读数 |
| 生成物与绑定 | 零 DTO 变化 ⇒ 本 delta 不需要 `bindings:export` |
