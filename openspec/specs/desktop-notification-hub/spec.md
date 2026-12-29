# desktop-notification-hub Specification

## Purpose

定义桌面端**通知旁路**的完整契约：一条通知的词表与扇出点（`Notification` / `trait Sink` / `Hub`，core 侧零基础设施依赖）、两个写入点（前端动作反馈门面 + 后端事件投影）、首批事件白名单与幂等主键、user 维度收件箱的持久化与五命令读面、顶栏铃铛 + 抽屉的呈现面，以及「应用不在场即不可能产生通知」的诚实边界。本能力只管**通知的产生、留存与呈现**：`RunUpdate` / `RunNotice` 的线面与语义、change run 的状态机、sonner 的渲染实现、文件失效信号通道均不在本能力内。

## Requirements

### Requirement: 通知词表与扇出点

后端 SHALL 以独立 core crate（`crates/core/notification`）承载通知词表与扇出点，且该 crate MUST 只依赖 `serde` / `specta`（MUST NOT 依赖 workspace 内任何其它 crate、MUST NOT 依赖 `tauri` / `tokio` / `native_db`）：

- **两 kind**：`NotificationKind::Event`（后端事件）与 `NotificationKind::Feedback`（前端动作反馈）——同一模型两用途，MUST NOT 拆两张表。
- **四 level**：`NotificationLevel::{Info, Success, Warning, Error}`——逐档对位 sonner 的四档呈现，MUST NOT 引入第五档或与 level 正交的 `silent` 类字段。
- **载荷**：`Notification { id, kind, level, message, body: Option<String>, root: Option<String>, source_ref: Option<String>, created_at: i64 }`。`id` 是通知的稳定标识（事件为幂等串，反馈为前端铸造的 UUID）；`root` 是工作区归属字符串（记录自带归属，MUST NOT 依赖跨库 join）；`source_ref` 是触发源的引用（事件为 change id）。**读状态 `read_at` MUST NOT 进载荷**——它是收件箱记录面的字段，投递面是「不可变的一条内容」。
- **出线形态**：`Notification` SHALL 全量出线（`Channel<Notification>` 与命令返回同型），MUST NOT 降位为 kind-only 信号——通知是**内容本身**，与 `RunNotice`（「状态已变、请重查」的失效信号）语义不同。
- **Sink 缝**：`trait Sink { fn deliver(&self, n: &Notification); }` SHALL 为同步、无返回值、非 `async`、无 `Result`——重试 / 退避 / 批量 / 排队全部归 sink 内部，core 侧不 await。
- **扇出点**：`Hub { sinks: Vec<Arc<dyn Sink + Send + Sync>> }` 的 `publish(&self, n: &Notification)` SHALL 顺序遍历全部 sink 各投递一次。
- **三条不变量 SHALL 写在 crate doc 而不靠调用方自觉**：① 一个 sink 失败 MUST NOT 影响其他 sink，MUST NOT 让业务动作失败（通知是旁路）；② 通知 MUST NOT 为自己的失败再发通知（递归禁止）；③ core 只保证「投递一次」，重试 / 退避 / 批量归 sink 内部，同一 sink 内 FIFO、跨 sink 不保证顺序。
- **渠道缝与第二渠道到场**：sink 装配 SHALL 恰三处 —— 落库 sink（驻 `infra/store`）、in-app sink（驻壳，broadcast → `Channel`）、外部 IM 渠道 sink（WPS 协作，驻 `crates/infra/notify-channel`，见「外部 IM 渠道（WPS 协作）投递语义」）；装配顺序 SHALL 为 落库 → in-app → 外部渠道。本能力 MUST NOT 建通用渠道注册表、MUST NOT 引入渠道开关配置键（`KNOWN_KEYS` / `config.schema.json` 零新键）；写文件 / 其他应用 CLI 两渠道 MUST NOT 预铺。

#### Scenario: 一 sink 失败不影响其他 sink

- **WHEN** 装配两个 sink 并让第一个在 `deliver` 中 panic 或以「失败」收场（落库 sink 的 `Err` 路径），随后 `publish` 一条通知
- **THEN** 第二个 sink 仍收到恰一次投递，`publish` 本身不返回错误、不 panic、不重投；业务调用方的返回值与状态零变化

#### Scenario: core 侧零基础设施依赖

- **WHEN** 审查 `crates/core/notification` 的 `Cargo.toml` 与源码
- **THEN** 依赖面只有 `serde` / `specta`（及其 derive），无 `tauri` / `tokio` / `native_db` / 其它 workspace 内部包；源码无 `spawn`、无 `async fn deliver`、无 `Result` 返回的投递面

#### Scenario: 第二渠道到场、其余渠道不预铺

- **WHEN** 检索 `crates/infra/` 与 `crates/core/` 的 crate 清单、`KNOWN_KEYS` 与 `config.schema.json`
- **THEN** 存在且仅存在一个外部渠道 crate（`crates/infra/notify-channel`，WPS 协作）；无 file / cli 渠道实现、无通用渠道注册表、无渠道开关配置键；sink 装配点恰三处（store 落库 / 壳 in-app / 渠道 sink）

#### Scenario: 通知载荷全量出线

- **WHEN** 对一条通知经 `Channel<Notification>` 出线并在前端读其字段
- **THEN** `id` / `kind` / `level` / `message` / `body` / `root` / `source_ref` / `created_at` 逐字段在场且语义与后端一致；`read_at` 不在出线类型中（若出现在生成的 `Notification` 类型上即违本条）

### Requirement: 双写入点与前端通知门面

前端 SHALL 以单一门面 `src/lib/notify.ts` 收口全部「弹提示」动作，并区分两个写入点：

