## MODIFIED Requirements

### Requirement: 结构错的停摆态（全或无）

模型有**任何**结构错时，画布 SHALL 停摆：不渲染残缺图、不渲染左栏树（文件树与元素树均不挂载）、不降级样式、不留幽灵位置；图形区域 SHALL 改为显示错误面板，逐条列出结构错（`kind` + `message` + `file:line`）并提示「修好后再看」。停摆态下画布数据 SHALL 为零图数据（`elements` / `relations` 皆空），MUST NOT 以「残缺图 + 高亮」替代。

三条策略各管一段且 MUST NOT 互相替代：**读取**照常加载并返回结构化诊断（绝不 panic）；**渲染**停摆（绝不画畸形图）；**门禁**判结构错（归 `desktop-archi-gate`）。

无结构错时 SHALL 渲染完整图。**协议面的判据**（`apiFindings` 内的 `docMissing` / `apiMissing` / `protocolUnlinked` 等）MUST NOT 触发停摆，也 MUST NOT 触发任何降级样式。

- **判据词汇的呈现面 SHALL 与报告同源**：画布只消费 `apiFindings` 的**计数与标记**，不解释 `kind` 语义；本变更后该词汇为**十二值**（`apiUnfulfilled` / 新 `apiMissing` / 三协议判据进场，`apiRefMissing` / `apiConstructorDeclared` 离场，旧 `apiMissing` → `apiUnfulfilled`）。画布 MUST NOT 残留按旧词分支的渲染逻辑或常量。
- **协议文件语法错不是结构错**：某元素协议文件语法 / 命名不合法会让检查面以 `ApiError` 停摆（见 `desktop-archi-api` / `desktop-archi-api-check`），该错误走**命令面错误**（报告 `Err` + 面板行内错误），MUST NOT 被画布读成「模型结构错」而进入停摆态——停摆态的唯一成因仍是模型结构错。
- **文档面零射程**：文档（`.md`）在不在盘、写了什么都不改变图渲染态。

#### Scenario: 有结构错即停摆

- **WHEN** 模型含一个环（或未定义引用 / 孤儿层级 / 缺必填字段 / `outsidePath` / `duplicatePath` 等任一结构错）时请求画布数据
- **THEN** 返回停摆态：`elements` 与 `relations` 均为空，错误面板逐条呈现诊断（含 `file:line`）；画布零节点零边，左栏树零节点

#### Scenario: 无结构错渲染完整图

- **WHEN** 模型零结构错，且报告含 23 条 `docMissing`
- **THEN** 返回完整图数据，左栏树与画布正常渲染；`docMissing` 零标记、零降级样式

#### Scenario: 协议文件坏走命令面错误而非停摆

- **WHEN** 某元素的协议文件被写成语法不合法（绕过写闸），随后请求画布数据与漂移报告
- **THEN** 画布数据照常返回（模型无结构错 ⇒ 不停摆）；漂移 / 检查命令以 `ApiError` 返回 `Err`，面板呈行内错误——两者可分辨，MUST NOT 混为一个停摆态

#### Scenario: 停摆态不给部分形状

- **WHEN** 审查停摆态的渲染产物
- **THEN** 不存在「部分节点 + 高亮」「悬空边丢弃」「缺字段节点灰化」等任意降级形态

### Requirement: 能力差异（全量只读 / 增量可生成）

`mode = full` 与 `mode = incremental` 的能力差异 SHALL 是**数据语义差异**而非 UI 差异：

| 能力 | `full`（workspace 级） | `incremental`（change 级） |
|---|---|---|
| 结构校验 / 图渲染 / 警告分段 | ✅ | ✅ |
| 整理协议格式（`archi_api_format`，写盘） | ❌ 只显示两列差异（`unformatted` / `orphaned`）+ 呈现「整理格式需开 change，或让左侧会话调用工具」提示 | ✅ 二次确认后改写 `detail.worktree` 内协议文件的头注释块，随该 change 归档合回 |

