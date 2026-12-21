## MODIFIED Requirements

### Requirement: 单一画布组件与两处挂载点

架构画布 SHALL 为**一个共享组件**（`ArchitecturePanel`，入参 `{ root, mode }`），在仓库内两处挂载，MUST NOT 为两处各写一套渲染：

| 挂载点 | 位置 | `root` | `mode` |
|---|---|---|---|
| A | `/architecture` 页面（侧栏「架构」入口） | 当前 workspace 主仓根 | `full` |
| B | change 详情页「架构」页签 | `detail.worktree`；归档 change 回落主仓根 | `incremental` |

- **观察根就是当前工作根**：命令签名 SHALL 一律显式带 `root`，MUST NOT 引入「当前选中 change」一类隐式上下文。change 侧的 `root` 派生口径 SHALL 与既有会话 `cwd` 口径同源（`detail.worktree`；归档 change 恒回落主仓根）。
- **显式取数**：画布取数 SHALL 只在三种触发下发起——组件挂载、`root` 变化、用户显式刷新；MUST NOT 引入目录监听（watch）或轮询（沿 `desktop-file-watch` 既有红线，本变更不得以任何形式偷加自动刷新）。**三触发纪律无开窗（本变更）**：原「边点击按需查询 `archi_relation`」的开窗随命令与 `RelationInfo` 退役一起作废——画布零按需查询通道，MUST NOT 以任何理由新增第四类触发。
- 画布区块 SHALL 为**两栏横向可调宽布局**（`ResizablePanelGroup`）：**左栏**为 `ResizablePanel`（`defaultSize={300}` / `minSize={200}`；面板内 base-ui `Tabs` 在**一个栏位内三种视图**间切换——缺省**元素树**（层级由 FQN 前缀派生）/ **文件树**（磁盘枚举 + 元素根归属标记）/ **契约视图**（生成物差异 + 契约判据两轴，见 `desktop-archi-contract-panel`）；三视图共用同一面板，栏宽可拖拽、MUST NOT 随视图切换变化）；**右栏**为 `ResizablePanel` 内的 `Card`——`CardHeader` 承载**元素信息面板** `ModelInfo`（测试挂钩沿用 `archi-drawer`；单一形态，不再有第二态），`CardContent` 承载**三个分段视图**（base-ui `Tabs`，声明序 **文档 / 公共面 / 关系图**，缺省「文档」；画布区挂 `data-testid="archi-canvas"`）：「文档」段按本元素 `api` 三路径（`contractPath` / `schemaPath` / `generatedPath`，仅非空项）逐条出文件页签并挂载 `FileViewerBlock`（正文经通用 `read_file` 自取）；「公共面」段承载本元素的接口清单四层渐进展开（摘要 / 组 / 名字 / 模块，见「公共面分段（接口清单的入向展开）」）；「关系图」段承载 xyflow 画布（节点 = 1-hop 分区成员与分区容器，边 = 切片叶子边修过的 relation；数据面见「画布数据面：子树切片与汇总组」）。xyflow 只在切到「关系图」分段时挂载（首屏零 ReactFlow 渲染）。左栏三种视图的完整契约分别归 `desktop-archi-file-tree`（文件 / 元素两视图、分段切换语义与缺省视图）与 `desktop-archi-contract-panel`（契约视图）；本能力只登记「左栏是画布区第一栏、其缺省视图为元素树且文件树不参与首屏」。
- 右栏「关系图」分段的画布缺省渲染 SHALL 只呈现**聚焦元素的 1-hop 分区**（直接子元素 + 入边汇总组 + 出边汇总组；数据取自 `archi_module` 的 `slice` / `rollup` 与 `detail.children`），聚焦切换 SHALL 由图内交互完成；全量铺开 MUST NOT 作为缺省形态（防大模型过载）。
- 直接子元素 SHALL 渲染在聚焦节点**区域内**：聚焦元素呈**卡片容器节点**（`type: 'focus'`，标题栏 + 内容区），子节点呈**圆节点**（`type: 'child'`，20×20），以 xyflow `parentId` + `extent: 'parent'` 挂在卡片下，在内容区内由力导向布局（d3-force）定位；卡片尺寸随子元素包围盒撑开；邻域入 / 出边成员分布在卡片左右两侧之外，MUST NOT 落进卡片区域。
- 邻域入边列 / 出边列 SHALL 各渲染为一个**虚线分区节点**（`type: 'zone'`）：入边分区标题「被以下模块引用」、出边分区标题「引用以下模块」；分区是节点集的成员（计入节点集、可响应点击），成员 = `rollup.incoming` / `rollup.outgoing` 的**汇总组**（每组的 `target` 一枚徽章节点，`type: 'sibling'`，160×36，经 `parentId` + `extent: 'parent'` 挂在对应分区下；同目标多条子边只出一枚徽章）；无成员的分区不渲。三分区（入边 / 聚焦 / 出边）SHALL 自左向右横排，按最高分区垂直居中。
- 直接子元素之间的依赖关系（两端皆为本聚焦元素的直接子元素，`detail.children` 的精确 FQN 集合）SHALL 以**直线边**（`type: 'insideDependency'`）呈现：沿两端圆节点圆心连线、按半径缩进首尾，目标端绘制箭头；该类边 MUST NOT 进入入 / 出边分区。聚焦卡片与直接子元素之间的边不属于邻域三桶，MUST NOT 渲染（层级不是关系）。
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
- **THEN** 取数只在挂载 / `root` 变化 / 显式刷新三处发起；源码无 watch 接入、无定时轮询、无 `archi_relation` 一类按需查询 invoke；磁盘外改模型时画布不自动变化（须用户刷新）

