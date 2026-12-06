# 提案: relation-types-and-line-semantics

> **变更**: relation-types-and-line-semantics（explore 标题「relation 增 `types` 与线形语义重构」）
> **日期**: 2026-12-04
> **状态**: draft（declaration-only 轮，三轮裁决后的最终范围）
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1–§4 是现状与三个子问题、§5–§6 是线形落法与影响面、§7–§8 是两轮裁决、§9 是「值面五拒」的机械判据、§10 是最终范围与三处已裁决遗留选择）
> **性质**: **声明面 + 呈现面的字段轮**——`relation` 增第五键 `types`（TOML / AST / DTO / 写面 / agent 参数面 / 画布），走「值面六拒」这一层检查；drift 对账、扫描面 per-name 种类、`ArchiRelationDetail` 事实面、模型拓扑与接口定义全部零改动。
> **不含（范围收口）**：
> ① **不做 drift 对账**——用户裁决「扫描 type 依赖实现成本高，所有与 `used` 相关的项目先不做」。`ArchiDriftKind` 仍 **8 值**、`FixScope` 仍 **9 值**、`scan/{mod,ts,rust}.rs` 零改动、`drift/mod.rs` 的 ⑦ᵃ 闸门仍 `apis.is_empty()`、`relation.rs` 零改动、`tests/corpus/drift/**` 零新增/零改动；
> ② **不做 per-name 种类取数**（`ImportSpecifier.import_kind` / `type_names` 不进 `DependencyEdge`）；
> ③ **`ArchiRelationDetail` 零新增字段**——纯 `types` 边零事实面（面板只呈声明清单，`archi_relation` 零 invoke）；
> ④ **边中点标记仍只列 `apis`**，不列 `types`；
> ⑤ **14 份角色 prompt 的登记清单不随动**（`types` 经工具参数面 / `archi_scaffold` 草稿 / 架构知识骨架发现；登记清单是相位职责摘要，不是字段全集——与 `apis` 当时的落地口径一致）；
> ⑥ **模型拓扑零改动、登记零回填**：本仓 142 条关系保持零 `apis` / 零 `types`，`graph/model/*.toml` 零 diff；
> ⑦ **接口定义零改动**：`.schema.json`（含 `Backend/Core/Archi.schema.json` 与 `Desktop/Views/Architecture.schema.json`）不在本相位写权内；生成物 `.i.*` 零改动，MUST NOT 调 `archi_generate`。

---

## 问题

### 一 · 关系上只有一张名字清单，值依赖与类型依赖挤在同一个能指里

`[[relation]]` 今天只有 `apis` 一张名字清单，语义是「这条依赖实际用到 `to` 元素的哪几个代码导出名」。但依赖有两种粒度：

| 粒度 | 例子 | 今天记在哪 |
|---|---|---|
| 运行时可调用符号（值依赖） | `import { archiGraph }` / `use archi::check` | `apis` |
| 类型 / 定义符号（类型依赖） | `import type { ArchiGraph }` / `use archi::model::Relation` | **无处可记**（要么塞进 `apis`，要么不记） |

把两者混成一张清单，后果不是「少一个字段」，而是三处不可辨：**模型读不出这条边借的是值还是类型**；**线形通道没有可表达粒度的信号**（见问题二）；**将来接 drift 对账时，无法按清单来源给出不同的「声明没用」结论**（`declared ∖ used` 报在哪张清单上，机器读不出来）。Rust 侧 `use` 不区分值 / 类型，这个不可辨不是 Rust 的缺陷，而是**声明面没有给类型依赖留位置**。

### 二 · 线形通道被状态占用，而本仓 142/142 条边在「无状态」实线上

现状 `edgeVisual(mark)` 把颜色与虚线绑在一个函数里，四值封闭：

```
none          实线  var(--chart-2)
unfulfilled   灰虚线 6 4
crossKind     橙虚线 4 3
exempt        灰实线
```

两个事实让这条通道今天几乎不承载信息：

- **本仓模型 142 条 relation、零 `apis`、零 `types`** ⇒ 142/142 走 `none` 实线；线形通道空闲，却没用来表达最基础的「这条边是什么粒度」。
- `crossKind` **无生产者**（只有测试手塞），`unfulfilled` 与 `exempt` 的区分完全依赖「虚线 vs 实线」——一旦虚线被粒度征用，这两个状态就只剩同一种灰。

需求给的硬约束只有一条：**线形只表达 `apis`（实线）/ 纯 `types`（虚线）**；「两者皆空 / 未实现 / 其他异常」不再占线形通道。这不是换配色，是把「形状」与「颜色」拆成两条正交通道。

### 三 · 「补充对应的检查」有两条真实岔路，而本期只能走 L1

`types` 的检查面有三档，可行性差异很大（explore §4 / §8.2）：

| 档 | 内容 | 事实面要求 | 本期 |
|---|---|---|---|
| **L1 值面** | `types` 五类形态拒收 + 跨清单同名拒收 | 零（纯解析期） | **做** |
| **L2 并集对账** | `declared = apis ∪ types`，按事实种类落 `undeclaredType` / `unusedTypeDeclaration` | 要 per-name 种类（TS 侧可得、Rust 恒「未知」） | 不做 |
| **L3 分 namespace 严格** | `used_apis = value ∪ unknown`、`used_types = type ∪ unknown`，两 namespace 各自两桶 | 同 L2 + 推翻「type-only 对 apis 同权」 | 不做 |

用户裁决是「先不做 drift」——**L2 / L3 整体延后**。本期「检查」的落点因此必须说清楚：**是解析期的值面六拒（L1），不是「设计 ⇄ 实际」的对账**。这不是把需求缩水成「不检查」：六拒把「写重了 / 写空了 / 写成路径了 / 两张清单撞名了」全部变成带位置的停摆诊断；只是「写进去的名字有没有被代码用到」这一问，留到接上扫描事实的那一轮。

### 四 · 四个 `apis.length === 0` 闸门对纯 `types` 边各是一道盲区

`apis` 为空在当前代码里被当成「什么都没声明」，共有四处（explore §8.1）：

