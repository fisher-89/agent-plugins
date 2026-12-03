# desktop-archi-api Specification（delta: archi-model-path-entry）

## Purpose

生成物由**三类收为两类**（`.i.rs` / `.i.ts`）：`INDEX.toml` 整套删除（只写不读、每列都有内存等价物、`categories` 搬进接口资产）。入口解析链由「显式 → 约定候选 → 生成面兜底」塌缩为**只读显式 `entry`**，三态显式化（未声明 / `"none"` / 有值）。`.`i` 归属改 **entry-keyed**（生成物路径是入口的单值函数，不经 `path` 三候选并集）。

- **一条不变量**：生成物路径 = `<entry 目录>/<entry 主干>.i.<ext>`；`path` 退出该派生。入口解析两消费面（检查面 / 生成面）共用同一条「只读显式 `entry`」链，唯一差别是存在判据。
- **一处搬位不净损失**：`INDEX.toml` 的 `categories` 列（`$defs` 形状分布）搬进 `ArchiInterfaceAsset.categories`，在既有 `$defs` 遍历内多算一次 `def_shape`，零额外读盘。
- **一处退役记账**：`x-common.degraded` 的计数列随索引退役（`degraded_marks` 的唯一消费者是 `index_entries`）；词表与取值校验保留。

## MODIFIED Requirements

### Requirement: 契约资产形态与唯一手写真相

模块资产 SHALL 按**三份分工**落位，每份只回答一个问题，MUST NOT 相互兼答：

| # | 资产 | 载体 | 结构 | 回答的问题 |
|---|---|---|---|---|
| ① | 文档 | `<archi_models_dir>/<分层目录…>/<叶段>.md` | **无结构**（段落自定） | 为什么这样切、有什么坑、什么不归它管 |
| ② | 接口 | `<archi_models_dir>/<分层目录…>/<叶段>.schema.json` | JSON Schema（强结构） | 这条边跨过去时接触面长什么样 |
| ③ | 拓扑 | `<archi_graph_model_dir>/NN-<域>.toml` | TOML（强结构，见 `repo-archi-model`） | 谁在谁的里面、谁依赖谁 |

`<archi_dir>` 经 `foundation::layout::archi_dir`、资产目录取既有 `foundation::layout::archi_models_dir`（MUST NOT 行内字面量、MUST NOT 新增第二个目录派生函数）。`<分层目录…>` SHALL 是元素 FQN 的**祖先链镜像**（取 FQN 段链去掉叶段后的逐段路径：`Backend.Infra.ArchiRuntime` → `Backend/Infra/`），**文件名 SHALL 只取叶段**（`ArchiRuntime.md` / `ArchiRuntime.schema.json`——祖先链已由目录承载，再写进文件名会让同一段前缀在路径里累计两次并顶到 Windows `MAX_PATH`），元素身份仍是 FQN（目录 + 叶段拼回），目录只是布局。

- **接口的唯一凭据是 `<叶段>.schema.json`，零 md 回落**：读面（装载 / 判据 / 生成物投影）SHALL 只从 schema 取接口事实，MUST NOT 解析 md 的 fenced json；schema 不在盘 ⇒ 该元素「接口未写」（`present = false`）；schema 在盘但装载校验失败 ⇒ `ApiError` **停摆**（与模型结构错同族，MUST NOT 产出半真报告）。**「接口未写」不再是零判据**：`api = declared` 而 schema 不在盘 ⇒ 判据面报一条 `schemaMissing`（`warn`、`category = schema`，P4「声明有、资产无」）；**「留白」的正规形态仍是空 schema（`$defs {}` + `properties {}`）**，它与「还没写（文件缺）」严格可分——前者零判据、后者一条 `schemaMissing`。
- **文档无结构**：`<叶段>.md` MUST NOT 被任何解析器赋予段语义——零 `##` 段名白名单、零段数约束、零 fence 义务、零 H1 校验。`bootstrap` 的 doc 草稿给出 H1，但它不被任何闸校验。文档是**产品面**：架构页右栏「文档」段直接把路径交给 `FileViewerBlock` 渲染给用户读（人 + AI 共读），故它 MUST 可读、MUST 只留语义（职能 / 边界 / 不变量 / 承载理由 / 坑）。
- **名字清单的唯一持有者是 schema**：导出名 / 签名 / 类型形状的唯一持有者为 `properties` 与 `$defs` 的键。文档 MUST NOT 枚举导出名（含表格、列表、裸正文三种形态）——该纪律**只有 prompt 与知识文本承载，零机械闸**（闸随 md 解析器一起退役）。历史 `api-op` / `api-types` / `api-reexport` fence SHALL 被当作**普通文档内容**：读面零解析、`archi_api check` 零新增计数、MUST NOT 设 `legacyFenceFiles` 一类读数；其清理归专门一轮，MUST NOT 为「fence 是否残留」新增判据。
- **`api` 字段只表达资产②的存在意图，二值**：`declared`（承诺有接口）/ `none`（显式无接口面）。MUST NOT 新增第三值（如 `deferred`），作用面收窄为「是否期望资产②」一条：
  - `api = none` 而 `<叶段>.schema.json` 在盘 ⇒ `apiUnexpected`（P1，自相矛盾）。
  - `api = none` 而 schema 缺 ⇒ **零** `schemaMissing`（无接口面期望）。
  - `api = declared` 而模型写了 `doc` ⇒ **不检查**（`doc` 字段零判据读者，见下）。
