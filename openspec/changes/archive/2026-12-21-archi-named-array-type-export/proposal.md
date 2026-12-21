# 提案：架构契约面开放具名容器类型（`$defs` 条目层 array / map）

## 问题

**具名容器类型无落点**：`$defs` 条目层只有 `object` / `string` / `integer` / `number` / `boolean`（∪ 缺省）五值（条目层 `type` 值域），`items` / `additionalProperties` 被「条目层没有落点」的专属文案拒。这判死是 2026-12-01 `defs-entry-key-closure-gate` 的闸决策：`type: "array"` 的条目会落进空 `properties` 的 struct 分支（`pub struct Tags;` / `export interface Tags {}`，可编译、零字段的静默），`categories.object` 多计一笔。当时给出的路是「容器写进字段值 / 参数位」——**不是需求不存在**。今天想给「一串标签」「一张字典」起一个具名类型，只能退回值位匿名展开：跨元素复用（`$ref` 指向具名类型）、导出面（`properties.<k>` 同名镜像）与 `categories` 统计都无处承载。

**能力已在值位完整、只缺条目级形态**：两渲染器的 array / map 能力已完整——`value_type` 的 array / map 分支（含 TS 的 `(T | null)[]` 括号处理）、`eq_able` 的 array / map 臂（带 `$ref` 环守卫）、`needs_map_import` 的 `BTreeMap` import 自动补齐；缺的只是「条目级形态」与分类面（`def_shape` 无 `array` / `map` 类目）。

**同族静默未关**：既有键集闸只判「键在不在表内」，不判「键与同层兄弟是否配套」——`type: "string"` + `properties`（成员被静默丢）、`type` 与 `oneOf` / `anyOf` 并存（三个形状判定 `shape_of` / `ts::type_block` / `def_shape` 与值位 `nullable_breakdown` 都先判 union，兄弟结构键被静默丢）、`additionalProperties` 在条目层零消费者。开容器落点的同一笔把这几处一并关掉。

## 提案

1. **条目层开放具名容器（`api/schema.rs`）**：`$defs` 条目层开放**具名容器类型**两形态——`type: "array"`（带 `items`）与 `type: "object"`（带**对象型** `additionalProperties`）。导出仍走既有同名镜像 `properties.<k>: {"$ref": "#/$defs/<T>"}`（无新语法、无新落点、无新 `x-` 键）；容器条目无 `$ref`，按 `is_reexport_entry` 二分自动落 `types` 面。`items` 必填；元素位接受完整值位语法嵌套（`$ref` / 可空 / 嵌套容器 / union 分支 / 内联 object…）；`additionalProperties` 值须 JSON 对象（布尔 `false` 拒）。条目层 `type` 值域扩 `array`（六值）；条目层允许集加 `items` / `additionalProperties`，`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役；值位新增两个枚举根（`$defs.<T>.items` / `$defs.<T>.additionalProperties` → `visit_value`）。`nullable` 不松：条目层 `type: "null"` 与数组形态 `["X","null"]` 仍拒。

2. **结构键适用性表（⑨ 内统一判据，条目层与值位同判）**：`items` ⇒ `type` 必填且 == `"array"`（条目层必填）；`additionalProperties` ⇒ `type` 必填且 == `"object"`；`properties` ⇒ `type` 必填且 == `"object"`（`type: "string"` + `properties` 拒）；`required` ⇒ `type` 必填且 == `"object"`（无 `properties` 时由既有 `required ⊆ properties` 闸拒）；`oneOf` / `anyOf` **独占形状位**（同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties`；`default` 可并存、`oneOf` ∧ `anyOf` 互斥照旧）。反向同判：array 条目带 `properties` / `required` 拒、object 条目带 `items` 拒、条目层 `properties` ∧ `additionalProperties` 互斥（fail-closed）。值位可空联合 `{"anyOf": [X, {"type":"null"}]}` 照旧合法；值位 `type` 数组形态（如既有 18 处 `["array","null"]`）按非 `null` 项归一后判适用性。判据全落既有 ⑨，判序固定（E → G1 → G4 → 适用性 → G2 值位根），**闸数仍九道**。

