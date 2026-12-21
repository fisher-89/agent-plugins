# desktop-archi-canvas Specification

## Purpose

定义架构画布的渲染契约：单一共享组件在两处挂载（`/architecture` 全量只读 / change 详情「架构」页签增量可生成契约产物）、结构错的停摆态（全或无）、漂移标记呈现契约（只认标记不认判定，标记由漂移报告经取数侧纯函数派生）、`full` 与 `incremental` 的能力差异、元素信息面板与本期边界。判定本身不在本能力：扫描 / 定级 / 报告结构见 `desktop-archi-drift`。

## Requirements

### Requirement: 单一画布组件与两处挂载点

架构画布 SHALL 为**一个共享组件**（`ArchitecturePanel`，入参 `{ root, mode }`），在仓库内两处挂载，MUST NOT 为两处各写一套渲染：

| 挂载点 | 位置 | `root` | `mode` |
|---|---|---|---|
| A | `/architecture` 页面（侧栏「架构」入口） | 当前 workspace 主仓根 | `full` |
| B | change 详情页「架构」页签 | `detail.worktree`；归档 change 回落主仓根 | `incremental` |

- **观察根就是当前工作根**：命令签名 SHALL 一律显式带 `root`，MUST NOT 引入「当前选中 change」一类隐式上下文。change 侧的 `root` 派生口径 SHALL 与既有会话 `cwd` 口径同源（`detail.worktree`；归档 change 恒回落主仓根）。
- **显式取数**：画布取数 SHALL 只在三种触发下发起——组件挂载、`root` 变化、用户显式刷新；MUST NOT 引入目录监听（watch）或轮询（沿 `desktop-file-watch` 既有红线，本变更不得以任何形式偷加自动刷新）。**三触发纪律无开窗（本变更）**：原「边点击按需查询 `archi_relation`」的开窗随命令与 `RelationInfo` 退役一起作废——画布零按需查询通道，MUST NOT 以任何理由新增第四类触发。
- 画布区块 SHALL 为**两栏横向可调宽布局**（`ResizablePanelGroup`）：**左栏**为 `ResizablePanel`（`defaultSize={300}` / `minSize={200}`；面板内 base-ui `Tabs` 在**一个栏位内三种视图**间切换——缺省**元素树**（层级由 FQN 前缀派生）/ **文件树**（磁盘枚举 + 元素根归属标记）/ **契约视图**（生成物差异 + 契约判据两轴，见 `desktop-archi-contract-panel`）；三视图共用同一面板，栏宽可拖拽、MUST NOT 随视图切换变化）；**右栏**为 `ResizablePanel` 内的 `Card`——`CardHeader` 承载**元素信息面板** `ModelInfo`（测试挂钩沿用 `archi-drawer`；单一形态，不再有第二态），`CardContent` 承载**四个分段视图**（base-ui `Tabs`，声明序 **文档 / 公共面 / 关系图 / 警告**，缺省「文档」；画布区挂 `data-testid="archi-canvas"`）：「文档」段按本元素 `api` 三路径（`contractPath` / `schemaPath` / `generatedPath`，仅非空项）逐条出文件页签并挂载 `FileViewerBlock`（正文经通用 `read_file` 自取）；「公共面」段承载本元素的接口清单四层渐进展开（摘要 / 组 / 名字 / 模块，见「公共面分段（接口清单的入向展开）」）；「关系图」段承载 xyflow 画布（节点 = 1-hop 分区成员与分区容器，边 = 切片叶子边修过的 relation；数据面见「画布数据面：子树切片与汇总组」）；「警告」段承载本元素的**检查异常**（`apiFindings` 按 `element === fqn` 过滤）与**屏蔽的异常**（`exempt` 边行，见「元素信息面板内容与本期边界」）。xyflow 只在切到「关系图」分段时挂载（首屏零 ReactFlow 渲染）。左栏三种视图的完整契约分别归 `desktop-archi-file-tree`（文件 / 元素两视图、分段切换语义与缺省视图）与 `desktop-archi-contract-panel`（契约视图）；本能力只登记「左栏是画布区第一栏、其缺省视图为元素树且文件树不参与首屏」。
- 右栏「关系图」分段的画布缺省渲染 SHALL 只呈现**聚焦元素的 1-hop 分区**（直接子元素 + 入边汇总组 + 出边汇总组；数据取自 `archi_module` 的 `slice` / `rollup` 与 `detail.children`），聚焦切换 SHALL 由图内交互完成；全量铺开 MUST NOT 作为缺省形态（防大模型过载）。
- 直接子元素 SHALL 渲染在聚焦节点**区域内**：聚焦元素呈**卡片容器节点**（`type: 'focus'`，标题栏 + 内容区），子节点呈**圆节点**（`type: 'child'`，20×20），以 xyflow `parentId` + `extent: 'parent'` 挂在卡片下，在内容区内由力导向布局（d3-force）定位；卡片尺寸随子元素包围盒撑开；邻域入 / 出边成员分布在卡片左右两侧之外，MUST NOT 落进卡片区域。
- 邻域入边列 / 出边列 SHALL 各渲染为一个**虚线分区节点**（`type: 'zone'`）：入边分区标题「被以下模块引用」、出边分区标题「引用以下模块」；分区是节点集的成员（计入节点集、可响应点击），成员 = `rollup.incoming` / `rollup.outgoing` 的**汇总组**（每组的 `target` 一枚徽章节点，`type: 'sibling'`，160×36，经 `parentId` + `extent: 'parent'` 挂在对应分区下；同目标多条子边只出一枚徽章）；无成员的分区不渲。三分区（入边 / 聚焦 / 出边）SHALL 自左向右横排，按最高分区垂直居中。
- 直接子元素之间的依赖关系（两端皆为本聚焦元素的直接子元素，`detail.children` 的精确 FQN 集合）SHALL 以**直线边**（`type: 'insideDependency'`）呈现：沿两端圆节点圆心连线、按半径缩进首尾，目标端绘制箭头；该类边 MUST NOT 进入入 / 出边分区。聚焦卡片与直接子元素之间的边不属于邻域三桶，MUST NOT 渲染（层级不是关系）。
- 测试挂钩 SHALL 用 data-testid，MUST NOT 以样式类名作查询挂钩（沿 `desktop-standard-components` 既有纪律）。四类节点视图（卡片 / 圆 / 徽章 / 分区）均挂 `data-testid="archi-canvas-node"`。
- **分段名与内部键分离（本变更）**：第三个分段的中文名 SHALL 为「公共面」，其 `Tabs` `value` SHALL 保留 `"api"`（该键不出线、不被任何断言消费，改名只发生在文案面）；文档段内的文件页签（`文档` / `接口契约` / `接口代码`）MUST NOT 随分段改名而变化——本条的**目的正是让两级不再同名**（改名前同一 `CardContent` 内两级都叫「接口」），MUST NOT 顺带重命名文档段的任何页签或正文。

#### Scenario: 两处挂载点共用同一组件

- **WHEN** 分别打开 `/architecture` 与某 active change 详情的「架构」页签
- **THEN** 两处呈现同一组件（可调宽左栏面板 / 右栏元素信息与四分段视图齐备，左栏分段控件三视图齐备）；A 的 `root` 为主仓根，B 的 `root` 为该 change 的 `detail.worktree`；两处左栏缺省均为**元素树**，两处首屏 `archi_file_tree` 调用数均为 0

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

