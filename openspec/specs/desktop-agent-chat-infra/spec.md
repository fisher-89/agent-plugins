# desktop-agent-chat-infra Specification

## Purpose

定义 agent 会话统一基建的前端契约：ai-sdk v7 状态层（`UIMessage` 一等模型 + `TauriAgentTransport`）、事件适配层（`BlockPlan` IR 三层：`planBlock` 单语义点 + 视野层 `PairingScope` + 发射层 `plansToParts` / `plansToChunks`，保真锁定）、会话级统一渲染组件（`AgentSessionView`）、headless 会话基建（`use-agent-session`：重放装载 + 按会话状态挂流 + 发送组装 + 停止接线）、展示组件族（会话级入口 + 对话透镜 + composer + 工具卡注册表），以及 ai-sdk 依赖收口纪律。目标：今后所有 agent 会话页面（explore 会话 / agent 调试 / change 流程抽屉 / 历史重放 / 未来）统一消费本基建，一处实现「按 sessionId 渲染一个会话并按状态决定是否挂流」。

## Requirements

### Requirement: 统一会话状态基建(use-agent-chat)

前端 SHALL 提供 headless 会话基建 hook `use-agent-session`(置于 `packages/desktop/src/hooks/`;由 `use-agent-chat` 收编改名,职责扩为「重放装载 + 状态驱动挂流 + 发送组装 + 停止接线」),内部以 ai-sdk v7 `useChat` 承载对话状态,transport 为自定义 `TauriAgentTransport`(实现 v7 `ChatTransport`),把会话发起 invoke 与**会话订阅 invoke**(Tauri `Channel<AgentRunMessage>`:发起流与订阅流共用同一信封)适配为 `ReadableStream<UIMessageChunk>`。`UIMessage` SHALL 成为前端对话状态的一等模型。基建 SHALL 满足:

- **重放装载**: 打开会话时以会话 id **直查**会话单查命令 `session_detail(root, sessionId)`(携 root 寻址所属 workspace 库),再经会话转录重放取落库**密封转录**,经 `foldSessionMessages(events, turns)` 纯函数重建 UIMessage 状态(`setMessages`);会话 id 由来源侧显式提供(`sourceRef` 反查取最近一条会话的路径 SHALL 退役;按 `source` / `source_ref` 列出会话供用户显式挑选的**清单筛选**不在此禁令内——属探测语义,选中后仍以 `sessionId` 直查)。重放重建的状态与实时累积收口的状态 SHALL **终态同一形状**(重开恢复 = 重放;两路契约见「事件适配层」的「终态同构 + 过程就地补全」,终态一致性由收口以重放收敛保证,而非由两条发射实现碰巧一致);`sessionId` 为 null 时不发起任何重放查询、不建立任何订阅。
- **发送穿透**: 发送 SHALL 经 `sendMessage` 以 `ChatRequestOptions.body` 携带应用层会话参数(`root`、`permissionMode`、会话引用 `sessionId`(`Continue` 语义,链尾/当前会话提供,无会话为 null)、`source`、可选 `sourceRef`、可选 `cwd`);会话状态由应用层在发送时刻提供,transport SHALL 为无状态转换器(不进构造闭包、无 ref 插线);会话文本组装(如 explore stance 拼接)SHALL 留在来源侧,基建只收口会话参数。`sourceRef` SHALL 由来源侧按需提供(如 change 详情通用 agent 面板以 change id 归属,见 desktop-change-chat),仅作归属记录与清单筛选,**MUST NOT 用于寻址或重放**;来源未提供时为 null(调试页 / explore 链行为不变)。`cwd` SHALL 同样由来源侧透传(change 环境 = worktree 执行根),只作会话执行根,MUST NOT 参与 store 寻址;来源未提供时缺省 `root`(既有语义)。transport SHALL 对两字段做运行时校验(非法形态即 `Err`,不改写),且会话参数 SHALL 以具名解构进入发起 invoke——MUST NOT 依赖位置参数索引拼接(参数面尾部增位时不得错位)。
- **单消息回合**: 一轮运行(提问 + 思考 + 工具 + 回答)SHALL 呈现为**恰一条 assistant 消息**(气泡数一),部件数不受限——思考 / 正文 / 工具卡各占一个 part,按**首次到达顺序**排列,MUST NOT 重排、MUST NOT 刻意合并;MUST NOT 出现同一轮的第二个 assistant 气泡。
- **step 分段(增量流式)**: 实时路 SHALL 以「一次模型响应 = 一个 step」分段:`start` 每轮**仅发一次**(`messageId = turn-<turnId>`,`turnId` 取自该轮首个事件的信封 `AgentEvent.turn_id`);新响应首个 delta 前发 `start-step`;密封 `Message` 到达时先 `reset-step`(只清本 step 的临时部件)再追加整块部件,前面 step 的已密封块 MUST 保留;工具结果 SHALL 就地补全既有工具部件(只投 `tool-output-available`,不开新 step)。delta SHALL 经 `eventToChunk` 映射为 `text-delta` / `reasoning-delta` 累积进本轮唯一消息的当前 step 部件,MUST NOT 出现逐 delta 碎行;part id SHALL 由**该 step 内首个同类 delta 的 `seq`** 派生(`t-<seq>` / `r-<seq>`),同一 part 的后续 delta MUST 复用同一 id,跨 step MUST NOT 相撞。实时路的起点 SHALL 双态:发送期由发起流承载(Channel 先于 invoke 建立,零空洞),旁观 / 重挂期由会话订阅流承载(带 `since_seq`);两起点 SHALL 经同一适配与同一 step 分段簿记单点产生 chunk,MUST NOT 各自实现一份;同一会话同一时刻 SHALL 至多一条在挂流。
- **提问消息**: `role = user` 的密封 `Message` 事件 SHALL NOT 由 transport 转为 chunk(chunk 协议无 role 字段,硬造必产第二条 assistant 消息)。提问气泡 SHALL 由会话状态侧产生并**恰一条**,其**最终** id SHALL 为 `turn-<turnId>-user`(与 assistant 消息 `turn-<turnId>` 同族):发起流在发送时刻本地推入(同步先于任何 chunk,故结构上不可能出现「思考在提问之前」,此时可先持临时 id),该轮提问事件到达时把 id **归一**为 `turn-<turnId>-user`(事件不可达——断流 / 收口即到——时由收口 fold 整表替换对齐,用户无感);订阅流(旁观 / 重挂,无本地副本)在收到该轮提问事件时直接以 `turn-<turnId>-user` 追加。MUST NOT 让同一提问在收口后仍持临时 id 或出现两条气泡;MUST NOT 以 `seq` 猜测角色。
- **停止**: `stop` SHALL 触达 Rust 侧终止命令(MUST NOT 仅截断前端流);后端收敛后经由在挂流(发起流或订阅流)流出的 `Record` 信封照常进入状态,并落到该轮 assistant 消息的 `metadata.record`。
- **record 归元数据**: 终态轮行 SHALL 经 `finish` chunk 的 `messageMetadata` 挂为该轮 assistant 消息的 `metadata.record`(不产独立消息、不产 `data-run-record` 部件);重放路径 SHALL 由折叠按轮把轮行挂到同一位置;轮收口 SHALL 以转录库重放重建会话状态(终态以库为唯一权威;收口查询失败回落本地事件镜像折叠),续轮(取当前会话)从中取。`chain` 状态面 SHALL 照旧由轮行镜像维护(顶部失败横幅与 `running` 派生读它,不读 `metadata`)。

#### Scenario: 重放装载重建

- **WHEN** 打开一条已有两轮往复的会话(来源侧提供其 `sessionId`)
- **THEN** `use-agent-session` 以 `sessionId` 直查 `session_detail` 并取会话转录重放,`foldSessionMessages` 重建出的 UIMessage 序列与该会话收口后的状态形状一致(每轮提问 + 一条 assistant 消息在场,轮行挂在该轮 `metadata.record`,无缺轮);assistant 消息 id 为 `turn-<turnId>`、提问为 `turn-<turnId>-user`

#### Scenario: 会话参数穿透

- **WHEN** 在已有会话(会话 id=`s1`)中发送一条消息
- **THEN** `TauriAgentTransport.sendMessages` 收到的 options.body 含会话引用 `sessionId="s1"` 及 root / permissionMode / source,并原样进入会话发起 invoke 参数;transport 自身不持有会话状态

#### Scenario: 单消息回合与 step 分段

- **WHEN** 一轮含两次模型响应(响应间夹一次工具调用)的回复经实时流到达,投递顺序为 `RunStarted` → user `Message` → delta₁ → 密封 `Message`(A₁) → toolResult → delta₂ → 密封 `Message`(A₂) → `Record`
- **THEN** 归约后该轮恰一条 assistant 消息:id 为 `turn-<turnId>`,部件按 A₁ 段与 A₂ 段的到达顺序排列(思考 / 正文 / 工具卡各一 part),A₁ 段部件在 A₂ 段到达后仍在场;`start` 全轮仅一次、`start-step` 每段一次;该轮提问消息为右侧 `role = 'user'` 气泡且排在该 assistant 消息之前;轮末 `metadata.record` 为该轮轮行

#### Scenario: 订阅流起点与簿记等价

- **WHEN** 旁观 (非发送方) 打开一条 running 会话,订阅流自 `since_seq` 后的首个 delta 到达
- **THEN** 该流复刻发起流的同一 step 分段簿记(`start` + `start-step` + part-start + 以首个同类 delta 的 `seq` 派生 part id)后累积 delta,reducer 归约结果与发起流对同一事件序列的归约一致(无 `missing part` 错误),且两起点共用同一实现

#### Scenario: 停止触达后端

- **WHEN** 运行中调用 `stop`
- **THEN** 前端发起 Rust 侧终止命令(收敛引擎与轮状态),在挂流随后流出的 `Record` 信封进入会话状态并挂为该轮 `metadata.record`(status = `stopped`),MUST NOT 出现「前端已停、store 仍跑完」的偏差

#### Scenario: 来源引用与 cwd 穿透

- **WHEN** 来源侧以 `source = "change"`、`sourceRef = <change id>`、`cwd = <worktree>` 发送一条消息
- **THEN** `TauriAgentTransport.sendMessages` 收到的 body 含三字段并原样进入发起 invoke 参数(`source_ref` / `cwd` 位于参数面尾部);transport 无状态、零改写

#### Scenario: 未提供时缺省不漂移

- **WHEN** 调试页 / explore 链发送消息(不提供 `sourceRef` 与 `cwd`)
- **THEN** body 两字段为 null,发起 invoke 行为与改造前逐字一致(执行根 = `root`,归属 `sourceRef` 为 null)

#### Scenario: 清单筛选与寻址纪律并存

- **WHEN** 来源侧按 `source` / `source_ref` 拉取会话清单并点选其中一条
- **THEN** 清单仅作探测 / 选择入口;选中后的重放装载仍以 `sessionId` 直查 `session_detail` 与会话转录,零「按来源反查取最近一条」调用

#### Scenario: 提问气泡不靠 seq 猜角色

- **WHEN** 在已有会话中续问第二轮(运行中 transport 同时收到该轮 `role = user` 的密封 `Message` 事件)
- **THEN** 该轮的提问气泡为 `role = 'user'`(右侧)且排在 assistant 消息之前,id 为 `turn-<turnId>-user`;transport 对该 user 事件零 chunk 产出;若本地已推入该提问,事件到达后 id 归一到同一值(消息总数不增,无两条提问气泡)

#### Scenario: 旁观路径的提问气泡

- **WHEN** 旁观方(无本地提问副本)经会话订阅流收到某轮的 `role = user` 密封 `Message` 事件
- **THEN** 该提问以 `turn-<turnId>-user` 追加进消息列表并排在该轮 assistant 消息之前;收口后经 `foldSessionMessages` 整表替换,提问仍恰一条、id 不变

#### Scenario: 旧转录顺序分组回退

- **WHEN** 重放一条 `turnId` 全为 `null` 的存量转录(前置变更前落库)
- **THEN** 折叠按 `RunStarted` 出现顺序分组(组界 = 下一枚 `RunStarted` 或数组末尾),每轮仍产出提问 + 一条 assistant 消息,消息数与本变更前形状等价、不抛错;MUST NOT 引入第二套分组实现

### Requirement: 会话级统一渲染组件（sessionId 入参 + 状态驱动挂流）

前端 SHALL 提供会话级统一渲染组件 `AgentSessionView`（`packages/desktop/src/components/agent/agent-session-view.tsx`）与其 headless 基建 `useAgentSession`（`packages/desktop/src/hooks/use-agent-session.ts`），作为「按 sessionId 渲染一个 agent 会话」的唯一实现：全部会话消费点（Agent 调试页 / explore 详情 / change 流程抽屉 / 历史重放）SHALL 消费本组件，MUST NOT 在视图层各自拼装消息、轮行或事件流。组件入参 SHALL 为 `root` + `sessionId`（会话唯一寻址键；MUST NOT 以 `source` / `source_ref` 反查会话），可选 `refreshKey`（会话状态重评估信号）、`composer` 插槽（发送 / 停止动作面的注入位）与 `askAnswer`（ask 应答动作面的注入位，见「ask 工具卡活卡与应答动作面」）。契约：

- **通用接口渲染**：挂载或 `sessionId` 变更 SHALL 经通用查询面装配会话——`session_detail(root, sessionId)` 单查取会话行 + 聚合统计 + 轮行，`agent_session_transcript(root, sessionId)` 取密封转录，经适配层纯函数重建消息状态（重放与收口折叠同一入口）；`sessionId === null` SHALL 呈空态且零取数、零订阅。
- **按会话状态挂流**：会话「进行中 / 完成」SHALL 由通用查询面推导（轮行清单含 running 轮行即进行中，与库态判定既有先例同源），MUST NOT 以前端发送方视角（`chat.status`）替代库态。进行中且无在挂流 → SHALL 建立会话订阅（`agent_session_watch`，`since_seq` = 已装载转录最大 `seq`）；完成态 → MUST NOT 建立订阅（零轮询、零定时刷新、零事件订阅）。状态重评估 SHALL 由挂载 / `sessionId` 变更 / `refreshKey` 触发。
- **单流在挂**：同一会话同一时刻至多一条在挂流（发起流 = 发送方 `agent_start` 的 Channel，或会话订阅流）；已在挂时 MUST NOT 再订阅（防同轮增量重复注入）。流以轮终态收口关闭，关闭后 SHALL 依会话状态重评估：仍进行中 → 以新 `since_seq` 重挂；已收敛 → 不挂。
- **过程增量 + 终态收敛**：流内 `messageDelta` SHALL 经适配层映射为 `text-delta` / `reasoning-delta` chunk 由 ai-sdk reducer 累积（token 级连续增长、思考 / 回复可辨）；轮收口（流结束）SHALL 以**转录库重放**重建消息状态——终态同构由「同一来源」保证（重放与收口折叠同一入口），MUST NOT 依赖两条发射实现碰巧一致；收口重放查询失败 SHALL 回落本地事件镜像折叠（收口不阻塞、不抛错）。
- **订阅起点部件重建**：会话订阅流 SHALL 在首个实时事件到达时，先按**该事件的轮**把**已装载转录里同轮的密封事件**预投进同一簿记（等同该轮历史上原本就会走的帧序列），再投该实时事件。**播种键 SHALL 由首个实时事件自证**（取该 `AgentEvent.turnId`）；`session_detail` 的轮行清单 SHALL 只用作「有无 `running` 轮行」的状态门，MUST NOT 用作选轮 / 播种键依据——库态 `running` 行可能是进程中断的残留（启动标定失败即存活）、也可能与实时轮并发，按行选轮一旦选错，预投就落在错误的轮上而实时轮已落库的部件照旧被增量覆盖。动因：`resume-stream` 在 ai-sdk 中以空消息状态起步，首个 chunk 的 `start` 命中「替换末条」——不预投则运行轮已落库的部件会被增量独占覆盖，表现为「打开进行中会话时历史一闪而过只剩新流」。预投 MUST NOT 另起 reducer 消息、MUST NOT 重复计入镜像（既有事件早已在镜像中），且 MUST NOT 在跨轮事件到达时错配（按轮次匹配后才投）。
- **断流兜底**：订阅流异常中断或服务端滞后断流 SHALL 触发「重放 + 重订」——重查转录库刷新镜像后以新 `since_seq` 重挂；MUST NOT 静默续跑（无「缺一段增量仍装作在线」的假态）。
- **动作面可选**：发送 / 停止 SHALL 为可选动作面（headless 暴露、composer 插槽注入），只读消费点（change 抽屉 / 历史重放）MUST NOT 被迫接线；订阅流在挂期间 `chat.status` 处于 `streaming`，既有发送守卫 SHALL 自然拦下旁观误发（MUST NOT 以「旁观恒 idle」的发送方视角放行）。**ask 应答动作面 SHALL 为同一性质的第二个可选注入位**：自持形态（组件内部 `useAgentSession`）MAY 由组件以 `session.answer` 自组装 `onAnswer`，注入形态 SHALL 由来源侧给出；两形态都把 `askAnswer` 原样下行 `AgentMessages`，缺席时全卡静态（**两个动作面互不前置**——只接 `askAnswer` 的只读消费点拿不到发送 / 停止，只接 `composer` 的拿不到 ask 应答）。
- **应答动作语义**：headless 基建 SHALL 暴露 `answer(text)`（`agent_answer(root, session_id, text)` 的薄包装，见 desktop-agent-execution「agent 执行命令面」）；`root` / `sessionId` 为 null 时 MUST NOT invoke；后端 `Err`（无等待中的 ask / 已应答）SHALL 进既有 `error` 面呈现，MUST NOT 静默吞掉。

