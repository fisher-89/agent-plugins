# 设计: relation-types-and-line-semantics

> **变更**: `relation-types-and-line-semantics`（`relation` 增第五键 `types`、线形让给粒度、纯 `types` 边在面板里独立）
> **输入**: 本目录 `proposal.md`（定稿，declaration-only 轮）、`explore.md`（§1–§10，三轮裁决）、`specs/` 四本能力 delta（`desktop-archi-model` / `desktop-archi-canvas` / `desktop-archi-agent` / `desktop-change-orchestration`）、结构先例 `archive/2026-12-03-archi-model-path-entry/{design,tasks}.md`
> **性质**: **声明面 + 呈现面的字段轮**。`types` 从 TOML 一路走到画布与面板：解析期值面六拒（含跨清单同名）、AST / DTO 各加一个开放值集字段、写面三态与键序、agent 两处参数面与字段词典、线形与颜色拆成两条正交通道、关系面板第八段与「两清单皆空 / 仅类型依赖」两种空态、力导权重半额并接线。**零 drift 对账**（`ArchiDriftKind` 仍 8 值 / `FixScope` 仍 9 值 / `relation.rs` 零 diff / `ArchiRelationDetail` 零新增字段）、**零扫描面改动**（不做 per-name 种类）、**零接口定义改动**、**零拓扑改动**。
> **模型面实况**: 本仓 54 元素 / 142 关系与方向逐字不变；142 条既有关系保持**零 `apis` / 零 `types`**（本变更不要求给存量边补粒度）⇒ 本相位的 `entry` / `path` 登记预测与关系登记回填均为**空集**。本相位 `archi_element` / `archi_relation` **零调用**、`.schema.json` **零写入**、`archi_generate` **零调用**、`.i.rs` / `.i.ts` **零字节变化**。
> **契约资产实况**: 两份模块文档已在本工作树按本变更换面（`git status` 两个 `M`）——`Backend/Core/Archi.md`（「承载理由」增依赖两种粒度一段；「不变量」的名字级两桶段补 `types` 本期不进两桶 + 接上对账时三处必须同批）、`Desktop/Views/Architecture.md`（部件地图边行合并为 `relation-edge.tsx`、关系态面板八段 / 五空态、取数纪律补纯 `types` 零 invoke、画布两通道、力导权重半额归一化）。本相位只复核、不重复改文；两份 `.schema.json` 与生成物零改动。
> **回溯两项已闭关**（本相位复核，均在只读面，故只登记结论、零改文）：① AC-9 的 5 处 `<!-- SLOT-* -->` 占位已删除（`specs/**` 全文 `grep 'SLOT-'` 零命中）；② proposal「测试文件」表已补 core / infra 的 `lib.rs` + `lib_test.rs`、`mount_test.rs`、`compose_test.rs` 六行，`parse/toml_test.rs` 的声明由表内「落点偏离说明」校正为「零 diff、用例落新增 `core/archi/src/lib_test.rs`」——该文件确实零 diff（`git status` 零命中）。
> **起手读数**（本 worktree `archi_drift` 全量）：元素 **54** / 关系 **142**、`errors = 0`、`warnings = 27`（`undeclaredDependency` 27）、`suppressed = 1`、`apiFindings = 113`（`apiEntryMissing` 41 + `docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 4，全 `warn`）、`structuralErrors = []`、`status = warnings`、`passed = true`、`scan = { scannedFiles: 434, matched: 48, unmatched: 2, unresolved: 4 }`。落地后这些读数**逐项不变**（`types` 本期不产任何漂移条目、不改归属、不抬状态词；模型零 diff ⇒ `modelHash` 亦不变）；**在漂移判据的输入面里**，变动的只有两份模块文档的字节（模型 / 接口定义 / 生成物零 diff），`package.json` 只是版本纪律的载体、不进判据。
> **落笔顺序**: 解析面（字段 + 六拒）→ AST → 投影 → 写面（三态 + 键序 + 回读）→ agent 参数面与字段词典 → 编排文案三处载体 → **绑定重导** → 前端夹具字段补齐 → 画布两通道 → 面板八段 → 力导权重 → 版本与模块文档复核。硬约束：解析面与写面必须**同批**（`types` 落模型后写面立刻具备三态，否则 `archi_element` / `archi_relation` 无法表达它）；`dto.rs` 的字段与 `bindings:export` 必须**先于**一切读 `ArchiRelation.types` 的前端面——三处产品改动**与图夹具的字段补齐**（`architecture-panel.test.tsx` / `relation-info.test.tsx` / `model-info.test.tsx` / `drift-marks.test.ts` / `use-archi-graph.test.ts`）同受此约束：生成物落后于 DTO 时产品代码读的是不存在的字段，夹具提前补键又是对象字面量的多出属性，两侧都当场红（`tsc`）；线形的唯一生产者是声明形态，`marks.ts` 拆面与 `node-relation-graph.tsx` 的两处组合**同批**（只改一处会留下「颜色已换、虚线仍由标记给」的半态）。

---

## 架构组件 (Architecture Components)

### C1 · 解析面：`types` 字段与值面六拒（`parse/toml.rs` 改；`model.rs` doc 改）

- **职责**：把 `types` 挡在装载最前一步——形态合法才进模型，非法形态一律 `invalidValue` + 位置、模型整体停摆。判据与 `apis` **共用同一份实现**（不做第二份）；另加 `apis` 自己不需要的第六拒：跨清单同名。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`、同 crate `model.rs`。
- **依赖**：既有 `Diagnostic` / `DiagnosticKind` / `line_of` / `column_of`；`::toml::Spanned` 的逐项 span（1–4 拒与第六拒都要报到列）。零新依赖。
- **技术**：
  - `RawRelation` 增 `types: Option<Vec<::toml::Spanned<String>>>`（`#[serde(default)]`）。`Option` 让「省略」与「写了 `[]`」可分——若写成 `#[serde(default)] Vec<_>`，第五拒（显式空数组）就无法表达。`deny_unknown_fields` 逐字保留（`type = [...]` 单数拼错仍报 `unknownField`）。
  - `validate_apis(source, from, to, relation_span, field, items)` **泛化**为按清单名出文案的共用校验：五类拒收判据逐条保留，message 里的清单名取 `field`（`"apis"` / `"types"`），粒度词取 `granularity_word(field)` → `"API"` / `"类型"`（第五拒的 message 是唯一用到它的地方）。**保留原函数名**：spec 的 Module Contract 以 `validate_apis` 为行键，改名会让契约面指向不存在的符号（见 D-1）。
  - 新增私有 `cross_list_duplicates(source, from, to, apis: &[Spanned<String>], types: &[Spanned<String>]) -> Vec<Diagnostic>`：把 `apis` 的名字收进 `BTreeSet<&str>`，再逐项扫 `types`，命中即一条 `invalidValue`，位置取 **`types` 侧该项的 span**，message 点名「同名只能留在其中一张清单」，并说明「同一个名字不能同时出现在 apis 与 types」。MUST NOT 静默从任一张清单删掉同名项。
  - `to_model` 的关系循环：`apis` / `types` 各自 `if let Some(items) = …` 走同一份校验；两者都校验完后调 `cross_list_duplicates`（与逐项拒同批出，一次报全、不短路）。`Relation` 装配补 `types`（`unwrap_or_default()` + `into_inner()`，与 `apis` 同形）。
  - 判据边界（**不在本期**）：取值域既是开放值集，MUST NOT 收窄为接口定义 `<叶段>.schema.json` 的 op / `$defs` 名，也 MUST NOT 放宽为协议正文；`::` 拒收对 Rust 类型名同样有效（只写裸名）。
  - `ELEMENT_FIELD_NAMES` 八项**零改动**——那是元素字段面，`types` 是关系字段，不进该常量。

### C2 · 出线投影：`ArchiRelation.types`（`dto.rs` 改）

