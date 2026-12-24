# 测试设计: retire-schema-json-for-native-protocol

> **输入**: `proposal.md`（AC-1…AC-11、`### 涉及模块` 11 组 + `### 禁止修改模块` 4 组、变更范围、风险）、`design.md`（C1–C14、D-1–D-14、Q-1…Q-8（含回溯重做裁定 D-10…D-14：登记定稿与 `src/lib.i.rs` 两行对齐、空 `path` 的装载期 / 漂移判据语义、`addresses_of` 收录集单点、AC-10 复述禁针、`verify_protocol` 顶层自由 fn 命名闸）、`### 契约资产与接口面处置（接口面留白 / 无可用契约）`、变更清单 11 模块 + `### 无归属` + `### 禁止修改文件`、`### 公共函数 / API` 与 `### 类型定义` 两表、数据模型、路由 / API 设计、依赖）、12 份 delta spec（`desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-model` / `desktop-archi-drift` / `desktop-archi-agent` / `desktop-archi-contract-panel` / `desktop-archi-canvas` / `desktop-archi-gate` / `desktop-ipc-type-bindings` / `desktop-agent-execution` / `desktop-phase-prompts` / `repo-archi-model`，各含 `#### Scenario:` 与 `## Module Contract`）、`tasks.md`（阶段 0–14，含交接测试面清单）。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 协议载体换面（`.schema.json` 整件退役 → 包原生语言协议 `.i.rs` / `.i.ts`，地址由 TOML `api` 三态 / `entry` 派生）+ 判据词表 12 值换面 + 双集合抽取 + `archi_api_format` 对账管线 + 写闸语法 / 命名 + 写盘单点换源 + 出线 DTO / 前端 / 绑定换面 + 提示词与知识语料换口径。**契约资产本相位零落盘**（不写 `.schema.json` / `.md` / `.i.*`），**拓扑零改动**，**数据面几近零改动**（D26；裁决例外三条：**D-9** `.dev-team/architecture/config.json` 的 `ignore` 末尾追加一条单元素过渡期债务豁免 `Backend.Core.Archi` / `["apiMissing"]`；**D-10 ①** 模型登记定稿 `03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus` 一名（本相位已落盘，diff 恰一行）；**D-10 ②** `packages/desktop/src-tauri/src/lib.i.rs` 两行 op 名对齐（实现相位）；其余 22 份 `.i.rs` 逐字不动（D25 经 D-10 修订））。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/infra/archi` / `crates/infra/agent` / `crates/core/workflow` / `crates/core/orchestration` / `src-tauri/src`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载；断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`crates/core/archi` 无 `tempfile` dev-dep，用 `std::env::temp_dir()` 自建 RAII `TempDir`，`crates/infra/agent` 用 `tempfile::TempDir`；源码自证用 `include_str!`（先剔 `//` / `///` / `//!` 起首行再计数）；`crates/core/archi/tests/{vocabulary_test,golden_test}.rs` 为集成面（金样只经 `DESKTOP_GOLDEN_REWRITE=1` 重录）。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`：`vite-plus/test`（`vp test`）——`describe` / `it` / `expect` / `vi` 自 `vite-plus/test` 导入，`@testing-library/react` + jsdom；测试文件与源同目录、后缀 `*.test.ts` / `*.test.tsx`（`describe` / `it` 中文标题）。Tauri IPC（`@tauri-apps/api/core` 的 `invoke`）是**进程边界**替身（`vi.mock('@tauri-apps/api/core', …)` + `vi.hoisted`，按命令名分发）；组件查询只用 `data-testid` / `data-*`；`lib/ipc-contract.test.ts` 以 `readFileSync` + 生成物 zod schema 断言形状与键序。测试文件扩展名 `.ts` / `.tsx`。
> **契约资产核对（`design.md` 变更清单，模块模式；`archi_detail` 实测）**:
> - `design.md` 明记**本相位零契约资产落盘**：不写 `.schema.json` / 模块文档 `.md` / `.i.*`；35 份存量 `.schema.json` 留盘为**死文件**（停读停写、不进任何判据 / 对账 / 检索语料，D26）；`.dev-team/architecture/models/**/<叶段>.md` 零改动（D33）；模型声明 `.dev-team/architecture/graph/model/*.toml` 除 **D-10 ①** 的登记定稿（`03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus` 一名，本相位已落盘、diff 恰一行）外逐字不动（AC-11 经 D-10 / Q-8 修订）。
> - `Backend.Core.Archi`：**接口面处置 = 接口面留白 / 无可用契约**（`design.md` `### 契约资产与接口面处置（接口面留白 / 无可用契约）`；本相位不写 `.schema.json`，接口载体换原生协议文件 `lib.i.rs`、属实现相位源码面）。`archi_detail` 存量读数：`Archi.schema.json` 在盘可解析非空（197 599 B，**11 op / 166 `$defs` 具名类型**，`properties` 56 键）——**旧载体（停读停写，D26）**，其 op / 类型描述变更前的旧接口，不作新增 / 修改条目的契约证据；测试面按过程 3 / 4b 退回 `design.md` 公共 API 表本组 + 类型定义表本组 + 修改文件表 + C1–C6 / C14；旧载体 11 op 现状面在 `#### 待测功能` 逐条登记（标「旧载体（停读停写）」）。模块文档 `Archi.md` 在盘（27 681 B / 287 行），本相位不更新。回溯重做裁定落本模块：**D-12** `addresses_of` 纯核心 + `load_contracts` 表驱动（两闸射程由构造恒等收录集）；**D-14** `verify_protocol` 顶层自由 fn 一律拒（无体 `fn f();` 归 `Syntax`）；**D-11** `outside_path()` 的 `entry` / `api` 两支以 `!element.path.is_empty()` 为前置、`apiWithoutPath` 替换为可达断言。
> - `Backend.Infra.ArchiRuntime`：**接口面留白 / 无可用契约**（`design.md` 处置表；本相位不写 `.schema.json`）。`archi_detail` 存量读数：`ArchiRuntime.schema.json` 在盘（2 510 B，1 op `file_stem` / 2 具名类型 `LocalArchiCheck` / `LocalArtifactGenerate`）——**旧载体（停读停写）**；`design.md` 公共 API / 类型定义两表**零本组行**；测试面取 `design.md` 修改文件表 + C8 + spec。`ArchiRuntime.md` 在盘（6 840 B）。
> - `Backend.Infra.AgentRuntime`：**接口面留白 / 无可用契约**（`design.md` 处置表：旧载体退役、本相位不写 `.schema.json`、无出线 DTO 键变化、工具描述面随动）。`archi_detail` 存量读数：`AgentRuntime.schema.json` 在盘（17 654 B，9 op / 10 具名类型）——**旧载体（停读停写）**；`design.md` 公共 API 行 `integrations::archi_contract`（agent 工具，修改）不在其 op / 具名类型中（design 记「工具描述面随动，非出线 DTO」）；测试面取 `design.md` 公共 API + 修改文件表 + C10 + spec；旧载体 9 op 现状面在 `#### 待测功能` 逐条登记（标「旧载体（停读停写）」）。回溯重做补记：`compose.rs` / `compose_test.rs` / `lib.rs` / `sdk/runner.rs` / `sdk/protect/reason.rs` / `sdk/protect/reason_test.rs` 入变更清单（doc / 政策句 / 锁面陈述文案随动，零形状零行为）；**D-13** 判定 `archi-knowledge.md` 句干面禁针 + 名字面留（实现侧须知唯一来源归 `api/format.rs` 头注释常量）。
> - `Backend.Shell`：**接口面留白 / 无可用契约**（`design.md` 处置表：旧载体退役、本相位不写 `.schema.json`、命令面出线 DTO 以 `design.md`「类型定义」+ 实现相位 `bindings:export` 再生为真值）。`archi_detail` 存量读数：`Shell.schema.json` 在盘（101 736 B，74 op / 28 具名类型）——**旧载体（停读停写）**；`design.md` 新增 `archi_api_format` / 删除 `archi_api_generate` / `archi_api_check` 出参三键形变均不在旧 schema；测试面取 `design.md` 公共 API + 修改文件表 + C9 + spec；旧载体 74 op 现状面在 `#### 待测功能` 逐条登记（标「旧载体（停读停写）」）。回溯重做补记：**D-10 ②** `packages/desktop/src-tauri/src/lib.i.rs` 两行 op 名对齐（`ArchiApiGenerate` → `ArchiApiFormat` / `super::archi_api_generate` → `super::archi_api_format`，实现相位；其余 22 份 `.i.rs` 逐字不动）；`commands/{change_flow,exec,env}/mod.rs` 三行 doc 随动；`src/lib_test.rs` 新增 `all_commands` 登记守卫（用例内容归测试相位）。
> - `Backend.Core.Workflow`：**接口面留白 / 无可用契约**（`design.md` 处置表；无出线 DTO 键变化、提示词文本面随动）。`archi_detail` 存量读数：`Workflow.schema.json` 在盘（85 489 B，9 op / 77 具名类型）——**旧载体（停读停写）**；`design.md` 公共 API / 类型定义两表**零本组行**；测试面取 `design.md` 修改文件表（9 份 prompt md / `write/phase_table.rs` / `state.rs`）+ C11 + spec；旧载体 9 op 现状面在 `#### 待测功能` 逐条登记（标「旧载体（停读停写）」）。
> - `Backend.Core.Orchestration.Port`：**接口面留白 / 无可用契约**（`design.md` 处置表；形状逐字不变）。`archi_detail` 存量读数：`Port.schema.json` 在盘（38 399 B，0 op / 34 具名类型）——**旧载体（停读停写）**；`design.md` 修改意图 `内部实现`（`port.rs` 仅 doc 注释，类型与签名逐字不变）但 **`port_test.rs` 段界锚随动为 design 明列**（`/// 契约生成缝` → `/// 协议格式整理缝`）⇒ **模块级章节（既有断言随动 + 既有回归，不新设行为用例）**；原「无测试变更」口径经回溯重做修订（见 `## 不可测试项 4`）。
> - `Backend.Core.Orchestration.Steps`：**接口面留白 / 无可用契约**（`design.md` 处置表；形状逐字不变、仅未装配文案换口）。`archi_detail` 存量读数：`Steps.schema.json` 在盘（2 450 B，3 op / 1 具名类型）——**旧载体（停读停写）**；`design.md` 修改意图 `内部实现`（仅未装配文案换口；`steps_test.rs` needle 随动为 design 明列）⇒ 模块级章节承接断言随动 + 既有回归（不新设行为用例）。
> - `Backend.Core.Orchestration.Run`：**接口面留白 / 无可用契约**（`design.md` 处置表；形状逐字不变）。`archi_detail` 存量读数：`Run.schema.json` 在盘（5 169 B，2 op `walk_run` / `new_run_id` / 2 具名类型 `StoreRunHistory` / `StoreSnapshot`）——**旧载体（停读停写）**；`design.md` 修改意图 `内部实现`，但 **`run/walker.rs` 文案换口与 `run/walker_test.rs` needle 随动为 design 明列**（`.schema.json` 死指代与「契约生成」措辞换「协议格式整理 / 协议文件或模型声明」口径，D-1）⇒ **模块级章节（既有断言随动 + 既有回归，不新设行为用例）**；原「零文件改动 / 无测试变更」口径经回溯重做修订（见 `## 不可测试项 4`）。
> - `Desktop.Views.Architecture`：**接口面留白 / 无可用契约**（`design.md` 处置表：`api = declared` 且 schema 留白在盘，本相位维持留白、不写 schema）。`archi_detail` 存量读数：`Desktop/Views/Architecture.schema.json` 在盘但**留白**（436 B，0 op / 0 具名类型，`abstract = 「接口面留白（schema 在盘且无 op / 无类型）」`）——旧载体（停读停写）；入口**未声明**（`resolvedEntry.absence = "undeclared"`、`path = null`）⇒ 文件级（被迫降级）；测试面取 `design.md` 公共 API / 类型定义 + 修改文件表 + 文件公开导出 + spec。回溯重做补记：`lib/surface-usage.ts` 入变更清单（doc 注释换协议口径，行为与签名逐字不变）⇒ 文件级章节数 11 → 12。
> - `Desktop.GeneratedBindings`：`api = none`（显式无接口面；`design.md` 处置表「`api = none` 显式；非留白非缺失」）+ `entry = "none"`（显式无入口，`absence = "disabled"`）⇒ 文件级（降级）；测试面取 `design.md` 修改文件表两行（生成物）+ `desktop-ipc-type-bindings` 场景。
> - `Desktop`：**接口面留白 / 无可用契约**（`design.md` 处置表：`Desktop.schema.json` 不在盘；`api` 缺省且无 `entry` ⇒ 派生不出协议地址 ⇒ 静默，D24）。`archi_detail` 存量读数：`Desktop.schema.json` **不在盘**（`assets.interface.present = false`）——无有效契约；入口**未声明**（`absence = "undeclared"`）；修改意图 `内部实现`（只动载荷语料守卫与夹具，公开面不变）——但 3 份既有测试须随 DTO 换形机械随动（`ipc-contract.test.ts` 归 `Desktop.GeneratedBindings` 两章；`ipc.test.ts` / `app.test.tsx` 按文件级降级两章登记），不新设行为用例。
> - `### 无归属`：`.dev-team/architecture/graph/model/*.toml` 仅 **D-10 ①** 登记定稿一行改动（`03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus`，本相位已落盘）且无单元测试落点；`models/**/<叶段>.md` / 35 份 `**/*.schema.json` / `packages/desktop/package.json`（实现相位 `version` patch +1）零行为改动，无测试单元（见 `## 不可测试项 5`）；`.dev-team/architecture/config.json` **唯一改动（D-9，用户裁决）**：`ignore` 末尾追加一条单元素锚点过渡期豁免（`element = "Backend.Core.Archi"` / `checks = ["apiMissing"]` / `reason`）——无独立测试单元，其守卫断言落 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行（见 `## 不可测试项 5` / `12`）；契约资产不另立章节。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - **契约处置结论（与 `design.md` `### 契约资产与接口面处置（接口面留白 / 无可用契约）` 一致）**：11 个涉及模块中 **10 组 = 接口面留白 / 无可用契约**，`Desktop.GeneratedBindings` = **`api = none`（显式无接口面）**。`design.md` 明记本相位零契约资产落盘（不写 `.schema.json` / `.md` / `.i.*`）；盘上存量 `.schema.json` 一律是**旧载体（停读停写，D26）**——其 op / 具名类型描述变更前的旧接口，与 `design.md`「公共函数 / API」「类型定义」两表的新增 / 修改条目双向不一致属预期：**design 侧** 新增 / 修改条目（`protocol_addresses` / `addresses_of`（D-12 纯核心） / `format_source` / `plans` / `artifact_check` / `verify_protocol`（D-14 收紧：顶层自由 fn 一律拒） / `api_rel` / `api_path` / `archi_api_format` / `archi_api_check` 三键出参 / `integrations::archi_contract` 封闭动作面 / `ArchiElement.api` / `ArchiApiRef` 两字段 / `ArchiInterfaceAsset` 无 `categories` / `ArchiApiCheck` 三键 / `ArchiApiFindingKind` 12 值 / `FixScope::Api` / `DiagnosticKind::OutsidePath` / 三条协议判据 / D-11 空 `path` 语义（`outside_path` 前置 `path` 非空、`apiWithoutPath` 可达） / D-13 知识禁针等）在旧 schema 无对应 op / 具名类型；**旧载体侧** 退役条目（`ApiStatus` / `ArtifactDiff` / `BootstrapDrafts` / `Contract` / `ContractOp` / `EmitTarget` / `OpReexport` / `CommonRule` / `schema_path` / `schema_rel` / `schema_fqn` / `validate_schema` / `bootstrap` / 旧 `archi_api_generate` 等）在 `design.md` 均标删除 / 零命中。⇒ 按过程 3 / 4b：**`MUST NOT` 用旧载体静默生成用例；测试面退回 `design.md` 现行设计（公共 API 表 / 类型定义表 / 修改文件表 / C1–C14）**，接口面缺口点名登记 `## 不可测试项 1`；旧载体 `assets.interface` 读数仅在模块级章节 `#### 待测功能` / `#### 用例` 按「旧载体（停读停写）」现状面逐条登记（不构成新增 / 修改条目的契约证据）。
> - `Desktop.Views.Architecture`（留白）/ `Desktop`（缺失）/ `Desktop.GeneratedBindings`（`api = none`）无有效契约 ⇒ 测试面退回 `design.md` 公共 API 表 / 类型定义表 / 修改文件表 / 文件公开导出；缺口登记 `## 不可测试项 1` / `2` / `3`。
> - 本相位**未以 grep 源码导出声明或生成物（`.i.*` / `bindings.ts` / `bindings.zod.ts`）替代契约面取数**；生成物只在**用例观察面**被读（`readFileSync` / `include_str!` / 响应 JSON）。
> **覆盖读数（`archi_detail`，11 组与 `design.md` 对齐说明一致）**：`Backend.Core.Archi` = `./packages/desktop/src-tauri/crates/core/archi/`；`Backend.Infra.ArchiRuntime` = `./packages/desktop/src-tauri/crates/infra/archi/`；`Backend.Infra.AgentRuntime` = `./packages/desktop/src-tauri/crates/infra/agent/`；`Backend.Shell` = `./packages/desktop/src-tauri/src/`；`Desktop.Views.Architecture` = `./packages/desktop/src/views/architecture/`；`Desktop.GeneratedBindings` = `./packages/desktop/src/types/generated/`；`Backend.Core.Workflow` = `./packages/desktop/src-tauri/crates/core/workflow/`；`Desktop` = `./packages/desktop/src/`；`Backend.Core.Orchestration.Port` = `./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs` + `port_test.rs`；`Backend.Core.Orchestration.Steps` = `steps.rs` + `steps_test.rs`；`Backend.Core.Orchestration.Run` = `./packages/desktop/src-tauri/crates/core/orchestration/src/run/`。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（package，修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写，`## 不可测试项 1`）⇒ 测试面取 `design.md` 公共 API 表本组（含 `resolve` / `search` / `edge_facts`）+ 类型定义表本组（含 `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`）+ 修改文件表 + C1–C6 / C14；**D-8**：已接线元素协议类型声明并入实现导出集（`load_contracts` 装配面）；**D-12** 收录集单点 `addresses_of` + `load_contracts` 表驱动；**D-14** `verify_protocol` 顶层自由 fn 一律拒；**D-11** `outside_path` 的 `path` 非空前置 | **模块级（恰一个章节）** | 入口同级 `…/core/archi/src/lib_test.rs`（改 + 新）+ 既有 sidecar（`parse/toml_test.rs` / `model_test.rs` / `graph_test.rs` / `resolve_test.rs` / `search_test.rs` / `diff_test.rs` / `suggest_test.rs` / `tree_test.rs` / `edit/*_test.rs` / `api/paths_test.rs` / `api/mod_test.rs` / `api/check_test.rs` / `api/extract/*_test.rs` / `scan/*_test.rs` / `dto_test.rs` / `drift/*_test.rs` / `tests/vocabulary_test.rs` / `tests/golden_test.rs`） |
| `Backend.Infra.ArchiRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写，本批零接口 diff）+ 测试面取 `design.md` 修改文件表 + C8 + spec | **模块级（恰一个章节）** | 入口同级 `…/infra/archi/src/lib_test.rs` + `api_artifacts_test.rs` + `runner_test.rs` + `report_test.rs` |
| `Backend.Infra.AgentRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写，`integrations::archi_contract` 等无对应，`## 不可测试项 1`）⇒ 测试面取 `design.md` 公共 API 表 + 修改文件表 + C10 + spec；**D-13** 知识禁针（句干面禁 / 名字面留） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs` + `sdk/tools_test.rs` / `sdk/mount_test.rs` / `sdk/archi_tool_test.rs` / `sdk/archi_drift_view_test.rs` / `sdk/preclose_test.rs` / `sdk/runner_test.rs` / `archi_knowledge_test.rs` / `compose_test.rs` / `sdk/protect/reason_test.rs` |
| `Backend.Shell`（module，修改意图 `修改行为`） | `packages/desktop/src-tauri/src/lib.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写，`archi_api_format` / `archi_api_generate` 删除 / `archi_api_check` 形状无对应，`## 不可测试项 1`）⇒ 测试面取 `design.md` 公共 API 表 + 修改文件表 + C9 + spec；**D-10 ②** `src/lib.i.rs` 两行 op 名对齐 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs` + `…/src/commands/archi/mod_test.rs` + `…/src/bindings/mod_test.rs` |
| `Backend.Core.Workflow`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写，本批零接口 diff）；`design.md` 公共 API / 类型定义两表本组零行 ⇒ 测试面取 `design.md` 修改文件表 + C11 + spec | **模块级（恰一个章节）** | 入口同级 `…/core/workflow/src/lib_test.rs` + `…/core/workflow/src/write/phase_table_test.rs` |
| `Backend.Core.Orchestration.Steps`（module，修改意图 `内部实现`） | `packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写）；形状不变（仅未装配文案换口）；`steps_test.rs` needle 随动为 design 明列 ⇒ 模块级章节承接断言随动 + 既有回归，不新设行为用例 | **模块级（恰一个章节）** | 入口同级 `…/core/orchestration/src/steps_test.rs` |
| `Backend.Core.Orchestration.Port`（module，修改意图 `内部实现`） | `packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写）；`port.rs` 仅 doc 注释、类型与签名逐字不变；`port_test.rs` 段界锚随动为 design 明列 ⇒ 模块级章节承接既有断言随动 + 既有回归，不新设行为用例 | **模块级（恰一个章节；既有断言随动）** | 入口同级 `…/core/orchestration/src/port_test.rs` |
| `Backend.Core.Orchestration.Run`（module，修改意图 `内部实现`） | `packages/desktop/src-tauri/crates/core/orchestration/src/run/mod.rs`（path 有值、`absence = null`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体 schema 在盘 = 停读停写）；形状逐字不变（`run/walker.rs` 文案换口、`walker_test.rs` needle 随动为 design 明列，D-1）⇒ 模块级章节承接既有断言随动 + 既有回归，不新设行为用例 | **模块级（恰一个章节；既有断言随动）** | 入口同级 `…/core/orchestration/src/run/walker_test.rs`（+ 既有 `run_history_test.rs` / `snapshot_test.rs` 回归锚） |
| `Desktop.Views.Architecture`（module，修改意图 `修改行为`） | **未声明**（`path = null`、`absence = "undeclared"`、`problem = 未声明 entry`） | **接口面留白 / 无可用契约**（`design.md` 处置表；旧载体留白 schema 在盘 = 停读停写，0 op / 0 类型）⇒ **无有效契约**；测试面取 `design.md` 公共 API（`useArchiApiCheck` / `extractItemSnippet` / `surfaceGroups` / 删除 `interfaceItemDetail` 等）+ 类型定义（`ArchiApiCheckState` / `ArchiModuleState`）+ 修改文件表 + 文件公开导出 + spec | **文件级（被迫降级）：12 章**（含 `lib/surface-usage.ts`） | 按源同目录同主干（见各章 heading） |
| `Desktop.GeneratedBindings`（module，`entry = "none"`、`api = none`） | 显式无入口（`path = null`、`absence = "disabled"`） | 无接口面（`api = none`）⇒ 测试面取 `design.md` 修改文件表两行 + `desktop-ipc-type-bindings` 场景 | **文件级（降级；显式无入口）：2 章** | `packages/desktop/src/types/generated/bindings.ts` → `packages/desktop/src/lib/ipc-contract.test.ts`；`bindings.zod.ts` → 同 |
| `Desktop`（package，修改意图 `内部实现`） | **未声明**（`path = null`、`absence = "undeclared"`） | **接口面留白 / 无可用契约**（`design.md` 处置表；`Desktop.schema.json` 不在盘，`api` 缺省且无 `entry` ⇒ 静默，D24）；公开面未变（只动载荷语料与夹具）⇒ 3 份既有测试随动：`ipc-contract.test.ts` 归 `Desktop.GeneratedBindings` 两章右侧；`ipc.test.ts` / `app.test.tsx` 文件级两章（断言随动，不新设行为） | **文件级（降级；既有断言随动）：2 章** | `packages/desktop/src/lib/ipc.ts` → `packages/desktop/src/lib/ipc.test.ts`；`packages/desktop/src/app.tsx` → `packages/desktop/src/app.test.tsx` |
| `### 无归属` | — | 无 | **无测试单元**（模型 TOML 仅 **D-10 ①** 登记定稿一行（`03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus`，本相位已落盘）/ 35 份 `.schema.json` / `models/**/*.md` / `package.json` 零行为改动；`.dev-team/architecture/config.json` 唯一改动 D-9（`ignore` 末尾一条单元素锚点过渡期豁免）——无独立测试单元，守卫断言落 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行，见 `## 不可测试项 5` / `12`） | — |