#### Scenario: 缺省 1-hop 分区

- **WHEN** 模型含数十元素、无元素被显式聚焦，且切到右栏「关系图」分段
- **THEN** 画布只渲染聚焦元素（缺省取根元素或首个顶层元素）及其 1-hop 分区（直接子元素圆节点 + 入 / 出边汇总组徽章）；全量图不铺开；数据取自 `archi_module` 的 `slice` / `rollup`（切片携带子树成员与跨界端点，用于解析成员数据与叶子边标记，不等于全量铺开）

#### Scenario: 直接子元素渲染在聚焦节点区域内

- **WHEN** 聚焦一个有直接子元素的元素
- **THEN** 该元素渲染为卡片容器节点（标题栏呈短名），直接子元素以圆节点挂在其下、由力导向布局排在卡片内容区内，卡片尺寸随子元素包围盒撑开；邻域入边 / 出边成员分布在卡片左右两侧之外，不出现在卡片区域内

#### Scenario: 入 / 出边虚线分区按汇总组出成员

- **WHEN** 聚焦一个同时有入边（`rollup.incoming`）与出边（`rollup.outgoing`）的元素，其中一个汇总组由三条子边贡献
- **THEN** 画布在入边列外围渲染虚线分区「被以下模块引用」、在出边列外围渲染虚线分区「引用以下模块」，两个分区都是节点集的成员并完整包住各自成员（成员经 `parentId` 挂在分区下）；三条子边贡献的那一组只出一枚徽章（组 `target` 短名）；三分区自左向右横排并按最高分区垂直居中；无成员的分区缺席

#### Scenario: 子元素依赖直线边

- **WHEN** 聚焦元素的两个直接子元素之间存在依赖关系
- **THEN** 该关系渲成 `insideDependency` 直线边：沿两端圆节点圆心连线、按半径缩进首尾并在目标端绘箭头；该边不进入入 / 出边分区

#### Scenario: 分段名换面且内部键与文档段页签不动

- **WHEN** 聚焦任一元素并审查右栏 `CardContent` 的三个分段
- **THEN** 分段名依次为「文档」「公共面」「关系图」（`getByRole('tab', { name: '公共面' })` 命中，`name: '接口'` 零命中）；第三个分段的 `Tabs` `value` 仍是 `"api"`；切到「文档」段后其文件页签仍为「文档」「接口契约」「接口代码」三枚，文案逐字未变

### Requirement: 漂移标记呈现契约（只认标记，不认判定）

画布 SHALL 接受一组**标记**并按标记渲染，标记的**产生**（何时算漂移、如何判定）MUST NOT 在本能力定义。**可呈现**的标记词汇 SHALL 为封闭集（边），且**边上的颜色通道**是标记的唯一视觉承载（豁免 `reason` 与 `kind` 清单在元素信息面板的豁免段以文本呈现）：

