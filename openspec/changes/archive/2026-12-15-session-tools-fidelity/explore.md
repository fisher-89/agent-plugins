# 会话窗口的「工具面」原文可见性

workflow_type: requirement

## 0. 结论速览

系统提示词已有会话级冻结快照（`session_preamble` 行 + `SessionSummary.preamble` + `PreambleDrawer`）；
工具面**没有任何快照面**，只有转录里每轮一条 `RunStarted.tools: Vec<String>`（只有名字）。
本探索的落点：在会话元信息栏「系统提示词」旁再加一个「工具面」入口，**现算**出该会话的工具面三字段原文，
只读、懒取、不做快照。

| # | 议题 | 结论 |
|---|---|---|
| D1 | 时间性 | **现算**，不做会话级冻结 |
| D2 | 一致性 | **结构单源**：展示面与注入面调同一对函数（`assemble_injections` + `mount::definitions`），不另写推导、不另存一份、不与史实比对 |
| D3 | `prompt` 入参 | **传空串**：`definitions(injections, "")`。5 个来源臂里 4 个零影响，只让 evaluator 少一个 `items[].id.enum`；抽屉措辞注明 |
| D4 | 出线 | **独立只读命令 + 打开抽屉时懒取**，不进 `SessionSummary`（全文 15–20KB，不该让清单 / 单查 / 回放背） |
| D5 | 措辞 | 抽屉名「工具面」，头行明示「按当前来源与当前版本推导」+ evaluator 的 enum 说明 |
| D6 | 落点 | 会话元信息栏，与「系统提示词」并排 |
| D7 | 按轮切换 | **不做**：D3 已把 prompt 这一维抽走，抽屉一份即可 |
| D8 | 呈现 | **一大坨 `pre`**：整份工具面拼成一段可选中 / 可复制的原文 |
| D9 | 线名 | 渲染 `{name, description, parameters}`（引擎抽象键名），**不按协议改名** |

---

## 1. 链路（谁决定 prompt、谁决定 tools）

```text
 assemble_injections(provenance)            ← 工具名清单 + 知识段唯一来源
 ├ explore → 9 名（无 write）+ ask=Generic
 ├ archi   → 7 内建 + 8 archi + ask=Generic
 ├ config  → 6 名（含 propose_config）+ ask=Generic
 ├ change  → 7 内建 + 矩阵勾选 archi + db×2 + ask=Flow [+ finish 档位]
 └ 其余     → tools=None（内建 7）+ ask=Generic
        │
        ▼
 ComposedTurn::begin
 ├ freeze_preamble = AGENT.md + 知识段        ← 会话首轮现算，此后逐字复用
 └ stamp_session_preamble(id, body)           → workspace 库 session_preamble 行（写一次）
        │
        ▼
 sdk/loop::run(turn)                          每轮一次
 ├ mounts = mount::definitions(&injections, &question)   ← 19 项静态清单按名过滤 + ask/finish 动态铸造
 ├ RunStarted { model, session_id, tools: Vec<String>, mcp: [] }  ← 落库、可重放、只有名字
 └ request.tools = mounts[].definition.clone()           ← rig ToolDefinition 三字段原文
        │
        ▼
 rig anthropic 适配：{ name, description, input_schema: parameters }
                    ＋ additional_params.tools（web_search provider 工具，追加其后）
```

**时间性相反是本题枢纽**：系统提示词会话级冻结，工具面逐轮现算。

---

## 2. 三层工具面真相

| 层 | 载体 | 时间性 | 内容 | 前端已有 |
|---|---|---|---|---|
| 史实·名字 | `RunStarted.tools`（`session_event` 落库，随转录全量回放） | 每轮 | 实际下发名（含 ask/finish，**不含** `web_search`） | ✅ `UseAgentSessionState.events` |
| 现算·全文 | `mount::definitions(injections, prompt)` | 当下 | `name` + `description` + `parameters` | ❌ 无 IPC |
| 冻结·系统文 | `session_preamble` 行 | 会话首轮 | `AGENT.md` + 知识段 | ✅ `SessionSummary.preamble` |

**没有任何一层的工具全文是历史真值** ⇒ 只能现算；现算与史实可能不同（见 §3.4）。

---

## 3. 事实依据

### 3.1 tools 恒在请求的静态前缀，不进消息流

```text
 请求体（top-level）
 ├─ tools      ← 静态前缀第一段：固定槽位，永不进 messages
 ├─ system     ← 静态前缀第二段：会话快照正文
 └─ messages   ← 唯一增长的部分
```