3. **Rust 渲染（`api/emit/rust.rs`）**：容器条目产 **newtype 元组结构体**（`pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);`），复用既有 `Shape::Newtype` 臂；facet 与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面 `Serialize, Deserialize, specta::Type`；不出 `Copy` / `Hash` / `Default`）。`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`（标量四值结果逐字不变，容器自然出 `Vec<T>` / `BTreeMap<String, T>`）；`scalar_type` 删除（零消费者后）；`is_unit_object` / `is_zero_field_object` 收紧——带 `additionalProperties` 的 object 不是零字段 object（否则 `constructible` 对元组结构体产 `impl Labels { pub fn new() -> Self { Self } }`，编译错）。`needs_map_import` / `eq_able` / `value_type` 零改动。

4. **TS 渲染（`api/emit/ts.rs`）**：`type_block` 在 `interface_block` 之前加容器分支，复用既有 `value_type` / `array_of`：`export type Tags = string[];` / `export type Labels = Record<string, string>;`；`is_scalar` / `scalar_type` 不动。

5. **分类与 DTO（`api/mod.rs`、`src/dto.rs`）**：`def_shape` 增 `array` / `map` 两臂，判序 `reexport → class → union → array / map → scalar → object`（array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）；`ArchiInterfaceAsset.categories` 六键 → **八键**（零值键可省可留，字典序）；`dto.rs` 的 `categories` 文档列举随动；前端徽章 `Object.entries(categories)` 泛型渲染、**零前端改动**。

6. **全深度扫描零改动**：`verify_degraded_marks` / `collect_nested_refs` 已是全深度扫描，容器元素位内的 `x-common.degraded` / `$ref` 天然覆盖。

**明确不做**：`pub type` 别名（`walk_items` 不抽 `syn::Item::Type` ⇒ `.i.rs` 的 `pub type` 不入符号集 ⇒ `apiMissing` 必报；补抽取器会把全仓手写 `pub type` 变 external ⇒ `apiUndeclared` 新债，属另案）；条目层 `type: "null"` / 数组形态 `["X","null"]` 的放开；`Copy` / `Hash`（`Copy` 对 `Vec` / `BTreeMap` 不可行；`Hash` 可用性断续——`Struct` / `Newtype` 本身不 derive `Hash`）；`#[serde(flatten)]` catch-all（TS 无忠实写法，条目层直接拒并存）；值位既有的 `{properties, additionalProperties}` 静默（旧 L1 债，本期不动）；L2 债（数值界非 integer、`default` / `const` 非触发形态）不动。

## 决策

| 点 | 裁决 |
|---|---|
| 范围 | **array 与 map 一起开**（同一「具名容器类型」变更） |
| `items` / 元素位 | array 条目 `items` 必填；元素位接受完整 schema 嵌套语法（一切值位合法形态） |
| `$ref` alias | 「本地 `$ref` alias 判死」只约束 `$defs` 里用 `$ref` 复写别处的 reexport 写法，并非禁止 `$ref`；具名容器是普通本地定义（无 `$ref`），落 `types` 面 |
| nullable | 条目层 `type: "null"` 与数组形态 `["X","null"]` **不松**（nullable 仍只属值位） |
| Rust 产物 | **newtype 元组结构体**（不做 `pub type` 别名：newtype 走 `Item::Struct` + crate 根 `pub use api_gen::*` 通配升格，`declared_types` 判存在通过；`pub type` 不进符号集） |
| facet | 与标量 newtype 同形：`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面；**不出 `Copy` / `Hash` / `Default`** |
| `categories` | 新增 **`array` + `map`** 两键（六 → 八键；零值键可省可留） |
| `properties` ∧ `additionalProperties` | **禁止并存**（条目层 fail-closed；值位既有静默按 L1 债不动） |
| `type` 必填 | 带容器 / 成员键时 `type` 必填且匹配（`items`⇒`"array"`；`additionalProperties` / `properties` / `required`⇒`"object"`）；值位数组形态按非 `null` 项归一 |
| `string` + `properties` | **拒**（既有的静默丢一并关掉） |
| `oneOf` / `anyOf` | **独占形状位**：同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties`（两层同判） |

