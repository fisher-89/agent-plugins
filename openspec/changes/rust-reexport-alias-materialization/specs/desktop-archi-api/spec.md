## MODIFIED Requirements

### Requirement: 引用与命名规则

接口定义内的类型身份与引用关系 SHALL 遵循五条硬规则（来源面由 md fence 换为 schema 本体，规则内容不变）：

| # | 规则 | 违反后果 |
|---|---|---|
| 1 | 身份 SHALL 为 `$defs` **键名**，MUST NOT 为 pointer 路径 | 同名两处定义 → `ApiError` |
| 2 | 每个具名类型 SHALL 在顶层 `$defs` 定义恰一次；嵌套 `$defs` 一律提升且**原名保留** | 提升名碰撞 → `ApiError`，禁静默改名 |
| 3 | 本地 `$ref` 的 target SHALL 为 `$defs` 顶层条目；`properties.<k>` 的**外部 op 指针**是唯一例外（fragment 固定 `#/properties/<op>`，见「op reexport 契约词汇与生成物投影」） | 本地 `$ref` 指向 `properties` / `items` / `allOf/0` → `ApiError` |
| 4 | 多个 `$ref` 指向同一类型时 SHALL 只生成一个定义 | 重复定义 → `ApiError` |
| 5 | MUST NOT 按结构去重（字段类型序列相同不等于同一类型） | 合并即语义错 |

