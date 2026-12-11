# 架构图 Agent 工具升级：工具面重新分工

workflow_type: requirement

> 结论稿。目标是把 `archi_*` 工具面收敛成「一个问题一个工具」，支撑三件事：
> proposal 锁范围与资产缺口、架构会话自主发散影响面、变更中从文件定位模块。
> 附：外部设计文档原文（第一手参考）与取舍对照。

---

## 一、结论摘要

**工具名从 8 个重排为 8 个：删 2 个（`archi_scaffold` / `archi_api`）、改名 3 个、新增 2 个。**

| 动作 | 现名 | 终名 | 一句话 |
|---|---|---|---|
| 新增 | — | `archi_resolve` | 坐标：文件 / 目录 / 集合 → 归属 · 区域 · 资产在盘 · 缺口 · 一跳 |
| 新增 | — | `archi_trace` | 拓扑：多跳邻域 · 最短路径 · 子树聚合 · 元素对边事实 |
| 改名 | `archi_module` | `archi_detail` | 只吃 FQN；删薄概览；解决词汇表冲突 |
| 改名 | `archi_drift` | `archi_check` | 只给「问题 + 位置 + 原因」；吸收 `archi_api.check` |
| 改名 | `archi_generate` | `archi_contract` | 契约产物：起草（吸收 `archi_api.bootstrap`）+ 生成物写 |
| 移除 | `archi_scaffold` | — | 与 `archi_element` 参数面重复，草稿不可落盘 |
| 移除 | `archi_api` | — | 三个动作分别归入 `check` / `contract` / 删除（`link`） |
| 保留 | `archi_search` | — | 发现：名字 / summary / metadata / 资产路径 |
| 保留 | `archi_element` · `archi_relation` | — | 模型写 |

**不做什么**：不建内存图索引；不出 Mermaid；不改写面（`element` / `relation`）。
**暂缓**：`ref_missing` 超根盲区（独立 change）、legacy 分支删除（Step 2）。

### 工具面终态

```
读写六问，各答一个：

  发现（不知道名字）        archi_search
  坐标（文件 / 目录 / 集合）  archi_resolve     ← 新增
  详情（已知 FQN）          archi_detail      ← 原 module
  拓扑（链路 / 影响 / 层级）  archi_trace       ← 新增
  判定（问题 / 位置 / 原因）  archi_check       ← 原 drift + api.check
  契约产物（起草 / 生成）     archi_contract    ← 原 generate + api.bootstrap
  写模型                   archi_element · archi_relation
```

### 分层

```
┌──────────────────────────────────────────────────────────────┐
│ 坐标层（零解析：路径前缀比较 + 在盘判定）                       │
│   archi_resolve     归属 · 区域 · 三资产在盘 · 缺口 · 一跳       │
├──────────────────────────────────────────────────────────────┤
│ 拓扑层（一次 load + 遍历，不读 schema / doc 正文）              │
│   archi_trace       expand / path / subtree / edge            │
├──────────────────────────────────────────────────────────────┤
│ 详情层（读 schema 键名、doc 段名、入口、hash）                   │
│   archi_detail      已知 FQN 的接口面与资产结构                 │
├──────────────────────────────────────────────────────────────┤
│ 判定层（全仓扫描 + 问题投影）                                   │
│   archi_check       问题 + 位置 + 原因                         │
├──────────────────────────────────────────────────────────────┤
│ 正文层                                                        │
│   read / grep       文档整读；schema 片段按需                   │
└──────────────────────────────────────────────────────────────┘
```

`resolve` 轻（≈2 KB）、`detail` 重（≈2.5 KB）、`check` 稳（按范围裁剪），三者正交。

---

## 二、现状读数

### 2.1 现有八件工具

| 工具 | 回答的问题 | 主要缺口 |
|---|---|---|
| `archi_module` | 已知模块：三资产、入口、1-hop、声明位置 | 只认 FQN；无多跳；层级容器邻域为空；名字与 `ElementKind::module` 冲突 |
| `archi_search` | 还不知道功能归谁管 | 不搜源码路径；不返回文件归属 |
| `archi_api` | 接口面 check / bootstrap / link | 主题混装（读、起草、计算、生成物）；`link` 零使用 |
| `archi_drift` | 漂移：覆盖 + 归属 + 契约判据 | 恒全量；默认只给计数不给原因；`files` scope 与 resolve.region 重叠 |
| `archi_scaffold` | 新元素字段词典 | 与 `archi_element` 参数面重复；草稿不可落盘 |
| `archi_element` / `archi_relation` | 模型写 | 无（写链已强于外部文档的「写后校验」） |
| `archi_generate` | 生成物写 | 与 `api.check.artifacts`（读）分居两个工具 |

### 2.2 本仓模型实测

- 元素 **54**：18 package / 30 module / 6 composite；`path` 非空 **48**；`entry` 22；关系 **142**。
- 契约资产：模块文档 **19** 份、接口定义 **19** 份（过半元素缺 doc / schema）。
- `archi_drift` 起手：441 扫描文件 / 2 无主 / 9 不可判；**94 条 apiFindings**（`docMissing 29` / `schemaMissing 27` / `apiEntryMissing 29` / `apiUndeclared 9`，**全 warn 档**）；**27 条 `undeclaredDependency`**。
- 路径重叠 **60 对**（全是祖先包住后代）；文件型 `path` 条目仅 1 个元素（`Desktop.Shell`，5 条）。
- 接口定义 **19 份 / 106 个 `$ref` / 跨元素引用 0 个**。

### 2.3 关键正确性缺口：层级容器邻域为空

```
Backend.Core（9 个元素的 composite）
  ├─ 直接 dependsOn / dependedBy = 0      ← archi_module 现在只给这个
  └─ 子树聚合：
       internal =  9
       incoming = 28（AgentRuntime / ArchiRuntime / ChecksRuntime / Exec / Store / VcsRuntime / Shell）
       outgoing =  0
```

用户问「改 Core 会影响谁」时，现有工具给空邻域。**这是正确性缺口，不只是效率问题。**

### 2.4 载荷实测

| 形态 | 字节 | 说明 |
|---|---|---|
| `archi_module(element)` 最大形态 | **2517** | Checks：18 types / 3 ops / 5 doc 段 |
| `archi_resolve(files=[1])` 全量 | **≈2018** | 覆盖 detail 的 80% |
| `archi_resolve(files=[1])` 只归属 | **≈542** | 零 elements[] |
| 54 元素薄概览 | **8900** | 误用时的静默返回 |
| 单条 apiFinding（含 message + occurrences） | **305** | |
| 单条 drift warning | **336** | |
| 94 apiFindings + 27 warnings 全量 | **≈37 KB** | `archi_check` 的 B 方案约束来源 |
| `archi_module` 定义 | **2326** | description 1966 + parameters 360 |
| `archi_scaffold` 定义 | **1659** | 另有模板散文约 1200 |
| `archi_api` 定义 | **2984** | 只读工具里最大（三动作用一个 schema） |

---

## 三、对照外部文档：借什么，不借什么

| 外部文档的设计 | 本仓现状 | 结论 |
|---|---|---|
| 渐进式披露：摘要 → 检索 → 详情 → 邻域 | 缺「轻量坐标层」 | **借**，切成 `resolve`（坐标）与 `trace`（拓扑） |
| `get_graph_summary` | 计数与模型读数 | **不新增**；归 `archi_resolve.model`，`archi_check` 不再给计数 |
| `search_nodes`（关键词 / 标签 / 向量） | `archi_search` 词法匹配 FQN / summary / metadata / 资产路径 | **保留**；不引入 embedding |
| `get_node_details` | `archi_detail` 已含三资产、入口、hash | **保留**，收窄为纯 FQN |
| `get_neighbors(direction, depth)` | 只有 1-hop | **新增** `archi_trace expand` |
| `find_path` | 无 | **新增** `archi_trace path` |
| `get_subgraph_by_domain` | 无；FQN 层级可定义子树 | **新增** `archi_trace subtree` |
| `upsert_node` / `connect_nodes` / `delete_node` | `archi_element` / `archi_relation`：plan / 保护 / 原子写 / 乐观锁 | **不照搬**，现有写面更强 |
| `validate_graph` | `archi_check`（写链前置 + 全仓判定 + 结构诊断） | **已有**，只是改名并补齐原因 |
| Mermaid 输出 | 画布已可视化；工具面 JSON 单点投影 | **不借**：第二份渲染，转义与中文 desc 要再测一遍 |
| node_id → file_path 映射 | `modelFile` / `modelLine` / `path` + `OwnerIndex` 已有 | **借概念**：暴露成 `archi_resolve.matches` / `.region` |
| 内存图索引（NetworkX） | 6 份 TOML / 54 元素 | **不借**：单次 load 足够；缓存要处理写后失效与 worktree 切换 |

一句话：**借工具分层，不借通用图数据层。** 本仓的图是带 FQN 层级、`path` 覆盖、三份资产、漂移判据的架构域模型，不是通用知识图谱。

---

## 四、三个目标与缺口

### 4.1 proposal-planner：锁范围 + 资产缺口

| 缺口 | 后果 |
|---|---|
| 无「锚点文件 → 元素」工具 | 只能拿文件名去 search，或靠 `path` 前缀猜；新文件模型里没有可搜的名字 |
| 无切片级资产盘点 | 8 个锚点 → 8 次详情调用；`archi_check` 全仓读数目要自己筛 |
| 模式判定是人工推断 | `hasPath` 布尔把 composite 空 path 误判成缺陷 |
| 缺口未归类 | 缺 path / entry / doc / schema / generated / 无主文件散在各处 |

