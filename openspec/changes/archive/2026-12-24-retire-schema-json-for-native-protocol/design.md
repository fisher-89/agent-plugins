# 设计: retire-schema-json-for-native-protocol

> **输入**：`proposal.md`（问题 / 提案 / 11 个涉及模块 / 4 个禁止修改模块 / 风险 / AC-1…AC-11）、12 份能力 delta spec（`desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-model` / `desktop-archi-drift` / `desktop-archi-agent` / `desktop-archi-contract-panel` / `desktop-archi-canvas` / `desktop-archi-gate` / `desktop-ipc-type-bindings` / `desktop-agent-execution` / `desktop-phase-prompts` / `repo-archi-model`）与 `explore.md`（D1–D35 权威台账 + §10 实测速查）。
> **本相位落盘范围**：只产出本 `design.md` 与 `tasks.md`。**不写任何契约资产**（`.schema.json` / 模块文档 `.md` / `.i.*`）——proposal 明写「本相位不写 `.schema.json`」「`Archi.md` 不更新」；契约载体换原生协议文件（`.i.rs` / `.i.ts`）的规则本身在实现相位落地。**接口面处置**：11 个涉及模块中 10 组记「接口面留白 / 无可用契约」，`Desktop.GeneratedBindings` 记 `api = none`（显式无接口面）（盘上存量 `.schema.json` 是旧 schema 载体：本变更整件退役、停读停写；逐模块原因见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。**拓扑零改动**：元素 / 边 / `kind` / `desc` 零改动；模型声明除 **D-10 ①** 的登记定稿（`AgentRuntime→Core.Archi` 的 `apis` 删已退役 `ApiStatus`，**已在本相位以 `archi_relation` 落盘**）外逐字不动（AC-11 经 D-10 修订）。
> **回溯重做补记（本轮 dev-design 裁定 · D-10 … D-14）**：① 门禁实跑 `status = errors`（`ApiRelationMismatch` / `ApiUnfulfilled`）的冻结数据面处置见 **D-10**（登记定稿一名已落盘 + `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐归实现相位；修订 D-2 / D-9 / explore D-25 的「23 份 `.i.rs` 逐字不动」口径）；② 空 `path` 的装载期 / 漂移判据语义见 **D-11**（I4 落位判据前置 = `path` 非空 ⇒ `apiWithoutPath` 可达、死判据测试重录）；③ 三条可实现条款：**D-12**（AC-2 `protocol_addresses` / `addresses_of` 单点接线）、**D-13**（AC-10 不得复述 `format.rs` 头注释的判据与禁针）、**D-14**（`verify_protocol` 顶层自由 fn 命名闸）。
> **回溯重做补记（登记补正轮 · 设计自纠）**：① **变更清单补入**上一轮已落盘、且 `tasks.md`「实现相位补记」已记录的文案 / 断言随动文件——`Backend.Infra.AgentRuntime`：`crates/infra/agent/src/{compose.rs,compose_test.rs,lib.rs,sdk/runner.rs,sdk/protect/reason.rs,sdk/protect/reason_test.rs}`；`Backend.Shell`：`packages/desktop/src-tauri/src/commands/{change_flow,exec,env}/mod.rs` 与 `packages/desktop/src-tauri/src/lib_test.rs`；`Desktop.Views.Architecture`：`packages/desktop/src/views/architecture/lib/surface-usage.ts`；`Backend.Core.Orchestration.Port`：`crates/core/orchestration/src/port_test.rs`——**均只改 doc 注释 / 既有断言，零形状与零行为改动**（按此口径登记）；② `resolve.rs` / `search.rs` / `relation.rs` 的**行为改动**（三资产面换协议面 / doc 检索第二条固定规则换协议文件 / 删契约投影分支）落成 `tasks.md` 阶段 5 的正式实现任务（原仅在「设计定稿补登」一句带过）；③ **Q-2 对齐**：用户已批准 `Desktop.Views.Changes` 的最小夹具例外（`tasks.md`「实现相位补记（回溯重做）」已记「用户批准的最小夹具例外」），本稿 Q-2 / 对齐说明 / `### 禁止修改文件` 同批改记「已批」（该文件仍不入变更清单）。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 11 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 读数，无重分组）：`Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`）/ `Backend.Infra.ArchiRuntime`（`./packages/desktop/src-tauri/crates/infra/archi/`）/ `Backend.Infra.AgentRuntime`（`./packages/desktop/src-tauri/crates/infra/agent/`）/ `Backend.Shell`（`./packages/desktop/src-tauri/src/`）/ `Desktop.Views.Architecture`（`./packages/desktop/src/views/architecture/`）/ `Desktop.GeneratedBindings`（`./packages/desktop/src/types/generated/`）/ `Backend.Core.Workflow`（`./packages/desktop/src-tauri/crates/core/workflow/`）/ `Desktop`（`./packages/desktop/src/`）/ `Backend.Core.Orchestration.Port`（`port.rs` + `port_test.rs`）/ `Backend.Core.Orchestration.Steps`（`steps.rs` + `steps_test.rs`）/ `Backend.Core.Orchestration.Run`（`./packages/desktop/src-tauri/crates/core/orchestration/src/run/`）。逐组见下清单。 |
| 8 组有源码改动 / 3 组「沿用」 | 沿用三组中：`Port` / `Steps` / `Run` 各有文案级随动（doc / 未装配提示 / `run/walker.rs` 的步 doc 与反馈文案），**形状逐字不变**——与 proposal 的「沿用：形状不变」一致，来源是 **D-1**（`ApiGenerate` 步改指 `archi_api_format`）。 |
| `### 禁止修改模块` 4 组 | 按 `archi_detail` 覆盖翻成文件（见 `### 禁止修改文件`）：`Backend.Core.Foundation`（13 文件）/ `Desktop.Views.Changes`（68 文件）/ `Desktop.Views.Changes.Flow`（30 文件）/ `Backend.Core.Config`（5 文件）。均不进变更清单。**Q-2 已获用户批准**：`Desktop.Views.Changes` 的 `change-detail-view.test.tsx:162` 夹具做最小夹具例外（只改 `api` 两字段 / 删 `categories` / `api: 'declared'` 换 `null`，不改任何断言）——已落盘，登记在 `### 禁止修改文件` 与 Q-2（**不入变更清单**）；其余 67 文件零改动。 |
| 模型声明（`.dev-team/architecture/graph/model/*.toml`） | **除 D-10 ① 的登记定稿外逐字不动**（AC-11 经 D-10 修订）：`03-backend-infra.toml` 的 `Backend.Infra.AgentRuntime → Backend.Core.Archi` 的 `apis` 删已退役名 `ApiStatus`（**本相位已以 `archi_relation` 落盘**，diff 恰一行）；零新元素 / 零新边 / 零 `kind` / 零 `api` 补写不变（D12 / D26）。起点 `archi_check`：`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；存量读数 `apiEntryMissing 30` / `apiUndeclared 3` / `docMissing 23` / `schemaMissing 21` / `apiWithoutPath 6` / `undeclaredDependency 28` / `suppressed` 非空（条数由 `archi_check` 起点实测为准，本设计不冻结）。**落位后预期**：`ApiRelationMismatch`（AgentRuntime→Core.Archi 的 `ApiStatus`）与 `ApiUnfulfilled`（Shell `src/lib.i.rs` 的 `archi_api_generate`）两条 error 归零 ⇒ 回到 `status = warnings` / `passed = true`（D-10）。 |
| 契约资产（本相位） | **本相位零改动**（⇒ 接口面留白 / 无可用契约）：`.dev-team/architecture/models/**/<叶段>.md` 不动（D33，`docMissing` 照旧）；35 份 `.schema.json` 不删不写（D26，过渡期死文件）；不写新 `.schema.json`（proposal 明写「本相位不写契约资产」）；`lib.i.rs` 不动（新协议形态与 2 份已接线的最小修复属实现相位，见 C14 / Q-4；`Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐亦属实现相位，见 D-10 ②）。逐模块见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`。 |
| 接口面状态（留白 / 缺失 / `api = none` 三分） | **11 个涉及模块的接口面处置：10 组 =「接口面留白 / 无可用契约」，`Desktop.GeneratedBindings` = `api = none`（显式无接口面）**（逐模块原因见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）：`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Backend.Core.Workflow` / `Orchestration.{Port,Steps,Run}` 的存量 `.schema.json` 在盘且非空（`Archi` 11 op / 166 类型、`Shell` 74 op / 28 类型、`AgentRuntime` 9 op / 10 类型、`Workflow` 9 op / 77 类型、`ArchiRuntime` 1 op / 2 类型、`Port` 0 op / 34 类型、`Steps` 3 op / 1 类型、`Run` 2 op / 2 类型），但均为**旧 schema 载体**（本变更整件退役、停读停写、留盘死文件，D26；旧 op / 类型描述变更前旧接口，与 `design.md` 新增 / 修改条目双向不一致属预期），且本相位**零契约资产落盘**（不写 `.schema.json`；接口载体换原生协议文件，属实现相位源码面）⇒ **接口面留白 / 无可用契约**；`Desktop.Views.Architecture`：**接口面留白 / 无可用契约**（留白 schema 在盘 0 op / 0 类型，维持留白）；`Desktop.GeneratedBindings`：`api = none`（显式无接口面）；`Desktop`：**接口面留白 / 无可用契约**（`Desktop.schema.json` 不在盘；`api` 缺省且无 `entry` ⇒ 派生不出协议地址 ⇒ 静默，D24）。 |
| 生成物与写盘 | 协议文件是手写真相、**无生成物**；`archi_api_generate` 退役、`archi_api_format` 接位（D15）；写盘单点仍在 `crates/infra/archi/src/api_artifacts.rs::write_artifacts`。 |
| 数据面 | 零改动（D26）：35 份 `.schema.json` 不删；不补 30 条 `api = "none"`；不重写 25 份既有 `.i.rs`（除已接线 2 份按编译需要的最小修复，见 C14；与 **D-10 ②** 的 `Backend.Shell` `src/lib.i.rs` 两行 op 名对齐）；不新增 `#[path]` 接线（D25）；不首次刷头注释块（`unformatted` 对本仓非空属预期，见 Q-5）。**裁决例外恰三条（均最小、均已定名）**：① 用户裁决的 **D-9** 过渡期 ignore（`element = "Backend.Core.Archi"` / `checks = ["apiMissing"]`，`config.json` 的 `ignore` 末尾一条）；② **D-10 ①** 模型登记定稿一条（`AgentRuntime→Core.Archi` 的 `apis` 删 `ApiStatus`，**本相位已落盘**）；③ **D-10 ②** 未接线协议 `src/lib.i.rs` 两行 op 名对齐（`ArchiApiGenerate` → `ArchiApiFormat` / `super::archi_api_generate` → `super::archi_api_format`，实现相位落盘）。其余数据面零改动。 |
| 版本纪律 | `packages/desktop/package.json` `version` patch +1（实现相位）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` crate 版本行 MUST NOT 随动。 |

### 契约资产与接口面处置（接口面留白 / 无可用契约）

**结论**：本相位零契约资产落盘（proposal「本相位不写契约资产」；D26 / AC-11），11 个涉及模块的接口面**10 组记「接口面留白 / 无可用契约」、`Desktop.GeneratedBindings` 记 `api = none`（显式无接口面）**。盘上存量 `.schema.json` 即便非空也不构成可用契约——它们是**旧 schema 载体**：本变更 D1 整件退役（停读停写、留盘死文件；`apiUnexpected` 的新判据是「`api = "none"` 而 **i 文件**在盘」，存量 schema 在盘零命中，D26），其 op / 具名类型描述的是变更前的旧接口，与 `design.md`「公共函数 / API」「类型定义」两表的新增 / 修改条目**双向不一致属预期**（design 新增 / 修改条目在旧 schema 无对应 op / 具名类型；design 标删除 / 改名的旧条目在旧 schema 仍在盘），MUST NOT 以旧 schema 为契约真值，也不得为本变更改旧 `.schema.json`（「对齐名字 / 签名 / 类型」与 D1 载体退役互斥）。

**原因（逐条）**：

1. **载体退役**：`.schema.json` 自本变更起停读停写（D1 / D26），不再持有接口权威；本变更的接口载体 = 原生协议文件（`.i.rs` / `.i.ts`，地址由 TOML `api` 三态 / `entry` 派生给出）；协议文件是**实现相位源码面**（已接线 2 份 `lib.i.rs` 按 D-2 最小修复，见 `tasks.md` 阶段 8；其余 22 份逐字不动 + `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐，D-10 ② / D-25 经 D-10 修订）——规划相位（本相位）不写任何 `.i.*`。
2. **本相位不写 `.schema.json`**：proposal `### 涉及模块` 11 组逐组注明「本相位不写 `.schema.json`」，风险节明写「`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` 的 `.schema.json` 留在实现相位重落（本相位不写契约资产，接口面留白 / 无可用契约）」；本相位只产出 `design.md` / `tasks.md`。
3. **模型声明**（AC-11 经 D-10 修订）：除 **D-10 ①** 的 `relation.apis` 一名登记定稿（`AgentRuntime→Core.Archi` 删 `ApiStatus`，**本相位已落盘**）外逐字不动（零新元素 / 零新边 / 零 `kind` / 零 `api` 补写），`api` 字段不补、`entry` 不补。
4. **对外面唯一取数在 `design.md`**：「公共函数 / API」「类型定义」两表的条目即本变更对外面的权威陈述（配合 12 份 delta spec 与修改 / 新增文件表）；`test-design` 的契约一致性核对（T14）对全部条目按本条**降级为「接口面留白 / 无可用契约」**并在 `## 不可测试项` 登记缺口；存量旧 schema 的 op / `$defs` 是**旧载体现状**（已退役、描述变更前的旧接口），不得作为本变更新增 / 修改条目的契约对应物（若 test-design 仍逐条登记引擎 `assets.interface` 读数的现状面，须标明「旧载体（停读停写）」，不作新增 / 修改条目的契约证据）。

**逐模块（`archi_detail` 实测存量读数；`archi_detail` 的 `assets.interface` 是旧 schema 载体现状）**：

| 模块 FQN | 存量 `.schema.json`（旧载体，停读停写） | 接口面处置 | 原因 |
|---|---|---|---|
| `Backend.Core.Archi` | 在盘 197 599 B：11 op / 166 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；接口载体换 `crates/core/archi/src/lib.i.rs`（实现相位源码面，D-2） |
| `Backend.Infra.ArchiRuntime` | 在盘 2 510 B：1 op / 2 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；接口载体换 `lib.i.rs`（实现相位源码面） |
| `Backend.Infra.AgentRuntime` | 在盘 17 654 B：9 op / 10 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；无出线 DTO 键变化（工具描述面随动） |
| `Backend.Shell` | 在盘 101 736 B：74 op / 28 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；命令面出线 DTO 以 `design.md`「类型定义」+ 实现相位 `bindings:export` 再生为真值 |
| `Backend.Core.Workflow` | 在盘 85 489 B：9 op / 77 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；无出线 DTO 键变化（提示词文本面随动） |
| `Backend.Core.Orchestration.Port` | 在盘 38 399 B：0 op / 34 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；形状逐字不变（仅 doc 文案） |
| `Backend.Core.Orchestration.Steps` | 在盘 2 450 B：3 op / 1 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；形状逐字不变（仅未装配文案换口） |
| `Backend.Core.Orchestration.Run` | 在盘 5 169 B：2 op / 2 具名类型 | **接口面留白 / 无可用契约** | 旧载体退役；本相位不写 `.schema.json`；仅 `run/walker.rs` 文案随 D-1 换口，形状逐字不变 |
| `Desktop.Views.Architecture` | 在盘 436 B：留白（0 op / 0 类型） | **接口面留白 / 无可用契约** | schema 本身留白（存量）；本相位维持留白，不写 schema |
| `Desktop.GeneratedBindings` | 不在盘（`api = none`，`entry = "none"`） | 无接口面（`api = none` 显式；非留白非缺失） | 显式无接口面；不写 schema |
| `Desktop` | 不在盘（`assets.interface.present = false`） | **接口面留白 / 无可用契约** | 缺失 + `api` 缺省且无 `entry` ⇒ 派生不出协议地址 ⇒ 静默（D24） |

> 存量 `.schema.json` 的 op / 类型计数仅为旧载体现状记录（`archi_detail` 读数），不得作为本变更新增 / 修改条目的契约对应物；本变更的对外面取数面 = 本 `design.md`「公共函数 / API」「类型定义」+ 新增 / 修改文件表 + 12 份 delta spec。

### 决策留痕（本相位裁定）

