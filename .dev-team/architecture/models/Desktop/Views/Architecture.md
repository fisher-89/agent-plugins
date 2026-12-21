# Desktop.Views.Architecture

## 职能

架构页整页视图：路由 `/architecture` 挂载，`root` 即工作区根。左栏是可折叠的「架构 Agent」
会话面，右栏是架构画布——左栏三视图分段控件（元素 / 文件 / 契约）、xyflow 邻域关系图、
恒在元素态的信息面板（`ModelInfo`），三者构成「选什么 → 看什么」的单向流。

**边界**：零判定、零读盘、零后端规则。取数只经生成绑定命令，漂移与结构错的判定在后端纯函数
（`desktop-archi-drift` / `desktop-archi-model`），本元素只把报告折成边标记与展示投影。会话
状态机不在此（复用 `useAgentSession`），面板骨架是 `Desktop.Components.Agent.SessionPanel`。

## 部件地图

| 职责 | 位置（本目录内） | 内容 |
|---|---|---|
| 页壳 | `architecture-view.tsx` | 页头刷新 + 左会话面 / 右画布分栏 |
| 画布装配 | `components/architecture-panel.tsx` | 取图与漂移、五分支早退、交给仪表盘 |
| 三视图容器 | `components/dashboard/tree-column.tsx` | 分段控件三段与共用聚焦 |
| 元素视图 | `components/dashboard/element-tree.tsx` | FQN 前缀派生树 |
| 文件视图 | `components/dashboard/file-tree.tsx` | 扁平条目 → 森林 + 归属标记 |
| 契约视图 | `components/dashboard/contract-panel.tsx` | 两轴并列 + 生成入口 |
| 画布面板 | `components/dashboard/architecture-node.tsx` | 四 tab（文档 / 公共面 / 关系图 / 警告）+ 单态元素面板装配；警告 tab 承载检查异常与屏蔽的异常；无聚焦时整块空态 |
| 邻域关系图 | `components/graph/node-relation-graph.tsx` | 分区布局装配 + 边类型分派（汇总组徽章 / 切片叶子边；边不可点） |
| 分区与布局 | `components/graph/use-relation-graph.ts` | 切片 + `detail.children` + 汇总组派生邻域、d3-force 子元素布局、三分区横排 |
| 节点视图 | `components/graph/element-node.tsx` | 卡片 / 圆 / 徽章 / 分区四种节点 |
| 边 | `components/graph/relation-edge.tsx` | 曲线 / 直线两种边（直线边不落数字标记；曲线边中点声明标记）；共用箭头，描边色随状态通道 |
| 元素信息面板 | `components/model-info.tsx` | 概览 + 取数错误 `Alert`；契约判据 / 豁免行归右栏「警告」分段 |
| 公共面分段 | `components/dashboard/api-panel.tsx` | 接口清单四组常显（class / function / type / reexport），条目开抽屉 |
| 条目抽屉 | `components/dashboard/api-item-drawer.tsx` | 属性 / 签名、类型代码、被引用三页签 |
| 入向反查 | `lib/surface-usage.ts` | 入向汇总组（`rollup.incoming`）→ 名字 → 声明者的纯函数索引 |
| 架构会话面 | `agent/archi-chat-panel.tsx` | 判据单源 + 复用会话骨架 |
| 取数面 | `hooks/` 五个 fetch hook | 一个取数面一个 hook |

## 页壳与停摆

- **布局**：横向 `ResizablePanelGroup`，左会话面 + 右画布（右栏 `minSize="40"`，其内画布包一层
  `pl-1.5` 容器）。
- **刷新单入口**：页头刷新只递增 `refreshTick`，画布以 `key={refreshTick}` 重挂载——图、漂移、
  文件树、契约检查随之一起重取。这是刻意设计：文件树 hook 因此**不暴露** `refresh` 成员，避免
  长出第二个触发入口。
- **五分支早退，判序固定**：首轮取数中（「解析中…」）→ 图取数失败（行内红块）→ 无工作区根 →
  结构错停摆（只渲逐条 `kind` + `file:line` 的错误面板）→ 模型为空（提示先跑 dev-design 生成
  骨架）。「无根」排在取数两态之后不是笔误：无根时图恒为 `null` 而
  `loading` / `error` 都为假，自然落到第三支。
