# 提案: defs-entry-key-closure-gate

> **变更**: defs-entry-key-closure-gate（即 explore 里的「静默闸：`$defs` 条目层与值位的键集封闭」；方案本体 = explore §0–§9 的方案与实测 + §10 的四项裁决落定、两个新裁决点与四子闸定稿 + 本篇五处补正）
> **日期**: 2026-12-01
> **状态**: draft
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是闸地图、§2 是六类静默实测、§3 是三子闸原稿、§10 是裁决落定与最终四子闸）
> **性质**: **装载期闸一次原子交付**——把「写了却没有」从静默改成写闸错误：`$defs` 条目层与**值位**各加一张封闭允许集与 `type` 值域集，并把 `$ref` 条目的三份判据收敛成一处谓词。**零新元素、零新关系、零新导出、零生成物 diff**；闸数仍九道（新规则落 ⑨）。
> **不含**: 组合关键字（`allOf` 等）的渲染与「继承」（属姊妹篇 `x-class-inheritance-support`，本变更只让「写不出来」变成「写得出来才有产物」）；`x-function` 内层未知键闸（裁决 C：记清单、独立变更）；值位内联 object 的渲染补齐（裁决 A2）；本地 `$ref` 别名的渲染（B2，姊妹篇的裁决面）；`$defs` 字段形状判据。

---

## 问题

### 一 · `$defs.<T>` 是全仓唯一没有键集闸的位置

别处全是封闭词表：顶层六键封闭、`properties.<k>` 恰一键二选一、`x-` 面五项、`x-class` 骨架、降级词表四值、封闭词表三判。只有 `$defs.<T>` 条目层与**值位**是开放的——于是凡「JSON Schema 认、本协议零消费者」的写法都在这里**静默蒸发**：写闸放行、产物编译通过、类型少一半。

| 闸 | 覆盖面 | 结论 |
|---|---|---|
| ⑤ 形态白名单（`properties.<k>` 恰一键） | 只扫**顶层** `properties` | 它的立闸理由原话是「内联 object 会经 `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`——这是本闸存在的唯一理由」，而 `$defs.T.properties.f` 写内联 object **照旧静默**：理由成立的地方，恰是闸不覆盖的地方 |
| ⑨ `$defs` 五条规则 + `x-class` + 封闭词表三判 | 全是**值形态**规则 | 没有一条是键集规则；同文件的 `verify_class_members` 注释明写「外层另加键不判」——既有纪律是「`x-function` 内层自由形状」，被顺带读成了「条目层也自由」 |
| 顶层六键封闭 | 只判文档顶层 | `$defs` 条目是自由对象；值位（字段 / `items` / `params[].schema` / `returns`）无人过问 |

### 二 · 六类静默（逐条实测，产物按当前代码推）

| 类 | 写法 | 今天的产物 | 成因 |
|---|---|---|---|
| 甲 | `$defs.Child` 带 `allOf: [{"$ref": Base}]` | `.i.rs` 出 `pub trait Child { fn a(); }`、`.i.ts` 出 `interface Child { a(): void }`——**Base 的成员零出现** | `def_shape` / `shape_of` 的判序（`$ref → x-class → union → 标量 → object`）全不认 `allOf`；`trait_block` / `interface_block` 只读 `properties` |
| 乙 | 条目层 `type: "array"` + `items` | `pub struct Tags {\n}` / `export interface Tags {}`（可编译、可实例化、字段全无），`INDEX.toml` 的 `categories.object` 还多计一笔 | `is_scalar` 只认四标量、`is_unit_object` 要求 `type == "object"` ⇒ 落 `Shape::Struct` ⇒ 读缺省 `properties` |
| 丙 | 条目层 `type: "object"` + `additionalProperties` | `pub struct T;` + 自动零参 `new()`（声明为「键任意、值 string」的字典，产物是无字段 struct） | `is_unit_object` 对缺省 `properties` 用 `unwrap_or(true)` |
| 丁 | `$ref` + 兄弟键（如 `description`） | 契约要求「代码里有 `B`」（`apiMissing`），但生成物两侧零字节——要么手写、要么恒红 | `is_pure_ref_alias` 要求「`$ref` 是唯一键」；渲染器又对含 `$ref` 的条目早返回、透传段解不出本地目标 |
| 戊 | 值位 `allOf` / `{"type":"string","enum":["a","b"]}` | Rust `serde_json::Value`（兜底）/ TS `unknown`；闭集 `a\|b` 变任意 string | `value_type` 判序 `$ref → 映射规则 → 可空 → type 分派`，其余落兜底；`enum` 只在条目层退役过 |
| 己 | 本地纯 `$ref` alias（`B: {"$ref": "#/$defs/A"}`） | 合法声明、合法导出、**无产物、无判据**（连 `apiMissing` 都不要求代码有它） | 过闸（单键 ⇒「纯 alias」）；两渲染器 `continue`；`is_pure_ref_alias` 为真 ⇒ 不进 `declared_types` |

### 三 · 判据停在边界前的另两条证据

