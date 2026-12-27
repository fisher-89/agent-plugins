# 实现任务: archi-model-per-element-toml

> 依据 `design.md`（C1–C9 / 决策 D-1…D-16 / AC-1…AC-11）与 proposal 九份能力 delta spec。**契约先行已落盘**：协议 4 份（`edit/mod.i.rs` / `dto.i.rs` / `api/mod.i.rs` / `foundation/src/lib.i.rs`）与模块文档 9 份（含 `Archi/Model.md` 的「结构诊断十一 → 十四」）已按设计改好——实现相位**不再手改**它们（除非实现期发现设计错，按设计回改并同批对齐 `design.md`）。**函数级 op 面留白（`design.md` D-16）**：`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` 的 `trait Ops {}` 与 `drift/mod.i.rs` 的 3 条既有无关 op 本批**零 diff**——`parse_dir` / `ModelGraph.diagnostics` / `change_summary` / `apply_*`·`plan_*` 7 项 / `assets_hash` 这 11 条修改条目在协议里**无 op 声明**（接口面留白 / 无可用契约），实现相位 MUST NOT 往这五份协议补它们的 op 声明。
> **本清单不设测试执行任务**：断言随动 / 锚重冻 / 跑测试归 test-design 与实现自查（见 `design.md` D-15）。各阶段的「测试面交接（非测试执行）」项只是**清单同步**——把该阶段测试文件位置登记进 test-design 输入清单（对应 `design.md` 变更清单同组「同批随动（测试面）」行与 `### 无归属` 行），不写用例、不改断言。
>
> 行首 `[x]` 的行 = 设计相位已落盘（只核对、不重做）。

## 0 · 前置核对（零落笔）

- [x] 读 `design.md` 的「与 proposal 的对齐说明」「决策留痕」与九份 delta spec（`desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-api` / `desktop-archi-drift` / `desktop-archi-gate` / `workspace-layout-resolution` / `desktop-write-protection` / `desktop-agent-execution` / `desktop-archi-chat`）确认 AC-1…AC-11 无遗漏
- [x] 复核起手读数（实测，实现落盘后口径）：`archi_check` = `status: errors`——`errors` 4 条（`Graph → Foundation` 的 `unfulfilledDeclaration` 已由 `graph.rs` 的 `use foundation::layout::archi_models_rel_dir` 兑现，余 4 条全是**登记面**：`Edit → Foundation` 的 `unfulfilledDeclaration` + `Archi → Edit` / `Edit → Foundation` / `Parse → Foundation` 的 `unusedDeclaration`）、`apiErrors` 2 条（`Edit` / `Parse → Foundation` 的 `archi_graph_model_dir` 已不在 Foundation 协议声明集）、`apiWarnings` 的 `undeclaredApi` 聚合 3 条（`Archi → Api` 缺 `element_path`、`Edit → Api` 缺 `element_path / is_fqn`、`Parse → Foundation` 登记仍写 `archi_graph_model_dir` 而代码用 `archi_models_dir`）；`artifacts.unformatted` 为 23 份 0.8.20 存量协议头（D-11：不属本变更射程，本变更对这 23 份零改动——协议文件 diff 仅涉 `api/mod.i.rs` / `dto.i.rs` / `edit/mod.i.rs` / `foundation/src/lib.i.rs` 4 份）、`orphaned` 4 份为 `tests/corpus/drift/**` 夹具（测试面）
- [x] 确认工作树现状：proposal 相位已落 `graph/model/02-backend-core.toml` 的 `[[relation]] Graph → Foundation`；本相位已落 4 份协议 + 9 份模块文档（见文首）——登记（`relation.apis`）本相位**不动**，留到阶段 12

## 1 · Foundation 布局族退役（C4 · AC-7）