| # | 议题 | 裁定 |
|---|---|---|
| **D-1** | proposal 风险「`ApiGenerate` 步与 `ArtifactGenerateRunner` 的处置未在 explore 裁定」 | **改指 `archi_api_format`**（不整步退役）：`StepNode::ApiGenerate` / `ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 名字与形状逐字不变（`written` / `unchanged` / `diagnostics` / `fault` 四字段语义不变，正好对上 `ArchiApiWriteOutcome` 两列）；`LocalArtifactGenerate::run` 改调 `archi::api::format::plans` + `api_artifacts::write_artifacts`（`workspace_render` 退役面）；步注释与两处文案换「协议格式整理」口径（`port.rs` / `steps.rs` doc + `steps.rs` 未装配文案 + `workflow/state.rs` / `phase_table.rs` 注释 + `run/walker.rs` 的步 doc 与 `fix_prompt` 文案）。理由：dev-design / code-analyze 两个相位在 evaluator 前「机械刷新产物」的位置与反馈边语义在原生协议下仍成立（刷新头注释块 = 幂等、零产出成功、失败可自修走反馈边）；退役该步要删 Port 变体与 run 词表，破坏 `Orchestration.{Port,Steps,Run}` 的「形状不变」与三项能力 spec 的边界。**缺口**：`desktop-change-orchestration` 与 `desktop-workflow-write-face` 的 delta 未在本 change 的 `specs/` 中，见 **Q-1**。 |
| **D-2** | 已接线 2 份 `.i.rs` 的最小修复形态（D25） | 按 **A 形态**重写 op 段：`pub trait Ops`（Rust 方法含 `-> impl Future<Output = T> + Send` 的 async 声明）+ `impl Ops for ()` 见证（转发 `super::…`）；类型段保留 `pub struct/enum/type`、删退役符号（如 `ApiStatus` / `BootstrapDrafts` / `ArtifactDiff` / `Contract` / `EmitTarget` 等，以 `cargo check` 与判据读数为准）并与本变更后的 DTO 形状对齐；`#[path = "lib.i.rs"] mod api_gen;` 接线逐字不动。标准 = `cargo check -p archi` / `-p archi-runtime` 干净 + 两元素 `protocolUnlinked` 零条（S1 接线 + S2 见证齐备）。其余 23 份 `.i.rs` 逐字不动（D25）——**经 D-10 修订为「22 份逐字不动 + `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐（D-10 ②）」**。 |
| **D-3** | `common.json` 随渲染器退役后 `ApiMeta.commonDigest` 的来源 | `api::meta()` 仍单点；`commonDigest` 改取 `api/format.rs` 的两段头注释常量（含 `RULES` 规则标识）的 `sha256`；`parse_common` 与 `api/common.json` 一并退役（`CommonRule` / `ApiMeta.common` / `schema_uri` 随 schema 面清理）。`ArchiApiMeta.commonDigest` 字段保留（`sha256:<hex>`，出线截前 12 位由前端做）；`api/mod_test.rs` 的摘要断言按重测重录。若用户要求保留 `common.json` 原样作摘要源，见 **Q-3**。 |
| **D-4** | `api/render.rs` / `api/diff.rs` 的归属 | 整件退役（`api/render.rs` + `render_test.rs`；`api/diff.rs` + `diff_test.rs`）：`ArtifactDiff` 三列语义（`mismatched` / `missing`）已离场，`unformatted` / `orphaned` 两列的盘上遍历与差集并入 `api/format.rs::artifact_check`（`generated_files_on_disk` 的遍历纪律——`walk_source_files` + `is_generated_file_name` + `display`——随迁，MUST NOT 第二份）。`api/mod.rs::artifact_check` 删除（职责迁 `format.rs`）。 |
| **D-5** | `paths::schema_fqn`（路径 → FQN 反推） | **不设 1:1 继承**：协议地址随入口落在源目录，路径不再唯一反推 FQN；`.i` 归属改走 `OwnerIndex` 的**协议地址索引**（地址 → 元素，双射，AC/ spec 口径）。`schema_path` / `schema_rel` → `api_path(root, element)` / `api_rel(element)`（入参由 `fqn` 换 `&ArchiElement`——派生必须读 `api` / `entry` / `kind`）。 |
| **D-6** | `protocolUnlinked` 的 S1 在「未接线」元素上的读数 | 照 proposal 预期报：23 个未接线、有协议地址的元素各 1 条 S1（warn）；2 个已接线元素（D-2 修好后）零条；warn 不进 `passed`。 |
| **D-7** | 本相位架构写面 | 只登记预测、零落盘：不调 `archi_element` / `archi_relation`、不写 `.schema.json` / `.md` / `.i.*`、不生成新协议文件（`archi_contract(action = "generate")` 在实现相位随工具一起退役，本相位不调用）。**经 D-10 修订**：本相位恰落一笔登记定稿——`archi_relation` 更新 `Backend.Infra.AgentRuntime → Backend.Core.Archi` 的 `apis`（删 `ApiStatus`）；其余零落盘不变。 |
| **D-8** | **C3 定稿** · 已接线元素的协议类型声明在两集合对账中的归属（AC-5「读数稳定」的裁定） | **并入实现导出集**——只在**装配面**（C5 / C7 的 `api/mod.rs::load_contracts`）按 `wired` 事实并入，**抽取面**（`api/extract`）的「实现导出集排除协议文件」纪律不变：已接线元素（S1 接线事实为真：Rust 入口有 `#[path = "….i.rs"] mod api_gen;` / TS 入口有 `import type * as apiGen`）把协议声明集里的**非 `Function`** 符号（`pub struct/enum/type` / `export interface/type` / `export declare class`）随实现导出集一并计入——已接线元素把协议编进 crate 并在入口 `pub use api_gen::*;`（协议里的类型声明就是该元素的类型真身，实现文件不重复声明同名类型）；不并入则两份已接线元素的 153 + 2 份协议类型（`core/archi` 153 + `infra/archi` 2）全量 `apiUnfulfilled`，与 AC-5「`apiUnfulfilled` / `apiUndeclared` 对已接 2 份读数稳定」相悖。**协议自己的 `pub trait Ops` 方法 / 见证 / 常量 MUST NOT 并入**（否则协议自证）；未接线元素按原口径（导出集与声明集各算各的；23 个未接线元素仍只报 S1 `protocolUnlinked`）。 |
| **D-9** | `.dev-team/architecture/config.json` 的过渡期豁免（用户裁决） | 在 `ignore` 末尾追加**唯一**一条单元素锚点过渡期债务：`element = "Backend.Core.Archi"`、`checks = ["apiMissing"]`、附 reason（旧 `Backend/Core/Archi.schema.json` 是停读停写的死文件、仍声明 10 个已退役类型，旧桌面端二进制读它得一条 error 档「声明有、实现无」；新判据不读 `.schema.json`，该元素协议 `crates/core/archi/src/lib.i.rs` 在盘 ⇒ 新 `apiMissing` 本就不会对它产生；回收条件 = 旧 schema 清成留白，或带本变更的桌面端二进制上线后回收本条）。其余数据面仍零改动（D26）——**经 D-10 修订**：除两条最小例外（模型 `AgentRuntime→Core.Archi` 的 `apis` 一名 + `src/lib.i.rs` 两行）外，35 份 `.schema.json` / 其余模型字段 / 其余契约资产不动，`config.json` 其余条目零改动；**本条 ignore 条目本身不变**。`drift/config_test.rs` 的「本仓看护配置」断言同批改判「锚点恰一种形态（成对 `from` + `to` 或单元素 `element`）＋单元素锚点条目恰一条（本条）」。 |
| **D-10** | 门禁实跑 `status = errors`（`ApiRelationMismatch` / `ApiUnfulfilled`）与 tasks「`status = warnings` / `passed = true`」的冲突——冻结数据面处置 | 两条 error 都是**本变更自己造成的登记 / 协议失配**，按「真值来自代码与磁盘事实」逐条最小对齐，**不加新 ignore、不扩 D-9**：① **登记定稿**——`Backend.Infra.AgentRuntime → Backend.Core.Archi` 的 `apis` 删 `ApiStatus`（本变更退役该类型；`relation.apis` 是登记簿不是拓扑，经 `archi_relation` 落盘；**本相位已写**：`03-backend-infra.toml` 一行一名，`types` 四项 / `desc` / 方向逐字不动），该条 `apiRelationMismatch` 复归零；② **未接线协议两行对齐**（实现相位）——`packages/desktop/src-tauri/src/lib.i.rs` 的旧 op `ArchiApiGenerate` 就地对齐命令改名：第 350 行 `pub type ArchiApiGenerate = fn(&str) -> Result<serde_json::Value, String>;` → `pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;`、第 426 行 `const _: ArchiApiGenerate = super::archi_api_generate;` → `const _: ArchiApiFormat = super::archi_api_format;`（类型面其余逐字不动；未接线、不进编译；其余 22 份 `.i.rs` 逐字不动）——协议声明集的 `archi_api_generate` 消失 ⇒ `apiUnfulfilled`（P3 有代码 `error`）归零；`archi_api_format` / `app_environment` 未入旧协议只涉 `apiUndeclared`（只报非 Function ⇒ 零 finding）。**边界**：AC-11 的「拓扑零改动」（元素 / 边 / `kind` / `desc` / `summary` / `metadata` / `api` 字段）不变；不改其余 relation 名；不改其余 22 份 `.i.rs`；不加新 ignore 条目；35 份 `.schema.json` 仍零改动（D26）。修订 explore **D-25** 的「其余 23 份 `.i.rs` 逐字不动」为「22 份逐字不动 + `src/lib.i.rs` 两行」，并同步更新 D-2 / D-9 的数据面措辞。落盘后门禁预期回到 `status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 空）。 |
| **D-11** | AC-9 的 `apiWithoutPath` 换锚（有协议地址 ∧ `path` 空）与模型 I4（`entry`/`api` ∈ `path`，空 `path` 即 `OutsidePath` 停摆）矛盾 ⇒ 判据不可达、已写成死判据测试 | **I4 落位判据的前置条件 = `path` 非空**（`graph.rs::outside_path()` 的 `entry` / `api` 两支加 `!element.path.is_empty()` 前置；`path` 自身越界（空串条 / 非同根）判据照旧）：`path` 非空时才存在「声明在覆盖范围内」的矛盾可判（停摆）；`path` 空时元素不持有任何范围 ⇒ **能算出唯一答案（元素无归属）** ⇒ 按既有分级尺子归 **warn**——`noPath`（按 kind 分档，`composite` 豁免）与 **`apiWithoutPath`**（有协议地址 ∧ `path` 空，对所有 kind 一致，occurrence = 协议地址 + `line = 0`）。由此 `apiWithoutPath` **可达**（`desktop-archi-drift` spec 的四条 Scenario 本就按「模型装载成功 + `passed = true`」写）；「装载期停摆 + 零 `apiWithoutPath`」那条死判据测试须重录为可达断言。判据面不变：`api::check` 仍只对 `path` 非空元素求值（`path` 空元素零 `apiFindings`，`apiMissing` / `apiEntryMissing` 不产生）。本仓 6 个空 `path` composite 全无 `entry` 值 / `api` 值（三 `entry = "none"`、三未声明）⇒ `apiWithoutPath` 零条。**缺口**：`desktop-archi-model` delta 的 I4 句（「违反即停摆」）需补「`path` 非空」前置句，见 Q-7。 |
| **D-12** | AC-2「两闸与 `archi_api_format` 共用 `protocol_addresses(root)` 单点（源码内零第二份遍历）」未落地（`load_contracts` 自己遍历 elements 求 `api_rel`；两闸读 `input.protocols`） | 拆纯核心：`api/format.rs` 新增 `pub(crate) fn addresses_of(root: &Path, elements: &[ArchiElement]) -> Vec<ProtocolAddress>`（现 `protocol_addresses` 的循环体，排序 / 去重不变）；`protocol_addresses(root)` = `elements_of(root)?` + `addresses_of`（公开签名与行为不变，坏模型仍 `ApiError::Element`）。`api/mod.rs::load_contracts` 的协议装载改由 `format::addresses_of(root, elements)` 的 `fqn → ProtocolAddress` 表驱动：只对**在表内且文件在盘**的元素读协议文件（`protocols` / `protocol_rel` 只来自该表）；`load_contracts` 不再调 `paths::api_rel`；`elements.is_empty()`（模型结构错停摆）⇒ 表空 ⇒ 零装载（`drift::check` 结构错仍出报告的行为不变）。两闸射程因此**由构造恒等**收录集（`input.protocols` = 收录集 ∩ 在盘），`plans` / `artifact_check` 同源。展示面例外不收窄：`api_ref` / `api_ref_of`、`drift` 的 occurrence、`search` / `resolve` 仍可调 `paths::api_rel`（单元素投影，不是「遍历求地址」）。合成 elements 的既有 `load_contracts` 夹具因 `addresses_of` 纯函数零读模型而照常成立。 |
| **D-13** | AC-10「实现侧须知只出现在 `api/format.rs` 头注释常量与 i 文件头注释（MUST NOT 在知识里抄第二份）」的判据不可执行（知识「协议写法」节现复述头注释的接线 / 见证 / lint 陷阱 / 跨元素纪律句） | 定「复述」的可实现判据：**句干面禁、名字面留**——`archi-knowledge.md` 只保留**作者须知**（协议文件本体：`pub trait Ops` 的 op 判据、RPITIT async 写法、`impl Ops for ()` / `#[path] mod api_gen` / `satisfies typeof apiGen.<名>` / `public` / `Promise<T>` 的**命名**、命名规则、T1–T9 踩坑、格式句），**MUST NOT** 出现头注释常量的实现侧须知句干与专有词：`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196`、`super::…` 转发句、「MUST NOT use 实现文件」/「MUST NOT import 实现文件」句、「relation 的 `apis ∪ types`」列名句、接线安装句（含 `pub mod api_gen;` / `import type * as apiGen from` 的写法句）、`const _: T = x`。允许一句指路（「实现侧接线 / 见证 / 跨元素纪律见协议文件头注释，`archi_contract(action = "format")` 刷」）。机械测点（测试相位）：上述禁针在知识全文零命中 + AC-10 点名约定名逐名在场 + 体量四数按删句后实测**重新重冻**（MUST NOT 抬锚）。 |
| **D-14** | AC-1「有 `fn` 声明必有 `pub trait Ops`」的 `verify_protocol` 命名闸不可实现 / 有洞（`verify_rust` 只在 `!has_ops_trait` 时报自由 `fn`；有 `pub trait Ops` 时顶层自由 `fn` 被放行；顶层无体 `fn f();` 在 Rust 语法非法、`syn::ItemFn` 必带函数体 ⇒ 归 `ApiError::Syntax`） | 收紧为**顶层自由 fn 一律拒**：`verify_rust` 对任何顶层 `syn::Item::Fn`（无论有无函数体、是否 `pub`、是否已有 `pub trait Ops`）一律 `ApiError::Contract`（`message` 点名行号 + 名字 + 出路「协议文件只声明不实现：op 写进 `pub trait Ops`；见证写 `impl Ops for ()`」）；删掉 `has_ops_trait` 作为自由 fn 放行条件；顶层无体 `fn f();` 由既有 parser 先判 `ApiError::Syntax`（syn `ItemFn` 必带函数体）——两条路径均 Err、零落盘。`impl Ops for ()` 的方法带体不受影响（`syn::Item::Impl` 下的 `ImplItem`，不是顶层 `Item::Fn`）。其余判据（trait 名 `Ops` / 非 `pub` trait / PascalCase / snake_case / 重名 / TS 规则）不变。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 协议形态与原生约束 | C5（`verify_protocol` 语法 + 命名，负向逐条 `Err` 零落盘）、**D-14**（顶层自由 fn 一律 `Contract`；无体 `fn f();` 归 `Syntax`）、C14（已接线 2 份 A 形态见证）、C10（写闸射程 + 回执）、C11（prompt / 知识教三条约定 + TS 写法） |
| AC-2 红线可机械判 | C6（`protocolForeignDep` / `protocolUndeclaredDep`，pair 面 error，射程 = 收录集）、C4（`format::protocol_addresses` / 纯核心 `addresses_of` 单点，与 `archi_api_format` 共用）、**D-12**（`load_contracts` 经 `addresses_of` 表驱动，两闸射程由构造恒等收录集）、C3（scan 读 `.i.*` → 依赖事实）、C10（写闸不判跨文件） |
| AC-3 `api` 三态与越界 / 重复 | C1（`parse/toml.rs` 三态 + `graph.rs::outside_path` 三字段 + `duplicatePath` 第三对象 + 写面 warnings）、C2（默认地址派生）、C7（`ArchiElement.api: Option<String>`） |
| AC-4 判据词表 12 值 | C6（`ALL: [Self; 12]` / `category_of` 八组 / `FixScope::Api` / `api_fix_scope` 12 行 / `protocolUnlinked` warn） |
| AC-5 双集合抽取 | C3（scan 读 `.i.*`；实现导出集排除协议；协议声明集只读协议；同构 `ApiSymbol`；**已接线元素协议类型声明并入实现导出集**，D-8）、C5（`load_contracts` 装配面按 `wired` 事实并入非 `Function` 符号）、C14（`#[path] mod api_gen` 不再自证） |
| AC-6 `archi_api_format` 与对账 | C4（`plans` / `format_source` / R0 幂等 / 缺盘不造 / `artifact_check`）、C8（`write_artifacts` 输入换面）、C9（IPC）、C10（agent 工具 + 描述五句）、C13（`ArchiApiCheck` 三键） |
| AC-7 写闸与轮末检查 | C5（`verify_protocol` 单点）、C10（`tools.rs` 写闸：射程文件名判据、单文件、回执「协议已校验」）、C9 / C10（跨文件与对账留 `archi_check` / `archi_api_check`） |
| AC-8 DTO / UI 换面 | C7（DTO）、C13（绑定再生 + 清单守卫）、C12（接口页：`interface-detail.ts` 删、`interface-snippet.ts` 改 native、抽屉两页签） |
| AC-9 漂移 / 门禁 / 提示词 | C6（`apiWithoutPath` 换锚 / `checks` 22 / `CheckError::Syntax`）、**D-11**（`apiWithoutPath` 可达：I4 落位判据前置 = `path` 非空；死判据测试重录）、C8（`runner.rs` `FIX_HINT` scope 名）、C11（prompt 契约纪律句）、无归属（`repo-archi-model` 为 spec 口径，归档合并承接） |
| AC-10 知识分家与体量 | C10（`archi-knowledge.md` 新增协议写法节 + `archi_knowledge_test.rs` 体量重冻）、C4（头注释常量单点；知识不抄第二份）、**D-13**（可实现判据：句干面禁针 / 名字面留存；重删后体量再重冻） |
| AC-11 数据面零改动与版本纪律 | 对齐说明「数据面」「版本纪律」；无归属（`packages/desktop/package.json`；`.dev-team/architecture/config.json` 例外见 D-9 / Q-6；**D-10** 两条最小例外：模型登记定稿一名已落盘 + `src/lib.i.rs` 两行归实现相位）；`tasks.md` 阶段 0 / 阶段 14 的零改动面核对与阶段 16 的 `git status` 销账 |
| 契约面（T14 一致性核对） | `### 契约资产与接口面处置（接口面留白 / 无可用契约）`：11 组逐模块处置与原因（存量 `.schema.json` 为旧载体、本相位零契约资产落盘、接口载体换原生协议文件属实现相位源码面）；「公共函数 / API」「类型定义」两表逐条记「接口面留白 / 无可用契约」 |

## 架构组件 (Architecture Components)

### C1 · 模型登记与装载期判据（`crates/core/archi/src/{parse/toml.rs,model.rs,graph.rs,edit/**}`）

- **职责**：`api` 字段三态解析与值面校验；装载期 `OutsidePath`（`path` / `entry` / `api` 三字段合词、message 必点名字段）与 `duplicatePath`（根 / 入口 / **协议地址**三对象、message 分指）；`DiagnosticKind::EntryOutsidePath` → `OutsidePath`（`ALL` 仍 11 值）；写面六条 warnings 换锚（`apiUnexpected` 判「`api = "none"` 而协议 i 文件在盘」；`duplicatePath` 增协议地址；`docMissing` 尾句换协议 / `format`；路径派生走 `api::paths`）。
- **文件**：`parse/toml.rs`（`RawElement.api: Option<String>`，`#[serde(default)]`；`"none"` ∨ repo 相对源文件路径，四扩展名 `rs/ts/tsx/js/jsx`；空串 / 无扩展名 / `..` / 盘符 / 数组 / `"declared"` ⇒ `invalidValue` 并列三态；`ELEMENT_FIELD_NAMES` 七项同序不变）、`model.rs`（`Element.api: Option<String>`；`ApiStatus` 枚举删除）、`graph.rs`（`entry_outside_path()` → `outside_path()` 一次遍历判三字段；`duplicatePath` 第三槽 = 协议地址（显式 `api` 与 `entry` 派生撞车同判）；`within_path` / `range_covers` 复用）、`edit/mod.rs` + `edit/warnings.rs`（六条条件与尾句；`upsert_warnings` 仍收 `&Model`）。
- **D-11 语义修正**：`outside_path()` 的 `entry` / `api` 两支以 `!element.path.is_empty()` 为前置——`path` 空时元素不持有覆盖范围、无「声明在范围内」的矛盾可判，不产 `OutsidePath`（归漂移 `apiWithoutPath` warn）；`path` 自身越界（空串条 / 非同根）判据照旧；`path` 非空元素的 `entry` / `api` 越界仍停摆。
- **依赖**：`api::paths::{api_rel, api_path, contract_path, duplicate_root}`（C2）；`dto::ArchiElement`（C7）。
- **技术**：零新依赖；serde/TOML 现状；`normalize_root` / `checked_root` 归一复用（不新写）。

### C2 · 协议地址派生单点（`crates/core/archi/src/api/paths.rs`）

- **职责**：`schema_path` / `schema_rel` / `schema_fqn` → `api_path` / `api_rel`（入参换 `&ArchiElement`；`schema_fqn` 退休，归属走地址索引，见 D-5）；`generated_rel(entry, kind)` 升格为**协议默认地址**派生（公式与旧生成物落点逐字相同：`<入口目录>/<入口主干>.i.<ext>`）；`api` 显式路径归一（剥 `./`、POSIX、形态判定同 `entry`）；`generated_path` 退休（并入 `api_path`）；`ts_import_specifier` 留用（import specifier 由协议地址到协议地址派生）；`normalize_root` / `checked_root` / `within_path` 逐字不动。
- **文件**：`api/paths.rs` + `api/paths_test.rs`（既有断言随动）。
- **依赖**：`dto::ArchiElement`（C7 的三态字段）。
- **技术**：纯字符串 / 路径函数（零 IO 判形态）；`Language` / `GeneratedKind` 词表不动。

### C3 · 协议声明集与实现导出集（`crates/core/archi/src/api/extract/**` + `scan/**`）

