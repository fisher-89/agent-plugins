# relation 增 `types` 与线形语义重构

workflow_type: requirement

> 需求原话拆成三个可独立裁决的子问题：
> **A 数据面**：`relation` 增 `types`，记录「类型 / 定义依赖」——形态、值面、落点；
> **B 检查面**：「补充对应的检查」——`types` 与扫描事实怎么对账（可行性受 Rust 侧约束）；
> **C 视觉面**：线形只表达 `apis`（实线）/ 纯 `types`（虚线），「两者皆空 / 未实现 / 其他异常」不再占线形通道。

---

## 1. 现状：一条 relation 走过哪些地方

```
.graph/model/*.toml
   [[relation]] from/to/desc/apis
        │  parse/toml.rs  (RawRelation: apis Option<Vec<Spanned<String>>>；值面五拒)
        ▼
model::Relation { from, to, description, apis: Vec<String>, file, line, span }
        │
        ├── dto::to_relation ──► ArchiRelation { from,to,description,mark,reason,apis }
        │        │                        │  mark 后端恒 none（drift-marks 前端覆写）
        │        │                        ▼
        │        │             archi_graph ──► ArchiGraph.relations ──► 画布 toEdges
        │        │
        │        ├── ArchiRelationDetail（archi_relation 命令，relation.rs）
        │        │     declared = apis · used = 事实名并集 · 两桶 = drift::api_buckets
        │        │
        │        └── drift/mod.rs ⑦ᵃ：apis 非空 ⇒ api_buckets(apis, edge_names(edges))
        │                 ├─ used ∖ declared → warnings[]  kind=undeclaredApi        (P2)
        │                 └─ declared ∖ used → errors[]/warnings[] kind=unusedDeclaration (P3)
        │
        └── edit/mod.rs  RelationSpec { to, desc, apis, action } + toml_edit 三态写回
                 （键序 from/to/desc/apis；agent 工具 archi_tool.rs 两处参数面同形）
```

扫描事实（`scan/`）：

```
ImportFact { specifier, line, type_only: bool, names: Vec<String> }
DependencyEdge { from, to, file, line, specifier, type_only, inline_ignore, names }
```

- `type_only` 是**语句级**：`import type { A, B }` ⇒ true；`import { type A, b }` 混合形态 ⇒ **保守 false**（两个名字都在 `names` 里，种类不可分）。
- oxc 0.146 的 `ImportSpecifier.import_kind` / `ExportSpecifier.export_kind` 是**逐名**可得的 ⇒ TS 侧能做 per-name 种类。
- Rust：源码注释与 spec 明写「`use` 声明本身无 type-only 面（Rust 的 `use` 不区分值 / 类型）」⇒ 后端事实只能算**「未知种类」**。
- 现有纪律「type-only 算架构依赖：`import type` 与普通 import 同权；`apis` 的取数同理」（desktop-archi-drift）。

---

## 2. 现状：边样式怎么来的

```
drift report ──driftMarks()──► relation.mark ∈ {none, unfulfilled, crossKind, exempt}
                                        │
                          edgeVisual(mark) (marks.ts)
                                        ▼
                     style = { stroke, strokeDasharray }
                  none          实线  var(--chart-2)
                  unfulfilled   灰虚线 6 4   var(--muted-foreground)
                  crossKind     橙虚线 4 3   var(--warn)
                  exempt        灰实线      var(--muted-foreground)
```

事实补充：
- `ArchiRelation.mark` 后端恒 `none`；`crossKind` **无生产者**（只有测试手塞），`exempt` 也只由 `suppressed[]` 派生。
- 「未实现」在本仓的领域词是 **未兑现**（`unfulfilledDeclaration`，P3 三降级档）——需求里的「未实现」大概率指它。
- 当前本仓模型 **142 条 relation、零 apis、零 types** ⇒ 142/142 走 `none` 实线；换句话说线形通道今天几乎不承载信息。

---

## 3. 数据面：`types` 的三处形态

```toml
[[relation]]
from  = "Desktop.Views.Architecture"
to    = "Desktop.GeneratedBindings"
desc  = "画布取型"
apis  = ["archiGraph", "archiDrift"]      # 运行时可调用符号
types = ["ArchiGraph", "ArchiRelation"]   # 类型 / 定义符号
```