- **停摆是全或无**：结构错未消除前零节点、零边、零降级样式、零占位节点——残缺图的读法本身歧义
  （环画成什么样、悬空边画在哪），而结构错都有精确行号，读文本比读畸形图快。

## 取数纪律

- **三触发、零 watch 零轮询零定时器**：挂载 / `root` 变化 / 手动刷新。`root === null`
  一律零 invoke。
- **键守门，旧结果不冒充本次结论**：每个 hook 都记住「结果属于哪个键」，键不符即返回 `null`。

  | 取数面 | 已载入键 | 失败行为 |
  |---|---|---|
  | 图 | `root` | 行内红块，画布停摆 |
  | 漂移 | `root`（判定恒全仓，无模式轴） | 清空报告，零标记图 + 行内提示 |
  | 文件树 | `root` | 清空树，行内（画布照常） |
  | 契约检查 | `root` | 清空三类差异，行内（画布照常） |
  | 元素详情 | `root` + `fqn` 组合键 | `Alert` 行内 |

- **失败面相互独立**：漂移 / 文件树 / 契约检查任一失败都不阻断图与面板，只有图自身失败才停
  画布。
- **元素详情一次应答整页**：`archi_module` 返回 `ArchiModulePage`（`detail` / `slice` /
  `rollup` 三段同源同一次 load）；`ModelInfo` 与右栏视图各调一次（每聚焦恰两次），三段按段
  交出、要么同页要么全 `null`。边不可点、零按需查询——画布回归三触发纪律无开窗。

## 左栏三视图

分段控件三段（缺省元素视图），切换只换左栏组件、`focus` 共用，取数失败只落本栏行内。

- **元素视图**：由 FQN 前缀派生（父 = 最长已声明前缀，逐段 pop 直到命中），兄弟按 FQN 字典序；
  三种 kind 各有图标（package / module / composite）；**默认全展开**，无子节点时 chevron
  `opacity-0` 且禁用；节点名取末段短名；空态「模型内暂无元素」。
- **文件视图**：后端只给扁平条目，层级 / 兄弟序 / 缩进 / 展开态全由本件派生。兄弟序恒为
  **目录优先、同类按名**。展开判定三级优先：聚焦锚点及其祖先链强制展开 > 用户逐路径翻转态 >
  默认「路径段数 ≤ 3 展开」。**锚点之下不下钻**（不覆盖用户翻转态），并滚动到首个锚点（分组
  多路径元素会有多条锚点）。
- **文件视图的两个归属标记**：`elementRoot`（「模块 <末段>」按钮，点击切聚焦，聚焦时变主色）、
  `containsElements`（secondary 徽章 +N，title「含 N 个模块」）；`member` / `none` 不渲标记节点。
  声明了但磁盘不存在的条目标红「缺失」。**「多归属」徽章随同根 / 同入口改判装载期停摆而退役**：
  同一归一路径或同一入口被两元素声明时整图停摆，归属面只剩「有主 / 无主」两态，前端因此没有
  歧义态可画。
- **文件视图整行点击两义**：归属行（`elementRoot` / `member`）点击 = 把聚焦圈定到 `owners[0]`；
  非归属但有子节点 = 切换展开。chevron 上阻断冒泡，否则一次点击翻转两次。
- **契约视图两轴并列**：上轴 = 生成物新鲜度（不符 / 孤儿 / 缺失三组，合计只在此轴出现）；下轴 =
  契约判据（chip 由 `category` 派生，零前端词表，空类别不渲 chip）。**MUST NOT 出现跨轴合并
  总数**——两轴可修复者不同（一轴机器可修，一轴要人或 agent 修）。**冷启动不再有「接口面
  未启用」布尔态**：无任何接口文件时由下轴的 `schemaMissing` / `docMissing` 逐元素读数表达；
  生成入口的禁用只由 `check` 是否返回决定，MUST NOT 另立启用判据。
