# desktop-archi-canvas Specification（delta: archi-api-tab-schema-tree）

## Purpose

右栏第三个分段由占位改名为**「公共面」**并落地为**接口清单的入向展开**：把本元素 `<叶段>.schema.json` 的键名（操作 / 类型 / 透传）按「摘要 → 组 → 名字 → 声明使用它的模块」渐进展开，依赖角标由模型关系反查得出，全程**零新增 invoke**（数据只来自右栏已在手的一份 `archi_module` 载荷与父级已取的关系清单）。本轮同时收口三件边界：不呈现签名 / 字段（要拿必须新增后端面）、不渲行内判据红字（漂移归 `apiFindings`）、不按 `api.status` 分叉（`api = none` 而 schema 在盘照报事实）。

## MODIFIED Requirements

### Requirement: 单一画布组件与两处挂载点

架构画布 SHALL 为**一个共享组件**（`ArchitecturePanel`，入参 `{ root, mode }`），在仓库内两处挂载，MUST NOT 为两处各写一套渲染：

| 挂载点 | 位置 | `root` | `mode` |
|---|---|---|---|
| A | `/architecture` 页面（侧栏「架构」入口） | 当前 workspace 主仓根 | `full` |
| B | change 详情页「架构」页签 | `detail.worktree`；归档 change 回落主仓根 | `incremental` |

