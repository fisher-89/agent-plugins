# desktop-archi-api（delta）

> 基线：`openspec/specs/desktop-archi-api/spec.md`。**本变更**：ADDED ×1（条目层与值位的键集封闭：四子闸 / 四张封闭集 / 已知静默清单）+ MODIFIED ×6（引用与命名规则 / 关键字集、类型映射与错误面 / 模块嵌套与选择性透传 / bootstrap 双草稿 / 接口定义文件的装载校验与写闸 / 类型的构造入口与静态方法）。归档时 ADDED 原样并入基线、MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## ADDED Requirements

### Requirement: 条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）

`$defs` 条目层与**值位**的键集 SHALL 各由一张**封闭允许集**（allowlist，不是黑名单）判定——表外一律 `ApiError`，MUST NOT 先放行、再指望渲染器兜底。允许集的正当性 SHALL 逐键标注**消费者**：无消费者的键 MUST NOT 进表（放行一个没人读的键，只是把静默挪了个位置）。本条与「接口定义文件的装载校验与写闸」⑨ 是同一实现的两个描述面，闸数仍九道。

- **四张封闭集**（持有者是 `api::schema` 的四张集；其中值位允许集的映射规则键从 `common.json` 派生，其余为静态常量；常量名归 dev-design，语义固定）：

| 常量 | 内容 | 说明 |
|---|---|---|
| 条目层允许集 | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` | **不含** `items` / `additionalProperties`（值位族错位，见下） |
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` | 缺省合法；数组与 map 没有具名落点 |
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
        oneOf · anyOf   → union_choices（def_shape 类目 + 两渲染器形态）
        default         → enum_default_variant（仅 union 且全 const 分支）
        minimum · maximum · exclusive*  → integer_type（本地宽度）
        x-class         → shape_of / verify_class_members
        x-constructor · x-static        → verify_class_members / trait_block / TS 值声明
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
- **值位族错位有专属文案**：条目层的 `items` / `additionalProperties` MUST 按「条目层没有落点」报错，MUST NOT 落进通用未知键族——`$defs` 条目是**具名类型**，`array` / map 形态只出现在值位；出路恒为「把容器写进字段（`properties.<f>` 的值）或参数位」。
- **E · 条目层 `type` 值域**：条目层 `type` MUST ∈ 条目层 `type` 值域 ∪ 缺省。拒 `array`（具名类型没有数组落点，与 `items` 同一族出路）、拒 `null`、拒数组形态（nullable 只属值位：`nullable_breakdown` 只吃值位）。本判据是**值域谓词**，MUST NOT 被实现成第二套形状判定——`shape_of` / `def_shape` 的判序与「形态判定只做一次」的纪律逐字不变。
- **G2 · 值位键集**：同一个谓词递归应用到**值位**。射程取中档 = 条目层 + 值位，MUST NOT 扩到全文档任意对象（`properties.<k>` 已由形态白名单封、`x-function` 内层按既有纪律是自由形状）。值位键 MUST ⊆ 值位允许集，值位 `type` MUST ∈ 值位 `type` 值域 ∪ 缺省；值位 `enum` **数组** MUST 被拒（条目层已退役、值位此前漏了）并给出路「写 `oneOf` + `const` 分支」；构图族与约束族沿用 G1 的族别文案。
- **值位根 SHALL 枚举式给出，MUST NOT 纯递归**（`x-function` 内层自由形状：纯递归会把 `params[]` 元素的 `name` / `async` 当未知键拒掉；`extends` 到「碰到对象就判」的形态一律不接受）：

```text
R1 模块 op        properties.<k>.x-function.params[].schema / .returns
R2 条目成员       $defs.<T>.properties.<f>   ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns 是根；
                                              否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns
R5 union 分支     条目层 oneOf / anyOf 的每个分支（同是值位：分支走同一 value_type 渲染）

visit_value 的递归下行口（四个，不是三个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

- **G3 · `$ref` 条目的谓词单点化 + 本地 alias 判死**：`$defs` 带 `$ref` 的条目即**透传条目**，兄弟键 MUST ⊆ 注记集（`{ "$ref": …, "description": "…" }` 合法），任何结构关键字并存即 `ApiError`（文案并列注记集）；`$defs` 条目的 `$ref` MUST 指向**外部契约文件**，指向本文件 `#/$defs/<名>` 即 `ApiError`（同文件复用直接写 `$ref`，别名无落点——两渲染器对本地 alias 零字节）。同一条兄弟键纪律也覆盖**值位**：值位带 `$ref` 时其余键 MUST ⊆ 注记集（`{"$ref": …, "type": "null"}` 一类即拒——渲染器只读 `$ref`，其余键会被静默丢）。真值只有一个谓词（含 `$ref` ∧ 其余键 ⊆ 注记集），六处消费点（`Contract::from_schema` 的 `types` / `reexports` 二分、`declared_types`、`local_defs`、`reexport_defs`、`def_shape`、`dto` 的 `assets.interface` 二分）MUST 共用；渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。
- **G4 · `oneOf` 与 `anyOf` MUST NOT 并存**：两层同判。今天两层各有一套静默优先级（条目层 `oneOf.or_else(anyOf)`、值位 `anyOf.or_else(oneOf)`）——同一份 schema 在两处含义不同，且落后的那一支整段丢。并存即 `ApiError`，出路「只留一个」。
- **判序（落点固定，MUST NOT 调换）**：G3 是**既有 ②（`$ref` 形态与兄弟键）的改写**，落点不变（嵌套 `$defs` 之后、`x-class` 分支之前）；G1 / E / G2 / G4 四条新判据排在**既有五条 `$defs` 规则、`x-class` 骨架分支与封闭词表三判之后**、`verify_class_key_positions` 与降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。同一层内先判 `type` 值域（E）再判键集（G1）——`array` 一旦被判死，`items` 的错位文案就不是首要问题；G2 紧随 G1，G4 在两层各判一次（随所在层的键集判据同趟）。**闸数仍九道**：新规则落 ⑨，MUST NOT 新增第十道闸。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中**骨架分支**（文案讲「与类语义互斥」），非 `x-class` 条目带它才命中 G1（文案讲「条目层无 map 落点」）。两族文案 MUST NOT 合并成一句，但 MUST 都指向同一出路（容器写在值位）。
- **已知静默清单（债表：本变更只关其中一部分）**——四子闸落地后仍**允许但不产产物**或**结构上碰不到**的形态 SHALL 在此登记；新增静默 MUST 先登记再放行：