## 能力

既有能力全部为**修改**，无新增能力（全部在 `openspec/specs/` 有同名既有能力）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-api` | 修改 | 契约面开放条目层具名容器（array / map）+ 结构键适用性表（两层同判）；Rust 渲染复用 `Shape::Newtype`、`scalar_type` 退役、`is_zero_field_object` 收紧；TS 容器类型别名；`def_shape` 增 `array` / `map` 两臂与 `categories` 八键；`dto.rs` 文档列举随动。delta：ADDED ×1（具名容器类型与结构键适用性）+ MODIFIED ×5（关键字集、类型映射与错误面 / 接口定义文件的装载校验与写闸 / 类型的构造入口与静态方法 / 类型出生与生成属性策略 / 条目层与值位的键集封闭） |
| `desktop-archi-agent` | 修改 | `archi_detail` 的 `assets.interface.categories` 键集合六 → 八（`array` / `map` 由条目层具名容器触发）；产品代码零改动。delta：MODIFIED ×1（archi_detail 只读工具的定位契约） |
| `desktop-ipc-type-bindings` | 修改 | `ArchiInterfaceAsset.categories` 键集合六 → 八的规格表述随动；DTO 类型形状零变化（仍 `Record<string, number>`）、`bindings:export` 仅文档注释行随动。delta：MODIFIED ×1（archi 模块三资产的出线 DTO 面） |

不受影响（零改动，不列 delta）：`desktop-archi-api-check`（判据词汇 / 严重度 / 求值序零改动——错误在装载期死）、`desktop-archi-drift`、`desktop-archi-canvas`（徽章泛型渲染）、`desktop-archi-contract-panel`（面板不渲染 `categories`）、`desktop-archi-model`（模型格式不动）。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve`（`api/schema.rs`、`api/mod.rs`、`api/emit/{rust,ts}.rs`、`src/dto.rs` → `Backend.Core.Archi`；`archi-knowledge.md` → `Backend.Infra.AgentRuntime`）与 `archi_detail` 核对覆盖后，全部落在既有元素内、零候选新模块：

- `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`、`api/mod.rs`、`api/emit/{rust,ts}.rs`、`src/dto.rs` → `Backend.Core.Archi`（模型声明 `path = ./packages/desktop/src-tauri/crates/core/archi/`）
- `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` → `Backend.Infra.AgentRuntime`（仅核对：无受影响表述，见「禁止修改模块」）
- `packages/desktop/src/types/generated/bindings.ts` → `Desktop.GeneratedBindings`（`bindings:export` 再生：文档注释行随动）
- `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` → `Desktop.Views.Architecture`（仅核对：`Object.entries(asset.categories)` 泛型渲染，零改动）
- `packages/desktop/package.json` 无主（模型 `matches[].element = null`）：版本 patch +1 的纪律落点，不属任何元素，不入下表

