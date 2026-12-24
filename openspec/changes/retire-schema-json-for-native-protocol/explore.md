# 退役 schema.json：协议改写成「package 原生语言」，地址由 TOML `api` 字段给出

workflow_type: requirement

> 命题：去掉 `<叶段>.schema.json` 这套自制 JSON Schema IDL，协议文件的地址在模型 TOML 里声明
> （默认由 `entry` 派生为同级的 `.i.*`），协议正文直接用该包的原生语言写（Rust 写 Rust，TS 写 TS）。
>
> 整编版（2026-12 · 按主题重排）：**§1 台账（D1–D35）是权威结论，待裁 0 条**；§2–§9 按主题给方案与依据；
> §10 实测速查；§11 已否决提案留档；§12 历史决策。

---

## 1. 已裁定台账（权威）

| # | 议题 | 裁定 | 详见 |
|---|---|---|---|
| D1 | 方向 | 退役 schema.json；协议用 package 原生语言写；地址进 TOML | §2.1 |
| D2 | 协议形态 · Rust | **A 形态**：`pub trait Ops` 方法 + RPITIT `-> impl Future<Output = T> + Send`；实现侧 `async fn`；见证 `impl Ops for ()` | §2.2 |
| D3 | 协议形态 · TS | `export declare function/const/class`；async 写 `Promise<T>`（TS1040）；见证 `satisfies typeof apiGen.<名>` + `import type * as apiGen` | §2.3 |
| D4 | 红线 R1a | i 文件的 `use`/`import` 只能指向**别的元素的 i 文件**（+ std / 外部类型库） | §2.5 |
| D5 | 红线 R1b | `(from, to, name)` 必须在 TOML relation 的 `apis ∪ types` 里 | §2.5 |
| D6 | 红线 R2′ | i 文件 MUST NOT `use`/`import` 实现文件；**签名见证可以写**（`super::…` 是路径引用） | §2.5 |
| D7 | TOML `api` 字段 | 沿用 `api`，规则同 `entry`：省略 = 由 `entry` 派生；`"none"` = 尚未定义 i 文件；路径 = 显式地址 | §3.1 |
| D8 | A2 装载期判据 | 协议地址越界 = `outsidePath`；两元素同一协议地址 = `duplicatePath` | §3.2 |
| D9 | B1 词位 | 「有约定无兑现」→ **`apiUnfulfilled`**；`schemaMissing` 腾位给 **`apiMissing`（无 i 文件）** | §4.1 |
| D10 | B2 部分 | **保留** `apiShadowing`（改读协议声明的类型名集）/ `apiNestedCrossCrate` | §4.1 |
| D11 | relation 两槽 | `apis` / `types` **保留手写**（= R1b 的 oracle） | §3.4 |
| D12 | 边界1 · 前端元素 | 语义 = 无协议面（等同 `api = "none"`）；**本变更不写模型文件** | §3.3 |
| D13 | 信息缺失 | L1（可选/可空四象限→`Option`）/ L2（参数·返回说明无原位）/ L3（1 default + 6 真界）**全部接受** | §8 |
| D14 | 知识落点分家 | 协议写法进 `archi-knowledge.md`；实现侧知识进 i 文件头注释（命令写） | §6.1 |
| D15 | 新命令 | **`archi_api_format`**：TOML 收录集 × 规则管道（头注释块 + 未来格式规则）；**缺盘不造** | §6.2 |
| D16 | R1（use 归组） | **保持未来可选**（现在只 R0 头注释块） | §6.3 |
| D17 | 语言判定 | 无 TS 协议实例 ⇒ 协议扩展名 = 元素实现语言（Rust），收口关闭 | §3.5 |
| D18 | A3 · DTO 改形 | `ArchiElement.api: Option<String>`；`ArchiApiRef` 删 `status`、`schemaPath` → `apiPath`、删 `generatedPath` | §7.1 |
| D19 | B5 · TS 半边 | **保留并一同改造**（不删）：`export declare` 抽取 + `satisfies` 见证 + `ts_import_specifier` 留用 | §5.6 |
| D20 | B2 · 三个判据 | `apiUnexpected` **留**；`apiConstructorDeclared` **删**；`apiRefMissing` **删** | §4.2 |
| D21 | B3 · 红线两闸 | **加** `protocolForeignDep` + `protocolUndeclaredDep`；**射程 = 仅 TOML 收录集内的 i 文件** | §4.3.1 |
| D22 | B4 · 分组名 | `category_of` 的 `schema` → **`api`**；`FixScope::Schema` → **`Api`** | §4.4 |
| D23 | 边界3 · `DiagnosticKind` | 三处越界合一个词：`EntryOutsidePath` → **`OutsidePath`**（线词 `outsidePath`）；仍 11 值 | §3.2 |
| D24 | 边界2 | `entry = "none"` 且 `api` 省略 ⇒ **不报**（无入口 ⇒ 无协议） | §3.2 |
| D25 | 接线 | **保持 2/25**（`core/archi` / `infra/archi`）；已接的**以能通过编译为准**；其余 23 份不接 | §5.5 |
| D26 | **本变更不动数据面** | 不删 `.schema.json`、不写 TOML（30 条 `api = "none"`）、不删 `.md`——规则先上、数据后清 | §9.1 |
| D28 | ④ 生成物机制 | **改造成「协议 ↔ 代码 对账」**；新增软性继承判据 **`protocolUnlinked`** | §6.6 · §4.3.2 |
| D29 | ⑥ 读 i 文件 | `scan` 不再跳过 `.i.*`；`extract` 拆「实现导出集」（排除协议）与「协议声明集」（只读协议） | §5.1 · §5.2 |
| D30 | ⑧ UI / DTO | `schemaPath` → **`apiPath`**；`ArchiInterfaceAsset` = i 文件信息（四数组照旧）；接口页不删，抽屉 → **类型代码 + 注释片段** | §7.1 · §7.2 · §7.3 |
| D31 | ⑨ 写闸 | **只查语法 + 命名**（单文件）；跨文件与关系留到一轮写完后 `archi_check` 单独查 | §5.3 · §5.4 |
| D32 | ⑩ 批次 | **一轮 change**；数据由用户在 change 之外修改 | §9.1 |
| D33 | ⑩ `.md` | **`models/**/<叶段>.md` 保留**（不动、不迁、不改名） | §9.2 |
| D34 | ⑩ `derive` | **不要求也不限制**——按上下文自行选择（无判据、不写进知识、不写进头注释） | §9.3 |
| D35 | pub 可见性 | **不做协议项可见性检查**；TS 无对应特性；Rust 侧需要就自行开 `unreachable_pub` lint | §11 |

> 编号说明：**D27 已并入 D26**（同一条「不动数据面」），故编号跳过。

**待裁：0 条。**

---

## 2. 目标形态

### 2.1 现状与方向翻转

```
.dev-team/architecture/
  graph/model/NN-*.toml         ③ 拓扑  64 元素（18 package / 40 module / 6 composite）/ 6 份 / [[relation]]
  models/**/<叶段>.md           ① 文档  35 份（保留）
  models/**/<叶段>.schema.json  ② 接口  35 份 ~1.1 MB（手写真相，今天）

                      ② schema.json
                            │ validate_schema（9 道闸，写闸 + 装载同源）
                            ▼
                        Contract
                            │
              ┌─────────────┼──────────────────────────┐
              ▼             ▼                          ▼
      emit/rust.rs    api/check.rs（11 判据）   前端 interface-detail.ts
      emit/ts.rs      实现导出集(syn/oxc)⇄声明集  （JSON.parse 造视图，第二解析面）
              │
              ▼
   .i.rs / .i.ts（25 份 .i.rs / 7359 行；0 份 .i.ts）
              ├─ 零 diff 门：mismatched / missing / orphaned
              └─ 编译接入：只有 2 个 crate 真接（2/25）
```

`crates/core/archi/src/api/**` ~58k 行（含测试）：schema.rs 1728 / contract.rs 836 / emit/rust.rs 1351 /
emit/ts.rs 679 / extract/rust.rs 1734 / extract/ts.rs 1465 / check.rs 986 / paths.rs 893 / mod.rs 1115。
写闸 = `infra/agent/src/sdk/tools.rs:716 validate_interface`。

**翻转**：**生成物 → 手写真相**。协议手写（地址来自 TOML），抽取器同时吃「协议文件」与「实现代码」
产出同构 `ApiSymbol`，判据从「schema 名字集 vs 代码名字集」退化成「两份同构符号集对账」。

### 2.2 协议怎么写 · Rust（A 形态，D2）

```rust
// crates/core/orchestration/src/run/mod.i.rs（entry 同级；mod.rs 里 #[path = "mod.i.rs"] pub mod api_gen;）
use std::future::Future;
use std::sync::Arc;

use crate::control::api_gen::{ChangeFlowControl, RunGuard, RunNotifier};
use crate::port::api_gen::{
    ArchiveVcsPort, RunHistoryPort, ToolStepPort, WorkerAgentPort, WorkflowSnapshotPort,
};
use crate::state::api_gen::{ChangeRunStatus, RunRequest};

/// 相位循环主入口：起点第一写 → 计划步循环 → 终态出口第二写 → 终态收口。
pub trait Ops {
    fn walk_run(
        worker: Arc<dyn WorkerAgentPort>,
        tools: Arc<dyn ToolStepPort>,
        …
        notifier: Option<Arc<dyn RunNotifier>>,
    ) -> impl Future<Output = ChangeRunStatus> + Send;

    /// 铸造一次运行的串链标识（`run-<毫秒时戳>`）。
    fn new_run_id() -> String;
}

impl Ops for () {
    async fn walk_run(worker: Arc<dyn WorkerAgentPort>, …, notifier: Option<Arc<dyn RunNotifier>>)
        -> ChangeRunStatus
    {
        super::walker::walk_run(worker, …, notifier).await
    }

    fn new_run_id() -> String {
        super::walker::new_run_id()
    }
}
```

**实测（rustc 1.95 / edition 2021 / `-D warnings` 零告警）**：

- trait 声明写 `-> impl Future<Output = T> + Send`（RPITIT，rustc 对 `async_fn_in_trait` lint 的官方 help 原话）；
- impl 侧照写 `async fn`（合法，且 `+ Send` 真查实现 future）；
- 见证 = `impl Ops for ()`（`()` 是 std 类型，零告警、不造假类型）；
- 借用参数**不用**写 `+ '_`（RPITIT 捕获作用域生命周期）；
- 负向：`new_run_id() -> String` 改 `-> u32` ⇒ **E0053**；
- Rust 自由函数无体 = **E0642** ⇒ trait 是 Rust 唯一的声明面语法（`extern` 块是 FFI 语义）；
- **Rust 不允许类型循环引用**（`use` 无环才可编译）——与 TS 相反。

