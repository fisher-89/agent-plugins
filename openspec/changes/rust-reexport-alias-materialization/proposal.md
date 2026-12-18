# 提案：Rust 取数器 reexport 别名物化 + op reexport 契约词汇

## 问题

**同名消歧无落点**：Rust 层级模块命名空间天然不冲突（`orchestration::ask::validate` 与 `orchestration::finish::validate` 各自合法），但契约 `properties` 的平铺键空间只能容一个 `validate`。`core/orchestration/src/lib.rs` 的现存注释是实证——因为三个名字同名，ask 的 `description` / `parameters` / `validate` 不进根再导出，消费方只能走 `ask::` 路径。三种消歧位置里只有「重导出点改名」（`pub use ask::validate as ask_validate;`）能保留模块内自然名，但取数器今天不支持它：

- `flatten_use_tree` 的 `Rename` 叶只 push 别名、原路径丢了；`collect_reexports` 只扫 crate 根、只把**已有同名**符号升 `External` ⇒ `pub use ask::validate as ask_validate;` 在导出集里不存在（`apiMissing` error）。
- 模块 entry 的 reexport 不被采集（`collect_reexports` 不下沉）；父 / 上级模块设计 reexport 无采集面；边界命中的模块整棵跳过，指向它的别名解析不到。
- `walk_items` 对内联 `mod` 双递归（同一 `pub fn` 抽两次）是顺带要清的已知缺陷。

**契约词汇没有「父以别名 reexport 子元素 op」的写法**：`properties.<k>` 只认 `{ "x-function": … }` 或本地 `{ "$ref": "#/$defs/<名>" }`；跨元素只认 `$defs` 透传 `#/$defs/<名>`。`properties.<别名> = { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }` 无处可写；写闸也没有「别名撞构造器名」的拦截面。

**接口面展示缺口**：`ArchiInterfaceAsset.ops` 只收带 `x-function` 的键，op reexport 键在 `archi_detail` 与架构页公共面里看不见；抽屉「属性 / 签名」页签对 `$ref` 形态显示占位「接口定义中无该条目」；`Ask.validate` 被父以 `ask_validate` 再导出后，观察 `Ask` 时 `validate` 的引用数为 0（父子层级不算依赖），会被误读为无人使用。

**遗留债**：`.dev-team/architecture/config.json` 三条 `apiRelationMismatch` 豁免（① AgentRuntime→Orchestration：`ask` / `finish` / `BoxTurnFuture`；② ArchiRuntime→Orchestration：`MAX_REPORT_CHARS` / `BoxToolFuture`；③ ChecksRuntime→Orchestration：`BoxToolFuture`）。能力轴只有第一条（as 别名）本轮覆盖；其余两条分别缺 `Item::Type` 抽取与常量位，留档。

## 提案

三块规则能力 + 一块展示面，判据语义零改动：

