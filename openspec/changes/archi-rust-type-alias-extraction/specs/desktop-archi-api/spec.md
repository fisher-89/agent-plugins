## MODIFIED Requirements

### Requirement: 关键字集、类型映射与错误面

接口定义 SHALL 只用标准 JSON Schema 关键字加**五个**扩展构造（`x-` 面封闭，MUST NOT 自造新的 `x-` 前缀键）：

| 关键字 | 语义 | 生成 |
|---|---|---|
| `object` / `const` / `default` / `oneOf` / `array` / `minimum` / `maximum` / `$ref` | 标准关键字（`enum` **已退役**，见本条末；`array` 与对象型 `additionalProperties` 在条目层与值位同为合法形态——条目层即**具名容器类型**，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」） | 见映射表 |
| `x-class` | 声明为类：`properties` 可含方法（`x-function`）与数据字段（其余值形态）；MUST 带 `type: "object"`、MUST NOT 带 `additionalProperties`；`required` 只允许列数据字段。顶层内联与 `$defs` 两处同一形状；公共 / 内部只由 `properties` 导出面决定（只约束关系面；元素内部代码面全公开） | `pub struct`（`pub(crate)` 字段；**零 inherent 访问器**——对外读面由 schema 显式 `&self` 方法承担）+ `trait <C>Protocol`（构造 / 静态 / 方法；impl 手写；实例方法接收器由 `x-function.mutates` 决定）/ `export interface <C>`（数据字段**可变、零 `readonly`**：schema 属性即全公开）+ `export interface <C>Constructor`（**仅当有构造 / 静态时产出**；`x-constructor` 缺省而有 `x-static` 时补隐式零参 `new (): <C>`；**`properties` 完全为空时零实例 interface**，`new` 与指向本类型的 `$ref` 一律落 `unknown`；不产值声明） |
| `x-function` | 函数签名：`params` / `returns` / `throw` / `async` / `owner` / `description` / `mutates`（只许 class 实例方法；§「接收者变异标记」）。模块级 `properties.<k>` 的值 = function 导出；class 条目内 = 方法 / `x-constructor` / `x-static` | 模块 function：`pub type <F> = fn(…) -> …;`（PascalCase 伴生类型别名，`pub`）+ 签名见证 `const _: <F> = super::<f>;` + 手写 `pub fn` / `.i.ts` 类型别名 `<F>`；class 成员：生成 `<C>Protocol` trait（`mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`），手写 `impl` |
| `x-common` | 自由注记（`unit` / `note` / `since` / `owner` / `tag`）+ `degraded`（取值受封闭四值词表校验） | 不变换 |
| `x-constructor` | **仅 `x-class` 条目**：规范构造入口，单个对象 `{ "x-function": { "params": [ … ] } }`，名字固定 `new`，`returns` / `throw` 禁止 | trait body `fn new(…) -> <C>` / `<C>Constructor` 的 `new (…)` |
| `x-static` | **仅 `x-class` 条目**：「名字 → `{ "x-function": { … } }`」类型级静态方法表，名字非 `new` 且并入方法名族，返回本类型即工厂 | trait body `fn <名>(…) -> R` / `<C>Constructor` 的 `<名> (…)` |

- **`x-function` 的落点 SHALL 封闭四处**：`properties.<k>.x-function`（模块操作）、`$defs.<T>.properties.<k>.x-function`（函数指针字段）、`$defs.<T>.x-constructor.x-function`（构造入口）与 `$defs.<T>.x-static.<名>.x-function`（静态方法，后两处只在 `x-class` 条目内可达）；其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层、`x-function` 自身子树）即 `ApiError` 并点名 JSON pointer。位置类错误的正确处置是**搬位置**，不是在渲染期兜底。
- **类成员按形状二分**：`$defs.<T>.properties.<k>` 带 `x-function` 即方法，否则即数据字段；字段值形态沿用对象字段的 `value_type` 空间（标量 / 数组 / `$ref` / 可空 / union；内联 object 的既有退化不变）。内联 object 在**值位**是协议内合法形态（匿名 struct：`properties` + `required` 表达字段与可选性），产物补齐属后续变更——登记在「条目层与值位的键集封闭」的已知静默清单 L1。
- **`properties.<k>` 的形态 SHALL 封闭三种**：`{ "x-function": { … } }`、`{ "$ref": "#/$defs/<名>" }`（且 `<名> ∈ $defs`）或 `{ "$ref": "<相对前缀><叶段>.schema.json#/properties/<op>" }`（同 crate 子元素 schema 的 **op reexport 指针**：fragment 固定 `#/properties/<op>`、`<op>` 过 `is_identifier`；别名键撞构造器名即写闸 `ApiError`，见「op reexport 契约词汇与生成物投影」）。其余形态（内联 `object` / 数组 / `oneOf` / 裸 `type`，以及 fragment 不是 `#/properties/<op>` 的 `$ref`）即 `ApiError`——内联 object 会经 `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`（编译通过、类型全丢），这是本闸存在的唯一理由。「想复用类型就放进 `$defs`，想声明操作就用 `x-function`，想以别名再导出子元素 op 就用 op 指针」。
- **`x-function` 内层是自由形状**：闸只判外层形态，MUST NOT 对 `x-function` 内层（`async` / `description` / `mutates` / `throw` / 将来可能有的 `deprecated`）做未知键校验（`x-constructor` 的 `returns` / `async` / `throw` 例外已由「类型的构造入口与静态方法」定形，`mutates` 的落点 / 值位由「接收者变异标记」定形，`throw` 的值位根由「错误通道 `throw`（函数级键）与 `outcome` 信封退役」定形，均属**语义**约束而非未知键闸）。值位封闭的遍历器 MUST 按此分流：签名内层不是 schema，只有 `params[].schema`、`returns` 与 `throw` 是值位根。
- **op 的散文说明 SHALL 落在 `x-function.description`**：写**调用方要知道的语义**（它做什么 / 边界在哪 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名（签名就在同一处，复述是第二事实源）。`Contract::from_schema` 装配 `ContractOp.signature` 时 SHALL **解包** `x-function` 并**丢弃** `description`（`emit` 只读 `params` / `returns` / `owner` / `throw`，渲染无关字段不进 emit 输入）。op reexport 键没有 `x-function`——其 `ContractOp.signature` 恒为 `{}`、`reexport` 位记目标（见「op reexport 契约词汇与生成物投影」）。
- **`$defs.<T>.description` 承载类型语义**，并 SHALL 进 `.i.rs` 的类型级注释（字段位与 `oneOf` 分支位同款；语义规则见「类型出生与生成属性策略」）；`$comment` 只承载**写者纪律**（人读、不生成），MUST NOT 被任何判据读取。
- **注解载体三选封闭**：`description`（进 `.i.*` 文档注释的语义：类型 / 字段 / 变体三处；TS 侧的逐值注释本变更留白）/ `$comment`（只在源文件）/ `x-*`（只在本表**五项**内）。JSONC 行注释 MUST NOT 采纳（解析器多一份真相）。`title` / `examples` 是**标准注记键**（不携带断言、可有零消费者）：它们进两张允许集的注记子集、可与透传的 `$ref` 并存，但 MUST NOT 被当作文档注释的第四类载体。
- **封闭词表 MUST 用 `oneOf: [{const, description}]` 表达**：`$defs` 条目顶层的 `enum` 数组已退役（装载期 `ApiError`，见「接口定义文件的装载校验与写闸」⑨）；`const` 只在 `oneOf` / `anyOf` 分支内合法且 MUST 是标量。退役理由：同一语义两种写法就是第二份真相，且两条路今天各缺一半（`enum` 数组没有逐值语义落点、`oneOf` + `const` 在 Rust 侧落 `Variant0` 兜底）。`oneOf` 与 `anyOf` MUST NOT 并存（两层同判，见「条目层与值位的键集封闭」G4）：两键并存时条目层优先 `oneOf`、值位优先 `anyOf`，同一份 schema 在两处含义不同。
- 映射表（`object` → `struct` / `interface`；`oneOf` / `anyOf` 的**全 `const` 分支** → Rust `enum`（unit variant + 逐变体 `///`）/ TS 字面量联合、**带负载分支** → 带负载 `enum` / union；`x-class` → `pub struct`（`pub(crate)` 字段，零 inherent 访问器）+ `pub trait <C>Protocol`（实例方法 `mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`）/ `export interface <C>` + `<C>Constructor`（仅当有构造 / 静态时；数据字段为**可变**属性，零 `readonly`）；`x-constructor` / `x-static` → trait body 的 `fn new(…) -> <C>` / `fn <名>(…) -> R` 与 `<C>Constructor` 的同名成员（无值声明；语义定义归「类型的构造入口与静态方法」，写法属生成器决策）；标量 → newtype / 别名；**具名容器（条目层 `array` / `map`）→ Rust newtype 元组结构体（`Vec<T>` / `BTreeMap<String, T>`）/ TS 类型别名（`T[]` / `Record<string, T>`）**；非 `required` 字段 → `Option<T>` / `{field}?: T`；显式 null 三分支 → `Option<T>` / `T | null`；`x-function` → `pub type <F>` + 见证 + `pub fn` / `export type <F>` + `(…) => R`；`throw` 值位（函数级错误通道）→ Rust `Result<T, E>` / TS `{ ok: T } | { err: E }`——两槽模板由渲染器原生硬编码，不经 `common.json`，`T` 缺省 → `Result<(), E>` / `{ ok: void } | { err: E }`）与两条位置分派纪律 SHALL 逐条不变（`enum` 行的退役见上一条）。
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

