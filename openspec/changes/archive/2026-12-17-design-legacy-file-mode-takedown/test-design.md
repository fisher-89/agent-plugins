# 测试设计: design-legacy-file-mode-takedown

> **输入**: `proposal.md`（范围单形态 `### 涉及模块` 三项 + `### 禁止修改模块` 两项 + AC-1–AC-13 + 风险表）、`design.md`（DD1–DD7、C1–C7、接口面三态、变更清单「模块 Backend.Core.Archi / Backend.Infra.AgentRuntime / Backend.Core.Workflow」+「### 无归属」+「### 禁止修改文件」）、三份 delta spec（`specs/desktop-archi-model/spec.md` / `specs/desktop-archi-agent/spec.md` / `specs/desktop-phase-prompts/spec.md`）。**重做说明**：本相位因回溯重做窗口而重做（`design.md` 已对齐 `plan_element_upsert` 的接口面留白处置——公共函数表该行「新增 / 修改」列改为「接口面留白 / 无可用契约（不在 schema op 键面）」，行为变化归 `$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` 两句 description 承载）；本版与最新 `design.md` 逐项对齐。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节，不做静态检查，不产出评估结论，不写覆盖率归因。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace 三 crate（`crates/core/archi` / `crates/infra/agent` / `crates/core/workflow`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（三 crate 入口 `src/lib.rs` 均挂 `lib_test.rs`；`edit/mod.rs` 挂 `edit/mod_test.rs`；`sdk/mod.rs` 挂 `sdk/archi_tool_test.rs` / `sdk/mount_test.rs` / `sdk/atomic_test.rs`；`write/mod.rs` 挂 `write/phase_table_test.rs`）；`#[test]` / `#[tokio::test]`，断言 `assert!` / `assert_eq!` 带中文失败消息，中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；临时盘夹具用既有 `TempDir::new(tag)` / `tempfile::Builder`（`write_model` / `write_file` 形态）；源码自证读真实源文件（`CARGO_MANIFEST_DIR` 相对，既有 `repo_root()` / `source_of` 先例）。
> - 测试文件扩展名 `.rs`；本批测试落点均为既有 sidecar / 集成测试（无新增 `mod` 挂载、无新增测试文件）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`入口` / `覆盖` / `修改意图` 三项读数：`entry = ./packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`覆盖 = ./packages/desktop/src-tauri/crates/core/archi/`、`修改意图 = 修改行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约**：`Archi.schema.json` 在盘可解析非空（9 op + 154 `$defs` 具名类型 = 163 条；`properties` 45 键 = 9 op + 36 类型导出 `$ref` 纯引用）。一致性核对**通过**：`design.md` 类型定义 2 行 `EditErrorKind` / `ElementSpec` ↔ `$defs` 在盘且两处 description 已同批改写（逐字一致）；公共函数 / API 表 1 行 `plan_element_upsert` 的「新增 / 修改」列处置 =「接口面留白 / 无可用契约（不在 schema op 键面）」（不标修改；`design.md`「接口面留白」段明写原因，MUST NOT 为它新增 `properties` 键）——无被误标修改而契约缺项的条目，其行为变化归协议内可查的 `$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` description 承载（均已落盘）⇒ 测试面 = 接口定义（9 op + 154 具名类型，回归）+ `plan_element_upsert` / `check_target` 行为面取 `design.md` 公共 API 表与 delta 场景（留白登记 `## 不可测试项`） | **模块级（恰一个章节）** | 入口同级 `…/crates/core/archi/src/lib_test.rs`（既有，回归锚 + 契约同源）+ 被修改 sidecar `…/crates/core/archi/src/edit/mod_test.rs`（改：断言反转 + 新冷启动用例）+ 既有回归锚 `…/crates/core/archi/src/edit/messages_test.rs` / `…/crates/core/archi/tests/golden_test.rs`（完整清单 = 章节标题 10 份） |
| `Backend.Infra.AgentRuntime`（`entry = ./packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`、`覆盖 = ./packages/desktop/src-tauri/crates/infra/agent/`、`修改意图 = 新增行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约**：`AgentRuntime.schema.json` 在盘可解析非空（9 op + 10 `$defs` 具名类型 = 19 条；`properties` 19 键 = 9 op + 10 类型导出 `$ref`），本批零 diff。一致性核对：公共 API 表 1 行 `tool_surface` ↔ op `tool_surface` 在盘；类型定义零新增 / 零修改；接口定义零修改 ⇒ 一致 ⇒ 测试面 = 接口定义（9 op + 10 具名类型，回归）+ `commit` 建目录 / `mount.rs` 描述 / `archi-knowledge.md` 冷启动句取 `design.md` 修改文件表与 delta 场景 | **模块级（恰一个章节）** | 入口同级 `…/crates/infra/agent/src/lib_test.rs`（既有，回归锚）+ 被修改 sidecar `…/crates/infra/agent/src/sdk/archi_tool_test.rs`（改：冷启动矩阵 + 描述补句）+ `…/crates/infra/agent/src/archi_knowledge_test.rs`（改：体量锚重冻 + 冷启动句）+ 既有回归锚 `…/crates/infra/agent/src/compose_test.rs` / `…/src/sdk/mount_test.rs` / `…/src/sdk/atomic_test.rs` / `…/src/sdk/protect/mod_test.rs`（完整清单 = 章节标题 11 份） |
| `Backend.Core.Workflow`（`entry = ./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`、`覆盖 = ./packages/desktop/src-tauri/crates/core/workflow/`、`修改意图 = 修改行为`） | `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约**：`Workflow.schema.json` 在盘可解析非空（9 op + 76 `$defs` 具名类型 = 85 条；`properties` 61 键 = 9 op + 52 类型导出 `$ref`），本批零 diff。一致性核对：公共 API 表 1 行 `phase_table` ↔ op `phase_table` 在盘；类型定义零新增 / 零修改 ⇒ 一致 ⇒ 测试面 = 接口定义（9 op + 76 具名类型，回归）+ prompt 文本 / 断言随动面取 `design.md` C4 / C5 与 delta 场景 | **模块级（恰一个章节）** | 入口同级 `…/crates/core/workflow/src/lib_test.rs`（既有，回归锚）+ 被修改 sidecar `…/crates/core/workflow/src/write/phase_table_test.rs`（改：全部 legacy 断言随动 + 新单形态 needle）（完整清单 = 章节标题 9 份） |
| `### 无归属`（`packages/desktop/package.json` 版本行、`Archi.schema.json` 契约资产、`openspec/changes/**` 规格增量） | — | 无 | **无测试单元**：版本行 → 见 `## 不可测试项`；`Archi.schema.json` 两处 description 由 `Backend.Core.Archi` 模块级「契约同源」用例行核对（契约资产，不设文件级章节）；`openspec/changes/**` 规格增量 → 见 `## 不可测试项` | — |
| `### 禁止修改文件`（`Backend.Shell` / `Backend.Core.Foundation` 覆盖面） | — | 不改面（零 diff） | **无测试单元**（不改面零 diff 属静态门禁，见 `## 不可测试项`；壳层 `src/commands/atomic_test.rs` 既有两条「父目录缺失 ⇒ Err」断言保持绿属执行门禁，不属本相位测试单元） | — |

