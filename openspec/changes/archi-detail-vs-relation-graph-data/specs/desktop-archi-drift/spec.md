## MODIFIED Requirements

### Requirement: 依赖 API 两桶对账与求差单点

判定域 SHALL 提供**逐名种类**的对账纯函数，供两处消费面共用（漂移对账与 agent 面 `archi_trace(edge)` 的 `edge_facts` 装配；IPC 命令 `archi_relation` 与其 `relation_detail` 已退役），MUST NOT 存在第二份求差实现：

```text
api_buckets(declared: &[String], used: &[String]) -> (Vec<String>, Vec<String>)
  → (used ∖ declared, declared ∖ used)        两侧各自去重 + 字典序
api_buckets_by_kind(declared_apis, declared_types, used_apis, used_types) -> KindBuckets
  → 两种类各调一次 api_buckets，装成「值未声明 / 类型未声明 / apis 未用 / types 未用」四桶
```

- **输入口径**：`declared_apis` / `declared_types` = 关系的两张清单；`used_apis` / `used_types` = 该元素对的**消费侧种类事实**（`edge_used_for` 单点：逐 edge 的 `type_names` + `reexport` + 伴生名映射，值优先聚合）。比对 SHALL **逐字符**（MUST NOT 大小写折叠、MUST NOT 驼峰归一）。
- **值 / 类型是消费侧种类**：TS 读逐名 `type` 标记（`import type` / specifier `type` / `export type`）；Rust 的导入名出现在**值命名空间**（表达式路径首段 `f()` / `C::assoc()` / `C::CONST` / `E::Variant`、tuple / unit 构造器；含宏调用实参内按表达式重解析的路径，模式宏只取首参表达式）即值依赖，否则类型依赖。**提供方 symbol 类别不参与**：公共 class 可进任一清单，`x-class` / `x-function` 不再是 `apis` 的独占者。
- **伴生名映射（`<C>Protocol` / `<C>Constructor` / `<F>` → 声明名，单点）**：种类在归一**之前**判定——`<F>` 是类型；`pub use` / `export` 的伴生类型名仍是类型，普通重导出按值（Rust 临时约定）。`.i.*` 生成文件不产 import 事实（scan 排除其作为源文）；消费方 import `.i` 的事实保留，`to` 归属由 generated 索引命中元素。
- **严格匹配**：`used_apis ∖ declared_apis` 与 `used_types ∖ declared_types` **各**产一条 `undeclaredApi`（文案点名「值依赖 / 类型依赖」与清单）；`declared_apis ∖ used_apis` 与 `declared_types ∖ used_types` **各**产一条 `unusedDeclaration`（文案点名「apis 中 / types 中」）。种类错位（类型名写进 `apis`）会同时产「apis 未用」与「类型未声明」两条——这是严格匹配的预期代价，MUST NOT 用并集求差掩盖。
- **值优先**：同一名字在任一事实里被值使用 ⇒ 归 `apis`，从 `types` 移除；关系清单是二选一（跨清单同名解析期已拒收）。
- **名字不可枚举**：`use foo::*` / `import * as` / `export *` 产零名事实并标 `name_blind`；该元素对**抑制** `declared ∖ used` 两桶，并产一条 `globImport` warning（导引改写具名 import），MUST NOT 把目标全部导出名当作 used 制造假阳。
- **零噪声边界**：关系省略 `apis` 与 `types` ⇒ 零新增条目；至少一张清单非空但该元素对零事实 ⇒ 只有 `declared ∖ used`。
- **`used` 是 under-approx（已知上限四条）**：① Rust 宏**体展开**生成的值引用不可见（宏调用实参里的表达式路径已按表达式重解析，非求值宏与模式位不计）；② 内联限定路径（未写 `use`）不产名；③ 观察根无 workspace 清单时 Rust 事实为零；④ 名字不可枚举的 import 不逐名对账（`globImport` 单列）。四条只影响「看得见多少」，MUST NOT 被读成「依赖不存在」。
- **`declared ∖ used` 的文案 SHALL 并列两种成因**（「可能已不再依赖」/「名字写错或该依赖以宏展开 / 内联限定路径等扫描看不见的形态存在」），MUST NOT 只写「没用」；档位仍按元素是否有代码派生（有代码 ⇒ `errors`，降级 ⇒ `warnings`）。
- **不缓存、不落盘、不进报告字段**：本函数是纯计算；`used` 的取样成本由消费面自负（`archi_trace(edge)` 按需、drift 面复用既有一次扫描），MUST NOT 引入跨调用缓存。

