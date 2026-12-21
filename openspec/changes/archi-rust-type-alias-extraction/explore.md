# 架构扫描 Rust 代码：识别 type 别名 · 草稿形状 · throw 错误通道

workflow_type: requirement

> 状态：**方案已定稿**（多轮裁决完毕，实施前单一参考）。组织：背景 → 地形 → 已决裁决 → 四块定稿（A / B / D2 / T）→ 实施顺序 → 未决 → 作废存档。

---

## 1. 问题与背景

### 1.1 缺口：`syn::Item::Type` 被静默丢弃

`archi::api::extract::rust::walk_items` 的 `syn::Item` 分派只认 Struct / Trait / Enum / Fn / Impl / Mod；`pub type X = …;` 落在 `_ => {}`。TS 抽取面已识别 `export type X = …`，Rust 面缺这一档。

```
                         api/extract/rust.rs :: walk_items
 ┌──────────────────────────────┬───────────────────────────────────────────┐
 │ syn::Item 变体               │ 产出                                       │
 ├──────────────────────────────┼───────────────────────────────────────────┤
 │ Item::Struct  (pub)          │ ApiSymbolKind::Type   face=Both   ✅       │
 │ Item::Trait   (pub)          │ ApiSymbolKind::Trait  face=Type   ✅       │
 │ Item::Enum    (pub)          │ ApiSymbolKind::Enum   face=Both   ✅       │
 │ Item::Fn      (pub)          │ ApiSymbolKind::Function face=Value ✅      │
 │ Item::Impl                    │ 方法 → Function (owner=self 类型)  ✅       │
 │ Item::Mod                     │ 递归 / 内联 / #[path]              ✅       │
 │ Item::Type    (pub type X=…) │ ❌ `_ => {}` 静默丢弃（本次 A 修复）        │
 │ Item::Union   (pub union)    │ ❌ 丢弃（全仓零实例，本次不动）             │
 │ Item::Const / Static         │ ❌ 丢弃（值面，不在线）                     │
 │ TraitItem::Type / ImplItem::Type │ ❌ 丢弃（关联类型，本次不动）           │
 └──────────────────────────────┴───────────────────────────────────────────┘
```

`extract_file` 与 `extract_crate` 共用同一个 `walk_items`，一处分支两头生效。

### 1.2 四块工作

| 代号 | 内容 |
|---|---|
| **A** | Rust `pub type` 抽取（`Item::Type` 臂 + `push_type` 加 face 形参 + `mark_declared_pub`） |
| **B** | `schema_draft`（bootstrap 草稿）过滤「伴生名」——守住「草稿可直接过写闸」 |
| **D2** | bootstrap 草稿里类型条目的形状投影（复用 `returns` 存 alias RHS） |
| **T** | 错误通道从**值位信封 outcome** 升到**函数级键 `throw`（带类型）**；同批退 outcome、删 `ApiType::Outcome` |

---

## 2. 地形（动手前先看）

### 2.1 抽取 → 判据汇合

```
 api/extract/rust.rs ─┐
 api/extract/ts.rs  ──┴─► Vec<ApiSymbol> ─► api/check.rs
                                             ├─ apiMissing    : $defs/$ops − 导出集（kind+name）
                                             └─ apiUndeclared : External ∧ kind≠Function ∧ !type_only
                                                                 − ( $defs 键 ∪ 伴生名豁免 )
 伴生名豁免 = <C>Protocol / <C>Constructor / 函数类型别名 <F>（naming::function_alias）
```

`apiUndeclared` 的 `<F>` 豁免是一张**预付票**：抽取器此前看不见 `pub type <F>`，它不生效；A 落地后恰好兜住生成物别名。

### 2.2 全仓 `pub type` 的三个来源

```
 ① .i.rs 生成物 · 函数类型别名
    pub type IsIdentifier = fn(&str) -> bool;         （op_function_type）
    入口写法：#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;
    → glob 边 + declared_pub 后提升 ⇒ External
    → apiUndeclared：declared 已含 naming::function_alias(op.id) → 不新报（豁免票）
    全仓只有两处接线：core/archi/src/lib.i.rs（9 个 <F>）、infra/archi/src/lib.i.rs（FileStem）
    ——与两契约的 ops 逐一对应。其余 .i.rs 无 #[path] 接线 → 不在模块树 → 不可见

 ② 手写 · Orchestration（拆九子元素后）
    Port:  BoxTurnFuture / BoxToolFuture / BoxDiffFuture   port.rs:15/18/21
    State: NodeKey                                         state.rs:185

 ③ 手写 · Infra
    AgentRuntime: ResumeTranscript                         infra/agent/src/lib.rs:42

 ②③ 共 5 个名字都不在任何 schema 的 $defs / properties 里
 ⇒ A 落地后新冒 3 条 apiUndeclared（P2 恒 warn、不进 passed；**已裁决：接受留后，本批不修**）：
    Backend.Core.Orchestration.Port → 3 个 future 别名
    Backend.Core.Orchestration.State → NodeKey
    Backend.Infra.AgentRuntime → ResumeTranscript
```

