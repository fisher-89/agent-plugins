# 提案：archi_detail 与架构页关系图统一邻域数据面（子树切片 + 汇总组）

## 问题

**同一个邻域有两套派生、两种语义**：后端 `ModelGraph::neighborhood(fqn)` 给 `depends_on` / `depended_by` / `children`（不过滤父子边、无 inside）；前端 `toNeighborhood(graph, focus)` 另切 `inside` / `outgoing` / `incoming`（过滤父子边、手写正则）——「同一个 1-hop 邻域」没有单点定义。前端正则 `focus.replace('.', '\\.')` 只转义首个 `.`（`use-relation-graph.ts:102`），三段 FQN 会把 `B.C` 之间变成通配符而误配。

**一条关系四处不同 struct**：`ArchiRelation`（画布 / 全量图）、`ArchiDependsOn`（`archi_detail` 出边）、`ArchiDependedBy`（`archi_detail` 入边）、`TopologyEdge`（`archi_trace`），另有 `ArchiRelationDetail`（`archi_relation` 点边，将退役）；其中 `archi_relation` 的 `mark` / `reason` 恒 `None`（死字段），边对账事实只能另走这条命令。

**信息差异（`archi_detail` vs 关系图 tab）**：工具侧只有 `{target, description}` 邻接，无子元素内部边（inside）、无边对账事实（used / 两桶 / 命中点，需另调 `archi_trace(edge)`）；画布侧有完整 `ArchiRelation` 与 inside，但点边要按需 invoke `archi_relation` 取事实；同一事实「画布过滤父子边 vs `archi_detail` 不过滤」给出两种答案。快照时序（graph / drift / module 三次独立 invoke）与 worktree 口径差异维持现状，不在本方案。

**没有「整棵子树」汇总单位**：`dto::topology_asset` 的 `out` / `in` 是直接边数、`archi_resolve.neighbors` 是直接边列表 + `MAX_NEIGHBORS=20` 截断——容器元素（`composite`）的直接出入边常为 0，聚合读数（`Backend.Core` 入向 7 组、`Desktop.Views` 出向 9 组）无从表达；`archi_module` 只给焦点本体 `ArchiModuleDetail`，画布要先取全量 `archi_graph` 再前端切邻域，`archi_relation` + `RelationInfo` 是同一事实的第二获取面。

**口径漂移的存量触点**：`exemptKinds` 只接在点边面板空态③（`RelationInfo`），`ExemptSection` 行不含 kinds；`surfaceUsage` 按关系条目计数而非汇总组；措辞「一跳邻居」散在 `resolve.rs` / `mount.rs` / 契约 schema / 文档面。

## 提案

把邻域收成一套领域原语，两个消费面取**同一份结果**、只差投影：Agent Tool 裁切（上下文预算），IPC 全量。

1. **领域原语（`core/archi` 单一实现）**
   - 子树 `T = { focus } ∪ { e | e.fqn.startsWith(focus + ".") }`（整棵子树，不是只直接子元素）；`internal` = 两端皆在 T、`outgoing` = from ∈ T ∧ to ∉ T、`incoming` = to ∈ T ∧ from ∉ T。
   - `subtree_slice(model, fqn)` → `{ members, internal, incoming, outgoing }`（成员 = T ∪ 跨界端点；边 = 触及 T 的叶子边）；IPC `slice` 与 `trace.rs::subtree` 共用同一 slice（节点 ≤ 120 / 边 ≤ 240 的上限与截断留 trace 层）。
   - `subtree_rollup(model, fqn)` → `{ outgoing: RollupGroup[], incoming: RollupGroup[] }`，`RollupGroup = { target, description, apis, types, edges }`：`apis` / `types` = 组内并集去重字典序（底层算好）；`edges` = 贡献叶子边 `{ from, to }`（`(from,to)` 唯一；组 mark / exemptKinds 并集 / surfaceUsage 反查都靠它，避免 TS 再写第二份分组）；`description` 所有组（含单边）统一为每条贡献子边一行 `[<实际from> -> <实际to>]\n <description>\n`，子边序按模型 `(from, to)` 序（确定性），`desc` 为 `None` 时**头行仍在**、只缺正文行。
