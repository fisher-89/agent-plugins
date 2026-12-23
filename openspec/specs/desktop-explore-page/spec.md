# desktop-explore-page Specification

## Purpose

定义 desktop 探索（explore）页面的前端契约：DB 化清单页与新建流程（含清单分组与时间倒序排列）、双栏详情与实时预览、对话区呈现（message-scroller 气泡映射）、会话链与 stance 前导，以及 workspace 切换回列表语义。

## Requirements

### Requirement: 探索清单页与新建流程

前端 SHALL 新增探索清单页（`/explores`）：清单条目 SHALL 来自 store 的 `ExploreRecord` 并按当前 workspace root 过滤，MUST NOT 实时扫目录生成清单。清单条目 SHALL 渲染 `title`（人类可读标题，`title` 恒非空——显式名建档默认 = name、占位建档 = 临时标题「<时间戳>-分析中」，agent 产出标题后经回填覆盖）而非 `name`。新建 SHALL 提供两个入口，两者均为清单页右上角的图标触发器（tooltip 补足语义：`explore-create-open`「创建探索」/ `explore-import-open`「导入探索文档」），MUST NOT 以页内折叠区或页签承载：

- **从已有文档创建**（导入入口）：触发器 SHALL 打开下拉菜单（`DropdownMenu`），经导入扫描列出 explores 目录中未被绑定且 **stem 为 kebab-case** 的 `*.md`（命令层以 store 清单滤除已绑定、再滤除非 kebab stem）；扫描中 SHALL 呈「扫描中…」、空结果 SHALL 呈空态提示、扫描失败 SHALL 以 toast 呈现后端原文（菜单保持空面，不崩）；选中即创建 `ExploreRecord` 绑定该文件（`name` = 文件 stem、`title` 初始 = name，invoke 携显式名），建档失败 SHALL 以 toast 呈现错误原文；
- **新话题**（创建入口）：触发器 SHALL 打开标准对话框（`StandardDialog`，标题「新建探索」，footer「取消 / 提交」），输入**需求自然语言**（多行文本）建档——前端以 `name = null` 调 `create_explore_record`（后端同事务生成占位名 `draft-*` 与临时标题，见 desktop-workspace-store「ExploreRecord 模型与 explore 清单操作面」），MUST NOT 要求用户输入 kebab 名、MUST NOT 由应用预建空文件或落盘 `explore.md`（内容唯一真源在磁盘，笔记由 agent 会话经专用工具定名落盘，见 desktop-agent-execution「会话级工具面注入与 explore 笔记工具」；未落盘期间预览呈空态）。kebab-case 本地校验 SHALL 随新话题入口退役（空白输入 SHALL 于提交时行内拒绝并零 invoke；kebab 过滤仅存导入路径）。建档成功后 SHALL 关窗并携路由 `state.autoPrompt = 需求` 导航进详情（auto-send 见「会话链与 stance 前导」）。

agent 会话中**经专用工具 `create_explore_note` 定名落盘**的笔记 SHALL 随记录 in-place 改名即时进入清单（定名成功结果到达即刷新，不待会话轮终态；文件与记录同名绑定）；**绕过专用工具**（如经 bash 重定向）新建的 explore 文件 MUST NOT 自动进入清单（绑定是显式动作，未导入前于清单隐形）。清单条目 SHALL 提供删除入口（删记录不动磁盘文件；该记录名下的会话 runs 与事件随记录在 store 层同事务级联删除——对话随身份消亡，磁盘笔记文件是唯一保留物）。

#### Scenario: 清单按 workspace 过滤且来自 store

- **WHEN** 用户在 workspace A 下打开 `/explores`，store 中存在归属 A 与归属 B 的 `ExploreRecord` 各若干
- **THEN** 清单仅呈现归属 A 的记录，不发起目录扫描类查询

#### Scenario: 导入绑定（kebab 过滤）

- **WHEN** explores 目录存在 `alpha.md`（未绑定，kebab）、`MyNote.md`（未绑定，非 kebab）与 `beta.md`（已绑定），用户点击导入触发器「导入探索文档」打开下拉菜单
- **THEN** 扫描结果仅含 `alpha`（非 kebab 的 `MyNote` 不列出）；选中后清单出现该条目且再扫描不再列出 `alpha`

#### Scenario: 导入扫描失败与空结果

- **WHEN** 导入扫描以空白或不可读目录失败，或目录内无未绑定 kebab 文档
- **THEN** 前者以 toast 呈现后端原文且下拉保持「扫描中…」空面、页面不崩；后者呈现「没有可导入的文档」空态提示，两者均不发起建档 invoke