- **观察根就是当前工作根**：命令签名 SHALL 一律显式带 `root`，MUST NOT 引入「当前选中 change」一类隐式上下文。change 侧的 `root` 派生口径 SHALL 与既有会话 `cwd` 口径同源（`detail.worktree`；归档 change 恒回落主仓根）。
- **显式取数**：画布取数 SHALL 只在三种触发下发起——组件挂载、`root` 变化、用户显式刷新；MUST NOT 引入目录监听（watch）或轮询（沿 `desktop-file-watch` 既有红线，本变更不得以任何形式偷加自动刷新）。
- **按需查询不计入三触发（本变更显式开窗）**：边点击取关系详情（`archi_relation`，见「关系信息面板（RelationInfo）与边点击」）由**显式用户动作**发起，既非 watch 也非轮询，**不计入上述三触发**；其触发面 SHALL 恰为「选中边变化（且该元素对至少一张声明清单非空）」与「用户点重试」。除此之外 MUST NOT 有任何自动重取（含选中态保持期间的任何重取、`root` 未变时的后台刷新）。本条是本 requirement 三触发纪律的唯一开窗，MUST NOT 被援引为引入 watch / 轮询 / 定时刷新的先例。
- 画布区块 SHALL 为**两栏横向可调宽布局**（`ResizablePanelGroup`）：**左栏**为 `ResizablePanel`（`defaultSize={300}` / `minSize={200}`；面板内 base-ui `Tabs` 在**一个栏位内三种视图**间切换——缺省**元素树**（层级由 FQN 前缀派生）/ **文件树**（磁盘枚举 + 元素根归属标记）/ **契约视图**（生成物差异 + 契约判据两轴，见 `desktop-archi-contract-panel`）；三视图共用同一面板，栏宽可拖拽、MUST NOT 随视图切换变化）；**右栏**为 `ResizablePanel` 内的 `Card`——`CardHeader` 承载**两态面板**（元素态 `ModelInfo`，测试挂钩沿用 `archi-drawer`；关系态 `RelationInfo`，见「关系信息面板（RelationInfo）与边点击」），`CardContent` 承载**三个分段视图**（base-ui `Tabs`，声明序 **文档 / 公共面 / 关系图**，缺省「文档」；画布区挂 `data-testid="archi-canvas"`）：「文档」段按本元素 `api` 三路径（`contractPath` / `schemaPath` / `generatedPath`，仅非空项）逐条出文件页签并挂载 `FileViewerBlock`（正文经通用 `read_file` 自取）；「公共面」段承载本元素的接口清单四层渐进展开（摘要 / 组 / 名字 / 模块，见「公共面分段（接口清单的入向展开）」）；「关系图」段承载 xyflow 画布（节点 = 邻域成员与分区容器，边 = relation）。xyflow 只在切到「关系图」分段时挂载（首屏零 ReactFlow 渲染）。左栏三种视图的完整契约分别归 `desktop-archi-file-tree`（文件 / 元素两视图、分段切换语义与缺省视图）与 `desktop-archi-contract-panel`（契约视图）；本能力只登记「左栏是画布区第一栏、其缺省视图为元素树且文件树不参与首屏」。
- 右栏「关系图」分段的画布缺省渲染 SHALL 只呈现**聚焦元素的 1-hop 邻域**（入边 + 出边 + 直接子元素），聚焦切换 SHALL 由图内交互完成；全量铺开 MUST NOT 作为缺省形态（防大模型过载）。
- 直接子元素 SHALL 渲染在聚焦节点**区域内**：聚焦元素呈**卡片容器节点**（`type: 'focus'`，标题栏 + 内容区），子节点呈**圆节点**（`type: 'child'`，20×20），以 xyflow `parentId` + `extent: 'parent'` 挂在卡片下，在内容区内由力导向布局（d3-force）定位；卡片尺寸随子元素包围盒撑开；邻域入 / 出边成员分布在卡片左右两侧之外，MUST NOT 落进卡片区域。
- 邻域入边列 / 出边列 SHALL 各渲染为一个**虚线分区节点**（`type: 'zone'`）：入边分区标题「被以下模块引用」、出边分区标题「引用以下模块」；分区是节点集的成员（计入节点集、可响应点击），成员以徽章节点（`type: 'sibling'`，160×36）经 `parentId` + `extent: 'parent'` 挂在对应分区下；无成员的分区不渲。三分区（入边 / 聚焦 / 出边）SHALL 自左向右横排，按最高分区垂直居中。
- 直接子元素之间的依赖关系（两端皆为本聚焦元素的直接子元素）SHALL 以**直线边**（`type: 'insideDependency'`）呈现：沿两端圆节点圆心连线、按半径缩进首尾，目标端绘制箭头；该类边 MUST NOT 进入入 / 出边分区。聚焦卡片与直接子元素之间的边不属于邻域三桶，MUST NOT 渲染（层级不是关系）。
- 测试挂钩 SHALL 用 data-testid，MUST NOT 以样式类名作查询挂钩（沿 `desktop-standard-components` 既有纪律）。四类节点视图（卡片 / 圆 / 徽章 / 分区）均挂 `data-testid="archi-canvas-node"`。
- **分段名与内部键分离（本变更）**：第三个分段的中文名 SHALL 为「公共面」，其 `Tabs` `value` SHALL 保留 `"api"`（该键不出线、不被任何断言消费，改名只发生在文案面）；文档段内的文件页签（`文档` / `接口契约` / `接口代码`）MUST NOT 随分段改名而变化——本条的**目的正是让两级不再同名**（改名前同一 `CardContent` 内两级都叫「接口」），MUST NOT 顺带重命名文档段的任何页签或正文。

#### Scenario: 两处挂载点共用同一组件

- **WHEN** 分别打开 `/architecture` 与某 active change 详情的「架构」页签
- **THEN** 两处呈现同一组件（可调宽左栏面板 / 右栏元素信息与三分段视图齐备，左栏分段控件三视图齐备）；A 的 `root` 为主仓根，B 的 `root` 为该 change 的 `detail.worktree`；两处左栏缺省均为**元素树**，两处首屏 `archi_file_tree` 调用数均为 0

#### Scenario: 归档 change 回落主仓根

- **WHEN** 打开一个已归档 change 的详情页并切到「架构」页签
- **THEN** 取数以主仓根发起（与归档 change 会话 `cwd` 恒回落同口径），MUST NOT 以已清理的 worktree 路径取数

#### Scenario: 三触发取数与零监听

- **WHEN** 审查画布取数调用点，并观察运行期无任何目录变化
- **THEN** 取数只在挂载 / `root` 变化 / 显式刷新三处发起；源码无 watch 接入、无定时轮询；磁盘外改模型时画布不自动变化（须用户刷新）

