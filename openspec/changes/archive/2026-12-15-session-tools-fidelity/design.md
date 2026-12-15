# 设计: session-tools-fidelity

> **变更**: session-tools-fidelity（会话窗口的「工具面」原文可见性）
> **状态**: 设计定稿 + T14 回溯对齐修订 + **回溯收口修订（root 通道：`UseAgentSessionState.root`）**（基于已定稿 `proposal.md` / `explore.md` 与两份 delta spec：`desktop-agent-execution` / `desktop-agent-chat-infra`；本轮修订见下「提案与规格同步状态 · 本轮修订（回溯收口 · root 通道）」）
> **基于**: `proposal.md`（D1–D9 九项拍板 + AC-1…AC-12 + 风险表 + 四个「待定（design 定稿）」+ 回溯收口修订（`root` 通道））、`explore.md`（§0–§8）
> **性质**: **只读可见面轮**——后端加一个 crate 级现算投影 `tool_surface` + 一个出线 DTO `SessionToolInfo` + 一条只读 IPC 命令 `session_tool_surface`；前端会话元信息行加第二个只读抽屉入口（组件内私有 `ToolSurfaceDrawer`）、前端共享会话状态面 `UseAgentSessionState` 增只读字段 `root: string | null`（`hooks/use-agent-session.ts` 一处，注入 / 自持两形态一律可寻址 workspace 库）；生成物经 `bindings:export` 再生成；**同批把新增导出类型 `SessionToolInfo` 写进 `Backend.Core.Agent` 的接口定义（`Agent.schema.json`）并经 `archi_contract(generate)` 刷新其 `lib.i.rs` 生成物**。**不改注入面、不改转录、不改模型拓扑**。
>
> **本篇边界**: `crates/core/agent`（新增一个 DTO 类型 + 其 `.i.rs` 生成物刷新）、`crates/infra/agent`（新增一个投影函数 + `lib.rs` 再导出）、`src-tauri/src/commands/{exec/mod.rs,mod.rs}`（一条命令 + `all_commands!` 一行）、前端 `hooks/use-agent-session.ts`（`UseAgentSessionState` 增只读 `root` 字段 + `useAgentSession` 入参原样回传）、前端 `agent-session-view.tsx`（入口 + 私有抽屉 + `root` 取自会话状态面 `state.root`）、生成物（`bindings:export` 再生成）、`packages/desktop/package.json` 版本行、接口定义 `.dev-team/architecture/models/Backend/Core/Agent.schema.json`（追加 `SessionToolInfo`；`archi_resolve` 映射 `element = null`，归 `### 无归属`）。测试用例与断言随动归测试相位（见末节「下游随动（非本相位改动）」），本篇不写测试策略、不执行静态检查 / 回归。

---

## 提案与规格同步状态

proposal 的四个「待定（design 定稿）」在本篇全部收口：

| # | proposal 待定项 | 本篇定稿 | 落点 |
|---|---|---|---|
| 1 | `tool_surface` 返回元素形态与命令返回信封 | 投影直接返回 `Vec<SessionToolInfo>`（core 契约形状，**唯一**三字段形状）；命令返回 `Result<Vec<SessionToolInfo>, String>`，blank root → `Ok(vec![])` | DD1 / DD3 |
| 2 | 抽屉外壳细节（头行措辞 / JSON 形态 / `data-testid`） | 文案常量、`JSON.stringify(tools, null, 2)`、`testid` 逐项定稿（见 DD7） | DD7 |
| 3 | 前端懒取的重取策略 | **每次打开抽屉现取一次**（不做跨开合缓存）；打开期间不重复、关→开重触发；`root` / `sessionId` 变更即重取 | DD8 |
| 4 | `assemble_injections` / `mount::definitions` 可见性是否要微调 | **无需调整**：`tool_surface` 落 `compose.rs` 同模块，`assemble_injections` 私有可达、`mount::definitions` `pub(crate)` 同 crate 可达 | DD2 |

> 另：proposal「待定（design 定稿）」列的 `root` 通道已由回溯收口裁决（`SessionMeta` 的 `root` 取自会话状态面 `UseAgentSessionState.root`，DD12）；`root === null` 的可读提示文案（`TOOL_SURFACE_ROOT_MISSING = '未提供 workspace root，无法读取工具面'`）与取数状态机形态（`ToolSurfacePhase` 四态）分别由 DD7 / DD8 定稿。

### 本轮修订（回溯收口 · root 通道：`UseAgentSessionState.root`）

回溯原因：AC-9 与 `desktop-agent-chat-infra`「会话工具面原文的只读可见面」的「打开抽屉呈现工具面原文」场景未达成——前稿把 `root` 取自 `AgentSessionViewProps.root`，而**注入形态 5 处宿主**（`session-panel.tsx` 三面板共用、`explore-detail-pane.tsx`、`agent-debug-view.tsx`）均不传 `root` prop ⇒ 注入形态下 `root === null`、打开抽屉零 invoke（仅自持形态两处宿主可用）；前稿将此事留作「待决问题 1」未裁决。proposal 已按回溯裁决修订：**`UseAgentSessionState` 增只读字段 `root`**（`hooks/use-agent-session.ts` 一处，`useAgentSession` 入参原样回传），注入形态 5 处宿主与 `SessionPanel` 零改动即得；「涉及模块」+`Desktop`（6 个）；AC-9 / AC-11 与 `desktop-agent-chat-infra` delta spec 同步修订。本稿落地：

1. **新增 `### 模块 Desktop`**（覆盖 `./packages/desktop/src/`；`hooks/use-agent-session.ts` 由根路径兜底认领，`archi_resolve` 读数 `element = Desktop` / `via = path` / `matched = packages/desktop/src`）：`UseAgentSessionState` 增只读字段 `root: string | null`；`useAgentSession` 返回对象增 `root: params.root`（入参原样回传）；`UseAgentSessionParams` 零变更；「公共函数 / API」表 `useAgentSession` 一行、「类型定义」表 `UseAgentSessionState` 一行；**接口面留白 / 无可用契约**（`Desktop.schema.json` 不在盘，既有 `schemaMissing` 缺口，本相位不补写）。
2. **`AgentSessionView` 的 `root` 来源改会话状态面**：`AgentSessionView` 给 `SessionMeta` 传 `root={state.root}`（`state = session ?? internal`）——注入形态取来源侧 `useAgentSession` 状态面（三处来源 hook 与 `useExploreSession` 均以 `root` 调 `useAgentSession`，字段结构透出），自持形态取内部 `useAgentSession` 的入参回传（同值）；`AgentSessionViewProps.root` / `SessionMeta` / `ToolSurfaceDrawer` 入参形状零变更；`root === null` 只余「未选定 workspace / 未就绪」一种语义（可读提示、零 invoke、不崩溃）。
3. **待决问题 1 收口**（划掉）；事实校准 1 改写为已裁决记载；DD9 的 `root` 来源改写 + 新增 DD12；「不要修改（实现期红线）」放开 `hooks/use-agent-session.ts` 的 `root` 字段一处（其余零改动）；「禁止修改文件」按 proposal 的 7 个禁止修改模块经 `archi_detail` 覆盖范围补齐翻译（前稿仅列 2 个；5 处注入宿主模块现逐条落入禁止面）。
4. **零拓扑改动不变**：`Desktop` 既有（`path = ./packages/desktop/src/`），`use-agent-session.ts` 已由它认领；`agent-session-view.tsx` 既有依赖不变（零新 import 边、零新边）；模型声明零 diff。

### 上轮修订（回溯对齐 · T14：`design.md` ⇄ 接口协议一致）

上一轮 test-design 的 T14 失败点名三处：① `Agent.schema.json` 在盘且非空（1 个 `x-function` `new_session_id` + 19 个 `$defs` 类型，20 个 `properties` 键）；② `design.md` 新增的 `SessionToolInfo` 在 schema 的 `properties` / `$defs` 均无对应具名类型；③ 「接口面留白 / 无可用契约」声明与协议非空事实不符（T14 的缺失降级只在协议为空 / 缺失时给）。本轮按「**新增导出面由契约拥有**」对齐两侧（先例：`2026-12-11-archi-graph-agent-tools` v3 的 P2 全量版）：

1. **`Backend.Core.Agent` 的接口定义同批落盘**：`Agent.schema.json` 的 `$defs` 在 `SessionPreambleInfo` 之后追加 `SessionToolInfo`（`type: object`；三字段 `name` / `description` / `parameters`，`required` 三字段全必填；`parameters` 无 `type` 约束 = 不透明 JSON），`properties` 在 `SessionPreambleInfo` 与 `SessionSummary` 之间追加 `"SessionToolInfo": { "$ref": "#/$defs/SessionToolInfo" }`（导出名与定义名同名）；`archi_contract(action = "generate")` 刷新 `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs`（本批唯一改动的生成物；幂等）。`SessionToolInfo` 的条目与「类型定义」表**同名同形**（三字段、camelCase、`parameters: serde_json::Value`、无 `Eq`）。`Agent.md` 不在本相位更新。
2. **「接口面留白 / 无可用契约」声明按事实更正**：`Backend.Core.Agent` 的 schema 在盘非空（`archi_detail` 读数：`ops = ["new_session_id"]`、`types` 19 个）——它不是留白，前稿该句**作废**；本批之后读数为 1 op（不变）/ 20 个 `$defs` 类型（+`SessionToolInfo`）/ `properties` 21 键（20 类型导出 + 1 op）。
3. **`tool_surface` / `session_tool_surface` 的归属**：两者**都不是** `Backend.Core.Agent` 的接口面——`tool_surface` 属 `Backend.Infra.AgentRuntime`（crate 导出函数）、`session_tool_surface` 属 `Backend.Shell`（IPC 命令）。这两个元素的 `.schema.json` **不在盘**（`archi_detail` 的 `assets.interface.present = false`，既有 `schemaMissing` 债；模型 `api` 未显式置 `none`，缺省 `declared`）⇒ 对它们**无可用契约**（可核验原因 = 接口定义文件不在盘，不是留白、不是缺漏）；本变更不补写整面接口定义（AC-11 范围 + 接口定义按元素整面落盘），其导出面登记在两能力 spec 的 `## Module Contract`。
4. **契约先行的落地窗口是红的（预期）**：`SessionToolInfo` 已进接口定义而代码尚未落地 ⇒ `archi_check` 报 `apiMissing` 一条（点名 `Backend.Core.Agent` 的 `SessionToolInfo`；因 `crates/core/agent/src/lib.i.rs` 未被模块树引用，该读数降级为 warn，`passed` 仍为 `true`）。这是「契约对就改代码追上它」的正常态，由实现相位按 `tasks.md` 阶段一补齐；MUST NOT 用删契约、放宽判据或 `api = none` 消红。

