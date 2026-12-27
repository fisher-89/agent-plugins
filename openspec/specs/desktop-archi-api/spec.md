# desktop-archi-api Specification

## Purpose

定义模块资产的三份分工与生成链：`<archi_models_dir>/<分层目录…>/<叶段>.md` 写理由（无结构文档）、同目录 `<叶段>.schema.json` 写接口（**唯一凭据、手写真相**，装载与写闸共用 `validate_schema` 九道闸），`.i.rs` / `.i.ts` 为两类生成物；加上引用与命名规则、关键字集与类型映射、生成物落点与入口查找、零 diff 门挂载、语言无关纪律、`verify` 闭环与 `bootstrap` 双草稿、模块嵌套与选择性透传、TS 导出闭包取数面。

## Requirements

### Requirement: 契约资产形态与唯一手写真相

模块资产 SHALL 仍按**三份分工**落位，每份只回答一个问题，MUST NOT 相互兼答（**本变更换的是资产③的落位与资产① / ③ 的同目录伴生**）：

| # | 资产 | 载体 | 结构 | 回答的问题 |
|---|---|---|---|---|
| ① | 文档 | `<archi_models_dir>/<分层目录…>/<叶段>.md` | **无结构**（段落自定） | 跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景 |
| ② | 协议 | **包原生语言文件**：`<入口主干>.i.rs` / `<入口主干>.i.ts`（**手写真相**，签名只写一次） | 该语言的原生声明语法（Rust `trait Ops` + `pub struct/enum/type`；TS `export declare function/const/class` + `export interface/type`） | 这条边跨过去时接触面长什么样 |
| ③ | 拓扑 | `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（**每元素一份**，与 ① 同目录伴生） | TOML（强结构，见 `desktop-archi-model` 与 `repo-archi-model`） | 谁在谁的里面、谁依赖谁 |

- **协议文件的地址由模型 TOML 的 `api` 字段给出**（三态，字段定义归 `desktop-archi-model`）：省略 = 由 `entry` 派生默认地址（`paths::api_rel(entry, kind)` = `<入口目录>/<入口主干>.i.<ext>`，与今天的生成物落点公式一字不差）；`"none"` = 显式标记尚未定义 i 文件（零判据）；单条 repo 相对源文件路径 = 显式地址。协议**不落 `<archi_models_dir>`**——它随入口同级（与实现同目录、同主干），文档与模型 toml 仍是统一目录。
- **协议是接口的唯一凭据，零 md 回落**：读面（判据 / 对账 / 投影）SHALL 只从协议文件取接口事实，MUST NOT 解析 md 的 fenced json。协议地址可派生而 i 文件不在盘 ⇒ 判一条 **`apiMissing`**（warn，新占位：旧 `schemaMissing` 腾出的词位）；`api = "none"` ⇒ 无协议面期望、零本值；协议文件在盘而声明集为空（空 `trait Ops {}` 等）⇒ 合法「已声明的空」、零判据。
- **`<叶段>.schema.json` 停读停写（既有）**：它不是任何判据 / 对账 / 生成物 / 检索语料的输入，也不再由任何代码路径读取或写出。盘上存量只是**死文件**；续存期 MUST NOT 被读成「接口真相」（新旧判据不得双读）。
- **文档无结构**：`<叶段>.md` MUST NOT 被任何解析器赋予段语义——零 `##` 段名白名单、零段数约束、零 fence 义务、零 H1 校验。文档是**产品面**：架构页右栏「文档」段直接把路径交给 `FileViewerBlock` 渲染给用户读，故它 MUST 可读、MUST 只留语义，且以**跨 api 视角**写、不按单个接口叙事：内容要点为定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界）/ 模块内共识 / 关键状态、枚举与配置 / 特殊场景（条件 → 反应）；段名与段数自定，有则写、无则省。单个 api 的语义与约束写进协议文件的文档注释（Rust `///`；TS 注释），类型与签名形状由协议声明承载。文档写业务功能与注意事项，不写协议语法（`trait Ops` / `export declare` 写法 / 写闸 / 头注释块等）。
- **名字清单的唯一持有者是协议文件**：Rust = `trait Ops` 的每个方法（op）+ `pub struct` / `enum` / `type`（type）+ `pub use …::X;`（reexport）；TS = `export declare function`（op）/ `export declare class`（class）/ `export declare const`（op，函数值或类构造面认领）/ `export interface` / `export type`（type）/ `export type { X } from './y.i'`（reexport）。**内部定义**（旧 `$defs` 里未在 `properties` 出现的条目）零约定：Rust 非 `pub` / TS 不写 `export` 即内部。文档 MUST NOT 枚举导出名 / 签名 / 类型形状（只有 prompt 与知识文本承载，零机械闸）。
- **`api` 字段只表达资产②的存在意图（三态）**：`api = "none"` 而协议 i 文件在盘 ⇒ `apiUnexpected`（P1，自相矛盾）；`api = "none"` 而 i 文件缺 ⇒ 零 `apiMissing`；`api` 省略且无可用 `entry` ⇒ 派生不出协议地址 ⇒ 静默（零 `outsidePath` / 零 `apiMissing`，D24）。
- **`doc` 字段保留但零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它；保留是为了外部工作区写了 `doc` 不突然变成 `unknownField` 结构错。`api = none` 元素的入口文档仍可由它声明，`archi_module` 照原样投影——那是呈现事实，不是判据。**文档债的判据是派生路径**（`docMissing` 只看 `<archi_models_dir>/<分层目录…>/<叶段>.md` 在不在盘），与 `doc` 字段无关。
- **接口面启用判据已退役**：判据面 MUST NOT 有「接口面是否启用」这一层，全部 `path` 非空元素恒参与判据。冷启动态不是「零判据」，而是「每个协议地址可派生而 i 文件不在盘的元素各一条 `apiMissing`」。
- **不接入文档关联面**：资产 MUST NOT 成为任何「文档关联来源」；正文抵达路径只有三条：`api.contractPath`（doc 路径）/ `api.apiPath`（协议地址，在盘才给串）/ 通用 `read_file` 按路径自取；检索面只收路径串、零正文。
- **与模型同目录伴生（本变更改写）**：`<archi_models_dir>` SHALL 同目录容纳**两份资产**——文档（`<叶段>.md`）与拓扑（`<叶段>.toml`），每元素一份 `.md` + 一份 `.toml` 并排（`models/<FQN 段链去叶段>/<叶段>.md` ↔ `<叶段>.toml`）；**协议随入口落在源目录**（`<入口目录>/<入口主干>.i.<ext>` 或 `api` 给出的显式路径）。三面的分离判据仍是**地址**而非目录级豁免清单；`<archi_dir>/graph/` 整族退役（`graph/model` MUST NOT 再被读出或派生）。模型 toml 的地址由 `api::paths::element_path(root, fqn)` 单点派生（与 `contract_path` 同款）；孤儿扫描按后缀筛（`.toml` 不是 `.schema.json`），`api::diff` 判定逻辑不动。
- **语言面**：文档与模型层 MUST NOT 出现 `crate` / `Cargo.toml` / `Rust` 一类语言专有概念；**协议文件是例外——它就是该包的原生语言**（`.i.rs` / `.i.ts`，扩展名 = 元素实现语言；D17：本仓无 TS 协议实例，协议扩展名唯一 `.rs`，收口关闭）。
- **不再有契约索引**：`<archi_dir>/graph/INDEX.toml` MUST NOT 存在、MUST NOT 被生成或读取；`<archi_dir>/graph/` 随本变更整族退役（模型声明改住 `<archi_models_dir>`）。
- **不再有二级 schema 校验**：draft 2020-12 校验器与 `$id` 注册前置随 schema.json 一起退役；协议的合法性由各语言编译器（已接线 2 份）与写闸（语法 + 命名）承担。

#### Scenario: 三份资产各答一个问题且各得其所

- **WHEN** 审查 `Backend.Infra.ArchiRuntime` 的三份资产
- **THEN** `models/Backend/Infra/ArchiRuntime.md` 是散文（任意段名 / 段数均可）；协议在入口同级 `crates/infra/archi/src/lib.i.rs`（手写原生语言声明面）；`models/Backend/Infra/ArchiRuntime.toml` 只含该元素与其出边；MUST NOT 出现「md 内 fenced json 被当作接口真相」的读取路径

#### Scenario: 文档零结构与 doc 零判据

- **WHEN** 某文档有 10 个自定 `##` 段 + 两张表格 + 两个历史 `api-op` fence，另一文档只有 H1 与一段散文；某元素写 `doc = "./README.md"` 且指向不存在的文件
- **THEN** 两者装载路径完全相同（零解析、零错误、零判据、零计数）；`doc` 零判据、`archi_module` 仍原样投影该值

#### Scenario: 协议缺席与 none 两向可辨

- **WHEN** 三个 `path` 非空元素：一为 `api` 省略且 `entry` 可用而 i 文件不在盘；一为 `api = "none"`；一为 `api = "none"` 而协议地址上 i 文件在盘
- **THEN** 前者恰一条 `apiMissing`（warn）；中者零 `apiMissing`；后者恰一条 `apiUnexpected`（error 档）

#### Scenario: 存量 schema.json 是死文件

- **WHEN** 在 `<archi_models_dir>` 放一份 `<叶段>.schema.json`（内容任意合法 JSON）并跑一次全量检查
- **THEN** 该文件不产生任何判据、不进应写集、不进 `unformatted` / `orphaned`、不进检索语料（文件在盘，但零读取路径）；协议是否在盘才是 `apiMissing` / `apiUnexpected` 的输入

#### Scenario: 模型 toml 与文档同目录且孤儿扫描不受影响

- **WHEN** `models/Backend/Core/Archi.toml` 与 `Archi.md` 并排；跑一次全量检查与 `api::diff` 孤儿扫描
- **THEN** 两者装载路径互不干扰（md 零解析、toml 解析为模型）；`.toml` 不进 `unformatted` / `orphaned`（按后缀筛）；`<archi_dir>/graph/` 不再被任何读面派生

### Requirement: 引用与命名规则

协议文件的标识符与跨元素引用的规则 SHALL 由**语言原生语义 + 三条红线**构成，MUST NOT 引入自制 IDL 的键空间 / `$ref` / `$id` 词汇：

| # | 规则 | 机械面 / 后果 |
|---|---|---|
| R1a | 协议的 `use` / `import` 只能指向**别的元素的协议文件**（+ std / 外部类型库） | `protocolForeignDep`（error）；射程 = TOML 收录集内的协议文件 |
| R1b | 协议 `use` / `import` 到的 `(目标元素, 名字)` MUST 在 relation 的 `apis ∪ types` 里（手写名单 = oracle，D11） | `protocolUndeclaredDep`（error）；同一射程 |
| R2′ | 协议文件 MUST NOT `use` / `import` 实现文件；**签名见证可以写**（`super::…` 是路径引用，不是 `use`） | 写闸 + 抽取器 + 编译器 |

- **跨元素引用 = 经别的元素的协议文件模块路径**：Rust `crate::<entry 模块链>::_api::*` / `<crate>::_api::*`（`#[path = "<入口主干>.i.rs"] pub mod _api;` 提供路径）；TS `import type { X } from '<相对 .i>'` / `import type * as _api from './x.i'`（`paths::ts_import_specifier` 留用：specifier 由来源协议地址到目标协议地址派生）。
- **命名约定只剩三条（Rust）**：① 协议 trait 统一名 **`Ops`**（非 `pub` 是推荐形态，`pub` 也兼容）；② 见证 = **空 `impl Ops for () {}`**；③ 接线 `#[path = "<入口主干>.i.rs"] pub mod _api;`（Rust 引入文件为模块的唯一原生机制；`#[path]` 是字面量，恒为同目录文件名，零 `../`）。TS 侧：`export declare` 成员显式 `public`、constructor 不写 `public`；`export` 即公共面、不写 `export` 即内部；`Promise<T>` 表 async（不可 `declare async`）。
- **注释与文档**：`///`（Rust）/ 文档注释（TS）承载单个声明的调用语义；参数级说明用行内 `//` 或折进方法 `///`（`///` 挂参数是编译错）。
- **名字按元素实现语言习惯写**：Rust 类型 `PascalCase` / 方法 `snake_case`；名字比较逐字相等（MUST NOT 大小写折叠或驼峰归一；协议即源码标识符）。
- **文件内不得重名**：同名两个顶层项 / trait 方法即写闸 `ApiError`（TS 声明合并形态另按语言语义判定）。
- **`derive` 不要求也不限制（D34）**：不新增「缺 derive 报错」判据、不写进知识；derive 里的外部 crate（`serde` / `specta` …）不是 `protocolForeignDep` 的对象（该闸只判 `use` / `import` 是否指向非协议文件）。
- **类型循环**：Rust 不允许类型循环引用（`use` 无环才可编译）；TS 合法（结构类型）。
- **`pub` 可见性不做判据（D35）**：`protocolVisibility` 已否决；可见性写错由编译器（已接线 2 份）或仓内自开的 `unreachable_pub` lint 兜，本能力 MUST NOT 新增可见性判据。
- **旧 IDL 规则整批退役**：`$id` / `title` / 落点三者一致、`$ref` 相对前缀逐字校验、键空间互斥、透传条目形态、`$defs` 同结构不合并——随 schema.json 一起退役（见 REMOVED 各条）；MUST NOT 以换名方式复活为协议规则。

#### Scenario: 红线两闸各一正一反

- **WHEN** 收录集内的某协议文件分别写 `use crate::run::walker::walk_run;`（指向实现文件）与 `use crate::state::_api::ChangeRunStatus;`（指向别元素协议，而 relation 的 `apis ∪ types` 未列 `ChangeRunStatus`）
- **THEN** 前者判一条 `protocolForeignDep`（error，点名目标文件）；后者判一条 `protocolUndeclaredDep`（error，点名 `(目标元素, 名字)`）；把 `ChangeRunStatus` 补进 `types` 后第二条消失；两条均不落写闸（跨文件事实留轮末检查）

#### Scenario: 见证不是 use

- **WHEN** 某 Rust 协议文件写 `trait Ops { async fn walk_run(…) -> ChangeRunStatus { super::walker::walk_run(…).await } }` + `impl Ops for () {}`，实现文件写 `async fn walk_run(…) -> ChangeRunStatus`
- **THEN** 零 `protocolForeignDep`（默认体里的 `super::…` 是路径引用不是 `use`）；签名不符由编译器报 E0061 / E0308；去掉空见证后判 `protocolUnlinked`（S2）

#### Scenario: 命名三约定与负向

- **WHEN** 协议文件分别写 `pub trait Ops { fn a() -> String; }`、`pub trait Protocol { fn a() -> String; }`、`trait Ops { fn a() -> String; }`（两张 trait 名与可见性组合）
- **THEN** trait 名非 `Ops` 写闸 `Err`（trait 名必须 `Ops`）；`trait Ops`（不带 `pub`）与 `pub trait Ops` 都通过；三者盘上字节按各自结论（失败零变化）

#### Scenario: TS 协议声明面与见证形态

- **WHEN** 写 `.i.ts`：`export declare function walkRun(r: RunRequest): Promise<ChangeRunStatus>;` + `export declare class Widget { constructor(name: string); public run(): void; public static refresh(): void; }` + `export interface RunRequest { root: string }`；实现文件写 `import type * as _api from './ops.i';` + `walkRun satisfies typeof _api.walkRun;`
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

#### Scenario: 入口三态各一条

- **WHEN** 分别对「未声明 `entry` 的 `path` 非空元素」「`entry = "none"` 的元素」「显式 `entry = "packages/desktop/src-tauri/src/lib.rs"` 的元素」取 `entry_state`
- **THEN** 依次为 `Absent(Undeclared)` / `Absent(Disabled)` / `Resolved { form: …, entry: … }`；第一例产一条 `apiEntryMissing`（warn）、第二例零 finding；三例的生成集分别为「零」「零」「含 `<入口主干>.i.rs`」；五例均不 panic，MUST NOT 出现任何约定候选

#### Scenario: 入口推导零约定候选

- **WHEN** 对「目录型根 `crates/infra/archi/` 且盘上有 `src/lib.rs` 但未声明 `entry`」的元素取检查面与生成面
- **THEN** 两面皆 `Absent(Undeclared)`、零生成物、一条 `apiEntryMissing` warn；`entry_candidates` 在源码内零命中；MUST NOT 因盘上有 `src/lib.rs` / `index.ts` 而自行推出入口

#### Scenario: 生成物中继元素的 none 不是债

- **WHEN** 对生成物中继元素（`kind = module` / `api = none` / `entry = "none"` / `path = ./packages/desktop/src/types/generated/`）跑一次全量检查
- **THEN** 它零 `apiEntryMissing`、零 `.i`、恰一条 `docMissing`（派生 md 不在盘）；把它改成未声明会立刻多一条 `apiEntryMissing`（warn）——两态可辨即三态第二态的存在理由

#### Scenario: 路径形态非法即拒收（安全边界）

- **WHEN** 元素入口或契约 FQN 取绝对路径 / 含盘符 / 含 `..` 段 / 含空段 / 为空串（如 `entry = "../x.rs"`、`fqn = "App..X"`）
- **THEN** `contract_path` / `schema_path` / `generated_path` / `entry_state` 一律返回空或 `Absent`（`Malformed` 归 `Invalid`），不 panic、不落到仓外；`root.join(绝对路径)` 的「替换 base」与 `..` 的「上溯」因此结构上不可达。**第二层**：写盘单点（`infra/archi` 的 `write_artifacts`）SHALL 另以目标须落在观察根之下（`starts_with(root)`）复核，越界即拒绝并零副作用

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

#### Scenario: check 链三段且 fmt 段为校验模式

- **WHEN** 审查 `package.json` 的 `check` 脚本与三段
- **THEN** `check` 逐字为 `pnpm run server:check && pnpm run bindings:export && pnpm run client:check`；`server:check` 的 fmt 段为 `cargo fmt --all --check`

#### Scenario: 三条驱动面同源可对拍

- **WHEN** 在同一临时根上分别经 IPC `archi_api_check` 与 agent 工具 `archi_check` 的 `artifacts` 各取一次
- **THEN** `unformatted` / `orphaned` 两列逐条相等（同一 `format::artifact_check` 单点）；`archi_check` 的响应内零 `mismatched` / `missing` 键

#### Scenario: 两类差异换面且 `missing` 归判据

- **WHEN** 手改一份协议文件的正文使其与头注释块来源不一致（未跑 format），并另删一份协议文件，再调 `archi_api_check`
- **THEN** 前者进 `unformatted`、后者**不**进任何列（由判据轴 `apiMissing` 报）；`orphaned` 只列盘上不在收录集的 `.i.*`；命令零写盘；出参无 `mismatched` / `missing` 键

#### Scenario: 孤儿协议文件不删只报

- **WHEN** 盘上留一份不在 TOML 收录集的 `foo.i.rs`（历史手写 / 已删元素），调 `archi_api_check` 与 `archi_api_format`
- **THEN** `orphaned` 列出该文件；`archi_api_format` 不改写 / 不删除它（`written` 不含它）；下一次检查 `orphaned` 仍在