- **`doc` 字段保留但零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它（指不到盘不报、写了不报、`api = declared` 元素写了也不报）；保留是为了外部工作区写了 `doc` 不突然变成 `unknownField` 结构错。`api = none` 元素的入口文档仍可由它声明，`archi_module` 会照原样投影、画布「入口文档」段照旧渲染——那是呈现事实，不是判据。**文档债的判据是派生路径**（`docMissing` 只看 `<archi_models_dir>/<分层目录…>/<叶段>.md` 在不在盘），与 `doc` 字段无关。
- **接口面启用判据已退役**：`api::enabled` 删除——判据面 MUST NOT 有「接口面是否启用」这一层，全部 `path` 非空元素恒参与判据。三条后果必须说准：① 冷启动态（没有任何元素的 schema 在盘）不再是「零判据」，而是「每个 `api = declared` 元素各一条 `schemaMissing`」；② 散落文件（`models/notes.md`、反查不中任何元素的 `*.schema.json`）MUST NOT 构成任何启用证据——该概念已不存在；③ `archi_api check` 的出参不再有 `enabled` 字段（见 `desktop-archi-contract-panel`「检查命令契约」）。
- **不接入文档关联面**：资产 MUST NOT 成为任何「文档关联来源」（`explicit` / `adjacent` / `text` 三源已退役，MUST NOT 复活为第四种），MUST NOT 新增 `kind = api` 一类形态标记。正文抵达路径只有三条：`api.contractPath`（doc 路径）/ `api.schemaPath` / 通用 `read_file` 按路径自取；检索面只收路径串、零正文。
- **与模型分目录**：`<archi_models_dir>` SHALL 只容纳文档与接口两份资产；模型声明在 `<archi_graph_model_dir>`。两面的分离判据是**目录**（模型收面只扫 `graph/model/` 一级 + `.toml`），MUST NOT 引入目录级豁免清单。
- **不依赖语言概念**：资产形态与目录布局 MUST NOT 出现 `crate` / `Cargo.toml` / `Rust` 一类语言专有概念——语言特定部分只落取数器（`api/extract/**`）与渲染器（`api/emit/**`）。
- **不再有契约索引（本变更删除）**：`<archi_dir>/graph/INDEX.toml` MUST NOT 存在、MUST NOT 被生成或读取；`<archi_dir>/graph/` 只住模型声明子目录（`model/`）。`INDEX.toml` 的原列各有内存等价物：form status → `ArchiApiRef.status`；`types` / `ops` → `ArchiInterfaceAsset` 的键名摘要；`degraded` → 契约内的 `x-common.degraded` 标记；`schema` / `generated` → `ArchiApiRef` 两路径；`categories` → `ArchiInterfaceAsset.categories`（本变更搬位）。MUST NOT 以「冷启动要有东西可报」或「孤儿扫描需要根」为由复活索引（两者都已由 `schemaMissing` / `.i.*` 命名判据覆盖）。
- **统一目录（不跟代码走）**：契约 MUST NOT 落元素主目录。审计型问题（「这批改动动了哪些模块的契约」）只有统一目录能答（`git diff --stat <archi>/models/<分层目录…>/` 即列出），且无替代物；伴随型问题（「我改的这行契约同步了吗」）由门禁机械回答，不需要文件相邻。代价 SHALL 显式留痕：在 crate 里读代码时看不到契约，只能经画布 / `archi_module` / 门禁失败提示 / 全局搜索四条路之一。
- **派生前置（消费方约束）**：读 `schema.json` 的工具 SHALL 以 **draft 2020-12 校验器**配合 `strict: "log"` 或 `false`（`x-function` / `x-common` / `x-class` 是未知关键字，strict 模式必然报错），并 SHALL 先按 `$id` 逐个注册被引用 schema（跨文件 `$ref` 是结构性的，`schema.json` 不自包含）。

#### Scenario: 三份资产各答一个问题且同目录落位

- **WHEN** 审查 `Backend.Infra.ArchiRuntime` 的三份资产
- **THEN** `Backend/Infra/Backend.Infra.ArchiRuntime.md` 是散文（任意段名 / 段数均可）、`Backend/Infra/Backend.Infra.ArchiRuntime.schema.json` 是接口真相（`properties` / `$defs` 键即导出名）、`graph/model/*.toml` 只含元素与关系；MUST NOT 出现「md 内 fenced json 被当作接口真相」的读取路径

#### Scenario: 文档零结构与历史 fence 惰性

- **WHEN** 某文档有 10 个自定 `##` 段 + 两张表格 + 两个历史 `api-op` fence，另一文档只有 H1 与一段散文
- **THEN** 两者装载路径完全相同（零解析、零错误、零判据、零计数）；`archi_api check` 的响应不含任何「fence 残留」计数键

#### Scenario: doc 字段零判据读者

- **WHEN** 某 `api = declared` 元素写了 `doc = "./README.md"`，同时其 schema 在盘；另一 `api = none` 元素的 `doc` 指向不存在的文件
- **THEN** 两者均零判据、零路径派生影响、零装载影响（`doc` 不被判据 / 派生 / 检索消费）；`archi_module` 仍原样投影该值

#### Scenario: 留白与缺失两分

- **WHEN** 某 `api = declared` 元素的 schema 为 `{"$defs": {}, "properties": {}}`，另一同类元素无 schema 文件
- **THEN** 前者 `present = true` 且零判据（「已看过、无对外约定」：空清单是**已声明**的空）；后者 `present = false` 且恰一条 `schemaMissing`（`warn`）——两者 MUST NOT 被压成同一读数；`docMissing` 只判派生 md，与 schema 无关

#### Scenario: none 元素的两向

- **WHEN** 某 `api = none` 元素目录下存在 `<叶段>.schema.json`；另一 `api = none` 元素没有该文件
- **THEN** 前者判一条 `apiUnexpected`（P1、`error` 档）；后者零 `schemaMissing`（无接口面期望）