- **WHEN** 聚焦任一元素并审查右栏 `CardContent` 的四个分段
- **THEN** 分段名依次为「文档」「公共面」「关系图」「警告」（`getByRole('tab', { name: '公共面' })` / `name: '警告'` 命中，`name: '接口'` 零命中）；第三个分段的 `Tabs` `value` 仍是 `"api"`；切到「文档」段后其文件页签仍为「文档」「接口契约」「接口代码」三枚，文案逐字未变

### Requirement: 结构错的停摆态（全或无）

模型有**任何**结构错时，画布 SHALL 停摆：不渲染残缺图、不渲染左栏树（文件树与元素树均不挂载）、不降级样式、不留幽灵位置；图形区域 SHALL 改为显示错误面板，逐条列出结构错（`kind` + `message` + `file:line`）并提示「修好后再看」。停摆态下画布数据 SHALL 为零图数据（`elements` / `relations` 皆空），MUST NOT 以「残缺图 + 高亮」替代。

三条策略各管一段且 MUST NOT 互相替代：**读取**照常加载并返回结构化诊断（绝不 panic）；**渲染**停摆（绝不画畸形图）；**门禁**判结构错（归 `desktop-archi-gate`）。

无结构错时 SHALL 渲染完整图。**接口面的判据**（`apiFindings` 内的 `docMissing` 等）MUST NOT 触发停摆，也 MUST NOT 触发任何降级样式。

- **判据词汇的呈现面 SHALL 与报告同源**：画布只消费 `apiFindings` 的**计数与标记**，不解释 `kind` 语义；本变更后该词汇收为**十值**（`apiReexportDrift` / `apiDocMissing` / `docNotFound` 三值离场）。画布 MUST NOT 残留按这三值分支的渲染逻辑或常量——旧条文把它们列为「不触发停摆的入口文档判据」，该列举随之作废（三者已不存在）。
- **接口文件非法不是结构错**：某元素 `<叶段>.schema.json` 装载校验失败会让检查面以 `ApiError` 停摆（见 `desktop-archi-api` / `desktop-archi-api-check`），该错误走**命令面错误**（报告 `Err` + 面板行内错误），MUST NOT 被画布读成「模型结构错」而进入停摆态——停摆态的唯一成因仍是模型结构错。
- **文档面零射程**：文档（`.md`）在不在盘、写了什么都不改变图渲染态。

#### Scenario: 有结构错即停摆

- **WHEN** 模型含一个环（或未定义引用 / 孤儿层级 / 缺必填字段等任一结构错）时请求画布数据
- **THEN** 返回停摆态：`elements` 与 `relations` 均为空，错误面板逐条呈现诊断（含 `file:line`）；画布零节点零边，左栏树零节点（文件树与元素树均不挂载）

#### Scenario: 无结构错渲染完整图

- **WHEN** 模型零结构错，且报告含 38 条 `docMissing`
- **THEN** 返回完整图数据，左栏树与画布正常渲染；`docMissing` 零标记、零降级样式

#### Scenario: 接口文件坏走命令面错误而非停摆

- **WHEN** 某元素的 `<叶段>.schema.json` 被写坏（绕过写闸），随后请求画布数据与漂移报告
- **THEN** 画布数据照常返回（模型无结构错 ⇒ 不停摆）；漂移 / 检查命令以 `ApiError` 返回 `Err`，面板呈行内错误——两者可分辨，MUST NOT 混为一个停摆态

#### Scenario: 停摆态不给部分形状

- **WHEN** 审查停摆态的渲染产物
- **THEN** 不存在「部分节点 + 高亮」「悬空边丢弃」「缺字段节点灰化」等任意降级形态（零降级样式类、零占位节点）

### Requirement: 漂移标记呈现契约（只认标记，不认判定）

画布 SHALL 接受一组**标记**并按标记渲染，标记的**产生**（何时算漂移、如何判定）MUST NOT 在本能力定义。**可呈现**的标记词汇 SHALL 为封闭集（边），且**边上的颜色通道**是标记的唯一视觉承载（豁免 `reason` 与 `kind` 清单在右栏「警告」分段以文本呈现）：