| 层 | 落点 | 形态 |
|---|---|---|
| TOML | `parse/toml.rs` `RawRelation` | `types: Option<Vec<Spanned<String>>>`，`#[serde(default)]`；值面沿用 `validate_apis`（五拒：空串 / 空白 / `::` / 同名重复 / 显式空数组）+ **跨列表同名拒收**（新） |
| AST | `model.rs` `Relation` | `types: Vec<String>`（开放值集，与 `apis` 同列，不进任何 `ALL`） |
| 线面 | `dto.rs` `ArchiRelation` / `ArchiRelationDetail` | `types` 投影拷贝；detail 侧多一组 `declaredTypes` / 两桶（见 §4） |
| 写面 | `edit/mod.rs` `RelationSpec` + `new_relation_table` + 回读自证 | 三态 `Option<Vec<String>>`，键序 `from/to/desc/apis/types` |
| agent | `infra/agent/src/sdk/archi_tool.rs` | 两处参数面（内联边 / 独立 relation 工具）+ 知识文本模板 |
| 前端 | `bindings.ts`（生成）、`relation-info.tsx`、`node-relation-graph.tsx`、`use-relation-graph.ts` | 声明清单段、线样式、力导权重 `apis.length + 1` |

⚠️ 命名易混：接口资产 `ArchiInterfaceAsset.types`（`$defs` 本地定义键）已占用 `types` 一词。模型 spec 有一条纪律可复用：`apis` 的取值域 **MUST NOT** 收窄为 `<叶段>.schema.json` 的 op / `$defs` 名——`types` 也应写同款排除，避免被读成「必须等于接口文件里的 $defs」。
⚠️ `diff.rs::relation_counts` 只按 `(from,to)` 计数，`apis` 变更今天也不进 diff——`types` 同款（要不要补是另一个议题）。

---

## 4. 检查面：三档口径（可行性差异很大）

### 4.1 先看事实面能不能分出「类型名」

```
                 value 名        type-only 名     未知种类名
TS  import {a}        ✓                                
TS  import type {T}                  ✓
TS  import {type T, a}               ✓(T)     ✓(a)
TS  default / ns      —— 不产名（现状即有盲区） ——
Rust use ...::X                                        ✓（全部）
```

⇒ 要做「types 与事实对账」，扫描面至少要多一份 `type_names`（`names` 的子集，Rust 恒空）。这是**唯一的扫描面改动**，可不动 `names` 语义、不动 `type_only`。

### 4.2 三档口径

| 档 | 内容 | 语义变化 | 代价 |
|---|---|---|---|
| **L1 值面** | `types` 五拒 + 跨列表同名拒收（`invalidValue`） | 零 | 最小；但这只是「写得对不对」，不是「用得对不对」 |
| **L2 并集对账**（推荐起点） | `declared = apis ∪ types`；`used ∖ declared` 按事实种类落 `undeclaredType`（type-only 名）/ `undeclaredApi`（其余）；两桶各自：`apis ∖ used → unusedDeclaration`、`types ∖ used → unusedTypeDeclaration` | 保留「type-only 同权」；只新增 kind 语义 | `ArchiDriftKind` 8→10、`ALL`、`drift_severity`、`drift_fix_scope`、`FixScope::RelationApis`（要不要拆 `RelationTypes`）、金样语料 |
| **L3 分namespace 严格** | `used_apis = value ∪ unknown`、`used_types = type ∪ unknown`，两 namespace 各自幂等两桶 | **推翻**「type-only 对 apis 同权」：把类型名写在 `apis` 会同时触发 `unusedDeclaration` + `undeclaredType`（一份错位报两条） | 同 L2 + 语义迁移说明；TS 存量模型若把类型名塞在 `apis` 会新红 |

三档共同的事实：
- Rust 侧全「未知种类」⇒ 声明名在任何一档都能被事实满足，不会因分类不了而假阳；Rust 的 `types` 只是**登记 + 呈现**用途。
- 现状 `api_buckets(declared, used)` 是「唯一求差实现」；`types` 沿用同一函数（调两次）而不是复制一份集合差。
- `archi_relation` 的「两桶」要么并列两组（apis 桶 + types 桶），要么把 `declared / used / usedNotDeclared / declaredNotUsed` 四个字段各扩一组；面板「七段」会变成八~九段。
- 关系面板的取数前置 `selectedRelation.apis.length > 0`（`architecture-dashboard.tsx:91`）必须放宽为「apis 或 types 非空」——否则纯 types 边点开没有事实面。

### 4.3 「补充对应的检查」还有一层可能被忽略的含义

L1 与 L2 之间还有一个**图级不变式**候选：`apis` 与 `types` 同一条 relation 上是否允许同时出现？（允许 ⇒ 「纯 types」才有意义；禁 ⇒ 每个 relation 只能是一种粒度，虚线/实线互斥且齐全。）需求说「纯 types 的关系」暗示**允许混写**。

