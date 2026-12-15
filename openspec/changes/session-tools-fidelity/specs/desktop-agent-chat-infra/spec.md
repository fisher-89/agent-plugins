# desktop-agent-chat-infra Delta

## ADDED Requirements

### Requirement: 会话工具面原文的只读可见面

会话级统一渲染组件 SHALL 提供会话工具面的**只读**呈现面，使「按当前来源与当前版本推导，这个会话的模型会看到哪些工具定义、三字段原文是什么」在界面上可查（工具面现算投影与出线形状归 `desktop-agent-execution`「会话工具面原文的现算投影（tool_surface）」与「会话工具面单查面（session_tool_surface 命令）」；本能力只作呈现消费者）。工具面**不做会话级冻结快照**（与系统提示词相反：系统提示词会话级冻结，工具面逐轮现算）——抽屉一律现取，不与转录里的 `RunStarted.tools` 比对、不标注差异：

- **入口**：`AgentSessionView` 元信息行 SHALL 在会话在场（`state.session !== null`，即元信息行已渲染）时渲染「工具面」入口（按钮形态、`data-testid="session-meta-tool-surface"`、带可访问名「工具面」），与「系统提示词」入口并排；无会话（`sessionId` 为 `null` / 会话未装载）时 MUST NOT 渲染入口，也 MUST NOT 占位。入口的在场条件 MUST NOT 照抄快照面的 `preamble !== null` 判据（工具面不依赖快照）。
- **`root` 通道**：抽屉取数所需 `root` SHALL 取自会话状态面 `UseAgentSessionState.root`——`useAgentSession` 将入参 `root` 原样回传为状态面的只读字段（`hooks/use-agent-session.ts` 一处；`UseAgentSessionParams` 零变更）；注入形态（`SessionPanel` 三面板共用宿主、explore 详情、agent 调试页）与自持形态（历史重放、流程步骤转录）由此一律可取得 `root`。MUST NOT 要求宿主或 `SessionPanel` 另传 `root` 参数（5 处注入形态宿主与 `SessionPanel` 源码零改动）；`root` 为 `null`（未选定 workspace / 未就绪）时打开抽屉 SHALL 呈现可读提示、零 invoke、不崩溃。`SessionPanelState` 字段面、三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`）源码与自有返回字段、`AgentSessionViewProps` 与桶导出 SHALL 保持零变更。
- **懒取与零轮询**：抽屉打开时 SHALL 经生成绑定 invoke `session_tool_surface(root, sessionId)` **一次**（只读、单次、无订阅、无轮询、无文件读取）；未打开抽屉 MUST NOT invoke；取数在挂期间呈现加载态；`Err` SHALL 原样呈现为可读错误文案（MUST NOT 静默空列表、MUST NOT 崩溃）。开合态由本组件自持（不新增 `SessionPanelState` 字段、不改 `AgentSessionViewProps` 与桶导出）；`UseAgentSessionState` 的 `root` 只读字段（见「`root` 通道」）是唯一允许的状态面新增。
- **呈现形态**：点击 SHALL 以标准抽屉（`StandardDrawer`，标题「工具面」）打开，内容含两段——① 头行：静态措辞（明示内容「按当前来源与当前版本推导」，不是某一轮的冻结下发；并注明「清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）」）+ 项数与体量（`N 项 · 约 M KB`，体量由呈现文本的 UTF-8 字节数在前端以 `TextEncoder` 就地计算，MUST NOT 依赖额外出线字段）+ 来源（取自会话行 provenance）；② **整份工具面原文**拼成一段可选中 / 可复制的 `<pre>`（等宽、`whitespace-pre-wrap` 保留换行与中文长描述、`select-text`、外层限高可滚动），逐项呈现 `name` / `description` / `parameters` 三字段原文（`parameters` 以 JSON 缩进呈现）。
- **线名不改写**：呈现字段名 SHALL 沿用引擎抽象键名（`name` / `description` / `parameters`），MUST NOT 按 provider 协议改名（不出现 `input_schema`；措辞可注明 `parameters` 对应的 anthropic 线名）；MUST NOT 为取协议而跨库 join 或另写推导。
- **零写面**：抽屉内 MUST NOT 出现编辑框 / 提交按钮 / 重载按钮等任何写动作；MUST NOT 触发会话发起、续轮、补充说明或停止；MUST NOT 建立会话流订阅。
- **不进对话流**：工具面原文 MUST NOT 作为消息或部件插入消息列表；消息列表部件数与内容 SHALL 因该面存在而零变化。
- **不按轮切换**：抽屉一份即可（不做轮选择器 / 不做按轮对比——`prompt` 这一维已由「传空串」抽走，见 `desktop-agent-execution`「会话工具面单查面（session_tool_surface 命令）」）。
- **与快照面的约束偏离**：本条**有意偏离**「会话系统提示词快照的只读可见面」的「数据来源单一」条（工具面体量 15–20KB 比快照大一个数量级、并入 `session_detail` 会让会话清单 / 单查 / 转录回放全背 20KB），并满足该条的实质意图——无轮询、无订阅、无文件读取、不触发会话发起 / 续轮 / 停止；`SessionSummary` MUST NOT 新增字段。该条其余三约束（零写面 / 不进对话流 / 不预判文案规则）照旧适用于本面。

#### Scenario: 打开抽屉呈现工具面原文

- **WHEN** 打开一条已有会话并点击元信息行的「工具面」入口
- **THEN** 抽屉打开并一次 invoke `session_tool_surface(root, sessionId)`（`root` 取自会话状态面 `UseAgentSessionState.root`），呈现头行（「按当前来源与当前版本推导」措辞、evaluator enum 说明、`N 项 · 约 M KB`、来源）与整份工具面 `<pre>` 原文：逐项按返回序呈 `name` / `description` / `parameters` 三字段，`parameters` 为 JSON 缩进原文；正文等宽、可选中、可滚动

#### Scenario: 注入形态宿主零改动即得 root

- **WHEN** 在注入形态宿主（`SessionPanel` 三面板共用宿主、explore 详情、agent 调试页——`AgentSessionView` 只传 `session`、未传 `root` prop）的任一已有会话点击「工具面」入口
- **THEN** 抽屉打开并恰一次 invoke `session_tool_surface(root, sessionId)`：`root` 取自会话状态面 `UseAgentSessionState.root`（`useAgentSession` 入参原样回传）；宿主文件与 `SessionPanel` 零改动；呈现与自持形态相同

#### Scenario: root 缺席零 invoke 可读提示

- **WHEN** 会话状态面的 `root` 为 `null`（未选定 workspace / 会话未就绪）时打开抽屉
- **THEN** 抽屉内呈现可读提示、零 invoke、不崩溃

#### Scenario: 未打开零取数

- **WHEN** 会话挂载后停留（含打开 / 关闭会话、刷新转录）且从未点击「工具面」入口
- **THEN** 零 `session_tool_surface` invoke；该入口不引入任何轮询、订阅或文件读取

#### Scenario: 无会话不渲染入口

- **WHEN** `sessionId` 为 `null` 或会话尚未装载（元信息行不渲染）
- **THEN** 元信息行无「工具面」入口、无占位元素；有会话但 `preamble` 为 `null` 时入口照常渲染（不依赖快照）

#### Scenario: 取数失败可读

- **WHEN** 抽屉打开时 `session_tool_surface` 返回 `Err`
- **THEN** 抽屉内呈现该错误原文，无静默空列表、无崩溃

#### Scenario: 线名不改写且不与史实比对

- **WHEN** 审查抽屉呈现内容（含一条转录里 `RunStarted.tools` 为旧工具名的存量会话）
- **THEN** 呈现字段名为 `name` / `description` / `parameters`（无 `input_schema` 改写）；内容为按当前代码现算的结果，无差异标注、不读转录

#### Scenario: 零写面与不进对话流

- **WHEN** 打开与关闭工具面抽屉
- **THEN** 零写命令、零会话发起 / 续轮 / 补充说明 / 停止、零会话流订阅；消息列表的消息数与部件数零变化

## MODIFIED Requirements

### Requirement: 会话系统提示词快照的只读可见面

会话级统一渲染组件 SHALL 提供会话系统提示词快照的**只读**呈现面，使「这段会话到底被塞了什么系统提示词、其中的 `AGENT.md` 段是什么内容」在界面上可查（快照语义与出线形状归 `desktop-agent-execution`「会话系统提示词快照的拍存与续轮复用」与「session_detail 单查面」；本能力只作呈现消费者）：

- **入口**：`AgentSessionView` 元信息行 SHALL 在 `state.session.preamble !== null` 时渲染「系统提示词」入口（按钮形态、`data-testid="session-meta-preamble"`、带可访问名）；`preamble` 为 `null`（无快照 / 存量会话 / 首轮尚未重放）时 MUST NOT 渲染入口，也 MUST NOT 占位。
- **呈现形态**：点击 SHALL 以标准抽屉（`StandardDrawer`，标题「系统提示词快照」）打开，内容 SHALL 含三段——① 拍存时刻与体量（`savedAt` 按本地时间呈现；体量由 `content` 的 UTF-8 字节数就地计算，MUST NOT 依赖额外出线字段）；② **静态指引文案**（声明本会话系统提示词冻结于会话开始、规则真身为 `AGENT.md`、需要更新时直接要求 agent 重新读取 `AGENT.md`）；③ 快照正文全文（等宽字体、保留换行、可滚动、可选中复制）。
- **数据来源单一**：内容 SHALL 全部取自 `SessionSummary.preamble`（随 `session_detail` 已到手）——零新增 IPC 调用、零轮询、零订阅、零文件读取；内聚与否由本组件自持开合态（不新增 `SessionPanelState` 字段；三处来源 hook 的源码与自有返回字段零改动——`UseAgentSessionState` 新增的 `root` 只读字段归「会话工具面原文的只读可见面」的寻址通道，不属本快照面）。本条只覆盖**系统提示词快照面**，不延伸到元信息行并列的「工具面」入口（其数据来源与取数纪律见「会话工具面原文的只读可见面」）。
- **零写面**：抽屉内 MUST NOT 出现编辑框 / 提交按钮 / 重载按钮等任何写动作（快照不可变，无重载写面）；MUST NOT 触发会话发起、续轮或停止。
- **不进对话流**：快照正文 MUST NOT 作为消息或部件插入消息列表（它不是历史消息）；消息列表部件数与内容 SHALL 因该面存在而零变化。
- **不预判文案规则**：静态指引文案为组件内常量（与笔记 `note` 槽位无关，MUST NOT 借 `SessionPanelState.note` 承载）。

#### Scenario: 有快照时呈现入口与抽屉

- **WHEN** 打开一条已拍快照会话（`session_detail` 返回的 `preamble` 非空）并点击元信息行的「系统提示词」入口
- **THEN** 抽屉打开并呈现拍存时刻 / 体量、静态指引文案与快照正文全文；正文与首轮 System 消息逐字相同

#### Scenario: 无快照不渲染入口

- **WHEN** 打开一条 `preamble` 为 `null` 的会话（存量会话或首轮尚未收口重放）
- **THEN** 元信息行无「系统提示词」入口、无占位元素；会话其余呈现与既有一致

#### Scenario: 零取数与零写面

- **WHEN** 打开抽屉并停留
- **THEN** 不发起任何新增 IPC 取数、不建立订阅；抽屉内无输入框与提交控件，MUST NOT 触发会话发起 / 续轮 / 停止

#### Scenario: 不进对话流

- **WHEN** 打开与关闭该抽屉
- **THEN** 消息列表的消息数与部件数零变化，快照正文不出现在对话流中

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Desktop.Components.Agent.AgentSessionView`（`packages/desktop/src/components/agent/agent-session-view.tsx`） | 元信息行第二入口 + 工具面只读抽屉 | `SessionMeta` 在会话在场时渲染「工具面」入口（`data-testid="session-meta-tool-surface"`，与「系统提示词」并排，MUST NOT 复用 `preamble !== null` 判据）；点击打开组件内私有 `ToolSurfaceDrawer`（`StandardDrawer`，标题「工具面」）：打开时经生成绑定 invoke `session_tool_surface(root, sessionId)` 一次（`root` 取自会话状态面 `UseAgentSessionState.root`；懒取、无轮询、无订阅、无文件读取），加载 / 错误 / 原文三态；头行含措辞（按当前来源与当前版本推导 + evaluator enum 说明）+ `N 项 · 约 M KB`（`TextEncoder` 现算）+ 来源；原文整段 `<pre>`（等宽 / `whitespace-pre-wrap` / `select-text` / 限高滚动），逐项 `name` / `description` / `parameters` 原文；零写面、不进对话流、不按轮切换；开合态组件内 `useState`；不新增导出（`index.tsx` 桶导出与 `AgentSessionViewProps` / `AgentSessionActions` 零变更） |
| `Desktop`（`packages/desktop/src/hooks/use-agent-session.ts`，根路径兜底认领） | 会话状态面携 `root` | `UseAgentSessionState` 增只读字段 `root: string \| null`（`useAgentSession` 将入参 `root` 原样回传，沿既有 `session` 通道结构透出）；`UseAgentSessionParams` 零变更；三处来源 hook 与 `use-explore-session` 源码零改动；注入形态 5 处宿主与 `SessionPanel` 零改动即得 `root` |

