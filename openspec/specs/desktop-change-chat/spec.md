# desktop-change-chat Specification

## Purpose

定义 change 详情页左栏**通用 Agent 面板**的能力边界：面板骨架与分栏并排形态、会话归属（`source = "change"` + change id 单段 `source_ref`）与新会话 / 历史会话语义、change 环境边界（worktree 作会话 cwd、store 身份恒为 workspace root）、以及「可发送 / 可开新会话 / 可切历史」的单一判据矩阵。面板本身不实现对话渲染——一律经 desktop-agent-chat-infra 的会话级统一组件注入形态渲染，后端经 desktop-agent-execution 的命令面（`agent_start` 的 `cwd` 位与本能力新增的 chat 清单薄包装）承载。

## Requirements

### Requirement: change 详情左栏通用 Agent 面板

change 详情 SHALL 在**左栏**提供常驻的通用 Agent 面板，与右侧详情区并排（`ResizablePanelGroup orientation="horizontal"`，与探索详情页同构的分栏范式），MUST NOT 以右侧抽屉 / 浮层承载对话：

- **分栏骨架**：左栏 SHALL 由共享骨架 `SessionPanel` 自带的可折叠分栏承载，默认收起（挂载即窄条形态，收起尺寸 32px / 展开尺寸下限 500px / 留窄条 `collapsible`），窄条内 SHALL 留展开入口、展开体头区 SHALL 提供「收起Agent」入口；`DetailHeader` MUST NOT 另设面板显隐开关（折叠入口全部收在骨架内）；右栏 SHALL 保持既有纵向次序（刷新失败提示 → 运行控制面板 → 流程图区）。
- **对话体单一实现**：对话区 SHALL 经会话级统一组件 `AgentSessionView`（desktop-agent-chat-infra）的**注入形态**渲染（来源侧建 `useAgentSession`，composer 经插槽注入），MUST NOT 在视图层自行拼装消息 / 轮行 / 事件流，MUST NOT 引入第二套对话渲染或第二套转录查询 hook。
- **会话头动作面**：面板头 SHALL 提供「新会话」与「历史会话」两个动作（后者为可展开的头区下拉清单），以及一行状态提示（禁发 / 只读理由，见「禁发与只读状态矩阵」）；会话元信息（会话 id / 运行态 / 对话轮数 / 消耗 token 合计，输入 / 输出明细经 tooltip）由 `AgentSessionView` 自带元信息行承载，MUST NOT 复制第二份。
- **面板态归属**：面板本地态（当前 `sessionId` / 清单数据 / 折叠态）SHALL 挂在页面身份源（URL change id）上——change id 变化时重置（MUST NOT 让旧 change 的会话 id 落到新 change 上）；历史下拉的开合态归下拉组件自持（打开边沿经 `onOpenHistory` 上报取数），折叠态由骨架内部持有，change 切换（组件重挂）SHALL 回到默认收起形态；`sessionId = null` 即空态（可发送草案态，见「change 会话归属与新会话 / 历史会话」）。
- **实时面纪律**：面板的交互式会话 MUST NOT 接收详情视图的重评估 tick（`refreshTick`）作 `refreshKey`——该值在 run 期间由每条密封事件驱动，传入会导致整轮反复重放；会话状态重评估 SHALL 由 `useAgentSession` 自身的库态推导与订阅面承担（只读消费点如流程抽屉继续收 `refreshKey`，其语义不变）。

#### Scenario: 分栏并排与折叠

- **WHEN** 打开一个已建档 change 的详情页
- **THEN** 页面呈左右两栏：左栏通用 Agent 面板默认收起为窄条（仍留展开入口）、右栏刷新提示 / 运行控制 / 流程图；点窄条展开入口可展开左栏，点头区「收起Agent」可再收起，右栏内容次序不变

#### Scenario: 对话体归一为会话级组件

