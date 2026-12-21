## MODIFIED Requirements

### Requirement: archi_resolve 只读工具的坐标契约

SDK 引擎 SHALL 提供专用只读工具 `archi_resolve`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**坐标**（手上是文件 / 目录 / 元素集合，要问「这块涉及哪些元素、三份资产在不在盘、缺什么、资产文件在哪、邻居汇总组是谁」）：

```jsonc
{ "name": "archi_resolve",
  "parameters": {
    "files":        "可选。repo 相对源文件路径（≤200 条）",
    "dirs":         "可选。repo 相对目录（≤50 条；按目录路径本身做前缀比较，不展开成源文件）",
    "elements":     "可选。元素 FQN（≤100 个）",
    "includeFiles": "可选。附带每个元素拥有的源文件（每元素 ≤40 条，截断留痕）" } }
```

- **入参（三选一可组合）**：`files` / `dirs` / `elements` 至少给一个；三者全缺或给词汇外键 SHALL 显式 `Err` 并点名参数与合法形态（MUST NOT 返回全量、MUST NOT 静默退化）。
- **响应骨架**（每个键恒在场，字段不省略）：

  ```jsonc
  { "model":    { "elements": 54, "withPath": 48, "relations": 142 },
    "coverage": { "files": 2, "owned": 1, "unowned": 1, "excluded": 0, "elements": 1 },
    "matches":  [ { "file": "…/archi_tool.rs", "element": "Backend.Infra.AgentRuntime",
                    "via": "path", "matched": "…/crates/infra/agent/",
                    "exists": true, "source": true, "excluded": null, "containsElements": 0 },
                  { "file": "…/new/feature.ts", "element": null, "via": null, "matched": null,
                    "exists": true, "source": true, "excluded": null, "containsElements": 0 } ],
    "elements": [ { "fqn": "…", "kind": "package", "summary": "…",
                    "modelFile": "…", "modelLine": 10, "path": ["…"],
                    "entry": { "path": "…", "absence": null, "problem": null },
                    "children": [], "descendants": 0,
                    "assets": { "applicable": true,
                                "doc":       { "path": "…", "present": true },
                                "schema":    { "path": "…", "present": true },
                                "generated": { "path": "…", "present": true } },
                    "gaps": [],
                    "neighbors": { "dependsOn": [ { "target": "…", "description": "…" } ],
                                   "dependedBy": [], "truncated": false },
                    "files": null } ],
    "assetFiles": { "model": [], "doc": [], "schema": [], "generated": [] },
    "gaps": { "unowned": [], "paths": [], "entries": [], "docs": [], "schemas": [], "generated": [] },
    "region": { "query": [], "equal": [], "inside": [], "partial": [], "containing": [], "truncated": false } }
  ```

  - `matches` 每条 SHALL 是「一个输入文件」的归属事实：`element` 为命中的元素 FQN 或 `null`（无主）；`via` ∈ `path` / `generated` / `null`；`matched` 为命中的那条 `path` 条目；`exists` / `source` / `excluded` 为在盘、源码、豁免三事实；`containsElements` 为「该文件落在其 `path` 内」的元素个数。
  - `elements[]` 只对本次输入命中的元素出线（`files` / `dirs` 的归属结果 ∪ `elements` 入参，去重）；`assets.applicable = false` 表示该元素不承载契约资产（`composite` / 无 `path`），此时三段 `present` 恒 `false`。
  - `gaps` 六个数组 SHALL 是**事实数组**，每个成员为该缺口的元素 FQN 或（`unowned` 一项）文件路径：`unowned` 仅源码文件、`paths` 为 `package` / `module` 缺 `path`（`composite` 豁免）、`entries` 为 `entry` 未声明 / 形态非法 / 不在盘、`docs` / `schemas` 为资产缺口、`generated` 为「入口可用而生成物不在盘」。
  - **`neighbors` 走汇总组（本变更）**：`neighbors.dependsOn` / `dependedBy` SHALL 与 `subtree_rollup` 同源（整棵子树口径的汇总组，条目 `{ target, description }`；`dependedBy` 的 `target` 为来源方 FQN，`description` 为贡献子边拼接串）；`truncated` 与 `MAX_NEIGHBORS = 20` 切的是**组数**（每侧），不再是直接边条数。