```
边标记   none         主色 var(--chart-2)（无标记）
         unfulfilled  var(--fail)（声明未兑现）
         crossKind    var(--warn)（跨 kind 向上，提示价值而非约束）
         exempt       var(--muted-foreground)（豁免；警告分段内呈现 reason 与 kinds）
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
- **THEN** 前三条分别呈 `var(--fail)` / `var(--warn)` / `var(--muted-foreground)` 的**实线**（`apis` 非空）；`exempt` 边的 reason 在右栏「警告」分段呈现；纯 `types` 的 `none` 边呈主色**虚线** `6 4`；MUST NOT 出现「灰虚线」「橙虚线」两类旧样式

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
- **THEN** 三条边分别呈 `var(--fail)` / `var(--fail)` / `var(--muted-foreground)`（示例三条 `apis` 非空 ⇒ 均实线）；`exempt` 边的 reason 在右栏「警告」分段呈现；报告未提及的边取 `none` 主色；取数函数 MUST NOT 读 `observations` 键；喂 `slice` 与喂同源整图的结果逐边相等

#### Scenario: 单元素锚点 suppressed 条目不标边

- **WHEN** 检查报告 `suppressed[]` 只含单元素锚点条目（`element = "App.Ghost"`、`from = null`、`to = null`、`kind = apiWithoutPath`，reason 在位）
- **THEN** 全部边取 `none` 颜色（不标 `exempt`）、画布不崩溃；该条目留痕只在报告的 `suppressed[]` 与 agent 视图可查（节点标记仍不呈现）

#### Scenario: 同键多条 suppressed 的叶级 reason 拼接

- **WHEN** 报告 `suppressed[]` 对同一 `(from, to)` 有两条成对锚点条目（`kind` 分别为 `undeclaredDependency` 与 `unusedDeclaration`，reason 各一）
- **THEN** 该边只标一次 `exempt`，`reason` 逐字为 `<reason1>\n<reason2>`（模型报告出现序、不覆盖）；右栏「警告」分段的豁免行原样呈现该 `reason` 文本（`\n` 拼接连字保留）

#### Scenario: 组 mark 取最严重且按四值词表

- **WHEN** 一个汇总组由三条子边贡献，经切片跑 `driftMarks` 后的标记分别为 `none` / `exempt` / `unfulfilled`
- **THEN** 组 `mark` = `unfulfilled`；严重度序单点在 `lib/marks.ts` 且含全部四值 `unfulfilled > crossKind > exempt > none`（`crossKind` 虽无生产者仍在序中，有单测锚定）；组 `reason` 仅拼接带 reason（exempt）的子边，格式 `[<from> -> <to>]\n <reason>\n`

### Requirement: 能力差异（全量只读 / 增量可生成）

`mode = full` 与 `mode = incremental` 的能力差异 SHALL 是**数据语义差异**而非 UI 差异：

| 能力 | `full`（workspace 级） | `incremental`（change 级） |
|---|---|---|
| 结构校验 / 图渲染 / 警告分段 | ✅ | ✅ |
| 生成契约生成物（写盘） | ❌ 只显示三类差异 + 呈现「生成需开 change，或让左侧会话生成」提示 | ✅ 二次确认后写 `detail.worktree` 内的生成物，随该 change 归档合回 |

- `full` 模式 MUST NOT 呈现任何可提交的**生成物生成**入口，MUST NOT 发起 `archi_api_generate`；`full` 模式为只读视图，MUST NOT 提供任何可提交的元素写入口或写命令。
- `incremental` 模式的生成 SHALL 经**一个显式写命令**（`archi_api_generate`，只增只改、从不删文件）并在二次确认后发起（交互细节归 `desktop-archi-contract-panel`）；成功后 SHALL 重跑一次检查，失败 SHALL 以行内错误如实呈现（写盘非原子）。
- `incremental` 模式 MUST NOT 提供「新增 / 删除元素」「连边」一类结构编辑入口（本期只开放生成物写盘）。
- **只读约束的对象 = 画布的人类可提交入口**：`full` 模式的只读裁定 MUST NOT 被解读为「workspace 级模型不可被 agent 修改」。`/architecture` 页可同时挂载通用 agent 会话（`desktop-archi-chat`），该会话在主仓根直改模型属**会话能力**，不是画布能力；两者并存：MUST NOT 以「会话能写」为理由为画布新增任何写入口或写命令，亦 MUST NOT 以「画布只读」为理由禁止该会话写。会话写盘后画布不自动更新（零 watch 零轮询的必然推论），用户点刷新即可见新图或停摆态诊断。该裁定 SHALL 同样覆盖契约视图的生成按钮——它也是「画布的人类可提交入口」，故 `full` 模式无生成入口；`full` 模式下想清理过期生成物，其合法路径是让页内会话**生成**（会话经 `archi_generate` 按当前契约渲染并写主仓；见 `desktop-archi-agent`「archi_generate 生成物工具」），或开一个 change。
- **「页内会话能生成」不构成新入口（本变更澄清）**：上述合法路径 SHALL 由 agent 工具承载（`archi_generate` 在 archi 来源臂下发），MUST NOT 由画布或面板发起命令；画布侧零写命令调用这一断言逐字不变。

#### Scenario: 全量模式零写入口

- **WHEN** 在 `/architecture`（`mode = full`）审查元素信息面板与契约视图
- **THEN** 无任何可提交的生成按钮，呈现「生成需开 change，或让左侧会话生成」提示；审查源码零写命令调用（`archi_api_generate` 不在 `full` 分支）

#### Scenario: 增量模式可生成生成物

- **WHEN** 在 change 详情「架构」页签、契约视图存在三类差异时点生成并确认
- **THEN** `archi_api_generate` 写该 worktree 内生成物（主仓零变化），随后检查差异清空、面板刷新；孤儿生成物仍在盘（生成不删文件）

#### Scenario: 画布只读与页内会话写权并存

- **WHEN** 在 `/architecture` 页展开左栏通用 agent 会话并让 agent 改主仓模型（或调用 `archi_generate` 写主仓生成物）
- **THEN** 元素信息面板无任何可提交写入口、契约视图无生成按钮、页面零画布写命令；模型或生成物改动由会话写入，画布与面板在用户点刷新前保持旧数据，刷新后呈现新图 / 新差异（两条能力互不代理）

### Requirement: 元素信息面板内容与本期边界

元素信息面板（`ModelInfo`，位于右栏 `CardHeader`；测试挂钩沿用 `data-testid="archi-drawer"`）SHALL 只呈现两类信息：① 元素概览（FQN / 摘要 / `kind` 徽标 / 源码路径逐条，无源码时呈「（未配置）」占位；`modelFile` / `modelLine` 仅数据面，MUST NOT 在概览呈现）；② 取数错误 `Alert`（`archi_module` reject 时）。

**检查异常与屏蔽的异常已移入右栏「警告」分段**（`CardContent` 第四个分段，见「单一画布组件与两处挂载点」）；面板 MUST NOT 再渲染契约判据段、入口文档段或豁免段：

- **检查异常（`ContractSection`）**：SHALL 从父级同一份 `apiFindings` 按 `element === fqn` 过滤后逐条列出 `Alert`（`variant="destructive"`）：标题为 `{kind} · {target}`（`target` 为 null 时只出 `kind`），正文为 `message`；零命中时不渲染任何内容（MUST NOT 出现「本元素无漂移」一类空态占位）。MUST NOT 为该分段单独 invoke 检查或报告。`docMissing` 按同一规则呈现，MUST NOT 为它另写分支。
- **屏蔽的异常（`ExemptSection`）**：SHALL 呈现两种锚点形态——
  - 成对锚点：从切片叶子边（`markedSlice.relations`）中筛出 `reason !== null` 且 `from` 或 `to` 命中本元素的 `exempt` 边，逐条渲染 `Alert`（`variant="default"`）：标题 `→ {to} 临时屏蔽（{kinds.join(' / ')}）`——`kinds` 由 `exemptKinds`（`Map<from->to, kind[]>`，源自 `report.suppressed` 成对条目聚合，随同一份漂移报告到场、零新 invoke）按 `(from, to)` 查出，**查不到 kinds 时省去括号**（`→ {to} 临时屏蔽`）；`reason` 为裸文本（同 `(from, to)` 多条 suppressed 以 `\n` 拼接），原样落入 `AlertDescription`。
  - 单元素锚点：从 `report.suppressed` 中筛出 `element === fqn` 且 `from === null && to === null` 的条目，同元素多条合并为一行 `Alert`（`variant="default"`）：标题 `本元素 临时屏蔽（{kinds.join(' / ')}）`（`kind` 去重、报告出现序），`reason` 以 `\n` 拼接原样落入 `AlertDescription`。
  - 两种形态皆无时不渲染任何内容。
- **入口文档不再由面板承接**：`api = none` 元素的 `ArchiModuleDetail.doc` 路径行已随面板精简删除，MUST NOT 在面板或「警告」分段渲染；`api = declared` 元素的入口文档仍只归右栏「文档」分段的文档页签（`api.contractPath`），**MUST NOT 出现两条入口文档**。

以下内容 MUST NOT 在本能力出现（防"半成品字段"；漂移判定的消费面止于边 / 节点标记，面板不承载报告细节）：

- 「相邻报告」区块（最近一次检查的 errors / warnings）——本期面板零该区块、零占位框；
- 漂移统计 / 门禁结论 / 豁免 reason 编辑入口；
- **`docs` 关联列表与其中的 ADR 条目**——`docs` 三源关联（含 `kind = "adr"` 的 `text` 源）已随 `desktop-archi-module-docs` 整体退役；面板 MUST NOT 保留文档列表位、MUST NOT 保留「按强度序」排序语义、MUST NOT 保留 ADR 正文按需展开的交互（ADR 改经入口文档内链接 / 左栏文件树 / 通用文件搜索抵达）。

#### Scenario: 概览呈现元素事实

- **WHEN** 打开某元素信息面板
- **THEN** 呈现 FQN、摘要（`null` 时不占文案）、`kind` 徽标与源码路径逐条；`path` 为空时呈「（未配置）」；声明位置（`modelFile:line`）MUST NOT 在概览呈现（仅经 `archi_module` 数据面供 agent 定位）

#### Scenario: 面板只呈概览与取数错误

- **WHEN** 聚焦任一元素并审查 `archi-drawer` 根内渲染产物
- **THEN** 只有概览字段（可选一条取数错误 `Alert`）；零契约判据、零「本元素无漂移」、零入口文档行、零豁免行、零 `read_file` 调用

#### Scenario: 警告分段呈现检查异常

- **WHEN** 聚焦某元素并切到右栏「警告」分段，该元素在 `apiFindings` 中有一条 `kind = apiRelationMismatch`、`target = login` 的判据
- **THEN** 分段内呈一条 `Alert`（`variant="destructive"`），标题含 `apiRelationMismatch · login`、正文为 `message`；零判据时该分段不渲染任何 `Alert`；邻元素判据不出现

#### Scenario: 警告分段豁免行带 kinds 且查不到时省括号

- **WHEN** 聚焦某元素，其入边在报告 `suppressed[]` 有成对锚点条目（`kind` 含 `unfulfilledDeclaration` 与 `unusedDeclaration`，reason 在位），且 `exemptKinds` 中该 `(from, to)` 有对应 kind 清单；另造一条 `exemptKinds` 无对应项（查不到 kinds）的豁免边
- **THEN** 前一行标题为 `→ {to} 临时屏蔽（unfulfilledDeclaration / unusedDeclaration）`（kind 去重、模型出现序）；后一行省去括号为 `→ {to} 临时屏蔽`；`reason` 内多条 suppression 以 `\n` 拼接原样渲染；`exemptKinds` 经父级 props 传入「警告」分段、零新增 invoke

#### Scenario: 警告分段呈现单元素锚点豁免

- **WHEN** 聚焦某元素，报告 `suppressed[]` 含两条 `element = 本元素`、`from = to = null` 的条目（`kind` 分别为 `noPath` 与 `apiWithoutPath`，reason 各一），另有一条 `element` 为邻元素的单元素条目
- **THEN** 「警告」分段呈一条 `Alert`（`variant="default"`），标题 `本元素 临时屏蔽（noPath / apiWithoutPath）`，正文为两条 `reason` 以 `\n` 拼接；邻元素条目零出现

#### Scenario: 本期无相邻报告区块

- **WHEN** 审查元素信息面板与警告分段渲染产物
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

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `src/views/architecture/components/architecture-panel.tsx` | 共享画布薄壳（两挂载点共用） | 入参 `{ root, mode: 'full' \| 'incremental' }`；`useArchiGraph` / `useArchiDrift` 取数 + `driftMarks` 合并；加载 / 无根 / 取数失败 / 结构错停摆 / 空模型五个早退分支（testid `archi-canvas-loading` / `archi-canvas-error` / `archi-canvas-empty` / `archi-error-panel`）；正常态把标记后图、`apiFindings`、`exemptVias` 与 `refresh` 交 `ArchitectureDashboard`；`mode` 直接决定 `archi_drift` 的调用模式 |
| `src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 两栏布局与交互态 | `ResizablePanelGroup`：左栏 `ResizablePanel`（`defaultSize={300}` / `minSize={200}`）内 `TreeColumn`，右栏 `ArchitectureNode`；持有聚焦（缺省首个顶层元素，显式覆盖失效即回落）、`treeMode`（初值 `'element'`）与选中边（派生态：元素对不在图内即按无选中渲染）；`root` 变化清选中；边选中且 `apis` / `types` 至少一张非空才发起 `archi_relation` |
| `src/views/architecture/components/dashboard/tree-column.tsx` | 左栏三视图 | base-ui `Tabs`（`TabsList` 携 `data-testid="archi-tree-mode"` 与 `role="group"`，三枚 `TabsTrigger` 声明序**元素 / 文件 / 契约**，`options` 与 `TabsTrigger` 同源）切换 `ElementTree` / `FileTree`（`desktop-archi-file-tree`）/ `ContractPanel`（`desktop-archi-contract-panel`）；三视图共用同一栏位，切换 MUST NOT 改变栏宽或触发图 / 面板重取数；缺省渲元素树 ⇒ `FileTree` 不挂载、`archi_file_tree` 零调用 |
| `src/views/architecture/components/dashboard/architecture-node.tsx` | 右栏面板 + 分段视图 | `Card`：`CardHeader` 恒承载 `ModelInfo`；`CardContent`（`data-testid="archi-canvas"`）为 base-ui `Tabs` 四段（文档 / 公共面 / 关系图 / 警告）：文档段按本元素 `api` 三路径（仅非空项）挂 `FileViewerBlock`；公共面段挂 `ApiPanel`；关系图段挂 `NodeRelationGraph`；警告段挂 `ContractSection`（本元素 `apiFindings` 过滤成 `Alert`）+ `ExemptSection`（`exempt` 边行 `Alert`）。右栏另取一次 `useArchiModule` 供文档段路径（与面板同 hook / 同载荷） |
| `src/views/architecture/components/graph/node-relation-graph.tsx` | xyflow 画布 | `useRelationGraph` 给出分区 / 关系三桶后装配 `toNodes` / `toEdges`：节点类型 `focus` / `child` / `sibling` / `zone`，邻域边为 `curve` 类型（普通贝塞尔曲线 + 自绘箭头）、子元素依赖边为 `insideDependency` 类型；只读交互选项（禁拖 / 禁连 / 禁滚轮缩放 / 初视口适配全图，`minZoom = 0.5`）；漂移取数失败行内提示（`archi-drift-error`）且 MUST NOT 阻断图渲染 |
| `src/views/architecture/components/graph/use-relation-graph.ts` | 邻域布局（纯布局，零 IO） | `useRelationGraph(graph, focus) -> { zones, relations }`：邻域分 `inside` / `incoming` / `outgoing` 三桶；子元素在卡片内由 d3-force 静态迭代定位；内部直线边做确定性几何避让——近平行且法向间距小于净空的两条边（不含同端点扇出、不含 X 形交叉）沿法向对推开，同时兜住圆节点最小圆心距；入 / 出边成员按竖列错位（徽章 160×36、行距 40、分区留白 30）；三分区横排居中（区间 120）；结果按 `(graph, focus)` 缓存 |
| `src/views/architecture/components/graph/element-node.tsx` | 画布节点视图 | `CardNode`（聚焦卡片）/ `CircleNode`（直接子元素圆点）/ `BadgeNode`（邻域成员徽章）/ `ZoneNode`（入 / 出边虚线分区，含标题）；四类均挂 `data-testid="archi-canvas-node"` 与隐形把手 |
| `src/views/architecture/lib/drift-marks.ts` | 报告 → 边标记纯函数 | `driftMarks(report, graph) -> ArchiGraph`：只读 `observations` / `suppressed` 两段、按 `(from, to)` 命中边；MUST NOT 派生节点标记（节点标记不呈现）；零判定、零 IO、无渲染依赖 |
| `src/views/architecture/hooks/use-archi-drift.ts` | 漂移取数 | 经 `archi_drift(root, mode)` 显式取数（挂载 / 根切换 / 手动刷新三触发，零 watch 零轮询）；`mode` 由挂载点给定（A=`full` / B=`incremental`）；取数失败同时清空 `report` 与已载键（旧报告 MUST NOT 冒充本次结论）；返回 `report` / `loading` / `error` |
| `src/views/architecture/components/dashboard/element-tree.tsx` | 左栏元素视图（缺省视图） | 层级由 FQN 前缀派生；节点只呈短名（节点标记不呈现，叶子留禁用的展开空位）；停摆态零节点；testid `archi-element-tree` / `archi-tree-node` 不变（入参 / 渲染零改动，消费画布已取的 `elements` ⇒ 零新增 invoke） |
| `src/views/architecture/components/dashboard/file-tree.tsx` | 左栏文件树（第二视图） | 数据面 / 标记 / 点击语义 / 双向联动见 `desktop-archi-file-tree`；本能力只要求「缺省不挂载故不取数、点击走同一次 `onFocus`」 |
| `src/views/architecture/hooks/use-archi-file-tree.ts` | 文件树取数 | 三触发（挂载 / `root` 变化 / 上层 `key` 重挂）、零 watch 零轮询；失败只落左栏行内错误、MUST NOT 阻断画布 |
| `src/views/architecture/components/structure-error-panel.tsx` | 停摆态 | 逐条诊断（`kind` + `message` + `file:line`）+「修好后再看」；零图数据、零降级样式 |
| `src/views/architecture/components/model-info.tsx` | 元素信息面板（右栏 `CardHeader`） | 导出 `ModelInfo`；概览（FQN / 摘要 / `kind` 徽标 / 源码路径逐条，无 path 时「（未配置）」）+ 取数错误 `Alert`；契约判据 / 豁免行已移交右栏「警告」分段（`architecture-node.tsx` 的 `ContractSection` / `ExemptSection`），入口文档行随面板精简删除；本期零「相邻报告」区块 |
| `src/views/architecture/lib/marks.ts` | 标记 → 样式映射（边） | 边标记四值（`none` 实线 / `unfulfilled` 灰虚线 / `crossKind` 橙虚线 / `exempt` 灰实线）；未知值退化为中性；封闭词汇（节点标记不做视觉映射）；标记生产由 `drift-marks.ts` 承担，本件 MUST NOT 参与判定 |
| `src/views/architecture/hooks/use-archi-graph.ts` | 画布取数 | 挂载 / `root` 变化 / 手动刷新三触发；零 watch 零轮询；停摆态与正常态两形状透出 |
| `hooks/use-archi-module.ts` | 元素信息面板 / 文档分段取数 | 右栏两处消费（`ModelInfo` 与 `ArchitectureNodeViews`）各调一次 `archi_module`（同一 hook / 同一载荷）；载荷的 `docs` / `warnings` 位次由 `doc` 取代（取数逻辑与触发条件零改动）；入口文档 / 契约正文由 `components/file` 的 `FileViewerBlock` 经通用 `read_file` 自取 |
| `src/views/architecture/architecture-view.tsx` | 挂载点 A | `/architecture` 全量只读；显式刷新入口 |
| `src/views/changes/change-detail-view.tsx`（架构页签） | 挂载点 B | 以 `detail.worktree` 为根、归档回落主仓根；`incremental` 可生成契约产物；页签切换不重复取数 |
| `src/routes.tsx` + `src/components/app-sidebar.tsx` | 入口 | `/architecture` 路由 + 页面组「架构」项（`data-testid="nav-architecture"`，active 由 URL 派生） |

