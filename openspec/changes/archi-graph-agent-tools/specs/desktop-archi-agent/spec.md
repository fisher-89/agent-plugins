# desktop-archi-agent Specification（delta: archi-graph-agent-tools）

## Purpose

把 agent 侧架构工具面从「一个工具一个主题」重组为「一个问题一个工具」：新增 `archi_resolve`（坐标：文件 / 目录 / 集合 → 归属 · 区域 · 资产在盘 · 缺口 · 一跳）与 `archi_trace`（拓扑：多跳 · 路径 · 子树聚合 · 元素对边事实）；`archi_module` 改名 `archi_detail` 并收窄为纯 FQN（删薄概览）；`archi_drift` 改名 `archi_check` 并重写为「问题 + 位置 + 原因」；`archi_generate` 改名 `archi_contract` 并吸收 `archi_api.bootstrap`；移除 `archi_scaffold`（与写工具参数面重复）与 `archi_api`（`check` 归 `archi_check`、`bootstrap` 归 `archi_contract`、`link` 删除）。工具名总数仍 8、`mount::registry()` 仍 19、archi 臂仍 15、`dev-design/executor` 总名数仍 17；`archi_element` / `archi_relation` 的参数面与响应形状逐字不变；`archi_resolve` / `archi_trace` 的**响应类型由 `Backend.Core.Archi` 的接口定义拥有**（`$defs` → 生成物 `lib.i.rs`，生成类型自带 `Serialize` / `specta::Type` 派生），但**不出 IPC 命令、不进 `bindings` 注册集**——`bindings` 的唯一随动是 `ArchiDriftKind` 扩为十值（`apiWithoutPath` 与 `globImport`，归 `desktop-archi-drift`）。

## RENAMED Requirements

- FROM: `### Requirement: archi_module 只读工具的定位契约`
- TO: `### Requirement: archi_detail 只读工具的定位契约`

- FROM: `### Requirement: archi_drift 只读工具的漂移读数契约`
- TO: `### Requirement: archi_check 只读工具的判定契约`

- FROM: `### Requirement: archi_generate 生成物工具（渲染 → 保护 → 写盘端口）`
- TO: `### Requirement: archi_contract 契约产物工具（起草 → 渲染 → 保护 → 写盘）`

## ADDED Requirements

### Requirement: archi_resolve 只读工具的坐标契约