#### Scenario: 写盘单点仍在 infra

- **WHEN** 审查 `crates/core/archi/src/**`、`crates/infra/archi/src/**`、`src-tauri/src/commands/archi/**` 的文件系统调用
- **THEN** `fs::write` 与 `create_dir_all` 仅在 `crates/infra/archi/src/api_artifacts.rs` 出现；`core/archi` 侧零写盘调用（`api/format.rs` 纯读盘零写盘、零 `std::process`）；命令层零写盘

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
- **见证与链接**：`<名> satisfies typeof _api.<名>`（函数 / 值 / class）与 `export const X: typeof _api.X = class {…}` = **见证**（S2 / S3，供 `protocolUnlinked`）；`import type * as _api from './x.i'` = **链接**（S1）。
- **命名与形态**：成员必须显式 `public`、constructor 不写 `public`；`declare async function` 语法非法（TS1040，async 写 `Promise<T>`）；`typeof import('./x.i').x` 被 lint 禁，只许命名空间 `import type * as _api`；未用导入报 TS6192 / TS6196。
- **同构产物**：协议声明集与实现导出集产出同构 `ApiSymbol`（`kind` / `name` / `owner` / `face` / `file` / `line`），供同一 `check` 比较（零第二套比较器）。

**实现导出集（沿用）**：

- **入口唯一全量起点**：只有从实现入口可达的导出进公共面（入口声明 + re-export 链）；MUST NOT 把元素目录下未被入口聚合的文件导出并入；入口读不到 ⇒ 空集（`apiEntryMissing` 报）。
- **具名名单精确**：`export { A } from './x'` / `export type { A }` 只把具名项入集；`A as B` 以 `B` 入集；通配 `export * from './x'` 取全量面（`Components.Ui` 的 39 条 `export *` 仍是唯一批量实例）。
- **导出类型轴（value / type）**：`ApiSymbol` 带 `face`（`Type` / `Value` / `Both`）与 `type_only` 来源位；**存在性判据按 `kind + name`，不按 `face` 分叉**；`apiUndeclared` 用 `type_only` 排除面收窄噪声。
- **class / interface 公共成员与继承链物化**、**环防键、去重键、同元素约束（owner 子树）、specifier 解析单点复用（`scan::ts::TsResolver::resolve`）、visibility 一律 `External`、`file` 带定义位置** —— 逐字沿用。
- **`export * as ns` / 跨元素或仓外 re-export / `export default`** 的留白逐字沿用（静默跳过、零 finding）。
- **排除协议文件**：实现导出集 MUST NOT 把 `.i.ts` 协议文件里的 `export declare` 计入实现导出（否则协议自证 `apiUndeclared` / `apiUnfulfilled` 喂满）。

#### Scenario: 旧闭包语义不回退

- **WHEN** 对同一簇夹具（`./x` 导出 `A` / `B` / `C`）分别构造逐名 re-export 与一条 `export *` 两个入口跑实现导出集抽取
- **THEN** 两次产出逐字段相等（同为 3 个符号）；`export { A } from './x'` ⇒ 恰 1 个符号；`export * as ns` / `export default` 零符号

#### Scenario: 本文件具名导出按名字取回

- **WHEN** 入口写 `class Base { run() {} }` + `class Widget extends Base { own() {} }` + `export { Widget as Renamed, helper }`（`function helper` 未导出），另一夹具写 `import { W } from './w'; export { W };`
- **THEN** 前者导出集含 `Renamed` 类型、`own` / 继承的 `run`（owner `Renamed`）与隐式 `new`（owner `Renamed`）、`helper`（`Function`）；后者按 `./w` 的导出面取回 `W` 与成员（`file` 指 `./w`）。把前者改成 `export type { Widget }` ⇒ 声明面与继承成员同批收窄为 `Type`（`type_only = true`）

#### Scenario: 环与菱形确定收敛

- **WHEN** 夹具含 `a → b → a` 的 re-export 环，以及菱形（`entry` 同时 `export * from './l'` 与 `export * from './r'`，两者都 `export * from './leaf'`）
- **THEN** 两次 `extract_element` 均正常返回（零 panic、零无限递归）；环内符号各出现一次、菱形里 `leaf` 的符号按 `(name, kind, owner)` 恰一条；同一输入连续两次调用结果逐字相等

#### Scenario: type-only 收窄为类型面（符号与成员不消失）

- **WHEN** 入口写 `export type { helper, Widget } from './x'`，`./x` 导出 `export function helper()` 与 `export class Widget { run() {} }`
- **THEN** 导出集含 `helper`（`face = Type`、`type_only = true`）、`Widget`（`Type`、`type_only = true`）与成员 `run` / 隐式 `new`（`face = Type`、`type_only = true`，owner `Widget`）；把同一入口改成 `export { helper, Widget } from './x'` ⇒ `helper`（`Value`、`type_only = false`）与 `Widget`（`Both`、`false`，成员 `run` 的 owner = `Widget`）

#### Scenario: class 成员随别名改名

- **WHEN** 入口写 `export { Widget as Renamed } from './widget'`，`./widget` 为 `export class Widget { constructor() {} run() {} }`
- **THEN** 入集符号为 `Renamed`（`Type` / `Both`）与 `run`（`Function`，owner `Renamed`）；构造器映射为 `new`；成员名不变

#### Scenario: 继承成员按派生 owner 物化

- **WHEN** 夹具为 `export class Base { run(): boolean { … } }` + `export class Widget extends Base { own(): void {} }`，入口导出 `Widget`（父类可同文件、具名 import、barrel 或 default import）
- **THEN** 导出集含 `Widget` 类型、`own`（owner `Widget`）与**继承的 `run`（owner `Widget`，`file` / `line` 指 Base 定义处）**；`Base` 自己的 `run`（owner `Base`）若父类也在导出面则并存；把 Base 的 `run` 改成 `private` ⇒ 零继承成员；同一输入两次调用逐字相等

#### Scenario: implements 不提供成员

- **WHEN** 夹具为 `export interface I { run(): void }` + `export class Widget implements I { own(): void {} }`
- **THEN** 导出集含 `I` 的 `run`（owner `I`）与 `Widget` 的 `own`（owner `Widget`），但**没有 owner `Widget` 的 `run`**——`implements` 只断言兼容性；class 要满足成员必须写在 class body 或经 `extends` 链继承

#### Scenario: 继承成员随 type-only 收窄面

- **WHEN** 入口写 `export type { Widget } from './widget'`，`./widget` 的 `Widget extends Base` 且 Base 有方法
- **THEN** 导出集含 `Widget`（`Type`、`type_only`）与 own / 继承成员（`face = Type`、`type_only`、owner `Widget`）；继承展开照常执行，只收窄面、不丢成员

#### Scenario: 同元素约束按 owner 子树裁

- **WHEN** 夹具含三条 re-export：①目标归属本元素子元素（`Owner::Element`，FQN 以 `"{本元素}."` 为前缀）、②目标归属另一个元素、③目标无元素认领（`Owner::None`，如 `@/lib/**` 形态）
- **THEN** 只有 ① 入集；②③ 全部跳过且零 finding、零 panic；把 ① 的 FQN 改成 `"{本元素}Foo"`（裸前缀相同但不分段相等）⇒ 不入集

#### Scenario: 本仓 Components.Agent 取数面恰七名

- **WHEN** 以本仓根对 `Desktop.Components.Agent`（`path = ./packages/desktop/src/components/agent/`，目录型；入口由 ③ 命中目录内 `index.tsx`）取数
- **THEN** 导出集恰 7 个名字 `AgentInput` / `AskAnswerActions` / `AgentSessionView` / `AgentSessionActions` / `AgentSessionViewProps` / `SessionPanel` / `SessionPanelState`（3 个 `Function` + 4 个 `Type`）；`AgentInputProps` / `AgentMessagesProps` / `isToolPart` 零命中（未被 barrel 导出 ⇒ 具名名单不入集）；同一次取数在 `bootstrap` 草稿里表现为非空骨架。**路径形态翻转前后取数结果逐字相同**——入口仍是同一份 `index.tsx`，翻转只改 `kind` 与 `path` 的用法

#### Scenario: 本仓目录模块入口的取数面

- **WHEN** 分别对 `Desktop.Views.Changes`（入口 `views/changes/index.ts`）与 `Desktop.Views.Changes.Renderers`（入口 `views/changes/renderers/index.ts`）取数
- **THEN** 前者导出集恰 `ChangeDetailView` / `ChangeListView` 两名，后者恰 `ArtifactTabs` / `MarkdownDocRenderer` 两名；两元素的目录内其余公开符号（如 `renderers/registry.ts` 的成员、`changes/hooks/**`）**零命中**（未被入口聚合 ⇒ 不在公共面）；`Components.Ui` 的导出面按 39 条 `export *` 取全量（其「目录 = 模块」语义由 `desktop-frontend-module-entry` 定义）

#### Scenario: 留白形态零产出

- **WHEN** 分别对 `export * as ns from './x'`、`export default function f() {}`、`export default class App {}`、`export { f as default }` 四种源文取数
- **THEN** API 符号均零产出；`extract_file` 对 `export … from` / `export *` 的透传仍零符号；具名 `export default class|function` 只进元数据（继承解析与后续 `export { Name }` 取回用），`export { X as default }` 的对外名不是稳定标识符，同归留白

#### Scenario: 解析失败静默跳过

- **WHEN** 入口 `export { usePanelRef } from 'react-resizable-panels'`（仓外包）、`export { X } from './not-on-disk'`（不在盘）两种形态
- **THEN** 两者都被静默跳过：`extract_element` 正常返回（零 panic、零符号、零 finding），`unresolved` 留痕为零（该账只属依赖边抽取）

#### Scenario: 协议声明集只认 declare

- **WHEN** 某元素写 `ops.i.ts`：`export declare function walkRun(r: RunRequest): Promise<ChangeRunStatus>;`、`export declare const useThing: (x: number) => boolean;`、`export declare class Widget { constructor(name: string); public run(): void; }`、`export interface RunRequest { root: string }`、`export type ChangeRunStatus = 'running' | 'completed';`
- **THEN** 协议声明集恰为 op `walkRun` / `useThing`、class `Widget`、type `RunRequest` / `ChangeRunStatus`；实现文件另有 `export async function walkRun(…)` 时该函数只进实现导出集、不进协议声明集

#### Scenario: 见证与链接各归其位

- **WHEN** 实现文件写 `import type * as _api from './ops.i';` + `walkRun satisfies typeof _api.walkRun;` + `useThing satisfies typeof _api.useThing;` + `Widget satisfies typeof _api.Widget;`
- **THEN** 三条见证被识别为 S2 / S3 证据（`protocolUnlinked` 不发）；缺 `satisfies` 则相应链接缺失；`const _: T = x` 形态不算见证（TS6133 不可用）

#### Scenario: 实现导出集排除协议文件

- **WHEN** 某元素实现入口经 `export * from './ops.i'` 或实现代码直接 re-export 协议文件
- **THEN** 实现导出集 MUST NOT 收进协议文件的 `export declare` 符号（协议声明集是唯一来源）；`apiUndeclared` 不把协议声明当未声明导出

### Requirement: 接口定义文件的装载校验与写闸（零第二份校验）

**(本变更为「协议文件的语法 + 命名写闸」：射程从 schema 路径换协议文件名，判据从九道 schema 闸换语法 + 命名，单文件、零模型。)**

协议文件落盘前后的合法性与「协议已校验」SHALL 由**同一判据**判定，两处消费只差错误映射（`write` / `edit` 写闸 → `Err` 零落盘；抽取 / 装载 → 读面错误）：

| 面 | 判什么 | 复用单点 |
|---|---|---|
| **射程识别** | 文件名 `<主干>.i.rs` / `<主干>.i.ts`（**命名判据**，不读模型、不按 TOML 收录集判） | `scan::is_generated_file_name`（命名判据单点；MUST NOT 按 TOML 收录集判） |
| **语法** | Rust：`syn::parse_file` 通过；TS：oxc `Parser` 通过 | `api/extract/rust.rs` / `api/extract/ts.rs` 的两个 parser（**同一份**） |
| **命名** | ① trait 名必须 `Ops`；② 有 `fn` 声明就必须有 `trait Ops`（`pub` 与否均可）；③ Rust 类型 `PascalCase` / 方法 `snake_case`，TS 成员写 `public`、constructor 不写 `public`；④ 文件内不得重名 | `api/naming.rs` 的 `verify_protocol` |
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

#### Scenario: edit 校验候选正文

- **WHEN** 以 `edit` 把一份合法协议里的 `trait Ops` 改成 `trait Ops2`
- **THEN** `Err`（命名闸），盘上字节零变化；改回 `Ops` 后落盘成功并回执

#### Scenario: 写闸不越权判跨文件

- **WHEN** 以 `write` 落一份 `use crate::other::_api::Missing;` 的协议（目标文件不在盘、relation 也未声明该名）
- **THEN** 写闸放行（跨文件事实不属单文件自洽）；随后 `archi_check` 报 `protocolUndeclaredDep`（若名字不在 relation）或 `protocolForeignDep`（若目标不是协议文件）——MUST NOT 在写闸产出第二份跨文件判据

### Requirement: Rust 取数面的模块路径表与 reexport 别名物化

Rust 取数器（`api/extract/rust.rs`）SHALL 让「重导出点改名」与「重导出不改名」都进入代码导出集：逻辑模块路径只能沿 `mod` 的 ident 从 crate 根拼出（`ApiSymbol.file`、文件名与 `#[path]` 都对不上逻辑名），故在 `walk_modules` 顺手建表，收集完成后一趟解析——`Rename` 叶物化、`Name` 叶原地升级。

- **模块表**：`Collected` SHALL 增 `modules: BTreeMap<String, ModuleEntry>`（crate 根键 = `""`）与 `use_facts: Vec<UseFact>`；`ModuleEntry` 记 `direct`（该模块直接声明符号在 `symbols` 里的下标，声明序稳定句柄）、`reachable`（经 `pub mod` 链含 glob 出线可达）、`in_test`（`#[cfg(test)]` 子树内）、`file`（定义所在文件，内联 mod 与父同）。`symbols` 只 push、不改序。
- **路径拼法**：`walk_modules` 增形参 `module_path: &str`；`join(parent, name) = if parent.is_empty() { name } else { format!("{parent}::{name}") }`；三形态（内联 `mod a { … }` / `mod op;` 文件 / `#[path = "x.rs"] mod _api;`）共用「child = 父路径 + `mod` 的 ident」（不取文件名）；内联 mod 的 `directory` 沿用父（既有行为不扩展）。
- **内联双递归清理**：`walk_items` SHALL 增 `descend_inline: bool`：`extract_file` 传 `true`，`extract_crate` 与 `walk_modules` 两处传 `false`（钉点：内联 mod 含两个 `pub fn` 时 `inner.len()` 由 2 → 1）。
- **`Rename` / `Name` 叶都保留原路径**：`flatten_use_tree` 的 `Rename` 叶 SHALL 产 `UseFact { module, reachable, in_test, public, segments, local, renamed: true }`（`segments` = `a::b::validate` 的原路径段、`local` = 别名），`Name` 叶 SHALL 产 `UseFact { …, renamed: false }`（`segments` = 原路径段、`local` = 本地名）；两类叶**都**走路径解析（Name 叶不再走按名升格）。`pub(crate) use` 暂不收（与今天 `collect_reexports` 的 `is_pub` 一致）。
- **解析与物化**：全部 walk 完成后 SHALL 跑 `resolve_aliases(&mut Collected)`，对每条 fact（**不按 `renamed` 设门槛**，两类叶都入解析）：① 路径归一（`crate::X` → 根；`self::X` → 当前模块；`super::X` → 当前模块逐段上溯；前导 `::` / 裸 `X` → 先试当前模块、再试 crate 根）→ ② 最长模块前缀命中 `modules` 的键 → ③ 余 1 段 `name` 查该模块的 exports（初值 = 各模块 `direct` 里 `owner == None` 的符号；glob 展开见「Rust 取数面的 glob 统一解析与导出展开」）→ ④ 命中后按叶型分两臂：
  - `renamed == true`（**克隆物化**）：**克隆**目标符号——`name = local`、`visibility` 按三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余（私有模块里的 `pub use` / `pub(crate) use`）→ `CrateOnly`）、`file` / `line` 取**目标定义处**、`owner = None`——追加进 `symbols` 并登记 `exports[(fact.module, local)]`。物化不区分 kind（全 kind）。
  - `renamed == false`（**Name 叶原地升级，不克隆**）：MUST NOT push 新符号——只登记 `exports[(fact.module, local)] = target_index`（供链式 fact 继续查）并原地把 `symbols[target_index].visibility` 按同一三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余 → `CrateOnly`）重设；`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处不动——`pub use` 的语义是「不创造名字，只改变名字对外可达的范围」。
  - 目标是 `mod` 不是符号（`pub use a::Sub;`）：`symbols` 里查不到 ⇒ 静默跳过——**设计留白，不猜**。
- **别名链与失败面**：别名链（`A as B` 再 `as C`）SHALL 多趟不动点 + `resolved` 防重；解析失败（目标模块不在表 / 目标名不在 exports / `super::` 越界）SHALL 静默跳过（零 finding、零 panic，与 TS 闭包「解析不到跳过」同口径）。链式 Name 叶（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage → parser::coverage::parse_coverage`）与经 glob 出线的目标（`pub use crate::{CheckConfig, IgnoreRule}`，真身在 `_api`）要 exports 登记与 glob 展开（见「Rust 取数面的 glob 统一解析与导出展开」）都到位才通。
- **边界命中（B1 前置）**：`nested_boundaries` 命中（后代元素的文件 / 目录）的模块 SHALL 把其声明的自由符号名**只读登记**进名字表供别名解析查，符号 MUST NOT 并入父导出集（子树仍不进模块表 ⇒ 边界命中别名不再一律解析失败）。
- **`upgrade_reexported` 退役与 owner 传播**：全局按名升级 MUST 整段退役——`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 的 `wildcards` 参数）一并删除，**不留按名残留**（唯一升级通道 = 按解析到的 index 原地升 `External`）。`owner` 二次传播 SHALL 在 `expand_inherited` 之后统一跑一遍：`external_types` = `visibility == External ∧ kind != Function` 的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`（幂等：多条 fact 指向同一 index 重复设 `External` 无害）。`pub use x::*` 的可达性 / 名字面 / exports 展开一律归「Rust 取数面的 glob 统一解析与导出展开」，不在本条另立通道。

#### Scenario: 根与模块 entry 的别名均物化为 External

- **WHEN** 夹具 A 写 `mod ask; pub use ask::validate as ask_validate;`（`ask.rs` 有 `pub fn validate(args: &Value) -> Result<AskQuestion, String>`）；夹具 B 写 `pub mod ask;` 且 `ask.rs` 内 `mod inner; pub use inner::validate as x;`
- **THEN** 两者导出集各含 `ask_validate` / `x`（`visibility = External`），`params` / `returns` 与目标 `validate` 相同（克隆），`file` / `line` 指向目标定义处、`owner = None`

