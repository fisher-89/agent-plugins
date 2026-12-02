# desktop-archi-drift Specification（delta: archi-assets-phase-responsibility）

## Purpose

漂移判据的**定级轴**从「引入方元素的 `gate` 档」换成与契约判据同一套「**判据语义类别 × 元素是否有代码**」，因此本能力三处换面：① 判据家族与定级表（五类 + 两名字级对偶全部按四原则归位，`gate` 退出定级）；② 模式轴（`full` / `incremental` 两模式退役，只剩全仓一次幂等检查）；③ 报告结构（`version 4`、`observations` 字段移除、`ArchiDriftKind` 五 → 七值）。

- **不变面**：归属判据（最长前缀 + 不确定不任选）、生成物三候选并集、排除约定（默认 13 条 + 架构域配置追加）、豁免两层（声明即豁免 / `ignore` + 行内，reason 必填）、`occurrences` 聚合、`suppressed` 留痕、判定单源、`assets_hash` 与 `modelHash` 分工、运行期预算——全部逐字保留。
- **一条前置机制（本 delta 显式登记）**：`gate = off` 不再把文件排除出归属面（`matched[]` 非空、② 对所有元素可见）。**依据是实测**：本仓 54 元素全 `off` ⇒ `scan.matched = 0` / `unmatchedFiles = 431`；不放开则 ② 永远零读数，「有实现无声明」的判据面形同不存在。
- **一条判据成立性的护栏（本 delta 新增）**：① 的判据是「模型声明了、代码里没有」，它只对**由 import 证据派生**的边成立；**由 Cargo 清单派生**的边（本仓后端 50 条）在扫描面上零跨元素 import 事实 ⇒ 「没有这条 import」与「这类依赖取不到」不可分辨。故 ①/①ᵃ SHALL 要求「引入方元素至少有 1 条跨元素 import 事实」，否则降 `warn`「依赖事实取不到」。缺这条护栏，本仓首跑会有 51 条结构性假 `error`（实测读数：51 = 全部后端关系 50 + 1 条前端生成物引用），把 initialize 的 `Terminal` 绿门直接打红。
- **一处显式接受的过渡态**：`model.byGate` 与漂移条目的 `gate` 字段**保留**为事实投影（模型字段仍在），但其值 MUST NOT 影响任何档位；退役随 `archi-model-field-shrink`。

## MODIFIED Requirements

### Requirement: 三类漂移与定级只看引入方

检查 SHALL 判定下列判据族，并 SHALL 把「模型自身不自洽的结构错」作为独立门禁判据（结构错 9 类归 P1，恒 `error`，定义见 `desktop-archi-model`）。**档位 SHALL 由「判据语义类别（四原则）× 元素事实」派生**，MUST NOT 读元素的 `gate`：

| # | 漂移 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ① | 声明未兑现（`unfulfilledDeclaration`） | 模型声明 `A -> B`，代码中无任何 `A -> B` 的 import | **P3**：`A` 有代码 ∧ `A` 有 ≥1 条跨元素 import 事实 → `errors[]`；`A` 无代码 → `warnings[]`（「未激活」）；`A` 的引用方文件命中 `scan.unresolved` → `warnings[]`（「不可判」）；**`A` 零跨元素 import 事实 → `warnings[]`（「依赖事实取不到」）** |
| ② | 未声明依赖（`undeclaredDependency`） | 代码存在跨元素 import，模型未声明该关系 | **P2**：恒 `warnings[]`（MUST NOT 进 `errors[]`） |
| ④ | path 失效（`pathNotFound`） | 元素 `path` 指向不存在的目录 / 文件 | **P4**：恒 `warnings[]` + `model.warnings[]` |
| ⑤ | 归属不确定（`ambiguousOwner`） | 同一最长长度命中多个元素 | **P2**：恒 `warnings[]` |
| ⑥ | 声明不完整（`noPath`） | `package` / `module` 空 `path` | 恒 `model.warnings[]` + `warnings[]` |