#### Scenario: 挂载按通用接口渲染

- **WHEN** 以 `root` 与既有会话 `sessionId` 挂载 `AgentSessionView`（该会话已收口、含两轮往复）
- **THEN** 组件经 `sessionDetail` + `agentSessionTranscript` 装配并呈现两轮对话与轮行（无缺轮），且不发起任何会话流订阅

#### Scenario: 完成态零订阅

- **WHEN** 会话已收敛（无 running 轮行）且组件挂载或 `refreshKey` 变化
- **THEN** 零 `agent_session_watch` invoke、零轮询与定时刷新；仅状态重评估时重查查询面

#### Scenario: 进行中挂流呈 token 级增量

- **WHEN** 挂载时会话存在 running 轮行（旁观 / 页面重挂场景）
- **THEN** 组件以 `since_seq` = 已装载转录最大 seq 建立会话订阅，delta 经 reducer 连续增长为单条消息（思考 / 回复可辨），不出现逐 delta 碎行

#### Scenario: 运行中会话的既有部件不被增量覆盖

- **WHEN** 打开一条 running 会话（该轮已落库若干密封事件），随后订阅流到达同一轮的增量
- **THEN** 该轮已落库的部件（正文 / 思考 / 工具卡）与到达的增量同处一条 assistant 消息且全部在场；更早的轮次零串扰；MUST NOT 出现「历史先渲染再被新流冲掉」的中间态

#### Scenario: 播种键由首个实时事件自证

- **WHEN** 打开一条会话，库中残留一条较早的 `running` 轮行（进程中断遗留、标定未生效）而实时流属于其后开出的新一轮，订阅流首个事件到达
- **THEN** 播种按首个事件的 `turnId` 选中**实时轮**，只预投该轮的密封事件；该轮已落库部件与随后的增量同处一条 assistant 消息且全部在场；残留轮行不作播种依据、其事件零预投（MUST NOT 出现「历史被增量冲掉只剩新流」，也 MUST NOT 跨轮串扰）

#### Scenario: 单流在挂不重复增量

- **WHEN** 页面经组件发送一条消息（发起流在挂）后该会话转为进行中
- **THEN** 组件不为该会话再建立订阅（在挂流唯一），同轮增量只注入一份

#### Scenario: 收口以重放收敛

- **WHEN** 一轮运行收口（流以终态 Record 结束）
- **THEN** 组件重查该会话转录并以其折叠重建消息状态，重建结果与直接打开该会话重放的形状一致（同一条折叠入口）

#### Scenario: 断流重订兜底

- **WHEN** 会话订阅流因服务端滞后（broadcast 溢出）或异常中断
- **THEN** 组件重查转录库刷新镜像后以新 `since_seq` 重挂；期间不出现「丢失一段增量而状态仍显示流式在线」的假态

#### Scenario: 只读消费点零动作面

- **WHEN** change 流程抽屉或历史重放以只读方式消费组件（不传 composer 插槽与 `askAnswer`）
- **THEN** 组件不呈现发送 / 停止入口、不发起 `agent_start`、ask 卡为静态只读；运行中会话的增量照常只读流式呈现

#### Scenario: 两形态同透传 askAnswer

- **WHEN** 分别以自持形态（只给 `root` + `sessionId`）与注入形态（给 `session` prop）挂载组件，且 `askAnswer` 均在场
- **THEN** 两形态下 `AgentMessages` 都收到同一 `askAnswer`（`pendingToolCallId` 一并透传），ask 卡可应答；自持形态的 `onAnswer` 由组件以 `session.answer` 组装、注入形态用来源侧给出的 `onAnswer`

#### Scenario: answer 动作的参数面与 null 守卫

- **WHEN** 调用 headless 基建的 `answer("A")`，分别以在场 / `null` 的 `sessionId` 或 `root`
- **THEN** 在场时 invoke `agent_answer` 且三参逐字（`root` / `sessionId` / `text`）；`root` 或 `sessionId` 为 null 时零 invoke、零副作用；`Err` 结果进入会话错误面

### Requirement: 事件适配层(纯函数,保真)

基建 SHALL 提供纯函数适配层(置于 `packages/desktop/src/lib/agent-adapter.ts`),分三层:入口层、语义层(IR)、发射层:

- `foldSessionMessages(events: AgentEvent[], turns: TurnSummary[]): UIMessage[]` — 重放与收口折叠(**按轮分组**;仅消费**密封事件**:会话转录中不存在 delta,delta 不进重放路径)。分组键 SHALL 为信封 `AgentEvent.turn_id`(同一 `turn_id` 归同一轮);`turn_id` 为 `null` 的旧转录 SHALL 按 `RunStarted` 出现顺序分组(组界 = 下一枚 `RunStarted` 或数组末尾)。每轮 SHALL 产出:提问消息(**组内首条** `role = user` 密封事件,id `turn-<turnId>-user`;缺席即无提问消息)+ **补充说明消息**(组内其余 `role = user` 密封事件**各一条**,按 `seq` 升序排在提问之后、assistant 之前,id `evt-<seq>`;无则零条)+ **恰一条** assistant 消息(id `turn-<turnId>`,parts 可为空)+ 逐事件 aux system 消息,且 `metadata.record` 为该轮轮行(按 `turnId` 匹配;轮行缺席为 `null`)。`TurnDone` MUST NOT 用作轮边界或轮行计数依据,仅在该轮轮行缺席时兜底 status(`isError ? failed : completed`)。MUST NOT 把组内第二条及之后的 `role = user` 事件当提问（丢弃即补充说明在重放里不可见,复用提问 id 即两条消息撞 id）
- `eventToChunk(event: AgentEvent, ...): UIMessageChunk[]` — 实时增量的**块 chunk 单点**(delta 路 + 密封块路);**事件头与 step 帧(`start` / `start-step` / `reset-step` / `finish`)SHALL 归 transport**,本函数 MUST NOT 产。`role = user` 的密封事件 SHALL 零 chunk(提问由会话状态侧承载)。可选参为**流内跨消息配对视野**(transport 流内簿记:本轮已发出的工具调用 id 集),命中即就地补全
- **语义层 IR**: `BlockPlan` 为块语义的唯一表达(text / reasoning / tool 三变体;tool 的 `output: null` 即未配对),`planBlock(block, paired): BlockPlan | null` 为**唯一语义点**(五 block 变体 + 无主 result 合成在此收口;`null` = 已配对 result 不重复呈现);孤儿 result 与正常 tool 合并为同一 `tool` 变体(占位工具名 + `input: null`),MUST NOT 在两路各写一遍孤儿判定。`text` 变体 SHALL 携 `citations?: AgentCitation[]`(缺席 = 无引用),`tool` 变体 SHALL 为**唯一工具类承载位**——客户端工具与云端 `web_search` 服务端工具共用该变体(`toolName` 区分,MUST NOT 为搜索新增第四变体)
- **视野层**: `PairingScope` 隔离配对视野差异——折叠路 `global`(跨消息预扫全部 toolUse 的配对 result),实时路 `local`(仅当前 message 内配对);两视野 SHALL 产出同一类型 `Map<toolCallId, PairedOutcome>`(配对载体为工具结果块 **或搜索来源载荷**的联合,与块种类同构),差异 MUST NOT 渗入语义层与发射层。实时路另有**流内跨消息配对视野**(`eventToChunk` 可选参,transport 按「本轮最近开件 step 的消息」簿记并在新 step 开出时重武装):命中的 toolResult 块 SHALL 就地补全既有消息里的工具部件——只投 `tool-output-available`,MUST NOT 另起消息 / 重投 input / 开新 step;全部块均命中时该事件 MUST NOT 产任何块 chunk。**搜索块配对 SHALL 以块 `id` 为键沿用同一视野机制**:use 侧块(`rawUse != null`)与 result 侧块(`rawUse == null`)分处两条密封 message 时由 `global` 视野跨消息合并(`pause_turn` 拆分场景),`local` 视野下无配对 result 的 use 仍渲染(只显查询词)
- **发射层**: `plansToParts` / `plansToChunks` 为纯机械映射(无判定、无视野),两路的块呈现 SHALL 由同一 `BlockPlan[]` 驱动;两者均只产块相关产物(部件 / chunk),**事件头与 step 帧由 `eventToChunk` 之外的 transport 负责**。text 计划的 `citations` SHALL 由 `plansToParts` / `plansToChunks` 挂为同一份 `providerMetadata: { agent: { citations } }`(空数组 MUST NOT 挂;`text-start` 与 `text-delta` 带同一 metadata——ai-sdk 的 metadata 合并语义为**覆盖非累加**,故 citations 放一次即可,MUST NOT 指望多次 delta 累加)

映射 SHALL 为: `runStarted` → `data-run-started` 部件;`messageDelta` → 本轮 assistant 消息当前 step 的 `text-delta`(文本增量)/ `reasoning-delta`(思考增量)chunk,part id 由该 step 内首个同类 delta 的 `seq` 派生(同一 part 后续 delta 复用);密封 message 的 text block → text 部件(整块追加,`t-<seq>-<n>`);thinking block → reasoning 部件;toolUse block → tool 部件 input;同 id toolResult block → 该 tool 部件 output(配对收口于适配层,跨消息按 id 配对,MUST NOT 再由视图层全局扫描);**`webSearch` block → `tool-web_search` 部件**(`toolCallId` = 块 `id`、`input = { query }`、`output` 见下);`systemNotice` → `data-system-notice`;`turnDone`(现 runResult,随信封演进) → `data-run-result`(携带 finish 语义;转录内事件的保真面,与 `metadata.record` 是两个层级,MUST NOT 互相替代);`raw` → `data-raw` 原文透传。`eventToChunk` 的 delta 分支与 `agent-transport.ts` SHALL **零搜索改动**(无搜索实时 delta)。

搜索块的部件载荷口径: use 侧块 → `input = { query }`,`output` 为配对命中时的来源载荷或 `null`;result 侧块(孤儿,use 已被裁)→ `input = null` + `output` 携带来源载荷(信息不丢,与既有孤儿工具卡片同哲学);两者 `output` 形状 SHALL 为 `AgentToolOutput` 的**加位形态**——`content` 保留字符串位(搜索无文本结果,置空串),`isError` = `error != null`,`search?: { results: WebSearchSource[]; error: string | null }` 承载结构化来源与错误(加位可选,既有消费面零改)。

两路契约 SHALL 为**终态同构 + 过程就地补全**:折叠路(重放 / 收口)与实时路 SHALL 在轮收口后呈同一形状(MUST NOT 出现成对工具卡的分裂或重复);实时流式期间跨消息 tool 配对 SHALL 就地补全——结果事件不另起消息、input 与 output 合住同一条消息(与折叠路同形)。配对视野随新 step 开出重武装,失效残差(结果与 toolUse 之间插入其他 step / 订阅起点晚于 toolUse)SHALL 回退既有占位卡形态并由轮收口以重放折叠纠正,MUST NOT 以「实时路复跑折叠语义」的方式消除(reducer 的配对视野物理上限于当前 step)。视野差异 SHALL 由视野层快照测试显式锁定(同消息配对两视野相等、未携流内视野时跨消息配对两视野可辨差异),MUST NOT 由单一路径 fixture 掩饰。

**id 锚点** SHALL 两路同源:assistant 消息 id = `turn-<turnId>`、提问消息 id = `turn-<turnId>-user`(折叠路与实时路 MUST 算出同一 id,否则收口时 ai-sdk 的 `isContinuation` 判定失配、消息重挂);**补充说明消息 id = `evt-<seq>`**(两路同源;该 id 恒属该轮中段那条 user 事件,MUST NOT 复用 `turn-<turnId>-user`——一个 id 只能对应一条消息);`turnId` 缺席(旧转录 / 无轮归属构造面)时实时路 SHALL 以 `evt-<首事件 seq>` 兜 id,收口折叠以整表替换对齐(MUST NOT 为旧转录造第二套折叠路径)。

保真 SHALL 锁定: `seq` 可考(进消息 metadata 与部件元数据,保序与 key 稳定;delta chunk 元数据携带源 seq);`parentToolUseId` 可考(进部件元数据,子代理归因依赖它);未知事件 MUST NOT 丢弃(一律 `data-raw` 透传原文)。aux 事件(`runStarted` / `systemNotice` / `raw` / `turnDone`)SHALL 维持**逐事件独立 system 消息**(MUST NOT 并入轮 metadata:保真透镜 `AgentRawStream` 依赖逐事件回放,并入即失去数据源)。

穷尽性 SHALL 编译期可探测: `auxEventData` 与 `planBlock` SHALL 以 `const _exhaustive: never` 承接变体穷尽(新增 `AgentEvent` / `AgentBlock` 变体时编译报错提醒,MUST NOT 仅靠 runtime 静默降级 `data-raw`);runtime 未知变体的 `data-raw` 兜底语义照常保留(编译期穷尽 + runtime 兜底两层)。手写事件载荷镜像(如 `AgentRunStartedData` / `AgentSystemNoticeData` / `AgentRawData`)SHALL 从生成绑定派生(`Extract<AgentEvent, { kind: … }>`),MUST NOT 保留无生成物守卫的重复定义(信封加变体时须编译报错)。

> 2026-10-23 回溯修订(无 change 流直修):实时路补流内跨消息配对视野(`eventToChunk` 可选参 `currentMessageToolCalls` + transport 按「最近开件消息」簿记),tool 结果到达即就地补全、不再另起第二条消息;视野失效残差(插入其他消息 / 订阅起点晚于 toolUse)维持占位卡回退,终态仍由轮收口以重放折叠保证。

> 2026-10-23 anthropic-web-search 修订:`AgentBlock` 增 `webSearch` 变体与 `text.citations` 字段;语义层/视野层/发射层各自扩面,**不新增第四种计划变体、不新增 data 部件成员、不改 delta 路与 transport**(搜索活动走既有工具卡管线,引用挂 text 部件 `providerMetadata`)。

> 2026-11-06 agent-stream-single-message 修订:入口 `eventsToUIMessages` → `foldSessionMessages(events, turns)`(按 `turn_id` 分组、轮行挂 `metadata.record`);实时路改「一轮一条 assistant 消息 + step 分段」,事件头与 step 帧收归 transport;`provisionalMessageId` / `runRecordToUIMessage` / `data-run-record` 退役;`deltaPartId` 改 `(seq, part)` 派生。

#### Scenario: 全变体映射

- **WHEN** 以密封五变体 `AgentEvent` 序列(runStarted / message(五 block 变体:text / thinking / toolUse / toolResult / webSearch)/ systemNotice / turnDone / raw)驱动 `foldSessionMessages`
- **THEN** 产出:该轮一条 assistant 消息(部件序为 text、reasoning、tool)、逐事件 aux system 消息(`data-run-started` / `data-system-notice` / `data-run-result` / `data-raw`),`metadata.record` 为该轮轮行;部件顺序与 seq 一致

#### Scenario: delta 路映射

- **WHEN** `eventToChunk` 先后收到 text delta 与 thinking delta 事件(同一 step 内)
- **THEN** 产出 `text-delta` 与 `reasoning-delta` chunk(思考/回复可辨),各自 part id 由该 step 内首个同类 delta 的 `seq` 派生且后续 delta 复用同一 id;本函数不产 `start` / `start-step` / `reset-step`

#### Scenario: 工具同 id 配对

- **WHEN** toolUse(id=`t1`)与 toolResult(id=`t1`)分处不同密封 message
- **THEN** 适配后 `t1` 收敛为单个 tool 部件(input 与 output 同住),视图层无需跨消息扫描配对

#### Scenario: 实时流跨消息工具结果就地补全

- **WHEN** 实时流中密封 assistant(携 toolUse id=`t1`)后,同 id toolResult 以另一事件到达,且其间未插入其他 step
- **THEN** toolResult 事件只产出 `tool-output-available`(无 `start` / `start-step` / `reset-step`、不重投 input),reducer 归约后 `t1` 的 input 与 output 合住同一条消息(无双卡、无第二条气泡、消息 id 仍为 `turn-<turnId>`)

#### Scenario: 搜索块两态与视图层零扫描

- **WHEN** 密封 message 含 `webSearch` use 侧块(id=`srvtoolu_1`)与（另一条消息中）同 id result 侧块
- **THEN** `planBlock` 分别产出 `tool` 计划（use 侧携 `output` 来源载荷、result 侧返回 `null` 不重复呈现）;`foldSessionMessages` 后 `srvtoolu_1` 收敛为单个 `tool-web_search` 部件（`input = { query }`、`output.search.results` 在场）,视图层无需跨消息扫描

#### Scenario: 引用挂 text 部件元数据

- **WHEN** 密封 text 块携 `citations`(两条同 url 的引用)
- **THEN** 对应 text 部件带 `providerMetadata.agent.citations`(两条原样,去重责任在呈现层);`citations` 为空数组或缺席时不挂该键(`providerMetadata` 不出现空壳)

#### Scenario: 保真字段可考

- **WHEN** 检查适配产出的任一 UIMessage
- **THEN** 可从消息 metadata 或部件元数据读出原事件 `seq`,message 部件元数据保留 `parentToolUseId`(含子代理消息的非空归因);aux 事件仍各为独立 system 消息且原文未丢

#### Scenario: 未知事件不丢

- **WHEN** 事件流含未知类型事件(未来引擎新增)
- **THEN** 产出 `data-raw` 部件且原文 JSON 完整保留,适配不报错、不丢事件

#### Scenario: 计划层对拍同形

