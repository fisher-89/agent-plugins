## MODIFIED Requirements

### Requirement: 契约判据词汇封闭十一值与开放分类

契约判据 SHALL 归入**平行封闭枚举** `ArchiApiFindingKind`（**十一值**，线格式 camelCase），MUST NOT 并入既有 `ArchiDriftKind`：

| 枚举值 | 线格式词 | 语义 | 类别 |
|---|---|---|---|
| `ApiEntryMissing` | `apiEntryMissing` | **该元素没有可用入口**：`entry` 未声明（`Absent(Undeclared)`）**或**判为不可用（形态非法 / 文件不在盘上，`Invalid(_)`）——越界与同入口已搬装载期为 `entryOutsidePath` / `duplicatePath`，检查期不可达。解析链与四条判据见 `desktop-archi-api`「生成物落点与入口查找」 | `entry` |
| `ApiMissing` | `apiMissing` | **有约定无兑现**：接口定义的 `properties` / `$defs` 声明的 op / 类型在代码里不存在 | `contract` |
| `ApiUndeclared` | `apiUndeclared` | 代码有 `external` 面但接口未声明（**唯一完备性判据**；本变更起 `warn`，见「判据级档位」） | `contract` |
| `ApiRelationMismatch` | `apiRelationMismatch` | 关系 `apis` / `types` 的名字不在目标元素的接口协议公共面（`properties` 键）——未导出 / 内部定义 / 协议里完全缺席都算；目标无 `Contract`（`api = none` / `path` 空 / schema 不在盘）跳过不报，留白面（空 `properties`）照报。**公共导出名可进任一清单**：值 / 类型由消费侧种类判据决定（`desktop-archi-drift`「消费侧依赖种类与严格对账」），本判据 MUST NOT 再做单侧类别限制 | `relation` |
| `ApiUnexpected` | `apiUnexpected` | 留白被违反（**单形态**）：`api = none` 而 `<叶段>.schema.json` 在盘 | `entry` |
| `ApiShadowing` | `apiShadowing` | 父 `$defs` 与子元素 `$defs` 类型名交集非空 | `reexport` |
| `ApiRefMissing` | `apiRefMissing` | 跨模块 `$ref` 目标缺失 / 目标未 `declared` / 引用方与目标不同 crate / 目标为引用方祖先 / 目标未导出。**射程含 `properties` 层的外部 op 指针**（`properties.<k> = { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }`，op 指针定义归 `desktop-archi-api`）：目标元素 / 目标文件 / 同 crate / 非祖先同上；且目标 `public_surface` 的 `<op>` 键**类别须为 Function**（类型 / class 同判本值） | `reexport` |
| `ApiNestedCrossCrate` | `apiNestedCrossCrate` | 嵌套元素父子分属不同 crate | `nesting` |
| `ApiConstructorDeclared` | `apiConstructorDeclared` | **模块级**接口的 `properties` 声明了构造器名（构造器由生成器产出：零字段 `object` 自动 `new()`、类型级走 `$defs.<T>.x-constructor`；`$defs` 内的构造入口 MUST NOT 触发本值） | `constructor` |
| `DocMissing` | `docMissing` | **文档未就位**（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘 | `doc` |
| `SchemaMissing` | `schemaMissing` | **接口未就位**（本变更新建，单成因）：`api = declared` 而其 `<叶段>.schema.json` 不在盘。「留白」的正规形态是空 schema（`$defs {}` + `properties {}`）⇒ 「已声明的空」不触发本值；`api = none` 元素无接口面期望 ⇒ 零本值 | `schema` |