- `full` 模式 MUST NOT 呈现任何可提交的**协议格式整理**入口，MUST NOT 发起 `archi_api_format`；`full` 模式为只读视图，MUST NOT 提供任何可提交的元素写入口或写命令。
- `incremental` 模式的整理 SHALL 经**一个显式写命令**（`archi_api_format`，只改在盘、从不删文件、缺盘不造）并在二次确认后发起（交互细节归 `desktop-archi-contract-panel`）；成功后 SHALL 重跑一次检查，失败 SHALL 以行内错误如实呈现（写盘非原子）。
- `incremental` 模式 MUST NOT 提供「新增 / 删除元素」「连边」一类结构编辑入口（本期只开放协议头注释块写盘）。
- **只读约束的对象 = 画布的人类可提交入口**：`full` 模式的只读裁定 MUST NOT 被解读为「workspace 级模型不可被 agent 修改」。`/architecture` 页可同时挂载通用 agent 会话，该会话在主仓根直改模型属**会话能力**；两者并存。`full` 模式下想刷协议头注释块，其合法路径是让页内会话调用 `archi_contract(action = "format")`（写主仓；见 `desktop-archi-agent`），或开一个 change。
- **「页内会话能整理」不构成新入口**：该路径 SHALL 由 agent 工具承载，MUST NOT 由画布或面板发起命令；画布侧零写命令调用这一断言逐字不变。

#### Scenario: 全量模式零写入口

- **WHEN** 在 `/architecture`（`mode = full`）审查元素信息面板与契约视图
- **THEN** 无任何可提交的整理按钮，呈现「整理格式需开 change，或让左侧会话调用工具」提示；审查源码零写命令调用（`archi_api_format` 不在 `full` 分支）

#### Scenario: 增量模式可整理协议

- **WHEN** 在 change 详情「架构」页签、契约视图存在 `unformatted` 差异时点「整理格式」并确认
- **THEN** `archi_api_format` 改写该 worktree 内协议文件的头注释块（主仓零变化），随后检查 `unformatted` 清空、面板刷新；孤儿协议文件仍在盘（不删文件）

#### Scenario: 画布只读与页内会话写权并存

- **WHEN** 在 `/architecture` 页展开左栏通用 agent 会话并让 agent 改主仓模型（或调用工具刷协议头注释块）
- **THEN** 元素信息面板无任何可提交写入口、契约视图无整理按钮、页面零画布写命令；模型或协议改动由会话写入，画布与面板在用户点刷新前保持旧数据，刷新后呈现新图 / 新差异

### Requirement: 元素信息面板内容与本期边界

元素信息面板（`ModelInfo`，位于右栏 `CardHeader`；测试挂钩沿用 `data-testid="archi-drawer"`）SHALL 只呈现两类信息：① 元素概览（FQN / 摘要 / `kind` 徽标 / 源码路径逐条，无源码时呈「（未配置）」占位；`modelFile` / `modelLine` 仅数据面，MUST NOT 在概览呈现）；② 取数错误 `Alert`（`archi_module` reject 时）。

**检查异常与屏蔽的异常已移入右栏「警告」分段**（`CardContent` 第四个分段，见「单一画布组件与两处挂载点」）；面板 MUST NOT 再渲染契约判据段、入口文档段或豁免段：

- **检查异常（`ContractSection`）**：SHALL 从父级同一份 `apiFindings` 按 `element === fqn` 过滤后逐条列出 `Alert`（`variant="destructive"`）：标题为 `{kind} · {target}`（`target` 为 null 时只出 `kind`），正文为 `message`；零命中时不渲染任何内容。MUST NOT 为该分段单独 invoke 检查或报告。`docMissing` / `apiMissing` / `protocolUnlinked` 按同一规则呈现，MUST NOT 为它们另写分支。
- **屏蔽的异常（`ExemptSection`）**：两种锚点形态逐字沿用（成对锚点 / 单元素锚点；`exemptKinds` 按 `(from, to)` 查出、查不到省括号；`reason` 裸文本多条以 `\n` 拼接）。
- **入口文档不再由面板承接**：`api = "none"` 元素的 `ArchiModuleDetail.doc` 路径行不呈现；其余元素的入口文档只归右栏「文档」分段的文档页签（`api.contractPath`），**MUST NOT 出现两条入口文档**；**协议页签（`api.apiPath`）同理只有一条**（`generatedPath` 页签随生成物机制退役离场）。

以下内容 MUST NOT 在本能力出现（防"半成品字段"）：逐字沿用（相邻报告区块 / 漂移统计 / 豁免 reason 编辑入口 / `docs` 关联列表与 ADR 条目）。

#### Scenario: 概览呈现元素事实

- **WHEN** 打开某元素信息面板
- **THEN** 呈现 FQN、摘要（`null` 时不占文案）、`kind` 徽标与源码路径逐条；`path` 为空时呈「（未配置）」；声明位置（`modelFile:line`）MUST NOT 在概览呈现

#### Scenario: 面板只呈概览与取数错误

- **WHEN** 聚焦任一元素并审查 `archi-drawer` 根内渲染产物
- **THEN** 只有概览字段（可选一条取数错误 `Alert`）；零契约判据、零「本元素无漂移」、零入口文档行、零豁免行、零 `read_file` 调用