- **生成入口只在 `incremental`**，且二次确认会把三件事写死：写入份数、保留孤儿数、写盘非原子。
  `check` 未回时入口在场但禁用（入口缺席会被误读成「不能生成」）；`full` 模式改显提示「生成需
  开 change（或让左侧会话执行本仓的生成命令）」。生成成功走 `notify` + 本面板刷新，不触发全局
  重挂载。

## 画布与边标记

- **邻域三桶取自 `archi_module` 页载荷（零前端再切）**：画布数据 = `slice.elements` /
  `slice.relations`；直接子元素 = `detail.children` 的精确 FQN 集合（`children`）；入 / 出边
  分区成员 = `rollup.incoming` / `rollup.outgoing` 的汇总组（每组 `target` 一枚徽章，同目标
  多条贡献子边只出一枚）；两端皆在 `detail.children` 集合的切片叶子边另入 `inside` 桶，画成
  子元素之间的直线边。聚焦卡片与直接子元素之间的边不进任何桶（层级不是关系）。
- **三分区横排，布局在 `use-relation-graph.ts`**：入边分区 | 聚焦卡片 | 出边分区自左向右排列，
  按最高分区垂直居中，区间留白 120；入 / 出边成员各以徽章节点挂在分区下（宽 160、高 36、行距
  40，分区上下留白 30、宽 220），无成员的分区不渲。布局结果按邻域 `useMemo` 缓存——力模拟
  成本高，节点对象身份稳定才不会让 xyflow 每次渲染重置度量。初视口 `fitView`（留边 0.2，缩放
  0.5–1）。
- **聚焦卡片与子元素力布局**：聚焦元素是 `focus` 卡片节点（标题栏 + 内容区），直接子元素是
  `child` 圆节点（20×20），挂 `parentId` / `extent: 'parent'`，在内容区内由 d3-force
  （link / charge / collide / x / y）`stop()` 后同步迭代定位；卡片尺寸随子元素包围盒撑开。
  链路权重 = `apis` 全额 + `types` 半额 + 1，按最大值归一后接 `forceLink.strength`（最高权重
  才拿到 0.9），`distance` 不动——纯 `types` 边的拉力因此比同规模 `apis` 边弱一半，作用域仅
  聚焦卡片内部这张力导图。
- **内部边避让**：力模拟只管节点斥力，不知道边与边是否贴在一起——两条近平行的链边会叠成
  一根。因此在力模拟之后再做一轮确定性几何松弛：两条**无共同端点**的边若近平行（夹角正弦
  < 0.3）且法向间距 < 12px，就把双方的两端沿法向对推开；再兜住圆节点最小圆心距，避免推开
  边时把两个圆压到一起。同点扇出与 X 形交叉不参与（那是正常图形）；轮数与阻尼是定值、不用
  随机源，同一输入坐标逐值可复现。
- **子元素依赖直线边**：`inside` 关系渲成 `insideDependency` 类型（`StraightEdge`）——取两端
  节点圆心连线、按半径（圆节点取 `min(w,h)/2`）缩进首尾，目标端自绘箭头；不进入邻域分区。
- **邻域关系曲线边**：入 / 出边渲成 `curve` 类型（`CurveEdge`）——按两端把手位置走普通贝塞尔
  路径；目标端自绘箭头，与直线边共用 `relation-edge.tsx` 内的 `EdgeArrowMarker`（颜色随边描边）。
- **交互面刻意收窄**：节点不可拖、不可连；滚轮不缩放、双击不缩放，滚动即平移。点节点 = 切聚焦；
  边不可点（关系面板与点边取数面已退役，点击边零响应）。分区容器也是节点（入节点集），点击它按
  「聚焦覆盖失效即回落缺省聚焦」处理。
- **边标记单源且只产边**：漂移报告折三处来源——`errors[]` 与 `warnings[]` 的 `unfulfilledDeclaration` 条目 → `unfulfilled` 边、
  `suppressed[]` 的成对锚点条目 → `exempt` 边（`kind` 清单与理由在右栏「警告」分段的豁免行呈现；单元素锚点条目跳过，
  不标边；同 `(from, to)` 多条 `reason` 按报告出现序以 `\n` 拼接）；同一元素对冲突取
  `unfulfilled`。**「未兑现」的条目落在两桶里**（有代码即错误、无代码 / 取不到事实即提示），
  取数因此必须 errors 与 warnings 两桶都读——只读错误桶会漏掉「未激活 / 不可判 / 依赖事实取不到」三档的状态色。观察项桶已撤，取数面 MUST NOT 再引用它。
  MUST NOT 改写元素 `mark`：画布与元素树都不呈现节点标记。**标记只决定颜色与面板徽标，不再决定线形**。