- **`schemaMissing` 的三条边界（防与留白混淆）**：① 空 schema 在盘 ⇒ `present = true`、零判据（它是「看过、确实没有要声明的接口」的机器可读版本）；② 文件缺 ⇒ 本值一条（不再以「零判据」表达，基线「schemaMissing 归后续 change，本期以停摆 / 跳过表达」的口径**作废**）；③ schema 在盘但装载校验失败 ⇒ 仍是 `ApiError` **停摆**（整份报告不产出），MUST NOT 产出半真 `apiFindings`。
- **`docMissing` 与 `schemaMissing` 各自独立成条**：同一元素可同时报两条（两份资产的独立缺口），MUST NOT 互相遮蔽、MUST NOT 合并为一条；这一条是本变更对「同元素只一条」纪律的**显式豁免点**，理由是该纪律服务「同一个缺口不双报」（对象唯一），而文档与接口是两个对象。
- **`apiUnexpected` 保留**：`api` 二值字段本变更不动，故「声明无接口面却在盘」仍是自相矛盾（P1、恒 `error`）；其退役随 `api` 字段收缩（`archi-model-field-shrink`）。
- **`category` SHALL 仍为开放值集字符串（MUST NOT 设枚举、MUST NOT 设 `ALL`）**，取值集**扩为八值**：`entry`（`apiEntryMissing` / `apiUnexpected`）/ `contract`（`apiMissing` / `apiUndeclared`）/ **`relation`（`apiRelationMismatch`）** / `reexport`（`apiShadowing` / `apiRefMissing`）/ `nesting`（`apiNestedCrossCrate`）/ `constructor`（`apiConstructorDeclared`）/ `doc`（`docMissing`）/ **`schema`（`schemaMissing`）**。MUST NOT 把 `schemaMissing` 塞进 `doc` 组（两组由前端 chip 聚合，混组会让「接口债」被读成「文档债」）。
- **`ALL` 与 `as_str` / `severity` 三方对拍**：`ArchiApiFindingKind::ALL: [Self; 11]` SHALL 与 `as_str` 逐值对拍、与 `severity(kind, _)` 的取值面相容（每个变体都有派生结果）；新增变体未补入 `ALL`（长度断言）即测试红。
- **条目形状**：`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变（`occurrences` 复用 `ArchiDriftOccurrence`）。

#### Scenario: 与既有漂移词汇互不混用

- **WHEN** 审查 `ArchiApiFindingKind` 与 `ArchiDriftKind` / `ArchiCheckStatus`
- **THEN** 三组词汇各自单点定义、互不复用；`ArchiDriftKind::ALL` 为九值（词表见 `desktop-archi-drift`）

#### Scenario: none 元素不再报入口缺失

- **WHEN** 构造一个 `api = none` 且无可用入口（无 `entry`、目录型根无 `index.ts(x)`）的元素
- **THEN** 该元素零 `apiEntryMissing`；若其派生 md 不在盘则恰一条 `docMissing`

#### Scenario: 类型级构造器不产该判据

- **WHEN** 某 `api = declared` 元素的 `$defs.Store` 带 `"type": "object"` + `"x-class": true` + `"x-constructor"`（`params` 非空）与一条返回本类型的 `x-static`，而模块级 `properties` 无构造器名
- **THEN** 该元素零 `apiConstructorDeclared`、零 `apiMissing`（`$defs` 条目不是模块导出比对的对象）；`ArchiApiFindingKind::ALL` 为十一值、`category` 为八值

#### Scenario: 模块级构造器名仍判

- **WHEN** 同一元素在模块级 `properties` 写 `new`（带 `x-function`），同时在 `$defs.Store` 写 `x-constructor`
- **THEN** 恰一条 `apiConstructorDeclared` 点名模块级 `new`（`$defs` 的构造入口不在射程）；文案给出路「类型级构造用 `$defs.<T>.x-constructor`」

#### Scenario: 十一值词汇三方对拍

- **WHEN** 遍历 `ArchiApiFindingKind::ALL`、`as_str` 与 `severity(kind, _)`
- **THEN** 十一项一一对应、线格式词唯一且与语料词一致；从 `ALL` 删掉一项或新增变体未补 `ALL` 时测试红；`ALL` 长度恰 11

#### Scenario: schemaMissing 与留白可分

- **WHEN** 三个 `api = declared` 元素：一为派生 md 与 schema 都在盘且 schema 为空（`$defs {}` + `properties {}`）、一为 md 在盘而 schema 缺、一为 `api = none` 且 schema 缺
- **THEN** 前者零判据；中者恰一条 `schemaMissing`（`category = schema`）；后者零 `schemaMissing`（无接口面期望）

#### Scenario: 两份资产的缺口并存

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘
- **THEN** `apiFindings` 内恰两条：一条 `docMissing` + 一条 `schemaMissing`（各有自己的 `message`），MUST NOT 合并、MUST NOT 只留一条

#### Scenario: category 八值无空组

- **WHEN** 遍历十一判据值并取 `category_of`
- **THEN** 八组各自至少一个成员（`doc` 只剩 `docMissing`、`schema` 只有 `schemaMissing`）；无第九值、无空串、无空组；`apiUnexpected` 仍落 `entry`、`apiConstructorDeclared` 仍落 `constructor`

#### Scenario: apiRefMissing 射程含 properties 层 op 指针与类别判

- **WHEN** 分别构造父元素 `properties.ask_validate = { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }`（目标 `Ask` 有 `validate` 且类别 Function）；另构造目标键是类型（如 `#/properties/AskQuestion`）与同 crate 兄弟元素作目标
- **THEN** 第一例零 `apiRefMissing`（同 crate 子元素、非祖先、目标导出且类别 Function）；第二例恰一条 `apiRefMissing`（文案点名目标键类别非 Function）；第三例（同 crate 兄弟）零 `apiRefMissing`；跨 crate / 祖先 / 目标 `api = none` / 目标文件不在盘各一条 `apiRefMissing`