- rig 的 `static_prefix_cache_ttl` doc 原文即 "TTL for the static prefix (**tools + system**)"（anthropic `completion.rs:2108`）。
- 本仓 anthropic 臂经 `with_prompt_cache` 开 `automatic_caching`（手动断点明确不启用，`runner_test.rs:1133`），
  断点随对话前进，但 tools / system 恒在断点之前。
- **每轮重算 ≠ 位置变化**：同轮内 `mounts` 只算一次（`loop::run` 顶部，在 `'continuation` / `'attempt` 两层循环之外）
  ⇒ pause_turn 续跑、流重试重发、steer 后的下一请求，用的都是**逐字同一份** tools；跨轮才重算。
- 例外请求：L3 摘要（`compact::summarize`）`tools: Vec::new()`——那一发模型看到零工具，不属对话轮。

### 3.2 原文形状

`rig::completion::ToolDefinition { name, description, parameters }` → provider 侧
`{ name, description, input_schema }`（rig 0.43 `let input_schema = tool.parameters;` 直搬，不改写不裁剪）。
可达上限 = 按 dispatch 序列出三字段原文；`parameters` 是手写 JSON Schema（非类型反推）。

体量：`mount.rs` 定义字面量约 28KB 源码，实际下发量级 **15–20KB**（`archi_detail` 类单条描述就 ~2KB）。

### 3.3 各臂下发面（当前代码为真值）

```text
下发名集合 = f(来源臂名字清单, ask 位, finish 位, 矩阵勾选)   ← 全在 assemble_injections
     ＋ web_search                                          ← 走 additional_params，永不进名单
```

| 来源 / 相位角色 | 当前代码下发 |
|---|---|
| `explore` | 10：read grep glob ls edit bash create_explore_note db_tables db_query ask_user_question |
| `archi` | 16：7 内建 + archi_detail / search / resolve / trace / check / element / relation / contract + ask_user_question |
| `config` | 7：read grep glob ls bash propose_config ask_user_question |
| `change` / proposal·executor | 16：7 + detail/search/resolve/check/element/relation + db×2 + ask |
| `change` / dev-design·code-analyze·executor | 18：7 + 全部 8 archi + db×2 + ask |
| `change` / dev-design·code-analyze·evaluator | 14：7 + detail/search/resolve + db×2 + ask + finish_step |
| `change` / test-design·executor | 13：7 + search/detail/resolve + db×2 + ask |
| `change` / implement·executor | 13：7 + detail/resolve/check + db×2 + ask |
| `change` / code-review·acceptance·evaluator | 13：7 + detail/resolve + db×2 + ask + finish_step |
| `change` / decision 等其余 role | 11：7 + db×2 + ask + finish_step（矩阵零 archi） |
| `debug` 等其余来源 | 8：7 内建 + ask_user_question |

**顺序恒为 registry 序**，与注入清单里写的次序无关——实证：archi 臂源码 push 顺序是
`…check, contract, element, relation`，而库内实际下发为 `…check, element, relation, contract`。

库内历史样本（工具重建前的会话）会出现旧名与缺项（如 PascalCase `AskUserQuestion`、
archi 只有 5 个只读、debug 缺 ask），工具重建后的新会话重新对齐（样本 16 项逐名同序）。
这正是「现算而非冻结」的现实依据。

### 3.4 prompt 只影响一个工具的一小块

- 只有 `FinishSpec::EvaluatorChecklist` 吃 `prompt`；`Decision` 分支完全不吃（`finish.rs:96`）。
- 唯一受影响字段：`items[].id.enum`（`finish.rs:58-64`）。ID 形如 `C1` / `CA8` / `T8`（`checklist.rs:7`），
  每项约 8–10 字节，K=10 约 100 字节（<300B）。
- 语义影响远大于体量：有 enum = schema 锁死合法 ID；无 enum = 模型可瞎编（事后校验才拒）。
- flow 的 `step_evaluator` 每步都以 `evaluator_prompt(&evaluator.prompt)` 发问（`walker.rs:1888`），
  **实际每轮都带 `## Check List`** ⇒ 真实下发每轮都有 enum。
- 传空串的差异方向是**展示比实际宽松**（少 100 字节约束），不是"展示不存在的形态"；
  schema 仍合法（`finish.rs` 明写"ID 集为空时省略 enum 键——空数组是非法 JSON Schema 形态"）。

---

## 4. 保真度边界（要认账的 5 条）