- **职责**：`scan` 不再跳过 `.i.*`（删 `scan/mod.rs:181` 的 `if is_generated_file_name { continue; }`），协议文件的 `use` / `import` 成为该元素声明的对外依赖事实；`is_generated_file_name` 仍是命名判据单点（orphan / 收录集识别 / 写闸射程），只是不再当跳过开关；Rust resolver 能解 `crate::<链>::api_gen::X`（`#[path] mod api_gen` → 同目录 `<主干>.i.rs`，与 `extract/rust.rs` 的 `#[path]` 定位用同一条模块树 → 文件映射；读盘面限根纪律三条：反斜杠归一 / 分段折叠 / `join` 后复核在观察根下，不命中即不 panic）；`OwnerIndex` 换协议地址索引（地址 → 元素直查，双射；删 strip-candidates 三候选并集与 `Owner::Ambiguous`）。
- **双集合抽取**：
  - **实现导出集**（既有入口闭包 + 成员/继承物化 + 环防 + 同元素约束，逐字沿用）**排除协议文件**（`.i.*` / `#[path] mod api_gen` 指向的文件），否则协议自证 `apiUnfulfilled` / `apiUndeclared`；抽取面纪律逐字不变；
  - **已接线元素的协议类型声明并入实现导出集（C3 定稿 · D-8）**：**装配面**（C5 / C7 的 `api/mod.rs::load_contracts`）对**已接线**元素（S1 接线事实为真：Rust 入口有 `#[path = "….i.rs"] mod api_gen;` / TS 入口有 `import type * as apiGen`）把该元素协议声明集里的**非 `Function`** 符号（`pub struct/enum/type` / `export interface/type` / `export declare class`）并入实现导出集——已接线元素把协议编进 crate 并在入口 `pub use api_gen::*;`，协议里的类型声明就是该元素的类型真身（实现文件不重复声明同名类型）；不并入则两份已接线元素的 153 + 2 份协议类型（`core/archi` 153 + `infra/archi` 2）全量 `apiUnfulfilled`，与 AC-5「`apiUnfulfilled` / `apiUndeclared` 对已接 2 份读数稳定」相悖。**`pub trait Ops` 方法 / 见证 / 常量 MUST NOT 并入**（否则协议自证，`apiUnfulfilled` / `apiUndeclared` 读数失真）；未接线元素不并入（无接线 ⇒ 协议未被编进 crate）；
  - **协议声明集**（只读协议文件）：Rust `pub trait Ops` 的每个方法 = op（返回 `impl Future<…>` 判 async）、`pub struct/enum/type` = type、`pub use …::X;` = reexport、`impl Ops for ()` / `impl <C>Protocol for <C>` = 见证（不进导出集，供 S2）；TS 反向只认 `export declare function/const/class`（有体实现函数 MUST NOT 进声明集）、`export interface/type` = type、`export type { X } from './y.i'` = reexport、`satisfies typeof apiGen.x` / `export const X: typeof apiGen.X = class {…}` = 见证（S2 / S3）、`import type * as apiGen from './x.i'` = 链接（S1）；
  - 两集合产出同构 `ApiSymbol`（`kind` / `name` / `owner` / `face` / `file` / `line`）⇒ 判据零第二套比较器。
- **文件**：`api/extract/mod.rs`、`api/extract/rust.rs`、`api/extract/ts.rs`（+ 各自 `*_test.rs` 既有断言随动）、`scan/mod.rs`、`scan/owner.rs`、`scan/rust.rs`、`scan/ts.rs`（+ `*_test.rs` 随动）；**已接线元素类型并入的落点在 C5 的 `api/mod.rs::load_contracts`**（`wired` 事实单点，见 D-8）。
- **依赖**：`api::paths`（协议地址）、`scan::walk_source_files` / `display`、既有 parser（`syn::parse_file` / oxc `Parser`）。
- **技术**：既有 `syn` / oxc 依赖；零新增。

### C4 · 协议格式化管线（**新增** `crates/core/archi/src/api/format.rs`）

- **职责**：TOML 收录集单点 + 规则管道 + 头注释块常量 + 两列对账。
  - `protocol_addresses(root) -> Result<Vec<ProtocolAddress>, ApiError>`：`elements_of(root)?` → `addresses_of(root, &elements)` 两步；**纯核心 `pub(crate) fn addresses_of(root: &Path, elements: &[ArchiElement]) -> Vec<ProtocolAddress>`**（遍历模型元素 → 跳过 `path` 空 / `api = "none"` / 派生不出的 → 取显式 `api` 或 `entry` 派生 → 去重排序）；调用面：`plans` / `artifact_check`（经 `protocol_addresses(root)`）与 `api/mod.rs::load_contracts`（经 `addresses_of`，**D-12**）——**两闸射程与 `archi_api_format` 共用此单点、源码内零第二份遍历**；
  - `format_source(source) -> Result<String, ApiError>`：顺序过 `RULES`（现在只有 R0 头注释块：标记围栏 `// >>> archi-protocol-header … // <<<`；有标记整段替换（含两行标记）/ 无标记文件最前 prepend 一块 + 空行 / start 多处或缺 end 或 end 在 start 前 ⇒ `ApiError::Contract`）；
  - 两段头注释文本常量（Rust / TS，`{fqn}` / `{entry}` / `{stem}` 槽位；实现侧须知唯一来源，知识不抄）；
  - `plans(root) -> Result<Vec<GeneratedFile>, ApiError>`：收录集 × `format_source` → 应写集（**只含在盘**；缺盘不造；`api = none` / 派生不出零出现）；
  - `artifact_check(root) -> Result<ArchiApiCheck, ApiError>`：`unformatted` = `format_source(原文) != 原文`；`orphaned` = 盘上命名符合 `.i.*` 判据且不在收录集（`walk_source_files` 全仓遍历 + `is_generated_file_name` + `display` 单点；不删只报）；缺协议文件不进任何列（归 `apiMissing` 判据）。
- **文件**：`crates/core/archi/src/api/format.rs`（**新增，唯一新增源文件**；无新 sidecar 测试文件——判定面用例落既有 sidecar，金样落 `tests/corpus/drift/`）。
- **依赖**：C2（`api_rel`）、C6（`apiMissing` 语义边界不发判据）、`scan::{walk_source_files, is_generated_file_name}`、`api::display`、`ApiError` 四值。
- **技术**：纯读盘、零写盘、零 `std::process`；幂等；`ApiError::Contract` 承接坏块 / 坏模型，`ApiError::Syntax` 承接语法（经 `verify_protocol`）。

### C5 · 契约退役面与协议命名闸（`api/{schema.rs,contract.rs,emit/**,render.rs,diff.rs,naming.rs,mod.rs}`）

- **职责**：schema 子系统整批退役 + 新 `verify_protocol`。
  - 退役：`api/schema.rs`（`validate_schema` 九道闸 / `verify_*` / `DEGRADED_KINDS` / `build_index`）、`api/contract.rs`（`Contract::from_schema` / `$defs` 解析）、`api/emit/**`（`emit/rust.rs` / `emit/ts.rs` / `emit/mod.rs` 渲染器；`common.json` 映射规则随渲染器退役，见 D-3）、`api/render.rs`（`workspace_render`）、`api/diff.rs`（`ArtifactDiff` / `compare`）——整件删除（含各自 `*_test.rs`）；MUST NOT 以换名方式复活任何一道 schema 闸；
  - `api/naming.rs`：删 `function_alias` / `pascal_case` / `companion_map` / `verify_companions`（随生成器退役）；**新增 `verify_protocol(language, source)`**（语法 + 命名，单文件、零模型）：① 语法（Rust `syn::parse_file` / TS oxc `Parser`，与 `extract/**` 同一 parser）失败 ⇒ `ApiError::Syntax`；② 命名 ⇒ `ApiError::Contract`：trait 名必须 `Ops`、**顶层自由 fn（`syn::Item::Fn`，无论有无函数体 / 是否 `pub` / 是否已有 `pub trait Ops`）一律拒（D-14）**（旧句「有 `fn` 声明必有 `pub trait Ops`」收紧；顶层无体 `fn f();` 由 parser 先判 `ApiError::Syntax`）、Rust 类型 PascalCase / 方法 snake_case、TS 成员写 `public` 且 constructor 不写 `public`、文件内不得重名（TS 声明合并形态按语言语义）；
  - `api/mod.rs`：`load_contracts` 换读「协议声明集」（`ApiSnapshot` 字段随换，`ApiStatus` 删除）；**协议装载清单由 C4 的 `format::addresses_of(root, elements)` 表驱动（D-12）**——只对在表内且文件在盘的元素读协议文件（`protocols` / `protocol_rel` 只来自该表；`load_contracts` 不再调 `paths::api_rel`；空元素集 ⇒ 表空 ⇒ 零装载，结构错仍出报告）；**已接线元素（`wired` 事实为真）把协议声明集的非 `Function` 符号并入实现导出集（D-8）**——`pub trait Ops` 方法 / 见证 / 常量不并入；`bootstrap` / `BootstrapDrafts` / `render_all` / `artifact_check` 删除（`artifact_check` 归 `format.rs`）；`ref_projection` / `api_ref` / `api_ref_of` 两字段（`contractPath` / `apiPath`，在盘才给串）；`interface_asset` 四数组来源换协议声明集（`categories` 删）；`meta()` 摘要源见 D-3；`display` 不变。
- **文件**：`api/schema.rs`、`api/schema_test.rs`、`api/contract.rs`、`api/contract_test.rs`、`api/emit/mod.rs`、`api/emit/rust.rs`、`api/emit/ts.rs`、`api/emit/mod_test.rs`、`api/emit/rust_test.rs`、`api/emit/ts_test.rs`、`api/render.rs`、`api/render_test.rs`、`api/diff.rs`、`api/diff_test.rs`、`api/common.json`（随 D-3 退役）、`api/naming.rs`、`api/mod.rs`、`api/mod_test.rs`、`lib_test.rs`、`tests/vocabulary_test.rs`、`tests/corpus/**`（旧 schema / emit 语料清理，MUST NOT 留双读）。
- **依赖**：C3（协议声明集装配）、C4（`artifact_check` 归 `format.rs`，`meta()` 摘要源取 `format.rs` 头注释常量）、C7（DTO 换面）。**任务清单分两段落，次序即依赖**：退役删除与 `verify_protocol` 无后置依赖，先行；`api/mod.rs` 的 `load_contracts` / `interface_asset` / `meta()` 摘要（及 `dto.rs` 的 `interface_asset` 投影与 `ArchiInterfaceAsset` 换形）依赖上述三组件，后置于 C3 / C4 就位后，不得前置；`ArchiApiRef` / `ArchiApiCheck` 的字段换形与 `api_ref` 投影随 C1 / C2 同段落先行，供 C4 消费。
- **技术**：文本删除与出口面收敛；`ApiError` 四值封闭（`Io` / `Contract` / `Element` / `Syntax`）逐字沿用。

### C6 · 判据面 12 值与漂移词表（`api/check.rs` + `drift/{report.rs,config.rs,mod.rs}`）