| 层 | 形态 | 今天 | 本变更后 | 归属 |
|---|---|---|---|---|
| L1 | 值位内联 object（匿名 struct） | `serde_json::Value` / `Record<string, unknown>` | **不变**（写闸放行） | 协议内合法，渲染补齐属后续变更 |
| L1 | 值位 `oneOf` / `anyOf` 无可空分支（多类型联合） | `serde_json::Value` / `unknown` | **不变** | 载荷联合的线形态未定义（既有留白），本变更只放行可空联合 |
| L1 | `x-function` 内层未知键（`param` 抄成 `params`） | 静默零参 | **不变** | 内层自由形状的既有纪律；独立变更 |
| L1 | `x-class` 的「至少一条构造通路」 | 零判据、零警告 | **不变** | 跨元素事实，判定面本期缺席 |
| L2 | `oneOf` 与 `anyOf` 并存 | 落后一支整段丢 | **关**（G4） | 本变更 |
| L2 | `default` / `const` 在其触发形态之外（非封闭枚举 / 非 union 分支） | 零消费者 | **不变** | 键-形态组合面，收益递减 |
| L2 | `minimum` / `maximum` 不在 `type: "integer"` | 零消费者 | **不变** | 同上 |

- **明确不做**：不给构图关键字补渲染（那是「加继承」，属姊妹篇）；不动 `shape_of` / `def_shape` 判序（新闸是键集 / 值域谓词，不推形态）；不新增 `ArchiApiFindingKind` 值（错误在装载期死，判据仍十值）；不给非 `x-class` object 补 map / array 渲染（那是能力扩展，不是闸）。

#### Scenario: 条目层未知键按族拒收

- **WHEN** 分别把 `allOf` / `not` / `if` / `patternProperties` / `pattern` / `format` / `minItems` / `multipleOf` 写进一个 `$defs` 条目
- **THEN** 每次均 `ApiError` 且文案点名 `$defs.<T>.<key>` + 族别（构图 / 约束）+ 一条可执行出路；允许集内的键（`type` / `properties` / `required` / `description` / `title` / `examples` / `$comment` / `x-common` / `oneOf` / `default` / 数值界 / `x-class` / `x-constructor` / `x-static` / `$ref`）组合成一个条目时通过

#### Scenario: 值位族错位与 `type` 值域各自可判

- **WHEN** 分别写条目层 `items`、条目层 `additionalProperties`（布尔与对象两形态）、条目层 `type: "array"`、条目层 `type: "null"`、条目层 `type: ["object", "null"]`
- **THEN** 五次均 `ApiError`：前两条按「条目层没有落点」报错并指向「容器写进字段位 / 参数位」，后三条按 `type` 值域报错（nullable 只属值位）；四族文案互不相等

#### Scenario: 值位五个根与四个下行口同判

- **WHEN** 分别把 `allOf` 写进 `properties.<k>.x-function.params[].schema`、`.returns`、`$defs.T.properties.<f>`（数据字段）、`$defs.T.properties.<f>.x-function.returns`（函数指针字段）、`$defs.T.x-constructor.x-function.params[].schema`、`$defs.T.x-static.<名>.x-function.returns`、`$defs.T.oneOf[0]`（载荷分支），以及三层嵌套字段（`properties.a.properties.b.allOf`）
- **THEN** 八次均 `ApiError` 且 pointer 逐处点名；同一份 schema 里 `x-function` 内层的 `params[].name` / `async` / `owner` **不被**判为未知键（值位根是枚举而非纯递归）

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
- **THEN** 全 `Ok`（条目层键集六种、值位键集六种、条目层 `type` 全 `object`，逐项 ⊆ 允许集）；`INDEX.toml` / `.i.rs` / `.i.ts` 逐字节不变

## MODIFIED Requirements

### Requirement: 引用与命名规则

接口定义内的类型身份与引用关系 SHALL 遵循五条硬规则（来源面由 md fence 换为 schema 本体，规则内容不变）：

| # | 规则 | 违反后果 |
|---|---|---|
| 1 | 身份 SHALL 为 `$defs` **键名**，MUST NOT 为 pointer 路径 | 同名两处定义 → `ApiError` |
| 2 | 每个具名类型 SHALL 在顶层 `$defs` 定义恰一次；嵌套 `$defs` 一律提升且**原名保留** | 提升名碰撞 → `ApiError`，禁静默改名 |
| 3 | 所有 `$ref` target SHALL 为 `$defs` 顶层条目 | 指向 `properties` / `items` / `allOf/0` → `ApiError` |
| 4 | 多个 `$ref` 指向同一类型时 SHALL 只生成一个定义 | 重复定义 → `ApiError` |
| 5 | MUST NOT 按结构去重（字段类型序列相同不等于同一类型） | 合并即语义错 |

- **位置语义**：第一层 `properties` 为模块导出成员（`x-function` 操作 / `$ref` 到具名类型）；`$defs` 为本模块自有类型与**透传条目**（带 `$ref` 的条目，其值指向直接子元素的 schema 文件）。**公共面** = 第一层 `properties` + 第一层经 `$ref` 可达的闭包（自动排除不出现在任何签名里的纯内部类型）。
- **键空间互斥**：`properties` 键集与 `$defs` 键集 MUST 无重名（op id 与类型名不得撞）；任一冲突即 `ApiError`，文案点名该名与冲突的键空间，MUST NOT 由后写者静默覆盖（JSON 对象会折叠成「后者胜」，丢一个导出而无任何报警）。
- **跨元素 `$ref` SHALL 用相对文件路径**：同目录 `./<叶段>.schema.json#/$defs/<name>`；跨目录的前缀由两侧分层目录逐段求出（先上溯到公共祖先、再逐段下行），由**单点函数 `paths::ref_relative(from_fqn, to_fqn)`** 产出，MUST NOT 手算、MUST NOT 用自定义 URI scheme（实测 ajv 对 `module://X#/$defs/Y` 报 `can't resolve reference`，只认标准 URI）。
- **跨元素 `$ref` 的前缀 SHALL 被逐字校验**：文件部分的 FQN 由**本元素分层目录 + 相对前缀**解出（文件名只剩叶段，单看串已不知道祖先链），再逐字比对规范形 `ref_relative(本FQN, 目标FQN) + <目标叶段>`；解不出（越界 / 带点的段）与不逐字相等都判 `ApiError`。少一个 `../` 会绕过 `apiRefMissing` 并在 `.i.ts` 里 import 一个不存在的路径、到编译期才炸。校验点 SHALL 是写闸与装载校验的**同一个** `validate_schema`（见「接口定义文件的装载校验与写闸」），文案 SHALL 给出期望串。
- **透传条目形态**：`$defs` 的透传条目 SHALL 带 `$ref`（值指向**直接子元素**的 schema 文件 + `#/$defs/<name>`），兄弟键 SHALL ⊆ **注记集**（`description` / `$comment` / `title` / `examples` / `x-common`）——注记不携带断言，故与透传并存合法；任何结构关键字（`type` / `properties` / `enum` / `const` / `items` / `oneOf` / `default` / 数值界 / `x-class` / `x-constructor` / `x-static` …）与 `$ref` 并存即 `ApiError`（携带即沦为重复定义，文案并列注记集与出路）。透传目标 FQN 由本元素分层目录 + 相对前缀反查（落点即身份）。
- **本地 `$ref` 别名判死**：`$defs` 条目的 `$ref` MUST 指向**外部契约文件**；指向本文件 `#/$defs/<名>` 即 `ApiError`，出路「同文件复用直接写 `$ref`，别名无落点」。今天这种条目既不被代码要求、也不产任何文本（两渲染器对含 `$ref` 的条目早返回，透传段又解不出目标）——纯幽灵，判死而不是给它补渲染。
- **透传判据单点**：「含 `$ref` ∧ 其余键 ⊆ 注记集」SHALL 只有一处实现，`Contract::from_schema`（`types` / `reexports` 二分）、`declared_types`（接口判据的类型面排除）、`local_defs`、`reexport_defs`、`def_shape`（`categories` 的 `reexport` 类目）与 `dto` 的 `assets.interface` 二分 MUST 共用，MUST NOT 各写一份；注记集 MUST 与条目层 / 值位允许集的注记子集是**同一个常量切片**（只定义一处，MUST NOT 两处各抄一份字面量）。渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。
- **`$id` / `title` / 落点三者一致**：`$id` MUST 等于 `<FQN>.schema.json`、`title` MUST 等于 FQN、落点（分层目录段 + 叶段主干）反查 MUST 等于 FQN；任一漂移即 `ApiError`（三处持有同一元素身份，漂移会让反查与报告文案指向不同元素）。