① 与 ② 各有一个**名字级对偶**（粒度更细、前置条件是关系已声明且写了 `apis`）：

| # | 名字级对偶 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ②ᵃ | 用了没声明（`undeclaredApi`） | 关系写了 `apis`，而代码对该元素对用了 `apis` 之外的名字 | **P2**：恒 `warnings[]` |
| ①ᵃ | 声明没用（`unusedDeclaration`） | 关系写的名字在扫描事实里没出现 | **P3**：同 ①（有代码 → `errors[]`；无代码 / 不可判 → `warnings[]`） |

- **①/①ᵃ 升格（本变更唯一的档位收紧）**：「声明了必须兑现」——它们不再是观察项。**假阳防线四条**：① 元素无代码 ⇒ `warn`「未激活」（契约先行的新模块不背这个债）；② 引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」（取数面是 under-approx，「代码里没有」是缺席证据而非反证：宏 / 动态 import / glob / 内联限定路径 / 泛型 bound / 间接装配）；③ **引入方元素零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」**（该元素的依赖事实在这条判据上取不到，如由 Cargo 清单派生边的后端元素——判据 MUST NOT 把「取不到」读成「没有」）；④ `apis` 省略 ⇒ ①ᵃ / ②ᵃ 两桶皆空（既有口径逐字保留）。
- **第三条降级必须是机械判据**：判「引入方零跨元素 import 事实」SHALL 只读本次扫描的 import 事实集（`from` 元素名下事实数为 0），MUST NOT 按语言 / 目录 / 元素 `kind` / 模型来源做启发式——那会成为第二份「这条边算不算数」的规则。
- **②/②ᵃ 永不进 `errors`（本变更唯一的档位放宽）**：「有实现无声明」是**读数**而非欠债——它天然在冷启动期爆炸（代码全在、模型为空），把它设成 `error` 会让每个 brownfield 工作区首日无法推进。故 `gate` 退出定级后它们恒 `warn`。
- **元素事实的判据 SHALL 与契约判据同源**：`element_has_code` = 元素 `path` 下存在至少一个源文件（单点函数，`desktop-archi-api-check`「判据级档位」定义）；本能力 MUST NOT 另写一份（不读 `entry`、不编译、不按 `matched[]` 是否非空推断——`matched` 是归属结果，不是代码存在性的权威）。
- **「判不了」的降级信号 SHALL 单点取自 `scan.unresolved[]`**：①/①ᵃ 的降级判据 = 该判据的引用方文件在 `unresolved` 里出现过；`message` SHALL 点名命中的 file / message。该规则 MUST NOT 被用于 ②/②ᵃ（它们本身已是 `warn`）。
- **前置机制：归属面覆盖全部 `path` 非空元素**（本变更新增，取代基线「只被 `gate = off` 元素覆盖的文件 SHALL 计入 `scan.unmatchedFiles[]`」那一 clause）：命中唯一最长前缀即归属该元素，与元素档位无关；`scan.matched[]` 因此非空、`unmatchedFiles[]` 只剩真正无元素认领的文件。理由是判据成立性——`gate = off` 的排除语义会让 ①/② 在「全 `off` 的仓」上退化为「零证据 ⇒ 全 ① 未兑现」。
- **`gate` 字段退出定级（本变更）**：报告条目里的 `gate` 与 `model.byGate` 保留为**事实投影**（呈现模型里写了什么），MUST NOT 参与任何档位判定；`gate` 的退役随 `archi-model-field-shrink`。
- **层级逆向并入 ②**：kind 层级是**包含**层级不是约束层级，「允许的依赖方向」无权威来源；「声明了就合法」是唯一自洽规则。`A -> anc(A)` 一类图结构自相矛盾由结构校验判（`desktop-archi-model`），MUST NOT 在此另立方向规则。
- **type-only 算架构依赖**：`import type` 与普通 import 同权（只记 `typeOnly: true`）；`apis` 的取数同理（`type` 前缀剥除）。
- **目标未建模**：跨元素 import 的 `to` 元素名不在模型内时 SHALL 记 `warnings[]`（P2，归因不明），MUST NOT 记 `errors[]`。
- **结构错**：模型 `structuralErrors` 非空时检查结论 SHALL 为不通过（见「报告结构与 status 五值」的 `passed` 定义），三类策略分工不变——读取照常（返回结构化错误、绝不 panic）、渲染停摆（画布）、门禁判 fail。

