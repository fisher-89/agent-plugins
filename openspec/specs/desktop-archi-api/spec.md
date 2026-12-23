# desktop-archi-api Specification

## Purpose

定义模块资产的三份分工与生成链：`<archi_models_dir>/<分层目录…>/<叶段>.md` 写理由（无结构文档）、同目录 `<叶段>.schema.json` 写接口（**唯一凭据、手写真相**，装载与写闸共用 `validate_schema` 九道闸），`.i.rs` / `.i.ts` 为两类生成物；加上引用与命名规则、关键字集与类型映射、生成物落点与入口查找、零 diff 门挂载、语言无关纪律、`verify` 闭环与 `bootstrap` 双草稿、模块嵌套与选择性透传、TS 导出闭包取数面。

## Requirements

### Requirement: 契约资产形态与唯一手写真相

模块资产 SHALL 按**三份分工**落位，每份只回答一个问题，MUST NOT 相互兼答：

| # | 资产 | 载体 | 结构 | 回答的问题 |
|---|---|---|---|---|
| ① | 文档 | `<archi_models_dir>/<分层目录…>/<叶段>.md` | **无结构**（段落自定） | 跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景 |
| ② | 接口 | `<archi_models_dir>/<分层目录…>/<叶段>.schema.json` | JSON Schema（强结构） | 这条边跨过去时接触面长什么样 |
| ③ | 拓扑 | `<archi_graph_model_dir>/NN-<域>.toml` | TOML（强结构，见 `repo-archi-model`） | 谁在谁的里面、谁依赖谁 |

`<archi_dir>` 经 `foundation::layout::archi_dir`、资产目录取既有 `foundation::layout::archi_models_dir`（MUST NOT 行内字面量、MUST NOT 新增第二个目录派生函数）。`<分层目录…>` SHALL 是元素 FQN 的**祖先链镜像**（取 FQN 段链去掉叶段后的逐段路径：`Backend.Infra.ArchiRuntime` → `Backend/Infra/`），**文件名 SHALL 只取叶段**（`ArchiRuntime.md` / `ArchiRuntime.schema.json`——祖先链已由目录承载，再写进文件名会让同一段前缀在路径里累计两次并顶到 Windows `MAX_PATH`），元素身份仍是 FQN（目录 + 叶段拼回），目录只是布局。

- **接口的唯一凭据是 `<叶段>.schema.json`，零 md 回落**：读面（装载 / 判据 / 生成物投影）SHALL 只从 schema 取接口事实，MUST NOT 解析 md 的 fenced json；schema 不在盘 ⇒ 该元素「接口未写」（`present = false`）；schema 在盘但装载校验失败 ⇒ `ApiError` **停摆**（与模型结构错同族，MUST NOT 产出半真报告）。**「接口未写」不再是零判据**：`api = declared` 而 schema 不在盘 ⇒ 判据面报一条 `schemaMissing`（`warn`、`category = schema`，P4「声明有、资产无」）；**「留白」的正规形态仍是空 schema（`$defs {}` + `properties {}`）**，它与「还没写（文件缺）」严格可分——前者零判据、后者一条 `schemaMissing`。
- **文档无结构**：`<叶段>.md` MUST NOT 被任何解析器赋予段语义——零 `##` 段名白名单、零段数约束、零 fence 义务、零 H1 校验。`bootstrap` 的 doc 草稿给出 H1，但它不被任何闸校验。文档是**产品面**：架构页右栏「文档」段直接把路径交给 `FileViewerBlock` 渲染给用户读（人 + AI 共读），故它 MUST 可读、MUST 只留语义，且以**跨 api 视角**写、不按单个接口叙事：内容要点为定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界）/ 模块内共识 / 关键状态、枚举与配置 / 特殊场景（条件 → 反应）；段名与段数自定，有则写、无则省。单个 api 的语义与约束写进 schema 描述位（如 `x-function.description`），类型与签名形状由 schema 承载。文档写业务功能与注意事项，不写契约语法（`x-class` / `$ref` / 写闸 / 生成物等 schema 写法与取舍）。
- **名字清单的唯一持有者是 schema**：导出名 / 签名 / 类型形状的唯一持有者为 `properties` 与 `$defs` 的键。文档 MUST NOT 枚举导出名 / 签名 / 类型形状（含表格、列表、裸正文三种形态）——该纪律**只有 prompt 与知识文本承载，零机械闸**（闸随 md 解析器一起退役）。历史 `api-op` / `api-types` / `api-reexport` fence SHALL 被当作**普通文档内容**：读面零解析、`archi_api check` 零新增计数、MUST NOT 设 `legacyFenceFiles` 一类读数；其清理归专门一轮，MUST NOT 为「fence 是否残留」新增判据。
- **`api` 字段只表达资产②的存在意图，二值**：`declared`（承诺有接口）/ `none`（显式无接口面）。MUST NOT 新增第三值（如 `deferred`），作用面收窄为「是否期望资产②」一条：
  - `api = none` 而 `<叶段>.schema.json` 在盘 ⇒ `apiUnexpected`（P1，自相矛盾）。
  - `api = none` 而 schema 缺 ⇒ **零** `schemaMissing`（无接口面期望）。
  - `api = declared` 而模型写了 `doc` ⇒ **不检查**（`doc` 字段零判据读者，见下）。
- **`doc` 字段保留但零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它（指不到盘不报、写了不报、`api = declared` 元素写了也不报）；保留是为了外部工作区写了 `doc` 不突然变成 `unknownField` 结构错。`api = none` 元素的入口文档仍可由它声明，`archi_module` 会照原样投影（画布已不再呈现入口文档段）——那是呈现事实，不是判据。**文档债的判据是派生路径**（`docMissing` 只看 `<archi_models_dir>/<分层目录…>/<叶段>.md` 在不在盘），与 `doc` 字段无关。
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

### Requirement: 引用与命名规则

接口定义内的类型身份与引用关系 SHALL 遵循五条硬规则（来源面由 md fence 换为 schema 本体，规则内容不变）：

| # | 规则 | 违反后果 |
|---|---|---|
| 1 | 身份 SHALL 为 `$defs` **键名**，MUST NOT 为 pointer 路径 | 同名两处定义 → `ApiError` |
| 2 | 每个具名类型 SHALL 在顶层 `$defs` 定义恰一次；嵌套 `$defs` 一律提升且**原名保留** | 提升名碰撞 → `ApiError`，禁静默改名 |
| 3 | 本地 `$ref` 的 target SHALL 为 `$defs` 顶层条目；`properties.<k>` 的**外部 op 指针**是唯一例外（fragment 固定 `#/properties/<op>`，见「op reexport 契约词汇与生成物投影」） | 本地 `$ref` 指向 `properties` / `items` / `allOf/0` → `ApiError` |
| 4 | 多个 `$ref` 指向同一类型时 SHALL 只生成一个定义 | 重复定义 → `ApiError` |
| 5 | MUST NOT 按结构去重（字段类型序列相同不等于同一类型） | 合并即语义错 |

- **唯一导出面**：第一层 `properties` 的键 SHALL 是模块的公共导出，每键为四种落点之一——class（内联 `x-class`，或 `$ref` 指向 `$defs` 里的 `x-class` 条目）/ function（`x-function`）/ pure type（`$ref` 指向非 `x-class` 的 `$defs` 条目）/ **op reexport**（`$ref` 指向同 crate 子元素 schema 的 `#/properties/<op>`，导出类别恒为 Function）。`$defs` 是可选的形状库，**不必每键都导出**：未在 `properties` 出现的 `$defs` 条目是**内部定义**（内部 class / 内部 pure type）——生成器照常产出、元素内代码公开，但不进关系面、不可作关系名、不跑公共实现检查。**「内部」只约束关系面，不是语言可见性**：元素内部一律代码公开（生成物类型恒 `pub`，入口按元素 kind `pub use` / `pub(crate) use`），判据面 MUST NOT 为此新增元素内封装。
- **键空间互斥**：`properties` 的 function 键 MUST NOT 与 `$defs` 键重名；顶层内联 class 的同名 `$defs` 条目亦 MUST NOT 存在（同名不成两用）。导出的 pure type / `$defs` x-class 在 `properties` 有**同名** `$ref`（导出名 = 定义名；本地类型别名导出不在词汇内，op reexport 的别名键另属第四落点）。任一冲突即 `ApiError`，文案点名该名与冲突的键空间，MUST NOT 由后写者静默覆盖（JSON 对象会折叠成「后者胜」，丢一个导出而无任何报警）。op reexport 键只占 `properties` 一侧，MUST NOT 进 `$defs` 键集、MUST NOT 参与 `$defs` 伴生名冲突收集（见「op reexport 契约词汇与生成物投影」）。
- **跨元素 `$ref` SHALL 用相对文件路径**：同目录 `./<叶段>.schema.json#/$defs/<name>`；跨目录的前缀由两侧分层目录逐段求出（先上溯到公共祖先、再逐段下行），由**单点函数 `paths::ref_relative(from_fqn, to_fqn)`** 产出，MUST NOT 手算、MUST NOT 用自定义 URI scheme（实测 ajv 对 `module://X#/$defs/Y` 报 `can't resolve reference`，只认标准 URI）。op 指针同用这一函数（文件部分 + `#/properties/<op>`）。
- **跨元素 `$ref` 的前缀 SHALL 被逐字校验**：文件部分的 FQN 由**本元素分层目录 + 相对前缀**解出（文件名只剩叶段，单看串已不知道祖先链），再逐字比对规范形 `ref_relative(本FQN, 目标FQN) + <目标叶段>`；解不出（越界 / 带点的段）与不逐字相等都判 `ApiError`。少一个 `../` 会绕过 `apiRefMissing` 并在 `.i.ts` 里 import 一个不存在的路径、到编译期才炸。校验点 SHALL 是写闸与装载校验的**同一个** `validate_schema`（见「接口定义文件的装载校验与写闸」），文案 SHALL 给出期望串。`verify_ref_prefix` 遍历全部 `$ref` ⇒ op 指针的文件部分自动覆盖。
- **跨元素 `$ref` 只许指向公共导出**：`$ref` 的 `$defs` 名字必须在目标元素的 `properties` 导出（同名 `$ref`）；指向目标未导出的内部定义是 `apiRefMissing`（文案点名「未导出 / 内部」）。跨元素使用 MUST 先导出。op 指针的 fragment 键（`<op>`）同样必须在目标元素 `public_surface` 导出且**类别为 Function**——缺失 / 内部 / 类别非 Function（类型或 class）同判 `apiRefMissing`。
- **透传条目形态**：`$defs` 的透传条目 SHALL 带 `$ref`（值指向**同 crate、非引用方祖先**元素的 schema 文件 + `#/$defs/<name>`），兄弟键 SHALL ⊆ **注记集**（`description` / `$comment` / `title` / `examples` / `x-common`）——注记不携带断言，故与透传并存合法；任何结构关键字（`type` / `properties` / `enum` / `const` / `items` / `oneOf` / `default` / 数值界 / `x-class` / `x-constructor` / `x-static` …）与 `$ref` 并存即 `ApiError`（携带即沦为重复定义，文案并列注记集与出路）。透传目标 FQN 由本元素分层目录 + 相对前缀反查（落点即身份）。`$defs` 透传条目仍**只认** `#/$defs/<name>`——op 指针只在 `properties` 导出位接受。
- **本地 `$ref` 别名判死**：`$defs` 条目的 `$ref` MUST 指向**外部契约文件**；指向本文件 `#/$defs/<名>` 即 `ApiError`，出路「同文件复用直接写 `$ref`，别名无落点」。今天这种条目既不被代码要求、也不产任何文本（两渲染器对含 `$ref` 的条目早返回，透传段又解不出目标）——纯幽灵，判死而不是给它补渲染。`properties` 位指向本文件 `#/properties/<op>` 同判死（本地别名不是 op reexport：op 指针的 `$ref` MUST 指向外部子元素 schema 文件）。
- **透传判据单点**：「含 `$ref` ∧ 其余键 ⊆ 注记集」SHALL 只有一处实现，`Contract::from_schema`（`types` / `reexports` 二分）、`declared_types`（接口判据的类型面排除）、`local_defs`、`reexport_defs`、`def_shape`（`categories` 的 `reexport` 类目）与 `dto` 的 `assets.interface` 二分 MUST 共用，MUST NOT 各写一份；注记集 MUST 与条目层 / 值位允许集的注记子集是**同一个常量切片**（只定义一处，MUST NOT 两处各抄一份字面量）。渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。op reexport 的判定是**另一个** predicate（`is_op_reexport`，见「op reexport 契约词汇与生成物投影」），同属单点、MUST 共用。
- **`$id` / `title` / 落点三者一致**：`$id` MUST 等于 `<FQN>.schema.json`、`title` MUST 等于 FQN、落点（分层目录段 + 叶段主干）反查 MUST 等于 FQN；任一漂移即 `ApiError`（三处持有同一元素身份，漂移会让反查与报告文案指向不同元素）。

#### Scenario: 键空间撞名即报错（不静默覆盖）

- **WHEN** 某 schema 同时把 `T` 用作 `properties.T` 的 op 键与 `$defs.T` 的类型键
- **THEN** 写闸（`write` / `edit` 落盘前）与装载校验各报 `ApiError` 并点名 `T` 与两个键空间；盘上字节零变化（写闸分支）

#### Scenario: 本地 `$ref` 非顶层被拒而外部 op 指针放行

- **WHEN** 分别在 `$defs` 条目或值位写 `$ref: "#/properties/attr"` 或 `#/properties/x/items`（本地 `$ref`），并另在 `properties.<k>` 写外部 op 指针 `<相对前缀><叶段>.schema.json#/properties/<op>`
- **THEN** 前者报错（文案指明本地 `$ref` 的 target 不是 `$defs` 顶层条目）；后者通过形态白名单（文件部分逐字等于 `ref_relative`、`<op>` 过 `is_identifier`）；把同一外部 op 指针串写进 `$defs` 条目或值位即 `ApiError`（op 指针只在 `properties` 导出位接受）

#### Scenario: 跨元素 `$ref` 前缀逐字校验

- **WHEN** 某元素对子元素的透传写成 `"../Agent/Child.schema.json#/$defs/Y"`，而正确串是 `"../../Desktop/Agent/Child.schema.json#/$defs/Y"`
- **THEN** 写闸 `Err` 零落盘，文案并列「当前串」与「期望串」；改成正确串后落盘成功；op 指针文件部分写错前缀同样 `Err`（逐字同一判定）

#### Scenario: 注记可与 `$ref` 并存、本地别名判死

- **WHEN** 分别写透传条目 `{"$ref": "../../Desktop/Agent/Child.schema.json#/$defs/Y", "description": "Y 的透传", "$comment": "写者注"}`、同一 `$ref` 再加 `"type": "object"`、`{"$ref": "#/$defs/A"}`
- **THEN** 第一条写闸通过并被判为透传（`.i.ts` 出 `export { Y } from …`、`.i.rs` 出 `pub use …`，零本地定义）；第二条 `ApiError`（点名 `type` 与注记集）；第三条 `ApiError`（点名本地别名与「直接写 `$ref`」的出路）；三者盘上字节零变化（写闸分支）

#### Scenario: 同结构不同类型不合并

- **WHEN** schema 声明两个 `type: object` 且 `properties` 序列完全相同的类型 `TurnQuestion` 与 `ProjectConfig`
- **THEN** 生成两个独立定义、`$ref` 各自指向自己的键；MUST NOT 合并为一条

### Requirement: 关键字集、类型映射与错误面

接口定义 SHALL 只用标准 JSON Schema 关键字加**五个**扩展构造（`x-` 面封闭，MUST NOT 自造新的 `x-` 前缀键）：

| 关键字 | 语义 | 生成 |
|---|---|---|
| `object` / `const` / `default` / `oneOf` / `array` / `minimum` / `maximum` / `$ref` | 标准关键字（`enum` **已退役**，见本条末；`array` 与对象型 `additionalProperties` 在条目层与值位同为合法形态——条目层即**具名容器类型**，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」） | 见映射表 |
| `x-class` | 声明为类：`properties` 可含方法（`x-function`）与数据字段（其余值形态）；MUST 带 `type: "object"`、MUST NOT 带 `additionalProperties`；`required` 只允许列数据字段。顶层内联与 `$defs` 两处同一形状；公共 / 内部只由 `properties` 导出面决定（只约束关系面；元素内部代码面全公开） | `pub struct`（`pub(crate)` 字段；**零 inherent 访问器**——对外读面由 schema 显式 `&self` 方法承担）+ `trait <C>Protocol`（构造 / 静态 / 方法；impl 手写；实例方法接收器由 `x-function.mutates` 决定）/ `export interface <C>`（数据字段**可变、零 `readonly`**：schema 属性即全公开）+ `export interface <C>Constructor`（**仅当有构造 / 静态时产出**；`x-constructor` 缺省而有 `x-static` 时补隐式零参 `new (): <C>`；**`properties` 完全为空时零实例 interface**，`new` 与指向本类型的 `$ref` 一律落 `unknown`；不产值声明） |
| `x-function` | 函数签名：`params` / `returns` / `throw` / `async` / `owner` / `description` / `mutates`（只许 class 实例方法；§「接收者变异标记」）。模块级 `properties.<k>` 的值 = function 导出；class 条目内 = 方法 / `x-constructor` / `x-static` | 模块 function：`pub type <F> = fn(…) -> …;`（PascalCase 伴生类型别名，`pub`）+ 签名见证 `const _: <F> = super::<f>;` + 手写 `pub fn` / `.i.ts` 类型别名 `<F>`；class 成员：生成 `<C>Protocol` trait（`mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`），手写 `impl` |
| `x-common` | 自由注记（`unit` / `note` / `since` / `owner` / `tag`）+ `degraded`（取值受封闭四值词表校验） | 不变换 |
| `x-constructor` | **仅 `x-class` 条目**：规范构造入口，单个对象 `{ "x-function": { "params": [ … ] } }`，名字固定 `new`，`returns` / `throw` 禁止 | trait body `fn new(…) -> <C>` / `<C>Constructor` 的 `new (…)` |
| `x-static` | **仅 `x-class` 条目**：「名字 → `{ "x-function": { … } }`」类型级静态方法表，名字非 `new` 且并入方法名族，返回本类型即工厂 | trait body `fn <名>(…) -> R` / `<C>Constructor` 的 `<名> (…)` |