#### Scenario: 键空间撞名即报错（不静默覆盖）

- **WHEN** 某 schema 同时把 `T` 用作 `properties.T` 的 op 键与 `$defs.T` 的类型键
- **THEN** 写闸（`write` / `edit` 落盘前）与装载校验各报 `ApiError` 并点名 `T` 与两个键空间；盘上字节零变化（写闸分支）

#### Scenario: `$ref` 指向非顶层被拒

- **WHEN** schema 写 `$ref: "#/properties/attr"` 或 `#/properties/x/items`
- **THEN** 报错，文案指明 target 不是 `$defs` 顶层条目

#### Scenario: 跨元素 `$ref` 前缀逐字校验

- **WHEN** 某元素对子元素的透传写成 `"../Agent/Child.schema.json#/$defs/Y"`，而正确串是 `"../../Desktop/Agent/Child.schema.json#/$defs/Y"`
- **THEN** 写闸 `Err` 零落盘，文案并列「当前串」与「期望串」；改成正确串后落盘成功

#### Scenario: 注记可与 `$ref` 并存、本地别名判死

- **WHEN** 分别写透传条目 `{"$ref": "../../Desktop/Agent/Child.schema.json#/$defs/Y", "description": "Y 的透传", "$comment": "写者注"}`、同一 `$ref` 再加 `"type": "object"`、`{"$ref": "#/$defs/A"}`
- **THEN** 第一条写闸通过并被判为透传（`.i.ts` 出 `export { Y } from …`、`.i.rs` 出 `pub use …`，零本地定义）；第二条 `ApiError`（点名 `type` 与注记集）；第三条 `ApiError`（点名本地别名与「直接写 `$ref`」的出路）；三者盘上字节零变化（写闸分支）

#### Scenario: 同结构不同类型不合并

- **WHEN** schema 声明两个 `type: object` 且 `properties` 序列完全相同的类型 `TurnQuestion` 与 `ProjectConfig`
- **THEN** 生成两个独立定义、`$ref` 各自指向自己的键；MUST NOT 合并为一条

### Requirement: 关键字集、类型映射与错误面

接口定义 SHALL 只用标准 JSON Schema 关键字加**五个**扩展构造（`x-` 面封闭，MUST NOT 自造新的 `x-` 前缀键）：

| 关键字 | 语义 | 生成 |
|---|---|---|
| `object` / `const` / `default` / `oneOf` / `array` / `minimum` / `maximum` / `$ref` | 标准关键字（`enum` **已退役**，见本条末；`array` **只值位**，条目层没有具名数组落点，见「条目层与值位的键集封闭」的 E） | 见映射表 |
| `x-class` | 声明为类：`properties` 可含方法（`x-function`）与数据字段（其余值形态）；MUST 带 `type: "object"`、MUST NOT 带 `additionalProperties`；`required` 只允许列数据字段 | `pub trait`（字段投影为 `fn <名>(&self) -> T;` 访问器）/ `export interface`（字段为属性） |
| `x-function` | 函数签名：`params` / `returns` / `async` / `owner` / `description` | `pub fn` / `export type Fn = (…) => R` |
| `x-common` | 自由注记（`unit` / `note` / `since` / `owner` / `tag`）+ `degraded`（取值受封闭四值词表校验） | 不变换 |
| `x-constructor` | **仅 `x-class` 条目**：规范构造入口，单个对象 `{ "x-function": { "params": [ … ] } }`，名字固定 `new`，`returns` 禁止 | trait body `fn new(…) -> Self` / 值声明的 `new (…)` |
| `x-static` | **仅 `x-class` 条目**：「名字 → `{ "x-function": { … } }`」类型级静态方法表，名字非 `new` 且并入方法名族，返回本类型即工厂 | trait body `fn <名>(…) -> R` / 值声明的 `<名> (…)` |