### Requirement: bootstrap 双草稿（schema 骨架 + doc 骨架）

`api::bootstrap` SHALL 一次产出**两段**草稿文本（`{ schema, doc }`），两段都是「可直接落盘」的骨架，且都**不含任何段模板**：

- **schema 骨架** SHALL 含正确的 `$schema` / `$id`（= `<FQN>.schema.json`）/ `title`（= FQN），`properties` 由代码符号生成的占位项（每个 op 一项 `{ "x-function": { "description": "", "params": [...], "returns": … } }`——`throw` 仅在该符号有 `throw` 时写出，与 `"async": true` 同款可选键；每个类型一项 `{ "$ref": "#/$defs/<名>" }`），`$defs` 由代码符号生成；`description` 占位为空串 `""` 而 MUST NOT 写「（待补）」一类提示语（空串与缺省语义等价，提示语会被 `description` 的读者当正文渲染）。写闸 MUST NOT 校验 `description` 是否非空（留空是合法中间态）。
- **schema 骨架 SHALL 可直接落盘并通过写闸**：它 MUST 满足 identity / 键空间 / 形态白名单 / 镜像 / `$ref` 前缀 / 零未知顶层键 / 复用三闸（含 `required ⊆ properties`）/ **条目层与值位的键集封闭（含两层 `type` 值域）**。骨架形态按下列三则分派，产物全落允许集内：
  - **类型别名条目按 RHS 投影（条目层小投影）**：`kind == Type ∧ face == Type ∧ returns` 非缺省（`Unknown("")` / `Unknown("()")` 算缺省 → 原模板）的符号 SHALL 按 RHS 投影为条目层合法形状——`Str` / `OwnedString` → `{"type": "string"}`；`Int` → `{"type": "integer"}`；`Float` → `{"type": "number"}`；`Bool` → `{"type": "boolean"}`；`List(inner)` → `{"type": "array", "items": json_type(inner)}`；`Map(inner)` → `{"type": "object", "additionalProperties": json_type(inner)}`；`Optional(inner)` → 折平取内层；`Named(name)` → `{"x-common": {"note": "待剪枝：类型别名 → <name>"}}`（不写 `type`）；`Unknown(raw)` → 既有 `json_type` 的「待剪枝：raw」注记。其余类型条目（struct / enum / trait、TS interface / type alias 的 `returns = Unknown("")`）仍 `{"type": "object", "description": ""}`。`items` / `additionalProperties` 内照旧 `$ref`（内层复用 `json_type`）。
  - **签名位**只带标量 / 数组 / map / `$ref`（⊆ 值位允许集）；`throw` 有值时写 `"throw": <json_type(throw)>`（值位根）。`common.json` 规则表已置空 ⇒ 草稿不再产任何协议键（`outcome` 信封不再出现）。
  - **伴生名过滤（丢类型保 op）**：非 Function 符号若其名等于任一已起草 Function 的伴生类型别名（`naming::function_alias`，与写闸同源；构造器除外），SHALL 静默丢弃（草稿无注释位）——否则 `$defs.<F>` 与写闸 `verify_companions` 相撞，破坏「草稿可直接过写闸」。MUST NOT 按文件后缀（`.i.rs`）或名字后缀（`Protocol`）猜——`.i.rs` 里有正牌 `$defs` 的 struct / enum，草稿要收；`CatalogProtocol` / `AgentProviderProtocol` 一类是正牌声明。`<C>Protocol` / `<C>Constructor` 不参与本过滤（草稿从不产 `x-class`，`verify_companions` 不会对这两族报错）。`schema_draft` 的签名 MUST NOT 变化（`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处）——伴生名名单在函数体内现算。
  - MUST NOT 产 `api-reexport` 形态的占位（透传键值是设计判断，MUST NOT 以空条目冒充已声明）。
- **模块级只收自由符号**：schema 骨架的模块级 `properties` / `$defs` SHALL 只收 `owner` 为空的符号；`owner` 非空的符号（class 成员 / impl 方法）属于其声明容器，MUST NOT 被起草成模块级 op 或 `$defs` 类型——成员完整性归生成的 trait / interface 与编译器。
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

#### Scenario: 伴生名别名不进草稿且草稿仍过写闸

- **WHEN** 临时元素的入口写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 与 `pub fn is_identifier(token: &str) -> bool`，同级 `lib.i.rs` 写 `pub type IsIdentifier = fn(&str) -> bool;`，调 `bootstrap` 后把 schema 草稿原样送 `validate_schema`
- **THEN** 草稿的 `$defs` 与 `properties` 均无 `IsIdentifier`；`validate_schema` 通过（写闸零 `ApiError`）；若草稿仍出 `IsIdentifier`，`verify_companions` 会因伴生名与声明名重名报 `ApiError`

#### Scenario: 真类型不被伴生名过滤误伤、冲突时丢类型保 op

- **WHEN** 同一元素再写一个正牌 `pub struct Config;` 调 `bootstrap`；另一夹具写 `pub fn walk_run` + `pub struct WalkRun`
- **THEN** 前者 `Config` 仍在草稿的 `$defs`（`{"type":"object","description":""}`）与 `properties`（`$ref` 镜像）；后者草稿只留 op `walk_run`（`WalkRun` 被丢），照样过写闸

#### Scenario: 类型别名条目按 RHS 投影

- **WHEN** 对含 `pub type Count = u32;`、`pub type Names = Vec<String>;`、`pub type Labels = BTreeMap<String, u8>;`、`pub type Wrap = Vec<Mode>;`（`Mode` 为同元素 enum）与 `pub type NodeKey = (String, u32, ChangeStepKind, u32);` 的元素调 `bootstrap`
- **THEN** 草稿的 `$defs.Count` = `{"type":"integer"}`、`$defs.Names` = `{"type":"array","items":{"type":"string"}}`、`$defs.Labels` = `{"type":"object","additionalProperties":{"type":"integer"}}`、`$defs.Wrap` = `{"type":"array","items":{"$ref":"#/$defs/Mode"}}`、`$defs.NodeKey` = `{"x-common":{"note":"待剪枝：(String, u32, …)"}}`；`properties` 各带同名 `$ref` 镜像；整份草稿过写闸

### Requirement: 类型的构造入口与静态方法（`x-constructor` / `x-static`）

`x-` 关键字面 SHALL 由三项扩为**五项**（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），两个新键 SHALL 遵循同一落点纪律：**只允许出现在 `x-class: true` 的条目内部**（`$defs.<T>` 或顶层内联 class 条目；两处同一套闸与渲染器）。

- **落点封闭**：`object` / `enum` / `oneOf` / `anyOf` / 标量 / 纯 `$ref` alias 上出现任一新键即 `ApiError` 并点名条目与该键；顶层键封闭六项、`properties.<k>` 的形态白名单逐字不变。理由：`object` 是 JSON Schema 原有的类型，代表**纯数据、无行为、非测试主体**，其实例由 `properties` + `required` 的字面量构造——再声明构造入口只会制造第二份真相。类与数据的分界是 `x-class` 位：带 `x-class` 的 object 是类（可有方法 / 数据字段 / 构造 / 静态），不带的是纯数据对象；有方法仍是行为面的典型信号，但不再是分界判据。
- **`x-function` 落点由二处扩为四处**：`properties.<k>.x-function`（模块操作）/ `$defs.<T>.properties.<k>.x-function`（方法 / 函数指针字段）/ `$defs.<T>.x-constructor.x-function`（构造入口）/ `$defs.<T>.x-static.<名>.x-function`（静态方法）；后两处只在 `x-class: true` 的条目内可达。`x-function` 自身的子树仍不合法（函数值内部不得再有函数作为值），其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层）仍 `ApiError` 并点名 JSON pointer。
- **`x-constructor` 的形态**：**单个对象**（不是「名字 → 签名」表）`{ "x-function": { "params": [ … ] } }`。`params` 可省（= 零参）；`returns` MUST NOT 出现（构造器的返回面由语义固定为本类型）；内层 `async` MUST NOT 为 `true`（构造器是个值而非 future，两语言都没有异步构造——放行只能静默丢该标志）；`throw` MUST NOT 出现（构造没有错误通道——与 `returns` / `async: true` 同款语义约束）。名字**固定 `new`**：构造是类型的唯一入口，名字不携带信息，故不设名字槽位、不入名字族；需要别名构造（`open` / `from_path`）的类型写进 `x-static` 并返回本类型。内层其余键沿用「`x-function` 内层自由形状」，MUST NOT 增设未知键闸。
- **`x-static` 的形态**：「名字 → `{ "x-function": { … } }`」对象。名字 MUST 是 ASCII 标识符、MUST NOT 为 `new`（保留给构造器），并入既有「**方法名**」标识符族（族别数仍七）；值的内层自由形状（`params` / `returns` / `throw` / `async` / `description`）。返回本类型 `$ref` 的条目即**工厂**。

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

- **WHEN** 分别构造 `x-constructor` 带 `returns`、`x-constructor.x-function` 带 `"async": true`、`x-constructor.x-function` 带 `"throw": {"type": "string"}`、`x-static` 名写作 `new`、`x-static` 名写作 `open-it`
- **THEN** 五次均 `ApiError`：前三条点名 `returns` / `async` / `throw` 与「构造器的返回面由语义固定 / 没有异步构造 / 构造没有错误通道」的出路；第四条点名保留名并指向 `x-constructor`；第五条按「方法名」族报非 ASCII 标识符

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

### Requirement: 条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）

`$defs` 条目层与**值位**的键集 SHALL 各由一张**封闭允许集**（allowlist，不是黑名单）判定——表外一律 `ApiError`，MUST NOT 先放行、再指望渲染器兜底。允许集的正当性 SHALL 逐键标注**消费者**：无消费者的键 MUST NOT 进表（放行一个没人读的键，只是把静默挪了个位置）。本条与「接口定义文件的装载校验与写闸」⑨ 是同一实现的两个描述面，闸数仍九道。

- **四张封闭集**（持有者是 `api::schema` 的四张集；其中值位允许集的映射规则键从 `common.json` 派生，其余为静态常量；常量名归 dev-design，语义固定）：

| 常量 | 内容 | 说明 |
|---|---|---|
| 条目层允许集 | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` / `items` / `additionalProperties` | **含** `items` / `additionalProperties`（本变更：具名容器落点；适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表） |
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` / `array` | 缺省合法；`array` 为具名数组落点（`items` 必填）；`null` 与数组形态仍拒（nullable 只属值位） |
| 值位允许集 | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `description` / `$comment` / `title` / `examples` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-common`，**外加映射规则表的协议键** | 静态 19 键 + `common.json` 规则名经 `protocol_key` 归一的协议键（**规则表已置空 ⇒ 动态部分为零键**，`outcome` 不再合法；派生机制保留）；**含** `properties` + `required`（值位内联 object 是协议内合法形态）与 `items` / `additionalProperties` |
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
        oneOf · anyOf   → union_choices（TS 值与条目同源展开 union；Rust 可空联合经 nullable_breakdown）
        const           → variants_block（union 分支）
        minimum · maximum · exclusive*  → integer_type（经 value_type）
        x-common        → degraded_marks
        properties · required           → **裁决 A2 例外**（内联 object 协议内合法，产物待补 ⇒ L1）
        description     → doc_line（字段注释）
        default · $comment · title · examples → 零消费者 / 注记
