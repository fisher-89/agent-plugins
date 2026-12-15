# 任务: session-tools-fidelity

> 覆盖 design「变更清单」全部条目：6 个模块（`Backend.Core.Agent` / `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Desktop` / `Desktop.Components.Agent.AgentSessionView` / `Desktop.GeneratedBindings`）+ 无归属（版本行 `packages/desktop/package.json` + 接口定义 `.dev-team/architecture/models/Backend/Core/Agent.schema.json`）。
>
> **本轮回溯收口（root 通道）**：proposal 已裁决 `UseAgentSessionState` 增只读字段 `root`（`hooks/use-agent-session.ts` 一处；`useAgentSession` 入参原样回传），`AgentSessionView` 以 `state.root` 取 `root`——注入形态 5 处宿主与 `SessionPanel`、三处来源 hook 零改动即得。阶段一–四的实现在上一轮已完成（[x]）；**本轮待办集中在「阶段五 A」（新增 `Desktop` · `hooks/use-agent-session.ts`）与「阶段五 B」的 root 来源改写（[ ]）**。
>
> **本相位只写实现**：不改测试用例与断言、不新建 `test-design.md`、不执行任何静态检查 / 测试回归。测试面随动归测试相位——清单见 design 末节「下游随动（非本相位改动，只登记不写策略）」。
>
> **依赖序（六阶段，五拆 A / B）**：
>
> - **阶段一**（契约对齐 + core 出线 DTO）是一切的前置：接口定义（design 相位已落盘）与 `SessionToolInfo` 同名同形；投影返回元素、命令返回类型、生成物类型都指 `SessionToolInfo`。
> - **阶段二**（单源现算投影）依赖阶段一；解锁阶段三。
> - **阶段三**（只读单查命令 + 命令登记）依赖阶段一 + 阶段二；解锁阶段四。
> - **阶段四**（生成绑定再生成）依赖阶段三（命令 + DTO 都在才能导出）；解锁阶段五。
> - **阶段五 A**（会话状态面 `root` 通道 · `Desktop` · `hooks/use-agent-session.ts`）——**本轮回溯收口新增**；解锁阶段五 B 的 `state.root` 取数。
> - **阶段五 B**（前端入口 + 抽屉 · `agent-session-view.tsx`）依赖阶段四（`ipc.sessionToolSurface` / `SessionToolInfo` 类型已生成）+ 阶段五 A。
> - **阶段六**（版本 + 边界自查）依赖全部。
>
> **关键约束（贯穿全部任务）**：
> ① **单源两调**：`tool_surface` 实现体只调 `assemble_injections` 与 `mount::definitions`（含结果映射）——MUST NOT 复制名字清单 / `ask`·`finish` 追加分支 / 档位，MUST NOT 读写库与文件，MUST NOT 调 `policy::allows`，MUST NOT 追加 `web_search` 或任何 tier 字段。
> ② **注入面 / 转录 / 拓扑零改动**：`assemble_injections` / `mount::definitions` / `sdk/loop.rs` / `RunStarted.tools` / `SessionSummary` 字段面 / 模型图逐字不动。
> ③ **只读命令**：`session_tool_surface` 无写库、无会话发起 / 续轮 / 停止、无订阅 / 广播；查会话行用 `Store::find_session` 主键直查（不读转录 / 轮行 / 快照表）；blank root → `Ok(vec![])`；查无会话 → `Err("会话不存在: id={session_id}")`。
> ④ **生成物不手改**：`packages/desktop/src/types/generated/**` 只经 `bindings:export`。
> ⑤ **前端不越界**：只改 `packages/desktop/src/components/agent/agent-session-view.tsx`（阶段五 B）与 `packages/desktop/src/hooks/use-agent-session.ts`（阶段五 A：只许 `UseAgentSessionState.root` 字段 + `useAgentSession` 返回 `root: params.root` 两处）；`SessionPanel`（禁止修改模块）、5 处注入形态宿主、三处来源 hook / `use-explore-session`、`lib/ipc.ts`、桶导出、6 模块外任何文件零改动；抽屉文案**不出现 `input_schema` 字样**；入口在场条件 = `SessionMeta` 已渲染（`state.session !== null`），MUST NOT 照抄 `preamble !== null` 判据；`root` 取自会话状态面 `state.root`（`state = session ?? internal`），MUST NOT 取 `AgentSessionViewProps.root` 喂 `SessionMeta`。
> ⑥ **契约资产恰一处写入**：只改 `.dev-team/architecture/models/Backend/Core/Agent.schema.json`（`$defs` + `properties` 追加 `SessionToolInfo`，本设计相位已落盘）并经 `archi_contract(action = "generate")` 刷新 `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs`（MUST NOT 手改）；其余 `.schema.json` 零写入、不改任何 `.md`、不动 `.dev-team/architecture/graph/**`；`Backend.Infra.AgentRuntime` / `Backend.Shell` / `Desktop` 无可用契约（`.schema.json` 不在盘，既有 `schemaMissing` 债）。
> ⑦ **门禁分工**：`pnpm -C packages/desktop run check`（`server:check` → `bindings:export` → `client:check`）、`vp test`、`cargo test --workspace` 由静态检查 / 测试相位执行；本相位只做源码级自查（`grep` 零命中、读码复核、`git status --porcelain` 边界比对）。

