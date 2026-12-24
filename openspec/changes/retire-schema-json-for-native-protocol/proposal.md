# 提案：退役 schema.json —— 协议改用 package 原生语言，地址由 TOML `api` 字段给出

## 问题

**协议被写进一套自制 JSON Schema IDL，维护成本已经超过它替代的东西**：`<archi_models_dir>/<分层目录…>/<叶段>.schema.json` 是 35 份 ~1.1 MB 的手写 JSON，自带 `x-function` / `x-class` / `x-constructor` / `x-static` / `x-common` 五项 `x-` 词汇、九道装载闸（`validate_schema`）、两套渲染器（`api/emit/rust.rs` 1351 行 / `emit/ts.rs` 679 行）、两套抽取器（`extract/rust.rs` 1734 行 / `extract/ts.rs` 1465 行）与 ~9.4k 行语料测试。`crates/core/archi/src/api/**` 合计 ~58k 行（含测试），而它守住的只是「这条边跨过去时接触面长什么样」这一个问题。

**「只声明不实现」是各语言的原生机制，自制 IDL 是二道翻译**：Rust 有 `trait`（自由 `pub fn f();` 无体是 E0642）、TS 有 `declare`（= `.d.ts` 机制）。schema 的 `properties` 键集要再经生成器翻译成 `.i.rs` / `.i.ts`：全仓 25 份 `.i.rs` / 7359 行，**0 份 `.i.ts`**。同时 schema 表达不了真实的实现形态——`State<'_, T>`、`async fn` 与 `&str` vs `String` 在 `.i.rs` 里全被压成同步 `fn` 指针（实测 195 条见证里 41 条 async 在 Shell、85 处同名冲突，接线即 E0428），所以**25 份里只有 2 个 crate 真接线**（`core/archi` / `infra/archi`），编译器闸的射程仅 2/25、见证仅 14/195。

**生成物机制是恒定的第二份真相**：`mismatched` / `orphaned` / `missing` 三差把「协议」与「代码」的对账变成「schema 渲染结果 vs 磁盘」的对账；`api/schema.rs` 的九道闸里的 `$ref` 前缀/identity/键空间规则全是 IDL 自造成本；`bootstrap` 双草稿、op reexport（6 处）、`x-function.async`（42 处）、`x-function.owner`（66 处）全是 schema 词汇在替语言表达语言已经能表达的东西。前端还因 `JSON.parse` 造了第二个解析面（`interface-detail.ts` 334 + 368 行）。

**判据面的「红线」靠 IDL 约束实现，缺语言侧的真约束**：今天 `apiRefMissing` 用 `$ref` 的三条跨元素约束（目标在模型 / 目标导出 / 非祖先）挡跨元素引用，而 schema 与代码之间没有「协议文件不许 `use` 实现文件」这类红线——协议与实现是两份互不相干的文件。`api = declared` / `none` 二值表达不了「尚未定义 i 文件」这一日常态，存量 62 个元素无 `api` 字段、30 个前端元素无 `entry`，缺省语义是死胡同。

**复述与漂移已实测在盘**：`ArchiApiRef.status` 与 `ArchiElement.api` 是同一个枚举的两份；`contractPath` / `schemaPath` / `generatedPath` 三条路径里 `generatedPath` 的位置就是协议落点；`ArchiInterfaceAsset.categories` 是 schema 形状分布（`def_shape`），形状词汇消失后它无源；`ArchiApiFindingKind` 十一值里 `apiConstructorDeclared` / `apiRefMissing` 的对象在 native 下整个消失。

## 提案

**方向翻转（D1）**：`<叶段>.schema.json` 整件退役（不删盘、停读、停写）；协议文件直接用**该包的原生语言**手写（Rust 写 `.i.rs`，TS 写 `.i.ts`），地址在模型 TOML 里声明。判据从「schema 名字集 vs 代码名字集」退化为「**两份同构符号集对账**」：协议的声明集与实现的导出集都抽成同一 `ApiSymbol`，沿用既有比较器。

1. **协议形态（D2 / D3）**
   - Rust = **A 形态**：`pub trait Ops` 方法 + RPITIT `-> impl Future<Output = T> + Send`；实现侧 `async fn`；见证 `impl Ops for ()`（转发到 `super::…`，签名不符由 E0053 / E0308 报）。全部约定只剩 3 条：trait 名统一 `Ops`、见证 = `impl Ops for ()`、接线 `#[path = "<入口主干>.i.rs"] pub mod api_gen;`。
   - TS = `export declare function/const/class`（成员显式 `public`，constructor 不写 `public`）；async 写 `Promise<T>`（TS1040 禁 `declare async`）；见证 = `satisfies typeof apiGen.<名>` + `import type * as apiGen from './x.i'`（`const _: T` 撞 TS6133、`typeof import()` 撞 lint）。
   - 公开面判据零约定：Rust `pub trait Ops` 方法 = op、`pub struct/enum/type` = type、非 `pub` = 内部；TS `export declare` = 公开、`export interface/type` = type、不写 `export` = 内部。
