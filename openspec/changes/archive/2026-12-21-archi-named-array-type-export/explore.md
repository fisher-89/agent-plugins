# 架构契约面开放具名容器类型（`$defs` 条目层 array / map）

workflow_type: requirement

## 0. 一页结论

- **目标**：在 `*.schema.json` 的 `$defs` 条目层开放**具名容器类型**——`type: "array"`（带 `items`）与
  `type: "object"`（带对象型 `additionalProperties`）。导出仍走既有同名镜像
  `properties.<k>: {"$ref": "#/$defs/<T>"}`，无新语法。
- **Rust 产物**：newtype 元组结构体（`pub struct Tags(pub Vec<String>);`），复用现有 `Shape::Newtype` 臂。
- **TS 产物**：`export type Tags = string[];` / `Record<string, string>`。
- **`categories`**：`def_shape` 增 `array` / `map` 两个类目（六键 → 八键）。
- **附带收紧**：引入**适用性表**（容器 / 成员 / union 键与其同层兄弟形状的约束），把既有的几处
  静默（`type:"string"` + `properties`、`type` + `oneOf` 并存等）一并关掉。

## 1. 背景与现状

| 层 | `type` 值域 | 容器键 |
|---|---|---|
| 条目层 `$defs.<T>` | `object` / `string` / `integer` / `number` / `boolean`（∪ 缺省） | **无**（`items` / `additionalProperties` 被专属文案拒） |
| 值位（字段值 / 参数 / 返回 / union 分支） | 上五值 + `array` + `null` + 数组形态 `[X]` / `[X,"null"]` | `items` / `additionalProperties` 合法 |

- 条目层判死是 2026-12-01 闸变更（`defs-entry-key-closure-gate`）的选择：`type:"array"` 的条目会落进
  空 `properties` 的 struct 分支 → `pub struct Tags;` / `export interface Tags {}`（可编译、零字段的
  静默），且 `categories.object` 多计一笔。当时判死并给出路（「容器写进字段值 / 参数位」）——**不是需求不存在**。
- 两渲染器的值位 array / map 能力**已完整**：`value_type` 的 array / map 分支（含 TS 的 `(T | null)[]`
  括号处理）、`eq_able` 的 array / map 臂（带 `$ref` 环守卫）、`needs_map_import` 的 `BTreeMap` import
  自动补齐。缺的只是「条目级形态」。
- 存量零回归面：全仓 `*.schema.json` **零**条目层 `type:"array"` / 对象型 `additionalProperties`；
  语料金样零处 union 与结构键同对象。

## 2. 最终裁决表

| 点 | 裁决 |
|---|---|
| 范围 | **array 与 map 一起开**（同一「具名容器类型」变更） |
| `items` / 元素位 | array 条目 **`items` 必填**；元素位接受完整 schema 嵌套语法（`$ref` / 可空 / 嵌套容器 / union 分支 / 内联 object…一切值位合法形态） |
| `$ref` alias | 「本地 `$ref` alias 判死」**只约束 `$defs` 里用 `$ref` 复写别处的 reexport 写法**，并非禁止 `$ref`；具名容器是普通本地定义（无 `$ref`），落 `types` 面 |
| nullable | 条目层 `type: "null"` 与数组形态 `["X","null"]` **不松**（nullable 仍只属值位） |
| Rust 产物 | **newtype 元组结构体**（不做 `pub type` 别名） |
| facet | 与标量 newtype 同形：`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面（`Serialize, Deserialize, specta::Type`）；**不出 `Copy` / `Hash` / `Default`** |
| `categories` | 新增 **`array` + `map`** 两键（六 → 八键） |
| `properties` ∧ `additionalProperties` | **禁止并存**（条目层 fail-closed） |
| `type` 必填 | 带容器 / 成员键时 `type` 必填且匹配（`items`⇒`"array"`；`additionalProperties` / `properties` / `required`⇒`"object"`） |
| `string` + `properties` | **拒**（既有的静默丢，一并关掉） |
| `oneOf` / `anyOf` | **独占形状位**：同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties`（两层同判） |

## 3. 契约面设计

### 3.1 条目层判定树（判序固定；闸数仍九道，新增判据都落既有 ⑨ 内）

