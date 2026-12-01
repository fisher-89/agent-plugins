# 静默闸：`$defs` 条目层与值位的键集封闭（方案）

workflow_type: requirement

> 姊妹篇：`x-class-inheritance-support.md`（继承的答案是「不做」，但顺手发现 `allOf` 今天静默消失）。
> 本篇只做那件事：**把「写了却没有」从静默改成写闸错误**。继承不在此篇范围。

## 0. 一句话

`$defs.<T>` 是全仓**唯一没有键集闸**的位置（顶层六键封闭、`properties.<k>` 恰一键二选一、`x-` 面五项、降级词表四值——别处全是封闭词表）。于是凡「JSON Schema 认、本协议零消费者」的写法都在这里**静默蒸发**：写闸放行、产物编译通过、类型少一半。方案是给条目层与值位各加一道**封闭集**（不是黑名单），并把 `$ref` 别名的三份判据合成一份。

## 1. 闸地图：洞在哪一格

```
文档顶层  ┌ ⑧ 六键封闭（$schema/$id/title/$comment/$defs/properties）      ✅ 封闭
          │
properties└ ⑤ 每个值恰一键：{x-function:{…}} 或 {$ref:"#/$defs/<名>"}       ✅ 封闭
             └ ⑥ 每个 $defs 键在此有自指镜像

$defs.<T> ┌──────────────────────────────────────────────────────────────┐
（条目层）│  ① 嵌套 $defs 拒   ② $ref 只指顶层/外部   ③ $ref 兄弟键黑名单 6 项 │  ⚠️ 键集开放
          │  ④ x-class 骨架（type/无 additionalProperties/required 只列字段）│
          │  ⑤ 封闭词表三判（顶层 enum / 裸 const / 不可 raw 键名）          │
          └──────────────────────────────────────────────────────────────┘
                          ↓ 剩下的键：没人看
值位       properties.<k> 的值 / items / params[].schema / returns / 嵌套字段    ⚠️ 完全无闸
```

三条「闸刚好停在边界前」的证据：

- 闸 ⑤ 的立闸理由原话是「内联 `object` 会经 `schema_type` 的 type 分派静默退化成 `Record<string, unknown>`（编译通过、类型全丢）——**这是本闸存在的唯一理由**」（`schema.rs:244-250`、`:305`）。但 ⑤ 只遍历**顶层** `properties`（`properties_of` 只取 `value.get("properties")`，`schema.rs:441`）⇒ `$defs.T.properties.f` 写内联 object **照旧静默**。理由成立的地方，恰是闸不覆盖的地方。
- 闸 ⑥ 是「`$defs` 只定义、`properties` 才导出」（`schema.rs:319`），但导出名与产物名的关系**只在这一处**被断言，产物侧没有任何"每个导出名至少一行文本"的断言。
- 闸 ⑨ 的 `$defs` 五条规则（`schema.rs:480-511`）全是**值形态**规则，没有一条是键集规则；而同一文件里 `verify_class_members` 的注释明确写着「**外层另加键不判**（沿用 `x-function` 内层自由形状、不设未知键闸的既有纪律）」（`schema.rs:691`）。

## 2. 六类静默（逐条实测，带产物）

设 `$defs.Child` 为被测条目，产物按当前代码推：

### 甲 · 条目层构图关键字 → 整段成员蒸发
```json
"Child": { "type": "object", "x-class": true,
           "allOf": [{ "$ref": "#/$defs/Base" }],        ← 无人读
           "properties": { "a": { "x-function": {} } } }
```
`def_shape`（`api/mod.rs:611`）判序 `$ref → x-class → union → 标量 → object` 全不认 `allOf`；`shape_of`（`emit/rust.rs:235`）同序；`trait_block` / `interface_block` **只读 `properties`**。
⇒ `.i.rs` `pub trait Child { fn a(); }`、`.i.ts` `interface Child { a(): void }`，**Base 的成员零出现**，无任何提示。

### 乙 · 条目层 `type: "array"` → 空结构体
```json
"Tags": { "type": "array", "items": { "type": "string" } }
```
`is_scalar` 只认四标量（`rust.rs:1135`）；`is_unit_object` 要求 `type == "object"`（`:1145`）⇒ 落 `Shape::Struct` ⇒ `struct_block` 读 `properties`（缺省→空）⇒ **`pub struct Tags {\n}`**；TS 侧同路径 ⇒ `export interface Tags {}`。
⇒ 一个声明为字符串列表的类型，产物是个**空结构体**（可编译、可实例化、字段全无）。

### 丙 · 条目层 `type: "object"` + `additionalProperties` → 空单元结构体
`is_unit_object` 对缺省 `properties` 用 `unwrap_or(true)` ⇒ `Shape::Unit` ⇒ `pub struct T;` + 自动零参 `new()`（`is_zero_field_object`，`:1169`）。
⇒ 声明为「键任意、值 string」的字典，产物是**无字段 struct**。**这条 spec 已知并明写「本期不改它的静默」**（`spec.md:688` 末句）。