- **唯一导出面**：第一层 `properties` 的键 SHALL 是模块的公共导出，每键为四种落点之一——class（内联 `x-class`，或 `$ref` 指向 `$defs` 里的 `x-class` 条目）/ function（`x-function`）/ pure type（`$ref` 指向非 `x-class` 的 `$defs` 条目）/ **op reexport**（`$ref` 指向同 crate 子元素 schema 的 `#/properties/<op>`，导出类别恒为 Function）。`$defs` 是可选的形状库，**不必每键都导出**：未在 `properties` 出现的 `$defs` 条目是**内部定义**（内部 class / 内部 pure type）——生成器照常产出、元素内代码公开，但不进关系面、不可作关系名、不跑公共实现检查。**「内部」只约束关系面，不是语言可见性**：元素内部一律代码公开（生成物类型恒 `pub`，入口按元素 kind `pub use` / `pub(crate) use`），判据面 MUST NOT 为此新增元素内封装。
- **键空间互斥**：`properties` 的 function 键 MUST NOT 与 `$defs` 键重名；顶层内联 class 的同名 `$defs` 条目亦 MUST NOT 存在（同名不成两用）。导出的 pure type / `$defs` x-class 在 `properties` 有**同名** `$ref`（导出名 = 定义名；本地类型别名导出不在词汇内，op reexport 的别名键另属第四落点）。任一冲突即 `ApiError`，文案点名该名与冲突的键空间，MUST NOT 由后写者静默覆盖（JSON 对象会折叠成「后者胜」，丢一个导出而无任何报警）。op reexport 键只占 `properties` 一侧，MUST NOT 进 `$defs` 键集、MUST NOT 参与 `$defs` 伴生名冲突收集（见「op reexport 契约词汇与生成物投影」）。
- **跨元素 `$ref` SHALL 用相对文件路径**：同目录 `./<叶段>.schema.json#/$defs/<name>`；跨目录的前缀由两侧分层目录逐段求出（先上溯到公共祖先、再逐段下行），由**单点函数 `paths::ref_relative(from_fqn, to_fqn)`** 产出，MUST NOT 手算、MUST NOT 用自定义 URI scheme（实测 ajv 对 `module://X#/$defs/Y` 报 `can't resolve reference`，只认标准 URI）。op 指针同用这一函数（文件部分 + `#/properties/<op>`）。
- **跨元素 `$ref` 的前缀 SHALL 被逐字校验**：文件部分的 FQN 由**本元素分层目录 + 相对前缀**解出（文件名只剩叶段，单看串已不知道祖先链），再逐字比对规范形 `ref_relative(本FQN, 目标FQN) + <目标叶段>`；解不出（越界 / 带点的段）与不逐字相等都判 `ApiError`。少一个 `../` 会绕过 `apiRefMissing` 并在 `.i.ts` 里 import 一个不存在的路径、到编译期才炸。校验点 SHALL 是写闸与装载校验的**同一个** `validate_schema`（见「接口定义文件的装载校验与写闸」），文案 SHALL 给出期望串。`verify_ref_prefix` 遍历全部 `$ref` ⇒ op 指针的文件部分自动覆盖。
- **跨元素 `$ref` 只许指向公共导出**：`$ref` 的 `$defs` 名字必须在目标元素的 `properties` 导出（同名 `$ref`）；指向目标未导出的内部定义是 `apiRefMissing`（文案点名「未导出 / 内部」）。跨元素使用 MUST 先导出。op 指针的 fragment 键（`<op>`）同样必须在目标元素 `public_surface` 导出且**类别为 Function**——缺失 / 内部 / 类别非 Function（类型或 class）同判 `apiRefMissing`。
- **透传条目形态**：`$defs` 的透传条目 SHALL 带 `$ref`（值指向**同 crate、非引用方祖先**元素的 schema 文件 + `#/$defs/<name>`），兄弟键 SHALL ⊆ **注记集**（`description` / `$comment` / `title` / `examples` / `x-common`）——注记不携带断言，故与透传并存合法；任何结构关键字（`type` / `properties` / `enum` / `const` / `items` / `oneOf` / `default` / 数值界 / `x-class` / `x-constructor` / `x-static` …）与 `$ref` 并存即 `ApiError`（携带即沦为重复定义，文案并列注记集与出路）。透传目标 FQN 由本元素分层目录 + 相对前缀反查（落点即身份）。`$defs` 透传条目仍**只认** `#/$defs/<name>`——op 指针只在 `properties` 导出位接受。
- **本地 `$ref` 别名判死**：`$defs` 条目的 `$ref` MUST 指向**外部契约文件**；指向本文件 `#/$defs/<名>` 即 `ApiError`，出路「同文件复用直接写 `$ref`，别名无落点」。今天这种条目既不被代码要求、也不产任何文本（两渲染器对含 `$ref` 的条目早返回，透传段又解不出目标）——纯幽灵，判死而不是给它补渲染。`properties` 位指向本文件 `#/properties/<op>` 同判死（本地别名不是 op reexport：op 指针的 `$ref` MUST 指向外部子元素 schema 文件）。
- **透传判据单点**：「含 `$ref` ∧ 其余键 ⊆ 注记集」SHALL 只有一处实现，`Contract::from_schema`（`types` / `reexports` 二分）、`declared_types`（接口判据的类型面排除）、`local_defs`、`reexport_defs`、`def_shape`（`categories` 的 `reexport` 类目）与 `dto` 的 `assets.interface` 二分 MUST 共用，MUST NOT 各写一份；注记集 MUST 与条目层 / 值位允许集的注记子集是**同一个常量切片**（只定义一处，MUST NOT 两处各抄一份字面量）。渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。op reexport 的判定是**另一个** predicate（`is_op_reexport`，见「op reexport 契约词汇与生成物投影」），同属单点、MUST 共用。
- **`$id` / `title` / 落点三者一致**：`$id` MUST 等于 `<FQN>.schema.json`、`title` MUST 等于 FQN、落点（分层目录段 + 叶段主干）反查 MUST 等于 FQN；任一漂移即 `ApiError`（三处持有同一元素身份，漂移会让反查与报告文案指向不同元素）。

#### Scenario: 键空间撞名即报错（不静默覆盖）

- **WHEN** 某 schema 同时把 `T` 用作 `properties.T` 的 op 键与 `$defs.T` 的类型键
- **THEN** 写闸（`write` / `edit` 落盘前）与装载校验各报 `ApiError` 并点名 `T` 与两个键空间；盘上字节零变化（写闸分支）