### 4.2 架构 agent：自主发散依赖链路与影响

| 缺口 | 后果 |
|---|---|
| 只有 1-hop | 追 2–3 跳要多次详情调用，每次重载荷 |
| 层级容器无聚合 | `Backend.Core` 的 28 条入边看不见 |
| 无路径查询 | 「A 和 B 怎么连起来的」只能自己 BFS |
| 无边事实读数 | 「声明 vs 代码使用」只在 IPC，agent 面不可达 |
| 无 frontier | 展开到哪里、下一步看谁，没有工具给出的收敛点 |

### 4.3 变更中的 agent：读模块 + 文件关联模块

| 缺口 | 后果 |
|---|---|
| `archi_module` 只收 FQN | agent 手上是文件路径，无法一步反查模块 |
| `archi_search` 不搜源码路径 | 搜 `archi_tool.rs` 不会告诉你是谁覆盖它 |
| 文件树归属只在前端 IPC | `archi_file_tree` 的 `mark` / `owners` / `contains` agent 面拿不到 |
| design 的「模块 → 文件」靠 glob 手拼 | 容易漏，或把无归属文件挂进模块 |

---

## 五、`archi_resolve`：坐标工具

### 5.1 职责

给定**文件 / 目录 / 元素集合**，回答：这块涉及哪些元素？三份资产在不在盘？缺什么？资产文件在哪？一跳邻居是谁？

**设计红线**：零解析（不读 schema 内容、不读 doc 正文）、零扫代码、零 walk（`region` 纯前缀比较）。

### 5.2 入参

```jsonc
{
  "files":    ["packages/.../archi_tool.rs", "packages/.../new/feature.ts"],
  "dirs":     ["packages/desktop/src-tauri/crates/core/"],
  "elements": ["Backend.Core.Archi"],
  "includeFiles": false    // 可选：附带每个元素拥有的源文件（截断）
}
```

`files` / `dirs` / `elements` 至少给一个，可组合。

### 5.3 响应

```jsonc
{
  "model":    { "elements": 54, "withPath": 48, "relations": 142 },
  "coverage": { "files": 2, "owned": 1, "unowned": 1, "excluded": 0, "elements": 1 },

  "matches": [
    { "file": ".../archi_tool.rs", "element": "Backend.Infra.AgentRuntime",
      "via": "path", "matched": ".../crates/infra/agent/",
      "exists": true, "source": true, "excluded": null, "containsElements": 0 },
    { "file": ".../new/feature.ts", "element": null,
      "via": null, "matched": null,
      "exists": true, "source": true, "excluded": null, "containsElements": 0 }
  ],

  "elements": [
    { "fqn": "Backend.Infra.AgentRuntime", "kind": "package", "gate": "off",
      "summary": "rig 驱动的 agent 会话运行时与工具沙箱",
      "modelFile": ".../03-backend-infra.toml", "modelLine": 10,
      "path": [".../infra/agent/"],
      "entry": { "path": ".../src/lib.rs", "absence": null, "problem": null },
      "children": [], "descendants": 0,
      "assets": {
        "applicable": true,
        "doc":       { "path": ".../AgentRuntime.md",          "present": true },
        "schema":    { "path": ".../AgentRuntime.schema.json", "present": true },
        "generated": { "path": ".../src/lib.i.rs",             "present": true }
      },
      "gaps": [],
      "neighbors": { "dependsOn":  [ { "target": "...", "description": "..." } ],
                     "dependedBy": [ ... ],
                     "truncated": false },
      "files": null
    }
  ],

  "assetFiles": {
    "model":     [ { "element": "...", "path": "...toml", "present": true } ],
    "doc":       [ { "element": "...", "path": "...md", "present": false } ],
    "schema":    [ { "element": "...", "path": "...schema.json", "present": false } ],
    "generated": [ { "element": "...", "path": "...lib.i.rs", "present": true } ]
  },

  "gaps": {
    "unowned":   [".../new/feature.ts"],  // 仅源码；无主 = 模型缺口
    "paths":     ["FQN..."],              // package/module 缺 path
    "entries":   ["FQN..."],              // entry 未声明 / 非法
    "docs":      ["FQN..."],
    "schemas":   ["FQN..."],              // api=declared 而 schema 不在盘
    "generated": ["FQN..."]               // entry 可用而生成物不在盘
  },

  "region": { }   // 见 5.4，仅 dirs 输入时出现
}
```

### 5.4 `region` 段：目录 → 有哪些模块（含重叠）

**入参语义**：`dirs` 里每个目录按**目录路径本身**做前缀比较，不展开成源文件。

**四类关系**（对每条归一后 path 条目 `p` 与查询 `Q`）：

| 类 | 判据 | 语义 |
|---|---|---|
| `equal` | `p == Q` | 模块根恰是查询目录 |
| `inside` | `Q` 覆盖 `p` | 模块根在查询目录内 |
| `partial` | 元素条目集合同时含 inside 与 disjoint | 模块跨边界（多 path 条目） |
| `containing` | `p` 覆盖 `Q` 且 `p != Q` | 模块包住查询目录（祖先） |

```jsonc
"region": {
  "query": ["packages/desktop/src-tauri/crates/core"],
  "equal": [],
  "inside": [
    { "fqn": "Backend.Core.Archi", "paths": [".../crates/core/archi/"], "children": 3 }
  ],
  "partial": [
    { "fqn": "Desktop.Shell",
      "insidePaths":  [".../components/app-sidebar.tsx", ".../components/notification-bell.tsx"],
      "outsidePaths": [".../app.tsx", ".../routes.tsx", ".../main.tsx"] }
  ],
  "containing": [
    { "fqn": "Backend", "paths": [".../src-tauri/"], "distance": 1 }
  ],
  "truncated": false
}
```

**实测分类结果**：

| 查询 Q | equal | inside | partial | containing |
|---|---|---|---|---|
| `.../src-tauri/crates/core` | 0 | **8** | 0 | 1（`Backend`） |
| `.../src-tauri/crates` | 0 | **16** | 0 | 1（`Backend`） |
| `.../desktop/src/components` | 0 | **15** | **1**（`Desktop.Shell`） | 1（`Desktop`） |
| `.../crates/core/archi/src` | 0 | 0 | 0 | **2**（`Backend.Core.Archi` + `Backend`） |

**为什么必须单独有这个段**：`OwnerIndex::owner_of` 是最长前缀匹配，对目录查询只返回最内层的「包含者」——查 `crates/core` 会得到 `Backend`，而该目录下 8 个 `Backend.Core.*` 一个都不出现。**语义方向相反。**

**`containing` 与 `matches` 必须分开**：`containing` 元素不拥有查询区域里任何文件（`Backend` 对 `archi/src/lib.rs` 的归属输给 `Backend.Core.Archi`），所以它永远不会出现在 `matches` 里。

**`partial` 进本批**（不是后续期）：分类函数本来就要逐条 path 算 `inside` / `disjoint`，加「两类都有 ⇒ partial」是零额外遍历。当前模型只有 1 例（`Desktop.Shell`：2 条 path 在 `src/components/` 内、3 条在 `src/`），但它正是「模块跨目录边界」的真实形态。

进本批的净成本约 15 行分类逻辑 + 4 条测试；不进则规格要写「partial 暂不实现」的豁免句——**豁免句的成本高于实现**。

### 5.5 诊断与统计的归属（吸收了 `archi_check` 的清单）

`archi_check` 不再返回计数与清单，这些事实归本工具：

| 原 `archi_drift` 字段 | 新归属 |
|---|---|
| `counts.scan.{scannedFiles, matched, unmatched, excluded, unresolved}` | `coverage` + `gaps.unowned` |
| `files.{unmatched, matched, excluded, unresolved}` 四类清单 | `region` 的 `inside` / `containing` + `matches` |
| `model.{elements, relations}` | `model` |
| `model.byGate` | **工具面不给**（gate 已逐元素在 `elements[].gate`）；core DTO 字段保留供落盘报告审计 |
| `modelHash` | 无 agent 面用途，不迁移 |

**「谁的代码 / 谁的模块」这类结构问题归 `resolve`；「哪里违反了判据」这类判定问题归 `check`。** 两个工具不重叠。

### 5.6 设计约束

- **只出事实，不出政策**：没有 `legacy: true`、没有「必须修」；`gaps` 是事实数组，哪个相位修由 prompt 决定。
- **判据全部复用单点**：归属走 `OwnerIndex::owner_of`（`matches`）与 `module_roots` / `contains_count`（`region`）；资产在盘 / entry 走 `api::paths`；`path` 缺口走 `ElementKind` 方法（package/module 必填、composite 豁免）；范围包含走 `api::paths::range_covers`。不新写第二份「什么算缺」。
- **`region` 零读盘**：纯前缀比较，这是它能一次处理任意多目录的原因。
- **上限单点**：`files ≤ 200` / `dirs ≤ 50` / `elements ≤ 100` / 每元素邻居 ≤ 20 / `includeFiles` 每元素 ≤ 40 / `region` 每类 ≤ 50；超限用 `truncated` + `counts`，不靠 `cap_result` 截断 JSON。
- **空模型合法**：`model.elements = 0` 时返回全部 `matches.element = null` + `gaps.unowned`，不报错——冷启动不是错误。
- **不加 `specta::Type`**：响应是 agent-only 投影，不进 bindings、不改前端、不加 IPC 命令。

