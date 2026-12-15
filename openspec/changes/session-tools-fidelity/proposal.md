# 提案: session-tools-fidelity

> **变更**: session-tools-fidelity（explore 标题「会话窗口的『工具面』原文可见性」）
> **日期**: 2026-12-14
> **状态**: draft（requirement 轮）
> **来源**: 本 change 目录 `explore.md` 全篇（§0 结论速览 D1–D9 / §1 链路 / §2 三层工具面真相 / §3 事实依据 / §4 保真度边界 / §5 抽屉形态 / §6 落地清单 / §7 启动前基线核查 / §8 剩余待裁决）。架构盘点经 `archi_resolve` / `archi_detail` 取模型声明值（55 元素 / 49 带 `path`），锚点见「变更范围」。
> **性质**: **只读可见面轮**——不改注入面、不改转录、不改模型拓扑；新增一条只读 IPC 命令与一个出线 DTO，前端会话元信息行加第二个只读抽屉入口。
> **修订（回溯收口）**: `root` 通道裁决——`UseAgentSessionState` 增只读字段 `root`（`hooks/use-agent-session.ts`），注入形态 5 处宿主与 `SessionPanel` 零改动即得；涉及模块 +`Desktop`（6 个）；AC-9 / AC-11 与 `desktop-agent-chat-infra` delta spec 同步修订。

---

## 问题

1. **工具面没有任何可见面**。系统提示词已有会话级冻结快照（`session_preamble` 行 + `SessionSummary.preamble` + `PreambleDrawer` 只读抽屉）；工具面则什么也没有——唯一载体是转录里每轮一条 `RunStarted.tools: Vec<String>`，**只有名字**，没有 `description` / `parameters` 原文。用户与调试者无从回答「这个会话的模型到底被给了哪些工具定义、描述与参数 schema 长什么样」。
2. **工具面的三字段原文没有任何一层是历史真值**。`rig::completion::ToolDefinition { name, description, parameters }` 只活在请求体（静态前缀第一段）里，永不进 `messages`、永不落库；史实（`RunStarted.tools`）只有名字、现算（`mount::definitions`）只在当下 ⇒ 想给一个「看起来像真的」面，只能**现算**。
3. **工具面是按来源 / 相位角色装配的**，四臂 + 兜底 + `ask` / `finish` 两个动态位 + 矩阵勾选（全在 `assemble_injections` + `mount::definitions`）：同一个界面上的会话，`explore` 拿 10 项、`archi` 拿 16 项、`config` 拿 7 项、`change` 各 role 在 11–18 项之间浮动。没有可见面时，这些差异只能靠读源码确认。
4. **时间性与系统提示词相反**：系统提示词会话级冻结、此后逐字复用；工具面**逐轮现算**（同轮内 `mounts` 只算一次、pause_turn 续跑与重试重发用逐字同一份，跨轮才重算）。故不能照抄「快照」方案——工具面没有「冻结于首轮」可言，只能现算。

本变更还有一个与既有约束的张力（explore §7.4）：`desktop-agent-chat-infra`「会话系统提示词快照的只读可见面」的「数据来源单一」条写明零新增 IPC 调用——但那条是为体量几 KB、随 `session_detail` 已到手的快照量身写的；工具面全文 15–20KB，并入 `session_detail` 会让会话清单 / 单查 / 每次转录回放全背 20KB。这必须有意偏离，并在 delta spec 里写明。

---

## 提案

一句话：**在会话元信息栏「系统提示词」旁再加一个「工具面」入口，打开抽屉时现算出该会话的工具面三字段原文（`name` / `description` / `parameters`），只读、懒取、不做快照、不与史实比对。**

九项拍板（探索轮结论 D1–D9，均有代码事实支撑，见 explore §2–§5）：