#### Scenario: 启用判据已不存在

- **WHEN** 在「没有任何元素 schema 在盘」的冷启动根上跑一次全量检查；随后给任一 `api = declared` 元素补一份合法 schema 后重跑
- **THEN** 前者的 `apiFindings` **非空**（每个 `api = declared` 元素一条 `schemaMissing`），MUST NOT 出现「接口面未启用 ⇒ 零判据」的旧形态；后者的 `schemaMissing` 条数减一，其余读数与 `status` / `passed` 语义不变；`archi_api check` 的出参无 `enabled` 键

#### Scenario: 契约索引零命中

- **WHEN** 审查 `<archi_dir>/graph/` 的目录树与生成物检查的应生成集
- **THEN** 一级只有 `model/` 子目录；`INDEX.toml` 在全仓零命中（文件名 / 常量 / 生成物路径三个射程）；应生成集只含 `.i.rs` / `.i.ts`；`ArchiInterfaceAsset.categories` 六键在场（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`）

### Requirement: 生成物落点与入口查找

生成物 SHALL 落**实现入口文件同级**（`<入口主干>.i.rs` / `<入口主干>.i.ts`），其中 `<入口主干>` SHALL 为入口文件名的**去扩展名形态**（`crates/infra/archi/src/lib.rs` → `lib`、`views/welcome-view.tsx` → `welcome-view`、`packages/desktop/src-tauri/src/lib.rs` → `lib`）。入口 SHALL **只由模型显式 `entry` 给出**——MUST NOT 有语言约定候选、MUST NOT 有生成面兜底；生成物路径因此是**入口的单值函数**，元素根路径（`path`）MUST NOT 参与落点派生（`path` 只回答「覆盖哪些代码」）。

- **`entry` 三态（字段定义见 `desktop-archi-model`「架构模型文件格式与字段封闭」）**：

  ```
  entry 未声明        → EntryState::Absent(EntryAbsence::Undeclared)   // apiEntryMissing（warn），零实体
  entry = "none"      → EntryState::Absent(EntryAbsence::Disabled)     // 零判据、零实体（合法终态）
  entry 有值 + 形态非法 → EntryState::Invalid(EntryProblem::Malformed)   // warn
  entry 有值 + 不在盘   → EntryState::Invalid(EntryProblem::NotOnDisk)   // warn（契约先行合法）
  entry 有值 + 越界/重复 → 装载期停摆（不做 EntryState——图根本装不进来）
  entry 有值 + 全通过   → EntryState::Resolved { form, entry }
  ```

  `EntryProblem` SHALL 恰两值（`Malformed` / `NotOnDisk`）——`OutsidePath` / `Duplicated` 已搬装载期（`DiagnosticKind::entryOutsidePath` / `duplicatePath`），检查期不可达，MUST NOT 以任何理由复活为第三值。
- **入口派生只有一条链、两消费面**：`entry_state`（**检查面**，含在盘判据）与 `generation_entry`（**生成面**，声明即信任）；两者共用同一「只读显式 `entry` + 归一 + 形态派生」，唯一差别是存在判据。生成面的消费者 SHALL 恰为**一处**——生成物渲染（`render_all`）；原第二处（`INDEX.toml` 的 `generated` 列派生）随索引删除。判据面（`apiMissing` 等十判据的门控）、投影面与 `bootstrap` MUST NOT 换用生成面（契约先行中间态会误报 `apiMissing`）。
- **入口推导的四个负断言（MUST NOT，逐条可 grep）**：① MUST NOT 由 `path` 类型推入口（文件型根 = 根文件自身、目录型根 = `<root>/src/lib.rs` / `mod.rs` / `index.ts(x)` 四候选、空 `path` = 无入口）——`entry_candidates` 函数删除；② MUST NOT 由「首个落盘者」定序；③ MUST NOT 有生成面兜底（原「文件型根未声明 `entry` 也产出」整支删除）；④ MUST NOT 由 `Language` 猜测后缀（`generated_kind(Language::Unknown) → Rust` 分支不可达即删除；`language_of` 本体保留，`$ref` 目标过滤仍在用）。
- **`<root>` 的残留语义（正名）**：`path.first()` 经 `normalize_root` 归一后的形态**只服务 Rust 透传命名**（`module_name(path.first())` → `crate::<末段>` 的末段与 crate 名诊断）；MUST NOT 参与入口派生、MUST NOT 参与生成物落点、MUST NOT 参与 `.i` 归属。`path` 条目仍以源扩展名结尾判文件型（型态判据），但该型态**不再影响入口**。
- **`.i` 归属 = entry-keyed（恒等映射）**：`.i.<ext>` 生成物（`ext ∈ {rs, ts, tsx, js, jsx}`，标记段恰为 `i` 且模块名非空）的归属 SHALL 由 `OwnerIndex` 的**入口索引**直接命中——生成物路径恒为「某元素 `entry` 的同目录、同主干、后缀 `.i.<ext>`」，故 `entry → generated_path` 是纯字符串函数，归属与生成是同一映射的两个方向。MUST NOT 保留「整组剥离 ∪ 替换扩展名 ∪ 主干对齐」三候选并集（`strip_candidates` / `OwnerEntry.stem` 删除）；MUST NOT 有 `Owner::Ambiguous` 分支（I7 停摆后不可达）。
- **`Owner` 两值**：`Owner::Element { fqn }` / `Owner::None`。同名入口 / 同名根在装载期已停摆，归属面不再需要「不任选」的第三态；`scan.unmatchedFiles[]` 因此只承载真正无主的文件。
- **「无入口」是合法终态，两种成因可辨**：`Absent(Undeclared)`（设计阶段，warn）与 `Absent(Disabled)`（明说无入口，零判据）在实体产出上相同（零 `.i`、零入口级测试、跳过架构-代码检查），在判据上相反。MUST NOT 用 `api = none` 冒充 `entry = "none"`——`api = none` 不再豁免入口判据（见 `desktop-archi-api-check`）。
- **`apiEntryMissing` 的语义**：`Absent(Undeclared)` 或 `Invalid(_)` ⇒ 该元素不是可用模块 ⇒ 报一条 `apiEntryMissing`（warn，定义见 `desktop-archi-api-check`）。`Absent(Disabled)` 零 finding。`.i` 生成物在盘 MUST NOT 当作入口的替代证据（生成物是入口的函数，且生成面信任声明）。
- **生成物与入口同目录**：`#[path]` 的值 SHALL 为字面量且恒为入口同级的生成物文件名（零 `../`、零目录段）：

  | 入口 | `#[path]` 值 |
  |---|---|
  | `<dir>/src/lib.rs` | `"lib.i.rs"` |
  | `<dir>/index.ts` | `"index.i.rs"` / `"index.i.ts"` |
  | `<root>.tsx`（文件型根） | `"<主干>.i.ts"` |

  等值判据 SHALL 由测试直接断言「入口行的字面量 == `generated_path(entry).file_name()` == `<入口主干>.i.<后缀>`」；MUST NOT 手写与入口主干不等值的形态。
