# desktop-agent-execution Delta

## ADDED Requirements

### Requirement: 会话工具面原文的现算投影（tool_surface）

会话工具面的**三字段原文**（`name` / `description` / `parameters`）SHALL 有一个只读、现算的投影出口，使展示面与注入面结构单源——不另写推导、不另存一份、不与史实（`RunStarted.tools`）比对：

- **单源两调**：投影函数 `tool_surface(provenance, prompt)` SHALL 落在 infra agent 的组合根（`crates/infra/agent/src/compose.rs`）并由 crate 导出（`lib.rs` 再导出，沿 `compose_turn` / `session_query` 同址）；实现体内 MUST ONLY 调用既有两个函数——`assemble_injections(provenance)`（四臂 + 兜底的名字清单与 `ask` / `finish` / `preamble` / `protect` / `before_done` 位）与 `mount::definitions(&injections, prompt)`（按 registry 序过滤 + `ask` / `finish` 两位独立追加）——且 MUST NOT 复制任何名字清单 / 追加分支 / 档位，MUST NOT 读写库或文件，MUST NOT 产生 `SessionInjections` 以外的持久物。
- **投影形状**：每项 SHALL 含且仅含 `name` / `description` / `parameters` 三字段（`rig::completion::ToolDefinition` 三字段原文，引擎抽象键名；`parameters` 为不透明 JSON，不裁剪、不改写、不按 provider 协议改名）；项序 = `definitions` 返回序（registry 序，与注入清单里写的次序无关）；项数 = 该 provenance 判定的实际下发面（含 `ask_user_question` / `finish_step` 两个动态位与矩阵勾选）。
- **装配错误直透**：装配层 `Err`（如注入面含挂载清单外工具名）SHALL 原样作为 `Err` 返回，MUST NOT 静默回退为空面。
- **prompt 位由调用方给**：投影自身 MUST NOT 推断 prompt；本变更的调用方（见「会话工具面单查面（session_tool_surface 命令）」）恒传空串——空串只让 evaluator 的 `finish_step` 少一个 `items[].id.enum`（`FinishSpec::Decision` 完全不吃 prompt；其余项零影响），投影仍为合法 JSON Schema；该差异方向是**展示比实际宽松**（实际每轮 evaluator 发问都带 `## Check List`，enum 在场），由呈现面措辞声明（见 `desktop-agent-chat-infra`「会话工具面原文的只读可见面」）。
- **保真度边界（显式认账，不修）**：① `web_search` 走 `additional_params` 的 provider 工具，MUST NOT 出现在投影（它本就不在 `definitions` 名单里）；② `finish_step` 的 `items[].id.enum` 不按 prompt 展开；③ 可见 ≠ 可执行——投影 MUST NOT 调 `policy::allows` 过滤或标注档位（`definitions()` 照常下发在 `Default` 档被拒的 write / execute 工具）；④ MCP 恒空，无第二条工具来源；⑤ 顺序恒 registry 序。
- **等价锚**：同一 `(provenance, prompt)` 下，投影逐项三字段 SHALL 与 `sdk/loop::run` 实际发出的 `request.tools` 逐字节相同（字段原文与次序）。
- **零改动面**：`assemble_injections`、`mount::definitions`、`sdk/loop.rs` 的请求组装、`RunStarted.tools` 上报与成员校验语义逐字不变（本能力只加一个只读投影出口）。

#### Scenario: 投影与实发逐字节等价

- **WHEN** 对同一 provenance（含 `explore` / `archi` / `config` / `change` 各 role 与 `debug`）与同一 prompt 分别取 `tool_surface` 投影与 `loop::run` 实际请求的 `request.tools`
- **THEN** 两者项数、次序与每项 `name` / `description` / `parameters` 三字段逐字节相同

#### Scenario: 动态两位与矩阵同源

- **WHEN** 以 `change/dev-design/executor`、`change/dev-design/evaluator` 与 `source="explore"` 三种 provenance 取投影
- **THEN** executor 投影含七内建 + 矩阵勾选的 archi 名 + `db_tables` / `db_query` + `ask_user_question`（`ask` 位 `Flow`）、无 `finish_step`；evaluator 投影另含 `finish_step`；explore 投影为九名（无 `write`）+ `ask_user_question`；项序为 registry 序而非注入清单书写序

