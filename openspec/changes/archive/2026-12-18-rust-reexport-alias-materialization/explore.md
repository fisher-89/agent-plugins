# Rust 取数器 reexport 别名物化 + op reexport 契约词汇：方案定稿
workflow_type: requirement

> 来源：会话 ses-13-1797409392428 延续。原稿经多轮拍板后整篇重排，只留定案与现行证据；
> 被否决的选项与过程数据见 §11「历史取舍」。D2（Name 叶路径解析）单独成文：
> `.dev-team/explores/rust-extractor-name-leaf-path-resolution.md`。

## 0. 摘要

**目标**：让「模块 entry / 上级模块」可以**设计 reexport**——声明点保留自然名，对外名由
入口文件设计（同名消歧是第一个用武之地）。不是修一个 bug，是补齐「对外名可由父设计」的
表达能力，顺带回收 Orchestration 的契约债。

**三块定案，谁管什么**：

| 层 | 改什么 | 一句话 |
|---|---|---|
| 取数器（Rust） | `api/extract/rust.rs` | `walk_modules` 线程建模块路径表；`pub use a::f as g;` 物化成同名符号（Rename 叶）；全 kind；清 inline mod 双递归 |
| 契约词汇 | `api/schema.rs` / `contract.rs` / `check.rs` 等 12 处 | `properties.<别名>` 允许 `$ref` 指向同 crate 子元素 schema 的 op：`./Orchestration/Ask.schema.json#/properties/validate`（op reexport）；构造器名别名写闸拒 |
| 生成物 + 知识面 | `api/emit/{rust,ts}.rs`、`archi-knowledge.md`、`remedies` | `.i.rs` 用 `pub type AskValidate = crate::ask::Validate;`；`.i.ts` 用 `export type { Validate as AskValidate } from …`；知识面补 reexport 形态 |
| 接口面展示（§12） | `dto.rs` `interface_asset`、`api-panel.tsx`、`api-item-drawer.tsx`、`interface-detail.ts` | op reexport 进 `ops` 组；抽屉顺 `$ref` 读子 schema 显示签名；`reexportedAs` 一跳别名（只扫父链）——0 引用不是错，点 alias 多查一个节点 |

**判据零改动**：`apiMissing` / `apiUndeclared` / `apiRelationMismatch` 语义不动（都只读 name）。
**新增的 warn 接受**：`DiagnosticKind`、`Report`（Archi，D3 全 kind 物化）、`BootstrapProject`
（Workflow，D1 模块级采集）——不改架构模型、不改导出代码，release 后检出再议。

---

## 1. 背景与目标

### 1.1 命名冲突在哪

不是 Rust 代码冲突（`ask::validate` 与 `finish::validate` 两条路径各自合法），而是
**契约 `properties` 的平铺键空间** 与 **Rust 层级模块命名空间** 的接口冲突：

```
Rust 命名空间（层级，天然不冲突）      契约 properties（平铺，必须唯一）
  orchestration::ask::validate   ──┐
  orchestration::finish::validate ─┴─▶ 只能容一个键 "validate"  ✘
                                        重导出点改名 → "ask_validate" / "finish_validate" ✔
```

`core/orchestration/src/lib.rs:18-19` 的现存注释是实证：因为三个名字同名，ask 的
`description` / `parameters` / `validate` 不进根再导出（消费方只能走 `ask::` 路径）；
finish 的三个裸名占了根。

### 1.2 三种消歧位置，只有第二种是「设计 reexport」

| 做法 | 写法 | 取数器现状 | 模块内自然名 |
|---|---|---|---|
| 定义点改名 | `ask.rs` 里 `pub fn ask_validate` → 根 `pub use ask::ask_validate;` | 已认（Name 叶升级） | 消失 |
| **重导出点改名** | `ask.rs` 仍 `pub fn validate` → 根 `pub use ask::validate as ask_validate;` | **需物化 + 路径解析** | 保留 |
| 根转发函数 | `lib.rs` 写 `pub fn ask_validate(…){ ask::validate(…) }` | 已认 | 保留（但名字双处，违反 ask.rs「唯一落点」的模块 doc） |

拍板：**第二种**。

### 1.3 「谁能设计 reexport」能力矩阵（Rust，改造前）

| 层 | 写法 | 今天识别？ | 缺什么 |
|---|---|---|---|
| crate 根同名 | `pub use ask::AskQuestion;` | ✔ Name 叶 → 同名符号升 External | — |
| crate 根别名 | `pub use ask::validate as ask_validate;` | ✘ Rename 叶只记别名，无物化 | 物化 + use 路径解析 |
| 模块 entry 的 reexport | `ask/mod.rs`：`pub use inner::validate as x;` | ✘ `collect_reexports` 只扫 lib.rs | 采集下沉 + 可达性传播（External / CrateOnly） |
| 父元素 re-export 子元素 | 父 entry `pub use child_elem::X;` | ✘ `nested_boundaries` 整棵跳过；跨元素目标不解析 | 边界模块名字表只读登记（见 §4.6） |
| crate 根 glob | `pub use ask::*;` | ✔ 通配前缀（只限直接子模块） | — |

### 1.4 原始债：config.json 三条 ignore

`.dev-team/architecture/config.json` 有三条 `apiRelationMismatch` 豁免（0.7.93 删名 → 0.7.95 恢复
并记债），都指向 Orchestration：

```
① AgentRuntime  → Orchestration : apis 有 ask / finish ; types 有 BoxTurnFuture
② ArchiRuntime  → Orchestration : apis 有 MAX_REPORT_CHARS ; types 有 BoxToolFuture
③ ChecksRuntime → Orchestration : types 有 BoxToolFuture
```

要拆完三条，能力轴只有第一条（as 别名）本轮覆盖；其余两条见 §10。

---

## 2. 现状证据链（逐条核过）