2. **红线（D4 / D5 / D6）**
   - **R1a**：i 文件的 `use` / `import` 只能指向**别的元素的 i 文件**（+ std / 外部类型库）；**R1b**：`(from, to, name)` 必须在 relation 的 `apis ∪ types` 里；**R2′**：i 文件 MUST NOT `use`/`import` 实现文件（签名见证的 `super::…` 是路径引用，不是 `use`）。
   - 跨元素引用 = 经别的元素 i 文件的模块路径（`crate::<链>::api_gen::X` / TS `import type { X } from './y.i'`）。
   - 带出的漂移已知悉不裁决：`Run → State` 的 `apis` 槽里写着枚举名——D11 已裁 relation 两槽**保留手写**（= R1b 的 oracle），不派生。
3. **TOML `api` 字段三态（D7 / D8 / D23 / D24）**
   - `api` 规则同 `entry`：省略 = 由 `entry` 派生默认地址（`generated_rel(entry, kind)` = `<入口目录>/<入口主干>.i.<ext>`）；`"none"` = 显式标记尚未定义 i 文件（零判据）；单条 repo 相对源文件路径 = 显式协议地址。
   - 越界三字段合一个词：`DiagnosticKind::EntryOutsidePath` → **`OutsidePath`**（线词 `outsidePath`），判「`path` / `entry` / `api` 声明的地址不在该元素 `path` 覆盖范围内」，`message` 必点名字段。`DiagnosticKind` 仍 11 值。
   - 两元素共用同一协议地址 → 并进 **`duplicatePath`**（`message` 点名 `api` 槽）。
   - `entry = "none"` 且 `api` 省略 ⇒ 不报（无入口 ⇒ 无协议）；前端 30 个无 `entry` 元素按此静默，**本变更不写模型文件**（D12）。
4. **判据面 12 值（D9 / D10 / D20 / D21 / D22 / D28）**
   - 11（今天）− `apiRefMissing` − `apiConstructorDeclared` + `protocolForeignDep` + `protocolUndeclaredDep` + `protocolUnlinked` = **12**；改名两条：旧 `apiMissing` → **`apiUnfulfilled`**，`schemaMissing` → **`apiMissing`**（新占位 = 应有协议地址但 i 文件不在盘）。
   - 新增两闸是**红线机械面**（`protocolForeignDep` = `use`/`import` 指向非协议文件；`protocolUndeclaredDep` = `use` 到的 `(目标元素, 名字)` 不在 `apis ∪ types`），error 档，落 pair 面；**射程 = 仅 TOML 收录集内的 i 文件**（与 `archi_api_format` 共用 `protocol_addresses(root)` 单点）。
   - `protocolUnlinked`（warn）：软性继承三条链接 S1 use/import · S2 `impl Ops for ()` / `satisfies` 见证 · S3 TS class 构造面认领；元素锚点、同词分指（message 点明缺哪条链接）。
   - `category` 八组重排：删 `constructor`、增 `protocol`、`schema` 改名 `api`（共 8 组）；`FixScope::Schema` → **`Api`**（线词 `schema` → `api`），`api_fix_scope` 12 行。
   - 预测性后果：按 D25 保持 2/25 接线，23 个未接线元素会各出 1 条 S1 的 `protocolUnlinked`（warn）——真实债读数而非缺陷。
5. **抽取与检查机制（D29 / D31 / D25）**
   - `scan` 不再跳过 `.i.*`（协议文件的 `use`/`import` 就是该元素声明的对外依赖）；`is_generated_file_name` 仍是命名判据单点，只是不当「跳过扫描」开关。
   - `extract` 拆两个集合：**实现导出集**（今天那份，**排除协议文件**，否则 `#[path] mod api_gen` 让协议自证）与**协议声明集**（只读协议文件），产物同构 `ApiSymbol`，判据零第二套比较器。
   - **写闸只查语法 + 命名（单文件，零模型）**：射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`；语法用既有 parser；命名 = trait 名 `Ops` / 有 `fn` 声明必有 `pub trait Ops` / `PascalCase`·`snake_case` / TS `public` 规则 / 文件内不得重名。跨文件与关系留给轮末 `archi_check`。回执「协议已校验」。
   - **接线保持 2/25（D25）**：`core/archi` / `infra/archi` 继续接，标准是 `cargo check` / clippy 干净；不新增 `#[path]` 接线、不做 85 处同名冲突的批量去重。
6. **`archi_api_format`（D15 / D16）**
   - IPC `archi_api_format(root) -> Result<ArchiApiWriteOutcome, String>`；agent 工具 `archi_contract(action = "format")` 取代 `"generate"`（`bootstrap` 退役）。
   - 输入 = TOML 收录集 `protocol_addresses(root)`（与两闸同源单点）× 规则管道 `format_source`（现在只 **R0 头注释块**；R1 use 归组 / R2 定义序 / R3 见证序在未来位）。
   - 幂等替换（有标记整段替换 / 无标记 prepend / 坏块 `ApiError::Contract`）；**缺盘不造**（由 `apiMissing` 判据报）；`unformatted = format_source(原文) != 原文`、`orphaned` = 盘上 `.i.*` 不在收录集（不删只报）。
   - 分层沿既有纪律：`core/archi/src/api/format.rs`（纯读盘零写盘）→ `infra/archi::api_artifacts::write_artifacts`（写盘单点）→ shell 薄包装。
   - 知识常量单点：Rust / TS 两段头注释文本是 `format.rs` 的常量切片（带 `{fqn}` / `{entry}` / `{stem}` 槽位）；`archi-knowledge.md` 不抄同一段话。