```
边标记   none         主色 var(--chart-2)（无标记）
         unfulfilled  var(--fail)（声明未兑现）
         crossKind    var(--warn)（跨 kind 向上，提示价值而非约束）
         exempt       var(--muted-foreground)（豁免；豁免段内呈现 reason 与 kinds）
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
- **标记生产源**：标记 SHALL 由漂移报告派生——检查报告（`archi_drift` 的 `errors` / `warnings` / `suppressed` 三段，见 desktop-archi-drift「报告结构与 status 五值」）经**取数侧纯函数**映射为**边**标记：`errors[]` 与 `warnings[]` 中 `kind = unfulfilledDeclaration` 的 `(from, to)` → 该边 `unfulfilled`；**`suppressed[]` 条目不按 `kind` 过滤**——**成对锚点条目**（`from` / `to` 皆非 null）按 `(from, to)` → 该边 `exempt`；**单元素锚点条目**（`element` 有值、`from` / `to` 为 null）无对应边，MUST 跳过（不标任何边、不崩溃；节点标记不呈现仍成立，其留痕只在报告的 `suppressed[]` 与 agent 视图可查）。映射 MUST 只读报告、MUST NOT 重算归属或判定（判定在 `desktop-archi-drift`）；MUST NOT 派生节点标记——节点标记不呈现，画布节点与元素树只呈短名。**`marks.ts` 的拆分**：`edgeVisual(mark)` 只返回颜色、`granularityDash(relation)` 只返回虚线；`EdgeMark` 四值词汇逐字不变。**两挂载点 SHALL 同源取数、不再按模式分流**：挂载点 A（`/architecture`）与挂载点 B（change 详情）都取**同一形态的全仓报告**（观察根：A = 主仓根、B = `detail.worktree`，归档 change 回落主仓根）——模式轴已退役，MUST NOT 出现第二套标记派生，也 MUST NOT 再按 `mode` 字段分支。
- **喂切片（本变更）**：`driftMarks(report, graph)` 的图入参 SHALL 改为 `archi_module` 返回的 `slice`（与 `ArchiGraph` 同形 `{ elements, relations, diagnostics: [] }`，键同叶子 `(from, to)`）；函数本体零改动，唯一例外是 **`suppressed` 同键多条由覆盖写改 `\n` 拼接**（叶级 `reason` 为裸文本、多条以 `\n` 相连，替代 `exempt.set(key, entry.reason)` 的覆盖语义）。
- **组 mark 取组内最严重（严重度序单点）**：`lib/marks.ts` 一侧 SHALL 定义严重度序单点——`unfulfilled > crossKind > exempt > none`，按 `EdgeMark` 词表**全四值**定义（`crossKind` 当前无生产者，MUST NOT 按现有两值裁剪）；汇总组的 `mark` = 各贡献子边（切片叶子边经 `driftMarks` 后的标记）中最严重者；组的 `reason` = 各贡献子边 `[<from> -> <to>]\n <reason>\n` 拼接（同 description 句式；无 reason 的子边不占行）。组级派生是取数侧纯函数，与「组 mark 取最严重」同一取数面。

#### Scenario: 标记驱动颜色、声明形态驱动线形

- **WHEN** 图数据中某边标记为 `unfulfilled`、另一条为 `crossKind`、另一条为 `exempt`（三条均 `apis` 非空），另有一条纯 `types` 的 `none` 边
- **THEN** 前三条分别呈 `var(--fail)` / `var(--warn)` / `var(--muted-foreground)` 的**实线**（`apis` 非空）；`exempt` 边的 reason 在元素信息面板豁免段呈现；纯 `types` 的 `none` 边呈主色**虚线** `6 4`；MUST NOT 出现「灰虚线」「橙虚线」两类旧样式

#### Scenario: 未知标记退化不崩

- **WHEN** 图数据中出现词汇外的边标记值
- **THEN** 该边按中性颜色渲染，线形仍按声明粒度（`apis` 非空实线 / 纯 `types` 虚线）；画布不崩溃、不空白

#### Scenario: 零报告或零漂移零标记

- **WHEN** 检查报告状态为 `clean` / `skipped` / `noChanges`，或取数失败
- **THEN** 全部边取 `none` 颜色（主色）；纯 `types` 边仍为虚线、`apis` 非空边仍为实线；画布不空白、不报错、不重复取数；取数失败另呈一行内提示（图照常渲染）

#### Scenario: 标记生产不派生节点标记

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`
- **THEN** 该边呈 `var(--fail)` 色（`apis` 非空时实线，纯 `types` 时虚线），而 `from` 节点与元素树对应条目只呈短名、无状态点——节点标记词汇仅由 DTO 的 `mark` 字段承载并纳入词汇对拍，本能力 MUST NOT 呈现节点级标记