- **导出名与产物名的关系只在一处被断言**：闸 ⑥ 说「`$defs` 只定义、`properties` 才导出」，产物侧没有任何「每个导出名至少一行文本」的断言——丁 / 己 因此能在「契约绿、产物空」的状态里长期存在。
- **同一事实三份谓词**：`$ref` 条目的身份今天由三种判据各问一遍（「含 `$ref`」/「`$ref` 恰一键」/「不含 `$ref`」），共 **9 处消费点**（定义 1 + 消费 8，见提案 §五 补正 ④）——两份就够漂移，三份是必然。

### 四 · 一句话结论

**这不是「再补几条黑名单」，而是给 `$defs` 条目层与值位各立一张允许集**：表外的键一律拒（不是「忽略」），表内的键各点名一个消费者（没人读的键不进表）；`$ref` 条目只剩「透传」一类，本地别名判死。

---

## 提案

### 一 · 四子闸（同落 ⑨，**闸数不变**）

既有先例：封闭词表三判就是「塞进 ⑨ 而非新开闸」，spec 明写「闸数不变」。本方案同形——九道闸的**条数**逐字不变，四条新判据都落在 ⑨ 的 `$defs` / 值位校验内：

```
⑨（同落。G1 / E / G2 / G4 的判序排在既有五条 $defs 规则、x-class 分支、封闭词表三判之后，
   verify_class_key_positions 与降级词表之前；G3 是既有 ② 的改写，落点不变）
  ├ G1  条目层键集封闭（allowlist；不含 items / additionalProperties）
  ├ E   条目层 type 值域封闭（{object,string,integer,number,boolean} ∪ 缺省）
  ├ G2  值位键集封闭 + 值位 type 值域（含 array / null / 数组形态）
  ├ G3  $ref 条目谓词单点化（含 $ref ∧ 其余 ⊆ 注记集）+ 本地 alias 判死（B1）
  └ G4  oneOf 与 anyOf 不并存（顺手治：允许集内唯一会整段丢语义的组合）
之后：verify_class_key_positions（全文档单趟）→ 降级词表（仍在最后）
```

G3 的落点是**既有 ②**（`$ref` 形态与兄弟键），不是新判据：把六项黑名单换成「非注记即错」，并在同一分支判死本地 `$ref`。判序的两处硬约束：① 新判据 MUST NOT 遮蔽既有五条 `$defs` 规则、`x-class` 骨架与封闭词表三判（既有纪律原话）；② `x-class` 条目带 `additionalProperties` 先命中骨架分支（文案「与类语义互斥」），非 `x-class` 条目才落到 G1（文案「条目层无 map 落点」）——两族文案分立、出路同一。

### 二 · 四张封闭集（allowlist 的正当性 = 逐键点名消费者）

| 集 | 内容 | 差异点 |
|---|---|---|
| 条目层允许集（19 键） | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` | **不含** `items` / `additionalProperties`（值位族错位，给专属文案） |
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` | 缺省合法；拒 `array` / `null` / 数组形态（nullable 只属值位） |
| 值位允许集（19 键 + 动态） | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `description` / `$comment` / `title` / `examples` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-common`，**外加映射规则表的协议键**（现网恰 `outcome`） | **含** `properties` + `required`（值位内联 object，裁决 A2）与 `items` / `additionalProperties`；映射键从 `common.json` 派生（MUST NOT 手抄） |
| 值位 `type` 值域 | 上五行 + `array` + `null`，外加数组形态 `[X]` / `[X, "null"]` | 数组形态非 `null` 项恰一个（多类型联合会被静默丢，故拒） |

**注记集是一个常量切片**（`description` / `$comment` / `title` / `examples` / `x-common`）：两张允许集的注记子集与 G3 的兄弟键判据 MUST 读**同一个**切片——否则「注记在条目层合法、在字段位非法」的双轨就回来了。

**逐键消费者对照**：允许集的正当性靠一张「键 → 消费者」表钉住（条目层 19 行 + 值位 19 行，见 spec 的 ADDED 条）；零消费者的键只有两类**显式例外**——注记（不携带断言），以及裁决 A2 保留的值位 `properties` / `required`（协议内合法、产物待补，登记在 L1）。此外值位允许集含一组**动态键**：`common.json` 的规则名经 `protocol_key` 归一（现网恰 `outcome`），MUST 从规则表派生、MUST NOT 手抄。

**拒收族（allowlist 的补集，文案按族给）**：

```
构图族  allOf / not / if / then / else / dependentSchemas / dependentRequired /
        dependencies / patternProperties / propertyNames / unevaluated* / prefixItems /
        contains / minContains / maxContains      ← 断言了组合，产物零兑现
约束族  pattern / format / minLength / maxLength / minItems / maxItems / uniqueItems /
        multipleOf / minProperties / maxProperties ← 断言了约束，产物零兑现
```

### 三 · 值位遍历器的形状（枚举式根 + 四个下行口，**MUST NOT 纯递归**）

```
R1 模块 op        properties.<k>.x-function.params[].schema / .returns
R2 条目成员       $defs.<T>.properties.<f>   ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns 是根；
                                              否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns
