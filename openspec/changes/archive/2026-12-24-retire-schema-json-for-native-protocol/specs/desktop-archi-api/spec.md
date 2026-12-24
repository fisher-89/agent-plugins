## MODIFIED Requirements

### Requirement: 契约资产形态与唯一手写真相

模块资产 SHALL 仍按**三份分工**落位，每份只回答一个问题，MUST NOT 相互兼答（**本变更换的是资产②的载体**）：

| # | 资产 | 载体 | 结构 | 回答的问题 |
|---|---|---|---|---|
| ① | 文档 | `<archi_models_dir>/<分层目录…>/<叶段>.md` | **无结构**（段落自定） | 跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景 |
| ② | 协议 | **包原生语言文件**：`<入口主干>.i.rs` / `<入口主干>.i.ts`（**手写真相**，只声明不实现） | 该语言的原生声明语法（Rust `pub trait Ops` + `pub struct/enum/type`；TS `export declare function/const/class` + `export interface/type`） | 这条边跨过去时接触面长什么样 |
| ③ | 拓扑 | `<archi_graph_model_dir>/NN-<域>.toml` | TOML（强结构，见 `repo-archi-model`） | 谁在谁的里面、谁依赖谁 |

- **协议文件的地址由模型 TOML 的 `api` 字段给出**（三态，字段定义归 `desktop-archi-model`）：省略 = 由 `entry` 派生默认地址（`paths::api_rel(entry, kind)` = `<入口目录>/<入口主干>.i.<ext>`，与今天的生成物落点公式一字不差）；`"none"` = 显式标记尚未定义 i 文件（零判据）；单条 repo 相对源文件路径 = 显式地址。协议**不落 `<archi_models_dir>`**——它随入口同级（与实现同目录、同主干），文档仍是统一目录。
- **协议是接口的唯一凭据，零 md 回落**：读面（判据 / 对账 / 投影）SHALL 只从协议文件取接口事实，MUST NOT 解析 md 的 fenced json。协议地址可派生而 i 文件不在盘 ⇒ 判一条 **`apiMissing`**（warn，新占位：旧 `schemaMissing` 腾出的词位）；`api = "none"` ⇒ 无协议面期望、零本值；协议文件在盘而声明集为空（空 `pub trait Ops {}` 等）⇒ 合法「已声明的空」、零判据。
- **`<叶段>.schema.json` 停读停写（本变更）**：它不是任何判据 / 对账 / 生成物 / 检索语料的输入，也不再由任何代码路径读取或写出。本变更**不删盘**（D26，数据清理在 change 之外），盘上存量只是**死文件**；续存期 MUST NOT 被读成「接口真相」（新旧判据不得双读）。
- **文档无结构**：`<叶段>.md` MUST NOT 被任何解析器赋予段语义——零 `##` 段名白名单、零段数约束、零 fence 义务、零 H1 校验。文档是**产品面**：架构页右栏「文档」段直接把路径交给 `FileViewerBlock` 渲染给用户读，故它 MUST 可读、MUST 只留语义，且以**跨 api 视角**写、不按单个接口叙事：内容要点为定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界）/ 模块内共识 / 关键状态、枚举与配置 / 特殊场景（条件 → 反应）；段名与段数自定，有则写、无则省。单个 api 的语义与约束写进协议文件的文档注释（Rust `///`；TS 注释），类型与签名形状由协议声明承载。文档写业务功能与注意事项，不写协议语法（`trait Ops` / `export declare` 写法 / 写闸 / 头注释块等）。
- **名字清单的唯一持有者是协议文件**：Rust = `pub trait Ops` 的每个方法（op）+ `pub struct` / `enum` / `type`（type）+ `pub use …::X;`（reexport）；TS = `export declare function`（op）/ `export declare class`（class）/ `export declare const`（op，函数值或类构造面认领）/ `export interface` / `export type`（type）/ `export type { X } from './y.i'`（reexport）。**内部定义**（旧 `$defs` 里未在 `properties` 出现的条目）零约定：Rust 非 `pub` / TS 不写 `export` 即内部。文档 MUST NOT 枚举导出名 / 签名 / 类型形状（只有 prompt 与知识文本承载，零机械闸）。
- **`api` 字段只表达资产②的存在意图（三态）**：`api = "none"` 而协议 i 文件在盘 ⇒ `apiUnexpected`（P1，自相矛盾）；`api = "none"` 而 i 文件缺 ⇒ 零 `apiMissing`；`api` 省略且无可用 `entry` ⇒ 派生不出协议地址 ⇒ 静默（零 `outsidePath` / 零 `apiMissing`，D24）。
- **`doc` 字段保留但零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它；保留是为了外部工作区写了 `doc` 不突然变成 `unknownField` 结构错。`api = none` 元素的入口文档仍可由它声明，`archi_module` 照原样投影——那是呈现事实，不是判据。**文档债的判据是派生路径**（`docMissing` 只看 `<archi_models_dir>/<分层目录…>/<叶段>.md` 在不在盘），与 `doc` 字段无关。
- **接口面启用判据已退役**：判据面 MUST NOT 有「接口面是否启用」这一层，全部 `path` 非空元素恒参与判据。冷启动态不是「零判据」，而是「每个协议地址可派生而 i 文件不在盘的元素各一条 `apiMissing`」。
- **不接入文档关联面**：资产 MUST NOT 成为任何「文档关联来源」；正文抵达路径只有三条：`api.contractPath`（doc 路径）/ `api.apiPath`（协议地址，在盘才给串）/ 通用 `read_file` 按路径自取；检索面只收路径串、零正文。
- **与模型分目录**：`<archi_models_dir>` SHALL 只容纳**文档**一份资产（`<叶段>.md`）；模型声明在 `<archi_graph_model_dir>`；**协议随入口落在源目录**（`<入口目录>/<入口主干>.i.<ext>` 或 `api` 给出的显式路径）。三面的分离判据是**地址**而非目录级豁免清单。
- **语言面**：文档与模型层 MUST NOT 出现 `crate` / `Cargo.toml` / `Rust` 一类语言专有概念；**协议文件是例外——它就是该包的原生语言**（`.i.rs` / `.i.ts`，扩展名 = 元素实现语言；D17：本仓无 TS 协议实例，协议扩展名唯一 `.rs`，收口关闭）。
- **不再有契约索引**：`<archi_dir>/graph/INDEX.toml` MUST NOT 存在、MUST NOT 被生成或读取；`<archi_dir>/graph/` 只住模型声明子目录（`model/`）。
- **不再有二级 schema 校验**：draft 2020-12 校验器与 `$id` 注册前置随 schema.json 一起退役；协议的合法性由各语言编译器（已接线 2 份）与写闸（语法 + 命名）承担。

#### Scenario: 三份资产各答一个问题且各得其所

- **WHEN** 审查 `Backend.Infra.ArchiRuntime` 的三份资产
- **THEN** `models/Backend/Infra/ArchiRuntime.md` 是散文（任意段名 / 段数均可）；协议在入口同级 `crates/infra/archi/src/lib.i.rs`（手写原生语言声明面）；`graph/model/*.toml` 只含元素与关系；MUST NOT 出现「md 内 fenced json 被当作接口真相」的读取路径

#### Scenario: 协议缺席与 none 两向可辨

- **WHEN** 三个 `path` 非空元素：一为 `api` 省略且 `entry` 可用而 i 文件不在盘；一为 `api = "none"`；一为 `api = "none"` 而协议地址上 i 文件在盘
- **THEN** 前者恰一条 `apiMissing`（warn）；中者零 `apiMissing`；后者恰一条 `apiUnexpected`（error 档）

#### Scenario: 存量 schema.json 是死文件

- **WHEN** 在 `<archi_models_dir>` 放一份 `<叶段>.schema.json`（内容任意合法 JSON）并跑一次全量检查
- **THEN** 该文件不产生任何判据、不进应写集、不进 `unformatted` / `orphaned`、不进检索语料（文件在盘，但零读取路径）；协议是否在盘才是 `apiMissing` / `apiUnexpected` 的输入

#### Scenario: 文档零结构与 doc 零判据

- **WHEN** 某文档有 10 个自定 `##` 段 + 两张表格 + 两个历史 `api-op` fence，另一文档只有 H1 与一段散文；某元素写 `doc = "./README.md"` 且指向不存在的文件
- **THEN** 两者装载路径完全相同（零解析、零错误、零判据、零计数）；`doc` 零判据、`archi_module` 仍原样投影该值

### Requirement: 引用与命名规则

协议文件的标识符与跨元素引用的规则 SHALL 由**语言原生语义 + 三条红线**构成，MUST NOT 引入自制 IDL 的键空间 / `$ref` / `$id` 词汇：