### 事实校准（proposal / spec 措辞 vs 工作树；不改需求意图，只定实现形态）

1. **注入形态 `root` 通道（已裁决：`UseAgentSessionState.root`）**。`ToolSurfaceDrawer` 要 invoke `session_tool_surface(root, sessionId)`，两个入参分别是 `root` 与 `summary.row.id`（元信息行已在手）。前稿缺口（注入形态 5 处宿主不传 `root`、`useAgentSession` 状态面无 `root`）已由 proposal 回溯裁决收口：`useAgentSession` 把入参 `root` 原样回传为状态面只读字段 `root`（`hooks/use-agent-session.ts` 一处；`UseAgentSessionParams` 零变更），`AgentSessionView` 以 `state.root`（`state = session ?? internal`）喂 `SessionMeta` → `ToolSurfaceDrawer`——注入形态（`session-panel.tsx` 三面板、`explore-detail-pane.tsx`、`agent-debug-view.tsx`）与自持形态（`agent-run-history.tsx` / `session-transcript-panel.tsx`）一律可得；5 处注入宿主与 `SessionPanel`、三处来源 hook 源码零改动（`use-archi-chat` / `use-change-chat` / `use-config-chat` / `use-explore-session` 均已以 `root` 调 `useAgentSession`，字段结构透出）。`root === null` 只剩「未选定 workspace / 未就绪」一种语义：入口照常渲染，抽屉打开给可读提示、零 invoke、不崩溃（见 DD12）。
2. **AC-10 与 spec 的「可注明 anthropic 线名」冲突时取 AC-10**：chat-infra spec 措辞「措辞可注明 `parameters` 对应的 anthropic 线名」是许可不是要求，而 AC-10 机械断言「**无 `input_schema` 字样**」是硬判据 ⇒ 抽屉文案从严：**任何位置不出现 `input_schema`**（字段名只呈现 `name` / `description` / `parameters`）。
3. **AC-11 括注的 `api:check` 在当前 `package.json` 不存在**：`check` 实测为 `server:check` → `bindings:export` → `client:check`（无 `api:check` 脚本）。设计按实况落笔，不新增脚本；AC-11 的工具链口径以实况为准。
4. **命令登记走尾部追加**：AC-8 点名「尾部追加序守卫同 change 随动」，而 `bindings/mod_test.rs` 现存「`getChangeTestReport` 为清单末条」的守卫 ⇒ `all_commands!` **末尾追加** `session_tool_surface`（`getChangeTestReport` 之后），既有条目零位移；生成物 `commands` 对象尾条变为 `sessionToolSurface`（守卫测试随动归测试相位）。
5. **前端调用面走 `ipc` 而非 `commands`**：`desktop-ipc-runtime-guard` 要求业务代码 MUST NOT 直接调用 `commands.<name>(...)` ⇒ `ToolSurfaceDrawer` 调 `ipc.sessionToolSurface(root, sessionId)`（`@/lib/ipc`）。`@/lib/ipc` 归属祖先包 `Desktop`（未被叶元素认领）⇒ **不产生元素间新边**（同型先例：`ToolCards` 已 `import { ipc } from '@/lib/ipc'`，其声明出边只有两条）。`archi_check` 对 `Desktop.Components.Agent.AgentSessionView → Desktop` 的 `undeclaredDependency`（3 处命中：`@/hooks/use-agent-session` / `@/lib/token` 既存 + 本变更新增的 `@/lib/ipc`）属既存登记缺口（warn 档），模型声明零改动、按 `archi_check` 原样保留（`passed` 仍 `true`）。
6. **命令取 provenance 用「查会话行」而非 `find_session_detail`**：`session_detail` 的单查装配会读转录 / 轮行 / 快照表（体量随会话增长），而本命令只需 `source` / `source_ref` 两列 ⇒ 走 `Store::find_session` 主键直查（行级读，零转录读）；查无会话文案复用同一模板 `会话不存在: id={session_id}`（与 `StoreQuery::find_session_detail` 逐字同口径）。
7. **`rig::completion::ToolDefinition` 是 `PartialEq`/`Clone`/`Serialize`/`Deserialize` 且三字段 `pub`**（rig 0.43 `completion/request.rs:58`）；`sdk/loop.rs` 的请求组装为 `mounts.iter().map(|mount| mount.definition.clone())`（`:323-325`），`RunStarted.tools` 取 `mount.definition.name`（`:232-241`）。投影与实发同源因此是结构事实。
8. **模型 `api` 字段与接口文件在盘是两件事**：`archi_detail` 的元素字段 `api` 是模型声明（缺省 `declared`，只有显式 `api = "none"` 才是 none——`Desktop.GeneratedBindings` 是显式 none），而 `assets.interface.status` / `present` 是**接口文件在案事实**（`Backend.Core.Agent` 在盘且非空、`Backend.Infra.AgentRuntime` / `Backend.Shell` 不在盘、`AgentSessionView` 在盘留白）。proposal 表格把 `Backend.Infra.AgentRuntime` / `Backend.Shell` 记成「元素 `api = none`」是误记（本稿按实测读数写为「无可用契约」+ 原因，**不改模型、不改 proposal**）；`Backend.Core.Agent` 被记成「接口面留白 / 无可用契约」同样是误记，已按本轮修订更正并同批补写接口定义。

---

## 关键设计决策（DD1–DD12）

> proposal 的 D1–D9 九项拍板与两份 delta spec 已钉语义，不重复。下表是 spec 未定死的形状裁决——每条含「为什么另一种写法会坏」。