```

- **映射规则的协议键是值位允许集的动态部分**：`common.json` 每条规则名经单点 `protocol_key` 归一后是值位的一个合法键。允许集 MUST 从规则表**派生**这一组键（同一 `ApiMeta.common`，零第二份清单），MUST NOT 手抄规则名——增删规则必须自动跟随，否则草稿与真实契约会在下一次改表时被自己的闸拒。本变更把规则表内容置空（`{}`，机制与 `parse_common` / `meta.common` 保留）⇒ 动态键集为空、`outcome` 键从此是表外键（`ApiError`）；错误通道改由函数级 `throw`（值位根，不是协议键）承载，见「错误通道 `throw`（函数级键）与 `outcome` 信封退役」。
- **条目层 `items` / `additionalProperties` 落点（本变更）**：两键不再是「值位族错位」——条目层已具名容器落点，适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役（该族文案不再存在）。
- **E · 条目层 `type` 值域**：条目层 `type` MUST ∈ 条目层 `type` 值域 ∪ 缺省（六值：`object` / `string` / `integer` / `number` / `boolean` / `array`）。拒 `null`、拒数组形态（nullable 只属值位：`nullable_breakdown` 只吃值位）。`type: "array"` 的 `items` 必填、`items` / `additionalProperties` 的值须是 JSON 对象等适用性判据归「具名容器类型…」条，仍落 ⑨ 内。本判据是**值域谓词**，MUST NOT 被实现成第二套形状判定——`shape_of` / `def_shape` 的判序与「形态判定只做一次」的纪律逐字不变。
- **G2 · 值位键集**：同一个谓词递归应用到**值位**。射程取中档 = 条目层 + 值位，MUST NOT 扩到全文档任意对象（`properties.<k>` 已由形态白名单封、`x-function` 内层按既有纪律是自由形状）。值位键 MUST ⊆ 值位允许集，值位 `type` MUST ∈ 值位 `type` 值域 ∪ 缺省；值位 `enum` **数组** MUST 被拒（条目层已退役、值位此前漏了）并给出路「写 `oneOf` + `const` 分支」；构图族与约束族沿用 G1 的族别文案。值位 `type` 的**数组形态**按非 `null` 项判结构键适用性（既有 18 处可空数组 `["array","null"]` 不误伤）。
- **值位根 SHALL 枚举式给出，MUST NOT 纯递归**（`x-function` 内层自由形状：纯递归会把 `params[]` 元素的 `name` / `async` 当未知键拒掉；`extends` 到「碰到对象就判」的形态一律不接受）：

```text
R1 模块 op        properties.<k>.x-function.params[].schema / .returns / .throw
R2 条目成员       $defs.<T>.properties.<f>   ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns / .throw 是根；
                                              否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema（无 throw——禁项归构造器条）
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns / .throw
R5 union 分支     条目层 oneOf / anyOf 的每个分支（同是值位：分支走同一 value_type 渲染）
R6 数组元素位     $defs.<T>.items（对象形态）→ 值位 schema（本变更新增）
R7 字典值位       $defs.<T>.additionalProperties（对象形态）→ 值位 schema（本变更新增）