### 丁 · `$ref` + 兄弟键 → 幽灵导出名
`verify_defs` 的 `$ref` 黑名单只有六项：`type / properties / enum / const / items / oneOf`（`schema.rs:542`）。于是：
```json
"B": { "$ref": "#/$defs/A", "description": "A 的别名" }
```
- 过闸（`description` 不在黑名单）；
- `is_pure_ref_alias` 要求 `len == 1`（`check.rs:385`）⇒ **不是**别名 ⇒ 进 `Contract.types`（`contract.rs:83`）与 `declared_types`（`check.rs:367`）⇒ **`apiMissing` 要求代码里必须有 `B`**；
- `local_defs` 排除一切含 `$ref` 的条目（`emit/mod.rs:197`）、`reexport_defs` 收录它（`:183`）但它经 `reexport_target → ref_target(fqn, "")` 解不出目标（`paths.rs:625` 首行 `schema_stem("")` → None）⇒ **两侧零字节**。
⇒ 契约要求「代码里有 B」，但生成物从不声明 B。要么手写、要么恒红。

### 戊 · 值位构图关键字 / `enum` 数组 → 类型擦成兜底
`{"allOf": [...]}` 出现在字段位 / `items` / `params[].schema` / `returns`：
`value_type` 判序为 `$ref → 映射规则 → 可空 → type 分派`（`rust.rs:977`、`ts.rs:403`），`allOf` 一律落 `Some(_) | None` 分支 ⇒ **Rust `serde_json::Value`（`FALLBACK_VALUE_TYPE`，`:821`）、TS `unknown`**。
同类：值位 `{"type":"string","enum":["a","b"]}` ⇒ 裸 `String`（`enum` 已在条目层退役，值位没人退役它）。
⇒ 契约写「闭集 a|b」，产物是任意 string。

### 己 · 本地纯 `$ref` alias → 纯幽灵
```json
"B": { "$ref": "#/$defs/A" }          // 单键 ⇒ 是"纯 alias"
```
过闸；镜像 ⑥ 要求 `properties.B = {"$ref":"#/$defs/B"}` 也过闸（⑤ 允许 `#/$defs/<名>`）；渲染两侧 `continue`（见丁）= **零字节**；且 `is_pure_ref_alias` 为真 ⇒ 不进 `declared_types` ⇒ **连 `apiMissing` 都不要求代码有它**。
⇒ 一个合法声明、合法导出、无产物、无判据的名字。

## 3. 方案：三子闸（同落 ⑨，**闸数不变**）

既有先例：封闭词表三判就是「塞进 ⑨ 而非新开闸」，spec 明写「闸数不变」（`spec.md:631`、`:1058` 附近的函数表行）。本方案同形。

### G1 · 条目层键集封闭（allowlist）

`$defs.<T>` 条目层的键 MUST ⊆ 下表；表外一律 `ApiError`。**每个键同行标注消费者**——这是"允许集"的唯一正当性（无消费者就不该被允许）。

| 键 | 消费者 | 备注 |
|---|---|---|
| `$ref` | `reexport_defs` / `reexport_target` / `Contract::from_schema` | 兄弟键只许注记（G3） |
| `type` | `shape_of` / `schema_type` / `def_shape` | 值域封闭：四标量 + `"object"`（`array` 形态归 G1 拒，见下） |
| `properties` | `trait_block` / `interface_block` / `property_schemas` | |
| `required` | `required_of` / interface 可选轴 | `⊆ properties` 已由 ⑨ 判 |
| `oneOf` / `anyOf` | `union_choices` | 全 `const` → 封闭枚举 |
| `default` | `enum_default_variant` | 只在 union 条目有意义 |
| `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` | `integer_type`（`rust.rs:1044`） | 只在 `type: integer` 有意义 |
| `x-class` | `shape_of:239` | |
| `x-constructor` / `x-static` | `verify_class_members` → `trait_block` | 仅 x-class |
| `x-common` | `degraded_marks` | 允许（债表载体） |
| `description` | `doc_line` | 注记（产 `///`） |
| `$comment` | 零消费者 | 注记，不产文本；**在盘已有一例**（`ArchiRuntime.schema.json`） |
| `title` / `examples` | 零消费者 | 纯注记，不含断言 ⇒ 建议允许（裁决项 D） |

**刻意不在允许集的两个键（值位族错位，给专属文案）**：
- `items`：条目层没有"具名数组类型"的落点（见乙）⇒ 出路「容器写进字段（`properties.<f>` 的值）或参数位」；
- `additionalProperties`：条目层没有 map 落点（见丙）⇒ 出路同上。（**这条会推翻 `spec.md:688` 的「本期不改它的静默」** —— 裁决项 A）

**拒收集示例（allowlist 的补集，文案按族给）**：
```
构图族  allOf / not / if / then / else / dependentSchemas / dependentRequired /
        dependencies / patternProperties / propertyNames / unevaluated* / prefixItems /
        contains / minContains / maxContains       ← 断言了组合，产物零兑现
约束族  pattern / format / minLength / maxLength / minItems / maxItems / uniqueItems /
        multipleOf / minProperties / maxProperties  ← 断言了约束，产物零兑现
```

### G2 · 值位键集封闭（射程取中档：条目层 + 值位）

射程三档，本方案取中档：