#### Scenario: 新话题免命名建档与 autoPrompt 导航

- **WHEN** 用户点击创建触发器「创建探索」，在标为「新建探索」的对话框中以需求文本「调研 API 重试策略」提交
- **THEN** 前端以 `name = null` invoke 建档，store 出现 `ExploreRecord`（`name` 匹配 `draft-*`、`title` 为「<时间戳>-分析中」），`.dev-team/explores/` 目录内 MUST NOT 出现新文件，详情页预览呈空态；对话框关闭，导航至 `/explores/<占位名>` 且路由 `state.autoPrompt` 携需求原文
- **AND** 输入空白时提交被行内拒绝（错误提示在场、零 invoke，对话框留窗；kebab 校验分支不再存在）

#### Scenario: 专用工具定名即时入清单

- **WHEN** agent 在会话中经 `create_explore_note(name="agent-topic", …)` 定名成功
- **THEN** 记录名变为 `agent-topic`，清单在成功结果到达后即以新名呈现（不待 run 终态）；绕过专用工具新建的 `rogue.md` 不进入清单（经导入扫描选中后才出现）

#### Scenario: 清单渲染 title

- **WHEN** 某 `ExploreRecord` 的 `title` 为「API 重试调研」而 `name` 为 `api-retry`
- **THEN** 清单条目显示「API 重试调研」，不显示 `api-retry`

#### Scenario: 删除在途期间的条目按钮状态

- **WHEN** 用户点击某条目的删除入口且删除尚未落定
- **THEN** 该条目的删除按钮呈 loading（`aria-busy="true"` + Spinner）并禁用，重复点击不重复发起 `delete_explore_record`；删除落定后按钮恢复（成功时条目随清单刷新移出，失败时条目保留、按钮可重试）

### Requirement: 双栏详情与实时预览

探索详情页（`/explores/:name`）SHALL 为左右双栏布局（resizable，可拖分界）：左对话区、右文档预览。详情头 SHALL 渲染 `title`。预览 SHALL 经 `explore_doc_path` 派生绝对路径 + 通用 `read_file` 读取磁盘 `explore.md` 并以既有 `MarkdownDocRenderer` 渲染（路径解析按臂单次、读取与 watch 订阅共用）；页面挂载时 SHALL 对当前 explore.md 发起 watch 订阅，收到修改信号后前端防抖再显式重读刷新（数据面无轮询）。目标文件未落盘或已被删除时预览 SHALL 呈空态（记录保留、不报错），且 MUST NOT 呈现「刷新」入口（空态无刷新对象；刷新入口仅在文档在盘时呈现）。记录 `promoted_to` 非空时（已 promote），详情 SHALL 显示「已转变更」徽标与「查看变更」跳转（路由 `/changes/<promoted_to>`），预览区 SHALL 显示已 promote 提示而非继续读 `.dev-team/explores/<name>.md`（笔记已移走）。

#### Scenario: 预览随磁盘刷新

- **WHEN** explore.md 被 agent（或外部编辑器）修改且 watch 信号到达
- **THEN** 前端防抖后发起一次重读（`read_file`）并更新预览，期间无定时轮询

#### Scenario: 未落盘与已删除空态

- **WHEN** 新话题尚未落盘，或磁盘 explore.md 被删除
- **THEN** 预览呈空态、无「刷新」入口，页面不报错；文件（重）出现后经 watch 信号恢复内容（刷新入口随文档在盘呈现）

#### Scenario: promoted 态呈现

- **WHEN** 记录 `promoted_to = Some(change_id)` 时打开该 explore 详情
- **THEN** 详情头显示「已转变更」徽标与「查看变更」跳转（目标 `/changes/<change_id>`），预览区显示已 promote 提示、不再读 `.dev-team/explores/<name>.md`

### Requirement: 对话区呈现