| # | 规则 | 机械面 / 后果 |
|---|---|---|
| R1a | 协议的 `use` / `import` 只能指向**别的元素的协议文件**（+ std / 外部类型库） | `protocolForeignDep`（error）；射程 = TOML 收录集内的协议文件 |
| R1b | 协议 `use` / `import` 到的 `(目标元素, 名字)` MUST 在 relation 的 `apis ∪ types` 里（手写名单 = oracle，D11） | `protocolUndeclaredDep`（error）；同一射程 |
| R2′ | 协议文件 MUST NOT `use` / `import` 实现文件；**签名见证可以写**（`super::…` 是路径引用，不是 `use`） | 写闸 + 抽取器 + 编译器 |

- **跨元素引用 = 经别的元素的协议文件模块路径**：Rust `crate::<entry 模块链>::api_gen::*` / `<crate>::api_gen::*`（`#[path = "<入口主干>.i.rs"] pub mod api_gen;` 提供路径）；TS `import type { X } from '<相对 .i>'` / `import type * as apiGen from './x.i'`（`paths::ts_import_specifier` 留用：specifier 由来源协议地址到目标协议地址派生）。
- **命名约定只剩三条（Rust）**：① 协议 trait 统一名 **`Ops`**；② 见证 = **`impl Ops for ()`**；③ 接线 `#[path = "<入口主干>.i.rs"] pub mod api_gen;`（Rust 引入文件为模块的唯一原生机制；`#[path]` 是字面量，恒为同目录文件名，零 `../`）。TS 侧：`export declare` 成员显式 `public`、constructor 不写 `public`；`export` 即公共面、不写 `export` 即内部；`Promise<T>` 表 async（不可 `declare async`）。
- **注释与文档**：`///`（Rust）/ 文档注释（TS）承载单个声明的调用语义；参数级说明用行内 `//` 或折进方法 `///`（`///` 挂参数是编译错）。
- **名字按元素实现语言习惯写**：Rust 类型 `PascalCase` / 方法 `snake_case`；名字比较逐字相等（MUST NOT 大小写折叠或驼峰归一；协议即源码标识符）。
- **文件内不得重名**：同名两个顶层项 / trait 方法即写闸 `ApiError`（TS 声明合并形态另按语言语义判定）。
- **`derive` 不要求也不限制（D34）**：不新增「缺 derive 报错」判据、不写进知识；derive 里的外部 crate（`serde` / `specta` …）不是 `protocolForeignDep` 的对象（该闸只判 `use` / `import` 是否指向非协议文件）。
- **类型循环**：Rust 不允许类型循环引用（`use` 无环才可编译）；TS 合法（结构类型）。
- **`pub` 可见性不做判据（D35）**：`protocolVisibility` 已否决；可见性写错由编译器（已接线 2 份）或仓内自开的 `unreachable_pub` lint 兜，本能力 MUST NOT 新增可见性判据。
- **旧 IDL 规则整批退役**：`$id` / `title` / 落点三者一致、`$ref` 相对前缀逐字校验、键空间互斥、透传条目形态、`$defs` 同结构不合并——随 schema.json 一起退役（见 REMOVED 各条）；MUST NOT 以换名方式复活为协议规则。

#### Scenario: 红线两闸各一正一反

- **WHEN** 收录集内的某协议文件分别写 `use crate::run::walker::walk_run;`（指向实现文件）与 `use crate::state::api_gen::ChangeRunStatus;`（指向别元素协议，而 relation 的 `apis ∪ types` 未列 `ChangeRunStatus`）
- **THEN** 前者判一条 `protocolForeignDep`（error，点名目标文件）；后者判一条 `protocolUndeclaredDep`（error，点名 `(目标元素, 名字)`）；把 `ChangeRunStatus` 补进 `types` 后第二条消失；两条均不落写闸（跨文件事实留轮末检查）

#### Scenario: 见证不是 use

- **WHEN** 某 Rust 协议文件写 `impl Ops for () { async fn walk_run(…) -> ChangeRunStatus { super::walker::walk_run(…).await } }`，实现文件写 `async fn walk_run(…) -> ChangeRunStatus`
- **THEN** 零 `protocolForeignDep`（见证里的 `super::…` 是路径引用不是 `use`）；签名不符由编译器报 E0053 / E0308；去掉见证后判 `protocolUnlinked`（S2）

#### Scenario: 命名三约定与负向

- **WHEN** 协议文件分别写 `pub trait Ops { fn a() -> String; }`、`pub trait Protocol { fn a() -> String; }`、`pub trait Ops { fn a() -> String; }` 但写闸送检时 trait 内无 `fn` 声明而顶层有 `fn a()`
- **THEN** 第一条通过；第二条写闸 `Err`（trait 名必须 `Ops`）；第三条按「有 `fn` 声明必须有 `pub trait Ops`」`Err`；三者盘上字节按各自结论（失败零变化）

#### Scenario: TS 协议声明面与见证形态

- **WHEN** 写 `.i.ts`：`export declare function walkRun(r: RunRequest): Promise<ChangeRunStatus>;` + `export declare class Widget { constructor(name: string); public run(): void; public static refresh(): void; }` + `export interface RunRequest { root: string }`；实现文件写 `import type * as apiGen from './ops.i';` + `walkRun satisfies typeof apiGen.walkRun;`
- **THEN** 写闸通过（成员 `public`、constructor 不写 `public`、async 靠 `Promise<T>`）；协议声明集读出 op `walkRun` / class `Widget` / type `RunRequest`；实现侧 `satisfies` 记为 S2 见证；`declare async function` 与缺 `public` 各被写闸 `Err`

### Requirement: 生成物落点与入口查找

**(本变更为「协议地址与入口查找」：落点公式不变，载体从生成物换协议、地址多一态 `api`。)**

协议与入口的落点 SHALL 沿用「入口同级、同主干」公式，入口 SHALL 只由模型显式 `entry` 给出——MUST NOT 有语言约定候选、MUST NOT 有生成面兜底；协议地址是 `api` 字段（显式 / 省略由 `entry` 派生）的单值函数，`path` MUST NOT 参与落点派生（`path` 只回答「覆盖哪些代码」与「地址是否越界」）。

- **协议地址三态（`api` 字段，定义归 `desktop-archi-model`）**：

  ```
  api = "none"                 → 无协议地址（零判据、零收录）
  api = 显式 repo 相对源文件路径 → 该路径（须落在元素 path 覆盖范围内，否则装载期 outsidePath）
  api 省略                     → 由 entry 派生：paths::api_rel(entry, kind) = <入口目录>/<入口主干>.i.<ext>
                                   （= 旧 generated_rel 公式，一字不差；entry 缺失 / "none" ⇒ 派生不出 ⇒ 静默）
  ```

  显式路径与派生地址**同一套**形态判据（`invalidValue` / `outsidePath` / `duplicatePath`）；两元素共用同一协议地址 ⇒ `duplicatePath`（`message` 点名 `api` 槽）。
- **`entry` 三态与解析链逐字沿用**（`entry_state` 检查面 / `generation_entry` 生成面 → 本变更后后者换为「协议地址判定面」）：

  ```
  entry 未声明        → EntryState::Absent(EntryAbsence::Undeclared)   // apiEntryMissing（warn）
  entry = "none"      → EntryState::Absent(EntryAbsence::Disabled)     // 零判据（无入口 ⇒ 无协议）
  entry 有值 + 形态非法 → EntryState::Invalid(EntryProblem::Malformed)   // warn
  entry 有值 + 不在盘   → EntryState::Invalid(EntryProblem::NotOnDisk)   // warn（契约先行合法）
  entry 有值 + 越界/重复 → 装载期停摆（不做 EntryState）
  entry 有值 + 全通过   → EntryState::Resolved { form, entry }
  ```

  `EntryProblem` SHALL 恰两值（`Malformed` / `NotOnDisk`）——`OutsidePath` / `Duplicated` 在装载期（`DiagnosticKind::OutsidePath` / `duplicatePath`），检查期不可达。
- **`paths::schema_*` → `paths::api_*` 改名**：`schema_path` / `schema_rel` / `schema_fqn` 改 `api_path` / `api_rel` / `api_fqn`（30 处引用）；`generated_rel(entry, kind)` 升格为「协议默认地址派生」；`api` 显式路径归一后与 `entry` 同口径（剥 `./`、POSIX、形态非法即 `invalidValue`）。
- **协议地址的收录集 = `api::format::protocol_addresses(root)`**（单点）：遍历模型元素 → 跳过 `path` 空 / `api = "none"` / 派生不出的 → 取显式 `api` 或 `entry` 派生 → 去重排序 → 只刷在盘文件（缺 = `apiMissing` 判据的事，**不造**）。红线段两闸与 `archi_api_format` MUST 共用这一个遍历，MUST NOT 各算一份。
- **`.i` 归属 = 地址键（恒等映射）**：`.i.<ext>` 文件（`ext ∈ {rs, ts, tsx, js, jsx}`，标记段恰 `i` 且模块名非空）的归属 SHALL 由 `OwnerIndex` 的**协议地址索引**直接命中（地址 → 元素，双射）；`Owner` 两值（`Element` / `None`）；MUST NOT 保留 strip-candidates 三候选并集或 `Owner::Ambiguous` 分支。
- **协议与入口同目录（默认地址）**：`#[path]` 的值 SHALL 为字面量且恒为入口同级的协议文件名（零 `../`、零目录段）；等值判据由测试直接断言「入口行的字面量 == 协议地址的 basename == `<入口主干>.i.<后缀>`」。
- **`#[path]` 读盘面限根纪律**：取数器定位 `#[path = "…"] mod` 时 MUST 满足三条——反斜杠归一再折叠 / 分段折叠 / `join` 后复核仍在观察根之下；任一不成立即不命中（MUST NOT 新增错误变体、MUST NOT panic）。
- **TS 侧 `import type` 路径由协议地址到协议地址派生**：specifier 单点为 `paths::ts_import_specifier(from, to) -> Option<String>`（同目录 `./<主干>.i`、跨目录先上溯公共祖先再逐段下行）；渲染器 MUST NOT 手算 `../` 层数。
- **路径形态非法即拒收（安全边界）**：元素入口或 `api` 取绝对路径 / 含盘符 / 含 `..` 段 / 含空段 / 为空串 ⇒ 协议地址 / `entry_state` 一律返回空或 `Absent`；写盘单点（`infra/archi` 的 `write_artifacts`）SHALL 另以目标须落在观察根之下（`starts_with(root)`）复核，越界即拒绝并零副作用。