---

## 5. 视觉面：线形通道重排

需求的硬约束只有一条：**线形 = 粒度**（apis ⇒ 实线；纯 types ⇒ 虚线）。剩下三类状态（两者皆空 / 未实现 / 其他异常）「不再通过线形表达」——去哪个通道有三种落法：

| | 形状（dash） | 颜色（stroke） | 其余状态去处 |
|---|---|---|---|
| **甲（最小改）** | apis 实线 / 纯 types 虚线 / 其余实线 | 沿用四值：none 主色 · unfulfilled 灰 · crossKind 橙 · exempt 灰 | 未实现 / 豁免只剩颜色；**unfulfilled 与 exempt 同灰同实线 ⇒ 不可分**（须再调色） |
| **乙（线只讲粒度）** | 同上 | mark 不再上边：边恒主色（选中仍加粗） | 未实现 / 豁免 / crossKind 只进右栏面板徽标（`relation-info` 的 Badge） |
| **丙（严格独占）** | apis 实线 / 纯 types 虚线 / 两者皆空**不画**（或需开关） | 同上 | 本仓 142 条边会全部消失——除非同时推全量补粒度，基本排除 |

三种落法下「两者皆空」的边都还在（除丙），差别只在颜色/加粗/徽标：

```
方案甲/乙
  ┌─────────────┬──────────┬────────────────────────┐
  │ 声明形态      │ 形状      │ 颜色                    │
  ├─────────────┼──────────┼────────────────────────┤
  │ apis 非空     │ 实线      │ none 主色 / unfulfilled 灰 / crossKind 橙 / exempt 灰 │
  │ 纯 types      │ 虚线 6 4  │ 同上（颜色可再叠加）        │
  │ 两者皆空       │ 实线      │ 同上（甲）· 主色（乙）      │
  └─────────────┴──────────┴────────────────────────┘
```

两个隐藏耦合：
1. `edgeVisual()` 现在把「色 + 形」绑在一个函数里，且被词汇对拍测试锁死四值（`marks.test.ts` 断言 `dasharray` 逐值）。拆通道 = 返回值结构改为 `{ stroke }` + 另一个 `granularityDash(relation)`，画布两处调用（incoming/outgoing/inside 三条路径）。
2. `edge-arrow.tsx` 的箭头填充色随 `stroke`——颜色方案变动自动跟随，无需改。

---

## 6. 影响面清单（按仓内实际文件）

后端（`crates/core/archi/src/`）：`model.rs` · `parse/toml.rs`（+ `toml_test.rs`）· `dto.rs`（+ `dto_test.rs`）· `relation.rs`（+ `relation_test.rs`）· `drift/mod.rs` · `drift/report.rs` · `edit/mod.rs`（+ 测试）· `scan/{mod,ts,rust}.rs`（仅 L2/L3）· `diff.rs`（可选）；`tests/vocabulary_test.rs`、`tests/corpus/drift/*`（尤其 `import-type` / `api-*`）。
壳/工具：`src-tauri/src/bindings/mod_test.rs`（DTO 清单）· `crates/infra/agent/src/sdk/archi_tool.rs`（参数面 + 知识文本）。
前端（`src/views/architecture/`）：`lib/marks.ts` · `lib/drift-marks.ts` · `components/graph/node-relation-graph.tsx` · `components/graph/use-relation-graph.ts` · `components/dashboard/relation-info.tsx` · `components/dashboard/architecture-dashboard.tsx` · `components/dashboard/use-archi-relation.ts`（取数前置）· 各自测试；`types/generated/bindings.ts` 重导。
Spec：`desktop-archi-model`（关系字段面 + 值面）· `desktop-archi-drift`（判据表 + 两桶要求 + 处置层）· `desktop-archi-canvas`（边样式契约 + 标记生产源）· `desktop-archi-api`（`archi_relation` 出参）· `desktop-archi-agent`（工具参数面）· 可能 `desktop-archi-contract-panel`。

---

## 7. 未决问题（需要拍板）

1. **检查口径**：只要 L1 值面，还是 L2 并集对账（新增两个 kind），还是 L3 严格分 namespace？
2. **线形的「其余状态」**：走甲（颜色承载）还是乙（边上只讲粒度、异常全进面板徽标）？两者皆空的边是否弱化？
3. **`types` 与 `apis` 是否允许同时非空**（决定「实线 / 虚线」是否真互斥）。
4. **关系面板**是否要并列两组两桶，还是面板保持 apis 优先、types 只做声明清单呈现。