R5 union 分支     条目层 oneOf / anyOf 的每个分支（同是值位：分支走同一 value_type 渲染）

visit_value 的下行口（四个，不是三个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

**为什么不能纯递归**：`x-function` 内层是自由形状（裁决 C 明写 MUST NOT 设未知键闸），纯递归会把 `params[]` 元素的 `name` / `async` / `owner` 当未知键拒掉；R2 不分流会把所有**方法成员**拒掉。值位根必须**枚举式**给出，而不是「碰到对象就判」。

**为什么值位也要**：丁 / 戊 的症状与 ⑤ 的立闸理由逐字同源（编译通过、类型全丢），只治条目层等于把同一个坑挪进字段位。

### 四 · 决策表

| # | 决策 | 内容 | 依据 |
|---|---|---|---|
| D1 | 判据形态 = **allowlist** | 不是黑名单；允许集逐键点名消费者，无消费者的键不进表；新增键 MUST 改 spec 的集表 | 黑名单只能追上「已经踩过的坑」；`$defs` 的开放面无法穷举 |
| D2 | 射程 = **条目层 + 值位**（中档） | 不扩到全文档任意对象（`properties.<k>` 已由 ⑤ 封、`x-function` 内层按既有纪律自由） | 全文档档收益递减；只治条目层等于挪坑 |
| D3 | 条目层 `type` 值域封闭（**E**） | 允许五行 ∪ 缺省；拒 `array` / `null` / 数组形态；与 G1 的 `items` 专属文案合流（同一出路） | `type` 是条目层最高频的键，值域越界是「写了就有」面最大的一块；`array` 那一行在今天的关键字表里本来就悬空 |
| D4 | 透传谓词单点化 + 本地 alias 判死（**G3 + B1**） | 谓词 = 含 `$ref` ∧ 其余 ⊆ 注记集；6 个消费面共用；`$defs` 条目的 `$ref` 指本文件 `#/$defs/<名>` 一律 `ApiError`；同一兄弟键纪律也覆盖值位（值位 `$ref` + `type` 一类同样拒）；两处渲染期早返回保留不删 | 三份谓词必然漂移；本地 alias 补渲染（B2）是「继承-lite」，属姊妹篇裁决面 |
| D5 | 条目层 `additionalProperties` **治**（裁决 A） | 拒 + 专属文案；同批反转「只治一侧」句 | 与 `allOf` 同一病因；留白会让「封闭集」出现唯二的例外，读者要记两套规则 |
| D6 | 值位内联 object **允许**（裁决 A2） | 值位允许集含 `properties` + `required`；产物仍是 `serde_json::Value` / `Record<string, unknown>` ⇒ 进**已知静默清单 L1** | 判据从「渲染器认不认」改成「这个形态是否协议内合法」——匿名 struct 是标准 JSON Schema 的一等形态，产物缺席是渲染能力缺口，不是协议的静默 |
| D7 | `title` / `examples` **允许**（裁决 D） | 两层允许集同步 +2；进注记集 | 纯注记不含断言；拒它只会让人把注记塞进 `description` |
| D8 | `oneOf` 与 `anyOf` 并存即错（**G4**） | 两层同判；出路「只留一个」 | 允许集内唯一会整段丢语义的组合；两层今天的优先级还相反，同一份 schema 在两处含义不同 |
| D9 | 清单落 **spec**、不进知识文本（裁决 C） | 「已知静默清单」是 spec 里的债表 bullet | `archi_knowledge_test.rs` 的字节锚只剩 8 B / 19 B 余量（骨架 1823 / 门限 1831、全文 2012 / 门限 2031），加一行必超 |

### 五 · 与 explore 的五处补正（explore 未写明，照抄会误杀）

| # | explore 原文 | 本篇 | 证据 |
|---|---|---|---|
| ① | §10.9 值位 `type` 值域 = 「条目层 ∪ `array` ∪ 数组形态」 | **补 `null`**：值位允许 `type: "null"`（纯 null 档） | `nullable_breakdown` 有专门分支（`Some("null")` ⇒ `non_null: None`），spec 映射表也写着「纯 null 档 → `Option(Unknown("null"))` / `null`」——不补就把既有合法形态判死 |
| ② | §10.9 的根枚举写「`$defs.<T>.properties.<f>`」整条进 visit_value | **按形状分流**：带 `x-function` 的成员是签名（其 `params[].schema` / `returns` 才是值位根），否则该值本身是值位 schema | 方法成员的值是 `{ "x-function": … }`；直接 visit 会把 `x-function` 当未知键，**所有方法成员全拒** |
| ③ | §10.9 的根枚举是四条 | **补第五条**：条目层 `oneOf` / `anyOf` 的每个分支也是值位根 | `variants_block` 对每个分支调 `value_type`（`const` 分支走标量、其余走载荷）——分支里的 `allOf` 今天同样兜底静默 |
| ④ | §10.5「7 个位置、3 种谓词」 | **9 个位置**（定义 1 + 消费 8：`declared_types` / `Contract::from_schema` / `dto` 二分 / `reexport_defs` / `local_defs` / `def_shape` / 两渲染器早返回），其中两处早返回**保留不删** | 实测 `grep`：`contains_key("$ref")` 与 `get("$ref")` 共 9 处；早返回是「直连渲染的稳健性」既有注释，留着但它不再承担判据 |
| ⑤ | §10.9 的值位允许集是静态 19 键 | **补映射规则协议键**（动态）：`common.json` 的规则名经 `protocol_key` 归一后是值位合法键（现网恰 `outcome`），允许集 MUST 从规则表派生 | `json_type` 对 `Outcome<T>` 就产 `{"x-common": …, "outcome": {…}}`；`value_type` 的规则展开先于 `type` 分派读它 ⇒ 静态表会**拒掉 bootstrap 自己起草的合法骨架**与全部 `Outcome` 信封写法 |