---

## 六、`archi_trace`：拓扑工具

### 6.1 四个动作

| action | 问题 | 入参 | 输出 |
|---|---|---|---|
| `expand` | 上下游 N 跳是谁？ | `element` + `direction`（`in`/`out`/`both`）+ `depth`（1..3） | 紧凑子图 + `frontier` |
| `path` | A 和 B 怎么连起来的？ | `from` + `to` + `direction`（缺省 `out`） | 最短依赖链 |
| `subtree` | 这一层整体依赖谁 / 谁依赖它？ | `element` | 子树节点 + 内部边 + 入边 + 出边 |
| `edge` | 这条边真的存在吗？声明和代码各用了什么名字？ | `from` + `to` | 声明关系（可空）+ 代码使用 + 两桶 + 命中点 |

### 6.2 `expand`

```jsonc
{
  "action": "expand", "root": "Backend.Core.Archi",
  "direction": "in", "depth": 2,
  "nodes": [
    { "fqn": "Backend.Core.Archi", "kind": "package", "summary": "...",
      "path": [".../core/archi/"], "distance": 0 },
    { "fqn": "Backend.Infra.AgentRuntime", "kind": "package", "summary": "...",
      "path": [".../infra/agent/"], "distance": 1 }
  ],
  "edges": [
    { "from": "Backend.Infra.AgentRuntime", "to": "Backend.Core.Archi",
      "description": "架构检索工具读取模型图与文档关联",
      "apis": [], "types": ["ApiStatus", "ElementKind"] }
  ],
  "frontier": [ { "fqn": "Backend.Shell", "out": 7, "in": 2 } ],
  "counts": { "nodes": 2, "edges": 1, "frontier": 1 },
  "truncated": false
}
```

- 节点带 `kind` / `summary` / `path`：agent 不用为每个邻居调 `detail` 才能判断相关性。
- 边带声明 `apis` / `types`：一眼看出接触面。
- `frontier`：达到 `depth` 上限、仍有未展开边的节点 + 出入度数，作为「是否继续展开」的收敛点。
- 上限 `nodes ≤ 120` / `edges ≤ 240`；超限置 `truncated`，不返回半截 JSON。
- 确定性：BFS 邻接按 FQN 排序，边按 `(from, to)` 排序，同输入逐字节相同。

### 6.3 `subtree`

```
archi_trace(action="subtree", element="Backend.Core")
→ nodes: 9（Core + 8 子元素）
  edges: internal 9 / incoming 28 / outgoing 0
```

这是 `archi_detail(Backend.Core)` 给不出的答案。**没有 `subtree`，架构 agent 对层级元素的影响面会系统性低估。**

### 6.4 `path`

```jsonc
{ "action": "path", "from": "Backend.Infra.AgentRuntime", "to": "Backend.Core.Foundation",
  "direction": "out", "found": true,
  "nodes": [ ... ], "edges": [ ... ], "counts": { "nodes": 2, "edges": 1 } }
```

- 找不到不是错误：`found: false`（缺席是事实，不是异常）。
- 多解时取 BFS 最短 + 邻接 FQN 序的确定性一条，不承诺唯一路径。

### 6.5 `edge`

```jsonc
{
  "action": "edge", "from": "Backend.Infra.AgentRuntime", "to": "Backend.Core.Archi",
  "declared": {
    "description": "架构检索工具读取模型图与文档关联",
    "apis": [], "types": ["ApiStatus", "ElementKind", "..."],
    "modelFile": ".../03-backend-infra.toml", "modelLine": 66
  },
  "used": ["ApiStatus", "ElementKind", "..."],
  "usedNotDeclared": ["..."],
  "declaredNotUsed": ["..."],
  "occurrences": [ { "file": "...", "line": 12, "specifier": "...", "typeOnly": false } ],
  "scannedFiles": 37
}
```

- **未声明的元素对也能查**：`declared: null`、`used` 非空 → 代码存在依赖、模型未声明。这是「补模型」最有用的读数。
- `scannedFiles = 0` 是有效信号：该元素自身无源文件（代码在子元素里），应改用 `subtree` 或对子元素查。
- 复用 `relation_detail` 的同一套扫描 / 两桶 / 命中点判断，不新写对账。

---

## 七、`archi_detail`（原 `archi_module`）

### 7.1 为什么改名

`module` 在 `ElementKind` 里是一个**具体值**：

```
package   18 个
module    30 个   ← 工具名用了这个值
composite  6 个
```

而工具能查全部 **54** 个元素——18 个 package、6 个 composite 也在内。**工具名是三值之一的字面值，工具却覆盖全部三值。**

读写还不对称：

| 操作 | 工具名 | 词汇层级 |
|---|---|---|
| 读 | `archi_module` | **下位词**（三值之一） |
| 写 | `archi_element` | **上位词**（全部三值） |

改名成本低：`ARCHI_MODULE_TOOL`（agent 工具名常量）与 IPC 命令 `archi_module`（`src/commands/archi/mod.rs:106`）是**两个独立字面量**，不共享。改 agent 侧不动前端（9 个文件、bindings、hooks、组件零改动）。

### 7.2 三条收窄

| 项 | 结论 | 理由 |
|---|---|---|
| 薄概览（省略 `element`） | **删除** | 判定用途已被 `resolve.model` / `resolve.gaps.paths` 更准覆盖；且是 8900 B 静默失败的来源 |
| `file` 入参 | **不加** | 真实需求是批量坐标；`file` 诱导逐个查询（14 文件逐个 35 KB vs 一次 8 KB） |
| description | **收窄至约 1450 B** | 与 `resolve.elements[]` / `resolve.neighbors` 重复的叙述删掉 |

### 7.3 薄概览为什么必须删

`hasPath` 是**错误的判据**——一个布尔把三种语义完全不同的情况压在一起：

| | `hasPath = false` | `resolve.gaps.paths` |
|---|---|---|
| `composite` 空 path | **看起来是缺陷** | 不出现（标准形态） |
| `package` 空 path | 出现 | 出现（合法但记 `noPath` 警告） |
| `module` 空 path | 出现 | 出现（必填违例） |

本仓 6 个 composite 全部空 path 是标准形态，却会被判成缺陷。

**另一条收益是消除静默失败**：

```
archi_detail({file: "..."})   ← 模型以为这是「文件 → 模块」
  → element = None → 返回 54 元素薄概览 8900 B
  → 形状正常（一列元素），零报错
  → 模型极可能误以为这是「那个文件的模块信息」
```

删掉薄概览后同一调用直接 `Err` 指路，从静默昂贵错误变成显式引导。

**全局浏览能力不消失**：`archi_search` 返回 `Vec<ArchiElementBrief>`，形状与薄概览条目相同；`ArchiElementBrief` / `to_brief` **保留**（`archi_search` 仍用），只删 `module_overview`。

### 7.4 新契约

```jsonc
{
  "type": "object",
  "properties": {
    "element": { "type": "string", "description": "元素 FQN（必填；坐标问题用 archi_resolve）" }
  },
  "required": ["element"]
}
```

`required` 不够——模型可能同时传 `element` 与 `file`，那样 `file` 会被静默忽略。必须**显式拒绝未知键**（`file` / `files` / `dirs` → `Err` 指路 `archi_resolve`）。

### 7.5 「元素不存在」文案

| 位置 | 现值 | 改为 |
|---|---|---|
| 有候选（四段多行）末句 | `省略 element 参数可看全部元素薄概览` | `不知道 FQN 时用 archi_search 检索` |
| 零候选（单行） | `（模型共 N 个元素；省略 element 参数可看全部元素薄概览）` | `（模型共 N 个元素；不知道 FQN 时用 archi_search 检索）` |

改的是 `dto::missing_element_error` 的末句常量，不是 `suggest::near` 的候选算法（五档归一与 Damerau 距离保持不变）。

### 7.6 保留面

| 字段 | 保留理由 |
|---|---|
| `modelFile` + `modelLine` | 写面定位，可直接 `edit` 到声明行；`resolve` 不给 line |
| `assets` 三段（interface 键名 / doc 段名 / topology 出入度） | 独有的读盘结果 |
| `resolvedEntry` | 入口三态成因；`resolve.entry` 只给 path 不给 problem |
| `fileHash` | 写工具 `expect` 的读侧闭环 |
| `api` 三路径 | 写契约资产的落点 |
| `reading` | 调用点生效的读法指引 |
| 坏模型诊断 | 结构错时给 `file:line` |

---

## 八、`archi_check`（原 `archi_drift` + `archi_api.check`）

### 8.1 设计原则：只给「问题 + 位置 + 原因」

**Agent 不需要工具返回计数与清单——前面已有足够的查询工具。**

| 保留 | 理由 |
|---|---|
| `passed` / `status` | 结论。**不是计数**——agent 自己算不出（需知道哪些是 `error` 档） |
| `errors[]` | `kind` + `from`/`to` + `gate` + **`message`** + `occurrences[]` |
| `warnings[]` | 同上 |
| `modelWarnings[]` | 含 `message`（`pathNotFound` / `noPath` / **`apiWithoutPath`**——见 10.4） |
| `apiFindings[]` | 改为**全量 items**（`kind`/`category`/`element`/`target`/**`message`**/`occurrences[]`） |
| `structuralErrors[]` | 模型结构错，`ArchiDiagnostic` 含 `message` + `file` + `line` + `column` |
| `suppressed[]` | **被压制的问题**：`from`/`to`/`via`（豁免来源）/`reason`/`file`/`line`。不给等于隐瞒 |
| `artifacts` | 吸收自 `api.check`：三类差异（内容不符 / 应删未删 / 应生成未生成），本身就是「哪些生成物不对」 |