#### Scenario: 本地 `$ref` 非顶层被拒而外部 op 指针放行

- **WHEN** 分别在 `$defs` 条目或值位写 `$ref: "#/properties/attr"` 或 `#/properties/x/items`（本地 `$ref`），并另在 `properties.<k>` 写外部 op 指针 `<相对前缀><叶段>.schema.json#/properties/<op>`
- **THEN** 前者报错（文案指明本地 `$ref` 的 target 不是 `$defs` 顶层条目）；后者通过形态白名单（文件部分逐字等于 `ref_relative`、`<op>` 过 `is_identifier`）；把同一外部 op 指针串写进 `$defs` 条目或值位即 `ApiError`（op 指针只在 `properties` 导出位接受）

#### Scenario: 跨元素 `$ref` 前缀逐字校验

- **WHEN** 某元素对子元素的透传写成 `"../Agent/Child.schema.json#/$defs/Y"`，而正确串是 `"../../Desktop/Agent/Child.schema.json#/$defs/Y"`
- **THEN** 写闸 `Err` 零落盘，文案并列「当前串」与「期望串」；改成正确串后落盘成功；op 指针文件部分写错前缀同样 `Err`（逐字同一判定）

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
- 映射表（`object` → `struct` / `interface`；`oneOf` / `anyOf` 的**全 `const` 分支** → Rust `enum`（unit variant + 逐变体 `///`）/ TS 字面量联合、**带负载分支** → 带负载 `enum` / union；`x-class` → `pub struct`（`pub(crate)` 字段，零 inherent 访问器）+ `pub trait <C>Protocol`（实例方法 `mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`）/ `export interface <C>` + `<C>Constructor`（仅当有构造 / 静态时；数据字段为**可变**属性，零 `readonly`）；`x-constructor` / `x-static` → trait body 的 `fn new(…) -> <C>` / `fn <名>(…) -> R` 与 `<C>Constructor` 的同名成员（无值声明；语义定义归「类型的构造入口与静态方法」，写法属生成器决策）；标量 → newtype / 别名；非 `required` 字段 → `Option<T>` / `{field}?: T`；显式 null 三分支 → `Option<T>` / `T | null`；`x-function` → `pub type <F>` + 见证 + `pub fn` / `export type <F>` + `(…) => R`；错误面 `Outcome` 信封 → `Result<T, String>` / union 或 `Promise` reject）与两条位置分派纪律 SHALL 逐条不变（`enum` 行的退役见上一条）。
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
```

- **装载消费**：`load_contracts` 读盘后调本函数，失败 ⇒ `ApiError` **停摆**（MUST NOT 产半真报告、MUST NOT 跳过该元素继续）。
- **语法错与语义错可辨**：`validate_schema` 的 ② JSON 可解析失败 SHALL 归 `ApiError::Syntax`（文案形态「`{file}: 不是合法 JSON：{error}——按上文行列修掉该处语法错误后重新写入`」）；① 重复键与 ③–⑨ 其余闸的失败 SHALL 归 `ApiError::Contract`。`ApiError` 封闭四值（`Io` / `Contract` / `Element` / `Syntax`）。写闸与 `api_check` / `workspace_render` 仍把 `Syntax` 当 `Err` 返回（写闸零落盘）；`drift::check` 将 `Syntax` 映射为 `CheckError::Syntax`（门禁面转失败结论，见 desktop-archi-gate），其余映射 `CheckError::Config`。
- **写闸消费**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时先调本函数，失败 ⇒ `Err` 且**零落盘**；成功 ⇒ 落盘并在响应追加「接口已校验」一行。路径判定以 sandbox 后的绝对路径落在 `<root>/<archi_models_rel_dir>/` 之下为准（目录前缀经 `foundation::layout` 派生，MUST NOT 行内字面量）；非该路径原样落盘、零校验。
- **文件级自洽，零跨元素**：本函数 MUST 只吃「本文件 + 本 FQN」。跨元素的一切（`$ref` 目标是否在模型内 / 是否与引用方同 crate 且非祖先 / 目标是否 `api = none` / 目标文件在不在盘 / **`x-class` 是否真有构造通路**）仍归 `apiRefMissing` 既有判据面或后续 change——写闸做它就变成第二份判据。唯一例外是 ⑦ 的**前缀**：它只需两个 FQN 做纯计算，故留在写闸。op 指针的 `$ref` 同理：写闸只判 fragment 形态（`#/properties/<op>` + `<op>` 过 `is_identifier`）与构造器名别名，目标是否存在 / 类别是否 Function 归判据面。
- **`x-class` 分支的判序固定**：`type: "object"` → 无 `additionalProperties` → `required` 只列数据字段 → `properties` 成员（方法 / 数据字段）→ 预留名（`new` 与 `x-static` 重名）——「你不是 object」比「required 列了方法」更根本、「你是字典」比「required 列了方法」更根本；判序即错误面，MUST NOT 调换，也 MUST NOT 让新判据遮蔽既有五条 `$defs` 规则（嵌套 `$defs` / `$ref` 形态 / 重复键等仍在外层先命中）。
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

