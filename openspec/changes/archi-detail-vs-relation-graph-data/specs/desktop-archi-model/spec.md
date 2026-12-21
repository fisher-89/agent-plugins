## RENAMED Requirements

- FROM: `### Requirement: IPC 命令面契约（八命令）`
- TO: `### Requirement: IPC 命令面契约（七命令）`

## MODIFIED Requirements

### Requirement: IPC 命令面契约（七命令）

命令层 SHALL 提供七个命令，全部为薄包装（沿「三件事纪律」：解析入参 → 调 `archi` / store → 映射错误），MUST NOT 承载领域规则（投影、诊断、diff、API 求差全在 `archi`）：

| 命令 | 入参 | 出参 / 语义 |
|---|---|---|
| `archi_graph` | `root` | `ArchiGraph`：正常态（元素 / 关系 / 标记；元素投影 `ArchiElement` 含 `doc` 模型拷贝，`api = declared` 者恒 `null`；关系投影 `ArchiRelation` 含 `apis` 与 `types` 模型拷贝）或停摆态（诊断清单、零图数据） |
| `archi_module` | `root` + `element` | `ArchiModulePage`：`{ detail, slice, rollup }` 三段嵌套——`detail` 为 `ArchiModuleDetail`（与 agent 工具同一投影）：元素 + 邻接 + 子元素 + **`doc`（单值，仅 `api = none` 有值）** + **`api`（并列字段）** + **`fileHash`（声明文件单文件内容哈希）**；`slice` 为子树切片 `{ elements: ArchiElement[], relations: ArchiRelation[] }`；`rollup` 为汇总组 `{ outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] }`（`ArchiRollupGroup = { target, description, apis: String[], types: String[], edges: { from, to }[] }`）；无 `counts`、无 `truncated`（IPC 不截断，长度直接可得）；`docs` 与 `warnings` 两个位次已退役 |
| `archi_change_summary` | `root` + `change_id` | `Option<ArchiChangeSummary>`：以 change 记录解析 worktree（归档 change 回落主仓根），两侧模型结构 diff；模型目录缺席或两侧等价 → `null` |
| `archi_drift` | `root` + `mode` | `ArchiDriftReport`：全量 / 增量两模式同源判定（`mode` = `full` \| `incremental`）；命令层零判定规则 |
| `archi_file_tree` | `root` | `ArchiFileTree`：仓库源文件与模块根的扁平条目投影（左栏文件树，契约归 `desktop-archi-file-tree`）；结构诊断非空 → `Err` |
| `archi_api_check` | `root` | `ArchiApiCheck`：两类生成物与契约渲染结果的**三类差异**（`mismatched` / `orphaned` / `missing`）+ `meta`；零写盘（契约归 `desktop-archi-contract-panel`） |
| `archi_api_generate` | `root` | `ArchiApiWriteOutcome`：把应生成物写盘（`written` / `unchanged` 两列）；**只增只改、从不删文件**；结构诊断非空 → `Err` 且零写盘 |

原 `archi_relation` 命令（`root` + `from` + `to` → `ArchiRelationDetail`）与其出线类型 `ArchiRelationDetail` 已随点边面板退役（理由与迁移见 `desktop-archi-canvas`「关系信息面板（RelationInfo）与边点击」的 REMOVED 条）：IPC 面不再有边事实取样命令，边事实的消费者为漂移对账与 agent 面 `archi_trace(edge)`（共用 `edge_facts` 单点）；模型写工具 `archi_relation`（agent 面工具名）不受影响。

文档正文读取 SHALL 由通用 `commands::fs::read_file`（见 `desktop-file-read`）按绝对路径承担：架构域不持有专用文档读取命令，原 `archi_read_doc`（关联集成员校验 + 读盘）与关联集路径集函数 `dto::linked_doc_paths` 均已退役。