| 删除 | 归属 |
|---|---|
| `counts` 整个对象（errors / warnings / suppressed / modelWarnings / apiFindings.total + bySeverity / scan.*） | agent 数 items 即可 |
| `apiFindings.byKind` | 计数 |
| `model.elements` / `model.relations` | → `archi_resolve.model` |
| `model.byGate` | **工具面不给**（gate 逐元素在 `resolve.elements[].gate`） |
| `modelHash` | 无 agent 面用途（写工具的 `expect` 用 `archi_detail.fileHash`） |
| `durationMs` | 性能读数 |
| `drift_files` 的四类清单 | → `archi_resolve.region` / `gaps` |

### 8.2 推论：`scope` 参数整个删除

```
现在：  archi_drift(scope = "summary" | "entries" | "files")
之后：  archi_check(elements?, files?)
```

三个档位的存在理由从来不是「三种用途」，而是「怕返回太大」。**一旦承认问题+原因必须给，分档就变成「默认不给原因」——与 `check` 的语义对立。**

新参数改为**范围圈定**：

```jsonc
{
  "elements": ["Backend.Core.Checks"],        // 可选：只查这些元素相关的问题
  "files":    [".../crates/core/checks/"]     // 可选：只查这些路径相关的问题
}
```

- **不传 = 恒全仓**（保留权威判定语义，用于收口自查）
- **传了 = 判定后过滤**（零 core 改动，仍全仓扫描；毫秒级，与现在同成本）
- 过滤规则：`element` / `from` / `to` 任一命中范围即保留

范围本来该由前序查询工具给：

```
agent 工作流
  1. archi_resolve(files = explore 锚点)  → 约 4 个涉及元素
  2. archi_check(elements = [那 4 个])     → 约 6 条问题，2 KB
```

### 8.3 B 方案：不传范围时的裁剪策略

**体量实测**（真实条目形态，含 `message` + `occurrences`）：

```
单条 apiFinding   305 B  ×  94 = 28.0 KB
单条 warning      336 B  ×  27 =  8.9 KB
                          合计 = 36.9 KB
```

未超 50 KB 硬墙（`MAX_RESULT_BYTES`），但占 75%。模型一长就撞墙，`cap_result` 会**盲截断**——正好丢掉原因，是最坏的失败模式。

**策略（B 方案）**：

```
不传范围 → 恒全仓判定，投影按档位分两段：

  errors 段（含 error 档 apiFindings）  恒全量，永不被裁剪
  warnings 段（warn 档 apiFindings + warnings）
      在预算内 → 全量 items
      超预算   → 按 kind 聚合为 [{kind, count, hint}]
                 并留一行「docMissing 29 条，用 elements / files 缩小范围查看」
```

- **`error` 档恒全量**：`apiRefMissing` / `apiSignatureMismatch` 是唯二 `error` 档判据，能阻断归档，必须完整可见。
- **warn 档可裁剪**：本仓 94 条里绝大多数是 `docMissing` / `schemaMissing` 这类「资产还没写」，裁剪代价小。
- **计数只出现在被裁剪的 warn 档上**，作为指路，而不是常态返回。

### 8.4 实现约束：`tier` 不落线

`ArchiApiFinding.tier` 是 `#[serde(skip)]`：

```rust
/// 判据档位（进程内派生态；`#[serde(skip)]` 同时管住线面与 specta 类型图）
#[serde(skip)]
pub tier: ApiFindingSeverity,
```

所以 B 方案的档位分段**必须在投影层做**（`archi_drift_view.rs` 拿到的是内存态 `&Report`，tier 可用），落线形态改为两个槽位：

```jsonc
{
  "passed": false,
  "status": "warnings",
  "errors": [],
  "apiErrors": [],                          // error 档，恒全量
  "warnings": [ ... ],                      // 全量或聚合
  "apiWarnings": [ ... ],                   // warn 档，全量或聚合
  "modelWarnings": [],
  "structuralErrors": [],
  "suppressed": [],
  "artifacts": { "mismatched": [], "orphaned": [], "missing": [] }
}
```

**不新增 DTO 字段**（`tier` 保持 skip），只用槽位表达档位——这也让「哪些是能阻断归档的」一眼可辨。

### 8.5 为什么这个形态成立

| 问题 | 现在的答案 | `archi_check` 的答案 |
|---|---|---|
| 有问题吗？ | `passed` / `status` | 同 |
| 哪个元素 / 哪条边？ | 条目 `element` / `from` / `to`（但默认 scope 不给 items） | 条目字段 |
| 什么位置？ | `occurrences[]`（`file` + `line`） | 同 |
| 为什么？ | **`message`（默认 scope 拿不到 apiFindings 的）** | **所有条目都有 message** |
| 被豁免了什么？ | **只有 `counts.suppressed` 数字** | `suppressed[]` 条目含 `via` + `reason` |
| 有多少条？ | `counts.*` 12 个计数位 | **不给**——需要时数 items，或用范围缩小 |

一处名实修复：`drift` 只给计数可以接受（漂移 = 「有多少」）；但 **`check` 的语义是「查出什么问题」，必须给原因和位置。** 改名与补齐是同一件事。

### 8.6 连带简化

| 项 | 变化 |
|---|---|
| `DRIFT_SCOPES` 常量 | 删除 |
| `drift_summary` / `drift_entries` / `drift_files` | 合并为一个 `check_problems` |
| `archi_drift_view.rs`（130 行） | 预计降至约 80 行 |
| 工具描述 | 从「三 scope 逐级追加」一段说明，变成「问题+位置+原因；超大时用范围参数」 |

---

## 九、`archi_contract`（原 `archi_generate` + `archi_api.bootstrap`）

### 9.1 为什么合成一个

**下发面逐格相等**：

```
archi_generate 下发：  dev-design/executor · code-analyze/executor · archi 臂
bootstrap 需要：       dev-design/executor · code-analyze/executor
```

**逐格相等。** 而 `archi_api` 现在下发 4 格，其中 `implement/executor` 与 `code-review/evaluator` 拿了 `archi_api` 却用不上 `bootstrap`——它们只要 `check`。

拆解不是「搬家」，是**把错配的下发面对齐**。

仓库自己也已经把两件事分成两个概念（IPC 命令面）：

```
archi_api_check      ← 检查   → archi_check
archi_api_generate   ← 生成   → archi_contract
```

**命令层早就是两个命令，只有 agent 工具层把它们塞进一个名字里。**

### 9.2 两阶段契约产物

| action | 语义 | 写盘 | 成本 |
|---|---|---|---|
| `bootstrap` | 按元素 FQN 输出两份草稿（schema 骨架 + 文档骨架） | 零写盘 | 中：`extract_element`（Rust 走 crate 全解析、TS 走闭包 + tsconfig） |
| `generate` | 渲染生成物 → 过写闸 → 写盘 | 写 | 重：全量渲染 + 逐份比对 |

`bootstrap` 的 schema 骨架**可直接落盘并过写闸**——起草与落盘是一条连贯操作链，不该被档位或工具边界切开。

### 9.3 改名与 tier

`generate` 不再准确（`bootstrap` 不 generate）。候选：

| 候选 | 评估 |
|---|---|
| `archi_contract` | **推荐**。仓库已有 `Contract` 类型、`contract_path`、`desktop-archi-api` 能力，词一致 |
| 保持 `archi_generate` + action | 名实不符 |

**tier：`ToolTier::Write`**（继承 `archi_generate`）。

`bootstrap` 因此从 Read 降到 Write：`default` 档下不可用。**判断为自洽**——`dev-design/executor` 与 `code-analyze/executor` 在 `default` 档下本来就不能 `write`，`bootstrap` 拿到草稿也落不了盘。起草与落盘不该被档位切开。

### 9.4 `remedy` 政策位消失

现在 `archi_api.check` 的 `remedy` 是**政策**，不是事实：

```rust
fn artifact_remedy(&self, artifacts: &ArchiApiCheck) -> Option<&'static str> {
    if self.generate { "调 archi_generate 重生成" }
    else { "本相位无 archi_generate——请用户在架构页会话生成" }
}
```

`self.generate` 是**装配位**（本轮是否下发该工具），使工具响应依赖注入矩阵的结果——同一个调用在不同相位返回不同文案，而差异只体现在文案里。

合并后**不再需要**：`artifacts` 有差异就是「该生成」，而读 `artifacts` 与写 `generate` 是同一个工具。**工具自己知道能不能写。**

---

## 十、移除与吸收汇总

### 10.1 移除 `archi_scaffold`

**四条依据**：

1. **内容重复**：`archi_element` 的参数 schema 已逐字段写清缺省 / 三态 / 基数 / 值域。
2. **草稿不可用**：草稿首行自己写着「写盘用 `archi_element` / `archi_relation`」；prompt 多处「MUST NOT 手拼 TOML」。
3. **循环引用**：`archi_element.kind.description` 原文「三值语义见 **archi_scaffold 词典**」；`mount.rs:497` 还有第二处「字段值域与形态看本工具各参数与 archi_scaffold 词典」。
4. **使用面**：三份 planner 各只有一句清单式提及，零「何时用」句子。

**知识迁移：零迁移。** `archi-knowledge.md:43-46` 已含完整三值语义，且 preamble 的下发面与 `archi_scaffold` 的下发面**逐格相等**（`model_write_lock(provenance).is_none()` ⟺ 三处写权相位 + archi 臂）。任何拿到 scaffold 的会话，同一轮请求里必然已有这份语义；模板里的 kind 行是第三份副本。

其余字段知识全部有兜底：

| scaffold 内容 | 别处归属 |
|---|---|
| `gate` / `api` / `doc` 值域 | 各参数 enum + description |
| `entry` 三态 + 落在 path 内 | `entry.description` 逐字含 |
| `path` 基数 | `path.description` + parser `validate_path`（「多条 path 属 module」） |
| `relations` 五键 | `relations.items` 五键齐备 |
| `apis` / `types` 五拒 | parser `validate_apis` 带 `line` + `column`，且写面坏文本零落盘 |
| 多段 FQN 先声明祖先 | 写面 `ParentMissing` Err |

**`kind.description` 改短形**（去循环引用）：

```rust
"元素种类：package = 编译单元 / module = 实现单元 / composite = 纯容器；新建必填，在案元素给了即 Err"
```

保留区分度（package vs module 的真实差异是 `path` 基数），完整语义与 `path` 基数由 preamble 承担。

### 10.2 移除 `archi_api.link`

**它做什么**：只算一个 `$ref` 字符串，零读盘零写盘。

| 形态 | 入参 | 输出 |
|---|---|---|
| 本文件 | `element` + `name` | `#/$defs/<name>` |
| 跨元素 | `from` + `to` + `name` | `<相对前缀><目标叶段>.schema.json#/$defs/<name>` |