### 六 · 能力清单（五项）

| 项 | 内容 | 落点 |
|---|---|---|
| G1 + E | 条目层键集（含值位族错位专属文案）+ 条目层 `type` 值域 | `schema.rs` |
| G2 | 值位键集 + `type` 值域 + 值位 `enum` 拒收（出路 `oneOf` + `const`） | `schema.rs` |
| G3 + B1 | 透传谓词单点化（6 消费面）+ 本地 alias 判死 | `contract.rs`（建议持有处）+ `schema.rs`（写闸）+ 五个消费点 |
| G4 | `oneOf` / `anyOf` 并存拒收（两层） | `schema.rs` |
| 债表 | 已知静默清单（L1 四行 + L2 三行） | `spec.md`（D9） |

---

## 能力

### 新增能力

无。键集封闭是 `desktop-archi-api` 内「接口定义文件的装载校验与写闸」与「关键字集、类型映射与错误面」两条既有 requirement 的正面扩张；拆成新能力会把同一张关键字表变成两份持有者。

### 修改的能力

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-api` | **ADDED ×1 + MODIFIED ×6** | ① ADDED「条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）」：allowlist 原则与逐键消费者、四张集（含两层 `type` 值域与数组形态）、G1/E/G2/G3/G4 的判据与族别文案、枚举式值位根 + 四个下行口、判序与「闸数不变」、两处拒同一键的文案分工、债表（L1 四行 + L2 三行）、明确不做。② MODIFIED「引用与命名规则」：透传条目 = 带 `$ref` ∧ 兄弟键 ⊆ 注记集；本地 `$ref` 判死；透传判据单点（6 消费面）。③ MODIFIED「关键字集、类型映射与错误面」：`array` 收窄为「只值位」、内联 object「协议内合法、产物待补」、`oneOf` 与 `anyOf` 不并存、`title`/`examples` 归注记。④ MODIFIED「模块嵌套与选择性透传」：透传项形态（注记可与 `$ref` 并存）与新增正例 scenario。⑤ MODIFIED「bootstrap 双草稿」：骨架过闸清单补「条目层与值位的键集封闭」。⑥ MODIFIED「接口定义文件的装载校验与写闸」：⑨ 清单补四子闸、判序落点、`additionalProperties` 两族分工、债表指针、闸数不变。⑦ MODIFIED「类型的构造入口与静态方法」：「只治一侧」反转为「两侧同拒」，并改准 `x-class` 的 `additionalProperties` 出路 |
| `desktop-archi-api-check` | **ADDED ×1 + Module Contract 增量 ×1** | ADDED「透传条目退出 `apiMissing` 的类型面」：判据只对本地定义求值、读**同一透传谓词**、注记不改变分类、坏形态在装载期死（不产半真报告）。Module Contract 增量登记谓词更名 + `declared_types` 排除面随动；判据词汇十值、两支首错序、档位与纳管口径逐字不变 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-agent` | `assets.interface` 三数组语义不变（`types` = 本地定义、`reexports` = `$ref` 透传）：本变更让实现**追上**该句——含注记的 `$ref` 条目从 `types` 改归 `reexports`，正是「本地定义」的反面。知识文本（`archi-knowledge.md`）零改动：字节锚余量 8 B / 19 B ⇒ 键集封闭与债表只落 spec（D9） |
| `desktop-archi-drift` | 报告槽位、`status` / `passed` 推导、判据分桶零改动（判据十值、`error` 两档、`REPORT_VERSION = 3` 逐字不变） |
| `desktop-archi-contract-panel` / `desktop-archi-canvas` | `INDEX.toml` 的 `categories` 键集合不变（`reexport` 类目只换谓词、不换语义）；零新 `kind` / `category` |
| `desktop-archi-model` / `repo-archi-model` | 拓扑与模型数据零变化：不新增 / 删除元素、关系、字段；`.dev-team/architecture/graph/**` 逐字节不变 |
| `desktop-ipc-type-bindings` / `desktop-app-shell` | 零 DTO / 零命令 / 零 IPC 面；`bindings:export` 应零 diff |
| `desktop-write-protection` | 写闸射程与相位锁面零改动（变的是闸内判据，不是写权与拒串结构） |
| `desktop-phase-prompts` | 无新工具、无新相位步、无写权变化 ⇒ prompt 面零改动 |
| `desktop-crate-layout` | 零依赖变化：不新增 / 删除任何 `Cargo.toml` 条目 |
| `desktop-corpus-regression` | drift 语料自足且零 `$defs`（唯一一份 schema 只有 `properties`）⇒ 金样零 diff |
| `desktop-checks-domain` / `desktop-test-execution` / `desktop-archi-gate` | 门禁链四段与命令串逐字不变 |