> **测试面与落点的唯一表达**: 入口已声明且有测试变更的模块（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Backend.Core.Workflow` / `Backend.Core.Orchestration.Steps` / `Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.Run`）**各恰一个**模块级章节，各章右侧首项均为入口同级测试文件（`Archi` / `ArchiRuntime` / `AgentRuntime` / `Shell` / `Workflow` 为 `lib_test.rs`；`Steps` 为 `steps_test.rs`；`Port` 为 `port_test.rs`；`Run` 为 `run/walker_test.rs`——`run/mod_test.rs` 不在盘、不为凑落点新建，见 `## 不可测试项 3` 说明）；`Desktop.Views.Architecture`（入口未声明）、`Desktop.GeneratedBindings`（`entry = "none"`）、`Desktop`（入口未声明）**零模块级章节**，按文件级章节（左侧写源文件路径）登记；本变更**无「无测试变更」模块**——`Backend.Core.Orchestration.Port` / `.Steps` / `.Run` 虽为 `内部实现` / 形状不变，但 design 修改文件表明列既有断言随动，落各自模块级章节承接既有断言随动 + 既有回归（不新设行为用例，见 `## 不可测试项 4`）。模块内文件（`api/format.rs` / `api/naming.rs` / `api/check.rs` / `api/paths.rs` / `api/extract/**` / `parse/toml.rs` / `model.rs` / `graph.rs` / `edit/**` / `scan/**` / `dto.rs` / `drift/**` / `lib.rs` / `lib.i.rs` / `commands/archi/mod.rs` / `commands/mod.rs` / `commands/{change_flow,exec,env}/mod.rs` / `src/lib.i.rs` / `sdk/*.rs` / `compose.rs` / `sdk/protect/reason.rs` / `prompts/*.md` / `write/phase_table.rs` / `state.rs` / `steps.rs` / `port.rs` / `run/walker.rs` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`；删除文件（`interface-detail.ts` + test、`api/{schema,contract,render,diff}.rs` 与 `emit/**` 及其 `*_test.rs`、`api/common.json`）不纳入被测范围（`## 不可测试项 6`）。
> **降级说明（合法状态，不是终态）**: `Desktop.Views.Architecture` 入口未声明 ⇒ 零模块级章节、12 个源文件级章节（含 `lib/surface-usage.ts`）；`index.ts` 是目录导出面事实、**不是**模型 `entry`，MUST NOT 据此推定模块级单元（建议补入口见 `## 不可测试项 2`，本相位 MUST NOT 自行补模型声明）。`Desktop.GeneratedBindings` 的 `entry = "none"` 是模型显式声明（`absence = disabled`）⇒ 同样文件级（`## 不可测试项 3`）。`Desktop` 组虽记 `内部实现`，但 3 份既有测试必须随新 DTO 换形机械随动（否则 tsc / 断言即红），按文件级降级登记随动、不新设行为用例。本变更不属 test-only 补测（公开面有新增行为）；「无测试变更」组经回溯重做清零——`Backend.Core.Orchestration.{Port,Steps,Run}` 的既有断言随动落各自模块级章节（`## 不可测试项 4`）。
> **范围越界面**: proposal `### 涉及模块` 列 11 组（含 `Desktop`，`packages/desktop/src/` 覆盖，与 `design.md` 对齐说明一致）；`Desktop` 按 `archi_resolve` 读数如实登记为文件级随动两章（`ipc.ts` / `app.tsx`），不扩成新测试面；`### 禁止修改模块` 4 组（`Backend.Core.Foundation` / `Desktop.Views.Changes` / `Desktop.Views.Changes.Flow` / `Backend.Core.Config`）零测试单元（`## 不可测试项 10`；`change-detail-view.test.tsx` 的 Q-2 最小夹具例外**已获用户批准并落盘**——只改夹具不改断言、仍属禁改模块、不入变更清单）。
> **取数面边界**: 待测功能派生源只到 `design.md`「公共函数 / API」与「类型定义」两表、修改文件表、C1–C14、`### 公共函数 / API` 的删除行与 `### 类型定义` 的删除行（与模块内面行为条目）；文件级章节另可取文件公开导出（仅前端源文件，且不 grep 模块级契约面）。**用例条件**取 `design.md`（C1–C14、D-1–D-14（含回溯重做 D-10…D-14：登记定稿与 `src/lib.i.rs` 两行对齐、D-11 空 `path` 语义、D-12 `addresses_of` 单点、D-13 复述禁针、D-14 顶层自由 fn 一律拒）、Q-1–Q-8、数据模型、路由 / API、风险）与 12 份 delta spec 的 `#### Scenario:`；接口定义（存量旧 schema）只作**旧载体现状**核对，不作为新增 / 修改条目的待测功能取数面——模块级章节 `#### 待测功能` 内另按「旧载体（停读停写）」标号逐条登记 `archi_detail` `assets.interface` 的 op 现状面（回归口径，与 design 声明不冲突）。**迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面、同批随动或退役删除）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**: `正向` / `边界` / `异常` / `回归`。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 11 条 AC（AC-1…AC-11）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **协议形态与原生约束**：Rust 协议 = `pub trait Ops`（方法 `-> impl Future<Output = T> + Send`）+ `impl Ops for ()` 见证 + `#[path = "<入口主干>.i.rs"] pub mod api_gen;` 接线；TS 协议 = `export declare function/const/class`（成员显式 `public`、constructor 不写 `public`）+ `satisfies typeof apiGen.<名>` 见证 + `import type * as apiGen from './x.i'`；全仓三条约定之外零新增约定；`naming::verify_protocol` 对负向形态（trait 名非 `Ops`、有 `fn` 无 `pub trait Ops`、文件内重名、TS `declare async` / 缺 `public`）逐条 Err 且零落盘 | `Backend.Core.Archi`（模块级：`api/mod_test.rs` 的 `verify_protocol` 行 / `lib.i.rs` 重写行 / `lib_test.rs` 出口面行）；`Backend.Infra.AgentRuntime`（模块级：`sdk/tools_test.rs` 写闸行）；`Backend.Infra.ArchiRuntime`（模块级：`lib.i.rs` 行 / `runner_test.rs` 编译面回归）；`Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 协议约定逐名在场行）；**D-14**（`verify_protocol` 顶层自由 fn 一律拒：有 `pub trait Ops` + 顶层自由 fn 带体 ⇒ `Contract`；顶层无体 `fn f();` ⇒ `Syntax`；`impl Ops for ()` 带体方法不误报）落 `Backend.Core.Archi` 章 `verify_protocol()` 行 |
| AC-2 | **红线可机械判**：`protocolForeignDep`（协议 `use`/`import` 指向非协议文件）与 `protocolUndeclaredDep`（`use` 到 `(目标元素, 名字)` 不在 relation `apis ∪ types`）两闸 error 档、落 pair 面、射程 = TOML 收录集内的 i 文件（盘上非收录集 `*.i.*` 零 finding）；两闸与 `archi_api_format` 共用 `api::format::protocol_addresses(root)` 单点（源码内零第二份遍历）；R2′ 由写闸 + 抽取器（协议声明集不读实现文件）+ 编译期共同守 | `Backend.Core.Archi`（模块级：`api/check_test.rs` 两闸行 / `api/mod_test.rs` `protocol_addresses` 单点行 / `api/extract/*_test.rs` 双集合行 / `scan/*_test.rs` 读 `.i.*` 行）；`Backend.Infra.AgentRuntime`（模块级：`sdk/tools_test.rs` 写闸不判跨文件行）；`Backend.Infra.ArchiRuntime`（模块级：`lib.i.rs` 已接线编译干净行）；**D-12**：`api/mod_test.rs` 的 `addresses_of` / `load_contracts` 表驱动行（表内且在盘才读、`protocols` / `protocol_rel` 只来自该表、`load_contracts` 零 `paths::api_rel` 调用、两闸射程由构造恒等收录集） |
| AC-3 | **`api` 三态与越界 / 重复**：`parse/toml.rs` 的 `api` 接受省略 / `"none"` / 单条源文件路径三态（等价 `entry` 形态校验：`invalidValue`）；默认地址 = `generated_rel(entry, kind)`（`<入口目录>/<入口主干>.i.<ext>`）；`DiagnosticKind::OutsidePath` 覆盖 `path` / `entry` / `api` 三字段（`message` 必点名字段）、`ALL` 仍 11 值；两元素同协议地址 ⇒ `duplicatePath`（`message` 点名 `api` 槽）；`entry = "none"` ∧ `api` 省略 ⇒ 零 finding；本仓 30 个无 `entry` 前端元素零 `outsidePath` / 零 `apiMissing` | `Backend.Core.Archi`（模块级：`parse/toml_test.rs` 三态行 / `model_test.rs` 行 / `graph_test.rs` `outside_path` 与 `duplicate_path` 行 / `dto_test.rs` `DiagnosticKind` 行 / `api/paths_test.rs` `api_rel` / `api_path` / `generated_rel` 行 / `edit/warnings_test.rs` 行）；**D-11**：`graph.rs outside_path()` 的 `entry` / `api` 两支以 `!element.path.is_empty()` 为前置（`path` 空 + `entry` / 显式 `api` ⇒ 零 `OutsidePath`、装载放行；`path` 自身越界判据照旧）；本仓 30 元素读数见 `## 不可测试项 9` |
| AC-4 | **判据词表 12 值**：`ArchiApiFindingKind::ALL` 恰 12 值 = `apiEntryMissing` / `apiUnexpected` / `apiUnfulfilled` / `apiUndeclared` / `apiRelationMismatch` / `apiShadowing` / `apiNestedCrossCrate` / `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `docMissing` / `apiMissing`；`apiUndeclared` 只报非 Function、`apiUnfulfilled` / `apiMissing` 语义（旧 `apiMissing` / 旧 `schemaMissing`）；`apiConstructorDeclared` / `apiRefMissing` 在枚举 / `ALL` / `as_str` / 豁免键表 / 语料内零命中；`category` 八组（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`）无空组；`FixScope::Api`（线词 `api`）与 `api_fix_scope` 12 行穷尽对拍；`protocolUnlinked` 恒 warn（不抬 `passed`） | `Backend.Core.Archi`（模块级：`drift/report_test.rs` 12 值 / 12 行 / 档位行 / `api/check_test.rs` 八组与求值序行 / `drift/config_test.rs` 22 值行 / `tests/vocabulary_test.rs` 三面对拍行）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_drift_view_test.rs` 分槽行）；`Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 零旧词行） |
| AC-5 | **双集合抽取**：`scan` 不再跳过 `.i.*`；`extract` 产「实现导出集」（不含协议文件里的符号）与「协议声明集」（只读协议文件；Rust 读 `pub trait Ops` 方法 + `pub struct/enum/type`，TS 读 `export declare` + `interface/type`；`impl Ops for ()` / `satisfies` 记为见证）两集，同构 `ApiSymbol`；`#[path] mod api_gen` 不再让协议自证（`apiUnfulfilled` / `apiUndeclared` 对已接 2 份读数稳定）；本仓 25 份既有 `.i.rs` 读入后零新增元素间边（既有只有 `use std/serde`） | `Backend.Core.Archi`（模块级：`api/extract/mod_test.rs` / `rust_test.rs` / `ts_test.rs` 双集合行 / `scan/mod_test.rs` / `rust_test.rs` / `ts_test.rs` / `owner_test.rs` 行 / `lib.i.rs` 行 / `api/check_test.rs` 自证行 / **D-8**：`api/mod_test.rs` 的 `load_contracts()` D-8 并入三行（已接线元素非 Function 协议类型并入实现导出集；`pub trait Ops` 方法 / 见证 / 常量不并入；未接线不并入）+ `ApiSnapshot.wired` 行）；`Backend.Infra.ArchiRuntime`（模块级：`lib.i.rs` 行）；**D-12** `load_contracts` 表驱动 / `addresses_of` 单点行（见 AC-2）；本仓 25 份读数见 `## 不可测试项 9` |
| AC-6 | **`archi_api_format` 与对账**：`archi_api_format(root) -> Result<ArchiApiWriteOutcome, String>`（`archi_api_format_inner`）；agent 工具 `archi_contract(action = "format")`（动作封闭，`bootstrap` / `generate` 回 `is_error`）；`format_source` 规则管道现在只 R0（头注释块标记围栏），有标记整段替换 / 无标记 prepend / 坏块 `ApiError::Contract`，幂等（连续两次第二次 `written = []`、mtime 不动）；缺盘不造；`archi_api_check` 出参 `{ meta, unformatted, orphaned }`（`mismatched` / `missing` 零命中，`orphaned` 不删只报）；写盘单点仍只在 `crates/infra/archi/src/api_artifacts.rs`；`core/archi` 零 `fs::write` / 零 `std::process` | `Backend.Core.Archi`（模块级：`api/mod_test.rs` `format_source` / `plans` / `artifact_check` / `protocol_addresses` / 头注释常量 / 纯读盘自证行）；`Backend.Infra.ArchiRuntime`（模块级：`api_artifacts_test.rs` / `runner_test.rs` 行 / `lib_test.rs` 写盘单点行）；`Backend.Shell`（模块级：`commands/archi/mod_test.rs` 行）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_tool_test.rs` / `sdk/mount_test.rs` / `sdk/preclose_test.rs` 行）；`Desktop.Views.Architecture`（文件级：`components/dashboard/contract-panel.tsx` 章）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` / `bindings.zod.ts` 章）；`Backend.Core.Orchestration.Steps`（模块级：`steps_test.rs` 的 `ApiGenerate` 转发臂行 / 未装配文案随 D-1 改「协议格式 runner」口径） |
| AC-7 | **写闸与轮末检查**：`write` / `edit` 写闸射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（不读模型、不按 TOML 收录集判）；判据 = 语法（`syn::parse_file` / oxc `Parser`）+ 命名（`verify_protocol`）单文件，失败 `Err` 带 `file:line` 且零落盘；成功回执「协议已校验」；跨文件判据（`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `apiUnfulfilled` / `apiUndeclared` / `unformatted`）不在写闸执行，由 `archi_check` / `archi_api_check` 轮末报 | `Backend.Infra.AgentRuntime`（模块级：`sdk/tools_test.rs` 写闸全部行 / `sdk/mount_test.rs` 零旧回执行）；`Backend.Core.Archi`（模块级：`api/mod_test.rs` `verify_protocol` 行 / `api/check_test.rs` 两闸与轮末行） |
| AC-8 | **DTO / UI 换面**：`ArchiElement.api: Option<String>`（三态，`ApiStatus` 零命中）；`ArchiApiRef { contractPath, apiPath }`（`status` / `generatedPath` / `schemaPath` 零命中）；`ArchiInterfaceAsset` 四数组来自协议声明集、`categories` 零命中、`reexported_as` 改读祖先 i 文件或删；接口页不删：`interface-detail.ts` + test 删除、`interface-snippet.ts` pattern 改 native、`api-item-drawer` 删「属性 / 签名」页签；`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `archiApiFormat`、`archiApiGenerate` 零命中、`ArchiApiFindingKind` 12 值；`bindings/mod_test.rs` 清单守卫随动（`archiApiGenerate` 零命中射程 = bindings 产物 + 命令面 + 前端 + `src/lib.i.rs` 两行对齐后的协议面（D-10 ②）；不含其余 22 份逐字不动的既有协议 `.i.rs`） | `Backend.Core.Archi`（模块级：`dto_test.rs` / `lib_test.rs` / `api/mod_test.rs` `interface_asset` / `api_ref` 行）；`Backend.Shell`（模块级：`bindings/mod_test.rs` 清单守卫行 / `commands/archi/mod_test.rs` 行）；`Desktop.Views.Architecture`（文件级 12 章：`interface-snippet.ts` / `api-panel.tsx` / `api-item-drawer.tsx` / `contract-panel.tsx` / `architecture-node.tsx` / `use-archi-module.ts` / `use-archi-api-check.ts` / `surface-items.ts` / `surface-usage.ts` / `model-info.tsx` / `architecture-view.tsx` / `architecture-panel.tsx`）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` / `bindings.zod.ts` 章）；`packages/desktop/src/lib/ipc.ts` / `packages/desktop/src/app.tsx`（文件级两章） |
| AC-9 | **漂移 / 门禁 / 提示词**：`apiWithoutPath` 换锚（api 有地址 ∧ `path` 空，`message` 措辞改「i 文件」；**D-11**：`path` 空 + 协议地址 ⇒ 装载放行、`apiWithoutPath`（warn）可达——`model.warnings` 恰一条、零 `apiFindings`、`passed = true` / `status = warnings`）；`checks` 封闭集 22 值（删 `apiConstructorDeclared` / `apiRefMissing`、增 3 协议判据）且 arity 校验随动；`CheckError::Syntax` 承接协议文件语法错（schema JSON 不再是输入）；`desktop-archi-gate` 的 error 档成员、反馈取段 `FixScope::Api` 与 `schemaMissing` 改名随动；三份 planner prompt 与 `implementation-generator` 契约纪律句改为原生协议口径（`.schema.json` / `bootstrap` / `generate` 零死指代）；`repo-archi-model` 的契约资产面陈述改 `models/` 只住 `.md`、协议随入口同级 | `Backend.Core.Archi`（模块级：`drift/mod_test.rs` 换锚与 `Syntax` 行 / `drift/config_test.rs` 22 值与 arity 行 + `drift/config_test 本仓看护配置()`（D-9）行 / `drift/report_test.rs` 档位行 / `api/check_test.rs` 行 / `tests/vocabulary_test.rs` 行）；`Backend.Infra.ArchiRuntime`（模块级：`runner_test.rs` `FIX_HINT` 与 `Syntax` 行）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_drift_view_test.rs` / `sdk/preclose_test.rs` 行）；`Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 提示词行 / `state.rs` 口径行）；`repo-archi-model` 的 spec 口径见 `## 不可测试项 8`；`Backend.Core.Orchestration.Port`（模块级：`port.rs 协议格式整理缝 doc()` / `port_test.rs 段界锚随动()` 行 / `ArtifactGenerateRunner 形状回归` 回归行）；`Backend.Core.Orchestration.Steps`（模块级：`steps_test.rs` 未装配文案随动行 / `ApiGenerate` 转发臂回归行）；`Backend.Core.Orchestration.Run`（模块级：`run/walker_test.rs` 文案 needle 随动行）；**D-11 可达断言**落 `Backend.Core.Archi` 章 `drift/mod_test.rs` 行（空 `path` + 协议地址 ⇒ `structuralErrors` 空、`model.elements` 含该元素、`model.warnings` 恰一条 `apiWithoutPath`、`occurrences` = 协议地址 + `line = 0`、零 `apiFindings`、`passed = true` / `status = warnings`；「无协议地址零 `apiWithoutPath`」同批） |
| AC-10 | **知识分家与体量**：`archi-knowledge.md` 新增「协议写法」（Rust `trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9 踩坑点）且 `archi_knowledge_test.rs` 的骨架 / 全文体量锚按实测同批重冻；实现侧须知只出现在 `api/format.rs` 的两段头注释常量与 i 文件头注释（单一来源，MUST NOT 在知识里抄第二份；**D-13** 可实现判据：句干面禁、名字面留——`archi-knowledge.md` 只留作者须知 + 一句指路，禁针在知识全文零命中） | `Backend.Infra.AgentRuntime`（模块级：`archi_knowledge_test.rs` needle 与体量四数行）；`Backend.Core.Archi`（模块级：`api/mod_test.rs` 头注释常量与 `meta` 摘要源行 / `api/format.rs` 纯读盘自证行）；**D-13** 落 `Backend.Infra.AgentRuntime` 章 `archi_knowledge_test 体量重冻()` / `archi-knowledge.md 协议写法节()` 行（禁针零命中：`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196` / `super::…` 转发句 / `MUST NOT use 实现文件` / `MUST NOT import 实现文件` / `relation 的 apis ∪ types` 列名句 / 接线安装句 / `const _: T = x`；名字面逐名在场；体量四数按删句后实测**再次重冻**） |
| AC-11 | **数据面零改动与版本纪律**：35 份 `.schema.json` 一份不删、`models/**/<叶段>.md` 零改动、模型声明文件逐字不动（零新元素 / 零新边 / 零 `kind` / 零 `api` 补写）、25 份既有 `.i.rs` 不重写（除已接 2 份按编译需要的最小修复；**经 design Q-8 / D-10 修订**：另含 `src/lib.i.rs` 两行 op 名对齐与模型 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus` 一名两条最小例外，其余 22 份 `.i.rs` 逐字不动）、不新增 `#[path]` 接线；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动；`openspec/specs/desktop-archi-api` 等 delta 归档合并时不丢无关 requirement | 无直接测试单元（仓库 / 静态读数与人工对拍，见 `## 不可测试项 5` / `8`；**D-9**：`.dev-team/architecture/config.json` `ignore` 末尾一条单元素锚点过渡期豁免（`Backend.Core.Archi` / `["apiMissing"]`）——其守卫断言落 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行；**D-10 ①** `03-backend-infra.toml` 一行登记定稿（本相位已落盘）读数归 `## 不可测试项 5` / `7`；**D-10 ②** `src/lib.i.rs` 两行对齐归 `Backend.Shell` 章 `src/lib.i.rs 两行对齐()` 行；**Q-2 已批**最小夹具例外 `change-detail-view.test.tsx` 属禁改模块例外、不入变更清单 / 不设测试单元，见 `## 不可测试项 10`）；零改动反向锚旁证：`Backend.Core.Archi` 的 `tests/vocabulary_test.rs` 回归行与 `lib.i.rs` 行、`Backend.Shell` 的 `bindings/mod_test.rs` 清单守卫行 |