**A 退掉的额外规则**：`BoxFut` / `Pin<Box<dyn Future…>>`（`x-function.async` 42 处）、`naming::function_alias` /
`pascal_case`（op → PascalCase 类型别名）、`x-function.owner` 66 处、`x-class`/`x-constructor`/`x-static`/`mutates`、
`properties`/`$defs` 双层键空间、`x-common.note`「真身是 Arc<dyn …>」8 条、**op reexport 6 处**、TS 侧签名见证。

**A 下只剩 3 条约定**：① 协议 trait 统一名 **`Ops`**（全仓 688 个已声明名 + 代码 trait 里都无 `Ops`；
「叶段+后缀」会踩 `Store` / `Notification` 撞名）② 见证 = **`impl Ops for ()`** ③ 接线
`#[path = "<入口主干>.i.rs"] pub mod api_gen;`（Rust 引入文件为模块的唯一原生机制）。

**op reexport 6 处**（`ask_description` 等别名）：supertrait 能编译（`trait Ops: ask::Ops + finish::Ops {}`）
但**不产别名** ⇒ 原生取向 = **不写**。model 关系名单本来就是 `description`/`parameters`/`validate`；
代码里 6 个 `pub use … as …` 是 Function 符号，`apiUndeclared` 只报非 Function（check.rs:583）⇒ 零 finding。

**代价（要接受）**：trait 声明 + impl 见证 = 同一签名写两处（E0053 / E0308 校一致）；红线下没有更短的办法
（`pub use super::walker::walk_run` 是 `use`，撞 D6）。

### 2.3 协议怎么写 · TS（D3）

```ts
// ops.i.ts（模块文件；export 使它成为模块而非全局脚本）
export declare function walkRun(request: RunRequest): Promise<ChangeRunStatus>;
export declare function newRunId(): string;
export declare const useThing: (x: number) => boolean;   // 函数值导出（组件同形）
export declare class Widget {                            // x-class 的 native 对应
  constructor(name: string);
  public run(): void;                                    // 成员必须显式 public
  public static refresh(): void;                         // constructor 反过来不能写 public
}
export interface RunRequest { root: string }
export type ChangeRunStatus = 'running' | 'completed';
```
```ts
// ops.ts（实现 + 见证）
import type * as apiGen from './ops.i';
import type { ChangeRunStatus, RunRequest } from './ops.i';

export async function walkRun(request: RunRequest): Promise<ChangeRunStatus> { … }
export const useThing = (x: number): boolean => x > 0;
export class Widget { constructor(public name: string) {} public run(): void {} public static refresh(): void {} }

walkRun satisfies typeof apiGen.walkRun;
useThing satisfies typeof apiGen.useThing;
Widget satisfies typeof apiGen.Widget;
```

**实测（tsc strict + isolatedModules + noUnusedLocals，仓库 `vp lint` typeCheck:true）**：

- `declare async function` 非法：**TS1040** `'async' modifier cannot be used in an ambient context` ⇒ async 只靠 `Promise<T>`；
- `satisfies` 表达式语句见证：编译零输出、不报 unused、`vp lint` 零错；负向返回类型不符 = **TS1360**；
- `const _: T = x` 作见证：**TS6133**（`_` 前缀**不**豁免 noUnusedLocals）⇒ 不可用；
- `typeof import('./x.i').x` 被 `typescript/consistent-type-imports` 禁 ⇒ 必须用命名空间 `import type * as apiGen`；
- `explicit-member-accessibility` 管到 `.i.ts`：方法 / 静态方法必须写 `public`；constructor 反过来不能写 `public`；
- 未用 `import type`：整条未用 TS6192 / 单个名字未用 TS6196；
- 类型循环引用在 TS 合法（结构类型）；`declare` 写在 `.ts` 合法；含 `export` 即模块；
- `knip.json` 已 `ignore: ["src/**/*.i.ts"]`；`vp fmt` `sortImports: true`；`isolatedModules` 下类型再导出必须 `export type`；
- `satisfies` 对 class 验构造 + 静态侧。

**不是 TS 常识的踩坑点（D14：进 `archi-knowledge.md` 的「TS 协议」节）**：T1 `typeof import()` 被禁 ·
T2 `const _` TS6133 · T3 `satisfies` 表达式语句可用 · T4 TS1040 · T5 explicit-member-accessibility ·
T6 TS6192/6196 · T7 类型循环合法 · T9 class 验构造+静态。

### 2.4 为什么能代替 schema：「只声明不实现」是各语言的原生机制

schema 的 `properties` 键集 = 「公开函数清单」的唯一持有者。native 用各语言自带的「只声明不实现」语法接过来
（等价于 C 的 `.h`、Python 的 `.pyi`、TS 的 `.d.ts`）：

| 语言 | 只声明不实现的原生手段 | 公开面怎么判 | op（函数）vs type |
|---|---|---|---|
| Rust | **`trait` 方法**（自由 `pub fn f();` 无体 = E0642） | trait 项天然公开；`pub struct/enum/type` = 公开类型；非 `pub` = 内部 | trait 方法 = op；`pub struct/enum/type/alias` = type |
| TS | **`declare` 环境声明**（= `.d.ts` 机制） | `export declare function/const/class` = 公开；无 `export` = 内部 | `declare function` / `declare const x: (…) => T` = op；`interface` / `type` = type |
| Python | `.pyi` stub / `typing.Protocol` / `@abstractmethod` | 不以 `_` 开头 | `def` vs `class` |
| Go | `interface { … }` | 首字母大写 | 方法签名 vs 类型 |
| C / C++ | 头文件 `.h` | 头文件里的声明 | 函数原型 vs struct |

- **内部定义**（`$defs` 508 条里 152 条未在 `properties` 出现）不必靠「有没有出现在 properties」推断：
  Rust 非 `pub` struct = 内部；TS 不写 `export` = 内部。零约定。
- **Rust 侧必须是 trait（不是可选）**：Rust「只写签名不写体」合法位置只有三处——trait 定义、`extern` 块、
  impl 里的 trait 方法；`extern` 是 FFI 语义 ⇒ `pub trait Ops` 是 Rust 唯一的声明面语法。TS 的 `declare` 同理。

### 2.5 红线（D4 / D5 / D6）

| # | 规则 | 判据 |
|---|---|---|
| R1a | i 文件的 `use` / `import` 只能指向**别的元素的 i 文件**（+ std / 外部类型库） | 路径形状：`crate::<entry 模块链>::api_gen::*` / `<crate>::api_gen::*` / TS `import type {…} from '<相对 .i>'` |
| R1b | `(from, to, name)` 必须在 TOML relation 的 `apis ∪ types` | 名字集对账（手写名单 = oracle，D11） |
| R2′ | i 文件 MUST NOT `use`/`import` 实现文件；**签名见证可以写** | 见证行不是 `use`：`super::walker::walk_run` 是路径引用 |

**跨元素引用 = 经别的元素 i 文件的模块路径**：

```
crates/core/orchestration/src/
  state.rs        ──▶ #[path = "state.i.rs"]  pub mod api_gen;   → crate::state::api_gen::X
  run/mod.rs      ──▶ #[path = "mod.i.rs"]    pub mod api_gen;   → crate::run::api_gen::X
  lib.rs(workflow)──▶ #[path = "lib.i.rs"]    pub mod api_gen;   → workflow::api_gen::X
```

红线两闸的机械判定见 §4.3.1；接线面（2/25）见 §5.5。

**红线带出的漂移**：`Run → State` 的 `apis` 槽里写着枚举名 `ChangeRunStatus`（`types` 槽才是「类型/定义符号」）
——native 下「类型 vs 函数」语法可判，但 D11 已裁 **保留手写**，不派生。

---

## 3. TOML 数据面

### 3.1 `api` 字段三态（D7）

`api` 值面照 `entry`（`parse/toml.rs::validate_entry` 同款）：

| 三态 | `entry` | `api` |
|---|---|---|
| 省略 | 未声明（设计阶段）→ `apiEntryMissing` | **默认由 `entry` 派生**：`paths::generated_rel(entry, kind)` = `<入口目录>/<入口主干>.i.<ext>`（今天生成物落点，一字不差） |
| `"none"` | 明说无入口（零 finding） | **显式标记尚未定义 i 文件**（零判据） |
| 单条 repo 相对源文件路径 | 入口 | 协议地址 |

- **默认地址公式现成**：`generated_rel(entry, kind)`；把 `generated_path` 升格为「协议默认地址」即可。
- 形态校验照 `entry` 三件套：`invalidValue`（形态）/ **越界** / **重复**（后两者见 §3.2）。
- 连带作废：`ApiStatus { Declared, None }` 二值枚举（D7）；`schema_path` / `schema_rel` / `schema_fqn`
  → `api_path` / `api_rel` / `api_fqn`（30 处引用，D30）；`apiWithoutPath` 漂移词重写（「api 有地址而 path 为空」）。
- 语义变化：`api = "none"` 从「本模块无 API 面（永久）」→「显式标记尚未定义 i 文件」（暂时的后退按钮）；
  `apiUnexpected` 文案改（「你说尚未定义，但 i 文件在盘」）——判据**留**（D20）。
- **默认语义的切换（要记）**：`parse/toml.rs:44` 的 `serde(default) api: ApiStatus` 旧默认是 `declared`；
  规则上线后「缺省」= 由 entry 派生 ⇒ 存量 62 个没有 api 字段的元素，有 `entry` 的立刻按新语义算协议地址
  （25 份 `.i.rs` 已在盘 ⇒ 开始被判据读），无 `entry` 的静默（D24）。

### 3.2 越界与重复（D8 / D23 / D24）

**越界：三字段合成一个词 `outsidePath`（D23）**

| 旧 | 新 |
|---|---|
| `DiagnosticKind::EntryOutsidePath`（线词 `entryOutsidePath`） | `DiagnosticKind::OutsidePath`（线词 **`outsidePath`**） |

- **`DiagnosticKind` 仍 11 值**（`ALL` 长度断言不动，只是改名）；`as_str` → `"outsidePath"`。
- **判什么**（三字段同一判据）：某字段声明的地址不在该元素 `path` 覆盖范围内 —— `path` 自身越界
  （落在观察根外 / 非 repo 相对，`checked_root` 为 `None`）、`entry` 越界、`api` 越界。
- **message 必点名字段**：形如「元素 `{fqn}` 的 `{字段}` `{值}` 不在其 path 覆盖范围内（…）；字段 ∈ {path, entry, api}」。
  三字段共用模板，**MUST NOT** 靠 `kind` 区分字段（同词分指，沿 `duplicatePath` 的 `root`/`entry` 先例）。