#### Scenario: op 指针过写闸与构造器名别名拒收

- **WHEN** 写 `{"properties": {"ask_validate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}`、`{"properties": {"ask_validate": {"$ref": "#/properties/validate"}}}`、`{"properties": {"open": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}` 三份 schema
- **THEN** 第一份写闸通过（⑥ 导出一致不适用外部 op 指针；⑦ 文件部分逐字等于 `ref_relative`）、落盘并追加「接口已校验」；第二份 `Err`（本地 `#/properties/...` 不是 op 指针，出路「指向子元素 schema 文件」）；第三份 `Err` 且文案点名 `open` 与构造器名出路（§「op reexport 契约词汇与生成物投影」的专用文案）；三者的盘上字节按各自结论（后两份零变化）

## ADDED Requirements

### Requirement: Rust 取数面的模块路径表与 reexport 别名物化

Rust 取数器（`api/extract/rust.rs`）SHALL 让「重导出点改名」进入代码导出集：逻辑模块路径只能沿 `mod` 的 ident 从 crate 根拼出（`ApiSymbol.file`、文件名与 `#[path]` 都对不上逻辑名），故在 `walk_modules` 顺手建表，收集完成后一趟解析并物化 `Rename` 叶。

- **模块表**：`Collected` SHALL 增 `modules: BTreeMap<String, ModuleEntry>`（crate 根键 = `""`）与 `use_facts: Vec<UseFact>`；`ModuleEntry` 记 `direct`（该模块直接声明符号在 `symbols` 里的下标，声明序稳定句柄）、`reachable`（经 `pub mod` 链含通配前缀可达）、`in_test`（`#[cfg(test)]` 子树内）、`file`（定义所在文件，内联 mod 与父同）。`symbols` 只 push、不改序。
- **路径拼法**：`walk_modules` 增形参 `module_path: &str`；`join(parent, name) = if parent.is_empty() { name } else { format!("{parent}::{name}") }`；三形态（内联 `mod a { … }` / `mod op;` 文件 / `#[path = "x.rs"] mod api_gen;`）共用「child = 父路径 + `mod` 的 ident」（不取文件名）；内联 mod 的 `directory` 沿用父（既有行为不扩展）。
- **内联双递归清理**：`walk_items` SHALL 增 `descend_inline: bool`：`extract_file` 传 `true`，`extract_crate` 与 `walk_modules` 两处传 `false`（钉点：内联 mod 含两个 `pub fn` 时 `inner.len()` 由 2 → 1）。
- **`Rename` 叶保留原路径**：`flatten_use_tree` 的 `Rename` 叶 SHALL 产 `UseFact { module, reachable, in_test, public, segments, local, renamed: true }`（`segments` = `a::b::validate` 的原路径段、`local` = 别名）；`Name` 叶维持既有按名升格（`upgrade_reexported` 不动），**不**切路径解析（Name 叶路径解析另案）。`pub(crate) use` 暂不收（与今天 `collect_reexports` 的 `is_pub` 一致）。
- **解析与物化**：全部 walk 完成后 SHALL 跑 `resolve_aliases(&mut Collected)`，对每条 fact：① 路径归一（`crate::X` → 根；`self::X` → 当前模块；`super::X` → 当前模块逐段上溯；前导 `::` / 裸 `X` → 先试当前模块、再试 crate 根）→ ② 最长模块前缀命中 `modules` 的键 → ③ 余 1 段 `name` 查该模块的 exports（初值 = 各模块 `direct` 里 `owner == None` 的符号）→ ④ 命中后：`renamed == false` 维持按名升格；`renamed == true` **克隆**目标符号——`name = local`、`visibility` 按三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余（私有模块里的 `pub use` / `pub(crate) use`）→ `CrateOnly`）、`file` / `line` 取**目标定义处**、`owner = None`——追加进 `symbols` 并登记 `exports[(fact.module, local)]`。物化不区分 kind（全 kind）。
- **别名链与失败面**：别名链（`A as B` 再 `as C`）SHALL 多趟不动点 + visited 防环；解析失败（目标模块不在表 / 目标名不在 exports）SHALL 静默跳过（零 finding、零 panic，与 TS 闭包「解析不到跳过」同口径）。
- **边界命中（B1 前置）**：`nested_boundaries` 命中（后代元素的文件 / 目录）的模块 SHALL 把其声明的自由符号名**只读登记**进名字表供别名解析查，符号 MUST NOT 并入父导出集（子树仍不进模块表 ⇒ 边界命中别名不再一律解析失败）。
- **通配维持现状**：`pub use x::*` 的 `wildcards` 只从 crate 根采、只影响直接子模块，不动。