---

## 变更范围

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | ① 四张集（条目层允许集 / 条目层 `type` 值域 / 值位允许集 / 值位 `type` 值域；值位允许集的**映射规则键从 `common.json` 派生**，注记子集读与谓词同处的共享切片）；② `verify_defs` 的 `$ref` 分支改写：六项黑名单 → 「兄弟键 ⊆ 注记集」，同分支判死本地 `$ref`（G3 / B1）；③ 逐条目末尾新增 G1 + E（条目层，排在封闭词表三判之后）；④ 新增值位遍历（G2）：枚举式根 R1–R5 + 四个下行口 + 值位 `enum` 拒收；⑤ `validate_schema` 的闸清单 doc 块与 `verify_defs` 头注释同步（九道闸条数与签名不变）；⑥ `DEGRADED_KINDS` / `degraded_marks` / `build_index` / `verify_class_members` / `verify_class_key_positions` 逐字不变。函数与常量命名归 dev-design（语义固定为「两个谓词 + 四集 + 一注记切片」） |
| `.../api/contract.rs` | **注记集切片 + 透传谓词**的持有处（建议：`contract.rs` 已被 `schema` / `check` / `emit` / `mod` / `dto` 五处依赖 ⇒ 零新增依赖边；`schema` 读同一份切片做允许集判定）；`Contract::from_schema` 的 `types` / `reexports` 二分改读它；`verify` 与其第四条闸逐字不变 |
| `.../api/check.rs` | 别名谓词更名 + 判据改写；`declared_types` 的过滤面随之变成「是透传条目即排除」；`missing_contracts` 其余面（构造器双向排除、签名归一致性、`line = 0`）与判据求值序零改动 |
| `.../api/emit/mod.rs` | `local_defs` / `reexport_defs` 改读同一透传谓词（MUST NOT 各留一份 `contains_key("$ref")`）；`notice_lines` / `declared_ops` / `warn_missing_x_class` / `reject_generics` 逐字不变 |
| `.../api/mod.rs` | `def_shape` 的 `$ref` 支改读同一谓词（`reexport` 类目语义不变）；`index_entries` / `categories_of` / `render_all` / `bootstrap` / `load_contracts` / `enabled` 逐字不变 |
| `.../dto.rs` | `assets.interface` 的 `types` / `reexports` 二分改读同一谓词；三数组语义与 `abstract` 四形态逐字不变 |
| `.../api/emit/rust.rs` / `emit/ts.rs` | **零逻辑改动**：两处「含 `$ref` 早返回」保留不删（注释改准为「结构上收不到，保留为稳健性」）；组合 / 约束关键字保持零字面量（源码自证即「闸挡在装载期、渲染期不兜底」的机械判据） |
| `packages/desktop/package.json` | `version` 0.7.36 → **0.7.37**（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动——`meta.tool_version` 取它，动了会让全部生成物头注释 diff）；三条命令串逐字不变 |

### 契约资产（理由文档；本相位写）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「不变量 · 契约面」增一条**键集封闭**：`$defs` 条目层与值位各持一张允许集、每个键必须点名消费者、组合与约束关键字零支持（写了即装载期拒，不是放行后静默丢）、两层 `type` 值域不对称（条目层是具名类型，数组与 map 只出现在值位，nullable 只属值位）、「允许但暂无产物」与「键-形态组合残留」登记在已知静默清单（债表在规格里，新增静默须先登记）。MUST NOT 列任何导出名（导出名归同目录 `.schema.json`） |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零改动**（本元素的公开面仍是两个纯标量 op 与空 `$defs`；本变更加的是内部闸，不是导出） |
| `.dev-team/architecture/graph/model/*.toml` | **零改动**（零新元素 / 零新关系 / 零字段变化） |

### 测试文件