### 2.3 错误通道的现状链（T 要替换的东西）

```
契约 JSON   "returns": {"outcome": {"$ref": "#/$defs/ResolveReport"}}
               │  (outcome = common.json 规则名 Outcome 经 protocol_key 小写派生的值位键)
               ├─ extract::schema_type        见 outcome 键 → ApiType::Outcome(inner)
               ├─ emit/rust  value_type        common_type 查表 Outcome.rust       → Result<inner, String>
               ├─ emit/ts    value_type        common_type 查表 Outcome.typescript → { ok: inner } | { err: string }
               ├─ bootstrap  json_type(Outcome) → {"x-common":{"note":"错误面"}, "outcome": inner}
               └─ extract/rust convert_type    "Result" → ApiType::Outcome(T)（E 丢弃）
```

全仓现状：179 个 op 中 90 个走 `outcome`（8 份 schema：Shell 67 / Archi 7 / Checks 7 / AgentRuntime 4 / Workflow 2 / Exec 1 / VcsRuntime 1 / Watch 1），89 个普通返回。

---

## 3. 已决裁决总表

| 编号 | 问题 | 裁决 |
|---|---|---|
| — | kind 取值 | **复用 `ApiSymbolKind::Type`**（不新增变体） |
| — | face 的给法 | **`push_type` 加 `face: SymbolFace` 形参**（4 调用点各传） |
| 3 | alias RHS 带法 | **R1 复用 `returns`**（`Item::Type` 分支写 `returns = convert_type(&item_type.ty)`） |
| 4 | 草稿里类型条目形状 | **D2 = R1 + 条目层小投影** |
| 5① | 具名类型入口顶层 | ✅ `{"x-common": {"note": "待剪枝：类型别名 → 名字"}}`，不写 `type` |
| 5② | `items` / `additionalProperties` 内 | ✅ 照旧 `$ref`，内层复用 `json_type` |
| 5③ | `Outcome` 入口顶层 | ~~曾定「忽略 Result 取第一形参」~~ → **被 T 取代**（`ApiType::Outcome` 变体已删，见 §10） |
| — | `throw` 键 | **键名 `throw`，带类型**：值是值位 schema；在 `x-function` 内层与 `returns/params/async` 同级 |
| — | `outcome` 去留 | **同批退 `outcome`**（规则批改，数据迁移由用户发布后做） |
| — | `ApiType::Outcome` | **删除变体**（11 变体 → 10） |
| Q1 | 两槽模板放哪 | **渲染器原生硬编码**（rust `Result<T, E>` / ts `{ ok: T } \| { err: E }`），不经 common.json |
| Q2 | `ApiSymbol` 新字段 | **`throw: Option<ApiType>`，进 required**（契约写法 `{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}`） |
| Q3 | 非返回位 `Result` | **`Named("Result")`**（删 `"Result"` 分支后自然落到 `_ => Named(name)`） |
| Q4 | TS `Promise<T>` | **映射到内层 T**（不是删除分支——改直取 `generic_argument(reference,0)`；async 另由 `is_async` 记） |
| Q5 | `x-constructor` 的 `throw` | **禁**（与 `returns` / `async: true` 禁项同款） |
| Q6 | TS 侧 degraded | **不记**（原 `degraded: "typescript"` 随 Outcome 规则一起消失） |
| Q7 | 归一签名短形 | **`result<T, E>`**（有 throw → `fn(params) -> result<T, E>`） |
| Q8 | 「发布→迁数据」红期 | **接受**（合入后本仓 8 份 schema 写闸红 / 语料零回归测试红 / archi 门禁 error，直到迁完） |
| Q9 | common.json 空掉后 | **保留空文件 + `parse_common` + `meta.common`**（机制原样；内容改 `{}`） |
| 未决→定 | `quote_like` 补 `Type::BareFn` | **补**（`fn(&str) -> bool` 别名显示真文本，不再 `?`；见 §4.8） |
| 未决→定 | 3 条既有 `apiUndeclared` 债（Port/State/AgentRuntime） | **a) 接受留后**（warn 档、不进 `passed`，不在本批修） |
| 未决→定 | B 的冲突裁决 | **丢类型保 op**（op 是主面，静默丢弃——草稿无注释位） |

