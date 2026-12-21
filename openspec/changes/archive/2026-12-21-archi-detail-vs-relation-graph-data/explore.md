# archi_detail 与架构页关系图：两套邻域数据面之比

workflow_type: requirement

> **状态**：设计已定稿（整理自 16 轮讨论），**尚未落 spec / change / 代码**。
> 本文是定稿版——把原逐轮记录合并成「问题 → 定稿设计 → 裁定总表 → 落地清单 → 遗留」。
> 另档：层级边与依赖的存量打结 → `.dev-team/explores/hierarchy-edge-vs-dependency.md`

## 一句话

`archi_detail`（Agent 工具）与架构页元素页追到同一个 `dto::module_detail`，**焦点元素的面本来就是同一份**；
分叉在**邻域怎么切**（两套实现、两套语义）与**边上挂什么**（四种 struct）。本方案把邻域收成一套领域原语
（`subtree_slice` + `subtree_rollup`），让两个消费面取**同一份结果**、只差投影：
**Agent Tool 裁切（上下文预算），IPC 全量**。

---

## 一、问题（调研结论）

### 1.1 两套邻域派生

```
后端 ModelGraph::neighborhood(fqn)      depends_on / depended_by / children     不过滤、无 inside
前端 toNeighborhood(graph, focus)       inside / outgoing / incoming（+ 过滤）  有 inside、过滤父子边、手写正则
```

「同一个 1-hop 邻域」没有单点定义。前端那条子元素正则 `focus.replace('.', '\\.')` 只转义**首个** `.`
（`use-relation-graph.ts:102`），三段 FQN 会把 `B.C` 间变成通配符 → 可能误配。

### 1.2 「一条关系」四处不同 struct

```
  ArchiRelation        from,to,description,mark,reason,apis[],types[]     ← 画布 / 全量图
  ArchiDependsOn       target,description                                 ← archi_detail 出边
  ArchiDependedBy      source,description                                 ← archi_detail 入边
  TopologyEdge         from,to,description,apis[],types[]                 ← archi_trace
  ArchiRelationDetail  …declared/used/usedNotDeclared/declaredNotUsed/occurrences  ← archi_relation（点边，将退役）
```

### 1.3 信息差异（`archi_detail` vs 关系图 tab）

| 维度 | `archi_detail`（工具） | 关系图 tab |
|---|---|---|
| 焦点元素本体 / 三路径 / 入口三态 / fileHash / assets / reading | ✅ `module_detail` 全量（`assets.interface` 十字段含 `reexportedAs`） | 画布只画 shortName；同屏 `ModelInfo` 走 `archi_module`（同一份 detail） |
| 出边 / 入边 | 只有 `{target, description}` | 完整 `ArchiRelation`（apis/types → 线形·权重；mark → 染色；reason） |
| 子元素内部边（inside） | ❌（`children` 只有 FQN） | ✅ |
| 边对账事实（used / 两桶 / 命中点） | ❌ 要 `archi_trace(edge)` | 点边 → `RelationInfo`（`archi_relation`）+ `exemptKinds` |
| 邻域边界 | `ModelGraph::neighborhood` 不过滤、无 inside | `toNeighborhood` 过滤父子边、有 inside |
| 结构错 | `Err` + 诊断清单 | 图停摆（空图 + diagnostics） |
| 截断 | 无截断字段，有 `cap_result`（50 000 B）收口风险 | 无（全量 graph 在手） |
| 取数成本 | 每次全量 load + 3 次读盘 + fileHash，零缓存 | `archi_graph` 一次 → focus 切换零 invoke（`useArchiModule` 本来就在发） |

### 1.4 其他分叉（不是投影差异，但会误导）

- **快照时序**：页面 graph / drift / module 三次独立 invoke + 手动刷新；agent 每次现读盘。
- **worktree**：change 会话里 agent 读 worktree 模型；架构页读主仓（测试守此行为）。
- **`archi_relation` 的 `mark/reason` 恒 `None`**（死字段）：页面用 `driftMarks` 叠过的 graph；agent 走 `archi_trace(edge)`。
- **findings 两套过滤**（→ 遗留 C）：页面 `finding.element === fqn` vs `archi_check(elements)` 的 scope（∪ target / 文件 / 层级）。
- **画布上「父子边」被过滤**（`outgoing = from===focus && !isChildFqn(to)`）vs `archi_detail` 不过滤 —— 同一事实两种答案。

