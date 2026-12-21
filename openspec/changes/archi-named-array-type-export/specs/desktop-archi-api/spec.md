# desktop-archi-api（delta）

> 基线：`openspec/specs/desktop-archi-api/spec.md`。**本变更**：ADDED ×1（具名容器类型：`$defs` 条目层 array / map 与结构键适用性）+ MODIFIED ×5（关键字集、类型映射与错误面 / 接口定义文件的装载校验与写闸 / 类型的构造入口与静态方法 / 类型出生与生成属性策略 / 条目层与值位的键集封闭）。归档时 ADDED 原样并入基线、MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## ADDED Requirements

### Requirement: 具名容器类型（`$defs` 条目层 array / map）与结构键适用性

`$defs` 条目层 SHALL 开放**具名容器类型**两形态：`type: "array"`（带 `items`）与 `type: "object"`（带**对象型** `additionalProperties`）。导出仍走既有同名镜像 `properties.<k>: { "$ref": "#/$defs/<T>" }`（无新语法、无新落点、无新 `x-` 键）；容器条目无 `$ref`，按 `is_reexport_entry` 二分自动落 `types` 面（`Contract::from_schema` 零改动）。「本地 `$ref` alias 判死」只约束 `$defs` 里用 `$ref` 复写别处的 reexport 写法——具名容器是普通本地定义（无 `$ref`），不冲突。

- **条目层两形态（本变更唯一新增的形状）**：
  - `array` 条目：`type: "array"` ∧ `items` **必填** ∧ `items` 的值须是 JSON 对象（schema）；元素位接受完整值位语法嵌套（`$ref` / 可空 / 嵌套容器 / union 分支 / 内联 object…）。条目层 `type: "null"` 与数组形态 `["X", "null"]` **不松**（nullable 仍只属值位）。
  - `map` 条目：`type: "object"` ∧ 对象型 `additionalProperties`（**布尔 `false` 拒**：不是 schema）；`properties` ∧ `additionalProperties` **禁止并存**（条目层 fail-closed）。
- **适用性表（⑨ 内统一判据，条目层与值位同判；同层兄弟约束）**：

| 键 | 适用条件（同层兄弟） | 附加形态要求 |
|---|---|---|
| `items` | `type` 必填且 == `"array"` | 必填（条目层 `array` 条目）；值须是 JSON 对象（schema） |
| `additionalProperties` | `type` 必填且 == `"object"` | 值须是 JSON 对象（布尔 `false` 拒） |
| `properties` | `type` 必填且 == `"object"` | 含 `{"type":"string","properties":…}` 拒（既有静默丢一并关掉） |
| `required` | `type` 必填且 == `"object"` | 无 `properties` 时由既有 `required ⊆ properties` 闸拒（不重复判） |
| `oneOf` / `anyOf` | **独占形状位**：同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties` | 分支是值位根（R5 既有）；`default` 可并存（封闭枚举缺省）；`oneOf` ∧ `anyOf` 互斥（G4 既有） |

- **反向同判**：`type: "array"` 条目带 `properties` / `required` ⇒ 拒（array 无成员位）；`type: "object"` 条目带 `items` ⇒ 拒（`items` 只属 array 条目）；条目层 `properties` ∧ `additionalProperties` ⇒ 拒（二选一）。`type` 必填且匹配：带容器 / 成员键时 `type` 缺省或错配即拒（`items` ⇒ `"array"`；`additionalProperties` / `properties` / `required` ⇒ `"object"`）。值位 `type` 的数组形态按非 `null` 项归一后判适用性（既有 18 处可空数组不误伤）。
- **union 独占的理由**：三个形状判定（`shape_of` / `ts::type_block` / `def_shape`）与值位的 `nullable_breakdown` 都**先判 union**，兄弟结构键会被静默丢。值位可空联合不受影响：`{"anyOf": [X, {"type":"null"}]}`（无兄弟结构键）照旧合法。
- **条目层键集与值位根**：条目层允许集新增 `items` / `additionalProperties` 两键（`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役）；值位新增两个枚举根——`$defs.<T>.items`（对象形态）→ `visit_value`、`$defs.<T>.additionalProperties`（对象形态）→ `visit_value`（不挂根 ⇒ 元素位内 `allOf` / 未知键零校验）。`visit_value` 内加同一条 union 独占 / 容器适用性谓词（值位同判）。判据落既有 ⑨，判序：键集 / 值域（E → G1）→ G4 → 适用性 → G2 值位根；**闸数仍九道**（MUST NOT 新增第十道）。
- **`x-class` 与容器结构上互斥**：`x-class` 骨架分支仍先要求 `type: "object"` ∧ 无 `additionalProperties`（`x-class` + `additionalProperties` 仍命中「与类语义互斥」文案）；`x-class` + `items` 由 `x-class` 骨架的「必须是 object」拒。
- **渲染产物（容器 newtype）**：
  - Rust：newtype 元组结构体（`pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);`），复用既有 `Shape::Newtype` 臂；facet 与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面 `Serialize, Deserialize, specta::Type`；**不出 `Copy` / `Hash` / `Default`**）。`scalar_type` 退役（`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`，标量四值结果逐字不变；容器自然出 `Vec<T>` / `BTreeMap<String, T>`）；`is_unit_object` / `is_zero_field_object` 收紧——带 `additionalProperties` 的 object 不是零字段 object（否则 `constructible` 对元组结构体生成 `new()` 编译错）；`needs_map_import` / `eq_able` / `value_type` 零改动。
  - TS：`export type Tags = string[];` / `export type Labels = Record<string, string>;`（`type_block` 的容器分支走既有 `value_type` / `array_of`，置于 `interface_block` 之前；`is_scalar` / `scalar_type` 不动）。
- **分类面**：`def_shape` 增 `array` / `map` 两臂，判序 `reexport → class → union → array / map → scalar → object`（array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）；`ArchiInterfaceAsset.categories` 六键 → **八键**（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`；零值键可省可留，字典序）；`dto.rs` 的 `categories` 文档列举随动；前端徽章 `Object.entries(categories)` 泛型渲染、**零前端改动**。
- **渲染器全深度扫描零改动**：`verify_degraded_marks` / `collect_nested_refs` 已全深度，容器元素位内的 `x-common.degraded` / `$ref` 天然覆盖。
- **存量零回归**：全仓 `*.schema.json` 零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象；语料金样同；`api:export` 后 `.i.rs` / `.i.ts` 零 diff；`bindings.ts` / `bindings.zod.ts` **类型形状**零 diff（`dto.rs` 文档列举随动只影响 `bindings.ts` 的文档注释行）。
- **明确不做（本变更）**：`pub type` 别名（`walk_items` 不抽 `syn::Item::Type` ⇒ `.i.rs` 的 `pub type` 不入符号集 ⇒ `apiMissing`；属另案）；条目层 `type: "null"` / 数组形态 `["X","null"]` 的放开；`Copy` / `Hash`（`Copy` 对 `Vec` / `BTreeMap` 不可行；`Hash` 需新递归谓词且可用性断续——`Struct` / `Newtype` 本身不 derive `Hash`，属另案）；`#[serde(flatten)]` catch-all（Rust 可行但 TS 无忠实写法，条目层直接拒并存）；值位既有的 `{properties, additionalProperties}` 静默（旧 L1 债，本期不动）；L2 债（数值界非 integer、`default` / `const` 非触发形态）不动。

#### Scenario: 三形态容器条目各出两种语言产物

- **WHEN** 分别写 `$defs.Tags = {"type":"array","items":{"type":"string"}}`、`$defs.Labels = {"type":"object","additionalProperties":{"type":"string"}}`、`$defs.Modes = {"type":"array","items":{"$ref":"#/$defs/Mode"}}`（`Mode` 为既有封闭枚举）并在 `properties` 各写同名镜像 `$ref`，重生成
- **THEN** `.i.rs` 依次出 `pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);` / `pub struct Modes(pub Vec<Mode>);`，三者的 `derive` 与 wire 面与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + `Serialize, Deserialize, specta::Type`，零 `Copy` / `Hash` / `Default`）；`.i.ts` 依次出 `export type Tags = string[];` / `export type Labels = Record<string, string>;` / `export type Modes = Mode[];`；三者各记 `categories` 的 `array` / `map` / `array` 一笔，且 `types` 数组含它们

#### Scenario: 适用性表正反例（条目层）

- **WHEN** 分别写 `{"$defs":{"T":{"type":"array","items":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"array"}}}`（缺 `items`）、`{"$defs":{"T":{"items":{"type":"string"}}}}`（缺 `type`）、`{"$defs":{"T":{"type":"object","additionalProperties":false}}}`、`{"$defs":{"T":{"type":"object","properties":{"a":{"type":"string"}},"additionalProperties":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"string","properties":{"a":{"type":"string"}}}}}`、`{"$defs":{"T":{"type":"array","properties":{"a":{"type":"string"}}}}}`、`{"$defs":{"T":{"type":"object","items":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"object","oneOf":[{"const":"a"}]}}}`
- **THEN** 第一条通过；其余八条均 `ApiError`，文案各点名 `$defs.T.<键>` 与一条可执行出路（缺 `items` / `type` 缺失或错配 / `additionalProperties` 值非对象 / `properties` ∧ `additionalProperties` 互斥 / `type` 与成员键不符 / union 独占形状位）

#### Scenario: union 独占形状位两层同判

- **WHEN** 分别写条目层 `{"oneOf":[{"const":"a"}],"type":"object"}`、值位 `{"oneOf":[{"const":"a"}],"description":"…"}`（合法对照）、值位 `{"anyOf":[{"type":"string"},{"type":"null"}],"items":{"type":"string"}}`、条目层 `{"oneOf":[{"const":"a"},{"const":"b"}],"default":"a"}`（合法对照）
- **THEN** 第一条与第三条 `ApiError`（文案点名 union 与并存的兄弟结构键、出路「只留一个形状」）；第二 / 第四条通过（`description` / `default` 可与 union 并存）；值位可空联合 `{"anyOf":[X,{"type":"null"}]}` 照旧合法

#### Scenario: 容器元素位挂进值位校验

- **WHEN** 分别把 `allOf` 写进 `$defs.T.items` 内、`$defs.T.additionalProperties` 内、以及两层嵌套 `$defs.T.items.properties.a.allOf`
- **THEN** 三次均 `ApiError` 且 pointer 逐处点名（两个新值位根已挂）；合法元素位（`$ref` / 可空 `["string","null"]` / 嵌套 array / 内联 object…）通过；元素位内 `x-common.degraded` 照旧被全深度标记扫描计入

#### Scenario: `x-class` 与容器结构互斥

- **WHEN** 分别写 `{"type":"object","x-class":true,"additionalProperties":{"type":"string"}}`、`{"type":"array","x-class":true,"items":{"type":"string"}}`
- **THEN** 两者均 `ApiError`（前者命中「与类语义互斥」文案、后者命中 `x-class` 骨架「必须是 object」的文案），均不落适用性表族；错误不抵达渲染期

#### Scenario: 存量零回归与生成物零 diff

- **WHEN** 对在盘全部 `<叶段>.schema.json` 与 `archi/tests/corpus/**` 的 schema 逐份跑 `validate_schema`，再跑 `api:export`
- **THEN** 全 `Ok`（存量零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象）；`.i.rs` / `.i.ts` 零 diff；`bindings.ts` / `bindings.zod.ts` 类型形状零 diff（仅 `ArchiInterfaceAsset` 的文档注释行随 `dto.rs` 文档列举改八形状）

## MODIFIED Requirements

### Requirement: 关键字集、类型映射与错误面

接口定义 SHALL 只用标准 JSON Schema 关键字加**五个**扩展构造（`x-` 面封闭，MUST NOT 自造新的 `x-` 前缀键）：