- [x] `crates/core/foundation/src/layout/mod.rs`：删 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` 4 个 `pub fn` 与 `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 2 个常量
- [x] 同文件：`archi_models_dir` / `archi_models_rel_dir` 的 doc 语义扩容（「模型 + 契约同目录」，返回值逐字不变）；`archi_rel_dir` doc 中残留的「契约索引」措辞若在射程内可顺手，越界则不动
- [x] 全仓 grep `archi_graph_` / `graph/model`（产品源码）确认只剩待改消费点：`parse/mod.rs`、`drift/mod.rs`、`dto.rs`、`edit/mod.rs`、`infra/agent/src/{archi_knowledge.rs,compose.rs,sdk/preclose.rs}`、`api/mod.rs`（注释）
- [x] 协议 `foundation/src/lib.i.rs`：删 3 条 `archi_graph_*` op（+ 转发体）、`archi_models_*` doc 扩容（已落盘）
- [x] 模块文档 `models/Backend/Core/Foundation.md`：目录名清单去 `graph` / `model`（已落盘）
- [x] 测试面交接（非测试执行）：`foundation/src/layout/mod_test.rs` 登记进 test-design 输入清单

## 2 · `api::paths::element_path` 单点与包根出口（C3 / C9 · AC-3）

- [x] `crates/core/archi/src/api/paths.rs`：新增 `pub fn element_path(root: &Path, fqn: &str) -> Option<PathBuf>`——`is_fqn` 闸 → `dir_segments` 去叶段 + `leaf_name` + `.toml` → `<archi_models_dir>/<段链>/<叶段>.toml`；与 `contract_path` 共用 `dir_segments` / `leaf_name`（MUST NOT 另写一份段派生）；模块 doc 记该单点
- [x] `crates/core/archi/src/lib.rs`：`pub use api::paths::{api_path, api_rel, is_fqn}` 增 `element_path`；`pub use edit::{…}` 删 `apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP`（`DeleteSet` / `Reorder` 依阶段 7 的删除同步收敛，若编译面需要可先留到阶段 7 尾一起删）
- [x] 协议 `api/mod.i.rs`：`trait Ops` 增 `element_path`（`root: &std::path::Path` → `Option<std::path::PathBuf>`，默认体 `super::paths::element_path(root, fqn)`）（已落盘）
- [x] 现有消费点换面：`edit/mod.rs`、`parse/mod.rs`、`dto.rs` 的 `archi_graph_model_dir` 调用换 `element_path` / `archi_models_dir`（按阶段 3 / 5 / 7 分头落）
- [x] 测试面交接（非测试执行）：`api/paths_test.rs`、`api/mod_test.rs`、`api/check_test.rs`、`api/extract/mod_test.rs`、`lib_test.rs` 登记进 test-design 输入清单

## 3 · Parse 收面与 `multipleElementsInFile`（C1 · AC-1 / AC-2）

- [x] `crates/core/archi/src/parse/mod.rs`：`parse_dir` 改递归扫 `<archi_models_dir>/**/*.toml`、按 **repo 相对路径**（`/` 归一）字典序；`use foundation::layout::archi_models_dir`（删 `archi_graph_model_dir` import）；模块 doc 随动；不双扫 `graph/model`；目录缺席 / 零 toml ⇒ 空模型零诊断
- [x] `crates/core/archi/src/parse/toml.rs`：`to_model` 单文件元素表 > 1 ⇒ `DiagnosticKind::MultipleElementsInFile`（位置取第 2 个元素表头、`message` 列全部 FQN）；其余诊断零改
- [x] 测试面交接（非测试执行）：`parse/mod_test.rs`、`parse/toml_test.rs` 登记进 test-design 输入清单

## 4 · Graph 诊断两条 + 八类固定序（C1 · AC-2）