## 阶段一：契约与出线 DTO（`crates/core/agent`）

- [x] 契约对齐自查（**design 相位已落盘**，T14 对齐）：核对 `.dev-team/architecture/models/Backend/Core/Agent.schema.json` 的 `$defs.SessionToolInfo`（三字段 `name` / `description` / `parameters`，`required` 三字段全必填，`parameters` 只有 `description` = 不透明 JSON）与 `properties."SessionToolInfo"`（`$ref` 导出）在位，且与本阶段 `session.rs` 的 `SessionToolInfo` **同名同形**；`packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs` 与接口定义同版（`archi_check` 的 `artifacts` 三类差异为空）——缺失或不同版时调 `archi_contract(action = "generate")` 刷新，**MUST NOT 手改生成物**；`Agent.md` 不改。
- [x] `packages/desktop/src-tauri/crates/core/agent/src/session.rs`：在 `SessionPreambleInfo` 之后、`SessionSummary` 之前追加 `SessionToolInfo`：
  - `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]` + `#[serde(rename_all = "camelCase")]`（**无 `Eq`**——`serde_json::Value` 非 `Eq`，沿 `SessionRow` 同型）。
  - 三字段与各字段 `///` doc：`pub name: String`（工具名）、`pub description: String`（工具描述原文）、`pub parameters: serde_json::Value`（参数 JSON Schema 原文——不透明 JSON，不裁剪不改写、不按协议改名）。
  - 结构体 `///` doc：会话工具面单查面的出线项，也是 `tool_surface` 投影的元素形状（同一事实单一形状）；不落库；线名 `name` / `description` / `parameters` 沿用引擎抽象键名（不按 provider 协议改名）。
  - **`SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` 逐字零改动**（不新增字段、不加 `skip_serializing_if`）。
- [x] `packages/desktop/src-tauri/crates/core/agent/src/lib.rs`：`pub use session::{…}` 名单按字母序插入 `SessionToolInfo`（`SessionSummary` 与 `TurnSummary` 之间）。

## 阶段二：单源现算投影（`crates/infra/agent`）