---

## 二、定稿设计

### 2.1 领域原语（`core/archi`，单一实现）

```
T         = { focus } ∪ { e | e.fqn.startsWith(focus + ".") }     // 整棵子树（不是只直接子元素）
internal  = { r | from ∈ T ∧ to ∈ T }                             // 子树内部边，不参与汇总
outgoing  = group_by(to)   for r: from ∈ T ∧ to ∉ T              // 「我依赖谁」
incoming  = group_by(from) for r: to ∈ T ∧ from ∉ T              // 「谁依赖我」
```

两个原语，两处消费：

| 原语 | 产出 | 消费者 |
|---|---|---|
| `subtree_slice(model, fqn)` | `{ members, internal, incoming, outgoing }`（成员 = T ∪ 跨界端点；边 = 触及 T 的叶子边） | IPC `slice`；`trace.rs::subtree`（上限 / 截断留在 trace 层：120 节点 / 240 边） |
| `subtree_rollup(model, fqn)` | `{ outgoing: RollupGroup[], incoming: RollupGroup[] }` | IPC `rollup`；`archi_detail.dependsOn/dependedBy`；`assets.topology.out/in`；`archi_resolve.neighbors` |

```
RollupGroup = { target, description, apis: String[], types: String[], edges: {from, to}[] }
```

- `apis` / `types` = 组内并集 → 去重 → 字典序（底层算好）。
- `edges` = 贡献叶子边（`{from,to}` 二键就够——模型里 `(from,to)` 唯一）。有它的原因：组 mark（最严重）、
  `exemptKinds` 并集、`surfaceUsage` 反查都要「这组由哪几条叶子边组成」；没它 TS 得再 group 一遍（第二份分组实现）。
- `description` 拼接（**所有组含单边统一**）：每条贡献子边一行

```
[<实际from> -> <实际to>]
 <description>
```

  - 子边顺序确定性：按模型 `(from, to)` 序（保证同输入逐字节同）。
  - `desc` 为 `None`（`Relation.description: Option<String>`）时**头行仍在**、只是没有正文行
    （`format!("[{from} -> {to}]\n{desc}\n")`，渲染侧折叠）。本仓 145 条关系 0 条无 desc，是防未来的规则。

### 2.2 两个消费面（同一份 rollup，只差投影）

```
core/archi: subtree_rollup(&Model, focus) -> { outgoing, incoming }
   │
   ├──▶ Agent Tool `archi_detail`  裁切（上下文预算）
   │        dependsOn/dependedBy = [{ target, description }]   （形态不动；无 apis/types/edges；下钻走 archi_trace）
   │
   └──▶ IPC `archi_module`        全量（本地 IPC，无上下文预算）
            detail + slice + rollup
```

### 2.3 IPC 形状（定稿）

```
ArchiModulePage  ← archi_module 的返回，**就地替换**（命令数不变，零新命令）
{
  detail: ArchiModuleDetail,      // 公共面：与 archi_detail 同一投影、同一类型（嵌套同型 ⇒ 机械不漂移）
  slice:  { elements: ArchiElement[], relations: ArchiRelation[] },     // 子树切片（画布邻域图、driftMarks、ExemptSection）
  rollup: { outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] }, // 汇总组（画布分区、surfaceUsage）
}
ArchiRollupGroup = { target, description, apis: String[], types: String[], edges: {from, to}[] }
```

- **嵌套**（`detail` / `slice` / `rollup`），不平铺。
- **不带 `counts`**、**不带 `truncated`**：IPC 切片不截断（实测最大 ~23 KB；rollup 最大 6.5 KB），`length` 直接可得。
- 只投影**领域概念**（模块 + 子树切片 + 汇总组）；画布 1-hop 分区（inside / outgoing / incoming 桶）是**视图派生**，
  IPC 不给桶、不认画布。
- 投影实现复用 `dto::module_detail` 的**同一次 load**（拆 `module_detail_from(loaded, …)` 两入口共用）。

### 2.4 前端展示