| # | 议题 | 结论 |
|---|---|---|
| D1 | 时间性 | **现算**，不做会话级冻结；重复调用幂等（同输入同输出） |
| D2 | 一致性 | **结构单源**：展示面与注入面调同一对函数（`assemble_injections` + `mount::definitions`），投影函数体内只此两调；不另写推导、不另存一份、不与史实（`RunStarted.tools`）比对 |
| D3 | `prompt` 入参 | **传空串**：`definitions(injections, "")`。5 个来源臂里 4 个零影响，只让 evaluator 的 `finish_step` 少一个 `items[].id.enum`（<300B）；差异方向是**展示比实际宽松**（不是展示不存在的形态），schema 仍合法；抽屉措辞注明 |
| D4 | 出线 | **独立只读命令 `session_tool_surface(root, session_id)` + 打开抽屉时懒取一次**；不进 `SessionSummary`（全文 15–20KB，不该让清单 / 单查 / 回放背）；无轮询、无订阅、无文件读取 |
| D5 | 措辞 | 抽屉名「工具面」；头行明示「按当前来源与当前版本推导」+ evaluator 的 enum 说明（「清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）」） |
| D6 | 落点 | 会话元信息栏（`SessionMeta`），与「系统提示词」并排（入口条件不同：工具面在会话在场即渲染，不依赖 `preamble !== null`） |
| D7 | 按轮切换 | **不做**：D3 已把 prompt 这一维抽走，抽屉一份即可 |
| D8 | 呈现 | **一大坨 `<pre>`**：整份工具面拼成一段可选中 / 可复制的原文（等宽、`whitespace-pre-wrap`、限高滚动）；头行给「项数 · 约 M KB」（前端 `TextEncoder` 现算）与来源 |
| D9 | 线名 | 渲染 `{ name, description, parameters }`（引擎抽象键名），**不按协议改名**（`input_schema` 不出现）；拿协议要跨库 join 到全局实例且 store 明写 MUST NOT 跨库 join ⇒ 按协议改名即第二份推导，违 D2 |

**`root` 通道裁决（回溯收口）**：抽屉要 invoke `session_tool_surface(root, sessionId)`，入参只有 workspace root 与会话 id 两项。上一稿只让自持形态两处宿主经 `AgentSessionViewProps.root` 拿到 root，注入形态 5 处宿主（`SessionPanel` 三面板共用宿主、explore 详情、debug 时间线）均不传 `root` ⇒ 抽屉打开零 invoke，AC-9 未达成。本轮定案：**`UseAgentSessionState` 携 `root`**——`useAgentSession` 把入参 `root` 原样回传为状态面的只读字段（`hooks/use-agent-session.ts` 一处），`SessionMeta` 改从会话状态面取 `root`；注入形态 5 处宿主、`SessionPanel` 与三处来源 hook 的源码零改动即可得（自持形态同样可得）。**不选**「`SessionPanel` 透传 `root`」路径（那要放宽禁止修改模块并连带改 5 处宿主，范围放大）。`root` 为 `null`（未选定 workspace / 未就绪）时打开抽屉仍给可读提示、零 invoke、不崩溃。

**与既有约束的偏离（explore §7.4，delta spec 已写明三点）**：有意偏离 `desktop-agent-chat-infra`「会话系统提示词快照的只读可见面」的「数据来源单一」条（体量 15–20KB 对一个数量级 + 出线路径放大），`SessionSummary` **不新增字段**；新增命令为**只读、单次、无订阅**，仍满足该条的实质意图（无轮询、无订阅、无文件读取、不触发会话发起 / 续轮 / 停止）；该条其余三约束（零写面 / 不进对话流 / 不预判文案规则）照旧适用于工具面抽屉。

**明确不做**：

- 不做会话级工具面冻结快照（不落库、不出 `SessionSummary` 字段）；
- 不与 `RunStarted.tools` 比对、不标注「现算 vs 史实」的差异（措辞已声明「按当前来源与当前版本推导」）；
- 不按轮切换 / 不做轮选择器（D7）；
- 不按 provider 协议改名（D9），不为此跨库 join 取协议；
- **不标注 tier / 可执行性**（explore §8 未决项，本稿按「不标注」收口——原文保真优先，标注会给「原文」掺一层非原文信息；见风险表「explore §8 未决」行）；
- 不改注入面语义（`assemble_injections` / `mount::definitions` / `loop::run` 请求组装逐字不动）；不改转录与 `RunStarted.tools`；不改模型拓扑；
- 不让 `SessionPanel` / 5 处注入形态宿主 / 三处来源 hook 为 `root` 传参改动（root 经 `UseAgentSessionState.root` 透出，这些文件源码零改动）。

