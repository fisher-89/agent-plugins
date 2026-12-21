# 任务: archi-named-array-type-export

> 依据 `design.md`（C1–C7 / Q1–Q4）与 `proposal.md` 的验收标准（AC-1…AC-9）。**次序即依赖**：前置核对 → 契约校验（`api/schema.rs`）→ 分类单点与 DTO 文档（`api/mod.rs` / `dto.rs`，`container_shape` 是渲染器的前置）→ Rust 渲染 → TS 渲染 → 绑定再生（`Desktop.GeneratedBindings`）→ 版本与收口。
> **契约资产（回溯 T14 对齐后）**：接口定义 `Archi.schema.json` **零增量**（9 op / 157 `$defs` / 45 `properties` 逐字不动）、`.dev-team/architecture/graph/model/*.toml`（逐字不动，零 `archi_element` / `archi_relation`）、`lib.i.rs`（`archi_contract(generate)` 幂等零写）；模块文档 `Archi.md` 的一句改口已在 dev-design 相位落盘（design C7），本清单不重写任何契约资产；本变更改动的函数 / 私有类型属 **crate 内面（非契约面）**——「公共函数 / API」表空、「类型定义」表仅 `ArchiInterfaceAsset` 一行（见 design「crate 内面改动（非契约面）」）。`bindings.ts` 只经 `pnpm run bindings:export` 再生（MUST NOT 手改）。
> **Q1 裁决先行**：适用性表的**值形状判据只在条目层**（`Layer::Entry`）；值位只判「union 独占形状位 + 同层 `type` 匹配」——`Store.schema.json` 值位 `additionalProperties: true` 零回归（AC-8 硬约束）。
> 测试用例的编写由测试相位承接；本清单只含生产改动与**既有断言**的随动（写在所属源码任务内，不单设测试任务、不写 `cargo test` / `pnpm test`）。

## 0 · 前置核对（零落笔）

- [x] `archi_detail Backend.Core.Archi` 读四条：`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`assets.interface.present = true`；`archi_detail Desktop.GeneratedBindings`：`entry = none`、`api = none`、`path = ["./packages/desktop/src/types/generated/"]`
- [x] 记录 `archi_check` 起点：`status = warnings` / `passed = true` / `errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列全空；聚合 warn `undeclaredDependency 28` / `apiEntryMissing 30` / `apiUndeclared 1` / `docMissing 24` / `schemaMissing 22`；`modelWarnings.apiWithoutPath 6`（Q3：与 proposal 记的数字漂移，以实测为基线）
- [x] 记录版本基线：`packages/desktop/package.json` `version = "0.7.99"`；`src-tauri/tauri.conf.json` `"version": "../package.json"`；`src-tauri/Cargo.toml` `version = "0.1.0"`（不随动）
- [x] 记录 `git status --porcelain` 起点（设计相位产物 = `openspec/changes/archi-named-array-type-export/` + `.dev-team/architecture/models/Backend/Core/Archi.md` 一句改口（design C7））
- [x] 存量确认（Q1）：`Store.schema.json` 的 `$defs.SessionEventRecord.properties.event` 值位 `additionalProperties: true`；全仓 25 份 `*.schema.json` + corpus 其余零适用性表命中

## 1 · 契约校验（C1 · `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`）