---

## 8. 复查：检查面两点（用户裁决）

### 8.1 「apis 空」现在是**四道闸门**，都要改成 `apis ∪ types` 非空

| # | 位置 | 现状 | 纯 types 关系会怎样 |
|---|---|---|---|
| 1 | `drift/mod.rs:303` `if relation.apis.is_empty() { continue; }` | ⑦ᵃ 名字级对账整段跳过 | types 声明根本不被检查（第 2 点直接落空） |
| 2 | `architecture-dashboard.tsx:91` `apis.length > 0 ? selectedEdge : null` | 不发起 `archi_relation` | 点开纯 types 边零事实面 |
| 3 | `relation-info.tsx:174` `if (relation.apis.length === 0)` | 空态③「未声明依赖 API（选填）」，**整个事实段（实际使用 / 两桶 / 命中点 / 模型）都不渲染** | 纯 types 边被当成「什么都没声明」 |
| 4 | `relation-edge.tsx:50`（**工作区未提交 WIP**）`if (apis.length === 0) return null;` | 边中点标记点不落 | 纯 types 边没有声明清单入口 |

统一谓词 `has_granularity = !apis.is_empty() || !types.is_empty()`。四处改完后：
- 纯 types 边：对账照跑（口径见 §8.2）、面板进事实段、中点标记列出 types；
- 两者皆空：四处行为与今天逐字相同（零回归）。

⚠️ 改完不要留四份 `apis.length === 0 || types.length === 0`——按本仓单点纪律，宜在 `marks.ts` 旁出一个 `hasGranularity(relation)` 纯函数（或 DTO 派生字段），四处只调它。

### 8.2 「和 apis 一样：设计与实际条目匹配」——namespace 口径才是真岔路

事实面基础（决定能做到多严）：

```
                       值语法 V        type 语法 Y        种类未知 U
TS  import {a}            a
TS  import type {T}                        T
TS  import {type T, a}                     T                 a
TS  default / ns / glob   —— 不产名（现状即有盲区，与 types 无关）——
Rust use ...::X                                               X（全部）
```

- 逐名种类**拿得到**：oxc 0.146 `ImportSpecifier.import_kind` / `ExportSpecifier.export_kind`；今天 `type_only` 是语句级、混合形态保守取 false（不产第二事实）。
- Rust 恒 U：`use` 无值/型二分，spec 已明写。
- **`Y` 是唯一的硬信号**：`import type {T}` 只可能是类型依赖；反向（V 里的名字其实是类型）不可断言 —— 这是所有口径的 sound 边界。

记 `A`=apis 声明、`T`=types 声明，事实三集合 V / Y / U。

| 口径 | apis 侧 used | types 侧 used | 新增 kind | 假阳风险 | 存量迁移 |
|---|---|---|---|---|---|
| **O1 并集（存在性）** | V∪Y∪U | V∪Y∪U | `unusedTypeDeclaration` | 零 | 零新红 |
| **O3 折中（推荐）** | V∪Y∪U（现状不变） | V∪Y∪U + 名字命中 Y 时在 message 里加一句「这是 type-only 事实，宜记 types」 | `unusedTypeDeclaration` | 零 | 零新红 |
| **O5 分 namespace（严格）** | V∪U | Y∪U | `unusedTypeDeclaration` + `typeDeclaredAsApi` | TS 侧多（`import {T}` 未加 type 写进 types ⇒ 「声明没用」；类型名写在 apis ⇒ 「错位」） | **推翻**「type-only 对 apis 同权」⇒ 外部工作区升级即新红 |

- O1/O3 的「用了没声明」保持单一 kind（`undeclaredApi`，message 改「既不在 `apis` 也不在 `types`」），符合「同一个值不承载两种缺口」；O5 必然多一个错位 kind。
- 「声明没用」必然要**按清单分开**成两条：`A ∖ used` → `unusedDeclaration`、`T ∖ used` → `unusedTypeDeclaration`——否则一条 message 写不出是哪张清单陈旧。
- 三档都要保留 P3 的三条降级（无代码 / `scan.unresolved` / 零跨元素 import 事实）与 `ignore` 元素对豁免，机制逐字复用（`drift_severity` 里把新 kind 归 `Principle::DeclaredUnbuilt`）。
- 本仓现状：142 条 relation、零 `apis`、零 `types` ⇒ 三档在本仓都是零影响，差异只在外部工作区与未来写法。

### 8.3 与线形语义的耦合