- **门面是 sonner 的唯一持有者**：`packages/desktop/src` 的生产代码中，`import { toast } from 'sonner'` SHALL 恰出现在两处——`components/ui/sonner.tsx`（`Toaster` 渲染件，恒不动）与本门面。视图与 hooks MUST NOT 直引 sonner。
- **两个面**：`present(level, message, body?)` SHALL 只呈现（不落库）；`notify(level, message, body?)` SHALL 等于 `present(...)` + fire-and-forget 落库（`notification_record`，主键由前端铸造 `crypto.randomUUID()`）。`present` 的存在理由是后端事件轨的通知**已经落库**，此时只差呈现——MUST NOT 为呈现再写一条 `Feedback`。
- **调用形态逐字不变**：门面对 sonner 的四档调用 SHALL 与收口前逐字同形——`Info` → 裸 `toast(message)`（对位既有的裸调用点）、`Success` → `toast.success(message)`、`Warning` → `toast.warning(message, { description: body })`、`Error` → `toast.error(message)`；无 `body` 时 MUST NOT 补第二实参。门面 MUST NOT 向 sonner 传 `id`：前端反馈的 id 天生唯一（无「同 id 更新」需求），传 id 只会让既有精确参数断言同时失效。
- **level 词汇单一来源**：门面的 level 取值 SHALL 取自生成的 IPC 类型（`NotificationLevel`），MUST NOT 在门面内另立同名枚举或字符串字面集。
- **落库是旁路**：`notify` 的落库调用的失败（reject、参数校验同步抛 `IpcArgsError`）SHALL 被就地吞掉：MUST NOT 抛出、MUST NOT 影响已发生的 toast、MUST NOT 重试、MUST NOT 为落库失败再发一条通知；DEV 构建下 SHALL 留一行 `console.warn`（沿 `lib/ipc-drift.ts` 的 soft-report 形状），prod 构建零留痕。
- **反馈轨的可见面**：`kind = Feedback` 的记录 SHALL NOT 进收件箱列表、SHALL NOT 计入未读数、SHALL NOT 经 `Channel` 广播（前端反馈是本窗口的交互反馈，不是跨窗口事件）。

#### Scenario: sonner 直调点收口到两处

- **WHEN** 对 `packages/desktop/src` 的生产代码（排除 `*.test.ts` / `*.test.tsx`）检索 `from 'sonner'`
- **THEN** 命中行恰两处：`components/ui/sonner.tsx` 与 `lib/notify.ts`；原先 6 个文件 12 处业务直调（`use-workspaces` 2 / `use-agent-instances` 3 / `use-agent-providers` 2 / `use-change-list` 2 / `contract-panel` 1 / `explore-open-file` 2）全部改为经门面，且文案逐字不变

#### Scenario: 四档调用形态与既有断言对齐

- **WHEN** 经门面分别发起四档提示（含带 `body` 的 warning）
- **THEN** sonner 收到的调用逐档为 `toast(message)` / `toast.success(message)` / `toast.warning(message, { description })` / `toast.error(message)`；均无第三个实参、无 `id` 键；既有 19 处 `toHaveBeenCalledWith(<文案>)` 形态的断言零改动通过

#### Scenario: 落库失败不污染交互

- **WHEN** `notify('error', …)` 触发后 `notification_record` reject（或参数校验就地抛错）
- **THEN** toast 照常弹出、调用方无异常外溢、零重试、零第二条通知；DEV 下恰一行 `console.warn`，prod 下零输出

#### Scenario: present 不写库

- **WHEN** 对一条 Channel 投递的后端事件调 `present(...)`
- **THEN** 只发生一次 toast，`notification_record` 调用数为 0（该通知的记录已由后端落库）

### Requirement: 事件白名单与幂等主键

后端事件轨 SHALL 经**单一投影函数**把 `RunUpdate` 投影为通知，MUST NOT 在 sink 或命令层按变体散落 `if` 白名单：

- **三变体永久排除**：`Step` / `Edge` / `SessionEvent` SHALL 恒投影为 `None`（一次 run 数十上百条，是「视图重查」信号而非事件；转录另有面）。
- **三变体纳入**：

| 输入 | level | message 必含 | body |
|---|---|---|---|
| `Ask` | `Warning` | 变更名 + 「等你的回答」 | `ask.question`（选项 MUST NOT 进 body） |
| `ConfirmWait` | `Warning` | 变更名 + 相位 + 「等确认」 | 相位表 `PhaseDefinition.description`（人话标签的唯一来源，MUST NOT 另立相位翻译表） |
| `Finished(Completed)` | `Success` | 变更名 + 完成语义 | 无 |
| `Finished(Failed)` | `Error` | 变更名 + 失败语义 | `reason` |
| `Finished(Stopped)` | `Info` | 变更名 + 已停止语义 | 无 |

- **必填上下文**：`kind` 恒 `Event`、`root` 为 workspace root、`source_ref` 为 change id；变更名 SHALL 由发起侧已读出的 change 记录随 sink 携带（MUST NOT 为文案再查一次 store）。
- **投影侧零线面改动**：`RunUpdate` / `RunNotice` / `ChangeRunStatus` / `AskPayload` 的定义与广播面 MUST NOT 因本能力改动；两个 hook 点（`RunEventSink::emit` 覆盖 `ConfirmWait` / `Finished`，`AskPort::ask_started` 覆盖 `Ask`）SHALL 共用同一投影函数。
- **主键 = 幂等串**（MUST NOT 另开二级索引做查重）：`Finished` → `run:{run_id}:finished`；`ConfirmWait` → `run:{run_id}:confirm:{phase}`；`Ask` → `run:{run_id}:ask:{tool_call_id}`，`tool_call_id` 缺位时退 `run:{run_id}:ask:{created_at}`。同一主键重投 SHALL upsert 同一行。
- **读状态保真**：upsert SHALL 只更新 `message` / `body`（及 `level`），MUST NOT 把 `read_at` 从 `Some` 翻回 `None`——重投不得复活已读。
- **死未读清理**：`Finished` 落库后，同一 run 的 `confirm:*` / `ask:*` 未读行 SHALL 一并置为已读（用户在停等点上按停止键时，那条「等你确认」永远等不到人）。清理失败 MUST NOT 影响 run 的终态收敛。
- **呈现口径**：`level = Info` 的通知 SHALL 落库与计数，但前端 MUST NOT 为它弹 toast（机械规则，MUST NOT 引入 `silent` 字段或按 status 分叉特判）。