- **WHEN** 检索面板实现
- **THEN** 对话与轮行经 `AgentSessionView` 注入形态渲染，composer 经 `composer` 插槽注入；面板内无 `eventsToUIMessages` 直调、无自有转录查询 hook、无第二套对话渲染组件

#### Scenario: change 切换重置面板态

- **WHEN** 在面板内已选一条历史会话后，从列表切到另一个 change 详情
- **THEN** 新 change 的面板以空态呈现（不沿用上一个 change 的 `sessionId`），亦不发起跨 change 的会话取数

#### Scenario: run 期间面板不重放风暴

- **WHEN** 一次 change flow run 运行中（`refreshTick` 随每条密封事件递增），面板已有会话在渲染
- **THEN** 面板的重放查询次数不随 `refreshTick` 增长（仅在 `sessionId` 变化 / 轮收口收敛时发生），MUST NOT 出现每事件一次的全量重放

### Requirement: change 会话归属与新会话 / 历史会话

面板的会话 SHALL 以 `source = "change"`、`source_ref = <change id>`（单段形态，与 change 流程会话的四段 `{changeId}/{phase}/{role}/{attempt}` 互不相交）写入会话归属；列表读取 SHALL 经专用薄命令，选中后 SHALL 一律以 `sessionId` 直查重放：

- **写侧归属**：发送 SHALL 携带 `source = "change"` 与 `source_ref = <change id>`（前端会话参数面透传，MUST NOT 恒为 null）；`cwd` SHALL 同路透传（见「change 环境边界」）。
- **读侧清单**：命令面 SHALL 提供 `list_change_chat_sessions(root, id, offset, limit) -> SessionPage` 薄包装（等价 `session_query(source="change", source_ref=<id>)` 的分页清单，`source` 词常量收在命令层）；blank root SHALL 返回空页；面板 MUST NOT 自行拼装 `source` / `source_ref` 字符串或直调通用清单命令以隐式过滤。
- **空态与可发送性**：打开面板 SHALL 为**空态**（`sessionId = null`：零重放取数、零订阅、零会话行——MUST NOT 打开即自动恢复最近一条历史会话），且该空态 SHALL 是**可发送的草案态**：发送时 `sessionId` 仍为 null（`New` 语义，会话 id 由后端铸造并经 early-resolve 轮行回写），与调试页 `sessionId: null` 即可发送的既有语义同源；MUST NOT 因 `sessionId === null` 禁用输入或发送（否则「新会话 → 首发」不可达）。
- **新会话**：「新会话」动作 SHALL 将 `sessionId` 置 null 并清空对话本地镜像，回到上述可发送空态（可立即起下一会话）；会话行 SHALL 在首条消息发出后才铸造（MUST NOT 预建空会话），已开的旧会话仍 SHALL 可从历史清单重开。
- **首发后可见性**：「当前会话」呈现 SHALL 取会话镜像（会话行回写后的 `session.row.id`），MUST NOT 仅凭本地 `sessionId` 判定空态；面板 SHALL 在会话 id 确立（轮行回写）或首轮收口时重取历史清单，使新铸会话在「历史会话」中可点选重开。
- **历史会话**：清单 SHALL 呈该 change 的 chat 会话（分页；`updated_at` 降序由查询面保证），点选 SHALL 以 `sessionId` 直查 `session_detail` + 会话转录重放装载；MUST NOT 经 `source` / `source_ref` 反查取最近一条（清单筛选属探测语义，寻址与重放仍唯 `sessionId`）。
- **不新增模型字段**：change 侧会话引用 MUST NOT 落 `ChangeRecord` / `ChangeDetail`（零 native model 升级、零 store 迁移）；「当前会话」为前端面板态。

#### Scenario: 归属写入可查

- **WHEN** 在非归档 change 的面板中发出首轮对话并收口
- **THEN** 该会话在库内 `source = "change"`、`source_ref = <change id>`；`list_change_chat_sessions` 返回该会话，而同 change 的流程节点会话（四段 `source_ref`）一条都不出现

#### Scenario: 打开即空态且可发送