visit_value 的递归下行口（四个，不是三个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

- **`throw` 与 `returns` 同根同判**：`x-function.throw` 的值是值位 schema（R1 / R2 / R4），与 `returns` 走同一个 `visit_value`；`throw` 自身不是值位允许集里的键（值位对象里写 `throw` 即表外键 `ApiError`）；R3 构造器无 `throw`（禁项归「类型的构造入口与静态方法」）。
- **G3 · `$ref` 条目的谓词单点化 + 本地 alias 判死**：`$defs` 带 `$ref` 的条目即**透传条目**，兄弟键 MUST ⊆ 注记集（`{ "$ref": …, "description": "…" }` 合法），任何结构关键字并存即 `ApiError`（文案并列注记集）；`$defs` 条目的 `$ref` MUST 指向**外部契约文件**，指向本文件 `#/$defs/<名>` 即 `ApiError`（同文件复用直接写 `$ref`，别名无落点——两渲染器对本地 alias 零字节）。同一条兄弟键纪律也覆盖**值位**：值位带 `$ref` 时其余键 MUST ⊆ 注记集（`{"$ref": …, "type": "null"}` 一类即拒——渲染器只读 `$ref`，其余键会被静默丢）。真值只有一个谓词（含 `$ref` ∧ 其余键 ⊆ 注记集），六处消费点（`Contract::from_schema` 的 `types` / `reexports` 二分、`declared_types`、`local_defs`、`reexport_defs`、`def_shape`、`dto` 的 `assets.interface` 二分）MUST 共用；渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。
- **G4 · `oneOf` 与 `anyOf` MUST NOT 并存**：两层同判。今天两层各有一套静默优先级（条目层 `oneOf.or_else(anyOf)`、值位 `anyOf.or_else(oneOf)`）——同一份 schema 在两处含义不同，且落后的那一支整段丢。并存即 `ApiError`，出路「只留一个」。
- **判序（落点固定，MUST NOT 调换）**：G3 是**既有 ②（`$ref` 形态与兄弟键）的改写**，落点不变（嵌套 `$defs` 之后、`x-class` 分支之前）；G1 / E / G2 / G4 四条新判据排在**既有五条 `$defs` 规则、`x-class` 骨架分支与封闭词表三判之后**、`verify_class_key_positions` 与降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。同一层内先判 `type` 值域（E）再判键集（G1）——`type` 一旦被判死，容器键的适用性文案就不是首要问题；G4 在两层各判一次（随所在层的键集判据同趟）；**结构键适用性**（`items` / `additionalProperties` / `properties` / `required` 与 `type` 的匹配、条目层 `properties` ∧ `additionalProperties` 互斥、`oneOf` / `anyOf` 独占形状位）紧随 G4、G2 值位键集与新增两值位根（R6 / R7）最后。**闸数仍九道**：新规则落 ⑨，MUST NOT 新增第十道闸。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中**骨架分支**（文案讲「与类语义互斥」）；非 `x-class` 的**对象型** `additionalProperties` 在本变更后合法（具名 map 条目），**布尔** `false` 由适用性表拒（文案「值须是 JSON 对象」）。两族文案 MUST NOT 合并成一句。
- **已知静默清单（债表：本变更只关其中一部分）**——四子闸落地后仍**允许但不产产物**或**结构上碰不到**的形态 SHALL 在此登记；新增静默 MUST 先登记再放行：