### Component: `packages/desktop/src/components/agent/agent-session-view.tsx`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `SessionMeta` | 增第二入口 | 会话在场即渲染「工具面」按钮（与「系统提示词」入口并排）；无会话不渲染、不占位 |
| `ToolSurfaceDrawer` | 新增（组件内私有） | 打开即懒取一次 `session_tool_surface`（`root` 取自 `UseAgentSessionState.root`）；加载 / `Err` / 原文三态；`<pre>` 整份原文可选中复制、限高滚动；头行措辞与项数 / 体量（`TextEncoder` 现算）与来源；零写面 |
| `AgentSessionView` 导出面 | 零变化 | 不新增导出类型或函数（抽屉为组件内部实现），桶导出与 `AgentSessionViewProps` / `AgentSessionActions` 零变更 |
| `SessionPanelState` | 字段面零改动 | 不新增状态字段（`session: UseAgentSessionState` 结构透出 `root`，见下 `Desktop` 模块） |
| 三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`） | 源码与自有返回字段零改动 | `UseAgentSessionState.root` 沿既有 `session` 通道透出，不开新参数 / 新字段 |

### Function: `packages/desktop/src/hooks/use-agent-session.ts`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `UseAgentSessionState.root` | 新增只读字段 `root: string \| null` | 会话基建的 workspace root（`useAgentSession` 将入参 `root` 原样回传）；供会话级渲染组件（工具面抽屉）定位所属 workspace 库——注入形态与自持形态一律可得，宿主与 `SessionPanel` 零改动 |
| `useAgentSession` | 签名零变化（返回对象增 `root` 字段） | `UseAgentSessionParams.root` 原样回传；其余字段与行为零变更 |