- **WHEN** 打开某 change 详情页（该 change 已有若干历史 chat 会话）
- **THEN** 面板为空态（无活跃 `sessionId`、无重放查询、无会话订阅），输入与发送**可用**（空态即新会话草案态）；历史会话只在用户显式展开清单并点选后装载

#### Scenario: 空态首发铸会话行

- **WHEN** 面板处于空态（`sessionId === null`）且 change 为 active、无在飞 run 时输入并发送首条消息
- **THEN** 发起 invoke 的 `sessionId` 为 null（`New` 语义），后端铸造会话行并写入 `source = "change"` / `source_ref = <change id>`；轮行回写会话 id 后面板以该会话呈现，且它随后出现在历史清单中

#### Scenario: 新会话回空态仍可发

- **WHEN** 面板正展示一条已开会话时点击「新会话」
- **THEN** `sessionId` 置 null、对话本地镜像清空，输入与发送仍可用（可立即起下一会话），旧会话仍留在历史清单可重开；库内不因该动作新增会话行

#### Scenario: 历史点选直查重放

- **WHEN** 在历史清单中点击一条既有会话
- **THEN** 面板以该 `sessionId` 直查 `session_detail` 与转录取数重放装载（含元信息与轮行）；选中与重放链路零 `source` / `source_ref` 反查调用

#### Scenario: 新会话不堆积空行

- **WHEN** 连续点击「新会话」三次且不发任何消息
- **THEN** 库内不产生任何会话行（会话在首条消息时才铸造）；已开过的旧会话仍可从历史清单重开

### Requirement: change 环境边界（worktree 为 cwd）

面板发起的会话 SHALL 在 **change 环境**下运行，其执行根（cwd）SHALL 为 `detail.execRoot ?? detail.worktree ?? root`（执行根列在案时优先；根 workspace 下执行根列缺省、回落落位目录；legacy 两者皆缺、回落 workspace root），且该值只作会话 cwd、MUST NOT 作 store 身份锚：

- **cwd 派生**：`detail.execRoot` 非 null 时 SHALL 以该绝对路径为 cwd（workspace root 为仓库子目录时的执行面）；`execRoot` 为 null 且 `worktree` 非 null（根 workspace）时 SHALL 以 `worktree` 为 cwd；两者皆 null（legacy 记录）SHALL 回落 workspace root。cwd SHALL 只进会话 cwd 面（工具相对路径解析基座——写面 write / edit 的路径沙箱根与只读工具的默认解析基座 / bash `current_dir` / `AGENT.md` 与前置注入的读取根——该文件在会话首轮快照拍存时读取一次，见 `desktop-agent-execution`「会话系统提示词快照的拍存与续轮复用」），**store 寻址 SHALL 恒为 workspace root**（双 root 不变量，与 change 流程同构）。
- **存在性策略**：归档 change（worktree 已被 Cleanup 移除）SHALL 以只读态处理（见「禁发与只读状态矩阵」），MUST NOT 因 cwd 缺失向用户抛发起点 `Err`；非归档 change 的 cwd 缺失 SHALL 由命令层 `is_dir` 探测显式 `Err`（文案含路径），MUST NOT 让失败深埋进引擎工具调用。
- **提示面**：执行根 SHALL 由 change 详情头的信息面可见（`execRoot` 非空时两行：落位目录 + 执行根；`execRoot` 为 null 时落位目录一行即执行根，见 desktop-change-worktree「worktree 路径 UI 可见性」）；面板内 MUST NOT 再复制一条执行根文案行（避免与详情头重复）。写面沙箱根收缩（写不到主工作区）属既定边界——只读四工具不限制工作区，可读主仓；MUST NOT 以文案承诺写面跨根可写。
- **范围**：本变更只落 cwd 层——工具面 SHALL 按注入面单源装配（`desktop-agent-execution`「会话级工具面注入与 explore 笔记工具」：default 七工具 + 矩阵勾选的 archi 工具 + 恒在的 ask / 只读 DB 工具两件 `db_tables` / `db_query`；change 通用会话分支（单段 `source_ref`）另注入全套 archi 工具与架构会话知识、且不挂相位锁，读写落点为会话 cwd = worktree 执行根），MUST NOT 为 change 来源新设只读工具集 / 新 `SessionToolset` 变体，提示词前导（stance 模板）显式不在本变更内。
- **续话一致性留痕**：cwd 不落会话配置快照，故非来源侧（如调试页按 `change` 筛选）续话不会携带 cwd——来源侧 SHALL 恒显式传 cwd；按归属反查 worktree 的隐式兜底为已知缺口，MUST NOT 在本变更内隐式实现。