#### Scenario: 根与模块 entry 的别名均物化为 External

- **WHEN** 夹具 A 写 `mod ask; pub use ask::validate as ask_validate;`（`ask.rs` 有 `pub fn validate(args: &Value) -> Result<AskQuestion, String>`）；夹具 B 写 `pub mod ask;` 且 `ask.rs` 内 `mod inner; pub use inner::validate as x;`
- **THEN** 两者导出集各含 `ask_validate` / `x`（`visibility = External`），`params` / `returns` 与目标 `validate` 相同（克隆），`file` / `line` 指向目标定义处、`owner = None`

#### Scenario: 契约反证不按名撞运

- **WHEN** 同一夹具上另写契约 op `validate`（代码只有别名 `ask_validate`），再写一份声明 op reexport 键 `ask_validate` 的契约
- **THEN** 前者报一条 `apiMissing`（点名 `validate`）；后者零 `apiMissing`（`ask_validate` 在导出集里）；两次都只用 `extract_element` 的真实抽取结果

#### Scenario: 内联 mod、`#[path]` 与目录 mod 的路径拼法

- **WHEN** 分别构造 `pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;`、`#[path = "x.rs"] mod api_gen;` + `pub use api_gen::foo as bar;`、目录模块 `mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;`
- **THEN** 三个别名均物化为 External；把中间 `mod` 的 `pub` 去掉（私有模块）后三者变 `CrateOnly`

#### Scenario: 不可解析路径静默跳过

- **WHEN** 写 `pub use ghost::f as g;`（目标模块不在表）与 `pub use ask::missing as m;`（目标名不在 exports）
- **THEN** 两次均零符号、零 finding、零 panic，其余符号不受影响

#### Scenario: 别名链与路径归一

- **WHEN** 夹具含两跳别名链（`pub use a::f as g;` 后 `pub use g as h;` 于不同模块）、`super::` / `self::` / 前导 `::` 三种归一形态，以及一个环（产物里 `A as B` 与 `B as A` 互指）
- **THEN** 链式别名解析到目标定义；四种归一形态都命中正确模块；环由 visited 收敛、不 panic、不无限循环