1. **`web_search` 不在名单里**：走 `additional_params.tools`（provider 内建），模型看得到但 `RunStarted.tools` 没有。
2. **`finish_step` 的 enum 依 prompt 展开**：本方案不展开，抽屉须注明（仅 evaluator）。
3. **可见 ≠ 可执行**：`policy::allows(permission_mode, tier)` 在执行时才拒（`Default` 档拒 write / execute），
   `definitions()` 照样下发。
4. **MCP 恒空**：`RunStarted.mcp_servers` 恒 `[]`，除 provider tool 外无第二条工具来源。
5. **顺序是 registry 序**：`definitions` 用 `registry().iter().filter(...)` ⇒ 下发序 = 十九项清单序，注入清单写的顺序不影响。

---

## 5. 抽屉形态

```text
[系统提示词] [工具面]                        ← SessionMeta 里并排两个入口
┌ 工具面（按当前来源与当前版本推导）───────────────────────────┐
│ 来源 change/dev-design/executor · 18 项 · 约 14 KB           │
│ 清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）│
│ 字段名沿用引擎抽象：parameters（anthropic 线名 input_schema） │
│ ┌────────────────────────────────────────────────────────┐ │
│ │ [ { "name": "read", "description": "…", "parameters": {…} }, … ] │
│ └────────────────────────────────────────────────────────┘ │
└────────────────────────────────────────────────────────────┘
```

渲染：`<pre className="m-0 font-mono text-[12px] whitespace-pre-wrap wrap-break-word select-text">`
（沿 `PreambleDrawer` 同款；`whitespace-pre-wrap` 便于读中文长描述，不影响复制内容）；
外层 `max-h-[60vh] overflow-auto`。体量数字（`N 项 · 约 M KB`）前端用 `TextEncoder` 现算。

D9 的理由：`SessionConfigSnapshot` 不记协议（`model.rs:443`），拿协议要跨库 join 到全局实例，
而 store 明写「MUST NOT 引申为跨库 join」⇒ 按协议改名即第二份推导，违 D2。

---

## 6. 落地清单

1. `crates/infra/agent/src/compose.rs`：新增 `pub fn tool_surface(provenance, prompt) -> Result<Vec<…>, String>`，
   实现体内**只**调 `assemble_injections` + `mount::definitions`；`crates/infra/agent/src/lib.rs` 加导出。
2. DTO：`crates/core/agent/src/session.rs` 加 `SessionToolInfo { name, description, parameters: serde_json::Value }`
   （与 `SessionPreambleInfo` 同族；`parameters` 为不透明 JSON，与 `config_snapshot: Value` 同款）。
3. 命令：`src-tauri/src/commands/exec/mod.rs` 加 `session_tool_surface`（blank root 守卫 → 空、`store_task` 落阻塞池、
   Err 直透——沿 `session_detail` 同型三件套）+ `src/commands/mod.rs` 的 `all_commands!` 一行。
4. 生成物：`pnpm run bindings:export` 重生成 `bindings.ts` / `bindings.zod.ts`；前端 `ipc` 是 `commands` 的 Proxy
   ⇒ 零手改（`ipc-contract.test.ts` 是形状泛化断言，不硬编码命令清单）。
5. 前端：`agent-session-view.tsx` 的 `SessionMeta` 加第二个入口 + 私有 `ToolSurfaceDrawer`；
   抽屉内每项渲染 `name` / `description` 原文 / `parameters`（`JSON.stringify(…, null, 2)`），等宽可选中。
6. 版本：`packages/desktop/package.json` patch +1（`tauri.conf.json` 跟随，`Cargo.toml` 不动）。
7. 测试锚：
   - 等价：`tool_surface` 投影 == `loop::run` 实发 `request.tools`（逐字节；扩 `loop_test.rs:3826` 同型断言）
   - 护栏：实现体内只出现那两个函数名（grep 型断言，`compose_test.rs` 有先例）
   - 命令面：blank root → 空 / 查无会话 → Err 透传 / 跨 root 隔离
   - 前端：抽屉打开才 invoke（零取数纪律）；无会话不渲染

---

## 7. 启动前基线核查（2026-12，针对 HEAD 0.7.81）

### 7.1 结论：可以启动变更

全部技术前提在当前代码上复核成立，无一条需要返工；笔记里被代码演进影响的具体读数已就地更新（§3.2 / §3.3）。
基线已干净（工作区零改动），可直接开变更。写 delta 时须处理 §7.3 / §7.4 两处规格面事项。