```
A 只条目层顶层      最小；但丁/戊 两个洞（字段位 / 参数位）原样留着
B 条目层 + 值位     本篇选择 —— ⑤ 的立闸理由在值位同样成立，只治半边等于挪坑
C 全文档所有对象    最彻底；会顺带封掉 properties.<k>（已由 ⑤ 封）与 $defs 之外的结构，收益递减
```

同一个谓词递归应用到**值位**：`$defs.<T>.properties.<k>` 的值、`properties.<k>.x-function.params[].schema`、`returns`、`items`、`additionalProperties`、以及更深层嵌套。值位允许集 = G1 的子集 + 容器键：

```
值位允许  $ref / type / properties / required / items / additionalProperties /
          oneOf / anyOf / const / default / description / $comment /
          minimum / maximum / exclusiveMinimum / exclusiveMaximum / x-common
```

两条专属判据落在同一趟：
- 值位 `enum` 数组 ⇒ `ApiError`，出路「写 `oneOf` + `const` 分支」（条目层已退役，值位漏了 —— 见戊）；
- 值位 `allOf` 等构图族 ⇒ 同一族文案（见戊）。

**为什么值位也要**：丁/戊 的症状与 ⑤ 的立闸理由逐字同源（"编译通过、类型全丢"），只治条目层等于把同一个坑挪进字段位。

### G3 · `$ref` 别名判据统一（一处谓词）

今天同一条事实有三份判据：

```
check::is_pure_ref_alias   object.contains_key("$ref") && len == 1      ← 3 个消费者共用
emit::local_defs           !object.contains_key("$ref")                ← 只问"含不含"
emit::reexport_defs        object.get("$ref")                          ← 只问"含不含"
```

方案：把谓词改成「含 `$ref` ∧ 其余键 ⊆ 注记集（`description` / `$comment` / `examples` / `x-common`）」，四处消费者（含 `Contract::from_schema`）同源读它；`verify_defs` 的六项黑名单换成「非注记即错」，文案并列注记集合。
⇒ 丁 那类条目从「要求代码有、产物没有」统一成「透传语义 + 注记」，见丁的洞消失；同时 `x-common.degraded: "foreignElement"` 挂在透传条目上这条合法用法**不被误杀**（这正是不能用"恰一键"的原因）。

**本地纯 alias（见己）的处置 = 裁决项 B**：
- B1（建议）：判死 —— 「同文件复用直接写 `$ref`，别名无落点」，一句 `ApiError`；
- B2：补渲染 —— 新增 `Shape::Alias` 出 `pub type B = A;` / `export type B = A;`（扩形态集合，需改「形态判定只做一次」的既有断言面）。

### 判序（落点固定，MUST NOT 调换）

```
for (name, entry) in $defs:
    ① 嵌套 $defs   ② $ref 形态与兄弟键（G3）  ③ x-class 骨架与两键形态
    ④ 封闭词表三判（顶层 enum / 裸 const / 不可 raw 键名）
    ⑤ G1 条目层键集封闭（新，排最后 ⇒ 不遮蔽既有任何一条）
    ⑥ G2 值位键集封闭（新，紧随 G1）
之后：verify_class_key_positions（全文档单趟）→ 降级词表
```
依据是既有纪律原话：「三判都排在既有五条 `$defs` 规则与 `x-class` 分支**之后**、降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们」（`spec.md:631`）。

## 4. 文案草稿（错误面即教学面）

```
G1 未知键
`$defs.<T>.<key>` 不是本协议的条目关键字——条目层封闭为 <逐名 allowlist>；
组合与约束关键字（`allOf` / `not` / `if` / `patternProperties` / `pattern` …）在本协议零支持，
放行即静默丢：类/数据成员一律写进 `properties`，键值对容器写在值位
（`x-function.params[].schema` / `returns` / 字段位）

G1 值位族错位（items / additionalProperties）
`$defs.<T>.<key>` 在条目层没有落点——`$defs` 条目是具名类型；`array` / map 形态只出现在值位：
把容器写进字段（`properties.<f>` 的值）或参数位

G3 $ref 兄弟键
`$defs.<T>` 同时带 `$ref` 与结构关键字 `<key>`——透传 / 别名 MUST 是纯 `$ref`；
注记（`description` / `$comment` / `examples` / `x-common`）可与 `$ref` 并存，结构关键字不行
出路：想让别的名字也导出这个形状 ⇒ 本地别名（裁决项 B2，本变更不支持）或直接在各处写 `$ref`
```

## 5. 影响面

| 文件 | 改动 |
|---|---|
| `crates/core/archi/src/api/schema.rs` | 两条封闭常量 + `verify_entry_keys` / `verify_value_keys`（或一趟递归）+ 闸清单 doc 块（`:130-160`）与 `verify_defs` 头注释（`:480-511`） |
| `crates/core/archi/src/api/schema_test.rs` | 新增一组语料（见 §6） |
| `crates/core/archi/src/api/check.rs` | G3：`is_pure_ref_alias` 判据改造（`declared_types` / `dto` 二分 / `Contract::from_schema` 四处消费者自动跟随） |
| `openspec/specs/desktop-archi-api/spec.md` | 闸清单块 `:609-625`（⑨ 追加两条）；函数表 `verify_defs` 行 `:1059`；新增 requirement + 三个 scenario；`:688` 那句反转（若裁决 A 取「治」）；`:587` 骨架须过闸的措辞 |
| `crates/infra/agent/src/archi-knowledge.md` | 可选一行（「条目层键集封闭，组合关键字零支持」）。⚠️ `archi_knowledge_test.rs:142-161` 有**精确字节断言**（骨架 1823 B / 全文 2012 B，门限 1831 / 2031）—— 改 md 必须同批改断言 |
| `packages/desktop/package.json` | patch +1（AGENT.md 版本纪律） |