- **`x-function` 的落点 SHALL 封闭四处**：`properties.<k>.x-function`（模块操作）、`$defs.<T>.properties.<k>.x-function`（函数指针字段）、`$defs.<T>.x-constructor.x-function`（构造入口）与 `$defs.<T>.x-static.<名>.x-function`（静态方法，后两处只在 `x-class` 条目内可达）；其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层、`x-function` 自身子树）即 `ApiError` 并点名 JSON pointer。位置类错误的正确处置是**搬位置**，不是在渲染期兜底。
- **类成员按形状二分**：`$defs.<T>.properties.<k>` 带 `x-function` 即方法，否则即数据字段；字段值形态沿用对象字段的 `value_type` 空间（标量 / 数组 / `$ref` / 可空 / union；内联 object 的既有退化不变）。内联 object 在**值位**是协议内合法形态（匿名 struct：`properties` + `required` 表达字段与可选性），产物补齐属后续变更——登记在「条目层与值位的键集封闭」的已知静默清单 L1。
- **`properties.<k>` 的形态 SHALL 封闭二选一**：`{ "x-function": { … } }` 或 `{ "$ref": "#/$defs/<名>" }` 且 `<名> ∈ $defs`。其余形态（内联 `object` / 数组 / `oneOf` / 裸 `type`）即 `ApiError`——内联 object 会经 `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`（编译通过、类型全丢），这是本闸存在的唯一理由。「想复用类型就放进 `$defs`，想声明操作就用 `x-function`」。
- **`x-function` 内层是自由形状**：闸只判外层形态，MUST NOT 对 `x-function` 内层（`async` / `description` / 将来可能有的 `deprecated`）做未知键校验（`x-constructor` 的 `returns` / `async` 例外已由「类型的构造入口与静态方法」定形，属**语义**约束而非未知键闸）。值位封闭的遍历器 MUST 按此分流：签名内层不是 schema，只有 `params[].schema` 与 `returns` 是值位根。
- **op 的散文说明 SHALL 落在 `x-function.description`**：写**调用方要知道的语义**（它做什么 / 边界在哪 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名（签名就在同一处，复述是第二事实源）。`Contract::from_schema` 装配 `ContractOp.signature` 时 SHALL **解包** `x-function` 并**丢弃** `description`（`emit` 只读 `params` / `returns` / `owner`，渲染无关字段不进 emit 输入）。
- **`$defs.<T>.description` 承载类型语义**，并 SHALL 进 `.i.rs` 的类型级注释（字段位与 `oneOf` 分支位同款；语义规则见「类型出生与生成属性策略」）；`$comment` 只承载**写者纪律**（人读、不生成），MUST NOT 被任何判据读取。
- **注解载体三选封闭**：`description`（进 `.i.*` 文档注释的语义：类型 / 字段 / 变体三处；TS 侧的逐值注释本变更留白）/ `$comment`（只在源文件）/ `x-*`（只在本表**五项**内）。JSONC 行注释 MUST NOT 采纳（解析器多一份真相）。`title` / `examples` 是**标准注记键**（不携带断言、可有零消费者）：它们进两张允许集的注记子集、可与透传的 `$ref` 并存，但 MUST NOT 被当作文档注释的第四类载体。
- **封闭词表 MUST 用 `oneOf: [{const, description}]` 表达**：`$defs` 条目顶层的 `enum` 数组已退役（装载期 `ApiError`，见「接口定义文件的装载校验与写闸」⑨）；`const` 只在 `oneOf` / `anyOf` 分支内合法且 MUST 是标量。退役理由：同一语义两种写法就是第二份真相，且两条路今天各缺一半（`enum` 数组没有逐值语义落点、`oneOf` + `const` 在 Rust 侧落 `Variant0` 兜底）。`oneOf` 与 `anyOf` MUST NOT 并存（两层同判，见「条目层与值位的键集封闭」G4）：两键并存时条目层优先 `oneOf`、值位优先 `anyOf`，同一份 schema 在两处含义不同。
- 映射表（`object` → `struct` / `interface`；`oneOf` / `anyOf` 的**全 `const` 分支** → Rust `enum`（unit variant + 逐变体 `///`）/ TS 字面量联合、**带负载分支** → 带负载 `enum` / union；`x-class` → `pub trait`（数据字段投影为 `fn <名>(&self) -> T;` 访问器）/ `export interface`（数据字段为属性）；`x-constructor` / `x-static` → trait body 的 `fn new(…) -> Self` / `fn <名>(…) -> R` 与同名的值声明（语义定义归「类型的构造入口与静态方法」，写法属生成器决策）；标量 → newtype / 别名；非 `required` 字段 → `Option<T>` / `{field}?: T`；显式 null 三分支 → `Option<T>` / `T | null`；`x-function` → `pub fn` / `(…) => R`；错误面 `Outcome` 信封 → `Result<T, String>` / union 或 `Promise` reject）与两条位置分派纪律 SHALL 逐条不变（`enum` 行的退役见上一条）。
- **可选与可空两轴、纯 null 档**、**数组元素位可空加括号**、**标量必 newtype 不 trait**、**构造器名 MUST NOT 作模块 op**（模块级 `properties` 键出现 `new` / `default` / `from_*` / `build` / `with_*` / `empty` / `never` / `open` 即 `apiConstructorDeclared`；**类型级构造改走 `$defs.<T>.x-constructor`**，`$defs` 条目的 `properties.new` 同样被拒但与模块面判据分立）、**枚举列举由函数承担**、**泛型不支持**、**TS 侧不做品牌类型**、**`common.json` 只承载映射规则** —— 除「构造器」一条按上述改写外，其余各条逐字沿用。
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
- **THEN** `verify_defs` 通过；`.i.ts` 出 `count: number;` 与 `open: () => boolean;`；`.i.rs` 出 `fn count(&self) -> i64;` 与 `fn open();`；去掉 `required` 后字段两侧变可选（`count?: number;` / `Option<i64>`）

#### Scenario: `required` 列方法即错

- **WHEN** `x-class` 条目的 `required` 列出 `properties.open`（`open` 带 `x-function`）
- **THEN** `ApiError`，文案点名 `$defs.Store.required[0]` 与 `open`，并给出「`required` 只列数据字段」的出路

#### Scenario: 自造 `x-` 键被拒

- **WHEN** schema 顶层出现 `x-note` / `x-owner` 一类新前缀键，或 `properties.<k>` 出现 `x-deprecated`
- **THEN** 前者触发「零未知顶层键」`ApiError`（文案列封闭六项与 `x-` 面五项）；后者触发形态白名单 `ApiError`（`properties.<k>` 只允许 `x-function` 或 `$ref`）；`$defs` 条目层出现表外前缀键另由键集封闭拒收（点名条目与键）

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** schema 的**模块级** `properties` 出现键 `new`（带 `x-function`）
- **THEN** 报 `apiConstructorDeclared` 并点名该 op；删掉该键后模块级不再出现 `new()`，构造入口改由 `$defs.<T>.x-constructor` 声明（零字段 object 条目仍自动产 `new()`）

#### Scenario: 封闭词表的两种写法只有一种合法

- **WHEN** 分别写 `{"$defs": {"Mode": {"enum": ["a", "b"]}}}` 与 `{"$defs": {"Mode": {"oneOf": [{"const": "a", "description": "甲"}, {"const": "b"}]}, "properties": {"Mode": {"$ref": "#/$defs/Mode"}}}}`
- **THEN** 前者 `ApiError`（文案点名 `$defs.Mode.enum` 与 `oneOf` + `const` 的出路）；后者写闸通过，`.i.rs` 出两个 unit variant（首个带 `/// 甲`）、`.i.ts` 出 `export type Mode = 'a' | 'b';`