#### Scenario: 三变体恒不产生通知

- **WHEN** 对 `Step` / `Edge` / `SessionEvent` 三变体各调一次投影
- **THEN** 三次均返回 `None`；`commands/change_flow` 与 `commands/notifications` 源码内无「按变体过滤」的分支（投影函数是唯一单点）

#### Scenario: 三变体的 level 与必含要素

- **WHEN** 对 `Ask` / `ConfirmWait` / `Finished(Completed|Failed|Stopped)` 各投影一次
- **THEN** level 逐档为 `Warning` / `Warning` / `Success` / `Error` / `Info`；message 均含变更名，`ConfirmWait` 的 message 含相位 id 且 body 为该相位在相位表中的 `description`；`Ask` 的 body 为 question 且不含选项清单；`kind` 恒 `Event`、`source_ref` 为 change id

#### Scenario: 主键逐字与多轮 ask 不互相覆盖

- **WHEN** 同一 run 先后产生两次 `Ask`（`tool_call_id` 分别为 A / B）与一次 `ConfirmWait(dev-design)`
- **THEN** 表中出现三行，主键逐字为 `run:{run_id}:ask:A` / `run:{run_id}:ask:B` / `run:{run_id}:confirm:dev-design`；`tool_call_id` 缺位时的退化主键为 `run:{run_id}:ask:{created_at}`

#### Scenario: 重投不复活已读

- **WHEN** 先 publish 一条 `Finished` 并把它标记为已读，再以同一主键 publish 同一条（`message` 有差异）
- **THEN** 表中仍恰一行，`message` 更新为后者，`read_at` 仍为 `Some`

#### Scenario: Finished 清理同 run 的死未读

- **WHEN** 某 run 先落 `confirm:archive` 与 `ask:*` 两条未读，再落该 run 的 `Finished`
- **THEN** 该 run 的两条等待类记录变已读；其他 run 的未读行与全部 `Feedback` 行不受影响

#### Scenario: Info 落库不弹 toast

- **WHEN** 一条 `Finished(Stopped)` 通知经 Channel 到达前端
- **THEN** 收件箱新增一行且未读计数 +1，但 toast 零弹出（`[data-sonner-toast]` 不在文档中）

### Requirement: 收件箱持久化与命令面

后端 SHALL 以 user 维度模型 `NotificationRecord` 持久化通知，并提供专用命令轨道 `commands/notifications/` 的五条命令：

- **落位**：`NotificationRecord` SHALL 归 **user 维度**、注册进全局库模型组（字段与 `Notification` 载荷一致 + `read_at: Option<i64>`）；MUST NOT 落 workspace 库、MUST NOT 落 workspace repo。表与字段说明由 `///` doc 自动派生，信封注册表（`MODEL_ENTRIES`）登记一行，db 查看器零模型特定代码即可见。
- **过滤口径（单点）**：列表与未读计数 SHALL 恒只认 `kind = Event`；`Feedback` 只落库、不进列表、不进未读。该口径 MUST NOT 在前后端各实现一遍（前端不二次过滤）。
- **命令面**：

| 命令 | 形态 | 语义 |
|---|---|---|
| `notification_subscribe(on_event: Channel<Notification>) -> u32` | 订阅 | SHALL **先**注册 broadcast 接收端、**再**读未读计数、**再**返回——订阅建立与计数快照之间无窗口丢更新 |
| `notification_list(offset: u32, limit: u32) -> NotificationPage` | 读 | `NotificationPage { items, total }`；`created_at` 严格降序；`total` 为 `kind = Event` 全量计数 |
| `notification_mark_read(ids: Vec<String>) -> u32` | 写 | 逐条置已读，返回剩余未读数 |
| `notification_mark_all_read() -> u32` | 写 | 全量（含未加载页）置已读，返回 `0` |
| `notification_record(record: NotificationFeedbackInput) -> Result<(), String>` | 写 | 前端反馈轨落库（不广播）；前端不等待结果 |

- **写命令落本轨道**：五命令 SHALL 落 `commands/notifications/`，MUST NOT 并入只读的 db 查看轨道（`commands/db/`）；命令层三件事纪律（参数转换 / 调用 / 错误映射）与「空白入参不进入库链路」的口径不变。
- **不做修剪**：本能力 MUST NOT 引入 cap / TTL / 启动清理；无界增长是已登记的已知限制，增长面由列表分页与 db 查看器承载。
- **失败面分流（沿错误呈现双轨）**：订阅失败 SHALL 静默（不阻断壳、不白屏、不弹错误 toast）；列表失败 SHALL inline 持久呈现；`notification_record` 失败 SHALL 静默（旁路，见「双写入点」）。
- **广播语义**：in-app sink SHALL 以 `broadcast` 通道承载投递（订阅端滞后丢弃即丢增量），MUST NOT 让通知通道成为未读的唯一真相源——抽屉打开时的 `notification_list` 是权威补拉（沿 `change_flow_watch` 的补订语义）。

#### Scenario: 收件箱归 user 维度

- **WHEN** 写入若干通知后分别以全局库与当前 workspace 库的 scope 查看模型清单
- **THEN** `NotificationRecord` 只出现在全局库、记录计数只随全局库增长；workspace 库与其 db 文件内零该模型记录；db 查看器无需任何模型特定代码即可列出该表与字段说明

#### Scenario: 过滤口径前后端一致

- **WHEN** 库中插入 N 条 `Event` 与 M 条 `Feedback` 记录
- **THEN** `notification_list` 只返回 N 条（分页后）且 `total = N`，`notification_subscribe` 返回的未读数 ≤ N；前端对返回结果零二次过滤（无 kind 判定的 filter）

#### Scenario: 倒序与页界自洽

- **WHEN** 以 `offset = 0, limit = 50` 与 `offset = 50, limit = 50` 各取一次
- **THEN** 两页并按 `created_at` 严格降序无重叠、`items.len() ≤ 50`、两页的 `total` 同值且等于 Event 全量；`limit` 越界（超上限）由命令显式拒绝或钳位（口径由 design 定夺并落测试）