### Requirement: 十一判据的定义与求值互斥顺序

检查 SHALL 对每个 **`path` 非空**的元素求值，顺序固定、分两段——**并列段（不短路）+ 实现段（单支首错）**：

```text
并列段（两步资产判据 + 一条入口判据；三步并列、各报一条、互不遮蔽）
  ⓐ schemaMissing   `api = declared` 且 `<叶段>.schema.json` 不在盘
  ⓑ docMissing      派生 `<叶段>.md` 不在盘
  ⓒ apiEntryMissing entry_state = Absent(Undeclared) / Invalid(_)
                     （**本变更：由实现段 ② 提升为并列段 ⓒ**）

实现段（单支首错；资产不在盘则相应步骤无对象）
  ① schema 不在盘 ⇒ 实现段短路（无声明集可判；MUST NOT 报 apiMissing）
  ② apiMissing      schema 在盘时：接口声明 op / `$defs` 类型 / 公共 class 成员而代码导出集里没有（**存在性按 `kind + name`**：op 与成员认 `Function`、类型认 `Type` 系；type-only 面收窄后同 kind 仍算实现）；class 成员的「代码导出集」含取数器物化的**继承链成员**（`owner` = 派生类型）与 class 未声明构造器时的**隐式默认构造器** `new`（`owner` = 类名；链上已有构造器时由继承物化承担），判据仍按 `owner == class` 精确匹配
  ③ 一致性判据      schema 在盘时：apiConstructorDeclared
  ④ apiUnexpected   `api = none` 而 `<叶段>.schema.json` 在盘（P1，排在该支第一位）

pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
  ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing → ⓓ apiRelationMismatch
```