- 全部命令 SHALL 带显式 `root`（MUST NOT 依赖「当前选中 change」一类隐式上下文）；错误面 SHALL 为 `Result<T, String>`（沿既有命令面口径）。
- `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` MUST NOT 写盘；写命令 SHALL 恰为一条——`archi_api_generate`（只写四类生成物，零删除），其余六条 MUST NOT 触碰磁盘。
- **`archi_module` 的 `fileHash` 并列字段**：`ArchiModuleDetail.fileHash: String`（`sha256:<hex>`）SHALL 为「该元素声明文件的当前内容哈希」，与 `drift::file_hash` **同一函数产出**（命令层零新增计算逻辑，投影在 `dto::module_detail` 内完成）。它是 agent 写工具 `expect` 的**读侧闭环**——同一字段名、同一函数、同一前缀；MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合，非同粒度），MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。薄概览条目 MUST NOT 携带该字段。
- **`archi_module` 的 `slice` 与 `rollup` 嵌套段（本变更）**：`slice` SHALL 为 `subtree_slice` 的投影（`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边），`rollup` SHALL 为 `subtree_rollup` 的投影（`outgoing` / `incoming` 两组汇总组，与 agent 工具 `archi_detail` 的 `dependsOn` / `dependedBy` 同源同序）；两段 MUST NOT 带 `counts` / `truncated`（IPC 不截断），MUST NOT 含画布桶（inside / outgoing / incoming 三分桶是视图派生，IPC 只投影领域概念）；`rollup` 的 `description` / `apis` / `types` / `edges` 计算在 `core/archi` 单点完成（见「子树邻域原语单点（subtree_slice / subtree_rollup）」），命令层与 `dto` 零重组；投影复用 `dto::module_detail` 的**同一次 load**（拆 `module_detail_from(loaded, …)` 两入口共用）。
- `archi_api_generate` 只在 `mode = incremental` 的前端调用路径出现（生成权限归 `desktop-archi-contract-panel`）。
- 七个命令 SHALL 登记进命令清单并随 `bindings:export` 生成到 `bindings.ts`（再生成后入库，过期由提交前 `git status` / `git diff` 人工核对——零 diff 守卫已退役，`check` 链只前置重导出、不做生成物比对）。命令清单与出线类型清单的机械守卫（`bindings/mod_test.rs`）SHALL 在同一 change 内随动（条数断言只作清单长度连带核对，MUST NOT 作为语义判据）。**本变更命令面 8 → 7**（`archi_relation` 退役、零新增命令）；出线 DTO 面按 `desktop-ipc-type-bindings` 同批：新增 `ArchiModulePage` / `ArchiRollupGroup`、删 `ArchiRelationDetail`；`ArchiDriftKind` 仍十值、其余封闭词汇零变化。
- **`ArchiElement.doc` 的授权进场口径**：判据 / 纳管 / 检索的入参是 `ArchiElement` 而非模型 AST，故 `paths::carrier_path`、`api::doc_facts`、`api::gating_findings` 的 `none` 支与 `check` 的两支求值都只能从该字段取 `doc` 事实——它是**同一事实的投影拷贝**，不是第二个事实源：与 `ArchiModuleDetail.doc` 同值同源（均拷自模型 `doc` 原文），`api = declared` 元素恒 `null`；`ArchiElementBrief` MUST NOT 带 `doc`（薄条目仍只有 `fqn` / `kind` / `api` / `summary` / `hasPath` 五项），`ArchiApiRef` 逐字不变。
- **`ArchiRelation.apis` / `ArchiRelation.types` 的授权进场口径**：画布侧需要「这条边声明了哪几个名字」才能在点开前先呈现声明清单（两张清单并列），故 `ArchiRelation` SHALL 带 `apis: Vec<String>` 与 `types: Vec<String>`（模型字段的拷贝、缺省空数组、**字段不省略**）；两者都是**同一事实的投影拷贝**，不是第二个事实源，投影 MUST NOT 归一 / 排序以外的改写（顺序由模型原文保留，比对在 `archi` 判定侧做）。`modelFile` / `modelLine` MUST NOT 随这两个字段一起进 `ArchiRelation`（`ArchiRelationDetail` 已退役、无出线位）；组级并集（去重 + 字典序）只在 `subtree_rollup` 的 `RollupGroup.apis` / `.types` 里计算，不改变 `ArchiRelation` 的原文拷贝。
- **`archi_module` 的 `api` 并列字段**：`ArchiModuleDetail` 的并列字段 `api`（`ArchiElement` 与薄概览条目同步带 `api` 状态），语义为「该元素的契约是否在案」——按 `<archi_models_dir>/<分层目录…>/<叶段>.md` 约定定位（模型声明迁入 `graph/model/` 后，`models/` 即契约资产目录，契约落其 `<分层目录…>/` 子目录内），文件不存在即 `status = none`（零配置，且「有契约 / 无契约」成为可枚举事实）。字段结构与定位规则定义归 `desktop-archi-api`，本能力只登记「`archi_module` 出参形状扩展、命令层仍零领域规则」。该字段 MUST NOT 承载协议正文（契约正文与模块文档正文同一通路：由调用方经 `read_file` 自取）。
- **`archi_module` 的 `doc` 并列字段**：`ArchiModuleDetail.doc: Option<String>` 为 repo 相对 POSIX 路径单值（无 `title` / `kind` / `source`），**只有 `api = none` 元素会填**；`api = declared` 元素的入口文档走既有 `api.contractPath`，MUST NOT 在 `doc` 里重复出线（否则元素信息面板会出现两条入口文档）。

#### Scenario: 读命令零写盘

- **WHEN** 依次调用 `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check`
- **THEN** 磁盘字节零变化（模型、源码、文档与四类生成物均只读）；取数结果与 `archi` 投影逐字段一致（命令层零改写）

#### Scenario: doc 单值与 docs 退役在出参可辨

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、以及 `api = declared` 的元素调用 `archi_module`
- **THEN** 前者 `detail.doc` 为该路径串；中者 `detail.doc = null`（字段不省略）；后者 `detail.doc = null` 且入口文档只经 `detail.api.contractPath` 出线；三者响应内 MUST NOT 出现 `docs` 数组、MUST NOT 出现 `warnings` 数组

#### Scenario: 元素投影携带 doc 模型拷贝

- **WHEN** 分别取 `archi_graph` 的 `elements[]`、`archi_module` 的 `detail.element`，以及**薄概览条目**（`ArchiElementBrief`，本仓由 `archi_search` 出线；agent 侧 `archi_detail` 已不出薄概览）
- **THEN** 前两者的元素对象均含 `doc` 字段：`api = none` 者为模型原文、`api = declared` 者为 `null`（字段不省略），且 `archi_graph` 与 `archi_module` 对同一元素给出同一个值；薄概览条目零 `doc` 字段（五项不变）

#### Scenario: 关系投影携带 apis 与 types 模型拷贝且不带声明行号

- **WHEN** 取 `archi_graph` 的 `relations[]`（某元素对模型写了 `apis = ["AgentInput", "SessionPanel"]` 与 `types = ["ArchiGraph", "ArchiRelation"]`），并审查命令清单与 `bindings.ts` / `bindings.zod.ts`
- **THEN** `ArchiRelation.apis` 与 `ArchiRelation.types` 逐字等于模型原文（字段不省略，空则 `[]`），且 MUST NOT 含 `modelFile` / `modelLine`；`archi_relation` 命令与 `ArchiRelationDetail` 在命令清单与两份绑定产物零命中；模型未写 `apis` / `types` 的边两数组为 `[]`（不省略）

#### Scenario: 模型写回原子与零残留

- **WHEN** 通过 `archi_api_generate` 与 agent 写工具写模型 / 生成物，失败路径分别注入
- **THEN** 前者目标行变为新档位且其余内容与注释逐字保留（唯一例外：首部注释块的「（N 元素 / M 关系）」计数括号按重解析结果回填，计数本就准确时零差异）；后者显式 `Err` 且该文件字节零变化（校验先于任何写动作）

#### Scenario: archi_module 出参带 api 并列字段

- **WHEN** 调用 `archi_module(root, element = "Backend.Infra.ArchiRuntime")`（该元素契约在案）与另一无契约元素
- **THEN** 前者 `detail.api.status = "declared"` 且 `contractPath` / `schemaPath` 指向 `<archi_models_dir>/Infra/` 下的实际文件；后者 `detail.api.status = "none"` 且三个路径字段为 `null`；两者其余字段（元素 / 邻接 / 子元素 / `doc` / `fileHash`）语义按本条要求，命令总数恰为七条

#### Scenario: fileHash 与写工具一致

- **WHEN** 对同一元素分别取 `archi_module` 的 `detail.fileHash` 与 `drift::file_hash(该元素声明文件)`
- **THEN** 两者逐字相等（同函数同前缀）；把 `archi_drift` 报告的 `modelHash` 与之比较则不等（不同粒度，MUST NOT 互比）；命令层零新增哈希实现

#### Scenario: 七命令在册且恰一个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰七条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate`），每条各有对应包装；`archi_relation` / `archiRelation` 零命中；源码中含写盘调用的命令恰为 `archi_api_generate` 一条；`bindings.ts` 经 `bindings:export` 生成