| 文件 | 改动 |
|---|---|
| `.../api/schema_test.rs` | 新增六组语料：① **正例**（允许集全键组合 / `x-class` 三键 / `$ref` + 注记 / 映射信封 `{"x-common", "outcome"}`）；② **反例逐键参数化**（`allOf` / `not` / `if` / `then` / `else` / `patternProperties` / `propertyNames` / `dependentSchemas` / `dependentRequired` / `unevaluatedProperties` / `prefixItems` / `contains` / `pattern` / `format` / `minLength` / `minItems` / `uniqueItems` / `multipleOf` 各 `Err`，文案点名 `$defs.<T>.<key>` 与族别；表外映射键如 `result` 亦 `Err`）；③ **值位族错位**（条目层 `items` / `additionalProperties` → 专属文案，不落通用未知键族）；④ **值位封闭**（`$defs.T.properties.f.allOf` / `params[].schema.allOf` / `returns.allOf` / 三层嵌套 / 函数指针字段 `returns` / 构造入口 / 静态方法 / union 分支 全 `Err`；值位 `enum` 数组 `Err` 且出路指 `oneOf` + `const`；值位允许集八形态 `Ok`）；⑤ **互不遮蔽**（`{嵌套 $defs + allOf}` 先报嵌套、`{x-class 缺 type + allOf}` 先报 `type`、`{条目层 enum + allOf}` 先报封闭词表第一判、`{x-class + additionalProperties}` 先报类语义）；⑥ **源码自证**（`emit/{rust,ts}.rs` 内 `"allOf"` / `"patternProperties"` / `"if"` 字面量零命中） |
| `.../api/mod_test.rs`（bootstrap 闭环） | 一条闭环用例：对一个返回 `Outcome<T>` 的符号调 `bootstrap`，把 `schema` 原样过 `validate_schema` ⇒ `Ok`（映射键 `outcome` 派生自规则表；把 `common.json` 的一条规则名换掉后该形态自动跟随/失效，靠既有 `protocol_key` 单点） |
| `.../api/check_test.rs` | 别名六形态边界用例按新判据改判（注记 + `$ref` ⇒ 透传；结构关键字 + `$ref` ⇒ 非透传，且该形态装载期即拒）；源码自证用例的计数锚随更名与新消费点**重算**（MUST NOT 放宽计数或删断言） |
| `.../api/mod_test.rs` / `.../dto_test.rs` | 酌情补一条「`$ref` + `description` 的条目归 `reexports`」的正例（`def_shape` 的 `reexport` 类目与 `assets.interface` 二分同源）；既有断言逐字不变 |
| `.../api/schema_test.rs` 的存量回归驱动 | 把在盘 13 份 schema 与 corpus schema 作为 fixture 全量过 `validate_schema`（一条驱动，避免手抄） |

### 生成物

| 产物 | 期望 |
|---|---|
| `.dev-team/architecture/graph/INDEX.toml`、`crates/core/archi/src/lib.i.rs`、`crates/infra/archi/src/lib.i.rs` 等全部 `.i.*` | `api:export` 后**逐字节不变**（存量零 `allOf` / 零条目层 `additionalProperties` / 零 `type: array` / 零值位内联 object；`meta.tool_version` 取 `CARGO_PKG_VERSION`，crate 版本不动 ⇒ 头注释不动）⇒ `api:check` 零差异、`archi_api check` 的 `mismatched` / `orphaned` / `missing` 三列仍空 |
| `packages/desktop/src/types/generated/**` | 零 diff（`bindings:export` 幂等） |

### 不要修改

| 对象 | 理由 |
|---|---|
| `.../api/emit/{rust,ts}.rs` 的渲染逻辑 | MUST NOT 为组合关键字补渲染（那是「加继承」，属姊妹篇）、MUST NOT 为本地 alias 补渲染（B2 是姊妹篇裁决面）、MUST NOT 在渲染期兜底任何被闸拒的形态（AC「渲染器零分支」） |
| `crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge_test.rs` | 体量锚余量 8 B / 19 B ⇒ 加一行必超；清单落 spec（D9）。MUST NOT 抬锚 |
| `.../api/check.rs` 的判据词汇面与 `drift/report.rs` | `ArchiApiFindingKind` 十值、`severity()` 三档、`category` 七值、`REPORT_VERSION = 3` 逐字不变；本变更零新判据 |
| `.../dto.rs` 的三资产字段形状 | 只许换二分谓词，MUST NOT 改字段 / 语义 / `abstract` 四形态 |
| `.dev-team/architecture/models/**/*.schema.json`、`graph/model/*.toml` | 接口面与拓扑零改动（存量逐项 ⊆ 允许集）；`Archi.md` 只增理由，不增导出名 |
| `.../api/common.json` | 映射规则表；摘要进全部生成物头注释 ⇒ 改它即全量重生成 |
| `openspec/specs/**` 基线 | delta-only：本 change 只在自己的 `specs/` 下写 delta，归档时才并入基线 |
| `packages/desktop/src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` | 版本纪律：crate 版本行与 `tauri.conf.json` 均不随动 |
| 前端产品代码 | 零 UI 改动（判据词汇与 `categories` 键集合都不变） |

---

## 验收标准