- **喂切片与组级聚合**：`driftMarks` 喂切片（同形 `{ elements, relations, diagnostics: [] }`，键同叶子 `(from, to)`）；入 / 出边分区按汇总组出边，组 `mark` = 贡献子边最严重（严重度序单点 `unfulfilled > crossKind > exempt > none`，四值全定义），组 `reason` = 有 reason 的贡献子边 `[<from> -> <to>]\n <reason>\n` 拼接（无 reason 子边不占行）。
- **线形只讲粒度，颜色只讲状态（两条通道正交）**：线形由声明形态单向决定——`apis` 非空 ⇒
  实线；纯 `types` ⇒ 虚线 `6 4`；两者皆空 ⇒ 实线（汇总组按组内并集 `apis` / `types` 判）。
  颜色由边标记决定——`none` 主色 /
  `unfulfilled` `var(--fail)` / `crossKind` `var(--warn)` / `exempt` 灰；词汇外值退化为中性且
  不抛错。未兑现 / 豁免 / 跨 kind 不再占线形通道，详情由颜色与边中点声明标记的 hover（组的 `apis` / `types` 并集）承载；
  不引新标记词汇。`unfulfilled` 由灰改红，是为了在虚线让位后与 `exempt`（灰）仍可分辨。
- **节点渲染**：聚焦 = 卡片（`CardNode`），直接子元素 = 圆形（`CircleNode`），邻域成员 = 徽章
  （`BadgeNode`），入 / 出边分区 = 虚线分区（`ZoneNode`，标题「被以下模块引用」/「引用以下
  模块」）。四类都挂隐形把手——xyflow 无把手就不求边位置，边不入 DOM。

## 元素信息面板

面板位恒由 `ModelInfo` 承载（无聚焦时整块空态）：两态互斥的装配已塌缩为单态，MUST NOT 另开
抽屉或边旁浮卡。

- **面板只呈概览与取数错误**：概览（FQN / summary / kind 徽章 / 源码路径清单，未配置显「（未
  配置）」）→ 取数错误 `Alert`；契约判据与豁免行已移交右栏「警告」分段，面板不再渲染这两段。
- **「警告」分段行数据**：
  - 检查异常（检查判据）：来自父级同一份 `apiFindings` 按 `element === fqn` 过滤逐条列出，每条
    `Alert`（`variant="destructive"`）标题为 `{kind} · {target}`（`target` 缺省时省略），正文为
    `message`；零命中时不渲染任何内容（无「本元素无漂移」空态）。
  - 屏蔽的异常（成对锚点）：来自切片叶子边（`markedSlice.relations`）中 `from` 或 `to` 命中本元素的
    `exempt` 行；每条 `Alert`（`variant="default"`）标题 `→ {to} 临时屏蔽（{kinds.join(' / ')}）`
    ——`exemptKinds` 查不到该元素对时省去括号（`→ {to} 临时屏蔽`）；`reason` 裸文本、同
    `(from, to)` 多条以 `\n` 拼接。
  - 屏蔽的异常（单元素锚点，无 `from` / `to`）：取自 `report.suppressed` 中 `element` 命中本元素
    且 `from` / `to` 为 null 的条目，同元素多条合并为一行 `Alert`（`variant="default"`），标题
    `本元素 临时屏蔽（{kinds.join(' / ')}）`（`kind` 去重），`reason` 以 `\n` 拼接原样落入
    `AlertDescription`。
- **「公共面」分段不是留白**：四 tab（文档 / 公共面 / 关系图 / 警告）里，文档 tab 呈契约三路径
  文件（手写契约 / schema / 入口生成物），关系图 tab 是邻域图，公共面 tab 呈接口清单的四层展开
  （见「公共面分段」），警告 tab 呈检查异常与屏蔽的异常（见上）。分段名改「公共面」只为与文档段
  内的「接口契约 / 接口代码」两级解开同名，内部键与文档段页签都不随动。