#### Scenario: archi_module 返回页三段嵌套

- **WHEN** 调用 `archi_module(root, element = "Backend.Core.Archi")` 并审查响应键集
- **THEN** 顶键恰为 `detail` / `slice` / `rollup`（嵌套，不平铺）：`detail` 含既有 `ArchiModuleDetail` 全部字段；`slice.elements` 为子树 T 成员与跨界端点、`slice.relations` 为触及 T 的叶子边；`rollup.outgoing` / `rollup.incoming` 为汇总组数组（组含 `target` / `description` / `apis` / `types` / `edges`）；响应内零 `counts`、零 `truncated`

#### Scenario: archi_module 与 archi_detail 同源

- **WHEN** 对同一元素分别取 `archi_module` 的 `rollup` 与 `archi_detail` 的 `dependsOn` / `dependedBy`
- **THEN** 两侧组数、组目标与 `description` 拼接串逐组相等（`rollup.outgoing[i].target === dependsOn[i].target`、`incoming[i].target === dependedBy[i].source`）；`slice.relations` 与 `archi_graph.relations` 的对应叶子边 `apis` / `types` 逐字一致；两命令各自只调一次模型 load 的投影入口（`module_detail_from` 共用）

#### Scenario: archi_relation 命令与详情类型退役

- **WHEN** 审查命令清单、`bindings.ts` / `bindings.zod.ts` 与 `core/archi` 出口面
- **THEN** `archi_relation` 命令与 `archi_relation_inner`、`commands/mod.rs` 的注册行、`relation::relation_detail`、`dto::ArchiRelationDetail` 均零命中；`relation::edge_facts` 仍在出口面并供 `archi_trace(edge)` 与漂移对账复用（`api/naming.rs` 与 `drift/mod.rs` 的两消费面措辞改 `edge_facts`）；agent 写工具 `archi_relation`（工具名）不受影响