| 关键字 | 语义 | 生成 |
|---|---|---|
| `object` / `const` / `default` / `oneOf` / `array` / `minimum` / `maximum` / `$ref` | 标准关键字（`enum` **已退役**，见本条末；`array` 与对象型 `additionalProperties` 在条目层与值位同为合法形态——条目层即**具名容器类型**，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」） | 见映射表 |
| `x-class` | 声明为类：`properties` 可含方法（`x-function`）与数据字段（其余值形态）；MUST 带 `type: "object"`、MUST NOT 带 `additionalProperties`；`required` 只允许列数据字段。顶层内联与 `$defs` 两处同一形状；公共 / 内部只由 `properties` 导出面决定（只约束关系面；元素内部代码面全公开） | `pub struct`（`pub(crate)` 字段；**零 inherent 访问器**——对外读面由 schema 显式 `&self` 方法承担）+ `trait <C>Protocol`（构造 / 静态 / 方法；impl 手写；实例方法接收器由 `x-function.mutates` 决定）/ `export interface <C>`（数据字段**可变、零 `readonly`**：schema 属性即全公开）+ `export interface <C>Constructor`（**仅当有构造 / 静态时产出**；`x-constructor` 缺省而有 `x-static` 时补隐式零参 `new (): <C>`；**`properties` 完全为空时零实例 interface**，`new` 与指向本类型的 `$ref` 一律落 `unknown`；不产值声明） |
| `x-function` | 函数签名：`params` / `returns` / `async` / `owner` / `description` / `mutates`（只许 class 实例方法；§「接收者变异标记」）。模块级 `properties.<k>` 的值 = function 导出；class 条目内 = 方法 / `x-constructor` / `x-static` | 模块 function：`pub type <F> = fn(…) -> …;`（PascalCase 伴生类型别名，`pub`）+ 签名见证 `const _: <F> = super::<f>;` + 手写 `pub fn` / `.i.ts` 类型别名 `<F>`；class 成员：生成 `<C>Protocol` trait（`mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`），手写 `impl` |
| `x-common` | 自由注记（`unit` / `note` / `since` / `owner` / `tag`）+ `degraded`（取值受封闭四值词表校验） | 不变换 |
| `x-constructor` | **仅 `x-class` 条目**：规范构造入口，单个对象 `{ "x-function": { "params": [ … ] } }`，名字固定 `new`，`returns` 禁止 | trait body `fn new(…) -> <C>` / `<C>Constructor` 的 `new (…)` |
| `x-static` | **仅 `x-class` 条目**：「名字 → `{ "x-function": { … } }`」类型级静态方法表，名字非 `new` 且并入方法名族，返回本类型即工厂 | trait body `fn <名>(…) -> R` / `<C>Constructor` 的 `<名> (…)` |

- **`x-function` 的落点 SHALL 封闭四处**：`properties.<k>.x-function`（模块操作）、`$defs.<T>.properties.<k>.x-function`（函数指针字段）、`$defs.<T>.x-constructor.x-function`（构造入口）与 `$defs.<T>.x-static.<名>.x-function`（静态方法，后两处只在 `x-class` 条目内可达）；其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层、`x-function` 自身子树）即 `ApiError` 并点名 JSON pointer。位置类错误的正确处置是**搬位置**，不是在渲染期兜底。
- **类成员按形状二分**：`$defs.<T>.properties.<k>` 带 `x-function` 即方法，否则即数据字段；字段值形态沿用对象字段的 `value_type` 空间（标量 / 数组 / `$ref` / 可空 / union；内联 object 的既有退化不变）。内联 object 在**值位**是协议内合法形态（匿名 struct：`properties` + `required` 表达字段与可选性），产物补齐属后续变更——登记在「条目层与值位的键集封闭」的已知静默清单 L1。
- **`properties.<k>` 的形态 SHALL 封闭三种**：`{ "x-function": { … } }`、`{ "$ref": "#/$defs/<名>" }`（且 `<名> ∈ $defs`）或 `{ "$ref": "<相对前缀><叶段>.schema.json#/properties/<op>" }`（同 crate 子元素 schema 的 **op reexport 指针**：fragment 固定 `#/properties/<op>`、`<op>` 过 `is_identifier`；别名键撞构造器名即写闸 `ApiError`，见「op reexport 契约词汇与生成物投影」）。其余形态（内联 `object` / 数组 / `oneOf` / 裸 `type`，以及 fragment 不是 `#/properties/<op>` 的 `$ref`）即 `ApiError`——内联 object 会经 `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`（编译通过、类型全丢），这是本闸存在的唯一理由。「想复用类型就放进 `$defs`，想声明操作就用 `x-function`，想以别名再导出子元素 op 就用 op 指针」。
- **`x-function` 内层是自由形状**：闸只判外层形态，MUST NOT 对 `x-function` 内层（`async` / `description` / `mutates` / 将来可能有的 `deprecated`）做未知键校验（`x-constructor` 的 `returns` / `async` 例外已由「类型的构造入口与静态方法」定形，`mutates` 的落点 / 值位由「接收者变异标记」定形，均属**语义**约束而非未知键闸）。值位封闭的遍历器 MUST 按此分流：签名内层不是 schema，只有 `params[].schema` 与 `returns` 是值位根。
- **op 的散文说明 SHALL 落在 `x-function.description`**：写**调用方要知道的语义**（它做什么 / 边界在哪 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名（签名就在同一处，复述是第二事实源）。`Contract::from_schema` 装配 `ContractOp.signature` 时 SHALL **解包** `x-function` 并**丢弃** `description`（`emit` 只读 `params` / `returns` / `owner`，渲染无关字段不进 emit 输入）。op reexport 键没有 `x-function`——其 `ContractOp.signature` 恒为 `{}`、`reexport` 位记目标（见「op reexport 契约词汇与生成物投影」）。
- **`$defs.<T>.description` 承载类型语义**，并 SHALL 进 `.i.rs` 的类型级注释（字段位与 `oneOf` 分支位同款；语义规则见「类型出生与生成属性策略」）；`$comment` 只承载**写者纪律**（人读、不生成），MUST NOT 被任何判据读取。
- **注解载体三选封闭**：`description`（进 `.i.*` 文档注释的语义：类型 / 字段 / 变体三处；TS 侧的逐值注释本变更留白）/ `$comment`（只在源文件）/ `x-*`（只在本表**五项**内）。JSONC 行注释 MUST NOT 采纳（解析器多一份真相）。`title` / `examples` 是**标准注记键**（不携带断言、可有零消费者）：它们进两张允许集的注记子集、可与透传的 `$ref` 并存，但 MUST NOT 被当作文档注释的第四类载体。
- **封闭词表 MUST 用 `oneOf: [{const, description}]` 表达**：`$defs` 条目顶层的 `enum` 数组已退役（装载期 `ApiError`，见「接口定义文件的装载校验与写闸」⑨）；`const` 只在 `oneOf` / `anyOf` 分支内合法且 MUST 是标量。退役理由：同一语义两种写法就是第二份真相，且两条路今天各缺一半（`enum` 数组没有逐值语义落点、`oneOf` + `const` 在 Rust 侧落 `Variant0` 兜底）。`oneOf` 与 `anyOf` MUST NOT 并存（两层同判，见「条目层与值位的键集封闭」G4）：两键并存时条目层优先 `oneOf`、值位优先 `anyOf`，同一份 schema 在两处含义不同。
- 映射表（`object` → `struct` / `interface`；`oneOf` / `anyOf` 的**全 `const` 分支** → Rust `enum`（unit variant + 逐变体 `///`）/ TS 字面量联合、**带负载分支** → 带负载 `enum` / union；`x-class` → `pub struct`（`pub(crate)` 字段，零 inherent 访问器）+ `pub trait <C>Protocol`（实例方法 `mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`）/ `export interface <C>` + `<C>Constructor`（仅当有构造 / 静态时；数据字段为**可变**属性，零 `readonly`）；`x-constructor` / `x-static` → trait body 的 `fn new(…) -> <C>` / `fn <名>(…) -> R` 与 `<C>Constructor` 的同名成员（无值声明；语义定义归「类型的构造入口与静态方法」，写法属生成器决策）；标量 → newtype / 别名；**具名容器（条目层 `array` / `map`）→ Rust newtype 元组结构体（`Vec<T>` / `BTreeMap<String, T>`）/ TS 类型别名（`T[]` / `Record<string, T>`）**；非 `required` 字段 → `Option<T>` / `{field}?: T`；显式 null 三分支 → `Option<T>` / `T | null`；`x-function` → `pub type <F>` + 见证 + `pub fn` / `export type <F>` + `(…) => R`；错误面 `Outcome` 信封 → `Result<T, String>` / union 或 `Promise` reject）与两条位置分派纪律 SHALL 逐条不变（`enum` 行的退役见上一条）。
- **可选与可空两轴、纯 null 档**、**数组元素位可空加括号**、**标量必 newtype 不 trait**、**构造器名 MUST NOT 作模块 op**（模块级 `properties` 键出现 `new` / `default` / `from_*` / `build` / `with_*` / `empty` / `never` / `open` 即 `apiConstructorDeclared`；**类型级构造改走 `$defs.<T>.x-constructor`**，`$defs` 条目的 `properties.new` 同样被拒但与模块面判据分立；op reexport 的**别名键**同受此禁——`is_constructor(别名)` ⇒ 写闸 `ApiError` 专用文案、点名叫法与出路，不落 `apiConstructorDeclared`；目标 op 自身是构造器名不新增规则，由子侧 `apiConstructorDeclared` 兜住）、**枚举列举由函数承担**、**泛型不支持**、**TS 侧不做品牌类型**、**`common.json` 只承载映射规则** —— 除「构造器」一条按上述改写外，其余各条逐字沿用。
- **两道人字闸（改写落点，判据内容不变）**：① **装载期**（`validate_schema` 同一实现）**七族名字**——`properties` 键 / `$defs` 键 / 透传键 / `x-function.params[].name` / `$defs` 条目的第一层 `properties` 键 / `x-function.owner` / `$ref` 末段名——MUST 是 ASCII 标识符 `[A-Za-z_][A-Za-z0-9_]*`，不成立即 `ApiError` 并点名族别与 pointer（`x-constructor` 的名字固定 `new`、不设槽位；`x-static` 的键并入「方法名」族，族别数仍七）；同趟遍历另判 `x-function` 落点、`required ⊆ properties` 与 `x-class` 的骨架判据（`type` / 无 `additionalProperties` / `required` 只列数据字段；见「类型的构造入口与静态方法」）。② **渲染期**一切来自契约的字符串字面量与注释 MUST 经该语言单点转义；`emit` 内零标识符判据、两侧 `value_type` 零 `x-function` 分支是它的机械判据。
- **四条明确不做**逐字沿用（`x-interface` / `x-nominal` / `x-singleSource` 独立构造、自造协议记法、L/S 双层锁、Zod 作通用载体）。

#### Scenario: 内联 object 在写闸即被拒

- **WHEN** `write` 落一份把 `properties.send` 写成 `{"type": "object", "properties": {...}}` 的 schema
- **THEN** `Err` 零落盘，文案给出二选一形态与「想复用类型就放进 `$defs`」的出路；该内联形态 MUST NOT 抵达 `emit`（否则 TS 侧静默退化为 `Record<string, unknown>`）

#### Scenario: 函数指针字段与模块操作可辨

- **WHEN** schema 同时含 `properties.parse` 的 `x-function` 与 `$defs.Widget.properties.parse` 的 `x-function`
- **THEN** 两处落点均合法（封闭四处中的前两处）；前者生成为模块级 `pub fn`，后者生成为 `pub parse: fn(&str) -> …` 字段，互不吞并

#### Scenario: `x-function.description` 进契约但不进 emit