#### Scenario: 报告驱动标记（两段都读）且喂切片

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`（`App.Billing` → `App.Auth`）、一条 `warnings[].kind = unfulfilledDeclaration`（元素无代码，`App.Legacy` → `App.Auth`）与一条 `suppressed[]` 成对锚点条目（`from = App.Billing`、`to = App.Legacy`、`kind = undeclaredDependency`，reason 在位），并把 `archi_module` 的 `slice` 喂给 `driftMarks`
- **THEN** 三条边分别呈 `var(--fail)` / `var(--fail)` / `var(--muted-foreground)`（示例三条 `apis` 非空 ⇒ 均实线）；`exempt` 边的 reason 在元素信息面板豁免段呈现；报告未提及的边取 `none` 主色；取数函数 MUST NOT 读 `observations` 键；喂 `slice` 与喂同源整图的结果逐边相等

#### Scenario: 单元素锚点 suppressed 条目不标边

- **WHEN** 检查报告 `suppressed[]` 只含单元素锚点条目（`element = "App.Ghost"`、`from = null`、`to = null`、`kind = apiWithoutPath`，reason 在位）
- **THEN** 全部边取 `none` 颜色（不标 `exempt`）、画布不崩溃；该条目留痕只在报告的 `suppressed[]` 与 agent 视图可查（节点标记仍不呈现）

#### Scenario: 同键多条 suppressed 的叶级 reason 拼接

- **WHEN** 报告 `suppressed[]` 对同一 `(from, to)` 有两条成对锚点条目（`kind` 分别为 `undeclaredDependency` 与 `unusedDeclaration`，reason 各一）
- **THEN** 该边只标一次 `exempt`，`reason` 逐字为 `<reason1>\n<reason2>`（模型报告出现序、不覆盖）；元素信息面板豁免段按此 `\n` 折行呈现

#### Scenario: 组 mark 取最严重且按四值词表

- **WHEN** 一个汇总组由三条子边贡献，经切片跑 `driftMarks` 后的标记分别为 `none` / `exempt` / `unfulfilled`
- **THEN** 组 `mark` = `unfulfilled`；严重度序单点在 `lib/marks.ts` 且含全部四值 `unfulfilled > crossKind > exempt > none`（`crossKind` 虽无生产者仍在序中，有单测锚定）；组 `reason` 仅拼接带 reason（exempt）的子边，格式 `[<from> -> <to>]\n <reason>\n`

### Requirement: 元素信息面板内容与本期边界

元素信息面板（`ModelInfo`，位于右栏 `CardHeader`；测试挂钩沿用 `data-testid="archi-drawer"`）SHALL 呈现四类信息：① 元素概览（FQN / 摘要 / `kind` 徽标 / 源码路径逐条，无源码时呈「（未配置）」占位；`modelFile` / `modelLine` 仅数据面，MUST NOT 在概览呈现）；② **入口文档单条**（仅 `api = none` 元素且 `doc` 非空时呈现，值为 `ArchiModuleDetail.doc` 的路径串，经 `FileViewerDrawer` + 通用 `read_file` 打开；`api = declared` 元素不渲本段——其入口文档由右栏「文档」分段的契约页签承担，**MUST NOT 出现两条入口文档**）；③ 契约段（仅本元素判据 + 「本元素无漂移」空态；三路径面归右栏「文档」分段，见 `desktop-archi-contract-panel`「元素信息面板契约段」）；④ **豁免段**（`ExemptSection`：呈现与元素相关（`from` 或 `to` 命中）的 `exempt` 边行；行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`——`kinds` 由 `ModelInfo` 新增入参 `exemptKinds`（`Map<from->to, kind[]>`，源自 `report.suppressed` 成对条目聚合，随同一份漂移报告到场、零新 invoke）按 `(from, to)` 查出，**查不到 kinds 时省去括号**（`{from} → {to}：已豁免：{reason}`）；`reason` 为裸文本——同 `(from, to)` 多条 suppressed 以 `\n` 拼接，既有 `break-all` 自然折行；前缀 `[from -> to]` **只给组级**（叶级行自己已写 `{from} → {to}`，MUST NOT 重复前缀）；testid `archi-exempt-reason` 沿用；无豁免整段隐藏）。

以下内容 MUST NOT 在本能力出现（防"半成品字段"；漂移判定的消费面止于边 / 节点标记，面板不承载报告细节）：

- 「相邻报告」区块（最近一次检查的 errors / warnings）——本期面板零该区块、零占位框；
- 漂移统计 / 门禁结论 / 豁免 reason 编辑入口；
- **`docs` 关联列表与其中的 ADR 条目**——`docs` 三源关联（含 `kind = "adr"` 的 `text` 源）已随 `desktop-archi-module-docs` 整体退役；面板 MUST NOT 保留文档列表位、MUST NOT 保留「按强度序」排序语义、MUST NOT 保留 ADR 正文按需展开的交互（ADR 改经入口文档内链接 / 左栏文件树 / 通用文件搜索抵达）。

`doc` 的路径取数 SHALL 与契约路径同一通路（通用 `read_file`，绝对路径入参）：本能力 MUST NOT 新增专用文档读取命令、MUST NOT 使该通路成为任意文件读取面的**新**风险点——`read_file` 本来就是通用绝对路径读面，本变更只是把「点开一个模型声明的路径」这一个动作接到它上面。

#### Scenario: 概览呈现元素事实