#### Scenario: 警告分段呈现检查异常

- **WHEN** 聚焦某元素并切到右栏「警告」分段，该元素在 `apiFindings` 中有一条 `kind = apiRelationMismatch`、`target = login` 的判据
- **THEN** 分段内呈一条 `Alert`（`variant="destructive"`），标题含 `apiRelationMismatch · login`、正文为 `message`；零判据时该分段不渲染任何 `Alert`；邻元素判据不出现

#### Scenario: 警告分段豁免行带 kinds 且查不到时省括号

- **WHEN** 聚焦某元素，其入边在报告 `suppressed[]` 有成对锚点条目，且 `exemptKinds` 中该 `(from, to)` 有对应 kind 清单；另造一条查不到 kinds 的豁免边
- **THEN** 前一行标题为 `→ {to} 临时屏蔽（unfulfilledDeclaration / unusedDeclaration）`；后一行省去括号；`reason` 内多条 suppression 以 `\n` 拼接原样渲染；`exemptKinds` 经父级 props 传入、零新增 invoke

#### Scenario: 警告分段呈现单元素锚点豁免

- **WHEN** 聚焦某元素，报告 `suppressed[]` 含两条 `element = 本元素`、`from = to = null` 的条目（`kind` 分别为 `noPath` 与 `apiWithoutPath`，reason 各一），另有一条 `element` 为邻元素的单元素条目
- **THEN** 「警告」分段呈一条 `Alert`（`variant="default"`），标题 `本元素 临时屏蔽（noPath / apiWithoutPath）`，正文为两条 `reason` 以 `\n` 拼接；邻元素条目零出现

#### Scenario: 本期无相邻报告区块

- **WHEN** 审查元素信息面板与警告分段渲染产物
- **THEN** 无「相邻报告」区块、无 `errors` / `warnings` 计数字段、无空占位框

### Requirement: 公共面分段（接口清单的入向展开）

右栏「公共面」分段 SHALL 把本元素的**接口清单**按 class → function → type → reexport 四组常显分组，并在组内按依赖数倒序排列；每条目显示名称与依赖数量，点击条目 SHALL 打开详情抽屉（**本变更撤「属性 / 签名」页签**：剩「类型代码」「被引用」两页签）。清单数据 MUST 全部来自画布已在手的两份载荷（右栏 `useArchiModule` 的 `assets.interface` 与父级已取的 `rollup`）；抽屉内的协议原文 SHALL 经既有通用 `read_file` 按需读取（页签激活才发一次 invoke，MUST NOT 新增专用命令、MUST NOT 引入新取数 hook）。

- **四组 = 协议声明集的四类**：**class**（`classes`：TS `export declare class`；Rust A 形态无 class 词汇 ⇒ 空数组）/ **function**（`ops`：Rust `pub trait Ops` 方法；TS `export declare function` + `export declare const`；含协议 reexport 的 op 名）/ **type**（`types`：Rust `pub struct/enum/type`；TS `export interface/type`）/ **reexport**（`reexports`：Rust `pub use …::X;` 的 `X`；TS `export type { X } from './y.i'` 的 `X`）。组序 SHALL 为 class → function → type → reexport；某组为空则整组不渲。
- **第一层不折叠**：分组标题带计数并直接渲染组内全部条目行；组内按依赖数倒序（同数按名字字典序）；每行 SHALL 显示名称与「引用 N」。**再导出徽章**：当 `N = 0` 且该名字在 `assets.interface.reexportedAs` 有别名时，行 MUST 改呈再导出徽章（`再导出 → <element>.<alias>`）；`reexportedAs` 无人使用时为空数组（零新增取数）。
- **依赖方向恒为入向**：依赖数 SHALL 由 `rollup.incoming` 汇总组反查得出——按名字同时合并组的 `apis` 与 `types` 并集；计数 SHALL 为去重后的声明者元素数（组数），MUST NOT 计关系条数。反查 MUST NOT 读协议内部的 `use` 关系（那是红线 R1b 的事实侧，不等于模块依赖声明；`reexportedAs` 是展示 / 导航事实，MUST NOT 被读成依赖声明或改计入向计数）。
- **反查 SHALL 单点**：名字 → 声明者清单的映射 SHALL 由一个零 IO 纯函数给出（`rollup.incoming` 汇总组 + 按组内 `apis` / `types` 并集摊平，零命令、确定性序 = 声明者 FQN 字典序、同名跨两张清单不串表）；组件 MUST NOT 内联第二份过滤逻辑。
- **条目行开抽屉**：点击条目行 SHALL 打开 `StandardDrawer` 详情抽屉（标题为条目名），页签声明序固定：
  1. **类型代码**：经 `read_file` 读 `api.apiPath`（协议文件）并抽出该条目对应的**类型代码 + 注释片段**——Rust op 在 `pub trait Ops { … }` 块内找 `fn <name>(` 那一行并连同其 `///` 注释块、type/class 找 `pub struct|enum|type <name>`、reexport 找 `pub use …::<name>;`；TS op 找 `export declare function <name>` / `export declare const <name>`、class 找 `export declare class <name>`、type 找 `export interface|type <name>`、reexport 找 `export type { … <name> … } from '…'`；无 `apiPath` 时提示且零读取；
  2. **被引用**：逐字沿用（声明者清单 / 再导出别名 / 点击聚焦）。