- **WHEN** 同一 `BlockPlan[]`(text / reasoning / tool 已配对 / tool 未配对四形态)分别喂 `plansToParts` 与 `plansToChunks`(后者经 reducer 归约)
- **THEN** 两路呈现的形状一致(部件类型 / 顺序 / 工具态 / output 载荷逐一相等),对拍不再依赖第三份手写语义投影(`shapeOf` 类辅助退役)

#### Scenario: 视野差异显式锁定

- **WHEN** toolUse 与同 id toolResult 分处两条密封 message(跨消息配对场景)
- **THEN** 视野层快照显式断言: `global` 视野折叠为单个 `output-available` 计划;`local` 视野(未携流内跨消息视野时的纯函数面)产出 `input-available` 计划 + 孤儿卡 `output-available` 计划(差异具体形态被锁定,防扩大);同消息内配对两视野相等

#### Scenario: 收口折叠纠正残差双卡

- **WHEN** 实时流式期间配对视野已失效(结果与 toolUse 之间插入其他 step / 订阅起点晚于 toolUse),跨消息 tool 配对闪现「占位卡 + 结果卡」双卡
- **THEN** 轮收口以重放折叠纠正为单张 `output-available` 工具卡(终态同构),MUST NOT 出现收口后仍双卡或部件重复

#### Scenario: 变体穷尽编译期可探测

- **WHEN** 审查 `auxEventData` / `planBlock` 实现
- **THEN** 两者均以 `const _exhaustive: never` 承接穷尽;新增 `AgentEvent` / `AgentBlock` 变体而漏改时编译报错,runtime 未知事件的 `data-raw` 兜底仍保留

#### Scenario: 按轮分组不依赖 RunStarted

- **WHEN** 转录为一轮不含 `TurnDone` 的停止轮(其轮行 status = `stopped`)紧随一轮正常收口轮
- **THEN** 折叠按信封 `turn_id` 分组:停止轮的 assistant 消息与提问消息在该轮位置、其 `metadata.record` 为 `stopped` 轮行;后续正常轮的轮行 MUST NOT 错位(第 2 轮轮行落在第 2 轮);折叠实现零 `RunStarted` 计数逻辑

#### Scenario: 空内容轮恒产一条消息

- **WHEN** 某轮事件只有 `RunStarted` 与轮行(零 assistant 密封消息,如 ask 失败 / 立即停止)
- **THEN** 该轮仍产出恰一条 assistant 消息(id `turn-<turnId>`、`parts` 为空、`metadata.record` 为该轮轮行);MUST NOT 因 `parts` 为空而缺轮或抛错

#### Scenario: id 锚点两路一致

- **WHEN** 同一轮事件序列分别经实时路(transport chunk 归约)与折叠路(`foldSessionMessages`)处理
- **THEN** assistant 消息 id 均为 `turn-<turnId>`、提问均 `turn-<turnId>-user`,补充说明均 `evt-<seq>`,`turnId` 缺席时实时路以 `evt-<首事件 seq>` 兜 id 并由收口整表替换对齐

#### Scenario: 折叠路呈现轮中段补充说明

- **WHEN** 某轮密封事件序列为 首条 `role = user`(提问,`seq = 3`)→ assistant 密封块 → `role = user`(补充说明,`seq = 9`)→ assistant 密封块 → `TurnDone` 与轮行
- **THEN** 该轮产出三条对话消息且序为 提问(id `turn-<turnId>-user`)→ 补充说明(id `evt-9`,parts 为该 user 事件 text 块直映射)→ assistant(id `turn-<turnId>`,含两段密封块的全部部件);aux system 消息照常逐事件独立;MUST NOT 丢补充说明、MUST NOT 把两条 user 事件合成一条

#### Scenario: 补充说明与提问 id 族不撞

- **WHEN** 同一轮既有提问(user 密封事件)又有两条补充说明(user 密封事件)
- **THEN** 三条 user 消息 id 两两不等(`turn-<turnId>-user` / `evt-<seq₁>` / `evt-<seq₂>`),assistant 消息仍恰一条;收口后重放同一转录产出同一 id 序列

### Requirement: 展示组件族(对话透镜)

> 2026-10-10 回溯修订(无 change 流直修):保真透镜 `AgentTimeline` 撤编,组件族收敛为 `AgentMessages` 单对话透镜——辅助载体(system 角色消息:run-started / system-notice / raw / run-result;2026-11-06 起 `run-record` 退役,轮行改挂回合元数据)整条不进对话呈现;保真面由适配层状态部件(序列与归因字段见「事件适配层」requirement)与调试页页面级「原始 JSONL」切换承载,不再双透镜并行。

`packages/desktop/src/components/agent/` SHALL 提供共享展示组件族,全部 agent 会话页面(explore 会话 / agent 调试 / change 流程抽屉 / 历史重放 / 未来页面)统一消费:

- `AgentSessionView` 会话级唯一入口: 入参 `root` + `sessionId`(+ 可选 `refreshKey` / composer 插槽 / `askAnswer` 应答动作面),内部经通用查询面装配会话并按会话状态挂流(契约见「会话级统一渲染组件」requirement);消费点 MUST NOT 自行拼装消息、轮行或事件流;
- `AgentMessages` 对话透镜: user / assistant 气泡(**一轮一条 assistant 气泡**,部件按到达顺序)、工具对卡、思考折叠、ask_user_question 卡(问题与选项原样可读;应答动作面在场时呈**活卡**、缺席时呈静态只读卡,见「ask 工具卡活卡与应答动作面」);超长 user 提问 SHALL 默认折叠为预览(展开后回到 text 部件的 markdown 渲染,见「超长 user 提问默认折叠」);辅助载体消息(system 角色承载的 data 部件)MUST NOT 进对话呈现,对话透镜 SHALL 基于过滤后列表判定空态;空内容轮的可见性 SHALL 按该轮 `metadata.record.status` 判定而非 `parts` 是否为空(失败 / 停止轮呈轮内状态行,见「轮内状态行与空内容轮可见性」);运行中状态 MUST NOT 在透镜内另立标记(`agent-messages-running` 已退役——运行态由会话元信息徽标与 composer 停止入口承载);
- `AgentInput` composer: prompt 输入（空串禁发;纯空白字符不单独拦截——trim 守卫不在组件侧）、permission-mode 档位（`StandardSelect` 选择器;**缺省隐藏**——`hidePermissionMode` 缺省 `true`，显式 `false` 才呈档位行；`onSend` 的 `permissionMode` 参数位恒保留，隐藏时取缺省 `bypassPermissions`）、发送、停止入口;并 SHALL 提供**整面板禁用态**(`disabled` + 禁用理由文案——输入框与发送同时禁用,理由文案原样呈现),供来源侧按业务判据(如 change 流程运行中 / 归档只读,见 desktop-change-chat)整面板禁发;`running` 语义 SHALL 为「呈停止入口」——发送入口不禁用,运行中（在挂流或库态轮行 `running`）发送 SHALL 入队并软停止当前步（`agent_interrupt`：当前响应与其工具调用收口即停,不开启下一步）,队列在轮收口（库态转非 `running`、在挂流结束、重放不在途）后自动取队首开新轮;队列非空时对话透镜 SHALL 把排队文本逐条并入对话流末尾——由 `buildConversationMessages` 合成 `metadata.queued = true` 的 user 消息（`QueuedPrompt` 携入队序 `id`），呈虚线描边（outline）泡，MUST NOT 另立底部悬浮条;停止与重置 SHALL 清空队列;停止入口 SHALL 只随 `running` 呈现且 MUST NOT 被 `disabled` 隐去(运行中即便整面板禁用仍可从面板停止);`disabled` MUST NOT 复用为「运行中」的第二表达;
- 工具卡注册表: 特化卡(AskUserQuestionCard 等)为可插拔位,未注册工具名回退默认对卡;
- 部件运行态判据: 工具部件的「运行中」呈现 SHALL 以**该轮状态**为准（轮 `status === 'running'`）——轮已终结（`completed` / `failed` / `stopped` / `interrupted`）时，未配对的部件 MUST NOT 呈运行态（`TraceLine` 的运行标记 / shimmer 退场，取 `pending` 或无状态）,因为未配对只说明「没有结果落库」,不说明「正在跑」；`running` 轮内的未配对部件 SHALL 照常呈运行态。判据 MUST NOT 以「工具结果缺席」单独推断运行中;
- 组件族 SHALL 共享底层块渲染件(文本 markdown / 思考折叠 / 工具卡一套实现);滚动 SHALL 由 `components/ui/message-scroller.tsx` 承载——该 shim 内部以 `@tanstack/react-virtual` 渲染**可见窗口切片**,并通过 sticky 吸附层让用户提问常驻(契约见「对话透镜虚拟窗口与用户消息顶部吸附」);消息状态仍留在应用层,MUST NOT 以分页窗口限制进入 DOM 的消息集合(MUST NOT 保留自研历史分页层)。`@shadcn/react` 的 `message-scroller` primitives 已退役,但 `@shadcn/react/questionnaire` SHALL 保留为 ask 卡的表单基础件(由 `components/ui/questionnaire.tsx` shim 消费);该依赖的其余入口 MUST NOT 新增消费者。knip 报出的未用导出 SHALL 删减,且 MUST NOT 新增 `ignoreDependencies` / `ignore` 条目把未用面关成豁免。

调试页的 run 表单 / 历史列表 / JSONL 开关 SHALL 为页面级 chrome,包在共享核心外圈,MUST NOT 强行塞进组件族。

会话呈现形态 SHALL 归一为一个: 交互页(调试 / explore)在 composer 插槽注入自己的 composer(文本组装留来源侧),只读消费点(change 流程抽屉 / 历史重放)不接插槽;三形态历史差异(发起流独占 / 通知重查转录库 / 裸事件折叠无轮行)SHALL 随本次收编退役,MUST NOT 保留第二套会话渲染实现或第二套转录查询 hook。

**应答动作面与 composer 插槽正交**：ask 卡的应答动作面 SHALL 为**第二个独立可选注入位**（`askAnswer`），与 `composer` 插槽互不前置——只读消费点（change 流程抽屉）MAY 只接 `askAnswer` 而不接 `composer`（它需要应答 ask，但仍不提供发送 / 停止），交互页 MAY 两者都接。未接 `askAnswer` 时全部工具卡 MUST NOT 出现应答入口（含历史重放场景）。

#### Scenario: 对话透镜映射

- **WHEN** 会话状态含文本、思考、工具调用与工具结果
- **THEN** `AgentMessages` 按序呈现 markdown 气泡、可展开思考块、成对工具卡,ask_user_question 呈问题与选项可读的卡（无应答动作面注入时为静态只读卡）

#### Scenario: 终结轮的未配对部件不呈运行态

- **WHEN** 渲染一条 `interrupted`（或 `failed` / `stopped`）轮，其中含未配对的工具部件（`input-available`，无结果，如进程在 bash 执行中死亡）
- **THEN** 该部件卡壳不呈运行态（无 shimmer），卡内按「无结果」呈现；同一会话中 `running` 轮的同类部件仍呈运行态

#### Scenario: 辅助载体不进对话

- **WHEN** 会话状态含 run-started / system-notice / raw / run-result 等 system 载体消息
- **THEN** 对话透镜不呈现其任何 data 部件(空态判定基于过滤后列表),seq / `parentToolUseId` 保真仍可考于部件元数据

#### Scenario: composer 运行中发送入队与停止

- **WHEN** 会话处于运行中,用户经 composer 发送一条消息
- **THEN** `AgentInput` 呈现停止入口,发送入口保持可用;该消息入队并软停止当前步（`agent_interrupt` 寻址当前会话,`agent_start` 零发起、本地零提问推入）;排队文本以虚线描边的 user 气泡追加在对话区末尾;当前轮以 `stopped` 收口后队列自动发出（`agent_start` 携队列首条,队列出队）;用户主动停止或重置时队列一并清空

#### Scenario: 会话级入口归一

- **WHEN** 检索全部会话呈现消费点(调试页 / explore 详情 / change 流程抽屉 / 历史重放)
- **THEN** 全部经 `AgentSessionView` 渲染,视图层无折叠入口(`foldSessionMessages`)直调、无自有转录查询 hook、无自有事件流装配

#### Scenario: 只读消费点形态

- **WHEN** change 流程抽屉以只读方式渲染某 WorkerAgent 会话
- **THEN** 组件呈对话透镜与各轮状态(轮行以回合元数据承载、由该轮消息呈现,不再是独立 system 消息),不呈发送 / 停止入口;运行中会话的 delta 流式呈现,收口后与重放形状一致;若来源侧接了 `askAnswer`,该抽屉的 ask 卡可应答而其余动作面仍缺席

#### Scenario: 整面板禁用与理由呈现

- **WHEN** 来源侧以 `disabled = true` 与理由文案渲染 `AgentInput`
- **THEN** 输入框与发送按钮同时禁用(空串禁用之外再叠加整面板禁用)、理由文案可见(用户不会「打了字发不出去」);`running` 的停止入口 SHALL 照常呈现(两标志语义正交,禁用只收发送面不收停止面)

#### Scenario: 两个动作面互不前置

- **WHEN** 某消费点只传 `askAnswer` 而不传 `composer`（或反之）
- **THEN** 只接 `askAnswer` → ask 卡可应答、零发送 / 停止入口；只接 `composer` → 发送 / 停止照常、ask 卡保持静态只读；两者都不传 → 全静态（现状零变化）

### Requirement: 轮内状态行与空内容轮可见性

对话透镜 SHALL 让每一轮在时间线上**可见且带轮状态**，异常与主动停止 MUST NOT 表现为「界面只是不再增长」：

- **每轮恒一条 assistant 消息**：折叠与实时两路 SHALL 都按轮产出恰一条 assistant 消息（id `turn-<turnId>`），空内容轮不例外；轮状态 SHALL 只从该消息的 `metadata.record.status` 读取（MUST NOT 从 `parts` 是否为空反推轮状态）。
- **状态行（`parts` 为空时）**：`status = failed` SHALL 呈现状态行——**友好错误标题 + 可展开的原始错误原文**（原文取自 `metadata.record.error` 与该轮 `api_error` 通知，缺失时回退通用标题）；`status = stopped` SHALL 呈现「已停止」行；`status = interrupted` SHALL 呈现「因应用重启中断」行（进程中断的客观终止，与用户主动停止可辨；MUST NOT 复用失败标题及其错误原文展开面——标定记因不是用户需要处置的故障）；`status = completed` 或轮行缺席 SHALL 不渲染。状态行 SHALL 带 `data-testid` 挂钩（供测试与来源侧定位），MUST NOT 依赖样式类名查询。
- **`parts` 非空时**：SHALL 只呈现正常气泡（思考 / 正文 / 工具卡），MUST NOT 额外叠加状态行；轮失败/停止的事实仍可由 `metadata.record` 与顶部提示读出。
- **顶部失败横幅边界**：会话级入口的失败横幅 SHALL 只表达「最新一轮**失败**」（`status = failed`），`stopped` MUST NOT 触发该横幅（用户主动停止不是运行失败）；两处提示并存不冲突（横幅 = 全局最新状态，状态行 = 该轮位置）。
- **过滤单一来源**：对话透镜的可见性判据 SHALL 只在一处维护（system 角色过滤 + 空内容轮按轮状态判定，状态白名单为 `failed` / `stopped` / `interrupted`），MUST NOT 在其他组件重复实现第二份判据；该判据经 `src/lib/agent-virtual.ts` 的 `buildConversationMessages` 单点实现（过滤后追加 `queued` 合成消息），虚拟窗口的项数 SHALL 基于该组装后列表（MUST NOT 把不渲染的空内容消息计入虚拟列表 `count`）。

#### Scenario: 失败轮空内容呈状态行

- **WHEN** 某轮以 `parts` 空收口，`metadata.record.status = failed`、`error` 携 provider 错误原文
- **THEN** 该轮在时间线该位置呈现状态行：友好标题可见，展开后原始错误原文可见；消息 id 为 `turn-<turnId>`（不参与虚拟列表项数与吸附层几何的错误计数）

#### Scenario: 停止轮空内容呈已停止行

- **WHEN** 用户在运行中点击停止，该轮以 `parts` 空收口、`metadata.record.status = stopped`
- **THEN** 该轮位置呈现「已停止」行（不再是「界面只是不再增长」）；顶部失败横幅 MUST NOT 出现（`stopped` 不算失败）

#### Scenario: 中断轮空内容呈状态行

- **WHEN** 某轮以 `parts` 空收口（进程在工具调用后、首条正文落库前死亡），经启动标定后 `metadata.record.status = interrupted`、`error` 为标定记因
- **THEN** 该轮在时间线该位置呈「因应用重启中断」行（带 `data-testid` 与 `data-status="interrupted"` 挂钩）、可见性判据保留该轮；顶部失败横幅 MUST NOT 出现（中断不是运行失败）

#### Scenario: 空内容 completed 轮不进时间线

- **WHEN** 某轮 `parts` 空且 `metadata.record.status = completed`（或该轮无轮行）
- **THEN** 对话透镜不渲染该轮（无空气泡、无状态行），虚拟列表 `count` 不计入

#### Scenario: 有内容的轮不叠加状态行

- **WHEN** 某轮 `parts` 非空且 `metadata.record.status = stopped`（停止前已产出部分回答）
- **THEN** 该轮只呈现正常气泡（思考 / 正文 / 工具卡按到达顺序），MUST NOT 追加「已停止」状态行；轮状态仍可从消息 metadata 读出

### Requirement: 超长 user 提问默认折叠

对话透镜的 user 气泡 SHALL 对**超长提问**默认折叠，避免长 prompt 独占一屏；短提问 MUST NOT 出现折叠入口：