```
$defs.<T> 逐条目
 ① 嵌套 $defs / $ref 规则（G3：$ref 仅外部透传 = reexport；本地 alias 仍拒）
 ② x-class 骨架 / 成员（type must "object"；x-class + additionalProperties 先命中「与类语义互斥」）
 ③ 封闭词表三判（enum 退役 / 裸 const / 不可 raw 属性名）
 ④ E ：type ∈ {object, string, integer, number, boolean, array} ∪ 缺省
        —— null / 数组形态仍拒
 ⑤ G1：键 ⊆ 条目允许集（原 14 键 + items + additionalProperties，+ 注记切片）
 ⑥ G4：oneOf ∧ anyOf 互斥（既有）
 ⑦ 新 · 适用性：
      union 形状独占 → 容器 / 成员键需配 type → properties ∧ additionalProperties 互斥
 ⑧ G2 值位根 R2–R5 + 新增两根：
      $defs.<T>.items（对象形态）→ visit_value
      $defs.<T>.additionalProperties（对象形态）→ visit_value
```

- 值位侧零新语法：`visit_value` 的下行口（`properties.<f>` / `items` / `additionalProperties` / union 分支）
  早已存在；新根只是把条目层容器的元素位送进同一趟校验——**不挂根 ⇒ 元素位内 `allOf` / 未知键零校验**。
- 导出：`verify_mirror` 闸不变（导出名 = 定义名），`properties.<k>.$ref: "#/$defs/Tags"` 即可。
- `x-class` 与容器结构上互斥：骨架分支先要求 `type:"object"` ∧ 无 `additionalProperties`。
- `verify_degraded_marks` / `collect_nested_refs` 已是全深度扫描，容器元素位内的 `x-common.degraded` /
  `$ref` 天然覆盖，零改动。

### 3.2 适用性表（定稿；⑨ 内统一判据，两层同判）

| 键 | 适用条件（同层兄弟） | 附加形态要求 |
|---|---|---|
| `items` | `type` 必填且 == `"array"` | 必填；值须是 JSON 对象（schema） |
| `additionalProperties` | `type` 必填且 == `"object"` | 值须是 JSON 对象（布尔 `false` 拒） |
| `properties` | `type` 必填且 == `"object"` | 含 `{"type":"string","properties":…}` 拒 |
| `required` | `type` 必填且 == `"object"` | 无 `properties` 时由既有 `required ⊆ properties` 闸拒（不重复） |
| `oneOf` / `anyOf` | **独占形状位**：同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties` | 分支是值位根（R5 既有）；`default` 可并存（封闭枚举缺省）；`oneOf` ∧ `anyOf` 互斥（G4 既有） |

- 反向同判：`type:"array"` 条目带 `properties` / `required` ⇒ 拒（array 无成员位）；`type:"object"` 条目带
  `items` ⇒ 拒（`items` 只属 array 条目）；`properties` ∧ `additionalProperties` ⇒ 拒（二选一）。
- `oneOf` / `anyOf` 独占的理由：三个形状判定（`shape_of` / `ts::type_block` / `def_shape`）与值位的
  `nullable_breakdown` 都**先判 union**，兄弟结构键会被静默丢。
- 值位可空联合不受影响：`{"anyOf": [X, {"type":"null"}]}`（无兄弟结构键）照旧合法。
- **不进表**（沿用既有 L2 债，本期不动）：数值界（`minimum`/`maximum` 非 integer）、`default`/`const`
  在非触发形态。
- **json schema 原生检查不可复用**：官方 draft 2020-12 meta-schema 只校验各关键词自身形状，不做跨关键词
  适用性判断（`{"type":"array","properties":{…}}` 是合法 JSON Schema）；本仓也无 `jsonschema` 类依赖。
  可复用的是「关键词适用性」这一概念本身——在既有 ⑨ 内写成自定义判据（先例：`x-class` 骨架的
  「type 必须 object」、`contract::verify` 的 `required ⊆ properties`）。

### 3.3 导出与分类面

- `$defs` 新增条目 ⇒ 自动落 `types`（`Contract::from_schema` 按 `is_reexport_entry` 二分；容器条目无 `$ref`）。
- `def_shape`（`api/mod.rs`）增两臂，判序：`reexport → class → union → array / map → scalar → object`
  （array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）。
- `ArchiInterfaceAsset.categories` 增 `array` / `map` 两键（字典序自动），`dto.rs` 文档列举随动；
  前端徽章是 `Object.entries(categories)` 泛型渲染，**零前端改动**。

### 3.4 产物样例

```rust
// 字符串数组
/// 标签表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Tags(pub Vec<String>);

// map
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Labels(pub BTreeMap<String, String>);