**保真度边界（要认账的 5 条，写进 spec）**：

1. `web_search` 走 `additional_params.tools`（provider 内建），模型看得到但不在 `definitions` 名单 ⇒ 投影里没有它；
2. `finish_step` 的 `items[].id.enum` 依 prompt 展开，本方案不展开（仅 evaluator 有该形态）；
3. 可见 ≠ 可执行：`policy::allows(permission_mode, tier)` 在执行时才拒（`Default` 档拒 write / execute），`definitions()` 照样下发；
4. MCP 恒空（`RunStarted.mcp_servers` 恒 `[]`），无第二条工具来源；
5. 顺序是 registry 序（`definitions` 用 `registry().iter().filter(...)`），注入清单书写序不影响。

---

## 能力

### 新增能力

- 无（全部为既有能力的增量与修订）

### 修改的能力

- **desktop-agent-execution** — ADDED「会话工具面原文的现算投影（tool_surface）」（`compose.rs` 单源投影：只调 `assemble_injections` + `mount::definitions`；三字段原文、registry 序、装配 `Err` 直透、prompt 空串边界、5 条保真度边界、等价锚）；ADDED「会话工具面单查面（session_tool_surface 命令）」（独立只读命令 + 出线 DTO `SessionToolInfo`；blank root → 空、查无会话 → `Err`、跨 root 隔离、零副作用、清单与单查零增载荷、命令登记与绑定随动）。既有 requirement 正文零改动。
- **desktop-agent-chat-infra** — ADDED「会话工具面原文的只读可见面」（元信息行第二入口 / 懒取一次 / `root` 取自会话状态面 `UseAgentSessionState.root`（注入形态 5 处宿主与 `SessionPanel` 零改动即得；`root === null` 零 invoke 可读提示）/ `StandardDrawer` + `<pre>` 原文 / 线名不改写 / 零写面 / 不进对话流 / 不按轮切换 / 与快照面「数据来源单一」条的偏离声明）；MODIFIED「会话系统提示词快照的只读可见面」（「数据来源单一」条显式收窄为**只覆盖系统提示词快照面**，不延伸到并列的工具面入口，并把「不改三处来源 hook 的状态面」更正为「三处来源 hook 源码与自有返回字段零改动」（`UseAgentSessionState` 只增 `root` 一个只读字段，归工具面寻址通道）；其余条款与场景逐字保留）。

### 规格增量文件

- `openspec/changes/session-tools-fidelity/specs/desktop-agent-execution/spec.md`
- `openspec/changes/session-tools-fidelity/specs/desktop-agent-chat-infra/spec.md`

---

## 变更范围

### 涉及模块