- **`#[path]` 的读盘面 SHALL 与写盘面同一条限根纪律**：取数器定位 `#[path = "…"] mod` 时 MUST 满足三条——① **反斜杠归一在折叠之前**；② 分段折叠（`""` / `.` 跳过、`..` 弹栈、栈空即拒）；③ **`join` 后复核**目标仍在观察根之下（`starts_with(root)`）。任一条不成立即**不命中该子树**（MUST NOT 新增错误变体、MUST NOT panic）。
- **TS 侧 `import type` 路径 SHALL 遵循同一「入口同级」规则**：同目录目标为 `./<目标入口主干>.i`；跨目录 SHALL 由**入口到入口**的相对路径派生。**本期显式留白**：`.i.ts` 生成物在当前仓库为零件（12 个目录模块入口不产生 `.i.ts`）⇒ 该规则仍无实例可验；`paths::ts_import_specifier` 与 `EntryForm` 三值保留为**待接线形态**，其当前输出 MUST NOT 被当作「入口同级」口径的真值；留白 MUST NOT 被写成已实现。
- **MUST NOT 生成 `_ext.rs`**：生成物只含类型定义与自动构造器；`impl` 块写在模块内任意手写文件。生成 / 手写分离靠**文件命名**（`.i.rs` / `.i.ts`）而非目录分离。
- **不强制模块成目录，也不禁止目录成模块**：单文件根元素 MUST 声明 `entry = <根文件自身>`；目录型根 MUST 显式声明入口（约定默认已不存在）。MUST NOT 因「目录型根没有入口」要求新增字段或解析分支——`entry` 就是那个字段。
- **入口编排 SHALL 固定为**：入口文件顶部 `#[path = "<文件名>"] mod api_gen; pub use api_gen::*;`，既有 `pub mod` 声明原样不动；同名类型冲突由编译器报 E0255，不会静默覆盖。
- **父子路径重叠不缩窄父契约**：最长前缀匹配已正确处理（`.../src/scan/x.rs` 归 `Scan`、`.../src/dto.rs` 归 `Archi`）；该条属归属面，与入口无关。

#### Scenario: 入口三态各一条

- **WHEN** 分别对「未声明 `entry` 的 `path` 非空元素」「`entry = "none"` 的元素」「显式 `entry = "packages/desktop/src-tauri/src/lib.rs"` 的元素」取 `entry_state`
- **THEN** 依次为 `Absent(Undeclared)` / `Absent(Disabled)` / `Resolved { form: …, entry: … }`；第一例产一条 `apiEntryMissing`（warn）、第二例零 finding；三例的生成集分别为「零」「零」「含 `<入口主干>.i.rs`」；五例均不 panic，MUST NOT 出现任何约定候选

#### Scenario: 形态非法与不在盘各一条

- **WHEN** 分别构造 `entry` 形态非法（无扩展名 / 绝对路径）与 `entry` 指向不存在文件；再补一例 `entry` 指向另一个元素 `path` 内的文件
- **THEN** 前两者依次为 `Invalid(Malformed)` / `Invalid(NotOnDisk)`（各一条 `apiEntryMissing` warn，文案点名具体理由）；第三例由**装载期**报 `entryOutsidePath`（整图停摆，`entry_state` 根本不被调用）；MUST NOT 有第四种 `EntryProblem`

#### Scenario: 双解析面只差存在判据

- **WHEN** 对同一元素（同一进程、同一模型集）分别取检查面与生成面：① 显式 `entry` 而文件**不在盘**；② `entry = "none"`；③ 显式 `entry` 且文件在盘
- **THEN** ① `entry_state = Invalid(NotOnDisk)` 而 `generation_entry = Resolved`（前者产一条 `apiEntryMissing`，后者使渲染产出 `<入口主干>.i.rs`）；② 两面皆 `Absent(Disabled)`、零生成物、零判据；③ 两面皆 `Resolved`。三例均不 panic、不读源码抽符号、不新增解析分支

#### Scenario: 生成物落入口同级且 #[path] 无目录段