- **`api = none` 元素的求值链（本变更重写）**：`apiUnexpected`（P1，在盘即报）→ `docMissing`（P4，并列段 ⓑ）→ `apiEntryMissing`（并列段 ⓒ，入口不可用时一条，warn）。它 MUST NOT 报 `apiMissing` / `schemaMissing`（无接口面期望、无声明集）；MUST NOT 因「无公共 API」跳过入口判据。
- **`apiEntryMissing` 的触发面 = 所有 `path` 非空元素（本变更）**：`entry` 三态里只有「未声明」与「形态非法 / 不在盘」产这一条；`entry = "none"` 产 **零** finding。`api = none` 元素 MUST NOT 再被豁免——「没有门」与「明说无公共 API」是两个事实，前者只能由 `entry = "none"` 表达。这条同时删掉 `check.rs` 里 `match element.api { ApiStatus::None => continue }` 的分支：`api = none` 元素照常过入口判据，再走自己的 `apiUnexpected` / `docMissing` 支。
- **`entry = "none"` 的求值链**：入口判据零条目；其余判据（`apiUnexpected` / `docMissing` / `schemaMissing`）照常按 `api` / 资产事实求值。`entry = "none"` MUST NOT 被读成 `Absent(Undeclared)`——三态的第二态在判据面是「零 finding」，第一态是「一条 warn」。
- **`EntryProblem` 恰两值（本变更收缩）**：`Malformed`（I2 形态非法）与 `NotOnDisk`（存在判据，契约先行合法），两者同属 warn 面。`OutsidePath` / `Duplicated` 已搬装载期为 `DiagnosticKind::entryOutsidePath` / `duplicatePath`——检查期根本看不到那样的图，MUST NOT 在判据面保留第二份入口越界 / 重复探测。
- **并列段并列的理由（本变更扩充）**：`docMissing` 与 `schemaMissing` 是两个对象的两份缺口，短路任一方都会让另一方的债**结构性隐身**——本仓实测「有 schema 的元素必已有 md」，若按单链先判 `schemaMissing`，同 33 个元素的 `docMissing` 会被遮（只剩 2 条 `api = none` 元素的可见）。故并列段 MUST NOT 短路、MUST NOT 与实现段共用一个「同元素只一条」的名额。`apiEntryMissing` 与它们并列而不互遮：一个元素可以同时缺入口、缺 schema、缺文档，三条各报；更硬的理由是同一份实测——`schemaMissing` 的 33 个元素里绝大多数未声明 `entry`，若入口判据留在实现段 ②，① 的短路会让这些入口债同样隐身，`api = none` 豁免一删就会出现「参与面扩大、命中面反而缩小」的假读数。
- **实现段单支首错**：同一元素在该段内只产一条（②优先于③④、③优先于④）——因为它们判的是**同一个对象的同一类缺口进阶**。`apiEntryMissing` 仍 MUST NOT 收紧为 `error`：它报的是「判不了」而不是「判错了」（设计阶段的半成品是合法状态）；41 条 warn 不阻断 `passed`。
- **④ 的位置**：`apiUnexpected` 与文档 / 接口是否在盘无关，恒 `error`；它在 `api = none` 支内排第一，理由与基线一致——不让「没文档」遮住「放错位置的接口」。
- **ⓒ 的判定 SHALL 单点取自 `paths::entry_state`**：`Resolved` ⇒ 入口成立（零条）；`Absent(Undeclared)` / `Invalid(_)` ⇒ 一条 `apiEntryMissing`；`Absent(Disabled)` ⇒ 零条。判据面 MUST NOT 自行判文件存在性、MUST NOT 保留第二份入口探测、MUST NOT 由 `path` 类型推入口。
- **③ 的声明集 / 导出集口径（本变更扩写 face / owner 口径）**：声明集 = 接口 `properties` 的 `x-function` 键集 **∪ op reexport 键集**（`properties.<k>` 带外部 op 指针者——它同样是模块 op，装入 `contract.ops`、`signature = {}` 且 `reexport = Some(…)`；定义归 `desktop-archi-api`）（**构造器双向都不参与比对**：`x-function` 键与其 op reexport 别名键均在写闸被拒；schema 不在盘 ⇒ 无声明集 ⇒ ②③ 零判据）；导出集 = 元素在本元素边界内的 `external` 代码导出（Rust 经 `pub mod` 链或 `pub use` 白名单可达的 `pub fn` / trait impl 方法，**后代元素的模块子树不入集**；TS 经**入口导出闭包**可达的导出，定义见 `desktop-archi-api`「TS 导出闭包的取数面」，本能力 MUST NOT 另立第二份口径）。实现的存在**按值面与身份判**：模块 op 按名字判（契约 `owner` 只作见证路径限定词——缺省 `super::<op>`、有值 `super::<owner>::<op>`，不参与身份）；公共 class 成员按**代码侧声明容器（`ApiSymbol.owner` = 类名）+ 成员名**判。符号存在性 SHALL 按 `kind + name` 判、**不按 `face` 分叉**：`export type {…}` 把面收窄为 `Type` 后符号仍存在（函数 / class 成员 / `$defs` 类型各按 kind 认领），实现存在性不由脚本保证（见下条「TS 已知缺口」）。名字比较 SHALL 以 schema 符号键与代码标识符**逐字相等**为准（schema 键即元素语言的源码标识符；Rust 关键字位先经 `field_ident` 归一为 `r#` 形态），MUST NOT 做跨语言大小写转换或驼峰归一；**TestOnly 符号（`#[cfg(test)]` 子树）MUST NOT 计入实现存在性**——它有 `pub` 形态但只在测试编译单元存在；签名与成员完整性归编译器（生成 trait 的 `E0046` / `E0053`、签名见证的 `E0308`），脚本不做归一化比较。
- **`apiUndeclared` 只读 `<叶段>.schema.json` 的 `$defs` 键集**，MUST NOT 并读 markdown（markdown 无结构）；生成物的伴生名（顶层 class struct / `<C>Protocol` / `<C>Constructor` / 函数类型别名 `<F>`）计入声明集，不算未声明；其声明集前提依赖 schema 在盘。**`type_only` 来源的符号 MUST NOT 计入 `apiUndeclared`**：type-only 面收窄（`Value → Type`）保留的既有引用不是新承诺，把它们算成「导出未声明」会把 `export type {…}` 的存量用法当新债。
- **pair 锚点的形状与内部序**逐字不变（nested → ref → shadowing）；pair 锚点 MUST NOT 引用 `Model.relations`。
- **零第二份判定**：十一条判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置（逐字保留）**：判据面 MUST NOT 有「接口面是否启用」这一层——`api::enabled` 退役，全部 `path` 非空元素**恒参与**判据（本仓 48 个），不存在「部分元素豁免」的中间态，也不设白名单或开关。冷启动态由 `schemaMissing` / `docMissing` 的读数表达。

