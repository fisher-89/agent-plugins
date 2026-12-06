# desktop-archi-canvas Specification（delta: relation-types-and-line-semantics）

## Purpose

把边样式拆成两条正交通道：**线形 = 声明粒度**（`apis` 非空实线 / 纯 `types` 虚线 / 两者皆空实线），**颜色 = 边标记状态**（四值封闭，`unfulfilled` 调色以与 `exempt` 可分）。关系信息面板的声明清单拆成 APIs / types 两组，纯 `types` 边从「什么都没声明」里独立出来；事实面与取数前置仍只对 `apis`。

## MODIFIED Requirements

### Requirement: 漂移标记呈现契约（只认标记，不认判定）

画布 SHALL 接受一组**标记**并按标记渲染，标记的**产生**（何时算漂移、如何判定）MUST NOT 在本能力定义。**可呈现**的标记词汇 SHALL 为封闭集（边），且**边上的颜色通道**是标记的唯一视觉承载（关系信息面板另以文本徽标呈现同一 `mark`）：

```
边标记   none         主色 var(--chart-2)（无标记）
         unfulfilled  var(--fail)（声明未兑现）
         crossKind    var(--warn)（跨 kind 向上，提示价值而非约束）
         exempt       var(--muted-foreground)（豁免；关系信息面板内呈现 reason）
```

**线形通道与标记解耦（本变更）**：线形只表达**声明粒度**，由关系 DTO 的两张清单决定，MUST NOT 读 `mark`：

```
apis 非空          实线
纯 types（apis 空） 虚线 6 4
两者皆空            实线
```

- **两条通道正交**：同一元素对可同时有「`apis` 非空 + `unfulfilled`」——线形为实线、颜色为 `var(--fail)`；「纯 `types` + `exempt`」——线形为虚线、颜色为灰。MUST NOT 把标记再映射回虚线（`unfulfilled` 的「灰虚线」与 `exempt` 的「灰实线」两旧样式作废），也 MUST NOT 让粒度改变标记颜色。
- **`unfulfilled` 调色**：由 `var(--muted-foreground)` 改为 `var(--fail)`——虚线让位后它与 `exempt` 同为灰会完全不可分；`crossKind` / `exempt` / `none` 的颜色逐字保留。

- **节点标记不呈现**：节点标记词汇（`none` / `unfulfilled`）仍由图元素 DTO 的 `mark` 字段承载并纳入 `desktop-archi-model` 的词汇对拍，但本能力 MUST NOT 呈现节点级标记——画布节点与元素树节点只呈短名，无状态点 / 无节点标记样式分支。
- **左栏文件树的归属标记不属本能力**：左栏文件树节点的 `FileTreeMark` 五值（`elementRoot` / `ambiguous` / `member` / `containsElements` / `none`）SHALL NOT 与本条目的节点标记词汇混同——其定义、渲染与优先级归 `desktop-archi-file-tree`；本能力 MUST NOT 借文件树呈现漂移违例、MUST NOT 把 `unfulfilled` 映射到 `FileTreeMark` 任一类。
- **结构错不产生标记**：结构错一律以停摆态替代（见上一条），边级与节点级「结构错」标记 MUST NOT 存在——否则等于承认「残缺图 + 红点」这一被否形态。
- **未知标记值** SHALL 退化为中性颜色（`none`）并 MUST NOT 崩溃；线形仍按声明粒度给出（未知标记不得改变虚线判定）。词汇扩展 SHALL 走「改本 requirement + 同步词汇对拍语料」两处，MUST NOT 静默新增。
- **标记生产源（本变更换锚）**：标记 SHALL 由漂移报告派生——检查报告（`archi_drift` 的 `errors` / `warnings` / `suppressed` 三段，见 desktop-archi-drift「报告结构与 status 五值」）经**取数侧纯函数**映射为**边**标记：`errors[]` 与 `warnings[]` 中 `kind = unfulfilledDeclaration` 的 `(from, to)` → 该边 `unfulfilled`；`suppressed[]` 的 `(from, to)` → 该边 `exempt`（reason 随关系信息面板呈现）。**取数源由 `observations[]` 改为 `errors[]` ∪ `warnings[]` 的原因**：观察项桶已退役，`unfulfilledDeclaration` 是漂移条目（P3：元素有代码即 `error`、无代码 / 不可判 / 依赖事实取不到为 `warn`）——它是**同一个事实的两种档位**，故 `errors` 与 `warnings` 两段都 MUST 被读（只读 `errors` 会漏掉「未激活 / 不可判 / 依赖事实取不到」三档的状态色）。映射 MUST 只读报告、MUST NOT 重算归属或判定（判定在 `desktop-archi-drift`）；MUST NOT 派生节点标记——节点标记不呈现，画布节点与元素树只呈短名。**`marks.ts` 的拆分（本变更）**：`edgeVisual(mark)` 只返回颜色、`granularityDash(relation)` 只返回虚线；`EdgeMark` 四值词汇与 `drift-marks.ts` 的派生逻辑零改动。**两挂载点 SHALL 同源取数、不再按模式分流（本变更）**：挂载点 A（`/architecture`）与挂载点 B（change 详情）都取**同一形态的全仓报告**（观察根：A = 主仓根、B = `detail.worktree`，归档 change 回落主仓根）——模式轴已退役，MUST NOT 出现第二套标记派生，也 MUST NOT 再按 `mode` 字段分支。