7. **生成面 → 对账（D28）**
   - 渲染 / 写盘 / 三差这套生成物机制整体退役；`archi_api_generate` 由 `archi_api_format` 取代；`archi_api_check` 出参 `{ meta, unformatted, orphaned }`；`bootstrap` 双草稿退役（「代码有协议无」由 `apiUndeclared` 给读数）。
   - 零 diff 门 → 对账门：`apiFindings` errors 非空即 `passed = false`（既有）；`unformatted` 非空 ⇒ 提示跑 `archi_api_format`（不写盘、不动 `passed`）。
   - `ArtifactWriter` 端口保留（`archi_api_format` 经它写盘，注入点不动）。
8. **DTO 与 UI（D18 / D30）**
   - `ArchiElement.api: Option<String>`（三态，与 `entry: Option<String>` 逐位同形）；`ApiStatus` 枚举退休；`ArchiApiRef` 删 `status` / `generatedPath`，`schemaPath` → **`apiPath`**（两字段：`contractPath` + `apiPath`，在盘才给串）；`paths::schema_*` → `paths::api_*`（30 处引用）。
   - `ArchiInterfaceAsset` 字段面保留、来源换 i 文件（`ops` / `classes` / `types` / `reexports` 来自协议声明集）；`categories` 删（schema 形状词汇没了）；`reexported_as` 改读祖先 i 文件或删；`abstract_note` 措辞改 i 文件版。
   - 接口页不删：`interface-detail.ts` 退役（「属性 / 签名」页签）；`interface-snippet.ts` pattern 改 native（op 在 `pub trait Ops` 块内找 `fn <name>(` + `///` 块）；「类型代码」改读 `apiPath`；「被引用」保留。
9. **知识落点分家（D14 / D33 / D34 / D35）**
   - 协议写法（作者须知）→ `archi-knowledge.md` 新增「TS 协议」+ Rust 协议节（含 T1–T9 踩坑点；体量重冻）；实现侧须知（接线 / 见证写法 / lint 陷阱 / 跨元素纪律）→ i 文件标准头注释（`archi_api_format` 写）。
   - `models/**/<叶段>.md` 保留（不动、不迁、不改名）；`docMissing` 照旧；`derive` 不要求也不限制；pub 可见性不做检查（否决 `protocolVisibility`，Rust 侧要就自己开 `unreachable_pub`）。

**明确不做（D12 / D25 / D26 / D32 / D33 / D34 / D35）**：本变更**不动数据面**——不删 35 份 `.schema.json`、不补 30 条 `api = "none"`、不重写 25 份既有 `.i.rs`、不首次刷头注释块、不删/不迁 `models/**/<叶段>.md`；不新增 `#[path]` 接线；不做 85 处同名冲突去重；新增协议判据不做 pub 可见性检查；不拆多轮（一轮 change，数据由用户在 change 之外修改）。

## 能力

既有能力**全部为修改**，无新增能力（十二个能力在 `openspec/specs/` 均有同名既有能力，不新建能力目录）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-api` | 修改 | 资产②载体从 `<叶段>.schema.json` 换成原生协议文件（地址由 TOML `api` 三态 / `entry` 派生）；schema 词汇与生成器整批 REMOVED；ADDED 三条原生约定（`trait Ops` / `export declare`）、红线 R1a / R1b / R2′、`archi_api_format`（TOML 收录集 × 规则管道 × R0 头注释块）、双集合抽取、对账与 `protocolUnlinked`；写闸 requirement 换语法 + 命名（单文件） |
| `desktop-archi-api-check` | 修改 | `ArchiApiFindingKind` 11 → 12 值（删 `apiRefMissing` / `apiConstructorDeclared`、增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`、改 `apiUnfulfilled` / `apiMissing`）；`category` 八组重排（删 `constructor`、增 `protocol`、`schema` → `api`）；十二判据求值顺序与档位 P1 / P3 / P4 成员随动；基线表与语料随动 |
| `desktop-archi-model` | 修改 | `api` 字段三态（省略 = 由 entry 派生 / `"none"` / 路径）；`DiagnosticKind::EntryOutsidePath` → `OutsidePath`（三字段同词，仍 11 值）；`duplicatePath` 增 `api` 槽；写面 warnings 的 `apiUnexpected` / `docMissing` 文案与判据随动 |
| `desktop-archi-drift` | 修改 | `apiWithoutPath` 换锚（api 有地址 ∧ path 空）；`FixScope::Schema` → `Api`（线词 `schema` → `api`）；`api_fix_scope` 12 行；看护配置 `checks` 封闭集 21 → 22（删 2 增 3）；`CheckError::Syntax` 承接协议文件语法错（不再是 schema JSON） |
| `desktop-archi-agent` | 修改 | `archi_contract` 只剩 `format`（`bootstrap` / `generate` 退役）；`archi_check` 的 `artifacts` 三槽换 `unformatted`（`mismatched` / `missing` 离场、`orphaned` 保留）；`archi_element.api` 三态与写工具描述；`archi-knowledge.md` 新增协议写法节与体量重冻；收口前自检与 `protocolUnlinked` 读数 |
| `desktop-archi-contract-panel` | 修改 | `archi_api_check` 出参 `{ meta, unformatted, orphaned }`；`archi_api_generate` → `archi_api_format`（「整理格式」交互 + 幂等文案）；两轴呈现与 `category` chip 八组；元素信息面板两路径（`contractPath` / `apiPath`）；抽屉删「属性 / 签名」页签、「类型代码」改读 `apiPath` |
| `desktop-archi-canvas` | 修改 | 右栏「文档」分段两路径（`schemaPath` → `apiPath`、`generatedPath` 分支删）；「公共面」分段载荷来源换 i 文件四数组、`categories` 随删；接口摘要 DTO 形变 |
| `desktop-archi-gate` | 修改 | `error` 档成员（P1 六项 → 含协议两闸，P3 `apiUnfulfilled`）与 `apiFindings` 词表随动；`schemaMissing` → 新 `apiMissing` / 旧 `apiMissing` → `apiUnfulfilled`；反馈取段 scope 名 `schema` → `api`；`CheckError::Syntax` 的范围换协议文件；结构诊断 11 类含 `outsidePath` |
| `desktop-ipc-type-bindings` | 修改 | `ArchiElement.api: Option<String>`；`ArchiApiRef` 删 `status` / `generatedPath`、`schemaPath` → `apiPath`；`ArchiInterfaceAsset` 形变（`categories` 删、`reexportedAs` 换源或删）；`ArchiApiCheck` 形状换（`unformatted` / `orphaned`）；`archi_api_format` 进场、`archi_api_generate` 离场；`ArchiApiFindingKind` 12 值 |
| `desktop-agent-execution` | 修改 | `write` / `edit` 写闸射程换文件名 `<主干>.i.rs` / `<主干>.i.ts`（命名判据，非 TOML 收录集）；判据换语法 + 命名（单文件）；回执「协议已校验」；跨文件与关系留给轮末 `archi_check` |
| `desktop-phase-prompts` | 修改 | dev-design / code-analyze 写协议（原生语言文件 + `archi_contract(action = "format")`）；implementation-generator 继承协议类型（协议文件定义类型，实现 `use` 它）；`schema.json` / `bootstrap` / `generate` 的死指代清除 |
| `repo-archi-model` | 修改 | 契约资产面陈述：`models/<分层目录…>/` 只住 `<叶段>.md`；协议文件随入口同级、地址由 TOML `api`（或 `entry` 派生）给出；`schema.json` 文档不再持有接口权威 |