#### Scenario: 接口声明 op 而代码无

- **WHEN** 元素 schema 在案、入口存在，`properties` 声明 `parse` 与 `all_conclusions` 两个 op，代码只有 `parse`
- **THEN** 报一条 `apiMissing`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: class 成员 / 签名归编译器

- **WHEN** 接口声明公共 class `Widget`（构造 / 静态 / 方法）与 function `parse`，代码分别写 `impl WidgetProtocol for Widget` 与 `pub fn parse`，签名故意与契约不一致
- **THEN** 判据面零 `apiMissing`（存在性 / 身份成立）且零签名判据（已退役）；签名不符由编译器报 `E0046` / `E0053` / `E0308`；脚本 MUST NOT 归一化比较签名

#### Scenario: TS 导出类型轴分流（存在性不看面）

- **WHEN** TS 元素的 schema 声明 op `helper` 与 `$defs` 类型 `Shape`，代码只写 `export type { helper, Shape } from './x'`
- **THEN** 判据面零 `apiMissing`：`helper` 以 `Function` kind、`face = Type` 满足 op 的存在性，`Shape` 以 `Type` kind 满足类型存在性；同一类型导出 MUST NOT 触发 `apiUndeclared`（`type_only` 来源排除）。**已知缺口**：脚本不保证 `helper` 有可调用的值实现——TS 无编译期见证，由基于接口定义的契约单测兜底

#### Scenario: TS class 成员按代码侧 owner 匹配

- **WHEN** TS 元素声明公共 class `Widget`（构造 / 静态 / 方法），代码写 `export class Widget { constructor() {} run() {} static refresh() {} }`
- **THEN** 判据面零 `apiMissing`（成员 owner = `Widget`，构造器映射 `new`）；把代码改成 `export type { Widget } from './x'` ⇒ class 与成员只收窄为 `Type` 面（`type_only` 标记），成员仍按 owner + 名字满足存在性，零 `apiMissing`；实现存在性由契约单测兜底

#### Scenario: 继承链成员算实现

- **WHEN** schema 声明公共 class 的成员 `run`，代码侧 `run` 由继承链提供（TS `class Widget extends Base` 的 Base 方法；或 Rust `trait Derived: Base` 的 Base 方法 / `impl Base for Widget` 未覆盖的默认方法）
- **THEN** 判据面零 `apiMissing`——取数器已把继承成员物化为派生类型的成员（`owner` = 派生名），判据仍按 `owner == class` 精确匹配，MUST NOT 改成按名字跨 owner 匹配；把祖先方法删掉 / 改成 `private` ⇒ 仍报一条 `apiMissing`

#### Scenario: 抽象类的声明成员算实现

- **WHEN** schema 声明公共 class 的方法 `run` 与函数类型属性 `handler`，代码写 `export abstract class Base { abstract run(): void; abstract handler: () => boolean; }`
- **THEN** 判据面零 `apiMissing`——`abstract` 方法与函数类型属性是抽象类的公开类型面（成员声明即存在性，实现归子类 / 编译器）；非 `abstract` 的无 body 签名（重载 / ambient）与 `declare` 字段仍不算实现，命中即报

#### Scenario: 隐式构造器算构造实现