**拓扑零改动**：本变更不新建元素、不新增 / 改动边（所有改动在元素内部）；写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 基线：`errors` / `apiErrors` / `structuralErrors` 三列全空、`artifacts` 三列全空，`status = warnings`（26 条 `undeclaredDependency`、`Backend.Core.Archi` 的 9 条 `apiUndeclared`、`apiEntryMissing` / `docMissing` / `schemaMissing` 与 7 条 suppressed 均在改动前即在案，非本变更引入）；`modelWarnings` 的 2 条 `apiWithoutPath`（`Backend.Core` / `Backend.Infra`）亦在案。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：契约校验（允许集 + 适用性表 + 两个新值位根）、Rust / TS 渲染、分类面（`def_shape` 八臂）、`dto.rs` 文档列举；测试语料随动 | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Archi.md` 在案，不在本相位更新） | 受影响面：`def_shape`（`pub(crate)`，零公共面 delta）与 `ArchiInterfaceAsset.categories` 语义扩八键（类型形状零变化）；契约资产 `.schema.json` 的接口定义归实现相位，**本相位不写 `.schema.json`——接口面留白 / 无可用契约** |
| `Desktop.GeneratedBindings` | 修改：`bindings:export` 再生（`bindings.ts` 的 `ArchiInterfaceAsset` 文档注释行随动；类型形状与 `bindings.zod.ts` 零差异） | `./packages/desktop/src/types/generated/`（模型声明值） | 沿用 | 无（`api = none` 元素，无派生文档承诺） | 无接口面（`api = none`）；出线 DTO 面仅注释行随动 |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Infra.AgentRuntime` | 生产代码零改动：`archi_detail` 的 `categories` 经 `dto` 单点投影（`sdk/archi_tool.rs` / `sdk/mount.rs` 泛型消费）；`archi-knowledge.md` 无条目层容器 / `categories` 键集合表述（体量锚不动）；六形状夹具仍出恰好六键（零值键可省），断言不翻面 |
| `Backend.Infra.ArchiRuntime` | 写盘单点 `write_artifacts` 与 drift runner 语义不变；生成物比对与 `apiFindings` 装配零改动 |
| `Backend.Shell` | IPC 命令面零改动（无新命令、无 DTO 字段变化；`categories` 仍 `Record<string, number>`） |
| `Desktop.Views.Architecture` | 前端徽章由 `api-panel.tsx` 的 `Object.entries(asset.categories)` 泛型渲染，八键自动成立、零生产代码改动 |

## 验收标准

