## MODIFIED Requirements

### Requirement: 公共面分段（接口清单的入向展开）

右栏「公共面」分段 SHALL 把本元素的**接口清单**按 class → function → type → reexport 四组常显分组，并在组内按依赖数倒序排列；每条目显示名称与依赖数量，点击条目 SHALL 打开详情抽屉（三页签：属性 / 签名、类型代码、被引用）。清单数据 MUST 全部来自画布已在手的两份载荷（右栏 `useArchiModule` 的 `assets.interface` 与父级已取的 `ArchiGraph.relations`）；抽屉内的 schema 原文与生成物原文 SHALL 经既有通用 `read_file` 按需读取（页签激活才发一次 invoke，MUST NOT 新增专用命令、MUST NOT 引入新取数 hook）。「公共面」的语义 SHALL 与规格对 schema 资产的定位同源（**这条边跨过去时接触面长什么样**），即「本模块对外暴露的接口集合」。

- **四组 = 接口键名的四类**：**class**（`classes`，带 `x-class` 的顶层内联与 `$defs` 条目）/ **function**（`ops`，`properties` 里带 `x-function` 的键 **∪ op reexport 键**——带外部 op 指针的 `properties` 键，`dto::interface_asset` 按共享 predicate `is_op_reexport` 同表收集；条目的 `kind` 列 / `KIND_LABELS` 同为 function）/ **type**（`types`，`$defs` 的非透传键剔掉 class 与透传）/ **reexport**（`reexports`，`$defs` 的透传键）。组序 SHALL 为 class → function → type → reexport；某组为空则整组不渲（MUST NOT 渲「0 个」的空组，也 MUST NOT 为某组补占位行）。
- **第一层不折叠**：分组标题带计数并直接渲染组内全部条目行；组内按依赖数倒序（同数按名字字典序）；每行 SHALL 显示名称与「引用 N」（与被引用清单同源）。**再导出徽章（本变更）**：当 `N = 0` 且该名字在 `assets.interface.reexportedAs` 有别名时，行 MUST 改呈再导出徽章（`再导出 → <element>.<alias>`）而非裸「引用 0」——0 引用不等于无人使用，别名指到导出方（零新增取数：`reexportedAs` 随同一份 `assets.interface` 载荷到场）。
- **依赖方向恒为入向**：依赖数 SHALL 由模型关系反查得出——取 `relations` 中 `to === 本元素 FQN` 的声明，**按名字同时合并 `relation.apis` 与 `relation.types`**（消费侧种类决定名字落哪张清单，与目标符号在接口资产里的组别无关；同一个 op 名可能被不同关系声明进 `types`，类型名同理）。计数 SHALL 为去重后的声明者元素数，MUST NOT 计关系条数。反查 MUST NOT 读 schema 里的 `$ref`：`$ref` 是接口内部的引用关系，**任何 `$ref` 都不等同于模块依赖声明**（`reexportedAs` 是展示 / 导航事实，MUST NOT 被读成依赖声明或改计入向计数）。
- **反查 SHALL 单点**：名字 → 声明者清单的映射 SHALL 由一个零 IO 纯函数给出（`relations` 过滤 + 按两张清单摊平，零命令、确定性序 = 声明者 FQN 字典序、同名跨两张清单不串表）；组件 MUST NOT 内联第二份过滤逻辑，也 MUST NOT 让「计数」与「列清单」走两套取法。`surface-usage.ts` / `surface-items.ts` 的实现逐字不变（不合并别名调用方、不做有效被引用不动点）。
- **条目行开抽屉**：点击条目行 SHALL 打开 `StandardDrawer` 详情抽屉（标题为条目名），页签声明序固定：
  1. **属性 / 签名**：class 显示属性（数据字段，含必填与说明）、构造器、方法、静态方法的入参 / 返回；function 显示入参（名字 / 类型 / 可选 / 说明）与返回；type 显示对象字段 / 枚举取值 / 联合分支 / 标量；reexport 显示 `$ref` 目标。schema 原文经 `read_file` 读 `api.schemaPath`。**op reexport 的 function-ref（本变更）**：`properties.<name> = { "$ref": "…<rel>…/…<叶段>.schema.json#/properties/<op>" }` 无 `x-function` ⇒ `interfaceItemDetail(schema, 'function', name)` SHALL 返回 `{ kind: 'function-ref', name, target }`（否则维持既有 `function` / `null` 三态）；面板拆 `target` 为 `filePart | '#/properties/<op>'`（op 名 = 末段），目标路径 = `dirname(schemaPath)` + `filePart` 归一，经 `useFileText` 按需读（`path = null` 零 invoke，页签激活才发一次），读到后取 `targetSchema.properties[op]['x-function']` → `functionView` 复用 `FunctionBlock` 渲签名并附一行 `透传自 <target>`；读不到 / 解析不出降级显示 `透传引用 <target>`（与 `reexport` 摘要同形，不落空白占位）；
  2. **类型代码**：经 `read_file` 读 `api.generatedPath` 并抽出该条目对应的生成物片段；无生成物路径时提示且零读取；
  3. **被引用**：列出声明者（短名按 `shortName` 相对本元素收窄、全 FQN 进 `title`），点击 SHALL 只触发一次聚焦切换（与左栏元素树 / 文件树的聚焦同一语义），零依赖显「无模块声明使用」。**再导出别名（本变更）**：callers 为空且 `reexportedAs` 有对应别名时 SHALL 显示 `无直接引用；经 <element>.<alias> 再导出`，导出方渲染为可点按钮（`onFocus(alias.element)` 跳元素，与依赖行同一语义、零新增 invoke）；callers 非空时别名不替换清单（只作补充）。