### Component: `packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `treeMode` 初值与左栏接线 | 改 | 左栏由 `dashboard/tree-column.tsx` 的 base-ui `Tabs` 三视图分支承载（`value` 受控于 `treeMode`，初值 `'element'`；三枚 `TabsTrigger` 声明序 元素 / 文件 / 契约）：`value="element"` → `ElementTree`（缺省，不挂载其余两视图）、`value="file"` → `FileTree`（收 `root` 自取数）、`value="contract"` → `ContractPanel`；三视图共用同一面板（`defaultSize={300}` / `minSize={200}`，Tabs 以 `w-full h-full` 铺满）；`ElementTree` / `ContractPanel` 的入参与 testid 零改动 |
| 数据传递 | 改 | `report.apiFindings` 与按元素过滤结果传给契约面板与元素信息面板；`mode` 决定生成按钮可用性；零新增取数（判据轴复用既有 `use-archi-drift`） |
| 渲染与标记面 | 改 | `toEdges` / `defaultFocus` / 结构错停摆分支、`lib/marks.ts` / `lib/drift-marks.ts` 逐字不变；`toNodes` / `neighborhoodPositions` 按「直接子元素渲染在聚焦节点区域内」重写（子节点挂 `parentId`，聚焦节点成组时入 / 出边列让出容器）；节点视图拆为 `components/graph/element-node.tsx` 的 `ElementNode` 与 `ElementGroupNode`，testid `archi-canvas-node` 不变 |