#### Scenario: 按需查询的唯一开窗

- **WHEN** 审查右栏两态面板的取数来源
- **THEN** 除三触发外，唯一额外 invoke 是「用户点边 / 点重试 → `archi_relation`」；无第四类触发（无选中态自动重取、无后台刷新）；把「点边可查」写进 spec 不改变其余三触发纪律

#### Scenario: 缺省 1-hop

- **WHEN** 模型含数十元素、无元素被显式聚焦，且切到右栏「关系图」分段
- **THEN** 画布只渲染聚焦元素（缺省取根元素或首个顶层元素）及其 1-hop 邻域；非邻域元素不出现在图内，全量仅经显式操作展开

#### Scenario: 直接子元素渲染在聚焦节点区域内

- **WHEN** 聚焦一个有直接子元素的元素
- **THEN** 该元素渲染为卡片容器节点（标题栏呈短名），直接子元素以圆节点挂在其下、由力导向布局排在卡片内容区内，卡片尺寸随子元素包围盒撑开；邻域入边 / 出边成员分布在卡片左右两侧之外，不出现在卡片区域内

#### Scenario: 入 / 出边虚线分区

- **WHEN** 聚焦一个同时有入边（`dependedBy`）与出边（`dependsOn`）的元素
- **THEN** 画布在入边列外围渲染虚线分区「被以下模块引用」、在出边列外围渲染虚线分区「引用以下模块」，两个分区都是节点集的成员并完整包住各自成员（成员经 `parentId` 挂在分区下）；三分区自左向右横排并按最高分区垂直居中；无成员的分区缺席

#### Scenario: 子元素依赖直线边

- **WHEN** 聚焦元素的两个直接子元素之间存在依赖关系
- **THEN** 该关系渲成 `insideDependency` 直线边：沿两端圆节点圆心连线、按半径缩进首尾并在目标端绘箭头；该边不进入入 / 出边分区

#### Scenario: 分段名换面且内部键与文档段页签不动

- **WHEN** 聚焦任一元素并审查右栏 `CardContent` 的三个分段
- **THEN** 分段名依次为「文档」「公共面」「关系图」（`getByRole('tab', { name: '公共面' })` 命中，`name: '接口'` 零命中）；第三个分段的 `Tabs` `value` 仍是 `"api"`；切到「文档」段后其文件页签仍为「文档」「接口契约」「接口代码」三枚，文案逐字未变

## ADDED Requirements

### Requirement: 公共面分段（接口清单的入向展开）

右栏「公共面」分段 SHALL 把本元素的**接口清单**按「摘要 → 组 → 名字 → 声明使用它的模块」四层渐进展开；数据 MUST 全部来自画布已在手的两份载荷（右栏 `useArchiModule` 的 `assets.interface` 与父级已取的 `ArchiGraph.relations`），MUST NOT 新增任何 invoke、MUST NOT 引入新 hook。「公共面」的语义 SHALL 与规格对 schema 资产的定位同源（**这条边跨过去时接触面长什么样**），即「本模块对外暴露的名字集合（操作 ∪ 类型 ∪ 透传）」。