- **抽屉内容按页签懒读**：schema 与生成物各自只在对应页签首次挂载时发一次 `read_file`；关闭抽屉或切换聚焦元素即卸载（聚焦元素变化以 `key` 重置抽屉状态）。
- **四态早退，判据全部读现成字段**：① 取数中且载荷未回 → 「读取中」；② 取数失败 → 行内错误原文（失败只落本分段，MUST NOT 波及画布与左栏）；③ `present === false` → 一行 `abstract`；④ `present` 为真但四组全空 → 一行 `abstract`。③ 与 ④ MUST NOT 分支成不同渲染（「不可解析」与「留白」在载荷里**同形**：四数组皆空、`present` 皆真，唯一区分手段是 `abstract` 的文案，判别已由后端给出，本能力 MUST NOT 新增字面量判据）。
- **不按 `api.status` 分叉**：`api = none` 而 `<叶段>.schema.json` 在盘属越界态，分段 SHALL 照渲、照报事实（与 `desktop-archi-contract-panel`「元素信息面板契约段」的「不按 `api.status` 分叉」同一口径）。
- **范围边界（MUST NOT）**：分段面板自身 MUST NOT 呈现行内判据红字或任何漂移标记（漂移归 `apiFindings` 与元素面板 / 契约视图）；MUST NOT 出「入口」第 5 组（`resolvedEntry` 不在本分段呈现）；面板本件 MUST NOT 直接 invoke（读文件只在抽屉各页签内）；MUST NOT 引入 `useEffect` / 定时器。
- **测试挂钩 SHALL 用 data-testid**（MUST NOT 以样式类名作查询挂钩）：根 `archi-api-panel`；摘要 `archi-api-summary` 与形状徽章 `archi-api-shape`；组 `archi-api-group`（带 `data-group` 四值 `classes` / `ops` / `types` / `reexports`）与标题 `archi-api-group-trigger`；条目行 `archi-api-name`（带 `data-name` / `data-kind`）与依赖徽章 `archi-api-deps`（再导出徽章另用 `archi-api-reexport-badge`）；抽屉 `archi-api-drawer`（页签面板 `archi-api-drawer-attributes` / `archi-api-drawer-snippet` / `archi-api-drawer-deps`）；片段代码 `archi-api-drawer-code`；依赖行 `archi-api-dependency`；早退面 `archi-api-loading` / `archi-api-error` / `archi-api-empty`（后两个空态共用一个 testid——它们渲染结构一致）。

#### Scenario: 摘要常显、四组按计数呈现

- **WHEN** 聚焦一个 schema 在盘、`classes` 有 1 项、`ops` 有 3 项、`types` 有 5 项、`reexports` 有 2 项的元素并切到「公共面」
- **THEN** 摘要呈每个 `categories` 形状一枚计数徽章；四组标题呈「class (1)」「function (3)」「type (5)」「reexport (2)」；组内条目行首屏直接可见（第一层不折叠）

#### Scenario: 组内按依赖数倒序、条目带依赖数