不受影响（零改动，不列 delta）：`desktop-archi-file-tree`（`.md` / `.schema.json` 本来就被扩展名判据排除，`.i.rs` / `.i.ts` 是源文件照常入树）、`desktop-workspace-config`（工作区配置零变化）、`desktop-write-protection`（相位锁面 `<archi_dir>/models/**` 与相位表零变化）、`desktop-corpus-regression`、`desktop-explore-queries`、`desktop-notification-hub`、`workspace-layout-resolution`（`archi_*_dir` 派生不变）。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve` 一次取归属与一跳（7 个目录锚点：`crates/core/archi/src/api`、`crates/infra/archi/src`、`crates/infra/agent/src/sdk`、`src-tauri/src/commands/archi`、`src-tauri/src/bindings`、`src/views/architecture`、`src/types/generated`；7 个文件锚点：`parse/toml.rs`、`dto.rs`、`drift/report.rs`、`archi-knowledge.md`、`api_artifacts.rs`、`interface-detail.ts`、`bindings/mod_test.rs`），再经 `archi_detail` 核对三资产：**14 个锚点全部落在 6 个既有元素内**（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Desktop.Views.Architecture` / `Desktop.GeneratedBindings`），`coverage.unowned = 0`、`gaps.unowned = []`，**无候选新模块、无无主锚点**。各能力 `spec.md` 的 `## Module Contract` 另列三处代码落点，同经 `archi_resolve` 核归属：`crates/core/workflow/src/prompts/*` → `Backend.Core.Workflow`（package）；`crates/core/orchestration/src/{port,steps,run/walker}.rs` → `Backend.Core.Orchestration.Port` / `.Steps` / `.Run`（三个 module）；`packages/desktop/src/lib/ipc.ts` 等 → `Desktop`（package）——`matches` 全部 `element != null`、`unowned = 0`，无候选新模块；`repo-archi-model` 的 Module Contract 行是架构契约资产路径（`.dev-team/**`），不属任何代码模块元素。