- [x] `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`：
  - `use agent::{…}` 名单按字母序插入 `SessionToolInfo`（`SessionStreamRegistry` 与 `StopRegistry` 之间）。
  - 紧跟 `assemble_injections` 之后新增：
    ```rust
    /// 会话工具面原文的只读现算投影（单源两调）：只调 `assemble_injections` 与
    /// `mount::definitions`……（doc 写：不复制名字清单 / 追加分支 / 档位；不读写
    /// 库与文件；prompt 由调用方给；Err 直透；项序 = registry 序）
    pub fn tool_surface(
        provenance: &SessionProvenance,
        prompt: &str,
    ) -> Result<Vec<SessionToolInfo>, String> {
        let injections = assemble_injections(provenance)?;
        let mounts = mount::definitions(&injections, prompt)?;
        Ok(mounts
            .into_iter()
            .map(|mount| SessionToolInfo {
                name: mount.definition.name,
                description: mount.definition.description,
                parameters: mount.definition.parameters,
            })
            .collect())
    }
    ```
  - 实现体**只有**上面两个调用 + 字段映射：无名字清单、无 `ask` / `finish` 分支、无 `policy` 调用、无库 / 文件访问、无 `web_search` 追加、无 tier 字段。
  - **`assemble_injections` / `injected` / `archi_matrix` / `model_write_lock` / `ComposedTurn` 逐字零改动**；`assemble_injections` 保持私有、`mount::definitions` 保持 `pub(crate)`（不做可见性调整）。
- [x] `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`：`pub use compose::{compose_turn, ComposedTurn};` → `pub use compose::{compose_turn, tool_surface, ComposedTurn};`。

## 阶段三：只读单查命令（`src-tauri/src`）

- [x] `packages/desktop/src-tauri/src/commands/exec/mod.rs`：
  - `use ::agent::{…}` 名单按字母序插入 `SessionToolInfo`（`SessionSummary` 与 `SteerMessage` 之间）。
  - 紧跟 `session_detail_inner` 之后追加三件套（沿 `session_detail` 同型）：
    - `#[tauri::command] #[specta::specta] pub async fn session_tool_surface(app: AppHandle, root: String, session_id: String) -> Result<Vec<SessionToolInfo>, String>` → `session_tool_surface_with(app, root, session_id).await`；
    - `pub(crate) async fn session_tool_surface_with<R: tauri::Runtime>(app: AppHandle<R>, root: String, session_id: String) -> Result<Vec<SessionToolInfo>, String>` → `store_task::run_store_task("会话工具面读取任务失败", app, move |stores| session_tool_surface_inner(stores, &root, &session_id)).await`；
    - `fn session_tool_surface_inner(stores: &WorkspaceStores, root: &str, session_id: &str) -> Result<Vec<SessionToolInfo>, String>`：`is_blank_root(root)` → `Ok(Vec::new())`；`stores.for_root(root).map_err(|e| e.to_string())?`；`store.find_session(session_id).map_err(|e| e.to_string())?` 为 `None` ⇒ `Err(format!("会话不存在: id={session_id}"))`；`Some(record)` ⇒ `let provenance = SessionProvenance { source: record.source, source_ref: record.source_ref };` → `agent_runtime::tool_surface(&provenance, "")`（**prompt 恒空串**）。
  - doc 写明：只读单查（无写库、无会话发起 / 续轮 / 停止、无订阅 / 广播）、幂等（同入参逐字节相同）、跨 root 隔离（只读 `root` 所属库）、blank root 空结果、查无会话显式 `Err`（与 `session_detail` 同口径）、按行直查不读转录 / 轮行 / 快照表。
- [x] `packages/desktop/src-tauri/src/commands/mod.rs`：`all_commands!` 列表**末尾**追加一行 `$crate::commands::exec::session_tool_surface,`（排在 `$crate::commands::changes::get_change_test_report,` 之后；既有条目零位移）。
- [x] 自查：`grep -rn "session_tool_surface" packages/desktop/src-tauri/src` 的生产命中恰为 `commands/exec/mod.rs`（三件套 + doc）与 `commands/mod.rs`（`all_commands!` 一行）；`main.rs` / `bindings/mod.rs` / `bindings/zod.rs` 零命中（`all_commands!` 自动覆盖）。

## 阶段四：生成绑定（`packages/desktop`）

