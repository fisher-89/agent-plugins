# desktop-archi-api Specification（delta: archi-assets-phase-responsibility）

## Purpose

三份分工的形态与写闸零改动；本 delta 只处理「判据面不再有『启用』这一层」与「`schemaMissing` 由后续变更改成本期兑现」两件事。

- **`api` 二值字段保留**（`declared` / `none`），其退役随 `archi-model-field-shrink`；`apiUnexpected` 仍在判据面（归 P1 的「自相矛盾」，见 `desktop-archi-api-check`）。
- **`api::enabled` 判据退役**：判据面与 `archi_api check` 都不再有「接口面是否启用」这一前置——全部 `path` 非空元素恒参与判据，冷启动态由 `schemaMissing` / `docMissing` 的读数表达。
- **`schemaMissing` 兑现**：基线把它明确推到「后续 change」，本变更就是那次 change；它的语义、边界与所属 `category` 归 `desktop-archi-api-check`「契约判据词汇封闭十一值与开放分类」。

## MODIFIED Requirements

### Requirement: 契约资产形态与唯一手写真相

模块资产 SHALL 按**三份分工**落位，每份只回答一个问题，MUST NOT 相互兼答：

| # | 资产 | 载体 | 结构 | 回答的问题 |
|---|---|---|---|---|
| ① | 文档 | `<archi_models_dir>/<分层目录…>/<叶段>.md` | **无结构**（段落自定） | 为什么这样切、有什么坑、什么不归它管 |
| ② | 接口 | `<archi_models_dir>/<分层目录…>/<叶段>.schema.json` | JSON Schema（强结构） | 这条边跨过去时接触面长什么样 |
| ③ | 拓扑 | `<archi_graph_model_dir>/NN-<域>.toml` | TOML（强结构，见 `repo-archi-model`） | 谁在谁的里面、谁依赖谁 |

`<archi_dir>` 经 `foundation::layout::archi_dir`、资产目录取既有 `foundation::layout::archi_models_dir`（MUST NOT 行内字面量、MUST NOT 新增第二个目录派生函数）。`<分层目录…>` SHALL 是元素 FQN 的**祖先链镜像**（取 FQN 段链去掉叶段后的逐段路径：`Backend.Infra.ArchiRuntime` → `Backend/Infra/`），**文件名 SHALL 只取叶段**（`ArchiRuntime.md` / `ArchiRuntime.schema.json`——祖先链已由目录承载，再写进文件名会让同一段前缀在路径里累计两次并顶到 Windows `MAX_PATH`），元素身份仍是 FQN（目录 + 叶段拼回），目录只是布局。

- **接口的唯一凭据是 `<叶段>.schema.json`，零 md 回落**：读面（装载 / 判据 / 生成物投影）SHALL 只从 schema 取接口事实，MUST NOT 解析 md 的 fenced json；schema 不在盘 ⇒ 该元素「接口未写」（`present = false`）；schema 在盘但装载校验失败 ⇒ `ApiError` **停摆**（与模型结构错同族，MUST NOT 产出半真报告）。**「接口未写」不再是零判据**（本变更）：`api = declared` 而 schema 不在盘 ⇒ 判据面报一条 `schemaMissing`（`warn`、`category = schema`，P4「声明有、资产无」）；**「留白」的正规形态仍是空 schema（`$defs {}` + `properties {}`）**，它与「还没写（文件缺）」严格可分——前者零判据、后者一条 `schemaMissing`。
- **文档无结构**：`<叶段>.md` MUST NOT 被任何解析器赋予段语义——零 `##` 段名白名单、零段数约束、零 fence 义务、零 H1 校验。`bootstrap` 的 doc 草稿给出 H1，但它不被任何闸校验。文档是**产品面**：架构页右栏「文档」段直接把路径交给 `FileViewerBlock` 渲染给用户读（人 + AI 共读），故它 MUST 可读、MUST 只留语义（职能 / 边界 / 不变量 / 承载理由 / 坑）。
- **名字清单的唯一持有者是 schema**：导出名 / 签名 / 类型形状的唯一持有者为 `properties` 与 `$defs` 的键。文档 MUST NOT 枚举导出名（含表格、列表、裸正文三种形态）——该纪律**只有 prompt 与知识文本承载，零机械闸**（闸随 md 解析器一起退役）。历史 `api-op` / `api-types` / `api-reexport` fence SHALL 被当作**普通文档内容**：读面零解析、`archi_api check` 零新增计数、MUST NOT 设 `legacyFenceFiles` 一类读数；其清理归专门一轮，MUST NOT 为「fence 是否残留」新增判据。
- **`api` 字段只表达资产②的存在意图，二值**：`declared`（承诺有接口）/ `none`（显式无接口面）。MUST NOT 新增第三值（如 `deferred`）。**本变更不动该字段**（其退役归 `archi-model-field-shrink`），但它的作用面收窄为「是否期望资产②」一条：
  - `api = none` 而 `<叶段>.schema.json` 在盘 ⇒ `apiUnexpected`（P1，自相矛盾）。
  - `api = none` 而 schema 缺 ⇒ **零** `schemaMissing`（无接口面期望）。
  - `api = declared` 而模型写了 `doc` ⇒ **不检查**（`doc` 字段零判据读者，见下）。