- **WHEN** 对 crate 形态（入口 `crates/infra/archi/src/lib.rs`）、子目录模块形态（入口 `crates/core/archi/src/scan/mod.rs`）、文件型根（入口 `views/welcome-view.tsx`）分别取 `paths::generated_path` 与入口行字面量
- **THEN** 三者落点为 `crates/infra/archi/src/lib.i.rs`、`crates/core/archi/src/scan/mod.i.rs`、`views/welcome-view.i.ts`（= 各自 `<入口主干>.i.<后缀>`，与入口同目录）；`#[path]` 字面量逐字等于 `generated_path(...).file_name()`；含 `../` 或目录段的形态即判红

#### Scenario: .i 归属由入口直接命中

- **WHEN** 分别求归属：① `crates/infra/archi/src/lib.i.rs`（元素 `entry = crates/infra/archi/src/lib.rs`）；② `views/welcome-view.i.ts`（元素 `entry = views/welcome-view.tsx`）；③ `components/agent/index.i.ts`（元素 `entry = components/agent/index.tsx`）
- **THEN** 三者各归其元素（入口索引恒等命中，不经 `path`、不经三候选）；`strip_candidates` / `OwnerEntry.stem` / `Owner::Ambiguous` 三符号在产品源码内零命中；非 `.i` 路径归属与改造前逐字相同

#### Scenario: 入口推导零约定候选

- **WHEN** 对「目录型根 `crates/infra/archi/` 且盘上有 `src/lib.rs` 但未声明 `entry`」的元素取检查面与生成面
- **THEN** 两面皆 `Absent(Undeclared)`、零生成物、一条 `apiEntryMissing` warn；`entry_candidates` 在源码内零命中；MUST NOT 因盘上有 `src/lib.rs` / `index.ts` 而自行推出入口

#### Scenario: 本仓入口面读数（本变更后）

- **WHEN** 对本仓 48 个 `path` 非空元素跑 `entry_state`
- **THEN** 显式 `entry` **6 处**（`Backend.Shell` / `Backend.Tools.ExportBindings` / `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime`）+ `"none"` **1 处**（`Desktop.GeneratedBindings`）；其余 **41** 条 `Absent(Undeclared)` 各一条 `apiEntryMissing`（warn，不阻断）；`Invalid` **0** 条；MUST NOT 为目录模块补 `entry`（约定默认已不存在，补 `entry` 是数据治理，不在本 change）

#### Scenario: 生成物中继元素的 none 不是债

- **WHEN** 对生成物中继元素（`kind = module` / `api = none` / `entry = "none"` / `path = ./packages/desktop/src/types/generated/`）跑一次全量检查
- **THEN** 它零 `apiEntryMissing`、零 `.i`、恰一条 `docMissing`（派生 md 不在盘）；把它改成未声明会立刻多一条 `apiEntryMissing`（warn）——两态可辨即三态第二态的存在理由

#### Scenario: 生成物与手写 impl 共存编译