- **三组 = 接口键名的三类**：**操作**（`ops`，`properties` 里带 `x-function` 的键）/ **类型**（`types`，`$defs` 的非透传键）/ **透传**（`reexports`，`$defs` 的透传键）。组序 SHALL 为 操作 → 类型 → 透传；某组为空则整组不渲（MUST NOT 渲「0 个」的空组，也 MUST NOT 为某组补占位行）。
- **依赖方向恒为入向**：名字右侧的依赖角标 SHALL 由模型关系反查得出——取 `relations` 中 `to === 本元素 FQN` 的声明，**`ops` 名只查 `relation.apis`**，**`types` 与 `reexports` 名只查 `relation.types`**（模型侧只有这两张清单，透传键在模型里同样是「类型 / 定义名」）。计数 SHALL 为去重后的声明者元素数，MUST NOT 计关系条数。反查 MUST NOT 读 schema 里的 `$ref`：`$ref` 是接口内部的引用关系，**任何 `$ref` 都不等同于模块依赖声明**。
- **反查 SHALL 单点**：名字 → 声明者清单的映射 SHALL 由一个零 IO 纯函数给出（`relations` 过滤 + 按两张清单摊平，零命令、确定性序 = 声明者 FQN 字典序、同名跨两张清单不串表）；组件 MUST NOT 内联第二份过滤逻辑，也 MUST NOT 让「计数」与「列清单」走两套取法。
- **四层形态与缺省折叠**：第 0 层摘要 SHALL 常显（后端 `abstract` 一句话判读 + 文件 `path` 与 `bytes` + `categories` 逐形状计数徽章，形状按 `categories` 键的字典序）；第 1 层组 SHALL **缺省折叠**，第 2 层名字行下的模块清单 SHALL 再折一层（首屏只出摘要与三个组的计数——一个 schema 可能有二三十个操作；组展开后出名字列表，名字行点开才出模块清单）。折叠交互 SHALL 复用元素树同款折叠原语（同一款图标与 ghost 按钮），MUST NOT 引入新交互范式。
- **模块行即聚焦入口**：模块名 SHALL 经既有 FQN 短名单点（`lib/fqn` 的 `shortName`）相对本元素收窄、全 FQN 进 `title`；点击 SHALL 只触发一次聚焦切换（与左栏元素树 / 文件树的聚焦同一语义：改父级持有的聚焦覆盖态），MUST NOT 引发任何取数。
- **四态早退，判据全部读现成字段**：① 取数中且载荷未回 → 「读取中」；② 取数失败 → 行内错误原文（失败只落本分段，MUST NOT 波及画布与左栏）；③ `present === false` → 一行 `abstract`；④ `present` 为真但三组全空 → 一行 `abstract`。③ 与 ④ MUST NOT 分支成不同渲染（「不可解析」与「留白」在载荷里**同形**：三数组皆空、`present` 皆真，唯一区分手段是 `abstract` 的文案，判别已由后端给出，本能力 MUST NOT 新增字面量判据）。
- **不按 `api.status` 分叉**：`api = none` 而 `<叶段>.schema.json` 在盘属越界态，分段 SHALL 照渲、照报事实（与 `desktop-archi-contract-panel`「元素信息面板契约段」的「不按 `api.status` 分叉」同一口径）。
- **范围边界（MUST NOT）**：分段 MUST NOT 呈现签名 / 参数 / 字段 / 枚举取值（该粒度不在 `assets.interface` 里，要拿必须新增后端面）；MUST NOT 呈现行内判据红字或任何漂移标记（漂移归 `apiFindings` 与元素面板 / 契约视图）；MUST NOT 出「入口」第 4 组（`resolvedEntry` 虽在同一载荷里，本轮仅「操作 / 类型 / 透传」三组）；MUST NOT 让透传项显示目标元素（`ArchiInterfaceAsset.reexports` 只出名字，目标 FQN 不在载荷里）。
- **测试挂钩 SHALL 用 data-testid**（MUST NOT 以样式类名作查询挂钩）：根 `archi-api-panel`；第 0 层 `archi-api-summary` 与形状徽章 `archi-api-shape`；组 `archi-api-group`（带 `data-group` 三值 `ops` / `types` / `reexports`）与触发器 `archi-api-group-trigger`；名字行 `archi-api-name`（带 `data-name`）；模块行 `archi-api-dependency`；早退面 `archi-api-loading` / `archi-api-error` / `archi-api-empty`（后两个空态共用一个 testid——它们渲染结构一致）。

#### Scenario: 摘要常显、三组按计数呈现

- **WHEN** 聚焦一个 schema 在盘、`ops` 有 3 项、`types` 有 5 项、`reexports` 有 2 项的元素并切到「公共面」
- **THEN** 第 0 层呈后端 `abstract`（如「含透传」）+ 文件路径与字节数 + 每个 `categories` 形状一枚计数徽章；三组标题呈「操作 (3)」「类型 (5)」「透传 (2)」；首屏零名字行（组缺省折叠）

#### Scenario: 组与名字两层折叠，点开才渲