**生成物零 diff**：`meta.tool_version` 取 `env!("CARGO_PKG_VERSION")`（`api/mod.rs:191`）= `src-tauri/Cargo.toml` 的 crate 版本，而该文件按纪律**不跟随** package.json ⇒ 头注释不变，`.i.rs` / `.i.ts` / `INDEX.toml` 应逐字节不变。

**存量实测（本机读数，落地前复核）**：

- `.dev-team/architecture/models/**/*.schema.json` 13 份、共 **6 条 `$defs`**；条目层出现的键仅 `description(6) / type(4) / properties(4) / required(3) / oneOf(2) / $comment(1)`；值位键 `description(14) / type(11) / $ref(3) / items(1) / minimum(1) / maximum(1)` ⇒ **全在允许集内**。
- `crates/core/archi/tests/corpus/**` 的 `.schema.json` **零 `$defs`** ⇒ 漂移语料零影响。
- `x-class` 实例 **0**、`.i.ts` 实例 **0**（与姊妹篇同读数）。
⇒ 本闸落地对自有语料零回归；外部 workspace 若有 `allOf` 存量会在写闸 / 装载期立刻红——这是预期行为（那些 workspace 今天的产物本来就是错的）。

## 6. 测试清单（`schema_test.rs`）

1. **正例**：条目键集恰为允许集（`type` + `properties` + `required` + `description`）→ `Ok`；`x-class` + `x-constructor` + `x-static` + `x-common` → `Ok`；`$ref` + `description` → `Ok` 且 `is_ref_alias` 为真。
2. **反例（逐键参数化）**：`allOf` / `not` / `if` / `then` / `else` / `patternProperties` / `propertyNames` / `dependentSchemas` / `dependentRequired` / `unevaluatedProperties` / `prefixItems` / `contains` / `pattern` / `format` / `minLength` / `minItems` / `uniqueItems` / `multipleOf` → 各自 `Err`，文案点名 `$defs.<T>.<key>` 与族别。
3. **值位族错位**：条目层 `items` / `additionalProperties` → 专属文案（不落「未知键」的通用族）。
4. **值位封闭**：`$defs.T.properties.f.allOf` / `params[].schema.allOf` / `returns.allOf` / 三层嵌套字段 `allOf` → 全 `Err`；值位 `enum` 数组 → `Err` 且出路指向 `oneOf` + `const`；值位允许集（`type` / `items` / `additionalProperties` / `$ref` / 数字界）→ `Ok`。
5. **互不遮蔽**：`{嵌套 $defs 违例 + allOf}` 并存 → 先报嵌套；`{x-class 缺 type + allOf}` → 先报 `type`；`{条目层 enum 数组 + allOf}` → 先报既有的封闭词表第一判。
6. **源码自证**：`emit/rust.rs` / `emit/ts.rs` 内 `"allOf"` / `"patternProperties"` / `"if"` 字面量**零命中**（渲染器永不认组合 ⇒ 判据与产物同源，MUST NOT 在渲染期兜底）。
7. **存量回归**：把 13 份在盘 schema 全量过 `validate_schema` → 全 `Ok`（可作一条 fixture 驱动，避免手抄）。

## 7. 裁决项（落地前需要拍板）

| # | 问题 | 选项 | 建议 |
|---|---|---|---|
| A | 条目层 `additionalProperties` 是否顺手治？ | 治（拒，给专属文案）/ 留白（写进允许集，保留 `spec.md:688` 的「本期不改」） | **治**——与 `allOf` 同一病因，且 ⑨ 已有 `x-class` 侧的同名判据；留白会让「封闭集」出现唯二的例外，读者要记两套规则 |
| B | 本地纯 `$ref` alias（`B: {$ref:"#/$defs/A"}`） | B1 判死 / B2 补 `Shape::Alias` 渲染 | **B1**（本变更）；B2 是「继承-lite」的另一条路，属姊妹篇的裁决面 |
| C | 是否同时封闭 `x-function` 内层？ | 封（`param` 抄成 `params` 会立刻报错，今天静默零参）/ 不封（沿 `spec.md:671`、`:673` 的 MUST NOT） | **不封**（本变更）；但写进「已知静默」清单——它是 typo 类静默的最大面，值得独立变更 |
| D | `title` / `examples` 是否进允许集？ | 允许（纯注记）/ 拒（无消费者） | **允许**：注记不含断言，拒它只会让人把注记塞进 `description` |

## 8. 不做（non-goals）