- [x] `crates/core/archi/src/graph.rs`：`diagnostics()` 增 `misfiled_element()` + `relation_not_owned()` 并居输出序前两位（后六类原序）；期望路径经 `foundation::layout::archi_models_rel_dir` 派生——`graph.rs` 新增 `use foundation::layout::archi_models_rel_dir`（**兑现 `Graph → Foundation` 新边**，清掉唯一 `unfulfilledDeclaration` error）
- [x] `misfiledElement`：`element.file != <archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml`（单段 FQN 期望 `models/<FQN>.toml`）；`relationNotOwned`：`relation.file != element(from).file`（`from` 缺席跳过，归 `unknownReference`）
- [x] 测试面交接（非测试执行）：`graph_test.rs` 登记进 test-design 输入清单

## 5 · Dto 词汇 11 → 14 与 `change_summary`（C2 · AC-2 / AC-7）

- [x] `crates/core/archi/src/dto.rs`：`ArchiDiagnosticKind` 追加 `MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned`（置末）、`as_str` +3 线词、`ALL: [DiagnosticKind; 14]`、doc「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」
- [x] 同文件：`change_summary` 两处 `archi_graph_model_dir` → `archi_models_dir`
- [x] 协议 `dto.i.rs`：同 3 变体 + doc（已落盘）
- [x] 模块文档 `Archi.md` / `Archi/Graph.md` / `Archi/Drift.md` / `Archi/Model.md`：十一类 → 十四类、两新诊断（已落盘）
- [x] 测试面交接（非测试执行）：`dto_test.rs` 登记进 test-design 输入清单

## 6 · Drift 收面（C5 · AC-8）

- [x] `crates/core/archi/src/drift/mod.rs`：`model_files(root)` 递归 `<archi_models_dir>/**/*.toml`（repo 相对路径字典序）；`model_hash` 的 `hash_files` base 换 `archi_models_dir`；`collect_assets` 的 keep 加 `.toml`（`models/` 下 `.toml` / `.md` / `.schema.json` 三类）；doc 的 `graph/model` 措辞换 `models/**`
- [x] `crates/core/archi/src/drift/report.rs`：模块头注释「诊断十一类」→「诊断十四类」（文案级）
- [x] 确认 `file_hash` / `file_hash_of` 语义零改（`modelHash` 数值会随覆盖面变化，属预期）
- [x] 测试面交接（非测试执行）：`drift/mod_test.rs`、`drift/report_test.rs`、`drift/config_test.rs`、`drift/fact_test.rs` 登记进 test-design 输入清单

## 7 · Edit 写面重写（C3 · AC-3 / AC-4 / AC-5 / AC-6）

### 7a · `edit/layout.rs` 瘦身（AC-5）

- [x] `normalize(document: &mut DocumentMut)` 只保留 **section 序**（元素区恒在关系区之前），返回 `()`；删 `Reorder` / `REORDER_BLOCKS_CAP` / `Reorder::of` / `minimal_moved` / `blocks_of` / `moved_root` / `Slot` 一族 LCS 最小移动件
- [x] 测试面交接（非测试执行）：`edit/layout_test.rs` 登记进 test-design 输入清单

### 7b · `edit/messages.rs` 错误面 20 值（AC-6）