## 公共面分段

右栏第三个分段（内部键仍是 `api`）把本元素的**接口清单**按 class → function → type → reexport 四组
常显，每条目显示名称与依赖数量，点击条目开抽屉。它是本页的**纯派生**清单视图：面板本件没有
effect、没有 invoke，清单数据只来自右栏已经调过一次的元素详情载荷里那份接口摘要，依赖面来自
父级已在手的入向汇总组（`rollup.incoming`）；schema 原文与生成物原文只在抽屉对应页签激活时经通用 `read_file` 读一次。

- **「公共面」= 四张表的并集**：class（带 `x-class` 的顶层内联与 `$defs` 条目）、function
  （`properties` 里带 `x-function` 的键或 op reexport 键——带外部 op 指针的 `properties` 键）、
  type（`$defs` 非透传键剔掉 class、透传）、reexport（`$defs` 透传键）。组序固定为 class →
  function → type → reexport；类型组剔掉 class 与透传名字（二者各有自己的组），组内去重。
- **第一层不折叠**：摘要（`categories` 形状计数徽章）常显；分组标题带计数并直接渲染全部条目行；
  组内按依赖数倒序、同数按名字字典序；行右侧呈「引用 N」，0 引用且有再导出别名时改呈再导出
  徽章「再导出 → <element>.<alias>」（别名随同一份接口摘要载荷到场，零新增取数，不计入向计数）。
- **依赖方向是入向，读的是模型关系不是 schema**：依赖数 = 「谁声明用了这个名字」，取
  `rollup.incoming` 的汇总组（组 `target` 即声明者，组 `apis` / `types` 为组内并集），按名字
  摊进两张清单（模型侧只有这两张清单，透传键在模型侧也只能声明成「类型 / 定义名」）。计数按
  声明者去重——组数即依赖数。**schema 里任何 `$ref` 都不等同于模块
  依赖声明**——用文档段的原文对拍时，四个计数可以逐项数，引用 N 数不出来，它来自 `graph/model/*.toml`。
- **条目行开抽屉**：`StandardDrawer` 标题为条目名，三页签声明序固定：1) 属性 / 签名——class 出
  属性、构造器、方法与静态方法的入参 / 返回；function 出入参 / 反参，op reexport 的 function-ref
  顺着 `$ref` 读子 schema 的 `x-function`，呈现「透传自 <target>」或降级「透传引用 <target>」；
  type 出对象字段 / 枚举取值 / 联合分支 / 标量；reexport 出 `$ref` 目标。schema 原文经
  `read_file(schemaPath)` 读并按条目投影；2) 类型代码——经 `read_file(generatedPath)` 读生成物并
  抽出该条目对应段落（TS / Rust 两形态）；3) 被引用——列出声明者（短名 + 全 FQN `title`，点击
  聚焦，零依赖显「无模块声明使用」），callers 为空且有再导出别名时显「无直接引用；经
  <element>.<alias> 再导出」，导出方为可点按钮（切聚焦到导出方，零新增 invoke）。
- **空态都在既有字段上判**：取数中 / 取数失败 / 文件不在盘 / 在盘但四组全空。后两态在载荷里同形
  （四数组皆空），唯一区分手段是后端给的那句话判读，所以两者都只渲判读一行——「留白」与「不可
  解析」的读法已经写在里面了，本页不新增判据。
- **不按 `api.status` 分叉**：`api = none` 而 schema 在盘是越界态，分段照渲、照报事实（越界本身由
  判据面报，本页不重复判定、不显示红字）。
- **范围边界**：分段面板不渲行内判据红字（漂移面在元素面板与契约视图）；「入口」三态虽在同一载荷
  里，本分段不出「入口」组；抽屉内聚焦切换随 `key={fqn}` 重挂载自动关闭。
- **模块行即聚焦入口**：点依赖行 = 切聚焦，与左栏元素树 / 文件树同一语义；短名按 `shortName` 相对
  本元素收窄，全 FQN 进 `title`。

## 架构会话面