#### Scenario: 实现体只调两函数

- **WHEN** 审查 `tool_surface` 实现体
- **THEN** 只调 `assemble_injections` 与 `mount::definitions`（含其结果映射）：无名字清单、无 `ask` / `finish` 追加分支、无档位、无落库 / 文件读取的第二份实现（机械可查）

#### Scenario: 装配错误直透

- **WHEN** 装配层对某注入面返回 `Err`（注入面含挂载清单外工具名）
- **THEN** 投影返回同一 `Err`，无静默空面

#### Scenario: prompt 空串的差异只在 evaluator enum

- **WHEN** 对 change 来源的 evaluator provenance 与 decision provenance 分别以空串与实际 prompt 取投影并比较
- **THEN** evaluator 两侧唯一差异为 `finish_step` 的 `parameters` 中 `items[].id.enum` 缺席（空串侧仍为合法 JSON Schema）；decision 两侧逐字节相同；其余项与其余字段逐字节相同

#### Scenario: 保真度边界不越界

- **WHEN** 审查投影（含 anthropic 协议开启 `web_search` 的会话与 `Default` 权限档语义）
- **THEN** 投影无 `web_search` 项、无 tier / 可执行性字段、不调用 `policy::allows`；`write` / `bash` 等项照常在场

### Requirement: 会话工具面单查面（session_tool_surface 命令）

会话工具面的出线面 SHALL 为**独立只读命令**（不进 `SessionSummary`、不进会话清单、不进 `session_detail`）：`session_tool_surface(root, session_id)`，命令体为薄包装（沿 `session_detail` 同型三件套：`store_task` 落阻塞池、blank root 守卫 → 空结果、`Err` 直透）；实现 SHALL 按 `root` 解析所属 workspace 库、按 `session_id` 查会话行取其 provenance（`source` / `source_ref`）、调 `tool_surface(provenance, "")`（**prompt 传空串**）、把各项映射为出线 DTO `SessionToolInfo { name, description, parameters }`（`specta::Type`，camelCase；`parameters` 为不透明 JSON，与 `config_snapshot` 同款）。约束：

- **单查语义**：查无该 session id SHALL 显式 `Err`（与 `session_detail` 同口径，MUST NOT 静默空列表）；blank root SHALL 返回空结果（不进入库解析链路）；跨 root 隔离（只读 `root` 所属库，workspace A 的调用看不到 B 的会话）。
- **只读、单次、无副作用**：命令体 MUST NOT 写库、MUST NOT 发起 / 续轮 / 补充说明 / 停止会话、MUST NOT 建立订阅或广播通知；同一入参重复调用 SHALL 返回逐字节相同的结果（现算、幂等）。
- **清单与单查零增载荷**：`SessionSummary` MUST NOT 新增字段；`agent_sessions` / `session_detail` 等命令的返回面与载荷因本命令零变化（15–20KB 级全文 MUST NOT 随会话清单 / 单查 / 转录回放返回）。
- **命令登记与绑定随动**：命令 SHALL 落在 `commands/exec/` 轨道并登记于 `all_commands!` 单一清单；新增命令与新增出线 DTO SHALL 在**同一 change** 内随动绑定生成与清单守卫（`bindings:export` 再生成；命令名清单 / 出线 DTO 清单 / 尾部追加序断言随动；生成物 MUST NOT 手改）。

#### Scenario: 只读单查返回三字段原文

- **WHEN** 对一条已存在会话 invoke `session_tool_surface(root, sessionId)`
- **THEN** 返回该会话 provenance 的现算投影（每项 `name` / `description` / `parameters` 三字段，与 `tool_surface(provenance, "")` 投影逐项逐字节一致）；不产生会话行 / 轮行 / 转录事件，不发起运行

#### Scenario: blank root 空结果

- **WHEN** 以空白 root invoke `session_tool_surface`
- **THEN** 返回空结果且不进入库解析链路（与 `session_detail` 同口径）

#### Scenario: 查无会话显式失败

- **WHEN** 以不存在的 session id invoke `session_tool_surface`
- **THEN** 返回显式 `Err`（与 `session_detail` 同口径），无静默空列表

#### Scenario: 跨 root 隔离