```
画布（关系图 tab）
  slice.elements / slice.relations   → 画布图数据
  detail.children（FQN 列表）        → 精确 FQN 集合派生 1-hop 分区（删 toNeighborhood 与 isChildFqn 正则）
  rollup.outgoing / rollup.incoming  → 「依赖以下模块 / 被以下模块引用」两个分区的成员（组）
  组的 apis / types                  → rollup 的并集（线形、权重、hover 标签）
  组的 mark                          → 组内最严重（严重度序单点：unfulfilled > crossKind > exempt > none）
  组的 reason                        → 各贡献子边 `[from -> to]\n <reason>\n` 拼接（同 description 句式）

driftMarks(report, sliceLikeGraph)   → 直接喂切片（键同：叶子 (from,to)）；函数本体零改动
ApiPanel surfaceUsage                → 喂汇总 rollup（与关系图一致：图上看到的组即计数单位）
ExemptSection（ModelInfo 豁免段）    → exemptKinds 改接进来（见 2.6）
```

- **点边下线**：点击边不再触发任何取数 / 面板（因汇总边 `(focus → target)` 在模型里未必已声明对，
  `archi_relation` 也会落空）。随之 `RelationInfo` 退役、`use-archi-relation.ts` 退役。
- **严重度序**单点（`lib/marks.ts` 一侧），按词表全四值定义（`crossKind` 当前无生产者，不要按现有两值剪）。
- 组内混标是本仓真实：`Desktop.Views → Ui`（none×10 + exempt×1）、`Views.Changes → Ui`、`Components ← Views.Changes.Agent`。

### 2.5 口径对齐（展示面读 rollup 组数）

| 位置 | 现在 | 对齐后 |
|---|---|---|
| `dto::topology_asset` 的 `out` / `in` | `neighborhood.depends_on.len()`（直接边数） | `rollup.outgoing.len()` / `rollup.incoming.len()`（组数） |
| `archi_resolve.neighbors.dependsOn/dependedBy` | `graph.neighborhood(fqn)` 直接边列表，`MAX_NEIGHBORS=20` 截断 | 同一 `subtree_rollup`；`MAX_NEIGHBORS=20` 切的是**组数** |

`graph.neighborhood` 保留（`edit/mod.rs` 报错文案的「现有出边」来源）；`children` 仍是直接子元素。

### 2.6 `exemptKinds` 改接线 + `ExemptSection` 行文案

```
architecture-panel.tsx:37-52   exemptKinds: Map<from->to, kind[]>  ← report.suppressed 成对条目（零新 invoke）
   ▼ 现在：… → selection.exemptKinds → ArchitectureNode → RelationInfo 空态③
   ▼ 改后：… → ArchitectureNode.inspector.exemptKinds → ModelInfo → ExemptSection
          （selection / onRetry 两条线随 RelationInfo 一起退）
```

| 面 | `reason` 的形 |
|---|---|
| **叶级**（`drift-marks.ts` 写进 `ArchiRelation.reason`，`ExemptSection` 读） | **裸 reason**；同 `(from,to)` 多条 suppressed → 用 `\n` 拼（替代现在 `exempt.set(key, entry.reason)` 的**覆盖写**） |
| **组级**（前端派生给汇总组显示） | 各贡献子边 `[<from> -> <to>]\n <reason>\n` 拼接（同 description 句式） |

`ExemptSection` 行定稿（DOM / testid `archi-exempt-reason` 沿用）：

```
{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}
                                        ← reason 裸文本；多条含 \n，既有 div 的 break-all 自然折行
                                        ← 查不到 kinds 时省去括号
```

- 前缀只给**组级**（叶级行自己已写 `{from} → {to}`，加前缀是重复）。
- 改接线的动机：rollup 后一个汇总组可能由多条子边组成、被**不同检查项**分别豁免 ⇒ 组级 kind 清单是并集，更有信息量。
- 与 rollup 的衔接：组级 kind 并集 = 在切片叶子边上跑 driftMarks 后按汇总组取并集（与「组 mark 取最严重」同一取数侧纯函数）。

### 2.7 `archi_relation` IPC 命令退役

**先分清同名两物**：agent 的**写工具**也叫 `archi_relation`（`mount.rs::ARCHI_RELATION_TOOL`，upsert/delete 一条边）——**不动**；
退役的是 **IPC 命令** `archi_relation(root, from, to)`（点边详情的取数口，唯一调用方 `use-archi-relation.ts`）。