### Requirement: 模块嵌套与选择性透传

父子元素的接口关系 SHALL 遵循「父 → 子」单向：父元素的 `$defs` SHALL **逐项**列出它透传的子元素导出，MUST NOT 由「子元素面的并集」自动推导。

透传 SHALL 同时表达于两处且互相一致：

| 载体 | 内容 | 用途 |
|---|---|---|
| 父 `<叶段>.schema.json` 的 `$defs` | 本地定义 **+ 透传项（带 `$ref`，目标 = 直接子元素 schema + `#/$defs/<name>`；兄弟键只许注记集）** | 机器检查 + 生成物（悬空引用编译期即报） |
| 父 `<叶段>.md` 散文 | 透传意图（人读，MUST NOT 枚举名字清单） | 人读 |

六条结构规则：

1. 透传条目 SHALL 带 `$ref`（指向子元素 schema 的 `$defs` 条目），兄弟键 SHALL ⊆ 注记集（`description` / `$comment` / `title` / `examples` / `x-common`），MUST NOT 携带结构关键字；`$ref` 指向本文件 `#/$defs/<名>` 的本地别名一律判死（见「引用与命名规则」）；`api-reexport` fence 与「散文透传列表 ≡ fence 键集」的旧规则（及其 `apiReexportDrift` 判据）**随之退役**——散文面无结构、fence 面不再被读取。
2. 父 `$defs` 与任一子元素 `$defs` 的**类型名交集必须为空**（`apiShadowing`）；MUST NOT 依赖编译器兜住（实测 `pub use drift::*` + 同名 `struct` 只给 warning）。
3. 透传目标与跨模块 `$ref` SHALL 是**直接子元素**（FQN 前缀相邻）且其 schema 在盘且该元素 `api = declared`；跨层引用（父直连孙辈）报 `apiRefMissing`。
4. 嵌套元素的父子 MUST 同属**一个 crate**（Rust 侧跨 crate 父子即 `cyclic package dependency`）⇒ `apiNestedCrossCrate`；TS 侧无此约束。
5. 子元素 MUST NOT 依赖父元素（含类型）；共享类型 SHALL 下沉到兄弟元素或消解依赖——该规则由既有 `UndeclaredDependency` 判据报，本能力 MUST NOT 新增第二条判据。
6. 透传**可递归但不展开**：A ⊃ B ⊃ C 时 A 只声明透传 B，B 内部已透传 C 则自动带出。

两条推论（逐字沿用）：**透传是选择性的**（父契约逐项手写，MUST NOT 自动推导）；**环依赖从此不可能**（跨元素 `$ref` 只剩父→子与兄弟→兄弟）。另两条明确否决逐字沿用：MUST NOT 新增契约层依赖判据；契约记录「提供什么」不记录「实现了什么」。

#### Scenario: 父契约逐项声明而不自动推导

- **WHEN** 为 `Desktop.Components.Agent` 写接口：`$defs` 只声明 barrel 实际重导出的 7 个名字中的 2 个（`AgentInput` / `AgentSessionView`），其余重导出项后续逐条追加，`AgentBlocks` / `AgentError` / `ToolCards` 三个子元素不出现
- **THEN** `$defs` 恰 2 条透传条目（带 `$ref`）、零本地定义；三个未导出子元素零出现；生成的 `.i.ts` 为 `export { AgentInput } from …` / `export { AgentSessionView } from …`；代码侧闭包可达 7 名**不构成**「应自动含 7 条」的判据

#### Scenario: 透传条目带结构关键字即错

- **WHEN** 父 `$defs` 的透传条目同时写 `$ref` 与 `type: object` / `properties`
- **THEN** 写闸与装载校验各报 `ApiError`（透传条目只许注记与 `$ref` 并存）；`apiShadowing` 亦报（与子元素类型名交集非空）

#### Scenario: 透传条目可带注记

- **WHEN** 父 `$defs` 的透传条目写 `{"$ref": "<子元素>.schema.json#/$defs/Y", "description": "透传 Y"}`（无结构关键字）
- **THEN** 写闸通过、`.i.ts` 仍出 `export { Y } from …`、`INDEX.toml` 的 `categories.reexport` 仍计 1（注记不改变透传归类）

#### Scenario: 散文不再承担透传键集

- **WHEN** 父元素文档的散文列了 5 条透传导出名而 `$defs` 只声明 2 条
- **THEN** 零判据、零错误、零计数（散文无结构、名字清单唯一持有者是 schema）；该不一致属 prompt 纪律面，MUST NOT 被任何闸或判据抓取

#### Scenario: 跨层与跨 crate 引用各报其判据

- **WHEN** 分别构造「父接口 `$ref` 孙辈元素」与「父子元素分属两个 crate」
- **THEN** 前者报 `apiRefMissing`（非直接子元素），后者报 `apiNestedCrossCrate`；两者都点名涉事 FQN

### Requirement: bootstrap 双草稿（schema 骨架 + doc 骨架）

`api::bootstrap` SHALL 一次产出**两段**草稿文本（`{ schema, doc }`），两段都是「可直接落盘」的骨架，且都**不含任何段模板**：

- **schema 骨架** SHALL 含正确的 `$schema` / `$id`（= `<FQN>.schema.json`）/ `title`（= FQN），`properties` 由代码符号生成的占位项（每个 op 一项 `{ "x-function": { "description": "", "params": [...], "returns": … } }`；每个类型一项 `{ "$ref": "#/$defs/<名>" }`），`$defs` 由代码符号生成；`description` 占位为空串 `""` 而 MUST NOT 写「（待补）」一类提示语（空串与缺省语义等价，提示语会被 `description` 的读者当正文渲染）。写闸 MUST NOT 校验 `description` 是否非空（留空是合法中间态）。
- **schema 骨架 SHALL 可直接落盘并通过写闸**：它 MUST 满足 identity / 键空间 / 形态白名单 / 镜像 / `$ref` 前缀 / 零未知顶层键 / 复用三闸（含 `required ⊆ properties`）/ **条目层与值位的键集封闭（含两层 `type` 值域）**。骨架形态因此零改动：`$defs` 条目只带 `type` + `description`（⊆ 条目层允许集），签名位只带标量 / 数组 / map / `$ref` / 映射规则键（⊆ 值位允许集；`Outcome` 信封的 `outcome` 键由映射规则表派生）。MUST NOT 产 `api-reexport` 形态的占位（透传键值是设计判断，MUST NOT 以空条目冒充已声明）。
- **doc 骨架 SHALL 只有 H1 与一句指引**：正文恰为 `# <FQN>` + 一句「段落按内容自定，先例见同目录同类元素」；MUST NOT 给任何 `##` 段名、MUST NOT 给 fence、MUST NOT 给作者注块。
- **零写盘、零新出口**：两段只经既有出口流出（agent 工具 `{ schema, doc }`），MUST NOT 创建 / 覆盖 / 删除任何文件。
- **零参数与错误面不变**：`bootstrap` 的入参（`element`）、元素不存在 / 无实现入口 / 符号抽取失败的 `Err` 面逐字不变。