| 面 | 改动 |
|---|---|
| `dto.rs` | 变体 `EntryOutsidePath` → `OutsidePath`；`as_str` → `"outsidePath"`；`ALL` 同序换名（长度仍 11） |
| `graph.rs:306` | `entry_outside_path()` → 泛化 `outside_path()`：一次遍历判三字段，每处越界一条 |
| `lib.i.rs:979` | 契约里 `DiagnosticKind` 的生成枚举同批换名 |
| `api/render.rs:9` 注释 | 改词 |
| spec 语料 | `openspec/specs/**` 多处写死 `entryOutsidePath`（`desktop-archi-agent:78/121/1109`、`desktop-archi-api:205/238`、`desktop-archi-api-check:168/256/350/620`、`desktop-archi-contract-panel:27`） |
| 前端夹具 | `lib/ipc.test.ts:1860` 的 `structural.slice(9)` 断言 `['entryOutsidePath','duplicatePath']` → `'outsidePath'` |

**重复：并进 `duplicatePath`**（D8）——两元素共用同一协议地址，判 `duplicatePath`，message 点名是 `api` 槽
（`duplicatePath` 已有 `root` / `entry` 同词分指先例）。

**边界2（D24）：`entry = "none"` 且 `api` 省略 ⇒ 不报**

无入口 ⇒ 无协议，语义自洽（与 `entry = "none"` 零 finding 同源）；`outsidePath` 只判「有值但越界」，
天然不覆盖「无值可派生」。现状唯一一处 `Desktop.GeneratedBindings` 本就写了 `api = "none"` ⇒ 前后零命中。

### 3.3 前端元素（D12 / D26）

`06-frontend.toml`：33 元素 = 3 composite（无 path）+ 30 有 path：

| 组 | 数 | 今天 | 语义（D12） | 本轮动文件？ |
|---|---:|---|---|---|
| `Desktop` 包根 + 29 module（无 entry、api 缺省） | 30 | 派生不出协议地址 | 无协议面（= `api = "none"`） | **不动**（`api = "none"` 事后补，D26） |
| `Desktop.GeneratedBindings` | 1 | 已 `api = "none"` | 同 | 不动 |
| 3 个 composite | 3 | 无 path / 无 entry | 不参与判据 | 不动 |

**为什么「不写」也零 finding**：30 个元素 `api` 缺省 + 无 `entry` ⇒ 派生不出协议地址 ⇒ **D24 静默**。
⇒ 数据面整批留给架构 Agent（D26）。`apiEntryMissing` 今天已对这 30 个报 warn——不变。

**schema 文件本轮全部留盘（D26）**：35 份（含 `models/Desktop/**` 的 10 份空壳 `$defs {}` + `properties {}`，
432/436/607 B）不删。**过渡期零 finding**：schema 子系统退役后盘上 `*.schema.json` 不再是任何判据的输入
（`apiUnexpected` 的新定义是「`api = "none"` 而 **i 文件**在盘」）⇒ 只是**死文件**，等清理。
**不动**：10 份 `.md`（`docMissing` 与 api 无关）；其余 19 个本来无 md。

### 3.4 relation 两槽（D11）

`apis` / `types` 保留手写 = R1b 的 oracle（声明先行）。native 下「类型 vs 函数」语法可判，但**现在不派生**。

### 3.5 语言判定（D17）

没有 TS 协议 ⇒ 协议只有 `.i.rs` 一种 ⇒ `language_of` / `generated_kind` 的 TypeScript 分支无实例，
「协议扩展名 vs entry 扩展名要不要一致」「语言从哪取」收口为「协议扩展名 = 元素实现语言（Rust），唯一」。

---

## 4. 判据面（最终 12 值）

```
11（今天）  − apiRefMissing − apiConstructorDeclared   = 9
            + protocolForeignDep + protocolUndeclaredDep + protocolUnlinked  = 12
            改名：apiMissing(旧) → apiUnfulfilled ；schemaMissing → apiMissing(新)
```

### 4.1 词表总表（12 值）

| # | 判据词 | category | 档位 | 判什么 |
|---|---|---|---|---|
| 1 | `apiEntryMissing` | `entry` | warn | 元素无可用 `entry`（`Absent(Undeclared)` 或 `Invalid`） |
| 2 | `apiUnexpected` | `entry` | **error**（Contradiction） | `api = "none"` 而派生地址上 **i 文件在盘**（文案改措辞） |
| 3 | `apiUnfulfilled` | `contract` | error（元素有代码）/ warn | 旧 `apiMissing` 改名：有约定而协议未兑现 |
| 4 | `apiUndeclared` | `contract` | warn | 实现导出了、协议没声明（只报非 Function） |
| 5 | `apiRelationMismatch` | `relation` | **error** | 协议里的引用与 relation 名单不符（D11 手写 oracle） |
| 6 | `apiShadowing` | `reexport` | **error** | 改读「协议文件声明的类型名集」（原 `$defs` 键集） |
| 7 | `apiNestedCrossCrate` | `nesting` | **error** | 读 `path`，与协议无关（不变） |
| 8 | `protocolForeignDep` | `protocol` | **error**（红线） | 协议 `use`/`import` 指向**非协议文件**（R1a 的机械面，D21） |
| 9 | `protocolUndeclaredDep` | `protocol` | **error**（红线） | 协议 `use` 到的 `(目标元素, 名字)` 不在 relation `apis ∪ types`（R1b 的机械面，D21） |
| 10 | `protocolUnlinked` | `protocol` | **warn** | **软性继承**缺失：use/import · trait/struct 认领 · `<C>Constructor` 认领（D28，§4.3.2） |
| 11 | `docMissing` | `doc` | warn | 派生 `<叶段>.md` 不在盘（与 api 无关） |
| 12 | `apiMissing` | `api` | warn | **新占词位**：应有协议地址但 i 文件不在盘（原 `schemaMissing` 腾出） |

- `ALL` 常量：`drift/report.rs` 的 `ArchiApiFindingKind`（`ALL` 长度即红灯）、`as_str`、语料对拍。
- 档位规则在 `severity(kind, element_has_code)` 单点（不改）：`Contradiction → error`；`DeclaredUnbuilt →`
  有代码 error / 无代码 warn；`ImplementationUndeclared` / `AssetMissing` / `Unavailable → warn`。
  两新闸（8、9）归 `Contradiction`（error）；`protocolUnlinked`（10）按 warn 档。

### 4.2 删掉的两个（D20）

| 判据 | 裁定 | 理由 / 替换 |
|---|---|---|
| `apiConstructorDeclared` | **删** | 它的对象是 `x-constructor` 词汇——A 形态下构造器词汇整个消失，无对象 |
| `apiRefMissing` | **删** | schema 的 `$ref` 三条跨元素约束**被原生手段全覆盖**（见下） |

**`apiRefMissing` 的三条约束去哪了**：

| 旧约束 | 新由谁守 |
|---|---|
| `$ref` 目标在模型里没有 / 目标 `api = none` | 编译器：`use crate::x::api_gen::Foo;` 解析不到 = **E0432 / E0433** |
| 目标未导出公共定义 | 编译器：非 `pub` 项 `use` 不到 |
| 指向自身或祖先 | **R1b + `protocolUndeclaredDep`**（relation 名单里没这条边）+ 模型结构判据 `DependsOnAncestor` |
| 跨 crate | 编译器能编过 ⇒ 由 `protocolUndeclaredDep` 的 relation 名单兜（跨 crate 边要在 relation 里声明） |

**连带删**：`drift/report.rs` 的 `api_fix_scope` / `severity` / `as_str` / `ALL` 三处随删；
`drift/config.rs:318/322` 的豁免键表同删；`api/check.rs:81/83/623` 的 category 分支同删；
pair 锚点表保留「nested → shadowing」。

### 4.3 新增三个

#### 4.3.1 红线两闸：`protocolForeignDep` / `protocolUndeclaredDep`（D21）

| 判据 | 判什么 | 档位 |
|---|---|---|
| `protocolForeignDep` | 协议文件的 `use` / `import` 指向**非协议文件**（实现文件）——R1a 的机械面 | error |
| `protocolUndeclaredDep` | 协议 `use` 到的 `(目标元素, 名字)` 不在 relation 的 `apis ∪ types` 里——R1b 的机械面 | error |

- 两条都是**跨文件**判据（要模型 + relation + 协议解析），落在 `api/check.rs` 的 **pair 面**（与 `apiShadowing`
  同层），**不进**元素级首错链。
- **射程 = 仅 TOML 收录集内的 i 文件**（= `api` 显式或 `api` 省略由 `entry` 派生的那些，与 `archi_api_format`
  同一份收录集，§6.2）。盘上其他 `*.i.*`（历史手写、实验性、别的工具链产出）**一律不判**。
  wpsweb 的 190/253 条 `import type` 指向实现文件正是历史手写形态 ⇒ 不在收录集 ⇒ 零 finding。
- ⇒ 这**关掉了** B5 遗留的「TS 侧 R1a 是否豁免」悬案：不靠语言分档豁免，靠**射程**天然排除。
- **射程判定单点**：收录集来自 `api/format.rs` 的 `protocol_addresses(root)`（§6.2）——两闸与
  `archi_api_format` MUST 共用这一个遍历，MUST NOT 各算一份。

#### 4.3.2 软性继承：`protocolUnlinked`（D28）

原生语言的「代码有没有真的接上协议」是**闭不上嘴**的（所有链接都可选）；对账专门盯三条：

| # | 软性继承 | 问什么 | Rust 面 | TS 面 | 为什么语言不查 |
|---|---|---|---|---|---|
| **S1** | **use / import** | 实现侧有没有把协议引进来的证据 | 入口有 `#[path = "…i.rs"] mod api_gen;`（接线）；实现文件 `use …::api_gen::…` | 实现文件 `import type * as apiGen from './x.i'` | 不引也不报错：自己写一份同形状类型照样编译 |
| **S2** | **继承 trait / struct** | 有没有「认领」（见证） | 协议文件有 `impl Ops for ()`（见证）；class 有 `impl <C>Protocol for <C>` | 函数 `satisfies typeof apiGen.x` / `export const f: apiGen.F = …`；class `implements apiGen.X` | 见证是**可选的**：不写就没有比较对象，tsc 静默 |
| **S3** | **继承 `<C>Constructor`** | 类的构造面有没有认领 | 无独立概念（`fn new` 在 trait 里 ⇒ 缺它 E0046 必诊） | `typeof apiGen.X`（`export const X: typeof apiGen.X = class {…}`） | 同上：类值侧认领可选 |

（S3 的 `<C>Constructor` 不再有 `XConstructor` interface 名——`export declare class X` 一个声明同时给出
实例面与构造面，认领写成 `typeof apiGen.X`。）

**判据形态**：

- **词** `protocolUnlinked`；**category = `protocol`**（与两闸同组）；**severity = warn**（名字面仍由
  `apiUnfulfilled` / `apiUndeclared` 判）。
- **同词分指**（沿 `duplicatePath` / `outsidePath` 先例）：message 点明缺哪一条链接
  （`use`/`import` · `impl-trait` · `constructor`），并点名期望落在哪个文件。
- **元素锚点**（逐元素至多一条；与 `apiEntryMissing` 同层）。
- **读数预期（D25 保持 2/25 接线）**：23 个未接线元素会各出 1 条 S1 的 `protocolUnlinked`（warn）——
  真实的债读数（协议没进编译），不是缺陷。若嫌噪声，后续可裁「未接线不报 S1」；本轮照报。