> **测试面与落点的唯一表达**: 三模块入口均已声明 ⇒ **各恰一个**模块级章节（共三个），左侧写模块 FQN，右侧为各自测试文件清单（章节标题即本批测试文件清单唯一表达）。模块内文件（`edit/mod.rs` / `edit/messages.rs` / `lib.i.rs` / `sdk/archi_tool.rs` / `sdk/mount.rs` / `archi-knowledge.md` / `prompts/*.md` 等）**MUST NOT** 另立文件级章节——其行为由模块级用例经入口 / 既有 sidecar 与契约面覆盖，登记在 `## 间接覆盖`。
> **取数面边界**: 待测功能派生源 = `archi_detail` 返回的接口面（`Archi.schema.json` 9 op + 154 `$defs`；`AgentRuntime.schema.json` 9 op + 10 `$defs`；`Workflow.schema.json` 9 op + 76 `$defs`）+ `design.md` 公共 API 表（仅 `plan_element_upsert` 一处接口面留白）；接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代；生成物（`.i.*`）不进待测功能派生面。**用例条件**取 `design.md`（DD1–DD7、C1–C7、修改文件表、数据模型、禁止修改文件红线）与三份 delta spec 的 `#### Scenario:`。
> **契约资产核对（`design.md` 变更清单）**: ① 模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml` / `03-backend-infra.toml` 在盘、本批零 diff（零新元素、零新边）；② 接口定义 `Archi.schema.json` 在盘且本相位已改两处 description（实测：`$defs.EditErrorKind.oneOf[TargetInvalid].description` =「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」；`$defs.ElementSpec.properties.create.description` =「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」；`properties` 45 键 / `$defs` 154 项零增删）；`AgentRuntime.schema.json` / `Workflow.schema.json` 零 diff；③ 三份模块文档 `Archi.md` / `AgentRuntime.md` / `Workflow.md` 在盘（`archi_detail` 的 `assets.doc.present = true`）、零 diff；④ 生成物 `crates/core/archi/src/lib.i.rs` 已由 `archi_contract(action = "generate")` 重生成（2 行 doc），`crates/infra/agent/src/lib.i.rs` / `crates/core/workflow/src/lib.i.rs` 零 diff（零产出）；⑤ 留白：`plan_element_upsert` 在 `design.md` 公共函数表「新增 / 修改」列 =「接口面留白 / 无可用契约（不在 schema op 键面）」（不标修改，一致性核对通过）；其行为变化归 `$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` 两句 description 承载（本相位已落盘）→ 留白说明登记 `## 不可测试项 1`。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 13 条 AC（AC-1…AC-13），每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | 批一 · 模型写面落点：`check_target` 的「模型声明目录缺席」拒绝只在 `create == false` 时生效；目录缺席 + `create = true` + 单段 FQN + 显式 `file` ⇒ `plan_element_upsert` `Ok`（`created = true`、`changed` 覆盖给予字段）；plan 层零文件系统写；`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 多段 FQN `ParentMissing` / 单段 FQN 省略 `file` 的 `TargetInvalid` 逐字不变 | `Backend.Core.Archi`（模块级；`src/edit/mod_test.rs` + `src/lib_test.rs`；`plan_element_upsert` 接口面留白见 `## 不可测试项 1`） |
| AC-2 | 批一 · 写面落盘：`sdk/archi_tool.rs::commit` 在 `write_atomic` 前对目标文件父目录 `create_dir_all`（只到父目录一级、不越根）；失败文案「目录创建失败（路径）：错误」，MUST NOT 落为「写入临时文件失败」；`sdk/atomic.rs::write_atomic` 零 diff、「父目录缺失即 Err」语义不变（壳层 `src/commands/atomic_test.rs` 保持绿） | `Backend.Infra.AgentRuntime`（模块级；`src/sdk/archi_tool_test.rs` + `src/sdk/atomic_test.rs` 回归）；壳层 `src/commands/atomic_test.rs` 属 `Backend.Shell` 禁改面，见 `## 不可测试项 7` |
| AC-3 | 批一 · 冷启动矩阵：目录缺席 + 单段 FQN + `file` + `create=true` ⇒ `Ok` 且目录建出（表头 `# <名>（1 元素 / 0 关系）`）；目录缺席 + `create=false` ⇒ `Err` `TargetInvalid`（含「不存在」+ 指路 `create = true`）零落盘；空模型目录（在但为空）⇒ 照常 `Ok`（既有）；多段 FQN 无父 ⇒ `ParentMissing`；单段 FQN 省略 `file` ⇒ `TargetInvalid` | `Backend.Core.Archi`（模块级；`src/edit/mod_test.rs`）+ `Backend.Infra.AgentRuntime`（模块级；`src/sdk/archi_tool_test.rs`） |
| AC-4 | 批一 · 保护闸 / 写权锁零变化：`ProtectRules::evaluate_target` 与 `model_write_lock`（`**/graph/model/**` glob）判据与文案零改动；`parse_dir` / `graph_view` / `new_file_content` / `recount` / `write_atomic` 零改动；壳层 `src/commands/*` 零 diff | `Backend.Infra.AgentRuntime`（模块级；`src/sdk/archi_tool_test.rs` + `src/sdk/protect/mod_test.rs` + `src/compose_test.rs` 回归）+ `Backend.Core.Archi`（模块级；`src/edit/mod_test.rs` / `src/lib_test.rs` 既有回归）；壳层零 diff 见 `## 不可测试项 5` |
| AC-5 | 批一 · 测试随动：`edit/mod_test.rs` 两处「目录缺席应拒 + 不代建目录」断言反转（`create=true ⇒ Ok`）并补「目录缺席 + `create=false` ⇒ 仍 Err」；新增空模型 / 目录缺席冷启动用例；`archi_tool_test.rs` / `mount_test.rs` 保持绿 | `Backend.Core.Archi`（模块级；`src/edit/mod_test.rs`）+ `Backend.Infra.AgentRuntime`（模块级；`src/sdk/archi_tool_test.rs` / `src/sdk/mount_test.rs` 回归） |
| AC-6 | 批一 · 工具描述与知识骨架：`mount.rs` 的 `archi_element` `file` / `create` 描述补「；模型声明目录不存在时也自动建出（冷启动首个元素）」；`archi-knowledge.md` 工具面段补冷启动句（句内零目录字面量）；`archi_knowledge_test.rs` 两处精确 `assert_eq!` + 两处门限文案同批重冻（门限 9020 / 9209 与派生段 189 B 不动） | `Backend.Infra.AgentRuntime`（模块级；`src/sdk/archi_tool_test.rs` + `src/archi_knowledge_test.rs`；`src/sdk/mount_test.rs` 回归） |
| AC-7 | 批二 · 9 份 prompt 去 legacy：9 份角色 md 零 `legacy 文件模式` / `### 实现文件` / `无架构资产`（与 C4 保留句的冲突见 `## 不可测试项 3`）；`proposal-planner` 判据句删、无归属锚点改候选新模块、「模块模式下，」前缀去、标题去「模块模式」；`proposal-evaluator` R2 / R11 改判；其余 7 份 legacy 分支逐句删；`implementation-*` / `test-gen-*` / `acceptance-evaluator` 5 份零 diff | `Backend.Core.Workflow`（模块级；`src/write/phase_table_test.rs` + `src/lib_test.rs`） |
| AC-8 | 批二 · spec 文本随动：`desktop-phase-prompts/spec.md` 按本方 delta 落地（约 13 行 legacy + `:115/:218` 模式判定句 + `:91/:144` `coverage` 禁令；4 条 MODIFIED + 1 条 ADDED）；`desktop-archi-model` / `desktop-archi-agent` delta 同步落地 | 规格面（`openspec/changes/design-legacy-file-mode-takedown/specs/**` 三份 delta 已定稿；`openspec/specs/**` 本批零 diff、归档相位按 delta 合并）——无单元测试路径，见 `## 不可测试项 2` |
| AC-9 | 批二 · 测试断言随动：`phase_table_test.rs` 约 15 处 legacy 断言随句删 / 改；`:5347` needle 删；`:5346` 去「模块模式」；`:5356` 换新句定格；`:5357` 全局视角 needle 不动；`:6428` 注释去「模式判定与」；`repeated` 数组不动 | `Backend.Core.Workflow`（模块级；`src/write/phase_table_test.rs`） |
| AC-10 | 批二 · 残留校验零命中：三串精确匹配全零（`legacy 文件模式`、`### 实现文件`（prompts 目录）、`无架构资产`（workflow crate））；不泛搜 `legacy`（legacy change 记录语义不算残留） | `Backend.Core.Workflow`（模块级；`src/write/phase_table_test.rs` 三串断言）；`### 实现文件` 串与 C4 保留句冲突见 `## 不可测试项 3`；`openspec/specs` 半在归档合并后生效，见 `## 不可测试项 2` |
| AC-11 | 范围与验证跑道：产品面 diff 限三模块（+ 无归属）；模型拓扑零改动（零新元素、零新边）；`Backend.Shell` / `Backend.Core.Foundation` 零 diff；`cargo nextest run -p archi -p agent -p workflow` 全绿；`pnpm run -C ./packages/desktop check` 绿；`crates/core/archi/tests/golden` 语料确认未受「`create = true` 放行目录缺席」触动 | 三模块模块级既有断言复跑（`src/lib_test.rs` 与各既有 sidecar）+ `crates/core/archi/tests/golden_test.rs`（既有回归锚）；范围 / 零 diff / 命令跑道属静态与执行门禁，见 `## 不可测试项 5` |
| AC-12 | 版本与发布纪律：`packages/desktop/package.json` `version` patch +1（`0.7.96` → `0.7.97`，归档时执行）；`tauri.conf.json` 经 `../package.json` 跟随；`src-tauri/Cargo.toml` 不动；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项 4`） |
| AC-13 | 同 change 先后顺序：批一（冷启动建模型）先于批二（legacy 下线）生效；同批提交不留中间态 | 无运行时单元测试面（任务序与提交面静态门禁，见 `## 不可测试项 6`） |

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/messages_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs / packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`edit/mod.rs` / `edit/messages.rs` / `lib.i.rs` / `edit/layout.rs` / `parse` / `dto` / `graph` 均为模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（4 份均既有：`lib_test.rs` 为入口同级回归锚 + 契约同源；`edit/mod_test.rs` 同批随动 + 新冷启动用例；`edit/messages_test.rs` 23 值面 / 判据句回归锚；`tests/golden_test.rs` 语料回归锚）。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 154 具名类型** = 163 条；`properties` 45 键 = 9 op + 36 类型导出 `$ref`（纯引用，不另立条目）；`$defs` 154 项 = 120 object + 34 enum）= **有效契约**。契约与 `design.md` 一致性核对**通过**：`design.md`「类型定义」2 行（`EditErrorKind` / `ElementSpec`）↔ `$defs` 在盘且两处 description 与 DD3 / DD4 逐字一致（本次已落）；「公共函数 / API」1 行 `plan_element_upsert` 的「新增 / 修改」列 =「接口面留白 / 无可用契约（不在 schema op 键面）」（不标修改；`design.md`「接口面留白」段明写原因：写面计划函数族从未进 `properties`，红线 45 键 / 154 项零增删；行为变化归 `$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` description 承载）⇒ 该条按「接口定义留白」处置：用例条件取 `design.md` 公共 API 表与 desktop-archi-model delta 场景（登记 `## 不可测试项 1`，MUST NOT 虚报 op 条目、MUST NOT 静默降级）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 154 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 154 = 163 条）**，每条在 `#### 用例` 至少一行——既有的 8 op / 153 类型同样是待测功能条目（回归口径：其接口面描述所述行为，MUST NOT 当回归锚略过）。**用例条件**取 `design.md`（C1、DD1、DD3、DD4、AC-1、AC-3、AC-5、修改文件表、数据模型、红线）与 desktop-archi-model delta 场景「模型声明目录缺席按 create 分叉」及 desktop-archi-agent delta 冷启动矩阵；接口定义只作条目派生与接口面描述。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/edit/mod_test.rs`（改） | 本批全部行为新测（`check_target` / `plan_element_upsert` 冷启动矩阵、`create=false` 仍拒、空模型目录 Ok 半边、多段 / 单段 / 非一级不变臂、旧串「不代建目录」零命中、零文件系统写、`TargetPlan` 形状锚、三层同源与 doc 补句）+ 既有 `空白与不存在root均err` / `落点四情形文案逐条对齐` 随动 + 其余既有用例零改复跑 |
| `src/edit/messages_test.rs`（既有） | `EditErrorKind` 23 值面 / `ALL` ↔ `criterion()` 逐值对拍 / `TargetInvalid` criterion「落点非法」回归行（零 diff） |
| `src/lib_test.rs`（既有） | 契约同源行（`Archi.schema.json` 两处 description 与 `edit/messages.rs` doc / `lib.i.rs` 生成物同句 + `properties` 45 键 / `$defs` 154 项零增删）、crate 根出口面零随动行、既有契约 op 回归行（`is_identifier` / `is_fqn` 等） |
| `src/api/contract_test.rs` / `src/api/paths_test.rs` / `src/resolve_test.rs` / `src/relation_test.rs` / `src/trace_test.rs` / `src/drift/config_test.rs`（既有，零 diff） | 9 op 契约回归行（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / 四个 `trace_*` / `load_config`；既有断言零改复跑） |
| `tests/golden_test.rs`（既有） | 语料未受「`create = true` 放行目录缺席」触动回归行（golden 只驱动 `parse_dir` / emit / drift，不驱动写面 plan；既有断言零改复跑） |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 `token: string`，返回 boolean
- `is_fqn()`: 元素 FQN 的形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 兼作契约资产文件名（叶段）与分层目录段，是落盘路径派生的唯一前置
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居；空模型合法（全归 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、超上限截断以 `coverage.truncated` 留痕（`root` + `ResolveInput` → `ResolveReport`）
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明元素对同样可查、起点元素不存在才拒绝（`root, from, to` → `PairFacts`）
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限截断并 `truncated` 留痕、计数位仍是真值（`root` + `ExpandRequest` → `ExpandReport`）
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝（`root` + `PathRequest` → `PathReport`）
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 真值、清单受上限约束）；根元素不存在即拒绝（`root` + `SubtreeRequest` → `SubtreeReport`）
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝（`root` + `EdgeRequest` → `EdgeReport`）
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验（文件缺失即空配置；`ignore` 两级锚点二选一、`checks` 必填非空 21 值且与 arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键 / 旧 `pathRules` 拒绝；任一条非法整份拒绝并点名第 N 条）（`root: string` / `known: array<string>` → `CheckConfig`）

**契约面 · 具名类型（`Archi.schema.json` 的 154 个 `$defs`，按 schema 序；120 object + 34 enum，无纯 `$ref`）**

- `ResolveInput`: 坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）
- `ResolveReport`: 一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入下各数组为空）
- `ResolveModel`: 模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信
- `ResolveCoverage`: 本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响
- `ResolveMatch`: 单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）
- `ResolveElement`: 单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情
- `ResolveEntry`: 入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或不在盘
- `ResolveAssets`: 三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」，调用方 MUST NOT 把它读成…
- `ResolveAsset`: 单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是两件事
- `ResolveAssetFiles`: 资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生
- `ResolveAssetFile`: 单条资产落点
- `ResolveGaps`: 缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口
- `ResolveNeighbors`: 一跳邻居：只出直接对端，多跳影响面归拓扑面；每侧超上限即截断并置 `truncated`
- `ResolveNeighbor`: 邻居对端（出 / 入同形）
- `ResolveRegion`: 区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`containing` 是「路径包住查询目录」的祖先方向—…
- `RegionEntry`: 区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）
- `RegionPartial`: 跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」
- `ExpandRequest`: 多跳邻域查询的入参
- `PathRequest`: 最短依赖链查询的入参
- `SubtreeRequest`: 子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态
- `EdgeRequest`: 元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）
- `TraceNode`: 拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情
- `TopologyEdge`: 拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源
- `FrontierNode`: 收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」
- `TraceCounts`: 计数位：与三个数组长度对拍；被截断时仍是真值
- `ExpandReport`: 多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同
- `PathReport`: 最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一
- `SubtreeEdges`: 子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）
- `SubtreeCounts`: 子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数
- `SubtreeReport`: 子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）
- `EdgeReport`: 元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出
- `TraceOccurrence`: 一条命中点：回答「这个依赖写在哪个文件的哪一行」
- `PairFacts`: 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小
- `PairDeclared`: 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置
- `TraceDirection`: 拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_path` 只收 `in` / `out`
- `ArchiDriftKind`: 架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或路径特征猜类别
- `CheckConfig`: 架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）
- `IgnoreRule`: 校验后的一条看护豁免：两级锚点恰一种形态（单元素 `element` 或成对 `from` + `to`，另一形态字段为 `null`——由 `load_config`…
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）
- `Ancestor`: 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）
- `ApiCheckInput`: 判据求值入参（全部借用；零 clone 大结构）
- `ApiError`: 接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出 半真报告」（[`crate::drift::check`] 把它映射进 `Check…
- `ApiFindingSeverity`: 判据级档位（封闭二值，纯进程内枚举——零 serde / specta，不进 IPC）：`warn` 产出 提示、`error` 产出提示并阻断门禁
- `ApiMeta`: 生成载元（`schema` / `emit` / 索引三处**共用**的一份；MUST NOT 另立第二份）
- `ApiParam`: 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）
- `ApiSnapshot`: 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）
- `ApiStatus`: 接口承诺开关（封闭二值；缺省 `Declared`）
- `ApiSymbol`: 一个候选代码符号（bootstrap 与判据共用的中间形态）
- `ApiSymbolKind`: 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）
- `ApiType`: 归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）
- `ArchiApiCheck`: 生成物新鲜度的出线事实（`archi_api_check` 出参）
- `ArchiApiFinding`: 契约判据条目（`apiFindings[]` 的条目形状）
- `ArchiApiFindingKind`: 接口判据种类（封闭十一值；线格式 camelCase）
- `ArchiApiMeta`: 生成载元的出线形态（`ArchiApiCheck.meta`）
- `ArchiApiRef`: 接口状态与三条路径的线面投影（并列字段，**投影只报文件在案事实**）： - `status` = **接口文件在案**（`declared` ⟺ `<叶段>.sche…
- `ArchiApiWriteOutcome`: 生成物写盘结果（`archi_api_generate` 出参）
- `ArchiAssetSet`: 模块三份资产的结构面（`assets`）：三段各自 `present`，**MUST NOT 全或全无**
- `ArchiChangeSummary`: 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）
- `ArchiCheckStatus`: 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）
- `ArchiDependedBy`: 入边对端（`dependedBy` 条目）
- `ArchiDependsOn`: 出边对端（`dependsOn` 条目）
- `ArchiDiagnostic`: 结构诊断投影（`line == 0` 表示位置未知）
- `ArchiDiagnosticKind`: 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）
- `ArchiDocAsset`: 文档资产：`<叶段>.md` 的段名与体量（**零正文**）
- `ArchiDriftEntry`: 漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）
- `ArchiDriftOccurrence`: 违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）
- `ArchiDriftReport`: 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）
- `ArchiElement`: 元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 `edit`）
- `ArchiElementBrief`: 元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影；`module_overview` 退役后不存在「省略元素即看全量薄概览」的形态）
- `ArchiExcludedFile`: 被排除的文件（逐条留痕，MUST NOT 静默丢弃）
- `ArchiFileEntry`: 文件树条目（七字段按声明序出线；扁平、无嵌套）
- `ArchiFileTree`: 文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）
- `ArchiGraph`: 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）
- `ArchiInterfaceAsset`: 接口资产：`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读（**零 content**）
- `ArchiMatchedElement`: 按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）
- `ArchiModuleDetail`: 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）
- `ArchiRelation`: 关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）
- `ArchiRelationDetail`: 单条关系的详情投影（`archi_relation` 的出参）
- `ArchiResolvedEntry`: 入口解析结果（`resolvedEntry`；三字段皆不省略）
- `ArchiScanReport`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）
- `ArchiSearchResult`: 检索结果（薄条目 + 入口文档路径串）
- `ArchiTopologyAsset`: 拓扑资产：元素在模型里的声明位置与度数（键名 `in` 是 Rust 关键字，故字段名带后缀、 线格式由 `rename` 出线）
- `ArchiUnresolvedFile`: 不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）
- `ArtifactDiff`: 三类差异（进程内类型；出线由 [`super::artifact_check`] 投影为 `ArchiApiCheck`）
- `ArtifactWriter`: 生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）
- `BootstrapDrafts`: 起草的两段文本（**唯一返回形**，CLI 与 agent 工具两个出口共用同一份内容）
- `CheckError`: 判定域错误面（封闭四值）：取消与失败面必须**可辨**——runner 靠 `Stopped` 映射 `fault = Some(RunFault::Stopped)`…
- `CheckInput`: 判定入参（观察根 + change 上下文 + 取消标志）
- `CommonRule`: 跨语言映射规则的一条（`common.json` 解析后的内存形态）
- `ConfigError`: 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨—— 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非…
- `Contract`: 一份接口定义的内存投影（手写真相的读面形态）
- `ContractOp`: 一个操作 + 其签名（`properties.<op>.x-function` 解包后的值）
- `DeleteSet`: 删除动作的唯一入参形态：待删元素集 + 待删关系对集
- `DependencyEdge`: 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）
- `Diagnostic`: 结构化诊断（`line == 0` 表示位置未知——serde 自定义错误无 span 时的表达）
- `EdgeMark`: 边标记（封闭四值；本期生产者恒 `None`）
- `EditError`: 写面错误：失败的判据（封闭枚举）+ 当前事实
- `EditErrorKind`: 写面判据（封闭二十三值：前置组二十一 + 自证组二）
- `EditWarning`: 一条写面 warning：判据词 + 档位词 + 判据句与下一步
- `Element`: 单个架构元素
- `ElementFacts`: 一次判定所需的元素级事实（构建后只读）
- `ElementKind`: 元素种类（封闭三值；线格式小写词）
- `ElementSpec`: 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁
- `EmitTarget`: 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）
- `EntryAbsence`: 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段， 由 `apiEntryMissing` 报）、`disabled` =…
- `EntryForm`: 入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供 `EmitTarget.form` （入口形态投影；TS specifier 由入口到入口…
- `EntryProblem`: 入口不可用的理由（封闭二值）：与 `apiEntryMissing` 的两条理由一一对应（形态 / 存在）
- `EntryState`: 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）
- `ExcludeSet`: 编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；规则 原文表与 `GlobSet` 命中下标一一对齐（最小下标优先 = 默认规则优先，确定性）
- `ExportKind`: 导出面的类别（统一导出模型：`properties` 的键只有三种落点）
- `ExportSurface`: 单文件的导出面（[`extract_surface`] 两遍语句遍历的产物）
- `FileEntryKind`: 文件树条目的形态（封闭二值）
- `FileTreeMark`: 文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElements > none`）
- `FixScope`: 处置对象（封闭九值，**纯进程内枚举**——零 `Serialize` / 零 `specta::Type` / 零报告键， 与私有 `Principle` / `ti…
- `FixTarget`: 处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的 **段序**（`ALL` 的顺序即 `FIX_HINT` 的行序…
- `GeneratedFile`: 应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」
- `GeneratedKind`: 生成物种类（封闭二值）
- `ImportBinding`: 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）
- `ImportFact`: 两套解析器的共同产出形状（单条 import 事实）
- `Language`: 源文件语言（封闭三值；按扩展名判定）
- `Model`: 聚合后的完整模型（多文件合并，声明序保留）
- `ModelDiff`: 两模型结构差异（全零即等价）
- `ModelGraph`: 内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）
- `ModelWrite`: 待落盘产物（绝对路径 + 全文 + 写后内容哈希）
- `ModuleRef`: 一条透传目标的三项事实（D40 的唯一承载形态）：Rust 侧读 [`ModuleRef::module_path`] 与 [`ModuleRef::is_public…
- `NamedExport`: 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）
- `Neighborhood`: 1-hop 邻域三项（出边 / 入边 / 直接子元素）
- `NodeMark`: 节点标记（封闭两值；结构错不入标记——结构错一律停摆）
- `Owner`: 归属结果（封闭二值）
- `OwnerIndex`: 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引
- `ParseOutcome`: 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）
- `Position`: 类型出现的位置（**位置词汇的唯一落点**，D43）
- `Relation`: 单条关系（`from -> to`）
- `RelationSpec`: 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作
- `RelationTally`: 内联出边四态计数（四者之和恒等于入参 `relations` 长度）
- `Reorder`: 一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）
- `RustError`: Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨 ——语法错在门禁面转为失败结论，语义错仍归扫描硬失败
- `RustResolver`: Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）
- `ScanInput`: 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）
- `ScanOutcome`: 扫描产出（事实面）
- `SearchOutcome`: 检索结果（元素 FQN 清单 + 资产路径串）
- `SearchScope`: 检索范围（封闭三值）
- `SourceParser`: 单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份（`file` 留空）， 由聚合层回填该文件的 repo 相对路径
- `SourceSpan`: 源文本字节区间（进程内，不进线面、无 serde）
- `StarExport`: 一条通配 re-export（`export * from './x'`）
- `SymbolFace`: 符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）
- `TomlParser`: TOML 源解析器（[`SourceParser`] 的唯一实现）
- `TsResolver`: TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）
- `TypeDecl`: 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）
- `Visibility`: 可见性（封闭四值，bootstrap 剪枝的机械判据）
- `WriteAction`: 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表
- `WriteCounts`: 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）
- `WriteOutcome`: 计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）

**本次变更的模块内面（`design.md` 公共 API 表 / 修改文件表 / 架构组件 C1 / DD1–DD4 / delta 场景）**

