# 测试设计: session-tools-fidelity

> **输入**: 本目录 `proposal.md`（D1–D9 + `root` 通道裁决、`### 涉及模块` 6 项 + `### 禁止修改模块` 7 项、AC-1–AC-12）、`design.md`（DD1–DD12、关键设计决策、变更清单六组 + `### 无归属` + `### 禁止修改文件`、「架构组件」1–6、「验收标准落点」、「不要修改（实现期红线）」、「下游随动」）、两份 delta spec（`desktop-agent-execution` / `desktop-agent-chat-infra`，各含 `## Module Contract` 与 `#### Scenario:`）。本稿为**回溯收口（root 通道：`UseAgentSessionState.root`）后的修订稿**：新增 `Desktop` 文件级章节（`hooks/use-agent-session.ts` → `use-agent-session.test.ts` + 两处 `UseAgentSessionState` 替身构造点随动），`Desktop.Components.Agent.AgentSessionView` 章按 DD12 改写 `root` 来源（`state.root`，注入形态与自持形态一律可得），AC-9 / AC-11 按修订后的 proposal 重述。`Agent.schema.json` 已同批写入 `SessionToolInfo`（`$defs` 20 类型 + `properties` 21 键），契约 ⇄ `design.md` 一致性核对通过，`Backend.Core.Agent` 章按接口面 1 op + 20 具名类型逐项覆盖。
> **本轮修订（突变兼容口径 · Stryker 沙箱插桩）**：`packages/desktop/src/hooks/use-agent-session.ts` 与 `packages/desktop/src/components/agent/agent-session-view.tsx` 两章的两条「源码自证」用例改为**插桩鲁棒口径**——**MUST NOT 依赖片段唯一次数（「恰 N 处」）或原文结构切片（按字面 `return {` / 接口 `{…}` 定位）**；改用**负向零命中 + 正则 / 属性值不变量**（结构事实主判据归行为面 + 类型面）。根因：Stryker 把被突变文件插桩后写入沙箱——条件表达式突变把 JSX 子树复制进三目（`root={state.root}` 出现 2 次，原「恰一处」断言必红 expected 2 to be 1），`use-agent-session.ts` 的返回对象被包成 `return stryMutAct ? {} : (stryCov, {`（原按原文 `return {` 定位得 -1，同一测试文件后续同类断言亦红）。本次只改断言口径、不改断言语义与用例覆盖。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节，不做静态检查，不产出评估结论，不写覆盖率归因。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/agent` / `crates/infra/agent` / `src-tauri/src`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`（`lib_test.rs` / `compose_test.rs` / `sdk/loop_test.rs` / `session_test.rs` / `commands/exec/mod_test.rs` / `bindings/mod_test.rs`），经父模块 `#[cfg(test)] mod <名>_test;` 挂载；`#[test]` / `#[tokio::test]`，断言 `assert!` / `assert_eq!` 带中文失败消息，中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`tempfile` 真盘承载数据库 / workspace 根，源码形态判据的既有手法是 `include_str!` 自证（先剔注释行再计数）。
> - 前端 `packages/desktop/src`：`vite-plus`（`vp test`）——`describe` / `it` / `it.each` / `expect` / `vi`，`@testing-library/react`（`render` / `renderHook`）+ jsdom，文件后缀 `*.test.ts(x)`；Tauri IPC 是进程边界替身（`vi.mock('@tauri-apps/api/core', ...)` 的 `invokeMock` 按命令名分发 + `ChannelMock`），内部模块（`ipc` / `useAgentSession` / `StandardDrawer` / `AgentMessages`）真实组合；`lib/ipc-contract.test.ts` 的既有手法是 `expectTypeOf` 对生成类型 / zod 三表逐命令 Equal（`commandKeys = Object.keys(commands)` 自动遍历新命令）；源码形态判据的既有手法是 `readFileSync` 自证（`agent-session-view.test.tsx` / `index.test.tsx` / `use-notifications.test.ts`）；**突变兼容约定**：源码自证只做「负向零命中 + 正则存在性 / 属性值不变量」，MUST NOT 数片段出现次数或按原文结构切片（Stryker 沙箱会复制条件分支子树并改写 `return {` 形态）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.AgentRuntime`（`kind = package`、修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **无可用契约**：接口定义不在盘（`assets.interface.present = false`，`AgentRuntime.schema.json` / `.md` 均不在盘；`archi_detail` 的 `api.status = none`，既有 `schemaMissing` 债）⇒ 可核验原因 = 接口定义文件不在盘（非留白、非缺漏），退回 `design.md`「公共函数 / API」表 `tool_surface` 一行 + 模块内面（design 修改文件表 / `desktop-agent-execution` 场景） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs` + `…/src/compose_test.rs` + `…/src/sdk/loop_test.rs`（均既有） |
| `Backend.Core.Agent`（`kind = package`、修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/core/agent/src/lib.rs`（`path` 有值、`problem = null`） | 契约在盘（22 938 B）且**与 `design.md` 一致**（一致性核对通过）：`ops = ["new_session_id"]`（1 条）+ 20 个 `$defs` 具名类型（7 enum + 13 object，含本批新增 `SessionToolInfo`；`properties` 21 键 = 1 op + 20 类型 `$ref` 导出）⇒ **有效契约**，测试面取 `archi_detail` 接口面（1 op + 20 具名类型逐个映射，见章节） | **模块级（恰一个章节）** | 入口同级 `…/core/agent/src/lib_test.rs` + `…/src/session_test.rs`（均既有） |
| `Backend.Shell`（`kind = module`、修改意图 `新增行为`） | `packages/desktop/src-tauri/src/lib.rs`（`path` 有值、`problem = null`） | **无可用契约**：接口定义不在盘（`assets.interface.present = false`，`Shell.schema.json` / `.md` 不在盘；`archi_detail` 的 `api.status = none`，既有 `schemaMissing` 债）⇒ 可核验原因 = 接口定义文件不在盘，退回 `design.md`「公共函数 / API」表 `session_tool_surface` + 修改文件表的模块内面（`session_tool_surface_with` / `session_tool_surface_inner` / `all_commands!` 登记 / 绑定随动） | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs`（既有，前稿测试相位已落）+ `…/src/commands/exec/mod_test.rs` + `…/src/bindings/mod_test.rs`（均既有） |
| `Desktop`（`kind = package`、修改意图 `新增行为`） | **未声明**（`resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空——模型 `entry` 缺省，MUST NOT 编造） | **无可用契约**：接口定义不在盘（`assets.interface.present = false`，`Desktop.schema.json` / `Desktop.md` 均不在盘，既有 `schemaMissing` 债）⇒ 可核验原因 = 接口定义文件不在盘，退回 `design.md`「公共函数 / API」表 `useAgentSession` 一行 +「类型定义」表 `UseAgentSessionState` 一行 + 修改文件表的模块内面（`root: params.root` 原样回传 / DD12） | **文件级（被迫降级；记「建议补入口」，本相位 MUST NOT 补模型声明）** | `packages/desktop/src/hooks/use-agent-session.ts` → `packages/desktop/src/hooks/use-agent-session.test.ts`（既有，改）+ 替身构造点 `packages/desktop/src/components/agent/index.test.tsx` / `packages/desktop/src/components/agent/session-panel.test.tsx`（均既有，改：`UseAgentSessionState` 替身补 `root` 字段） |
| `Desktop.Components.Agent.AgentSessionView`（`kind = module`、修改意图 `新增行为`） | **未声明**（`resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空） | `api.status = declared` 但 `AgentSessionView.schema.json` 留白（`$defs {}` + `properties {}`，无 op / 无类型）；`design.md` 明写「本模块零新增 / 修改导出」⇒ 文件公开导出（`AgentSessionView`）+ `design.md` 类型定义（私有 `ToolSurfaceDrawer` / `ToolSurfacePhase`，经入口间接可测） | **文件级（被迫降级；记「建议补入口」，本相位 MUST NOT 补模型声明）** | `packages/desktop/src/components/agent/agent-session-view.test.tsx`（既有，改） |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`） | `resolvedEntry.absence = "disabled"`、`path = null` | 无契约面（`GeneratedBindings.schema.json` 不在盘）+ `design.md`「公共函数 / API」与「类型定义」均零行 ⇒ 文件级按源文件公开导出（`design.md` 修改文件表 / AC-8 描述的生成出线面：`sessionToolSurface` 包装、`SessionToolInfo` 类型段、`SessionToolInfoSchema` / `resultSchemas` 表项；**不读生成物取数**） | **文件级（降级；模型显式 `entry = "none"`，记「建议补入口」，本相位 MUST NOT 改模型声明）** | `…/src/types/generated/bindings.ts` / `bindings.zod.ts` → `…/src-tauri/src/bindings/mod_test.rs`（既有，改）+ `packages/desktop/src/lib/ipc-contract.test.ts`（既有，改） |
| 其余分组（`### 无归属` / `### 禁止修改文件`） | — | 无 | **无测试单元**：`packages/desktop/package.json` 版本行、7 个禁止修改模块（`Desktop.Components.Agent.SessionPanel` / `Desktop.Views.*` ×5 / `Backend.Core.Workflow`）均为文件读数 / 不改面 ⇒ 见 `## 不可测试项 6` / `7`；`### 无归属` 的 `.dev-team/architecture/models/Backend/Core/Agent.schema.json` 是契约资产（已在盘，非测试单元，其 `SessionToolInfo` 条目由 `Backend.Core.Agent` 章契约面覆盖） | — |