对话区 SHALL 以会话级统一组件 `AgentSessionView`（`components/agent/`，见 desktop-agent-chat-infra）呈现，MUST NOT 保留视图层私有的事件渲染实现、自有转录查询 hook 或自有消息拼装：状态面经统一会话基建（`use-agent-session` + `TauriAgentTransport`），实时流双起点——发送期走 `agent_start` 的 Channel（执行流通道）、旁观 / 重挂期走会话订阅面 `agent_session_watch`（按会话状态决定是否挂流），历史经 `session_detail(root, sessionId)` 单查 + `agent_session_transcript` 重放装载进 UIMessage 状态（收口以重放收敛，终态同构）。呈现面 SHALL 以 `AgentMessages` 对话透镜渲染：user / assistant 消息各成气泡；文本块渲染 markdown、思考块折叠呈现、工具调用渲染为可读卡片并与同 id 工具结果成对呈现（配对收口于适配层）；`ask_user_question` 的 ToolUse SHALL 呈现为静态卡片（问题与选项原样可读）；应答动作面在场时由同一卡片呈活卡（选项 + 自由文本提交，见 desktop-agent-chat-infra「ask 工具卡活卡与应答动作面」）。composer SHALL 采用 `AgentInput`：prompt 输入（permission-mode 档位行缺省隐藏，发送恒携缺省 `bypassPermissions`；显式 `hidePermissionMode = false` 才呈档位选择），运行中发送入队（软停止当前步、轮收口后自动发出，见 desktop-agent-chat-infra「补充说明动作面与 composer 变体」同基建队列契约）并提供停止入口（env 不设参数——运行恒为完整环境）。滚动 SHALL 由 `components/ui/message-scroller.tsx` 承载（见 desktop-agent-chat-infra「对话透镜虚拟窗口与用户消息顶部吸附」）：对话透镜内部以 `@tanstack/react-virtual` 渲染可见窗口切片，用户提问以 sticky 吸附层常驻，MUST NOT 以分页窗口限制进入 DOM 的消息集合；滚动与消息状态仍归组件，本页 MUST NOT 自建滚动容器或列表窗口。

#### Scenario: 四变体气泡映射

- **WHEN** 一次含文本、思考、工具调用与工具结果的运行完成
- **THEN** 对话区按序呈现 markdown 气泡、可展开思考块、工具卡片与成对结果，ask_user_question 卡片问题/选项可读

#### Scenario: composer 发起运行

- **WHEN** 用户在 composer 输入内容并以默认 bypassPermissions 档发送
- **THEN** 以当前 workspace root 为 cwd 发起 `agent_start`，事件实时流入对话区，result 汇总（num_turns / cost / duration / session_id）可读

#### Scenario: 运行中停止

- **WHEN** 会话运行中用户点击 composer 的停止入口
- **THEN** 触发 `agent_stop`，事件流以终止终态收尾且呈现与停止前实时流一致，随后恢复可发送

#### Scenario: 重开重放形状一致

- **WHEN** 用户离开后重新打开该 explore 详情页
- **THEN** 经重放装载重建的对话区呈现与离开前实时呈现形状一致（同一 `AgentSessionView` / `AgentMessages` 透镜渲染）

#### Scenario: 重开时会话仍在运行

- **WHEN** 用户离开后重新打开该 explore 详情页，而该记录会话仍有 running 轮行
- **THEN** 组件先重放已落库转录、再以 `since_seq` 订阅会话实时流续接（token 级增量不缺失于订阅点之后），收口后以重放收敛；MUST NOT 出现重复气泡或缺轮

### Requirement: 会话链与 stance 前导

每个 explore SHALL 对应一条会话链（同一 session 的轮序列即链，按 `started_at` 有序）：打开详情页 SHALL 以记录字段 `ExploreRecord.session_id`（归属 agent 会话 id，建档同事务预建空会话并回写；存量记录经 `ensure_explore_session` 归位补齐）**直查** `session_detail(root, sessionId)` 并重放落库事件还原全部历史；会话尚无轮（建档预建的空会话）则下次发送即其首轮（Continue 开轮，不新铸会话）。按 `source="explore"` + `source_ref` 反查定位链头并沿 `parent_run_id` 回溯的路径 SHALL 退役（前端不再经来源反查会话）。MVP MUST NOT 提供「新会话」动作。发送时 SHALL 将 desktop 内置的精简 explore stance 前导模板拼接进首轮 prompt 头部（模板归属 desktop 包，注释自持单源——原双源对端的插件 `skills/openspec-explore/SKILL.md` 已随插件退役删除）。stance 前导 SHALL 按记录定名状态分两形（判别 = `name` 是否 `draft-` 前缀，前端侧）：

- **命名指令形（占位记录）**：指引 agent 生成 kebab 最终名并经 `create_explore_note(name, content)` 原子定名落盘（引擎侧契约见 desktop-agent-execution「会话级工具面注入与 explore 笔记工具」）；MUST NOT 插值笔记文件路径（路径知识归工具描述与返回值）；含「优先用专用工具而非 bash 造文件」软约束；
- **笔记定位形（已定名记录）**：插值当前 `record.name` 与笔记路径，指引用 `edit` 修改笔记、文件缺失时以 `create_explore_note` 同名补建。