#### Scenario: 标记驱动颜色、声明形态驱动线形

- **WHEN** 图数据中某边标记为 `unfulfilled`、另一条为 `crossKind`、另一条为 `exempt`（三条均 `apis` 非空），另有一条纯 `types` 的 `none` 边
- **THEN** 前三条分别呈 `var(--fail)` / `var(--warn)` / `var(--muted-foreground)` 的**实线**（`apis` 非空）；`exempt` 边在关系信息面板内呈现 reason 文本；纯 `types` 的 `none` 边呈主色**虚线** `6 4`；MUST NOT 出现「灰虚线」「橙虚线」两类旧样式

#### Scenario: 未知标记退化不崩

- **WHEN** 图数据中出现词汇外的边标记值
- **THEN** 该边按中性颜色渲染，线形仍按声明粒度（`apis` 非空实线 / 纯 `types` 虚线）；画布不崩溃、不空白

#### Scenario: 零报告或零漂移零标记

- **WHEN** 检查报告状态为 `clean` / `skipped` / `noChanges`，或取数失败
- **THEN** 全部边取 `none` 颜色（主色）；纯 `types` 边仍为虚线、`apis` 非空边仍为实线；画布不空白、不报错、不重复取数；取数失败另呈一行内提示（图照常渲染）

#### Scenario: 标记生产不派生节点标记

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`
- **THEN** 该边呈 `var(--fail)` 色（`apis` 非空时实线，纯 `types` 时虚线），而 `from` 节点与元素树对应条目只呈短名、无状态点——节点标记词汇仅由 DTO 的 `mark` 字段承载并纳入词汇对拍，本能力 MUST NOT 呈现节点级标记

#### Scenario: 报告驱动标记（两段都读）

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`（`App.Billing` → `App.Auth`）、一条 `warnings[].kind = unfulfilledDeclaration`（元素无代码，`App.Legacy` → `App.Auth`）与一条 `suppressed[]`（`App.Billing` → `App.Legacy`，reason 在位）
- **THEN** 三条边分别呈 `var(--fail)` / `var(--fail)` / `var(--muted-foreground)`（示例三条 `apis` 非空 ⇒ 均实线）；`exempt` 边在关系信息面板内呈现 reason；报告未提及的边取 `none` 主色；取数函数 MUST NOT 读 `observations` 键（该键已不存在）

### Requirement: 关系信息面板（RelationInfo）与边点击

画布的边 SHALL **可点**：点击一条边后，右栏 `CardHeader` 由元素态（`ModelInfo`）切到**关系态**（`RelationInfo`），两者共用同一块面板位——MUST NOT 新开抽屉、MUST NOT 用边旁浮卡（`EdgeLabelRenderer`）呈现详情。

