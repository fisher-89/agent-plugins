# 任务: relation-types-and-line-semantics

> 依据 `design.md`（C1–C10 / D-1–D-14）与 `proposal.md` 的验收标准（AC-1–AC-11）。**次序即依赖**：解析面先落（字段 + 六拒），AST 与投影才能跟上；写面紧随（三态 + 键序 + 回读），agent 参数面才有可转传的形参；编排文案三处可独立早落；画布拆面与面板八段依赖生成物里的 `ArchiRelation.types`，故绑定重导（§7）排在两者之前，前端夹具的字段补齐也同一原因排在 §7 之后（§8）；力导权重最后接线（它读同一份图载荷）。
> **本清单只含实现任务**：用例设计与断言改写归测试相位；`Relation` / `RelationSpec` / `ArchiRelation` 字面量与图夹具的字段补齐属**机械编译随动**，按两侧拆开——Rust 侧紧随写面（§4），前端侧排在 `bindings:export` 之后（§8），只补字段、不改断言。
> **本相位（设计）不落任何架构写**：零 `archi_element` / `archi_relation` / `archi_generate`，零 `.schema.json` 写入，零 `graph/model/*.toml` 改动。两份模块文档已在本工作树换面，§12 只复核。

## 0 · 前置核对（零落笔）