// 枚举数组（Mode 是既有封闭枚举，逐字不变）
pub struct Modes(pub Vec<Mode>);
```

```ts
export type Tags = string[];
export type Labels = Record<string, string>;
export type Modes = Mode[];
```

## 4. 落点范围（模块级）

### 4.1 契约校验：`crates/core/archi/src/api/schema.rs`

- 允许集常量：`ENTRY_TYPE_VALUES` + `"array"`；`ENTRY_STRUCTURAL_KEYS` + `"items"` + `"additionalProperties"`；
  `VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役。
- 新增判据（落 ⑨，判序 §3.1 ⑦）：适用性表整表 + 并存互斥；`verify_entry_type` 文案更新（值域六值，
  nullable 仍只属值位）。
- `verify_value_positions`：新增 `items` / `additionalProperties` 两个值位根 → `visit_value`；
  `visit_value` 内加同一条 union 独占 / 容器适用性谓词（值位同判）。
- 闸数仍九道；`verify_defs` 其余判序与 `verify_degraded_marks` / `collect_nested_refs` 零改动。

### 4.2 Rust 渲染：`crates/core/archi/src/api/emit/rust.rs`

- `shape_of`：在 union / 标量判定之间加容器分支 → **复用 `Shape::Newtype`**（容器与标量 newtype 的 facets
  完全相同：`Debug, Clone, PartialEq` + 条件 `Eq` + wire=true，`serde_shape` 走 `_` 臂零 `#[serde]`）。
  判据：`type=="array"` ∨ (`type=="object"` ∧ 对象型 `additionalProperties`)。
- `type_block` 的 `Shape::Newtype` 臂：**`scalar_type(object).unwrap_or("String")` 换成
  `value_type(definition, Position::Field, view.common)`**（标量四值结果逐字不变；容器自然出
  `Vec<T>` / `BTreeMap<String, T>`）。不改 ⇒ `scalar_type` 对 array 返回 `None` 落 `"String"` 静默错型。
- 删 `scalar_type`（零消费者后）；`is_unit_object` / `is_zero_field_object` 同步收紧：
  **带 `additionalProperties` 的 object 不是零字段 object**——否则进 `constructible` 产
  `impl Labels { pub fn new() -> Self { Self } }`，对单字段元组结构体是编译错（`Self` 是构造器函数）。
- `needs_map_import`、`eq_able`、`value_type` 零改动。

### 4.3 TS 渲染：`crates/core/archi/src/api/emit/ts.rs`

- `type_block` 在 `interface_block` 之前加容器分支：
  `export type {name} = {value_type(definition, Position::Field, scope)};`（`value_type` / `array_of` 现成）。
- `is_scalar` / `scalar_type` 不动（容器分支绕开）。

### 4.4 分类与 DTO：`crates/core/archi/src/api/mod.rs`、`dto.rs`

- `def_shape` 增 `array` / `map` 两臂（判序见 §3.3）。
- `dto.rs` 的 `ArchiInterfaceAsset.categories` 文档列举随动（六 → 八形状）。

### 4.5 测试随动（`crates/core/archi/src/**/*_test.rs`）

- 新增正例：array / map / 枚举数组条目 → Rust newtype、TS 别名、`def_shape` 类目、`categories` 分布。
- 既有必改断言：
  - `schema_test`：条目层 `type` 值域反例（`"array"` 一条拆成「缺 items 拒 / 带 items 过」）；
    「判序 E 先于 G1」用例的 `{type:"array", items:{…}}` 由 Err 变 Ok；
    「非类条目 `additionalProperties: false` 落条目层没有落点」文案改（仍 Err——布尔不是 schema）；
    **`verify_defs条目层允许集组合正例` 按形状族拆组**（原把 `type`+`properties`+`required`+`oneOf`+
    `x-class`+… 全塞一条目断言 Ok，会被 union 独占打红）；
  - `mod_test`：`def_shape` 六形态用例 → 八形态；
  - `rust_test`：`scalar_type` 字面量计数注释随删；`ts_test`：容器别名正例；
  - `dto_test`：`categories` 六键分布用例。
- 语料金样：只**新增** case（存量零条目层容器 / 零 union 并存 ⇒ 零回归）；重写仅 `DESKTOP_GOLDEN_REWRITE=1`。

### 4.6 规格与生成物