#### Scenario: `#[cfg(test)]` 树内是 TestOnly

- **WHEN** 写 `#[cfg(test)] mod tests { pub use super::f as g; }`
- **THEN** `g` 的 `visibility = TestOnly`：`apiMissing` 的存在性判定看不见它（不计入实现存在性）

#### Scenario: 边界名字表可解而不并入父导出集

- **WHEN** 某模块文件命中后代元素边界（不进 `modules` 表），父元素再写 `pub use <该模块>::validate as ask_validate;`
- **THEN** 边界命中使该模块的自由符号名进入只读名字表 ⇒ `ask_validate` 可物化为 External；同时父导出集 MUST NOT 含该子模块声明的其它符号（未写别名者零命中）

#### Scenario: 内联 mod 双递归钉点翻转

- **WHEN** 对含内联 mod 两函数的夹具跑 `extract_crate` / `extract_file`
- **THEN** `inner.len()` 由 2 → 1（`extract_file` 仍 `descend_inline = true`，`extract_crate` / `walk_modules` 为 `false`），符号集不重不漏

### Requirement: op reexport 契约词汇与生成物投影

`properties.<别名>` SHALL 允许 `$ref` 指向同 crate 子元素 schema 的 op（**op reexport**），使「父以别名再导出子元素 op」有唯一写法，同名消歧由此成立：

```json
"ask_validate": { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }
```

- **形态唯一**：文件部分与既有跨元素 `$ref` 同规则——逐字等于 `paths::ref_relative(本元素, 目标元素) + <目标叶段>.schema.json`（`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖）；fragment 固定 `#/properties/<op-id>` 且 `<op-id>` 过 `is_identifier`；**不收** `#/<op>`（根上无此键）与 `#/$defs/<名>`（那是类型）；`properties.<k>` 的本地 `$ref: "#/properties/..."` 判死（同「引用与命名规则」）。
- **落点封闭**：op 指针只在 `properties` 导出位接受；`$defs` 透传仍只认 `#/$defs/<名>`（`walk_refs` / `is_external_ref` 射程不动）；`$defs` 条目或值位出现 op 指针即 `ApiError`。
- **写闸拒构造器名别名**：`verify_shape` 的 op 指针分支对 `is_constructor(key)` SHALL 报 `ApiError`（**不是** `apiConstructorDeclared`），文案点名该别名与出路（「模块级 op 别名 MUST NOT 用构造器名；构造入口写 `$defs.<T>.x-constructor` / `x-static`；别名改叫 `ask_validate` 一类」）。不选静默跳过（过滤面一致跳过会造无见证、无类型别名、无签名检查的隐形导出）。目标 op 自身是构造器名不新增规则：子侧 `apiConstructorDeclared` 兜住（合法契约里子 op 名不可为构造器名）；类构造器在 `$defs.<C>.x-constructor`（不在 properties）⇒ `#/properties/<op>` 天然指不到。
- **`Contract` 投影**：`Contract` SHALL 增 `op_reexports: BTreeMap<String, OpReexport>`（`OpReexport { target_fqn: String, op: String }`）；`ContractOp` 增 `reexport: Option<OpReexport>`。`Contract::from_schema` 的 `properties.$ref` 分支：`#/$defs/` 前缀走原路；否则按 op 指针解出 `target_fqn`（本元素分层目录 + 相对前缀反查）与 `op` → 写 `op_reexports`、`public_surface[name] = ExportKind::Function`、`ops += ContractOp { id: <别名>, line: 0, signature: {}, reexport: Some(…) }`。链式 op reexport（A→B→C）只记一跳；空 `signature` 走 `contract::verify` 的 `scan_x_function` / `function_param_names` / `reference_names` 全空转、安全。
- **predicate 单点**：`is_op_reexport(property)` SHALL 只有一处实现，写闸（`verify_shape`）、`from_schema`、`naming`、`check`、`emit` 两渲染器与 `dto` 的 `interface_asset` MUST 共用，MUST NOT 各写一份局部判据。
- **伴生名与目标来源**：`api/naming.rs` `verify_companions` 的 declared 收集 MUST NOT 把 op reexport 键当已声明类型名（加 `&& !is_op_reexport(property)`）；`api/mod.rs` `module_refs` 的目标来源 SHALL 加 `op_reexports` 的 `target_fqn`（否则 emit 查表缺目标、无从写路径）。
- **生成物 · Rust**：op 段对 reexport op SHALL 出 `pub type <别名 PascalCase> = <目标 module_path>::<目标 op PascalCase>;`（`module.module_path` 查表缺席 → `// 透传自 …` 注释降级，不 panic）；签名见证 `const _: <别名 PascalCase> = super::<别名>;` 不变（`op_witness` 规则不变）。**同 element 场景（无子元素）** 退化为今天 `op_function_type` 的常规形态：`pub type AskValidate = fn(…) -> …;` + 见证。
- **生成物 · TS**：op 段对 reexport op SHALL 出 `export type { <目标 op PascalCase> as <别名 PascalCase> } from '<ts_specifier>';`（specifier 缺失 → `// 透传自 …` 注释降级）。
- **接口摘要**：`dto::interface_asset` 的 `ops` 收集 SHALL 从「带 `x-function`」扩到「∨ op reexport」（共享 predicate），使 `archi_detail` / 公共面可见该键。
- **构造器名禁区与过滤面一致**：reexport 别名进 `contract.ops` 后，`declared_ops`（不产 `pub type` / witness 的过滤）与 `apiMissing` / `apiUndeclared` / `companion_map` 的既有过滤面对构造器名的处置不因 reexport 改变（合法输入已由写闸挡在装载前）。