- **WHEN** 入口文件 `crates/infra/archi/src/lib.rs` 写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::LocalArchiCheck;`，同级生成物 `crates/infra/archi/src/lib.i.rs` 含 `pub struct LocalArchiCheck;` + `impl` 内 `new()`，手写文件另有 `impl Default for LocalArchiCheck`
- **THEN** 编译通过，外部可经入口路径引用 `LocalArchiCheck::new()` 且签名受生成物约束

#### Scenario: 同名冲突不静默覆盖

- **WHEN** 生成物定义了元素内已手写的同名类型且入口 `pub use api_gen::*;`
- **THEN** 编译器报 E0255（重复定义），MUST NOT 静默采用其一

#### Scenario: 路径形态非法即拒收（安全边界）

- **WHEN** 元素入口或契约 FQN 取绝对路径 / 含盘符 / 含 `..` 段 / 含空段 / 为空串（如 `entry = "../x.rs"`、`fqn = "App..X"`）
- **THEN** `contract_path` / `schema_path` / `generated_path` / `entry_state` 一律返回空或 `Absent`（`Malformed` 归 `Invalid`），不 panic、不落到仓外；`root.join(绝对路径)` 的「替换 base」与 `..` 的「上溯」因此结构上不可达。**第二层**：写盘单点（`infra/archi` 的 `write_artifacts`）SHALL 另以目标须落在观察根之下（`starts_with(root)`）复核，越界即拒绝并零副作用

### Requirement: 生成物入仓与零 diff 门挂载

**两类**生成物 SHALL 全部入仓并进零 diff 门，形态沿既有 `bindings.ts` 先例（MUST NOT 另造第二套守卫机制）：

| 生成物 | 落点 | 入库 | 门禁 |
|---|---|---|---|
| `<入口主干>.i.rs` | **元素实现入口同级**（`crates/infra/archi/src/lib.i.rs`） | 是 | 生成物检查零差异 + `cargo check` |
| `<入口主干>.i.ts` | **元素实现入口同级**（`views/welcome-view.i.ts`） | 是 | 生成物检查零差异 + `tsc --noEmit` |

- **`INDEX.toml` 已删除（本变更）**：三类 → **两类**。原索引的每一列都有内存等价物且已出线（见「契约资产形态与唯一手写真相」末段）；MUST NOT 以「跨元素聚合快照」为由复活它。
- **「索引是生成物」的陈述零命中（本轮回溯补）**：索引删除后，产品源码与知识文本 MUST NOT 再有把它当作生成物的措辞——三处注释属登记面的机械随动：`crates/infra/agent/src/compose.rs`（`model_write_lock` 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）」）、`crates/infra/agent/src/sdk/tools.rs`（`validate_interface` 的射程清单）、`src-tauri/src/commands/archi/mod.rs`（`archi_api_check_inner` 的冷启动说明——改动前是**假陈述**：应生成集已不含索引）。改的只是措辞与事实：锁面两条 glob、写闸射程与命令行为（`Ok` / `Err` 面、出参四键）MUST NOT 随动。同批澄清：`三类差异` 一词指 `mismatched` / `orphaned` / `missing` **三列**，与本变更「三类生成物 → 两类」不是同一件事，MUST NOT 被一并改写。
- **`<叶段>.schema.json` 不是生成物**：它是手写真相（第二份资产），MUST NOT 进生成物检查的应生成集、MUST NOT 进 `orphaned` 列、MUST NOT 由任何生成器写出。它同样入库（git 基线是人工 review 与审计的入口）。
- **孤儿扫描 = 「`.i.rs` / `.i.ts` 命名判据 + 全仓源文件遍历」**：应删未删的判定面 SHALL 是「盘上文件名的 `.i.<ext>` 判据（`ext ∈ {rs, ts, tsx, js, jsx}`，标记段恰为 `i` 且模块名非空）」×「全仓源文件遍历（沿用 `scan::walk_source_files` 的 gitignore 感知与既有剪枝）」；MUST NOT 有「索引根」这一枚举根（原 `api_dir_artifacts` 删除）。深度上限防环、符号链接不跟随、`read_dir` 只出现在有界枚举里、repo 相对路径串由同一 `display` 单点产出，四条纪律逐字沿用。**时序纪律**：索引文件与「枚举索引」的代码 MUST 同批删除——删掉枚举面后，遗留的旧索引文件既不在应生成集也不在枚举集，再没有判据能发现它。
- **驱动入口（脚本入口已下线）**：本仓 MUST NOT 提供该能力的 CLI / pnpm 脚本入口——生成与检查经下述三条驱动面按需调用。`check` 链 SHALL 为三段：`server:check && bindings:export && client:check`。
- **单一实现、多驱动面**：渲染与两类差异比对各有唯一实现（`core/archi` 纯函数），写盘有唯一实现（`infra/archi` 的 `write_artifacts`）；消费路径 SHALL 恰为**三条**——两 IPC（检查 / 生成）与 **agent 工具 `archi_generate`**。三者 MUST NOT 各写一份渲染、比对或写盘；agent 工具 SHALL 经 `core/archi` 的 `ArtifactWriter` 端口把写盘委托给同一 `write_artifacts`。
- **`knip` 边界**：`knip.json` 的 `ignore` SHALL 含 `src/**/*.i.ts`；MUST NOT 新增 `ignoreExportsUsedInFile` 或 `ignoreDependencies`。
- **类型绑定再生成**：`ArchiApiFindingKind`（十一值）/ `ArchiApiFinding` / 报告字段 `apiFindings` / `ArchiModuleDetail` 的新字段 SHALL 经 `bindings:export` 进 `bindings.ts` 与 `bindings.zod.ts`；本能力 MUST NOT 手写前端类型镜像。**工具响应层的字段不走该面**：`archi_generate` 的 `{ written, unchanged, conflicts }` 与 `archi_api(check)` 的 `remedy` 是字符串响应，MUST NOT 进 DTO 或 bindings。
- **TS 侧形状校验的机制前提**：实现侧 SHALL `import type` 引用生成的 `.i.ts` 并标注返回类型；`isolatedModules` 下重导出须写 `export type { … }`。
- **版本纪律**：本变更改 `packages/desktop` 源码 ⇒ `package.json` 的 `version` SHALL 相对**落地时 `HEAD` 的现值 +1 patch**；`tauri.conf.json` 经 `"version": "../package.json"` 跟随，`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。

#### Scenario: 两类生成物齐入仓且零 diff

- **WHEN** 调 `archi_api_generate` 后再调生成物检查（`archi_api` 的 `check` 或 IPC `archi_api_check`）
- **THEN** 两类生成物均在盘且已在 git 内，第二次检查零差异；`git status` 干净；`INDEX.toml` 零命中——文件不在盘、符号零命中、且三处登记注释（`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs`）零「索引是生成物」措辞；`mismatched` / `orphaned` / `missing` 三列名与语义逐字不变

#### Scenario: 手改 `.schema.json` 不被生成物检查判红

- **WHEN** 手改一份已提交的 `<叶段>.schema.json`（合法改动）后调生成物检查
- **THEN** 差异面只报 `.i.rs` / `.i.ts` 的应随动项（若有），**不报该 schema 为 `orphaned` / `mismatched`**——它不是生成物；回退 `.i.*` 后检查恢复通过

#### Scenario: 手改真生成物即被拦

- **WHEN** 手改已提交的 `.i.rs` 或 `.i.ts` 任一后调生成物检查
- **THEN** 检查列出被改文件（`archi_api` 的 `check` 与 IPC `archi_api_check` 均零写盘）；回退后恢复通过

#### Scenario: 孤儿生成物在任意深度均被检出

- **WHEN** 删除元素或改其入口后，在任意深度留下 `*.i.rs` / `*.i.ts` 残留，随后调生成物检查
- **THEN** 「应删未删」逐条列出这些文件；`target` / `node_modules` / `dist` / `build` / `.git` 里的同名文件不参与；普通源文件（`*.ts` / `*.rs` / `*.md` / `*.schema.json`）零误伤

#### Scenario: check 链三段且 fmt 段为校验模式

- **WHEN** 审查 `package.json` 的 `check` 脚本与三段
- **THEN** `check` 逐字为 `pnpm run server:check && pnpm run bindings:export && pnpm run client:check`；`server:check` 的 fmt 段为 `cargo fmt --all --check`