| # | 议题 | 定稿 | 理由 |
|---|---|---|---|
| DD1 | `tool_surface` 的返回元素与命令信封 | `pub fn tool_surface(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<SessionToolInfo>, String>`（`SessionToolInfo` = `agent::SessionToolInfo`）；命令原样返回 `Result<Vec<SessionToolInfo>, String>`（**命令零二次映射**） | proposal 待定项列的两条（复用 rig `ToolDefinition` / crate 内中性结构）都不如「直接产出出线 DTO」：① 返回 rig 类型会把 `=0.43.0` pin 的第三方类型钉进 `agent-runtime` 的 `lib.rs` 公共签名（该 crate 现有公共面是 rig-free：只有 `agent` / `store` / `foundation` 类型），且壳 crate 不依赖 rig；② 另立 `ToolSurfaceEntry` 会造**第三份**同形三字段（rig `ToolDefinition` / 新结构 / `SessionToolInfo`），违「同一事实不设第二份形状」；③ `SessionToolInfo` 就是「三字段原文」的唯一契约形状，投影直接产出、命令原样返回是最薄包装。映射（`ToolMount.definition` 三字段 → `SessionToolInfo`）属 spec 明许的「含其结果映射」 |
| DD2 | 投影实现体与可见性 | `compose.rs` 新增 `tool_surface`（自由函数，紧跟 `assemble_injections` 之后）；实现体**只有** `assemble_injections(provenance)?` + `mount::definitions(&injections, prompt)?` + 一次 `.into_iter().map(...)` 字段搬运；`assemble_injections`（私有）与 `mount::definitions`（`pub(crate)`）**可见性零改动** | 同模块 / 同 crate 可达，调可见性就是无由扩面；体不动 `policy` / `registry` / 名字清单 / `ask`·`finish` 追加分支——AC-1 的 grep 型断言只在体里看到那两个函数名。`lib.rs` 以 `pub use compose::{compose_turn, tool_surface, ComposedTurn};` 再导出（沿 `compose_turn` 同址） |
| DD3 | 命令取 provenance 的路径与错误面 | `commands/exec/mod.rs` 新增 `session_tool_surface_inner`：blank root → `Ok(vec![])`（不进库解析）；`stores.for_root(root)` → `store.find_session(session_id)`（`Err` 直透）→ `None` ⇒ `Err(format!("会话不存在: id={session_id}"))`；`Some(record)` ⇒ `SessionProvenance { source: record.source, source_ref: record.source_ref }` → `agent_runtime::tool_surface(&provenance, "")`（**prompt 恒空串**） | 「查会话行」是行级主键直查（`find_session_summary` 会读转录 / 轮行 / 快照表，转录随会话增长——拿 20KB 工具面的命令去背一份可能更大的转录毫无理由）。错误文案与 `session_detail` 同模板；`Err` 一路 `?` 直透（含 `tool_surface` 的装配 `Err`） |
| DD4 | 命令三件套与阻塞池 | `session_tool_surface(app, root, session_id)`（`#[tauri::command] #[specta::specta]`，`pub async fn`）→ `session_tool_surface_with<R: tauri::Runtime>`（`pub(crate)` 泛型测试缝）→ `session_tool_surface_inner(&WorkspaceStores, &str, &str)`；`_with` 经 `store_task::run_store_task("会话工具面读取任务失败", app, move \|stores\| …)` | 与 `session_detail` 逐段同型（三件套 + 落阻塞池 + 泛型缝），首 poll 必为 `Pending`（`assert_offloaded` 判据）；无订阅、无广播、无写 |
| DD5 | `SessionToolInfo` 的形态与根导出 | `crates/core/agent/src/session.rs` 追加 `SessionToolInfo { pub name: String, pub description: String, pub parameters: serde_json::Value }`，派生 `Debug, Clone, PartialEq, Serialize, Deserialize, Type` + `#[serde(rename_all = "camelCase")]`（无 `Eq`——`serde_json::Value` 非 `Eq`，与 `SessionRow` 同型）；`lib.rs` 的 `pub use session::{…}` 名单在 `SessionSummary` 与 `TurnSummary` 之间插入 `SessionToolInfo`；**接口定义与生成物同批**：`Agent.schema.json` 的 `$defs` 追加 `SessionToolInfo`（三字段同名、`required` 三字段全必填、`parameters` 无 `type` 约束）、`properties` 以 `$ref` 导出，`archi_contract(generate)` 刷新 `crates/core/agent/src/lib.i.rs`（见「上轮修订（T14）」） | 三字段线名 `name` / `description` / `parameters`（引擎抽象键名，不按协议改名）；`parameters` 为不透明 JSON（specta 经既有 `semantic_types` 配置出线为 TS `unknown`、zod `z.unknown()`，同 `configSnapshot`）。`SessionSummary` / `SessionRow` / `SessionStats` **字段面零变更** |
| DD6 | `all_commands!` 登记位次与生成物尾条 | `commands/mod.rs` 的 `all_commands!` **末尾追加** `$crate::commands::exec::session_tool_surface,`（`getChangeTestReport` 之后）；`bindings:export` 再生成后 `commands` 对象尾条为 `sessionToolSurface`，`bindings.zod.ts` 的 `resultSchemas` 尾部增 `get "sessionToolSurface"() { return z.array(z.lazy(() => SessionToolInfoSchema)); }` | AC-8 点名「尾部追加序守卫同 change 随动」——守卫现状断言 `getChangeTestReport` 为末条，尾部追加即触发该守卫随动（非静默改写既有条目）；同族相邻插入会不动守卫，与提案措辞不符。生成物 MUST NOT 手改 |
| DD7 | 抽屉形态（标题 / 文案 / 体量 / JSON / testid） | `StandardDrawer`（`title="工具面"`、`data-testid="session-tool-surface-drawer"`、`containerClassName="w-[720px] max-w-[85vw]"`，受控 `open` / `onOpenChange`、无 `trigger`）；头行两段：① 静态指引常量 `TOOL_SURFACE_GUIDE = '按当前来源与当前版本推导（不是某一轮的冻结下发）；清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）。'`（`data-testid="session-tool-surface-guide"`）② 元信息行 `来源 {sourceLabel}` + ready 后追加 ` · {N} 项 · 约 {M} KB`（`data-testid="session-tool-surface-meta"`）；**整份原文** = `JSON.stringify(tools, null, 2)` 塞单一 `<pre>`（`data-testid="session-tool-surface-content"`，等宽 / `whitespace-pre-wrap` / `wrap-break-word` / `select-text`，沿 `PreambleDrawer` 同款类名），外层 `max-h-[60vh] overflow-auto`；`sourceLabel` = `provenance.sourceRef === null ? provenance.source : \`${provenance.source} · ${provenance.sourceRef}\``；`bytes = new TextEncoder().encode(text).length`，`M = Math.max(1, Math.round(bytes / 1024))`；加载态 `加载中…`（`data-testid="session-tool-surface-loading"`）；错误态原文 `String(cause)`（`data-testid="session-tool-surface-error"`） | `JSON.stringify(…, null, 2)` 的数组形态一次性满足「整份原文拼成一段」与「逐项按返回序呈三字段、`parameters` JSON 缩进」两条（对象键序 = 返回顺序）；`TextEncoder` 是 Web 标准、零新依赖、与「UTF-8 字节数」判据逐字对位（`String.length` 是 UTF-16 码元数，中文算错）；`M` 取整到 KB、下限 1 避免「约 0 KB」；**`input_schema` 字样零出现**（事实校准 2）；抽屉内零输入框 / 零提交 / 零重载按钮（零写面） |
| DD8 | 懒取策略与取数状态机 | 组件内四态 `ToolSurfacePhase = { kind: 'idle' } \| { kind: 'loading' } \| { kind: 'ready'; tools: SessionToolInfo[] } \| { kind: 'error'; message: string }`；`useEffect` 依赖 `[open, root, sessionId]`：`open === false` 早退；`root === null` ⇒ `error`（提示文案、零 invoke）；否则置 `loading` → `ipc.sessionToolSurface(root, sessionId)` → `ready` / `error`（`String(cause)`）；清理函数置 `cancelled` 防过期回写。**每次打开恰一次 invoke**（关→开重触发；打开期间不重复）；`root` / `sessionId` 变更即重取；未打开零 invoke，零轮询、零订阅 | 「每次打开现取」= 严格对齐「抽屉打开时 invoke 一次」的逐次语义，且现算幂等（AC-7）⇒ 无可缓存判别面（不做「上次结果 + 会话变了才失效」的第二判据）；待定项 3 收口 |
| DD9 | 入口落点、在场条件与 `root` 来源 | `SessionMeta` 新增 `root: string \| null` 入参（`AgentSessionView` 传 `root={state.root}`——会话状态面 `UseAgentSessionState.root`，`state = session ?? internal`）并在既有 `{summary.preamble !== null && <PreambleDrawer …/>}` **之后**无条件渲染 `<ToolSurfaceDrawer root={root} summary={summary} />`（入口按钮 `Button variant="link" size="xs"`、`data-testid="session-meta-tool-surface"`、`aria-label="工具面"`、文案「工具面」）；**在场条件 = `SessionMeta` 已渲染**（即 `state.session !== null`），**MUST NOT** 复用 `preamble !== null` 判据；`sessionId` 取 `summary.row.id`，`来源` 取 `summary.row.provenance` | 元信息行只在有会话时渲染 ⇒「无会话不渲染、不占位」结构性成立；`AgentSessionViewProps` / `AgentSessionActions` / 桶导出逐字零变更；`root` 取自会话状态面 `UseAgentSessionState.root`（DD12）——注入形态 5 处宿主与 `SessionPanel` 零改动即得、自持形态同值；`AgentSessionViewProps.root` 仍只作自持形态 `useAgentSession` 入参（字段面零变更） |
| DD10 | 调用面与边 | `agent-session-view.tsx` 新增 `import { ipc } from '@/lib/ipc'` 与 `SessionToolInfo` 类型 import；**不直接 import `commands`**；既有 `→ Desktop.GeneratedBindings` / `→ Desktop.Components.Standard.Drawer` 两条边沿用（`@/lib/ipc` 归属祖先包 `Desktop`，零新边） | `desktop-ipc-runtime-guard`：业务代码 MUST NOT 调 `commands.<name>`，`ipc` Proxy 对新命令零改动自动覆盖（参数面 strict 本地拒 / 结果面 soft-report）；模型拓扑零改动 |
| DD11 | 契约资产、拓扑与版本 | **契约资产恰一处写入**：`Backend.Core.Agent` 的接口定义 `.dev-team/architecture/models/Backend/Core/Agent.schema.json` 追加 `SessionToolInfo`（`$defs` + `properties` `$ref` 导出，与「类型定义」表同名同形），并经 `archi_contract(action = "generate")` 刷新 `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs`（本批唯一改动的生成物；MUST NOT 手改；`archi_check` 的 `artifacts` 三类差异为空）。`Agent.md` 不在本相位更新。**其余接口定义零写入**：`Backend.Infra.AgentRuntime` / `Backend.Shell` 的 `.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` 债；模型 `api` 缺省 `declared`——**无可用契约**，原因 = 接口定义文件不在盘；本变更不补写整面接口定义，导出面登记在两能力 spec 的 `## Module Contract`）；`Desktop.Components.Agent.AgentSessionView` 的 schema 在盘且**留白**（`$defs {}` + `properties {}`、零 op / 零类型，本变更零新增导出 ⇒ 两侧一致）；`Desktop.GeneratedBindings` 为 `api = none` 的生成物目录；`AgentSessionView.md` 不在本相位更新。**模型拓扑零改动**（零元素 / 零边 / 零 `path` / 零 `entry`；模型声明 `.dev-team/architecture/graph/**` 零 diff）。登记簿说明：实现已落地 ⇒ `archi_check` 的 `undeclaredApi` 读数里含本变更新名（`Backend.Shell → Backend.Core.Agent` 未列的 `SessionToolInfo`、`Backend.Shell → Backend.Infra.AgentRuntime` 未列的 `tool_surface`、`Backend.Infra.AgentRuntime → Backend.Core.Agent` 未列的 `SessionToolInfo`），与两条边各自的既存未列名单聚合成 warn（`passed` 仍 `true`）；本相位**不改登记字段、不改模型声明**（拓扑零改动），由后续登记相位按 `archi_check` 的 `undeclaredApi` 逐条收口。**契约先行窗口已闭合**：实现相位阶段一已落 `SessionToolInfo`，`archi_check` 的 `artifacts` 三类差异为空（`lib.i.rs` 与接口定义同版）；MUST NOT 用删契约 / 放宽判据 / `api = none` 消红。版本：`packages/desktop/package.json` `0.7.82` → `0.7.83`；`tauri.conf.json` 经 `"../package.json"` 跟随；`src-tauri/Cargo.toml` 的 `dev-team = 0.1.0` 不动 | 提案「涉及模块」的 api / doc 列按 `archi_detail` 实测读数逐条更正（见「上轮修订（T14）」与事实校准 8）；`design.md` 与接口定义同名同形（T14）；不越权补两个元素的整面接口定义（既有缺口按 `archi_detail` 原样保留）；登记簿按「能不能从代码 / 磁盘事实读出」判（当前读不出新名 ⇒ 不登记）；版本纪律（AGENT.md）+ AC-12 |
| DD12 | `root` 通道（回溯收口） | `packages/desktop/src/hooks/use-agent-session.ts`：`UseAgentSessionState` 增只读字段 `root: string \| null`，`useAgentSession` 返回对象增 `root: params.root`（入参原样回传）；`UseAgentSessionParams` 与其余字段 / 行为零变更；`AgentSessionView` 给 `SessionMeta` 传 `root={state.root}`（`state = session ?? internal`：注入形态取来源侧 `useAgentSession` 状态面，自持形态取内部 `useAgentSession` 入参回传）；`SessionMeta` / `ToolSurfaceDrawer` 入参形状零变更；`TOOL_SURFACE_ROOT_MISSING` 语义收窄为「root 缺席（未选定 workspace / 未就绪）时的可读提示（零 invoke）」 | 回溯裁决路径：proposal 选定「`UseAgentSessionState` 携 `root`」——改动最小（一处状态面只读字段 + 一处传参改 `state.root`），横跨 7 处宿主（5 注入 + 2 自持）零改动即得；① `SessionPanel` 透传 `root` 撞禁止修改模块并连锁 5 处宿主；③ 5 处宿主补传 `root` 撞 AC-11。字段是入参回传不是新状态（`useAgentSession` 已持 `params.root`），故不违「三处来源 hook 源码与自有返回字段零改动」（`SessionPanelState` 字段面零变更；`UseAgentSessionState` 是共享状态面，只增此一个只读字段）；`UseAgentSessionState` 替身测试补字段随动归测试相位 |