- **职责**：把 `types` 原样搬到线面，供画布判线形、面板呈声明清单——**零额外取数**。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`。
- **依赖**：`dto::ArchiRelation` 既有 serde / `specta::Type` 派生；`to_relation` 的逐字段拷贝。
- **技术**：
  - `ArchiRelation` 末位追加 `pub types: Vec<String>`（字段序 `from` / `to` / `description` / `mark` / `reason` / `apis` / `types`——字段声明序即线序）。**字段不省略**：空清单出线为 `[]`，前端不必区分「没有」与「默认」。
  - `to_relation` 补 `types: relation.types.clone()`；**原文序、零归一**（去重 / 排序只在判定侧，本期无判定侧读者）。
  - `ArchiRelationDetail` **零新增字段**：`declared` 仍只等于 `apis`，`types` 不进 detail——面板的声明清单从图载荷读，纯 `types` 边零 invoke。`ArchiRelationDetail` 的 doc 补一句该边界，避免下一轮把它读成遗漏。

### C3 · 写面：`RelationSpec.types` 三态、键序与回读（`edit/mod.rs` 改）

- **职责**：让两条写路径（独立 `archi_relation`、`archi_element` 的内联出边）都能表达 `types` 的三种意图，且写后自证链覆盖它。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`。
- **依赖**：`toml_edit`（既有）、`RelationSpec` / `WriteOutcome` / `EditError`；判据仍只由 parser 判——**写面不写第二份形态判据**（含跨清单同名），越界值经「写后重解析」自证变成显式错误。
- **技术**：
  - `RelationSpec` 增 `types: Option<Vec<String>>`（`None` = 不动 / `Some(空)` = 删键 / 设值 = 写值），doc 与 `apis` 同句。
  - `write_relation_fields(table, desc, apis, types)`：`Some([])` ⇒ `table.remove("types")`（**MUST NOT 渲染 `types = []`**，那是 parser 判 `invalidValue` 的形态）；有值 ⇒ `string_array`。
  - `new_relation_table(from, to, desc, apis, types)`：键序 `from` / `to` / `desc` / `apis` / `types`（缺省字段不写行；空集合不写行）。
  - `verify_relation_upsert(model, from, to, desc, apis, types)`：`types` 逐项比对，不等即 `ReadBackMismatch`（事实段用既有 `show_list`）。
  - `apply_relation_upsert(source, from, to, desc, apis, types)` 与 `plan_relation_upsert(root, from, to, desc, apis, types, expect)` 各加一个形参（位置紧随 `apis`，与键序同向）。
  - 内联出边：`apply_inline_relations` / `verify_inline_relations` 转传 `spec.types.as_deref()`；`relation_tally` 的三态比较与 `relation_changed` 的 `changed` 子集各补 `types`（`changed ⊆ {desc, apis, types}`）。
  - `check_relation_batch` 的 delete 互斥扩到三字段：`spec.action == Delete && (desc.is_some() || apis.is_some() || types.is_some())` ⇒ `RelationDeleteHasFields`，message 由「不得带 desc / apis」改「不得带 desc / apis / types」。
  - `EditErrorKind` **零新增变体**（仍 23 值）、`criterion()` 逐字不变——本轮没有新判据。
  - 写盘/规范化/表头回填/乐观锁链**逐字不动**：本组件只多一个字段的渲染与回读。

### C4 · agent 参数面与字段词典（`infra/agent` 改）

- **职责**：把 `types` 接到两处参数面（内联出边 + 独立关系工具）与 `archi_scaffold` 草稿；上限数字单点、描述面与参数面同源。
- **文件**：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`、`.../sdk/mount.rs`。
- **依赖**：`archi::edit::{RelationSpec, plan_relation_upsert}`（C3 的三态形参）、既有 `optional_text_list` / `bounded` / `WRITE_LIMITS` 装配、`WriteAction::ALL` 派生 `enum`。
- **技术**：
  - `mount.rs`：`WriteLimits` 增 `relation_types: usize`（第 13 项），`WRITE_LIMITS.relation_types = 32`；单项长度**复用** `relation_api`（128）——两处参数面的 `types` 共用这两个数字，MUST NOT 各写一份。`WRITE_LIMITS` 的常量 doc 上限清单同步（12 → 13 个数）。
  - 两处 JSON schema 各在 `apis` 之后插 `types`：`{ type: "array", maxItems: WRITE_LIMITS.relation_types, items: { type: "string", maxLength: WRITE_LIMITS.relation_api }, description: "关系的 types（只写名字，类型 / 定义符号）：省略 = 不动，[] = 清键" }`。`archi_element` 的 `relations` 描述「action = delete 项不得带 desc / apis」→「desc / apis / types」。
  - `archi_tool.rs::RelationWriteInput` 增 `types: Option<Vec<String>>`，解析走 `optional_text_list(object.get("types"), "types", WRITE_LIMITS.relation_api, WRITE_LIMITS.relation_types, …)`（与 `apis` 同一套 E1 上限），并转传 `plan_relation_upsert(…, parsed.types.as_deref(), …)`。
  - `parse_relations`（内联出边）每条补 `types`（同一 helper、同一上限）与 `RelationSpec { to, desc, apis, types, action }`；delete 项带 `types` 的互斥判据仍只在 `archi::edit` 判（工具面不复写）。
  - `SCAFFOLD_TEMPLATE`：在 `# apis` 块之后**空行分隔**再起 `# types` 块——`# types = ["TypeName"]` 行首载体 + 纪律行（覆盖六条：只写名字，禁签名 / 类型形状 / `::` / 空白；逐项非空、同名不重复；`types = []` 与省略同义、显式空数组被拒；**与 `apis` 撞名被拒**、两者允许同时非空；生成物面留空，差额看 `archi_drift`）。`mount.rs` 的 `archi_scaffold` 描述「关系四键模板」→「关系五键模板」。块序「`# apis` 在前、`# types` 在末」是刻意的：`# types` 成为新的末行块，`apis` 块由空行自然收边（既有「`apis` 块取到文末」的测试锚随测试相位改为 `types` 块，见 Q-3）。
  - 工具矩阵、档位、成员校验、上下文铸造判据、知识骨架（体量锚 2874 B / 3063 B）**全部零改动**——`types` 是既有写工具的参数扩充，不新增工具。

### C5 · 编排反馈文案的三处载体（`prompt.rs` / `runner.rs` / `compose.rs` 改）

- **职责**：把「登记类」字段清单补上 `types`——它陈述的是**登记字段全集**，本期 `types` 不进任何漂移判据。
- **文件**：`crates/core/orchestration/src/prompt.rs`（`write_scope_attribution_section`）、`crates/infra/archi/src/runner.rs`（`FIX_HINT`）、`crates/infra/agent/src/compose.rs`（`archi_matrix` 的 doc 注释）。
- **依赖**：零代码依赖——三处都是静态字符串 / doc；`FixScope` 九值与 `drift_fix_scope` 的两张 `match` 零改动（没有新 kind 就无需穷尽分支）。
- **技术**：
  - `prompt.rs`：`登记类（entry / path / apis / schema / doc）` → `登记类（entry / path / apis / types / schema / doc）`；拓扑类行、`allowed_backtrack_phases` 与恒注入语义逐字不变。
  - `runner.rs`：`FIX_HINT` 仍是**一个常量、两段以 `\n` 分隔的可选句**，只把登记段清单补 `types`；`fix_hint` 的按 `FixTarget::ALL` 定序取段、`layer_hit` 的取段判据、`TRUNCATED` 尾注逐字不变。
  - `compose.rs`：`登记字段（entry / path / apis）` → `（entry / path / apis / types）`；零行为（doc 注释）。
  - 三处同批：漏一处会让「登记类清单」在决策 prompt 与门禁反馈之间分叉（proposal R9 的同族风险）。

### C6 · 画布：线形 = 粒度，颜色 = 状态（`lib/marks.ts` / `lib/drift-marks.ts` / `graph/node-relation-graph.tsx` 改）

- **职责**：把「形状」与「颜色」拆成两条正交通道——线形只由声明形态决定（不读 `mark`），颜色只由边标记决定（不读清单）。
- **文件**：`packages/desktop/src/views/architecture/lib/marks.ts`、`.../lib/drift-marks.ts`、`.../components/graph/node-relation-graph.tsx`。
- **依赖**：生成的 `ArchiRelation`（C9 的 `types` 字段，经 `@/types/dto` 中继）、xyflow 的 `Edge.style`；零新依赖。
- **技术**：
  - `EdgeVisual` 收为 `{ stroke: string }`（不再带 `dasharray`）。`edgeVisual(mark: string): EdgeVisual` 只出颜色：`none` → `var(--chart-2)` / `unfulfilled` → `var(--fail)` / `crossKind` → `var(--warn)` / `exempt` → `var(--muted-foreground)` / 词汇外 → `none` 同款中性（不抛错）。
  - 新增纯函数 `granularityDash(relation): string | null`：`apis.length === 0 && types.length > 0` ⇒ `'6 4'`；其余三态（`apis` 非空、两者皆空）⇒ `null`。**MUST NOT 读 `mark`**——两条通道任一处互相读取，正交性即破。
  - `node-relation-graph.tsx::toEdges` 的两处（`curve` 与 `straight`）同批组合两通道：`stroke: edgeVisual(relation.mark).stroke` 与 `strokeDasharray: granularityDash(relation) ?? undefined`；选中加粗、`data: { apis }`（中点标记仍只列 `apis`）与交互面逐字保留。
  - `drift-marks.ts` 只改注释里的「灰虚线」措辞（改「状态色」）——派生逻辑零改动（仍把 `errors ∪ warnings` 的 `unfulfilledDeclaration` 与 `suppressed[]` 映射成边标记）。
  - 调色的必然后果（explore §5 甲方案）：虚线让位后 `unfulfilled` 与 `exempt` 本来就只剩同一种灰，故 `unfulfilled` 必须改红。**light 主题下 `--chart-2` 与 `--muted-foreground` 同值**（`oklch(0.556 0 0)`）⇒ `none` 与 `exempt` 的区分原本就靠面板徽标，本变更不改这一存量事实。