- **判据**：折叠判定 SHALL 只基于 user 消息的正文文本（全部部件均为 `text` 时拼接成文；部件中含非 `text` 部件时 MUST NOT 折叠——user 气泡只渲染 `text` 部件，非 `text` 部件不参与呈现，user 消息协议面只产 text）。可见行数 SHALL 按「显式换行逐条计 + 单行按固定字符宽折算折行」估算，超过行预算（3 行）即折叠。
- **折叠态**：SHALL 呈按行预算截取的纯文本预览（`whitespace-pre-line`，超出部分以省略号收尾）+ 下方「展开」按钮；折叠态 MUST NOT 渲染 markdown 或部件。
- **展开态**：点开后 SHALL 回到 `text` 部件的 markdown 渲染（与 assistant 共用 `TextBlock`），按钮文案改「收起」，再点回预览态。
- **气泡形态不变**：折叠不改变 user 气泡的容器（整宽泡，常规提问为 tinted；排队消息为 outline 虚线描边）与 `data-testid="chat-bubble"` / `data-role` 钩子；折叠入口 SHALL 带独立 `data-testid` 挂钩供测试与来源侧定位，MUST NOT 依赖样式类名查询。

#### Scenario: 短提问不折叠

- **WHEN** user 消息正文为一两行（未超行预算）
- **THEN** 气泡内直接呈正文，无折叠入口、无预览节点

#### Scenario: 超长提问折叠与展开

- **WHEN** user 消息正文超过行预算
- **THEN** 气泡内呈截断预览（尾部省略号）+ 「展开」；点开后呈全文与「收起」，再点回到预览态

#### Scenario: 非 text 部件的提问不折叠

- **WHEN** user 消息含 `text` 以外的部件
- **THEN** 不折叠，气泡只呈 `text` 部件的 markdown（非 `text` 部件不渲染）

### Requirement: ai-sdk 依赖收口

ai-sdk(`ai` 包)SHALL 锚定 v7 并收口于基建层(适配层、transport、`use-agent-session`、`components/agent/`);业务视图层(`views/` 下页面与 hooks)MUST NOT 直接 import ai-sdk;Rust 层与 store 层 MUST NOT 出现 ai-sdk 概念(`UIMessage` 是纯前端状态模型,`AgentEvent` 信封「线格式 = 落库形态(密封) = DTO 镜像」三位一体随 desktop-agent-execution 能力演进——`MessageDelta` 仅存在于线格式与 DTO 镜像,不进落库形态)。`ChatTransport` / `UIMessageChunk` 等签名变动 SHALL 由适配层与组件族吸收(MUST NOT 波及视图层)。

#### Scenario: import 收口

- **WHEN** 检索 `ai` 包的 import 来源
- **THEN** 仅出现于基建层文件(`lib/agent-adapter.ts`、`lib/agent-transport.ts`、`hooks/use-agent-session.ts`、`components/agent/`),`views/` 与 Rust/store 无 ai-sdk import 或概念

#### Scenario: 信封演进同步

- **WHEN** 审查本变更的 Rust 侧 diff 与 `types/dto.ts`
- **THEN** `AgentEvent` 信封演进(增 `MessageDelta`、TurnDone 口径)经 export-bindings 再生成同步镜像(camelCase 一致),delta 变体不出现在任何落库形态,无 UIMessage 结构倒灌 Rust

### Requirement: web 搜索活动与引用来源呈现

前端 SHALL 把一次云端 `web_search` 呈现为**搜索卡 + 正文引用列表**，并保证「空内容轮按轮状态决定是否可见」：

- **承载部件**：搜索活动 SHALL 复用既有工具卡管线承载为 `tool-web_search` 部件（MUST NOT 新增 `AgentDataParts` 成员、MUST NOT 引入独立 `data-citations` 部件）——`planBlock` 产 `tool` 计划、`planToolPart` 产部件、`plansToChunks` 产 chunk、`BUILD_IN_TOOL_CARDS` 注册特化卡，四段均为既有机械管线（`plansToChunks` 与 `planToolPart` SHALL 零改动）。
- **搜索卡**：`WebSearchCard`（`packages/desktop/src/components/agent/message-cards/blocks.tsx`）标题行 SHALL 呈查询词（`input.query`，缺席时不显）——MUST NOT 出现「正在搜索…」态、MUST NOT 出现超时降级文案、MUST NOT 依赖流内状态切换；body SHALL 呈查询词、来源列表（`title ?? 主机名`，落定后）、错误码（`error` 非空时，与来源列表并存不互斥）。卡片根 SHALL 带 `data-testid="block-web-search"`，查询词行带 `data-testid="block-web-search-query"`，来源列表带 `data-testid="block-web-search-sources"`。判定为「未落定」还是「已落定」仅由 `output` 在场与否决定（无状态文案使两态视觉一致，用户不把「进行中」误读为「加载失败」）。
- **引用列表**：`CitationList` SHALL 挂在正文 text 部件**底部**，条目显示 `title ?? url`，**按 url 去重**；MUST NOT 做行内角标、MUST NOT 做原句高亮。数据来源 SHALL 为 text 部件的 `providerMetadata.agent.citations`（命名空间 `agent`——消费点在 provider 之外，MUST NOT 借用 `anthropic` 命名空间）。
- **外链**：`ExternalLink` SHALL 为**唯一外链调用点**（搜索卡来源与引用列表共用）：仅 `http:` / `https:` 目标的 url SHALL 渲染为可点击链接并经壳侧 opener 打开；其他 scheme（`javascript:`、`file:`、`mailto:` 等）MUST NOT 渲染为链接（降级为纯文本）。壳侧插件注册与 capabilities 权限面见 desktop-app-shell「外链打开插件与 capabilities 最小权限面」。
- **空内容轮可见性**：`AgentMessages` 的过滤判据（`src/lib/agent-virtual.ts` 的 `buildConversationMessages`，同时承接排队消息拼装）SHALL 在既有「system 角色不进对话呈现」过滤之后，按**轮状态**判定空内容 assistant 消息（`parts` 为空）是否呈现——`metadata.record.status` 为 `failed` / `stopped` 时 SHALL 呈现轮内状态行（见「轮内状态行与空内容轮可见性」），为 `completed` 或轮行缺席时 MUST NOT 渲染空气泡；虚拟列表项数 SHALL 基于过滤后列表（不把不渲染的空内容消息计入虚拟列表 `count` 与吸附层几何）。MUST NOT 仅以 `message.parts.length > 0` 作为唯一判据（那会吞掉失败 / 停止轮）。
- **工具卡注册表**：`BUILD_IN_TOOL_CARDS` SHALL 注册内建工具特化卡——`ask_user_question`（静态卡 / 活卡双态）、`web_search`（`WebSearchCard`）、`bash` / `read` / `write`（终端 / 文件读写卡）；`Object.keys` 断言随注册表键面更新。未注册工具名 SHALL 回退默认对卡，且折叠式特化卡与默认对卡 SHALL 共用同一卡根钩子（`data-testid="block-tool-use"` + `data-tool-id`）与结果正文钩子（`data-testid="block-tool-result"`，展开后挂载），使消费方无需区分卡型即可定位；`ask_user_question` 为容器形态（问卷表单根 `data-testid="ask-question-card"`），不带折叠卡的 `block-tool-use` 钩子。
- **两路一致**：实时路（流内）与重放路（库为准）SHALL 收敛到同一卡片形状——实时路 `pause_turn` 期间卡片只显查询词（`output` 未到），轮收口后由重放折叠补出来源列表；`pause_turn` 拆出的两段响应 SHALL 累积在**同一轮同一条 assistant 消息**内（MUST NOT 因拆段产生第二条气泡）；终态一致性由「收口以重放重建」保证（见「会话级统一渲染组件」），MUST NOT 为搜索另立一条收口路径。

> 2026-11-06 agent-stream-single-message 修订:空内容轮可见性判据由 `parts.length > 0` 改为按 `metadata.record.status`(空内容 `failed` / `stopped` 呈轮内状态行,`completed` 不渲染),并明确 `pause_turn` 两段响应累积于同一轮同一条 assistant 消息。搜索卡自身条款(标题行 = 查询词、`title ?? 主机名` 回退、`BUILD_IN_TOOL_CARDS` 注册面与 `block-web-search-query` / `block-web-search-sources` 钩子)按主基线现行口径保留——delta 中该段为较早副本,与本变更自述 `agent-blocks.tsx` / `tool-cards.tsx` 零改动一致,MUST NOT 据其回退。

#### Scenario: 搜索卡标题与两态

- **WHEN** 实时流先到达「仅 use 侧」的搜索块（`pause_turn` 进行中），随后轮收口重放补出配对结果
- **THEN** 两态下标题行均为该查询词；前态 body 只有查询词，后态 body 出现来源列表；全程无「正在搜索…」文案、无状态切换闪烁，且两态都在同一轮的同一条 assistant 消息内

#### Scenario: 来源列表与错误码

- **WHEN** 搜索块携 3 条来源（其中两条同 url）与 `error = "max_uses_exceeded"`
- **THEN** 卡片来源列表按 url 去重后呈 2 条（`title` 缺省时回退主机名），并呈现错误码文本（错误区与来源列表并存）

#### Scenario: 正文引用去重列表

- **WHEN** 一条 text 部件携 `providerMetadata.agent.citations`（含重复 url 与 `title` 缺省项）
- **THEN** 正文底部渲染去重后的引用列表（`title ?? url`），无行内角标、无原句高亮；`citations` 缺席或空数组时 MUST NOT 渲染列表、MUST NOT 渲染空容器

#### Scenario: 非 http 目标不渲为链接

- **WHEN** 搜索来源 url 为 `javascript:alert(1)`、`file:///etc/passwd` 或 `mailto:a@b.c`
- **THEN** 该条目以纯文本呈现（无 `<a>`、无点击打开），不触达 opener 插件

#### Scenario: 空内容 completed 轮不渲染

- **WHEN** 会话状态含一条 `parts` 为空、`metadata.record.status = completed` 的 assistant 消息
- **THEN** 对话透镜不渲染该条（无空白气泡），虚拟列表 `count` 不计入它；其余消息计数与呈现不变

### Requirement: 对话透镜虚拟窗口与用户消息顶部吸附

对话透镜 `AgentMessages` SHALL 以**虚拟窗口**承载任意规模的会话（MUST NOT 以分页窗口限制进入 DOM 的消息集合），并 SHALL 让用户提问以 sticky 吸附层常驻：

- **全量虚拟窗口**：过滤后消息列表 SHALL 整体作为虚拟器的 `count`（`getItemKey` = 消息 `id`，稳定不随滚动变化；`estimateSize` 按角色分型估值）；内容容器高度 SHALL 为虚拟器 `getTotalSize()`，虚拟项以绝对定位 + `translateY(item.start)` 落位，行距与内容容器内边距 SHALL 经虚拟器的 `gap` / `paddingStart` / `paddingEnd` 表达（MUST NOT 依赖 flex `gap` 或内容容器的 CSS padding——sticky 的被夹边界与绝对定位的包含块均为**包含块的 padding box**，而 `border-box` 下容器 `height = getTotalSize()` 会含 padding，两者叠加使末项越出容器、吸附层跨度对不上账目）。滚动条比例 SHALL 由全量账目导出（一次装载、无「加载更早」进度状态；`remaining` / `history-load-hint` / `history-load-complete` / 触顶 `IntersectionObserver` MUST NOT 存在）。
- **用户提问不进虚拟层**：`role = 'user'` 的索引 SHALL 在虚拟层渲染 `null`（不产节点），但其高度账目 SHALL 照常参与 `count` / `estimateSize` / `getTotalSize`；其真实高度 SHALL 由吸附层经 `ResizeObserver` 实测后以 `resizeItem(index, height)` 回填。实测尺寸 ≤ 0 时 SHALL 回落该索引的 `estimateSize`（虚拟项 MUST NOT 折叠为零高）。
- **sticky 吸附与顶走**：全部 `role = 'user'` 消息 SHALL 在吸附层无条件常驻（MUST NOT 按可见范围过滤其挂载；会话中用户提问量本就有界）。第 i 条用户消息的吸附容器 SHALL 为 `position: absolute` + **`top` 定位**（MUST NOT 使用 `transform`——transform 会创建新的包含块，使 sticky 的夹取基准被替换、气泡吸住后永不顶走），其高度 SHALL 为**该轮跨度** `span = 下一用户消息的 start − 本条 start`（末轮 = `getTotalSize() − start`）；容器内层气泡容器 SHALL 为 `position: sticky; top: 0`。于是「最近一条已完全滚出顶部的用户消息」停在视口顶端，「下一轮提问到达包含块底边」即把上一条顶走（**零缓冲**，不做 gutter）。
- **吸附层祖先链约束**：吸附层与其祖先链 MUST NOT 出现 `overflow: hidden` / `overflow: auto` 一类裁剪（会另立滚动容器，吸附基准由视口变成本层 ⇒ 完全不吸附）；滚动视口（`data-slot="message-scroller-viewport"`）的 `contain-content`（`contain: layout paint`）SHALL 保留（不创建包含块，不影响 sticky）。
- **零装饰**：吸附气泡 SHALL 与普通气泡**同一渲染件**（常规提问为同一 tinted 变体；排队消息为同一渲染件的 outline 虚线描边变体），只可多一层不透明 `bg-card` 底衬以防圆角边缘透出下层滚动正文；气泡本体 MUST NOT 加顶部渐隐 / 阴影 / 「上方还有内容」提示层（吸附层容器的抬升阴影由滚动 shim 承担，见「对话透镜虚拟窗口与用户消息顶部吸附」的钩子延续条）。视口既有的 `scroll-fade-b`（**底边**渐隐，`animation-timeline: scroll(self y)` 要求承载元素自身是滚动容器）SHALL 原样留在视口元素上，MUST NOT 迁到内容容器或吸附层。
- **吸附零滚动状态**：吸附判定 SHALL 为纯 CSS 行为——MUST NOT 为吸附引入 `scroll` 事件监听、MUST NOT 维护「当前吸附项」state、MUST NOT 依赖虚拟器可见范围（`range` / `onChange`）。滚回会话顶部时自然无气泡吸顶；无 `role = 'user'` 消息时不渲吸附层。
- **点击吸附气泡回到消息位置**：点击吸附层中的用户消息 SHALL 调用虚拟器 `scrollToIndex(index, { align: 'start' })` 把视口定位到该轮提问的起点；点击气泡内交互元素（`a` / `button` / `input` / `textarea` / `select` / `summary` / `[role="button"]` / `[contenteditable="true"]`）或存在文本选区（`window.getSelection()` 非空）时 MUST NOT 触发跳转。
- **钩子延续**：`data-slot="message-scroller"` / `-viewport` / `-content` / `-item` / `-button` SHALL 保留（既有断言锚点），吸附层容器 SHALL 带独立钩子 `data-slot="message-scroller-sticky"`；气泡 SHALL 继续以 `data-testid="chat-bubble"` + `data-role` 暴露角色（供按角色分查的断言）；`data-autoscrolling`（滚动中状态钩子；滚动条不随之透明——thumb 恒为 `scrollbar-thumb-muted`）与 `data-pending-scroll`（首帧隐形防跳）SHALL 由滚动实例状态与「首次测量完成」标志驱动；虚拟项 SHALL 保留 `[content-visibility:auto]` + `[contain-intrinsic-size]`（单条超长 assistant 仍为单虚拟项，两级机制叠加）。
- **贴底跟随**：新消息追加时的贴底跟随 SHALL 由虚拟器的端锚定能力（`anchorTo: 'end'` + `followOnAppend` + `scrollEndThreshold`）承担；用户上滑后 MUST NOT 被强制拽回底部，回到底部后恢复跟随。
- **首帧与换会话贴底**：对话透镜**首次挂载即非空、或由空变非空**（`0 → N`，历史重放 / 新会话首轮）与**切换会话**（同一实例的消息集合换成另一会话）两种情形，视口 SHALL 都落在内容末端（贴底）——端锚定只在选项变更且滚动元素已挂载时生效、首帧 `initialOffset` 缺省 0，故这两种情形的贴底 MUST NOT 依赖 `anchorTo: 'end'`，MUST NOT 依赖一次性「首次贴底」闩（那会把换会话漏掉）。复位 SHALL 由滚动承载 shim 依**复位键**发起：复位键由应用层经 `src/lib/agent-virtual.ts` 的 `conversationIdentity` 从消息集合导出（首条携 `metadata.record.sessionId` 的消息的会话 id，全体缺席时为 `null` = 未知），作为 shim 的可选入参 `resetKey` 传入。复位条件 SHALL 恰为二者之一：①消息集合首次非空或由空变非空；②**两端所给 `resetKey` 均非 `null` 且不相等**。命中即在 layout 阶段（浏览器绘制前）调一次 `scrollToIndex(count − 1, { align: 'end' })`，并由 `data-pending-scroll` 遮住这一跳。复位键的一侧为 `null`（首轮 `record` 落库导致 `null → 已知`，或收口重放导致 `已知 → null`）MUST NOT 触发复位；同一会话内追加（键不变）同样 MUST NOT 触发复位。该机制 MUST NOT 要求上游新增入参（`AgentMessagesProps` 形状不变），MUST NOT 引出 `use-agent-session*` / `agent-session-view` / `src/views/**` 任一文件的改动——复位机制 SHALL 全部落在本变更可改面（`agent-messages.tsx` 与 `components/ui/message-scroller.tsx`）内。

#### Scenario: 千条会话只渲可见切片

- **WHEN** 以 1000 条过滤后消息（含若干空内容 `completed` 轮）挂载对话透镜
- **THEN** DOM 中 assistant 气泡数远小于 1000（仅可见窗口 + overscan），内容容器高度为全量 `getTotalSize()`，零「加载更早」提示、零触顶观察器；空内容 `completed` 轮不参与项数