---

## 架构组件

### 1. 单源现算投影（`packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`）

- **职责**：给「会话工具面三字段原文」一个只读、现算的投影出口，使展示面与注入面结构单源（同一对函数 `assemble_injections` + `mount::definitions`）。
- **文件位置**：`compose.rs`（新增自由函数 `tool_surface`，紧跟 `assemble_injections` 之后）；`lib.rs` 的 `pub use compose::{…}` 再导出。
- **依赖**：`agent::SessionProvenance`（入参）、`agent::SessionToolInfo`（返回元素）、`crate::sdk::mount`（`definitions` / `ToolMount`，同 crate）；不新增依赖边。
- **技术**：同步纯函数——无 IO、无 async、无写库 / 文件；体量 = 一次 `assemble_injections` + 一次 `mount::definitions` + 一次字段映射；`Err`（装配层非法名等）原样返回。

### 2. 出线 DTO（`packages/desktop/src-tauri/crates/core/agent/src/session.rs`）

- **职责**：承载工具面单查面的出线项 `SessionToolInfo { name, description, parameters }`（三字段原文、引擎抽象键名、`parameters` 为不透明 JSON）。
- **文件位置**：`session.rs`（`SessionPreambleInfo` 之后、`SessionSummary` 之前）；`lib.rs` 的 `pub use session::{…}` 根导出名单插入。**接口定义同批**：`Agent.schema.json` 的 `$defs` + `properties` 追加 `SessionToolInfo`（与本节形状同名同形），生成物 `lib.i.rs` 经 `archi_contract(generate)` 刷新。
- **依赖**：`serde` / `specta` / `serde_json`（既有，零新增）。
- **技术**：纯数据 struct（`specta::Type` + camelCase）；`parameters: serde_json::Value` 经既有 `semantic_types` 配置出线为 TS `unknown` / zod `z.unknown()`（同 `configSnapshot`）；**不落库**。

### 3. 只读单查命令（`packages/desktop/src-tauri/src/commands/exec/mod.rs` + `commands/mod.rs`）

- **职责**：`session_tool_surface(root, session_id)` 把「某会话的现算工具面」作为独立只读 IPC 面给出（不进 `SessionSummary`、不进会话清单、不进 `session_detail`）。
- **文件位置**：`commands/exec/mod.rs`（命令 + 泛型测试缝 + 私有 inner，紧跟 `session_detail` 三件套之后）；`commands/mod.rs` 的 `all_commands!` 末尾追加一行。
- **依赖**：`store::WorkspaceStores::for_root` / `Store::find_session`（既有）、`agent_runtime::tool_surface`（新）、`store_task::run_store_task`（既有）、`::agent::SessionToolInfo` / `SessionProvenance`（既有导入面 +1）。
- **技术**：薄包装三件套（blank root 守卫 → 阻塞池 `store_task` → `Err` 直透）；只读（`find_session` 主键直查，不读转录 / 轮行 / 快照表）、无写、无订阅、无广播、幂等。

### 4. 生成绑定（`packages/desktop/src/types/generated/`）

- **职责**：命令面与出线 DTO 的 TS / zod 投影（tauri-specta 生成）。
- **文件位置**：`bindings.ts` / `bindings.zod.ts`（只经 `pnpm -C packages/desktop run bindings:export` 再生成）。
- **依赖**：零新增。
- **技术**：生成物——`sessionToolSurface` typed 包装追加在 `commands` 对象尾部；`SessionToolInfo` 类型段 + `SessionToolInfoSchema`；**MUST NOT 手改**。

### 5. 会话状态面 `root` 通道（`packages/desktop/src/hooks/use-agent-session.ts`）

- **职责**：把 `useAgentSession` 的入参 `root` 透出为会话状态面的只读字段，使会话级渲染组件（工具面抽屉）在注入形态与自持形态一律可寻址所属 workspace 库。
- **文件位置**：`packages/desktop/src/hooks/use-agent-session.ts`（`UseAgentSessionState` 接口增只读字段 + `useAgentSession` 返回对象增 `root: params.root`；文件由 `Desktop` 根路径 `./packages/desktop/src/` 兜底认领）。
- **依赖**：零新增（无新 import、无新边；`params.root` 已在 hook 内被 `useAskAnswer` / `useSteer` / 效果复用）。
- **技术**：TypeScript 接口加只读字段 `root: string | null`；`useAgentSession` 返回对象尾部增 `root: params.root`——纯结构透出、零新状态、零副作用。

### 6. 会话元信息行第二入口 + 工具面抽屉（`packages/desktop/src/components/agent/agent-session-view.tsx`）

- **职责**：把「按当前来源与当前版本推导，这个会话的模型会看到哪些工具定义、三字段原文是什么」在界面上可查——只读、懒取、零轮询、零写面、不进对话流、不按轮切换。
- **文件位置**：同文件（`SessionMeta` 加第二入口；新增组件内私有 `ToolSurfaceDrawer` 与两个文案常量；不新增文件、不新增导出）。
- **依赖**：`StandardDrawer`（既有）、`Button`（既有）、`ipc`（`@/lib/ipc`，既有）、`SessionToolInfo` 类型（生成物，既有同句 import 位 +1）、`TextEncoder`（Web 标准）；`root` 取自会话状态面 `state.root`（组件 5 的 `UseAgentSessionState.root`，`state = session ?? internal`——注入形态取来源侧状态面、自持形态取内部 `useAgentSession` 入参回传）。
- **技术**：React 19 `useState` 自持开合 + 四态取数状态机（`idle` / `loading` / `ready` / `error`）；`useEffect` 依赖 `[open, root, sessionId]` 且带 `cancelled` 清理；整份原文 = `JSON.stringify(tools, null, 2)` 进单一 `<pre>`；体量在前端以 `TextEncoder` 就地算。

---

## 变更清单

> **覆盖口径**：按模型归属展开 proposal「涉及模块」6 个模块的 `path` 覆盖范围（本轮回溯收口 +`Desktop`）+ 无归属（版本行 + 接口定义 `Agent.schema.json`）；`禁止修改模块`（7 个）经 `archi_detail` 的覆盖范围翻译为 `### 禁止修改文件`（不进入本清单）。`### 涉及模块` 与模型归属逐条一致（无重分组）。测试文件不在本清单（归测试相位）。
>
> **契约资产（模块文档 / 接口定义 / 模型声明）本变更恰一处写入**（DD11）：`Backend.Core.Agent` 的接口定义 `Agent.schema.json` 追加 `SessionToolInfo`（`$defs` + `properties` `$ref` 导出）并刷新其 `lib.i.rs` 生成物；`Backend.Infra.AgentRuntime` / `Backend.Shell` / `Desktop` 的 `.schema.json` 不在盘 ⇒ **无可用契约**（原因 = 接口定义文件不在盘，既有 `schemaMissing` 债，本变更不补写）；`Desktop.Components.Agent.AgentSessionView` 接口面留白（schema 在盘、无 op / 无类型），本变更零新增导出 ⇒ 两侧一致，`AgentSessionView.md` 不在本相位更新；`Desktop.GeneratedBindings` 为 `api = none` 的生成物目录；模型声明（`.dev-team/architecture/graph/model/**`）零 diff。接口定义文件 `.dev-team/architecture/models/Backend/Core/Agent.schema.json` 经 `archi_resolve` 映射 `element = null`（`.dev-team/**` 无元素覆盖）⇒ 归 `### 无归属`（判据同先例 `2026-12-11-archi-graph-agent-tools` 的 Q-21）。
>
> **逐元素接口面三态（T14 的机械读面，按 `archi_detail` 实测读数 / T14 对齐后，本轮回溯收口后 `Desktop` 行另补）**：
>
> | 元素 | 接口面事实（实测） | 本批写入 | 「公共函数 / API」「类型定义」两表的处置 |
> |---|---|---|---|
> | `Backend.Core.Agent` | schema 在盘且非空：1 op `new_session_id` + 19 个 `$defs` 类型（`properties` 20 键；本批后 20 类型 / 21 键） | **改**（接口定义 + 生成物同批） | 新增类型 `SessionToolInfo` **进契约**（`$defs` 第 20 个类型；`properties` 21 键 = 1 op + 20 类型导出）；无新增 / 修改函数行 |
> | `Backend.Infra.AgentRuntime` | **接口定义不在盘**（`AgentRuntime.schema.json` 缺失；`assets.interface.present = false`）⇒ **无可用契约** | 零文件（既有 `schemaMissing` 债；本批 MUST NOT 补写整面接口定义） | `tool_surface` 一行：**无可用契约**（原因 = 接口定义文件不在盘；导出面登记在 `desktop-agent-execution` 的 `## Module Contract`） |
> | `Backend.Shell` | **接口定义不在盘**（`Shell.schema.json` 缺失；`assets.interface.present = false`）⇒ **无可用契约** | 零文件（同上） | `session_tool_surface` 一行：**无可用契约**（同上；命令出线面登记在两能力 spec 的 `## Module Contract`） |
> | `Desktop` | **接口定义不在盘**（`Desktop.schema.json` 缺失；`assets.interface.present = false`；`Desktop.md` 亦不在盘）⇒ **无可用契约** | 零文件（同上；既有 `schemaMissing` 债，本批 MUST NOT 补写整面接口定义） | `useAgentSession`（公共函数 / API 一行，**无可用契约**）+ `UseAgentSessionState`（类型定义一行，**无可用契约**，原因 = 接口定义文件不在盘）；字段契约登记在 `desktop-agent-chat-infra` delta spec 的 `## Module Contract` |
> | `Desktop.Components.Agent.AgentSessionView` | schema 在盘但 `$defs {}` + `properties {}`（**在盘留白**：`ops: []` / `types: []`） | 零字节（本变更零新增导出：`ToolSurfaceDrawer` / `ToolSurfacePhase` 均私有） | 两表零新增导出条目（类型定义表的 `ToolSurfaceDrawer` / `ToolSurfacePhase` 均标「私有，不导出」）⇒ 留白与两表两侧一致 |
> | `Desktop.GeneratedBindings` | `api = none`、`entry = none`（无契约资产） | 零契约文件（`bindings.*` 是生成物，不是接口定义） | 两表零行（生成物是命令面投影） |