#### Scenario: 三条驱动面同源可对拍

- **WHEN** 在同一临时根上分别经 IPC `archi_api_generate` 与 agent 工具 `archi_generate` 各生成一次，再分别经 IPC `archi_api_check` 与 agent 工具 `archi_api(check)` 各检查一次
- **THEN** 两个生成面写出的文件集与字节内容逐字相同、`written` / `unchanged` 的划分相同；两个检查面报出的两类差异逐条相等；`grep` 对「第二份 `write_artifacts` 等价实现」零命中；`core/archi` 仍零 `fs::write`

### Requirement: 生成器、verify 闭环与 bootstrap 剪枝

`verify` SHALL 定义为机械判定而非独立模式：**生成 + 生成物检查（零写入，比对在单一实现内完成）+ 语言编译器**，另加**写闸**（接口文件上盘即合法）。MUST NOT 引入归一函数、双层锁或语义 diff 比对器。

- **判定在 core，写盘在 infra/archi**：接口文件的装载校验、生成物渲染、判据求值 SHALL 全部落 `crates/core/archi/src/api/**`（纯读、零写盘、零 spawn）；唯一写盘面 SHALL 为 `crates/infra/archi` 的 `write_artifacts` 单点。
- **生成 / 检查 / 草稿三出口封闭**：生成（写**两类**生成物：`<入口主干>.i.rs` / `<入口主干>.i.ts`）、检查（生成到内存后与磁盘比对，零写入）、草稿（`bootstrap` 输出**双草稿**，不写盘）。生成 SHALL 幂等。MUST NOT 让生成写 `.schema.json`（它是手写真相），MUST NOT 写 `INDEX.toml`（已删除）。
- **`bootstrap` 的出口形状**：`api::bootstrap(root, element)` SHALL 返回两段文本（schema 骨架 + doc 骨架）；agent 工具 `archi_api(bootstrap)` 回 `{ "schema": "…", "doc": "…" }` 两键，内容与该函数逐字相同。
- **`verify` 覆盖不到的三件事 SHALL 显式列出**：bootstrap 方向（代码 → 接口草稿，一次性迁移工具，非常态门禁）、跨模块语义不变量（散文 + 专项测试）、生成器自身正确性（生成器自己的单测）。
- **bootstrap SHALL 走 AST，MUST NOT 正则抽签名**（Rust 多行签名占 30–62%，`grep` 单行抽取会截半）；TS 侧只判 `export function`。
- **`visibility` 封闭四值**（`external` / `crateOnly` / `unused` / `testOnly`）与其本期值域留白逐字沿用；MUST NOT 为 TS 造第二套死代码扫描。
- **试点先行**：bootstrap 的首次落地 SHALL 只做**一个**元素（`Backend.Infra.ArchiRuntime`），由人工或 agent 删除伪公共面形成初版接口定义。
- **bootstrap 的近似误差 SHALL 如实留痕**：glob 导入（`use a::*`）、同名符号、宏生成引用都会让「有引用者」判定偏宽——这些是 bootstrap 的已知近似，MUST NOT 被伪装成精确判定。

#### Scenario: verify 三件套闭环

- **WHEN** 改动代码签名但不重生成生成物
- **THEN** 生成物检查报差异（点名文件）；重生成后零差异；若改动与接口定义不符则编译器报错

#### Scenario: 检查零写盘

- **WHEN** 对有过期生成物的仓库调用生成物检查（`archi_api` 的 `check` 或 IPC `archi_api_check`）
- **THEN** 磁盘字节零变化（含两类的全部生成物），差异逐文件列出

#### Scenario: generate 不产接口文件

- **WHEN** 删除一份 `<叶段>.schema.json` 后执行生成（`archi_api_generate`）
- **THEN** 该文件**不被重建**（生成器无该产物）；该元素在 `ArchiApiRef.status` 转为 `none`（schema 不在盘），且不产 `.i.*`

#### Scenario: bootstrap 双草稿单出口

- **WHEN** 调 `archi_api(action = "bootstrap", element = <FQN>)`
- **THEN** 响应为 `{ schema, doc }` 两键，与 `api::bootstrap` 返回逐字相同；零写盘

#### Scenario: visibility 四值判定

- **WHEN** 对同一 crate 的 `pub fn` / `pub(crate) fn` / 私有 `mod` 内的 `pub fn` / `#[cfg(test)]` 树内被引用的 `pub fn` 跑 bootstrap
- **THEN** 依次判为 `external` / `crateOnly` / `crateOnly` / `testOnly`；TS 侧本期只产 `external` 一档

## REMOVED Requirements

### Requirement: 元素根唯一（生成前置闸）

**Reason**: 元素根唯一（I7）在本变更由**生成前置闸**搬为**装载期结构化诊断** `DiagnosticKind::duplicatePath`（与 `entryOutsidePath` 同组）。判据只归属一个机制：`elements_of` 已在 `graph.diagnostics` 非空时 fail-closed（`ApiError::Element`），生成前置闸成为**不可达的第二道**；写面第 6 条 warning 与漂移 `ambiguousOwner` 也随之换面（前者保留、换 `kind`；后者退役）。同一份「根唯一」判据不再在生成面、写面、报告面三处各自出线。