| 层 | 形态 | 今天 | 本变更后 | 归属 |
|---|---|---|---|---|
| L1 | 值位内联 object（匿名 struct） | `serde_json::Value` / `Record<string, unknown>` | **不变**（写闸放行） | 协议内合法，渲染补齐属后续变更 |
| L1 | 值位 `oneOf` / `anyOf` 无可空分支（多类型联合） | Rust `serde_json::Value`；TS `unknown` | TS **已补**（`value_type` 经 `union_choices` 展开 union）；Rust 仍兜底 | 载荷联合的线形态未定义（Rust 侧留白） |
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

- **WHEN** 分别把 `allOf` 写进 `properties.<k>.x-function.params[].schema`、`.returns`、`.throw`、`$defs.T.properties.<f>`（数据字段）、`$defs.T.properties.<f>.x-function.returns`、`$defs.T.properties.<f>.x-function.throw`（函数指针字段）、`$defs.T.x-constructor.x-function.params[].schema`、`$defs.T.x-static.<名>.x-function.returns`、`$defs.T.x-static.<名>.x-function.throw`、`$defs.T.oneOf[0]`（载荷分支）、`$defs.T.items`（数组元素位）、`$defs.T.additionalProperties`（字典值位），以及三层嵌套字段（`properties.a.properties.b.allOf`）
- **THEN** 逐处均 `ApiError` 且 pointer 逐处点名；同一份 schema 里 `x-function` 内层的 `params[].name` / `async` / `owner` **不被**判为未知键（值位根是枚举而非纯递归）

#### Scenario: 值位合法形态放行

- **WHEN** 写值位 `{"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}`（内联 object）、`{"type": "array", "items": {"type": "string"}}`、`{"type": "object", "additionalProperties": {"type": "string"}}`、`{"$ref": "#/$defs/T", "description": "注记"}`、`{"type": "string", "minimum": 0}`、`{"type": "null"}`、`{"type": ["string", "null"]}`、`{"x-common": {"note": "错误面"}}`（仅注记条目）
- **THEN** 八者全过写闸；内联 object 的产物仍是兜底（`serde_json::Value` / `Record<string, unknown>`）——「允许但无产物」由 L1 登记，MUST NOT 被读成渲染已支持；`outcome` 已随规则表置空成为表外键（写 `{"x-common": {"note": "错误面"}, "outcome": {"type": "string"}}` 即 `ApiError`，`{"result": …}` 同拒）；`throw` 不是值位允许集里的键（值位对象里写 `throw` 即表外键）

#### Scenario: `$ref` 条目与本地别名

- **WHEN** 分别写 `{"$ref": "<相对前缀>Child.schema.json#/$defs/Y", "description": "别名注记"}`（注记 + 透传）、同一 `$ref` 再加 `"type": "object"`、`{"$ref": "#/$defs/A"}`（本地别名）
- **THEN** 第一条通过且被判为**透传条目**（`types` 面零、`reexports` 面有它、生成物零本地定义）；第二条 `ApiError` 且文案并列注记集；第三条 `ApiError` 并给出路「同文件复用直接写 `$ref`，别名无落点」

#### Scenario: `oneOf` 与 `anyOf` 并存两层同拒

- **WHEN** 分别写条目层同带 `oneOf` 与 `anyOf`，以及值位 `{"oneOf": [...], "anyOf": [...]}`
- **THEN** 两次均 `ApiError`，文案点名并存的两键与「只留一个」的出路；只剩一个时两侧照旧渲染（条目层封闭枚举 / 值位可空联合）

#### Scenario: 判序不遮蔽既有规则

- **WHEN** 分别构造「嵌套 `$defs` + `allOf`」「`x-class` 缺 `type` + `allOf`」「条目顶层 `enum` + `allOf`」「`x-class` + `additionalProperties`」
- **THEN** 四次分别先报嵌套 `$defs` / `x-class` 缺 `type` / `enum` 退役 / 「与类语义互斥」，新子闸零遮蔽；各自单独去掉既有违例后，才落到 G1 / E 的文案

#### Scenario: 存量零回归（含红期口径）

- **WHEN** 对 `archi/tests/corpus/**` 的 schema 逐份跑 `validate_schema`，并对模型目录在盘的 `<叶段>.schema.json` 逐份跑同一函数
- **THEN** 语料全 `Ok`；模型目录中含 `outcome` 的 8 份 schema 在数据迁移完成前逐份 `ApiError`（`outcome` 为表外键——规则批改先行、数据迁移归发布门槛后的独立批，红期已接受）；其余 schema 全 `Ok`（条目层键集、值位键集逐项 ⊆ 允许集）；语料金样随 `common.json` 摘要重录后零差异

## ADDED Requirements

### Requirement: Rust 取数面的类型别名抽取（`pub type`）

`api/extract/rust.rs` 的 `walk_items` SHALL 增 `syn::Item::Type` 臂，把 `pub type X = …;` 抽为 `ApiSymbolKind::Type`、`SymbolFace::Type` 的符号；`extract_file` 与 `extract_crate` 共用 `walk_items`，一处分支两头生效。`kind` 是声明形态、`face` 是导出类型轴（两者正交），故 `push_type` SHALL 增第 4 形参 `face: SymbolFace`，四个调用点各传（Struct → `Both`、Trait → `Type`、Enum → `Both`、Type → `Type`），函数体内的 `match kind` face 映射删除——`ApiSymbolKind::Type` 这一格同时装 struct（`Both`）与 alias（`Type`），kind → face 不再是单射。