#### Scenario: 订阅初值不丢更新

- **WHEN** 在「已有 3 条未读」的库上调用 `notification_subscribe`，并在订阅建立与返回之间并发 publish 一条新通知
- **THEN** 返回的初值 + 随后经 Channel 收到的条数 ≥ 4 且 ≤ 4（不丢条）；实现顺序可断言为「先取 receiver、再读计数」

#### Scenario: 标记已读的返回口径

- **WHEN** 调 `notification_mark_read([id1])` 后调 `notification_mark_all_read()`
- **THEN** 第一次返回剩余未读（= 原未读 − 1）、第二次返回 `0`；两次均不产生新记录、不改 `created_at`、不影响 `Feedback` 行

#### Scenario: 零修剪

- **WHEN** 连续 publish 远超任意阈值的通知（如 500 条）后读 `notification_list`
- **THEN** 全量留存（`total = 500`），无 cap 淘汰、无 TTL 清理、启动路径无删除逻辑

### Requirement: 壳层收件箱与通道纪律

前端 SHALL 以**顶栏铃铛 + 抽屉**承载收件箱，且不新增路由：

- **落位**：壳态 `ShellHeader` SHALL 含通知铃铛（未读徽标，展示上限 `99+`），点击打开 `StandardDrawer` 收件箱（列表 / 单条置已读 / 全部已读 / 空态）。组件 SHALL 为独立源文件 `src/components/notification-bell.tsx`，MUST NOT 内联进 `app.tsx`（页壳仅装配）；该文件 SHALL 落架构模型 `Desktop.Shell` 的 `path` 之内（未在 `path` 内的源文件会静默落 `unmatchedFiles` 且不产出任何边）。
- **零新增导航**：MUST NOT 新增路由、MUST NOT 新增侧栏项；`<Toaster />` 的 App 根单点挂载与 `AppRoutes` 逐字不动。欢迎态（`root` 为 null）MUST NOT 挂载铃铛（沿壳态隔离）。
- **通道纪律**：`Channel<Notification>` SHALL 是第三类执行流通道（沿 agent 执行流与 change run 通知先例）——`Channel` 构造与 `notification_subscribe` 调用 SHALL 各恰一处并收口在 `src/hooks/use-notifications.ts`；MUST NOT 并入 `use-file-watch-signal.ts`（该件的划界原则按驱动源切分：文件失效信号 ≠ 后端事件），MUST NOT 引入定时轮询（无 `setInterval` / 轮询型 `setTimeout`）。
- **数据流**：挂载 SHALL 订阅一次并取初值未读；Channel 消息 SHALL 按 level 呈现（`Info` 不弹）、前插列表、未读 +1；抽屉打开 SHALL 拉首屏（`limit = 50`）并分页；标记已读 SHALL 以命令返回的剩余未读数回写徽标（MUST NOT 由前端自行推算）。
- **跨工作区跳转**：收件箱是 user 维度，列表可能出现别的工作区的通知。点击带 `source_ref` 的行 SHALL 先切换到该行 `root`（本地 `select`，零 IPC）再 `navigate('/changes/{source_ref}')`；同根直接跳转；`source_ref` 缺位或不可达时该行 MUST NOT 跳转、MUST NOT 报错。
- **时间显示**：行内 SHALL 以 `new Date(ms).toLocaleString()` 呈现（仓库既有惯例），MUST NOT 为通知新立时间格式化模块。

#### Scenario: 铃铛与徽标三态

- **WHEN** 未读数为 `0` / `7` / `250` 时分别渲染壳态
- **THEN** 徽标分别呈「不显示」/「7」/「99+」；欢迎态下铃铛不在文档中；点击铃铛打开抽屉并呈现列表首屏

#### Scenario: 抽屉交互闭环

- **WHEN** 打开抽屉，点击某行、再点「全部已读」
- **THEN** 首行置灰（已读）、徽标按 `mark_read` 返回值回写；「全部已读」后徽标归零且列表全部置灰；命令 reject 时列表 inline 呈错误态且抽屉不关闭

#### Scenario: 跨工作区条目先切根再跳转

- **WHEN** 当前根为 A，点击一条 `root = B`、`source_ref = <change id>` 的通知行
- **THEN** 先执行本地切根到 B（零 workspace 动作命令），再导航到 `/changes/<change id>`；同根条目直接导航；`source_ref` 为 null 的行点击无副作用

#### Scenario: 订阅失败与零轮询

- **WHEN** `notification_subscribe` reject
- **THEN** 壳照常渲染（侧栏、页壳、既有视图均可用），无错误 toast、无白屏；全仓该 hook 内零定时器轮询、零文件 watch 依赖，`use-file-watch-signal.ts` 零 diff

### Requirement: 应用不在场的不可能面

本能力 MUST 如实表述其边界，MUST NOT 在 spec、代码注释或 UI 文案中承诺超出以下范围的能力：

- **进程不在场 ⇒ 零通知**：后端进程未运行时不可能产生任何通知（无后台常驻进程）。
- **持久化的真实价值**：跨重启保留历史 + 上一窗口期未读的一次性补拉；MUST NOT 被表述为「进程外通知」「离线通知」或「后台提醒」。
- **OS 级通知不在本能力**：应用最小化时的系统桌面通知是另一个 sink（`tauri-plugin-notification` 系），当前未安装、无 capability 配置；本能力 MUST NOT 引入该插件、MUST NOT 改动 `capabilities/**`。
- **ui 反馈不跨窗口**：某窗口发起的前端反馈只在该窗口弹 toast（不广播），其他窗口不可见——它是本地交互反馈，不是跨窗口事件。

#### Scenario: 进程不在场零通知

- **WHEN** 应用完全退出后触发一次本会产生 `Finished` 事件的流程（下次启动前）
- **THEN** 收件箱零新增行；重启后历史与未读从库内读出（不补造缺席期的通知）

#### Scenario: 重启后读数可恢复