两形 SHALL 共同明示「笔记首行写 `# <标题>`」与「推算变更类型并写约定标记行」两条约定（标记行与首行标题同构，具体格式由 design 定稿）。**auto-send**：建档导航携带的 `state.autoPrompt` SHALL 在「重放装载完成（`!loading`）&& `chain.length === 0` && `state.autoPrompt` 在场」三条件齐备时自动发起首轮发送（stance 前导 + 需求，配一次性消费 ref）；HashRouter 下 back/forward 复现 state 时 `chain.length === 0` 闸门拒发（发出即有轮行），首轮发送失败 `chain` 仍 0 时复现构成一次免费重试（留痕接受）。续话 SHALL 以记录回写的 `session_id` 作为会话引用（`Continue`）发起。双恢复 SHALL 为：文档从磁盘读 + 对话重放该会话落库事件，两者互不依赖对方存在。

#### Scenario: 重开续链双恢复

- **WHEN** 用户完成两轮对话后离开并重新打开该 explore（记录 `session_id` 在案，建档即回写）
- **THEN** 预览从磁盘恢复当前 explore.md，对话区以 `session_id` 直查 `session_detail` 并按序重放该会话全部落库事件；再次发送时以该 `session_id` 续话而非新会话

#### Scenario: 建档后自动发出首轮

- **WHEN** 用户以需求建档并被导航至详情（`state.autoPrompt` 在场），重放装载完成时会话链 `chain.length === 0`
- **THEN** 自动发起首轮发送，prompt = stance 前导（命名指令形）+ 需求原文；已发出（`chain > 0`）后 back/forward 复现 state 不再重发

#### Scenario: stance 按定名状态分形

- **WHEN** 分别查看占位记录（`draft-…`）与已定名记录（`api-retry`）发起 run 的 prompt 原文
- **THEN** 占位形含命名指令（生成 kebab 名并经 `create_explore_note` 定名）且不含任何插值笔记路径；定位形含 `record.name` 与笔记路径及 Edit 指引；调试页发起的 run prompt 不含任一形态的该模板

#### Scenario: stance 注入类型推算约定

- **WHEN** 查看任一 explore 发起 run 的 prompt 原文
- **THEN** stance 前导含「推算变更类型并写约定标记行」约定与判断标准（补测试 / 生成测试用例 → test-only，否则 requirement）；调试页发起的 run prompt 不含该约定

#### Scenario: stance 模板单源自持

- **WHEN** 审查 `src/lib/explore-stance.ts` 的注释头与 stance 前导文本来源
- **THEN** 注释只声明 desktop 包自持单源，MUST NOT 声明与插件 `skills/openspec-explore/SKILL.md` 双源互链或要求「插件源变更走版本 bump + 重建」
- **AND** stance 两形文本与既有注入行为零变化（只改溯源表述）

### Requirement: 免命名定名与改名感知

占位名 SHALL 仅存在于 store 记录名（从未落盘——世上不存在占位名文件路径）；定名 SHALL 唯一经 agent 会话内的 `create_explore_note(name, content)` 原子完成（文件落盘 + 记录 in-place 改名，引擎侧契约见 desktop-agent-execution「会话级工具面注入与 explore 笔记工具」），前端 MUST NOT 提供定名 / 改名入口（`rename_explore_record` 维持不接线）。**改名感知（id 桥）**：详情页 SHALL 在两个时机刷新清单并**按记录 `id`**（in-place 改名不变）重寻记录——① 会话观测到 `create_explore_note` **成功结果**（工具部件成功输出；运行中实时消息与重放历史同样生效）；② run 终态（`running` true→false 既有 effect，兜底）。名变则 `navigate replace(/explores/<新名>)`，`useExploreDoc` 以 name 为依赖自动重订阅新路径（既有机制零改）；刷新与导航之间按旧名寻址 miss SHALL 以既有记录快照兜底，MUST NOT 闪现 MissingRecord 占位。**定名即时收敛**：工具执行体先落盘 + 记录改名、后出结果事件，故成功结果到达时库内已可读新名——前端 SHALL 立即刷新清单与文档，MUST NOT 停留占位名等待 run 终态；重放历史含成功结果而当前记录仍为占位名时（中途离开后重进 / 终态时详情页未挂载）SHALL 在装载时同样对账刷新。同步 SHALL 按工具调用 `id` 幂等（重放 / 重挂不重复触发）；`is_error` 结果 MUST NOT 触发同步（记录未改名，无收敛对象）。**promote 门禁**：记录名为占位前缀时「启动变更」 SHALL 得到后端显式 `Err`（引导先完成会话定名，见 desktop-explore-queries「promote_explore 命令与笔记搬运」）并照既有行内错误呈现；定名后 promote 入口语义不变。

#### Scenario: 原子定名即收敛（运行中）