- **WHEN** schema 在 `$defs.Widget.x-constructor` 声明零参构造入口，代码写 `export class Widget { run() {} }`（未写 `constructor`）
- **THEN** 判据面零 `apiMissing`——语言默认构造器已由取数器物化为 `new`（`owner` = `Widget`）；代码显式写 `private constructor() {}` ⇒ 语言不再提供隐式构造器、私有构造不进公共面，仍报一条 `apiMissing`

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** 接口 `properties` 声明 `new`（`x-function`）而代码的 `new()` 由生成器产出
- **THEN** 报一条 `apiConstructorDeclared`，**不**同时报 `apiMissing`

#### Scenario: pair 锚点不引用 relations

- **WHEN** 构造「父 `$defs` 与子元素 `$defs` 类型名交集非空」且父子在模型里没有 `[[relation]]` 边
- **THEN** 仍报一条 `apiShadowing`（`element` = 父、`target` = 子）；模型零结构诊断

#### Scenario: entry 三态在判据面的三读数

- **WHEN** 分别对「`path` 非空、未声明 `entry`」「`entry = "none"`」「`entry` 命中在盘文件」三元素跑一次全量检查
- **THEN** 依次为：一条 `apiEntryMissing`（warn）；零 `apiEntryMissing`；零 `apiEntryMissing`。三例的 `status` 均不被 `apiEntryMissing` 抬成 `errors`（warn 档）

#### Scenario: api = none 不再豁免入口判据（本变更核心）

- **WHEN** 构造一个 `api = none`、`path` 非空、未声明 `entry` 的元素
- **THEN** 它产一条 `apiEntryMissing`（warn）与一条 `docMissing`（warn），并按其资产事实任产 `apiUnexpected`；MUST NOT 出现「`api = none` ⇒ 入口判据整支跳过」的旧读数；给它写 `entry = "none"` 后该条消失（零 finding）

#### Scenario: 入口不可用不遮蔽实现段（原「entry 优先互斥」换面）

- **WHEN** 某 `api = declared` 元素无可用入口，schema 在案且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 恰两条：`apiEntryMissing`（ⓒ，warn）+ `apiMissing`（实现段 ②，`error` 档，点名缺的 op）；同元素不出现 `apiUndeclared`；入口债不再遮住实现债，反之亦然

#### Scenario: 并列段并列

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘、入口未声明
- **THEN** 恰三条（`docMissing` + `schemaMissing` + `apiEntryMissing`）；把它写成 `entry = "none"` 后回到两条；同元素零 `apiMissing`（实现段短路）

#### Scenario: 实现段首错

- **WHEN** 某元素 schema 在盘、派生 md 也在盘，入口可用且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 只按实现段报首错（`apiMissing` 一条）；同元素不出现 `apiUndeclared`，也不出现 `apiEntryMissing`（入口可用）

#### Scenario: 接口未写即实现段短路

- **WHEN** 某 `api = declared` 元素的派生 md 在盘而 schema 不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `schemaMissing`，零 `apiMissing`（无声明集）

#### Scenario: none 支与 apiUnexpected 前置

- **WHEN** 构造两个 `api = none` 元素：一为派生目录里有 `<叶段>.schema.json` 且 md 不在盘；一为派生目录干净且 md 也不在盘；两者都声明 `entry = "none"`
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `schemaMissing`

#### Scenario: 越界与重复在检查期不可达

- **WHEN** 构造 `entry` 落在 `path` 之外、或两元素声明同一 `entry` 的模型，调检查面
- **THEN** 模型在装载期即停摆（`entryOutsidePath` / `duplicatePath`），检查面不产出任何 `apiFindings`；判据面 MUST NOT 存在 `EntryProblem::OutsidePath` / `Duplicated` 两个分支（源码零命中）

#### Scenario: 全文零启用前置

- **WHEN** 在「无任何元素 schema 在盘」的冷启动根上跑一次全量检查
- **THEN** 全部 `path` 非空元素参与判据：每个 `api = declared` 元素各一条 `schemaMissing`（并各自按 md 在盘与否决定 `docMissing`），每个未声明 `entry` 的元素各一条 `apiEntryMissing`；MUST NOT 出现「`apiFindings = []` 因为接口面未启用」这一旧口径

#### Scenario: 声明集含 op reexport 键且正反可判