#### Scenario: 合法 op 指针进 Contract 与两语言生成物

- **WHEN** 父元素 schema 写 `"ask_validate": { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }`（父为 `Backend.Core.Orchestration`，子为 `Backend.Core.Orchestration.Ask`，目标 `validate` 在子 `public_surface` 且类别 Function）
- **THEN** 装载后 `op_reexports["ask_validate"] = { target_fqn: "Backend.Core.Orchestration.Ask", op: "validate" }`、`public_surface["ask_validate"] = Function`、`ContractOp.reexport = Some(…)` 且 `signature == {}`；`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;` 与 `const _: AskValidate = super::ask_validate;`；`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`

#### Scenario: fragment 与落点非法各报各的

- **WHEN** 分别写 `"$ref": "./Orchestration/Ask.schema.json#/validate"`、`"$ref": "./Orchestration/Ask.schema.json#/$defs/Validate"`、`"$ref": "./Orchestration/Ask.schema.json#/properties/not-an-ident"`，以及把同一合法 op 指针写进 `$defs.X` 条目与值位
- **THEN** 前者三者均 `ApiError` 且零落盘（文案点名 fragment 固定 `#/properties/<op>` 与 `is_identifier` 要求）；后两者 `ApiError`（op 指针只在 `properties` 导出位接受）

#### Scenario: 目标不是 Function 即 apiRefMissing

- **WHEN** op 指针指向的目标 `public_surface` 键是 Type 或 Class（或指向未导出的内部定义 / 名字缺席）
- **THEN** 判据面报一条 `apiRefMissing`（类别须 Function），文案点名目标元素与键；改为目标 op 后消失

#### Scenario: 同 element 场景退化与查表缺席降级

- **WHEN** 元素无子元素（不同 element 场景）而 schema 仍写 op reexport；另有 module_path / ts_specifier 查表缺席的 fixture
- **THEN** 无子元素场景生成 `pub type <F> = fn(…) -> …;` + 见证（常规形态）；查表缺席时渲染器只出 `// 透传自 …` 注释（不 panic、不产半截语句）

#### Scenario: 伴生名不把 op 键当类型名、ops 摘要含它