- **`x-function` 的落点 SHALL 封闭四处**：`properties.<k>.x-function`（模块操作）、`$defs.<T>.properties.<k>.x-function`（函数指针字段）、`$defs.<T>.x-constructor.x-function`（构造入口）与 `$defs.<T>.x-static.<名>.x-function`（静态方法，后两处只在 `x-class` 条目内可达）；其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层、`x-function` 自身子树）即 `ApiError` 并点名 JSON pointer。位置类错误的正确处置是**搬位置**，不是在渲染期兜底。
- **类成员按形状二分**：`$defs.<T>.properties.<k>` 带 `x-function` 即方法，否则即数据字段；字段值形态沿用对象字段的 `value_type` 空间（标量 / 数组 / `$ref` / 可空 / union；内联 object 的既有退化不变）。内联 object 在**值位**是协议内合法形态（匿名 struct：`properties` + `required` 表达字段与可选性），产物补齐属后续变更——登记在「条目层与值位的键集封闭」的已知静默清单 L1。
- **`properties.<k>` 的形态 SHALL 封闭三种**：`{ "x-function": { … } }`、`{ "$ref": "#/$defs/<名>" }`（且 `<名> ∈ $defs`）或 `{ "$ref": "<相对前缀><叶段>.schema.json#/properties/<op>" }`（同 crate 子元素 schema 的 **op reexport 指针**：fragment 固定 `#/properties/<op>`、`<op>` 过 `is_identifier`；别名键撞构造器名即写闸 `ApiError`，见「op reexport 契约词汇与生成物投影」）。其余形态（内联 `object` / 数组 / `oneOf` / 裸 `type`，以及 fragment 不是 `#/properties/<op>` 的 `$ref`）即 `ApiError`——内联 object 会经 `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`（编译通过、类型全丢），这是本闸存在的唯一理由。「想复用类型就放进 `$defs`，想声明操作就用 `x-function`，想以别名再导出子元素 op 就用 op 指针」。
- **`x-function` 内层是自由形状**：闸只判外层形态，MUST NOT 对 `x-function` 内层（`async` / `description` / `mutates` / `throw` / 将来可能有的 `deprecated`）做未知键校验（`x-constructor` 的 `returns` / `async` / `throw` 例外已由「类型的构造入口与静态方法」定形，`mutates` 的落点 / 值位由「接收者变异标记」定形，`throw` 的值位根由「错误通道 `throw`（函数级键）与 `outcome` 信封退役」定形，均属**语义**约束而非未知键闸）。值位封闭的遍历器 MUST 按此分流：签名内层不是 schema，只有 `params[].schema`、`returns` 与 `throw` 是值位根。
- **op 的散文说明 SHALL 落在 `x-function.description`**：写**调用方要知道的语义**（它做什么 / 边界在哪 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名（签名就在同一处，复述是第二事实源）。`Contract::from_schema` 装配 `ContractOp.signature` 时 SHALL **解包** `x-function` 并**丢弃** `description`（`emit` 只读 `params` / `returns` / `owner` / `throw`，渲染无关字段不进 emit 输入）。op reexport 键没有 `x-function`——其 `ContractOp.signature` 恒为 `{}`、`reexport` 位记目标（见「op reexport 契约词汇与生成物投影」）。
- **`$defs.<T>.description` 承载类型语义**，并 SHALL 进 `.i.rs` 的类型级注释（字段位与 `oneOf` 分支位同款；语义规则见「类型出生与生成属性策略」）；`$comment` 只承载**写者纪律**（人读、不生成），MUST NOT 被任何判据读取。
- **注解载体三选封闭**：`description`（进 `.i.*` 文档注释的语义：类型 / 字段 / 变体三处；TS 侧的逐值注释本变更留白）/ `$comment`（只在源文件）/ `x-*`（只在本表**五项**内）。JSONC 行注释 MUST NOT 采纳（解析器多一份真相）。`title` / `examples` 是**标准注记键**（不携带断言、可有零消费者）：它们进两张允许集的注记子集、可与透传的 `$ref` 并存，但 MUST NOT 被当作文档注释的第四类载体。
- **封闭词表 MUST 用 `oneOf: [{const, description}]` 表达**：`$defs` 条目顶层的 `enum` 数组已退役（装载期 `ApiError`，见「接口定义文件的装载校验与写闸」⑨）；`const` 只在 `oneOf` / `anyOf` 分支内合法且 MUST 是标量。退役理由：同一语义两种写法就是第二份真相，且两条路今天各缺一半（`enum` 数组没有逐值语义落点、`oneOf` + `const` 在 Rust 侧落 `Variant0` 兜底）。`oneOf` 与 `anyOf` MUST NOT 并存（两层同判，见「条目层与值位的键集封闭」G4）：两键并存时条目层优先 `oneOf`、值位优先 `anyOf`，同一份 schema 在两处含义不同。
- 映射表（`object` → `struct` / `interface`；`oneOf` / `anyOf` 的**全 `const` 分支** → Rust `enum`（unit variant + 逐变体 `///`）/ TS 字面量联合、**带负载分支** → 带负载 `enum` / union；`x-class` → `pub struct`（`pub(crate)` 字段，零 inherent 访问器）+ `pub trait <C>Protocol`（实例方法 `mutates: true` ⇒ `&mut self`，缺省 / `false` ⇒ `&self`）/ `export interface <C>` + `<C>Constructor`（仅当有构造 / 静态时；数据字段为**可变**属性，零 `readonly`）；`x-constructor` / `x-static` → trait body 的 `fn new(…) -> <C>` / `fn <名>(…) -> R` 与 `<C>Constructor` 的同名成员（无值声明；语义定义归「类型的构造入口与静态方法」，写法属生成器决策）；标量 → newtype / 别名；**具名容器（条目层 `array` / `map`）→ Rust newtype 元组结构体（`Vec<T>` / `BTreeMap<String, T>`）/ TS 类型别名（`T[]` / `Record<string, T>`）**；非 `required` 字段 → `Option<T>` / `{field}?: T`；显式 null 三分支 → `Option<T>` / `T | null`；`x-function` → `pub type <F>` + 见证 + `pub fn` / `export type <F>` + `(…) => R`；`throw` 值位（函数级错误通道）→ Rust `Result<T, E>` / TS `{ ok: T } | { err: E }`——两槽模板由渲染器原生硬编码，不经 `common.json`，`T` 缺省 → `Result<(), E>` / `{ ok: void } | { err: E }`）与两条位置分派纪律 SHALL 逐条不变（`enum` 行的退役见上一条）。
- **可选与可空两轴、纯 null 档**、**数组元素位可空加括号**、**标量必 newtype 不 trait**、**构造器名 MUST NOT 作模块 op**（模块级 `properties` 键出现 `new` / `default` / `from_*` / `build` / `with_*` / `empty` / `never` / `open` 即 `apiConstructorDeclared`；**类型级构造改走 `$defs.<T>.x-constructor`**，`$defs` 条目的 `properties.new` 同样被拒但与模块面判据分立；op reexport 的**别名键**同受此禁——`is_constructor(别名)` ⇒ 写闸 `ApiError` 专用文案、点名叫法与出路，不落 `apiConstructorDeclared`；目标 op 自身是构造器名不新增规则，由子侧 `apiConstructorDeclared` 兜住）、**枚举列举由函数承担**、**泛型不支持**、**TS 侧不做品牌类型**、**`common.json` 只承载映射规则** —— 除「构造器」一条按上述改写外，其余各条逐字沿用。
- **两道人字闸（改写落点，判据内容不变）**：① **装载期**（`validate_schema` 同一实现）**七族名字**——`properties` 键 / `$defs` 键 / 透传键 / `x-function.params[].name` / `$defs` 条目的第一层 `properties` 键 / `x-function.owner` / `$ref` 末段名——MUST 是 ASCII 标识符 `[A-Za-z_][A-Za-z0-9_]*`，不成立即 `ApiError` 并点名族别与 pointer（`x-constructor` 的名字固定 `new`、不设槽位；`x-static` 的键并入「方法名」族，族别数仍七）；同趟遍历另判 `x-function` 落点、`required ⊆ properties` 与 `x-class` 的骨架判据（`type` / 无 `additionalProperties` / `required` 只列数据字段；见「类型的构造入口与静态方法」）。② **渲染期**一切来自契约的字符串字面量与注释 MUST 经该语言单点转义；`emit` 内零标识符判据、两侧 `value_type` 零 `x-function` 分支是它的机械判据。
- **四条明确不做**逐字沿用（`x-interface` / `x-nominal` / `x-singleSource` 独立构造、自造协议记法、L/S 双层锁、Zod 作通用载体）。

#### Scenario: 内联 object 在写闸即被拒

- **WHEN** `write` 落一份把 `properties.send` 写成 `{"type": "object", "properties": {...}}` 的 schema
- **THEN** `Err` 零落盘，文案给出二选一形态与「想复用类型就放进 `$defs`」的出路；该内联形态 MUST NOT 抵达 `emit`（否则 TS 侧静默退化为 `Record<string, unknown>`）

#### Scenario: 函数指针字段与模块操作可辨

- **WHEN** schema 同时含 `properties.parse` 的 `x-function` 与 `$defs.Widget.properties.parse` 的 `x-function`
- **THEN** 两处落点均合法（封闭四处中的前两处）；前者生成为模块级 `pub fn`，后者生成为 `pub parse: fn(&str) -> …` 字段，互不吞并

#### Scenario: `x-function.description` 进契约但不进 emit

- **WHEN** 某 op 的 `x-function` 带 `description` 与 `returns`，装载后取 `ContractOp.signature`
- **THEN** `signature` 恰为解包后的 `{params, returns, owner?}`（`description` 已丢弃）；`.i.rs` 的签名见证与不带 `description` 时逐字节相同

#### Scenario: `x-class` 的字段与方法并存

- **WHEN** 写 `{"$defs":{"Store":{"type":"object","x-class":true,"properties":{"count":{"type":"integer"},"open":{"x-function":{"returns":{"type":"boolean"}}}},"required":["count"]}}}`
- **THEN** `verify_defs` 通过；`.i.ts` 出 `count: number;` 与 `open: () => boolean;`；`.i.rs` 出 struct 字段 `pub(crate) count: i64` 与 trait 方法 `fn open(&self) -> bool;`（零 inherent 访问器）；去掉 `required` 后字段两侧变可选（`count?: number;` / `Option<i64>`）

#### Scenario: `required` 列方法即错

- **WHEN** `x-class` 条目的 `required` 列出 `properties.open`（`open` 带 `x-function`）
- **THEN** `ApiError`，文案点名 `$defs.Store.required[0]` 与 `open`，并给出「`required` 只列数据字段」的出路

#### Scenario: 自造 `x-` 键被拒

- **WHEN** schema 顶层出现 `x-note` / `x-owner` 一类新前缀键，或 `properties.<k>` 出现 `x-deprecated`
- **THEN** 前者触发「零未知顶层键」`ApiError`（文案列封闭六项与 `x-` 面五项）；后者触发形态白名单 `ApiError`（`properties.<k>` 只允许 `x-function` 或 `$ref`）；`$defs` 条目层出现表外前缀键另由键集封闭拒收（点名条目与键）

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** schema 的**模块级** `properties` 出现键 `new`（带 `x-function`）
- **THEN** 报 `apiConstructorDeclared` 并点名该 op；删掉该键后模块级不再出现 `new()`，构造入口改由 `$defs.<T>.x-constructor` 声明（零字段 object 条目仍自动产 `new()`）

#### Scenario: op reexport 别名撞构造器名由写闸拒收

- **WHEN** 分别把 `properties.open` / `properties.with_validate` 写成外部 op 指针（目标 op 合法），再把 `properties.ask_validate` 写成同样形态
- **THEN** 前两者写闸 `ApiError` 且零落盘，文案点名别名与出路（「模块级 op 别名 MUST NOT 用构造器名；构造入口写 `$defs.<T>.x-constructor` / `x-static`；别名改叫 `ask_validate` 一类」），**不**落 `apiConstructorDeclared`（装载期结构上收不到）；后者 `Ok` 落盘并在响应追加「接口已校验」

#### Scenario: 封闭词表的两种写法只有一种合法

- **WHEN** 分别写 `{"$defs": {"Mode": {"enum": ["a", "b"]}}}` 与 `{"$defs": {"Mode": {"oneOf": [{"const": "a", "description": "甲"}, {"const": "b"}]}, "properties": {"Mode": {"$ref": "#/$defs/Mode"}}}}`
- **THEN** 前者 `ApiError`（文案点名 `$defs.Mode.enum` 与 `oneOf` + `const` 的出路）；后者写闸通过，`.i.rs` 出两个 unit variant（首个带 `/// 甲`）、`.i.ts` 出 `export type Mode = 'a' | 'b';`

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
- **`<root>` 的残留语义（正名）**：`path.first()` 经 `normalize_root` 归一后的形态**只服务透传命名与 crate 归属**：`module_name` 取末段（TS import 名）；`rust_module_path` 取相对 crate `src/` 的**逐段**路径（`.../src` → `crate`、`.../src/a/b` → `crate::a::b`；`lib.rs` / `main.rs` / `mod.rs` 收尾按 crate 根 / 父目录处理，单文件 `.rs` 取主干；任一段非合法模块段即 `None`）；`crate_root` 取 `src` 段的父目录，无 `src` 时按 `crates/<组>/<名>` 识别 crate 目录，两者皆无（前端目录 / 相对 `src`）⇒ `None`。MUST NOT 参与入口派生、MUST NOT 参与生成物落点、MUST NOT 参与 `.i` 归属。`path` 条目仍以源扩展名结尾判文件型（型态判据），但该型态**不再影响入口**。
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
- **TS 侧 `import type` 路径 SHALL 由入口到入口派生**：specifier = 从来源入口所在目录到目标生成物主干（`<目标入口主干>.i`，无 `.ts` 扩展）的相对路径——同目录 `./<主干>.i`、跨目录先上溯公共祖先再逐段下行。单点 SHALL 是 `paths::ts_import_specifier(from_entry, to_entry) -> Option<String>`：两侧都须是 TS 源入口，非法形态或目标无可用入口 ⇒ `None`，渲染器只出 `// 透传自 <FQN>` 注释。MUST NOT 在渲染器手算 `../` 层数；`EntryForm` 三值保留为入口形态投影（`EmitTarget.form`），MUST NOT 参与 specifier 派生。`.i.ts` 生成物落点仍与入口同级；透传语料按语言拆两份（`nested-ref` 钉 Rust 模块路径、`nested-ref-ts` 钉深度 2 的 `./drift/mod.i`，契约与模型其余内容逐字相同）。
- **MUST NOT 生成 `_ext.rs`**：生成物只含类型定义与自动构造器；`impl` 块写在模块内任意手写文件。生成 / 手写分离靠**文件命名**（`.i.rs` / `.i.ts`）而非目录分离。
- **不强制模块成目录，也不禁止目录成模块**：单文件根元素 MUST 声明 `entry = <根文件自身>`；目录型根 MUST 显式声明入口（约定默认已不存在）。MUST NOT 因「目录型根没有入口」要求新增字段或解析分支——`entry` 就是那个字段。
- **入口编排 SHALL 固定为**：入口文件顶部 `#[path = "<文件名>"] mod api_gen;` + 重导出——`package` 元素用 `pub use api_gen::*;`（公共边界），`module` / `composite` 元素用 `pub(crate) use api_gen::*;`（crate 内部）；既有 `pub mod` 声明原样不动；同名类型冲突由编译器报 E0255，不会静默覆盖。
- **生成物可见性分档**：`.i.rs` / `.i.ts` 的**类型声明恒 `pub` / `export`**（不随元素 kind 变化）；crate 外可达性由**实现文件的重导出**与模块声明共同决定。`package` = 公共边界（`pub use`）；`module` = crate 内部（`pub(crate) use`）。透传条目的可见性**跟随目标元素**：目标为 `module` 时生成 `pub(crate) use`，MUST NOT 因引用方是 `package` 而把内部类型对外提升。TS 侧无 `pub(crate)` 对应物：内部 `.i.ts` 仍 `export`，外泄边界由包入口 barrel（不重导出）承担。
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
- **TS 侧形状校验的机制前提**：实现侧 SHALL 用**命名空间** type 导入（`import type * as apiGen from '<本模块>'`）引用生成的 `.i.ts` 并标注返回类型；类型面一并对外时写 `export type <T> = apiGen.<T>;`（与同名 `export const` 各自占据类型面 / 值面）。**具名 type 导入（`import type { <C> }` / `import type { <C>Constructor }`）MUST NOT 成为实现引导**：实现模块导出与契约同名的值，二者在同一模块构成声明合并，`tsc` 报 TS2395（`Individual declarations in merged declaration … must be all exported or all local`）；`export class <C>` 走具名导入同样报 TS2395 + TS2440。`.i.ts` 头注释的 `USAGE_LINES`、`check` 的 TS 出路文案与本节 SHALL 同一口径，且头注释 MUST NOT 出现 `import type {` 形态。`isolatedModules` 下重导出须写 `export type { … }`；`verbatimModuleSyntax` 开启时 `const <C> … ; export { <C> };` 的延迟导出会因「该名仅解析为类型」被拒（TS1448），故推荐形态是命名空间导入 + 直接 `export const`。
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

### Requirement: 语言无关纪律与语言特定落点

契约资产层 SHALL 与语言无关，语言特定能力 SHALL 只落取数器与渲染器：

```
语言无关    models · api 契约 · docs · graph · 漂移与契约判据 · FQN
────────────────────────────────────────────────────────────────
语言特定    api/extract/{rust,ts}.rs（取数器，仅 bootstrap）· api/emit/{rust,ts}.rs（生成物投影）
```

- `crate` 是 Rust 工具链概念，架构层 MUST NOT 依赖：`dto::ElementKind` 无语言字段的原则已被遵守，契约格式 MUST NOT 重复 models 注释里的历史错误（`02-backend-core.toml:2` 写「Cargo `[dependencies]`」、`06-frontend.toml:3` 写「import 证据」）。
- `<叶段>.md` / `<叶段>.schema.json` 内 MUST NOT 出现 `crate` / `Cargo.toml` / `Rust` / `TypeScript` 一类语言专有词（`x-common.note` 里说明具体语言的实现细节除外，且须显式标注为注记）。
- **生成物按模块落盘，MUST NOT 按 crate 聚合**：按 crate 聚合会让架构层依赖语言概念，且 diff 粒度串味。
- **跨语言语义标注**：语言能力缺失 SHALL 经 `x-common.degraded` 显式留痕，取值 MUST 来自**封闭四值词表**（`foreignElement` / `noElement` / `unrepresentable` / `crossLanguage`，见「降级词表与取值校验（债表随索引退役）」）；旧口径的两类（错误通道走 `Promise` reject、TS 结构化类型无法强制实现）分别是该词表里的 `unrepresentable` 与 `crossLanguage` 两值，MUST NOT 作为并列的第二套分类并存。降级是机制属性，MUST NOT 靠散文掩盖。

#### Scenario: 资产面零语言词

- **WHEN** 审查两份资产（`.md` / `.schema.json`）的全部文本
- **THEN** 零 `crate` / `Cargo.toml` / `Rust` / `TypeScript` 词（注记内标注为注记的语言说明除外）；语言词只出现在 `api/extract/**` 与 `api/emit/**` 的源码注释里

#### Scenario: 降级词表封闭且可枚举

- **WHEN** 取各契约内全部 `x-common.degraded` 出现点
- **THEN** 取值只来自四值词表（逐值可枚举）；词表外值与非字符串值在装载期即契约错误（文案并列四值）；新增第五值 MUST 改本 requirement 与「降级词表与取值校验（债表随索引退役）」，MUST NOT 自由发挥

### Requirement: 生成器、verify 闭环与 bootstrap 剪枝

`verify` SHALL 定义为机械判定而非独立模式：**生成 + 生成物检查（零写入，比对在单一实现内完成）+ 语言编译器**，另加**写闸**（接口文件上盘即合法）。MUST NOT 引入归一函数、双层锁或语义 diff 比对器。

- **判定在 core，写盘在 infra/archi**：接口文件的装载校验、生成物渲染、判据求值 SHALL 全部落 `crates/core/archi/src/api/**`（纯读、零写盘、零 spawn）；唯一写盘面 SHALL 为 `crates/infra/archi` 的 `write_artifacts` 单点。
- **生成 / 检查 / 草稿三出口封闭**：生成（写**两类**生成物：`<入口主干>.i.rs` / `<入口主干>.i.ts`）、检查（生成到内存后与磁盘比对，零写入）、草稿（`bootstrap` 输出**双草稿**，不写盘）。生成 SHALL 幂等。MUST NOT 让生成写 `.schema.json`（它是手写真相），MUST NOT 写 `INDEX.toml`（已删除）。
- **`bootstrap` 的出口形状**：`api::bootstrap(root, element)` SHALL 返回两段文本（schema 骨架 + doc 骨架）；agent 工具 `archi_api(bootstrap)` 回 `{ "schema": "…", "doc": "…" }` 两键，内容与该函数逐字相同。
- **`verify` 覆盖不到的三件事 SHALL 显式列出**：bootstrap 方向（代码 → 接口草稿，一次性迁移工具，非常态门禁）、跨模块语义不变量（散文 + 专项测试）、生成器自身正确性（生成器自己的单测）。
- **bootstrap SHALL 走 AST，MUST NOT 正则抽签名**（Rust 多行签名占 30–62%，`grep` 单行抽取会截半）；TS 侧同样只认 AST 形态——`export function`、`export const` 的箭头 / 函数表达式、`export class` 的公共成员（声明与 class 表达式），MUST NOT 用源码文本匹配或正则推断导出形态。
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

### Requirement: 模块嵌套与选择性透传

父子元素的接口关系 SHALL 遵循「父 → 子」单向：父元素的 `$defs` SHALL **逐项**列出它透传的子元素导出，MUST NOT 由「子元素面的并集」自动推导。

透传 SHALL 同时表达于两处且互相一致：

| 载体 | 内容 | 用途 |
|---|---|---|
| 父 `<叶段>.schema.json` 的 `$defs` | 本地定义 **+ 透传项（带 `$ref`，目标 = 同 crate 非祖先元素 schema + `#/$defs/<name>`；兄弟键只许注记集）** | 机器检查 + 生成物（悬空引用编译期即报） |
| 父 `<叶段>.md` 散文 | 透传意图（人读，MUST NOT 枚举名字清单） | 人读 |

六条结构规则：

1. 透传条目 SHALL 带 `$ref`（指向同 crate、非引用方祖先元素的 schema `$defs` 条目），兄弟键 SHALL ⊆ 注记集（`description` / `$comment` / `title` / `examples` / `x-common`），MUST NOT 携带结构关键字；`$ref` 指向本文件 `#/$defs/<名>` 的本地别名一律判死（见「引用与命名规则」）；`api-reexport` fence 与「散文透传列表 ≡ fence 键集」的旧规则（及其 `apiReexportDrift` 判据）**随之退役**——散文面无结构、fence 面不再被读取。
2. 父 `$defs` 与任一子元素 `$defs` 的**类型名交集必须为空**（`apiShadowing`）；MUST NOT 依赖编译器兜住（实测 `pub use drift::*` + 同名 `struct` 只给 warning）。
3. 透传目标与跨模块 `$ref` SHALL 与引用方**同属一个 crate** 且目标**不是引用方的祖先**（兄弟 / 更深 / 同 crate 旁支均可）；目标 schema 必须在盘且该元素 `api = declared`。跨 crate 引用或指向祖先报 `apiRefMissing`。
4. 嵌套元素的父子 MUST 同属**一个 crate**（Rust 侧跨 crate 父子即 `cyclic package dependency`）⇒ `apiNestedCrossCrate`；TS 侧无此约束。
5. 子元素 MUST NOT 依赖父元素（含类型）；共享类型 SHALL 下沉到兄弟元素或消解依赖——该规则由既有 `UndeclaredDependency` 判据报，本能力 MUST NOT 新增第二条判据。
6. 透传**可递归但不展开**：A ⊃ B ⊃ C 时 A 只声明透传 B，B 内部已透传 C 则自动带出。

两条推论（逐字沿用）：**透传是选择性的**（父契约逐项手写，MUST NOT 自动推导）；**环依赖从此不可能**（跨元素 `$ref` 只剩父→子、兄弟与更深，不回指祖先）。另两条明确否决逐字沿用：MUST NOT 新增契约层依赖判据；契约记录「提供什么」不记录「实现了什么」。