- **不给 `allOf` / 组合关键字补渲染**（那是「加继承」，见姊妹篇；本变更只让「写不出来」变成「写得出来才有产物」）。
- **不动 `shape_of` / `def_shape` 判序**（形态判定仍只做一次；新闸是键集谓词，不推形态 ⇒ 不违反「MUST NOT 出现第二套形态判断」）。
- **不新增 `ArchiApiFindingKind` 值**（错误在装载期死，`apiFindings` 仍是十值）。
- **不给非 `x-class` object 补 map / array 渲染**（那是能力扩展，不是闸）。

## 9. AC 草案

- **AC1**：条目层任一非允许键 ⇒ `ApiError` 且文案点名 `$defs.<T>.<key>` + 族别 + 可执行出路；允许集全过。
- **AC2**：值位（字段值 / `items` / `params[].schema` / `returns` / 嵌套三层）同判；值位 `enum` 数组有专属出路句。
- **AC3**：存量零回归 —— 13 份在盘 schema 与全部 corpus 过 `validate_schema`；生成物零 diff（含头注释）。
- **AC4**：判序可判 —— 与既有五条 `$defs` 规则、`x-class` 骨架、封闭词表三判各自独立可判且互不遮蔽（并存时按固定序报先命中者）。
- **AC5**：渲染器零分支 —— `emit` 内构图关键字零字面量（源码自证），即「闸挡在装载期、渲染期不兜底」。
- **AC6**：单点 —— 写闸与装载期同一实现（`validate_schema`），`archi_api` 写工具自动受益，零第二份判据。

---

## 10. 裁决落定（四项全按建议）+ 落地后暴露的两个新裁决点

### 10.1 裁决结果与各自的下游后果

| # | 裁决 | 取值 | 对方案的三处实际改写 |
|---|---|---|---|
| A | 条目层 `additionalProperties` | **治** | ① 允许集**不含**它（§3 G1 已按治写）；② `spec.md:688` 末句「只治一侧…本期不改它的静默」**必须反转**；③ 与 ⑨ 的 `x-class` 侧同名判据形成**两处拒同一键**——判序上 `x-class` 那条在前（`verify_defs` 的 `x-class` 分支早于条目末尾的新判），文案分工：`x-class` 那条讲「与类语义互斥」，G1 那条讲「条目层无 map 落点」 |
| B | 本地纯 `$ref` alias | **B1 判死** | ① G3 的谓词再简化：`$ref` 条目只剩**跨文件透传**一类（本地 `$ref` 一律死）；② 笔记 §2 的**丁**（`$ref` + 注记 → 幽灵导出名）与**己**（纯 alias 零字节）**同时消失**——不必再靠 G3 把丁「统一成透传语义」，B1 直接判死本地那半；③ `check::is_pure_ref_alias` 的名字与语义要改（它不再判「纯」而是判「透传」），`declared_types` 的排除面随之变成「不含 `$ref`」 |
| C | `x-function` 内层 | **不封**（记入清单） | 清单**不能落 `archi-knowledge.md`**：`archi_knowledge_test.rs:142-161` 的精确字节断言只剩 **8 B / 19 B** 余量（骨架 1823→门限 1831、全文 2012→2031），加一行必超。落点改 **`spec.md`**（见 10.3） |
| D | `title` / `examples` | **允许** | 允许集 +2。**值位允许集必须同步**（§3 G2 原稿漏列）——否则「注记在条目层合法、在字段位非法」的双轨，读者要记两套 |

### 10.2 新裁决点 A2 · 值位内联 object（`properties` 在值位）

**§3 G2 的值位允许集错列了 `properties`。** 实测：值位 `{"type":"object","properties":{…}}` 两侧都不认 ——

```
                      Rust                      TS
{"type":"object",   → serde_json::Value   → Record<string, unknown>
 "properties":{…}}     （rust.rs 兜底）        （ts.rs:445 兜底）
```

这与闸 ⑤ 的立闸理由（`spec.md:126`「内联 object 会静默退化为 `Record<string, unknown>`，**这是本闸存在的唯一理由**」）**逐字同源**，而 ⑤ 只挡 `properties.<k>` 的外层——`$defs.T.properties.f` 的内联 object 照旧静默。理由成立处，按本变更自己的论证（「只治半边等于挪坑」），值位就该拒。

但 `spec.md:117` 明写留白：

> 字段值形态沿用对象字段的 `value_type` 空间（标量 / 数组 / `$ref` / 可空 / union；**内联 object 的既有退化不变**）

⇒ 拒它 = 推翻第二处「本期不改」。与裁决 A 同一病因。

**裁决结果（用户裁定，2026-??）：不治 —— 值位允许嵌套 `object` + `properties`。**

判据从「渲染器认不认」改成「**这个形态是不是协议内合法写法**」——它是。内联 object 是**匿名 struct**，是标准 JSON Schema 的一等形态，产物缺席是**渲染能力缺口**（作者后续补 `.i.*` 生成逻辑），不是协议的静默。⇒ `spec.md:117` 那句「内联 object 的既有退化不变」**不反转**，只补一句「该形态协议内合法，渲染补齐属后续变更」并指向已知静默清单。

**这条裁决带回三件事**：