### Component: 零改动面

| 项 | 描述 |
|---|---|
| `structure-error-panel.tsx` / `dashboard/element-tree.tsx` / `dashboard/file-tree.tsx`（行渲染与标记面） | 行渲染、标记呈现与点击语义逐字不变；`file-tree.tsx` 的入参由 `entries` 改为 `root`（组件内联 `useArchiFileTree` 自取数），`TreeModeSwitch` 退役（分段控件移至本能力的 `Tabs`） |
| `hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-module.ts` / `use-archi-file-tree.ts` | 三触发纪律与返回形状零改动 |

### 模块增量：元素信息面板入口文档单条换面（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 报告 → 边标记纯函数 | 零改动（只读 `observations` / `suppressed`；`apiFindings` 仍不参与节点 / 边标记） |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 两栏布局 | 零改动（两栏布局、左栏三视图、元素信息面板接线、`mode` 语义逐字不变） |
| `packages/desktop/src/views/architecture/components/model-info.test.tsx` | 面板语料 | `docsFixture` 删；`docs: []` fixture → `doc: null`；`archi-docs-empty` 用例改「入口文档空态」；新增两条否定断言（`declared` 元素零入口文档行 / 面板内零 `docs` 列表） |

### 模块增量：关系面板与边点击（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 两栏布局与交互态（加边点击 + 面板两态） | `selectedEdge = { from, to }` 由卡片交互层持有：`onEdgeClick` 置选中、`onNodeClick` 置 `focus` 并清选中；`root` / 显式刷新 / 停摆态时清 `selectedEdge`；`CardHeader` 按 `selectedEdge` 两态切换（`ModelInfo` ⇄ `RelationInfo`）；`toEdges` / `toNodes` / `marks` / `drift-marks` 逐字不变（`id` 仍 `<from>-><to>`） |
| `src/views/architecture/components/dashboard/relation-info.tsx`（新） | 关系信息面板 | 七段渲染 + 四空态（各有 testid）+ 行内错误与重试；`apis` 为空时不触发取数（hook 入参为 `null`）；两桶文案并列两种成因；testid 根 `archi-relation-info` |
| `src/views/architecture/components/dashboard/use-archi-relation.ts`（新） | 按需取数 | `(root, edge) -> { detail, loading, error, retry }`：无根 / 无选中 / `apis` 为空 → 不取数；同一元素对重复选中零重复 invoke；失败保留 `error` 供重试；零 watch 零轮询零 `setInterval` |
| `src/views/architecture/components/model-info.tsx` | 元素态面板（零改动） | 概览 / 入口文档 / 改档入口逐字不变；契约段只列本元素判据（路径面归右栏文档分段）；两态切换由父级决定，面板本身零感知 |
| `src/views/architecture/lib/marks.ts` / `lib/drift-marks.ts` | 标记面（零改动） | `EdgeMark` 四值样式与报告 → 标记派生逐字不变；本变更不引入第五值、不派生节点标记 |
| `src/views/architecture/hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-module.ts` / `use-archi-file-tree.ts` | 既有取数 | 三触发纪律与返回形状零改动（新 hook 与它们并列，不共享缓存） |