- **WHEN** 某元素同时声明合法类型 `AskValidate` 与 op reexport 别名 `ask_validate`；随后取 `dto::interface_asset`
- **THEN** `verify_companions` 不报冲突（op reexport 键不进 declared 类型名收集）；`interface.ops` 含 `ask_validate`（与 `x-function` 键同列）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/extract/rust.rs` | Rust 声明抽取（本变更：模块路径表 + Rename 叶物化） | `Collected` 增 `modules: BTreeMap<String, ModuleEntry>` / `use_facts: Vec<UseFact>`；`walk_modules` 增 `module_path`（三形态同一拼法，child 取 `mod` ident 不取文件名）；`walk_items` 增 `descend_inline: bool`（`extract_file` → true，其余 → false）；`flatten_use_tree` 的 `Rename` 叶产 `UseFact`、`Name` 叶维持 `upgrade_reexported`；新增 `resolve_aliases(&mut Collected)`（路径归一 + 最长模块前缀 + exports 命中 + 不动点/visited；只 Rename 叶物化；visibility 三判定 TestOnly/External/CrateOnly；`file`/`line` 取目标定义处；失败静默跳过）；边界命中模块自由符号名只读登记（不并入父导出集）；`wildcards` 不动 |
| `crates/core/archi/src/api/schema.rs` | 写闸与 `$defs` 校验（本变更：op 指针分支） | `verify_shape` 的 `properties.<k>.$ref` 分支加「外部 op 指针」判定（fragment 固定 `#/properties/<op>` + `<op>` 过 `is_identifier`）+ 构造器名别名拒收（专用文案，点名名字与出路）；错误文案扩成三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`）；`verify_mirror` / `verify_defs` / `walk_refs` 零改动；`verify_ref_prefix` 对 `properties` 层外部 `$ref` 自动覆盖 |
| `crates/core/archi/src/api/contract.rs` | `Contract` 投影 + predicate 单点 | 新增 `OpReexport { target_fqn, op }`；`Contract.op_reexports: BTreeMap<String, OpReexport>`；`ContractOp.reexport: Option<OpReexport>`；`from_schema` 的 `properties.$ref` 分支分流（`#/$defs/` 原路 / op 指针 → `op_reexports` + `public_surface: Function` + `ContractOp{signature: {}, reexport: Some}`）；`is_op_reexport(property)` 与 `is_reexport_entry` 同处单点（共用方：写闸 / 装载 / naming / check / emit / dto） |
| `crates/core/archi/src/api/naming.rs` | 伴生名冲突判定 | `verify_companions` 的 declared 收集排除 op reexport 键（`&& !is_op_reexport(property)`）；其余逐字不变 |
| `crates/core/archi/src/api/mod.rs` | 契约面装配与出口 | `module_refs` 的目标来源加 `op_reexports` 的 `target_fqn`；新增 `reexport_aliases_of(root, elements, target_fqn)`（父链扫描：FQN 前缀链 + `reexport_target` + `is_reexport_entry` + `is_op_reexport`，零全仓扫描、零 `load_contracts`）；出口与 `ApiSnapshot` 面零改动 |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染 | op 段对 reexport op 出 `pub type <别名 PascalCase> = <module_path>::<目标 op PascalCase>;`（查表缺席 → `// 透传自 …` 注释降级；witness 不变）；同 element 场景退化常规 `pub type <F> = fn(…) -> …;`；其余逐字不变 |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染 | op 段对 reexport op 出 `export type { <目标 op PascalCase> as <别名 PascalCase> } from '<specifier>';`（specifier 缺失 → 注释降级）；其余逐字不变 |
| `crates/core/archi/src/dto.rs` | 接口摘要投影 | `interface_asset` 的 `ops` 收集从「带 `x-function`」扩到「∨ op reexport」（共享 predicate）；`ArchiInterfaceAsset.reexportedAs` 由 `module_detail` 传入的别名列表填充（见 `desktop-archi-agent`） |