| 论断 | 位置 | 核对 |
|---|---|---|
| `apiMissing` 只按 name 判「契约 op 在代码导出集里有没有同名 Function」 | `api/check.rs:289` `missing_contracts`；`code_ident` 只做 Rust 关键字 `r#` 归一（`check.rs:503`） | ✔ |
| Rust 符号来自 `walk_items`：struct/trait/enum/fn/impl/mod，**无 `Item::Use`、也无 `Item::Type`** | `api/extract/rust.rs:487` 六臂 | ✔（`Item::Type` 见 §10） |
| crate 根 `pub use` 走 `collect_reexports` → `upgrade_reexported`，只把**已有同名**符号升 `External` | `extract/rust.rs:404` / `:463`；`flatten_use_tree` 的 `Rename` 臂只 push 别名（`:441`），原路径丢了 | ✔ |
| `pub use ask::validate as ask_validate;` 在导出集里不存在 | 由上面两条推出 | ✔ |
| 契约面/判据面不假设声明点 | `public_surface` = `properties` 键集；`apiRelationMismatch` 只 `contains_key`（`check.rs:799`）；`verify` 只要求 ASCII 标识符（`is_identifier`） | ✔ |
| TS 侧「导出名 = 对外名」已成立 | 具名透传改名：`api/extract/mod.rs:423`（`symbol.name = export.exported`）；本文件具名导出：`api/extract/ts.rs:749` `resolve_local_export` | ✔ |
| 消费侧 import 名口径：`Rename` 记原名、别名只进 `local` | `scan/rust.rs:1001` `flatten_use_tree`，`Rename` 臂 `:1024`；测试锁死（`scan/rust_test.rs:909-940`） | ✔ |
| 生成侧 witness：有 `owner` → `super::<owner>::<op>`，无 → `super::<op>` | `api/emit/rust.rs:991` `op_witness` | ✔ |
| Orchestration 生成物未接线 | `core/orchestration/src/lib.rs` 无 `#[path] mod api_gen;`（`lib.i.rs` 在盘但不参与编译） | ✔ |
| `TOOL_NAME` 救不回来 | `ApiSymbolKind` 四值无 Const；`ExportKind` 三值（Class/Function/Type）无常量位 | ✔ |
| 根上裸 `validate` / `description` / `parameters` 无外部消费 | grep 只命中模块路径；`ask_test.rs:434` 注释把「三面不进根再导出」写成设计陈述，改名要同批改 | ✔ |
| `is_constructor` 只作用模块级 `contract.ops` | class 成员挂 `classes` 映射、不进 `ops` | ✔（§5.4） |

### 2.1 判据与事实的流向

```
                  .dev-team/architecture/models/.../<叶段>.schema.json
                  ├─ $defs 键集 ─────────────────────────────────┐
                  └─ properties 键集 = public_surface ─────────┐  │
                                                              │  │
  apiMissing（P3：有代码⇒error）                              │  │
    契约 op id ──逐字比对──▶ 代码导出集 symbols[].name         │  │
                              ▲                              │  │
  extract_element() ──────────┘                              │  │
    ├─ walk_items（声明点名）                                 │  │
    ├─ walk_modules → mod 树（file 贯穿）                     │  │
    ├─ collect_reexports（改前只扫 lib.rs）→ reexported[]     │  │
    │     └─ upgrade_reexported：只升 visibility              │  │
    └─ ✘ Rename 叶原路径丢了 → 别名无符号                     │  │
                                                              │  │
  apiRelationMismatch（P1 error）                             │  │
    relation.apis / types 的每个名字 ⊂ public_surface ─────────┼──┘
                                                              │
  undeclaredApi（P2 warn） / unusedDeclaration（P3）          │
    relation 名单  ↔  scan ImportFact 的名字（Rename→原名）────┘
```

### 2.2 TS vs Rust（同一概念，TS 已成立，Rust 落后）

```
TS  export { A as B }              → 同文件索引取回 A，symbol.name = B       ✔ B 入导出集
    export { A as B } from './x'   → 闭包具名透传，symbol.name = export.exported ✔
Rust pub use m::A as B;            → reexported += "B"（只有名字，无符号）     ✘ B 不在导出集
```

---

## 3. 定案总览

### 3.1 决策表

| # | 决定 | 内容 |
|---|---|---|
| D1 | **同意** | `walk_items` 加 `descend_inline: bool` 清 inline mod 双递归（`extract_file` → true；`extract_crate` 与 `walk_modules` 两处 → false）；钉点测试 `inner.len() == 2 → 1` |
| D2 | **移出本轮** | Name 叶也切路径解析 → 独立文档 `.dev-team/explores/rust-extractor-name-leaf-path-resolution.md`；本轮只做 **Rename 叶**物化，Name 叶维持 `upgrade_reexported` 按名 |
| D3 | **全 kind 物化** | 物化不区分 kind；接受 Archi 两条 `apiUndeclared` warn（`DiagnosticKind` / `Report`）+ Workflow 一条（`BootstrapProject`，D1 模块级采集产物）；**不改架构、不改导出代码**，release 后检出 |
| D4 | **同意** | 物化符号 `file` / `line` 取**目标定义处**（与 TS 继承成员同口径） |
| 追加 | `check.rs` `undeclared` 去重 | `Report / Report` → `Report`（`BTreeSet` 或排序后 `dedup`） |
| B1 | **允许外部 op 指针** | `properties.<别名> = { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }`（op reexport 词汇，§5） |
| B2 | **类型别名指向子模块** | `.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`；`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`（§6） |
| 知识 | 同步更新 | `archi-knowledge.md` 补 reexport 形态（体量重冻）；`check.rs` `remedies` 出路句追加；写闸新文案（§7） |

### 3.2 明确的「不做」（本轮）

- **不改判据语义**：`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / `severity` / `category_of` 零改动；
- **不改架构模型 / 契约 schema / 导出代码**（D3 的 warn 接受，不动）；
- **不做 Name 叶路径解析**（D2 独立文档）；
- **不做 `Item::Type` 抽取**（`Box*Future` 缺口，§10）；
- **不做 const 符号**（`TOOL_NAME` / `MAX_REPORT_CHARS`，§10）；
- **不改 `mount.rs` 的 `archi_contract_definition`**（六句描述有 `mount_test` 守，收益低）。

---

## 4. 第一部分：Rust 取数器（模块路径表 + Rename 叶物化）

### 4.1 为什么必须由 walk 带路，不能从文件反推

| 反推源 | 为什么不成立 |
|---|---|
| `ApiSymbol.file` | 内联 mod 与父**同文件** → 区分不了 |
| 文件名 / 文件 stem | `#[path = "lib.i.rs"] mod api_gen;` → 逻辑名 `api_gen`，文件名对不上；`mod op;` 可落 `op.rs` 或 `op/mod.rs`，逻辑名都是 `op` |