> **测试面与落点的唯一表达**: `Backend.Infra.AgentRuntime` / `Backend.Core.Agent` / `Backend.Shell` 三个入口已声明模块**各恰一个**模块级章节，各章右侧首项均为入口同级 sidecar（`lib_test.rs`）；`Desktop` / `Desktop.Components.Agent.AgentSessionView` 两个入口未声明模块与 `Desktop.GeneratedBindings` 显式无入口模块**零模块级章节**，按文件级降级（左侧写源文件路径；`Desktop` 落点 `hooks/use-agent-session.ts` 的既定 sidecar `use-agent-session.test.ts`）。模块内文件（`compose.rs` / `session.rs` / `commands/exec/mod.rs` 等）**MUST NOT** 另立文件级章节——它们的行为由所属模块章节的模块级用例经入口 / 公共 API 覆盖。
> **取数面边界**: 待测功能的派生源只到接口定义 / 模型入口读数与 `design.md` 两表（及文件公开导出）；`Backend.Core.Agent` 的 1 op + 20 具名类型取自 `archi_detail` 的 `assets.interface`（=`Agent.schema.json` 的 `ops` / `$defs`），MUST NOT 用 grep 源码导出替代；生成物读数（`bindings.*` / `.i.*`）**不进入**待测功能的派生源——`Desktop.GeneratedBindings` 的条目取 `design.md` 修改文件表与 AC-8 的现行设计，生成物只在**用例的观察面**上被读。用例条件取 `design.md`（DD1–DD12、事实校准 1–8）与两份 delta spec 的 `#### Scenario:`，MUST NOT 只从接口定义复述。
> **契约资产核对（`design.md` 变更清单，模块模式）**: ① 模型声明 `.dev-team/architecture/graph/model/*.toml` 在盘且本批**零改动**（`design.md` DD11）；② `Backend.Core.Agent` 的接口定义 `.dev-team/architecture/models/Backend/Core/Agent.schema.json`（22 938 B）在盘且**已同批落盘 `SessionToolInfo`**（`$defs` 20 类型 + `properties` 21 键；T14 对齐，与 `design.md`「类型定义」表**同名同形**，一致性核对通过），`Agent.md`（7062 B）在盘且不在本相位更新，生成物 `crates/core/agent/src/lib.i.rs` 经 `archi_contract(generate)` 刷新（生成物，MUST NOT 手改，不进取数面）；③ `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Desktop` / `Desktop.GeneratedBindings` 的 `.schema.json` 与 `.md` 均**不在盘**（既有 `schemaMissing` / `docMissing` 债，`design.md` DD11 / DD12 明写本相位不补整面接口定义）⇒ 登记 `## 不可测试项 1` / `2` / `3` / `5`；④ `Desktop.Components.Agent.AgentSessionView` 的 `AgentSessionView.md` / `.schema.json` 在盘（schema 留白：`ops = []` / `types = []`），本相位零写入；⑤ 契约资产恰一处写入（`Backend/Core/Agent.schema.json` 追加 `SessionToolInfo`）+ 其既有生成物 `lib.i.rs` 刷新（`archi_check` 的 artifacts 差异归收口相位核）。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 12 条 AC（AC-1…AC-12），每条都必须在此出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **单源投影**：`tool_surface(provenance, prompt)` 实现体**只**调 `assemble_injections` 与 `mount::definitions`（grep 型断言 + 行为断言：无名字清单 / 追加分支 / 档位 / 落库 / 文件读取的第二份实现） | `Backend.Infra.AgentRuntime`（`packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` → `…/src/compose_test.rs`） |
| AC-2 | **等价锚**：同一 `(provenance, prompt)` 下，投影逐项与 `sdk/loop::run` 实际发出的 `request.tools` 三字段（`name` / `description` / `parameters`）逐字节相同、项数与次序相同（扩 `loop` 既有同型断言） | `Backend.Infra.AgentRuntime`（`…/src/sdk/loop.rs` → `…/src/sdk/loop_test.rs`；投影侧 `…/src/compose_test.rs`） |
| AC-3 | **各臂同源**：对 `explore` / `archi` / `config` / `change` 多角色（含 evaluator / decision / 未命中行 / 畸形 `source_ref`）/ `debug` 取投影：项数、项序（registry 序非清单书写序）与同来源 `RunStarted.tools` 面一致（ask / finish 两位独立追加） | `Backend.Infra.AgentRuntime`（`…/src/compose_test.rs`、`…/src/sdk/loop_test.rs`） |
| AC-4 | **prompt 空串边界**：evaluator provenance 下投影的 `finish_step` 在场且不含 `items[].id.enum`（仍为合法 JSON Schema）；其余项与其余字段零差异；decision 形态与带 prompt 时逐字节相同 | `Backend.Infra.AgentRuntime`（`…/src/compose_test.rs`）；`Backend.Shell`（`…/src/commands/exec/mod.rs` 恒传 `""` → `…/src/commands/exec/mod_test.rs`） |
| AC-5 | **保真度边界**：投影无 `web_search` 项（即便 anthropic 协议开 `web_search`）、无 tier / 可执行性字段、不调用 `policy::allows`；`write` / `bash` 项在 `Default` 语义下照常在场 | `Backend.Infra.AgentRuntime`（`…/src/compose_test.rs`、`…/src/sdk/loop_test.rs`） |
| AC-6 | **命令面**：`session_tool_surface(root, session_id)`：blank root → 空结果（不进库解析）；查无 session id → 显式 `Err` 直透；跨 root 隔离（A 的 root 查不到 B 的会话）；走 `store_task` 阻塞池（沿 `session_detail` 同型） | `Backend.Shell`（`packages/desktop/src-tauri/src/commands/exec/mod.rs` → `…/src/commands/exec/mod_test.rs`） |
| AC-7 | **只读零副作用**：命令体无写库、无会话发起 / 续轮 / 补充说明 / 停止、无订阅 / 广播；同入参重复调用返回逐字节相同；`agent_sessions` / `session_detail` 的 `SessionSummary` 字段面与载荷零增长 | `Backend.Shell`（`…/src/commands/exec/mod_test.rs`）；`Backend.Core.Agent`（`…/core/agent/src/session.rs` → `…/src/session_test.rs`） |
| AC-8 | **出线与生成物**：新增出线 DTO `SessionToolInfo { name, description, parameters }`（camelCase，`parameters` 不透明 JSON；zod 生成物可校验）；`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `sessionToolSurface` 与 `SessionToolInfo`；命令名清单 / 出线 DTO 清单 / 尾部追加序守卫同 change 随动；生成物零手改 | `Backend.Core.Agent`（`…/core/agent/src/session.rs` → `…/src/session_test.rs`、`…/src/lib_test.rs`）；`Backend.Shell`（`…/src/commands/mod.rs`、`…/src/bindings/mod_test.rs`、`…/src/lib_test.rs`）；`Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` → `…/src/bindings/mod_test.rs`、`packages/desktop/src/lib/ipc-contract.test.ts`） |
| AC-9 | **前端入口与懒取**：元信息行在有会话时渲染「工具面」入口（与「系统提示词」并排，`data-testid` 可查）；无会话（`sessionId` 为 null / 未装载）不渲染入口、不占位；有会话且 `preamble` 为 null 时入口照常渲染；**注入形态（`SessionPanel` 三面板 / explore 详情 / debug 时间线）与自持形态（历史重放 / 流程步骤转录）一律可取得 `root`**：`root` 取自会话状态面 `UseAgentSessionState.root`（`useAgentSession` 入参原样回传），不要求宿主或 `SessionPanel` 另传 `root`（5 处注入宿主与 `SessionPanel` 零改动）；**未打开抽屉零 `session_tool_surface` invoke**，打开后恰一次 invoke `session_tool_surface(root, sessionId)`；`root` 为 null 时呈现可读提示且零 invoke、不崩溃；`Err` 呈现为可读文案 | `Desktop`（`packages/desktop/src/hooks/use-agent-session.ts` → `packages/desktop/src/hooks/use-agent-session.test.ts`：`UseAgentSessionState.root` 原样回传）；`packages/desktop/src/components/agent/agent-session-view.tsx`（文件级）→ `packages/desktop/src/components/agent/agent-session-view.test.tsx` |
| AC-10 | **前端抽屉形态**：`StandardDrawer` 标题「工具面」；头行含「按当前来源与当前版本推导」措辞 + evaluator enum 说明 + `N 项 · 约 M KB`（`TextEncoder` 现算）+ 来源；原文为整段 `<pre>`（等宽、`whitespace-pre-wrap`、可选中、限高滚动），逐项 `name` / `description` / `parameters` 原文（JSON 缩进）；**无 `input_schema` 字样**；零写面、不进对话流、不按轮切换；不新增导出（桶导出与 `AgentSessionViewProps` 零变更） | `packages/desktop/src/components/agent/agent-session-view.tsx`（文件级）→ `packages/desktop/src/components/agent/agent-session-view.test.tsx` |
| AC-11 | **范围与回归**：产品面 diff 限于「涉及模块」6 个模块的声明面（`Desktop` 的 diff 仅 `hooks/use-agent-session.ts` 一处；5 处注入形态宿主与 `SessionPanel`、三处来源 hook 源码零 diff）；注入面 / 转录 / `RunStarted.tools` / 模型拓扑零改动；`pnpm -C packages/desktop run check`（实况三段：`server:check` → `bindings:export` → `client:check`）与 `vp test`、`cargo test --workspace` 全绿 | 读数组（文件读数与执行门禁，见 `## 不可测试项 6`）；既有断言复跑与 `UseAgentSessionState` 替身构造点随动由各模块级 / 文件级章节承载 |
| AC-12 | **版本交付（归档时执行）**：`packages/desktop/package.json` `version` patch +1（0.7.82 → 0.7.83）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项 7`） |

---

## 单元测试

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`compose.rs` / `lib.rs` / `sdk/{mount,loop,policy,web_search}.rs` 都是模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（3 份均既有 sidecar）。

**测试面**：**无可用契约**（接口定义不在盘：`assets.interface.present = false`，`AgentRuntime.schema.json` / `.md` 不在盘，`archi_detail` 的 `api.status = none`；可核验原因 = 接口定义文件不在盘，既有 `schemaMissing` 债）⇒ 退回 `design.md`「公共函数 / API」表的 `tool_surface` 一行（`compose.rs`，`lib.rs` 再导出）+ `design.md` 修改文件表 / 架构组件 1 的模块内面（装配单源、`mount::definitions` 的 `prompt` 承接、`sdk/loop.rs` 请求组装等价锚）。**用例条件**取 `design.md`（DD1 / DD2 / DD3 / 事实校准 7、验收标准落点 AC-1–AC-5）与 `desktop-agent-execution`「会话工具面原文的现算投影（tool_surface）」的六条 `#### Scenario:`；缺口登记 `## 不可测试项 1`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（既有，改） | `tool_surface` 根再导出 2 行（签名锚定 + 既有导出零丢失） |
| `src/compose_test.rs`（既有，改） | `tool_surface` 全部正向 / 异常 / 边界行 + 源码自证行 + 回归锚行 |
| `src/sdk/loop_test.rs`（既有，改） | 等价锚 2 行（多 provenance × prompt 组合 + `web_search` 开场景） |

#### 待测功能

- `tool_surface(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<SessionToolInfo>, String>`（`design.md` 公共 API 表新增，落 `compose.rs`、`lib.rs` 再导出）：只读现算投影——实现体**只**调 `assemble_injections(provenance)?` + `mount::definitions(&injections, prompt)?` + 一次三字段映射；每项恰 `name` / `description` / `parameters`；项序 = registry 序；`Err` 直透；`prompt` 由调用方给（不推断、不裁剪）；不读写库与文件、不调 `policy::allows`、零名字清单 / 追加分支 / 档位第二份实现
- `tool_surface` 的 crate 根再导出（`design.md` 修改文件表 `lib.rs`）：`pub use compose::{compose_turn, tool_surface, ComposedTurn};`（沿 `compose_turn` 同址）
- 模块内面 · `mount::definitions(injections, prompt)` 的 `prompt` 承接（零改动）：空串只让 evaluator 的 `finish_step` 少 `items[].id.enum`；`decision` 不吃 prompt；`ask` / `finish` 两位独立追加（`ask` 先、`finish` 后）；项序 = registry 序（`registry().iter().filter(...)`）
- 模块内面 · `sdk/loop::run` 实发 `request.tools` 与投影的等价锚（AC-2）：同一 `(provenance, prompt)` 的两面逐项三字段逐字节相同

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `tool_surface` 单源正路径 | 正向 | `provenance = SessionProvenance { source: "explore", source_ref: None }` → `Ok(tools)`：项数 10（`read` / `grep` / `glob` / `ls` / `edit` / `bash` + `create_explore_note` + `db_tables` + `db_query` + `ask_user_question`）；每项恰三键 `name` / `description` / `parameters`（无 tier / 无 exec 字段）；逐项与 `mount::definitions(&assemble_injections(&provenance)?, "")` 的 `mount.definition` 三字段逐字节相等（含 `description` 原文与 `parameters` 全文） | 单点 |
| `tool_surface` 四臂 + 兜底同源 | 正向 | 遍历 provenance 矩阵：`explore`（9 名 + `ask_user_question`）、`archi`（七内建 + 八 archi 名 + `ask_user_question`）、`config`（`read` / `grep` / `glob` / `ls` / `bash` / `propose_config` + `ask_user_question`，无 `write` / `edit` / db 工具）、`change` 各 role（`proposal` / `dev-design` / `code-analyze` / `test-design` / `implement` / `code-review` / `acceptance` × `executor` / `evaluator` + `implement/decision`；`finish` 位按 role：evaluator → `EvaluatorChecklist`、decision → `Decision`、executor → 无）、`debug`（兜底七内建 + `ask_user_question`）→ 投影名字序列 == `mount::definitions(&injections, "")` 名字序列（项数 / 项序 / 动态两位追加位一致）；项序为 registry 序而非注入清单书写序（`dev-design/executor` 的 `archi_matrix` 书写序 ≠ 输出序） | 参数化（provenance 矩阵） |
| `tool_surface` change 畸形 `source_ref` 兜底 | 异常 | `source = "change"` + `source_ref ∈ { None, Some(""), Some("c/x/y"), Some("c/dev-design/executor/abc"), Some("c//executor/1") }` → 五形态均 `Ok`：七内建 + `db_tables` / `db_query` + `ask_user_question`、零 archi 工具、零 `finish_step`（fail-closed，不 panic、不 Err） | 参数化（5 形态） |
| `tool_surface` 装配 `Err` 直透 | 异常 | 两调均以 `?` 透传（`fn tool_surface` 函数体源码自证：`assemble_injections(provenance)?` 与 `mount::definitions(&injections, prompt)?` 各恰一处，零 `unwrap_or*` / `.ok()` / `vec![]` 回退）；`mount::definitions` 对挂载清单外名字的既有 `Err("注入面非法工具名: …（挂载清单外）")` 契约原样可传导——投影不静默回退为空面、不吞错 | 单点 |
| `tool_surface` 实现体单源（AC-1 机械断言） | 边界 | `include_str!("compose.rs")` 取 `fn tool_surface` 函数体切片（自 `fn tool_surface(` 起至下一个 `\nfn ` 收口，先剔注释行）：`assemble_injections(` 恰 1 次、`mount::definitions(` 恰 1 次、`SessionToolInfo {` 字段映射恰 1 次；零名字清单字面量（`"read"` / `"write"` / `"bash"` / `TOOL_NAMES` / `mount::ARCHI_*` / `DB_TABLES_TOOL` 零命中）；零 `ask_user_question` / `finish_step` 追加分支；零 `policy::allows` / `ToolTier` / `ToolExec`；零 `Store` / `WorkspaceStores` / `std::fs` / `read_to_string` / `stamp_`；`fn tool_surface` 定义恰一处 | 单点（源码自证） |
| `tool_surface` prompt 空串边界（AC-4 · evaluator） | 边界 | `provenance = change/dev-design/evaluator/1`：`tool_surface(&p, "")` → 含 `finish_step` 项；其 `parameters` 的 `properties.items.items.properties.id` 为对象（`type: "string"` + description）且 **无 `enum` 键**（合法 JSON Schema）；同 provenance 传带 `## Check List` 表（如 `C1` / `C2` 两行）的 prompt → 唯一差异为该 `id` 下多出 `enum: ["C1","C2"]`（其余字段 / 其余项逐字节相同，`parameters` 其余键集不变） | 参数化（2 形态） |
| `tool_surface` decision 不吃 prompt | 边界 | `provenance = change/implement/decision/2`：`tool_surface(&p, "")` 与 `tool_surface(&p, <带 Check List 的 prompt>)` → 两次 `Result` 逐字节相同（`FinishSpec::Decision` 完全不吃 prompt）；`finish_step` 在场且其 `parameters` 无 `items[].id.enum` 差异 | 单点 |
| `tool_surface` 保真度边界（AC-5） | 边界 | 对 `debug` / `change/*` / `archi`（含 `write` / `bash` 的臂）取投影：`write` / `bash` 项照常在场；每项序列化键集恰 `{"name","description","parameters"}`（零 tier / 可执行性字段）；`web_search` 名零在场（投影八臂全遍历）；`sdk` 无 MCP 第二来源（无 `mcp` 字段 / 无额外项来源）；`fn tool_surface` 内零 `policy::allows`（与上条源码自证互证） | 单点 |
| `tool_surface` 空值 / 怪值边界 | 边界 | `source = ""`（空串兜底）→ 七内建 + `ask_user_question`、零 Err；`source_ref = Some("")` 与 `None` 等形；`prompt` 四形态（`""` 空串 / 超长 >1000 chars / 含 `\n\0` / 含 emoji）→ 对非 evaluator 臂结果逐字节相同（prompt 不渗入其它项），evaluator 臂差异只在 `id.enum` 形态（空清单 prompt 同样无 `enum`）；五形态零 panic | 参数化（prompt 4 形态 + source 边界） |
| `tool_surface` 纯函数 / 幂等 | 边界 | 同一 `(provenance, prompt)` 连续两次调用 → 两次 `Result` 相等；对 `explore` / `archi` / `config` / `change/dev-design/executor` / `debug` 各两次调用结果逐字段相等（零缓存 / 零时钟 / 零 IO） | 参数化（5 provenance） |
| `tool_surface` 项序与三字段搬运算术 | 正向 | `change/dev-design/executor/1` 投影：名字序列 == `mount::registry()` 过滤序（`ask_user_question` 在末尾、无 `finish_step`；`ask` 先 / `finish` 后追加规则由 evaluator provenance 行证）；`parameters` 深层 JSON（`properties` / `required` / `$defs` / 中文描述 / `null` / 数组）从 `ToolDefinition` 原样搬运（`serde_json::to_value` 逐键相等） | 单点 |
| `tool_surface` 返回值类型即 core 契约类型 | 正向 | 返回元素类型 = `agent::SessionToolInfo`（把返回值传给形参为 `Vec<agent::SessionToolInfo>` 的函数可编译；`SessionToolInfo` 三字段与 `ToolMount.definition` 同源映射，无第二份三字段形状） | 单点 |
| `tool_surface` crate 根再导出 + 既有导出零丢失 | 正向 | `crate::tool_surface` 可命名且与 `crate::compose::tool_surface` 同一函数（签名锚定 `fn(&SessionProvenance, &str) -> Result<Vec<agent::SessionToolInfo>, String>`）；`compose_turn` / `ComposedTurn` / `session_query` / `EngineConfig` / `EngineFacade` 等既有根导出仍可达（既有 `crate根导出面锚定_组合根与查询面与既有门面re_export可达` 复跑）；`lib.rs` 文本中 `pub use compose::{compose_turn, tool_surface, ComposedTurn};` 恰一行 | 单点 |
| `loop::run` 实发 `request.tools` 与投影等价锚（AC-2） | 正向 | 对 provenance 矩阵（`explore` / `archi` / `config` / `change/dev-design/executor` / `change/dev-design/evaluator` / `change/implement/decision` / `debug`）× prompt（`""` 与带 Check List 的 evaluator prompt）：`tool_surface(provenance, prompt)` 逐项三字段（`name` / `description` / `parameters`）与 `FakeModel` 捕获的 `request.tools` 逐字节相同、项数与次序相同（扩既有 `request.tools 与 RunStarted.tools 同源` 同型断言；evaluator 带 prompt 场景要求 `loop::run` 轮 `question` 即该 prompt） | 参数化（provenance × prompt 组合） |
| `loop::run` 等价锚 · `web_search` 开启场景（AC-2 + AC-5） | 边界 | anthropic 协议 + `web_search` 开：`request.additional_params.tools` 含 `web_search_20250305` 一项，`request.tools` 与 `tool_surface` 投影均无 `web_search` 且两者逐字节相同（沿既有 web_search 夹具，`request.tools` 不改写 `additional_params`） | 单点 |
| `assemble_injections` / `mount::definitions` / `loop.rs` 零改动回归锚（AC-11） | 回归 | 既有 `compose_test.rs` 矩阵九行 / 四臂 / `finish位按role置位三形态` / `finish位与矩阵解耦_决策会话恒持收口档位` / `config臂下发面与装配单源一致` 与 `loop_test.rs` 两处 `request.tools 与 RunStarted.tools 同源` 断言逐字复跑；`fn tool_surface` 定义行位于 `fn assemble_injections` 之后（`compose.rs` 源码位置锚，不插队既有函数） | 回归 |