- [x] `EditErrorKind` 删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`；`ALL: [EditErrorKind; 20]` 与 `criterion()` 穷尽 `match` 同步；`DeleteHasRelations` 判据句改「元素仍被入边引用，拒绝删除」；`FqnInvalid` doc 补 `is_fqn` 闸；doc「封闭二十三值」→「封闭二十值」
- [x] 测试面交接（非测试执行）：`edit/messages_test.rs` 登记进 test-design 输入清单

### 7c · `edit/mod.rs` 自动寻址 / 真删文件 / 表头 FQN / 收口（AC-3 / AC-4 / AC-5）

- [x] `ElementSpec` 删 `file: Option<String>` / `create: bool`；删 `is_single_model_file_name` 与 `TargetPlan.fresh` 的开关语义
- [x] `check_target` 收敛两情形：既有 → `root.join(element.file)`；新建 → `element_path(root, fqn)`（`None` ⇒ `FqnInvalid`）；`check_create` 的 `FqnInvalid` = `is_fqn(fqn)` ∧ 既有字符卫生（空白 / 引号 / 方括号 / `#` / 换行）
- [x] `plan_element_upsert`：新建恒落派生路径（父目录交 `commit` 的 `create_dir_all`，冷启动无需开关）；既有仍落 `element.file`；`read_source(allow_missing = 新建)`
- [x] `plan_element_delete(root, fqn, expect)`：去 `cascade` 参数；阻塞 = 子元素（`DeleteHasChildren`）∪ 入边（`DeleteHasRelations`）；`WriteOutcome { file, removed: true, write: None }`；残留多元素（手改）⇒ 重写删块（判据 = 写后重解析 `elements.len() == 0` 才走 remove）；不删空目录
- [x] 删 `apply_element_delete` / `DeleteSet`（含 `of`）/ `cascade_set` / `collect_subtree`
- [x] `WriteOutcome` 换形：`{ file: PathBuf, removed: bool, write: Option<ModelWrite>, warnings, changed, created, relations, counts, model }`（去 `reordered`）；`write_of` / `recount` 只在写回臂；`plan_relation_upsert` 新增关系落 `element_path(root, from)`（既有走 `relation.file`）
- [x] `apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete` 返回 `Result<String, EditError>`（去 `Reorder`）；`apply_inline_relations` 删 `RelationOwnedElsewhere` 臂（同文件约束随「出边住 from 文件」自然成立）
- [x] `new_file_content` 表头改 `# <FQN>\n\n`（取 FQN，不取文件名）；删 `backfill_header_counts` / `header_block_end` / `digit_end`；`finish` 收为一趟自证（渲染 → 重解析零诊断 → `verify` 回读）
- [x] 模块头 doc 全换（去 `Reorder` / `DeleteSet` / cascade / 落点四情形 / 表头计数回填；写自动寻址与真删文件）
- [x] 协议 `edit/mod.i.rs`：删 `DeleteSet` / `Reorder`、`EditErrorKind` 20、`ElementSpec` 去 `file` / `create`、`WriteOutcome` 换形（已落盘）
- [x] 模块文档 `Archi/Edit.md`（已落盘）
- [x] 测试面交接（非测试执行）：`edit/mod_test.rs` 登记进 test-design 输入清单（`edit/warnings.rs` / `edit/warnings_test.rs` 零改动）

## 8 · Agent 工具面（C6 · AC-4 / AC-9）

- [x] `crates/infra/agent/src/sdk/archi_tool.rs`：`ElementWriteInput` 删 `file` / `create` / `cascade` 与其解析；`spec()` 同步；`delete` 臂调 `archi::edit::plan_element_delete(&self.root, &element, expect)`；`commit` 增 `outcome.removed` 分支（`evaluate_target` 照旧 → `fs::remove_file`；写回分支保留 `create_dir_all` + `atomic::write_atomic`）；响应删 `reordered`，删除臂 `hash: null`（`outcome.write` 为 `None`）、`removed` 出线、`file` 恒在场（`archi::display(root, &outcome.file)`）
- [x] `crates/infra/agent/src/sdk/mount.rs`：`archi_element` 参数删 `file` / `create` / `cascade` 三键、`action` 描述改「delete（删；只取 element / expect）」；描述面删 cascade / reordered 两段；`archi_relation` 描述删 reordered 句；`WRITE_LIMITS.file` 退役
- [x] 测试面交接（非测试执行）：`sdk/archi_tool_test.rs`、`sdk/mount_test.rs`、`sdk/loop_test.rs`、`sdk/runner_test.rs`、`sdk/archi_drift_view_test.rs` 登记进 test-design 输入清单

## 9 · Agent 知识面（C6 · AC-9）