### 4.4 分组与 `FixScope`（D22）

`category_of`（`api/check.rs:76`）**八值 → 七值**：

| 组名 | 成员（改后） | 变化 |
|---|---|---|
| `entry` | `apiEntryMissing` / `apiUnexpected` | 不变 |
| `contract` | `apiUnfulfilled` / `apiUndeclared` | `apiUnfulfilled` 原名 `apiMissing` |
| `relation` | `apiRelationMismatch` | 不变 |
| `reexport` | `apiShadowing` | 成员从 2 变 1（`apiRefMissing` 删） |
| `nesting` | `apiNestedCrossCrate` | 不变 |
| `protocol` | `protocolForeignDep` / `protocolUndeclaredDep` / **`protocolUnlinked`** | **新组** |
| `doc` | `docMissing` | 不变 |
| ~~`constructor`~~ | — | **随 `apiConstructorDeclared` 删** |
| **`api`**（原 `schema`） | `apiMissing` | **改名**（「统一到 api」） |

`FixScope`（`drift/report.rs:228`）：**九值不变，只改名 `Schema` → `Api`**（线词 `schema` → `api`）。
`api_fix_scope` 的 match 臂随之：`apiMissing`（原 `SchemaMissing`）→ `FixScope::Api`；
`apiUnfulfilled` / `apiUndeclared` / `apiUnexpected` / `apiShadowing` / `apiMissing` 同归 `Api`；
两新闸按事实归属分派（`protocolForeignDep` → `Api`；`protocolUndeclaredDep` → `RelationApis`）；
`protocolUnlinked` → `Api`（协议面）。

**要改的注释**：`api/check.rs:72-74` 那句「MUST NOT 为『只剩一个成员的分组』做合并或改名」必须改写
——本轮正是把单成员组 `schema` 改名 `api`。

**消费面**：前端读 `finding.category` 是开放字符串集（`contract-panel.tsx:215` 起，零前端词表、
按 `data-category` 渲染 chip）⇒ 改名只动后端 + 夹具。`api/mod.rs:484 def_shape` 的 `reexport` 是
**形状名**（`ArchiInterfaceAsset.categories`），与判据分类无关，不动。

---

## 5. 抽取与检查机制

### 5.1 scan：`.i.*` 不再被跳过（D29）

今天 `scan/mod.rs:181`：`if is_generated_file_name(&rel) { continue; }`。**改成读**：

- `.i.*` 照常产出依赖事实（imports / exports）——协议文件的 `use` / `import` 就是那个元素**声明出来的对外依赖**
  （R1a 要求它只指向别的元素的 i 文件 ⇒ 落在元素间，正好是手写 relation 的「事实侧」）。
- `is_generated_file_name` 仍是**命名判据单点**（orphan 扫描 / 收录集识别 / 写闸射程），只是**不再当「跳过扫描」的开关**。
- **同源要求**：`scan::resolve` 的 Rust resolver 要能解 `crate::state::api_gen::{X}`（`#[path] mod api_gen`
  → `state.i.rs`）；`extract/rust.rs:34` 起已有 `#[path]` 定位，scan 侧须用**同一条**「模块树 → 文件」映射。
- 实测：今天 25 份 `.i.rs` 里只有 `use serde::…` / `use std::…`（archi / workflow / state 抽查）
  ⇒ **读它们不新增元素间边**；跨元素边等新协议写出来（`use crate::…::api_gen::…`）。

### 5.2 extract：两个集合，各读各的（D29）

**① 实现导出集**（今天的 `extract_element`）——**排除协议文件**

- 现象：`#[path = "lib.i.rs"] mod api_gen;` 让 mod 树走进协议 ⇒ 协议里的 `pub trait Ops` / `impl Ops for ()` /
  常量被当「实现导出」⇒ 协议自证 → `apiUnfulfilled` 喂满。
- 改：抽实现导出集时跳过协议文件（`.i.*` / `mod api_gen` 指向的文件）。

**② 协议声明集**（新面）——**只读协议文件**

| 语言 | 读什么 |
|---|---|
| Rust | `pub trait Ops` 的每个方法 = op（返回 `impl Future<…>` 判 async）；`pub struct/enum/type` = type；`impl Ops for ()` / `impl <C>Protocol for <C>` = **见证**（不进导出集，供 S2 用） |
| TS | `export declare function / const / class` = op（**今天 `extract/ts.rs:978/1012` 跳过 `declare` 与无体函数——反过来只认它们**）；`export interface / type` = type；`satisfies typeof apiGen.x` = 见证（S2/S3）；`import type * as apiGen from './x.i'` = 链接（S1） |

抽取产物与实现侧**同构**（`ApiSymbol`）⇒ 判据继续用同一条 `check`（零第二套比较器）。

**与两闸同源（§4.3.1）**：`protocolForeignDep` / `protocolUndeclaredDep` 的输入正是「读 i 文件」得到的
import 事实 + relation 名单 ⇒ 5.1/5.2 是它们的前置。

**三个副作用**：① `pub use api_gen::*;`（已接 2 crate 的 host）——glob 事实只在**元素对**（pair）上出
`globImport`（`drift/mod.rs:477`），`api_gen` 属于自己元素 ⇒ 不成 pair ⇒ 不入该判据（实现时确认）；
② 旧 `.i.rs` 只有 `use serde::…` ⇒ 存量零新增边；③ `.i.ts` 同（且射程同：TOML 收录集内的 .i 文件）。

### 5.3 写闸：只查语法 + 命名（D31）

**今天的写闸**（`infra/agent/src/sdk/tools.rs`）：

```
write()  :652  validate_interface(root, &path, &content)?   → 失败即 Err，零落盘
edit()   :701  validate_interface(root, &path, &updated)?   → 同上
validate_interface() :722
    ├─ schema_target_fqn(root, path)   ← <root>/<models 目录>/**/<叶段>.schema.json
    └─ archi::validate_schema(&fqn, content)  ← 9 道闸（JSON 语法 / $id·title / 键空间 / 形状 /
                                                mirror / $ref 前缀 / 顶层键 / verify / verify_defs / mutates）
回执加一行「接口已校验」（INTERFACE_VERIFIED_NOTE）
```

**改后的写闸：语法 + 命名（单文件，零模型）**

| 面 | 判什么 | 复用单点 |
|---|---|---|
| **射程识别** | 文件名 `<主干>.i.rs` / `<主干>.i.ts`（**命名判据**，不是 TOML 收录集——收录集要读模型） | `scan::is_generated_file_name`（§5.1 单点；**MUST NOT 按 TOML 收录集判**） |
| **语法** | Rust：`syn::parse_file` 通过；TS：oxc `Parser` 通过 | `api/extract/rust.rs:72`、`api/extract/ts.rs:184` 的两个 parser（**同一份**） |
| **命名** | ① 协议 trait 名必须 **`Ops`**（D2）② 有 `fn` 声明就必须有 `pub trait Ops` ③ 类型 `PascalCase` / 函数方法 `snake_case`（Rust）；TS 成员写 `public`、constructor 不写 `public`（T5）④ 文件内**不得重名** | `api/naming.rs`（新 `verify_protocol`） |
| **不查** | 跨元素 `use` 在不在 relation（`protocolUndeclaredDep`）· 是否指向非协议文件（`protocolForeignDep`）· 有没有接线（`protocolUnlinked`）· 与代码对账（`apiUnfulfilled` / `apiUndeclared`）· 头块是否最新（`unformatted`） | — |

**失败形态照旧**：候选正文不合格 ⇒ `Err`（带 `file:line`）+ **零落盘**（`create_dir_all` 排在闸之后）。
**回执**：`INTERFACE_VERIFIED_NOTE` → 「协议已校验」。

| 项 | 今天 | 改后 |
|---|---|---|
| 射程 | `<models 目录>/**/<叶段>.schema.json` | 文件名 `<主干>.i.rs` / `<主干>.i.ts` |
| 判据 | 9 道 schema 闸（含 `$ref` 前缀这类**跨元素**校验） | 语法 + 命名（单文件） |
| 回执 | 「接口已校验」 | 「协议已校验」 |
| 跨文件 | 无（schema 自足） | 显式放到轮末 `archi_check`（§5.4） |

### 5.4 轮末工具检查：跨文件与关系（D31 后半）

没查的五样「一轮文件写完后单独跑一次工具」：

```
一轮写盘（write / edit，逐份只过「语法+命名」闸）
        │
        ▼  （一轮结束，或改完协议后手动）
archi_check（agent 工具）／ archi_api_check（IPC）→ 12 判据
        ├─ apiFindings errors 非空 ⇒ passed = false（红）
        └─ unformatted 非空 ⇒ 提示跑 archi_contract(action = "format") / archi_api_format
```

**为什么这样切**：`protocolForeignDep` / `protocolUndeclaredDep` 要 relation 名单（另一个文件，且模型可能本轮
也在改）；`protocolUnlinked` / `apiUndeclared` 要抽实现侧导出集（跨文件）。写闸是**逐文件、同步、即时**的面，
读不了第二份文件 ⇒ 留在轮末工具检查（与今天 `archi_check` 的角色一致）。

`archi_api_check`（IPC）出参：`{ meta, unformatted, orphaned }`（D15 口径）；**对账通过 = 既有 `passed`**
（`errors` 空 ∧ `model.structuralErrors` 空）；`protocolUnlinked` 属 warn ⇒ 不红。

### 5.5 接线：保持 2/25（D25）

| 数 | 值 |
|---|---:|
| crate 总数（含根 `src-tauri` 的 `dev-team`） | 18 |
| 有 `.i.rs` 的 crate | 16 |
| `.i.rs` 份数 | **25**（orchestration 独占 10 份） |
| 已接线（`#[path] mod api_gen;`） | **2**：`crates/core/archi`、`crates/infra/archi` |
| 见证总数 | **195**（41 条 async 在 Shell，1 条在别处） |

已接线两处的原样（可直接照抄）：

```rust
// crates/core/archi/src/lib.rs
#[path = "lib.i.rs"]
#[allow(dead_code)]
mod api_gen;
#[allow(unused_imports)]
pub use api_gen::*;
pub mod api; …
```
```rust
// crates/infra/archi/src/lib.rs
#[path = "lib.i.rs"]
mod api_gen;
pub use api_gen::*;
mod report;
mod runner;
```

**接线三步（最小档，例：`notification` —— 纯类型、零 op）**：① `lib.rs` 加 `#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;`
② 删 `lib.rs` 里重复的 7 个类型定义（协议 = 唯一真身）③ `impl Notification {}` / `impl Hub {}` 原样不动。
有 op 的元素还要 `pub trait Ops` + `impl Ops for ()` 见证（§2.2 的 `run/mod.i.rs` 样例）。

**`#[path]` 写在哪里（一个 crate 10 份 `.i.rs` 的实例：orchestration）**：