- **WHEN** 某 op 的 `x-function` 带 `description` 与 `returns`，装载后取 `ContractOp.signature`
- **THEN** `signature` 恰为解包后的 `{params, returns, owner?}`（`description` 已丢弃）；`.i.rs` 的签名见证与不带 `description` 时逐字节相同

#### Scenario: `x-class` 的字段与方法并存

- **WHEN** 写 `{"$defs":{"Store":{"type":"object","x-class":true,"properties":{"count":{"type":"integer"},"open":{"x-function":{"returns":{"type":"boolean"}}}},"required":["count"]}}}`
- **THEN** `verify_defs` 通过；`.i.ts` 出 `count: number;` 与 `open: () => boolean;`；`.i.rs` 出 struct 字段 `pub(crate) count: i64` 与 trait 方法 `fn open(&self) -> bool;`（零 inherent 访问器）；去掉 `required` 后字段两侧变可选（`count?: number;` / `Option<i64>`）

#### Scenario: `required` 列方法即错

- **WHEN** `x-class` 条目的 `required` 列出 `properties.open`（`open` 带 `x-function`）
- **THEN** `ApiError`，文案点名 `$defs.Store.required[0]` 与 `open`，并给出「`required` 只列数据字段」的出路

#### Scenario: 自造 `x-` 键被拒

- **WHEN** schema 顶层出现 `x-note` / `x-owner` 一类新前缀键，或 `properties.<k>` 出现 `x-deprecated`
- **THEN** 前者触发「零未知顶层键」`ApiError`（文案列封闭六项与 `x-` 面五项）；后者触发形态白名单 `ApiError`（`properties.<k>` 只允许 `x-function` 或 `$ref`）；`$defs` 条目层出现表外前缀键另由键集封闭拒收（点名条目与键）

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** schema 的**模块级** `properties` 出现键 `new`（带 `x-function`）
- **THEN** 报 `apiConstructorDeclared` 并点名该 op；删掉该键后模块级不再出现 `new()`，构造入口改由 `$defs.<T>.x-constructor` 声明（零字段 object 条目仍自动产 `new()`）

#### Scenario: op reexport 别名撞构造器名由写闸拒收

- **WHEN** 分别把 `properties.open` / `properties.with_validate` 写成外部 op 指针（目标 op 合法），再把 `properties.ask_validate` 写成同样形态
- **THEN** 前两者写闸 `ApiError` 且零落盘，文案点名别名与出路（「模块级 op 别名 MUST NOT 用构造器名；构造入口写 `$defs.<T>.x-constructor` / `x-static`；别名改叫 `ask_validate` 一类」），**不**落 `apiConstructorDeclared`（装载期结构上收不到）；后者 `Ok` 落盘并在响应追加「接口已校验」

#### Scenario: 封闭词表的两种写法只有一种合法

- **WHEN** 分别写 `{"$defs": {"Mode": {"enum": ["a", "b"]}}}` 与 `{"$defs": {"Mode": {"oneOf": [{"const": "a", "description": "甲"}, {"const": "b"}]}, "properties": {"Mode": {"$ref": "#/$defs/Mode"}}}}`
- **THEN** 前者 `ApiError`（文案点名 `$defs.Mode.enum` 与 `oneOf` + `const` 的出路）；后者写闸通过，`.i.rs` 出两个 unit variant（首个带 `/// 甲`）、`.i.ts` 出 `export type Mode = 'a' | 'b';`

### Requirement: 接口定义文件的装载校验与写闸（零第二份校验）

接口定义文件的合法性与「接口已校验」SHALL 由**同一个函数**（`validate_schema(fqn, text) -> Result<Contract, ApiError>`）判定，两处消费只差错误映射：

```text
① 文本层：重复键扫描（serde_json 会把重复键折叠成「后者胜」，手写「同名两处定义」会静默）
② JSON 可解析
③ identity：$id == "<FQN>.schema.json" / title == <FQN> / 落点（分层目录段 + 叶段主干）反查 == <FQN>
④ 键空间：properties 的 function 键 ∩ $defs 键 = ∅；顶层内联 class 与 $defs 同名拒收
⑤ 形态白名单：properties.<k> 只允许 {x-function: …}、{x-class: true, …}、{$ref: "#/$defs/<名>"}（<名> ∈ $defs）
   或外部 op 指针 {$ref: "<相对前缀><叶段>.schema.json#/properties/<op>"}
   （<op> 过 is_identifier；别名键撞构造器名即 ApiError，专用文案）
⑥ 导出一致：properties.<k> 的本地 $ref 必须指向 $defs.<k>（同名导出；$defs 键不必全部导出）；
   外部 op 指针不适用本条（目标类别判归 apiRefMissing）
⑦ $ref 前缀：跨元素串逐字等于 ref_relative(本FQN, 目标FQN)（op 指针的文件部分同判）
⑧ 零未知顶层键：$schema / $id / title / $comment / $defs / properties 之外一律拒；
   $id / title / properties 三键 MUST 在场（$defs 可省略）
⑨ 复用三闸：七族名字 ASCII（含 x-static 名）/ x-function 落点封闭四处 / required ⊆ properties
   + $defs 的 x-class 骨架判据（type: "object" / 无 additionalProperties /
     required 只列数据字段 / 预留名不撞），判序即错误面
   + $defs 条目顶层的封闭词表形态（enum 数组拒收 / 裸 const 拒收 / 不可 raw 的键名拒收）
   + 条目层与值位的键集封闭（G1 条目层键集 / E 条目层 type 值域 / G2 值位键集与 type 值域 /
     G3 $ref 条目谓词与本地 alias 判死 / G4 oneOf 与 anyOf 不并存）
   + 结构键适用性（items / additionalProperties / properties / required 与 type 匹配、
     条目层 properties ∧ additionalProperties 互斥、oneOf / anyOf 独占形状位；两层同判，
     判据定义归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）
```

- **装载消费**：`load_contracts` 读盘后调本函数，失败 ⇒ `ApiError` **停摆**（MUST NOT 产半真报告、MUST NOT 跳过该元素继续）。
- **语法错与语义错可辨**：`validate_schema` 的 ② JSON 可解析失败 SHALL 归 `ApiError::Syntax`（文案形态「`{file}: 不是合法 JSON：{error}——按上文行列修掉该处语法错误后重新写入`」）；① 重复键与 ③–⑨ 其余闸的失败 SHALL 归 `ApiError::Contract`。`ApiError` 封闭四值（`Io` / `Contract` / `Element` / `Syntax`）。写闸与 `api_check` / `workspace_render` 仍把 `Syntax` 当 `Err` 返回（写闸零落盘）；`drift::check` 将 `Syntax` 映射为 `CheckError::Syntax`（门禁面转失败结论，见 desktop-archi-gate），其余映射 `CheckError::Config`。
- **写闸消费**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时先调本函数，失败 ⇒ `Err` 且**零落盘**；成功 ⇒ 落盘并在响应追加「接口已校验」一行。路径判定以 sandbox 后的绝对路径落在 `<root>/<archi_models_rel_dir>/` 之下为准（目录前缀经 `foundation::layout` 派生，MUST NOT 行内字面量）；非该路径原样落盘、零校验。
- **文件级自洽，零跨元素**：本函数 MUST 只吃「本文件 + 本 FQN」。跨元素的一切（`$ref` 目标是否在模型内 / 是否与引用方同 crate 且非祖先 / 目标是否 `api = none` / 目标文件在不在盘 / **`x-class` 是否真有构造通路**）仍归 `apiRefMissing` 既有判据面或后续 change——写闸做它就变成第二份判据。唯一例外是 ⑦ 的**前缀**：它只需两个 FQN 做纯计算，故留在写闸。op 指针的 `$ref` 同理：写闸只判 fragment 形态（`#/properties/<op>` + `<op>` 过 `is_identifier`）与构造器名别名，目标是否存在 / 类别是否 Function 归判据面。
- **`x-class` 分支的判序固定**：`type: "object"` → 无 `additionalProperties` → `required` 只列数据字段 → `properties` 成员（方法 / 数据字段）→ 预留名（`new` 与 `x-static` 重名）——「你不是 object」比「required 列了方法」更根本、「你是字典」比「required 列了方法」更根本；判序即错误面，MUST NOT 调换，也 MUST NOT 让新判据遮蔽既有五条 `$defs` 规则（嵌套 `$defs` / `$ref` 形态 / 重复键等仍在外层先命中）。
- **封闭词表形态三判**：① `$defs` **条目顶层**带 `enum` ⇒ `ApiError`，文案点名 `$defs.<T>.enum` 并给可执行出路（`"oneOf": [{"const": "<值>", "description": "<语义>"}, …]`）；② 条目顶层带裸 `const` ⇒ `ApiError`（`const` 只允许在 `oneOf` / `anyOf` 分支内，且 MUST 是标量）；③ 条目第一层 `properties` 的键 ∈ `{self, Self, super, crate}` ⇒ `ApiError`（目标语言无法为这些词提供 raw identifier，机械派生不成立），出路「改名」。三判都排在既有五条 `$defs` 规则与 `x-class` 分支**之后**、降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。
- **键集封闭四子闸（本变更新增，同落 ⑨）**：G1（条目层键集）/ E（条目层 `type` 值域）/ G2（值位键集与 `type` 值域）/ G3（`$ref` 条目谓词与本地 alias 判死）与 G4（`oneOf` 与 `anyOf` 不并存）的判据内容、两张允许集与两张 `type` 值域、值位根枚举与四个下行口，定义归「条目层与值位的键集封闭」；本条只钉两件事——**它们是 ⑨ 的一部分（闸数仍九道）**，且**判序落在封闭词表三判之后、`verify_class_key_positions` 与降级词表之前**。四子闸的错误文案 SHALL 点名 pointer + 族别 + 一条可执行出路，MUST NOT 只写「非法」。结构键适用性同属 ⑨（判据内容归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」），紧随 G1 / E / G4 之后、G2 值位根之前，闸数仍九道。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中上条 `x-class` 分支（文案「与类语义互斥」）；非 `x-class` 的**对象型** `additionalProperties` 在本变更后合法（具名 map 条目），**布尔** `false` 由适用性表拒（文案「值须是 JSON 对象」）——两族文案 MUST NOT 合并。
- **已知静默清单（债表）**：四子闸落地后仍静默的形态登记在「条目层与值位的键集封闭」的清单里（L1 允许但无产物 / L2 键-形态组合），新增静默 MUST 先登记再放行；本闸 MUST NOT 用「渲染期兜底」代替登记。
- **闸数不变**：上一版九道闸的**条数**逐字不变（新规则落 ⑨ 的 `$defs` / 值位校验内），MUST NOT 为封闭词表形态或键集封闭新增第十道闸。
- **错误面**：`Err` 的第一行自足（含文件 + 期望值 + 一条出路），MUST NOT 只写「非法」。`edit` 校验的是**替换后的正文**（不是替换前的旧文）。
- **零第二份实现**：MUST NOT 在 `write` / `edit` 侧另写一份 JSON 校验、MUST NOT 在装载侧再写一份；两处 MUST 调同一函数。渲染期 MUST NOT 重复判 `enum` / `const` / 键集 / `type` 值域的合法性（渲染器结构上收不到——写闸已拒），也 MUST NOT 为被拒形态补分支。

#### Scenario: 三类坏输入各一条 Err 且零落盘

- **WHEN** 分别以「截断的 JSON」「`$id` 与文件名不符」「`T` 同时作 op 键与 `$defs` 键」调 `write` 落 schema
- **THEN** 三次均 `Err`（文案分别点名解析位置、期望 `$id`、冲突键与两个键空间），盘上字节零变化（新建文件不产生、既有文件不被截断）

#### Scenario: 键集封闭在写闸零落盘