#### Scenario: 会话跑在执行根内

- **WHEN** 在带 worktree 的非归档 change 面板中发起一轮包含路径写入的对话
- **THEN** 该轮写面工具路径解析与 bash `current_dir` 均在执行根内（写面沙箱根 = cwd 可验），且会话行落在 workspace root 所属库（workspace 侧清单可查、未新生第二个 workspace 库）

#### Scenario: 架构读写落在 worktree 不触主仓基线

- **WHEN** 在带 worktree 的非归档 change 面板中发起一轮调用 `archi_element`（写）与 `archi_detail`（读）的对话
- **THEN** 写落点为会话 cwd（worktree 执行根）内的模型声明文件，读也取 worktree 执行根内模型；主仓基线同路径文件逐字节不变、不被读取

#### Scenario: 子目录 workspace 的 cwd 落执行根

- **WHEN** 在子目录 workspace（`rel = packages/desktop`）的 worktree change 面板中发起一轮包含路径读取的对话
- **THEN** 会话 cwd = `host/packages/desktop`（`detail.execRoot`），相对路径解析与 bash `current_dir` 均以该子树为基座；写面沙箱拒绝跳出该子树（改不到 host 根与主仓；只读四工具不受此限）；会话行仍落 workspace root 所属库

#### Scenario: legacy 记录回落主 root

- **WHEN** 对 `worktree === null` 的 legacy change 发起面板对话
- **THEN** cwd 回落 workspace root，行为与既有 exec / explore 轨会话一致（零新增参数语义）

#### Scenario: cwd 缺失显式失败

- **WHEN** 非归档 change 的 worktree 路径在盘上不存在（被手动删除）时尝试发起面板对话
- **THEN** 发起点返回显式错误（携带该路径），不进入引擎、不产生会话行、不留半截状态

#### Scenario: 工具面按单源装配且提示词面不扩

- **WHEN** 审查 change 来源会话的工具面装配
- **THEN** 注入面按 `desktop-agent-execution` 的名字清单单源装配（change 通用会话分支：七内建 + 八 archi 工具 + 两 DB 工具 + 架构会话知识，不挂相位锁；流程相位：default 七工具 + 矩阵命中的 archi 工具 + 恒在的 `ask_user_question` 与只读 DB 工具两件；无 change 专属工具集分支、无新 `SessionToolset` 变体），首轮提示词无 change 环境前导模板插入

### Requirement: 禁发与只读状态矩阵

面板 SHALL 以单一判据源决定「可发送 / 可开新会话 / 可切历史」，MUST NOT 由各组件各自判定：

| `detail.source` | `activeRun` | 本会话 `running` | 可发送 | 可开新会话 | 可切历史 | 停止入口 |
| --- | --- | --- | --- | --- | --- | --- |
| `active` | 非 null | — | ✗ | ✗ | ✓ | 见下 |
| `active` | null | true | ✗（会话层守卫） | ✗ | ✓ | ✓ |
| `active` | null | false | ✓ | ✓ | ✓ | ✗ |
| `archive` | — | — | ✗ | ✗ | ✓ | 见下 |

停止入口列「见下」：只要本会话在运行（`running`）就呈现，与 `disabled` 无关——`activeRun` 行或归档行的整面板禁用 MUST NOT 隐去运行中停止面。