**既有用例连锁**：`compose_test.rs` 既有用例零改写复跑（`tool_surface` 为新增函数，不触既有断言）；`sdk/loop_test.rs` 两条 `request.tools 与 RunStarted.tools 同源` 断言语义不变，仅扩为与投影逐字节对拍（见上表等价锚两行）。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 真实装配） | `tool_surface` 直调真实的 `assemble_injections` / `mount::definitions` / `registry()`——替身任一侧都会让「单源两调」失去可判形态；不建库不建文件 | `compose_test.rs` 全部行 |
| 模型请求面（进程边界，既有夹具） | `sdk/loop.rs` 的 `FakeModel`（`FakeModel::with_turns` + `captured_requests()`）捕获 `CompletionRequest.tools`——模型是网络 / SSE 进程边界依赖；loop 其余（`mounts` 装配、请求组装、`RunStarted` 上报）全部真实组合 | `sdk/loop_test.rs` 两行 |
| evaluator prompt 夹具（文本，非替身） | 用真实 `## Check List` 表格文本（三列表头 `ID` / `检查项` / `判断依据` + `C1` / `C2` 两行，沿既有 `finish_prompt()` 同型）——`finish::parameters` / `checklist_entries` 走真实实现 | AC-4 / decision / 等价锚行 |
| 无 IO / 零时钟 / 零库 | 源码自证读 `compose.rs`（同 crate 文件，非进程边界替身） | 单源 / 提 prompt / 项序行 |

---

### Backend.Core.Agent -> packages/desktop/src-tauri/crates/core/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/core/agent/src/session_test.rs / packages/desktop/src-tauri/crates/core/agent/src/event_test.rs / packages/desktop/src-tauri/crates/core/agent/src/runner_test.rs / packages/desktop/src-tauri/crates/core/agent/src/port_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/agent/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`session.rs` / `lib.rs` / `event.rs` / `runner.rs` / `port.rs` 是模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（5 份均既有 sidecar：`session_test.rs` / `lib_test.rs` 承 `SessionToolInfo` 与本批新增契约断言，`event_test.rs` / `runner_test.rs` / `port_test.rs` 承契约面既有断言复跑与契约面逐项对照）。

**测试面**：`Agent.schema.json` 在盘（22 938 B）且**与 `design.md` 一致**（T14 对齐后一致性核对通过）：`ops = ["new_session_id"]`（1 条，既有、本批零改动）；`types` 20 个（7 enum + 13 object，`$defs` 全量；本批新增 `SessionToolInfo` 进 `$defs`、`properties` 以 `$ref` 导出，`properties` 21 键 = 1 op + 20 类型导出）。核对结论：`design.md`「类型定义」表新增 `SessionToolInfo`（`{ name, description, parameters }`、camelCase、`parameters: serde_json::Value` 不透明 JSON、无 `Eq`）与 `$defs.SessionToolInfo`（三字段同名、`required: ["name","description","parameters"]`、`parameters` 无 `type` 约束）**同名同形**；「公共函数 / API」表零新增 / 修改函数，与接口面 `ops` 仅 `new_session_id` 相符。按过程 4b：**测试面取 `archi_detail` 返回的接口面**——1 个操作 + 20 个具名类型逐个映射为 `#### 待测功能` 条目（见下），每个条目在 `#### 用例` 至少一行；本批零改动的 19 类型与 `new_session_id` 其用例以「既有断言复跑 + 契约面线值 / 必填面逐项对照」承接。**用例条件**取 `design.md`（DD5 / 验收标准落点 AC-7 / AC-8）与 `desktop-agent-execution` Module Contract / `desktop-agent-chat-infra` 场景；MUST NOT 用生成物（`lib.i.rs`）取数。契约先行窗口已闭合（实现相位阶段一已落 `SessionToolInfo`，`lib.i.rs` 与接口定义同版，`design.md`「上轮修订（T14）」/ DD11）；本稿用例按契约落笔。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/session_test.rs`（既有，改） | `SessionToolInfo` 线名 / 字段边界 / `parameters` 不透明 JSON / 派生链 / 源码自证 + 契约面 `new_session_id` / `SessionProvenance` / `SessionRow` / `TurnSummary` / `SessionStats` / `SessionPreambleInfo` / `SessionSummary` / `SessionPage` 回归行 + 既有字段面零变更回归 |
| `src/event_test.rs`（既有，改） | 契约面 `AgentCitation` / `WebSearchSource` / `AgentMessageRole` 回归行 |
| `src/runner_test.rs`（既有，改） | 契约面 `AgentPermissionMode` / `AgentRunStatus` / `FinishSpec` / `AskMode` / `BeforeDoneSpec` / `ModelLevel` / `SessionProtectRule` / `SessionInjections` 回归行 |
| `src/port_test.rs`（既有，改） | 契约面 `TurnOutcome` 回归行（`SessionPage` 既有断言亦在此复跑） |
| `src/lib_test.rs`（既有，改） | `SessionToolInfo` 根再导出 2 行（构造与同一性 + 名次 / 既有快照元组补名）+ 既有根面快照复跑（其余 19 类型 / `new_session_id` 根可达） |

#### 待测功能

- `new_session_id()`: 铸造新会话 id（`ses-<进程内计数>-<毫秒时戳>`）——零参数、返回 string、进程内全局唯一（既有 op，本批零改动）
- `AgentCitation`: 正文引用一条（`url` / `title` / `citedText` 三展示字段可缺省为 null；`raw` 必填、任意 JSON 原值保全）
- `WebSearchSource`: 一条搜索来源（`url` 必填、`title` / `pageAge` 可空；纯展示、不参与回放）
- `AgentMessageRole`: 消息角色三值（`user` / `assistant` / `tool`）
- `AgentPermissionMode`: 工具审批档位三档（`default` / `acceptEdits` / `bypassPermissions`，wire 词 camelCase）
- `AgentRunStatus`: 轮状态五档（`running` / `completed` / `failed` / `stopped` / `interrupted`；变体序冻结、运行期收口不产出 `interrupted`）
- `FinishSpec`: 收口档位两值（`evaluatorChecklist` / `decision`）
- `AskMode`: ask 装配档位两值（`generic` / `flow`）
- `BeforeDoneSpec`: 收口前钩子档位单值（`archiPreclose`）
- `ModelLevel`: 轮级模型档位两值（`high` / `low`；缺省 `high`）
- `SessionProtectRule`: 会话级写入禁区规则（`glob` / `reason` 双必填；占位符原样出线）
- `SessionInjections`: 会话级注入六位（`preamble` / `tools` / `finish` / `ask` / `protect` / `before_done`，线面 snake_case、逐位可缺省；`ask` 缺省 = 显式禁用）
- `SessionProvenance`: 会话来源归属（`source` 必填、`sourceRef` 可空）
- `SessionRow`: 会话记录契约形态（`id` / `remoteSessionId` / `configSnapshot` / `provenance` / `createdAt` / `updatedAt`）
- `TurnSummary`: 轮统计行（`turnId` / `sessionId` / `status` / `startedAt` / `finishedAt` / `numTurns` / `costUsd` / `durationMs` / `error`）
- `SessionStats`: 会话聚合统计（`turnCount` 必填 + 五个可缺省的时长 / token 累计；缺席不读成 0）
- `SessionPreambleInfo`: 系统提示词快照只读出线面（`savedAt` / `content` 双必填；清单路径恒缺席）
- `SessionToolInfo`（`design.md`「类型定义」表新增，`session.rs`；接口定义 `$defs.SessionToolInfo` 同名同形）：`pub struct SessionToolInfo { pub name: String, pub description: String, pub parameters: serde_json::Value }`；`#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]` + `#[serde(rename_all = "camelCase")]`（无 `Eq`）；线名 `name` / `description` / `parameters`；`parameters` 为不透明 JSON（不裁剪、不改写、不按协议改名）；三字段各带 `///` doc；不落库；`SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` 字段面零变更
- `SessionSummary`: 一条会话的完整呈现单位（`row` / `stats` / `turns` 必填 + 可缺省 `preamble`；字段面零变更）
- `SessionPage`: 会话清单分页信封（`sessions` / `total` 双必填）
- `TurnOutcome`: 轮收口的中性形状（`turnId` / `status` / `startedAt` / `finishedAt` / `usage` 必填 + `numTurns` / `durationMs` / `costUsd` / `error` / `remoteSessionId` 可缺省）
- `SessionToolInfo` 的 crate 根再导出（`design.md` 修改文件表 `lib.rs`）：`pub use session::{…}` 名单在 `SessionSummary` 与 `TurnSummary` 之间插入 `SessionToolInfo`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `new_session_id` op 契约面（回归） | 回归 | 既有 `连续铸造多枚id均带ses前缀且两两互异` / `千次铸造零碰撞且id形态稳定无空白与非法字符` 复跑；op 零参、返回 string、形态 `ses-<计数>-<毫秒时戳>`；`crate::new_session_id` 根可达（既有根面快照复跑） | 回归 |
| `AgentCitation` 契约面（回归） | 回归 | 既有 `agent_citation三展示字段为空时呈null不省略且往返相等` / `crate根导出面锚定_引用与搜索来源类型可达且可构造` 复跑；`url` / `title` / `citedText` 可空（缺席呈 null 键不省略）、`raw` 必填且任意 JSON 原值保全；缺 `raw` → `Err` | 回归 |
| `WebSearchSource` 契约面（回归） | 回归 | 既有 `web_search_source形态_url必填且title与page_age缺席呈null` / `crate根导出面锚定_引用与搜索来源类型可达且可构造` 复跑；缺 `url` → `Err`；`title` / `pageAge` 缺席呈 null | 回归 |
| `AgentMessageRole` 契约面（回归） | 回归 | 三值 `user` / `assistant` / `tool` 逐值线值双向（`to_value` 逐字为 `"user"` / `"assistant"` / `"tool"`，`from_value` 回转）；非法线值 → `Err`；既有 `event_test.rs` 消息事件（`role` 键）往返断言复跑 | 回归 |
| `AgentPermissionMode` 契约面（回归） | 回归 | 三档线值双向 `default` / `acceptEdits` / `bypassPermissions`（wire camelCase 逐字）；非法档位 → `Err`；既有 `session_ctx序列化驼峰键且未知字段忽略往返无损` 的 `permissionMode: "acceptEdits"` 断言复跑 | 回归 |
| `AgentRunStatus` 契约面（回归） | 回归 | 既有 `agent_run_status五变体线值双向round_trip` / `agent_run_status既有四值线串逐字不变` / `agent_run_status变体序末位追加且stopped恒为3` / `agent_run_status越过值域线值三形态均err` / `agent_run_status定义面派生specta且interrupted居末位` 复跑 | 回归 |
| `FinishSpec` 契约面（回归） | 回归 | 既有 `finish_spec两线值双向round_trip` / `finish_spec非法线值四形态均err` / `finish_spec派生面与源码自证` / `finish_spec经根再导出线值为camelcase且双向回转` / `finish非法线值经出口反序列化err` 复跑 | 回归 |
| `AskMode` 契约面（回归） | 回归 | 既有 `ask_mode两线值双向round_trip且与finish_spec词面不混用` / `ask_mode派生面自证_零specta与零default` / `session_injections_ask非法线值四形态均err` / `crate根路径ask_mode可达且可赋给注入面ask位` 复跑 | 回归 |
| `BeforeDoneSpec` 契约面（回归） | 回归 | 单值 `archiPreclose` 双向（既有 `session_injections全字段round_trip` / `session_injections六字段round_trip` 的 `before_done` 断言复跑）；非法线值 → `Err`；`before_done` 缺省读 `None`（既有 `session_injections_default五键全none` / `session_injections缺省与等值三断言` 复跑） | 回归 |
| `ModelLevel` 契约面（回归） | 回归 | 两值 `high` / `low` 线值双向；旧形态无 `modelLevel` 键承接缺省 `High`（既有 `session_ctx序列化驼峰键且未知字段忽略往返无损` 的 `缺省 High 档` 断言复跑）；非法档位 → `Err` | 回归 |
| `SessionProtectRule` 契约面（回归） | 回归 | 既有 `session_protect_rule线形与占位符原样` / `session_protect_rule派生面` / `session_protect_rule零specta面` 复跑；`glob` / `reason` 双必填缺任一 → `Err` | 回归 |
| `SessionInjections` 契约面（回归） | 回归 | 既有 `session_injections六键键面` / `session_injections全字段round_trip` / `session_injections六字段round_trip` / `session_injections默认形态tools与preamble均为none` / `session_injections_ask缺省与显式null均读none` / `session_injections旧线缺protect读none` / `session_injections缺省与等值三断言` 复跑；六键线面 `preamble` / `tools` / `finish` / `ask` / `protect` / `before_done` | 回归 |
| `SessionProvenance` 契约面（回归） | 回归 | 既有 `超长source_ref原样往返不截断` / `缺必填字段id或provenance反序列化err不产半成品` 复跑；`source` 必填缺失 → `Err`；`sourceRef` 可缺省 / null 与有值两形态可辨（既有 `session_row全字段驼峰线格式往返逐字段相等` 的 `provenance.source` / `provenance.sourceRef` 断言复跑） | 回归 |
| `SessionRow` 契约面（回归） | 回归 | 既有 `session_row全字段驼峰线格式往返逐字段相等` / `remote_session_id_null与有值两形态可区分` / `config_snapshot不透明value任意json保真` / `缺必填字段id或provenance反序列化err不产半成品` / `new_session_row字段面仅id快照与provenance且无时间戳语义` 复跑 | 回归 |
| `TurnSummary` 契约面（回归） | 回归 | 既有 `turn_summary_running形态统计全null且终态形态统计齐备` / `turn_summary_status五值线格式running_completed_failed_stopped_interrupted` / `turn_summary_status越过线值域三形态均err` / `turn_summary_interrupted形态记因在位且统计三字段不虚构` / `turn_summary_status_doc取值清单含interrupted` 复跑 | 回归 |
| `SessionStats` 契约面（回归） | 回归 | 既有 `session_stats全none形态与全有值形态均往返无损` 复跑；`turnCount` 必填缺失 → `Err`；其余五项缺席为 null 而非 0 | 回归 |
| `SessionPreambleInfo` 契约面（回归） | 回归 | 既有 `session_preamble_info独立构造序列化恰两键且往返等值` / `session_preamble_info_content三形态逐字往返零截断` / `session_preamble_info_saved_at四值线面为数字且往返保真` / `session_preamble_info派生链clone保真且空正文区别于无快照` / `session_preamble_info越界形态三形态均err不静默折成none` 复跑 | 回归 |
| `SessionToolInfo` 线名与三字段 | 正向 | 构造 `SessionToolInfo { name: "read", description: "读取文件内容", parameters: json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}) }` → `to_value` 键集恰 `{"name","description","parameters"}`（序列化序 = 声明序）；三值逐字；反向 `from_value` 往返逐字段相等 | 单点 |
| `SessionToolInfo` 线名不改写 | 异常 | 序列化产物键集零 `input_schema` / `inputSchema` / `schema`；反序列化含 `input_schema` 键而无 `parameters` 键的对象 → `Err`（不静默折成 `{}`、不从别名取值）；`parameters` 键为任意 JSON 时照常取用 | 参数化（3 形态） |
| `SessionToolInfo` 必填字段缺失 | 异常 | 缺 `name` / 缺 `description` / 缺 `parameters` / 缺两字段的线面对象 → 逐个 `Err`（不产半成品、不补缺省值） | 参数化（4 形态） |
| `SessionToolInfo` 多余字段 | 边界 | 线面对象多出未知键（`input_schema` / `extra`）→ 反序列化成功且三字段逐字相等（serde 缺省忽略未知键，`SessionToolInfo` 无 `deny_unknown_fields`）；序列化输出不含多余键 | 单点 |
| `SessionToolInfo` 字符串字段边界 | 边界 | `name` 与 `description` 各取空串 `""` / 超长 >1000 chars（中文 + `\n`）/ 特殊字符（`\n` / `\0` / emoji）→ 六组合逐字往返、零截断、零改写（`\n` 保留）；两者 `&str` 边界不触发任何规范化 | 参数化（3×2 组合） |
| `SessionToolInfo.parameters` 不透明 JSON 保真 | 边界 | `parameters` 取 `{}`（空对象）/ 完整 JSON Schema（含 `properties` / `required` / `$defs`）/ 数组 `[]` 与 `[{"type":"string"}]` / 字符串 / 数字 / 布尔 / `null` / 深层嵌套 → `to_value` 逐字等于入参、`from_value` 往返相等（全部形态均合法；不裁剪、不改写、不按协议改名） | 参数化（9 形态） |
| `SessionToolInfo` 派生链与形态 | 边界 | `Clone` 后 `assert_eq!`；`PartialEq` 区分三字段任一差异；`Debug` 可格式化；`specta::Type` 可作泛型约束实例化（`fn assert_type<T: specta::Type>() {}`）；**源码自证** `session.rs` 的 `SessionToolInfo` 定义块：derive 链含 `Debug` / `Clone` / `PartialEq` / `Serialize` / `Deserialize` / `Type` 且不含裸 `Eq`（`serde_json::Value` 非 `Eq`）、`#[serde(rename_all = "camelCase")]` 在场、三字段各带 `///` doc、结构体定义位于 `SessionPreambleInfo` 之后 `SessionSummary` 之前 | 单点 |
| `SessionSummary` / `SessionRow` / `SessionStats` / `SessionPreambleInfo` 字段面零变更（AC-7） | 回归 | 既有 `session_summary三字段键集零改动_快照字段不渗入` / `session_summary_preamble有值形态驼峰线名逐字段且往返相等` / `session_row全字段驼峰线格式往返逐字段相等` / `session_stats全none形态与全有值形态均往返无损` 复跑；`SessionSummary` 线面键集仍 `row` / `stats` / `turns` / `preamble`（无工具面字段）；`session.rs` 的 `SessionToolInfo` 零 `native_model` / 零落库属性 | 回归 |
| `SessionSummary` 契约面（回归） | 回归 | 既有 `session_summary组装往返_turns空数组与多轮两形态` / `session_summary_preamble为none时线面恒出null键而不省略` / `session_summary_preamble有值形态驼峰线名逐字段且往返相等` / `session_summary三字段键集零改动_快照字段不渗入` / `session_summary缺preamble键反序列化为none而其余三字段缺失均err` 复跑；线面键集恰 `row` / `stats` / `turns` / `preamble`（无工具面字段） | 回归 |
| `SessionPage` 契约面（回归） | 回归 | 既有 `假query经arc_dyn注入三方法返回形态编译锚定` 的 `SessionPage.sessions` / `SessionPage.total` 断言复跑；线面键集恰 `sessions` / `total`；缺任一必填键 → `Err`；`total` 为过滤集全量（越界 offset 返回空页而 total 不变，既有 list 断言复跑承接） | 回归 |
| `TurnOutcome` 契约面（回归） | 回归 | 既有 `turn_outcome全字段驼峰线格式往返逐字段相等` / `turn_outcome缺席两极与status四值线格式往返` / `turn_outcome_started_at极值往返不归一` / `turn_outcome缺started_at键反序列化err` / `turn_outcome多余未知字段忽略且既有字段保真` 复跑 | 回归 |
| `SessionToolInfo` 根再导出 | 正向 | `crate::SessionToolInfo` 可构造（三字段可读）；类型同一性：根路径值传给形参为 `crate::session::SessionToolInfo` 的函数可编译；根路径值序列化线名与模块路径同形态；`lib.rs` 的 `pub use session::{}` 块内 `SessionToolInfo` 紧跟 `SessionSummary` 之后、`TurnSummary` 之前（源码自证恰一行） | 单点 |
| `SessionToolInfo` 既有根导出零丢失 | 边界 | 既有 `既有再导出面快照逐名可达_增补不挤掉既有词汇` 的 `_session_word_shapes` 元组补入 `SessionToolInfo` 后逐名可达（`NewSessionRow` / `SessionPage` / `SessionPreambleInfo` / `SessionProvenance` / `SessionRow` / `SessionStats` / `SessionSummary` / `SessionToolInfo` / `TurnSummary` 九名零丢失）；`new_session_id` 根可达回归 | 回归 |