⇒ 逻辑模块路径只能沿 `mod` 的 ident 从 crate 根拼出来：**在 `walk_modules` 里顺手建表**。

### 4.2 数据结构（挂在 `Collected`）

```rust
struct Collected {
    symbols: Vec<ApiSymbol>,
    glob_types: Vec<String>,
    traits: Vec<TraitInfo>,
    impls: Vec<ImplInfo>,
    // 新增两件：
    modules: BTreeMap<String, ModuleEntry>,   // 逻辑模块路径 → 条目（crate 根 = ""）
    use_facts: Vec<UseFact>,                  // 各模块的 pub use 叶子（全部 walk 完统一解）
}

struct ModuleEntry {
    direct: Vec<usize>,     // 该模块「直接声明」的符号在 symbols 里的下标（声明序）
    reachable: bool,        // 经 pub mod 链（含通配前缀）可达
    in_test: bool,          // #[cfg(test)] 子树内
    file: String,           // 定义所在文件（内联 mod 与父同）
}

struct UseFact {
    module: String,         // 所在模块路径（"" = crate 根）
    reachable: bool,        // 该模块的可达性上下文（决定别名的 External / CrateOnly）
    in_test: bool,
    public: bool,           // use 项是否为 pub（pub(crate) 暂不收，与今天 collect_reexports 的 is_pub 一致）
    segments: Vec<String>,  // 原路径段：use a::b::validate as x → ["a","b","validate"]
    local: String,          // 对外名（Rename → 别名；Name → 原末段）
    renamed: bool,          // 是否 `as` 叶（true 才需要物化；false 维持按名升格）
}
```

下标而不是拷贝：`symbols` 只 push 不改序，`direct` 是稳定句柄；`expand_inherited` 后续
append 不影响。

### 4.3 walk_modules 线程（三形态同一个拼法）

```text
extract_crate
  ├─ walk_items(root items, descend_inline=false) → symbols[0..n]
  │     modules[""] = { direct: 0..n, reachable: true, file: entry }
  ├─ collect_use_facts(root items, module="", reachable=true)
  └─ walk_modules(items, module_path = "")
        ├─ mod a { … }  内联
        │     child = "a"；walk_items(body, descend=false) → direct_a
        │     modules["a"] = { direct_a, reachable: inner_reachable, file: 父文件 }
        │     collect_use_facts(body, "a", inner_reachable)；walk_modules(body, "a")
        │
        └─ mod op;  文件（三定位不变：op.rs | op/mod.rs | #[path="x"]）
              child = "op"（ident 名，不是文件名） → (module_file, next_dir)
              walk_items(file items, descend=false) → direct_op
              modules["op"] = { direct_op, reachable, file: module_file }
              collect_use_facts(file items, "op", inner_reachable)
              walk_modules(file items, "op")

join(parent, name) = if parent.is_empty() { name } else { format!("{parent}::{name}") }
```

要点：
- `walk_modules` 多一个形参 `module_path: &str`（它本来就有 `#[allow(clippy::too_many_arguments)]`；也可把 `directory`/`file`/`path` 合 `ModuleAnchor` 减参）。
- **三形态共用「child 路径 = 父路径 + ident」**：差别只在文件与 next_dir 从哪来。
- 内联 mod 的 `directory` 沿用父（既有行为，不扩展）。
- 通配（`wildcards`）维持现状：只从 crate 根采、只影响直接子模块（不动）。

### 4.4 事后解析（walk 全部完成后一趟）

```text
use_facts ──▶ resolve_aliases(&mut Collected)
  对每条 fact：
    1) 路径归一（Rust 2018 uniform paths）
         crate::X        → base = []
         self::X         → base = fact.module
         super::X        → base = fact.module 弹一段（多次 super 多次弹）
         前导 `::` / 裸 X → 先试 base = fact.module（本地作用域），再试 base = []（crate 根）
    2) 最长模块前缀：候选 base+segments[..k] 是 modules 的键 → 最长那段即目标模块
       余 1 段（name）→ 查 exports[(module, name)]
         exports 初值 = 各模块 direct 里 owner == None 的符号（name → 下标）
    3) 命中后：
         renamed == false → 维持旧「按名升格」（upgrade_reexported 不动）
         renamed == true  → 克隆目标符号：
             name = fact.local
             visibility = TestOnly | External | CrateOnly（见 4.5）
             file / line = 目标符号的定义处（D4）
             owner = None（模块级 use 只指向自由符号）
           追加进 symbols；登记 exports[(fact.module, local)] = 新下标
    4) 别名链（A as B → 再 as C）：多趟不动点 + visited 防环
```

解析失败（目标模块不在表里 / 目标名不在 exports）= **静默跳过**（与 TS 闭包「解析不到跳过」
同口径，零 finding、零 panic）。

### 4.5 可见性判定（物化符号）

```
in_test                      → TestOnly   （与符号同口径；apiMissing 排除 TestOnly）
public && reachable          → External
其余（私有模块里的 pub use / pub(crate) use） → CrateOnly
```

失败模式方向安全：漏解析只是「少报 / 少升」，不会假红——`apiMissing` 存在性只看
`visibility != TestOnly`（CrateOnly 也算实现），`apiUndeclared` 只数 External。

### 4.6 边界命中（子元素）与 B1 的前置

`nested_boundaries` 会把子元素的文件 / 目录当成边界：`walk_modules` 命中 `is_boundary` 即
`continue` ⇒ 该路径**不进模块表** ⇒ 指向它的别名解析失败、静默跳过。

**这意味着**：如果架构深入到子元素 `Backend.Core.Orchestration.Ask`（`ask.rs`），父
Orchestration 的 `pub use ask::validate as ask_validate;` 会**解析不到**（`ask` 不在表里）⇒
`apiMissing`（error）。要让 §5 的 `$ref: "./Orchestration/Ask.schema.json#/properties/validate"` 落地，取数器
需要一步「**边界模块名字表只读登记**」：命中边界时仍把该模块内声明的自由符号名记下来供别名
解析查（符号**不**并入父导出集）。

> 状态：这是 B1 落地到真实「父子元素」场景的前置项，列入改动清单（§4.7 第 7 条）。

### 4.7 改动清单（取数器）

**`api/extract/rust.rs`**