SDK 引擎 SHALL 提供专用只读工具 `archi_resolve`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**坐标**（手上是文件 / 目录 / 元素集合，要问「这块涉及哪些元素、三份资产在不在盘、缺什么、资产文件在哪、一跳邻居是谁」）：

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
    "elements": [ { "fqn": "…", "kind": "package", "gate": "off", "summary": "…",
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
- **`region` 段（仅 `dirs` 输入时非空）**：对每条归一后 `path` 条目 `p` 与查询目录 `Q` 分为四类——`equal`（`p == Q`）、`inside`（`Q` 覆盖 `p`）、`containing`（`p` 覆盖 `Q` 且 `p != Q`）、`partial`（元素的多条 `path` 同时含 `inside` 与 `disjoint`，逐条给 `insidePaths` / `outsidePaths`）。`containing` SHALL 与 `matches` **分开出线**：`containing` 元素不拥有查询区域里任何文件（最长前缀匹配的胜者是更深的元素），故它永不出现在 `matches` 里。
- **判据复用单点（MUST NOT 写第二份「什么算缺」）**：归属走 `OwnerIndex::owner_of`（`matches`）与既有 `module_roots` / `contains_count`（`region`）；资产在盘与 `entry` 三态走 `api::paths`（与 `apiFindings` 同源）；`path` 缺口走 `ElementKind` 的基数判据；范围包含走 `api::paths::range_covers`。
- **零解析、零扫代码**：本工具 MUST NOT 读 schema 内容、MUST NOT 读 doc 正文、MUST NOT 遍历目录树（`region` 是纯前缀比较）；`includeFiles` 才读元素 `path` 下源文件清单。
- **上限与截断单点**：`files ≤ 200` / `dirs ≤ 50` / `elements ≤ 100` / 每元素邻居 ≤ 20 / `includeFiles` 每元素 ≤ 40 / `region` 每类 ≤ 50；超限 SHALL 用 `truncated` + 计数位表达，MUST NOT 依赖 `tools::cap_result` 截断 JSON（截断的 JSON 是不可读形态）。
- **空模型合法**：`model.elements = 0` 时 SHALL 返回全部 `matches[].element = null` + `gaps.unowned`，`is_error` 为假——冷启动不是错误。
- **只出事实不出政策**：`gaps` 是事实数组，MUST NOT 出现「必须修 / 本相位不得修」一类相位政策位；哪个相位修由提示词决定。
- **模板不写盘、只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`），`write_protection` 零射程，MUST NOT 创建 / 覆盖 / 删除任何文件。
- **进出面（本变更换口径）**：响应类型 SHALL 由 `Backend.Core.Archi` 的接口定义拥有（`$defs` → 生成物 `crates/core/archi/src/lib.i.rs`，生成类型自带 `Serialize` / `specta::Type` 派生），手写侧只填值；MUST NOT 新增 IPC 命令（IPC 命令面仍九条）、MUST NOT 进 IPC 命令签名与 `bindings` 注册集——本变更 `bindings` 的唯一随动是 `ArchiDriftKind` 扩为十值（见 `desktop-archi-drift`）。
- **描述面（`mount.rs`）SHALL 含四句**：① 「文件 / 目录 / 集合 → 元素」一次给全归属与资产在盘；② 无主文件是 `matches[].element = null`（模型缺口，不是错误）；③ `region` 回答「这个目录里有哪些模块」（含祖先与跨边界）；④ 只给事实、不给处置。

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

#### Scenario: 零写盘与绑定点数（resolve）

- **WHEN** 在任一相位调用 `archi_resolve`，并审查 `bindings.ts` / `bindings.zod.ts`、生成物与 IPC 命令清单
- **THEN** 调用前后架构域字节逐字不变（模型、契约资产、生成物）；`bindings` 内零 `Resolve*` 类型（本变更唯一绑定面随动是 `ArchiDriftKind` 十值）；IPC 命令清单仍九条、零新增命令；生成物内 `Resolve*` 类型只出现在本元素入口同级的 `lib.i.rs`（由 `archi_contract(generate)` 写出，MUST NOT 手改）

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
- **`subtree`**：出该元素的子树节点 + 三类边计数——`internal`（子树内边）/ `incoming`（子树外指向子树内）/ `outgoing`。这是层级容器（`composite`）唯一能回答影响面的形态：其直接出入边常为 0，聚合读数不为 0。
- **`edge`**：出元素对的边事实——`declared`（模型声明，**可为 `null`**）/ `used`（代码实际使用名）/ `usedNotDeclared` / `declaredNotUsed` / `nameBlind` / `occurrences[]` / `scannedFiles`。未声明 `(from, to)` 的元素对 SHALL 可查（`declared = null` 而 `used` 非空即「代码有依赖、模型未声明」）；`scannedFiles = 0` 是有效信号（该元素自身无源文件，应改用 `subtree` 或对子元素查）。两桶求差与命中点判断 SHALL 复用 `relation_detail` 的同一套 `edge_facts`，MUST NOT 另写一份对账。
- **`nameBlind` 必出线**：元素对含名字不可枚举的 import（Rust glob / TS namespace / `export *`）时 `nameBlind = true` 且 `declaredNotUsed` 留空——glob 可能满足任一导出名，该桶在事实上不可判；消费方 MUST NOT 把留空读成「声明没用」，也 MUST NOT 因两桶皆空而读成「无差异」。判定面对同一元素对抑制 `declared ∖ used` 并产 `globImport`，两面口径一致。
- **确定性**：BFS 邻接按 FQN 排序、边按 `(from, to)` 排序 ⇒ 同一输入连续两次调用逐字节相等（MUST NOT 跨调用缓存）。
- **零解析**：一次模型 load + 遍历，MUST NOT 读 schema 内容与 doc 正文（`edge` 的源文件扫描与 `relation_detail` 同成本）。
- **只读档位与进出面**：`ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`），零写盘；响应类型 SHALL 由 `Backend.Core.Archi` 的接口定义拥有（`$defs` → `lib.i.rs`），MUST NOT 新增 IPC 命令、MUST NOT 进 `bindings` 注册集。
- **描述面（`mount.rs`）SHALL 含四句**：① 四个动作各答一个问题（上下游 N 跳 / A 与 B 怎么连 / 这一层整体依赖谁 / 这条边真的存在吗）；② 节点已带 `kind` / `summary` / `path`，不必为邻居再调详情；③ `frontier` 是「是否继续展开」的收敛点；④ `edge` 对未声明的元素对同样可查。

#### Scenario: 两跳入向子图与 frontier

- **WHEN** 以 `action = "expand"`、`element = "Backend.Core.Archi"`、`direction = "in"`、`depth = 2` 调用
- **THEN** `nodes` 含 `distance = 0` 的根与 `distance ≤ 2` 的入向邻居，每节点带 `kind` / `summary` / `path`；`edges` 只含两端都在 `nodes` 内的边且逐条带 `apis` / `types`；`frontier` 列出达到上限仍有未展开边的节点及出入度数；`counts` 与三个数组长度对拍

#### Scenario: 子树聚合回答影响面

- **WHEN** 以 `action = "subtree"`、`element = "Backend.Core"` 调用
- **THEN** `nodes` 含 9 个元素（Core + 8 子元素）；边计数为 `internal = 9` / `incoming = 28` / `outgoing = 0`——`incoming` 非零而 `archi_detail("Backend.Core")` 的直接入边为 0（这正是本动作存在的理由）

#### Scenario: 路径缺席不是错误

- **WHEN** 对两个无依赖链的元素对以 `action = "path"` 调用，再对同一对有链的元素对调用
- **THEN** 前者 `found = false` 且 `is_error` 为假、`nodes` / `edges` 为空数组；后者 `found = true` 且 `counts.nodes = counts.edges + 1`；两次调用逐字节可复现

#### Scenario: 未声明的元素对也能查边事实

- **WHEN** 以 `action = "edge"` 查询一个模型未声明、但代码确实 import 的元素对
- **THEN** `declared = null`、`used` 非空、`usedNotDeclared` 等于 `used` 全集、`occurrences` 给出 `file` / `line` / `specifier` / `typeOnly`；同一对再以 `archi_relation` 取两桶时逐名一致（同一 `edge_facts`）

#### Scenario: 上限与确定性

- **WHEN** 对一个度数超过上限的元素以 `depth = 3` 展开，并连续调用两次
- **THEN** 两次响应逐字节相等；`truncated = true` 且 `counts` 为真值（MUST NOT 只给前 N 条而无标记）；`nodes` / `edges` 均不超 120 / 240

#### Scenario: 零写盘与绑定点数（trace）

- **WHEN** 在任一相位调用 `archi_trace`，并审查 `bindings.ts` / `bindings.zod.ts`、生成物与 IPC 命令清单
- **THEN** 调用前后架构域字节逐字不变；`bindings` 内零 `Trace*` 类型（唯一随动仍是 `ArchiDriftKind` 十值）；IPC 命令清单仍九条；`Trace*` 类型只出现在本元素入口同级的 `lib.i.rs`

## REMOVED Requirements

### Requirement: archi_api 只读工具的自检与草稿契约

**Reason**: 三动作各归其位，主题不再混装——`check` 的「生成物新鲜度 + 契约判据」两轴并入 `archi_check`（`artifacts` 三列 + `apiFindings` 条目），`bootstrap` 的「双草稿」并入 `archi_contract`，`link` 整体删除。`link` 计算的是「合法引用不需要（只允许直接子元素，前缀恒为 `./<父叶段>/<子叶段>.schema.json`，零个 `../`）、非法引用用不上（装载闸 ⑦ 逐字比对与 `ref_target == None` 均直接 `Err`，且 ⑦ 的覆盖面严格大于判据面——`collect_refs` 递归收全文件）」的字符串；实测 19 份 schema / 106 个 `$ref` / **跨元素引用 0**，提示词零提及。`remedy` 政策位同时退役：它是装配位（本轮是否下发 `archi_generate`）的函数，使同一调用在不同相位返回不同文案；合并后「读 `artifacts`」与「写 `generate`」是同一批下发面里的事，工具自己知道能不能写。

**Migration**: ① 需要「生成物三类差异」的调用点改调 `archi_check`（`artifacts` 三列，与 IPC `archi_api_check` 同源）；② 需要接口 / 文档草稿的调用点改调 `archi_contract(action = "bootstrap")`（内容与 `api::bootstrap` 逐字相同，档位从 Read 变为 Write）；③ 手写跨元素 `$ref` 时按 `api::paths::ref_relative` 的规范形直接写，写错由装载闸 ⑦ 拒并并列「当前串 / 期望串」；④ 四处任务面同步：`dev-design` / `code-analyze` 的 executor 工具行改为 `archi_check` + `archi_contract`，`implement/executor` 与 `code-review/evaluator` 只保留 `archi_check`（后者本轮连 `check` 也不下发）；⑤ `archi::paths::ref_relative` 与 `api::bootstrap` 的库函数**保留**（前者供装载闸与生成器，后者供 `archi_contract`），只删工具动作。

### Requirement: archi_scaffold 只读工具的新元素模板契约

**Reason**: 四条依据——① 内容重复：`archi_element` 的参数 schema 已逐字段写清缺省 / 三态 / 基数 / 值域；② 草稿不可用：草稿首行自己写着「写盘用 `archi_element` / `archi_relation`」，提示词多处「MUST NOT 手拼 TOML」；③ 循环引用：`archi_element.kind.description` 与 `mount.rs` 的另一处都写着「见 `archi_scaffold` 词典」；④ 使用面：三份 planner 各只有一句清单式提及、零「何时用」句子。字段知识有兜底：`gate` / `api` / `doc` 值域在各参数 enum + description，`entry` 三态与落在 `path` 内、`path` 基数、关系五键、`apis` / `types` 五拒、多段 FQN 先声明祖先，全部由写面参数或 parser 诊断承载（写面坏文本零落盘）。知识迁移量 = 0（`archi-knowledge.md` 的三值语义与 preamble 的下发面与 scaffold 逐格相等）。

**Migration**: ① 要写新元素直接用 `archi_element`（参数面即字段清单，缺省 / 三态 / 值域都在 `description`）；② `kind.description` 改短形「package = 编译单元 / module = 实现单元 / composite = 纯容器；新建必填，在案元素给了即 Err」，去掉对词典的引用；③ 知识文本的 `kind` 三值语义由 `留给判断` 段的 bullet 承担（本批不动该段）；④ `desktop-archi-model` 的「元素字段面的机器可读清单」把消费侧从「scaffold 草稿的字段全集断言」改为写工具入参 schema 的字段面断言；⑤ 三份 planner md 的工具行删该名。

## MODIFIED Requirements

### Requirement: archi_detail 只读工具的定位契约

SDK 引擎 SHALL 提供专用只读工具 `archi_detail`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控注入），语义为**定位**（已知在看哪个模块），并 SHALL 一次给全该模块的**三份资产**：

```jsonc
{ "name": "archi_detail",
  "parameters": { "element": "必填。元素 FQN（坐标问题用 archi_resolve）" } }
```

- **`element` 必填、未知键显式拒绝（本变更）**：省略 `element` SHALL 返回 `is_error` 并指路 `archi_resolve`（坐标）/ `archi_search`（发现），MUST NOT 返回全元素列表；`file` / `files` / `dirs` 一类未知键 SHALL 显式 `Err` 并指路 `archi_resolve`——只加 `required` 拦不住「同时传 `element` 与 `file`」时的静默忽略。
- 指定 `element` 时响应 SHALL 含：`element`（`fqn` / `kind` / `gate` / `path` / `summary` / `metadata` / `modelFile` / `modelLine` / `entry`）、`dependsOn`（`target` + `description`）、`dependedBy`（`source` + `description`）、`children`（直接子元素 FQN）、`doc`（模型 `doc` 单值，仅 `api = none` 元素可能有值）、`api`（并列契约状态字段）、`resolvedEntry`、`fileHash`、**`assets`（三份资产的结构面）**、**`reading`（一句话读法指引）**。`docs` 数组与 `warnings` 数组两个位次已退役。
- **`assets` 的三段 SHALL 各自独立 `present`，MUST NOT 全或全无**：

  ```jsonc
  "assets": {
    "topology":  { "file": "<模型声明文件>", "line": 105, "out": 0, "in": 3 },
    "interface": {                                       // 唯一凭据
      "path": "<models>/…/<叶段>.schema.json", "present": true, "bytes": 276,
      "ops": [], "types": [], "reexports": [],            // 键名即定义
      "categories": { "class": 1, "reexport": 0 },        // $defs 形状分布
      "abstract": "接口面留白（schema 在盘且无 op / 无类型）" },
    "doc": {
      "path": "<models>/…/<叶段>.md", "present": true, "bytes": 3680, "lines": 62,
      "headings": ["定位与功能", "环境背景", "模块内共识", "关键状态", "特殊场景"] }
  }
  ```

  - `topology` 取模型事实（`modelFile` / `modelLine` + 出边数 / 入边数），零额外读盘；
  - `interface` **只给键名摘要，不给 content**：`ops` = 带 `x-function` 的 `properties` 键、`types` = `$defs` 本地定义键、`reexports` = 纯 `$ref` alias 键；**`categories` = `$defs` 形状分布（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`，键集合固定、零值可省可留）**——它与前三者同一次 `$defs` 遍历产出（`def_shape` 单点），MUST NOT 另读一次 schema；`abstract` 是四形态的一句话判读；`present = false` 时三数组为空、`categories` 为空表、`bytes = 0`；
  - `doc` 给 **`##` 段名 + 字节 + 行数**，MUST NOT 内联正文；`present = false` 时 `headings` 为空。
- **`reading` SHALL 是工具输出的一部分**（静态文本，零变量插值）：内容须表达三条——① 理解本模块已足够（拓扑看 file/line 与出入边、接口看键名、文档看段名）；② 文档正文用 `read` **整读**（文档无结构，MUST NOT 用 `grep` / `offset` 拼凑）；③ 接口不必整读（`assets.interface` 的键名即定义）。
- **`resolvedEntry`（入口解析结果）**：SHALL 为 `{ path: string | null, absence: "undeclared" | "disabled" | null, problem: string | null }` 三字段（字段不省略）：

  | 态 | `path` | `absence` | `problem` |
  |---|---|---|---|
  | 有入口且可用 | 入口路径 | `null` | `null` |
  | 未声明 `entry` | `null` | `"undeclared"` | 人读成因（设计阶段；入口判据是 warn） |
  | `entry = "none"` | `null` | `"disabled"` | `null`（合法终态，零判据） |
  | 有值但不可用 | `null` | `null` | 人读成因（形态非法 / 不在盘） |

  判据 SHALL 由 `api::paths::entry_state` **单点**求值（MUST NOT 在工具执行体或 `dto` 内另写入口解析、MUST NOT 复用 `apiFindings` 的判定分支）；该字段 MUST NOT 承载 `entry` 四条判据的长表。**`via` 已退役**：约定候选删除后 `convention` 无产出者，`explicit` 退化为 `path.is_some()` 的同义反复——MUST NOT 以「兼容旧响应」为由保留。
- **`fileHash`（单文件内容哈希）**：单元素响应 SHALL 含 `fileHash: String`（形态 `sha256:<hex>`），值 SHALL 为「该元素声明文件（`modelFile`）的当前内容哈希」，与 `drift::file_hash` **同一函数产出**，`modelFile` 已在手 ⇒ 零额外读盘。该字段是**写面乐观锁的读侧闭环**：其值可直接作 `archi_element` / `archi_relation` 的 `expect`。语义边界两条：① MUST NOT 与报告里的聚合 `modelHash` 比较（不同粒度，且 `archi_check` 的工具面已不出该字段）；② MUST NOT 承担「模型是否被改动」的判定。
- `modelFile` + `modelLine` SHALL 来自解析器已产出的声明位置（零额外实现）。
- **元素不存在 SHALL 返回可诊断 `Err`（近似候选与总量提示 / 检索指路，两形态见下），MUST NOT 返回空对象**：「附近似 FQN」由下一条判据展开。
- **未知 FQN 的近似候选**：候选 SHALL 由「段序列归一 + 五档可命名判据」产出，MUST NOT 引入加权打分、相关度打分或任何相似度连续量：

  | 档 | 判据（逐档独立判定） | 典型形态 |
  |---|---|---|
  | 0 | 归一后段序列完全相等 | 只差写法（`backend.core.archi`、`Backend/Infra/ArchiRuntime`） |
  | 1 | 输入段序列是候选段序列的**子序列** | 漏层（`Backend.Archi` ⊂ `Backend.Core.Archi`） |
  | 2 | 段数相等 + 前缀段全等 + 末段是候选末段的**真前缀** | 没打完（`Backend.Inf` → `Backend.Infra`） |
  | 3 | 段数相等 + 前缀段全等 + 末段 **Damerau 距离 ≤ 1** | 拼写（`ArchiRuntim` / `Dialog` → `Dailog`） |
  | 4 | 输入是**单段**且与候选末段相等或 Damerau 距离 ≤ 1 | 单段 + 末段拼写（`ArchiRuntim` → `Backend.Infra.ArchiRuntime`）；末段**全等**的单段输入由档 1 覆盖（最低档），档 4 实际只接单段拼写 |

  - **归一化**：查询串与候选 FQN 各归一成「段序列」——ASCII 小写、非字母数字字符当分隔符、丢弃空段、**不拆驼峰**（`ArchiRuntime` 是一段）；归一后段序列完全相等**仍 `Err`**（见「零隐式解析」）。
  - **Damerau 距离**：相邻字符换位、单字符增 / 删 / 改各计 1（`Dialog → Dailog` 计 1，用 Levenshtein 会误判为 2）。
  - **「前缀段」= 除末段外的所有段**：这是父容器霸榜与真实候选中界——`Backend.Inf.AgentRuntime` 的前缀段是 `backend` / `inf`（缺层），故 MUST NOT 命中 `Backend.Infra.AgentRuntime`；容器元素（`Backend` / `Backend.Infra`）MUST NOT 因「段少」而恒占首位。
  - **排序**：档号升序 → 档 1 内「多余段数」升序 → FQN 字典序（三键确定性序，不是相关度）；**上限 3 条**（常量单点）。同一候选命中多档时**只出一次、取最低档号**；同一查询连续两次调用逐字相等（MUST NOT 跨调用缓存、MUST NOT 建索引）。
  - **零候选 ⇒ 零候选句**：文案退回单行原文案，MUST NOT 出占位符、MUST NOT 追加「部分匹配清单」。
  - **文案两形态（四段多行 = 有候选 / 单行 = 零候选，末句本变更换面）**：
    - 有候选：`元素不存在：<输入>（模型共 <N> 个元素）` → `近似候选：` → 候选行（一条以上）→ `不知道 FQN 时用 archi_search 检索`（换行 + 两空格缩进，与 `diagnostics_error` 的多行先例同款）；
    - 零候选：`元素不存在：<输入>（模型共 <N> 个元素；不知道 FQN 时用 archi_search 检索）`（单行）。
  - **候选行形态**：`  <FQN> —— <一行 summary>`；`summary` 缺席时只出 `  <FQN>`（零 `——`、零占位符）；摘要 SHALL 截断到 60 字符以内（含 `…`，上限常量单点；按字符计，不按字节）。
  - **零隐式解析**：档 0 命中 MUST NOT 直接返回该元素的模块详情、MUST NOT 改写 `element` 入参、MUST NOT 在文案里标注「已纠正 / 已解析为」——候选只是提示，是否重调由 agent 决定（与写面 fail-closed 同一条：不代选）。
  - **单一判据**：候选算法与候选行渲染 SHALL 在 `archi::suggest` 单点（入参 `&Model` + 查询串，纯计算、零读盘、零索引——与 `archi_search` 的「每次现算」同纪律）；`archi::dto` 只拼首行与末句，MUST NOT 在投影层另算距离或另拼候选行。**其余三处「元素不存在」（`archi_relation` / `archi_contract` 的 `bootstrap` / 写面反馈）MUST NOT 接线**，文案逐字不变。
  - **不进响应体**：候选只进 `Err: String`——MUST NOT 进 DTO / `specta::Type` / IPC 命令面 / 生成绑定（零 `bindings:export`）。
  - **范围边界**：「近似到某个具体元素」归本工具；「模糊列举」（如 `Runtime` 想找所有 `*Runtime`）归 `archi_search`，候选 MUST NOT 兼任发现面。
- 模型结构错时 SHALL 返回结构化诊断清单作为 `Err`（绝不 panic）；**两类结构错（`entryOutsidePath` / `duplicatePath`）同样经该面返回**，使 agent 能看出「模型本身坏了」而不是「没有这个模块」。
- 响应 SHALL 经 `archi::dto` 单点投影产出（MUST NOT 在工具执行体内另拼一份 JSON）。
- **`api` 并列字段**：SHALL 仍为四字段对象（`status` / `contractPath` / `schemaPath` / `generatedPath`）——`status` SHALL 为「接口定义在案」的事实值（`declared` ⟺ `<叶段>.schema.json` 在盘）；三条路径 SHALL **各自按自身在盘事实出线**；路径派生全经 `foundation::layout` 与 `api::paths` 单点（MUST NOT 行内拼路径）；`generatedPath` 在入口不可用时为 `null`（生成物路径是入口的函数——三态里只有「有值且形态合法」有路径可派生）。
- **`doc` 并列字段**：`doc` SHALL 为 repo 相对 POSIX 路径单值或 `null`；约定只有 `api = none` 元素会填——该约定**无机械判据**；该字段**零判据**，仅作呈现事实。
- **描述面（`mount.rs`）SHALL 含五句且总量 ≤1500 B**：① 「**理解模块先调本工具**：三份资产的路径与结构面都在 `assets`」；② 「接口的唯一凭据是 `.schema.json`」；③ 「文档正文用 `read` 整读（无结构），接口不必整读（键名即定义）」；④ 「`resolvedEntry` 给入口三态；`fileHash` 可直接作写工具的 `expect`」；⑤ 「坐标问题（文件 / 目录）用 `archi_resolve`，不知道 FQN 用 `archi_search`」。MUST NOT 复制字段语法长表，MUST NOT 残留 `docs` 词汇，MUST NOT 出现 `via` / `入口三态解析链` / `INDEX.toml`，MUST NOT 保留与 `resolve.elements[]` / `resolve.neighbors` 重复的叙述。

#### Scenario: 定位单元素一次给全三资产

- **WHEN** 模型会话中调用 `archi_detail(element="Backend.Infra.ArchiRuntime")`
- **THEN** 返回元素本体、出入边、子元素、`doc`、`api`、`resolvedEntry`、`fileHash` 与 `assets`（`topology` 的 `file` / `line` / 出入度数、`interface` 的键名摘要 + `categories` + `abstract`、`doc` 的段名 / 字节 / 行数）与 `reading`；响应内 MUST NOT 出现文档正文与 schema 全文

#### Scenario: 三资产各自 present 独立

- **WHEN** 分别对「文档与接口都在盘」「只有接口在盘」「只有文档在盘」「两份都没有」四个元素调用
- **THEN** `assets.interface.present` 与 `assets.doc.present` 逐例为 `(true,true)` / `(true,false)` / `(false,true)` / `(false,false)`；不存在的资产其 `path` 仍给出派生串（或 `null` 仅当元素无 `path`）、`bytes = 0`、数组与 `categories` 为空；MUST NOT 出现「缺一份则三段全空」

#### Scenario: 接口摘要四形态可辨且 categories 同源

- **WHEN** 分别对空 schema、只有 op、只有类型、含透传 alias 的四个元素取 `assets.interface`
- **THEN** `abstract` 依次为「接口面留白」/「只有操作」/「只有类型」/「含透传」；`ops` / `types` / `reexports` 逐键与 schema 逐项相等；`categories` 的六键分布与 `dto::def_shape` 逐项同源（`class` / `reexport` / `enum` / `variant` / `scalar` / `object`），且不同 `$defs` 不做第二次读盘

#### Scenario: 文档段名与整读指引

- **WHEN** 对一份 62 行、6 个 `##` 段的文档取 `assets.doc`
- **THEN** `headings` 恰为 6 个段名（不含 `#` 前缀）、`lines` / `bytes` 与磁盘一致；`reading` 含「整读」与「MUST NOT 用 `grep`」两条

#### Scenario: 无入参即 Err 并指路

- **WHEN** 省略 `element` 调用 `archi_detail()`（含 `element = ""` 的空白形态）
- **THEN** 返回 `is_error` 且文案指路 `archi_resolve`（坐标）/ `archi_search`（发现）；响应体 MUST NOT 含全元素列表（零 `fqn` 数组、零 8900 B 量级的薄概览载荷）

#### Scenario: 未知键被显式拒绝

- **WHEN** 以 `{ element: "Backend.Core.Archi", file: "…/archi_tool.rs" }` 或仅 `{ files: [...] }` / `{ dirs: [...] }` 调用
- **THEN** 三者均 `is_error` 且文案点名非法键并指路 `archi_resolve`（`file` MUST NOT 被静默忽略后照常返回详情）；零写盘、零副作用

#### Scenario: 入口三态可辨

- **WHEN** 分别对「显式 `entry` 命中在盘文件」「未声明 `entry`」「`entry = "none"`」「`entry` 指向不存在文件」四元素调用 `archi_detail(element = …)`
- **THEN** 依次为 `{ path: "<显式值>", absence: null, problem: null }` / `{ path: null, absence: "undeclared", problem: "<成因>" }` / `{ path: null, absence: "disabled", problem: null }` / `{ path: null, absence: null, problem: "<成因>" }`；判据与 `apiFindings` 的 `apiEntryMissing` 逐例一致（同一 `entry_state` 求值）；`via` 在响应内零命中

#### Scenario: 坏模型可辨

- **WHEN** 模型文件被写坏（语法错 / 环 / `entryOutsidePath` / `duplicatePath`）后调用 `archi_detail`
- **THEN** 返回结构化诊断（含 `file:line`）且 `is_error` 为真；执行体不 panic，run 不中断（agent 可转去修模型）

#### Scenario: api 三路径各自独立且 generatedPath 随入口三态

- **WHEN** 对「接口在盘、文档缺失且入口可用」与「接口缺失、文档在盘且 `entry = "none"`」两元素调用
- **THEN** 前者 `api.status = "declared"`、`schemaPath` 有串、`contractPath` 为 `null`、`generatedPath` 有串；后者 `api.status = "none"`、`contractPath` 有串、`schemaPath` 为 `null`、`generatedPath` 为 **`null`**（无入口即无生成物路径）

#### Scenario: doc 字段原样投影且零判据

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、`api = declared` 的元素调用 `archi_detail`
- **THEN** 依次为「路径串」/ `null` / `null`（字段不省略）；`declared` 元素若写了 `doc` 也原样投影、零判据

#### Scenario: fileHash 闭环可走通

- **WHEN** 先 `archi_detail(element = X)` 取 `fileHash`，再调 `archi_element { action: "upsert", element: X, summary: "…", expect: <fileHash> }`，随后用响应里的 `hash` 再调一次
- **THEN** 第一次写成功；两次 `hash` 与各自落盘后 `drift::file_hash(声明文件)` 逐字相等；把报告里的聚合 `modelHash` 当 `expect` 用则 `Err`

#### Scenario: 契约正文不经工具响应

- **WHEN** 审查 `archi_detail` 响应体与体积
- **THEN** 只含 `api` 四字段（状态 + 三路径）、`doc` 单值、`resolvedEntry` 三字段、`fileHash`，以及 `assets` 的键名 / 段名 / `categories` 摘要与 `reading` 静态一句；零签名、零 `$defs` 正文、零散文、零文档正文、零全元素列表

#### Scenario: 契约路径零 api 段残留

- **WHEN** 对本仓契约在案元素（`Backend.Infra.ArchiRuntime`）取 `archi_detail` 响应，并审查三个路径串
- **THEN** `contractPath` 为 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`、`schemaPath` 为同目录的 `.schema.json`；三串内零 `architecture/api` 形态

#### Scenario: 未知 FQN 给近似候选（拼写与没打完两档）

- **WHEN** 以 `element = "Backend.Infra.ArchiRuntim"`（末段拼写错）与 `element = "Backend.Inf"`（没打完）分别调用
- **THEN** 两者 `is_error` 为真且响应体为空；文案为四段多行形——首行 `元素不存在：<输入>（模型共 <N> 个元素）`、次行 `近似候选：`、候选行 `  <FQN> —— <一行 summary>`、末行 `不知道 FQN 时用 archi_search 检索`；前者首条候选为 `Backend.Infra.ArchiRuntime`（档 3），后者首条候选为 `Backend.Infra`（档 2）；前者候选内 MUST NOT 出现父容器 `Backend.Infra`（候选比输入少一段 ⇒ 档 1 不成立；段数不等 ⇒ 档 2 / 3 不成立；输入非单段 ⇒ 档 4 不成立），也 MUST NOT 出现输入自身

#### Scenario: 零候选退回单行文案

- **WHEN** 以 `element = "Foo.Bar"` / `"Nonexistent"` / `"Runtime"` 三个无近似候选的输入调用
- **THEN** 三者文案逐字为 `元素不存在：<输入>（模型共 <N> 个元素；不知道 FQN 时用 archi_search 检索）`（单行、零 `近似候选：` 行、零占位符）；`is_error` 仍为真；`Runtime` MUST NOT 因 `Backend.Infra.AgentRuntime` 含该词而命中（档 4 要求末段相等或距离 ≤ 1，`runtime` 与 `agentruntime` 距离为 5）

#### Scenario: 只差写法仍 Err（零隐式解析）

- **WHEN** 以 `element = "backend.core.archi"`（大小写）、`"Backend/Infra/ArchiRuntime"`（分隔符）、`"Backend.Core.Archi."`（尾分隔符）调用
- **THEN** 三次均 `Err`（MUST NOT 直接返回该元素的模块详情、响应体为空）；候选首条为对应元素（档 0）；首行逐字回显入参原文；文案内零「已纠正 / 已解析为 / 已替换为」一类改写说明

#### Scenario: 候选上限与摘要预算

- **WHEN** 以命中多条的元素名（如 `Core` / `Agent`）调用，并对摘要超长与摘要缺席的两类元素取候选行
- **THEN** 候选恰 ≤ 3 条，序为「档号升序 → 档 1 内多余段数升序 → FQN 字典序」，同一输入连续两次调用逐字相等（确定性、零缓存）；超预算摘要以 `…` 结尾且该候选行的摘要部分总长 ≤ 60 字符；`summary` 缺席的候选行只出 `  <FQN>`（零 `——` 分隔、零占位符）

#### Scenario: 其余三处「元素不存在」文案零随动

- **WHEN** 以同一个未知 FQN 分别调用 `archi_relation`、`archi_contract(action = "bootstrap")` 与 `archi_element`（写面）
- **THEN** 三处文案逐字等于各自基线形（`元素不存在：…（模型共 N 个元素）` / 判据句 + 事实段），零 `近似候选：` 行；候选判据只在 `archi_detail` 接线，MUST NOT 顺手接到其余三处

### Requirement: archi_check 只读工具的判定契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_check`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**判定**（哪里违反了判据），只给「**问题 + 位置 + 原因**」：

```jsonc
{ "name": "archi_check",
  "parameters": {
    "elements": "可选。只查这些元素相关的问题（≤100）",
    "files":    "可选。只查这些路径相关的问题（≤200）" } }
```

- **恒全仓判定 + 范围圈定（本变更换面）**：本工具 SHALL 以 `change = None` 调判定（archi 臂 root = 会话 cwd = 主仓根，无 change 上下文）；判定恒为**全仓单模式**——参数面 MUST NOT 含 `mode`，MUST NOT 含 `root`（取 `PerTurn` 的 `ArchiContext.root`）。**不传 `elements` / `files` = 恒全仓、权威判定**（用于收口自查）；**传了 = 判定后过滤**（仍全仓扫描，零 core 改动），过滤判据为「条目的 `element` / `from` / `to` / `target` 任一命中范围即保留」。`passed` / `status` SHALL 始终按**全量**判定，MUST NOT 被范围影响。三档 `scope` 与 `DRIFT_SCOPES` 常量整体退役——「怕返回太大」不再靠分档解决（见下条预算策略）。
- **响应形状（本变更换面）**：只出结论与条目，MUST NOT 出计数聚合（`counts` / `model` / `modelHash` / `durationMs` 全部退役——需要计数时数 items，或用范围缩小）：

  ```jsonc
  { "passed": false, "status": "warnings",
    "errors": [],            // 漂移 error 档（P1 / P3）
    "apiErrors": [],         // 契约判据 error 档（apiRefMissing / apiSignatureMismatch 等），恒全量
    "warnings": [],          // 漂移 warn 档（预算内为 items；超预算为 [{ kind, count, message, hint }]）
    "apiWarnings": [],       // 契约判据 warn 档（同上形态：全量或按 kind 聚合，聚合条目仍带 message）
    "modelWarnings": [],     // pathNotFound / noPath / apiWithoutPath（恒全量）
    "structuralErrors": [],  // 模型结构错（ArchiDiagnostic：message + file + line + column）
    "suppressed": [],        // 被压制的问题：from / to / via / reason / file / line
    "truncated": false,      // 两个 warn 槽是否被 24 KB 预算裁剪（true = 已按 kind 聚合）
    "artifacts": { "mismatched": [], "orphaned": [], "missing": [] } }
  ```

- **条目形状（每条都带原因与位置；「每条」的射程见预算条）**：`errors` / `warnings` / `apiErrors` / `apiWarnings` / `modelWarnings` 的每一项 SHALL 含 `kind` + 主体（`from` / `to` 或 `element` / `target`）+ `message`（人读原因）+ `occurrences[]`（`file` + `line`，可空数组）；`gate` 只出现在有定级的漂移条目上。**MUST NOT 出现只有计数的条目**——「有多少条」由 agent 数 items 得出；**warn 档被预算裁剪时，聚合条目 SHALL 仍带 `message`**（形态 `{ kind, count, message, hint }`，其中 `message` 说明该类问题的成因与处置方向，`count` 是其真实条数）。
- **`suppressed` 必留痕**：豁免不等于不存在——每一项 SHALL 含 `from` / `to` / `via`（`config` | `inline`）/ `reason` / `file` / `line`；只给计数等于隐瞒，本工具 MUST NOT 回退为计数形态。
- **`artifacts`（吸收 `archi_api.check` 的三类差异）**：`mismatched` / `orphaned` / `missing` 三列 repo 相对串，取自与 IPC `archi_api_check` 同一份比对实现（MUST NOT 第二份比对）；`remedy` 政策位**退役**——读 `artifacts` 与写 `archi_contract(generate)` 是同一批下发面里的同一件事，工具自己知道能不能写。
- **档位分槽 + 预算策略（B 方案）**：`error` 档（`errors` / `apiErrors`）SHALL **恒全量、永不被裁剪**（能阻断归档，必须完整可见）；`warn` 档（`warnings` / `apiWarnings`）SHALL 在 `CHECK_BUDGET_BYTES = 24 * 1024` 预算内全量、超预算时**按 `kind` 聚合**为 `[{ kind, count, message, hint }]`——**聚合条目仍带 `message`**（原因不得因裁剪而丢），`hint` 为指路句（「<kind> 共 N 条（warn 档超预算已聚合）：用 `elements` / `files` 缩小范围逐条查看」），同批置 `truncated = true` 与分槽计数留痕。聚合 MUST NOT 丢原因以外的事实（`error` 档零聚合）。计数只允许出现在**被裁剪的 warn 档**上，作为指路而非常态返回。**「逐条含 `message`」的射程恰是预算内的条目**：本仓全量载荷实测 ≈45.9 KB（`apiFindings` 42,804 B + `modelWarnings` 3,127 B + `errors` 2 B，≈114 条），24 KB 内给全每条在数学上不可能——MUST NOT 以「逐条」为由抬预算到撞 `MAX_RESULT_BYTES` 50 000 B（`cap_result` 按字节盲截断会让 JSON 不可解析，正好丢掉原因，是最坏的失败模式）。
- **档位不落线**：`ArchiApiFinding.tier` 的 `#[serde(skip)]` 语义逐字保留——分槽 SHALL 在投影层按内存态 `Report` 完成，MUST NOT 新增 DTO 字段或把 `tier` 出线；落线形态只用 `apiErrors` / `apiWarnings` 两个槽位表达档位。
- **投影单点**：响应 SHALL 由 `sdk/archi_drift_view` 的**单一** `check_problems` 投影产出（原 `drift_summary` / `drift_entries` / `drift_files` 三函数合并），工具执行体 MUST NOT 另拼一份 JSON。
- **错误面**：模型结构错 / 看护配置非法 / 扫描硬失败 SHALL 以 `is_error` 回灌（透传 `CheckError::message`，`Config` 文案含具体条目，如「`ignore` 第 N 条缺 `to`」），MUST NOT 返回部分结果、MUST NOT panic。
- **零跨调用缓存**：每次调用 SHALL 现算（沿 `archi_search` 纪律），MUST NOT 在进程内缓存报告——「重复调用成本可见」不再由 `durationMs` 承载，而由恒全仓判定的固定成本承担。
- **只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`、沙箱原样返回、写入保护零射程），零写盘。
- **描述面读数口径**：工具描述 SHALL 与判定面同向——① 只给「问题 + 位置 + 原因」，每条都带 `message` 与 `occurrences`；② `error` 档（`errors` / `apiErrors`）能阻断归档，`warn` 档不阻断但应逐条修；③ 超大时用 `elements` / `files` 缩小范围（MUST NOT 教 agent 自己数计数位）；④ 「谁的代码 / 谁的模块」这类结构问题归 `archi_resolve`，「有多少元素 / 多少边」归 `archi_resolve.model`，本工具 MUST NOT 承载结构清单。描述 MUST NOT 再出现 `scope` / `summary` / `entries` / `files` 三档措辞与「`gate` 全 `off` 时 `unmatchedFiles` 是数百条量级的常态」一类旧口径。

#### Scenario: 无参调用逐条给原因（预算内）

- **WHEN** 在本仓以无参调用 `archi_check`
- **THEN** 响应内零 `counts` / `model` / `modelHash` / `durationMs` 键；`suppressed` 每条含 `via` 与 `reason`；**预算内**（warn 档字节合计 ≤ 24 KB）`errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` 每项均含 `kind` 与 `message`、`truncated = false`，漂移与契约条目另含 `occurrences`（`file` + `line`）
- **AND** 本仓实测 warn 档 ≈45.9 KB > 24 KB ⇒ 该调用实际落在裁剪形态：`truncated = true`、两个 warn 槽按 `kind` 聚合（**每条聚合项仍含 `message`**）、`errors` / `apiErrors` / `modelWarnings` / `suppressed` 逐条全量；两形态都不出现「只有计数的条目」

#### Scenario: 范围圈定不改变判定

- **WHEN** 分别以 `elements = ["Backend.Core.Checks"]`、`files = ["packages/desktop/src-tauri/crates/core/checks/"]` 与无参调用
- **THEN** 前两者只返回 `element` / `from` / `to` / `target` 命中范围的条目（条目数 ≤ 全量），三者的 `passed` 与 `status` 逐例相等（判定恒全量）；范围外的条目 MUST NOT 因过滤而改变档位

#### Scenario: error 档恒全量而 warn 档按 kind 聚合

- **WHEN** 构造一份超 24 KB 预算的报告（数十条 warn 档资产缺口 + 两条 error 档）
- **THEN** `apiErrors` / `errors` 逐条在响应内（一条不丢）；`apiWarnings` 退化为 `[{ kind, count, message, hint }]`——**每条聚合项仍带 `message`**（该类问题的成因与处置方向）与 `count`（真实条数），`hint` 指向用 `elements` / `files` 缩小范围；响应置 `truncated = true`；`passed = false` 与 `status = errors` 不受裁剪影响

#### Scenario: 词汇外参数与坏模型

- **WHEN** 分别以 `scope = "summary"`（已退役的旧参数）与在模型被写坏后调用
- **THEN** 前者 `is_error` 并点名合法参数 `elements` / `files`；后者 `is_error` 且诊断带 `file:line`，run 不中断、进程不 panic

#### Scenario: 重复调用逐字相同零缓存

- **WHEN** 在同一轮内连续两次无参调用 `archi_check`
- **THEN** 两次响应逐字节相等（零 `durationMs` 一类时间量）；源码复核无跨调用缓存的报告容器

#### Scenario: 归属读数与结构读数归 archi_resolve

- **WHEN** 需要「本仓哪些文件无主」「有多少元素 / 多少边 / gate 分布」
- **THEN** 这些读数只由 `archi_resolve`（`coverage` / `gaps.unowned` / `region` / `model`）给出；`archi_check` 的响应内零 `unmatchedFiles` / `matched` / `excluded` / `unresolved` 清单与零 `byGate`

#### Scenario: artifacts 与 IPC 同源

- **WHEN** 同一根上分别调 `archi_check` 与 IPC `archi_api_check`
- **THEN** 两者的 `mismatched` / `orphaned` / `missing` 三列逐条相等；`archi_check` 响应内零 `remedy` 键；调用前后磁盘字节完全相同

#### Scenario: 描述面零分档措辞

- **WHEN** 读取 `mount.rs` 的 `archi_check` 描述与 `mount_test.rs` 的断言
- **THEN** 描述含「问题 + 位置 + 原因」「`error` 档阻断 / `warn` 档不阻断」「用 `elements` / `files` 缩小范围」三组语义，零 `scope` / `summary` / `entries` / `files` 三档措辞、零「`gate` 全 off 时」「常态不是错误」句；参数面为 `elements` / `files` 两可选键（`required` 为空、零 `mode` / 零 `root`）

### Requirement: archi_contract 契约产物工具（起草 → 渲染 → 保护 → 写盘）

SDK 引擎 SHALL 提供专用工具 `archi_contract`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**生产契约产物**——两阶段：按元素 FQN 出两份草稿（`bootstrap`）与按当前模型渲染并写入两类生成物（`generate`）：

```jsonc
{ "name": "archi_contract",
  "parameters": {
    "action":  "必填。封闭二值：bootstrap / generate",
    "element": "bootstrap 必填：元素 FQN；generate 不接受（root 取 per-turn 上下文的会话 cwd）" } }
```

- **动作封闭**：`action` SHALL 只接受 `bootstrap` / `generate` 二值；词汇外值以 `is_error` 回灌并点名两个合法值（MUST NOT 静默退化）；`generate` 携带 `element` 时同样 `Err` 点名互斥。
- **`bootstrap` = 双草稿（起草第一步，本变更吸收自 `archi_api`）**：`element` 必填，返回 `{ schema, doc }` 两段草稿文本——与 `api::bootstrap` 同一份内容（形态归 `desktop-archi-api`「bootstrap 双草稿（schema 骨架 + doc 骨架）」），本能力 MUST NOT 另立第二份形态判据。**零写盘**：草稿只出 stdout 语义，落盘仍由会话经 `write` / `edit`（写闸）执行。`element` 缺失 / 元素不存在 / 无实现入口 ⇒ `is_error` 并透传 `ApiError` 文案（「元素不存在」文案逐字等于基线形，零 `近似候选：` 行）。
- **`generate` = 渲染 → 保护 → 写盘（执行链三步，任一步失败即零写盘）**：① `archi::workspace_render(root)`（既有单点，纯读、零写盘、零 spawn）——它的 `Err` 面 SHALL 含三支：读盘失败 / 模型结构性错 / **元素根重复**（同根 / 同入口在装载期以 `duplicatePath` 停摆，见 `desktop-archi-model`「结构诊断十一类分工与不 panic 纪律」），三支一律走本工具的 `is_error` 且零写盘，文案由 `ApiError::message()` 透传（MUST NOT 在执行体内另拼一份「根重复」判据）；② 对**每一份**目标文件过**同一** `ProtectRules`（规则序与首命中即拒归 `desktop-write-protection`）；③ 全部通过后调端口 `ArchiContext.writer` 的 `write(root, files)`，实现委托 `archi_runtime::api_artifacts::write_artifacts`（唯一写盘单点）。MUST NOT 在执行体内重实现渲染、比对或写盘，MUST NOT 出现第二份 `fs::write` 生成物。
- **`generate` 响应三字段**：`{ written: string[], unchanged: string[], conflicts: [{ path, reason }] }`（repo 相对 POSIX 串）。`conflicts` 非空 ⇒ `written` 与 `unchanged` 皆空（整批拒绝、零写盘），工具仍返回 `Ok`（冲突要 agent 转告用户处置，不是 run 的错误）。该形状 SHALL 在**工具响应层**拼装：`ArchiApiWriteOutcome` 与 IPC DTO 逐字不变，MUST NOT 为它新增 DTO 字段或枚举。
- **幂等**：字节相同的目标计入 `unchanged` 且不重写（`mtime` 不动）；生成器**从不删除**文件（孤儿生成物只由检查命令报告）。
- **零产出是正常**：`render_all` 对「`path` 为空 / 无 `<叶段>.schema.json` / 接口面留白（无 op 无类型无透传）/ **入口未解析**（`entry` 未声明或不在盘）/ 入口形态非法」的元素一律跳过 ⇒ 新模块在起草期零产出常见，MUST NOT 以 `Err` 表达。**「入口文件不在盘」本身不构成零产出成因**：元素声明了 `entry` 即由生成面信任并从声明派生落点（契约先行的新模块因此有产出，见 `desktop-archi-api`「生成物落点与入口查找」的双消费面）。
- **档位与归属（本变更换面）**：两动作同属 `ToolTier::Write`（`default` 档拒绝，`acceptEdits` / `bypassPermissions` 放行，与 `write` / `edit` 同档）、`ToolExec::Archi`、无路径参数（`tools::input_path` 对其恒 `None`，沙箱改写面原样返回）。`bootstrap` 随 `generate` 归写面——**起草与落盘不被档位切开**（两处登记相位在 `default` 档下本来也不能写盘）。写入保护只对 `generate` **有射程**（执行体内逐份判定），MUST NOT 因「无 `path` 入参」判在射程之外；`bootstrap` 零写盘、零保护射程。
- **改名不引入目录派生别名**：`archi_contract` 作为**工具名**与 `foundation` 侧「全包零 `archi_contract` 符号」的转发别名扫描互斥——本批 SHALL 把该扫描的判据收窄到它真正的对象（`archi_contract_dir` / `archi_contract_rel_dir` 两项目录派生符号），MUST NOT 借改名新造任何 `archi_contract_*` 派生函数（契约目录仍复用 `archi_models_dir`，归 `desktop-archi-api`）。收窄只动测试的判据面，产品面零字节改动（见 Module Contract 的 `Backend.Core.Foundation`）。
- **写作范围封闭**：`generate` 只写两类生成物（入口同级 `.i.rs` / `.i.ts`），MUST NOT 写模型 TOML、MUST NOT 写接口定义或契约文档（后者归 `write` / `edit` 与写闸）；`bootstrap` 不写任何文件。
- **上下文缺席**：端口未装配（生产不可达）或 per-turn 上下文缺席 SHALL 以 `is_error` 回灌，MUST NOT panic、MUST NOT 静默成功。
- **描述面（`mount.rs`）SHALL 含六句，且 MUST NOT 省略任意一句**：

  ① **起草**：`bootstrap` 按元素 FQN 出 schema 骨架与 doc 骨架两份草稿，是新建 / 补接口的第一步（`element` 必填、零写盘）；
  ② **用法与响应**：`generate` 按当前模型的契约渲染并写入两类生成物，幂等（字节相同即不重写、不动 `mtime`），返回 `written` / `unchanged` / `conflicts`；
  ③ **零产出**：入口未解析（目录型根未声明 `entry` 且候选全不落盘）/ 接口面留白 / 未写接口定义的元素不产生生成物——零产出是正常，不是失败（已声明 `entry` 而文件尚未落盘的新模块**会**产出，不在此列）；
  ④ **孤儿**：生成器从不删除孤儿生成物，`orphaned` 非空属常态，MUST NOT 为了清空它去手改生成物；
  ⑤ **覆盖风险**：生成会覆盖同名 `<入口主干>.i.*`——调用前先 `git status` 确认工作树干净，以便意外可 `git restore` 回滚；
  ⑥ **冲突处置**：`conflicts` 非空即被写保护拒绝、整批零写盘；把冲突报告给用户，MUST NOT 换工具重试。

  描述 MUST NOT 内建本仓专用命令名（生成命令归属各仓文档面）、MUST NOT 把 `.schema.json` 说成生成物、MUST NOT 出现 `remedy` 一类处置政策位。

#### Scenario: 生成成功且第二次幂等

- **WHEN** 在 `(dev-design, executor)` 会话中连续两次调用 `archi_contract(action = "generate")`
- **THEN** 第一次的 `written` 与盘上实际变化一一对应、第二次 `written` 为空且全部目标进 `unchanged`；两次调用期间未变化的生成物 `mtime` 不变；响应的三个键恒在场

#### Scenario: 零产出三成因不被当作失败

- **WHEN** 对「模型有元素但没写 `.schema.json`」「schema 在盘但 `properties` 与 `$defs` 皆空」「schema 有 op 但入口未解析（未声明 `entry` 或 `entry` 不在盘）」三类元素调用 `generate`
- **THEN** 三次均返回 `written = []` 与 `unchanged = []`、`is_error` 为假；磁盘零变化；坏模型（结构错）才走 `is_error`
- **AND** 对照第四例：schema 有 op、元素**显式声明了 `entry` 而该文件尚未落盘** ⇒ 产出该入口同级的 `.i.*`（`written` 非空）——此形态不属零产出（见 `desktop-archi-api` 的双消费面）

#### Scenario: 冲突整批零写盘

- **WHEN** 应生成集里任一份目标命中用户 `write_protection.files` 规则（其余不命中）时调用
- **THEN** `conflicts` 恰含该份及其 `reason`，`written` 与 `unchanged` 皆为空数组，**命中之前的其它目标也不写**（磁盘字节零变化）；工具返回 `Ok` 而非 `Err`

#### Scenario: bootstrap 双草稿且零写盘

- **WHEN** 调用 `archi_contract(action = "bootstrap", element = "App.Auth")`，并在调用前后比对架构域字节
- **THEN** 返回 `{ schema, doc }`：`schema` 含 `$id` / `title` / `properties` 占位与 `$defs`，`doc` 只有 H1 + 一句指引（形态归 `desktop-archi-api`）；磁盘逐字不变；缺 `element` 或元素不存在 ⇒ `is_error` 且文案点名成因

#### Scenario: bootstrap 在 default 档被拒

- **WHEN** 分别以 `permissionMode = default` 与 `acceptEdits` 在两处登记相位调用 `archi_contract`
- **THEN** 前者两动作均被档位拒绝（`permission_denied`，与 `write` 同款）、不触执行体；后者两动作放行并执行；`bootstrap` MUST NOT 因「不写盘」而留在只读档

#### Scenario: 动作词汇与互斥

- **WHEN** 以 `action = "check"`（旧 `archi_api` 动作）、`action = "generate"` 同时给 `element`、缺 `element` 调 `bootstrap` 分别调用
- **THEN** 三者均 `is_error`：首者点名 `bootstrap` / `generate` 两值并指路 `archi_check`；中者点名 `generate` 与 `element` 互斥；末者点名 `element` 必填；三例零写盘

#### Scenario: 端口缺席与坏模型各自可辨

- **WHEN** 分别在端口未装配的上下文调用 `generate`、在模型被写坏后调用、在模型含一处重复元素根时调用
- **THEN** 三者均 `is_error`：前者文案点名装配缺失；中者诊断带 `file:line`；后者文案含「元素根重复（共 N 处）」与两侧 FQN。三例均零写盘（响应不带 `written` 键——**不是空数组**）、进程不 panic、run 不中断

#### Scenario: 描述面六句与写作范围

- **WHEN** 审查 `mount.rs` 中 `archi_contract` 的定义与描述
- **THEN** 描述含起草指路、用法与三字段、零产出正常、孤儿常态、覆盖风险与 `git status`、冲突处置共六条语义；描述内零本仓命令名（`api:export` 一类零命中）、零「`.schema.json` 是生成物」表述、零 `remedy`；`parameters` 为 `action` 二值 + `element` 可选，`required = ["action"]`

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

- **`(proposal, executor)` 的两个撤格（本变更）**：`archi_contract` ❌——写权分工把接口定义与生成物归 dev-design / code-analyze（见 `desktop-phase-prompts`「桌面端特性适配」的拓扑 / 登记两段 handoff），本相位没有可起草 / 渲染的东西；接口面的键名摘要经 `archi_detail` 的 `assets.interface` 仍可见。`archi_trace` ❌——影响面分析不是本相位的职责，`archi_resolve` 的一跳邻居足够支撑范围收敛。六个留格为 `detail` / `search` / `resolve` / `check` / `element` / `relation`（拓扑与登记预测都要写）。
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
- `phase` / `role` SHALL 取自既有 provenance `source_ref` 定式 `{change_id}/{phase}/{role}/{attempt}`（不新增契约字段）；解析 SHALL 取尾三段的定式。
- 解析不出该定式（畸形 / 短段 / 未知 phase）SHALL **fail-closed**：零 archi 工具。
- 相位矩阵 SHALL 只对 `source = "change"` 生效（archi 来源臂不查矩阵、恒八工具全开）。
- `source = "explore"` 臂的 **archi 面 SHALL 恒为空**（逐字沿用）；其余**非 change、非 config** 来源 SHALL 恒「七内建全量 + 零 archi 工具 + `ask = Generic`」的显式构造。
- **change 臂的知识段**：`source = "change"` 会话在 `model_write_lock(provenance) == None`（即三处写权相位）时 SHALL 注入**同一份**架构会话知识（单来源）；其余相位（含 `implement/executor`）SHALL 保持 `preamble = None`。判据 MUST NOT 另立一份矩阵命中判定。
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

### Requirement: archi 工具档位归属与成员校验（五只读 + 三写）

八个 archi 工具 SHALL 按读写面分两档：`archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check` 归 **只读面**（挂载清单 `sdk/mount.rs` 中准入档 SHALL 为 `ToolTier::Read`，`policy::allows` 对三档——`default` / `acceptEdits` / `bypassPermissions`——**全部放行**）；`archi_element` / `archi_relation` / `archi_contract` 归 **写面**（准入档 SHALL 为 `ToolTier::Write`：`default` 档拒绝，`acceptEdits` / `bypassPermissions` 放行，与 `write` / `edit` 同档）。MUST NOT 为任一 archi 工具引入单独的放行名单（准入判据单点在挂载清单的准入档）。

以下既有语义 MUST NOT 变化：

- **成员校验先行**：调用名 ∉ 本轮实际下发 definitions 即 `SystemNotice{subtype:"tool_unavailable"}` + `is_error` ToolResult 回灌，run 不中断、不触执行体；
- **路径沙箱不介入**：八个工具无路径参数，`sandbox` 改写面对其恒原样返回（MUST NOT 因缺 `path` 字段报错；两写工具的落点由 `file` / 父元素推得，`archi_contract` 的 root 取 per-turn 会话 cwd，`tools::input_path` 对三者恒 `None`）；
- **写入保护按面分**：五只读工具为读面，`write_protection` 的守卫 MUST NOT 拦截；三个**写**工具写盘前 SHALL 过同一 `ProtectRules`——两模型写工具在落点解析之后按目标文件判定，`archi_contract(generate)` 在写盘前**逐份**判定应生成物（任一份命中即整批拒绝），`archi_contract(bootstrap)` 零写盘因而零保护射程（细则归 `desktop-write-protection`「会话级写入禁区（相位锁）」）；
- **未知工具仍拒**：词汇外的工具名在任何档位一律拒绝（封闭清单语义不变）。
- 工具执行上下文 SHALL 经 `LoopTurn` 的 per-turn 上下文路由（root + 模型读面 + 生成物写盘端口），MUST NOT 把 store 句柄塞进七通用工具的 `execute` 纯函数签名；上下文缺席 SHALL 以 `is_error` 回灌（生产不可达）。铸造判据 SHALL 为「本轮名字清单含任一 archi 工具名」（**八名**逐一在场判断：`detail` / `search` / `resolve` / `trace` / `check` / `contract` / `element` / `relation`，MUST NOT 漏掉新增两名）。

#### Scenario: 默认档放行五个 archi 工具

- **WHEN** 以 `permissionMode = default` 在矩阵命中相位调用 `archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check`
- **THEN** 五者均放行并执行（无 `permission_denied`）；同档调用 `write` 与 `archi_element` / `archi_relation` / `archi_contract` 仍被拒（只读面未扩宽）

#### Scenario: 写工具在非默认档放行且先过成员校验

- **WHEN** 以 `permissionMode = acceptEdits` 在矩阵命中相位调用 `archi_element` / `archi_relation` / `archi_contract`；另在矩阵**未命中**相位以同一档位调用三者
- **THEN** 前者放行并执行；后者被成员校验拒绝（`tool_unavailable` + `is_error`，run 不中断、执行体零调用）——档位与成员校验是两道独立闸，任一不通过都不落到写盘

#### Scenario: 矩阵外调用被成员校验拒绝

- **WHEN** 在 `(test-gen, executor)` 会话中模型幻觉调用 `archi_search` 或 `archi_check` 或 `archi_contract`
- **THEN** 收到 `tool_unavailable` + `is_error` ToolResult 回灌，run 不中断、执行体零调用

#### Scenario: 沙箱与写入保护按面分

- **WHEN** 在八个 archi 工具被下发的会话中审查 `sandbox` 改写与写入保护判定
- **THEN** 八个均原样通过沙箱（无 `path` 入参）；五只读工具零保护射程，三个写工具受保护判定约束（`archi_contract` 仅 `generate` 逐份判定，`bootstrap` 零写盘）；受保护文件的 `write` / `edit` 行为逐字不变

#### Scenario: 挂载清单项数

- **WHEN** 审查 `mount::registry()` 的项数与归组
- **THEN** 恰 **19** 项：七内建 + `create_explore_note` + 五 archi 只读 + 三 archi 写 + 两 DB 只读 + `propose_config`；五只读项 `ToolTier::Read`、三写项 `ToolTier::Write`，八个 archi 项均 `ToolExec::Archi`（计数逐字不变，只有成员换面）

### Requirement: 模型 = 源码（两条写入口与写纪律）

架构模型文件 SHALL 与源码同权：agent SHALL 直改 `<archi_dir>/graph/model/*.toml`。**写模型有两个入口，MUST NOT 存在第三个**：

| 入口 | 形态 | 失败语义 | 定位 |
|---|---|---|---|
| 专用写工具 `archi_element` / `archi_relation` | 结构化参数面（`desktop-archi-agent`「archi 写工具面」） | **坏文本不可产出**：渲染 → 重解析自证 → 回读一致，任一失败即 `Err` 且零落盘 | **canonical**：键形 / 值域 / 祖先 / 计数 / 契约告警全在工具里 |
| `write` / `edit` 手改 | 自由文本 | **写坏模型仍是合法状态**：由读取面报错（结构诊断 `file:line`、画布停摆、`archi_preclose` 兜底） | **second path**：工具表达不了的（批量整理 / 同层手排序）才用，改完必须自查 |

两条与文件序相关的边界 SHALL 与本表同批成立：

- **子树连续与关系组连续由写面维持**：专用写工具的产出恒满足「父先于子 / 子树连续 / 同一 `from` 组连续」（见 `desktop-archi-model`「写入序不变量」）；手改拆开的子树 MUST NOT 被承诺长期保留——下一次工具写会把它合回原位（同层兄弟的手排相对序则被保留）。
- **手改的正当余量 = 批量整理与同层手排序**：MUST NOT 把手改的适用边界再表述为「重排文件」——整份文件的规范化已由每次工具写承担。

写权（谁能写）与写入口（怎么写）是两件事，MUST NOT 混说：

- **写权 SHALL 有且只有两条通路**，且**通路 A 按相位收窄**：

| 通路 | 触发面 | 执行根 | 确认时机 | 归属能力 |
|---|---|---|---|---|
| A（既有，按相位收窄） | change 流程相位会话——**仅 `phase ∈ {proposal, dev-design, code-analyze}` ∧ `role = executor`** | `detail.worktree` | 回合末归档确认面（模型区块 + 冲突分流） | `desktop-change-archive` |
| B（既有） | 架构页通用会话（`source = "archi"`），不限相位 | workspace root（主仓，`cwd = null` 回落） | 事后 `git diff` 评审 + 用户手动刷新校验 | `desktop-archi-chat` |

- **写权是强制面问题，不是工具面问题**：`archi` crate 全程只读盘（模型唯一落盘点是 `write_atomic` 单点），故「写入口」才分工具 / 手改两种；写权政策实做是**掐掉其余相位对模型目录与契约资产目录的射程**——由会话级写入禁区（第三规则来源）承载，见 `desktop-write-protection`「会话级写入禁区（相位锁）」。两写工具只在写权放开的相位下发（矩阵与写权锁同集，见「archi 工具面注入与 (phase, role) 矩阵」）；MUST NOT 出现「有工具但无写权」或「有写权但无工具」的错配。
- **契约资产（`models/**`）同属写权面**：接口定义（`.schema.json`）与模块文档（`.md`）SHALL 与模型同相位开放——可写 ⟺ 架构页会话 ∨（`proposal` / `dev-design` / `code-analyze` 的 `executor`）；实现相位对该目录的手改由**会话级相位锁**拒绝（锁面表与拒串归 `desktop-write-protection`）。理由：`apiMissing` / `apiSignatureMismatch` 是唯二 `error` 档判据，「改契约迎合代码」必须从结构上不可达，否则 `error` 档名不副实。**相位锁不是写前校验**：它按相位掐通路、不判文本自洽——写权相位内用 `write` 写坏一份 `.schema.json` 仍由写闸拒绝（坏文本零落盘），写坏模型仍由读取面报错。
- **两条失败语义 MUST NOT 混为一句**：写工具面 MUST NOT 产出坏文本（自证链使它结构上不可达）；手改面 MUST NOT 因加工具而收紧——**写坏模型仍由读取面报错**（`archi_detail` 的结构诊断带 `file:line`、画布停摆态、`archi_preclose` 读数）。MUST NOT 把「写盘前校验」当写权护栏（`write` / `edit` 对**接口定义文件之外**的一切路径零预校验是既有承诺）。
- **两条推论（政策是绝对命题，不是步骤枚举）**：
  - **`dev-design/evaluator` 被锁**：白名单按 `(phase, role)` 而非 phase——评审批次不写模型、不写契约。
  - **`explore` / `debug` 也被锁**：两者不是「步骤」，但政策覆盖一切来源；explore 的 `edit` 只服务笔记，锁模型零损失。
- **不依赖运行时审批**：写盘那一刻 MUST NOT 要求用户确认（工具分派链只有 `deny`，无挂起等确认能力）。通路 A 的设计权由「回合必须人工确认」承载；通路 B 的设计权由事后 diff 评审 + 手动刷新可见性承载（MUST NOT 承诺写盘前拦截）。
- **内置锁面仍不纳入**：`<archi_dir>/graph/model/`、契约资产 `models/**` 与架构域配置 MUST NOT 进入 `write_protection` 的**内置**锁面（内置规则是相位无关的绝对路径 glob，纳入即等于两条通路都改不了）；相位条件的锁 SHALL 走**会话级**规则面（见 `desktop-write-protection`「会话级写入禁区（相位锁）」）。
- **两通路并存，互不替代**：MUST NOT 因通路 B 存在而移除通路 A（change 侧 worktree 隔离 + 归档确认仍是「改动随 change 一起评审」的唯一形态）；亦 MUST NOT 因通路 A 收窄而收紧通路 B（架构页会话的用途恰是「不进 change 也能维护模型与契约」）。
- **场景归属**：冷启动生成骨架 / 增量维护（新增或重构模块）/ 按现状补声明 / 直接修复图或文档错误，四类场景 SHALL 可走任一条通路（走 change 时落写权相位，走架构页时落通用会话），MUST NOT 强制单一入口。非白名单相位遇到「模型或契约该改」的需求 SHALL 把需求写进产物（design / tasks）并停止写入尝试，MUST NOT 尝试绕过。
- **新元素缺省档**：两入口生成的新元素均缺省 `gate = "off"`（ratchet 逐块收紧）。
- **通路 B 的边界（软约束，非写入面强制）**：会话知识 SHALL 要求「禁止修改架构目录之外的文件（源码 / 配置 / 脚本 / 域外文档一律不改，用户要求亦不越界；生成物重生成除外）」，但写入面 MUST NOT 为该约束设硬隔离——该缺口 SHALL 在能力 spec 中如实留痕，MUST NOT 被表述为「会话只能改模型」。
- **生成物同权但有专用写工具**：`.schema.json` **不是生成物**（它是手写真相，走 `write` / `edit` + 写闸），生成物只剩 `.i.rs` / `.i.ts` 两类。两类生成物 SHALL 有专用写工具 `archi_contract(action = "generate")`（渲染 → 逐份保护 → 端口委托写盘单点，见「archi_contract 契约产物工具」）——它是生成物的 **canonical** 入口；`write` / `edit` 手改生成物仍**零写前校验**、仍只有事后兜底（零 diff 门 + 契约面板），会话知识仍要求「MUST NOT 手改生成物」。两模型写工具的 `file` 只接受模型声明目录一级 `*.toml`，射程 MUST NOT 扩到生成物；`archi_contract` 的写盘射程 MUST NOT 扩到模型或契约（其 `bootstrap` 动作零写盘）。
- **手写接口面有一处显式写前校验（唯一例外）**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时 SHALL 先过接口校验（坏文本 `Err` 零落盘，见 `desktop-agent-execution`「`write` / `edit` 的接口定义写闸」）。该例外 MUST NOT 被读成写权护栏或保护面：它只判「文件级自洽」，与谁能写无关；手改通路对**其余一切文件**（含 `.i.*` / 模型 TOML / 普通源码）仍零预校验。

#### Scenario: worktree 内直改模型成功（白名单相位）

- **WHEN** agent 在 `dev-design/executor` 会话中用 `write` 新建 `<archi_dir>/graph/model/03-billing.toml`，或用 `edit` 修改既有模型的 `gate` 行
- **THEN** 写入成功（会话级锁未在位、内置锁面零命中、无额外校验插口）；随后读取面解析出该改动，主仓模型零变化

#### Scenario: 白名单外相位写模型被拒

- **WHEN** `implement/executor` / `code-review/evaluator` / `dev-design/evaluator` 会话对 `<archi_dir>/graph/model/*.toml` 调用 `write` 或 `edit`
- **THEN** 拒绝串含路径、工具名、指路（写进 design / tasks 并停止写入，或改用架构页会话）与「不要改用其他命令或工具尝试绕过」；run 不中断、文件零变化

#### Scenario: 白名单外相位写契约资产被拒

- **WHEN** `implement/executor` 会话对 `<archi_dir>/models/<分层…>/<叶段>.md` 或同目录 `.schema.json` 调用 `write` / `edit`
- **THEN** 一律拒绝，拒串为**契约专用**那份（携路径与 `%t`、「在本会话相位不可写」、两条出路：契约对就改代码追上契约 / 契约不可实现就停下述冲突并等待后续裁决、或改用架构页会话、「不要改用其他命令或工具尝试绕过」）；run 不中断、文件零变化；同一会话写 `.i.*` 仍放行（锁面只到 `models/**`）

#### Scenario: 主仓直改模型成功（架构页）

- **WHEN** agent 在架构页通用会话（`cwd = null` → 主仓根）内用 `write` / `edit` 改 `<archi_dir>/graph/model/*.toml`（或同域的 `.schema.json` / `.md`）
- **THEN** 写入落在主仓该文件（会话级锁未在位、内置锁面零命中、无额外校验插口）；随后同 workspace 的 `archi_detail` 与画布取数读到该改动，改动保持未提交由用户 `git diff` 评审

#### Scenario: 手写接口面是唯一预校验面

- **WHEN** 分别以 `write` 落一份坏 `.schema.json`、一份坏模型 `*.toml`
- **THEN** 第一者 `Err` 零落盘（写闸）；后两者原样落盘、由读取面 / 零 diff 门报错（写前零校验不变）

#### Scenario: 生成物只两类且有专用写工具

- **WHEN** 审查写纪律文本与生成物清单
- **THEN** 只点名 `.i.rs` / `.i.ts` 两类；`.schema.json` 被表述为**手写真相**（走 `write` / `edit` + 写闸），MUST NOT 与两类并列；两类生成物的 canonical 入口为 `archi_contract(action = "generate")`，且文中零「MUST NOT 存在专用写生成物工具」一类绝对禁令、零 `archi_generate` 旧名

#### Scenario: 写坏模型不阻断写盘（手改面）

- **WHEN** agent 用 `write` / `edit`（不是写工具）写出语法错的模型文件（白名单相位或通路 B）
- **THEN** 写盘成功；随后 `archi_detail` / 画布数据返回结构诊断（`is_error` / 停摆态）且进程不 panic；收口时 `archi_preclose` 读数含该结构错

#### Scenario: 写工具面不可产出坏文本

- **WHEN** 以任何合法入参调用 `archi_element` / `archi_relation`，并构造一个会渲染出诊断的边界（如 `apis = [""]` / 非法 `path` 形态）
- **THEN** 一律 `Err` 且**零落盘**（自证链在交文本之前拦下），盘上字节零变化；该失败语义不得被表述为「与手改面相同」

#### Scenario: 两入口并存且无第三条通路

- **WHEN** 审查执行面工具清单与写模型入口
- **THEN** 写模型恰有两个入口（专用写工具 canonical / `write`+`edit` second path），工具面在写权相位下发两个模型写工具且在非写权相位零下发；MUST NOT 存在第三条通路（如独立 IPC 写命令或画布写入口，含任何 `archi_sort` 一类手动排序入口）；`archi_set_gate` 与写工具共用同一 `plan_element_upsert`（同实现 ⇒ 同文本）；`archi_contract` MUST NOT 被计为写模型入口（它只写两类生成物，`bootstrap` 零写盘）

#### Scenario: 手改与写面对文件序的分工可辨

- **WHEN** 审查本 requirement 的手改出口表格行与两条「文件序边界」（骨架 md 侧只保留简写「工具表达不了的才手改」）；随后用 `edit` 把某元素的子表搬到其父之前，再调一次 `archi_element` 改该元素的 `summary`
- **THEN** 本条把边界表述为「批量整理 / 同层手排序」并写明子树连续与关系组连续由写面维持（「重排文件」不在其中）；子先于父不产生结构诊断（`orphanHierarchy` 判「父是否声明」，不判顺序）；`archi_element` 的响应 `reordered.moved ≥ 1`，块回到父的子树区间内

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**：三资产分工 + 模块文档要点 + 拓扑 / 登记两层 + 设计顺序 + 三条不可越界 + 工具面 + 留给判断：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景」（理由）。文档以跨 api 视角写、不按单个接口叙事；单个 api 的语义与约束归 schema 描述位。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。
- **模块文档要点（C）**：文档五类内容——定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界，含不归它管的事项）/ 模块内共识（错误处理、并发、生命周期、命名）/ 关键状态、枚举与配置 / 特殊场景（条件 → 反应，按 Q&A 记）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进 schema 描述位（如 `x-function.description`），类型与签名形状由 schema 承载，文档只写跨 api 的取值语义、默认值与迁移条件。
- **拓扑 / 登记两层**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字，分 `apis`（跨边使用的导出名）与 `types`（跨边引用的类型名）两类；关系方向 = `from` 依赖 `to`）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 元素身份是 FQN、目录只是布局；`summary` 写一句话定位、`desc` 写关系原因，展开的理由与场景归模块文档。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（模块文档）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由（模块级）**——`x-function.description` 写单个 api 的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标：文件或目录 → 归属 · 资产在盘 · 缺口 / `archi_check` 判定：哪里违反判据）；**两格例外**（`archi_trace` 追依赖与影响面 / `archi_contract` 契约产物起草与生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读六件」、MUST NOT 用相位名 / 检查点排布教学；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物 → `archi_contract`。**读法**：接口看键名即定义、不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑；**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_detail` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_contract` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_check` 非空即逐条修（给范围缩小）；`archi_contract`（`bootstrap`）查契约草稿仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude` / `pathRules`，非法由 `archi_check` 点名。生成物只有两类（入口同级 `.i.rs` / `.i.ts`），由接口定义渲染——架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；**`api` 两态：`declared` 承诺接口面、`none` 显式无接口面；留白 = 空 schema 在盘，schema 文件不在盘 = 缺失，两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `gate` / `kind` 的值域与缺省档 SHALL 由工具面承载（参数 `description`）；`api` 两态语义以散文句进骨架（`declared` / `none`），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）——`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属**工具面纪律句**（写工具参数 `description`），不是值域行；判据长表 MUST NOT 复制进知识文本。
- **`path` / `entry` 的语义句 MUST 在骨架内**：骨架 SHALL 含「`path` = 元素覆盖哪些代码（目录或文件，模块必填、可多条）」与「`entry` = 元素的唯一出入口，三态：省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内」两句；MUST NOT 出现 `domain`、`INDEX.toml`、「入口三态解析链（约定默认）」三类词——`kind` 只剩三值，入口不再由盘面约定推导。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**，枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**判据档位与检查点知识 MUST NOT 进骨架**。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案同批更新。**净减来源是本轮删去 `archi_scaffold` 词典指路与「读五件」并列**：超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一。
- **尽力增强、不炸 run**：知识拼装失败 SHALL 降级为 `preamble = None`，MUST NOT 让发起点 `Err`、MUST NOT 中断 run；知识文本 MUST NOT 含 `<>` 一类占位符。
- **单条 System**：该知识 MUST NOT 以独立第二条 System 消息下发。

#### Scenario: 七段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含七段语义：三资产分工（含「文档是产品面」）、模块文档要点（五类内容 / 跨 api 视角 / 段名自定）、拓扑 / 登记两层（含可读出判据、关系方向与 `apis` / `types`、身份是 FQN）、设计顺序（跨相位）、三条不可越界（文档不列接口 / schema 不写理由 / TOML 不造空元素）、工具面（**全相位读四件**的「何时用」+ **两格例外**（`archi_trace` / `archi_contract`）+ 写两件的「参数面即字段清单」+ 探索顺序 + 读法 + 可用性 + 手改出口一句 + 自检纪律）、留给判断 + 兼容（`api` 两态与留白 ≠ 缺失）；MUST NOT 出现语法教学段

#### Scenario: 语法知识零残留

- **WHEN** 对骨架做机械检查
- **THEN** 零示例 TOML 围栏（` ``` ` 计数为 0）、零 `[element.` 前缀、零字段值域行、零结构诊断词（`orphanHierarchy` / `dependsOnAncestor` / `invalidValue` / `unknownField` / `missingField` / `syntaxError` 全零命中）、零 `entry` 三档长表

#### Scenario: 三条不可越界逐条在场

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；「文档不列接口」句含「导出名 / 签名 / 类型形状」，schema 句含「模块级」与「失败条件」，TOML 句含「`path` / 边 / 导出」；`x-` 面封闭**五项逐名**在场；「空 schema」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 五项枚举有机械守卫

- **WHEN** 从骨架的 `x-` 面枚举里删掉一项（如删 `x-constructor`）后跑知识语料测试
- **THEN** 测试红（`指令表收窄且新行集可判` 的 needle 集逐名核对两新键的带反引号原样文本）；恢复该项后绿——枚举本身不得只靠人眼守

#### Scenario: 手改出口是永久内容

- **WHEN** 审查骨架「工具面」段的最后一句
- **THEN** 该句含三要素：①「工具表达不了的才手改」的适用边界；②「改完必须自查」（点名 `archi_detail`）；③ 坏模型由读取面报错（带 `file:line`）；MUST NOT 被表述为过渡措施或待删项；且句内不含「重排」一类已被写面接管的动作

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两写工具的 `parameters`
- **THEN** 骨架零值域行；`gate` / `api` 的合法值与缺省档在 `archi_element` 的对应 `description` 内逐值在场（由 `ALL` 派生）；`kind` 三值语义在枚举描述内逐值在场——「散文删掉的」都能在工具面查到

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进（七工具面 + 八 archi 工具不变），MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_check` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_detail` 带 `file:line`」「契约面可调 `archi_contract`（`bootstrap` / `generate`，**仅已下发该工具的会话**）」「生成物过期调 `archi_contract` 重生成、MUST NOT 手改生成物（**仅已下发该工具的会话**）」「接口看键名即定义、文档正文必须整读」「工具面以本会话实际下发为准」六条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 + 接口两条同目录资产）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述（它属 `desktop-archi-api` 与后续 change 的判据面）；零「object 等同 JSON 对象」的复述；字节门限按重测值同批冻结

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「关系方向 = `from` 依赖 `to`」「`apis` = 跨边使用的导出名 / `types` = 跨边引用的类型名」「元素身份是 FQN」「`summary` 一句话定位 / `desc` 关系原因」；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 判据与相位知识不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零四原则 / 零「元素有代码 ⇒ error」/ 零「哪几个相位跑架构检查」类表述；零 `archi_check` / `apicheck` 一类步名与报告版本号——**工具名 `archi_check` 本身只在工具面段作为工具名出现，MUST NOT 被读成步名**；`x-` 面五项枚举仍逐名在场

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）与两件写工具（`archi_element` / `archi_relation`）逐名在场；`archi_trace` / `archi_contract` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），MUST NOT 出现「读六件」式并列、MUST NOT 写成无条件可用；含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；含「工具面以本会话实际下发为准」「接口看键名即定义、文档正文必须整读」「生成物两类由接口定义渲染」；`archi_scaffold` / `archi_api` 零命中；骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`

#### Scenario: 知识文本三值且无索引

- **WHEN** 取架构会话知识文本并检查封闭词汇与遗留概念
- **THEN** 含 `kind` 三值语义与 `api` 两态语义（`declared` / `none`）；`domain` / `INDEX.toml` / `archi_scaffold` / `archi_api` 零命中；`gate` 三值与结构诊断全量词表不出现

### Requirement: 检索面纪律与迁移边界

`archi_search` 与 `archi_detail` 两个只读工具面 SHALL 守住三条迁移边界，使将来的「模块入口文档逐步替代 `openspec/specs/`」迁移不被本期实现反向锁死：

| # | 边界 | 理由 |
|---|---|---|
| 1 | 检索语料不读 `openspec/specs/` | 一旦纳入，用户会开始写「给 archi 看的 spec」，迁移被反向锁死 |
| 2 | 检索与工具响应不返回文档正文 | 正文按路径自取（agent 用 `grep` / `read`，前端用 `read_file`）；返回正文会让工具响应体随文档膨胀且与单结果字节上限冲突 |
| 3 | 不提供跨元素的文档反向索引 | 反查「这份文档描述哪些模块」不在本期，避免用户开始写「给 archi 看的文档」 |

- **语料面封闭**：检索语料 SHALL 恰为「`path` 非空元素的在盘资产」两条固定规则——在盘 `<叶段>.md`（文档）与在盘 `<叶段>.schema.json`（接口）；MUST NOT 新增第三条来源（不出 `specs`、不出 `decisions`、不扫元素 `path` 目录内的散落 md、不扫 `<archi_dir>` 其它子树、MUST NOT 读模型 `doc` 字段——`carrier_path` 已退役，载体派生不再存在）。两条规则都与 `api` 状态无关。
- **正文不返回（结构性成立）**：`ArchiSearchResult.doc` 只承载**路径字符串**（文档与接口各一条规则），模型 `doc` 字段只承载一条路径串——字段里没有 `title` / 摘要 / 正文 / 行区间的容身之处，故「不返回正文」不靠纪律而由形状保证。
- **反向索引零预铺**：MUST NOT 引入「文档 → 元素集合」的索引、缓存或 IPC；`grep` 与文件树是反向查找的既有面。
- **零 `specs` 读取路径**：产品源码 MUST NOT 出现 `openspec` 路径拼接（路径一律经 `foundation::layout`），本能力 MUST NOT 引入 `spec ↔ element` 映射。
- **「模块入口文档替代 specs」的迁移**（含 acceptance 可断言结构与归档 `SpecSync` 增量合并语义的对应物缺失问题）需独立变更裁决，本期零预铺。

#### Scenario: 检索不命中 specs 内容

- **WHEN** `query = "archi"` 且 `openspec/specs/` 内某文件路径含该词、某入口文档亦含
- **THEN** 命中项只来自模型元素与资产路径（文档 / 接口两类）；`openspec/specs/` 下任何路径与内容均不出现

#### Scenario: 正文零承载位

- **WHEN** 审查 `ArchiModuleDetail.doc` 与 `ArchiSearchResult.doc` 的字段面
- **THEN** 前者是单一路径串或 `null`、后者是路径串数组；两者都没有 `title` / 摘要 / 正文 / 行区间字段，也无「内容」一类可选位

#### Scenario: 关联来源封闭

- **WHEN** 审查文档检索语料来源清单
- **THEN** 语料只取两条规则（在盘 `<叶段>.md` ∪ 在盘 `<叶段>.schema.json`），与 `api` 状态、`doc` 字段均无关；`decisions/**` 与元素 `path` 目录内的散落 md 都不在语料内，MUST NOT 出现来源分支

### Requirement: 知识分层与工具面同批移动

架构会话知识文本的内容面 SHALL 按**可判定性 × 时机**两轴分档，并把每一句的落档写进本能力（分层判据单点，MUST NOT 在别处另立一份分类）：

| 档 | 判据 | 承载 |
|---|---|---|
| **A 工具承载** | 机器能算 ∧ 动作后才需要 | 工具响应 / `Err`（MUST NOT 在知识文本里复述读数） |
| **B 上下文·一行指针** | 机器能算 ∧ 动作前就需要 | 知识文本**一行**，内容是「何时查哪个工具」或一个派生串 |
| **C 上下文·散文纪律** | 不可判定（语义 / 意图） | 知识文本散文 |
| **D 模板工具** | 不可判定 ∧ 动作后才需要（形态） | **本变更后为空档**——唯一的模板工具 `archi_scaffold` 已删，形态知识改由写工具参数 `description` 承载（归 A 档） |

- **A 类句子 MUST 携带工具指路且工具面确有该字段**：知识文本里每条「来自 A 档」的纪律 SHALL 点名承载它的工具（`archi_detail` / `archi_check` / `archi_contract` / `archi_resolve` / `archi_element` / `archi_relation`），且该工具的响应或 `Err` 面 SHALL 确有对应字段 / 判据。任一方向缺失（句子里点了不存在的字段、工具加了字段但句子没指路）即违约——由机械断言表守（一行为「纪律句关键词 → 工具名 → 工具面字段」）。
- **分层第一判据：工具可承载的知识 MUST NOT 留在散文**。某条知识若「机器能在动作前算出」且「写面是结构化的」，它 MUST 落在工具的参数 `description` / 响应 / `Err`（A 档），**MUST NOT** 以散文复述——散文里再写一份即「同一事实两份持有者」。语法知识的 C 档身份只允许残留于**手改面**（见补充规则①）。
- **四条补充规则 SHALL 逐条在案**：
  1. **形态错误不静默，失败面按入口分**：未引号点分表头 `[element.App.Auth]` 归 `unknownField`、**整份源解析失败**（全或无）；`metadata` 子表与内联表**等价**、零诊断。两者都有**行为**测试钉住（`parse/toml_test.rs` 的 `未引号点分表头被拒且不与合法形态合并` / `metadata子表与内联表等价` / `metadata子表成为唯一声明即缺kind`）。**归 C 档的依据**：手改面仍是自由文本 `write` / `edit`，结构诊断只在写盘后可得（动作前不可判定）；**结构化写面（`archi_element` / `archi_relation`）对工具通路消除了该前提**——工具渲染不可能产出未引号点分与点分嵌套，故这条知识在工具面是 A 档（由渲染与 parser 诊断承载），只在手改面残留为 C 档一句。MUST NOT 再表述为「会被静默读成另一个元素」或「`deny_unknown_fields` 不触发」。
  2. **写入定位必须留一行**：新元素的模型落点（默认父元素所在文件、可由 `file` 覆盖）与手写契约的落点（契约资产目录）都在动作前需要，且新元素的契约三路径为 `null`（`api.contractPath` 指不到不存在的东西）⇒ 归 B 档，各留一行。落点的**推演规则**归工具（`archi_element` 的 `file` 参数描述），骨架只留「工具负责落点」的指路。
  3. **`kind` 的「选哪个」不可脚本化，「三值语义」是词表**：判断面（容器 = `composite`、目录与单文件组件 = `module`、包根 = `package`）归 C 档；三值语义是封闭词表 ⇒ 归工具参数 `description`（`archi_element.kind` 的短形 + `path` 基数纪律），**模板工具已删，MUST NOT 再出现「词典」第二承载位**（MUST NOT 在散文里再抄一份）。
  4. **结构性事实归响应，不归散文**：祖先先声明（`orphanHierarchy`）与计数（`（N 元素 / M 关系）`）在写工具面分别是 `Err` 与响应 `counts`（工具重算并回填表头），故骨架 MUST NOT 写「子元素须先声明祖先」与「计数以工具读数为准并同批更新表头」两段——它们已是 A 档。
- **移动分层的原子性**：把某句从散文改判为 A 档时，**同批**必须落地「工具面确有该字段 / 判据」与「散文句替换为指路句」两半——只删不加（知识缺失）与只加不删（知识重复）同样违约。
- **本批的换面清单**（机械断言逐项在案）：键形与字段形态 → 写工具渲染 + parser `Err` 转述 + **各参数 `description`**（原 `archi_scaffold` 词典已删）；`kind` 三值语义 → `ElementKind` 枚举描述；层级与读数 → 写工具 `Err`（祖先）/ 响应 `counts` + 表头回填（计数）/ `archi_check` 报错点名（`config.json`）；保留面 = 职责、工具面指路、手改出口、留给判断。

#### Scenario: A 类句子逐句有工具可指

- **WHEN** 对知识文本的 A 档纪律句逐条取「关键词 → 工具名 → 工具面字段」三列核对
- **THEN** 每条纪律句都点到承载它的工具名，且该工具的响应 / `Err` 确有对应字段（`resolvedEntry` / `fileHash` / 结构诊断 `kind` + `file:line` / `counts` / 七条 `warnings`）；任一列为空即测试红

#### Scenario: 删掉的散文都能在工具面查到

- **WHEN** 逐条取本批换面清单（键形 / 字段形态 / `kind` 三值 / 祖先 / 计数 / `config.json`）在骨架里确认已无散文，再到工具面确认承载者在场
- **THEN** 六项全部两侧成立：骨架零残留、工具面有对应字段或判据（`archi_element` 参数描述 / `EditError` 判据 / 响应 `counts` / `archi_check` 报错）；任一侧缺失即红

#### Scenario: 只删不加即违约

- **WHEN** 从知识文本删掉字段形态段而未同时落地写工具的参数面与渲染自证（或反之：加了写工具但散文仍抄一份字段纪律）
- **THEN** 视为分层未完成——机械断言表对「换面清单」逐项要求两侧同时在场（工具面 + 指路句），单侧缺失即红

#### Scenario: 手改面的 C 档残留可辨

- **WHEN** 审查骨架里与形态有关的那句话
- **THEN** 只剩「工具表达不了的才手改、改完自查、坏模型由读取面报错（`file:line`）」三要素；MUST NOT 出现「子表 / 点分嵌套会被读成另一个元素」的假因果，MUST NOT 出现「`metadata` 必须内联表」的禁令，MUST NOT 出现键形示例与值域行

#### Scenario: D 档空态可辨

- **WHEN** 审查分层表与产品代码
- **THEN** D 档标注为「本变更后为空档」并写明形态知识改由写工具参数 `description` 承载；`archi_scaffold` 在工具清单、矩阵、知识文本、五份 prompt 内零命中；`SCAFFOLD_TEMPLATE` 一类模板常量在源码零命中

### Requirement: 关系种类知识文本的落点（consumer-kind）

`archi_scaffold` 退役后，master 的「关系种类的知识文本」不再有 `SCAFFOLD_TEMPLATE` 承载，SHALL 落在两处：`mount.rs` 的 `archi_element.relations[].apis` / `.types` 与 `archi_relation.apis` / `.types` 四处 `description`（值依赖 / 类型依赖的操作定义 + 「省略 = 不动，[] = 清键」），以及 `archi-knowledge.md`「拓扑与登记两层」段的关系方向句（两张清单按消费侧种类分工、用法与清单不符时改代码、glob / namespace / `export *` 不逐名对账产 `globImport`）。知识只给纪律句、不给词表；`SCAFFOLD_TEMPLATE` 与 `archi_scaffold` 相关的词典引用 MUST NOT 复活。

#### Scenario: 知识落点齐备

- **WHEN** 审查 `mount.rs` 的四处 `apis` / `types` 描述与 `archi-knowledge.md` 的关系方向句
- **THEN** 四处描述均为「值依赖 / 类型依赖」口径且保留「省略 = 不动，[] = 清键」；知识文本含「值依赖 / 类型依赖」与 `globImport` 导引；全仓零 `SCAFFOLD_TEMPLATE` 命中

### Requirement: 收口前引擎自检（架构判据读数）

archi 会话（装配层在 `SessionInjections.before_done` 置位 `ArchiPreclose` 档位）在**自然收敛**收口前 SHALL 由引擎执行一次架构判据自检，结果作为一条 `SystemNotice` 落转录并写引擎日志——**不回灌模型、不催轮次、不发新请求**：

- **唯一挂点**：只在 loop 的「无 tool_calls 且非 `pause_turn`」自然收敛支执行一次；空 choice / 输出截断 / 异常终局 / `stop_requested`（轮间 / 轮头 / 续跑间隙）/ `pause_turn` 续跑到顶五个出口 MUST NOT 执行（模型没给终答时读数无意义，停止是逃逸阀不能被拖慢）。
- **装配判据**：自检的装配 SHALL 由 `SessionInjections.before_done = Some(ArchiPreclose)` 档位表达，唯一置位点是 `source = "archi"` 臂（装配单点在 `compose::assemble_injections`）；MUST NOT 以 `preamble` 在场、`turn.archi.is_some()` 或工具名清单等旁证推断（config 臂同样生产 preamble；change 相位同样下发 archi 工具，皆会误命中）。知识降级（`preamble = None`）MUST NOT 影响自检装配——两者解耦。
- **触发两条件（析取）**：
  - **T1** 本轮写过架构域：`write` / `edit` 的 sandboxed `path`、`bash` 经 `protect::written_paths` 得到的写目标（复用同一提取面，MUST NOT 第二份写面解析）命中 `<archi_dir>/graph/**` 或 `<archi_dir>/models/**`（前缀经 `foundation::layout` 派生，MUST NOT 行内字面量）。
  - **T2** 资产变化：本轮起点与收口时的 `archi::drift::assets_hash(root)` 不相等。
  - 两条件皆假 ⇒ 只在**引擎日志**留一行 skip，MUST NOT 发 notice（纯问答不产生转录噪声）。
- **执行面**：判据 SHALL 为 `archi::drift::check(CheckInput { root, mode: Full, changed: &[], change: None, cancel })`（与命令面全量分支同源，零第二套判定）；`artifacts` 三列 SHALL 取 `archi::artifact_check(root)`（纯读零写盘、与 IPC `archi_api_check` 同源），**该调用失败与 `drift::check` 失败同走 skipped 臂**（MUST NOT `.ok()` 吞成空三列——空说明既是本批 `archi_check` 的规则，也适用于本钩子）；SHALL 以 `tokio::task::spawn_blocking` 执行；取消标志 SHALL 为 `CancelFlag::never()`（MUST NOT 为几十毫秒扩 `RunHandle` 的公开面）。
- **载荷（本变更换面）**：`SystemNotice{subtype: "archi_preclose", payload}`，载荷 = **`check_problems` 投影**（与 `archi_check` 工具共用同一投影单点，含 `truncated` 预算标记）+ `changedAssets: bool`；`counts` / `modelHash` / `durationMs` 属工具面已退役的读数字段，MUST NOT 进载荷；整份 `Report` MUST NOT 入转录（一次几 KB 反而烧 token）。
- **事件序**：notice SHALL **先于** `finish_success`（即 `TurnDone`）流出（见 `desktop-agent-execution`「自然收敛前的收口前钩子与收敛事件序」）。
- **fail-open 三面**：任何 `CheckError` ⇒ `SystemNotice{subtype:"archi_preclose_skipped", payload:{reason}}` + 引擎日志，**照常收口**；MUST NOT 阻断收敛、MUST NOT 改写 `TurnDone` 的 `subtype` / `is_error`、MUST NOT 把成因回灌模型。
- **知识文本随动**：自检纪律 SHALL 由「模型义务」降为「可提前自查」（引擎已兜底），MUST NOT 出现「不调自检工具就不算完」一类义务句。
- **零缓存**：每次收口现算（沿 `archi_search` 纪律），MUST NOT 跨轮缓存报告或哈希以外的中间态。

#### Scenario: 写模型的会话收口带读数

- **WHEN** archi 页面会话中用 `write` 改 `<archi_dir>/graph/model/*.toml`，随后模型给出无工具调用的收口终答
- **THEN** 事件流在该轮 `TurnDone` **之前**含一条 `SystemNotice{subtype:"archi_preclose"}`，载荷含 `status` / `passed` / `errors` / `warnings` / `modelWarnings` / `suppressed` / `changedAssets: true`（与 `archi_check` 的条目逐条同源）；请求数与本变更前相同（零额外请求）；对话历史无新增消息（不回灌）

#### Scenario: 纯问答零 notice

- **WHEN** archi 页面会话整轮零写盘、资产哈希前后相等，模型自然收敛
- **THEN** 事件流零 `archi_preclose` notice，引擎日志含一行 skip 记录（T1 / T2 皆假）；`TurnDone` 与既有语义逐字一致

#### Scenario: 判据失败不改收敛

- **WHEN** 收口时架构域看护配置非法（`CheckError::Config`）或模型结构坏（`CheckError::Scan`）
- **THEN** 流出 `SystemNotice{subtype:"archi_preclose_skipped"}`（载荷含成因），`TurnDone{subtype:"success", is_error:false}` 照常；run 不中断、模型未被催问

#### Scenario: 非 archi 会话零射程

- **WHEN** 以 `source = "change"`（`implement/executor`，工具面含 archi 工具）与 `source = "debug"` 发起会话并自然收敛
- **THEN** 两者零 `archi_preclose` / `archi_preclose_skipped` notice（未装配 `before_done` 档位即不跑自检）

### Requirement: archi 写工具面（元素 upsert / delete 与关系 upsert / delete）

SDK 引擎 SHALL 提供两个专用**写**工具（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验）：`archi_element`（元素 upsert / delete，可内联出边）与 `archi_relation`（单条关系 upsert / delete）。执行体 SHALL 在 `sdk/archi_tool.rs` 的 `ArchiContext`（第六、七臂），与五只读工具（`detail` / `search` / `resolve` / `trace` / `check`）共用同一 per-turn 上下文与同一 `cap_result` 上限单点：

```jsonc
{ "name": "archi_element",
  "action":   "必填，封闭二值：upsert / delete",
  "element":  "必填，元素完整 FQN",
  "kind":     "enum ← ElementKind::ALL；新建必填，已存在时省略（给了即 ElementAlreadyExists）",
  "gate":     "enum ← GateTier::ALL", "api": "enum ← ApiStatus::ALL",
  "path":     "string[]（不传 = 不动；空数组 = 清键）",
  "entry":    "string | null（null = 清键）", "doc": "string | null",
  "summary":  "string | null", "metadata": "object<string,string>（空对象 = 清键）",
  "relations": "[{ to（必填）, desc?, apis?, types?, action? }]（缺省 action = upsert，另一值 delete）",
  "expect":   "sha256:<hex>（可选：目标文件当前内容哈希；省略 = 不校验）",
  "file":     "模型声明目录一级 *.toml（新建落点覆盖；既有元素只允许同值）",
  "create":   "bool（新建文件需显式许可；缺省 false）",
  "cascade":  "bool（仅 action = delete；缺省 false）" }

{ "name": "archi_relation",
  "action": "必填，upsert / delete", "from": "必填", "to": "必填",
  "desc":   "string | null", "apis": "string[]", "types": "string[]", "expect": "sha256:<hex>（可选）" }
```

- **平铺 schema、逐字段 `description`**：两工具的 `parameters` SHALL 为平铺对象（MUST NOT 用 `oneOf`，MUST NOT 把元素面与关系面合成一个工具——两面字段完全不相交，合一只能靠大量互斥可选位）；每个字段的 `description` SHALL 写明缺省与陷阱（`path` 的基数随 `kind`、`metadata` 值须为字符串、`relations[].action` 缺省 `upsert`、`cascade` 仅 delete、`doc` 仅 `api = none` 可写、`file` 缺省落父元素文件、`apis` / `types` 均为「省略 = 不动，`[]` = 清键」且 delete 项不得携带）。
- **值集派生**：`action`（二值）/ `kind` / `gate` / `api` / `relations[].action` 的合法值 SHALL 由封闭词表派生（`ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` / 两处二值词表），MUST NOT 手抄字面量。
- **下发面**：两工具 SHALL 只在 `(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` 与 `source = "archi"` 臂下发（矩阵见「archi 工具面注入与 (phase, role) 矩阵」）；其余相位与来源 MUST NOT 下发，调用由成员校验拒绝。
- **档位**：两者 SHALL 归 `ToolTier::Write`（`default` 档拒绝、`acceptEdits` / `bypassPermissions` 放行）——与 `write` / `edit` 同档；MUST NOT 为两者单开档位。
- **写面语义全在 `desktop-archi-model`**：三态（省略 = 不动 / `null` = 清空 / 值 = 设值）、内联出边的四条约束、落点四情形、`cascade` 的**单文件闭包**、`expect` 乐观锁与 `hash` 回传、**写入序不变量（子树连续 / 关系组连续 / 新边落组尾）**，SHALL 由 `archi::edit` 的写回原语族承载；本工具 MUST NOT 自拼 TOML、MUST NOT 重实现任一判据（含 `path` 形态、`kind × path` 基数、`apis` / `types` 值面与跨清单同名），MUST NOT 自行计算搬迁块。执行体 SHALL 只做「入参 → `ElementSpec` / 关系三态 → `plan_*` → 落盘 → 响应装配」。
- **落盘单点**：执行体 SHALL 以 `write_atomic` 单点落盘（临时文件 + 重命名，与壳层命令面共用同一实现），MUST NOT 复制第二份「临时文件 + rename」逻辑，MUST NOT 在 `archi` crate 内出现写盘调用。
- **写保护射程**：解析出的目标文件 SHALL 过**同一** `ProtectRules`（内置 → 会话 → 用户三段序、首命中即拒、拒串沿用既有族），判定细则归 `desktop-write-protection`「会话级写入禁区（相位锁）」；MUST NOT 另立规则集或第二份文案。
- **成员校验与上下文**：两工具 SHALL 走既有成员校验（调用名 ∉ 本轮 definitions ⇒ `tool_unavailable` + `is_error` 回灌，run 不中断）；archi 上下文铸造判据 SHALL 由「名字清单含任一 archi 工具名」表达（八名逐一在场，MUST NOT 漏掉新增两名）。
- **工具描述面（四件事）**：两工具的描述 SHALL 说明——① 写盘是原子的且**坏文本不可产出**（自证链，零落盘）；② `expect` 的用法与 `hash` 的闭环（「上一轮响应的 `hash` 或 `archi_detail` 的 `fileHash` 可直接作 `expect`」）；③ `cascade` 只作用于**同一模型文件**内的子树与边；④ **写入会把目标文件归一到规范序**（子树连续 + 关系组连续，见 `desktop-archi-model`「写入序不变量」）——手改拆开的子树会在下一次工具写时被合回，顺带搬家的块经响应 `reordered` 报出（`moved` 真值、`blocks` 有界）。描述 MUST NOT 复述字段形态长表（形态归**各参数 `description`**——原 `archi_scaffold` 词典已删），MUST NOT 教学规范序算法。

#### Scenario: 两写工具在册且档位与下发面对齐

- **WHEN** 审查挂载清单与三个写权装配面的 definitions
- **THEN** `archi_element` / `archi_relation` 均在册且 `ToolTier::Write` / `ToolExec::Archi`；`(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `source = "archi"` 四处 definitions 含两者，`RunStarted.tools` 逐名一致；`(implement, executor)` / `(dev-design, evaluator)` / `(code-analyze, evaluator)` / `explore` / `debug` 零下发且调用被成员校验拒绝（`default` 档下写权相位调用亦被档位拒绝——与 `write` 同款）
- **AND** 五只读工具的档位归属（`ToolTier::Read`）与各自下发面按新矩阵逐格成立

#### Scenario: 元素 upsert 走通工具面

- **WHEN** 调 `archi_element { action: "upsert", element: "Backend.Core.Billing", kind: "module", path: ["./src-tauri/crates/core/billing/src/"], summary: "计费域" }`
- **THEN** 模型文件新增该元素表（字段按 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序），响应含 `created = true`、`changed` 覆盖给予的字段、`file` 落父元素所在文件、`hash` 为新值、`reordered.moved ≥ 1`（该元素的父已有后续兄弟，故新表被规范到父的子树区间内）；再以同值调一次 ⇒ `created = false`、`changed = []`、`reordered.moved = 0`、盘上字节零变化

#### Scenario: 内联出边与独立关系工具等价

- **WHEN** 对同一 `(from, to)` 分别用 `archi_element { relations: [{ to: X, desc: "…", apis: ["A"], types: ["T"] }] }` 与 `archi_relation { action: "upsert", from, to, desc: "…", apis: ["A"], types: ["T"] }`
- **THEN** 两者产出的模型文本**逐字节相同**（同一 `apply_*`），两响应的 `reordered` 也逐字段相同（元素面首元素 FQN 与关系面 `from` FQN 各自口径）；`relations` 四计数与入参数组长度守恒；内联边已声明在**别的**模型文件时前者 `Err` 点名该文件并指向 `archi_relation`，后者照常改写

#### Scenario: 级联只作用于同一模型文件

- **WHEN** 对含子元素与出入边、且整棵子树全在同一文件内的元素调 `archi_element { action: "delete", cascade: true }`；另对一个子元素或某条边声明在**另一**模型文件的元素作同样调用
- **THEN** 前者删净子树与相关边、该文件表头计数随动、其余内容逐字保留；后者 `Err` 点名跨向的文件与阻塞项、**零落盘**（盘上字节零变化）

#### Scenario: 值域与上限在入参面即拒

- **WHEN** 分别以 `action: "patch"` / `kind: "service"` / `gate: "high"` / `relations: [{ to: X, action: "keep" }]` / `cascade: true` 配 `action: "upsert"` / 超过八行上限的任一字段（含 `relations[].types` 33 项、单名 129 字符）调用两工具
- **THEN** 一律 `Err` 且**零落盘**；值域错误点名该参数的合法值（由 `ALL` 派生），上限错误点名字段与上限值；`default` 档下更早由档位拒绝

#### Scenario: 描述面四件事齐备且不教算法

- **WHEN** 取两工具的 `description`
- **THEN** 各含「坏文本不可产出」「`expect` / `hash` 闭环」「`cascade` 同一模型文件内」「写入归一到规范序 + `reordered`」四组要点；零字段形态示例（`kind = ` / `[[relation]]` / `path = [` / `metadata = {`）、零规范序算法描述（不含「DFS」「`position`」「`ArrayOfTables`」一类实现词）、零 `archi_scaffold` 指路

### Requirement: 写工具的响应体与错误面契约

两个写工具的输出 SHALL 走**三通道**（`Err` 阻塞零落盘 / `warnings` 已落盘有未阻断事实 / `changed` 幂等凭据），MUST NOT 增设 `hints` 一类第二通道（拆开后模型可能只看 message 不看 hint）：

```jsonc
{ "warnings": [ … ],                                   // 恒在场；空数组 = 无异常
  "action": "upsert", "element": "Backend.Core.Billing",
  "file": ".dev-team/architecture/graph/model/02-backend-core.toml",
  "hash": "sha256:9c2e…",                              // 写后新值 = 下一次 expect
  "created": true, "changed": ["kind", "summary"],
  "relations": { "created": 1, "updated": 0, "deleted": 1, "unchanged": 2 },
  "counts": { "elements": 10, "relations": 10 },       // 本文件（重解析结果）
  "model":  { "elements": 56, "relations": 129 },      // 全模型（前值 ± 增量）
  "reordered": { "moved": 3, "blocks": ["Desktop.Views.Changes.Flow",   // 搬迁块（cap 8）
                 "Desktop.Views.Changes.Renderers", "Desktop.Views.Changes.Agent"] } }
```

- **`warnings` 恒在场**：`archi_element` 的判据与降噪不变式归 `desktop-archi-model`「写面反馈判据（六条 warnings 与降噪不变式）」；本工具只负责把它序列化进响应（`kind` / `severity` / `message` 三字段，`kind` 与 `severity` MUST NOT 在此另作裁剪或重定档）。**判据集是六条，第 6 条的 `kind` 为 `duplicatePath`**——同一判据在写面与装载期共用一个诊断词，条件是「同根 ∨ 同入口」两条；工具面 MUST NOT 硬编码 kind 白名单，`warnings[].kind` 的取值面因此横跨三套封闭词汇（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`）。**档位分叉显式在此登记**：同一个 `duplicatePath` 在写面是 `warn`（只提示）、在装载期是**结构化诊断**（整图停摆、读面 `is_error`；报告面落在 `model.structuralErrors`）——这是「此刻能不能改模型」的设计选择，不是本工具的缺陷；工具 MUST NOT 为对齐装载期而把写面档位改成 `error`。`archi_relation` 的 `warnings` SHALL 恒为空数组。**写入序规范化 MUST NOT 新增 warning 条目**（它不是判据）。
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` / `types` 的子集。**`changed` 空而盘上字节变化是正当形态**（首次把含历史错位的文件规范化），判据取 `changed` 空 **且** `reordered.moved = 0`。
- **`reordered` 恒在场**：`{ moved, blocks }`——`moved` 为本次搬迁的**块数真值**（永不截断），`blocks` 为各块首元素 FQN（元素面）/ `from` FQN（关系面），按文件序、**cap 8 项**（超出即截断，MUST NOT 附「…等 N 项」文本）；零值时也写 `{"moved":0,"blocks":[]}`（MUST NOT 省略字段）。语义与 cap 归 `desktop-archi-model`「模型写回原语族」的产出形状条，本工具 MUST NOT 在执行体内另算。
- **`archi_relation` 的响应是薄形**：`{ warnings（恒空数组）, action, from, to, file, hash, created, changed, reordered }`——**键面恰九项**；MUST NOT 携带 `relations` 四计数与 `counts` / `model`（一次写只动一条边，计数另经 `archi_resolve.model` 取，不为一行数据付全量重解析）。`reordered` 照带（规范化已在 `apply_*` 内完成，零额外解析）。
- **`relations` 四计数**：`created + updated + deleted + unchanged` SHALL 恒等于入参 `relations` 数组长度（可直接断言的守恒式）；未给 `relations` 时四项皆 `0`（字段不省略）。
- **`counts` / `model`**：`counts` SHALL 等于写后该文件的重解析计数（与表头括号数字同源），`model` SHALL 等于全模型计数（前值 ± 本次增量），两者 MUST NOT 独立于重解析结果另算。
- **`hash`**：SHALL 与 `drift::file_hash` 同一函数产出、同一 `sha256:` 前缀——与 `expect` 可互喂（连续两次写同一文件零额外读）。首次规范化会让 `hash` 随搬迁变化，这是正当结果（`reordered` 已解释变化来源）。
- **响应不含元素 / 关系全文**（要看现状用 `archi_detail`）；不含协议正文。
- **成功响应永不触达截断**：`warnings` ≤ 7 条 × ≤200 B + `reordered.blocks` ≤ 8 × ≤256 B + 其余计数与短串 ⇒ 结构上界 ≈ 4 KB ≪ `MAX_RESULT_BYTES`（50 000）。故**不设键序断言**——`serde_json` 未开 `preserve_order`，把 `warnings` 写在对象首位不是机制，防御性排布亦不构成契约；真正需要体量纪律的是 `Err`（见下）。

**错误面分层**（判据一律来自既有单点，MUST NOT 另立词汇）：

| 层 | 场景 | 承载 |
|---|---|---|
| E1 入参 | `action` / `element` / `relations[].to` 缺失或空、四处封闭值域、**八行上限** | 执行体显式检查（`ok_or_else` 形态），文案点名参数与合法值 |
| E2 前置读数 | 模型已有结构诊断（含 `entryOutsidePath` / `duplicatePath`） | `dto::graph_diagnostics_error` 的**全量形**（MUST NOT 为写工具另写第二份诊断渲染） |
| E3 语义 | 祖先缺失 / 端点不存在 / 删除有引用 / `kind × path` 冲突 / 批量四条 / 跨文件内联边 | `EditError`（`EditErrorKind` + 事实段） |
| E4 落点 | `file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席 | `EditError` |
| E5 删除 | 元素 / 关系（含内联 `delete`）不存在 | `EditError`（附候选或现有出边） |
| E6 自证 | 渲染后仍有诊断 / 回读不等 | `EditError` + **零落盘** + 「这是工具缺陷」语义 |
| E7 并发 | `expect` 与当前文件哈希不等 | `EditError`（expect / 当前双值 + 两条出路） |

- **四条硬纪律**：① 第一行自足（`Err` 含 `重试：` / `下一步：` / `改用 <工具名>` 之一，或含可复制 JSON 参数片段）；② 字面与词表同源（`gate` 不写「档位」、诊断词不译中文）；③ 不猜（给候选不代选）；④ 一次报全（MUST NOT 首错短路）。**序违例不在任何一层**——规范化没有 `Err` 臂，E1–E7 七层与 `EditErrorKind` 的 23 值面逐字不变。
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` ≤32 × ≤128 / `relations[].types` ≤32 × ≤128（两处参数面的 `types` 共用同一上限）/ `summary`·`desc` ≤512 / `entry`·`doc` ≤1024 / `file` ≤256）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。

#### Scenario: 三通道可辨

- **WHEN** 分别以「写坏模型」「只改 `summary` 的合法 upsert」「与现状同值的 upsert」「指向不存在关系的内联 `delete`」调用 `archi_element`
- **THEN** 依次为：`Err` 携诊断清单（零落盘）/ `warnings = []` 且 `changed = ["summary"]` / 幂等（`changed = []` ∧ `reordered.moved = 0`、盘上字节零变化）/ `Err` 列出同 `from` 的现有出边（零落盘）

#### Scenario: 降噪不变式在工具面成立

- **WHEN** 对 `api = declared` 且契约 md 缺失的元素分别调「只改 `gate`」与「改 `path`」两次 upsert
- **THEN** 前者 `warnings = []`；后者 `warnings` 含 `path` 诱发的条目；两次的 `warnings[].kind` 恒为三套既有词汇集的 `as_str` 之一（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`），severity 与判据面单点同值；规范化搬迁块不产任何 warning

#### Scenario: 写面提示与装载期停摆分叉

- **WHEN** 对某元素 upsert 一条与另一元素同根的 `path`，随后对该模型取一次读面（`archi_detail` 或 `archi_check`）
- **THEN** 工具响应 `warnings` 含一条 `kind = "duplicatePath"` / `severity = "warn"`，响应其余键（`hash` / `changed` / `counts` / `model` / `reordered`）照常在位；读面命中同 `kind` 的结构诊断（`elements` / `relations` 清空、`is_error` 为真、`message` 含「重复的根」并点名双方 FQN）——两处同 `kind` 不同面，工具面 MUST NOT 因装载期停摆而改写 `severity`

#### Scenario: 四计数守恒与幂等

- **WHEN** 一次 upsert 传入三条 `relations`（一条新建、一条改 `desc`、一条 `delete`），再一次以完全相同的参数重放
- **THEN** 首次 `relations = { created: 1, updated: 1, deleted: 1, unchanged: 0 }`（四者之和 = 3）且 `changed` 非空；重放时该边已不存在或值已相同 ⇒ 逐项按实计（`unchanged` 吸收），四者之和仍 = 3，`changed = []`，盘上字节零变化

#### Scenario: 成功响应体量与计数可对拍

- **WHEN** 取任一成功响应并序列化，随后对该文件重解析、并以 `archi_resolve` 取模型面读数
- **THEN** 响应长度 < `MAX_RESULT_BYTES`；`counts` 与文件重解析计数及表头括号数字三者相等；`model` 与 `archi_resolve` 的 `model.elements` / `model.relations` 逐值相等（`archi_check` 已不出这两个计数）

#### Scenario: Err 第一行自足且值域点名

- **WHEN** 以非法 `action` 与过期 `expect` 分别调用
- **THEN** 前者文案点名合法值（`upsert` / `delete`）与参数名；后者给 expect / 当前双值并含两条出路之一（`重试：` 或「省略 expect 直接覆盖」）；两例均零落盘

#### Scenario: 搬迁块在两写工具同形

- **WHEN** 新建一个父元素已有后续兄弟的元素；随后对一条 `from` 已有组的 `(from, to)` 调 `archi_relation { action: "upsert" }`；再各重放一次
- **THEN** 元素面响应 `reordered.moved ≥ 1` 且 `blocks` 含该新元素 FQN；关系面响应 `reordered.moved = 1`、`blocks = [<from>]`（新条目落组尾）；两次重放均 `moved = 0` 且盘上字节零变化；`archi_relation` 响应的键面恰九项（含 `reordered`，仍无 `counts` / `model` / `relations`）

## Module Contract

### `Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/resolve.rs`（新）· `lib.rs` · `src/lib.i.rs`（生成物） | 新增 | `resolve` op + `ResolveInput` / `ResolveReport` / `ResolveMatch` / `ResolveElement` / `ResolveAssets` / `ResolveGaps` / `ResolveRegion` 等类型——**类型由 `Archi.schema.json` 的 `$defs` 拥有**（生成到 `lib.i.rs`），手写侧只填值；零解析、零扫代码、零目录 walk（`region` 纯前缀比较）；**不进 IPC 命令 / `bindings`** |
| `src/trace.rs`（新）· `lib.rs` · `src/lib.i.rs`（生成物） | 新增 | 四个 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`）+ `TraceNode` / `TopologyEdge` / `*Report` / `FrontierNode` / `PairFacts` 等类型——同上由 `$defs` 拥有；一次 load + BFS + 上限 + `frontier`；**不进 IPC 命令 / `bindings`** |
| `src/scan/owner.rs` | 改 | 增 `OwnerMatch { fqn, matched, via }` 与 `OwnerVia::{Path, Generated}`；`owner_of` 委托 `owner_match`（行为不变）；`module_roots` / `contains_count` 供 `region` 复用 |
| `src/dto.rs` | 改 | 删 `module_overview`（`ArchiElementBrief` / `to_brief` 保留——`archi_search` 仍用）；`missing_element_error` 末句改「不知道 FQN 时用 `archi_search` 检索」；`ElementKind::requires_path()` / `allows_multiple_paths()` 收口 `path` 基数并收为 **`pub(crate)`**（枚举不是 class，契约的 op 没有 by-value `self` 位）；`INTERFACE_UNREADABLE` 文案由「用 `archi_api` 的 `check` 看诊断」改「用 `archi_check` 看诊断」 |
| `src/relation.rs` | 改 | 抽 `edge_facts(root: &str, from, to)`（声明关系可空；名字避开生成器派生的 `PairFacts` 别名）；`relation_detail` 改为「要求 declared 非空」的薄包装 |
| `src/api/paths.rs` | 零改动 | `range_covers` / `ranges_overlap` 已是 `pub(crate)`：`resolve` / `trace` 与 `api::paths` 同 crate，可见性足够，包装与放宽都无必要；派生语义不变 |
| `src/drift/mod.rs` | 改 | `model_warnings` 构造段加 `apiWithoutPath` 一类（与 `noPath` 并列，恒定 warn、`occurrences` 按元素） |
| `src/dto_test.rs` / `src/*_test.rs` | 改 | 删 `module_overview` 相关断言；新增 resolve / trace / owner-match / region / edge_facts 各支；`api/schema_test.rs` 的旧名注记换面（`archi_api` 的 `check` → `archi_check`）；`tests/vocabulary_test.rs` 与 `tests/corpus/drift/expected/*.json` 金样的九值 / `apiWithoutPath` 随动归 `desktop-archi-drift` |

### `Backend.Infra.AgentRuntime`（`./packages/desktop/src-tauri/crates/infra/agent/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/sdk/mount.rs` | 改 | 常量改名 3（`ARCHI_DETAIL_TOOL` / `ARCHI_CHECK_TOOL` / `ARCHI_CONTRACT_TOOL`）+ 新增 2（`ARCHI_RESOLVE_TOOL` / `ARCHI_TRACE_TOOL`）+ 删 1（`ARCHI_SCAFFOLD_TOOL`）；`archi_api` 定义删除，内容拆入 `check` / `contract`；`registry` 仍 **19** 项；`detail` 加 `required` 与未知键拒绝、描述 ≤1500 B；`archi_element.kind.description` 去词典引用改短形；两处循环引用清除 |
| `src/sdk/archi_tool.rs` | 改 | `resolve_payload` / `trace_payload` 新增；`detail_payload`（原 `module_payload`）必填 + 未知键拒绝；`check_payload` 吸收 `artifacts` 与范围过滤；`contract_payload` 吸收 `bootstrap`；scaffold payload / 模板删除 |
| `src/sdk/archi_drift_view.rs` | 改 | `drift_summary` / `drift_entries` / `drift_files` 合并为 `check_problems`；按 tier 分槽 `apiErrors` / `apiWarnings`；B 方案 `CHECK_BUDGET_BYTES = 24 * 1024` 裁剪——warn 档聚合项为 `{ kind, count, message, hint }`（**仍带 `message`**）并置 `truncated` |
| `src/sdk/tools.rs` · `src/sdk/runner.rs` | 改 | 名字常量再导出；`mint_archi_context` 判据名清单换面（八名，含新增两名）；`input_path` 对新名恒 `None` |
| `src/compose.rs` | 改 | `archi_matrix` 重写（9 格 + 臂）；`detail ⇒ resolve` 不变量断言；`archi 来源臂`名字清单换面（计数不变） |
| `src/archi-knowledge.md` · `src/archi_knowledge.rs` · `src/archi_knowledge_test.rs` | 改 | 工具面措辞（读四件 + 两格例外 + 探索顺序）与字节门限重测；`archi_scaffold` / `archi_api` 零命中 |
| `src/sdk/*_test.rs`（含 `compose_test.rs` / `archi_knowledge_test.rs`） | 改 | 入参校验（含未知键拒绝）、响应形状、`check` 范围与裁剪、`contract` 两动作、矩阵逐格、`detail ⇒ resolve` 断言 |

### `Backend.Core.Foundation`（`./packages/desktop/src-tauri/crates/core/foundation/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/layout/mod_test.rs`（`api段族零兼容壳与转发别名`） | 改（测试面随动） | 全包符号扫描的 banned 集合由单符号 `archi_contract` 窄化为两项目录派生符号（`archi_contract_dir` / `archi_contract_rel_dir`）——`archi_contract` 现是 agent 工具名常量，旧粗判据与改名互斥；断言意图（契约目录复用 `archi_models_dir`、MUST NOT 新造别名）与同测试内 `api` 段族三符号 + `#[deprecated]` 断言逐字保留 |
| 产品面（`src/layout/mod.rs` / `src/lib.rs`） | 零改动 | 零新增派生函数、零别名、零再导出；`Foundation.schema.json` 的 9 op 与模块文档零改动 |

### `Backend.Core.Workflow`（`./packages/desktop/src-tauri/crates/core/workflow/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/prompts/proposal-planner.md` | 改 | 工具行按新面重列；架构盘点改「先 `archi_resolve(files = 锚点)` 取切片」；模式判定改 `coverage` 事实（legacy Step 1）；`archi_drift` → `archi_check` |
| `src/prompts/dev-design-planner.md` · `code-analyze-planner.md` | 改 | `archi_resolve` 一次展开「涉及模块 + 禁止修改模块」；`archi_trace` 只读确认方向与影响面；`archi_api` → `archi_check` + `archi_contract` |
| `src/prompts/test-design-planner.md` | 改 | 加 `archi_resolve`；接口键名来源 `archi_module` → `archi_detail` |
| `src/prompts/dev-design-evaluator.md` · `code-analyze-evaluator.md` | 改 | `archi_module`（定位 / 接口面读数）→ `archi_detail`、加 `archi_resolve`（覆盖范围核对；矩阵 `detail · search · resolve`） |
| `src/prompts/implementation-generator.md` | 改 | 「`archi_module` 定位」→「`archi_resolve` 定位」；`archi_api` + `archi_drift` → `archi_check`（带 `elements` 范围） |
| `src/prompts/code-review-evaluator.md` | 改 | 工具行 `archi_module` → `archi_detail`、加 `archi_resolve`（不加 `check`）；C11 正文改 `archi_detail` |
| 其余 6 份（`acceptance-evaluator` / `proposal-evaluator` / `implementation-evaluator` / `test-design-evaluator` / `test-gen-evaluator` / `test-gen-generator`） | 零改动 | 零 archi 工具字样（含 `archi_scaffold` / `archi_api`）；8 改 + 6 零涉及 = 14 份 |