**既有用例连锁**：`lib_test.rs` 的 `_session_word_shapes` 元组与 `use` 清单补 `SessionToolInfo`（新增名入列，原八名不改）。`session_test.rs` / `event_test.rs` / `runner_test.rs` / `port_test.rs` 既有用例零改写复跑；上表契约面回归行的新增断言限于枚举线值 / 必填面 / 缺省面（不改写既有断言）。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（零 mock） | 纯数据结构 + `serde_json::to_value` / `from_value` 内存往返；源码自证读 `session.rs` / `lib.rs`（同 crate 文件，非进程边界替身）；`specta::Type` 编译期泛型约束 | 全章节 |

---

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/exec/mod_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`commands/exec/mod.rs` / `commands/mod.rs` / `bindings/mod.rs` 都是模块内文件，**不另立文件级章节**。

**落点说明**：入口同级 sidecar `packages/desktop/src-tauri/src/lib_test.rs` **已在盘**（前稿测试相位已落，空壳与 `#[cfg(test)] mod lib_test;` 挂载行在位，产品面零行为）；`commands/exec/mod_test.rs` 承命令面、`bindings/mod_test.rs` 承登记面与绑定守卫（两文件均既有、均在模块覆盖内）。

**测试面**：**无可用契约**（接口定义不在盘：`assets.interface.present = false`，`Shell.schema.json` / `.md` 不在盘，`archi_detail` 的 `api.status = none`；可核验原因 = 接口定义文件不在盘，既有 `schemaMissing` 债）⇒ 退回 `design.md`「公共函数 / API」表的 `session_tool_surface` 一行 + 修改文件表的模块内面（`session_tool_surface_with` / `session_tool_surface_inner` / `all_commands!` 登记 / 绑定随动）。**用例条件**取 `design.md`（DD3 / DD4 / DD6、事实校准 4 / 6、`## 路由 / API 设计`、验收标准落点 AC-4 / AC-6 / AC-7 / AC-8）与 `desktop-agent-execution`「会话工具面单查面（session_tool_surface 命令）」的六条 `#### Scenario:`；缺口登记 `## 不可测试项 2`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（既有，改） | 壳层入口出口面 / `all_commands!` 单一登记面尾锚 / `session_tool_surface` 路径可达 2 行 |
| `src/commands/exec/mod_test.rs`（既有，改） | 命令行为 / 边界 / 异常 9 行 + 既有 `会话读命令首次poll为pending` 补一行 |
| `src/bindings/mod_test.rs`（既有，改） | 命令名清单 / 包装名清单 / DTO 清单 / 尾部追加序守卫 4 行（既有断言随动 + 新断言） |

#### 待测功能