#### Scenario: 父契约逐项声明而不自动推导

- **WHEN** 为 `Desktop.Components.Agent` 写接口：`$defs` 只声明 barrel 实际重导出的 7 个名字中的 2 个（`AgentInput` / `AgentSessionView`），其余重导出项后续逐条追加，`AgentBlocks` / `AgentError` / `ToolCards` 三个子元素不出现
- **THEN** `$defs` 恰 2 条透传条目（带 `$ref`）、零本地定义；三个未导出子元素零出现；生成的 `.i.ts` 为 `export { AgentInput } from …` / `export { AgentSessionView } from …`；代码侧闭包可达 7 名**不构成**「应自动含 7 条」的判据

#### Scenario: 透传条目带结构关键字即错

- **WHEN** 父 `$defs` 的透传条目同时写 `$ref` 与 `type: object` / `properties`
- **THEN** 写闸与装载校验各报 `ApiError`（透传条目只许注记与 `$ref` 并存）；`apiShadowing` 亦报（与子元素类型名交集非空）

#### Scenario: 透传条目可带注记

- **WHEN** 父 `$defs` 的透传条目写 `{"$ref": "<子元素>.schema.json#/$defs/Y", "description": "透传 Y"}`（无结构关键字）
- **THEN** 写闸通过、`.i.ts` 仍出 `export { Y } from …`、`ArchiInterfaceAsset.categories.reexport` 仍计 1（注记不改变透传归类）

#### Scenario: 散文不再承担透传键集

- **WHEN** 父元素文档的散文列了 5 条透传导出名而 `$defs` 只声明 2 条
- **THEN** 零判据、零错误、零计数（散文无结构、名字清单唯一持有者是 schema）；该不一致属 prompt 纪律面，MUST NOT 被任何闸或判据抓取

#### Scenario: 跨 crate 与祖先引用各报其判据

- **WHEN** 分别构造「同 crate 父接口 `$ref` 孙辈元素」「同 crate 父接口 `$ref` 兄弟元素」「跨 crate 的 `$ref`」「子接口 `$ref` 祖先元素」与「父子元素分属两个 crate」
- **THEN** 前两者零 `apiRefMissing`（同 crate 兄弟 / 更深可表达）；跨 crate 引用与指向祖先各一条 `apiRefMissing`；父子分属两个 crate 另报 `apiNestedCrossCrate`；各判据都点名涉事 FQN

### Requirement: 属性键与 required 的自洽闸

装载期（`api::contract::verify`）SHALL 在既有一趟遍历内续判一条**契约自洽**规则：`$defs.<name>.required` 的每个元素 MUST 是同条目 `$defs.<name>.properties` 的键；悬垂即 `ApiError::Contract`，文案 SHALL 带 JSON pointer `$defs.<name>.required[<i>]` 并列该元素。

- **不新增族别数**：属性键（首层 `properties` 键）已由闸一 ⑤ 族判 ASCII 标识符；闭合性成立即 `required` 元素的标识符性**自动传递**，故本规则 MUST NOT 引入第二个族别词、MUST NOT 拆分第二个公开入口、MUST NOT 落 `schema::verify_defs` 或 `emit`（`emit` 侧零 `is_identifier` 调用是既有 D45 纪律的机械判据）。
- **理由**：`required: ["nmae"]`（笔误）今天会静默把 `name` 渲染为**可选**——又一条「判据绿而产物错」。`required` 与 `properties` 两键集不闭合，产物就与作者意图分离，且两侧产物（`Option<T>` / `T?`）会一致地错，编译器兜不住。
- **出路文案 SHALL 族别化**：属性键族与 `required` 族的错误 MUST 带 pointer（`$defs.<name>.properties.<key>` / `$defs.<name>.required[<i>]`）并给出一条可执行出路——「属性键必须是标识符；`data-testid` 一类键不进契约（前端契约须避开 DOM 测试属性）；人类可读的措辞写散文区」。通用句（「MUST NOT 含空格 / 连字符 / 点」）只说「非法」不说「怎么办」，不足以让作者一次改对。
- **`x-class` 的 `required` 只列数据字段**：`x-class` 条目的 `required` 元素 MUST 是同条目 `properties` 中不带 `x-function` 的键；列方法即 `ApiError`，文案点名 `$defs.<name>.required[<i>]` 与方法名。该判据落在 `schema::verify_defs` 的 x-class 骨架分支（与悬垂检查分工：悬垂看键是否存在，本条看成员类别）。
- **两条明确否决**（MUST NOT 实现，MUST NOT 由后续变更顺手加回而不改本 requirement）：

  | 否决项 | 理由 |
  |---|---|
  | TS 侧加引号形态（`'data-testid': string`） | 会让同一 schema 两侧产物形态不同（Rust 无「带引号字段名」形态，`r#` 只接受标识符）——正是 D47 纪律要消灭的不对称 |
  | 契约加 `x-key` 重命名映射 | 引入第二套命名体系（契约名 ≠ 源码名），判据面的名字闸与渲染期的插值点会各读一套名字，族别词随之失真 |

#### Scenario: `data-testid` 属性键在装载期被拦且文案给出路

- **WHEN** 契约的 `$defs.Widget.properties` 出现键 `data-testid`
- **THEN** 装载期返回 `ApiError::Contract`，文案含 pointer `$defs.Widget.properties.data-testid` 与「`data-testid` 一类键不进契约」的出路句；四类生成物零产出（`emit` 侧不产 `data-testid: string;` 一类不可编译文本）

#### Scenario: required 悬垂即契约错误

- **WHEN** 契约写 `properties: { "name": { "type": "string" } }` 而 `required: ["nmae"]`
- **THEN** 装载期报错并点名 `$defs.<name>.required[0]` 与 `nmae`；改为 `required: ["name"]` 后通过，且 `name` 两侧都渲染为必填（`pub name: String` / `name: string`）

#### Scenario: 自洽契约零误伤

- **WHEN** 对现网唯一契约（`Backend.Infra.ArchiRuntime`，`properties` 为空对象且零 `required`）与任意 `required ⊆ properties` 的契约执行装载
- **THEN** 两者均通过；装载产物与改动前逐字相同

### Requirement: 降级词表与取值校验（债表随索引退役）

`x-common.degraded` 的取值 SHALL 封闭为**四值词表**：

| 值 | 语义 |
|---|---|
| `foreignElement` | 跨 crate / 指向祖先的不可达引用（同 crate 兄弟 / 更深已可表达） |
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
### Requirement: TS 导出闭包的取数面

`api::extract::extract_element` SHALL 对 TypeScript / JavaScript 元素产出**入口导出闭包**：从实现入口出发，沿 `export … from` 一跳或多跳并入目标文件的导出；入口自身的 `export { A, B }`（无 `from`）SHALL 按名字取回本文件声明（含未导出声明）或转成指向 import 来源的具名透传。闭包 SHALL 是该元素「代码导出集」的唯一来源（判据的导出集一侧与 `bootstrap` 草稿同源），MUST NOT 存在第二份 TS 导出集口径。

- **入口唯一全量起点**：只有从入口可达的导出进公共面——入口自身声明的导出，加上入口 re-export 可达链上的导出。MUST NOT 把元素目录下**未被入口聚合**的文件导出并入：那是「入口 = 公共面」之外的第二套定义。入口读不到 ⇒ 空集（既有语义逐字不变，缺口由 `apiEntryMissing` 报）。
- **具名名单精确**：`export { A } from './x'` / `export type { A } from './x'` SHALL 只把 `A` 入集，MUST NOT 把 `./x` 的全部导出并入（虚增面）。`export { A as B } from './x'` SHALL 在 `./x` 取 `A`、以 **`B`** 入集（改名如实反映，MUST NOT 以 `A` 入集）。
- **本文件具名导出按名字取回**：`export { A, B as C }`（无 `from`）SHALL 按名字取回本文件顶层声明（含未导出声明）：class / interface 的成员随 `owner` 同步改名，`export type { … }` / `{ type A }` 把面收窄为类型（own 成员与继承成员同批）。名字指向 `import` 绑定时 SHALL 转成指向该 import 来源的具名透传（与 `export { A } from './x'` 同口径，specifier 解析仍归闭包）；本文件声明与 import 绑定都找不到的名字 SHALL 静默跳过（不猜、零 finding）。对外名 `default`（`export { A as default }`）MUST NOT 产出——与 `export default` 同一留白口径。
- **通配取全量面**：`export * from './x'` SHALL 取 `./x` 的导出面（`./x` 自身再含 re-export 时递归同理）；`export *` 与逐名 re-export 在闭包内 SHALL 等价——同一簇文件的两种写法产出同名同 kind 同 face 的集合。`components/ui/index.ts` 的 **39 条 `export *`** 即本仓该形态的唯一批量实例（`Components.Ui` 的导出集 = 39 个模块的导出面）。
- **导出类型轴（value / type）**：`ApiSymbol` SHALL 带 `face`（`Type` / `Value` / `Both`）与 `type_only` 来源位，由 AST 导出形态判定：`export function`、`export const` 的箭头 / 函数表达式为 `Value`，`export type` / `interface` 为 `Type`，`export class` / `enum` 为 `Both`，调用初始化式的 `export const` 为 `Value`。**存在性判据按 `kind + name`，不按 `face` 分叉**：type-only 路径把面收窄为 `Type` 后符号仍存在（函数 op / class 成员 / `$defs` 类型各自按 kind 认领）；`apiUndeclared` 用 `type_only` 来源位排除面收窄噪声。
- **type-only 透传**：`export type {…}`、`{ type A }` 与 `export type *` SHALL 标 type-only；闭包递归时对声明面做 `face.type_only()` **面收窄**（`Value` / `Both` → `Type`，符号不丢弃），并把 `type_only` 置真；class 的成员与继承链同批随行（实例形状是类型承诺）。visited 键 MUST 含该模式位——同一文件以 value / type-only 两种含义到达时应各展开一次；去重时来源位取**与**（任一路径是值路径即假）。
- **函数值三形态**：`export function`（`body` 非空且非 `declare`）、`export const` 的箭头函数与函数表达式 SHALL 产出 `Function`；名字恒取绑定名（`const f = function inner() {}` 的 `inner` 不外露）；无 body 的 ambient / overload 签名不算实现。
- **class 公共成员**：`export class`（声明与 class 表达式）SHALL 同时产出类型符号（`Both`）与成员函数符号（`owner` = 类名）：实例 / 静态方法、构造器（映射为 `new`）、字段的函数初始化式，以及**声明成员**——`abstract` 方法、可选方法（`foo?(): T`）、`abstract` 函数类型属性与可选的函数类型属性（`foo?: () => T`；签名取方法 / `TSFunctionType` 类型注解）。`private` / `protected` / `#name` / getter / setter / computed key / `declare` 字段 / 非 `abstract` 的非可选无 body 签名（重载与 ambient）MUST NOT 进公共面。判定 SHALL 基于 AST 节点与枚举，MUST NOT 做源码文本匹配。
- **interface 公共成员**：`export interface` SHALL 同时产出类型符号（`Type`）与成员函数符号（`owner` = interface 名）：方法签名与内联函数类型的属性签名；getter / setter / computed key / 数据属性 / 索引签名 MUST NOT 进成员面（与 class 的公共面口径一致）。
- **继承链物化（class / interface）**：`extends` 链上的公共成员 SHALL 克隆为派生类型的成员（`owner` = 派生名），使判据的 `owner == class` 精确匹配对继承成员成立：class 的 `extends` 与 interface 的 `extends` 都参与；`implements` MUST NOT 参与——它只断言兼容性，不提供实现（把 interface 成员当 class 成员会把「声明了但没实现」判绿）。祖先解析 SHALL 覆盖同文件声明、具名 import、具名 / 通配 re-export（barrel）与 default import；继承成员保留定义处的 `file` / `line`；own / 近祖先同名优先，环与菱形由 visited 收敛。解析不到的祖先（仓外 / mixin 一类复杂表达式）SHALL 跳过，MUST NOT 猜。**继承解析不受 re-export 同元素约束**：成员属于派生类型的真实表面，跨元素父类在观察根内仍可解析。**隐式默认构造器**：class 自身未声明构造器（任意可见性，含 `private` / `protected`）且可解析继承链没有公共构造器时，语言自动提供默认构造器——取数面 SHALL 为该 class 补一条无参 `new` 成员（`owner` = 类名），使契约的 `x-constructor` 不被误报为缺失；链上已有公共构造器时由继承物化承担（保留其参数面），MUST NOT 再补一条；interface MUST NOT 补。参数面归编译器，判据只判存在性。
- **具名透传带出 class 成员**：请求 `A` 时类本身与 owner 为 `A` 的成员一起入集（成员名不是导出名，不得按名字单独匹配）；`A as B` 改名 SHALL 同时改类名与成员 owner，成员名不变（继承成员同一规则）。
- **环防键 =（目标文件, type-only 模式, 名字集）**：visited SHALL 以「目标文件 + type-only 模式 + 本次请求的名字集」为键，键命中即返回空集。MUST NOT 只用文件作键——同一目标文件的两条具名语句（本仓 `components/agent/index.tsx` 的 `export { AgentSessionView } from './agent-session-view'` 与 `export type { AgentSessionActions, AgentSessionViewProps } from './agent-session-view'`）会被互相吞掉，静默丢名字且无任何报警；模式位缺失会让先到的类型面吞掉后到的值面。
- **终止性与确定性**：`a → b → a` 环与菱形（同一类型经两条路径到达）SHALL 由 visited 收敛，MUST NOT panic、MUST NOT 重复、MUST NOT 无限递归；终止性 MUST 由 visited 保证，MUST NOT 依赖深度上限（若实现另设上限作第二道保险，触顶 MUST NOT panic、MUST NOT 把部分面冒充完整面）。同一输入两次调用 SHALL 产出逐字相等的结果（稳定序 = 入口语句序 + 目标文件声明序，MUST NOT 依赖哈希序）。
- **去重键 =（name, kind, owner）**：同一符号经多条路径到达 SHALL 只保留首次出现、**`face` 取并集、`type_only` 取与**；`owner` 进键保证两个 class 的同名方法并存；face 并集保证 type-only 与 value 两条路径到达同一名字时，值面不被先到的类型面遮住，来源位取与使任一路径是值路径时不再算 type-only。去重 MUST NOT 按结构（两个同名字不同类型不得合并，与「禁按结构去重」同一条纪律）。
- **同元素约束 = owner 子树**：re-export 目标文件 SHALL 经 `scan::OwnerIndex::owner_of` 归属，仅当结果为 `Owner::Element { fqn }` 且 `fqn == element.fqn` 或以 `"{element.fqn}."` 为前缀时并入；`Owner::None` SHALL 一律跳过（MUST NOT 放行）。FQN SHALL 按 `.` 分段比较，MUST NOT 裸 `starts_with(element.fqn)`（否则 `…Components.Agent` 会误认 `…Components.AgentFoo` 为子树）。**理由**：父元素的公共面 ⊇ 可达子元素面正是 barrel 的语义，与目录型 `path` 前缀在结论上一致（不产生第二条规则分叉），MUST NOT 被读成虚增——虚增由具名名单纪律守、完备性由 `apiUndeclared` 守。故**目录型 `path` 的 barrel 元素**（本仓 12 个目录模块入口，例如 `Views.Changes` 的 `views/changes/index.ts` 聚合两个直属文件）不需要任何例外分支：入口在 `path` 之内、目标在本元素子树内，`within_path` 与 owner 子树同时成立。
- **specifier 解析单点复用**：目标文件解析 SHALL 复用 `scan::ts::TsResolver::resolve`（就近 tsconfig 的 `baseUrl` / `paths` / 别名 / 扩展名 / index 折叠），MUST NOT 造第二份 specifier 解析。解析失败（目标在仓外 / 不在盘 / 不可解析）SHALL 静默跳过该条 re-export：MUST NOT panic、MUST NOT 记 `unresolved`（`unresolved` 只属依赖边抽取的账）。`api::extract → scan::{ts, owner}` 的内部依赖为本能力新增，与 `api/diff.rs` / `api/paths.rs` 已有的 `scan` 依赖同族——理由是「specifier 解析与文件归属各只有一个实现」。
- **visibility 一律 `External`**：闭包内符号 SHALL 全部为 `External`（可达即公开），与 Rust 侧 `pub use` 升格的语义对齐；本能力 MUST NOT 新增 `crateOnly` / `testOnly` / `unused` 的产出路径（三值留白逐字不变）。
- **签名带元素与元素表**：`extract_element(root: &Path, elements: &[ArchiElement], element: &ArchiElement, entry: &str) -> Vec<ApiSymbol>`——同元素约束的唯一依据；与 `paths::entry_state(root, elements, element)` 同形。Rust 分支 SHALL 从入口沿 `mod` 树取数，并在**后代元素边界**截断：候选 = FQN 严格后代，边界 = 其 `path` 根或 `entry`（命中即跳过该模块子树，平铺 `<根>.rs` 与目录 `<根>/mod.rs` 同判）；父元素导出集 MUST NOT 含子元素声明，`elements` 入参因此参与 Rust 分支。边界比较 SHALL 走单一分段实现（`is_descendant_fqn`），MUST NOT 在 `rust::extract_crate` 另写 FQN 前缀判定。
- **导出形态单一分派点**：`api/extract/ts.rs` 内 `match statement` SHALL 恰 1 处，一次分派产出四态（`Declaration` / `Local{local, exported, type_only}` / `Named{local, exported, specifier, type_only}` / `Star{specifier, type_only}`），其余形态归 `None`。元数据遍是**只读**的：另有一遍顶层语句扫描登记 `import` 绑定、class / interface 声明（含未导出、`export default` 与 `const X = class …`）与**全量顶层声明符号索引**（无 `from` 具名导出的取数面），不产出导出符号，`Statement::` 字面量因此为 13 条（分派四臂 4 + 元数据遍 9）。`ts::extract_file(file, source)` 签名不变，声明面覆盖 `export function` / 箭头 / 函数表达式 / class（含公共成员）/ interface（含方法成员）与无 `from` 具名导出取回的声明；`export … from` / `export *` 仍零符号（只交 `named` / `star` 两面）。声明抽取只读源文本 + AST（零读盘、零写盘、零 spawn）；闭包（递归 + 读盘 + 解析 + 环防 + 继承解析）SHALL 落在 `extract_element` 那一层，MUST NOT 下沉进 `ts.rs`。
- **定义位置带文件**：`ApiSymbol` SHALL 新增 `file`（定义所在文件，repo 相对 POSIX 路径）。`bootstrap` 的注记 SHALL 为 `<!-- <visibility> @ <file>:<line> -->` 且 `file` 取该符号的定义文件——MUST NOT 用入口串冒充（闭包一跳后行号属于另一个文件，注释指错文件比没有注释更坏）。Rust 侧 `file` SHALL 为该符号所在模块文件（内联 `mod` 与父同文件）。

**显式留白（MUST NOT 被伪装成已实现）**：

| 形态 | 处置 |
|---|---|
| `export * as ns from './x'` | 跳过：产出命名空间对象而非符号，不猜 |
| 跨元素 / 仓外 re-export | 静默跳过，**零 finding**：取数器非权威，缺口由契约面判据显示；MUST NOT 为它新增判据（避免与 `apiRefMissing` 语义重复）。`desktop-frontend-module-entry` 的同名纪律（入口只导本元素直属文件）是**代码侧**要求，两者不是同一件事：取数器放行子元素目标，代码纪律不许写出这种目标 |
| `export default` / `export { X as default }` | 不抽为 API 符号（既有纪律：对外名字由导入方决定）；具名 `export default class|function|interface` 只登记为元数据（继承解析与后续 `export { Name }` 取回用），不产 `Face` / 不产成员 |

**预期边界（写进能力，不许口头约定）**：前端元素的真实导出面以**类型面与名面**为主——组件函数的入参是解构 props + 内联类型字面量，抽出的参数类型恒为 `Unknown`。`export function` / 箭头 / 函数表达式与 class 成员的**存在性**已可机械取数（`kind + name`），但签名形状仍不可直接落纸：本能力 MUST NOT 被读成「前端行为契约可写」，`api-op` 面在前端继续留白，`bootstrap` 对前端的价值是「名、类型面与成员名的起点」。12 个目录模块入口落地后这一边界**不变**：它们把「名面」变得可机械取数（`flow` 的 11 名、`renderers` 的 2 名一类），不使 `api-op` 面变得可写。

#### Scenario: 精确名单与通配等价

- **WHEN** 对同一簇夹具（`./x` 导出 `A` / `B` / `C`）分别构造「逐名 re-export 三条语句」与「一条 `export * from './x'`」两个入口，各跑一次 `extract_element`
- **THEN** 两次产出逐字段相等（名字集与顺序均同，同为 3 个符号）；再构造「入口只 `export { A } from './x'`」⇒ 产出恰 1 个符号，`B` / `C` 零命中（精确名单，MUST NOT 虚增）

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

#### Scenario: 注记行指向真实定义文件

- **WHEN** 对本仓 `Desktop.Components.Agent` 起草（`bootstrap`）
- **THEN** 每个符号的注记指向其真实定义文件与行（`AgentInput` → `packages/desktop/src/components/agent/agent-input.tsx:152`、`SessionPanel` → `…/session-panel.tsx:230`、`AskAnswerActions` → `…/agent-messages.tsx:33`），MUST NOT 出现把入口 `index.tsx` 与目标文件行号拼在一起的形态；Rust 侧同一条纪律（子模块 `pub fn` 的注记指向子模块文件）