- **两态互斥且可回来**：同一时刻 `CardHeader` 恰呈一种面态；点边 → 关系态，点节点 → 元素态（并清空选中边）；`root` 变化、用户显式刷新、取数失败降级时选中边 SHALL 清空（回到元素态或空态），MUST NOT 保留指向旧图的选中。右栏「关系图」分段的 xyflow 画布与既有 1-hop / 卡片容器 / 入出边分区渲染逐字不变。
- **边身份 = `(from, to)`**：选中态 SHALL 以元素对为身份（与 `ArchiRelation` / 报告聚合同一身份，沿用既有 edge `id = '<from>-><to>'`），MUST NOT 以像素 / 边序号为身份。
- **两段取数分工（零重复 invoke）**：**声明清单**取图数据里已有的 `ArchiRelation.apis` 与 `ArchiRelation.types`（模型拷贝，点开即有，**零取数**）；**实际使用 / 两桶 / 命中点 / 模型行号**取自按需查询 `archi_relation(root, from, to)`（见 `desktop-archi-model`「IPC 命令面契约（九命令）」）。面板 MUST NOT 自行求差、MUST NOT 读 `archi_drift` 报告重算——两桶是命令返回值。
- **面板八段（顺序固定）**：① 关系（`from` → `to` + 标记徽标，取 `ArchiRelation.mark` / `reason`）；② 说明（`description`，`null` 时不占文案）；③ 声明 API（`apis` 逐名，空则显「—」）；④ 声明类型（`types` 逐名，空则显「—」）；⑤ 实际使用（`used` 逐名）；⑥ 两桶（`usedNotDeclared` / `declaredNotUsed` 两行，空则显「—」）；⑦ 命中点（`occurrences` 逐条 `file:line` + `specifier`）；⑧ 模型（`modelFile:modelLine` + 「查看」，经通用 `read_file` 打开该模型文件——与入口文档同一通路，MUST NOT 新增专用读取命令）。**声明两段是模型面**：`apis` 与 `types` 各自独立、互不充抵，空清单也必须占段（显「—」），MUST NOT 因「另一张非空」把本段整段隐藏。
- **五种空态必须彼此可辨（各自的文案与 testid 不同）**：① **未声明依赖粒度**（两清单皆空，文案「未声明依赖粒度（选填）」）——此态 **MUST NOT 发起 `archi_relation` 取数**；② **仅声明类型依赖**（`apis` 空、`types` 非空，文案「仅声明类型依赖（本期不取事实面）」）——此态同样 **MUST NOT 发起 `archi_relation` 取数**，只呈两段声明清单；③ **扫描面无该关系的 import**（「扫描面无该关系的 import」= `unfulfilledDeclaration` 的事实面）；④ **边被豁免**（「已豁免」+ `via`（`config` / `inline`）+ `reason`）；⑤ **取数失败**（行内错误 + 「重试」）。五态 MUST NOT 合并成一句「无数据」。
- **`declaredNotUsed` 的文案 MUST 并列两种成因**：可能已不再依赖 / 也可能名字写错或该依赖以方法调用、内联限定路径、glob 形态存在而扫描看不见（与 `desktop-archi-drift`「依赖 API 两桶对账与求差单点」同一措辞口径）。面板 MUST NOT 把它呈现为「已失效」一类断言。
- **失败隔离**：`archi_relation` 失败只落本面板行内错误 + 重试入口——画布图、左栏三视图与元素态面板照常渲染，MUST NOT 空白、MUST NOT 触发重取图。
- **取数纪律（三触发的显式开窗）**：边点击的按需查询由**显式用户动作**发起，不计入「挂载 / `root` 变化 / 显式刷新」三触发；其触发面 SHALL 恰为「选中边变化（且该元素对有 `apis`）」与「用户点重试」。MUST NOT 引入目录监听、定时轮询或选中态自动重取（同一元素对重复选中不重复 invoke）。
- **词汇零扩张**：本面板 MUST NOT 引入新的边标记值 / 节点标记值（`EdgeMark` 四值、节点标记仍不呈现），MUST NOT 在边上渲染色块徽标——标记只经既有 `mark` / `reason` 以文本徽标呈现。
- **面板不承载报告统计**：MUST NOT 呈现全仓 `errors` / `warnings` 计数或门禁结论；呈现的只是**当前这一条边**的声明、事实与两桶（与元素面板「本期无相邻报告区块」同口径）。

#### Scenario: 点边切关系态、点节点回元素态