**论据一：合法引用永远用不到 `../`。**

`apiRefMissing` 有一条硬约束——**只允许指向直接子元素**。而直接子元素的相对前缀恒为 `./<父叶段>/<子叶段>.schema.json`，**零个 `../`**。`../` 只在跨分支时出现，而那类引用必然被判错。

```
link 唯一需要算的 ../ 层数，只出现在会被判错的引用上。
```

**论据二：装载闸 ⑦ 已兜底，且比判据面更严（本轮勘误）**。

早前版本曾断言「超根 / 主干带点会被静默跳过，需先补判据面盲区」——**该断言已被证伪**，勘误见 10.3。真实链路：

| 手写错误 | 拦截点 | 后果 |
|---|---|---|
| 少一层 / 多一层 `../` | 装载闸 ⑦ 的**逐字比对**（`file != expected_file`） | `ApiError`，文案并列「当前串 / 期望串」 |
| 超根（`..` 多于目录层数） | 装载闸 ⑦ 的 `ref_target == None` | `ApiError`「解析不出目标元素」 |
| 文件主干含点 | 同上 | `ApiError` |
| 漏写 `./`（直接子元素） | 仍解析正确 | 无影响 |

**⑦ 的覆盖面严格大于判据面**：`collect_refs` 递归收**全文件** `$ref`，而判据面的 `cross_file_refs` 只收 `$defs` 顶层条目。且畸形前缀会使 `load_contracts` 整体 `Err` ⇒ `drift` 报告停摆（`CheckError::Config`），不存在「静默放过」形态。

**真实使用量**：19 份 schema / 106 `$ref` / **跨元素引用 0**；提示词零提及；11 处测试 > `bootstrap` 的 6 处。

**结论（比原判断更强）**：`link` 计算的是「合法引用不需要（固定形状）、非法引用用不上（装载期必被拒）」的字符串，且兜底比原以为的更早更严。**移除无前置条件。**

### 10.3 勘误：`ref_missing` 盲区**不成立**（前提被证伪）

独立 change `ref-missing-prefix-blindspot` 的验证推翻了本节原结论，处置为 **withdrawn（零代码 / 零规格 / 零模型改动）**。勘误留档：`.dev-team/explores/ref-missing-prefix-blindspot.md`。

**原结论**：`ref_missing`（`check.rs:548`）的 `else { continue }` 把畸形前缀当成「无需检查」，是判据完整性缺陷。

**实际链路**（五步，逐条可复核）：

| # | 环节 | 位置 | 事实 |
|---|---|---|---|
| 1 | 判据输入装配点 | `api/mod.rs:311` | `let snapshot = load_contracts(root, elements)?;` |
| 2 | 装载即校验 | `api/mod.rs:365` | 每份在盘 schema 过 `schema::validate_schema(...)?` |
| 3 | 九道闸含 ⑦ | `api/schema.rs:105` | `verify_ref_prefix(fqn, &value)` |
| 4 | ⑦ 对解不出**直接判错** | `api/schema.rs:278` | `ref_target == None` ⇒ `Err(ApiError::Contract)`；解出但不逐字等于规范形同样 `Err` |
| 5 | 失败即停摆 | `drift/mod.rs:373` | `api::findings(..).map_err(CheckError::Config)?` ⇒ 整份报告不产出 |

**加强证据**：`collect_refs`（`schema.rs:368`）**递归**收全文件 `$ref`，而 `cross_file_refs`（`check.rs:670`）只收 `$defs` 顶层条目 —— **⑦ 的覆盖面严格大于判据面**。所以能进 `ref_missing` 的引用，必已在装载期过 ⑦，`ref_target` 对它们必然回 `Some`。

**唯一旁路**：`api = none` 元素的在盘 schema（`load_contracts` 跳过它 ⇒ 不过 ⑦），但该文件也不进 `input.schemas`，`ref_missing` 同样看不到；「留白被违反」由 `apiUnexpected`（`error` 档）单独报。

**结论**：`None` 臂在生产链路**不可达**。按原方案加 finding 只会新增一条永不触发的判据，并把 ⑦ 已判过的事再判一次（违反「零第二份判定」）。**MUST NOT 只加判据**——顺序反了会造出「规格声称一个不存在的失败面」。

**若将来要动**：唯一真路径是「停摆 → 报出」——摘 ⑦ 出装载校验 + 判据面补第五成因 + 改写 `desktop-archi-api` 的装载校验承诺 + 复核渲染器早返回（`emit::{rust,ts}` 对 `reexport_target == None` 是静默早返回）。那是**放宽**既有闸的设计反转，需独立 change。

**与本批的关系**：`link` 的移除**不依赖**任何前置修复（见 10.2 勘误后结论）。

---

### 10.4 顺手补齐：`apiWithoutPath` 模型诊断

**问题**：`api = declared` 且 `path` 空、schema 在盘的元素，**整条链路没有一处读它**。

| # | 事实 | 位置 |
|---|---|---|
| 1 | 写面**不禁止**该组合 → 可达 | `edit/` 无该组合校验（`ApiStatus::Declared` 仅测试命中） |
| 2 | `check` 的元素循环首行就跳过 | `check.rs:91` `if element.path.is_empty() { continue; }` |
| 3 | 装载、渲染、生成物 diff 全部经 `load_contracts`，同样跳过 | `mod.rs:354`；`render.rs:24`；`diff.rs:33` |
| 4 | **`composite` + `api = declared` + `path` 空是唯一完全无声的组合** | `noPath` 豁免 composite（`desktop-archi-drift/spec.md:39`） |

事实 3 的意义：schema 文件在盘，但**不校验、不渲染、不进判据**。

**当前模型 0 例**（54 元素全查），零回归。

#### 为什么走「模型诊断」而不是「新判据」

`noPath` 的归属给了现成答案：

```
desktop-archi-drift → model.warnings[] → 不进 passed()

passed() = errors.is_empty()
        && model.structural_errors.is_empty()
        && !has_error_tier(api_findings)
```

`model.warnings` **不在 `passed()` 的三合取里**：

| | 模型诊断（采用） | 新判据（不采用） |
|---|---|---|
| 落点 | `modelWarnings[]` | `apiFindings[]` |
| 影响 `passed` / 归档门禁 | **否** | 是（error 档）/ 进计数（warn 档） |
| 本批结构改动 | **零**（8.1 已保留 `modelWarnings[]` 槽位） | `apiRefMissing` 成因集四→五 |
| 归属能力 | `desktop-archi-drift`（本批 `archi_check` 正是其工具面） | `desktop-archi-api-check`（判据面，本批不动） |

**本批正在重写 `archi_check` 的响应形状，`modelWarnings[]` 是保留槽位——加一类条目零结构改动。** 这是它能顺手并入的原因。

#### 语义要求：不能被 `noPath` 的 kind 分档继承

| 组合 | `noPath` 现状 | 新诊断是否必要 |
|---|---|---|
| `package` + `api=declared` + `path` 空 | 有 `noPath`（只说「缺 path」，**没说接口面无人验**） | 需要（补语义） |
| `module` + 同上 | 有 `noPath` | 需要 |
| **`composite` + `api=declared` + `path` 空** | **零告警** | **必需** |

所以新诊断对所有 `kind` 一致产出，判据只有两条：`api == Declared && path.is_empty()`。

#### 落法

```
archi_check 响应
  modelWarnings[]:
    { kind: "apiWithoutPath",
      from: "<FQN>",
      message: "元素 <FQN>（<kind>）声明 api = declared 但 path 为空——接口面不在任何判据                射程（load_contracts / check / render 都以 path 非空为前提），                <schema 路径> 在盘但从未被读取" }
```