```
crates/core/orchestration/src/
  lib.rs          ── #[path = "lib.i.rs"]          mod api_gen;   (crate 根)      ← 0 同名冲突
  state.rs        ── #[path = "state.i.rs"]        mod api_gen;                   ← 12 冲突
  port.rs         ── #[path = "port.i.rs"]         mod api_gen;                   ← 34 冲突
  ask.rs / finish.rs / steps.rs / transcript.rs …（各一行，1/1/1/0 冲突）
  control/mod.rs  ── #[path = "mod.i.rs"]          mod api_gen;                   ← 3 冲突
  protocol/mod.rs ── #[path = "mod.i.rs"]          mod api_gen;                   ← 0
  run/mod.rs      ── #[path = "mod.i.rs"]          mod api_gen;                   ← 0
```

`#[path]` 是**字面量**（Rust 属性不能求值），故每处写法恒为**文件名**（同目录零 `../`）；等值性由
`paths_test` 断言（archi 的既有做法：那一行字面量 == `paths::generated_path(...)` 的 basename）。

**全量接线一上来就撞的三类硬伤（拿 Shell 举例）**：`Backend.Shell` 入口 `src-tauri/src/lib.rs`，其 `lib.i.rs`
有 **101 项 / 73 条 `const _:` 见证**：

| 类 | `.i.rs` 声明 | 手写实现 | 差异 |
|---|---|---|---|
| **async** | `pub type ArchiGraph = fn(&str) -> Result<serde_json::Value, String>;` | `pub async fn archi_graph(root: String) -> Result<ArchiGraph, String>` | 同步 fn 指针 vs async（**E0308**） |
| **形参** | `pub type ReadFile = fn(&str, Option<i64>, Option<i64>) -> …;` | `pub fn read_file(path: String, offset: Option<u64>, limit: Option<u64>)` | `&str` vs `String`；`i64` vs `u64` |
| **数值** | `pub type CodeStats = fn(&str, i64) -> Result<CodeStatsReport, String>;` | `pub fn code_stats(root: String, depth: u32)` | `i64` vs `u32` |
| **Tauri 托管态** | `pub type ListWorkspaces = fn(serde_json::Value) -> …;` | `pub fn list_workspaces(stores: State<'_, WorkspaceStores>)` | `State<'_, T>` **协议词汇表达不了** |

**同名冲突面**：12 份 `.i.rs` 与宿主文件撞名，**合计 85 处**（接线即 `E0428`）：`orchestration/port.i.rs` 34 ·
`core/config/lib.i.rs` 14 · `orchestration/state.i.rs` 12 · `notification/lib.i.rs` 7 · `exec` 5 · `control/mod.i.rs` 3 ·
`watch` 3 · `agent-runtime` 2 · `vcs` 2 · `ask`/`finish`/`steps` 各 1。解法：删宿主同名手写定义，改用 `api_gen` 的
类型（**不是**改 `.i.rs`）。

**三档选项（实测切法）**：

| 批 | 谁 | 见证 | 冲突 |
|---|---|---:|---:|
| 第一批 · 纯类型（无 op） | `notification` / `config` / `orchestration/{state,port}` | 0 | **67** |
| 第二批 · 同步 op | 其余 20 份（archi 11、checks 18、foundation 16、workflow 11、agent 2、agent-runtime 9、exec 17、store 1、vcs 2、watch 1、checks-runtime 3、archi-runtime 3、orchestration 余 8 份） | 122 | 18 |
| 第三批 · Shell | `src-tauri/src/lib.i.rs` | **73**（41 async） | 0 |

**裁定（D25）：保持 2/25，已接的以「能通过编译」为准**——不新增 `#[path] mod api_gen;`；`core/archi` 与
`infra/archi` 继续接，标准是 `cargo check` / clippy 干净。四条后果：

| 面 | 后果 |
|---|---|
| **编译器闸射程 = 2 个 crate** | 只有 `core/archi`（11 见证）与 `infra/archi`（3 见证）被编译器检查；**25 份里 23 份、195 条见证里 181 条**无编译期兑付 ⇒ **判据面（`apiUnfulfilled` / `apiUndeclared`）仍是主闸** |
| **存量接口债不爆** | 上表 `&str` vs `String` / `i64` vs `u32` / async / `State<'_, T>` 都在未接线 crate 里 |
| **85 处同名冲突不在射程** | 「协议成唯一真身」的批量去重不做 |
| **`cargo fmt` 射程** | 已接 2 份是 rustfmt 固定点（现状）；其余 23 份不被 `cargo fmt --all` 收（无格式化回弹）⇒ §6.3 的「产物须为 rustfmt 固定点」只对已接两份成立 |

两条守则：① **已接两份改协议 = 必须过编译**（`cargo check -p archi` 干净）；② **未接的 `.i.rs` 只是「声明面
资产」**（无 `mod api_gen` 路径可写，编译器零覆盖，判据是唯一守卫）。

⚠️ **两闸射程 ≠ 接线**：`protocolForeignDep` / `protocolUndeclaredDep` 的射程是 **TOML 收录集（25 份全算）**，
与「有没有 `#[path] mod api_gen;`」无关 ⇒ 未接的 23 份照样受两闸管（它们会在「协议 `use` 了别元素但关系没
声明」这类事上**先于编译器**报）。

### 5.6 TS 半边：保留并一同改造（D19）

**wpsweb `client/app` 样本实测**（503 个 `.i.ts`：181 已跟踪 + 20 staged）：

| 事实 | 数 | 含义 |
|---|---:|---|
| `archi-api` 旧生成器产物（有「生成于 archi-api 0.1.0 · common.json@sha256」头，`export interface` + `export const <C>: apiGen.<C>Constructor = class …`） | 20（全部 staged） | 旧生成物形态，本轮要退役的正是它 |
| 手写 `.i.ts`（`export interface IXxx` 具名导出） | ~161 | **i 文件作「接口声明文件」在真实大仓已被使用**：`import type { IWorksheet } from './worksheet.i'` |
| 手写 `.i.ts` 内 `import type` 指向 | 63 → `.i` 文件；**190 → 非 `.i` 实现文件** | 现实手写 `.i` 会引实现文件的类型 ⇒ 与 R1a 冲突；**D21 的射程天然排除**（§4.3.1） |
| `.i.ts` 里的值导出 | 有：`export const IMyService = createDecorator<IMyService>()`、`export const enum …` | 「i 文件只有类型」不成立 |
| `export declare` 出现 | 仅 2 处（`export declare type IXxx = void`） | 我们的 `export declare function/const/class` 是**新的**，旧样本无先例 |

**改造清单**：

| 面 | 现状 | 改造 |
|---|---|---|
| `api/emit/ts.rs`（679 + 测试 3758） | 渲染 `.i.ts` 生成物 | 渲染退役 → 并入 `archi_api_format` 的头注释规则（TS 常量切片） |
| `api/extract/ts.rs`（1465 + 测试 1804） | 跳过 `declare` / 无 body 函数（ts.rs:978/1012） | **反过来只认 `export declare function/const/class`** 为协议；`export interface/type` = type；`satisfies typeof apiGen.x` = 见证 |
| `paths::ts_import_specifier` | 生成 `export type { … } from '<specifier>'` | 留用：`import type { X } from './y.i'` → 目标元素协议地址 |
| `GeneratedKind::TypeScript` | 生成物种类 | 保留（协议扩展名 `.i.ts`） |
| `check.rs:455` TS 出路文案 | 旧生成形态（`apiGen.<F>`） | 改新形态（`export declare` / `satisfies`） |
| `interface-detail.ts`（334 + 368） | 前端 `JSON.parse` 第二解析面 | **退役**（D30，§7.3） |
| `knip.json` 的 `ignore: ["src/**/*.i.ts"]` | 已有 | 保留 |
| 语料/测试 ~9.4k 行 | 旧形态钉死 | 随抽取/渲染改造重钉 |

---

## 6. 命令 `archi_api_format` 与知识（D14–D16 / D28）

### 6.1 知识分家（D14）

| 知识 | 落点 | 读者 |
|---|---|---|
| **协议写法**（作者须知）：Rust `trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare function/const/class`（成员 `public`、constructor 不写 `public`）/ `Promise<T>`（TS1040）/ `export` = 公共面 / `isolatedModules` 下 `export type` / 类型循环合法 | **`archi-knowledge.md`**（新增「TS 协议」+ Rust 协议节） | archi agent（写协议） |
| **实现侧须知**：接线、见证写法、lint 陷阱（T1/T2/T5/T6）、跨元素引用纪律、`pub(crate)` 私有状态 | **i 文件标准头注释**（`archi_api_format` 写，常量单一来源） | 实现者（change 相位）；archi agent 不背 |

⚠️ `archi-knowledge.md` 体量锚：`archi_knowledge_test.rs:193/204` 骨架 ≤ 9020 B / 全文 ≤ 9209 B ⇒ 加节同批重冻；
正说明实现侧知识放头注释省了这笔预算。

### 6.2 命令形态与 TOML 收录集（D15）

```
IPC         archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>
纯函数      archi_api_format_inner(root: &Path) -> Result<ArchiApiWriteOutcome, String>
agent 工具  archi_contract(action = "format")            ← 取代 "generate"
读面        archi_api_check 出参：{ meta, unformatted: Vec<String>, orphaned: Vec<String> }
              · unformatted = format_source(原文) != 原文
              · orphaned    = 盘上 .i.* 但不在 TOML 收录集（不删，只报）
              · 旧 mismatched → unformatted；旧 missing → 归 apiMissing
```

分层（沿既有纪律）：`core/archi/src/api/format.rs`（新，纯读盘零写盘）出 `Vec<GeneratedFile>` →
`infra/archi::api_artifacts::write_artifacts`（既有写盘单点：先比对后写、`unchanged` 不重写、越根复核、
非原子）→ `src/commands/archi/mod.rs` 薄包装（`check_root` → plans → 写盘）。

**TOML 收录集**（`protocol_addresses(root)` 单点；两闸射程与 `archi_api_format` 共用它）：

```
for element in model.elements:
    path 空 → 跳过 ｜ api = "none" → 跳过
    api = 显式路径 → 用它 ｜ api 省略 → entry 派生（generated_rel(entry, kind)）
                                  entry 缺失 / "none" → 跳过
→ 去重排序 → 只刷在盘的文件（缺 = apiMissing 判据的事，不造文件）
→ 地址非法 / 模型结构错 → Err，零写盘
```

### 6.3 规则管道（D16：R1 保持未来可选）

```rust
fn format_source(source: &str) -> Result<String, ApiError> {
    let mut text = source.to_owned();
    for rule in RULES { text = rule(text)?; }
    Ok(text)
}
const RULES: &[fn(String) -> Result<String, ApiError>] = &[header_block];   // 现在只 1 条
```