- **WHEN** 写入若干未读通知后关闭并重启应用
- **THEN** `notification_subscribe` 返回的初值与重启前一致，`notification_list` 可读全部历史；无「重启即清零」的路径

#### Scenario: 不引入系统通知

- **WHEN** 审查依赖与 capability 配置
- **THEN** `tauri-plugin-notification` 零依赖、`capabilities/**` 零 diff；前端无系统通知 API 调用

### Requirement: 外部 IM 渠道（WPS 协作）投递语义

桌面端 SHALL 以新 infra crate `crates/infra/notify-channel` 实现通知扇出点的外部 IM 渠道（WPS 协作）：以**企业自建应用身份（应用机器人）**把「变更完成 / 失败」两条通知以**文本消息**发给**当前用户本人**（`receiver_type = user`，open_id）。

- **Sink 形态**：实现通知投递缝（同步、无返回、无 `Result`）；内部有界队列容量 64，满则丢弃并留一行 `eprintln!`；单 worker FIFO；失败不外抛、不重发通知、不为自身失败再发通知（旁路不变量）。
- **只转终态**：仅 `kind = Event` 且 `level ∈ {Success, Error}` 的通知入队；`Warning`（等待回答 / 确认）、`Info`（已停止）、`Feedback` 一律忽略。
- **worker 链路**：读全局库渠道配置 → 未启用 / 接收人缺失 / 凭证未内置即静默丢弃 → 组消息（正文按 1024 字符截断）→ 以应用 token（`client_credentials`，进程内缓存、不落库）调 `POST /v7/messages/create`（`type: "text"`、`plain`）。
- **失败分类**：5xx 与网络层瞬态错误有限重试 3 次指数退避；4xx 永久失败仅留痕；401 重取 token 重试一次；错误串 MUST NOT 拼接凭证。
- **装配**：壳层通知扇出点 SHALL 在落库 sink 与 in-app sink 之后追加渠道 sink（内部通道 → 渠道 sink，worker 经壳的异步运行时起）；装配顺序 MUST NOT 颠倒（落库 → in-app → 外部渠道）；crate 本体 MUST NOT 依赖 Tauri（spawn 由壳侧做）；worker 退出随进程（不 flush 队列与在飞请求，不加关停握手）。
- **凭证与 token**：应用凭证为构建期注入的内置常量（见「应用凭证构建期内置与机密边界」）；access token 不落库；设备码流的用户 token 用完即弃。

#### Scenario: 只转终态

- **WHEN** 对 `Success` / `Error` 的 `Event`、`Warning` / `Info` 的 `Event` 与 `Feedback` 各投递一次
- **THEN** 仅 `Success` / `Error` 的 `Event` 入队并触发发送；其余三类零入队、零发送

#### Scenario: 队列满丢弃留痕

- **WHEN** 队列已满（容量 64）时再投递一条通知
- **THEN** 该条被丢弃并留一行 `eprintln!`；投递面不阻塞、不重试、不 panic

#### Scenario: 未就绪静默丢弃

- **WHEN** 渠道未启用 / 接收人缺失 / 凭证未内置（本地构建）
- **THEN** worker 不发起任何 HTTP 请求、不报错、不落库

#### Scenario: 重试与 401 语义

- **WHEN** 发送返回 5xx（连续三次）/ 401（一次）/ 其余 4xx
- **THEN** 5xx 按指数退避重试 3 次后放弃；401 重取 token 后重试一次；其余 4xx 永久失败仅留痕、不再重试

#### Scenario: 装配顺序不可颠倒

- **WHEN** 审查通知扇出点装配代码
- **THEN** sinks 顺序为 落库 → in-app → 渠道；渠道 sink 只入队不阻塞前两个 sink；crate 本体零 Tauri 依赖

### Requirement: 应用凭证构建期内置与机密边界

WPS 应用凭证（`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`）SHALL 为**构建期注入的内置常量**，且遵守最小机密边界：