#### Scenario: 契约反证不按名撞运

- **WHEN** 同一夹具上另写契约 op `validate`（代码只有别名 `ask_validate`），再写一份声明 op reexport 键 `ask_validate` 的契约
- **THEN** 前者报一条 `apiMissing`（点名 `validate`）；后者零 `apiMissing`（`ask_validate` 在导出集里）；两次都只用 `extract_element` 的真实抽取结果

#### Scenario: 内联 mod、`#[path]` 与目录 mod 的路径拼法

- **WHEN** 分别构造 `pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;`、`#[path = "x.rs"] mod _api;` + `pub use _api::foo as bar;`、目录模块 `mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;`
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

#### Scenario: Name 叶走路径解析原地升级（不克隆符号）

- **WHEN** 夹具写 `mod ask { pub fn validate() {} }` + 根 `pub use ask::validate;`
- **THEN** `symbols` 里 `validate` 恰 1 条（MUST NOT 出现同名副本）；该条 `visibility` 由 `CrateOnly` 原地变 `External`（`public` ∧ `module.reachable`）；`file` / `line` / `owner` 保持定义处不动；`exports[("", "validate")]` 指向该符号

#### Scenario: 同名符号不再按名误升

- **WHEN** 夹具写两个私有模块各含 `pub fn run() {}`（`a::run` 与 `b::run`），根只写 `pub use a::run;`
- **THEN** `a::run` 原地升 `External`；`b::run` 维持 `CrateOnly`（旧 `upgrade_reexported` 会按全局名把两条一起升——已退役，零按名残留）

#### Scenario: 链式 Name 叶经 exports 与 glob 展开接通

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod _api;`（内有 `pub struct CheckConfig`）+ 根 `pub use _api::*;`，另一模块写 `pub use crate::CheckConfig;`
- **THEN** 根 exports 收 `CheckConfig`（glob 展开全 kind）；另一模块的 Name 叶经 exports 命中并原地升级；`symbols` 里 `CheckConfig` 恰 1 条、`visibility = External`

#### Scenario: 目标为 `mod` 的 `pub use` 静默跳过

- **WHEN** 写 `pub mod a { }` + 根 `pub use a;`（目标是 `mod` 不是符号）
- **THEN** `symbols` 里查不到 ⇒ 零新符号、零 finding、零 panic，其余符号不受影响（设计留白，不猜）

#### Scenario: owner 传播在 expand_inherited 之后统一生效

- **WHEN** 夹具有 trait `T`（`pub trait T { fn m(&self) {} }` 默认方法）与 `impl T for S { … }`，根 `pub use ask::S;` 把 `S` 原地升 `External`
- **THEN** `expand_inherited` 之后统一 owner 传播：`owner = S` 的成员（含继承来的默认方法 `m`）变 `External`；仅 `CrateOnly` 的类型名不在 `external_types` 里，其 owner 成员不被误升

### Requirement: Rust 取数面的 glob 统一解析与导出展开

`pub use x::*` 的三条分散近似通道（可达性按 ident 名撞且只对根的直接子模块生效、名字面按全局名字、alias 解析空缺）SHALL 统一成**一套**解析：一条 `GlobFact` + 一张模块表 + 一次可达闭包；可达性 / 名字面 / exports 展开三处都成为同一解析结果的消费方。

- **Glob 事实采集**：`flatten_use_tree` 的 `Glob` 分支 SHALL 把**完整 `stack`**（`Vec<String>` 路径段，不再只留末段名）作为 glob 目标段收集 → `GlobFact { module, segments, in_test, public }` 落 `Collected.globs`；`collect_use_facts` 的局部 `wildcards` 不再丢弃。根 / 内联 / 文件模块的 `pub use x::*` 全部进表；边界命中模块仍走 `collect_boundary_symbols`（不产 glob 事实）。`walk_modules` 递归传 `&[]` 取消——glob 不再只对根的直接子模块生效。
- **模块解析**：`resolve_module(start, segments) -> Option<module_key>` SHALL 复用 `normalized_bases` 的路径归一（`crate::` → 根；`self::` → 当前模块；`super::` 逐级上弹（越界 ⇒ `None`）；前导 `::` / 裸名 → 先当前模块、再 crate 根），但**整段都是模块路径**（不像 `module_and_name` 把末段当名字）；解析不到（不在 `modules` 表）或命中边界模块 ⇒ 跳过（零 finding、零 panic）。
- **`ModEdge`**：`walk_modules` SHALL 补记父子边 `ModEdge { parent, child, is_pub, in_test }`。
- **可达闭包（不动点）**：种子 = crate 根可达；`ModEdge` 的 `pub` 边：父可达 → 子可达（`in_test` 边不传染生产面）；glob 边：源可达 ∧ 非 `in_test` → 目标模块「公开面出线」（并入可达闭包）；回写 `modules[*].reachable`（`resolve_aliases` 的 `module.map_or(fact.reachable, |e| e.reachable)` 读它）。
- **`declared_pub` 位 + 后提升**：`walk_items` SHALL 记 `declared_pub: bool`（`pub` ∧ 非 test）；可达闭包算完后，对「新可达模块里 `declared_pub && CrateOnly`」的符号改 `External`；`TraitInfo.visibility`（`record_trait` 的快照）与继承方法的可见性同批刷新（在 `expand_inherited` 之前）。`CrateOnly` 同时覆盖 `pub`（私有模块）与 `pub(crate)`，光凭现有 `Visibility` 分不出该不该提——这是 `declared_pub` 存在的唯一理由。
- **exports 展开 glob**：`resolve_aliases` 的 exports 不动点加入 glob 边展开：`parent` 的 glob 目标 `child` 的 exports 名字（**全 kind**，Rust glob 连 `pub fn` 一起）并入 `parent`。
  - 优先级：显式（`direct` / 具名 `pub use`）压 glob（先 direct 后 glob，`or_insert` 语义）；
  - 两条 glob 带同名不同 index ⇒ **不登记**（lookup 不到就静默跳过，零 panic）——不用表结构表达歧义，在展开时判；
  - `#[cfg(test)]` 的 glob（`in_test`）不喂生产面；
  - glob 目标若命中边界模块（不在 `modules` 表）→ 跳过（「边界名字表可解而不并入父导出集」的锚不变）。
- **不做 lookup 递归回退**：exports 只建一次表；`lookup_alias_target` MUST NOT 改递归形态。

#### Scenario: 根 glob 展开让链式再导出可解

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod _api;`（内有 `pub struct CheckConfig`）+ 根 `pub use _api::*;`，另一模块写 `pub use crate::CheckConfig;`
- **THEN** glob 边使 `_api` 出线（`reachable` 回写为 true）、`CheckConfig` 经 `declared_pub` 后提升为 `External`；exports 根展开出 `("", "CheckConfig")`；另一模块的 Name 叶命中并原地升级；`symbols` 里 `CheckConfig` 恰 1 条

#### Scenario: 多段与嵌套 glob 按完整模块路径解析

- **WHEN** 夹具写 `mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::*;`，另有无关的 `mod b { pub fn g() {} }`
- **THEN** 只有完整段 `a::b` 被解析并展开（`f` 出线）；无关的 `mod b` 不因 ident 名 `b` 被命中（`g` 无变化）；glob 目标在任意模块（不限根的直接子模块）同样生效（递归 `&[]` 已取消）

#### Scenario: 可达闭包由 `pub mod` 边与 glob 边共同构成

- **WHEN** 夹具 A 写 `pub mod a { pub mod b { pub fn f() {} } }`；夹具 B 把 `mod b` 改私有（`mod b { pub fn f() {} }`）；夹具 C 在 B 上加根 `pub use a::b::*;`
- **THEN** A：`f` 经 `pub mod` 边可达（`External`）；B：`f` 为 `CrateOnly`（私有模块里的 `pub` 未出线）；C：glob 边让 `a::b` 出线（`reachable = true`），`f` 经后提升变 `External`

#### Scenario: 冲突规则——显式压 glob、两 glob 同名不登记

- **WHEN** 夹具 A 写根 `pub fn f() {}` 与 `mod a { pub fn f() {} pub fn g() {} }` + 根 `pub use a::*;`；夹具 B 写 `mod a { pub fn x() {} }`、`mod b { pub fn x() {} }` + 根同时 `pub use a::*; pub use b::*;`
- **THEN** A：`("", "f")` 指向显式声明（direct 压 glob，glob 不覆盖），`g` 正常展开；B：`x` 不登记（两条 glob 同名不同 index 视为歧义，lookup 不到就静默跳过，零 panic、零 finding），其余名字照常展开

#### Scenario: `#[cfg(test)]` glob 与边界模块跳过

- **WHEN** 夹具 A 写 `#[cfg(test)] mod tests { pub use super::f::*; }`；夹具 B 的 glob 目标文件命中后代元素边界（不进 `modules` 表）
- **THEN** A：test 树里的 glob 不喂生产面（目标模块不出线、不参与 exports 展开）；B：跳过、零 finding、零 panic；「边界名字表可解而不并入父导出集」的口径不变

#### Scenario: `declared_pub` 后提升区分 `pub` 与 `pub(crate)`

- **WHEN** 私有模块内同时有 `pub fn a() {}` 与 `pub(crate) fn b() {}`，该模块经 `pub mod` 链或 glob 边变为可达
- **THEN** `a` 由 `CrateOnly` 升 `External`、`b` 维持 `CrateOnly`（`declared_pub` 只记 `pub` ∧ 非 test）；`TraitInfo.visibility` 与继承方法的可见性同批刷新（在 `expand_inherited` 之前）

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

- **WHEN** 仿既有夹具写 `#[path = "lib.i.rs"] mod _api;`（内有 `pub type IsIdentifier = fn(&str) -> bool;`）+ 根 `pub use _api::*;`
- **THEN** `IsIdentifier` 经 `declared_pub` 后提升为 `External`（`mark_declared_pub` 必调）；漏调的对照实现停在 `CrateOnly`

#### Scenario: BareFn 原文可见

- **WHEN** 以 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option<u8>` 为别名 RHS 抽取
- **THEN** 三者的 `Unknown` 原文依次为 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option`（`quote_like` 只认 Path / Reference / Tuple / Slice / BareFn，深一层实参不求值）

### Requirement: 协议原生写法（Rust `trait Ops` / TS `export declare`）

协议文件 SHALL 用该包的原生语言以「**签名只写一次**」形式手写（等价 `.h` / `.pyi` / `.d.ts`），且 MUST 是该语言唯一的声明面语法：

- **Rust = A 形态（D2）**：
  ```rust
  /// 本元素的公共操作面。
  #[allow(dead_code, async_fn_in_trait)]
  trait Ops {
      async fn walk_run(worker: Arc<dyn WorkerAgentPort>, …) -> ChangeRunStatus {
          super::walker::walk_run(worker, …).await
      }
      fn new_run_id() -> String {
          super::walker::new_run_id()
      }
  }
  impl Ops for () {}
  ```
  签名写一次——写在 `trait Ops` 方法（**默认体**）：体内单行转发 `super::` 同名实现（参数/返回不符由编译器 E0061 / E0308 报）；`trait Ops` **不带 `pub`**，头部加 `#[allow(dead_code, async_fn_in_trait)]`（非 `pub` trait 的 `dead_code` + async trait 方法 lint 豁免）；async 直接写 `async fn`（不再强制 RPITIT `-> impl Future<…> + Send`）；见证 = 空 `impl Ops for () {}`（`()` 是 std 类型，零告警、不造假类型；仅作 S2 见证标记）；负向：签名不符 = E0061 / E0308（默认体调用点）。Rust 自由 `pub fn f();` 无体 = E0642 ⇒ `trait` 是 Rust 唯一的声明面语法；`extern` 块是 FFI 语义，不可用。
- **TS（D3）**：`export declare function <名>(…): T;`、`export declare const <名>: (…) => T;`、`export declare class <名> { constructor(…); public run(): void; public static refresh(): void; }`、`export interface <名> { … }`、`export type <名> = …;`；async 只靠 `Promise<T>`（`declare async` = TS1040）；`export` 使它成为模块而非全局脚本。
- **见证（TS）**：`<名> satisfies typeof _api.<名>`（表达式语句，编译零输出、不报 unused）或 `export const X: typeof _api.X = class {…}`（类构造面）；`const _: T = x` 不可用（noUnusedLocals TS6133，`_` 前缀不豁免）；`typeof import('./x.i').x` 被 `consistent-type-imports` 禁 ⇒ 必须 `import type * as _api from './x.i'`。
- **接线**：`#[path = "<入口主干>.i.rs"] pub mod _api;`（+ 按元素 kind 的 `pub use` / `pub(crate) use` 重导出）；已接线两份照抄现状（`core/archi` / `infra/archi`）；**不新增接线**（D25：25 份里 2 份）。
- **协议签名只写一次**：协议文件 MUST NOT 写 `impl` 方法体（`impl Ops for ()` 空见证除外）；签名在 `trait Ops` 方法默认体里只写一次并单行转发 `super::` 同名实现；`impl` 块写在模块内任意手写文件。文件命名 `.i.rs` / `.i.ts` 即「协议 / 手写」分界。
- **头注释块（R0，`archi_api_format` 维护）**：协议文件顶部是标记围栏块（`// >>> archi-protocol-header … // <<<`），承载实现侧须知（接线 / 见证写法 / lint 陷阱 / 跨元素纪律）；`MUST NOT` 手改块内文本（由 `archi_api_format` 幂等替换）。

#### Scenario: Rust A 形态编译过且负向必诊

- **WHEN** 在临时 crate 写 `trait Ops { async fn f(x: &str) -> String { super::imp(x).await } }` + `impl Ops for () {}`，再另写负向（默认体转发到签名不符的实现，或 `trait Ops` 名不对）
- **THEN** 正向 `cargo check -D warnings` 零告警；负向报 E0061（参数个数不符）/ E0308（参数或返回类型不符）；把声明换成自由 `pub fn f();` 报 E0642

#### Scenario: TS declare 与 satisfies 过 strict

- **WHEN** 按 D3 写 `ops.i.ts` 与实现文件（`import type * as _api from './ops.i';` + `<名> satisfies typeof _api.<名>;`），再写负向（返回类型不符 / `declare async function` / `const _: T = x`）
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

- **规则管道**：`format_source(source) -> Result<String, ApiError>` 顺序过 `RULES`；**现在只 R0 头注释块**（标记围栏块）；R1 `use` 归组 / R2 定义按类别固定序 / R3 `trait Ops` 方法按声明序 / R4 TS imports 归 `vp fmt` —— 均在**未来位**，本变更 MUST NOT 实现。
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
- **同源 resolver**：`scan::resolve` 的 Rust resolver SHALL 能解 `crate::state::_api::{X}`（`#[path] mod _api` → `state.i.rs`），与 `extract/rust.rs` 的 `#[path]` 定位用**同一条**「模块树 → 文件」映射。
- **实现导出集**：抽取时**排除协议文件**（`.i.*` / `#[path] mod _api` 指向的文件）；否则协议里的 `trait Ops` / `impl Ops for ()` / 常量被当实现导出 ⇒ 协议自证 `apiUnfulfilled` / `apiUndeclared` 喂满。
- **协议声明集（只读协议文件）**：

  | 语言 | 读什么 |
  |---|---|
  | Rust | `trait Ops` 的每个方法 = op（`async fn` / 返回 `impl Future<…>` 判 async）；`pub struct` / `enum` / `type` = type；`pub use …::X;` = reexport；`impl Ops for ()` / `impl <C>Protocol for <C>` = **见证**（不进导出集，供 S2） |
  | TS | `export declare function` / `const` = op；`export declare class` = class；`export interface` / `type` = type；`export type { X } from './y.i'` = reexport；`satisfies typeof _api.x` = 见证（S2 / S3）；`import type * as _api from './x.i'` = 链接（S1） |

- **同构产物**：两集合都产出 `ApiSymbol`（`kind` / `name` / `owner` / `face` / `file` / `line`）⇒ 判据继续用同一条 `check`（**零第二套比较器**）。
- **`apiUndeclared` 只报非 Function**（沿用既有口径）：协议文件的 reexport（`pub use … as …`）在 Rust 侧是 Function 符号，不触发。
- **存量读数**：今天 25 份 `.i.rs` 里只有 `use serde::…` / `use std::…` ⇒ 读它们不新增元素间边；跨元素边等新协议写出来（`use crate::…::_api::…`）。
- **旧 schema 抽取面退役**：`extract/rust.rs` 的 `pub type <F> = fn(…)` 形态与 `emit` 的「生成物投影」不再有输入；抽取器只读取数事实，不为渲染服务。`naming.rs` 的 `function_alias` / `pascal_case` / `x-function.owner` 随生成器退役。

#### Scenario: 协议文件不进实现导出集

- **WHEN** 某 Rust 元素入口写 `#[path = "lib.i.rs"] mod _api; pub use _api::*;`，协议文件写 `trait Ops { fn f() -> String { super::f() } }`、`impl Ops for () {}`、`pub struct X;`
- **THEN** 实现导出集不含 `Ops` / `X` / `f`（协议文件被排除）；协议声明集含 op `f`、type `X` 与见证 `impl Ops for ()`；`apiUndeclared` 零命中（协议声明不算未声明导出）

#### Scenario: scan 读 `.i.*` 且 resolver 同源

- **WHEN** 两元素协议文件写 `use crate::state::_api::ChangeRunStatus;`（`#[path = "state.i.rs"] mod _api;` 在 `state.rs`）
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
| **S1** | **use / import** | 实现侧有没有把协议引进来的证据 | 入口有 `#[path = "…i.rs"] mod _api;`（接线）且实现文件 `use …::_api::…` | 实现文件 `import type * as _api from './x.i'` | 不引也不报错：自己写一份同形状类型照样编译 |
| **S2** | **继承 trait / struct** | 有没有「认领」（见证） | 协议文件有 `impl Ops for ()`；class 有 `impl <C>Protocol for <C>` | 函数 `satisfies typeof _api.x` / `export const f: _api.F = …`；class `implements _api.X` | 见证是**可选的**：不写就没有比较对象，tsc 静默 |
| **S3** | **继承 `<C>Constructor`** | 类的构造面有没有认领 | 无独立概念（`fn new` 在 trait 里 ⇒ 缺它由默认体调用点报 E0061） | `typeof _api.X`（`export const X: typeof _api.X = class {…}`） | 同上：类值侧认领可选 |