### C7 · 关系面板：八段与五空态（`dashboard/relation-info.tsx` 改）

- **职责**：把声明清单拆成两组（API / 类型，均零取数），并把「两清单皆空」与「仅声明类型依赖」从一句「未声明依赖 API」里分开。
- **文件**：`packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx`。
- **依赖**：`ArchiRelation`（`apis` / `types` / `mark` / `reason`）、`useArchiRelation` 的 `ArchiRelationState`、`FileViewerDrawer`（模型段「查看」）；零新依赖、零新 invoke。
- **技术**：
  - 复用 `NameSection`（已存在，label + 名清单 + testid）出两段：③ `声明 API`（`relation.apis`，testid `archi-relation-declared`，沿用）与 ④ `声明类型`（`relation.types`，testid `archi-relation-declared-types`）；两段独立、互不充抵，空清单显「—」，**MUST NOT 因另一张非空而隐藏本段**。
  - `RelationFacts` 的判序（现状「失败 > 豁免 > 未声明 API > 取数中 > 四段事实」）插入两支：`apis` 空 ∧ `types` 空 ⇒ 空态①「未声明依赖粒度（选填）」（testid 沿用 `archi-relation-undeclared`，文案改）；`apis` 空 ∧ `types` 非空 ⇒ 空态②「仅声明类型依赖（本期不取事实面）」（新增 testid `archi-relation-types-only`）。两态**都不渲染事实四段**，事实面仍只在 `apis` 非空时渲染。
  - 取数前置**不在本文件**：`architecture-dashboard.tsx` 仍按 `apis.length > 0` 决定是否传边给 `useArchiRelation`（该文件零 diff）⇒ 两个新空态天然零 invoke。
  - 段序成为八段：① 关系 + 徽标 → ② 说明 → ③ 声明 API → ④ 声明类型 → ⑤ 实际使用 → ⑥ 两桶 → ⑦ 命中点 → ⑧ 模型。组件 props 与 `RelationInfoProps` 逐字不变（`relation` 已承载 `types`）。

### C8 · 力导权重接线（`graph/use-relation-graph.ts` 改）

- **职责**：让「依赖越重、拉力越强」真的成立——现状 `weight` 是**死字段**（全仓零读取，d3-force v3.0.1 的 `forceLink` 只读 `strength` / `distance` 两个 accessor），所以「给 `types` 半权」必须同时接线，否则它只是又一次无读者的算术。
- **文件**：`packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts`。
- **依赖**：`d3-force`（既有）、`ArchiRelation`。
- **技术**：
  - 新增模块私有 `const TYPES_WEIGHT = 0.5;`（比例单点）与 `interface ChildLink extends SimulationLinkDatum<PositionNode> { weight: number }`（`forceLink` 的 accessor 形参是链接对象，`SimulationLinkDatum` 无 `weight`，故用局部子类型承载）。
  - `links = relations.map(({ from, to, apis, types }) => ({ source: from, target: to, weight: apis.length + types.length * TYPES_WEIGHT + 1 }))`。
  - 归一化后接 `strength`：`const maxWeight = Math.max(1, ...links.map((link) => link.weight));` → `forceLink<PositionNode, ChildLink>(links).id(…).distance(CHILD_NODE_GAP * 2).strength((link) => 0.9 * (link.weight / maxWeight)).iterations(5)`。**必须归一化**：不归一化时 `apis=1` 与 `apis=5` 的强度差 3 倍以上，长边会把子元素布局拽散；`distance` 不动（改它会二次影响 `collide` 的相对关系）。
  - 作用域仍只有聚焦卡片内部那张力导图（入 / 出边列走竖直排布，权重零射程）；零权重 / 单边不抛错由 `Math.max(1, …)` 兜底。

### C9 · 生成物刷新与版本（`bindings.ts` / `bindings.zod.ts` 重导；`package.json` +1 patch）

- **职责**：让前端看到的 `ArchiRelation` 与 Rust 侧 DTO 逐字段一致；版本按仓库纪律递增。
- **文件**：`packages/desktop/src/types/generated/bindings.ts`、`.../bindings.zod.ts`（**生成物，非手改**）、`packages/desktop/package.json`。
- **依赖**：`pnpm run bindings:export`（`cargo run -p export-bindings` + `tsc -p tsconfig.zod.json`）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随。
- **技术**：
  - 重导后 `ArchiRelation` 增 `types: string[]`（末尾、带 doc 注释）；**零新增命令、零新增 DTO 类型** ⇒ `src-tauri/src/bindings/mod_test.rs` 的**四份清单计数与首尾锚不变**；同文件 `生成物_关系与详情字段面` 的 `ArchiRelation` **字段序**断言随 AC-2 由六字段改七字段，并新增 zod 侧同向用例（`ArchiRelationSchema` 含 `types`、详情 schema 零 `types`）——该文件因此**不是**零 diff 文件（proposal「测试文件」表与 AC-10 已登记，见 D-14）。
  - `packages/desktop/src/types/dto.ts` 是纯 re-export shim ⇒ **零改动**。
  - `version` `0.7.42` → `0.7.43`；`src-tauri/Cargo.toml` 的 crate 版本行 **MUST NOT** 随动。

### C10 · 模块文档（两份 `.md`，已在工作树换面，本相位只复核）