- **WHEN** 打开某元素信息面板
- **THEN** 呈现 FQN、摘要（`null` 时不占文案）、`kind` 徽标与源码路径逐条；`path` 为空时呈「（未配置）」；声明位置（`modelFile:line`）MUST NOT 在概览呈现（仅经 `archi_module` 数据面供 agent 定位）

#### Scenario: api = none 元素的入口文档单条

- **WHEN** 聚焦一个 `api = none` 且 `doc` 非空的元素打开元素信息面板
- **THEN** 面板内呈一条「入口文档」行，点「查看」经 `read_file` 打开该路径；同一面板内零文档列表、零 ADR 条目

#### Scenario: declared 元素只有契约段一条入口文档

- **WHEN** 聚焦契约在案的元素（如 `Backend.Infra.ArchiRuntime`）打开元素信息面板
- **THEN** 入口文档只出现在右栏「文档」分段的契约页签（`api.contractPath`）；元素信息面板内 MUST NOT 出现入口文档行（`doc` 为 `null`）；面板段序为「概览 → 契约 → 入口文档 → 豁免」，`declared` 与 `api = none` 未声明 `doc` 时「入口文档」段整段不渲染

#### Scenario: 空态可辨

- **WHEN** 聚焦 `api = none` 且未声明 `doc` 的元素
- **THEN** 「入口文档」段呈一条空态文案（「无入口文档」，testid 随字段面更名）；不报错、不显示失效路径、不产生额外 invoke

#### Scenario: 豁免段行文案带 kinds 且查不到时省括号

- **WHEN** 聚焦某元素，其入边在报告 `suppressed[]` 有成对锚点条目（`kind` 含 `unfulfilledDeclaration` 与 `unusedDeclaration`，reason 在位），且 `exemptKinds` 中该 `(from, to)` 有对应 kind 清单；另造一条 `exemptKinds` 无对应项（查不到 kinds）的豁免边
- **THEN** 前一行文案为 `{from} → {to}：已豁免（unfulfilledDeclaration / unusedDeclaration）：{reason}`（kind 去重、模型出现序）；后一行省去括号为 `{from} → {to}：已豁免：{reason}`；`reason` 内多条 suppression 以 `\n` 拼接渲染（同一行内自然折行，不重复 `[from -> to]` 前缀）；`exemptKinds` 经 `ModelInfo` 入参传入、零新增 invoke

#### Scenario: 本期无相邻报告区块

- **WHEN** 审查元素信息面板渲染产物
- **THEN** 无「相邻报告」区块、无 `errors` / `warnings` 计数字段、无空占位框

### Requirement: 公共面分段（接口清单的入向展开）

右栏「公共面」分段 SHALL 把本元素的**接口清单**按 class → function → type → reexport 四组常显分组，并在组内按依赖数倒序排列；每条目显示名称与依赖数量，点击条目 SHALL 打开详情抽屉（三页签：属性 / 签名、类型代码、被引用）。清单数据 MUST 全部来自画布已在手的两份载荷（右栏 `useArchiModule` 的 `assets.interface` 与父级已取的 `rollup`——`rollup.incoming` 承载入向声明）；抽屉内的 schema 原文与生成物原文 SHALL 经既有通用 `read_file` 按需读取（页签激活才发一次 invoke，MUST NOT 新增专用命令、MUST NOT 引入新取数 hook）。「公共面」的语义 SHALL 与规格对 schema 资产的定位同源（**这条边跨过去时接触面长什么样**），即「本模块对外暴露的接口集合」。