#### Scenario: ① 的一档三降

- **WHEN** 同一份模型里四条声明各自零 import：① `from` 元素有代码且有其他跨元素 import 事实、② `from` 元素 `path` 空、③ `from` 元素的引用方文件命中 `scan.unresolved`、④ `from` 元素有代码但全仓零跨元素 import 事实（Cargo 派生边形态）
- **THEN** 第一条进 `errors[]`（`status = errors`、`passed = false`）；后三条进 `warnings[]`（`message` 分别点名「未激活」/ `unresolved` 的 file / 「依赖事实取不到」）；四条 `kind` 均为 `unfulfilledDeclaration`

#### Scenario: ② 恒 warn 不进 errors

- **WHEN** 同一 `A 引入 B` 的未声明依赖在 `A` 的 `path` 有源文件（即元素有代码）时检查
- **THEN** 产出 1 条 `warnings[]`（`kind = undeclaredDependency`）——元素有代码不影响它的档位（P2 恒 `warn`），`passed` 不因它变假

#### Scenario: 归属面覆盖全部元素（本变更的前提）

- **WHEN** 模型含两个元素：`A`（`path` 覆盖 `src/a/`，`gate` 省略即 `off`）与 `B`（`path` 覆盖 `src/b/`），`src/a/x.ts` import 了 `src/b/y.ts` 且模型无 `A -> B`
- **THEN** `scan.matched[]` 含 `A` 与 `B` 两项（`A` 不再因 `gate = off` 落 `unmatchedFiles[]`）；恰好产出 1 条 `undeclaredDependency`；把该关系补进模型后该条消失、① 读数零

#### Scenario: 按元素对聚合不按行铺开

- **WHEN** 同一 `(App.Billing, App.Auth)` 元素对在 3 个文件各命中 1 处
- **THEN** `warnings[]` 恰 1 条（`kind = undeclaredDependency`），其 `occurrences[]` 含 3 项（各带 `file` / `line` / `specifier` / `typeOnly`），MUST NOT 铺开成 3 条

#### Scenario: 名字级对偶的两档

- **WHEN** 模型某关系写 `apis = ["A"]`：一次代码对该元素对只用了 `A`（①ᵃ 不成立）、一次代码用了 `A` 与 `B`（②ᵃ 成立）、一次代码对该元素对零 import 且 `from` 元素有代码（① 与 ①ᵃ 并存）
- **THEN** 第一次零读数；第二次 1 条 `warnings[]`（`kind = undeclaredApi`，`message` 点名 `B`）；第三次 `errors[]` 内 2 条（`unfulfilledDeclaration` + `unusedDeclaration`，各有 `message`，MUST NOT 合并）

#### Scenario: 关系缺失时不出 undeclaredApi

- **WHEN** 代码存在 `A → B` 的 import 而模型完全无该关系（因此也无 `apis`）
- **THEN** 只产元素对级结论（一条 `undeclaredDependency`），MUST NOT 产出 `undeclaredApi`

#### Scenario: path 失效与档位无关

- **WHEN** 两个元素的 `path` 各指向不存在的目录（一为 `package`、一为 `module`）
- **THEN** 两者都记 `pathNotFound` 且都落 `warnings[]`（P4 恒 `warn`）+ `model.warnings[]`；`errors[]` 不因它们产生

#### Scenario: 结构错即不通过