#### Scenario: 解析失败静默跳过

- **WHEN** 入口 `export { usePanelRef } from 'react-resizable-panels'`（仓外包）、`export { X } from './not-on-disk'`（不在盘）两种形态
- **THEN** 两者都被静默跳过：`extract_element` 正常返回（零 panic、零符号、零 finding），`unresolved` 留痕为零（该账只属依赖边抽取）

### Requirement: bootstrap 双草稿（schema 骨架 + doc 骨架）

`api::bootstrap` SHALL 一次产出**两段**草稿文本（`{ schema, doc }`），两段都是「可直接落盘」的骨架，且都**不含任何段模板**：

- **schema 骨架** SHALL 含正确的 `$schema` / `$id`（= `<FQN>.schema.json`）/ `title`（= FQN），`properties` 由代码符号生成的占位项（每个 op 一项 `{ "x-function": { "description": "", "params": [...], "returns": … } }`——`throw` 仅在该符号有 `throw` 时写出，与 `"async": true` 同款可选键；每个类型一项 `{ "$ref": "#/$defs/<名>" }`），`$defs` 由代码符号生成；`description` 占位为空串 `""` 而 MUST NOT 写「（待补）」一类提示语（空串与缺省语义等价，提示语会被 `description` 的读者当正文渲染）。写闸 MUST NOT 校验 `description` 是否非空（留空是合法中间态）。
- **schema 骨架 SHALL 可直接落盘并通过写闸**：它 MUST 满足 identity / 键空间 / 形态白名单 / 镜像 / `$ref` 前缀 / 零未知顶层键 / 复用三闸（含 `required ⊆ properties`）/ **条目层与值位的键集封闭（含两层 `type` 值域）**。骨架形态按下列三则分派，产物全落允许集内：
  - **类型别名条目按 RHS 投影（条目层小投影）**：`kind == Type ∧ face == Type ∧ returns` 非缺省（`Unknown("")` / `Unknown("()")` 算缺省 → 原模板）的符号 SHALL 按 RHS 投影为条目层合法形状——`Str` / `OwnedString` → `{"type": "string"}`；`Int` → `{"type": "integer"}`；`Float` → `{"type": "number"}`；`Bool` → `{"type": "boolean"}`；`List(inner)` → `{"type": "array", "items": json_type(inner)}`；`Map(inner)` → `{"type": "object", "additionalProperties": json_type(inner)}`；`Optional(inner)` → 折平取内层；`Named(name)` → `{"x-common": {"note": "待剪枝：类型别名 → <name>"}}`（不写 `type`）；`Unknown(raw)` → 既有 `json_type` 的「待剪枝：raw」注记。其余类型条目（struct / enum / trait、TS interface / type alias 的 `returns = Unknown("")`）仍 `{"type": "object", "description": ""}`。`items` / `additionalProperties` 内照旧 `$ref`（内层复用 `json_type`）。
  - **签名位**只带标量 / 数组 / map / `$ref`（⊆ 值位允许集）；`throw` 有值时写 `"throw": <json_type(throw)>`（值位根）。`common.json` 规则表已置空 ⇒ 草稿不再产任何协议键（`outcome` 信封不再出现）。
  - **伴生名过滤（丢类型保 op）**：非 Function 符号若其名等于任一已起草 Function 的伴生类型别名（`naming::function_alias`，与写闸同源；构造器除外），SHALL 静默丢弃（草稿无注释位）——否则 `$defs.<F>` 与写闸 `verify_companions` 相撞，破坏「草稿可直接过写闸」。MUST NOT 按文件后缀（`.i.rs`）或名字后缀（`Protocol`）猜——`.i.rs` 里有正牌 `$defs` 的 struct / enum，草稿要收；`CatalogProtocol` / `AgentProviderProtocol` 一类是正牌声明。`<C>Protocol` / `<C>Constructor` 不参与本过滤（草稿从不产 `x-class`，`verify_companions` 不会对这两族报错）。`schema_draft` 的签名 MUST NOT 变化（`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处）——伴生名名单在函数体内现算。
  - MUST NOT 产 `api-reexport` 形态的占位（透传键值是设计判断，MUST NOT 以空条目冒充已声明）。
- **模块级只收自由符号**：schema 骨架的模块级 `properties` / `$defs` SHALL 只收 `owner` 为空的符号；`owner` 非空的符号（class 成员 / impl 方法）属于其声明容器，MUST NOT 被起草成模块级 op 或 `$defs` 类型——成员完整性归生成的 trait / interface 与编译器。
- **doc 骨架 SHALL 只有 H1 与一句指引**：正文恰为 `# <FQN>` + 一句「段落按内容自定，先例见同目录同类元素」；MUST NOT 给任何 `##` 段名、MUST NOT 给 fence、MUST NOT 给作者注块。
- **零写盘、零新出口**：两段只经既有出口流出（agent 工具 `{ schema, doc }`），MUST NOT 创建 / 覆盖 / 删除任何文件。
- **零参数与错误面不变**：`bootstrap` 的入参（`element`）、元素不存在 / 无实现入口 / 符号抽取失败的 `Err` 面逐字不变。

#### Scenario: schema 骨架可直接落盘并过写闸

- **WHEN** 对某有符号元素调 `bootstrap`，把返回的 `schema` 原样经 `write` 落到 `<models>/…/<叶段>.schema.json`
- **THEN** 写闸通过、落盘成功、响应含「接口已校验」；随后装载零错误、`present = true`

#### Scenario: doc 骨架零段名

- **WHEN** 取同一响应的 `doc` 段
- **THEN** 正文只有两行（`# <FQN>` 与一句指引）；`grep '^## '` 零命中；`grep '```'` 零命中

#### Scenario: 无符号元素仍出两份骨架

- **WHEN** 对入口存在但抽不到任何函数与类型的元素调 `bootstrap`
- **THEN** schema 骨架的 `properties` 与 `$defs` 均为空对象且可直接落盘（等价于留白形态）；doc 骨架仍只有 H1 + 一句指引

#### Scenario: 伴生名别名不进草稿且草稿仍过写闸

- **WHEN** 临时元素的入口写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 与 `pub fn is_identifier(token: &str) -> bool`，同级 `lib.i.rs` 写 `pub type IsIdentifier = fn(&str) -> bool;`，调 `bootstrap` 后把 schema 草稿原样送 `validate_schema`
- **THEN** 草稿的 `$defs` 与 `properties` 均无 `IsIdentifier`；`validate_schema` 通过（写闸零 `ApiError`）；若草稿仍出 `IsIdentifier`，`verify_companions` 会因伴生名与声明名重名报 `ApiError`

#### Scenario: 真类型不被伴生名过滤误伤、冲突时丢类型保 op

- **WHEN** 同一元素再写一个正牌 `pub struct Config;` 调 `bootstrap`；另一夹具写 `pub fn walk_run` + `pub struct WalkRun`
- **THEN** 前者 `Config` 仍在草稿的 `$defs`（`{"type":"object","description":""}`）与 `properties`（`$ref` 镜像）；后者草稿只留 op `walk_run`（`WalkRun` 被丢），照样过写闸

#### Scenario: 类型别名条目按 RHS 投影

- **WHEN** 对含 `pub type Count = u32;`、`pub type Names = Vec<String>;`、`pub type Labels = BTreeMap<String, u8>;`、`pub type Wrap = Vec<Mode>;`（`Mode` 为同元素 enum）与 `pub type NodeKey = (String, u32, ChangeStepKind, u32);` 的元素调 `bootstrap`
- **THEN** 草稿的 `$defs.Count` = `{"type":"integer"}`、`$defs.Names` = `{"type":"array","items":{"type":"string"}}`、`$defs.Labels` = `{"type":"object","additionalProperties":{"type":"integer"}}`、`$defs.Wrap` = `{"type":"array","items":{"$ref":"#/$defs/Mode"}}`、`$defs.NodeKey` = `{"x-common":{"note":"待剪枝：(String, u32, …)"}}`；`properties` 各带同名 `$ref` 镜像；整份草稿过写闸

### Requirement: 接口定义文件的装载校验与写闸（零第二份校验）

接口定义文件的合法性与「接口已校验」SHALL 由**同一个函数**（`validate_schema(fqn, text) -> Result<Contract, ApiError>`）判定，两处消费只差错误映射：

```text
① 文本层：重复键扫描（serde_json 会把重复键折叠成「后者胜」，手写「同名两处定义」会静默）
② JSON 可解析
③ identity：$id == "<FQN>.schema.json" / title == <FQN> / 落点（分层目录段 + 叶段主干）反查 == <FQN>
④ 键空间：properties 的 function 键 ∩ $defs 键 = ∅；顶层内联 class 与 $defs 同名拒收
⑤ 形态白名单：properties.<k> 只允许 {x-function: …}、{x-class: true, …}、{$ref: "#/$defs/<名>"}（<名> ∈ $defs）
   或外部 op 指针 {$ref: "<相对前缀><叶段>.schema.json#/properties/<op>"}
   （<op> 过 is_identifier；别名键撞构造器名即 ApiError，专用文案）
⑥ 导出一致：properties.<k> 的本地 $ref 必须指向 $defs.<k>（同名导出；$defs 键不必全部导出）；
   外部 op 指针不适用本条（目标类别判归 apiRefMissing）
⑦ $ref 前缀：跨元素串逐字等于 ref_relative(本FQN, 目标FQN)（op 指针的文件部分同判）
⑧ 零未知顶层键：$schema / $id / title / $comment / $defs / properties 之外一律拒；
   $id / title / properties 三键 MUST 在场（$defs 可省略）
⑨ 复用三闸：七族名字 ASCII（含 x-static 名）/ x-function 落点封闭四处 / required ⊆ properties
   + $defs 的 x-class 骨架判据（type: "object" / 无 additionalProperties /
     required 只列数据字段 / 预留名不撞），判序即错误面
   + $defs 条目顶层的封闭词表形态（enum 数组拒收 / 裸 const 拒收 / 不可 raw 的键名拒收）
   + 条目层与值位的键集封闭（G1 条目层键集 / E 条目层 type 值域 / G2 值位键集与 type 值域 /
     G3 $ref 条目谓词与本地 alias 判死 / G4 oneOf 与 anyOf 不并存）
   + 结构键适用性（items / additionalProperties / properties / required 与 type 匹配、
     条目层 properties ∧ additionalProperties 互斥、oneOf / anyOf 独占形状位；两层同判，
     判据定义归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）
```

- **装载消费**：`load_contracts` 读盘后调本函数，失败 ⇒ `ApiError` **停摆**（MUST NOT 产半真报告、MUST NOT 跳过该元素继续）。
- **语法错与语义错可辨**：`validate_schema` 的 ② JSON 可解析失败 SHALL 归 `ApiError::Syntax`（文案形态「`{file}: 不是合法 JSON：{error}——按上文行列修掉该处语法错误后重新写入`」）；① 重复键与 ③–⑨ 其余闸的失败 SHALL 归 `ApiError::Contract`。`ApiError` 封闭四值（`Io` / `Contract` / `Element` / `Syntax`）。写闸与 `api_check` / `workspace_render` 仍把 `Syntax` 当 `Err` 返回（写闸零落盘）；`drift::check` 将 `Syntax` 映射为 `CheckError::Syntax`（门禁面转失败结论，见 desktop-archi-gate），其余映射 `CheckError::Config`。
- **写闸消费**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时先调本函数，失败 ⇒ `Err` 且**零落盘**；成功 ⇒ 落盘并在响应追加「接口已校验」一行。路径判定以 sandbox 后的绝对路径落在 `<root>/<archi_models_rel_dir>/` 之下为准（目录前缀经 `foundation::layout` 派生，MUST NOT 行内字面量）；非该路径原样落盘、零校验。
- **文件级自洽，零跨元素**：本函数 MUST 只吃「本文件 + 本 FQN」。跨元素的一切（`$ref` 目标是否在模型内 / 是否与引用方同 crate 且非祖先 / 目标是否 `api = none` / 目标文件在不在盘 / **`x-class` 是否真有构造通路**）仍归 `apiRefMissing` 既有判据面或后续 change——写闸做它就变成第二份判据。唯一例外是 ⑦ 的**前缀**：它只需两个 FQN 做纯计算，故留在写闸。op 指针的 `$ref` 同理：写闸只判 fragment 形态（`#/properties/<op>` + `<op>` 过 `is_identifier`）与构造器名别名，目标是否存在 / 类别是否 Function 归判据面。
- **`x-class` 分支的判序固定**：`type: "object"` → 无 `additionalProperties` → `required` 只列数据字段 → `properties` 成员（方法 / 数据字段）→ 预留名（`new` 与 `x-static` 重名）——「你不是 object」比「required 列了方法」更根本、「你是字典」比「required 列了方法」更根本；判序即错误面，MUST NOT 调换，也 MUST NOT 让新判据遮蔽既有五条 `$defs` 规则（嵌套 `$defs` / `$ref` 形态 / 重复键等仍在外层先命中）。
- **封闭词表形态三判**：① `$defs` **条目顶层**带 `enum` ⇒ `ApiError`，文案点名 `$defs.<T>.enum` 并给可执行出路（`"oneOf": [{"const": "<值>", "description": "<语义>"}, …]`）；② 条目顶层带裸 `const` ⇒ `ApiError`（`const` 只允许在 `oneOf` / `anyOf` 分支内，且 MUST 是标量）；③ 条目第一层 `properties` 的键 ∈ `{self, Self, super, crate}` ⇒ `ApiError`（目标语言无法为这些词提供 raw identifier，机械派生不成立），出路「改名」。三判都排在既有五条 `$defs` 规则与 `x-class` 分支**之后**、降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。
- **键集封闭四子闸（本变更新增，同落 ⑨）**：G1（条目层键集）/ E（条目层 `type` 值域）/ G2（值位键集与 `type` 值域）/ G3（`$ref` 条目谓词与本地 alias 判死）与 G4（`oneOf` 与 `anyOf` 不并存）的判据内容、两张允许集与两张 `type` 值域、值位根枚举与四个下行口，定义归「条目层与值位的键集封闭」；本条只钉两件事——**它们是 ⑨ 的一部分（闸数仍九道）**，且**判序落在封闭词表三判之后、`verify_class_key_positions` 与降级词表之前**。四子闸的错误文案 SHALL 点名 pointer + 族别 + 一条可执行出路，MUST NOT 只写「非法」。结构键适用性同属 ⑨（判据内容归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」），紧随 G1 / E / G4 之后、G2 值位根之前，闸数仍九道。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中上条 `x-class` 分支（文案「与类语义互斥」）；非 `x-class` 的**对象型** `additionalProperties` 在本变更后合法（具名 map 条目），**布尔** `false` 由适用性表拒（文案「值须是 JSON 对象」）——两族文案 MUST NOT 合并。
- **已知静默清单（债表）**：四子闸落地后仍静默的形态登记在「条目层与值位的键集封闭」的清单里（L1 允许但无产物 / L2 键-形态组合），新增静默 MUST 先登记再放行；本闸 MUST NOT 用「渲染期兜底」代替登记。
- **闸数不变**：上一版九道闸的**条数**逐字不变（新规则落 ⑨ 的 `$defs` / 值位校验内），MUST NOT 为封闭词表形态或键集封闭新增第十道闸。
- **错误面**：`Err` 的第一行自足（含文件 + 期望值 + 一条出路），MUST NOT 只写「非法」。`edit` 校验的是**替换后的正文**（不是替换前的旧文）。
- **零第二份实现**：MUST NOT 在 `write` / `edit` 侧另写一份 JSON 校验、MUST NOT 在装载侧再写一份；两处 MUST 调同一函数。渲染期 MUST NOT 重复判 `enum` / `const` / 键集 / `type` 值域的合法性（渲染器结构上收不到——写闸已拒），也 MUST NOT 为被拒形态补分支。

#### Scenario: 三类坏输入各一条 Err 且零落盘

- **WHEN** 分别以「截断的 JSON」「`$id` 与文件名不符」「`T` 同时作 op 键与 `$defs` 键」调 `write` 落 schema
- **THEN** 三次均 `Err`（文案分别点名解析位置、期望 `$id`、冲突键与两个键空间），盘上字节零变化（新建文件不产生、既有文件不被截断）

#### Scenario: 键集封闭在写闸零落盘

- **WHEN** 分别以「条目层带 `allOf`」「值位 `params[].schema` 带 `pattern`」「条目层 `type: "array"` 缺 `items`」「本地别名 `$ref: "#/$defs/A"`」调 `write` 落 schema
- **THEN** 四次均 `Err` 且零落盘（新建文件不产生、既有文件逐字节不变），文案分别点名 `$defs.<T>.allOf` / 值位 pointer / `$defs.<T>.items`（适用性表：`type: "array"` 必带 `items`）/ 本地 `$ref` 并各给一条出路；把第三例补成 `{"type":"array","items":{"type":"string"}}` 即落盘成功（条目层具名 array 条目）

#### Scenario: 同源保证坏 schema 上不了盘

- **WHEN** 把写闸放行的合法 schema 手工改成坏 schema（绕过 `write`，例如给条目加 `patternProperties`）后跑 `archi_drift`
- **THEN** 检查以 `ApiError` 停摆（文案与写闸共用同一判据、同一措辞族）；MUST NOT 产出「该元素跳过」的半真报告

#### Scenario: 非 schema 路径零校验

- **WHEN** 以 `write` 落一份普通 `*.ts` 或 `*.md`，内容含坏 JSON
- **THEN** 原样落盘、零校验、零「接口已校验」行（写闸射程只有 `<archi_models_dir>/**/<叶段>.schema.json`）

#### Scenario: edit 校验替换后正文

- **WHEN** 以 `edit` 把一份合法 schema 的 `title` 改成另一名字
- **THEN** `Err`（identity 闸），盘上字节零变化；改成正确 `title` 后落盘成功

#### Scenario: 新判据不遮蔽既有 `$defs` 规则

- **WHEN** 一份 schema 同时含「嵌套 `$defs`」违例与「`x-class` 缺 `type`」违例，分别单独去掉其中一条后再校验
- **THEN** 两条各自独立可判（单独保留任一条仍 `Err`）、文案互不相等；并存时按固定判序报先命中者（嵌套 `$defs` 在外层，先于 `x-class` 分支）

#### Scenario: 封闭词表与不可 raw 键名各自可判

- **WHEN** 分别写「条目顶层 `enum`」「条目顶层裸 `const`」「`$defs.T.properties.self`」三种 schema 落盘，再各单独修成 `oneOf` + `const` / 分支内 `const` / 改名为 `own`
- **THEN** 三次首次均 `Err` 且零落盘，文案分别点名 `$defs.T.enum`（含 `oneOf` + `const` 的出路）/ `$defs.T.const` / `$defs.T.properties.self`（出路「改名」）；修正后各落盘成功并在响应追加「接口已校验」；同一份 schema 里 `oneOf` 分支内的 `const` 不被误伤

#### Scenario: op 指针过写闸与构造器名别名拒收

- **WHEN** 写 `{"properties": {"ask_validate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}`、`{"properties": {"ask_validate": {"$ref": "#/properties/validate"}}}`、`{"properties": {"open": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}` 三份 schema
- **THEN** 第一份写闸通过（⑥ 导出一致不适用外部 op 指针；⑦ 文件部分逐字等于 `ref_relative`）、落盘并追加「接口已校验」；第二份 `Err`（本地 `#/properties/...` 不是 op 指针，出路「指向子元素 schema 文件」）；第三份 `Err` 且文案点名 `open` 与构造器名出路（§「op reexport 契约词汇与生成物投影」的专用文案）；三者的盘上字节按各自结论（后两份零变化）

### Requirement: 类型的构造入口与静态方法（`x-constructor` / `x-static`）

`x-` 关键字面 SHALL 由三项扩为**五项**（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），两个新键 SHALL 遵循同一落点纪律：**只允许出现在 `x-class: true` 的条目内部**（`$defs.<T>` 或顶层内联 class 条目；两处同一套闸与渲染器）。

- **落点封闭**：`object` / `enum` / `oneOf` / `anyOf` / 标量 / 纯 `$ref` alias 上出现任一新键即 `ApiError` 并点名条目与该键；顶层键封闭六项、`properties.<k>` 的形态白名单逐字不变。理由：`object` 是 JSON Schema 原有的类型，代表**纯数据、无行为、非测试主体**，其实例由 `properties` + `required` 的字面量构造——再声明构造入口只会制造第二份真相。类与数据的分界是 `x-class` 位：带 `x-class` 的 object 是类（可有方法 / 数据字段 / 构造 / 静态），不带的是纯数据对象；有方法仍是行为面的典型信号，但不再是分界判据。
- **`x-function` 落点由二处扩为四处**：`properties.<k>.x-function`（模块操作）/ `$defs.<T>.properties.<k>.x-function`（方法 / 函数指针字段）/ `$defs.<T>.x-constructor.x-function`（构造入口）/ `$defs.<T>.x-static.<名>.x-function`（静态方法）；后两处只在 `x-class: true` 的条目内可达。`x-function` 自身的子树仍不合法（函数值内部不得再有函数作为值），其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 及其更深层）仍 `ApiError` 并点名 JSON pointer。
- **`x-constructor` 的形态**：**单个对象**（不是「名字 → 签名」表）`{ "x-function": { "params": [ … ] } }`。`params` 可省（= 零参）；`returns` MUST NOT 出现（构造器的返回面由语义固定为本类型）；内层 `async` MUST NOT 为 `true`（构造器是个值而非 future，两语言都没有异步构造——放行只能静默丢该标志）；`throw` MUST NOT 出现（构造没有错误通道——与 `returns` / `async: true` 同款语义约束）。名字**固定 `new`**：构造是类型的唯一入口，名字不携带信息，故不设名字槽位、不入名字族；需要别名构造（`open` / `from_path`）的类型写进 `x-static` 并返回本类型。内层其余键沿用「`x-function` 内层自由形状」，MUST NOT 增设未知键闸。
- **`x-static` 的形态**：「名字 → `{ "x-function": { … } }`」对象。名字 MUST 是 ASCII 标识符、MUST NOT 为 `new`（保留给构造器），并入既有「**方法名**」标识符族（族别数仍七）；值的内层自由形状（`params` / `returns` / `throw` / `async` / `description`）。返回本类型 `$ref` 的条目即**工厂**。