#### Scenario: schema 骨架可直接落盘并过写闸

- **WHEN** 对某有符号元素调 `bootstrap`，把返回的 `schema` 原样经 `write` 落到 `<models>/…/<叶段>.schema.json`
- **THEN** 写闸通过、落盘成功、响应含「接口已校验」；随后装载零错误、`present = true`

#### Scenario: doc 骨架零段名

- **WHEN** 取同一响应的 `doc` 段
- **THEN** 正文只有两行（`# <FQN>` 与一句指引）；`grep '^## '` 零命中；`grep '```'` 零命中

#### Scenario: 无符号元素仍出两份骨架

- **WHEN** 对入口存在但抽不到任何函数与类型的元素调 `bootstrap`
- **THEN** schema 骨架的 `properties` 与 `$defs` 均为空对象且可直接落盘（等价于留白形态）；doc 骨架仍只有 H1 + 一句指引

### Requirement: 接口定义文件的装载校验与写闸（零第二份校验）

接口定义文件的合法性与「接口已校验」SHALL 由**同一个函数**（`validate_schema(fqn, text) -> Result<Contract, ApiError>`）判定，两处消费只差错误映射：

```text
① 文本层：重复键扫描（serde_json 会把重复键折叠成「后者胜」，手写「同名两处定义」会静默）
② JSON 可解析
③ identity：$id == "<FQN>.schema.json" / title == <FQN> / 落点（分层目录段 + 叶段主干）反查 == <FQN>
④ 键空间：$defs ∪ properties 无重名（op id 与类型名不撞）
⑤ 形态白名单：properties.<k> 只允许 {x-function: …} 或 {$ref: "#/$defs/<名>"}，且后者 <名> ∈ $defs
⑥ 镜像：$defs 每个键在 properties 有指向自己的 $ref
⑦ $ref 前缀：跨元素串逐字等于 ref_relative(本FQN, 目标FQN)
⑧ 零未知顶层键：$schema / $id / title / $comment / $defs / properties 之外一律拒；
   $id / title / $defs / properties 四键 MUST 在场
⑨ 复用三闸：七族名字 ASCII（含 x-static 名）/ x-function 落点封闭四处 / required ⊆ properties
   + $defs 的 x-class 骨架判据（type: "object" / 无 additionalProperties /
     required 只列数据字段 / 预留名不撞），判序即错误面
   + $defs 条目顶层的封闭词表形态（enum 数组拒收 / 裸 const 拒收 / 不可 raw 的键名拒收）
   + 条目层与值位的键集封闭（G1 条目层键集 / E 条目层 type 值域 / G2 值位键集与 type 值域 /
     G3 $ref 条目谓词与本地 alias 判死 / G4 oneOf 与 anyOf 不并存）
```

- **装载消费**：`load_contracts` 读盘后调本函数，失败 ⇒ `ApiError` **停摆**（MUST NOT 产半真报告、MUST NOT 跳过该元素继续）。
- **写闸消费**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时先调本函数，失败 ⇒ `Err` 且**零落盘**；成功 ⇒ 落盘并在响应追加「接口已校验」一行。路径判定以 sandbox 后的绝对路径落在 `<root>/<archi_models_rel_dir>/` 之下为准（目录前缀经 `foundation::layout` 派生，MUST NOT 行内字面量）；非该路径原样落盘、零校验。
- **文件级自洽，零跨元素**：本函数 MUST 只吃「本文件 + 本 FQN」。跨元素的一切（`$ref` 目标是否在模型内 / 是否直接子元素 / 目标是否 `api = none` / 目标文件在不在盘 / **`x-class` 是否真有构造通路**）仍归 `apiRefMissing` 既有判据面或后续 change——写闸做它就变成第二份判据。唯一例外是 ⑦ 的**前缀**：它只需两个 FQN 做纯计算，故留在写闸。
- **`x-class` 分支的判序固定**：`type: "object"` → 无 `additionalProperties` → `required` 只列数据字段 → `properties` 成员（方法 / 字段访问器）→ 预留名（`new` 与 `x-static` 重名）——「你不是 object」比「required 列了方法」更根本、「你是字典」比「required 列了方法」更根本；判序即错误面，MUST NOT 调换，也 MUST NOT 让新判据遮蔽既有五条 `$defs` 规则（嵌套 `$defs` / `$ref` 形态 / 重复键等仍在外层先命中）。
- **封闭词表形态三判**：① `$defs` **条目顶层**带 `enum` ⇒ `ApiError`，文案点名 `$defs.<T>.enum` 并给可执行出路（`"oneOf": [{"const": "<值>", "description": "<语义>"}, …]`）；② 条目顶层带裸 `const` ⇒ `ApiError`（`const` 只允许在 `oneOf` / `anyOf` 分支内，且 MUST 是标量）；③ 条目第一层 `properties` 的键 ∈ `{self, Self, super, crate}` ⇒ `ApiError`（目标语言无法为这些词提供 raw identifier，机械派生不成立），出路「改名」。三判都排在既有五条 `$defs` 规则与 `x-class` 分支**之后**、降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。
- **键集封闭四子闸（本变更新增，同落 ⑨）**：G1（条目层键集）/ E（条目层 `type` 值域）/ G2（值位键集与 `type` 值域）/ G3（`$ref` 条目谓词与本地 alias 判死）与 G4（`oneOf` 与 `anyOf` 不并存）的判据内容、两张允许集与两张 `type` 值域、值位根枚举与四个下行口，定义归「条目层与值位的键集封闭」；本条只钉两件事——**它们是 ⑨ 的一部分（闸数仍九道）**，且**判序落在封闭词表三判之后、`verify_class_key_positions` 与降级词表之前**。四子闸的错误文案 SHALL 点名 pointer + 族别 + 一条可执行出路，MUST NOT 只写「非法」。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中上条 `x-class` 分支（文案「与类语义互斥」），非 `x-class` 条目带它命中 G1（文案「条目层无 map 落点」）——两族文案 MUST NOT 合并，但 MUST 指向同一出路。
- **已知静默清单（债表）**：四子闸落地后仍静默的形态登记在「条目层与值位的键集封闭」的清单里（L1 允许但无产物 / L2 键-形态组合），新增静默 MUST 先登记再放行；本闸 MUST NOT 用「渲染期兜底」代替登记。
- **闸数不变**：上一版九道闸的**条数**逐字不变（新规则落 ⑨ 的 `$defs` / 值位校验内），MUST NOT 为封闭词表形态或键集封闭新增第十道闸。
- **错误面**：`Err` 的第一行自足（含文件 + 期望值 + 一条出路），MUST NOT 只写「非法」。`edit` 校验的是**替换后的正文**（不是替换前的旧文）。
- **零第二份实现**：MUST NOT 在 `write` / `edit` 侧另写一份 JSON 校验、MUST NOT 在装载侧再写一份；两处 MUST 调同一函数。渲染期 MUST NOT 重复判 `enum` / `const` / 键集 / `type` 值域的合法性（渲染器结构上收不到——写闸已拒），也 MUST NOT 为被拒形态补分支。