- **四组 = 接口键名的四类**：**class**（`classes`，带 `x-class` 的顶层内联与 `$defs` 条目）/ **function**（`ops`，`properties` 里带 `x-function` 的键 **∪ op reexport 键**——带外部 op 指针的 `properties` 键，`dto::interface_asset` 按共享 predicate `is_op_reexport` 同表收集；条目的 `kind` 列 / `KIND_LABELS` 同为 function）/ **type**（`types`，`$defs` 的非透传键剔掉 class 与透传）/ **reexport**（`reexports`，`$defs` 的透传键）。组序 SHALL 为 class → function → type → reexport；某组为空则整组不渲（MUST NOT 渲「0 个」的空组，也 MUST NOT 为某组补占位行）。
- **第一层不折叠**：分组标题带计数并直接渲染组内全部条目行；组内按依赖数倒序（同数按名字字典序）；每行 SHALL 显示名称与「引用 N」（与被引用清单同源）。**再导出徽章（本变更）**：当 `N = 0` 且该名字在 `assets.interface.reexportedAs` 有别名时，行 MUST 改呈再导出徽章（`再导出 → <element>.<alias>`）而非裸「引用 0」——0 引用不等于无人使用，别名指到导出方（零新增取数：`reexportedAs` 随同一份 `assets.interface` 载荷到场）。
- **依赖方向恒为入向（本变更换入参）**：依赖数 SHALL 由汇总组反查得出——取 `rollup.incoming` 的每一组（组 `target` 即声明者），**按名字同时合并组的 `apis` 与 `types` 并集**（消费侧种类决定名字落哪张清单，与目标符号在接口资产里的组别无关；同一个 op 名可能被不同关系声明进 `types`，类型名同理）。计数 SHALL 为去重后的声明者元素数（组数），MUST NOT 计关系条数。反查 MUST NOT 读 schema 里的 `$ref`：`$ref` 是接口内部的引用关系，**任何 `$ref` 都不等同于模块依赖声明**（`reexportedAs` 是展示 / 导航事实，MUST NOT 被读成依赖声明或改计入向计数）。
- **反查 SHALL 单点**：名字 → 声明者清单的映射 SHALL 由一个零 IO 纯函数给出（`rollup.incoming` 汇总组 + 按组内 `apis` / `types` 并集摊平，零命令、确定性序 = 声明者 FQN 字典序、同名跨两张清单不串表）；组件 MUST NOT 内联第二份过滤逻辑，也 MUST NOT 让「计数」与「列清单」走两套取法。`surface-usage.ts` 不合并别名调用方、不做有效被引用不动点（`surface-items.ts` 的分组 / 排序逻辑不变）。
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
- **THEN** `load` 的依赖数为 1 且被引用清单为 `App.Core`；`Session` 的依赖数为 1 且清单为 `App.Infra`；`AgentInput` 的依赖数为 1 且清单为 `App.Infra`（名字跨两张清单合并查找；输入为 `rollup.incoming` 的汇总组，组 `target` 即声明者）

#### Scenario: 同一个名字被多个元素声明时按元素去重

- **WHEN** 三个元素各自声明使用了同一个名字
- **THEN** 该名字的依赖数为 3，抽屉被引用清单恰 3 条、互不重复；同一元素重复写同名不产生第二条

#### Scenario: 零依赖的名字行

- **WHEN** 某个名字在 `rollup.incoming` 的组内并集里零命中，且其 `reexportedAs` 为空
- **THEN** 该行引用徽章为「引用 0」；抽屉被引用页签呈「无模块声明使用」

#### Scenario: 依赖行切聚焦且零取数

- **WHEN** 打开抽屉被引用页签并点击其中一个模块行
- **THEN** 聚焦切换到该模块 FQN（右栏面板与左栏树同步换面）；模块行文本为相对本元素收窄的短名、`title` 为全 FQN；点击前后 `archi_module` / `archi_graph` 的调用计数均不变（`archi_relation` 命令已退役、零命中）

#### Scenario: schema 不在盘与四组全空都只渲一行判读

- **WHEN** 分别聚焦一个 schema 不在盘的元素、与一个 schema 在盘但四组全空（留白 / 不可解析）的元素
- **THEN** 两次都只渲 `abstract` 一行（前者「接口未写…」、后者「接口面留白…」或「接口文件不可解析…」原文），零组、零徽章、零条目行；两态的渲染结构完全一致

#### Scenario: 取数中与取数失败早退

- **WHEN** 载荷尚未回数（取数中）与载荷取数失败两种情形
- **THEN** 前者只渲「读取中」，后者只渲行内错误原文；两种情形都零组；取数失败不空白画布、不影响左栏三视图与 `CardHeader` 元素信息面板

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
- **THEN** 页签呈 `无直接引用；经 Backend.Core.Orchestration.ask_validate 再导出`；点击触发一次聚焦切换到 `Backend.Core.Orchestration`（与依赖行同一语义）；点击前后 `archi_module` / `archi_graph` 调用计数不变（`archi_relation` 命令已退役、零命中）

#### Scenario: function-ref 顺 $ref 读子 schema 显签名

- **WHEN** 点击一个 `properties.<name> = { "$ref": "…/Orchestration/Ask.schema.json#/properties/validate" }` 的条目，且目标 schema 在盘、`properties.validate` 带 `x-function`；再构造目标不在盘 / `x-function` 缺席的一例
- **THEN** 第一例属性 / 签名页签呈目标 op 的入参 / 返回（`FunctionBlock`，与子 op 的 `x-function` 逐项一致）并附一行 `透传自 <target>`；第二例降级显示 `透传引用 <target>`（不空白、不崩溃）；两例的读盘都只在页签激活时经 `useFileText` 发一次，`path = null` 时零 invoke

## ADDED Requirements

### Requirement: 画布数据面：子树切片与汇总组

画布的关系图数据 SHALL 取自 `archi_module` 返回的 `ArchiModulePage`（`slice` / `rollup`）与 `detail.children`，MUST NOT 由前端从全量 `archi_graph` 再切邻域：