2. **两个消费面（同一份 rollup，只差投影）**
   - Agent Tool `archi_detail`：`dependsOn` / `dependedBy` 形态不动——`{ target, description }` / `{ source, description }`，无 `apis` / `types` / `edges`，下钻走 `archi_trace(edge)`。
   - IPC `archi_module`：**就地换返回类型** `ArchiModulePage = { detail: ArchiModuleDetail, slice: { elements, relations }, rollup: { outgoing, incoming } }`（嵌套不平铺；**无 counts / 无 truncated**；命令数不变、零新命令）；投影复用 `dto::module_detail` 的同一次 load（拆 `module_detail_from(loaded, …)` 两入口共用）；画布 1-hop 分区是视图派生，IPC 只投影领域概念、不给桶。
3. **前端展示**
   - 画布数据 = `slice.elements` / `slice.relations`；1-hop 分区由 `detail.children`（精确 FQN 集合）派生——**删 `toNeighborhood` 与 `isChildFqn` 手写正则**；入 / 出边分区成员 = `rollup` 汇总组（每组 `target` 一枚徽章）；组的 `apis` / `types` → 线形、权重、hover；组的 `mark` = 组内最严重（严重度序单点 `unfulfilled > crossKind > exempt > none`，按词表全四值定义，`crossKind` 当前无生产者不得按现有两值剪）；组的 `reason` = 各贡献子边 `[from -> to]\n <reason>\n` 拼接。
   - `driftMarks` 喂切片（同形 `{elements, relations, diagnostics: []}`，键同叶子 `(from,to)`）；叶子级 exempt `reason` 由**覆盖写改 `\n` 拼接**。
   - `surfaceUsage` 喂汇总 `rollup`（组粒度：图上看到的组即计数单位；组内并集 `apis` / `types` 按声明者去重）。
   - `exemptKinds` **改接线**到 `ModelInfo.ExemptSection`（不删）：行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（查不到 kinds 时省去括号；`reason` 裸文本、多条含 `\n`，前缀 `[from -> to]` 只给组级；testid `archi-exempt-reason` 沿用）。
   - **点边下线**：点击边不再取数 / 开面板；`RelationInfo` 与 `use-archi-relation.ts` 整件退役；随之 IPC 命令 `archi_relation` 退役（**Agent 写工具 `archi_relation` 不动**）。
4. **口径对齐**：`dto::topology_asset` 的 `out` / `in` 改读 `rollup.outgoing.len()` / `rollup.incoming.len()`（组数）；`archi_resolve.neighbors` 走同一 `subtree_rollup`、`MAX_NEIGHBORS = 20` 切**组数**；`children` 仍直接子元素；`graph.neighborhood` 保留（`edit/mod.rs` 报错文案的「现有出边」来源）。
5. **退役与清理**：删命令层 `archi_relation` / `archi_relation_inner` 与登记行；删 `relation::relation_detail`、`dto::ArchiRelationDetail`、`lib.rs` 出口 `relation_detail`（`relation.rs` 只余 `edge_facts`）；`api/naming.rs` / `drift/mod.rs` 的两消费面措辞改「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；`Archi.schema.json` 删 `ArchiRelationDetail` 的 `$defs` → 重出 `lib.i.rs` → `bindings:export`。**保留**：`relation::edge_facts`（`archi_trace(edge)`）、`drift::api_buckets_by_kind`、agent 写工具 `archi_relation`。
6. **措辞改口**：「一跳邻居」等改 rollup 语义——`Archi.schema.json` 三处 description（`ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor`）、`resolve.rs` 模块头与 `MAX_NEIGHBORS` doc、`mount.rs` 的 `archi_resolve` 描述、`Archi.md` 面地图、规格两处措辞；`archi_detail` 描述不逐字段枚举、不动。

**明确不做**：不动检查规则、不加结构诊断（`DependsOnDescendant` 已撤——现状无 bug，11 条父→子边是真实依赖）；不改 drift 对层级边的判定（另档 `hierarchy-edge-vs-dependency.md`）；不新增命令；`archi_module` 不加 `counts` / `truncated`；不落 findings 单点（遗留 C）与 `archi_detail` 的 `cap_result` 豁免裁定（遗留 D）。

## 能力