| 模块 FQN | 处理 | 预期 path（模型声明值） | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.AgentRuntime` | 改：`compose.rs` 新增 `tool_surface(provenance, prompt)`（实现体只调 `assemble_injections` + `mount::definitions`，不复制名字清单 / 追加分支 / 档位，不读写库与文件）；`lib.rs` 再导出（沿 `compose_turn` / `session_query` 同址）；`assemble_injections` / `mount::definitions` / `sdk/loop.rs` 请求组装逐字零改动 | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用：零新元素、零新边 | 无初稿（既有文档缺盘，不属本相位补齐面） | 无：接口定义不在盘（既有缺盘，无可用契约）；投影函数是 crate 内导出，不出 IPC |
| `Backend.Core.Agent` | 改：`session.rs` 新增出线 DTO `SessionToolInfo { name, description, parameters }`（`specta::Type`、camelCase，`parameters` 为不透明 JSON——与 `config_snapshot` 同款）；`SessionSummary` / `SessionRow` 字段面零变更 | `./packages/desktop/src-tauri/crates/core/agent/` | 沿用：零新边（`Backend.Shell` → `Backend.Core.Agent` 既有边沿用） | 无：既有 `Agent.md` 不在本相位更新 | 受影响类型：`SessionToolInfo`（新增，键名预测）；接口定义在盘且既有非空——本相位不写 `.schema.json`（接口真值来自代码） |
| `Backend.Shell` | 改：`commands/exec/mod.rs` 新增 `session_tool_surface(app, root, session_id)`（`store_task` 落阻塞池、blank root → 空、查无会话 → `Err` 直透——沿 `session_detail` 同型三件套；取会话 provenance → `tool_surface(provenance, "")`）；`commands/mod.rs` 的 `all_commands!` 登记一行 | `./packages/desktop/src-tauri/src/` | 沿用：零新边（对 `Backend.Core.Agent` / `Backend.Infra.AgentRuntime` 的既有依赖沿用） | 无初稿（既有文档缺盘，不属本相位补齐面） | 无：接口定义不在盘（既有缺盘，无可用契约）；命令出线面登记在两能力 spec 的 `## Module Contract` |
| `Desktop` | 改（仅 `hooks/use-agent-session.ts` 一处；该文件由 `Desktop` 根路径兜底认领，无更具体元素）：`UseAgentSessionState` 增只读字段 `root: string \| null`，`useAgentSession` 将入参 `root` 原样回传（沿既有 `session` 通道结构透出——注入形态 5 处宿主与 `SessionPanel` 零改动即得；`UseAgentSessionParams` 零变更） | `./packages/desktop/src/` | 沿用：零新边（`use-agent-session.ts` 既有 import 零变化） | 无初稿（`Desktop.md` 不在盘，既有缺口） | 受影响类型：`UseAgentSessionState`（新增 `root` 字段）——**接口面留白 / 无可用契约**（`Desktop.schema.json` 不在盘，既有 `schemaMissing` 缺口，本相位不补写） |
| `Desktop.Components.Agent.AgentSessionView` | 改：`SessionMeta` 加与「系统提示词」并排的「工具面」入口 + 组件内私有 `ToolSurfaceDrawer`（打开懒取一次，`<pre>` 整份原文，线名 `parameters` 不改写）；`root` 改从会话状态面 `UseAgentSessionState.root` 取（注入形态与自持形态一律可得）；开合态组件内 `useState`；不新增导出 | `./packages/desktop/src/components/agent/agent-session-view.tsx` | 沿用：零新边（→ `Desktop.GeneratedBindings` / → `Desktop.Components.Standard.Drawer` 既有边沿用） | 无：既有 `AgentSessionView.md` 不在本相位更新 | 接口面留白（schema 在盘、无 op / 无类型）；本变更不新增导出（抽屉为组件内部实现） |
| `Desktop.GeneratedBindings` | 改（生成物）：`bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`（`sessionToolSurface` typed 包装 + `SessionToolInfo` 类型与 zod 表项）；命令名清单 / 出线 DTO 清单 / 尾部追加序守卫同 change 随动；MUST NOT 手改 | `./packages/desktop/src/types/generated/` | 沿用：零新边（15 条入边零变化） | 无（`api = none` 元素，无契约资产） | 无：生成物是命令面投影，不是本批接口面 |

**关系变更**：无（`from` → `to` 集合逐条沿用；新增能力面不引入新依赖——投影函数落在 `compose.rs` 既有模块内、命令复用 `Backend.Shell` → `Backend.Core.Agent` / `Backend.Infra.AgentRuntime` 既有两条边、前端沿用 `→ Desktop.GeneratedBindings` / `→ Desktop.Components.Standard.Drawer` 既有边；`Desktop` 的 `use-agent-session.ts` 既有 import 零变化，零新边）。