- 无论哪档口径，「apis 与 types 同一条边非空」都合法 ⇒ **线形优先级必须显式定义**（建议 `apis 非空 ⇒ 实线` 优先，纯 types 才虚线）。
- 力导权重 `apis.length + 1`（`use-relation-graph.ts`）应改成 `apis.length + types.length + 1`，否则纯 types 边的斥力/连线强度比同规模 apis 边弱一档。
- 虚线从此**只表示粒度**，`unfulfilled` 的「灰虚线」必须让位（改由颜色 + 中点标记 + 右栏徽标承载），`exempt` 的「灰实线」同理 —— `marks.ts` 的四值契约与 `desktop-archi-canvas` 的样式段是**必改项**，不是可选项。

### 8.4 新增落点（相对 §6 的增量）

- `crates/core/archi/src/drift/report.rs`：`ArchiDriftKind` 8 → 9（O1/O3）或 10（O5）、`ALL` 常量、`drift_severity`、`drift_fix_scope`（`FixScope::RelationApis` 是否需要并列 `RelationTypes`，`ALL` 9 → 10）。
- `crates/core/archi/tests/corpus/drift/`：新增 `types-*` 用例（对应既有 `api-absent` / `api-declared-exact` / `api-used-not-declared` / `api-declared-not-used` 四形），金样只经 `DESKTOP_GOLDEN_REWRITE=1` 重写。
- `crates/infra/agent/src/sdk/mount.rs`：`WRITE_LIMITS.relation_types` + 两处 JSON schema 的 `types` 参数（内联出边 + 独立 relation 工具）；`relations` 描述里的「不得带 desc / apis」要扩成「不得带 desc / apis / types」。
- `crates/infra/agent/src/sdk/archi_tool.rs` 知识文本模板：`# apis` 旁增 `# types`，并写清「值依赖 / 类型依赖」的取舍纪律（含「`import type` 是类型的硬信号」）。
- `crates/core/orchestration/src/prompt.rs:128`「登记类（entry / path / apis / schema / doc）」与 `crates/infra/agent/src/compose.rs:229` 的同类措辞：`apis` → `apis / types`。

### 8.5 裁决：本期**不做 drift 对账**

用户裁决「先不做 drift」⇒ 本期范围收缩为：字段 + 值面检查 + 写面 + 线形表达 + bindings；§8.2 的 namespace 口径整体延后（`ArchiDriftKind` 仍 8 值、`FixScope` 仍 9 值、语料零新增）。连带后果：

- 「和 apis 一样检查设计与实际条目是否匹配」本期**不落地**，`scan/{mod,ts,rust}.rs` 零改动（不需要 per-name 种类）。
- 但 §8.1 的第 ① 道闸门（`drift/mod.rs:303`）**仍要改**：不改则纯 types 关系在 ⑦ᵃ 里被整段跳过——它不影响是否新增 kind，只影响「未来接上对账时不漏边」。其余三道闸门（②③④）本期就要改，否则纯 types 边在画布上完全不可见。

### 8.6 裁决补充：第 ① 道闸门**带上**（含其必然后果）

> **2026-12 追加裁决：本小节已作废。** 用户指出「扫描 type 依赖实现成本高，所有与 `used` 相关的项目先不做」——而 ⑦ᵃ 整段（闸门 + 求差 + 两桶）本质就是 declared vs `used` 的对账，故闸门**不改**，§8.6 的分析保留为「下次接 drift 时的施工图」，见 §10 的最新范围。

「带上」不是一行改动——闸门与求差入参是同一条因果链：

```
today
  if apis.is_empty() { continue; }        ← 闸门
  api_buckets(&relation.apis, &used)      ← 入参只有 apis

只改闸门（错误示范）
  if apis.is_empty() && types.is_empty() { continue; }
  api_buckets(&relation.apis, &used)      ← declared = []
      ⇒ used ∖ declared = used（全集）
      ⇒ 每条「纯 types 且代码有 import」的边都吐一条 undeclaredApi「用了没声明」
      ⇒ 假阳，且比不改更糟

正确形态（闸门 + 入参同时动）
  if apis.is_empty() && types.is_empty() { continue; }
  let declared = apis ∪ types
  api_buckets(&declared, &used)
```

必带四处（缺一即不自洽）：