- **`region` 段（仅 `dirs` 输入时非空）**：对每条归一后 `path` 条目 `p` 与查询目录 `Q` 分为四类——`equal`（`p == Q`）、`inside`（`Q` 覆盖 `p`）、`containing`（`p` 覆盖 `Q` 且 `p != Q`）、`partial`（元素的多条 `path` 同时含 `inside` 与 `disjoint`，逐条给 `insidePaths` / `outsidePaths`）。`containing` SHALL 与 `matches` **分开出线**：`containing` 元素不拥有查询区域里任何文件（最长前缀匹配的胜者是更深的元素），故它永不出现在 `matches` 里。
- **判据复用单点（MUST NOT 写第二份「什么算缺」）**：归属走 `OwnerIndex::owner_of`（`matches`）与既有 `module_roots` / `contains_count`（`region`）；资产在盘与 `entry` 三态走 `api::paths`（与 `apiFindings` 同源）；`path` 缺口走 `ElementKind` 的基数判据；范围包含走 `api::paths::range_covers`。
- **零解析、零扫代码**：本工具 MUST NOT 读 schema 内容、MUST NOT 读 doc 正文、MUST NOT 遍历目录树（`region` 是纯前缀比较）；`includeFiles` 才读元素 `path` 下源文件清单。
- **上限与截断单点**：`files ≤ 200` / `dirs ≤ 50` / `elements ≤ 100` / 每元素邻居（汇总组，每侧）≤ 20 / `includeFiles` 每元素 ≤ 40 / `region` 每类 ≤ 50；超限 SHALL 用 `truncated` + 计数位表达，MUST NOT 依赖 `tools::cap_result` 截断 JSON（截断的 JSON 是不可读形态）。
- **空模型合法**：`model.elements = 0` 时 SHALL 返回全部 `matches[].element = null` + `gaps.unowned`，`is_error` 为假——冷启动不是错误。
- **只出事实不出政策**：`gaps` 是事实数组，MUST NOT 出现「必须修 / 本相位不得修」一类相位政策位；哪个相位修由提示词决定。
- **模板不写盘、只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`），`write_protection` 零射程，MUST NOT 创建 / 覆盖 / 删除任何文件。
- **进出面（本变更换口径）**：响应类型 SHALL 由 `Backend.Core.Archi` 的接口定义拥有（`$defs` → 生成物 `crates/core/archi/src/lib.i.rs`，生成类型自带 `Serialize` / `specta::Type` 派生），手写侧只填值；MUST NOT 新增 IPC 命令（本变更命令面七条：`archi_relation` 退役、零新增命令）、MUST NOT 进 IPC 命令签名与 `bindings` 注册集——`Resolve*` 类型不进 `bindings`（绑定面随动见 `desktop-ipc-type-bindings`）。
- **描述面（`mount.rs`）SHALL 含四句**：① 「文件 / 目录 / 集合 → 元素」一次给全归属与资产在盘；② 无主文件是 `matches[].element = null`（模型缺口，不是错误）；③ `region` 回答「这个目录里有哪些模块」（含祖先与跨边界）；④ 只给事实、不给处置。描述措辞 SHALL 改 rollup 语义（`mount.rs` 与 `resolve.rs` 模块头同批，「一跳邻居」不得残留）。

#### Scenario: 文件一次给出归属与缺口

- **WHEN** 以 `files = ["packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs", "<新文件>"]` 调用 `archi_resolve`
- **THEN** `matches` 恰两条：前者 `element = "Backend.Infra.AgentRuntime"`、`via = "path"`、`matched` 为 `…/crates/infra/agent/`、`exists = true`；后者 `element = null`、`via = null` 并出现在 `gaps.unowned`；`coverage` 的 `owned` / `unowned` 与 `matches` 逐条对拍；响应内零 schema 正文、零文档正文

#### Scenario: 三资产缺口一次分类

- **WHEN** 对「有文档无 schema」「有 schema 无文档」「`entry` 未声明」「`entry` 可用但生成物不在盘」四类元素调用
- **THEN** 四者分别进 `gaps.docs` / `gaps.schemas` / `gaps.entries` / `gaps.generated`；`elements[].assets` 三段 `present` 与盘上事实逐项相等；`assets.applicable` 为假的元素三段恒 `false` 且不进任何 `gaps` 数组

#### Scenario: 目录查询四类与 containing 分离

- **WHEN** 以 `dirs = ["packages/desktop/src-tauri/crates/core"]` 与 `dirs = ["packages/desktop/src/components"]` 分别调用
- **THEN** 前者 `inside` 8 个 `Backend.Core.*`、`containing` 1 个（`Backend`）；后者 `inside` 15 个、`partial` 1 个（`Desktop.Shell`，`insidePaths` 2 条 / `outsidePaths` 3 条）、`containing` 1 个（`Desktop`）；`containing` 元素在 `matches` 内零命中（它不拥有查询目录里的任何文件）

#### Scenario: 空模型不是错误

- **WHEN** 在无任何模型元素的根上以 `files = [<任一源文件>]` 调用
- **THEN** `model.elements = 0`、`matches[].element = null`、`gaps.unowned` 含该文件，`is_error` 为假；`region` 四类全空而键在场

#### Scenario: 上限用 truncated 表达而非截断 JSON

- **WHEN** 一次传入超过 200 个文件或对含 60 个 `path` 条目的目录取 `region`
- **THEN** 响应仍是合法 JSON（`truncated = true` + 计数位在场），MUST NOT 出现 `cap_result` 的半截 JSON；**`elements` 超 100 同样按截断处置**（`coverage.truncated = true`，出线元素取前 100）——本工具的六处上限一律截断、零 `Err`，MUST NOT 把 `elements` 升格成错误

#### Scenario: 邻居汇总组与 MAX_NEIGHBORS 切组数

- **WHEN** 某元素有 21 个外部对端各贡献一组（每侧各 21 组），另有一组由 3 条子边贡献；对该元素调用 `archi_resolve`
- **THEN** `neighbors.dependsOn` 恰 20 组、`truncated = true`；多条子边贡献的只计 1 组（组内并集去重）；直接子元素关系（对端在子树 T 内）成为 `internal`、不计入组；组 `description` 为贡献子边拼接串；同元素 `archi_detail.dependsOn` 与 `archi_module.rollup.outgoing` 逐组同源

#### Scenario: 零写盘与绑定点数（resolve）

- **WHEN** 在任一相位调用 `archi_resolve`，并审查 `bindings.ts` / `bindings.zod.ts`、生成物与 IPC 命令清单
- **THEN** 调用前后架构域字节逐字不变（模型、契约资产、生成物）；`bindings` 内零 `Resolve*` 类型；IPC 命令清单七条（本变更 `archi_relation` 退役、零新增命令）；生成物内 `Resolve*` 类型只出现在本元素入口同级的 `lib.i.rs`（由 `archi_contract(generate)` 写出，MUST NOT 手改）

### Requirement: archi_trace 只读工具的拓扑契约

SDK 引擎 SHALL 提供专用只读工具 `archi_trace`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**拓扑**（链路 / 影响 / 层级）：

```jsonc
{ "name": "archi_trace",
  "parameters": {
    "action":    "必填，封闭四值：expand / path / subtree / edge",
    "element":   "expand / subtree 必填：元素 FQN",
    "from":      "path / edge 必填：起点 FQN",
    "to":        "path / edge 必填：终点 FQN",
    "direction": "可选。'in' | 'out' | 'both'（expand；缺省 both）/ 'out' | 'in'（path；缺省 out）",
    "depth":     "可选。1..3（expand；缺省 1）" } }