- **形态**：词 `protocolUnlinked`；`category = protocol`；**severity = warn**（名字面仍由 `apiUnfulfilled` / `apiUndeclared` 判）；同词分指（`message` 点明缺哪一条链接——`use` / `import` · `impl-trait` · `constructor`——并点名期望落在哪个文件）。
- **读数预期（D25）**：23 个未接线元素各出 1 条 S1 的 `protocolUnlinked`（warn）——真实债读数，不是缺陷。
- **对账口径**：名字面沿用 `apiUnfulfilled`（协议有、实现无）/ `apiUndeclared`（实现有、协议无，只报非 Function）/ `apiShadowing`（父协议与子元素协议的类型名集交集非空）；`apiRelationMismatch` 改读「目标元素协议公共面」。
- **单点**：对账在 `api/check.rs` 单点（与既有 `check` 同一实现）；`protocolUnlinked` 的判定证据来自协议声明集（见证 / 链接）与 `scan` 的接线事实；MUST NOT 在 `dto` 或命令层另写一份。
- **无生成物**：`apiUnfulfilled` / `apiUndeclared` 的对象从「schema 声明」换「协议声明」；判据名字、档位、`category` 分组、稳定序、`occurrences` 聚合逐字沿用（除词表改名，见 `desktop-archi-api-check`）。

#### Scenario: 三条链接各缺一条

- **WHEN** 构造三个元素：① 协议与实现都全但入口无 `#[path] mod _api` 接线；② 协议有 `trait Ops` 而实现文件缺 `impl Ops for ()` 见证；③ TS 类协议有 `export declare class X` 而实现文件写 `export class X {}` 未写 `satisfies typeof _api.X`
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
|------|------|----------|
| `crates/core/archi/src/api/mod.rs` | 契约面装配与出口 | 出口恰八行（与实现相的函数表逐项相等）：`meta() -> ApiMeta`（生成载元单点）/ `enabled(root, elements) -> bool`（契约面启用判据，**本变更收紧**：= 任一 `path` 非空元素的入口文档载体在盘且 `DocFact::Present { has_api_fence: true }`，MUST NOT 退化为「递归任意 `*.md`」）/ `load_contracts(root, elements) -> Result<ApiSnapshot, ApiError>` / `render_all(root, snapshot) -> Result<Vec<GeneratedFile>, ApiError>` / `bootstrap(root, element) -> Result<String, ApiError>` / `check(input) -> Vec<ArchiApiFinding>`（判据语义归 `desktop-archi-api-check`，此处只登记它是契约面唯一出口）/ `api_ref` / `api_ref_of`（契约状态投影两入口）；MUST NOT 另立「比对 / 归一」函数——一致性由 `generate --check` 字节比对 + 编译器两步回答；纯读盘、零写盘、零 spawn。`ApiSnapshot` 为「契约 / 内存 schema / 代码符号集」三面，**不含缺契约清单**（缺口由判据 ② 从模型意图与 `contracts` 的差集直接得出，MUST NOT 另存第二份同一事实）；`index_entries` 的 `degraded` 经 `schema::degraded_marks`（零第二套遍历；口径改一处两处随动）；`render_all` / `generated_path_of` / `index_entries` / `element_symbols` / `bootstrap` 取 `paths::entry_state` 的 `Resolved` 入口（`path.first()` 退出落点面）；无可用入口的元素不产 `.i.*`、`INDEX.toml` 的 `generated` 留空；出口八行与 `ApiSnapshot` 三面零变化；两处调用点补 `elements` / `element`（`element_symbols` 与 `bootstrap`；两者本已持有）；`bootstrap_text` 注记改 `symbol.file`（`entry` 退出注记面）；`entry_state` 取数方式与「无入口不产 `.i.*`」逐字不变 |
| `crates/core/archi/src/api/mod_test.rs` | 索引语料 | `degraded` = 全深度标记出现次数（嵌套属性位计入）；演练 fixture 三处 ⇒ `3`；既有 `render_all的index_degraded派生` 的布尔 fixture 改为词表字符串；bootstrap 注记用例改为「符号定义文件」口径并新增子模块用例 |
| `crates/core/archi/src/api/check.rs` | 十三条判据单点求值（两支首错短路归 `desktop-archi-api-check`） | `check(ApiCheckInput) -> Vec<ArchiApiFinding>`：none 支（`apiUnexpected` → `docMissing` → `docNotFound`）与 declared 支（`docMissing` → `apiDocMissing` → `apiUnexpected` → `apiEntryMissing` → `apiMissing` → 一致性）各首错短路，`apiEntryMissing` 仍经 `entry_state`（`Absent` / `Invalid(_)`，文案按 `EntryProblem` 分列理由）；**已删** `has_generated`（`.i` 的存在不再是入口的替代证据）；`apiDocMissing` 只读 `input.doc_facts`；判据定义归 `desktop-archi-api-check` |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | `apiEntryMissing` 四理由各一条；`Resolved` 元素不报 ①；`api = none` + `entry` 有值 ⇒ 零判据；`.i` 在盘但无入口仍报 ①；夹具补 `file`（判据断言值零变化） |
| `crates/core/archi/src/api/diff.rs` | 三类差异比对 + 孤儿扫描两处派生 | `api_dir_artifacts(root)` 派生 `<archi_models_dir>/**` 的 `*.schema.json` 与 `<archi_graph_dir>/**` 的 `INDEX.toml`，两处共用**同一私有递归**（收面判据由「等于索引路径」换成「以 `suffix` 结尾」；深度上限 / 符号链接不跟随 / `read_dir` 只此一处照搬，MUST NOT 出现第二份手写递归）；`orphaned` / `mismatched` / `missing` 三列语义零变化（`orphaned` 仍按命名判据与落点深度无关） |
| `crates/core/archi/src/api/emit/mod.rs` + `emit/{rust,ts}.rs` | 渲染面 | 逐字不变（`EmitTarget.form` 仍由调用方给、渲染器零形态推导）；`EntryForm` 三值保留供 TS 侧形态位；`ts_import_specifier` 的接线归后续 change（本变更显式留白） |
| `crates/core/archi/src/model.rs` / `parse/toml.rs` / `dto.rs` | 字段面（定义与解析见 `desktop-archi-model`） | `Element.entry` / `RawElement.entry` / `ArchiElement.entry: Option<String>`（缺省 `null`，显式字段不省略）；`deny_unknown_fields` 面内，拼错的字段仍 `unknownField` |
| `crates/core/archi/src/api/paths.rs` | 契约与生成物路径单点 | `normalize_root` / `module_name(element_root)`（Rust / TS 透传命名唯一产出点，**MUST NOT** 参与生成物文件名）/ `rust_module_path(element_root)`（Rust 透传模块路径唯一产出点，MUST NOT 由入口主干互推——`archi-runtime` / `archi` / `lib` 三名互不相等）/ `domain_of(fqn)` / `directory(root)`（转发 `foundation::layout::archi_models_dir`，原 `archi_api_dir` 转发点已退役） / `index_path(root)`（= `foundation::layout::archi_graph_dir(root).join(INDEX_FILE_NAME)`，MUST NOT 由 `directory(root).join(…)` 派生）/ `index_path(root)` / `language_of(file)` / `generated_kind(language)`（语言分派单点，输入改**入口**扩展名）/ `contract_path(root, fqn)` / `schema_path(root, fqn)` / `entry_candidates(element) -> Vec<String>`（**纯文本、零 IO**，三态解析链的唯一产出点）/ `EntryState` + `EntryProblem` + `entry_state(root, elements, element)`（首个落盘候选 + 四条判据的唯一判定点，读盘只在此）/ `EntryForm` 三值（`Crate` / `SubdirModule` / `SingleFile`）由「入口与根的关系」派生（入口 == 根 → `SingleFile`；入口以 `src/lib.rs` 收尾 → `Crate`；其余 → `SubdirModule`），只供 `EmitTarget.form`（TS 侧形态位，本期零 `.i.ts` 实例）/ `generated_path(root, entry, kind) -> Option<PathBuf>`（入参是**入口**而非元素根，产出 `<入口目录>/<入口主干>.i.<ext>`；无入口即 `None`）/ `ts_import_specifier(form, name)`（**待接线留白**：TS 侧入口同级规则的真值尚待前端契约变更实现，MUST NOT 当作既有真值）/ `ref_relative(from_fqn, to_fqn)`；**已删** `mod_path_attr`（`#[path]` 值恒为入口同级文件名，等值性由 `paths_test` 直接断言）；全经 `api::paths` 与 `foundation::layout` 派生（契约目录 = `archi_models_dir`、索引 = `archi_graph_dir`），零行内 `api` / `models` / `graph` 段与零手算相对路径；`module_name` 是纯派生零形态判据；**四类路径派生 MUST 做路径形态校验**（FQN / 元素 `<root>` / 入口非 repo 相对形态——绝对路径 / 盘符 / `..` 段 / 空段 / 空串——即 `None` / `Malformed`），否则 `Path::join` 会替换 base 或上溯，把在盘探测与工具写盘带出仓库；末段进目标语言源码时的形态闸按语言分列（Rust 由 `is_module_segment` 判「标识符且非关键字」，TS 零筛选走 `ts_string_literal` 转义） |
| `crates/core/archi/src/api/paths_test.rs` | 路径面语料 | 解析链三态（显式 / 文件型根 / 约定默认 / `Absent`）+ 四条判据各一反例 + 单文件根声明别的文件 → `OutsidePath`；`generated_path` 三形态落入口同级；`#[path]` 字面量 == `generated_path().file_name()` 自证；`mod_path_attr` 零命中（已删）；`ts_import_specifier` 既有两值在案并标注待接线 |
| `crates/core/archi/src/api/contract.rs` | `<叶段>.md` 解析 + 装载期闸 | H1 锚点校验、`### <op-id>` 分段、三类 fence 提取、双向 gate 三条校验、构造器声明检测；错误带文件与行；`verify` 在同趟遍历内续判 `required ⊆ properties`（族别数不变、不拆第二个公开入口、零 pointer-less 文案），属性键族与 `required` 族的错误带 JSON pointer（`$defs.<name>.properties.<key>` / `$defs.<name>.required[<i>]`）与族别化出路句（`data-testid` 一类键不进契约） |
| `crates/core/archi/src/api/contract_test.rs` | 装载期闸语料 | `data-testid` 首层键 ⇒ 报错含 pointer 与出路句；`required` 悬垂 ⇒ 报错含 `required[0]`；自洽契约通过且渲染为必填 |
| `crates/core/archi/src/api/schema.rs` | `$defs` 规则 + 装配 + 债表扫描（说明段目录串换段） | `build_index` 说明段的「契约面：目录 …」串 SHALL 取 `foundation::layout::archi_models_rel_dir()`（原 `archi_api_rel_dir()` 已删；MUST NOT 取索引自身所在目录）；`IndexEntry.schema_rel` 仍是 repo 相对路径（现含 `models/<分层目录…>/`）；`$defs` 身份 / 提升原名 / `$ref` 顶层 / 禁按结构去重 / 透传条目纯 `$ref`；`schema.json` 六字段装配（`$schema` / `$id` / `title` / `$defs` / `properties` / `$comment`）；`INDEX.toml` 装配；`DEGRADED_KINDS`（四值封闭常量，与校验同处，MUST NOT 进 `common.json`）；`degraded_marks(schema) -> Vec<(String, &str)>`（全深度单点扫描）；`verify_defs` 同趟校验取值（非字符串亦拒，文案点名 pointer 并列四值）；`IndexEntry.degraded` 语义 = **标记出现次数**（不再是 `$defs` 条目数） |
| `crates/core/archi/src/api/schema_test.rs` | 词表语料 | 四值逐个通过；词表外值与非字符串值拒收（文案列四值）；`note` 不计入 |
| `crates/core/archi/src/api/extract/mod.rs` | 取数器分派 + **TS 导出闭包** + nullable 形状识别单点（本变更：仅模块 doc 方位串） | 模块 doc 的契约权威位置改指 `<archi_models_dir>/<分层目录…>/<叶段>.md`（doc-only，代码零改动；该串既非引号字面量、也不会被按符号 / 字面量扫描抓到）； 按语言分派到 `rust` / `ts`；产出候选 `{ symbol, kind, location, signature, visibility }` 与引用方（`used_by`，本期留白）栏；仅 bootstrap 使用，非权威；`NullableBreakdown { non_null: Option<&Value>, explicit_null: bool }` + `nullable_breakdown(schema: &Value) -> Option<NullableBreakdown>`（三分支识别唯一实现，沿用既有「取首个非空分支」语义），`schema_type` 改经它取非空分支、**对外结果逐值不变**（`non_null: None` 即纯 null 档 → `Optional(Unknown("null"))`），`explicit_null` 是渲染面 `\| null` 的唯一依据（MUST NOT 在 `emit` 侧第二次判 null）；函数**不收 `required`**——可选轴不属它，`schema_type` 签名不因本变更扩参；`ApiSymbol` 新增 `file: String`（定义文件，repo 相对 POSIX；进程内类型，不进 `dto` / 不进 specta）；`extract_element(root, elements, element, entry)`：Rust 分支 = `rust::extract_crate`（trait 声明 / supertrait / 默认方法的继承展开在收集后完成），TS 分支 = 入口派生闭包（递归 `surface` + visited(文件, type-only 模式, 名字集) + `scan::ts::TsResolver::resolve` + `scan::owner::OwnerIndex::owner_of` 的 owner 子树 + `(name, kind, owner)` 去重（face 取并集）+ `A as B` 改名（类名与成员 owner 同步）+ **继承链物化**（每个文件面沿 `extends` 链克隆祖先公共成员，`owner` = 派生名；同文件 / 具名 import / barrel / default import 四路解析；`implements` 不入；解析不到跳过；文件面按文件缓存））；`ApiSymbol` 带 `face`（Type / Value / Both）与 `owner`（声明容器）；type-only 透传做 face 交集，入口读不到 / 语言未知 ⇒ 空集；`extract(element, file, source)` 仍是**显式留白（D52）零产品调用者**，本变更 MUST NOT 接线；边界 doc 更正为「`extract` / `ts` / 归一纯函数零读盘；`extract_element`（与 `rust::extract_crate`）按入口读盘、零写盘、零 spawn」 |
| `crates/core/archi/src/api/extract/mod_test.rs` | 单点对拍语料 | 9 组样例**三轴分列**（可空轴六组：`Optional` ⟺ `\| null` ⟺ `Option<`；可选轴两组：`schema_type` 同值、TS `a`/`b?` 分形、Rust `String`/`Option<String>` 分形；纯 null 一组：`Optional(Unknown("null"))` / `null` / `serde_json::Value`）；`schema_type` 结果与改动前逐值相同；闭包语料（精确名单 / 通配等价 / 环与菱形 / owner 子树 / 别名改名 / 稳定性 / type-only 传播 / class 成员随别名 / 同名成员不同 owner 不合并）落在本文件 |
| `crates/core/archi/src/api/extract/rust.rs` | Rust 声明抽取 | `syn` 遍历 `pub struct` / `trait` / `enum` → `$defs`，`pub fn` → `x-function`；签名 AST 归一单行；`visibility` 四值（`pub mod` 链 / `pub(crate)` / 私有 `mod` 内的 `pub` / `#[cfg(test)]` 树）；`ApiSymbol.file` 填值为**当前模块文件**（贯穿 `walk_items` / `walk_modules`；内联 `mod` 与父同文件）；trait body 方法按 `owner = trait 名` 入表；trait impl 方法（不再限 `…Protocol`）按 `owner = self` 类型入表；收集后展开 supertrait 链（祖先方法克隆为派生 trait 成员）与本地 trait 默认方法（补到 impl 类型）；抽取面其余 / `visibility` 四值 / 签名归一 / `#[path]` 限根纪律逐字不变 |
| `crates/core/archi/src/api/extract/ts.rs` | TS 声明抽取 | `oxc` 遍历（导出形态与含义全按 AST 节点 / 枚举判定，零源码文本匹配）：`export function`（body 非空且非 `declare`）、`export const` 的箭头 / 函数表达式 → `Function`；`export type` / `interface` → `Type`，`class` / `enum` → `Both`，调用初始化式 const → `Value` 面；class 声明与 class 表达式抽公共成员（实例 / 静态方法、构造器映射 `new`、字段的函数初始化式；private / protected / `#name` / getter / setter / computed / 无 body 签名排除），成员带 `owner = 类名`；interface 抽方法签名与内联函数类型属性签名（成员 `owner = interface 名`；getter / setter / computed / 数据属性 / 索引签名排除）；顶层 import 绑定与 class / interface 声明（含未导出、`export default`、`const X = class …`）登记为继承元数据；`memo(...)` 等调用初始化式为组件值面（不冒充类型），对象字面量与 `new Proxy(...)` 排除；`unused` 的降级接口 `apply_knip_report` 已实现但**本期未接线**（生产面不产出 `Unused`，见待决 5 / 12），接线是独立变更；`extract_file(file, source)` 签名不变（`= extract_surface(..).symbols`）；`extract_surface(file, source) -> ExportSurface { symbols, named: Vec<NamedExport{local, exported, specifier, type_only}>, star: Vec<StarExport{specifier, type_only}>, declarations: Vec<TypeDecl{name, line, is_interface, ancestors, members, type_only}>, imports: BTreeMap<String, ImportBinding{imported, namespace, specifier}>, default_declaration: Option<String> }`（纯读源文本 + AST；后三面只供继承解析，不产 API 符号）；无 `from` 具名导出按名字取回本文件顶层声明（未导出声明经元数据遍索引；class / interface 成员随别名改名；import 绑定转指向来源的具名透传），`export type` / `{ type A }` 收窄面；`exported_item(statement) -> ExportedItem` 四态单点（`Declaration` / `Local` / `Named` / `Star` / `None`），`match statement` 恰 1 处；`Statement::` 合计 13 条（分派四臂 + 元数据遍）；每符号填 `file` |
| `crates/core/archi/src/api/extract/{ts_test,rust_test}.rs` | 源码自证 | `ts_test` 的闸 1（签名逐字）与闸 3（透传零符号）**保留不改**，闸 2 改为「`match statement` 恰 1 处 + 臂集合四值 + `Statement::` 13 条」，并新增箭头函数 / class 成员 / interface 成员 / 继承元数据 / type-only / `extract_surface` 多面断言与无 `from` 具名导出取回 / import 绑定转透传用例；`rust_test` 补「子模块 / 内联 `mod` 的 `file`」与 trait 声明 / supertrait / 默认方法 / 继承同名优先 / `cfg(test)` 逐方法 TestOnly 用例 |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染 | `struct` / `trait` / `enum` / newtype / 自动构造器 / 透传 `pub use`；头注释含工具版本与 `common.json` 摘要；纯函数出字符串；`value_type` 同样前置 nullable 分支（与 `schema_type` 同序，可空 → `Option<T>`）；`struct_block` 的可选包装经单点幂等函数 `optional_of`（已 `Option<…>` 即不二次包），`Option<Option<` 零产出 |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染 | `interface` / `as const` + `type` / 别名 / 透传 `export { } from`；ambient-free（MUST NOT 用 `.d.ts`）；头注释同上；`value_type` 在 `$ref` / 映射规则之后、nullable 之前处理值位 `oneOf` / `anyOf`（经 `union_choices` 与 `union_member` 展开 union，与条目层同源），其后处理 nullable（与 `schema_type` 同序）：可空 → `T \| null`（唯一产出点）、`array` 元素位可空 → `(T \| null)[]`、纯 null 形态 → `null`；`interface_block` 对非 `required` 字段只出 `{field}?:`，零 `\| null` 拼接；零标识符判据 |
| `crates/core/archi/src/api/emit/ts_test.rs` / `rust_test.rs` | 渲染语料 | `a: string` / `b?: string` / `c?: string \| null` 三态；纯 null 档 TS `null` / Rust `serde_json::Value`（不变）；`(T \| null)[]` 括号；`Option<Option<` 零命中；演练草案 fixture（D.1 改写为词表形态）金样零 `unknown` 泄漏 |
| `crates/core/archi/src/scan/ts.rs`（与 `scan/owner.rs` 的 `owner_of`） | 被复用的既有单点 | **本变更零改动**：`TsResolver::resolve(&mut self, …)`（只读缓存、无 `unresolved` 副作用）与 `OwnerIndex::owner_of`（三候选并集、最长前缀、`Ambiguous` 不任选）原样复用；`api → scan` 的内部依赖新增一条（与 `api/diff.rs` 的 `walk_source_files`、`api/paths.rs` 的 `is_source_file` 同族） |
| `crates/core/archi/src/scan/owner.rs` | 生成物归属（判据修正） | 剥离候选集由「双形态」扩为**三候选**：整组剥离 `<name>.i.<ext> → <name>` ∪ 替换扩展名 `<stem>.i.<ext> → <stem>.<ext>` ∪ **主干对齐**（`<name>` 与文件型 `path` 的去扩展名形态全等）；`owner_of` 对每候选各跑一遍最长前缀、按 `(fqn, 前缀长度)` 合并去重后定档（同长仍 `Ambiguous`），**MUST NOT 候选短路**；`normalize` / `prefix_matches` / `OwnerIndex::build` 语义逐字不变；非 `.i.<ext>` 路径归属零变化 |
| `crates/core/archi/src/scan/owner_test.rs` | 归属语料 | 三候选各正例（`crates/infra/archi/src/lib.i.rs` / `views/welcome-view.i.ts` / `components/agent/index.i.ts` / `src/dir.ts` 根对 `src/dir.i.ts`）；`src/a.ts` 与 `src/a.tsx` 同场 ⇒ `Ambiguous`；白名单外四条反例与 `src/dir.i.ts` 并集定档用例保持绿 |
| `crates/core/archi/src/scan/mod.rs` | 扫描编排（零判据改动） | `walk_source_files` / `is_source_file` 提为 `pub(crate)` 供文件树复用；`scan()` 的枚举 / 排除 / 归属 / 抽取 / 聚合六段语义逐字不变（`owner_of` 的调用点两处——源文件归属与目标归属——自动获得并集判据） |
| `crates/core/archi/src/tree.rs`（新增，见 `desktop-archi-file-tree`） | 文件树投影 | 归属与剥离一律经 `OwnerIndex`；本能力只要求「生成物按并集判据归属，树侧零第二份实现」 |
| `foundation::layout::archi_models_dir` / `archi_models_rel_dir`（消费者扩容，见 workspace-layout-resolution） | 契约资产目录派生 | 契约资产目录 == `archi_models_dir(root)`（同值、零新增函数——MUST NOT 新造 `archi_contract_dir` 一类别名）；函数体与返回值逐字不变 |
| `foundation::layout::archi_graph_dir` / `archi_graph_rel_dir`（新增，见 workspace-layout-resolution） | 契约索引派生 | `archi_graph_dir(root) -> PathBuf` = `<archi_dir>/graph`；`archi_graph_rel_dir() -> String` = `<archi_rel_dir>/graph`；全从既有派生族派生，纯推导零 IO；`API_DIR_NAME` / `archi_api_dir` / `archi_api_rel_dir` 已删 |
| `crates/infra/archi/src/lib.rs` + `src/lib.i.rs` | 入口编排与生成物（落点迁移样本） | 入口行 `#[path = "lib.i.rs"] mod _api; pub use _api::*;`（值 = 入口同级文件名，零 `../`）；生成物在入口同级、内容逐字不变；旧 `crates/infra/archi.i.rs` 已删（否则 `api:check` 的 `orphaned` 非空） |
| `crates/tools/archi-api-gen/src/main.rs`（新，见 desktop-crate-layout） | 唯一写盘面 | CLI 三子命令 `generate` / `--check` / `bootstrap`；`--check` 零写入、有差异即非零退出并列文件；目录创建经 layout 派生 |
| `packages/desktop/package.json`（脚本面） | 生成与门禁驱动 | `api:export`（写盘）/ `api:check`（`--check` 零写入 + 工具内比对）；`check` 由三段扩为四段（`server:check && bindings:export && api:check && client:check`——第二段是 `bindings:export`，生成物零 diff 守卫已退役），`bindings:export` 与 `client:check` 两段原文不变，`server:check` 的 fmt 段为 `cargo fmt --all --check`（clippy 段逐字不变）；`version` 相对落地时 `HEAD` 现值 +1 patch（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |
| `packages/desktop/knip.json` | 生成物可见性边界 | `ignore` 增 `src/**/*.i.ts`；`ignoreExportsUsedInFile` / `ignoreDependencies` 零新增 |
| `packages/desktop/src/types/generated/bindings.ts` + `bindings.zod.ts` | IPC 类型再生成 | 含 `ApiStatus` / `ArchiApiRef` / `ArchiApiFindingKind` / `ArchiApiFinding` / 报告 `apiFindings`；再生成后入库、过期由提交前人工核对（零 diff 守卫已退役） |
| `.dev-team/architecture/models/<分层目录…>/**`（契约资产新落点） | 契约与生成物资产 | `<分层目录…>/<叶段>.md`（唯一手写）+ `<分层目录…>/<叶段>.schema.json`（生成，与 md 同目录）；由 `git mv` 自 `<archi_dir>/api/<分层目录…>/**` 搬入，内容逐字不变；两者入库、进零 diff 门 |
| `.dev-team/architecture/graph/INDEX.toml`（契约索引新落点） | 契约索引 | 由 `git mv` 自 `<archi_dir>/api/INDEX.toml` 搬入后由 `api:export` 重生成；差异恰为说明段目录串（`<archi_models_rel_dir>`）与已声明元素的 `schema` 列（repo 相对路径含 `models/<分层目录…>/`）两行，其余条目逐字不变 |
| `.dev-team/architecture/api/**` | **删除** | `api` 段退役，迁移后该目录不存在；孤儿枚举严格两处派生（`<archi_models_dir>/**` + `<archi_graph_dir>/INDEX.toml`），故 `api/` 残留对 `api:check` 不可见——缺席由 `git mv`（同提交）+ 目录树读数守，MUST NOT 写成「`api:check` 报应删未删」 |
| `AGENT.md` + `CLAUDE.md`（仓库根文档，见「仓库根文档的契约纪律节」） | agent 侧操作纪律入口（本变更：第 ① / ② / ⑤ 条目录串换段） | 第 ① 条手写真相 `<archi_models_dir>/<分层目录…>/<叶段>.md`、第 ② 条 `INDEX.toml` 方位 `<archi_graph_dir>`（原写「契约目录根」，`grep 'architecture/api'` 抓不到它）、第 ⑤ 条索引串 `<archi_graph_dir>/INDEX.toml`；`## 模块 API 契约` 节恰 5 条要点（手写真相位置与三类 fence / 四类生成物勿手改 / 两脚本与 `check` 链段序 / `api = none` 留白 / 入口文档承诺已成立元素的判据进 `status`、其中 `error` 档进 `passed`）；第②条 = 「实现入口同级」+ `<入口主干>.i.rs` / `<入口主干>.i.ts`（与「生成物落点与入口查找」同口径），条目数恒 5、其余四条要点逐字不动；MUST NOT 复制契约正文、判据长表或 fence 示例；零 `entry` 字段说明（字段知识归 `desktop-archi-agent` 的知识文本）；节内零 `openspec/specs/**` 路径；两文件该节正文逐字相同（同源纪律） |