- **归属固定**：`source = "archi"` / `sourceRef = null` / `cwd = null`（后端回落 workspace root），
  不按来源反查会话；历史清单只是探测面（专用薄命令分页，页宽 20，「加载更多」累加）。
- **清单取数时机收敛两处**：会话 id 由 `null` 变非 `null`（首发后轮行回写铸出的新会话随即出现在
  清单里可点选重开）与 `running` 由 `true` 变 `false`（轮收口）；挂载不触发、零轮询。请求票号
  保证只有最新一拍落地，`root` 变化即作废在途请求——旧根的页不得落新根。
- **判据单源**：`running` 是本面板唯一禁用理由（连「新会话」一并禁，历史浏览恒可用）；空态即可
  发送，首发以 `sessionId: null` 发出由后端铸会话；骨架与 composer 都不自判。
- **状态行三态**：禁用理由优先，否则空态草案文案（「发送首条消息即开启新会话」），否则常驻提醒
  「模型改动不会自动刷新，改完点「刷新」」。
- **会话骨架与输入框复用组件层**：面板只给 `SessionPanel` 喂状态与 composer 插槽，testid 前缀
  `archi-chat`；输入框是 `AgentInput`，含权限档位与停止入口。

## 不变量

- **入口导出面恰为一名组件**：多导一个即虚增公共面（`knip` 判红），少导一个即断路由。内部件
  （画布装配、三视图、元素信息面板、五个 hook、纯函数）一律不经入口外露。
- **`ArchitecturePanel` 是深路径复用点，不是公共面**：变更详情与 flow 运行控制面板按深路径
  import 它并传 `mode="incremental"`；契约面 MUST NOT 声明它——代码导出集里没有这个名字，声明
  即触发「有约定无兑现」。
- **派生单点**：FQN 短名只经 `shortName`（元素树与画布节点共用，两处各写一份会让同一元素在两处
  呈现不同名字）；树的层级只按 FQN 前缀 / 路径段派生；邻域分区只读 `archi_module` 页载荷
  （`slice` / `detail.children` / `rollup`，前端不再自切）；组级标记只经 `lib/drift-marks.ts` 的
  `rollupGroupMark`（严重度序只经 `lib/marks.ts` 的 `markSeverity`）；公共面的依赖反查只
  经 `lib/surface-usage.ts`（角标与模块清单同一取法，分头算会让计数与清单漂移）。
- **能力差异单值**：`full` 只读（本页）/ `incremental` 可改档 + 可生成（变更详情、flow）；
  本页恒传 `full`，一切写命令入口都由这个单值门控。
- **生成物只经既有生成命令重生成**：本元素零手改生成物，只读地呈现两轴读数。

## 契约面留白

- **入口组件不进契约**：形态是「解构的内联对象入参 → `React.JSX.Element`」。两侧归一恒不等
  ——返回位在契约词汇里只能经 `$ref` 落 `?<名>`（`schema_type` 的 `$ref` 分支产 `Unknown`、
  短形带 `?`），代码侧是具名元素类型；入参位是内联对象字面量，代码侧归一为 `?`（`Unknown` 空
  原文），契约侧没有对应的具名 props 类型位。同类实测差异与出路见
  `Desktop.Components.Agent.AgentError` 的留白段。
- **元素内部件不进契约**：上文「部件地图」与各段提到的组件、hook、纯函数都是实现说明，不是公共
  承诺——`$defs` 与本元素的承诺面都为空。
- **类型面为空**：入口零类型导出；`CanvasMode` / `TreeMode` / `EdgeVisual` / `RelationEdge` 等都
  是元素内部事实，不外露即不承诺。

## 类型

本元素自有 `$defs` 为空（公共面只有入口一名组件，且不进操作面，见上）：契约侧不新建类型。

## 承载理由

一页一元素：`/architecture` 是路由挂载点，三视图、画布、元素信息面板、会话面与五个取数 hook 同处
一个目录，才使「架构页」作为整体被路由引用；其中没有任何部件有独立于本页的公共面——拆出去只会
多出几个无消费者的元素。唯一的跨页复用点（画布装配）靠深路径引用，正好说明了这一点：它需要被
复用，但不需要成为承诺。