- [x] 在 `packages/desktop` 下执行 `pnpm run bindings:export` 再生成 `src/types/generated/bindings.ts` 与 `bindings.zod.ts`。
- [x] 核对 diff **只含**：`commands` 对象尾条 `sessionToolSurface: (root: string, sessionId: string) => __TAURI_INVOKE<SessionToolInfo[]>("session_tool_surface", { root, sessionId })`；`SessionToolInfo` 类型段（`name: string` / `description: string` / `parameters: unknown` + doc 注释）；`SessionToolInfoSchema`（`z.strictObject`，`parameters: z.unknown()`）；`resultSchemas` 尾部 `get "sessionToolSurface"() { return z.array(z.lazy(() => SessionToolInfoSchema)); }`。其余零 diff（尤其 `SessionSummary` / `SessionRow` 段不变）。**MUST NOT 手改两份生成物**。

## 阶段五 A：会话状态面 `root` 通道（`Desktop` · `packages/desktop/src/hooks/use-agent-session.ts`）〔本轮回溯收口新增〕

- [x] `UseAgentSessionState` 接口（`UseAgentSessionParams` 之后）增只读字段 `root: string | null`，doc 写明「会话基建的 workspace root（`useAgentSession` 入参原样回传；供会话级渲染组件寻址所属 workspace 库——注入形态与自持形态一律可得）」。
- [x] `useAgentSession` 返回对象增 `root: params.root`（原样回传、零派生）；**`UseAgentSessionParams` 与其余字段 / 行为逐字零改动**（`messages` / `events` / `session` / `chain` / `loading` / `running` / `error` / `sendMessage` / `stop` / `reset` / `answer` / `steer` / `steering`）。
- [x] 自查（只读命令）：`git diff -- packages/desktop/src/hooks/use-agent-session.ts` 只见 `UseAgentSessionState` 一字段与返回对象一属性两处；三处来源 hook（`use-archi-chat` / `use-change-chat` / `use-config-chat`）与 `use-explore-session`、`agent-debug-view`、`SessionPanel`、5 处注入形态宿主零 diff；`use-agent-session.ts` 既有 import 零变化（零新边）。

## 阶段五 B：前端入口与工具面抽屉（`packages/desktop/src/components/agent/agent-session-view.tsx`）

- [x] 顶部 import：`react` 补 `useEffect`；新增 `import { ipc } from '@/lib/ipc';`；类型 import 补 `SessionToolInfo`（与既有 `SessionPreambleInfo, SessionStats, SessionSummary` 同句）。
- [x] 新增组件内常量（不导出）：
  - `TOOL_SURFACE_GUIDE = '按当前来源与当前版本推导（不是某一轮的冻结下发）；清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）。'`
  - `TOOL_SURFACE_ROOT_MISSING = '未提供 workspace root，无法读取工具面'`
  - **两常量与组件内任何文案 / 注释 UI 文本 MUST NOT 出现 `input_schema` 字样**。