- `session_tool_surface(app: AppHandle, root: String, session_id: String) -> Result<Vec<SessionToolInfo>, String>`（`design.md` 公共 API 表新增，`commands/exec/mod.rs`，登记于 `commands/mod.rs` 的 `all_commands!`）：blank root → `Ok(vec![])`（不进库解析）；按 `session_id` 查会话行（`Store::find_session`）取 provenance（`source` / `source_ref`）→ `tool_surface(provenance, "")`（**prompt 恒空串**）；查无会话 → 显式 `Err("会话不存在: id={session_id}")`；`Err` 直透（含 `for_root` 开库错与 `tool_surface` 装配错）；落阻塞池（`store_task`）；只读、单次、无订阅
- `session_tool_surface_with<R: tauri::Runtime>`（`design.md` 修改文件表：`pub(crate)` 泛型测试缝）：经 `store_task::run_store_task("会话工具面读取任务失败", app, …)`，首 poll 必为 `Pending`
- `session_tool_surface_inner(&WorkspaceStores, &str, &str)`（`design.md` 修改文件表）：blank root 早退 → `stores.for_root(root)` → `store.find_session(session_id)` → `SessionProvenance { source, source_ref }` → `agent_runtime::tool_surface(&provenance, "")`
- `commands/mod.rs` 的 `all_commands!` 登记（`design.md` 修改文件表 / AC-8）：末尾追加 `$crate::commands::exec::session_tool_surface,`（`$crate::commands::changes::get_change_test_report,` 之后），既有条目零位移；`main.rs` 的 `generate_handler` 与 `bindings/mod.rs` 的 `collect_commands` 零手改
- 命令面清单与绑定随动（AC-8）：`COMMAND_NAMES` / `COMMAND_WRAPPERS` +1（`session_tool_surface` / `sessionToolSurface`）、`DTO_TYPES` +1（`SessionToolInfo`）、尾部追加序守卫随动（旧末条 `getChangeTestReport` → 新末条 `sessionToolSurface`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `session_tool_surface` 正常单查 | 正向 | 播种会话（`source = "explore"`、`source_ref = None`）于 A root 库 → `session_tool_surface_inner(stores, rootA, "ses-tools-1")` → `Ok(tools)`：每项恰三字段 `name` / `description` / `parameters`；与直接调用 `agent_runtime::tool_surface(&SessionProvenance { source: "explore", source_ref: None }, "")` 逐项逐字段相等（命令零二次映射）；调用前后库行（会话 / 轮行 / 转录）计数不变、无新轮行 | 单点 |
| `session_tool_surface` blank root 守卫 | 边界 | `root ∈ { "", "   ", "\t" }` 三形态（含 `session_id = "ses-x"` 不存在也无妨）→ `Ok(vec![])` 且不进库解析（workspace root 未建目录也不报错、不要求会话存在） | 参数化（3 形态） |
| `session_tool_surface` 查无会话显式 Err | 异常 | 有效 root 库 + 不存在的 id（`"ses-404"` / 空串 id / 超长 1100 char id）→ `Err` 文案逐字含 `会话不存在: id={session_id}`（与 `session_detail` 同模板）；不返回空列表、不吞成 `Ok(vec![])` | 参数化（3 形态） |
| `session_tool_surface` 跨 root 隔离 | 异常 | 会话仅落 A root 库 → 以 B root 调用同一 id → `Err("会话不存在: id=ses-in-a")`；B 库零新增行、不泄漏 A 库数据（`for_root(root)` 寻址所属库，A 的 root 查得到、B 的 root 查不到） | 单点 |
| `session_tool_surface` provenance 取字段与 prompt 恒空串 | 正向 | 播种 `source = "change"` / `source_ref = Some("chg/dev-design/evaluator/1")` 会话 → 返回投影与 `tool_surface(&provenance, "")` 逐字节相等（`finish_step` 无 `items[].id.enum`）；`source = "debug"`（`source_ref = None`）→ 兜底七内建 + `ask_user_question`；`source = "archi"` / `"config"` 各取对应臂（四形态） | 参数化（4 形态） |
| `session_tool_surface` 幂等 / 重复调用逐字节相同（AC-7） | 边界 | 同一 `(root, sessionId)` 连续两次调用 → 两次 `Result<Vec<SessionToolInfo>, String>` 相等（`serde_json::to_string` 逐字节相等）；期间会话 / 轮行 / 转录 / 运行态零变化、零新订阅（`SessionStreamRegistry` 无新增条目、无 Channel 建立） | 单点 |
| `session_tool_surface` 只读零副作用（AC-7） | 边界 | 调用前后：`agent_sessions` / `session_detail` 的 `SessionSummary` 字段面与载荷逐字节不变（无工具面字段）、转录事件数不变、无 running 轮行产生；**源码自证** `commands/exec/mod.rs` 的 `fn session_tool_surface_inner` 函数体零写调用（`begin_turn` / `finish_agent_turn` / `stamp_` / `append_` / `create_session` / `set` / `remove`）与零订阅（`subscribe` / `Channel`） | 单点（源码自证 + 载荷断言） |
| `session_tool_surface_with` 首 poll 必为 Pending | 边界 | `assert_offloaded(super::session_tool_surface_with(app.handle().clone(), root, "ses-offload".to_owned()))`（沿既有 `会话读命令首次poll为pending` 同型，新增一行；判据只取单次 poll，零计时） | 单点 |
| `session_tool_surface_inner` 路径单点 | 边界 | **源码自证** `commands/exec/mod.rs` 的 `fn session_tool_surface_inner` 切片：`is_blank_root(root)` 早退在 `for_root(` 之前（`find` 位置序）；`store.find_session(session_id)` 直查（零 `find_session_detail` / `find_session_summary` / 转录读）；`SessionProvenance { source: record.source, source_ref: record.source_ref }` 组装；`tool_surface(&provenance, "")` 字面空串恰一处（非变量 / 非 `&prompt`）；两调 `?` 直透（零 `unwrap_or*` / `.ok()` / 吞错） | 单点（源码自证） |
| `session_tool_surface` 命令签名与出线类型 | 正向 | `session_tool_surface` 为 `pub async fn`（`#[tauri::command]` + `#[specta::specta]`，`(AppHandle, String, String) -> Result<Vec<::agent::SessionToolInfo>, String>`）；`session_tool_surface_with` 为 `pub(crate) async fn<R: tauri::Runtime>`；返回类型 `SessionToolInfo` 来自 `::agent` 根导出（类型同一性编译锚：`crate::lib_test.rs` 同判） | 单点 |
| `all_commands!` 单一登记面尾锚 | 边界 | **源码自证** `commands/mod.rs`：`$crate::commands::exec::session_tool_surface,` 恰一处，紧接 `$crate::commands::changes::get_change_test_report,` 之后一行且其后再无命令行（下一非空行为 `]` 收口）；`get_change_test_report` 之前全部条目逐字不变（既有条目零位移）；`main.rs` 的 `generate_handler` 与 `bindings/mod.rs` 的 `collect_commands` 仍只经 `all_commands!`（两文件零手改） | 单点（源码自证） |
| 壳层入口出口面（`src-tauri/src/lib_test.rs`） | 边界 | `include_str!("lib.rs")`：五 `pub mod`（`bindings` / `commands` / `env` / `selfcheck` / `shutdown`）逐字在位、零增删；`#[cfg(test)] mod lib_test;` 挂载行在位且与既有挂载同形；`crate::commands::exec::session_tool_surface` 经 `pub mod commands` / `pub mod exec` 路径可命名（编译锚）；`crate::all_commands!` 展开清单末项为 `session_tool_surface`（宏展开逐名断言） | 单点 |
| `bindings/mod_test.rs` 命令清单镜像 +1 | 正向 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` 各补 `session_tool_surface` / `sessionToolSurface`；两清单条目数 67 → 68 且相互持衡（一一对应）；首锚 `list_changes` 不变；既有锚点条目（`app_environment` / `archi_drift` / `agent_steer` / `list_change_chat_sessions` / `update_explore_workflow_type`）仍在册；`interrupted` 相关零混入；新增条目在两清单中恰登记一次 | 单点 |
| `bindings/mod_test.rs` DTO 清单镜像 +1 | 正向 | `DTO_TYPES` 补 `SessionToolInfo`；条目数 123 → 124；首锚 `ActivePhase` / 尾锚 `FileCoverageView` 不变；既有锚点条目仍在册；`dto清单与产物types段全集一致_无幽灵与遗漏条目` 复跑相等（产物 `export type` 全集 = `DTO_TYPES`，`SessionToolInfo` 逐名命中） | 单点 |
| `bindings/mod_test.rs` 尾部追加序守卫 | 边界 | `登记面_新命令为清单末条且既有清单零遗漏` 随动：产物中 `sessionToolSurface:` 包装恰一次、`"session_tool_surface"` invoke 目标恰一次；`content.find("sessionToolSurface:")` 行后紧跟 `};`（唯一末条，无后续条目）；旧末条 `getChangeTestReport` 仍在产物（不再是末条）；`COMMAND_WRAPPERS` / `COMMAND_NAMES` 逐条在产物命中 | 单点 |

**既有用例连锁（`bindings/mod_test.rs` 的计数与尾锚随动，断言语义不变）**：

- `command清单补录_app_environment后38条且既有锚点与在册命令保持`：`COMMAND_NAMES.len()` 67 → 68、`COMMAND_WRAPPERS.len()` 67 → 68；尾锚 `get_change_test_report` → `session_tool_surface`、`getChangeTestReport` → `sessionToolSurface`；补 `session_tool_surface` / `sessionToolSurface` 的 contains 断言。
- `登记面_命令总数加三且两清单持衡`、`登记面_总数五十且尾锚零位移`、`archi_drift登记面加一且尾锚随动`、`登记面_…为全清单末条`（4770 附近那一例）：条目数 67 → 68、尾锚两行随动为 `session_tool_surface` / `sessionToolSurface`；`[..57]` 前缀断言不变。
- `archi命令族在册且既有条目零位移`：尾部向量（含 `get_change_test_report` 为末位）末位追加 `"session_tool_surface"`，向量前部逐字不变。
- `登记面_新命令为清单末条且既有清单零遗漏`：`content.find("getChangeTestReport:")` → `content.find("sessionToolSurface:")`、断言文案同步；`"app_environment"` 的 `matches(…).count() == 1` 保留。
- `dto类型清单零补录_条目数与首尾锚持衡`：`DTO_TYPES.len()` 123 → 124；补 `DTO_TYPES.contains(&"SessionToolInfo")`；首尾锚断言不变。
- `dto清单与产物types段全集一致_无幽灵与遗漏条目` / `dto_types清单不残留退役幽灵条目`：零改写复跑（前者遍历 `DTO_TYPES` 自动纳入新条目）。
- `session_tool_surface` 命名面：`commands/exec/mod_test.rs` 的 `会话读命令首次poll为pending` 补一行 `assert_offloaded(super::session_tool_surface_with(...))`。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（命令 `_inner` + 真实 store） | `session_tool_surface_inner` 直调 + `tempfile` 真 redb workspace 库（`WorkspaceStores::open` + `for_root` + `seed_sdk_session`）；**不替身** `Store` / `WorkspaceStores` / `agent_runtime::tool_surface`——「同源两调」「跨 root 隔离」「只读」的对象就是它们 | `commands/exec/mod_test.rs` 全部行为行 |
| Tauri 运行时边界（既有夹具） | `tauri::test::mock_app()` + `app.manage(WorkspaceStores)`；`session_tool_surface_with::<tauri::test::MockRuntime>` 的 `assert_offloaded` 只做单次 poll（不真跑阻塞池），与既有 `会话读命令首次poll为pending` 同型 | 首 poll / 签名行 |
| 无 mock（生成物守卫） | `bindings/mod_test.rs` 的 `authoritative_snapshot()`（真实 `export_bindings()` + 读盘）+ OS 文件锁串行；**不手写产物副本** | 清单镜像 / 尾锚行 |
| 无 mock（源码自证） | `include_str!` 读 `commands/mod.rs` / `commands/exec/mod.rs` / `lib.rs`（同 crate 文件） | `all_commands!` 尾锚 / `_inner` 路径单点 / 出口面行 |

### packages/desktop/src/hooks/use-agent-session.ts -> packages/desktop/src/hooks/use-agent-session.test.ts / packages/desktop/src/components/agent/index.test.tsx / packages/desktop/src/components/agent/session-panel.test.tsx

> **文件级降级（非模块级）**：`Desktop` 的 `resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空（模型未声明 `entry`）⇒ 按过程 6 **被迫降级**为文件级章节，左侧写源文件路径（`hooks/use-agent-session.ts`，由 `Desktop` 根路径 `./packages/desktop/src/` 兜底认领，无更具体元素）；**MUST NOT 出模块级章节**。已记「建议补入口」（见 `## 不可测试项 3`）——降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明。

**测试面**：**无可用契约**（`Desktop.schema.json` / `Desktop.md` 不在盘，`assets.interface.present = false`，既有 `schemaMissing` 债；可核验原因 = 接口定义文件不在盘）⇒ 退回 `design.md`「公共函数 / API」表 `useAgentSession` 一行 +「类型定义」表 `UseAgentSessionState` 一行 + 修改文件表的模块内面（`root: params.root` 原样回传 / DD12）；**用例条件**取 `design.md`（DD12、`### 本轮修订（回溯收口 · root 通道）`、修改文件表 `hooks/use-agent-session.ts` 行、验收标准落点 AC-9）与 `desktop-agent-chat-infra`「会话工具面原文的只读可见面」的「`root` 通道」条 +「注入形态宿主零改动即得 root」/「root 缺席零 invoke 可读提示」两条 `#### Scenario:`。缺口登记 `## 不可测试项 3`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `hooks/use-agent-session.test.ts`（既有，改） | `useAgentSession` 的 `root` 原样回传 / 边界 / 随动 / 类型面 / 源码自证行 + 既有全部行为用例零改写复跑 |
| `components/agent/index.test.tsx`（既有，改） | `emptySession()` 替身补 `root` 字段（夹具随动，零新断言） |
| `components/agent/session-panel.test.tsx`（既有，改） | `sessionState()` 替身补 `root` 字段（夹具随动，零新断言） |

#### 待测功能