- **WHEN** 分别以「条目层带 `allOf`」「值位 `params[].schema` 带 `pattern`」「条目层 `type: "array"` 缺 `items`」「本地别名 `$ref: "#/$defs/A"`」调 `write` 落 schema
- **THEN** 四次均 `Err` 且零落盘（新建文件不产生、既有文件逐字节不变），文案分别点名 `$defs.<T>.allOf` / 值位 pointer / `$defs.<T>.items`（适用性表：`type: "array"` 必带 `items`）/ 本地 `$ref` 并各给一条出路；把第三例补成 `{"type":"array","items":{"type":"string"}}` 即落盘成功（条目层具名 array 条目）

#### Scenario: 同源保证坏 schema 上不了盘

- **WHEN** 把写闸放行的合法 schema 手工改成坏 schema（绕过 `write`，例如给条目加 `patternProperties`）后跑 `archi_drift`
- **THEN** 检查以 `ApiError` 停摆（文案与写闸共用同一判据、同一措辞族）；MUST NOT 产出「该元素跳过」的半真报告

#### Scenario: 非 schema 路径零校验

- **WHEN** 以 `write` 落一份普通 `*.ts` 或 `*.md`，内容含坏 JSON
- **THEN** 原样落盘、零校验、零「接口已校验」行（写闸射程只有 `<archi_models_dir>/**/<叶段>.schema.json`）

#### Scenario: edit 校验替换后正文

- **WHEN** 以 `edit` 把一份合法 schema 的 `title` 改成另一名字
- **THEN** `Err`（identity 闸），盘上字节零变化；改成正确 `title` 后落盘成功

#### Scenario: 新判据不遮蔽既有 `$defs` 规则

- **WHEN** 一份 schema 同时含「嵌套 `$defs`」违例与「`x-class` 缺 `type`」违例，分别单独去掉其中一条后再校验
- **THEN** 两条各自独立可判（单独保留任一条仍 `Err`）、文案互不相等；并存时按固定判序报先命中者（嵌套 `$defs` 在外层，先于 `x-class` 分支）

#### Scenario: 封闭词表与不可 raw 键名各自可判

- **WHEN** 分别写「条目顶层 `enum`」「条目顶层裸 `const`」「`$defs.T.properties.self`」三种 schema 落盘，再各单独修成 `oneOf` + `const` / 分支内 `const` / 改名为 `own`
- **THEN** 三次首次均 `Err` 且零落盘，文案分别点名 `$defs.T.enum`（含 `oneOf` + `const` 的出路）/ `$defs.T.const` / `$defs.T.properties.self`（出路「改名」）；修正后各落盘成功并在响应追加「接口已校验」；同一份 schema 里 `oneOf` 分支内的 `const` 不被误伤

#### Scenario: op 指针过写闸与构造器名别名拒收

- **WHEN** 写 `{"properties": {"ask_validate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}`、`{"properties": {"ask_validate": {"$ref": "#/properties/validate"}}}`、`{"properties": {"open": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}` 三份 schema
- **THEN** 第一份写闸通过（⑥ 导出一致不适用外部 op 指针；⑦ 文件部分逐字等于 `ref_relative`）、落盘并追加「接口已校验」；第二份 `Err`（本地 `#/properties/...` 不是 op 指针，出路「指向子元素 schema 文件」）；第三份 `Err` 且文案点名 `open` 与构造器名出路（§「op reexport 契约词汇与生成物投影」的专用文案）；三者的盘上字节按各自结论（后两份零变化）

### Requirement: 类型的构造入口与静态方法（`x-constructor` / `x-static`）

`x-` 关键字面 SHALL 由三项扩为**五项**（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），两个新键 SHALL 遵循同一落点纪律：**只允许出现在 `x-class: true` 的条目内部**（`$defs.<T>` 或顶层内联 class 条目；两处同一套闸与渲染器）。

- **落点封闭**：`object` / `enum` / `oneOf` / `anyOf` / 标量 / 纯 `$ref` alias 上出现任一新键即 `ApiError` 并点名条目与该键；顶层键封闭六项、`properties.<k>` 的形态白名单逐字不变。理由：`object` 是 JSON Schema 原有的类型，代表**纯数据、无行为、非测试主体**，其实例由 `properties` + `required` 的字面量构造——再声明构造入口只会制造第二份真相。类与数据的分界是 `x-class` 位：带 `x-class` 的 object 是类（可有方法 / 数据字段 / 构造 / 静态），不带的是纯数据对象；有方法仍是行为面的典型信号，但不再是分界判据。
- **`x-function` 落点由二处扩为四处**：`properties.<k>.x-function`（模块操作）/ `$defs.<T>.properties.<k>.x-function`（方法 / 函数指针字段）/ `$defs.<T>.x-constructor.x-function`（构造入口）/ `$defs.<T>.x-static.<名>.x-function`（静态方法）；后两处只在 `x-class: true` 的条目内可达。`x-function` 自身的子树仍不合法（函数值内部不得再有函数作为值），其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层）仍 `ApiError` 并点名 JSON pointer。
- **`x-constructor` 的形态**：**单个对象**（不是「名字 → 签名」表）`{ "x-function": { "params": [ … ] } }`。`params` 可省（= 零参）；`returns` MUST NOT 出现（构造器的返回面由语义固定为本类型）；内层 `async` MUST NOT 为 `true`（构造器是个值而非 future，两语言都没有异步构造——放行只能静默丢该标志）。名字**固定 `new`**：构造是类型的唯一入口，名字不携带信息，故不设名字槽位、不入名字族；需要别名构造（`open` / `from_path`）的类型写进 `x-static` 并返回本类型。内层其余键沿用「`x-function` 内层自由形状」，MUST NOT 增设未知键闸。
- **`x-static` 的形态**：「名字 → `{ "x-function": { … } }`」对象。名字 MUST 是 ASCII 标识符、MUST NOT 为 `new`（保留给构造器），并入既有「**方法名**」标识符族（族别数仍七）；值的内层自由形状（`params` / `returns` / `async` / `description`）。返回本类型 `$ref` 的条目即**工厂**。

`x-class` 的骨架规则与判序 SHALL 固定如下（判序即错误面，MUST NOT 调换）：

```text
if x-class == true:
    type != "object"                   → ApiError（缺骨架；出路：补 "type": "object"）
    contains additionalProperties      → ApiError（语义互斥；见下）
    required 列了 x-function 成员       → ApiError（required 只列数据字段）
    预留名冲突                          → ApiError（见下两条）
```

- **`properties` 成员按形状二分**：带 `x-function` 即方法，其余即数据字段；字段值形态沿用对象字段的 `value_type` 空间。方法恒为必选，`required` 只列数据字段。

- **`x-class` MUST 带 `type: "object"`**：骨架（标准 JSON Schema 能看见的形状）与类语义（只有本仓 `x-` 面能看见的 `x-class` + 成员（方法 / 字段））分两处声明，缺骨架即 `ApiError`。不写 `type` 的条目在标准校验器里是「任意值」；更实际的是 `type_block` **先判 `x-class`**（`emit/rust.rs` / `emit/ts.rs`），故 `{"type": "string", "x-class": true}` 会被静默吞成 trait / interface、`type: "string"` 无声消失。强制 `object` 后该组合在写闸即死，类 / 数据的分界也随之变成机械判据（两者共享同一骨架，差别只在 `x-class` 这一位）。
- **`x-class` MUST NOT 带 `additionalProperties`**（对象形态与布尔形态同拒）：`additionalProperties` 断言「键任意、值同型、无行为」，与「类」语义互斥；条目层对它是零消费者（`trait_block` / `interface_block` 只读 `properties`），放行即静默丢；且 `is_zero_field_object`（只判 `type == "object"` ∧ `properties` 空）会对它反噬出 `impl <trait> { pub fn new() … }`（E0404）。错误文案的出路 MUST 可执行且 MUST NOT 把人引到第二个静默：① 去掉 `x-class` 变**具名 map 类型**（条目层已有 map 落点：`type: "object"` + 对象型 `additionalProperties` ⇒ newtype `BTreeMap<String, T>`，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）；② 若本意是「类成员」，去掉 `additionalProperties`——类成员写在 `properties`（方法 / 数据字段），没有实例字典面。**两族文案分立**：无 `x-class` 的 `object` 条目带**布尔** `additionalProperties: false` 由适用性表拒（文案「值须是 JSON 对象」，与本条的「与类语义互斥」分立）；对象型 `additionalProperties` 无 `x-class` 时合法（map 条目）。
- **两条预留名判据**（新增，同属「写闸消灭静默」，均为文件级自洽事实）：① `x-class` 条目的 `properties` 键 MUST NOT 为 `new`（保留给 `x-constructor`）——与构造器同名即在同一 trait body 产两处 `fn new`（`E0428`）；② `x-static` 的名字 MUST NOT 与该条目 `properties` 的键重名——两表在 Rust 合成同一命名空间，重名即 `E0428`。两条的出路句分别指向 `x-constructor` 与「改名或合并」。
- **生成面（生成器决策，不是协议判据）**：Rust 侧 `x-class` 条目的 `properties` 成员按迭代序渲染：带 `x-function` 的出 trait 方法 `fn <名>(&self | &mut self, …) -> R;`（接收器由 `mutates` 决定）；数据字段进 struct 的 `pub(crate)` 字段（非 `required` 包 `Option<T>`；名字经 `field_ident` 派生，关键字出 `r#`），**零 inherent 访问器**——对外读面由 schema 显式 `&self` 方法承担。构造器与静态写进 trait body（`fn new(params) -> <C>;` / `fn <名>(params) -> R;`，复用既有 `method_signature`）；trait 不可实例化 ⇒ 不产 `T::new` 见证行，绑定发生在 **impl 处**（实现该 trait 的具体类型必须补齐 `fn new` 且签名逐项相符，编译器强制）。TS 侧保留 `export interface T { … }`（数据字段**可变、零 `readonly`**；方法为 `(…) => R`，**不编码 `mutates`**），并在 `x-constructor` / `x-static` 至少一项在场时追加 `export interface TConstructor { new (params): T; <名>(…): R }`；`x-constructor` 缺省而 `x-static` 在场时，构造器 interface 的 `new` 位补**隐式零参** `new (): T`（TS class 未声明构造器时语言自动提供零参构造，不写进 interface 就约束不到手写值），成员序仍是 `new` 在前。**`properties` 完全为空且只有构造 / 静态的类不产实例 interface**——没有实例形状可定型，产出空 `interface T {}` 只会假装实例存在；此时构造器 interface 内 `new` 与 `x-static` 的返回位若指向本类型（`#/$defs/T`），一并落 `unknown`（`T` 在产物里不存在，留着即 `tsc` TS2304），非自引用成员照常渲染。两者皆无时零构造器 interface，不产值声明。协议文本 MUST NOT 出现任何目标语言语法字面。object 条目的产物零变化（零字段 object 仍自动产零参 `new()` 与见证行）。
- **`x-class` 条目 MUST NOT 被自动构造器命中**：自动零参 `new()` 与其见证行的判据 SHALL 显式排除 `x-class`（trait 不是类型本体，`impl <trait>` 与 `fn() -> super::<trait>` 都不可编译）。该排除与本 requirement 的 `type: "object"` 断言**同批**落地——否则空 trait 必然被命中。
- **至少一条构造通路（类的存在条件）**：每个 `x-class` MUST 至少有一条——① `x-constructor`；② `x-static` 中返回本类型 `$ref` 的方法（工厂；多个取声明序首个）；③ 任一 `x-function.returns` 指向它（父 / 兄弟 / 更深元素的工厂 op 也算——**跨元素**事实）。**判定面本期缺席**：`validate_schema` 的纪律是「文件级自洽、零跨元素」，通路判定与成员比对一并归后续 change；本期写闸放行、零判据、零警告，规则文本 MUST NOT 因此下沉到写闸，也 MUST NOT 因此被读成「已在已知静默清单之外」。
- **`ArchiInterfaceAsset.categories` 口径不变**：`$defs` 形状判定的判序 MUST NOT 变（`x-class` 先于 `scalar` / `object`）⇒ `categories` 仍记 `class`，`types` / `ops` / `degraded` 三项计数口径逐字不变。
- **零第二份判据**：上述全部规则落装载期 `validate_schema` 的同一实现（`verify_defs` 与 `contract::verify` 同趟），MUST NOT 在渲染期重复判定，MUST NOT 在写工具侧另写一份。