- **WHEN** 模型含一条 `dependsOnAncestor` 结构错，代码侧零违例
- **THEN** 报告 `model.structuralErrors[]` 记录该错，检查结论为不通过（`passed = false`），且检查过程零 panic

### Requirement: 全量与增量两模式与观察根

检查 SHALL 只有**一种模式：全仓**（工作区级、幂等）。基线「`full` / `incremental` 两模式」与 `ArchiCheckMode` 一并退役；理由是判据的成立性已由**元素事实**绑定（`desktop-archi-api-check`「判据级档位」），检查点与相位名解绑后「跑哪些文件」不再需要第二个轴——增量口径的收益（省扫描）远小于它带来的两个失败面（变更集取数失败即步失败、模式间级别一致性需人工守）。

```text
全仓模式（唯一）
  基准 = 无（当前工作区就是全部）
  扫描 = 整个观察根的源文件（遍历 + 排除约定）
  产出 = ①②④⑤⑥ + ①ᵃ②ᵃ 全部
  落盘 = 由消费面决定：命令面（archi_drift）不落盘（一次可重算的观测）；
         门禁面（四处挂载）落盘 reports/archi/<timestamp>.json（审计面）
```

- **零模式入参**：判定纯函数 MUST NOT 收模式；报告 MUST NOT 有 `mode` / `base` / `changedFiles` 三键（字段面见「报告结构与 status 五值」）。
- **零变更集取数**：检查步 MUST NOT 触碰 vcs 缝（零 `change_edit_set`、零 git 调用）——「变更集取数失败即步失败」这一失败面随之消失。
- **落盘者恒为调用方**：判定域本身（`crates/core/archi`）**零写盘**——报告是否落盘不是判定语义，而是消费面的审计需要；落盘实现单点驻 `crates/infra/archi`。
- **观察根显式**：命令签名 SHALL 带 `root`，由调用方给定（workspace 级 = 主仓根、change 级 = `detail.worktree`，归档 change 回落主仓根）；MUST NOT 引入「当前选中 change」一类隐式上下文。
- **模型与源码同根**：模型 SHALL 从同一 `root` 派生读盘（架构域路径经 `foundation::layout`），MUST NOT 出现「模型读主仓、源码读 worktree」的混根。
- **幂等**：同一 root 连跑两次，报告除 `timestamp` 外逐字段相同（这是「检查退化为位置无关快照」的可验证形式）。
- **成本锚**：全量扫描 release 构建 p95 ≤ 3 s（本仓 432 可扫文件）；门禁步在四处挂载上各跑一次，反馈边预算与执行体分派见 `desktop-archi-gate`。
- **零改代码面**：检查 MUST NOT 写源码或模型（判定域零写盘；唯一写动作是消费面对报告的落盘）。

#### Scenario: 零模式与零 vcs

- **WHEN** 在某 change 的 worktree 上跑任一门禁步的架构检查
- **THEN** `change_edit_set` 零调用、`git` 零调用；报告无 `mode` / `base` / `changedFiles` 三键；`scan.scannedFiles` 等于观察根内通过排除约定的源文件数

#### Scenario: 幂等两跑

- **WHEN** 同一 root 连续跑两次全仓检查（间隔内零文件变化）
- **THEN** 两份报告除 `timestamp` 外逐字段相同（含 `errors` / `warnings` / `suppressed` / `apiFindings` / `scan` / `status`）

#### Scenario: 命令面与门禁面同源

- **WHEN** 以同一 root 分别触发一次命令面检查（`archi_drift(root)`）与一次门禁步检查
- **THEN** 两次判定结果逐字段相同（除 `timestamp` / `change`）；命令面零写盘，门禁面在 `reports/archi/` 落一份报告

#### Scenario: 无模型与无文件仍可分