### API: 生成物驱动面（零命令形态变化，实现落点变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` | 零改动 | `api:export` / `api:check` / `check` 三条命令串逐字不变；`version` 相对 `HEAD` +1 patch |
| `crates/core/archi/src/api/**` | 追加 | 渲染 / 比对纯函数（`workspace_render` / `compare`）为四条消费路径的共同实现；契约格式与判据面零改动 |
| `crates/infra/archi/src/api_artifacts.rs` | 新增 | 写盘单点（`write_artifacts`）；CLI 与 IPC 共用 |

### API: 取数器内部面（无对外 CLI / IPC 变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `api::extract::extract_element` | 改（签名 + TS 语义） | `(root, elements, element, entry)`；TS 分支由单文件扩为入口导出闭包；Rust 分支逐字不变 |
| `api::extract::ts::extract_surface` | 新增 | 声明 + 具名名单 + 通配名单三面；`extract_file` 委托它取声明面 |
| `api::extract::ts::extract_file` | 零变化 | 签名 `(file: &str, source: &str) -> Vec<ApiSymbol>` 与产出语义逐字不变（闸 1 / 闸 3 的判红面） |
| `api::extract::ApiSymbol` | 改 | 增 `file: String`；`PartialEq` / 字段序外延，既有构造点与夹具同批补值 |
| `api::bootstrap` | 零签名变化 | `bootstrap(root, element) -> Result<String, ApiError>` 不变；内部注记改按 `symbol.file` 输出 |
| `paths::ts_import_specifier` | 零变化 | 本变更未接线（`.i.ts` 零实例）；接线归后续 change |

### Component: 仓库根文档

| 项 | 变化 | 描述 |
|---|---|---|
| `AGENT.md` / `CLAUDE.md` | 改 | `## 模块 API 契约` 节第 ⑤ 条为纳管口径（入口文档承诺已成立元素的判据进 `status`、其中 `error` 档进 `passed`）；本变更再同步第 ① / ② / ⑤ 条的目录串（手写真相 `<archi_models_dir>/<分层目录…>/<叶段>.md`、索引方位 `<archi_graph_dir>`、索引串 `<archi_graph_dir>/INDEX.toml`），第 ③ / ④ 条零改动，条目数仍 5；两份副本该节正文逐字相同；第 ① 条另补一句「散文不复述名字清单（唯一持有者是 fence）」——要点数仍 5、其余四条逐字不动 |

### 模块增量：入口文档语义定位换面（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `crates/core/archi/src/api/paths.rs` | 落点派生 | `directory(root)` == `archi_models_dir(root)`、`contract_path` == `<models>/<分层目录…>/<叶段>.md`、`schema_path` == 同目录 `<叶段>.schema.json`、`index_path` 逐字不变；**载体派生单点**：declared → `contract_path`、none → `doc` 归一后 join root（形态校验复用 `normalize_root` + `is_repo_relative`，后者提 `pub(crate)`）；MUST NOT 出现第二份路径归一实现（`docs::normalize_rel` 已随 `docs.rs` 删除） |
| `crates/core/archi/src/api/mod.rs::enabled` | 启用判据（**收紧**） | `enabled(root, elements)` = 任一 `path` 非空元素的载体在盘且 `DocFact::Present { has_api_fence: true }`；MUST NOT 退化为「递归任意 `*.md`」；命令层 MUST NOT 另判一套 |
| `crates/core/archi/src/api/mod.rs::load_contracts` | 契约装载（输入源零改动） | 只认 `contract_path` 派生落点（`doc` 不参与装载）；`ApiSnapshot` 增 `doc_facts`（`Absent` / `Missing` / `Present { has_api_fence }`），每份 doc 只读一次即弃 |
| `crates/core/archi/src/api/contract.rs` | 契约解析 | 五类位置语义、双向 gate、`$defs` 规则、落点闸逐字不变；仅 `FENCE_OP` / `FENCE_TYPES` 提 `pub(crate)` 供启用判据与 `apiDocMissing` 复用 |
| `crates/core/archi/src/api/{schema,render,emit,extract,diff}.rs` | 生成与取数 | 逐字不变（`doc` 不是生成物；`.i.*` 落点仍是入口的函数） |
| `crates/core/archi/src/dto.rs::ArchiApiRef` | 契约状态投影 | 四字段（`status` / `contractPath` / `schemaPath` / `generatedPath`）零改动；`declared` 元素的 `contractPath` 同时是它的**入口文档**路径（前端据此渲「契约」行，不得再渲第二条入口文档） |
| `.dev-team/architecture/models/**`（仓内资产） | 试点契约 | `.dev-team/architecture/models/Infra/Backend.Infra.ArchiRuntime.md` 与 `.schema.json` 逐字不变（它是启用判据的唯一在案证据） |

### 模块增量：装载期名字清单闸（archi-doc-api-surface-unification）

主基线既有行逐字沿用；本增量只增第四条 gate 的实现面，资产形态 / 目录布局 / schema / 索引 / `.i.*` 派生与判据词汇面零改动：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `crates/core/archi/src/api/contract.rs` | 契约解析 + **装载期闸群收口** | 五类位置语义、`### <op-id>` 分段、三类 fence 提取、构造器声明检测逐字不变；`verify` 在既有三闸（op/heading ≡ fence 归属、`api-types` ⊆ `$defs`、`api-reexport` ≡ 散文列表）+ 闸一（七族名字）+ 落点闸 + 自洽闸之后**追加第四条闸**（散文表格名字 ∩ 契约名字集 = ∅，前置为 `ops`/`types`/`reexports` 任一非空）；错误一律 `ApiError::Contract`、带文件与点名项；模块头注释的「三条双向 gate」表述 SHALL 同步为四条 |
| `crates/core/archi/src/api/contract_test.rs` | 装载期闸语料 | 既有闸语料逐字不变；新增抽取面正反例与第四条闸正反例（含留白豁免与「补契约即转红」两态）；新用例 MUST 落在本文件内，MUST NOT 新增 `api/**` sidecar 文件（计数断言恰 13 份） |

#### Function: 契约装载期抽取面（`crates/core/archi/src/api/contract.rs`，零新增公开出口）

| 函数 | 变化 | 语义 |
|---|---|---|
| `collect_surface_table(sections: &[ContractSection]) -> Vec<String>` | 新增（私有） | 扫 `## <中文二标题>` 段正文的表格行：去前导空白后以 `|` 起手 → 按 `|` 切首列 → 去空白后要求整体被一对反引号包裹且内容是 `is_identifier` ⇒ 计入；去重保序。fence 内容不在 `section.body` 内（解析期状态机保证），列表项与裸正文零抽取 |
| `verify(contract: &Contract, schema: &Value) -> Result<(), ApiError>` | 改（签名零变化） | 追加第四条闸：前置 `ops` / `types` / `reexports` 任一非空；断言抽取集 ∩（op id ∪ `api-types` 键 ∪ `api-reexport` 键）= ∅；非空即 `ApiError::Contract`，点名文件 + 交集名字 + 出路句（名字归 fence、散文只留语义）。既有各项（三闸 + 闸一 + 落点闸 + 自洽闸）逐字不变 |

- **零变化面（同批断言，不是省略）**：`api::load_contracts` / `api::enabled` / `api::check` / `api::bootstrap` / `api::render_all` / `api::api_ref` 签名与语义逐字不变（第四条闸经既有 `contract::verify` 调用点自动生效）；`Contract` / `ApiSnapshot` / `ArchiApiFinding` / `ArchiDriftReport` 零字段新增、零新 finding kind、`REPORT_VERSION = 3` 不变；IPC 命令面 / DTO / `src/types/generated/**` 零改动（`bindings:export` 幂等、`client:check` 零 diff）；`crates/tools/archi-api-gen` 与 `packages/desktop/package.json` 三条命令串零改动（闸只作用于装载期，不参与渲染 ⇒ `.schema.json` / `INDEX.toml` / `.i.rs` / `.i.ts` 逐字节零 diff）；`views/architecture/components/dashboard/contract-panel.tsx` / `model-info.tsx` 零改动（无 `kind` / `category` 增删）。

### 模块增量：入口面读数与生成物中继元素（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/paths.rs` | 入口解析与落点派生（零改动） | `entry_state` 三态链、四条判据、`generated_path` 与 `ts_import_specifier` 逐字不变（新元素只走既有 ③ / ④ 分支） |
| `crates/core/archi/src/api/check.rs` | 入口判据（零改动） | `api = none` 退出 `apiEntryMissing` 的语义不变；`Absent` 只在 `api = declared` 时产条目 |
| `crates/core/archi/src/dto.rs`（`resolved_entry` 投影） | 入口读数（零改动） | `archi_module` 的 `resolvedEntry` 对 `Absent` 给 `via = null` + `problem` 文案；新元素因此可被 `archi_module` 直接判出「无入口」 |
| `.dev-team/architecture/graph/model/06-frontend.toml` | 数据面（见 `repo-archi-model`） | 新元素 `api = none` / 无 `entry` / `path` = 生成目录；不为其造 `index.ts`、不为其补 `entry` 行 |
| 本能力实测段（spec 面） | 改 | 入口面读数 44 / 0 / 0 → **46 / 45 / 1 / 0**，并把「`Absent` 一例为何不是债」写实 |

### Function: `crates/core/archi/src/api/paths.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `entry_state` | 零改动 | 三态链与四条判据逐字不变；新元素落 `Absent`（目录型根、默认候选全不落盘） |
| `generated_path` / `ts_import_specifier` | 零改动 | 落点派生与 TS 侧规则不变；`Absent` 不产生成物路径 |
| `carrier_path`（入口文档载体） | 零改动 | `api = none` 取 `doc`（新元素未声明 ⇒ `docMissing`），`declared` 取派生契约路径 |

### API: `archi_module.resolvedEntry`

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiModuleDetail.resolvedEntry` | 字段级（零改动） | 新元素呈 `path = null` + `via = null` + `problem`（「无可用入口」）；`archiEntryMissing` 不因它产出（`api = none` 退出入口判据） |

### 模块增量：契约起草引导与描述补位（archi-contract-authoring-guidance）

主基线既有行逐字沿用；本变更只把草稿形态由四段扩为六段骨架 + 尾部惰性作者注（契约资产形态、三类 fence 与装载期闸群、生成物派生与零 diff 门、取数面与判据、入口查找逐字不变），受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/mod.rs`（`bootstrap_text`） | 草稿骨架单点（本变更改形态） | 出 H1 + 六段（`## 边界` / `## 承载理由` 追加在 `## 类型` 之后）+ 末尾 `text` fence 作者注；两段占位句含 CJK；`bootstrap(root, element) -> Result<String, ApiError>` 签名、错误文案与「零写盘、只回 stdout 语义」逐字不变；`bootstrap_text(fqn, symbols)` 形参不变（`entry` 仍不进注记面） |
| `crates/core/archi/src/api/mod_test.rs` | 草稿断言面 | `bootstrap草稿形态` 扩到六段；新增「六段 + 过 `parse` 零错误 + `sections == 6` + `reexport_prose` 空 + 六段 body 零说明正文」；新增「无符号元素仍六段」；既有 `bootstrap_text` 签名断言与注记行用例保留 |
| `crates/core/archi/src/api/contract.rs` | 解析器（零改动） | 三类 `api-*` fence 归集、其余 fence `continue`、`collect_reexport_prose` / `collect_surface_table` 两个抽取面、装载期闸群（三条双向 gate + 闸一 + 落点闸 + 自洽闸 + 第四条闸）逐字不动——本变更只依赖它们，MUST NOT 增加「说明块」识别、段名白名单或第五类 fence |
| `crates/tools/archi-api-gen/src/main.rs` | CLI 出口（零改动） | `bootstrap <元素>` 仍直出 `api::bootstrap` 的同一份文本到 stdout、零写盘；`generate` / `--check` 两子命令与前两者共用的路径派生零改动 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | 工具出口（零改动） | `bootstrap` 分支仍回 `{ draft }`（同一份文本），过 `cap_result` 单点截断 |