#### Scenario: 三类坏输入各一条 Err 且零落盘

- **WHEN** 分别以「截断的 JSON」「`$id` 与文件名不符」「`T` 同时作 op 键与 `$defs` 键」调 `write` 落 schema
- **THEN** 三次均 `Err`（文案分别点名解析位置、期望 `$id`、冲突键与两个键空间），盘上字节零变化（新建文件不产生、既有文件不被截断）

#### Scenario: 键集封闭在写闸零落盘

- **WHEN** 分别以「条目层带 `allOf`」「值位 `params[].schema` 带 `pattern`」「条目层 `type: "array"`」「本地别名 `$ref: "#/$defs/A"`」调 `write` 落 schema
- **THEN** 四次均 `Err` 且零落盘（新建文件不产生、既有文件逐字节不变），文案分别点名 `$defs.<T>.allOf` / 值位 pointer / `$defs.<T>.type` / 本地 `$ref` 并各给一条出路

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

### Requirement: 类型的构造入口与静态方法（`x-constructor` / `x-static`）

`x-` 关键字面 SHALL 由三项扩为**五项**（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），两个新键 SHALL 遵循同一落点纪律：**只允许出现在 `$defs.<T>` 条目内部，且仅 `x-class: true` 的条目可用**。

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
- **`x-class` MUST NOT 带 `additionalProperties`**（对象形态与布尔形态同拒）：`additionalProperties` 断言「键任意、值同型、无行为」，与「类」语义互斥；条目层对它是零消费者（`trait_block` / `interface_block` 只读 `properties`），放行即静默丢；且 `is_zero_field_object`（只判 `type == "object"` ∧ `properties` 空）会对它反噬出 `impl <trait> { pub fn new() … }`（E0404）。错误文案的出路 MUST 可执行且 MUST NOT 把人引到第二个静默：① 去掉 `x-class` **并去掉 `additionalProperties`** 变纯数据（条目层仍无 map 落点 ⇒ 键值对容器写在值位：`x-function.params[].schema` / `returns` / 字段位）；② 若本意是「类成员」，去掉 `additionalProperties`——类成员写在 `properties`（方法 / 字段访问器），没有实例字典面。**两侧同拒**：无 `x-class` 的 `object` 条目带 `additionalProperties` 由「条目层与值位的键集封闭」G1 拒收（文案讲「条目层无 map 落点」，与本条的「与类语义互斥」分立）——条目层没有 map 落点，放行只能静默丢。
- **两条预留名判据**（新增，同属「写闸消灭静默」，均为文件级自洽事实）：① `x-class` 条目的 `properties` 键 MUST NOT 为 `new`（保留给 `x-constructor`）——与构造器同名即在同一 trait body 产两处 `fn new`（`E0428`）；② `x-static` 的名字 MUST NOT 与该条目 `properties` 的键重名——两表在 Rust 合成同一命名空间，重名即 `E0428`。两条的出路句分别指向 `x-constructor` 与「改名或合并」。
- **生成面（生成器决策，不是协议判据）**：Rust 侧 `x-class` 条目的 `properties` 成员按迭代序渲染：带 `x-function` 出 `fn <名>(签名);`，数据字段出 `fn <名>(&self) -> T;`（非 `required` 包 `Option<T>`；名字经 `field_ident` 派生，关键字出 `r#`）；构造器与静态写进 trait body（`fn new(params) -> Self;` / `fn <名>(params) -> R;`，复用既有 `method_signature`）；trait 不可实例化 ⇒ 不产 `T::new` 见证行，绑定发生在 **impl 处**（实现该 trait 的具体类型必须补齐 `fn new` 且签名逐项相符，编译器强制）。TS 侧保留 `export interface T { … }`（形状承诺）并在 `x-constructor` / `x-static` 至少一项在场时追加同名值声明 `export declare const T: { new (params): T; <名>(…): R };`（类型 / 值同名共存，`isolatedModules` 下成立；两者皆无时零值声明，产物与今天逐字节相同）。协议文本 MUST NOT 出现任何目标语言语法字面。object 条目的产物零变化（零字段 object 仍自动产零参 `new()` 与见证行）。
- **`x-class` 条目 MUST NOT 被自动构造器命中**：自动零参 `new()` 与其见证行的判据 SHALL 显式排除 `x-class`（trait 不是类型本体，`impl <trait>` 与 `fn() -> super::<trait>` 都不可编译）。该排除与本 requirement 的 `type: "object"` 断言**同批**落地——否则空 trait 必然被命中。
- **至少一条构造通路（类的存在条件）**：每个 `x-class` MUST 至少有一条——① `x-constructor`；② `x-static` 中返回本类型 `$ref` 的方法（工厂；多个取声明序首个）；③ 任一 `x-function.returns` 指向它（父 / 兄弟元素的工厂 op 也算——**跨元素**事实）。**判定面本期缺席**：`validate_schema` 的纪律是「文件级自洽、零跨元素」，通路判定与成员比对一并归后续 change；本期写闸放行、零判据、零警告，规则文本 MUST NOT 因此下沉到写闸，也 MUST NOT 因此被读成「已在已知静默清单之外」。
- **`INDEX.toml` 口径不变**：`$defs` 形状判定的判序 MUST NOT 变（`x-class` 先于 `scalar` / `object`）⇒ `categories` 仍记 `class`，`types` / `ops` / `degraded` 三项计数口径逐字不变。
- **零第二份判据**：上述全部规则落装载期 `validate_schema` 的同一实现（`verify_defs` 与 `contract::verify` 同趟），MUST NOT 在渲染期重复判定，MUST NOT 在写工具侧另写一份。