- **WHEN** 观察根下无架构模型；另一根有模型但源文件全被排除约定排除
- **THEN** 前者 `status = skipped`、后者 `status = noChanges`；两者都 MUST NOT 被呈现为「检查通过」（口径见下条）

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 4,                        // 3 → 4：observations 字段移除
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-assets-phase-responsibility",  // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "byGate": { "strict": 0, "warn": 0, "off": 54 },   // 事实投影，零定级语义
    "structuralErrors": [ … ],        // 读存量模型遇错也照录
    "warnings": [ … ]                 // pathNotFound / noPath / ambiguousOwner
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "gate": "off", "occurrences": [ … ] } ],   // P1 与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath
  "suppressed": [ { "from": …, "to": …, "via": "config|inline", "reason": …, "file": …, "line": … } ],
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`observations` 字段移除（本变更唯一的字段净删除）**：① / ①ᵃ 迁入 P3 后该桶空置；`ArchiObservationKind`（两值）并入 `ArchiDriftKind`。基线「`observations` 与 `warnings` 分界」「观察项的两种成因不对称（唯一豁免点）」两段随之作废——「设计态陈述」不再有独立桶：**能兑现而没兑现的进 `errors`（有代码）或 `warnings`（无代码 / 不可判），有实现没声明的进 `warnings`**。
- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」——UI 与门禁日志 SHALL 显式区分。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变；`error` 档成员见 `desktop-archi-api-check`）。`warn` 档的任何条目 MUST NOT 影响 `passed`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目 + 理由 + 来源，豁免了什么才可审计。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录）；本变更**零模型字节改动**（54 元素 / 127 关系、六个文件段计数逐字不动）⇒ 变更前后两次运行的 `modelHash` 逐字相同。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**七值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `ambiguousOwner` / `noPath` / **`unfulfilledDeclaration`** / **`unusedDeclaration`**；`ALL` 由五值扩为七值，两新值**末位追加**）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**，见 `desktop-archi-api-check`）。**观察项 `kind` 组随 `observations` 字段退役**（`ArchiObservationKind` 删除，其两值已入漂移组）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断九类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；**`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组**）。`version = 4` 是**字段面净删除**触发的递增（与 `3` 的「语义收紧但字段不变」不同类）；消费方 MUST NOT 对 `version < 4` 的报告做回放（`reports/archi/` 按目录自然淘汰，不入库、不作判红面）。
- **`scan` 三面按条目级账目验收**（口径逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；本变更改动归属面 ⇒ `unmatchedFiles[]` 会大幅减少（`gate = off` 元素的文件迁入 `matched[]`），该变化 SHALL 作为「归属面放开」的验收证据逐条留痕，MUST NOT 用计数相等充当「判定面零变化」的证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 4` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 7 且前五值逐字与序不变

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`（其余债在）

#### Scenario: 存量报告与版本

- **WHEN** 同一 root 在改动前后各跑一次全量检查
- **THEN** 后者 `version = 4`、无 `observations`；`modelHash` 逐字相同（零模型字节改动）；`scan.matched[]` 由空变非空（归属面放开）且 `unmatchedFiles[]` 相应减少

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 报告结构单点 | `REPORT_VERSION = 4`；`observations` 字段删除；`ArchiObservationKind` 删除；`ArchiDriftKind` 七值（`ALL: [Self; 7]`，两新值末位）；`model.byGate` 与条目 `gate` 保留（注释标明零定级语义） |
| `crates/core/archi/src/drift/mod.rs` | 判定与装配单点 | `derive_status` 收成一条（P1/P3 → `errors`、P2/P4/判不了 → `warnings`）；`passed` 三合取；`check()` 去掉模式入参与纳管子集 |
| `crates/core/archi/src/drift/fact.rs`（新） | 元素事实单点 | `element_has_code(root, element) -> bool`：`walk_source_files` + 既有归属，判「`path` 下存在至少一个源文件」；零 `entry` 读、零编译 |
| `crates/core/archi/src/scan/**` | 归属面 | `Owner` 去档位分支（`gate = off` 不再排除匹配）；`matched[]` 非空；排除规则（默认 13 条 + 配置追加）零改动 |
| `crates/core/archi/src/relation.rs` | 定向取样消费面（`ScanInput` 换面的第二处调用点） | 构造改 `files: Some(&from_side_sources(..))`；删 `ArchiDriftMode::Incremental` 引用；`relation_detail` 的返回面与求差逻辑零变化 |
| `crates/core/archi/src/drift/mod_test.rs` | 判定语料（**①/①ᵃ 档位语料的单点归属**） | ①/①ᵃ 两档（元素有代码 ⇒ `errors[]`；无代码 ⇒「未激活」`warnings[]`）与三条降级（`path` 下无源文件 / 引用方命中 `scan.unresolved` / 引入方零跨元素 import 事实）、②/②ᵃ 恒 `warn`、`derive_status` 单条；同语料 MUST NOT 在 `api/check_test.rs` 重复（判据族单点） |
| `crates/core/archi/src/drift/report_test.rs` | 词汇与版本语料（drift 侧） | `version = 4`、`ALL` 长度 7 且五值旧序不变、`observations` 反向断言、`ArchiObservationKind` 零定义；drift 侧的 ①/①ᵃ 档位用例归上行（MUST NOT 两处各写一份）；同一文件的**契约侧**档位派生用例归 `desktop-archi-api-check` 的 Module Contract（两侧互不重复） |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 报告面语料 | 金样按 `version 4` / 七值 / 无 `observations` 重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`DRIFT_CASES` 登记面零改动 |

### 模块增量：归属面放开与观察项退役（archi-assets-phase-responsibility）

主基线既有行逐字沿用；本变更受影响模块与**被取代的原文 clause** 如下：

| 项 | 变化 | 描述 |
|---|---|---|
| 「文件归属与两套解析器一套归属逻辑」的 off clause | **取代** | 原文「只被 `gate = off` 元素覆盖的文件 SHALL 计入 `scan.unmatchedFiles[]`（不产生任何违例；off 的语义是「本模块不参与判定」）」由本 delta 的「归属面覆盖全部 `path` 非空元素」取代；`Owner` 枚举的档位分量删除，其余归属判据（最长前缀 / 不确定不任选 / 生成物三候选并集 / 无主文件 / `noPath` 按 `kind` 分档）逐字保留 |
| 「豁免两层与留痕」 | 零改动 | `ignore` 元素对 + 行内注释、reason 必填、glob 粒度拒收、`suppressed` 留痕逐字不变（**存量 ① 清理的合法出口就是它**：不能补声明的边用 `ignore` + reason，MUST NOT 用 `exclude` 掩盖判定面） |
| 「扫描范围与测试文件排除正交」 | 零改动 | 默认排除 13 条与「测试文件跨元素引用不产生违例」的理由逐字不变 |
| 「架构域看护配置（豁免与扫描排除）」 | 零改动 | `config.json` 两键（`ignore` / `exclude`）与非法条目的 `Err` 面逐字不变 |
| 「判定单源与消费面同源」 | 语义随动 | 命令面与门禁面仍逐字段相等（除 `timestamp` / `change`）；「模式」这一维从对照面移除 |
| 「运行期预算与语料」 | 语义随动 | 预算锚改按**全仓**（本仓 432 可扫文件）测；p95 ≤ 3 s 口径写进 `desktop-archi-gate` 的 delta |
| 「资产哈希（assets_hash）与报告 modelHash 的分工」 | 零改动 | 两项哈希的取数面与用途逐字不变（本变更零模型字节改动 ⇒ `modelHash` 两次运行相同） |
| 「依赖 API 两桶对账与求差单点」 | 零改动（档位随动） | 两桶口径、`unusedDeclaration` 的双成因 `message`、「同一个值不承载两种缺口」的唯一豁免点逐字保留；变的只是两桶落 `errors` / `warnings` 的档位（由 P3 派生） |
| 「单文件哈希（写面乐观锁粒度）」 | 零改动 | `archi_module` 的 `fileHash` 取数面与用途逐字不变 |