- **唯一读点**：两枚环境变量 SHALL 只经构建期环境读取（`option_env!`）且落 `crates/infra/notify-channel/src/credentials.rs` 唯一一处；源码 / 注释 / 测试 / 文档 MUST NOT 出现真实凭证字面。
- **不落库、不入口、不落日志**：凭证 MUST NOT 进全局库 / workspace 库、MUST NOT 进设置页输入框、MUST NOT 进日志 / 错误串 / `Debug` 输出（凭证载体不 derive `Debug`，手写遮蔽）。
- **CI 注入**：`.github/workflows/desktop-release.yml` 的 build job（Windows + macOS 两腿）SHALL 从 GitHub Actions secrets 注入 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`，并加缺 secret 即失败的守卫步（`[ -n "$WPS365_CLIENT_SECRET" ] || exit 1`）；CI 日志 MUST NOT echo env 值。
- **本地关闸**：本地构建未设 env ⇒ 凭证为 `None`（「未内置」）⇒ 授权 / 测试发送显式 `Err` 引导，worker 静默丢弃（本地不经过 WPS）。
- **源码护栏**：`WPS365_CLIENT_SECRET` 字面在产品源码（`*_test.rs` 排除）中只允许出现在 `credentials.rs` 一处（grep 型单测执法）。
- **残余风险留痕**：二进制内常量对持有安装包的人可读（客户端内嵌凭据的固有性质）；由 scope 最小化（`kso.chat_message.readwrite` + `kso.user_base.read`）、可用范围限死本人、开放平台重置流程兜底。

#### Scenario: 源码零明文且读点唯一

- **WHEN** 扫描产品源码（排除 `*_test.rs`）中的 `WPS365_CLIENT_SECRET` 字面
- **THEN** 命中恰一处（`crates/infra/notify-channel/src/credentials.rs`）；全仓无真实 secret 字面

#### Scenario: 凭证不进日志与错误串

- **WHEN** 触发授权 / 测试发送 / 发送失败
- **THEN** 错误串、日志输出与 `Debug` 渲染均不含凭证原文（遮蔽为固定串）

#### Scenario: CI 缺 secret 即失败

- **WHEN** build job 未配置 `WPS365_CLIENT_SECRET`
- **THEN** 守卫步失败，构建中止、不发版

#### Scenario: 本地未内置显式失败

- **WHEN** 本地构建（未设 env）调用授权或测试发送
- **THEN** 返回显式 `Err` 引导（设 env 再构建或装正式版）；worker 静默丢弃

### Requirement: 通知渠道配置与命令面

后端 SHALL 以 user 维度模型 `NotificationChannelRecord` 持久化通知渠道配置，并在通知命令轨道提供渠道命令面：

- **记录**：`NotificationChannelRecord` SHALL 归 **user 维度**全局库（`global_models()` + `MODEL_ENTRIES` + `describe` 字段说明三处同改；`native_model` 新 id = 21 / version = 1），字段 `id` / `kind`（`wpsCollaboration`）/ `enabled` / `receiver_type`（`user`）/ `receiver_id`（open_id）/ `receiver_name`（可空，授权回显）/ `updated_at`；**无凭证字段**；access token 不落库。
- **命令面**（`commands/notifications/` 轨道，读写同组；`all_commands!` 尾部按登记序追加 + `bindings:export`）：

| 命令 | 形态 | 语义 |
|---|---|---|
| `notification_channel_get` | 读 | 返回渠道配置（未配置时返回默认：`enabled = false`） |
| `notification_channel_save` | 写 | upsert 渠道配置（无凭证入参）；空 / 非法入参显式 `Err` |
| `notification_channel_test` | 写（async 网络 IO） | 以应用身份向已配置接收人发送一条测试文本消息；失败 `Err` 带指引串 |
| `notification_channel_authorize` | 写（async 网络 IO，`on_event: Channel<DeviceAuthEvent>`） | 设备码流：发起授权 → 经 Channel 下发 `verificationUriComplete` / `userCode` / `expiresIn` → 轮询 token → 取当前用户 open_id 与姓名 → 返回 `{ receiverId, receiverName }`；用户 token 用完即弃、不落库 |

- **无凭证入参**：`notification_channel_test` / `notification_channel_authorize` MUST NOT 接收凭证入参（取构建期内置常量）；未内置凭证显式 `Err`。
- **异步形态**：两条网络 IO 命令 SHALL 为 `pub async fn`（留 tokio 运行时，同 `update_check` 口径），MUST NOT 落阻塞池。
- **失败语义映射**：后端 SHALL 把已知失败语义映射成指引串（inline 呈现，前端不解析错误码）：`invalid_client`（凭证无效 / 已重置 → 需新版本）、`400000003` / `invalid_scope`（权限未开通 / 未审批）、`403000001` / `ErrPrivileges`（企业套餐权益）、`no valid receiver`（可用范围不含接收人）、401（内部重取 token 一次）。
- **设备码授权细节待人工实测**：scope 参数名 / 轮询是否带 `client_secret` / 失败 error 词表尚未实测（设计前人工真机跑一次全链路，非单元测试）。

#### Scenario: 渠道配置归全局库且无凭证字段

- **WHEN** 写入渠道配置后分别以全局库与 workspace 库 scope 查看模型清单与记录
- **THEN** 记录只在全局库出现；字段面不含任何凭证字段；db 查看器零模型特定代码即可列出该表与字段说明

#### Scenario: 保存与读取闭环

- **WHEN** `notification_channel_save` 后调 `notification_channel_get`
- **THEN** 字段逐值一致；未配置时 `notification_channel_get` 返回默认（`enabled = false`）

#### Scenario: 渠道命令无凭证入参

- **WHEN** 检查 `notification_channel_authorize` / `notification_channel_test` 签名
- **THEN** 无凭证入参；未内置凭证时显式 `Err`

#### Scenario: 已知失败映射指引串

- **WHEN** 测试发送收到 `no valid receiver` 或 `invalid_scope`
- **THEN** `Err` 文案含对应指引（可用范围 / 权限审批），不含凭证原文

#### Scenario: 授权事件流

- **WHEN** 调用 `notification_channel_authorize`
- **THEN** 先经 `on_event` 收到含验证链接与用户码的事件，轮询成功后返回 `{ receiverId, receiverName }`；用户 token 不落库

### Requirement: 系统设置页（通知渠道 · WPS 协作）

前端 SHALL 新增系统设置页承载通知渠道配置：

- **路由与入口**：新增路由 `/settings`（壳态可达、欢迎态不可达）+ 侧栏「系统工具」组「系统设置」项（`data-testid="nav-settings"`）；视图落 `src/views/settings/`（目录型模块，须 `index.ts` 入口，路由表经入口 import）。
- **页面内容**：「通知渠道 · WPS 协作」区 SHALL 含：**内置凭证状态行**（已内置 / 未内置，非输入框）/ 接收人（「授权获取」按钮 → 展示验证链接 + 用户码 + 打开系统浏览器 → 授权成功回填 open_id 与姓名）/ 启用开关 / 保存 / 测试发送；授权进行中按钮禁用（busy 闸）。
- **失败 inline**：保存 / 授权 / 测试失败 SHALL 在区内 inline 呈现（不用 toast）；后端已映射指引串，前端 MUST NOT 解析错误码。
- **前置准备提示**：可折叠块列出管理员侧前置步骤（应用凭证、权限申请、版本发布审批、可用范围、企业套餐权益、IP 白名单、接口签名未开启才可用）。
- **不依赖当前根**：页面取数与授权 MUST NOT 携带 workspace root（user 维度配置）。
- **外链打开**：授权验证链接经既有 opener 能力打开（调用点登记见 desktop-app-shell「外链打开插件与 capabilities 最小权限面」）。

#### Scenario: 设置页呈现与交互

- **WHEN** 壳态进入 `/settings`
- **THEN** 呈现「通知渠道 · WPS 协作」区（凭证状态行 / 接收人 / 启用开关 / 保存 / 测试发送 / 前置准备提示），无凭证输入框；侧栏 `nav-settings` active

#### Scenario: 授权回填不落库

- **WHEN** 用户点击「授权获取」并在浏览器完成授权
- **THEN** 页面展示验证链接与用户码并打开浏览器，成功后回填接收人 open_id 与姓名；授权命令本身不写库（落库仍走保存）

#### Scenario: 失败 inline 不用 toast

- **WHEN** 保存 / 测试发送 / 授权任一失败
- **THEN** 对应失败信息 inline 呈现在区内（含后端映射的指引串），零 toast

#### Scenario: 授权进行中禁用按钮

- **WHEN** 一次授权请求在飞
- **THEN** 「授权获取」按钮禁用，完成后恢复

### Requirement: 本地与测试不经过 WPS（假 HTTP 与零真网约束）

渠道的 HTTP 传输边界 SHALL 可注入假实现，且测试与本地构建 MUST NOT 触碰 WPS：

- **本地关闸**：本地构建未内置凭证 ⇒ 不经过 WPS（见「应用凭证构建期内置与机密边界」）；本地要演示须手动设 env 再构建。
- **测试零真实 WPS 调用（硬约束）**：任何 `cargo test` / `vp test` 用例 MUST NOT 向 `openapi.wps.cn`（或任何 WPS 端点）发起真实 HTTP 请求；测试 MUST NOT 依赖网络或真凭证（`cargo test --offline` 亦全绿）。
- **假 HTTP 形态**：HTTP 传输边界 SHALL 为抽象哑管道（只收发字节：method / url / headers / body → status + body，另有网络层错误面）；测试 SHALL 只注入脚本化 fake（FIFO 应答 + 请求记录，可造网络错误与延迟），MUST NOT 起本地 mock HTTP 服务、MUST NOT 引入 wiremock。
- **真实传输唯一实现**：reqwest 适配器 SHALL 是唯一真实传输实现与唯一出现 reqwest 类型的地方；测试代码 MUST NOT 构造它（无测试放行开关、无 live feature 开关）。
- **静态守卫**：SHALL 有一条静态扫描测试（扫 `*_test.rs`），不得出现真实传输实现构造 / `reqwest::Client` / `reqwest::get` 等真实客户端（URL 字面量允许出现在断言里）；MUST NOT 放 `#[ignore]` 真网测试。
- **分层**：协议层纯函数（拼 URL / 表单 / JSON、响应解析、错误分类）零 IO 纯单测；业务层吃假传输断言请求形状与响应解析；worker 层用假传输 + tokio 虚拟时间（`pause` / `advance`）覆盖 FIFO、队列满丢弃、退避重试、401 重取 token。
- **人工验证**：设备码全链路 / scope 审批 / 消息真发属人工步骤（记录在 design 验证步骤 / RELEASE.md），不进 `cargo test`。