- `openspec/specs/desktop-archi-api/spec.md`：
  - 「关键字集、类型映射与错误面」：关键字表 `array` 行（「只值位」→ 条目层合法）；映射表加「容器 → newtype
    / 类型别名」；`properties.<k>` 三形态不变。
  - 「条目层与值位的键集封闭」：四张集表（条目 `type` 值域 + `array`、条目允许集 + 两键、`VALUE_ONLY_KEYS`
    退役）、E / G1 文案、**新增适用性表要求与 scenario**、已知静默清单（值位并存仍 L1 登记）、
    「明确不做」里的「不给非 `x-class` object 补 map / array 渲染」**反转**。
  - 「类型出生与生成属性策略」：facet 表加「容器 newtype」行；wire 面表加一行。
  - 规格里 `categories` 六键分布表述随动（→ 八键）。
- `openspec/specs/desktop-archi-agent/spec.md`：`categories` 六键分布表述随动。
- 生成物：`api:export` 后 `.i.rs` / `.i.ts` **零 diff**（存量无容器条目、无 union 并存）；`bindings.ts`
  / `bindings.zod.ts` 零 diff（`.i.rs` 类型不进 bindings）。

## 5. 明确不做 / 另案

- `pub type` 别名（B）：`walk_items` 不抽 `syn::Item::Type` ⇒ `.i.rs` 的 `pub type` 不入符号集 ⇒
  `apiMissing` 必报；补抽取器会连带把全仓手写 `pub type`（`BoxTurnFuture` 等）变 external ⇒ `apiUndeclared`
  新债。属另案。
- 条目层 `type: "null"` / 数组形态 `["X","null"]` 的放开。
- `Copy` / `Hash`：`Copy` 对 `Vec`/`BTreeMap` 不可行（E0204）；`Hash` 需新递归谓词且可用性断续
  （`Struct`/`Newtype` 本身不 derive `Hash` ⇒ `Vec<Struct>` 不可 Hash、`Vec<Enum>` 可）——「Eq 即 Hash」
  全量统一属另案。
- `#[serde(flatten)]` catch-all（「具名字段 + 余量映射」并存）：Rust 可行但 TS 无忠实写法（TS2411 /
  交集把具名属性也变索引类型）+ 合成字段进公共面 + 序列化重复键 ⇒ 条目层直接拒并存。
- 值位既有的 `{properties, additionalProperties}` 静默（`properties` 被 `value_type` 丢）：旧 L1 债，本期不动。
- L2 债（数值界非 integer、`default`/`const` 非触发形态）不动。

## 6. 关键理由与调研事实（备查）

- **为何 newtype 而非 `pub type`**：抽取器 `walk_items` 只认 Struct/Trait/Enum/Fn/Impl/Mod（`Item::Type`
  落 `_ => {}`）⇒ 别名不进 external 导出集 ⇒ `apiMissing`；newtype 走 `Item::Struct` + crate 根
  `pub use api_gen::*` 通配升格，`declared_types` 判存在通过。且与标量 newtype 同 `Shape` 臂、同 facet 表。
  serde newtype 对 JSON 天然透明；specta 把 arity-1 元组结构体渲染为裸内层类型（现阶段 `.i.rs` 类型
  不进 bindings，只要求 derive 能编）。
- **为何不出 Copy / Hash**：见 §5；附注 `serde_json::Value` 本体实现 Hash，但 schema `{}` 兜底 `Value`
  的 `eq_able` 为 false（含 `Value` 的 struct 本就不出 `Eq`）。
- **为何拒 `properties` ∧ `additionalProperties`**：§5 的 flatten 分析；map 条目带 `required` 无需新判据——
  `contract::verify` 的 `required ⊆ properties` 闸已拒。
- **两个实现陷阱**：`is_zero_field_object` 会把 map 条目误收进 `constructible`（生成的 `new()` 对
  元组结构体编译错）；新值位根不挂则元素位零校验。
- **存量扫描读数**：`.dev-team` 全部 `*.schema.json` union 与结构键同对象 0 处；corpus golden 0 处；
  测试唯一命中是那条「允许集组合正例」；真实契约 `properties` 无 `type` 0 处、`items` 非 array 18 处
  全是可空数组 `["array","null"]`（值位合法，适用性表按「非 null 项」判定即可，不误伤）。
- **原闸变更背景**：`openspec/changes/archive/2026-12-01-defs-entry-key-closure-gate/explore.md`
  （乙 / 裁决 E）记录了当时判死 `type:"array"` 的推理与「存量零条目层 array」的读数。