既有能力全部为**修改**，无新增能力（六个能力在 `openspec/specs/` 均有同名既有能力，不新建能力目录）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-model` | 修改 | 新领域原语 `subtree_slice` / `subtree_rollup`（子树口径 / 组内并集 / description 拼接 / 确定性）；`ModelGraph` 邻域语义改 rollup 口径；IPC 命令面八命令 → **七命令**（`archi_module` 返回 `ArchiModulePage`、`archi_relation` 行删） |
| `desktop-archi-agent` | 修改 | `archi_detail` 邻域汇总语义（dependsOn / dependedBy = 汇总组 + `topology.out/in` 组数）；`archi_resolve` 坐标契约（neighbors 走 rollup、`MAX_NEIGHBORS=20` 切组数、措辞）；`archi_trace` 拓扑契约（`subtree` 走 `subtree_slice`、`relation_detail` 引用改 `edge_facts`）；矩阵 requirement 一处「一跳邻居」措辞 |
| `desktop-archi-canvas` | 修改 | 画布数据面（slice + detail.children + rollup；删 `toNeighborhood` / 正则；组 mark / reason / 线形）；漂移标记呈现（喂切片、exempt reason 拼接、严重度序四值）；元素信息面板（`ExemptSection` 收 `exemptKinds` + 行文案）；公共面分段（`surfaceUsage` 组粒度 + 退役 `archi_relation` 断言）；**REMOVED** 关系信息面板（RelationInfo）与边点击 |
| `desktop-archi-drift` | 修改 | 依赖 API 两桶对账与求差单点：两消费面由「漂移对账 + IPC `archi_relation`」改「漂移对账 + `archi_trace(edge)` 的 `edge_facts`」（判据语义零改动） |
| `desktop-archi-contract-panel` | 修改 | 元素信息面板契约段：`archi_module` 恰两次场景的载荷口径换 `ArchiModulePage`（`detail` / `slice` / `rollup` 同载荷）、`archi_relation` 零调用 |
| `desktop-ipc-type-bindings` | 修改 | `archi_module` 出线面（`ArchiModulePage` / `ArchiRollupGroup` 进场、`ArchiRelationDetail` 离场、嵌套 `detail` / `slice` / `rollup`）；**REMOVED**「archi 族第九条命令与 ArchiRelationDetail 的清单随动」；**ADDED** 新清单随动（命令 67 → 66、ARCHI 8 → 7、DTO 删一增二） |

不受影响（零改动，不列 delta）：`desktop-archi-api`（契约格式 / 生成器零改动；仅 `Archi.schema.json` 三处 description 措辞随实现批）、`desktop-archi-api-check`（判据词汇与求值零改动）、`desktop-archi-file-tree`、`desktop-archi-chat`、`desktop-archi-gate`（门禁读数不变）、`desktop-ipc-runtime-guard`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve`（`packages/desktop/src-tauri/crates/core/archi`、`src-tauri/src/commands/archi`、`src-tauri/src/bindings`、`crates/infra/agent/src/sdk`、`src/views/architecture`、`src/types/generated` 与单文件 `commands/mod.rs` / `bindings/mod_test.rs` / `dto.rs` / `resolve.rs` / `use-archi-module.ts`）与 `archi_search` / `archi_detail` 核对覆盖后，全部落在既有元素内、零候选新模块（`coverage.unowned = 0`）。