`x-class` 的骨架规则与判序 SHALL 固定如下（判序即错误面，MUST NOT 调换）：

```text
if x-class == true:
    type != "object"                   → ApiError（缺骨架；出路：补 "type": "object"）
    contains additionalProperties      → ApiError（语义互斥；见下）
    required 列了 x-function 成员       → ApiError（required 只列数据字段）
    预留名冲突                          → ApiError（见下两条）
```

- **`properties` 成员按形状二分**：带 `x-function` 即方法，其余即数据字段；字段值形态沿用对象字段的 `value_type` 空间。方法恒为必选，`required` 只列数据字段。

- **`x-class` MUST 带 `type: "object"`**：骨架（标准 JSON Schema 能看见的形状）与类语义（只有本仓 `x-` 面能看见的 `x-class` + 成员（方法 / 字段））分两处声明，缺骨架即 `ApiError`。不写 `type` 的条目在标准校验器里是「任意值」；更实际的是 `type_block` **先判 `x-class`**（`emit/rust.rs` / `emit/ts.rs`），故 `{"type": "string", "x-class": true}` 会被静默吞成 trait / interface、`type: "string"` 无声消失。强制 `object` 后该组合在写闸即死，类 / 数据的分界也随之变成机械判据（两者共享同一骨架，差别只在 `x-class` 这一位）。
- **`x-class` MUST NOT 带 `additionalProperties`**（对象形态与布尔形态同拒）：`additionalProperties` 断言「键任意、值同型、无行为」，与「类」语义互斥；条目层对它是零消费者（`trait_block` / `interface_block` 只读 `properties`），放行即静默丢；且 `is_zero_field_object`（只判 `type == "object"` ∧ `properties` 空）会对它反噬出 `impl <trait> { pub fn new() … }`（E0404）。错误文案的出路 MUST 可执行且 MUST NOT 把人引到第二个静默：① 去掉 `x-class` 变**具名 map 类型**（条目层已有 map 落点：`type: "object"` + 对象型 `additionalProperties` ⇒ newtype `BTreeMap<String, T>`，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）；② 若本意是「类成员」，去掉 `additionalProperties`——类成员写在 `properties`（方法 / 数据字段），没有实例字典面。**两族文案分立**：无 `x-class` 的 `object` 条目带**布尔** `additionalProperties: false` 由适用性表拒（文案「值须是 JSON 对象」，与本条的「与类语义互斥」分立）；对象型 `additionalProperties` 无 `x-class` 时合法（map 条目）。
- **两条预留名判据**（新增，同属「写闸消灭静默」，均为文件级自洽事实）：① `x-class` 条目的 `properties` 键 MUST NOT 为 `new`（保留给 `x-constructor`）——与构造器同名即在同一 trait body 产两处 `fn new`（`E0428`）；② `x-static` 的名字 MUST NOT 与该条目 `properties` 的键重名——两表在 Rust 合成同一命名空间，重名即 `E0428`。两条的出路句分别指向 `x-constructor` 与「改名或合并」。
- **生成面（生成器决策，不是协议判据）**：Rust 侧 `x-class` 条目的 `properties` 成员按迭代序渲染：带 `x-function` 的出 trait 方法 `fn <名>(&self | &mut self, …) -> R;`（接收器由 `mutates` 决定）；数据字段进 struct 的 `pub(crate)` 字段（非 `required` 包 `Option<T>`；名字经 `field_ident` 派生，关键字出 `r#`），**零 inherent 访问器**——对外读面由 schema 显式 `&self` 方法承担。构造器与静态写进 trait body（`fn new(params) -> <C>;` / `fn <名>(params) -> R;`，复用既有 `method_signature`）；trait 不可实例化 ⇒ 不产 `T::new` 见证行，绑定发生在 **impl 处**（实现该 trait 的具体类型必须补齐 `fn new` 且签名逐项相符，编译器强制）。TS 侧保留 `export interface T { … }`（数据字段**可变、零 `readonly`**；方法为 `(…) => R`，**不编码 `mutates`**），并在 `x-constructor` / `x-static` 至少一项在场时追加 `export interface TConstructor { new (params): T; <名>(…): R }`；`x-constructor` 缺省而 `x-static` 在场时，构造器 interface 的 `new` 位补**隐式零参** `new (): T`（TS class 未声明构造器时语言自动提供零参构造，不写进 interface 就约束不到手写值），成员序仍是 `new` 在前。**`properties` 完全为空且只有构造 / 静态的类不产实例 interface**——没有实例形状可定型，产出空 `interface T {}` 只会假装实例存在；此时构造器 interface 内 `new` 与 `x-static` 的返回位若指向本类型（`#/$defs/T`），一并落 `unknown`（`T` 在产物里不存在，留着即 `tsc` TS2304），非自引用成员照常渲染。两者皆无时零构造器 interface，不产值声明。协议文本 MUST NOT 出现任何目标语言语法字面。object 条目的产物零变化（零字段 object 仍自动产零参 `new()` 与见证行）。
- **`x-class` 条目 MUST NOT 被自动构造器命中**：自动零参 `new()` 与其见证行的判据 SHALL 显式排除 `x-class`（trait 不是类型本体，`impl <trait>` 与 `fn() -> super::<trait>` 都不可编译）。该排除与本 requirement 的 `type: "object"` 断言**同批**落地——否则空 trait 必然被命中。
- **至少一条构造通路（类的存在条件）**：每个 `x-class` MUST 至少有一条——① `x-constructor`；② `x-static` 中返回本类型 `$ref` 的方法（工厂；多个取声明序首个）；③ 任一 `x-function.returns` 指向它（父 / 兄弟 / 更深元素的工厂 op 也算——**跨元素**事实）。**判定面本期缺席**：`validate_schema` 的纪律是「文件级自洽、零跨元素」，通路判定与成员比对一并归后续 change；本期写闸放行、零判据、零警告，规则文本 MUST NOT 因此下沉到写闸，也 MUST NOT 因此被读成「已在已知静默清单之外」。
- **`ArchiInterfaceAsset.categories` 口径不变**：`$defs` 形状判定的判序 MUST NOT 变（`x-class` 先于 `scalar` / `object`）⇒ `categories` 仍记 `class`，`types` / `ops` / `degraded` 三项计数口径逐字不变。
- **零第二份判据**：上述全部规则落装载期 `validate_schema` 的同一实现（`verify_defs` 与 `contract::verify` 同趟），MUST NOT 在渲染期重复判定，MUST NOT 在写工具侧另写一份。

#### Scenario: 构造入口与静态方法的生成形态

- **WHEN** 某 `api = declared` 元素的 `$defs.Store` 为 `{"type":"object","x-class":true,"properties":{"count":{"x-function":{}}},"x-constructor":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}]}},"x-static":{"open":{"x-function":{"params":[{"name":"path","schema":{"type":"string"}}],"returns":{"$ref":"#/$defs/Store"}},"default_path":{"x-function":{"returns":{"type":"string"}}}}}}`
- **THEN** `.i.rs` 的 trait body 内（按声明序）出 `fn new(path: &str) -> Store;` 与 `fn open(path: &str) -> Store;` / `fn default_path() -> String;`；`.i.ts` 出 `export interface Store { … }` 加 `export interface StoreConstructor { new (path: string): Store; open (path: string): Store; default_path (): string; }`；`ArchiInterfaceAsset.categories.class` 仍为 1、`types` 不因新键变化

#### Scenario: 新键落点在非类条目即错

- **WHEN** 分别把 `x-constructor` 写进一个纯 `object` 条目、把 `x-static` 写进一个 `enum` 条目、把任一新键写进顶层或 `properties.<k>` 内
- **THEN** 每次均 `ApiError`，文案点名 `$defs.<T>.<键>`（顶层 / `properties` 位则点名该位置）并给出路「只有 `x-class` 条目可声明构造入口与静态方法」；盘上字节零变化（写闸分支）；零字段 object 仍自动产 `new()`（新键不在其射程内）

#### Scenario: 构造器形态负例

- **WHEN** 分别构造 `x-constructor` 带 `returns`、`x-constructor.x-function` 带 `"async": true`、`x-constructor.x-function` 带 `"throw": {"type": "string"}`、`x-static` 名写作 `new`、`x-static` 名写作 `open-it`
- **THEN** 五次均 `ApiError`：前三条点名 `returns` / `async` / `throw` 与「构造器的返回面由语义固定 / 没有异步构造 / 构造没有错误通道」的出路；第四条点名保留名并指向 `x-constructor`；第五条按「方法名」族报非 ASCII 标识符

#### Scenario: `x-class` 缺骨架即错

- **WHEN** 分别写 `{"$defs": {"Gate": {"x-class": true}}}`（缺 `type`）与 `{"$defs": {"Gate": {"type": "string", "x-class": true}}}`
- **THEN** 两者均 `ApiError`，点名 `$defs.Gate.type` 与「补 `\"type\": \"object\"`」的出路；`{"x-class": "true"}`（字符串值）不命中 `as_bool` ⇒ 走「未标 class」的既有警告面，不是本条错误

#### Scenario: `x-class` 带 `additionalProperties` 即错

- **WHEN** 分别写 `{"type":"object","x-class":true,"additionalProperties":{"type":"string"}}` 与 `{"type":"object","x-class":true,"additionalProperties":false}`
- **THEN** 两者均 `ApiError`，点名 `additionalProperties` 并给两条出路（去掉 `x-class` 变具名 map 类型 / 若本意是方法集合则去掉该键）；该条目 MUST NOT 抵达渲染期

#### Scenario: 非类条目带布尔 `additionalProperties` 仍错（文案分立）

- **WHEN** 写 `{"$defs": {"Bag": {"type": "object", "additionalProperties": false}}}`（无 `x-class`）
- **THEN** `ApiError` 命中适用性表的「值须是 JSON 对象」文案（MUST NOT 命中「与类语义互斥」那条）；把值改成对象形态 `{"type":"string"}` 即通过（具名 map 条目，见「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」）

#### Scenario: 空 trait 不产 `impl`

- **WHEN** 写 `{"$defs": {"Gate": {"type": "object", "x-class": true, "properties": {}}}}` 并重生成
- **THEN** `.i.rs` 只出 `pub trait Gate {\n}\n`；**零** `impl Gate {`、**零** `const _: fn() -> super::Gate`；自动构造器与见证行只对「`type == "object"` ∧ `properties` 空 ∧ 非 `x-class`」的条目产出

#### Scenario: 纯数据面零变化（良性对照）

- **WHEN** 写 `{"$defs": {"Ticket": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}}}` 与 `{"$defs": {"Marker": {"type": "object"}}}` 并重生成
- **THEN** `Ticket` 的产物逐字节与今天相同；`Marker`（零字段 object、无 `x-class`）仍出 `impl Marker { pub fn new() -> Self { Self } }` 与 `const _: fn() -> super::Marker = super::Marker::new;`；两者均零值声明（TS）

#### Scenario: 预留名冲突即错

- **WHEN** 分别写一个 `x-class` 条目带 `"properties": {"new": {"x-function": {}}}`，以及一个同时带 `properties.open` 与 `x-static.open` 的条目
- **THEN** 两者均 `ApiError`：前者点名 `new` 保留给 `x-constructor`，后者点名重名的方法并给出「改名或合并」的出路；错误都不落到渲染期（不产重复的 `fn new` / `fn open`）

#### Scenario: 构造通路判定本期缺席

- **WHEN** 写一个 `x-class` 条目既无 `x-constructor`、也无返回自身 `$ref` 的 `x-static`，且模块内无任何 op 的 `returns` 指向它，随后跑 `archi_drift`
- **THEN** 写闸放行、生成成功、`apiFindings` 零条目、stderr 零警告（规则文本在 spec 与后续 change 的笔记里，MUST NOT 由本期实现产出判据或提示）

### Requirement: 接收者变异标记（`x-function.mutates`）

class 实例方法的接收器 SHALL 由 `x-function.mutates` 选择，MUST NOT 从参数 / 类型或语言扩展推断：

- **语义**：`mutates: true` 表示该实例方法**可能修改接收者的可观察状态**；缺省 / `false` 表示无此声明（MUST NOT 被读成「纯」——仍可能有 I/O / 全局副作用）。它是语言无关的语义键，不表达参数变异或外部副作用。
- **落点封闭**：只许有接收者的 class 实例方法（`properties.<k>.x-function`，顶层内联与 `$defs` x-class 同判）；模块 op / `x-static` / `x-constructor` / 非 class `$defs` 的函数指针字段都没有接收器，出现即 `ApiError` 并点名 JSON pointer（放行会被渲染器静默忽略，等于第二套语义）。
- **取值**：MUST 是 boolean（`true` / `false`）；`x-function` 内层仍不设未知键闸，本键只做**已知键的值位校验**。
- **生成**：Rust trait 方法 `true` ⇒ `fn <名>(&mut self, …) -> R;`，缺省 / `false` ⇒ `&self`；`x-constructor` / `x-static` 不受影响；TS 侧不编码（无接收器可变性）。C++ / Go 等语言按自身特性映射（非 `const` 成员 / 指针接收者）或忽略。
- **边界**：`&self` 不禁止内部可变性（`Cell` / `Mutex` / `Atomic` 可经 `&self` 改状态），但生成 struct 的字段是普通 schema 类型，`&self` 方法在安全 Rust 中改不了它们；`mutates: true` 是契约内改生成状态的唯一通道。参数变异（`&mut` 参数）、外部副作用词表、`self` 值接收器不在本键射程。

#### Scenario: 实例方法接收器由 mutates 决定

- **WHEN** 分别写 `$defs.Store.properties.write.x-function.mutates: true`、缺省、`false`
- **THEN** `.i.rs` 依次出 `fn write(&mut self, …)` / `fn write(&self, …)` / `fn write(&self, …)`；`.i.ts` 三次输出逐字相同（不编码 `mutates`）

#### Scenario: 无接收器位置出现 mutates 即错

- **WHEN** 把 `mutates` 写进模块 op、`x-static`、`x-constructor` 或非 class `$defs` 的函数指针字段
- **THEN** 每次均 `ApiError`，文案点名对应 JSON pointer（`properties.<op>.x-function.mutates` / `$defs.<T>.x-static.<名>.x-function.mutates` / …）与「没有接收器」，盘上字节零变化

#### Scenario: mutates 值不是布尔即错

- **WHEN** 写 `"mutates": "yes"` / `1` / `null`
- **THEN** `ApiError` 点名 pointer 并给出「只接受 true / false；缺省 / false 等价于 `&self`」的出路，盘上字节零变化

### Requirement: 类型出生与生成属性策略（facets / 命名 / 宽度 / 文档注释 / 封闭枚举）

`$defs` SHALL 是跨边界类型的**唯一出生地**：契约写「形状 + 语义」，属性（derive / 本地命名 / 整数宽度 / serde 形态）SHALL 全部是 `schema → 生成物` 的**纯函数**，MUST NOT 引入任何声明位。

- **零新词汇**：`x-` 面仍封闭五项（`x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`），MUST NOT 为属性新增第六个 `x-` 键；`description` / `oneOf` / `const` / `default` / `minimum` / `maximum` 均为标准关键字。属性不再「契约说了什么」，而是「形状推得出什么」。
- **修复落规则不落文件**：生成物（`.i.*`）不可手改，故 facet / 宽度 / 命名的修复点永远在**规则与语料**（`schema → 属性` 的纯函数），MUST NOT 在生成物里改一处了事。规则 MUST 可单测、MUST 只吃 schema（零读盘）。

**facet 推导（std 面）** SHALL 按下表产出（`derive` 项在场顺序固定为 `Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type`，缺席项略去、在场项保持该相对序——这是「生成物 vs 手写逐字比对」的前提）：

| 形态 | `derive` 集合 |
|---|---|
| 零字段 `object`（名义类型） | `Debug, Clone, Copy, PartialEq, Eq`（**与既有产物逐字相同**，MUST NOT 扩 `Hash` / `Default`） |
| `oneOf` 全 `const`（封闭枚举） | 同上 + `Hash` + 条件 `Default`（条件 = `$defs.<T>.default` 在场且等于某分支的 `const` 值；该分支 SHALL 带 `#[default]`。`default` 缺省或值不命中任何分支 ⇒ 不出 `Default`、不报错——缺省**不等于**首个变体） |
| `object` 有字段（struct） | `Debug, Clone, PartialEq` + 条件 `Eq` |
| 标量 newtype | `Debug, Clone, PartialEq` + 条件 `Eq` |
| 容器 newtype（`array` / `map`） | `Debug, Clone, PartialEq` + 条件 `Eq`（array 看元素、map 看值）——与标量 newtype 同形；MUST NOT 推 `Copy` / `Hash` / `Default` |
| `oneOf` / `anyOf` 带负载 | `Debug, Clone, PartialEq`（MUST NOT 推 `Eq` / `Copy` / `Hash`） |

- **`Eq` 的条件**：全部承载位可 `Eq` —— `string` / `integer` / `boolean` / 可 `Eq` 的 `array`（看元素）/ 可 `Eq` 的 `object` 字典（看值）/ 可解析到本文件或其它元素 `$defs` 的 `$ref`（看目标）；`number`（`f64`）使 `Eq` 不成立；`oneOf` 带非标量负载使 `Eq` 不成立；含 `x-function` 字段（函数指针无 `Eq`）使 `Eq` 不成立。递归 MUST 是最小不动点且 MUST 容忍环（自引用 ⇒ `Eq` / `Copy` / `Hash` 不成立，且 MUST NOT 死循环）。
- **`Default` 只对封闭枚举，且只在 `$defs.<T>.default` 给出证据时**：`default` 在场且等于某 `const` 分支的值 ⇒ 出 `Default` 并在**该分支**加 `#[default]`；`default` 缺省 / 值不命中 ⇒ 不出、不报错（MUST NOT 退化为「首个变体」）。struct / newtype MUST NOT 推 `Default`——没有证据的公共承诺比缺一个 derive 更贵。

**facet 推导（wire 面）** SHALL 按「契约是否已定义线形态」判定，`Serialize` / `Deserialize` / `specta::Type` 三项恒同进同出：

| 形态 | wire 面 | 理由 |
|---|---|---|
| `object` 有字段（字段位无 `x-function`）、封闭枚举、标量 newtype | **出** | 契约已定义线形态（对象字段 / 词表值 / 内层标量） |
| 具名容器 newtype（`array` / `map`） | **出** | 契约已定义线形态（内层数组 / 字典值） |
| 零字段 `object`（名义类型） | **不出** | 零数据位没有线形态可承诺（`serde` 会把它写成 `null`）；在案唯一实例是名义标记 `LocalArchiCheck`，出它就得给一个不消费序列化的 crate 加两条依赖 |
| `oneOf` / `anyOf` 带负载 | **不出** | JSON Schema `oneOf` **不定义判别位**，而 Rust 缺省外部标记会产出一个契约没写的线形态（静默错）。该形态的线形态裁决归第一个真实需求，本要求只登记「未定义」 |
| `object` 有字段但某字段是 `x-function` | **不出** | 函数指针没有 JSON 线形态（`serde` 派生必 `E0277`）。字段本身仍按既有形态出 `pub <name>: fn(…) -> …`；该 struct 的 std 面同时不推 `Eq`（保守） |

- **消费方约束（编译前置）**：生成物与元素入口同 crate 编译，故声明**有数据位**类型的元素 crate MUST 具备 `serde`（`derive` 特性）与 `specta`（`derive` 特性）依赖。缺依赖的表现是 `cargo build` 失败（fail-closed），MUST NOT 由渲染期探测 crate 依赖来回避。本仓 `core/archi` 已具备两者（它的线面类型即该面），其余 crate 首次声明有数据位类型时同批补依赖。

**命名策略（符号键 = 源码标识符，数据键 = wire 名）**：