- **WHEN** agent 首轮经 `create_explore_note(name="api-retry", …)` 定名成功且 run 仍在进行
- **THEN** 记录 `name="api-retry"`（`id` / `session_id` 不变）、磁盘出现 `.dev-team/explores/api-retry.md`、占位名文件不存在；详情页在成功结果到达即刷新清单、URL replace 至 `/explores/api-retry`、watch 重订、预览读新名文件，title 与 workflow_type 回填照常触发（不待 run 终态）

#### Scenario: 定名前保持占位形态

- **WHEN** `create_explore_note` 尚未执行或执行失败而 run 仍在进行
- **THEN** 详情页 URL / watch / 预览停留占位名（预览空态），无报错；成功结果到达后按上一条即时收敛

#### Scenario: 重进对账（重放历史含成功结果）

- **WHEN** 详情页在定名成功后卸载，重进时会话重放历史含成功结果而清单快照仍为占位记录
- **THEN** 装载完成即刷新清单并按 id 桥收敛到新名；重放历史无成功结果（或仅错误结果）时零刷新

#### Scenario: 刷新导航无 MissingRecord 闪现

- **WHEN** 定名成功或 run 终态触发的清单刷新完成后、URL 替换完成前，详情页按旧名（占位名）从清单寻址记录
- **THEN** 以既有记录快照兜底呈现（不闪现 MissingRecord 占位），随 `navigate replace` 完成后按新名寻址

#### Scenario: promote 占位拦截

- **WHEN** 记录名仍为 `draft-*` 时用户点击「启动变更」
- **THEN** 后端显式 `Err`（引导先在会话中完成定名）行内呈现，记录与磁盘零改动；定名后同入口语义与既有 promote 契约一致

### Requirement: workspace 切换回列表

详情页在 workspace 切换（select / 移除当前根 / 添加新根）时 SHALL replace 导航回 `/explores`，MUST NOT 以旧 workspace 的选中名发起新根查询。watch 订阅生命周期 SHALL 即详情页生命周期（卸载即退订）。

#### Scenario: 根切换落清单

- **WHEN** 用户在 `/explores/<name>` 详情页切换到另一 workspace
- **THEN** URL replace 为 `/explores`，清单以新根重取，旧详情与 watch 订阅不再存活

### Requirement: title 回填

详情页 SHALL 在 watch 重读笔记内容后解析首行 `# <标题>`（纯函数 `extractMarkdownTitle`，返回非空白标题或 `None`）：解析结果非空且与 `record.title` 不同时 SHALL 调显式写命令 `update_explore_title(root, name, title)` 回填 store `title`，成功后刷新清单（清单与详情头 title 一致）。回填 SHALL 仅经显式写命令完成，MUST NOT 在读取路径（`read_file`）写入或修改任何文件；解析失败（无标题行）SHALL 保持 `record.title` 不变，不报错。

#### Scenario: 标题解析回填

- **WHEN** 笔记首行为 `# API 重试调研` 而 `record.title` 为 `api-retry`，watch 重读后
- **THEN** 前端调 `update_explore_title` 回填「API 重试调研」，成功后清单与详情头显示新 title；`read_file` 路径零写入

#### Scenario: 无标题行不报错

- **WHEN** 笔记内容无首行 `# 标题`（或标题行空白）
- **THEN** `record.title` 保持原值，无 invoke 调用、无错误呈现

### Requirement: promote 启动变更入口

探索详情页 SHALL 在记录 `promoted_to` 为空时提供「启动变更」入口，并在入口旁提供工作流类型选择器（普通 select，内联实现，MUST NOT 抽共享组件）：默认值 = `record.workflow_type`（推算值），可改 `requirement` / `test-only`。点击后 SHALL 调 `promote_explore(on_event, root, name, workflow_type)`（`on_event` 为 `Channel<CreateProgressEvent>`），成功后刷新清单并停留在详情页（promoted 态随即呈现「已转变更」+ 跳转，MUST NOT 自动导航离开）；返回的 `warnings` 非空 SHALL 以 warning toast 呈现（title 含变更名、body 为警告逐条换行拼接，与新建变更同口径），MUST NOT 静默丢弃。`promoted_to` 非空时 SHALL 不呈现「启动变更」入口。promote 在飞期间 SHALL 呈现与新建变更同口径的桌面级阻塞进度层（固定遮罩 + 含探索名文案 + 后端经 `on_event` Channel 送达的子任务进度清单），类型选择器与入口一并禁用、全桌面不可操作；成功或失败后进度层退场（失败仍行内呈现错误）。后端错误 SHALL 行内呈现（break-all 错误块），用户可改后重试。测试挂钩 SHALL 使用 data-testid，MUST NOT 以样式类名作查询挂钩。

