# 设计: archi-named-array-type-export

> **输入**：`proposal.md`（范围 / 决策表 / AC-1…AC-9）与三份能力 delta spec（`desktop-archi-api` / `desktop-archi-agent` / `desktop-ipc-type-bindings`）；代码锚点与存量读数经本相位实测复核（`archi_detail` / `archi_check` / 全仓 schema 与 corpus 扫描）。
> **本相位落盘（回溯重做 · T14 对齐）**：本 change 的 `design.md` / `tasks.md` + 模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md` 一句改口（`契约面` 段「数组与 map 没有具名落点，只出现在值位」被本变更推翻，按契约写面同批订正；见「契约资产」行 / C7 / Q4）。**零源码、零模型声明、零接口定义 / 生成物改动**：`.dev-team/architecture/graph/model/*.toml` 逐字不动；`Archi.schema.json` 逐字不动（**契约面零增量**：`properties` 45 键 = 9 op + 36 类型导出、`$defs` 157 项零增删）；`lib.i.rs` 不重生成（源未变，`archi_contract(generate)` 幂等零写）；本相位不调 `archi_element` / `archi_relation`。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 2 组 | 与模型归属一致（`archi_detail` 读数），零重分组：`Backend.Core.Archi`（`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`api = declared`、`Archi.schema.json` 在盘）；`Desktop.GeneratedBindings`（`kind = module`、`entry = none`、`path = ["./packages/desktop/src/types/generated/"]`、`api = none`）。 |
| `### 禁止修改模块` 4 组 | 经 `archi_detail` 覆盖范围翻译为文件（见 `### 禁止修改文件`）：`Backend.Infra.AgentRuntime` / `Backend.Infra.ArchiRuntime` / `Backend.Shell` / `Desktop.Views.Architecture`。**全部零改动**，不入变更清单。 |
| 拓扑零改动 | 不新建元素、不新增 / 不改边；`.dev-team/architecture/graph/model/*.toml` 逐字不动（`archi_element` / `archi_relation` 零调用；AC-9）。 |
| 回溯对齐（T14 · 本次重做的因） | 上一版在「公共函数 / API」「类型定义」两表把 crate 内面函数 / 私有类型标为新增 / 修改并记「不适用（无契约增量）」——`Archi.schema.json` 在盘且非空（9 op / 157 `$defs` / `properties` 45 键），该「不适用」被判不成立（不适用空 / 缺失降级）。本版按回溯出路②「按无契约增量口径把 crate 内面移出两表并明写原因」对齐：两表只留与接口协议**同名 / 同签名 / 同类型**的契约面条目（现仅 `ArchiInterfaceAsset` 一行）；crate 内面条目移入独立小节「crate 内面改动（非契约面）」，逐条写明「不在 `properties` 导出面 ⇒ 协议无对应 op / 具名类型 ⇒ 无契约增量（不是接口定义缺行）」。 |
| 契约资产 | **接口定义零增量**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 本变更**全程不动**——`properties` 45 键（9 op + 36 类型导出）/ `$defs` 157 项零增删、零签名 / 类型变化（AC-8 要求 `api:export` 后 `.i.rs` / `.i.ts` 零 diff；`lib_test.rs` 的 45 / 157 零增删断言不动；改 description 会牵动 `lib.i.rs` 注释行，见 Q2）。**模块文档 `Archi.md` 同批一句改口**（C7）：`契约面` 段「两层 `type` 值域不对称：条目层是具名类型（数组与 map 没有具名落点，只出现在值位）」被本变更推翻（条目层开放具名容器 array / map）——上一版「零六形状枚举表述，无受影响面」只查了 categories 枚举、漏了该句；按 dev-design 契约写面同批订正（proposal 的 `doc = 无` 随之显式修订，见 Q4 / C7）。`lib.i.rs` 不重生成（源未变；本相位实测 `archi_contract(generate)`：`written = []` / `conflicts = []` / `unchanged` 15 份）。 |
| 接口面口径 | `Backend.Core.Archi`：接口定义 `Archi.schema.json` **在盘且非空**（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项），是模块的唯一导出面（模型的「公共面」只看 `properties` 键）；**本变更契约面零增量**（9 op 与 157 `$defs` 同名 / 同签名 / 同类型、零增删）。本变更的全部改动落在 **crate 内面（非契约面）**——改动 / 新增的函数与私有类型都不是 `properties` 的导出键（无 `x-function` op、无同名 `$ref` 导出），按无契约增量口径**移出**「公共函数 / API」与「类型定义」两表（逐条登记与原因见「crate 内面改动（非契约面）」小节）。`Desktop.GeneratedBindings`：`api = none`，显式无接口面（不写 schema）。 |
| 存量读数（本相位实测） | `archi_check`：`status = warnings` / `passed = true` / `errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列全空；聚合 warn：`undeclaredDependency 28` / `apiEntryMissing 30` / `apiUndeclared 1` / `docMissing 24` / `schemaMissing 22`；`modelWarnings`：`apiWithoutPath` 6 条。与 proposal 记的 26 / 9 / 2 口径不同（存量噪声的聚合口径漂移，非本变更引入，见 Q3）；实现相位以实测为基线比对「不新增」。 |
| 存量扫描（本相位实测） | 全仓 25 份 `*.schema.json` + 33 份 corpus schema 对适用性表命中**恰 1 处**：`Store.schema.json` 的 `$defs.SessionEventRecord.properties.event` 在**值位**带 `additionalProperties: true`（布尔）。见 **Q1** 裁决（值形状判据只判条目层 ⇒ 该存量零回归，AC-8）。其余：零 `items` 非对象 / 零值位 `properties` 无 `type` / 零 `required` 无 `type` / 零 union 与结构键同对象 / 零条目层 `array` 或对象型 `additionalProperties`。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 条目层容器校验 | C1（允许集 + `type` 值域扩面 + 适用性表 + 专属文案退役 + 两族文案分立）；`x-class` 骨架分支先行保持（`x-class` + `additionalProperties` 命中「与类语义互斥」、`x-class` + `items` 命中「必须是 object」）；`verify_mirror` 零改动 |
| AC-2 适用性表两层同判 | C1（`verify_key_applicability` 的 union 独占形状位 + `type` 匹配两层同判；值位 `["array","null"]` 按非 `null` 项归一；值形状判据条目层专判——Q1） |
| AC-3 新值位根与全深度面 | C1（`verify_value_positions` 增 R6 / R7）；`verify_degraded_marks` / `collect_nested_refs` 零改动（已全深度） |
| AC-4 判定树与闸数 | C1（判序 E → G1 → G4 → 适用性 → G2 值位根；闸数九道；`VALUE_ONLY_KEYS` 与「在条目层没有落点」源串零命中；`validate_schema` 签名不变） |
| AC-5 Rust 产物 | C3（复用 `Shape::Newtype`；`value_type` 取代 `scalar_type`；`is_unit_object` / `is_zero_field_object` 收紧；`needs_map_import` / `eq_able` / `value_type` 零改动） |
| AC-6 TS 产物 | C4（`type_block` 容器分支走 `value_type` / `array_of`） |
| AC-7 分类与 DTO | C2（`container_shape` 单点 + `def_shape` 八臂；`dto.rs` 文档列举八形状）；C6（`bindings:export` 仅 `ArchiInterfaceAsset` 文档注释行随动；`bindings.zod.ts` 零差异；前端 `api-panel.tsx` 零改动） |
| AC-8 存量零回归与测试随动 | C5（既有断言随动）；C6（全仓 schema 过 `validate_schema`；`api:export` 后 `.i.rs` / `.i.ts` 零 diff；corpus 新 case 归测试相位只新增） |
| AC-9 规格与版本纪律 | C6（`package.json` patch +1；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行不随动；三份 `openspec/specs/` 随 delta 归档合并；`archi_check` 不新增错；模型声明文件逐字不动）；C7（契约资产对齐：`Archi.schema.json` 逐字不动、`Archi.md` 一句改口） |

## 架构组件 (Architecture Components)

### C1 · 契约校验：条目层具名容器 + 结构键适用性表 + 两个值位根（`packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`）

- **职责**：把「具名容器类型」写进 ⑨（复用三闸）内的统一判据——条目层允许集扩 2 键、`type` 值域扩 1 值、适用性表（两层同判 + 条目层值形状附加）、两个新值位根（R6 / R7）；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役；闸数仍九道、`validate_schema` 签名不变。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`（唯一实现；私有 helpers + 文案）。
- **依赖**：既有 `contract::{ANNOTATION_KEYS, is_annotation_key}`、`super::meta` / `protocol_key`；零新依赖、零读盘（`validate_schema` 仍纯函数）。
- **技术**：常量派生文案（`entry_allowlist()` 由 `ENTRY_STRUCTURAL_KEYS` ∪ `ANNOTATION_KEYS` 自动跟随）；私有 `enum Layer { Entry, Value }` 承载两层差异；`normalized_type` 做值位数组形态归一。
- **要点**：
  - 常量：`ENTRY_STRUCTURAL_KEYS: [&str; 14]` → `[&str; 16]`（追加 `"items"` / `"additionalProperties"`；doc 逐键消费者补 `items · additionalProperties → shape_of / def_shape / value_type（具名容器：array / map newtype）`，删「刻意不含」段）；`ENTRY_TYPE_VALUES: [&str; 5]` → `[&str; 6]`（追加 `"array"`，doc 六值 + nullable 仍只属值位）；删 `VALUE_ONLY_KEYS` 常量与 `verify_entry_key_set` 的专属文案分支。
  - 文案改口：`verify_entry_type` 并列六值、出路「条目层容器写 `items`（`type: "array"`，必填）/ 对象型 `additionalProperties`（`type: "object"`）；可空仍只写值位」；`verify_entry_key_set` 的通用族文案出路不再引「容器写值位」；`x-class` + `additionalProperties` 的出路 ① 括注「条目层的 map 形态本期不渲染」改为「去掉 `x-class` 变具名 map 类型（`type: "object"` + 对象型 `additionalProperties` ⇒ newtype `BTreeMap<String, T>`）」（与适用性表的「值须是 JSON 对象」族文案仍分立）。
  - 新增私有判据（命名归设计，实现可改文案、不可改判据）：
    - `enum Layer { Entry, Value }`；
    - `fn normalized_type<'a>(object: &'a Map<String, Value>, layer: Layer) -> Option<&'a str>`：`Entry` 只认字符串形态（条目层数组形态已被 E 拒）；`Value` 认字符串形态 ∪ 数组形态的唯一非 `null` 项（`verify_value_type` 已先判恰一个非 `null` 项）——既有 18 处 `["array","null"]` 归一 `array`，不误伤；
    - `fn verify_key_applicability(pointer: &str, object: &Map<String, Value>, layer: Layer) -> Result<(), ApiError>`，判序固定：
      1. **union 独占形状位**（两层同判）：含 `oneOf` 或 `anyOf` 时，同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties`（`description` / `default` / 注记可并存；`oneOf` ∧ `anyOf` 互斥仍由既有 G4 先判）；
      2. **`type` 匹配**（两层同判）：`items` ⇒ 归一 `type == Some("array")`；`additionalProperties` / `properties` / `required` ⇒ 归一 `type == Some("object")`；`type` 缺省或错配即拒（pointer 点名 `.type` 与成员键）；
      3. **条目层附加**（仅 `Layer::Entry`）：`type == "array"` ⇒ `items` 必填且其值须 JSON 对象；`additionalProperties` 值须 JSON 对象（布尔 `false` / `true`、数组皆拒——AC-1 点名 `false`）；`properties` ∧ `additionalProperties` 互斥（fail-closed）。**`Layer::Value` 不判值形状**（Q1 裁决：`Store.schema.json` 值位 `additionalProperties: true` 零回归；值位 `{properties, additionalProperties}` 并存维持旧 L1 静默）。
      - 文案统一含可辨族别词「结构键适用性」+ pointer + 一条可执行出路；与 `x-class` 骨架「与类语义互斥」族、G1 构图 / 约束族互不相等。
  - `verify_defs` 逐条目判序：`verify_entry_keys(name, definition)?`（E → G1 → G4）之后、`verify_value_positions(name, definition, &protocol)?` 之前调 `verify_key_applicability(&format!("$defs.{name}"), definition, Layer::Entry)?`。
  - `visit_value`：`verify_union_exclusivity(pointer, object)?` 之后、四个下行口之前调 `verify_key_applicability(pointer, object, Layer::Value)?`。
  - `verify_value_positions`：新增两个值位根（与 R2–R5 并列）——**R6** `$defs.<T>.items`（对象形态）→ `visit_value(&format!("$defs.{name}.items"), items, protocol)`；**R7** `$defs.<T>.additionalProperties`（对象形态）→ `visit_value(&format!("$defs.{name}.additionalProperties"), values, protocol)`；非对象形态不下降。
  - `verify_defs` / 模块头 doc：判序表补「适用性」一步（E → G1 → G4 → 适用性 → G2 值位根）与 R6 / R7；保留既有 needle（`⑨ 复用三闸`、G1–G4、`值域`、`键集封闭`、`骨架判据`、`两键形态`、`落点`），**零 `⑩`**。
  - **零改动**：`validate_schema` 签名；`verify_degraded_marks`（全深度）/ `collect_nested_refs`（全深度）/ `verify_closed_vocabulary` / `verify_class_members` / `verify_class_key_positions` / `verify_union_exclusivity`（G4）；`verify_mirror`；`Contract::from_schema`（容器条目无 `$ref` ⇒ 按 `is_reexport_entry` 二分自动落 `types`）。

### C2 · 分类单点与 DTO 文档（`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` / `src/dto.rs`）

- **职责**：容器条目判据单点 + `def_shape` 八臂 + `ArchiInterfaceAsset` 文档列举随动。
- **依赖**：C1 对容器两形态的定义同源；`dto::interface_asset` 单点消费 `def_shape`（逻辑零改动）。
- **技术**：`pub(crate)` 单点 predicate（与 `union_choices` / `is_closed_enum` 同形、同位置），三处形状判定（`rust::shape_of` / `ts::type_block` / `def_shape`）共用——MUST NOT 三份判据。
- **要点**：
  - `api/mod.rs` 新增 `pub(crate) fn container_shape(definition: &Value) -> Option<&'static str>`：`Some("array")`（`type == "array"`）/ `Some("map")`（`type == "object"` ∧ 对象型 `additionalProperties`）/ `None`（其余）。
  - `def_shape`：union 块之后（`scalar` 之前）插 `if let Some(shape) = container_shape(definition) { return shape; }`；判序固定 `reexport → class → union → array / map → scalar → object`；doc 改八形态。
  - `dto.rs`：`ArchiInterfaceAsset` 类型级 doc 的 `categories` 列举在既有六项后追加 `array` / `map`（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`，零值键可省）；字段 doc、`interface_asset` 逻辑、`ArchiInterfaceAsset` 字段集与类型形状**零改动**（`categories` 键序 BTreeMap 字典序）。
  - **零改动**：`union_choices` / `is_closed_enum` / `interface_abstract`（其「六形态判读」是 `abstract` 状态面，不是 `categories` 形状分布，不动）。

### C3 · Rust 渲染（`packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs`）

- **职责**：容器条目渲染为 newtype 元组结构体（`pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);`），facet 与标量 newtype 同形；收紧零字段 object 判据。
- **依赖**：C2 的 `crate::api::container_shape`（容器判据单点）；既有 `value_type` / `eq_able` / `needs_map_import`。
- **技术**：复用 `Shape::Newtype` 臂（零新形态）；`value_type(definition, Position::Field, &common)` 对 array / object 值位现成；`facets(Shape::Newtype)` = `Debug, Clone, PartialEq` + 条件 `Eq` + wire=true（`serde_shape` 走 `_` 臂 ⇒ 零 `#[serde]`）。
- **要点**：
  - `shape_of`：union 分支之后、`is_scalar` 之前插 `if crate::api::container_shape(definition).is_some() { return Shape::Newtype; }`；doc 判序改「union → 容器 → 标量 → 零字段 object → struct」。
  - `type_block` 的 `Shape::Newtype` 臂：`scalar_type(object).unwrap_or("String")` → `value_type(definition, Position::Field, view.common)`（标量四值 `String` / `i64`·`u32`·`u64`·`i32` / `f64` / `bool` 逐字不变；array 出 `Vec<T>`、map 出 `BTreeMap<String, T>`）。
  - 删 `scalar_type`；同批改两处 doc 提及（`value_type` 的「宽度与 `scalar_type` 同源」→「宽度与 `integer_type` 同源」；`integer_type` 的「[`value_type`] 与 [`scalar_type`] 共用」→「`value_type` 单点」）——`rust.rs` 内 `scalar_type` 零命中（AC-5）。
  - `is_unit_object` / `is_zero_field_object` 收紧：加 `&& !object.contains_key("additionalProperties")`（带 `additionalProperties` 的 object 不是零字段 object）；否则 `is_zero_field_object` 把 map 条目收进 `constructible` ⇒ 对元组结构体产 `impl Labels { pub fn new() -> Self { Self } }`（编译错）。
  - **零改动**：`needs_map_import`（`BTreeMap<` 自动补 import）、`eq_able`（array 看元素 / map 看值 / `$ref` 环守卫）、`value_type`、`facets` 的 `Shape::Newtype` 臂、`serde_shape`、`render` 签名。

### C4 · TS 渲染（`packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs`）

- **职责**：容器条目渲染为类型别名（`export type Tags = string[];` / `export type Labels = Record<string, string>;`）。
- **依赖**：C2 的 `crate::api::container_shape`；既有 `value_type` / `array_of`（`(T | null)[]` 括号处理现成）。
- **技术**：`type_block` 加容器分支，`value_type(definition, Position::Field, scope)` 一次产出。
- **要点**：
  - `type_block`：`if crate::api::container_shape(definition).is_some() { return format!("export type {name} = {};\n", value_type(definition, Position::Field, scope)); }`——置于 `interface_block` 之前（`is_scalar` 分支之后即可；适用性表保证 union 与容器键不兼容，与 union 分支的先后等价）。
  - **零改动**：`is_scalar` / `scalar_type` / `interface_block` / `value_type` / `array_of` / `class_blocks` / `render` 签名。

### C5 · 既有断言的同批随动（`schema_test.rs` / `mod_test.rs` / `dto_test.rs` / `rust_test.rs`）

- **职责**：实现批内把因判据 / 判序 / 形态数变化而失效的**既有断言**改到新事实（新增用例归测试相位，不在此列）。
- **文件 / 条目**：
  - `packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs`：`verify_defs条目层type值域反例`（值域文案五 → 六值；`"array"` 移出该组，改按适用性表断言「缺 `items` 拒」）；`verify_defs条目层判序先判type值域`（`{"type":"array","items":…}` 翻 `Ok`，判序用例改用仍违例的 `type: "null"` + `items` / `allOf`）；`verify_defs条目层值位族错位`（专属文案已删——覆面为适用性表：`type: "object"` + `items` 错配拒 / 对象型 `additionalProperties` 过 / 布尔 `additionalProperties: false` 拒）；`verify_defs两族文案分工`（非类条目对象型 `additionalProperties` 现 `Ok` = 具名 map；两族分立改在「适用性表值须 JSON 对象」（布尔）与「与类语义互斥」（`x-class`）之间断言）；`verify_defs的additional_properties四形态互斥`（`x-class` 四形态仍全拒，出路文案随「去掉 `x-class` 变具名 map 类型」改口，「不渲染」措辞删）；`verify_defs四子闸判序不遮蔽` ④（非类条目 + `additionalProperties: false` → 适用性表文案）；`verify_defs条目层允许集组合正例`（按形状族拆组：对象族 / 数组族 `type`+`items` / map 族 `type`+`additionalProperties` / 封闭词表族 `oneOf`+`default` / 类族 `x-class`+`x-constructor`+`x-static` / 标量族 `type`+数值界 / 注记叠加——MUST NOT 再全塞一条目）；`schema闸数与doc含四子闸`（保留既有 needle，零 `⑩`）。
  - `packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`：`def_shape可见性与六形态` → 八形态（补 array / map 两例；`pub(crate)` 恰一处定义断言保留）。
  - `packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`：`接口形状分布六键同源` → 八键（`$defs` 夹具增 array / map 两条 ⇒ 八键各 1、`types` 计数 5 → 7、键序字典序）。
  - `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs`：`choice_payload零残留且单通路` 的 doc 与断言文案（去 `scalar_type` 提及；`"i64"` 计数仍 2：`value_type` + `integer_type`）。
- **约束**：只改既有断言 / 夹具 / 文案；新增用例（含新 corpus emit case 与 `EMIT_CASES` 登记、新金样 `DESKTOP_GOLDEN_REWRITE=1` 仅用于新 case）归测试相位；`tests/golden_test.rs` 既有 case 零回归（存量零适用性表命中）。

### C6 · 版本、绑定再生与收口（`packages/desktop/package.json` / `Desktop.GeneratedBindings`）

- **职责**：版本纪律落点；`bindings:export` 再生（仅注释行随动）；AC-8 / AC-9 收口核对。
- **文件**：`packages/desktop/package.json`（`version` `0.7.99` → `0.7.100`，唯一改动键；`src-tauri/tauri.conf.json` 的 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 不随动）；`packages/desktop/src/types/generated/bindings.ts`（经 `pnpm run bindings:export` 再生：仅 `ArchiInterfaceAsset` 文档注释行随动，类型形状零变化；`bindings.zod.ts` 零差异；生成物 MUST NOT 手改）。
- **收口**：全仓 `*.schema.json` + `corpus/**.json` 过 `validate_schema`（含 `Store.schema.json` 的 `additionalProperties: true`——Q1）；`api:export` 后 `.i.rs` / `.i.ts` 零 diff（含 `lib.i.rs`）；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列空；模型声明文件 / `Archi.schema.json` / `lib.i.rs` 逐字不动（`Archi.md` 的一句改口已在 dev-design 相位落盘，见 C7，实现相位零改动）。

### C7 · 契约资产对齐：接口协议零增量 + 模块文档一句改口（`.dev-team/architecture/models/Backend/Core/Archi.md`）

- **职责**：把「修改意图为行为变化的模块」与接口协议的对齐关系钉死——接口定义 `Archi.schema.json` **零增量**（9 op / 157 `$defs` / `properties` 45 键逐字不动，保 AC-8 的 `.i.rs` / `.i.ts` 零 diff）；本变更改动的函数与私有类型全部属 crate 内面（非 `properties` 导出面），按无契约增量口径移出「公共函数 / API」与「类型定义」两表（逐条见「crate 内面改动（非契约面）」小节）；模块文档 `Archi.md` 里被本变更推翻的一句同批改口。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.md`（**唯一改动的契约资产**，本相位已落盘：`契约面` 段「两层 `type` 值域不对称：条目层是具名类型（数组与 map 没有具名落点，只出现在值位）」改口为「条目层六值 + 具名容器 array / map 落点（`type: "array"` + `items`（必填）/ `type: "object"` + 对象型 `additionalProperties`）+ 结构键适用性两层同判（值形状判据只在条目层）」）；`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（**零改动**）；`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（**零改动**，不重生成）。
- **依赖**：C1（条目层容器 / 适用性表判据）与 C2（`categories` 八形状）——文档改口与判据同口径；无新增依赖。
- **技术**：`Archi.md` 是手写真相的纯散文（无结构、读面零解析），只改一段不变量表述，段名 / 体量锚不变；接口协议不改 ⇒ 生成物 `archi_contract(generate)` 幂等零写。
- **要点**：上一版「`Archi.md` 零受影响表述」只查了 categories 六形状枚举、漏了这句「数组与 map 没有具名落点」（被本变更推翻）——proposal 的 `doc = 无` 随之显式修订（见对齐说明「契约资产」行 / Q4）；模型声明文件、接口协议、生成物逐字不动。

## 变更清单 (Change Inventory)

> **登记口径**：`*_test.rs` 是文件范围登记的一部分；既有断言的机械随动写进所在模块的文件表（同时作为所属源码任务的「同批随动」子句）；**新增用例**（含新 corpus emit case、`EMIT_CASES` 登记与新金样）归独立测试相位，本清单不列。
> **边界四态**：模块分组（下两组）= 实现相位要改的文件；`### 无归属` = 不属任何模块分组的文件；`### 禁止修改文件` = proposal 禁令经覆盖范围翻译的文件（零改动）；`### 公共函数 / API` 与 `### 类型定义` = 契约面（接口协议 `properties` 导出面）的跨组签名 / 类型汇总表（本次仅 `ArchiInterfaceAsset` 一行）；`### crate 内面改动（非契约面）` = 协议无对应 op / 具名类型的 crate 内面条目（按无契约增量口径移出契约两表，原因见该节）。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry.path` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`修改行为`（契约校验 / 渲染 / 分类的既有行为扩展与收紧——接受条目层具名容器、拒绝适用性表违例；**契约面零增量**：9 op / 157 `$defs` / 45 `properties` 零增删、零签名 / 类型变化，`Archi.schema.json` 逐字不动）
- **接口面**：**契约面零增量**——接口定义 `Archi.schema.json` 在盘且非空（9 op / 157 `$defs` / 45 `properties`），本次零新 op、零 `$defs` 增删 / 形状变化（`Archi.schema.json` 逐字不动；Q2）；改动全部落在 crate 内面（非 `properties` 导出面，逐条见「crate 内面改动（非契约面）」小节）

**新增文件**

<!-- 本模块零新增源文件：校验落既有 `api/schema.rs`，分类单点落既有 `api/mod.rs`，渲染落既有 `api/emit/{rust,ts}.rs`，文档列举落既有 `dto.rs`，测试落既有 sidecar。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | 允许集 / `type` 值域常量扩面；`VALUE_ONLY_KEYS` 与专属文案退役；`verify_entry_type` / `verify_entry_key_set` / `x-class` 出路文案改口；新增 `Layer` / `normalized_type` / `verify_key_applicability`；`verify_defs` 逐条目判序插适用性、`visit_value` 内同判；`verify_value_positions` 增 R6 / R7；doc 判序表与闸 ⑨ 表述随动（闸数九道） | C1（AC-1…AC-4）；`validate_schema` / `verify_degraded_marks` / `collect_nested_refs` / `verify_mirror` / `Contract::from_schema` 零改动 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` | 新增 `pub(crate) fn container_shape(definition: &Value) -> Option<&'static str>`；`def_shape` 在 union 块后插容器臂（判序 `reexport → class → union → array / map → scalar → object`）并改 doc | C2（AC-7）；`union_choices` / `is_closed_enum` 与其余出口零改动 |
| `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | `ArchiInterfaceAsset` 类型级 doc 的 `categories` 列举六 → 八（追加 `array` / `map`） | C2（AC-7）；字段 doc / 字段集 / `interface_asset` 逻辑零改动 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | `shape_of` 加容器分支（复用 `Shape::Newtype`）；`type_block` 的 Newtype 臂改 `value_type`；删 `scalar_type` 并改两处 doc 提及；`is_unit_object` / `is_zero_field_object` 收紧 | C3（AC-5）；`needs_map_import` / `eq_able` / `value_type` / `facets` 零改动 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs` | `type_block` 在 `interface_block` 之前加容器分支：`export type {name} = {value_type(…)};` | C4（AC-6）；`is_scalar` / `scalar_type` / `value_type` / `array_of` 零改动 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs` | 既有断言随动（见 C5 清单：type 值域反例拆 / 判序用例翻 / 值位族错位覆面 / 两族文案分工 / `additional_properties` 出路文案 / 判序不遮蔽 ④ / 允许集组合正例拆组 / 闸数 doc needle） | 同批随动（不新增用例） |
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` | `def_shape可见性与六形态` → 八形态（补 array / map 两例） | 同批随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs` | `接口形状分布六键同源` → 八键（夹具增 array / map；`types` 计数 5 → 7） | 同批随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs` | `choice_payload零残留且单通路` 的 doc / 断言文案去 `scalar_type` 提及（`"i64"` 计数仍 2） | 同批随动 |

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`；`resolvedEntry.absence = disabled`）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`纯重构`（公开面不变：类型形状与 `bindings.zod.ts` 零差异；仅生成物 `ArchiInterfaceAsset` 文档注释行随 `dto.rs` 文档列举随动）
- **接口面**：无接口面（`api = none`，不写 schema）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | **生成物**（经 `pnpm run bindings:export` 再生，MUST NOT 手改）：`ArchiInterfaceAsset` 的文档注释行随 `dto.rs` 文档列举改八形状；类型形状零变化 | C6（AC-7）；`bindings.zod.ts` 零差异（不列） |

### 无归属

| 路径 | 原因 | 本批动作 |
|---|---|---|
| `packages/desktop/package.json` | 不在任何元素的 `path` 覆盖内（`Desktop` 只覆盖 `src/`；`packages/desktop` 根无主） | 实现相位改 `version` patch +1（`0.7.99` → `0.7.100`，C6）；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行不随动 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 契约资产落点 `models/**` 不在任何元素覆盖内 | **本变更全程零改动**（契约面零增量：9 op / 157 `$defs` / 45 `properties` 零增删；AC-8 要求 `.i.rs` 零 diff）——`$defs.ArchiInterfaceAsset.description` 的六形状枚举文本登记为后续债（Q2） |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 同上 | **本相位已改（C7 · 契约写面同批）**：`契约面` 段「数组与 map 没有具名落点，只出现在值位」一句随本变更改口（条目层六值 + 具名容器 array / map 落点 + 结构键适用性两层同判）；上一版「无受影响面」只查了 categories 六形状枚举、漏了该句（proposal 的 `doc = 无` 显式修订，见 Q4） |
| `openspec/specs/desktop-archi-api/spec.md` / `desktop-archi-agent/spec.md` / `desktop-ipc-type-bindings/spec.md` | 能力基线（`openspec/specs/**` 不在任何元素覆盖内） | 归档时按 delta 合并（AC-9：`categories` 六键表述随 delta 归并成八键）；实现批不手改 |
| `openspec/changes/archi-named-array-type-export/**` | change 自己的文稿（默认 `exclude: openspec/**`） | 只读 / 本设计产物（`design.md` / `tasks.md`） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（**全部零改动**；确需改动走 Q 裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Infra.AgentRuntime` | `./packages/desktop/src-tauri/crates/infra/agent/` | 该目录下全部 83 个文件（`src/lib.rs`、`src/sdk/mount.rs`、`src/sdk/archi_tool.rs`、`src/sdk/archi_tool_test.rs`、`src/archi-knowledge.md` 等）——proposal 点名核对：`archi-knowledge.md` 无受影响表述；`archi_tool_test.rs` 的 `six_shape_root` 六形状夹具在零值键可省口径下仍出恰好六键，断言不翻面 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 该目录下全部 10 个文件（`Cargo.toml`、`src/lib.rs`、`src/lib.i.rs`、`src/api_artifacts.rs`、`src/api_artifacts_test.rs`、`src/report.rs`、`src/report_test.rs`、`src/runner.rs`、`src/runner_test.rs`、`src/lib_test.rs`） |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | 该目录下全部 50 个文件（IPC 命令面零改动：无新命令、无 DTO 字段变化，`categories` 仍 `Record<string, number>`） |
| `Desktop.Views.Architecture` | `./packages/desktop/src/views/architecture/` | 该目录下全部 57 个文件（`api-panel.tsx` 的 `Object.entries(asset.categories)` 泛型渲染，八键自动成立，零改动） |

### 公共函数 / API

> **本模块本次零契约面公共函数增量**：接口定义 `Archi.schema.json` 在盘且非空（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项），本变更 9 个 op 零增删、零签名变化（AC-8：`api:export` 后 `.i.rs` / `.i.ts` 零 diff）。本表只登记与接口协议**同名 / 同签名 / 同类型**的契约面条目——本次为空。本变更实际改动的函数（`validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `scalar_type` 删除）**没有一个是接口协议的 op**（`properties` 无同名 `x-function` 条目、也无同名 `$ref` 导出），属 **crate 内面（非契约面）**，按无契约增量口径**移出本表**——逐条登记与原因见下一节「crate 内面改动（非契约面）」。

<!-- 本表空 = 契约面公共函数零新增 / 修改（9 op 零增删）；crate 内面函数不入本表（见「crate 内面改动（非契约面）」）。 -->

### 类型定义

> 本表只登记与接口协议**同名 / 同类型**的契约面条目。`$defs` 157 项本次零增删、零形状变化；表内唯一一行 `ArchiInterfaceAsset` 是协议 `$defs` 的同名具名类型——**类型形状零变化**，改动只在 `dto.rs` 类型级文档文字（`categories` 形状列举六 → 八）与生成物 `bindings.ts` 的注释行随动；`Archi.schema.json` 的 `$defs.ArchiInterfaceAsset.description` 六形状枚举本批不动（登记后续债，Q2）。crate 内面的类型（`Layer` / `Shape`）移出本表，见「crate 内面改动（非契约面）」。

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ArchiInterfaceAsset` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（真身）+ `packages/desktop/src/types/generated/bindings.ts`（生成） | 修改（仅文档说明） | `categories: BTreeMap<String, usize>` / `Record<string, number>` **类型形状零变化**；类型级 doc 的 `categories` 形状列举六 → 八（追加 `array` / `map`） | 协议同名：`Archi.schema.json` `$defs.ArchiInterfaceAsset`（在盘、同类型，本批零改动；其 description 六形状枚举的随动登记后续债，见 Q2） |

### crate 内面改动（非契约面）

> **为何不入「公共函数 / API」与「类型定义」两表（原因）**：模型的「公共面」只看接口定义的 `properties` 键（`properties` 的键就是唯一导出面）。`Backend.Core.Archi` 的接口定义 `Archi.schema.json` 在盘、可解析且非空（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项）——本变更**契约面零增量**（零新 op、零新 `$defs`、零签名 / 类型变化，协议逐字不动）。下列条目的改动只发生在 **crate 内面**：既不是 `x-function` op，也不是 `properties.<k>` 导出的 `$defs` 具名类型 ⇒ 协议里没有可对齐的 op / 具名类型 ⇒ 按无契约增量口径从契约两表移出、在此登记。这是「契约面零增量」，**不是**「接口面留白 / 无可用契约」——协议在盘且非空。

**crate 内面函数**

| 标识符 | 所在文件 | 改动 | 签名 | 说明 |
|---|---|---|---|---|
| `archi::validate_schema` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | 修改（签名不变） | `pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` | 九道闸一趟走完；⑨ 内新增适用性表与两个值位根（写闸与装载期同一实现）；crate 根 `pub use` 可达，但协议 `properties` 无该 op |
| `archi::api::schema::verify_defs` | 同上 | 修改（签名不变） | `pub fn verify_defs(schema: &Value) -> Result<(), ApiError>` | 逐条目判序 E → G1 → G4 → 适用性 → G2 值位根；闸数仍九道 |
| `archi::api::container_shape` | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` | 新增（`pub(crate)`） | `pub(crate) fn container_shape(definition: &Value) -> Option<&'static str>` | 容器条目判据单点：`Some("array")` / `Some("map")` / `None`（`shape_of` / `ts::type_block` / `def_shape` 共用） |
| `archi::api::def_shape` | 同上 | 修改（`pub(crate)`，签名不变） | `pub(crate) fn def_shape(definition: &Value) -> &'static str` | 判序 `reexport → class → union → array / map → scalar → object`（增 `array` / `map` 两臂）；`ArchiInterfaceAsset.categories` 语义扩八键、类型形状零变化 |
| `archi::api::emit::rust::render` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | 修改（签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, schemas: &BTreeMap<String, Value>) -> String` | 容器条目出 newtype 元组结构体（`Vec<T>` / `BTreeMap<String, T>`） |
| `archi::api::emit::ts::render` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs` | 修改（签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, _schemas: &BTreeMap<String, Value>) -> String` | 容器条目出类型别名（`T[]` / `Record<string, T>`） |
| `archi::api::emit::rust::scalar_type` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | 删除（私有） | — | 零消费者后退役（`type_block` 改经 `value_type`）；`rust.rs` 内零命中 |

**crate 内面类型**

| 类型名 | 所在文件 | 改动 | 说明 |
|---|---|---|---|
| `Shape`（`rust.rs` 私有枚举） | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | 复用（零新增变体） | 容器条目复用既有 `Shape::Newtype` 臂 |
| `Layer`（`schema.rs` 私有枚举） | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | 新增（私有） | `Entry` / `Value`——适用性谓词的层界（值形状判据仅 `Entry`） |

<!-- 配置：本变更不涉及配置键——`src-tauri/crates/core/config/config.schema.json`（KNOWN_KEYS / TestFramework）与工作区配置零改动，`.dev-team/architecture/config.json`（ignore / exclude）零改动；`crates/infra/agent/src/archi-knowledge.md` 在禁止修改模块内、零改动。 -->

## 数据模型 (Data Model)

**零持久化改动**（无库表 / 无文件格式变化）。本变更改变的是契约 schema 的**形状词表**（判定树 / 允许集 / 分类面）与两语言的渲染映射：

### 契约词表（`*.schema.json` 的 `$defs` 条目层）

| 项 | 变更前 | 变更后 |
|---|---|---|
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` ∪ 缺省 | 上五值 + **`array`**（六值）；`null` 与数组形态仍拒（nullable 只属值位） |
| 条目层允许集结构键 | 14 键 | 16 键（+ `items` / `additionalProperties`）；`VALUE_ONLY_KEYS` 与「在条目层没有落点」专属文案退役 |
| 值位根 | R1–R5 | R1–R7（+ `$defs.<T>.items`、`$defs.<T>.additionalProperties` → `visit_value`）；四个下行口不变 |
| 结构键适用性（两层同判） | 无（静默） | union 独占形状位（禁同层 `type` / `properties` / `required` / `items` / `additionalProperties`）；`items`⇒`type=="array"`、`additionalProperties`/`properties`/`required`⇒`type=="object"`（缺省 / 错配拒；值位数组形态按非 `null` 项归一） |
| 结构键适用性（条目层附加） | — | `array` 条目 `items` 必填且值须 JSON 对象；`additionalProperties` 值须 JSON 对象（布尔拒）；`properties` ∧ `additionalProperties` 互斥 |

### 具名容器两形态与产物

| 条目形态 | 判据 | Rust 产物 | TS 产物 | `def_shape` |
|---|---|---|---|---|
| 具名数组 | `type == "array"`（`items` 必填，元素位完整值位语法） | `pub struct Tags(pub Vec<T>);`（newtype；`Debug, Clone, PartialEq` + 条件 `Eq` + `Serialize, Deserialize, specta::Type`） | `export type Tags = T[];` | `array` |
| 具名字典 | `type == "object"` ∧ 对象型 `additionalProperties` | `pub struct Labels(pub BTreeMap<String, T>);`（同 facet；`needs_map_import` 自动补 import；不产 `impl Labels { pub fn new() … }`） | `export type Labels = Record<string, T>;` | `map` |

- 容器条目无 `$ref` ⇒ `Contract::from_schema` 按 `is_reexport_entry` 二分自动落 `types` 面；导出走既有同名镜像 `properties.<k>: {"$ref": "#/$defs/<T>"}`（`verify_mirror` 零改动）。
- `categories`（`ArchiInterfaceAsset`）：键集合六 → **八**（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`；零值键可省可留，BTreeMap 字典序）；`array` / `map` 由条目层具名容器触发。
- `Eq` 条件性：array 看元素、map 看值（`eq_able` 零改动）；`number` / 不可解析 `$ref` / 环 ⇒ 不出 `Eq`；零 `Copy` / `Hash` / `Default`。
- 渲染器全深度扫描（`verify_degraded_marks` / `collect_nested_refs`）覆盖容器元素位内的 `x-common.degraded` 与 `$ref`，零改动。
- **零持久化 / 零线形变化**：`ArchiInterfaceAsset.categories` 线形仍 `Record<string, number>`；`bindings.ts` 类型形状零差异。

## 路由 / API 设计 (Route / API Design)

不涉及：本变更零 HTTP 端点、零 IPC 命令、零 agent 工具面改动（`archi_detail` 响应形状不变——`categories` 仍 `Record<string, number>`，仅键集合取值域六 → 八；`archi_module` / `archi_check` 等命令面零改动）。

## 依赖 (Dependencies)

### 运行时依赖

- 无新增（`core/archi` 只用 `std` + 既有 `serde_json` / `serde` / `specta`；`BTreeMap` 为 `std`）。
- 既有依赖用途不变：`serde_json::Value`（契约解析）、`BTreeMap`（`categories` 确定性序、`value_type` 的 `BTreeMap<String, T>` 输出）。

### 构建 / 测试依赖

- `pnpm run bindings:export`（= `cargo run -p export-bindings` + `pnpm run bindings:zod-check`）：再生 `bindings.ts` / `bindings.zod.ts`（仅注释行随动，C6）。
- `api:export` / `api:check`（既有命令串，零改动）：核对 `.i.rs` / `.i.ts` 零 diff（AC-8）。
- `DESKTOP_GOLDEN_REWRITE=1`：仅用于重写**新增** corpus case 的金样（存量零回归，测试相位承接）。
- 无新增第三方依赖、无新 crate 依赖。

## 待决问题 (Open Questions)

- **Q1（已裁定，留痕）· 适用性表「值须是 JSON 对象」的层界 vs 存量 `Store.schema.json`**：spec 的适用性表标「条目层与值位同判」，但 `Store.schema.json` 的 `$defs.SessionEventRecord.properties.event` 在**值位**带 `additionalProperties: true`（布尔；`type: "object"`，描述为「事件 JSON 原文（任意 JSON 值原样落库）」）。若值位也判值形状，该存量 schema 会被拒 ⇒ 与 AC-8「全仓 `*.schema.json` 过 `validate_schema`」冲突；改 `Store.schema.json` 为对象型会改其渲染产物（`serde_json::Value` → `BTreeMap<String, serde_json::Value>`），同样破 AC-8。**裁决**：`verify_key_applicability` 的**值形状判据（`items` / `additionalProperties` 值须 JSON 对象、`array` 必带 `items`、`properties` ∧ `additionalProperties` 互斥）只在 `Layer::Entry` 生效**；`Layer::Value` 只判「union 独占形状位 + 同层 `type` 匹配」两条（AC-2 点名的两层同判面即这两条）。值位布尔 `additionalProperties` 维持既有「非对象不下降」的静默兜底（`serde_json::Value` / `Record<string, unknown>`，归既有 L1 面，本变更在案加登一笔）。实现相位 MUST NOT 把值形状判据扩到值位（否则同批须改 `Store.schema.json` 与生成物、与 AC-8 冲突）。
- **Q2（后续债）· `Archi.schema.json` 的 `$defs.ArchiInterfaceAsset.description` 六形状枚举**：该 description 与 `dto.rs` 的文档注释同源，现写 `reexport / class / enum / variant / scalar / object`。本变更按 **AC-8「`api:export` 后 `.i.rs` 零 diff」+ 契约面零增量**（`Archi.schema.json` 逐字不动；`ArchiInterfaceAsset` 类型形状零变化）**全程不动它**（改它会牵动 `lib.i.rs` 的 `ArchiInterfaceAsset` 注释行 ⇒ 破 AC-8）。后果：变更后 `dto.rs` / `bindings.ts` 说八形状而 `Archi.schema.json` / `lib.i.rs` 仍说六形状。**处置**：登记为后续契约资产小批（同批改 `.schema.json` description + `archi_contract(generate)` 刷新 `lib.i.rs`，并在那批的评审里显式接受 `.i.rs` 注释行 diff）；本 change 不执行，实现相位 MUST NOT 顺手改 `.schema.json`。
- **Q3（记录）· 存量读数与 proposal 的数字漂移**：proposal 记 `undeclaredDependency 26` / `Backend.Core.Archi 的 9 条 apiUndeclared` / `apiWithoutPath 2`；本相位实测全仓聚合 warn 为 `undeclaredDependency 28` / `apiUndeclared 1` / `apiWithoutPath 6`（`archi_check` 读数）。均属改动前在案的存量噪声（聚合口径 / 时点差异），本变更零判据改动、零新增；实现相位以实测为基线比对「不新增」，不追求与 proposal 数字逐一对齐。
- **Q4（回溯 T14 对齐 · 留痕）· design.md 两表 vs 接口协议**：上一版把 crate 内面条目（`validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `Layer`）标为新增 / 修改列入「公共函数 / API」「类型定义」并记 `不适用（无契约增量）`——协议 `Archi.schema.json` 在盘且非空（9 op / 157 `$defs` / 45 `properties`），该「不适用」被 T14 判 fail（不适用空 / 缺失降级）。**本版处置**（回溯出路②）：两表只留与协议同名 / 同签名 / 同类型的契约面条目（现仅 `ArchiInterfaceAsset` 一行）；crate 内面条目**移出两表**、在「crate 内面改动（非契约面）」小节逐条登记并写明原因（不在 `properties` 导出面 ⇒ 协议无对应 op / 具名类型 ⇒ 无契约增量；不是接口定义留白 / 缺行）；接口协议与生成物逐字不动。**附带订正**：上一版「`Archi.md` 零受影响表述」只查了 categories 六形状枚举，漏了 `契约面` 段「数组与 map 没有具名落点」一句（被本变更推翻）——本相位按契约写面同批改口（C7），proposal 的 `doc = 无` 显式修订。