### Requirement: ModelGraph 单点构建与投影零改写

图 SHALL 在 `archi` 内**只构建一次**（`ModelGraph`，邻接 / 包含两类边由 petgraph 承载），三个消费面（进程内结构校验、`archi_detail` 工具响应、IPC DTO）MUST NOT 各自再建图、再算环、再推祖先。

消费面 MUST 只做**裁剪型投影**（邻域 / 字段子集 / 分页），MUST NOT 重算、MUST NOT 推导、MUST NOT 补默认值。投影 SHALL 由 `archi::dto` 单点提供，命令层与 agent 工具执行体 MUST NOT 自行拼装响应 JSON。

邻域 SHALL 由两个领域原语单点产出（`subtree_slice` / `subtree_rollup`，见「子树邻域原语单点（subtree_slice / subtree_rollup）」）：对外的 `dependsOn` / `dependedBy` SHALL 为 `subtree_rollup` 的汇总组（整棵子树口径，**不再**是直接出边 / 入边列表）；`children` 仍为 `ModelGraph` 的直接子元素（按 FQN 前缀一级）；`ModelGraph::neighborhood` 保留，但只作 `edit` 报错文案的「现有出边」来源，MUST NOT 承担对外邻域语义。画布的 1-hop 分区由 IPC `archi_module` 的 `slice` / `rollup` 与 `detail.children` 在前端视图层派生，MUST NOT 在投影层做二次图遍历求可达性。

#### Scenario: 三个消费面同源

- **WHEN** 同一份含环的模型分别经进程内校验、`archi_detail` 响应与 IPC DTO 输出
- **THEN** 三者对「该模型有环」的结论一致；工具响应与 DTO 的元素 / 关系条数、`modelFile` / `modelLine` 逐一相同

#### Scenario: 投影不补默认值

- **WHEN** 某元素无 `path`、无 `doc`、无 `summary`
- **THEN** 投影输出为空数组 / `null` 的显式字段（不省略字段、不填占位字符串），三面形状一致

#### Scenario: 邻域由领域原语单点产出