- **符号装配必须复用 `push_type`**：新臂 SHALL 以 `push_type(&item_type.vis, &item_type.ident, item_type.span(), ApiSymbolKind::Type, SymbolFace::Type, reachable, in_test, file, &mut collected.symbols)` 产出符号，并在 `Some(index)` 时 MUST 调 `mark_declared_pub(collected, index, module, &item_type.vis, in_test)`（漏调 ⇒ 经 glob 边才出线的模块里 `pub type` 停在 `CrateOnly`）。MUST NOT 新开第三份 `ApiSymbol` 字面量装配（`file: file.to_owned(),` 字面量恰 2 处、`fn walk_items(` / `fn function_symbol(` 各恰 1 处、`walk_items` / `push_type` / `function_symbol` / `walk_modules` 的 `pub fn` 升格零命中——源码自证钉点）；新臂内 MUST NOT 写 `Visibility::` 字面量（`Visibility::*` 合计恰 23）；注释 MUST NOT 引入已退役名（`upgrade_reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` / `reexported` 零命中，含注释）；MUST NOT 新增解析点（`syn::parse_file` 恰 4 处、零 `regex` / `Regex`）。
- **alias RHS 复用 `returns`**：新臂 SHALL 写 `returns = convert_type(&item_type.ty)`（复用 `returns` 存别名 RHS，不新增 `ApiSymbol` 字段）。
- **`quote_like` 补 `Type::BareFn`**：`quote_like` SHALL 为 `syn::Type::BareFn` 出 `fn(<inputs>)[ -> <output>]` 原文（`&str` 经既有 Reference 臂）；`convert_type` 不变——`Type::BareFn` 仍落 `ApiType::Unknown(quote_like(ty))`，只是原文从 `?` 变真签名（嵌套深一层实参如 `Option<u8>` 的实参不求值 ⇒ 近似留痕，如实断言）。
- **自动联动零改动**：`visibility_of`（四值）、`resolve_aliases`（Name 叶原地升级 / Rename 叶克隆，不区分 kind）、glob 可达闭包 + `declared_pub` 后提升、`check.rs` 的 `is_type_symbol`（`Type | Trait | Enum`）与 `apiUndeclared` 的 `<F>` 豁免逐字沿用——本变更 MUST NOT 为 `pub type` 新增第二条可见性 / 重导出通道，MUST NOT 动 `check.rs`。

#### Scenario: 顶层 pub type 落进导出集

- **WHEN** 写 `pub type Count = u32;`（顶层）跑 `extract_file`
- **THEN** 恰 1 条符号：`kind = ApiSymbolKind::Type`、`face = SymbolFace::Type`、`visibility = External`、`returns = ApiType::Int`、`line` 指向声明行

#### Scenario: 可见性四值

- **WHEN** 分别写 `pub(crate) type T = u8;`、私有 `type P = u8;`、`#[cfg(test)] mod tests { pub type T = u8; }`
- **THEN** 依次为 `CrateOnly` / 不入符号集 / `TestOnly`；三者均不改既有 `Visibility::*` 字面量计数

#### Scenario: 子模块与重导出路径

- **WHEN** 夹具 A 写 `mod inner;`（`inner.rs` 含 `pub type Alias = u8;`，对照 `mod hidden { pub type H = u8; }`）；夹具 B 写 `pub mod inner;` 且根 `pub use inner::Alias;`（Name 叶）；夹具 C 写 `pub use inner::Alias as B;`（Rename 叶）
- **THEN** A：`Alias` 为 `External`、`H` 为 `CrateOnly`；B：`Alias` 恰 1 条且原地升 `External`（不克隆）；C：`Alias` 与 `B` 两条在案（Rename 克隆）

#### Scenario: glob 出线后提升（mark_declared_pub 生效）

- **WHEN** 仿既有夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub type IsIdentifier = fn(&str) -> bool;`）+ 根 `pub use api_gen::*;`
- **THEN** `IsIdentifier` 经 `declared_pub` 后提升为 `External`（`mark_declared_pub` 必调）；漏调的对照实现停在 `CrateOnly`

#### Scenario: BareFn 原文可见

- **WHEN** 以 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option<u8>` 为别名 RHS 抽取
- **THEN** 三者的 `Unknown` 原文依次为 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option`（`quote_like` 只认 Path / Reference / Tuple / Slice / BareFn，深一层实参不求值）

### Requirement: 错误通道 `throw`（函数级键）与 `outcome` 信封退役

`x-function` 内层 SHALL 新增函数级错误通道键 `throw`（值是**值位 schema**，与 `params` / `returns` / `async` 同级）：`{"x-function": {"params": […], "returns": {…}, "throw": {"type": "string"}}}`。错误面从此不进 `returns` 值位——`returns` 只答正常返回，`throw` 只答失败面。

- **`throw` 是值位根**：`visit_function_value_roots` SHALL 增第三根 `throw`（与 `params[].schema` / `returns` 同根进入 `visit_value` 校验；R1 模块 op / R2 `$defs` 成员 / R4 静态方法共用同一入口，改一处全覆盖）；`x-constructor` MUST NOT 带 `throw`（禁项归「类型的构造入口与静态方法」）；`throw` 是 `x-function` 内层键，MUST NOT 进值位允许集（不是协议键）。
- **`outcome` 协议键与 `ApiType::Outcome` 变体同批退役**：`api/common.json` 内容 SHALL 置 `{}`（文件、`parse_common` 与 `meta.common` 机制保留；`common_type` 保留，空表恒 `None`）；`protocol_value_keys()` 由规则表派生 ⇒ 归零（`outcome` 从此是值位表外键）。`ApiType` SHALL 删 `Outcome` 变体（11 → 10）；`schema_type` 删 `outcome` 分支；`rust.rs convert_type` 删 `"Result"` 分支（非返回位 `Result<…>` 落 `Named("Result")`）；`function_symbol_with` 的返回位 SHALL 拆分外层 `Result<A, B>` → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；`ts.rs convert_type` 的 `"Promise"` 分支改为直取 `generic_argument(reference, 0)`（`Promise<T>` → 内层 `T`；异步另由 `is_async` 记）。
- **取数器模型**：`ApiSymbol` SHALL 增 `throw: Option<ApiType>`（契约 `$defs.ApiSymbol` 同批加 `throw` 并进 `required`，写法 `{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}`）；`draft_function` 见 `symbol.throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂。
- **渲染**：两槽模板 SHALL 由渲染器**原生硬编码**（不经 `common.json`）——Rust `Result<T, E>`（E 由 `throw` 经 `value_type`），TS `{ ok: T } | { err: E }`；`T` 缺省 ⇒ Rust `Result<(), E>` / TS `{ ok: void } | { err: E }`。Rust 三处（`op_function_type` / `method_signature` / `function_pointer`）、TS 两处（`return_text` / `function_type` 改读 `throw`）共用同一读法；`throw` 不是 Rust 关键字（`paths.rs` 关键字表不含）。
- **归一签名**：`normalize_signature` / `signature_of` SHALL 读 `throw`，短形 `result<T, E>`（有 `throw` ⇒ `fn(params) -> result<T, E>`；无则原形）。
- **规则批改先行**：`outcome` 键退役的规则批改与存量契约数据的迁移分批（发布门槛——数据迁移由后续批执行）；规则生效后存量 8 份含 `outcome` 的 schema 过不了写闸（`ApiError`），`load_contracts` 停摆、门禁 error，直到迁完——**红期已接受**，本批 MUST NOT 迁数据、MUST NOT 加 `ignore`。