| 层 | 删除项 |
|---|---|
| 命令层 | `commands/archi/mod.rs` 的 `archi_relation` + `archi_relation_inner`；`commands/mod.rs` 注册行 |
| 领域层 | `relation::relation_detail`、`dto::ArchiRelationDetail`；`lib.rs` 的 `pub use relation::{edge_facts, relation_detail}` 去后半；`relation.rs` 头改（只余 `edge_facts`） |
| 契约 | `Archi.schema.json` 删 `ArchiRelationDetail` 的 `$defs` → 重出 `lib.i.rs` → `bindings:export` |
| 措辞 | `api/naming.rs`、`drift/mod.rs:946/953`「两消费面：漂移对账与 relation_detail」→ 改为「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」（两消费者确实还在） |

**保留**：`relation::edge_facts`（`archi_trace(edge)`）、`drift::api_buckets_by_kind`、agent 写工具 `archi_relation`、
`edit/mod.rs:1408` 指向写工具的错误文案。

### 2.8 措辞改口（「一跳邻居」→ rollup 语义）

| 位置 | 改 |
|---|---|
| `Archi.schema.json` `ResolveNeighbors.description` / `ResolveElement.neighbors.description` / `ResolveNeighbor.description` | 「一跳邻居…」→ rollup 语义（汇总组、拼接说明） |
| `resolve.rs` 模块头 2/5 行、`MAX_NEIGHBORS` doc 48 行、`resolve_element` doc 255 行 | 「一跳邻居」「每元素一跳邻居上限（每侧）」 |
| `mount.rs` `archi_resolve` 描述 382 行 | 「一跳邻居」 |
| `Archi.md` 面地图 28 行 | 「一跳邻居」 |
| `desktop-archi-agent` 220 / 544 行 | 「一跳邻居是谁」等 |
| 生成物 | `lib.i.rs`（`archi_contract generate`）、`bindings.ts` JSDoc（`bindings:export`）随动 |

---

## 三、裁定总表（本方案全量，1–16 轮合并）

| # | 事项 | 定 |
|---|---|---|
| 1 | 邻域原语 | `subtree_slice` + `subtree_rollup`（`core/archi` 单一实现）；`trace.rs::subtree` 走同一 slice（上限截断留 trace 层） |
| 2 | 汇总粒度 | 整棵子树 T（非只直接子元素）；`apis`/`types` 组内并集去重字典序 |
| 3 | 汇总计算位置 | 底层算一次；**Agent Tool 裁切、IPC 全量**（同一结果、只差投影） |
| 4 | `archi_detail` 的 `dependsOn/dependedBy` | 形态不动：`{ target, description }`（拼接串）；无 apis/types/edges；下钻走 `archi_trace` |
| 5 | IPC 命令 | **就地改 `archi_module`** 返回类型 `ArchiModulePage`（命令数不变、零新命令） |
| 6 | IPC 形状 | **嵌套** `{ detail, slice:{elements,relations}, rollup:{outgoing,incoming} }`；`ArchiRollupGroup = {target, description, apis, types, edges}`；**无 counts / 无 truncated** |
| 7 | `description` 拼接 | 所有组（含单边）统一 `[<实际from> -> <实际to>]\n <desc>\n`；**无 desc 仍出头行**（正文行可缺） |
| 8 | 组 mark | 组内最严重（严重度序单点 `unfulfilled > crossKind > exempt > none`，按词表全四值定义） |
| 9 | 组 reason | 各贡献子边 `[from -> to]\n <reason>\n` 拼接；叶级 reason 裸文本、多条 `\n` 拼（覆盖写改拼接） |
| 10 | `driftMarks` | 喂**切片** relations（同形 `{elements,relations,diagnostics:[]}`、键同叶子 `(from,to)`）；函数本体零改动 |
| 11 | `surfaceUsage` | 喂**汇总**（组粒度；与关系图一致）；组内并集 apis/types 按声明者去重 |
| 12 | `exemptKinds` | **改接线**到 `ModelInfo.ExemptSection`（不删）；行文案 `{from} → {to}：已豁免（{kinds}）：{reason}` |
| 13 | 画布桶 | 前端从 `slice` + `detail.children` 精确 FQN 集合派生；**删 `toNeighborhood` 与 `isChildFqn` 正则** |
| 14 | 点边 | **下线**；`RelationInfo` / `use-archi-relation.ts` 退役；**IPC `archi_relation` 命令退役** |
| 15 | `topology.out/in` 与 `resolve.neighbors` | 跟 rollup **组数**对齐；`MAX_NEIGHBORS=20` 切组数 |
| 16 | 措辞 | 「一跳邻居」等改 rollup 语义（逐处见 2.8） |
| 17 | 范围纪律 | **只做数据透视**，不动检查规则、不加结构诊断 |