#### Scenario: 求差逐例

- **WHEN** 依次以 `(declared, used)` = `([] , [])` / `(["A","B"], ["A","B"])` / `(["A","B"], ["A"])` / `(["A"], ["A","B"])` / `(["B","A","A"], ["B","A"])` 调用 `api_buckets`
- **THEN** 依次得 `([] , [])` / `([] , [])` / `([] , ["B"])` / `(["B"], [])` / `([] , [])`；输出两侧恒字典序、重复项恒合并

#### Scenario: 两消费面同源

- **WHEN** 对同一 `(root, from, to)` 分别经 `drift::check` 的对账与 agent 工具 `archi_trace(action = "edge")` 取两桶
- **THEN** 两侧的逐名种类事实与四个严格桶逐名相同；源码审查显示两处都只调 `edge_used_for` 与 `api_buckets_by_kind`，无第二份 `contains` / 集合差实现；`archi_relation` 命令与 `relation_detail` 在命令面 / 出口面零命中（`edge_facts` 保留并供 `archi_trace(edge)` 消费）；`api/naming.rs` 与 `drift/mod.rs` 的「两消费面」措辞改 `edge_facts`

#### Scenario: 种类严格匹配（值 / 类型各进各桶）

- **WHEN** 某关系写 `apis = ["A"]`、`types = ["T"]`，代码对 `A` 与 `B` 做值 import、对 `T` 做 `import type`
- **THEN** 产出恰一条 `undeclaredApi`（值依赖，点名 `B`）且零 `unusedDeclaration`；`T` 不落未声明桶。把 `T` 改成普通值 import ⇒ 同时产「值依赖 `T` 未在 apis 声明」与「types 中 `T` 未用」两条

#### Scenario: 名字不可枚举产 globImport 并抑制声明没用

- **WHEN** 关系写 `apis = ["A", "B"]`，代码用 `import * as ns from '…'`（或 Rust `use …::*`）
- **THEN** 产出恰一条 `globImport` warning（`warnings[]`、P2），该元素对零 `unusedDeclaration`；把 `import * as` 改成具名 import 后本 finding 消失、按具名事实严格对账

#### Scenario: 两清单皆省略零噪声

- **WHEN** 模型所有关系的 `apis` 与 `types` 均省略，跑一次全量检查
- **THEN** `errors` / `warnings` 与不加本能力时逐字段相同（零 `undeclaredApi`、零 `unusedDeclaration`、零 `globImport`）

#### Scenario: 事实面为零时声明没用落降级档且文案并列两种成因

- **WHEN** 某后端关系写了 `apis = ["SystemCommand"]`，而观察根无 workspace 清单（Rust 事实面为零）
- **THEN** 报告产出恰一条 `unusedDeclaration`（`warnings[]`，P3 降级档；`status` / `passed` 不被它阻断）；其 `message` 同时含「可能已不再依赖」与「名字写错或扫描看不见」两种可能，MUST NOT 只写「没用」

## Module Contract

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/drift/mod.rs`（`Backend.Core.Archi`） | 对账判定单点（语义零改动） | `api_buckets` / `api_buckets_by_kind` / `edge_used_for` 的签名与语义逐字不变；仅「两消费面」doc 措辞改「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；判据词汇（`ArchiDriftKind` 十值 / `ArchiApiFindingKind` 十一值）与 `severity` 零改动 |
| `crates/core/archi/src/relation.rs`（`Backend.Core.Archi`） | 求差第二消费面收窄 | `relation_detail` 删除；`edge_facts` 保留（`archi_trace(edge)` 消费，仍调 `api_buckets_by_kind`，零第二份实现）；`relation.rs` 头只余 `edge_facts` |
| `crates/core/archi/src/api/naming.rs`（`Backend.Core.Archi`） | 同措辞改口 | 「两消费面：漂移对账与 relation_detail」→ 「两消费面：漂移对账与 `archi_trace(edge)` 的 `edge_facts`」 |