1. **AC1 · 条目层键集与 `type` 值域**：允许集内的键组合成一个条目时 `Ok`；表外键逐键参数化各 `Err`，文案点名 `$defs.<T>.<key>` + 族别（构图 / 约束）+ 一条可执行出路；条目层 `items` / `additionalProperties` 落**专属文案**（不落通用族）；条目层 `type: "array"` / `"null"` / `["object","null"]` 各 `Err` 并指向「容器写进字段位 / 参数位」；`{object,string,integer,number,boolean}` 与缺省全过。
2. **AC2 · 值位封闭**：R1–R5 五个根与四个下行口各一反例 `Err`（pointer 逐处点名），`x-function` 内层的 `params[].name` / `async` / `owner` **不被**判未知键；值位 `enum` 数组 `Err` 且出路指 `oneOf` + `const`；值位合法八形态（内联 object / `array` + `items` / map / `$ref` + 注记 / 数值界 / `type: "null"` / `["string","null"]` / 映射信封 `{"x-common", "outcome"}`）全过，且内联 object 的产物仍是 `serde_json::Value` / `Record<string, unknown>`（「允许但无产物」可红绿）；映射键从规则表派生——把 `outcome` 换成表外键即 `Err`，且 `bootstrap` 对返回 `Outcome<T>` 的符号所起草的 schema 能原样过写闸。
3. **AC3 · 透传条目与本地 alias**：`$ref` + 任一注记键（五词逐个）⇒ `Ok` 且被判为透传（`types` 面零、`reexports` 面有它、生成物零本地定义）；`$ref` + 任一结构关键字 ⇒ `Err` 且文案并列注记集；本地 `#/$defs/<名>` ⇒ `Err` 并给「直接写 `$ref`」的出路；`oneOf` + `anyOf` 并存两层各 `Err`。
4. **AC4 · 判序与不遮蔽**：四子闸与既有五条 `$defs` 规则、`x-class` 骨架、封闭词表三判**各自独立可判**（单独保留任一条仍 `Err`、文案互不相等）；并存时按固定序报先命中者；`x-class` + `additionalProperties` 命中「与类语义互斥」、非类条目命中「条目层无 map 落点」，两族文案不相等；`validate_schema` 的**闸条数仍九道**（清单 doc 块可判）。
5. **AC5 · 存量零回归（硬闸）**：在盘 13 份 `.schema.json` + `archi/tests/corpus/**` 的 schema 全过 `validate_schema`；`api:export` 后 `INDEX.toml` 与全部 `.i.*` **逐字节不变**（含头注释）；`api:check` 零差异、退出码 0。
6. **AC6 · 判据词汇零变化**：`ArchiApiFindingKind::ALL` 长度 10、`severity()` 三档、`category` 七值、`REPORT_VERSION = 3` 逐字不变；`apiFindings` 读数与基线（35 条 `docMissing`）逐字相同；`archi_api check` 的 `mismatched` / `orphaned` / `missing` 仍全空。
7. **AC7 · 谓词单点**：透传谓词定义恰一处；6 个消费面全部经它（源码断言：`fn` 定义 1 处、`local_defs` / `reexport_defs` / `def_shape` / `declared_types` / `Contract::from_schema` / `dto` 各 1 处调用）；两处渲染期「含 `$ref` 早返回」仍在（MUST NOT 删）；注记集常量只定义一次。
8. **AC8 · 渲染器零分支**：`emit/{rust,ts}.rs` 内 `"allOf"` / `"patternProperties"` / `"if"` / `"then"` / `"pattern"` / `"unevaluatedProperties"` 字面量零命中（源码自证）——闸挡在装载期、渲染期不兜底。
9. **AC9 · 契约面与债表**：`Backend.Core.Archi.schema.json` 逐字节不变（仍两 op / 零类型）；`Archi.md` 增且只增一条不变量（零导出名、零判据长表）；spec delta 里的已知静默清单 L1 四行 + L2 三行逐项在案，并与实现里仍然静默的形态逐项对应（新增静默必须先登记）。
10. **AC10 · 改动集与版本**：`git status --porcelain` 的改动集 ⊆ 本提案「变更范围」所列文件（另加本 change 目录全量：`proposal.md` / `explore.md` / `specs/**` / `reports/**`）；`package.json` version 恰 0.7.36 → 0.7.37、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` 基线零改动（delta-only）；delta 形态合规（MODIFIED 整段拷贝后改、每条 `### Requirement` 至少一个 `#### Scenario:` 且标记恰 4 个 `#`）。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R-1 | **爆炸半径比 explore 原稿估计的大**：`additionalProperties` / `type: "array"` / 值位内联 object 是 JSON Schema **最常用**的写法（远常用过 `allOf`），外部工作区若有存量会在写闸 / 装载期立刻红。 | 这是有意的收紧（那些 workspace 今天的产物本来就是错的）：文案必须给可执行出路（容器写值位 / 写 `oneOf` + `const` / 字段位），MUST NOT 只写「非法」；本仓实测零回归（13 份 + corpus 全过）作硬闸；收紧清单在 spec 里逐族列出，便于外部按族修。 |
| R-2 | **allowlist 变成新的静默源**：放行一个没人读的键 = 把静默挪了个位置；新增消费者时忘了把键加回表，或新增键时忘了点名消费者。 | 允许集逐键点名消费者（spec 集表 + 实现处行注释），新增键 MUST 改 spec；AC1 / AC9 双向锚（键在表内必须可渲染、渲染读取的键必须在表内）。 |
| R-3 | **值位遍历误伤 `x-function` 内层**（裁决 C 明确不封）：纯递归会把 `params[].name` / `async` / `owner` 判成未知键，R2 不分流会把所有方法成员判死。 | 值位根 MUST 枚举式（R1–R5），MUST NOT 纯递归；AC2 有对应语料（`x-function` 内层零误伤 + 方法成员正例）；实现侧把「根枚举」写成单一函数，禁「碰到对象就判」。 |
| R-4 | **值位 `type` 值域与 `nullable_breakdown` 分叉**：允许集若漏 `null` / 数组形态 / union，合法形态会被判死；若多允许（如 `["string","integer"]`）则渲染器静默丢第二个。 | 值域集从 `nullable_breakdown` 的三形态取事实（纯 null / 类型数组 / union），提案 §五 补正 ① 已把 `null` 补回；多类型联合一律拒（非 `null` 项恰一个）；语料用「三轴对拍」（可空轴 / 可选轴 / 纯 null）覆盖。 |
| R-5 | **G4 推翻两处既有优先级**（条目层 `oneOf` 优先、值位 `anyOf` 优先）：拒收后两处优先级不再可达，但若只改一处，另一处仍静默丢一支。 | 两层同判、同一实现；AC3 两层各一反例；整改后 `union_choices` 与 `nullable_breakdown` 的调用方都不再需要「优先级」语义（留着无害）。 |
| R-6 | **谓词更名波及源码自证测试**：`check_test.rs` 现有计数锚是「定义 1 + 调用 3」，改名 + 新消费点后必变。 | 测试面按新事实**重算**（MUST NOT 放宽计数或删断言）；AC7 用「定义恰一处 + 六消费面各一处」替代旧计数；`fn` 名在计划里固定下来（dev-design 定名后同批改锚）。 |
| R-7 | **生成物零 diff 的前提被顺手破坏**：`meta.tool_version` 取 `CARGO_PKG_VERSION`（`src-tauri/Cargo.toml`），一旦有人顺手抬 crate 版本，全部生成物头注释都会 diff。 | 「不要修改」表显式列出 `src-tauri/Cargo.toml` / `tauri.conf.json`；AC5 / AC10 双向锚。 |
| R-8 | **知识文本体量锚**：`archi_knowledge_test.rs` 的字节锚只剩 8 B / 19 B，把「键集封闭」加进 `archi-knowledge.md` 会超并逼人抬锚。 | 债表与键集封闭只落 spec（D9）；「不要修改」表列出该 md 与它的测试文件。 |
| R-9 | **文档句与实现绑定**：`Archi.md` 的不变量若实现被裁剪（例如 G4 或 E 不做），文档就成了「写了没做」。 | 文档改动与实现同批；裁哪条就同批回退对应句子（评审时一并看）。MUST NOT 先写「已封闭」再留例外。 |
| R-10 | **与姊妹篇的交界**：`x-class-inheritance-support` 若先落地（把 `allOf` 变成合法写法），本变更的 allowlist 会挡住它。 | 本变更的 allowlist 是独立事实；继承若来，MUST 改本 requirement 的集表与判据（而不是「先放行再补渲染」）。姊妹篇的「不做」已把 `allOf` 判为不渲染，两侧一致。 |
| R-11 | **explore 的三处枚举补正若被照抄漏掉**：值位 `type` 漏 `null` ⇒ 纯 null 档判死；R2 不分流 ⇒ 方法成员全拒；根枚举漏 union 分支 ⇒ 分支里的 `allOf` 继续静默。 | 三者（§五 补正 ①②③）已写进 ADDED requirement 的遍历器形状与集表；AC2 的八反例 + 八正例覆盖；dev-design 不得把「枚举式根」简化成纯递归。 |
| R-12 | **`oneOf` / `anyOf` 并存是新拒收，外部无存量可参照**：两层优先级相反这件事此前无人记录，读者可能以为「两个都写更保险」。 | 文案必须说明后果（落后一支整段丢 + 两层优先级相反），出路「只留一个」；债表把该条记为「本变更关（L2 ①）」，其余两条组合面明确仍静默（L2 ②③）。 |
| R-13 | **值位允许集若写成静态 19 键，会拒掉映射规则自产的合法写法**：`bootstrap` 对 `Outcome<T>` 的草稿、以及任何手写的 `{"x-common": …, "outcome": {…}}` 都含映射键 `outcome`——静态表让「骨架可直接落盘」这条既有承诺当场失效，且失效点出现在**写闸自己起草的文本**上。 | 值位允许集 MUST 从 `common.json` 的规则表**派生**协议键（同一 `ApiMeta.common`、同一 `protocol_key`），MUST NOT 手抄规则名；`validate_schema` 签名不变（`meta()` 是 `include_str!` 的纯函数，零读盘）；AC2 有 `outcome` 正例 + 表外键反例，测试面另加一条「`bootstrap` 草稿（含 `Outcome` 返回）原样落盘可通过」的闭环用例。 |