- [x] `ENTRY_STRUCTURAL_KEYS`: `[&str; 14]` → `[&str; 16]`，追加 `"items"` / `"additionalProperties"`；doc 逐键消费者补一行 `items · additionalProperties → shape_of / def_shape / value_type（具名容器：array / map newtype）`；删「刻意不含 items / additionalProperties」段
- [x] `ENTRY_TYPE_VALUES`: `[&str; 5]` → `[&str; 6]`，追加 `"array"`；doc 改六值 + nullable 仍只属值位
- [x] 删除 `VALUE_ONLY_KEYS` 常量与 `verify_entry_key_set` 的专属文案分支（「在条目层没有落点」源串零命中）
- [x] `verify_entry_type` 文案：并列六值；出路改「条目层容器写 `items`（`type: "array"`，必填）/ 对象型 `additionalProperties`（`type: "object"`）；可空仍只写值位」
- [x] `verify_entry_key_set` 通用族文案出路改口（不再引「容器写值位」）；确认 `entry_allowlist()` 由常量派生自动 16 + 5 = 21 键
- [x] `x-class` 骨架分支的 `additionalProperties` 出路 ① 改口（括注「条目层的 map 形态本期不渲染」→「去掉 `x-class` 变具名 map 类型（`type: "object"` + 对象型 `additionalProperties` ⇒ newtype `BTreeMap<String, T>`）」）；两族文案仍分立（`x-class` →「与类语义互斥」；非类布尔 → 适用性表「值须是 JSON 对象」）
- [x] 新增私有 `enum Layer { Entry, Value }` 与 `fn normalized_type<'a>(object: &'a Map<String, Value>, layer: Layer) -> Option<&'a str>`（Entry：字符串形态；Value：字符串形态 ∪ 数组形态唯一非 `null` 项）
- [x] 新增私有 `fn verify_key_applicability(pointer: &str, object: &Map<String, Value>, layer: Layer) -> Result<(), ApiError>`：① union 独占形状位（两层同判：含 `oneOf` / `anyOf` 时同层禁 `type` / `properties` / `required` / `items` / `additionalProperties`）；② `type` 匹配（两层同判：`items`⇒`array`；`additionalProperties` / `properties` / `required`⇒`object`；缺省 / 错配拒）；③ 条目层附加（仅 `Entry`：`array` 必带 `items` 且值须 JSON 对象；`additionalProperties` 值须 JSON 对象（布尔 / 数组拒）；`properties` ∧ `additionalProperties` 互斥）；文案点名 pointer + 「结构键适用性」族别 + 一条可执行出路
- [x] `verify_defs` 逐条目：在 `verify_entry_keys(name, definition)?`（E → G1 → G4）之后、`verify_value_positions(name, definition, &protocol)?` 之前调 `verify_key_applicability(&format!("$defs.{name}"), definition, Layer::Entry)?`
- [x] `verify_value_positions`：新增 R6 `$defs.<T>.items`（对象形态）与 R7 `$defs.<T>.additionalProperties`（对象形态）→ `visit_value`（pointer 逐处点名；非对象形态不下降）
- [x] `visit_value`：在 `verify_union_exclusivity(pointer, object)?` 之后、四个下行口之前调 `verify_key_applicability(pointer, object, Layer::Value)?`（值位数组形态 `["array","null"]` 按非 `null` 项归一）
- [x] `verify_defs` / 模块头 doc 判序表补「适用性」一步（E → G1 → G4 → 适用性 → G2 值位根）与 R6 / R7；保留既有 needle（`⑨ 复用三闸`、G1–G4、`值域`、`键集封闭`、`骨架判据`、`两键形态`、`落点`），零 `⑩`
- [x] 零改动确认：`validate_schema` 签名；`verify_degraded_marks` / `collect_nested_refs` / `verify_closed_vocabulary` / `verify_class_members` / `verify_class_key_positions` / `verify_union_exclusivity` / `verify_mirror` / `Contract::from_schema`
- [x] 同批随动（既有断言，C5）：`schema_test.rs` 的 `verify_defs条目层type值域反例`（值域文案五 → 六值、`"array"` 移出该组改按适用性表断言「缺 `items` 拒」）、`verify_defs条目层判序先判type值域`（`{"type":"array","items":…}` 翻 `Ok`，判序用例改用 `type: "null"` + `items` / `allOf`）、`verify_defs条目层值位族错位`（专属文案已删 → 覆面为适用性表：`type: "object"` + `items` 错配拒 / 对象型 `additionalProperties` 过 / 布尔 `additionalProperties: false` 拒）、`verify_defs两族文案分工`（非类对象型 `additionalProperties` 现 `Ok`；两族分立改在布尔 vs `x-class` 断言）、`verify_defs的additional_properties四形态互斥`（出路文案随「去掉 `x-class` 变具名 map 类型」改口，「不渲染」措辞删）、`verify_defs四子闸判序不遮蔽` ④（非类条目 + `additionalProperties: false` → 适用性表文案）、`verify_defs条目层允许集组合正例`（按形状族拆组）、`schema闸数与doc含四子闸`（doc needle 保留）

## 2 · 分类单点与 DTO 文档（C2 · `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` / `src/dto.rs`）

> 次序前置：`container_shape` 是阶段 3 / 4 两个渲染器与 `def_shape` 的共同单点。

- [x] `api/mod.rs` 新增 `pub(crate) fn container_shape(definition: &Value) -> Option<&'static str>`（与 `union_choices` / `is_closed_enum` 同位置同形）：`type == "array"` ⇒ `Some("array")`；`type == "object"` ∧ 对象型 `additionalProperties` ⇒ `Some("map")`；其余 `None`
- [x] `def_shape`：union 块之后（`scalar` 之前）插 `if let Some(shape) = container_shape(definition) { return shape; }`；doc 判序改 `reexport → class → union → array / map → scalar → object`（八形态）
- [x] `dto.rs`：`ArchiInterfaceAsset` 类型级 doc 的 `categories` 列举六 → 八（在 `object` 后追加 `array` / `map`）；字段 doc / 字段集 / `interface_asset` 逻辑零改动
- [x] 零改动确认：`union_choices` / `is_closed_enum` / `interface_abstract`；`ArchiInterfaceAsset.categories` 类型形状（`BTreeMap<String, usize>`）
- [x] 同批随动（既有断言，C5）：`mod_test.rs` 的 `def_shape可见性与六形态` → 八形态（补 array / map 两例；`pub(crate)` 恰一处定义断言保留）；`dto_test.rs` 的 `接口形状分布六键同源` → 八键（夹具增 array / map 两条、`types` 计数 5 → 7、键序字典序断言）

## 3 · Rust 渲染（C3 · `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs`）