- **WHEN** 操作组含 `a` / `b` / `c`，模型关系对 `c` 有两名声明者、对 `a` 与 `b` 各一名
- **THEN** 操作组内行序为 `c` → `a` → `b`（同数按名字字典序）；每行显示「引用 N」，N = 去重后的声明者元素数；零引用显「引用 0」

#### Scenario: 点击条目开抽屉三页签

- **WHEN** 点击某个 function 条目行
- **THEN** 打开抽屉（标题为条目名），页签依次为「属性 / 签名」「类型代码」「被引用」；属性页签显示该函数的入参（名字 / 类型 / 可选）与返回类型；切到「类型代码」才发起生成物 `read_file` 并显示该条目的生成物片段

#### Scenario: 入向反查按清单分表合并

- **WHEN** 模型里有一条 `App.Core → 本元素` 的关系声明 `apis = ["load"]`、一条 `App.Infra → 本元素` 的关系声明 `types = ["Session", "AgentInput"]`，而本元素的 function 含 `load`、type 含 `Session`、reexport 含 `AgentInput`
- **THEN** `load` 的依赖数为 1 且被引用清单为 `App.Core`；`Session` 的依赖数为 1 且清单为 `App.Infra`；`AgentInput` 的依赖数为 1 且清单为 `App.Infra`（名字跨两张清单合并查找）

#### Scenario: 同一个名字被多个元素声明时按元素去重

- **WHEN** 三个元素各自声明使用了同一个名字
- **THEN** 该名字的依赖数为 3，抽屉被引用清单恰 3 条、互不重复；同一元素重复写同名不产生第二条

#### Scenario: 零依赖的名字行

- **WHEN** 某个名字在 `relations` 的 `to === 本元素` 声明里零命中，且其 `reexportedAs` 为空
- **THEN** 该行引用徽章为「引用 0」；抽屉被引用页签呈「无模块声明使用」

#### Scenario: 依赖行切聚焦且零取数

- **WHEN** 打开抽屉被引用页签并点击其中一个模块行
- **THEN** 聚焦切换到该模块 FQN（右栏面板与左栏树同步换面）；模块行文本为相对本元素收窄的短名、`title` 为全 FQN；点击前后 `archi_module` / `archi_relation` / `archi_graph` 的调用计数均不变

#### Scenario: schema 不在盘与四组全空都只渲一行判读

- **WHEN** 分别聚焦一个 schema 不在盘的元素、与一个 schema 在盘但四组全空（留白 / 不可解析）的元素
- **THEN** 两次都只渲 `abstract` 一行（前者「接口未写…」、后者「接口面留白…」或「接口文件不可解析…」原文），零组、零徽章、零条目行；两态的渲染结构完全一致

#### Scenario: 取数中与取数失败早退

- **WHEN** 载荷尚未回数（取数中）与载荷取数失败两种情形
- **THEN** 前者只渲「读取中」，后者只渲行内错误原文；两种情形都零组；取数失败不空白画布、不影响左栏三视图与 `CardHeader` 两态面板

#### Scenario: 越界态照报事实

- **WHEN** 聚焦一个 `api = none` 但 `<叶段>.schema.json` 在盘的元素
- **THEN** 分段照渲摘要与四组（不因 `api.status = none` 而渲「无接口面」也不整段隐藏）；越界本身由契约判据面报（`apiUnexpected`），分段不重复判定、不显示红字

#### Scenario: 范围边界（不渲红字 / 无入口组）

- **WHEN** 审查「公共面」分段在任一元素上的渲染产物与源码
- **THEN** 分段面板无判据红字与漂移标记（零 `apiFindings` 读取）；组恰四组、无「入口」组；面板本件零 `commands.*` 调用、零 `useEffect`、零 `setInterval`

#### Scenario: op reexport 条目进 function 组且零引用时呈再导出徽章

- **WHEN** 某元素（如 `Backend.Core.Orchestration.Ask`）的 `assets.interface.ops` 含 `ask_validate`（本地无关系声明者）且 `reexportedAs` 含 `{ name: "validate", element: "Backend.Core.Orchestration", alias: "ask_validate" }`
- **THEN** `ask_validate` 以 function 组条目行呈现（`data-kind` 为 function）；行「被引用」列呈再导出徽章 `再导出 → Backend.Core.Orchestration.ask_validate`，MUST NOT 裸显「引用 0」；`reexportedAs` 不进入向计数（数仍 0，不因别名抬数）