| 项 | 内容 |
|---|---|
| 落点 | `drift/mod.rs` 的 ④ 段（`model_warnings` 构造处），与 `noPath` 并列一条 |
| 档位 | 恒 `warn`（模型诊断，不进 `errors[]`、不进 `apiFindings[]`） |
| `occurrences` | 按元素（与 `noPath` 同粒度） |
| 规格增量 | `desktop-archi-drift`（与 `noPath` 同段，加一类 kind + 一条 scenario） |
| 测试 | 两条：`composite + declared + 空 path` 出条目；`module + declared + 空 path` 同时有 `noPath` 与 `apiWithoutPath` |

**成本**：约 10 行实现 + 1 条规格 + 2 条测试。**当前 0 例、零回归**——属「缝一下」，不是必修。

---

## 十一、矩阵与提示词

### 11.1 不变量：`detail ⇒ resolve`

> 凡矩阵下发 `archi_detail` 的格与 archi 来源臂，SHALL 同时下发 `archi_resolve`。

**依据**：九个格全都持有文件坐标，而 `archi_detail` 是纯 FQN 工具。

| `(phase, role)` | 手上的文件坐标 | 没有 resolve 时的后果 |
|---|---|---|
| `dev-design` / evaluator | `design.md` 变更清单 | **D10「每个变更文件恰在一个模块分组或无归属」**——只能逐模块取 `path` 手算前缀（4 模块 ≈10 KB） |
| `code-analyze` / evaluator | 同上 | CA2 与 D10 同文 |
| `test-design` / executor | `design.md` 变更清单 + `### 无归属` | 只能猜 |
| `implement` / executor | `tasks.md` 任务文件路径 | 靠 glob / 目录名猜 FQN |
| `code-review` / evaluator | `git diff HEAD --stat` | **C8/C9「diff ⊆ 变更清单」无坐标工具** |
| `acceptance` / evaluator | 同上 | AC「被点名产物在盘」只能逐模块调详情 |

本质：**消费 FQN 的工具，必须与「坐标 → FQN」的原语配对下发。坐标转换是原语，不是可选功能。**

### 11.2 `trace` 不跟铺

| | `resolve` | `trace` |
|---|---|---|
| 本质 | 坐标原语 | 分析工具 |
| 成本 | O(path 条目) 前缀比较，零读盘，≈2 KB | 一次 load + BFS，输出可达 120 节点 / 240 边 |
| 风险 | 无 | **evaluator 做多跳影响分析 = 评估范围蔓延**；C8/CA2 判据是「diff ⊆ 清单」不是「影响面多大」 |

`trace` 只在**分析本身就是职责**的相位给：dev-design / code-analyze 的 executor + archi 臂。

### 11.3 新矩阵

| `(phase, role)` | 下发的 archi 名（序即向量序） | 名数 |
|---|---|---|
| `proposal` / executor | detail · search · resolve · check · element · relation | 6 |
| `dev-design` / executor | detail · search · resolve · trace · check · contract · element · relation | 8 |
| `dev-design` / evaluator | detail · search · resolve | 3 |
| `code-analyze` / executor | 同 dev-design | 8 |
| `code-analyze` / evaluator | detail · search · resolve | 3 |
| `test-design` / executor | search · detail · resolve | 3 |
| `implement` / executor | detail · resolve · check | 3 |
| `code-review` / evaluator | detail · resolve | 2 |
| `acceptance` / evaluator | detail · resolve | 2 |
| archi 来源臂 | 全 8 名 | 8 |
| 其余相位 | 零 archi 工具 | 0 |

**两处相对现状的变化**：

- `implement/executor`：`module · api · drift` → `detail · resolve · check`。`api` + `drift` 合并为 `check`（净 −1），加入 `resolve`（净 +1），名数不变。
- `code-review/evaluator`：`module · api` → `detail · resolve`。删 `api`（C1–C11 零判据引用 `artifacts`），加入 `resolve`（C8/C9 的 diff → 元素），`detail` 承 C11 的接口面键名。名数 2 → **2**（`module` 改名不算变化）。

### 11.4 计数

**净结果：工具数、registry、矩阵名数全部不变。**

| 计数 | 当前 | 终值 | 说明 |
|---|---|---|---|
| archi 工具名总数 | 8 | **8** | −scaffold −api +resolve +trace |
| `mount::registry()` | 19 | **19** | 8 archi + 11 非 archi |
| archi 臂名字数 | 8 | **8** | |
| archi 臂 `tools` 总数 | 15 | **15** | 7 内建 + 8 |
| `dev-design/executor` 总名数 | 17 | **17** | 7 内建 + 8 + 2 DB |

### 11.5 提示词与知识改动

| 文件 | 改动 |
|---|---|
| `proposal-planner.md` | 架构盘点改为「先 `archi_resolve(files=锚点)` 取切片」；`coverage` 定有无主，`elements[].assets` / `gaps` 定资产缺口，`assetFiles` 定落点，`neighbors` 定一跳；明确 doc / schema / entry / generated 缺口只记录不修；全局视角改为「resolve 切片 + 必要时 `archi_detail` 键名」；`archi_drift` → `archi_check`，且强调「给范围」 |
| `dev-design-planner.md` / `code-analyze-planner.md` | 用 `archi_resolve` 一次展开「涉及模块 + 禁止修改模块」为源码文件与契约资产落点；`archi_trace` 只读确认依赖方向与影响面；MUST NOT 补拓扑；`archi_api` → `archi_check`（对账）+ `archi_contract`（起草 / 生成） |
| `test-design-planner.md` | 工具行加 `resolve`；模块级章节的左侧 FQN 可从 `matches` / `elements` 取；接口键名来源 `archi_module` → `archi_detail` |
| `implementation-generator.md` | 「`archi_module`（定位）」改为「`archi_resolve`（定位：文件 → 模块、边界与依赖方向）」；`archi_api` + `archi_drift` → `archi_check`（带 `elements` 范围） |
| `code-review-evaluator.md` | 工具行 `archi_module` → `archi_detail`、加 `resolve`（**不加 `check`**：C1–C11 无一引用生成物差异，C8/C9 只要坐标、C11 只要接口面键名）；C11 正文的「按 `archi_module` 的接口面判读」→ `archi_detail` |
| `acceptance-evaluator.md` | **不点名**任何 archi 工具（既有口径不变）；`resolve` 由矩阵下发，用于「产物在盘」读数 |
| `archi-knowledge.md` | 工具面按可用面表述；探索顺序：**文件/目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖/影响 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物 → `archi_contract`** |

---

## 十二、legacy 两步下线

### 现状

proposal 靠「薄概览无元素 / 无 path 非空」人工判 legacy；legacy 保留 `### 实现文件` / `### 测试文件` / `### 不要修改`。近期归档 change 全部走模块模式；空模型在文件树里也是合法冷启动（全 `none`，不报错）。

### Step 1（本批）

proposal 的模式判定改为 `archi_resolve` 的 `coverage` 事实：

```
model.withPath > 0 且覆盖到锚点  → 模块模式
model.withPath == 0             → 冷启动（仍可按 legacy 过渡）
model.withPath > 0 但锚点无主    → 模块模式 + 新增元素（gaps.unowned）
```

legacy 只覆盖「整个工作区还没有任何 path 非空元素」的冷启动，不再因个别锚点无主整篇降级。

### Step 2（后续独立 change）

删除 proposal / dev-design / code-analyze / test-design / evaluators / code-review 的 legacy 分支与 `### 实现文件` / `### 测试文件` / `### 不要修改` 表述；冷启动统一为「无主锚点 → 声明新元素」；同批删除 `desktop-phase-prompts` 的 legacy requirement 与 `phase_table_test` 的 legacy 断言。

**为什么可以下线**：legacy 不是因为「模型不完整」，而是因为「没有工具把不完整讲清楚」。`archi_resolve` 正是把「不完整」变成可执行事实的那个工具。

---

## 十三、实现落点

### 13.1 领域层（`crates/core/archi`，只读、零 spawn）

| 落点 | 内容 |
|---|---|
| `scan/owner.rs` | 增加 `OwnerMatch { fqn, matched, via }` / `OwnerVia::{Path, Generated}`；`owner_of` 委托 `owner_match`，行为不变；`module_roots` / `contains_count` 放开或包装 |
| `dto.rs` | 删 `module_overview`；改 `missing_element_error` 末句；`ElementKind::requires_path()` / `allows_multiple_paths()` 收口 package/module 必填规则 |
| `scope.rs` → `resolve.rs`（新） | `ResolveInput` / `ResolveReport` / `ResolveMatch` / `ResolveElement` / `ResolveAssets` / `ResolveGaps` / `ResolveRegion`；零解析、零扫代码 |
| `trace.rs`（新） | `expand` / `path` / `subtree`；`TraceNode` / `TraceEdge` / `TraceReport`；BFS + 上限 + frontier |
| `relation.rs` | 抽 `pair_facts(root, from, to)`：声明关系可空；`relation_detail` 变成「要求 declared 非空」的薄包装 |
| `api/paths.rs` | `range_covers` / `ranges_overlap` 由 `pub(crate)` 放开或包一层给 `resolve.region` |
| `lib.rs` | `pub mod resolve; pub mod trace;`；按需 re-export |

**纪律**：`resolve` / `trace` 的响应类型不加 `specta::Type`，不进 bindings、不改前端、不加 IPC 命令。

### 13.2 引擎层（`crates/infra/agent`）