#### Scenario: 构造入口与静态方法的生成形态

- **WHEN** 某 `api = declared` 元素的 `$defs.Store` 为 `{"type":"object","x-class":true,"properties":{"count":{"x-function":{}}},"x-constructor":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}]}},"x-static":{"open":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}],"returns":{"$ref":"#/$defs/Store"}},"default_path":{"x-function":{"returns":{"type":"string"}}}}}}`
- **THEN** `.i.rs` 的 trait body 内（按声明序）出 `fn new(path: &str) -> Store;` 与 `fn open(path: &str) -> Store;` / `fn default_path() -> String;`；`.i.ts` 出 `export interface Store { … }` 加 `export interface StoreConstructor { new (path: string): Store; open (path: string): Store; default_path (): string; }`；`ArchiInterfaceAsset.categories.class` 仍为 1、`types` 不因新键变化

#### Scenario: 新键落点在非类条目即错

- **WHEN** 分别把 `x-constructor` 写进一个纯 `object` 条目、把 `x-static` 写进一个 `enum` 条目、把任一新键写进顶层或 `properties.<k>` 内
- **THEN** 每次均 `ApiError`，文案点名 `$defs.<T>.<键>`（顶层 / `properties` 位则点名该位置）并给出路「只有 `x-class` 条目可声明构造入口与静态方法」；盘上字节零变化（写闸分支）；零字段 object 仍自动产 `new()`（新键不在其射程内）

#### Scenario: 构造器形态负例

- **WHEN** 分别构造 `x-constructor` 带 `returns`、`x-constructor.x-function` 带 `"async": true`、`x-static` 名写作 `new`、`x-static` 名写作 `open-it`
- **THEN** 四次均 `ApiError`：前两条点名 `returns` / `async` 与「构造器的返回面由语义固定 / 没有异步构造」的出路；第三条点名保留名并指向 `x-constructor`；第四条按「方法名」族报非 ASCII 标识符

#### Scenario: `x-class` 缺骨架即错

- **WHEN** 分别写 `{"$defs": {"Gate": {"x-class": true}}}`（缺 `type`）与 `{"$defs": {"Gate": {"type": "string", "x-class": true}}}`
- **THEN** 两者均 `ApiError`，点名 `$defs.Gate.type` 与「补 `\"type\": \"object\"`」的出路；`{"x-class": "true"}`（字符串值）不命中 `as_bool` ⇒ 走「未标 class」的既有警告面，不是本条错误

#### Scenario: `x-class` 带 `additionalProperties` 即错

- **WHEN** 分别写 `{"type":"object","x-class":true,"additionalProperties":{"type":"string"}}` 与 `{"type":"object","x-class":true,"additionalProperties":false}`
- **THEN** 两者均 `ApiError`，点名 `additionalProperties` 并给两条出路（去掉 `x-class` 变具名 map 类型 / 若本意是方法集合则去掉该键）；该条目 MUST NOT 抵达渲染期

#### Scenario: 非类条目带布尔 `additionalProperties` 仍错（文案分立）

- **WHEN** 写 `{"$defs": {"Bag": {"type": "object", "additionalProperties": false}}}`（无 `x-class`）
- **THEN** `ApiError` 命中适用性表的「值须是 JSON 对象」文案（MUST NOT 命中「与类语义互斥」那条）；把值改成对象形态 `{"type":"string"}` 即通过（具名 map 条目，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）

#### Scenario: 空 trait 不产 `impl`

- **WHEN** 写 `{"$defs": {"Gate": {"type": "object", "x-class": true, "properties": {}}}}` 并重生成
- **THEN** `.i.rs` 只出 `pub trait Gate {\n}\n`；**零** `impl Gate {`、**零** `const _: fn() -> super::Gate`；自动构造器与见证行只对「`type == "object"` ∧ `properties` 空 ∧ 非 `x-class`」的条目产出

#### Scenario: 纯数据面零变化（良性对照）

- **WHEN** 写 `{"$defs": {"Ticket": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}}}` 与 `{"$defs": {"Marker": {"type": "object"}}}` 并重生成
- **THEN** `Ticket` 的产物逐字节与今天相同；`Marker`（零字段 object、无 `x-class`）仍出 `impl Marker { pub fn new() -> Self { Self } }` 与 `const _: fn() -> super::Marker = super::Marker::new;`；两者均零值声明（TS）

#### Scenario: 预留名冲突即错

- **WHEN** 分别写一个 `x-class` 条目带 `"properties": {"new": {"x-function": {}}}`，以及一个同时带 `properties.open` 与 `x-static.open` 的条目
- **THEN** 两者均 `ApiError`：前者点名 `new` 保留给 `x-constructor`，后者点名重名的方法并给出「改名或合并」的出路；错误都不落到渲染期（不产重复的 `fn new` / `fn open`）

#### Scenario: 构造通路判定本期缺席

- **WHEN** 写一个 `x-class` 条目既无 `x-constructor`、也无返回自身 `$ref` 的 `x-static`，且模块内无任何 op 的 `returns` 指向它，随后跑 `archi_drift`
- **THEN** 写闸放行、生成成功、`apiFindings` 零条目、stderr 零警告（规则文本在 spec 与后续 change 的笔记里，MUST NOT 由本期实现产出判据或提示）

### Requirement: 类型出生与生成属性策略（facets / 命名 / 宽度 / 文档注释 / 封闭枚举）

`$defs` SHALL 是跨边界类型的**唯一出生地**：契约写「形状 + 语义」，属性（derive / 本地命名 / 整数宽度 / serde 形态）SHALL 全部是 `schema → 生成物` 的**纯函数**，MUST NOT 引入任何声明位。

- **零新词汇**：`x-` 面仍封闭五项（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），MUST NOT 为属性新增第六个 `x-` 键；`description` / `oneOf` / `const` / `default` / `minimum` / `maximum` 均为标准关键字。属性不再「契约说了什么」，而是「形状推得出什么」。
- **修复落规则不落文件**：生成物（`.i.*`）不可手改，故 facet / 宽度 / 命名的修复点永远在**规则与语料**（`schema → 属性` 的纯函数），MUST NOT 在生成物里改一处了事。规则 MUST 可单测、MUST 只吃 schema（零读盘）。

**facet 推导（std 面）** SHALL 按下表产出（`derive` 项在场顺序固定为 `Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type`，缺席项略去、在场项保持该相对序——这是「生成物 vs 手写逐字比对」的前提）：

| 形态 | `derive` 集合 |
|---|---|
| 零字段 `object`（名义类型） | `Debug, Clone, Copy, PartialEq, Eq`（**与既有产物逐字相同**，MUST NOT 扩 `Hash` / `Default`） |
| `oneOf` 全 `const`（封闭枚举） | 同上 + `Hash` + 条件 `Default`（条件 = `$defs.<T>.default` 在场且等于某分支的 `const` 值；该分支 SHALL 带 `#[default]`。`default` 缺省或值不命中任何分支 ⇒ 不出 `Default`、不报错——缺省**不等于**首个变体） |
| `object` 有字段（struct） | `Debug, Clone, PartialEq` + 条件 `Eq` |
| 标量 newtype | `Debug, Clone, PartialEq` + 条件 `Eq` |
| 容器 newtype（`array` / `map`） | `Debug, Clone, PartialEq` + 条件 `Eq`（array 看元素、map 看值）——与标量 newtype 同形；MUST NOT 推 `Copy` / `Hash` / `Default` |
| `oneOf` / `anyOf` 带负载 | `Debug, Clone, PartialEq`（MUST NOT 推 `Eq` / `Copy` / `Hash`） |

- **`Eq` 的条件**：全部承载位可 `Eq` —— `string` / `integer` / `boolean` / 可 `Eq` 的 `array`（看元素）/ 可 `Eq` 的 `object` 字典（看值）/ 可解析到本文件或其它元素 `$defs` 的 `$ref`（看目标）；`number`（`f64`）使 `Eq` 不成立；`oneOf` 带非标量负载使 `Eq` 不成立；含 `x-function` 字段（函数指针无 `Eq`）使 `Eq` 不成立。递归 MUST 是最小不动点且 MUST 容忍环（自引用 ⇒ `Eq` / `Copy` / `Hash` 不成立，且 MUST NOT 死循环）。
- **`Default` 只对封闭枚举，且只在 `$defs.<T>.default` 给出证据时**：`default` 在场且等于某 `const` 分支的值 ⇒ 出 `Default` 并在**该分支**加 `#[default]`；`default` 缺省 / 值不命中 ⇒ 不出、不报错（MUST NOT 退化为「首个变体」）。struct / newtype MUST NOT 推 `Default`——没有证据的公共承诺比缺一个 derive 更贵。

**facet 推导（wire 面）** SHALL 按「契约是否已定义线形态」判定，`Serialize` / `Deserialize` / `specta::Type` 三项恒同进同出：

| 形态 | wire 面 | 理由 |
|---|---|---|
| `object` 有字段（字段位无 `x-function`）、封闭枚举、标量 newtype | **出** | 契约已定义线形态（对象字段 / 词表值 / 内层标量） |
| 具名容器 newtype（`array` / `map`） | **出** | 契约已定义线形态（内层数组 / 字典值） |
| 零字段 `object`（名义类型） | **不出** | 零数据位没有线形态可承诺（`serde` 会把它写成 `null`）；在案唯一实例是名义标记 `LocalArchiCheck`，出它就得给一个不消费序列化的 crate 加两条依赖 |
| `oneOf` / `anyOf` 带负载 | **不出** | JSON Schema `oneOf` **不定义判别位**，而 Rust 缺省外部标记会产出一个契约没写的线形态（静默错）。该形态的线形态裁决归第一个真实需求，本要求只登记「未定义」 |
| `object` 有字段但某字段是 `x-function` | **不出** | 函数指针没有 JSON 线形态（`serde` 派生必 `E0277`）。字段本身仍按既有形态出 `pub <name>: fn(…) -> …`；该 struct 的 std 面同时不推 `Eq`（保守） |

- **消费方约束（编译前置）**：生成物与元素入口同 crate 编译，故声明**有数据位**类型的元素 crate MUST 具备 `serde`（`derive` 特性）与 `specta`（`derive` 特性）依赖。缺依赖的表现是 `cargo build` 失败（fail-closed），MUST NOT 由渲染期探测 crate 依赖来回避。本仓 `core/archi` 已具备两者（它的线面类型即该面），其余 crate 首次声明有数据位类型时同批补依赖。

**命名策略（符号键 = 源码标识符，数据键 = wire 名）**：