#### Scenario: 抽屉被引用页签的别名可点跳转

- **WHEN** 打开 `validate` 条目（callers 为空、`reexportedAs` 命中）的「被引用」页签并点击导出方按钮
- **THEN** 页签呈 `无直接引用；经 Backend.Core.Orchestration.ask_validate 再导出`；点击触发一次聚焦切换到 `Backend.Core.Orchestration`（与依赖行同一语义）；点击前后 `archi_module` / `archi_relation` / `archi_graph` 调用计数不变

#### Scenario: function-ref 顺 $ref 读子 schema 显签名

- **WHEN** 点击一个 `properties.<name> = { "$ref": "…/Orchestration/Ask.schema.json#/properties/validate" }` 的条目，且目标 schema 在盘、`properties.validate` 带 `x-function`；再构造目标不在盘 / `x-function` 缺席的一例
- **THEN** 第一例属性 / 签名页签呈目标 op 的入参 / 返回（`FunctionBlock`，与子 op 的 `x-function` 逐项一致）并附一行 `透传自 <target>`；第二例降级显示 `透传引用 <target>`（不空白、不崩溃）；两例的读盘都只在页签激活时经 `useFileText` 发一次，`path = null` 时零 invoke

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `src/views/architecture/components/dashboard/api-panel.tsx` | 公共面分段（本变更：再导出徽章） | function 组消费扩后的 `assets.interface.ops`（op reexport 键自动入组，`kind` 同为 function）；行「被引用」列：`callers.length === 0` 且有 `reexportedAs` 别名时呈再导出徽章 `再导出 → <element>.<alias>`（testid `archi-api-reexport-badge`），不裸显「引用 0」；callers 非空时别名只作补充；入向计数 / 排序 / 分组 / 早退四态 / testid 其余逐字不变；面板本件仍零 effect、零 invoke |
| `src/views/architecture/components/dashboard/api-item-drawer.tsx` | 条目抽屉（本变更：function-ref + 被引用别名） | 「属性 / 签名」页签支持 `interfaceItemDetail` 的 `function-ref` 支：拆 `target`（`filePart | '#/properties/<op>'`）→ 目标路径 = `dirname(schemaPath)` + `filePart` 归一 → `useFileText` 按需读 → 取 `properties[op]['x-function']` 经 `functionView` 复用 `FunctionBlock` 渲签名 + 一行 `透传自 <target>`；读不到 / 解析不出降级 `透传引用 <target>`；「被引用」页签：callers 空且有别名时显示 `无直接引用；经 <element>.<alias> 再导出`，导出方渲染为可点按钮（`onFocus(alias.element)`，一次聚焦切换、零新增 invoke）；`DependenciesPanel` 其余逐字不变 |
| `src/views/architecture/lib/interface-detail.ts` | 条目详情投影（本变更：第三态） | `interfaceItemDetail(schema, 'function', name)` 三态：`'x-function' in property` → 既有 `{ kind: 'function', … }`；`typeof property.$ref === 'string'` → `{ kind: 'function-ref', name, target: property.$ref }`；其余 → `null`；`functionView` 投影逻辑零改动 |
| `src/views/architecture/lib/surface-usage.ts` | 入向反查单点 | **零改动**：不合并别名调用方、不做有效被引用不动点（`callersOf` 语义与排序逐字不变） |
| `src/views/architecture/lib/surface-items.ts` | 四组分组 | **零改动**：分组与排序读 `asset` 的四个数组（`ops` 已含 op reexport 键 ⇒ 自动入 function 组），不新增组 |
| `src/views/architecture/lib/surface-snippet.ts`（`interface-snippet`） | 类型代码片段抽取 | **零改动**：`functionAlias('ask_validate') = AskValidate` 的 `^pub\s+(?:struct|enum|trait|type)\s+AskValidate\b` 已命中 `pub type AskValidate = crate::ask::Validate;`，`^const\s+_:\s+AskValidate\b` 命中见证行 |
| `src/views/architecture/components/dashboard/architecture-node.tsx` | 分段接线 | **零改动**：`ApiPanel` 透传同一份 `assets.interface` 载荷（新增字段随载荷到场），公共面四态与 `key={focused.fqn}` 重置逐字不变 |
| `src/views/architecture/hooks/use-archi-module.ts` | 取数 | **零改动**：触发条件、组合键与返回形状逐字不变（新字段随 `archi_module` 载荷到场，不新增取数） |