```

- **动作封闭**：`action` SHALL 只接受四值；词汇外值以 `is_error` 回灌并点名四个合法值；每个动作的必填入参缺失同样 `Err` 点名（MUST NOT 静默按缺省执行）。
- **`expand`**：从 `element` 出发按 `direction` 与 `depth` 做 BFS，输出

  ```jsonc
  { "action": "expand", "root": "…", "direction": "in", "depth": 2,
    "nodes": [ { "fqn": "…", "kind": "package", "summary": "…", "path": ["…"], "distance": 0 } ],
    "edges": [ { "from": "…", "to": "…", "description": "…", "apis": [], "types": ["…"] } ],
    "frontier": [ { "fqn": "…", "out": 7, "in": 2 } ],
    "counts": { "nodes": 2, "edges": 1, "frontier": 1 }, "truncated": false }
  ```

  节点 SHALL 带 `kind` / `summary` / `path`（使 agent 不必为每个邻居再调 `archi_detail`）；边 SHALL 带声明 `apis` / `types`；`frontier` SHALL 为「达到 `depth` 上限仍有未展开边」的节点 + 出入度数（收敛点）。上限 `nodes ≤ 120` / `edges ≤ 240`，超限置 `truncated = true`（MUST NOT 返回半截 JSON）。
- **`path`**：出 `from` → `to` 的最短依赖链（`nodes` / `edges` / `counts`）。找不到 SHALL 为 `found = false`（缺席是事实，不是 `Err`）；多解取 BFS 最短 + 邻接 FQN 序的确定性一条，MUST NOT 承诺唯一路径。
- **`subtree`**：出该元素的子树节点 + 三类边计数——`internal`（子树内边）/ `incoming`（子树外指向子树内）/ `outgoing`。这是层级容器（`composite`）唯一能回答影响面的形态：其直接出入边常为 0，聚合读数不为 0。切片成员与边 SHALL 由 `subtree_slice` 单点产出（与 IPC `slice` 同一实现，见 `desktop-archi-model`「子树邻域原语单点（subtree_slice / subtree_rollup）」）；节点 ≤ 120 / 边 ≤ 240 的上限与 `truncated` 留本层。
- **`edge`**：出元素对的边事实——`declared`（模型声明，**可为 `null`**）/ `used`（代码实际使用名）/ `usedNotDeclared` / `declaredNotUsed` / `nameBlind` / `occurrences[]` / `scannedFiles`。未声明 `(from, to)` 的元素对 SHALL 可查（`declared = null` 而 `used` 非空即「代码有依赖、模型未声明」）；`scannedFiles = 0` 是有效信号（该元素自身无源文件，应改用 `subtree` 或对子元素查）。两桶求差与命中点判断 SHALL 复用 `edge_facts` 单点（`relation_detail` 已随 IPC 命令退役，本函数保留），MUST NOT 另写一份对账。
- **`nameBlind` 必出线**：元素对含名字不可枚举的 import（Rust glob / TS namespace / `export *`）时 `nameBlind = true` 且 `declaredNotUsed` 留空——glob 可能满足任一导出名，该桶在事实上不可判；消费方 MUST NOT 把留空读成「声明没用」，也 MUST NOT 因两桶皆空而读成「无差异」。判定面对同一元素对抑制 `declared ∖ used` 并产 `globImport`，两面口径一致。
- **确定性**：BFS 邻接按 FQN 排序、边按 `(from, to)` 排序 ⇒ 同一输入连续两次调用逐字节相等（MUST NOT 跨调用缓存）。
- **零解析**：一次模型 load + 遍历，MUST NOT 读 schema 内容与 doc 正文（`edge` 的源文件扫描与 `edge_facts` 同成本）。
- **只读档位与进出面**：`ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`），零写盘；响应类型 SHALL 由 `Backend.Core.Archi` 的接口定义拥有（`$defs` → `lib.i.rs`），MUST NOT 新增 IPC 命令、MUST NOT 进 `bindings` 注册集。
- **描述面（`mount.rs`）SHALL 含四句**：① 四个动作各答一个问题（上下游 N 跳 / A 与 B 怎么连 / 这一层整体依赖谁 / 这条边真的存在吗）；② 节点已带 `kind` / `summary` / `path`，不必为邻居再调详情；③ `frontier` 是「是否继续展开」的收敛点；④ `edge` 对未声明的元素对同样可查。

#### Scenario: 两跳入向子图与 frontier

- **WHEN** 以 `action = "expand"`、`element = "Backend.Core.Archi"`、`direction = "in"`、`depth = 2` 调用
- **THEN** `nodes` 含 `distance = 0` 的根与 `distance ≤ 2` 的入向邻居，每节点带 `kind` / `summary` / `path`；`edges` 只含两端都在 `nodes` 内的边且逐条带 `apis` / `types`；`frontier` 列出达到上限仍有未展开边的节点及出入度数；`counts` 与三个数组长度对拍

#### Scenario: 子树聚合回答影响面

- **WHEN** 以 `action = "subtree"`、`element = "Backend.Core"` 调用
- **THEN** `nodes` 含 9 个元素（Core + 8 子元素）；边计数为 `internal = 9` / `incoming = 28` / `outgoing = 0`——`incoming` 非零而 `archi_detail("Backend.Core")` 的直接入边为 0（这正是本动作存在的理由）

#### Scenario: subtree 走同一 slice 且上限留 trace 层

- **WHEN** 对一个子树成员超过 120 的元素以 `action = "subtree"` 调用，并审查 `trace.rs` 与 IPC `slice` 的实现
- **THEN** `truncated = true` 且 `counts` 为真值（MUST NOT 返回半截 JSON）；切片成员与边由 `subtree_slice` 单点产出（与 `archi_module` 的 `slice` 同一实现，上限只留在 trace 层）

#### Scenario: 路径缺席不是错误

- **WHEN** 对两个无依赖链的元素对以 `action = "path"` 调用，再对同一对有链的元素对调用
- **THEN** 前者 `found = false` 且 `is_error` 为假、`nodes` / `edges` 为空数组；后者 `found = true` 且 `counts.nodes = counts.edges + 1`；两次调用逐字节可复现

#### Scenario: 未声明的元素对也能查边事实

- **WHEN** 以 `action = "edge"` 查询一个模型未声明、但代码确实 import 的元素对
- **THEN** `declared = null`、`used` 非空、`usedNotDeclared` 等于 `used` 全集、`occurrences` 给出 `file` / `line` / `specifier` / `typeOnly`；同一对在漂移报告（`archi_drift`）里的两桶逐名一致（同一 `edge_facts` 装配）

#### Scenario: 上限与确定性

- **WHEN** 对一个度数超过上限的元素以 `depth = 3` 展开，并连续调用两次
- **THEN** 两次响应逐字节相等；`truncated = true` 且 `counts` 为真值（MUST NOT 只给前 N 条而无标记）；`nodes` / `edges` 均不超 120 / 240

#### Scenario: 零写盘与绑定点数（trace）

- **WHEN** 在任一相位调用 `archi_trace`，并审查 `bindings.ts` / `bindings.zod.ts`、生成物与 IPC 命令清单
- **THEN** 调用前后架构域字节逐字不变；`bindings` 内零 `Trace*` 类型；IPC 命令清单七条（本变更 `archi_relation` 退役、零新增命令）；`Trace*` 类型只出现在本元素入口同级的 `lib.i.rs`

### Requirement: archi 工具面注入与 (phase, role) 矩阵

archi 专用工具的**下发面** SHALL 由 `agent-runtime` 组合根以**工具名字清单**表达（`SessionInjections.tools: Option<Vec<String>>`；`None` = 七内建全量），MUST NOT 依赖已退役的枚举式 toolset 概念。清单内每个名字 SHALL 经 `mount::lookup` 成员校验（未知名显式 `Err` 携名与来源，不静默滤过）；自由字符串工具名 MUST NOT 进执行面。

会话装配（`crates/infra/agent/src/compose.rs`）SHALL 按 `(source, phase, role)` 决定下发面：

| phase | role | `archi_detail` | `archi_search` | `archi_resolve` | `archi_trace` | `archi_check` | `archi_contract` | `archi_element` | `archi_relation` |
|---|---|---|---|---|---|---|---|---|---|
| `proposal` | executor | ✅ | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ | ✅ |
| `dev-design` | executor | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `dev-design` | evaluator | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `code-analyze` | executor | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `code-analyze` | evaluator | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `test-design` | executor | ✅ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `implement` | executor | ✅ | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ |
| `code-review` | evaluator | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `acceptance` | evaluator | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| 其余相位（initialize / test-gen / test-execution / archive 的 SpecSync 等） | 任意 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

- **`(proposal, executor)` 的两个撤格（本变更）**：`archi_contract` ❌——写权分工把接口定义与生成物归 dev-design / code-analyze（见 `desktop-phase-prompts`「桌面端特性适配」的拓扑 / 登记两段 handoff），本相位没有可起草 / 渲染的东西；接口面的键名摘要经 `archi_detail` 的 `assets.interface` 仍可见。`archi_trace` ❌——影响面分析不是本相位的职责，`archi_resolve` 的邻居汇总组足够支撑范围收敛。六个留格为 `detail` / `search` / `resolve` / `check` / `element` / `relation`（拓扑与登记预测都要写）。
- **`(proposal, executor)` 的 `archi_check` ✅（沿用上一轮，本变更改名为 `check`）**：该相位声明元素与边，而「声明未兑现」在 P3 家族下**有代码即 `error`**——检查点必须落在写权窗口内（窗口外的检查不是检查，是事后判罪）。不给它 `check` 等于让该债只能到 dev-design 的检查步才被发现，而那时改拓扑已越权。
- **`dev-design` / `code-analyze` 的 executor 格为全八名（五只读 + 两模型写 + 一契约产物写）**：这两个相位是**登记与接触面**的写权相位——`entry` 决定生成物落点（未声明 / `"none"` / 不在盘 ⇒ 该元素零产出）、FQN 是接口定义的路径根、`relation.apis` 的取值域是代码导出名；生成物渲染输入只有 schema，故 `archi_contract` 与 `ApiGenerate` 步同批在此闭合。evaluator 取 `archi_detail` + `archi_search` + `archi_resolve` 仅核对契约资产落盘与模型声明，零写面。
- **`archi_contract` 的可下发格恰两处**（`dev-design/executor`、`code-analyze/executor`）与 archi 来源臂：生成物的渲染输入只有 schema，而 schema 只在这两个相位写；`implement/executor` MUST NOT 下发（它持 `archi_check`，`artifacts` 非空即转告用户由架构页会话生成）。
- **`archi_trace` 的可下发格恰两处**（两处登记相位的 executor）与 archi 来源臂：多跳 / 子树聚合只在「分析本身就是职责」的相位给；evaluator 拿它做影响面分析即评估范围蔓延（C8 / CA2 的判据是「diff ⊆ 变更清单」而不是「影响面多大」）。
- **`archi_check` 的四格**：`proposal/executor`（声明元素与边）、`dev-design/executor`（写登记与契约）、`code-analyze/executor`（同 dev-design）、`implement/executor`（改代码 ⇒ 未声明依赖）。`code-review` / `acceptance` MUST NOT 下发（C1–C11 / AC 零判据引用 `artifacts`）。
- **`test-design/executor` 的 `archi_detail`**：契约在登记相位定死之后，「对着接口协议设计测试」需要 `assets.interface` 的 `ops` / `types` 键名；该格 SHALL 恰为 `[archi_search, archi_detail, archi_resolve]`，MUST NOT 追加其它 archi 工具。
- **不变量 `detail ⇒ resolve`（本变更新增）**：凡矩阵下发 `archi_detail` 的格与 archi 来源臂，SHALL 同时下发 `archi_resolve`——九个格全都持有文件坐标（`design.md` 变更清单 / `tasks.md` 文件路径 / `git diff --stat`），而 `archi_detail` 是纯 FQN 工具；「坐标 → FQN」是原语，不是可选功能。该不变量 SHALL 有遍历全部 `(phase, role)` 的机械断言（两方向只此一向，反向不成立）。
- **矩阵单源**：`(phase, role)` → archi 工具名清单的映射 SHALL 只在 `archi_matrix` 一处（未命中即零 archi 工具），MUST NOT 在别处再写一份同名映射。`dev-design` 与 `code-analyze` 的 executor / evaluator **各分两行**，MUST NOT 合并成一行后按 role 分支。
- **写权不变量**：矩阵下发**模型写工具**（`archi_element` / `archi_relation`）的 `(phase, role)` 集合 SHALL 与 `compose::model_write_lock` 判定为 `None`（不挂会话锁）的集合**逐格相等**（两条方向都设断言）。**`archi_contract` 不在该对拍集**：它是写工具但不写模型（只写两类生成物：入口同级 `.i.rs` / `.i.ts`）；它在矩阵里的两个格与「不挂锁」的集合不相等（`proposal` 与 `implement` 均无该工具）。
- **archi 来源臂**：`source = "archi"` 的会话 SHALL 装配为七内建全量 + **八个** archi 工具名 + `preamble = Some(<架构会话知识文本>)` + `before_done = Some(ArchiPreclose)`。该臂 SHALL 以 `source` 短路命中，MUST NOT 进入 `source_ref` 相位解析。该臂是「full 模式页内会话清理过期生成物」的**唯一通路**。
- **change 通用会话分支（单段 `source_ref`）**：`source = "change"` 且 `source_ref` 为**单段非空 change id**（不含 `/`、无首尾空白）的会话 SHALL 装配为七内建全量 + **八个** archi 工具名 + 两 DB 工具名 + `preamble = Some(<架构会话知识文本>)`、`ask = Some(Flow)`、`finish = None`、`before_done = None`；该分支不查 `(phase, role)` 矩阵，写权不挂锁（`model_write_lock` 返回 `None`）。落点语义：archi 工具与会话 `write` / `edit` 的执行根同为会话 cwd（change 详情面板即 worktree 执行根），读写模型与契约**只触及 worktree，不触及主仓基线**。
- `phase` / `role` SHALL 取自既有 provenance `source_ref` 定式 `{change_id}/{phase}/{role}/{attempt}`（不新增契约字段）；解析 SHALL 取尾三段的定式。单段 `source_ref` 为 change 通用会话分支（不与四段定式相交）。
- 解析不出该定式（畸形 / 短段 / 未知 phase）且非 change 通用会话分支 SHALL **fail-closed**：零 archi 工具。
- 相位矩阵 SHALL 只对 `source = "change"` 生效（archi 来源臂不查矩阵、恒八工具全开；change 通用会话分支走全八名、不查矩阵）。
- `source = "explore"` 臂的 **archi 面 SHALL 恒为空**（逐字沿用）；其余**非 change、非 config** 来源 SHALL 恒「七内建全量 + 零 archi 工具 + `ask = Generic`」的显式构造。
- **change 臂的知识段**：`source = "change"` 会话在 `model_write_lock(provenance) == None`（即三处写权相位与 change 通用会话分支）时 SHALL 注入**同一份**架构会话知识（单来源）；其余相位（含 `implement/executor`）SHALL 保持 `preamble = None`。判据 MUST NOT 另立一份矩阵命中判定。
- 矩阵只决定**下发面**，不决定 prompt 文本（prompt 侧见 `desktop-phase-prompts`）；`preamble` 位只由装配层按来源决定。

#### Scenario: 知识段与写权同源

- **WHEN** 分别以 `(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `(implement, executor)` / `(code-review, evaluator)` 发起 change 会话并审查 `preamble` 位
- **THEN** 前三者 `preamble` 为架构会话知识（与 archi 臂逐字相同）；后两者 `preamble` 为 `None`；五者的工具面仍按矩阵下发

#### Scenario: 知识降级不影响工具面

- **WHEN** 知识拼装失败（派生异常）后以 `(dev-design, executor)` 发起会话
- **THEN** `preamble = None`，会话照常发起、矩阵命中的工具面与 `before_done` 位不变

#### Scenario: 矩阵外零 archi 工具

- **WHEN** 以 `(test-gen, executor)` / `(test-execution, executor)` / `(archive, spec_sync)` / `(code-analyze, decision)` 发起会话
- **THEN** definitions 与 `RunStarted.tools` 均不含任何 archi 工具；该轮调用 archi 工具（含 `archi_contract`）按成员校验拒绝

#### Scenario: 畸形 source_ref fail-closed

- **WHEN** `source = "change"` 而 `source_ref` 缺失 / 段数不足 / phase 段不可识别
- **THEN** 装配结果为零 archi 工具（回落七内建全量）、`preamble = None`，MUST NOT 抛出装配错误、MUST NOT 给全量 archi 工具

#### Scenario: archi 来源全工具面加知识

- **WHEN** 以 `source = "archi"`（`source_ref = null`）发起会话并审查该轮请求组装
- **THEN** `tools` 位为七内建全量（含 `write`）另加**八个** archi 工具名（`detail` / `search` / `resolve` / `trace` / `check` / `contract` / `element` / `relation`）、`preamble` 为架构会话知识文本、`before_done` 为 `Some(ArchiPreclose)`；definitions 含八个 archi 定义且 `RunStarted.tools` 逐名一致

#### Scenario: change 通用会话全工具面加知识且不挂锁

- **WHEN** 以 `source = "change"`、`source_ref = <单段 change id>` 发起会话并审查该轮装配产物
- **THEN** `tools` 位为七内建全量 + 八个 archi 工具名 + `db_tables` / `db_query`、`preamble` 为同一份架构会话知识、`ask = Some(Flow)`、`finish = None`、`protect = None`、`before_done = None`；写入模型与契约的落点为会话 cwd（worktree 执行根），主仓基线不变

#### Scenario: archi 臂不因 source_ref 变形漂移

- **WHEN** 分别以 `source_ref = null`、`source_ref = "some-id"`、`source_ref = "a/b/c/1"` 发起 `source = "archi"` 会话
- **THEN** 三者装配结果完全相同（同一 archi 臂：八工具全开 + 七内建全量 + 知识 preamble）；MUST NOT 因 `source_ref` 形态触发相位解析或 fail-closed

#### Scenario: explore 与 debug 来源零 archi 工具

- **WHEN** 分别以 `source="explore"` 与 `source="debug"` 发起会话
- **THEN** explore 为 read / grep / glob / ls / edit / bash + `create_explore_note` + `db_tables` / `db_query`（只读 DB 工具两件，清单单源见 desktop-agent-db-tools），debug 为七内建（含 `write`）；两者均无 archi 工具、`preamble` 均为 `None`

#### Scenario: 逐相位矩阵命中（含 proposal 的两个撤格）

- **WHEN** 分别以 9 行矩阵的 `(phase, role)` 发起会话并审查该轮 definitions
- **THEN** 每行 definitions 中 archi 工具恰为矩阵勾选者（proposal 为 `detail` / `search` / `resolve` / `check` / `element` / `relation`；dev-design 与 code-analyze 执行为全八名、两者评估为 `detail` / `search` / `resolve`；test-design 为 `search` / `detail` / `resolve`；implement 为 `detail` / `resolve` / `check`；code-review 与 acceptance 为 `detail` / `resolve`），`RunStarted.tools` 与实际下发面逐名一致；proposal 轮零 `archi_contract` / 零 `archi_trace` 定义

#### Scenario: detail ⇒ resolve 不变量

- **WHEN** 遍历全部 `(phase, role)` 组合与 archi 来源臂，取每格的 archi 名字清单
- **THEN** 凡清单含 `archi_detail` 的格必含 `archi_resolve`（本仓为九格 + 臂全成立）；反向不成立（`resolve` 出现在含与不含 `detail` 的格上）——断言只断一个方向，MUST NOT 写成等价

#### Scenario: trace 只在两处登记相位

- **WHEN** 审查全部 `(phase, role)` 与 archi 来源臂的名字清单
- **THEN** `archi_trace` 恰出现在 `(dev-design, executor)` / `(code-analyze, executor)` 与 archi 臂；`(code-review, evaluator)` / `(acceptance, evaluator)` / `(proposal, executor)` 零命中

#### Scenario: 写工具与写权锁同集（对拍集不变）

- **WHEN** 遍历全部 `(phase, role)` 组合，对每个组合分别取矩阵结果与 `model_write_lock` 的返回值
- **THEN** 「矩阵含 `archi_element`」⟺「`model_write_lock` 返回 `None`」，两个方向逐格相等（archi 来源臂同判）；对拍集合恰为 `{archi_element, archi_relation}`；`archi_contract` 不参与该对拍（它在两处登记相位与 archi 臂被下发、在 proposal 与 implement 不被下发）

#### Scenario: proposal 的判定与坐标面

- **WHEN** 以 `(proposal, executor)` 发起会话并审查该轮 definitions
- **THEN** 定义含 `archi_check` 与 `archi_resolve`，不含 `archi_contract` / `archi_trace`；调用 `archi_check` 正常返回问题条目（成员校验通过）；调用 `archi_contract` 被成员校验拒绝（`tool_unavailable` + `is_error`，run 不中断）

## ADDED Requirements

### Requirement: archi_detail 邻域汇总语义（rollup）

`archi_detail` 的 `dependsOn` / `dependedBy` SHALL 为**整棵子树的汇总组**（`subtree_rollup` 的同一份结果，见 `desktop-archi-model`「子树邻域原语单点（subtree_slice / subtree_rollup）」），MUST NOT 是直接边列表、MUST NOT 另写分组实现：

- **形态不动**：`dependsOn` 每条 `{ target, description }`、`dependedBy` 每条 `{ source, description }`（`RollupGroup.target` 在入向投影为 `source`）；MUST NOT 出 `apis` / `types` / `edges`——组内声明名与贡献叶子边的下钻走 `archi_trace(edge)` / `archi_resolve`。
- **组口径**：`dependsOn` 组 = 子树 T 内元素指向 T 外目标的边按 `to` 归组；`dependedBy` 组 = T 外来源指向 T 内元素的边按 `from` 归组；`T = { focus } ∪ { e | e.fqn.startsWith(focus + ".") }`（整棵子树，不是只直接子元素）；子树内部边（两端皆在 T）不参与汇总。
- **`description` 拼接（所有组含单边统一）**：每条贡献子边一行 `[<实际from> -> <实际to>]\n <description>\n`；子边顺序按模型 `(from, to)` 序（同一输入逐字节同）；`desc` 为 `None` 时**头行仍在**、只缺正文行。
- **`assets.topology.out` / `in` 口径对齐**：`out` = `subtree_rollup` 的 `outgoing.len()`、`in` = `incoming.len()`（**汇总组数**——本口径取代「直接边数」的旧读法）；`topology.file` / `line` 逐字不变，零额外读盘。
- **零第二实现**：工具执行体 MUST NOT 自行分组 / 排序 / 拼接；`dto` 只做投影裁剪（`{target, description}` / `{source, description}`）。

#### Scenario: 子树汇总组（容器不再恒 0）

- **WHEN** 对 `Backend.Core`（`composite`，直接入边为 0）调用 `archi_detail`
- **THEN** `dependedBy` 非空（整棵子树的入向汇总组，本仓实测 7 组）、`dependsOn` 为空数组；`assets.topology.in` = 汇总组数、`out` = 0；与同元素 `archi_module` 的 `rollup.outgoing.len()` / `rollup.incoming.len()` 逐一相等

#### Scenario: 组内多边的拼接 description 与形态裁剪

- **WHEN** 某外部模块经两条子边（如 `App.Core → App.Auth` 与 `App.Core → App.Auth.Login`）依赖 `Backend.Auth` 子树且两条 `desc` 均有值；另取一条 `desc` 为 `None` 的子边所在组
- **THEN** `archi_detail("Backend.Auth")` 的 `dependedBy` 恰一条 `{ source, description }`，`description` 逐字为 `[App.Core -> App.Auth]\n <desc1>\n[App.Core -> App.Auth.Login]\n <desc2>\n`（模型 `(from, to)` 序）；`desc = None` 的子边只输出 `[<from> -> <to>]\n` 头行；组对象 MUST NOT 携带 `apis` / `types` / `edges` 键

#### Scenario: 形态不动且零第二实现

- **WHEN** 审查 `archi_detail` 响应字段与工具执行体源码
- **THEN** `dependsOn` 条目恰两键 `target` / `description`、`dependedBy` 恰两键 `source` / `description`；执行体与 `dto` 侧零分组 / 排序 / 拼接代码（全部来自 `core/archi` 的 `subtree_rollup`）；同一响应连续两次调用逐字节相等

## Module Contract

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/agent/src/sdk/mount.rs`（`Backend.Infra.AgentRuntime`） | 工具描述面改口 | `archi_resolve` 描述「一跳邻居」改 rollup / 汇总组语义；`archi_detail` 描述不逐字段枚举、零改动；八个 archi 工具名与参数 schema 逐字不变 |
| `crates/infra/agent/src/sdk/archi_tool.rs` / `preclose.rs`（`Backend.Infra.AgentRuntime`） | 工具执行体 | `archi_detail` 的 `dependsOn` / `dependedBy` 与 `archi_resolve` 的 `neighbors` 走 `subtree_rollup` 同一投影（只裁剪 `{target, description}` / `{source, description}`、零重算）；`archi_trace(edge)` 仍调 `edge_facts`（`relation_detail` 引用移除） |
| `crates/core/archi/src/resolve.rs`（`Backend.Core.Archi`） | 坐标工具领域面 | `neighbors` 改汇总组、`MAX_NEIGHBORS = 20` 切组数、模块头与 doc 措辞改口（实现归 `desktop-archi-model`） |
| `crates/core/archi/src/dto.rs`（`Backend.Core.Archi`） | 工具响应的同源投影 | `ArchiDependsOn` / `ArchiDependedBy` / `ResolveNeighbor` 字段形状不变，取值来自 `subtree_rollup`（`description` 为拼接串）；`assets.topology.out/in` 读组数 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`Backend.Core.Archi` 契约资产） | 接口定义 description 措辞 | `ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` 三处 description 改 rollup 语义（实现相位落 `.schema.json`；本相位不写） |