- **`doc` 字段保留但零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它（指不到盘不报、写了不报、`api = declared` 元素写了也不报）；保留是为了外部工作区写了 `doc` 不突然变成 `unknownField` 结构错。`api = none` 元素的入口文档仍可由它声明，`archi_module` 会照原样投影、画布「入口文档」段照旧渲染——那是呈现事实，不是判据。**文档债的判据是派生路径**（`docMissing` 只看 `<archi_models_dir>/<分层目录…>/<叶段>.md` 在不在盘），与 `doc` 字段无关。
- **接口面启用判据退役（本变更）**：`api::enabled` 删除——判据面 MUST NOT 有「接口面是否启用」这一层，全部 `path` 非空元素恒参与判据。三条后果必须说准：① 冷启动态（没有任何元素的 schema 在盘）不再是「零判据」，而是「每个 `api = declared` 元素各一条 `schemaMissing`」；② 散落文件（`models/notes.md`、反查不中任何元素的 `*.schema.json`）MUST NOT 构成任何启用证据——该概念已不存在；③ `archi_api check` 的出参不再有 `enabled` 字段（见 `desktop-archi-contract-panel`「检查命令契约」）。
- **不接入文档关联面**：资产 MUST NOT 成为任何「文档关联来源」（`explicit` / `adjacent` / `text` 三源已退役，MUST NOT 复活为第四种），MUST NOT 新增 `kind = api` 一类形态标记。正文抵达路径只有三条：`api.contractPath`（doc 路径）/ `api.schemaPath` / 通用 `read_file` 按路径自取；检索面只收路径串、零正文。
- **与模型分目录**：`<archi_models_dir>` SHALL 只容纳文档与接口两份资产；模型声明在 `<archi_graph_model_dir>`。两面的分离判据是**目录**（模型收面只扫 `graph/model/` 一级 + `.toml`），MUST NOT 引入目录级豁免清单。
- **不依赖语言概念**：资产形态、目录布局、索引中 MUST NOT 出现 `crate` / `Cargo.toml` / `Rust` 一类语言专有概念——语言特定部分只落取数器（`api/extract/**`）与渲染器（`api/emit/**`）。
- **`INDEX.toml` 的 form status 值域不动**：`declared` / `absent` 两词保留，`present`（`declared` 的判定）改判「schema 在盘」；命名债并入清理轮，MUST NOT 在本变更改值域（改值域会让 `INDEX.toml` 全条目 diff，破坏「生成物逐字节不变」的验收锚）。
- **统一目录（不跟代码走）**：契约 MUST NOT 落元素主目录。审计型问题（「这批改动动了哪些模块的契约」）只有统一目录能答（`git diff --stat <archi>/models/<分层目录…>/` 即列出），且无替代物；伴随型问题（「我改的这行契约同步了吗」）由门禁机械回答，不需要文件相邻。代价 SHALL 显式留痕：在 crate 里读代码时看不到契约，只能经画布 / `archi_module` / 门禁失败提示 / 全局搜索四条路之一。
- **派生前置（消费方约束）**：读 `schema.json` 的工具 SHALL 以 **draft 2020-12 校验器**配合 `strict: "log"` 或 `false`（`x-function` / `x-common` / `x-class` 是未知关键字，strict 模式必然报错），并 SHALL 先按 `$id` 逐个注册被引用 schema（跨文件 `$ref` 是结构性的，`schema.json` 不自包含）。