1. **Rust 取数器（`api/extract/rust.rs`）**：`walk_modules` 线程携带逻辑模块路径（child = 父路径 + `mod` ident，内联 mod / `mod op;` 文件 / `#[path]` 文件三形态同一拼法），建 `Collected.modules` 模块表与 `use_facts` 表；`walk_items` 加 `descend_inline: bool` 清内联 mod 双递归（`extract_file` → true，`extract_crate` / `walk_modules` → false）；`flatten_use_tree` 的 `Rename` 叶产 `UseFact`（原路径段保住）；收集完成后一趟 `resolve_aliases`：路径归一（`crate::` / `self::` / `super::` / 前导 `::` / 裸路径）+ 最长模块前缀 + exports 命中 + 别名链不动点（visited 防环），只对 `Rename` 叶做**物化**（克隆目标符号：`name = 别名`、全 kind、`owner = None`、`file`/`line` 取目标定义处、visibility 三判定 TestOnly / External / CrateOnly）；解析失败静默跳过（零 finding、零 panic）；边界命中（后代元素）的模块只读登记自由符号名字表供别名解析查（符号不并入父导出集，B1 的前置）。Name 叶维持按名升格（Name 叶路径解析移出本轮，见独立文档）。`check.rs` `undeclared` 名字去重。
2. **op reexport 契约词汇（`api/schema.rs` / `contract.rs` / `check.rs` / `naming.rs` / `mod.rs` 等）**：`properties.<别名>` 允许 `$ref` 指向同 crate 子元素 schema 的 op——`"<相对前缀><叶段>.schema.json#/properties/<op>"`，文件部分逐字等于 `ref_relative`（`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖），fragment 固定 `#/properties/<op>` 且 `<op>` 过 `is_identifier`；只在 `properties` 导出位接受，`$defs` 透传仍只认 `#/$defs/<名>`；写闸对 op 指针分支加构造器名拒收（`is_constructor(别名)` ⇒ `ApiError`，专用文案点名名字与出路）；`Contract` 投影 `op_reexports: BTreeMap<String, OpReexport>` 与 `ContractOp.reexport: Option<OpReexport>`（`signature: {}`）；predicate `is_op_reexport` 单点（写闸 / 装载 / naming / check / emit / dto 共用）；`naming.rs` 伴生名 declared 收集排除 op reexport 键；`mod.rs` `module_refs` 目标来源加 `op_reexports.target_fqn`；`check.rs` `cross_file_refs` 扩到 `properties` 层外部 `$ref`，`apiRefMissing` 目标 `public_surface` 该键类别须 Function；判据语义（`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / `severity` / `category_of`）零改动。
3. **生成物 + 知识面**：`.i.rs` op 段对 reexport op 出 `pub type AskValidate = crate::ask::Validate;`（`module.module_path` 查表缺席 → `// 透传自 …` 注释降级；见证 `const _: AskValidate = super::ask_validate;` 不变；无子元素（同 element）场景退化为常规函数类型别名 + 见证）；`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`（specifier 缺失 → 注释降级）；`archi-knowledge.md` 补 reexport 形态两句（体量四数同批重冻，门限 9020 / 9209 与派生段 189 B 不动）；`check.rs` `remedies` 的 Rust `missing_functions` 出路句追加「父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集」。`mount.rs` 的 `archi_contract_definition` 不改。
4. **接口面展示（一跳别名，不做递归透传）**：`dto::interface_asset` 把 op reexport 键收进 `ops`（共享 predicate）；`ArchiInterfaceAsset` 增 `reexportedAs: ArchiReexportAlias[]`（`{ name, element, alias }`，只扫本元素 FQN 的父链、不扫全仓、不跑 `load_contracts`、只有一跳）；架构页公共面 function 组自动含 op reexport 条目；行「被引用」列在 0 引用且有 `reexportedAs` 时改呈再导出徽章（`再导出 → <element>.<alias>`）；抽屉「被引用」页签显示 `无直接引用；经 <element>.<alias> 再导出`，导出方可点跳元素；抽屉「属性 / 签名」页签新增 `function-ref` 支：顺 `$ref` 读子 schema 的 `x-function` 用 `functionView` 渲真签名并附 `透传自 <target>`，读不到降级 `透传引用 <target>`。**不做**递归「有效被引用」（`surface-usage.ts` / `surface-items.ts` 零改动；多查一个节点由界面 / agent 自行发起）。