**拓扑零改动**：本变更不新建元素、不新增 / 改动边、不改 `kind`；写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 当前 `status = warnings`、`passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空，`artifacts` 三列全空；存量 `undeclaredDependency` 28 / `apiEntryMissing` 30 / `apiUndeclared` 1 / `docMissing` 24 / `schemaMissing` 22 与 31 条 suppressed 在案，不顺手补）。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：新增 `subtree_slice` / `subtree_rollup` 领域原语；`dto.rs` 新 `ArchiModulePage` / `ArchiRollupGroup`、拆 `module_detail_from`、`topology_asset` 读组数、删 `ArchiRelationDetail`；`resolve.rs` neighbors 走 rollup、`MAX_NEIGHBORS=20` 切组数；`trace.rs::subtree` 走 `subtree_slice`；删 `relation::relation_detail`（`edge_facts` 留）；`api/naming.rs` / `drift/mod.rs` 措辞改口 | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Archi.md` 在案，不在本相位更新；面地图措辞随实现批同改） | 受影响键：新增 `ArchiModulePage` / `ArchiRollupGroup`；删 `ArchiRelationDetail`；`ArchiModuleDetail` 字段面零变化（成为 `ArchiModulePage.detail` 段）；`ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` 三处 description 改 rollup 语义；`ArchiTopologyAsset.out/in` 改读组数（形状不变）；`relation_detail` 出出口面。接口定义由实现相位落 `.schema.json`，本相位不写 |
| `Backend.Shell` | 修改：`archi_module` 出参换 `ArchiModulePage`（命令数不变）；删 `archi_relation` / `archi_relation_inner` 与 `all_commands!` 注册行；`bindings/mod_test.rs` 清单守卫随动（命令 / DTO 两份清单） | `./packages/desktop/src-tauri/src/`（模型声明值） | 沿用 | 无 | 受影响：`archi_module` 出参类型、`archi_relation` 命令退役；该元素无在盘 schema（接口面留白 / 无可用契约，本相位不补写） |
| `Backend.Infra.AgentRuntime` | 修改：`sdk/mount.rs` 的 `archi_resolve` 描述「一跳邻居」改 rollup 语义；工具执行体的 `archi_detail` / `archi_resolve` 邻域走 `subtree_rollup` 同一投影（形态裁剪）、`archi_trace(edge)` 仍调 `edge_facts` | `./packages/desktop/src-tauri/crates/infra/agent/`（模型声明值） | 沿用 | 无（既有 `AgentRuntime.md` 在案） | 无接口面键变化（工具描述面随动，非出线 DTO；`archi_detail` 描述不逐字段枚举，零改动） |
| `Desktop.Views.Architecture` | 修改：画布数据面吃 `slice` / `rollup` / `detail.children`（删 `toNeighborhood` 与 `isChildFqn` 正则）；`driftMarks` 喂切片 + exempt reason `\n` 拼接；`surfaceUsage` 喂 rollup 组；`exemptKinds` 改接 `ModelInfo.ExemptSection`；`marks.ts` 严重度序单点（四值）；`RelationInfo` / `use-archi-relation.ts` 整件删除；`use-archi-module.ts` 返回 `ArchiModulePage` | `./packages/desktop/src/views/architecture/`（模型声明值） | 沿用 | 无（既有 `Views/Architecture.md` 在案） | 无（`api = declared` 且 schema 留白，维持留白；本相位不写 `.schema.json`——接口面留白 / 无可用契约） |
| `Desktop.GeneratedBindings` | 修改：生成物随 `bindings:export` 再生（`bindings.ts` / `bindings.zod.ts`） | `./packages/desktop/src/types/generated/`（模型声明值） | 沿用 | 无（`api = none` 元素） | 无接口面（`api = none`）；出线 DTO 面随 `ArchiModulePage` / `ArchiRollupGroup` 进场、`ArchiRelationDetail` 与 `commands.archiRelation` 离场再生 |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Infra.ArchiRuntime` | 漂移 runner、写盘单点 `write_artifacts` 与 `apiFindings` 装配语义不变；`lib.i.rs` 重生走既有 `archi_contract generate` 通路，本元素零改动 |
| `Desktop.Views.Changes` | 详情页仅以 `<ArchitecturePanel root mode="incremental" />` 挂载画布（`change-detail-view.tsx`），入参契约与挂载语义不变 |
| `Desktop.Views.Changes.Flow` | 运行控制仅以 `<ArchitecturePanel root mode="incremental" />` 挂载画布（`run-control-panel.tsx`），入参契约与挂载语义不变 |
| `Backend.Core.Foundation` | 路径派生与工作区布局零改动 |

## 验收标准

- **AC-1 邻域原语单点**：`core/archi` 提供 `subtree_slice` 与 `subtree_rollup`（T = focus ∪ 全部后代）；`RollupGroup = { target, description, apis, types, edges }` 且 `apis` / `types` 组内并集去重字典序、`edges` 列全贡献叶子边（模型 `(from,to)` 序）；`description` 所有组（含单边）统一 `[<实际from> -> <实际to>]\n <desc>\n`，`desc` 缺省头行仍在、正文行可缺；同一输入连续两次调用逐字节相等；`trace.rs::subtree` 走同一 `subtree_slice`（节点 ≤ 120 / 边 ≤ 240 截断留 trace 层，`counts` 口径不变）；全仓无第二套分组 / 拼接实现。
- **AC-2 两个消费面同源**：`archi_detail` 的 `dependsOn` / `dependedBy` 形态不动（`{target, description}` / `{source, description}`，零 `apis` / `types` / `edges`），语义为汇总组；`archi_module` 就地返回 `ArchiModulePage`（嵌套 `detail` / `slice` / `rollup`，零 `counts` / 零 `truncated`），命令数不变、零新命令，`detail` 与 agent 工具同一投影、经 `module_detail_from` 复用同一次 load；同元素 `archi_module.rollup` 与 `archi_detail.dependsOn/dependedBy` 逐组同源（同目标、同拼接 description）。
- **AC-3 口径对齐**：`assets.topology.out/in` = `rollup.outgoing.len()` / `incoming.len()`（本仓实测 `Backend.Core` 0/0 → 0/7、`Backend.Infra` 0/0 → 8/1、`Desktop.Views` 0/0 → 9/1、`Desktop.Components.Agent` 6/7 → 5/7）；`archi_resolve.neighbors` 走同一 rollup、`MAX_NEIGHBORS = 20` 切组数；`children` 仍直接子元素；`graph.neighborhood` 保留（`edit/mod.rs` 报错文案来源）；`hub_dir` 夹具重写为「Hub 指向 21 个外部对端」。
- **AC-4 前端展示面**：画布吃 `slice` / `rollup` / `detail.children`，`toNeighborhood` 与 `isChildFqn` 手写正则零命中；分区成员 = 汇总组（组内 `apis` / `types` 并集 → 线形、权重、hover）；组 mark = 组内最严重（严重度序单点 `lib/marks.ts`，四值 `unfulfilled > crossKind > exempt > none`）；组 reason = 贡献子边 `[from -> to]\n <reason>\n` 拼接；`driftMarks` 喂切片（同形、键同叶子 `(from,to)`），叶子 exempt reason 由覆盖写改 `\n` 拼接；`surfaceUsage` 喂 rollup 组（`Desktop.Components.Standard` 入向 0 → 12 组为连带读数）；`exemptKinds` 接 `ModelInfo.ExemptSection`，行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（kinds 缺省省括号、testid 沿用）；每聚焦 `archi_module` 仍恰两次、零新增 invoke。
- **AC-5 退役清理**：IPC `archi_relation` / `archi_relation_inner` / `commands/mod.rs` 注册行、`relation::relation_detail`、`dto::ArchiRelationDetail`、`lib.rs` 出口 `relation_detail` 全部零命中；`relation::edge_facts` 保留并供 `archi_trace(edge)` 与漂移对账复用，`api/naming.rs` / `drift/mod.rs` 两消费面措辞改 `edge_facts`；`relation-info.tsx` 与 `use-archi-relation.ts` 整件删除；agent 写工具 `archi_relation` 零改动；`Archi.schema.json` 删 `ArchiRelationDetail` 的 `$defs` 后 `lib.i.rs` 经 `archi_contract generate` 重生（零手改）。
- **AC-6 DTO / 绑定**：`bindings:export` 后 `bindings.ts` 含 `ArchiModulePage`（嵌套 `slice` / `rollup`）与 `ArchiRollupGroup`、`archiModule` 返回 `Promise<ArchiModulePage>`；`archiRelation` 包装与 `ArchiRelationDetail` 零命中；`bindings.zod.ts` 同随；清单守卫 `COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27（删 `ArchiRelationDetail`、按字典序增两新类型；以实测同批核对）。
- **AC-7 措辞改口**：`Archi.schema.json` 的 `ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` description、`resolve.rs` 模块头与 `MAX_NEIGHBORS` doc、`mount.rs` 的 `archi_resolve` 描述、`Archi.md` 面地图、`desktop-archi-agent` 两处「一跳邻居」措辞均改 rollup 语义；`archi_detail` 描述不动。
- **AC-8 判据零改动**：结构诊断仍 11 类（不新增 `DependsOnDescendant`）；`ArchiDriftKind` 十值、`ArchiApiFindingKind` 十一值、`EdgeMark` 四值零变化；drift 检查规则与门禁 `passed` 读数不变；`archi_check` 不新增 `errors` / `apiErrors` / 结构错；`artifacts` 三列在实现批重生后保持全空。
- **AC-9 拓扑零改动与版本纪律**：模型声明文件逐字不动（零新元素 / 零新边 / 零 `kind` 改动）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动；六份能力 delta 归档合并时不丢无关 requirement，`desktop-archi-model` 的 Purpose 同步「七命令」口径。