1. `Collected` 加 `modules` / `use_facts`（§4.2）；
2. `walk_items` 加 `descend_inline: bool`（D1）；`extract_file` → true，其余 → false；
3. `extract_crate` / `walk_modules` 线程带 `module_path`，三形态同一拼法入表；
4. `flatten_use_tree` 的 `Rename` 叶产 `UseFact { segments, local, … }`（原路径保住）；
5. 新增 `resolve_aliases(&mut Collected)`：路径归一 + 最长模块前缀 + exports 命中 + 不动点（只 Rename 叶）；
6. `upgrade_reexported` 维持按名（Name 叶），与物化并存；
7. 边界命中的模块：名字表只读登记（§4.6，B1 前置）。

**`api/check.rs`**：`undeclared` 去重。

**测试（§4.8）** + 4 条源码锚数字随动：

- `rust侧visibility值域三值且零unused`：`Visibility::External/CrateOnly/TestOnly` 合计**恰 17 处**；
- `file形参保持私有`：`file: file.to_owned(),` 恰 2 处、`fn walk_items(` 恰 1、`fn function_symbol(` 恰 1；
- `rust侧走ast不截行且零正则`：`syn::parse_file` **恰 3 处**；
- `extract_crate补两处取数面后基线不漂移`：`UseTree::Glob` 分支后 400 字节内要有 `wildcards.push`。

### 4.8 测试清单（新＋改）

1. 根别名：`mod ask; pub use ask::validate as ask_validate;` → `ask_validate` External，params/returns 与 `validate` 同（克隆）。
2. 反证：契约 op 写 `validate` 而代码只有别名 `ask_validate` ⇒ 仍 `apiMissing`（不是按名撞运）。
3. 模块 entry 别名：`pub mod ask;` + `ask.rs` 里 `mod inner; pub use inner::validate as x;` → `x` External。
4. 内联 mod 路径：`pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;` → `g` External。
5. `#[path]`：`#[path = "x.rs"] mod api_gen; pub use api_gen::foo as bar;` → `bar` External。
6. 目录 mod：`mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;` → `run_op` External。
7. 私有模块里的 `pub use … as` → CrateOnly（不得 External）。
8. 不可解析路径（`pub use ghost::f as g;`）→ 零符号、零 panic。
9. 别名链（两跳）/ `super::` / `self::` / 前导 `::`。
10. `#[cfg(test)] mod tests { pub use super::f as g; }` → `g` TestOnly（`apiMissing` 看不见）。
11. 边界命中：子树不进表 → 别名解析失败、静默跳过；**以及**边界名字表登记后能解析（§4.6）。
12. 改钉点：内联 mod 的 `inner.len() == 2` → `1`。
13. check 面：`check_test.rs` 用 `extract_element` 真实抽的 fixture 上锁「别名被声明 ⇒ 零 apiMissing」「不声明 ⇒ 一条 apiMissing」。

---

## 5. 第二部分：op reexport 契约词汇（B1）

### 5.1 形态（唯一）

```json
"ask_validate": { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }
```

- 文件部分：与现有跨元素 `$ref` 同一规则——`<相对前缀><叶段>.schema.json` 逐字等于
  `ref_relative(本元素, 目标元素)`（`verify_ref_prefix` 遍历全部 `$ref`，**自动覆盖**）。
- fragment 固定 `/properties/<op-id>`，`<op-id>` 过 `is_identifier`。
- **不收** `#/validate`（根上无此键）与 `#/$defs/<名>`（那是类型）。
- **只**在 `properties` 导出位接受；`$defs` 透传仍只认 `#/$defs/<名>`（`walk_refs` /
  `is_external_ref` 射程不动）。

### 5.2 串到语义的解析链

```
父 Orchestration.schema.json  properties.ask_validate = { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }
 ├─ validate_schema（写闸）
 │    verify_shape     → 走新增「外部 op 指针」分支（原分支只认 #/$defs/<名>）
 │    verify_ref_prefix→ ./Orchestration/Ask.schema.json 等于 ref_relative(Orchestration, Orchestration.Ask) ✓
 │    verify_mirror    → 非 #/$defs/ 前缀，自然跳过 ✓
 ├─ Contract::from_schema
 │    op_reexports["ask_validate"] = OpReexport { target_fqn: "Backend.Core.Orchestration.Ask", op: "validate" }
 │    public_surface["ask_validate"] = ExportKind::Function
 │    ops += ContractOp { id: "ask_validate", line: 0, signature: {}, reexport: Some(…) }
 ├─ apiMissing  ← ops 已含 ask_validate ⇒ 代码导出集要有同名 Function（取数器物化提供）
 ├─ apiRefMissing ← cross_file_refs 扩到 properties 层；目标 public_surface 该键类别须 Function
 ├─ apiRelationMismatch ← public_surface 已含该键 ⇒ 可进关系 apis/types
 ├─ emit/rust  → pub type AskValidate = crate::ask::Validate; + const _: AskValidate = super::ask_validate;
 └─ emit/ts    → export type { Validate as AskValidate } from '<specifier>';
```

### 5.3 改动清单（B1，12 处）

| # | 文件 | 改动 |
|---|---|---|
| 1 | `api/schema.rs` `verify_shape` | `properties.<k>.$ref` 分支加「外部 op 指针」判定；错误文案扩成三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`） |
| 2 | `api/schema.rs` `verify_mirror` / `verify_defs` / `walk_refs` | 零改动（外部串与 `$defs` 层不受影响） |
| 3 | `api/contract.rs` `Contract` | 新增 `op_reexports: BTreeMap<String, OpReexport>`；`OpReexport { target_fqn: String, op: String }` |
| 4 | `api/contract.rs` `ContractOp` | 新增 `reexport: Option<OpReexport>`（非 reexport op 为 `None`） |
| 5 | `api/contract.rs` `from_schema` | `properties.$ref` 分支：`#/$defs/` 前缀走原路；否则按 op 指针解 → `op_reexports` + `public_surface: Function` + `ContractOp{signature: {}, reexport: Some}` |
| 6 | `api/contract.rs` predicate | 新 `is_op_reexport(property)` 与 `is_reexport_entry` 同处（供 1 / 5 / 7 / 12 / emit 共用，单点） |
| 7 | `api/naming.rs` `verify_companions` | `declared` 收集 `property.get(X_FUNCTION).is_none()` 会把 op reexport 键当已声明类型名 → 加 `&& !is_op_reexport(property)` |
| 8 | `api/check.rs` `cross_file_refs` | 扩到 `properties` 层外部 `$ref`（`$defs` 层照旧）；`ref_problem` 末段加类别判：op 指针要求目标 `public_surface[referenced] == ExportKind::Function` |
| 9 | `api/mod.rs` `module_refs` | 目标来源加 `op_reexports` 的 `target_fqn`（否则 `modules` 查表缺目标 → emit 无从写路径） |
| 10 | `api/emit/rust.rs` op 段 | reexport op → `pub type {AskValidate} = {module.module_path}::{Validate};`（查表缺席 → `// 透传自 …` 注释降级）；witness 不变 |
| 11 | `api/emit/ts.rs` op 段 | reexport op → `export type { {Alias(op.op)} as {Alias(op.id)} } from '<ts_specifier>';`；specifier 缺失 → 注释降级 |
| 12 | `dto.rs` `interface_asset` | `ops` 收集从「带 `x-function`」扩到「∨ op reexport」（共享 predicate，`archi_detail` 才看得见） |