#### Scenario: 默认地址由 entry 派生

- **WHEN** 对 `entry = crates/infra/archi/src/lib.rs` 且 `api` 省略的元素取协议地址；对 `entry = views/welcome-view.tsx` 的另一元素取同一公式
- **THEN** 两地址依次为 `crates/infra/archi/src/lib.i.rs` 与 `views/welcome-view.i.ts`（= 各自 `<入口主干>.i.<后缀>`，与入口同目录）；公式与旧 `generated_rel` 逐字相同

#### Scenario: `api` 三态各一条

- **WHEN** 三个元素分别写 `api = "none"`、`api = "./packages/desktop/x.i.rs"`（在 `path` 内）、省略 `api` 且 `entry = "none"`
- **THEN** 三者依次：无协议地址（零收录、零判据）；协议地址 = 显式路径；派生不出 ⇒ 静默（零 `apiMissing`）；`api = "none"` 而该地址上 i 文件在盘另判 `apiUnexpected`

#### Scenario: 地址越界与重复在三字段同词

- **WHEN** 分别构造 `api` 落在 `path` 之外、`path` 自身落在观察根外、两元素 `api` 指向同一文件的三份模型
- **THEN** 都判装载期 `DiagnosticKind::OutsidePath`（前两例，`message` 分别点名 `api` / `path` 字段）或 `duplicatePath`（第三例，`message` 点名 `api` 槽），模型停摆、`elements` / `relations` 清空

#### Scenario: 收录集单点

- **WHEN** 审查 `protocolForeignDep` / `protocolUndeclaredDep` 两闸与 `archi_api_format` 的取数来源
- **THEN** 三处均调 `api::format::protocol_addresses(root)`，源码内零第二份「遍历模型求协议地址」的实现；不满足条件（`path` 空 / `api = "none"` / 派生不出）的元素零出现

### Requirement: 生成物入仓与零 diff 门挂载

**(本变更为「协议 ↔ 代码对账门」：生成物机制整体退役，零 diff 门换对账门。)**

**不再有生成物**：`.i.*` 是手写真相（协议），MUST NOT 由任何生成器渲染 / 覆盖 / 从磁盘删除。本仓的双产物绑定 `bindings.ts` / `bindings.zod.ts` 不受影响（沿其既有生成物机制）。协议文件 SHALL 入仓（git 基线是人工 review 与审计的入口）。

- **零 diff 门 → 对账门**：
  - `archi_api_check` 出参 SHALL 为 `{ meta, unformatted, orphaned }`（`mismatched` / `missing` 零命中；旧 `missing` 归 `apiMissing` 判据）；
  - `unformatted = format_source(原文) != 原文`（头注释块未刷 / 过旧）；`orphaned` = 盘上 `.i.*` 不在 TOML 收录集（**不删只报**）；
  - 门禁（`archi_check` / 门禁 runner）：`apiFindings` 的 `error` 档非空 ⇒ `passed = false`（既有三合取形状不变）；`unformatted` 非空 ⇒ 只提示跑 `archi_api_format`（不写盘、不动 `passed`）。