- **符号键 = 元素语言的源码标识符**：顶层 `properties` 导出名、`$defs` 键、class 方法 / `x-static` / 参数名 SHALL 按元素实现语言的习惯书写（Rust `snake_case`、TS `camelCase`），生成物 SHALL 原样使用这些名字——schema 键、关系名与代码标识符三者逐字一致。跨语言大小写转换 MUST NOT 发生；类型名按各自语言习惯通常为 PascalCase，同属作者选择，不是生成器转换。
- **数据键 = wire 名**：class / pure type 的无 `x-function` 属性键即线名；Rust 本地标识符 SHALL 由其机械派生（`camelCase` → `snake_case`；已是合法小写标识符则原样），经 serde `rename_all` / `rename` 回写线名；TS 侧原样出现。MUST NOT 出现「声明位」形态的改名（`x-key` 一类仍被「属性键与 `required` 的自洽闸」否决）：被否决的是**第二套命名的持有者**，机械派生不持有第二份真值。
- **语言伴生名**：`<C>Protocol`（Rust）、`<C>Constructor`（TS）与函数类型别名 `<F>`（`.i.rs` / `.i.ts`）由声明名派生，不占导出名、不进模型——`<F>` 是函数键的 PascalCase 派生，导出值名仍是 schema 键（TS 元素为 camelCase）。Rust 侧 `<F>` 是 `pub type`（消费方类型依赖的具名入口），见证行引用它。三个伴生名 MUST NOT 与同元素已声明的类型 / class 名重名、彼此也 MUST NOT 重名；命中即写闸 `ApiError`（出路改名）。Rust 值位关键字经 `r#`（`field_ident` 单点）。
- **class 与数据双形态的命名**：同一概念既需要 class 又需要数据形状时，形状相同**直接复用 class**（生成 struct 的字段即线面），形状不同才另立 pure type；两份产物 MUST 用不同名字（同一 `api_gen` 模块同名即 `E0428`，TS 侧还会静默声明合并）。命名约定：class 保留概念名、数据形状用角色后缀（语义后缀优先，如 `Summary` / `Page`；无自然角色用 `Data`；MUST NOT 用 `Protocol` / `Constructor`）；class 仅为内部实现、数据是对外契约时反向（数据保名、class 改名）。写闸同名拒收文案 SHALL 给出「复用 class / 改名」两条出路。
- **serde 形态自动选**：先试容器级 `#[serde(rename_all = "<候选>")]`（候选集 `camelCase` / `lowercase` / `PascalCase` / `snake_case`），任一候选能把全部本地名映射回全部契约名即采用；全不命中才逐项 `#[serde(rename = "<wire>")]`。选择是输入的函数，MUST NOT 需要作者声明。
- **关键字位用目标语言的原生转义**：本地名命中目标语言关键字表 ⇒ Rust 侧出 `r#in` / `r#abstract`（serde 剥 `r#` 后恰为 wire 名 ⇒ 零 `rename`）。该表 MUST 是仓库唯一那张 `RUST_KEYWORDS`（`api/paths.rs`，经 `pub(crate) fn is_rust_keyword` 读取）——`emit` MUST NOT 自抄第二份关键字清单。四个不可 raw 的词（`self` / `Self` / `super` / `crate`）无法表达 ⇒ 写闸 `ApiError` 并给出路「改名」（见「接口定义文件的装载校验与写闸」）。
- **TS 侧名字原样**：数据字段键是 wire 名、符号键是源码标识符，TS 结构与手写代码里都原样出现；MUST NOT 做 camel / Pascal 派生。作者按语言习惯书写时 MUST 避开 TS 值位保留字（生成器不改写标识符）。

**整数宽度（严格完整值域）**：`type: "integer"` 的本地类型 SHALL 由值域关键字推导，且**只认完整值域**：

| 值域（闭区间，`exclusive*` 先归一） | 本地类型 |
|---|---|
| `0 ..= 4294967295` | `u32` |
| `0 ..= 18446744073709551615` | `u64` |
| `-2147483648 ..= 2147483647` | `i32` |
| 缺 bounds / 部分范围 / 单边 / 其它 | `i64`（与既有产物逐字相同） |

- **不推窄**：`maximum: 100` MUST NOT 推 `u8`——业务约束与本地精度是两件事，让业务值域决定类型会产出「改一个 `maximum` 就静默换类型」的耦合。
- `type: "number"` 恒 `f64`（值域推不出精度）。
- **`usize` 不可表达**：平台相关类型在线面上与 `u64` 无法区分 ⇒ 契约 MUST NOT 提供 `usize` 的写法；需要它的手写类型在迁移时落 `u64`。
- **值域关键字从此有两个读者**：标准校验语义 + 本地宽度推导。本要求 MUST NOT 被读成「判据面新增宽度判据」：`$defs` 字段零判据，op 签名的宽度差异由签名见证行（`E0308`）兜。

**文档注释**：`description` SHALL 进 `.i.rs` 的 `///`，三处——类型（`$defs.<T>.description`）、字段（`$defs.<T>.properties.<f>.description`）、变体（`oneOf[i].description`）。

- 空串与缺省 ⇒ **零注释行**（bootstrap 草稿的 `"description": ""` 因此不产空注释）。
- 一切来自契约的文本 MUST 经该语言单点注释转义（换行 / `U+2028` / `U+2029` 折成空格），否则一条 `description` 就能把后半段顶成代码行。
- op 的 `x-function.description` **仍被丢弃**（既有规定不变：签名见证只读 `params` / `returns` / `owner`）。
- **TS 侧本要求零新增**：逐值 / 类型级 JSDoc 与封闭枚举值对象一并归后续变更（本变更对 TS 只落「封闭枚举 → 字面量联合」）。

**封闭枚举的唯一形态 = `oneOf: [{const, description}, …]`**：

- `$defs` 条目顶层的 `enum` 数组**退役**（装载期拒收，出路指向本形态）；`const` 只允许出现在 `oneOf` / `anyOf` 的分支内，且该 `const` MUST 是标量。
- Rust → `pub enum`：每个 `const` 分支出一个 unit variant（变体名由既有 `variant_name` 归一）+ `///`（分支 `description`）；混合分支（部分带负载）沿用既有「带负载变体」形态。
- TS → 字面量联合（`export type X = 'off' | 'warn';`，成员经 `ts_string_literal` 转义 / 数字与布尔原样），MUST NOT 出 `enum` 关键字，MUST NOT 出值对象。
- `oneOf` 带负载的分支其 wire 面不出（见上表）。

**索引形状分类**：`def_shape` 的 `enum` 类目 SHALL 改由「`oneOf` / `anyOf` **全 `const` 分支**」触发，其余 union 记 `variant`；`enum` 数组不再产生任何类目（装载期已拒）；容器条目（`type: "array"` / `type: "object"` + 对象型 `additionalProperties`）记 `array` / `map`（判序 `reexport → class → union → array / map → scalar → object`）。`categories` 键集合由六键扩为八键（新增 `array` / `map`；零值键可省可留，字典序）——`ArchiInterfaceAsset.categories` 与前端徽章的泛型渲染零改动。

**明确不做（本变更）**：wire 面的元素级声明位、负载 union 的线形态、`usize`、schema 侧的元组与别名词汇（`prefixItems` 等仍被 G1 拒；生成侧的具名容器 newtype 归「具名容器类型…」条，不是 schema 词汇扩展）、`async` 短形与见证分叉（归独立变更）、TS 值对象、`$defs` 字段形状判据。

#### Scenario: 三个代表类型与手写逐字等价

- **WHEN** 把一个「有字段 struct（具名 `$ref` 字段 + camelCase 键 + 字段说明）」、「一个含 `Option<string>` / `boolean` / 完整 `u64` 值域 integer / `array<string>` 的 struct」、「一个 unit-only 封闭枚举（`oneOf` + `const` + 逐值 `description`、`lowercase`）」分别写成 schema 并渲染 `.i.rs`
- **THEN** 三者的类型定义段（`///` 注释 + `derive` 行 + 容器 `#[serde(rename_all = …)]` + 变体 / 字段行）与手写对应段落**逐字相同**；`derive` 项顺序与手写一致；`Default` 与 `#[default]` 只在 `$defs.<T>.default` 在场且命中某 `const` 分支时出现（命中分支带 `#[default]`，`default` 缺省 ⇒ 零 `Default`）

#### Scenario: `default` 关键字决定缺省变体

- **WHEN** 分别渲染三个同形三值封闭枚举（`off` / `warn` / `strict`）：一份带 `"default": "off"`、一份不带 `default`、一份带 `"default": "unknown"`（不命中任何 `const` 分支）
- **THEN** 第一份出 `Default` 且 `#[default]` 落在 `Off`（与手写逐字相同）；后两份零 `Default`、零 `#[default]`，`derive` 其余项逐字不变；第三份**不报错**（值不命中只是不推，不是坏输入）

#### Scenario: 零数据位与带负载形态的 wire 面缺席

- **WHEN** 渲染零字段 `object`（名义类型）、带负载 `oneOf`、以及一个含 `x-function` 字段的 `object` 三个条目
- **THEN** 第一个出 `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` 与既有产物**逐字节相同**、零 `Serialize` / `Deserialize` / `specta::Type`；第二个出 `Debug, Clone, PartialEq`（零 `Eq` / `Copy` / `Hash`）且同样零 wire 面；第三个同样零 wire 面、零 `Eq`，其字段仍出 `fn(…)` 指针形；三者都不 panic、不产半截属性行

#### Scenario: 关键字键与容器级 rename_all 组合成立

- **WHEN** 写 `{"$defs": {"T": {"type": "object", "properties": {"in": {"type": "integer"}, "typeOnly": {"type": "boolean"}}, "required": ["in", "typeOnly"]}}}`
- **THEN** 生成为 `#[serde(rename_all = "camelCase")] pub struct T { pub r#in: i64, pub type_only: bool }`；把两个本地名经该 serde 形态映射回去恰得 `in` / `typeOnly`（round-trip 成立）；源码零 `#[serde(rename = "in")]`（`r#` 已足够）

#### Scenario: 符号键原样出线，类型别名是伴生名

- **WHEN** 给一个 TS 元素写方法 `setKind`、函数 `elementToString` 与参数 `nextKind`，给一个 Rust 元素写方法 `set_kind`
- **THEN** `.i.ts` 的方法 / 参数逐字输出 `setKind` / `nextKind`，函数类型别名派生为 `ElementToString`——schema 键、关系名与代码导出名逐字一致（`elementToString`），PascalCase 只出现在伴生类型名上；`.i.rs` 逐字输出 `set_kind`

#### Scenario: 值域只认完整区间

- **WHEN** 分别渲染 `[0, 4294967295]`、`[0, 18446744073709551615]`、`[-2147483648, 2147483647]`、无 bounds、`maximum: 100`、仅 `minimum: 0` 六个 integer
- **THEN** 前三个出 `u32` / `u64` / `i32`；后三个一律 `i64`（`maximum: 100` MUST NOT 出 `u8`）；`type: "number"` 恒 `f64`；`["integer","null"]` + 完整 u32 值域出 `Option<u32>`

#### Scenario: 注释三处且空串零行

- **WHEN** 写带类型级 / 字段级 / 变体级 `description` 的条目，另写一个 `description: ""` 的条目与一个带 `x-function.description` 的 op
- **THEN** 前者三处各出一行 `///`（文本与契约逐字相等）；空串条目零注释行；op 的 `.i.rs` 产物与不带 `description` 时**逐字节相同**；含换行 / `U+2028` 的 `description` 不产生裸代码行

#### Scenario: 环与不可推 facet 是保守而非猜测

- **WHEN** 渲染一个字段为自身 `$ref` 的 `object`，与一个含 `number` 字段的 struct
- **THEN** 前者 `derive` 无 `Copy`（且渲染在有限步内返回、不栈溢出）；后者 `derive` 无 `Eq`；两者都**不报错**（推不出来只是不推）；facet 推导两次调用同一 schema 结果逐字相同

#### Scenario: 封闭枚举的 `enum` 数组路径被装载期消灭

- **WHEN** 写 `{"$defs": {"Plain": {"enum": ["a", "b"]}}}`，另写一个条目顶层裸 `{"const": "a"}`
- **THEN** 两者均 `ApiError`：前者点名 `$defs.Plain.enum` 并给出 `oneOf: [{"const": "a", "description": "…"}]` 的出路，后者点名 `const` 只允许在 `oneOf` / `anyOf` 分支内；`oneOf` 分支内的 `const` 正常通过；源码 `enum_block` 零命中（两渲染器都不再有该函数）

#### Scenario: 索引类目按触发点分流

- **WHEN** 对「`oneOf` 全 `const`」与「`oneOf` 带一个负载分支」两个 `$defs` 条目取形状分类并渲染生成物
- **THEN** 前者记 `enum`、后者记 `variant`；`categories` 的键集合与改动前相同；在案生成物逐字节不变

#### Scenario: 生成物是格式化器固定点

- **WHEN** 对 golden 用例（含 `derive` 行超宽折行形态）执行生成（`archi_api_generate`）后跑 `cargo fmt --all --check`
- **THEN** 零 diff（生成器产出即已格式化的稳定态）；MUST NOT 出现「生成物文本与手写逐字相同但 fmt 判红」的二选一

### Requirement: 条目层与值位的键集封闭（四子闸 / 四张封闭集 / 已知静默清单）

`$defs` 条目层与**值位**的键集 SHALL 各由一张**封闭允许集**（allowlist，不是黑名单）判定——表外一律 `ApiError`，MUST NOT 先放行、再指望渲染器兜底。允许集的正当性 SHALL 逐键标注**消费者**：无消费者的键 MUST NOT 进表（放行一个没人读的键，只是把静默挪了个位置）。本条与「接口定义文件的装载校验与写闸」⑨ 是同一实现的两个描述面，闸数仍九道。

- **四张封闭集**（持有者是 `api::schema` 的四张集；其中值位允许集的映射规则键从 `common.json` 派生，其余为静态常量；常量名归 dev-design，语义固定）：

| 常量 | 内容 | 说明 |
|---|---|---|
| 条目层允许集 | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` / `x-common` / `description` / `$comment` / `title` / `examples` / `items` / `additionalProperties` | **含** `items` / `additionalProperties`（本变更：具名容器落点；适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表） |
| 条目层 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` / `array` | 缺省合法；`array` 为具名数组落点（`items` 必填）；`null` 与数组形态仍拒（nullable 只属值位） |
| 值位允许集 | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `description` / `$comment` / `title` / `examples` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-common`，**外加映射规则表的协议键** | 静态 19 键 + `common.json` 规则名经 `protocol_key` 归一的协议键（**规则表已置空 ⇒ 动态部分为零键**，`outcome` 不再合法；派生机制保留）；**含** `properties` + `required`（值位内联 object 是协议内合法形态）与 `items` / `additionalProperties` |
| 值位 `type` 值域 | `object` / `string` / `integer` / `number` / `boolean` / `array` / `null`，外加**数组形态** `[X]` 与 `[X, "null"]` | 数组形态的非 `null` 项恰一个；多类型联合会被渲染器静默丢，故拒 |

- **注记集只定义一处**：`description` / `$comment` / `title` / `examples` / `x-common` SHALL 组成**一个共享常量切片**，两张允许集的注记子集与 `$ref` 条目的兄弟键判据 MUST 读它（允许集判定 = 结构键 ∪ 该切片，或由测试断言逐项相等），MUST NOT 在两张表里各抄一份注记字面量——写两份的那天，「注记在条目层合法、在字段位非法」的双轨就回来了。
- **G1 · 条目层键集**：`$defs.<T>` 的键 MUST ⊆ 条目层允许集。表外一律 `ApiError`，文案 SHALL 点名 `$defs.<T>.<key>`、族别与一条可执行出路：**构图族**（`allOf` / `not` / `if` / `then` / `else` / `dependentSchemas` / `dependentRequired` / `dependencies` / `patternProperties` / `propertyNames` / `unevaluated*` / `prefixItems` / `contains` / `minContains` / `maxContains`）与**约束族**（`pattern` / `format` / `minLength` / `maxLength` / `minItems` / `maxItems` / `uniqueItems` / `multipleOf` / `minProperties` / `maxProperties`）在本协议零支持（两个渲染器结构上不认这些词——源码里零字面量），放行即静默丢。
- **逐键消费者对照（允许集的正当性）**——表内每个键 MUST 有一个消费者；零消费者的键只有两类：**注记**（不携带断言）与**裁决 A2 保留的协议内合法形态**（值位 `properties` / `required`，产物缺席登记在 L1）：

```text
条目层  $ref            → Contract::from_schema / reexport_defs / reexport_target
        type            → shape_of / def_shape / schema_type
        properties      → trait_block / interface_block / property_schemas
        required        → required_of / 可选轴（Option<T> / {field}?: T）
        items · additionalProperties → shape_of / def_shape / value_type（具名容器：array / map newtype）
        oneOf · anyOf   → union_choices（def_shape 类目 + 两渲染器形态）
        default         → enum_default_variant（仅 union 且全 const 分支）
        minimum · maximum · exclusive*  → integer_type（本地宽度）
        x-class         → shape_of / verify_class_members
        x-constructor · x-static        → verify_class_members / trait_block / TS `<C>Constructor`
        x-common        → degraded_marks（真实债表）
        description     → doc_line（/// 类型级注释）
        $comment · title · examples     → 零消费者（注记）
值位    $ref            → value_type / nullable_breakdown / schema_type
        type            → 同上 type 分派
        items · additionalProperties    → value_type（array / map 形态）
        oneOf · anyOf   → union_choices（TS 值与条目同源展开 union；Rust 可空联合经 nullable_breakdown）
        const           → variants_block（union 分支）
        minimum · maximum · exclusive*  → integer_type（经 value_type）
        x-common        → degraded_marks
        properties · required           → **裁决 A2 例外**（内联 object 协议内合法，产物待补 ⇒ L1）
        description     → doc_line（字段注释）
        default · $comment · title · examples → 零消费者 / 注记
```

- **映射规则的协议键是值位允许集的动态部分**：`common.json` 每条规则名经单点 `protocol_key` 归一后是值位的一个合法键。允许集 MUST 从规则表**派生**这一组键（同一 `ApiMeta.common`，零第二份清单），MUST NOT 手抄规则名——增删规则必须自动跟随，否则草稿与真实契约会在下一次改表时被自己的闸拒。本变更把规则表内容置空（`{}`，机制与 `parse_common` / `meta.common` 保留）⇒ 动态键集为空、`outcome` 键从此是表外键（`ApiError`）；错误通道改由函数级 `throw`（值位根，不是协议键）承载，见「错误通道 `throw`（函数级键）与 `outcome` 信封退役」。
- **条目层 `items` / `additionalProperties` 落点（本变更）**：两键不再是「值位族错位」——条目层已具名容器落点，适用条件与 `type` 匹配归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」的适用性表；`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役（该族文案不再存在）。
- **E · 条目层 `type` 值域**：条目层 `type` MUST ∈ 条目层 `type` 值域 ∪ 缺省（六值：`object` / `string` / `integer` / `number` / `boolean` / `array`）。拒 `null`、拒数组形态（nullable 只属值位：`nullable_breakdown` 只吃值位）。`type: "array"` 的 `items` 必填、`items` / `additionalProperties` 的值须是 JSON 对象等适用性判据归「具名容器类型…」条，仍落 ⑨ 内。本判据是**值域谓词**，MUST NOT 被实现成第二套形状判定——`shape_of` / `def_shape` 的判序与「形态判定只做一次」的纪律逐字不变。
- **G2 · 值位键集**：同一个谓词递归应用到**值位**。射程取中档 = 条目层 + 值位，MUST NOT 扩到全文档任意对象（`properties.<k>` 已由形态白名单封、`x-function` 内层按既有纪律是自由形状）。值位键 MUST ⊆ 值位允许集，值位 `type` MUST ∈ 值位 `type` 值域 ∪ 缺省；值位 `enum` **数组** MUST 被拒（条目层已退役、值位此前漏了）并给出路「写 `oneOf` + `const` 分支」；构图族与约束族沿用 G1 的族别文案。值位 `type` 的**数组形态**按非 `null` 项判结构键适用性（既有 18 处可空数组 `["array","null"]` 不误伤）。
- **值位根 SHALL 枚举式给出，MUST NOT 纯递归**（`x-function` 内层自由形状：纯递归会把 `params[]` 元素的 `name` / `async` 当未知键拒掉；`extends` 到「碰到对象就判」的形态一律不接受）：