**判据零改动**：`apiMissing` / `severity` / `category_of` 不动；`apiRefMissing` 只扩射程（#8）。

**其余小决定**：

- 链式 op reexport（A→B→C）：`from_schema` 只记一跳；`apiRefMissing` 的「目标 public_surface 含该键」在多跳下类别 Function 天然成立；
- `signature` 空 `{}` 的 reexport op 走 `contract::verify` 的 `scan_x_function` / `function_param_names` / `reference_names`：全空转，安全。

**spec 随动**：`desktop-archi-api`（properties 三形态 → 四形态；跨元素 `$ref` 只许指向公共导出一段补 op 指针）、`desktop-archi-api-check`（`apiRefMissing` 射程补 properties 层 + Function 类别判）。

### 5.4 构造器名禁区（A 方向定案：写闸拒 + 专用文案）

#### (1) 为什么 `is_constructor` 不判「是否属于 x-class」

**因为 `contract.ops` 里不可能出现 class 成员**——结构上无判别对象：

```
模块级 properties.<k>: x-function   ──投影──▶  contract.ops（is_constructor 只作用这里）
$defs.<C>.properties.<m>            ──不投影──▶ classes 映射
$defs.<C>.x-static.<名>             ──不投影──▶ classes 映射
$defs.<C>.x-constructor             ──不投影──▶ classes 映射
```

- `is_constructor` 全部消费点（`contract.ops`、`declared_types`、`exports`/`types`/`undeclared`
  符号集、`declared_ops`、`companion_map`、`schema_draft`）都是**模块级名集合**；
- class 成员**不应**套 `is_constructor`：`from_*` / `with_*` 是合法关联函数惯例
  （`String::from_str`、`Vec::with_capacity`）；x-class 的保留名只有 `new`
  （`verify_class_reserved_names`：`x-static.new` 禁 / `properties.new` 禁 / 两表不可重名）；
- `missing_contracts` 的 `exports` 过滤虽含 `is_constructor`，但 class 成员存在性走**过滤前**的
  `symbols`（`owner == class`），不误伤；将来 `ops` 若混进 class 成员，补
  `symbol.owner.is_none()` 谓词。

#### (2) reexport 增加的四个变数

```
reexport 前： 禁区检查对象 == 函数真名（作者写 pub fn <名>）
reexport 后： 禁区检查对象 == 父 properties 的别名键（与函数真名解耦）
```

| # | 变数 | 说明 |
|---|---|---|
| a | 别名自由起名 | 同一子函数可被父起任意别名，每个别名各自过禁区：子 `validate` 合法不豁免父 `open` / `from_ask` / `with_validate`（`is_constructor` 命中 `new`/`default`/`build`/`empty`/`never`/`open` 与前缀 `from_*`/`with_*`） |
| b | 文案误导修法 | `apiConstructorDeclared`（`check.rs:606`）文案说「声明了构造器…类型级构造写进 `$defs.<T>.x-constructor`」——reexport 别名撞名时作者并没声明构造器，只是别名起坏 |
| c | 错在子、父仍通过 | 子 `properties.open` 已让子报 `apiConstructorDeclared`；父 `ask_open: { $ref: "./Orchestration/Ask.schema.json#/properties/open" }` 在 `apiRefMissing` 扩展版**通过**（目标 `public_surface` 有该键、类别 Function）。父不重复报 |
| d | 过滤面一致跳过 ⇒ 隐形导出 | 别名 `with_validate` 进 `contract.ops` 后：`declared_ops` 滤掉（不产 `pub type` / witness）、`missing_contracts` 跳过（不查实现）、`apiUndeclared` 跳过同名符号、`companion_map` 不注册 ⇒ 只剩一条 error，导出本身无见证、无类型别名、无签名检查 |

#### (3) 定案

- **写闸 `verify_shape` 的 op 指针分支加构造器名拒收**：`is_constructor(key)` ⇒ `ApiError`，专用文案：
  「`properties.<k>` 用 op 指针做了别名，但 `<k>` 是构造器名（`new`/`default`/`build`/`empty`/
  `never`/`open`/`from_*`/`with_*`）——模块级 op 别名 MUST NOT 用构造器名；构造入口写
  `$defs.<T>.x-constructor` / `x-static`，别名改叫 `ask_validate` 一类」
- 不选「静默跳过」（(d) 会造无见证隐形导出）；
- **B 方向（目标 op 自身是构造器名）不新增规则**：子侧 `apiConstructorDeclared` 兜住（合法契约里
  子 op 名不可为构造器名）；类构造器在 `$defs.<C>.x-constructor`（不在 properties）⇒
  `#/properties/<op>` 天然指不到；
- 写闸测试同批：构造器名别名 ⇒ `Err` 且文案点名名字与出路；普通名 ⇒ `Ok`。

---

## 6. 第三部分：生成物（B2）

### 6.1 风格（定案）

```
子 ask.rs     pub fn validate(args: &Value) -> Result<AskQuestion, String>   （自然名不动）
子 ask.i.rs   pub type Validate = fn(serde_json::Value) -> Result<AskQuestion, String>;
父 lib.rs     pub use ask::validate as ask_validate;                          （手写 reexport）
父 lib.i.rs   pub type AskValidate = crate::ask::Validate;                    （B1 渲染）
              const _: AskValidate = super::ask_validate;                     （witness 不变）
```

### 6.2 为什么不是另两种写法（rustc 实测）