---

## 4. A · `pub type` 抽取（定稿）

### 4.1 精确形（`api/extract/rust.rs`）

```rust
// walk_items 的 match 新增臂
syn::Item::Type(item_type) => {
    let index = push_type(
        &item_type.vis,
        &item_type.ident,
        item_type.span(),
        ApiSymbolKind::Type,
        SymbolFace::Type,           // face 由调用方给（kind 推不出来了）
        reachable,
        in_test,
        file,
        &mut collected.symbols,
    );
    if let Some(index) = index {
        mark_declared_pub(collected, index, module, &item_type.vis, in_test);   // ⚠ 必须调
    }
}
```

- `push_type` 签名第 4 位后插 `face: SymbolFace`，体内 `match kind` 的 face 映射删除
- 4 个调用点：Struct→`Both`、Trait→`Type`、Enum→`Both`、Type→`Type`
- 新臂 `returns` = `convert_type(&item_type.ty)`（R1，见 §6）；`symbols.get_mut(index)` 赋值
- ⚠ 漏 `mark_declared_pub` ⇒ 经 `pub use x::*` glob 边才出线的模块里 `pub type` 停在 CrateOnly

### 4.2 为什么必须给 push_type 加 face

`ApiSymbolKind` 是**声明形态**、`SymbolFace` 是**含义面（导出类型轴）**——两者正交（`SymbolFace` doc 原话）。`ApiSymbolKind::Type` 这一格现在同时装 struct（`Both`）与 alias（`Type`）⇒ kind→face 不再是一个函数。

- TS 侧早就分参：`push_type(name, kind, face, …)`——interface/type alias/class 三种声明同占 `kind=Type`，face 两值
- Rust 侧过去只是碰巧单射（Struct/Enum→Both、Trait→Type、Function→Value）
- alias 是 `Type` 不是 `Both`：`SymbolFace::Type` 的 doc 例子就是「`interface` / `type` / trait」；`pub type X = u8` 不能 `X(1)`、不进值空间
- 顺手记账：Rust `enum → Both` 是宽口径（`E::V` 才是值路径）；既有取值，不动
- 为什么不单开 `push_alias`：`file形参保持私有` 断言 `file: file.to_owned(),` 恰 **2** 处（push_type / function_symbol）——第三份 `ApiSymbol` 字面量直接红
- `push_type` 已有 `#[allow(clippy::too_many_arguments)]`，形参 8 → 9 零新告警

### 4.3 源码自证硬约束（改 rust.rs / mod.rs 前必看）