| # | 位置 | 现状 | 纯 `types` 边会怎样 | 本期处置 |
|---|---|---|---|---|
| 1 | `drift/mod.rs` ⑦ᵃ 闸门 | 整段跳过名字级对账 | `types` 声明不进任何检查 | **不改**（drift 延后；只改闸门会把 `used` 全集报成「用了没声明」） |
| 2 | `architecture-dashboard.tsx` 取数前置 | 不发起 `archi_relation` | 点开纯 `types` 边零事实面 | **不改**（本期事实面只对账 `apis`；面板只呈声明清单） |
| 3 | `relation-info.tsx` 空态③ | 整个事实段不渲染 | 纯 `types` 边被当成「什么都没声明」 | **改**：拆「两清单皆空」与「仅声明类型依赖」两种空态 |
| 4 | `relation-edge.tsx` 中点标记 | `apis` 为空不落标记点 | 纯 `types` 边没有声明入口 | **不改**（已裁决：中点标记只列 `apis`，声明清单只在右栏面板呈现） |

**关键纪律**：#1 与 #2 的「不改」不是遗漏，是「本期 `types` 不承载事实面」的推论。若只放宽 #1 的闸门而不把求差入参换成 `apis ∪ types`，每条纯 `types` 边都会吐一条 `undeclaredApi` 假阳——这比不改更糟。下次接 drift 时，闸门与求差入参、`relation.rs` 的两桶**必须同批**改（施工图见「风险」R4）。

### 五 · 一句话

**问题不是「TOML 里少一个键」，而是「关系的依赖粒度没有可声明的位置，线形通道又没有可表达粒度的语义」**。处置必须同时做三件事：给 `types` 一个与 `apis` 同纪律的声明位（含跨清单撞名拒收）、把线形让给粒度而把状态迁到颜色 / 徽标、把纯 `types` 边在面板里从「什么都没声明」里分出来。只做其中一件，另一处仍会把粒度读丢。

---

## 提案

### 一 · 数据面：`types` 是关系的第五键

| 层 | 落点 | 形态 |
|---|---|---|
| TOML | `parse/toml.rs` `RawRelation` | `types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）——`Option` 让「省略」与「写了 `[]`」可分，`Spanned` 让逐项拒收能报到列 |
| AST | `model.rs` `Relation` | `types: Vec<String>`（缺省空、与 `apis` 同列的开放值集、不进任何 `ALL`） |
| 线面 | `dto.rs` `ArchiRelation` | `types: Vec<String>`（字段不省略、原文序、零归一）；`ArchiRelationDetail` 零新增字段 |
| 写面 | `edit/mod.rs` `RelationSpec` + `new_relation_table` + 回读自证 | 三态 `Option<Vec<String>>`；键序 `from` / `to` / `desc` / `apis` / `types`；`action = delete` 与字段互斥扩到三字段 |
| agent | `sdk/archi_tool.rs` / `sdk/mount.rs` | 两处参数面（内联出边 + 独立关系工具）+ 两处 JSON schema + `WRITE_LIMITS.relation_types`；`relations` 描述「不得带 desc / apis」→「desc / apis / types」 |
| 前端 | 生成的 `bindings.ts` / 画布 | `ArchiRelation.types` 投影；线形由声明形态决定；面板两组声明清单 |

**值面六拒**（与 `apis` 共用同一份形态判据，不做第二份）：

| # | 拒收形态 | 机械判据 | 为什么拒 |
|---|---|---|---|
| 1 | 空串 | `name.is_empty()` | 空项没有名字 |
| 2 | 含空白 | `chars().any(char::is_whitespace)` | 空白 = 签名 / 参数形状混入 |
| 3 | 含 `::` | `name.contains("::")` | 限定路径不是名字；取值域是 `to` 元素的导出名，不是路径空间 |
| 4 | 同名重复 | `BTreeSet::insert` 失败 | 不做静默去重——「写重了」与「写对了」必须可辨 |
| 5 | 显式空数组 | `types.is_empty()` | `types = []` 与省略同义；位置取 relation `from` 键的 span |
| 6 | **跨清单同名** | `types ∩ apis ≠ ∅` | 同一个名字不能既是值又是类型；写进两张清单等于让「这条边借了什么」不可判——**这是 `types` 独有的第六拒**（`apis` 自己不需要它） |

**两条与 `apis` 的边界**：

- **允许同时非空**：一条边可以既借值又借类型。线形优先级因此显式定为「`apis` 非空 ⇒ 实线；纯 `types` 才虚线」，MUST NOT 让「混写」与「纯 types」在线形上不可辨。
- **取值域同 `apis`**：`to` 元素的代码导出 / 定义名，逐字符比对；MUST NOT 收窄为「接口定义 `<叶段>.schema.json` 的 op / `$defs` 名」（留白接口会让 `types` 不可用），也 MUST NOT 放宽为协议正文。与接口资产 DTO 的 `types`（`$defs` 本地定义键）**同名不同物**，本提案不碰后者。

### 二 · 检查面：本期只做 L1，drift 对账留施工图

- **L1（本期）**：解析期六拒，命中一律 `invalidValue` + 位置，模型整体停摆；写面不写第二份判据（靠「写后再解析」自证）。
- **L2 / L3（不做）**：不新增 `ArchiDriftKind`、不改 `ALL` / `drift_severity` / `drift_fix_scope`、不动扫描面、不动 `relation.rs`、不加语料金样。`types` 本期是「声明面事实」，不是「判据」。
- **下次接上时的施工图（只登记，不在本期实施）**：闸门 `apis.is_empty() && types.is_empty()` **与**求差入参 `apis ∪ types` 必须同批；`relation.rs` 的 `api_buckets` 入参与 `declared` 同步换 union；`declared ∖ used` 的归属口径（N1 合并 / N1b 同 kind 两条 / N2 新 kind）在那一轮裁决。只改闸门 = 假阳（见「问题四」）。

### 三 · 视觉面：线形 = 粒度，颜色 = 状态

两条通道正交，各自有唯一含义：

| 通道 | 取值 | 语义 |
|---|---|---|
| **线形**（唯一生产者 = 声明形态） | `apis` 非空 ⇒ 实线；纯 `types` ⇒ 虚线 `6 4`；两者皆空 ⇒ 实线 | 这条边声明的**粒度** |
| **颜色**（唯一生产者 = 边标记） | `none` 主色 `var(--chart-2)` / `unfulfilled` `var(--fail)` / `crossKind` `var(--warn)` / `exempt` `var(--muted-foreground)` | 这条边的**状态** |

- **`unfulfilled` 由灰虚线改灰红实线；`exempt` 仍灰**：不调色的话「未兑现」与「豁免」在虚线让位后完全同款——explore §5 甲方案已点名这一必然后果。调色只动 `marks.ts` 一个映射，不动 `EdgeMark` 四值词汇。
- **`edgeVisual` 拆面**：返回值收为 `{ stroke }`（不再携带 `dasharray`），虚线由新纯函数 `granularityDash(relation)` 给出；两处在 `toEdges` 组合，边组件与箭头不感知语义。
- **状态不再占形状**：未兑现 / 豁免 / 跨 kind 的详情由颜色、边中点标记的着色与右栏关系面板的徽标承载；面板徽标仍取 `ArchiRelation.mark`。
- **两者皆空的边仍在**：实线 + 状态色（不是隐形、不是删除），只是不再用形状表达「未声明粒度」。
- **力导权重**：`weight = apis.length + types.length × 0.5 + 1`，**归一化后接 `forceLink.strength`**（`weight / maxWeight × 0.9`），`distance` 不动；作用域仅聚焦卡片内部那张力导图。现状 `weight` 是死字段（全仓零读取、d3-force 不读 `link.weight`），本期**同时接线**，否则「给一半权重」没有落点。

### 四 · 写面、工具面与编排文案

- **写面**：`RelationSpec.types` 三态；新关系键序 `from` / `to` / `desc` / `apis` / `types`；`changed` 子集扩为 `desc` / `apis` / `types`；`action = delete` 项带任一字段即 `Err`（文案「不得带 desc / apis / types」）；回读逐字段比对。
- **agent 参数面**：内联出边与独立关系工具各增 `types`（`string[]`，省略 = 不动，`[]` = 清键），上限 32 项 × 128 字符；`archi_scaffold` 草稿在 `# apis` 旁增 `# types` 与同一组纪律；`relations` 的 delete 描述同步三字段。
- **编排文案**：`core/orchestration/src/prompt.rs` 与 `infra/archi/src/runner.rs` 的「登记类（entry / path / apis / schema / doc）」→ 补 `types`；`infra/agent/src/compose.rs` 的同类 doc 注释随动。**本期没有 `types` 判据**，该清单是登记字段全集，MUST NOT 被读成「已有 types finding」。