**撤出本方案**（另档 `hierarchy-edge-vs-dependency.md`）：

- `DependsOnDescendant` 新结构诊断（第二轮提、第十二轮撤）——现状无 bug：`depends_on_ancestor` 只拦子→祖先，
  本仓 11 条父→子边合法且是真实依赖。
- drift 对层级边不产 `undeclaredDependency`（27/28 条是子→祖先的存量噪音）——既有规则 × 既有数据的打结，另档。

---

## 四、落地清单（按层）

### 领域层 `crates/core/archi`

| 文件 | 改 |
|---|---|
| `trace.rs` | `subtree` 改走 `subtree_slice`（上限/截断留本层） |
| 新（`mod.rs` 或 `graph.rs`） | `subtree_slice` / `subtree_rollup` |
| `dto.rs` | 新 `ArchiModulePage` / `ArchiRollupGroup`（`specta::Type` + camelCase）；`module_detail` 拆 `module_detail_from(loaded, …)`；`topology_asset` 读 rollup 组数 |
| `resolve.rs` | `ResolveNeighbors` 走 rollup；`MAX_NEIGHBORS=20` 切组数；措辞 |
| `relation.rs` | 删 `relation_detail`；模块头 / `facts_at` doc |
| `api/naming.rs`、`drift/mod.rs` | 两消费面措辞改 `edge_facts` |
| `lib.rs` | `pub use relation::{edge_facts, relation_detail}` → 去 `relation_detail` |
| `lib.i.rs` | `archi_contract generate` 重生 |

### IPC / 绑定 `src-tauri/src`

| 文件 | 改 |
|---|---|
| `commands/archi/mod.rs` | `archi_module` 返回 `ArchiModulePage`；删 `archi_relation` / `archi_relation_inner` |
| `commands/mod.rs` | 删注册行 |
| `bindings/mod_test.rs` | `COMMAND_NAMES` 67 → 66、`COMMAND_WRAPPERS` 同、`ARCHI_COMMANDS` 8 → 7；DTO 清单同时删 `ArchiRelationDetail` 并新增 `ArchiModulePage` / `ArchiRollupGroup` → 长度断言按实测同批（含序断言、尾部追加序） |
| 生成物 | `bindings.ts` / `bindings.zod.ts`（`bindings:export`）、`lib.i.rs`（`archi_contract generate`）零手改 |

### 前端 `views/architecture`

| 文件 | 改 |
|---|---|
| `hooks/use-archi-module.ts` | 返回类型 `ArchiModulePage`（detail/slice/rollup） |
| `components/architecture-panel.tsx` | 取数分发 slice/rollup；`exemptKinds` 构造保留（`exemptKinds={exemptKinds}` 原样） |
| `components/dashboard/architecture-dashboard.tsx` | 删 `RelationSelection` / `relationOf` / `selectionOf` / `useArchiRelation` / `selectedEdge`；`exemptKinds` 进 `inspector` |
| `components/dashboard/architecture-node.tsx` | `InspectorInputs` 去 `selection` / `onRetry`，加 `exemptKinds`；`InspectorPanels` 两态塌成恒 `ModelInfo` |
| `components/graph/use-relation-graph.ts` | **删 `toNeighborhood` 与 `isChildFqn` 正则**；吃 `slice` + `detail.children`；分区成员取 `rollup` |
| `components/dashboard/relation-info.tsx`、`use-archi-relation.ts` | 整件删除 |
| `components/model-info.tsx` | `ElementDrawerProps` 加 `exemptKinds`；`ExemptSection` 行加 kinds |
| `lib/drift-marks.ts` | exempt 多 kind reason 聚合（覆盖写 → `\n` 拼）；喂切片 |
| `lib/surface-usage.ts` | 喂 rollup 组 |
| `lib/marks.ts` | 严重度序单点（四值） |
| 测试 | `model-info.test.tsx` 20 处 `<ModelInfo` 补 prop；`architecture-panel.test.tsx:3302-3338` 源码自证锚与 3295「已豁免（未知）」随 RelationInfo 改/删；`api-panel.test.tsx`、`use-archi-module.test.ts` |