1. **G2 的值位允许集原稿是对的**（§3 G2 已含 `properties` + `required`）。我上一轮判它「错列」是错的，撤回。允许集必须**同时**含 `properties` **与** `required`——内联 object 的字段可选性靠 `required` 表达，缺一个就只剩半个形态。
2. **G2 的递归下行口是四个不是三个**：`items` / `additionalProperties` / `oneOf`·`anyOf` / **`properties.<f>`**。最后一个意味着 `properties` 这个键在**两个语义层级**出现（条目层 = 具名类型的字段表；值位 = 匿名 struct 的字段表），G2 的遍历器必须区分「我现在在条目层还是值位」——纯递归扫对象不够，要按 schema 边界走。
3. **值位的 `type` 值域与条目层不同**：值位含 `"array"`，条目层不含（见 10.3 E）。这是同一个键在两层的**值域不对称**，允许集常量必须分开持有（`ENTRY_KEYS` / `VALUE_KEYS` 之外还要两张 **`type` 值域集**）。

**代价（明写进提案）**：值位内联 object 的产物今天仍是 `serde_json::Value` / `Record<string, unknown>`。本变更**只保证它不被写闸误杀**，不保证它有类型——「允许但无产物」是新的已知静默项，须进清单（见 10.8）。

### 10.3 新裁决点 E · 条目层 `type: "array"`（笔记的「乙」背后是第三种静默）

笔记 §2 的乙把 `type:"array"` 归为「静默成空结构体」。实测发现它其实是**独立的一类**，比「未知键」更难办：

```
spec.md:112 的关键字表第一行
  | `object` / `const` / `default` / `oneOf` / `array` / `minimum` / `maximum` / `$ref`
  | 标准关键字 | 见映射表
                    ↑ 列在这里                    ↑ 映射表里没有 array 行

shape_of（rust.rs:238）/ def_shape（mod.rs:611）判序
  x-class → union → is_scalar（四标量）→ is_unit_object（type=="object"）→ Struct
                                                    ↑ "array" 落这里 ⇒ 读 properties（缺省空）
⇒ pub struct Tags {}   /  export interface Tags {}
   INDEX.toml 的 categories.object +1（凭空多一条对象分类）
```

三种静默的**性质差异**值得分清（这决定了判据该放哪一层）：

| 类 | 例 | 键在允许集？ | 今天 | 闸 |
|---|---|---|---|---|
| 未知键 | `allOf` | 否 | 整段蒸发 | **G1 键集封闭**足够 |
| 已知键 · 值位族错位 | `items` / `additionalProperties` | 否 | 空 struct | **G1 专属文案**足够 |
| 已知键 · **值域越界** | `type: "array"` / `type: "null"` / `type: ["object","null"]` | **是** | 空 struct，且 `categories` 还多计一笔 | **G1 键集封闭不够**——键在场、值非法 |

⇒ 只做键集封闭，`type: "array"` 会**留在允许集里继续静默**。要治必须加一条**条目层 `type` 值域封闭**：

```
条目层 type 值域  ⊆ { "object", "string", "integer", "number", "boolean" } ∪ { 缺省 }
拒： "array"      → 条目是具名类型，数组无具名落点（与 items 同一族文案）
拒： "null"       → 条目是具名类型，纯 null 无落点
拒： ["…","null"] → nullable 只出现在值位（nullable_breakdown 只吃值位；条目层 as_str() 直接落 None）
```

这与笔记 §8 的 non-goal「不动 `shape_of` / `def_shape` 判序」**不冲突**（新闸是值域谓词，不推形态）。但它是**第五个子判据**，让「三子闸」变成「四子闸」（仍在 ⑨ 内，闸数不变）。

**建议**：治。理由与裁决 A 同——`type` 是条目层最高频的键（存量 6 条 `$defs` 里 4 条有它），它的值域越界是「写了就有」面最大的一块；且 `spec.md:112` 那行**本来就悬空**（列了 `array` 却没有映射行），留白等于把一处已存在的规格瑕疵固化。

### 10.4 实测复核（本机读数，与 §5 原稿的差异）

扫描面：`.dev-team/architecture/models/**/*.schema.json` 13 份 + `archi/tests/corpus/**/*.schema.json` 1 份 = 14 份。

| 项 | 原稿读数 | 实测 | 差异 |
|---|---|---|---|
| `$defs` 条目总数 | 6 | **6** | ✅ |
| 条目层键集 | `description`6 / `type`4 / `properties`4 / `required`3 / `oneOf`2 / `$comment`1 | 逐字相同 | ✅ |
| 值位键集 | `description`14 / `type`11 / `$ref`3 / `items`1 / `minimum`1 / `maximum`1 | `$ref` 实为 **4** | 原稿漏一 |
| 条目层 `$ref` 条目（透传 / alias） | — | **0** | ⇒ G3 + B1 对存量**零**影响 |
| corpus 的 `$defs` | 零 | **零**（`App.Mod.schema.json` 只有 `properties`） | ✅ |

**新增读数**（原稿未测，裁决 A/E 需要）：条目层 `additionalProperties` **0 例**、`type: "array"` **0 例**、`type` 为数组形态 **0 例**、值位内联 object **0 例**。