```text
R1 模块 op        properties.<k>.x-function.params[].schema / .returns / .throw
R2 条目成员       $defs.<T>.properties.<f>   ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns / .throw 是根；
                                              否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema（无 throw——禁项归构造器条）
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns / .throw
R5 union 分支     条目层 oneOf / anyOf 的每个分支（同是值位：分支走同一 value_type 渲染）
R6 数组元素位     $defs.<T>.items（对象形态）→ 值位 schema（本变更新增）
R7 字典值位       $defs.<T>.additionalProperties（对象形态）→ 值位 schema（本变更新增）

visit_value 的递归下行口（四个，不是三个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

- **`throw` 与 `returns` 同根同判**：`x-function.throw` 的值是值位 schema（R1 / R2 / R4），与 `returns` 走同一个 `visit_value`；`throw` 自身不是值位允许集里的键（值位对象里写 `throw` 即表外键 `ApiError`）；R3 构造器无 `throw`（禁项归「类型的构造入口与静态方法」）。
- **G3 · `$ref` 条目的谓词单点化 + 本地 alias 判死**：`$defs` 带 `$ref` 的条目即**透传条目**，兄弟键 MUST ⊆ 注记集（`{ "$ref": …, "description": "…" }` 合法），任何结构关键字并存即 `ApiError`（文案并列注记集）；`$defs` 条目的 `$ref` MUST 指向**外部契约文件**，指向本文件 `#/$defs/<名>` 即 `ApiError`（同文件复用直接写 `$ref`，别名无落点——两渲染器对本地 alias 零字节）。同一条兄弟键纪律也覆盖**值位**：值位带 `$ref` 时其余键 MUST ⊆ 注记集（`{"$ref": …, "type": "null"}` 一类即拒——渲染器只读 `$ref`，其余键会被静默丢）。真值只有一个谓词（含 `$ref` ∧ 其余键 ⊆ 注记集），六处消费点（`Contract::from_schema` 的 `types` / `reexports` 二分、`declared_types`、`local_defs`、`reexport_defs`、`def_shape`、`dto` 的 `assets.interface` 二分）MUST 共用；渲染期两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），但它们不再承担判据。
- **G4 · `oneOf` 与 `anyOf` MUST NOT 并存**：两层同判。今天两层各有一套静默优先级（条目层 `oneOf.or_else(anyOf)`、值位 `anyOf.or_else(oneOf)`）——同一份 schema 在两处含义不同，且落后的那一支整段丢。并存即 `ApiError`，出路「只留一个」。
- **判序（落点固定，MUST NOT 调换）**：G3 是**既有 ②（`$ref` 形态与兄弟键）的改写**，落点不变（嵌套 `$defs` 之后、`x-class` 分支之前）；G1 / E / G2 / G4 四条新判据排在**既有五条 `$defs` 规则、`x-class` 骨架分支与封闭词表三判之后**、`verify_class_key_positions` 与降级词表之前——外层规则与骨架规则优先，MUST NOT 让新判据遮蔽它们。同一层内先判 `type` 值域（E）再判键集（G1）——`type` 一旦被判死，容器键的适用性文案就不是首要问题；G4 在两层各判一次（随所在层的键集判据同趟）；**结构键适用性**（`items` / `additionalProperties` / `properties` / `required` 与 `type` 的匹配、条目层 `properties` ∧ `additionalProperties` 互斥、`oneOf` / `anyOf` 独占形状位）紧随 G4、G2 值位键集与新增两值位根（R6 / R7）最后。**闸数仍九道**：新规则落 ⑨，MUST NOT 新增第十道闸。
- **两处拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中**骨架分支**（文案讲「与类语义互斥」）；非 `x-class` 的**对象型** `additionalProperties` 在本变更后合法（具名 map 条目），**布尔** `false` 由适用性表拒（文案「值须是 JSON 对象」）。两族文案 MUST NOT 合并成一句。
- **已知静默清单（债表：本变更只关其中一部分）**——四子闸落地后仍**允许但不产产物**或**结构上碰不到**的形态 SHALL 在此登记；新增静默 MUST 先登记再放行：

| 层 | 形态 | 今天 | 本变更后 | 归属 |
|---|---|---|---|---|
| L1 | 值位内联 object（匿名 struct） | `serde_json::Value` / `Record<string, unknown>` | **不变**（写闸放行） | 协议内合法，渲染补齐属后续变更 |
| L1 | 值位 `oneOf` / `anyOf` 无可空分支（多类型联合） | Rust `serde_json::Value`；TS `unknown` | TS **已补**（`value_type` 经 `union_choices` 展开 union）；Rust 仍兜底 | 载荷联合的线形态未定义（Rust 侧留白） |
| L1 | `x-function` 内层未知键（`param` 抄成 `params`） | 静默零参 | **不变** | 内层自由形状的既有纪律；独立变更 |
| L1 | `x-class` 的「至少一条构造通路」 | 零判据、零警告 | **不变** | 跨元素事实，判定面本期缺席 |
| L1 | 值位 `{properties, additionalProperties}` 并存（`properties` 被 `value_type` 丢） | 静默 | **不变** | 旧 L1 债，本期不动（同形态在**条目层**已由适用性表拒） |
| L2 | `oneOf` 与 `anyOf` 并存 | 落后一支整段丢 | **关**（G4） | 本变更 |
| L2 | `default` / `const` 在其触发形态之外（非封闭枚举 / 非 union 分支） | 零消费者 | **不变** | 键-形态组合面，收益递减 |
| L2 | `minimum` / `maximum` 不在 `type: "integer"` | 零消费者 | **不变** | 同上 |

- **明确不做**：不给构图关键字补渲染（那是「加继承」，属姊妹篇）；不动 `shape_of` / `def_shape` 判序（新闸是键集 / 值域 / 适用性谓词，不推形态）；不新增 `ArchiApiFindingKind` 值（错误在装载期死，判据仍十值）；**「不给非 `x-class` object 补 map / array 渲染」一条在本变更反转**——条目层 `array` / `map` 的渲染归「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」，本条只钉校验面。

#### Scenario: 条目层未知键按族拒收

- **WHEN** 分别把 `allOf` / `not` / `if` / `patternProperties` / `pattern` / `format` / `minItems` / `multipleOf` 写进一个 `$defs` 条目
- **THEN** 每次均 `ApiError` 且文案点名 `$defs.<T>.<key>` + 族别（构图 / 约束）+ 一条可执行出路；允许集内的键**按形状族**各自成条目时通过（对象族 `type` + `properties` + `required`、数组族 `type: "array"` + `items`、map 族 `type: "object"` + `additionalProperties`、封闭词表族 `oneOf` + `default`、类族 `x-class` + `x-constructor` + `x-static`、标量族 `type` + 数值界、注记键各自可叠加）——MUST NOT 把 `type` + `properties` + `oneOf` + `x-class` 全塞进一条目断言 Ok（union 独占形状位由适用性表拒）

#### Scenario: 条目层容器形态与 `type` 值域各自可判

- **WHEN** 分别写条目层 `type: "array"` 缺 `items`、条目层 `type: "array"` 带 `properties`、条目层 `type: "object"` 带 `items`、条目层 `type: "object"` 带布尔 `additionalProperties: false`、条目层 `type: "null"`、条目层 `type: ["object", "null"]`
- **THEN** 六次均 `ApiError`：前四条按适用性表报错（缺 `items` / `type` 与成员键错配 / 值须是 JSON 对象），后两条按 `type` 值域报错（nullable 只属值位）；四族文案互不相等；把前四条各换成 `{"type":"array","items":{"type":"string"}}` / `{"type":"object","additionalProperties":{"type":"string"}}` 两个合法容器条目后通过（见「具名容器类型…」条）

#### Scenario: 值位七个根与四个下行口同判

- **WHEN** 分别把 `allOf` 写进 `properties.<k>.x-function.params[].schema`、`.returns`、`.throw`、`$defs.T.properties.<f>`（数据字段）、`$defs.T.properties.<f>.x-function.returns`、`$defs.T.properties.<f>.x-function.throw`（函数指针字段）、`$defs.T.x-constructor.x-function.params[].schema`、`$defs.T.x-static.<名>.x-function.returns`、`$defs.T.x-static.<名>.x-function.throw`、`$defs.T.oneOf[0]`（载荷分支）、`$defs.T.items`（数组元素位）、`$defs.T.additionalProperties`（字典值位），以及三层嵌套字段（`properties.a.properties.b.allOf`）
- **THEN** 逐处均 `ApiError` 且 pointer 逐处点名；同一份 schema 里 `x-function` 内层的 `params[].name` / `async` / `owner` **不被**判为未知键（值位根是枚举而非纯递归）

#### Scenario: 值位合法形态放行

- **WHEN** 写值位 `{"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}`（内联 object）、`{"type": "array", "items": {"type": "string"}}`、`{"type": "object", "additionalProperties": {"type": "string"}}`、`{"$ref": "#/$defs/T", "description": "注记"}`、`{"type": "string", "minimum": 0}`、`{"type": "null"}`、`{"type": ["string", "null"]}`、`{"x-common": {"note": "错误面"}}`（仅注记条目）
- **THEN** 八者全过写闸；内联 object 的产物仍是兜底（`serde_json::Value` / `Record<string, unknown>`）——「允许但无产物」由 L1 登记，MUST NOT 被读成渲染已支持；`outcome` 已随规则表置空成为表外键（写 `{"x-common": {"note": "错误面"}, "outcome": {"type": "string"}}` 即 `ApiError`，`{"result": …}` 同拒）；`throw` 不是值位允许集里的键（值位对象里写 `throw` 即表外键）

#### Scenario: `$ref` 条目与本地别名

- **WHEN** 分别写 `{"$ref": "<相对前缀>Child.schema.json#/$defs/Y", "description": "别名注记"}`（注记 + 透传）、同一 `$ref` 再加 `"type": "object"`、`{"$ref": "#/$defs/A"}`（本地别名）
- **THEN** 第一条通过且被判为**透传条目**（`types` 面零、`reexports` 面有它、生成物零本地定义）；第二条 `ApiError` 且文案并列注记集；第三条 `ApiError` 并给出路「同文件复用直接写 `$ref`，别名无落点」

#### Scenario: `oneOf` 与 `anyOf` 并存两层同拒

- **WHEN** 分别写条目层同带 `oneOf` 与 `anyOf`，以及值位 `{"oneOf": [...], "anyOf": [...]}`
- **THEN** 两次均 `ApiError`，文案点名并存的两键与「只留一个」的出路；只剩一个时两侧照旧渲染（条目层封闭枚举 / 值位可空联合）

#### Scenario: 判序不遮蔽既有规则

- **WHEN** 分别构造「嵌套 `$defs` + `allOf`」「`x-class` 缺 `type` + `allOf`」「条目顶层 `enum` + `allOf`」「`x-class` + `additionalProperties`」
- **THEN** 四次分别先报嵌套 `$defs` / `x-class` 缺 `type` / `enum` 退役 / 「与类语义互斥」，新子闸零遮蔽；各自单独去掉既有违例后，才落到 G1 / E 的文案

#### Scenario: 存量零回归

- **WHEN** 对 `archi/tests/corpus/**` 的 schema 逐份跑 `validate_schema`，并对模型目录在盘的 `<叶段>.schema.json` 逐份跑同一函数
- **THEN** 语料全 `Ok`；模型目录下的存量 schema 逐份 `Ok`（`outcome` 数据迁移批已收口：零表外键、零跳过、零 `ignore`；条目层键集、值位键集逐项 ⊆ 允许集）；语料金样随 `common.json` 摘要重录后零差异

### Requirement: 具名容器类型（`$defs` 条目层 array / map）与结构键适用性

`$defs` 条目层 SHALL 开放**具名容器类型**两形态：`type: "array"`（带 `items`）与 `type: "object"`（带**对象型** `additionalProperties`）。导出仍走既有同名镜像 `properties.<k>: { "$ref": "#/$defs/<T>" }`（无新语法、无新落点、无新 `x-` 键）；容器条目无 `$ref`，按 `is_reexport_entry` 二分自动落 `types` 面（`Contract::from_schema` 零改动）。「本地 `$ref` alias 判死」只约束 `$defs` 里用 `$ref` 复写别处的 reexport 写法——具名容器是普通本地定义（无 `$ref`），不冲突。

- **条目层两形态（本变更唯一新增的形状）**：
  - `array` 条目：`type: "array"` ∧ `items` **必填** ∧ `items` 的值须是 JSON 对象（schema）；元素位接受完整值位语法嵌套（`$ref` / 可空 / 嵌套容器 / union 分支 / 内联 object…）。条目层 `type: "null"` 与数组形态 `["X", "null"]` **不松**（nullable 仍只属值位）。
  - `map` 条目：`type: "object"` ∧ 对象型 `additionalProperties`（**布尔 `false` 拒**：不是 schema）；`properties` ∧ `additionalProperties` **禁止并存**（条目层 fail-closed）。
- **适用性表（⑨ 内统一判据，条目层与值位同判；同层兄弟约束）**：

| 键 | 适用条件（同层兄弟） | 附加形态要求 |
|---|---|---|
| `items` | `type` 必填且 == `"array"` | 必填（条目层 `array` 条目）；值须是 JSON 对象（schema） |
| `additionalProperties` | `type` 必填且 == `"object"` | 值须是 JSON 对象（布尔 `false` 拒） |
| `properties` | `type` 必填且 == `"object"` | 含 `{"type":"string","properties":…}` 拒（既有静默丢一并关掉） |
| `required` | `type` 必填且 == `"object"` | 无 `properties` 时由既有 `required ⊆ properties` 闸拒（不重复判） |
| `oneOf` / `anyOf` | **独占形状位**：同层 MUST NOT 出现 `type` / `properties` / `required` / `items` / `additionalProperties` | 分支是值位根（R5 既有）；`default` 可并存（封闭枚举缺省）；`oneOf` ∧ `anyOf` 互斥（G4 既有） |

- **反向同判**：`type: "array"` 条目带 `properties` / `required` ⇒ 拒（array 无成员位）；`type: "object"` 条目带 `items` ⇒ 拒（`items` 只属 array 条目）；条目层 `properties` ∧ `additionalProperties` ⇒ 拒（二选一）。`type` 必填且匹配：带容器 / 成员键时 `type` 缺省或错配即拒（`items` ⇒ `"array"`；`additionalProperties` / `properties` / `required` ⇒ `"object"`）。值位 `type` 的数组形态按非 `null` 项归一后判适用性（既有 18 处可空数组不误伤）。
- **union 独占的理由**：三个形状判定（`shape_of` / `ts::type_block` / `def_shape`）与值位的 `nullable_breakdown` 都**先判 union**，兄弟结构键会被静默丢。值位可空联合不受影响：`{"anyOf": [X, {"type":"null"}]}`（无兄弟结构键）照旧合法。
- **条目层键集与值位根**：条目层允许集新增 `items` / `additionalProperties` 两键（`VALUE_ONLY_KEYS` 及其「条目层没有落点」专属文案退役）；值位新增两个枚举根——`$defs.<T>.items`（对象形态）→ `visit_value`、`$defs.<T>.additionalProperties`（对象形态）→ `visit_value`（不挂根 ⇒ 元素位内 `allOf` / 未知键零校验）。`visit_value` 内加同一条 union 独占 / 容器适用性谓词（值位同判）。判据落既有 ⑨，判序：键集 / 值域（E → G1）→ G4 → 适用性 → G2 值位根；**闸数仍九道**（MUST NOT 新增第十道）。
- **`x-class` 与容器结构上互斥**：`x-class` 骨架分支仍先要求 `type: "object"` ∧ 无 `additionalProperties`（`x-class` + `additionalProperties` 仍命中「与类语义互斥」文案）；`x-class` + `items` 由 `x-class` 骨架的「必须是 object」拒。
- **渲染产物（容器 newtype）**：
  - Rust：newtype 元组结构体（`pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);`），复用既有 `Shape::Newtype` 臂；facet 与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面 `Serialize, Deserialize, specta::Type`；**不出 `Copy` / `Hash` / `Default`**）。`scalar_type` 退役（`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`，标量四值结果逐字不变；容器自然出 `Vec<T>` / `BTreeMap<String, T>`）；`is_unit_object` / `is_zero_field_object` 收紧——带 `additionalProperties` 的 object 不是零字段 object（否则 `constructible` 对元组结构体生成 `new()` 编译错）；`needs_map_import` / `eq_able` / `value_type` 零改动。
  - TS：`export type Tags = string[];` / `export type Labels = Record<string, string>;`（`type_block` 的容器分支走既有 `value_type` / `array_of`，置于 `interface_block` 之前；`is_scalar` / `scalar_type` 不动）。
- **分类面**：`def_shape` 增 `array` / `map` 两臂，判序 `reexport → class → union → array / map → scalar → object`（array ⇔ `type=="array"`；map ⇔ `type=="object"` ∧ 对象型 `additionalProperties`）；`ArchiInterfaceAsset.categories` 六键 → **八键**（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`；零值键可省可留，字典序）；`dto.rs` 的 `categories` 文档列举随动；前端徽章 `Object.entries(categories)` 泛型渲染、**零前端改动**。
- **渲染器全深度扫描零改动**：`verify_degraded_marks` / `collect_nested_refs` 已全深度，容器元素位内的 `x-common.degraded` / `$ref` 天然覆盖。
- **存量零回归**：全仓 `*.schema.json` 零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象；语料金样同；`api:export` 后 `.i.rs` / `.i.ts` 零 diff；`bindings.ts` / `bindings.zod.ts` **类型形状**零 diff（`dto.rs` 文档列举随动只影响 `bindings.ts` 的文档注释行）。
- **明确不做（本变更）**：`pub type` 别名（`walk_items` 不抽 `syn::Item::Type` ⇒ `.i.rs` 的 `pub type` 不入符号集 ⇒ `apiMissing`；属另案）；条目层 `type: "null"` / 数组形态 `["X","null"]` 的放开；`Copy` / `Hash`（`Copy` 对 `Vec` / `BTreeMap` 不可行；`Hash` 需新递归谓词且可用性断续——`Struct` / `Newtype` 本身不 derive `Hash`，属另案）；`#[serde(flatten)]` catch-all（Rust 可行但 TS 无忠实写法，条目层直接拒并存）；值位既有的 `{properties, additionalProperties}` 静默（旧 L1 债，本期不动）；L2 债（数值界非 integer、`default` / `const` 非触发形态）不动。

#### Scenario: 三形态容器条目各出两种语言产物

- **WHEN** 分别写 `$defs.Tags = {"type":"array","items":{"type":"string"}}`、`$defs.Labels = {"type":"object","additionalProperties":{"type":"string"}}`、`$defs.Modes = {"type":"array","items":{"$ref":"#/$defs/Mode"}}`（`Mode` 为既有封闭枚举）并在 `properties` 各写同名镜像 `$ref`，重生成
- **THEN** `.i.rs` 依次出 `pub struct Tags(pub Vec<String>);` / `pub struct Labels(pub BTreeMap<String, String>);` / `pub struct Modes(pub Vec<Mode>);`，三者的 `derive` 与 wire 面与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + `Serialize, Deserialize, specta::Type`，零 `Copy` / `Hash` / `Default`）；`.i.ts` 依次出 `export type Tags = string[];` / `export type Labels = Record<string, string>;` / `export type Modes = Mode[];`；三者各记 `categories` 的 `array` / `map` / `array` 一笔，且 `types` 数组含它们

#### Scenario: 适用性表正反例（条目层）

- **WHEN** 分别写 `{"$defs":{"T":{"type":"array","items":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"array"}}}`（缺 `items`）、`{"$defs":{"T":{"items":{"type":"string"}}}}`（缺 `type`）、`{"$defs":{"T":{"type":"object","additionalProperties":false}}}`、`{"$defs":{"T":{"type":"object","properties":{"a":{"type":"string"}},"additionalProperties":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"string","properties":{"a":{"type":"string"}}}}}`、`{"$defs":{"T":{"type":"array","properties":{"a":{"type":"string"}}}}}`、`{"$defs":{"T":{"type":"object","items":{"type":"string"}}}}`、`{"$defs":{"T":{"type":"object","oneOf":[{"const":"a"}]}}}`
- **THEN** 第一条通过；其余八条均 `ApiError`，文案各点名 `$defs.T.<键>` 与一条可执行出路（缺 `items` / `type` 缺失或错配 / `additionalProperties` 值非对象 / `properties` ∧ `additionalProperties` 互斥 / `type` 与成员键不符 / union 独占形状位）

#### Scenario: union 独占形状位两层同判

- **WHEN** 分别写条目层 `{"oneOf":[{"const":"a"}],"type":"object"}`、值位 `{"oneOf":[{"const":"a"}],"description":"…"}`（合法对照）、值位 `{"anyOf":[{"type":"string"},{"type":"null"}],"items":{"type":"string"}}`、条目层 `{"oneOf":[{"const":"a"},{"const":"b"}],"default":"a"}`（合法对照）
- **THEN** 第一条与第三条 `ApiError`（文案点名 union 与并存的兄弟结构键、出路「只留一个形状」）；第二 / 第四条通过（`description` / `default` 可与 union 并存）；值位可空联合 `{"anyOf":[X,{"type":"null"}]}` 照旧合法

#### Scenario: 容器元素位挂进值位校验

- **WHEN** 分别把 `allOf` 写进 `$defs.T.items` 内、`$defs.T.additionalProperties` 内、以及两层嵌套 `$defs.T.items.properties.a.allOf`
- **THEN** 三次均 `ApiError` 且 pointer 逐处点名（两个新值位根已挂）；合法元素位（`$ref` / 可空 `["string","null"]` / 嵌套 array / 内联 object…）通过；元素位内 `x-common.degraded` 照旧被全深度标记扫描计入

#### Scenario: `x-class` 与容器结构互斥

- **WHEN** 分别写 `{"type":"object","x-class":true,"additionalProperties":{"type":"string"}}`、`{"type":"array","x-class":true,"items":{"type":"string"}}`
- **THEN** 两者均 `ApiError`（前者命中「与类语义互斥」文案、后者命中 `x-class` 骨架「必须是 object」的文案），均不落适用性表族；错误不抵达渲染期

#### Scenario: 存量零回归与生成物零 diff

- **WHEN** 对在盘全部 `<叶段>.schema.json` 与 `archi/tests/corpus/**` 的 schema 逐份跑 `validate_schema`，再跑 `api:export`
- **THEN** 全 `Ok`（存量零条目层 `type: "array"` / 对象型 `additionalProperties`、零 union 与结构键同对象）；`.i.rs` / `.i.ts` 零 diff；`bindings.ts` / `bindings.zod.ts` 类型形状零 diff（仅 `ArchiInterfaceAsset` 的文档注释行随 `dto.rs` 文档列举改八形状）

### Requirement: Rust 取数面的模块路径表与 reexport 别名物化

Rust 取数器（`api/extract/rust.rs`）SHALL 让「重导出点改名」与「重导出不改名」都进入代码导出集：逻辑模块路径只能沿 `mod` 的 ident 从 crate 根拼出（`ApiSymbol.file`、文件名与 `#[path]` 都对不上逻辑名），故在 `walk_modules` 顺手建表，收集完成后一趟解析——`Rename` 叶物化、`Name` 叶原地升级。