### Function: `crates/core/archi/src/api/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `bootstrap_text(fqn, symbols) -> String` | 改（私有，签名零变化） | 追加 `## 边界` / `## 承载理由` 两段占位与末尾 `text` fenced 块作者注；既有 H1 / 职能 / 不变量 / 操作 / 类型五处文本逐字保留；作者注为静态文本（零占位符、零变量插值） |
| `bootstrap(root, element) -> Result<String, ApiError>` | 零改动 | 入口解析与错误面（`Element` / 无入口 / 符号抽取失败）逐字不变；仍零写盘 |

### API / CLI: 出口形状（零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_api(action = "bootstrap")` 响应 | 形状零变化 | 仍 `{ draft: string }`；仅 `draft` 内容按新形态，`cap_result` 单点截断不变 |
| `archi-api-gen bootstrap` | 形状零变化 | 仍 stdout 单段文本、退出码零变化 |
| DTO / IPC / 生成物 | 零改动 | `Contract` / `ApiSnapshot` / `ArchiApiFinding` / `ArchiApiCheck` 零字段新增；`.schema.json` / `INDEX.toml` / `.i.rs` / `.i.ts` 逐字节零 diff；`bindings:export` 零差异 |

- **零变化面（同批断言，不是省略）**：`api::load_contracts` / `api::enabled` / `api::check` / `api::artifact_check` / `api::findings` / `api::render_all` / `api::api_ref` 签名与语义逐字不变；十三条 finding 判据词汇与 `REPORT_VERSION` 不变；存量的 10 份契约资产与 `.dev-team/architecture/graph/model/*.toml` 零改动（不回填作者注、不新增元素 / 关系）。

### 模块增量：接口手写真相与写闸（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/mod.rs` | 契约面装配与出口 | `load_contracts` **只读 schema**（经 `validate_schema` 装配 `Contract`；schema 不在盘 ⇒ 跳过；坏 schema ⇒ `ApiError` 停摆）；`enabled(root, elements)` = 任一 `path` 非空 ∧ `api = declared` 元素 schema 在盘；`gating_findings` = `declared` ∧ schema 在盘；`ref_projection` 三路径**各自独立**（`contractPath` = doc 路径，在盘才出串）+ `status` 改判 schema 在盘；`bootstrap(root, element) -> Result<BootstrapDrafts, ApiError>`（两段文本）；`render_all` 只产 `INDEX.toml` / `.i.rs` / `.i.ts` |
| `crates/core/archi/src/api/contract.rs` | `Contract` 投影 + 复用三闸（**md 解析器退役**） | `parse` / `finish_section` / `parse_object*` / `string_end` / `decode_key` / `file_title` / `collect_reexport_prose` / `collect_surface_table` / `is_cjk` / `info_tokens` / `duplicate_key_error` 全删（约 600 行）；保留 `Contract` / `ContractOp` / `ContractType` + 新增 `Contract::from_schema`（解包 `x-function`、丢弃 `description`、`line = 0`）；保留 `duplicate_keys`（供写闸文本层）、`verify`（七族名字 / 落点 / `required ⊆ properties`，入参改判 schema 值）、`is_constructor`；`reexport_prose` / `sections` 字段删除；`FENCE_OP` / `FENCE_TYPES` 删除 |
| `crates/core/archi/src/api/schema.rs` | 接口校验单点 + 索引装配 | `build_schema` 退役；`verify_defs` 零改造保留；新增 `verify_identity` / `verify_keyspace` / `verify_shape` / `verify_mirror` / `verify_ref_prefix` / `verify_top_level_keys`；唯一公开入口 `validate_schema(fqn, text) -> Result<Contract, ApiError>`（九道闸一趟）；`build_index` 的 `present` 改判 schema 在盘、头注释改写「手写 / 生成分界 + review 口径反转」；`DEGRADED_KINDS` 与 `degraded_marks` 逐字不变 |
| `crates/core/archi/src/api/paths.rs` | 落点派生 | `carrier_path` / `doc_path` **退役**（资产① 落点恒为派生 `<叶段>.md`；`doc` 退出派生面）；`contract_path` / `schema_path` / `index_path` / `entry_state` / `ref_relative` / `generated_path` 逐字不变 |
| `crates/core/archi/src/api/diff.rs` | 三类差异比对 + 孤儿扫描 | `api_dir_artifacts` 收面**只留** `<archi_graph_dir>/INDEX.toml`（`*.schema.json` 退出枚举）；`orphaned` / `mismatched` / `missing` 三列语义不变 |
| `crates/core/archi/src/api/check.rs` | 十判据单点求值 | `none` 支 2 步（`apiUnexpected` → `docMissing`）、`declared` 支 4 步（`docMissing` → `apiEntryMissing` → `apiMissing` → 一致性；③ 判派生 md，schema 不在盘 ⇒ ⑤⑥ 零对象、不产判据）；`doc_facts` 收成 `doc_present: bool`；删 `apiReexportDrift` / `apiDocMissing` / `docNotFound` 三支与 `FENCE_*` 依赖 |
| `crates/core/archi/src/drift/report.rs` | 判据词汇 | `ArchiApiFindingKind` **十值**（`ALL: [Self; 10]`）；`severity` 的 `error` 恰 `apiMissing` / `apiSignatureMismatch`；`category` 七值（`doc` 只剩 `docMissing`） |
| `crates/core/archi/src/api/emit/**` / `extract/**` | 渲染面 / 取数面 | **逐字不变**（输入 `Contract` 形状不变 ⇒ `.i.rs` / `.i.ts` 逐字节不变的机械前提） |
| `crates/tools/archi-api-gen/src/main.rs` | 唯一 CLI 出口 | `generate` 写三类生成物、`--check` 零写入、`bootstrap` 打印 `{ schema, doc }` 单行 JSON；子命令面与退出码语义不变 |
| `.dev-team/architecture/models/**` | 资产面（**零正文改动**） | 11 份 `.md`（文档）+ 11 份 `.schema.json`（接口）原样；schema 由生成物转为手写真相但内容零改；`$comment` 旧文案留清理轮 |
| `AGENT.md` + `CLAUDE.md` | 仓库根纪律入口 | 「模块 API 契约」节恰 5 条要点重写（三资产分工 / 三类生成物 / 两脚本段序 / 留白 = 空 schema / 纳管口径）；两份节内正文逐字相同；零判据长表、零 fence 示例、零 `openspec/specs/` 路径 |

### Function: `crates/core/archi/src/api/schema.rs`

| 函数 | 变化 | 语义 |
|---|---|---|
| `validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` | 新增（唯一公开入口） | 九道闸一趟走完并产出 `Contract`；`write` / `edit` 与 `load_contracts` 共用（只差错误映射） |
| `verify_identity(fqn, value)` | 新增 | `$id` / `title` / 落点（分层目录段 + 叶段主干）三者与 FQN 逐字一致 |
| `verify_shape(value)` | 新增 | `properties.<k>` 二选一形态（`x-function` / `$ref` 且目标在 `$defs`） |
| `verify_mirror(value)` | 新增 | `$defs` 每键在 `properties` 有指向自己的 `$ref` |
| `verify_ref_prefix(fqn, value)` | 新增 | 跨元素 `$ref` 前缀逐字等于 `ref_relative(from, to)` |
| `verify_top_level_keys(value)` | 新增 | 顶层键封闭六项；`$id` / `title` / `$defs` / `properties` 必在场 |
| `build_schema` | **删除** | 真相方向倒置后无产物 |
| `verify_defs` / `degraded_marks` / `build_index` | 保留（`build_index` 改 `present` 与头注释） | 逐字沿用 |

### API: 生成物驱动面（三条命令串零变化，产物集少一类）

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` | 零改动 | `api:export` / `api:check` / `check` 三条命令串逐字不变；`version` 相对 `HEAD` +1 patch |
| `crates/core/archi/src/api/{render,artifact_check}` | 零改动 | `workspace_render` / `artifact_check` 的签名与装配不变（应生成集内部由 `render_all` 收窄） |

### 模块增量：构造入口与静态方法（archi-api-constructor-static-members）

主基线既有行逐字沿用；本变更受影响模块如下：

### Function: `crates/core/archi/src/api/schema.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `verify_defs` | 改 | `x-class` 分支按固定判序：`type != "object"` ⇒ `ApiError`（缺骨架，出路补 `"type": "object"`）/ 含 `additionalProperties`（含布尔形态）⇒ `ApiError`（两条出路）/ `required` 列方法 ⇒ `ApiError`（只列数据字段）/ `x-constructor` 的 `returns` / `async` 形态 ⇒ `ApiError` / 新键落点（非 `x-class` 条目上出现即错）；`required` 与「`properties` 全为方法」两条不再判（字段合法）；其余五条 `$defs` 规则与 `degraded` 词表校验零改动 |
| `verify_top_level_keys` | 改（文案） | 「`x-` 面只有 `x-function` / `x-class` / `x-common` 三项」→ **五项**（逐名）；顶层封闭六项与四键必在场逐字不变 |
| `validate_schema` | 零签名变化 | 九道闸的**条数**不变（新规则落 ⑨）；闸序（①–⑧）逐字不变 |
| `DEGRADED_KINDS` / `degraded_marks` / `build_index` | 零改动 | 降级词表、全深度扫描、索引装配与 `INDEX.toml` 口径逐字不变 |

### Function: `crates/core/archi/src/api/contract.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `verify_x_function_positions` | 改 | 落点由**二处扩为四处**：`$defs.<T>.x-constructor.x-function` 与 `$defs.<T>.x-static.<名>.x-function` 合法（仅当该条目 `x-class: true`，否则仍 `ApiError`）；`x-function` 自身子树与 `items` / `additionalProperties` 等位置仍非法；错误文案的「二处」→「四处」 |
| `verify` | 改 | 名字趟把 `x-static` 的键并入「方法名」族（族别数仍七）；增两条预留名判据（`x-class` 条目的 `properties` 键非 `new`、`x-static` 名与该条目 `properties` 键不重名），均为文件级自洽事实、零跨元素 |
| `is_constructor` / `CONSTRUCTOR_NAMES` / `CONSTRUCTOR_PREFIXES` | 零改动 | 封闭六值 + 两族前缀逐字不变（类型级构造改走 `x-constructor`，不改这张表） |

### Function: `crates/core/archi/src/api/emit/rust.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `trait_block` | 改 | `x-class` 条目的 trait body 按 `properties` 迭代序渲染：`x-function` 成员出方法签名，数据字段出 `fn <名>(&self) -> T;`（非 `required` 包 `Option<T>`，名字经 `field_ident`）；随后 `x-constructor`（`fn new(params) -> Self;`）与 `x-static`（`fn <名>(params) -> R;`），签名尾段复用 `method_signature`；零第二份签名拼装 |
| `is_zero_field_object` | 改 | 判据增 `x-class != true`（自动零参 `new()` 与见证行只对纯数据产出）；唯一消费点是 `render_scope` 的 `constructible` 收集（`:73`），函数是否改名属实现自由 |
| `render_scope` 的见证段 | 零改动 | 不为 trait 产 `const _: fn(…) -> super::<T>` 见证行（trait 不是类型本体）；模块 op 见证逐字不变 |

### Function: `crates/core/archi/src/api/emit/ts.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `interface_block` / 类型段 | 改 | `x-class` 条目的数据字段沿用既有 `export interface` 字段路径（`required` → `{field}: T`，否则 `{field}?: T`；本变更由写闸放开、渲染路径不变）；在 `export interface T { … }` 之后追加同名值声明 `export declare const T: { … };`（`new (params): T` + 每个 `x-static` 一条 `<名> (params): R`，声明序）；`x-constructor` / `x-static` **皆无时零值声明**；object 条目零值声明（形状与今天逐字节相同） |

### Function: `crates/core/archi/src/api/check.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `constructor_declared` | 改（文案 / 口径） | 只判**模块级** `properties` 的构造器名；文案指向 `$defs.<T>.x-constructor` 作为类型级构造的正规形态；判据词汇、求值序、`category_of` 零改动 |
| `is_constructor` 的双向用法 | 零改动 | `declared_ops` 与生成器的构造器过滤逐字不变 |

### API / CLI: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `api/mod.rs::def_shape` / `categories_of` | 零改动 | 判序不变（`x-class` 先于 `scalar` / `object`）⇒ `INDEX.toml` 的 `categories` 仍记 `class`，`types` / `ops` / `degraded` 三计数不变 |
| `api/emit/mod.rs`（`render_target` / `warn_missing_x_class` / `local_defs` / `reexport_defs`） | 零改动 | 条目分类与「全为函数却未标 `x-class`」的警告面逐字不变 |
| `api/extract/**` / `api/paths.rs` / `api/diff.rs` / `api/render.rs` | 零改动 | 取数面、路径面、差异面与本变更零交集 |
| DTO / IPC / 前端生成物 / `crates/tools/archi-api-gen` / `package.json` 三条命令串 | 零改动 | 零字段新增、零命令变化、零新判据值；`api:export` 重生成后 `INDEX.toml` / `.i.rs` / `.i.ts` 在案 11 份逐字节不变 |
| `.dev-team/architecture/**` | 零改动 | 零数据变化（`modelHash` 与前后两次 `archi_graph` 读数逐字相同；具体数值由工具现算，本 spec 不冻结） |

### 模块增量：生成物驱动面由四改五（archi-generator-access-gap）

主基线既有行逐字沿用；本变更受影响模块如下：

#### API: 生成物驱动面

| 项 | 变化 | 描述 |
|---|---|---|
| IPC `archi_api_generate` | 零改动 | 签名与 `ArchiApiWriteOutcome` 出参逐字不变 |
| CLI `archi-api-gen` | 零改动 | `export` / `check` 两子命令逐字不变 |
| agent 工具 `archi_generate` | 新增驱动面 | 经 `core/archi::ArtifactWriter` 端口委托 `write_artifacts`；响应在工具层拼 `{ written, unchanged, conflicts }`，**不进 DTO / bindings** |

#### Component: 数据与门禁

| 项 | 描述 |
|---|---|
| `.dev-team/architecture/graph/INDEX.toml` 与 `.i.*` | 生成规则、落点、孤儿口径、零 diff 门逐字不变；本变更零生成物字节变化 |
| `api:check` 四段链 | 段序与命令形态逐字不变 |

### 模块增量：类型出生与属性下沉（archi-api-contract-vocabulary-limits）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/emit/mod.rs` | 语言分派 + 渲染入参装配 | `render_target(target, contract, schema, meta, defs)` 增一份「FQN → `$defs`」解析表入参（跨元素 `$ref` 的 facet 递归唯一读面；数据来自 `ApiSnapshot.schemas`，**零新增读盘**）；`local_defs` / `reexport_defs` / `notice_lines` / `warn_missing_x_class` / `reject_generics` 逐字不变 |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染 | 新增：`///` 三处注释（经 `rust_comment_text` 单点转义）、facet 推导（std 面 + wire 面，最小不动点 + 环容忍）、derive 行与容器 serde 属性、`#[default]`、字段本地名派生与 `r#`、值域宽度。改：`variants_block` 增 `const` 分支（unit variant + 变体 `///`）。删：`enum_block`。零改动：`op_witness` / `param_list` / `method_signature` / `function_pointer` / `optional_of` / `is_zero_field_object`（`owner` 见证形态 MUST NOT 在本变更改） |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染 | 改：`oneOf` / `anyOf` 的 `const` 分支产出标量字面量并与其余分支拼 union（`ts_string_literal` 转义）。删：`enum_block`。零新增：注释面与值声明面（逐值 / 类型级 JSDoc 归后续变更）；字段名不派生 |
| `crates/core/archi/src/api/schema.rs` | 装载校验单点 | `verify_defs` 增三条封闭词表形态判据（条目顶层 `enum` / 裸 `const` / 不可 raw 的键名），落 ⑨、判序在既有五条 `$defs` 规则与 `x-class` 分支之后、降级词表之前；九道闸条数不变；`DEGRADED_KINDS` / `degraded_marks` / `build_index` / `verify_class_members` / `verify_class_key_positions` 逐字不变 |
| `crates/core/archi/src/api/mod.rs` | 契约面装配与索引 | `render_all` 装配解析表并透传；`def_shape` 的 `enum` 类目改由「`oneOf` / `anyOf` 全 `const` 分支」触发（其余 union 仍 `variant`）；`categories_of` / `index_entries` / `bootstrap` / `enabled` / `load_contracts` / `api_ref` 逐字不变 |
| `crates/core/archi/src/lib.rs` | 入口编排 | 增 `#[path = "lib.i.rs"] mod _api; pub use _api::*;`（spec「生成物落点与入口查找」既有规定、本变更补齐实现；与 `crates/infra/archi/src/lib.rs` 同款） |

- **基线中被本变更改写的两条「逐字不变 / 零改动」断言**（不点名会让 spec 自称不变而实现已变）：① Module Contract 主表的「`api/emit/mod.rs` + `emit/{rust,ts}.rs` / 渲染面 / 逐字不变」——本变更改三处渲染面（`render_target` 增参、两渲染器的类型段与封闭枚举形态）；② 「模块增量：构造入口与静态方法」的「`api/mod.rs::def_shape` / `categories_of` / 零改动」——`def_shape` 的 `enum` 支改判触发点（`categories_of` 仍零改动）。其余各行（`check.rs` / `contract.rs` / `render.rs` / `diff.rs` / `DEGRADED_KINDS` / 判据词汇 / DTO / 命令串）逐字不变；`paths.rs` 的唯一增量是内部单点 `pub(crate) fn is_rust_keyword`（`RUST_KEYWORDS` 的唯一读取点，`emit::rust` 的字段名派生与 `is_module_segment` 共用，`is_module_segment` 的行为与返回值零变化），不计入公共 API。

### Function: 渲染面（`crates/core/archi/src/api/emit/**`）

