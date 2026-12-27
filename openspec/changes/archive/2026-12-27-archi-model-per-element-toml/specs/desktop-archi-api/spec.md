# desktop-archi-api（delta）

## MODIFIED Requirements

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

## Module Contract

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