#### Scenario: promote 成功流转

- **WHEN** 用户在草稿态 explore 详情以默认（推算）类型点击「启动变更」且 promote 成功
- **THEN** 清单刷新、记录 `promoted_to` 打标，详情呈 promoted 态（「已转变更」+ 跳转），URL 不离开 `/explores/<name>`；铸出 change 的 `workflow_type` = 用户选择值

#### Scenario: promote 警告呈现

- **WHEN** promote 成功且返回 `warnings` 非空（脏仓 / 依赖引导失败）
- **THEN** 以 warning toast 呈现（title 含变更名、body 为警告逐条换行拼接），详情仍停在 promoted 态、零自动导航

#### Scenario: 改选类型后 promote

- **WHEN** 用户把类型选择器从推算值改为 `test-only` 后点击「启动变更」
- **THEN** `promote_explore(onEvent, root, name, "test-only")` 被调用，铸出 change 的 `workflow_type = "test-only"`

#### Scenario: promote 失败行内呈现

- **WHEN** promote 因笔记未落盘 / 非 kebab name / change 冲突等原因失败
- **THEN** 详情页行内呈现后端错误，记录与笔记零改动，用户可改后重试

#### Scenario: promote 在飞不可操作

- **WHEN** 用户点击「启动变更」且 `promote_explore` 尚未返回
- **THEN** 桌面级进度层在场并逐项呈现后端送达的子任务，类型选择器与入口禁用、全桌面不可操作；成功或失败后进度层退场（失败行内呈现错误）

### Requirement: workflow_type 回填与类型推算解析

详情页 SHALL 在 watch 重读笔记内容后解析约定标记行（纯函数 `extractWorkflowType`，返回 `"requirement"` / `"test-only"` / `null`）：解析结果合法且与 `record.workflow_type` 不同时 SHALL 调显式写命令 `update_explore_workflow_type(root, name, workflow_type)` 回填 store `workflow_type`，成功后刷新清单。回填 SHALL 仅经显式写命令完成，MUST NOT 在读取路径（`read_file`）写入或修改任何文件；解析失败（无约定标记行 / 非法值）SHALL 保持 `record.workflow_type` 不变，不报错。类型选择器的人工改选 SHALL 同样经 `update_explore_workflow_type` 回填落库（沿 title 改即写模式）。

#### Scenario: 标记解析回填

- **WHEN** 笔记含约定标记行 `test-only` 而 `record.workflow_type` 为 `"requirement"`，watch 重读后
- **THEN** 前端调 `update_explore_workflow_type` 回填 `"test-only"`，成功后清单刷新、promote 选择器默认值随动；`read_file` 路径零写入

#### Scenario: 无标记或非法值不报错

- **WHEN** 笔记内容无约定标记行（或标记值非法）
- **THEN** `record.workflow_type` 保持原值，无 invoke 调用、无错误呈现

#### Scenario: 人工改选落库

- **WHEN** 用户在 promote 入口把类型从 `"requirement"` 改为 `"test-only"`
- **THEN** 前端调 `update_explore_workflow_type` 回填 `"test-only"`（改即写），下次进详情仍是改后值

### Requirement: 清单分组与时间倒序

探索清单 SHALL 以记录 `promoted_to` 为唯一分组判据呈现：`promoted_to` 为空归「进行中」组（草稿态探索，含 `draft-*` 未定名占位记录），非空归「已转变更」组（已 promote；记录与笔记的既有孤儿 / 保留语义不变，MUST NOT 因分组变化改动记录）。两组 SHALL 恒按「进行中在前、已转变更在后」呈现，组标题 SHALL 携组名与组内条目计数（照 change 清单「进行中 (n)」既有约定）；清单有记录时两组 `section` SHALL 恒渲染，组内为空 SHALL 呈现占位文案（「无进行中的探索。」/「暂无已转变更。」），MUST NOT 以组缺席表达空集。清单整体零记录时 SHALL 维持既有空态（`explore-list-empty`）且 MUST NOT 渲染分组区（既有 loading / error / empty 三态互斥语义零改）。

组内排序 SHALL 由前端纯函数（`lib/explore-groups.ts` 的 `groupExploreRecords`）确定性完成：按记录 `created_at` 倒序，`created_at` 相等时以 `id` 倒序兜底。排序 MUST NOT 依赖后端 `list_explore_records` 的返回顺序（其后端契约为 `id` 降序，而 `id` 为可复用计数——删记录后新建的探索可拿到更小 `id`，`id` 序会与建档时间序错位）。分组与排序 SHALL 纯读：不改动入参数组、不改动记录字段、不发任何 invoke、不引入轮询。