| 函数 | 变化 | 语义 |
|---|---|---|
| `emit::render_target` | 改（签名 + 一个入参） | 增「FQN → `$defs`」解析表；五条驱动面（IPC / CLI / agent 工具 / `render_all` / 测试）同源透传，MUST NOT 各建一份 |
| `emit::rust::render` / `emit::ts::render` | 改（签名同上） | 解析表只供 `$ref` 的 facet 递归与可解析性判定；两渲染器仍零读盘、零 `../` 手算 |
| `emit::rust::struct_block` | 改 | 出 `///`（类型 / 字段）+ derive 行 + 容器 serde 属性；本地字段名派生与 `r#`；可选包装仍经 `optional_of` 单点 |
| `emit::rust::variants_block` | 改 | `const` 分支 → unit variant + `///`；带负载分支形态逐字不变 |
| `emit::rust::enum_block` / `emit::ts::enum_block` | **删除** | `enum` 数组已在装载期拒收，函数保留即成第二份形态 |
| `emit::rust::value_type` / `scalar_type` | 改 | 共用同一值域宽度判定；其余分派（`$ref` → 映射规则 → nullable → `type`）与序逐字不变 |
| `emit::rust::field_ident`（新） | 新增（私有） | 契约键 → 本地标识符的唯一派生点（含关键字 `r#`）；判关键字经 `paths::is_rust_keyword`（`RUST_KEYWORDS` 唯一词表，MUST NOT 自抄第二份）；MUST NOT 在字段 / 变体 / 方法三处各写一套 |
| `emit::rust::facets`（新） | 新增（私有） | 形态 → derive 集合 + serde 形态的唯一推导点（纯函数：`schema + 解析表 → 属性`；环容忍的最小不动点） |

### API: 生成物驱动面（零命令变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` | 零改动 | `api:export` / `api:check` / `check` 三条命令串逐字不变；`version` 相对 `HEAD` +1 patch |
| IPC `archi_api_generate` / CLI `archi-api-gen` / agent 工具 `archi_generate` | 零改动 | 三者仍调 `render_all` → `emit::render_target`（新入参在 `render_all` 内部装配，驱动面签名零变化） |
| `INDEX.toml` / `.i.rs` / `.i.ts` | 零字节变化 | 在案三元素零有数据位类型、零 `description`、零值域关键字、零 `enum` / `oneOf` ⇒ `api:check` 零差异 |

### Component: 契约资产（理由文档）