- **抽屉内容按页签懒读**：协议原文只在「类型代码」页签首次挂载时发一次 `read_file`；关闭抽屉或切换聚焦元素即卸载。
- **四态早退，判据全部读现成字段**：逐字沿用（① 读取中；② 取数失败行内错误；③ `present === false` → 一行 `abstract`；④ `present` 为真但四组全空 → 一行 `abstract`；`abstract` 的措辞改协议版：「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」三句结构不变）。
- **摘要层（`SummaryLayer`）随 `categories` 退役**：`ArchiInterfaceAsset.categories` 已删（schema 形状词汇没了），摘要不再渲形状徽章（`data-testid="archi-api-shape"` 零命中）；`data-testid="archi-api-summary"` 保留并改为「四组计数摘要」。
- **不按 `api.status` 分叉**：`api.status` 字段已随 `ApiStatus` 枚举退役——分段不再有可读的 status；越界态（`api = "none"` 而协议文件在盘）由契约判据面报 `apiUnexpected`，分段照渲四数组、不重复判定、不显示红字。
- **范围边界（MUST NOT）**：逐字沿用（无判据红字 / 无入口组 / 面板本件零 invoke / 零 `useEffect`）。
- **测试挂钩**：根 `archi-api-panel`；摘要 `archi-api-summary`；组 `archi-api-group` 与标题 `archi-api-group-trigger`；条目行 `archi-api-name` 与依赖徽章 `archi-api-deps`（再导出徽章 `archi-api-reexport-badge`）；抽屉 `archi-api-drawer`（页签面板 `archi-api-drawer-snippet` / `archi-api-drawer-deps`——**`archi-api-drawer-attributes` 随「属性 / 签名」页签退役**）；片段代码 `archi-api-drawer-code`；依赖行 `archi-api-dependency`；早退面 `archi-api-loading` / `archi-api-error` / `archi-api-empty`。

#### Scenario: 摘要常显、四组按计数呈现

- **WHEN** 聚焦一个协议在盘、`classes` 有 1 项、`ops` 有 3 项、`types` 有 5 项、`reexports` 有 2 项的元素并切到「公共面」
- **THEN** 摘要呈四组计数（`class 1 / function 3 / type 5 / reexport 2`）；四组标题呈「class (1)」「function (3)」「type (5)」「reexport (2)」；组内条目行首屏直接可见；`archi-api-shape` 零命中（`categories` 已删）

#### Scenario: 组内按依赖数倒序、条目带依赖数

- **WHEN** 操作组含 `a` / `b` / `c`，模型关系对 `c` 有两名声明者、对 `a` 与 `b` 各一名
- **THEN** 操作组内行序为 `c` → `a` → `b`（同数按名字字典序）；每行显示「引用 N」，N = 去重后的声明者元素数；零引用显「引用 0」

#### Scenario: 点击条目开抽屉两页签且类型代码读协议

- **WHEN** 点击某个 function 条目行
- **THEN** 打开抽屉（标题为条目名），页签依次为「类型代码」「被引用」（无「属性 / 签名」页签）；切到「类型代码」才发起 `read_file`（读 `api.apiPath`）并显示该条目的协议片段与注释；`desc` / `x-function` 类 schema 词汇零命中

#### Scenario: 入向反查按清单分表合并

- **WHEN** 模型里有一条 `App.Core → 本元素` 的关系声明 `apis = ["load"]`、一条 `App.Infra → 本元素` 的关系声明 `types = ["Session", "AgentInput"]`，而本元素的 function 含 `load`、type 含 `Session`、reexport 含 `AgentInput`
- **THEN** `load` 的依赖数为 1 且被引用清单为 `App.Core`；`Session` 的依赖数为 1 且清单为 `App.Infra`；`AgentInput` 的依赖数为 1 且清单为 `App.Infra`