### 模块 Backend.Infra.AgentRuntime

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` | ① 新增 `pub fn tool_surface(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<SessionToolInfo>, String>`（紧跟 `assemble_injections` 之后）：`let injections = assemble_injections(provenance)?;` → `mount::definitions(&injections, prompt)?` → `.into_iter().map(\|mount\| SessionToolInfo { name: mount.definition.name, description: mount.definition.description, parameters: mount.definition.parameters }).collect()`；② `use agent::{…}` 名单按字母序插入 `SessionToolInfo`；③ doc 写明「只读现算投影：单源两调（`assemble_injections` + `mount::definitions`）、不复制名字清单 / 追加分支 / 档位、不读写库与文件、`prompt` 由调用方给（本变更调用方恒传空串）、`Err` 直透、项序 = registry 序」。**`assemble_injections` / `injected` / `archi_matrix` / `model_write_lock` / `ComposedTurn` 逐字零改动** | DD1 / DD2 / AC-1 / AC-2 / AC-3 / AC-5；`assemble_injections` 私有、`mount::definitions` `pub(crate)` 均无需动可见性（同步状态表「待定项 4」收口 / DD2） |
| `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs` | `pub use compose::{compose_turn, ComposedTurn};` → `pub use compose::{compose_turn, tool_surface, ComposedTurn};` | 沿 `compose_turn` 同址再导出（spec Module Contract）；`session_query` 已在另一行，不动 |

<!-- 新增文件：本模块零新增源文件（投影落既有 compose.rs，不拆新文件——DD2）。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `tool_surface` | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`（`lib.rs` 再导出） | 新增 | `pub fn tool_surface(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<SessionToolInfo>, String>`（两类型均 `use agent::` 引入） | 会话工具面三字段原文的只读现算投影：实现体**只调** `assemble_injections` 与 `mount::definitions`（含结果映射）；每项 `name` / `description` / `parameters`；项序 = registry 序；装配 `Err` 原样直透；不读写库与文件 |

<!-- 类型定义：本模块零新增类型（返回元素复用 core 的 SessionToolInfo，DD1）。 -->
<!-- 配置：零配置键改动。 -->
<!-- 契约资产：**无可用契约**——`AgentRuntime.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` 债，非本变更引入；模型 `api` 缺省 `declared`、未显式 `none`）；本变更不补写整面接口定义，`tool_surface` 的导出面登记在 `desktop-agent-execution` 的 `## Module Contract`；不改模型、不写本元素契约资产。 -->

### 模块 Backend.Core.Agent

- **入口**：`packages/desktop/src-tauri/crates/core/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/agent/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/agent/src/session.rs` | 在 `SessionPreambleInfo` 之后、`SessionSummary` 之前追加 `SessionToolInfo`（见「类型定义」表）；**`SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` 逐字零改动** | DD5 / AC-8；工具面不落任何既有 DTO 字段（AC-7「清单与单查零增字段」） |
| `packages/desktop/src-tauri/crates/core/agent/src/lib.rs` | `pub use session::{…}` 名单按字母序插入 `SessionToolInfo`（`SessionSummary` 与 `TurnSummary` 之间） | 显式 re-export 名单，漏登记则壳 / specta 都取不到该类型 |
| `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs` | **生成物**：经 `archi_contract(action = "generate")` 重生成（本批已落盘）——在 `SessionPreambleInfo` 与 `SessionSummary` 之间新增 `pub struct SessionToolInfo`（`Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type` + `#[serde(rename_all = "camelCase")]`，`name: String` / `description: String` / `parameters: serde_json::Value`）；其余 19 类型与 `NewSessionId` 签名见证零 diff | DD11 / 「上轮修订（T14）」；**MUST NOT 手改**；幂等（第二次 `written: []`） |

<!-- 新增文件：本模块零新增源文件（DTO 追加进既有 session.rs；生成物覆写既有 lib.i.rs）。 -->

#### 公共函数 / API

<!-- 本模块零新增 / 修改函数（新增的只有类型 SessionToolInfo）。 -->

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `SessionToolInfo` | `packages/desktop/src-tauri/crates/core/agent/src/session.rs` | 新增 | `pub struct SessionToolInfo { pub name: String, pub description: String, pub parameters: serde_json::Value }`；`#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]` + `#[serde(rename_all = "camelCase")]`（线名 `name` / `description` / `parameters`——三键单字无需大小写变换；无 `Eq`——`serde_json::Value` 非 `Eq`）；三字段各带 `///` doc：`name` = 工具名、`description` = 工具描述原文、`parameters` = 参数 JSON Schema 原文（不透明 JSON，不裁剪不改写、不按协议改名）；结构体 doc 写明「会话工具面单查面的出线项，也是 `tool_surface` 投影的元素形状（同一事实单一形状）；不落库」。**接口定义同名同形**：`Agent.schema.json` `$defs.SessionToolInfo`（`type: object`、三字段同名、`required: ["name","description","parameters"]`、`parameters` 无 `type` 约束）并在 `properties` 以 `$ref` 导出 |

#### 契约资产

| 资产 | 路径 | 新增/修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Agent.schema.json` | **修改（本批已落盘）** | `$defs` 在 `SessionPreambleInfo` 后追加 `SessionToolInfo`（`type: object`；`properties` 三字段 `name` / `description` / `parameters`，前两者 `type: string`，`parameters` 只有 `description`（不透明 JSON）；`required: ["name", "description", "parameters"]`）；`properties` 在 `SessionPreambleInfo` 与 `SessionSummary` 之间追加 `"SessionToolInfo": { "$ref": "#/$defs/SessionToolInfo" }`（导出名与定义名同名，过写闸九道校验）。1 op `new_session_id` 与既有 19 类型逐字零改动；`properties` 20 → 21 键 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Agent.md` | 零写入 | 本相位不更新（既有文档不在本变更因果面） |
| 模型声明 | `.dev-team/architecture/graph/model/*.toml` | 零写入 | 零元素 / 零边 / 零 `path` / `entry` 改动（DD11） |

<!-- 配置：零配置键改动。 -->

> **接口面既有事实与本批处置（T14 的机械读面）**：`Backend.Core.Agent` 的接口定义 `Agent.schema.json` **在盘且非空**（前稿「接口面留白 / 无可用契约」声明与事实不符，已按「上轮修订（T14）」作废并更正）——本批之前 1 op + 19 类型（`properties` 20 键），本批之后 1 op + 20 类型（`properties` 21 键，新增 `SessionToolInfo` 一条 `$ref` 导出）；`design.md` 的类型定义表与接口定义**同名同形**，生成物 `lib.i.rs` 同批刷新。契约先行 ⇒ `archi_check` 的 `apiMissing`（点名 `SessionToolInfo`，尚未落地）是实现相位阶段一的待办，不是本相位缺陷。

### 模块 Backend.Shell

- **入口**：`packages/desktop/src-tauri/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/src/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/exec/mod.rs` | ① `use ::agent::{…}` 名单插入 `SessionToolInfo`（`SessionSummary` 与 `SteerMessage` 之间）；② 新增命令三件套（紧跟 `session_detail` 的 `_inner` 之后）：`#[tauri::command] #[specta::specta] pub async fn session_tool_surface(app: AppHandle, root: String, session_id: String) -> Result<Vec<SessionToolInfo>, String>` → 转调 `session_tool_surface_with`；`pub(crate) async fn session_tool_surface_with<R: tauri::Runtime>(…)` 经 `store_task::run_store_task("会话工具面读取任务失败", app, move \|stores\| session_tool_surface_inner(stores, &root, &session_id))`；`fn session_tool_surface_inner(stores: &WorkspaceStores, root: &str, session_id: &str) -> Result<Vec<SessionToolInfo>, String>`：blank root → `Ok(Vec::new())` → `stores.for_root(root)` → `store.find_session(session_id)`（`Err` 直透）→ `None` ⇒ `Err(format!("会话不存在: id={session_id}"))` → `Some(record)` ⇒ `SessionProvenance { source: record.source, source_ref: record.source_ref }` → `agent_runtime::tool_surface(&provenance, "")`（prompt 恒空串）；③ 三件的 doc 写明只读 / 无副作用 / 幂等 / 跨 root 隔离 / 查无会话显式 Err | DD3 / DD4 / AC-6 / AC-7；`Err` 含 `tool_surface` 装配错与 `for_root` 开库错，一路 `?` 直透 |
| `packages/desktop/src-tauri/src/commands/mod.rs` | `all_commands!` 列表**末尾追加** `$crate::commands::exec::session_tool_surface,`（`$crate::commands::changes::get_change_test_report,` 之后一行） | DD6 / AC-8；既有条目零位移；`main.rs` 的 `generate_handler` 与 `bindings/mod.rs` 的 `collect_commands` 同源自动覆盖（两文件零改动） |

<!-- 新增文件：本模块零新增源文件（命令追加进既有 exec/mod.rs）。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `session_tool_surface` | `packages/desktop/src-tauri/src/commands/exec/mod.rs`（登记于 `commands/mod.rs` 的 `all_commands!`） | 新增 | `pub async fn session_tool_surface(app: AppHandle, root: String, session_id: String) -> Result<Vec<SessionToolInfo>, String>`（`SessionToolInfo` 为 `::agent::SessionToolInfo`） | 会话工具面单查面（Tauri IPC 命令）：blank root → 空列表（不进库解析）；按 `session_id` 查会话行取 provenance；`tool_surface(provenance, "")`；缺会话 → 显式 `Err`；`Err` 直透；落阻塞池（`store_task`）；只读、单次、无订阅 |

<!-- 类型定义：本模块零新增类型。 -->
<!-- 配置：零配置键改动。 -->
<!-- 契约资产：**无可用契约**——`Shell.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` 债，非本变更引入；模型 `api` 缺省 `declared`、未显式 `none`）；命令出线面登记在两能力 spec 的 `## Module Contract`；本变更不补写整面接口定义。 -->

### 模块 Desktop

- **入口**：未声明（模型 `entry` 缺省，MUST NOT 编造）
- **覆盖**：`./packages/desktop/src/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/hooks/use-agent-session.ts` | ① `UseAgentSessionState` 接口（`UseAgentSessionParams` 之后）增只读字段 `root: string \| null`，doc 写明「会话基建的 workspace root（`useAgentSession` 入参原样回传；供会话级渲染组件寻址所属 workspace 库——注入形态与自持形态一律可得）」；② `useAgentSession` 返回对象增 `root: params.root`（原样回传、零派生）；**`UseAgentSessionParams` 与其余字段 / 行为（`messages` / `events` / `session` / `chain` / `loading` / `running` / `error` / `sendMessage` / `stop` / `reset` / `answer` / `steer` / `steering`）逐字零改动**；③ 三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`）与 `use-explore-session`、`agent-debug-view` 调用点零改动（`useAgentSession` 入参 `root` 既有） | DD12 / AC-9；`use-agent-session.ts` 由 `Desktop` 根路径 `./packages/desktop/src/` 兜底认领（`archi_resolve`：`element = Desktop`、`via = path`、`matched = packages/desktop/src`），无更具体元素；零新 import、零新边；`UseAgentSessionState` 替身构造点补字段随动归测试相位 |

<!-- 新增文件：本模块零新增文件（`Desktop` 是既有根包，只改一个既有文件）。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `useAgentSession` | `packages/desktop/src/hooks/use-agent-session.ts` | 修改 | `export function useAgentSession(params: UseAgentSessionParams): UseAgentSessionState`（签名零变化） | 返回对象增只读字段 `root: string \| null`（= `params.root` 原样回传）；其余字段与行为零变更；`UseAgentSessionParams` 零变更 |

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `UseAgentSessionState` | `packages/desktop/src/hooks/use-agent-session.ts` | 修改 | 接口增只读字段 `root: string \| null`：会话基建的 workspace root（`useAgentSession` 入参原样回传）；其余既有字段逐字零改动。导出名不变（`UseAgentSessionState` 已在同文件导出，非新导出） |

<!-- 配置：零配置键改动。 -->
<!-- 契约资产：**接口面留白 / 无可用契约**——`Desktop.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` 债，非本变更引入；模型 `api` 缺省 `declared`、未显式 `none`）；`Desktop.md` 亦不在盘（本相位不补写）；`UseAgentSessionState.root` 与 `useAgentSession` 的契约面登记在 `desktop-agent-chat-infra` delta spec 的 `## Module Contract`；本变更不补写整面接口定义、不改模型。 -->

### 模块 Desktop.Components.Agent.AgentSessionView

- **入口**：未声明（模型 `entry` 缺省，MUST NOT 编造）
- **覆盖**：`./packages/desktop/src/components/agent/agent-session-view.tsx`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/components/agent/agent-session-view.tsx` | ① 顶部补 `useEffect`（`react`）、`import { ipc } from '@/lib/ipc'`、类型 import 补 `SessionToolInfo`（既有 `@/types/generated/bindings` 同句）；② 新增组件内常量 `TOOL_SURFACE_GUIDE`（文案见 DD7）与 `TOOL_SURFACE_ROOT_MISSING = '未提供 workspace root，无法读取工具面'`（常量注释：root 缺席——未选定 workspace / 未就绪——时的可读提示，零 invoke；**禁止出现 `input_schema` 字样**）；③ 新增**私有** `ToolSurfaceDrawer`（props `{ root: string \| null; summary: SessionSummary }`）：自持 `open` `useState` + 四态 `phase` + 取数 `useEffect`（依赖 `[open, root, sessionId]`；`root === null` ⇒ 错误态且零 invoke；`open === false` 早退；`cancelled` 清理）；入口按钮 `Button variant="link" size="xs"`、`data-testid="session-meta-tool-surface"`、`aria-label="工具面"`、文案「工具面」；`StandardDrawer`（`title="工具面"`、`data-testid="session-tool-surface-drawer"`、`containerClassName="w-[720px] max-w-[85vw]"`、受控 `open` / `onOpenChange`、无 `trigger`）；`content`：静态指引块（`session-tool-surface-guide`）→ 元信息行（`session-tool-surface-meta`：`来源 {sourceLabel}` + ready 时 ` · {N} 项 · 约 {M} KB`）→ `loading`（`session-tool-surface-loading`）/ `error`（`session-tool-surface-error`，原文 `String(cause)`）/ `ready`（外层 `max-h-[60vh] overflow-auto` 包 `<pre data-testid="session-tool-surface-content">` = `JSON.stringify(phase.tools, null, 2)`）；④ `SessionMeta` 签名增第三参 `root: string \| null`，在既有 `{summary.preamble !== null && <PreambleDrawer …/>}` 之后**无条件**挂 `<ToolSurfaceDrawer root={root} summary={summary} />`；⑤ `AgentSessionView` 给 `SessionMeta` 传 `root={state.root}`（会话状态面 `UseAgentSessionState.root`；`state = session ?? internal`——注入形态取来源侧状态面、自持形态取内部 `useAgentSession` 入参回传；**DD12：替代前稿的 `root ?? null`**）；⑥ 组件若超 80 行（`max-lines-per-function` 对 `.tsx` 的阈值），拆私有子件（如 `ToolSurfaceHeader` / `ToolSurfacePre`），**仍不导出** | DD7 / DD8 / DD9 / DD10 / DD12 / AC-9 / AC-10；入口在场条件 = `SessionMeta` 已渲染（`state.session !== null`），**MUST NOT** 照抄 `preamble !== null`；`export function AgentSessionView` / `AgentSessionActions` / `AgentSessionViewProps` **逐字零变更**；`index.tsx` 桶导出零改动；零写面、不进对话流、不按轮切换、零轮询 / 零订阅 |

<!-- 新增文件：本模块零新增文件（组件内私有件落同文件，覆盖范围是单文件）。 -->

#### 公共函数 / API

<!-- 本模块零新增 / 修改导出（不新增导出——抽屉与常量为组件内部私有件，桶导出与 AgentSessionViewProps / AgentSessionActions 零变更）。 -->

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `ToolSurfaceDrawer` | `packages/desktop/src/components/agent/agent-session-view.tsx` | 新增（**私有**，不导出） | `function ToolSurfaceDrawer({ root, summary }: { root: string \| null; summary: SessionSummary }): React.JSX.Element`；仅供 `SessionMeta` 内部使用 |
| `ToolSurfacePhase` | 同上 | 新增（**私有**，不导出） | `type ToolSurfacePhase = { kind: 'idle' } \| { kind: 'loading' } \| { kind: 'ready'; tools: SessionToolInfo[] } \| { kind: 'error'; message: string }`；抽屉取数四态（DD8） |

<!-- 配置：零配置键改动。 -->

> **接口面留白**（schema 在盘、无 op / 无类型：`AgentSessionView.schema.json` = `$defs {}` + `properties {}`，`archi_detail` 读数 `ops: []` / `types: []`）：本变更不新增导出（抽屉与常量为组件内部私有件，类型定义表两行均标「私有，不导出」）；既有 `AgentSessionView.md` 不在本相位更新。两侧一致：留白与「零新增导出」互为证明。

### 模块 Desktop.GeneratedBindings

- **入口**：`none`（模型显式无入口）
- **覆盖**：`./packages/desktop/src/types/generated/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | 经 `pnpm -C packages/desktop run bindings:export` 再生成：`commands` 对象**尾部**新增 `sessionToolSurface: (root: string, sessionId: string) => __TAURI_INVOKE<SessionToolInfo[]>("session_tool_surface", { root, sessionId })`；新增 `SessionToolInfo` 类型段（`name: string` / `description: string` / `parameters: unknown`，带 `///` doc 注释） | DD5 / DD6 / AC-8；**MUST NOT 手改**；diff 只应来自生成（`SessionSummary` / `SessionRow` 段零 diff） |
| `packages/desktop/src/types/generated/bindings.zod.ts` | 同轮再生成：`SessionToolInfoSchema`（`z.strictObject`，`parameters: z.unknown()`）与 `resultSchemas` 尾部的 `get "sessionToolSurface"() { return z.array(z.lazy(() => SessionToolInfoSchema)); }` | 同前；`bindings.zod.check.ts` 零改动 |

<!-- 新增文件：生成物由 bindings:export 覆写两份既有文件，不新增文件。 -->
<!-- 公共函数 / API、类型定义、配置、契约资产：生成物是命令面投影（元素 api = none），不是本批接口面；不手写任何条目。 -->

### 无归属

| 文件 | 原因 | 修改内容 |
|---|---|---|
| `packages/desktop/package.json` | 不在任何模块的 `path` 覆盖范围内（`archi_resolve` 映射 `element = null`，非源码文件；proposal「未归属锚点」已登记） | `version` `0.7.82` → `0.7.83`（AC-12；`src-tauri/tauri.conf.json` 经 `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行不动） |
| `.dev-team/architecture/models/Backend/Core/Agent.schema.json` | 不在任何模块的 `path` 覆盖范围内（`archi_resolve` 映射 `element = null`——元素 `path` 只覆盖源码目录，`.dev-team/**` 全模型零覆盖；同先例 `2026-12-11-archi-graph-agent-tools` 的 Q-21）。**契约资产（接口定义）** | `$defs` 在 `SessionPreambleInfo` 后追加 `SessionToolInfo`（三字段 `name` / `description` / `parameters` + `required` 三字段全必填），`properties` 在 `SessionPreambleInfo` 与 `SessionSummary` 之间追加 `"SessionToolInfo": { "$ref": "#/$defs/SessionToolInfo" }`；1 op `new_session_id` 与既有 19 类型逐字零改动（T14 对齐，见「上轮修订（T14）」与 DD11） |

### 禁止修改文件

以下为 proposal「禁止修改模块」（7 个）经 `archi_detail` 覆盖范围翻译的文件面（**MUST NOT 进入变更清单**）：

| 模块 FQN | 覆盖范围（模型声明） | 翻译出的文件 |
|---|---|---|
| `Desktop.Components.Agent.SessionPanel` | `./packages/desktop/src/components/agent/session-panel.tsx` | `packages/desktop/src/components/agent/session-panel.tsx`（含 `SessionPanel` / `SessionPanelState` / `SessionPanelProps`） |
| `Desktop.Views.Architecture` | `./packages/desktop/src/views/architecture/` | `packages/desktop/src/views/architecture/**`（含注入形态宿主 `agent/archi-chat-panel.tsx`、来源 hook `agent/hooks/use-archi-chat.ts`、`architecture-view.tsx` 等全目录） |
| `Desktop.Views.Changes.Agent` | `./packages/desktop/src/views/changes/agent/` | `packages/desktop/src/views/changes/agent/**`（含 `change-chat-panel.tsx`、`hooks/use-change-chat.ts` 等全目录） |
| `Desktop.Views.Config` | `./packages/desktop/src/views/config/` | `packages/desktop/src/views/config/**`（含 `components/config-chat-panel.tsx`、`hooks/use-config-chat.ts` 等全目录） |
| `Desktop.Views.Explores` | `./packages/desktop/src/views/explores/` | `packages/desktop/src/views/explores/**`（含注入形态宿主 `explore-detail-pane.tsx`、来源 hook `hooks/use-explore-session.ts` 等全目录） |
| `Desktop.Views.AgentDebug` | `./packages/desktop/src/views/agent/` | `packages/desktop/src/views/agent/**`（含注入形态宿主 `agent-debug-view.tsx`、自持形态宿主 `components/agent-run-history.tsx` 等全目录） |
| `Backend.Core.Workflow` | `./packages/desktop/src-tauri/crates/core/workflow/` | `packages/desktop/src-tauri/crates/core/workflow/**`（含 `lib.rs`、`prompts/*.md`、`model/**`、`write/**`、`queries/**`） |

> 本轮回溯收口走 `UseAgentSessionState.root`（DD12）：以上 7 个模块 / 文件**全部零改动**——5 处注入形态宿主（`session-panel.tsx` 三面板共用、`explore-detail-pane.tsx`、`agent-debug-view.tsx`）与三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`）经会话状态面结构透出即得 `root`，无需另传 `root` prop。若实现期发现必须改动其中任一文件，写入「待决问题」并回 proposal 裁决，本设计**不静默纳入**。

---

## 数据模型

**零持久化变化**：无新表、无新模型、无迁移、无新字段。

- `SessionToolInfo` 是**出线 / 投影 DTO**，不落库（无 `native_model`、不进 `Store`、不在 `db_tables` 面）。
- 数据来源（只读）：既有会话行 `SessionRecord.source` / `SessionRecord.source_ref`（workspace 库 `session` 记录）→ 组装 `SessionProvenance` → `tool_surface(provenance, "")`。
- 输出形状（线面）：
  ```
  SessionToolInfo { name: string, description: string, parameters: unknown /* JSON Schema 原文，不透明 */ }
  ```
- `SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` **字段面零变更**（AC-7「清单与单查零增字段」）；`preamble` 快照与工具面互不相干（工具面无快照、无冻结）。
- 量级（非持久、不缓存）：整份工具面 15–20KB（19 项中文长描述 + JSON Schema），只随 `session_tool_surface` 单次返回；不进会话清单 / 单查 / 转录回放载荷。

---

## 路由 / API 设计

零新增页面路由、零新增事件通道、零新增写命令。唯一新增面是一条 Tauri IPC 只读命令：

| 通道 | 名称 | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|---|
| Tauri IPC | `session_tool_surface` | 会话工具面三字段原文的**只读单查面**（现算、单次、无订阅、无轮询）：blank root → 空列表（不进库解析）；按 `session_id` 查会话行取 provenance；`tool_surface(provenance, "")`；跨 root 隔离；重复调用逐字节相同 | `root: string`、`sessionId: string`（线面 camelCase，生成绑定 `sessionToolSurface(root, sessionId)`） | `Result<Vec<SessionToolInfo>, String>`：`[{ name, description, parameters }]`；blank root → `[]`；查无会话 → `Err("会话不存在: id={sessionId}")`；装配 / 开库错 → `Err` 直透 | 本地 IPC，无鉴权 |

- **既有命令零改动**：`session_detail` / `agent_sessions` / `list_*_chat_sessions` / `agent_session_transcript` 的签名、载荷、错误面逐字不变（`SessionSummary` 不新增字段）。
- **前端调用面**：`ipc.sessionToolSurface(root, sessionId)`（`@/lib/ipc` Proxy 自动覆盖，`lib/ipc.ts` 零改动；`bindings.zod.ts` 新表项使参数面 strict / 结果面 soft-report 自动生效）。

---

## 依赖

| 类别 | 依赖 | 用途 |
|---|---|---|
| 运行时 · 内部（后端） | 无新增 crate 边 | `agent-runtime` 已依赖 `agent`（`SessionToolInfo` / `SessionProvenance`）与自身 `sdk::mount`；`Backend.Shell` 已依赖 `agent` / `agent-runtime` / `store`；`compose → sdk::mount` 同 crate 调用 |
| 运行时 · 外部（后端） | 无新增 | `serde` / `serde_json` / `specta` / `rig`（仅经 `ToolMount.definition` 读字段，不写进公共签名）全既有；`Cargo.toml` 零改动 |
| 运行时 · 前端 | 无新增 | `ipc`（`@/lib/ipc`，既有）、`StandardDrawer`（既有）、`Button`（既有）、`TextEncoder`（Web 标准）——零新 npm 依赖 |
| 构建 / 测试 | 无新增 | 沿用 `pnpm -C packages/desktop run check`（`server:check` → `bindings:export` → `client:check`，按 `package.json` 实况；见事实校准 3）与 `pnpm -C packages/desktop run bindings:export`、`vp test`、`cargo test --workspace` 既有链 |

---

## 待决问题

1. ~~**注入形态的 `root` 传递（须裁决；本设计默认不越界）**：`ToolSurfaceDrawer` 需要 `root` 才能 invoke `session_tool_surface(root, sessionId)`。`AgentSessionViewProps.root` 字段已在位（零变更），自持形态两处宿主（agent 历史重放 / change 流程步骤转录面板）已传；**注入形态 5 处宿主**（`SessionPanel` 三面板共用宿主 `session-panel.tsx`、`explore-detail-pane.tsx`、`agent-debug-view.tsx`）均未传且 `useAgentSession` 状态面无 `root`。三条放宽路径各撞一条约束：① 让 `SessionPanel` 透传 `root` ⇒ 撞**禁止修改模块**；② 让 `useAgentSession` / `UseAgentSessionState` 携 `root` ⇒ 撞「不改三处来源 hook 的状态面」（类型面扩一字段）；③ 5 处宿主补传 `root` ⇒ 撞 AC-11「产品面 diff 限于 5 模块」。**本设计默认（不改任何约束）**：`root === null` 时入口照常渲染（AC-9 入口在场），抽屉打开呈现可读提示 `未提供 workspace root，无法读取工具面`、零 invoke、不崩溃；自持形态两处宿主功能完整。**建议裁决**：若要求注入形态同样可用，推荐路径 ②（改动最小：仅 `hooks/use-agent-session.ts` 一处 + 状态返回多一字段，`SessionPanel` / 三处来源 hook 代码零改），次选 ①（最干净但需改禁止修改模块）。裁决前不得把任一路径静默纳入本变更。~~ **已收口（回溯收口修订 · root 通道，DD12）**：proposal 裁决走路径 ②——`UseAgentSessionState` 增只读字段 `root: string | null`（`hooks/use-agent-session.ts` 一处；`useAgentSession` 入参原样回传；`UseAgentSessionParams` 零变更），`AgentSessionView` 以 `state.root` 喂 `SessionMeta` → `ToolSurfaceDrawer`；注入形态 5 处宿主与 `SessionPanel`、三处来源 hook 零改动即得。`root === null` 只余「未选定 workspace / 未就绪」一种语义（可读提示、零 invoke、不崩溃）。不再待决。
2. ~~**`Backend.Core.Agent` 的接口定义落盘时机**：`SessionToolInfo` 的键面已在本篇「类型定义」定稿，但 `Agent.schema.json` 按 proposal 裁决留白（真值来自代码、键面待 api 相位落盘）。若评审要求接口定义同批落盘（违背 proposal 裁决），需回 proposal 层确认后再写——本篇不写。~~ **已收口（本轮修订 · T14 对齐）**：`Agent.schema.json` 在盘非空（1 op + 19 类型），不是留白——`SessionToolInfo` 已同批写进该接口定义（`$defs` + `properties` `$ref` 导出）并刷新 `crates/core/agent/src/lib.i.rs`；不再待决。`Backend.Infra.AgentRuntime` / `Backend.Shell` 的「无可用契约」是事实陈述（接口定义文件不在盘），不属待决。

---

## 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 单源投影 | DD1 / DD2 + `### 模块 Backend.Infra.AgentRuntime` 的两行（`compose.rs` / 公共函数 `tool_surface`）：实现体仅 `assemble_injections` + `mount::definitions` + 字段映射；grep 型断言锚（只出现两函数名 / 无名字清单 / 无档位 / 无落库）由测试相位落 |
| AC-2 等价锚 | 同 DD1 / DD2（投影消费 `mount::definitions` 的 `ToolMount.definition` 三字段，与 `loop::run` 的 `mounts.iter().map(\|m\| m.definition.clone())` 同源——事实校准 7）；等价断言扩 `loop_test` 由测试相位落 |
| AC-3 各臂同源 | `tool_surface` 只调 `assemble_injections`（四臂 + 兜底 + 矩阵 + `ask` / `finish` 两位的单点）⇒ 各臂项数 / 项序 / 动态两位结构性同源；registry 序由 `mount::definitions` 的 `registry().iter().filter(...)` 承接 |
| AC-4 prompt 空串边界 | DD3（命令恒传 `""`）+ `tool_surface` 的 `prompt` 直传 `mount::definitions`（不推断、不裁剪）；`FinishSpec::Decision` 不吃 prompt / evaluator 的 `items[].id.enum` 缺席是 `orchestration::finish` 既有行为 |
| AC-5 保真度边界 | 投影体不调 `policy::allows`、不追加 `web_search`、不产 tier / 可执行性字段（DD2）；`write` / `bash` 照常在场 |
| AC-6 命令面 | DD3 / DD4 + `### 模块 Backend.Shell` 的命令行 + 「路由 / API 设计」表（blank root → `[]`、查无会话 `Err`、跨 root 隔离 = `for_root(root)`、`store_task` 落阻塞池） |
| AC-7 只读零副作用 | DD3（只读 `Store::find_session` 行级直查，不写库、不读转录 / 轮行 / 快照表）+ DD4（无订阅 / 广播）+ Core 行进（`SessionSummary` 零新增字段，清单 / 单查载荷零增长） |
| AC-8 出线与生成物 | DD5 / DD6 + `### 模块 Backend.Core.Agent` 类型定义与契约资产表（`Agent.schema.json` `$defs.SessionToolInfo` + `properties` `$ref` 导出，与类型定义同名同形；`lib.i.rs` 经 `archi_contract(generate)` 刷新）+ `### 模块 Desktop.GeneratedBindings` 两行 + `bindings:export` 任务（命令名清单 / 出线 DTO 清单 / 尾部追加序守卫随动由测试相位落） |
| AC-9 前端入口与懒取 | DD8 / DD9 / DD12 + `### 模块 Desktop` 行 + `### 模块 Desktop.Components.Agent.AgentSessionView` 行：入口在场 = `SessionMeta` 已渲染（`state.session !== null`）⇒ 无会话不渲染 / 不占位、`preamble === null` 照常渲染；未打开零 invoke、打开恰一次；`Err` 原文可读（`String(cause)`）；`root` 取自会话状态面 `UseAgentSessionState.root`（`AgentSessionView` 传 `state.root`）——注入形态 5 处宿主与自持形态一律可得、5 处注入宿主与 `SessionPanel` 零改动；`root === null`（未选定 workspace / 未就绪）⇒ 可读提示 + 零 invoke + 不崩溃 |
| AC-10 前端抽屉形态 | DD7 / DD9 + 前端修改文件行：标题「工具面」；头行「按当前来源与当前版本推导」+ evaluator enum 说明 + `N 项 · 约 M KB`（`TextEncoder` 现算）+ 来源；整段 `<pre>`（等宽 / `whitespace-pre-wrap` / `select-text` / 限高滚动）逐项三字段原文（JSON 缩进）；**无 `input_schema` 字样**（事实校准 2）；零写面 / 不进对话流 / 不按轮切换 / 不新增导出 |
| AC-11 范围与回归 | 变更清单 6 个模块（含本轮回溯收口 +`Desktop` 的 `hooks/use-agent-session.ts` 一处）+ 无归属（版本行 + 接口定义 `Agent.schema.json`）+ 禁止修改文件段（7 个禁止修改模块）+ 「不要修改（实现期红线）」表；5 处注入形态宿主与 `SessionPanel`、三处来源 hook 源码零 diff；注入面 / 转录 / `RunStarted.tools` / 模型拓扑零改动；契约资产恰一处写入（`Agent.schema.json`）+ 其既有生成物 `lib.i.rs` 刷新；`check` 链按实况（事实校准 3），全绿由测试相位执行 |
| AC-12 版本交付 | DD11 + `### 无归属` 表 `packages/desktop/package.json` 行（`0.7.82` → `0.7.83`；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 不动） |