- [x] `TOOL_SURFACE_ROOT_MISSING` 的注释改为「root 缺席（未选定 workspace / 未就绪）时的可读提示（零 invoke）」——原「注入形态无 workspace root」表意随 root 通道收口（DD12）过期；常量值 `未提供 workspace root，无法读取工具面` 不变。
- [x] 新增**私有**类型 `ToolSurfacePhase = { kind: 'idle' } | { kind: 'loading' } | { kind: 'ready'; tools: SessionToolInfo[] } | { kind: 'error'; message: string }`（不导出）。
- [x] 新增**私有**组件 `ToolSurfaceDrawer({ root, summary }: { root: string | null; summary: SessionSummary }): React.JSX.Element`：
  - `const sessionId = summary.row.id;`、`open` `useState(false)`、`phase` `useState<ToolSurfacePhase>({ kind: 'idle' })`。
  - 取数 `useEffect`（依赖 `[open, root, sessionId]`）：`!open` 早退；`root === null` ⇒ `setPhase({ kind: 'error', message: TOOL_SURFACE_ROOT_MISSING })`（**零 invoke**）；否则 `setPhase({ kind: 'loading' })` → `ipc.sessionToolSurface(root, sessionId)` → `.then((tools) => !cancelled && setPhase({ kind: 'ready', tools }))` / `.catch((cause: unknown) => !cancelled && setPhase({ kind: 'error', message: String(cause) }))`；清理置 `cancelled = true`。**每次打开恰一次 invoke**（关→开重触发、打开期间不重复）。
  - 入口按钮：`<Button variant="link" size="xs" data-testid="session-meta-tool-surface" aria-label="工具面" onClick={() => setOpen(true)}>工具面</Button>`（与「系统提示词」入口并排）。
  - `StandardDrawer`：`title="工具面"`、`data-testid="session-tool-surface-drawer"`、`containerClassName="w-[720px] max-w-[85vw]"`、`open={open}`、`onOpenChange={setOpen}`、无 `trigger`。
  - `content`（`flex flex-col gap-3 text-[13px]`）：
    1. 静态指引块：`data-testid="session-tool-surface-guide"`（`TOOL_SURFACE_GUIDE`）；
    2. 元信息行：`data-testid="session-tool-surface-meta"`，文案 `来源 {sourceLabel}`，`phase.kind === 'ready'` 时追加 ` · {phase.tools.length} 项 · 约 {kb} KB`；`sourceLabel = summary.row.provenance.sourceRef === null ? summary.row.provenance.source : \`${source} · ${sourceRef}\``；`kb` 由**呈现文本**（`JSON.stringify(phase.tools, null, 2)`）的 UTF-8 字节数现算：`Math.max(1, Math.round(new TextEncoder().encode(text).length / 1024))`（MUST NOT 依赖额外出线字段）；
    3. 三态正文：`loading` ⇒ `<div data-testid="session-tool-surface-loading">加载中…</div>`；`error` ⇒ `<div className="break-all text-fail" data-testid="session-tool-surface-error">{phase.message}</div>`；`ready` ⇒ 外层 `<div className="max-h-[60vh] overflow-auto">` 包 `<pre className="m-0 font-mono text-[12px] whitespace-pre-wrap wrap-break-word select-text" data-testid="session-tool-surface-content">{JSON.stringify(phase.tools, null, 2)}</pre>`。
  - 零写面：无输入框 / 提交 / 重载按钮；无订阅 / 无轮询 / 无文件读取；不按轮切换。
- [x] `SessionMeta` 签名增第三参 `root: string | null`（`{ summary, running, root }`）；在既有 `{summary.preamble !== null && <PreambleDrawer preamble={summary.preamble} />}` **之后**无条件追加 `<ToolSurfaceDrawer root={root} summary={summary} />`（**不依赖 `preamble !== null`**、不占位条件）。
- [x] `AgentSessionView` 给 `SessionMeta` 传 `root={state.root}`（**回溯收口，替代原 `root={root ?? null}`**；`state = session ?? internal`——注入形态取来源侧状态面的 `UseAgentSessionState.root`、自持形态取内部 `useAgentSession` 入参回传；`SessionMeta` / `ToolSurfaceDrawer` 入参形状零变更）。
- [x] 自查导出面：`export function AgentSessionView` / `export interface AgentSessionActions` / `export interface AgentSessionViewProps` 逐字不动；`ToolSurfaceDrawer` / `ToolSurfacePhase` / 两常量均不导出；`components/agent/index.tsx` 零改动（`knip` 面零增长）。
- [x] 自查函数规模：`SessionMeta` / `ToolSurfaceDrawer` 各自 ≤ 80 行（`.tsx` 的 `max-lines-per-function`，skip blank / comments）；超限则拆私有子件（仍不导出）。
- [x] 自查文案：`grep -n "input_schema" packages/desktop/src/components/agent/agent-session-view.tsx` ⇒ 零命中；`grep -n "ipc.sessionToolSurface" …` 恰一处（在取数 effect 内）；`grep -n "commands\." …` 零命中。
- [x] 自查（回溯收口）：`grep -n "root={state.root}" packages/desktop/src/components/agent/agent-session-view.tsx` ⇒ 恰一处；`grep -n "root ?? null" packages/desktop/src/components/agent/agent-session-view.tsx` ⇒ 零命中；`export function AgentSessionView` / `AgentSessionViewProps` / `AgentSessionActions` 零 diff；`components/agent/index.tsx` 桶零 diff。