- **WHEN** 在同一个真实抽取夹具上分别跑两份契约：一份声明 op reexport 键 `ask_validate`（代码有 `pub use ask::validate as ask_validate;`）、一份声明 op `validate`（代码只有别名 `ask_validate`）
- **THEN** 前者零 `apiMissing`（op reexport 键进声明集且导出集有同名 `Function`）；后者恰一条 `apiMissing` 点名 `validate`（不按名撞运）；其它判据读数不变

## ADDED Requirements

### Requirement: apiUndeclared 报出的名字去重

`apiUndeclared` 的未声明导出名列表 SHALL 按名字去重（`BTreeSet` 或排序后 `dedup`）：同一名字经多条路径 / 多个产物到达时只报一次，`Report / Report` MUST NOT 出现，应为 `Report`。

- **口径不变**：判据的触发条件（external 面 ∨ 伴生名）、档位（`warn`）、`category`（`contract`）、每元素至多一条、`occurrences` 聚合语义与 `severity()` 逐字不变；本要求只改「名字清单的呈现」——去重不改变「哪个名字未声明」的判定。
- **名字比较按字面**：去重键 = 符号名（`ApiSymbol.name`）字面；`owner` / `kind` / `file` 不参与（同名即同一未声明名）。
- **新基线口径**：D3 全 kind 物化后 `apiUndeclared` 会新增三条名（`Backend.Core.Archi` 的 `DiagnosticKind` 与 `Report`（两条同别名去重为一条）、`Backend.Core.Workflow` 的 `BootstrapProject`）——均为 `warn`（不抬 `passed`），按「接受并留痕」处理，实测计数写入 change `reports/`，MUST NOT 在实现期用 `ignore` 掩掉。

#### Scenario: 同名两处只报一次

- **WHEN** 某元素代码里有两个 external 符号同名（如 `drift/mod.rs` 与 `drift/report.rs` 各有一条 `pub use … as Report`），而 schema 未声明 `Report`
- **THEN** 该元素的 `apiUndeclared` 恰一条，`target` / `message` 的名字清单中 `Report` 恰出现一次（`Report / Report` 零命中）；把其中一个符号改名成另一未声明名后，清单出现 `Report / Renamed` 两个名字

### Requirement: apiMissing 出路句的 reexport 别名分支

`check.rs` `remedies` 的 Rust `missing_functions` 出路句 SHALL 追加一句：父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集（把「重导出点改名」从盲区变成可发现修复路径）。

- **分派不变**：出路句仍按 `paths::entry_language` 分派；Rust 分支的既有分句（`pub fn` / `impl <C>Protocol`）逐字保留，新句追加在既有分句之后；TypeScript 出口句不变（`export type { … as … }` 形态在 TS 侧已成立，无对应句）。
- **判据结论不分叉**：本要求只改文案——`apiMissing` 的 kind / 档位 / 求值 / 首错序、`ArchiApiFinding` 形状、词汇面零改动；`check_test.rs` 的文案断言同批随动。

#### Scenario: Rust 出路句含别名分支

- **WHEN** 对 Rust 入口的元素构造一条 `apiMissing`（契约声明的 op 在代码导出集里没有）
- **THEN** `message` 的出路句除 `pub fn` / `impl <C>Protocol` 外，另含 `pub use <mod>::<原> as <别名>;` 句；改为 TypeScript 入口时该句不出现（原有 TS 句逐字不变）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | 判据单点求值（本变更：射程、去重、文案） | `cross_file_refs` 扩到 `properties` 层外部 `$ref`（`$defs` 层照旧）；`ref_problem` 末段加类别判（op 指针要求目标 `public_surface[referenced] == ExportKind::Function`）；`undeclared` 名字清单去重（`BTreeSet` / 排序后 `dedup`）；`remedies` 的 Rust `missing_functions` 出路句追加 `pub use <mod>::<原> as <别名>;` 句；判据两支首错序、`category_of`、`severity()` 消费面、`ALL` 长度、`apiRelationMismatch` / `apiMissing` / `apiUndeclared` 的判定语义零改动 |
| `crates/core/archi/src/drift/report.rs` | 判据词汇（零改动） | `ArchiApiFindingKind` 仍十一值、`ALL: [Self; 11]`、`as_str` / `severity(kind, element_has_code)` / `category_of` 八值逐字不变；`ApiRefMissing` 的 `doc` 语义描述随射程补一句（词面、档位、桶不变） |