- **WHEN** 点开「操作」组，随后点开其中一个名字行
- **THEN** 第一次点击按载荷原序列出该组全部名字；第二次点击才展开该名字的模块清单；该名字行的依赖角标在两级折叠期间始终可见（计数不依赖点开）

#### Scenario: 入向反查按清单分表

- **WHEN** 模型里有一条 `App.Core → 本元素` 的关系声明 `apis = ["load"]`、一条 `App.Infra → 本元素` 的关系声明 `types = ["Session", "AgentInput"]`，而本元素的操作含 `load`、类型含 `Session`、透传含 `AgentInput`
- **THEN** `load` 的依赖角标为 1 且清单为 `App.Core`；`Session` 的依赖角标为 1 且清单为 `App.Infra`；`AgentInput` 的依赖角标同为 1 且清单为 `App.Infra`（透传键查 `types` 表，不是 `apis` 表）；三个名字的清单互不串表

#### Scenario: 同一个名字被多个元素声明时按元素去重

- **WHEN** 三个元素各自声明使用了同一个操作名
- **THEN** 该名字的角标为 3，展开后模块行恰 3 条、互不重复；同理同一元素重复写同名不产生第二条

#### Scenario: 零依赖的名字行

- **WHEN** 某个名字在 `relations` 的 `to === 本元素` 声明里零命中
- **THEN** 该名字行呈「无模块声明使用」（MUST NOT 写「依赖 0」），且该行不渲展开入口（零条模块清单不展开成空块）

#### Scenario: 模块行切聚焦且零取数

- **WHEN** 点开某名字的模块清单并点击其中一个模块行
- **THEN** 聚焦切换到该模块 FQN（右栏面板与左栏树同步换面）；模块行文本为相对本元素收窄的短名、`title` 为全 FQN；点击前后 `archi_module` / `archi_relation` / `archi_graph` 的调用计数均不变

#### Scenario: schema 不在盘与三组全空都只渲一行判读

- **WHEN** 分别聚焦一个 schema 不在盘的元素、与一个 schema 在盘但三组全空（留白 / 不可解析）的元素
- **THEN** 两次都只渲 `abstract` 一行（前者「接口未写…」、后者「接口面留白…」或「接口文件不可解析…」原文），零组、零徽章、零名字行；两态的渲染结构完全一致（MUST NOT 为其中一态另加图标 / 另加按钮 / 另加建议清单）

#### Scenario: 取数中与取数失败早退

- **WHEN** 载荷尚未回数（取数中）与载荷取数失败两种情形
- **THEN** 前者只渲「读取中」，后者只渲行内错误原文；两种情形都零组；取数失败不空白画布、不影响左栏三视图与 `CardHeader` 两态面板

#### Scenario: 越界态照报事实

- **WHEN** 聚焦一个 `api = none` 但 `<叶段>.schema.json` 在盘的元素
- **THEN** 分段照渲摘要与三组（不因 `api.status = none` 而渲「无接口面」也不整段隐藏）；越界本身由契约判据面报（`apiUnexpected`），分段不重复判定、不显示红字

#### Scenario: 范围边界（不渲签名 / 红字 / 入口组）

- **WHEN** 审查「公共面」分段在任一元素上的渲染产物与源码
- **THEN** 无签名 / 参数 / 字段 / 枚举取值文本；无判据红字与漂移标记（零 `apiFindings` 读取）；组恰三组、无「入口」组；组件内零 `commands.*` 调用、零 `useEffect`、零 `setInterval`

## Module Contract

### Component: `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| 分段主体 | 新增 | 纯展示 + 入向反查（`useMemo` 派生；零 effect、零 invoke、不需要 `root`）。入参 = 接口摘要载荷（可为 `null`）+ 取数中标志 + 行内错误 + 父级已取的 `relations` + 本元素 FQN + 聚焦回调 |
| 渲染四层 | 新增 | 摘要（`abstract` + `path` · `bytes` + `categories` 徽章）→ 三组（缺省折叠，标题带计数）→ 名字行（依赖角标 / 零依赖文案）→ 模块清单（短名 + `title` 全 FQN，点击 `onFocus`） |
| 早退四态 | 新增 | 取数中 / 行内错误 / `present === false` / 三组全空；后两态都只渲 `abstract` 一行，零新字面量判据 |
| 边界 | 新增 | 三组恒为 操作 / 类型 / 透传；不渲签名与字段、不渲判据红字、不出「入口」组、不显示透传目标元素 |