- [x] `crates/infra/agent/src/archi_knowledge.rs`：`build` 后缀两段并一段（只引 `archi_models_rel_dir`，`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）；不再调 `archi_graph_model_rel_dir`
- [x] `crates/infra/agent/src/archi-knowledge.md`：冷启动句「`archi_element(upsert, 单段 FQN, kind)`」（去 `file` / `create=true` 与「首元素只能单段 FQN + 显式 file」）；「模型声明目录为空」措辞随动
- [x] 测试面交接（非测试执行）：`archi_knowledge_test.rs` 登记进 test-design 输入清单（知识段体量锚按实测重定归 test-design）

## 10 · 相位锁与收口自检（C7 · AC-9）

- [x] `crates/infra/agent/src/compose.rs`：`model_write_lock` 的两条 protect rule 并为一条 `**/{archi_models_rel_dir}/**`（reason = `session_lock_template()`）；doc「锁面恰两条」段更新；不挂锁格（archi 源 / proposal / dev-design / code-analyze）零改
- [x] `crates/infra/agent/src/sdk/protect/reason.rs`：`SESSION_LOCK_TEMPLATE` 四要素照旧，② 改「架构模型与契约资产在本会话相位不可写」，③ 并入契约侧三条指路；删 `CONTRACT_LOCK_TEMPLATE` 与 `contract_lock_template()`
- [x] `crates/infra/agent/src/sdk/preclose.rs`：`touched` 前缀数组缩为单条 `format!("{}/", foundation::layout::archi_models_rel_dir())`
- [x] 测试面交接（非测试执行）：`compose_test.rs`、`sdk/protect/reason_test.rs`、`sdk/protect/mod_test.rs`、`sdk/protect/rules_test.rs`、`sdk/preclose_test.rs` 登记进 test-design 输入清单

## 11 · 绑定重生成（C8 · AC-10）

- [x] `pnpm run bindings:export`（顺带 `bindings:zod-check`）重生成 `packages/desktop/src/types/generated/bindings.ts` 与 `bindings.zod.ts`（`ArchiDiagnosticKind` 14 值）；审 `git diff`，MUST NOT 手改生成物
- [x] `bindings.zod.check.ts` 零改（手写件）
- [x] 测试面交接（非测试执行）：`packages/desktop/src/lib/ipc.test.ts` 的长度锚（`design.md` `### 无归属` 行）与 `src/views/architecture/**` 的 `modelFile` 假数据（禁止修改模块 `Desktop.Views.Architecture`，Q-2）登记进 test-design 输入清单

## 12 · 登记定稿与 `archi_check` 归零（D-8）

- [x] 全仓 grep 旧词（产品源码）应零命中：`archi_graph_` / `graph/model` / `Reorder` / `reordered` / `REORDER_BLOCKS_CAP` / `cascade` / `DeleteSet` / `apply_element_delete` / `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` / `backfill_header_counts` / `is_single_model_file_name`
- [x] `archi_relation` 定稿名单（与实现同批）：`Edit → Foundation` / `Parse → Foundation` 的 `apis` 由 `archi_graph_model_dir` 改 `archi_models_dir`；`Archi → Api` 的 `apis` 增 `element_path`（若 `unusedDeclaration` 仍拦，先确认实际调用点）
  - **已落盘（`.dev-team/architecture/graph/model/02-backend-core.toml`；漂移门禁反馈显式授权登记类写面）**，以代码事实为源，逐条对应门禁的 4 条违例：
    1. **删**整条 `[[relation]] Backend.Core.Archi.Edit → Backend.Core.Foundation`（desc「模型目录相对路径派生」）——`edit/` 已零 `foundation` 引用（路径派生改走 `api::paths::element_path`，见 C3 / D-6 / D-12），该边在实现落盘后即 `unfulfilledDeclaration`；`Parse → Foundation` 与 `Api → Foundation` 两条派生边保留（事实源 = 代码 import 集）
    2. `Backend.Core.Archi.Parse → Backend.Core.Foundation`：`apis` 由 `["archi_graph_model_dir"]` 改 `["archi_models_dir"]`
    3. `Backend.Core.Archi → Backend.Core.Archi.Edit`：`apis` 删 `DeleteSet` / `REORDER_BLOCKS_CAP` / `Reorder` / `apply_element_delete`（四名已退役）
    4. `Backend.Core.Archi → Backend.Core.Archi.Api`：`apis` 增 `element_path`（`lib.rs` 已再导出）
    5. `Backend.Core.Archi.Edit → Backend.Core.Archi.Api`：`apis` 增 `element_path` / `is_fqn`（`edit/mod.rs` 已 import）
    6. `Backend.Core.Archi.Graph → Backend.Core.Foundation`：补 `apis = ["archi_models_rel_dir"]`（`graph.rs` 已 import）
    7. 关系总数 93 → 92（文件头注释行 `# 02 · core 分层（33 元素 / 92 关系）` 同步）
- [x] `archi_check`：`unfulfilledDeclaration`（Graph→Foundation）与 4 条窗口读数应已归零；`apiErrors` / `errors` 全空；`apiUndeclared`（`DeleteSet / Reorder`）归零
  - **实测（上一条落盘后）**：`status: warnings` / `passed: true`——`errors` 空、`apiErrors` 空；`warnings` 只剩 `undeclaredDependency` 27（与 proposal 相位基线同数）、`apiWarnings` 只剩 `protocolUnlinked` 22（存量债务）；`undeclaredApi` / `modelWarnings` / `structuralErrors` 零，`artifacts.unformatted` 23 份 0.8.20 存量协议头（D-11 射程外，`orphaned` 4 份为 `tests/corpus/drift/**` 测试夹具）
- [x] 函数级 op 面留白复核（D-16）：`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` / `drift/mod.i.rs` 协议本批零 diff（无 `parse_dir` / `ModelGraph.diagnostics` / `change_summary` / `apply_*` / `plan_*` / `assets_hash` 的 op 声明）——实现相位 MUST NOT 补；`design.md`「公共函数 / API」表这 11 行的「接口面留白 / 无可用契约（D-16）」标注是唯一口径
- [x] 测试面交接（非测试执行）：`tests/vocabulary_test.rs`、`tests/golden_test.rs`、`tests/corpus/**`、`tests/perf.rs` 登记进 test-design 输入清单（语料换形 / golden 重录 / 词汇 14·20 对拍 / 阈值重测均归 test-design；见 `design.md` `Backend.Core.Archi` 组行）
- [x] 数据迁移**不在本变更**（AC-11）：仓库自身模型资产（每元素 toml + `Desktop` 两条错位 relation 归位 + `git rm graph/model`）留后续单独变更；本变更门禁 / 迁移器 / 双扫零改

## 13 · 版本与收口（版本纪律）

- [x] `packages/desktop/package.json` `version` patch +1：`"0.8.20"` → `"0.8.22"`（先 +1 到 `"0.8.21"`；合入 master 后该号已被 app 版本段特性占用，再顺延一档）（`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行**不随动**）
- [x] 逐条复核 AC-1…AC-11（`design.md`「验收标准落点」表）与 `design.md` 变更清单的「已落盘 / 实现相位」行；清理文档里陈旧口径（如 `api/mod.rs` 模块头注释的 `graph/model`）
- [x] 收口自查：`archi_check`（除存量豁免/债务外无新错）、`archi_detail` 对涉改元素三资产（跑测试 / `pnpm check` 归 test-design 与实现自查，不入本清单）——实测：涉改九元素三资产在盘（`Edit` / `Parse` 抽查：`assets.topology` / `interface` / `doc` 三段落 `present`）；阶段 12 的模型登记定稿落盘后 `archi_check` = `status: warnings` / `passed: true`（`errors` / `apiErrors` / `undeclaredApi` 零，余 `undeclaredDependency` 27 与 `protocolUnlinked` 22 为存量）；`artifacts.unformatted` 23 份 0.8.20 存量协议头（D-11 射程外）、`orphaned` 4 份为 `tests/corpus/drift/**` 测试夹具（归测试面）