- **删两套旧派生**：`use-relation-graph.ts` 的 `toNeighborhood` 与 `isChildFqn` 手写正则 SHALL 删除（`focus.replace('.', '\\.')` 只转义首个 `.` 的误配根除）；1-hop 分区 SHALL 由 `detail.children` 的**精确 FQN 集合**与 `slice.relations` 派生（children = `detail.children`；inside = 两端皆在 children 集合的 `slice.relations`）。
- **成员 = 汇总组**：入 / 出边分区成员 SHALL 为 `rollup.incoming` / `rollup.outgoing` 的汇总组（每组 `target` 一枚徽章节点，不是每条子边一枚）；组的 `apis` / `types`（组内并集，底层算好）→ 线形（纯 `types` 虚线）、力导向权重（并入既有 `weight = apis.length + types.length * TYPES_WEIGHT + 1`）、hover 标签；组的 `mark` = 组内最严重、组的 `reason` = 贡献子边 `[from -> to]\n <reason>\n` 拼接（见「漂移标记呈现契约（只认标记，不认判定）」）。
- **`driftMarks` 喂切片**：`driftMarks(report, slice)` 直接吃切片（同形 `{elements, relations, diagnostics: []}`、键同叶子 `(from, to)`）；函数本体的派生逻辑零改动（仅 `suppressed` 同键多条改 `\n` 拼接）。
- **`surfaceUsage` 喂汇总**：公共面分段的反查输入换为 `rollup.incoming` 汇总组（组粒度；组内并集 `apis` / `types` 按声明者去重）——「图上看到的组即计数单位」，与关系图一致。
- **零新增 invoke**：`slice` / `rollup` 随同一份 `useArchiModule`（`archi_module`）载荷到场；每聚焦切换 `archi_module` 仍恰两次（`ModelInfo` 与右栏视图各一次，同一 hook / 同一载荷）；`archi_relation` 零调用（命令已退役）。

#### Scenario: 分区派生零正则

- **WHEN** 聚焦三段 FQN 元素（如 `Backend.Core.Archi`）并审查 `use-relation-graph.ts`
- **THEN** children 来自 `detail.children` 精确 FQN 集合（不再由 FQN 前缀正则派生）；`toNeighborhood` / `isChildFqn` / 以 `focus` 拼的 `RegExp` 零命中；`B.C` 被当通配符的旧误配不再可能发生

#### Scenario: 分区成员为汇总组且取组并集

- **WHEN** 聚焦元素有一组入向依赖由三条子边贡献（组内 `apis` 并集含一个值依赖名、`types` 并集含一个类型名）
- **THEN** 入边分区只出该 `target` 一枚徽章（不是三枚）；徽章线形按组内 `types` 非空且 `apis` 空判虚线（否则实线）、权重用组并集长度、hover 标签显示组并集名；组 `mark` = 组内最严重、组 `reason` 为贡献子边拼接串

#### Scenario: driftMarks 喂切片结果与喂整图逐边相等

- **WHEN** 对同一份报告分别把 `archi_module.slice` 与同源整图喂给 `driftMarks`
- **THEN** 切片中每条叶子的 `mark` / `reason` 与整图对应边逐字相等（键同 `(from, to)`）；切片外元素不出现在返回图

#### Scenario: surfaceUsage 组粒度

- **WHEN** 入向有两个汇总组（其中一组的 `apis` 并集含名字 `X` 且在两条子边里都出现）
- **THEN** 名字 `X` 的依赖数为 2 组（组内并集去重计一次、按组目标去重）；同一组内重复出现的同名不抬数；本仓 `Desktop.Components.Standard` 入向由 0 变 12 组（schema 留白，眼前无渲染差）、`Desktop.Components.Agent` 7 → 7 不变

#### Scenario: 零新增 invoke 与 archi_module 恰两次

- **WHEN** 切换聚焦元素并统计 invoke
- **THEN** `archi_module` 恰两次（`ModelInfo` 与右栏视图各一次）；`archi_graph` / `archi_drift` 按既有三触发各一次；`archi_relation` 零调用

## REMOVED Requirements

### Requirement: 关系信息面板（RelationInfo）与边点击

**Reason**: 点边详情依赖 IPC 命令 `archi_relation(root, from, to)` 的独立按需取数（同一事实的第二获取面，其 `mark` / `reason` 恒 `None`）；本变更把邻域收成单一领域原语（`subtree_slice` / `subtree_rollup`），IPC `archi_module` 就地返回 `slice` + `rollup`，边标记与豁免信息改由切片叶子边上的 `driftMarks` 与 `ModelInfo.ExemptSection`（`exemptKinds` 改接线）承担；`archi_relation` 命令与 `ArchiRelationDetail` 退役后关系态面板无数据源，整条能力（面板八段 / 四空态 / 边点击态切换 / 三触发唯一开窗）随之下线。