---

## 不要修改（实现期红线）

| 对象 | 理由 |
|---|---|
| `crates/infra/agent/src/compose.rs` 的 `assemble_injections` / `injected` / `archi_matrix` / `model_write_lock` / `ComposedTurn` | 注入面装配、矩阵、写权锁、系统提示词快照三分支逐字不变（AC-11「注入面零改动」；`tool_surface` 只调不改） |
| `crates/infra/agent/src/sdk/{mount.rs,loop.rs}` | 挂载清单 / `definitions` / 请求组装 / `RunStarted.tools` 逐字不变（AC-2 / AC-3 的同源基础） |
| `crates/infra/agent/src/sdk/policy.rs` 与 `sdk/web_search.rs` | 权限判定与 provider `web_search` 零改动（AC-5） |
| `crates/core/agent/src/{port.rs,event.rs,kernel.rs,runner.rs}` | `SessionQuery` / `SessionSink` 端口、事件词汇、内核、`SessionInjections` 零改动；`SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` 字段面零变更 |
| `crates/infra/store/**` | 零改动（无新模型、无新查询方法、无快照表改动；`Store::find_session` 既有） |
| `src-tauri/src/commands/exec/agent.rs`、`src-tauri/src/main.rs`、`src-tauri/src/bindings/{mod.rs,zod.rs}` | 命令清单由 `all_commands!` 单一登记面自动覆盖；`main.rs` 的 `generate_handler` 与 `bindings` 的 `collect_commands` 零手改 |
| `packages/desktop/src/components/agent/session-panel.tsx` | **禁止修改模块**（见「禁止修改文件」） |
| `crates/core/workflow/**` | **禁止修改模块**（相位提示词 / 工具面注入矩阵 / 角色 md 零改动） |
| `packages/desktop/src/hooks/use-agent-session.ts` | 只许两处（DD12）：`UseAgentSessionState` 增只读字段 `root: string \| null` 与 `useAgentSession` 返回对象增 `root: params.root`；`UseAgentSessionParams`、其余字段与行为逐字零改动 |
| `packages/desktop/src/lib/ipc.ts`、`packages/desktop/src/components/agent/index.tsx`（桶） | `ipc` Proxy / 桶导出零改动 |
| `packages/desktop/src/{views,components}/**`（6 模块之外的一切前端文件） | AC-11「产品面 diff 限于 6 模块」；5 处注入形态宿主（`session-panel.tsx` 三面板共用、`explore-detail-pane.tsx`、`agent-debug-view.tsx`）与三处来源 hook / `use-explore-session` 零改动（`root` 经 `UseAgentSessionState.root` 结构透出） |
| `packages/desktop/src/types/generated/**` 的手改 | 生成物只经 `bindings:export` 再生成（DD6） |
| `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs` 的手改 | 生成物只经 `archi_contract(action = "generate")` 刷新（DD11 / 「上轮修订（T14）」） |
| `.dev-team/architecture/graph/**`（模型声明）与 `.dev-team/architecture/models/**` 除 `Backend/Core/Agent.schema.json` 之外的契约资产 | 零元素 / 零边 / 零 `path` / 零 `entry` 改动；接口定义仅 `Backend/Core/Agent.schema.json` 一处追加 `SessionToolInfo`（上轮修订（T14）/ DD11）；`Agent.md` / `AgentSessionView.md` / `Desktop.md` 不更新；`archi_check` 的 `artifacts` 三类差异为空 |
| `openspec/specs/**` | 除本 change 目录下两份 delta 外零 diff（归档合并由归档流程负责） |
| `AGENT.md`、`.github/workflows/**` | 不属本变更因果面 |