## 风险

- **遗留 C（findings 作用域两套过滤）未裁定**：页面 `finding.element === fqn` 严格等值 vs `archi_check(elements)` 的 scope（element ∪ target ∪ occurrences 文件 ∪ 层级前缀）。本变更 IPC 形状 `detail/slice/rollup` 不含 findings ⇒ 默认页面继续回 `report` 筛，但抽 `findingsForElement` 单点不在本轮。
- **遗留 D（`archi_detail` 的 `cap_result` 50 000 B 豁免）未裁定**：detail 无 `truncated` 字段、邻域无上界属结构性敞口；取消 `apis` / `types` / `edges` 后变薄（全 55 元素平均 full ≈ 806 B）。本轮既不加 `truncated` 也不做豁免收口，留档。
- **遗留 E（层级边与依赖的存量打结）**：另档 `.dev-team/explores/hierarchy-edge-vs-dependency.md` 的四档（L1 认层级边合法 / L2 重构兜底归属 / L3 drift 层级对不报 / L4 维持现状）待裁决；本方案按现状执行——**不新增结构诊断**（`DependsOnDescendant` 已撤），`trace_test.rs` 链夹具与 `edit/mod_test.rs` 的 `SPLIT_RELATION_SOURCE` 保持合法，词表 11→12 的爆点全部作废。
- **既有夹具断言会翻面（实现批按实测重录）**：`dto_test.rs` 的 `healthy_dir` 含 `App → App.Auth`（31 处引用）——本方案不新增诊断故不停摆，但 topology / `dependsOn` 读数按汇总组重录；`resolve_test.rs` 的 `hub_dir`（`Hub → Hub.N00..N20` 21 条父→子）全成 internal，`MAX_NEIGHBORS=20` 组数截断夹具必须重写成「Hub 指向 21 个外部对端」；前端 `architecture-panel.test.tsx` 的源码自证锚与「已豁免（未知）」断言随 `RelationInfo` 删除 / 新行文案改；`model-info.test.tsx` 的 `<ModelInfo` 字面量补 `exemptKinds` prop（约 20 处）；`api-panel.test.tsx` / `use-archi-module.test.ts` 随 `ArchiModulePage` 换形。
- **读数面连带变化（验收需知悉，不是回归）**：`topology.out/in` 与 `resolve.neighbors` 从直接边数变组数；`surfaceUsage` 汇总 `Desktop.Components.Standard` 入向 0 → 12 组（schema 留白，眼前无渲染差；`Desktop.Components.Agent` 7 → 7 不变）。
- **组内混标是真实数据**：`Desktop.Views → Ui`（none×10 + exempt×1）、`Views.Changes → Ui`、`Components ← Views.Changes.Agent`；组 mark 取最严重必须按全四值词表实现（`crossKind` 当前无生产者，不得按现有两值裁剪）；组 reason 拼接只含带 reason（exempt）的贡献子边。
- **`exemptKinds` 与 rollup 的衔接口径**：组级 kind 清单 = 在切片叶子边上跑 `driftMarks` 后按汇总组取并集（与「组 mark 取最严重」同一取数侧纯函数）；现有 `exemptKinds` 来自 `report.suppressed` 成对条目聚合——若改按组算，组内多条子边可能被不同检查项分别豁免（并集更有信息量），而 `ExemptSection` 仍按 `from → to` 叶级行渲染，需保证两种粒度不混。
- **本相位架构写面只有登记预测**：拓扑零改动（`archi_check` 当前仅存量 warnings），不落 `archi_element` / `archi_relation` 写；`Backend.Shell` / `Desktop.GeneratedBindings` 的 doc / schema 缺口属存量债，**MUST NOT 在此补写**；`Backend.Core.Archi` 的 `.schema.json` 三处 description 与 `Archi.md` 面地图措辞在实现相位同批（本相位不写契约资产，`Backend.Shell` 接口面留白 / 无可用契约）。