| # | 位置 | 改法 |
|---|---|---|
| 1 | `drift/mod.rs:303` | 闸门 → `apis.is_empty() && types.is_empty()` |
| 2 | `drift/mod.rs:309` | 求差入参 → `apis ∪ types`（`used ∖ declared` 那条 `undeclaredApi` 的文案同时改「apis / types 之外的名字」） |
| 3 | `relation.rs:72` `api_buckets(&relation.apis, &used)` | 同一 union——否则违反既有 spec「两消费面同源」（同一元素对两桶逐名相同的场景会立刻破） |
| 4 | `relation.rs:83` `declared: relation.apis.clone()` | 随 3 一起改成 union（前端**零消费** `detail.declared`，只读 `usedNotDeclared` / `declaredNotUsed` ⇒ 改它零 UI 影响） |

「声明没用」的归属还有一档真实岔路（`declared ∖ used` 该报哪张清单）：

| | 形态 | Kind 数 | 代价 |
|---|---|---|---|
| **N1 一条合并** | 一条 `unusedDeclaration`，message 写「apis 中 X；types 中 Y」 | 8（不变） | 拼接文案；一条写不出「哪张清单陈旧」的机器可读形态（只有人读文案） |
| **N1b 同 kind 两条** | 按来源清单分两条 `unusedDeclaration`（`api_buckets` 各调一次，仍单点求差） | 8（不变） | 同一元素对可能出现两条同 kind 条目（spec 现有「MUST NOT 合并」只约不同 kind，未禁此形，但语料 / 断言要新增一例） |
| **N2 新 kind** | `unusedTypeDeclaration` | 9 | 即真正的 drift 增量（已裁决不做） |

折旧与守卫面核对：
- 语料 `语料金样零新词面`（`drift/mod_test.rs:4255`）基线 16 份 + 新增 4 份**零改动**——现无任何 fixture 写 `types`，冷启动零噪声仍成立。
- spec 需改措辞三处：`desktop-archi-drift`「零噪声边界」（「关系省略 `apis` ⇒ 两桶皆空」→「`apis` 与 `types` 皆省略」）、「未填 apis 零噪声」scenario 标题与断言、`ArchiRelationDetail.declared` 的 doc（「模型 `apis`」→「模型 `apis ∪ types`」）。
- `ArchiDriftKind::ALL` 仍 8 值、`FixScope::ALL` 仍 9 值、`drift_severity` / `drift_fix_scope` 两张 `match` **零改动**（没有新 kind 就无需穷尽分支）。
- 新增 DTO 字段不改变线面类型条数 ⇒ `src-tauri/src/bindings/mod_test.rs` 的 DTO 清单计数不动，只有 `ArchiRelation` / `ArchiRelationDetail` 字段面随生成物刷新。
- 风险登记：纯 types 关系里一个写错 / 看不见的类型名会走 **P3 `errors[]`**（元素有代码时），与 `apis` 现状同权——这是「和 apis 一样」的必然结果，不是新增风险；但它是本期唯一会影响 `status` / 门禁的新增路径，验收时须显式确认。

---


## 9. 「值面五拒」是什么

指 `parse/toml.rs::validate_apis`——`apis` 在**解析期**的五条形态判据，命中一律 `DiagnosticKind::InvalidValue` + 位置，且模型**整体停摆**（`graph_view` 清空 `elements` / `relations`）。它不是值域检查（值域是开放的任意代码标识符），而是**形态检查 + 可辨性检查**：

| # | 拒收形态 | 机械判据 | 为什么拒 |
|---|---|---|---|
| 1 | 空串 | `name.is_empty()` | 空项没有名字，等于占位噪声 |
| 2 | 含空白 | `chars().any(char::is_whitespace)` | 空白 = 签名 / 参数 / 类型形状混入（`config_path() -> PathBuf`）的机械信号 |
| 3 | 含 `::` | `name.contains("::")` | 限定路径（`scan::ImportFact`）不是名字；取值域是 `to` 元素的导出名，不是路径 |
| 4 | 同名重复 | `BTreeSet::insert` 失败 | 不做静默去重——「写重了」与「写对了」必须可辨 |
| 5 | 显式空数组 | `apis.is_empty()` | `apis = []` 与省略同义 ⇒ 「声明了零项」与「没声明」必须可辨；位置取 relation `from` 键的 span（唯一没有逐项 span 的一拒） |

两条使其实的机制：
- `RawRelation.apis: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）——`Option` 让「省略」与「写了 []」可分（若写成 `#[serde(default)] Vec<_>` 第 5 条就无法表达）；`Spanned` 让 1–4 拒能报到**列**。
- 写面**不写第二份判据**：`edit` 的 `verify_relation_upsert` 靠「写后再解析」自证（`edit/mod_test.rs::apis越界值只由自证拒绝`），agent 侧 `optional_text_list` + `WRITE_LIMITS` 只管条数 / 长度，不管形态。⇒ 加 `types` 时 parser 是**唯一**形态判据点。