条目呈现 SHALL 沿用既有契约（`title`、建档时间、删除入口、点击进详情），容器 testid SHALL 保持 `explore-items`（全局唯一，条目顺序 = 组序拼接）且新增分组 testid `explore-group-active` / `explore-group-promoted`。已转变更组条目点击 SHALL 进入既有 promoted 态详情（「已转变更」徽标 + 「查看变更」跳转 `/changes/<promoted_to>`），MUST NOT 在清单内新增直达 change 的入口。promote 成功后经既有清单刷新，该记录 SHALL 自「进行中」组移入「已转变更」组，详情页停留语义 SHALL 零改（MUST NOT 因移组触发导航或卸载详情）。

#### Scenario: 按 promoted_to 分组与组序

- **WHEN** 当前 workspace 的清单含 3 条 `promoted_to = null` 与 2 条 `promoted_to` 非空的 `ExploreRecord`
- **THEN** 「进行中 (3)」组在前、「已转变更 (2)」组在后；两组条目互不串组、并集为清单全集；计数与实际条目数一致

#### Scenario: 组内按建档时间倒序

- **WHEN** 同一组内记录的 `created_at` 与 `id` 顺序相反（乱序 fixture，如 `created_at` 最新者 `id` 最小）
- **THEN** 条目按 `created_at` 倒序呈现（最新建档在前），`created_at` 完全相等时按 `id` 倒序；不按后端返回顺序、不按 `id` 序

#### Scenario: 分组纯读零副作用

- **WHEN** 以同一组记录连续调用两次 `groupExploreRecords`
- **THEN** 两次返回序列一致；入参数组顺序与元素字段在调用前后逐字段相同（不 in-place 排序）；全程无 invoke 调用

#### Scenario: 空组占位与整体空态

- **WHEN** 清单仅有进行中记录时打开 `/explores`；或清单零记录时打开 `/explores`
- **THEN** 前者「已转变更」组照常渲染标题与计数 0 及占位文案「暂无已转变更。」；后者仅呈现 `explore-list-empty` 空态，两个分组 testid 均不在场

#### Scenario: 已转变更条目进既有 promoted 详情

- **WHEN** 用户点击「已转变更」组中某条目
- **THEN** 导航至 `/explores/<name>` 并呈现既有 promoted 态（「已转变更」徽标 + 「查看变更」跳转 `/changes/<promoted_to>`）；清单内无直达 change 的入口

#### Scenario: promote 成功后移组