---

## 下游随动（非本相位改动，只登记不写策略）

| 文件 | 随动原因 |
|---|---|
| `crates/infra/agent/src/compose_test.rs` | `tool_surface` 单源断言（grep 型，先例：`零toolset概念且矩阵来源为名字清单` 用 `include_str!("compose.rs")`）、各臂项数 / 项序、装配 `Err` 直透、prompt 空串差异 |
| `crates/infra/agent/src/sdk/loop_test.rs` | 等价锚（投影 == `request.tools` 逐字节，先例：`:3826` / `:5400` 同型断言） |
| `crates/core/agent/src/session_test.rs` | `SessionToolInfo` 派生与序列化（三字段 camelCase、`parameters` 不透明 JSON） |
| `src-tauri/src/commands/exec/mod_test.rs` | 命令面：blank root → 空 / 查无会话 → `Err` 透传 / 跨 root 隔离 / `assert_offloaded`（首 poll `Pending`）/ 重复调用逐字节相同 |
| `src-tauri/src/bindings/mod_test.rs` | 命令名清单（`COMMAND_NAMES` / `COMMAND_WRAPPERS`）+1、出线 DTO 清单（`DTO_TYPES`）+1、尾部追加序守卫（末条 `getChangeTestReport` → `sessionToolSurface`）、`sessionToolSurface` 包装逐字 |
| `packages/desktop/src/components/agent/agent-session-view.test.tsx` | 入口在场 / 无会话不渲染 / 未打开零 invoke / 打开恰一次 / `Err` 可读 / 抽屉三段形态 / 无 `input_schema` / 不新增导出；`root` 取自会话状态面 `state.root`（注入形态「传 `session`、未传 `root` prop」亦恰一次 invoke；`root` 为 `null` 时零 invoke 可读提示） |
| `packages/desktop/src/hooks/use-agent-session.test.ts` 与各 `UseAgentSessionState` 替身构造点（`agent-session-view.test.tsx` / `components/agent/index.test.tsx` / `session-panel.test.tsx` 等） | `UseAgentSessionState` 增 `root` 字段后替身补字段；`useAgentSession` 返回 `root === params.root` 断言；既有行为断言零回归 |
| `openspec/changes/session-tools-fidelity/test-design.md` | 测试相位随本轮回溯收口重出；口径 = proposal「验收标准」表 + 本设计「验收标准落点」 |