**未归属锚点 / 待定拓扑**：`packages/desktop/package.json`（版本号 patch +1，沿 AGENT.md 版本纪律）不落在任何元素 `path` 内（`archi_resolve` 映射为 `element = null`，非源码文件）——不属任何模块面，记入风险表「未归属锚点」行；其余 explore 锚点（`compose.rs` / `lib.rs` / `sdk/loop.rs` / `session.rs` / `commands/exec/mod.rs` / `commands/mod.rs` / `agent-session-view.tsx` / `hooks/use-agent-session.ts` / 生成物目录）全部落在上表 6 个模块的 `path` 内，零新增拓扑。

**待定（design 定稿）**：

- `tool_surface` 的返回元素形态（直接复用 rig 的 `ToolDefinition` 还是 crate 内中性结构）与命令的返回信封形态（`Result<Vec<SessionToolInfo>, String>` 的具体包裹）；
- 抽屉外壳细节：抽屉头行措辞全文、`<pre>` 的 JSON 缩进与分隔形态、`data-testid` 的最终命名（本提案记 `session-meta-tool-surface` 为预测值）；
- 前端懒取的重取策略（每次打开都现取 vs 同会话内复用上次结果）——约束是零轮询、零订阅、单次取数、失败可读；
- `compose.rs` 现有 `assemble_injections`（私有）与 `mount::definitions`（`pub(crate)`）的可见性是否需要微调以让 `tool_surface` 位于 `compose.rs` 同模块内（无需暴露）；
- `root` 通道已裁决，不再待定（`SessionMeta` 的 root 取自会话状态面 `UseAgentSessionState.root`）；`root === null` 时的可读提示文案与取数状态机形态由 design 定稿。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Desktop.Components.Agent.SessionPanel` | 会话面板骨架与 `SessionPanelState` 字段面零改动（新面落在 `AgentSessionView` 元信息行；`root` 取自会话状态面 `UseAgentSessionState.root`，不经面板透传；抽屉开合态与取数由该组件自持，不新增状态字段） |
| `Desktop.Views.Architecture` | 注入形态宿主（`archi-chat-panel.tsx`）与 `use-archi-chat` 源码零改动——`root` 经 `UseAgentSessionState.root` 透出，宿主不传 `root` prop |
| `Desktop.Views.Changes.Agent` | 注入形态宿主（`change-chat-panel.tsx`）与 `use-change-chat` 源码零改动（同上） |
| `Desktop.Views.Config` | 注入形态宿主（`config-chat-panel.tsx`）与 `use-config-chat` 源码零改动（同上） |
| `Desktop.Views.Explores` | 注入形态宿主（`explore-detail-pane.tsx`）与 `use-explore-session` 源码零改动（同上） |
| `Desktop.Views.AgentDebug` | 注入形态宿主（`agent-debug-view.tsx`）源码零改动（同上） |
| `Backend.Core.Workflow` | 注入面与相位提示词零改动（工具面是只读现算投影，不新增名字清单条目、不改 archi 矩阵、不改任何角色 md） |

---

## 验收标准

| ID | 变更实现 | 验收条件 |
|----|---------|----------|
| AC-1 | 单源投影 | `tool_surface(provenance, prompt)` 实现体**只**调 `assemble_injections` 与 `mount::definitions`（grep 型断言 + 行为断言：无名字清单 / 追加分支 / 档位 / 落库 / 文件读取的第二份实现） |
| AC-2 | 等价锚 | 同一 `(provenance, prompt)` 下，投影逐项与 `sdk/loop::run` 实际发出的 `request.tools` 三字段（`name` / `description` / `parameters`）逐字节相同、项数与次序相同（扩 `loop` 既有同型断言） |
| AC-3 | 各臂同源 | 对 `explore` / `archi` / `config` / `change` 多角色（含 evaluator / decision / 未命中行 / 畸形 `source_ref`）/ `debug` 取投影：项数、项序（registry 序非清单书写序）与同来源 `RunStarted.tools` 面一致（ask / finish 两位独立追加） |
| AC-4 | prompt 空串边界 | evaluator provenance 下投影的 `finish_step` 在场且不含 `items[].id.enum`（仍为合法 JSON Schema）；其余项与其余字段零差异；decision 形态与带 prompt 时逐字节相同（差异只此一处） |
| AC-5 | 保真度边界 | 投影无 `web_search` 项（即便 anthropic 协议开 `web_search`）、无 tier / 可执行性字段、不调用 `policy::allows`；`write` / `bash` 项在 `Default` 语义下照常在场 |
| AC-6 | 命令面 | `session_tool_surface(root, session_id)`：blank root → 空结果（不进库解析）；查无 session id → 显式 `Err` 直透；跨 root 隔离（A 的 root 查不到 B 的会话）；走 `store_task` 阻塞池（沿 `session_detail` 同型） |
| AC-7 | 只读零副作用 | 命令体无写库、无会话发起 / 续轮 / 补充说明 / 停止、无订阅 / 广播；同入参重复调用返回逐字节相同；`agent_sessions` / `session_detail` 的 `SessionSummary` 字段面与载荷零增长 |
| AC-8 | 出线与生成物 | 新增出线 DTO `SessionToolInfo { name, description, parameters }`（camelCase，`parameters` 不透明 JSON；zod 生成物可校验）；`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `sessionToolSurface` 与 `SessionToolInfo`；命令名清单 / 出线 DTO 清单 / 尾部追加序守卫同 change 随动；生成物零手改 |
| AC-9 | 前端入口与懒取 | 元信息行在有会话时渲染「工具面」入口（与「系统提示词」并排，`data-testid` 可查）；无会话（`sessionId` 为 null / 未装载）不渲染入口、不占位；有会话且 `preamble` 为 null 时入口照常渲染；**注入形态（`SessionPanel` 三面板 / explore 详情 / debug 时间线）与自持形态（历史重放 / 流程步骤转录）一律可取得 `root`**：`root` 取自会话状态面 `UseAgentSessionState.root`（`useAgentSession` 入参原样回传），不要求宿主或 `SessionPanel` 另传 `root`（5 处注入宿主与 `SessionPanel` 零改动）；**未打开抽屉零 `session_tool_surface` invoke**，打开后恰一次 invoke `session_tool_surface(root, sessionId)`；`root` 为 null 时呈现可读提示且零 invoke、不崩溃；`Err` 呈现为可读文案 |
| AC-10 | 前端抽屉形态 | `StandardDrawer` 标题「工具面」；头行含「按当前来源与当前版本推导」措辞 + evaluator enum 说明 + `N 项 · 约 M KB`（`TextEncoder` 现算）+ 来源；原文为整段 `<pre>`（等宽、`whitespace-pre-wrap`、可选中、限高滚动），逐项 `name` / `description` / `parameters` 原文（JSON 缩进）；**无 `input_schema` 字样**；零写面、不进对话流、不按轮切换；不新增导出（桶导出与 `AgentSessionViewProps` 零变更） |
| AC-11 | 范围与回归 | 产品面 diff 限于「涉及模块」6 个模块的声明面（`Desktop` 的 diff 仅 `hooks/use-agent-session.ts` 一处；5 处注入形态宿主与 `SessionPanel`、三处来源 hook 源码零 diff）；注入面 / 转录 / `RunStarted.tools` / 模型拓扑零改动；`pnpm -C packages/desktop run check`（`server:check` → `bindings:export` → `client:check`）+ `vp test` + `cargo test --workspace` 全绿 |
| AC-12 | 版本交付（归档时执行） | `packages/desktop/package.json` `version` patch +1（当前 0.7.82 → 0.7.83）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动 |