- [x] 确认起手读数与 `design.md` 头段一致：`archi_drift` 全量为 54 元素 / 142 关系、`errors = 0`、`warnings = 27`、`suppressed = 1`、`apiFindings = 113`（`apiEntryMissing` 41 + `docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 4，全 `warn`）、`structuralErrors = []`、`status = warnings`、`passed = true`
- [x] 复核回溯两项现状（只读）：`specs/**` 全文无 `<!-- SLOT-* -->` 占位；`proposal.md`「测试文件」表六行齐备（core / infra 的 `lib.rs` + `lib_test.rs`、`mount_test.rs`、`compose_test.rs`）且 `parse/toml_test.rs` 的声明已由表内「落点偏离说明」校正为「零 diff、用例落 `core/archi/src/lib_test.rs`」；`archi_drift` 全量重读仍 54 元素 / 142 关系、`errors = 0`、`apiFindings = 113`、`structuralErrors = []`
- [x] 确认 `git status --porcelain` 只有两份模块文档（`.dev-team/architecture/models/Backend/Core/Archi.md`、`.dev-team/architecture/models/Desktop/Views/Architecture.md`）与本 change 目录；若文档未在工作树，先按 `design.md`「契约资产实况」核对再继续（本轮为回溯后重跑，实现与测试已落地 ⇒ 该「只有两份文档」的读数只属首次落笔前；重跑的判据改为「`git status` 全量 ⊆ proposal 两张表 + 本 change 目录」，见 §13 的 AC-11）
- [x] 确认存量模型零粒度声明：`grep -c '^apis = \|^types = ' .dev-team/architecture/graph/model/*.toml` 全为 `0`（`06-frontend.toml:193` 的 `types/generated/` 是 `path` 子串，不属判据面）
- [x] 确认版本现状：`packages/desktop/package.json` = `0.7.42`；`src-tauri/tauri.conf.json` 为 `"version": "../package.json"`；`src-tauri/Cargo.toml` 有独立版本行（MUST NOT 随动）
- [x] 确认生成物起手干净：`git status --porcelain -- packages/desktop/src/types/generated` 为空；`ArchiRelation` 在 `bindings.ts` 里恰六个字段（`apis` 末位）
- [x] 记录三处「登记类」字面量现状：`core/orchestration/src/prompt.rs`（`entry / path / apis / schema / doc`）、`infra/archi/src/runner.rs`（`FIX_HINT` 同款）、`infra/agent/src/compose.rs`（doc 注释 `entry / path / apis`）

## 1 · 解析面：`types` 字段与值面六拒（C1 / D-1 / D-2）

- [x] `.../core/archi/src/parse/toml.rs`：`RawRelation` 增 `types: Option<Vec<::toml::Spanned<String>>>`（`#[serde(default)]`）；`from` / `to` / `desc` / `apis` 逐字保留，`deny_unknown_fields` 不动
- [x] 同文件：`validate_apis` 增 `field: &str` 形参并泛化为按清单名出文案的共用校验（五类拒收判据逐条保留）；新增私有 `granularity_word(field: &str) -> &'static str`（`apis` → `"API"` / `types` → `"类型"`，只用于第五拒的粒度词），**MUST NOT 为 `types` 复制第二份判据**
- [x] 同文件：新增私有 `cross_list_duplicates(source, from, to, apis, types) -> Vec<Diagnostic>`（第六拒）——`apis` 名字收进 `BTreeSet<&str>`，逐项扫 `types`，命中即 `invalidValue`、位置取 `types` 侧该项 span、message 点名「同一个名字不能同时出现在 apis 与 types」与「同名只能留在其中一张清单」
- [x] 同文件：`to_model` 的关系循环改为「`apis` 校验 → `types` 校验 → 跨清单同名」，三批诊断**一次报全不短路**；`Relation` 装配补 `types: types.unwrap_or_default().into_iter().map(Spanned::into_inner).collect()`
- [x] 同文件：模块 doc 与 `RawRelation` 的字段 doc 写明「`Option` 让省略与 `[]` 可辨；逐项 span 供 1–4 拒与第六拒报到列」；`ELEMENT_FIELD_NAMES` 八项零改动
- [x] `.../core/archi/src/model.rs`：`Relation` 增 `pub types: Vec<String>`（doc：与 `apis` 同纪律的开放值集、原文序、去重 / 排序只在判定侧、不进任何 `ALL`）
- [x] `cargo check -p archi` 通过（库内 `Relation` 的唯一构造点是本文件的 `to_model`，故 §1 自身即可编译；Rust 侧测试文件的字面量随动归 §4）

## 2 · 出线投影：`ArchiRelation.types`（C2 / D-4）

- [x] `.../core/archi/src/dto.rs`：`ArchiRelation` 末位增 `pub types: Vec<String>`（doc：模型字段的投影拷贝、字段不省略、原文序；空数组 = 未声明类型粒度）
- [x] 同文件：`to_relation` 补 `types: relation.types.clone()`（零归一）；`ArchiRelationDetail` **零新增字段**，其 doc 补一句「`types` 不进 detail——面板从图载荷读声明，纯 `types` 边不取事实面」
- [x] `cargo check -p archi` 通过（库面：解析 + AST + 投影三处齐；`dto.rs` 无第二处构造 `ArchiRelation`）

## 3 · 写面：`RelationSpec.types` 三态、键序与回读（C3 / D-3）

- [x] `.../core/archi/src/edit/mod.rs`：`RelationSpec` 增 `pub types: Option<Vec<String>>`（doc 与 `apis` 同句：`None` 不动 / `Some(空集合)` 删键 / 设值）
- [x] 同文件：`write_relation_fields(table, desc, apis, types)` 增 `types` 臂（`Some([])` ⇒ `table.remove("types")`，MUST NOT 渲染 `types = []`）；`new_relation_table(from, to, desc, apis, types)` 按 `from` / `to` / `desc` / `apis` / `types` 键序写、缺省字段不写行
- [x] 同文件：`verify_relation_upsert(model, from, to, desc, apis, types)` 增 `types` 逐项比对，不等即 `ReadBackMismatch`（事实段用既有 `show_list`）
- [x] 同文件：`apply_relation_upsert(source, from, to, desc, apis, types)` 与 `plan_relation_upsert(root, from, to, desc, apis, types, expect)` 各加形参（位置紧随 `apis`）；`plan_relation_upsert` 的 `relation_changed(hits.first(), desc, apis, types)` 同批转传
- [x] 同文件：`apply_inline_relations` / `verify_inline_relations` 转传 `spec.types.as_deref()`；`relation_tally` 的三态比较与 `relation_changed` 的 `changed` 子集各补 `types`
- [x] 同文件：`check_relation_batch` 的 delete 互斥扩三字段，message 改「不得带 desc / apis / types」；`EditErrorKind` 零新增变体、`criterion()` 与 `ALL`（23 值）逐字不变
- [x] 同文件：`apply_relation_upsert` 的模块 doc 补一句「`types` 的 `Some(&[])` 同样翻成删键（parser 判空数组 `invalidValue`）」；规范化 / 表头回填 / 乐观锁链零改动
- [x] `cargo check -p archi` 通过（库面；`plan_relation_upsert` 的形参变化会让 `infra/agent` 的调用点报错，留到 §5 收口——两段之间不单独求绿 `--workspace`）

## 4 · 机械编译随动（Rust 侧；零断言改写）

- [x] Rust 侧夹具与调用点：`Relation` 字面量补 `types: Vec::new()`（`graph_test.rs` / `diff_test.rs` / `model_test.rs`）；`apply_relation_upsert` / `plan_relation_upsert` 的调用点补一个 `None` 实参；`RelationSpec` / `ArchiRelation` 字面量补字段；`edit/mod_test.rs` 的本地包装函数签名同批
- [x] 说明：本段只补字段与实参，**不改任何断言**；用例设计与新断言（六拒、两通道、两空态、权重）归测试相位
- [x] 说明（**前端侧不在本段**）：前端图夹具补 `types: []` 依赖 §7 的 `bindings:export` 先行出线，见 §8——重导之前补该键，夹具对象字面量多出的 `types` 会被 TS 判 excess property（`architecture-panel.test.tsx:183` 一类 `return { from, to, description, mark, reason: null, apis: [] }`）而当场红；重导之后不补则是缺必填字段的报错。本段的 Rust 侧随动与此无耦合，照原序紧随 §3 执行

## 5 · agent 参数面与字段词典（C4 / D-8）

- [x] `.../infra/agent/src/sdk/mount.rs`：`WriteLimits` 增 `relation_types: usize`（doc：`relations[].types` / `archi_relation` 的 `types` 条数、与 `relation_apis` 同值）；`WRITE_LIMITS.relation_types = 32`；常量 doc 的上限数字清单补该项（12 → 13）
- [x] 同文件：`archi_element_definition` 的 `relations.items.properties` 在 `apis` 后插 `types`（`maxItems` 取 `WRITE_LIMITS.relation_types`、`maxLength` 取 `WRITE_LIMITS.relation_api`、描述「关系的 types（只写名字，类型 / 定义符号）：省略 = 不动，[] = 清键」）；`relations` 的描述改「action = delete 项不得带 desc / apis / types」
- [x] 同文件：`archi_relation_definition` 的 `properties` 在 `apis` 后插同款 `types`
- [x] 同文件：两处「关系四键」措辞同批改「五键」——`ARCHI_SCAFFOLD_TOOL` 的常量 doc（`mount.rs:62`）与 `archi_scaffold_definition` 的描述（`mount.rs:457`）；`archi_tool_test.rs` 的「关系四键齐备」断言（`:1380` / `:1392`）随测试相位改五键
- [x] `.../infra/agent/src/sdk/archi_tool.rs`：`RelationWriteInput` 增 `types: Option<Vec<String>>`，`parse` 走 `optional_text_list(object.get("types"), "types", WRITE_LIMITS.relation_api, WRITE_LIMITS.relation_types, &mut problems)`；执行体转传 `plan_relation_upsert(…, parsed.types.as_deref(), …)`
- [x] 同文件：`parse_relations`（内联出边）每条补 `types`（同一 helper、同一上限）与 `RelationSpec { to, desc, apis, types, action }`；delete 带字段的互斥判据仍只在 `archi::edit` 判（工具面不复写）
- [x] 同文件：`SCAFFOLD_TEMPLATE` 在 `# apis` 块后**空一行**起 `# types = ["TypeName"]` 行首载体 + 纪律行（覆盖六条：只写名字，禁签名 / 类型形状 / `::` / 空白；逐项非空、同名不重复；`types = []` 与省略同义、显式空数组被拒；与 `apis` 撞名被拒、两者允许同时非空；生成物面留空，差额看 `archi_drift`）——`# types` 为末行块，`apis` 块由空行收边
- [x] 同文件：`SCAFFOLD_TEMPLATE` 顶部的指引行若提到关系键数，同批改「五键」；知识骨架（`archi-knowledge.md`）**零改动**（体量锚 2874 B / 3063 B 冻结）
- [x] `cargo check --workspace` 通过（`archi` + `archi-runtime` + `agent` 三 crate 的库面收口：形参、`RelationSpec`、`WriteLimits` 三处跨 crate 变化在此一并收绿）

## 6 · 编排文案三处载体（C5 / D-9）

- [x] `.../core/orchestration/src/prompt.rs`：`write_scope_attribution_section` 的登记类清单改 `entry / path / apis / types / schema / doc`；拓扑类行与 `allowed_backtrack_phases` 逐字不变
- [x] `.../infra/archi/src/runner.rs`：`FIX_HINT` 的登记段清单同批改（仍是一个常量、`\n` 分隔两段可选句；拓扑段逐字不变）；`fix_hint` / `layer_hit` / `TRUNCATED` 零改动
- [x] `.../infra/agent/src/compose.rs`：`archi_matrix` 的 doc 注释「登记字段（`entry` / `path` / `apis`）」补 `types`（零行为）
- [x] 自查：三处新字面量同批在册（`grep 'entry / path / apis'` 在产品源码零命中）；`FixScope::ALL` 仍 9、`ArchiDriftKind::ALL` 仍 8
- [x] `cargo check --workspace` 通过

## 7 · 出线生成物重导（C9 前半）

- [x] `packages/desktop`：跑 `pnpm run bindings:export`，核对 `git diff -- packages/desktop/src/types/generated` 只含 `ArchiRelation` 的 `types: string[]`（末位、带 doc 注释）与 zod 侧同项；零新增命令、零新增导出类型
- [x] 自查：`grep -n 'types' packages/desktop/src/types/generated/bindings.ts` 在 `ArchiRelation` 段内恰一行；`bindings.zod.ts` 同项在场；两份产物零其它 diff（重导是构建步骤，MUST NOT 手改）

## 8 · 前端侧机械随动（§7 完成后执行；零断言改写）

- [x] 图夹具与 `relation()` 字面量补 `types: []`：`components/architecture-panel.test.tsx`（`relation()` 于 `:177`，另 `:900` / `:901` / `:2088` / `:2096` / `:2386` / `:2404` 的 `relations[]` 覆盖项）、`components/dashboard/relation-info.test.tsx`（`relation()` 于 `:27`）、`components/model-info.test.tsx`（`relation()` 于 `:38`）、`lib/drift-marks.test.ts`（`relations[]` 条目于 `:62` / `:227` / `:294` / `:302` / `:458`）、`hooks/use-archi-graph.test.ts`（`relations[]` 条目于 `:59`）
- [x] 说明（**顺序硬约束**）：本段必须**排在 §7 之后**——`ArchiRelation.types` 由 `bindings:export` 出线后，夹具缺该必填字段才是可修的错误；在 §7 之前补 `types` 是对象字面量对尚无该字段的类型多出属性（excess property）的报错。两侧都不成立「先做后做都一样」，故本条不与 §4 的 Rust 侧随动合段
- [x] 说明：本段只补字段，**不改任何断言**；纯 `types` 边虚线、两组声明清单、两空态、权重强度的断言与 `graph/use-relation-graph.test.ts`（新文件）归测试相位

## 9 · 画布两通道（C6 / D-5）

- [x] `packages/desktop/src/views/architecture/lib/marks.ts`：`EdgeVisual` 收为 `{ stroke: string }`；`edgeVisual(mark)` 只出颜色（`none` → `var(--chart-2)` / `unfulfilled` → `var(--fail)` / `crossKind` → `var(--warn)` / `exempt` → `var(--muted-foreground)` / 词汇外 → 中性）；模块 doc 的四值「形 + 色」描述改两通道
- [x] 同文件：新增 `export function granularityDash(relation: Pick<ArchiRelation, 'apis' | 'types'>): string | null`——`apis.length === 0 && types.length > 0` ⇒ `'6 4'`，否则 `null`；**MUST NOT 读 `mark`**
- [x] `.../lib/drift-marks.ts`：注释里 `unfulfilled` 的「灰虚线」措辞改「状态色」（派生逻辑、三段取数、只产边标记逐字不变）
- [x] `.../components/graph/node-relation-graph.tsx`：`toEdges` 的两处（`curve` 与 `straight`）同批改 `stroke: edgeVisual(relation.mark).stroke` + `strokeDasharray: granularityDash(relation) ?? undefined`；选中加粗、`data: { apis }`、交互面与 `toNodes` 逐字保留
- [x] 自查：`grep 'dasharray' packages/desktop/src/views/architecture` 在产品源码零命中（只剩测试）；`granularityDash` 与 `edgeVisual` 的调用点各恰两处（同在 `toEdges`）

## 10 · 关系面板八段与五空态（C7 / Q-2）

- [x] `.../components/dashboard/relation-info.tsx`：在「③ 声明 API」之后加「④ 声明类型」段——复用 `NameSection`，`label="声明类型"`、`names={relation.types}`、`testId="archi-relation-declared-types"`；两段独立、空清单显「—」、MUST NOT 因另一张非空而隐藏
- [x] 同文件：`RelationFacts` 的判序插入两支——`apis` 空 ∧ `types` 空 ⇒ 空态①「未声明依赖粒度（选填）」（testid 沿用 `archi-relation-undeclared`，文案改）；`apis` 空 ∧ `types` 非空 ⇒ 空态②「仅声明类型依赖（本期不取事实面）」（新增 testid `archi-relation-types-only`）；两态都不渲染事实四段
- [x] 同文件：事实四段（实际使用 / 两桶 / 命中点 / 模型）与 `declaredNotUsed` 的三种成因措辞逐字保留；`RelationInfoProps` 与 `RelationInfo` 的签名逐字不变；组件 doc「七段固定序 + 四空态」改「八段固定序 + 五空态」
- [x] 自查：`architecture-dashboard.tsx`（取数前置仍 `apis.length > 0`）与 `use-archi-relation.ts` 零 diff ⇒ 纯 `types` 边零 invoke

## 11 · 力导权重接线（C8 / D-7 / Q-4）

- [x] `.../components/graph/use-relation-graph.ts`：新增模块私有 `const TYPES_WEIGHT = 0.5;` 与 `interface ChildLink extends SimulationLinkDatum<PositionNode> { weight: number }`
- [x] 同文件：`links` 改 `relations.map(({ from, to, apis, types }) => ({ source: from, target: to, weight: apis.length + types.length * TYPES_WEIGHT + 1 }))`
- [x] 同文件：`const maxWeight = Math.max(1, ...links.map((link) => link.weight));`，`forceLink<PositionNode, ChildLink>(links).id(…).distance(CHILD_NODE_GAP * 2).strength((link) => 0.9 * (link.weight / maxWeight)).iterations(5)`；`distance` 不动、其余力（charge / collide / x / y）零改动
- [x] 自查：`weight` 不再是无读者的字段（`strength` accessor 是唯一读者）；作用域仅 `runForceSimulation`（入 / 出边列竖直排布零射程）
- [x] 前端静态门禁（`vp` / `tsc` 面）通过：§7–§11 的类型面对齐（`ArchiRelation.types` 已出线，`ChildLink` 与 `SimulationLinkDatum` 的泛型参数可解，`granularityDash` 的 `Pick` 入参可赋）；测试文件里引用旧形状的断言（`edgeVisual` 的 `dasharray`、旧空态文案等）随测试相位改写，不在本门禁的判据内

## 12 · 版本与模块文档复核（C9 后半 / C10 / D-10）

- [x] `packages/desktop/package.json`：`version` `0.7.42` → `0.7.43`；确认 `tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 版本行逐字不变
- [x] `.dev-team/architecture/models/Backend/Core/Archi.md`：复核「承载理由」的粒度段与「不变量」的名字级两桶段（`types` 不进两桶 + 接上对账时闸门 / 求差入参 / `relation.rs` 三处同批）——已在工作树换面，只补一致性、不重写理由
- [x] `.dev-team/architecture/models/Desktop/Views/Architecture.md`：复核五处换面（部件地图的 `relation-edge.tsx`、画布两通道、面板八段 / 五空态（判序六分支）、取数纪律的纯 `types` 零 invoke、力导权重半额归一化）；确认「五空态」与面板代码的五个 testid 一一对应
- [x] 两份文档 **MUST NOT 列导出名 / 接口名**；`.schema.json` 零写入（`git status` 零命中 `models/**/*.schema.json`）

## 13 · 收口自查（AC-1–AC-11）

- [x] AC-1：`grep -n 'validate_apis\|cross_list_duplicates' .../parse/toml.rs` 各恰一处实现；`ELEMENT_FIELD_NAMES` 仍八项；`api = ["X"]` 仍报 `unknownField`
- [x] AC-2：`ArchiRelation` 在 `dto.rs` 与 `bindings.ts` 各恰七字段、`types` 末位；`ArchiRelationDetail` 字段集与字段数零变化（`declared` 仍只 `apis`）
- [x] AC-3：`RelationSpec.types` 三态可辨、键序 `from`/`to`/`desc`/`apis`/`types`、delete 带 `types` 即 `Err`（文案含三字段）、`changed ⊆ {desc, apis, types}`
- [x] AC-4：两处参数面均含 `types` 且上限取自 `WRITE_LIMITS.relation_types` / `relation_api`；`SCAFFOLD_TEMPLATE` 的 `# types` 行首载体在场、`# api` / `# apis` 行首匹配不互顶替
- [x] AC-5：`edgeVisual` 四值颜色逐值 + 词汇外中性；`granularityDash` 三态；`toEdges` 两处同批应用；`unfulfilled` 不再有虚线断言、`exempt` 仍灰实线；中点标记仍只列 `apis`
- [x] AC-6：面板两组声明清单零取数；两空态 testid 与文案各自独立；纯 `types` 边不渲染事实四段；`architecture-dashboard.tsx` 与 `use-archi-relation.ts` 零 diff
- [x] AC-7：`TYPES_WEIGHT = 0.5`、权重公式与 `strength` 归一化接线在位、`distance` 不动
- [x] AC-8：`prompt.rs` / `runner.rs` 的登记类清单均为 `entry / path / apis / types / schema / doc`；`FIX_HINT` 仍单常量两段句；`compose.rs` doc 随动
- [x] AC-9：`specs/` 恰四个能力目录、requirement 标题逐字一致（本相位只核对，不改 spec）；**归档形态复核**：9 条 `### Requirement` 标题与基线逐字一致（model 3 / canvas 2 / agent 3 / orchestration 1）、每条带 `#### Scenario`、每目录各一个 `## Module Contract`、`<!-- SLOT-* -->` 占位零残留（回溯项①闭关）
- [x] AC-10：逐条 `git diff --name-only` 核实零改动面——`scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` / `architecture-dashboard.tsx` / `relation-edge.tsx` / `use-archi-relation.ts` / `types/dto.ts` / `commands/archi/**` / `crates/core/workflow/src/prompts/**` / 两份 `.schema.json` / `graph/model/*.toml` / `.i.*` / `Cargo.toml`；`archi_drift` 的 54 / 142、`structuralErrors = []`、`ArchiDriftKind::ALL` 8、`FixScope::ALL` 9 逐项不变；`bindings/mod_test.rs` **不属**零改动面（字段序断言随 AC-2 改七字段，proposal 测试文件表与 AC-10 已登记，见 design D-14）
- [x] AC-11：`package.json` `0.7.43`；`git status --porcelain` ⊆ proposal 两张表 + 本 change 目录（表外文件先按 delta 对照，delta 未要求的判误改）；**测试面清册销账**（回溯项②闭关）：proposal「测试文件」表含 core / infra 的 `lib.rs` + `lib_test.rs`、`mount_test.rs`、`compose_test.rs` 六行，`parse/toml_test.rs` 零 diff（`git status` 零命中，用例落新增 `core/archi/src/lib_test.rs`，表内「落点偏离说明」为校正底账）
- [x] 闭环回溯项：proposal 的 `bindings/mod_test.rs` 零改动声明已校正为「四份清单计数与首尾锚不变；`ArchiRelation` 字段序断言随 AC-2 改七字段」，AC-10 同步明写「不是零 diff 文件」；代码与测试按七字段落地，无需回退（见 design D-14）
- [x] 移交测试相位的四件事——**均已按本稿建议收口**：`ArchiRelation` 的字段序断言改七字段（`bindings/mod_test.rs`——proposal「测试文件」表与 AC-10 已登记为非零 diff，见 design D-14）、`apis` 块取法锚移到 `types` 块（Q-3，`archi_tool_test.rs` 现断言「`# types` 为末块」）、力导权重的确定性用例按相对口径落（Q-4，`use-relation-graph.test.ts`）、两种空态 testid 取 `archi-relation-undeclared` + `archi-relation-types-only`（Q-2）