#### Scenario: 同一个名字被多个元素声明时按元素去重

- **WHEN** 三个元素各自声明使用了同一个名字
- **THEN** 该名字的依赖数为 3，抽屉被引用清单恰 3 条、互不重复

#### Scenario: 零依赖的名字行

- **WHEN** 某个名字在 `rollup.incoming` 的组内并集里零命中，且其 `reexportedAs` 为空
- **THEN** 该行引用徽章为「引用 0」；抽屉被引用页签呈「无模块声明使用」

#### Scenario: 依赖行切聚焦且零取数

- **WHEN** 打开抽屉被引用页签并点击其中一个模块行
- **THEN** 聚焦切换到该模块 FQN；点击前后 `archi_module` / `archi_graph` 的调用计数均不变

#### Scenario: 协议不在盘与四组全空都只渲一行判读

- **WHEN** 分别聚焦一个协议不在盘的元素、与一个协议在盘但四组全空的元素
- **THEN** 两次都只渲 `abstract` 一行（前者「协议未写…」、后者「协议留白…」或「协议不可解析…」原文），零组、零徽章、零条目行

#### Scenario: 取数中与取数失败早退

- **WHEN** 载荷尚未回数（取数中）与载荷取数失败两种情形
- **THEN** 前者只渲「读取中」，后者只渲行内错误原文；两种情形都零组；取数失败不空白画布

#### Scenario: 越界态照报事实

- **WHEN** 聚焦一个 `api = "none"` 但协议地址上 i 文件在盘的元素
- **THEN** 分段照渲四组（不隐藏、不显示红字）；越界本身由 `apiUnexpected` 报，分段不重复判定

#### Scenario: 范围边界（不渲红字 / 无入口组）

- **WHEN** 审查「公共面」分段在任一元素上的渲染产物与源码
- **THEN** 分段面板无判据红字与漂移标记（零 `apiFindings` 读取）；组恰四组、无「入口」组；面板本件零 `commands.*` 调用、零 `useEffect`、零 `setInterval`

#### Scenario: 再导出徽章与别名跳转

- **WHEN** 某元素 `assets.interface.ops` 含 `ask_validate`（无关系声明者）且 `reexportedAs` 含 `{ name: "validate", element: "Backend.Core.Orchestration", alias: "ask_validate" }`；打开其抽屉「被引用」页签并点击导出方按钮
- **THEN** 行呈再导出徽章 `再导出 → Backend.Core.Orchestration.ask_validate`（MUST NOT 裸显「引用 0」），不进入向计数；页签呈 `无直接引用；经 Backend.Core.Orchestration.ask_validate 再导出`；点击触发一次聚焦切换；`archi_module` / `archi_graph` 调用计数不变

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 公共面面板 | props `schemaPath` / `generatedPath` → 单个 `apiPath`；`SummaryLayer` 删（`categories` 已删）、摘要改四组计数；四组计数与行序不变 |
| `packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx` | 条目抽屉 | 删「属性 / 签名」页签（`interface-detail` / `functionView` / `function-ref` 支全退）；「类型代码」改读 `apiPath`（协议文件）并抽类型代码 + 注释片段；「被引用」逐字沿用 |
| `packages/desktop/src/views/architecture/lib/interface-snippet.ts` + test | 片段抽取 | `declarationPatterns` 按 native 重写（Rust op 在 `pub trait Ops` 块内；TS `export declare`；`functionAlias` / `candidateNames` 的旧伴生名退役）；`interface-detail.ts` + test 整件删除 |
| `packages/desktop/src/views/architecture/lib/surface-items.ts` + test | 分组与排序 | 仍读四数组（来源换协议声明集）；`categories` 随删 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | 右栏文档分段 | `docFilesOf`：`schemaPath` → `apiPath`、`generatedPath` 分支删（两路径：`contractPath` / `apiPath`）；`api.status` 零读取 |
| `packages/desktop/src/views/architecture/components/dashboard/model-info.tsx` | 警告分段 | `apiFindings` 过滤与 `Alert` 渲染不变；`ExemptSection` 不变；判据十二值词面不改前端常量 |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.ts` | 载荷 | `ArchiModuleDetail.api` 两字段（`contractPath` / `apiPath`）；`ArchiElement.api` 三态字符串消费面零 `status` 读取 |
| `desktop-archi-contract-panel` / `desktop-ipc-type-bindings` | 上游面（同批引） | 接口资产四数组来源换协议声明集；`categories` 删、`reexportedAs` 换源或删；`apiPath` 出线 |