- **WHEN** 在画布上依次点击一条边、随后点击一个节点
- **THEN** 第一次点击后 `CardHeader` 呈 `RelationInfo`（关系 / 说明 / 声明 API / 声明类型 / 实际使用 / 两桶 / 命中点 / 模型八段），选中边高亮；第二次点击后回到 `ModelInfo`（元素概览 / 契约段 / 入口文档 / 改档入口照旧），选中边清空——同一时刻只呈一种面态

#### Scenario: 两清单皆空不发起取数

- **WHEN** 点击一条 `apis` 与 `types` 均为空的边
- **THEN** 面板呈空态①「未声明依赖粒度（选填）」，实际使用 / 两桶 / 命中点 / 模型四段整段不渲染；`archi_relation` **零 invoke**（断言命令调用计数为 0）

#### Scenario: 仅声明类型依赖不发起取数

- **WHEN** 点击一条 `apis = []`、`types = ["ArchiGraph", "ArchiRelation"]` 的边
- **THEN** 面板呈两段声明清单（声明 API 显「—」、声明类型逐名两项）与空态②「仅声明类型依赖（本期不取事实面）」；实际使用 / 两桶 / 命中点 / 模型四段整段不渲染；`archi_relation` **零 invoke**；边在画布上是虚线（纯 `types`）

#### Scenario: 声明与实际一致

- **WHEN** 点击一条 `apis = ["AgentInput", "SessionPanel"]`、`types = ["SessionPayload"]` 且扫描事实与 `apis` 同名的边
- **THEN** 声明 API 与「实际使用」两段各两行同名、声明类型段一行；两桶两行皆「—」；命中点至少一条（带 `file:line` 与 `specifier`）；不呈现任何空态文案

#### Scenario: 用了没声明与声明没用各呈一行

- **WHEN** 点击一条 `apis = ["AgentInput", "SessionPanel"]` 而事实为 `["AgentInput", "FormShell"]` 的边
- **THEN** 两桶段呈「用了没声明：FormShell」与「声明没用：SessionPanel」两行；后者同行附「可能已不再依赖，也可能名字写错或扫描看不见」的并列措辞（MUST NOT 只写「没用」）

#### Scenario: 扫描面无 import 的空态

- **WHEN** 点击一条 `apis` 非空、但扫描面零命中的边（该元素对为 `unfulfilledDeclaration`）
- **THEN** 「实际使用」段为空、两桶段「用了没声明」为空、命中点段呈空态③「扫描面无该关系的 import」；边在画布上取 `var(--fail)` 色（`apis` 非空 ⇒ 实线）——标记只改颜色、不改线形

#### Scenario: 豁免边的空态

- **WHEN** 点击一条报告里 `suppressed[]` 命中的边（`via = config`，reason 在位）
- **THEN** 面板呈空态④「已豁免」+ `via` + `reason` 原文；徽标沿用既有 `exempt` 呈现，MUST NOT 新增标记值

#### Scenario: 取数失败只落行内错误

- **WHEN** `archi_relation` 返回 `Err`（如模型在两次调用之间被改坏）
- **THEN** 面板呈空态⑤（行内错误 + 「重试」），画布图与左栏三视图照常渲染、元素态面板零影响；点「重试」才发起第二次 invoke

#### Scenario: 模型行号可定位

- **WHEN** 点击任一条边并查看面板「模型」段
- **THEN** 呈 `modelFile:modelLine`（如 `.dev-team/architecture/graph/model/06-frontend.toml:512`），点「查看」经通用 `read_file` 打开该文件；MUST NOT 新增架构域专用文档读取命令

#### Scenario: 零监听零轮询（按需查询不计入三触发）

- **WHEN** 审查 `use-archi-relation` 与画布的取数调用点，并让选中边保持不动一段时间
- **THEN** 源码无 watch 接入、无 `setInterval`、无自动重取；同一元素对重复选中不产生第二次 invoke；除挂载 / `root` 变化 / 显式刷新三处外，唯一新增的 invoke 来源是「用户点边（或点重试）」

## Module Contract

### Function: `packages/desktop/src/views/architecture/lib/marks.ts`