| # | 规则 | 时点 |
|---|---|---|
| **R0** | 头注释块（标记围栏） | **现在** |
| R1 | `use` 归组（std → 外部 crate → `crate::`） | 未来可选（D16） |
| **R2** | 定义按类别固定序（条内按名字字典序）：`enum` → `struct` → 其他 trait → `type` 别名 → `pub trait Ops` → `impl Ops for ()`；TS：`type` → `interface` → `declare class` → `declare function`/`const` | 未来（用户点名） |
| R3 | `trait Ops` 方法序 ≡ `impl Ops for ()` 见证序 | 未来 |
| R4 | TS imports 归 `vp fmt`（`sortImports: true`），本命令不碰 | 约定 |

**与语言格式化器的边界（实测）**：

| 事实 | 实测 |
|---|---|
| 仓库无 `rustfmt.toml` ⇒ 默认 `max_width = 100`、`reorder_imports = true`、`group_imports = Preserve` | `find` 零命中 |
| 两个 wired 的 .i.rs 是 rustfmt 固定点 | `rustfmt --check` exit 0 |
| 未 wired 的 .i.rs 不是固定点：`src/lib.i.rs` 30 行超 100 字符；`state.i.rs` 有尾空行差 | `rustfmt --check` 报 Diff |
| `server:check` = `cargo fmt --all`（写盘）+ clippy；`client:check` = `vp check --fix`（写盘）+ knip | package.json |
| `vp fmt`：singleQuote + sortImports；`ignorePatterns` 不含 `*.i.ts` | vite.config.ts |

⇒ **职责切分**：换行 / 缩进 / 空白归 rustfmt、vp fmt；**顺序 / 归组 / 头块归 `archi_api_format`**；二者可交换、
各自幂等（R1/R2 只搬整块，连带 `///`、`//` 注释与属性；产物须为 rustfmt 固定点）。按 D25 保持 2/25 ⇒
「产物须为 rustfmt 固定点」只对已接的 2 份成立。

### 6.4 头注释块（标记围栏）