---

## 风险

| 风险 | 影响 | 概率 | 缓解措施 |
|---|---|---|---|
| **D3 空串 prompt 的 enum 缺席**：evaluator 的 `finish_step` 展示比实际下发宽松（少一个 `items[].id.enum` 约束，<300B） | 有人以为「实际下发没有 enum、可瞎编 ID」 | 中 | spec 写明差异方向是展示比实际宽松（实际每轮 `evaluator_prompt` 都带 prompt）；抽屉措辞注明「仅 evaluator」；不为此传真 prompt（跨轮会变，D7 已裁定不做按轮切换） |
| **现算 ≠ 史实**：存量会话的 `RunStarted.tools` 是旧名 / 缺项（工具重建前的历史），抽屉现算的是当前代码的工具面 | 用户可能把现算当「那一轮实际下发的」 | 中 | 抽屉头行明写「按当前来源与当前版本推导」；本方案不与转录比对、不标注差异（无「史实对照」承诺） |
| **5 条保真度边界不可见**：`web_search`、evaluator enum、可见≠可执行（`policy` 三档）、MCP 恒空、registry 序 | 用户可能误读「工具面 = 模型看到的全部」 | 中 | spec 显式认账 5 条；抽屉措辞覆盖 enum 一条；其余不呈现（原文保真优先）——不在本变更扩面 |
| **入口条件易被照抄**：工具面入口的渲染条件（会话在场）与「系统提示词」入口（`preamble !== null`）不同 | 实现照抄 `preamble !== null` 判据，导致无快照会话的入口消失 | 中 | spec 明写「MUST NOT 照抄快照面判据」+ 场景「有会话但 preamble 为 null 时入口照常渲染」；测试锚 |
| **root 通道改在共享状态面**：`UseAgentSessionState` 增 `root` 只读字段（`useAgentSession` 入参原样回传，横跨注入 / 自持两类共 7 处宿主） | 共享类型扩一字段——构造 `UseAgentSessionState` 替身的测试需随动补字段；实现若仍从 `props.root` 取值，注入形态继续零 invoke | 低 | spec 明写 root 来源 = `UseAgentSessionState.root` + 场景「注入形态宿主零改动即得 root」（宿主未传 `root` prop 仍恰一次 invoke）；三处来源 hook 与 5 处注入宿主源码零改动（结构透出）；AC-9 / AC-11 同步兜底；测试随动归测试相位 |
| **explore §8 未决（tier / 可执行性标注）按「不标注」收口** | 若评审要求「可见 ≠ 可执行」明示，需要增量改动 | 低 | 本提案显式收口并写入风险；后续要标注时作为独立增量（会引入非原文信息与 `policy` 档位依赖，需单独裁决） |
| **未归属锚点**：`packages/desktop/package.json` 不在任何元素 `path` 内（模型未覆盖的非源码文件） | 版本号随动不属模块面，可能被误判为范围外改动 | 低 | 版本纪律（AGENT.md）明写该文件随每次桌面源码改动 patch +1；本提案「未归属锚点」处登记，模型不为此新建元素 |
| **既有 spec 回退会撞上**：`desktop-agent-execution`「SDK 引擎系统提示词（AGENT.md 注入）」仍含已退役的「指引常量」措辞（explore §7.3） | 本变更若引用快照正文段数会读错；对主 spec 的手改可能在归档时被覆盖 | 低 | 本提案不引用快照正文段数（按代码两段）；一律走 `openspec/changes/` delta 流程，不直接改主 spec；该回退不属本变更因果面，不在此顺带修复 |
| **模型资产缺口（既有）**：`Backend.Infra.AgentRuntime` / `Backend.Shell` 的 doc / schema / generated 缺盘，`Desktop` / `AgentSessionView` 的 `entry` 未声明 | 本相位只处理拓扑类欠账，不补这些 | 低 | 本变更零新增拓扑；缺口按 `archi_detail` 的 `gaps` 原样保留，属 doc / api 相位；`Backend.Core.Agent` 的接口面本相位不写 `.schema.json`（接口真值来自代码） |
| **生成物与 DTO 连锁**：新命令 + 新出线 DTO 会让命令名清单 / 出线 DTO 清单 / 尾部追加序断言 / zod 表项一并变化 | 漏改一处即守卫测试红 | 高（必然发生） | AC-8 兜底：同 change 随动 + `bindings:export` 再生成 + 全管线回归（AC-11）；MUST NOT 手改生成物 |