⇒ **裁决 A / A2 / E 三项全部对自有语料零回归**。这改变了 §5 的一句判断：原稿说「外部 workspace 若有 `allOf` 存量会在写闸立刻红——这是预期行为」，现在要补一句：**`additionalProperties` / `type:"array"` / 内联 object 三类的外部存量同样会红**，且这三类在 JSON Schema 里是**最常用**的写法（远常用过 `allOf`）——这是本变更的真实爆炸半径，需要提案里明写。

### 10.5 `$ref` 判据不是三份，是**七处 / 三种谓词**

笔记 §3 G3 说「三份判据」。实测 grep：

```
谓词甲  含 $ref ∧ len == 1
  check.rs:385  is_pure_ref_alias            ← 判"纯"别名
  └ 消费者 3：check.rs:375 declared_types / contract.rs:79 types 分流 / (dto 二分)

谓词乙  含 $ref（不问 len）
  emit/mod.rs:183  reexport_defs             ← 收进透传段
  emit/rust.rs:680 type_block 早返回空块      ← 第二遍问同一事实
  emit/ts.rs:191   type_block 早返回空块      ← 第三遍问同一事实
  mod.rs:611       def_shape → "reexport"     ← 第四遍（INDEX categories）

谓词丙  不含 $ref
  emit/mod.rs:197  local_defs                ← 本地类型段
```

⇒ **7 个位置、3 种谓词、同一事实**。G3 的单点化收益比原稿估计的更大（原稿说「四处消费者」，实为 7 处）；且 `type_block` 的两处早返回是**第四、五份**（渲染期兜底），按 AC5「渲染器零分支」的纪律，G3 落地后这两处可退化为「结构上收不到」的注释——**但 MUST NOT 删**（直连渲染的测试路径仍可达，见 `rust.rs:678` 的既有注释「本分支只为直连渲染的稳健性保留」）。

### 10.6 判序冲突实测：裁决 A 与 ⑨ 的 `x-class` 判据

```
verify_defs 逐条目循环的判序（schema.rs 实际代码）
  ① 嵌套 $defs
  ② $ref 形态与兄弟键（G3 改造点）
  ③ x-class 分支
       ├ type != "object"                    → Err
       ├ contains additionalProperties       → Err   ← 裁决 A 之后，这一条先命中
       ├ required 列了方法                    → Err
       └ verify_class_members
  ④ collect_nested_refs
  ⑤ verify_closed_vocabulary（现有末尾）
  ⑥ G1 / G2（新增，排在 ⑤ 之后）
```

⇒ `x-class` 条目带 `additionalProperties` 时，**命中 ③ 而非 ⑥**——文案是「与类语义互斥」。这是对的（更具体的错先报）。但**非 `x-class` 条目**带它才会落到 ⑥ 的「条目层无 map 落点」。两族文案不需统一，但 spec 的正文要明写这条分工，否则读者会以为有两套规则。

### 10.7 三项裁决结果

| # | 问题 | 裁决 | 落地含义 |
|---|---|---|---|
| A2 | 值位内联 object | **允许**（作者后续补渲染） | G2 允许集含 `properties` + `required`；递归多一个下行口；`spec.md:117` 不反转、补「待补渲染」指向；**新增已知静默项**（允许但产物是 `serde_json::Value` / `Record<string,unknown>`） |
| E | 条目层 `type` 值域 | **封闭** | 新增第五子判据 `type` 值域封闭（仍在 ⑨ 内，闸数不变）：允许 `{object, string, integer, number, boolean}` ∪ 缺省；拒 `array` / `null` / 数组形态（nullable 只属值位）。`spec.md:112` 关键字表的 `array` 行改成「只值位」 |
| F | 三处 spec 留白的处置 | **本文一併改** | `:688` 反转（A）、`:117` 补句（A2）、`:112` 收窄（E）——一次改完，不留三套例外 |

**E 的两条连带细节**：

- **与 ⑨ 的 `x-class` 判据不冲突**：`x-class` + `type: "array"` 会先命中 ③ 的「必须是 `object`」（`x-class` 分支在逐条目循环内，早于末尾新闸），文案更具体。分工与 10.6 的 A 同形。
- **与 G1 的 `items` 专属文案合流**：`type: "array"` 被 E 拒后，条目层 `items` 就无主了；两条文案指向同一个出路（容器写进字段位 / 参数位），可写成同一族。`def_shape`（`mod.rs:611`）结构上收不到 `type:"array"` 后，`categories` 的 `object` 分支少一类——**函数零改动**（判序仍只做一次）。

### 10.8 治完之后仍剩的静默：两层清单与落点

四子闸落地后，「写了却没有」这一族**大部分**消失（G1 键集 / E 值域 / A 的 map / G2 值位 / G3 的 `$ref` 兄弟键 / B1 的本地 alias）。但**清单必须明写还剩什么**，否则下一篇会把它当新发现重挖。剩两层，性质不同：

**L1 · 允许但不产产物（真静默，须列）**

| 静默 | 今天 | 本变更后 | 归属 |
|---|---|---|---|
| 值位内联 object（匿名 struct） | `serde_json::Value` / `Record<string,unknown>` | **不变**（写闸放行） | 裁决 A2：作者后续补 `.i.*` 渲染逻辑 |
| `x-function` 内层未知键（`param` 抄成 `params`） | 静默零参 | **不变** | 裁决 C：`spec.md:118` 的 MUST NOT 明文 |
| `x-class` 的「至少一条构造通路」 | 零判据、零警告 | **不变** | `spec.md:700` 已明写「判定面本期缺席」 |