- **职责**：产品面理由——为什么关系上有两张清单、为什么线形让给粒度、纯 `types` 边为什么零事实面。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.md`、`.dev-team/architecture/models/Desktop/Views/Architecture.md`。
- **依赖**：零（纯散文；`read` 整读，零判据读者）。
- **技术**：
  - `Archi.md`：① 「承载理由」增「依赖有两种粒度，所以关系上有两张清单」（值 / 类型两清单、允许同时非空、跨清单同名拒收、`types` 本期只登记与呈现的知情取舍）；② 「不变量」的名字级两桶段补「`types` 不进两桶、不进任何漂移判据；接上对账时闸门与求差入参、`relation.rs` 的两桶必须**同批**换 union」。
  - `Architecture.md`：① 部件地图的 `straight-edge.tsx` / `curve-edge.tsx` 行合并为 `relation-edge.tsx`（存量 doc 漂移校正）；② 「画布与边标记」的四值封闭换面为两通道（线形只讲粒度、颜色只讲状态、`unfulfilled` 改 `--fail`）；③ 「信息面板两态」七段 → 八段、四空态 → 五空态（判序分支五 → 六；两清单皆空 / 仅 `types`）；④ 「取数纪律」补纯 `types` 边零 invoke；⑤ 「聚焦卡片与子元素力布局」补权重半额与归一化接线。
  - 两份文档 **MUST NOT 列导出名 / 接口名**（导出名的唯一持有者是 `.schema.json`）；本相位对文档只做复核与必要的一致性修补。

---

## 变更清单 (Change Inventory)

> **覆盖口径**：本表逐行覆盖 proposal「变更范围 - 实现文件」与「架构契约资产」两张表的每一行；零改动项收在「零改动面」并各给依据。**测试文件不在本表**——用例改写与夹具随动归测试相位（本表只登记实现面；`ArchiRelation` / `Relation` / `RelationSpec` 字面量的编译随动见 `tasks.md` 的机械步骤：Rust 侧紧随写面，前端侧排在 `bindings:export` 之后——生成物未带 `ArchiRelation.types` 时夹具补键是多出属性，重导后不补是缺必填字段，两侧都不是可提前的步骤）。**测试文件也不进「零改动面」**：`src-tauri/src/bindings/mod_test.rs` 确实会变（字段序断言随 AC-2 改七字段），它已由 proposal「测试文件」表与 AC-10 明确登记，**不是**零 diff 文件——零改动面只收「实现面零 diff」的对象（见 D-14）。
> **模块分组是登记层事实**：`入口` / `覆盖` 取自 `archi_module` 的 `resolvedEntry` 与 `path` 读数；`修改意图` 四值封闭，同一模块取公开面变化更强的值。归属判定以覆盖读数为准。

<!-- 新增文件：本变更零新增源文件 / 零新增模块。`types` 落在既有 `RawRelation` / `Relation` / `ArchiRelation` / `RelationSpec`，`granularityDash` 落在既有 `marks.ts`，`TYPES_WEIGHT` / `ChildLink` 落在既有 `use-relation-graph.ts`——新建文件只会把同一份字段变成两个持有者。新增路径全部落在测试文件（含 `.../graph/use-relation-graph.test.ts`），归测试相位；它们落在既有模块的覆盖范围内，不产生新元素、新入口或新覆盖范围。 -->

### 模块 Backend.Core.Archi

- **入口**：`./packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry` 有值、`problem = null`）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`
- **修改意图**：`新增行为`（新增一个可声明的依赖粒度 + 一个线面字段 + 一条解析期判据）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `crates/core/archi/src/parse/toml.rs` | `RawRelation` 增 `types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）；`validate_apis` 增 `field` 形参并泛化为按清单名出文案（五类拒收逐条保留）；新增私有 `cross_list_duplicates`（第六拒，位置取 `types` 侧重复项 span）；`to_model` 的关系循环校验两清单并装配 `types`；`ELEMENT_FIELD_NAMES` 八项与 `deny_unknown_fields` 逐字保留 | `types` 的形态判据唯一落点；写面靠重解析自证，不写第二份 |
| `crates/core/archi/src/model.rs` | `Relation` 增 `pub types: Vec<String>`（doc 写明「与 `apis` 同纪律的开放值集、原文序、不进任何 `ALL`」）；其余字段与派生零变化 | 进程内 AST，零 serde |
| `crates/core/archi/src/dto.rs` | `ArchiRelation` 末位增 `pub types: Vec<String>`（字段不省略、原文序）；`to_relation` 逐条拷贝零归一；`ArchiRelationDetail` 的 doc 补「`types` 不进 detail——面板从图载荷读声明」 | `ArchiRelationDetail` 字段集与字段数**零变化**（`declared` 仍只 `apis`） |
| `crates/core/archi/src/edit/mod.rs` | `RelationSpec.types: Option<Vec<String>>`；`write_relation_fields` / `new_relation_table` 写 `types`（键序 `from`/`to`/`desc`/`apis`/`types`，空集合删键）；`verify_relation_upsert` 回读比对补 `types`；`apply_relation_upsert` / `plan_relation_upsert` 各加形参；`apply_inline_relations` / `verify_inline_relations` 转传；`relation_tally` / `relation_changed` 扩 `types`；`check_relation_batch` 的 delete 互斥扩三字段（文案「desc / apis / types」） | `EditErrorKind` 仍 23 值、`criterion()` 逐字不变；规范化 / 表头回填 / 乐观锁链零改动 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `apply_relation_upsert` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn apply_relation_upsert(source: &str, from: &str, to: &str, desc: Option<Option<&str>>, apis: Option<&[String]>, types: Option<&[String]>) -> Result<(String, Reorder), EditError>` | `types` 形参与 `apis` 同形三态；纯函数（零文件系统触碰），产出交付文本 + `Reorder` |
| `plan_relation_upsert` | 同上 | 修改 | `pub fn plan_relation_upsert(root: &Path, from: &str, to: &str, desc: Option<Option<&str>>, apis: Option<&[String]>, types: Option<&[String]>, expect: Option<&str>) -> Result<WriteOutcome, EditError>` | 计划层；`changed` 子集扩 `types`，其余反馈面字段（`counts` / `model` / `reordered` / `hash`）逐字不变 |
| 其余公开面 | 同上 / `dto.rs` / `parse/toml.rs` | 零变化 | — | `apply_element_spec` / `plan_element_upsert` / `apply_element_delete` / `plan_element_delete` / `apply_relation_delete` / `plan_relation_delete` / `TomlParser::parse` / `graph_view` / `relation_detail` 等签名逐字不变——内联出边经 `RelationSpec` 承载 `types`，命令面与投影入口零形参变化 |

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `RawRelation` | `parse/toml.rs` | 修改（私有） | `+ types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）；`from` / `to` / `desc` / `apis` 逐字保留；`deny_unknown_fields` 不变 |
| `Relation` | `model.rs` | 修改 | `+ pub types: Vec<String>`（缺省空、原文序、开放值集） |
| `ArchiRelation` | `dto.rs` | 修改 | `+ pub types: Vec<String>`（末位 = 第七字段；字段不省略、原文序）；其余六字段零位移 |
| `ArchiRelationDetail` | `dto.rs` | 零改动 | 字段集 / 字段数不变；`declared` 仍只 `apis` |
| `RelationSpec` | `edit/mod.rs` | 修改 | `+ pub types: Option<Vec<String>>`（`None` 不动 / `Some(空)` 删键 / 设值） |
| `ELEMENT_FIELD_NAMES` | `parse/toml.rs` | 零改动 | 元素字段面仍八项（`types` 是关系字段，不进该常量） |
| `DiagnosticKind` / `EdgeMark` / `EditErrorKind` / `ArchiDriftKind` / `FixScope` | `dto.rs` / `edit/messages.rs` / `drift/report.rs` | 零改动 | 十一 / 四 / 23 / 八 / 九值面逐字不变——本轮无新诊断、无新标记、无新 kind、无新 fix scope |

### 模块 Backend.Infra.AgentRuntime

- **入口**：未声明（`resolvedEntry.absence = undeclared`，`apiEntryMissing` 一条 warn）——MUST NOT 编造推定入口
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：`新增行为`（两处工具参数面各增一个三态字段 + 词典增一块纪律）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `crates/infra/agent/src/sdk/archi_tool.rs` | `RelationWriteInput` 增 `types`（`optional_text_list` + `WRITE_LIMITS.relation_api` / `relation_types`）；转传 `plan_relation_upsert`；`parse_relations` 每条内联边补 `types` 与 `RelationSpec { …, types, action }`；`SCAFFOLD_TEMPLATE` 在 `# apis` 块后空行起 `# types = ["TypeName"]` + 纪律块 | 工具面只做「入参 → 三态 → `plan_*` → 落盘 → 响应装配」；形态判据全在 parser（不重实现，含跨清单同名） |
| `crates/infra/agent/src/sdk/mount.rs` | `WriteLimits` + `relation_types`（`WRITE_LIMITS.relation_types = 32`，常量 doc 的 12 项数字清单同步）；两处 JSON schema 的 `apis` 后插 `types`（`maxItems` 取 `relation_types`、`maxLength` 取 `relation_api`）；`archi_element` 的 `relations` 描述「desc / apis」→「desc / apis / types」；`archi_scaffold` 描述「关系四键」→「关系五键」 | 上限数字单点（schema 与 E1 硬闸同源）；`WRITE_LIMITS` 字段数 12 → 13（测试面的「上限 12 项」注释与 `限额数字单点` 表随测试相位） |
| `crates/infra/agent/src/compose.rs` | `archi_matrix` 的 doc 注释「登记字段（`entry` / `path` / `apis`）」补 `types` | 零行为；矩阵、档位、`model_write_lock` 对拍集逐字不变 |

<!-- 公共函数 / API：本模块无公开函数变更——`compose_turn` 签名逐字不变，`sdk/mount.rs` 与 `sdk/archi_tool.rs` 全是 `pub(crate)` 面（`registry` / `lookup` / `definitions` / `injected` 签名不动），改动落在私有参数结构与常量上，故整段省略。 -->

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `RelationWriteInput` | `sdk/archi_tool.rs` | 修改（私有） | `+ types: Option<Vec<String>>`（`None` = 不动、`Some([])` = 清键） |
| `WriteLimits` / `WRITE_LIMITS` | `sdk/mount.rs` | 修改（`pub(crate)`） | `+ relation_types: usize`（13 项）；`WRITE_LIMITS.relation_types = 32`；其余 12 项数字逐字不变 |

### 模块 Backend.Core.Orchestration

- **入口**：未声明（`resolvedEntry.absence = undeclared`）——MUST NOT 编造推定入口
- **覆盖**：`./packages/desktop/src-tauri/crates/core/orchestration/`
- **修改意图**：`修改行为`（对外产出的决策 prompt 文本变化；函数签名与白名单语义不变）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `crates/core/orchestration/src/prompt.rs` | `write_scope_attribution_section` 的登记类清单 `entry / path / apis / schema / doc` → `entry / path / apis / types / schema / doc` | 拓扑类行、`allowed_backtrack_phases`、恒注入语义与「两行静态措辞」结构逐字不变；本期无 `types` 判据，该清单只是登记字段全集 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `decision_prompt` | `crates/core/orchestration/src/prompt.rs` | 修改（签名不变） | `pub fn decision_prompt(input: &DecisionInput) -> String` | 输出文本的登记类清单补 `types`；组装顺序、有界输入与两动作封闭集说明逐字不变 |