对 `types` 的直接推论：
- 1–5 逐条照搬（`types` 同形 `Option<Vec<Spanned<String>>>`），文案把 `apis` 换成 `types`；
- 但仍需**第 6 拒**：同一条 relation 内 `types` 与 `apis` 同名（跨列表重复）——`apis` 自己不需要它，`types` 需要；它也是文件局部判据，写面自证链天然覆盖（同一 relation 必在同一文件，跨文件重复已由 `RelationDuplicated` fail-closed）；
- 3 拒（`::`）对 Rust 类型名同样保留：只写裸名（`HashMap` 而不是 `std::collections::HashMap`），否则取值域立刻退化成路径空间。



---

## 10. 最终范围（declaration-only 轮）

裁决链：先「不做 drift」→ 再「闸门带上」→ 再「凡与 `used` 相关的都先不做」。第三句把第二句收回了：⑦ᵃ 整段（`drift/mod.rs:303` 闸门 + `api_buckets` 求差 + 两桶装配）本质就是 declared vs `used` 的对账，闸门一旦放宽就必须同时把 declared 换成 union 才能不吐假阳——**这两件事是一体的**，所以闸门与 drift 一起留在原地。

```
                    declaration 侧（本期全做）
                    写 / 读 / 呈现，全部零读盘、零扫描
  ┌──────────────────────────────────────────────────────────┐
  │ toml ▸ parse 值面六拒 ▸ model.Relation ▸ dto.ArchiRelation │
  │      ▸ edit 三态写面 ▸ agent 参数面 ▸ bindings              │
  │      ▸ 画布线形（实线 / 虚线）▸ 面板声明清单段                │
  └──────────────────────────────────────────────────────────┘

                    facts 侧（本期零改动）
  ┌──────────────────────────────────────────────────────────┐
  │ scan/{mod,ts,rust}.rs     零（无 per-name 种类、无 type_names）│
  │ drift/mod.rs ⑦ᵃ           零（闸门仍 apis.is_empty()）       │
  │ drift/report.rs           零（Kind 8 值 / FixScope 9 值）    │
  │ relation.rs              零（api_buckets 入参仍只 apis）     │
  │ tests/corpus/drift/*      零（金样 20 份逐字节不变）          │
  └──────────────────────────────────────────────────────────┘
```

### 10.1 本期改动面

| 层 | 文件 | 改动 |
|---|---|---|
| 解析 | `parse/toml.rs`（+`toml_test.rs`） | `RawRelation.types: Option<Vec<Spanned<String>>>`；`validate_apis` 泛化为按清单名出文案（两清单共用，避免第二份形态判据）；**第 6 拒**跨列表同名；`ELEMENT_FIELD_NAMES` 不变（那是元素字段面） |
| AST | `model.rs` | `Relation.types: Vec<String>`（开放值集，注释写明「与 `apis` 同纪律、不进任何 `ALL`」） |
| 线面 | `dto.rs`（+`dto_test.rs`） | `ArchiRelation.types`（字段不省略、原文序、零归一）；`ArchiRelationDetail` **零新增字段**（本期不取 types 的事实面） |
| 写面 | `edit/mod.rs`（+测试） | `RelationSpec.types` 三态；`new_relation_table` 键序 `from/to/desc/apis/types`；`verify_relation_upsert` 回读比对；`action = delete` 与字段互斥扩到三字段 |
| agent | `infra/agent/src/sdk/archi_tool.rs`、`mount.rs` | 两处参数面 + `WRITE_LIMITS.relation_types` + 两处 JSON schema + 知识文本模板；`relations` 描述「不得带 desc / apis」→「desc / apis / types」 |
| 编排文案 | `core/orchestration/src/prompt.rs:128`、`infra/agent/src/compose.rs:229` | 「登记类（entry / path / apis / schema / doc）」→ 补 `types` |
| 画布 | `lib/marks.ts`、`lib/drift-marks.ts`、`graph/node-relation-graph.tsx`、`graph/relation-edge.tsx`、`graph/use-relation-graph.ts` | 线形改由**声明形态**决定（`apis` 非空 ⇒ 实线；纯 `types` ⇒ 虚线）；状态四值退出线形通道（颜色 / 中点标记 / 右栏徽标承载）；`drift-marks` 的 `unfulfilled` 不再影响 dash |
| 面板 | `dashboard/relation-info.tsx`、`dashboard/architecture-dashboard.tsx` | 声明清单段拆两组（APIs / types）；空态③ 区分「未声明粒度」与「仅声明类型依赖（本期不取事实面）」；取数前置仍 `apis.length > 0` |
| 生成物 | `types/generated/bindings.ts` + `.zod.ts` | `bindings:export` 重导，review diff |
| 版本 | `packages/desktop/package.json` | +1 patch（AGENT.md 纪律） |