- **运行中禁发**：判据 SHALL 为 `activeRun !== null` 与本会话库态 `running` 取或（前者防同一 worktree 上 flow 与 chat 并发写，后者沿用既有「运行中禁发」）；禁发 SHALL 连「新会话」一并禁，只留历史浏览（MUST NOT 出现「能开新会话但不能发」的半可用态）。本会话 `running` 一行的「不可发出」由会话层 `isStreaming` 守卫承载（MUST NOT 借 `disabled` 复述），停止入口 SHALL 照常呈现。
- **归档只读**：`detail.source === "archive"` 时 SHALL 全禁发（worktree 已被 Cleanup 移除，change 已收口）；历史浏览 SHALL 仍可用。
- **禁用面**：composer SHALL 呈 `disabled` 态（输入框与发送同时禁用）+ 禁用理由文案（流程运行中 / 只读），MUST NOT 只禁发送按钮而放过输入；`disabled` SHALL 只由矩阵的 `activeRun` / 归档两行给出，`running` 的停止入口 SHALL 不被 `disabled` 隐去。
- **空态不参与判据**：`sessionId === null` MUST NOT 作为禁用理由，也 MUST NOT 豁免上表其余行——可发送行下空态照常可发（首发即 `New`，见「change 会话归属与新会话 / 历史会话」），禁发行（run 期 / 归档）下空态与既有会话同样禁用；禁用理由文案 SHALL 只由矩阵给出，MUST NOT 出现「空态专用」的第三条理由。

#### Scenario: run 期间禁发但可读史

- **WHEN** 某 change 的 flow run 正在运行（`activeRun !== null`）时打开面板
- **THEN** composer 禁用并呈「流程运行中」理由，「新会话」禁用，历史清单下拉与点选可用（可读既有会话转录）；面板处于空态时同样禁用（空态不豁免该行）

#### Scenario: 本会话运行中不可发出但可从面板停止

- **WHEN** 当前会话库态为运行中（`activeRun === null`、change 为 active）
- **THEN** 输入与发送入口照常可点（「不可发出」由会话层 `isStreaming` 守卫承载，点击零 `agent_start`），停止入口呈现且可点；「新会话」禁用，理由行不出现（本行不属整面板禁用）

#### Scenario: 无 run 的 active change 正常收发

- **WHEN** change 为 active 且无在飞 run、当前会话不在运行
- **THEN** 输入与发送可用，「新会话」可用，历史切换可用；面板处于空态时同样可发（首条消息以 `sessionId: null` 发出 → `New`）

#### Scenario: 归档 change 只读

- **WHEN** 打开一个已归档 change 的详情页并尝试在面板输入
- **THEN** 输入框与发送均禁用且呈「已归档 change 只读」理由，「新会话」禁用；历史会话仍可点选浏览

#### Scenario: 空态不被当作禁用门

- **WHEN** 审查面板的禁发判据实现与呈现
- **THEN** 可发送性只由 `detail.source` / `activeRun` / 本会话 `running` 三者决定，`sessionId === null` 既不构成禁用理由也不出现在理由文案中；空态面板无「能输入但发送被拦下」的中间态（因为空态本就可发）

### Requirement: 面板骨架归一（共享 SessionPanel）

change 详情左栏面板的**骨架**（头区动作（含历史下拉）/ 状态行 / 折叠窄条）SHALL 抽为共享组件 `SessionPanel`（`components/agent/session-panel.tsx`，经 `components/agent` 桶导出），并由本能力、架构页通用会话（`desktop-archi-chat`）与配置页常驻 config 会话（`desktop-config-agent`）共同消费——它是**三处唯一**的面板骨架实现，MUST NOT 在任一视图侧另存第二套头区动作 / 历史清单 / 折叠窄条：