**明确不做**：不改判据语义（`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / `severity` / `category_of` 零改动，`apiRefMissing` 只扩射程）；不改架构模型 / 契约 schema / 导出代码（D3 全 kind 物化接受的三条 warn 不动，release 后检出再议）；不做 Name 叶路径解析（D2 独立文档）；不做 `Item::Type` 抽取、不做 const 符号；不改 `mount.rs` 的 `archi_contract_definition`；Orchestration 六个根名与消费侧迁移属第二轮「另行设计」，本轮不补其契约。

## 决策

关键决策与被拒备选（D1–D4 编号沿用 explore 决策表；每条决策都给理由与被拒备选，供后续相位引用）：

| # | 决策 | 理由 | 被拒备选 |
|---|---|---|---|
| D1 | `walk_items` 加 `descend_inline: bool` 清内联 mod 双递归（`extract_file` → `true`；`extract_crate` / `walk_modules` → `false`）；钉点 `inner.len() == 2 → 1` | 同一 `pub fn` 被同一文件抽两次是已知缺陷；模块路径表与别名物化入场前先清理，符号集不重不漏、`direct` 下标稳定 | 保留双递归（同一符号两份，物化克隆与 exports 登记都会重复命中） |
| D2 | Name 叶路径解析移出本轮（独立文档 `.dev-team/explores/rust-extractor-name-leaf-path-resolution.md`）；本轮只做 Rename 叶物化，Name 叶维持 `upgrade_reexported` 按名升格 | 21 个链式叶 / 38 条中间模块 `pub use` 有独立成本与分期，不把本轮能力面拖进链式改造；Rename 叶是「重导出点改名」消歧的直接承载 | 本轮同时切 Name 叶路径解析（验证面翻倍、范围失控） |
| D3 | 全 kind 物化；接受三条 `apiUndeclared` warn（Archi `DiagnosticKind` / `Report`、Workflow `BootstrapProject`）；不改架构模型、不改导出代码，release 后按检出再议 | 物化不区分 kind 才是完整语义；导出集只增不减 ⇒ `apiMissing`（error）不可能新增；三条 warn 均为 P2 恒 `warn`、不抬 `passed` | 物化只做 Function（kind 分叉、留半截语义）；同批改模型 / 导出代码消 warn（把规则改动与模型债混批） |
| D4 | 物化符号 `file` / `line` 取**目标定义处** | 与 TS 继承成员同口径；别名不是新定义点，指回真身才可导航 | 取 `pub use` 语句所在行（名字双处，导航落到非定义点） |
| D5 | 消歧位置拍板「重导出点改名」：`ask.rs` 留 `pub fn validate`，根写 `pub use ask::validate as ask_validate;` | 模块内自然名保留，对外名由入口文件设计（同名消歧是第一个用武之地） | 定义点改名（模块内自然名消失）；根转发函数（名字双处、违反「唯一落点」模块 doc）；改判据吃 `owner` 限定名 / 改关系名单（`is_identifier` 拒 `::`；0.7.93 删名 → 0.7.95 恢复的前车之鉴） |
| D6 | 解析失败**静默跳过**（目标模块不在表 / 目标名不在 exports / 跨 crate 别名）：零 finding、零 panic | 与 TS 闭包「解析不到跳过」同口径；方向安全——漏解析只是少报 / 少升、不假红（`apiMissing` 只看存在性、`apiUndeclared` 只数 External）；跨 crate 别名（`orchestration/state.rs` 的 `EdgeKind`）不在本轮能力 | 解析失败报 finding（取数器没有 finding 通道；跨 crate 别名会成恒红噪声） |
| D7 | 边界命中（后代元素）的模块**只读登记自由符号名字表**供别名解析查，符号不并入父导出集 | B1 落地到真实父子元素场景的前置——`nested_boundaries` 整棵跳过会让父 `pub use ask::validate as ask_validate;` 解析不到 ⇒ `apiMissing`（error） | 边界整棵跳过（原状，B1 在真实父子元素上不可用）；把子元素符号并入父导出集（破坏元素边界与 `apiUndeclared` 口径） |
| D8 | 新增 op reexport 契约词汇（B1，唯一形态）：`properties.<别名> = { "$ref": "<相对前缀><叶段>.schema.json#/properties/<op>" }`；文件部分逐字等于 `ref_relative`（`verify_ref_prefix` 自动覆盖），fragment 固定 `#/properties/<op>` 且 `<op>` 过 `is_identifier` | 唯一写法、单点 predicate `is_op_reexport`（写闸 / 装载 / naming / check / emit / dto 共用）；`$defs` 透传继续只承担类型复用 | `#/<op>` 根级指针（根上无此键）；`#/$defs/<名>` 挪作 op 别名（类型透传与 op 别名共用一种 fragment → 两义）；在 `$defs` 层也接受 op 指针（两套词汇混成第二份真相） |
| D9 | op 指针**只在 `properties` 导出位接受**；`$defs` 条目或值位出现即 `ApiError`；`$defs` 透传仍只认 `#/$defs/<名>`（`walk_refs` / `is_external_ref` 射程不动） | 导出面与形状库两个键空间职责分离——`$defs` 是类型复用、`properties` 是导出；判据射程不扩进形状库 | 全文件任意位接受 op 指针（第二词汇渗进形状库，写闸与判据射程失控） |
| D10 | 写闸 `verify_shape` 的 op 指针分支**拒构造器名别名**：`is_constructor(别名)` ⇒ `ApiError` 专用文案（点名名字与出路），不落 `apiConstructorDeclared`；目标 op 自身是构造器名不新增规则（子侧 `apiConstructorDeclared` 兜住） | reexport 把禁区检查对象从函数真名解耦成父侧别名键（别名自由起名、文案须自足）；过滤面一致跳过会造无见证、无类型别名、无签名检查的隐形导出 | 静默跳过（造隐形导出）；只靠既有 `apiConstructorDeclared`（文案误导修法——作者并没声明构造器；撞名后 `declared_ops` / `missing_contracts` / `apiUndeclared` / `companion_map` 一致跳过）；对目标 op 名字加判（`#/properties/<op>` 天然指不到 `$defs.<C>.x-constructor`） |
| D11 | 生成形态（B2）：`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`（witness 不变）、`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`；查表缺席 → `// 透传自 …` 注释降级；同 element 场景退化常规函数类型别名 | rustc 实测：`pub use ask::Validate as AskValidate;` 吃 E0365（module 档 `pub(crate) use api_gen::*;` 可见性）；`#[path = "ask.i.rs"] mod ask;` 吃 E0428（入口已有 `pub mod ask` 重名 + 二次包含造两套类型）；`pub type` 与既有 `$defs` 透传同源 | 上列两种被 rustc 拒的写法（E0365 / E0428） |
| D12 | 依赖可见性走**一跳别名**：`ArchiInterfaceAsset.reexportedAs`（只扫本元素 FQN 的父链、不扫全仓、不跑 `load_contracts`、不做不动点），0 引用且有别名时界面改呈再导出徽章 + 导出方可点（多查一个节点由界面 / agent 自行发起）；属性 / 签名页签 `function-ref` 顺 `$ref` 读子 schema 显真签名 | 数据是一等事实（可被 agent / UI / 后续判据各自消费），无递归、无新判据；0 引用 ≠ 无人使用，徽章 + 可点别名消除误读 | 递归「有效被引用」（`surfaceUsage` 合并调用方 + 多跳不动点 + 环防 + 排序联动——复杂度不成比例、收益只是省一次点击）；把关系声明改写到子元素（吃 `undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration`） |
| D13 | 判据语义零改动（`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / `severity` / `category_of` 不动）；唯一射程变化是 `apiRefMissing` 扩到 `properties` 层外部 op 指针并判目标类别须 Function；`apiUndeclared` 名字去重（`Report / Report` → `Report`） | 判据是已定稿的封闭词汇；本变更只加表达力、不改判定口径；去重是呈现修正（同名两处只报一次），不改触发条件与档位 | 新增「别名未声明」类判据或让 `apiMissing` 认别名（`ArchiApiFindingKind` 封闭十一值；别名是展示 / 导航事实，不是新判据） |
| D14 | `mount.rs` 的 `archi_contract_definition` **不改**；`crates/core/workflow/src/prompts/*.md` 不改 | 六句描述有 `mount_test` 守、收益低；prompts 只有「接口定义是手写真相」纪律句、无形态教学 | 把 op reexport 形态写进工具描述 / prompts（第二份真相，且描述面有既有断言守） |
| D15 | 知识面与出路句同批更新：`archi-knowledge.md` 补两句 reexport 形态并重冻体量四数（门限 9020 / 9209 与派生段 189 B 不动）；`remedies` 的 Rust 出路句追加 `pub use <mod>::<原> as <别名>;` 句；写闸错误文案扩成三形态出路 | 知识骨架与出路句是 agent 发现新写法的唯一入口；体量贴近门限须压字并同批重冻（MUST NOT 抬锚、MUST NOT 删七段任一） | 只改规则不改知识 / 文案（agent 无从发现新写法）；只改知识不重冻体量锚（门限失真） |

## 能力

既有能力全部为**修改**，无新增能力（全部在 `openspec/specs/` 有同名既有能力）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-api` | 修改 | 契约词汇第四落点（op reexport 外部指针）与写闸；Rust 取数面模块路径表 + Rename 叶物化 + 边界名字表；`Contract` / `naming` / `mod` 投影；两渲染器；`dto` ops 收集。三条 MODIFIED（引用与命名规则 / 关键字集与错误面 / 装载校验与写闸）+ 两条 ADDED（Rust 取数面 / op reexport 词汇） |
| `desktop-archi-api-check` | 修改 | `apiRefMissing` 射程补 `properties` 层外部 op 指针 + 目标类别须 Function；声明集含 op reexport 键；`apiUndeclared` 名字去重；`apiMissing` Rust 出路句补 reexport 别名分支（判据语义与词汇零改动） |
| `desktop-archi-agent` | 修改 | `archi_detail` 的 `assets.interface`：`ops` 扩到 op reexport、新增 `reexportedAs` 一跳别名；`archi-knowledge.md` 补 reexport 形态并重冻体量锚 |
| `desktop-archi-canvas` | 修改 | 公共面分段：function 组含 op reexport、0 引用再导出徽章；抽屉被引用页签 alias 可点；属性 / 签名页签 `function-ref` 顺 `$ref` 读子 schema |
| `desktop-ipc-type-bindings` | 修改 | 出线 DTO 面：`ArchiReexportAlias` 新类型 + `ArchiInterfaceAsset.reexportedAs` 字段、`DTO_TYPES` / `ARCHI_DTO_TYPES` 各 +1、`bindings.ts` / `bindings.zod.ts` 再生、零新命令 |

不受影响（零改动，不列 delta）：`desktop-archi-drift`（判据词汇与报告结构不变）、`desktop-archi-contract-panel`（两轴 / 五态 / chip 数据驱动）、`desktop-archi-model`（模型格式与结构诊断不动）、`desktop-phase-prompts`、`desktop-write-protection`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve`（15 个文件 → 4 个元素，`owned = 15 / unowned = 0`）与 `archi_detail` 核对覆盖后，全部落在既有元素内、零候选新模块：

- `crates/core/archi/src/api/**`、`dto.rs` → `Backend.Core.Archi`
- `crates/infra/agent/src/archi-knowledge.md`、`sdk/mount.rs` → `Backend.Infra.AgentRuntime`
- `views/architecture/**`（`api-panel.tsx` / `api-item-drawer.tsx` / `interface-detail.ts`）→ `Desktop.Views.Architecture`
- `crates/core/orchestration/src/lib.rs` → `Backend.Core.Orchestration`（仅样板与债参照，本轮不改，见「禁止修改模块」）

**拓扑零改动**：本变更不新建元素、不新增 / 改动边（所有改动在元素内部；新读面 `reexportedAs` 依赖既有跨元素事实、不新增模型边）。写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 当前无 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列全空。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：Rust 取数器（模块路径表 + Rename 叶物化 + 边界名字表 + `descend_inline`）、契约词汇与写闸（op 指针 + 构造器名拒收）、`Contract` / `naming` / `mod` 投影、两渲染器、`dto` 接口摘要 | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Archi.md` 在案，不在本相位更新） | 受影响键：`ArchiInterfaceAsset.ops` 收集扩到「`x-function` ∨ op reexport」；出线新类型 `ArchiReexportAlias` 与字段 `ArchiInterfaceAsset.reexportedAs`；契约资产新增 `$defs.ArchiReexportAlias` 与对应字段。接口定义形状由实现相位落 `.schema.json`，本相位不写 |
| `Backend.Infra.AgentRuntime` | 修改：`archi_detail` 读面（interface 摘要消费 op reexport 与 `reexportedAs`）+ 知识骨架 `archi-knowledge.md` 补 reexport 形态并重冻体量锚 | `./packages/desktop/src-tauri/crates/infra/agent/`（模型声明值） | 沿用 | 无（既有 `AgentRuntime.md` 在案） | 受影响面：`archi_detail` 经 `dto` 单点投影的 `assets.interface` 新增 `reexportedAs` 字段（工具响应，非出线 DTO 的既有边界不变）；`archi-knowledge.md` 两处形态句 + 体量四数重冻（非接口面） |
| `Desktop.Views.Architecture` | 修改：公共面分段（function 组收 op reexport、0 引用再导出徽章）、抽屉（被引用页签 alias 可点、属性 / 签名页签 `function-ref` 顺 `$ref` 读子 schema） | `./packages/desktop/src/views/architecture/`（模型声明值） | 沿用 | 无（既有 `Views/Architecture.md` 在案） | 无（`api = declared` 且 schema 留白，维持留白；本相位不写 `.schema.json`——接口面留白 / 无可用契约） |
| `Desktop.GeneratedBindings` | 修改：生成物随 `bindings:export` 再生（`bindings.ts` / `bindings.zod.ts`） | `./packages/desktop/src/types/generated/`（模型声明值） | 沿用 | 无（`api = none` 元素） | 无接口面（`api = none`）；出线 DTO 面随 `ArchiReexportAlias` 新类型与 `ArchiInterfaceAsset.reexportedAs` 字段再生，`DTO_TYPES` / `ARCHI_DTO_TYPES` 各 +1 |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Orchestration` | 本轮只落规则与词汇。Orchestration 六个根名（`ask_validate` / `finish_validate` / `ask_description` / `finish_description` / `ask_parameters` / `finish_parameters`）与消费侧迁移（`infra/agent/src/sdk/loop.rs`、`mount.rs` 的 import / 调用点 + relation 名单 + 契约 + 测试；`ask_test.rs:434` 注释改写）属第二轮「如实声明既有导出」，与本轮规则改动分两批；其接口契约本轮不补（接口面留白 / 无可用契约） |
| `Backend.Infra.ArchiRuntime` | 写盘单点 `write_artifacts` 与漂移 runner 语义不变；生成物比对与 `apiFindings` 装配零改动 |
| `Backend.Shell` | IPC 命令面零改动（`archi_module` 经 `dto` 自动携带新字段，无新命令）；`src-tauri` 壳零规则 |

## 验收标准

- **AC-1 取数器物化**：`pub use ask::validate as ask_validate;`（crate 根）、模块 entry 的别名、内联 `mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;`、`#[path]` 模块、目录 `mod op;` 五种形态各物化为 External 符号且参数 / 返回克隆自目标；私有模块里的 `pub use … as` 为 CrateOnly；`#[cfg(test)]` 树内为 TestOnly（`apiMissing` 看不见）；别名链两跳 / `super::` / `self::` / 前导 `::` 可解；不可解析路径（`pub use ghost::f as g;`）静默跳过零符号零 panic；边界命中的模块子树不进父导出集而名字表可解；内联 mod 双递归钉点 `inner.len() == 2 → 1`。
- **AC-2 契约反证**：契约 op 写 `validate` 而代码只有别名 `ask_validate` ⇒ 仍 `apiMissing`（不按名撞运）；声明 op reexport 键（`properties.ask_validate` = op 指针）后该键零 `apiMissing`；正反两例在 `check_test.rs` 以 `extract_element` 真实抽取的 fixture 上锁死。
- **AC-3 op 指针写闸**：合法 `"properties.<别名>": { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }` 过写闸（`<op>` 过 `is_identifier`，文件部分逐字等于 `ref_relative`）；fragment 非 `#/properties/<op>`（含 `#/<op>`、`#/$defs/<名>`）、前缀不逐字、写进 `$defs` 条目或值位 ⇒ `ApiError` 零落盘；写闸错误文案给出三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`）；构造器名别名（`new` / `default` / `build` / `empty` / `never` / `open` / `from_*` / `with_*`）⇒ `Err` 且文案点名别名与出路，普通名（`ask_validate`）⇒ `Ok`。
- **AC-4 生成物**：reexport op 在 `.i.rs` 出 `pub type AskValidate = crate::ask::Validate;` + witness `const _: AskValidate = super::ask_validate;`；在 `.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`；`module_path` / specifier 查表缺席时渲染器降级为 `// 透传自 …` 注释（不 panic）；无子元素（同 element）场景退化为常规 `pub type <F> = fn(…) -> …;` + witness；`cargo check` 与 `tsc --noEmit` 通过。
- **AC-5 判据零改动对拍**：`ArchiApiFindingKind` 仍十一值、`severity` / `category_of` / 两支求值序 / 报告结构逐字不变；唯一射程变化是 `apiRefMissing` 扩到 `properties` 层外部 op 指针并判目标类别须 Function；`apiUndeclared` 名字去重（`Report / Report` → `Report`）；本仓 `apiRelationMismatch` / `apiMissing` 读数不因本变更新增；D3 接受的三条 warn 在案留痕（Archi `DiagnosticKind`、Archi `Report`；Workflow `BootstrapProject`）且不改架构模型 / 导出代码。
- **AC-6 接口面展示**：`archi_detail` 的 `assets.interface.ops` 含 op reexport 键；`reexportedAs` 恰一跳（父链命中 / 非父链不命中 / `$defs` 类型透传同表命中）；公共面 function 组显示 `ask_validate` 条目（`kind = function`）；0 引用且有别名时行内呈再导出徽章（不裸显「引用 0」）；抽屉被引用页签呈 `无直接引用；经 <element>.<alias> 再导出` 且导出方可点跳转（零新增 invoke）；抽屉属性 / 签名页签对 `function-ref` 顺 `$ref` 读子 schema 显真签名 + `透传自 <target>`，读不到降级 `透传引用 <target>`；`surface-usage.ts` / `surface-items.ts` 零改动。
- **AC-7 知识面与出路句**：`archi-knowledge.md` 补 op reexport 形态与跨元素复用类型生成形态两句（零围栏、零 `<>` 占位、零 `[element."` / `kind = ` 行首、零诊断词）；骨架 / 全文两精确值与两门限文案按实测同批重冻（门限 9020 / 9209 与派生段 189 B 不动）；`apiMissing` Rust 出路句含 `pub use <mod>::<原> as <别名>;` 句且 `check_test.rs` 文案断言同批。
- **AC-8 DTO / 绑定**：`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `ArchiReexportAlias` 与 `ArchiInterfaceAsset.reexportedAs`；`DTO_TYPES` / `ARCHI_DTO_TYPES` 各 +1（`ArchiReexportAlias` 按字典序插入，非尾部追加——尾部追加序断言不动）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化。
- **AC-9 版本纪律**：`packages/desktop/package.json` `version` 按 patch +1；`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行不随动。
- **AC-10 架构模型零改动**：模型声明文件逐字不动（无新元素 / 无新边 / 无 `kind` 改动）；`archi_check` 不新增结构错与 `apiErrors`；`artifacts` 三列保持全空（`.i` 变更只在 `Backend.Core.Archi` 契约资产落笔之后的正常再生路径）。

## 风险

- **D3 全 kind 物化带来三条新 warn（接受，不改）**：`Backend.Core.Archi` 的 `DiagnosticKind`（`dto.rs` `pub use ArchiDiagnosticKind as DiagnosticKind`）与 `Report`（`drift/mod.rs` 与 `drift/report.rs` 两条同别名，去重后一条）、`Backend.Core.Workflow` 的 `BootstrapProject`（模块级 `pub use` 采集产物，D3 接受）。三者均为 `apiUndeclared`（P2 恒 `warn`，不影响 `passed`），不改架构模型、不改导出代码，release 后检出再议。
- **`config.json` 三条 ignore 的回收口径**：①（`AgentRuntime → Orchestration`）待第二轮 Orchestration 契约补 op 声明后回收；②③ 的 `BoxToolFuture` 是 `pub type`（`Item::Type` 抽取缺口），`MAX_REPORT_CHARS` 是常量（无常量位）——本轮物化只克隆已有符号，**不产生** `Box*Future` 符号，两条 ignore 按能力拆条留档，MUST NOT 视为本轮已解。
- **跨 crate 别名与静默跳过**：`orchestration/state.rs` 的 `pub use workflow::state::RunEdgeKind as EdgeKind` 解析失败、静默跳过（不产符号、不产 warn）。方向安全：漏解析只少报 / 少升，不假红（`apiMissing` 只看存在性、`apiUndeclared` 只数 External）。
- **边界名字表是 B1 落地到真实父子元素场景的前置**：Rust 现无嵌套元素样本，边界路径只有 fixture 验证；第二轮若建子元素（如 `Backend.Core.Orchestration.Ask`）而边界名字表有缺口，父的 `pub use ask::validate as ask_validate;` 解析不到 ⇒ `apiMissing`（error）。该前置列在实现清单里，MUST NOT 遗留为「以后再说」。
- **签名表达力**：`&'static str` 返回只能写 `string`、`FinishSpec` 在 `Core.Agent` 跨 crate `$ref` 被拒——Orchestration 本轮不接线不炸；接线那一轮 `E0308` 风险归第二轮。
- **生成物未接线验证**：`core/orchestration/src/lib.rs` 无 `#[path] mod api_gen;`（`lib.i.rs` 在盘但不参与编译）⇒ B2 生成形态靠 crate 级 fixture 与 rustc 实测背书，真实编译接线在第二轮。
- **知识体量贴近门限**：骨架 8429 B / 全文 8618 B，门限 9020 / 9209（余 591 B）——新增两句须压字；超限压缩同段冗余，MUST NOT 删除七段任一。
- **Name 叶路径解析（D2）未做**：21 个链式叶 / 中间模块 38 条 `pub use` 仍只按名升格；完整成本与分期见独立文档，本轮不为它新增判据。
- **既有基线噪声非本变更引入**：`archi_check` 当前 28 条 warnings（`undeclaredDependency` 一批，含 `Desktop.Views.Architecture → Desktop.Components.Standard.Drawer`（`api-item-drawer.tsx` 既有 import）与 `apiEntryMissing` / `docMissing` / `schemaMissing`）与 31 条 suppressed 在改动前即在案；本相位拓扑零改动，不顺手补这些历史边 / 资产债。
- **链式与同名边界**：链式 op reexport（A→B→C）只记一跳 —— `apiRefMissing` 的目标 `public_surface` 类别在中间跳仍为 Function 天然成立；派生类同名别名（`Report` 两处）在 `apiUndeclared` 去重后只报一次，需实现期用真实抽取 fixture 复核。