- `useAgentSession(params: UseAgentSessionParams): UseAgentSessionState`（`design.md`「公共函数 / API」表 · 修改，`hooks/use-agent-session.ts`）：签名零变化；返回对象增只读字段 `root: string | null`（= `params.root` 原样回传、零派生）；其余字段与行为逐字零改动（`messages` / `events` / `session` / `chain` / `loading` / `running` / `error` / `sendMessage` / `stop` / `reset` / `answer` / `steer` / `steering`）；`UseAgentSessionParams` 零变更
- `UseAgentSessionState`（`design.md`「类型定义」表 · 修改）：接口增只读字段 `root: string | null`（会话基建的 workspace root——`useAgentSession` 入参原样回传；供会话级渲染组件寻址所属 workspace 库——注入形态与自持形态一律可得）；其余既有字段逐字零改动；导出名不变（`UseAgentSessionState` 已在同文件导出，非新导出）
- 模块内面 · 会话状态面 `root` 通道（DD12 / chat-infra「`root` 通道」）：`useAgentSession` 把入参 `root` 原样回传给消费侧（注入形态 5 处宿主与自持形态经 `state.root` 取值，宿主与 `SessionPanel` 零改动即可得——结构透出）；`root` 为 `null`（未选定 workspace / 未就绪）时字段恒 `null`（不回退 `''` / `undefined`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useAgentSession` root 原样回传 | 正向 | `mounted({ root: ROOT })` → `result.current.root === ROOT`；`mounted({ root: null })` → `result.current.root === null`（两形态可辨，非 `undefined`）；同一次渲染内 `root` 与 `params.root` 逐字相等（零派生、零改写） | 参数化（2 形态） |
| `root` 字符串边界（`string \| null`） | 边界 | 五形态：空串 `""` → `result.current.root === ''`（原样透传，不 trim、不折 null）；超长 >1000 chars → 逐字相等；含特殊字符（Windows 反斜杠路径 / `\n` / emoji / 中文）→ 逐字相等；`null` → `null`；正常 `ROOT` → 逐字相等——五形态零 panic、零改写 | 参数化（5 形态） |
| `root` 变更即随动（rerender） | 边界 | `mounted({ root: ROOT })` → `rerenderWith(rendered.rerender, { root: 'C:\\demo\\beta' })` → `result.current.root` 同步为新值；再 rerender `root: null` / `root: ''` → 逐次等于入参（无陈旧闭包 / 无缓存）；换 root 仅字段值变化，既有重放行为语义不变（既有用例复跑承接） | 参数化（4 形态） |
| `root` 与 `session` 通道并存（注入 / 自持两形态的供值面） | 正向 | 把 `mounted({ root: ROOT })` 的返回面（`UseAgentSessionState`）经 `session` 位置透传时 `state.root` 仍为 `ROOT`；`root: null` 时 `state.root === null`；`state.root` 是入参回传的只读字段（不随会话装载 / 刷新重取而变成派生值） | 单点 |
| 返回面键集与既有行为零变更 | 回归 | 返回对象键集 = 既有 13 键（`messages` / `events` / `session` / `chain` / `loading` / `running` / `error` / `sendMessage` / `stop` / `reset` / `answer` / `steer` / `steering`）+ 唯一新增 `root`；`UseAgentSessionParams` 字段面逐字不变（`root` / `sessionId` / `source` / `sourceRef` / `cwd` / `refreshKey`）；既有全部用例（重放装载 / 状态驱动挂流 / 发送守卫 / 提问气泡 / 收口 / 断流重订 / 错误面 / 参数边界 / `answer` / `steer` / 节流）逐字复跑、零改写 | 回归 |
| 类型面：`UseAgentSessionState['root']` | 正向 | 编译期锚：`const r: string \| null = state.root`（类型恰 `string \| null`，非 `string` / `undefined` 加宽）；`useAgentSession` 返回类型仍是 `UseAgentSessionState`（签名零变化）；`UseAgentSessionState` 导出名不变（同文件既有导出，非新增导出）；`use-agent-session.test.ts` 类型 import 补 `UseAgentSessionState` 不改既有断言 | 单点 |
| 源码自证：`root` 通道不变量（DD12 / AC-11 · 插桩鲁棒：负向零命中 + 正则 / 属性值不变量，零计数零切片） | 边界 | `readFileSync('src/hooks/use-agent-session.ts')`，**不数片段出现次数、不按原文结构切片**（Stryker 沙箱把条件分支复制进 `stryMutAct ? … : …`，返回对象被包成 `return stryMutAct ? {} : (stryCov, {` ⇒ 按字面 `return {` 定位得 -1，任何「恰 N 处」断言必误红）：① 正则存在性（`toMatch`，**不限次数**）：`/\broot\s*:\s*params\.root\b/` 命中（入参原样回传在场）；`/\broot\s*:\s*string\s*\|\s*null\b/` 命中（状态面字段声明在场）；旧稿的接口块 `{…}` 切片与 `return {` 定位切片均废弃；② 负向零命中（`not.toMatch`，整文件级、不切片）：`/params\.root\s*\?\?/`、`/params\.root\s*\|\|/`、`/params\.root\s*\.trim\(/`、`/params\.root\s*\.toString\(/` 四条各零命中（零派生：不折空、不裁剪——按 `params.root` 前缀收窄以避开文件内其它函数既有的 `root ?? ''`）；与行为面 `root 字符串边界五形态` / `root 变更即随动` 互证；③ 属性值不变量（正则抽名去重为 Set，与出现次数无关）：`export` 名字集合恒等 `{UseAgentSessionParams, AgentSessionSendInput, UseAgentSessionState, useAgentSession}`（零新增 / 零改删导出）；`from '…'` 模块来源集合恒等既有六个（`react` / `@ai-sdk/react` / `../lib/agent-adapter` / `../lib/agent-transport` / `../lib/ipc` / `../types/generated/bindings`，零新增 import 边）；④ 主判据归行为面与类型面：`root` 原样回传 / 边界 / rerender 随动由本文件行为面三行承载，`UseAgentSessionState['root']` 类型由类型面行（`expectTypeOf` = `string \| null`）承载——本行仅作源码补强，不作唯一次数断言 | 单点（源码自证 · 插桩鲁棒） |
| `UseAgentSessionState` 替身构造点随动 | 回归 | `components/agent/index.test.tsx` 的 `emptySession()` 与 `components/agent/session-panel.test.tsx` 的 `sessionState()` 补 `root` 字段（缺省 `null`，可覆写）后既有断言零改写复跑；`agent-session-view.test.tsx` 的替身随动见 `Desktop.Components.Agent.AgentSessionView` 章（`sessionState()` / `injectedSession`）；三处替身均按 `UseAgentSessionState` 编译通过（缺字段即类型红） | 回归 |

**既有用例连锁（夹具随动，断言语义不变）**：`use-agent-session.test.ts` 的 `mounted` / `rerenderWith` 夹具已携 `root`（`Params.root`），新增断言挂在本文件 `root` 行不触既有用例；`index.test.tsx` 的 `emptySession()` 与 `session-panel.test.tsx` 的 `sessionState()` 各补一行 `root: null`（替身字段随动，无新断言）。`use-agent-session.throttle.test.tsx` 不构造 `UseAgentSessionState` 替身，零改动。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC（`@tauri-apps/api/core` 的 `invoke` / `Channel`，进程边界） | 沿用既有 `use-agent-session.test.ts` 夹具：`vi.hoisted` 的 `invokeMock` + `ChannelMock`（按命令名可编程）；`root` 断言不依赖 invoke 结果，`root: null` 形态照既有零取数语义 | 全部行为行 |
| 无内部模块 mock | `useAgentSession` 直调真实实现；`transport` / 适配层折叠 / `@ai-sdk/react` 的 `useChat` 全部真实组合（hook 即链路入口）——替身任一侧都会让 `root` 原样回传失去可判形态 | 全部行为行 |
| 无 mock（源码自证 / 类型面） | `readFileSync` 读同仓 `src/hooks/use-agent-session.ts`（同目录文件，非进程边界替身）；`expectTypeOf` / 编译期锚（类型面） | 源码自证 / 类型面行 |

### packages/desktop/src/components/agent/agent-session-view.tsx -> packages/desktop/src/components/agent/agent-session-view.test.tsx

> **文件级降级（非模块级）**：`Desktop.Components.Agent.AgentSessionView` 的 `resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空（模型未声明 `entry`）⇒ 按过程 6 **被迫降级**为文件级章节，左侧写源文件路径；**MUST NOT 出模块级章节**。已记「建议补入口」（见 `## 不可测试项 4`）——降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明。

**测试面**：`AgentSessionView.schema.json` 在盘但留白（`$defs {}` + `properties {}`，无 op / 无类型）⇒ 无有效契约；`design.md`「公共函数 / API」为零新增 / 修改导出 ⇒ 退**文件公开导出**（`AgentSessionView` 组件）+ `design.md`「类型定义」表的两个私有类型（`ToolSurfaceDrawer` / `ToolSurfacePhase`，经入口间接可测）+ `design.md` DD7 / DD8 / DD9 / DD10 / DD12 / 事实校准 2 & 6 与 `desktop-agent-chat-infra`「会话工具面原文的只读可见面」的八条 `#### Scenario:`（用例条件取 `design.md` 与 scene 现行设计，MUST NOT 只从接口面复述）。

**用例分配**：单文件 `packages/desktop/src/components/agent/agent-session-view.test.tsx`（既有，改）承载全部行；`index.test.tsx` 既有桶导出断言零改写复跑（本变更零新增导出）；`index.test.tsx` / `session-panel.test.tsx` 的 `UseAgentSessionState` 替身字段随动归 `Desktop` 章（本章 `sessionState()` / `injectedSession` 随动见下）。

<!-- 该模块无有效契约（`AgentSessionView.schema.json` 留白：无 op / 无类型）且 design.md 未声明公共 API 变更（零新增 / 修改导出）；测试面退文件公开导出与 design.md 现行设计（修改文件表 / 类型定义表的私有件 / delta spec 场景）。 -->

#### 待测功能

- `AgentSessionView`（文件公开导出 · `SessionMeta` 元信息行）：在场条件 = `state.session !== null`（元信息行已渲染），**MUST NOT** 照抄 `preamble !== null`；渲染「工具面」入口（`Button variant="link" size="xs"`、`data-testid="session-meta-tool-surface"`、`aria-label="工具面"`、文案「工具面」，与「系统提示词」并排，位于既有 `{summary.preamble !== null && <PreambleDrawer/>}` 之后）；无会话（`sessionId === null` / `state.session === null` / 未装载）不渲染入口、不占位；`SessionMeta` 增第三参 `root: string | null`，由 `AgentSessionView` 以 `root={state.root}` 传入（`state = session ?? internal`——注入形态取来源侧 `UseAgentSessionState.root`、自持形态取内部 `useAgentSession` 入参回传）
- `ToolSurfaceDrawer`（`design.md`「类型定义」表新增，**私有**，经入口间接覆盖）：`StandardDrawer`（`title="工具面"`、`data-testid="session-tool-surface-drawer"`、`containerClassName="w-[720px] max-w-[85vw]"`、受控 `open` / `onOpenChange`、无 `trigger`）；`content` 段序 = 静态指引 `TOOL_SURFACE_GUIDE`（`session-tool-surface-guide`）→ 元信息行（`session-tool-surface-meta`：`来源 {sourceLabel}` + ready 后 ` · {N} 项 · 约 {M} KB`）→ 加载（`session-tool-surface-loading`，文本「加载中…」）/ 错误（`session-tool-surface-error`，文本 `String(cause)`；`root === null`＝未选定 workspace / 未就绪——取自会话状态面 `state.root`——时 `未提供 workspace root，无法读取工具面`，零 invoke）/ 原文（`<pre data-testid="session-tool-surface-content">` = `JSON.stringify(tools, null, 2)`，外层 `max-h-[60vh] overflow-auto`，pre 类名含 `font-mono` / `whitespace-pre-wrap` / `wrap-break-word` / `select-text`）；`sourceLabel` = `sourceRef === null ? source : \`${source} · ${sourceRef}\``；`bytes = new TextEncoder().encode(text).length`、`M = Math.max(1, Math.round(bytes / 1024))`；**任何位置零 `input_schema` 字样**；零写面；不进对话流；不按轮切换
- `ToolSurfacePhase`（`design.md`「类型定义」表新增，**私有**，经懒取状态机间接覆盖）：四态 `{ kind: 'idle' } | { kind: 'loading' } | { kind: 'ready'; tools: SessionToolInfo[] } | { kind: 'error'; message: string }`；`useEffect` 依赖 `[open, root, sessionId]`（`root` = `state.root` 经 `SessionMeta` 下行）：`open === false` 早退（零 invoke）；`root === null` ⇒ `error` 提示文案 + 零 invoke；否则 `loading` → `ipc.sessionToolSurface(root, sessionId)` → `ready` / `error`（`String(cause)`）；`cancelled` 清理防过期回写；每次打开恰一次 invoke（关→开重取）；打开期间不重复；`root` / `sessionId` 变更即重取
- 导出面与调用面（DD10 / AC-10）：经 `ipc.sessionToolSurface(root, sessionId)`（`@/lib/ipc` Proxy），**不直接 import `commands`**；`AgentSessionViewProps` / `AgentSessionActions` 逐字零变更；零新增导出（`ToolSurfaceDrawer` / `ToolSurfacePhase` / `TOOL_SURFACE_GUIDE` / `TOOL_SURFACE_ROOT_MISSING` 均私有）；桶导出 `index.tsx` 零改动
- `root` 通道（DD12 / AC-9）：`SessionMeta` → `ToolSurfaceDrawer` 的 `root` 入参形状零变更（`root: string | null`）；`AgentSessionViewProps.root` 仅作自持形态 `useAgentSession` 入参（字段面零变更），**不再**直接喂 `SessionMeta`（`root ?? null` 零残留）；注入形态 5 处宿主（`SessionPanel` 三面板 / explore 详情 / debug 时间线）不传 `root` prop 亦从 `state.root` 得值、自持形态同值

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 工具面入口在场（`preamble === null`） | 正向 | 自持形态 `root` + `sessionId`，`session_detail` 回 `preamble: null` 的 `SessionSummary` → `session-meta-tool-surface` 在场：`textContent === '工具面'`、`aria-label === '工具面'`、`tagName === 'BUTTON'`；`session-meta-preamble` 缺席（入口不依赖快照）；元信息行其余四位（id / 状态徽章 / 轮数 / tokens）逐字不变 | 单点 |
| 工具面入口与「系统提示词」并排 | 正向 | `preamble` 非 null → `within(session-meta)` 同时命中 `session-meta-preamble` 与 `session-meta-tool-surface`；两入口同处 `session-meta` 行（非独立区块），工具面按钮在 preamble 之后渲染 | 单点 |
| 无会话不渲染 / 不占位（AC-9） | 边界 | 四形态：自持 `sessionId = null` → `agent-session-empty` 占位、零 `session-meta`、零 `session-meta-tool-surface`；注入形态 `session.session === null` → 零 `session-meta-tool-surface`、无占位节点；`session_detail` 未决 / resolve `null` → 零入口；`refreshKey` 变更后会话到场 → 入口由缺席转为在场（无脏态残留） | 参数化（4 形态） |
| 未打开零 invoke（AC-9） | 边界 | 挂载后停留（打开 / 关闭会话、`refreshKey` 变更、转录重放、`session_detail` 重取）且从未点击工具面入口 → `callsOf('session_tool_surface')` 长度恒 0；无新增 `agent_session_watch`、无轮询定时器（无 `vi.advanceTimersByTime` 一类驱动需求） | 单点 |
| 打开抽屉 → 恰一次 invoke + 加载态（AC-9 / AC-10） | 正向 | 点击 `session-meta-tool-surface` → `getByRole('heading', { name: '工具面' })` 在场、`session-tool-surface-drawer` 在场；`callsOf('session_tool_surface')` 恰 1 次，第二实参 `{ root: ROOT, sessionId: SESSION_ID }`；promise 未决期间 `session-tool-surface-loading` 文本「加载中…」且 `session-tool-surface-content` / `session-tool-surface-error` 缺席；resolve 后 loading 消失、content 呈现 | 单点 |
| 打开期间不重复 / 关→开重取 / 依赖键变更重取（DD8） | 边界 | 打开并保持（重复点击入口 / re-render / 刷新）→ `session_tool_surface` 计数仍 1；关闭后再打开 → 计数 +1（每次打开现取一次）；抽屉打开时 rerender 换新 `root`（自持形态换 `root` prop → 内部 `state.root` 变；注入形态换 `session` 的 `root` 字段）或换 `sessionId` → 计数 +1；关闭状态 rerender 换 `root` / `sessionId` → 计数不变 | 参数化（4 形态） |
| 取数失败可读（AC-9） | 异常 | `session_tool_surface` reject `new Error('会话不存在: id=ses-404')` → `session-tool-surface-error` 存在且 `textContent === String(cause)`（含 `会话不存在: id=ses-404`）；无空列表、无 content 区；`session-meta` / 消息列表正常渲染、不崩溃 | 单点 |
| 注入形态（传 `session`、未传 `root` prop）→ 状态面 `root` 在场，恰一次 invoke（AC-9 / chat-infra「注入形态宿主零改动即得 root」） | 正向 | 注入形态：`state = sessionState({ session: summary([turn(11, 'completed')]), root: ROOT })`，`render(<AgentSessionView session={state} />)`（**不传 `root` prop**——模拟 `SessionPanel` 三面板 / explore 详情 / debug 时间线宿主）→ 入口在场；点击打开 → 抽屉打开、`callsOf('session_tool_surface')` 恰 1 次、第二实参 `{ root: ROOT, sessionId: SESSION_ID }`（`root` 取自 `state.root`，宿主零改动即得）；resolve 后原文呈现与自持形态逐字相同 | 单点 |
| 自持形态 `state.root` 取自 `useAgentSession` 入参回传 | 正向 | `mountedView({ root: ROOT, sessionId: SESSION_ID })` → 内部 `useAgentSession` 的 `state.root === ROOT` → 点击入口恰一次 invoke `{ root: ROOT, sessionId: SESSION_ID }`；自持 `root: undefined` / `null` → 内部 `useAgentSession` 零取数（既有语义）⇒ `state.session === null` ⇒ 元信息行与入口均不渲染、零 invoke（结构性兜底，无可读提示面） | 参数化（2 形态） |
| `root` 缺席（`state.root === null`，未选定 workspace / 未就绪）→ 可读提示零 invoke | 边界 | 三形态：注入 `sessionState({ session: ..., root: null })` 且**不传** `root` prop；注入 `sessionState({ session: ..., root: null })` 但**传了** `root: ROOT` prop（证明 `SessionMeta` 取 `state.root` 而非 `props.root`，仍提示且零 invoke）；自持 `root: null`（`state.session === null` → 入口不渲染、零 invoke）——前两形态入口照常渲染（会话在场）；打开抽屉 → `session-tool-surface-error` 文本 === `未提供 workspace root，无法读取工具面`、`callsOf('session_tool_surface')` 长度 0、不崩溃 | 参数化（3 形态） |
| 头行静态指引 + evaluator enum 说明 | 正向 | ready 后：`session-tool-surface-guide` 文本 === `TOOL_SURFACE_GUIDE`（含「按当前来源与当前版本推导（不是某一轮的冻结下发）」与「清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）」）；与原文区互不混排（guide 不含工具名原文、content 不含 guide 文本） | 单点 |
| 来源行拼法 | 正向 | `summary.row.provenance = { source: 'debug', sourceRef: null }` → `session-tool-surface-meta` 含 `来源 debug`；`{ source: 'change', sourceRef: 'c/dev-design/evaluator/1' }` → 含 `来源 change · c/dev-design/evaluator/1`（`${source} · ${sourceRef}` 拼法）；两形态均以 `来源 ` 起首 | 参数化（2 形态） |
| 项数与体量（`TextEncoder` 现算） | 边界 | `tools = []` → meta 含 `0 项 · 约 1 KB`（`Math.max(1, …)` 下限，不呈「约 0 KB」）；2 项中文含 emoji → N=2 且 M 与 `Math.max(1, Math.round(new TextEncoder().encode(JSON.stringify(tools, null, 2)).length / 1024))` 逐字对位（1024 B / 1536 B 取整边界）；19 项大文面（~15–20 KB）→ N=19、M 落入算式结果（约 15–20）；断言体量不依赖额外出线字段（DTO 仅三字段） | 参数化（4 形态） |
| `<pre>` 原文形态（AC-10） | 正向 | `session-tool-surface-content` 的 `tagName === 'PRE'`；`textContent === JSON.stringify(tools, null, 2)`（两空格缩进、键序 `name` → `description` → `parameters`、`parameters` 嵌套 JSON 缩进、逐项按返回序）；className 含 `font-mono` / `whitespace-pre-wrap` / `wrap-break-word` / `select-text`；外层容器含 `max-h-[60vh]` 与 `overflow-auto` | 单点 |
| `parameters` 不透明 JSON 原文保真 | 边界 | 深层嵌套 `parameters`（`$defs` / `additionalProperties` / 中文描述 / `null` / 数组 / 转义字符）→ `<pre>` 文本逐字节等于 `JSON.stringify`（不裁剪、不改写、不按协议改名）；`tools = []` → `<pre>` 文本 `[]`、meta `0 项 · 约 1 KB`、不塌陷为错误态 | 参数化（2 形态） |
| 线名不改写且不与史实比对 | 异常 | 抽屉全部可见文本（guide / meta / content / 按钮）零 `input_schema` 与 `inputSchema`；开合抽屉不增加 `agent_session_transcript` 调用（不读转录）；内容不含 `RunStarted` / `史实` / `差异` 标注字样；不引用转录旧工具名（如存量 `RunStarted.tools` 旧名） | 单点 |
| 零写面与不进对话流（AC-10） | 边界 | 打开 / 关闭抽屉：零 `agent_start` / `agent_stop` / `agent_steer` / `agent_answer` 调用、无新增 `agent_session_watch`；抽屉内 `queryAllByRole('textbox')` 为空，无 `提交` / `保存` / `重载` / `刷新` 按钮（仅「关闭」）；`bubbleTexts()` 与 `agent-messages` 部件数逐字不变；工具面原文不出现在 `agent-messages` 文本内 | 单点 |
| 关闭 / 过期回写 / 重开 | 边界 | 点击「关闭」→ heading 缺席；再开一次 → 新一次 invoke（计数 +1，loading → ready）；打开期间 promise 未决即关闭 → 之后 resolve 不改写抽屉、不报错，再开一次恰一次新 invoke 且呈现新结果（`cancelled` 清理生效） | 单点 |
| 导出面与调用面不变量（AC-10 / DD10 / DD12 · 插桩鲁棒：负向零命中 + 正则 / 属性值不变量，零计数零切片） | 边界 | 源码自证 `agent-session-view.tsx`，**不数片段出现次数、不按原文结构切片**（Stryker 沙箱把条件表达式 `{state.session !== null && <SessionMeta … />}` 复制进 `stryMutAct ? … : …` ⇒ `root={state.root}` 出现 2 次，原「恰一处」必误红）：① 属性值不变量（正则抽名去重为 Set）：`export` 名字集合恒等 `{AgentSessionActions, AgentSessionViewProps, AgentSessionView}`（零新增导出）；私有名 `ToolSurfaceDrawer` / `ToolSurfacePhase` / `TOOL_SURFACE_GUIDE` / `TOOL_SURFACE_ROOT_MISSING` 以四条负向断言 `/export\s+function\s+ToolSurfaceDrawer\b/`、`/export\s+type\s+ToolSurfacePhase\b/`、`/export\s+const\s+TOOL_SURFACE_GUIDE\b/`、`/export\s+const\s+TOOL_SURFACE_ROOT_MISSING\b/` 各零命中；② 调用面：正则存在性 `toMatch(/from\s+'@\/lib\/ipc'/)` 与 `toMatch(/\bipc\.sessionToolSurface\s*\(/)` 命中；负向零命中 `not.toMatch(/\bcommands\./)`（经 `ipc` 代理、零 `commands.` 直接调用）；③ DD12 的 `root` 来源：正则存在性 `toMatch(/\broot=\{\s*state\.root\s*\}/)` **命中即可、不限次数**（插桩复制 JSX 子树不误伤；旧稿的「`<SessionMeta` 行切片 + 恰一处」废弃）；负向零命中 `not.toMatch(/\broot=\{\s*root\s*\?\?/)` 与 `not.toMatch(/\broot=\{\s*props\.root\s*\}/)`（`props.root` 不兜底喂 `SessionMeta`；注：`<ToolSurfaceDrawer root={root} …/>` 是合法内部透传，不设 `root={root}` 禁式）；语义主判据归行为面行（注入形态不传 `root` prop → 恰一次 invoke 携 `state.root`；注入形态传 `root` prop 而 `state.root === null` → 仍取 `state.root`、提示 + 零 invoke）与类型面（`SessionMeta` / `ToolSurfaceDrawer` 入参形状零变更）；`root: string \| null` 声明存在性 `toMatch(/\broot\s*:\s*string\s*\|\s*null\b/)` 命中，不断言次数；④ 桶导出 `index.tsx` 负向零命中：不含 `ToolSurfaceDrawer` / `TOOL_SURFACE_GUIDE`（既有 `index.test.tsx` 断言复跑） | 单点（源码自证 · 插桩鲁棒） |
| `UseAgentSessionState` 替身随动（夹具） | 回归 | `agent-session-view.test.tsx` 的 `sessionState()` 默认补 `root: null`（可覆写）、`ControlledHost` 的 `injectedSession` 字面量补 `root: ROOT`；既有全部用例零改写复跑（不点新入口即零新 invoke）；`index.test.tsx` / `session-panel.test.tsx` 替身随动见 `Desktop` 章 | 回归 |

**既有用例连锁（夹具随动，断言语义不变）**：`agent-session-view.test.tsx` 的 `resetIpc` 增 `toolSurface` 可编程面（缺省 `[]`，可选 `SessionToolInfo[] | Error | 'pending'`）与 `invokeMock` 的 `session_tool_surface` 分发分支（按命令名分发、可计数）；`summary()` 既有 `preamble` 参数不动；`sessionState()` 默认补 `root: null`、`injectedSession` 字面量补 `root: ROOT`（`UseAgentSessionState` 增字段随动）。前稿「注入形态 root 未传 / 显式 null → 提示」两行随 root 通道改写为上表「注入形态状态面 `root` 在场 → 恰一次 invoke」「`state.root` 缺席 → 可读提示零 invoke」两行；其余既有用例零改写复跑（不点新入口即零新 invoke，旧断言不受影响）。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC（`@tauri-apps/api/core` 的 `invoke` / `Channel`，进程边界） | 沿用既有 `agent-session-view.test.tsx` 夹具：`vi.hoisted` 的 `invokeMock` + `ChannelMock`；`resetIpc` 补 `session_tool_surface` 分支（按命令名分发：`SessionToolInfo[]` / `Error` / `'pending'`，可计数）；`ChannelMock` 直投事件信封供转录 / 会话重放 | 全部渲染用例 |
| 无内部模块 mock | `useAgentSession` / `ipc`（`@/lib/ipc`）/ `StandardDrawer`（base-ui 真实渲染）/ `AgentMessages` / `HoverCard` 全部真实组合——组件即链路入口；`ipc` 的参数面 strict 校验与结果面 soft-report 走真实实现（mock 返回值取合法 `SessionToolInfo` 形态，零漂移） | 全部渲染用例 |
| 无其他 | jsdom（`// @vitest-environment jsdom`）；零时钟 / 零网络 / 零子进程；文件读取仅限源码自证两文件（`agent-session-view.tsx` / `index.tsx`，同仓、非进程边界替身） | 全章节 |

---

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src-tauri/src/bindings/mod_test.rs / packages/desktop/src/lib/ipc-contract.test.ts

> **文件级降级（非模块级）**：`Desktop.GeneratedBindings` 的 `entry = "none"`（模型显式声明，`resolvedEntry.absence = "disabled"`、`path = null`）+ `api = none`（`GeneratedBindings.schema.json` 不在盘）⇒ **无入口 / 无契约面**，按过程 6 降级为文件级章节，左侧写源文件路径；**MUST NOT 出模块级章节**；已记「建议补入口」（见 `## 不可测试项 5`）——本相位 MUST NOT 改模型声明。`bindings.ts` / `bindings.zod.ts` 是生成物（`bindings:export` 产出，MUST NOT 手改）。

**测试面**：无契约面 + `design.md`「公共函数 / API」「类型定义」零本组行 ⇒ 取**文件公开导出**（`design.md` 修改文件表与 AC-8 描述的生成出线面：`commands.sessionToolSurface` 包装、`SessionToolInfo` 类型段；**不读生成物取数**，条目全部来自 `design.md` 现行设计与既有生成物守卫模式）。

<!-- 该模块无有效契约（`GeneratedBindings.schema.json` 不在盘，`api = none`）且 design.md 未声明公共 API 变更（「生成物是命令面投影，不是本批接口面」）；测试面退文件公开导出（design.md 修改文件表 / AC-8 的生成面描述），不读生成物取数。 -->

#### 待测功能

- `commands.sessionToolSurface` 生成包装（`design.md` 修改文件表 `bindings.ts`）：对象尾部追加 `sessionToolSurface: (root: string, sessionId: string) => __TAURI_INVOKE<SessionToolInfo[]>("session_tool_surface", { root, sessionId })`
- `SessionToolInfo` 类型段（`design.md` 修改文件表）：`export type SessionToolInfo = { name: string; description: string; parameters: unknown }`（带 `///` doc 注释；`parameters` 出线为 `unknown` 而非 `any` / `Record<string, unknown>`）
- 生成物纪律：MUST NOT 手改（`bindings:export` 再生成）；`SessionSummary` / `SessionRow` 段零 diff（工具面不进会话清单 / 单查类型）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `sessionToolSurface` 包装逐字 | 正向 | `authoritative_snapshot()` 后产物含行 `sessionToolSurface: (root: string, sessionId: string) => __TAURI_INVOKE<SessionToolInfo[]>("session_tool_surface", { root, sessionId }),`；`sessionToolSurface:` 在产物中恰一次、`"session_tool_surface"` 恰一次；包装位于 `commands` 对象尾部（其后即对象收尾） | 单点 |
| `SessionToolInfo` 类型段 | 正向 | `type_section(&content, "SessionToolInfo")` 含 `export type SessionToolInfo = {` 与三字段 `name: string,` / `description: string,` / `parameters: unknown,`（字段序 = 声明序、无多余键）；`parameters` 不出线为 `Record<string, unknown>` / `any` / `object` | 单点 |
| 既有类型段零 diff | 边界 | `type_section("SessionSummary")` 的 `row` / `stats` / `turns` / `preamble` 四行逐字不变；`SessionRow` / `SessionPreambleInfo` 段逐字不变；产物 `export type` 全集与 `DTO_TYPES` 一致（`SessionToolInfo` 在册）；`dto.ts` 的 `export type * from './generated/bindings';` 反向锚不变 | 单点 |
| 篡改恢复 / 零手改 / 幂等 | 异常 | 三种篡改（删 `sessionToolSurface:` 行 / 把 `parameters` 改 `string` / 删 `SessionToolInfo` 整段）→ 断言抓且文案指认缺项；`RestoreOnDrop` 在 unwind 后重导出恢复权威产物；连续两次 `export_bindings` 产物逐字节相等（零 diff）；生成物零手改由「篡改 → 重导出恢复」守卫承接 | 参数化（3 形态） |
| 前端类型面（`ipc-contract.test.ts`） | 正向 | `expectTypeOf<SessionToolInfo['parameters']>().toEqualTypeOf<unknown>()` 且 `.not.toBeAny()`；`expectTypeOf<z.infer<typeof resultSchemas.sessionToolSurface>>().toEqualTypeOf<SessionToolInfo[]>()`；`argsSchemas.sessionToolSurface` 形参键 `root` / `sessionId` 均为 `string`；既有 `ResultMismatchKeys` / `ParamsMismatchKeys` / `ArgsKeyMismatchKeys`（遍历 `Object.keys(commands)`）自动覆盖新命令并断言为 `never` | 单点 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（生成物守卫） | 真实 `export_bindings()` + `authoritative_snapshot()` 读盘 + 跨进程 OS 文件锁串行 + `RestoreOnDrop` 恢复；**不手写产物副本** | 包装 / 类型段 / 篡改恢复 / 零 diff 行 |
| 无 mock（类型契约面） | `ipc-contract.test.ts` 真实 import `bindings.ts` 与 `bindings.zod.ts`（不 mock zod、不 mock 生成物），仅类型断言，不触 `invoke`；文件内既有 `invoke` 进程边界替身仅为同文件其余运行期断言组共存 | 前端类型面行 |

---

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src-tauri/src/bindings/mod_test.rs / packages/desktop/src/lib/ipc-contract.test.ts

> **文件级降级（非模块级）**：同 `bindings.ts` 章——`Desktop.GeneratedBindings` 的 `entry = "none"` + `api = none`，左侧写源文件路径（`bindings.zod.ts`），**MUST NOT 出模块级章节**；`bindings.zod.check.ts` 是编译期自检桩（零断言、零测试框架，判据是「能编译」），不是测试单元（见 `## 不可测试项 8`）。

**测试面**：同 `bindings.ts` 章（无契约面 ⇒ 按 `design.md` 修改文件表 / AC-8 描述的 zod 生成面：`SessionToolInfoSchema` + `resultSchemas` 表项；不读生成物取数）。

<!-- 该模块无有效契约（`GeneratedBindings.schema.json` 不在盘，`api = none`）且 design.md 未声明公共 API 变更；测试面退文件公开导出（design.md 修改文件表 / AC-8 的 zod 生成面描述），不读生成物取数。 -->

#### 待测功能

- `SessionToolInfoSchema`（`design.md` 修改文件表）：`z.strictObject`，三 getter `name`（`z.string()`）/ `description`（`z.string()`）/ `parameters`（`z.unknown()`）
- `resultSchemas` 尾部表项（`design.md` 修改文件表）：`get "sessionToolSurface"() { return z.array(z.lazy(() => SessionToolInfoSchema)); }`；`argsSchemas` 表项（`root` / `sessionId` 两 `z.string()`）；`channelArgs` 表项为空对象
- zod 产物纪律（既有守卫回归）：不 `import` `bindings.ts`；零 `z.infer` / `z.object(` / `.refine(` / `.default(` 禁用片段；`degraded(` 恰 7 处不变；`bindings.zod.check.ts` 零改动（编译期自检桩）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `SessionToolInfoSchema` | 正向 | `zod_section(&zod, "SessionToolInfoSchema")` 含 `z.strictObject({` 与三 getter：`get name() { return z.string(); }`、`get description() { return z.string(); }`、`get parameters() { return z.unknown(); }`；`SessionToolInfoSchema` 定义恰一处 | 单点 |
| `resultSchemas` / `argsSchemas` 表项 | 正向 | `resultSchemas` 尾部 getter 逐字 `get "sessionToolSurface"() { return z.array(z.lazy(() => SessionToolInfoSchema)); }`；`argsSchemas` 表项形参键序 `[root, sessionId]` 均为 `z.string()`；`channelArgs` 表项为空对象；`z.infer` 面等价由 `ipc-contract.test.ts` 的 `ResultMismatchKeys` 断言承接 | 单点 |
| 篡改恢复 / 纪律 / 幂等 | 异常 | 三种篡改（删 `get "sessionToolSurface"` / 把 `parameters` 改 `z.string()` / 把 `z.array(z.lazy(...))` 改为 `z.lazy(...)`）→ 断言抓且指认；unwind 后重导出恢复；连续两次导出 zod 产物逐字节相等；zod 产物不 `import` `bindings.ts`、零禁用片段；`degraded(` 恰 7 处；`bindings.zod.check.ts` 零改动 | 参数化（3 形态） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（生成物守卫） | 真实 `export_bindings()` + `authoritative_zod_snapshot()` 读盘 + OS 文件锁串行 + `RestoreOnDrop` 恢复 | `SessionToolInfoSchema` / 表项 / 篡改恢复行 |
| 无 mock（类型契约面） | `ipc-contract.test.ts` 真实 import `bindings.zod.ts` 三表（不 mock zod），仅类型断言与表项观测 | `resultSchemas` / `argsSchemas` 行 |

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`（改：新增 `tool_surface` 自由函数，紧跟 `assemble_injections` 之后；`assemble_injections` / `injected` / `archi_matrix` / `model_write_lock` / `ComposedTurn` 逐字不动） | `tool_surface` 全部正向 / 异常 / 边界行（单源正路径、四臂+兜底、畸形 `source_ref`、`Err` 直透、源码自证、prompt 空串、decision、保真度边界、空值怪值、幂等、项序、类型） + `assemble_injections` 零改动回归锚行 | `design.md` 修改文件表 `compose.rs` 行 + DD2（同模块 `assemble_injections` 私有可达、`mount::definitions` `pub(crate)` 可达）；公开面（`tool_surface`）就在测试面内，直接承载用例 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（改：`pub use compose::{compose_turn, tool_surface, ComposedTurn};` 再导出一行；`#[cfg(test)] mod lib_test;` 既有） | `tool_surface` crate 根再导出 + 既有导出零丢失行（`lib_test.rs` 签名锚定 + 源码自证 `pub use` 行） | `design.md` 修改文件表 `lib.rs` 行（沿 `compose_turn` 同址再导出） |
| `Backend.Core.Agent` | `packages/desktop/src-tauri/crates/core/agent/src/session.rs`（改：`SessionPreambleInfo` 之后、`SessionSummary` 之前追加 `SessionToolInfo` 三字段 DSL；其余结构逐字不动） | `SessionToolInfo` 线名与三字段、线名不改写、必填缺失、多余字段、字符串字段边界、`parameters` 不透明 JSON、派生链与形态 + 契约面 `new_session_id` / `SessionProvenance` / `SessionRow` / `TurnSummary` / `SessionStats` / `SessionPreambleInfo` / `SessionSummary` / `SessionPage` 回归行 + `SessionSummary` 等字段面零变更回归行 | `design.md` 修改文件表 `session.rs` 行 + DD5（类型定义在测试面内，直接承载用例；`lib.rs` 根导出同源） |
| `Backend.Core.Agent` | `packages/desktop/src-tauri/crates/core/agent/src/lib.rs`（改：`pub use session::{…}` 名单在 `SessionSummary` 与 `TurnSummary` 之间插入 `SessionToolInfo`） | `SessionToolInfo` 根再导出 + 既有根导出零丢失两行（`lib_test.rs` 构造 / 同一性 / 名次 + `_session_word_shapes` 元组补名）；其余 19 类型 / `new_session_id` 根可达由既有根面快照复跑承接 | `design.md` 修改文件表 `lib.rs` 行 + `desktop-agent-execution` Module Contract（显式 re-export 名单，漏登记则壳 / specta 取不到） |
| `Backend.Core.Agent` | `packages/desktop/src-tauri/crates/core/agent/src/lib.i.rs`（**生成物**，改：经 `archi_contract(action = "generate")` 重生成，`SessionPreambleInfo` 与 `SessionSummary` 之间新增 `pub struct SessionToolInfo` 契约见证；其余 19 类型与 `NewSessionId` 签名见证零 diff；MUST NOT 手改） | 契约面 `SessionToolInfo` 源码自证行 + 20 具名类型 / `new_session_id` op 契约回归行对拍；生成物与接口定义同批一致由收口相位 `archi_check` 的 `artifacts` 核（生成物不入测试面取数、不单列用例） | `design.md` 修改文件表 `lib.i.rs` 行 + DD11（契约资产恰一处写入 `Agent.schema.json`，其生成物同批刷新、幂等、MUST NOT 手改） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/exec/mod.rs`（改：`use ::agent::{…}` 名单插入 `SessionToolInfo`；紧随 `session_detail` 三件套新增 `session_tool_surface` 三件套） | 命令行为 / 边界 / 异常 9 行（正常单查、blank root、查无会话、跨 root 隔离、provenance 与空串 prompt、幂等、只读零副作用、首 poll Pending、`_inner` 路径单点、签名与出线类型） | `design.md` 修改文件表 `commands/exec/mod.rs` 行 + DD3 / DD4（公开面 `session_tool_surface` 在测试面内，直接承载用例；`_with` / `_inner` 经同模块测试缝可达） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/mod.rs`（改：`all_commands!` 末尾追加 `$crate::commands::exec::session_tool_surface,`，`get_change_test_report,` 之后一行） | `all_commands!` 单一登记面尾锚行（`lib_test.rs` 源码自证）+ `bindings/mod_test.rs` 命令名清单 / 尾部追加序守卫行（清单镜像 +1、末条随动） | `design.md` 修改文件表 `commands/mod.rs` 行 + DD6（尾部追加、既有条目零位移；`main.rs` 与 `bindings/mod.rs` 零手改） |
| `Backend.Shell` | `packages/desktop/src-tauri/src/lib.rs`（改：尾部 `#[cfg(test)] mod lib_test;` 挂载行；`pub mod` 五项与出口面逐字不动） | `壳层入口出口面` 行（源码自证五 `pub mod` 与挂载行同判；`crate::commands::exec::session_tool_surface` 路径可达） | 落点派生（过程 5：`lib.rs → lib_test.rs`）；测试接线，产品面零行为 |

> **不登记**：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/{mount.rs,loop.rs,policy.rs,web_search.rs}`、`crates/core/agent/src/{port.rs,event.rs,kernel.rs,runner.rs}`、`crates/infra/store/**`、`src-tauri/src/commands/exec/agent.rs`、`src-tauri/src/main.rs`、`src-tauri/src/bindings/{mod.rs,zod.rs}`、`packages/desktop/src/lib/ipc.ts`、`packages/desktop/src/components/agent/index.tsx`——均为「不要修改（实现期红线）」的**零改动**文件（`design.md` 明列），保留其既有测试即可；7 个禁止修改模块（`Desktop.Components.Agent.SessionPanel` / `Desktop.Views.Architecture` / `Desktop.Views.Changes.Agent` / `Desktop.Views.Config` / `Desktop.Views.Explores` / `Desktop.Views.AgentDebug` / `Backend.Core.Workflow`，含 5 处注入形态宿主与三处来源 hook / `use-explore-session`）零 diff 由收口相位 `git diff` 核对（见 `## 不可测试项 6`）；`### 无归属` 的 `packages/desktop/package.json` 是版本行文件读数（`## 不可测试项 7`）；`Desktop` 的 `hooks/use-agent-session.ts`、`Desktop.Components.Agent.AgentSessionView` 的 `agent-session-view.tsx` 与 `Desktop.GeneratedBindings` 的 `bindings.ts` / `bindings.zod.ts` 已各自是文件级章节的左侧（不属内部文件）；`### 无归属` 的 `Agent.schema.json` 是契约资产（非源码文件、非内部文件），其 `SessionToolInfo` 条目由 `Backend.Core.Agent` 章契约面覆盖。

---

## 不可测试项

1. **`Backend.Infra.AgentRuntime` 无接口定义 / 无模块文档（契约资产缺口）**：接口定义不在盘（`assets.interface.present = false`；`archi_detail` 的 `api.status = none`，`AgentRuntime.schema.json` 与 `AgentRuntime.md` 均不在盘，既有 `schemaMissing` / `docMissing` 债；可核验原因 = 接口定义文件不在盘，非留白、非缺漏）。`design.md` DD11 明写本变更不补写该元素的整面接口定义（`tool_surface` 属 crate 导出函数，导出面登记在 `desktop-agent-execution` 的 `## Module Contract`）⇒ `tool_surface` 无 `.schema.json` 契约承载，测试面退回 `design.md`「公共函数 / API」表（`tool_surface` 一行）+ 变更清单 / spec 场景。验收标准 AC-1–AC-5 不要求接口协议落盘（要求的是行为与单源结构）⇒ 该缺失不阻塞本模块用例；接口真值归后续 api / doc 相位，MUST NOT 在本相位补写。
2. **`Backend.Shell` 无接口定义 / 无模块文档（接口定义不在盘）**：接口定义不在盘（`assets.interface.present = false`；`archi_detail` 的 `api.status = none`，`Shell.schema.json` 与 `Shell.md` 均不在盘，既有 `schemaMissing` 债；可核验原因 = 接口定义文件不在盘）。`design.md` 明写命令出线面登记在两能力 spec 的 `## Module Contract`、不补写整面接口定义。测试面退回 `design.md`「公共函数 / API」表 `session_tool_surface` + 修改文件表（`session_tool_surface_with` / `session_tool_surface_inner` / `all_commands!`）+ `desktop-agent-execution` 场景。缺口如实登记，不以「由检查工具承接」转交；接口真值归后续 api 相位。
3. **`Desktop` 入口未声明 + 无接口定义（被迫降级，记「建议补入口」）**：`resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空（模型 `entry` 缺省，MUST NOT 编造入口）；`Desktop.schema.json` / `Desktop.md` 不在盘（`assets.interface.present = false`，既有 `schemaMissing` / `docMissing` 债）；`design.md` DD12 明写本相位不补写整面接口定义（`UseAgentSessionState.root` 与 `useAgentSession` 的契约面登记在 `desktop-agent-chat-infra` 的 `## Module Contract`；`hooks/use-agent-session.ts` 由 `Desktop` 根路径 `./packages/desktop/src/` 兜底认领）。⇒ 按过程 6 **文件级降级**为 `packages/desktop/src/hooks/use-agent-session.ts -> packages/desktop/src/hooks/use-agent-session.test.ts`（+ 两处 `UseAgentSessionState` 替身构造点），章节左侧写源文件路径，MUST NOT 出模块级章节；测试面退回 `design.md`「公共函数 / API」表 `useAgentSession` +「类型定义」表 `UseAgentSessionState` + 变更清单 / spec 场景。**建议补入口**——降级是合法状态、不是终态，本相位 MUST NOT 自行补模型声明（`entry` 由模型侧 / 后续 change 补）；接口真值归后续 api / doc 相位。
4. **`Desktop.Components.Agent.AgentSessionView` 入口未声明（被迫降级，记「建议补入口」）**：`resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空（模型未声明 `entry`）；`api.status = declared` 但 `AgentSessionView.schema.json` 留白（`$defs {}` + `properties {}`，无 op / 无类型）；`design.md` 明写「本模块零新增 / 修改导出」「`AgentSessionView.md` 不在本相位更新」。⇒ 按过程 6 **文件级降级**（章节左侧写源文件路径，MUST NOT 出模块级章节）；**建议补入口**——降级是合法状态、不是终态，本相位 MUST NOT 自行补模型声明（`entry` 由模型侧 / 后续 change 补）。
5. **`Desktop.GeneratedBindings` 无入口 / 无契约面（文件级降级，记「建议补入口」）**：`entry = "none"`（模型显式无入口，`resolvedEntry.absence = "disabled"`）+ `api = none`（`GeneratedBindings.schema.json` 不在盘）；`design.md` DD11 明写「生成物是命令面投影，不是本批接口面」。按过程 6 降级为文件级两章（`bindings.ts` / `bindings.zod.ts`），左侧写生成文件路径；**建议补入口**（若模型侧选择补声明；现 `entry = "none"` 为模型显式值，本相位 MUST NOT 改写模型声明）。测试面按文件公开导出取 `design.md` 修改文件表 / AC-8 描述的生成面条目，**不读生成物取数**。
6. **AC-11 的范围 / 回归读数组（文件读数与执行门禁，不设测试单元）**：产品面 diff 限于「涉及模块」6 个模块声明面（`Desktop` 的 diff 仅 `hooks/use-agent-session.ts` 一处）+ 无归属版本行；7 个禁止修改模块（`Desktop.Components.Agent.SessionPanel` / `Desktop.Views.Architecture` / `Desktop.Views.Changes.Agent` / `Desktop.Views.Config` / `Desktop.Views.Explores` / `Desktop.Views.AgentDebug` / `Backend.Core.Workflow`，含 5 处注入形态宿主与三处来源 hook 源码）零 diff；注入面 / 转录 / `RunStarted.tools` / 模型拓扑零改动；`desktop-agent-chat-infra`「数据来源单一」条收窄为「仅覆盖系统提示词快照面」属规格文本；`pnpm -C packages/desktop run check`（实况三段：`server:check` → `bindings:export` → `client:check`，`api:check` 脚本不存在，见 `design.md` 事实校准 3）与 `vp test`、`cargo test --workspace` 全绿。这些由收口相位的 `git diff` / `git status` 与执行门禁核对；其中**有断言面**的部分（既有断言复跑、清单守卫随动、生成物零 diff、`UseAgentSessionState` 替身随动）已登记在各模块级 / 文件级章节，不在此重复。
7. **AC-12 版本交付（文件读数，无单测路径）**：`packages/desktop/package.json` `version` `0.7.82` → `0.7.83`（`design.md` `### 无归属` 行；全仓无「断言版本号」的测试约定）；`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随；`src-tauri/Cargo.toml` 的 crate 版本行不随动。归档时执行、由 `git diff` 核对。
8. **生成物自检桩与零手改禁令**：`packages/desktop/src/types/generated/bindings.zod.check.ts` 是**编译期自检桩**（零断言、零测试框架，判据是「能编译」）⇒ 不是测试单元、零改动；`bindings.ts` / `bindings.zod.ts` 的 MUST NOT 手改由 `bindings/mod_test.rs` 既有「篡改产物 → 重导出恢复权威内容 / 连续两次导出逐字节一致」守卫承接（见 GeneratedBindings 两章用例表），不在本相位补「手改禁令」类新断言。`crates/core/agent/src/lib.i.rs` 是 `archi_contract(action = "generate")` 的生成物（契约见证，MUST NOT 手改；与 `Agent.schema.json` 的一致性由收口相位 `archi_check` 的 `artifacts` 差异核），不单列测试单元，已登记在 `## 间接覆盖`；`Agent.schema.json` 为本批唯一契约资产写入（已落盘且与 `design.md` 同名同形）。`Desktop.Components.Agent.AgentSessionView` 的 `AgentSessionView.md` 与 `AgentSessionView.schema.json`（留白）不在本相位更新；`Backend.Core.Agent` 的 `Agent.md`（7062 B）在盘且不在本相位更新。