- **WHEN** 以 `Backend.Core.Auth` 为聚焦元素请求画布数据与 `archi_detail`
- **THEN** 画布数据取 `archi_module` 的 `slice` / `rollup` 与 `detail.children`；`archi_detail` 的 `dependsOn` / `dependedBy` 与 `archi_module.rollup` 同源（同目标、同拼接 description）；`ModelGraph::neighborhood` 不再喂任何对外邻域，只被 `edit` 报错文案消费

### Requirement: 子树邻域原语单点（subtree_slice / subtree_rollup）

`crates/core/archi` SHALL 提供两个**邻域领域原语**（整棵子树口径，单一实现；MUST NOT 存在第二套邻域分组 / 集合差 / 拼接实现）：

```text
T         = { focus } ∪ { e | e.fqn.startsWith(focus + ".") }     // 整棵子树（不是只直接子元素）
internal  = { r | from ∈ T ∧ to ∈ T }                             // 子树内部边，不参与汇总
outgoing  = group_by(to)   for r: from ∈ T ∧ to ∉ T              // 「我依赖谁」
incoming  = group_by(from) for r: to ∈ T ∧ from ∉ T              // 「谁依赖我」
RollupGroup = { target, description, apis: String[], types: String[], edges: { from, to }[] }
```

- **`subtree_slice(model, fqn)`** → `{ members, internal, incoming, outgoing }`：成员 = T ∪ 跨界端点；边 = 触及 T 的叶子边。消费面 SHALL 为 IPC `archi_module` 的 `slice` 与 `trace.rs::subtree`（**同一 slice**；节点 ≤ 120 / 边 ≤ 240 的上限与 `truncated` 留 trace 层，`counts` 的 `internal` / `incoming` / `outgoing` 口径逐字不变）。
- **`subtree_rollup(model, fqn)`** → `{ outgoing: RollupGroup[], incoming: RollupGroup[] }`：消费面 SHALL 为 IPC `archi_module` 的 `rollup`、`archi_detail` 的 `dependsOn` / `dependedBy`、`dto::topology_asset` 的 `out` / `in`、`archi_resolve.neighbors`。
- **组内并集**：`apis` / `types` = 组内贡献子边的并集 → 去重 → 字典序（底层算好，消费面 MUST NOT 再归并）；`edges` = 贡献叶子边 `{ from, to }`（模型里 `(from, to)` 唯一；组的 mark 最严重、exemptKinds 并集、`surfaceUsage` 反查都以它为准）。
- **`description` 拼接（所有组含单边统一）**：每条贡献子边一行 `[<实际from> -> <实际to>]\n <description>\n`；子边顺序按模型 `(from, to)` 序（同一输入逐字节同）；`desc` 为 `None`（模型 `Relation.description: Option<String>`）时**头行仍在**、只缺正文行（渲染侧折叠）。
- **度数口径对齐**：`dto::topology_asset` 的 `out` / `in` SHALL 为 `rollup.outgoing.len()` / `rollup.incoming.len()`（**组数**，取代直接边数）；`archi_resolve.neighbors` 的 `MAX_NEIGHBORS = 20` 切的是**组数**（每侧）。
- **`children` 不变**：直接子元素仍由 `ModelGraph` 按 FQN 前缀一级给出；`ModelGraph::neighborhood` 保留（`edit` 报错文案来源），MUST NOT 作为对外邻域语义。

#### Scenario: 整棵子树汇总（容器不再恒 0）

- **WHEN** 对 `Backend.Core`（`composite`，直接出入边均为 0）取 `subtree_rollup`
- **THEN** `incoming` 非空（整棵子树入向汇总组，本仓实测 7 组）、`outgoing` 为空数组；`dto::topology_asset` 的 `out` / `in` 读数为 0 / 7（不再是 0 / 0）

#### Scenario: 组内并集与贡献边

- **WHEN** 某汇总组由三条叶子边贡献（其中两条声明同一 `apis` 名、另一条声明一个 `types` 名）
- **THEN** 组的 `apis` / `types` 为去重后的字典序并集；`edges` 恰三条 `{ from, to }` 且按模型 `(from, to)` 序；同输入两次调用逐字节相等

#### Scenario: description 统一前缀与无 desc 规则

- **WHEN** 分取单边组、多边组、以及一条 `desc = None` 的子边所在组
- **THEN** 单边组与多边组的 `description` 都带 `[<实际from> -> <实际to>]\n` 前缀（单边不省略）；`desc = None` 的子边仍输出头行 `[<from> -> <to>]\n`、无正文行；多边组按模型 `(from, to)` 序逐行拼接