## 阶段六：版本、边界自查与交接

- [x] `packages/desktop/package.json`：`version` `0.7.82` → `0.7.83`（`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 自动跟随，**MUST NOT** 手改；`src-tauri/Cargo.toml` 的 `version = "0.1.0"` **不动**）。
- [x] 边界自查（回溯收口后重跑；只读命令，不跑门禁）：
  - `grep -n "fn tool_surface" packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` ⇒ 恰一处；其函数体只含 `assemble_injections` 与 `mount::definitions` 两个生产调用与字段映射（无名字清单 / 无 `AskMode` / 无 `FinishSpec` / 无 `policy` / 无 `Store`）。
  - `grep -rn "assemble_injections\|mount::definitions" packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop.rs` 与 `sdk/mount.rs` 的改动面 ⇒ 零 diff（`git diff` 核对两文件未进改动集）。
  - `grep -rn "session_tool_surface" packages/desktop/src-tauri/src` 的生产命中恰在 `commands/exec/mod.rs` 与 `commands/mod.rs`；`main.rs` / `bindings/{mod.rs,zod.rs}` 零命中。
  - `git diff -- packages/desktop/src-tauri/crates/core/agent/src/session.rs` ⇒ 只多 `SessionToolInfo` 一段；`SessionSummary` 行零 diff。
  - `grep -n "input_schema" packages/desktop/src/components/agent/agent-session-view.tsx` ⇒ 零命中；`grep -n "commands\." packages/desktop/src/components/agent/agent-session-view.tsx` ⇒ 零命中。
  - `git status --porcelain` 的改动集 ⊆ design「变更清单」+「无归属」；`packages/desktop/src/components/agent/session-panel.tsx`、`crates/core/workflow/**`、`crates/infra/store/**`、`packages/desktop/src/{views,components}/**` 的其余文件（5 处注入形态宿主、三处来源 hook、`use-explore-session` 在内）、`lib/ipc.ts`、`components/agent/index.tsx`、`openspec/specs/**`、`.dev-team/architecture/graph/**` 零 diff；`packages/desktop/src/hooks/use-agent-session.ts` 仅 `UseAgentSessionState.root` 一字段 + 返回对象 `root: params.root` 一处 diff（其余零 diff）；`.dev-team/architecture/models/**` 仅 `Backend/Core/Agent.schema.json` 一处 diff。
  - `.dev-team/architecture/**` 仅 `Backend/Core/Agent.schema.json` 一处 diff（追加 `SessionToolInfo`；零元素 / 零边 / 零模型声明改动）；`archi_check` 的 `artifacts` 三类差异为空（`lib.i.rs` 与接口定义同版）。
- [ ] 交接登记（回溯收口后重做，不执行）：把 design 末节「下游随动（非本相位改动，只登记不写策略）」原样交给 test-design 相位（含本轮新增的 `use-agent-session.test.ts` / `UseAgentSessionState` 替身构造点随动行）；本相位不新建 `test-design.md`、不改任何 `*_test.rs` / `*.test.ts(x)`；待决问题 1 已由回溯收口裁决（DD12：`UseAgentSessionState.root`），5 处注入形态宿主与 `SessionPanel`、三处来源 hook 仍零 diff（`root` 经会话状态面结构透出）。