- [x] `shape_of`：union 分支之后、`is_scalar` 之前插 `if crate::api::container_shape(definition).is_some() { return Shape::Newtype; }`；doc 判序改「union → 容器 → 标量 → 零字段 object → struct」
- [x] `type_block` 的 `Shape::Newtype` 臂：`scalar_type(object).unwrap_or("String")` → `value_type(definition, Position::Field, view.common)`
- [x] 删除 `scalar_type`；同步改 `value_type` / `integer_type` 两处 doc 提及（`rust.rs` 内 `scalar_type` 零命中）
- [x] `is_unit_object` / `is_zero_field_object` 收紧：加 `&& !object.contains_key("additionalProperties")`（带 `additionalProperties` 的 object 不是零字段 object ⇒ `constructible` 不为 map 条目产 `impl Labels { pub fn new() -> Self { Self } }`）
- [x] 零改动确认：`needs_map_import`（`BTreeMap<` 自动补 import）/ `eq_able` / `value_type` / `facets` 的 `Shape::Newtype` 臂 / `serde_shape` / `render` 签名
- [x] 同批随动（既有断言，C5）：`rust_test.rs` 的 `choice_payload零残留且单通路` doc / 断言文案去 `scalar_type` 提及（`"i64"` 计数仍 2：`value_type` + `integer_type`）

## 4 · TS 渲染（C4 · `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs`）

- [x] `type_block`：在 `is_scalar` 分支之后、`interface_block` 之前加容器分支 `if crate::api::container_shape(definition).is_some() { return format!("export type {name} = {};\n", value_type(definition, Position::Field, scope)); }`
- [x] 零改动确认：`is_scalar` / `scalar_type` / `interface_block` / `value_type` / `array_of` / `class_blocks` / `render` 签名

## 5 · 绑定再生（C6 · `Desktop.GeneratedBindings`）

> 前置：阶段 2 的 `dto.rs` 文档列举已改。生成物 MUST NOT 手改。

- [x] `pnpm run bindings:export` 再生 `bindings.ts` / `bindings.zod.ts`：确认 `bindings.ts` **仅** `ArchiInterfaceAsset` 的文档注释行随动（八形状列举）、类型形状零变化；`bindings.zod.ts` 零差异；`bindings:zod-check` 通过
- [x] `git diff` review：`bindings.ts` 的 diff 行只落在 `ArchiInterfaceAsset` 注释行（不得有其它行）

## 6 · 版本与收口（C6 · AC-8 / AC-9 复核）

- [x] `packages/desktop/package.json` `version`: `"0.7.99"` → `"0.7.100"`（唯一改动键）；确认 `src-tauri/tauri.conf.json` 仍 `"version": "../package.json"`、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变
- [x] 全仓 25 份 `*.schema.json` 与 `archi/tests/corpus/**` schema 过 `validate_schema`（含 `Store.schema.json` 的 `additionalProperties: true` 按 Q1 通过；条目层零存量命中）
- [x] `api:export`（既有命令串）→ 既有 `.i.rs` / `.i.ts` 零 diff（含 `lib.i.rs`：`Archi.schema.json` 零改动）；`api:check` 通过
- [x] `archi_check` 复读并记录：`errors` / `apiErrors` / `structuralErrors` 空、`artifacts` 三列全空；聚合 warn 与 `modelWarnings` 存量读数不新增（以阶段 0 实测为基线）；`.dev-team/architecture/graph/model/*.toml` 逐字不动
- [x] 零改动面核对：`Archi.schema.json` 逐字不动、`Archi.md` 由 dev-design 相位改口后逐字不动（C7，实现相位零改动）、`crates/core/archi/src/lib.i.rs`、`packages/desktop/src/types/generated/bindings.zod.ts`、`packages/desktop/src/views/architecture/**`（`api-panel.tsx` 的 `Object.entries(asset.categories)` 零改动）、`crates/infra/agent/**`（`archi-knowledge.md` 零改动）、`crates/infra/archi/**`、`src-tauri/src/**`
- [x] 源码自证核对：`VALUE_ONLY_KEYS` 零命中；「在条目层没有落点」零命中；`rust.rs` 的 `scalar_type` 零命中（含 doc）；`api/schema.rs` doc 无 `⑩`；闸数九道
- [x] `git status --porcelain` 逐行销账：本清单两模块的文件 + `package.json` + 本 change 目录 + dev-design 相位已落的 `Archi.md`（C7）；表外文件零出现
- [x] 交接测试相位（只列面，不写用例）：条目层容器三形态（array / map / 枚举数组）的 Rust newtype / TS 别名 / `def_shape` / `categories` 八键；适用性表正反例（条目层 + 值位 union 独占 + `["array","null"]` 归一）；R6 / R7 值位根与 `x-common.degraded` 全深度；既有 `.i.*` 与 `bindings` 零 diff；新增 corpus emit case（`tests/corpus/emit/**` + `EMIT_CASES` 登记，新金样只新增、`DESKTOP_GOLDEN_REWRITE=1` 仅用于新 case）