#### Scenario: 测试零真网

- **WHEN** 运行全量 `cargo test`（断网 / `--offline`）
- **THEN** 全绿；测试代码不构造真实传输实现、无任何真实网络请求

#### Scenario: 静态守卫扫描

- **WHEN** 扫描 `*_test.rs` 中的真实客户端构造
- **THEN** 零命中（`https://openapi.wps.cn/...` 一类 URL 字面量断言不算违例）

#### Scenario: 假传输驱动状态机

- **WHEN** fake 脚本编排 `authorization_pending` ×N → `access_token`、5xx → 重试、401 → 重取 token
- **THEN** 状态机分支全部可达，断言请求 URL / 头 / 体与响应解析结果

#### Scenario: 虚拟时间退避

- **WHEN** 5xx 重试测试运行
- **THEN** 用 tokio 虚拟时间推进退避 sleep，不真实等待

## Module Contract

### Function: `crates/core/notification`（词表与扇出）

| 项 | 签名 / 形态 | 描述 |
|---|---|---|
| `Notification` | struct（`id` / `kind` / `level` / `message` / `body` / `root` / `source_ref` / `created_at`） | 出线 DTO 亦是它；serde 序列化 + specta `Type`；不含读状态 |
| `NotificationLevel` | `Info` / `Success` / `Warning` / `Error` | 对位 sonner 四档 |
| `NotificationKind` | `Event` / `Feedback` | 后端事件 / 前端动作反馈 |
| `Sink::deliver` | `fn deliver(&self, &Notification)` | 同步、无返回值、非 async、无 Result |
| `Hub::new` / `Hub::publish` | `new(Vec<Arc<dyn Sink + Send + Sync>>)` / `publish(&self, &Notification)` | 顺序遍历扇出；三不变量在 crate doc |

### Function: `crates/core/orchestration/src/notify.rs`（投影单点）

| 项 | 签名 | 描述 |
|---|---|---|
| `NotifyContext` | struct（`root` / `change_id` / `change_name`） | 发起侧已读出的上下文（零额外 store 查询） |
| `project` | `(&RunUpdate, &NotifyContext, now: i64) -> Option<Notification>` | 三变体 `None`、三变体 `Some`；主键按幂等串；相位中文名取 `workflow::write::phase_table` |

### Function: `crates/infra/store`（收件箱）

| 项 | 签名 | 描述 |
|---|---|---|
| `NotificationRecord` | 模型（`id` 主键 + 载荷字段 + `read_at`） | user 维度；`///` doc 派生表与字段说明 |
| `Store::publish_notification` | `(&self, &Notification) -> Result<(), StoreError>` | upsert by id，保 `read_at` |
| `Store::list_notifications` | `(&self, offset: u32, limit: u32) -> Result<NotificationPage, StoreError>` | 只 `Event`、`created_at` 降序、页界信封 |
| `Store::unread_notification_count` | `(&self) -> Result<u32, StoreError>` | 只 `Event` 且 `read_at` 为空 |
| `Store::mark_notifications_read` / `mark_all_notifications_read` | `(&self, &[String]) -> Result<u32, StoreError>` / `(&self) -> Result<u32, StoreError>` | 返回剩余未读 |
| `Store::retire_run_notifications` | `(&self, run_id: &str) -> Result<(), StoreError>` | `Finished` 后清同 run 的死未读 |
| `StoreNotificationSink` | `impl notification::Sink` | 落库 sink；失败 `eprintln!("[notification] …")` 一行降级（旁路） |