**L2 · 键集封闭**结构上碰不到的组合面（允许集内的键-键 / 键-形态组合）**

```
① oneOf 与 anyOf 并存       union_choices = oneOf.or_else(anyOf)   ⇒ anyOf 整段丢
                            （mod.rs:638，零提示、零错误）
② default 不在封闭枚举      enum_default_variant 只在 union+全 const 分支被读
   （rust.rs:622）           ⇒ 非 union 条目的 default 零消费者、静默丢
③ minimum/maximum 不在      integer_type 只从 value_type 的 Some("integer") 分支调
   type: "integer"          ⇒ type:"string" 带 minimum 零消费者、静默丢
```

②③ 建议**只记清单不治**（边缘、且判据会引入「键-形态」这第四层概念，收益递减）。①建议**顺手治一条**——成本几乎为零（`union_choices` 加一句「两者并存即 `ApiError`」），且它是允许集内唯一会**整段丢语义**的组合（`anyOf` 分支全无产物），比 ②③ 重一个数量级。

**清单落点：`spec.md`，不进 `archi-knowledge.md`**

```
archi_knowledge_test.rs:142-161 的字节预算
  骨架   实测 1823 B / 门限 1831 B   → 余量 8 B
  全文   实测 2012 B / 门限 2031 B   → 余量 19 B
加一行（≥ 30 B）必超 ⇒ 改 md 就要同批抬锚，而抬锚违反「体量冻结」的纪律精神
```

⇒ 清单写成 `spec.md` 里的一条 bullet（放在「接口定义文件的装载校验与写闸」requirement 内，与 `:688` 的「只治一侧」同类），标题建议「**已知静默清单（本变更只关其一部分）**」，三行 L1 + 三行 L2 逐名列出，并明写「本清单是**债表**，新增静默 MUST 在此登记」。

### 10.9 最终方案：四子闸 + 四张封闭集

```
⑨ 复用三闸内的新判据（闸数仍九道，逐条目循环末尾，排在封闭词表三判之后）
  ┌ G1  条目层键集封闭（allowlist，裁决 A 后不含 items / additionalProperties）
  ├ E   条目层 type 值域封闭（{object,string,integer,number,boolean} ∪ 缺省）
  ├ G2  值位键集封闭（allowlist 含 properties + required + title + examples，裁决 A2/D）
  └ G3  $ref 条目谓词单点化（含 $ref ∧ 其余 ⊆ 注记集）+ B1 本地 alias 判死
之后：verify_class_key_positions（全文档单趟）→ 降级词表（仍在最后）
```

**四张常量**（不再是原稿的两张）：

| 常量 | 内容 | 差异点 |
|---|---|---|
| `ENTRY_KEYS` | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` | **不含** `items` / `additionalProperties`（G1 专属文案） |
| `ENTRY_TYPE_VALUES` | `object` / `string` / `integer` / `number` / `boolean` | 缺省合法；拒 `array` / `null` / 数组形态 |
| `VALUE_KEYS` | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `description` / `$comment` / `title` / `examples` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-common` | **含** `properties` + `required`（A2）；**含** `items` / `additionalProperties` |
| `VALUE_TYPE_VALUES` | `ENTRY_TYPE_VALUES` ∪ `array` ∪「数组形态 `[X]` / `[X,"null"]`」 | nullable 只属值位（`nullable_breakdown` 只吃值位） |

**遍历器形状**（与 `degraded_marks` 的纯递归不同，必须按 schema 边界走）：

```
visit_entry(name, def)           // G1 + E
  ├ type 值域判
  ├ 每键 ∈ ENTRY_KEYS？
  └ 值位根枚举，逐个 visit_value(ptr, schema)
        ├ $defs.<T>.properties.<f>
        ├ $defs.<T>.x-constructor.x-function.params[].schema
        ├ $defs.<T>.x-static.<n>.x-function.params[].schema / .returns
        └ properties.<k>.x-function.params[].schema / .returns

visit_value(ptr, schema)         // G2
  ├ 每键 ∈ VALUE_KEYS？（$ref + 结构键 ⇒ 转 G3 文案）
  ├ type 值域判
  └ 递归下行口（四个，不是三个 —— A2 带回 properties）
        ├ properties.<f>   ← 匿名 struct（裁决 A2 保留）
        ├ items
        ├ additionalProperties
        └ oneOf / anyOf[i]
```

**MUST NOT 用纯递归**：`x-function` 内层是自由形状（裁决 C），纯递归会把 `params[]` 元素的 `name` 当未知键拒掉。值位根必须**枚举式**给出（上表四处），而不是「碰到就判」。

**裁决 D 的第三处连带**：G3 的注记集原稿写 `description` / `$comment` / `examples` / `x-common` 四项，**缺 `title`**——D 允许 `title` 后，`{$ref, title}` 会落进「非注记即错」被误杀。注记集补成五项，与 `ENTRY_KEYS` 的注记子集逐字同源（**同一个常量切片，MUST NOT 写两份**）。