#### Scenario: throw 形状与两种语言产物

- **WHEN** 模块 op 写 `{"params": [{"name": "path", "schema": {"type": "string"}}], "returns": {"type": "integer"}, "throw": {"type": "string"}}` 并重生成
- **THEN** 写闸通过；`.i.rs` 该 op 的签名（含 `<F>` 别名与见证）出 `-> Result<i64, String>`；`.i.ts` 出 `{ ok: number } | { err: string }`；`throw` 值位内写 `allOf` 等非法形态即 `ApiError` 且 pointer 点名 `…x-function.throw`

#### Scenario: 空返回 + throw 两语言兜底

- **WHEN** 某 op 的 `x-function` 只有 `throw`（`returns` 缺省）
- **THEN** `.i.rs` 出 `Result<(), E>`；`.i.ts` 出 `{ ok: void } | { err: E }`

#### Scenario: outcome 退役与 common.json 置空

- **WHEN** `common.json` 置 `{}` 后，分别写值位 `{"x-common": {"note": "错误面"}, "outcome": {"type": "string"}}` 与 `{"x-common": {"note": "仅注记"}}`
- **THEN** 前者 `ApiError`（`outcome` 为表外键，文案点名 pointer 与出路）；后者通过；`protocol_value_keys()` 为零键；`meta.common` 为空表、`parse_common` 仍在

#### Scenario: 返回位拆分与 Promise 内层

- **WHEN** Rust 写 `pub fn run() -> Result<u32, String>` 与 `pub fn take(v: Result<u32, String>)`（非返回位）；TS 写 `async function load(): Promise<string>`
- **THEN** Rust `run`：`returns = Int`、`throw = Some(Str)`；`take` 的参数类型为 `Named("Result")`（不再产 Outcome）；TS `load`：`returns = Str`（`Promise<T>` → 内层 T）、`is_async = true`

#### Scenario: 构造器禁 throw

- **WHEN** 写 `x-constructor` 的 `x-function` 带 `"throw": {"type": "string"}`
- **THEN** `ApiError` 且文案点名 `throw` 与「构造没有错误通道」的出路

#### Scenario: 归一短形 result<T, E>

- **WHEN** 对带 `throw` 与不带 `throw` 的符号各取 `normalize_signature`（以及契约侧 `signature_of`）
- **THEN** 带 `throw` 出 `fn(params) -> result<T, E>`、不带 `throw` 出 `fn(params) -> T`；`render` 的 `Outcome` 臂零残留

## Module Contract

### 模块增量：Rust 类型别名抽取、草稿形状与 throw 错误通道（archi-rust-type-alias-extraction）