#### Scenario: 构造入口与静态方法的生成形态

- **WHEN** 某 `api = declared` 元素的 `$defs.Store` 为 `{"type":"object","x-class":true,"properties":{"count":{"x-function":{}}},"x-constructor":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}]}},"x-static":{"open":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}],"returns":{"$ref":"#/$defs/Store"}},"default_path":{"x-function":{"returns":{"type":"string"}}}}}}`
- **THEN** `.i.rs` 的 trait body 内（按声明序）出 `fn new(path: &str) -> Self;` 与 `fn open(path: &str) -> Store;` / `fn default_path() -> String;`；`.i.ts` 出 `export interface Store { … }` 加 `export declare const Store: { new (path: string): Store; open (path: string): Store; default_path (): string; };`；`INDEX.toml` 的该元素 `categories.class` 仍为 1、`types` 不因新键变化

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
- **THEN** 两者均 `ApiError`，点名 `additionalProperties` 并给两条出路（去掉 `x-class` 且去掉 `additionalProperties` 变纯数据、键值对容器写在值位 / 若本意是方法集合则去掉该键）；该条目 MUST NOT 抵达渲染期

#### Scenario: 非类条目带 `additionalProperties` 也错（文案分立）

- **WHEN** 写 `{"$defs": {"Bag": {"type": "object", "additionalProperties": {"type": "string"}}}}`（无 `x-class`）
- **THEN** `ApiError` 命中 G1 的「条目层无 map 落点」文案（MUST NOT 命中「与类语义互斥」那条），出路指向值位容器；把该条目改成值位用法（字段位 / 参数位）后通过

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

## Module Contract

### 模块增量：条目层与值位键集封闭（defs-entry-key-closure-gate）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/schema.rs` | `$defs` 与值位规则的唯一实现 + 四张封闭集 | 新增条目层允许集 / 条目层 `type` 值域 / 值位允许集 / 值位 `type` 值域四个常量（值位允许集 = 静态 19 键 ∪ `common.json` 规则表经 `protocol_key` 归一的协议键，**派生不手抄**；注记子集**读**与谓词同处的共享切片）；`verify_defs` 的 `$ref` 分支由六项黑名单改为「兄弟键 ⊆ 注记集」+ 本地 `$ref` 判死（G3 / B1）；逐条目末尾新增 G1 / E（条目层）与 G2（值位，枚举式根 + 四个下行口），判序在既有五条 `$defs` 规则、`x-class` 分支、封闭词表三判之后，`verify_class_key_positions` 与降级词表之前；`validate_schema` 的九道闸条数**与签名**不变（映射键经 `meta()` 的 `include_str!` 纯函数取，零读盘）；`DEGRADED_KINDS` / `degraded_marks` / `build_index` / `verify_class_*` 逐字不变；函数与常量命名归 dev-design（语义固定为「两个谓词 + 四集 + 一注记切片」） |
| `crates/core/archi/src/api/contract.rs` | `Contract` 投影 + 复用三闸 | **注记集切片 + 透传谓词**的持有处（落点建议：`contract.rs`——`schema` / `check` / `emit` / `mod` / `dto` 五处都已有指向它的依赖边，**零新增依赖边**；`schema` 读同一份切片做允许集判定）；`Contract::from_schema` 的 `types` / `reexports` 二分改读它；`verify`（七族名字 / 落点封闭四处 / `required ⊆ properties`）与其第四条闸逐字不变 |
| `crates/core/archi/src/api/check.rs` | 判据求值 | `is_pure_ref_alias` **更名并改判据**（含 `$ref` ∧ 兄弟键 ⊆ 注记集）；`declared_types` 的排除面随之变成「是透传条目即排除」；`missing_contracts` 的其余面（构造器双向排除、签名归一致性、`line = 0` 口径）逐字不变；判据词汇、两支首错序、`category_of` 零改动 |
| `crates/core/archi/src/api/emit/mod.rs` | 渲染分流 | `local_defs` / `reexport_defs` 改读同一透传谓词（MUST NOT 各写一份 `contains_key("$ref")`）；`notice_lines` / `declared_ops` / `warn_missing_x_class` / `reject_generics` 逐字不变 |
| `crates/core/archi/src/api/mod.rs` | `def_shape`（`categories` 类目） | `def_shape` 的 `$ref` 支改读同一透传谓词（`reexport` 类目语义不变）；`index_entries` / `categories_of` / `render_all` / `bootstrap` / `load_contracts` / `enabled` 逐字不变 |
| `crates/core/archi/src/dto.rs` | `assets.interface` 二分 | `types` / `reexports` 二分改读同一透传谓词（注记可与 `$ref` 并存 ⇒ 该条目归 `reexports`）；三数组语义与 `abstract` 四形态逐字不变 |
| `crates/core/archi/src/api/emit/rust.rs` / `emit/ts.rs` | 渲染面 | **零改动**：两处「含 `$ref` 早返回」保留（直连渲染的测试路径仍可达，注释改准为「结构上收不到，保留为稳健性」）；组合 / 约束关键字**零字面量**（源码自证即「闸挡在装载期、渲染期不兜底」的机械判据） |
| `packages/desktop/package.json` | 版本纪律 | `version` 0.7.36 → **0.7.37**（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动——`meta.tool_version` 取它，动了会让全部生成物头注释 diff）；三条命令串逐字不变 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `validate_schema` 签名 | 零改动 | `(fqn, text) -> Result<Contract, ApiError>`；写闸与装载期仍调同一函数（四子闸经它自动生效） |
| `ArchiApiFindingKind` / `severity()` / `category` / `REPORT_VERSION` | 零改动 | 仍十值 / 三档 / 七值 / `3`；本变更零新判据、零档位变化（错误在装载期死） |
| IPC 命令面 / DTO / `src/types/generated/**` | 零改动 | 零字段新增；`bindings:export` 幂等 |
| `crates/tools/archi-api-gen` / 三条命令串 | 零改动 | `generate` / `--check` / `bootstrap` 与 `api:export` / `api:check` / `check` 逐字不变 |
| `.dev-team/architecture/models/**` 的 13 份 `.schema.json` + 6 份模型 TOML | 零改动 | 接口面与拓扑逐字节不变（存量逐项 ⊆ 允许集，实测零回归） |
| `crates/infra/agent/src/archi-knowledge.md` | 零改动 | 体量锚余量仅 8 B / 19 B（骨架 1823 / 门限 1831、全文 2012 / 门限 2031）⇒ 键集封闭与已知静默清单**只落本 spec**，MUST NOT 加进知识文本 |