| 写法 | 结果 |
|---|---|
| `pub use ask::Validate as AskValidate;`（父 `.i.rs`） | ✘ **E0365**：Ask 是 `module` 档 ⇒ `ask.rs` 生成 `pub(crate) use api_gen::*;` ⇒ `ask::Validate` 仅 crate 内可见，`pub use` 再导出被拒 |
| `#[path = "ask.i.rs"] mod ask;`（父 `.i.rs`） | ✘ **E0428**：`lib.rs` 已有 `pub mod ask;` 同名重复；二次包含造两套 `AskQuestion` 类型；破坏「一个入口一份生成物」落点唯一性 |
| `pub type AskValidate = crate::ask::Validate;` | ✔ 编译通过；`crate::ask` 即 `ModuleRef.module_path`（`paths::rust_module_path` 产物），与既有 `$defs` 透传 `pub use crate::ask::AskQuestion;` 同源 |

**同 element 场景（无子元素）**：没有 `crate::ask::Validate` 可指，父仍出
`pub type AskValidate = fn(serde_json::Value) -> Result<AskQuestion, String>;` + witness
（即今天 `op_function_type` 的常规形态）。

**TS 侧**：`export type { Validate as AskValidate } from '<specifier>';`（与 `$defs` 透传段同形）。

**签名表达力提醒**（未接线不炸，接线那轮 E0308）：真身 `fn(&Value)` → schema 写 `object` 落
`serde_json::Value`；`fn() -> &'static str` → schema 写 `string` 落 `String`。

---

## 7. 第四部分：Agent 可获取范围的知识更新

| 载体 | 改什么 | 约束 |
|---|---|---|
| `crates/infra/agent/src/archi-knowledge.md`（preamble 知识骨架） | ① 「接口导出面」的 **function** 落点补：`properties.<别名>` 可用 `$ref` 指向同 crate 子元素 schema 的 op（`<相对前缀><叶段>.schema.json#/properties/<op>`）——父以别名 reexport 子元素 op，同名消歧（子留 `validate`、父出 `ask_validate`）；② 「跨元素复用类型写 `$ref`」段补：`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`、手写父 `pub use ask::validate as ask_validate;` | 体量冻结：骨架 8429→新值、全文 8618→新值、门限 9020/9209（余 591 B）；**零围栏**、零 `<>` 占位、零 `[element."` / `kind = ` 行首、零诊断词（`零语法教学` / `零结构诊断可执行词` / `骨架零尖括号占位` 测试会判）；`archi_knowledge_test.rs` 补断言 + 重冻四数（两处 `assert_eq!` + 四处文案） |
| `api/check.rs` `remedies`（`archi_check` 的 `apiMissing` 出路句） | Rust `missing_functions` 出路追加：父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集 | `check_test.rs` 文案断言同批 |
| `api/schema.rs` 写闸新错误文案 | 见 §5.3 #1（三形态出路）+ §5.4 构造器名文案 | 写闸测试同批 |
| `mount.rs` `archi_contract_definition` | 不改 | — |
| `crates/core/workflow/src/prompts/*.md` | 不改（只有「接口定义是手写真相」纪律句，无形态教学） | — |

---

## 8. 对账：新规则下会发生什么（逐元素扫过）

**指标**：导出集只增不减 ⇒ `apiMissing`（error）**不可能新增**；`apiRelationMismatch` 只读契约
面，与取数器无关；唯一受影响的是 `apiUndeclared`（P2 恒 warn，不影响 `passed`）。

| 元素 | 新出现的 `apiUndeclared` 名 | 来源 | 态度 |
|---|---|---|---|
| `Backend.Core.Archi` | `DiagnosticKind` | `dto.rs:127` `pub use ArchiDiagnosticKind as DiagnosticKind`（D3 全 kind） | 接受 |
| `Backend.Core.Archi` | `Report` | `drift/mod.rs:64` + `drift/report.rs:622` 两条同别名（去重报一条） | 接受 |
| `Backend.Core.Workflow` | `BootstrapProject` | D1 模块级采集：`write/mod.rs:17` `pub use create::{… BootstrapProject …}` 升格 External | 接受 |

- 跨 crate 别名 `orchestration/state.rs:4` `pub use workflow::state::RunEdgeKind as EdgeKind`
  → 解析失败、静默跳过，不产符号、不产 warn；
- `BoxToolFuture` / `BoxTurnFuture` / `BoxDiffFuture` / `NodeKey` 是 `pub type`（`Item::Type`）——
  今天不是符号，本次物化也只克隆已有符号，**不产生新符号、不产生 warn**。

**量化（全仓粗扫，去注释）**：

| 指标 | 数字 |
|---|---|
| crate 根 `pub use` 叶子（9 个 crate） | 349 |
| 其中目标名在中间模块是再导出（链式） | 21（≈6%） |
| 中间模块 `pub use` 语句 | 38 条（`workflow/write` 14、`checks/parser` 5、`archi/edit` 3…） |
| glob `pub use x::*` | 2 处（都是 `pub use api_gen::*`） |
| `as` 别名 | 4 条：`dto::DiagnosticKind`、`drift/mod.rs` `Report`、`drift/report.rs` `Report`、`orchestration/state.rs` `EdgeKind`（跨 crate） |

---

## 9. 实施顺序（建议）

1. **取数器骨架**（§4）：模块表 + `descend_inline` + Rename 叶物化 + `resolve_aliases`；先落
   §4.8 的第 1、2、3、12 条红→绿；再补 4–11、13。
2. **边界名字表**（§4.6）——B1 在真实父子元素上落地的前置。
3. **`check.rs` 去重**（§3.1 追加）。
4. **B1 词汇**（§5，按表 1→12 的顺序；写闸 → `Contract` 投影 → `apiRefMissing` → emit → dto）。
5. **B2 渲染**（§6）。
6. **知识面**（§7）+ 体量重冻。
7. **第二步（另行设计）**：Orchestration 六个根名 `ask_validate` / `finish_validate` /
   `ask_description` / `finish_description` / `ask_parameters` / `finish_parameters`；
   消费侧迁移同批（`infra/agent/src/sdk/loop.rs`、`mount.rs:295-308` 的 import/调用点 + relation
   名单 + 契约 + 测试；`ask_test.rs:434` 注释要把「三面不进根再导出」改掉）；可选把
   `pub mod ask` / `pub mod finish` 私有化为 `mod`，让编译器强制消费侧只能走根名。
   —— 这一步会动 Orchestration 的接口文档，属于「如实声明既有导出」，与本轮的规则改动分属两批。