- **符号键 = 元素语言的源码标识符**：顶层 `properties` 导出名、`$defs` 键、class 方法 / `x-static` / 参数名 SHALL 按元素实现语言的习惯书写（Rust `snake_case`、TS `camelCase`），生成物 SHALL 原样使用这些名字——schema 键、关系名与代码标识符三者逐字一致。跨语言大小写转换 MUST NOT 发生；类型名按各自语言习惯通常为 PascalCase，同属作者选择，不是生成器转换。
- **数据键 = wire 名**：class / pure type 的无 `x-function` 属性键即线名；Rust 本地标识符 SHALL 由其机械派生（`camelCase` → `snake_case`；已是合法小写标识符则原样），经 serde `rename_all` / `rename` 回写线名；TS 侧原样出现。MUST NOT 出现「声明位」形态的改名（`x-key` 一类仍被「属性键与 `required` 的自洽闸」否决）：被否决的是**第二套命名的持有者**，机械派生不持有第二份真值。
- **语言伴生名**：`<C>Protocol`（Rust）、`<C>Constructor`（TS）与函数类型别名 `<F>`（`.i.rs` / `.i.ts`）由声明名派生，不占导出名、不进模型——`<F>` 是函数键的 PascalCase 派生，导出值名仍是 schema 键（TS 元素为 camelCase）。Rust 侧 `<F>` 是 `pub type`（消费方类型依赖的具名入口），见证行引用它。三个伴生名 MUST NOT 与同元素已声明的类型 / class 名重名、彼此也 MUST NOT 重名；命中即写闸 `ApiError`（出路改名）。Rust 值位关键字经 `r#`（`field_ident` 单点）。
- **class 与数据双形态的命名**：同一概念既需要 class 又需要数据形状时，形状相同**直接复用 class**（生成 struct 的字段即线面），形状不同才另立 pure type；两份产物 MUST 用不同名字（同一 `api_gen` 模块同名即 `E0428`，TS 侧还会静默声明合并）。命名约定：class 保留概念名、数据形状用角色后缀（语义后缀优先，如 `Summary` / `Page`；无自然角色用 `Data`；MUST NOT 用 `Protocol` / `Constructor`）；class 仅为内部实现、数据是对外契约时反向（数据保名、class 改名）。写闸同名拒收文案 SHALL 给出「复用 class / 改名」两条出路。
- **serde 形态自动选**：先试容器级 `#[serde(rename_all = "<候选>")]`（候选集 `camelCase` / `lowercase` / `PascalCase` / `snake_case`），任一候选能把全部本地名映射回全部契约名即采用；全不命中才逐项 `#[serde(rename = "<wire>")]`。选择是输入的函数，MUST NOT 需要作者声明。
- **关键字位用目标语言的原生转义**：本地名命中目标语言关键字表 ⇒ Rust 侧出 `r#in` / `r#abstract`（serde 剥 `r#` 后恰为 wire 名 ⇒ 零 `rename`）。该表 MUST 是仓库唯一那张 `RUST_KEYWORDS`（`api/paths.rs`，经 `pub(crate) fn is_rust_keyword` 读取）——`emit` MUST NOT 自抄第二份关键字清单。四个不可 raw 的词（`self` / `Self` / `super` / `crate`）无法表达 ⇒ 写闸 `ApiError` 并给出路「改名」（见「接口定义文件的装载校验与写闸」）。
- **TS 侧名字原样**：数据字段键是 wire 名、符号键是源码标识符，TS 结构与手写代码里都原样出现；MUST NOT 做 camel / Pascal 派生。作者按语言习惯书写时 MUST 避开 TS 值位保留字（生成器不改写标识符）。

**整数宽度（严格完整值域）**：`type: "integer"` 的本地类型 SHALL 由值域关键字推导，且**只认完整值域**：

| 值域（闭区间，`exclusive*` 先归一） | 本地类型 |
|---|---|
| `0 ..= 4294967295` | `u32` |
| `0 ..= 18446744073709551615` | `u64` |
| `-2147483648 ..= 2147483647` | `i32` |
| 缺 bounds / 部分范围 / 单边 / 其它 | `i64`（与既有产物逐字相同） |

- **不推窄**：`maximum: 100` MUST NOT 推 `u8`——业务约束与本地精度是两件事，让业务值域决定类型会产出「改一个 `maximum` 就静默换类型」的耦合。
- `type: "number"` 恒 `f64`（值域推不出精度）。
- **`usize` 不可表达**：平台相关类型在线面上与 `u64` 无法区分 ⇒ 契约 MUST NOT 提供 `usize` 的写法；需要它的手写类型在迁移时落 `u64`。
- **值域关键字从此有两个读者**：标准校验语义 + 本地宽度推导。本要求 MUST NOT 被读成「判据面新增宽度判据」：`$defs` 字段零判据，op 签名的宽度差异由签名见证行（`E0308`）兜。

**文档注释**：`description` SHALL 进 `.i.rs` 的 `///`，三处——类型（`$defs.<T>.description`）、字段（`$defs.<T>.properties.<f>.description`）、变体（`oneOf[i].description`）。

- 空串与缺省 ⇒ **零注释行**（bootstrap 草稿的 `"description": ""` 因此不产空注释）。
- 一切来自契约的文本 MUST 经该语言单点注释转义（换行 / `U+2028` / `U+2029` 折成空格），否则一条 `description` 就能把后半段顶成代码行。
- op 的 `x-function.description` **仍被丢弃**（既有规定不变：签名见证只读 `params` / `returns` / `owner`）。
- **TS 侧本要求零新增**：逐值 / 类型级 JSDoc 与封闭枚举值对象一并归后续变更（本变更对 TS 只落「封闭枚举 → 字面量联合」）。

**封闭枚举的唯一形态 = `oneOf: [{const, description}, …]`**：

- `$defs` 条目顶层的 `enum` 数组**退役**（装载期拒收，出路指向本形态）；`const` 只允许出现在 `oneOf` / `anyOf` 的分支内，且该 `const` MUST 是标量。
- Rust → `pub enum`：每个 `const` 分支出一个 unit variant（变体名由既有 `variant_name` 归一）+ `///`（分支 `description`）；混合分支（部分带负载）沿用既有「带负载变体」形态。
- TS → 字面量联合（`export type X = 'off' | 'warn';`，成员经 `ts_string_literal` 转义 / 数字与布尔原样），MUST NOT 出 `enum` 关键字，MUST NOT 出值对象。
- `oneOf` 带负载的分支其 wire 面不出（见上表）。

**索引形状分类**：`def_shape` 的 `enum` 类目 SHALL 改由「`oneOf` / `anyOf` **全 `const` 分支**」触发，其余 union 记 `variant`；`enum` 数组不再产生任何类目（装载期已拒）；容器条目（`type: "array"` / `type: "object"` + 对象型 `additionalProperties`）记 `array` / `map`（判序 `reexport → class → union → array / map → scalar → object`）。`categories` 键集合由六键扩为八键（新增 `array` / `map`；零值键可省可留，字典序）——`ArchiInterfaceAsset.categories` 与前端徽章的泛型渲染零改动。

**明确不做（本变更）**：wire 面的元素级声明位、负载 union 的线形态、`usize`、schema 侧的元组与别名词汇（`prefixItems` 等仍被 G1 拒；生成侧的具名容器 newtype 归「具名容器类型…」条，不是 schema 词汇扩展）、`async` 短形与见证分叉（归独立变更）、TS 值对象、`$defs` 字段形状判据。

#### Scenario: 三个代表类型与手写逐字等价

- **WHEN** 把一个「有字段 struct（具名 `$ref` 字段 + camelCase 键 + 字段说明）」、「一个含 `Option<string>` / `boolean` / 完整 `u64` 值域 integer / `array<string>` 的 struct」、「一个 unit-only 封闭枚举（`oneOf` + `const` + 逐值 `description`、`lowercase`）」分别写成 schema 并渲染 `.i.rs`
- **THEN** 三者的类型定义段（`///` 注释 + `derive` 行 + 容器 `#[serde(rename_all = …)]` + 变体 / 字段行）与手写对应段落**逐字相同**；`derive` 项顺序与手写一致；`Default` 与 `#[default]` 只在 `$defs.<T>.default` 在场且命中某 `const` 分支时出现（命中分支带 `#[default]`，`default` 缺省 ⇒ 零 `Default`）

#### Scenario: `default` 关键字决定缺省变体

- **WHEN** 分别渲染三个同形三值封闭枚举（`off` / `warn` / `strict`）：一份带 `"default": "off"`、一份不带 `default`、一份带 `"default": "unknown"`（不命中任何 `const` 分支）
- **THEN** 第一份出 `Default` 且 `#[default]` 落在 `Off`（与手写逐字相同）；后两份零 `Default`、零 `#[default]`，`derive` 其余项逐字不变；第三份**不报错**（值不命中只是不推，不是坏输入）

#### Scenario: 零数据位与带负载形态的 wire 面缺席

- **WHEN** 渲染零字段 `object`（名义类型）、带负载 `oneOf`、以及一个含 `x-function` 字段的 `object` 三个条目
- **THEN** 第一个出 `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` 与既有产物**逐字节相同**、零 `Serialize` / `Deserialize` / `specta::Type`；第二个出 `Debug, Clone, PartialEq`（零 `Eq` / `Copy` / `Hash`）且同样零 wire 面；第三个同样零 wire 面、零 `Eq`，其字段仍出 `fn(…)` 指针形；三者都不 panic、不产半截属性行

#### Scenario: 关键字键与容器级 rename_all 组合成立

- **WHEN** 写 `{"$defs": {"T": {"type": "object", "properties": {"in": {"type": "integer"}, "typeOnly": {"type": "boolean"}}, "required": ["in", "typeOnly"]}}}`
- **THEN** 生成为 `#[serde(rename_all = "camelCase")] pub struct T { pub r#in: i64, pub type_only: bool }`；把两个本地名经该 serde 形态映射回去恰得 `in` / `typeOnly`（round-trip 成立）；源码零 `#[serde(rename = "in")]`（`r#` 已足够）

#### Scenario: 符号键原样出线，类型别名是伴生名

- **WHEN** 给一个 TS 元素写方法 `setKind`、函数 `elementToString` 与参数 `nextKind`，给一个 Rust 元素写方法 `set_kind`
- **THEN** `.i.ts` 的方法 / 参数逐字输出 `setKind` / `nextKind`，函数类型别名派生为 `ElementToString`——schema 键、关系名与代码导出名逐字一致（`elementToString`），PascalCase 只出现在伴生类型名上；`.i.rs` 逐字输出 `set_kind`

#### Scenario: 值域只认完整区间

- **WHEN** 分别渲染 `[0, 4294967295]`、`[0, 18446744073709551615]`、`[-2147483648, 2147483647]`、无 bounds、`maximum: 100`、仅 `minimum: 0` 六个 integer
- **THEN** 前三个出 `u32` / `u64` / `i32`；后三个一律 `i64`（`maximum: 100` MUST NOT 出 `u8`）；`type: "number"` 恒 `f64`；`["integer","null"]` + 完整 u32 值域出 `Option<u32>`

#### Scenario: 注释三处且空串零行

- **WHEN** 写带类型级 / 字段级 / 变体级 `description` 的条目，另写一个 `description: ""` 的条目与一个带 `x-function.description` 的 op
- **THEN** 前者三处各出一行 `///`（文本与契约逐字相等）；空串条目零注释行；op 的 `.i.rs` 产物与不带 `description` 时**逐字节相同**；含换行 / `U+2028` 的 `description` 不产生裸代码行

#### Scenario: 环与不可推 facet 是保守而非猜测

- **WHEN** 渲染一个字段为自身 `$ref` 的 `object`，与一个含 `number` 字段的 struct
- **THEN** 前者 `derive` 无 `Copy`（且渲染在有限步内返回、不栈溢出）；后者 `derive` 无 `Eq`；两者都**不报错**（推不出来只是不推）；facet 推导两次调用同一 schema 结果逐字相同

#### Scenario: 封闭枚举的 `enum` 数组路径被装载期消灭

- **WHEN** 写 `{"$defs": {"Plain": {"enum": ["a", "b"]}}}`，另写一个条目顶层裸 `{"const": "a"}`
- **THEN** 两者均 `ApiError`：前者点名 `$defs.Plain.enum` 并给出 `oneOf: [{"const": "a", "description": "…"}]` 的出路，后者点名 `const` 只允许在 `oneOf` / `anyOf` 分支内；`oneOf` 分支内的 `const` 正常通过；源码 `enum_block` 零命中（两渲染器都不再有该函数）