### 模块 Backend.Infra.ArchiRuntime

- **入口**：`./packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（`resolvedEntry` 有值）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/archi/`
- **修改意图**：`修改行为`（门禁反馈文本的登记类清单变化；`FixScope` 与取段逻辑不变）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `crates/infra/archi/src/runner.rs` | `FIX_HINT` 的登记段清单补 `types`（`entry / path / apis / types / schema / doc`） | 仍是**一个常量两段可选句**（`\n` 分隔）、按 `fix_scope(kind).layer()` 取段；拓扑段逐字不变；`TRUNCATED` 尾注、报告落盘、`compose_text` 的类别取舍零改动 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `LocalArchiCheck::run` | `crates/infra/archi/src/runner.rs` | 修改（签名不变） | `fn run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture` | 唯一变化是反馈文本里的登记类清单（`fix_hint` 取段结果），结论语义 `passed` / `status` 与报告结构零改动 |

### 模块 Desktop.Views.Architecture

- **入口**：未声明（`resolvedEntry.absence = undeclared`）——MUST NOT 编造推定入口
- **覆盖**：`./packages/desktop/src/views/architecture/`
- **修改意图**：`新增行为`（画布新增一条粒度通道 + 面板新增一段声明清单与两种空态 + 权重接线改变布局坐标）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `src/views/architecture/lib/marks.ts` | `EdgeVisual` 收为 `{ stroke }`；`edgeVisual(mark)` 只出颜色（`none` 主色 / `unfulfilled` `--fail` / `crossKind` `--warn` / `exempt` 灰 / 词汇外中性）；新增 `granularityDash(relation)`（`apis` 空 ∧ `types` 非空 ⇒ `'6 4'`，否则 `null`，不读 `mark`） | 两条通道的唯一生产者各自单点；模块 doc 的四值描述改两通道 |
| `src/views/architecture/lib/drift-marks.ts` | 注释随动（`unfulfilled` 不再描述为「灰虚线」，改「状态色」） | 派生逻辑、报告三段取数与「只产边标记」逐字不变 ⇒ **零行为** |
| `src/views/architecture/components/graph/node-relation-graph.tsx` | `toEdges` 两处（`curve` / `straight`）改 `stroke: edgeVisual(relation.mark).stroke` + `strokeDasharray: granularityDash(relation) ?? undefined` | 选中加粗（`strokeWidth: 2`）、`data: { apis }`、`onEdgeClick` / `onNodeClick` / `toNodes` / 分区渲染逐字保留 |
| `src/views/architecture/components/graph/use-relation-graph.ts` | 新增 `TYPES_WEIGHT = 0.5` 与私有 `ChildLink`；`weight = apis.length + types.length * TYPES_WEIGHT + 1`；`maxWeight` 归一后接 `forceLink.strength`（最高权重 0.9）；`distance` 不动 | 作用域仅聚焦卡片内部的子元素力导图；入 / 出边列竖直排布零射程 |
| `src/views/architecture/components/dashboard/relation-info.tsx` | 声明清单拆两组（③ 声明 API / ④ 声明类型，均零取数、空显「—」）；`RelationFacts` 判序插入空态①「未声明依赖粒度（选填）」（testid 沿用 `archi-relation-undeclared`）与空态②「仅声明类型依赖（本期不取事实面）」（新 testid `archi-relation-types-only`）；事实四段仍只在 `apis` 非空时渲染 | 八段固定序；`RelationInfoProps` 逐字不变；不自行求差、不读漂移报告 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `edgeVisual` | `src/views/architecture/lib/marks.ts` | 修改 | `export function edgeVisual(mark: string): EdgeVisual` | 只出颜色；词汇外退化为中性且不抛错 |
| `granularityDash` | 同上 | 新增 | `export function granularityDash(relation: Pick<ArchiRelation, 'apis' \| 'types'>): string \| null` | 纯函数：线形的唯一生产者；入参只取两张清单（结构子集，测试可给小夹具） |
| `driftMarks` | `src/views/architecture/lib/drift-marks.ts` | 零签名变化 | `export function driftMarks(report: ArchiDriftReport \| null, graph: ArchiGraph): ArchiGraph` | 只改注释；派生行为逐字不变 |
| `RelationInfo` | `src/views/architecture/components/dashboard/relation-info.tsx` | 修改（DOM 契约） | `export function RelationInfo(props: RelationInfoProps): React.JSX.Element` | props 逐字不变；新增「声明类型」段与两种空态（各自 testid 与文案） |
| `useRelationGraph` | `src/views/architecture/components/graph/use-relation-graph.ts` | 零签名变化 | `export function useRelationGraph(graph: ArchiGraph, focus: string): RelationGraphContext` | 内部权重接线改变子元素坐标（有界变化，见 proposal R10 / Q-4） |

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `EdgeVisual` | `src/views/architecture/lib/marks.ts` | 修改 | `{ stroke: string }`（删 `dasharray`——形状不再由标记给） |
| `ChildLink` | `src/views/architecture/components/graph/use-relation-graph.ts` | 新增（模块私有） | `interface ChildLink extends SimulationLinkDatum<PositionNode> { weight: number }`；`forceLink` 的 `strength` accessor 由此读到 `weight` |
| `ArchiEdgeData` | `src/views/architecture/components/graph/relation-edge.tsx` | 零改动 | 仍只带 `apis`（中点标记只列 `apis`） |
| `RelationGraphContext` / `GraphZone` / `NeighborhoodRelations` | `.../graph/use-relation-graph.ts` | 零改动 | 形状逐字不变 |

### 模块 Desktop.GeneratedBindings

- **入口**：`entry = "none"`（`resolvedEntry.absence = disabled`，明说无入口——生成物目录由 tauri-specta 产出，无实现入口）
- **覆盖**：`./packages/desktop/src/types/generated/`
- **修改意图**：`修改行为`（既有出线类型的字段面扩充；零新增命令、零新增 DTO 类型）

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `src/types/generated/bindings.ts` | `bindings:export` 重导：`ArchiRelation` 增 `types: string[]`（末位，带 doc 注释） | **生成物，MUST NOT 手改**；提交前人工核对 `git diff` 只含该字段 |
| `src/types/generated/bindings.zod.ts` | 同批重导（zod 侧 `ArchiRelation` 增 `types`） | 同上 |

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `ArchiRelation`（出线投影） | `src/types/generated/bindings.ts` / `.zod.ts` | 修改（生成） | `+ types: string[]`；字段序与 Rust DTO 同向（末位）；零新增导出类型 |

<!-- 公共函数 / API：本模块零函数变更——它是纯类型投影（`entry = "none"`），只有 `export type` 与 `commands` 包装；`ArchiRelation.types` 是既有类型的字段扩充，命令包装签名（`archiGraph` / `archiRelation` 等）逐字不变，故整段省略。 -->

### 无归属