---

## 10. 已知缺口（本轮不做，留档）

1. **`Item::Type` 抽取缺口**：`BoxToolFuture` / `BoxTurnFuture` 是 `pub type`（`orchestration/src/port.rs:15/18`），
   `walk_items` 无 `Item::Type` 分支 → 从来不是符号；`pub use port::{…}` 的 Name 叶只进 upgrade
   名单、碰不到符号。config.json 三条 ignore 的 reason 写「待取数器支持 pub use … as 别名物化后
   回收」对 `Box*Future` 不成立——要另做 `Item::Type` 抽取（或函数化）。建议 ignore 按能力拆条。
2. **const 无常量位**：`TOOL_NAME` / `MAX_REPORT_CHARS` / `NAME_PATTERN` —— `ApiSymbolKind` 无 Const、
   `ExportKind` 无常量位；要进契约只能函数化或继续留债。
3. **签名表达力**：`FinishSpec` 在 `Core.Agent`（跨 crate，`$ref` 被 `apiRefMissing` 拒）、`&'static str`
   返回只能写 `string`；Orchestration 未接线不炸，接线那轮 E0308。
4. **Name 叶路径解析（D2）**：21 个链式叶的完整成本/分期见独立文档
   `.dev-team/explores/rust-extractor-name-leaf-path-resolution.md`。
5. **父元素 re-export 子元素（TS barrel 同义）**：Rust 现无嵌套元素样本；语义由 §4.6 的边界名字表
   部分承接，完整语义（父 `$defs` 与子键集互斥 `apiShadowing`）需在真正建子元素时再核。

---

## 11. 历史取舍（已否决，别再走）

| 选项 | 为何不走 |
|---|---|
| 改判据吃 `owner` 限定名（`ask::validate` 写 relation） | `is_identifier` 拒 `::`；`properties` 键全局唯一，两个 `validate` 冲突 |
| 改关系名单（删名 / 清空） | 0.7.93 干过、0.7.95 恢复并记债 ⇒ 前车之鉴 |
| 根转发函数（`pub fn ask_validate(…) { ask::validate(…) }`） | 不经取数器但名字双处、违反「唯一落点」模块 doc；作为过渡可选，不采用 |
| 只 crate 根（`collect_reexports` 不下沉） | 与「模块 entry / 上级模块设计 reexport」的目标自相矛盾 |
| 只靠 `apiConstructorDeclared` 报错（A1） | 文案误导修法；撞名后全过滤面静默 ⇒ 隐形导出（§5.4 d） |
| 物化只做 Function | 已定为全 kind（D3），代价是接受三条 warn（§8） |
| 依赖透传做递归「有效被引用」（`surfaceUsage` 合并调用方 + 多跳不动点） | 改成「API 面一跳 alias（`reexportedAs`，只扫父链）+ 多查一个节点」；递归透传复杂度不成比例（§12.2 / §12.3） |

---

## 12. 接口面透传：展示与依赖透传（第五轮定案）

场景：`Orchestration` 以 `$ref` 指针把子元素 `Ask` 的 op `validate` 再导出为 `ask_validate`（§5.1）；
外部模块声明关系 `Consumer → Orchestration, apis: [ask_validate]`。两问：接口 tab 怎么显示、
依赖记在谁头上。

### 12.1 接口 tab 展示（「能显示正确的类型即可」）

**列表（公共面页签）**：B1 #12 让 `dto::interface_asset` 把 op reexport 键也收进 `ops` →
`ask_validate` 出现在 function 组，`kind = function`（类型列 / `KIND_LABELS` 都是 `x-function`）。

**抽屉三页签**：

| 页签 | 现状 | 定案 |
|---|---|---|
| 类型代码 | ✔ 已可用：`functionAlias('ask_validate')` = `AskValidate`，`extractItemSnippet` 的 `^pub\s+(?:struct|enum|trait|type)\s+AskValidate\b` 命中 `pub type AskValidate = crate::ask::Validate;`；`^const\s+_:\s+AskValidate\b` 命中见证行 | 零改动 |
| 被引用 | 见 §12.2 | 0 引用 + `reexportedAs` 徽章，alias 可点（多查一个节点） |
| 属性 / 签名 | ✘ 显示占位符「接口定义中无该条目」：`interfaceItemDetail` 的 function 支要求 `'x-function' in property`，而 `properties.ask_validate = { "$ref": "…" }` | 见下 |

**抽屉属性/签名：顺 `$ref` 取真签名**（`interface-detail.ts` + `api-item-drawer.tsx`）

```
interfaceItemDetail(schema, 'function', name)
  property = schema.properties[name]
  ├─ 'x-function' in property            → { kind:'function', name, function: functionView(property) }   （既有）
  ├─ typeof property.$ref === 'string'   → { kind:'function-ref', name, target: property.$ref }          （新增）
  └─ 其余                                 → null
```

`AttributesPanel` 对 `function-ref`：
1. 拆 `target`：`filePart | '#/properties/<op>'`（op 名 = 末段）；
2. 目标路径 = `dirname(schemaPath)` + `filePart` 归一（`.``/`..`）；
3. `useFileText(root, 目标路径)`（`path = null ⇒ 零 invoke`，天然按需）；
4. 读到了 → `targetSchema.properties[op]['x-function']` → `functionView` → 复用 `FunctionBlock` 渲签名
   （params / returns / description 全来自子 op），并附一行 `透传自 <target>`；
5. 读不到 / 解析不出 → 降级显示 `透传引用 <target>`（与 `reexport` 摘要同形，不落空白占位）。

### 12.2 依赖可见性：API 面表达 alias（一轮修订：不做递归透传）

#### 问题

```
Consumer ──(关系, apis=[ask_validate])──▶ Orchestration     ← 依赖账目在这里
                                             │ op_reexports: ask_validate → (Ask, validate)
                                             ▼
                                            Ask  ← 关系面没有指向它的边；validate 引用数 = 0