#### Scenario: 索引类目按触发点分流

- **WHEN** 对「`oneOf` 全 `const`」与「`oneOf` 带一个负载分支」两个 `$defs` 条目取形状分类并渲染生成物
- **THEN** 前者记 `enum`、后者记 `variant`；`categories` 的键集合与改动前相同；在案生成物逐字节不变

#### Scenario: 生成物是格式化器固定点

- **WHEN** 对 golden 用例（含 `derive` 行超宽折行形态）执行生成（`archi_api_generate`）后跑 `cargo fmt --all --check`
- **THEN** 零 diff（生成器产出即已格式化的稳定态）；MUST NOT 出现「生成物文本与手写逐字相同但 fmt 判红」的二选一

### Requirement: 条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）

`$defs` 条目层与**值位**的键集 SHALL 各由一张**封闭允许集**（allowlist，不是黑名单）判定——表外一律 `ApiError`，MUST NOT 先放行、再指望渲染器兜底。允许集的正当性 SHALL 逐键标注**消费者**：无消费者的键 MUST NOT 进表（放行一个没人读的键，只是把静默挪了个位置）。本条与「接口定义文件的装载校验与写闸」⑨ 是同一实现的两个描述面，闸数仍九道。

- **四张封闭集**（持有者是 `api::schema` 的四张集；其中值位允许集的映射规则键从 `common.json` 派生，其余为静态常量；常量名归 dev-design，语义固定）：

| 常量 | 内容 | 说明 |
|---|---|---|
| 条目层允许集 | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` / `items` / `additionalProperties` | **含** `items` / `additionalProperties`（本变更：具名容器落点；适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表） |
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` / `array` | 缺省合法；`array` 为具名数组落点（`items` 必填）；`null` 与数组形态仍拒（nullable 只属值位） |
| 值位允许集 | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `description` / `$comment` / `title` / `examples` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-common`，**外加映射规则表的协议键** | 静态 19 键 + `common.json` 规则名经 `protocol_key` 归一的协议键（现网恰 `outcome`）；**含** `properties` + `required`（值位内联 object 是协议内合法形态）与 `items` / `additionalProperties` |
| 值位 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` / `array` / `null`，外加**数组形态** `[X]` 与 `[X, "null"]` | 数组形态的非 `null` 项恰一个；多类型联合会被渲染器静默丢，故拒 |

- **注记集只定义一处**：`description` / `$comment` / `title` / `examples` / `x-common` SHALL 组成**一个共享常量切片**，两张允许集的注记子集与 `$ref` 条目的兄弟键判据 MUST 读它（允许集判定 = 结构键 ∪ 该切片，或由测试断言逐项相等），MUST NOT 在两张表里各抄一份注记字面量——写两份的那天，「注记在条目层合法、在字段位非法」的双轨就回来了。
- **G1 · 条目层键集**：`$defs.<T>` 的键 MUST ⊆ 条目层允许集。表外一律 `ApiError`，文案 SHALL 点名 `$defs.<T>.<key>`、族别与一条可执行出路：**构图族**（`allOf` / `not` / `if` / `then` / `else` / `dependentSchemas` / `dependentRequired` / `dependencies` / `patternProperties` / `propertyNames` / `unevaluated*` / `prefixItems` / `contains` / `minContains` / `maxContains`）与**约束族**（`pattern` / `format` / `minLength` / `maxLength` / `minItems` / `maxItems` / `uniqueItems` / `multipleOf` / `minProperties` / `maxProperties`）在本协议零支持（两个渲染器结构上不认这些词——源码里零字面量），放行即静默丢。
- **逐键消费者对照（允许集的正当性）**——表内每个键 MUST 有一个消费者；零消费者的键只有两类：**注记**（不携带断言）与**裁决 A2 保留的协议内合法形态**（值位 `properties` / `required`，产物缺席登记在 L1）：

```text
条目层  $ref            → Contract::from_schema / reexport_defs / reexport_target
        type            → shape_of / def_shape / schema_type
        properties      → trait_block / interface_block / property_schemas
        required        → required_of / 可选轴（Option<T> / {field}?: T）
        items · additionalProperties → shape_of / def_shape / value_type（具名容器：array / map newtype）
        oneOf · anyOf   → union_choices（def_shape 类目 + 两渲染器形态）
        default         → enum_default_variant（仅 union 且全 const 分支）
        minimum · maximum · exclusive*  → integer_type（本地宽度）
        x-class         → shape_of / verify_class_members
        x-constructor · x-static        → verify_class_members / trait_block / TS `<C>Constructor`
        x-common        → degraded_marks（真实债表）
        description     → doc_line（/// 类型级注释）
        $comment · title · examples     → 零消费者（注记）
值位    $ref            → value_type / nullable_breakdown / schema_type
        type            → 同上 type 分派
        items · additionalProperties    → value_type（array / map 形态）
        oneOf · anyOf   → nullable_breakdown（可空联合）
        const           → variants_block（union 分支）
        minimum · maximum · exclusive*  → integer_type（经 value_type）
        x-common        → degraded_marks
        properties · required           → **裁决 A2 例外**（内联 object 协议内合法，产物待补 ⇒ L1）
        description     → doc_line（字段注释）
        default · $comment · title · examples → 零消费者 / 注记
```

- **映射规则的协议键是值位允许集的动态部分**：`common.json` 每条规则名经单点 `protocol_key` 归一后是值位的一个合法键（现网恰 `outcome`：`{"x-common": {…}, "outcome": {…}}` 是 `Outcome` 信封的唯一写法，`value_type` 的规则展开先于 `type` 分派读它）。允许集 MUST 从规则表**派生**这一组键（同一 `ApiMeta.common`，零第二份清单），MUST NOT 手抄规则名——增删规则必须自动跟随，否则草稿与真实契约会在下一次改表时被自己的闸拒。
- **条目层 `items` / `additionalProperties` 落点（本变更）**：两键不再是「值位族错位」——条目层已具名容器落点，适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役（该族文案不再存在）。
- **E · 条目层 `type` 值域**：条目层 `type` MUST ∈ 条目层 `type` 值域 ∪ 缺省（六值：`object` / `string` / `integer` / `number` / `boolean` / `array`）。拒 `null`、拒数组形态（nullable 只属值位：`nullable_breakdown` 只吃值位）。`type: "array"` 的 `items` 必填、`items` / `additionalProperties` 的值须是 JSON 对象等适用性判据归「具名容器类型…」条，仍落 ⑨ 内。本判据是**值域谓词**，MUST NOT 被实现成第二套形状判定——`shape_of` / `def_shape` 的判序与「形态判定只做一次」的纪律逐字不变。
- **G2 · 值位键集**：同一个谓词递归应用到**值位**。射程取中档 = 条目层 + 值位，MUST NOT 扩到全文档任意对象（`properties.<k>` 已由形态白名单封、`x-function` 内层按既有纪律是自由形状）。值位键 MUST ⊆ 值位允许集，值位 `type` MUST ∈ 值位 `type` 值域 ∪ 缺省；值位 `enum` **数组** MUST 被拒（条目层已退役、值位此前漏了）并给出路「写 `oneOf` + `const` 分支」；构图族与约束族沿用 G1 的族别文案。值位 `type` 的**数组形态**按非 `null` 项判结构键适用性（既有 18 处可空数组 `["array","null"]` 不误伤）。
- **值位根 SHALL 枚举式给出，MUST NOT 纯递归**（`x-function` 内层自由形状：纯递归会把 `params[]` 元素的 `name` / `async` 当未知键拒掉；`extends` 到「碰到对象就判」的形态一律不接受）：

```text
R1 模块 op        properties.<k>.x-function.params[].schema / .returns
R2 条目成员       $defs.<T>.properties.<f>   ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns 是根；
                                              否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns
R5 union 分支     条目层 oneOf / anyOf 的每个分支（同是值位：分支走同一 value_type 渲染）
R6 数组元素位     $defs.<T>.items（对象形态）→ 值位 schema（本变更新增）
R7 字典值位       $defs.<T>.additionalProperties（对象形态）→ 值位 schema（本变更新增）

visit_value 的递归下行口（四个，不是三个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

- **G3 · `$ref` 条目的谓词单点化 + 本地 alias 判死**：`$defs` 带 `$ref` 的条目即**透传条目**，兄弟键 MUST ⊆ 注记集（`{ "$ref": …, "description": "…" }` 合法），任何结构关键字并存即 `ApiError`（文案并列注记集）；`$defs` 条目的 `$ref` MUST 指向**外部契约文件**，指向本文件 `#/$defs/<名>` 即 `ApiError`（同文件复用直接写 `$ref`，别名无落点——两渲染器对本地 alias 零字节）。同一条兄弟键纪律也覆盖**值位**：值位带 `$ref` 时其余键 MUST ⊆ 注记集（`{"$ref": …, "type": "null"}` 一类即拒——渲染器只读 `$ref`，其余键会被静默丢）。真值只有一个谓词（含 `$ref` ∧ 其余键 ⊆ 注记集），六处消费点（`Contract::from_schema` 的 `types` / `reexports` 二分、`declared_types`、`local_defs`、`reexport_defs`、`def_shape`、`dto` 的 `assets.interface` 二分）MUST 共用；渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。
- **G4 · `oneOf` 与 `anyOf` MUST NOT 并存**：两层同判。今天两层各有一套静默优先级（条目层 `oneOf.or_else(anyOf)`、值位 `anyOf.or_else(oneOf)`）——同一份 schema 在两处含义不同，且落后的那一支整段丢。并存即 `ApiError`，出路「只留一个」。
- **判序（落点固定，MUST NOT 调换）**：G3 是**既有 ②（`$ref` 形态与兄弟键）的改写**，落点不变（嵌套 `$defs` 之后、`x-class` 分支之前）；G1 / E / G2 / G4 四条新判据排在**既有五条 `$defs` 规则、`x-class` 骨架分支与封闭词表三判之后**、`verify_class_key_positions` 与降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。同一层内先判 `type` 值域（E）再判键集（G1）——`type` 一旦被判死，容器键的适用性文案就不是首要问题；G4 在两层各判一次（随所在层的键集判据同趟）；**结构键适用性**（`items` / `additionalProperties` / `properties` / `required` 与 `type` 的匹配、条目层 `properties` ∧ `additionalProperties` 互斥、`oneOf` / `anyOf` 独占形状位）紧随 G4、G2 值位键集与新增两值位根（R6 / R7）最后。**闸数仍九道**：新规则落 ⑨，MUST NOT 新增第十道闸。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中**骨架分支**（文案讲「与类语义互斥」）；非 `x-class` 的**对象型** `additionalProperties` 在本变更后合法（具名 map 条目），**布尔** `false` 由适用性表拒（文案「值须是 JSON 对象」）。两族文案 MUST NOT 合并成一句。
- **已知静默清单（债表：本变更只关其中一部分）**——四子闸落地后仍**允许但不产产物**或**结构上碰不到**的形态 SHALL 在此登记；新增静默 MUST 先登记再放行：

| 层 | 形态 | 今天 | 本变更后 | 归属 |
|---|---|---|---|---|
| L1 | 值位内联 object（匿名 struct） | `serde_json::Value` / `Record<string, unknown>` | **不变**（写闸放行） | 协议内合法，渲染补齐属后续变更 |
| L1 | 值位 `oneOf` / `anyOf` 无可空分支（多类型联合） | `serde_json::Value` / `unknown` | **不变** | 载荷联合的线形态未定义（既有留白），本变更只放行可空联合 |
| L1 | `x-function` 内层未知键（`param` 抄成 `params`） | 静默零参 | **不变** | 内层自由形状的既有纪律；独立变更 |
| L1 | `x-class` 的「至少一条构造通路」 | 零判据、零警告 | **不变** | 跨元素事实，判定面本期缺席 |
| L1 | 值位 `{properties, additionalProperties}` 并存（`properties` 被 `value_type` 丢） | 静默 | **不变** | 旧 L1 债，本期不动（同形态在**条目层**已由适用性表拒） |
| L2 | `oneOf` 与 `anyOf` 并存 | 落后一支整段丢 | **关**（G4） | 本变更 |
| L2 | `default` / `const` 在其触发形态之外（非封闭枚举 / 非 union 分支） | 零消费者 | **不变** | 键-形态组合面，收益递减 |
| L2 | `minimum` / `maximum` 不在 `type: "integer"` | 零消费者 | **不变** | 同上 |