**Migration**: `api/render.rs` 的 `duplicate_root` 调用与闸删除（`workspace_render` 仍经 `elements_of` 的诊断前置 fail-closed）；`api::paths::duplicate_root` / `RootConflict` **保留**（写面第 6 条 warning 与 `graph.rs` 的诊断共用）；`api::paths` 的 `RootConflict` 不再对外（`pub(crate)` 既有限制不变）。写面第 6 条改为 `DiagnosticKind::DuplicatePath.as_str()`（见 `desktop-archi-model`「写面反馈判据」）。漂移侧 `ambiguousOwner` 删除（见 `desktop-archi-drift`「文件归属」与「三类漂移与定级」）。生成面的验收锚由「闸 `Err`」改为「`elements_of` 的诊断前置 `Err` + 零写盘 + 零 schema 读盘」。

### Requirement: 降级词表与真实债表

**Reason**: `x-common.degraded` 的**真实债表**（`INDEX.toml` 每元素的 `degraded` 计数列）随索引删除。词表（四值）与取值校验仍有价值（它们约束契约正文的标记写法），但「计数即债表」这一能力失去载体——`degraded_marks` 的唯一消费者是 `index_entries`，索引删除后它成为死代码。标题含「真实债表」，故整条换面。

**Migration**: `api/schema.rs` 删 `degraded_marks`（与 `index_entries` 同批删除）；**保留** `x-common.degraded` 的四值词表与装载期校验（`verify_defs` 调用的词表校验逐字不变，文案仍并列四值并点名 JSON pointer）；`x-common.note` 仍为自由注记、零计入。若将来需要「降级债表」，按 `ArchiInterfaceAsset.categories` 的同一路径补进接口资产（一条 DTO 字段），MUST NOT 复活索引文件。

## ADDED Requirements

### Requirement: 降级词表与取值校验（债表随索引退役）

`x-common.degraded` 的取值 SHALL 封闭为**四值词表**：

| 值 | 语义 |
|---|---|
| `foreignElement` | 跨域 / 非直接子元素引用（目标契约不在此元素的直接子元素面内） |
| `noElement` | 目标无模型元素（如 hooks / 纯工具库 / 裸类型模块） |
| `unrepresentable` | 目标语言类型系统表达不了（如 JSX 形态、错误通道走 `Promise` reject） |
| `crossLanguage` | 规则表降级（`common.json` 的换算在目标语言侧的表达损失） |

- **词表封闭**：新增第五值 MUST 改本 requirement；`x-common.degraded` 的值 MUST 是上表四值之一的**字符串**——非字符串（如 `true`）与词表外值一律 `ApiError::Contract`，文案并列四值并点名 JSON pointer。`true` 不携带原因信息，故不收。
- **词表落点**：词表 SHALL 为 `api::schema` 内的单个常量（与校验判据同处），MUST NOT 进 `common.json`——该资产的语义封闭为**映射规则**。
- **与 IPC 面的降级哨兵不是一套东西**：本词表只管**契约资产**内的 `x-common.degraded`；`bindings.zod.ts` 里的 `degraded("原因")` 是**生成物 schema 面**的另一机制，两者的取值词表 MUST NOT 合并、MUST NOT 互相校验。
- **必须写的纪律（零机械闸）**：凡「引用不可达 / 不可表达」的类型位置 MUST 写 `x-common.degraded = <词>`；`x-common.note` 只作**自由注记**（人读），MUST NOT 承担判据。把「必须写」机械强制（判「不可达却未写标记」）不在本期——它需要跨元素可达性知识，属 `check` 面。
- **计数面已退役（本变更）**：MUST NOT 存在「每元素降级计数」的聚合读数（`INDEX.toml` 的 `degraded` 列已删除，`degraded_marks` 删除）；标记本身仍留在契约正文内、仍被装载期校验。MUST NOT 以「债不可见」为由复活索引；需要计数时按 `ArchiInterfaceAsset.categories` 的同一路径补进接口资产。
- **零影响**：现网唯一契约（`Backend.Infra.ArchiRuntime`）零 `degraded` 标记 ⇒ 本变更前后读数同为 0。

#### Scenario: 词表外值与非字符串值在装载期被拒

- **WHEN** 分别构造 `x-common.degraded = "typo"` 与 `x-common.degraded = true`
- **THEN** 两次均 `ApiError::Contract`，文案点名该标记的 JSON pointer 并列出四值；改为 `"noElement"` 后装载通过

#### Scenario: 计数列随索引退役

- **WHEN** 对一份含三处 `x-common.degraded` 的契约执行生成与检查
- **THEN** 生成物只有 `.i.rs` / `.i.ts` 两类；`INDEX.toml` 与 `degraded_marks` 在产品源码内零命中；`bindings` 与 `archi_module` 响应内不出现「每元素 degraded 计数」字段

#### Scenario: bootstrap 草稿零计入

- **WHEN** 对一个含 `x-common.note = "待剪枝：…"` 草稿条目的契约执行生成
- **THEN** 装载通过（`note` 是自由注记，不加校验）；任何「degraded 计数」读数零出现

## Module Contract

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

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-api:33` | `INDEX.toml` 的 form status 值域不动（整条） | 删除（本 delta 已在「契约资产形态」换面） |
| `desktop-archi-api:714` / `:833` / `:879` | `INDEX.toml` 的 `categories` 仍记 `class` / 键集合不变 | `ArchiInterfaceAsset.categories` 仍记 `class` / 键集合不变 |
| `desktop-archi-api:1002` | `INDEX.toml` / `.i.rs` / `.i.ts` 逐字节不变 | `.i.rs` / `.i.ts` 逐字节不变 |
| `desktop-archi-api:1064` 等 Module Contract 历史行 | `index_entries` / `generated_path_of` / `INDEX.toml` 的 `generated` 列 | 历史增量留档；新增本表为准 |
| `desktop-archi-api` 全文 43 处 `INDEX.toml` | 见上 | 活规则已换面；剩余为历史行与 scenario 举例，按本表逐行替换 |