### 五 · 与 explore 的收口（裁决落地，不再留待决）

| 项 | explore 状态 | 本提案 |
|---|---|---|
| 检查口径 | L1 / L2 / L3 三档待裁 | 定稿：**只做 L1**（值面六拒）；L2/L3 与 `used` 相关的全部延后（用户裁决） |
| 线形的「其余状态」 | 甲 / 乙 / 丙三案 | 定稿：**甲 + 调色**——形状只讲粒度，颜色讲状态；`unfulfilled` 改 `--fail` 以与 `exempt` 可分 |
| `apis` 与 `types` 同时非空 | 暗示允许 | 定稿：**允许**；线形优先级 `apis` 非空 ⇒ 实线；跨清单同名拒收 |
| 关系面板 | 并列两组两桶 / apis 优先 | 定稿：**两组声明清单并列**（APIs / types，零取数）；事实面仍只对 `apis` 取数；纯 `types` 边只呈声明 |
| 中点标记列不列 types | 已裁：不列 | 定稿：不列；`EdgeLabel` 零改动 |
| 力导权重吃不吃 types | 已裁：吃一半 | 定稿：`TYPES_WEIGHT = 0.5` + **接线到 `strength` 并归一化** |
| 第 ① 道闸门（drift）是否带上 | 先「带上」后「收回」 | 定稿：**不带**（与 drift 一体，见「问题四」） |

---

## 能力

### 新增能力

**无。** 载体全部是既有能力：模型字段面归 `desktop-archi-model`、画布与关系面板归 `desktop-archi-canvas`、agent 工具参数面对归 `desktop-archi-agent`、门禁反馈文案归 `desktop-change-orchestration`。