- **明确不做**：不给构图关键字补渲染（那是「加继承」，属姊妹篇）；不动 `shape_of` / `def_shape` 判序（新闸是键集 / 值域 / 适用性谓词，不推形态）；不新增 `ArchiApiFindingKind` 值（错误在装载期死，判据仍十值）；**「不给非 `x-class` object 补 map / array 渲染」一条在本变更反转**——条目层 `array` / `map` 的渲染归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」，本条只钉校验面。

#### Scenario: 条目层未知键按族拒收

- **WHEN** 分别把 `allOf` / `not` / `if` / `patternProperties` / `pattern` / `format` / `minItems` / `multipleOf` 写进一个 `$defs` 条目
- **THEN** 每次均 `ApiError` 且文案点名 `$defs.<T>.<key>` + 族别（构图 / 约束）+ 一条可执行出路；允许集内的键**按形状族**各自成条目时通过（对象族 `type` + `properties` + `required`、数组族 `type: "array"` + `items`、map 族 `type: "object"` + `additionalProperties`、封闭词表族 `oneOf` + `default`、类族 `x-class` + `x-constructor` + `x-static`、标量族 `type` + 数值界、注记键各自可叠加）——MUST NOT 把 `type` + `properties` + `oneOf` + `x-class` 全塞进一条目断言 Ok（union 独占形状位由适用性表拒）

#### Scenario: 条目层容器形态与 `type` 值域各自可判

- **WHEN** 分别写条目层 `type: "array"` 缺 `items`、条目层 `type: "array"` 带 `properties`、条目层 `type: "object"` 带 `items`、条目层 `type: "object"` 带布尔 `additionalProperties: false`、条目层 `type: "null"`、条目层 `type: ["object", "null"]`
- **THEN** 六次均 `ApiError`：前四条按适用性表报错（缺 `items` / `type` 与成员键错配 / 值须是 JSON 对象），后两条按 `type` 值域报错（nullable 只属值位）；四族文案互不相等；把前四条各换成 `{"type":"array","items":{"type":"string"}}` / `{"type":"object","additionalProperties":{"type":"string"}}` 两个合法容器条目后通过（见「具名容器类型…」条）

#### Scenario: 值位七个根与四个下行口同判

- **WHEN** 分别把 `allOf` 写进 `properties.<k>.x-function.params[].schema`、`.returns`、`$defs.T.properties.<f>`（数据字段）、`$defs.T.properties.<f>.x-function.returns`（函数指针字段）、`$defs.T.x-constructor.x-function.params[].schema`、`$defs.T.x-static.<名>.x-function.returns`、`$defs.T.oneOf[0]`（载荷分支）、`$defs.T.items`（数组元素位）、`$defs.T.additionalProperties`（字典值位），以及三层嵌套字段（`properties.a.properties.b.allOf`）
- **THEN** 十次均 `ApiError` 且 pointer 逐处点名；同一份 schema 里 `x-function` 内层的 `params[].name` / `async` / `owner` **不被**判为未知键（值位根是枚举而非纯递归）

#### Scenario: 值位合法形态放行

- **WHEN** 写值位 `{"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}`（内联 object）、`{"type": "array", "items": {"type": "string"}}`、`{"type": "object", "additionalProperties": {"type": "string"}}`、`{"$ref": "#/$defs/T", "description": "注记"}`、`{"type": "string", "minimum": 0}`、`{"type": "null"}`、`{"type": ["string", "null"]}`、`{"x-common": {"note": "错误面"}, "outcome": {"type": "string"}}`（`Outcome` 信封）
- **THEN** 八者全过写闸；内联 object 的产物仍是兜底（`serde_json::Value` / `Record<string, unknown>`）——「允许但无产物」由 L1 登记，MUST NOT 被读成渲染已支持；`outcome` 键经规则表派生而合法（`bootstrap` 的草稿含它时同样可落盘），把规则名换成表外键（如 `{"result": …}`）即 `Err`

#### Scenario: `$ref` 条目与本地别名

- **WHEN** 分别写 `{"$ref": "<相对前缀>Child.schema.json#/$defs/Y", "description": "别名注记"}`（注记 + 透传）、同一 `$ref` 再加 `"type": "object"`、`{"$ref": "#/$defs/A"}`（本地别名）
- **THEN** 第一条通过且被判为**透传条目**（`types` 面零、`reexports` 面有它、生成物零本地定义）；第二条 `ApiError` 且文案并列注记集；第三条 `ApiError` 并给出路「同文件复用直接写 `$ref`，别名无落点」

#### Scenario: `oneOf` 与 `anyOf` 并存两层同拒

- **WHEN** 分别写条目层同带 `oneOf` 与 `anyOf`，以及值位 `{"oneOf": [...], "anyOf": [...]}`
- **THEN** 两次均 `ApiError`，文案点名并存的两键与「只留一个」的出路；只剩一个时两侧照旧渲染（条目层封闭枚举 / 值位可空联合）

#### Scenario: 判序不遮蔽既有规则

- **WHEN** 分别构造「嵌套 `$defs` + `allOf`」「`x-class` 缺 `type` + `allOf`」「条目顶层 `enum` + `allOf`」「`x-class` + `additionalProperties`」
- **THEN** 四次分别先报嵌套 `$defs` / `x-class` 缺 `type` / `enum` 退役 / 「与类语义互斥」，新子闸零遮蔽；各自单独去掉既有违例后，才落到 G1 / E 的文案

#### Scenario: 存量零回归

- **WHEN** 对在盘的 13 份 `<叶段>.schema.json` 与 `archi/tests/corpus/**` 的 schema 逐份跑 `validate_schema`
- **THEN** 全 `Ok`（条目层键集六种、值位键集六种、条目层 `type` 全 `object`，逐项 ⊆ 允许集）；`.i.rs` / `.i.ts` 逐字节不变

## Module Contract

### 模块增量：条目层具名容器与结构键适用性（archi-named-array-type-export）

涉及模块：`Backend.Core.Archi`（规则 / 渲染 / 分类 / DTO 文档改动，模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`）、`Desktop.GeneratedBindings`（`bindings:export` 再生，仅文档注释行随动，模型声明 path = `./packages/desktop/src/types/generated/`）；其余模块零代码改动。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/schema.rs` | 契约校验单点（`validate_schema` 九道闸，闸数不变） | 允许集常量：`ENTRY_TYPE_VALUES` + `"array"`；`ENTRY_STRUCTURAL_KEYS` + `"items"` + `"additionalProperties"`；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役。新增**适用性表**判据（条目层与值位同判，落 ⑨：判序 E → G1 → G4 → 适用性 → G2 值位根）：`items` / `additionalProperties` / `properties` / `required` 与 `type` 的匹配（`type` 必填）、`items` 必填且值须对象、`additionalProperties` 值须对象（布尔 `false` 拒）、条目层 `properties` ∧ `additionalProperties` 互斥、`oneOf` / `anyOf` 独占形状位（同层禁 `type` / `properties` / `required` / `items` / `additionalProperties`）、`type: "string"` + `properties` 拒。`verify_value_positions` 新增 `items` / `additionalProperties` 两个值位根（R6 / R7）→ `visit_value`；`visit_value` 内加同一条适用性谓词（数组形态 `["array","null"]` 按非 `null` 项归一）。`verify_degraded_marks` / `collect_nested_refs` 零改动；闸数仍九道 |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染 | `shape_of` 在 union / 标量判定之间加容器分支（`type=="array"` ∨ `type=="object"` ∧ 对象型 `additionalProperties`）→ **复用 `Shape::Newtype`**；`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`（标量四值结果逐字不变；容器出 `Vec<T>` / `BTreeMap<String, T>`）；`scalar_type` 删除；`is_unit_object` / `is_zero_field_object` 收紧（带 `additionalProperties` 的 object 不是零字段 object，避免 `constructible` 对元组结构体生成 `new()`）；`needs_map_import` / `eq_able` / `value_type` 零改动；facet 与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面，零 `Copy` / `Hash` / `Default`） |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染 | `type_block` 在 `interface_block` 之前加容器分支：`export type {name} = {value_type(definition, Position::Field, scope)};`（`value_type` / `array_of` 现成）；`is_scalar` / `scalar_type` 不动（容器分支绕开） |
| `crates/core/archi/src/api/mod.rs` | `def_shape`（`categories` 类目） | `def_shape` 判序 `reexport → class → union → array / map → scalar → object` 增 `array` / `map` 两臂（array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）；`union_choices` / `is_closed_enum` 与其余出口零改动 |
| `crates/core/archi/src/dto.rs` | `assets.interface` 文档面 | `ArchiInterfaceAsset.categories` 文档列举随动（六形状 → 八形状：+ `array` / `map`）；字段形状与 `interface_asset` 逻辑零改动 |
| `crates/core/archi/src/**/*_test.rs` | 测试随动（断言细则归 test-design） | `schema_test`：条目层 `type` 值域反例拆分（缺 `items` 拒 / 带 `items` 过）、「判序 E 先于 G1」用例翻转、「条目层允许集组合正例」按形状族拆组、「非类条目 `additionalProperties` 也错」翻转；`mod_test`：`def_shape` 六形态 → 八形态；`rust_test` / `ts_test` / `dto_test` 随动；语料金样只**新增** case |
| `packages/desktop/src/types/generated/bindings.ts`（`Desktop.GeneratedBindings`） | 生成物再生 | `bindings:export` 后仅 `ArchiInterfaceAsset` 文档注释行随动（八形状列举）；类型形状与 `bindings.zod.ts` 零差异 |

### Function: `crates/core/archi/src/api/schema.rs`（零新增公开出口）

| 函数 | 变化 | 语义 |
|------|------|------|
| `validate_schema(fqn, text)` | 零签名变化 | 九道闸仍一趟走完并产出 `Contract`；新判据全部落 ⑨ 内，写闸与装载期共用同一实现 |
| 适用性谓词与值位根（私有，命名归 dev-design） | 新增 | 适用性表（两层同判）与两个新值位根（`$defs.<T>.items` / `$defs.<T>.additionalProperties` → `visit_value`） |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|------|------|------|
| `validate_schema` 签名 | 零改动 | `(fqn, text) -> Result<Contract, ApiError>`；写闸与装载期仍调同一函数（新判据经它自动生效） |
| `ArchiApiFindingKind` / `severity()` / `category` / `REPORT_VERSION` | 零改动 | 仍十值 / 三档 / 七值 / `3`；本变更零新判据、零档位变化（错误在装载期死） |
| IPC 命令面 / DTO 类型形状 | 零改动 | 零字段新增、零新命令；`categories` 仍 `BTreeMap<String, usize>` / `Record<string, number>` |
| `crates/tools/archi-api-gen` / `packages/desktop/package.json` 三条命令串 | 零改动 | `generate` / `--check` / `bootstrap` 与 `api:export` / `api:check` / `check` 逐字不变（`version` 按纪律 patch +1） |
| `.dev-team/architecture/models/**` 存量 `.schema.json` | 零改动 | 存量零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象（实测零回归） |
| `views/architecture/components/dashboard/api-panel.tsx` | 零改动 | 徽章为 `Object.entries(asset.categories)` 泛型渲染，八键自动成立 |