- **职责**：
  - `api/check.rs`：`ArchiApiFindingKind` **12 值**（删 `apiRefMissing` / `apiConstructorDeclared`；`apiMissing` → `apiUnfulfilled`、`schemaMissing` → 新 `apiMissing`；增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`）；`ALL: [Self; 12]`；`category_of` **八组**（`entry` / `contract` / `relation` / `reexport` / `nesting` / **`protocol`** / `doc` / **`api`**；`constructor` 删、`schema` 改名）；求值顺序照 spec（并列段 ⓐ `apiMissing` / ⓑ `docMissing` / ⓒ `apiEntryMissing`；实现段 ①②③；pair 锚点 + 两闸；`protocolUnlinked` 元素锚点、逐元素至多一条、同词分指 S1/S2/S3、`message` 点名期望落点文件）；`apiRelationMismatch` 取值域 = 目标元素协议公共面（目标无协议地址跳过不报）；`apiUndeclared` 只读协议声明集、只报非 Function；`apiShadowing` 读协议类型名集；`remedies` 出路句换原生协议口径（Rust `pub fn` / `impl Ops for ()` 见证 / 接线；TS `export function` / `satisfies typeof apiGen.x`；零 `<C>Protocol` / `$defs` / `x-function` / `as <别名>`）；`apiUnexpected` 改判 i 文件在盘；
  - `drift/report.rs`：`ALL` 12 值 + `as_str`；`FixScope` 九值（`Schema` → **`Api`**，线词 `api`）；`api_fix_scope` 12 行（`protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`、`protocolUnlinked` → `Api`）；`severity(kind, element_has_code)` 单点（P1 六项含两闸恒 error；`apiUnfulfilled` P3；`protocolUnlinked` / `docMissing` / 新 `apiMissing` warn；`status == errors ⟺ passed == false` 不变）；`ArchiDriftKind` 十值不动；
  - `drift/config.rs`：`checks` 封闭集 **21 → 22**（删 2 增 3 + 两条改名）；arity 表随实测（单元素 12 / 成对 10 以实测清单为准，`Err` 文案并列全合法值）；
  - `drift/mod.rs`：`apiWithoutPath` 换锚（元素有协议地址 ∧ `path` 空；对所有 kind 一致；`occurrences` 一条 = `api_rel` 的协议地址 + `line = 0`；`message` 换协议口径）；**可达性由 D-11 保证**（I4 落位判据前置 = `path` 非空 ⇒ 装载期放行的空 `path` 元素才进得到本段；`path` 空元素不进 12 判据 ⇒ 零 `apiFindings`）；`CheckError::Syntax` 承接协议文件语法错（旧 `.schema.json` 不再输入）；`Cargo.toml` / config JSON 语法错照旧。
- **射程**：`protocolForeignDep` / `protocolUndeclaredDep` 仅 TOML 收录集内 i 文件（`format::addresses_of` / `protocol_addresses` 单点，**D-12**；射程 = `input.protocols`，由构造恒等收录集 ∩ 在盘）；盘上其他 `*.i.*` 零 finding（`orphaned` 只列不判）。
- **文件**：`api/check.rs`、`api/check_test.rs`、`drift/report.rs`、`drift/report_test.rs`、`drift/config.rs`、`drift/config_test.rs`、`drift/mod.rs`、`drift/mod_test.rs`、`drift/fact.rs`（若共享 `FixScope` 面随动）、`tests/golden_test.rs`、`tests/corpus/drift/**`（`.schema.json` 夹具换「协议 i 文件在盘 / 缺席」两态；`DRIFT_CASES` 金样按实测重录，只经 `DESKTOP_GOLDEN_REWRITE=1` 重写）、`api/check_test.rs` 之外的 sidecar 计数断言不动（不新增 sidecar 文件）。
- **依赖**：C3（抽取产物）、C4（射程）、C5（`ApiSnapshot` 新形状）、C7（DTO）。
- **技术**：零新机制；`BTreeMap` / 稳定序；`occurrences` 聚合逐字沿用。

### C7 · DTO 投影与三资产面（`crates/core/archi/src/dto.rs` + `api/mod.rs` 投影面）

- **职责**：`ArchiElement.api: Option<String>`（三态，与 `entry` 同形）；`ArchiElementBrief.api` 同；`ArchiApiRef { contract_path: Option<String>, api_path: Option<String> }`（两字段，在盘才给串；`status` / `schema_path` / `generated_path` 三字段离场）；`ArchiInterfaceAsset`：四数组来源换协议声明集，`path` = 协议地址（在盘才给串），`bytes` = 协议文件字节，`categories` **删**，`abstract` 措辞换协议版（「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」三句结构不变），`reexported_as` 改读祖先元素的协议 reexport 别名（`pub use …::X as <alias>;` / TS `export type { X as <alias> } from './y.i'`；一跳别名才成条目，无则空数组；`ArchiReexportAlias` 形状不变）；`ArchiApiCheck { meta, unformatted, orphaned }`；`DiagnosticKind::OutsidePath`（`as_str` → `"outsidePath"`）；`ApiStatus` 枚举与 `ALL` 删除。
- **文件**：`dto.rs`、`dto_test.rs`、`api/mod.rs`（`ref_projection` / `api_ref` / `api_ref_of` / `interface_asset` / `reexport_aliases_of`）。
- **依赖**：C3（协议声明集）、C5（`load_contracts`）、C2（`api_path`）。
- **技术**：手写 `specta::Type` 结构（真身）；`#[serde(rename_all = "camelCase")]`；不新增具名 DTO 类型（除既有名的形状变化）。

### C8 · 写盘单点与门禁执行体（`crates/infra/archi/src/{api_artifacts.rs,runner.rs}`）

- **职责**：`write_artifacts` 的应写集输入从 `workspace_render` 换 `api::format::plans`（先比对后写、`unchanged` 不重写、越根复核 `starts_with(root)`、非原子、只增只改从不删）；`LocalArtifactGenerate::run` 改调 `plans` + `write_artifacts`（D-1；`ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` 形状不变，取消置位语义不变）；`runner.rs` 的 `CheckError::Syntax` 范围换协议语法错、`FIX_HINT` 的 scope 名随 `FixScope::Api`（`api` 换 `schema`）、报告落盘与 `passed` 派生逐字不变。
- **文件**：`crates/infra/archi/src/api_artifacts.rs`、`api_artifacts_test.rs`、`runner.rs`、`runner_test.rs`（`expected_written` 基准换 `format::plans`）、`report_test.rs`（`SchemaMissing` → `ApiMissing` 夹具随动）。
- **依赖**：C4（`plans`）、C6（`FixScope` / `CheckError` 词表）。
- **技术**：零新写盘点（`fs::write` / `create_dir_all` 仍只在本 crate 的 `api_artifacts.rs` 与 `report.rs`）。

### C9 · Shell 命令面（`src-tauri/src/commands/{archi/mod.rs,mod.rs,atomic.rs}` + `src-tauri/src/bindings/mod_test.rs`）

- **职责**：新增 `archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>` 与 `archi_api_format_inner(root: &Path)`（`check_root` → `archi::api::format::plans` → `write_artifacts` → 错误映射）；`archi_api_generate` / `archi_api_generate_inner` 删除；`archi_api_check` / `archi_api_check_inner` 出参换 `{ meta, unformatted, orphaned }`（`meta` 仍 `api::meta()` 投影）；`all_commands!` 换名接位（archi 段仍 7 条）；命令数 7 不变；**写命令恰为 `archi_api_format` 一条**（其余六条零写盘）；`bindings/mod_test.rs` 清单守卫（`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 长度 7 不变，`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测删 `ApiStatus`，尾部追加序断言换 `archi_api_format`）。
- **文件**：`packages/desktop/src-tauri/src/commands/archi/mod.rs`、`mod_test.rs`、`commands/mod.rs`（`all_commands!` 一行换名）、`commands/atomic.rs`（doc 注释里的 `archi_api_generate` → `archi_api_format`）、`src/bindings/mod_test.rs`。
- **依赖**：C4 / C7 / C8。
- **技术**：薄包装（三件事纪律）；命令层零领域规则、零 `fs::write`。

### C10 · Agent 工具面与架构知识（`crates/infra/agent/src/**`）

- **职责**：
  - 写闸（`sdk/tools.rs`）：射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（`scan::is_generated_file_name`，**不读模型、不按 TOML 收录集判**）；判据 = 语法 + `api::naming::verify_protocol(<语言>, <候选文本>)`（单文件、零模型）；`Err` 带 `file:line`、零落盘；`edit` 校验替换后正文；成功响应行「协议已校验」（旧「接口已校验」零命中）；不碰 `ProtectRules` / 沙箱 / 写权；非协议路径零校验照旧；
  - `archi_contract`（`sdk/archi_tool.rs` + `mount.rs`）：动作封闭一值 `format`（`bootstrap` / `generate` 以 `is_error` 回灌并点名合法值；`element` 参数不存在）；执行链 `api::format::plans` → 逐份 `ProtectRules` → `ArchiContext.writer`（`write_artifacts` 单点）；响应 `{ written, unchanged, conflicts }`；**描述五句**（用途 / 缺盘不造 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置）；
  - `archi_check`（`sdk/archi_drift_view.rs` 投影单点 + `mount.rs` 描述）：`artifacts` 换 `{ unformatted, orphaned }`（与 IPC 同源 `format::artifact_check`）；`apiErrors` / `apiWarnings` 分槽随 12 值词表；相关描述句换两列；
  - 收口自检（`sdk/preclose.rs`）：`artifact_check` 换 `format::artifact_check` 两槽；载荷随 `check_problems`；
  - `archi_element`（`mount.rs`）：`api` 参数描述换三态散文字面（省略 / `"none"` / 路径 + 形态约束），`ApiStatus::ALL` 退休、`api` 不再进派生词表；写面 warnings 随 C1；
  - 知识（`archi-knowledge.md` + `archi_knowledge.rs` + `archi_knowledge_test.rs`）：删 schema / `x-` 五项 / reexport 语法教学；**新增「协议写法」节**（Rust `pub trait Ops` / RPITIT `-> impl Future<Output = T> + Send` / `impl Ops for ()` 见证 / `#[path] mod api_gen` 接线；TS `export declare function/const/class`（成员 `public`、constructor 不写 `public`）/ `Promise<T>`（TS1040）/ `satisfies typeof apiGen.<名>` 见证 / `import type * as apiGen` / T1–T9 踩坑点）；三资产分工与 `api` 三态；`format` 工具面；体量四数（两处精确 `assert_eq!` + 两门限文案）按重测同批**重冻**（MUST NOT 抬锚）；**实现侧须知 MUST NOT 复述（D-13 的可实现判据）**：句干面禁（`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196`、`super::…` 转发句、「MUST NOT use 实现文件」/「MUST NOT import 实现文件」句、「relation 的 `apis ∪ types`」列名句、接线安装句、`const _: T = x`）、名字面留（AC-10 点名约定名仍须在场），唯一来源归 C4 头常量；
  - `sdk/atomic.rs` doc 注释换名。
- **文件**：`sdk/tools.rs`、`sdk/tools_test.rs`、`sdk/mount.rs`、`sdk/mount_test.rs`、`sdk/archi_tool.rs`、`sdk/archi_tool_test.rs`、`sdk/archi_drift_view.rs`、`sdk/archi_drift_view_test.rs`、`sdk/preclose.rs`、`sdk/preclose_test.rs`、`sdk/runner_test.rs`、`sdk/atomic.rs`、`archi-knowledge.md`、`archi_knowledge.rs`、`archi_knowledge_test.rs`。
- **依赖**：C4（`plans` / `artifact_check`）、C5（`verify_protocol`）、C6（`ArchiApiFindingKind` 12 值 / `apiWarnings` 分槽）、C7（DTO）。
- **技术**：零新增依赖；`ApiError::message()` 透传；工具档位（`ToolTier::Write` / `ToolExec::Archi`）不变。

### C11 · 提示词语料（`crates/core/workflow/src/prompts/*.md` + `write/*` + `state.rs`）

- **职责**：9 份 prompt 换原生协议口径——`proposal-planner.md`（两条禁令：MUST NOT 写 `.i.rs` / `.i.ts`、MUST NOT 调 `archi_contract`；`api` 三态进登记预测；「导出名归协议文件」）、`dev-design-planner.md` 与 `code-analyze-planner.md`（协议原生写法 / `api = "none"` 留白 / `archi_contract(action = "format")` / 写闸只查语法 + 命名 / 跨元素由 `archi_check` 报 / 零 `bootstrap` / `generate` / `.schema.json`）、`implementation-generator.md`（不改协议 / `archi_check` 逐条修 / 两条出路 / 继承协议类型 / 红线；零 `archi_contract`）、`test-design-planner.md` + `test-design-evaluator.md`（契约资产核对对象换协议文件；接口面留白写 `api = "none"`；零协议语法教学、零 schema 词汇）、`dev-design-evaluator.md` + `code-analyze-evaluator.md` + `code-review-evaluator.md`（接口面读数经 `archi_detail`；CA9 / C11 对象换协议文件）；工具矩阵不变（`proposal-planner` 零 `archi_contract` / `archi_trace`；`implementation-generator` 零 `archi_contract`）；锁句 MUST NOT 含 ASCII 子串 `archi`（evaluator md 零 `backtrack`）。
- **D-1 随动**：`write/phase_table.rs` 步注释（「契约生成」→「协议格式整理」）；`state.rs` 两处 `ApiGenerate` variant doc；`write/phase_table_test.rs` 语料（prompt 文本断言：`.schema.json` / `x-function` / `x-class` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` / `schemaPath` / `generatedPath` 零命中；协议约定逐名在场；步序断言 `Executor → ApiGenerate → ArchiCheck → Evaluator` 不变）。
- **文件**：`crates/core/workflow/src/prompts/{proposal-planner,dev-design-planner,code-analyze-planner,implementation-generator,test-design-planner,test-design-evaluator,dev-design-evaluator,code-analyze-evaluator,code-review-evaluator}.md`、`write/phase_table.rs`、`write/phase_table_test.rs`、`state.rs`。
- **依赖**：C6（`FixScope` 九值 `api` 换名）、C10（知识 / 工具面口径）。
- **技术**：纯文本语料；零代码行为改动（除 D-1 的注释）。

### C12 · 前端架构视图（`packages/desktop/src/views/architecture/**`）

- **职责**：
  - 退役：`lib/interface-detail.ts` + `lib/interface-detail.test.ts` 整件删除（`JSON.parse` schema 第二解析面）；
  - `lib/interface-snippet.ts`（+ test）：`declarationPatterns` / `candidateNames` 按 native 重写（Rust op 在 `pub trait Ops { … }` 块内找 `fn <name>(` 行连同 `///` 注释块；TS op `export declare function|const <name>`；class `export declare class`；type `pub struct|enum|type` / `export interface|type`；reexport `pub use …::<name>;` / `export type { … <name> … } from '…'`）；`functionAlias` 与旧伴生名（`<C>Protocol` / `<C>Constructor` / `<F>`）退役；`extractItemSnippet(source, kind, name)` 签名不变；
  - `components/dashboard/api-panel.tsx`（+ test）：props `schemaPath` / `generatedPath` 合成单个 `apiPath`；`SummaryLayer` 随 `categories` 删，摘要改四组计数（`archi-api-summary` 保留、`archi-api-shape` 零命中）；四组 / 行序 / 依赖数 / 四态早退逐字沿用（`abstract` 措辞换协议版）；
  - `components/dashboard/api-item-drawer.tsx`：删「属性 / 签名」页签（`archi-api-drawer-attributes` 零命中）；「类型代码」改读 `apiPath`（协议文件，经既有 `read_file` 懒读）；「被引用」逐字沿用；
  - `components/dashboard/contract-panel.tsx`（+ test）：上区两列 `unformatted` / `orphaned`；下区 `category` 八组 chip（`protocol` 新组、`api` 换名、`constructor` / `schema` 零命中，chip 由 `apiFindings` 数据派生、零前端词表）；「整理格式」交互（二次确认三要素 / 成功后重跑检查 / 并发禁用 / 模式权限：`incremental` 可写、`full` 只读提示「整理格式需开 change，或让左侧会话调用工具」）；`archiApiFormat` 调用；
  - `components/dashboard/architecture-node.tsx`：`docFilesOf` 两路径（`contractPath` / `apiPath`；`generatedPath` 分支删）；零 `api.status` 读取；
  - `hooks/use-archi-module.ts`（+ test）：`ArchiModuleDetail.api` 两字段消费；`hooks/use-archi-api-check.ts`（+ test）：返回 `ArchiApiCheck` 新形状（三键），触发纪律逐字不变；
  - `lib/surface-items.ts`（+ test）：仍读四数组（来源换协议声明集），`categories` 随删；
  - 夹具随动（同批）：`components/architecture-panel.test.tsx`、`architecture-view.test.tsx`、`components/dashboard/api-panel.test.tsx`、`contract-panel.test.tsx`、`components/model-info.test.tsx`、`hooks/use-archi-module.test.ts`、`hooks/use-archi-api-check.test.ts`、`lib/interface-snippet.test.ts`（`api.status` / `schemaPath` / `generatedPath` / `categories` / `archiApiGenerate` 夹具换成 `apiPath` / 三键 / 两字段 / 空数组）。
- **文件**：见上（`components/model-info.tsx` / `architecture-panel.tsx` 本体零改动，只有 test 夹具）。
- **依赖**：C13 的 `bindings.ts`（`ArchiApiRef` / `ArchiApiCheck` / `ArchiInterfaceAsset` 新形状先于本组在盘）；既有 `read_file`（零新命令）。
- **技术**：React 纯展示 + 既有 hook；零新 invoke；面板本件零 `commands.*` 调用（抽屉经 `useFileText` 既有通道）。

### C13 · 绑定再生与消费面（`Desktop.GeneratedBindings` + `Desktop`）

- **职责**：`pnpm run bindings:export` 重生 `bindings.ts` / `bindings.zod.ts`（`archiApiFormat` 进场、`archiApiGenerate` 离场；`ArchiApiCheck` 三键；`ArchiApiRef` 两字段；`api: string | null`；`ArchiInterfaceAsset` 无 `categories`；`ArchiApiFindingKind` 12 值；`resultSchemas.archi_api_check` 换三键、`argsSchemas` 换 `archiApiFormat`）；`src/lib/ipc-contract.test.ts` 载荷语料换 `ArchiApiCheck` 三键与 `ArchiApiRef` 两字段；`src/lib/ipc.test.ts:1860` 的 `structural.slice(9)` 断言换 `['outsidePath', 'duplicatePath']`；`src/app.test.tsx` 夹具随动（`Desktop` 覆盖内，允许）；`src/lib/ipc.ts` 键遍历自动覆盖 `archiApiFormat`（零改动，实测确认）。
- **文件**：`packages/desktop/src/types/generated/bindings.ts`、`bindings.zod.ts`、`bindings.zod.check.ts`（自检桩零 diff 不列改动）、`packages/desktop/src/lib/ipc-contract.test.ts`、`src/lib/ipc.test.ts`、`src/app.test.tsx`。
- **依赖**：C7（DTO 真身）、C9（命令面）。
- **技术**：生成物零手改；`bindings.zod.check.ts` 期望零 diff。

### C14 · 已接线 2 份协议文件最小修复（`crates/core/archi/src/lib.i.rs`、`crates/infra/archi/src/lib.i.rs`）

- **职责**：按 D-2 把两份已接线协议改写成 A 形态（`pub trait Ops` 方法 + `impl Ops for ()` 见证；类型段保留 `pub struct/enum/type`、清退役符号、对齐新 DTO 形状——含 `ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol` 三资产面换协议面）；`#[path = "lib.i.rs"] mod api_gen;` 接线（`core/archi` 的 `#[allow(dead_code)]` / `#[allow(unused_imports)]`，`infra/archi` 的 `mod api_gen; pub use api_gen::*;`）逐字不动；`core/archi/src/lib.rs` 与 `infra/archi/src/lib.rs` 的 `pub use` 出口面收敛（删 `ApiStatus` / `validate_schema` / `bootstrap` / `render_all` 等退役面若在列）。其余 `.i.rs`（22 份）逐字不动 + `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐（D-10 ②；D25 经 D-10 修订）。
- **文件**：`crates/core/archi/src/lib.i.rs`、`crates/infra/archi/src/lib.i.rs`（`crates/core/archi/src/lib.rs`、`crates/infra/archi/src/lib.rs` 若出口面列到退役名）。
- **依赖**：C5 / C7（新 DTO 形状）、C4（`format` 模块存在性）。
- **技术**：手写原生协议（A 形态）；标准 = `cargo check -p archi` / `-p archi-runtime` 干净 + 12 判据对两元素零 `protocolUnlinked`。

## 变更清单 (Change Inventory)

> **登记口径**：`*_test.rs` / `*.test.ts(x)` 是文件范围登记的一部分；既有断言的机械随动（换名 / 换形状 / 删旧用例 / 夹具换形）写进所在模块的文件表；新增用例归独立测试相位，本清单不列新增用例内容。**契约资产**：本相位零改动（接口面留白 / 无可用契约，见对齐说明与 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`），故「契约资产」不入文件表，只在 `### 无归属` 登记零动作面。`### 禁止修改文件` 不进清单。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`新增行为`（新增 `api/format.rs` 收录集 / 规则管道 / 对账；新增 `verify_protocol` 命名闸；`api` 三态 / `OutsidePath` / 12 判据词表 / `apiPath` 换面；schema 子系统整批退役）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Archi.schema.json`（11 op / 166 具名类型）是旧 schema 载体、本变更整件退役停读停写；本相位不写 `.schema.json`；接口载体换原生协议文件 `lib.i.rs`，属实现相位源码面；见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）

**新增文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/api/format.rs` | 新增：`ProtocolAddress` 结构 + `protocol_addresses(root)` + **纯核心 `addresses_of(root, elements)`（D-12）** + `format_source(source)` + `RULES` 常量 + 两段头注释文本常量（`{fqn}` / `{entry}` / `{stem}` 槽位）+ `plans(root)` + `artifact_check(root)`（`unformatted` / `orphaned`）；纯读盘、零写盘、零 `std::process` | C4；收录集单点（两闸、`load_contracts` 与 `archi_api_format` 共用）；头注释块幂等（有标记整段替换 / 无标记 prepend / 坏块 `ApiError::Contract`）；缺盘不造；不删只报 |

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/parse/toml.rs` | `api` 三态解析：`RawElement.api: Option<String>`（`#[serde(default)]`）；值面 `"none"` ∨ repo 相对源文件路径（`rs/ts/tsx/js/jsx`）；空串 / 无扩展名 / `..` / 盘符 / 数组 / `"declared"` ⇒ `invalidValue` 并列三态；`ELEMENT_FIELD_NAMES` 七项同序不变 | C1（AC-3） |
| `crates/core/archi/src/parse/toml_test.rs` | 既有断言随动：`api` 三态 / 旧二值被拒 / 值面四类拒收；`ELEMENT_FIELD_NAMES` 七项断言不变 | 同批随动 |
| `crates/core/archi/src/model.rs` | `Element.api: Option<String>`；`ApiStatus` 枚举删除 | C1（AC-3） |
| `crates/core/archi/src/model_test.rs` | 既有断言随动（`api` 三态） | 同批随动 |
| `crates/core/archi/src/graph.rs` | `entry_outside_path()` → `outside_path()`（一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `DiagnosticKind::OutsidePath`，message 点名字段）；`duplicatePath` 增 `api` 槽（重复的协议地址，含显式与 `entry` 派生撞车；message 分指三对象）；**`entry` / `api` 两支加 `!element.path.is_empty()` 前置（D-11）**——空 `path` 不判落位（`path` 自身越界判据照旧） | C1（AC-3 / D-11） |
| `crates/core/archi/src/graph_test.rs` | 既有断言随动：三字段越界 / 三对象重复 message / `outsidePath` 线词；**D-11 随动**——`入口越界跳过无入口与非法形态三类` 的「空 `path` + `entry`」段改判零 `OutsidePath`（装载放行），补「空 `path` + 显式 `api`」同判 | 同批随动 |
| `crates/core/archi/src/resolve.rs` | 三资产面换协议面：`ResolveGaps` 的 `schemas` / `generated` 两数组 → `protocols` 单数组（「有协议地址而协议文件不在盘」）；`ResolveAssetFiles` / `ResolveAssets` 的 `schema` / `generated` 两桶 → `protocol` 单桶（`api_rel(element)` 派生路径 + 在盘事实）；`element_facts` 的 `schema` / `generated` 两条缺口并作 `protocol` 一条；`asset_facts` / `push_asset_files` 随换 | C5 / C7（AC-8）；`archi_resolve` 缺口与资产面读数随协议面换形（`ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles` 形状变更，落 `lib.i.rs` 类型段） |
| `crates/core/archi/src/resolve_test.rs` | 既有断言随动：`ResolveGaps` 五数组键恒在场（`unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets` / `ResolveAssetFiles` 的 `protocol` 桶与「协议在盘 / 缺席」两态夹具（旧 `schemaPath` / `generatedPath` 断言换 `api_rel` 派生） | 同批随动 |
| `crates/core/archi/src/search.rs` | doc 检索语料第二条固定规则由 `<叶段>.schema.json` 换**协议文件**（`api_rel` 归一路径在盘，与 `<叶段>.md` 两条固定规则并列）；模块注释同换 | C5（AC-8） |
| `crates/core/archi/src/search_test.rs` | 既有断言随动：检索语料 = 在盘 `.md` ∪ 在盘协议 `.i.*`（`write_schema` 夹具换 `write_protocol`；路径段 / 分词命中用例换协议路径） | 同批随动 |
| `crates/core/archi/src/relation.rs` | `facts_at` 删契约投影分支（`api::load_contracts` 查表与 `<C>Protocol` 伴生名映射随 `Contract` 面退役）；`drift::edge_used_for(&edges)` 直判（名字逐字比对，零重写）；边事实面与 `archi_trace edge` 形状不变 | C5 / C6（AC-9；`api/naming.rs` 的 `companion_map` 删除后编译面随动） |
| `crates/core/archi/src/trace.rs` | 模块 doc 第 16 行「`*Request` / `*Report` 一族是 `$defs` 生成的 struct（见 `lib.i.rs`）」措辞换协议口径（类型归协议文件拥有，本文件只填值）——注释级，零行为改动 | C6（AC-9 同批随动） |
| `crates/core/archi/src/diff_test.rs`、`suggest_test.rs`、`tree_test.rs` | 既有夹具随动（非行为改动）：`ApiStatus` 删除后 `Element.api` 换 `Option<String>`（`diff_test.rs` 夹具 `None`、`suggest_test.rs` 夹具 `Some("none")`）；`tree_test.rs` 的重复入口停摆断言改「同入口两条（入口撞车 + 由 `entry` 派生的协议地址撞车）」 | 同批随动（AC-3 的 `duplicatePath` 第三对象 / `ApiStatus` 删除） |
| `crates/core/archi/src/edit/mod.rs` | 写面 warnings 换面（第 3–6 条：`docMissing` 尾句换协议 / `format`；`apiUnexpected` 判 i 文件在盘；`duplicatePath` 增协议地址；路径派生走 `api::paths::api_rel` / `contract_path`） | C1（AC-9 写面） |
| `crates/core/archi/src/edit/warnings.rs` | 六条条件与 `kind` 字面量换面（`DiagnosticKind::DuplicatePath.as_str()`）；`upsert_warnings` 仍收 `&Model` | C1 |
| `crates/core/archi/src/edit/*_test.rs` | 既有断言随动（warnings 条件 / 尾句 / 协议路径） | 同批随动 |
| `crates/core/archi/src/api/paths.rs` | `schema_path` / `schema_rel` → `api_path(root, element)` / `api_rel(element)`；`schema_fqn` 退休（归属走地址索引，D-5）；`generated_rel` 升格为协议默认地址；`api` 显式路径归一；`generated_path` 退休；`ts_import_specifier` 留用；`entry_state` / `generation_entry` / `within_path` / `normalize_root` / `checked_root` 不动 | C2（AC-3 / AC-6） |
| `crates/core/archi/src/api/paths_test.rs` | 既有断言随动（`api_path` / `api_rel` / `api` 归一；`#[path]` basename 等值断言照旧） | 同批随动 |
| `crates/core/archi/src/api/mod.rs` | `load_contracts` 换读协议声明集；**协议装载清单由 `format::addresses_of(root, elements)` 表驱动（D-12）**（只对在表内且文件在盘的元素读协议文件；`protocols` / `protocol_rel` 只来自该表；`load_contracts` 不再调 `paths::api_rel`；空元素集 ⇒ 零装载）；**已接线元素协议类型声明并入实现导出集（D-8）**：`wired` 为真时把协议声明集里的非 `Function` 符号并入实现导出集（`pub trait Ops` 方法 / 见证 / 常量不并入）；删 `bootstrap` / `BootstrapDrafts` / `render_all` / `artifact_check` / `parse_common` / `CommonRule`；`ApiSnapshot` 字段换面；`ref_projection` / `api_ref` / `api_ref_of` 两字段（在盘才给串）；`interface_asset` 四数组来源换协议声明集（`categories` 删、`abstract` 措辞换协议版、`reexported_as` 换源）；`meta()` 摘要源换 format 规则资产（D-3）；`ApiStatus` 删除 | C5 / C7（AC-5 / AC-6 / AC-8 / D-12） |
| `crates/core/archi/src/api/mod_test.rs` | 既有断言随动：`load_contracts` / `artifact_check` / `bootstrap` / `meta` 摘要 / `interface_asset` / `api_ref` 等用例按新形状重录；`$defs` 断言随 `lib.i.rs` 重写重录；**D-12 / D-14 随动**：`load_contracts` 夹具走 `addresses_of` 纯核心（零模型读盘照常）+「地址在收录集而文件不在盘 ⇒ 不进 protocols/protocol_rel」；`verify_protocolrust负向归contract与syntax` 增「有 `pub trait Ops` + 顶层自由 fn 带体 ⇒ `Contract`」「顶层 `fn f();` ⇒ `Syntax`」 | 同批随动 |
| `crates/core/archi/src/api/schema.rs` | **整件退役**：`validate_schema` 九道闸 / `verify_*` / `DEGRADED_KINDS` / `build_index` 删除（文件删除；不得以换名方式保留任何 schema 闸） | C5（AC-11 REMOVED） |
| `crates/core/archi/src/api/schema_test.rs` | 随 `schema.rs` 整件删除 | 同批随动 |
| `crates/core/archi/src/api/contract.rs` | **整件退役**：`Contract::from_schema` / `$defs` 解析删除 | C5 |
| `crates/core/archi/src/api/contract_test.rs` | 随 `contract.rs` 整件删除 | 同批随动 |
| `crates/core/archi/src/api/emit/mod.rs`、`emit/rust.rs`、`emit/ts.rs` | **整件退役**：两套渲染器删除（`emit` 目录删除） | C5（AC-2 REMOVED） |
| `crates/core/archi/src/api/emit/mod_test.rs`、`rust_test.rs`、`ts_test.rs` | 随 `emit/**` 整件删除（旧生成物语料随生成器退役） | 同批随动 |
| `crates/core/archi/src/api/render.rs`、`api/render_test.rs` | **整件退役**：`workspace_render` 删除（D-4） | C5 |
| `crates/core/archi/src/api/diff.rs`、`api/diff_test.rs` | **整件退役**：`ArtifactDiff` / `compare` 三列删除（`unformatted` / `orphaned` 归 `format.rs`，D-4） | C5 |
| `crates/core/archi/src/api/common.json` | **退役**：映射规则资产随渲染器 / `parse_common` 删除（`commonDigest` 改取 format 规则资产，D-3） | C5 |
| `crates/core/archi/src/api/naming.rs` | 新 `verify_protocol(language, source)`（语法 + 命名：trait 名 `Ops` / **顶层自由 fn 一律拒（D-14：`syn::Item::Fn` 无论有无体 / 是否 `pub` / 是否已有 `pub trait Ops` 均 `ApiError::Contract`；无体 `fn f();` 归 `ApiError::Syntax`）** / PascalCase·snake_case / TS `public` 规则 / 文件内不重名；`ApiError::Syntax` / `Contract` 两错面）；删 `function_alias` / `pascal_case` / `companion_map` / `verify_companions` | C5（AC-1 / AC-7 / D-14） |
| `crates/core/archi/src/api/check.rs` | 12 值词表（`ALL: [Self; 12]`）；`category_of` 八组（`protocol` 新增、`api` 换名、`constructor` 删）；求值顺序与两闸 / `protocolUnlinked`；`apiRelationMismatch` 取值域换协议公共面；`apiUndeclared` 只读协议声明集；`apiShadowing` 读协议类型名集；`apiUnexpected` 判 i 文件在盘；`remedies` 换原生协议口径（零旧词） | C6（AC-4） |
| `crates/core/archi/src/api/check_test.rs` | 既有断言随动：词表 / 类别 / 顺序 / remedies 文案 / 两闸 / `protocolUnlinked` 用例按新词表重录 | 同批随动 |
| `crates/core/archi/src/api/extract/mod.rs` | 双集合装配：实现导出集排除协议文件；协议声明集（只读 `.i.*`）；同构 `ApiSymbol`；**抽取面纪律不变**——已接线元素的协议类型声明由装配面（`api/mod.rs::load_contracts`，D-8）并入实现导出集 | C3（AC-5 / D-8） |
| `crates/core/archi/src/api/extract/rust.rs` | 协议声明集读 `pub trait Ops` 方法 / `pub struct/enum/type` / `pub use` / `impl Ops for ()` 见证；实现导出集排除 `.i.*`；`#[path]` 定位与 scan 同源 | C3（AC-5） |
| `crates/core/archi/src/api/extract/ts.rs` | 协议声明集反向只认 `export declare function/const/class` + `interface/type` + `export type {…} from` + `satisfies typeof apiGen.x` 见证 + `import type * as apiGen` 链接；实现导出集排除 `.i.ts` | C3（AC-5） |
| `crates/core/archi/src/api/extract/mod_test.rs`、`rust_test.rs`、`ts_test.rs` | 既有断言随动：双集合夹具（协议在盘 / 缺席；旧 schema 语料清理，MUST NOT 双读） | 同批随动 |
| `crates/core/archi/src/scan/mod.rs` | 不再跳过 `.i.*`（删 `is_generated_file_name` 的 continue）；`is_generated_file_name` 仍命名判据单点；Rust resolver 解 `crate::…::api_gen::X`（同源模块树 → 文件映射） | C3（AC-2 / AC-5） |
| `crates/core/archi/src/scan/owner.rs` | `OwnerIndex` 换协议地址索引（地址 → 元素直查）；删 strip-candidates 三候选并集与 `Owner::Ambiguous` | C3（`archi-api` spec） |
| `crates/core/archi/src/scan/rust.rs`、`scan/ts.rs`、`scan/*_test.rs` | resolver 同源与条目级账目随动（读 `.i.*` 的依赖事实） | C3 |
| `crates/core/archi/src/dto.rs` | `ArchiElement.api: Option<String>`；`ArchiElementBrief.api` 同；`ArchiApiRef { contract_path, api_path }`；`ArchiInterfaceAsset` 删 `categories` / `abstract` 措辞换协议版；`ArchiApiCheck { meta, unformatted, orphaned }`；`DiagnosticKind::OutsidePath`（线词 `outsidePath`，`ALL` 仍 11 值）；`ArchiApiMeta` 两字段不变；`ApiStatus` 删除 | C7（AC-3 / AC-8） |
| `crates/core/archi/src/dto_test.rs` | 既有断言随动：DTO 换形 / 线词 / `ArchiApiRef` 两字段 / 三键 / 11 值 `DiagnosticKind` | 同批随动 |
| `crates/core/archi/src/drift/report.rs` | `ArchiApiFindingKind::ALL: [Self; 12]`；`api_fix_scope` 12 行；`FixScope` 九值（`Schema` → `Api`，线词 `api`）；`severity` 的 P1 / P3 / P4 成员随动；`ArchiDriftKind` 十值不变 | C6（AC-4 / AC-9） |
| `crates/core/archi/src/drift/report_test.rs` | 既有断言随动（12 值 / 12 行映射 / `FixScope` 改名 / 档位） | 同批随动 |
| `crates/core/archi/src/drift/config.rs` | `checks` 封闭集 21 → 22 值（删 `apiConstructorDeclared` / `apiRefMissing`、增 3 协议值、两条改名）；arity 表随动；`Err` 文案并列 22 值 | C6（AC-9） |
| `crates/core/archi/src/drift/config_test.rs` | 既有断言随动（词表 / arity / 未知值并列）；本仓看护配置断言改判「锚点恰一种形态（成对 `from` + `to` 或单元素 `element`）＋单元素锚点条目恰一条（`Backend.Core.Archi` / `["apiMissing"]`，D-9）」 | 同批随动 |
| `crates/core/archi/src/drift/mod.rs` | `apiWithoutPath` 换锚（api 有地址 ∧ `path` 空；`occurrences` 取 `api_rel` + `line = 0`；`message` 换协议口径）；**可达性按 D-11**（`path` 空 + 协议地址的组合装载期放行，元素才进得到 `model_warnings` 段；`path` 空元素仍不进 12 判据）；`CheckError::Syntax` 承接协议语法错（旧 `.schema.json` 不再输入）；`api_buckets_by_kind` / 对账名面随 12 值 | C6（AC-9 / D-11） |
| `crates/core/archi/src/drift/mod_test.rs` | 既有断言随动（`apiWithoutPath` 换锚 / `CheckError::Syntax` / 词表）；**D-11 随动**：`apiWithoutPath换锚协议地址` 由「装载期停摆 + 零 `apiWithoutPath`」的死判据断言重录为**可达**断言——空 `path` ∧ 有协议地址 ⇒ `structuralErrors` 空、`model.warnings` 恰一条 `apiWithoutPath`（occurrence = 协议地址 + `line = 0`）、零 `apiFindings`、`passed = true` / `status = warnings`；「与 `noPath` 并列」「无协议地址零 `apiWithoutPath`」两例随测 | 同批随动（D-11） |
| `crates/core/archi/src/drift/fact.rs`、`fact_test.rs` | 若共享 `FixScope` / 契约面词表则同批随动（无共享则零改动） | 同批随动（按实测） |
| `crates/core/archi/src/lib.rs` | 出口面收敛：删退役名（`ApiStatus` / `validate_schema` / `bootstrap` / `render_all` / `artifact_check` 等），增 `format` 模块公开面（`plans` / `artifact_check` / `protocol_addresses` / `format_source`）与 `naming::verify_protocol` | C5 / C14 |
| `crates/core/archi/src/lib_test.rs` | 既有断言随动：出口面 / 零命中 / `$defs` 项数与 `lib.i.rs` 重写同批重录 | 同批随动 |
| `crates/core/archi/src/lib.i.rs` | **协议文件（已接线，D-2）**：op 段按 A 形态重写（`pub trait Ops` + `impl Ops for ()` 见证）；类型段清退役符号、对齐新 DTO 形状（含 `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles` 三资产面换协议面）；接线 `#[path]` 与 `pub use api_gen::*;` 逐字不动；**MUST NOT 手改生成器产物**（生成器已退役，本文件自本变更起是手写协议） | C14（AC-1 / AC-5 / AC-8） |
| `crates/core/archi/tests/golden_test.rs`、`tests/vocabulary_test.rs`、`tests/corpus/drift/**`、`tests/corpus/dsl/**`、`tests/corpus/emit/**` | 语料随动：`.schema.json` 夹具换「协议 i 文件在盘 / 缺席」两态；旧 schema / emit / dsl 语料随 schema 退役清理（不得留双读）；`DRIFT_CASES` 金样按实现期实测重录（只经 `DESKTOP_GOLDEN_REWRITE=1`）；词表断言换 12 / 22 / 11 | 同批随动（AC-4 / AC-5） |

### 模块 `Backend.Infra.ArchiRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/archi/`（单条）
- **修改意图**：`修改行为`（写盘单点的应写集换 `format::plans`；门禁 runner 的 `CheckError::Syntax` 范围与 `FIX_HINT` scope 名随动；`LocalArtifactGenerate` 改指 `archi_api_format`）
- **接口面**：**接口面留白 / 无可用契约**（原因：`ArchiRuntime.schema.json`（1 op / 2 具名类型）旧载体随载体退役；本相位不写 `.schema.json`；`lib.i.rs` 属实现相位源码面）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/archi/src/api_artifacts.rs` | `write_artifacts` 输入换 `archi::api::format::plans` 产物（只增只改不删、越根复核、非原子、`unchanged` 不重写逐字沿用）；`fs::write` / `create_dir_all` 仍唯一点 | C8（AC-6） |
| `crates/infra/archi/src/api_artifacts_test.rs` | 既有断言随动（应写集来源换 `plans`） | 同批随动 |
| `crates/infra/archi/src/runner.rs` | `LocalArtifactGenerate::run` 改调 `archi::api::format::plans` + `write_artifacts`（D-1）；`CheckError::Syntax` 范围换协议语法错；`FIX_HINT` 的 scope 名随 `FixScope::Api`；`passed` 派生 / 报告落盘 / `MAX_REPORT_CHARS` 逐字不变 | C8（AC-6 / AC-9） |
| `crates/infra/archi/src/runner_test.rs` | 既有断言随动：`expected_written` 基准换 `format::plans`；语法错用例换协议文件 | 同批随动 |
| `crates/infra/archi/src/lib.i.rs` | **协议文件（已接线，D-2）**：按 A 形态重写（`pub trait Ops` + `impl Ops for ()`；`LocalArchiCheck` / `LocalArtifactGenerate` 类型声明保留、构造器见证按 A 形态）；接线逐字不动 | C14 |
| `crates/infra/archi/src/lib.rs` | 出口面收敛（若列到退役名）；`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 逐字不动 | C14 |
| `crates/infra/archi/src/lib_test.rs` | 既有断言随动（协议 / 出口面 / 报告形状） | 同批随动 |
| `crates/infra/archi/src/report_test.rs` | 既有夹具随动：`落盘文本零退役键` 的 `ArchiApiFindingKind::SchemaMissing` → `ApiMissing`（词表换代随动，非行为改动） | 同批随动（AC-4） |

### 模块 `Backend.Infra.AgentRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`（单条）
- **修改意图**：`修改行为`（写闸判据换语法 + 命名；`archi_contract` 只剩 `format`；`archi_check` 的 `artifacts` 换两槽；知识新增协议写法节与体量重冻）
- **接口面**：**接口面留白 / 无可用契约**（原因：`AgentRuntime.schema.json`（9 op / 10 具名类型）旧载体退役；本相位不写 `.schema.json`；无出线 DTO 键变化，工具描述面随动）

**新增文件**

<!-- 本模块零新增源文件（`archi-knowledge.md` 是元素内既有知识资产，随实现改）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/agent/src/sdk/tools.rs` | `validate_interface` → 协议写闸：射程 `<主干>.i.rs` / `<主干>.i.ts`（`scan::is_generated_file_name`，不读模型、不按收录集）；判据 = 语法 + `api::naming::verify_protocol`；回执「协议已校验」；`edit` 校验替换后正文；`Err` 第一行自足、零落盘；非协议路径零校验照旧 | C10（AC-1 / AC-7） |
| `crates/infra/agent/src/sdk/tools_test.rs` | 既有断言随动：三类坏输入 Err（trait 名非 `Ops` / 语法错 / 重名）/ 合法回执「协议已校验」/ 非协议路径零校验 / 写闸不判跨文件 / 不按收录集判 | 同批随动 |
| `crates/infra/agent/src/sdk/mount.rs` | `archi_contract` 描述五句 + 参数去掉 `element`、`action` 封闭一值 `format`；`archi_check` 的 `artifacts` 句换 `unformatted` / `orphaned`（描述面无 `mismatched` / `missing` / `scope` 三档措辞）；`archi_element.api` 描述换三态散文（`ApiStatus::ALL` 退休） | C10（AC-6 / AC-7） |
| `crates/infra/agent/src/sdk/mount_test.rs` | 既有断言随动：五句语义 / 一值动作面 / 三态参数描述 / `archi_check` 描述三组语义 / 零旧词 | 同批随动 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | `archi_contract` 只剩 `format` 分支（`api::format::plans` → 逐份 `ProtectRules` → `ArchiContext.writer`）；`archi_check` 读 `artifacts` 两槽；`api` 参数解析三态字符串 | C10（AC-6） |
| `crates/infra/agent/src/sdk/archi_tool_test.rs` | 既有断言随动：退役动作 `bootstrap` / `generate` 与 `element` 参数 `is_error` / 冲突整批零写盘 / 缺盘不造 / 孤儿不动 / 幂等 | 同批随动 |
| `crates/infra/agent/src/sdk/archi_drift_view.rs` | `check_problems` 的 `artifacts` 两槽（`unformatted` / `orphaned`）；`apiErrors` / `apiWarnings` 分槽随 12 值词表 | C10（AC-6） |
| `crates/infra/agent/src/sdk/archi_drift_view_test.rs` | 既有断言随动（两槽 / 分槽 / 零 `mismatched` / `missing`） | 同批随动 |
| `crates/infra/agent/src/sdk/preclose.rs` | `artifact_check` 换 `format::artifact_check`（两槽）；载荷随 `check_problems`；`CheckError::Syntax` 文案口径 | C10（AC-9） |
| `crates/infra/agent/src/sdk/preclose_test.rs` | 既有断言随动（载荷两槽 / skipped 臂） | 同批随动 |
| `crates/infra/agent/src/sdk/atomic.rs` | doc 注释 `archi_api_generate` → `archi_api_format` | C10 |
| `crates/infra/agent/src/archi-knowledge.md` | 删 schema / `x-` 五项 / reexport 语法教学；**新增「协议写法」节**（Rust `trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9）；三资产分工与 `api` 三态；工具面 `format`；**实现侧须知 MUST NOT 复述（D-13）**——删「接线」「见证 + E0053/E0308」「`const _` TS6133」「跨元素 relation 名单 / MUST NOT use 实现文件」句，只留作者须知 + 一句指路（「实现侧接线 / 见证 / 跨元素纪律见协议文件头注释」） | C10（AC-10 / D-13） |
| `crates/infra/agent/src/archi_knowledge.rs` | 派生词表去 `ApiStatus::ALL`；拼装面的资产路径口径随动（`models/` 只住 `.md`） | C10 |
| `crates/infra/agent/src/archi_knowledge_test.rs` | needle 集随动（协议约定逐名在场 + schema 词汇零命中）；**D-13 禁针**（`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196` / `super::…` 转发句 / `MUST NOT use 实现文件` / `MUST NOT import 实现文件` / `relation 的 apis` 列名句 / 接线安装句 / `const _: T = x` 在知识全文零命中）；**体量四数（两处精确 `assert_eq!` + 两门限文案）按删句后的实测同批再次重冻**（MUST NOT 抬锚） | 同批随动（AC-10 / D-13） |
| `crates/infra/agent/src/sdk/runner_test.rs` | 既有夹具随动：`generate` 语义换 `format`（`generate_differing_root` 夹具从「`.i.ts` 未落盘 ⇒ `missing`」换「在盘协议文件缺头注释块 ⇒ `unformatted`」；`artifact_check` / `archi_contract` 相关断言随 `unformatted` / `orphaned` 两列与动作封闭一值） | 同批随动（AC-6） |
| `crates/infra/agent/src/sdk/runner.rs` | doc 注释换协议口径：`artifact_writer` / `PumpPayload` 的「生成物写盘端口」→「协议写盘端口」、`archi_contract(generate)` → `archi_contract(action = "format")`（注入缝、字段、签名逐字不变） | 同批随动（C10 / 语义随动，零形状改动） |
| `crates/infra/agent/src/sdk/protect/reason.rs` | `CONTRACT_LOCK_TEMPLATE` 政策句换面：「接口定义（.schema.json）与模块文档（.md）」→「架构契约资产（模块文档 .md）」（`.schema.json` 已停读停写，`models/**` 只住 `.md`）；模板四要素 / 三条出路 / 禁复用 `SESSION_LOCK_TEMPLATE` 逐字不变 | 同批随动（C10 / 文案随动，零行为改动） |
| `crates/infra/agent/src/sdk/protect/reason_test.rs` | 既有断言随动：契约锁模板政策句 needle（「架构契约资产（模块文档 .md）」）与 `compose_test.rs` 同口径 | 同批随动 |
| `crates/infra/agent/src/compose.rs` | doc 注释换协议口径：矩阵 doc「一生成物写」→「一协议格式写」、`contract` 面「契约产物两阶段」→「协议格式整理」、`model_write_lock` 锁面 doc 换「模型声明与模块文档」与 `apiMissing` 新语义句、`ComposedTurn.artifact_writer`「生成物写盘端口」→「协议写盘端口」；锁面两条 glob 与 fail-closed 判定逐字不变 | 同批随动（C10 / 文案随动，零行为改动） |
| `crates/infra/agent/src/compose_test.rs` | 既有断言随动：锁面陈述 `两类生成物（.i.rs / .i.ts）` → `协议文件（.i.rs / .i.ts）`（用例更名 `锁面陈述只述协议文件且零索引字面`）、政策句 `接口定义（.schema.json）与模块文档（.md）` → `架构契约资产（模块文档 .md）`、零文案副本禁针随动 | 同批随动 |
| `crates/infra/agent/src/lib.rs` | doc 注释换协议口径：`EngineFacade.artifact_writer` 与 `with_artifact_writer` 的「生成物写盘端口」→「协议写盘端口」、`archi_contract(generate)` → `archi_contract(action = "format")`；字段 / 签名逐字不变 | 同批随动（C10 / 文案随动，零行为改动） |

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/src/`（单条）
- **修改意图**：`修改行为`（`archi_api_format` 进场 / `archi_api_generate` 离场 / `archi_api_check` 出参形变；命令数 7 不变）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Shell.schema.json`（74 op / 28 具名类型）旧载体随载体退役；本相位不写 `.schema.json`；命令面出线 DTO 以本 `design.md`「类型定义」+ 实现相位 `bindings:export` 再生为真值）
- **注**：`src/lib.i.rs` 是未接线协议文件（D25）——**按 D-10 ② 做两行最小 op 名对齐**（`ArchiApiGenerate` → `ArchiApiFormat`、`super::archi_api_generate` → `super::archi_api_format`；其余 22 份 `.i.rs` 逐字不动）；其余旧类型声明与旧形态**留待 change 之外的数据面清理**；`archi_api_generate` 的零命中射程 = bindings 产物 + 命令面 + 前端 + 本文件两行对齐后的协议面（其余 22 份未接线协议的旧名按 D25 保留原文）。

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/lib.i.rs` | **未接线协议两行最小对齐（D-10 ②）**：第 350 行 `pub type ArchiApiGenerate = fn(&str) -> Result<serde_json::Value, String>;` → `pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;`；第 426 行 `const _: ArchiApiGenerate = super::archi_api_generate;` → `const _: ArchiApiFormat = super::archi_api_format;`；其余逐字不动（未接线、不进编译）；`ArchiApiGenerate` 旧声明就此清零 ⇒ `apiUnfulfilled`（P3 有代码 error）归零 | C14 / D-10 ② |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 新增 `archi_api_format` / `archi_api_format_inner`（`check_root` → `api::format::plans` → `write_artifacts` → 错误映射）；删 `archi_api_generate` / `archi_api_generate_inner`；`archi_api_check` / `_inner` 出参换 `ArchiApiCheck` 三键；模块头 doc 换面（七命令、写命令 `archi_api_format`） | C9（AC-6） |
| `packages/desktop/src-tauri/src/commands/archi/mod_test.rs` | 既有断言随动：`archi_api_check` 三键 / `archi_api_format` 命中 / `archi_api_generate` 零命中 / `outsidePath` 线词 | 同批随动 |
| `packages/desktop/src-tauri/src/commands/mod.rs` | `all_commands!` 清单 `archi_api_generate` → `archi_api_format`（同位置换名，尾部追加序不变） | C9（AC-8） |
| `packages/desktop/src-tauri/src/commands/atomic.rs` | doc 注释 `archi_api_generate` → `archi_api_format` | C9 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 清单守卫随动：`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 长度 7 不变（`archi_api_generate` → `archi_api_format`，`archiApiFormat`）；`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测删 `ApiStatus`；尾部追加序断言换 `archi_api_format`；退场断言（`schemaPath` / `generatedPath` / `mismatched` / `missing` 零命中） | C9 / C13（AC-8） |
| `packages/desktop/src-tauri/src/commands/change_flow/mod.rs` | doc 注释换协议口径：注入点注释「生成物写盘端口」→「协议写盘端口」；`LocalArtifactGenerate` 行注释「契约生成：dev-design 相位的确定性步；渲染与写盘都委托 infra 既有单点」→「协议格式整理：…；规则管道与写盘都委托 infra 既有单点」；行为与签名逐字不变 | 同批随动（C9 / 文案随动） |
| `packages/desktop/src-tauri/src/commands/exec/mod.rs` | doc 注释「生成物写盘端口」→「协议写盘端口」；行为与签名逐字不变 | 同批随动（C9 / 文案随动） |
| `packages/desktop/src-tauri/src/commands/env/mod.rs` | doc 注释「specta 生成物」→「specta 绑定」；行为与签名逐字不变 | 同批随动（C9 / 文案随动） |
| `packages/desktop/src-tauri/src/lib_test.rs` | 既有登记面守卫随动 + 新增 `all_commands登记_archi段七条且换名不增条`（登记面条目数持衡 / archi 段仍 7 条含 `archi_api_format` / `archi_api_generate` 零命中 / 尾部追加序 / 写命令恰 1 条；**新增用例内容归测试相位，本表只登记文件归属**） | 同批随动（C9 / AC-8） |

### 模块 `Desktop.Views.Architecture`

- **入口**：未声明（`resolvedEntry.absence = undeclared`）
- **覆盖**：`./packages/desktop/src/views/architecture/`（单条）
- **修改意图**：`修改行为`（协议页签 / 公共面换 `apiPath` 与协议声明集四数组；契约面板两轴换面 + 「整理格式」；「属性 / 签名」页签退役）
- **接口面**：**接口面留白 / 无可用契约**（`api = declared` 且 `Views/Architecture.schema.json` 留白在盘（0 op / 0 类型，存量旧载体）；本相位维持留白，不写 schema）

**新增文件**

<!-- 本模块零新增源文件（新行为落既有 `lib/interface-snippet.ts` / `contract-panel.tsx` 等）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/views/architecture/lib/interface-detail.ts` | **整件删除**（`JSON.parse` schema 第二解析面随 schema 退役；`resolveRefTarget` / `formatSchemaType` / `interfaceItemDetail` / 三个视图类型随退） | C12（AC-8） |
| `packages/desktop/src/views/architecture/lib/interface-detail.test.ts` | 随整件删除 | 同批随动 |
| `packages/desktop/src/views/architecture/lib/interface-snippet.ts` | `declarationPatterns` / `candidateNames` 按 native 重写（Rust op 在 `pub trait Ops` 块内 `fn <name>(` + `///` 块；TS `export declare`；class / type / reexport 新 pattern）；删 `functionAlias` 与旧伴生名（`<C>Protocol` / `<C>Constructor` / `<F>`）；`extractItemSnippet(source, kind, name)` 签名不变 | C12（AC-8） |
| `packages/desktop/src/views/architecture/lib/interface-snippet.test.ts` | 既有断言随动（native pattern 语料） | 同批随动 |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | props `schemaPath` / `generatedPath` 合成单个 `apiPath`；`SummaryLayer` 删（`categories` 已删）、摘要改四组计数（`archi-api-summary` 保留、`archi-api-shape` 零命中）；四组 / 行序 / 依赖数 / 四态早退 / `abstract` 措辞换协议版 | C12（AC-8） |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx` | 既有断言随动（`apiPath` 入参 / 无 `categories` / 四组计数摘要） | 同批随动 |
| `packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx` | 删「属性 / 签名」页签（`archi-api-drawer-attributes` 零命中）；「类型代码」改读 `apiPath`（协议文件）并抽类型代码 + 注释片段；「被引用」逐字沿用 | C12（AC-8） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 上区两列（`unformatted` / `orphaned`）；下区 `category` 八组 chip（`protocol` / `api`，`constructor` / `schema` 零命中，数据派生零前端词表）；「整理格式」交互（二次确认三要素 / 成功后重跑检查 / 并发禁用 / 模式权限 + 只读提示「整理格式需开 change，或让左侧会话调用工具」）；`archiApiFormat` 调用 | C12（AC-6 / AC-9） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx` | 既有断言随动（两轴两列 / 八组 chip / 整理格式流程 / 模式权限 / `archiApiFormat`） | 同批随动 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | `docFilesOf`：`schemaPath` → `apiPath`（title「协议」）、`generatedPath` 分支删（两路径 `contractPath` / `apiPath`）；零 `api.status` 读取 | C12（AC-8） |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.ts` | 消费 `ArchiModuleDetail.api` 两字段与三态 `element.api`（类型随驱动；触发纪律零改动） | C12 |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts` | 既有断言随动（`api` 两字段夹具；删 `categories` 六键透传用例） | 同批随动 |
| `packages/desktop/src/views/architecture/hooks/use-archi-api-check.ts` | 返回 `ArchiApiCheck` 新形状（三键）；触发纪律 / 失败清旧数据逐字不变 | C12 |
| `packages/desktop/src/views/architecture/hooks/use-archi-api-check.test.ts` | 既有断言随动（三键载荷） | 同批随动 |
| `packages/desktop/src/views/architecture/lib/surface-items.ts` | 仍读四数组（来源换协议声明集）；`categories` 随删（`SurfaceItem` / `surfaceGroups` 签名不变） | C12 |
| `packages/desktop/src/views/architecture/lib/surface-items.test.ts` | 既有断言随动（无 `categories`） | 同批随动 |
| `packages/desktop/src/views/architecture/lib/surface-usage.ts` | doc 注释换协议口径：「MUST NOT 读 schema 的 `$ref`」句换「MUST NOT 读协议正文：协议内部的类型引用不等同于模块依赖声明」；`surfaceUsage` 行为与签名逐字不变 | 同批随动（C12 / 文案随动，零行为改动） |
| `packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` | 既有断言随动：`ArchiModuleDetail` / `ArchiInterfaceAsset` 夹具换形（`api` 两字段 / `apiPath` / 无 `categories` / 三键 `archi_api_check`）；`archi_api_generate` 分发臂与调用计数改 `archi_api_format` | 同批随动 |
| `packages/desktop/src/views/architecture/architecture-view.test.tsx` | 既有断言随动（夹具换形） | 同批随动 |
| `packages/desktop/src/views/architecture/components/model-info.test.tsx` | 既有断言随动：`ArchiModuleDetail` 夹具换形；`archiApiGenerate` 零调用清单换 `archiApiFormat` | 同批随动 |

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`修改行为`（出线 DTO 与命令包装换面：`archiApiFormat` 进场 / `archiApiGenerate` 离场 / `ArchiApiCheck` 三键 / `ArchiApiRef` 两字段 / `api: string|null` / `ArchiInterfaceAsset` 无 `categories` / `ArchiApiFindingKind` 12 值）
- **接口面**：`api = none`——显式无接口面（不写 schema；非留白非缺失）

**新增文件**

<!-- 零新增：三份既有产物，只重生成前两份。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | **生成物**（`pnpm run bindings:export`）：`archiApiFormat(root)` 包装进场、`archiApiGenerate` 零命中；`ArchiApiCheck = { meta: ArchiApiMeta; unformatted: string[]; orphaned: string[] }`；`ArchiApiRef = { contractPath: string \| null; apiPath: string \| null }`；`ArchiElement.api: string \| null`；`ArchiInterfaceAsset` 无 `categories`；`ArchiApiFindingKind` 12 值 | C13（AC-8）；MUST NOT 手改 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | **生成物**：`resultSchemas` 的 `archi_api_check` 表项换三键；`argsSchemas` 换 `archiApiFormat`；`ArchiApiRef` / `ArchiElement` / `ArchiInterfaceAsset` schema 随换 | C13（AC-8）；MUST NOT 手改 |

（`bindings.zod.check.ts` 为自检桩，期望零 diff——不列修改。）

### 模块 `Desktop`

- **入口**：未声明（`resolvedEntry.absence = undeclared`）
- **覆盖**：`./packages/desktop/src/`（单条，与各 `Desktop.Views.*` 覆盖重叠）
- **修改意图**：`内部实现`（只动载荷语料守卫与夹具，公开面不变）
- **接口面**：**接口面留白 / 无可用契约**（`Desktop.schema.json` 不在盘；`api` 缺省且无 `entry` ⇒ 派生不出协议地址 ⇒ 静默，D24）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/lib/ipc-contract.test.ts` | 载荷语料随动：`ArchiApiCheck` 新形状（`meta` / `unformatted` / `orphaned`）、`ArchiApiRef` 两字段、`ArchiElement.api` 三态字符串、`ArchiInterfaceAsset` 无 `categories`；零新增判据语言 | C13（AC-8，`desktop-ipc-type-bindings` 点名） |
| `packages/desktop/src/lib/ipc.test.ts` | 既有断言随动：`structural.slice(9)` 的 `entryOutsidePath` → `outsidePath`（`['outsidePath', 'duplicatePath']`） | C13（AC-9 线词） |
| `packages/desktop/src/app.test.tsx` | 既有夹具随动：`ArchiModuleDetail` 的 `api` 两字段、`ArchiInterfaceAsset` 无 `categories`、`ArchiElement.api` 换字符串 | C13；若实测失败按 Q-2 口径处置（本文件属 `Desktop`，允许改） |

> `packages/desktop/src/lib/ipc.ts` 键遍历自动覆盖 `archiApiFormat`（零改动；实现相位实测确认，不列入本表）。

### 模块 `Backend.Core.Workflow`

- **入口**：`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/workflow/`（单条）
- **修改意图**：`修改行为`（prompt 契约纪律句换原生协议口径；D-1 的步注释换口；语料随动）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Workflow.schema.json`（9 op / 77 具名类型）旧载体退役；本相位不写 `.schema.json`；无出线 DTO 键变化）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/workflow/src/prompts/proposal-planner.md` | 两条禁令换协议口径（MUST NOT 写 `.i.rs` / `.i.ts`、MUST NOT 调 `archi_contract`）；`api` 三态进登记预测；文档初稿句「导出名归协议文件」 | C11（AC-9） |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 协议原生写法（`trait Ops` / `export declare` / 见证 / 接线 / 红线三句）；`api = "none"` 留白；`archi_contract(action = "format")`；写闸只查语法 + 命名；零 `bootstrap` / `generate` / `.schema.json` | C11（AC-9） |
| `crates/core/workflow/src/prompts/code-analyze-planner.md` | 同 dev-design（test-only 协议作者） | C11 |
| `crates/core/workflow/src/prompts/implementation-generator.md` | 契约纪律句换协议口径（不改协议 / `archi_check` 逐条修 / 两条出路 / 继承协议类型 / 红线）；零 `archi_contract`；锁定句零 ASCII 子串 `archi` | C11 |
| `crates/core/workflow/src/prompts/test-design-planner.md` | 契约资产核对对象换协议文件；接口面留白写 `api = "none"`；零协议语法教学、零 schema 词汇 | C11 |
| `crates/core/workflow/src/prompts/test-design-evaluator.md` | 契约资产对象换协议文件；零 schema 词汇 | C11 |
| `crates/core/workflow/src/prompts/dev-design-evaluator.md` | 接口面读数经 `archi_detail`（协议面）；零 `archi_contract` | C11 |
| `crates/core/workflow/src/prompts/code-analyze-evaluator.md` | CA9 核对协议文件在盘（留白 `api = "none"` 合法态）；零 schema 词汇 | C11 |
| `crates/core/workflow/src/prompts/code-review-evaluator.md` | C11 口径：契约声明的行为在代码中已实现；接口面经 `archi_detail`；零 `archi_contract` | C11 |
| `crates/core/workflow/src/write/phase_table.rs` | 步注释换口（「契约生成」→「协议格式整理」；D-1 后 `ApiGenerate` 步语义）；步序列 / `on_fail` 逐字不变 | C11（D-1） |
| `crates/core/workflow/src/write/phase_table_test.rs` | 语料随动：prompt 文本断言（schema 词汇零命中；协议约定逐名在场；工具矩阵）；步序断言不变 | 同批随动 |
| `crates/core/workflow/src/state.rs` | `StepNode::ApiGenerate` 与 `RunStepKind::ApiGenerate` 的 doc 注释换口（变体名 / `as_str` 值 `api_generate` 不变） | C11（D-1） |

### 模块 `Backend.Core.Orchestration.Port`

- **入口**：`packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs`（两条）
- **修改意图**：`内部实现`（D-1：`ApiGenerate` 步 / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 的 doc 文案换协议口径；**类型与签名逐字不变**）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Port.schema.json`（0 op / 34 具名类型）旧载体退役；本相位不写 `.schema.json`；形状逐字不变）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/orchestration/src/port.rs` | 仅 doc 注释：`ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 的「契约生成 / 渲染 / 生成物」措辞换「协议格式整理 / `archi::api::format::plans` / 头注释块」；变体、字段、trait 签名逐字不变 | C8 / D-1（AC-11 边界：不改拓扑、不改形状） |
| `crates/core/orchestration/src/port_test.rs` | 既有断言随动：`archi_check_runner_region` 的段界锚 `/// 契约生成缝` → `/// 协议格式整理缝`；其余形状断言逐字不变 | 同批随动（D-1） |

### 模块 `Backend.Core.Orchestration.Steps`

- **入口**：`packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs`（两条）
- **修改意图**：`内部实现`（D-1 的步注释与未装配提示文案换口；`step_archi_check_feedback` 只透传 `outcome.diagnostics`、`ARCHI_FEEDBACK_LIMIT` 不变）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Steps.schema.json`（3 op / 1 具名类型）旧载体退役；本相位不写 `.schema.json`；形状逐字不变）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/orchestration/src/steps.rs` | 「契约生成步」注释与「契约生成 runner 未装配（组合根缺 `ArtifactGenerateRunner`）——拒绝静默成功」文案换「协议格式 runner」口径；`ToolCommand::ApiGenerate` 臂转发 `generate.run(&step.root, cancel)` 逐字不变 | C8 / D-1 |
| `crates/core/orchestration/src/steps_test.rs` | 既有断言随动：未装配文案 needle（`契约生成 runner 未装配` → 新文案；`ArtifactGenerateRunner` 保留） | 同批随动 |

### 模块 `Backend.Core.Orchestration.Run`

- **入口**：`packages/desktop/src-tauri/crates/core/orchestration/src/run/mod.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/orchestration/src/run/`
- **修改意图**：`内部实现`（D-1 文案换口；反馈边只透传 `outcome.diagnostics`，`run_history.rs` 的 `ChangeStepKind::ApiGenerate => RunStepKind::ApiGenerate` 与 `as_str` 值 `api_generate` 逐字不变）
- **接口面**：**接口面留白 / 无可用契约**（原因：`Run.schema.json`（2 op / 2 具名类型）旧载体退役；本相位不写 `.schema.json`；形状逐字不变）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/orchestration/src/run/walker.rs` | `step_api_generate` 的步 doc 与 `fix_prompt`（「契约生成失败（第 {feedback}/{limit} 次反馈修复）：请按诊断修订契约（.schema.json 或模型声明）后重新提交」）里的 `.schema.json` 死指代与「契约生成」措辞换「协议格式整理 / 协议文件或模型声明」口径（随 D-1）；行为与形状逐字不变 | 同批随动（C6 / D-1） |
| `crates/core/orchestration/src/run/walker_test.rs` | 既有断言随动：文案 needle（`契约生成失败` / `契约生成` item → 新文案） | 同批随动 |

### 无文件改动的涉及模块

<!-- 本变更 11 个涉及模块均有文件改动（`Orchestration.{Port,Steps,Run}` 为文案级随动；其余见各模块清单）。 -->

### 无归属

不属于任何模块分组的文件（覆盖读数 `element = null`）：

| 路径 | 原因 | 本批动作 |
|---|---|---|
| `.dev-team/architecture/graph/model/01-app.toml` … `06-frontend.toml` | 架构模型声明（`.dev-team/**` 不在任何元素 `path` 覆盖内） | **唯一改动（D-10 ①，本相位已以 `archi_relation` 落盘）**：`03-backend-infra.toml` 的 `Backend.Infra.AgentRuntime → Backend.Core.Archi` 的 `apis` 删已退役名 `ApiStatus`（diff 恰一行）；其余 5 文件与其余条目零改动（零新元素 / 零新边 / 零 `kind` / 零 `api` 补写；AC-11 经 D-10 修订） |
| `.dev-team/architecture/models/**/<叶段>.md`、`**/*.schema.json` | 契约资产落点（覆盖读数 `null`；model 声明目录之外的架构域目录） | **零改动**（D26 / D33：`.md` 不删不迁不改；35 份 `.schema.json` 留盘为死文件，停读停写）；接口面留白 / 无可用契约（逐模块见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`） |
| `.dev-team/architecture/config.json` | 架构域看护配置（`.dev-team/**` 无归属） | **唯一改动（用户裁决 · D-9）**：`ignore` 末尾追加一条单元素锚点过渡期债务豁免（`element = "Backend.Core.Archi"`、`checks = ["apiMissing"]`、附 `reason` 写明旧 schema 是停读停写死文件 / 新判据不读它 / 该元素协议 `lib.i.rs` 在盘 ⇒ 新 `apiMissing` 不会对它产生 / 回收条件）；其余条目零改动（`suppressed` 条数随判据词表变化，存量 `ignore` 回收/清理属 change 外，见 Q-6） |
| `packages/desktop/package.json` | 仓库根之上，模型无元素覆盖（`Desktop` 只覆盖 `packages/desktop/src/`） | 实现相位改 `version` patch +1（AC-11）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动） |
| `openspec/changes/retire-schema-json-for-native-protocol/**` | change 自己的文稿，默认 `exclude: openspec/**` | 只读 / 本设计产物（`design.md` / `tasks.md`）；`specs/**` 已存在，归档由归档面承接 |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（**除 Q-2 已批最小夹具例外外全部零改动**；Q-2 已获用户批准——`Desktop.Views.Changes` 的 `change-detail-view.test.tsx` 只改夹具、不改断言，已落盘并在 Q-2 记明；其余文件确需改动须走裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Core.Foundation` | `./packages/desktop/src-tauri/crates/core/foundation/` | 该目录下全部 13 个文件（`Cargo.toml` / `src/{lib.rs,lib.i.rs,cancel.rs,cancel_test.rs,identity.rs,identity_test.rs,layout/mod.rs,layout/mod_test.rs,prune.rs,prune_test.rs,windows_name.rs,windows_name_test.rs}`） |
| `Desktop.Views.Changes` | `./packages/desktop/src/views/changes/` | 该目录下全部 68 个文件（含 `flow/` 子树）——**唯一改动 = Q-2 已批最小夹具例外：`change-detail-view.test.tsx` 只改夹具（`api` 两字段 / 删 `categories` / `api` 换 `null`），不改任何断言**；其余 67 文件零改动 |
| `Desktop.Views.Changes.Flow` | `./packages/desktop/src/views/changes/flow/` | 该目录下全部 30 个文件（实测零旧键命中，预计零改动） |
| `Backend.Core.Config` | `./packages/desktop/src-tauri/crates/core/config/` | 该目录下全部 5 个文件（`Cargo.toml` / `config.schema.json` / `src/{lib.rs,lib.i.rs,lib_test.rs}`） |

### 公共函数 / API

> 契约处置列：本相位**零契约资产落盘**（proposal 明定：不写 `.schema.json` / 模块文档 `.md` / `.i.*`）⇒ 全部新增 / 修改 / 不变条目记 **接口面留白 / 无可用契约**（逐模块原因见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）；盘上存量 `.schema.json` 是旧 schema 载体（本变更整件退役、停读停写），其 op / 具名类型与本表新增 / 修改条目的缺失对应属预期，MUST NOT 作为本表的契约真值。删除行记「零命中」。私有函数与 `pub(crate)` 内部接线面不列（见各组件「职责」）；**唯一例外 `format::addresses_of`**（D-12 的跨模块单点内面，单列以钉住「零第二份遍历」的落点）。

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `archi::api::format::protocol_addresses` | `crates/core/archi/src/api/format.rs` | 新增 | `pub fn protocol_addresses(root: &Path) -> Result<Vec<ProtocolAddress>, ApiError>` | TOML 收录集单点（`elements_of(root)?` + 纯核心 `addresses_of(root, &elements)`；跳过 `path` 空 / `api = "none"` / 派生不出；显式 `api` 或 `entry` 派生；去重排序）；`plans` / `artifact_check` 与 `load_contracts`（D-12）共用；两闸射程由构造恒等收录集 | 接口面留白 / 无可用契约 |
| `archi::api::format::addresses_of` | `crates/core/archi/src/api/format.rs` | 新增（`pub(crate)` 纯核心） | `pub(crate) fn addresses_of(root: &Path, elements: &[ArchiElement]) -> Vec<ProtocolAddress>` | 收录集纯核心（`protocol_addresses` 的循环体；零读模型）；`api/mod.rs::load_contracts` 据此表驱动协议装载（D-12） | 接口面留白 / 无可用契约（crate 内面） |
| `archi::api::format::format_source` | 同上 | 新增 | `pub fn format_source(source: &str) -> Result<String, ApiError>` | 规则管道 `RULES`（现在只 R0 头注释块）；坏块 `ApiError::Contract` | 接口面留白 / 无可用契约 |
| `archi::api::format::plans` | 同上 | 新增 | `pub fn plans(root: &Path) -> Result<Vec<GeneratedFile>, ApiError>` | 收录集 × 规则管道 → 应写集（**只含在盘**；缺盘不造） | 接口面留白 / 无可用契约 |
| `archi::api::format::artifact_check` | 同上 | 新增 | `pub fn artifact_check(root: &Path) -> Result<ArchiApiCheck, ApiError>` | `unformatted`（`format_source(原文) != 原文`）/ `orphaned`（盘上 `.i.*` 不在收录集，不删只报）两列 | 接口面留白 / 无可用契约 |
| `archi::api::naming::verify_protocol` | `crates/core/archi/src/api/naming.rs` | 新增 | `pub fn verify_protocol(language: Language, source: &str) -> Result<(), ApiError>` | 语法 + 命名（单文件、零模型）；写闸与抽取 / 装载期共用；**D-14**：Rust 顶层自由 fn 一律 `ApiError::Contract`（无体 `fn f();` 归 `ApiError::Syntax`） | 接口面留白 / 无可用契约 |
| `archi::api::paths::api_rel` | `crates/core/archi/src/api/paths.rs` | 新增（替换 `schema_rel`） | `pub fn api_rel(element: &ArchiElement) -> Option<String>` | 协议地址（显式 `api` 归一值，否则 `generated_rel(entry, kind)`；`api = "none"` / 派生不出 ⇒ `None`） | 接口面留白 / 无可用契约 |
| `archi::api::paths::api_path` | 同上 | 新增（替换 `schema_path`） | `pub fn api_path(root: &Path, element: &ArchiElement) -> Option<PathBuf>` | `root` 下的协议地址路径 | 接口面留白 / 无可用契约 |
| `archi::api::paths::generated_rel` | 同上 | 修改（升格语义；可见性不变） | `pub(crate) fn generated_rel(entry: &str, kind: GeneratedKind) -> Option<String>` | 协议默认地址派生（`<入口目录>/<入口主干>.i.<ext>`，与旧生成物落点公式一字不差） | 接口面留白 / 无可用契约（crate 内面） |
| `archi::api::paths::schema_path` / `schema_rel` / `schema_fqn` | 同上 | 删除 | — | 随 schema 退役（`schema_fqn` 不设 1:1 继承，D-5） | 零命中 |
| `archi::api::schema::validate_schema` | `api/schema.rs` | 删除 | — | 九道闸随 schema 退役 | 零命中 |
| `archi::api::contract::Contract::from_schema` | `api/contract.rs` | 删除 | — | `$defs` 解析退役 | 零命中 |
| `archi::api::bootstrap` | `api/mod.rs` | 删除 | — | `bootstrap` 双草稿退役（「代码有、协议无」由 `apiUndeclared` 报） | 零命中 |
| `archi::api::render_all` / `render::workspace_render` / `diff::compare` | `api/mod.rs` / `api/render.rs` / `api/diff.rs` | 删除 | — | 生成面与三差整批退役（D-4） | 零命中 |
| `archi::api::artifact_check` | `api/mod.rs` | 删除（职责迁 `format.rs`） | — | 两列对账改归 `api/format.rs` | 接口面留白 / 无可用契约 |
| `archi::api::load_contracts` | `api/mod.rs` | 修改（签名不变） | `pub fn load_contracts(root: &Path, elements: &[ArchiElement]) -> Result<ApiSnapshot, ApiError>` | 换读协议声明集（不再读 schema）；**协议装载清单由 `format::addresses_of(root, elements)` 表驱动（D-12；`load_contracts` 不再调 `paths::api_rel`；空元素集 ⇒ 零装载）**；**已接线元素把协议声明集的非 `Function` 符号并入实现导出集（D-8）**；`ApiSnapshot` 字段随换 | 接口面留白 / 无可用契约 |
| `archi::api::api_ref` / `api_ref_of` | `api/mod.rs` | 修改（签名不变） | `pub fn api_ref(root: &Path, fqn: &str) -> ArchiApiRef` / `pub fn api_ref_of(root: &Path, element: &ArchiElement) -> ArchiApiRef` | 两字段（`contractPath` / `apiPath`，在盘才给串） | 接口面留白 / 无可用契约 |
| `archi::api::findings` | `api/mod.rs` | 修改（签名不变） | `pub fn findings(root: &Path, elements: &[ArchiElement], relations: &[ArchiRelation], facts: &ElementFacts) -> Result<Vec<ArchiApiFinding>, ApiError>` | 12 值判据装配单点（`drift::check` 与 `archi_check` 共用） | 接口面留白 / 无可用契约 |
| `archi::api::check::category_of` | `api/check.rs` | 修改（签名不变） | `pub fn category_of(kind: ArchiApiFindingKind) -> &'static str` | 八组（`protocol` 新增、`api` 换名、`constructor` 删） | 接口面留白 / 无可用契约 |
| `archi::api::check::check` | `api/check.rs` | 修改（签名不变） | `pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding>` | 12 值求值（并列段 / 实现段 / pair 锚点 + 两闸 + `protocolUnlinked`） | 接口面留白 / 无可用契约 |
| `archi::api::meta` | `api/mod.rs` | 修改（签名不变） | `pub fn meta() -> ApiMeta` | `commonDigest` 摘要源换 format 规则资产（D-3）；`ArchiApiMeta` 两字段不变 | 接口面留白 / 无可用契约 |
| `archi::api::display` | `api/mod.rs` | 不变 | `pub fn display(root: &Path, path: &Path) -> String` | 路径串归一小点（收功集 / 对账两列同源） | 接口面留白 / 无可用契约 |
| `archi::drift::report::severity` | `drift/report.rs` | 修改（成员随动、签名不变） | `pub fn severity(kind: ArchiApiFindingKind, element_has_code: bool) -> ApiFindingSeverity` | P1 六项恒 error；`apiUnfulfilled` P3；`protocolUnlinked` / `docMissing` / 新 `apiMissing` warn | 接口面留白 / 无可用契约 |
| `archi::drift::report::api_fix_scope` | `drift/report.rs` | 修改 | `pub fn api_fix_scope(kind: ArchiApiFindingKind) -> FixScope` | 12 行穷尽对拍（`protocolForeignDep` / `protocolUnlinked` → `Api`；`protocolUndeclaredDep` → `RelationApis`） | 接口面留白 / 无可用契约 |
| `archi::scan::is_generated_file_name` | `crates/core/archi/src/scan/mod.rs` | 不变（语义升级为协议命名判据单点） | `pub(crate) fn is_generated_file_name(name: &str) -> bool` | 写闸射程 / orphan / 收录集识别共用；不再用于跳过扫描 | 接口面留白 / 无可用契约（crate 内面） |
| `archi::scan::scan` | 同上 | 修改（签名不变） | `pub fn scan(input: ScanInput<'_>) -> Result<ScanOutcome, CheckError>` | 不再跳过 `.i.*`；协议 `use` / `import` 成为依赖事实 | 接口面留白 / 无可用契约 |
| `archi::scan::owner::OwnerIndex::build` / `owner_of` | `scan/owner.rs` | 修改（签名不变） | `pub fn build(elements: &[ArchiElement]) -> OwnerIndex` / `pub fn owner_of(&self, rel_path: &str) -> Owner` | 协议地址索引（地址 → 元素直查）；删 `Owner::Ambiguous` | 接口面留白 / 无可用契约 |
| `archi::resolve::resolve` | `crates/core/archi/src/resolve.rs` | 修改（签名不变） | `pub fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String>` | 三资产面换协议面：`ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol`（旧 `schemas` / `generated` 离场；缺口类别名 `protocol`） | 接口面留白 / 无可用契约 |
| `archi::search::search` | `crates/core/archi/src/search.rs` | 修改（签名不变） | `pub fn search(graph: &ModelGraph, root: &std::path::Path, query: &str, scope: SearchScope) -> Result<SearchOutcome, String>` | doc 检索语料第二条固定规则换协议文件（`api_rel` 归一路径在盘；旧 `<叶段>.schema.json` 离场） | 接口面留白 / 无可用契约 |
| `archi::relation::edge_facts` | `crates/core/archi/src/relation.rs` | 修改（签名不变） | `pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String>` | 删契约投影分支（`api::load_contracts` 查表与伴生名映射退役）；`drift::edge_used_for(&edges)` 直判（名字逐字比对）；形状不变 | 接口面留白 / 无可用契约 |
| `commands::archi::archi_api_format` | `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 新增 | `pub fn archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>` | IPC `archi_api_format`（薄包装） | 接口面留白 / 无可用契约 |
| `commands::archi::archi_api_format_inner` | 同上 | 新增 | `pub fn archi_api_format_inner(root: &Path) -> Result<ArchiApiWriteOutcome, String>` | `check_root` → `api::format::plans` → `write_artifacts` → 映射 | 接口面留白 / 无可用契约 |
| `commands::archi::archi_api_generate` / `archi_api_generate_inner` | 同上 | 删除 | — | 随生成面退役（AC-6 / AC-8） | 零命中（射程 = bindings 产物 + 命令面 + 前端） |
| `commands::archi::archi_api_check` / `archi_api_check_inner` | 同上 | 修改（签名不变） | `pub fn archi_api_check(root: String) -> Result<ArchiApiCheck, String>` / `pub fn archi_api_check_inner(root: &Path) -> Result<ArchiApiCheck, String>` | 出参换三键 `{ meta, unformatted, orphaned }` | 接口面留白 / 无可用契约 |
| `integrations::archi_contract`（agent 工具） | `crates/infra/agent/src/sdk/archi_tool.rs` + `mount.rs` | 修改 | 参数面 `{ action: "format"（封闭一值，required） }`；响应 `{ written: string[], unchanged: string[], conflicts: { path, reason }[] }` | 动作封闭一值；`element` 参数不存在；缺盘不造 / 孤儿不动 / 冲突整批零写盘 | 接口面留白 / 无可用契约（工具描述面） |
| `useArchiApiCheck` | `packages/desktop/src/views/architecture/hooks/use-archi-api-check.ts` | 修改（签名不变） | `export function useArchiApiCheck(root: string \| null): ArchiApiCheckState` | 返回 `ArchiApiCheck` 新形状（三键）；触发纪律逐字不变 | 接口面留白 / 无可用契约 |
| `extractItemSnippet` | `packages/desktop/src/views/architecture/lib/interface-snippet.ts` | 修改（行为、签名不变） | `export function extractItemSnippet(source: string, kind: SurfaceItemKind, name: string): string \| null` | pattern 改 native（Rust op 在 `pub trait Ops` 块内；TS `export declare`）；`functionAlias` 删除 | 接口面留白 / 无可用契约 |
| `surfaceGroups` | `packages/desktop/src/views/architecture/lib/surface-items.ts` | 修改（行为、签名不变） | `export function surfaceGroups(asset: ArchiInterfaceAsset, usage: SurfaceUsage): SurfaceGroup[]` | 仍读四数组（来源换协议声明集）；`categories` 随删 | 接口面留白 / 无可用契约 |
| `interfaceItemDetail` / `formatSchemaType` / `resolveRefTarget` | `packages/desktop/src/views/architecture/lib/interface-detail.ts` | 删除 | — | 整件退役（schema 第二解析面） | 零命中 |

### 类型定义

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ProtocolAddress` | `crates/core/archi/src/api/format.rs` | 新增 | `{ fqn: String, path: PathBuf, rel: String }`——收录集条目（`rel` = repo 相对 POSIX 串，经 `display` 同源产出） | 接口面留白 / 无可用契约（crate 内面） |
| `ArchiElement.api`（字段） | `crates/core/archi/src/dto.rs` | 修改 | `Option<String>` 三态（`None` = 省略由 `entry` 派生 / `Some("none")` / `Some(路径)`）；`ArchiElementBrief.api` 同形 | 接口面留白 / 无可用契约 |
| `ArchiApiRef` | `dto.rs` | 修改 | `{ contract_path: Option<String>, api_path: Option<String> }`（两字段，在盘才给串）；`status` / `schema_path` / `generated_path` 离场 | 接口面留白 / 无可用契约 |
| `ArchiInterfaceAsset` | `dto.rs` | 修改 | 字段面：`path`（协议地址，在盘才给串）/ `present` / `bytes`（协议文件）/ `ops` / `classes`（Rust 空数组）/ `types` / `reexports` / `abstract`（协议版措辞）/ `reexported_as`（祖先协议 reexport 别名）；**`categories` 删除** | 接口面留白 / 无可用契约 |
| `ArchiReexportAlias` | `dto.rs` | 不变（形状） | `{ name: String, element: String, alias: String }`；来源换协议 reexport（一跳别名才成条目；无则空数组） | 接口面留白 / 无可用契约 |
| `ArchiApiCheck` | `dto.rs` | 修改 | `{ meta: ArchiApiMeta, unformatted: Vec<String>, orphaned: Vec<String> }`（三键；`mismatched` / `missing` 离场） | 接口面留白 / 无可用契约 |
| `ArchiApiMeta` | `dto.rs` | 不变 | `{ tool_version, common_digest }` 两字段（`commonDigest` 语义随 D-3 换源） | 接口面留白 / 无可用契约 |
| `ArchiApiFindingKind` | `crates/core/archi/src/drift/report.rs` | 修改（12 值） | `apiEntryMissing` / `apiUnexpected` / `apiUnfulfilled` / `apiUndeclared` / `apiRelationMismatch` / `apiShadowing` / `apiNestedCrossCrate` / `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `docMissing` / `apiMissing`；`ALL: [Self; 12]` | 接口面留白 / 无可用契约 |
| `ArchiApiFinding` | `drift/report.rs` | 不变 | `{ kind, category, element, target, message, occurrences }` 逐字不变 | 接口面留白 / 无可用契约 |
| `FixScope` | `drift/report.rs` | 修改（九值） | `Schema` → **`Api`**（线词 `api`）；值序与层归属不变 | 接口面留白 / 无可用契约 |
| `ApiStatus` | `dto.rs` | 删除 | 二值枚举与 `ALL` 退休；`api` 换 `Option<String>` | 零命中（bindings / 前端 / crate 源） |
| `DiagnosticKind` | `dto.rs` | 修改（名） | `EntryOutsidePath` → **`OutsidePath`**（线词 `outsidePath`）；`ALL` 仍 11 值；`path` / `entry` / `api` 三字段同词分指 | 接口面留白 / 无可用契约 |
| `BootstrapDrafts` / `CommonRule` / `ArtifactDiff` / `Contract` / `ContractOp` / `EmitTarget` / `OpReexport` | `api/**` | 删除 | 随 schema / 生成器 / 三差退役（`lib.i.rs` 类型段同批清，C14） | 零命中 |
| `ApiSnapshot` | `api/mod.rs` | 修改 | 字段换面（协议声明集取代 schema / contract 面；`protocols` / `protocol_rel` / `symbols` / `doc_present` / `wired` 五表——`wired` 是 D-8 并入与 S1 `protocolUnlinked` 的单点事实）；`load_contracts` 产出 | 接口面留白 / 无可用契约（crate 内面） |
| `ApiCheckInput<'_>` | `api/mod.rs` | 修改 | 字段换面（协议声明集 + 依赖事实 + 收录集射程）；`check` 入参 | 接口面留白 / 无可用契约（crate 内面） |
| `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`（字段） | `crates/core/archi/src/lib.i.rs`（协议类型段）+ `resolve.rs`（投影面） | 修改 | 三资产面换协议面：`ResolveGaps.schemas` / `.generated` → `.protocols: Vec<String>`（五数组 `unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets.schema` / `.generated` → `.protocol: ResolveAsset`；`ResolveAssetFiles.schema` / `.generated` → `.protocol: Vec<ResolveAssetFile>`；元素缺口类别名 `schema` / `generated` → `protocol` | 接口面留白 / 无可用契约 |
| `ArchiApiCheckState` | `views/architecture/hooks/use-archi-api-check.ts` | 不变（形状） | `{ check: ArchiApiCheck \| null, loading: boolean, error: string \| null, refresh: () => void }` | 接口面留白 / 无可用契约 |
| `ArchiModuleState` | `views/architecture/hooks/use-archi-module.ts` | 不变（形状） | `{ detail, slice, rollup, loading, error }`（`detail.api` 换两字段） | 接口面留白 / 无可用契约 |

<!-- 配置：本变更零配置键变化——`crates/core/config/config.schema.json`（`KNOWN_KEYS` / `TestFramework` 镜像）与工作区 `.dev-team/config.json` 逐字不动（`Backend.Core.Config` 是禁止修改模块）；`crates/core/archi/src/drift/config.rs` 的 `checks` 封闭集 21 → 22 是校验词表随动（无新增键、无默认值），入 C6 与文件表，不入本表；架构域 `.dev-team/architecture/config.json` 的 `ignore` 末尾追加一条过渡期豁免（D-9）是**值面数据**（`element` / `checks` / `reason` 既有字段，零新键），归 `### 无归属` 表，不入本表。 -->

## 数据模型 (Data Model)

**零持久化结构改动**（无库表）；持久化资产三类，规则换面如下。

### 模型声明（`.dev-team/architecture/graph/model/*.toml`，**本变更恰一处登记定稿**：D-10 ① 删 `AgentRuntime→Core.Archi` 的 `apis` 一名 `ApiStatus`，已落盘）

| 字段 | 形态 | 语义 | 校验 |
|---|---|---|---|
| `api` | 三态字符串（省略 / `"none"` / repo 相对源文件路径） | 省略 = 由 `entry` 派生默认协议地址（`<入口目录>/<入口主干>.i.<ext>`）；`"none"` = 显式标记尚未定义 i 文件（零判据）；路径 = 显式协议地址 | 形态 `invalidValue`（空串 / 无扩展名 / `..` / 盘符 / 数组 / `"declared"` 并列三态与四扩展名 `rs/ts/tsx/js/jsx`）；落位 `OutsidePath`（**仅 `path` 非空时判**：显式 `api` ∈ `path`、`entry` ∈ `path`——`path` 空时无覆盖范围可越，放行并由漂移 `apiWithoutPath` warn 承接，**D-11**）；唯一 `duplicatePath`（跨元素协议地址唯一，含显式与派生撞车）；`api = "none"` 而 i 文件在盘 ⇒ `apiUnexpected`；`entry = "none"` ∧ `api` 省略 ⇒ 静默 |

- `api` 省略且 `entry` 缺失 / `"none"` ⇒ 派生不出协议地址 ⇒ 静默（D24；30 个前端元素零 `outsidePath` / 零 `apiMissing`）。
- 本仓存量：两处 `api = "none"`（`Backend.Tools.ExportBindings` / `Desktop.GeneratedBindings`）字面不变；其余元素省略 `api`（语义换为「由 `entry` 派生」）。
- **D-11 空 `path` 语义**：I4 落位判据（`entry` / 显式 `api` ∈ `path`）以 `path` 非空为前置；`path` 空 ∧ 有协议地址 ⇒ 装载放行、漂移 `apiWithoutPath` 一条 warn（occurrence = 协议地址 + `line = 0`，对所有 kind 一致；`noPath` 按 kind 分档照旧）；`path` 空元素不进 12 判据（零 `apiFindings`）。本仓 6 个空 `path` composite 均无 `entry` 值 / `api` 值 ⇒ 零 `apiWithoutPath`。

### 协议文件（`.i.rs` / `.i.ts`，手写真相）

| 面 | 规则 |
|---|---|
| 地址 | TOML `api`（显式）或 `entry` 派生（默认）；随入口同级（`<入口目录>/<入口主干>.i.<ext>`）；协议 MUST NOT 落 `<archi_models_dir>` |
| Rust 声明面 | `pub trait Ops` 方法（async 写 `-> impl Future<Output = T> + Send`，实现侧 `async fn`）+ `impl Ops for ()` 见证（`super::…` 转发）+ `pub struct/enum/type` + `pub use …::X;`；非 `pub` = 内部 |
| TS 声明面 | `export declare function/const/class`（成员显式 `public`，constructor 不写 `public`）+ `export interface/type` + `export type { X } from './y.i'`；`Promise<T>` 表 async；不写 `export` = 内部 |
| 头注释块 | `// >>> archi-protocol-header —— … >>>` / `// <<< archi-protocol-header <<<` 标记围栏；块内文本 = `api/format.rs` 常量切片（`{fqn}` / `{entry}` / `{stem}` 槽位）；`format_source` 幂等替换：有标记整段替换（含两行标记）/ 无标记 prepend + 空行 / start 多处或缺 end 或 end 在 start 前 ⇒ `ApiError::Contract` |
| 收功集 | `protocol_addresses(root)`（纯核心 `addresses_of(root, elements)`，**D-12**）：跳过 `path` 空 / `api = "none"` / 派生不出；只刷在盘文件（缺盘不造）；盘上不在收录集的 `.i.*` 不改不删（`orphaned` 列报）；`load_contracts` 的协议装载清单同源（两闸射程 = 收录集 ∩ 在盘） |
| 语法 / 命名 | `verify_protocol`：语法（`syn::parse_file` / oxc `Parser`，`ApiError::Syntax`）+ 命名（`ApiError::Contract`） |
| 旧 `<叶段>.schema.json` | 停读停写（死文件，不删，D26）；不进任何判据 / 对账 / 检索语料 |

### 判据词表与档位（报告面零字段变化，`version` 仍 5）

| # | kind（线词） | category | 档位 | 判什么 |
|---|---|---|---|---|
| 1 | `apiEntryMissing` | `entry` | warn | 无可用 `entry`（`Undeclared` / `Invalid`）；`entry = "none"` 零 finding |
| 2 | `apiUnexpected` | `entry` | error（Contradiction） | `api = "none"` 而协议地址上 i 文件在盘 |
| 3 | `apiUnfulfilled` | `contract` | error（有代码）/ warn | 协议声明有、实现导出无（旧 `apiMissing` 改名） |
| 4 | `apiUndeclared` | `contract` | warn | 实现导出了、协议没声明（只报非 Function） |
| 5 | `apiRelationMismatch` | `relation` | error | relation `apis` / `types` 名字不在目标元素协议公共面（目标无协议地址跳过） |
| 6 | `apiShadowing` | `reexport` | error | 父协议与子元素协议声明的类型名集交集非空 |
| 7 | `apiNestedCrossCrate` | `nesting` | error | 嵌套元素父子跨 crate（读 `path`） |
| 8 | `protocolForeignDep` | `protocol` | error | 协议 `use` / `import` 指向非协议文件（R1a）；射程 = 收录集；pair 面 |
| 9 | `protocolUndeclaredDep` | `protocol` | error | 协议 `use` 到 `(目标元素, 名字)` 不在 relation `apis ∪ types`（R1b）；射程 = 收录集；pair 面 |
| 10 | `protocolUnlinked` | `protocol` | warn | 软性继承缺失（S1 use/接线 · S2 见证 · S3 构造面认领）；元素锚点、逐元素至多一条、同词分指 |
| 11 | `docMissing` | `doc` | warn | 派生 `<叶段>.md` 不在盘 |
| 12 | `apiMissing` | `api` | warn | 应有协议地址而 i 文件不在盘（旧 `schemaMissing` 腾位） |

- `checks` 封闭集 = `ArchiDriftKind::ALL`（10 值）+ `ArchiApiFindingKind::ALL`（12 值）= **22 值**；arity 表随实测（单元素 / 成对）。
- `passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空`；`status == errors ⟺ passed == false` 恒成立；`unformatted` 非空只提示、不动 `passed`。

### 线面（IPC / agent 工具）

| 类型 | 字段（wire） | 语义 |
|---|---|---|
| `ArchiElement` | `api: string \| null`（+ 其余字段不变） | 三态投影 |
| `ArchiApiRef` | `{ contractPath: string \| null, apiPath: string \| null }` | 文档路径 / 协议地址（各在盘才给串） |
| `ArchiInterfaceAsset` | `{ path, present, bytes, ops, classes, types, reexports, abstract, reexportedAs }` | 协议面四数组（协议声明集）；无 `categories` |
| `ArchiApiCheck` | `{ meta: ArchiApiMeta, unformatted: string[], orphaned: string[] }` | 两列事实（零写盘） |
| `ArchiApiWriteOutcome` | `{ written: string[], unchanged: string[] }` | 形状不变（`archi_api_format` 出参） |
| `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`（`archi_resolve` 出参字段） | `ResolveGaps.protocols: string[]`（旧 `schemas` / `generated` 离场）；`ResolveAssets.protocol` / `ResolveAssetFiles.protocol`（旧 `schema` / `generated` 离场） | 三资产面换协议面（缺口类别名 `protocol`；`archi_resolve` 的缺口与资产落点读数随协议面换形） |
| `DiagnosticKind` 线词 | 11 值（`outsidePath` 换 `entryOutsidePath`） | 结构诊断 |

## 路由 / API 设计 (Route / API Design)

IPC 命令面（`Backend.Shell`，Tauri `invoke`，无 HTTP / auth；命令数 **7** 不变）：

| 命令 | 输入 | 输出 | 变更 |
|---|---|---|---|
| `archi_api_format` | `{ root: string }` | `ArchiApiWriteOutcome`（`written` / `unchanged`） | **新增（换名接位）**：按 TOML 收录集刷规则管道（R0 头注释块）；只增只改、从不删、缺盘不造；结构错 / 语法错 / 坏块 ⇒ `Err` 零写盘；**唯一写命令** |
| `archi_api_generate` | — | — | **删除**（`archiApiGenerate` 零命中） |
| `archi_api_check` | `{ root: string }` | `ArchiApiCheck { meta, unformatted, orphaned }` | **改**：出参三键（`mismatched` / `missing` 离场） |
| `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` | 不变 | 不变（`archi_module` 的 `detail.api` 与 `element.api` 类型随 DTO 换面；`archi_drift` 报告的 `apiFindings` 词表换代） | 零签名改动（`archi_api_format` 只在 `incremental` 前端路径出现） |

Agent 工具面（工具名不变；参数 / 响应形状随面）：

| 工具 | 变更 |
|---|---|
| `archi_contract` | `action` 封闭一值 `format`（`bootstrap` / `generate` 退役 ⇒ `is_error` 点名合法值）；`element` 参数不存在；响应 `{ written, unchanged, conflicts }`；描述五句 |
| `archi_check` | `artifacts` 换 `{ unformatted, orphaned }`（与 IPC 同源）；`apiErrors` / `apiWarnings` 分槽随 12 值；`CheckError::Syntax` 承接协议语法错 |
| `archi_element` | `api` 参数描述换三态散文（`ApiStatus::ALL` 退休） |
| `write` / `edit`（内建） | 写闸射程 = `<主干>.i.rs` / `<主干>.i.ts`（文件名判据）；判据 = 语法 + `verify_protocol`（单文件）；回执「协议已校验」；跨文件留轮末 `archi_check` |

## 依赖 (Dependencies)

### 运行时依赖

- **零新增**（`core/archi` 只用既有 `syn` / oxc `Parser` / `serde` / `specta` / `sha2` 等；`infra/*` 零新 crate；前端只用既有 React / `@/components/ui` / 既有 `read_file` 通道）。
- 既有依赖用途：`syn`（Rust 语法 / 协议声明集 / `verify_protocol`）、oxc `Parser`（TS 同面）、`specta` + `serde`（DTO 出线）、`BTreeMap` / `BTreeSet`（确定性序）、`sha2`（`commonDigest`，D-3）。

### 构建 / 测试依赖

- `pnpm run bindings:export`：重生 `bindings.ts` / `bindings.zod.ts` 并自检（C13；前置于前端 C12）——生成物零手改。
- `archi_check` / `archi_api_check`：轮末判定与对账读数（12 判据 / `unformatted` / `orphaned`）；`archi_contract(action = "format")` 首次刷写头注释不在本 change 数据面（D26，Q-5）。
- `cargo check` / `cargo clippy`（已接线 2 份协议按 D-2 编译干净）；`pnpm check`（`vp check` + `knip`，`knip.json` 的 `ignore: ["src/**/*.i.ts"]` 保留）。
- 无新增第三方依赖。`archi_contract(action = "generate")` **不再调用**（随工具退役）；`DESKTOP_GOLDEN_REWRITE=1` 只用于金样重录（C6 语料）。