| 测试 | 断言 | 约束 |
|---|---|---|
| `rust_test.rs:1649 file形参保持私有` | `file: file.to_owned(),` 恰 **2** 处；`fn walk_items(` 恰 1 处；`fn function_symbol(` 恰 1 处；`walk_items` / `push_type` / `function_symbol` / `walk_modules` 的 `pub fn` 升格零命中 | 必须复用 `push_type`，**不能**单开第三份符号装配；四个内部函数保持私有 |
| `rust_test.rs:869 rust侧visibility值域三值且零unused` | `Visibility::*` 合计恰 **23**（7/6/10） | 新臂内不得写 `Visibility::` 字面量 |
| `rust_test.rs:4030 退役名在rust_rs源码面零命中` | 6 词（含注释）零命中：`upgrade_reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` / `reexported` | 新注释别写这些词 |
| `rust_test.rs:839 rust侧走ast不截行且零正则` | `syn::parse_file` 恰 4 处；零 `regex`/`Regex` | 不加解析点 |
| `mod_test.rs:4231 注记面entry退出源码自证` | `fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 | B 不得改签名 → 伴生名名单函数体内现算 |
| `mod_test.rs:4270 bootstrap与element_symbols调用点机械锚` | `extract::extract_element(` 恰 2 处（逐字实参） | 不动 |

### 4.4 自动联动（零改动，已核对）

- `extract_file` / `extract_crate` 共用 `walk_items`；`walk_modules` 跨文件也调它
- `visibility_of`（pub / pub(crate) / 私有 mod 链 / `#[cfg(test)]` 子树）
- `resolve_aliases`（`pub use x::A as B;` Name 叶原地升级 / Rename 克隆）不区分 kind
- glob 出线：`resolve_glob_reachability` 的可达闭包 + `declared_pub` 后提升（旧 `upgrade_reexported` / `collect_glob_types` 已删，勿引旧名）
- `check.rs` 的 `is_type_symbol`（Type|Trait|Enum）与 `undeclared` 的 `<F>` 豁免票

### 4.5 落地后外部读数（逐元素核过）

- 10 个生成别名（Archi 9 + ArchiRuntime 1 `FileStem`）与各自 schema 的 `$defs`/`properties` **零交集** → 无 `apiMissing` 变化；别名 == `function_alias(op.id)` → 豁免全额吸收 → 零新报
- 3 条新 `apiUndeclared`（warn）：Port 3 个 future 别名 / State 的 NodeKey / AgentRuntime 的 ResumeTranscript（见 §2.2）——**已裁决接受留后**（不补 schema、不加 ignore）
- 未接线的 `.i.rs`（`src-tauri/src/lib.i.rs`、`infra/agent/src/lib.i.rs`、Orchestration 九子元素）不在模块树 → 无影响

### 4.6 测试（`api/extract/rust_test.rs` 新增）

1. 顶层 `pub type X = u8;` → `kind=Type`、`face=SymbolFace::Type`、`External`、`line` 指向声明行
2. `pub(crate) type` → CrateOnly；私有 → 不入集
3. `#[cfg(test)] mod tests { pub type T = u8; }` → TestOnly
4. 文件子模块 `mod inner;` 内 `pub type` → External（私有 mod 对照 CrateOnly）
5. `extract_crate` + `pub use inner::Alias;`（Name 叶升级）→ External
6. `pub use inner::Alias as B;`（Rename 克隆）→ 两条在案
7. glob 后提升：`#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;` 里 `pub type IsIdentifier = fn(&str) -> bool;` → External（仿 L1005 夹具）
8. 既有 `extract_file四类声明抽取` 不动，另起第五类用例

### 4.7 文档 / 契约同步（A 必带；0.8.3 → 0.8.4）

| 落点 | 改法 |
|---|---|
| `api/extract/rust.rs:11` 抽取面段 | 补 `pub type → 类型（face = Type）` |
| `api/extract/mod.rs:52` `ApiSymbolKind::Type` doc | 「类型（`struct` / `interface` / `class`）」补 type alias |
| `api/extract/mod.rs:175-177` `SymbolFace` doc | Rust 判定句补「type 别名 `Type`」 |
| `openspec/specs/desktop-archi-api/spec.md:1325` | rust.rs 职责行补 `type` |
| `openspec/specs/desktop-archi-api/spec.md:1763` | face 表行补「type 别名 `Type`」 |
| `Archi.schema.json` `$defs.ApiSymbolKind` / `SymbolFace` | description 与源码 doc 同文（schema 里 `、 struct` 带空格，照抄现文只增补） |
| 生成物 `lib.i.rs` | 经 `archi_api generate` 重刷（勿手改） |
| `packages/desktop/package.json` | patch +1 |

### 4.8 `quote_like` 补 `Type::BareFn`（已裁决：补）

```rust
// api/extract/rust.rs :: quote_like 新增臂（其余臂不变）
syn::Type::BareFn(bare) => {
    let inputs = bare
        .inputs
        .iter()
        .map(|arg| quote_like(&arg.ty))
        .collect::<Vec<String>>()
        .join(", ");
    let output = match &bare.output {
        syn::ReturnType::Default => String::new(),
        syn::ReturnType::Type(_, ty) => format!(" -> {}", quote_like(ty)),
    };
    format!("fn({inputs}){output}")
}
```

- `convert_type` 不动：`Type::BareFn` 仍落 `_ => ApiType::Unknown(quote_like(ty))`，只是原文从 `?` 变 `fn(&str) -> bool`
- 效果：`pub type IsIdentifier = fn(&str) -> bool;` → `Unknown("fn(&str) -> bool")` → 草稿 `entry_type(Unknown)` 走 `json_type` → `{"x-common":{"note":"待剪枝：fn(&str) -> bool"}}`（真签名可见）
- 不破既有测试：`extract_file无法归类类型留痕` 对 `f_never(input: fn())` 只断言 `Unknown(raw)` 且 `raw` 非空（`"?"` 无断言，全仓唯一出现处是 `rust.rs:1661` 的兜底臂）→ 变 `"fn()"` 仍过
- 新增测试：`fn(&str) -> bool` → `Unknown("fn(&str) -> bool")`；`fn()` → `Unknown("fn()")`；嵌套 `fn(&str) -> Option<u8>` → `Unknown("fn(&str) -> Option")`（`quote_like` 只认 Path/Reference/Tuple/Slice/BareFn，深一层 `Option<u8>` 的实参不求值——近似留痕，如实断言）

---

## 5. B · bootstrap 草稿过滤伴生名（定稿）

### 5.1 故障重放（A 落地后立刻成立）

```
entry:  crates/core/archi/src/lib.rs
        #[path = "lib.i.rs"] mod api_gen;  pub use api_gen::*;
lib.i.rs: pub type IsIdentifier = fn(&str) -> bool;   ← A 后进 symbols（External）
手写:     pub fn is_identifier(token: &str) -> bool    ← 进 symbols（Function）

bootstrap(Backend.Core.Archi) → schema_draft:
  $defs.IsIdentifier      = {"type":"object","description":""}
  properties.IsIdentifier = {"$ref":"#/$defs/IsIdentifier"}
→ validate_schema(草稿) → verify_companions：伴生名 IsIdentifier 与声明名重名 ⇒ Contract
⇒ 破坏「草稿 MUST 直接过写闸」（mod_test :: 双草稿可直接落盘）
```

### 5.2 精确形（`api/mod.rs :: schema_draft`）

```rust
// 两个 loop 之前：
let companions: BTreeSet<String> = symbols.iter()
    .filter(|s| s.owner.is_none()
        && s.kind == ApiSymbolKind::Function
        && !contract::is_constructor(&s.name))
    .map(|s| naming::function_alias(&s.name))
    .collect();
// 第二 loop（非 Function → $defs + properties.$ref 镜像）加：
//   .filter(|s| !companions.contains(&s.name))
```

### 5.3 法理

- 用 `naming::function_alias`（与写闸同源，不手写 pascal）
- **丢类型保 op（已裁决）**：生成物里 `pub type Run = fn(…)` 与 `pub struct Run` 同模块会 E0428；写闸禁同声明 → 只能留一个，op 是主面。反向（放宽 verify_companions）= 生成不可编译产物
- **不能按 `ends_with(".i.rs")` 一刀切**：`.i.rs` 里有正牌 `$defs` 的 struct/enum，草稿要收
- **不能按 `ends_with("Protocol")` 猜**：本仓有正牌 `CatalogProtocol` / `AgentProviderProtocol`
- `<C>Protocol` / `<C>Constructor` 本批不用滤：草稿从不产 `x-class`，`verify_companions` 不会对这两族报错
- 残余既有洞（不在本批）：两 op 的 PascalCase 相撞；`pub fn foo()` 与 `pub struct foo` 同名导致 draft 重复 properties 键

### 5.4 测试（`api/mod_test.rs`）

- 临时元素 entry `#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;` + `pub fn is_identifier() -> bool`，同级 `lib.i.rs` 写 `pub type IsIdentifier = fn() -> bool;` → 草稿无 `IsIdentifier`、`validate_schema(草稿)` 通过
- 同元素真类型 `pub struct Config;` → 仍在 `$defs`
- 反例：`pub fn walk_run` + `pub struct WalkRun` → 草稿只留 op，照样过写闸

---

## 6. D2 · bootstrap 草稿的类型条目形状（定稿）

### 6.1 写闸允许的条目形态（named-array 之后）

- 条目层 `type` 值域：`object|string|integer|number|boolean|array`（缺省合法）
- 条目层允许集：16 结构键（含 `items` / `additionalProperties`）+ 5 注记键（`description`/`$comment`/`title`/`examples`/`x-common`）
- `array` 必配 `items`；对象型 `additionalProperties` 必配 `type:object`；`properties` ∧ `additionalProperties` 互斥
- **`$defs.<n>` 顶层本地 `$ref` 判死**（B1「本地别名无落点」）
- 仅注记条目 `{"x-common":{"note":"…"}}` 合法（正例 `verify_defs零标记与仅note`）
- `verify_mirror`：`properties.<n>.$ref` 必须同名指 `$defs.<n>`（草稿镜像不动）
- 值位 `$ref`（items 内）合法且**不查存在性**（`walk_refs` 只判形态）

### 6.2 alias 识别与分派

识别：`kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 算缺省 → 原模板）。
TS interface/type alias 的 returns 是 `Unknown("")` → 不入投影；Rust struct/enum 是 `Both`、trait 是 `Trait` → 不入；`pub type X = ();` 与缺省撞 → 退回原模板（平凡别名可忽略）。

```rust
fn entry_type(ty: &ApiType) -> String {   // 条目层投影（新私有函数）
    Str | OwnedString => "{\"type\": \"string\"}",
    Int               => "{\"type\": \"integer\"}",
    Float             => "{\"type\": \"number\"}",
    Bool              => "{\"type\": \"boolean\"}",
    List(inner)       => {"type":"array","items": json_type(inner)},        // 进值位 → 复用 json_type
    Map(inner)        => {"type":"object","additionalProperties": json_type(inner)},
    Optional(inner)   => entry_type(inner),                                  // 折平
    Named(name)       => {"x-common":{"note":"待剪枝：类型别名 → {name}"}},
    Unknown(raw)      => json_type(ty),                                      // 既有「待剪枝：raw」
    // Outcome 臂：随 T 删除变体一起消失（见 §10）
}
```

> T 之后 `Result<…>` 不再产新的 `Outcome`——别名 `pub type X = Result<u32, String>;` 的 RHS 经 `convert_type` 落到 `Named("Result")` → 走 Named → note「待剪枝：类型别名 → Result」。

### 6.3 真样本

| alias | `convert_type` | 草稿 `$defs.<name>` |
|---|---|---|
| `pub type Count = u32;`（假想） | `Int` | `{"type":"integer"}`（emit → newtype） |
| `pub type Names = Vec<String>;` | `List(OwnedString)` | `{"type":"array","items":{"type":"string"}}` |
| `pub type Labels = BTreeMap<String, u8>;` | `Map(Int)` | `{"type":"object","additionalProperties":{"type":"integer"}}` |
| `pub type Wrap = Vec<Mode>;` | `List(Named("Mode"))` | `{"type":"array","items":{"$ref":"#/$defs/Mode"}}` |
| `NodeKey = (String, u32, ChangeStepKind, u32)` | `Unknown("(String, u32, …)")` | `{"x-common":{"note":"待剪枝：(String, u32, …)"}}` |
| `BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture = Pin<Box<dyn Future<…>>>` | `Named("Pin")` | `{"x-common":{"note":"待剪枝：类型别名 → Pin"}}` |
| `ResumeTranscript = Arc<dyn Fn…>` | `Named("Arc")` | `{"x-common":{"note":"待剪枝：类型别名 → Arc"}}` |
| `IsIdentifier = fn(&str) -> bool` | `Unknown("fn(&str) -> bool")`（§4.8 补 BareFn） | 被 B 伴生名过滤踢出 Archi 草稿；若非伴生别名则显 `{"x-common":{"note":"待剪枝：fn(&str) -> bool"}}` |

下游：note-only 条目写闸过（E 无 type 合法 → G1 x-common 注记放行）；`.i.rs` → `pub struct X;`，`.i.ts` → `export interface X {}`；`def_shape` 归 `"object"` 桶。

### 6.4 文档同步（D2 追加）

- `schema_draft` doc 补「类型条目走条目层小投影」一句
- T 之后 `returns` 的 doc（`extract/mod.rs:224` + Archi.schema.json 同文）改口径：`returns` 兼作 alias RHS / 函数返回（已拆 throw）

---

## 7. T · throw 错误通道（定稿）

### 7.1 形状

```json
"x-function": {
  "params": [ ... ],
  "returns": { "$ref": "#/$defs/ResolveReport" },
  "throw":   { "type": "string" }
}
```

- `throw` 在 `x-function` 内层自由形状里（spec L135：MUST NOT 对 x-function 内层做未知键校验）→ 写闸键集不用动
- 但它是**值位根**：`visit_function_value_roots` 现只读 `params[].schema` 与 `returns`，加第三根 `throw`（R1 模块 op / R2 `$defs` 方法 / R3 构造器 / R4 静态共用同一入口，改一处全覆盖）
- 渲染：rust `Result<T, E>`（E 由 `throw` 经 `value_type`）；ts `{ ok: T } | { err: E }`；`T` 缺省 → rust `Result<(), E>` / ts `{ ok: void } | { err: E }`（void 位暂取 `void`，§9 次要待定）
- `throw` 不是 Rust 关键字（`paths.rs` 51 项表里没有）

### 7.2 影响面清单

**schema 层（`api/schema.rs`）**

- `visit_function_value_roots`：加 `throw` 值位根
- `verify_class_members`：`x-constructor` 加 `throw` 禁项（与 `returns` / `async: true` 同款，Q5）
- `protocol_value_keys()`：common.json 变空 → 动态键归零（函数保留返回空；`outcome` 键从此非法）
- `verify_value_positions` 注释 / spec「只有 params[].schema 与 returns 是值位根」措辞

**common.json / 模板**

- 内容改 `{}`（保留文件 + `parse_common` + `meta.common`，Q9）→ `common_digest` 变 → **35 份含 `common.json@sha256:` 头注释的文件全变**（25 `.i.rs` + 12 `.golden`）→ 重生成
- `common_type`（rust/ts）遍历空表恒 `None`（保留函数，空转）
- 模板从 common.json **搬进渲染器**（Q1，原生硬编码 `Result<T, E>` / `{ ok: T } | { err: E }`）

**抽取层（`api/extract/`）**

- 删 `ApiType::Outcome`：枚举 + `render()` 的 `result<…>` 臂 + `schema_type` 的 `outcome` 分支 + 引用（产品 5 + 测试 14）
- `rust.rs convert_type` 删 `"Result"` 分支 → 非返回位天然 `Named("Result")`（Q3）
- **返回位拆分**：`function_symbol_with` 的 `sig.output` 处，外层 `Result<A, B>` → `returns = convert_type(A)`、`throw = Some(convert_type(B))`（B 缺失的边界实施时定，现网无此形态）
- `ApiSymbol` 加 `throw: Option<ApiType>`（Q2）：手写 struct 一处 + 契约 `$defs.ApiSymbol`（properties + required，写法照 `PairFacts.declared` 的 `anyOf [$ref, null]`）+ 重生成 `lib.i.rs` + 所有 `ApiSymbol { … }` 字面量补字段（编译器指路）
- `ts.rs convert_type`：`"Promise"` 分支**改成直取 `generic_argument(reference, 0)`**（Q4）
- `schema_type` 删 outcome 分支；`signature_of` 读 `throw`；`normalize_signature` 看 `symbol.throw`；短形 `result<T, E>`（Q7）
- `api/mod.rs json_type`：删 `Outcome` 臂；`draft_function` 见 `symbol.throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）

**渲染层（`api/emit/`）**

- rust 三处：`op_function_type`（`pub type <F>` 与见证）、`method_signature`（方法 / x-static）、`function_pointer`
- ts 两处：`return_text`；`function_type`（原「整签名包装」读函数对象 `outcome` 键 → 换读 `throw`）
- 改写测试 `渲染器产品面零硬编码映射串`（rust/ts 各一份，模板搬进渲染器后断言随之改）

**契约 / 规格 / 生成物**

- `Archi.schema.json`：`$defs.ApiType.oneOf` 删 `Outcome`；`$defs.ApiSymbol` 加 `throw`；`$defs.CommonRule.description` 提 Outcome 的句子
- `openspec/specs/desktop-archi-api/spec.md`：L140 / 617 / 964 / 997 / 1052-1053 等 7 处
- 25 `.i.rs` + 12 `.golden` 重生成

### 7.3 红期（Q8 已接受）

- 退 `outcome` + common.json 变空 → 本仓 8 份 schema（90 处 outcome）**立刻过不了写闸**：
  - `schema_test.rs:3370 validate_schema存量语料零回归`（遍历 25 份 schema）→ 红
  - `archi check`：`load_contracts` → `ApiError::Contract` → `CheckError::Config` → 门禁 error 档
- 用户发布后自行迁 90 处数据（`returns: {"outcome": X}` → `returns: X, "throw": <E schema>`；74 处 `returns` 上挂的 `x-common: {"note":"错误面：…"}` 要挪位/去留——迁移时处理）

### 7.4 需改写的测试

`parse_common解析资产为协议名到语言槽位`（无 Outcome 规则）、`资产键为协议名字而非小写承载键`、`meta携带映射表且与解析点同源`（`!meta.common.is_empty()` → 不再成立）、`bootstrap的outcome草稿原样过写闸`、`bootstrap草稿值位三种形态`、`render值声明不套整签名包装`、`common_type按表展开且随表变化`、`common_type空表回落普通分派`、ts `Promise<string> → Outcome(Str)` 两处、`渲染器产品面零硬编码映射串` ×2

---

## 8. 实施顺序建议

1. **批 1 · A + B**（互相独立、可先落）：`Item::Type` 臂 + `push_type` 加 face + `mark_declared_pub` + `quote_like` 补 BareFn（§4.8）+ 文档同步 + B 的伴生名过滤 + 测试。读数（+3 warn，已接受）预期内
2. **批 2 · D2**：`entry_type` 条目层投影 + `schema_draft` 分派 + 测试
3. **批 3 · T**（大）：删 `Outcome` / 加 `throw` / common.json 空 / 两槽模板入渲染器 / 契约与规格 / 重生成
   - 批 3 之后进入红期，直到用户迁完 90 处数据
4. 注：批 1–2 在 T 之前落地时要避开 `Outcome` 相关分支（D2 的 `Outcome` 臂直接不写，等 T 删变体）

每批验收：`cargo test -p archi api::extract::rust_test` / `api::mod_test` / `api::check_test` / `--test golden_test`；改契约后 `archi_api generate` 重刷生成物；`package.json` patch +1

---

## 9. 未决与盲区（记账）

| 项 | 现状 | 说明 |
|---|---|---|
| `Item::Union` / 关联类型 `TraitItem::Type` / `ImplItem::Type` | 本批不动 | 盲区 |
| 既有洞：op 间 PascalCase 相撞、fn 与 type 同名 → draft 重复 properties 键 | 不修 | 记账 |
| 空 returns + throw 的 ts `void` 位 | 暂取 `void` | `{ ok: void } \| { err: E }`；嫌别扭可改 `null` |
| TS `Promise` 与 `is_async` 重叠 | 现状：`Promise<T>` 映射内层 T（Q4），async 另记 | 两者本就并存 |

### 本批之外的已决处置（不再未决）

- **3 条既有 `apiUndeclared` 债**（Port 3 future 别名 / State NodeKey / AgentRuntime ResumeTranscript）：**接受留后**——warn 档、不进 `passed`，不在本批修（不补 schema `$defs`、不加 config ignore）
- **B 的冲突裁决**：**丢类型保 op**（静默丢弃，草稿无注释位）
- **`quote_like` 补 `Type::BareFn`**：**补**（§4.8）

---

## 10. 已作废的说法（存档，勿引）

| 旧说法 | 现状 |
|---|---|
| `upgrade_reexported` 自动覆盖手写别名 | 该函数已删（`rust_test:2438` 自证其名不复活）→ 现在 glob 边 + `declared_pub` 后提升 |
| `collect_glob_types` 入通配出线名单 | 同上已删；glob 出线按整段模块路径走可达闭包 |
| `resolve_aliases` 不区分 kind | 仍成立 |
| `upgrade_reexported` 的 `external_types` | 现在是 `propagate_owners`（`visibility == External ∧ kind != Function`） |
| D2 ③ 「忽略 Result 取第一个类型参数」/ `entry_type` 的 `Outcome` 臂 | **被 T 取代**：`ApiType::Outcome` 变体已删；`Result` 在函数返回位拆成 `returns + throw`，别名 RHS 是 `Result<…>` 时走 `Named("Result")` → note |
| 「生成物默认带 Result」提案 | 不可行：89 个普通返回 op 会 E0308；撞「映射规则唯一来源」；失「不失败」表达 |
| 「Rust 有兼容 T 与 Result 的类型定义」 | stable Rust 没有（trait 重叠 / nightly / 精确 fn 指针相等） |
| 「`outcome` 显式选入是最终形态」 | 被 T 取代：改函数级 `throw`（带类型） |

---

## 附 · 关键代码位置速查

| 位置 | 内容 |
|---|---|
| `crates/core/archi/src/api/extract/rust.rs` `walk_items` / `push_type` / `function_symbol_with` / `convert_type` | A / T 落点 |
| `api/extract/mod.rs` `ApiSymbolKind` (L52) / `SymbolFace` (L175) / `ApiSymbol` (L210) / `schema_type` / `signature_of` / `normalize_signature` | T 落点 |
| `api/extract/ts.rs` `convert_type`（Promise 分支） | Q4 |
| `api/mod.rs` `schema_draft` (L641) / `draft_function` (L693) / `json_type` (L725) / `naming::function_alias` | B / D2 / T |
| `api/schema.rs` `verify_defs` / `visit_value` (L1034) / `visit_function_value_roots` / `verify_class_members` / `protocol_value_keys` (L633) | 写闸 |
| `api/check.rs` `is_type_symbol` / `undeclared` `<F>` 豁免 | A 读数 |
| `api/contract.rs` `is_constructor` / `verify` | 契约 |
| `api/common.json` | T 置 `{}` |
| `api/emit/rust.rs` `op_function_type` (L998) / `method_signature` / `function_pointer` / `value_type` / `common_type` | 渲染 |
| `api/emit/ts.rs` `return_text` (L485) / `function_type` (L441) / `value_type` | 渲染 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 契约（ApiSymbolKind / SymbolFace / ApiType / ApiSymbol / CommonRule） |
| `openspec/specs/desktop-archi-api/spec.md` | 规格（1325 / 1763 / 140 / 617 / 964 / 997 / 1052-1053） |