- **WHEN** 用户在详情页以「启动变更」promote 成功，清单经既有刷新重取且该记录 `promoted_to` 非空
- **THEN** 返回清单时该记录位于「已转变更」组、「进行中」组计数减一；promote 当下 URL 仍停留 `/explores/<name>`（零导航、详情未卸载）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/views/explores/explore-layout.tsx`（新） | 路由布局 | `/explores` 父路由持清单状态（`useExploreList(root)` 单点）并经 `Outlet context` 下传；清单页与详情页共享同一份清单——两页互切不重取清单、不闪缺失态；`useExploreRouteContext` 为取用面 |
| `packages/desktop/src/views/explores/explore-list-view.tsx`（新） | 清单页 + 新建流程 | store 清单按 root 过滤；右上角两个图标触发器（`explore-create-open` / `explore-import-open`，tooltip 补足语义）分别挂新建对话框与导入下拉；删除入口（不动文件，对话随记录级联清）；onCreated 先 refresh 清单再导航携 `state.autoPrompt`；清单数据区经 `groupExploreRecords` 派生两组后分区渲染（`explore-items` 容器内 `explore-group-active` / `explore-group-promoted` 两个 `section`，组标题携计数、组内空渲染占位文案；零记录维持 `explore-list-empty` 且不渲染分组区） |
| `packages/desktop/src/lib/explore-groups.ts` | 清单分组与排序纯函数 | `groupExploreRecords(records: ExploreRecord[]) => { active: ExploreRecord[]; promoted: ExploreRecord[] }`：按 `promotedTo` 二分；组内 `createdAt` 倒序、同刻 `id` 倒序；拷贝后排序（入参只读）；零 IO、零 invoke、零 React 依赖（与 `lib/explore-title.ts` / `lib/explore-stance.ts` 同族） |
| `packages/desktop/src/views/explores/explore-detail-view.tsx`（新） | 详情页（路由页） | 自路由参数派生选中（无本地 state 双轨）：URL 名 find → 快照 id 重寻（id 桥）→ 快照本体兜底；workspace 根切换带旧选中即 replace 落 `/explores`；渲染委托 `ExploreDetailPane` |
| `packages/desktop/src/views/explores/explore-detail-pane.tsx`（原 `explore-detail-view.tsx`） | 双栏详情呈现面 | props 注入 `record` / `list`（零 URL 派生）；resizable 分栏；左对话区右预览；对话区唯一呈现入口为 `AgentSessionView`（`root` + 记录回写的 `sessionId` + `composer` = `<ExploreComposer />`，实时流双起点、滚动与消息状态归组件）；定名即时同步 + run 终态双触发 id 桥（`create_explore_note` 成功结果到达即 refresh → 按 id 重寻 → 名变 `navigate replace`；重放历史含成功结果且记录仍为占位名时装载对账）；预览「刷新」与定名同步共用 doc+list 同点刷新回调；promote 错误行内呈现照旧；对话区滚动承载零改动（虚拟窗口与 sticky 吸附全在 `AgentMessages` / `message-scroller` 内部，本页零滚动代码、零列表窗口状态） |
| `views/explores/components/`（composer / 预览 / 新建对话框 / 导入下拉；`explore-conversation.tsx` 已删） | 呈现件 | 对话区由 `components/agent/AgentSessionView` 承载（私有渲染实现收编，用例随迁组件族测试）；`ExploreComposer`（`running` / `onSend` / `onStop`，testid 前缀 `explore-*`）为 `AgentInput` 薄适配，经 composer 插槽注入；ask_user_question 静态卡片；预览复用 `MarkdownDocRenderer`；预览「刷新」入口仅在文档在盘时呈现（空态无入口） |
| `views/explores/components/explore-create-dialog.tsx`（改） | 新建对话框 | `StandardDialog` 弹窗（标题「新建探索」、footer「取消 / 提交」、trigger 由清单页注入）：需求 textarea（testid `explore-topic-requirement`）以 `name = null` invoke建档；空白提交行内拒绝零 invoke；成功后清空输入并关窗；onCreated 携占位名 + 需求 trim 后回调；错误经 `explore-create-error` 行内呈现（不跨提交残留） |
| `views/explores/components/explore-open-file.tsx`（新） | 导入下拉菜单 | `DropdownMenu`（trigger 由清单页注入，base-ui 触发 props 原样落地）：挂载即 `scan_explores(root)`（root 切换重扫、旧应答取消抑制）；扫描中 / 空态 / 候选三形态（`explore-import-loading` / `explore-import-empty` / `explore-import-item`）；扫描与建档失败经 toast 呈现、不阻断菜单；选中候选以显式名 invoke，成功后 onCreated(entry.name, null) |
| `views/explores/hooks/use-explore-session.ts`（改） | 会话链与刷新编排 | `useExploreSession(root, record, autoPrompt?) => { sessionId, session, send, stop, ... }`；改走 `useAgentSession`（重放装载 + 链参数经 body 穿透）；stance 文本组装与 auto-send 闸门留本 hook（来源侧），首轮 stance 分形调用（占位 → 命名指令形 / 已定名 → 定位形）与三条件 auto-send effect 语义不变；会话 id 经记录回写 / `ensureExploreSession` 补齐后交组件挂流；watch 信号防抖 → `read_file` 显式刷新 |
| `packages/desktop/src/lib/explore-stance.ts`（新） | stance 前导模板 | `buildExplorePrompt` 两形（占位命名指令形 / 已定名笔记定位形）拼接进 explore run prompt 头部；注释**单源自持**（双源互链表述随插件退役删除） |
| `routes.tsx` + `components/app-sidebar.tsx` | 路由与导航 | `/explores` 父路由挂 `ExploreLayout`（index = 清单页、`:name` = 详情页）——两个独立路由组件，清单状态由布局单源下传；`nav-explores` 入口（active 由 URL 派生） |
| `types/dto.ts` | 前端 DTO | `ExploreRecord` / 导入扫描结果，与 store 自有类型一一对应 |
| `views/explores/hooks/use-explore-list.ts`（零改动面） | 清单取数与动作 | 取数与动作面零改：`ExploreListState` 形状不变，分组不在 hook 内派生 |
| `packages/desktop/src-tauri/**`（零改动面） | store 清单读取 | `store::list_explore_records`（及 `store_test`）的 `id` 降序契约原样保留，本变更不下推排序；零新增命令、零 bindings 重生成 |
| `views/explores/explore-detail-view.tsx` + `views/explores/components/`（零改动面） | 详情呈现 | 既有 promoted 徽标 / 查看变更 / 预览 / 会话呈现语义零改；promote 成功后移组不触发导航或卸载详情 |