## 待决问题 (Open Questions)

- **Q-1（裁决缺口 · 需补 delta）· `desktop-change-orchestration` 与 `desktop-workflow-write-face`**：proposal 风险把「`ApiGenerate` 步与 `ArtifactGenerateRunner` 的处置」交设计相位裁决后「同批补这两份 delta」。本设计已裁 **D-1**（改指 `archi_api_format`，名字与形状不变；仅 doc / 未装配文案 / 步注释换口），但本 change 的 `specs/` 未含这两份能力 spec。**待办**：同批补写两份 delta——① `desktop-change-orchestration`「ApiGenerate 步接线与确定性生成」条：语义换「协议格式整理（`archi::api::format::plans` → `write_artifacts`），零产出是成功，写盘单点不变」；② `desktop-workflow-write-face`：`StepNode::ApiGenerate` 的步名 `api_generate` 与序列位置不变，仅语义描述换口。若用户不愿补 delta，替代路径是**整步退役**（删 `StepNode::ApiGenerate` / `ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` / `LocalArtifactGenerate` 与两张相位表的两处 `StepDefinition`）——牵动 `Backend.Core.Orchestration.{Port,Steps,Run}` 的形状（与 proposal「沿用：形状不变」冲突）与三份能力 spec，需另开裁决。本设计按 D-1 落笔。
- **Q-2（已裁决 · 用户已批最小夹具例外）· 禁改模块 `Desktop.Views.Changes` 的夹具必改**：`packages/desktop/src/views/changes/change-detail-view.test.tsx` 的 `moduleDetailOf` 与 `interfaceAsset()` 夹具在 DTO 换形后 **tsc 必红**——`api: { status: 'none', contractPath: null, schemaPath: null, generatedPath: null }` 对 `ArchiApiRef { contractPath, apiPath }` 是 excess property + 缺 `apiPath`；`categories: {}` 对 `ArchiInterfaceAsset` 是 excess property；`ARCHI_ELEMENTS` 的 `api: 'declared' as const` 语法上仍是 string（可编译）但语义已退役。`Desktop.Views.Changes.Flow` 目录 30 文件全量零旧键命中（预计零改动）。`Desktop` 侧的同类夹具（`src/app.test.tsx`）在本变更清单内（`Desktop` 允许改）。**用户裁决（已批）**：允许对 `change-detail-view.test.tsx` 做**最小夹具例外**（只改 `api` 两字段 / 删 `categories` / `api: 'declared'` 换 `null`，不改任何断言）——已按此落盘（`tasks.md`「实现相位补记（回溯重做）」记明「Q-2 裁决例外（用户批准的最小夹具例外）」）。该文件属禁改模块，**不入变更清单**，只在 `### 禁止修改文件` 与本条登记。
- **Q-3（口径）· `commonDigest` 的摘要源**：**D-3** 定为 `api/format.rs` 两段头注释常量 + 规则标识的 `sha256`，`parse_common` 与 `api/common.json` 一并退役。若用户要求保留 `common.json` 原样（仅删 `emit` 的消费）作摘要源，则 C5 的 `api/common.json` 行改「零改动」，`ApiMeta.common` / `schema_uri` 的保留与否一并待确认（本设计按 D-3 落笔）。
- **Q-4（口径）· 已接线 2 份 `.i.rs` 的改法**：**D-2** 定为 A 形态重写（`pub trait Ops` + `impl Ops for ()` + 清退役符号 + 对齐新 DTO 形状）。若希望更小改法（例如只删编译不过的 `const _` 见证、保留 `pub type` 形态）：则两元素恒 1 条 S2 `protocolUnlinked`（warn，读数从 23 变 25）、`ApiStatus` / 旧词仍残留于 `lib.i.rs`（与 AC-8「`ApiStatus` 零命中」在 crate 源内冲突），且 `.i.rs` 与手写真身「同名同形」的既有遮蔽前提继续腐蚀——**推荐 D-2**，此问留作确认。
- **Q-5（读数预期）· `unformatted` / `orphaned` 的实现后读数**：25 份既有 `.i.rs` 的头注释块均未刷（D26 不首次刷）⇒ 实现落地后本仓 `unformatted` 非空（属预期提示，不动 `passed`）；`orphaned` 视盘上是否存在不在收录集的 `.i.*` 而定（以实测为准）。若希望基线归零，需在 change 之外跑一次 `archi_api_format`（数据面动作）。
- **Q-6（读数变化 · 需用户知悉 · 用户裁决已落 D-9）· `suppressed` / 存量桶随词表换代**：① `apiRelationMismatch` 的存量 suppressed 多数指向前端元素（`api = declared` 但 schema 留白）——新口径「目标无协议地址（`api = none` / `path` 空 / 派生不出）跳过不报」下，30 个无 `entry` 前端元素无协议地址 ⇒ 这批 suppressed 条目**不再有生产者**（`suppressed` 条数自然下降；`config.json` 的 `ignore` 除 D-9 那一条外零改动）；② 旧 `schemaMissing` 桶（21）归零、旧 `apiMissing` 桶归 `apiUnfulfilled`、`apiRefMissing` / `apiConstructorDeclared` 桶归零；③ 新增 `protocolUnlinked`（未接线 23 元素各 1 条 S1，warn）与两条协议闸（实测为准）；④ `apiUndeclared` 因协议文件不再进实现导出集与手写 `pub type` 进读数（spec 明示「本批不补数据」，实测计数写入 change 报告）。**过渡期 ignore 裁决（D-9）**：旧桌面端二进制（变更前构建）读新工作树时按旧词表把 `Backend.Core.Archi` 旧 `.schema.json` 的死类型报成 error 档（`reports/archi/20261223T1250098088191Z.json` / `20261223T1451187031761Z.json`），用户裁决落「最小数据面」——只在 `.dev-team/architecture/config.json` 的 `ignore` 末尾追加**唯一**一条单元素锚点过渡期豁免（`element = "Backend.Core.Archi"`、`checks = ["apiMissing"]`，reason 写明回收条件）；相位锁只锁 `graph/model/**` 与 `models/**`，`config.json` 不在锁内。其余 35 份 `.schema.json` / 模型 / 契约资产仍零改动。以上均在实现期按 `archi_check` 实测写入 `reports/` 与基线表，本设计不预冻结数字；**除 D-9 那条外**，存量 `ignore` 的回收/清理**不在本变更**（数据面），如需清理属后续 change。
- **Q-7（裁决缺口 · 需补 delta）· `desktop-archi-model` 的 I4 句缺「`path` 非空」前置**：**D-11** 把 I4 的 `entry` / 显式 `api` 落位判据前置定为 `path` 非空（`path` 空 + 协议地址 ⇒ 装载放行 + `apiWithoutPath` warn，才与 `desktop-archi-drift` 的四条 Scenario「模型装载成功 + `passed = true`」自洽）；现 `specs/desktop-archi-model/spec.md` 的 I4 表句（「违反即停摆」）与「I4 的扩面」段未写该前置，且 `desktop-archi-model` 的「I4 / I7 / I8 / I9 停摆四例」Scenario 未覆盖空 `path`。**待办**：归档合并前在该 delta 的 I4 行 / 扩面段各补一句「`path` 空时 `entry` / 显式 `api` 不判落位（无覆盖范围可越）——由漂移 `apiWithoutPath`（warn）承接」，并把「空 `path` + `entry` 越界」从停摆例中划出。本设计按 D-11 落笔。
- **Q-8（文本修订 · AC-11 口径）· 数据面冻结的措辞以 D-10 为准**：proposal 的 AC-11「模型声明文件逐字不动 / 25 份既有 `.i.rs` 不重写（除已接 2 份）」在 D-10 下修订为带**两条最小例外**的口径（模型 `AgentRuntime→Core.Archi` 的 `apis` 删 `ApiStatus` 一名，已落盘；`src/lib.i.rs` 两行 op 名对齐，实现相位落盘）；其余数据面（35 份 `.schema.json`、模型其余内容、22 份 `.i.rs`、`.md`、`config.json` 除 D-9 一条）仍零改动。归档前若需同步 proposal / spec 文本，按本条改写 AC-11 的括注即可（不改变验收语义）。

### 回溯重做补记（旧规则合规轮 · 用户裁决）

- **用户裁决**：本仓当前桌面端运行的是**旧生成器**（读 `.schema.json` 产 `.i.rs`）——「想改 `lib.i.rs` 就重写 `.schema.json`；schema 覆盖不了的规则可录豁免」。据此协议面改按**旧规则生成物形态**落地（`pub type <F> = fn(…)` + `const _: <F> = super::<name>;` 见证 + `$defs` 类型副本），不再取 A 形态（`pub trait Ops` / `impl Ops for ()`）。
- **数据面（覆盖 D-26 的「不写」）**：`Backend/Core/Archi.schema.json` 与 `Backend/Shell.schema.json` 两份随新契约重写（`archi_api_generate` → `archi_api_format` 等，详见 `tasks.md`「实现相位补记（回溯重做 · 旧规则合规轮）」）；其余 33 份 `.schema.json` 零改动、零删除；模型声明 / `.md` 仍零改动。
- **与 AC-1 的口径差**：A 形态 `pub trait Ops` / `impl Ops for ()` 不在本轮验收面（`naming::verify_protocol` 的语法 + 命名闸仍按 AC-1 契约实现并保留）。