- **对账（名字面 + 软性继承）**：`apiUnfulfilled` / `apiUndeclared` / `apiShadowing` 沿用既有名字面语义（「协议声明集 vs 实现导出集」）；新增 `protocolUnlinked`（warn，见 `desktop-archi-api-check`）。
- **`orphaned` 扫描 = 「`.i.<ext>` 命名判据 + 全仓源文件遍历」**：沿用 `scan::walk_source_files` 的 gitignore 感知与既有剪枝；MUST NOT 有「索引根」这一枚举根；深度上限防环、符号链接不跟随、repo 相对路径串由同一 `display` 单点产出，四条纪律逐字沿用。
- **驱动入口（三条，同源）**：IPC `archi_api_check` / IPC `archi_api_format` / agent 工具 `archi_contract(action = "format")`（+ `archi_check` 的 `artifacts` 三槽同源）；渲染 / 比对在 `core/archi` 纯函数、写盘在 `infra/archi::api_artifacts::write_artifacts` 单点；MUST NOT 各写一份。
- **脚本入口已下线**：本仓 MUST NOT 为该能力提供 CLI / pnpm 脚本入口；`check` 链 SHALL 为三段：`server:check && bindings:export && client:check`。
- **`knip` 边界**：`knip.json` 的 `ignore` SHALL 含 `src/**/*.i.ts`；MUST NOT 新增 `ignoreExportsUsedInFile` 或 `ignoreDependencies`。
- **类型绑定再生成**：`ArchiApiFindingKind`（**十二值**）/ `ArchiApiFinding` / `ArchiInterfaceAsset` / `ArchiApiRef` / `archi_api_format` 命令 SHALL 经 `bindings:export` 进 `bindings.ts` 与 `bindings.zod.ts`；本能力 MUST NOT 手写前端类型镜像。
- **版本纪律**：本变更加 `packages/desktop` 源码 ⇒ `package.json` 的 `version` SHALL 相对落地时 `HEAD` 的现值 +1 patch；`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。

#### Scenario: 两类差异换面且 `missing` 归判据

- **WHEN** 手改一份协议文件的正文使其与头注释块来源不一致（未跑 format），并另删一份协议文件，再调 `archi_api_check`
- **THEN** 前者进 `unformatted`、后者**不**进任何列（由判据轴 `apiMissing` 报）；`orphaned` 只列盘上不在收录集的 `.i.*`；命令零写盘；出参无 `mismatched` / `missing` 键

#### Scenario: 孤儿协议文件不删只报

- **WHEN** 盘上留一份不在 TOML 收录集的 `foo.i.rs`（历史手写 / 已删元素），调 `archi_api_check` 与 `archi_api_format`
- **THEN** `orphaned` 列出该文件；`archi_api_format` 不改写 / 不删除它（`written` 不含它）；下一次检查 `orphaned` 仍在

#### Scenario: 写盘单点仍在 infra

- **WHEN** 审查 `crates/core/archi/src/**`、`crates/infra/archi/src/**`、`src-tauri/src/commands/archi/**` 的文件系统调用
- **THEN** `fs::write` 与 `create_dir_all` 仅在 `crates/infra/archi/src/api_artifacts.rs` 出现；`core/archi` 侧零写盘调用（`api/format.rs` 纯读盘零写盘、零 `std::process`）；命令层零写盘

#### Scenario: 三条驱动面同源可对拍

- **WHEN** 在同一临时根上分别经 IPC `archi_api_check` 与 agent 工具 `archi_check` 的 `artifacts` 各取一次
- **THEN** `unformatted` / `orphaned` 两列逐条相等（同一 `format::artifact_check` 单点）；`archi_check` 的响应内零 `mismatched` / `missing` 键

### Requirement: 语言无关纪律与语言特定落点

模型、文档、拓扑与判据面 SHALL 与语言无关；**协议文件是包原生语言**——语言特定能力落协议命名规则与取数器：

```
语言无关    模型 TOML · 文档 md · 拓扑与判据 · FQN · relation apis/types
──────────────────────────────────────────────────────────────────────
语言特定    协议文件（.i.rs / .i.ts，包原生语言）
             api/extract/{rust,ts}.rs（取数器：实现导出集 + 协议声明集）
             api/naming.rs（协议命名规则 + 语法闸）
```

- **协议扩展名 = 元素实现语言（D17）**：本仓无 TS 协议实例 ⇒ 协议扩展名唯一 `.i.rs`，判据面 MUST NOT 因语言分档（TS 半边保留并同批改造，语料自证）。`language_of` / 生成物种类判定收口为「协议扩展名 = 元素实现语言」。
- `crate` 是 Rust 工具链概念，架构层（模型 / 文档 / 判据）MUST NOT 依赖：`dto::ElementKind` 无语言字段；协议文件不受此限（它就是语言文件）。
- **协议按元素落位，MUST NOT 按 crate 聚合**：一个元素一份协议（`api` 地址），diff 粒度与元素对齐。
- **指令只给语言原生语义**：TD 中「降级词表（`x-common.degraded`）」随 schema 词汇退役；跨语言语义差异（async、结构化类型）不再有机器位，写进协议注释或知识文本。

#### Scenario: 语言特定面只在协议与取数器

- **WHEN** 审查 `api/**` 目录结构与 `crates/core/archi` 的公开面
- **THEN** 语言特定逻辑只在 `api/extract/{rust,ts}.rs`、`api/naming.rs` 与协议文件本身；模型 / 文档投影与判据面零语言分支（TS 半边经同一 `check` 同一 `ApiSymbol` 形状）

#### Scenario: 协议扩展名唯一

- **WHEN** 对 `api` 省略且 `entry = crates/x/src/lib.rs` 的元素取协议地址；对 `entry` 为 `.ts` 的元素（若存在）取同一公式
- **THEN** 前者 `.i.rs`；后者按元素实现语言给 `.i.ts`（本仓现无实例，规则可判）；判据面 MUST NOT 因扩展名分支出第二套判定

### Requirement: TS 导出闭包的取数面

**(本变更为「TS 半边保留并同批改造」：实现导出集沿用旧的闭包取数（排除协议文件），并新增「TS 协议声明集」面。)**

`api::extract` 的 TS 半边 SHALL 拆两读：**实现导出集**（今天的入口导出闭包，规则逐字沿用、**排除协议文件**）与**协议声明集**（只读 `.i.ts` 协议文件）。

**协议声明集（新）**：

- **只读 `export declare`**：`export declare function <名>(…): T;` 与 `export declare const <名>: (…) => T;`（函数值导出）= **op**；`export declare class <名> { … }` = **class**（一个声明同时给实例面与构造面）；`export interface <名>` / `export type <名> = …` = **type**；`export type { X } from './y.i'` = **reexport**。
- **反向取数**：旧 `extract/ts.rs` 跳过 `declare` 与无体函数（`ts.rs:978/1012`）——协议声明集**反过来只认它们**；有体实现函数 MUST NOT 进协议声明集。
- **见证与链接**：`<名> satisfies typeof apiGen.<名>`（函数 / 值 / class）与 `export const X: typeof apiGen.X = class {…}` = **见证**（S2 / S3，供 `protocolUnlinked`）；`import type * as apiGen from './x.i'` = **链接**（S1）。
- **命名与形态**：成员必须显式 `public`、constructor 不写 `public`；`declare async function` 语法非法（TS1040，async 写 `Promise<T>`）；`typeof import('./x.i').x` 被 lint 禁，只许命名空间 `import type * as apiGen`；未用导入报 TS6192 / TS6196。
- **同构产物**：协议声明集与实现导出集产出同构 `ApiSymbol`（`kind` / `name` / `owner` / `face` / `file` / `line`），供同一 `check` 比较（零第二套比较器）。

**实现导出集（沿用）**：

- **入口唯一全量起点**：只有从实现入口可达的导出进公共面（入口声明 + re-export 链）；MUST NOT 把元素目录下未被入口聚合的文件导出并入；入口读不到 ⇒ 空集（`apiEntryMissing` 报）。
- **具名名单精确**：`export { A } from './x'` / `export type { A }` 只把具名项入集；`A as B` 以 `B` 入集；通配 `export * from './x'` 取全量面（`Components.Ui` 的 39 条 `export *` 仍是唯一批量实例）。
- **导出类型轴（value / type）**：`ApiSymbol` 带 `face`（`Type` / `Value` / `Both`）与 `type_only` 来源位；**存在性判据按 `kind + name`，不按 `face` 分叉**；`apiUndeclared` 用 `type_only` 排除面收窄噪声。
- **class / interface 公共成员与继承链物化**、**环防键、去重键、同元素约束（owner 子树）、specifier 解析单点复用（`scan::ts::TsResolver::resolve`）、visibility 一律 `External`、`file` 带定义位置** —— 逐字沿用。
- **`export * as ns` / 跨元素或仓外 re-export / `export default`** 的留白逐字沿用（静默跳过、零 finding）。
- **排除协议文件**：实现导出集 MUST NOT 把 `.i.ts` 协议文件里的 `export declare` 计入实现导出（否则协议自证 `apiUndeclared` / `apiUnfulfilled` 喂满）。

#### Scenario: 协议声明集只认 declare

- **WHEN** 某元素写 `ops.i.ts`：`export declare function walkRun(r: RunRequest): Promise<ChangeRunStatus>;`、`export declare const useThing: (x: number) => boolean;`、`export declare class Widget { constructor(name: string); public run(): void; }`、`export interface RunRequest { root: string }`、`export type ChangeRunStatus = 'running' | 'completed';`
- **THEN** 协议声明集恰为 op `walkRun` / `useThing`、class `Widget`、type `RunRequest` / `ChangeRunStatus`；实现文件另有 `export async function walkRun(…)` 时该函数只进实现导出集、不进协议声明集

#### Scenario: 见证与链接各归其位

- **WHEN** 实现文件写 `import type * as apiGen from './ops.i';` + `walkRun satisfies typeof apiGen.walkRun;` + `useThing satisfies typeof apiGen.useThing;` + `Widget satisfies typeof apiGen.Widget;`
- **THEN** 三条见证被识别为 S2 / S3 证据（`protocolUnlinked` 不发）；缺 `satisfies` 则相应链接缺失；`const _: T = x` 形态不算见证（TS6133 不可用）

#### Scenario: 实现导出集排除协议文件

- **WHEN** 某元素实现入口经 `export * from './ops.i'` 或实现代码直接 re-export 协议文件
- **THEN** 实现导出集 MUST NOT 收进协议文件的 `export declare` 符号（协议声明集是唯一来源）；`apiUndeclared` 不把协议声明当未声明导出

#### Scenario: 旧闭包语义不回退

- **WHEN** 对同一簇夹具（`./x` 导出 `A` / `B` / `C`）分别构造逐名 re-export 与一条 `export *` 两个入口跑实现导出集抽取
- **THEN** 两次产出逐字段相等（同为 3 个符号）；`export { A } from './x'` ⇒ 恰 1 个符号；`export * as ns` / `export default` 零符号

### Requirement: 接口定义文件的装载校验与写闸（零第二份校验）

**(本变更为「协议文件的语法 + 命名写闸」：射程从 schema 路径换协议文件名，判据从九道 schema 闸换语法 + 命名，单文件、零模型。)**

协议文件落盘前后的合法性与「协议已校验」SHALL 由**同一判据**判定，两处消费只差错误映射（`write` / `edit` 写闸 → `Err` 零落盘；抽取 / 装载 → 读面错误）：

| 面 | 判什么 | 复用单点 |
|---|---|---|
| **射程识别** | 文件名 `<主干>.i.rs` / `<主干>.i.ts`（**命名判据**，不读模型、不按 TOML 收录集判） | `scan::is_generated_file_name`（命名判据单点；MUST NOT 按 TOML 收录集判） |
| **语法** | Rust：`syn::parse_file` 通过；TS：oxc `Parser` 通过 | `api/extract/rust.rs` / `api/extract/ts.rs` 的两个 parser（**同一份**） |
| **命名** | ① trait 名必须 `Ops`；② 有 `fn` 声明就必须有 `pub trait Ops`；③ Rust 类型 `PascalCase` / 方法 `snake_case`，TS 成员写 `public`、constructor 不写 `public`；④ 文件内不得重名 | `api/naming.rs` 的 `verify_protocol` |
| **不查** | 跨元素 `use` 在不在 relation（`protocolUndeclaredDep`）· 是否指向非协议文件（`protocolForeignDep`）· 有没有接线（`protocolUnlinked`）· 与代码对账（`apiUnfulfilled` / `apiUndeclared`）· 头块是否最新（`unformatted`） | — |

- **失败形态照旧**：候选正文不合格 ⇒ `Err`（带 `file:line`）+ **零落盘**；`Err` 第一行自足（文件 + 期望 + 一条出路）；`edit` 校验**替换后的正文**。
- **回执改口**：写闸成功的响应行 SHALL 为「协议已校验」（旧「接口已校验」零命中）。
- **语法错与语义错可辨**：语法失败 SHALL 归 `ApiError::Syntax`（`drift::check` 映射 `CheckError::Syntax`）；命名 / 重名失败归 `ApiError::Contract`；`ApiError` 四值封闭（`Io` / `Contract` / `Element` / `Syntax`）逐字沿用。
- **文件级自洽，零跨元素**：写闸 MUST 只吃「本文件」。跨元素一切（use 指向非协议 / 未在 relation 声明 / 未接线 / 对账）留到轮末 `archi_check`（`desktop-archi-agent`）与 IPC `archi_api_check`——写闸是逐文件、同步、即时的面，读不了第二份文件。
- **装载消费**：抽取协议声明集时遇语法错 ⇒ `ApiError` **停摆**（MUST NOT 产半真报告、MUST NOT 跳过该元素继续）。
- **零第二份实现**：MUST NOT 在 `write` / `edit` 侧另写一份语法或命名判据，MUST NOT 在抽取侧再写一份；两处 MUST 调同一 parser 与同一 `verify_protocol`。
- **旧九道闸 / `$id` / `$ref` 前缀 / 键空间 / 封闭词表 / 适用性表** 随 schema 退役（见 REMOVED）；MUST NOT 以换名的形式留下任何一道。
- **写闸射程 = 文件名判据，不是 TOML 收录集**：盘上其他 `*.i.*`（历史手写、实验性）落盘同样过语法 + 命名闸；这与红线段两闸的「射程 = TOML 收录集」是两个独立射程（前者文件级、后者判据级），MUST NOT 混用。

#### Scenario: 三类坏输入各一条 Err 且零落盘

- **WHEN** 分别以「语法错的 `.i.rs`（缺分号 / 未闭合花括号）」「trait 名写 `Protocol`」「文件内两个同名 `pub struct`」经 `write` 落 `<主干>.i.rs`
- **THEN** 三次均 `Err` 且零落盘（新建文件不产生、既有文件逐字节不变），文案分别点名解析位置 / 期望 trait 名 `Ops` / 重名位置；修正后落盘成功，响应含「协议已校验」

#### Scenario: 射程按文件名不读模型

- **WHEN** 在任意目录（不在任何元素 `api` 地址上）写一份 `.i.rs`（内容合法）与一份内容坏掉的 `foo.rs`
- **THEN** 前者过语法 + 命名闸并落盘（响应含「协议已校验」）；后者原样落盘、零校验、零回执行（射程 = 文件名判据）

#### Scenario: 写闸不越权判跨文件

- **WHEN** 以 `write` 落一份 `use crate::other::api_gen::Missing;` 的协议（目标文件不在盘、relation 也未声明该名）
- **THEN** 写闸放行（跨文件事实不属单文件自洽）；随后 `archi_check` 报 `protocolUndeclaredDep`（若名字不在 relation）或 `protocolForeignDep`（若目标不是协议文件）——MUST NOT 在写闸产出第二份跨文件判据

#### Scenario: edit 校验候选正文

- **WHEN** 以 `edit` 把一份合法协议里的 `pub trait Ops` 改成 `pub trait Ops2`
- **THEN** `Err`（命名闸），盘上字节零变化；改回 `Ops` 后落盘成功并回执

## REMOVED Requirements

### Requirement: 关键字集、类型映射与错误面

**Reason**: schema.json 的 `x-` 词汇面（`x-class` / `x-function` / `x-common` / `x-constructor` / `x-static`）与类型映射表是自制 IDL 的成本主体；协议改用原生语言后，接触面形状由语言语法直接表达（`pub trait Ops` 方法、`pub struct`、`export declare`、`Promise<T>`、`Result<T, E>`）。v1 声明「枚举的 `enum` 数组退役改 `oneOf`+`const`」等写法也一并失去对象。

**Migration**: 每个旧 `x-` 键都有语言原生对应物——`x-function` → `pub trait Ops` 方法 / `export declare function`；`x-class` → `pub struct X` + `impl X`（Rust）/ `export declare class X`（TS）；`x-common.note` 的「真身是 `Arc<dyn …>` / `&Path` / `State<'_, T>`」直接在类型位写出；`throw` → `Result<T, E>` / reject 的 `Promise<T>`。类型映射表随生成器退役；代码可查的映射保留在 `api/extract/**` 取数器与知识文本。

### Requirement: 模块嵌套与选择性透传

**Reason**: 透传条目（`$defs` 里带外部 `$ref` 的条目）是 schema 的复用词汇，且它的三条约束（前缀逐字 / 目标导出 / 同 crate 非祖先）正是 `apiRefMissing` 的对象；native 下跨元素复用 = 协议 `use` 别的元素协议文件，约束改由红线两闸 + 编译器承担。

**Migration**: 父元素需要转出子元素的名字时写 `pub use crate::child::api_gen::X;`（Rust）或 `export type { X } from './child.i'`（TS）——协议 `reexports` 数组读它们；`relation.apis ∪ types` 必须列出该名字（`protocolUndeclaredDep` 守）；**父对子无自动派生**，逐项显式声明照旧（沿 `architecture-model` 纪律）。原「透传判据单点」（`Contract::from_schema` / `declared_types` / `local_defs` / `reexport_defs` / `def_shape` 六共用）随 schema 解析面删除，`reexports` 的抽取归协议声明集单点。

### Requirement: 属性键与 `required` 的自洽闸

**Reason**: 该闸判 `required ⊆ properties` 与 `x-class` 骨架（`type: "object"` / 无 `additionalProperties` / `required` 只列数据字段），对象是 schema 的数据模型；native 语言的可空性由类型系统表达（`Option<T>` / `t?`），无 `required` 概念。

**Migration**: 无迁移——可选 / 必填由 Rust 的 `Option<T>` / 非 `Option` 与 TS 的 `?:` / 必选直接表达；信息缺失 L1（可选 / 可空四象限塌成 `Option<T>` 单轴）已接受（D13）。

### Requirement: 降级词表与取值校验（债表随索引退役）

**Reason**: `x-common.degraded` 的四值词表（`foreignElement` / `noElement` / `unrepresentable` / `crossLanguage`）是 schema 词汇的注记位；协议是原生语言，语言差异由语言本身表达，不再有机器位。

**Migration**: 跨语言语义差异写进协议注释或知识文本（`archi-knowledge.md` 的 TS 协议节）；无机器判据，MUST NOT 复活 `degraded` 类词表。

### Requirement: bootstrap 双草稿（schema 骨架 + doc 骨架）

**Reason**: `bootstrap`（`api::bootstrap(root, element)` → `{ schema, doc }`）的 `schema` 段是 schema.json 的骨架；原生协议不能由「从代码导出符号生成骨架」自动取得「只声明不实现」的正确语法（且 A 形态下 trait 声明与见证本就手写）。「代码有、协议无」的读数已由 `apiUndeclared` 给出。

**Migration**: 新建元素先 `archi_element` 登记，再按 token / TS 协议写法手写协议文件（写闸只查语法 + 命名）；文档仍按 §「文档要点」手写。agent 工具 `archi_contract` 的 `bootstrap` 动作退役（见 `desktop-archi-agent`）。

### Requirement: 类型的构造入口与静态方法（`x-constructor` / `x-static`）

**Reason**: `x-constructor` / `x-static` 是 `x-class` 的成员词汇（构造 / 静态方法），其对象与 `apiConstructorDeclared` 判据一并消失——A 形态没有 class 词汇。

**Migration**: Rust 构造入口 = `pub trait Ops` 里写 `fn new(…) -> X;`（缺它 E0046）；TS 构造面 = `export declare class X { constructor(…); public static refresh(): void; }`（`typeof apiGen.X` 认领 S3）。

### Requirement: 接收者变异标记（`x-function.mutates`）

**Reason**: `x-function.mutates` 决定生成 trait 方法的接收器是 `&mut self` 还是 `&self`；协议直接写 `&mut self` / `&self`，标记失去对象。

**Migration**: 在协议 trait 方法签名里直接写接收器；无判据、无语料。

### Requirement: 类型出生与生成属性策略（facets / 命名 / 宽度 / 文档注释 / 封闭枚举）

**Reason**: 该条（含「每个 `x-class` 至少一条构造通路」、newtype 宽度、文档注释落位、`oneOf` 全 `const` 分支 → enum）是生成器 / schema 类型系统的生成策略；原生协议不生成类型，类型的「出生」由代码事实（`pub struct` / `export interface`）决定。

**Migration**: 结构类型在协议里手写（`pub struct X { …, pub(crate) 私有字段 }` / `export interface X { … }`）；封闭枚举写 Rust `enum` 带 `///` 变体注释 / TS 字面量联合；文档注释写 `///` / 注释。无生成属性策略可迁移。

### Requirement: 条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）

**Reason**: 四子闸（G1 / E / G2 / G3 / G4）与四张允许集（条目层 / 值位键集与值域）是 schema 的语法封闭校验；schema 退役即无对象。

**Migration**: 无迁移——协议的「语法封闭」由语言编译器 + 写闸的 parser 承担。

### Requirement: 具名容器类型（`$defs` 条目层 array / map）与结构键适用性

**Reason**: 条目层 `array` / `map` 具名容器与结构键适用性表是 schema 类型词汇；native 下 `type X = Vec<T>;` / `export type X = Record<string, T>;` 是普通声明。

**Migration**: 直接在协议里写原生类型别名；无判据、无语料。

### Requirement: 生成器、verify 闭环与 bootstrap 剪枝

**Reason**: `verify` 三件套（生成 + 生成物检查 + 编译器）与 `bootstrap` 剪枝的对象都是「从 schema 渲染 `.i.*`」；本变更没有渲染器（生成物机制整体退役）。

**Migration**: 新闭环 = 「协议手写 → 写闸（语法 + 命名）→ 编译器（已接线 2 份）→ 轮末 `archi_check` 对账（12 判据）→ `archi_api_format` 刷头注释块」。`api::visibility` 四值、`verify` 的「bootstrap 方向 / 跨模块语义 / 生成器自身正确性」三条显式缺口随生成器一起退役。

### Requirement: op reexport 契约词汇与生成物投影

**Reason**: op reexport（`properties.<别名> = { "$ref": "…/…<叶段>.schema.json#/properties/<op>" }`，全仓 6 处）是 schema 的别名词汇；原生取向 = **不写**（supertrait 能编译但不产别名；model 关系名单本来就是 `description` / `parameters` / `validate`；`apiUndeclared` 只报非 Function，代码里 6 个 `pub use … as …` 是 Function 符号 ⇒ 零 finding）。

**Migration**: 需要别名时说清楚「别名只存在于 relation 名单或调用侧」，不写协议别名（协议不提供 reexport 别名机制）；既有 6 个 `pub use … as …` 留在实现代码里照常（Function 符号不触发 `apiUndeclared`）。`api/emit` 的 `export type { Validate as AskValidate } from …` 渲染路径随生成器删除；`paths::ts_import_specifier` 留用（`import type { X } from './y.i'` 与协议 reexport 的 specifier 派生）。

### Requirement: 错误通道 `throw`（函数级键）与 `outcome` 信封退役

**Reason**: `throw` 是 `x-function` 的函数级键、`outcome` 信封是 `x-function.errorChannel` 的取值；两者都随 `x-function` 词汇消失。

**Migration**: 错误通道用语言原生表达——Rust 返回 `Result<T, String>` / 自定义错误枚举；TS 返回 `Promise<T>`（reject）或 `T | E` 判别联合、或 `Result` 形状的普通返回值。协议里直接写返回类型。

## ADDED Requirements

### Requirement: 协议原生写法（Rust `pub trait Ops` / TS `export declare`）

协议文件 SHALL 用该包的原生语言以「**只声明不实现**」形式手写（等价 `.h` / `.pyi` / `.d.ts`），且 MUST 是该语言唯一的声明面语法：

- **Rust = A 形态（D2）**：
  ```rust
  pub trait Ops {
      fn walk_run(worker: Arc<dyn WorkerAgentPort>, …) -> impl Future<Output = ChangeRunStatus> + Send;
      fn new_run_id() -> String;
  }
  impl Ops for () {
      async fn walk_run(…) -> ChangeRunStatus { super::walker::walk_run(…).await }
      fn new_run_id() -> String { super::walker::new_run_id() }
  }
  ```
  声明侧写 `-> impl Future<Output = T> + Send`（RPITIT）；实现侧照写 `async fn`；见证 = `impl Ops for ()`（`()` 是 std 类型，零告警、不造假类型）；借用参数不必写 `+ '_`；负向：返回类型不符 = E0053。Rust 自由 `pub fn f();` 无体 = E0642 ⇒ `trait` 是 Rust 唯一的声明面语法；`extern` 块是 FFI 语义，不可用。
- **TS（D3）**：`export declare function <名>(…): T;`、`export declare const <名>: (…) => T;`、`export declare class <名> { constructor(…); public run(): void; public static refresh(): void; }`、`export interface <名> { … }`、`export type <名> = …;`；async 只靠 `Promise<T>`（`declare async` = TS1040）；`export` 使它成为模块而非全局脚本。
- **见证（TS）**：`<名> satisfies typeof apiGen.<名>`（表达式语句，编译零输出、不报 unused）或 `export const X: typeof apiGen.X = class {…}`（类构造面）；`const _: T = x` 不可用（noUnusedLocals TS6133，`_` 前缀不豁免）；`typeof import('./x.i').x` 被 `consistent-type-imports` 禁 ⇒ 必须 `import type * as apiGen from './x.i'`。
- **接线**：`#[path = "<入口主干>.i.rs"] pub mod api_gen;`（+ 按元素 kind 的 `pub use` / `pub(crate) use` 重导出）；已接线两份照抄现状（`core/archi` / `infra/archi`）；**不新增接线**（D25：25 份里 2 份）。
- **协议只声明不实现**：协议文件 MUST NOT 写 `impl` 方法体（见证转发除外）；`impl` 块写在模块内任意手写文件。文件命名 `.i.rs` / `.i.ts` 即「协议 / 手写」分界。
- **头注释块（R0，`archi_api_format` 维护）**：协议文件顶部是标记围栏块（`// >>> archi-protocol-header … // <<<`），承载实现侧须知（接线 / 见证写法 / lint 陷阱 / 跨元素纪律）；`MUST NOT` 手改块内文本（由 `archi_api_format` 幂等替换）。

#### Scenario: Rust A 形态编译过且负向必诊

- **WHEN** 在临时 crate 写 `pub trait Ops { fn f(x: &str) -> impl Future<Output = String> + Send; }` + `impl Ops for () { async fn f(x: &str) -> String { super::imp(x).await } }`，再另写负向（`impl Ops for () { fn f(x: &str) -> u32 { 0 } }`）
- **THEN** 正向 `cargo check -D warnings` 零告警；负向报 E0053（方法签名不符）；把声明换成自由 `pub fn f();` 报 E0642

#### Scenario: TS declare 与 satisfies 过 strict

- **WHEN** 按 D3 写 `ops.i.ts` 与实现文件（`import type * as apiGen from './ops.i';` + `<名> satisfies typeof apiGen.<名>;`），再写负向（返回类型不符 / `declare async function` / `const _: T = x`）
- **THEN** 正向 tsc（strict + isolatedModules + noUnusedLocals）零错、`vp lint` 零错；负向依次报 TS1360 / TS1040 / TS6133

#### Scenario: 头注释块由 format 维护

- **WHEN** 协议文件顶部有标记围栏块、块内文本被手改过，跑一次 `archi_api_format`
- **THEN** 块内文本被整段替换回常量切片（带该元素 `{fqn}` / `{entry}` / `{stem}` 槽位）；再跑一次 `written = []`（幂等）

#### Scenario: 见证是可选的门，不是编译器强制的

- **WHEN** 删除某元素协议里的 `impl Ops for ()` 后跑 `cargo check` 与 `archi_check`
- **THEN** 编译器不报错（见证是可选链接）；`archi_check` 判一条 `protocolUnlinked`（warn，S2 缺失）

### Requirement: 协议格式化命令 archi_api_format（TOML 收录集 × 规则管道 × 头注释块）

后端 SHALL 提供命令 `archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>`（薄包装 + 对应 `archi_api_format_inner(root: &Path)` 离 Tauri 测试缝），语义为**按 TOML 收录集把规则管道刷到在盘协议文件**：

```
for element in model.elements:
    path 空 → 跳过 ｜ api = "none" → 跳过
    api = 显式路径 → 用它 ｜ api 省略 → entry 派生（generated_rel(entry, kind)）
                                  entry 缺失 / "none" → 跳过
→ 去重排序（api::format::protocol_addresses 单点）→ 只刷在盘的文件（缺 = apiMissing 判据的事，不造）
→ 地址非法 / 模型结构错 → Err，零写盘
```

- **规则管道**：`format_source(source) -> Result<String, ApiError>` 顺序过 `RULES`；**现在只 R0 头注释块**（标记围栏块）；R1 `use` 归组 / R2 定义按类别固定序 / R3 `trait Ops` 方法序 ≡ `impl Ops for ()` 见证序 / R4 TS imports 归 `vp fmt` —— 均在**未来位**，本变更 MUST NOT 实现。
- **头注释块幂等替换**：① 有标记 → 整段替换（含两行标记）；② 无标记 → 文件最前 prepend 一块 + 空行；③ start 多处 / 缺 end / end 在 start 前 → `ApiError::Contract`（坏块不猜、点名文件与原因）。
- **头文本是常量单点**：Rust / TS 两段头文本（带 `{fqn}` / `{entry}` / `{stem}` 槽位）是 `api/format.rs` 的常量切片；改知识 = 改常量 + 跑一次命令 ⇒ 全仓同步；`MUST NOT` 把同一段话抄进 `archi-knowledge.md`。
- **缺盘不造（D15）**：收录集里地址在盘缺失 ⇒ 不创建文件（由 `apiMissing` 判据报）；盘上不在收录集的 `.i.*` ⇒ 不改写、不删除（`orphaned` 列报，由人决定处置）。
- **分层（沿既有纪律）**：`core/archi/src/api/format.rs`（纯读盘、零写盘、零 `std::process`）出 `Vec<GeneratedFile>` → `infra/archi::api_artifacts::write_artifacts`（写盘单点：先比对后写、`unchanged` 不重写、越根复核、非原子）→ 命令层薄包装；`ArtifactWriter` 端口保留（注入点不动）。
- **失败面**：解析失败（Rust / TS 语法）→ plan 阶段 `Err`（带 `file:line`），零写盘；标记行坏 → `ApiError::Contract`；模型结构错 / 地址非法 → `Err` 零写盘。
- **触发面**：archi agent 写完 / 改完协议后调 `archi_contract(action = "format")`（一次全仓、幂等）；架构页契约面板「整理格式」按钮；门禁不写盘（`unformatted` 非空即提示）；写闸只判不写。
- **与语言格式化器的边界**：换行 / 缩进 / 空白归 rustfmt / `vp fmt`；**顺序 / 归组 / 头块归本命令**；产物须为 rustfmt 固定点（只对已接线的 2 份成立，D25）。

#### Scenario: 缺盘不造、在盘才刷

- **WHEN** 模型元素的协议地址缺文件 / 在盘 / 盘上另有不在收录集的 `old.i.rs`，跑一次 `archi_api_format`
- **THEN** 缺文件者不被创建；在盘者被替换或 prepend 头注释块；`old.i.rs` 字节零变化；`written` 只含被改的在盘文件，`unchanged` 只含已一致的

#### Scenario: 幂等与坏块

- **WHEN** 连跑两次 `archi_api_format`；另造一份 `start` 标记出现两次的协议文件再跑
- **THEN** 第二次 `written = []`、`unchanged` 为全量、mtime 不动；坏块那份 `Err`（`ApiError::Contract` 点名文件与成因），整批零写盘

#### Scenario: 射程与两闸共用收录集

- **WHEN** 审查 `protocol_addresses(root)` 的调用点与 `api = "none"` / 无 `entry` 元素的读数
- **THEN** `protocolForeignDep` / `protocolUndeclaredDep` / `archi_api_format` 三处共用同一函数；`api = "none"` / 派生不出的元素三处都零出现

#### Scenario: 写盘单点不新开

- **WHEN** 审查 `archi_api_format` 的写盘路径
- **THEN** 写盘只经 `crates/infra/archi/src/api_artifacts.rs` 的 `write_artifacts`；`core/archi/src/api/format.rs` 内零 `fs::write` / 零 `create_dir_all` / 零 `std::process`；命令层零领域规则

### Requirement: 协议声明集与实现导出集（scan 读 `.i.*` 与双集合抽取）

抽取面 SHALL 从「schema 声明集 vs 实现导出集」改为「**协议声明集 vs 实现导出集**」两份同构 `ApiSymbol`，且 `scan` 不再跳过 `.i.*`：

- **`scan` 读 `.i.*`（D29）**：`scan/mod.rs` 不再因 `is_generated_file_name` 跳过协议文件——协议文件的 `use` / `import` 就是该元素**声明出来的对外依赖**（R1a 要求只指向别的元素的协议文件 ⇒ 落在元素间，正是手写 relation 的事实侧）。`is_generated_file_name` 仍是**命名判据单点**（orphan 扫描 / 收录集识别 / 写闸射程），只是不再当「跳过扫描」的开关。
- **同源 resolver**：`scan::resolve` 的 Rust resolver SHALL 能解 `crate::state::api_gen::{X}`（`#[path] mod api_gen` → `state.i.rs`），与 `extract/rust.rs` 的 `#[path]` 定位用**同一条**「模块树 → 文件」映射。
- **实现导出集**：抽取时**排除协议文件**（`.i.*` / `#[path] mod api_gen` 指向的文件）；否则协议里的 `pub trait Ops` / `impl Ops for ()` / 常量被当实现导出 ⇒ 协议自证 `apiUnfulfilled` / `apiUndeclared` 喂满。
- **协议声明集（只读协议文件）**：

  | 语言 | 读什么 |
  |---|---|
  | Rust | `pub trait Ops` 的每个方法 = op（返回 `impl Future<…>` 判 async）；`pub struct` / `enum` / `type` = type；`pub use …::X;` = reexport；`impl Ops for ()` / `impl <C>Protocol for <C>` = **见证**（不进导出集，供 S2） |
  | TS | `export declare function` / `const` = op；`export declare class` = class；`export interface` / `type` = type；`export type { X } from './y.i'` = reexport；`satisfies typeof apiGen.x` = 见证（S2 / S3）；`import type * as apiGen from './x.i'` = 链接（S1） |

- **同构产物**：两集合都产出 `ApiSymbol`（`kind` / `name` / `owner` / `face` / `file` / `line`）⇒ 判据继续用同一条 `check`（**零第二套比较器**）。
- **`apiUndeclared` 只报非 Function**（沿用既有口径）：协议文件的 reexport（`pub use … as …`）在 Rust 侧是 Function 符号，不触发。
- **存量读数**：今天 25 份 `.i.rs` 里只有 `use serde::…` / `use std::…` ⇒ 读它们不新增元素间边；跨元素边等新协议写出来（`use crate::…::api_gen::…`）。
- **旧 schema 抽取面退役**：`extract/rust.rs` 的 `pub type <F> = fn(…)` 形态与 `emit` 的「生成物投影」不再有输入；抽取器只读取数事实，不为渲染服务。`naming.rs` 的 `function_alias` / `pascal_case` / `x-function.owner` 随生成器退役。

#### Scenario: 协议文件不进实现导出集

- **WHEN** 某 Rust 元素入口写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`，协议文件写 `pub trait Ops { fn f() -> String; }`、`impl Ops for () { … }`、`pub struct X;`
- **THEN** 实现导出集不含 `Ops` / `X` / `f`（协议文件被排除）；协议声明集含 op `f`、type `X` 与见证 `impl Ops for ()`；`apiUndeclared` 零命中（协议声明不算未声明导出）

#### Scenario: scan 读 `.i.*` 且 resolver 同源

- **WHEN** 两元素协议文件写 `use crate::state::api_gen::ChangeRunStatus;`（`#[path = "state.i.rs"] mod api_gen;` 在 `state.rs`）
- **THEN** `scan` 不跳过该文件，能解析到目标文件与名字（依赖事实落 `(from, to, ChangeRunStatus)`）；把 `state.rs` 的 `#[path]` 删掉 ⇒ 解析不出（不 panic、不新增错误变体），由 `protocolUndeclaredDep` / `apiRelationMismatch` 侧报

#### Scenario: 存量 25 份 `.i.rs` 读入零新增边

- **WHEN** 对本仓 25 份既有 `.i.rs` 跑一次 `scan`
- **THEN** 新增元素间依赖边为零（既有 `use` 只有 `std` / `serde`）；`apiUnfulfilled` / `apiUndeclared` 读数不因「读了协议」而变（协议文件不进实现导出集）

#### Scenario: 零第二套比较器

- **WHEN** 审查 `api/check.rs` 与 `api/extract/**`
- **THEN** 协议声明集与实现导出集产出同一 `ApiSymbol` 类型、同一 `check` 求值；源码内零「协议专用比较器」或第二份名字比对实现

### Requirement: 协议 ↔ 代码对账与软性继承（protocolUnlinked）

判据面 SHALL 以**对账**（协议声明集 ⇄ 实现导出集）取代渲染 / 生成物三差；并新增软性继承判据 **`protocolUnlinked`**（warn，`category = protocol`，元素锚点、逐元素至多一条、同词分指）：

| # | 软性继承 | 问什么 | Rust 面 | TS 面 | 为什么语言不查 |
|---|---|---|---|---|---|
| **S1** | **use / import** | 实现侧有没有把协议引进来的证据 | 入口有 `#[path = "…i.rs"] mod api_gen;`（接线）且实现文件 `use …::api_gen::…` | 实现文件 `import type * as apiGen from './x.i'` | 不引也不报错：自己写一份同形状类型照样编译 |
| **S2** | **继承 trait / struct** | 有没有「认领」（见证） | 协议文件有 `impl Ops for ()`；class 有 `impl <C>Protocol for <C>` | 函数 `satisfies typeof apiGen.x` / `export const f: apiGen.F = …`；class `implements apiGen.X` | 见证是**可选的**：不写就没有比较对象，tsc 静默 |
| **S3** | **继承 `<C>Constructor`** | 类的构造面有没有认领 | 无独立概念（`fn new` 在 trait 里 ⇒ 缺它 E0046 必诊） | `typeof apiGen.X`（`export const X: typeof apiGen.X = class {…}`） | 同上：类值侧认领可选 |

- **形态**：词 `protocolUnlinked`；`category = protocol`；**severity = warn**（名字面仍由 `apiUnfulfilled` / `apiUndeclared` 判）；同词分指（`message` 点明缺哪一条链接——`use` / `import` · `impl-trait` · `constructor`——并点名期望落在哪个文件）。
- **读数预期（D25）**：23 个未接线元素各出 1 条 S1 的 `protocolUnlinked`（warn）——真实债读数，不是缺陷。
- **对账口径**：名字面沿用 `apiUnfulfilled`（协议有、实现无）/ `apiUndeclared`（实现有、协议无，只报非 Function）/ `apiShadowing`（父协议与子元素协议的类型名集交集非空）；`apiRelationMismatch` 改读「目标元素协议公共面」。
- **单点**：对账在 `api/check.rs` 单点（与既有 `check` 同一实现）；`protocolUnlinked` 的判定证据来自协议声明集（见证 / 链接）与 `scan` 的接线事实；MUST NOT 在 `dto` 或命令层另写一份。
- **无生成物**：`apiUnfulfilled` / `apiUndeclared` 的对象从「schema 声明」换「协议声明」；判据名字、档位、`category` 分组、稳定序、`occurrences` 聚合逐字沿用（除词表改名，见 `desktop-archi-api-check`）。

#### Scenario: 三条链接各缺一条

- **WHEN** 构造三个元素：① 协议与实现都全但入口无 `#[path] mod api_gen` 接线；② 协议有 `pub trait Ops` 而实现文件缺 `impl Ops for ()` 见证；③ TS 类协议有 `export declare class X` 而实现文件写 `export class X {}` 未写 `satisfies typeof apiGen.X`
- **THEN** 三者各判一条 `protocolUnlinked`（warn），`message` 分别点名 S1（`use`/接线）· S2（`impl-trait`）· S3（`constructor`）与期望落点文件；任一补齐后该条消失

#### Scenario: 名字面与软性继承分槽互不顶替

- **WHEN** 协议声明 `foo` 而实现未导出 `foo`，且该元素也未接线
- **THEN** 判据面报 `apiUnfulfilled`（`error` 档，元素有代码）与 `protocolUnlinked`（warn，S1）**各一条**（元素锚点与 pair 面共存，互不遮蔽）；把 `foo` 补进实现后 `apiUnfulfilled` 消失、`protocolUnlinked` 仍在

#### Scenario: 同元素至多一条且同词分指

- **WHEN** 同一元素同时缺 S1 与 S2
- **THEN** 该元素只产一条 `protocolUnlinked`，`message` 点明全部缺失链接；不产两条同 kind 条目

#### Scenario: warn 档不进 passed

- **WHEN** 报告除 23 条 `protocolUnlinked` 外零 error 档、零结构错
- **THEN** `status = warnings`、`passed = true`；`protocolUnlinked` 不进 `passed` 的三合取

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/schema.rs` | **退役面** | `validate_schema` 九道闸 / `verify_*` / `DEGRADED_KINDS` / `build_index` 随 schema.json 退役（文件删除或清空为无公开出口）；不得以换名方式保留任何 schema 闸 |
| `crates/core/archi/src/api/contract.rs` | **退役面** | `Contract::from_schema` 与 `$defs` 解析退役；协议声明集的读取归 `api/extract/**` 与 `api/check.rs` |
| `crates/core/archi/src/api/emit/**` | **退役面** | `emit/rust.rs` / `emit/ts.rs` 渲染器删除；`common.json` 映射规则随渲染器退役；`naming::function_alias` / `pascal_case` / `op reexport` 别名物化删除 |
| `crates/core/archi/src/api/check.rs` | 判据单点（12 值） | `ArchiApiFindingKind` 12 值（`apiRefMissing` / `apiConstructorDeclared` 删、`apiUnfulfilled` / `apiMissing` 改名占位、`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` 新增）；`category_of` 八组（`constructor` 删、`protocol` 增、`schema` → `api`）；`severity(kind, element_has_code)` 单点不变；pair 面增两闸；`api/check_test.rs` 语料随词表重录 |
| `crates/core/archi/src/api/format.rs` | **新增**（纯读盘、零写盘） | `protocol_addresses(root) -> Result<Vec<ProtocolAddress>, ApiError>`（TOML 收录集单点，三处共用）；`format_source(source) -> Result<String, ApiError>`（规则管道，现在只 R0）；`RULES` 常量；两段头注释文本常量（`{fqn}` / `{entry}` / `{stem}` 槽位）；`artifact_check`（`unformatted` / `orphaned`） |
| `crates/core/archi/src/api/naming.rs` | 命名规则单点 | 新 `verify_protocol(lang, source) -> Result<(), ApiError>`（语法 + 命名：trait 名 `Ops` / 有 `fn` 必有 `pub trait Ops` / `PascalCase`·`snake_case` / TS `public` / 文件内不重名）；`verify_protocol` 与写闸共用 |
| `crates/core/archi/src/api/extract/{rust,ts}.rs` | 取数器（双集合） | 实现导出集**排除协议文件**；协议声明集只读协议（Rust trait `Ops` 方法 + `pub struct/enum/type` + `pub use`；TS `export declare` + `interface/type` + `satisfies` 见证 + `import type * as apiGen` 链接）；两集合同构 `ApiSymbol`；`#[path]` 定位与 scan 同源 |
| `crates/core/archi/src/api/paths.rs` | 路径 / 地址派生单点 | `schema_path` / `schema_rel` / `schema_fqn` → `api_path` / `api_rel` / `api_fqn`；`generated_rel(entry, kind)` 升格协议默认地址；`api` 显式路径归一；`ts_import_specifier` 留用；`normalize_root` / `checked_root` 不动 |
| `crates/core/archi/src/api/mod.rs` | 装配与出线投影 | `load_contracts` → 读协议声明集（不再读 schema）；`bootstrap` 删除；`render_all` / `workspace_render` / `artifact_check` → `format::artifact_check`；`ref_projection` 两字段（`contractPath` / `apiPath`，在盘才给串）；`interface_asset` 四数组来源换协议声明集（`categories` 删、`reexported_as` 换源或删）；`ApiStatus` 枚举退休 |
| `crates/core/archi/src/parse/toml.rs` | `api` 字段三态 | `RawElement.api: Option<String>`（`#[serde(default)]`）：省略 = 派生 / `"none"` / 路径；三态形态判据同 `entry`（`invalidValue` 并列三态）；公开面不变（`ELEMENT_FIELD_NAMES` 七项同序） |
| `crates/core/archi/src/graph.rs` | 装载期判据 | `entry_outside_path()` → 泛化 `outside_path()`：一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `DiagnosticKind::OutsidePath`（`message` 必点名字段）；`duplicatePath` 增 `api` 槽（message 点名） |
| `crates/core/archi/src/drift/report.rs` | 词表 / 处置层 | `ArchiApiFindingKind` 12 值 + `ALL` 长度断言；`ArchiDriftKind` 十值不动；`FixScope::Schema` → `Api`（线词 `schema` → `api`，九值不变）；`api_fix_scope` 12 行；`severity` 的 P1 / P3 / P4 成员随动（两闸归 Contradiction、`protocolUnlinked` 归 warn） |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `checks` 封闭集 21 → 22 值（删 `apiConstructorDeclared` / `apiRefMissing`、增 3 协议值）；arity 校验随动 |
| `crates/core/archi/src/drift/mod.rs` | 漂移装配 | `apiWithoutPath` 换锚（api 有地址 ∧ `path` 空）；`CheckError::Syntax` 的承接对象换协议文件语法错；`api_buckets_by_kind` / 对账名面随 12 值 |
| `crates/core/archi/src/dto.rs` | 投影面 | `ArchiElement.api: Option<String>`（三态）；`ArchiApiRef { contractPath, apiPath }`；`ArchiInterfaceAsset` 四数组 + `abstract`（`categories` 删、`reexportedAs` 换源或删）；`DiagnosticKind::OutsidePath` |
| `crates/core/archi/src/scan/**` | 扫描 / 归属 | `.i.*` 不再被跳过；协议地址索引（entry-keyed / api 显式）归属；`is_generated_file_name` 仍是命名判据单点；Rust resolver 能解 `crate::…::api_gen::X` |
| `crates/infra/archi/src/api_artifacts.rs` | 写盘单点 | `write_artifacts` 输入换 `api::format` 产物；只增只改不删、越根复核、非原子；`orphaned` 不删 |
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | 报告落盘与 `passed` 派生不变；随判据词表 / `FixScope` / `CheckError::Syntax` 范围改口 |
| `src-tauri/src/commands/archi/mod.rs` | 命令面 | 新增 `archi_api_format` / `archi_api_format_inner`（`check_root` → `api::format` → 写盘单点 → 映射）；`archi_api_generate` 退役；`archi_api_check` 出参 `{ meta, unformatted, orphaned }` |
| `crates/infra/agent/src/sdk/tools.rs` + `mount.rs` | 写闸与工具描述 | 写闸射程换 `<主干>.i.rs` / `<主干>.i.ts`（文件名判据）；判据 = 语法 + `verify_protocol`；回执「协议已校验」；`archi_contract` 只剩 `format`、`archi_check` 的 `artifacts` 换面（见 `desktop-agent-execution` / `desktop-archi-agent`） |
| `crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge_test.rs` | 知识（协议写法） | 新增「协议写法」节（Rust `trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9 踩坑点）；体量锚按实测同批重冻；实现侧须知 MUST NOT 抄第二份（归 `api/format.rs` 头注释常量） |
| 本能力 `## Purpose` | 口径随面 | Purpose 改写为「原生协议 + 对账」口径（`schema.json` 不再自称接口权威；「生成物」一词只余绑定产物） |