#### Scenario: 单一实现与单一消费面切片

- **WHEN** 审查 `core/archi` 与各消费面源码
- **THEN** 邻域分桶 / 组内并集 / 拼接只在两个原语内出现一次；`trace.rs::subtree` 与 IPC `slice` 共用 `subtree_slice`；`archi_detail` / IPC `rollup` / `topology_asset` / `resolve.neighbors` 共用 `subtree_rollup`；画布三分桶（inside / outgoing / incoming）不在 IPC 出线面

## Module Contract

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/graph.rs` / `mod.rs`（`Backend.Core.Archi`） | 邻域原语单点 | 新增 `subtree_slice(model, fqn)` / `subtree_rollup(model, fqn)`：子树 T、`internal` / `outgoing` / `incoming` 分桶、`RollupGroup` 组内 `apis` / `types` 并集去重字典序、`edges` 贡献叶子边（模型 `(from,to)` 序）、`description` 统一拼接（无 desc 头行仍在）；唯一实现 |
| `crates/core/archi/src/trace.rs`（`Backend.Core.Archi`） | `subtree` 换原语 | `subtree` 改走 `subtree_slice`；节点 ≤ 120 / 边 ≤ 240 上限与 `truncated` 留本层；三类边计数口径逐字不变 |
| `crates/core/archi/src/dto.rs`（`Backend.Core.Archi`） | 出线投影换面 | 新增 `ArchiModulePage` / `ArchiRollupGroup`（`specta::Type` + camelCase；`slice` / `rollup` 为嵌套内联形状）；`module_detail` 拆 `module_detail_from(loaded, …)` 两入口共用同一次 load；`topology_asset` 的 `out` / `in` 改读 `subtree_rollup` 组数；删 `ArchiRelationDetail`；`ArchiModuleDetail` 字段面零变化 |
| `crates/core/archi/src/resolve.rs`（`Backend.Core.Archi`） | 邻居走汇总组 | `ResolveNeighbors` 的 `dependsOn` / `dependedBy` 改由 `subtree_rollup` 产出；`MAX_NEIGHBORS = 20` 切组数；模块头 / `MAX_NEIGHBORS` doc / `resolve_element` doc 措辞改 rollup 语义 |
| `crates/core/archi/src/relation.rs` / `lib.rs`（`Backend.Core.Archi`） | 退役详情面 | 删 `relation_detail`；`lib.rs` 出口 `pub use relation::{edge_facts, relation_detail}` 只留 `edge_facts`；模块头 / `facts_at` doc 只余 `edge_facts`；`edge_facts` 本体零改动 |
| `crates/core/archi/src/api/naming.rs` / `drift/mod.rs`（`Backend.Core.Archi`） | 两消费面措辞 | 「两消费面：漂移对账与 relation_detail」→ 「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」 |
| `crates/core/archi/src/lib.i.rs`（`Backend.Core.Archi`） | 生成物（非手改） | `archi_contract generate` 重生：`ArchiModulePage` / `ArchiRollupGroup` 进场、`ArchiRelationDetail` 离场 |
| `src-tauri/src/commands/archi/mod.rs` / `src-tauri/src/commands/mod.rs`（`Backend.Shell`） | 命令面 | `archi_module` 出参换 `ArchiModulePage`（命令数不变）；删 `archi_relation` / `archi_relation_inner` 与 `all_commands!` 注册行；`archi_module_inner` 投影仍只调 `archi::dto` |
| `src-tauri/src/bindings/mod_test.rs`（`Backend.Shell`） | 清单守卫 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27（删 `ArchiRelationDetail`，按字典序增 `ArchiModulePage` / `ArchiRollupGroup`）；长度断言与序断言同批（以实测核对）。另见 `desktop-ipc-type-bindings` |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` + `Archi.md`（`Backend.Core.Archi` 契约资产） | 接口面 / 文档措辞 | `ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` 三处 description 与面地图「一跳邻居」措辞随实现相位同批；**本相位不写 `.schema.json`** |
| 本能力 `## Purpose` | 口径与标题同源 | 写「与七命令 IPC 契约」——标题、Purpose 同批体现命令数（`archi_relation` 退役） |