#### Scenario: 用户消息常驻且虚拟层零节点

- **WHEN** 会话含 12 条用户消息与若干 assistant 消息
- **THEN** 12 条用户气泡全部在吸附层 `data-slot="message-scroller-sticky"` 内（各恰一处），虚拟层虚拟项集合内零 `data-role="user"` 节点；高度账目中用户索引仍占位（`getTotalSize()` 含其高度）

#### Scenario: 完全出顶即吸顶

- **WHEN** 滚动使某轮用户提问整体离开视口顶部（其布局位置在视口之上）
- **THEN** 该气泡停在视口顶端（布局 `top` 不变、DOM 只一份），且吸附过程零 `scroll` 监听、零吸附态 state

#### Scenario: 下一轮顶走上一条

- **WHEN** 继续下滚，使下一轮用户提问容器到达吸附容器的底边
- **THEN** 上一轮吸附气泡被推出视口顶端，下一轮气泡接续吸顶（零缓冲、无重叠、无闪烁）；滚回会话顶部时无任何气泡吸顶

#### Scenario: 高度回填与账目一致

- **WHEN** 吸附层各气泡经 `ResizeObserver` 实测完成（吸顶状态下的实测仍反映布局盒高度）
- **THEN** `resizeItem` 把实测高度回填至对应用户索引，`getTotalSize()` 与实测总和一致，虚拟项之间无重叠、末项底边与内容容器底边对齐

#### Scenario: 零测量回落不塌陷

- **WHEN** 某项的实测尺寸为 0（jsdom 无布局 / 图片未加载的瞬时态）
- **THEN** 该项高度回落为其 `estimateSize` 估值，后续项的 `start` 仍连续、无零高项，不抛错

#### Scenario: 视觉一致且视口样式在案

- **WHEN** 检查吸附气泡与普通气泡、以及滚动视口
- **THEN** 吸附气泡与普通用户气泡同渲染件（仅多一层不透明底衬），气泡本体零渐变 / 零提示层；吸附层容器带 `shadow-lg shadow-black/40` 抬升阴影；视口仍携带 `scroll-fade-b` / `scrollbar-thin` / `scrollbar-thumb-muted` / `scrollbar-gutter-stable` / `overscroll-contain` / `contain-content` 与 `data-slot="message-scroller-viewport"`、`aria-label="对话消息"`；吸附层容器样式不含 `transform`

#### Scenario: 上滑不被拽回底部

- **WHEN** 用户上滑离开底部后，会话继续追加新消息
- **THEN** 视口保持用户当前滚动位置（不被拽回底部）；用户滚回底部后恢复贴底跟随，新消息到达即跟到最新

#### Scenario: 首帧挂载即贴底

- **WHEN** 对话透镜挂载时消息集合为 N 条（N > 0，历史重放或新建会话首轮；含从空集合变为非空的情形）
- **THEN** 视口在浏览器绘制前落到内容末端（用户看到的是最新一轮而非会话开头），`data-pending-scroll` 遮住这一跳（无可见跳动）；该跳由滚动承载 shim 自行发起，MUST NOT 依赖 `anchorTo: 'end'` 的选项变更时机

#### Scenario: 切换会话复位贴底

- **WHEN** 同一对话透镜实例的消息集合从会话 A 换成会话 B（两侧复位键均为已知且不相等，中间不经过空集合，条数可相同）
- **THEN** 视口重新落到会话 B 的内容末端（MUST NOT 停留在 A 遗留的滚动位置）；判据为「两侧复位键均非 `null` 且不相等」——MUST NOT 要求上游新增入参（`AgentMessagesProps` 形状不变），MUST NOT 引出 `use-agent-session*` / `agent-session-view` / `src/views/**` 任一文件的改动；同一会话内追加消息（复位键不变）不触发该复位

#### Scenario: 首轮 record 落库不拽回上滑用户

- **WHEN** 新会话首轮流式期间用户已上滑，该轮收口时 `metadata.record` 首次落库（复位键由 `null` 变为会话 id，消息条数不变）
- **THEN** 视口 MUST NOT 被复位到末端（复位条件只认「首次非空 / 由空变非空」与「两侧键均已知且不等」）；用户当前位置保持，回到底部后恢复贴底跟随

### Requirement: ask 工具卡活卡与应答动作面

`ask_user_question` 工具部件 SHALL 呈**双态卡**（同一组件，按应答动作面在场与否切换），卡内表单以 `@shadcn/react/questionnaire` primitives（经 `components/ui/questionnaire.tsx` shim）承载：

- **卡壳**：卡 SHALL 由 `TraceLine`（标题「提问」，`output` 缺席且**该轮仍在运行**时为 running 图标、`output` 缺席而该轮已终结时为提问图标（运行态退场——未配对不等于在等）、落定后为提问图标 / 错误态）与 `Card` 包裹；问卷表单根 SHALL 带 `data-testid="ask-question-card"`，每问节点带 `data-testid="ask-question"`，每个选项行带 `data-testid="ask-answer-option"`。
- **静态态（未注入动作面）**：问题与选项原样可读、零应答出口——选项行 SHALL 照常呈现（表单行可选中，但无提交入口、无自由文本输入，故零 `onAnswer` 调用）；文案 MUST NOT 承诺「请在下方输入框作答」这类该页面并不成立的引导。
- **活卡态（注入动作面且该部件无结果，且为单问）**：选项 SHALL 呈现为可选的单选行，并 SHALL 提供自由文本输入（`data-testid="ask-answer-input"`）与提交入口（`data-testid="ask-answer-submit"`）；**选项点击本身 MUST NOT 提交**——须经提交入口（或表单 Enter）才投递；提交后 SHALL 在本地即时回落静态（提交与输入入口退场，防连点 / 重复应答），等待下一次 `activeRun` / 部件状态变化复位；空表单（未选项且未输入非空白文本）MUST NOT 提交。
- **应答载荷（单值原文）**：`onAnswer` SHALL 收到**用户原文**——选中的选项值或自由文本，**不是** JSON 字符串。自由文本值 MUST NOT 在组件内 trim 或改写。结构（`{status, answers}` 信封与 `name` 键位）SHALL 由后端 ask 执行体按工具声明铸造（单点，见 desktop-agent-execution「ask 工具协议与阻塞应答通道」）；组件族 MUST NOT 拼装应答 JSON——两处入口（本卡与右栏 `AskCard`）载荷同形。协议一次一问，故载荷恒单值。
- **多问形态只读**：历史转录里的 `questions` 数组形态（旧工具参数面）SHALL 仍可解析呈现（问题与选项逐项可读），即便注入了动作面也 MUST NOT 提供提交入口——当前协议一次一问、应答恒单值，投递一个值会静默丢弃其余问。
- **已应答回填**：工具结果正文为应答信封时，SHALL 按 `answers[<本问 name>]` 回填选中项（选中项可选、其余项禁用）且零应答入口；旧扁平 map（无 `status`，键为该问名）SHALL 同样回填；结果正文既非信封亦非扁平 map（旧线原文应答 / 错误文案）时 MUST NOT 抛错——按无匹配选项呈现选项行原样。
- **不可解析输入**：问题形态无法归一（既非单问也非 `questions` 数组）时 SHALL 呈破坏性提示（标题「无法解析问题」+ 原始输入 JSON），MUST NOT 渲染问卷卡根、MUST NOT 抛错。
- **注入路径**：动作面 SHALL 经 `AgentSessionView` → `AgentMessages` → 工具部件三层**可选 prop** 下行（`askAnswer: { onAnswer: (text: string) => void; pendingToolCallId?: string | null }`）；`AgentToolCardProps` SHALL 增可选 `askAnswer` 位。缺席时各层 MUST NOT 改变任何既有行为（零新渲染、零新 invoke）。
- **问题名来源**：卡内每问的 `name` SHALL 取输入声明的 `name` 字段（协议声明值）；历史转录输入无该字段时回落 `Q1`（与旧扁平 map 的键同源，保证回填仍命中）。
- **活卡判据（精确对账优先，轮状态兜底）**：给出 `pendingToolCallId` 时，仅 `toolCallId` 与之相等的 ask 部件为活卡（其余为静态卡）；未给出时 SHALL 以**该轮 `status === 'running'`** 判活（静态只读消费点无 id 对账面，轮状态是唯一权威）。MUST NOT 以「工具结果缺席即认为在等」判活——崩溃残留的未配对 `tool_use` 与之同形，会让已终结轮的卡呈可应答，用户点了才收到「当前无等待中的 ask」`Err`。该约束 SHALL 由结构保证（判据读轮状态），MUST NOT 仅靠调用侧纪律。
- **应答出口**：应答 SHALL 经消费点注入的 `onAnswer` 回流（通用会话面 = `useAgentSession.answer` → `agent_answer`；change 流程抽屉 = `change_flow_answer`），组件族 MUST NOT 直接 `invoke` 任何命令（组件族不认识业务域，沿用 composer 插槽「动作面由来源侧注入」纪律）。载荷为用户原文单值；后端把它铸成信封后作为工具结果回灌。
- **错误可归因**：应答被后端拒绝（`Err`，如「当前无等待中的 ask」）SHALL 走来源侧既有错误面呈现（会话错误横幅 / 运行控制面板错误行），组件族 MUST NOT 静默吞掉、MUST NOT 自行重试。
- **零回退面变更**：未注册工具名仍回退 `ToolPairCard`；`finish_step` 卡按「finish_step 收口卡呈现」条独立演进（ask 动作面不触达它）。

#### Scenario: 活卡选选项并提交

- **WHEN** 以 `askAnswer` 注入动作面渲染一个 `input-available` 的 `ask_user_question` 部件（单问，`name = "pick"`，`options = ["A","B"]`）
- **THEN** 卡内呈 A / B 两个可选项、一个自由文本输入与提交入口；只点 A 时 `onAnswer` 零调用；再点提交 → `onAnswer('A')` 恰调用一次（用户原文，非 JSON），提交与输入入口随即退场；MUST NOT 直接调用任何 IPC 命令

#### Scenario: 活卡自由文本应答

- **WHEN** 在活卡的自由文本输入框键入「用方案 C」并提交
- **THEN** `onAnswer('用方案 C')` 恰调用一次（组件不 trim、不改写原文、不拼 JSON）；未选项且未输入非空白文本时提交入口不产生调用

#### Scenario: 多问形态（历史转录）呈只读

- **WHEN** 以两问形态（`questions = [Q1, Q2]`，旧工具参数面）注入动作面渲染
- **THEN** 两问的问题与选项 SHALL 逐项可读，但 MUST NOT 出现提交入口或自由文本输入（点击选项不产生 `onAnswer` 调用）——当前协议一次一问，单值载荷无法表达多问应答

#### Scenario: 未注入即无应答出口

- **WHEN** 以不传 `askAnswer` 的方式渲染同一 `ask_user_question` 部件（历史重放 / 只读消费点）
- **THEN** 卡呈问题与选项的可读文本、零提交入口、零自由文本输入、零 invoke；卡内文案不含「请在下方输入框作答」类误导引导

#### Scenario: 已应答回填与历史原文兼容

- **WHEN** 分别在 `output.content = '{"status":"answered","answers":{"pick":"B"}}'`、`output.content = '{"Q1":"B"}'`（旧扁平 map）与 `output.content = '旧线原文'` 下渲染同一部件（`name = "pick"` / 无 `name` 两种输入各一）
- **THEN** 信封按 `answers[<name>]` 回填 B 为选中项、其余选项禁用且零应答入口；旧扁平 map 按同名键回填（输入无 `name` 时键回落 `Q1`）；`旧线原文` 不抛错（不触发 `JSON.parse` 异常），选项行按原样可读、零应答入口

#### Scenario: pendingToolCallId 精确对账

- **WHEN** 一次渲染中有两个 `ask_user_question` 部件且 `pendingToolCallId` 只等于其中之一
- **THEN** 只有 `toolCallId` 相等的那一个是活卡（有提交入口），另一个为静态卡（无提交 / 无输入入口）；`pendingToolCallId` 为 `null` 时全为静态

#### Scenario: 已终结轮的 ask 卡零应答入口

- **WHEN** 以注入形态（不传 `pendingToolCallId`）渲染一条 `interrupted` 轮，其中 `ask_user_question` 部件无结果（进程在停等期死亡遗留）
- **THEN** 该卡呈静态只读（问题与选项可读、无提交入口、无自由文本输入、卡壳无运行态）；点击/提交入口不产生 `onAnswer`；同一会话 `running` 轮的无结果 ask 卡仍为活卡

#### Scenario: 动作面只达 ask 卡

- **WHEN** 以 `askAnswer` 渲染含 `bash` / `read` / `finish_step` / `ask_user_question` 四类部件的会话
- **THEN** 仅 `ask_user_question` 卡获得应答动作面，其余三卡渲染与行为零变化（它们不接收 `askAnswer`）

#### Scenario: 应答被拒可归因

- **WHEN** 后端拒绝一次应答（返回 `Err`）
- **THEN** 该 `Err` 进入来源侧既有错误面（会话错误横幅 / 控制面板错误行）并可读；组件族不重试、不吞错、不改写卡状态

### Requirement: finish_step 收口卡呈现

`finish_step` 工具部件 SHALL 以注册表专用卡（`BUILD_IN_TOOL_CARDS['finish_step']`）承载，按输入载荷分两形态（互斥，均不抛错）：

- **evaluator 形态（checklist）**：输入同时满足 `report` 为字符串且 `items` 为数组时命中——摘要行 SHALL 呈「检查通过」（零未通过项）或「检查 N 项未通过」（N = 真值为假的项数），含未通过项时摘要行带 `error` 状态；body SHALL 为卡片（`report` 经 `TextBlock` 渲染）+ 逐项清单：每项一个 `Checkbox`（勾选态 = `pass` 真值）+ `FieldLabel`（**项 id + 项标题**）+ `FieldDescription`（`evidence` 非空时）。该形态 MUST NOT 渲染工具结果区（`block-tool-result`）。
- **逐项标签形态**：`FieldLabel` SHALL 呈「项 `id` + 项 `title`」——`title` 为非空字符串时在 `id` 后以单个半角空格接标题原文，且 MUST NOT 截断（不省略号、不改写、不丢字符；折行方式由组件自定）；`title` 缺席 / 空串 / 非字符串时 SHALL 只呈 `id`，MUST NOT 补「（无标题）」类占位符、MUST NOT 因此回退 JSON。未通过项的破坏性着色（`text-destructive`）SHALL 覆盖该标签整体（`id` 与标题同时着色）。标题的展示值取自工具调用载荷原文——其权威性由工具体校验守（见 desktop-change-orchestration「checklist 项标题的搬运与权威校验」），前端 MUST NOT 自行反查 prompt、MUST NOT 内置 `id → 标题` 映射表。
- **decision 形态**：`action` 为 `backtrack` / `stop` 时命中——摘要行逐字为 `backtrack → <to>：<reason>` / `stop：<reason>`；其余动作（含历史 `ask`）MUST NOT 产出摘要，按宽容解析回退 JSON 原样；body SHALL 在有结果时呈 `block-tool-result`。
- **宽容解析**：两形态均不匹配时回退 JSON 原样（`<pre>`）且摘要行取 `finish_step`，MUST NOT 抛错；`pass` / `evidence` / `title` 按真值 / 字符串性宽容判定（非布尔值、非字符串不做类型校验、不抛错）。

> show-check-list-title 修订：delta 的 decision 段为较早副本（「`action` 为字符串即命中」并含 `ask：<question>（<options>）` 摘要），与主基线现行口径（`ask` 迁移为独立工具后 `DecisionAction` 只余 `backtrack` / `stop`，历史 `ask` 载荷回退 JSON）及现行实现（`decisionSummary` 两臂）冲突——该段按主基线保留；本变更只涉标题展示与 `title` 的宽容判定。

#### Scenario: evaluator checklist 逐项可读

- **WHEN** 渲染输入 `{ report, items: [{ id: "C1", title: "变更代码中无安全漏洞", pass: true, evidence }, { id: "C2", title: "无遗留调试输出", pass: false, evidence }] }` 的 `finish_step` 部件并展开卡
- **THEN** 摘要行为「检查 1 项未通过」；report 与两项 `id` / `title` / evidence 可见；C1 的 checkbox 为勾选、其 FieldLabel 文本为 `C1 变更代码中无安全漏洞`；C2 为未勾选、其 FieldLabel 文本为 `C2 无遗留调试输出` 且整行标签（id 与标题）带破坏性着色；零 `block-tool-result` 节点

#### Scenario: 标题缺席降级为 id-only

- **WHEN** 分别渲染三形态输入：某 `items` 元素无 `title`、`title` 为空串、`title` 为 `null` / 数字 / 对象（历史转录与非预期形态）
- **THEN** 三形态下卡仍为 checklist 形态（不回退 JSON）、逐项标签只呈该项 `id`、无占位符与 `undefined` / `null` 文本、渲染不抛错；摘要行与 `evidence` 行呈现与既有行为逐字一致

#### Scenario: decision 形态摘要与结果

- **WHEN** 渲染输入 `{ action: "backtrack", to: "test-gen", reason: "覆盖不足" }` 且工具结果在场
- **THEN** 摘要行为「backtrack → test-gen：覆盖不足」；展开后呈工具结果正文；输入非两形态时回退 JSON 原样且摘要行为 `finish_step`

### Requirement: 补充说明动作面与 composer 变体（steer）