**拓扑零改动**：本变更不新建元素、不新增 / 改动边、不改 `kind`；写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 当前 `status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空，`artifacts` 三列全空；存量 `apiEntryMissing` 30 / `docMissing` 23 / `schemaMissing` 21 / `apiUndeclared` 3 / `apiWithoutPath` 6 与 24 条 suppressed 在案，不顺手补）。**文档初稿：无（本变更无新建元素）**。

### 涉及模块

（下表十一个 FQN 是本提案涉及的模块全集；各能力 `spec.md` 的 `## Module Contract` 表列出的代码落点均归属这十一个模块之一——`desktop-phase-prompts` 的 `crates/core/workflow/src/**` 归 `Backend.Core.Workflow`，`desktop-archi-gate` 的 `crates/core/orchestration/src/{port,steps,run/walker}.rs` 分归三个 Orchestration 子模块，`desktop-ipc-type-bindings` 的 `packages/desktop/src/lib/ipc.ts` 等归 `Desktop` 包根；`repo-archi-model` 的 Module Contract 行是架构契约资产路径（`.dev-team/**`），不属代码模块。模块集合与本节一致。）

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：`api/schema.rs` 九道闸与 `x-` 词汇退役；`api/contract.rs` / `emit/**` 生成器退役；`api/check.rs` 判据面 12 值（删 2 增 3、改名 2）与 `category_of` / `FixScope` 映射；`api/extract/{rust,ts}.rs` 拆双集合（实现导出集排除协议、协议声明集只读 `.i.*`）；新增 `api/format.rs`（`protocol_addresses` + `format_source` + R0 头注释块常量）；`api/naming.rs` 新 `verify_protocol`（语法 + 命名）；`api/paths.rs` 的 `schema_*` → `api_*`、`generated_rel` 升格协议默认地址、`OutsidePath` / `duplicatePath` 三字段；`parse/toml.rs` `api` 三态；`drift/report.rs` 词表与 `FixScope`；`dto.rs` 投影改形；`scan/mod.rs` 读 `.i.*` | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Archi.md` 在案，本相位不更新） | 受影响键：`api::*`（`validate_schema` / `bootstrap` / `workspace_render` / `emit::*` 退役，新增 `format::*`）；`dto::ArchiApiRef` 形变、`ArchiInterfaceAsset` 形变、`ArchiElement.api` 换类型、`DiagnosticKind::OutsidePath`、`ArchiApiFindingKind` 12 值；`Archi.schema.json` 由实现相位重落，**本相位不写 `.schema.json`** |
| `Backend.Infra.ArchiRuntime` | 修改：`api_artifacts` 写盘单点承接 `archi_api_format`（`ArchiApiWriteOutcome` 沿用、`unformatted` / `orphaned` 计算面换源）；`runner` 的 `LocalArtifactGenerate` 随 `workspace_render` 退役一并处置（见风险）；`report.rs` 随 `FixScope` / 判据词表 | `./packages/desktop/src-tauri/crates/infra/archi/`（模型声明值） | 沿用 | 无（既有 `ArchiRuntime.md` 在案） | 受影响：`write_artifacts` 输入的应写集从 `render_all` 换 `format`；接口面留白 / 无可用契约，本相位不写 |
| `Backend.Infra.AgentRuntime` | 修改：`sdk/tools.rs` 写闸换语法 + 命名（射程 = 文件名 `.i.*`）；`sdk/mount.rs` 工具描述（`archi_contract(format)`、`archi_check` 的 `artifacts`、`archi_element.api` 三态、`archi_api_format` 提示）；`sdk/archi_tool.rs` 执行体（`archi_contract` 只剩 `format`；读面换 `unformatted` / `orphaned`）；`sdk/preclose.rs` 自检载荷；`archi-knowledge.md` 新增协议写法节 + 体量重冻 | `./packages/desktop/src-tauri/crates/infra/agent/`（模型声明值） | 沿用 | 无（既有 `AgentRuntime.md` 在案；`archi-knowledge.md` 是元素内知识资产、随实现改） | 无接口面键变化（工具描述面随动，非出线 DTO）；接口面留白 / 无可用契约 |
| `Backend.Shell` | 修改：`commands/archi/mod.rs` 新增 `archi_api_format` / `archi_api_format_inner`；`archi_api_generate` 退役；`archi_api_check` 出参换 `{ meta, unformatted, orphaned }`；`commands/mod.rs` 登记面；`bindings/mod_test.rs` 清单守卫随动 | `./packages/desktop/src-tauri/src/`（模型声明值） | 沿用 | 无 | 受影响：命令面 `archi_api_format` 进场 / `archi_api_generate` 离场 / `archi_api_check` 出参形变；该元素接口面留白 / 无可用契约，本相位不补写 |
| `Desktop.Views.Architecture` | 修改：`apiPath` 两路径（`schemaPath` → `apiPath`、`generatedPath` 分支删）；`api-panel.tsx` / `api-item-drawer.tsx` 删「属性 / 签名」页签、类型代码改读 `apiPath`；`interface-detail.ts` + test 退役；`interface-snippet.ts` pattern 改 native；`surface-items.ts` 仍读四数组、`categories` 随删；`architecture-node.tsx` 的 `docFilesOf` | `./packages/desktop/src/views/architecture/`（模型声明值） | 沿用 | 无（既有 `Views/Architecture.md` 在案） | 无（`api = declared` 且 schema 留白，维持留白；本相位不写 `.schema.json`——接口面留白 / 无可用契约） |
| `Desktop.GeneratedBindings` | 修改：生成物随 `bindings:export` 再生（`bindings.ts` / `bindings.zod.ts`） | `./packages/desktop/src/types/generated/`（模型声明值） | 沿用 | 无（`api = none` 元素） | 无接口面（`api = none`）；出线 DTO 面随 `ArchiApiRef` / `ArchiInterfaceAsset` / `ArchiElement.api` / `ArchiApiCheck` / `ArchiApiFindingKind` 再生 |
| `Backend.Core.Workflow` | 修改：`prompts/*.md` 的契约纪律句与接口面口径换原生协议（`.schema.json` / `bootstrap` / `generate` 零死指代）；`write/phase_table_test.rs` 等语料随动（`desktop-phase-prompts` 的 prompt 落点） | `./packages/desktop/src-tauri/crates/core/workflow/`（模型声明值） | 沿用 | 无（既有 `Workflow.md` 在案） | 无接口面键变化（提示词文本面随动，非出线 DTO）；接口面留白 / 无可用契约，本相位不写 `.schema.json` |
| `Backend.Core.Orchestration.Port` | 沿用：`ArchiCheckRunner` / `ToolCommand::ArchiCheck` / `ArchiCheckOutcome` 形状不变（`desktop-archi-gate` 的 port 与反馈边锚点） | `./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs`（模型声明值） | 沿用：零新增 / 改动边 | 无（既有 `Port.md` 在案） | 无（形状不变；接口面留白 / 无可用契约，本相位不写） |
| `Backend.Core.Orchestration.Steps` | 沿用：`step_archi_check_feedback` 只透传 `outcome.diagnostics`、反馈计数 `ARCHI_FEEDBACK_LIMIT` 不变（`desktop-archi-gate` 的反馈边锚点） | `./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs`（模型声明值） | 沿用：零新增 / 改动边 | 无（既有 `Steps.md` 在案） | 无（形状不变；接口面留白 / 无可用契约，本相位不写） |
| `Backend.Core.Orchestration.Run` | 沿用：`run/walker.rs` 反馈边只透传 `outcome.diagnostics`（`desktop-archi-gate` 的反馈边锚点） | `./packages/desktop/src-tauri/crates/core/orchestration/src/run/`（模型声明值） | 沿用：零新增 / 改动边 | 无（既有 `Run.md` 在案） | 无（形状不变；接口面留白 / 无可用契约，本相位不写） |
| `Desktop` | 修改：消费面与语料的载荷换形——`lib/ipc.ts` 键遍历自动覆盖 `archiApiFormat`；`lib/ipc-contract.test.ts` / `lib/bindings.zod.check.ts` 载荷语料换 `ArchiApiCheck` 新形状与 `ArchiApiRef` 两字段（`desktop-ipc-type-bindings` 的消费面落点） | `./packages/desktop/src/`（模型声明值） | 沿用：零新增 / 改动边 | 无（`Desktop.md` 不在盘，`doc` 缺口属存量债，本相位不补写） | 无（前端元素按 D12 无协议面、`api` 缺省由 D24 静默；接口面留白 / 无可用契约，本相位不写 `.schema.json`） |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Foundation` | 架构域目录派生的既有形状不改（`archi_models_dir` / `archi_graph_model_dir` 仍复用；协议落点公式在 `core/archi` 的 `paths`，不进 layout） |
| `Desktop.Views.Changes` | 详情页仅以 `<ArchitecturePanel root mode="incremental" />` 挂载画布，入参契约与挂载语义不变 |
| `Desktop.Views.Changes.Flow` | 运行控制仅以 `<ArchitecturePanel root mode="incremental" />` 挂载画布，入参契约与挂载语义不变 |
| `Backend.Core.Config` | 工作区配置 `KNOWN_KEYS` / `config.schema.json` 镜像零变化（`config.json` 管执行，不动） |

## 验收标准

- **AC-1 协议形态与原生约束**：Rust 协议 = `pub trait Ops`（方法写 `-> impl Future<Output = T> + Send`）+ `impl Ops for ()` 见证 + `#[path = "<入口主干>.i.rs"] pub mod api_gen;` 接线；TS 协议 = `export declare function/const/class`（成员显式 `public`、constructor 不写 `public`）+ `satisfies typeof apiGen.<名>` 见证 + `import type * as apiGen from './x.i'`；全仓三条约定（`Ops` / `impl Ops for ()` / `#[path]` 接线）之外零新增约定；`naming::verify_protocol` 对负向形态（trait 名非 `Ops`、有 `fn` 无 `pub trait Ops`、文件内重名、TS `declare async` / 缺 `public`）逐条 Err 且零落盘。（回溯补记 · 用户裁决：本仓当前桌面端运行旧生成器，协议面按旧规则生成物形态落地——`pub type <F> = fn(…)` + `const _: <F> = super::<name>;` 见证 + `$defs` 类型副本；A 形态 `pub trait Ops` / `impl Ops for ()` 不在本轮验收面）
- **AC-2 红线可机械判**：`protocolForeignDep`（协议 `use`/`import` 指向非协议文件）与 `protocolUndeclaredDep`（`use` 到的 `(目标元素, 名字)` 不在 relation `apis ∪ types`）两闸为 error 档、落 pair 面、**射程 = TOML 收录集内的 i 文件**（盘上非收录集的 `*.i.*` 零 finding）；两闸与 `archi_api_format` 共用 `api::format::protocol_addresses(root)` 单点（源码内零第二份遍历）；R2′ 由写闸 + 抽取器（协议声明集不读实现文件）+ 编译期共同守。
- **AC-3 `api` 三态与越界 / 重复**：`parse/toml.rs` 的 `api` 接受省略 / `"none"` / 单条源文件路径三态（等价 `entry` 形态校验：`invalidValue`）；默认地址 = `generated_rel(entry, kind)`（`<入口目录>/<入口主干>.i.<ext>`）；`DiagnosticKind::OutsidePath` 覆盖 `path` / `entry` / `api` 三字段（`message` 必点名字段）、`DiagnosticKind::ALL` 仍 11 值；两元素同协议地址 ⇒ `duplicatePath`（`message` 点名 `api` 槽）；`entry = "none"` ∧ `api` 省略 ⇒ 零 finding；本仓 30 个无 `entry` 前端元素零 `outsidePath` / 零 `apiMissing`。
- **AC-4 判据词表 12 值**：`ArchiApiFindingKind::ALL` 恰 12 值 = `apiEntryMissing` / `apiUnexpected` / `apiUnfulfilled` / `apiUndeclared` / `apiRelationMismatch` / `apiShadowing` / `apiNestedCrossCrate` / `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `docMissing` / `apiMissing`；`apiUndeclared` 只报非 Function、`apiUnfulfilled` / `apiMissing` 语义（旧 `apiMissing` / 旧 `schemaMissing`）；`apiConstructorDeclared` / `apiRefMissing` 在枚举、`ALL`、`as_str`、豁免键表、语料内零命中；`category` 八组（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`）无空组；`FixScope::Api`（线词 `api`）与 `api_fix_scope` 12 行穷尽对拍；`protocolUnlinked` 恒 warn（不抬 `passed`）。
- **AC-5 双集合抽取**：`scan` 不再跳过 `.i.*`；`extract` 产「实现导出集」（**不含协议文件里的符号**）与「协议声明集」（只读协议文件；Rust 读 `pub trait Ops` 方法 + `pub struct/enum/type`，TS 读 `export declare` + `interface/type`；`impl Ops for ()` / `satisfies` 记为见证）两集，同构 `ApiSymbol`；`#[path] mod api_gen` 不再让协议自证（`apiUnfulfilled` / `apiUndeclared` 对已接 2 份读数稳定）；本仓 25 份既有 `.i.rs` 读入后零新增元素间边（既有只有 `use std/serde`）。
- **AC-6 `archi_api_format` 与对账**：`archi_api_format(root) -> Result<ArchiApiWriteOutcome, String>`（`archi_api_format_inner`）；agent 工具 `archi_contract(action = "format")`（动作封闭，`bootstrap` / `generate` 回 `is_error`）；`format_source` 规则管道现在只 R0（头注释块标记围栏），有标记整段替换 / 无标记 prepend / 坏块 `ApiError::Contract`，幂等（连续两次第二次 `written = []`、mtime 不动）；**缺盘不造**；`archi_api_check` 出参 `{ meta, unformatted, orphaned }`（`mismatched` / `missing` 零命中，`orphaned` 不删只报）；写盘单点仍只在 `crates/infra/archi/src/api_artifacts.rs`；`core/archi` 零 `fs::write` / 零 `std::process`。
- **AC-7 写闸与轮末检查**：`write` / `edit` 写闸射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（不读模型、不按 TOML 收录集判）；判据 = 语法（`syn::parse_file` / oxc Parser）+ 命名（`verify_protocol`）单文件，失败 `Err` 带 `file:line` 且零落盘；成功回执「协议已校验」；跨文件判据（`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `apiUnfulfilled` / `apiUndeclared` / `unformatted`）不在写闸执行，由 `archi_check` / `archi_api_check` 轮末报。
- **AC-8 DTO / UI 换面**：`ArchiElement.api: Option<String>`（三态，`ApiStatus` 零命中）；`ArchiApiRef { contractPath, apiPath }`（`status` / `generatedPath` / `schemaPath` 零命中）；`ArchiInterfaceAsset` 四数组来自协议声明集、`categories` 零命中、`reexported_as` 改读祖先 i 文件或删；接口页不删：`interface-detail.ts` + test 删除、`interface-snippet.ts` pattern 改 native、`api-item-drawer` 删「属性 / 签名」页签；`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `archiApiFormat`、`archiApiGenerate` 零命中、`ArchiApiFindingKind` 12 值；`bindings/mod_test.rs` 清单守卫随动。
- **AC-9 漂移 / 门禁 / 提示词**：`apiWithoutPath` 换锚（api 有地址 ∧ `path` 空，`message` 措辞改「i 文件」）；`checks` 封闭集 22 值（删 `apiConstructorDeclared` / `apiRefMissing`、增 3 协议判据）且 arity 校验随动；`CheckError::Syntax` 承接协议文件语法错（schema JSON 不再是输入）；`desktop-archi-gate` 的 error 档成员、反馈取段 `FixScope::Api` 与 `schemaMissing` 改名随动；三份 planner prompt 与 `implementation-generator` 契约纪律句改为原生协议口径（`.schema.json` / `bootstrap` / `generate` 零死指代）；`repo-archi-model` 的契约资产面陈述改 `models/` 只住 `.md`、协议随入口同级。
- **AC-10 知识分家与体量**：`archi-knowledge.md` 新增「协议写法」（Rust `trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9 踩坑点）且 `archi_knowledge_test.rs` 的骨架 / 全文体量锚按实测同批重冻；实现侧须知只出现在 `api/format.rs` 的两段头注释常量与 i 文件头注释（单一来源，MUST NOT 在知识里抄第二份）。
- **AC-11 数据面零改动与版本纪律**：35 份 `.schema.json` 一份不删、`models/**/<叶段>.md` 零改动、模型声明文件逐字不动（零新元素 / 零新边 / 零 `kind` / 零 `api` 补写）、25 份既有 `.i.rs` 不重写（除已接 2 份按编译需要的最小修复）、不新增 `#[path]` 接线（**两条最小例外（D-10）：① 模型 `AgentRuntime→Core.Archi` 的 `apis` 删已退役名 `ApiStatus` 一名；② 未接线 `src-tauri/src/lib.i.rs` 两行 op 名对齐 `ArchiApiGenerate` → `ArchiApiFormat`**；其余数据面仍零改动）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动；`openspec/specs/desktop-archi-api` 等 delta 归档合并时不丢无关 requirement。（回溯补记 · 用户裁决：`Backend/Core/Archi.schema.json` 与 `Backend/Shell.schema.json` 两份随新契约重写（不删）；其余 33 份零改动、零删除）