| 落点 | 内容 |
|---|---|
| `sdk/archi_tool.rs` | 新增 `resolve_payload` / `trace_payload`；`detail_payload`（原 `module_payload`）改必填 + 未知键拒绝；删 scaffold payload / draft / 模板；`check_payload` 吸收 `artifacts` 与范围过滤；`contract_payload` 吸收 `bootstrap` |
| `sdk/archi_drift_view.rs` | `drift_summary` / `drift_entries` / `drift_files` 合并为 `check_problems`；按 tier 分槽（`apiErrors` / `apiWarnings`）；B 方案预算裁剪 |
| `sdk/mount.rs` | 三处改名 + 两处新增 + 一处删除；registry 保持 19；`detail` description 收窄与 `required`；两处循环引用清除；`kind.description` 短形；`archi_api` 定义删除，其内容拆入 `check` / `contract` |
| `sdk/tools.rs` | 再导出改名与新增；`input_path` 显式 None 面 |
| `sdk/runner.rs` | `mint_archi_context` 名判据改名 + 新增 |
| `compose.rs` | `archi_matrix` 重写（9 格 + 臂）；`detail ⇒ resolve` 断言 |
| `archi-knowledge.md` | 工具面措辞 + 探索顺序 |

### 13.3 规格

| 文件 | 改动 |
|---|---|
| `desktop-archi-agent` | 新增 `archi_resolve` / `archi_trace` 契约；删 `archi_scaffold` 整条 Requirement；`archi_module` 全条改名 `archi_detail` 并删薄概览 / `hasPath` Requirement 与 3 个 Scenario、改两处文案 Scenario；`archi_drift` 全条改名 `archi_check`，重写响应形状（删计数与清单、加范围参数、加 B 方案裁剪）；`archi_api` 全条拆解为 `archi_contract` 的 `bootstrap` + `archi_check` 的 `artifacts`，`link` 删除；矩阵表重列；archi 臂名字更新；tier 句更新（`contract` = Write） |
| `desktop-archi-model` | 三处薄概览措辞；`archi_module` 引用改名 |
| `desktop-archi-drift` | `modelWarnings` 增一类 `apiWithoutPath`（与 `noPath` 同段 + 一条 scenario，见 10.4） |
| `desktop-agent-execution` | `:441` / `:461` 名字清单与计数；`:405` 铸造判据名清单（改名 + 新增）；`:406` tier 档位句（`resolve` / `trace` / `check` 归只读面，`contract` 归写面） |
| `desktop-phase-prompts` | 工具表逐格更新；「薄概览判模式」→「`coverage` 判模式」；`drift` / `api` / `module` / `generate` 的旧名清理 |

### 13.4 测试

| 层 | 覆盖 |
|---|---|
| core | ownership match（文件 / 目录 / 生成物 / 越界）；resolve（空模型 / 无主 / excluded / 三类资产缺口 / 上限 / 确定性）；region（四类分类 + 重叠）；trace（出入 / 多跳 / 环 / frontier / path / 子树 / 上限）；pair_facts（声明 / 未声明 / 空扫描） |
| 工具 | 入参校验（含未知键拒绝）、响应形状、未知 FQN、未归属文件、`cap_result`；`check` 的范围过滤与 B 方案裁剪；`contract` 两动作 |
| 引擎 | registry 19 / archi 臂 15 / 矩阵逐格 / **`detail ⇒ resolve` 不变量** / 提示词工具名 / 知识文本 |
| 等价性 | `resolve` 的 doc/schema/entry 缺口与 `api::findings` 对拍；`pair_facts` 与 `relation_detail` 对拍；`check` 的 `apiErrors` + `apiWarnings` 与 `api::findings` 全量对拍 |

### 13.5 性能与 token

| 项 | 成本 |
|---|---|
| `archi_resolve` | 一次模型 load（6 份 TOML）+ 可选一次源文件 walk（441 文件）+ N 次 `metadata`；不解析 schema、不扫代码。典型 < 50ms |
| `archi_trace expand/path/subtree` | 一次 load + BFS；< 10ms |
| `archi_trace edge` | 一次 load + from 侧源文件扫描（与 `relation_detail` 同成本） |
| `archi_check` | 恒全仓（与现状同成本）；范围过滤零额外开销 |
| `archi_contract bootstrap` | 单元素代码解析（Rust crate 级 / TS 闭包） |
| `archi_contract generate` | 全量渲染 + 逐份写闸 |
| 工具描述 | `archi_api` 定义（2984 B）删除，拆入 `check`（约 +400 B）与 `contract`（约 +700 B）；`detail` −876 B；`scaffold` −1659 B（+ 模板散文约 1200 B）。**净减约 2 KB/请求** |

### 13.6 实施顺序

```
1. mount.rs
   a. 删 ARCHI_SCAFFOLD_TOOL + archi_scaffold_definition() + registry push（19→18）
   b. archi_element 两处循环引用去 scaffold（:497 与 :516 kind.description）
   c. kind.description 改短形
   d. 改名：ARCHI_MODULE_TOOL → ARCHI_DETAIL_TOOL；ARCHI_DRIFT_TOOL → ARCHI_CHECK_TOOL；
          ARCHI_GENERATE_TOOL → ARCHI_CONTRACT_TOOL
   e. 删 ARCHI_API_TOOL 定义，内容拆入 check / contract 两份 definition
   f. detail description 收窄 + element 加 required
   g. 新增 ARCHI_RESOLVE_TOOL / ARCHI_TRACE_TOOL + 两份 definition（registry 18→20→…最终 19）
2. archi_tool.rs：payload 重排（detail / check / contract / resolve / trace）
3. archi_drift_view.rs：合并三 scope 为 check_problems + tier 分槽 + B 方案裁剪
4. tools.rs / runner.rs / compose.rs：名清单与矩阵
5. core/archi：resolve.rs / trace.rs / owner.rs / dto.rs / relation.rs；
   drift/mod.rs 的 ④ 段加 apiWithoutPath（与 noPath 并列）
6. 提示词五份 + archi-knowledge.md
7. 测试逐文件对齐
8. 规格四份
9. version patch +1；跑 archi_check 确认模型面零变化
```

**顺序约束**：第 1b / 1c 必须在删 scaffold 定义之前或同批——否则 `archi_element` 的描述会指向不存在的工具。

---

## 十四、验收标准

1. **AC-1（proposal 锁范围）**：含 5 个 explore 锚点的 change，一次 `archi_resolve(files=anchors)` 返回归属（含无主）、三资产在盘、缺失项、资产落点与一跳邻居；`proposal.md` 的 `### 涉及模块` 能逐项引用，无需逐元素详情，不再靠「薄概览有无 path」判 legacy。
2. **AC-2（影响面）**：`archi_trace(expand, direction=in, depth=2)` 一次给出 2 跳入向子图 + frontier；`archi_trace(subtree, "Backend.Core")` 给出 9 内部 / 28 入 / 0 出的聚合读数；全程不读模型 TOML、不逐邻居调详情。
3. **AC-3（文件 → 模块）**：`archi_resolve(files=[.../archi_tool.rs]).matches[].element` 一步给出 `Backend.Infra.AgentRuntime`；`design.md` 的模块分组与 `matches` 一致；`### 无归属` 只含 `element=null` 的文件。
4. **AC-4（区域查询）**：`archi_resolve(dirs=[.../crates/core]).region` 给出 `inside` 8 个、`containing` 1 个（`Backend`）；`dirs=[.../desktop/src/components]` 给出 `inside` 15 个、`partial` 1 个（`Desktop.Shell`，`insidePaths` 2 条 / `outsidePaths` 3 条）、`containing` 1 个（`Desktop`），与手工核对逐项一致。
5. **AC-5（check 给原因）**：`archi_check()` 无参时 `warnings[]` / `apiWarnings[]` / `modelWarnings[]` / `suppressed[]` **逐条含 `message`**，不再返回 `counts` / `model` / `modelHash` / `durationMs`；`suppressed[]` 含 `via` + `reason`。
6. **AC-6（check 范围）**：`archi_check(elements=["Backend.Core.Checks"])` 只返回该元素相关条目；`files` 参数同理；过滤后 `passed` 仍按全量判定（不被范围影响）。
7. **AC-7（B 方案裁剪）**：构造超预算场景，`apiErrors` 恒全量、`apiWarnings` 按 kind 聚合且带指路句；`passed = false` 时 error 档条目一条不丢。
8. **AC-8（contract 两阶段）**：`archi_contract(bootstrap, element)` 出双草稿且零写盘；`archi_contract(generate)` 渲染 + 写盘；`bootstrap` 在 `default` 档被拒（Write 面）。
9. **AC-9（改名与移除）**：`archi_scaffold` / `archi_api` 在 registry / 矩阵 / 提示词 / 规格内零命中；`archi_detail()` 无参 → `Err`；`archi_detail({file})` → `Err` 指路；`archi_detail` 定义 ≤ 1500 B。
10. **AC-10（不变量）**：遍历全部 `(phase, role)`，「下发 `detail`」⟹「下发 `resolve`」成立；断言在案。
11. **AC-11（`apiWithoutPath`）**：`api = declared` + `path` 空 + schema 在盘的 `composite` 元素出 `modelWarnings[]` 条目（`kind = apiWithoutPath`，`message` 点名「接口面不在判据射程、schema 在盘但从未被读取」）；`passed` 不受影响；`module` 同组合同时有 `noPath` 与 `apiWithoutPath` 两条。
12. **AC-12（零蔓延）**：工具总数 8、registry 19、archi 臂 15、`dev-design/executor` 17 逐项不变；无 IPC 命令、无 bindings 变更、无生成物变更、无 config schema 变更；`package.json` patch +1。