前端 SHALL 让**一条正在跑的会话**可被用户补一句（补充说明，steer），且不新开轮：动作走会话级 `agent_steer` 薄包装（见 desktop-agent-execution「运行中会话的补充说明注入（steer 通道）」与「agent 执行命令面」）。本条与「展示组件族(对话透镜)」的 `AgentInput` 契约是**加位关系**：既有默认变体的 `running` 呈停止 / `disabled` 整面板禁用逐字不变，本条只追加变体与动作位；permission-mode 档位行缺省不呈（`hidePermissionMode` 缺省 `true`，见上「`AgentInput` composer」条）。

- **实时路的轮中段 user 消息**：会话状态侧接收 `role = user` 的密封事件时 SHALL 分工——该轮**首条**（该轮提问）沿用既有 id 归一路径（本地副本原地换 id 为 `turn-<turnId>-user`，消息数不增）；**其余** SHALL 以 `evt-<seq>` **追加**为独立 user 气泡，按到达顺序插入（MUST NOT 因「同轮已有同名 id」而丢弃、MUST NOT 复用提问的归一路径——`turn-<turnId>-user` 恒属该轮提问，一个 id 只能对应一条消息）。收口后仍以折叠整表替换收敛，形状与重放一致（折叠口径见「事件适配层(纯函数,保真)」）。
- **headless 动作面**：`UseAgentSessionState` SHALL 增 `steer: (text: string) => void` 与 `steering: boolean`——前者为 `agent_steer(root, session_id, text)` 的薄包装（`root` / `sessionId` 为 null 时 MUST NOT invoke），后者为「已提交、等 ack 回流」的 pending 态（提交置 `true`，ack 成功或 `Err` 落地置 `false`）；`Err` SHALL 进既有 `error` 面呈现（与重放 / 流错误同一条保序合并链），MUST NOT 静默吞掉。既有 `answer` / `stop` / `sendMessage` 语义零改动。
- **composer 插槽动作面**：`AgentSessionActions` SHALL 增 `steer` 与 `steering` 两个字段（**additive**——既有 `running` / `loading` / `send` / `stop` 零改动；未接字段的消费点零影响），使只接 composer 插槽的只读消费点能只取「补充说明 + 停止」两动作。
- **`AgentInput` 补充说明变体**：`AgentInputProps` SHALL 增两个可选位——`hidePermissionMode?: boolean`（缺省 `true`：档位行不呈；显式 `false` 才呈 permission-mode 档位行，`onSend` 的 `permissionMode` 参数位恒保留）与 `pending?: boolean`（缺省 `false`；`true` 时发送入口呈「排队中…」态并禁用防连点，提示文案 SHALL 可辨；输入框与停止入口不受影响，`running` 的停止面照常呈现）。`pending` 缺省时的渲染与语义 MUST NOT 变化。
- **吸附层不另立规则**：补充说明气泡为普通 `role = 'user'` 消息，既有「全部 user 消息无条件常驻吸附层」契约自然覆盖它（一轮内因此可能出现两次吸顶：提问被补充说明顶走、补充说明接续吸顶）——MUST NOT 为补充说明新增第二套吸附判据、MUST NOT 改动 `agent-virtual.ts` 的 `userTurnSpans`。
- **判据不预判**：补充说明的可用性 MUST NOT 由前端判据决定（MUST NOT 依库态 `running`、轮行状态或会话是否存在禁用输入与发送）——后端三种不可送达各有独立 `Err` 文案，前端只负责呈现；`pending` 是「等 ack」的过程态，MUST NOT 被实现成「按运行态禁用」。

#### Scenario: 实时路轮中段补充说明不被吞

- **WHEN** 会话运行中，发送方 / 旁观方经在挂流收到该轮第二条 `role = user` 密封事件（`seq = 9`），该轮提问气泡已在场
- **THEN** 消息列表追加一条 id `evt-9` 的 user 气泡（内容为该事件 text 块），位置按到达顺序（提问之后、后续 assistant 部件所在消息之前）；MUST NOT 因 `turn-<turnId>-user` 已存在而丢弃该事件、MUST NOT 出现两条提问气泡

#### Scenario: 收口后补充说明仍可见

- **WHEN** 含一条补充说明的轮收口，状态以转录重放重建
- **THEN** 重建后该轮仍有 提问 → 补充说明（`evt-<seq>`）→ assistant 三部分，与实时路呈现形状一致

#### Scenario: steer 动作的 null 守卫与 pending 复位

- **WHEN** 调用 headless 的 `steer("先跑 lint")`：分别以在场 / `null` 的 `root` 或 `sessionId`；另在 ack 回流成功与后端 `Err` 两种收尾下观察
- **THEN** 在场时 invoke `agent_steer` 且三参逐字（`root` / `sessionId` / `text`）并置 `steering = true`；`root` 或 `sessionId` 为 null 时零 invoke、零副作用（`steering` 不变）；ack 成功与 `Err` 两种收尾都把 `steering` 置回 `false`，`Err` 文案进 `error` 面

#### Scenario: 补充说明 composer 无档位且呈 pending

- **WHEN** 以 `hidePermissionMode = true`、`pending = true`、`running = true` 渲染 `AgentInput`
- **THEN** 无 permission-mode 档位行；发送入口呈「排队中…」且不可重复提交；停止入口照常呈现可点；输入框仍可编辑

#### Scenario: 已收口步仍可点发送并以后端 Err 说话

- **WHEN** 某步会话已收口（库态无 running 轮行），用户在该步面板输入补充说明并点发送
- **THEN** 发送入口未被前端禁用，调用到达后端并返回 `Err`（「会话已收口」类文案），该文案呈现在会话错误面；MUST NOT 以「此步已收口」类前端判据提前禁用

#### Scenario: 缺省 composer 变体（档位行缺席）

- **WHEN** 既有消费点（explore / archi / change-chat / 调试页）不传 `hidePermissionMode` 与 `pending` 渲染 `AgentInput`
- **THEN** 档位行不呈；发送空串禁用、`running` 呈停止、`disabled` 整面板禁用 + 理由文案逐字不变，`onSend` 的 `permissionMode` 恒为缺省 `bypassPermissions`

### Requirement: bash 工具卡折叠态意图行

`BashCard`（`packages/desktop/src/components/agent/message-cards/tool-cards.tsx`，经 `BUILD_IN_TOOL_CARDS['bash']` 注册）折叠态（未展开的 `TraceCollapsibleTrigger`）SHALL 让用户无需展开即可读到「这条命令要干什么」：

- **折叠态标题**：工具调用输入携非空白 `intent` 时，折叠态标题 SHALL 呈 `Bash · <intent>`——工具名 `Bash` 在前，` · `（空格 + 间隔号 + 空格）分隔，接 `intent` 的 `trim` 后原文（MUST NOT 改写、MUST NOT 折叠内部空白、MUST NOT 追加命令文本或其它推导内容）。
- **历史回落**：`intent` 缺席 / 非字符串 / `trim` 后为空串（旧转录、非 bash 工具形态、异常载荷）时，折叠态标题 SHALL 逐字回落为 `Bash`——MUST NOT 回填 `command` 首行、MUST NOT 补「（无描述）」类占位符、MUST NOT 渲染 `undefined` / `null` / 悬空分隔符、MUST NOT 因此抛错或回退默认对卡。
- **单条省略链**：工具名与意图 SHALL 同处 `data-slot="trace-title"` 的单一文本承载（省略由 `TraceTitle` 内建的 `min-w-0 truncate` 收尾），MUST NOT 另起 `trace-description` 次级位或第二个省略节点（两条省略链会让省略点分裂、视觉上出现双截断）；超长 `intent` SHALL 由 CSS 省略，MUST NOT 在组件内 JS 侧截断 / 改写字数、MUST NOT 引入 tooltip / 换行 / 多行布局。
- **不变量（逐字保留）**：展开态 `code-block-header` SHALL 仍为 `command` 原文、`block-tool-result` 区 SHALL 仍为 `output.content`；`TraceLine status` 三态判据（`output.isError` → `error` / 未配对且轮运行中 → `running` / 否则省略）与 Spinner ↔ TerminalIcon 互斥判据、卡根钩子（`data-testid="block-tool-use"` + `data-tool-id`）、`BUILD_IN_TOOL_CARDS` 键面与声明序 MUST NOT 变化。
- **转录自足**：折叠态标题 SHALL 只由工具调用载荷驱动（`intent` 随 input 落库、重放同形），MUST NOT 新增查询面 / 落库列 / 前端常量映射，MUST NOT 从 `output` 或轮记录反推意图。

#### Scenario: 折叠态呈工具名与意图

- **WHEN** 渲染 input 为 `{ command: "pnpm -C packages/desktop exec vp test run", intent: "跑单测" }` 的 `bash` 工具卡且不展开
- **THEN** `data-slot="trace-title"` 的文本为 `Bash · 跑单测`；折叠态文本不含命令原文；展开后命令栏仍为原命令、结果区仍为输出内容

#### Scenario: 意图缺席回落为工具名

- **WHEN** 分别渲染 `intent` 缺席、`intent` 为空串、`intent` 为非字符串（`null` / 数字 / 对象）三种 input（历史转录与异常载荷）
- **THEN** 三种形态折叠态标题逐字为 `Bash`，无 `·` 残留、无占位符与 `undefined` / `null` 文本、渲染不抛错，卡仍为 bash 特化卡（不回退默认对卡）

#### Scenario: 超长意图单行省略

- **WHEN** 渲染 `intent` 为 200 字长串的 `bash` 工具卡
- **THEN** 文本节点内保留 `intent` 原文（组件侧零截断改写），`data-slot="trace-title"` 为唯一文本承载（零 `trace-description` 节点），省略由 CSS `truncate` 呈现且不换行、不撑破卡容器、不新增 tooltip / `title` 属性

#### Scenario: 状态与展开态零回归

- **WHEN** 对同一 bash 卡分别渲染 `output` 为 `null`（运行中）、正常结果、`isError` 结果三态并展开
- **THEN** `data-status` 与 Spinner / TerminalIcon 互斥判据逐条不变，展开后 `code-block-header` 为命令原文、`block-tool-result` 为结果正文；`BUILD_IN_TOOL_CARDS` 键面与顺序、卡根钩子零变化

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

## Module Contract

### Component: `packages/desktop/src/components/agent/agent-session-view.tsx`（新增）

| 组件 | Props | 描述 |
|------|-------|------|
| `AgentSessionView` | `root: string \| null`；`sessionId: string \| null`；`refreshKey?: number`；`composer?: React.ReactNode`（或 render prop）；`data-testid?` | 会话级唯一渲染入口：经 `sessionDetail` + `agentSessionTranscript` 装配会话，按会话状态（running 轮行）决定是否挂 `agent_session_watch`；单流在挂；轮收口以重放收敛；composer 插槽可选（只读消费点不接） |

### Function: `packages/desktop/src/hooks/use-agent-session.ts`（新增，收编 `use-agent-chat.ts`）

| 函数 | 签名 | 描述 |
|------|------|------|
| `useAgentSession` | `(params: { root: string \| null; sessionId: string \| null; source: string; refreshKey?: number }) => UseAgentSessionState` | 重放装载（密封转录 → `foldSessionMessages(events, turns)`）；状态驱动挂流（running 且无在挂流才订阅，`since_seq` = 镜像最大 seq）；单流在挂；收口以重放收敛（失败回落镜像折叠）；断流重订；`sendMessage` / `stop` 动作面；返回 `messages` / `events` / `session` / `chain` / `loading` / `running`（库态驱动）/ `error` |

### Function: `packages/desktop/src/hooks/use-agent-session.ts`（会话状态侧动作面）

| 函数 / 项 | 签名 / 变化 | 描述 |
|------|------|------|
| `buildMessages` | **删除** | 并入 `foldSessionMessages`；`TurnDone` 计数配轮行的错位实现退役 |
| `sendMessage` | 本地推提问消息（id `turn-<turnId>-user`，事件到达时归一） | 发起流路径的提问气泡来源；body 会话参数面零改动 |
| 订阅流提问 | 收到该轮 `role = user` 密封事件时以 `turn-<turnId>-user` 追加 | 旁观方无本地副本，跳过即丢提问气泡 |
| `UseAgentSessionState` | 形状不变（`messages` / `events` / `session` / `chain` / `loading` / `running` / `error`） | `chain` 仍为轮行镜像（顶部横幅与 `running` 派生读它）；`events` 仍供 `AgentRawStream` 逐事件回放 |

### 退役: `packages/desktop/src/hooks/use-agent-chat.ts`（删）

| 项 | 变化 | 描述 |
|------|------|------|
| `useAgentChat` | 收编进 `useAgentSession` | 单一会话基建；调用点（`views/agent`、`views/explores`）全量切换，MUST NOT 保留双 hook |

### API: `packages/desktop/src/lib/agent-transport.ts`

| 成员 | 签名 | 描述 |
|------|------|------|
| `sendMessages` | `(options) => Promise<ReadableStream<AgentUIMessageChunk>>` | 发送期发起流（`agent_start` + `Channel<AgentRunMessage>`），零空洞；信封 → chunk 经共享簿记单点 |
| `reconnectToStream` | `(options: { chatId, abortSignal?, body?: { root, sessionId, sinceSeq } }) => Promise<ReadableStream<AgentUIMessageChunk> \| null>` | 旁观 / 重挂期订阅流（`agent_session_watch`）；body 参数由 `chat.resumeStream({ body })` 透传，transport 保持无状态；无运行轮时返回 `null` |
| step 分段簿记 | 私有（`start-step` 触发条件：本轮已密封过响应后首个 delta） | 每轮一次 `start`（`turn-<turnId>`）；密封 `Message` → `reset-step` + 追加整块；工具结果就地补全不开新 step；`role = user` 密封事件零 chunk |
| part 簿记 | 私有（`kind → 首个 delta 的 seq`，作用域 = 当前 step） | 取代按 `parentToolUseId` 的跨消息开件簿记；新 step 开出时重武装 |
| `Record` 收口 | 私有（`finish` 携 `messageMetadata: { record }`） | 该轮消息不存在时先 `start` 建消息再 `finish`；删 `enqueueRecord` 独立消息组与 `data-run-record` 部件 |

### Function: `packages/desktop/src/lib/agent-adapter.ts`

| 函数 | 签名 | 描述 |
|------|------|------|
| `AgentToolOutput` | `{ content: string; isError: boolean; search?: { results: WebSearchSource[]; error: string | null } }` | 加位可选（既有消费面零改）；搜索类服务端工具的结构化载荷走 `search` |
| `BlockPlan` | `text` 变体增 `citations?: AgentCitation[]`；`tool` 变体承载搜索（`toolName: 'web_search'`、`input: { query } \| null`） | 三变体不扩面（MUST NOT 新增第四变体） |
| `PairedResults` | `Map<string, PairedOutcome>`（工具结果块 / 搜索来源载荷的联合） | 两视野同形态；块种类自洽 |
| `PairingScope.global` / `local` | 语义扩展（签名不变） | 并入 `webSearch` 块配对：use 侧（`rawUse != null`）为索引源、result 侧（`rawUse == null`）为配对产物；跨消息合并由 `global` 承担（`pause_turn` 拆分场景） |
| `planBlock` | 新增 `webSearch` 分支 | use 侧 → `tool` 计划（配对命中携 `output`，未命中 `output: null`）；result 侧且已配对 → `null`；result 侧且无配对 use → `tool` 计划（`input: null` + `output` 来源载荷） |
| `plansToParts` / `plansToChunks` | 扩 metadata 位（机械映射不变） | text 计划挂 `providerMetadata: { agent: { citations } }`（空数组不挂）；`textChunks` 的 `text-start` 带同一 metadata；tool 分支零改 |
| `foldSessionMessages` | `(events: AgentEvent[], turns: TurnSummary[]) => AgentUIMessage[]` | 重放 / 收口折叠唯一入口（`PairingScope.global`）：按 `turn_id` 分组（旧转录按 `RunStarted` 顺序），每轮提问 + 恰一条 assistant（id `turn-<turnId>`）+ 逐事件 aux system 消息，轮行挂 `metadata.record` |
| `deltaPartId` | `(seq: number, part: 'text' \| 'thinking') => string` | part id 由该 step 内首个同类 delta 的 `seq` 派生（`t-<seq>` / `r-<seq>`）；同一 part 后续 delta 复用（常量语义形态退役） |
| `AgentMessageMetadata` | `{ seq: number \| null; parentToolUseId: string \| null; record?: TurnSummary \| null }` | 消息元数据：保真 + 回合统计载体（`record` 取代 `data-run-record` 部件） |
| `AgentDataParts` | `run-started` / `system-notice` / `run-result` / `raw` | data 部件词汇收窄（`run-record` 成员退役）；`turnDone → data-run-result` 维持 |
| 事件载荷类型 | 由生成绑定派生（`Extract<AgentEvent, { kind: 'runStarted' }>` 等） | 8 个手写镜像退役，信封加变体时编译报错 |
| `eventToChunk` | `(event: AgentEvent, currentMessageToolCalls?: ReadonlySet<string>) => AgentUIMessageChunk[]` | 只产**块 chunk**（delta / 密封块 / 工具补全）；`role = user` 事件零 chunk；事件头与 step 帧（`start` / `start-step` / `reset-step` / `finish`）归 transport；搜索无实时 delta（`AgentDelta` 词汇不扩） |
| 退役 | `eventsToUIMessages` / `runRecordToUIMessage` / `provisionalMessageId` | 由 `foldSessionMessages` / `metadata.record` / `turn-<turnId>` 取代（`knip` 零未用导出） |

### Function: `packages/desktop/src/lib/agent-virtual.ts`（新增）