### 10.2 零改动清单（验收时逐条核）

`scan/mod.rs` · `scan/ts.rs` · `scan/rust.rs` · `drift/mod.rs` · `drift/report.rs` · `drift/config.rs` · `relation.rs` · `tests/corpus/drift/**` · `tests/vocabulary_test.rs`（`ArchiDriftKind::ALL` 仍 8） · `core/archi/src/api/**`。

### 10.3 两个遗留选择（**已裁决**）

| 项 | 裁决 | 后果 |
|---|---|---|
| 中点标记列不列 types | **不列**（按推荐） | `relation-edge.tsx` 的 `EdgeLabel` 仍只在 `apis` 非空时落点、悬停只列 apis；纯 types 边的声明清单只在右栏面板呈现（面板读图里的 `relation.types`，零 invoke） |
| 力导权重吃不吃 types | **吃，但只给一半权重** | `TYPES_WEIGHT = 0.5` 作具名常量，比例待实际渲染效果再调 → **但见 §10.3.1：现在的 `weight` 是死字段，必须同时接线才有意义** |

#### 10.3.1 关键发现：`weight` 今天是死字段，必须接线

`use-relation-graph.ts:149` 造了 `weight: apis.length + 1`，但**全仓零读取**（`grep weight src/views/architecture/` 只有这一行），且 d3-force v3.0.1 的 `forceLink` **不读 `link.weight`**——它只读 `strength(link, i, links)` 与 `distance(link, i, links)` 两个 accessor：

```js
// node_modules/d3-force/dist/d3-force.js  v3.0.1
function initializeStrength() { strengths[i] = +strength(links[i], i, links); }
function initializeDistance() { distances[i] = +distance(links[i], i, links); }
```

而现场是 `.distance(CHILD_NODE_GAP * 2)`（常量）与 `.strength(0.9)`（常量）⇒ **当前 weight 对布局零影响**。所以「给 types 一半权重」不是改一个表达式，而是新增接线：

```
现状（权重无效）
  weight = apis + 1              ← 算了不用
  .strength(0.9)                 ← 常量
  .distance(GAP * 2)             ← 常量

接线（推荐：strength accessor + 归一化）
  const TYPES_WEIGHT = 0.5;                       // 比例可调单点
  const weightOf = (r) => r.apis.length + r.types.length * TYPES_WEIGHT + 1;
  const maxWeight = Math.max(1, ...links.map(w => w.weight));
  .strength((link) => 0.9 * (link.weight / maxWeight))   // 归一化：权重最高者才拿到 0.9
  .distance(GAP * 2)                                     // 不动，保持间距期望
```

- **必须归一化**：不归一化时 `apis=1` 与 `apis=5` 的强度是 1.8 vs 5.4（3 倍），长边会把整块布局拽散；`weight / maxWeight` 把值域压回 `(0, 0.9]`。
- **选 `strength` 而非 `distance`**：`distance` 会同时改变节点间距期望与 `collide` 的相对关系，视觉上是二次效应；`strength` 只改收敛速度与拉力，波动更可预测。若要「依赖越重靠得越近」的直白效果，另一支是把 `distance` 写成 `GAP*2 / (0.5 + 0.5 * w/maxW)`，二选一即可，别同时上。
- **作用域仅 inside 区**：入 / 出边列走 `drawZoneByVerticalLine`（竖直排布），权重只影响聚焦元素内部子元素那张力导图。
- 零测试覆盖（`weight` 无任何断言）⇒ 接线属于新增行为，至少补一条「权重差异导致坐标差异」的确定性用例，否则未来调比例无法回归。
- 一处一致性提醒：`drift-marks.ts` 在本期仍会覆写 `mark`，但虚线已改由声明形态决定 ⇒ `edgeVisual` 不能再读 `mark` 出 dash，两者解耦（见 §10.1 画布行）。

### 10.4 下次接 drift 时的施工图

§8.6 全表照用（闸门 → union 入参 → `relation.rs` 同步 → 文案），叠加 §8.2 选口径（O1/O3/O5），再决定 N1/N1b/N2。唯一提醒：那份 union 一定要**同时**落在 `drift` 与 `relation.rs` 两处，否则「两消费面同源」的 spec 场景会立刻红。