> **覆盖方式归处（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）**：
> - **AC-1** → `Backend.Core.Archi` 章的 `verify_protocol()`（含 **D-14** 顶层自由 fn 一律拒 / 无体 `fn f();` → `Syntax`）/ 头注释常量 / `lib.i.rs 协议重写()` 行；`Backend.Infra.AgentRuntime` 章 `写闸（write / edit）()` 行；`Backend.Core.Workflow` 章 `phase_table_test.rs 语料随动()` 行。
> - **AC-2** → `Backend.Core.Archi` 章的 `api/check.rs 两闸()` / `protocol_addresses()` / `addresses_of()`（**D-12** 纯核心） / `load_contracts()` 表驱动行 / `scan/mod.rs 读 .i.*()` / `api/extract 协议声明集()` 行 + 单点源码自证行；`Backend.Infra.AgentRuntime` 章写闸「不判跨文件」行。
> - **AC-3** → `Backend.Core.Archi` 章的 `parse/toml.rs api 三态解析()` / `graph.rs outside_path()`（含 **D-11** 空 `path` 前置行）/ `graph.rs duplicate_path()` / `api_rel()` / `api_path()` / `generated_rel()` / `DiagnosticKind` / `ArchiElement.api` / `edit warnings 六条()` 行。
> - **AC-4** → `Backend.Core.Archi` 章的 `ArchiApiFindingKind` / `FixScope` / `category_of()` / `api_fix_scope()` / `severity()` / `tests/vocabulary_test.rs 词表对拍()` / `drift/config.rs checks 封闭集 22()` 行；`Backend.Infra.AgentRuntime` 章 `archi_drift_view check_problems()` 行。
> - **AC-5** → `Backend.Core.Archi` 章的 `api/extract 实现导出集()` / `api/extract 协议声明集()` / `scan/rust.rs resolver 同源()` / `scan/owner.rs OwnerIndex 协议地址索引()` / `load_contracts()` 行（含 **D-8** 并入三行：已接线 Rust / 已接线 TS / 边界；**D-12** 表驱动行）与 `ApiSnapshot` 五表行；`Backend.Infra.ArchiRuntime` 章 `lib.i.rs 协议重写()` 行。
> - **AC-6** → `Backend.Core.Archi` 章的 `format_source()` / `plans()` / `artifact_check()` / `api/format.rs 头注释常量()` / `meta()` 行；`Backend.Infra.ArchiRuntime` 章 `api_artifacts::write_artifacts()` / `LocalArtifactGenerate::run()` 行；`Backend.Shell` 章 `archi_api_format()` / `archi_api_format_inner()` / `archi_api_check()` 行；`Backend.Infra.AgentRuntime` 章 `integrations::archi_contract（agent 工具）()` / `mount.rs archi_contract 描述五句()` 行；`Desktop.Views.Architecture` 的 `contract-panel.tsx` 章；`Desktop.GeneratedBindings` 两章；`Backend.Core.Orchestration.Steps` 章 `ApiGenerate` 转发臂行（D-1 步语义改指 `archi_api_format`，形状不变）；`Backend.Core.Orchestration.Run` 章 `walker.rs step_api_generate 文案()` 行（D-1 文案换口）；`Backend.Shell` 章 `src/lib.i.rs 两行对齐()` 行（**D-10 ②**）。
> - **AC-7** → `Backend.Infra.AgentRuntime` 章写闸行（射程 / 单文件判据 / 回执 / `edit` 候选正文 / 非协议路径零校验 / 不按收录集判）；`Backend.Core.Archi` 章 `verify_protocol()` 行。
> - **AC-8** → `Backend.Core.Archi` 章 DTO 行（`ArchiElement.api` / `ArchiApiRef` / `ArchiInterfaceAsset` / `ArchiApiCheck` / `ApiStatus` 删除 / `interface_asset 投影()`）；`Backend.Shell` 章清单守卫行 + `src/lib.i.rs 两行对齐()` 行（D-10 ②）；`Desktop.Views.Architecture` 12 章；`Desktop.GeneratedBindings` 2 章；`Desktop` 2 章。
> - **AC-9** → `Backend.Core.Archi` 章的 `apiWithoutPath 换锚()`（含 **D-11** 可达断言两行）/ `CheckError::Syntax 承接对象()` / `drift/config.rs checks 封闭集 22()` 行；`Backend.Infra.ArchiRuntime` 章 `FIX_HINT` 行；`Backend.Infra.AgentRuntime` 章 `收口自检（preclose）()` 行；`Backend.Core.Workflow` 章 9 份 prompt 行 + `phase_table.rs 步注释()` / `state.rs doc()` 行；`Backend.Core.Orchestration.Port` 章 `port.rs 协议格式整理缝 doc()` / `port_test.rs 段界锚随动()` 行；`Backend.Core.Orchestration.Steps` 章 `steps.rs 未装配文案()` 行；`Backend.Core.Orchestration.Run` 章 `walker.rs step_api_generate 文案()` 行。
> - **AC-10** → `Backend.Infra.AgentRuntime` 章 `archi-knowledge.md 协议写法节()` / `archi_knowledge_test 体量重冻()` 行（含 **D-13** 禁针 / 名字面 / 体量再次重冻）；`Backend.Core.Archi` 章 `api/format.rs 头注释常量()` 行（实现侧须知唯一来源）。
> - **AC-11** → 仓库 / 静态读数归 `## 不可测试项 5` / `8`；**D-9** 过渡期豁免的守卫断言归 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行；**D-10 ②** `src/lib.i.rs` 两行归 `Backend.Shell` 章 `src/lib.i.rs 两行对齐()` 行；零改动反向锚由 `Backend.Core.Archi` 的 `tests/vocabulary_test.rs 词表对拍()` 与 `Backend.Shell` 的 `bindings/mod_test 清单守卫()` 回归行承接。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/parse/toml_test.rs / packages/desktop/src-tauri/crates/core/archi/src/model_test.rs / packages/desktop/src-tauri/crates/core/archi/src/graph_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/search_test.rs / packages/desktop/src-tauri/crates/core/archi/src/diff_test.rs / packages/desktop/src-tauri/crates/core/archi/src/suggest_test.rs / packages/desktop/src-tauri/crates/core/archi/src/tree_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/warnings_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/layout_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/messages_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/owner_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api/format.rs` / `api/naming.rs` / `api/check.rs` / `api/paths.rs` / `api/mod.rs` / `api/extract/**` / `parse/toml.rs` / `model.rs` / `graph.rs` / `resolve.rs` / `search.rs` / `relation.rs` / `edit/**` / `scan/**` / `dto.rs` / `drift/**` / `lib.rs` / `lib.i.rs` 均为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（30 份，全部既有；`api/format.rs` 判定面用例落既有 sidecar `api/mod_test.rs` / `lib_test.rs`，无新 sidecar，见 design C4；`api/naming.rs` 的 `verify_protocol` 用例同落 `api/mod_test.rs`；语义随动的 sidecar 与回归锚并列为右列）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（`### 契约资产与接口面处置（接口面留白 / 无可用契约）`）；存量 `Archi.schema.json` 在盘可解析非空（11 op / 166 `$defs`）为**旧载体（停读停写，D26）**，不作新增 / 修改条目的契约证据（见文首与 `## 不可测试项 1`）⇒ 按过程 3 / 4b 测试面退回 **`design.md` 现行设计**：`### 公共函数 / API` 本组行（新增 / 修改 / 删除共 30 行，含 `addresses_of`（D-12 纯核心） / `resolve` / `search` / `edge_facts`）+ `### 类型定义` 本组行（16 行，含 `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`）+ 修改文件表逐文件行为面（C1–C6 / C14、数据模型「协议文件」「判据词表与档位」、路由 / API 设计）。MUST NOT 用旧 schema 的主键面生成用例，也不以 grep 源文件导出声明或生成物 `.i.rs` 替代取数；旧载体 11 op 现状面中，`resolve` / `edge_facts` 已升为本变更公共 API 修改行（见下公共 API 段，不再按旧载体回归口径）；其余 9 op（`is_identifier` / `is_fqn` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config` / `drift_fix_scope` / `api_fix_scope`）按「旧载体（停读停写）」回归口径逐条登记于本段 `#### 待测功能` / `#### 用例`。**用例条件**取 `design.md`（C1–C6、C14、D-1–D-14（含 D-11 / D-12 / D-14）、Q-3–Q-8、数据模型、风险）与 `desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-model` / `desktop-archi-drift` / `desktop-archi-gate` / `desktop-agent-execution` 六份 delta 的 `#### Scenario:`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/parse/toml_test.rs`（改 + 新） | `parse/toml.rs api 三态解析()`（三态接受 / `"declared"` 与四类值面拒收 / `ELEMENT_FIELD_NAMES` 七项同序）+ `ArchiElement.api`（解析产物侧） |
| `src/model_test.rs`（改） | `model.rs Element.api()`（`Element.api: Option<String>`、`ApiStatus` 删除） |
| `src/graph_test.rs`（改 + 新） | `graph.rs outside_path()` / `graph.rs duplicate_path()`（三字段越界 / 三对象重复 / `outsidePath` 线词 + **D-11** `path` 空 + `entry` / 显式 `api` ⇒ 零 `OutsidePath`（装载放行））+ `DiagnosticKind` 回归 |
| `src/resolve_test.rs`（改 + 新） | `resolve()`（三资产面换协议面：`ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol`；旧 `schemas` / `generated` 离场）+ `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles` 字段两态夹具 |
| `src/search_test.rs`（改 + 新） | `search()`（检索语料 = 在盘 `.md` ∪ 在盘协议 `.i.*`；`write_schema` 夹具换 `write_protocol`；旧 `<叶段>.schema.json` 离场） |
| `src/diff_test.rs` / `suggest_test.rs` / `tree_test.rs`（改） | `diff_test.rs / suggest_test.rs / tree_test.rs 夹具随动()`（`ApiStatus` 删除后 `Element.api` 换 `Option<String>` 夹具；`tree_test.rs` 重复入口停摆断言改「同入口两条」） |
| `src/edit/mod_test.rs` / `src/edit/warnings_test.rs`（改） | `edit warnings 六条()`（第 3–6 条换面 + 降噪不变式 + `upsert_warnings` 收 `&Model`）+ `api_rel` / `contract_path` 路径派生行 |
| `src/edit/layout_test.rs` / `src/edit/messages_test.rs`（回归锚） | 既有布局 / 报错文案断言原样复跑（`edit/*_test.rs` 随动面无回归） |
| `src/api/paths_test.rs`（改 + 新） | `api_rel()` / `api_path()` / `generated_rel()` / `schema_path` / `schema_rel` / `schema_fqn` 删除 / `ProtocolAddress` + `#[path]` basename 等值断言照旧 |
| `src/api/mod_test.rs`（改 + 新） | `protocol_addresses()` / `addresses_of()`（**D-12** 纯核心） / `format_source()` / `plans()` / `artifact_check()` / `verify_protocol()`（含 **D-14** 顶层自由 fn 一律拒 / 无体 `fn f();` → `Syntax`） / `api/format.rs 头注释常量()` / `api/format.rs 纯读盘自证()` / `load_contracts()`（含 **D-8** 已接线元素协议类型并入实现导出集行 + **D-12** 表驱动行）/ `api_ref()` / `api_ref_of()` / `findings()` / `meta()` / `display()` / `interface_asset 投影()` / `meta 摘要源()` / `schema_path` 等删除零命中 / `api::artifact_check` 删除行 + `ArchiApiRef` / `ArchiInterfaceAsset` / `ArchiApiCheck` / `ArchiApiMeta` / `ArchiReexportAlias` / `ApiSnapshot` / `ApiCheckInput` 投影侧行 |
| `src/api/check_test.rs`（改 + 新） | `check()` / `category_of()` / `api/check.rs 两闸()` / `api/check.rs protocolUnlinked()` / `api/check.rs apiRelationMismatch 取值域()` / `api/check.rs apiUndeclared / apiShadowing / apiUnexpected()` / `api/check.rs remedies()` / `api/check.rs 求值顺序()` |
| `src/api/extract/mod_test.rs` / `rust_test.rs` / `ts_test.rs`（改 + 新） | `api/extract 实现导出集()` / `api/extract 协议声明集()`（协议在盘 / 缺席两态；旧 schema 语料清理） |
| `src/scan/mod_test.rs` / `rust_test.rs` / `ts_test.rs` / `owner_test.rs`（改 + 新） | `scan/mod.rs 读 .i.*()` / `scan::is_generated_file_name()` / `scan::scan()` / `scan/rust.rs resolver 同源()` / `scan/owner.rs OwnerIndex 协议地址索引()` |
| `src/dto_test.rs`（改 + 新） | `ArchiElement.api` / `ArchiApiRef` / `ArchiInterfaceAsset` / `ArchiApiCheck` / `ArchiApiMeta` / `ArchiApiFindingKind` / `ArchiApiFinding` / `FixScope` / `ApiStatus` 删除 / `DiagnosticKind` / 退役类型删除零命中 / `ArchiReexportAlias` |
| `src/drift/report_test.rs`（改 + 新） | `ArchiApiFindingKind` 12 值 / `severity()` / `api_fix_scope()` / `FixScope` / 档位回归行 |
| `src/drift/config_test.rs`（改 + 新） | `drift/config.rs checks 封闭集 22()` + `drift/config_test 本仓看护配置()`（**D-9**：锚点恰一种形态 + 单元素锚点条目恰一条 `Backend.Core.Archi` / `["apiMissing"]`） |
| `src/drift/mod_test.rs`（改 + 新） | `drift/mod.rs apiWithoutPath 换锚()`（含 **D-11** 可达断言两行）/ `drift/mod.rs CheckError::Syntax 承接对象()` |
| `src/drift/fact_test.rs`（随动或回归锚） | `ApiCheckInput<'_>` 事实面字段换面（若共享则随动，零共享则既有断言原样复跑） |
| `src/lib_test.rs`（改 + 新） | `lib.i.rs 协议重写()` / `lib.rs 出口面收敛()` / 退役面零命中锚 + 既有解析 → AST → DTO 三段同源回归 |
| `tests/vocabulary_test.rs`（改 + 新） | `tests/vocabulary_test.rs 词表对拍()`（12 / 22 / 11 三面 + `category` 八组 + `ApiStatus` 第四面删除） |
| `tests/golden_test.rs`（改） | `tests/golden_test.rs 金样随动()` + `tests/corpus/drift 语料随动()`（金样经 `DESKTOP_GOLDEN_REWRITE=1` 重录） |

#### 待测功能

**公共函数 / API（`design.md` 公共 API 表本组行）**

- `protocol_addresses()`: TOML 收录集单点——遍历模型元素，跳过 `path` 空 / `api = "none"` / 派生不出；取显式 `api` 或 `entry` 派生；去重排序；两闸与 `archi_api_format` 共用（零第二份遍历）；实现为 `elements_of(root)?` + 纯核心 `addresses_of(root, &elements)`
- `addresses_of()`: 收录集纯核心（`pub(crate)`，D-12）——`protocol_addresses` 的循环体（零读模型）；`api/mod.rs::load_contracts` 据此 `fqn → ProtocolAddress` 表驱动协议装载（只对在表内且文件在盘的元素读协议文件；`protocols` / `protocol_rel` 只来自该表；`load_contracts` 不再调 `paths::api_rel`；`elements.is_empty()` ⇒ 表空 ⇒ 零装载）；两闸射程由构造恒等收录集 ∩ 在盘
- `format_source()`: 规则管道 `RULES`（现在只 R0 头注释块）；有标记整段替换（含两行标记）/ 无标记最前 prepend 一块 + 空行 / 坏块 `ApiError::Contract`；幂等
- `plans()`: 收录集 × `format_source` → 应写集（只含在盘；缺盘不造；`api = "none"` / 派生不出零出现）
- `artifact_check()`: `unformatted`（`format_source(原文) != 原文`）/ `orphaned`（盘上 `.i.*` 不在收录集，不删只报）两列；缺协议文件不进任何列
- `verify_protocol()`: 语法（`syn::parse_file` / oxc `Parser`）+ 命名（trait 名必须 `Ops` / **顶层自由 fn 一律拒（D-14：`syn::Item::Fn` 无论有无函数体 / 是否 `pub` / 是否已有 `pub trait Ops` 均 `ApiError::Contract`；顶层无体 `fn f();` 由 parser 先判 `ApiError::Syntax`）** / PascalCase·snake_case / TS 成员写 `public` 且 constructor 不写 `public` / 文件内不重名）；单文件、零模型
- `api_rel()`: 协议地址（显式 `api` 归一值，否则 `generated_rel(entry, kind)`；`api = "none"` / 派生不出 ⇒ `None`）
- `api_path()`: `root` 下的协议地址路径
- `generated_rel()`: 协议默认地址派生（`<入口目录>/<入口主干>.i.<ext>`，与旧生成物落点公式一字不差）
- `schema_path()` / `schema_rel()` / `schema_fqn()`（删除）: 随 schema 退役，零命中（`schema_fqn` 不设 1:1 继承，D-5）
- `validate_schema()`（删除）: 九道闸随 schema 退役，零命中
- `Contract::from_schema()`（删除）: `$defs` 解析退役，零命中
- `bootstrap()`（删除）: `bootstrap` 双草稿退役，零命中（「代码有、协议无」由 `apiUndeclared` 报）
- `render_all()` / `workspace_render()` / `compare()`（删除）: 生成面与三差整批退役，零命中
- `api::artifact_check()`（删除）: 职责迁 `format.rs`，旧模块路径零导出
- `load_contracts()`: 换读协议声明集（不再读 schema）；**协议装载清单由 `format::addresses_of(root, elements)` 表驱动（D-12）**——只对在表内且文件在盘的元素读协议文件（`protocols` / `protocol_rel` 只来自该表；`load_contracts` 不再调 `paths::api_rel`；空元素集 ⇒ 表空 ⇒ 零装载）；**已接线元素协议类型声明并入实现导出集（D-8）**——`wired` 为真（Rust 入口有 `#[path = "….i.rs"] mod api_gen;` / TS 入口有 `import type * as apiGen`）时把协议声明集里的**非 `Function`** 符号（`pub struct/enum/type` / `export interface/type` / `export declare class`）并入实现导出集；`pub trait Ops` 方法 / 见证 / 常量 MUST NOT 并入；未接线元素不并入；`ApiSnapshot` 字段随换（`protocols` / `protocol_rel` / `symbols` / `doc_present` / `wired` 五表）
- `api_ref()` / `api_ref_of()`: 两字段（`contractPath` / `apiPath`，在盘才给串）
- `findings()`: 12 值判据装配单点（`drift::check` 与 `archi_check` 共用）
- `category_of()`: 八组（`protocol` 新增、`api` 换名、`constructor` 删）
- `check()`: 12 值求值（并列段 / 实现段 / pair 锚点 + 两闸 + `protocolUnlinked`）
- `meta()`: `commonDigest` 摘要源换 format 规则资产（D-3）；`ArchiApiMeta` 两字段不变
- `display()`: 路径串归一小点（不变；收录集 / 对账两列同源）
- `severity()`: P1 六项恒 error（含两闸）；`apiUnfulfilled` P3；`protocolUnlinked` / `docMissing` / 新 `apiMissing` warn
- `api_fix_scope()`: 12 行穷尽对拍（`protocolForeignDep` / `protocolUnlinked` → `Api`；`protocolUndeclaredDep` → `RelationApis`）
- `scan::is_generated_file_name()`: 协议命名判据单点（写闸射程 / orphan / 收录集识别共用；不再用于跳过扫描）
- `scan::scan()`: 不再跳过 `.i.*`；协议 `use` / `import` 成为依赖事实
- `OwnerIndex::build()` / `owner_of()`: 协议地址索引（地址 → 元素直查）；删 strip-candidates 三候选并集与 `Owner::Ambiguous`
- `resolve()`: 三资产面换协议面——`ResolveGaps.protocols` 单数组（五数组 `unowned` / `paths` / `entries` / `docs` / `protocols` 键恒在场）、`ResolveAssets.protocol` / `ResolveAssetFiles.protocol` 单桶（`api_rel(element)` 派生路径 + 在盘事实）；元素缺口类别名 `schema` / `generated` → `protocol`；旧 `schemas` / `generated` / `schema` 离场
- `search()`: doc 检索语料第二条固定规则换协议文件（`api_rel` 归一路径在盘，与 `<叶段>.md` 两条固定规则并列）；旧 `<叶段>.schema.json` 离场（`.schema.json` 在盘不命中）
- `edge_facts()`: 删契约投影分支（`api::load_contracts` 查表与 `<C>Protocol` 伴生名映射随 `Contract` 面退役）；`drift::edge_used_for(&edges)` 直判（名字逐字比对，零重写）；边事实面与 `archi_trace edge` 形状不变

**类型定义（`design.md` 类型定义表本组行）**

- `ProtocolAddress`: `{ fqn: String, path: PathBuf, rel: String }`——收录集条目（`rel` = repo 相对 POSIX 串，经 `display` 同源产出）
- `ArchiElement.api`: `Option<String>` 三态（`None` = 省略由 `entry` 派生 / `Some("none")` / `Some(路径)`）；`ArchiElementBrief.api` 同形
- `ArchiApiRef`: `{ contract_path: Option<String>, api_path: Option<String> }`（两字段，在盘才给串）；`status` / `schema_path` / `generated_path` 离场
- `ArchiInterfaceAsset`: `path`（协议地址，在盘才给串）/ `present` / `bytes`（协议文件）/ `ops` / `classes`（Rust 空数组）/ `types` / `reexports` / `abstract`（协议版措辞）/ `reexported_as`（祖先协议 reexport 别名）；`categories` 删除
- `ArchiReexportAlias`: `{ name, element, alias }` 形状不变；来源换协议 reexport（一跳别名才成条目；无则空数组）
- `ArchiApiCheck`: `{ meta: ArchiApiMeta, unformatted: Vec<String>, orphaned: Vec<String> }`（三键；`mismatched` / `missing` 离场）
- `ArchiApiMeta`: `{ tool_version, common_digest }` 两字段不变（`commonDigest` 语义随 D-3 换源）
- `ArchiApiFindingKind`: 12 值（`apiEntryMissing` / `apiUnexpected` / `apiUnfulfilled` / `apiUndeclared` / `apiRelationMismatch` / `apiShadowing` / `apiNestedCrossCrate` / `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / `docMissing` / `apiMissing`）；`ALL: [Self; 12]`；`as_str` 同序
- `ArchiApiFinding`: `{ kind, category, element, target, message, occurrences }` 逐字不变
- `FixScope`: 九值（`Schema` → `Api`，线词 `api`）；值序与层归属不变
- `ApiStatus()`（删除）: 二值枚举与 `ALL` 退休；`api` 换 `Option<String>`（bindings / 前端 / crate 源零命中）
- `DiagnosticKind`: `EntryOutsidePath` → `OutsidePath`（线词 `outsidePath`）；`ALL` 仍 11 值；`path` / `entry` / `api` 三字段同词分指
- `BootstrapDrafts()` / `CommonRule()` / `ArtifactDiff()` / `Contract()` / `ContractOp()` / `EmitTarget()` / `OpReexport()`（删除）: 随 schema / 生成器 / 三差退役（`lib.i.rs` 类型段同批清）
- `ApiSnapshot`: 字段换面（协议声明集取代 schema / contract 面）：`protocols` / `protocol_rel` / `symbols` / `doc_present` / `wired` 五表——`wired` 是 D-8 并入与 S1 `protocolUnlinked` 的单点事实；`load_contracts` 产出
- `ApiCheckInput<'_>`: 字段换面（协议声明集 + 依赖事实 + 收录集射程）；`check` 入参
- `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`（字段）: 三资产面换协议面——`ResolveGaps.schemas` / `.generated` → `.protocols: Vec<String>`（五数组 `unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets.schema` / `.generated` → `.protocol: ResolveAsset`；`ResolveAssetFiles.schema` / `.generated` → `.protocol: Vec<ResolveAssetFile>`；元素缺口类别名 `schema` / `generated` → `protocol`

**模块内行为面（C1–C6 / C14 / 修改文件表）**

- `parse/toml.rs api 三态解析()`: 省略 / `"none"` / repo 相对源文件路径（四扩展名 `rs/ts/tsx/js/jsx`）；空串 / 无扩展名 / `..` / 盘符 / 数组 / `"declared"` ⇒ `invalidValue` 并列三态；`ELEMENT_FIELD_NAMES` 七项同序不变
- `model.rs Element.api()`: `Element.api: Option<String>`；`ApiStatus` 枚举删除
- `graph.rs outside_path()`: 一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `DiagnosticKind::OutsidePath`，`message` 必点名字段与越界值；停摆清空 `elements` / `relations`；**D-11：`entry` / `api` 两支以 `!element.path.is_empty()` 为前置**——`path` 空时元素不持有覆盖范围、不产 `OutsidePath`（归漂移 `apiWithoutPath` warn），`path` 自身越界（空串条 / 非同根）判据照旧
- `graph.rs duplicate_path()`: `duplicatePath` 第三对象 = 协议地址（显式 `api` 与 `entry` 派生撞车同判）；`message` 分指根 / 入口 / 协议地址并点名双方 FQN
- `edit warnings 六条()`: 第 3–6 条换面（`docMissing` 尾句换协议 / `format`；`apiUnexpected` 判 i 文件在盘；删除后 i 文件仍在盘；`duplicatePath` 增协议地址；路径派生走 `api_rel` / `contract_path`）；`upsert_warnings` 仍收 `&Model`；降噪不变式保留
- `api/extract 实现导出集()`: 排除协议文件（`.i.*` / `#[path] mod api_gen` 指向的文件）；既有入口闭包 / 成员与继承物化 / 环防 / 同元素约束逐字沿用
- `api/extract 协议声明集()`: 只读协议文件——Rust `pub trait Ops` 方法（`-> impl Future<…>` 判 async）/ `pub struct/enum/type` / `pub use …::X;` reexport / `impl Ops for ()` 见证；TS `export declare function/const/class`（有体实现函数不进声明集）/ `interface/type` / `export type { X } from './y.i'` / `satisfies typeof apiGen.x` 见证 / `import type * as apiGen` 链接；两集合同构 `ApiSymbol`
- `scan/mod.rs 读 .i.*()`: 删 `if is_generated_file_name { continue; }`；`is_generated_file_name` 保留命名判据单点
- `scan/rust.rs resolver 同源()`: 解 `crate::<链>::api_gen::X`（`#[path] mod api_gen` → 同目录 `<主干>.i.rs`，与 `extract/rust.rs` 同一模块树映射）；读盘面限根三纪律（反斜杠归一 / 分段折叠 / `join` 后复核），不命中不 panic
- `scan/owner.rs OwnerIndex 协议地址索引()`: 地址 → 元素直查（双射）；删 strip-candidates 三候选并集与 `Owner::Ambiguous`
- `api/check.rs 两闸()`: `protocolForeignDep`（R1a：`use`/`import` 指向非协议文件）与 `protocolUndeclaredDep`（R1b：`use` 到 `(目标元素, 名字)` 不在 relation `apis ∪ types`）pair 面 error、射程 = 收录集（= `input.protocols`，由构造恒等收录集 ∩ 在盘，经 `format::addresses_of` 单点，D-12；源码内零第二份遍历）
- `api/check.rs protocolUnlinked()`: 软性继承三链接 S1 use/接线 · S2 `impl Ops for ()` / `satisfies` 见证 · S3 TS class 构造面认领；元素锚点、逐元素至多一条、同词分指、`message` 点名期望落点文件；warn 档
- `api/check.rs apiRelationMismatch 取值域()`: 目标元素协议公共面；目标无协议地址跳过不报；**D-10 ①** 模型登记定稿（`AgentRuntime→Core.Archi` `apis` 删 `ApiStatus`）后那条 `apiRelationMismatch` 复归零（读数见 `## 不可测试项 7`）
- `api/check.rs apiUndeclared / apiShadowing / apiUnexpected()`: `apiUndeclared` 只读协议声明集、只报非 Function；`apiShadowing` 读协议类型名集；`apiUnexpected` 判 i 文件在盘
- `api/check.rs remedies()`: 出路句换原生协议口径（Rust `pub fn` / `impl Ops for ()` 见证 / 接线；TS `export function` / `satisfies typeof apiGen.x`；零 `<C>Protocol` / `$defs` / `x-function` / `as <别名>`）
- `api/check.rs 求值顺序()`: 并列段 ⓐ `apiMissing` ⓑ `docMissing` ⓒ `apiEntryMissing`；实现段 ①②③ 单支首错；pair 锚点 + 两闸；互不遮蔽
- `drift/config.rs checks 封闭集 22()`: 删 2 增 3 + 两条改名；arity 校验随动；`Err` 文案并列 22 值；旧值显式 `Err`
- `drift/mod.rs apiWithoutPath 换锚()`: 元素有协议地址 ∧ `path` 空；`occurrences` 恰一条 = `api_rel` 协议地址 + `line = 0`；`message` 换协议口径（点名「协议不在判据射程」与「从未被读取」）；**D-11 可达**：I4 落位判据前置 = `path` 非空 ⇒ 空 `path` ∧ 有协议地址的元素装载放行（`structural_errors` 空、在 `model.elements`）、`model.warnings` 恰一条 `apiWithoutPath`、零 `apiFindings`、`passed = true` / `status = warnings`
- `drift/mod.rs CheckError::Syntax 承接对象()`: 协议文件语法错 → `Syntax`（旧 `.schema.json` 不再输入）
- `resolve.rs 三资产面()`: `ResolveGaps` 五数组键恒在场（`unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets` / `ResolveAssetFiles` 的 `protocol` 桶（`api_rel` 派生路径 + 在盘事实，协议在盘 / 缺席两态）；旧 `schemas` / `generated` / `schema` 断言离场
- `search.rs 检索语料()`: 语料 = 在盘 `<叶段>.md` ∪ 在盘协议 `.i.*`（`api_rel` 归一路径在盘）；`write_schema` 夹具换 `write_protocol`；旧 `<叶段>.schema.json` 离场（在盘不命中）
- `relation.rs 边事实直判()`: `facts_at` 删契约投影分支（`api::load_contracts` 查表与 `<C>Protocol` 伴生名映射退役）；`drift::edge_used_for(&edges)` 直判（名字逐字比对）；边事实面与 `archi_trace edge` 形状不变
- `diff_test.rs / suggest_test.rs / tree_test.rs 夹具随动()`: `ApiStatus` 删除后 `Element.api` 换 `Option<String>`（`diff_test.rs` 夹具 `None`、`suggest_test.rs` 夹具 `Some("none")`）；`tree_test.rs` 的重复入口停摆断言改「同入口两条（入口撞车 + 由 `entry` 派生的协议地址撞车）」
- `drift/config_test 本仓看护配置()`: **D-9** 断言改判——锚点恰一种形态（成对 `from` + `to` 或单元素 `element`）＋单元素锚点条目恰一条（`Backend.Core.Archi` / `["apiMissing"]` + `reason` 在场）；其余 `ignore` 条目零改动
- `api/mod.rs interface_asset 投影()`: 四数组来源换协议声明集；`abstract` 三句结构不变（「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」）；`reexported_as` 换源；`categories` 删
- `api/mod.rs meta 摘要源()`: `commonDigest` 取 `api/format.rs` 两段头注释常量 + 规则标识的 sha256（D-3）；`parse_common` 与 `api/common.json` 一并退役
- `api/format.rs 头注释常量()`: 两段头注释文本常量（Rust / TS，`{fqn}` / `{entry}` / `{stem}` 槽位）；实现侧须知唯一来源（知识不抄第二份；**D-13**：`archi-knowledge.md` 只留作者须知 + 一句指路，MUST NOT 出现头注释常量的句干 / 专有词——`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196`、`super::…` 转发句、「MUST NOT use 实现文件」/「MUST NOT import 实现文件」句、「relation 的 `apis ∪ types`」列名句、接线安装句、`const _: T = x`）
- `api/format.rs 纯读盘自证()`: 零 `fs::write` / 零 `create_dir_all` / 零 `std::process`
- `lib.i.rs 协议重写()`: 按 A 形态重写（`pub trait Ops` + `impl Ops for ()` 见证 `super::…` 转发）；类型段清退役符号（`ApiStatus` / `BootstrapDrafts` / `ArtifactDiff` / `Contract` 等）并对齐新 DTO（含 `ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol` 三资产面）；`#[path]` 接线与 `pub use api_gen::*;` 逐字不动
- `lib.rs 出口面收敛()`: 删退役名（`ApiStatus` / `validate_schema` / `bootstrap` / `render_all` / 旧 `artifact_check` 等）、增 `format` 与 `naming::verify_protocol` 公开面；零命中锚
- `tests/vocabulary_test.rs 词表对拍()`: `ArchiApiFindingKind` 12 值三面对拍、`checks` 22 值（10 + 12）、`DiagnosticKind` 11 值换名、`ApiStatus` 第四面删除、`category` 八组用词
- `tests/corpus/drift 语料随动()`: `.schema.json` 夹具换「协议 i 文件在盘 / 缺席」两态；旧 schema / emit / dsl 语料清理（不得留双读）
- `tests/golden_test.rs 金样随动()`: `DRIFT_CASES` 金样按实现期实测重录（只经 `DESKTOP_GOLDEN_REWRITE=1`）；`occurrences-aggregated` 的 `line = 0` 与 `apiWithoutPath` 换锚断言

**旧载体接口面（`archi_detail` `assets.interface` 读数现状；旧 `Archi.schema.json` = 旧载体（停读停写），D26；不作本变更新增 / 修改条目的契约证据；`design.md` 处置 = 接口面留白 / 无可用契约；本批零行为改动，按回归口径逐条登记）**

- `is_identifier()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `is_fqn()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `trace_expand()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `trace_path()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `trace_subtree()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `trace_edge()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `load_config()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `drift_fix_scope()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `api_fix_scope()`（旧载体 op）: 既有行为不变（回归口径；本批修改面见 `drift/report.rs` 的 `api_fix_scope()` 行）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `protocol_addresses()` | 正向 | 夹具含「省略 api + entry 可用」与「显式 api」两元素 → 收录集条目 `{fqn, path, rel}` 命中显式与派生地址、去重排序；`rel` 经 `display` 同源 | 新增 |
| `protocol_addresses()` 跳过面 | 边界 | `path` 空 / `api = "none"` / 无 `entry` 派生不出 → 零出现；空模型 → `[]` | 新增 |
| `protocol_addresses()` 坏模型 | 异常 | 模型结构错 → `Err`（不 panic、不返回半截收录集） | 新增 |
| `addresses_of()` | 正向 | 纯核心零读模型（合成 elements 夹具）：省略 api + entry 可用 / 显式 api → 命中显式与派生地址、去重排序；`protocol_addresses` = `elements_of` + `addresses_of`（行为不变）；坏模型仍 `ApiError::Element` | 新增 |
| `addresses_of()` 跳过面 | 边界 | `path` 空 / `api = "none"` / 派生不出 / 空 elements → 零出现；`elements.is_empty()` ⇒ 表空 ⇒ 零装载 | 新增 |
| `addresses_of()` 单点接线（D-12） | 正向 / 异常 | `load_contracts` 经 `addresses_of` 表驱动：表内且在盘才读协议文件；地址在收录集而文件不在盘 ⇒ 不进 `protocols` / `protocol_rel`；`load_contracts` 源码零 `paths::api_rel` 调用（源码自证）；两闸射程 = `input.protocols`（构造恒等收录集 ∩ 在盘），源码零第二份遍历 | 新增 |
| `format_source()` 无标记 / 有标记 | 正向 | 无标记 → 最前 prepend 一块 + 空行；有标记 → 整段替换（含两行标记） | 新增 |
| `format_source()` 幂等 | 边界 | 对已格式化文本再跑一次 → 逐字节相等；连续两次 `plans` 应写集为空 | 新增 |
| `format_source()` 坏块 | 异常 | start 多处 / 缺 end / end 在 start 前 → `ApiError::Contract` | 新增 |
| `format_source()` 空串 | 边界 | `""` 输入 → 无标记 prepend 合法（不 panic） | 新增 |
| `plans()` | 正向 | 收录集 × `format_source` → 应写集只含在盘文件（缺盘不造）；`api = "none"` / 派生不出零出现 | 新增 |
| `plans()` 空盘 / 模型错 | 边界 / 异常 | 盘上零协议文件 → `[]`；模型结构错 / 地址非法 → `Err` 零写盘 | 新增 |
| `artifact_check()` | 正向 | `unformatted` = `format_source(原文) != 原文`；`orphaned` = 盘上 `.i.*` 不在收录集（不删只报）；缺协议文件不进任何列 | 新增 |
| `artifact_check()` 空仓 | 边界 | 零收录集 / 零 `.i.*` → 两列 `[]` | 新增 |
| `verify_protocol()` Rust 正向 | 正向 | `pub trait Ops { fn a() -> String; }` + `impl Ops for ()` 见证 + `pub struct` 过 | 新增 |
| `verify_protocol()` Rust 负向 | 异常 | trait 名非 `Ops`、顶层自由 fn（**D-14**：无论有无函数体 / 是否 `pub` / 是否已有 `pub trait Ops`）→ `ApiError::Contract`；Rust 类型非 PascalCase / 方法非 snake_case、文件内重名 → `ApiError::Contract`；语法错 → `ApiError::Syntax` | 新增 |
| `verify_protocol()` D-14 顶层 fn | 边界 | 有 `pub trait Ops` + 顶层自由 fn 带体 ⇒ `Contract`；顶层无体 `fn f();` ⇒ `Syntax`（parser 先判）；`impl Ops for ()` 的带体方法（`ImplItem`）不误报；既有负向五例与两语言正向不回归 | 新增 |
| `verify_protocol()` TS 正向 / 负向 | 正向 / 异常 | `export declare function` + `export declare class`（成员 `public`、constructor 不写 `public`）+ `Promise<T>` 过；`declare async`、缺 `public`、文件内重名 → `Err` | 新增 |
| `verify_protocol()` 空串 | 边界 | `""` 与纯注释文件 → 不 panic、按语法判据给结论 | 新增 |
| `api_rel()` | 正向 | 显式 api 归一（剥 `./`、POSIX）；省略派生 `<入口目录>/<入口主干>.i.<ext>` | 修改 |
| `api_rel()` 无地址 | 边界 | `api = "none"` ⇒ `None`；`entry` 缺失 / `"none"` ⇒ `None` | 修改 |
| `api_path()` | 正向 | `root` 拼接协议地址；`None` 元素返回 `None`；`root` 尾斜杠归一 | 修改 |
| `generated_rel()` | 回归 | `<入口目录>/<入口主干>.i.<ext>` 公式与旧生成物落点逐字一致（`kind → 扩展名`）；无目录段 / 无扩展名 entry 边界 | 回归 |
| `schema_path / schema_rel / schema_fqn` 删除 | 回归 | 源码 / 测试行零 `schema_path` / `schema_rel` / `schema_fqn`（删除即零命中；旧引用编译不过即红） | 修改 |
| `validate_schema` 删除 | 回归 | 源码 / 语料零 `validate_schema`；`api/schema.rs` 整件删除（含不换名复活任何 schema 闸） | 修改 |
| `Contract::from_schema` 删除 | 回归 | 源码 / 语料零 `Contract::from_schema` / `$defs` 解析路径 | 修改 |
| `bootstrap` 删除 | 回归 | 源码 / 语料零 `bootstrap` / `BootstrapDrafts`（零换名残留） | 修改 |
| `render_all / workspace_render / compare` 删除 | 回归 | 源码 / 语料零 `render_all` / `workspace_render` / `ArtifactDiff` / `diff::compare` | 修改 |
| `api::artifact_check` 删除 | 回归 | `api/mod.rs` 零 `artifact_check`（职责只在 `format.rs`；旧路径零导出） | 修改 |
| `load_contracts()` | 正向 | 换读协议声明集（不再读 schema）：盘上放一份 `.schema.json` 不改变结果；`ApiSnapshot` 五表（`protocols` / `protocol_rel` / `symbols` / `doc_present` / `wired`）字段随换；**D-12** 协议装载清单由 `format::addresses_of(root, elements)` 表驱动（表内且在盘才读；不再调 `paths::api_rel`；空元素集 ⇒ 零装载；结构错仍出报告） | 修改 |
| `load_contracts()` 协议不在盘 / 语法坏 | 边界 / 异常 | 协议缺席 → 无声明集；地址在收录集而文件不在盘 ⇒ 不进 `protocols` / `protocol_rel`（D-12）；坏协议 → `Err` 面按口径 | 修改 |
| `api_ref()` / `api_ref_of()` | 正向 | 两字段 `contractPath` / `apiPath`，各在盘才给串；均不在盘 → 双 `None` | 修改 |
| `api_ref()` 旧字段 | 异常 | 输出 / 源码零 `status` / `schema_path` / `generated_path` | 修改 |
| `findings()` | 正向 | 12 值判据装配单点（`drift::check` 与 `archi_check` 同源）；模型坏 → `Err` | 修改 |
| `category_of()` | 正向 | 八组（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`）；12 值逐值落组且无空组 | 修改 |
| `check()` | 正向 | 求值顺序：并列段 ⓐ `apiMissing` ⓑ `docMissing` ⓒ `apiEntryMissing`；实现段 ①②③；pair 锚点；互不遮蔽 | 修改 |
| `check()` 边界 | 边界 | `api = "none"` 支 `apiUnexpected`；`entry = "none"` 零 finding；目标无协议地址的 `apiRelationMismatch` 跳过不报；`protocolUnlinked` 逐元素至多一条 | 修改 |
| `meta()` | 正向 | `commonDigest` = `api/format.rs` 头注释常量 + 规则标识的 sha256（D-3）；`ArchiApiMeta` 两字段不变 | 修改 |
| `display()` | 回归 | 路径串归一（POSIX、剥 `./`）两列同源（收录集 / 对账共用） | 回归 |
| `severity()` | 正向 | P1 六项（含两闸）恒 error；`apiUnfulfilled` P3；`protocolUnlinked` / `docMissing` / 新 `apiMissing` warn；`status == errors ⟺ passed == false` | 修改 |
| `api_fix_scope()` | 正向 | 12 行穷尽对拍（`protocolForeignDep` / `protocolUnlinked` → `Api`；`protocolUndeclaredDep` → `RelationApis`） | 修改 |
| `scan::is_generated_file_name()` | 正向 / 边界 | `<主干>.i.rs` / `<主干>.i.ts` 判真、普通文件判假；空串 / `.i.` / 多段名边界；仍为命名判据单点 | 回归 |
| `scan::scan()` | 正向 | 不再跳过 `.i.*`：协议 `use` / `import` 成为依赖事实；无 `.i.*` 仓行为不回归 | 修改 |
| `OwnerIndex::build()` / `owner_of()` | 正向 / 边界 | 协议地址 → 元素直查（双射）；未命中 → `None`（无 `Ambiguous` 分支） | 修改 |
| `ProtocolAddress` | 正向 | 三字段 `{fqn, path, rel}`；`rel` 为 repo 相对 POSIX 串（`display` 同源） | 新增 |
| `ArchiElement.api` | 正向 / 边界 | `Option<String>` 三态（`None` / `Some("none")` / `Some(路径)`）；`ArchiElementBrief.api` 同形；`ApiStatus` 零命中 | 修改 |
| `ArchiApiRef` | 正向 | 两字段序列化（camelCase `contractPath` / `apiPath`）；在盘才给串 | 修改 |
| `ArchiInterfaceAsset` | 正向 / 边界 | 四数组来源协议声明集；`path` 在盘才给串；`bytes` = 协议文件字节；无 `categories`；`abstract` 三句结构；`reexportedAs` 换源 | 修改 |
| `ArchiReexportAlias` | 回归 / 边界 | 形状不变；一跳协议别名成条目，无则空数组 | 回归 |
| `ArchiApiCheck` | 正向 | 三键 `{ meta, unformatted, orphaned }`；`mismatched` / `missing` 零命中 | 修改 |
| `ArchiApiMeta` | 回归 | `{ toolVersion, commonDigest }` 两字段不变（语义换源见 `meta()` 行） | 回归 |
| `ArchiApiFindingKind` | 正向 / 异常 | `ALL` 恰 12 值、`as_str` 同序；`apiConstructorDeclared` / `apiRefMissing` 在枚举 / `ALL` / `as_str` / 豁免键表 / 语料零命中 | 修改 |
| `ArchiApiFinding` | 回归 | 六字段 `{ kind, category, element, target, message, occurrences }` 逐字不变 | 回归 |
| `FixScope` | 正向 | 九值；`Api` 线词 `api`；`Schema` 零命中 | 修改 |
| `ApiStatus` 删除 | 异常 | 枚举 / `ALL` / `as_str` / 第四面词表 / bindings / 前端零命中 | 修改 |
| `DiagnosticKind` | 正向 | `OutsidePath` 线词 `outsidePath`；`ALL` 仍 11 值；`entryOutsidePath` 零命中 | 修改 |
| 退役类型删除（`BootstrapDrafts / CommonRule / ArtifactDiff / Contract / ContractOp / EmitTarget / OpReexport`） | 异常 | 源码 / 语料 / `lib.i.rs` 类型段零命中 | 修改 |
| `ApiSnapshot` | 正向 | 字段换面（协议声明集取代 schema / contract 面）：五表含 `wired`（D-8 并入与 S1 单点事实）；`load_contracts` 产出可直接供判据消费 | 修改 |
| `ApiCheckInput<'_>` | 正向 | 字段换面（协议声明集 + 依赖事实 + 收录集射程）；`check` 入参逐字段落位 | 修改 |
| `parse/toml.rs api 三态解析()` | 正向 | 四份模型：省略（`api = null`）/ `"none"` / `"./packages/desktop/x.i.rs"` / `"declared"` → 前三者成功、第四者 `invalidValue`（并列三态，不回落缺省） | 新增 |
| `parse/toml.rs api 三态解析()` 值面 | 异常 / 边界 | `"a"`（无扩展名）/ `["./a.rs"]`（数组）/ `"../x.rs"` / `""` → 各一条 `invalidValue`；四扩展名 `rs/ts/tsx/js/jsx` 接受；`ELEMENT_FIELD_NAMES` 七项同序不变 | 新增 |
| `model.rs Element.api()` | 回归 | `Element.api: Option<String>`；`ApiStatus` 枚举删除（编译面） | 修改 |
| `graph.rs outside_path()` | 正向 / 异常 | `entry` 越界 / `api` 越界 / `path` 落在观察根外 → 各一条 `DiagnosticKind::OutsidePath`、`message` 分别点名 `entry` / `api` / `path` 与越界值；`graph_view` 的 `elements` / `relations` 清空（整图停摆）；**D-11** 仅 `path` 非空元素的 `entry` / 显式 `api` 判越界 | 新增 |
| `graph.rs outside_path()` 线词 | 回归 | `as_str()` == `"outsidePath"`；旧 `entryOutsidePath` 零命中 | 修改 |
| `graph.rs outside_path()` D-11 空 `path` 前置 | 边界 | `path` 空 + `entry` 越界值 / 显式 `api` 越界值 → 不产 `OutsidePath`、装载放行（`elements` / `relations` 不被清空）；`path` 非空同值仍出一条 `OutsidePath`；`path` 自身越界（空串条 / 非同根）判据照旧 | 新增 |
| `graph.rs duplicate_path()` | 正向 | 重复根 / 重复入口 / 重复协议地址（含显式 `api` 与 `entry` 派生撞车）→ 各一条 `duplicatePath`，`message` 分指三对象并点名双方 FQN；一次列全不短路 | 新增 |
| `edit warnings 六条()` | 正向 / 边界 | 六条逐条可绿；第 3–6 条换面（`docMissing` 尾句、`apiUnexpected` 判 i 文件在盘、删除后 i 文件仍在盘、`duplicatePath` 第三对象）；`doc` 零诱发；`upsert_warnings` 收 `&Model` | 修改 |
| `edit warnings 六条()` 降噪 | 回归 | 只改 `summary` / `metadata` / `doc` ⇒ warnings 恒空（降噪不变式保留） | 回归 |
| `api/extract 实现导出集()` | 正向 | 实现导出集排除协议文件（`.i.*` / `#[path] mod api_gen` 指向文件）——`#[path] mod api_gen` 不再让协议自证；既有入口闭包 / 继承物化 / 环防 / 同元素约束沿用 | 修改 |
| `api/extract 协议声明集()` Rust | 正向 / 异常 | 读 `pub trait Ops` 方法（`impl Future` 判 async）/ `pub struct/enum/type` / `pub use` reexport / `impl Ops for ()` 见证；非 `pub` 不进集；有体实现不进声明集 | 新增 |
| `api/extract 协议声明集()` TS | 正向 / 异常 | 反向只认 `export declare function/const/class`（有体实现函数不进声明集）+ `export interface/type` + `export type { X } from './y.i'` + `satisfies typeof apiGen.x` 见证 + `import type * as apiGen` 链接 | 新增 |
| `scan/mod.rs 读 .i.*()` | 正向 | 删 `if is_generated_file_name { continue; }`；协议 `use` / `import` 进依赖事实；`is_generated_file_name` 仍命名判据单点（不用于跳过） | 修改 |
| `scan/rust.rs resolver 同源()` | 正向 / 异常 | 解 `crate::<链>::api_gen::X`（`#[path] mod api_gen` → 同目录 `<主干>.i.rs`）；反斜杠 / 分段折叠 / `join` 后越根复核任一不成立即不命中（不 panic、不新增错误变体） | 修改 |
| `scan/owner.rs OwnerIndex 协议地址索引()` | 正向 / 边界 | 协议地址 → 元素直查双射；未命中 `None`；strip-candidates 三候选并集与 `Owner::Ambiguous` 删除 | 修改 |
| `api/check.rs 两闸()` | 正向 / 异常 | `use crate::run::walker::walk_run;`（指向实现文件）→ 一条 `protocolForeignDep`（error）；`use crate::state::api_gen::ChangeRunStatus;` 未列 `apis ∪ types` → 一条 `protocolUndeclaredDep`（error）；补进 `types` 后第二条消失；**射程 = `input.protocols`（收录集 ∩ 在盘，D-12；盘上非收录集 `*.i.*` 零 finding）**；见证 `super::…` 不是 `use`（零 `protocolForeignDep`） | 新增 |
| `api/check.rs protocolUnlinked()` | 正向 / 异常 | 缺 S1 / S2 / S3 各一条 warn；元素锚点逐元素至多一条；`message` 点名缺哪条链接与期望落点文件；恒 warn 不进 `passed` | 新增 |
| `api/check.rs apiRelationMismatch 取值域()` | 边界 | 目标元素协议公共面（`apis` / `types` 名字）；目标无协议地址（`api = "none"` / `path` 空 / 派生不出）跳过不报；**D-10 ①** 登记定稿（`AgentRuntime→Core.Archi` `apis` 删 `ApiStatus`）后该条读数复归零（`## 不可测试项 7`） | 修改 |
| `api/check.rs apiUndeclared / apiShadowing / apiUnexpected()` | 正向 / 异常 | `apiUndeclared` 只读协议声明集、只报非 Function；`apiShadowing` 读协议类型名集交集非空；`apiUnexpected` = `api = "none"` 而 i 文件在盘 | 修改 |
| `api/check.rs remedies()` | 正向 / 异常 | 出路句为原生协议口径（Rust `pub fn` / `impl Ops for ()` 见证 / 接线；TS `export function` / `satisfies typeof apiGen.x`）；零 `<C>Protocol` / `$defs` / `x-function` / `as <别名>` | 修改 |
| `api/check.rs 求值顺序()` | 边界 | 并列段 / 实现段 / pair 锚点 + 两闸互不遮蔽；协议未在盘即实现段短路；越界与重复在检查期不可达 | 修改 |
| `drift/config.rs checks 封闭集 22()` | 正向 / 异常 | 22 值 = 10 漂移 + 12 判据；删 2 增 3 + 两改名；arity 校验（单元素 / 成对）；未知值 `Err` 文案并列 22 合法值；旧 `apiConstructorDeclared` / `apiRefMissing` 显式 `Err` | 修改 |
| `drift/mod.rs apiWithoutPath 换锚()` 可达（D-11） | 正向 | `path` 空 ∧ 有协议地址 ⇒ `report.model.structural_errors` 空、`model.elements` 含该元素、`model.warnings` 恰一条 `apiWithoutPath`（`occurrences` 一条 = 协议地址 + `line = 0`，`message` 点名「协议不在判据射程」与「从未被读取」）、零 `apiFindings`、`passed = true` / `status = warnings` | 修改 |
| `drift/mod.rs apiWithoutPath 换锚()` 并列 / 前置 | 边界 | composite 例为唯一一条 warnings；module / package 例与 `noPath` 并列；无协议地址（`api = "none"` / `entry = "none"`）零 `apiWithoutPath`；`path` 非空越界仍停摆（D-11 前置不放宽 `path` 自身判据） | 修改 |
| `drift/mod.rs CheckError::Syntax 承接对象()` | 异常 | 协议文件语法错 → `CheckError::Syntax`；旧 `.schema.json` 不再作为输入（放坏 JSON 不触发） | 修改 |
| `api/mod.rs interface_asset 投影()` | 正向 / 边界 | 四数组来自协议声明集；`abstract` 三句结构不变；`reexported_as` 换源（一跳别名）；`categories` 删；协议缺席 / 留白 / 不可解析各回对应句 | 修改 |
| `api/mod.rs meta 摘要源()` | 正向 | `commonDigest` 取 `api/format.rs` 头注释常量 + 规则标识 sha256；`api/common.json` / `parse_common` 退役（零命中） | 修改 |
| `api/format.rs 头注释常量()` | 正向 / 边界 | Rust / TS 两段常量含 `{fqn}` / `{entry}` / `{stem}` 槽位；实现侧须知唯一来源——知识 `archi-knowledge.md` 零第二份实现侧须知（**D-13** 句干面禁针：`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196` / `super::…` 转发句 / `MUST NOT use 实现文件` / `MUST NOT import 实现文件` / `relation 的 apis ∪ types` 列名句 / 接线安装句 / `const _: T = x`） | 新增 |
| `api/format.rs 纯读盘自证()` | 异常 | 源码自证：零 `fs::write` / 零 `create_dir_all` / 零 `std::process`；**D-12** 收录集单点自证：`api/format.rs` 为唯一遍历求地址点（`load_contracts` 零 `paths::api_rel` 调用、零第二份遍历） | 新增 |
| `lib.i.rs 协议重写()` | 正向 / 边界 | `pub trait Ops` + `impl Ops for ()` 见证；退役符号零命中；`#[path = "lib.i.rs"] mod api_gen;` 与 `pub use api_gen::*;` 逐字不动；`#[path]` basename == 协议地址 basename == `lib.i.rs` | 修改 |
| `lib.rs 出口面收敛()` | 回归 / 异常 | 出口面清单：退役名零导出、`format` 公开面与 `naming::verify_protocol` 在列；零命中锚（`ApiStatus` / `validate_schema` / `bootstrap` / `render_all`） | 修改 |
| `tests/vocabulary_test.rs 词表对拍()` | 正向 / 异常 | `ArchiApiFindingKind` 12 值三面对拍、`checks` 22 = 10 + 12、`DiagnosticKind` 11 值换名、`ApiStatus` 第四面删除、`category` 八组无空组 | 修改 |
| `tests/corpus/drift 语料随动()` | 正向 / 异常 | 夹具换「协议 i 文件在盘 / 缺席」两态；旧 schema / emit / dsl 语料清理（零双读）；`DRIFT_CASES` 金样经 `DESKTOP_GOLDEN_REWRITE=1` 重录 | 修改 |
| `tests/golden_test.rs 金样随动()` | 回归 | 金样段断言形态不倒置（只重录快照）；`occurrences-aggregated` 的 `line = 0` 与 `apiWithoutPath` 换锚断言在场 | 修改 |
| `load_contracts()` D-8 并入（已接线 Rust） | 正向 | `wired = true` 的已接线元素（入口有 `#[path = "….i.rs"] mod api_gen;`）：协议声明集里的 `pub struct/enum/type` 并入实现导出集 → 无 `apiUnfulfilled`；`pub trait Ops` 方法 / `impl Ops for ()` 见证 / 常量**不**并入（协议不自证） | 新增 |
| `load_contracts()` D-8 并入（已接线 TS） | 正向 | TS 入口有 `import type * as apiGen`：`export interface/type` / `export declare class` 并入实现导出集；`export declare function`（Function）不并入；未接线元素（无 S1 接线事实）不并入 | 新增 |
| `load_contracts()` D-8 边界 | 边界 | 未接线元素协议类型不进实现导出集（导出集与声明集各算各的）；`wired` 表逐元素布尔事实（D-8 并入与 S1 `protocolUnlinked` 单点）；两已接线元素（`core/archi` 153 个 + `infra/archi` 2 个协议类型）`apiUnfulfilled` / `apiUndeclared` 读数稳定（不因协议类型未并入而全量 `apiUnfulfilled`） | 新增 |
| `resolve()` | 正向 | 三资产面换协议面：`ResolveGaps.protocols` 单数组（五数组键恒在场：`unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets.protocol` / `ResolveAssetFiles.protocol` 单桶按 `api_rel` 派生路径 + 在盘事实；元素缺口类别名 `protocol` | 修改 |
| `resolve()` 两态 / 旧键 | 边界 / 异常 | 协议在盘 → `protocol.present = true`、路径 = `api_rel` 派生；协议缺席 → `present = false` 且缺口列 `protocols`；旧 `schemas` / `generated` / `schema` 键零命中 | 修改 |
| `search()` | 正向 | `doc` 语料 = 在盘 `<叶段>.md` ∪ 在盘协议 `.i.*`（`api_rel` 归一路径在盘）；路径段 / 分词命中协议路径 | 修改 |
| `search()` 旧载体离场 | 异常 | 盘上 `.schema.json` 不再进检索语料（命中零条）；`write_schema` 夹具换 `write_protocol` 后既有用例复跑 | 修改 |
| `edge_facts()` | 正向 / 异常 | 契约投影分支删：`api::load_contracts` 查表与 `<C>Protocol` 伴生名映射零引用；`drift::edge_used_for(&edges)` 直判（名字逐字比对）；`PairFacts` / 两桶形状与 `archi_trace edge` 出参不变 | 修改 |
| `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`（字段） | 正向 / 边界 | `ResolveGaps.protocols: Vec<String>`（五数组）；`ResolveAssets.protocol: ResolveAsset`；`ResolveAssetFiles.protocol: Vec<ResolveAssetFile>`；旧 `schemas` / `generated` / `schema` 字段零命中（编译面 + 序列化面） | 修改 |
| `diff_test.rs / suggest_test.rs / tree_test.rs 夹具随动()` | 正向 / 边界 | `Element.api: Option<String>` 夹具（`diff_test.rs` `None`、`suggest_test.rs` `Some("none")`）编译并通过；`tree_test.rs` 重复入口装置改「同入口两条」断言（入口撞车 + 由 `entry` 派生的协议地址撞车） | 修改 |
| `drift/config_test 本仓看护配置()` | 正向 / 异常 | 锚点恰一种形态（成对 `from` + `to` 或单元素 `element`）；单元素锚点条目恰一条 = `Backend.Core.Archi` / `["apiMissing"]` 且 `reason` 在场（D-9）；缺失 / 多条 / 混形即红 | 新增 |

| `is_identifier()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `is_fqn()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `trace_expand()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `trace_path()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `trace_subtree()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `trace_edge()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `load_config()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `drift_fix_scope()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `api_fix_scope()`（旧载体 op） | 回归 | 既有 12 行穷尽对拍随新词表复跑（见 `api_fix_scope()` 行） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实临时工作区） | 零注入替身：盘上文件走 `std::env::temp_dir()` 自建 RAII `TempDir` 落真实临时工作区；模型解析 / 抽取 / 判据为纯函数与真实 fs 读盘；源码自证走 `include_str!` + 剔注释行计数 | 全部用例 |

### Backend.Infra.ArchiRuntime -> packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/archi/src/api_artifacts_test.rs / packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs / packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api_artifacts.rs` / `runner.rs` / `lib.i.rs` / `lib.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（旧载体（停读停写））；存量 `ArchiRuntime.schema.json` 在盘（1 op `file_stem` / 2 具名类型 `LocalArchiCheck` / `LocalArtifactGenerate`），本批**零接口 diff**；`design.md` 公共 API / 类型定义两表零本组行 ⇒ 测试面取 `design.md` 修改文件表 + C8 + `D-1` + `desktop-archi-api`（写盘单点 / 幂等 / 缺盘不造）/ `desktop-archi-contract-panel`（`archi_api_format` 幂等、越根零写盘）/ `desktop-archi-drift`（`CheckError::Syntax` 承接对象换协议）/ `desktop-archi-gate`（门禁结论派生）场景。**用例条件**取 `design.md` C8 / D-1 / 数据模型与 spec 场景；旧载体 1 op + 2 类型按「旧载体（停读停写）」回归口径逐条列（现状面条目见 `#### 待测功能`）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/api_artifacts_test.rs`（改 + 新） | `api_artifacts::write_artifacts()` 全部行（应写集来源换 `plans`、幂等、越根、只增只改不删）+ 写盘单点自证行 |
| `src/runner_test.rs`（改 + 新） | `runner::LocalArtifactGenerate::run()` / `runner::CheckError::Syntax` / `runner::FIX_HINT` / `runner::passed 派生` 行 |
| `src/report_test.rs`（改） | `report_test.rs 夹具随动()`（`ArchiApiFindingKind::SchemaMissing` → `ApiMissing`，落盘文本零退役键） |
| `src/lib_test.rs`（改 + 回归） | `file_stem()` / `LocalArchiCheck` / `LocalArtifactGenerate` / `lib.i.rs 协议重写()` / `lib.rs 出口面` 行 |

#### 待测功能

- `file_stem()`: 接口面 op（回归口径；`file_stem` 行为不变）
- `LocalArchiCheck`: 接口面类型（回归口径；构造器见证按 A 形态）
- `LocalArtifactGenerate`: 接口面类型（回归口径；构造器见证按 A 形态）
- `api_artifacts::write_artifacts()`: 应写集输入换 `archi::api::format::plans` 产物；先比对后写、`unchanged` 不重写、越根复核 `starts_with(root)`、非原子、只增只改从不删
- `runner::LocalArtifactGenerate::run()`: 改调 `archi::api::format::plans` + `write_artifacts`（D-1）；`ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` 形状不变、取消置位语义不变
- `runner::CheckError::Syntax`: 范围换协议语法错（旧 `.schema.json` 不再输入）
- `runner::FIX_HINT`: scope 名随 `FixScope::Api`（线词 `api` 换 `schema`）
- `runner::passed 派生 / 报告落盘 / MAX_REPORT_CHARS`: 逐字不变
- `写盘单点自证()`: `fs::write` / `create_dir_all` 仍仅在 `api_artifacts.rs`（与 `report.rs`）
- `lib.i.rs 协议重写()`: 按 A 形态重写（`pub trait Ops` + `impl Ops for ()`；`LocalArchiCheck` / `LocalArtifactGenerate` 类型声明保留）；`#[path]` 接线逐字不动
- `lib.rs 出口面`: 若列到退役名则收敛；`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 逐字不动
- `report_test.rs 夹具随动()`: `落盘文本零退役键` 的 `ArchiApiFindingKind::SchemaMissing` → `ApiMissing`（词表换代随动，非行为改动）
- `lib_test.rs 回归锚()`: 协议 / 出口面 / 报告形状既有断言随动复跑

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `api_artifacts::write_artifacts()` 换源 | 正向 | 应写集来自 `format::plans`：先比对后写（新内容写盘，`unchanged` 不重写） | 修改 |
| `write_artifacts()` 幂等 | 边界 | 对已格式化文件再跑一次 → 第二次 `written = []`、`unchanged` 非空、mtime 不动 | 修改 |
| `write_artifacts()` 空应写集 / 只增只改不删 | 边界 | 空应写集 → 零写盘；盘上不在收录集的孤儿 `.i.*` 不删不改 | 修改 |
| `write_artifacts()` 越根 / 坏模型 | 异常 | 越根目标（`starts_with(root)` 不成立）被拒且零写盘；模型结构错 → `Err` 零写盘；全部失败批不留半写 | 修改 |
| `LocalArtifactGenerate::run()` | 正向 | 走 `format::plans` + `write_artifacts`；`ArtifactGenerateOutcome` 四字段语义不变（`written` / `unchanged` / `diagnostics` / `fault`） | 修改 |
| `LocalArtifactGenerate::run()` 取消 / 异常 | 异常 / 边界 | 取消信号置位语义不变；端口缺席 / 坏模型走 `fault` / `diagnostics` 臂不改语义；空产出（`written = []`）是成功 | 修改 |
| `CheckError::Syntax` | 异常 | 协议文件语法错 → `CheckError::Syntax`；旧 `.schema.json` 语法错不再命中 | 修改 |
| `FIX_HINT` scope 名 | 正向 / 异常 | `FIX_HINT` 含 `api` scope 名；`schema` 零命中 | 修改 |
| `passed 派生 / 报告落盘 / MAX_REPORT_CHARS` | 回归 | `passed` 派生三条件、报告落盘与字符上限逐字不变 | 回归 |
| 写盘单点自证 | 异常 | 源码自证：`fs::write` / `create_dir_all` 仅在 `api_artifacts.rs`（与 `report.rs`），其余文件零命中 | 回归 |
| `file_stem()` / `LocalArchiCheck` / `LocalArtifactGenerate` | 回归 | 接口面 3 条既有断言原样复跑（形状不变） | 回归 |
| `lib.i.rs 协议重写()` | 正向 / 边界 | `pub trait Ops` + `impl Ops for ()` 见证在场；`#[path = "lib.i.rs"] mod api_gen;` 与 `pub use api_gen::*;` 逐字不动；旧 `pub type <F> = fn(…)` 形态零命中 | 修改 |
| `lib.rs 出口面` | 回归 | 出口面不列退役名（若列则收敛）；接线行逐字不动 | 修改 |
| `report_test.rs 夹具随动()` | 修改 | 夹具 `SchemaMissing` → `ApiMissing`；落盘文本零退役键断言随 12 值词表复跑 | 修改 |
| `lib_test.rs 回归锚()` | 回归 | 协议 / 出口面 / 报告形状既有断言随动复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实临时工作区） | 零注入替身：盘上文件走真实临时目录（`TempDir` RAII）与真实 `write_artifacts` 写盘；`LocalArtifactGenerate` 用真实 `Arc` 端口实现（`ArtifactWriter` 注入点不 mock） | 全部用例 |

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/runner_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/reason_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/tools.rs` / `sdk/mount.rs` / `sdk/archi_tool.rs` / `sdk/archi_drift_view.rs` / `sdk/preclose.rs` / `sdk/atomic.rs` / `compose.rs` / `lib.rs` / `sdk/runner.rs` / `sdk/protect/reason.rs` / `archi-knowledge.md` / `archi_knowledge.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）；本章右侧含回溯重做补登的两份既改测试 `compose_test.rs` / `sdk/protect/reason_test.rs`（design 修改文件表明列）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**；存量 `AgentRuntime.schema.json` 在盘（9 op / 10 具名类型）为**旧载体（停读停写）**；`design.md` 公共 API 行 `integrations::archi_contract`（agent 工具，修改）不在旧载体的 op / 具名类型中（`## 不可测试项 1`）；测试面取 `design.md` 公共 API 表本组 1 行 + 修改文件表 + C10 + `desktop-agent-execution`（写闸全部场景）/ `desktop-archi-agent`（`archi_contract` / `archi_check` / `archi_element` / 知识 / 收口自检场景）/ `desktop-archi-api-check`（两闸 error 档走反馈边）/ `desktop-archi-api`（写闸射程按文件名 / 不判跨文件 / edit 候选正文）。**用例条件**取 `design.md` C10 + 数据模型「协议文件」与 spec 场景；旧载体 9 op 现状面按「旧载体（停读停写）」回归口径逐条登记于本段 `#### 待测功能` / `#### 用例`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/sdk/tools_test.rs`（改 + 新） | `写闸（write / edit）()` 全部行（射程 / 三类坏输入 / 回执 / edit 候选 / 非协议路径 / 不判跨文件 / 不按收录集） |
| `src/sdk/mount_test.rs`（改 + 回归） | `mount.rs archi_contract 描述五句()` / `archi_element 工具 api 参数()` 描述面 / `archi_check` 描述两槽 / 零旧词 |
| `src/sdk/archi_tool_test.rs`（改 + 新） | `integrations::archi_contract（agent 工具）()` 全部行（动作封闭 / 幂等 / 缺盘不造 / 孤儿不动 / 冲突零写盘 / 端口缺席） |
| `src/sdk/archi_drift_view_test.rs`（改 + 新） | `archi_drift_view check_problems()` / `archi_check 读面` 两槽与 12 值分槽 |
| `src/sdk/preclose_test.rs`（改 + 新） | `收口自检（preclose）()` 两槽与 `CheckError::Syntax` 文案口径 |
| `src/sdk/runner_test.rs`（改） | `sdk/runner_test.rs 夹具随动()`（`generate` 语义换 `format`；`missing` 夹具换 `unformatted`；两列与动作封闭一值） |
| `src/archi_knowledge_test.rs`（改 + 新） | `archi-knowledge.md 协议写法节()` / `archi_knowledge_test 体量重冻()`（含 **D-13** 禁针零命中 / 名字面逐名在场 / 体量四数再次重冻） / `archi_knowledge.rs 派生词表()` |
| `src/compose_test.rs`（改） | `compose.rs 锁面陈述 / 政策句()`（协议文件 / 架构契约资产（模块文档 `.md`）口径随动；锁面 glob 与 fail-closed 逐字不变） |
| `src/sdk/protect/reason_test.rs`（改） | `protect/reason.rs CONTRACT_LOCK_TEMPLATE()`（政策句 needle 随动；模板四要素 / 三条出路 / 禁复用逐字不变） |
| `src/lib_test.rs`（回归锚） | 模块级既有回归（工具面 / 封装入口 / 知识拼装入口不变） |

#### 待测功能

- `integrations::archi_contract（agent 工具）()`: 参数面 `{ action: "format"（封闭一值，required） }`；响应 `{ written: string[], unchanged: string[], conflicts: { path, reason }[] }`；`bootstrap` / `generate` 回 `is_error` 点名合法值；`element` 参数不存在；执行链 `api::format::plans` → 逐份 `ProtectRules` → `ArchiContext.writer`（`write_artifacts` 单点）；缺盘不造 / 孤儿不动 / 冲突整批零写盘 / 幂等；端口缺席 `is_error`
- `写闸（write / edit）()`: 射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（`scan::is_generated_file_name`，不读模型、不按 TOML 收录集判）；判据 = 语法 + `api::naming::verify_protocol(<语言>, <候选文本>)`（单文件、零模型）；失败 `Err` 第一行自足、带 `file:line`、零落盘；成功响应行「协议已校验」（旧「接口已校验」零命中）；`edit` 校验替换后完整候选正文；非协议路径零校验照旧；不碰 `ProtectRules` / 沙箱 / 写权
- `archi_check 读面（sdk/archi_drift_view + archi_tool）()`: `artifacts` 换 `{ unformatted, orphaned }`（与 IPC 同源 `format::artifact_check`）；`apiErrors` / `apiWarnings` 分槽随 12 值词表；描述面零 `mismatched` / `missing` / `scope` 三档措辞
- `archi_drift_view check_problems()`: `artifacts` 两槽；12 值分槽；两新闸 error 档走反馈边、`protocolUnlinked` warn 不进 `passed`
- `archi_element 工具 api 参数()`: 三态散文（省略 / `"none"` / 路径 + 形态约束）；`ApiStatus::ALL` 退休、`api` 不再进派生词表；写面 warnings 随 C1
- `mount.rs archi_contract 描述五句()`: 用途 / 缺盘不造 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置；参数去 `element`、`action` 封闭一值（`required = ["action"]`）
- `收口自检（preclose）()`: `artifact_check` 换 `format::artifact_check` 两槽；载荷随 `check_problems`；`CheckError::Syntax` 文案口径
- `archi-knowledge.md 协议写法节()`: 删 schema / `x-` 五项 / reexport 语法教学；新增「协议写法」节（Rust `pub trait Ops` / RPITIT `-> impl Future<Output = T> + Send` / `impl Ops for ()` / `#[path] mod api_gen`；TS `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9）；三资产分工与 `api` 三态；工具面 `format`；**D-13**：只留作者须知 + 一句指路（「实现侧接线 / 见证 / 跨元素纪律见协议文件头注释，`archi_contract(action = "format")` 刷」），实现侧须知句干与专有词（`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196`、`super::…` 转发句、「MUST NOT use 实现文件」/「MUST NOT import 实现文件」句、「relation 的 `apis ∪ types`」列名句、接线安装句、`const _: T = x`）零命中
- `archi_knowledge_test 体量重冻()`: needle 集随动（协议约定逐名在场 + schema 词汇零命中 + **D-13 禁针零命中** + **名字面逐名在场**（AC-10 点名约定名））；体量四数（两处精确 `assert_eq!` + 两门限文案）按删句后的实测同批**再次重冻**（MUST NOT 抬锚）
- `sdk/runner_test.rs 夹具随动()`: `generate_differing_root` 夹具从「`.i.ts` 未落盘 ⇒ `missing`」换「在盘协议文件缺头注释块 ⇒ `unformatted`」；`artifact_check` / `archi_contract` 相关断言随 `unformatted` / `orphaned` 两列与动作封闭一值
- `archi_knowledge.rs 派生词表()`: 去 `ApiStatus::ALL`；资产路径口径随动（`models/` 只住 `.md`）
- `compose.rs 锁面陈述 / 政策句()`: 锁面两条 glob 与 fail-closed 判定逐字不变；doc / 政策句换协议口径（「两类生成物（.i.rs / .i.ts）」→「协议文件（.i.rs / .i.ts）」；「接口定义（.schema.json）与模块文档（.md）」→「架构契约资产（模块文档 .md）」；`ComposedTurn.artifact_writer`「生成物写盘端口」→「协议写盘端口」；`model_write_lock` doc 换「模型声明与模块文档」与 `apiMissing` 新语义句）
- `sdk/protect/reason.rs CONTRACT_LOCK_TEMPLATE()`: 政策句换「架构契约资产（模块文档 .md）」（`.schema.json` 已停读停写，`models/**` 只住 `.md`）；模板四要素 / 三条出路 / 禁复用 `SESSION_LOCK_TEMPLATE` 逐字不变
- `sdk/runner.rs doc()`: doc 注释换协议口径（`artifact_writer` / `PumpPayload`「生成物写盘端口」→「协议写盘端口」、`archi_contract(generate)` → `archi_contract(action = "format")`）；注入缝 / 字段 / 签名逐字不变
- `lib.rs doc()`: `EngineFacade.artifact_writer` / `with_artifact_writer` doc 换「协议写盘端口」、`archi_contract(generate)` → `archi_contract(action = "format")`；字段 / 签名逐字不变

**旧载体接口面（`archi_detail` `assets.interface` 读数现状；旧 `AgentRuntime.schema.json` = 旧载体（停读停写），D26；不作本变更新增 / 修改条目的契约证据；`design.md` 处置 = 接口面留白 / 无可用契约；本批零行为改动，按回归口径逐条登记）**

- `catalog()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `parse_model_spec()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `compose_turn()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `tool_surface()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `write_atomic()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `init_engine_log()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `append_engine_log()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `install_engine_panic_hook()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `session_query()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `integrations::archi_contract（agent 工具）()` 动作面 | 正向 / 异常 | `action = "format"` 走通；`bootstrap` / `generate` / 缺失 `action` / 非法值 → `is_error` 点名合法值 `format`；`element` 参数不存在（传即拒） | 修改 |
| `archi_contract` 幂等与缺盘 | 边界 | 连续两次 `format` 第二次 `written = []`（`unchanged` 非空）；协议不在盘不造文件；盘上孤儿 `.i.*` 不动且不进 `written` | 修改 |
| `archi_contract` 冲突与端口缺席 | 异常 | `ProtectRules` 冲突 → 整批零写盘并回 `conflicts` 列表；`ArchiContext.writer` 缺席 → `is_error`；坏模型 → `is_error` | 修改 |
| `archi_contract` 响应形状 | 边界 | `{ written, unchanged, conflicts }` 三键：空数组 / 单元素 / 多元素 / `conflicts` 带 `{path, reason}` | 修改 |
| `写闸（write / edit）()` 射程 | 正向 / 异常 | `<主干>.i.rs` / `<主干>.i.ts` 命中闸；非协议路径（`.rs` / `.md` / 其他）零校验照旧；文件名判据不看模型（不读 TOML 收录集：收录集外 `.i.rs` 也进闸） | 修改 |
| 写闸 负向形态 | 异常 | trait 名非 `Ops` / 语法错 / 文件内重名 / TS `declare async` / 缺 `public` → 各一条 `Err`、带 `file:line`、盘上零变化 | 修改 |
| 写闸 合法回执 | 正向 | 合法协议落盘并回执「协议已校验」；旧「接口已校验」零命中 | 修改 |
| 写闸 `edit` 候选正文 | 边界 | `edit` 校验替换后的完整候选正文（非旧文 / 片断）；候选非法 → `Err` 零落盘 | 修改 |
| 写闸 不判跨文件 | 边界 | 协议 `use` 指向实现文件 / 未声明依赖 → 写闸通过（不越权判跨文件），留轮末 `archi_check` | 修改 |
| `archi_check 读面（sdk/archi_drift_view + archi_tool）()` | 正向 / 异常 | `artifacts` 两槽 `{ unformatted, orphaned }` 与 IPC 同源（逐字段同源对比）；`apiErrors` / `apiWarnings` 分槽随 12 值；描述面零 `mismatched` / `missing` / `scope` 三档措辞 | 修改 |
| `archi_drift_view check_problems()` | 正向 / 边界 | `artifacts` 两槽；两新闸 error 档进反馈边；`protocolUnlinked` 恒 warn 不进 `passed`；`passed` / `status` 派生不变 | 修改 |
| `archi_element 工具 api 参数()` | 正向 / 异常 | 三态散文（省略 / `"none"` / 路径）与形态约束在场；`declared` 零命中；`ApiStatus::ALL` 退休；`api` 三元值经写工具落盘后 warnings 随 C1 | 修改 |
| `mount.rs archi_contract 描述五句()` | 正向 / 异常 | 五句语义逐句在场（用途 / 缺盘不造 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置）；`required = ["action"]`；`element` 参数零命中 | 修改 |
| `收口自检（preclose）()` | 正向 / 边界 | `artifact_check` 换 `format::artifact_check` 两槽；载荷随 `check_problems`；`CheckError::Syntax` 文案口径；非 archi 会话零射程 | 修改 |
| `archi-knowledge.md 协议写法节()` | 正向 / 异常 | 协议约定逐名在场（`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen` / `Promise<T>` / `public` / T1–T9）；schema 词汇零命中（`.schema.json` / `x-function` / `x-class` / `$defs` / `bootstrap`）；七段结构在骨架内可指认；**D-13** 禁针零命中（`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196`、`super::…` 转发句、「MUST NOT use 实现文件」/「MUST NOT import 实现文件」句、「relation 的 `apis ∪ types`」列名句、接线安装句、`const _: T = x`）；一句指路句在场（实现侧须知唯一来源归 `api/format.rs` 头注释常量） | 修改 |
| `archi_knowledge_test 体量重冻()` | 边界 / 异常 | 两处精确 `assert_eq!` 与两门限文案按删句后的实测同批**再次重冻**（MUST NOT 抬锚；超限压缩同段冗余、不删七段）；全文体量在重冻门限内；**名字面逐名在场**（AC-10 点名约定名） | 修改 |
| `sdk/runner_test.rs 夹具随动()` | 正向 / 异常 | 在盘协议文件缺头注释块 → 进 `unformatted`；旧 `missing` 夹具零命中；两列与 `archi_contract(action = "format")` 断言复跑 | 修改 |
| `archi_knowledge.rs 派生词表()` | 回归 | 派生词表去 `ApiStatus::ALL`；`models/` 只住 `.md` 口径随动；拼装失败降级臂保留 | 修改 |
| `compose.rs 锁面陈述 / 政策句()` | 正向 / 回归 | 锁面陈述为「协议文件（.i.rs / .i.ts）」（零「两类生成物」）；政策句「架构契约资产（模块文档 .md）」（旧「接口定义（.schema.json）与模块文档（.md）」零命中）；锁面两条 glob 与 fail-closed 判定、`model_write_lock` / `ComposedTurn.artifact_writer` 形状逐字不变 | 修改 |
| `protect/reason.rs CONTRACT_LOCK_TEMPLATE()` | 正向 / 回归 | 模板政策句 needles 在场（「架构契约资产（模块文档 `.md`）」）；`.schema.json` 零命中；模板四要素 / 三条出路 / 禁复用 `SESSION_LOCK_TEMPLATE` 逐字不变 | 修改 |
| `sdk/runner.rs doc()` | 回归 | doc 文案换协议口径（「协议写盘端口」/ `archi_contract(action = "format")`）；注入缝 / 字段 / 签名逐字不变（编译面 + 源码自证） | 修改 |
| `lib.rs doc()` | 回归 | doc 文案换协议口径（「协议写盘端口」/ `archi_contract(action = "format")`）；字段 / 签名逐字不变 | 修改 |
| `lib_test.rs 回归锚()` | 回归 | 模块级既有回归（工具面入口 / 知识拼装）原样复跑 | 回归 |

| `catalog()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `parse_model_spec()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `compose_turn()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `tool_surface()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `write_atomic()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `init_engine_log()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `append_engine_log()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `install_engine_panic_hook()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `session_query()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（写闸 / `archi_contract` 写盘） | 真实临时目录（`tempfile::TempDir`）；写闸的「失败零落盘」以真实盘上字节对比断言；`ProtectRules` 用真实规则集，冲突场景经临时目录上只读 / 受保护路径构造 | `写闸` / `archi_contract` / `preclose` 用例 |
| `ArchiContext.writer`（注入端口） | 被测 API 的显式注入依赖：传真实 `ArtifactWriter` 实现（写盘单点 `write_artifacts`）落临时目录；「端口缺席」臂传 `None` 构造 | `archi_contract` / `archi_check` 用例 |
| 知识文本 | 零 mock：`include_str!` 读真实 `archi-knowledge.md`（与运行时同一份字节） | 知识 / 体量锚用例 |

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/archi/mod_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`commands/archi/mod.rs` / `commands/mod.rs` / `commands/atomic.rs` / `commands/{change_flow,exec,env}/mod.rs` / `src/lib.i.rs` / `bindings/mod_test.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`；`bindings/mod_test.rs` 是测试文件，列右侧）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**；存量 `Shell.schema.json` 在盘（74 op / 28 具名类型）为**旧载体（停读停写）**，与 design 三处换面（`archi_api_format` 新增 / `archi_api_generate` 删除 / `archi_api_check` 三键出参）不对应（`## 不可测试项 1`）⇒ 测试面取 `design.md` 公共 API 表本组 4 行 + 修改文件表 + C9 + `desktop-archi-model`（七命令在册且恰一个写面 / `archi_module` 出参两路径）/ `desktop-archi-contract-panel`（检查命令 / 生成命令契约）/ `desktop-ipc-type-bindings`（清单守卫与退场断言）场景；旧载体 74 op 现状面按「旧载体（停读停写）」回归口径逐条登记于本段 `#### 待测功能` / `#### 用例`。**零命中射程注（经 D-10 ② 修订）**：`archi_api_generate` 的零命中射程 = bindings 产物 + 命令面 + 前端 + `src/lib.i.rs` 两行对齐后的协议面（D-10 ②）；不含其余 22 份逐字不动的既有协议 `.i.rs`（D25 经 D-10 修订）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/commands/archi/mod_test.rs`（改 + 新） | `archi_api_format()` / `archi_api_format_inner()` / `archi_api_check()` / `archi_api_check_inner()` / `archi_api_generate` 删除 / 模块头 doc 行 |
| `src/bindings/mod_test.rs`（改 + 新） | `bindings/mod_test 清单守卫()` 全部行 |
| `src/lib_test.rs`（改 + 回归） | `all_commands! 登记()`（命令数与 archi 段 7 条持衡）+ `all_commands登记_archi段七条且换名不增条()`（design 修改文件表明列；用例内容归测试相位）+ 既有入口回归 |

#### 待测功能

- `archi_api_format()`: IPC 新增（薄包装：`check_root` → `api::format::plans` → `write_artifacts` → 错误映射）；唯一写命令
- `archi_api_format_inner()`: 同上（`root: &Path` 入口）
- `archi_api_generate()` / `archi_api_generate_inner()`（删除）: 命令面零命中（**射程 = bindings 产物 + 命令面 + 前端 + `src/lib.i.rs` 两行对齐后的协议面（D-10 ②）**；不含其余 22 份逐字不动的既有协议 `.i.rs`，D25 经 D-10 修订）
- `archi_api_check()` / `archi_api_check_inner()`: 出参换 `ArchiApiCheck` 三键 `{ meta, unformatted, orphaned }`
- `all_commands! 登记()`: `archi_api_generate` → `archi_api_format`（同位置换名，命令数 7 不变、archi 段仍 7 条、写命令恰 1 条）
- `bindings/mod_test.rs 清单守卫()`: `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 长度 7 不变；`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测删 `ApiStatus`；尾部追加序断言换 `archi_api_format`；退场断言（`schemaPath` / `generatedPath` / `mismatched` / `missing` 零命中）
- `commands/archi/mod.rs 模块头 doc()`: 七命令、写命令 `archi_api_format`、零领域规则、零 `fs::write`
- `all_commands登记_archi段七条且换名不增条()`: 登记面条目数持衡 / archi 段仍 7 条含 `archi_api_format` / `archi_api_generate` 零命中 / 尾部追加序 / 写命令恰 1 条
- `src/lib.i.rs 两行对齐()`: **D-10 ②** 第 350 行 `pub type ArchiApiGenerate = fn(&str) -> Result<serde_json::Value, String>;` → `pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;`、第 426 行 `const _: ArchiApiGenerate = super::archi_api_generate;` → `const _: ArchiApiFormat = super::archi_api_format;`；其余逐字不动（未接线、不进编译）；`ArchiApiGenerate` 旧声明清零 ⇒ `apiUnfulfilled`（P3 有代码 error）归零
- `doc 随动（commands/{change_flow,exec,env}/mod.rs + commands/atomic.rs）`: doc / 行注释换协议口径（「协议写盘端口」/「协议格式整理」/「specta 绑定」；零 `archi_api_generate`）；行为与签名逐字不变

**旧载体接口面（`archi_detail` `assets.interface` 读数现状；旧 `Shell.schema.json` = 旧载体（停读停写），D26；不作本变更新增 / 修改条目的契约证据；`design.md` 处置 = 接口面留白 / 无可用契约；本批仅命令面三处换面——`archi_api_format` 新增 / `archi_api_generate` 删除 / `archi_api_check` 出参三键——其余 op 零行为改动，按回归口径逐条登记）**

- `export_bindings()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_agent_providers()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `save_agent_provider()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `delete_agent_provider()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_model_catalog()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_agent_instances()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `save_agent_instance()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `delete_agent_instance()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `get_default_agent_instance()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `set_default_agent_instance()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_graph()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_module()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_change_summary()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_drift()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_file_tree()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archi_api_check()`（旧载体 op）: 出参换三键（见本章 `archi_api_check()` / `archi_api_check_inner()` 行）
- `archi_api_generate()`（旧载体 op）: 命令面删除（见本章 `archi_api_generate / archi_api_generate_inner` 删除行）
- `change_flow_start()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `change_flow_stop()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `change_flow_answer()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `change_flow_confirm()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `change_flow_watch()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_changes()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `get_change_detail()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `read_artifact()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `exec_output_path()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `read_exec_command()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `read_exec_output_delta()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `get_change_test_report()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `create_change()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `archive_change()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `delete_change()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `workspace_config()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `workspace_config_apply()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `db_models()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `db_records()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_start()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_stop()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_answer()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_steer()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_interrupt()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_session_watch()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_sessions()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `agent_session_transcript()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `session_detail()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `session_tool_surface()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_change_chat_sessions()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_archi_chat_sessions()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_config_chat_sessions()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `scan_explores()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `explore_doc_path()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_explore_records()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `create_explore_record()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `rename_explore_record()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `delete_explore_record()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `update_explore_title()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `update_explore_workflow_type()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `ensure_explore_session()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `promote_explore()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `read_file()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `notification_subscribe()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `notification_list()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `notification_mark_read()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `notification_mark_all_read()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `notification_record()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `code_stats()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `update_check()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `update_download()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `update_install()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `watch_subscribe()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `watch_unsubscribe()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `list_workspaces()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `add_workspace()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `remove_workspace()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_api_format()` | 正向 | 合法工作区 → 返回 `ArchiApiWriteOutcome { written, unchanged }`；只增只改不删；缺盘不造 | 新增 |
| `archi_api_format()` 幂等 | 边界 | 连续两次调用第二次 `written = []`、`unchanged` 非空、mtime 不动 | 新增 |
| `archi_api_format()` 异常 | 异常 | 根非法 / 模型结构错 / 坏块 → `Err` 且零写盘 | 新增 |
| `archi_api_format_inner()` | 正向 | 与 IPC 包装同一结果（`&Path` 入口）；错误映射同形 | 新增 |
| `archi_api_generate / archi_api_generate_inner` 删除 | 异常 | 命令面源码 / 注册表 / 前端零命中（删除即零命中；射程 = bindings 产物 + 命令面 + 前端 + `src/lib.i.rs` 两行对齐后的协议面（**D-10 ②**），**不含**其余 22 份逐字不动的既有协议 `.i.rs`，D25 经 D-10 修订） | 修改 |
| `archi_api_check()` / `archi_api_check_inner()` | 正向 / 边界 | 出参三键 `{ meta, unformatted, orphaned }`；`mismatched` / `missing` 零命中；`unformatted` 非空不动写盘、不删文件 | 修改 |
| `all_commands! 登记()` | 正向 / 边界 | 命令数 7 不变、archi 段仍 7 条、写命令恰 1 条；清单同位置换名（尾部追加序不变） | 修改 |
| `all_commands登记_archi段七条且换名不增条()` | 正向 / 异常 | 登记面条目数持衡；archi 段仍 7 条含 `archi_api_format`、`archi_api_generate` 零命中；尾部追加序；写命令恰 1 条（design 修改文件表明列用例，内容归测试相位） | 新增 |
| `src/lib.i.rs 两行对齐()` | 正向 / 边界 | 协议文件含 `ArchiApiFormat` 类型与 `const _: ArchiApiFormat = super::archi_api_format;` 两行；本文件 `ArchiApiGenerate` 零命中；其余类型段逐字不动；未接线（零新增 `#[path]`）；`apiUnfulfilled`（P3 有代码 error）归零锚 | 修改 |
| `doc 随动（commands/{change_flow,exec,env}/mod.rs / atomic.rs）` | 回归 | doc / 行注释换协议口径（「协议写盘端口」/「协议格式整理」/「specta 绑定」；零 `archi_api_generate`）；行为与签名逐字不变（编译面） | 修改 |
| `bindings/mod_test.rs 清单守卫()` | 正向 / 异常 | 五清单计数按实测（`COMMAND_NAMES` 7 / `COMMAND_WRAPPERS` 7 / `ARCHI_COMMANDS` 7）；`archiApiFormat` 在场、`archiApiGenerate` 零命中；`ApiStatus` 删出 `DTO_TYPES` / `ARCHI_DTO_TYPES`；退场键零命中；清单不同步即红 | 修改 |
| `commands/archi/mod.rs 模块头 doc()` | 正向 | 模块头七命令、写命令 `archi_api_format`；零 `archi_api_generate`；零 `fs::write` 自证 | 修改 |
| `lib_test.rs 回归锚()` | 回归 | 既有 `all_commands!` 条目数与注册断言复跑 | 回归 |

| `export_bindings()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_agent_providers()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `save_agent_provider()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `delete_agent_provider()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_model_catalog()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_agent_instances()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `save_agent_instance()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `delete_agent_instance()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `get_default_agent_instance()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `set_default_agent_instance()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_graph()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_module()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_change_summary()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_drift()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_file_tree()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archi_api_check()`（旧载体 op） | 回归 | 既有三键出参用例（见本章 `archi_api_check()` / `archi_api_check_inner()` 行） | 修改 |
| `archi_api_generate()`（旧载体 op） | 回归 | 命令面删除（见本章 `archi_api_generate / archi_api_generate_inner` 删除行） | 修改 |
| `change_flow_start()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `change_flow_stop()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `change_flow_answer()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `change_flow_confirm()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `change_flow_watch()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_changes()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `get_change_detail()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `read_artifact()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `exec_output_path()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `read_exec_command()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `read_exec_output_delta()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `get_change_test_report()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `create_change()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `archive_change()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `delete_change()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `workspace_config()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `workspace_config_apply()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `db_models()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `db_records()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_start()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_stop()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_answer()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_steer()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_interrupt()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_session_watch()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_sessions()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `agent_session_transcript()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `session_detail()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `session_tool_surface()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_change_chat_sessions()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_archi_chat_sessions()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_config_chat_sessions()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `scan_explores()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `explore_doc_path()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_explore_records()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `create_explore_record()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `rename_explore_record()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `delete_explore_record()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `update_explore_title()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `update_explore_workflow_type()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `ensure_explore_session()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `promote_explore()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `read_file()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `notification_subscribe()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `notification_list()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `notification_mark_read()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `notification_mark_all_read()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `notification_record()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `code_stats()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `update_check()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `update_download()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `update_install()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `watch_subscribe()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `watch_unsubscribe()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `list_workspaces()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `add_workspace()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `remove_workspace()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实临时工作区） | 零注入替身：命令薄包装走真实 `check_root` + 真实临时工作区 + 真实 `write_artifacts`；`bindings/mod_test.rs` 只读生成物源码文本与清单常量（无 IO 替身） | 全部用例 |

### Backend.Core.Workflow -> packages/desktop/src-tauri/crates/core/workflow/src/lib_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`prompts/*.md`（9 份）/ `write/phase_table.rs` / `state.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（旧载体（停读停写））；存量 `Workflow.schema.json` 在盘（9 op / 77 具名类型），本批零接口 diff；`design.md` 公共 API / 类型定义两表本组零行 ⇒ 按 design 声明「接口面留白 / 无可用契约」与过程 4b 退回：测试面取 `design.md` 修改文件表（9 份 prompt md 的契约纪律句 / `write/phase_table.rs` 步注释 / `state.rs` doc）+ C11 + `desktop-phase-prompts` 场景（`schema 词汇在 prompt 语料内零命中` / `dev-design / code-analyze 指示协议写法与 format` / `implementation-generator 契约纪律句换协议口径` / `矩阵与枚举环闭合`）。**不 grep 源文件导出声明或虚构条目**；旧载体 9 op 现状面按「旧载体（停读停写）」回归口径逐条登记于本段 `#### 待测功能` / `#### 用例`。

<!-- 该模块无有效契约（存量 schema 为旧载体、本相位不写契约资产）且 design.md 公共 API 表本组零行；待测功能取 design.md 修改文件表 + C11 + `desktop-phase-prompts` 场景（非源码导出推定）。 -->

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/write/phase_table_test.rs`（改 + 新） | 9 份 prompt 的 needle / 零命中断言 + `phase_table.rs 步注释()` + 工具矩阵与步序列回归 + `state.rs doc()` 语料锚 |
| `src/lib_test.rs`（回归锚） | 入口级既有回归（相位表装配入口） |

#### 待测功能

- `proposal-planner.md 两条禁令()`: MUST NOT 写 `.i.rs` / `.i.ts`、MUST NOT 调 `archi_contract`；`api` 三态进登记预测；「导出名归协议文件」；工具矩阵不变（零 `archi_trace`）
- `dev-design-planner.md 协议口径()`: 原生写法（`trait Ops` / `export declare` / 见证 / 接线 / 红线三句）；`api = "none"` 留白禁编造导出；`archi_contract(action = "format")` 刷头注释块且 MUST NOT 手改块内文本；写闸只查语法 + 命名、跨元素由 `archi_check` 报；零 `bootstrap` / `generate` / `.schema.json` / `schemaPath` / `generatedPath`
- `code-analyze-planner.md 协议口径()`: 与 dev-design 同形（test-only 协议作者）
- `implementation-generator.md 契约纪律句()`: 不改协议 / `archi_check` 逐条修 / 两条出路 / 继承协议类型先整读协议文件 / 红线；零 `archi_contract`；「生成物」改「协议」；锁定句零 ASCII 子串 `archi`
- `test-design-planner.md / test-design-evaluator.md 口径()`: 契约资产核对对象换协议文件；接口面留白写 `api = "none"`；零协议语法教学、零 schema 词汇
- `dev-design-evaluator.md / code-analyze-evaluator.md / code-review-evaluator.md 口径()`: 接口面读数经 `archi_detail`；CA9 / C11 对象换协议文件；零 `archi_contract` / schema 词汇；evaluator md 零 `backtrack`
- `phase_table.rs 步注释()`: 「契约生成」→「协议格式整理」口径（D-1）；步序列 / `on_fail` / `ARCHI_FEEDBACK_LIMIT` 逐字不变
- `state.rs doc()`: `StepNode::ApiGenerate` / `RunStepKind::ApiGenerate` 两处 doc 换口；变体名 / `as_str` 值 `api_generate` 不变
- `phase_table_test.rs 语料随动()`: prompt 文本断言（`.schema.json` / `x-function` / `x-class` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` / `schemaPath` / `generatedPath` 零命中；协议约定逐名在场：`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen`）；步序断言 `Executor → ApiGenerate → ArchiCheck → Evaluator` 不变；工具矩阵不变；锁句零 ASCII 子串 `archi`

**旧载体接口面（`archi_detail` `assets.interface` 读数现状；旧 `Workflow.schema.json` = 旧载体（停读停写），D26；不作本变更新增 / 修改条目的契约证据；`design.md` 处置 = 接口面留白 / 无可用契约；本批零行为改动，按回归口径逐条登记）**

- `backtrack_window_section()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `checklist_entries()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `derive_verdict()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `iso_from_millis()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `locate_change()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `phase_table()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `read_artifact()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `run_finish()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `run_start()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `proposal-planner.md 两条禁令()` | 正向 / 异常 | 两条禁令措辞在场（零 `.i.rs` / `.i.ts` 写入指令、零 `archi_contract` 调用）；`api` 三态进场；「导出名归协议文件」在场；零 `.schema.json` / `x-function` / `$defs` / `bootstrap` / `generate` | 修改 |
| `dev-design-planner.md 协议口径()` | 正向 / 异常 | `trait Ops` / `export declare` / 见证 / 接线 / 红线三句在场；`api = "none"` 留白句在场；`archi_contract(action = "format")` 在场；`.schema.json` / `bootstrap` / `generate` / `schemaPath` / `generatedPath` 零命中 | 修改 |
| `code-analyze-planner.md 协议口径()` | 正向 / 回归 | 与 dev-design 同形（配对比较；差异仅文件子表语义）；协议约定逐名在场、旧词零命中 | 修改 |
| `implementation-generator.md 契约纪律句()` | 正向 / 异常 | 五项纪律句在场（不改协议 / 逐条修 / 两条出路 / 继承类型 / 红线）；零 `archi_contract`；「生成物」零命中；锁定句零 ASCII 子串 `archi` | 修改 |
| `test-design-planner.md / test-design-evaluator.md 口径()` | 正向 / 异常 | 契约资产对象换协议文件（零 `.schema.json` 教法 / 零协议语法教法）；`api = "none"` 留白合法态在场；零 schema 词汇 | 修改 |
| `dev-design-evaluator.md / code-analyze-evaluator.md / code-review-evaluator.md 口径()` | 正向 / 异常 | 接口面经 `archi_detail`；CA9 / C11 对象换协议文件；零 `archi_contract` / schema 词汇 / `backtrack` | 修改 |
| `phase_table.rs 步注释()` | 正向 / 边界 | 「协议格式整理」口径在场、旧「契约生成」零命中；步序列 `Executor → ApiGenerate → ArchiCheck → Evaluator` 与 `on_fail` / `ARCHI_FEEDBACK_LIMIT` 逐字不变 | 修改 |
| `state.rs doc()` | 正向 | `StepNode::ApiGenerate` / `RunStepKind::ApiGenerate` doc 换口；变体名 / `as_str` 值 `api_generate` 不变 | 修改 |
| `phase_table_test.rs 语料随动()` 零命中 | 异常 | 九份 prompt 语料零 `.schema.json` / `x-function` / `x-class` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` / `schemaPath` / `generatedPath` | 修改 |
| `phase_table_test.rs 语料随动()` 在场 | 正向 | 协议约定逐名在场：`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen`；工具矩阵与步序断言不变；enumer 环闭合 | 修改 |
| `lib_test.rs 回归锚()` | 回归 | 相位表装配入口既有回归原样复跑 | 回归 |

| `backtrack_window_section()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `checklist_entries()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `derive_verdict()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `iso_from_millis()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `locate_change()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `phase_table()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `read_artifact()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `run_finish()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `run_start()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：经既有 `prompt_text(name)` 用真实读盘读产品 prompt（编译期 `include_str!` 的同一份字节）；`phase_table()` 内嵌文本 | 全部用例 |

### Backend.Core.Orchestration.Steps -> packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`design.md` 修改意图记 `内部实现`（形状不变），但 `steps_test.rs` 的未装配文案 needle 随动为 design 明列（`修改文件表`）⇒ 出模块级章节承接**既有断言随动 + 既有回归**，不新设行为用例；不适用「无测试变更」空白记录。`steps.rs` 为模块内文件（登记 `## 间接覆盖`）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（旧载体（停读停写））；存量 `Steps.schema.json` 在盘（3 op `change_branch` / `check_rebase_halfway` / `clip_reason` / 1 具名类型 `LocalToolSteps`）本批零接口 diff ⇒ 旧载体 3 op + 1 类型按**回归口径**逐条列条目；行为条件取 `design.md` 修改文件表 `steps.rs` / `steps_test.rs` 两行 + C8 / D-1 + `desktop-change-orchestration` 相关口径（未装配拒绝静默成功语义不变）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/steps_test.rs`（改 + 回归） | 契约面 4 条回归行 + `steps.rs 未装配文案()` 随动行 + `ApiGenerate` 转发臂回归 |

#### 待测功能

- `change_branch()`: 契约面 op（回归口径；分支名派生行为不变）
- `check_rebase_halfway()`: 契约面 op（回归口径；rebase 半程检出不变）
- `clip_reason()`: 契约面 op（回归口径；文案截断不变）
- `LocalToolSteps`: 契约面类型（回归口径）
- `steps.rs 未装配文案()`: 「契约生成 runner 未装配（组合根缺 `ArtifactGenerateRunner`）——拒绝静默成功」→「协议格式 runner」口径；`ArtifactGenerateRunner` needle 保留；`ToolCommand::ApiGenerate` 臂转发 `generate.run(&step.root, cancel)` 逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `steps.rs 未装配文案()` | 正向 / 异常 | 未装配（`generate = None`）走 `ApiGenerate` → `Err` 文案含新「协议格式 runner」口径与 `ArtifactGenerateRunner`；旧「契约生成 runner 未装配」零命中 | 修改 |
| `ApiGenerate` 转发臂 | 回归 | `generate = Some(fake)` 时 `root` / `cancel` 逐字透传，产出 `ToolStepOutput::ApiGenerate` 与 fake 结果一致 | 回归 |
| `StepKind` 词面 | 回归 | `StepKind` 零 `api_generate` 词面（既有断言原样复跑） | 回归 |
| `change_branch()` | 回归 | 既有分支名派生断言原样复跑（空 / 常规 / 特殊字符边界） | 回归 |
| `check_rebase_halfway()` | 回归 | 既有 rebase 半程检出断言原样复跑 | 回归 |
| `clip_reason()` | 回归 | 既有文案截断断言原样复跑（短文案 / 超长文案边界） | 回归 |
| `LocalToolSteps` | 回归 | 既有构造 / 装配断言原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `ArtifactGenerateRunner`（被测 API 显式入参） | 测试内构造真实端口实现（`fake` 闭包实现 `ArtifactGenerateRunner`）作为 `LocalToolSteps` 构造入参；「未装配」臂传 `None` | `ApiGenerate` 转发 / 未装配文案用例 |
| 无其他 mock | 零注入替身：步骤端口为真实结构，取消标志用真实取消对象 | 其余回归用例 |

### Backend.Core.Orchestration.Port -> packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`design.md` 修改意图记 `内部实现`（形状逐字不变），但 `port_test.rs` 的段界锚随动（`/// 契约生成缝` → `/// 协议格式整理缝`）为 design 明列（修改文件表）⇒ 模块级章节承接**既有断言随动 + 既有回归**，不新设行为用例；不适用「无测试变更」空白记录（见 `## 不可测试项 4`）。`port.rs` 为模块内文件（登记 `## 间接覆盖`）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（旧载体（停读停写））；存量 `Port.schema.json` 在盘（0 op / 34 具名类型）本批零接口 diff ⇒ 无有效契约；测试面取 `design.md` 修改文件表 `port.rs` / `port_test.rs` 两行 + D-1 + `desktop-change-orchestration` 相关口径（`ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 变体与形状逐字不变）；旧载体 34 具名类型停读停写、不逐条取数（按回归口径由既有 `port_test.rs` 复跑）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/port_test.rs`（改 + 回归） | `port.rs 协议格式整理缝 doc()` / `port_test.rs 段界锚随动()` + `ArtifactGenerateRunner` 形状回归 |

#### 待测功能

- `port.rs 协议格式整理缝 doc()`: `ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 的「契约生成 / 渲染 / 生成物」措辞换「协议格式整理 / `archi::api::format::plans` / 头注释块」口径（D-1）；变体、字段、trait 签名逐字不变
- `port_test.rs 段界锚随动()`: `archi_check_runner_region` 的段界锚 `/// 契约生成缝` → `/// 协议格式整理缝`；其余形状断言逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `port.rs 协议格式整理缝 doc()` | 正向 / 回归 | 段界锚 `/// 协议格式整理缝` 在场、旧 `/// 契约生成缝` 零命中；`ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 变体、字段、trait 签名逐字不变（源码自证 + 编译面） | 修改 |
| `port_test.rs 段界锚随动()` | 正向 | `archi_check_runner_region` 以新段界锚切片仍命中 `ArtifactGenerateRunner` 定义区；既有形状断言原样复跑 | 修改 |
| `ArtifactGenerateRunner 形状回归` | 回归 | 既有端口形状 / 载荷字段断言原样复跑（`ArtifactGenerateOutcome` 四字段语义不变） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：`port_test.rs` 只读 `include_str!` 的本模块源码片段与类型形状断言，无 IO / 进程边界 | 全部用例 |

### Backend.Core.Orchestration.Run -> packages/desktop/src-tauri/crates/core/orchestration/src/run/walker_test.rs / packages/desktop/src-tauri/crates/core/orchestration/src/run/run_history_test.rs / packages/desktop/src-tauri/crates/core/orchestration/src/run/snapshot_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/orchestration/src/run/mod.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；入口 `run/mod.rs` 的入口同级测试 `run/mod_test.rs` 不在盘（不为凑落点新建），本批随动测试为右侧首项 `run/walker_test.rs`，并列入既有 `run/run_history_test.rs` / `run/snapshot_test.rs` 回归锚（见 `## 不可测试项 3` 说明）。`design.md` 修改意图记 `内部实现`（形状逐字不变），但 `run/walker.rs` 文案换口与 `walker_test.rs` needle 随动为 design 明列 ⇒ 模块级章节承接**既有断言随动 + 既有回归**，不新设行为用例（见 `## 不可测试项 4`）。`run/walker.rs` 为模块内文件（登记 `## 间接覆盖`）。

**测试面**：`design.md` 处置 = **接口面留白 / 无可用契约**（旧载体（停读停写））；存量 `Run.schema.json` 在盘（2 op `walk_run` / `new_run_id` / 2 具名类型 `StoreRunHistory` / `StoreSnapshot`）本批零接口 diff ⇒ 测试面取 `design.md` 修改文件表 `run/walker.rs` / `run/walker_test.rs` 两行 + D-1 + 数据模型；旧载体 op 现状面按「旧载体（停读停写）」回归口径逐条登记于本段 `#### 待测功能` / `#### 用例`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/run/walker_test.rs`（改 + 回归） | `walker.rs step_api_generate 文案()` 全部行 + 反馈边透传回归 + 旧载体 op 回归 |
| `src/run/run_history_test.rs` / `src/run/snapshot_test.rs`（回归锚） | 既有运行史 / 快照断言原样复跑（形状不变） |

#### 待测功能

- `walker.rs step_api_generate 文案()`: `step_api_generate` 的步 doc 与 `fix_prompt` 里 `.schema.json` 死指代与「契约生成」措辞换「协议格式整理 / 协议文件或模型声明」口径（D-1）；成功 detail / 零产出 detail / 反馈 prompt 的「生成物」措辞随换；`ChangeStepKind::ApiGenerate => RunStepKind::ApiGenerate` 与 `as_str` 值 `api_generate` 逐字不变
- `run/walker.rs 反馈边透传()`: 反馈边只透传 `outcome.diagnostics`；`ARCHI_FEEDBACK_LIMIT` 不变（形状逐字不变）
- `walk_run()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `new_run_id()`（旧载体 op）: 既有行为不变（回归口径；旧载体停读停写）
- `StoreRunHistory` / `StoreSnapshot`（旧载体类型）: 形状逐字不变（回归口径）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `walker.rs step_api_generate 文案()` 成功 / 零产出 | 正向 / 边界 | 成功 detail 与零产出 detail 换「协议格式整理」口径；`.schema.json` 零命中 | 修改 |
| `walker.rs step_api_generate 文案()` 反馈边 | 异常 | 失败反馈 `prompt` 含新口径（「协议格式整理失败（第 {feedback}/{limit} 次反馈修复）」）与诊断原文；旧「契约生成失败」needle 零命中 | 修改 |
| `walker.rs step_api_generate 文案()` 词面回归 | 回归 | `as_str` 值 `api_generate` 与 `StepNode::ApiGenerate` 名逐字不变；`phase_log` item 换「协议格式整理」口径 | 修改 |
| `反馈边透传` | 回归 | 反馈边只透传 `outcome.diagnostics`；`ARCHI_FEEDBACK_LIMIT` 与重试上限逐字不变 | 回归 |
| `walk_run()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `new_run_id()`（旧载体 op） | 回归 | 既有断言原样复跑（旧载体停读停写；本变更不涉其行为） | 回归 |
| `StoreRunHistory` / `StoreSnapshot`（旧载体类型） | 回归 | 形状逐字不变（既有断言原样复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `ArtifactGenerateRunner` / 端口替身（被测 API 显式入参） | 测试内预录产出的真实端口实现（既有 `walker_test.rs` 替身）作为步装配入参；「未装配」臂传 `None` | 步分派 / 反馈边用例 |
| 无其他 mock | 零注入替身：会话与步端口为真实结构，事件 sink 用既有内存实现 | 其余回归用例 |

### packages/desktop/src/views/architecture/lib/interface-snippet.ts -> packages/desktop/src/views/architecture/lib/interface-snippet.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明（`resolvedEntry.absence = "undeclared"`）⇒ **文件级（被迫降级）**，本文件独立一章；不适用模块级章节（建议补入口见 `## 不可测试项 2`）。**测试面**：接口面留白 ⇒ 取 `design.md` 公共 API 表 `extractItemSnippet` 一行 + 修改文件表本行 + C12 + `desktop-archi-canvas`「点击条目开抽屉两页签且类型代码读协议」场景与 `desktop-archi-contract-panel`「有协议与文档元素的页签集合」场景；文件公开导出 `extractItemSnippet(source, kind, name)`（签名不变）。

#### 待测功能

- `extractItemSnippet()`: `(source, kind, name) => string | null` 签名不变；`declarationPatterns` / `candidateNames` 按 native 重写（Rust op 在 `pub trait Ops { … }` 块内找 `fn <name>(` 行连同 `///` 注释块；TS op `export declare function|const <name>`；class `export declare class`；type `pub struct|enum|type` / `export interface|type`；reexport `pub use …::<name>;` / `export type { … <name> … } from '…'`）
- `functionAlias 与旧伴生名退役()`: `functionAlias` 删除；`<C>Protocol` / `<C>Constructor` / `<F>` 等旧伴生名零命中

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `extractItemSnippet()` Rust 正向 | 正向 | 协议源码含 `pub trait Ops { /// 说明\n fn walk_run(…); }` → 传 op 名返回 `fn` 行及 `///` 块；`pub struct` / `pub enum` / `pub type` 各按 type 命中 | 修改 |
| `extractItemSnippet()` TS 正向 | 正向 | `export declare function` / `export declare const` / `export declare class` / `export interface` / `export type` / `export type { X } from './y.i'` 各命中对应片段 | 修改 |
| `extractItemSnippet()` 未命中 | 异常 | 名字不在源码 / 旧伴生名（`<C>Protocol` / `<C>Constructor` / `<F>`）→ `null`（`functionAlias` 零导出） | 修改 |
| `extractItemSnippet()` 边界 | 边界 | 空源码 / 无 `pub trait Ops` 块 / 同名两处（文件内重名非法态）/ 注释块跨多行 → 返回 `null` 或完整片段、不 panic | 修改 |
| `functionAlias 与旧伴生名退役()` | 异常 | 源码 / 导出面零 `functionAlias`；`interface-snippet.test.ts` import 不再含它 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：纯字符串 / 正则模式匹配，输入为测试内字符串常量 | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + C12 + `desktop-archi-canvas`「公共面分段」全部场景（摘要常显 / 四组计数 / 组内按依赖数倒序 / 零依赖名字行 / 协议不在盘与四组全空 / 取数中与取数失败早退 / 越界态 / 再导出徽章与别名跳转）；文件公开导出 `ApiPanel` props（`schemaPath` / `generatedPath` 合成单个 `apiPath`）。

#### 待测功能

- `ApiPanel() props 换面()`: `schemaPath` / `generatedPath` 合成单个 `apiPath`；四组 / 行序 / 依赖数 / 四态早退逐字沿用；`abstract` 措辞换协议版
- `摘要层四组计数()`: `SummaryLayer` 删（`archi-api-shape` 零命中）、摘要改四组计数（`archi-api-summary` 保留）
- `四组与行序()`: `ops` / `classes` / `types` / `reexports` 四组呈现（来源协议声明集）；组内按依赖数倒序、条目带依赖数；零依赖名字行

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ApiPanel() props 换面()` | 正向 | 入参 `apiPath` 渲染（无 `schemaPath` / `generatedPath` prop）；`archi-api-summary` 在场、`archi-api-shape` 零命中 | 修改 |
| `摘要层四组计数()` | 正向 | 四组计数摘要（`archi-api-summary` 保留、`archi-api-shape` 零命中）；`SummaryLayer` 删除（源码零命中） | 修改 |
| 四组与行序 | 正向 | 四数组给定计数 → 四组按计数呈现、组内依赖数倒序；再导出徽章与别名跳转沿用 | 修改 |
| 四组全空 / 协议不在盘 | 边界 | 四数组全空或协议不在盘 → 只渲一行判读；`abstract` 协议版三句（「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」） | 修改 |
| 取数中 / 取数失败 / 越界态 | 异常 | 四态早退（loading / error / 空 / 正常）；取数失败不渲红字；越界态照报事实 | 回归 |
| 旧 `categories` 零命中 | 异常 | 组件源码 / 渲染输出零 `categories` / `archi-api-shape` | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：纯 props 渲染（`ArchiInterfaceAsset` 夹具直传），无 IPC 调用 | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**（抽屉无独立测试文件，既有用例落 `api-panel.test.tsx`）。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + C12 + `desktop-archi-canvas`「点击条目开抽屉两页签且类型代码读协议」/「协议不在盘与四组全空」场景。文件公开导出 `ApiItemDrawer`（既有组件）。

#### 待测功能

- `抽屉两页签()`: 删「属性 / 签名」页签（`archi-api-drawer-attributes` 零命中、`interface-detail` 依赖清零）；保留「类型代码」+「被引用」
- `类型代码改读 apiPath()`: 经既有 `read_file` 懒读协议文件并抽类型代码 + 注释片段；`apiPath` 缺席不发起取数
- `被引用逐字沿用()`: 依赖行与跳转逻辑不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 抽屉两页签 | 正向 | 打开抽屉 → 「类型代码」与「被引用」两个页签在位；`archi-api-drawer-attributes` 零命中 | 修改 |
| `类型代码改读 apiPath()` | 正向 | 点开「类型代码」→ 以 `apiPath` 调 `read_file` 渲染类型代码与注释片段（旧 `schema` 路径不传） | 修改 |
| `apiPath` 缺席 / 读取失败 | 边界 / 异常 | `apiPath = null` → 零 `read_file` invoke、展示缺席文案；读取失败 → 错误态可辨不崩溃 | 修改 |
| `被引用逐字沿用()` | 回归 | 依赖行 / 依赖数 / 切聚焦跳转断言原样复跑 | 回归 |
| `interface-detail` 依赖清零 | 异常 | 抽屉源码零 `interface-detail` 导入；`interface-detail.ts` 整件删除（源码自证） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身：`vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))` + `vi.hoisted`，按命令名分发（`read_file` / `archi_module` / `archi_file_tree`） | 抽屉取数 / 类型代码懒读用例 |

### packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + C12 + `desktop-archi-contract-panel`（检查命令契约 / 生成命令契约 / 判定单源与写盘单点 / 两轴并列呈现与状态矩阵 / 生成交互与模式权限 / 元素信息面板契约段）场景 + `desktop-archi-canvas`「能力差异（全量只读 / 增量可生成）」场景；文件公开导出 `ContractPanel`（既有组件）。

#### 待测功能

- `上区两列 unformatted / orphaned()`: 两列计数与路径串（与 IPC 同源）；零 `mismatched` / `missing`
- `下区 category 八组 chip()`: `protocol` 新组、`api` 换名、`constructor` / `schema` 零命中；chip 由 `apiFindings` 数据派生（零前端词表）；chip 过滤与聚焦
- `整理格式交互()`: 二次确认三要素（改写 N 份 / 保留 M 份孤儿 / 非原子）；成功后重跑检查 + toast 计数；并发禁用；模式权限（`incremental` 可写、`full` 只读提示「整理格式需开 change，或让左侧会话调用工具」）；`archiApiFormat` 调用；取消零写盘

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `上区两列 unformatted / orphaned()` | 正向 / 边界 | 检查返回三键 → 上区两列计数与路径串；冷启动（两列空 + 判据债）；`mismatched` / `missing` 零命中 | 修改 |
| `下区 category 八组 chip()` | 正向 / 异常 | 八组 chip 由 `apiFindings` 数据派生（`protocol` / `api` 在场；`constructor` / `schema` 零命中）；chip 过滤与聚焦 | 修改 |
| `整理格式交互()` 正向 | 正向 | 点「整理格式」→ 二次确认三要素文案（改写 N 份 / 保留 M 份孤儿 / 非原子）→ 确认后调 `archiApiFormat` → 成功后重跑 `archi_api_check` + toast 计数 | 新增 |
| `整理格式交互()` 边界 / 异常 | 边界 / 异常 | 取消 → 零 `archiApiFormat` 调用；进行中按钮禁用（禁并发）；`archiApiFormat` 失败 → 错误态、零重跑；`unformatted = 0` 时入口降级 | 修改 |
| 模式权限 | 边界 | `incremental` 可写；`full` 只读 → 无整理入口、提示「整理格式需开 change，或让左侧会话调用工具」（无死指代） | 修改 |
| 检查失败不阻断画布 | 回归 | `archi_api_check` 失败 → 面板错误态可辨、画布仍可渲染 | 回归 |
| `archiApiGenerate` 零命中 | 异常 | 组件源码 / 调用计数零 `archiApiGenerate`；改 `archiApiFormat` | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身：`vi.mock('@tauri-apps/api/core', …)` + `vi.hoisted`，按命令名分发（`archi_api_check` / `archi_api_format` / `archi_drift`） | 检查 / 整理格式 / 重跑用例 |

### packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**（节点组件既有测试落 `architecture-panel.test.tsx`）。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + C12 + `desktop-archi-canvas`「元素信息面板内容与本期边界」场景；文件公开导出 `ArchitectureNode`（既有组件）。

#### 待测功能

- `docFilesOf 两路径()`: `contractPath`（文档）与 `apiPath`（title「协议」）两路径；`generatedPath` 分支删；零 `api.status` 读取

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `docFilesOf 两路径()` | 正向 | 元素 `api` 两字段在盘 → 节点文档区呈现「文档」与「协议」两入口（`contractPath` / `apiPath`） | 修改 |
| 路径缺席 | 边界 | `contractPath = null` / `apiPath = null` → 对应入口不呈现；两字段皆空 → 文档区空态 | 修改 |
| 旧分支零命中 | 异常 | 源码零 `generatedPath` 分支、零 `api.status` 读取 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（沿用 `architecture-panel.test.tsx` 既有 `invokeMock` 按命令名分发）+ xyflow / 分栏度量环境垫片（非业务 mock） | 节点渲染用例 |

### packages/desktop/src/views/architecture/hooks/use-archi-module.ts -> packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 类型定义 `ArchiModuleState`（`detail.api` 换两字段）+ 修改文件表本行 + C12 + `desktop-archi-canvas`「公共面分段」场景；文件公开导出 `useArchiModule`。

#### 待测功能

- `useArchiModule()`: 消费 `ArchiModuleDetail.api` 两字段（`contractPath` / `apiPath`）与三态 `element.api`；触发纪律零改动；删 `categories` 六键透传用例

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiModule()` | 正向 | 挂载 → `archi_module` 取数（恰两次既有纪律）→ 返回 `ArchiModuleState`；`detail.api` 两字段消费 | 修改 |
| 三态 `element.api` | 边界 | 省略（null）/ `"none"` / 路径三态经 hook 透传不丢 | 修改 |
| `categories` 删除 | 异常 | 夹具 / 源码零 `categories` 六键透传用例 | 修改 |
| 触发纪律与错误态 | 回归 | 聚焦切换 / root null 不取数 / 失败清旧数据逐字不变 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发） | 全部用例 |

### packages/desktop/src/views/architecture/hooks/use-archi-api-check.ts -> packages/desktop/src/views/architecture/hooks/use-archi-api-check.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 表 `useArchiApiCheck` 一行 + 类型定义 `ArchiApiCheckState` 一行 + 修改文件表本行 + C12。文件公开导出 `useArchiApiCheck(root: string | null): ArchiApiCheckState`。

#### 待测功能

- `useArchiApiCheck()`: 返回 `ArchiApiCheck` 新形状（三键 `meta` / `unformatted` / `orphaned`）；触发纪律 / 失败清旧数据逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiApiCheck()` | 正向 | `root` 非空 → 调 `archi_api_check`，返回 `check` 三键形状与 `loading` / `error` / `refresh` | 修改 |
| 三键载荷 / 空数组 | 边界 | `unformatted` / `orphaned` 为空数组 → 正常态；`meta` 两字段保留 | 修改 |
| root null / 失败清旧数据 | 异常 | `root = null` → 不取数；取数失败 → 清旧数据并置 `error`（逐字不变） | 回归 |
| 触发纪律 | 回归 | 刷新时机与次数逐字不变；`mismatched` / `missing` 零读取 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发） | 全部用例 |

### packages/desktop/src/views/architecture/lib/surface-items.ts -> packages/desktop/src/views/architecture/lib/surface-items.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 表 `surfaceGroups` 一行 + 修改文件表本行 + C12 + `desktop-archi-canvas`「公共面分段」场景。文件公开导出 `surfaceGroups(asset: ArchiInterfaceAsset, usage: SurfaceUsage): SurfaceGroup[]`、`SurfaceItem`（签名不变）。

#### 待测功能

- `surfaceGroups()`: 仍读四数组（`ops` / `classes` / `types` / `reexports`，来源换协议声明集）；`categories` 随删（`SurfaceItem` / `surfaceGroups` 签名不变）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `surfaceGroups()` | 正向 | 四数组给定 → 四组与条目按既有分组 / 命名规则输出（`SurfaceItem` 形状不变） | 修改 |
| 四组全空 / 单数组 | 边界 | 四数组全空 → 空组集；单数组有值 → 仅该组 | 修改 |
| `categories` 删除 | 异常 | 输入对象无 `categories` 仍正常工作；源码零 `categories` 读取 | 修改 |
| 既有分组回归 | 回归 | 依赖数注入 / 名字归组既有断言原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：纯函数，输入为测试内夹具对象 | 全部用例 |

### packages/desktop/src/views/architecture/lib/surface-usage.ts -> packages/desktop/src/views/architecture/lib/surface-usage.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行（doc 注释换协议口径；`surfaceUsage` 行为与签名逐字不变）+ C12；文件公开导出 `surfaceUsage`（既有函数，签名不变）。

#### 待测功能

- `surface-usage.ts doc()`: doc 注释换协议口径——「MUST NOT 读 schema 的 `$ref`」句换「MUST NOT 读协议正文：协议内部的类型引用不等同于模块依赖声明」；`surfaceUsage` 行为与签名逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `surface-usage.ts doc()` | 正向 / 回归 | 源码 doc 注释含新句「MUST NOT 读协议正文：协议内部的类型引用不等同于模块依赖声明」、旧句「MUST NOT 读 schema 的 `$ref`」零命中；`surfaceUsage` 行为与签名逐字不变（既有断言原样复跑） | 修改 |
| 既有行为回归 | 回归 | `surface-usage.test.ts` 既有断言原样复跑（零行为改动） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：纯函数消费 `ArchiInterfaceAsset` 夹具 + `include_str!` 源码自证，无 IO / 进程边界 | 全部用例 |

### packages/desktop/src/views/architecture/components/model-info.tsx -> packages/desktop/src/views/architecture/components/model-info.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行（`model-info.tsx` 本体零改动，仅夹具随动）+ C12 + `desktop-archi-canvas`「元素信息面板内容与本期边界」场景；文件公开导出 `ModelInfo`（既有组件，行为零改动）。

#### 待测功能

- `ModelInfo() 夹具换形()`: `ArchiModuleDetail` 夹具换形（`api` 两字段 / 无 `categories` / `api` 三态字符串）；`archiApiGenerate` 零调用清单换 `archiApiFormat`；面板本体零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ModelInfo()` 夹具换形 | 正向 | 新夹具渲染：概览元素事实 / 警告分段 / 豁免行文案（kinds 缺省省括号）既有断言原样通过 | 修改 |
| `api` 三态与两字段 | 边界 | `api = null` / `"none"` / 路径三种夹具与 `contractPath` / `apiPath` 两字段渲染可辨 | 修改 |
| 旧字段 / 旧调用零命中 | 异常 | 零 `categories` / `schemaPath` / `generatedPath` / `api.status` 读取；`archiApiGenerate` 零调用（清单换 `archiApiFormat`） | 修改 |
| 面板本体零改动 | 回归 | `model-info.tsx` 源码零 diff（只改 test 夹具） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发；面板零新 invoke） | 全部用例 |

### packages/desktop/src/views/architecture/architecture-view.tsx -> packages/desktop/src/views/architecture/architecture-view.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行（夹具随动）+ C12；文件公开导出 `ArchitectureView({ root })`（回归口径）。

#### 待测功能

- `ArchitectureView() 夹具换形()`: `ArchiModuleDetail` / `ArchiInterfaceAsset` 夹具换形（`api` 两字段 / `apiPath` / 无 `categories` / 三键 `archi_api_check`）；渲染回归

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchitectureView()` 夹具换形 | 正向 | 新夹具下页壳渲染、视图切换与既有断言（`archi-canvas` 等）全绿 | 修改 |
| 三键 / 两字段夹具 | 边界 | `archi_api_check` 三键（空数组 / 非空）与 `ArchiApiRef` 两字段夹具均被消费 | 修改 |
| 旧字段零命中 | 异常 | 夹具 / 断言零 `categories` / `schemaPath` / `generatedPath` / `api.status` / `mismatched` / `missing` | 修改 |
| 既有渲染回归 | 回归 | 既有视图切换断言原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发） | 全部用例 |

### packages/desktop/src/views/architecture/components/architecture-panel.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行（夹具随动 + `archi_api_generate` 分发臂改 `archi_api_format`）+ C12 + `desktop-archi-canvas`「能力差异（全量只读 / 增量可生成）」/「零新增 invoke 与 archi_module 恰两次」场景；文件公开导出 `ArchitecturePanel({ root, mode })`（既有组件）。

#### 待测功能

- `ArchitecturePanel() 夹具换形()`: `ArchiModuleDetail` / `ArchiInterfaceAsset` / `ArchiElement` 夹具换形；`archi_api_generate` 分发臂与调用计数改 `archi_api_format`；两模式权限（`incremental` 可写 / `full` 只读）
- `模式权限分支()`: `full` 模式零写入口；`incremental` 模式可整理协议；画布只读与页内会话写权并存

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchitecturePanel() 夹具换形()` | 正向 | 新夹具渲染：画布 / 面板 / 聚焦切换既有断言全绿 | 修改 |
| `archi_api_generate` 换 `archi_api_format` | 异常 | 分发臂与调用计数指向 `archi_apiFormat`；`archiApiGenerate` 零调用 | 修改 |
| `模式权限分支()` | 边界 | `incremental` → 可整理协议入口；`full` → 零写入口、只读提示「整理格式需开 change，或让左侧会话调用工具」 | 修改 |
| 零新增 invoke / 恰两次取数 | 回归 | 每聚焦 `archi_module` 恰两次、零新增 invoke 纪律原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发）+ xyflow / 分栏度量环境垫片（非业务 mock） | 全部用例 |

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 显式 `entry = "none"`（`absence = disabled`）⇒ **文件级（降级）**，左侧写生成物源文件路径；不适用模块级章节（`## 不可测试项 3`）。**测试面**：`api = none`（无接口面）⇒ 取 `design.md` 修改文件表本行 + `desktop-ipc-type-bindings` 场景（`两处字段换面在案` / `生成物含新区块且退役项离场` / `重导出幂等` / `清单不同步即红`）。生成物只在**用例观察面**被读（MUST NOT 手改，`pnpm run bindings:export` 再生）。

#### 待测功能

- `bindings.ts 命令与 DTO 换面()`: `archiApiFormat(root)` 包装进场、`archiApiGenerate` 零命中；`archiApiCheck` 出参 `ArchiApiCheck` 三键；`ArchiApiRef` 两字段（`contractPath` / `apiPath`）；`ArchiElement.api: string | null`；`ArchiInterfaceAsset` 无 `categories`；`ArchiApiFindingKind` 12 值

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings.ts 命令与 DTO 换面()` | 正向 | `readFileSync(bindings.ts)`：`archiApiFormat(root)` 包装进场、`archiApiGenerate` 零命中；`archiApiCheck` 出参三键；`ArchiElement.api` 为可空字符串（null 态）；`ArchiInterfaceAsset` 无 `categories` | 修改 |
| `archiApiFormat` 包装 | 正向 | `readFileSync(bindings.ts)` 含 `archiApiFormat(root)` 包装与 `Promise<ArchiApiWriteOutcome>`；`archiApiGenerate` 零命中 | 修改 |
| `ArchiApiCheck` / `ArchiApiRef` / `ArchiElement` `ArchiInterfaceAsset` | 正向 | `ArchiApiCheck` 三键；`ArchiApiRef` 两字段；`api` 为可空字符串（null 态）；`ArchiInterfaceAsset` 无 `categories`、`reexportedAs` 在场 | 修改 |
| `ArchiApiFindingKind` 12 值 | 边界 | 12 字面量逐值在场（`apiEntryMissing` … `apiMissing`）；`apiConstructorDeclared` / `apiRefMissing` 零命中 | 修改 |
| 退役项离场 | 异常 | 生成物零 `schemaPath` / `generatedPath` / `ApiStatus` / `mismatched` / `missing` / `archiApiGenerate`；重导出幂等（再次导出零 diff） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（读盘观察面） | 零 mock：`readFileSync` 直接读生成物源码文本（生成物不进待测功能取数面，只在观察面被读） | 全部用例 |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 显式 `entry = "none"` ⇒ **文件级（降级）**。**测试面**：`api = none` ⇒ 取 `design.md` 修改文件表本行 + `desktop-ipc-type-bindings` 场景。生成物只在观察面被读。

#### 待测功能

- `bindings.zod.ts schema 换面()`: `resultSchemas.archi_api_check` 换三键；`argsSchemas` 换 `archiApiFormat`；`ArchiApiRef` / `ArchiElement` / `ArchiInterfaceAsset` schema 随换
- `ipc-contract 载荷语料换形()`: 载荷语料换 `ArchiApiCheck` 三键与 `ArchiApiRef` 两字段（`ArchiElement.api` 三态字符串、`ArchiInterfaceAsset` 无 `categories`）；零新增判据语言

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings.zod.ts schema 换面()` | 正向 | 生成物 schema：`resultSchemas.archi_api_check` 三键、`argsSchemas` 含 `archiApiFormat`、`ArchiApiRef` 两字段、`ArchiElement.api` 可空字符串、`ArchiInterfaceAsset` 无 `categories` | 修改 |
| `ipc-contract 载荷语料换形()` | 正向 | `ipc-contract.test.ts` 载荷语料：`ArchiApiCheck` 三键与 `ArchiApiRef` 两字段通过 zod 校验；零新增判据语言 | 修改 |
| `resultSchemas.archi_api_check` | 正向 / 边界 | zod schema 三键校验：合法载荷（空数组 / 非空数组）过；`mismatched` / `missing` 键不在 schema | 修改 |
| `argsSchemas` 换 `archiApiFormat` | 正向 | `argsSchemas` 含 `archiApiFormat`、零 `archiApiGenerate`；载荷 `{ root: string }` | 修改 |
| DTO schema 随换 | 正向 | `ArchiApiRef` 两字段 / `ArchiElement.api` 可空字符串 / `ArchiInterfaceAsset` 无 `categories` 的 zod 校验通过 | 修改 |
| 载荷语料负向 | 异常 | 旧载荷（含 `status` / `schemaPath` / `generatedPath` / `mismatched` / `missing` / `categories`）被拒 / 零命中 | 修改 |
| 重导出幂等 | 回归 | `bindings.zod.check.ts` 零 diff（生成物不手改） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（读盘 / 解析观察面） | 零 mock：`readFileSync` 读生成物文本 + `zod` 真实解析（无注入替身） | 全部用例 |

### packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts

**粒度判定**：`Desktop` 入口未声明（`absence = undeclared`）⇒ **文件级（降级）**；公开面未变（`ipc.ts` 零改动），仅既有测试断言随 `DiagnosticKind` 线词换名机械随动（`design.md` 修改文件表 `ipc.test.ts` 行）。**测试面**：无有效契约（`Desktop.schema.json` 不在盘）⇒ 取 `design.md` 修改文件表本行 + `desktop-archi-model`「三字段越界同词且 message 点名字段」场景；文件公开导出 `ipc.ts` 键遍历（自动覆盖 `archiApiFormat`，零改动确认）。

#### 待测功能

- `ipc.ts 诊断线词断言()`: `structural.slice(9)` 断言换 `['outsidePath', 'duplicatePath']`（旧 `entryOutsidePath` 零命中）；`DiagnosticKind` 11 值换名
- `ipc.ts archiApiFormat 键遍历()`: 键遍历自动覆盖 `archiApiFormat`（零改动确认）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ipc.ts 诊断线词断言()` | 正向 | `structural` 诊断线词数组 `slice(9)` 逐值等于 `['outsidePath', 'duplicatePath']` | 修改 |
| 旧线词零命中 | 异常 | 断言 / 源码零 `entryOutsidePath` | 修改 |
| `ipc.ts archiApiFormat 键遍历()` | 边界 | `ipc.ts` 键遍历自动包含 `archiApiFormat`（零改动）；`archiApiGenerate` 零命中 | 回归 |
| 既有分发回归 | 回归 | `ipc.test.ts` 其余既有断言原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发） | 分发面用例 |

### packages/desktop/src/app.tsx -> packages/desktop/src/app.test.tsx

**粒度判定**：`Desktop` 入口未声明 ⇒ **文件级（降级）**；`app.tsx` 本体零改动，仅既有测试夹具随 DTO 换形机械随动（`design.md` 修改文件表 `app.test.tsx` 行，属 `Desktop` 覆盖内允许改）。**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + `desktop-ipc-type-bindings` 场景；文件公开导出 `App`（既有组件，行为零改动）。

#### 待测功能

- `app.tsx 夹具换形()`: `ArchiModuleDetail` 的 `api` 两字段、`ArchiInterfaceAsset` 无 `categories`、`ArchiElement.api` 换 `null` / `"none"` 字符串；既有断言保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `app.tsx 夹具换形()` | 正向 | 新夹具装配后既有应用壳断言原样通过 | 修改 |
| `api` 三态夹具 | 边界 | `api = null` / `"none"` / 路径三种夹具均可编译 / 渲染 | 修改 |
| 旧字段零命中 | 异常 | 夹具零 `categories` / `schemaPath` / `generatedPath` / `api.status` / `mismatched` / `missing` | 修改 |
| 既有断言保留 | 回归 | `app.test.tsx` 既有断言（除夹具换形外）原样复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri IPC `invoke`（`@tauri-apps/api/core`） | 进程边界替身（既有 `invokeMock` 按命令名分发） | 全部用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/format.rs`（**新增**：`ProtocolAddress` / `protocol_addresses` / **纯核心 `addresses_of`（D-12）** / `format_source` / `RULES` / 两段头注释常量 / `plans` / `artifact_check`） | `protocol_addresses()` 三行 + `addresses_of()` 四行 + `format_source()` 四行 + `plans()` 两行 + `artifact_check()` 两行 + `api/format.rs 头注释常量()` 行 + `api/format.rs 纯读盘自证()` 行 | `design.md` C4 / 修改文件表 `api/format.rs` 行 / AC-2 / AC-6 / AC-10 / D-12 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`（改：`RawElement.api: Option<String>` 三态解析 + 值面校验；`ELEMENT_FIELD_NAMES` 七项同序） | `parse/toml.rs api 三态解析()` 两行 + `ArchiElement.api` 行 | `design.md` C1 / 修改文件表 `parse/toml.rs` 行 / AC-3 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/model.rs`（改：`Element.api: Option<String>`；`ApiStatus` 删除） | `model.rs Element.api()` 行 | `design.md` C1 / 修改文件表 `model.rs` 行 / AC-3 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/graph.rs`（改：`entry_outside_path()` → `outside_path()` 三字段一次遍历；`duplicatePath` 第三对象协议地址；**D-11** `entry` / `api` 两支以 `!element.path.is_empty()` 为前置） | `graph.rs outside_path()` 三行（含 D-11 空 `path` 前置行）+ `graph.rs duplicate_path()` 行 | `design.md` C1 / 修改文件表 `graph.rs` 行 / AC-3 / D-11 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（改：写面 warnings 换面，路径派生走 `api_rel` / `contract_path`） | `edit warnings 六条()` 两行 + `edit warnings 六条()` 降噪行 | `design.md` C1 / 修改文件表 `edit/mod.rs` 行 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/edit/warnings.rs`（改：六条条件与 `kind` 字面量换面；`upsert_warnings` 仍收 `&Model`） | `edit warnings 六条()` 两行 | `design.md` C1 / 修改文件表 `edit/warnings.rs` 行 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`（改：`schema_path` / `schema_rel` / `schema_fqn` → `api_path` / `api_rel`；`generated_rel` 升格；`api` 显式路径归一） | `api_rel()` 两行 + `api_path()` 行 + `generated_rel()` 行 + `schema_path / schema_rel / schema_fqn` 删除行 + `ProtocolAddress` 行 | `design.md` C2 / 修改文件表 `api/paths.rs` 行 / AC-3 / AC-6 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs`（改：`load_contracts` 换读协议声明集；`bootstrap` / `render_all` / 旧 `artifact_check` / `parse_common` / `CommonRule` 删除；`api_ref` / `api_ref_of` 两字段；`interface_asset` 换源；`meta()` 摘要源换 D-3；`ApiStatus` 删除；**D-8** 已接线元素协议类型声明并入实现导出集（`wired` 单点事实）；**D-12** 协议装载清单由 `format::addresses_of(root, elements)` 表驱动（不调 `paths::api_rel`）） | `load_contracts()` 两行 + `load_contracts()` D-8 并入三行（已接线 Rust / 已接线 TS / 边界） + `addresses_of()` 四行（含单点接线行）+ `load_contracts()` D-12 表驱动行 + `api_ref()` / `api_ref_of()` 行 + `api_ref()` 旧字段行 + `findings()` 行 + `meta()` 行 + `display()` 行 + `api/mod.rs interface_asset 投影()` 行 + `api/mod.rs meta 摘要源()` 行 + `api::artifact_check` 删除行 + `ArchiInterfaceAsset` / `ArchiApiCheck` / `ArchiReexportAlias` / `ApiSnapshot`（含 `wired` 五表）行 | `design.md` C5 / C7 / D-3 / C3 定稿 D-8 / D-12 / 修改文件表 `api/mod.rs` 行 / AC-5 / AC-6 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/naming.rs`（改：新 `verify_protocol`；删 `function_alias` / `pascal_case` / `companion_map` / `verify_companions`；**D-14** 顶层自由 fn 一律拒） | `verify_protocol()` 正向 / Rust 负向 / D-14 顶层 fn / TS 正向负向 / 空串五行 | `design.md` C5 / 修改文件表 `api/naming.rs` 行 / AC-1 / AC-7 / D-14 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs`（改：12 值词表 / `category_of` 八组 / 求值顺序 / 两闸 / `protocolUnlinked` / `apiRelationMismatch` 取值域 / `remedies` 原生口径 / `apiUnexpected` 判 i 文件在盘） | `check()` 两行 + `category_of()` 行 + `api/check.rs 两闸()` 行 + `api/check.rs protocolUnlinked()` 行 + `api/check.rs apiRelationMismatch 取值域()` 行 + `api/check.rs apiUndeclared / apiShadowing / apiUnexpected()` 行 + `api/check.rs remedies()` 行 + `api/check.rs 求值顺序()` 行 | `design.md` C6 / 修改文件表 `api/check.rs` 行 / AC-2 / AC-4 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod.rs`（改：双集合装配；实现导出集排除协议文件；同构 `ApiSymbol`） | `api/extract 实现导出集()` 行 + `api/extract 协议声明集()` Rust / TS 两行 | `design.md` C3 / 修改文件表 `api/extract/mod.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs`（改：协议声明集 Rust 面 + 见证；实现导出集排除 `.i.*`；`#[path]` 定位同源） | `api/extract 协议声明集()` Rust 行 + `api/extract 实现导出集()` 行 | `design.md` C3 / 修改文件表 `api/extract/rust.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts.rs`（改：协议声明集 TS 面反向只认 `export declare` + 见证 + 链接；实现导出集排除 `.i.ts`） | `api/extract 协议声明集()` TS 行 + `api/extract 实现导出集()` 行 | `design.md` C3 / 修改文件表 `api/extract/ts.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（改：不再跳过 `.i.*`；`is_generated_file_name` 仍命名判据单点；Rust resolver 解 `crate::…::api_gen::X`） | `scan/mod.rs 读 .i.*()` 行 + `scan::is_generated_file_name()` 行 + `scan::scan()` 行 + `scan/rust.rs resolver 同源()` 行 | `design.md` C3 / 修改文件表 `scan/mod.rs` 行 / AC-2 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/scan/owner.rs`（改：`OwnerIndex` 换协议地址索引；删 strip-candidates 三候选并集与 `Owner::Ambiguous`） | `scan/owner.rs OwnerIndex 协议地址索引()` 行 + `OwnerIndex::build()` / `owner_of()` 行 | `design.md` C3 / 修改文件表 `scan/owner.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/scan/rust.rs`、`scan/ts.rs`（改：resolver 同源 + 读 `.i.*` 条目级账目） | `scan/rust.rs resolver 同源()` 行 + `scan/mod.rs 读 .i.*()` 行 | `design.md` C3 / 修改文件表 `scan/rust.rs`、`scan/ts.rs` 行 / AC-2 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（改：`ArchiElement.api` / `ArchiApiRef` / `ArchiInterfaceAsset` / `ArchiApiCheck` / `DiagnosticKind::OutsidePath`；`ApiStatus` 删除；`ArchiApiFindingKind` 12 值） | `ArchiElement.api` 行 + `ArchiApiRef` 行 + `ArchiInterfaceAsset` 行 + `ArchiApiCheck` 行 + `ArchiApiMeta` 行 + `ArchiApiFindingKind` 行 + `ArchiApiFinding` 行 + `FixScope` 行 + `ApiStatus` 删除行 + `DiagnosticKind` 行 + 退役类型删除行 | `design.md` C7 / 修改文件表 `dto.rs` 行 / AC-3 / AC-4 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`（改：`ArchiApiFindingKind` 12 值 / `api_fix_scope` 12 行 / `FixScope` 九值 `Api` / `severity` 档位） | `ArchiApiFindingKind` 行 + `FixScope` 行 + `severity()` 行 + `api_fix_scope()` 行 + `tests/vocabulary_test.rs 词表对拍()` 行 | `design.md` C6 / 修改文件表 `drift/report.rs` 行 / AC-4 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs`（改：`checks` 封闭集 21 → 22；arity 表随动；`Err` 文案并列 22 值） | `drift/config.rs checks 封闭集 22()` 行 + `drift/config_test 本仓看护配置()` 行（**D-9** 单元素锚点条目恰一条：`Backend.Core.Archi` / `["apiMissing"]`） | `design.md` C6 / D-9 / 修改文件表 `drift/config.rs`、`drift/config_test.rs` 行 / AC-9 / AC-11 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`（改：`apiWithoutPath` 换锚；`CheckError::Syntax` 承接协议语法错；分桶随 12 值；**D-11** 可达性由 `outside_path` 前置保证） | `drift/mod.rs apiWithoutPath 换锚()` 两行（可达 / 并列前置）+ `drift/mod.rs CheckError::Syntax 承接对象()` 行 | `design.md` C6 / D-11 / 修改文件表 `drift/mod.rs` 行 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs`（若共享 `FixScope` / 契约面词表则随动；否则零改动） | `ApiCheckInput<'_>` 行 + `drift/fact_test.rs` 回归锚（用例分配表） | `design.md` C6 / 修改文件表 `drift/fact.rs` 行 / AC-4 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（改：出口面收敛：删退役名、增 `format` 公开面与 `naming::verify_protocol`） | `lib.rs 出口面收敛()` 行 | `design.md` C5 / C14 / 修改文件表 `lib.rs` 行 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/resolve.rs`（改：三资产面换协议面——`ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol`；缺口类别名 `schema` / `generated` → `protocol`） | `resolve()` 两行 + `resolve.rs 三资产面()` 行 + `ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles`（字段）行 | `design.md` C7 / 修改文件表 `resolve.rs` 行 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/search.rs`（改：doc 检索语料第二条固定规则换协议文件；`api_rel` 归一路径在盘） | `search()` 两行 + `search.rs 检索语料()` 行 | `design.md` 公共 API `search` 行 / 修改文件表 `search.rs` 行 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/relation.rs`（改：`facts_at` 删契约投影分支；`drift::edge_used_for(&edges)` 直判） | `edge_facts()` 行 + `relation.rs 边事实直判()` 行 | `design.md` 公共 API `edge_facts` 行 / 修改文件表 `relation.rs` 行 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/trace.rs`（改：模块 doc 措辞换协议口径——类型归协议文件拥有；注释级、零行为改动） | `tests/vocabulary_test.rs 词表对拍()` 行 + `lib.rs 出口面收敛()` 行（`$defs` / 旧 schema 生成措辞零命中自证） | `design.md` C6 / 修改文件表 `trace.rs` 行 / AC-9 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（**协议文件**：A 形态重写 `pub trait Ops` + `impl Ops for ()`；退役符号清；三资产面换协议面（`ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol`）；`#[path]` 接线与 `pub use api_gen::*;` 逐字不动） | `lib.i.rs 协议重写()` 行 + 退役类型删除行 | `design.md` C14 / D-2 / 修改文件表 `lib.i.rs` 行 / AC-1 / AC-5 |
| `Backend.Infra.ArchiRuntime` | `packages/desktop/src-tauri/crates/infra/archi/src/api_artifacts.rs`（改：`write_artifacts` 输入换 `format::plans` 产物；只增只改不删 / 越根复核 / `unchanged` 不重写） | `api_artifacts::write_artifacts()` 换源 / 幂等 / 空应写集与只增只改不删 / 越根与坏模型四行 + 写盘单点自证行 | `design.md` C8 / 修改文件表 `api_artifacts.rs` 行 / AC-6 |
| `Backend.Infra.ArchiRuntime` | `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`（改：`LocalArtifactGenerate::run` 改调 `plans` + `write_artifacts`；`CheckError::Syntax` 范围；`FIX_HINT` scope 名随 `FixScope::Api`；`passed` 派生 / 报告落盘 / `MAX_REPORT_CHARS` 不变） | `LocalArtifactGenerate::run()` 两行 + `CheckError::Syntax` 行 + `FIX_HINT` scope 名行 + `passed 派生 / 报告落盘 / MAX_REPORT_CHARS` 行 | `design.md` C8 / D-1 / 修改文件表 `runner.rs` 行 / AC-6 / AC-9 |
| `Backend.Infra.ArchiRuntime` | `packages/desktop/src-tauri/crates/infra/archi/src/lib.i.rs`（**协议文件**：A 形态重写；`LocalArchiCheck` / `LocalArtifactGenerate` 保留；接线逐字不动） | `lib.i.rs 协议重写()` 行 + `LocalArchiCheck` / `LocalArtifactGenerate` 行 | `design.md` C14 / D-2 / 修改文件表 `lib.i.rs` 行 / AC-1 |
| `Backend.Infra.ArchiRuntime` | `packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（改：出口面收敛；接线逐字不动） | `lib.rs 出口面` 行 | `design.md` C14 / 修改文件表 `lib.rs` 行 / AC-1 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs`（改：`validate_interface` → 协议写闸：射程文件名判据 + 语法 + `verify_protocol` 单文件；回执「协议已校验」；`edit` 候选正文） | `写闸（write / edit）()` 射程 / 负向形态 / 合法回执 / `edit` 候选正文 / 不判跨文件五行 | `design.md` C10 / 修改文件表 `sdk/tools.rs` 行 / AC-1 / AC-7 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（改：`archi_contract` 描述五句 + 参数去 `element` / `action` 封闭一值；`archi_check` artifacts 两槽；`archi_element.api` 三态散文） | `mount.rs archi_contract 描述五句()` 行 + `archi_element 工具 api 参数()` 行 + `archi_check 读面（sdk/archi_drift_view + archi_tool）()` 行 | `design.md` C10 / 修改文件表 `sdk/mount.rs` 行 / AC-6 / AC-7 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（改：`archi_contract` 只剩 `format` 分支；`archi_check` 读两槽；`api` 参数解析三态字符串；退役动作 / `element` 参数 `is_error`） | `integrations::archi_contract（agent 工具）()` 四行 + `archi_check 读面（sdk/archi_drift_view + archi_tool）()` 行 | `design.md` C10 / 修改文件表 `sdk/archi_tool.rs` 行 / AC-6 / AC-7 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs`（改：`check_problems` artifacts 两槽；`apiErrors` / `apiWarnings` 分槽） | `archi_drift_view check_problems()` 行 + `archi_check 读面（sdk/archi_drift_view + archi_tool）()` 行 | `design.md` C10 / 修改文件表 `sdk/archi_drift_view.rs` 行 / AC-4 / AC-6 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose.rs`（改：`artifact_check` 换 `format::artifact_check` 两槽；载荷随 `check_problems`；`CheckError::Syntax` 文案口径） | `收口自检（preclose）()` 行 | `design.md` C10 / 修改文件表 `sdk/preclose.rs` 行 / AC-6 / AC-9 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/atomic.rs`（改：doc 注释 `archi_api_generate` → `archi_api_format`） | `mount.rs archi_contract 描述五句()` 行的零旧词断言（源码零 `archi_api_generate`） | `design.md` C10 / 修改文件表 `sdk/atomic.rs` 行 / AC-8 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`（改：锁面 doc / 政策句 / `ComposedTurn.artifact_writer` doc 换协议口径；锁面两条 glob 与 fail-closed 判定逐字不变） | `compose.rs 锁面陈述 / 政策句()` 行 | `design.md` C10 / 修改文件表 `compose.rs` 行 / AC-10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（改：`EngineFacade.artifact_writer` / `with_artifact_writer` doc 换「协议写盘端口」；字段 / 签名逐字不变） | `lib.rs doc()` 行 | `design.md` C10 / 修改文件表 `lib.rs` 行 / AC-10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/runner.rs`（改：`artifact_writer` / `PumpPayload` doc 换协议口径；注入缝 / 字段 / 签名逐字不变） | `sdk/runner.rs doc()` 行 | `design.md` C10 / 修改文件表 `sdk/runner.rs` 行 / AC-10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/reason.rs`（改：`CONTRACT_LOCK_TEMPLATE` 政策句换「架构契约资产（模块文档 .md）」；模板四要素 / 三条出路 / 禁复用逐字不变） | `protect/reason.rs CONTRACT_LOCK_TEMPLATE()` 行 | `design.md` C10 / 修改文件表 `sdk/protect/reason.rs` 行 / AC-10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（改：删 schema / `x-` 五项 / reexport 语法教学；新增「协议写法」节；三资产分工与 `api` 三态；工具面 `format`；**D-13** 句干面禁针 / 名字面留 + 一句指路） | `archi-knowledge.md 协议写法节()` 两行 + `archi_knowledge_test 体量重冻()` 行 | `design.md` C10 / D-13 / 修改文件表 `archi-knowledge.md` 行 / AC-10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs`（改：派生词表去 `ApiStatus::ALL`；资产路径口径随动） | `archi_knowledge.rs 派生词表()` 行 | `design.md` C10 / 修改文件表 `archi_knowledge.rs` 行 / AC-10 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/archi/mod.rs`（改：新增 `archi_api_format` / `archi_api_format_inner`；删 `archi_api_generate` / `_inner`；`archi_api_check` 三键出参；模块头 doc 换面） | `archi_api_format()` 三行 + `archi_api_format_inner()` 行 + `archi_api_generate` 删除行 + `archi_api_check()` 行 + `commands/archi/mod.rs 模块头 doc()` 行 | `design.md` C9 / 修改文件表 `commands/archi/mod.rs` 行 / AC-6 / AC-8 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/mod.rs`（改：`all_commands!` 清单 `archi_api_generate` → `archi_api_format` 同位置换名） | `all_commands! 登记()` 行 | `design.md` C9 / 修改文件表 `commands/mod.rs` 行 / AC-8 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/atomic.rs`（改：doc 注释 `archi_api_generate` → `archi_api_format`） | `commands/archi/mod.rs 模块头 doc()` 行（源码零 `archi_api_generate`） | `design.md` C9 / 修改文件表 `commands/atomic.rs` 行 / AC-8 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/lib.i.rs`（改：**D-10 ②** 两行 op 名最小对齐——`ArchiApiGenerate` → `ArchiApiFormat` / `super::archi_api_generate` → `super::archi_api_format`；其余逐字不动、未接线不进编译） | `src/lib.i.rs 两行对齐()` 行 + `archi_api_generate / archi_api_generate_inner 删除` 行 | `design.md` C14 / D-10 ② / 修改文件表 `src/lib.i.rs` 行 / AC-8 / AC-11 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/change_flow/mod.rs`、`commands/exec/mod.rs`、`commands/env/mod.rs`（改：doc / 行注释换协议口径；行为与签名逐字不变） | `doc 随动（commands/{change_flow,exec,env}/mod.rs / atomic.rs）` 行 | `design.md` C9 / 修改文件表三行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`（改：两条禁令换协议口径；`api` 三态进登记预测；「导出名归协议文件」） | `proposal-planner.md 两条禁令()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md`（改：协议原生写法 / `api = "none"` 留白 / `archi_contract(action = "format")` / 写闸只查语法 + 命名 / 零死指代） | `dev-design-planner.md 协议口径()` 行 + `phase_table_test.rs 语料随动()` 两行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md`（改：同 dev-design（test-only 协议作者）） | `code-analyze-planner.md 协议口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/implementation-generator.md`（改：契约纪律句换协议口径；零 `archi_contract`；锁定句零 ASCII 子串 `archi`） | `implementation-generator.md 契约纪律句()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md`（改：契约资产核对对象换协议文件；接口面留白写 `api = "none"`；零协议语法教学 / 零 schema 词汇） | `test-design-planner.md / test-design-evaluator.md 口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md`（改：契约资产对象换协议文件；零 schema 词汇） | `test-design-planner.md / test-design-evaluator.md 口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md`（改：接口面读数经 `archi_detail`；零 `archi_contract`） | `dev-design-evaluator.md / code-analyze-evaluator.md / code-review-evaluator.md 口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-evaluator.md`（改：CA9 核对协议文件在盘；零 schema 词汇） | `dev-design-evaluator.md / code-analyze-evaluator.md / code-review-evaluator.md 口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-review-evaluator.md`（改：C11 口径；接口面经 `archi_detail`；零 `archi_contract`） | `dev-design-evaluator.md / code-analyze-evaluator.md / code-review-evaluator.md 口径()` 行 | `design.md` C11 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs`（改：步注释换「协议格式整理」口径；步序列 / `on_fail` 不变） | `phase_table.rs 步注释()` 行 + `phase_table_test.rs 语料随动()` 步序/工具矩阵行 | `design.md` C11 / D-1 / 修改文件表行 / AC-9 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/state.rs`（改：`StepNode::ApiGenerate` / `RunStepKind::ApiGenerate` doc 换口；名字与 `as_str` 值不变） | `state.rs doc()` 行 | `design.md` C11 / D-1 / 修改文件表行 / AC-9 |
| `Backend.Core.Orchestration.Steps` | `packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs`（改：未装配文案换「协议格式 runner」口径；`ApiGenerate` 转发臂逐字不变） | `steps.rs 未装配文案()` 行 + `ApiGenerate` 转发臂行 | `design.md` D-1 / 修改文件表 `steps.rs` 行 / AC-8 |
| `Backend.Core.Orchestration.Port` | `packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`（改：仅 doc 注释换协议口径；变体 / 字段 / trait 签名逐字不变） | `port.rs 协议格式整理缝 doc()` 行 + `port_test.rs 段界锚随动()` 行 + `ArtifactGenerateRunner 形状回归` 行 | `design.md` D-1 / 修改文件表 `port.rs` / `port_test.rs` 两行 / AC-9 / AC-11 边界 |
| `Backend.Core.Orchestration.Run` | `packages/desktop/src-tauri/crates/core/orchestration/src/run/walker.rs`（改：`step_api_generate` 步 doc 与 `fix_prompt` 文案换协议口径（D-1）；行为与形状逐字不变） | `walker.rs step_api_generate 文案()` 三行 + `反馈边透传` 行 | `design.md` D-1 / 修改文件表 `run/walker.rs` / `walker_test.rs` 两行 / AC-9 |

> 说明：`design.md` 修改清单中的测试文件（`parse/toml_test.rs` / `model_test.rs` / `graph_test.rs` / `resolve_test.rs` / `search_test.rs` / `diff_test.rs` / `suggest_test.rs` / `tree_test.rs` / `edit/*_test.rs` / `api/paths_test.rs` / `api/mod_test.rs` / `api/check_test.rs` / `api/extract/*_test.rs` / `scan/*_test.rs` / `dto_test.rs` / `drift/*_test.rs` / `lib_test.rs` / `tests/vocabulary_test.rs` / `tests/golden_test.rs` / `api_artifacts_test.rs` / `runner_test.rs` / `report_test.rs` / `sdk/tools_test.rs` / `sdk/mount_test.rs` / `sdk/archi_tool_test.rs` / `sdk/archi_drift_view_test.rs` / `sdk/preclose_test.rs` / `sdk/runner_test.rs` / `archi_knowledge_test.rs` / `compose_test.rs` / `sdk/protect/reason_test.rs` / `write/phase_table_test.rs` / `steps_test.rs` / `port_test.rs` / `run/walker_test.rs` / `run/run_history_test.rs` / `run/snapshot_test.rs` / 前端 `*.test.ts(x)` / 生成物观察面 `ipc-contract.test.ts`）均已列在所属章节右侧并由 `#### 用例` 直接承接，不登记本表；`Desktop.Views.Architecture` 的每个改动 / 随动源文件各有直接文件级章节（文件级降级模块的源文件本身就是测试单元），不设入口间接覆盖；`Desktop.GeneratedBindings` 两份生成物与 `Desktop` 的 `ipc.ts` / `app.tsx` 各自文件级章节，不登记本表；`### 无归属` 的 `.dev-team/**` 契约资产几近无行为改动（**D-9 例外**：`.dev-team/architecture/config.json` `ignore` 末尾一条单元素锚点过渡期豁免——守卫断言为 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行，无独立测试单元；**D-10 ① 例外**：`03-backend-infra.toml` 一行登记定稿已落盘，属数据面读数 `## 不可测试项 5` / `7`，无独立测试单元），见 `## 不可测试项 5` / `12`；`crates/core/archi/tests/corpus/**` 语料随 `tests/golden_test.rs` 用例行承接（`tests/corpus/drift 语料随动()`），不单列内部文件行；删除文件（`api/schema.rs` / `api/contract.rs` / `api/emit/**` / `api/render.rs` / `api/diff.rs` / `api/common.json` / 前端 `interface-detail.ts` 及各自 `*_test.rs`）不纳入被测范围（`## 不可测试项 6`）。

---

## 不可测试项

1. **契约面缺口：`design.md` 处置 = 10 组接口面留白 / 无可用契约 + `Desktop.GeneratedBindings` = `api = none`（接口面缺口，本相位零契约资产落盘）** —— `design.md` `### 契约资产与接口面处置（接口面留白 / 无可用契约）` 明写：11 个涉及模块中 **10 组 = 接口面留白 / 无可用契约**（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell` / `Backend.Core.Workflow` / `Backend.Core.Orchestration.Port` / `.Steps` / `.Run` / `Desktop.Views.Architecture` / `Desktop`），`Desktop.GeneratedBindings` = **`api = none`（显式无接口面）**；本相位不写 `.schema.json` / `.md` / `.i.*`（接口载体换原生协议文件、属实现相位源码面）。`archi_detail` 实测存量：`Archi` 11 op / 166 `$defs`（197 599 B）、`ArchiRuntime` 1 op / 2 类型（2 510 B）、`AgentRuntime` 9 op / 10 类型（17 654 B）、`Shell` 74 op / 28 类型（101 736 B）、`Workflow` 9 op / 77 类型（85 489 B）、`Port` 0 op / 34 类型（38 399 B）、`Steps` 3 op / 1 类型（2 450 B）、`Run` 2 op / 2 类型（5 169 B）、`Views/Architecture` 0 / 0（436 B 留白）、`Desktop` 不在盘、`GeneratedBindings` `api = none`——**一律为旧载体（停读停写，D26）**，其 op / 具名类型描述变更前的旧接口，**不作新增 / 修改条目的契约证据**。**与 `design.md` 的不一致属预期（两侧点名）**：**design 侧** 新增 / 修改条目（`protocol_addresses` / `addresses_of`（D-12 纯核心） / `format_source` / `plans` / `artifact_check` / `verify_protocol`（D-14 收紧：顶层自由 fn 一律拒） / `api_rel` / `api_path` / `archi_api_format` / `archi_api_format_inner` / `archi_api_check` 三键 / `integrations::archi_contract` 封闭动作面 / `ArchiElement.api` / `ArchiApiRef` 两字段 / `ArchiInterfaceAsset` 无 `categories` / `ArchiApiCheck` 三键 / `ArchiApiFindingKind` 12 值 / `FixScope::Api` / `DiagnosticKind::OutsidePath` / 三条协议判据 / `resolve` / `search` / `edge_facts` / `ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol` / `ApiSnapshot.wired`（D-8 并入单点）/ `drift/config_test 本仓看护配置`（D-9） / D-11 空 `path` 语义（`outside_path` 前置 `path` 非空、`apiWithoutPath` 可达） / D-12 `addresses_of` 纯核心 + `load_contracts` 表驱动 / D-13 知识禁针 / D-14 `verify_protocol` 顶层自由 fn 一律拒 / D-10 ①② 数据面读数等）在旧 schema 无对应 op / 具名类型；**旧载体侧** 退役条目（`ApiStatus` / `ArtifactDiff` / `BootstrapDrafts` / `CommonRule` / `Contract` / `ContractOp` / `EmitTarget` / `OpReexport` / `schema_path` / `schema_rel` / `schema_fqn` / `validate_schema` / `bootstrap` / 旧 `archi_api_generate` 等）在 `design.md` 均标删除 / 零命中。按过程 3 / 4b：测试面退回 `design.md` 现行设计（公共 API / 类型定义两表 + 修改文件表 + C1–C14）——**MUST NOT** 用旧载体的落后键面静默生成用例；本缺口如实登记，**不以「由桌面端检查工具承接」转交**。AC 未要求本相位落盘接口契约资产（本变更正是退役该载体）⇒ 不构成「验收标准要求接口协议而接口定义缺失」的静默降级；若后续要求把公共面落进新载体，须另起 change 并在实现相位重跑本相位。**取数面说明**：`Archi` / `ArchiRuntime` / `AgentRuntime` / `Shell` / `Workflow` / `Port` / `Steps` / `Run` 的旧 schema 键面均不作为新增 / 修改条目的待测功能取数面；为覆盖引擎 `assets.interface` 读数现状面，旧载体 **op** 在各自模块级章节的 `#### 待测功能` / `#### 用例` 按「旧载体（停读停写）」回归口径逐条登记（`Archi` 11 op / `Shell` 74 op / `AgentRuntime` 9 op / `Workflow` 9 op / `ArchiRuntime` 1 op + 2 类型 / `Steps` 3 op + 1 类型），旧载体具名类型（`$defs`）停读停写、不逐条取数（不作契约证据）；`Port` / `Run` 按模块级章节承接既有断言随动（`port_test.rs` 段界锚、`run/walker_test.rs` 文案 needle；旧载体 `Run` 2 op `walk_run` / `new_run_id` 逐条登记，`Port` 0 op）；`Desktop.Views.Architecture` 留白（文件级 12 章）、`Desktop` 缺失、`Desktop.GeneratedBindings` `api = none`。
2. **`Desktop.Views.Architecture` 入口未声明 ⇒ 文件级降级（合法状态，建议补入口）** —— `archi_detail` 的 `resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }`。本相位按口径降级为 12 个源文件级章节（含 `lib/surface-usage.ts`）、**零模块级章节**，MUST NOT 自行补模型声明或按语言约定推定入口（`index.ts` 是目录导出面事实，不是模型 `entry`）。**建议**：在模型登记面写显式 `entry`（或 `entry = "none"` 明说无入口），下一轮登记相位落；本轮只记不改。
3. **`Desktop.GeneratedBindings` 显式 `entry = "none"`（`absence = disabled`）⇒ 文件级降级；`Steps` 入口同级测试例外说明** —— 前者 `api = none`、无入口、生成物只在观察面被读（两章右侧均 `ipc-contract.test.ts`），属合法降级；后者入口 `steps.rs` 的入口同级测试就是 `steps_test.rs`（该模块无 `lib_test.rs` 对应物，与落点派生规则 `lib.rs → lib_test.rs` 不冲突）；`Port` 入口 `port.rs` 的入口同级测试即 `port_test.rs`；`Run` 入口 `run/mod.rs` 的入口同级测试 `run/mod_test.rs` 不在盘（不为凑落点新建），本批随动与回归落既有 `run/walker_test.rs`（右侧首项）+ `run/run_history_test.rs` / `run/snapshot_test.rs`。
4. **「无测试变更」组经回溯重做清零：`Backend.Core.Orchestration.{Port,Steps,Run}` 的既有断言随动落各自模块级章节（不新设行为用例）** —— ① **`design.md` 修改意图**：`Port` = `内部实现`（`port.rs` 仅 doc 注释：`ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 的措辞换协议口径；变体 / 字段 / trait 签名逐字不变）；`Steps` = 未装配文案换「协议格式 runner」口径（`steps_test.rs` needle 随动）；`Run` = `run/walker.rs` 步 doc 与 `fix_prompt` 文案换协议口径（`run/walker_test.rs` needle 随动；`ChangeStepKind::ApiGenerate => RunStepKind::ApiGenerate` 与 `as_str` 值 `api_generate` 逐字不变；`run/run_history.rs` 的 `ApiGenerate` 名不变）。② **公开面未变证据**：`design.md` 修改文件表对 `Port` 列 `port.rs` / `port_test.rs`（doc 与段界锚随动，变体 / 字段 / trait 签名逐字不变）；`Run` 列 `run/walker.rs` / `walker_test.rs`（文案随动、行为与形状逐字不变）；`Steps` 列 `steps.rs` / `steps_test.rs`（未装配文案随动）；`design.md` 公共 API / 类型定义两表零本组行；`archi_detail` 接口面 `Port.schema.json` / `Steps.schema.json` / `Run.schema.json` 本批零 diff。③ **保留的既有测试**：`port_test.rs`（仅段界锚随动，其余既有断言原样复跑）；`steps_test.rs`（仅未装配文案 needle 随动，其余既有断言原样复跑）；`run/walker_test.rs`（文案 needle 随动）+ `run/run_history_test.rs` / `run/snapshot_test.rs` 原样复跑（`run/mod_test.rs` 不在盘，不新建）。判据是公开面未变（不是意图字段字面）——公开类型 / 签名逐字不变 ⇒ 不新设行为用例，只承接既有断言随动 + 既有回归。
5. **数据面几近零改动（D-9 / D-10 裁决例外）与版本纪律（AC-11）** —— 35 份 `.schema.json` 一份不删（死文件，停读停写）、`models/**/<叶段>.md` 零改动、模型声明 `.dev-team/architecture/graph/model/*.toml` 除 **D-10 ①** 登记定稿（`03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus` 一名，本相位已以 `archi_relation` 落盘、diff 恰一行）外逐字不动（零新元素 / 零新边 / 零 `kind` / 零 `api` 补写）、25 份既有 `.i.rs`：已接 2 份按 D-2 最小修复 + `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐（**D-10 ②**，实现相位）；其余 22 份逐字不动（D25 经 D-10 修订）、零新增 `#[path]` 接线；`packages/desktop/package.json` `version` patch +1、`tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` crate 版本行 MUST NOT 随动；`.dev-team/architecture/config.json` 是**裁决例外之一（D-9）**：`ignore` 末尾追加唯一一条单元素锚点过渡期债务豁免（`element = "Backend.Core.Archi"` / `checks = ["apiMissing"]` / `reason` 写明旧 `.schema.json` 是停读停写死文件、新判据不读它、该元素协议 `lib.i.rs` 在盘 ⇒ 新 `apiMissing` 本就不会对它产生、回收条件 = 旧 schema 清成留白或带本变更的桌面端二进制上线后回收）；其余条目与其余数据面零改动（D-10 两条最小例外见上；**Q-2 已批**最小夹具例外 `change-detail-view.test.tsx` 属禁改模块例外、不入变更清单 / 不设测试单元，见 `## 不可测试项 10`）。**守卫断言**：`Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行（锚点恰一种形态 + 单元素锚点条目恰一条）；`Backend.Shell` 章 `src/lib.i.rs 两行对齐()` 行（D-10 ②）；其余静态面（含 D-10 ① 模型一行）为 `git diff` / `git hash-object` / `find` 读数，无单元测试落点。
6. **删除文件与退役面不纳入被测范围** —— 前端 `views/architecture/lib/interface-detail.ts` + `interface-detail.test.ts` 整件删除；core/archi `api/schema.rs`、`api/schema_test.rs`、`api/contract.rs`、`api/contract_test.rs`、`api/emit/**`（含三份 `*_test.rs`）、`api/render.rs`、`api/render_test.rs`、`api/diff.rs`、`api/diff_test.rs`、`api/common.json`、`tests/corpus/emit/**` 整件删除；`tests/corpus/{drift,dsl}/**` 旧 schema 语料清理；命令面 `archi_api_generate` / `archi_api_generate_inner` 删除（删除行的零命中断言已在 `Backend.Shell` 章与 `Backend.Core.Workflow` 语料行承接；删除文件本身无测试单元）。
7. **仓内读数 / 命令面读数（非单元测试落点）** —— 实现后 `archi_check` 复读：`status = warnings` / `passed = true`、`errors` / `apiErrors` / `structuralErrors` 空；`apiRelationMismatch`（D-10 ① 登记定稿后）与 `apiUnfulfilled`（D-10 ② `src/lib.i.rs` 两行对齐后）零命中；`modelWarnings` 无 `apiWithoutPath`（本仓 6 个空 `path` composite 无协议地址，D-11）；存量 `apiEntryMissing 30` / `apiUndeclared 3` / `docMissing 23` / 旧 `schemaMissing 21` 归零 / `apiMissing` 新读数 / `protocolUnlinked` 23 条 S1（warn，预期）/ 两条协议闸实测 / `apiWithoutPath` 换锚后条数 / `suppressed` 变化（Q-6；`config.json` `ignore` 末尾含 D-9 一条单元素豁免）；`artifacts.unformatted` 非空（25 份头块未刷，Q-5 预期，不动 `passed`）/ `orphaned` 实测；`cargo check` / `cargo clippy` 干净（已接 2 crate）；`pnpm check`（`vp check` + `knip`）；`pnpm run bindings:export` 零 diff；`git status --porcelain` 销账（含 D-10 ① 模型一行 + D-10 ② `src/lib.i.rs` 两行）。均为实现相位读数 / 静态门，无单元断言。
8. **spec / 文档形态与 `repo-archi-model` 口径（AC-9 末句 / AC-11 末句）** —— 12 份 delta spec 形态、`repo-archi-model` 的契约资产面陈述（`models/<分层目录…>/` 只住 `<叶段>.md`、协议随入口同级、地址由 TOML `api` / `entry` 派生）、`openspec/specs/**` 归档合并时不丢无关 requirement — 人工 / 归档面核对，本仓无对应测试目标；`Q-1`（`desktop-change-orchestration` 与 `desktop-workflow-write-face` 两份 delta 未在本 change 的 `specs/` 中）登记为待补缺口，本相位不出 delta、不代裁；`Q-7`（`desktop-archi-model` delta 的 I4 句缺「`path` 非空」前置——D-11）与 `Q-8`（AC-11 括注按 D-10 改写）同为归档合并前待补的口径补记，本相位只登记不改 spec。
9. **仓内模型 / 语料读数：30 个无 `entry` 前端元素零 `outsidePath` / 零 `apiMissing`（AC-3 末句）与 25 份既有 `.i.rs` 读入零新增元素间边（AC-5 末句）** —— 属仓内数据读数（由 `archi_check` 复读 / 抽取读数核对）；其逻辑面由 `Backend.Core.Archi` 章夹具用例承接：`graph.rs outside_path()`（`entry = "none"` ∧ `api` 省略 ⇒ 零 finding）、`api/extract 协议声明集()`（25 份既有 `.i.rs` 只含 `use std/serde` ⇒ 零跨元素依赖）；**D-11**：本仓 6 个空 `path` composite 均无 `entry` 值 / `api` 值 ⇒ 零 `apiWithoutPath`（同一读数面），逻辑面由 `drift/mod.rs apiWithoutPath 换锚()` 行与 `graph.rs outside_path()` D-11 行承接。
10. **禁止修改模块（proposal 4 组）与 Q-2 夹具裁决（已批）** —— `Backend.Core.Foundation`（13 文件）/ `Desktop.Views.Changes`（68 文件）/ `Desktop.Views.Changes.Flow`（30 文件）/ `Backend.Core.Config`（5 文件）零测试单元；`Desktop.Views.Changes` 的 `change-detail-view.test.tsx` 夹具按新 DTO 必红（`api` 四字段 → 两字段、`categories` excess property），**Q-2 最小夹具例外已获用户批准并落盘**（只改夹具不改断言）；该文件仍属禁止修改模块、**不入变更清单**、不设测试单元、不进 `## 验收范围` / `## 间接覆盖`。
11. **Q-3 … Q-8 口径与读数变化** —— `Q-3`：D-3 定 `commonDigest` 摘要源为 `api/format.rs` 头注释常量 + 规则标识 sha256、`api/common.json` 退役；若用户要求保留 `common.json` 作摘要源，`Backend.Core.Archi` 的 `meta()` / `api/mod.rs meta 摘要源()` / `api/mod.rs interface_asset 投影()` 摘要断言行随动改口径（条目已按 D-3 落笔）。`Q-4`：D-2 已接线 2 份 `.i.rs` 按 A 形态重写（推荐）；若改最小改法，读数 23 → 25 条 S1 且 `ApiStatus` 残留与 AC-8 冲突（现按 D-2）。`Q-5`：`unformatted` 非空属预期、`orphaned` 以实测为准（不动 `passed`）。`Q-6`：`suppressed` / 存量桶随词表换代（`config.json` 除 D-9 单元素过渡期豁免外零改动；D-9 的 `reason` 字段与回收条件见 design D-9 / Q-6）。`Q-7`：D-11 已裁「`path` 空 + 协议地址 ⇒ 装载放行 + `apiWithoutPath`（warn）」，`desktop-archi-model` delta 的 I4 句待归档前补「`path` 非空」前置句（本相位只登记，见 `## 不可测试项 8`）。`Q-8`：AC-11 的冻结措辞按 D-10 修订（两条最小例外），不改验收语义。以上为裁决项 / 读数项，不构成新测试单元。
12. **`### 无归属` 与 `.dev-team/**` 契约资产** —— `.dev-team/architecture/graph/model/*.toml`（仅 **D-10 ①** 登记定稿一行：`03-backend-infra.toml` 的 `AgentRuntime→Core.Archi` `apis` 删 `ApiStatus`，本相位已落盘）、`.dev-team/architecture/models/**/<叶段>.md`、35 份 `**/*.schema.json`、`.dev-team/architecture/config.json`（**D-9 例外**：`ignore` 末尾一条单元素锚点过渡期豁免 `Backend.Core.Archi` / `["apiMissing"]`）、`packages/desktop/package.json`（实现相位 patch +1）、`openspec/changes/**` 覆盖读数为 `null`，无行为改动 ⇒ 不设独立测试单元、不另立文件级章节、不进 `## 间接覆盖`；D-9 的守卫断言由 `Backend.Core.Archi` 章 `drift/config_test 本仓看护配置()` 行承接，D-10 ① 与其余零改动由 `## 不可测试项 5` / `7` 的 `git` 核对与读数承接。