- 接口面留白 · `plan_element_upsert`: `pub fn plan_element_upsert(root: &Path, spec: &ElementSpec) -> Result<WriteOutcome, EditError>`（`edit/mod.rs`，经 `lib.rs` 的 `pub use edit::{…}` 导出；不在 `Archi.schema.json` 9 op 键面）——模型声明目录缺席 + `create = true` + 单段 FQN + 显式 `file` ⇒ `Ok`（`created = true`、`changed` 覆盖给予字段、`fresh` 由 `!path.is_file()` 天然为真）；`create = false`（缺省）⇒ 仍 `Err` `TargetInvalid`（判据句含「不存在」并指路 `create = true`）；plan 层仍零文件系统写；其余入参分支逐字不变
- 模块内面 · `check_target`（私有，`edit/mod.rs:1620`）：`if !dir.is_dir()` 的 `Err` 收窄为 `if !dir.is_dir() && !create`；`create == true` 放行继续走 `let fresh = !path.is_file()`；`TargetPlan` 形状零变化（`{ file, fresh }`，不加 `make_dir`）；其余四条 `TargetInvalid` 臂（单段 FQN 省略 `file` / 非一级 `file` / 目标文件缺席无 `create` / 既有元素改落点）与 `ParentMissing` 逐字不变
- 模块内面 · 新判据句（DD3）：`format!("{} 不存在——冷启动建模型需给 create = true（自动建出模型声明目录）", dir.display())`；旧串「（写面不代建目录）」绝迹；`edit/messages.rs` 的 `EditErrorKind::TargetInvalid` doc 与 schema description 同句「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」；`criterion()` 恒为「落点非法」不变
- 模块内面 · 文档同步（DD4）：`ElementSpec.create` 字段 doc「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」；模块 doc「落点四情形」段末补「模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）」；`check_target` 的 `///` doc 同改；不新增参数、不改参数名
- 模块内面 · 零改动锚（AC-4 / AC-11）：`apply_*` / `new_file_content`（表头 `# <stem>（1 元素 / 0 关系）`）/ `recount` / `write_of` / `layout` / `parse_dir` / `graph_view` 零改动；`WriteOutcome` / `EditError` / `ModelWrite` / `EditErrorKind` 23 值面零变化；`lib.i.rs` 生成物 2 行 doc（MUST NOT 手改）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `check_target` 目录缺席 + create=true ⇒ Ok（fresh=true） | 修改 | 改写既有「目录缺席应拒」段（`edit/mod_test.rs` 约 :3196–3211）：`check_target(bare.root(), "App.New", Some("01-x.toml"), true, None, &with_parent)` ⇒ `Ok(TargetPlan)`：`file == archi_graph_model_dir(bare.root()).join("01-x.toml")`、`fresh == true`；调用后 `!archi_graph_model_dir(bare.root()).exists()`（plan 层零写）；`TargetPlan` 字段面仍 `{ file, fresh }`（源码自证无 `make_dir`） | 修改 |
| `check_target` 目录缺席 + create=false ⇒ 仍 Err TargetInvalid（新判据句） | 异常 | 同夹具 `create = false`：`Err` 且 `kind == EditErrorKind::TargetInvalid`、`criterion() == "落点非法"`、`facts` 含「不存在」+「create = true」+「自动建出模型声明目录」，`facts` 不含旧串「不代建目录」；`!archi_graph_model_dir(bare.root()).exists()` | 修改 |
| `plan_element_upsert` 目录缺席 + create=true + 单段 FQN + 显式 file ⇒ Ok 且零文件系统写 | 修改 | 改写既有段（约 :1833–1845）：`bare` 根 + `ElementSpec { fqn: "App", kind: Some(ElementKind::Package), file: Some("01-x.toml"), create: true, .. }` ⇒ `Ok`：`plan.write.file == archi_graph_model_dir(bare.root()).join("01-x.toml")`；`plan.created == true`；`plan.changed` 含 `kind` 且为参数面字段名子集；`plan.write.content` 首行 `# 01-x（1 元素 / 0 关系）` + `[element.App]` + `kind = "package"`；`plan.write.hash` 为 `sha256:` 形态；**调用后目录与文件均不存在**（`!archi_graph_model_dir(bare.root()).exists()` 且 `!plan.write.file.exists()` = plan 层零写盘） | 修改 |
| `plan_element_upsert` 目录缺席 + 缺省 create（false）⇒ Err 零文本产出 | 异常 | 同夹具省略 `create`（与 `create: false` 两形态）：`Err` `TargetInvalid`；`facts` 含「不存在」+「create = true」；无 `WriteOutcome` 产出（零文本）；`!archi_graph_model_dir(bare.root()).exists()`（零落盘）——delta 场景「模型声明目录缺席按 create 分叉」两半逐字 | 新增 |
| 空模型目录（在但为空）+ 单段 FQN + file + create=true ⇒ 照常 Ok | 回归 | 既有 `空白与不存在root均err` 的 Ok 半边零改复跑：`create_dir_all(archi_graph_model_dir(empty.root()))` 后 `plan_element_upsert` ⇒ `Ok` 且 `model_of(content).element("App").is_some()`；目录仍为空（plan 零写）；空模型零诊断不拦截 | 回归 |
| 目录缺席 + create=true + 多段 FQN 无父 ⇒ ParentMissing | 异常 | `bare` 根 + `fqn = "App.Core"` + 空模型 + `file = "01-x.toml"` + `create = true` ⇒ `Err` `ParentMissing`（`facts` 含父 FQN 与「祖先须显式声明」）；判据序：父判据先于落点判据（不先报目录缺席）；目录未被建出 | 新增 |
| 目录缺席 + create=true + 单段 FQN 省略 file ⇒ TargetInvalid（需给 file） | 异常 | `bare` 根 + `fqn = "App"` + `file = None` + `create = true` ⇒ `Err` `TargetInvalid`，`facts` 含「单段 FQN」与「必须给出 file」（与既有形态逐字同句）；目录未被建出 | 新增 |
| 目录缺席 + create=true + 非一级 file 五形态 | 异常 | `check_target` 与 `plan_element_upsert` 两入口对 `["a/b.toml", "/abs.toml", "x.json", "../x.toml", ""]` 各调一次：`Err` `TargetInvalid`，`facts` 含「不在模型声明目录一级」（判据序先于目录缺席判据、逐字不变）；零落盘 | 表驱动（5 形态） |
| `落点四情形文案逐条对齐`（随动复跑） | 修改 | 既有四臂逐字保留：单段 FQN 省略 file（「单段 FQN」）、父不在案 `ParentMissing`（`facts` 含父 FQN）、既有元素改落点（「迁文件属独立语义」）、目标文件缺席无 `create`（「create = true」+「防拼错名字造出幽灵文件」）、非一级（「不在模型声明目录一级」）；新建落点 Ok 分支（既有文件 + create / 既有元素同值）复跑 | 修改 |
| 旧串「不代建目录」绝迹与三层同源 | 修改 | 源码自证：`edit/mod.rs`（含 `check_target` 的 `///` doc）零命中「不代建目录」；`edit/messages.rs` 的 `EditErrorKind::TargetInvalid` doc 含「目录缺席且 `create = false`」；`lib.i.rs` 同句 doc 在场；`Archi.schema.json` 两处 description（`$defs.EditErrorKind.oneOf[TargetInvalid].description` 与 `$defs.ElementSpec.properties.create.description`）与 DD3 / DD4 逐字一致（经既有 `repo_root()` 读盘）+ `properties` 45 键 / `$defs` 154 项零增删 | 修改 |
| `ElementSpec.create` doc 与模块 doc 补句（DD4） | 修改 | 源码自证：`edit/mod.rs` 的 `ElementSpec.create` 字段 doc 含「目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`」与「目录缺席时写盘消费面建出目录」；模块 doc「落点四情形」段含「模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）」；`ElementSpec` 字段面与三态类型零变化（既有形状断言复跑） | 修改 |
| `TargetPlan` 形状零变化 / plan 层零文件系统写结构锚 | 修改 | 源码自证：`struct TargetPlan { file, fresh }` 恰两字段（零 `make_dir`）；`edit/mod.rs` 写面路径零 `create_dir_all` / `write_atomic` 调用（`archi` crate 零写盘，既有结构锚复跑）；`apply_*` / `new_file_content` / `recount` / `write_of` 零改动（既有用例复跑） | 修改 |
| 写面 `Ok` 路径表头由既有 `new_file_content` 生成 | 回归 | `new_file_content` 既有断言复跑（stem 去 `.toml`、计数来自重解析、`# {stem}（N 元素 / M 关系）`）；冷启动 Ok 路径 `content` 首行命中 `# 01-x（1 元素 / 0 关系）`（与场景 `# 01-backend（1 元素 / 0 关系）` 同构） | 回归 |
| 目录在盘时的既有落点分支不变 | 回归 | 既有「目标文件缺席且无 create 拒 / 给 create ⇒ 新建落点 Ok」两段（约 :3255–3270、:3895–3940）零改复跑：目录在盘时的 `fresh && !create` 分支与 Ok 分支逐字不变；`create_dir_all` 不在 plan 层发生 | 回归 |
| `golden` 语料未受「create=true 放行目录缺席」触动（AC-11） | 回归 | `tests/golden_test.rs` 既有断言全量零改复跑（golden 只驱动 `parse_dir` / emit / drift，不驱动写面 plan）；`tests/corpus` 零增删改；`archi_check` 的 artifacts 面属静态跑道（见 `## 不可测试项 5`） | 回归 |
| `is_identifier()` | 回归 | 接口面描述所述行为复跑：`[A-Za-z_][A-Za-z0-9_]*` 全串匹配；`"abc"` / `"_x1"` true，`""` / `"1a"` / `"a-b"` / 非 ASCII false；`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用同一条实现（既有 `api/contract_test.rs` 断言复跑） | 回归 |
| `is_fqn()` | 回归 | 非空、不含路径分隔符与盘符前缀、无空段；`"App.Core.Archi"` true；`""` / `".App"` / `"App..X"` / `"a/b"` / `"C:App"` false；FQN 是落盘路径派生唯一前置（既有 `api/paths_test.rs` 断言复跑） | 回归 |
| `resolve()` | 回归 | 三组坐标（`files` / `dirs` / `elements`）归属与 `matched` / `via`；空模型合法（全 `null` 进 `gaps.unowned`）；三组全空拒绝；`includeFiles` 才读源文件清单；超上限截断以 `coverage.truncated` 留痕；区域四类（`containing` 永不进 `matches`）；`load_config` 调用点行为逐字不变（既有 `resolve_test.rs` 复跑） | 回归 |
| `edge_facts()` | 回归 | `declared` 可空 + `used` + 两桶求差 + `occurrences` + `scannedFiles`（0 是有效信号）；未声明元素对可查；起点元素不存在拒绝；与 `trace_edge` 同一份对账（既有 `relation_test.rs` 复跑） | 回归 |
| `trace_expand()` | 回归 | depth 1..3（0 / 4 拒绝）；节点 BFS 层序 / 同层 FQN 序 / 边端点序确定性（同输入逐字节相同）；超上限截断留痕且 `counts` 真值（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_path()` | 回归 | 有链返回确定性单链 `found = true`；无链 `found = false` 是合法报告非错误；起点 / 终点不存在拒绝；`direction` 只收 `in` / `out`（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_subtree()` | 回归 | 节点 = 自身 + 严格 FQN 前缀后代（FQN 序）；`counts` 三类边真值、清单受上限约束；根元素不存在拒绝（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_edge()` | 回归 | 以元素对为入口的拓扑投影；`declared = null` 缺席不是错误；起点元素不存在拒绝；与 `edge_facts` 同一份对账（既有 `trace_test.rs` 复跑） | 回归 |
| `load_config()` | 回归 | 接口面描述所述行为复跑：文件缺失 ⇒ 空配置（零豁免零报错）；`ignore` 两级锚点二选一（混写 / 残缺拒）、`checks` 必填非空（21 值、arity 匹配）、`reason` 必填非空白、锚点须在 `known` 内；未知键与旧 `pathRules` 拒绝；任一条非法整份拒绝并点名第 N 条（既有 `drift/config_test.rs` 断言复跑） | 回归 |
| `ResolveInput` | 回归 | 接口面描述所述行为复跑：坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）（既有断言复跑） | 回归 |
| `ResolveReport` | 回归 | 接口面描述所述行为复跑：一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入…（既有断言复跑） | 回归 |
| `ResolveModel` | 回归 | 接口面描述所述行为复跑：模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信（既有断言复跑） | 回归 |
| `ResolveCoverage` | 回归 | 接口面描述所述行为复跑：本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响（既有断言复跑） | 回归 |
| `ResolveMatch` | 回归 | 接口面描述所述行为复跑：单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）（既有断言复跑） | 回归 |
| `ResolveElement` | 回归 | 接口面描述所述行为复跑：单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情（既有断言复跑） | 回归 |
| `ResolveEntry` | 回归 | 接口面描述所述行为复跑：入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或…（既有断言复跑） | 回归 |
| `ResolveAssets` | 回归 | 接口面描述所述行为复跑：三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路…（既有断言复跑） | 回归 |
| `ResolveAsset` | 回归 | 接口面描述所述行为复跑：单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是…（既有断言复跑） | 回归 |
| `ResolveAssetFiles` | 回归 | 接口面描述所述行为复跑：资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生（既有断言复跑） | 回归 |
| `ResolveAssetFile` | 回归 | 接口面描述所述行为复跑：单条资产落点（既有断言复跑） | 回归 |
| `ResolveGaps` | 回归 | 接口面描述所述行为复跑：缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口（既有断言复跑） | 回归 |
| `ResolveNeighbors` | 回归 | 接口面描述所述行为复跑：一跳邻居：只出直接对端，多跳影响面归拓扑面；每侧超上限即截断并置 `truncated`（既有断言复跑） | 回归 |
| `ResolveNeighbor` | 回归 | 接口面描述所述行为复跑：邻居对端（出 / 入同形）（既有断言复跑） | 回归 |
| `ResolveRegion` | 回归 | 接口面描述所述行为复跑：区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`conta…（既有断言复跑） | 回归 |
| `RegionEntry` | 回归 | 接口面描述所述行为复跑：区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）（既有断言复跑） | 回归 |
| `RegionPartial` | 回归 | 接口面描述所述行为复跑：跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」（既有断言复跑） | 回归 |
| `ExpandRequest` | 回归 | 接口面描述所述行为复跑：多跳邻域查询的入参（既有断言复跑） | 回归 |
| `PathRequest` | 回归 | 接口面描述所述行为复跑：最短依赖链查询的入参（既有断言复跑） | 回归 |
| `SubtreeRequest` | 回归 | 接口面描述所述行为复跑：子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态（既有断言复跑） | 回归 |
| `EdgeRequest` | 回归 | 接口面描述所述行为复跑：元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）（既有断言复跑） | 回归 |
| `TraceNode` | 回归 | 接口面描述所述行为复跑：拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情（既有断言复跑） | 回归 |
| `TopologyEdge` | 回归 | 接口面描述所述行为复跑：拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源（既有断言复跑） | 回归 |
| `FrontierNode` | 回归 | 接口面描述所述行为复跑：收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」（既有断言复跑） | 回归 |
| `TraceCounts` | 回归 | 接口面描述所述行为复跑：计数位：与三个数组长度对拍；被截断时仍是真值（既有断言复跑） | 回归 |
| `ExpandReport` | 回归 | 接口面描述所述行为复跑：多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同（既有断言复跑） | 回归 |
| `PathReport` | 回归 | 接口面描述所述行为复跑：最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一（既有断言复跑） | 回归 |
| `SubtreeEdges` | 回归 | 接口面描述所述行为复跑：子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）（既有断言复跑） | 回归 |
| `SubtreeCounts` | 回归 | 接口面描述所述行为复跑：子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数（既有断言复跑） | 回归 |
| `SubtreeReport` | 回归 | 接口面描述所述行为复跑：子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）（既有断言复跑） | 回归 |
| `EdgeReport` | 回归 | 接口面描述所述行为复跑：元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出（既有断言复跑） | 回归 |
| `TraceOccurrence` | 回归 | 接口面描述所述行为复跑：一条命中点：回答「这个依赖写在哪个文件的哪一行」（既有断言复跑） | 回归 |
| `PairFacts` | 回归 | 接口面描述所述行为复跑：元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小（既有断言复跑） | 回归 |
| `PairDeclared` | 回归 | 接口面描述所述行为复跑：一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置（既有断言复跑） | 回归 |
| `TraceDirection` | 回归 | 接口面描述所述行为复跑：拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_p…（既有断言复跑） | 回归 |
| `ArchiDriftKind` | 回归 | 接口面描述所述行为复跑：架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或…（既有断言复跑） | 回归 |
| `CheckConfig` | 回归 | 接口面描述所述行为复跑：架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）（既有断言复跑） | 回归 |
| `IgnoreRule` | 回归 | 接口面描述所述行为复跑：校验后的一条看护豁免：两级锚点恰一种形态（单元素 `element` 或成对 `from` + `to`，另一形态字段为…（既有断言复跑） | 回归 |
| `ArchiDriftSuppressedEntry` | 回归 | 接口面描述所述行为复跑：被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）（既有断言复跑） | 回归 |
| `Ancestor` | 回归 | 接口面描述所述行为复跑：一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns`…（既有断言复跑） | 回归 |
| `ApiCheckInput` | 回归 | 接口面描述所述行为复跑：判据求值入参（全部借用；零 clone 大结构）（既有断言复跑） | 回归 |
| `ApiError` | 回归 | 接口面描述所述行为复跑：接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出 半真报告」（[`crate::dri…（既有断言复跑） | 回归 |
| `ApiFindingSeverity` | 回归 | 接口面描述所述行为复跑：判据级档位（封闭二值，纯进程内枚举——零 serde / specta，不进 IPC）：`warn` 产出 提示、`er…（既有断言复跑） | 回归 |
| `ApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元（`schema` / `emit` / 索引三处**共用**的一份；MUST NOT 另立第二份）（既有断言复跑） | 回归 |
| `ApiParam` | 回归 | 接口面描述所述行为复跑：单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）（既有断言复跑） | 回归 |
| `ApiSnapshot` | 回归 | 接口面描述所述行为复跑：一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）（既有断言复跑） | 回归 |
| `ApiStatus` | 回归 | 接口面描述所述行为复跑：接口承诺开关（封闭二值；缺省 `Declared`）（既有断言复跑） | 回归 |
| `ApiSymbol` | 回归 | 接口面描述所述行为复跑：一个候选代码符号（bootstrap 与判据共用的中间形态）（既有断言复跑） | 回归 |
| `ApiSymbolKind` | 回归 | 接口面描述所述行为复跑：代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）（既有断言复跑） | 回归 |
| `ApiType` | 回归 | 接口面描述所述行为复跑：归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）（既有断言复跑） | 回归 |
| `ArchiApiCheck` | 回归 | 接口面描述所述行为复跑：生成物新鲜度的出线事实（`archi_api_check` 出参）（既有断言复跑） | 回归 |
| `ArchiApiFinding` | 回归 | 接口面描述所述行为复跑：契约判据条目（`apiFindings[]` 的条目形状）（既有断言复跑） | 回归 |
| `ArchiApiFindingKind` | 回归 | 接口面描述所述行为复跑：接口判据种类（封闭十一值；线格式 camelCase）（既有断言复跑） | 回归 |
| `ArchiApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元的出线形态（`ArchiApiCheck.meta`）（既有断言复跑） | 回归 |
| `ArchiApiRef` | 回归 | 接口面描述所述行为复跑：接口状态与三条路径的线面投影（并列字段，**投影只报文件在案事实**）： - `status` = **接口文件在案**…（既有断言复跑） | 回归 |
| `ArchiApiWriteOutcome` | 回归 | 接口面描述所述行为复跑：生成物写盘结果（`archi_api_generate` 出参）（既有断言复跑） | 回归 |
| `ArchiAssetSet` | 回归 | 接口面描述所述行为复跑：模块三份资产的结构面（`assets`）：三段各自 `present`，**MUST NOT 全或全无**（既有断言复跑） | 回归 |
| `ArchiChangeSummary` | 回归 | 接口面描述所述行为复跑：模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）（既有断言复跑） | 回归 |
| `ArchiCheckStatus` | 回归 | 接口面描述所述行为复跑：检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）（既有断言复跑） | 回归 |
| `ArchiDependedBy` | 回归 | 接口面描述所述行为复跑：入边对端（`dependedBy` 条目）（既有断言复跑） | 回归 |
| `ArchiDependsOn` | 回归 | 接口面描述所述行为复跑：出边对端（`dependsOn` 条目）（既有断言复跑） | 回归 |
| `ArchiDiagnostic` | 回归 | 接口面描述所述行为复跑：结构诊断投影（`line == 0` 表示位置未知）（既有断言复跑） | 回归 |
| `ArchiDiagnosticKind` | 回归 | 接口面描述所述行为复跑：结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）（既有断言复跑） | 回归 |
| `ArchiDocAsset` | 回归 | 接口面描述所述行为复跑：文档资产：`<叶段>.md` 的段名与体量（**零正文**）（既有断言复跑） | 回归 |
| `ArchiDriftEntry` | 回归 | 接口面描述所述行为复跑：漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）（既有断言复跑） | 回归 |
| `ArchiDriftModel` | 回归 | 接口面描述所述行为复跑：模型面事实（元素 / 关系计数 + 结构错 + 模型警告）（既有断言复跑） | 回归 |
| `ArchiDriftOccurrence` | 回归 | 接口面描述所述行为复跑：违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）（既有断言复跑） | 回归 |
| `ArchiDriftReport` | 回归 | 接口面描述所述行为复跑：架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）（既有断言复跑） | 回归 |
| `ArchiElement` | 回归 | 接口面描述所述行为复跑：元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 `edit`）（既有断言复跑） | 回归 |
| `ArchiElementBrief` | 回归 | 接口面描述所述行为复跑：元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影；`module_overview` 退…（既有断言复跑） | 回归 |
| `ArchiExcludedFile` | 回归 | 接口面描述所述行为复跑：被排除的文件（逐条留痕，MUST NOT 静默丢弃）（既有断言复跑） | 回归 |
| `ArchiFileEntry` | 回归 | 接口面描述所述行为复跑：文件树条目（七字段按声明序出线；扁平、无嵌套）（既有断言复跑） | 回归 |
| `ArchiFileTree` | 回归 | 接口面描述所述行为复跑：文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）（既有断言复跑） | 回归 |
| `ArchiGraph` | 回归 | 接口面描述所述行为复跑：画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空…（既有断言复跑） | 回归 |
| `ArchiInterfaceAsset` | 回归 | 接口面描述所述行为复跑：接口资产：`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读（**零 content**）（既有断言复跑） | 回归 |
| `ArchiMatchedElement` | 回归 | 接口面描述所述行为复跑：按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）（既有断言复跑） | 回归 |
| `ArchiModuleDetail` | 回归 | 接口面描述所述行为复跑：单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）（既有断言复跑） | 回归 |
| `ArchiRelation` | 回归 | 接口面描述所述行为复跑：关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）（既有断言复跑） | 回归 |
| `ArchiRelationDetail` | 回归 | 接口面描述所述行为复跑：单条关系的详情投影（`archi_relation` 的出参）（既有断言复跑） | 回归 |
| `ArchiResolvedEntry` | 回归 | 接口面描述所述行为复跑：入口解析结果（`resolvedEntry`；三字段皆不省略）（既有断言复跑） | 回归 |
| `ArchiScanReport` | 回归 | 接口面描述所述行为复跑：扫描面事实（枚举 / 排除 / 归属 / 留痕）（既有断言复跑） | 回归 |
| `ArchiSearchResult` | 回归 | 接口面描述所述行为复跑：检索结果（薄条目 + 入口文档路径串）（既有断言复跑） | 回归 |
| `ArchiTopologyAsset` | 回归 | 接口面描述所述行为复跑：拓扑资产：元素在模型里的声明位置与度数（键名 `in` 是 Rust 关键字，故字段名带后缀、 线格式由 `rename…（既有断言复跑） | 回归 |
| `ArchiUnresolvedFile` | 回归 | 接口面描述所述行为复跑：不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）（既有断言复跑） | 回归 |
| `ArtifactDiff` | 回归 | 接口面描述所述行为复跑：三类差异（进程内类型；出线由 [`super::artifact_check`] 投影为 `ArchiApiCheck`…（既有断言复跑） | 回归 |
| `ArtifactWriter` | 回归 | 接口面描述所述行为复跑：生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）（既有断言复跑） | 回归 |
| `BootstrapDrafts` | 回归 | 接口面描述所述行为复跑：起草的两段文本（**唯一返回形**，CLI 与 agent 工具两个出口共用同一份内容）（既有断言复跑） | 回归 |
| `CheckError` | 回归 | 接口面描述所述行为复跑：判定域错误面（封闭四值）：取消与失败面必须**可辨**——runner 靠 `Stopped` 映射 `fault =…（既有断言复跑） | 回归 |
| `CheckInput` | 回归 | 接口面描述所述行为复跑：判定入参（观察根 + change 上下文 + 取消标志）（既有断言复跑） | 回归 |
| `CommonRule` | 回归 | 接口面描述所述行为复跑：跨语言映射规则的一条（`common.json` 解析后的内存形态）（既有断言复跑） | 回归 |
| `ConfigError` | 回归 | 接口面描述所述行为复跑：看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨—— 语法错在门…（既有断言复跑） | 回归 |
| `Contract` | 回归 | 接口面描述所述行为复跑：一份接口定义的内存投影（手写真相的读面形态）（既有断言复跑） | 回归 |
| `ContractOp` | 回归 | 接口面描述所述行为复跑：一个操作 + 其签名（`properties.<op>.x-function` 解包后的值）（既有断言复跑） | 回归 |
| `DeleteSet` | 回归 | 接口面描述所述行为复跑：删除动作的唯一入参形态：待删元素集 + 待删关系对集（既有断言复跑） | 回归 |
| `DependencyEdge` | 回归 | 接口面描述所述行为复跑：跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）（既有断言复跑） | 回归 |
| `Diagnostic` | 回归 | 接口面描述所述行为复跑：结构化诊断（`line == 0` 表示位置未知——serde 自定义错误无 span 时的表达）（既有断言复跑） | 回归 |
| `EdgeMark` | 回归 | 接口面描述所述行为复跑：边标记（封闭四值；本期生产者恒 `None`）（既有断言复跑） | 回归 |
| `EditError` | 回归 | 接口面描述所述行为复跑：写面错误：失败的判据（封闭枚举）+ 当前事实（既有断言复跑） | 回归 |
| `EditErrorKind` | 回归 | 接口面描述所述行为复跑：写面判据（封闭二十三值：前置组二十一 + 自证组二）（既有断言复跑） | 回归 |
| `EditWarning` | 回归 | 接口面描述所述行为复跑：一条写面 warning：判据词 + 档位词 + 判据句与下一步（既有断言复跑） | 回归 |
| `Element` | 回归 | 接口面描述所述行为复跑：单个架构元素（既有断言复跑） | 回归 |
| `ElementFacts` | 回归 | 接口面描述所述行为复跑：一次判定所需的元素级事实（构建后只读）（既有断言复跑） | 回归 |
| `ElementKind` | 回归 | 接口面描述所述行为复跑：元素种类（封闭三值；线格式小写词）（既有断言复跑） | 回归 |
| `ElementSpec` | 回归 | 接口面描述所述行为复跑：元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁（既有断言复跑） | 回归 |
| `EmitTarget` | 回归 | 接口面描述所述行为复跑：单份生成物的渲染目标（语言 + 入口形态 + 透传查表）（既有断言复跑） | 回归 |
| `EntryAbsence` | 回归 | 接口面描述所述行为复跑：入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段， 由 `apiEntryM…（既有断言复跑） | 回归 |
| `EntryForm` | 回归 | 接口面描述所述行为复跑：入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供 `EmitTarget.form` （入口…（既有断言复跑） | 回归 |
| `EntryProblem` | 回归 | 接口面描述所述行为复跑：入口不可用的理由（封闭二值）：与 `apiEntryMissing` 的两条理由一一对应（形态 / 存在）（既有断言复跑） | 回归 |
| `EntryState` | 回归 | 接口面描述所述行为复跑：入口解析的结论（封闭三态：有值 / 不可用 / 缺席）（既有断言复跑） | 回归 |
| `ExcludeSet` | 回归 | 接口面描述所述行为复跑：编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；规则 原文表与 `GlobSet` 命中下标一…（既有断言复跑） | 回归 |
| `ExportKind` | 回归 | 接口面描述所述行为复跑：导出面的类别（统一导出模型：`properties` 的键只有三种落点）（既有断言复跑） | 回归 |
| `ExportSurface` | 回归 | 接口面描述所述行为复跑：单文件的导出面（[`extract_surface`] 两遍语句遍历的产物）（既有断言复跑） | 回归 |
| `FileEntryKind` | 回归 | 接口面描述所述行为复跑：文件树条目的形态（封闭二值）（既有断言复跑） | 回归 |
| `FileTreeMark` | 回归 | 接口面描述所述行为复跑：文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElemen…（既有断言复跑） | 回归 |
| `FixScope` | 回归 | 接口面描述所述行为复跑：处置对象（封闭九值，**纯进程内枚举**——零 `Serialize` / 零 `specta::Type` / 零报告…（既有断言复跑） | 回归 |
| `FixTarget` | 回归 | 接口面描述所述行为复跑：处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的 **段序**（`…（既有断言复跑） | 回归 |
| `GeneratedFile` | 回归 | 接口面描述所述行为复跑：应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」（既有断言复跑） | 回归 |
| `GeneratedKind` | 回归 | 接口面描述所述行为复跑：生成物种类（封闭二值）（既有断言复跑） | 回归 |
| `ImportBinding` | 回归 | 接口面描述所述行为复跑：一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）（既有断言复跑） | 回归 |
| `ImportFact` | 回归 | 接口面描述所述行为复跑：两套解析器的共同产出形状（单条 import 事实）（既有断言复跑） | 回归 |
| `Language` | 回归 | 接口面描述所述行为复跑：源文件语言（封闭三值；按扩展名判定）（既有断言复跑） | 回归 |
| `Model` | 回归 | 接口面描述所述行为复跑：聚合后的完整模型（多文件合并，声明序保留）（既有断言复跑） | 回归 |
| `ModelDiff` | 回归 | 接口面描述所述行为复跑：两模型结构差异（全零即等价）（既有断言复跑） | 回归 |
| `ModelGraph` | 回归 | 接口面描述所述行为复跑：内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）（既有断言复跑） | 回归 |
| `ModelWrite` | 回归 | 接口面描述所述行为复跑：待落盘产物（绝对路径 + 全文 + 写后内容哈希）（既有断言复跑） | 回归 |
| `ModuleRef` | 回归 | 接口面描述所述行为复跑：一条透传目标的三项事实（D40 的唯一承载形态）：Rust 侧读 [`ModuleRef::module_path`]…（既有断言复跑） | 回归 |
| `NamedExport` | 回归 | 接口面描述所述行为复跑：一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specif…（既有断言复跑） | 回归 |
| `Neighborhood` | 回归 | 接口面描述所述行为复跑：1-hop 邻域三项（出边 / 入边 / 直接子元素）（既有断言复跑） | 回归 |
| `NodeMark` | 回归 | 接口面描述所述行为复跑：节点标记（封闭两值；结构错不入标记——结构错一律停摆）（既有断言复跑） | 回归 |
| `Owner` | 回归 | 接口面描述所述行为复跑：归属结果（封闭二值）（既有断言复跑） | 回归 |
| `OwnerIndex` | 回归 | 接口面描述所述行为复跑：归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引（既有断言复跑） | 回归 |
| `ParseOutcome` | 回归 | 接口面描述所述行为复跑：解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）（既有断言复跑） | 回归 |
| `Position` | 回归 | 接口面描述所述行为复跑：类型出现的位置（**位置词汇的唯一落点**，D43）（既有断言复跑） | 回归 |
| `Relation` | 回归 | 接口面描述所述行为复跑：单条关系（`from -> to`）（既有断言复跑） | 回归 |
| `RelationSpec` | 回归 | 接口面描述所述行为复跑：内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作（既有断言复跑） | 回归 |
| `RelationTally` | 回归 | 接口面描述所述行为复跑：内联出边四态计数（四者之和恒等于入参 `relations` 长度）（既有断言复跑） | 回归 |
| `Reorder` | 回归 | 接口面描述所述行为复跑：一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）（既有断言复跑） | 回归 |
| `RustError` | 回归 | 接口面描述所述行为复跑：Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨 ——语…（既有断言复跑） | 回归 |
| `RustResolver` | 回归 | 接口面描述所述行为复跑：Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）（既有断言复跑） | 回归 |
| `ScanInput` | 回归 | 接口面描述所述行为复跑：扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）（既有断言复跑） | 回归 |
| `ScanOutcome` | 回归 | 接口面描述所述行为复跑：扫描产出（事实面）（既有断言复跑） | 回归 |
| `SearchOutcome` | 回归 | 接口面描述所述行为复跑：检索结果（元素 FQN 清单 + 资产路径串）（既有断言复跑） | 回归 |
| `SearchScope` | 回归 | 接口面描述所述行为复跑：检索范围（封闭三值）（既有断言复跑） | 回归 |
| `SourceParser` | 回归 | 接口面描述所述行为复跑：单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份（`file` 留空）， 由聚合层回填该文件的 repo 相对…（既有断言复跑） | 回归 |
| `SourceSpan` | 回归 | 接口面描述所述行为复跑：源文本字节区间（进程内，不进线面、无 serde）（既有断言复跑） | 回归 |
| `StarExport` | 回归 | 接口面描述所述行为复跑：一条通配 re-export（`export * from './x'`）（既有断言复跑） | 回归 |
| `SymbolFace` | 回归 | 接口面描述所述行为复跑：符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）（既有断言复跑） | 回归 |
| `TomlParser` | 回归 | 接口面描述所述行为复跑：TOML 源解析器（[`SourceParser`] 的唯一实现）（既有断言复跑） | 回归 |
| `TsResolver` | 回归 | 接口面描述所述行为复跑：TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolve…（既有断言复跑） | 回归 |
| `TypeDecl` | 回归 | 接口面描述所述行为复跑：一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）（既有断言复跑） | 回归 |
| `Visibility` | 回归 | 接口面描述所述行为复跑：可见性（封闭四值，bootstrap 剪枝的机械判据）（既有断言复跑） | 回归 |
| `WriteAction` | 回归 | 接口面描述所述行为复跑：写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表（既有断言复跑） | 回归 |
| `WriteCounts` | 回归 | 接口面描述所述行为复跑：元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）（既有断言复跑） | 回归 |
| `WriteOutcome` | 回归 | 接口面描述所述行为复跑：计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock · 真实 `TempDir` + 真实盘面 | 既有 `TempDir::new(tag)` / `tempfile::Builder` 合成真实临时根与真实模型文件（`write_model`）；`archi_graph_model_dir` 真实派生；不替身 `is_dir` / `exists` / `read_to_string`——「目录缺席 + create 分支」与「plan 层零写盘」都必须靠真实盘面判定（替身会让「零写盘」不可辨） | 全部冷启动 / 落点 / 计划层用例 |
| 无 mock · 真实 `Model` 与纯函数链 | `check_target` / `plan_element_upsert` 直调，走真实 `parse_dir` / `apply_*` / 渲染 / 重解析自证 / 表头回填；不替身解析器 / 规范化 / 自证链 | 全部落点与反馈面用例 |
| 无 mock · 源码自证（真实读盘） | 源码锚（`edit/mod.rs` / `edit/messages.rs` / `lib.i.rs`；`Archi.schema.json` 经 `CARGO_MANIFEST_DIR` 上溯 `repo_root()` 既有先例）真实读取，非 doc 注释处剔注释后再计数，doc 注释处逐句断言 | 三层同源 / 旧串绝迹 / `TargetPlan` 形状 / 零写盘结构锚 |
| 无 mock · 零外部依赖 | 本模块零网络、零子进程、零时钟、零随机；唯一外部状态是 `TempDir` 与进程内文件系统 | 全部用例 |

---

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/atomic_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/mod_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/model_catalog_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/model_spec_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/log_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/store_port_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/archi_tool.rs` / `sdk/mount.rs` / `archi-knowledge.md` / `archi_knowledge.rs` / `compose.rs` / `sdk/atomic.rs` / `sdk/protect/**` 均为模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（7 份均既有：`lib_test.rs` 为入口同级回归锚；`sdk/archi_tool_test.rs` 与 `archi_knowledge_test.rs` 同批随动 + 新冷启动用例；`compose_test.rs`（`tool_surface` / `model_write_lock` 回归锚）与 `sdk/mount_test.rs` / `sdk/atomic_test.rs` / `sdk/protect/mod_test.rs` 为既有回归锚）。

**测试面**：`AgentRuntime.schema.json` 在盘、可解析且非空（**9 op / 10 具名类型** = 19 条；`properties` 19 键 = 9 op + 10 类型导出 `$ref`；`$defs` 10 项 = 6 object + 3 备注（`$comment` 形态）+ 1 enum）= **有效契约**，本批零 diff。契约与 `design.md` 一致性核对：「公共函数 / API」1 行 `tool_surface` ↔ op `tool_surface` 在盘（签名 / 返回形状零变化，仅 `archi_element` 两参数 description 文本随 `mount.rs` 投影出线）；「类型定义」零新增 / 零修改 ⇒ 一致。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 10 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 10 = 19 条）**，每条在 `#### 用例` 至少一行；本次变更的模块内面（`commit` 建目录、`mount.rs` 两处 description、`archi-knowledge.md` 冷启动句、体量锚重冻、零改动锚）另列条目。**用例条件**取 `design.md`（C2、C3、DD1、DD2、DD4、DD5、AC-2–AC-6、修改文件表、红线）与 desktop-archi-agent delta 的 6 条新场景 + 3 条 MODIFIED requirement 场景。接口定义只作条目派生与接口面描述。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/sdk/archi_tool_test.rs`（改） | 冷启动全矩阵（目录缺席 create=true / false / 空模型目录 / 多段无父 / 单段无 file / 建目录失败文案 / 保护闸先于建目录 / 幂等）、`archi_element` `file` / `create` 描述补句断言、既有三通道 / E1–E7 / 保护闸 / 未注入规则集 / 响应面用例零改复跑 |
| `src/archi_knowledge_test.rs`（改） | 冷启动句 needle（句内零目录字面量）、体量四数重冻（预计算 8429 / 8618，以实测为准；门限 9020 / 9209 与派生段 189 B 不动）、既有七段 / 零残留 / 体量锚纪律断言复跑 |
| `src/compose_test.rs`（既有） | `tool_surface` 投影随动行（`archi_element` 两参数 description 与 `mount::lookup` 同源）+ `model_write_lock` 零改动回归行 + 既有 `tool_surface` 五用例复跑 |
| `src/sdk/mount_test.rs`（既有，零 diff） | `archi_element` 参数键面 / `maxLength` / `required` 零变化回归锚行（`file` / `create` 描述文本非该文件断言面） |
| `src/sdk/atomic_test.rs`（既有，零 diff） | `write_atomic` 父目录缺失仍 `Err` / 零建目录 / 壳层委托面一致回归行 |
| `src/sdk/protect/mod_test.rs`（既有，零改动） | `evaluate_target` 判据与拒串 / 写模型工具落点判定回归行 |
| `src/lib_test.rs`（既有） | crate 根导出面锚定（`write_atomic经门面可达` 等）零随动回归行 |
| `src/model_catalog_test.rs` / `src/sdk/model_spec_test.rs` / `src/sdk/log_test.rs` / `src/store_port_test.rs`（既有，零 diff） | 其余 op 契约回归行（`catalog` / `parse_model_spec` / `init_engine_log` / `append_engine_log` / `install_engine_panic_hook` / `session_query`；既有断言零改复跑） |

#### 待测功能

**契约面 · 操作（`AgentRuntime.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `catalog()`: 模型目录读数——纯静态表、零 IO、零参数、零凭据；每次返回新构造对象；只作建议面（运行期取值链与保存期校验都不查目录成员）
- `parse_model_spec()`: 模型名解析纯函数单点——末尾 `[1m]`（ASCII 大小写不敏感、两端空白裁剪）→ 裸名 + 1M 窗长候选；其余方括号形态显式失败；无后缀 → 裸名 + null；空串 / 全空白是合法空模型名；`[1m]` 缺裸名显式失败
- `compose_turn()`: 运行发起解析 + 装配——按 workspace 默认 / 显式实例 / sdk provider 解析引擎与参数，产出可发起一轮的 `ComposedTurn`；缺省或 provider 缺件显式失败（引导管理页）；`Cli` 实例拒收
- `tool_surface()`: 会话可用工具清单（只读投影）——按 provenance 装配注入面后投影挂载定义的名字 / 描述 / 参数原文三项（序 = 挂载清单序）；不读写库与文件；装配失败原样直透；本批 `archi_element` 两参数 description 文本随 `mount.rs` 出线
- `write_atomic()`: 原子写回单点（全仓唯一落盘实现）——同目录临时文件 + rename 覆盖、失败清临时文件；父目录缺失即失败且不代建目录（本批零改动）
- `init_engine_log()`: 初始化引擎日志目录（进程一次、幂等保留首值；目录不预建，首次写入时随文件创建失败而静默）
- `append_engine_log()`: 追加一行引擎日志（未初始化或 IO 失败静默；unix 毫秒前缀）
- `install_engine_panic_hook()`: panic 钩子——panic 信息追加进引擎日志后链式调用既有默认 hook
- `session_query()`: 会话域查询面构造（core 查询契约的 store 实现单点）

**契约面 · 具名类型（`AgentRuntime.schema.json` 的 10 个 `$defs`，按 schema 序）**

- `ComposedTurn`: 组合根装配产物：内核 + 解析好的 runner + store 查询面（续会话校验）+ 快照定型双面
- `CatalogModel`: 模型目录的单模型条目：完整模型原文 + 能力元数据（预填用）+ 模型级 effort 覆盖
- `CatalogProtocol`: 模型目录的单协议段：协议级 effort **建议**值域 + 该协议的常用模型条目
- `ModelCatalog`: 两级模型目录根（`protocols` 非空、每条协议 `models` 非空）：provider 管理页的建议面
- `EngineConfig`: 引擎门面连接配置字段面（协议 + 凭据 + 端点 + 双档模型，连接必需项）
- `ModelSpec`: 模型名解析产物：裸名（实际发给 provider 的 `model`）+ 窗长候选（后缀在场是 1M beta 判定的唯一可考表示）
- `ModelSpecError`: 模型名后缀非法（保存期与启动期共用）：只承载模型名原文与原因——结构上不可能含凭据（错误串的机密边界由类型保证）
- `EngineKind`: 引擎二值（`agent_start` 的 `engine` 参数值域，serde camelCase）：`cli` 为退役态·协议预留（多租户机制保留，CLI 租户实现…
- `KernelWorkerPort`: worker 会话执行器：绑定组合 turn + run 事件出口，实现编排域 `WorkerAgentPort`（一轮会话执行全流程）
- `EngineFacade`: 引擎门面：`runner_for` 是引擎构造唯一 match 点（编排层零引擎分支）

**本次变更的模块内面（`design.md` 公共 API 表 / 修改文件表 / 架构组件 C2–C3 / DD1–DD5 / delta 场景）**

- 模块内面 · `ArchiContext::commit`（私有，`sdk/archi_tool.rs:543–551`）：顺序固定为 保护闸装配检查 → `rules.evaluate_target`（拒即返、零副作用）→ `if let Some(parent) = outcome.write.file.parent() { std::fs::create_dir_all(parent).map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?; }` → `atomic::write_atomic(&outcome.write.file, &outcome.write.content)`；`file` 恒非根路径（`parent()` 恒 `Some`）；`create_dir_all` 幂等（既有目录路径零行为变化）
- 模块内面 · 建目录失败文案（DD2）：「目录创建失败（路径）：错误」，MUST NOT 退到「写入临时文件失败」；建目录只到父目录一级、不越根（`file` 已被 `is_single_model_file_name` 约束为单段名）
- 模块内面 · `mount.rs` `archi_element_definition`（`file` / `create` 描述末尾各补「；模型声明目录不存在时也自动建出（冷启动首个元素）」；其余文字逐字不变：`file` =「新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）」、`create` =「新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false」；两参数类型 / `maxLength` / 其余字段 / 工具 `description` 零改动）
- 模块内面 · `archi-knowledge.md` 冷启动句（DD5）：工具面段「MUST NOT 手拼 TOML。」行之后插入 `**冷启动**：无模型（模型声明目录为空）→ \`archi_element(upsert, 单段 FQN, kind, file, create=true)\` 声明第一个元素（首元素只能单段 FQN + 显式 \`file\`）。`；句内零目录字面量（目录方位只在 `archi_knowledge.rs::build` 的程序追加段）；体量四数重冻（骨架 8237 → 8429 B / 全文 8426 → 8618 B 预计算，以实测为准；门限 9020 / 9209 与派生段 189 B 不动）
- 模块内面 · 零改动锚（AC-4 / AC-2 / AC-5）：`sdk/atomic.rs::write_atomic`（「父目录缺失即 Err」逐字不变）、`sdk/protect/**`（`evaluate_target` 判据与文案）、`model_write_lock`（`**/graph/model/**` glob）、`sdk/mount_test.rs` 零 diff；`sdk/protect` 与壳层 `src/commands/*` 零 diff；`tool_surface` 签名 / 返回形状零变化

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 冷启动端到端：目录缺席 + 单段 FQN + file + create=true ⇒ Ok 且目录建出 | 正向 | bare `TempDir`（无 `.dev-team`）+ `with_protect(root)`（真实 `ProtectRules::load`、无用户规则）；`archi_element { action: "upsert", element: "Backend", kind: "package", file: "01-backend.toml", create: true }` ⇒ `Ok`：`archi_graph_model_dir(root).is_dir()`（目录被建出）且 `01-backend.toml` 落盘；盘上首行 `# 01-backend（1 元素 / 0 关系）` + `[element.Backend]` / `kind = "package"`；响应 `created = true`、`changed` 含 `kind`、`hash` 以 `sha256:` 开头且与 `file_hash` 一致；`warnings` 为数组不阻断（含 `docMissing`；`noPath` 属既有文案）；`counts == { elements: 1, relations: 0 }`、`model == { elements: 1, relations: 0 }` | 新增 |
| 冷启动 create 省略 / false + 目录缺席 ⇒ 仍拒且零落盘 | 异常 | 同 bare 根，`element_write` 省 `create`（另一次 `create: false`）⇒ `Err`：文案含「不存在」并指路 `create = true`（E4 落点层）；`!archi_graph_model_dir(root).exists()`（目录未被建出）；`snapshot(root)` 与调用前逐字节一致（零落盘） | 新增 |
| 冷启动形态约束不变：多段无父 / 单段省略 file | 异常 | bare 根：`{ element: "Backend.Core", kind: "module", file: "01-backend.toml", create: true }` ⇒ `Err` 含「祖先须显式声明」形态（E3 `ParentMissing`）；`{ element: "Backend", kind: "package", create: true }`（省 file）⇒ `Err` 含「单段 FQN」与「必须给出 file」（E4 `TargetInvalid`）；两例 `!archi_graph_model_dir(root).exists()` | 新增 |
| 空模型目录（在但为空）⇒ 照常 Ok | 回归 | bare 根先 `create_dir_all(archi_graph_model_dir(root))`（零 `*.toml`），再以单段 FQN + `file` + `create=true` 调 `archi_element` ⇒ `Ok`、`created = true`、文件落盘；`warnings` 不拦截；空模型目录既有 Ok 半边 + 写面零回归 | 回归 |
| 建目录失败文案点名（不落为写入临时文件失败） | 异常 | 构造确定性失败：在 `archi_graph_model_dir(root)` 位置预置**普通文件**占位（`check_target` 因 `!dir.is_dir()` 放行 `create=true`，`commit` 的 `create_dir_all` 跨平台必失败）→ `element_write` ⇒ `Err`：文案含「目录创建失败（」+ 该路径 + 「）：」，`!contains("写入临时文件失败")`；盘上零临时文件残留；错误串来自 `create_dir_all` | 新增 |
| 保护闸判定先于建目录（拒绝时零副作用） | 异常 | 目录缺席根 + 用户规则 glob 命中 `…/graph/model/**`（复用 `命中用户规则即拒写` 的绝对 glob 配置写法）；`create=true` 调 `archi_element` ⇒ `Err` 为既有族拒串（`%s` / `%t` 已替换、含规则 reason）；`!archi_graph_model_dir(root).exists()`（未建目录）；`evaluate_target` 判据与文案零变化 | 新增 |
| 保护闸后在既有目录写幂等（`create_dir_all` no-op） | 回归 | 既有 `元素写响应三通道齐备且落盘同文本` / `warnings恒在场且幂等零字节变化` / `关系写薄形无计数` 零改复跑：健康根（目录在盘）响应、盘上字节、`hash` 闭环逐字不变；同值重放 `changed = []` ∧ `reordered.moved = 0` ∧ 盘上字节零变化 | 回归 |
| 既有错误面与上限用例零改复跑（E1–E7） | 回归 | `E1值域一次报全` / `E1上限逐字段拒` / `E1类型与跨字段互斥` / `结构诊断前置零落盘` / `写面err即message且第一行自足` / `fileHash到expect到hash闭环` / `旧expect拒且保护闸后置` / `未注入规则集不静默放行` / `成功响应永不触达截断` / `脏入参不panic` 逐字复跑；`commit` 加建目录不改任一错误面 / 三通道 | 回归 |
| `archi_element` 的 `file` / `create` 描述补句（AC-6 / DD4） | 修改 | `mount::lookup(ARCHI_ELEMENT_TOOL)` 的 `parameters.properties.file.description` 末尾含「；模型声明目录不存在时也自动建出（冷启动首个元素）」且前缀逐字保留「新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）」；`create.description` 末尾同句且前缀逐字保留「新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false」；两参数 `type`（`string` / `boolean`）与 `maxLength`（`file` = `WRITE_LIMITS.file`）零变化；工具 `description` 四件事逐字不变；`archi_relation` 定义零变化 | 新增 |
| `archi-knowledge.md` 冷启动句在场且逐字（句内零目录字面量） | 修改 | `skeleton()`（`include_str!("archi-knowledge.md")`）含工具面段冷启动句 needle：「**冷启动**」「无模型（模型声明目录为空）」「`archi_element(upsert, 单段 FQN, kind, file, create=true)`」「声明第一个元素」「首元素只能单段 FQN + 显式 `file`」；句在「MUST NOT 手拼 TOML。」行之后；骨架全文零目录字面量（不含 `archi_graph_model_rel_dir()` 返回值 / 不含 `.dev-team`）；目录方位仍只在 `knowledge()` 派生段（既有 `派生段零改动` 断言复跑） | 修改 |
| 体量锚四数同批重冻（门限与派生段不动） | 修改 | `archi_knowledge_test.rs`：两处精确 `assert_eq!`（骨架 `lf_bytes(trim_end)` / 全文）与两处失败文案、`体量门限文案随动` 的 contains 双数、`体量冻结重冻实测值与门限一致` 两断言按实施实测同批重填（预计算 8429 / 8618；实测 ≠ 预计算按实测）；`full - skeleton == 189` 恒成立；两门限 `9020` / `9209` 逐字不动；超限只压缩同段表述、MUST NOT 删七段任一内容 | 修改 |
| 既有知识语料断言全量复跑（零回归） | 回归 | `七段结构在骨架内可指认` / `语法知识零残留` / `三条不可越界逐条在场` / `五项枚举有机械守卫` / `手改出口是永久内容` / `值域迁到工具面而非丢弃` / `拼装失败降级` / `自检纪律与可见性在知识中可指认` / `体量与目录方位实测` / `知识 config 句两键且 checks 必填` / `判据面事实不进骨架` / `拓扑 / 登记的可读出判据在场` / `判据与相位知识不进骨架` / `工具面按可用面分层（两格例外）` / `知识文本三值且无索引` 等逐字复跑 | 回归 |
| `write_atomic` 语义零变化（AC-2 / AC-4） | 回归 | `sdk/atomic_test.rs` 既有 `父目录不存在err且目标未创建` / `无父目录目标err文案可辨` / `结构锚唯一落盘点与零建目录` / `签名与壳层委托面一致` 零改复跑：`write_atomic` 父目录缺失仍 `Err`、目标未创建、零残留；源码锚：`sdk/archi_tool.rs` 的 `create_dir_all` 恰 1 处、位于 `evaluate_target` 之后 `write_atomic` 之前 | 回归 |
| 保护闸 / 写权锁零变化（AC-4） | 回归 | `sdk/protect/mod_test.rs` 既有 `evaluate_target` 落点判定断言与 `compose_test.rs` 既有 `model_write_lock` 无锁格 / 挂锁格断言零改复跑；`sdk/protect/**` 与 `sdk/mount_test.rs` 零 diff（源码自证无改动面） | 回归 |
| `mount_test.rs` 定义面回归锚（零 diff） | 回归 | 既有 `archi_element` 参数面逐名 / `file` `maxLength` / `required: ["action", "element"]` / 十九项名字登记断言零改复跑（`file` / `create` 描述文本非该文件断言面，改描述不红） | 回归 |
| crate 根导出面零随动（`lib_test.rs`） | 回归 | 既有 `crate根导出面锚定_组合根与查询面与既有门面re_export可达` / `write_atomic经门面可达` / `sdk模块保持私有` 复跑；`src/lib.rs` 零新增 `pub` 导出；`commit` 为私有方法（无新公开 API） | 回归 |
| `tool_surface` 投影随动（`compose_test.rs`） | 回归 | `crate::tool_surface(&provenance, "")` 的 `archi_element` 条目 `parameters.properties.file.description` / `.create.description` 含补句（与 `mount::lookup` 定义逐字同源）；既有 `tool_surface_explore单源正路径十项三字段与挂载定义逐字节相等` / `tool_surface_四臂与兜底同源_名字序等于registry过滤序` / `tool_surface_change畸形source_ref五形态兜底零archi零finish` / `tool_surface_装配err直透不静默回退空面` / `tool_surface_实现体单源两调零第二份清单` 零改复跑 | 回归 |
| `catalog()` | 回归 | 纯静态表、零 IO、零参数、零凭据；每次返回新构造对象（不引共享缓存单例）；只作建议面，运行期取值链与保存期校验都不查目录成员（既有 `model_catalog_test.rs` / `compose_test.rs` 断言复跑） | 回归 |
| `parse_model_spec()` | 回归 | 末尾 `[1m]`（ASCII 大小写不敏感、两端空白裁剪）→ 裸名 + 1M 窗长候选；其余方括号形态（非末尾 / 非 1m / 内空白）显式失败；无后缀 → 裸名 + null；空串 / 全空白合法空模型名；`[1m]` 缺裸名显式失败（既有 `sdk/model_spec_test.rs` 断言复跑） | 回归 |
| `compose_turn()` | 回归 | 按 workspace 默认 / 显式实例 / sdk provider 解析引擎与参数，产出 `ComposedTurn`；缺省或 provider 缺件显式失败（引导管理页）；`Cli` 实例拒收（既有 `compose_test.rs` 断言复跑） | 回归 |
| `tool_surface()` | 回归 | 只读投影：按 provenance 装配注入面后投影挂载定义的名字 / 描述 / 参数原文三项（序 = 挂载清单序）；不读写库与文件；装配失败原样直透；本批 `archi_element` 两参数 description 文本随 `mount.rs` 投影出线（与 `mount::lookup` 定义逐字节相等） | 回归 |
| `write_atomic()` | 回归 | 原子写回单点（同目录临时文件 + rename 覆盖、失败清临时文件）；父目录缺失即 `Err` 且不代建目录——本批零改动（既有 `sdk/atomic_test.rs` 断言复跑） | 回归 |
| `init_engine_log()` | 回归 | 初始化引擎日志目录（进程一次、幂等保留首值；目录不预建，首次写入时随文件创建失败而静默）（既有 `sdk/log_test.rs` 断言复跑） | 回归 |
| `append_engine_log()` | 回归 | 追加一行引擎日志（未初始化或 IO 失败静默；unix 毫秒前缀）（既有 `sdk/log_test.rs` 断言复跑） | 回归 |
| `install_engine_panic_hook()` | 回归 | panic 信息追加进引擎日志后链式调用既有默认 hook（既有 `sdk/log_test.rs` 断言复跑） | 回归 |
| `session_query()` | 回归 | 会话域查询面构造（core 查询契约的 store 实现单点；查询命令直查与内核组合根装配共用底座）（既有 `store_port_test.rs` / `compose_test.rs` 断言复跑） | 回归 |
| `ComposedTurn` | 回归 | 接口面描述所述行为复跑：组合根装配产物：内核 + 解析好的 runner + store 查询面（续会话校验）+ 快照定型双面（既有断言复跑） | 回归 |
| `CatalogModel` | 回归 | 接口面描述所述行为复跑：模型目录的单模型条目：完整模型原文 + 能力元数据（预填用）+ 模型级 effort 覆盖（既有断言复跑） | 回归 |
| `CatalogProtocol` | 回归 | 接口面描述所述行为复跑：模型目录的单协议段：协议级 effort **建议**值域 + 该协议的常用模型条目（既有断言复跑） | 回归 |
| `ModelCatalog` | 回归 | 接口面描述所述行为复跑：两级模型目录根（`protocols` 非空、每条协议 `models` 非空）：provider 管理页的建议面（既有断言复跑） | 回归 |
| `EngineConfig` | 回归 | 接口面描述所述行为复跑：引擎门面连接配置字段面（协议 + 凭据 + 端点 + 双档模型，连接必需项）（既有断言复跑） | 回归 |
| `ModelSpec` | 回归 | 接口面描述所述行为复跑：模型名解析产物：裸名（实际发给 provider 的 `model`）+ 窗长候选（后缀在场是 1M beta 判定的唯…（既有断言复跑） | 回归 |
| `ModelSpecError` | 回归 | 接口面描述所述行为复跑：模型名后缀非法（保存期与启动期共用）：只承载模型名原文与原因——结构上不可能含凭据（错误串的机密边界由类型保证）（既有断言复跑） | 回归 |
| `EngineKind` | 回归 | 接口面描述所述行为复跑：引擎二值（`agent_start` 的 `engine` 参数值域，serde camelCase）：`cli` 为退…（既有断言复跑） | 回归 |
| `KernelWorkerPort` | 回归 | 接口面描述所述行为复跑：worker 会话执行器：绑定组合 turn + run 事件出口，实现编排域 `WorkerAgentPort`（一轮…（既有断言复跑） | 回归 |
| `EngineFacade` | 回归 | 接口面描述所述行为复跑：引擎门面：`runner_for` 是引擎构造唯一 match 点（编排层零引擎分支）（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock · 真实 `TempDir` + 真实 `ProtectRules::load(Some(root))` | `with_protect(root)` 既有夹具；真实 `ArchiContext::execute(ARCHI_ELEMENT_TOOL, …)` 经真实 `plan_element_upsert` → `ProtectRules::evaluate_target` → `create_dir_all` → `write_atomic` 链路；不替身 fs / protect 规则——「目录建出 / 零落盘 / 拒写零副作用」全依赖真实盘面与真实规则 | 冷启动矩阵 / 保护闸先于建目录 / 建目录失败文案行 |
| 无 mock · 确定性失败构造（同名普通文件占位） | `create_dir_all` 失败用「模型声明目录路径被普通文件占位」构造（跨平台确定，不依赖 chmod / 只读挂载）；断言文案与零残留即可辨成因 | 建目录失败文案行 |
| 无 mock · 源码自证（真实读盘 / `include_str!`） | `sdk/archi_tool.rs`（`create_dir_all` 位置与唯一性）、`sdk/mount.rs`（经 `mount::lookup` 真调）、`archi-knowledge.md`（`include_str!` 真读）；不替身文本 | 保护闸序 / 描述补句 / 知识冷启动句 / 体量锚行 |
| 无 mock · 真实用户配置文件 | `ProtectRules::load(Some(root))` 读真实临时根 `config` 写入的用户 glob（绝对 glob 形态，既有 `命中用户规则即拒写` 先例）；不替身规则集 | 保护闸行 / 未注入规则集行（回归） |
| 无 mock · 零网络 / 零子进程 / 零随机 / 零时钟 | 唯一外部状态是 `TempDir` 与进程内文件系统；`init_engine_log` 等进程一次状态由既有用例覆盖，本批不新增 | 全部用例 |

---

### Backend.Core.Workflow -> packages/desktop/src-tauri/crates/core/workflow/src/lib_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/queries/mod_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/artifacts/registry_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_next_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/model/checklist_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_log_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/queries/detail_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/run_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`prompts/*.md` / `write/phase_table.rs` / 其余 `write/*.rs` 均为模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（2 份均既有：`lib_test.rs` 为入口同级回归锚；`write/phase_table_test.rs` 同批随动，承载全部 prompt 断言）。

**测试面**：`Workflow.schema.json` 在盘、可解析且非空（**9 op / 76 具名类型** = 85 条；`properties` 61 键 = 9 op + 52 类型导出 `$ref`；`$defs` 76 项 = 56 object + 11 enum + 3 备注 enum + 4 备注 + 2 无 required object）= **有效契约**，本批零 diff。契约与 `design.md` 一致性核对：「公共函数 / API」1 行 `phase_table` ↔ op `phase_table` 在盘（签名与返回形状零变化，`PhaseAgentSpec.prompt` 文本随 prompts 改）；「类型定义」零新增 / 零修改 ⇒ 一致。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 76 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 76 = 85 条）**，每条在 `#### 用例` 至少一行；本批 prompt 文本 / 断言随动面另列条目。**用例条件**取 `design.md`（C4、C5、DD6、AC-7–AC-10、修改文件表、红线）与 desktop-phase-prompts delta 的 ADDED「范围单形态（legacy 文件模式退役）」及 4 条 MODIFIED requirement 场景。接口定义只作条目派生与接口面描述。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/write/phase_table_test.rs`（改） | 本批全部 prompt 断言随动（三串零命中、9 份逐句改、判据句删空、无归属候选新模块、R2 / R11、needle 处置约 15 处、5 份零 diff 锚、`repeated` 数组不动）+ 既有 14 份清单 / 工具引用 / 角色结构断言复跑 |
| `src/lib_test.rs`（既有） | 既有 `workflow入口出口面与挂载行逐字不动` / `八份提示词经公开入口工具行逐格一致` / `提示词面旧名与占位符零命中` / `六份零涉及提示词经入口零archi字样` / `workflow入口装配确定性与none面` 零改复跑（`phase_table` 签名与 `include_str!` 装配式零变化） |
| `src/queries/mod_test.rs` / `src/artifacts/registry_test.rs` / `src/write/phase_next_test.rs` / `src/model/checklist_test.rs` / `src/write/phase_log_test.rs` / `src/queries/detail_test.rs` / `src/write/run_test.rs`（既有，零 diff） | 其余 op 契约回归行（`backtrack_window_section` / `checklist_entries` / `derive_verdict` / `iso_from_millis` / `locate_change` / `read_artifact` / `run_finish` / `run_start`；既有断言零改复跑） |

#### 待测功能

**契约面 · 操作（`Workflow.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `backtrack_window_section()`: 回溯重做窗口段的文案与渲染单点——空集返回空串；非空时以说明段起首 + 逐条定界的原因原文，前导换行归段内、尾随零换行；只取 `reason` 一个字段（标签行零属性、零相位 id，原因原文不截断 / 不压平 / 不 trim）
- `checklist_entries()`: 从 prompt 文本解析静态清单 `(id, 检查项)` 二元组（出现序去重）
- `derive_verdict()`: verdict 推导全局单点——checklist 全 pass → pass，否则 fail（空 checklist → pass）；落账路径与编排侧校验器共用同一实现
- `iso_from_millis()`: 时间戳出线转换单点——UTC unix 毫秒 → ISO 8601 串（Rfc3339；格式失败降级空串）
- `locate_change()`: 按名称定位 change 目录——先探 worktree 树、再探进行中树，命中即返回目录与来源；名字不是合法单分量名即空
- `phase_table()`: 按工作流类型取相位表——`requirement` 10 相位 / `test-only` 7 相位；其余（含空白 / 未知类型）→ 空（不退化）；本批 `PhaseAgentSpec.prompt` 文本随 9 份 prompt 变化，签名与装配式零变化
- `read_artifact()`: 按 kind 定位插件、按 source 重建候选后解析出单个信封；`kind` / `source` 先过显式格式与包含性校验（source 相对路径限制在 change 目录内、canonical 兜底防符号链接逃逸）；任一校验不过 → 空
- `run_finish()`: run 收口落库（按 change id 寻址）——校验（change 建档在案 + status 为终态三值且非 interrupted）后经状态缝单事务落（终态 + 节点整包 + 边整包 + active phase 清位）；`interrupted` 显式拒绝
- `run_start()`: run 发起落库（按 change id 寻址）——校验（run_id 非空 + change 建档在案）后经状态缝落 running 行；run_id 空白与 change 未建档显式拒绝

**契约面 · 具名类型（`Workflow.schema.json` 的 76 个 `$defs`，按 schema 序）**

- `ActivePhase`: 运行中 phase 状态（线面）
- `ActivePhaseState`: 运行中 phase 状态（中性快照）
- `AgentRole`: agent 步角色（`StepNode::role()` 派生；线格式 snake_case 词与 `WorkerRole` 同词面——归档步两会话的 source_r…
- `ArchiveGroup`: archive 月份分组；`month` 为 `None` 即"未知时间"组，固定排组序列尾
- `ArtifactDescriptor`: 产物寻址清单项：`source` 为 change 内相对 POSIX 路径； `phase` 为**清单归属**（清单声明的相位）——前端按本归属挂列，MUST NO…
- `ArtifactEnvelope`: 中间产物信封：所有产物以统一形状经 IPC 传递
- `ArtifactInput`: matcher / parser 的入参
- `ArtifactPlugin`: 一类产物的自包含插件：matcher 判定命中，parser 产出信封
- `ArtifactSpec`: 产物清单项（相对路径 → phase 归属的权威来源；产物发现按本清单枚举）
- `AttemptRecord`: 单次尝试记录：backtrack 目标与原因随条目可查；会话槽位（executor / evaluator / decision）自 PhaseRecord 三槽位列直…
- `BacktrackCommand`: 回跳写命令（`backtrack` 持久化载荷）：白名单 / 双端表位 / reason 长度 校验全在写面前置；stale 闭包由 core 计算随行（store 只…
- `ChangeDetail`: change 详情聚合
- `ChangeList`: change 列表：active 全量 + archive 按月分组
- `ChangeLocation`: change 目录在 workspace 中的定位结果
- `ChangeRunEdgeRecord`: run 执行图边行线面（四 kind 封闭集直出；端点 = 节点身份串）
- `ChangeRunEntry`: 单次 run 执行图条目（全史不截；在飞 run 的 start 行已在库——status= running、nodes / edges 恒空，run 清单面运行中可见…
- `ChangeRunNodeRecord`: run 执行图节点行线面（二十一值全词汇封闭集直出，词汇 = `state::RunStepKind` 单点；稳定身份键 `(phase, attempt, step,…
- `ChangeSource`: change 来源：进行中 / 已归档（自 db status 派生）
- `ChangeStateRecord`: change 建档中性快照（`ChangeRecord` 的 port 流量像）
- `ChangeStateStore`: 落库 port 缝（读半边 + 写半边）：core/workflow 对 change 状态载体的唯一 依赖面
- `ChangeStatus`: change 状态二值（线格式小写词；queries DTO 直接复用本类型）
- `ChangeSummary`: 列表条目摘要
- `ChecklistEntry`: 静态清单表一行：ID 与第二列「检查项」权威正文
- `ChecklistItem`: checklist 检查项
- `ExploreDoc`: 单篇 explore 笔记内容（纯文本 DTO，命令层直出，不套 change 域产物信封）
- `ExploreScanEntry`: 导入扫描条目：stem 名称 + 可得的修改时间
- `MarkdownDocPlugin`: `markdown-doc` 产物插件（KIND = `markdown-doc`，VERSION = 1）：把 markdown 文本包成统一信封
- `OnFail`: 步失败语义（`StepDefinition.on_fail`）：三变体 + 缺省 `None`（= 按步失败 收场，沿 `StepDefinition.on_fail`…
- `PhaseEntry`: 一站流水线：该 phase 的全部 attempt 序列
- `PhaseLogCommand`: 落账写命令（`phase_log` 持久化载荷）：verdict / report 长度 / 表位 / active_phase 匹配校验全在写面前置，本命令只携通过校…
- `PhaseStartState`: 开相产出（attempt 写事务内推导）
- `PhaseStateRecord`: 相位评估条目中性快照（`PhaseRecord` 行 + checklist 子行内联重组的 port 流量像；checklist 已按打包键序 = evaluator…
- `RunEdgeEntry`: run 边整包条目（finish 载荷内联）：端点恒为节点身份串
- `RunEdgeKind`: run 执行图边词汇封闭集（四值，线格式小写词）：`forward` 计划序推进 / `feedback` gate 失败回同 phase agent 步（phase…
- `RunEdgeStateRecord`: run 执行图边史行中性快照（`RunEdgeRecord` 的 port 流量像）：`edge_kind` 四值 封闭集，`from_node_key` / `to_…
- `RunFinishCommand`: run 收口写命令（终态更新 + 节点整包 + 边整包 + active_phase 清位单事务载 荷）
- `RunNodeEntry`: run 节点整包条目（finish 载荷内联；词汇 = [`RunStepKind`] 二十二值全词汇，零 过滤）
- `RunNodeStateRecord`: run 执行图节点史行中性快照（`RunNodeRecord` 的 port 流量像；图史面，与 `StepRecord` 审计职责分立）
- `RunStartCommand`: run 发起写命令（walker 起点第一写载荷）
- `RunStateRecord`: run 运行史主行中性快照（`RunRecord` 的 port 流量像）
- `RunStatus`: run 状态五值（线格式小写词；queries DTO 直接复用本类型）
- `RunStepKind`: run 步词汇封闭集（**二十三值全词汇**，线格式 snake_case 词）：agent 阶段 （executor / evaluator / decision）、…
- `RunStepStatus`: run 步状态四值（线格式 camelCase 词）
- `StepCommand`: 步骤审计写命令（`StepCommand`）：编排八臂命令包络逐条落行
- `StepDefinition`: 计划步定义（相位内有序序列项；全静态 const 表内联）
- `StepGroup`: 计划步分组四分类（`StepNode::group()` 派生；walker 按本值分派 exec / agent / git / gate 步执行，MUST NOT…
- `StepKind`: 相位机步骤种类封闭集（九臂命令包络；线格式 snake_case 词）
- `StepNode`: 计划步节点全词汇（22 值封闭集，线格式 snake_case 词）：agent 阶段三角色、 脚本阶段四检查步（static-check / test-executi…
- `StepStateRecord`: 步骤审计行中性快照（`StepRecord` 的 port 流量像；审计 only，不做 run 恢复 依据）
- `StoreFault`: port 错误面（`StoreFault`）：读 / 写半边统一错误收敛；命令层以 `.to_string()` 呈现，`Display` 恒带语境前缀
- `TasksProgressPlugin`: `tasks-progress` 产物插件（KIND = `tasks-progress`，VERSION = 1）：把任务清单进度包成统一信封
- `Verdict`: 评估 verdict
- `ArchiveOutcome`: 归档产出（IPC DTO）
- `ArchiveStageOutcome`: 归档忽略面搬运产出（进程内，不出线）：`copied` = 是否发生复制，`detail` = 步 detail 摘要（跳过因 / 复制结果）
- `BacktrackInput`: 回溯输入（allowed 随行走带——`phase_next` 缓存白名单，写面二次校验兜底）
- `BacktrackOption`: 回溯白名单项：相位 id + 表内自描述的特性文案 + 该相位声明产物清单（决策 agent 判断回溯目标的上下文；描述与产物各只有一个来源，调用方零第二份文案 / 清…
- `BacktrackOutcome`: 回溯产出
- `BacktrackWindowEntry`: 一次未闭环回溯 = 一个窗口
- `CreateOutcome`: 创建产出（IPC DTO）：本次铸出的 change id（身份锚）、名称、创建日期、worktree 绝对路径（执行锚）与警告清单（脏仓 / bootstrap 注记…
- `DecisionLogOutcome`: 挂账产出
- `DeleteOutcome`: 删除产出（IPC DTO）
- `InstallRun`: 依赖引导安装产出：退出态 + 输出尾部摘要（≤300 字，vcs 铸出）
- `LastResult`: 最近一次落账结果（路由 / 决策输入取此处）
- `PhaseLogInput`: 落账输入（checklist 用领域类型）
- `PhaseLogOutcome`: 落账产出
- `PhaseNextError`: 路由错误封闭集：verdict fail（未决）与重试上限标注是决策 agent 的两个唤起触发点（其余失败路径一律错误串走显式失败）
- `PhaseNextOutcome`: 路由产出（executor / evaluator prompt 已组装；白名单与 next 相位计划步序列 / 产物清单随行下发）
- `PhaseStartOutcome`: 开启阶段产出
- `PhaseAgentSpec`: 单相位角色会话规格：编译期提示词主体 + 模型档位
- `PhaseDefinition`: 单相位定义（相位表静态项）：计划图节点（有序 step 序列 + 产物清单）、角色规格与直接前置依赖的单源载体
- `PromoteOutcome`: promote 产出（IPC DTO）：本次铸出的 change 身份锚、change 名（= explore name，promote 免转换语义的显式呈现）与 cr…
- `RepoProbe`: git 探测产出：基线（主仓 HEAD）+ 脏仓判定
- `ResolvedPhaseSpec`: 已组装的角色会话规格：静态角色知识主体（`{{change}}` 已渲染）+ 失败反馈段 / 回溯重做窗口段；跨 crate 消费方只消费本类型
- `SessionAnchors`: 进程内会话锚点：(change_id, run_id) → 首见时相位记录行数基线
- `WorktreePlacement`: 落位 / 执行根派生产出：落位与「workspace root 在仓库内的位置」两值一次给出（落位恒与 workspace 位置无关，`rel` 只参与执行根派生与准入…
- `WorktreePort`: git 工作面 port：落位派生 / HEAD 在案判据 / 仓库探测 / 分支在案 / worktree 建域与补偿移除 / 分支补偿删除 / 依赖引导安装执行体

**本次变更的模块内面（`design.md` 修改文件表 / 架构组件 C4–C5 / DD6 / delta 场景）**

- 模块内面 · 9 份 prompt 去 legacy（整链）：`proposal-planner` / `proposal-evaluator` / `dev-design-planner` / `dev-design-evaluator` / `code-analyze-planner` / `code-analyze-evaluator` / `test-design-planner` / `test-design-evaluator` / `code-review-evaluator` 逐句改法见 C4 表；`implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` / `acceptance-evaluator` 5 份零改动
- 模块内面 · 模式概念一起删（D3）：`proposal-planner` 标题去「模块模式」（「架构盘点（先于「变更范围」执行）」）；「模块模式下，」前缀四条去掉；`### 涉及模块` 升为固定章节（去「二选一」与「模块模式（有架构资产）」标签）；`proposal-evaluator` R2 改单形态、R11 收敛；`code-review-evaluator` C8 / C9 收成单权威（`design.md` 变更清单 / 「禁止修改文件」）
- 模块内面 · 判据句直接删（D4）：`proposal-planner` 的「先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则」整句删；不做「对齐 coverage」的过渡改写；`archi_resolve` 响应结构不动
- 模块内面 · 无归属锚点改候选新模块：显式标为新增并给 `kind` 与预期 `path`（嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；模型已有元素时新文件 / 新目录先判覆盖、落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；只有未定拓扑才写入「风险」
- 模块内面 · `coverage` 引用纪律对齐：`coverage` 从「MUST NOT 复述工具响应字段」禁用表移出（`coverage` / `gaps` 是全局视角句指定读数）；`phase_table_test.rs` 的 `repeated` 数组本就不含 `coverage`（零改动）
- 模块内面 · 残留校验口径（AC-10）：三串精确匹配（`legacy 文件模式` / `### 实现文件`（prompts） / `无架构资产`（workflow）），勿泛搜 `legacy`（legacy change 记录语义不算残留）；`### 实现文件` 串与 C4 保留句冲突见 `## 不可测试项 3`
- 模块内面 · `phase_table_test.rs` needle 随动（C5）：`:5346` 换 `"架构盘点（"` / `:5347` 删 / `:5356` 换两 needle（「无归属锚点视为候选新模块」+「未定拓扑才写入「风险」」）/ `:5357` 不动 / `:6428` 注释去「模式判定与」/ `提案规划者契约资产清单责任` 与 `提案规划者范围双模式与测试文件归属` 改单形态 / 其余 legacy 句断言随句删改 / 非 legacy 语义的「实现文件」字样保留
- 模块内面 · 零改动锚（AC-7 / AC-11）：`phase_table.rs` 的 14 条 `include_str!` 字面路径与角色表逐字不变；`Workflow.schema.json` / `Workflow.md` 零 diff；其余 8 op（`checklist_entries` / `derive_verdict` / `locate_change` / `read_artifact` / `run_finish` / `run_start` / `backtrack_window_section` / `iso_from_millis`）零变化；`WORKFLOW` 零新元素零新边

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 9 份 md 零 legacy 分支（三串零命中，AC-7 / AC-10） | 异常 | 遍历 9 份 `prompt_text(name)`（proposal-planner / proposal-evaluator / dev-design-planner / dev-design-evaluator / code-analyze-planner / code-analyze-evaluator / test-design-planner / test-design-evaluator / code-review-evaluator）：`legacy 文件模式` 与 `无架构资产` 零命中；`legacy` 一词在 5 份零改动 md 零命中；`### 实现文件` 的零命中与 C4 保留句冲突登记 `## 不可测试项 3` —— 本行按「禁写句在场（C4 / 场景 proposal 范围单形态）」与「`### 实现文件` 不作 section 标题形态出现」分列断言，裁决后不得静默择一 | 修改 |
| 9 份 md 语义随句删 / 改（逐份） | 修改 | `proposal-planner`：标题 needle「架构盘点（先于「变更范围」执行）」在场、`架构盘点（模块模式` 零命中；`「变更范围」按下述形态写` 在场，`二选一` / `MUST NOT 混写` / `模块模式（有架构资产）` 零命中；`### 涉及模块` / `禁止修改模块` / `不在本相位列测试文件（测试由 test-design 章节定义）` 在场；`模块模式下，` 全文件零命中；`待补登记` + `MUST NOT 手拼路径` 在场；`dev-design-planner` / `code-analyze-planner`：legacy bullet 零命中、「覆盖 proposal 的 `### 涉及模块` 与 AC。」在场、L49 句尾无「无架构资产」；`dev-design-evaluator` D10：`模块模式（proposal 有 \`### 涉及模块\`）` 前缀与 `legacy 文件模式` 整句零命中、`两种模式下` 零命中、D10 其余判据逐字保留；`code-analyze-evaluator` CA2 / CA9：`legacy 文件模式` 与 `（legacy 为 proposal 覆盖范围）` 零命中、其余判据逐字保留；`test-design-planner` L5 / L10 / L42：legacy 文件模式读法零命中、`以 proposal 的 \`### 涉及模块\` 为上限` 与 `契约资产核对：读 \`design.md\` 变更清单中的架构契约资产` 在场；`test-design-evaluator` L12 / L19 / T6 / T11：legacy 读法零命中、`in_scope = proposal \`### 涉及模块\` + AC。` 在场；`code-review-evaluator` L8 / L14 / L19 / C8 / C9：`legacy 文件模式的范围权威` / `legacy 模式` / `legacy：` 零命中，C8 只对 `design.md` 变更清单、C9 只对 `design.md`「禁止修改文件」 | 修改 |
| `proposal-planner` 判据句删空且不对齐 coverage（D4 / 场景） | 修改 | 零命中：`先判模式`、`` `archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy ``、`model.elements` + `withPath` 判据串、`模式判定读`；`withPath` 在 proposal-planner 全文零命中（旧判据句整句删空、无过渡改写）；全局视角句 needle（`coverage` / `gaps` 事实 + `archi_resolve` 切片 + `MUST NOT 全量读取或逐元素取详情`）逐字不动（原 :5357） | 修改 |
| `proposal-planner` 无归属锚点改候选新模块（场景「无归属锚点是候选新模块」） | 修改 | needle 在场：「无归属锚点视为候选新模块」+「未定拓扑才写入「风险」」；新句在场：「显式标为新增」+「`kind`」+「预期 `path`」+「嵌套新增另给父元素 FQN」/「顶层新增无父」+「模型为空时全部锚点都是候选新模块」+「模型已有元素时」+「落在既有模块 `path` 内即沿用」+「MUST NOT 为其新建元素」；旧句零命中：「无归属锚点、未定拓扑写入「风险」」；`coverage.unowned` / `gaps.unowned` 在新句内保留 | 修改 |
| `proposal-evaluator` R2 改判与 R11 收敛 | 修改 | R2 行含：`变更范围单形态`、`必须含 \`### 涉及模块\``、`可含 \`### 禁止修改模块\``、`不得含`、`### 测试文件`、`### 不要修改`、`混写即 fail`（其中 `### 实现文件` 字面量与 AC-10 grep 冲突见 `## 不可测试项 3`）；R11 尾句 `` `### 涉及模块` 与 spec 的 scenarios 无矛盾 `` 在场，`模块模式的` / `legacy 的文件范围` 零命中 | 修改 |
| 5 份零改动 prompt 零 diff（AC-7） | 回归 | `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` / `acceptance-evaluator` 五份 `prompt_text` 既有断言复跑：零 legacy 字样、既有全部 needle 逐字在场、五份零 diff | 回归 |
| 三串精确残留校验（AC-10，范围 `crates/core/workflow/src/prompts` + workflow crate） | 修改 | 遍历 `prompts/*.md` 14 份：`legacy 文件模式` 零命中、`无架构资产` 零命中；`### 实现文件` 按裁决后文本重下断言（与 C4 冲突见 `## 不可测试项 3`，不得静默择一）；不泛搜 `legacy`（legacy change 记录语义在 `Workflow.schema.json` / `store` / `orchestration` 不在 prompts、零改动）；`phase_table_test.rs` 内旧 legacy needle 零残留 | 修改 |
| `phase_table_test.rs` needle 处置（AC-9 / C5） | 修改 | `:5346` 换 `"架构盘点（"`（`架构盘点（模块模式` 零命中）；`:5347` 旧 needle（`` `archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy ``）断言删；`:5356` 换两 needle 定格「无归属锚点视为候选新模块」+「未定拓扑才写入「风险」」；`:5357` 全局视角 needle 不动；`:6428` 注释去「模式判定与」（改「它是 `proposal-planner` 全局视角的**设计指定读数**」）；`提案规划者契约资产清单责任` 删 legacy 定位臂与「实现文件」资产义、改单形态 needle（`### 涉及模块` / `禁止修改模块` / `不在本相位列`）；`提案规划者范围双模式与测试文件归属` 改单形态 needle 集（`### 涉及模块` / `禁止修改模块` / `不在本相位列测试文件`；用例名与语义按单形态重定）；`提案规划者架构盘点与三面表` 随句换 needle；其余 legacy 族断言（约 :5270 / :5275 / :5277 / :5278 / :5281–5282 / :5320 / :5329）随句删 / 改；非 legacy 语义的「实现文件」字样断言（:5011 / :5019 / :5330 / :5561 / :5568 / :5641 / :5649 / :5832 / :5847 / :6350）按语义分半保留 / 改 | 修改 |
| `coverage` 移出禁用表而 `repeated` 数组不动 | 回归 | `八份命中md引用纪律零字段复述` 的 `repeated` 数组逐字为 `["modelFile", "modelLine", "contractPath", "schemaPath", "generatedPath", "fileHash", "region", "frontier"]`（零改动、不含 `coverage`）；`proposal-planner` 全局视角句的 `coverage` / `gaps` 在场而不被误判；`:6428` 注释去「模式判定与」后仍说明 `coverage` 是设计指定读数 | 回归 |
| 引用纪律与字段复述零命中（回归） | 回归 | 既有 `八份命中md引用纪律零字段复述` 全量复跑：8 份命中 md 零 `modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `fileHash` / `region` / `frontier`、零 schema 字面词（`$defs` / `x-function` / `$ref`）、零装配占位符（`__MCP:*` 等） | 回归 |
| 14 份角色 md 清单与结构（回归） | 回归 | 既有 `清单齐全与确定性相位无角色文件` / 每个 evaluator 含 `## Check List` 表 / executor 阶段要求断言复跑：恰 14 份、6 executor + 8 evaluator、无 code-review / acceptance executor、无 test-execution | 回归 |
| archi 工具引用纪律随动（回归） | 回归 | 既有 `只引桌面七工具与矩阵命中的 archi 工具` / `archi 工具只给工具名与用途` / `提案规划者零 archi_contract 与 archi_trace` 等断言复跑：9 份改后 md 的 archi 工具矩阵与零字段复述零改；`test-design-planner` 仍不含 `$defs` / `x-function` / `$ref` | 回归 |
| `phase_table` 装配式与相位表结构零变化（公开 API 面） | 回归 | `phase_table("requirement")` 10 相位 / `phase_table("test-only")` 7 相位 / 未知与空白 ⇒ `None`（既有断言复跑）；`PhaseAgentSpec.prompt` 为静态非空文本、14 条 `include_str!` 字面路径与角色表逐字不变；`PhaseDefinition` / `PhaseAgentSpec` 形状零变化（`$defs` 零 diff）；其余 8 op 签名与行为零变化（既有断言复跑） | 回归 |
| `lib_test.rs` 入口面回归锚 | 回归 | 既有 `workflow入口出口面与挂载行逐字不动` / `八份提示词经公开入口工具行逐格一致` / `提示词面旧名与占位符零命中` / `六份零涉及提示词经入口零archi字样` / `workflow入口装配确定性与none面` 零改复跑（9 份改后文本经 `phase_table` 公开入口透出的断言由 `phase_table_test.rs` 覆盖） | 回归 |
| `backtrack_window_section()` | 回归 | 空集返回空串；非空时说明段起首 + 逐条定界的原因原文（前导换行归段内、尾随零换行）；只取 `reason`（标签行零属性、零相位 id，原因原文不截断 / 不压平 / 不 trim）（既有 `write/phase_next_test.rs` 断言复跑） | 回归 |
| `checklist_entries()` | 回归 | 从 prompt 文本解析静态清单 `(id, 检查项)` 二元组（出现序去重）；`archi` 相关 md 解析结果与既有断言复跑（既有 `model/checklist_test.rs` 断言复跑） | 回归 |
| `derive_verdict()` | 回归 | checklist 全 pass → pass，否则 fail；空 checklist → pass（`every` 语义）；落账路径与编排侧校验器共用同一实现（既有 `model/checklist_test.rs` / `write/phase_log_test.rs` 断言复跑） | 回归 |
| `iso_from_millis()` | 回归 | UTC unix 毫秒 → ISO 8601（Rfc3339）；格式失败降级空串（既有 `queries/detail_test.rs` 断言复跑） | 回归 |
| `locate_change()` | 回归 | 先探 worktree 树、再探进行中树，命中即返回目录与来源；名字不是合法单分量名即空（既有 `queries/mod_test.rs` 断言复跑） | 回归 |
| `phase_table()` | 回归 | `requirement` 10 相位 / `test-only` 7 相位 / 其余 `None`（不退化）；本批返回文本内容变化（9 份 prompt 透出）；签名 `pub fn phase_table(workflow_type: &str) -> Option<&'static [PhaseDefinition]>` 与 `include_str!` 装配式 / 14 条字面路径 / 角色表逐字不变；`PhaseAgentSpec.prompt` 文本随 prompts 改（既有断言复跑 + 随动） | 回归 |
| `read_artifact()` | 回归 | `kind` 定位插件、`source` 重建候选后解析单个信封；`kind` / `source` 格式与包含性校验（相对路径限制在 change 目录内、canonical 兜底防符号链接逃逸）；任一校验不过 → 空（既有 `artifacts/registry_test.rs` 断言复跑） | 回归 |
| `run_finish()` | 回归 | change 建档在案 + status 终态三值且非 interrupted 才落；终态 + 节点整包 + 边整包 + active phase 清位单事务；`interrupted` 显式拒绝（既有 `write/run_test.rs` 断言复跑） | 回归 |
| `run_start()` | 回归 | run_id 非空 + change 建档在案才落 running 行；run_id 空白与 change 未建档显式拒绝（既有 `write/run_test.rs` 断言复跑） | 回归 |
| `ActivePhase` | 回归 | 接口面描述所述行为复跑：运行中 phase 状态（线面）（既有断言复跑） | 回归 |
| `ActivePhaseState` | 回归 | 接口面描述所述行为复跑：运行中 phase 状态（中性快照）（既有断言复跑） | 回归 |
| `AgentRole` | 回归 | 接口面描述所述行为复跑：agent 步角色（`StepNode::role()` 派生；线格式 snake_case 词与 `WorkerRol…（既有断言复跑） | 回归 |
| `ArchiveGroup` | 回归 | 接口面描述所述行为复跑：archive 月份分组；`month` 为 `None` 即"未知时间"组，固定排组序列尾（既有断言复跑） | 回归 |
| `ArtifactDescriptor` | 回归 | 接口面描述所述行为复跑：产物寻址清单项：`source` 为 change 内相对 POSIX 路径； `phase` 为**清单归属**（清单…（既有断言复跑） | 回归 |
| `ArtifactEnvelope` | 回归 | 接口面描述所述行为复跑：中间产物信封：所有产物以统一形状经 IPC 传递（既有断言复跑） | 回归 |
| `ArtifactInput` | 回归 | 接口面描述所述行为复跑：matcher / parser 的入参（既有断言复跑） | 回归 |
| `ArtifactPlugin` | 回归 | 接口面描述所述行为复跑：一类产物的自包含插件：matcher 判定命中，parser 产出信封（既有断言复跑） | 回归 |
| `ArtifactSpec` | 回归 | 接口面描述所述行为复跑：产物清单项（相对路径 → phase 归属的权威来源；产物发现按本清单枚举）（既有断言复跑） | 回归 |
| `AttemptRecord` | 回归 | 接口面描述所述行为复跑：单次尝试记录：backtrack 目标与原因随条目可查；会话槽位（executor / evaluator / deci…（既有断言复跑） | 回归 |
| `BacktrackCommand` | 回归 | 接口面描述所述行为复跑：回跳写命令（`backtrack` 持久化载荷）：白名单 / 双端表位 / reason 长度 校验全在写面前置；sta…（既有断言复跑） | 回归 |
| `ChangeDetail` | 回归 | 接口面描述所述行为复跑：change 详情聚合（既有断言复跑） | 回归 |
| `ChangeList` | 回归 | 接口面描述所述行为复跑：change 列表：active 全量 + archive 按月分组（既有断言复跑） | 回归 |
| `ChangeLocation` | 回归 | 接口面描述所述行为复跑：change 目录在 workspace 中的定位结果（既有断言复跑） | 回归 |
| `ChangeRunEdgeRecord` | 回归 | 接口面描述所述行为复跑：run 执行图边行线面（四 kind 封闭集直出；端点 = 节点身份串）（既有断言复跑） | 回归 |
| `ChangeRunEntry` | 回归 | 接口面描述所述行为复跑：单次 run 执行图条目（全史不截；在飞 run 的 start 行已在库——status= running、nodes…（既有断言复跑） | 回归 |
| `ChangeRunNodeRecord` | 回归 | 接口面描述所述行为复跑：run 执行图节点行线面（二十一值全词汇封闭集直出，词汇 = `state::RunStepKind` 单点；稳定身份键…（既有断言复跑） | 回归 |
| `ChangeSource` | 回归 | 接口面描述所述行为复跑：change 来源：进行中 / 已归档（自 db status 派生）（既有断言复跑） | 回归 |
| `ChangeStateRecord` | 回归 | 接口面描述所述行为复跑：change 建档中性快照（`ChangeRecord` 的 port 流量像）（既有断言复跑） | 回归 |
| `ChangeStateStore` | 回归 | 接口面描述所述行为复跑：落库 port 缝（读半边 + 写半边）：core/workflow 对 change 状态载体的唯一 依赖面（既有断言复跑） | 回归 |
| `ChangeStatus` | 回归 | 接口面描述所述行为复跑：change 状态二值（线格式小写词；queries DTO 直接复用本类型）（既有断言复跑） | 回归 |
| `ChangeSummary` | 回归 | 接口面描述所述行为复跑：列表条目摘要（既有断言复跑） | 回归 |
| `ChecklistEntry` | 回归 | 接口面描述所述行为复跑：静态清单表一行：ID 与第二列「检查项」权威正文（既有断言复跑） | 回归 |
| `ChecklistItem` | 回归 | 接口面描述所述行为复跑：checklist 检查项（既有断言复跑） | 回归 |
| `ExploreDoc` | 回归 | 接口面描述所述行为复跑：单篇 explore 笔记内容（纯文本 DTO，命令层直出，不套 change 域产物信封）（既有断言复跑） | 回归 |
| `ExploreScanEntry` | 回归 | 接口面描述所述行为复跑：导入扫描条目：stem 名称 + 可得的修改时间（既有断言复跑） | 回归 |
| `MarkdownDocPlugin` | 回归 | 接口面描述所述行为复跑：`markdown-doc` 产物插件（KIND = `markdown-doc`，VERSION = 1）：把 mar…（既有断言复跑） | 回归 |
| `OnFail` | 回归 | 接口面描述所述行为复跑：步失败语义（`StepDefinition.on_fail`）：三变体 + 缺省 `None`（= 按步失败 收场，沿…（既有断言复跑） | 回归 |
| `PhaseEntry` | 回归 | 接口面描述所述行为复跑：一站流水线：该 phase 的全部 attempt 序列（既有断言复跑） | 回归 |
| `PhaseLogCommand` | 回归 | 接口面描述所述行为复跑：落账写命令（`phase_log` 持久化载荷）：verdict / report 长度 / 表位 / active_p…（既有断言复跑） | 回归 |
| `PhaseStartState` | 回归 | 接口面描述所述行为复跑：开相产出（attempt 写事务内推导）（既有断言复跑） | 回归 |
| `PhaseStateRecord` | 回归 | 接口面描述所述行为复跑：相位评估条目中性快照（`PhaseRecord` 行 + checklist 子行内联重组的 port 流量像；chec…（既有断言复跑） | 回归 |
| `RunEdgeEntry` | 回归 | 接口面描述所述行为复跑：run 边整包条目（finish 载荷内联）：端点恒为节点身份串（既有断言复跑） | 回归 |
| `RunEdgeKind` | 回归 | 接口面描述所述行为复跑：run 执行图边词汇封闭集（四值，线格式小写词）：`forward` 计划序推进 / `feedback` gate 失…（既有断言复跑） | 回归 |
| `RunEdgeStateRecord` | 回归 | 接口面描述所述行为复跑：run 执行图边史行中性快照（`RunEdgeRecord` 的 port 流量像）：`edge_kind` 四值 封闭…（既有断言复跑） | 回归 |
| `RunFinishCommand` | 回归 | 接口面描述所述行为复跑：run 收口写命令（终态更新 + 节点整包 + 边整包 + active_phase 清位单事务载 荷）（既有断言复跑） | 回归 |
| `RunNodeEntry` | 回归 | 接口面描述所述行为复跑：run 节点整包条目（finish 载荷内联；词汇 = [`RunStepKind`] 二十二值全词汇，零 过滤）（既有断言复跑） | 回归 |
| `RunNodeStateRecord` | 回归 | 接口面描述所述行为复跑：run 执行图节点史行中性快照（`RunNodeRecord` 的 port 流量像；图史面，与 `StepRecord…（既有断言复跑） | 回归 |
| `RunStartCommand` | 回归 | 接口面描述所述行为复跑：run 发起写命令（walker 起点第一写载荷）（既有断言复跑） | 回归 |
| `RunStateRecord` | 回归 | 接口面描述所述行为复跑：run 运行史主行中性快照（`RunRecord` 的 port 流量像）（既有断言复跑） | 回归 |
| `RunStatus` | 回归 | 接口面描述所述行为复跑：run 状态五值（线格式小写词；queries DTO 直接复用本类型）（既有断言复跑） | 回归 |
| `RunStepKind` | 回归 | 接口面描述所述行为复跑：run 步词汇封闭集（**二十三值全词汇**，线格式 snake_case 词）：agent 阶段 （executor…（既有断言复跑） | 回归 |
| `RunStepStatus` | 回归 | 接口面描述所述行为复跑：run 步状态四值（线格式 camelCase 词）（既有断言复跑） | 回归 |
| `StepCommand` | 回归 | 接口面描述所述行为复跑：步骤审计写命令（`StepCommand`）：编排八臂命令包络逐条落行（既有断言复跑） | 回归 |
| `StepDefinition` | 回归 | 接口面描述所述行为复跑：计划步定义（相位内有序序列项；全静态 const 表内联）（既有断言复跑） | 回归 |
| `StepGroup` | 回归 | 接口面描述所述行为复跑：计划步分组四分类（`StepNode::group()` 派生；walker 按本值分派 exec / agent /…（既有断言复跑） | 回归 |
| `StepKind` | 回归 | 接口面描述所述行为复跑：相位机步骤种类封闭集（九臂命令包络；线格式 snake_case 词）（既有断言复跑） | 回归 |
| `StepNode` | 回归 | 接口面描述所述行为复跑：计划步节点全词汇（22 值封闭集，线格式 snake_case 词）：agent 阶段三角色、 脚本阶段四检查步（sta…（既有断言复跑） | 回归 |
| `StepStateRecord` | 回归 | 接口面描述所述行为复跑：步骤审计行中性快照（`StepRecord` 的 port 流量像；审计 only，不做 run 恢复 依据）（既有断言复跑） | 回归 |
| `StoreFault` | 回归 | 接口面描述所述行为复跑：port 错误面（`StoreFault`）：读 / 写半边统一错误收敛；命令层以 `.to_string()` 呈现，…（既有断言复跑） | 回归 |
| `TasksProgressPlugin` | 回归 | 接口面描述所述行为复跑：`tasks-progress` 产物插件（KIND = `tasks-progress`，VERSION = 1）：把…（既有断言复跑） | 回归 |
| `Verdict` | 回归 | 接口面描述所述行为复跑：评估 verdict（既有断言复跑） | 回归 |
| `ArchiveOutcome` | 回归 | 接口面描述所述行为复跑：归档产出（IPC DTO）（既有断言复跑） | 回归 |
| `ArchiveStageOutcome` | 回归 | 接口面描述所述行为复跑：归档忽略面搬运产出（进程内，不出线）：`copied` = 是否发生复制，`detail` = 步 detail 摘要（…（既有断言复跑） | 回归 |
| `BacktrackInput` | 回归 | 接口面描述所述行为复跑：回溯输入（allowed 随行走带——`phase_next` 缓存白名单，写面二次校验兜底）（既有断言复跑） | 回归 |
| `BacktrackOption` | 回归 | 接口面描述所述行为复跑：回溯白名单项：相位 id + 表内自描述的特性文案 + 该相位声明产物清单（决策 agent 判断回溯目标的上下文；描述…（既有断言复跑） | 回归 |
| `BacktrackOutcome` | 回归 | 接口面描述所述行为复跑：回溯产出（既有断言复跑） | 回归 |
| `BacktrackWindowEntry` | 回归 | 接口面描述所述行为复跑：一次未闭环回溯 = 一个窗口（既有断言复跑） | 回归 |
| `CreateOutcome` | 回归 | 接口面描述所述行为复跑：创建产出（IPC DTO）：本次铸出的 change id（身份锚）、名称、创建日期、worktree 绝对路径（执行锚…（既有断言复跑） | 回归 |
| `DecisionLogOutcome` | 回归 | 接口面描述所述行为复跑：挂账产出（既有断言复跑） | 回归 |
| `DeleteOutcome` | 回归 | 接口面描述所述行为复跑：删除产出（IPC DTO）（既有断言复跑） | 回归 |
| `InstallRun` | 回归 | 接口面描述所述行为复跑：依赖引导安装产出：退出态 + 输出尾部摘要（≤300 字，vcs 铸出）（既有断言复跑） | 回归 |
| `LastResult` | 回归 | 接口面描述所述行为复跑：最近一次落账结果（路由 / 决策输入取此处）（既有断言复跑） | 回归 |
| `PhaseLogInput` | 回归 | 接口面描述所述行为复跑：落账输入（checklist 用领域类型）（既有断言复跑） | 回归 |
| `PhaseLogOutcome` | 回归 | 接口面描述所述行为复跑：落账产出（既有断言复跑） | 回归 |
| `PhaseNextError` | 回归 | 接口面描述所述行为复跑：路由错误封闭集：verdict fail（未决）与重试上限标注是决策 agent 的两个唤起触发点（其余失败路径一律错误…（既有断言复跑） | 回归 |
| `PhaseNextOutcome` | 回归 | 接口面描述所述行为复跑：路由产出（executor / evaluator prompt 已组装；白名单与 next 相位计划步序列 / 产物清…（既有断言复跑） | 回归 |
| `PhaseStartOutcome` | 回归 | 接口面描述所述行为复跑：开启阶段产出（既有断言复跑） | 回归 |
| `PhaseAgentSpec` | 回归 | 接口面描述所述行为复跑：单相位角色会话规格：编译期提示词主体 + 模型档位（既有断言复跑） | 回归 |
| `PhaseDefinition` | 回归 | 接口面描述所述行为复跑：单相位定义（相位表静态项）：计划图节点（有序 step 序列 + 产物清单）、角色规格与直接前置依赖的单源载体（既有断言复跑） | 回归 |
| `PromoteOutcome` | 回归 | 接口面描述所述行为复跑：promote 产出（IPC DTO）：本次铸出的 change 身份锚、change 名（= explore name…（既有断言复跑） | 回归 |
| `RepoProbe` | 回归 | 接口面描述所述行为复跑：git 探测产出：基线（主仓 HEAD）+ 脏仓判定（既有断言复跑） | 回归 |
| `ResolvedPhaseSpec` | 回归 | 接口面描述所述行为复跑：已组装的角色会话规格：静态角色知识主体（`{{change}}` 已渲染）+ 失败反馈段 / 回溯重做窗口段；跨 cra…（既有断言复跑） | 回归 |
| `SessionAnchors` | 回归 | 接口面描述所述行为复跑：进程内会话锚点：(change_id, run_id) → 首见时相位记录行数基线（既有断言复跑） | 回归 |
| `WorktreePlacement` | 回归 | 接口面描述所述行为复跑：落位 / 执行根派生产出：落位与「workspace root 在仓库内的位置」两值一次给出（落位恒与 workspac…（既有断言复跑） | 回归 |
| `WorktreePort` | 回归 | 接口面描述所述行为复跑：git 工作面 port：落位派生 / HEAD 在案判据 / 仓库探测 / 分支在案 / worktree 建域与补偿…（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock · 静态文本 + 真实 `prompt_text` / `include_str!` | `prompt_text(name)` 经 `include_str!` 编译期真读 `src/prompts/<name>.md`；不替身文本——本批被测行为即文本本身，断言 needle 逐字（三串零命中 / 新句定格 / 旧句绝迹） | 全部 prompt 断言行 |
| 无 mock · 真实 `phase_table` 公开入口 | `phase_table(workflow_type)` 真返静态表、`PhaseAgentSpec.prompt` 真透出文本；不构造第二份相位表 | `phase_table` op 行 / 装配式行 / 入口回归行 |
| 无 mock · 源码自证（装配式与注释锚） | 读 `write/phase_table.rs` 的 `include_str!` 字面路径与角色表（剔注释后计数）、`phase_table_test.rs` 自身注释随动 | 装配式零改动行 / `:6428` 注释行 |
| 无 mock · 零网络 / 零子进程 / 零随机 / 零时钟 | 全部断言为静态文本与静态表读取 | 全部用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（改：`check_target` 收窄 + 判据句改 + `ElementSpec.create` doc / 模块 doc / `check_target` doc 补句；`TargetPlan` 零变化；`apply_*` / `new_file_content` / `recount` / `write_of` / `layout` 零改动） | 冷启动矩阵各用例（`check_target` Ok / Err 双臂、`plan_element_upsert` Ok / 零写、多段 / 单段 / 非一级不变臂）、三层同源 / 旧串绝迹行、`TargetPlan` 形状锚行、`new_file_content` 表头行 | `design.md` 修改文件表 `edit/mod.rs` 行 + C1 + DD1 / DD3 / DD4；文件是模块内实现体，公开可观测面为 `lib.rs` 经 `pub use edit::{…}` 导出的 `plan_element_upsert`（测试内另可直调 `check_target`） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/edit/messages.rs`（改：`EditErrorKind::TargetInvalid` doc 收窄；23 值面 / `ALL` / `criterion()` 零变化） | `EditErrorKind` 回归行（`messages_test.rs` 复跑）+ 三层同源行（doc 与 schema description 同句） | `design.md` 修改文件表 `messages.rs` 行 + DD3 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（生成物：2 行 doc 注释；MUST NOT 手改） | 三层同源行（`lib.i.rs` 两行 doc 与 `messages.rs` / schema 同句） | `design.md` 修改文件表 `lib.i.rs` 行 + C6；生成物不进待测功能派生面，行为锚定在 doc 同源行 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（改：`ArchiContext::commit` 在保护闸后、`write_atomic` 前 `create_dir_all(file.parent())` + 失败文案；其余零改动） | 冷启动端到端 Ok / create=false 零落盘 / 建目录失败文案 / 保护闸先于建目录 / 保护闸后幂等 / `write_atomic` 语义零变化行（含 `commit` 顺序源码锚） | `design.md` 修改文件表 `sdk/archi_tool.rs` 行 + C2 + DD1 / DD2；入口 `lib.rs` 不导出 `commit`（私有），公开可观测面为 `ArchiContext::execute(ARCHI_ELEMENT_TOOL, …)` |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（改：`archi_element_definition` 的 `file` / `create` description 末尾补句；类型 / `maxLength` / 其余字段 / 工具 description 零改动） | `archi_element` 描述补句行 + `tool_surface` 投影随动行 + `mount_test.rs` 回归锚行 | `design.md` 修改文件表 `mount.rs` 行 + C3 + DD4；公开可观测面为 `mount::lookup(ARCHI_ELEMENT_TOOL)` 与 `tool_surface` 投影 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（改：工具面段插冷启动句；句内零目录字面量；其余段落零改动） | 冷启动句在场行 + 体量锚四数重冻行 + 既有知识语料断言回归行 | `design.md` 修改文件表 `archi-knowledge.md` 行 + C3 + DD5；经 `include_str!` / `knowledge()` 公开面观测 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`（改：判据句删空 / 标题 / 单形态 / legacy bullet 删 / 无归属锚点改 / 前缀去 / 落点句 / 测试文件句） | `proposal-planner` 各断言行（判据句删空、无归属候选新模块、单形态与三面表、`模块模式下，` 零命中） | `design.md` 修改文件表 + C4 逐句表；`prompt_text("proposal-planner")` 经公开 `phase_table` 装配 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-evaluator.md`（改：R2 / R11） | R2 / R11 行 + 三串零命中行 | 同上 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md` / `code-analyze-planner.md`（改：L22 / L43 / L49 同形三处） | 9 份语义随句删 / 改行（`dev-design-planner` / `code-analyze-planner` 子句） | 同上 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md` / `code-analyze-evaluator.md` / `test-design-planner.md` / `test-design-evaluator.md` / `code-review-evaluator.md`（改：单形态改判逐句） | 9 份语义随句删 / 改行（逐份子句） | 同上 |

> **不登记**：零改动文件（`sdk/atomic.rs`、`sdk/protect/**`、`sdk/mount_test.rs`、`write/phase_table.rs`、`edit/layout.rs` / `parse` / `dto` / `graph`、5 份零改动 prompt、三份模块文档、`AgentRuntime.schema.json` / `Workflow.schema.json`、`.dev-team/architecture/graph/**`）保留既有测试即可；`### 无归属` 的 `packages/desktop/package.json` 版本行（见 `## 不可测试项 4`）、`Archi.schema.json`（契约资产，由 `Backend.Core.Archi` 模块级「三层同源」用例行核对）、`openspec/changes/**` 规格增量（见 `## 不可测试项 2`）不属模块内部文件；测试文件（`lib_test.rs` / `edit/mod_test.rs` / `archi_tool_test.rs` / `archi_knowledge_test.rs` / `phase_table_test.rs` 等）章节右侧已列，不属内部产品文件。

---

## 不可测试项

| 文件或模块 | 原因 |
|---|---|
| `Backend.Core.Archi` · 接口面留白（`plan_element_upsert`） | `Archi.schema.json` 的 9 个 `x-function` op 键（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）**不含** `plan_element_upsert`（实测 `properties` 45 键 = 9 op + 36 类型导出 `$ref`）；`design.md` 公共函数 / API 表该行的「新增 / 修改」列处置 =「接口面留白 / 无可用契约（不在 schema op 键面）」（不标修改），`design.md`「接口面留白（`plan_element_upsert`）」段已明写原因（写面计划函数族从未进 `properties`，本批红线 `properties` 45 键 / `$defs` 154 项零增删，MUST NOT 为它新增 `properties` 键）与协议内可查的承载点（`$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` 两句 description，本相位已落盘）——与协议键面一致、非「标记修改却无对应 op」的不一致。按「接口定义留白」处置：该行用例条件取 `design.md` 公共 API 表 + desktop-archi-model delta 场景「模型声明目录缺席按 create 分叉」与 desktop-archi-agent 冷启动矩阵（登记于模块级章节 `#### 待测功能`「接口面留白 · plan_element_upsert」与用例行）；行为变化由类型面两句 description（`EditErrorKind.TargetInvalid` / `ElementSpec.create`）与类型回归行承载。缺口如实登记，不虚报 op 条目，不静默降级。 |
| `openspec/specs/**`（AC-8 的规格落地面；AC-10 的 `openspec/specs` 半） | 三份 delta spec（`openspec/changes/design-legacy-file-mode-takedown/specs/desktop-phase-prompts/spec.md` / `desktop-archi-model/spec.md` / `desktop-archi-agent/spec.md`）已定稿；按 `design.md` AC 回应索引：`openspec/specs/**` 本批**零 diff**，delta 于归档相位合并（`desktop-phase-prompts` 约 13 行 legacy + `:115/:218` 模式判定句 + `:91/:144` `coverage` 禁令；4 条 MODIFIED + 1 条 ADDED；另两份 MODIFIED / ADDED）。规格文本是文档类资产，无单元测试路径；其判据由归档相位 SpecSync 与既有 spec 对齐测试（`phase_table_test.rs` 对现行 spec 的断言）承担；AC-10 的 `git grep -n "legacy 文件模式" packages/desktop openspec/specs` 的 `openspec/specs` 半在合并后生效（本批仍含 legacy 文本属预期、零 diff）。不以「由桌面端检查工具承接」转交待合并项。 |
| `design.md` C4 保留句与 AC-10 / delta 残留校验的 `### 实现文件` 字面量冲突（两侧点名） | 两侧出处：① `design.md` C4「prompt 文本契约」表——`proposal-planner.md` L19 保留正文「…不写 \`### 实现文件\` / \`### 测试文件\` / \`### 不要修改\`…」、`proposal-evaluator.md` R2 改为「…必须含 \`### 涉及模块\`（可含 \`### 禁止修改模块\`），不得含 \`### 实现文件\` / \`### 测试文件\` / \`### 不要修改\`；混写即 fail」（delta spec `desktop-phase-prompts`「proposal 范围单形态与契约资产归属」场景同要求：`proposal-planner` 含禁写句、`proposal-evaluator` R2 判「…不得含 `### 实现文件`」）；② `proposal.md` AC-10 与 delta spec「范围单形态（legacy 文件模式退役）·残留校验」——`git grep -n "### 实现文件" packages/desktop/src-tauri/crates/core/workflow/src/prompts` 须零命中。两侧不可同时为真（C4 的两句自带该字面量）。本相位不静默择一：`Backend.Core.Workflow` 用例表把「禁写句在场（C4 / 场景）」与「三串全零（AC-10）」分列两行，裁决后按胜出一方重下断言并同步 `phase_table_test.rs` 与残留校验口径。 |
| `packages/desktop/package.json`（`version` 行，`### 无归属`；AC-12，归档时执行） | 版本号是交付纪律项，非行为单元：无公共函数 / API、无输入输出面，无法解析测试路径。判据由 `git diff HEAD -- packages/desktop/package.json`（`version` `0.7.96` → `0.7.97` 恰 +1 patch，一次 change 一次 bump）静态复核（AGENT.md 版本纪律 + design DD7）；`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随（MUST NOT 手改）、`src-tauri/Cargo.toml` 的 crate 版本行不随动；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单。 |
| AC-11 的范围 / 零 diff / 命令跑道读数组 | 产品面 diff 限三模块（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`）+ `### 无归属`（`package.json` 版本行、`Archi.schema.json` 两处 description）；模型拓扑零改动（零新元素、零新边）；`Backend.Shell`（`packages/desktop/src-tauri/src/**`）与 `Backend.Core.Foundation`（`crates/core/foundation/**`）零 diff；`sdk/atomic.rs` / `sdk/protect/**` / `sdk/mount_test.rs` / 5 份 prompt / 三份模块文档 / `AgentRuntime.schema.json` / `Workflow.schema.json` 零 diff；`cargo nextest run -p archi -p agent -p workflow` 全绿；`pnpm run -C ./packages/desktop check` 绿；`crates/core/archi/tests/golden` 语料确认未受触动；`archi_check` 的 `artifacts` 三列全空。这些是 `git diff --name-only` / `git status --porcelain` 静态门禁与执行门禁，不是单测可断言的运行时行为；其中**有断言面**的部分（既有断言复跑、`golden_test.rs` 回归锚、源码自证零旧串 / 零改面、`atomic_test` 回归、`mount_test` 回归、`golden` 语料零改）已登记在三个模块级章节，不在此重复。 |
| AC-13 同 change 先后顺序（批一 → 批二，同批提交不留中间态） | 任务序与提交面纪律，无运行时单元测试面：判据为 `tasks.md` 阶段一~三（批一：`edit/mod.rs` → `sdk/archi_tool.rs` → `mount.rs` / `archi-knowledge.md`）先于阶段四~五（批二：9 份 prompt + `phase_table_test.rs`）+ 同一 commit 同批提交（`git log` / `git diff` 静态门禁）；「中间态死路」（legacy 出口已删而首元素建不出来）由批一次序与执行门禁共同保证。 |
| 壳层 `packages/desktop/src-tauri/src/commands/atomic_test.rs` 两条断言（AC-2 / AC-4 引用） | 属 `### 禁止修改文件` 的 `Backend.Shell` 覆盖面（`packages/desktop/src-tauri/src/**`），本批零 diff、不属本相位的测试单元；其「父目录缺失 ⇒ Err 两条断言保持绿」由既有测试复跑（执行门禁）核，登记在此避免当作 `Backend.Infra.AgentRuntime` 或 `Backend.Core.Archi` 的测试文件。 |