| 项 | 变化 | 描述 |
|---|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 改（两处成因句） | 契约面段：见证链已接（入口 `#[path] mod _api`）；类型段：`$defs` 为空的成因改为「属性层此前无归属 + 迁移是独立一轮」；MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Core/Foundation.md` | 改（一处成因句） | 不接生成物的原因改为「`owner` 方法的接收器在契约里不可表达 ⇒ 见证形态对 `is_set` 结构性失效」；「不为让生成物能编译而多开导出面」的立场逐字保留 |
| `.dev-team/architecture/models/**/<叶段>.schema.json`、`graph/model/*.toml` | 零改动 | 接口面与拓扑逐字节不变（本变更不增删元素 / 关系 / op / 类型） |

### 模块增量：入口解析双消费面（检查面 / 生成面）（archi-contract-in-change-flow）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `crates/core/archi/src/api/paths.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `entry_state(root, elements, element)` | 语义零变化（薄入口） | **检查面**：`resolve(…, require_present = true)`；三态、四条判据、判序、`apiEntryMissing` 语义逐字不变 |
| `generation_entry(root, elements, element)` | 新增（薄入口） | **生成面**：`resolve(…, require_present = false)`——声明即信任；三条信任规则见 requirement |
| `resolve(…)` | 新增（内部单点） | 同一条解析链的唯一实现，两面唯一差别是存在判据（MUST NOT 复制第二份候选派生） |
| `entry_candidates` / `normalize_root` / `form_of` / `language_of` / `within_path` / `duplicate_of` | 零改动 | 候选派生零 IO；落位判据是纯字符串比较（新模块的 `path` 指向尚不存在的目录不影响落位判定） |

#### Function: `crates/core/archi/src/api/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `render_all` | 换面 | 改取 `generation_entry`（此前取 `entry_state` 的 `Resolved`）；其余跳过条件与产出形态逐字不变 |
| `generated_path_of`（`index_entries` 的 `generated` 列） | 换面（与上条同批） | 同取 `generation_entry`；`index_entries` 其余列与 `degraded` 口径零改动。**本行取代**此前「`render_all` / `generated_path_of` / `index_entries` / `element_symbols` / `bootstrap` 一律取 `entry_state`」的读数（该表述是双消费面之前的形态） |
| `element_symbols` / `api_ref_of` / `bootstrap` | 零改动 | 仍取 `entry_state`：判据面要读代码导出集、投影面如实呈「入口还没落盘」、`bootstrap` 本需读源码抽符号 |

#### Function: `crates/core/archi/src/api/check.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `NotOnDisk` 的单句理由文案 | 改 | 由「写接口定义之前先修入口或删掉声明」改为「入口尚未落地（契约先行中间态）」——原文案与契约优先方向相反；判据、档位分派、`apiEntryMissing` 条数零改动 |

#### CLI: 命令面

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_generate`（工具与等价 IPC） | 语义零变化 | 生成物三类、幂等、写盘单点不变；新模块首次产出只改「有产出 vs 零产出」，不改产出形态 |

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

### 模块增量：启用判据退役与 schemaMissing 兑现（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/mod.rs` | 装配与投影 | `enabled` 删除；`findings` 输入不再分桶；`paths` / `render_all` / `index_entries` / `bootstrap` 的取数与判据逐字不变 |
| `crates/core/archi/src/lib.rs` | 再导出面 | 删 `enabled as api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind` 四条再导出；零新增导出 |
| `crates/core/archi/src/api/check.rs` | 判据面 | `schemaMissing` 由本变更兑现（语义与档位归 `desktop-archi-api-check`）；`apiUnexpected` 保留 |
| `crates/core/archi/src/api/schema.rs` / `emit/**` | 写闸与渲染 | 零改动（九道闸、渲染规则、`common.json` 逐字不变） |

| 项 | 变化 | 描述 |
|---|---|---|
| `api::enabled` | 删除 | 判据面与 `archi_api check` 的启用前置消失；冷启动态改由 `schemaMissing` / `docMissing` 读数表达 |
| 基线「`schemaMissing` / `schemaInvalid` 两条判据不在本期」 | **取代** | `schemaMissing` 本期兑现（`schemaInvalid` 仍以 `ApiError` 停摆表达，不产 finding）；基线「以『停摆 / 跳过』表达」的口径仅对 `schemaInvalid` 继续成立 |
| `api` 字段与 `apiUnexpected` | 零改动 | 二值语义、留白违约判据、`doc` 字段零读者三条逐字保留；字段退役随 `archi-model-field-shrink` |

### 模块增量：元素根唯一生成前置闸（新增判定单点与渲染批闸位）（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RootConflict` | 新增 | `pub(crate) struct { path: String, fqns: Vec<String> }`——归一后的根 + 字典序去重的 FQN 集；进程内类型，零 serde / 零 specta / 零线面 |
| `duplicate_root` | 新增 | `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>`：逐元素逐条 `path` → `checked_root` → 归组 → `len ≥ 2` → 按 `path` 字典序；非法形态与同元素重复跳过；归一复用既有单点（禁止第二份 trim） |
| `normalize_root` / `checked_root` / `entry_candidates` / `resolve` / `duplicate_of` | 零改动 | 归一、入口候选、入口解析、入口跨元素唯一的判据逐字不变；本变更只在它们之上加一层根唯一 |

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/api/render.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `workspace_render` | 换面 | `(root) -> Result<Vec<GeneratedFile>, ApiError>`：`elements_of` → **`paths::duplicate_root`（冲突非空即 `Err(ApiError::Element)`）** → `load_contracts` → `render_all`；纯读盘、零写盘、零 spawn 逐字不变 |
| 模块文档头 | 换面 | 「fail-closed 来自 `elements_of`」改为两处（结构诊断 ∨ 元素根重复）；`bootstrap` 不在闸内的理由写入文档头 |

#### API: 生成物驱动面（四条消费路径，签名零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `api::artifact_check` / `api::diff::compare` | 零改动（错误面扩值） | 签名与装配不变；`Err` 面因 `workspace_render` 的闸多一个成因（元素根重复），错误类型为 `ApiError` 封闭四值（含 `Syntax`） |
| `archi_generate` 工具 / `ApiGenerate` 步 / 命令层生成 | 零改动（调用点不变） | 三处都经 `workspace_render`，闸对它们自动生效；工具/步侧的失败呈现归 `desktop-archi-agent` 与 `desktop-change-orchestration` |
| `api::bootstrap` / `api::api_ref` / `api::api_ref_of` | 零改动 | 三处刻意不进闸（起草与投影不被模型错误阻断）；`bootstrap` 的入参形态与双草稿内容逐字不变 |
| `crates/core/archi/src/api/mod.rs` 的 `ApiError` | 换面（三值 → 四值） | 封闭四值：新增 `Syntax(String)` 承接输入 JSON 语法错；`Element` 的 doc 补「∨ 元素根重复（见 `workspace_render`）」 |

#### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` 的三条命令串 | 零改动 | `api:export` / `api:check` / `check` 逐字不变（`version` +1 patch 归 proposal 的版本纪律） |
| `.dev-team/architecture/models/**` 的两份 `.schema.json` | 零改动 | `duplicate_root` / `RootConflict` 是 `pub(crate)`，不跨元素边界、不进 `$defs`、不进任何操作签名 |
| 生成物（`.i.rs` / `.i.ts` / `INDEX.toml`） | 零改动 | 零导出变化 ⇒ 逐字节不变 |

### 模块增量：入口链塌缩与索引删除（archi-model-path-entry）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/paths.rs` | 入口解析链（删候选派生） | `entry_candidates` / 四支候选 / `resolve` 的约定分支删除；`entry_state` / `generation_entry` 只读显式 `entry`；`EntryState::Absent(EntryAbsence)`；`EntryProblem` 两值；`duplicate_of` 直接比对 `entry` 值；`generated_kind(Language::Unknown) → Rust` 分支删除；`duplicate_root` / `RootConflict` 保留（`pub(crate)`，写面与图诊断共用）；`module_name` / `normalize_root` / `within_path` / `is_repo_relative` 保留；`INDEX_FILE_NAME` / `index_path` 删除 |
| `crates/core/archi/src/scan/owner.rs` | 归属（entry-keyed） | `strip_candidates` / `OwnerEntry.stem` / `Owner::Ambiguous` 删除；`Owner` 两值（`Element` / `None`）；新增 entry 索引 `BTreeMap<生成物路径, FQN>`（生成物路径由 `generated_path(entry)` 派生）；`.i` 归属恒等命中；`normalize` / `prefix_matches` / `build` 语义不动 |
| `crates/core/archi/src/api/render.rs` | 渲染（删闸） | 根唯一闸删除；`workspace_render` 仍经 `elements_of` 的 `graph.diagnostics` 前置 fail-closed；`render_all` 只产两类生成物 |
| `crates/core/archi/src/api/schema.rs` | 装配与校验（删索引面） | `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` / `degraded_marks` 删除；保留 `is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()`；`DEGRADED_KINDS` 与取值校验保留 |
| `crates/core/archi/src/api/mod.rs` | 契约面出口（删索引面） | `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` 删除；`def_shape` → `pub(crate)`（消费者 `dto::interface_asset`）；`render_all` 的 INDEX 分支删除；既有两个索引相关出口从清单移除 |
| `crates/core/archi/src/api/diff.rs` | 生成物检查（孤儿面换根） | `api_dir_artifacts` / `collect_artifacts` 删除；`generated_files_on_disk` 改为「`.i.<ext>` 命名判据 + 全仓源文件遍历」；`orphaned` / `mismatched` / `missing` 列语义不变 |
| `crates/core/archi/src/api/extract/mod.rs` | 取数器（`Owner` 两态随动） | `reexport_ok` 的 `Owner::Ambiguous(_)` 臂随 `Owner` 两值删除（`Owner::None` 仍拒绝，同元素约束判据不变）；取数规则零改动，`4 份 .i.rs` 不受影响 |
| `crates/core/archi/src/api/extract/mod_test.rs` | 取数器测试面 | `extract_element闭包同元素约束四值` 第四臂（`Owner::Ambiguous`）删除——四值收三值；注释面去 `Owner::Ambiguous` |
| `crates/core/archi/src/dto.rs` | 投影（三态与 categories） | `resolve_entry` 三态映射：`Resolved` → `path` 非空；`Absent(Undeclared)` → `absence = undeclared` + `problem`；`Absent(Disabled)` → `absence = disabled` + `problem = null`；`Invalid` → `problem`；`EntryVia` 删；`interface_asset` 增 `categories`（同一次 `$defs` 遍历内 `def_shape` 分类） |
| `crates/core/archi/src/drift/mod.rs`（连带） | 资产哈希 | `collect_assets` / `assets_hash` 四类 → 三类（见 `desktop-archi-drift`） |
| `.dev-team/architecture/graph/INDEX.toml` | 删除 | 与全部索引符号同批 `git rm`；零生成物重建 |

### API: 对外面（进程内变化，线面只两处）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiResolvedEntry` | `via` → `absence` | `{ path: Option<String>, absence: Option<EntryAbsence>, problem: Option<String> }`；三字段均不省略 |
| `EntryAbsence` | 新增 | `undeclared` / `disabled`，`ALL` + `as_str` + `specta::Type` |
| `EntryVia` | 删除 | `Convention` 无产出者、`Explicit` 退化为 `path.is_some()` |
| `ArchiInterfaceAsset.categories` | 新增 | `BTreeMap<String, usize>`（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`），与 `def_shape` 同源 |
| `api::duplicate_root` / `RootConflict` | 保留 | `pub(crate)`；消费者：写面第 6 条与 `graph.rs` 的 `duplicatePath` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 前端契约面板 | `INDEX.toml` 的冷启动呈现换空集（见 `desktop-archi-contract-panel`）；`categories` 暂不渲染 |
| `crates/infra/archi` 写盘单点 | `write_artifacts` 的签名 / 限根纪律 / 逐份保护零改动；射程由三类改两类 |
| 生成物 | 4 份 `.i.rs` 逐字节不变；本相位 MUST NOT 调 `archi_generate` |

### 模块增量：导出类型轴与 TS class 成员（ts-export-face）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/extract/mod.rs` | 取数器模型 + TS 闭包 | `ApiSymbol.face`（`SymbolFace` Type / Value / Both，`type_only` 交集、`union` 并集）；`collect(file, names, type_only)`，visited 键 `(file, type_only, names)`；声明面 `face.type_only()` 交集（空即丢弃）；具名透传 `keeps_symbol` 按 owner 带出 class 成员，`A as B` 同时改类名与成员 owner；去重键 `(name, kind, owner)` + face 并集 |
| `crates/core/archi/src/api/extract/ts.rs` | TS AST 取数 | 函数值三形态（`export function` 需 body 且非 `declare`、箭头 / 函数表达式 const）；class 声明与 class 表达式抽公共成员（方法 / 静态 / 构造器 `new` / 字段函数初始化式；private / protected / `#` / getter / setter / computed / 无 body 排除）；`NamedExport.type_only` / `StarExport{specifier, type_only}` 读 AST `export_kind`；`memo` 等调用初始化式为值面 |
| `crates/core/archi/src/api/extract/rust.rs` | Rust 取数 | 声明形态赋 face：函数 `Value`、struct / enum `Both`、trait `Type` |
| `crates/core/archi/src/api/mod.rs` | bootstrap 草稿 | `schema_draft` 只收 `owner` 为空的符号（模块级 op / `$defs`），class 成员 / impl 方法不冒充顶层 |
| `crates/core/archi/src/api/**` tests | 语料 | 箭头 / class 成员 / type-only / 别名 owner / dedupe owner / 语言分派出路 / bootstrap owner 过滤 |


### 模块增量：面收窄、消费侧种类与函数类型别名（consumer-kind）

- **type-only 是面收窄而非符号丢弃**：`SymbolFace::type_only` 恒归 `Type`；闭包把经 type-only 路径到达的每个符号（含 class / interface 成员、继承链成员与隐式构造器）保留并置 `ApiSymbol.type_only`。去重时来源位取与（任一路径是值路径即假）。
- **判据面不再按 face 分叉**：`apiMissing` 按 `kind + name` 判存在（同 kind 的 `Type` 面满足 op / 成员 / `$defs` 类型）；`apiUndeclared` 排除 `type_only` 来源。TS 无编译期见证，实现存在性由契约单测兜底（已知缺口）；Rust 仍有 `const _: <F> = super::<f>` 见证。
- **Rust 函数类型别名**：模块 function 生成 `pub type <F> = fn(…) -> …;`（唯一拼装点 `op_function_type`），见证行引用 `<F>`；消费方类型依赖 import `<F>`，`CompanionMap` 归回函数键。`<F>` 与 `.i.ts` 的同名别名同构，不占导出名、不进模型。
- **扫描事实**：TS 逐名 `type` 标记 / Rust 值引用判据（表达式路径首段、关联项、unit / tuple 构造器；宏调用实参内表达式路径按表达式重解析，模式宏只取首参表达式，非求值宏与 `macro_rules!` 模板不计；结构体字面量与方法 receiver 不算值）产出 `type_names`；glob / namespace / `export *` 标 `name_blind`；Rust `pub use` 标 `reexport` 并在漂移面按值归档（伴生类型名除外）。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/extract/mod.rs` | 面收窄与来源位 | `SymbolFace::type_only` → `Type`；`ApiSymbol.type_only`；继承成员与成员随行；去重取与 |
| `crates/core/archi/src/api/extract/{ts,rust}.rs` | 构造 | 所有 `ApiSymbol` 填 `type_only: false`（由闭包置位）；Rust `Type`/`Enum` 仍 `Both` |
| `crates/core/archi/src/api/check.rs` | 判据 | `missing_contracts` 去 face 过滤；`undeclared` 排除 `type_only`；`relation_mismatches` 判名字是否在目标 `public_surface`（`properties` 键） |
| `crates/core/archi/src/api/emit/rust.rs` | 生成物 | `op_function_type` 单点；`pub type <F>` + 见证引用（`op_witness` 不再拼类型） |
| `crates/core/archi/src/api/naming.rs` | 伴生名 | `<F>` 在 Rust / TS 两侧同义；`companion_map` 供漂移面归一 |
| `crates/core/archi/tests/corpus/emit/class-inline/expected/src/mod/mod.i.rs.golden` | 金样 | 函数类型别名 + 见证引用 |

### 模块增量：Rust reexport 别名物化与 op reexport 契约词汇（rust-reexport-alias-materialization）

主基线既有行逐字沿用；本变更受影响模块如下：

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

### 模块增量：条目层具名容器与结构键适用性（archi-named-array-type-export）

涉及模块：`Backend.Core.Archi`（规则 / 渲染 / 分类 / DTO 文档改动，模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`）、`Desktop.GeneratedBindings`（`bindings:export` 再生，仅文档注释行随动，模型声明 path = `./packages/desktop/src/types/generated/`）；其余模块零代码改动。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/schema.rs` | 契约校验单点（`validate_schema` 九道闸，闸数不变） | 允许集常量：`ENTRY_TYPE_VALUES` + `"array"`；`ENTRY_STRUCTURAL_KEYS` + `"items"` + `"additionalProperties"`；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役。新增**适用性表**判据（条目层与值位同判，落 ⑨：判序 E → G1 → G4 → 适用性 → G2 值位根）：`items` / `additionalProperties` / `properties` / `required` 与 `type` 的匹配（`type` 必填）、`items` 必填且值须对象、`additionalProperties` 值须对象（布尔 `false` 拒）、条目层 `properties` ∧ `additionalProperties` 互斥、`oneOf` / `anyOf` 独占形状位（同层禁 `type` / `properties` / `required` / `items` / `additionalProperties`）、`type: "string"` + `properties` 拒。`verify_value_positions` 新增 `items` / `additionalProperties` 两个值位根（R6 / R7）→ `visit_value`；`visit_value` 内加同一条适用性谓词（数组形态 `["array","null"]` 按非 `null` 项归一）。`verify_degraded_marks` / `collect_nested_refs` 零改动；闸数仍九道 |
| `crates/core/archi/src/api/emit/rust.rs` | `.i.rs` 渲染 | `shape_of` 在 union / 标量判定之间加容器分支（`type=="array"` ∨ `type=="object"` ∧ 对象型 `additionalProperties`）→ **复用 `Shape::Newtype`**；`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`（标量四值结果逐字不变；容器出 `Vec<T>` / `BTreeMap<String, T>`）；`scalar_type` 删除；`is_unit_object` / `is_zero_field_object` 收紧（带 `additionalProperties` 的 object 不是零字段 object，避免 `constructible` 对元组结构体生成 `new()`）；`needs_map_import` / `eq_able` / `value_type` 零改动；facet 与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面，零 `Copy` / `Hash` / `Default`） |
| `crates/core/archi/src/api/emit/ts.rs` | `.i.ts` 渲染 | `type_block` 在 `interface_block` 之前加容器分支：`export type {name} = {value_type(definition, Position::Field, scope)};`（`value_type` / `array_of` 现成）；`is_scalar` / `scalar_type` 不动（容器分支绕开） |
| `crates/core/archi/src/api/mod.rs` | `def_shape`（`categories` 类目） | `def_shape` 判序 `reexport → class → union → array / map → scalar → object` 增 `array` / `map` 两臂（array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）；`union_choices` / `is_closed_enum` 与其余出口零改动 |
| `crates/core/archi/src/dto.rs` | `assets.interface` 文档面 | `ArchiInterfaceAsset.categories` 文档列举随动（六形状 → 八形状：+ `array` / `map`）；字段形状与 `interface_asset` 逻辑零改动 |
| `crates/core/archi/src/**/*_test.rs` | 测试随动（断言细则归 test-design） | `schema_test`：条目层 `type` 值域反例拆分（缺 `items` 拒 / 带 `items` 过）、「判序 E 先于 G1」用例翻转、「条目层允许集组合正例」按形状族拆组、「非类条目 `additionalProperties` 也错」翻转；`mod_test`：`def_shape` 六形态 → 八形态；`rust_test` / `ts_test` / `dto_test` 随动；语料金样只**新增** case |
| `packages/desktop/src/types/generated/bindings.ts`（`Desktop.GeneratedBindings`） | 生成物再生 | `bindings:export` 后仅 `ArchiInterfaceAsset` 文档注释行随动（八形状列举）；类型形状与 `bindings.zod.ts` 零差异 |

### Function: `crates/core/archi/src/api/schema.rs`（零新增公开出口）

| 函数 | 变化 | 语义 |
|------|------|------|
| `validate_schema(fqn, text)` | 零签名变化 | 九道闸仍一趟走完并产出 `Contract`；新判据全部落 ⑨ 内，写闸与装载期共用同一实现 |
| 适用性谓词与值位根（私有，命名归 dev-design） | 新增 | 适用性表（两层同判）与两个新值位根（`$defs.<T>.items` / `$defs.<T>.additionalProperties` → `visit_value`） |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|------|------|------|
| `validate_schema` 签名 | 零改动 | `(fqn, text) -> Result<Contract, ApiError>`；写闸与装载期仍调同一函数（新判据经它自动生效） |
| `ArchiApiFindingKind` / `severity()` / `category` / `REPORT_VERSION` | 零改动 | 仍十值 / 三档 / 七值 / `3`；本变更零新判据、零档位变化（错误在装载期死） |
| IPC 命令面 / DTO 类型形状 | 零改动 | 零字段新增、零新命令；`categories` 仍 `BTreeMap<String, usize>` / `Record<string, number>` |
| `crates/tools/archi-api-gen` / `packages/desktop/package.json` 三条命令串 | 零改动 | `generate` / `--check` / `bootstrap` 与 `api:export` / `api:check` / `check` 逐字不变（`version` 按纪律 patch +1） |
| `.dev-team/architecture/models/**` 存量 `.schema.json` | 零改动 | 存量零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象（实测零回归） |
| `views/architecture/components/dashboard/api-panel.tsx` | 零改动 | 徽章为 `Object.entries(asset.categories)` 泛型渲染，八键自动成立 |

### 模块增量：Rust 取数面的 Name 叶路径解析与 glob 统一解析（rust-extractor-name-leaf-path-resolution）

涉及模块：`Backend.Core.Archi`（模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`）。本变更的改动面落在其内部 Rust 声明抽取器（`api/extract/rust.rs`）与同批测试锚；其余模块零改动。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/extract/rust.rs` | Rust 声明抽取（本变更：Name 叶路径解析 + glob 统一解析 + `upgrade_reexported` 退役） | `flatten_use_tree` 的 `Glob` 分支留完整 `segments` → `GlobFact { module, segments, in_test, public }` 落 `Collected.globs`（`wildcards` 退役）；`collect_use_facts` 不再丢 glob、`walk_modules` 递归 `&[]` 取消且补记 `ModEdge { parent, child, is_pub, in_test }`；新增 `resolve_module(start, segments)`（整段模块路径，复用 `normalized_bases`）、可达闭包不动点、`declared_pub: bool` 位与后提升（`TraitInfo.visibility` 与继承方法同批刷新，在 `expand_inherited` 之前）；`resolve_aliases` 去掉 `renamed` 门槛（Name 叶命中只登记 exports + 原地三判定重设 `visibility`、不 push 符号；目标为 `mod` 的 `pub use` 静默跳过）；exports 不动点展开 glob（全 kind、显式压 glob、两 glob 同名不同 index 不登记、`in_test` 不喂生产面、边界模块跳过、不做 lookup 递归回退）；`expand_inherited` 之后统一 owner 传播（`external_types` = `visibility == External ∧ kind != Function` 的符号名，`owner ∈ external_types` → `External`，幂等）；`upgrade_reexported` / `reexported` / `collect_reexports` 名字半边 / `Collected.glob_types` / `collect_glob_types` / `wildcards` 与 `walk_modules` 的 `wildcards` 参数整体删除；`extract_crate` 注释与 `trait_method_symbol` doc 同批改 |
| `crates/core/archi/src/api/check.rs` | 判据面（零改动） | `apiMissing`（只看 `visibility != TestOnly`）与 `apiUndeclared`（只数 `External`）口径逐字不变；本变更不造 `apiMissing` error、不砍 `External`；读数涨跌不进验收条件 |

### Function

| 函数 | 变化 | 语义 |
|---|---|---|
| `resolve_aliases` | 改 | 去 `renamed` 门槛；Name 叶原地升级（不克隆）；exports 不动点展开 glob（冲突规则）；其余不动点 / `resolved` 防重保留 |
| `resolve_module` | 新增 | 路径归一 + 整段模块路径 → `modules` 键；解析不到 / 边界命中 → 跳过 |
| `upgrade_reexported` / `collect_glob_types` / `collect_reexports`（名字半边） | 删除 | 按名升级与 glob 名字面两面全员退场；owner 传播迁到 `expand_inherited` 之后统一跑 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `ApiSymbol` / `Visibility` / `extract_element` 签名 | 零改动 | 无键名增删、无类型形状变化；导出集与 `visibility` 的取值分布随行为变化（实现相位落） |
| 契约资产 / 架构模型 / `config.json` | 零改动 | 不改存量 schema 数据、不加 `ignore` 豁免、不回写基线表；模型声明文件逐字不动 |
| IPC 命令面 / 前端 | 零改动 | 无新命令、无 DTO 形状变化、无组件改动 |

### 模块增量：Rust 类型别名抽取、草稿形状与 throw 错误通道（archi-rust-type-alias-extraction）

涉及模块：`Backend.Core.Archi`（实现 + 自有契约资产 + 生成物）、`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch`（存量契约数据含 `outcome`；迁移批已迁至 `throw`，见「契约数据迁移面」）、`Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State`（判据读数新增 `apiUndeclared` warn）；其余模块零代码改动。`Backend.Core.Archi` 模型声明 path = `./packages/desktop/src-tauri/crates/core/archi/`；其余模块 path 取模型声明值（见 proposal 涉及模块表）。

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
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`Backend.Core.Archi` 自有契约资产） | 接口定义 | `$defs.ApiType.oneOf` 删 `Outcome` 分支；`$defs.ApiSymbol` 加 `throw`（`{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}` 形态）并进 `required`；`$defs.ApiSymbolKind` / `$defs.SymbolFace` / `$defs.CommonRule` 描述随源码 doc；公共 ops 集合不变；其余 7 处 `outcome` 数据已随迁移批迁至 `throw` |
| 契约数据迁移面（`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch` 与 `Backend.Core.Archi` 自身） | 迁移批已迁（零 `ignore`） | 8 份 schema 的 90 处 `outcome` → `returns: X` + `"throw": <E schema>`（16 处成功值为空 ⇒ `returns` 缺省、只留 `throw`）；74 处 `x-common`「错误面」注记随迁去除；`throw` 值按代码真身落（88 处 `{"type": "string"}`、`parse_model_spec` → `#/$defs/ModelSpecError`、`subscribe` → `#/$defs/WatchError`）；同批重刷 25 份 `.i.rs`（头摘要回正；单元返回 op 的别名收窄为 `Result<(), String>`） |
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

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/schema.rs` | **退役面** | `validate_schema` 九道闸 / `verify_*` / `DEGRADED_KINDS` / `build_index` 随 schema.json 退役（文件删除或清空为无公开出口）；不得以换名方式保留任何 schema 闸 |
| `crates/core/archi/src/api/contract.rs` | **退役面** | `Contract::from_schema` 与 `$defs` 解析退役；协议声明集的读取归 `api/extract/**` 与 `api/check.rs` |
| `crates/core/archi/src/api/emit/**` | **退役面** | `emit/rust.rs` / `emit/ts.rs` 渲染器删除；`common.json` 映射规则随渲染器退役；`naming::function_alias` / `pascal_case` / `op reexport` 别名物化删除 |
| `crates/core/archi/src/api/check.rs` | 判据单点（12 值） | `ArchiApiFindingKind` 12 值（`apiRefMissing` / `apiConstructorDeclared` 删、`apiUnfulfilled` / `apiMissing` 改名占位、`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` 新增）；`category_of` 八组（`constructor` 删、`protocol` 增、`schema` → `api`）；`severity(kind, element_has_code)` 单点不变；pair 面增两闸；`api/check_test.rs` 语料随词表重录 |
| `crates/core/archi/src/api/format.rs` | **新增**（纯读盘、零写盘） | `protocol_addresses(root) -> Result<Vec<ProtocolAddress>, ApiError>`（TOML 收录集单点，三处共用）；`format_source(source) -> Result<String, ApiError>`（规则管道，现在只 R0）；`RULES` 常量；两段头注释文本常量（`{fqn}` / `{entry}` / `{stem}` 槽位）；`artifact_check`（`unformatted` / `orphaned`） |
| `crates/core/archi/src/api/naming.rs` | 命名规则单点 | 新 `verify_protocol(lang, source) -> Result<(), ApiError>`（语法 + 命名：trait 名 `Ops` / 有 `fn` 必有 `trait Ops`（`pub` 与否均可）/ `PascalCase`·`snake_case` / TS `public` / 文件内不重名）；`verify_protocol` 与写闸共用 |
| `crates/core/archi/src/api/extract/{rust,ts}.rs` | 取数器（双集合） | 实现导出集**排除协议文件**；协议声明集只读协议（Rust trait `Ops` 方法 + `pub struct/enum/type` + `pub use`；TS `export declare` + `interface/type` + `satisfies` 见证 + `import type * as _api` 链接）；两集合同构 `ApiSymbol`；`#[path]` 定位与 scan 同源 |
| `crates/core/archi/src/api/paths.rs` | 路径 / 地址派生单点 | `schema_path` / `schema_rel` / `schema_fqn` → `api_path` / `api_rel` / `api_fqn`；`generated_rel(entry, kind)` 升格协议默认地址；`api` 显式路径归一；`ts_import_specifier` 留用；`normalize_root` / `checked_root` 不动 |
| `crates/core/archi/src/api/mod.rs` | 装配与出线投影 | `load_contracts` → 读协议声明集（不再读 schema）；`bootstrap` 删除；`render_all` / `workspace_render` / `artifact_check` → `format::artifact_check`；`ref_projection` 两字段（`contractPath` / `apiPath`，在盘才给串）；`interface_asset` 四数组来源换协议声明集（`categories` 删、`reexported_as` 换源或删）；`ApiStatus` 枚举退休 |
| `crates/core/archi/src/parse/toml.rs` | `api` 字段三态 | `RawElement.api: Option<String>`（`#[serde(default)]`）：省略 = 派生 / `"none"` / 路径；三态形态判据同 `entry`（`invalidValue` 并列三态）；公开面不变（`ELEMENT_FIELD_NAMES` 七项同序） |
| `crates/core/archi/src/graph.rs` | 装载期判据 | `entry_outside_path()` → 泛化 `outside_path()`：一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `DiagnosticKind::OutsidePath`（`message` 必点名字段）；`duplicatePath` 增 `api` 槽（message 点名） |
| `crates/core/archi/src/drift/report.rs` | 词表 / 处置层 | `ArchiApiFindingKind` 12 值 + `ALL` 长度断言；`ArchiDriftKind` 十值不动；`FixScope::Schema` → `Api`（线词 `schema` → `api`，九值不变）；`api_fix_scope` 12 行；`severity` 的 P1 / P3 / P4 成员随动（两闸归 Contradiction、`protocolUnlinked` 归 warn） |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `checks` 封闭集 21 → 22 值（删 `apiConstructorDeclared` / `apiRefMissing`、增 3 协议值）；arity 校验随动 |
| `crates/core/archi/src/drift/mod.rs` | 漂移装配 | `apiWithoutPath` 换锚（api 有地址 ∧ `path` 空）；`CheckError::Syntax` 的承接对象换协议文件语法错；`api_buckets_by_kind` / 对账名面随 12 值 |
| `crates/core/archi/src/dto.rs` | 投影面 | `ArchiElement.api: Option<String>`（三态）；`ArchiApiRef { contractPath, apiPath }`；`ArchiInterfaceAsset` 四数组 + `abstract`（`categories` 删、`reexportedAs` 换源或删）；`DiagnosticKind::OutsidePath` |
| `crates/core/archi/src/scan/**` | 扫描 / 归属 | `.i.*` 不再被跳过；协议地址索引（entry-keyed / api 显式）归属；`is_generated_file_name` 仍是命名判据单点；Rust resolver 能解 `crate::…::_api::X` |
| `crates/infra/archi/src/api_artifacts.rs` | 写盘单点 | `write_artifacts` 输入换 `api::format` 产物；只增只改不删、越根复核、非原子；`orphaned` 不删 |
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | 报告落盘与 `passed` 派生不变；随判据词表 / `FixScope` / `CheckError::Syntax` 范围改口 |
| `src-tauri/src/commands/archi/mod.rs` | 命令面 | 新增 `archi_api_format` / `archi_api_format_inner`（`check_root` → `api::format` → 写盘单点 → 映射）；`archi_api_generate` 退役；`archi_api_check` 出参 `{ meta, unformatted, orphaned }` |
| `crates/infra/agent/src/sdk/tools.rs` + `mount.rs` | 写闸与工具描述 | 写闸射程换 `<主干>.i.rs` / `<主干>.i.ts`（文件名判据）；判据 = 语法 + `verify_protocol`；回执「协议已校验」；`archi_contract` 只剩 `format`、`archi_check` 的 `artifacts` 换面（见 `desktop-agent-execution` / `desktop-archi-agent`） |
| `crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge_test.rs` | 知识（协议写法） | 新增「协议写法」节（Rust `trait Ops` / 默认体转发 / 空 `impl Ops for ()` / `#[path] mod _api`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9 踩坑点）；体量锚按实测同批重冻；实现侧须知 MUST NOT 抄第二份（归 `api/format.rs` 头注释常量） |
| 本能力 `## Purpose` | 口径随面 | Purpose 改写为「原生协议 + 对账」口径（`schema.json` 不再自称接口权威；「生成物」一词只余绑定产物） |

### 模块增量：每元素 TOML 模型与契约同目录伴生（archi-model-per-element-toml）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/paths.rs` | 路径派生单点（新增一函数） | 新增 `element_path(root, fqn) -> Option<PathBuf>`：`<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（与 `contract_path` 同款、共用 `dir_of` / `leaf_name` / `is_fqn`）；`contract_path` / `api_path` / `entry_state` / `generated_path` 等既有函数零改 |
| `crates/core/archi/src/api/diff.rs` | 孤儿扫描（零逻辑改动） | 按后缀筛（`.schema.json`）；`.toml` 在同目录出现不改变三列语义；`archi_graph_dir` 引用随布局族退役一并清理 |
| `crates/core/foundation/src/layout/mod.rs` | 布局族（退役一族人） | 删 4 个 `archi_graph_*` 派生；`archi_models_dir` 语义扩容为「模型 + 契约同目录」 |
| `crates/core/archi/src/dto.rs` | `api` 并列字段（零改动） | `ArchiApiRef { contractPath, apiPath }` 与 `doc` 零改动 |
| `crates/core/archi/src/api/mod.i.rs` | 协议（零改动） | 契约面公开声明集零改动 |

### Function: 地址派生族

| 项 | 变化 | 描述 |
|---|---|---|
| `api::paths::element_path` | 新增 | 元素 toml 的派生单点（写面自动寻址与 `misfiledElement` 判据的共同地址来源） |
| `api::paths::contract_path` | 零改动 | 文档路径继续落 `<archi_models_dir>/<段链>/<叶段>.md` |
| `api::paths::directory` | 零改动 | 仍转发 `foundation::layout::archi_models_dir`（语义扩容、返回值不变） |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| `archi_api_check` / `archi_api_format` | 签名 / 语义逐字不变（`.toml` 不进协议面收面） |
| `desktop-archi-contract-panel` 契约面板 | 取数与呈现规则零改动 |