### API: `src-tauri/src/commands/notifications/mod.rs`（命令面）

| 项 | 变化 | 描述 |
|---|---|---|
| `notification_subscribe` | 新 | `on_event: Channel<Notification>` → `Result<u32, String>`（先订阅后读计数） |
| `notification_list` | 新 | `(offset, limit) -> Result<NotificationPage, String>` |
| `notification_mark_read` / `notification_mark_all_read` | 新 | 返回剩余未读 `u32` |
| `notification_record` | 新 | `(NotificationFeedbackInput) -> Result<(), String>`（不广播）；入参 `{ id, level, message, body }`，`id` 由前端铸造（`crypto.randomUUID()`）；后端固定写 `kind = Feedback` 且 `root` / `source_ref` 为 `None`（前端反馈不做工作区归属断言——门面是 `src/lib/` 纯函数，不持有当前根） |
| `InAppSink` | 新 | 壳侧 `impl notification::Sink`：`broadcast::Sender<Notification>`，零 Tauri 依赖以外的逻辑 |
| `ChangeFlowSink`（`commands/change_flow`） | 改 | 增 `hub` / `store` / `change_name` / `run_id`；`emit` 与 `ask_started` 各调一次投影；`Finished` 后 `retire_run_notifications` |
| `main.rs setup_hook` | 改 | 装配 `broadcast` + `Hub::new([StoreSink, InAppSink])` 并 `manage` |

### CLI / 脚本: 生成链

| 项 | 变化 | 描述 |
|---|---|---|
| `bindings:export` | 零变化 | 新命令与出线类型自动进 `bindings.ts` / `bindings.zod.ts`（幂等） |
| `all_commands!` | 追加五条 | 尾部按登记序追加，既有条目零位移 |
| `api:export` / `api:check` | 零变化 | 新元素缺契约 ⇒ 一条 `docMissing`（warn），`INDEX.toml` 由 `api:export` 重生成 |

### Component: 前端

| 项 | 变化 | 描述 |
|---|---|---|
| `src/lib/notify.ts` | 新 | `present(level, message, body?)` / `notify(level, message, body?)`；sonner 唯一持有者（除 `Toaster`）；不传 `id`；落库静默 |
| `src/hooks/use-notifications.ts` | 新 | 订阅 + 初值未读 + 首屏 50 + 标记已读 + 失败分流；`Channel` 与 `notification_subscribe` 各恰一处 |
| `src/components/notification-bell.tsx` | 新 | 铃铛 + 徽标（99+）+ `StandardDrawer` 收件箱 + 跨根跳转；落 `Desktop.Shell` 的 `path` |
| `src/app.tsx`（`ShellHeader`） | 改 | 挂载铃铛并透传 `root` / `select`；`<Toaster />` 与路由零改动 |
| 6 个既有调用点（`use-workspaces` / `use-agent-instances` / `use-agent-providers` / `use-change-list` / `contract-panel` / `explore-open-file`） | 改 | 12 处 sonner 直调 → 门面；文案逐字不变 |
| `Desktop.Shell`（架构模型） | 改 | `path` 追加铃铛文件；新增 `Shell → Components.Standard.Drawer` 一条边 |

### 零 delta 的能力交叉点（backend-notification-hub）

| 能力 | 理由 |
|---|---|
| `desktop-change-orchestration` | `RunUpdate` / `RunNotice` / 广播面零改动；通知投影是旁路消费者，白名单口径只在 `desktop-notification-hub` 持有 |
| `desktop-change-flow-view` | 「变更通知 → 重查统一视图」例外面零变化；通知不是视图取数通道 |
| `desktop-file-watch` | 该能力的「单点消费件」纪律明文只约束文件失效信号；`Channel<Notification>` 不属其管辖 |
| `desktop-workspace-config` | 零新配置键（渠道开关不在本能力） |
| `desktop-db-inspector` | 自动表格零模型特定代码，新表随全局库 scope 自动出现 |
| `desktop-standard-components` | `StandardDrawer` 零改动（只被消费） |

### 模块增量：外部 IM 渠道（WPS 协作）与系统设置页（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.NotifyChannel` | `packages/desktop/src-tauri/crates/infra/notify-channel/` | 新 crate（package）：实现通知投递缝（渠道 sink）+ 单 worker + 协议层纯函数 + HTTP 传输边界 + 构建期凭证常量；只转 `kind = Event` 且 `level ∈ {Success, Error}`；5xx 3 次退避 / 4xx 永久 / 401 重取一次；队列 64 满则丢弃留痕；零 Tauri 依赖 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/mod.rs`、`src/commands/mod.rs`、`src/main.rs` | 渠道命令面四命令（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`）落 notifications 轨道；`NotificationBus::new` 装配三条 sink（落库 → in-app → 渠道）并起 worker；`all_commands!` 尾部追加；两条网络 IO 命令 `pub async fn` |
| `Backend.Infra.Store` | `packages/desktop/src-tauri/crates/infra/store/src/model.rs`、`store.rs`、`envelope.rs` | `NotificationChannelRecord`（user 维度全局库，`native_model(id = 21, version = 1)`，无凭证字段）；`global_models()` + `MODEL_ENTRIES` + 读写方法（get / upsert） |
| `Backend.Core.Notification` | `packages/desktop/src-tauri/crates/core/notification/` | 零改动：词表 / 投递缝 / 扇出点不变；新渠道是投递缝的第二实现 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/` | 新视图（module，`index.ts` 入口）：凭证状态行 / 授权获取 / 启用开关 / 保存 / 测试发送 / 前置准备提示；失败 inline；不依赖当前根 |
| `Desktop.Shell` | `packages/desktop/src/routes.tsx`、`packages/desktop/src/components/app-sidebar.tsx` | 路由表加 `/settings`；侧栏「系统工具」组加「系统设置」项（`data-testid="nav-settings"`） |