| 项 | 变化 | 描述 |
|---|---|---|
| `EdgeVisual` | 改 | `{ stroke: string }`（去掉 `dasharray`） |
| `edgeVisual(mark)` | 改 | 只出颜色：`none` → `var(--chart-2)` / `unfulfilled` → `var(--fail)` / `crossKind` → `var(--warn)` / `exempt` → `var(--muted-foreground)`；词汇外中性 |
| `granularityDash(relation)` | 新增 | 纯函数：`apis.length === 0 && types.length > 0` ⇒ `'6 4'`，否则 `null`；MUST NOT 读 `mark` |

### Function: `packages/desktop/src/views/architecture/components/graph/node-relation-graph.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `toEdges`（曲线 / 直线两处） | 改 | 组合两通道：`stroke: edgeVisual(relation.mark).stroke` 与 `strokeDasharray: granularityDash(relation) ?? undefined`；选中加粗逐字保留；`data` 仍只带 `apis` |
| 交互与节点装配 | 零改动 | `onEdgeClick` / `onNodeClick` / `toNodes` / 分区渲染逐字不变 |

### Function: `packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts`

| 项 | 变化 | 描述 |
|---|---|---|
| `TYPES_WEIGHT` | 新增 | `0.5`（具名常量，比例单点） |
| `runForceSimulation` 的链路权重 | 改 | `weight = apis.length + types.length * TYPES_WEIGHT + 1`；按 `maxWeight` 归一后接 `forceLink.strength`（`0.9 * weight / maxWeight`）；`distance` 不动 |

### Component: `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| 声明清单 | 改 | 两组：声明 API（`relation.apis`）与声明类型（`relation.types`），均零取数、空清单显「—」 |
| 空态 | 改 | ① 两清单皆空「未声明依赖粒度（选填）」；② 仅 `types`「仅声明类型依赖（本期不取事实面）」；③ 扫描面无 import；④ 已豁免；⑤ 取数失败。各自独立 testid |
| 事实四段 | 零改动 | 仍只在 `apis` 非空且取数成功时渲染；两桶仍只对 `apis` |

### Component: `packages/desktop/src/views/architecture/components/graph/relation-edge.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `CurveEdge` / `StraightEdge` / `EdgeLabel` | 零改动 | 只消费 `style` 与 `data.apis`；中点标记仍只在 `apis` 非空时落点。**本行取代主基线 Module Contract 的 `straight-edge.tsx` / `curve-edge.tsx` / `edge-arrow.tsx` 三行**（三文件已合并为 `relation-edge.tsx`；属存量漂移，本变更只登记实际模块） |

### Component: 零改动面

| 项 | 描述 |
|---|---|
| `lib/drift-marks.ts` | 派生逻辑零改动（仍产 `unfulfilled` / `exempt` 边标记；注释里的「灰虚线」措辞随动） |
| `components/dashboard/architecture-dashboard.tsx` | 取数前置仍 `apis.length > 0`；两态切换、选中边清空、`toEdges` 调用面零改动 |
| `components/dashboard/use-archi-relation.ts` | 触发面与缓存零改动（纯 `types` 边由调用方传 `null`） |

### 测试增量

| 文件 | 断言 |
|---|---|
| `lib/marks.test.ts` | 四值颜色（含 `unfulfilled` → `--fail`）+ 词汇外中性；`granularityDash` 三态；返回值不再含 `dasharray` |
| `components/architecture-panel.test.tsx` | 边样式拆两维；纯 `types` 虚线 / `apis` 实线 / 皆空实线；`unfulfilled` 与 `exempt` 颜色可分；中点标记仍只列 `apis`；`relation()` 夹具补 `types` |
| `components/model-info.test.tsx` | `relation()` 夹具补 `types: []`（`ArchiRelation` 字段面随动，零断言语义变化） |
| `lib/drift-marks.test.ts` / `hooks/use-archi-graph.test.ts` | 图夹具的 `relations[]` 补 `types: []`（字段面随动，派生行为零断言变化） |
| `components/dashboard/relation-info.test.tsx` | 两组声明清单；两清单皆空 vs 仅 `types` 两种空态；纯 `types` 零 invoke；事实四段仅在 `apis` 非空时渲染；`relation()` 夹具补 `types` |
| `components/graph/use-relation-graph.test.ts`（新） | 权重接线确定性用例（半权与全权的坐标差异可复现；零权重不抛错） |