---

## 十五、裁决记录

六项未决全部裁决，无遗留。

| # | 项 | 裁决 | 生效位置 |
|---|---|---|---|
| 1 | `archi_check` 预算阈值 | **24 KB（约 70 条），warn 档按 `kind` 聚合** | 8.3 |
| 2 | `code-review` 是否要 `check` | **不要**。C1–C11 无一引用生成物差异：C8/C9 只要坐标（`resolve`）、C11 只要接口面键名（`detail`）。该格矩阵收为 `detail · resolve`（2 名） | 11.3 / 11.5 |
| 3 | `resolve.model.byGate` | **删除**（工具面不给）。core DTO 字段保留供落盘报告审计 | 5.5 / 8.1 |
| 4 | `region.partial` | **进本批** | 5.4 |
| 5 | `ref_missing` 超根盲区 | **独立 explore**（文件名 `ref-missing-prefix-blindspot`），先不与本批耦合 | 10.3 |
| 6 | legacy Step 2 | 同意独立 change，本批不处理 | 十二 |

### 15.1 第 2 项的证据

`code-review-evaluator.md` 的十一条判据逐条核对：

| 判据 | 依据 | 需要的工具 |
|---|---|---|
| C1–C7 | 代码质量（安全 / 格式校验 / 空值 / 死代码 / 可读性 / 类型来源） | `read` / `grep` |
| C8 | 实际源码 diff ⊆ `design.md` 变更清单 | **`resolve`**（diff 文件 → 元素） |
| C9 | 「禁止修改文件」零改动 | **`resolve`** |
| C10 | `proposal.md` 风险缓解在代码中可见 | `read` |
| C11 | 契约声明与代码语义一致 | **`detail`**（`assets.interface` 的键名） |

**零判据引用 `artifacts`（生成物三类差异）**。生成物新鲜度是 `implement` 阶段的职责（`archi_check` 在该格下发），code-review 不应复核它。

一个连带修正：C11 正文现写「按 `archi_module` 的接口面判读」，须同批改为 `archi_detail`。

### 15.2 第 3 项的证据

`by_gate` 的唯一消费点是 `archi_drift_view.rs:36-40` 的 JSON 投影——零 prompt、零判据、零前端消费。而 gate 已逐元素出现在 `resolve.elements[].gate`，聚合分布是派生值，agent 可自行统计。

`ArchiDriftModel.by_gate` 字段本身保留：`ArchiDriftReport` 是落盘报告结构（`REPORT_VERSION` 管理），删字段需递增版本号，与工具面改造无关。

### 15.3 第 4 项：`region.partial` 进本批的判据

分类函数本来就要逐条 path 算 `inside` / `disjoint`——加「两类都有 ⇒ partial」的判断是零额外遍历。当前模型只有 1 例（`Desktop.Shell`），但它正是「模块跨 `src/` 与 `src/components/` 边界」的真实形态，不是构造用例。

进本批的净成本：约 15 行分类逻辑 + 4 条测试；不进则 `region` 的四类缺一类，规格要写「partial 暂不实现」的豁免句——**豁免句的成本高于实现**。

### 15.4 第 7 项（新增裁决）：`apiWithoutPath` 并入本批

| 项 | 裁决 |
|---|---|
| 事实面（`modelWarnings[]` 加一类 `apiWithoutPath`） | **并进本批**（见 10.4） |
| 判据面（`apiFindings` 加第五成因） | **不并**——改 `desktop-archi-api-check` 判据面、影响门禁，与工具面重排无关 |
| 「`composite` + `api = declared` 是否该判错」 | **记为后续待决**（见下） |

`composite` 的定义是「纯分层容器（**不承载实现**）」，而 `api = declared` 是「承诺接口面」——**这是矛盾声明**。是否该从 warn 升为 `errors` 档是独立设计决定，本批不做，只做纯事实的 `apiWithoutPath`（warn 档）。

#### 完整待决项清单（本批不做）

| # | 项 | 性质 | 建议时机 |
|---|---|---|---|
| A | 「`composite` + `api = declared`」是否判错（现为 warn） | 设计决定（是否抬档） | 独立 change |
| B | 「停摆 → 报出」（摘 ⑦ 出装载校验 + 判据面补第五成因 + 复核渲染器早返回） | 设计反转（放宽既有闸） | 独立 change，需改写 `desktop-archi-api` 承诺 |
| C | `ref_missing` 的 `None` 臂显式不可达表达（注释 / `debug_assert`） | 防退化（非修缺陷） | 独立判断，成本 1 行 |
| D | 三处「少一层会绕过」错误论断的文案清理 | 已由 `ref-missing-prefix-blindspot` 收编 | 该 change 内 |
| E | `test-design/executor` 的「MUST NOT 追加其它 archi 工具」封闭句更新 | 本批已改名单，封闭性保留 | 本批 |
| F | legacy Step 2（删 legacy 分支与规格） | 独立 change | 后续 |

> D 项的现状：`ref-missing-prefix-blindspot` 已从「撤销」转为「勘误落地」（两条 MODIFIED 规格 + 三处 Rust doc 注释 + 版本 patch），与本批**无文件重叠**（本批不动 `api/` 下的判据面，但 10.4 会动 `drift/mod.rs` 的 ④ 段——两批改不同文件，可并行）。

---

## 附：外部设计文档原文

> 保留作为第一手参考。本文的取舍见第三节。

要将由 TOML 文件组成的 Graph（图）资产暴露给 Agent，我会选择“渐进式披露（Progressive Disclosure）+ 语义化读写原子工具”的设计模式，而不是直接把所有 TOML 原始文件一股脑塞进 Context（上下文）。
直接暴露 TOML 文件会导致 Token 爆炸，且大模型极易在维护跨文件的 ID 引用、边（Edge）关系时产生幻觉。最佳方案是在底层维护一个内存图索引（如 Python 的 NetworkX），通过以下 4 类核心 Tool 暴露给 Agent：

一、 核心工具集设计（Tool Schema）

1. 宏观概览与检索（让 Agent 定位切入点）

避免 Agent 盲目遍历文件，先提供“地图”和“搜索”。
• get_graph_summary()
	• 功能：返回整个 Graph 的统计信息（节点总数、边总数、节点类型分布、入口/根节点列表）。
	• 目的：让 Agent 建立全局认知。
• search_nodes(query: str, node_type: str = None, tags: list = None)
	• 功能：基于节点名称、描述、标签进行关键词或向量语义搜索，仅返回匹配节点的 id、name、type 和简短摘要。
	• 目的：节省 Token，精准定位目标节点。

2. 局部拓扑探索（让 Agent 顺藤摸瓜）

图结构的核心在于关系，必须提供按“跳数（Hop）”探索邻居的能力。
• get_node_details(node_id: str)
	• 功能：读取指定节点对应的 TOML 完整配置（属性、参数等），但不包含邻居的详细信息。
• get_neighbors(node_id: str, direction: Literal["in", "out", "both"] = "both", depth: int = 1)
	• 功能：获取指定节点的上游依赖（in）或下游流向（out）。返回轻量级的子图结构（仅含节点 ID、名称及边的类型/条件）。
	• 建议：限制 depth 最大为 2 或 3，防止单次调用返回子图过大。

3. 路径与全局分析（替代 Agent 的多步推理）

大模型不擅长在多跳关系中做图算法，直接把图算法封装成工具。
• find_path(source_id: str, target_id: str)：查找两个节点之间的依赖链或执行路径。
• get_subgraph_by_domain(domain_or_tag: str)：按业务域或标签导出局部子图（可格式化为 Mermaid 语法或精简的邻接表，LLM 对 Mermaid 的理解极佳）。

4. 受控写入与校验（如果 Agent 需要修改 Graph）

绝对不要让 Agent 直接修改 TOML 文本，否则极易破坏语法或产生悬空指针（Dangling Edges）。
• upsert_node(...) / connect_nodes(source_id, target_id, edge_attrs) / delete_node(node_id)
	• 功能：由后端代码接收结构化参数，自动完成 TOML 序列化、文件写入及双向引用更新。
• validate_graph()
	• 功能：检查是否存在孤立节点、环路（如果是 DAG）、引用了不存在的 node_id 或缺少必填 Schema 字段，并将错误信息返回给 Agent 触发自愈（Self-Correction）。

二、 关键工程实践建议

1. 输出格式优化（节省 50%+ Token）
	• 工具返回给 Agent 时，不要直接返回原始 TOML 字符串。TOML 的表头（[[nodes]]）和冗余缩进在多文件聚合时很占 Token。
	• 推荐将工具返回值序列化为精简 JSON，或者在返回拓扑结构时使用 Mermaid 流程图文本（例如 NodeA[订单服务] -->|触发| NodeB[库存扣减]），大模型对这种格式的推理准确率最高。
2. 文件与节点的映射透明化
	• TOML 可能是“一个文件一个节点”，也可能是一个文件包含多个子图。在后端解析层维护 node_id -> file_path 的映射表，Agent 只需要关心逻辑上的 node_id，无需关心物理文件存储在哪个目录。
3. 写操作自动触发校验
	• 每次 Agent 调用写入类 Tool 时，后端在落盘前自动执行一次 Schema 校验和引用完整性检查；若失败，直接抛出清晰的错误提示（如 "Error: target_id 'node_99' does not exist"），引导 Agent 修正参数。