- **WHEN** 以 workspace A 的 root 与一条仅存在于 workspace B 库中的 session id invoke `session_tool_surface`
- **THEN** 返回 `Err`（查无此会话），不读取 B 的库

#### Scenario: 重复调用幂等且零副作用

- **WHEN** 以同一入参连续两次 invoke `session_tool_surface`
- **THEN** 两次返回逐字节相同；会话状态（转录 / 轮行 / 运行态）零变化、零订阅产生

#### Scenario: 清单与单查零增字段

- **WHEN** 本命令上线后 invoke `agent_sessions` 与 `session_detail`
- **THEN** 两返回项的 `SessionSummary` 字段面与改造前逐字一致（无工具面字段），载荷体量零增长

#### Scenario: 命令登记与绑定随动

- **WHEN** 新增 `session_tool_surface` 命令与 `SessionToolInfo` 出线类型后执行 `bindings:export` 与静态检查
- **THEN** 生成物含 `sessionToolSurface` typed 包装与 `SessionToolInfo` 类型、`bindings.zod.ts` 含对应表项；命令名清单 / 出线 DTO 清单 / 尾部追加序守卫在同 change 内随动；生成物零手改

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Infra.AgentRuntime`（`packages/desktop/src-tauri/crates/infra/agent/`） | 工具面现算投影的单源出口 | `compose::tool_surface(provenance, prompt)`：实现体内只调 `assemble_injections` 与 `mount::definitions`（不复制名字清单 / 追加分支 / 档位，不读写库与文件）；`lib.rs` 再导出（沿 `compose_turn` / `session_query` 同址）；`assemble_injections` / `mount::definitions` / `sdk/loop.rs` 请求组装逐字零改动 |
| `Backend.Core.Agent`（`packages/desktop/src-tauri/crates/core/agent/`） | 出线 DTO | 新增 `SessionToolInfo { name, description, parameters }`（`specta::Type`，camelCase；`parameters` 为不透明 JSON——与 `config_snapshot` 同款）；`SessionSummary` / `SessionRow` 字段面零变更 |
| `Backend.Shell`（`packages/desktop/src-tauri/src/`） | 只读单查命令 | `commands/exec/mod.rs` 新增 `session_tool_surface(app, root, session_id)`：`store_task` 落阻塞池、blank root → 空、查无会话 → `Err` 直透（沿 `session_detail` 同型三件套）；取会话 provenance → `tool_surface(provenance, "")`；`commands/mod.rs` 的 `all_commands!` 登记一行 |
| `Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/`） | 生成物投影 | 经 `bindings:export` 再生成：`sessionToolSurface` typed 包装 + `SessionToolInfo` 类型与 zod 表项；命令名清单 / 出线 DTO 清单 / 尾部追加序守卫同 change 随动；MUST NOT 手改 |

### Function: `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `tool_surface` | 新增：`(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<…>, String>`（结果元素与映射形态 design 定稿） | 单源投影：只调 `assemble_injections` + `mount::definitions`；每项 `name` / `description` / `parameters`；项序 = registry 序；装配 `Err` 直透 |
| `assemble_injections` | 零改动（仍私有） | 名字清单 + `ask` / `finish` / `preamble` / `protect` / `before_done` 位的装配单点 |
| `mount::definitions` | 零改动（`pub(crate)`） | registry 序过滤 + `ask`（先）/ `finish`（后）两条独立追加 |

### API: `packages/desktop/src-tauri/src/commands/exec/mod.rs`（新增命令）

| 命令 | 签名 | 描述 |
|---|---|---|
| `session_tool_surface` | `(app: AppHandle, root: String, session_id: String) -> Result<…, String>`（返回信封形态 design 定稿） | 薄包装：blank root → 空；按 id 查会话取 provenance；`tool_surface(provenance, "")`；映射 `SessionToolInfo` 列表；`Err` 直透 |

### Function: `packages/desktop/src-tauri/crates/core/agent/src/session.rs`（扩）

| 项 | 签名 / 形态 | 描述 |
|---|---|---|
| `SessionToolInfo` | `{ name: String, description: String, parameters: serde_json::Value }`（`specta::Type`，camelCase） | 工具面单查面的出线项：三字段原文；`parameters` 不透明 JSON；`SessionSummary` 零变更 |