#### Scenario: 三份资产各答一个问题且同目录落位

- **WHEN** 审查 `Backend.Infra.ArchiRuntime` 的三份资产
- **THEN** `Backend/Infra/Backend.Infra.ArchiRuntime.md` 是散文（任意段名 / 段数均可）、`Backend/Infra/Backend.Infra.ArchiRuntime.schema.json` 是接口真相（`properties` / `$defs` 键即导出名）、`graph/model/*.toml` 只含元素与关系；MUST NOT 出现「md 内 fenced json 被当作接口真相」的读取路径

#### Scenario: 留白与缺失两分（本变更改写）

- **WHEN** 某 `api = declared` 元素的 schema 为 `{"$defs": {}, "properties": {}}`，另一同类元素无 schema 文件
- **THEN** 前者 `present = true` 且零判据（「已看过、无对外约定」：空清单是**已声明**的空）；后者 `present = false` 且恰一条 `schemaMissing`（`warn`）——两者 MUST NOT 被压成同一读数；`docMissing` 只判派生 md，与 schema 无关

#### Scenario: none 元素的两向

- **WHEN** 某 `api = none` 元素目录下存在 `<叶段>.schema.json`；另一 `api = none` 元素没有该文件
- **THEN** 前者判一条 `apiUnexpected`（P1、`error` 档）；后者零 `schemaMissing`（无接口面期望）

#### Scenario: 启用判据已不存在

- **WHEN** 在「没有任何元素 schema 在盘」的冷启动根上跑一次全量检查；随后给任一 `api = declared` 元素补一份合法 schema 后重跑
- **THEN** 前者的 `apiFindings` **非空**（每个 `api = declared` 元素一条 `schemaMissing`），MUST NOT 出现「接口面未启用 ⇒ 零判据」的旧形态；后者的 `schemaMissing` 条数减一，其余读数与 `status` / `passed` 语义不变；`archi_api check` 的出参无 `enabled` 键

#### Scenario: doc 字段零判据读者

- **WHEN** 某 `api = declared` 元素写了 `doc = "./README.md"`，同时其 schema 在盘；另一 `api = none` 元素的 `doc` 指向不存在的文件
- **THEN** 两者均零判据、零路径派生影响、零装载影响（`doc` 不被判据 / 派生 / 检索消费）；`archi_module` 仍原样投影该值

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/mod.rs` | 装配与投影 | `enabled` 删除；`findings` 输入不再分桶；`paths` / `render_all` / `index_entries` / `bootstrap` 的取数与判据逐字不变 |
| `crates/core/archi/src/lib.rs` | 再导出面 | 删 `enabled as api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind` 四条再导出；零新增导出 |
| `crates/core/archi/src/api/check.rs` | 判据面 | `schemaMissing` 由本变更兑现（语义与档位归 `desktop-archi-api-check`）；`apiUnexpected` 保留 |
| `crates/core/archi/src/api/schema.rs` / `emit/**` | 写闸与渲染 | 零改动（九道闸、渲染规则、`common.json` 逐字不变） |

### 模块增量：启用判据退役与 schemaMissing 兑现（archi-assets-phase-responsibility）

| 项 | 变化 | 描述 |
|---|---|---|
| `api::enabled` | 删除 | 判据面与 `archi_api check` 的启用前置消失；冷启动态改由 `schemaMissing` / `docMissing` 读数表达 |
| 基线「`schemaMissing` / `schemaInvalid` 两条判据不在本期」 | **取代** | `schemaMissing` 本期兑现（`schemaInvalid` 仍以 `ApiError` 停摆表达，不产 finding）；基线「以『停摆 / 跳过』表达」的口径仅对 `schemaInvalid` 继续成立 |
| `api` 字段与 `apiUnexpected` | 零改动 | 二值语义、留白违约判据、`doc` 字段零读者三条逐字保留；字段退役随 `archi-model-field-shrink` |