### Component: `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `CardHeader` | 改 | 两态分支：`selectedEdge === null` → 既有 `ModelInfo`；否则 `RelationInfo`（收 `root` / `edge` / `relation`（图里的 `ArchiRelation`，供 `apis` 与标记）/ `onRetry`） |
| `CardContent` | 改 | 三段 `Tabs`（文档 / 接口 / 关系图）：文档段挂 `FileViewerBlock`，接口段占位，关系图段挂 `NodeRelationGraph`（`ReactFlow` 增 `onEdgeClick`；`onNodeClick` 追加清选中；边选中态以 `style` 高亮，只用既有 stroke 变量，不新增标记词汇） |
| 渲染与标记面 | 零改动 | `toEdges` / `toNodes` / `neighborhoodPositions` / 入边分区 / 停摆分支逐字不变 |

### Component: 零改动面

| 项 | 描述 |
|---|---|
| `model-info.tsx` / `dashboard/element-tree.tsx` / `dashboard/file-tree.tsx` / `dashboard/contract-panel.tsx` / `structure-error-panel.tsx` | 渲染、交互与 testid 逐字不变 |
| `hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-module.ts` / `use-archi-file-tree.ts` / `use-archi-api-check.ts` | 三触发纪律与返回形状零改动 |

### 模块增量：判据词汇十值与三路径独立（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | 画布右栏与分段视图（**零功能改动**） | `CardContent` 三段 Tabs（文档 / 接口 / 关系图）逐字不变；「文档」段按本元素三条路径的非空项出页签——三路径现在各自独立出线（`contractPath` = 文档、`schemaPath` = 接口、`generatedPath` = 生成物），故「缺一份即三条全空」的旧行为消失，组件侧无需改动 |
| `packages/desktop/src/views/architecture/components/model-info.tsx` | 元素信息面板（**零功能改动**） | 概览 / 契约段 / 入口文档 / 改档入口逐字不变（`doc` 字段零判据但 UI 语义不变：`api = none` 元素仍呈单条「入口文档」） |
| `packages/desktop/src/views/architecture/lib/**`（标记派生面） | 零改动 | 标记只认 `apiFindings` 的计数与 `kind` 值域外的结构事实；`kind` 词汇收缩不改标记派生（画布不解释 `kind`） |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.ts` / `use-archi-graph.ts` / `use-archi-drift.ts` | 零改动 | 触发条件、载荷与取数纪律逐字不变；`ArchiModuleDetail` 的新字段 `assets` / `reading` 由 agent 工具消费，前端不读 |

### 模块增量：能力差异文案换指（archi-generator-access-gap）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Component: `packages/desktop/src/views/architecture/**`（画布）

| 项 | 变化 | 描述 |
|---|---|---|
| 能力差异提示文案 | 改 | 「生成需开 change（或让左侧会话执行本仓的生成命令）」→「生成需开 change，或让左侧会话生成」 |
| 结构编辑入口 / 生成按钮 / 写命令调用 | 零改动 | `full` 分支零 `archiApiGenerate` 的断言逐字不变 |

### 模块增量：取数源换锚（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 报告 → 边标记纯函数 | `driftMarks(report, graph) -> ArchiGraph`：只读 `errors` / `warnings`（`kind = unfulfilledDeclaration`）与 `suppressed` 三段、按 `(from, to)` 命中边；MUST NOT 读 `observations`（键已离场）；MUST NOT 派生节点标记；零判定、零 IO、无渲染依赖 |
| `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts` | 漂移取数（**本变更 −1 参**） | `useArchiDrift(root)`（去 `mode`）；`loadedKey` 改 `${root}`；三触发纪律、失败即清空、`report` / `loading` / `error` 返回形状逐字不变 |
| `packages/desktop/src/views/architecture/components/architecture-panel.tsx` | 挂载点 A 调用面 | 调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（只承载写入口门控，MUST NOT 参与报告取数） |
| `packages/desktop/src/views/architecture/lib/drift-marks.test.ts` | 取数语料 | 三段驱动（errors / warnings / suppressed）与「未知标记退化」「零报告零标记」两组既有用例；夹具删 `observations` 键 |

| 项 | 变化 | 描述 |
|---|---|---|
| `unfulfilled` 的取数源 | 换锚 | `observations[].kind` → `errors[]` ∪ `warnings[]` 的 `kind = unfulfilledDeclaration`（两段同读，理由见 requirement） |
| 两挂载点的模式分流 | 撤线 | **取数面**的 `full` / `incremental` 分流删除（两处同源同形态，仅观察根不同）；组件的 `mode` 入参仍保留，只承载「能力差异」的写入口门控，MUST NOT 再参与报告取数或标记派生 |
| 边四值词汇与样式映射 | 零改动 | `marks.ts` 的四值样式契约、`none` / `crossKind` / `exempt` 的语义与渲染逐字不变 |
| 「能力差异（全量只读 / 增量可改档）」 | **语义收窄** | 该 requirement 的 `gate` 改档入口与「增量可改档」的能力差异随 `gate` 字段退役归 `archi-model-field-shrink`；**本变更不动它**（`gate` 字段仍在、改档入口仍在），故该 requirement 零 diff |

### 模块增量：线形与标记两通道、关系面板两清单（relation-types-and-line-semantics）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src/views/architecture/lib/marks.ts`

| 项 | 变化 | 描述 |
|---|---|---|
| `EdgeVisual` | 改 | `{ stroke: string }`（去掉 `dasharray`） |
| `edgeVisual(mark)` | 改 | 只出颜色：`none` → `var(--chart-2)` / `unfulfilled` → `var(--fail)` / `crossKind` → `var(--warn)` / `exempt` → `var(--muted-foreground)`；词汇外中性 |
| `granularityDash(relation)` | 新增 | 纯函数：`apis.length === 0 && types.length > 0` ⇒ `'6 4'`，否则 `null`；MUST NOT 读 `mark` |

#### Function: `packages/desktop/src/views/architecture/components/graph/node-relation-graph.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `toEdges`（曲线 / 直线两处） | 改 | 组合两通道：`stroke: edgeVisual(relation.mark).stroke` 与 `strokeDasharray: granularityDash(relation) ?? undefined`；选中加粗逐字保留；`data` 仍只带 `apis` |
| 交互与节点装配 | 零改动 | `onEdgeClick` / `onNodeClick` / `toNodes` / 分区渲染逐字不变 |

#### Function: `packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts`

| 项 | 变化 | 描述 |
|---|---|---|
| `TYPES_WEIGHT` | 新增 | `0.5`（具名常量，比例单点） |
| `runForceSimulation` 的链路权重 | 改 | `weight = apis.length + types.length * TYPES_WEIGHT + 1`；按 `maxWeight` 归一后接 `forceLink.strength`（`0.9 * weight / maxWeight`）；`distance` 不动 |

#### Component: `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| 声明清单 | 改 | 两组：声明 API（`relation.apis`）与声明类型（`relation.types`），均零取数、空清单显「—」 |
| 空态 | 改 | ① 两清单皆空「未声明依赖粒度（选填）」；② 扫描面无 import；③ 已豁免；④ 取数失败。各自独立 testid；纯 `types` 边不是空态，与 `apis` 边同权取数 |
| 事实四段 | 改 | 两张清单至少一张非空且取数成功时渲染；两桶按 `apis ∪ types` |

#### Component: `packages/desktop/src/views/architecture/components/graph/relation-edge.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `CurveEdge` / `StraightEdge` / `EdgeLabel` | 零改动 | 只消费 `style` 与 `data.apis`；中点标记仍只在 `apis` 非空时落点。**本行取代主基线 Module Contract 的 `straight-edge.tsx` / `curve-edge.tsx` / `edge-arrow.tsx` 三行**（三文件已合并为 `relation-edge.tsx`；属存量漂移，本变更只登记实际模块） |

#### Component: 零改动面

| 项 | 描述 |
|---|---|
| `lib/drift-marks.ts` | 派生逻辑零改动（仍产 `unfulfilled` / `exempt` 边标记；注释里的「灰虚线」措辞随动） |
| `components/dashboard/architecture-dashboard.tsx` | 取数前置为 `apis` / `types` 至少一张非空；两态切换、选中边清空、`toEdges` 调用面零改动 |
| `components/dashboard/use-archi-relation.ts` | 缓存零改动；触发面由调用方按「至少一张清单非空」传边（纯 `types` 边不再传 `null`） |

#### 测试增量

| 文件 | 断言 |
|---|---|
| `lib/marks.test.ts` | 四值颜色（含 `unfulfilled` → `--fail`）+ 词汇外中性；`granularityDash` 三态；返回值不再含 `dasharray` |
| `components/architecture-panel.test.tsx` | 边样式拆两维；纯 `types` 虚线 / `apis` 实线 / 皆空实线；`unfulfilled` 与 `exempt` 颜色可分；中点标记仍只列 `apis`；`relation()` 夹具补 `types` |
| `components/model-info.test.tsx` | `relation()` 夹具补 `types: []`（`ArchiRelation` 字段面随动，零断言语义变化） |
| `lib/drift-marks.test.ts` / `hooks/use-archi-graph.test.ts` | 图夹具的 `relations[]` 补 `types: []`（字段面随动，派生行为零断言变化） |
| `components/dashboard/relation-info.test.tsx` | 两组声明清单；两清单皆空空态；纯 `types` 与 `apis` 同权渲染事实四段；`relation()` 夹具补 `types` |
| `components/graph/use-relation-graph.test.ts`（新） | 权重接线确定性用例（半权与全权的坐标差异可复现；零权重不抛错） |

### 模块增量：公共面分段与入向反查（archi-api-tab-schema-tree）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Component: `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| 分段主体 | 新增 | 清单展示 + 入向反查（`useMemo` 派生；面板本件零 effect、零 invoke）。入参 = 接口摘要载荷（可为 `null`）+ 取数中标志 + 行内错误 + 父级已取的 `relations` + 本元素 FQN + 聚焦回调 + `root` / `schemaPath` / `generatedPath`（透传给抽屉） |
| 渲染形态 | 新增 | 摘要（`categories` 徽章）→ 四组（class / function / type / reexport，第一层不折叠，标题带计数）→ 条目行（名称 + 依赖数；组内按依赖数倒序）→ 点击条目开抽屉（`ApiItemDrawer`） |
| 早退四态 | 新增 | 取数中 / 行内错误 / `present === false` / 四组全空；后两态都只渲 `abstract` 一行，零新字面量判据 |
| 边界 | 新增 | 四组恒为 class / function / type / reexport；不渲判据红字、不出「入口」组 |

#### Component: `packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| 抽屉主体 | 新增 | `StandardDrawer` 三页签（属性 / 签名、类型代码、被引用）；属性页签经 `read_file` 读 schema 并投影详情；片段页签经 `read_file` 读生成物并按条目名抽取片段；依赖页签复用入向清单与 `onFocus` |

#### Function: `packages/desktop/src/views/architecture/lib/surface-usage.ts`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| `surfaceUsage(relations, fqn)` | 新增 | 纯函数：过滤 `to === fqn` 的声明，按 `apis` / `types` 两张清单摊平成「名字 → 声明者 FQN 清单」；声明者去重、字典序；零 IO、零命令、确定性 |
| `callersOf(usage, name)` | 新增 | 合并两张清单的按名字反查：声明者去重 + `localeCompare` 字典序；API 面板只经它取依赖数（组别不再决定查哪张表） |
| 归属 | 新增 | 与 `lib/fqn.ts` / `lib/marks.ts` 同级（派生单点面）；被 `api-panel.tsx` 真实消费，不触 knip 的「仅测试引用」红线 |

#### Function: `packages/desktop/src/views/architecture/lib/surface-items.ts`（新）

| 项 | 变化 | 描述 |
|---|---|---|
| `surfaceGroups(asset, usage)` | 新增 | 四组分组（class → function → type → reexport；型组剔 class / reexport）+ 组内按依赖数倒序、同数按名字字典序 |

#### Component: `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `TabsTrigger value="api"` | 改 | 文案「接口」→「公共面」；`value` 逐字保留 `"api"` |
| `TabsContent value="api"` | 改 | 「敬请期待」占位换 `<ApiPanel …>`（载荷取同一 `useArchiModule` 返回值、关系取 `inspector.relations`、聚焦回调取顶层 `setFocusOverride`、路径取同一 `api.schemaPath` / `api.generatedPath`、`key={focused.fqn}` 随聚焦重置抽屉）。**本行取代主基线 Module Contract 该文件行的「接口段占位」措辞**（同一文件、同一分段，旧措辞随本变更作废） |
| `ArchitectureNodeViews` 的解构面 | 改 | `inspector` 多取一个 `relations`（该字段已在 `InspectorInputs` 内，父级零改动） |
| `CardHeader` 两态 / 文档段三页签 / 关系图段 | 零改动 | 两态面板与文档段（`文档` / `接口契约` / `接口代码`）逐字不变；`NodeRelationGraph` 入参与调用面逐字不变 |

#### Component: 零改动面

| 项 | 描述 |
|---|---|
| `components/dashboard/architecture-dashboard.tsx` | 零改动：`relations` 与 `setFocusOverride` 已在传给 `ArchitectureNode` 的 props 内，两栏布局、聚焦派生、选中边逻辑逐字不变 |
| `hooks/use-archi-module.ts` | 零改动：触发条件、组合键与返回形状逐字不变（新分段只多消费一次同一份载荷） |
| `hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-file-tree.ts` / `use-archi-api-check.ts` / `dashboard/use-archi-relation.ts` | 零改动：三触发纪律与返回形状逐字不变；抽屉读面只经通用 `read_file` |
| `components/model-info.tsx` / `dashboard/relation-info.tsx` / `dashboard/element-tree.tsx` / `dashboard/file-tree.tsx` / `dashboard/contract-panel.tsx` | 零改动：面板段序、声明清单两组、树渲染与契约两轴逐字不变 |
| `lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts` | 零改动：短名 / 标记样式 / 标记派生逐字不变（`shortName` 被新分段复用，不改实现） |

#### 测试增量

| 文件 | 断言 |
|---|---|
| `components/dashboard/api-panel.test.tsx`（新） | 早退四态（读取中 / 行内错误 / 不在盘 / 四组全空）；`categories` 徽章；四组顺序与计数；第一层不折叠；组内依赖数倒序与同数名字字典序；依赖数与合并两张清单查法；点击条目开抽屉三页签（属性 / 签名、类型代码按需读取、被引用聚焦）；面板本件零 `commands.*` |
| `components/architecture-panel.test.tsx` | 分段名断言（`getByRole('tab', { name: '公共面' })` 命中、`name: '接口'` 零命中、`value="api"` 未变）；公共面四态接线、关系透传与聚焦链路；既有文档段三文件页签与关系图段用例原样复跑 |
| `lib/surface-usage.test.ts`（新） | `relations` 为零 / `to` 零命中 / 同 `from` 重复写 / 同名跨 `apis` 与 `types` 两表 / 声明者去重与字典序五类边界；纯函数零 IO 断言（无 `commands` 引用） |
| `lib/surface-items.test.ts` / `lib/interface-detail.test.ts` / `lib/interface-snippet.test.ts`（新） | 分组、schema 条目详情投影与生成物片段抽取的纯函数边界 |

### 模块增量：ignore 按检查项屏蔽与 suppressed 五键换面（archi-config-ignore-check-scope）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Desktop.Views.Architecture`（`packages/desktop/src/views/architecture/`） | 漂移标记派生与关系信息面板呈现 | `lib/drift-marks.ts`：`driftMarks(report, graph)` 按新五键形状读 `suppressed[]`，**迭代全部条目、不过滤 `kind`**——成对锚点条目（`from` / `to` 非 null）按 `` `${from}->${to}` `` 置边 `exempt`（reason 随 relation 出线）；单元素锚点条目跳过；`errors` ∪ `warnings` 的 `unfulfilledDeclaration` 派生逐字不变；零判定、零 IO；`components/architecture-panel.tsx`：`exemptVias: Map<string, 'config' \| 'inline'>` → `kind` 清单（`Map<string, string[]>`，按 `from->to` 聚合，跳过 `from` / `to` 缺失的单元素条目），零新 invoke；`components/dashboard/architecture-dashboard.tsx` / `architecture-node.tsx`：`exemptVia: 'config' \| 'inline' \| null` → kind 清单（`string[] \| null`）；`components/dashboard/relation-info.tsx`：空态③ 文案「已豁免（{kind 清单}）：{reason}」替代 `exemptVia`（kind 清单为该元素对全部成对抑制条目的 `kind`，去重），徽标沿用 `exempt`，四态优先级与面板八段零改动；组件 / lib 单测：`'config' \| 'inline'` 夹具改 kind 清单、`drift-marks` 新形状（含单元素条目跳过）用例、空态③ 断言随动 |

### Component: `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| 豁免文案 | 改 | 「已豁免（{kind 清单}）：{reason}」——kind 清单为 `kind` 联接文本（去重）；`via` 词汇退役 |
| 其余空态 / 面板八段 | 零改动 | 优先级 ① > ② > ③ 与四态 testid 逐字不变 |

### Function: `drift-marks.ts`

| 项 | 变化 | 描述 |
|---|---|---|
| `driftMarks` | 改（仅 `suppressed` 读取段） | 迭代全部 `suppressed`（不按 `kind` 过滤）：成对锚点按 `(from, to)` 置 `exempt`；单元素锚点无对应边跳过；`unfulfilled` 派生与冲突优先级（`unfulfilled` 胜过 `exempt`）逐字不变 |

### 模块增量：Rust reexport 别名物化与 op reexport 契约词汇（rust-reexport-alias-materialization）

主基线既有行逐字沿用；本变更受影响模块如下：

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

### 模块增量：关系图数据面换切片汇总组与关系面板退役（archi-detail-vs-relation-graph-data）

主基线既有行逐字沿用；本变更受影响模块如下：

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

### 模块增量：检查异常与屏蔽的异常移入右栏「警告」分段（archi-warnings-tab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `src/views/architecture/components/dashboard/architecture-node.tsx`（`Desktop.Views.Architecture`） | 右栏面板 + 分段视图 | `CardContent` 由三段扩为四段：新增 `<TabsTrigger value="warnings">警告</TabsTrigger>` / `<TabsContent value="warnings">`，内部依次渲染 `ContractSection`（`apiFindings` 按 `element === fqn` 过滤，每条 `Alert variant="destructive"`，标题 `{kind}` / `{kind} · {target}`，零命中不渲内容）与 `ExemptSection`（成对锚点：`exempt` 边 `Alert variant="default"`，标题 `→ {to} 临时屏蔽（{kinds.join(' / ')}）`，查不到 kinds 省括号，`reason` 落 `AlertDescription`；单元素锚点：`report.suppressed` 中 `element === fqn && from === null && to === null` 合并一行，标题 `本元素 临时屏蔽（{kinds.join(' / ')}）`，`reason` 以 `\n` 拼接落 `AlertDescription`；两形态皆无不渲内容）；`ArchitectureNodeViews` 入参增 `findings` / `exemptKinds` / `relations`（`relations` 取 `markedSlice?.relations ?? []`）与 `suppressed`（取 `report?.suppressed ?? []`）并透传给「警告」分段；`focused === null` 早退空态改在 `ArchitectureNodeViews` 内渲染（`archi-drawer` / 「未选中元素」）；四分段声明序固定为 文档 / 公共面 / 关系图 / 警告 |
| `src/views/architecture/components/model-info.tsx`（`Desktop.Views.Architecture`） | 元素信息面板 | `ElementDrawerProps` 收缩为 `{ root, element }`；删除 `ContractSection` / `EntryDocSection` / `ExemptSection` 及 `FileViewerDrawer` / `Button` / `ApiStatus` / `ArchiApiFinding` / `ArchiRelation` 依赖；面板只保留概览与取数错误 `Alert`；`root = null` 时不再有「不渲契约段」分支 |
| `src/views/architecture/components/architecture-panel.tsx`（`Desktop.Views.Architecture`） | 薄壳取数分发 | `exemptKinds` 聚合与透传零改动（仅注释随「警告」分段更新）；零新增 invoke |
| `src/views/architecture/components/model-info.test.tsx` | 面板语料 | 删除入口文档段 / 豁免段 / 契约段三组用例与 `exemptKinds` 类型面用例；新增「只呈概览，不再渲契约判据 / 入口文档 / 豁免」否定断言与零 `read_file` 断言；零新增 invoke 源码自证保留 |
| `src/views/architecture/components/architecture-panel.test.tsx` | 右栏/面板语料 | `apiFindings` 下传用例改点到「警告」分段断言（零判据零 Alert / `App.Auth` 只列本元素判据）；豁免行使例改点「警告」分段断言 `Alert` 标题 `→ App 临时屏蔽（undeclaredDependency）` 与 `reason`；分段名断言扩为 `['文档', '公共面', '关系图', '警告']`；`awaitModuleDetail` 由 `archi-contract-drawer-empty` 改等 `archi_module` 两次调用；源码锚增 `TabsTrigger value="warnings"` 声明序 |