```rust
// >>> archi-protocol-header —— 本块由 archi_api_format 维护，勿手改 >>>
//! `Backend.Core.Orchestration.Run` 的协议（手写真相：导出面 / 签名 / 类型的唯一持有者）。
//!
//! 实现侧须知
//! - 接线：入口 `crates/core/orchestration/src/run/mod.rs` 写 `#[path = "mod.i.rs"] pub mod api_gen;`
//! - 见证：本文件 `impl Ops for ()` 逐方法转发到实现（`super::…`）；签名不符由 E0053 报
//! - 实现：函数写在见证给出的路径上；类型只在本文件定义，实现侧 `use` 本文件
//! - 跨元素引用：只 `use` 别的元素的 i 文件（`…::api_gen::<名>`）；名字须在 relation `apis` / `types` 里
//! - async：声明写 `-> impl Future<Output = T> + Send`，实现侧写 `async fn`
//! - 私有状态：`pub(crate)` 字段（不进契约）
// <<< archi-protocol-header <<<
```

```ts
// >>> archi-protocol-header —— 本块由 archi_api_format 维护，勿手改 >>>
// `Desktop.X` 的协议（手写真相）。
// 实现侧须知
// - 见证写在实现文件：`import type * as apiGen from './x.i';` + `<名> satisfies typeof apiGen.<名>;`
//   （表达式语句；MUST NOT `const _: T = x` —— noUnusedLocals TS6133，`_` 前缀不豁免）
// - MUST NOT `typeof import('./x.i').x`（typescript/consistent-type-imports 报禁）
// - 只 import 真用到的类型名（未用报 TS6192 / TS6196）
// - 具名 type 导入与同名 `export const` 声明合并 TS2395 ⇒ 用命名空间 type 导入
// - 类型循环引用在 TS 合法
// <<< archi-protocol-header <<<
```

**幂等替换**：① 有标记 → 整段替换（含两行标记）② 无标记 → 文件最前 prepend 一块 + 空行 ③ start 多处 /
缺 end / end 在 start 前 → `ApiError::Contract`（坏块不猜）。

**知识常量单点**：两段头文本（实现侧须知）是 `api/format.rs` 的常量切片（Rust / TS 各一，带 `{fqn}` /
`{entry}` / `{stem}` 槽位）；改知识 = 改常量 + 跑一次命令 ⇒ 全仓同步。**MUST NOT** 把同一段话抄进
`archi-knowledge.md`。

### 6.5 失败面与触发面

| 事 | 行为 |
|---|---|
| 解析失败（Rust / TS 语法） | plan 阶段 `Err`（带 file:line），零写盘 |
| 标记行坏 | `ApiError::Contract`，点名文件与原因 |
| 模型结构错 / 地址非法 | `Err`，零写盘 |
| 缺盘的 i 文件 | **不造**（D15）——由 `apiMissing` 判据报 |

| 时机 | 谁 |
|---|---|
| archi agent 写完 / 改完某个 i 文件后 | `archi_contract(action = "format")`（一次全仓、幂等） |
| 架构页契约面板 | 「整理格式」按钮 → `archi_api_format` |
| 门禁 | 不写盘；`unformatted` 非空即 warn，不动 `passed` |
| 写闸 | 只判不写；提示「跑 `archi_api_format`」 |

### 6.6 旧生成面替换（D28：生成物机制 → 协议 ↔ 代码 对账）

**一句话**：渲染 / 写盘 / 三差这套**生成物机制整体退役**；留下的是**对账**——把「**协议文件声明的符号集**」
与「**实现代码的导出集**」两两对账。名字面沿用既有判据（`apiUnfulfilled` / `apiUndeclared` / `apiShadowing`）；
**新增软性继承面** `protocolUnlinked`（§4.3.2）。

| 旧面 | 处置 |
|---|---|
| `archi_api_generate`（IPC，渲染 + 全量写盘） | 已由 `archi_api_format` 取代（D15） |
| `archi_contract(action = "generate")` | `archi_contract(action = "format")`（D15） |
| `artifact_check` 三差 `mismatched / orphaned / missing` | `mismatched` → **对账 findings**（含 `protocolUnlinked`）；`missing` → `apiMissing`；`orphaned` 保留（盘上 `.i.*` 不在 TOML 收录集）；另加 `unformatted`（D15） |
| 零 diff 门（`archi_check` 的 artifacts 非空 ⇒ 提示重生成；`before_done` 自检） | **对账门**：`apiFindings` errors 非空即 `passed = false`（既有）；`unformatted` 非空 ⇒ 提示跑 `archi_api_format`（`mount.rs:445` 文案改） |
| `bootstrap` 双草稿（schema 骨架 + doc） | **退役**：「代码有、协议无」的读数已由 `apiUndeclared` 给出；协议是原生语言手写，`archi_contract` 只剩 `format` 一个 action |
| `ArtifactWriter` 端口（`archi::ArtifactWriter` / `ArchiArtifactWriter`） | **保留**（`archi_api_format` 经它写盘；`change_flow/mod.rs:214` / `exec/mod.rs:180` 两处注入不动） |
| agent 工具 `archi_generate` | 今日已无此名（`archi_contract` 承担） |

---

## 7. DTO 与 UI（D18 / D30）

### 7.1 `apiPath` 定名与 DTO 改形（D18 + D30）

**`ArchiElement.api: Option<String>`**（与同 DTO 的 `entry: Option<String>` 逐位同形）：
`None` = 省略（默认由 `entry` 派生）/ `Some("none")` = 明说尚未定义 i 文件 / `Some("<路径>")` = 显式地址。
`ApiStatus { Declared, None }` 枚举与 `ALL` 常量一起退休（前端业务代码不读 `api.status`，只有
`architecture-panel.test.tsx` 夹具里的 `status: 'declared'`）。

**`ArchiApiRef` 删 `status`、删 `generatedPath`、`schemaPath` → `apiPath`**（理由是它们形成了第三份复述）：

| 事实 | 改前由谁持有 | 改后由谁持有 |
|---|---|---|
| 「模型有没有承诺协议」 | `ArchiApiRef.status` **+** `ArchiElement.api`（同一个枚举，两份） | `ArchiElement.api: Option<String>`（唯一一份；`ArchiModuleDetail.element` 已带它） |
| 「协议文件在不在盘」 | `status` 从 schema 在盘推出（**不看模型**，与模型值已分叉） | `ArchiApiRef.apiPath` 非 `null` ⟺ 在盘（与 `contractPath` 同款「在盘才给串」） |
| 「三条路径」 | `contractPath` / `schemaPath` / `generatedPath` | `contractPath` / `apiPath`（两字段） |

```rust
// 改后
pub struct ArchiApiRef {
    /// **文档**（`<archi_models_dir>/<分层目录…>/<叶段>.md`）的 repo 相对路径（在盘才给串）
    pub contract_path: Option<String>,
    /// **协议**（TOML `api` 显式值，否则 `<入口目录>/<入口主干>.i.<ext>`）的 repo 相对路径（在盘才给串）
    pub api_path: Option<String>,
}
```

- **`generatedPath` 删**：它的位置就是协议默认地址（`generated_rel(entry, kind)`）；新形态下没有「生成物」。
- **`paths::schema_path` / `schema_rel` / `schema_fqn`** → `paths::api_path` / `api_rel` / `api_fqn`（30 处引用）。
- 后端投影（`api/mod.rs:833 ref_projection`）：`status` / `generated_path` 两行删，`schema_path` 改名 `api_path`。
- 前端 3 个消费点（`views/architecture/components/dashboard/architecture-node.tsx`）：
  `docFilesOf` 的 `schemaPath` → `apiPath`（title「接口契约」→「协议」）、`generatedPath` 分支删；
  `ApiPanel` 的 `schemaPath` / `generatedPath` 两个 prop 合成一个 `apiPath`；`architecture-panel.test.tsx` 的
  `status: 'declared'` 夹具整批改。

### 7.2 `ArchiInterfaceAsset` → 「i 文件信息」（D30）

**字段面保留，来源从 `.schema.json` 换成 i 文件**（依然解析 `ops` / `classes` / `types` / `reexports`）：

| 字段 | 今天（schema.json） | 改后（i 文件） |
|---|---|---|
| `path` | `<叶段>.schema.json` | 协议地址（= `apiPath`：TOML `api` 显式值，否则 `entry` 派生） |
| `present` / `bytes` | schema 在盘 / 字节 | i 文件在盘 / 字节 |
| **`ops`** | `properties` 带 `x-function` 的键 | **Rust**：`pub trait Ops` 的方法名；**TS**：`export declare function` 名 + `export declare const`（函数值）名 |
| **`classes`** | 带 `x-class` 的条目键（全仓仅 `Notification` 1 例、`x-static` 1 处） | **TS**：`export declare class` 名；**Rust**：A 形态无 class 词汇 ⇒ 空数组 |
| **`types`** | `$defs` 本地定义键 | **Rust**：`pub struct` / `enum` / `type` 别名；**TS**：`export interface` / `export type` |
| **`reexports`** | 透传条目键 | **Rust** `pub use …::X;` 的 X；**TS** `export type { X } from './y.i'` 的 X |
| `categories` | `$defs` 形状分布（8 种形状名） | **要重定**（schema 形状词汇没了）：建议**删**（见 7.4） |
| `abstract_note` | 三句常量（「接口未写（`.schema.json` 不在盘）」等） | 措辞改 i 文件版（「协议未写（i 文件不在盘）」等）；三句结构不变 |
| `reexported_as` | 祖先 schema 的 `$ref` 一跳再导出别名 | **要重定**：改读祖先 i 文件的 `use` / `pub use` 名，或删（见 7.4） |

**来源单点**：这四数组 MUST 来自 §5.2 的「协议声明集」抽取，MUST NOT 在 `dto.rs::interface_asset` 里另写
一份词法扫描（两份定义 parser 必分叉）。

### 7.3 接口页不删；详情抽屉 → 「类型代码 + 注释片段」（D30）

| 页签（今天 3 个） | 数据源 | 处置 |
|---|---|---|
| 「属性 / 签名」 | `lib/interface-detail.ts`（334 行，JSON.parse schema → `FunctionView` / `FieldView` / `TypeShape`） | **退役**（schema 没了，无源）+ `interface-detail.test.ts` 同退 |
| 「类型代码」 | `lib/interface-snippet.ts`（64 行，从生成物抽段落） | **保留改造**：改从 i 文件（`apiPath`）抽「类型代码 + 注释片段」 |
| 「被引用」 | `DependenciesPanel`（`callers` + `reexportedAs`） | 保留 |

**`interface-snippet.ts` 的 pattern 按 native 重写**（今天的 `declarationPatterns` 认旧形态：`pub struct|enum|trait|type X`
/ `export interface|type X` / `impl X` / `const _: X`）：

| kind | 新 pattern |
|---|---|
| op（Rust） | 在 `pub trait Ops { … }` 块内找 `fn <name>(` 那一行 ⇒ 连同其 `///` 注释块（**不是**顶层声明） |
| op（TS） | `export declare function <name>` / `export declare const <name>` |
| class（TS） | `export declare class <name>` |
| type | `pub struct|enum|type <name>`（Rust）/ `export interface|type <name>`（TS） |
| reexport | `pub use …::<name>;` / `export type { … <name> … } from '…'` |

`functionAlias` / `candidateNames` 里的旧伴生名（`<C>Protocol`、`<C>Constructor`、`<F>`）退役（A 形态无
`XProtocol` trait 与 `XConstructor` 接口）。**改后抽屉 = 类型代码 + 注释片段（新主体）+ 被引用。**

### 7.4 文件面小结 + 三个小口径

| 文件 | 量 | 处置 |
|---|---|---|
| `views/architecture/lib/interface-detail.ts` + test | 334 + 368 | **退役** |
| `views/architecture/lib/interface-snippet.ts` + test | 64 | 保留，pattern 改 native |
| `views/architecture/lib/surface-items.ts` + test | 72 | 保留（仍读 4 数组） |
| `components/dashboard/api-panel.tsx` + test | 239 | 保留；props `schemaPath`/`generatedPath` → `apiPath`；`SummaryLayer` 随 `categories` 去留 |
| `components/dashboard/api-item-drawer.tsx` + test | 493 | 保留；删「属性 / 签名」页签；「类型代码」改读 `apiPath` |
| `components/dashboard/architecture-node.tsx` | — | `docFilesOf`：`schemaPath` → `apiPath`；`generatedPath` 分支删 |
| 后端 `dto.rs::interface_asset` | — | 重写：读 i 文件，四数组来自 §5.2 的协议声明抽取 |

**三个小口径（D30 的实现细节，建议如下）**：

| 小项 | 建议 |
|---|---|
| `categories`（形状分布徽章） | **删**（schema 形状词汇没了；前端 `SummaryLayer` 一并删，徽章的价值被四数组分组替代） |
| `reexported_as` | **改读祖先 i 文件的 `use`/`pub use` 名**（§5.1 扫描事实，同口径）；嫌重则删（「被引用」仍有 `callers`） |
| Rust 的 `classes` 数组 | **保持空**（A 形态无 `x-class`；`pub struct X` + `impl X` 归 `types`） |

---

## 8. 信息缺失审计（D13：全部接受）

**实测 35 份 schema（~1.1 MB）**：native 基本是 schema 的超集，真丢只有三项。

### 8.1 真丢（已接受）

| # | 丢什么 | 量 | 说明 |
|---|---|---:|---|
| L1 | 可选/可空四象限 → `Option<T>` 单轴 | 716 字段 | 2097 字段分布：req+plain 1161 / opt+plain 373 / opt+null 267 / req+null 76 / 任意 JSON 220。「键恒在可为 null」与「键可缺省」不可分。**现有 `.i.rs` 生成物早已塌**（Rust emit 全出 `Option`）；仓库既有纪律 = 「null ≡ 缺省」 |
| L2 | 参数 / 返回级说明无原位 | param 133 + return 53 | `///` 挂参数 = 编译错（`documentation comments cannot be applied to function parameters`），普通 `//` 可以。文本不丢（行内 `//` 或折进方法 `///`），丢机器可定位的附着位；133 条大头是「真身是 …」——原生类型写出即消失（增益） |
| L3 | `default` 1 处 + 真数值界 6 处 | 1 + 6 | default：`$defs.ModelLevel` `"high"`。数值界 166 对里 **160 对是位宽编码**（(0,u64::MAX) 107；(0,u32::MAX) 51；i32 1；u8 1）——原生整型更准。真界 6 处：(0,100) 四个覆盖率阈值 ＋ (1,u32::MAX) 两个 attempts/max_attempts ⇒ 注释或 newtype |

### 8.2 形式变了、信息没丢

| schema 里 | 量 | native 写法 |
|---|---:|---|
| `description` | 2476 | `///` |
| `$comment`（写者纪律） | 140 | `//` |
| `x-common.note` | 202（param 133 / return 53 / def 16） | 大半消失（「真身是 `Arc<dyn …>` / `&Path` / `Duration` / `State<'_, …>` / `AppHandle` / `Channel<…>`」直接在类型位写出，增益）；余下文本进注释 |
| `x-function`: `async` 42 / `throw` 90 / `owner` 65 / `params` | — | `impl Future` / `Result<T,E>` / impl 里的路径 / 方法参数名 |
| `oneOf` 100（**全 const 分支**）+ `const` 439（**全 str**） | 100 / 439 | `enum`（变体 `///` 保留） |
| `anyOf` 140：null+other 84 / null+ref 52 / **other+ref 4** | 140 | 前两类 `Option<T>`；后 4 条 `validate` 返回 `X \| string` → `Result<X, String>` |
| `additionalProperties`：dict 18 / **true 1** | 19 | `BTreeMap<K,V>` / `serde_json::Value` |
| `title` 46、`$id` 35、`$schema` 35 | — | 身份由路径 + trait 名承担 |
| `x-class`/`x-constructor`/`x-static`/`mutates`/`examples`/`format`/`enum` | **全 0** | 词汇在、本仓没用 |

### 8.3 分类规则要重定（不是丢）

- **内部定义**：`$defs` 508 条里 **152 条未在 `properties` 出现**（内部类型）。schema 靠「是否在 `properties`
  出现」判；native 靠可见性关键字（Rust 非 `pub` / TS 不写 `export`）——零约定。
- **导出面**：schema = `properties` 键集；native = trait `Ops` 方法（Rust）/ `export declare` 项（TS）+ `pub` 类型。
- **`$ref` 三条跨元素约束**：schema 靠 `apiRefMissing`；native 靠编译器 + 红线两闸（§4.2 / §4.3.1）。

---

## 9. 批次与边界（D26 / D32 / D33 / D34）

### 9.1 一轮 change，数据在 change 外（D32 + D26）

| 在 change 内（规则 / 代码面） | 在 change 外（用户手改的数据面） |
|---|---|
| `api` 三态 + 默认地址派生（§3.1） · `outsidePath` 合并（§3.2） · 判据词表 12 值（§4） · `category_of` / `FixScope` 改名（§4.4） · `archi_api_format`（§6） · 对账 + `protocolUnlinked`（§6.6 · §4.3.2） · scan/extract 读 i 文件（§5.1 · §5.2） · `apiPath` / `ArchiInterfaceAsset` / 抽屉（§7） · 写闸语法 + 命名（§5.3） · 知识分家（§6.1） | 存量 35 份 `.schema.json` 的清理 · 30 条 `api = "none"` 的补写 · 新协议 `.i.rs` 的撰写 · 头注释块的首次刷写（`archi_api_format` 一次） |

- **一个 change**（不拆多轮）；交付物 = **规则上线**；数据不由 change 交（D26）。
- 落地后到数据清理前的读数：schema 在盘零 finding（无人读）、前端 30 元素缺省 api 静默（D24）、
  有 `entry` 的 62 个元素按新默认语义开始被读（§3.1 最后一条）。

### 9.2 文档资产：`models/**/<叶段>.md` 保留（D33）

- **不动**：35 份 `.md` 原位、原名、不迁目录（`models/` 目录结构不变；`decisions/0002` 的三资产统一目录论证无需重议）。
- `docMissing` 判据照旧；`ArchiApiRef.contractPath` 仍 = 文档路径（§7.1 两字段之一）。
- 与 §7.2 不冲突：`ArchiInterfaceAsset` 的四数组来自 **i 文件**（协议面），`.md` 是**文档面**，两者不混。

### 9.3 `#[derive(Serialize, Deserialize, specta::Type)]`：不要求、不限制（D34）

- **无判据**：不新增「缺 derive 报错」之类的检查；`verify_*` 系列不碰属性。
- **不写进知识**：`archi-knowledge.md` 的「协议写法」节与 i 文件头注释块**都不提 derive**。
- **红线边界**：derive 里的外部 crate（`serde` / `specta` / …）**不是** `protocolForeignDep` 的对象——
  该闸只判 `use`/`import` 是否指向「非协议文件」，std 与外部类型库本就允许（§2.5 R1a）；derive 宏路径
  **不进** R1a/R1b 的判定面（不是跨元素依赖边）。
- 由实现者按上下文自选（例：`NotificationLevel` 带 derive；纯内部类型可不带）。

---

## 10. 实测速查

| 主题 | 事实 | 工具 |
|---|---|---|
| Rust 声明面 | 自由 `pub fn f();` 无体 = **E0642**；无体只能 trait / `extern` / trait impl 方法 | rustc 1.95 |
| RPITIT | `fn f(x: &str) -> impl Future<Output = T> + Send;` + impl 里 `async fn` = 过、零告警；借用不必写 `+ '_` | rustc `-D warnings` |
| 见证 | `impl Ops for ()` 零告警；负向改返回类型 = **E0053** | rustc |
| async 旧形 | `pub type WalkRun = fn(…) -> ChangeRunStatus;` 绑不上 `async fn`（**E0308**） | rustc |
| TAIT | 类型别名里 `impl Future` 不稳（**E0562 / E0658**） | rustc |
| `Pin<Box<dyn Future>>` 别名 | 可用但见证需闭包；`+ Send` 会拒跨 await 持 `Rc` 的 async fn | rustc |
| 参数 doc | `///` 挂参数 = 编译错；`//` 可以 | rustc |
| TS declare | `export declare function/const/class` + `satisfies typeof apiGen.x` 过 tsc（strict + isolatedModules + noUnusedLocals） | tsc |
| TS 负向 | 返回类型不符 = **TS1360**；`declare async function` = **TS1040**；`const _` = **TS6133** | tsc |
| TS lint | `typeof import()` 被 `consistent-type-imports` 禁；`explicit-member-accessibility` 管 `.i.ts` | `vp lint` |
| rustfmt | 无 rustfmt.toml；wired 的 .i.rs 是固定点，未 wired 的不是 | `rustfmt --check` |
| 接线 | 25 份 `.i.rs` / 16 个 crate 有 / 2 个接 / 195 条见证（41 async 在 Shell） | 脚本 |
| 同名冲突 | 12 份 `.i.rs` 与宿主撞名 85 处（接线即 E0428） | 脚本 |
| 关系分档 | 182 条 relation：跨 crate 71（名字 407）/ 同 crate 15（名字 89，全在 orchestration）/ TS 端点 96；composite 端点 0 | 脚本 |
| 数据读数 | 64 元素（18 package / 40 module / 6 composite）；35 schema / 35 md；11 判据（旧）；181 op（139 sync + 42 async）/ 6 op reexport；`$defs` 508 条（152 内部） | 脚本 + grep |
| wpsweb 样本 | 503 `.i.ts`（181 tracked + 20 staged）：旧生成器产物 20 / 手写 ~161 / `import type` 190 条指向实现 | git |
| E0603 面 | 私有 `mod api_gen` ⇒ 同 crate 其他 mod 不可达（与项声明无关）；`pub use api_gen::*` 才出得去 | rustc 1.95 |
| lint 现状 | 根 `Cargo.toml` 无 `[lints]`；仅 vendored `specta-zod-patched` 有；`unreachable_pub` 全仓零命中 | grep |

---

## 11. 已否决提案（D35）：协议项可见性按 relation 检 `protocolVisibility`

> 留档（数据 + 实测）；**不实施**，理由在 §11.4。词表**仍 12 值**。

### 11.1 提案：按 relation 判四档 `pub`

**关系分档数据（实测）**：182 条 relation（端点全是 package/module，composite 端点 0）：
**跨 crate 71 条（名字 407）· 同 crate 15 条（名字 89，全在 orchestration 内）· TS 端点 96 条**。

协议文件是宿主的 `#[path]` 子模块（`state.rs` → `crate::state::api_gen`），四档语义：

| 声明 | 可见范围 | 谁需要它 |
|---|---|---|
| 无 `pub` / `pub(self)` | `api_gen` 自身（+ 后代） | 只在协议文件内部（trait 签名、见证） |
| `pub(super)` | 宿主模块子树（`crate::state` / `crate::run`） | 本元素自己的实现 |
| `pub(crate)` | 整个 crate | 同 crate 的其他元素（↔ 15 条） |
| `pub` | crate 外（经 `pub mod` 链 / 重导出） | 其他 crate 的元素（↔ 71 条） |

**判定式**（新判据 `protocolVisibility`，category `protocol`）：

```
needed = max(
  跨 crate relation 的 apis∪types 含此名 → pub
  同 crate relation 的 apis∪types 含此名 → pub(crate)
  本元素实现用到此名                     → pub(super)   # floor
  都没有                                → 私有（self）
)
declared(syn::Visibility) < needed → error（过窄）   declared > needed → warn（过宽）
```

**实测样例**（`Backend.Core.Orchestration.State`，同 crate 4 条 + 跨 crate 2 条）：
`ArchivePreflight` → needed `pub(crate)`；`ChangeRunSummary` → needed `pub`；`ChangeRunStatus` → needed `pub`；
`ChangeStepEdge` / `NodeKey` / `ChangeStepKind` → needed `pub(crate)`。

**要动的面**：`api/extract/rust.rs:1536 is_pub` 只认 `Public(_)`（`visibility_of` 只认 `Public` + `Restricted(crate)`）
⇒ 需补 `pub(super)` / `pub(self)` 两档；`api/extract/mod.rs:135 Visibility`（External / CrateOnly / Unused / TestOnly）
是**可达性投影**，另一轴，不动。

**三个坑**：① relation 只表达跨元素依赖 ⇒ 本元素实现自用不出现在名单里（退一步：floor 恒 `pub(super)`）；
② trait 方法没有可见性修饰符 ⇒ 只判顶层项，`trait Ops` 豁免；③ `pub(in <路径>)` 不在四档 ⇒ 不判。

### 11.2 两个口径：声明关键字 vs 有效可见性（rustc 实测）

| | (a) 声明关键字 | (b) 有效可见性 |
|---|---|---|
| 读谁 | 协议文件一份 | 协议 + 宿主 `mod api_gen` 可见性 + 重导出面 |
| 判 `ArchivePreflight`（needed `pub(crate)`，声明 `pub`） | 判「过宽」warn | 宿主若 `mod api_gen;` 私有且无重导出 ⇒ 同 crate 别的模块到不了 ⇒ 判「不可达」 |
| 判 `ChangeRunStatus`（needed `pub`，Shell 用） | 通过 | 宿主若私有且无 `pub use` ⇒ 跨 crate 实际到不了（E0603/E0422）；今天 archi 靠 `pub use api_gen::*;` 才 OK |
| 成本 | 一个文件 | 多读宿主一份 + 追一层 `use` |
| 误判 | 「声明对了但路被 `mod api_gen` 挡住」判成 OK ⇒ 假阴性 | 少 |

**实测（01）** 私有 `mod api_gen;` ⇒ 同 crate **别的模块**连路都不进去（与项声明无关）：
```
error[E0603]: module `api_gen` is private
1 | pub fn o() { let _ = crate::run::api_gen::CrateItem; }
2 | mod api_gen;   ← run/mod.rs:2
```
**实测（02）** 同一模块子树内（`run/walker.rs`）能看见 `pub(super)` 与 `pub(crate)` ✓。
**实测（03）** `pub(crate) mod api_gen;` ⇒ 同 crate 别的模块可见 ✓；`pub mod api_gen;` + `pub` 项 ⇒ 跨 crate 可见 ✓。
**实测（04）** `mod api_gen;` 私有 + `pub use api_gen::*;`（两个 wired crate 的真实形态）⇒ 别的 crate
`use archi::GeneratedFile;` 能编过（`crates/infra/archi/src/api_artifacts.rs:13`）——项被重导出到 crate 根。

| 宿主接线 | 项声明 | 同元素子树 | 同 crate 其他 mod | 别的 crate |
|---|---|---|---|---|
| `mod api_gen;` | `pub(super)` / `pub(crate)` / `pub` | ✓ | ✗ E0603 | ✗ |
| `mod api_gen;` + `pub(crate) use api_gen::{X}` | 任意 | ✓ | ✓ | ✗ |
| `mod api_gen;` + `pub use api_gen::*;` | `pub` | ✓ | ✓ | ✓ |
| `pub(crate) mod api_gen;` | `pub(crate)` | ✓ | ✓ | ✗ |
| `pub mod api_gen;` | `pub` | ✓ | ✓ | ✓ |

### 11.3 当时的建议（未采纳）

主体取 (a)（声明四档 vs needed，读一份协议文件）+ 补一条轻量宿主接线检查（`mod api_gen` 可见性 ≥ needed
最高档，否则判「不可达」＝实测 01 的 E0603 面）；不做全量传递闭包。

### 11.4 否决（D35）：不做 pub 检查，Rust 侧交给 `unreachable_pub`

1. **TS 没有类似特性**——`export declare` 是二值（导出 / 不导出），没有四档；把 `protocolVisibility` 做成
   Rust 专属判据会让协议判据在两个语言间不对称。
2. **Rust 侧需要的话，代码仓自己开 `unreachable_pub` lint**——rustc 的 lint（allow-by-default），语义正是
   「`pub` 项能不能从 crate 外到达」（有效可见性 = (b) 口径），编译器算，比手写判据准且零维护：

   ```toml
   # 某 crate 的 Cargo.toml（或 workspace 级）
   [lints.rust]
   unreachable_pub = "warn"        # 或 "deny"
   ```
   ```rust
   #![warn(unreachable_pub)]   // 或 crate 根（lib.rs / main.rs）
   ```

   **本仓现状**：根 `Cargo.toml` **无 `[lints]`**；只有 vendored 的 `crates/tools/specta-zod-patched/Cargo.toml`
   有 `[lints.clippy]` / `[lints.rust]`（`missing_docs` / `unsafe_code` / `unexpected_cfgs`）；`unreachable_pub`
   **全仓零命中** ⇒ 要开就新开，不在本变更交付物内。

**否掉之后**：词表仍 12 值（`protocol` 组仍三成员）；可见性由写者按 relation 自己拿捏——`relation.apis ∪ types`
已经是公开名单（D11 oracle），写错由编译器（接线的两份）或 `unreachable_pub`（若开启）兜。

---

## 12. 历史决策（压缩）

- **WIT 方案已放弃**（上一轮）：`.dev-team/explores/wit-replace-schema-json.md` 调研过 WIT 替换 schema
  （包划分 / 导出面含 use / optional 塌缩 / resource+stream 等）；本轮改走「原生语言」路线——WIT 的实测数据
  （42 async、202 note、19 跨文件 ref、716 字段四象限、152 内部定义）在 §8 复用。
- **A vs B（async 两形）**：B = `BoxFut<'a,T>` 私有别名 + `fn` 指针 + 闭包见证（编译过）；A = trait RPITIT。
  裁 **A**（「尽量借助语言原生的推荐，额外规则都会变成上下文成本」）。
- **① 曾考虑新键 `protocol`** → 裁「沿用 `api`，规则同 `entry`」。
- **边界 1（前端 29 元素无 entry）** 曾列三选（补 entry / 显式 api 路径 / 全 `api = "none"`）→ 裁 **③**（语义）。
- **命令名**：曾叫 `archi_api_stamp` → 定名 **`archi_api_format`**（未来要承载统一格式）。
- **`ArchiApiRef` 曾用 `protocolPath`** → D30 定名 **`apiPath`**。
- **R1（use 归组）**：保留在规则管道未来位（D16），现在只 R0。
- **信息缺失审计（L1–L3）**：接受，不再追（「不要只考虑当前仓库已有的场景」——§2.4 的跨语言声明面论证即此）。
- **D27**：曾作为「数据面不动」的独立裁定，已并入 **D26**（编号跳过）。
- **§11 提案（`protocolVisibility`）**：调研→否决（D35）。