### 7.2 事实复核

| 前提 | 结论 |
|---|---|
| `mount::definitions(injections, prompt)` 签名与职责 | ✓ 不变；仍是唯一挂载入口，`ask` / `finish` 两位独立追加 |
| `assemble_injections` 四臂 + 兜底结构 | ✓ 不变；仅内部名字清单随 archi 工具重建而换 |
| 19 项静态清单 | ✓ 项数不变（archi 仍 8 个，只是全部换名） |
| `RunStarted.tools` 只带名字、落库、可回放 | ✓ 不变 |
| `loop::run` 每轮算一次 mounts、轮内逐字复用 | ✓ 不变 |
| `SessionSummary` 无工具面字段 | ✓ 仍只有 `preamble`，`session_detail` 出线面不受影响 |
| 前端 `PreambleDrawer` / `session-meta-preamble` | ✓ 结构不变，可同款并排加第二个入口 |
| `agent-adapter` 产 `data-run-started` | ✓ 不变（model / sessionId / tools / mcpServers 全带） |
| `preamble.rs::freeze` 两段合成 | ✓ 与代码一致（见 §7.3-② 的 spec 分歧） |
| 是否存在并行的工具面展示能力 | ✓ 无：全仓「工具面」均指**注入**语义，无展示面 spec / 变更 |

被代码演进改变的：**archi 八工具整体换名**（`archi_detail` / `search` / `resolve` / `trace` / `check` /
`element` / `relation` / `contract`，旧 `archi_module` / `api` / `drift` / `scaffold` / `generate` 已零引用），
`archi_matrix` 的相位勾选随之全改（§3.3 已按新矩阵重列）。

### 7.3 既有 spec 回退（与本变更无因果关系，但会撞上）

`desktop-agent-execution/spec.md` 有 **11 处「指引常量」要求快照正文追加固定段**，而代码已退役该常量：

```text
0a50ebbdbf8b  retire GUIDANCE，主 spec 正确改为「指引常量已退役」
      ↓
c26234af7e47  archive: archi-agent-context-review  → 该段被覆盖回旧措辞
```

两条含义：本变更若引用快照正文的段数描述，必须按**代码**（两段：知识 + `AGENT.md` 段）而非该 spec；
且本变更对主 spec 的手改同样可能在将来归档时被覆盖 ⇒ 必须走 `openspec/changes/` 的 delta 流程，不直接改主 spec。

### 7.4 与 `desktop-agent-chat-infra` 既有约束的偏离（须在 delta 中显式说明）

**约束原文**（`desktop-agent-chat-infra`「会话系统提示词快照的只读可见面」之「数据来源单一」条）：

> 内容 SHALL 全部取自 `SessionSummary.preamble`（随 `session_detail` 已到手）——**零新增 IPC 调用、
> 零轮询、零订阅、零文件读取**；内聚与否由本组件自持开合态（不新增 `SessionPanelState` 字段、
> 不改三处来源 hook 的状态面）。

该条是**为系统提示词快照量身写下的**，其成立前提是「快照体量小（≤32KB 截断、通常几 KB）、
随单查返回不吃亏」。本变更的工具面抽屉与之并列放在同一元信息行，但前提不成立：

| 维度 | 系统提示词快照 | 工具面 |
|---|---|---|
| 体量 | 几 KB（`AGENT.md` 通常 <10KB，32KB 封顶） | **15–20KB**（19 项中文长描述 + JSON Schema） |
| 是否随 `session_detail` 返回 | 是（`SessionSummary.preamble`） | 否 |
| 若并入 `session_detail` 的代价 | 可接受 | 会话清单 / 单查 / 每次转录回放全都要背 20KB，且转录本身已全量返回无淘汰 |

**结论：有意偏离，改为「打开抽屉时懒取一次」。** delta spec 须写明三点：

1. 偏离的是「数据来源单一」条，不是「零写面」「不进对话流」「不预判文案规则」三条（这三条照旧适用）；
2. 偏离理由即上表（体量差一个数量级 + 出线路径放大），并明确 `SessionSummary` **不新增字段**；
3. 新增的命令是**只读、单次、无订阅**，仍需满足该条的实质意图：无轮询、无订阅、无文件读取、
   不触发会话发起 / 续轮 / 停止。

---

## 8. 剩余待裁决

**是否标注 tier / 可执行性**：`policy::allows` 在 `Default` 档会拒 write / execute，下发了 ≠ 可执行。
标了更诚实，但会给"原文"掺一层非原文信息。