### Function: `packages/desktop/src/views/architecture/lib/surface-usage.ts`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| `surfaceUsage(relations, fqn)` | 新增 | 纯函数：过滤 `to === fqn` 的声明，按 `apis` / `types` 两张清单摊平成「名字 → 声明者 FQN 清单」；声明者去重、字典序；零 IO、零命令、确定性 |
| 归属 | 新增 | 与 `lib/fqn.ts` / `lib/marks.ts` 同级（派生单点面）；被 `api-panel.tsx` 真实消费，不触 knip 的「仅测试引用」红线 |

### Component: `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `TabsTrigger value="api"` | 改 | 文案「接口」→「公共面」；`value` 逐字保留 `"api"` |
| `TabsContent value="api"` | 改 | 「敬请期待」占位换 `<ApiPanel …>`（载荷取同一 `useArchiModule` 返回值、关系取 `inspector.relations`、聚焦回调取顶层 `setFocusOverride`）。**本行取代主基线 Module Contract 该文件行的「接口段占位」措辞**（同一文件、同一分段，旧措辞随本变更作废） |
| `ArchitectureNodeViews` 的解构面 | 改 | `inspector` 多取一个 `relations`（该字段已在 `InspectorInputs` 内，父级零改动） |
| `CardHeader` 两态 / 文档段三页签 / 关系图段 | 零改动 | 两态面板与文档段（`文档` / `接口契约` / `接口代码`）逐字不变；`NodeRelationGraph` 入参与调用面逐字不变 |

### Component: 零改动面

| 项 | 描述 |
|---|---|
| `components/dashboard/architecture-dashboard.tsx` | 零改动：`relations` 与 `setFocusOverride` 已在传给 `ArchitectureNode` 的 props 内，两栏布局、聚焦派生、选中边逻辑逐字不变 |
| `hooks/use-archi-module.ts` | 零改动：触发条件、组合键与返回形状逐字不变（新分段只多消费一次同一份载荷） |
| `hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-file-tree.ts` / `use-archi-api-check.ts` / `dashboard/use-archi-relation.ts` | 零改动：三触发纪律与返回形状逐字不变；本分段零新增取数 |
| `components/model-info.tsx` / `dashboard/relation-info.tsx` / `dashboard/element-tree.tsx` / `dashboard/file-tree.tsx` / `dashboard/contract-panel.tsx` | 零改动：面板段序、声明清单两组、树渲染与契约两轴逐字不变 |
| `lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts` | 零改动：短名 / 标记样式 / 标记派生逐字不变（`shortName` 被新分段复用，不改实现） |

### 测试增量

| 文件 | 断言 |
|---|---|
| `components/dashboard/api-panel.test.tsx`（新） | 早退四态（读取中 / 行内错误 / 不在盘 / 三组全空）；摘要含路径与字节数、每个 `categories` 形状一枚徽章；三组计数与缺省折叠（首屏零名字行）；点开组按载荷原序列名；角标与 `relations` 反查一致、零依赖文案；点名字展开模块清单（短名 + 全 FQN `title`）；点模块 `onFocus` 恰一次；透传键走 `types` 表；组件内零 `commands.*` 调用 |
| `components/architecture-panel.test.tsx` | 新增一条分段名断言（`getByRole('tab', { name: '公共面' })` 命中、`name: '接口'` 零命中、`value="api"` 未变）；既有文档段三文件页签与关系图段用例原样复跑 |
| `lib/surface-usage.test.ts`（新） | `relations` 为零 / `to` 零命中 / 同 `from` 重复写 / 同名跨 `apis` 与 `types` 两表 / 声明者去重与字典序五类边界；纯函数零 IO 断言（无 `commands` 引用） |