### 规格与文档

| 文档 | 改 |
|---|---|
| `desktop-archi-model` | 「IPC 命令面契约（八命令）」→ 七命令 + `archi_module` 返回形状行 |
| `desktop-archi-agent` | `archi_detail` 的 dependsOn/dependedBy 汇总语义；220/544 行措辞 |
| `desktop-archi-canvas` | 「关系信息面板（RelationInfo）与边点击」整条 + 场景删；「`archi_module` 恰两次」等计数断言 |
| `desktop-archi-drift` | 「两消费面同源」场景（`archi_relation` → `archi_trace(edge)`） |
| `desktop-archi-contract-panel` | 266 行「零新 invoke / archi_module 恰两次」场景 |
| `desktop-ipc-type-bindings` | 清单 / 生成物条目 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | `ResolveNeighbors` 等三处 description |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 面地图 28 行 |
| `mount.rs` | `archi_resolve` 描述 382 行（`archi_detail` 描述不逐字段枚举，无需改） |

### 数据 / 夹具（会翻面的既有断言）

- `dto_test.rs` 的 `healthy_dir` 含 `App → App.Auth`（父→子，31 处引用）——本方案**不新增诊断**（`DependsOnDescendant` 已撤），
  不因此停摆；但 topology / `dependsOn` 读数对齐 rollup 后，相关断言要按汇总组重录。
- `resolve_test.rs` 的 `hub_dir`（`Hub → Hub.N00..N20` 21 条父→子）：`Nxx` 全在 `Hub` 的 T 里 ⇒ 全成 internal，
  **`MAX_NEIGHBORS=20` 组数截断的夹具要重写成「Hub 指向 21 个外部对端」**。
- `trace_test.rs` 链夹具（`Root → Root.A → Root.A.B → Root.A.B.C`）与 `edit/mod_test.rs` 的 `SPLIT_RELATION_SOURCE`：
  保持合法（无 Descendant 诊断）：**词表 11→12 的爆点全部作废**。

---

## 五、遗留未定（3 条）

| # | 遗留 | 说明 |
|---|---|---|
| C | **findings 作用域两套过滤** | 页面 `finding.element === fqn` 严格等值 vs `archi_check(elements)` 的 scope = element ∪ target ∪ occurrences 文件 ∪ 层级前缀。第 1 轮建议抽 `findingsForElement` 单点未裁定。第 14 轮 IPC 形状 `detail/slice/rollup` **不含 findings** ⇒ 等于默认「页面继续回 `report` 筛」，但没写明 |
| D | **`archi_detail` 的 `cap_result`（50 000 B）豁免** | detail 无 `truncated` 字段、邻域无上界属结构性敞口；取消 apis/types/edges 后变薄；「豁免收口 or 加 `truncated`」未裁定 |
| E | 另档 `hierarchy-edge-vs-dependency.md` | L1 认层级边合法 / L2 重构兜底归属 / L3 drift 层级对不报 / L4 维持现状，待裁决 |

**纸面裁定未落地**：第 2–16 轮所有裁定只在笔记里，未写 spec、未起 change。

---

## 附录 A：实测数据（本仓 55 元素 / 145 关系）