### 修改的能力（四项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-model` | MODIFIED ×3 | ①「架构模型文件格式与字段封闭」：关系四键 → 五键、`types` 值面六拒（含跨清单同名）、开放值集与取值域、协议正文边界；②「模型写回原语族」：`RelationSpec.types` 三态、新关系键序、delete 互斥三字段、`changed` 子集、回读；③「IPC 命令面契约（九命令）」：`ArchiRelation.types` 模型拷贝；`ArchiRelationDetail` 零新增字段、`declared` 仍只 `apis` |
| `desktop-archi-canvas` | MODIFIED ×2 | ①「漂移标记呈现契约」：线形改由声明形态决定、颜色承载四值标记、`unfulfilled` 调色、虚线与标记解耦；②「关系信息面板与边点击」：声明清单拆两组、空态拆「两清单皆空 / 仅声明类型依赖」、取数前置仍 `apis` |
| `desktop-archi-agent` | MODIFIED ×3 | ①「archi_scaffold 新元素模板契约」：`# types` 一行纪律 + 跨清单同名纪律、关系键面「四键」→「五键」；②「archi 写工具面」：两处参数面增 `types`、delete 互斥三字段、描述面随动；③「写工具的响应体与错误面契约」：`changed` 子集扩 `types`、入参上限增 `relations[].types` |
| `desktop-change-orchestration` | MODIFIED ×1 | 「ArchiCheck 步接线与反馈边」的登记类字段清单补 `types`（本期无 types 判据，只扩字段全集措辞）；同段「三份 planner md 由本变更按写权分工改写（口径见 AC-11）」在正文与 scenario 两处**同批重锚**为「历史轮 `archi-assets-phase-responsibility` 改写、本轮零改动」——该句是本变更相对基线的第二处差异，锚点原属历史轮、AC-11 在本提案是架构契约资产与版本（与 14 份角色 prompt 零改动的口径见 AC-10 对齐）；`prompt.rs` / `runner.rs` / `compose.rs` 三处载体同批 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-drift` | 对账零改动：⑦ᵃ 闸门仍 `apis.is_empty()`、`api_buckets` 入参仍只 `apis`、`ArchiDriftKind` 仍 8、`FixScope` 仍 9、语料金样零新增。`types` 本期不产生任何漂移条目 |
| `desktop-archi-gate` | 门禁结论语义与 `FIX_HINT` 的取段判据零改动；`FixScope` 不新增 `RelationTypes`（无新 kind 需要映射） |
| `desktop-archi-api` / `desktop-archi-api-check` | 接口定义（`.schema.json`）与 `archi_api` 三动作零改动；`ArchiInterfaceAsset.types` 是另一件事，本变更不碰 |
| `desktop-archi-contract-panel` | 契约视图（生成物三类差异 + 契约判据两轴）零改动 |
| `desktop-ipc-type-bindings` | 无新增 DTO 类型、无新增命令 ⇒ 清单成员 / 计数 / 首尾锚零变化；`ArchiRelation` 只是字段扩充（清单守卫内唯一随动是 `ArchiRelation` 字段序断言改七字段，属测试面机械随动、不构成该能力 delta），生成物经 `bindings:export` 刷新 |
| `desktop-phase-prompts` | 14 份角色 prompt 的登记清单不随动（见「不含 ⑤」）；`phase_table.rs` 装配面零改动 |
| `desktop-archi-file-tree` / `desktop-archi-chat` / `desktop-write-protection` | 零触点：`path` / `entry` / 文件树标记 / 会话来源 / 写权矩阵逐字不变 |
| `repo-archi-model` / `desktop-crate-layout` | 模型拓扑（54 元素 / 142 关系）与 crate 分层零改动 |

---

## 变更范围

> **权威清单（逐行销账，不按表外反推）**：① 下表每行 MUST 有对应改动，零 diff 行须在实现期说明并给核实依据；② `git status --porcelain` 出现**表外文件**时先按本 change 的 spec delta 逐条对照——delta 要求改的 MUST 补登进表，delta 未要求的才判误改；③ 本 change 目录与 `openspec/specs/**`（基线 zero-touch）不在销账面。

### 实现文件

> **本 change 的架构契约资产清单（T11 / CA9 的核对对象）**：
> - **模块文档**：`.dev-team/architecture/models/Backend/Core/Archi.md`、`.dev-team/architecture/models/Desktop/Views/Architecture.md`（本相位落初稿，逐项见下文「架构契约资产」表）；
> - **接口定义**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`.dev-team/architecture/models/Desktop/Views/Architecture.schema.json`（**零改动**，归下游契约相位）；
> - **模型声明**：`.dev-team/architecture/graph/model/*.toml`（**零拓扑改动、零登记回填**）；
> - **archi 生成物**：`.i.rs` / `.i.ts`（**零改动**，本相位 MUST NOT 调 `archi_generate`）。
>
> 本表与下文「架构契约资产」表共同构成本 change 的实现文件清单；零改动项 MUST 在实现期以 `git diff --name-only` 核实。

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs` | `RawRelation.types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）；`validate_apis` 泛化为按清单名出文案的共用形态校验（两清单同一份判据，避免第二份）；新增**跨清单同名**拒收（`types ∩ apis`，位置取 `types` 侧重复项 span）；`ELEMENT_FIELD_NAMES` 八项不动（那是元素字段面）；`deny_unknown_fields` 逐字保留 |
| `packages/desktop/src-tauri/crates/core/archi/src/model.rs` | `Relation.types: Vec<String>`（缺省空；注释写明「与 `apis` 同纪律的开放值集、不进任何 `ALL`」）；其余字段与派生零变化 |
| `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | `ArchiRelation.types: Vec<String>`（字段不省略、原文序、`to_relation` 逐条拷贝零归一）；`ArchiRelationDetail` **零新增字段**（`declared` 仍只 `apis`）；doc 注明「`types` 不进 detail——面板从图载荷读声明」 |
| `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs` | `RelationSpec.types: Option<Vec<String>>`（`None` 不动 / `Some(空)` 删键 / 设值）；`write_relation_fields` / `new_relation_table`（键序 `from`/`to`/`desc`/`apis`/`types`）/ `verify_relation_upsert` 回读比对；`check_relation_batch` 的 delete 互斥扩到 `desc` / `apis` / `types`；`relation_tally` / `relation_changed` 扩 `types` |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` | `RelationWriteInput.types` + 内联 `RelationSpec.types` 解析（`optional_text_list`）；`SCAFFOLD_TEMPLATE` 的 `# apis` 后增 `# types` 两行纪律（只写名字 / 逐项非空 / 同名不重复 / 显式空数组被拒 / **与 `apis` 撞名被拒** / 生成物面留空 / 差额看 `archi_drift`）；`relations` 的 delete 描述三字段 |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` | `WRITE_LIMITS.relation_types`（32 项）；两处 JSON schema 增 `types`（`maxItems` / `maxLength` 与 `apis` 同源）；`relations` 描述「不得带 desc / apis」→「desc / apis / types」；`archi_relation` 参数面增 `types` |
| `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs` | 写权分工对照的登记类清单：`entry / path / apis / schema / doc` → `entry / path / apis / types / schema / doc` |
| `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs` | `FIX_HINT` 的登记类清单同步补 `types`（同一字面量、单常量两段句的结构不变） |
| `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` | 登记字段 doc 注释补 `types`（零行为改动） |
| `packages/desktop/src/views/architecture/lib/marks.ts` | `EdgeVisual` 收为 `{ stroke }`；`edgeVisual(mark)` 只出颜色（`none` 主色 / `unfulfilled` `--fail` / `crossKind` `--warn` / `exempt` 灰 / 词汇外中性）；新增 `granularityDash(relation)`（`apis` 空且 `types` 非空 ⇒ `'6 4'`，否则 `null`） |
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 注释随动（`unfulfilled` 不再描述为「灰虚线」）；派生行为零改动 |
| `packages/desktop/src/views/architecture/components/graph/node-relation-graph.tsx` | `toEdges` 两处组合 `stroke: edgeVisual(mark).stroke` 与 `strokeDasharray: granularityDash(relation)`；`data` 仍只带 `apis`；选中加粗逐字保留 |
| `packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts` | `weight = apis.length + types.length * TYPES_WEIGHT + 1`（`TYPES_WEIGHT = 0.5`）；`maxWeight` 归一后接 `forceLink.strength`（最高权重才拿到 0.9），`distance` 不动 |
| `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx` | 声明清单拆两组（声明 API / 声明类型，均零取数）；空态拆「未声明依赖粒度（选填）」（两清单皆空）与「仅声明类型依赖（本期不取事实面）」（`apis` 空、`types` 非空）；事实四段仍只在 `apis` 非空时渲染 |
| `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` | `bindings:export` 重导（非手改）：`ArchiRelation.types` 字段；提交前人工核对 `git diff` |
| `packages/desktop/package.json` | `version` `0.7.42` → `0.7.43`（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |

### 测试文件

| 文件 | 改动 |
|---|---|
| `.../core/archi/src/lib.rs` | crate 尾追加 `#[cfg(test)] mod lib_test;` 挂载行（与既有 `mod diff_test;` … `mod search_test;` 同址同形；模块级落点见 `test-design.md` 的 `Backend.Core.Archi` 章） |
| `.../core/archi/src/lib_test.rs`（新） | 模块级章节（解析 → AST → DTO → 写面三段同源）：`types` 三态（省略 / 单名 / 多名）入模型且原文序、`types = []` 与省略可辨（位置取关系 `from` 键行）；五类形态拒收各一条 `invalidValue`（带位置；含括号形状与非法定字符面零诊断的反向锚、一次报全不短路）；**跨清单同名第六条** + 跨清单不越界；`apis` 五拒与 `api = ["X"]` 的 `unknownField` 逐字保留；`types` 不在 `ELEMENT_FIELD_NAMES`；`Relation.types` 缺省空且参与结构比较；`ArchiRelation` 第七字段（`types` 末位、空数组仍出线）；`ArchiRelationDetail` 零 `types` 键且字段数不变；`graph_view` 三段同源；写面三态 / 五键键序 / delete 带字段三路皆拒 / `changed` ⊆ `{desc, apis, types}` / 同值重放幂等 / 回读比对含 `types` / 越界只由重解析自证；`is_identifier`·`is_fqn` 契约 op 与封闭词汇的零改动回归锚 |
| `.../core/archi/src/model_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（`派生相等语义` 三形态与 `relation()` 构造器随动）——`types` 参与结构比较、空表与「未声明粒度」同值（语义断言在 `lib_test.rs`） |
| `.../core/archi/src/graph_test.rs` / `diff_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（字段面随动，零断言语义变化） |
| `.../core/archi/src/dto_test.rs` | `ArchiRelation.types` 投影逐字且原文序、字段不省略（空数组仍出线）；字段序断言的末尾字段由 `apis` 改为 `types`；`ArchiRelationDetail` 字段集/字段数零变化 |
| `.../core/archi/src/edit/mod_test.rs` | `apply_relation_upsert` 夹具签名扩 `types: Option<&[String]>`（既有关系用例逐条机械随动）；新增 `关系回读types不等即mismatch`（回读逐字段比对：`types` 顺序不同也算不等、事实段并列两侧清单）；既有三态 / 键序 / delete / `changed` 用例原样复跑（语义用例在 `lib_test.rs`） |
| `.../infra/agent/src/sdk/archi_tool_test.rs` | 两处参数面 `types` 的 E1 上限；`relations[].types` 拒绝/接受；`changed` 子集含 `types`；`SCAFFOLD_TEMPLATE` 的 `# types` 行与纪律块（块取法扩张免疫、不与 `# apis` / `# api` 互顶替） |
| `.../infra/agent/src/sdk/mount_test.rs` | `WRITE_LIMITS` 12 → 13 项（`relation_types`＝32；`限额数字单点` 的逐项断言与「schema 限位键零裸数字」同批）；两处参数面 `types` 的 `maxItems` / `items.maxLength` 派生断言与描述（「只写名字」/「省略 = 不动，[] = 清键」）；`types` 书写在 `apis` 之后；`relations` 描述「不得带 desc / apis / types」与既有三句纪律逐字保留；`archi_scaffold` 描述「关系四键」→「关系五键」正反两向 |
| `.../infra/archi/src/lib.rs` | crate 尾追加 `#[cfg(test)] mod lib_test;` 挂载行（与既有 `mod runner_test;` / `mod report_test;` 同址同形；模块级落点见 `test-design.md` 的 `Backend.Infra.ArchiRuntime` 章） |
| `.../infra/archi/src/lib_test.rs`（新） | 模块级章节：`FIX_HINT` 登记段六项清单与拓扑段逐字（`REGISTRY_SEGMENT` 单源锚、两句各恰一次、描述/实现/测试三处同批）；反馈文本登记段恰一次与「报告只含登记类判据 ⇒ 只出登记段」；`file_stem` 三态与 `LocalArchiCheck` 零字段可装箱的契约 op 回归；`ArchiDriftKind::ALL` 仍 8 / `FixScope::ALL` 仍 9 的零漂移判据回归 |
| `.../infra/archi/src/runner_test.rs` | `FIX_HINT` 登记类新字面量（全部硬编码处同批）；单源锚（一个常量、两句各恰一处）与取段四态逐字保留 |
| `.../core/orchestration/src/prompt_test.rs` | 写权分工两行对照的登记类新字面量（`prompt_test.rs` 内三处常量/断言同批）；其余断言逐字保留 |
| `.../infra/agent/src/compose_test.rs` | 新增 `archi_matrix登记字段doc注释补types`：doc 行含 `entry` / `path` / `apis` / `types` 四项、旧三项形态零残留（`include_str!("compose.rs")` 源码文本锚，零行为）；既有工具集合 / 注入矩阵 / `model_write_lock` 对拍断言原样复跑 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | ① `生成物_关系与详情字段面`：`ArchiRelation` 字段名向量由**六字段改七字段**（`types` 末位追加、前六字段零位移）+ `types: string[]` 出线断言，`ArchiRelationDetail` 字段序零变化，文件头 doc 注释随动；② 新增 `生成物_zod关系schema含types且详情零types键`：`ArchiRelationSchema` 含 `types` 字符串数组项、`ArchiRelationDetailSchema` 零 `types` 键；③ **四份清单计数与首尾锚逐字不变**（零新增命令 / 零新增 DTO 类型，`ArchiRelation.types` 只是既有类型的字段扩充） |
| `packages/desktop/src/views/architecture/lib/marks.test.ts` | `edgeVisual` 四值颜色（含 `unfulfilled` → `--fail`）与词汇外中性；`granularityDash` 三态（apis / 纯 types / 皆空）；不再断言 `edgeVisual` 返回 `dasharray` |
| `packages/desktop/src/views/architecture/lib/drift-marks.test.ts` | 图夹具的 `relations[]` 补 `types: []`（`ArchiRelation` 字段面随动；派生行为零断言变化） |
| `packages/desktop/src/views/architecture/hooks/use-archi-graph.test.ts` | 图夹具的 `relations[]` 补 `types: []`（字段面随动，零断言语义变化） |
| `packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` | 边样式常量换面（`NEUTRAL` / `UNFULFILLED` / `CROSS_KIND` / `EXEMPT` 拆成 stroke 与 dash 两维）；新增「纯 types 边虚线、apis 边实线、两者皆空实线」的确定性用例；漂移面 `unfulfilled` / `exempt` 的样式断言随调色换面；`archi-edge-label` 仍只列 `apis`；`relation()` 夹具补 `types` |
| `packages/desktop/src/views/architecture/components/model-info.test.tsx` | `relation()` 夹具补 `types: []`（`ArchiRelation` 字段面随动，零断言语义变化） |
| `packages/desktop/src/views/architecture/components/dashboard/relation-info.test.tsx` | 两组声明清单段（APIs / types）；「两清单皆空」与「仅 types」两种空态的 testid/文案；纯 types 不渲染事实段；`state.detail === null` 时声明段仍按图载荷渲染；`relation()` 夹具补 `types` |
| `packages/desktop/src/views/architecture/components/graph/use-relation-graph.test.ts`（新） | 权重接线确定性用例：同规模下 `types` 半权与 `apis` 全权的 `strength` 差异可复现（归一化后最高权重才 0.9，零权重不抛错） |

> **落点偏离说明（逐行销账的底账）**：解析面用例（`types` 三态 / 五类形态拒收 / 跨清单同名 / `apis` 五拒回归）按 `test-design.md` 的 `Backend.Core.Archi` **模块级**落点进了新增 `core/archi/src/lib_test.rs`，`core/archi/src/parse/toml_test.rs` 因此**零 diff**——本表不列该文件（早前版本把它记在 `toml_test.rs`，与实际不符，上两行即校正）。同理 `FIX_HINT` 的登记类新字面量在 `infra/archi` 侧由新增 `lib_test.rs` 与 `runner_test.rs` 两处共担（`lib_test.rs` 承接模块级单源锚，`runner_test.rs` 承接文件级断言）。

### 架构契约资产（模块文档 / 接口定义 / 模型声明 / 生成物）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 初稿：①「承载理由」补「依赖有两种粒度，所以关系上有两张清单」——`apis` 记运行时符号、`types` 记类型 / 定义符号，混成一张会让「借了什么」不可辨；②「不变量」的「名字级两桶只对写了 `apis` 的关系」补一句「`types` 本期只登记与呈现、不进两桶与任何漂移判据；接上对账时闸门与求差入参必须同批换 union」。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 初稿：①「画布与边标记」的「边样式四值封闭」换面为两通道——线形只讲粒度（apis 实线 / 纯 types 虚线 / 皆空实线）、颜色讲状态（`unfulfilled` 改 `--fail`）；②「信息面板两态」的关系态七段 → 八段（声明 API / 声明类型两组）、空态拆「两清单皆空」与「仅 types」；③「取数纪律」补「纯 `types` 边零 invoke」；④「聚焦卡片与子元素力布局」补权重半额与归一化接线；⑤同批校正存量 doc 漂移：部件地图的 `straight-edge.tsx` / `curve-edge.tsx` → `relation-edge.tsx`。MUST NOT 列接口名 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零改动**：`types` 是进程内模型字段与 DTO 字段，不进 `is_identifier` / `is_fqn` 两个 op 的签名；本相位 MUST NOT 写接口定义 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` | **零改动**：接口面留白（`$defs {}` + `properties {}`），前端组件不进契约 |
| `.dev-team/architecture/graph/model/*.toml` | **零拓扑改动、零登记回填**：零新增 / 改名元素 ⇒ 本相位的 `entry` / `path` 登记预测为空集；零新增关系，142 条既有关系保持零 `apis` / 零 `types`（本变更不要求给存量边补粒度）；`archi_drift` 的 `structuralErrors` 仍空、54 元素 / 142 关系不变 |
| archi 生成物 `.i.rs` / `.i.ts` | **零改动**：接口定义零变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate`（tauri-specta 的 `bindings.ts` / `bindings.zod.ts` 是另一类生成物，按「实现文件」表经 `bindings:export` 刷新） |
| `.dev-team/architecture/decisions/**` | **零改动**：本变更不动元素粒度 / 分层决策；不新增 ADR |

### 不要修改

| 对象 | 理由 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/scan/**` | facts 侧零改动：不做 per-name 种类、不产 `type_names`、`type_only` 语句级语义逐字保留 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/**` | ⑦ᵃ 闸门仍 `apis.is_empty()`、`api_buckets` 调用面与两桶装配零改动；`ArchiDriftKind` / `FixScope` 的 `ALL` 长度断言不变 |
| `packages/desktop/src-tauri/crates/core/archi/src/relation.rs` | `declared` 仍只 `apis`；`ArchiRelationDetail` 零新增字段 ⇒ 本文件零 diff |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/**` | 金样零新增 / 零改动（现无 fixture 写 `types`，冷启动零噪声仍成立） |
| `packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs` | 六组封闭词汇逐字不变；`types` 与 `apis` / `doc` / `entry` 同列开放值集，不进任何 `ALL` |
| `packages/desktop/src-tauri/crates/core/archi/src/api/**` | 接口装载 / 判据 / 生成物渲染零改动 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 取数前置仍 `apis.length > 0`（纯 `types` 边零事实面）；两态切换与 selectedEdge 逻辑零改动 |
| `packages/desktop/src/views/architecture/components/graph/relation-edge.tsx` | 中点标记仍只列 `apis`；边组件只消费 `style` / `data.apis`，不感知粒度与状态语义 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/**` | 14 份角色 prompt 零字节变化（见「不含 ⑤」）；`phase_table.rs` 装配面零改动 |
| `packages/desktop/src-tauri/Cargo.toml` | 版本纪律：crate 版本行 MUST NOT 跟随 `package.json` |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

### 已知存量 spec 漂移（本变更不修，点名以免被当成新引入）

| 位置 | 现状 | 处置 |
|---|---|---|
| `desktop-archi-canvas` 的 Module Contract | 仍列 `straight-edge.tsx` / `curve-edge.tsx` / `edge-arrow.tsx` 三个文件；现状是 `relation-edge.tsx` 一个文件（最近一次「边中点标签」提交合并） | 本 delta 的 Module Contract 增补 `relation-edge.tsx` 并注明取代关系；主基线旧行不在本 change 重写（避免把无关 diff 混进信号） |
| `desktop-archi-agent` 的旧「模块增量：关系键面与 apis 纪律」 | 描述的 `archi-knowledge.md`「位置与键形」/「字段纪律」两段已随知识骨架五段化退役 | 本变更不碰知识骨架（体量锚 2874 B / 3063 B 冻结）；该旧增量行归 spec 清洗轮 |
| `desktop-archi-model` 的 `path` / `entry` 范围判据两条 requirement（「`path` 与 `entry` 的范围不变式」/「`path` 范围判定」） | 早期增量行与新语义叠加，存在重复叙述 | 本变更只改三处 requirement；未触碰段落逐字保留，归独立治理轮 |

---

## 验收标准

1. **AC-1 · 解析面（值面六拒）**：`parse/toml.rs` 的 `RawRelation` 含 `types`（`Option` 形态，省略与 `[]` 可辨）；`core/archi/src/lib_test.rs`（新增）覆盖 `types` 三态、五类形态拒收（空串 / 空白 / `::` / 同名重复 / 显式空数组）与**跨清单同名**第六条，全部 `invalidValue` 带位置；`apis` 既有五拒与 `api = [..]` 的 `unknownField` 逐字保留（用例在 `lib_test.rs`，`parse/toml_test.rs` 零 diff）；`types` 不在 `ELEMENT_FIELD_NAMES`（元素字段面仍八项）。
2. **AC-2 · AST / 投影**：`Relation.types` 与 `ArchiRelation.types` 均缺省空、原文序、零归一；`ArchiRelation` 的字段面为七项（`types` 末位）、字段不省略；`ArchiRelationDetail` 字段集与字段数**零变化**（`declared` 仍只 `apis`；两份产物均零 `types` 键）；字段序断言**两处各随一份**：`dto_test.rs`（模型投影）与 `bindings/mod_test.rs`（`生成物_关系与详情字段面`，六 → 七字段；同文件另有 `bindings.zod.ts` 侧的 `ArchiRelationSchema` 含 `types` / 详情 schema 零 `types` 断言），后者不改任何清单计数与首尾锚。
3. **AC-3 · 写面**：`RelationSpec.types` 三态逐位可辨（`None` 不动 / `Some(空)` 删键 / 设值）；新建关系键序 `from`/`to`/`desc`/`apis`/`types`；`action = delete` 项带 `types` 即 `Err`（文案含「desc / apis / types」）；`changed` 为 `desc` / `apis` / `types` 的子集；越界 `types` 只由写后重解析自证拒绝。
4. **AC-4 · agent 工具面**：两处参数面（`archi_element.relations[]` 与 `archi_relation`）均含 `types`，两处 JSON schema 的 `maxItems` 取 `WRITE_LIMITS.relation_types`、`maxLength` 取同一单项上限（复用 `relation_api`）；`relations` 的 delete 描述为「desc / apis / types」；`SCAFFOLD_TEMPLATE` 含 `# types` 行首载体与六条纪律（只写名字 / 逐项非空 / 同名不重复 / 显式空数组被拒 / 与 `apis` 撞名被拒 / 生成物面留空 + `archi_drift`）；`# types` 不与 `# api` / `# apis` 行首匹配互顶替。
5. **AC-5 · 画布线形与颜色**：`marks.ts` 的 `edgeVisual(mark)` 只返回 `{ stroke }`（四值颜色分别为 `--chart-2` / `--fail` / `--warn` / `--muted-foreground`，词汇外中性）；`granularityDash(relation)` 在「`apis` 空且 `types` 非空」时返回 `'6 4'`，其余三态返回 `null`；`toEdges` 两处（曲线 / 直线）同时应用两通道；`unfulfilled` 不再出现虚线断言，`exempt` 仍灰实线；中点标记仍只列 `apis`。
6. **AC-6 · 关系面板**：`relation-info.tsx` 呈两组声明清单（声明 API / 声明类型，零取数）；两清单皆空与仅 `types` 两种空态各有独立 testid 与文案；纯 `types` 边不渲染事实四段且 `archi_relation` 零 invoke；`apis` 非空时的八段（含两桶 / 命中点 / 模型）逐字保留；`architecture-dashboard.tsx` 的取数前置仍 `apis.length > 0`（零 diff）。
7. **AC-7 · 力导权重**：`use-relation-graph.ts` 的权重为 `apis.length + types.length * 0.5 + 1`，归一化后接 `forceLink.strength`（最高权重 = 0.9），`distance` 不动；新增确定性测试断言「同规模下纯 `types` 边的强度约为纯 `apis` 边的一半」，且零权重 / 单边不抛错。
8. **AC-8 · 编排文案**：`prompt.rs` 与 `runner.rs` 的登记类清单均为 `entry / path / apis / types / schema / doc`；`runner_test.rs` / `infra/archi/src/lib_test.rs` / `prompt_test.rs` 的全部硬编码字面量同批（两处 `REGISTRY_SEGMENT` 常量逐字同值；`lib_test.rs` 的 `处置提示单源两段锚`＝一个 `FIX_HINT` 常量 + `split('\n')` 单点 + 恰两段，`runner_test.rs` 的 `两句提示单源锚`＝两句在源中各恰一处）；`FIX_HINT` 仍为「一个常量两段可选句」、取段四态逐字保留；`compose.rs` 的 doc 注释随动（零行为，`compose_test.rs` 以源码文本锚断言）。
9. **AC-9 · spec delta 形态**：`specs/` 恰 **4 个**能力目录（`desktop-archi-model` / `desktop-archi-canvas` / `desktop-archi-agent` / `desktop-change-orchestration`）；MODIFIED 块均为基线整段拷贝后改（requirement 标题逐字一致，diff 只含本提案声明的差异，未丢任何未冲突 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；每个能力目录含 `## Module Contract`。
10. **AC-10 · 零改动面（逐条核）**：`scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` / `architecture-dashboard.tsx` / `relation-edge.tsx` / 14 份角色 prompt 全部零 diff（`git diff --name-only` 逐目录核对）；`ArchiDriftKind::ALL` 仍 8、`FixScope::ALL` 仍 9；`bindings/mod_test.rs` **不是**零 diff 文件——其改动仅为 `ArchiRelation` 字段面断言随 AC-2 改七字段（六 → 七、＋`types: string[]` 出线）与新增的 zod 侧同向用例（`ArchiRelationSchema` 含 `types`、详情 schema 零 `types`），而四份清单计数与首尾锚逐字不变；`archi_drift` 的 `structuralErrors` 仍空、模型仍 54 元素 / 142 关系。
11. **AC-11 · 架构契约资产与版本**：两份模块文档按「架构契约资产」表落初稿且不列导出名；`.schema.json` 零写入（`git status` 零命中 `models/**/*.schema.json`）；`.i.*` 零字节变化（零 `archi_generate` 调用）；`package.json` patch +1（`0.7.42` → `0.7.43`）、`src-tauri/Cargo.toml` 逐字不变；`git status --porcelain` ⊆「变更范围」的「实现文件」/「测试文件」/「架构契约资产」三张表 + 本 change 目录（`bindings/mod_test.rs`、模块级 `lib_test.rs` 两份（core / infra 各一，含两处 `lib.rs` 的 `mod lib_test;` 挂载行）、`mount_test.rs`、`compose_test.rs` 均属「测试文件」表；`parse/toml_test.rs` 零 diff 且不在表内，用例落新增 `core/archi/src/lib_test.rs`）。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R1 | **`types` 变成协议正文的第三条通道**（签名 / 类型形状 / `::` 路径混入） | 值面六拒逐条机械拒收（无空白 / 无 `::` / 非空 / 不重复 / 空数组 / 跨清单同名）；spec 写明「位置在关系、内容只有名字、权威仍在代码导出面」；MUST NOT 收窄为 schema `$defs`、MUST NOT 放宽为正文 |
| R2 | **只放宽 drift 闸门造成假阳**（`declared = []` ⇒ `used` 全集报「用了没声明」） | 本期闸门**不改**；风险 R4 写明「闸门 + 求差入参 + `relation.rs` 必须同批」的施工图；验收 AC-10 断言 `drift/**` 零 diff |
| R3 | **线形让位后 `unfulfilled` 与 `exempt` 同灰不可分** | 调色：`unfulfilled` → `var(--fail)`，`exempt` 仍灰；面板徽标仍显示 `mark` 原文；AC-5 逐值断言四色 |
| R4 | **下次接 drift 时只改一处**（闸门 / `relation.rs` / 求差入参三处任漏一处） | explore §8.6 的施工图保留在案；proposal 明写「三处同批」；本 change 的零改动面在 AC-10 钉死，形成基线 |
| R5 | **纯 `types` 边在画布上「看起来没声明」**（无中点标记、无事实面） | 面板八段里的「声明类型」组与「仅声明类型依赖」空态显式呈现；虚线本身是该边有粒度的信号；MUST NOT 把纯 `types` 边从图中删除 |
| R6 | **`ArchiRelation.types` 字段新增破生成物 / 清单守卫** | 无新增 DTO 类型 ⇒ `bindings/mod_test.rs` 的四份清单计数与首尾锚不变；但 `生成物_关系与详情字段面` 的 `ArchiRelation` 字段名向量须随 AC-2 由六字段改七字段（**唯一例外**，已在「变更范围 - 测试文件」登记，实现期 MUST NOT 当误改而漏修）；`bindings:export` 重导后 review diff；验收 AC-2 / AC-10 双钉 |
| R7 | **跨清单同名拒收把合法写法误伤**（同一名字既导出值又导出类型） | 取值域是导出名清单，同一名字在两张清单上出现即「这条边借了什么」不可判——这是**知情拒收**；文案指明「同名只能留在其中一张清单」；不做静默去重 |
| R8 | **scaffold 模板的块取法测试被 `# types` 截断** | `# types` 置于 `# apis` 之后，`apis` 块的「取到文末」断言改为「`types` 块取到文末」或块边界取法；AC-4 要求行首匹配不互顶替 |
| R9 | **三处「登记类」字面量漏改**（`prompt.rs` / `runner.rs` / 测试硬编码） | 三处同批；`runner_test.rs` 的 `REGISTRY_SEGMENT` 常量与全部硬编码字符串逐处更新；AC-8 断言新字面量在全仓恰为约定处数 |
| R10 | **力导权重接线改变既有布局坐标** | 权重只作用于聚焦卡片内部的子元素力导图，入 / 出边列仍走竖直排布；`distance` 不动；归一化保证最高权重才拿 0.9，收敛速度变化有界；新增确定性用例并在验收里记录基线坐标变化 |
| R11 | **纯 `types` 边的「声明没用」错觉** | 本期不取事实面，面板只呈声明清单且明写「本期不取事实面」；MUST NOT 渲染空的两桶 / 命中点；下一轮接 drift 时再给结论 |
| R12 | **存量 spec / doc 漂移被误当成新引入** | 「已知存量 spec 漂移」表点名三处；本变更只修 `Architecture.md` 的两处（部件地图行与 `edge-arrow.tsx` 引用，产物面事实），其余归清洗轮；验收只看本 change 的 delta 面 |