- **AC-1 条目层容器校验**：`{"$defs":{"T":{"type":"array","items":{"type":"string"}}}}` 与 `{"$defs":{"T":{"type":"object","additionalProperties":{"type":"string"}}}}` 过写闸与装载校验；在 `properties` 写同名镜像 `$ref` 过 `verify_mirror`；`items` 缺失、`type` 缺失或与成员键错配、`additionalProperties: false`、条目层 `properties` ∧ `additionalProperties`、`type:"array"` + `properties`、`type:"object"` + `items` 均 `ApiError` 且零落盘（文案点名 pointer + 族别 + 出路）；条目层 `type:"null"` 与 `["object","null"]` 仍 `ApiError`；`x-class` + `additionalProperties` 仍命中「与类语义互斥」、`x-class` + `items` 命中骨架文案。
- **AC-2 适用性表两层同判**：`{"type":"string","properties":…}` 条目层与值位均拒；`oneOf` / `anyOf` 与同层结构键（`type` / `properties` / `required` / `items` / `additionalProperties`）并存两层均拒，`description` / `default` 可并存；值位可空联合 `{"anyOf":[X,{"type":"null"}]}` 与既有 18 处 `{"type":["array","null"],"items":…}` 不误伤（按非 `null` 项归一）。
- **AC-3 新值位根与全深度面**：`allOf` 写进 `$defs.T.items` 内 / `$defs.T.additionalProperties` 内 / 两层嵌套 `$defs.T.items.properties.a.allOf` 均 `ApiError` 且 pointer 逐处点名；元素位内 `x-common.degraded` 被全深度标记扫描计入；`verify_degraded_marks` / `collect_nested_refs` 零改动。
- **AC-4 判定树与闸数**：判序固定（E → G1 → G4 → 适用性 → G2 值位根）；闸数仍九道；`VALUE_ONLY_KEYS` 及「条目层没有落点」专属文案零命中（源码自证）；`validate_schema` 签名零变化、写闸与装载期仍同一实现。
- **AC-5 Rust 产物**：`Tags` / `Labels` / `Modes` 三形态各出 newtype 元组结构体（`Vec<String>` / `BTreeMap<String, String>` / `Vec<Mode>`）；`derive` 与 wire 面与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + `Serialize, Deserialize, specta::Type`，零 `Copy` / `Hash` / `Default`）；`scalar_type` 零命中；map 条目不产 `impl Labels { pub fn new() … }`；`BTreeMap` import 自动补齐；`cargo check` 通过。
- **AC-6 TS 产物**：`export type Tags = string[];` / `export type Labels = Record<string, string>;` / `export type Modes = Mode[];`；`tsc --noEmit` 通过。
- **AC-7 分类与 DTO**：`def_shape` 八臂判序（`reexport → class → union → array / map → scalar → object`）；`categories` 八键（`array` / `map` 由容器条目计数，零值键可省）；`dto.rs` 文档列举改八形状；`bindings:export` 后 `bindings.ts` 仅 `ArchiInterfaceAsset` 文档注释行随动、类型形状与 `bindings.zod.ts` 零差异。
- **AC-8 存量零回归与测试随动**：全仓 `*.schema.json` 与 `archi/tests/corpus/**` 过 `validate_schema`；`api:export` 后 `.i.rs` / `.i.ts` 零 diff（新例金样只新增，`DESKTOP_GOLDEN_REWRITE=1` 仅用于重写新增 case）；既有断言按 explore §4.5 随动（`schema_test` 条目层 `type` 值域反例拆「缺 `items` 拒 / 带 `items` 过」、判序用例翻转、允许集组合正例按形状族拆组、非类条目 `additionalProperties` 用例翻转；`mod_test` / `dto_test` 六形态 → 八形态；`rust_test` / `ts_test` 容器正例）。
- **AC-9 规格与版本纪律**：`openspec/specs/desktop-archi-api`、`desktop-archi-agent`、`desktop-ipc-type-bindings` 三处的 `categories` 六键表述随本 delta 归档为八键；`packages/desktop/package.json` `version` 按 patch +1（`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列保持全空；模型声明文件逐字不动。

## 风险

- **`properties` ∧ `additionalProperties` 的层界口径（explore 两处表述需实现相位钉死）**：explore §3.2 的适用性表标「两层同判」，§5 又记「值位既有的 `{properties, additionalProperties}` 静默（`properties` 被 `value_type` 丢）：旧 L1 债，本期不动」。本提案按 §2 裁决表落笔——**条目层 fail-closed 拒并存，值位维持既有静默并登记 L1 债**；实现相位若改为值位也拒，须同批改基线 L1 清单与 `schema_test`（存量扫描零命中，代价可控）。
- **explore「bindings 零 diff」与「dto.rs 文档列举随动」两处冲突**：§4.6 记 `bindings.ts` / `bindings.zod.ts` 零 diff，而 §4.4 记 `dto.rs` 的 `categories` 文档列举随动（六 → 八形状）。该文档注释经 specta 进 `bindings.ts` 的 `ArchiInterfaceAsset` 注释，故 `bindings:export` 后有**注释行 diff**（类型形状与 `bindings.zod.ts` 零差异）。实现相位 MUST NOT 为保「零 diff」回退文档列举（文档会失真）。
- **`is_zero_field_object` / `constructible` 反噬**：带 `additionalProperties` 的 object 若仍被认作零字段 object，会为元组结构体生成 `impl Labels { pub fn new() -> Self { Self } }`（`Self` 是构造器函数，编译错）；实现必须与容器 newtype 同批收紧，`rust_test` 钉点。
- **值位既有 18 处 `["array","null"]` + `items`**：适用性表 MUST 按非 `null` 项归一判定，否则存量 18 处会被误拒（存量零回归的硬约束）；实现相位以全仓扫描实测兜底。
- **测试随动面被低估的可能**：`verify_defs条目层允许集组合正例` 现把 `type` + `properties` + `required` + `oneOf` + `x-class` 全塞一条目断言 Ok，会被 union 独占打红（须按形状族拆组）；`schema_test` 的 `{type:"array", items:{…}}` 用例由 Err 翻 Ok；`mod_test` / `dto_test` 六键分布断言翻八键。测试断言细则归 test-design。
- **另案边界（不在本变更射程）**：`pub type` 别名抽取（`Item::Type`）、条目层 `type: "null"` / 数组形态、`Copy` / `Hash`、`#[serde(flatten)]` catch-all、值位 `{properties, additionalProperties}` 静默、L2 债——若后续真实需求触发，须另案并在基线债表先登记再放行。
- **既有基线噪声非本变更引入**：`archi_check` 的 26 条 `undeclaredDependency`、`Backend.Core.Archi` 的 9 条 `apiUndeclared`、`apiEntryMissing` / `docMissing` / `schemaMissing` 与 suppressed 在改动前即在案；本相位拓扑零改动，不顺手补这些历史债。