**Migration**: 画布边不再可点（`onEdgeClick` / 选中边态 / `Selection` 装配移除）；`components/dashboard/relation-info.tsx` 与 `use-archi-relation.ts`（含其测试）整件删除；边标记与豁免信息由 `driftMarks(report, slice)` + `ModelInfo.ExemptSection`（`exemptKinds` 经 `ModelInfo` 入参传入，行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`）承接；需要边事实下钻（`used` / 两桶 / `occurrences`）的场景改走 agent 工具 `archi_trace(edge)`（`edge_facts` 单点保留）；「按需查询不计入三触发」的开窗条款随本条一并作废，画布回归零开窗三触发纪律。

## Module Contract

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `src/views/architecture/components/architecture-panel.tsx`（`Desktop.Views.Architecture`） | 薄壳与取数分发 | 保留 `exemptKinds` 构造（`report.suppressed` 成对条目按 `from->to` 聚合，零新 invoke）并透传；不引入按需查询；三触发纪律无开窗 |
| `src/views/architecture/components/dashboard/architecture-dashboard.tsx`（`Desktop.Views.Architecture`） | 两栏布局与交互态 | 删 `RelationSelection` / `relationOf` / `selectionOf` / `selectedEdge` / `useArchiRelation`；`exemptKinds` 进 `inspector`；聚焦 / `treeMode` / `root` 变化语义零改动 |
| `src/views/architecture/components/dashboard/architecture-node.tsx`（`Desktop.Views.Architecture`） | 右栏面板 + 分段视图 | `InspectorInputs` 去 `selection` / `onRetry`、加 `exemptKinds`；`CardHeader` 恒 `ModelInfo`（两态塌缩）；同一 `useArchiModule`（`ArchiModulePage`）载荷供文档 / 公共面 / 关系图三分段 |
| `src/views/architecture/components/graph/use-relation-graph.ts`（`Desktop.Views.Architecture`） | 邻域布局（纯布局，零 IO） | 删 `toNeighborhood` 与 `isChildFqn` 正则；吃 `slice` + `detail.children`，分区成员取 `rollup` 汇总组；组的 `apis` / `types` 并集进线形 / 权重 / hover；结果按 `(page 切片, focus)` 缓存 |
| `src/views/architecture/components/graph/node-relation-graph.tsx`（`Desktop.Views.Architecture`） | xyflow 画布 | 边数据换切片叶子边（`curve` / `insideDependency` 类型与几何不变）；徽章节点按汇总组出（同目标一条）；删 `onEdgeClick` 接线；testid `archi-canvas-node` 不变 |
| `src/views/architecture/components/dashboard/relation-info.tsx` / `use-archi-relation.ts`（`Desktop.Views.Architecture`） | 退役删除 | 整件删除（含面板八段 / 四空态 / 按需取数 hook） |
| `src/views/architecture/components/model-info.tsx`（`Desktop.Views.Architecture`） | 元素信息面板 | `ElementDrawerProps` 加 `exemptKinds`；`ExemptSection` 行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（查不到 kinds 省括号、`\n` 折行、testid `archi-exempt-reason` 沿用）；概览 / 契约段 / 入口文档段逐字不变 |
| `src/views/architecture/lib/drift-marks.ts`（`Desktop.Views.Architecture`） | 报告 → 边标记纯函数 | 喂切片（同形、叶子键）；`suppressed` 同 `(from,to)` 多条由覆盖写改 `\n` 拼接；`errors` ∪ `warnings` 的 `unfulfilledDeclaration` 派生逐字不变；组级 mark / reason 聚合在取数侧纯函数 |
| `src/views/architecture/lib/marks.ts`（`Desktop.Views.Architecture`） | 标记 → 样式映射（边） | 严重度序单点 `unfulfilled > crossKind > exempt > none`（四值全定义，`crossKind` 无生产者不得裁剪）；`edgeVisual` / `granularityDash` 逐字不变 |
| `src/views/architecture/lib/surface-usage.ts`（`Desktop.Views.Architecture`） | 入向反查单点 | 入参换 `rollup.incoming` 汇总组（组粒度：组目标 = 声明者，组内 `apis` / `types` 并集摊平；声明者去重、字典序）；不合并别名调用方、不做有效被引用不动点 |
| `src/views/architecture/hooks/use-archi-module.ts`（`Desktop.Views.Architecture`） | 取数 hook | 返回类型换 `ArchiModulePage`（`detail` / `slice` / `rollup`）；触发条件与组合键零改动；每聚焦恰两次 |