| 文件 | 原因 |
|---|---|
| `packages/desktop/package.json` | 不在任何模块的覆盖范围内——`Backend` 覆盖 `./packages/desktop/src-tauri/`、`Desktop` 覆盖 `./packages/desktop/src/`，包根清单文件落在两者之外；它只承载版本纪律（`0.7.42` → `0.7.43`），无模块归属。`tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 版本行不随动 |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 不在任何模块的覆盖范围内——架构契约资产按资产路径派生（`<archi_models_dir>/<分层目录…>/<叶段>.md`），与元素代码 `path` 是两套落点；由本相位按架构写权直接改写，不属任何模块的实现文件 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 同上（`Desktop/Views/Architecture.md`） |

### 零改动面（逐条销账）

| 对象 | 依据 |
|---|---|
| `crates/core/archi/src/scan/**` | 不做 per-name 种类、不产 `type_names`；`type_only` 语句级语义逐字保留 |
| `crates/core/archi/src/drift/**` | ⑦ᵃ 闸门仍 `apis.is_empty()`、`api_buckets` 入参仍只 `apis`；`ArchiDriftKind::ALL` 仍 8、`FixScope::ALL` 仍 9；`drift_severity` / `drift_fix_scope` 两张 `match` 零改动（无新 kind ⇒ 无需穷尽分支） |
| `crates/core/archi/src/relation.rs` | `declared` 仍只 `apis`；`ArchiRelationDetail` 零新增字段 ⇒ 本文件零 diff |
| `crates/core/archi/src/api/**` | 接口装载 / 判据 / 生成物渲染零改动 |
| `crates/core/archi/tests/corpus/drift/**` | 金样零新增 / 零改动（现无 fixture 写 `types`，冷启动零噪声仍成立） |
| `crates/core/archi/tests/vocabulary_test.rs` | 六组封闭词汇逐字不变；`types` 与 `apis` / `doc` / `entry` 同列开放值集，不进任何 `ALL` |
| `src-tauri/src/commands/archi/**` | 命令层是薄包装（`archi_graph` / `archi_relation` 只转调 `archi` 投影），零字段映射 ⇒ 零 diff |
| `src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 取数前置仍 `apis.length > 0`（纯 `types` 边零事实面）；两态切换与 `selectedEdge` 逻辑零改动 |
| `src/views/architecture/components/dashboard/use-archi-relation.ts` | 触发面与缓存零改动（纯 `types` 边由调用方传 `null`） |
| `src/views/architecture/components/graph/relation-edge.tsx` | 中点标记仍只列 `apis`；边组件只消费 `style` / `data.apis`，不感知粒度与状态语义 |
| `src/types/dto.ts` | 纯 re-export shim（`export type * from './generated/bindings'`），零手写类型 |
| `crates/core/workflow/src/prompts/**` | 14 份角色 prompt 零字节变化；`phase_table.rs` 装配面零改动 |
| `src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` | 版本纪律：crate 版本行 MUST NOT 跟随 `package.json`；`tauri.conf.json` 经引用跟随、字节不变 |
| `.dev-team/architecture/models/**/*.schema.json` | 接口面留白与 `is_identifier` / `is_fqn` 两个 op 均不涉 `types`；本相位 MUST NOT 写接口定义 |
| `.dev-team/architecture/graph/model/*.toml` | 零拓扑改动、零登记回填：142 条关系保持零 `apis` / 零 `types`；`structuralErrors` 仍空、54 / 142 不变 |
| archi 生成物 `.i.rs` / `.i.ts` | 接口定义零变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate` |
| `.dev-team/architecture/decisions/**` | 不动元素粒度 / 分层决策；不新增 ADR |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

> **不在本表的一处测试面随动**：`src-tauri/src/bindings/mod_test.rs` 随 AC-2 改 `ArchiRelation` 字段序断言（六 → 七字段）并新增 zod 侧同向用例——proposal「测试文件」表与 AC-10 已把它显式登记为**非零 diff** 文件，故不属于「零改动面」；其四份清单计数与首尾锚仍逐字不变（见 D-14）。

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | `0.7.42` → `0.7.43` | 每个 desktop 源改动 +1 patch；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行 MUST NOT 随动 |

<!-- 本变更零新增配置键：`types` 不是工作区配置（`config.json` 三键 `ignore` / `exclude` / `pathRules` 零改动），上限数字走 `WRITE_LIMITS` 常量而非配置。 -->

---

## 数据模型 (Data Model)

### 关系五键（TOML 面）

| 键 | 类型 | 必填 | 缺省 | 说明 |
|---|---|---|---|---|
| `from` | `string`（FQN） | 是 | — | 起点元素（须在案） |
| `to` | `string`（FQN） | 是 | — | 终点元素（须在案）；取值域 = 该元素的代码导出 / 定义名空间 |
| `desc` | `string` | 否 | 无该键 | 关系说明 |
| `apis` | `string[]` | 否 | `[]` | 运行时可调用的符号名（值依赖） |
| `types` | `string[]` | 否 | `[]` | 类型 / 定义符号名（类型依赖）——**本变更新增** |

`apis` 与 `types` 允许**同时非空**（一条边可以既借值又借类型）；同一个名字 MUST NOT 同时出现在两张清单（解析期拒收）。

### 三层形态与三态

| 层 | 落点 | 形态 | 缺省 / 可辨性 |
|---|---|---|---|
| TOML | `parse::RawRelation.types` | `Option<Vec<Spanned<String>>>` | 省略（不声明该种粒度）与 `[]`（值面违例）**可辨**；逐项 span 供 1–4 拒与第六拒报到列 |
| AST | `model::Relation.types` | `Vec<String>` | 缺省空、原文序；开放值集，不进任何 `ALL` |
| 线面 | `dto::ArchiRelation.types` | `Vec<String>` | 字段不省略、原文序、零归一 |
| 写面 | `edit::RelationSpec.types` | `Option<Vec<String>>` | `None` = 不动 / `Some(空)` = 删键 / 设值 = 写值（MUST NOT 渲染 `= []`） |
| agent 入参 | `archi_element.relations[].types` / `archi_relation.types` | `string[] \| null`（省略 = 不动） | `[]` / `null` = 清键；delete 项不得携带 |
| 详情面 | `dto::ArchiRelationDetail` | —— | **零新增字段**：`declared` 仍只 `apis`，`types` 不进 detail |

### `types` 的值面六拒（与 `apis` 共用同一份判据）

| # | 拒收形态 | 机械判据 | 位置 | 为什么拒 |
|---|---|---|---|---|
| 1 | 空串 | `name.is_empty()` | 该项 span | 空项没有名字 |
| 2 | 含空白 | `chars().any(char::is_whitespace)` | 该项 span | 空白 = 签名 / 参数 / 类型形状混入 |
| 3 | 含 `::` | `name.contains("::")` | 该项 span | 限定路径不是名字（取值域是导出名空间，不是路径空间） |
| 4 | 同名重复 | `BTreeSet::insert` 失败 | 重复项 span | 不做静默去重——「写重了」与「写对了」必须可辨 |
| 5 | 显式空数组 | `types.is_empty()` | relation `from` 键 span | `types = []` 与省略同义；声明了零项与没声明必须可辨 |
| 6 | 跨清单同名 | `types ∩ apis ≠ ∅` | `types` 侧该项 span | 同一个名字不能既是这条边借的值又是借的类型——两张清单同时命中会让「借了什么粒度」不可判 |

六拒一律 `DiagnosticKind::InvalidValue`（模型整体停摆）；一次报全、不短路；写面不复制判据（越界值经写后重解析自证）。

### 声明形态 → 线形 / 权重 / 面板

| 声明形态 | 线形（唯生产者 = 声明） | 颜色（唯生产者 = 边标记） | 力导权重 | 关系面板 |
|---|---|---|---|---|
| `apis` 非空（`types` 任意） | 实线 | `none` 主色 / `unfulfilled` `var(--fail)` / `crossKind` `var(--warn)` / `exempt` 灰 | `apis.length + types.length × 0.5 + 1` | ③④ 两段声明 + ⑤–⑧ 四段事实（`archi_relation` 取数） |
| `apis` 空、`types` 非空 | 虚线 `6 4` | 同上 | 同上 | ③④ 两段声明 + 空态②「仅声明类型依赖（本期不取事实面）」，零 invoke |
| 两者皆空 | 实线 | 同上 | `1` | ③④ 两段声明（皆「—」）+ 空态①「未声明依赖粒度（选填）」，零 invoke |

权重归一化：`strength = 0.9 × weight / maxWeight`（`maxWeight = max(1, …)`），`distance` 不动——最高权重才拿到 0.9，值域压在 `(0, 0.9]`。

### 持久化

- `types` 随 `(from, to)` 条目持久化在 `<archi_dir>/graph/model/*.toml`（经 `foundation::layout` 派生，零行内字面量）；零数据库表、零新增文件、零迁移。
- 写面经 `toml_edit`：新键追加到条目尾部、既有键序不重排、空集合 = 删键；写后顺序由规范化的「关系组连续 + 新边落组尾」决定（本变更不触碰该机制）。
- 本仓模型零回填：142 条关系保持零 `apis` / 零 `types`——「未声明粒度」是合法终态，不是待补债。
- 生成物分离：`.i.rs` / `.i.ts` 由接口定义驱动 ⇒ 零改动；`bindings.ts` / `bindings.zod.ts` 由 DTO 驱动 ⇒ 经 `bindings:export` 刷新（两类生成物，两条刷新路径，互不替代）。

---

## 路由 / API 设计 (Route / API Design)

### IPC 命令面（九命令不变，零新增）

| 命令 | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|
| `archi_graph` | 图投影（画布线形与面板声明清单的唯一取数面） | `root: string` | `ArchiGraph`：`relations[]` 的 `ArchiRelation` 增 `types: string[]`（字段不省略、原文序） | 本地 IPC，零鉴权；只读零写盘 |
| `archi_relation` | 单条关系的按需详情（事实面 / 两桶 / 命中点 / 模型行号） | `root: string, from: string, to: string` | `ArchiRelationDetail`：**零新增字段**，`declared` 仍只 `apis` | 同上；只读零写盘、零缓存 |
| 其余七条 | `archi_module` / `archi_change_summary` / `archi_set_gate` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate` | — | — | 出参形状与行为逐字不变 |

> 纯 `types` 边**不发起** `archi_relation`：面板的声明清单来自 `archi_graph` 的图载荷，事实面仍只对 `apis`。命令总数仍九、源码中写盘命令仍恰两条（`archi_set_gate` / `archi_api_generate`）。

### agent 工具参数面（两处写面增参，零新增工具）

| 工具 | 参数 | 新增/修改 | 形态 | 说明 |
|---|---|---|---|---|
| `archi_element` | `relations[].types` | 新增 | `string[]`（`maxItems = WRITE_LIMITS.relation_types` = 32，单项 `maxLength = WRITE_LIMITS.relation_api` = 128）；省略 = 不动、`[]` / `null` = 清键 | `action = delete` 项带任一字段即 `Err`（文案「desc / apis / types」） |
| `archi_relation` | `types` | 新增 | 同上（三态）；响应 `changed ⊆ {desc, apis, types}`，键面仍九项 | 上限与 `archi_element` 的同名字段共用同一组常量 |
| `archi_scaffold` | 无参数变化 | 修改（草稿内容 + 描述） | 草稿增 `# types` 行首载体与纪律块；描述「关系四键」→「关系五键」 | 只读零写盘、档位与下发面零改动 |

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增 crate 依赖**，既有依赖的用途不变：`toml` + `toml::Spanned`（解析期逐项定位六拒）、`toml_edit`（写面渲染与三态删键）、`specta`（`ArchiRelation` 的绑定派生）、`d3-force`（子元素力导布局的 `forceLink.strength` accessor）。
- **零新增 npm 依赖**：`granularityDash` 是纯函数、`ChildLink` 是本地接口；`d3-force` 的 `forceLink.strength(accessor)`（v3.0.1）与 `@xyflow/react` 的 `Edge.style.strokeDasharray` 都是既有 API。
- **oxc / 两套语法解析器零射程**：本期不做 per-name 种类，`scan/**` 零改动（`scan/ts.rs` 的 `type_only` 语义不动）。

### 构建 / 测试依赖

- **零新增 dev-dependency**，既有设施够用：Rust 侧沿用 `TempDir` RAII 夹具（模型写面的落盘与磁盘零残留断言）、`source_of` 源码自证助手（`FIX_HINT` / `WRITE_LIMITS` / scaffold 模板的字面量锚）；前端沿用既有 vitest + testing-library（组件 DOM 契约与纯函数断言）。
- **生成物刷新是构建步骤，不是手改**：`pnpm run bindings:export`（`cargo run -p export-bindings` 产 `bindings.ts` + `tsc -p tsconfig.zod.json` 产 `bindings.zod.ts`）把 `ArchiRelation.types` 投到前端；它是本变更唯一的前端生成步骤，提交前核对 `git diff` 只含该字段。
- **`archi_generate` 不在本轮**：接口定义零变化 ⇒ 生成物应然零字节变化；MUST NOT 为「确保新鲜」而调用它（调用会覆盖同名 `<入口主干>.i.*`）。

---

## 决策留痕

- **D-1 · `validate_apis` 泛化而不改名**：spec 的 Module Contract 以 `validate_apis` 为行键并写明「改（泛化）」。改名会让契约面指向不存在的符号、也会让实现与 spec 的 Module Contract 分叉；故保留符号名、增 `field` 形参并由 `granularity_word(field)` 出文案里的粒度词。真正的语义名（`validate_relation_names`）留待文档清理轮，MUST NOT 为命名美观在这一轮制造第二份实现。
- **D-2 · 第六拒是「知情拒收」，不是静默去重**：同一个名字既导出值又导出类型是合法代码事实（TS 的 `export const X` + `export type X` 可并存），但模型上同时记进两张清单会让「这条边借了什么」不可判。故拒收并点名「同名只能留在其中一张清单」——不做「按事实种类自动分派」（那是 L2 / L3 的活，本期不做）。
- **D-3 · 键序与形参序同向（`from`/`to`/`desc`/`apis`/`types`）**：写面渲染序、`RelationSpec` 字段序、`apply_relation_upsert` 形参序、DTO 字段序全部把 `types` 放在 `apis` 之后、`expect` 之前。四处同向让「新增第六个清单」时不需要重新推理位置，也让 review 的 diff 可逐行对齐。
- **D-4 · `ArchiRelationDetail` 零新增字段是纪律而不是遗漏**：本期 `types` 不承载事实面（无 `used` 可取），若把它塞进 detail，面板会呈现一组永远为空的两桶、命中点为空的假读数（proposal R11）。面板从图载荷读声明、detail 只报 `apis` 的事实面——两个对象两个来源，边界清楚。
- **D-5 · 线形的唯一生产者 = 声明形态**：`edgeVisual` 只出颜色、`granularityDash` 只出虚线。若让 `edgeVisual` 保留 `dasharray` 字段并「大多数情况返回 `null`」，两条通道就仍然耦合在一个返回值里，下一轮调状态色时很容易又给某个标记塞虚线。拆面是最小可判形态。
- **D-6 · `granularityDash` 收结构子集入参**：`Pick<ArchiRelation, 'apis' | 'types'>` 而不是整对象——纯函数只读两张清单，收窄入参让测试夹具不必构造七个字段；也不因此新增「视图模型」类型（`Pick` 是纯类型层投影，零运行时代价）。
- **D-7 · 权重必须归一化并落到 `strength`**：`weight` 今天是死字段（d3-force 只读 `strength` / `distance`），所以「给 `types` 半权」不接线等于零。归一化把值域压回 `(0, 0.9]`（最高权重才 0.9），避免「`apis` 多的边把布局拽散」；选 `strength` 而非 `distance`，因为后者会同时改变节点间距期望与 `collide` 的相对关系（二次效应）。作用域仅聚焦卡片内部那张图。
- **D-8 · `# types` 块放在 `# apis` 块之后、成末行块**：`archi_scaffold` 草稿的块取法（空行收边、末块取到文末）在既有测试里被锁死。把 `# types` 放末位使 `apis` 块由空行自然收边、`types` 块成为「取到文末」的那个——块序本身就是最小改动（Q-3：测试锚从 `apis` 移到 `types`，测试相位随动）。
- **D-9 · 三处「登记类」字面量同批**：`prompt.rs` / `runner.rs` / `compose.rs` 是同一句产品措辞的三个载体，漏一处会让决策 prompt 与门禁反馈对「登记字段全集」给出不同清单。本期 `types` 无判据，该清单 MUST NOT 被读成「已有 types finding」——所以三处只改词、不动 `FixScope` / `ArchiDriftKind`。
- **D-10 · 模块文档只复核不重写**：两份 `.md` 已在本工作树按本变更换面（`git status` 两个 `M`）。本相位只核对五处换面与「MUST NOT 列导出名 / 接口名」两条纪律，避免同一段散文在一轮里被改两次而丢理由。
- **D-11 · 零改动面必须解释而不是硬造改动**：`relation.rs`、`architecture-dashboard.tsx`、`relation-edge.tsx`、`use-archi-relation.ts`、`scan/**`、`drift/**`、`api/**`、`commands/archi/**`、`types/dto.ts`、`Cargo.toml` 都是**有意**零 diff（proposal「不要修改」与「零 delta 能力」两张表），实现期须以 `git diff --name-only` 逐条核实并说明依据。
- **D-12 · `relation_types` 与 `relation_apis` 同值却各自成字段**：两个清单的上限语义独立（将来任一侧收紧不该连带改另一侧），且 spec 要求 schema 的 `maxItems` 以 `relation_types` 为来源、单项长度复用 `relation_api`。若合成一个字段，「两处参数面的 `types` 共用同一上限」这句判据就无处命名；同名同值不构成重复，`限额数字单点` 的断言仍逐字段可对。
- **D-13 · 机械编译随动按 Rust 侧 / 前端侧拆两段，前端侧排在 `bindings:export` 之后**：两侧的编译依赖方向相反——Rust 侧的字面量与实参随写面形参变化（越早补越好，紧随写面即可收绿 `cargo check -p archi`）；前端侧读的是生成物的字段，`ArchiRelation.types` 未出线时给夹具补 `types` 是对象字面量多出属性，出线后不补则是缺必填字段，两侧都当场红。故同一条「补字段」的机械活必须按生成步骤切成两段（`tasks.md` §4 / §8），MUST NOT 为「少一个段落」把它们合回一处。
- **D-14 · `bindings/mod_test.rs` 的字段序断言随 AC-2 改七字段（proposal 已校正，零待决）**：原 Q-1 的临时处置已固化为定稿——该文件**不在** proposal「不要修改」表，而在「变更范围 - 测试文件」表逐条登记：`生成物_关系与详情字段面` 的字段名向量六 → 七（`types` 末位、前六字段零位移）、`types: string[]` 出线断言、新增 zod 侧同向用例（`ArchiRelationSchema` 含 `types` / 详情 schema 零 `types`）。AC-10 明写该文件「**不是**零 diff 文件」且「四份清单计数与首尾锚逐字不变」——两句同时成立：字段序断言是 AC-2 的机械随动，清单守卫本身不破。故「零改动面」只收实现面零 diff 对象，MUST NOT 再把该文件读成零改动（`test-design.md` 早于 proposal 校正所记的「销账缺口」随之关闭）。

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| AC-1 解析面六拒 | C1（`Option<Spanned>` 让省略与 `[]` 可辨；五类形态拒收与跨清单同名同批出 `invalidValue` 带位置；`apis` 既有五拒与 `api = [..]` 的 `unknownField` 逐字保留；`ELEMENT_FIELD_NAMES` 八项不动） |
| AC-2 AST / 投影 | C1 的 `Relation.types` + C2 的 `ArchiRelation.types`（七字段、`types` 末位、字段不省略、原文序、零归一）；`ArchiRelationDetail` 字段集 / 字段数零变化；`dto_test` 的字段序断言与 `bindings/mod_test` 的字段序断言各随一份（后者由 proposal 测试文件表 / AC-10 登记，见 D-14） |
| AC-3 写面 | C3（`RelationSpec.types` 三态逐位可辨；键序 `from`/`to`/`desc`/`apis`/`types`；delete 带 `types` 即 `Err` 且文案含三字段；`changed ⊆ {desc, apis, types}`；越界值只由重解析自证拒绝） |
| AC-4 agent 工具面 | C4（两处参数面均含 `types`；`maxItems` 取 `relation_types`、`maxLength` 复用 `relation_api`；`relations` 描述三字段；`SCAFFOLD_TEMPLATE` 的 `# types` 行首载体 + 六条纪律；`# types` 不与 `# api` / `# apis` 行首匹配互顶替） |
| AC-5 画布线形与颜色 | C6（`edgeVisual` 只返回 `{ stroke }`，四值颜色逐值；`granularityDash` 三态；`toEdges` 两处同时应用两通道；`unfulfilled` 无虚线断言、`exempt` 仍灰实线；中点标记仍只列 `apis`） |
| AC-6 关系面板 | C7（两组声明清单零取数；两清单皆空与仅 `types` 各有独立 testid 与文案；纯 `types` 边不渲染事实四段且零 invoke；`apis` 非空时八段逐字保留；`architecture-dashboard.tsx` 取数前置零 diff） |
| AC-7 力导权重 | C8（`apis.length + types.length * 0.5 + 1`；归一后接 `strength`（最高 0.9）；`distance` 不动；确定性用例由测试相位承接） |
| AC-8 编排文案 | C5（`prompt.rs` / `runner.rs` 均为 `entry / path / apis / types / schema / doc`；`FIX_HINT` 仍单常量两段句、取段四态逐字保留；`compose.rs` doc 随动零行为） |
| AC-9 spec delta 形态 | 由 propose 相位交付（四本能力）；本设计不改 spec，只在 Module Contract 的符号名上与 delta 保持同一（见 D-1）。**归档形态复核**（本相位只读）：`specs/` 恰四能力目录、9 条 `### Requirement` 标题与基线逐字一致（model 3 / canvas 2 / agent 3 / orchestration 1）、每条带 `#### Scenario`、每目录各一个 `## Module Contract`、`<!-- SLOT-* -->` 占位零残留（回溯项已闭关） |
| AC-10 零改动面 | 「变更清单 · 零改动面」逐行 + D-11（`scan/**` / `drift/**` / `relation.rs` / `api/**` / 语料 / `vocabulary_test` / 三处前端零 diff 文件 / 14 份 prompt；`ArchiDriftKind::ALL` 仍 8、`FixScope::ALL` 仍 9、`structuralErrors` 仍空、54 / 142 不变）+ D-14（`bindings/mod_test` 的清单计数与首尾锚不变，但它**不是**零 diff 文件：字段序断言随 AC-2 改七字段） |
| AC-11 架构契约资产与版本 | C10（两份模块文档按表换面、不列导出名 / 接口名）+ C9（`package.json` `0.7.42` → `0.7.43`、`Cargo.toml` 逐字不变）+ 「零改动面」（`.schema.json` 零写入、`.i.*` 零字节、零 `archi_generate`）+ 测试面清册销账：proposal「测试文件」表已含 core / infra 的 `lib.rs` + `lib_test.rs`、`mount_test.rs`、`compose_test.rs` 六行，`parse/toml_test.rs` 零 diff（用例落 `core/archi/src/lib_test.rs`，表内「落点偏离说明」即校正底账） |

---

## 待决问题 (Open Questions)

> **Q-1 已关闭（proposal 已校正，零待决）**：`bindings/mod_test.rs` 的字段序断言随 AC-2 改七字段已在 proposal「变更范围 - 测试文件」表与 AC-10 逐条钉死（四份清单计数与首尾锚不变 + 字段序断言六 → 七）；本设计的处置见 D-14。**Q-2 / Q-3 / Q-4 已由下游相位按本稿建议关闭**（证据见各条），**Q-5 是登记在案的存量事实、不构成待决**。

- **Q-2（两种空态的 testid 命名）· 已关闭**：取「沿用 `archi-relation-undeclared`（文案改「未声明依赖粒度（选填）」）+ 新增 `archi-relation-types-only`」——`relation-info.tsx:178` / `:185` 两个 testid 各自在场、两态互斥可判；测试设计按同名落断言（`test-design.md` 的「仅 `types` ⇒ 空态②」条）。
- **Q-3（`# types` 块序与块取法测试）· 已关闭**：`# types` 置于 `# apis` 之后成末块；测试锚已随动到 `types` 块（`archi_tool_test.rs` 断言「`apis` 块由空行自然收边、`# types` 为末块取到文末」与「`# types` 排在 `# apis` 之后」），`apis` 的末块身份不再有断言。
- **Q-4（力导布局坐标基线变化）· 已关闭**：确定性用例按本稿退一步的口径落——断言收在「逐链接强度非恒定 / 相对比较」，不依赖绝对像素基线（`use-relation-graph.test.ts`；`test-design.md` 的权重章同口径）。权重接线后子元素坐标必然偏离基线，这是本变更的目的而不是缺陷（proposal R10）。
- **Q-5（`--fail` 与 `--chart-2` / `--muted-foreground` 的同值事实）**：light 主题下 `--chart-2` 与 `--muted-foreground` 同为 `oklch(0.556 0 0)` ⇒ `none` 与 `exempt` 的边色本就不可分（存量事实，靠面板徽标区分）。本变更只保证 `unfulfilled`（`#f87171`）与 `exempt` 可分。若后续要在浅色下也区分 `none` / `exempt`，那是调色板的独立议题，不在本轮。

---

## 边界

- **不做**：drift 对账（L2 / L3）、per-name 种类取数（`type_names` 不进 `DependencyEdge`）、`ArchiRelationDetail` 的 `declaredTypes` / 两组两桶、中点标记列 `types`、存量 142 条边补粒度、14 份角色 prompt 的登记清单、知识骨架与体量锚。
- **MUST NOT 触碰**：`scan/**`、`drift/**`、`relation.rs`、`api/**`、`tests/corpus/drift/**`、`vocabulary_test.rs`、`architecture-dashboard.tsx`、`relation-edge.tsx`、`use-archi-relation.ts`、`types/dto.ts`、`commands/archi/**`、`crates/core/workflow/src/prompts/**`、两份 `.schema.json`、`graph/model/*.toml`、`.i.rs` / `.i.ts`、`src-tauri/Cargo.toml`、`openspec/specs/**`。
- **本相位禁令**：零 `archi_element` / `archi_relation` / `archi_generate` 调用；零 `.schema.json` 写入；零生成物字节变化；零拓扑改动与零登记回填。
- **范围内的纯措辞面**：`drift-marks.ts` 注释、`compose.rs` doc、`prompt.rs` / `runner.rs` 的静态字符串、两份模块文档——只改陈述，零行为（`prompt.rs` / `runner.rs` 的文本本身就是产品输出，按「修改行为」登记）。