涉及模块：`Backend.Core.Archi`（实现 + 自有契约资产 + 生成物）、`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch`（契约数据含 `outcome`，规则批改后红期待迁——本批不改数据）、`Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State`（判据读数新增 `apiUndeclared` warn）；其余模块零代码改动。`Backend.Core.Archi` 模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`；其余模块 path 取模型声明值（见 proposal 涉及模块表）。

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/extract/rust.rs` | Rust 声明抽取（本变更：`pub type` 臂 + face 形参 + 返回位拆分 + BareFn 引号） | `walk_items` 增 `syn::Item::Type` 臂 → `push_type(…, ApiSymbolKind::Type, SymbolFace::Type, …)` + `mark_declared_pub`（必调）；`push_type` 增第 4 形参 `face: SymbolFace`（四调用点：Struct→`Both` / Trait→`Type` / Enum→`Both` / Type→`Type`），体内 kind→face 映射删除；新臂 `returns = convert_type(&item_type.ty)`；`quote_like` 增 `Type::BareFn` 臂（`fn(<inputs>)[ -> <output>]`，其余臂不变），`convert_type` 的 BareFn 仍落 `Unknown(quote_like(ty))`；`convert_type` 删 `"Result"` 分支（非返回位 → `Named("Result")`）；`function_symbol_with` 返回位拆 `Result<A, B>` → `returns = convert_type(A)` / `throw = Some(convert_type(B))`；源码自证钉点（`file: file.to_owned(),` 恰 2 处、`Visibility::*` 恰 23、退役 6 词零命中、`syn::parse_file` 恰 4、零 regex） |
| `crates/core/archi/src/api/extract/mod.rs` | 取数器模型（本变更：`ApiType` 删 `Outcome`、`ApiSymbol` 加 `throw`） | `ApiType` 删 `Outcome` 变体（11 → 10）、`render` 删 `result<…>` 臂；`schema_type` 删 `outcome` 分支；`ApiSymbol` 加 `throw: Option<ApiType>`（不进 `dto` / 不进 specta）；`normalize_signature` / `signature_of` 读 `throw`（有 → `fn(params) -> result<T, E>`）；`SymbolFace` / `ApiSymbolKind::Type` doc 增补（Type 补 type alias、face 判定句补「type 别名 `Type`」）；`nullable_breakdown` / `Position` / 短形 `render` 的其余臂零改动 |
| `crates/core/archi/src/api/extract/ts.rs` | TS 声明抽取（本变更：Promise 内层） | `convert_type` 的 `"Promise"` 分支改 `ApiType::from(generic_argument(reference, 0))`（`Promise<T>` → 内层 T；`is_async` 另记）；声明面其余零改动 |
| `crates/core/archi/src/api/mod.rs` | 草稿装配（本变更：伴生名过滤 + 条目层投影 + throw 草稿） | `schema_draft(fqn, symbols)` 签名逐字不变（字面恰 1 处）：函数体内现算 `companions`（owner 空 ∧ Function ∧ `!is_constructor` → `naming::function_alias`），非 Function 循环过滤 `companions.contains`（丢类型保 op）；新增私有 `entry_type(&ApiType) -> String` 条目层投影（别名识别 `kind == Type ∧ face == Type ∧ returns 非缺省`）；`draft_function` 见 `throw` 写 `"throw": <json_type>`；`json_type` 删 `Outcome` 臂；`extract::extract_element(` 恰 2 处不动 |
| `crates/core/archi/src/api/schema.rs` | 写闸（本变更：throw 值位根 + 构造器禁项） | `visit_function_value_roots` 加第三根 `throw`（R1 / R2 / R4 共用入口）；`verify_class_members` 的 `x-constructor` 加 `throw` 禁项（与 `returns` / `async: true` 同款）；`protocol_value_keys()` 经空表派生归零（`outcome` 从此表外键）；注释 / 措辞「只有 params[].schema 与 returns 是值位根」随动；闸数仍九道、其余判据与判序零改动 |
| `crates/core/archi/src/api/common.json` | 映射规则表 | 内容置 `{}`（文件、`parse_common`、`meta.common` 机制保留）；`common_type`（rust / ts 两侧）保留空转（空表恒 `None`）；common 摘要变 ⇒ 生成物头注释与语料金样随动（重刷时点见 proposal 风险 1） |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染（本变更：throw 两槽） | `op_function_type` / `method_signature` / `function_pointer` 读 `throw`：有 → `Result<T, E>`（E 经 `value_type`），无 → 原形；`T` 缺省 → `Result<(), E>`；两槽模板原生硬编码（不经 common.json）；`value_type` / `common_type` 零改动 |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染（本变更：throw 两槽） | `return_text` / `function_type` 读 `throw`：有 → `{ ok: T } \| { err: E }`；`T` 缺省 → `{ ok: void } \| { err: E }`；`function_type` 由读 `outcome` 改读 `throw`；其余零改动 |
| `crates/core/archi/src/api/naming.rs` | 伴生名（复用单点，零改动） | `function_alias` 逐字不变——`schema_draft` 的伴生名名单与 `verify_companions` / `companion_map` 同源（MUST NOT 手写 pascal） |
| `crates/core/archi/src/api/contract.rs` | 装载投影（零改动） | `from_schema` 的 `x-function` 解包是「整对象克隆减 `description`」——`throw` 自动随 `ContractOp.signature` 进 emit；零改动 |
| `crates/core/archi/src/api/check.rs` | 判据面（零改动） | 判据求值 / 档位 / 词汇逐字不变；`apiUndeclared` 的 `<F>` 豁免自本批起真正生效（读数变化见 `desktop-archi-api-check`） |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`Backend.Core.Archi` 自有契约资产） | 接口定义 | `$defs.ApiType.oneOf` 删 `Outcome` 分支；`$defs.ApiSymbol` 加 `throw`（`{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}` 形态）并进 `required`；`$defs.ApiSymbolKind` / `$defs.SymbolFace` / `$defs.CommonRule` 描述随源码 doc；公共 ops 集合不变；其余 7 处 `outcome` 数据留待迁移批 |
| 契约数据待迁面（`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch` 与 `Backend.Core.Archi` 自身） | 零改动（红期） | 8 份 schema 的 90 处 `outcome` 在规则批改后写闸红；数据迁移（`returns: {"outcome": X}` → `returns: X, "throw": <E schema>`；74 处 `x-common`「错误面」注记挪位 / 去留）归发布门槛后的独立批；本批 MUST NOT 改数据、MUST NOT 加 `ignore` |
| `packages/desktop/package.json` | 版本纪律 | `version` 相对落地时 `HEAD` 现值 +1 patch（`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）；命令串零改动 |

### Function: `crates/core/archi/src/api/extract/rust.rs`

| 函数 | 变化 | 语义 |
|---|---|---|
| `walk_items` | 改 | 增 `syn::Item::Type` 臂（`push_type(…, SymbolFace::Type, …)` + `mark_declared_pub`）；其余臂零改动；保持私有 |
| `push_type` | 改（签名 +1 形参） | 第 4 形参 `face: SymbolFace`；体内 kind→face 映射删除；四调用点各传 |
| `function_symbol_with` | 改 | 返回位外层 `Result<A, B>` → `returns` / `throw` 拆分 |
| `convert_type` | 改 | 删 `"Result"` 分支（落 `_ => Named`）；`Type::BareFn` 仍 `Unknown(quote_like(ty))` |
| `quote_like` | 改 | 增 `Type::BareFn` 臂（`fn(<inputs>)[ -> <output>]`） |

### API: 契约词汇与生成物

| 项 | 变化 | 描述 |
|---|---|---|
| `x-function.throw` | 新增 | 值位 schema，与 `returns` 同级；`visit_function_value_roots` 第三根（R1 / R2 / R4）；`x-constructor` 禁 |
| `common.json` | 内容置 `{}` | 机制保留（`parse_common` / `meta.common` / `protocol_value_keys` 派生）；动态协议键归零、`outcome` 退役 |
| `ApiType` / `ApiSymbol` | 改 | 删 `Outcome` 变体（11 → 10）；`ApiSymbol.throw: Option<ApiType>`（契约 `required`） |
| `ApiSymbolKind` / `SymbolFace` / `CommonRule` | 描述随动 | 描述文字与源码 doc 同文 |
| 渲染面 | 改 | `throw` → Rust `Result<T, E>` / TS `{ ok: T } \| { err: E }`（原生硬编码）；`T` 缺省兜底 |
| 草稿面 | 改 | 类型别名条目按 RHS 投影；伴生名过滤（丢类型保 op）；`throw` 写出 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| IPC 命令面 / DTO / `bindings.ts` | 零改动 | `ApiType` / `ApiSymbol` 是进程内类型不进 DTO；DTO 零字段新增；`bindings:export` 零 diff |
| `crates/tools/archi-api-gen` / `packages/desktop/package.json` 命令串 | 零改动 | `generate` / `--check` / `bootstrap` 与 `api:export` / `api:check` / `check` 逐字不变 |
| `api/check.rs` / `drift/**` | 零改动 | 判据词汇 / 档位 / 求值序与报告形状零改动（读数变化归 `desktop-archi-api-check`） |
| 模型声明文件 / 拓扑 | 零改动 | 零元素 / 零边新增（本相位拓扑定稿面 = 现状） |
| `views/architecture/**` | 零改动 | 无 DTO 形状变化、无新判据值、无新 `categories` 键 |