- **模块表**：`Collected` SHALL 增 `modules: BTreeMap<String, ModuleEntry>`（crate 根键 = `""`）与 `use_facts: Vec<UseFact>`；`ModuleEntry` 记 `direct`（该模块直接声明符号在 `symbols` 里的下标，声明序稳定句柄）、`reachable`（经 `pub mod` 链含 glob 出线可达）、`in_test`（`#[cfg(test)]` 子树内）、`file`（定义所在文件，内联 mod 与父同）。`symbols` 只 push、不改序。
- **路径拼法**：`walk_modules` 增形参 `module_path: &str`；`join(parent, name) = if parent.is_empty() { name } else { format!("{parent}::{name}") }`；三形态（内联 `mod a { … }` / `mod op;` 文件 / `#[path = "x.rs"] mod api_gen;`）共用「child = 父路径 + `mod` 的 ident」（不取文件名）；内联 mod 的 `directory` 沿用父（既有行为不扩展）。
- **内联双递归清理**：`walk_items` SHALL 增 `descend_inline: bool`：`extract_file` 传 `true`，`extract_crate` 与 `walk_modules` 两处传 `false`（钉点：内联 mod 含两个 `pub fn` 时 `inner.len()` 由 2 → 1）。
- **`Rename` / `Name` 叶都保留原路径**：`flatten_use_tree` 的 `Rename` 叶 SHALL 产 `UseFact { module, reachable, in_test, public, segments, local, renamed: true }`（`segments` = `a::b::validate` 的原路径段、`local` = 别名），`Name` 叶 SHALL 产 `UseFact { …, renamed: false }`（`segments` = 原路径段、`local` = 本地名）；两类叶**都**走路径解析（Name 叶不再走按名升格）。`pub(crate) use` 暂不收（与今天 `collect_reexports` 的 `is_pub` 一致）。
- **解析与物化**：全部 walk 完成后 SHALL 跑 `resolve_aliases(&mut Collected)`，对每条 fact（**不按 `renamed` 设门槛**，两类叶都入解析）：① 路径归一（`crate::X` → 根；`self::X` → 当前模块；`super::X` → 当前模块逐段上溯；前导 `::` / 裸 `X` → 先试当前模块、再试 crate 根）→ ② 最长模块前缀命中 `modules` 的键 → ③ 余 1 段 `name` 查该模块的 exports（初值 = 各模块 `direct` 里 `owner == None` 的符号；glob 展开见「Rust 取数面的 glob 统一解析与导出展开」）→ ④ 命中后按叶型分两臂：
  - `renamed == true`（**克隆物化**）：**克隆**目标符号——`name = local`、`visibility` 按三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余（私有模块里的 `pub use` / `pub(crate) use`）→ `CrateOnly`）、`file` / `line` 取**目标定义处**、`owner = None`——追加进 `symbols` 并登记 `exports[(fact.module, local)]`。物化不区分 kind（全 kind）。
  - `renamed == false`（**Name 叶原地升级，不克隆**）：MUST NOT push 新符号——只登记 `exports[(fact.module, local)] = target_index`（供链式 fact 继续查）并原地把 `symbols[target_index].visibility` 按同一三判定（`in_test` → `TestOnly`；`public` ∧ `module.reachable` → `External`；其余 → `CrateOnly`）重设；`file` / `line` / `kind` / `params` / `returns` / `owner` 保持定义处不动——`pub use` 的语义是「不创造名字，只改变名字对外可达的范围」。
  - 目标是 `mod` 不是符号（`pub use a::Sub;`）：`symbols` 里查不到 ⇒ 静默跳过——**设计留白，不猜**。
- **别名链与失败面**：别名链（`A as B` 再 `as C`）SHALL 多趟不动点 + `resolved` 防重；解析失败（目标模块不在表 / 目标名不在 exports / `super::` 越界）SHALL 静默跳过（零 finding、零 panic，与 TS 闭包「解析不到跳过」同口径）。链式 Name 叶（`edit::Reorder → edit::layout::Reorder`、`parser::parse_coverage → parser::coverage::parse_coverage`）与经 glob 出线的目标（`pub use crate::{CheckConfig, IgnoreRule}`，真身在 `api_gen`）要 exports 登记与 glob 展开（见「Rust 取数面的 glob 统一解析与导出展开」）都到位才通。
- **边界命中（B1 前置）**：`nested_boundaries` 命中（后代元素的文件 / 目录）的模块 SHALL 把其声明的自由符号名**只读登记**进名字表供别名解析查，符号 MUST NOT 并入父导出集（子树仍不进模块表 ⇒ 边界命中别名不再一律解析失败）。
- **`upgrade_reexported` 退役与 owner 传播**：全局按名升级 MUST 整段退役——`upgrade_reexported`、`reexported: Vec<String>`、`collect_reexports` 的名字半边、`Collected.glob_types`、`collect_glob_types`、`wildcards`（含 `walk_modules` 的 `wildcards` 参数）一并删除，**不留按名残留**（唯一升级通道 = 按解析到的 index 原地升 `External`）。`owner` 二次传播 SHALL 在 `expand_inherited` 之后统一跑一遍：`external_types` = `visibility == External ∧ kind != Function` 的符号名集合；凡 `owner ∈ external_types` 的符号 → `External`（幂等：多条 fact 指向同一 index 重复设 `External` 无害）。`pub use x::*` 的可达性 / 名字面 / exports 展开一律归「Rust 取数面的 glob 统一解析与导出展开」，不在本条另立通道。

#### Scenario: 根与模块 entry 的别名均物化为 External

- **WHEN** 夹具 A 写 `mod ask; pub use ask::validate as ask_validate;`（`ask.rs` 有 `pub fn validate(args: &Value) -> Result<AskQuestion, String>`）；夹具 B 写 `pub mod ask;` 且 `ask.rs` 内 `mod inner; pub use inner::validate as x;`
- **THEN** 两者导出集各含 `ask_validate` / `x`（`visibility = External`），`params` / `returns` 与目标 `validate` 相同（克隆），`file` / `line` 指向目标定义处、`owner = None`

#### Scenario: 契约反证不按名撞运

- **WHEN** 同一夹具上另写契约 op `validate`（代码只有别名 `ask_validate`），再写一份声明 op reexport 键 `ask_validate` 的契约
- **THEN** 前者报一条 `apiMissing`（点名 `validate`）；后者零 `apiMissing`（`ask_validate` 在导出集里）；两次都只用 `extract_element` 的真实抽取结果

#### Scenario: 内联 mod、`#[path]` 与目录 mod 的路径拼法

- **WHEN** 分别构造 `pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;`、`#[path = "x.rs"] mod api_gen;` + `pub use api_gen::foo as bar;`、目录模块 `mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;`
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

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub struct CheckConfig`）+ 根 `pub use api_gen::*;`，另一模块写 `pub use crate::CheckConfig;`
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

- **WHEN** 夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub struct CheckConfig`）+ 根 `pub use api_gen::*;`，另一模块写 `pub use crate::CheckConfig;`
- **THEN** glob 边使 `api_gen` 出线（`reachable` 回写为 true）、`CheckConfig` 经 `declared_pub` 后提升为 `External`；exports 根展开出 `("", "CheckConfig")`；另一模块的 Name 叶命中并原地升级；`symbols` 里 `CheckConfig` 恰 1 条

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

### Requirement: op reexport 契约词汇与生成物投影

`properties.<别名>` SHALL 允许 `$ref` 指向同 crate 子元素 schema 的 op（**op reexport**），使「父以别名再导出子元素 op」有唯一写法，同名消歧由此成立：

```json
"ask_validate": { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }
```

- **形态唯一**：文件部分与既有跨元素 `$ref` 同规则——逐字等于 `paths::ref_relative(本元素, 目标元素) + <目标叶段>.schema.json`（`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖）；fragment 固定 `#/properties/<op-id>` 且 `<op-id>` 过 `is_identifier`；**不收** `#/<op>`（根上无此键）与 `#/$defs/<名>`（那是类型）；`properties.<k>` 的本地 `$ref: "#/properties/..."` 判死（同「引用与命名规则」）。
- **落点封闭**：op 指针只在 `properties` 导出位接受；`$defs` 透传仍只认 `#/$defs/<名>`（`walk_refs` / `is_external_ref` 射程不动）；`$defs` 条目或值位出现 op 指针即 `ApiError`。
- **写闸拒构造器名别名**：`verify_shape` 的 op 指针分支对 `is_constructor(key)` SHALL 报 `ApiError`（**不是** `apiConstructorDeclared`），文案点名该别名与出路（「模块级 op 别名 MUST NOT 用构造器名；构造入口写 `$defs.<T>.x-constructor` / `x-static`；别名改叫 `ask_validate` 一类」）。不选静默跳过（过滤面一致跳过会造无见证、无类型别名、无签名检查的隐形导出）。目标 op 自身是构造器名不新增规则：子侧 `apiConstructorDeclared` 兜住（合法契约里子 op 名不可为构造器名）；类构造器在 `$defs.<C>.x-constructor`（不在 properties）⇒ `#/properties/<op>` 天然指不到。
- **`Contract` 投影**：`Contract` SHALL 增 `op_reexports: BTreeMap<String, OpReexport>`（`OpReexport { target_fqn: String, op: String }`）；`ContractOp` 增 `reexport: Option<OpReexport>`。`Contract::from_schema` 的 `properties.$ref` 分支：`#/$defs/` 前缀走原路；否则按 op 指针解出 `target_fqn`（本元素分层目录 + 相对前缀反查）与 `op` → 写 `op_reexports`、`public_surface[name] = ExportKind::Function`、`ops += ContractOp { id: <别名>, line: 0, signature: {}, reexport: Some(…) }`。链式 op reexport（A→B→C）只记一跳；空 `signature` 走 `contract::verify` 的 `scan_x_function` / `function_param_names` / `reference_names` 全空转、安全。
- **predicate 单点**：`is_op_reexport(property)` SHALL 只有一处实现，写闸（`verify_shape`）、`from_schema`、`naming`、`check`、`emit` 两渲染器与 `dto` 的 `interface_asset` MUST 共用，MUST NOT 各写一份局部判据。
- **伴生名与目标来源**：`api/naming.rs` `verify_companions` 的 declared 收集 MUST NOT 把 op reexport 键当已声明类型名（加 `&& !is_op_reexport(property)`）；`api/mod.rs` `module_refs` 的目标来源 SHALL 加 `op_reexports` 的 `target_fqn`（否则 emit 查表缺目标、无从写路径）。
- **生成物 · Rust**：op 段对 reexport op SHALL 出 `pub type <别名 PascalCase> = <目标 module_path>::<目标 op PascalCase>;`（`module.module_path` 查表缺席 → `// 透传自 …` 注释降级，不 panic）；签名见证 `const _: <别名 PascalCase> = super::<别名>;` 不变（`op_witness` 规则不变）。**同 element 场景（无子元素）** 退化为今天 `op_function_type` 的常规形态：`pub type AskValidate = fn(…) -> …;` + 见证。
- **生成物 · TS**：op 段对 reexport op SHALL 出 `export type { <目标 op PascalCase> as <别名 PascalCase> } from '<ts_specifier>';`（specifier 缺失 → `// 透传自 …` 注释降级）。
- **接口摘要**：`dto::interface_asset` 的 `ops` 收集 SHALL 从「带 `x-function`」扩到「∨ op reexport」（共享 predicate），使 `archi_detail` / 公共面可见该键。
- **构造器名禁区与过滤面一致**：reexport 别名进 `contract.ops` 后，`declared_ops`（不产 `pub type` / witness 的过滤）与 `apiMissing` / `apiUndeclared` / `companion_map` 的既有过滤面对构造器名的处置不因 reexport 改变（合法输入已由写闸挡在装载前）。

#### Scenario: 合法 op 指针进 Contract 与两语言生成物

- **WHEN** 父元素 schema 写 `"ask_validate": { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }`（父为 `Backend.Core.Orchestration`，子为 `Backend.Core.Orchestration.Ask`，目标 `validate` 在子 `public_surface` 且类别 Function）
- **THEN** 装载后 `op_reexports["ask_validate"] = { target_fqn: "Backend.Core.Orchestration.Ask", op: "validate" }`、`public_surface["ask_validate"] = Function`、`ContractOp.reexport = Some(…)` 且 `signature == {}`；`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;` 与 `const _: AskValidate = super::ask_validate;`；`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`

#### Scenario: fragment 与落点非法各报各的

- **WHEN** 分别写 `"$ref": "./Orchestration/Ask.schema.json#/validate"`、`"$ref": "./Orchestration/Ask.schema.json#/$defs/Validate"`、`"$ref": "./Orchestration/Ask.schema.json#/properties/not-an-ident"`，以及把同一合法 op 指针写进 `$defs.X` 条目与值位
- **THEN** 前者三者均 `ApiError` 且零落盘（文案点名 fragment 固定 `#/properties/<op>` 与 `is_identifier` 要求）；后两者 `ApiError`（op 指针只在 `properties` 导出位接受）

#### Scenario: 目标不是 Function 即 apiRefMissing

- **WHEN** op 指针指向的目标 `public_surface` 键是 Type 或 Class（或指向未导出的内部定义 / 名字缺席）
- **THEN** 判据面报一条 `apiRefMissing`（类别须 Function），文案点名目标元素与键；改为目标 op 后消失

#### Scenario: 同 element 场景退化与查表缺席降级

- **WHEN** 元素无子元素（不同 element 场景）而 schema 仍写 op reexport；另有 module_path / ts_specifier 查表缺席的 fixture
- **THEN** 无子元素场景生成 `pub type <F> = fn(…) -> …;` + 见证（常规形态）；查表缺席时渲染器只出 `// 透传自 …` 注释（不 panic、不产半截语句）

#### Scenario: 伴生名不把 op 键当类型名、ops 摘要含它

- **WHEN** 某元素同时声明合法类型 `AskValidate` 与 op reexport 别名 `ask_validate`；随后取 `dto::interface_asset`
- **THEN** `verify_companions` 不报冲突（op reexport 键不进 declared 类型名收集）；`interface.ops` 含 `ask_validate`（与 `x-function` 键同列）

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

- **WHEN** 仿既有夹具写 `#[path = "lib.i.rs"] mod api_gen;`（内有 `pub type IsIdentifier = fn(&str) -> bool;`）+ 根 `pub use api_gen::*;`
- **THEN** `IsIdentifier` 经 `declared_pub` 后提升为 `External`（`mark_declared_pub` 必调）；漏调的对照实现停在 `CrateOnly`

#### Scenario: BareFn 原文可见

- **WHEN** 以 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option<u8>` 为别名 RHS 抽取
- **THEN** 三者的 `Unknown` 原文依次为 `fn(&str) -> bool` / `fn()` / `fn(&str) -> Option`（`quote_like` 只认 Path / Reference / Tuple / Slice / BareFn，深一层实参不求值）

### Requirement: 错误通道 `throw`（函数级键）与 `outcome` 信封退役

`x-function` 内层 SHALL 新增函数级错误通道键 `throw`（值是**值位 schema**，与 `params` / `returns` / `async` 同级）：`{"x-function": {"params": […], "returns": {…}, "throw": {"type": "string"}}}`。错误面从此不进 `returns` 值位——`returns` 只答正常返回，`throw` 只答失败面。

- **`throw` 是值位根**：`visit_function_value_roots` SHALL 增第三根 `throw`（与 `params[].schema` / `returns` 同根进入 `visit_value` 校验；R1 模块 op / R2 `$defs` 成员 / R4 静态方法共用同一入口，改一处全覆盖）；`x-constructor` MUST NOT 带 `throw`（禁项归「类型的构造入口与静态方法」）；`throw` 是 `x-function` 内层键，MUST NOT 进值位允许集（不是协议键）。
- **`outcome` 协议键与 `ApiType::Outcome` 变体同批退役**：`api/common.json` 内容 SHALL 置 `{}`（文件、`parse_common` 与 `meta.common` 机制保留；`common_type` 保留，空表恒 `None`）；`protocol_value_keys()` 由规则表派生 ⇒ 归零（`outcome` 从此是值位表外键）。`ApiType` SHALL 删 `Outcome` 变体（11 → 10）；`schema_type` 删 `outcome` 分支；`rust.rs convert_type` 删 `"Result"` 分支（非返回位 `Result<…>` 落 `Named("Result")`）；`function_symbol_with` 的返回位 SHALL 拆分外层 `Result<A, B>` → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；`ts.rs convert_type` 的 `"Promise"` 分支改为直取 `generic_argument(reference, 0)`（`Promise<T>` → 内层 `T`；异步另由 `is_async` 记）。
- **取数器模型**：`ApiSymbol` SHALL 增 `throw: Option<ApiType>`（契约 `$defs.ApiSymbol` 同批加 `throw` 并进 `required`，写法 `{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}`）；`draft_function` 见 `symbol.throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂。
- **渲染**：两槽模板 SHALL 由渲染器**原生硬编码**（不经 `common.json`）——Rust `Result<T, E>`（E 由 `throw` 经 `value_type`），TS `{ ok: T } | { err: E }`；`T` 缺省 ⇒ Rust `Result<(), E>` / TS `{ ok: void } | { err: E }`。Rust 三处（`op_function_type` / `method_signature` / `function_pointer`）、TS 两处（`return_text` / `function_type` 改读 `throw`）共用同一读法；`throw` 不是 Rust 关键字（`paths.rs` 关键字表不含）。
- **归一签名**：`normalize_signature` / `signature_of` SHALL 读 `throw`，短形 `result<T, E>`（有 `throw` ⇒ `fn(params) -> result<T, E>`；无则原形）。
- **存量契约数据零 `outcome`**：存量 8 份 schema 的 90 处 `outcome` 信封已随迁移批按 `returns: {"outcome": X}` → `returns: X` + `"throw": <E schema>` 迁毕（成功值为空的 16 处写 `returns` 缺省、只留 `throw`；74 处 `x-common`「错误面」注记随迁去除）；存量 schema 全过写闸、`load_contracts` 与门禁恢复，生成物 25 份 `.i.rs` 同批重刷。MUST NOT 以 `ignore` 豁免写闸违例。

#### Scenario: throw 形状与两种语言产物

- **WHEN** 模块 op 写 `{"params": [{"name": "path", "schema": {"type": "string"}}], "returns": {"type": "integer"}, "throw": {"type": "string"}}` 并重生成
- **THEN** 写闸通过；`.i.rs` 该 op 的签名（含 `<F>` 别名与见证）出 `-> Result<i64, String>`；`.i.ts` 出 `{ ok: number } | { err: string }`；`throw` 值位内写 `allOf` 等非法形态即 `ApiError` 且 pointer 点名 `…x-function.throw`

#### Scenario: 空返回 + throw 两语言兜底

- **WHEN** 某 op 的 `x-function` 只有 `throw`（`returns` 缺省）
- **THEN** `.i.rs` 出 `Result<(), E>`；`.i.ts` 出 `{ ok: void } | { err: E }`

#### Scenario: outcome 退役与 common.json 置空

- **WHEN** `common.json` 置 `{}` 后，分别写值位 `{"x-common": {"note": "错误面"}, "outcome": {"type": "string"}}` 与 `{"x-common": {"note": "仅注记"}}`
- **THEN** 前者 `ApiError`（`outcome` 为表外键，文案点名 pointer 与出路）；后者通过；`protocol_value_keys()` 为零键；`meta.common` 为空表、`parse_common` 仍在

#### Scenario: 返回位拆分与 Promise 内层

- **WHEN** Rust 写 `pub fn run() -> Result<u32, String>` 与 `pub fn take(v: Result<u32, String>)`（非返回位）；TS 写 `async function load(): Promise<string>`
- **THEN** Rust `run`：`returns = Int`、`throw = Some(Str)`；`take` 的参数类型为 `Named("Result")`（不再产 Outcome）；TS `load`：`returns = Str`（`Promise<T>` → 内层 T）、`is_async = true`

#### Scenario: 构造器禁 throw

- **WHEN** 写 `x-constructor` 的 `x-function` 带 `"throw": {"type": "string"}`
- **THEN** `ApiError` 且文案点名 `throw` 与「构造没有错误通道」的出路

#### Scenario: 归一短形 result<T, E>

- **WHEN** 对带 `throw` 与不带 `throw` 的符号各取 `normalize_signature`（以及契约侧 `signature_of`）
- **THEN** 带 `throw` 出 `fn(params) -> result<T, E>`、不带 `throw` 出 `fn(params) -> T`；`render` 的 `Outcome` 臂零残留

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
| `crates/infra/archi/src/lib.rs` + `src/lib.i.rs` | 入口编排与生成物（落点迁移样本） | 入口行 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`（值 = 入口同级文件名，零 `../`）；生成物在入口同级、内容逐字不变；旧 `crates/infra/archi.i.rs` 已删（否则 `api:check` 的 `orphaned` 非空） |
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
| `crates/core/archi/src/lib.rs` | 入口编排 | 增 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`（spec「生成物落点与入口查找」既有规定、本变更补齐实现；与 `crates/infra/archi/src/lib.rs` 同款） |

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
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 改（两处成因句） | 契约面段：见证链已接（入口 `#[path] mod api_gen`）；类型段：`$defs` 为空的成因改为「属性层此前无归属 + 迁移是独立一轮」；MUST NOT 列导出名 |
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