```

「父子层级不算依赖」⇒ 观察 `Ask` 时 `validate` 的引用数 / 被引用清单与事实不符（改 `ask.rs`
时要检查的 Consumer 看不见）。

#### 定案（简化：不递归合并调用方，只在 API 面记一跳 alias）

**① API 面表达 alias**：`ArchiInterfaceAsset` 增 `reexported_as: Vec<ArchiReexportAlias>`，每条一跳：

```rust
pub struct ArchiReexportAlias {
    pub name: String,      // 本元素内的名字（validate / $defs 名）
    pub element: String,   // 再导出方 FQN（Backend.Core.Orchestration）
    pub alias: String,     // 再导出名（ask_validate）
}
```

- **只有一跳**：不做不动点、不做 effectiveCallers 合并、`surface-usage.ts` **零改动**。
- **扫父链即可**：`E.fqn` 的 FQN 前缀链（`Backend.Core.Orchestration.Ask` → `Backend.Core.Orchestration`
  → `Backend.Core` → `Backend`），对每个 schema 在盘的祖先读 JSON：
  - `properties.<alias>.$ref` 是 op 指针（fragment `#/properties/<op>`，B1 `is_op_reexport`）且
    `reexport_target(ancestor, ref) == E.fqn` → 记 `{ name: <op>, element: ancestor, alias }`；
  - `$defs.<alias>.$ref` 是纯透传条目（`is_reexport_entry`）且目标同元素 → 记 `{ name: ref_name($ref), … }`。
  不扫全仓、不跑 `load_contracts`（父链里有 schema 的通常只有 1 个父元素 ⇒ 一次 JSON 读）。
- **语言无关**：schema 词汇中立，TS 同享（`emit/ts` 出 `export type { Validate as AskValidate } from
  '<specifier>'`；Rust 出 `pub type AskValidate = crate::ask::Validate;`）⇒「TS 也能生效」自动成立。
- **边界**：兄弟元素（同 crate 非祖先）的 op reexport 不在父链上，扫不到（`apiRefMissing` 允许指兄弟，
  但「父设计 reexport」的设计用房只在父链）——已知边界，留待需要时再扩。

**②「检查时发现有 reexport 就放过依赖 = 0」**：

- 判据全族（`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / drift 两桶）：**零改动**（它们从来不数引用数）。
- 界面 `api-panel.tsx`：行「被引用」列，`callers.length === 0` 且该名字有 `reexported_as` 时加一枚徽章
  （`再导出 → Orchestration.ask_validate`），不再让裸「引用 0」误读。
- 抽屉「被引用」页签（`api-item-drawer.tsx` `DependenciesPanel`）：callers 空且有 alias 时显示
  `无直接引用；经 <element>.<alias> 再导出`，导出方做成可点按钮（`onFocus(alias.element)` 跳元素）。
- agent 读面：`archi_detail(Ask)` 的 `assets.interface.reexportedAs` 给出指针；要算影响面就
  **多调一次** `archi_detail(Orchestration)` 看 `ask_validate` 的 `dependedBy`（一跳，不递归）。

**③「维护时发现 reexport 就多查一个节点」**：改 `Ask.validate` 前，从 `reexported_as` 顺一次
`alias.element` 看 `alias` 在导出方的被引用（界面一键 / agent 一次 `archi_detail`）。

#### 不改的边界

| 面 | 处置 | 理由 |
|---|---|---|
| 关系声明仍写 `to = Orchestration, apis = [ask_validate]` | 不变 | 导入路径是 `orchestration::ask_validate`，扫描边也落 Orchestration；改写到 `to = Ask` 会吃 `undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration` |
| 判据（`apiRelationMismatch` / `apiMissing` / `apiUndeclared` / drift） | 不变 | alias 是展示/导航事实，不是新判据 |
| `surface-usage.ts` / `surface-items.ts` | 不变 | 不合并别名调用方（上一版递归透传设计已否决，见 §11） |
| 拓扑（`archi_trace` / `resolve.neighbors` / 关系图边） | 本轮不改 | 边是元素级模型声明；派生「有效依赖」是 API 级事实，如后续要 `trace(Ask, in)` 见 Consumer 另设计 |
| 链式再导出（A→B→C） | 不追 | 每一跳都能从 `reexported_as` 找到下一节点；需要时逐跳点过去 |
| 直接 import 子模块路径 `orchestration::ask::validate` | 与 alias 无关 | 那条边本就归 Ask（`OwnerIndex` 最长前缀 `ask.rs`），声明 `to = Ask, apis = [validate]` 直接成立 |

#### 改动清单（12.2）

| 文件 | 改动 |
|---|---|
| `api`（新函数 `reexport_aliases_of(root, elements, target_fqn)`） | 父链扫描（FQN 前缀链 + `reexport_target` + `is_reexport_entry` + B1 `is_op_reexport`） |
| `dto.rs` | `ArchiReexportAlias { name, element, alias }`；`ArchiInterfaceAsset.reexported_as`；`interface_asset` 加别名入参（`module_detail` 算好传入） |
| `Archi.schema.json` | `$defs.ArchiReexportAlias` + `ArchiInterfaceAsset.reexportedAs`（+ 描述） |
| `archi/src/lib.i.rs`、`bindings.ts`（+ zod） | 再生 |
| `api-panel.tsx` | 行「被引用」列：0 引用且有 `reexportedAs` ⇒ 再导出徽章（不裸显 引用 0） |
| `api-item-drawer.tsx` | 被引用页签：alias 列表（`onFocus(alias.element)` 可点） |
| `interface-detail.ts` / `api-item-drawer.tsx` | §12.1 的 `function-ref` 顺 `$ref` 读子 schema 显示签名 |
| 测试 | `dto_test`（父链命中 / 非父链不命中 / 类型透传同表）、`api-panel.test`（再导出徽章）、抽屉（被引用页签 alias 可点跳转）、`interface-detail.test`（function-ref）、`ipc-contract.test`（字段序） |

### 12.3 被否决的上一版：递归有效被引用（留档）

上一版（§12 初稿）方案：`surfaceUsage(relations, fqn, aliases)` 合并别名调用方 → `validate` 的
「引用 N」直接含 Consumer；链式再导出按 visited 不动点展开。**否决理由**（用户）：递归追溯 reexport
的依赖链增加了过多复杂度（改 `surface-usage` 签名 + 多跳不动点 + 环防 + 排序联动），收益只是省一次点击。
定案改为 §12.2 的「一跳 alias 标在 API 面 + 多查一个节点」：数据是一等事实（可被 agent / UI / 后续判据
各自消费），无递归、无新判据。