- **testid 集合**：`data-testid` 集合（`-actions` / `-collapse` / `-new` / `-history` / `-note` / `-history-list` / `-history-item` / `-history-more` / `-history-empty` / `-history-error` / `-rail` / `-expand` / `-session`）与「头区动作（历史清单在 `-history` 下拉内）→ 状态行 → 会话体」的渲染次序 SHALL 保留；面板根元素由分栏库占用（`data-slot="resizable-panel"`），消费面以 `-rail` / `-actions` 定位面板分支。
- **testid 前缀参数化**：骨架 SHALL 以 `testIdPrefix` 生成其全部查询挂钩（`change-chat` / `archi-chat` / `config-chat` 三套前缀各命中一次），MUST NOT 在骨架内写死单一前缀。
- **业务判据不外移**：可发送 / 可开新会话 / 只读矩阵与禁用理由 SHALL 留在各自来源侧 hook（change 侧仍为 `detail.source` / `activeRun` / 本会话 `running` 三判据），骨架 MUST NOT 自判禁发、MUST NOT 引入第二套判据源。
- **状态行只渲染 `note`**：状态行文案 SHALL 由来源侧 hook 供 `note: string | null`（change 侧 = `disabledReason ??（空态 ? 草案文案 : null）`；`null` = 不占位），骨架 MUST NOT 自行推导文案生成规则。
- **会话流不抽**：骨架 MUST NOT 自建会话流 / 自调 `useAgentSession`——会话状态面由消费者以注入形态传入（既有「对话体单一实现」纪律零变化）。
- **折叠自持**：骨架 SHALL 自持折叠态并自带分栏（`ResizablePanel` + 窄条展开入口 + 头区「收起Agent」），默认收起（收起尺寸 32px、展开下限 500px）；消费者 MUST NOT 传入 `collapsed` / `onToggleCollapsed` 一类的折叠入参，MUST NOT 在视图侧持有第二份折叠 state。

#### Scenario: change 面板经骨架渲染且 testid 集不变

- **WHEN** 打开 change 详情左栏面板并审查渲染树
- **THEN** 头区动作（含历史下拉）/ 状态行 / 折叠窄条来自共享骨架组件，`change-chat-*` testid 集合（含 `-collapse`）与文案逐字符合上文清单；既有行为级用例全绿

#### Scenario: 三处共用同一实现

- **WHEN** 检索 change 详情、架构页与配置页三处面板的实现
- **THEN** 三处均消费同一骨架组件（仅 `testIdPrefix` / 文案 / 注入的状态面不同），仓库内不存在第二份头区动作或历史清单实现

#### Scenario: 骨架不自判禁发

- **WHEN** 审查骨架组件源码
- **THEN** 其中零 `detail.source` / `activeRun` / `canSend` / `disabledReason` 的业务判定，零 `useAgentSession` 调用；判据与 `note` 全部来自传入的状态面

#### Scenario: 折叠自持

- **WHEN** 审查骨架组件与三处消费面的源码
- **THEN** 折叠态与分栏命令面（`collapse()` / `expand()`）全在骨架内部，消费面零折叠入参、零折叠 state；挂载默认呈窄条，窄条展开入口与头区「收起Agent」互逆

## Module Contract

### Component: `packages/desktop/src/views/changes/agent/`（新增）

| 组件 | Props | 描述 |
|------|-------|------|
| `ChangeChatPanel` | `{ root, changeId, cwd, readOnly, runActive }` | 面板薄封装：会话头（新会话 / 历史会话两个图标动作，`aria-label` 提供可访问名 + 状态提示行）+ `AgentSessionView` 注入形态 + composer 插槽 + 空态提示行（草案态：发送即开新会话，不做禁用门）；折叠窄条与分栏由骨架自持。`data-testid` 挂钩（`change-chat-actions` / `change-chat-collapse` / `change-chat-new` / `change-chat-history` / `change-chat-note` / `change-chat-rail` / `change-chat-expand`）。内部为 `SessionPanel`（`testIdPrefix = "change-chat"`）+ `useChangeChat` 状态面 + `ChangeChatComposer` 插槽 |
| `ChangeChatComposer` | `{ running, disabled, disabledReason, onSend, onStop }` | `AgentInput` 薄适配（`idPrefix="change-chat"`；文案留在本文件，档位缺省隐藏 / 发送 / 停止收口在组件族） |