```
切片体量（JSON 字节）                          汇总组体量（组含 apis/types + edges）
整图                35 KB                      Desktop.Components.Agent    out 5 / in 7    2763 B
focus Backend       12 KB（21 元素 / 49 边）     Desktop.Views               out 9 / in 1    4259 B
focus Desktop       23 KB（34 / 96）            Backend.Core                out 0 / in 7    6483 B
focus Agent         10 KB（20 / 30）            Desktop.Components          out 1 / in 15   4138 B
focus Ui（叶）       12 KB（29 / 28）            Desktop.Views.Architecture  out 5 / in 3    1372 B
focus Archi（叶）     1.8 KB（5 / 4）            Backend.Core.Archi          out 1 / in 3    1084 B

topology.out/in 对齐后的读数变化
  Backend.Core（composite）   0/0 → 0/7        Desktop.Components   0/0 → 1/15
  Backend.Infra               0/0 → 8/1        Desktop.Views        0/0 → 9/1
  Desktop.Components.Agent    6/7 → 5/7

surfaceUsage 汇总的连带
  Desktop.Components.Standard  入向 0 → 12 组（schema 留白，眼前无渲染差）
  Desktop.Components.Agent     7 → 7 组（不变）

archi_detail 裁切（dependsOn/dependedBy = {target, description}）体量
  Backend.Core          full 4822   thin 205
  Backend.Infra         full 4027   thin 239
  Desktop.Components.Ui full 1796   thin 900
  全 55 元素平均 full ≈ 806 字节

层级边（两个方向）——不属于本方案，另档统计
  祖先 → 后代 已声明 11 条（9 直接 + 2 跨级）—— 全部是真实依赖（兜底文件 / barrel / 装配文件）
  后代 → 祖先 扫描事实 27 条（undeclaredDependency 28 条里 27 条）—— 写不进模型（dependsOnAncestor 停摆）
```

## 附录 B：已撤 / 被否的旧决定（避免重翻）

| 旧决定 | 何时 | 现状态 |
|---|---|---|
| 新增 `DependsOnDescendant` 结构诊断（词表 11→12） | 第 2 轮 | **撤**（第 12 轮）——现状无 bug、11 条边真实依赖 |
| drift 对层级边不产 `undeclaredDependency` | 第 2 轮 | **撤出本方案**（第 12 轮）→ 另档 |
| 切片带 `counts` | 第 4 轮 | **不带**（第 12 轮）——IPC 不截断、`length` 可得 |
| 「无 desc 略过（不占行）」 | 第 6 轮 | **改**（第 16 轮）——头行恒在、正文行可缺 |
| 「单边组保留原 desc、不加前缀」 | 第 6 轮 | **改**（第 14 轮）——所有组含单边统一前缀 |
| `archi_module_page` 新命令（九条） | 第 2/3 轮 | **否**（第 3 轮）——就地改 `archi_module`，零新命令 |
| 画布桶（inside/outgoing/incoming）进 IPC | 第 2 轮 | **否**（第 3 轮）——IPC 只投影领域概念 |
| 汇总组只给 `{target, edges}` 或 `{target, apis, types}` | 第 5 轮 | **改**（第 11 轮）——IPC 全量 `RollupGroup`；工具 `{target, description}` |
| `[from -> to]` 前缀也用于**叶级** reason | 第 14 轮 | **改**（第 16 轮）——前缀只给组级；叶级裸文本 |
| `exemptKinds` 删除 | 第 8 轮 | **否**（第 9 轮）——改接线到 `ExemptSection` |

## 附录 C：旁支——reexport 规则合入后的文档审计（已完成）

`rust-reexport-alias-materialization` 归档（commit `310593f` / `c2dea83`）后做的审计，**结论已落盘（commit `d8cafbd`）**：

- 契约面新增第四种 `properties` 落点「op reexport」（`$ref` → 同 crate 子元素 `#/properties/<op>`）；`apiRefMissing` 射程扩；
  `apiUndeclared` 名字去重；`ArchiInterfaceAsset` 增 `reexportedAs`（**十字段**）+ `ArchiReexportAlias`；`interface.ops` 收 op reexport 键；
  画布公共面 / 抽屉三处展示；`archi-knowledge` 两句。
- 已改：`desktop-ipc-type-bindings` 的 `ArchiInterfaceAsset` 表行（补 `reexportedAs`）· `ArchiDriftKind` 九值→**十值**；
  `desktop-archi-api-check` 基线表加「历史快照」行（`apiUndeclared` 另增三条 warn）；`Architecture.md` 公共面段四处（架构 Agent 落）。
- 与本方案交叉：`reexportedAs` 嵌在 `detail.assets.interface` 里随 `ArchiModulePage.detail` 自动带上；
  rollup 的 `apis/types` 里可能出现 reexport 别名（`ask_validate`）——它本身就是目标公共面的名字，天然可进关系名单。