| 函数 | 签名 | 描述 |
|------|------|------|
| `hasVisibleParts` | `(message: AgentUIMessage) => boolean` | 可见部件判据（`text` / `reasoning` / `tool-<name>` 计入，`data-*` 与 `step-start` 不计）：自 `agent-messages.tsx` 迁出，两个生产消费点——`buildConversationMessages` 与 `AssistantMessage` 的空部件状态行判据（避免判据在两处各写一份） |
| `buildConversationMessages` | `(messages: AgentUIMessage[], queued: readonly QueuedPrompt[]) => AgentUIMessage[]` | 对话透镜组装单点（原 `filterConversation` 更名并扩参）：剔除 `role === 'system'`；空内容 assistant 消息仅 `metadata.record.status` 为 `failed` / `stopped` / `interrupted` 时保留，`completed` 或轮行缺席时剔除；随后把 `queued` 逐条合成 user 消息（id `queue-<id>`、`metadata.queued = true`）追加在末尾；`QueuedPrompt = { id: number; text: string }`（`id` 为入队序，出队不位移） |
| `userTurnSpans` | `(messages: AgentUIMessage[], measurements: { start: number }[], totalSize: number) => { index: number; start: number; span: number }[]` | 吸附层几何：仅为 `role === 'user'` 的索引产条；`span` = 下一条用户消息 `start` − 本条 `start`，末轮 = `totalSize − start`；无用户消息时返回空数组（不渲吸附层） |
| `conversationIdentity` | `(messages: AgentUIMessage[]) => string \| null` | 会话身份（贴底复位键）：取首条携 `metadata.record.sessionId` 的消息的会话 id；全体缺席（流式首轮未收口 / 尚无 `record`）返回 `null` = 未知。同一会话的追加 / 流式增长不改变返回值，换会话必变；`null` 不参与换会话判定（两侧均非 `null` 才比较），故首轮收口（`null → 已知`）不会把上滑用户拽回底部 |

### Component: `packages/desktop/src/components/ui/message-scroller.tsx`（改）

| 组件 / 导出 | Props / 变化 | 描述 |
|------|------|------|
| `MessageScrollerProvider` | 新：`count` / `estimateSize` / `getItemKey` / `renderItem` / `renderSticky` / `resetKey`（+ 可选 `overscan` / `gap` / `scrollEndThreshold`） | 持有 `useVirtualizer` 实例并向子层供 context；取代 `@shadcn/react` 的模式机与 `autoScroll` / `defaultScrollPosition` / `scrollPreviousItemPeek` 入参；首帧贴底与换会话复位由本件内的 layout 阶段 effect 发起（条件：消息集合首次非空 / 由空变非空，或两侧 `resetKey` 均非 `null` 且不等，见「首帧与换会话贴底」），复位能力不外溢为上游入参；`resetKey` 只影响复位时机，MUST NOT 参与虚拟器选项的身份判定 |
| `MessageScrollerViewport` | 结构不变（`data-slot` / `aria-label` / 类名全保留） | 滚动容器：`scroll-fade-b`（底边渐隐，必须留在本元素）/ `scrollbar-thin` / `scrollbar-gutter-stable` / `overscroll-contain` / `contain-content`；`data-autoscrolling` 由虚拟器 `isScrolling` 驱动、`data-pending-scroll` 由首测完成标志驱动 |
| `MessageScrollerContent` | 高度改由虚拟器 `getTotalSize()` 提供 | 绝对定位的项容器（`position: relative`）；行距与内边距由虚拟器的 `gap` / `paddingStart` / `paddingEnd` 承担（`flex gap-6` 与调用点传入的 `p-3` 一并退役——`border-box` 下 padding 计入 `height`，会使末项越出容器且吸附层跨度与 `getTotalSize()` 账目不符） |
| `MessageScrollerItem` | 保留 `data-slot` 与 `[content-visibility:auto]` / `[contain-intrinsic-size]`；定位改 `position:absolute` + `translateY(start)`；入参 `messageId` / `scrollAnchor` 退役（改由虚拟器索引驱动）；新增 `measureElement` 零测量回落估值 | 可见窗口切片项；零测量回落使 jsdom 与瞬时态不塌陷 |
| `MessageScrollerSticky`（新） | `index` / `start` / `span` / `children` | 吸附层容器：`position: absolute` + **`top`**（禁 `transform`）+ `data-slot="message-scroller-sticky"`；高度 = `span`；内层点击（非交互元素 / 无文本选区）调 `scrollToIndex(index, { align: 'start' })` |
| `MessageScrollerButton` | `data-active` 判据改 `getDistanceFromEnd() > 阈值` | 到底按钮：可见性与贴底状态互斥（语义等价于原「可滚动且未到底」判定） |
| 首帧/换会话复位 | 新增私有 layout effect：条件 =「首次非空 / 由空变非空」或「两侧 `resetKey` 均非 `null` 且不等」；命中即 `scrollToIndex(count − 1, { align: 'end' })` | 复位由 shim 自理，不外溢为上游入参（见「首帧与换会话贴底」）；`resetKey` 只作复位时机判据，MUST NOT 进入虚拟器选项 |
| 退役 | `useMessageScroller` / `useMessageScrollerScrollable` / `useMessageScrollerVisibility` / `scrollToMessage` 再导出、`@shadcn/react/message-scroller` primitives 依赖 | 三项 hook 与 `scrollToMessage` 在 `src/` 零外部消费者；跳转能力由 `scrollToIndex(index)` 承担（`messageId → index` 查表） |
| 依赖面（修订） | `packages/desktop/package.json` 的 `@shadcn/react` 依赖**保留**；`packages/desktop/src/components/ui/questionnaire.tsx` **保留** | `message-scroller` primitives 退役后该包仍以 `@shadcn/react/questionnaire` 作为 ask 卡表单基础件（经 `components/ui/questionnaire.tsx` shim 消费），故依赖与 shim 均不剪除；knip 报出的未用导出仍按 desktop-app-shell 口径删减，MUST NOT 以 `ignoreDependencies` / `ignore` 条目豁免 |

### Component: `packages/desktop/src/components/agent/agent-messages.tsx`（改）

| 组件 / 项 | 变化 | 描述 |
|------|------|------|
| `useHistoryWindow` | **退役** | 过滤判据抽出为 `buildConversationMessages`（`src/lib/agent-virtual.ts`，当时名 `filterConversation`）；分页窗口与 `remaining` 语义退役 |
| `useTopReachObserver` / `HistoryLoadStatus` / `MESSAGE_PAGE_SIZE` / `HISTORY_PRELOAD_MARGIN_PX` / `topSentinelRef` | **删除** | 触顶 `IntersectionObserver` 与 `history-load-hint` / `history-load-complete` 分支整体退役 |
| 虚拟窗口接线 | 新增 | `count` = `buildConversationMessages(messages, queued).length`；assistant 索引走 `renderItem`，user 索引渲 `null`；`estimateSize` 按角色分型（user 72 / assistant 240 起）；`resetKey` = `conversationIdentity(过滤后列表)`（贴底复位键，见「首帧与换会话贴底」） |
| 吸附层 | 新增 | `renderSticky` 渲染 `userTurnSpans` 的全部条目（每条 user 消息一个 `MessageScrollerSticky` + 内层 `position:sticky; top:0` 的 `UserMessage`）；`ResizeObserver` 实测 → `resizeItem` |
| `AssistantMessage` / `UserMessage`（`message-cards/`）/ `PartView` / `TurnStatusLine` / `ToolPartView` / `citationsOfPart` | 气泡拆分为两渲染件 | 原 `ChatBubble` 拆为 assistant 气泡 `AssistantMessage` 与 user 气泡 `UserMessage`（user 气泡迁至 `message-cards/user-message.tsx`，块渲染件迁至 `message-cards/blocks.tsx` / `tool-cards.tsx`）；块渲染、轮内状态行、工具卡分派和 `memo` 语义零改动（吸附气泡复用同一 `UserMessage`） |
| 三态保留 | 两态 + 运行标记退役 | `agent-messages-loading`（`loading` 且过滤后为空）/ `conversation-empty` 判据与挂钩不变；运行中标记 `agent-messages-running` 与 `running` 入参已退役（运行态由会话元信息徽标与 composer 停止入口承载） |

### Component: `packages/desktop/src/components/agent/`（呈现层）

| 组件 / 模块 | 变化 | 描述 |
|------|------|----------|
| `message-cards/blocks.tsx`（原 `agent-blocks.tsx`） | 新增 `WebSearchCard` / `CitationList` / `ExternalLink`；`finish_step` 收口卡改逐项清单卡 | 搜索卡标题行为查询词（`data-testid="block-web-search"`）；引用底部去重列表；外链唯一调用点（仅 http(s)）；evaluator 形态呈 `Checkbox` + `Field` 逐项清单（标签含 `id` 与标题；摘要「检查通过 / 检查 N 项未通过」，report 经 `TextBlock`），checklist 形态不呈工具结果区 |
| `message-cards/tool-cards.tsx`（原 `tool-cards.tsx`） | `BUILD_IN_TOOL_CARDS` 注册 `web_search` / `bash` / `read` / `write` / `finish_step` | 注册表可插拔位扩展；未注册回退默认对卡；卡根与结果正文钩子与默认对卡同形；`bash` 特化卡的折叠态标题呈 `Bash · <intent>`（`intent` 缺席 / 非字符串 / 空白回落 `Bash`），展开态命令栏与结果区、注册表键面与卡根钩子不变 |
| `agent-messages.tsx` | `useHistoryWindow` 过滤判据改「system 过滤 + 按 `metadata.record.status` 判空内容轮」（原 `parts.length > 0` 判据退役） | 空内容 `failed` / `stopped` 轮 SHALL 可见（轮内状态行），空内容 `completed` 轮不渲染；虚拟列表项数基于过滤后列表（见上「`agent-messages.tsx`（改）」表）；状态行带 `data-testid` 挂钩（`failed` → 友好标题 + 可展开原文；`stopped` → 「已停止」） |

### 零改动面

| 文件 | 说明 |
|------|------|
| `packages/desktop/src/lib/agent-transport.ts` | 搜索面无新事件类型需转 chunk（本变更的 step 分段簿记与 `Record` 收口见「API」表） |
| `packages/desktop/src/hooks/use-agent-session.ts` | 收口语义（流结束按库内转录重建）已天然覆盖搜索卡两态；会话基建零改动（`messages` 形状、`loading` / `running` 语义不变） |
| `AgentDataParts` | MUST NOT 新增成员（无 `data-citations` / `data-web-search`） |
| `packages/desktop/src/components/agent/agent-error.ts` | `latestAgentFailure` 维持「`stopped` 不算失败」判据，MUST NOT 改造成失败横幅（`stopped` 由轮内状态行承接） |
| `packages/desktop/src/components/agent/message-cards/blocks.tsx` / `agent-input.tsx` / `message-cards/tool-cards.tsx` / `session-panel.tsx` / `agent-session-view.tsx` | 块渲染件、composer、工具卡注册表、面板骨架、会话级入口的入参与插槽形状零改动 |
| `packages/desktop/src/lib/agent-adapter.ts` / `agent-transport.ts` / `parse.ts` | 过滤判据**语义**搬去纯函数，适配层与传输层零改动（`foldSessionMessages` / `eventToChunk` / `deltaPartId` 签名不变） |
| `packages/desktop/src/components/ui/` 其余文件 | `bubble.tsx` / `message.tsx` / `trace.tsx` 等零改动（吸附气泡复用同一组件的 tinted 变体）；消费 search 面零改动；`questionnaire.tsx` 现为 ask 卡表单 shim（保留，见「ask 工具卡活卡与应答动作面」） |
| `.dev-team/architecture/**` | 架构模型零改动（纯函数落 `src/lib/**` 属封闭排除面；`components/agent/` 文件集合与 `components/ui/` 收敛口径不变，元素 / 关系 / 计数复述零漂移） |
| `packages/desktop/src/views/**` | 消费点接线零改动（仍以 `useAgentSession` / `AgentSessionView` 为唯一入口；`AgentRawStream` 继续消费 `state.events`） |
| `packages/desktop/src-tauri/**` / `packages/desktop/src/types/generated/**` | 后端与生成物零改动（信封已有 `turnId`；`Record` 信封与 `agent_session_watch` 语义不变） |

### 既有模块（更新）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/components/agent/` | 展示组件族 | 会话级入口 `AgentSessionView` + 对话透镜 `AgentMessages`(辅助载体 system 消息过滤 + 一轮一条 assistant 气泡 + 空内容轮按轮状态判定)+ `AgentInput` + 工具卡注册表;共享块渲染件;`message-scroller` 滚动承载 |
| `packages/desktop/src/views/explores/hooks/use-explore-session.ts` | 探索链消费面 | 会话域参数(source/sessionId 会话引用)语义等价切换,行为不回退;`sourceRef` 反查退役 |
| Rust 会话域命令面(详见 desktop-agent-execution) | stop 与提前 resolve | 终止命令按运行中的会话活动轮寻址;发起命令提前 resolve;`stopped` 收敛;终态经 Channel 以 `Record` 信封流出;会话订阅命令 `agent_session_watch` 供旁观 / 重挂期挂流 |
| `packages/desktop/src/lib/agent-transport.ts` | 会话参数面透传 | `AgentStartSessionParams` 增 `sourceRef` / `cwd`(派生自生成绑定,无手写镜像);`readSessionParams` 增读两字段(`readNullableString` 复用,非法即 `Err`);`invokeStart` 改**具名解构**调用 `agentStart`(位置索引魔法 1/2/3/4/5/7 退役,尾部增位不再错位) |
| `packages/desktop/src/hooks/use-agent-session.ts` | 参数面与发送 body | `UseAgentSessionParams` 增 `sourceRef?: string \| null` / `cwd?: string \| null`;`sendMessage` body 透传两字段(原 `sourceRef: null` 常量退役,未提供仍为 null) |
| `packages/desktop/src/components/agent/agent-input.tsx` | 禁用态扩展 | 增 `disabled?: boolean` / `disabledReason?: string`(textarea 与发送同时禁用 + 理由文案呈现);`running` 只决定停止入口呈现(发送入口不禁,重复发送由会话层守卫);档位改用 `StandardSelect`;输入区改用 `Textarea` + `Ctrl/Cmd+Enter` 快捷发送 |
| `packages/desktop/src/components/agent/agent-session-view.tsx` | 注入形态入参 | 会话状态面仍由来源侧建 hook 注入;如需向 composer 插槽传禁用态,仅在 `AgentSessionActions` 上增位(additive),MUST NOT 在组件内自判业务禁发 |
| `packages/desktop/src/lib/agent-transport.test.ts` / `hooks/use-agent-session.test.ts` | 透传直测 | 两字段按序到达 invoke;非法值拒绝;未提供时缺省 null 且既有行为不变 |