### Component: `packages/desktop/src/components/agent/session-panel.tsx`（新增）

| 组件 | Props | 描述 |
|------|-------|------|
| `SessionPanel` | `{ state: SessionPanelState; title: string; testIdPrefix: string; composer: (actions: AgentSessionActions) => React.ReactNode }` | 会话面板骨架唯一实现：自持折叠分栏与折叠窄条（默认收起 / 窄条展开入口 / 头区「收起Agent」）/ 头区动作（新会话 + 历史 ▾ 下拉）/ 状态行（`state.note`）/ 历史清单（下拉内容：单选行 + 分页 + 加载 / 空 / 错误态，行内呈完整会话 id + 更新时间 + 轮数）/ `AgentSessionView` 注入形态 + composer 插槽；全部查询挂钩由 `testIdPrefix` 生成；不含业务判据、不建会话流、不接收折叠入参 |
| `SessionPanelState` | `session` / `sessions` / `total` / `listLoading` / `listError` / `onOpenHistory` / `loadMore` / `newSession` / `selectSession` / `canStart` / `note` | 三处面板的公共子集（会话面 + 清单面 + 动作面 + `note`）；清单开合态归下拉组件自持，打开边沿经 `onOpenHistory` 上报（每次打开重取首屏，收起不清空）；来源 hook 另含 `canSend` / `disabledReason` / `send` / `stop` 等面板专有面 |

### Component: `packages/desktop/src/components/agent/index.tsx`（改）

| 项 | 变化 | 描述 |
|------|------|------|
| 桶导出 | 增 `SessionPanel` / `SessionPanelState` | 既有 `AgentInput` / `AgentSessionView` 导出零变化 |

### Function: `packages/desktop/src/views/changes/agent/hooks/use-change-chat.ts`（新增）

| 项 | 签名 | 描述 |
|------|------|------|
| `useChangeChat` | `(params: { root: string \| null; changeId: string \| null; worktree: string \| null; runActive: boolean; archived: boolean }) => ChangeChatState` | 当前 `sessionId` 本地态（`null` = 可发送空态，**不作禁发理由**）+ 历史清单取数（`list_change_chat_sessions` 分页；下拉打开边沿 `onOpenHistory` 与「会话 id 确立 / 轮收口」两处重取首屏）+ 新会话（置 null + `reset()`，回可发送空态）+ 点选历史（`setSessionId`）+ change id 变化重置 + 禁发判据（`canSend` / `canStart` / `disabledReason`——三态矩阵，不含空态）+ 会话状态面（注入 `AgentSessionView`；「当前会话」取会话镜像） |
| `ChangeChatState`（增位） | `note: string \| null` | `disabledReason ??（currentSessionId === null ? 草案文案 : null）`；判据矩阵、清单取数、新会话 / 历史切换、会话面零改动 |

### API: `packages/desktop/src-tauri/src/commands/exec/mod.rs`（命令面随动）

| 命令 | 签名 | 描述 |
|------|------|------|
| `agent_start`（参数面增位） | `(on_event: Channel<AgentRunMessage>, root, prompt, permission_mode, session_id, source, source_ref, agent, cwd: Option<String>) -> Result<TurnSummary, String>` | `cwd` 只赋 `SessionCtx.workspace_root`（None → root）；`cwd` 非空做 `is_dir` 校验并显式 `Err`；store 半边恒 `for_root(root)`（双 root 不变量） |
| `list_change_chat_sessions` | `(root: String, id: String, offset: u32, limit: u32) -> Result<SessionPage, String>` | 薄包装：`session_query` 分页清单，`source` 常量 `"change"` + `source_ref = id`；blank root → 空页 |

### Component: `packages/desktop/src/views/changes/change-detail-view.tsx`（改）