## 风险

- **`ApiGenerate` 步与 `ArtifactGenerateRunner` 的处置未在 explore 裁定**：`desktop-change-orchestration`「ApiGenerate 步接线与确定性生成」与 `infra/archi` 的 `LocalArtifactGenerate` 委派 `workspace_render`（本变更退役面）。可行处置有两种——把该步改指 `archi_api_format`（`StepNode::ApiGenerate` 语义换「整理协议格式」）或整步退役；`desktop-workflow-write-face` 的相位表 step 序列也随之。属跨能力设计判断，本相位**不出 delta、不代裁**，交 design 相位裁决后同批补 `desktop-change-orchestration` 与 `desktop-workflow-write-face` 的 delta。
- **`api = "none"` 语义变宽后存量读数**：语义从「本模块无 API 面（永久）」变为「显式标记尚未定义 i 文件（暂时后退按钮）」；`api = none` 而 i 文件在盘判 `apiUnexpected`（error 档 Contradiction），本次数据面不动（D26），但存量 schema 在盘不会被当 i 文件读 ⇒ 过渡期零命中；D24 依赖「无 `entry` ⇒ 派生不出协议地址 ⇒ 静默」，若将来给 30 个前端元素补 `entry`，`apiMissing` 会立刻成批出现（warn）。
- **两个已有已接线的 2 份 `.i.rs` 需要最小修复**：`crates/core/archi/src/lib.i.rs`（11 见证）与 `crates/infra/archi/src/lib.i.rs`（3 见证）当前是 `pub type <F> = fn(…)` 旧形态（生成物语义）。本变更下它们是**协议**文件，若照新抽取面读（Trait `Ops` / `pub struct/enum/type`）会读不到旧 `pub type`；实现批须按 D25「已接的以能通过编译为准」决定最小改法（补 `pub trait Ops` + 见证 / 或按新协议重写这两份），其余 23 份只作为声明面资产不进编译，读数为判据面唯一守卫。
- **未接线 23 元素的 `protocolUnlinked` 噪声**：D25 保持 2/25 接线 ⇒ 23 个有协议地址的元素各出 1 条 S1 `protocolUnlinked`（warn）。这是真实债读数，不是缺陷；若后续嫌噪声可裁「未接线不报 S1」，本轮照报。
- **协议文件落进源码树后的写权与相位锁**：协议地址 `<入口目录>/<入口主干>.i.<ext>` 在 `path` 覆盖内（源目录），而相位锁护的是 `<archi_dir>/models/**`。本变更数据不动（既有协议/生成物在源树早已存在），但数据面清理后「实现相位不改协议」的保护将失去机械面——属后续 change（`desktop-write-protection` 不在本轮 delta）。**本相位不改相位锁**。
- **信息缺失三项已接受（D13）**：L1 可选/可空四象限 → `Option<T>` 单轴（716 字段）；L2 参数 / 返回级说明无原位（133 + 53，文本行内 `//` 或折进方法 `///`）；L3 `default` 1 处 + 真数值界 6 处（注释或 newtype）。接受即本轮不新增判据、不在协议里补机器位。
- **Rust / TS 实测依赖工具链版本**：RPITIT `-> impl Future<Output = T> + Send` + impl 侧 `async fn` 的零告警结论基于 rustc 1.95 / edition 2021；`satisfies` / TS1040 / TS6133 结论基于仓内 tsc 配置。实现批若升级 rustc / tsc 须重跑同一实测样例（`explore.md` §10 速查表）。`#[path]` 是字面量恒为同目录文件名，等值性由 `paths_test` 断言。
- **同名冲突 85 处不在射程**：12 份 `.i.rs` 与宿主撞名（`orchestration/port.i.rs` 34 处等）本变更不处理（D25：不新增接线，冲突不会爆；已接 2 份无冲突）。
- **`pub` 可见性不做判据（D35）**：`protocolVisibility` 已否决；`protocol` 组三成员已含 `protocolUnlinked`，词表锁定 12 值；可见性写错由编译器（已接 2 份）或 `unreachable_pub`（若仓内自行开启）兜——本仓目前 `[lints]` 零配置、`unreachable_pub` 全仓零命中，**不新增**。
- **`archi-knowledge.md` 体量锚会撞**：现在骨架 / 全文门限 9020 / 9209 B，加「协议写法」节必须重冻并压字；`archi_knowledge_test.rs` 的精确断言与门限文案同批更新，MUST NOT 抬锚。
- **本相位架构写面只有登记预测**：拓扑零改动、无新建元素 ⇒ 不落 `archi_element` / `archi_relation`、无文档初稿；`Backend.Shell` / `Desktop.GeneratedBindings` 的 doc / schema 缺口属存量债，**MUST NOT 在此补写**；`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` 的 `.schema.json` 留在实现相位重落（本相位不写契约资产，接口面留白 / 无可用契约）。
- **过渡期「死文件」**：35 份 `.schema.json` 落盘仍在，schema 子系统退役后它们不再是任何判据的输入（`apiUnexpected` 的新定义是「`api = "none"` 而 **i 文件**在盘」），只是死文件，等数据清理；不构成回归也不得被新旧判据双读。