### 模块增量：ask 工具卡活卡与应答动作面（ask-tool-in-flow）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Component / Function / Type） |
|------|------|------|
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx`（扩） | ask 卡双态（表单化） | `interface AgentToolCardProps` 增 `askAnswer?: { onAnswer: (text: string) => void }`；`AskUserQuestionCard` 以 `@shadcn/react/questionnaire`（经 `components/ui/questionnaire.tsx` shim）承载表单：`TraceLine` + `Card` 卡壳、`data-testid="ask-question-card"` 表单根、`ask-question` / `ask-answer-option` / `ask-answer-input` / `ask-answer-submit` 钩子；可见态下提交上行**用户原文单值**（选项值或自由文本；结构由后端按 `name` 铸造，组件不拼 JSON）；多问形态只读（零提交入口）；已应答按应答信封 `answers[<name>]` 回填、旧扁平 map 兼容、非 JSON 结果不抛错；不可解析输入降级为破坏性提示；`BUILD_IN_TOOL_CARDS` 键面零变更 |
| `packages/desktop/src/components/ui/questionnaire.tsx`（新） | questionnaire shim | shadcn 生成的样式层：`Questionnaire` / `QuestionnaireItem` / `QuestionnaireTitle` / `QuestionnaireChoices` / `QuestionnaireChoice` / `QuestionnaireChoiceDescription` / `QuestionnaireInput` / `QuestionnaireError` / `QuestionnaireActions` / `QuestionnairePrevious` / `QuestionnaireNext` / `QuestionnaireSubmit` 等；底层为 `@shadcn/react/questionnaire` primitives |
| `packages/desktop/src/components/agent/agent-messages.tsx`（扩） | 动作面透传单点 | `AgentMessagesProps` 增 `askAnswer?: { onAnswer: (text: string) => void; pendingToolCallId?: string \| null }`；`ToolPartView` 仅对 `ask_user_question` 名透传（按 `pendingToolCallId` 判活），其余卡零影响 |
| `packages/desktop/src/components/agent/agent-session-view.tsx`（扩） | 两形态同透传 | `AgentSessionViewProps` 增可选 `askAnswer`；自持形态（内部 `useAgentSession`）与注入形态（`session` prop）SHALL 都把 `answer` 动作与 `askAnswer.pendingToolCallId` 合成为同一动作面下行（自持形态可由组件自行提供 `onAnswer = session.answer`，注入形态由来源侧提供） |
| `packages/desktop/src/components/agent/session-panel.tsx`（扩） | 面板骨架合成动作面 | 不需新增 `SessionPanelState` 字段——`SessionPanelState.session` 已是 `UseAgentSessionState`，骨架直接以 `state.session.answer` 合成 `askAnswer` 下传 `AgentSessionView`（archi / change-chat 两处 hook 与面板零改动即得活卡） |
| `packages/desktop/src/hooks/use-agent-session.ts`（扩） | 通用侧应答动作 | `UseAgentSessionState` 增 `answer: (text: string) => void`（`root` / `sessionId` 为 null 时不 invoke；`ipc.agentAnswer(root, sessionId, text)` 的 `Err` 进既有 `error` 面） |
| `packages/desktop/src/views/explores/explore-detail-pane.tsx` / `views/agent/agent-debug-view.tsx`（扩） | 通用会话面接线 | 以 `askAnswer={{ onAnswer: session.answer }}` 注入（archi 与 change-chat 两处经 `SessionPanel` 骨架零改动即得——骨架从 `state.session.answer` 合成） |
| `packages/desktop/src/components/agent/message-cards/tool-cards.test.tsx` / `agent-messages.test.tsx` / `agent-session-view.test.tsx`（测试） | 双态与透传判据 | 活卡选项 + 提交两路应答（载荷为用户原文）/ 空表单不提交 / 提交后回落静态 / 未注入即静态且无旧文案 / 已应答信封回填 + 旧扁平 map 兼容 + 历史原文兼容 / 多问形态只读 / `pendingToolCallId` 精确对账 / 动作面只达 ask 卡 / 两形态透传 |

### 模块增量：运行中发送入队与软停止（agent-send-queue）

> 2026-12-24 修订：排队消息改经 `AgentMessages` 对话透镜拼装为末尾虚线描边 user 泡呈现（`AgentSessionView` 底部悬浮条 `QueuedBanner` 退役），`filterConversation` 更名为 `buildConversationMessages` 并扩 `queued` 入参。

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / Component） |
|------|------|------|
| `packages/desktop/src-tauri/crates/core/agent/src/runner.rs`（扩） | 软停止信号 | `RunHandle` 增 `request_soft_stop()` / `soft_stop_requested()`（独立于 `request_stop` 的置位与观测）|
| `packages/desktop/src-tauri/crates/core/agent/src/kernel.rs`（扩） | 软停止寻址与收敛映射 | `StopRegistry::request_soft_stop(session_id)`（miss 幂等 false）；`drive` 收敛判定把 `soft_stop_requested` 与 `stop_requested` 同臂映射为 `stopped`（不记因）|
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop.rs`（扩） | 步收口处软停止截停 | 工具调用前、续跑间隙、步收口处检查 `soft_stop_requested`：当前步工具调用照常执行；软停止后新声明的工具调用不执行并补 `is_error = false`「已有新消息排队，该调用未执行」假结果（不经 `request_stop` 语义链）；零合成 `TurnDone` |
| `packages/desktop/src-tauri/src/commands/exec/mod.rs`（扩） | 软停止命令面 | `agent_interrupt(root, session_id)` 薄包装（blank root 幂等 Ok；转投 `StopRegistry::request_soft_stop`）|
| `packages/desktop/src/hooks/use-agent-session.ts`（扩） | 发送队列与软停止 | `UseAgentSessionState` 增 `queued: readonly QueuedPrompt[]`（入队序 `id` 不随出队位移）；运行中（`isStreaming` 或库态 `running`）`sendMessage` 入队并 invoke `agent_interrupt`（寻址镜像 id 优先、回落 `sessionId`）；轮收口（非 `running`、非在挂流、重放不在途）后 effect 取队首开新轮；`stop` / `reset` 清空队列 |
| `packages/desktop/src/components/agent/agent-session-view.tsx`（改） | 排队消息下行 | 向 `AgentMessages` 透传 `state.queued`；原底部悬浮条 `QueuedBanner`（`agent-queued-banner` / `agent-queued-item`）退役 |
| `packages/desktop/src/lib/agent-virtual.ts`（改） | 排队消息拼装 | `QueuedPrompt = { id: number; text: string }`；`buildConversationMessages(messages, queued)`：过滤后追加 `queued` 合成的 user 消息（id `queue-<id>`、`metadata.queued = true`）；`filterConversation` 更名并扩参 |
| `packages/desktop/src/components/agent/agent-messages.tsx`（改） | 入参加位 | `AgentMessagesProps` 增 `queued: readonly QueuedPrompt[]`；对话透镜经 `buildConversationMessages` 拼装（排队消息计入虚拟列表 `count` 与吸附层几何） |
| `packages/desktop/src/components/agent/message-cards/user-message.tsx`（改） | 排队泡样式 | `metadata.queued` 的 user 泡取 `Bubble variant="outline"` + 虚线描边（`border-dashed`、`border-muted-foreground/60`）；普通 user 泡维持 tinted |

### 模块增量：补充说明动作面与 composer 变体（steer）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / Component） |
|------|------|------|
| `packages/desktop/src/lib/agent-adapter.ts`（扩） | 折叠路的轮中段 user 消息 | `foldSessionMessages` 不变；`entryToMessages` 的 user 分支改「组内首条 → 提问（`questionMessage`）／其余 → 补充说明（`evt-<seq>`，parts 为 text 块直映射）」，按 `seq` 序排在该轮 assistant 之前；`questionId` 仅用于首条；`assistantMessage` 的 user 跳过逻辑不变 |
| `packages/desktop/src/hooks/use-agent-session.ts`（扩） | headless 补充说明动作 | `UseAgentSessionState` 增 `steer: (text: string) => void` 与 `steering: boolean`；新增 `useSteer(mirrors, sessionId, root)`（与 `useAskAnswer` 同型：null 守卫 + `actionError` 进 `error` 保序链）；`applyUserQuestion` 分化为「首条提问归一 / 其余以 `evt-<seq>` 追加」 |
| `packages/desktop/src/components/agent/agent-session-view.tsx`（扩） | 动作面加位 | `AgentSessionActions` 增 `steer: (text: string) => void` 与 `steering: boolean`（由 `state.steer` / `state.steering` 组装；composer render prop 原样多给两字段，既有插槽忽略即可） |
| `packages/desktop/src/components/agent/agent-input.tsx`（扩） | 补充说明变体 | `AgentInputProps` 增 `hidePermissionMode?: boolean`（缺省 false）与 `pending?: boolean`（缺省 false）；`pending` 时发送呈「排队中…」并禁用、停止面不受影响；默认变体渲染零变化 |

### 模块增量：播种键自证与轮状态驱动的部件 / 状态行判据（session-midturn-history-overwrite）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / Component） |
|------|------|------|
| `packages/desktop/src/lib/agent-transport.ts`（改） | 订阅起点播种键 | `TauriAgentTransport.reconnectToStream`：状态门沿用 `detail.turns`（有无 `running` 轮行）；播种键改由首个实时事件自证（取该 `AgentEvent.turnId`），`detail.turns` MUST NOT 参与选轮 |
| `packages/desktop/src/lib/agent-transport.ts`（改） | 播种形态 | `createPendingSeed` / `PendingSeed`：`expect` / `seedIfMatching` 契约调整（形态 design 定稿）——登记「已装载镜像 + 游标」，首个实时事件到达时以该事件 `turnId` 过滤后一次性预投；仍只投一次、仍不进镜像、仍跨轮不串扰 |
| `packages/desktop/src/lib/agent-virtual.ts`（改） | 可见性白名单 | `buildConversationMessages`（当时名 `filterConversation`）：空内容轮的保留白名单由 `failed` / `stopped` 扩为 `failed` / `stopped` / `interrupted`（中断轮因此可见、状态行可读）；判据单点不变 |
| `packages/desktop/src/components/agent/agent-messages.tsx`（改） | 活卡兜底判据 | `isLiveAsk`：`pendingToolCallId === undefined` 时以该轮 `status === 'running'` 判活，MUST NOT 以 `part.state === 'input-available'`（= 结果缺席）兜底 |
| `packages/desktop/src/components/agent/agent-messages.tsx`（改） | 轮内状态行 | `TurnStatusLine` 增 `interrupted` 支：呈「因应用重启中断」（`data-testid="turn-status-line"` / `data-status="interrupted"`），不进失败标题与错误原文展开面 |
| `packages/desktop/src/components/agent/agent-messages.tsx`（改） | 轮运行态下行位 | `PartView` / `ToolPartView` 增「轮是否仍在运行」下行位：从该轮消息 `metadata.record.status` 取值穿到工具卡（缺省按运行中，保持无轮行的历史转录现状） |
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx`（改） | 卡壳判据 | `AgentToolCardProps` 增可选「轮已终结」位：四张特化卡（Bash / Read / Write / ask_user_question）共用，缺席按运行中处理 |
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx`（改） | `TraceLine status`（四处同形状） | 轮已终结且部件无结果时取 `pending`（或省略）而非 `running`，shimmer 退场；轮运行中沿用现状 |
| `packages/desktop/src/hooks/use-agent-session.ts` | 零改动面 | `running` 派生已是「轮行清单含 `running`」⇒ `interrupted` 天然不派生运行中、不触发订阅 |
| `packages/desktop/src/components/agent/agent-error.ts` | 零改动面 | `latestAgentFailure` 只认 `failed` 与「running 且失败 done」⇒ `interrupted` 天然不触顶部失败横幅（由测试固化该默认） |
| `packages/desktop/src/lib/agent-adapter.ts` | 零改动面 | 事件适配层零改动：本变更不新增事件词汇（中断是库态事实，不是事件） |
| `packages/desktop/src/types/generated/**` | 零改动面 | 仅随 `AgentRunStatus` 值域再生成（见 desktop-workspace-store），chat-infra 侧零手工改动 |

### 模块增量：checklist 项标题展示（show-check-list-title）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Component） |
|------|------|------|
| `packages/desktop/src/components/agent/message-cards/blocks.tsx`（改） | 逐项标签扩位 | `FinishItem` 增 `title` 位：私有入参形态 `{ id: string; title: string \| null; pass: boolean; evidence: string \| null }`，`title` 经 `textOf` 宽容读取（非字符串即 `null`），不新增导出；`CheckListCard` 的 `FieldLabel` 呈 `id`（`title` 在场时追加单个半角空格 + 标题原文），未通过项的 `text-destructive` 覆盖整标签；`Checkbox` / `FieldDescription` / `Field` 结构与 `data-testid`（`block-tool-use` / `data-tool-id` / `block-finish-step-summary` / `block-finish-step-item`）逐字不变，不新增 tooltip / 折叠 / 筛选等交互 |
| `packages/desktop/src/components/agent/message-cards/blocks.tsx`（`FinishStepCard`，判据不变） | 形态判据 | `isCheckListFinish` 仍以「`report` 为字符串且 `items` 为数组」为唯一判据（MUST NOT 加「`title` 在场」类前置条件）；decision 形态与 JSON 回退分支零改动 |
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx` | 零改动面 | `BUILD_IN_TOOL_CARDS['finish_step']` 注册项与键面不变 |
| `packages/desktop/src/lib/agent-adapter.ts` | 零改动面 | `finish_step` 仍是普通工具部件（`tool-finish_step`），配对与输出载荷形状不变 |
| `packages/desktop/src/types/generated/**` | 零改动面 | 本变更不出线新 IPC 类型，`bindings:export` 再生成后零 diff |

### 模块增量：bash 工具卡折叠态意图行（bash-tool-description-param）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Component） |
|------|------|------|
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx`（改） | `BashCard` 折叠态标题扩位 | 新增 `intent` 读取（`textOf(asRecord(input).intent)`，`trim()` 后为空按缺席归一）；标题文本按「`Bash · <intent>` / 回落 `Bash`」两态；`TraceLine` / `TraceIcon` / `TraceTitle` / `TraceCollapsible*` 结构与既有 `status` 判据、`CodeBlock` 展开态逐字不动；不新增导出、不新增 prop |
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx`（`BUILD_IN_TOOL_CARDS`） | 零改动面 | 键面与声明序不变（`bash` 注册项仍指同一 `BashCard`） |
| `packages/desktop/src/components/ui/trace.tsx` | 零改动面 | `TraceLine` / `TraceIcon` / `TraceTitle` / `TraceDescription` / `TraceCollapsible*` 零改动（本变更只消费既有省略语义，`TraceTitle` 内建 `min-w-0 truncate` 为唯一省略链；MUST NOT 新增变体 / prop / 类名分支，MUST NOT 启用 `TraceDescription`） |
| `packages/desktop/src/components/agent/message-cards/blocks.tsx` | 零改动面 | `ReadCard` / `WriteCard` / `EditCard` / `WebSearchCard` / `AskUserQuestionCard` / `FinishStepCard` 零改动 |
| `packages/desktop/src/lib/{agent-adapter,parse}.ts` | 零改动面 | 工具部件管线与 `asRecord` / `textOf` 语义零改动（`intent` 走既有 input 透传） |
| `packages/desktop/src/types/generated/**` | 零改动面 | `ToolUseBlock.input` 仍为自由 JSON，本变更不出线新 IPC 类型，`bindings:export` 再生成后零 diff |
| `packages/desktop/src/views/**` | 零改动面 | 消费点接线零改动（折叠态由工具卡注册表统一承载） |

### 模块增量：会话系统提示词快照的只读可见面（session-preamble-snapshot）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Component / Function） |
|------|------|----------|
| `packages/desktop/src/components/agent/agent-session-view.tsx`（改） | 元信息行入口 + 只读抽屉 | `SessionMeta` 依 `state.session.preamble` 决定是否渲染入口（`data-testid="session-meta-preamble"`）；抽屉复用 `StandardDrawer`，内容全取自 `SessionSummary.preamble`；零取数 / 零订阅 / 零写面 / 不进消息流；抽屉为组件内部实现，`index.tsx` 桶导出与 `AgentSessionActions` / `AgentSessionViewProps` 零变更 |
| `packages/desktop/src/components/agent/agent-session-view.tsx`（抽屉内容，组件内新增） | 快照只读呈现 | 拍存时刻 / 体量（按正文字节数就地算）/ 静态指引 / 正文（`whitespace-pre-wrap` + 等宽 + 可滚动）；只读、零写面 |
| `packages/desktop/src/hooks/use-agent-session.ts`（改） | 状态面消费（零新增字段） | `sessionFromTurn` 的 `SessionSummary` 字面补 `preamble: null`（本地轮行镜像无快照面）；重放路径 `applyReplay` 原样落 `session_detail` 的 `preamble`，收口重放后入口自然出现 |
| `packages/desktop/src/components/agent/session-panel.tsx` | 骨架（**零改动**） | `SessionPanelState` 字段面不变；本能力的新面落在 `AgentSessionView` 元信息行，`note` 槽位优先级不受影响 |

### 模块增量：会话工具面原文的只读可见面（session-tools-fidelity）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `Desktop.Components.Agent.AgentSessionView`（`packages/desktop/src/components/agent/agent-session-view.tsx`） | 元信息行第二入口 + 工具面只读抽屉 | `SessionMeta` 在会话在场时渲染「工具面」入口（`data-testid="session-meta-tool-surface"`，与「系统提示词」并排，MUST NOT 复用 `preamble !== null` 判据）；点击打开组件内私有 `ToolSurfaceDrawer`（`StandardDrawer`，标题「工具面」）：打开时经生成绑定 invoke `session_tool_surface(root, sessionId)` 一次（`root` 取自会话状态面 `UseAgentSessionState.root`；懒取、无轮询、无订阅、无文件读取），加载 / 错误 / 原文三态；头行含措辞（按当前来源与当前版本推导 + evaluator enum 说明）+ `N 项 · 约 M KB`（`TextEncoder` 现算）+ 来源；原文整段 `<pre>`（等宽 / `whitespace-pre-wrap` / `select-text` / 限高滚动），逐项 `name` / `description` / `parameters` 原文；零写面、不进对话流、不按轮切换；开合态组件内 `useState`；不新增导出（`index.tsx` 桶导出与 `AgentSessionViewProps` / `AgentSessionActions` 零变更） |
| `Desktop`（`packages/desktop/src/hooks/use-agent-session.ts`，根路径兜底认领） | 会话状态面携 `root` | `UseAgentSessionState` 增只读字段 `root: string \| null`（`useAgentSession` 将入参 `root` 原样回传，沿既有 `session` 通道结构透出）；`UseAgentSessionParams` 零变更；三处来源 hook 与 `use-explore-session` 源码零改动；注入形态 5 处宿主与 `SessionPanel` 零改动即得 `root` |

#### Component: `packages/desktop/src/components/agent/agent-session-view.tsx`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `SessionMeta` | 增第二入口 | 会话在场即渲染「工具面」按钮（与「系统提示词」入口并排）；无会话不渲染、不占位 |
| `ToolSurfaceDrawer` | 新增（组件内私有） | 打开即懒取一次 `session_tool_surface`（`root` 取自 `UseAgentSessionState.root`）；加载 / `Err` / 原文三态；`<pre>` 整份原文可选中复制、限高滚动；头行措辞与项数 / 体量（`TextEncoder` 现算）与来源；零写面 |
| `AgentSessionView` 导出面 | 零变化 | 不新增导出类型或函数（抽屉为组件内部实现），桶导出与 `AgentSessionViewProps` / `AgentSessionActions` 零变更 |
| `SessionPanelState` | 字段面零改动 | 不新增状态字段（`session: UseAgentSessionState` 结构透出 `root`，见下 `Desktop` 模块） |
| 三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`） | 源码与自有返回字段零改动 | `UseAgentSessionState.root` 沿既有 `session` 通道透出，不开新参数 / 新字段 |

#### Function: `packages/desktop/src/hooks/use-agent-session.ts`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `UseAgentSessionState.root` | 新增只读字段 `root: string \| null` | 会话基建的 workspace root（`useAgentSession` 将入参 `root` 原样回传）；供会话级渲染组件（工具面抽屉）定位所属 workspace 库——注入形态与自持形态一律可得，宿主与 `SessionPanel` 零改动 |
| `useAgentSession` | 签名零变化（返回对象增 `root` 字段） | `UseAgentSessionParams.root` 原样回传；其余字段与行为零变更 |