| 项 | 变化 | 描述 |
|------|------|------|
| `DetailLoaded` | 纵向单列 → 横向分栏 | `ResizablePanelGroup orientation="horizontal"`：左栏 = 骨架 `SessionPanel` 自带的可折叠分栏（默认收起）/ 右栏 stale note + 动作面板 + 流程图区；右栏次序不变 |
| `DetailHeader` | 返回列表改图标钮 | 返回入口改为图标按钮（`title` / `aria-label` =「返回列表」），MUST NOT 新增面板显隐开关（折叠入口全在骨架内）；既有刷新 / 标题 / 状态 / worktree 呈现不变 |

### 模块增量：change 臂工具面口径对齐注入面单源（agent-db-query-tools）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API） |
|------|------|------|
| `openspec/specs/desktop-change-chat`（表述对齐） | change 面板会话工具面口径 | 「change 环境边界（worktree 为 cwd）」的「范围」bullet 与「工具面按单源装配且提示词面不扩」scenario：工具面口径改为指向 `desktop-agent-execution` 注入面单源（不再写死「default 七工具」）；cwd 派生、双 root 不变量、存在性策略、续话一致性留痕逐字不变 |
| `crates/infra/agent/src/compose.rs`（零 cwd 语义改动） | change 臂装配 | cwd 仍只进 `SessionCtx.workspace_root` 与工具沙箱根；change 臂新增的两 DB 工具名不读 cwd、库身份锚恒 workspace root（见 desktop-agent-db-tools「会话可见性与执行上下文铸造」） |

### 模块增量：配置页成为骨架第三处消费者（config-agent-session）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 类型 | 职责 / 契约 |
|------|------|-------------|
| `packages/desktop/src/components/agent/session-panel.tsx` | Component | **零改动**（骨架自持折叠、判据来源、note 渲染面均不变）；新增第三处消费只经 `testIdPrefix = "config-chat"` 参数化命中 |
| `packages/desktop/src/views/config/components/config-chat-panel.tsx`（新，消费方） | Component | 第三处消费者：`SessionPanel`（`testIdPrefix = "config-chat"`）+ `AgentSessionView` 注入形态 + composer 插槽；状态面来自 `useConfigChat`（`source = "config"`），骨架零业务判据不变 |
| `packages/desktop/src/views/config/config-view.tsx` | Component | 左栏挂载该面板（横向分栏），页面不持折叠 state、不传折叠入参 |

### 模块增量：AGENT.md 读取时机随首轮快照拍存（session-preamble-snapshot）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/views/changes/agent/`（cwd 派生） | 措辞同步 | cwd 语义、`detail.worktree ?? root` 派生、双 root 不变量与 store 寻址口径逐条不变；唯「`AGENT.md` 读取根」的时机表述改为会话首轮快照拍存时读取一次（拍存与读回见 desktop-agent-execution「会话系统提示词快照的拍存与续轮复用」） |

### 模块增量：会话 cwd 取执行根（worktree-subdir-exec-root）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI / Component） |
|------|------|------|
| `packages/desktop/src/views/changes/agent/hooks/use-change-chat.ts` | cwd 派生 | `cwd = archived ? null : (execRoot ?? worktree)`；参数面增 `execRoot: string \| null`（与 `worktree` 并列），归档恒 `null` 语义不变 |
| `packages/desktop/src/views/changes/change-detail-view.tsx` | 传参 | `ChangeChatPanel` 的 `cwd` 改由该表达式供给；`change-chat-panel.tsx` 零改动（仍按 props 收 `cwd`） |
| `crates/core/workflow/src/queries/detail.rs`（`ChangeDetail`） | 出线来源 | `execRoot` 字段（见 desktop-change-queries） |
| `packages/desktop/src/views/changes/agent/hooks/use-change-chat.test.ts` | 测试 | cwd 三态（执行根在案 / 仅 worktree / 皆 null）+ 归档恒 null |
