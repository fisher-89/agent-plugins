# 设计: archi-model-per-element-toml

> **输入**：`proposal.md`（问题 / 提案 1–9 / 9 组涉及模块 / 5 组禁止修改模块 / AC-1…AC-11 / 风险）与九份能力 delta spec（`desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-api` / `desktop-archi-drift` / `desktop-archi-gate` / `workspace-layout-resolution` / `desktop-write-protection` / `desktop-agent-execution` / `desktop-archi-chat`）。
> **本相位落盘（契约先行）**：本 `design.md` / `tasks.md` + **协议文件 4 份**（`crates/core/archi/src/edit/mod.i.rs` / `dto.i.rs` / `api/mod.i.rs` / `crates/core/foundation/src/lib.i.rs`，与下面「公共函数 / API」「类型定义」里**协议可承载的**新增 / 修改条目同名、同签名、同类型——即 6 条类型面 + `element_path` op + `archi_models_*` / `archi_graph_*` op 面）+ **模块文档随动 9 份**（`models/Backend/Core/Archi.md`、`Archi/{Api,Parse,Graph,Edit,Drift,Model}.md`、`Backend/Core/Foundation.md`、`Backend/Infra/AgentRuntime.md`）。**函数面留白（D-16）**：「公共函数 / API」里 11 条函数级修改条目（`parse_dir` / `ModelGraph.diagnostics` / `change_summary` / `apply_*`·`plan_*` 7 项 / `assets_hash`）在协议里**无对应声明**（`trait Ops {}` 或无关 op，本批零 diff）——本稿明写「**接口面留白 / 无可用契约**」及原因（D-16），MUST NOT 让 `design.md` 与协议各说一套。**登记（模型 TOML）零改动**：新增边 `Backend.Core.Archi.Graph → Backend.Core.Foundation` 已由 proposal 相位落盘（名字清单留空）；本相位不补 `relation.apis` 名字（登记预测归下游——实现相位与调用切换同批改）。
> **与 proposal 的偏差（显式说明）**：proposal「不属于本相位」写「协议文件（`.i.*`）本相位不写」——那是指 **proposal 相位**；本相位按 dev-design 的架构写面（「`design.md` 的公共函数 / 类型定义里的新增 / 修改条目必须同批写进协议文件」）把协议与模块文档**同批**改到与 `design.md` 一致（与 `archi-detail-vs-relation-graph-data` 的契约先行先例同形），代码在实现相位追平。净结果与 proposal 的「同批」要求一致，只是把「同批」提前到设计相位，避免 `design.md` 与协议各说一套。
> **起手读数**（proposal 相位落盘后实测）：`archi_check` = `status: errors` / `passed: false`——唯一 error 是新增边 `Graph → Foundation` 的 `unfulfilledDeclaration`（计划读数：实现需在 `graph.rs` 引入 `foundation::layout` 兑现，archi crate 已依赖 foundation）；`warnings`（`undeclaredDependency` 27）/ `apiWarnings`（`protocolUnlinked` 22）为存量。模型读数 **79 元素 / 244 关系**（proposal 的 64 / 183 是 Archi 十五面拆分前的旧数；`archi_resolve` 实测）。`artifacts.unformatted` 24 份是 0.8.20 接线口径迁移（`api_gen` → `_api`）的存量读数，不属本变更射程。
> **契约先行后读数（本相位落盘后实测）**：`apiErrors` 新增三条**计划读数**（不是缺陷，实现相位归零）——① `apiUnfulfilled`：`Api` 的 `element_path`（协议已声明，实现相位补 `api::paths::element_path`）；② `apiRelationMismatch` ×2：`Edit → Foundation` / `Parse → Foundation` 的 `archi_graph_model_dir`（协议已删该 op，实现相位把两处调用切 `archi_models_dir` 并同批改登记名单后归零）；③ `apiWarnings` 的 `apiUndeclared` ×1（`Edit` 的 `DeleteSet / Reorder`，实现相位删其 export 后归零）。另有一条**编译面的同一读数**：`cargo check -p archi` 报 E0425（`api/mod.i.rs` 的默认体转发 `super::paths::element_path` 未落地）——实现相位阶段 2 第一步补该函数即消（`cargo check -p foundation` 已绿）。**本相位不动登记字段去压这些读数**（见 D-8）。
> **落笔顺序**：契约先行（协议 + 文档，本相位已落）→ 内核面按依赖序（foundation 删族 → api::paths::element_path → parse 收面 → graph 诊断 → dto 词汇 → edit 写面 → drift 收面）→ 消费面（archi_tool / mount / knowledge / compose / preclose）→ 绑定重生成 → 版本与收口。

---

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 9 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 实测）：`Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`，含 15 子元素）→ 根文件（`lib.rs` / `lib.i.rs` / `lib_test.rs` / `tests/**`）归包根组；`Backend.Core.Archi.Api`（`…/src/api/`）/ `Parse`（`…/src/parse/`）/ `Graph`（`graph.rs` + `graph_test.rs`）/ `Dto`（`dto.rs` + `dto_test.rs`）/ `Edit`（`…/src/edit/`）/ `Drift`（`…/src/drift/`）各自归组；`Backend.Core.Foundation`（`…/crates/core/foundation/`）；`Backend.Infra.AgentRuntime`（`…/crates/infra/agent/`）；`Desktop.GeneratedBindings`（`./packages/desktop/src/types/generated/`）。**无重分组**。 |
| `### 补充：未列却必须随动的一组` | `Backend.Core.Archi.Dto` 与 `Backend.Core.Archi.Drift` 的既有测试面（`dto_test.rs` / `drift/*_test.rs`）已列在所属模块组内（既有断言机械随动，内容归 test-design）。`Backend.Infra.AgentRuntime` 覆盖的 `archi-knowledge.md` 与 `archi_knowledge.rs` 列在同组。 |
| `### 禁止修改模块` 5 组 | 按 `archi_detail` 覆盖范围翻成文件（见 `### 禁止修改文件`）：`Backend.Core.Archi.Scan`（11 文件）/ `Backend.Core.Archi.Resolve` `Trace` `Search` `Suggest` `Relation` `Tree` `Diff`（各 2 文件 = 实现 + 测试）/ `Backend.Shell`（51 文件）/ `Backend.Infra.ArchiRuntime`（10 文件）/ `Desktop.Views.Architecture`（55 文件）。均不进变更清单。其中**禁止模块的测试文件**含 `archi_graph_model_dir` / `graph/model` 字面量（16 文件 / 54 处），进 **Q-1**。 |
| 模型声明（`.dev-team/architecture/graph/model/*.toml`） | proposal 相位已落唯一改动：新增 `[[relation]] Graph → Foundation`（desc「文件身份错位判据（misfiledElement）的期望路径经布局单点派生」，无 `apis` / `types`）。**本相位零改动**；`relation.apis` 名单（`Edit → Foundation` / `Parse → Foundation` 的 `archi_graph_model_dir`、`Archi → Api` 的 `element_path` 等）随实现落盘时同批定稿（见 D-8）。 |
| 契约资产落点 | `models/**` 与 `graph/model/**` 不在任何元素的 `path` 覆盖内（`archi_resolve` 归属 = `null`）⇒ 本相位写过的 9 份模块文档（含 `Archi/Model.md` 的「结构诊断十一 → 十四」措辞随动）按覆盖读数归 `### 无归属`（与 `archi-detail-vs-relation-graph-data` 先例同口径），不挂 `Backend.Core.Archi.*` 分组。 |
| 接口面状态（留白 / 缺失 / `api = none` 三分） | 本次涉改 9 组里 8 组有协议文件且在盘（`lib.i.rs` / `api/mod.i.rs` / `parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` / `drift/mod.i.rs` / `foundation/src/lib.i.rs` / `infra/agent/src/lib.i.rs`）；`Desktop.GeneratedBindings` 是 `api = "none"` ⇒ **显式无接口面**（生成物零协议，MUST NOT 补写 `.i.*`）。**函数级 op 面 = 接口面留白 / 无可用契约（D-16）**：`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` 的 `trait Ops {}` 为空，`drift/mod.i.rs` 的 `trait Ops` 只有 3 条无关 op（`load_config` / `drift_fix_scope` / `api_fix_scope`）——子协议只钉类型面是 0.8.19 拆分第一波的既定债务（`config.json` 21 条 `apiRelationMismatch` 豁免记「子协议只钉类型面，函数级公开面未补 op 声明」），本变更「门禁零改动 / `config.json` 零改动」不回收它；「公共函数 / API」落在这五面的 11 条「修改」条目即按 **接口面留白 / 无可用契约** 登记（不补 op 声明，协议零 diff）。 |
| 节拍（AC-11） | 代码零迁移器、零双扫 / 兼容分支；门禁相关代码零改动；仓库自身模型资产（每元素 toml + 2 条错位 relation 归位 + `git rm graph/model`）在**变更之后的单独变更**里人工完成，期间自身模型读数为空是节拍而非 bug（写进本稿「数据模型」与 `tasks.md` 尾节）。 |
| 测试面 | `*_test.rs` / `*.test.ts(x)` / `tests/corpus/**` / golden 按 proposal「不属于本相位」归 **test-design 与实现**；本清单只登记测试文件**位置与机械随动面**（所属模块组表内「同批随动（测试面）」行；`packages/desktop/src/lib/ipc.test.ts` 归 `### 无归属`——模型归属 `Desktop`、不在九组）。`tasks.md` 不设测试执行任务（无断言改写 / 锚重冻 / 跑测试），只以「测试面交接（非测试执行）」项把同一批文件登记进 test-design 输入清单（见 D-15）。 |

---

## 决策留痕（本相位裁定）

| 号 | 裁定 | 依据 / 影响 |
|---|---|---|
| D-1 | **契约先行**：本相位同批落 `design.md` / `tasks.md` + 4 份协议文件 + 9 份模块文档；代码与测试归实现 / test-design 相位。 | dev-design 架构写面（「契约与 design.md 一致」）；先例 `archi-detail-vs-relation-graph-data`。 |
| D-2 | **`element_path` 的协议 op 签名与实现同形**：`fn element_path(root: &std::path::Path, fqn: &str) -> Option<std::path::PathBuf>`，默认体 `super::paths::element_path(root, fqn)`。其余 op 的 `root: &str` 是它们**各自实现的签名**，不是协议惯例，故不把 `&Path` 适配成 `&str`（避免第二份转换层）。 | 类型同形即编译器可验（E0061 / E0308）；`is_fqn` 先例同形镜像。 |
| D-3 | **`WriteOutcome.file` 用 `std::path::PathBuf`**（协议与实现同形）；响应 JSON 里的 `file` 仍是 repo 相对 POSIX 串（`archi::display(root, file)`，不变）。`write: Option<ModelWrite>`：写回 `Some`、删除 `None`（响应 `hash: null`）。 | 先例：`api/mod.i.rs` 的 `ProtocolAddress.path: std::path::PathBuf`。 |
| D-4 | **新词置末**：`ArchiDiagnosticKind` 既有 11 值相对序不变、3 条新词追加末尾（`MultipleElementsInFile` → `MisfiledElement` → `RelationNotOwned`）；`graph.rs::diagnostics()` 的输出序是另一件事：八类固定序前两位 = `misfiledElement` → `relationNotOwned`，后六类原序。`multipleElementsInFile` 出自 parse 层（`to_model`，不属 graph 的八类）。 | 「新值一律置末——既有值的位置不因扩充而变」（`ArchiDriftKind` 同款约定）；proposal 提案 3。 |
| D-5 | **`EditErrorKind` 20 值 = 删 3 值**（`CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`）；`DeleteHasRelations` 的 `criterion()` 句子改「元素仍被入边引用，拒绝删除」（`criterion()` 逐值非空且互异仍成立）；`FqnInvalid` doc 补 `is_fqn` 闸（拦 `/`、`\`、空段）。 | 提案 5；`messages.rs` 的 `ALL` 与 `criterion()` 对拍纪律不变。 |
| D-6 | **写面自动寻址**：既有元素落 `element.file`（声明处是真相）；新建元素恒落 `element_path(root, fqn)`（父目录由 `commit` 的 `create_dir_all` 建出，冷启动无需开关）；`FqnInvalid` = `is_fqn` 闸 ∧ 既有字符卫生（空白 / 引号 / 方括号 / `#` / 换行），只在新建臂。`check_target` 收敛为两情形（既有 → `root.join(element.file)`；新建 → `element_path`）。 | 提案 4；「文件即身份」下 `element_path` 与 `element.file` 在零诊断模型恒等（`misfiledElement` 停摆保证）。 |
| D-7 | **删除语义**：`plan_element_delete(root, fqn, expect)`（去 `cascade`）；阻塞 = 有子元素（`DeleteHasChildren`）∪ 有入边（`DeleteHasRelations`）；`WriteOutcome { file, removed: true, write: None }`；`commit` 走 `evaluate_target` → `fs::remove_file`；**不删空目录**；被删文件里仍有别的元素（手改多元素残留）⇒ 回落重写删块（判据 = 写后重解析 `elements.len() == 0` 才走 remove）。 | 提案 5、AC-4。 |
| D-8 | **登记零改动（本相位）**：不把 `relation.apis` 的 `archi_graph_model_dir` 改成 `archi_models_dir`、也不把 `element_path` 加进 `Archi → Api` 名单。理由：现在改前者会产生 `unusedDeclaration`（声明未用，元素有代码即拦）与 `undeclaredApi`（代码仍在用旧名）两批新读数；改后者会产 `unusedDeclaration`。窗口读数（3 条 apiErrors + 1 条 apiUndeclared）留到实现相位与调用切换**同批**定稿。 | 「MUST NOT 用改登记字段迁就实现」；登记真值来自代码与磁盘事实。 |
| D-9 | **禁止修改模块的测试夹具旧引用进 Q-1**（16 文件 / 54 处 `archi_graph_model_dir` / `graph/model` 字面量，删除函数后编译不过）；本相位不越权修改。 | 「旧引用落在禁止修改模块内时写进待决问题」。 |
| D-10 | **`archi_graph_*` 协议条目实际 3 条**（`archi_graph_rel_dir` / `archi_graph_model_rel_dir` / `archi_graph_model_dir`）：`archi_graph_dir` 从来就不在 `foundation/src/lib.i.rs` 的声明集里（§ 提案 1 所说「4 条契约条目」是 4 个函数的口语计数）。处置：协议删 3 条 + 实现删 4 函数 + 2 段名常量。 | 盘面实测（`lib.i.rs` 契约条目只 3 个 `archi_graph_*` op）。 |
| D-11 | **本轮不调 `archi_contract(action = "format")`**：协议改动全在头注释块之外，块内文本零手改（MUST NOT 手改条款照守）；`artifacts.unformatted` 24 份是 0.8.20（`api_gen` → `_api`）的存量，调 format 会连带重写 24 份无关文件（且与实现侧 `mod api_gen;` 仍不一致）。 | 工具面纪律：块内文本只经工具刷；存量不属本变更射程。 |
| D-12 | **`plan_relation_upsert` 新增关系的落点改 `element_path(root, from)`**（既有 `(from, to)` 仍走声明文件 `relation.file`）；签名不变。`dto::change_summary` 的模型目录源换 `archi_models_dir`（两处）；签名不变。 | 提案 8 / spec `desktop-archi-model`「写面自动寻址」。 |
| D-13 | **知识面一段化**：`archi_knowledge.rs::build` 后缀两段并成一段（只引 `<archi_models_rel_dir>`）；体量锚随动归 test-design（本相位不冻结字节数）。 | 提案 8；`archi_knowledge_test.rs` 的字节锚归测试面。 |
| D-14 | **`model_write_lock` 挂锁格**：`archi` 源会话与三相位（proposal / dev-design / code-analyze）不挂锁的判定**零改**；挂锁时恰一条规则 `**/{archi_models_rel_dir}/**`，拒串单模板（`session_lock_template` 四要素，② 改「架构模型与契约资产在本会话相位不可写」，③ 并入契约侧三条指路）；`contract_lock_template` 删。 | 提案 8；spec `desktop-write-protection`。 |
| D-15 | **测试面不进 `tasks.md` 的执行任务**：断言随动 / 锚重冻 / 跑测试归 test-design 与实现自查；`tasks.md` 只保留「测试面交接（非测试执行）」清单同步项（把测试文件位置登记进 test-design 输入清单）。`design.md` 变更清单仍登记测试文件位置（源码文件范围唯一权威）——两边以**同一批文件**对齐（`tests/**` 4 项与 `src/lib/ipc.test.ts` 均已入清单）。 | 回溯重做裁定；dev-design 不写测试任务纪律。 |
| D-16 | **函数级 op 面留白（不补 op 声明）**：「公共函数 / API」里 11 条「修改」条目——`parse_dir`（`parse/mod.i.rs`）、`ModelGraph.diagnostics`（`graph.i.rs`）、`change_summary`（`dto.i.rs`）、`apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete` / `plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete`（`edit/mod.i.rs`）、`assets_hash`（`drift/mod.i.rs`）——在协议文件里**无对应声明**（前四份 `trait Ops {}` 为空；drift 的 `trait Ops` 只有 3 条无关 op），登记为 **接口面留白 / 无可用契约**；本相位**不补**同名 op，这些协议本批零 diff。**原因**：① 子协议只钉类型面是 0.8.19 拆分第一波的既定债务（`config.json` 21 条 `apiRelationMismatch` 豁免记「子协议只钉类型面，函数级公开面未补 op 声明 … 待子协议补 op 声明 / 消费侧改具名导入后回收本条」），本变更「门禁零改动」「`config.json` 零改动」，不回收该债务；② 其中两条在结构上落不进现协议形态：`parse_dir` 的返回类型 `ParseOutcome` 协议副本在 `model.i.rs`、实现真身在 `model.rs`，是**两个 Rust 类型**（`trait Ops` 默认体 `super::parse_dir(root)` 过不了类型检查；契约 `use` 只许指向协议文件、不许指向实现模块），`ModelGraph.diagnostics` 是 `&self` 固有方法（`trait Ops` 只承载无接收者关联函数，转发不到声明副本 `ModelGraph` 上）；③ 删除条目 `apply_element_delete` 从无协议 op 可删（同属留白），`DeleteSet` 类型已从 `edit/mod.i.rs` 删（落位一致）。这 11 条的**签名与行为以实现文件为唯一事实**（`apply_*` 去 `Reorder` 返回、`plan_element_delete` 去 `cascade` 只在实现面）；同批**类型**修改（`ArchiDiagnosticKind` / `EditErrorKind` / `ElementSpec` / `WriteOutcome`）已落在协议（「已落盘」行）。 | 回溯 T14 裁定（对齐两侧的第二种出路：design 明写留白及原因）；`archi_check` 不因本裁定新增读数（改动前后协议零 diff） |

---

## 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 解析 | C1（`parse/mod.rs::parse_dir` 递归 `models/**/*.toml`、repo 相对路径字典序、不双扫）；`### 公共函数 / API` 的 `parse_dir` 行；tasks 阶段 3 |
| AC-2 诊断 14 值 | C1（`parse/toml.rs` 的 `multipleElementsInFile`；`graph.rs::diagnostics()` 八类固定序前两位）+ C2（`dto.rs` / `dto.i.rs` 的 `ArchiDiagnosticKind` 14 值）；tasks 阶段 3 / 4 / 5 |
| AC-3 写面自动寻址 | C3（`api::paths::element_path`、`edit/mod.rs` 的 `check_target` / `check_create`、`EditErrorKind::FqnInvalid`）；协议 `api/mod.i.rs` 的 `element_path` op；tasks 阶段 2 / 7 |
| AC-4 删除 | C3（`plan_element_delete` 去 `cascade`、`WriteOutcome{removed, write: None}`、`apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree` 退役、`DeleteHasRelations` 判据句）；tasks 阶段 7 / 8 |
| AC-5 布局序与表头 | C3（`edit/layout.rs` 只留 section 序、`Reorder` / `REORDER_BLOCKS_CAP` / LCS 零命中、`new_file_content` 表头 `# <FQN>`、`finish` 单趟）；tasks 阶段 7 |
| AC-6 错误面 | C3（`edit/messages.rs` 的 `EditErrorKind` 20 值、`ALL` 与 `criterion()` 同步、三旧值零命中）；protocol `edit/mod.i.rs`；tasks 阶段 7 |
| AC-7 布局 | C4（`foundation/src/layout/mod.rs` 删 4 函数 + 2 段名常量、`archi_models_*` 语义扩容、协议 3 条 `archi_graph_*` op 删）；tasks 阶段 1 / 2 |
| AC-8 drift | C5（`drift/mod.rs` 的 `model_files` / `model_hash` / `collect_assets`、`drift/report.rs` 注释「诊断十一类」→「十四类」）；tasks 阶段 6 |
| AC-9 锁面与知识 | C6（`archi_tool.rs` / `mount.rs` / `archi_knowledge.rs` / `archi-knowledge.md`）+ C7（`compose.rs` / `protect/reason.rs` / `preclose.rs`）；tasks 阶段 8 / 9 / 10 |
| AC-10 生成物与前端 | C8（`Desktop.GeneratedBindings` 重生成）；`packages/desktop/src/lib/ipc.test.ts` 登记于 `### 无归属`、`modelFile` 假数据在禁止修改模块 `Desktop.Views.Architecture`（Q-2）——归 test-design；tasks 阶段 11 |
| AC-11 节拍 | 对齐说明「节拍」行；本稿「数据模型 → 节拍」；tasks 阶段 12 / 13（版本 patch + 资产后补说明；零迁移器 / 零双扫 / 门禁零改动） |

---

## 架构组件 (Architecture Components)

### C1 · 解析收面与「文件即身份」两条图判据（`parse/mod.rs`、`parse/toml.rs`、`graph.rs`）

- **职责**：模型收面从「`graph/model/*.toml` 平铺」换成「`<archi_models_dir>/**/*.toml` 递归」；三条新诊断把「每元素一份 toml、路径 = FQN、出边住 `from` 的文件」变成机械可判的 halt 级不变量。
- **文件**：`crates/core/archi/src/parse/mod.rs`、`parse/toml.rs`、`graph.rs`。
- **依赖**：`foundation::layout::archi_models_dir`（parse 收集）/ `archi_models_rel_dir`（graph 期望路径派生——**兑现新边 `Graph → Foundation`**）；`crate::model` / `crate::dto::DiagnosticKind`。
- **技术**：
  - `parse_dir`：`fs::read_dir` 递归收集 `<archi_models_dir>` 下全部 `.toml`，按 **repo 相对路径**（`/` 归一）字典序；目录缺席 / 零个 `.toml` ⇒ 空模型零诊断（冷启动合法起点，不变）；单文件读失败仍 `syntaxError`；不双扫 `graph/model`。
  - `to_model`（`parse/toml.rs`）：单文件元素表 > 1 ⇒ `DiagnosticKind::MultipleElementsInFile`（位置取**第 2 个**元素表头，`message` 列全部 FQN）。
  - `graph.rs::diagnostics()` 固定八类输出序：`misfiled_element()` → `relation_not_owned()` → `orphan_hierarchy()` → `cycles()` → `depends_on_ancestor()` → `unknown_reference()` → `outside_path()` → `duplicate_path()`。
  - `misfiledElement`：`element.file != format!("{archi_models_rel_dir}/{dir}/{leaf}.toml")`（`dir` = FQN 段链去叶段，`/` 分隔；单段 FQN 期望 `models/<FQN>.toml`）⇒ 一条诊断（`file` = 元素声明文件，`line` = 元素表头行）。
  - `relationNotOwned`：`relation.file != element(from).file` ⇒ 一条诊断（`from` 缺席归 `unknownReference`，跳过）。两条都是 O(n) 单趟。

### C2 · 线面词汇 11 → 14（`dto.rs` / `dto.i.rs`）

- **职责**：诊断词表是线面封闭词汇（绑定文本源），新增三词必须同补 `as_str` / `ALL`（长度即红灯）。
- **文件**：`crates/core/archi/src/dto.rs`（真身）、`dto.i.rs`（协议，本相位已落盘）。
- **依赖**：`crate::dto::DiagnosticKind`（同一枚举真身）；`foundation::layout::archi_models_dir`（`change_summary`）；`specta::Type`（线面）。
- **技术**：`ArchiDiagnosticKind` 追加 `MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned`（新值置末，旧 11 值相对序不变）；线词 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned`；`ALL: [DiagnosticKind; 14]`；doc「封闭十一值：parser 免费五 + 自实现六」→「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」。`change_summary` 的模型目录源 `archi_graph_model_dir` → `archi_models_dir`；`ArchiDiagnostic.kind` 的 `serde_json::Value` 形状零改。

### C3 · 写面自动寻址 / 真删文件 / 瘦身（`api/paths.rs` + `edit/*`）

- **职责**：写回原语族去「多元素同文件」结构性复杂度：落点由 FQN 派生、删除 = 真删文件、规范化只留 section 序、表头恒 `# <FQN>`、错误面 20 值。
- **文件**：`crates/core/archi/src/api/paths.rs`（新增 `element_path`）、`edit/mod.rs`、`edit/layout.rs`、`edit/messages.rs`、`edit/mod.i.rs`（协议，已落盘）；`edit/warnings.rs` **零改动**（六条 warning 条件与词面与布局无关）。
- **依赖**：`crate::api::paths::{element_path, is_fqn, contract_path}`（`Edit → Api` 既有边）、`crate::parse::TomlParser`、`crate::drift::file_hash_of`、`crate::model` / `crate::graph::ModelGraph`（`Edit → Parse / Drift / Model / Graph` 既有边）；`toml_edit`。
- **技术**：
  - `element_path(root, fqn)`：`is_fqn` 闸 → `dir_segments`（去叶段）+ `leaf_name` + `.toml`；拼 `<archi_models_dir>/<段链>/<叶段>.toml`；与 `contract_path` 共用 `dir_segments` / `leaf_name`。`lib.rs` 出口 `pub use api::paths::{api_path, api_rel, element_path, is_fqn}`。
  - `ElementSpec` 去 `file` / `create`；`check_target` 两情形：既有 → `root.join(element.file)`；新建 → `element_path(root, fqn)`（`None` ⇒ `FqnInvalid`）；`check_create` 的 FqnInvalid = `is_fqn` ∧ 既有字符卫生。删 `is_single_model_file_name` / `TargetPlan.fresh` 依赖的 `create` 开关。
  - 删除：`plan_element_delete(root, fqn, expect)`；阻塞 = 子元素 ∪ 入边；`WriteOutcome { file, removed: true, write: None }`；`apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree` 删；残留多元素回落「重写删块」（写后重解析 `elements.len() == 0` 才 remove）。
  - `layout.rs`：`normalize(document) -> ()` 只留 section 序（元素区 → 关系区）；删 `Reorder` / `REORDER_BLOCKS_CAP` / LCS 最小移动 / 块归组（`minimal_moved` / `blocks_of` / `moved_root` / `slot` 一族）。
  - 表头：`new_file_content` 前置 `# <FQN>\n\n`（取 FQN，不取文件名）；`backfill_header_counts` / `header_block_end` / `digit_end` 删；`finish` 一趟自证（渲染 → 重解析）→ `verify` 回读。
  - `WriteOutcome`（协议 + 实现同形）：`{ file: PathBuf, removed: bool, write: Option<ModelWrite>, warnings, changed, created, relations, counts, model }`；`write_of` 只在写回臂；`recount` 留用于 `counts` / `model`。

### C4 · 布局族退役（`foundation/src/layout/mod.rs` + `lib.i.rs`）

- **职责**：`graph/` 与 `graph/model/` 整族退役；`archi_models_*` 语义扩容为「模型 + 契约同目录」。
- **文件**：`packages/desktop/src-tauri/crates/core/foundation/src/layout/mod.rs`、`lib.i.rs`（协议，已落盘）。
- **依赖**：无新增——只用 `std::path` 与本模块既有段名常量（退役的 `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 除外）。
- **技术**：删 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` 4 函数 + `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 2 常量；`archi_models_dir(root)` / `archi_models_rel_dir()` 返回值**不变**、doc 语义扩容；协议删 3 条 `archi_graph_*` op（`archi_graph_dir` 本无协议条目，D-10）并改 `archi_models_*` 的 doc。

### C5 · 漂移哈希收面（`drift/mod.rs` + `drift/report.rs`）

- **职责**：`modelHash` / `assetsHash` 的覆盖面随布局换面。
- **文件**：`crates/core/archi/src/drift/mod.rs`、`drift/report.rs`（注释级）。
- **依赖**：`foundation::layout::archi_models_dir`（`Drift → Foundation` 既有边）；`sha2::Sha256`（既有哈希单点 `hash_files`）。
- **技术**：`model_files(root)` 递归收集 `<archi_models_dir>/**/*.toml`、按 repo 相对路径字典序；`model_hash` 的 `hash_files` base 改用 `archi_models_dir`；`collect_assets` 的 keep 加 `.toml`（`models/` 下三类：`.toml` / `.md` / `.schema.json`）；`file_hash` / `file_hash_of` 零改；`report.rs` 模块头「诊断十一类」→「诊断十四类」。

### C6 · Agent 工具面与知识面（`infra/agent/src/**`）

- **职责**：`archi_element` / `archi_relation` 的参数面与响应面随写面换形；架构会话知识文本的目录方位与冷启动句。
- **文件**：`src/sdk/archi_tool.rs`、`sdk/mount.rs`、`archi_knowledge.rs`、`archi-knowledge.md`。
- **依赖**：`archi::edit::{ElementSpec, WriteOutcome, plan_element_delete}`（`AgentRuntime → Core.Archi.Edit` 既有边）、`archi::display`；`foundation::layout::archi_models_rel_dir`（`→ Core.Foundation` 既有边）；`sdk::atomic::write_atomic`（既有写盘单点）。
- **技术**：
  - `archi_tool.rs`：`ElementWriteInput` 删 `file` / `create` / `cascade`；`spec()` 同步；`delete` 臂调 `plan_element_delete(&root, &element, expect)`；`commit` 增 `outcome.removed` 分支（`evaluate_target` 照旧 → `fs::remove_file`；写回分支保留 `create_dir_all` + `atomic::write_atomic`）；响应删 `reordered`，删除臂 `hash: null`（`outcome.write` 的 `Option` 决定），`file` 恒在场（`archi::display(root, &outcome.file)`）；`removed` 可随响应出线（见 Q-5）。
  - `mount.rs`：`archi_element` 描述/参数删 `file` / `create` / `cascade` 三键（`action` 描述改「delete（删；只取 element / expect）」）；`archi_relation` 描述删「reordered」句；`WRITE_LIMITS.file` 退役；`archi_element` 描述删「cascade 只同一模型文件」与「reordered」两段。
  - `archi_knowledge.rs::build`：后缀两段并一段（只引 `archi_models_rel_dir`，`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）；不再调 `archi_graph_model_rel_dir`。
  - `archi-knowledge.md`：冷启动句「`archi_element(upsert, 单段 FQN, kind, file, create=true)`（首元素只能单段 FQN + 显式 `file`）」→「`archi_element(upsert, 单段 FQN, kind)`」；「模型声明目录为空」措辞随动。

### C7 · 相位锁与收口自检（`compose.rs`、`protect/reason.rs`、`preclose.rs`）

- **职责**：模型与契约同目录后，相位锁从两条规则并成一条、拒串从两份并成一份；收口 `touched` 前缀单条。
- **文件**：`crates/infra/agent/src/compose.rs`、`sdk/protect/reason.rs`、`sdk/preclose.rs`。
- **依赖**：`foundation::layout::archi_models_rel_dir`；`agent::SessionProtectRule`（既有相位锁类型）。
- **技术**：`model_write_lock` 挂锁格只出一条规则 `**/{archi_models_rel_dir}/**`（reason = `session_lock_template()`）；`SESSION_LOCK_TEMPLATE` 四要素照旧（事实串 / 政策 / 补救 / 不得绕过），② 改「架构模型与契约资产在本会话相位不可写」，③ 并入契约侧指路（契约对就改代码追上它 / 契约不可实现就停下说明冲突 / 或改用架构页会话直接维护）；`CONTRACT_LOCK_TEMPLATE` / `contract_lock_template` 删；`preclose.rs::touched` 前缀数组缩为单条 `format!("{}/", foundation::layout::archi_models_rel_dir())`。

### C8 · 生成物再生与前端夹具（`Desktop.GeneratedBindings`）

- **职责**：`ArchiDiagnosticKind` 14 值经 `bindings:export` 投影到 `bindings.ts` / `bindings.zod.ts`。
- **文件**：`packages/desktop/src/types/generated/bindings.ts`、`bindings.zod.ts`（重生成）；`bindings.zod.check.ts` 零改（手写件）。
- **依赖**：`cargo run -p export-bindings`（`Backend.Tools.ExportBindings`，specta 生成器）；前端 `src/lib/ipc` 的两张产物消费面（零改）。
- **技术**：`pnpm run bindings:export`（顺带 `bindings:zod-check`）；生成物零手改。前端长度锚（`src/lib/ipc.test.ts` 的 `toHaveLength(11)` → 14）与 `modelFile` 假数据属测试面（Q-2）。

### C9 · 包根出口面（`crates/core/archi/src/lib.rs`）

- **职责**：crate 根再导出随退役 / 新增名换面。
- **文件**：`crates/core/archi/src/lib.rs`、`lib_test.rs`（测试面）。
- **依赖**：`api::paths` / `edit`（同 crate 再导出源，既有边）。
- **技术**：`pub use edit::{…}` 删 `apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP`（其余写回原语保留）；`pub use api::paths::{api_path, api_rel, element_path, is_fqn}`；`lib.i.rs` **零改动**（协议 reexport 只有 `GeneratedFile`，无本变更条目）。

---

## 变更清单 (Change Inventory)

> **登记口径**：模块分组的一级身份是模型 FQN；`入口` / `覆盖` 取 `archi_detail` 读数（不手拼）。`*_test.rs` / `tests/**` 的「同批随动」行只登记**文件位置与机械随动面**；新增用例内容归 test-design，本清单不写。**契约资产**（协议 / 模块文档）同批改动已在本相位落盘（行内注明「**已落盘**」）；实现相位不再手改这几份。`### 禁止修改文件` 不进清单。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条，包住 15 个子元素）
- **修改意图**：`修改行为`（包根出口面随动：删退役名、增 `element_path`）

**新增文件**

<!-- 本组零新增源文件（`tests/corpus/**` 重排是既有文件换形，归测试面）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/lib.rs` | `pub use edit::{…}` 删 `apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP`（`DeleteSet` 在 `edit` 的出口连带）；`pub use api::paths::{api_path, api_rel, is_fqn}` 增 `element_path`；模块头 doc 措辞随动 | C9；AC-4 / AC-7 |
| `crates/core/archi/src/lib_test.rs` | 既有断言随动：出口面退役名零命中、`element_path` 在场 | 同批随动（测试面） |
| `crates/core/archi/tests/vocabulary_test.rs` | 词汇对拍随动：`DiagnosticKind::ALL` 14 值 + `as_str` 逐值、`EditErrorKind` 20 值、三词零命中旧值 | 同批随动（AC-2 / AC-6；测试面） |
| `crates/core/archi/tests/golden_test.rs`、`tests/corpus/**` | 语料换形：每元素一文（36 toml 中 23 个多元素需拆）、22 份含 `modelHash` 的 golden 重录面、新诊断金样落点（归 test-design） | 同批随动（AC-2；测试面） |
| `crates/core/archi/tests/perf.rs` | 300 元素 / 300 文件的阈值重测面（`archi_graph_model_dir` 引用随动） | 同批随动（测试面） |
| `crates/core/archi/src/lib.i.rs` | **零改动**：协议 reexport 只有 `GeneratedFile`（`#[allow(unused_imports)] pub use crate::api::api_gen::GeneratedFile;`），无本变更条目 | 说明：proposal「`lib.i.rs` 契约条目随动」实际无条目可动（D-10 同款盘面核对） |

### 模块 `Backend.Core.Archi.Api`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/api/`
- **修改意图**：`新增行为`（`api::paths` 新增 `element_path` 单点）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/api/paths.rs` | 新增 `element_path(root: &Path, fqn: &str) -> Option<PathBuf>`（`is_fqn` 闸 → `dir_segments` 去叶段 + `leaf_name` + `.toml`；与 `contract_path` 共用子件）；模块 doc 记该单点 | C3；AC-3 |
| `crates/core/archi/src/api/mod.i.rs` | **协议（已落盘）**：`trait Ops` 增 `element_path`（`super::paths::element_path(root, fqn)` 转发，`&std::path::Path` → `Option<std::path::PathBuf>`） | 契约与 `design.md` 同批一致（D-2） |
| `crates/core/archi/src/api/mod.rs` | 模块头注释 `拓扑在 graph/model/*.toml` → `models/**/<叶段>.toml`（文案级，零行为） | 术语随动 |
| `crates/core/archi/src/api/paths_test.rs` | 既有断言随动（`element_path` 的新用例归 test-design） | 同批随动（测试面） |
| `crates/core/archi/src/api/mod_test.rs`、`api/check_test.rs`、`api/extract/mod_test.rs` | 夹具里 `graph/model` 路径与 `archi_graph_model_dir` 引用随动 | 同批随动（测试面） |

### 模块 `Backend.Core.Archi.Parse`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/parse/mod.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/parse/`
- **修改意图**：`修改行为`（收面换递归、`multipleElementsInFile` 新诊断）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/parse/mod.rs` | `parse_dir` 改递归扫 `<archi_models_dir>/**/*.toml`（repo 相对路径字典序，`/` 归一）；`use foundation::layout::archi_graph_model_dir` → `archi_models_dir`；模块 doc 随动 | C1；AC-1 |
| `crates/core/archi/src/parse/toml.rs` | `to_model`：单文件元素表 > 1 ⇒ `DiagnosticKind::MultipleElementsInFile`（第 2 个元素表头位置、`message` 列全部 FQN） | C1；AC-2 |
| `crates/core/archi/src/parse/mod_test.rs` | 既有夹具随动（递归收面、`models/**` 路径、目录缺席 / 零 toml 两态不变） | 同批随动（测试面） |
| `crates/core/archi/src/parse/toml_test.rs` | 既有断言随动（`multipleElementsInFile` 的新用例归 test-design） | 同批随动（测试面） |
| `crates/core/archi/src/parse/mod.i.rs` | **零改动**（类型面不变；函数级 op 面留白——`trait Ops {}` 为 0.8.19 拆分第一波既有债务，`parse_dir` 无 op 声明，**接口面留白 / 无可用契约**，D-16） | — |

### 模块 `Backend.Core.Archi.Graph`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/graph.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/graph.rs`、`./packages/desktop/src-tauri/crates/core/archi/src/graph_test.rs`
- **修改意图**：`修改行为`（`diagnostics()` 八类固定序 + 两条声明位置判据）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/graph.rs` | `diagnostics()` 增 `misfiled_element()` + `relation_not_owned()` 并居输出序前两位，后六类原序；期望路径经 `foundation::layout::archi_models_rel_dir` 派生（**兑现 `Graph → Foundation` 新边**，补 `use foundation::layout::archi_models_rel_dir`） | C1；AC-2；清 `unfulfilledDeclaration` |
| `crates/core/archi/src/graph_test.rs` | helper 的 `file` 由 FQN 派生（`element(fqn)` 单点）；56 处 `.diagnostics()` 调用面既有断言随动（两条新诊断的新用例归 test-design） | 同批随动（测试面） |
| `crates/core/archi/src/graph.i.rs` | **零改动**（类型面不变；函数级 op 面留白——`trait Ops {}`，`ModelGraph.diagnostics` 无 op 声明，**接口面留白 / 无可用契约**，D-16） | — |

### 模块 `Backend.Core.Archi.Dto`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/dto.rs`、`./packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`
- **修改意图**：`修改行为`（封闭词汇 11 → 14；`change_summary` 目录源换面）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/dto.rs` | `ArchiDiagnosticKind` +3 变体（置末）、`as_str` +3 线词、`ALL: [DiagnosticKind; 14]`、doc 十一→十四；`change_summary` 两处 `archi_graph_model_dir` → `archi_models_dir` | C2；AC-2 / AC-7 |
| `crates/core/archi/src/dto.i.rs` | **协议（已落盘）**：同 3 变体 + doc「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」；函数级 `change_summary` 无 op 声明（**接口面留白 / 无可用契约**，D-16） | 契约同批一致 |
| `crates/core/archi/src/dto_test.rs` | 既有断言随动（14 值 / 线词 / `change_summary` 夹具） | 同批随动（测试面） |

### 模块 `Backend.Core.Archi.Edit`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/edit/`
- **修改意图**：`修改行为`（本变更最大面：自动寻址 / 真删文件 / cascade 退役 / layout 瘦身 / `EditErrorKind` 20 / 表头 FQN / `DeleteSet` 退役）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/edit/mod.rs` | `ElementSpec` 去 `file` / `create`；`check_target` 两情形（既有 `element.file` / 新建 `element_path`）；`check_create` 的 `FqnInvalid` 接 `is_fqn`；`is_single_model_file_name` 删；`plan_element_delete(root, fqn, expect)` 去 `cascade`、阻塞 = 子元素 ∪ 入边；删 `apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree`；`WriteOutcome { file, removed, write: Option<ModelWrite> }`（去 `reordered`）；`new_file_content` 表头 `# <FQN>`；删 `backfill_header_counts` / `header_block_end` / `digit_end`；`finish` 单趟；`plan_relation_upsert` 新关系落 `element_path(from)`；`apply_*` 返回 `Result<String, EditError>`；删 `check_inline_relations` 的 `RelationOwnedElsewhere` 臂；`use foundation::layout::archi_graph_model_dir` → 删除（改走 `api::paths::element_path`）；模块头 doc 全换 | C3；AC-3 / AC-4 / AC-5；提案 4–7 |
| `crates/core/archi/src/edit/layout.rs` | `normalize(document) -> ()` 只留 section 序；删 `Reorder` / `REORDER_BLOCKS_CAP` / `Reorder::of` / `minimal_moved` / `blocks_of` / `moved_root` / `Slot` 一类最小移动件 | C3；AC-5 |
| `crates/core/archi/src/edit/messages.rs` | `EditErrorKind` 23 → 20（删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`）、`ALL: [EditErrorKind; 20]`、`criterion()` 同步、`DeleteHasRelations` 判据句改「元素仍被入边引用，拒绝删除」、`FqnInvalid` doc 补 `is_fqn` | C3；AC-6 |
| `crates/core/archi/src/edit/mod.i.rs` | **协议（已落盘）**：删 `DeleteSet` / `Reorder`；`EditErrorKind` 20 值；`ElementSpec` 去 `file` / `create`；`WriteOutcome` 换形（`file: PathBuf` / `removed` / `write: Option<ModelWrite>` / 去 `reordered`）；函数级 `apply_*` / `plan_*` 无 op 声明（**接口面留白 / 无可用契约**，D-16） | 契约同批一致 |
| `crates/core/archi/src/edit/warnings.rs` | **零改动**（六条 warning 的条件与词面与布局无关） | — |
| `crates/core/archi/src/edit/mod_test.rs` | 既有断言随动：`plan_*` 无 `file` / `create` / `cascade` 参数、path 派生寻址、真删文件、残留回落、`WriteOutcome` 形状 | 同批随动（测试面） |
| `crates/core/archi/src/edit/layout_test.rs` | 既有断言随动（只留 section 序；`Reorder` 相关用例删） | 同批随动（测试面） |
| `crates/core/archi/src/edit/messages_test.rs` | 既有断言随动（20 值、`criterion()` 对拍、三旧词零命中） | 同批随动（测试面） |
| `crates/core/archi/src/edit/warnings_test.rs` | **零改动**（warnings 面不变） | — |

### 模块 `Backend.Core.Archi.Drift`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/src/drift/`
- **修改意图**：`修改行为`（`model_files` / `model_hash` / `assets_hash` 收面换 `models/**/*.toml`）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/drift/mod.rs` | `model_files(root)` 递归 `<archi_models_dir>/**/*.toml`（repo 相对路径字典序）；`model_hash` 的 `hash_files` base 换 `archi_models_dir`；`collect_assets` keep 加 `.toml`；模块内 doc 的 `graph/model` 措辞换 `models/**` | C5；AC-8 |
| `crates/core/archi/src/drift/report.rs` | 模块头注释「诊断十一类」→「诊断十四类」（文案级，零行为） | 术语随动（AC-2 / AC-6 同批） |
| `crates/core/archi/src/drift/mod.i.rs` | **零改动**（`trait Ops` 只有 3 条既有无关 op：`load_config` / `drift_fix_scope` / `api_fix_scope`；`assets_hash` 无 op 声明，**接口面留白 / 无可用契约**，D-16） | — |
| `crates/core/archi/src/drift/mod_test.rs`、`drift/report_test.rs`、`drift/config_test.rs`、`drift/fact_test.rs` | 既有断言随动（模型路径夹具换 `models/**`、`ALL` 14 值） | 同批随动（测试面） |

### 模块 `Backend.Core.Foundation`

- **入口**：`packages/desktop/src-tauri/crates/core/foundation/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/foundation/`
- **修改意图**：`修改行为`（`archi_graph_*` 整族退役、`archi_models_*` 语义扩容）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/foundation/src/layout/mod.rs` | 删 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` 4 函数 + `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 2 常量；`archi_models_dir` / `archi_models_rel_dir` doc 语义扩容（返回值逐字不变） | C4；AC-7 |
| `crates/core/foundation/src/lib.i.rs` | **协议（已落盘）**：删 3 条 `archi_graph_*` op（+ 转发实现体）；`archi_models_dir` / `archi_models_rel_dir` doc 换成语义扩容版 | 契约同批一致（D-10） |
| `crates/core/foundation/src/layout/mod_test.rs` | 既有断言随动（删 `archi_graph_*` 断言；`archi_models_*` 不变） | 同批随动（测试面） |

### 模块 `Backend.Infra.AgentRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：`修改行为`（工具参数 / 响应面、知识面、相位锁、收口自检）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/agent/src/sdk/archi_tool.rs` | `ElementWriteInput` 删 `file` / `create` / `cascade` 与其解析；`spec()` 同步；`delete` 臂调 `plan_element_delete(&self.root, &element, expect)`；`commit` 增 `outcome.removed` 分支（`evaluate_target` → `fs::remove_file`）；响应删 `reordered`；删除臂 `hash: null`（`outcome.write` 为 `None`）、`file` 恒在场（`archi::display(root, &outcome.file)`）、`removed` 出线；`element_response` / `relation_response` 的 `file` 源改 `outcome.file` | C6；AC-4 / AC-9 |
| `crates/infra/agent/src/sdk/mount.rs` | `archi_element` 参数删 `file` / `create` / `cascade` 三键、`action` 描述改「delete（删；只取 element / expect）」；描述面删 cascade / reordered 两段；`archi_relation` 描述删 reordered 句；`WRITE_LIMITS.file` 退役 | C6；AC-9 |
| `crates/infra/agent/src/archi_knowledge.rs` | `build` 后缀两段并一段（只引 `archi_models_rel_dir`：`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）；不再调 `archi_graph_model_rel_dir` | C6；AC-9 |
| `crates/infra/agent/src/archi-knowledge.md` | 冷启动句改「`archi_element(upsert, 单段 FQN, kind)`」（去 `file` / `create=true` 与「首元素只能单段 FQN + 显式 `file`」）；「模型声明目录为空」措辞随动 | C6；AC-9（体量锚随动归 test-design） |
| `crates/infra/agent/src/compose.rs` | `model_write_lock` 两条 protect rule 并为一条 `**/{archi_models_rel_dir}/**`（`session_lock_template()`）；doc「锁面恰两条」段更新 | C7；AC-9 |
| `crates/infra/agent/src/sdk/protect/reason.rs` | `SESSION_LOCK_TEMPLATE` ② 改「架构模型与契约资产在本会话相位不可写」、③ 并入契约侧三条指路；删 `CONTRACT_LOCK_TEMPLATE` 与 `contract_lock_template()` | C7；AC-9 |
| `crates/infra/agent/src/sdk/preclose.rs` | `touched` 前缀数组缩为单条 `format!("{}/", foundation::layout::archi_models_rel_dir())` | C7；AC-9 |
| `crates/infra/agent/src/archi_knowledge_test.rs`、`compose_test.rs`、`sdk/archi_tool_test.rs`、`sdk/mount_test.rs`、`sdk/preclose_test.rs`、`sdk/protect/reason_test.rs`、`sdk/protect/mod_test.rs`、`sdk/protect/rules_test.rs`、`sdk/loop_test.rs`、`sdk/runner_test.rs`、`sdk/archi_drift_view_test.rs` | 既有断言随动（参数面 / 响应键 / 挂锁格数 / 拒串模板 / 单前缀 / 知识段体量锚——归 test-design） | 同批随动（测试面，AC-9 / AC-10） |

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`；`archi_detail` 的 `resolvedEntry` = `disabled`）
- **覆盖**：`./packages/desktop/src/types/generated/`
- **修改意图**：`修改行为`（生成物随 `ArchiDiagnosticKind` 14 值重生成）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | `pnpm run bindings:export` 重生成（`ArchiDiagnosticKind` 14 值） | C8；AC-10（零手改） |
| `packages/desktop/src/types/generated/bindings.zod.ts` | 同上（zod 枚举 14 值） | C8；AC-10 |
| `packages/desktop/src/types/generated/bindings.zod.check.ts` | **零改动**（手写件，判据是能编译） | — |

**接口面**：`api = "none"` —— 显式无协议面（生成物零协议，MUST NOT 补写 `.i.*`）。

### 无归属

| 路径 | 本相位动作 | 原因 |
|---|---|---|
| `.dev-team/architecture/graph/model/02-backend-core.toml` | proposal 相位已改（新增 `[[relation]] Graph → Foundation`）；本相位零改 | 模型声明文件：`archi_resolve` 归属 = `null`（不在任何元素 `path` 覆盖内；`path` 不把模型声明目录算进去）——无需在本清单的文件分组里挂靠 |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | **已落盘**（本相位）：`<架构域>/graph/model/*.toml` → `models/**/<叶段>.toml`、结构诊断十一 → 十四类；补「文件即身份」两条停摆判据一句 | 契约资产（模块文档）：不属任何元素 `path` 覆盖（`models/**` 全模型无元素覆盖） |
| `.dev-team/architecture/models/Backend/Core/Archi/Api.md` | **已落盘**（本相位）：共识补 `element_path` 是元素模型文件的唯一派生点 | 同上 |
| `.dev-team/architecture/models/Backend/Core/Archi/Parse.md` | **已落盘**（本相位）：目录由 `archi_models_dir` 递归、十四类诊断（parse 自实现一：`multipleElementsInFile`） | 同上 |
| `.dev-team/architecture/models/Backend/Core/Archi/Graph.md` | **已落盘**（本相位）：补前置两条声明位置判据 `misfiledElement` / `relationNotOwned` | 同上 |
| `.dev-team/architecture/models/Backend/Core/Archi/Edit.md` | **已落盘**（本相位）：自证链去「表头计数回填」、删 cascade / `REORDER_BLOCKS_CAP` 两句、补自动寻址 / 真删文件共识 | 同上 |
| `.dev-team/architecture/models/Backend/Core/Archi/Drift.md` | **已落盘**（本相位）：哈希覆盖面改 `models/**/*.toml`（模型）/ `models/**/*.{md,schema.json}`（资产） | 同上 |
| `.dev-team/architecture/models/Backend/Core/Archi/Model.md` | **已落盘**（本相位）：模块内共识「结构诊断的十一个类别」→「十四个类别」（`ArchiDiagnosticKind` 11→14 同批）；归属元素 `Backend.Core.Archi.Model` 的 doc 资产（`archi_detail` 的 `assets.doc.path` 读数） | 契约资产（模块文档）：不属任何元素 `path` 覆盖（`models/**` 全模型无元素覆盖）；归属元素 `Backend.Core.Archi.Model` 不在 `### 涉及模块` 九组内（doc 措辞随动，零代码面） |
| `.dev-team/architecture/models/Backend/Core/Foundation.md` | **已落盘**（本相位）：目录名清单去 `graph` / `model`；「架构域的五层目录」措辞随动 | 同上 |
| `.dev-team/architecture/models/Backend/Infra/AgentRuntime.md` | **已落盘**（本相位）：共识补写面寻址 / 删除 / 单锁面一句 | 同上 |
| `packages/desktop/src/lib/ipc.test.ts` | 测试面（归 test-design）：`ArchiDiagnosticKind` 长度锚 `toHaveLength(11)` → 14（AC-10 / Q-2）——只登记位置与随动面，本清单不写用例 | 归属元素 `Desktop`（`archi_resolve`：via path、matched `packages/desktop/src`），`Desktop` 不在 `### 涉及模块` 九组内；测试文件（扫描排除 `**/*.test.ts`） |
| `packages/desktop/package.json` | 实现相位：`version` patch +1 → `"0.8.22"`（`"0.8.20"` 起；`"0.8.21"` 被 master 的 app 版本段特性占用后顺延一档） | `archi_resolve` 归属 = `null`（不在任何元素 `path` 覆盖内） |

### 禁止修改文件

> 由 `### 禁止修改模块` 经 `archi_detail` 覆盖读数翻译而来；**不进变更清单**。越界需求进 `待决问题`（Q-1）。

| 模块 FQN | 覆盖读数 → 文件 |
|---|---|
| `Backend.Core.Archi.Scan` | `./packages/desktop/src-tauri/crates/core/archi/src/scan/`（11 文件：`exclude.rs` / `exclude_test.rs` / `mod.i.rs` / `mod.rs` / `mod_test.rs` / `owner.rs` / `owner_test.rs` / `rust.rs` / `rust_test.rs` / `ts.rs` / `ts_test.rs`） |
| `Backend.Core.Archi.Resolve` | `crates/core/archi/src/resolve.rs`、`resolve_test.rs` |
| `Backend.Core.Archi.Trace` | `crates/core/archi/src/trace.rs`、`trace_test.rs` |
| `Backend.Core.Archi.Search` | `crates/core/archi/src/search.rs`、`search_test.rs` |
| `Backend.Core.Archi.Suggest` | `crates/core/archi/src/suggest.rs`、`suggest_test.rs` |
| `Backend.Core.Archi.Relation` | `crates/core/archi/src/relation.rs`、`relation_test.rs` |
| `Backend.Core.Archi.Tree` | `crates/core/archi/src/tree.rs`、`tree_test.rs` |
| `Backend.Core.Archi.Diff` | `crates/core/archi/src/diff.rs`、`diff_test.rs` |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/`（51 文件，含 `commands/archi/mod.rs` 的七 IPC 命令面与 `lib.i.rs`） |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/`（10 文件） |
| `Desktop.Views.Architecture` | `./packages/desktop/src/views/architecture/`（55 文件） |

### 公共函数 / API

> **接口面留白 / 无可用契约（D-16）**：下表 `parse_dir`、`ModelGraph.diagnostics`、`change_summary`、`apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete`、`plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete`、`assets_hash` 共 11 条「修改」条目在协议文件里**无对应声明**：`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` 的 `trait Ops {}` 为空（本批零 diff），`drift/mod.i.rs` 的 `trait Ops` 只有 3 条无关 op（`load_config` / `drift_fix_scope` / `api_fix_scope`）。**原因**：① 子协议只钉类型面是 0.8.19 拆分第一波的既定债务（`config.json` 21 条 `apiRelationMismatch` 豁免记「子协议只钉类型面，函数级公开面未补 op 声明 … 待子协议补 op 声明后回收本条」），本变更「门禁零改动 / `config.json` 零改动」不回收；② 其中两条在结构上落不进现协议形态——`parse_dir` 返回的 `ParseOutcome` 协议副本在 `model.i.rs`、实现真身在 `model.rs`，是**两个 Rust 类型**（`trait Ops` 默认体 `super::parse_dir(root)` 过不了类型检查；契约 `use` 只许指向协议文件、不许指向实现模块），`ModelGraph.diagnostics` 是 `&self` 固有方法（`trait Ops` 只承载无接收者关联函数，转发不到声明副本 `ModelGraph` 上）；③ 删除条目 `apply_element_delete` 从无协议 op 可删（同属留白），`DeleteSet` 类型已从 `edit/mod.i.rs` 删（落位一致）。这 11 条的**签名与行为以实现文件为唯一事实**；同批协议文件里改的只有类型面与 `element_path` / `archi_models_*` / `archi_graph_*` 的 op 面（「已落盘」行）。

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `element_path` | `crates/core/archi/src/api/paths.rs` | 新增 | `pub fn element_path(root: &Path, fqn: &str) -> Option<PathBuf>` | `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`；`is_fqn` 不过 → `None`；与 `contract_path` 共用 `dir_segments` / `leaf_name`。协议 op 同形（D-2）。契约：`api/mod.i.rs`（**已落盘**） |
| `parse_dir` | `crates/core/archi/src/parse/mod.rs` | 修改 | `pub fn parse_dir(root: &Path) -> ParseOutcome` | 递归 `<archi_models_dir>/**/*.toml`（repo 相对路径字典序）；不双扫 `graph/model`；目录缺席 / 零 toml → 空模型零诊断。签名不变。契约：**接口面留白 / 无可用契约**（D-16）——`parse/mod.i.rs` `trait Ops {}`，无 op 声明 |
| `ModelGraph.diagnostics` | `crates/core/archi/src/graph.rs` | 修改 | `pub fn diagnostics(&self) -> Vec<Diagnostic>` | 八类固定序：`misfiledElement` → `relationNotOwned` → `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` → `outsidePath` → `duplicatePath`。契约：**接口面留白 / 无可用契约**（D-16）——`graph.i.rs` `trait Ops {}`（`&self` 固有方法无协议落点） |
| `change_summary` | `crates/core/archi/src/dto.rs` | 修改 | `pub fn change_summary(main_root: &Path, next_root: &Path) -> Result<Option<ArchiChangeSummary>, String>` | 模型目录源 `archi_graph_model_dir` → `archi_models_dir`（两侧）；签名不变。契约：**接口面留白 / 无可用契约**（D-16）——`dto.i.rs` `trait Ops {}` |
| `apply_element_spec` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn apply_element_spec(source: &str, spec: &ElementSpec) -> Result<String, EditError>` | 返回值去 `Reorder`。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `apply_relation_upsert` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn apply_relation_upsert(source: &str, from: &str, to: &str, desc: Option<Option<&str>>, apis: Option<&[String]>, types: Option<&[String]>) -> Result<String, EditError>` | 返回值去 `Reorder`。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `apply_relation_delete` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn apply_relation_delete(source: &str, from: &str, to: &str) -> Result<String, EditError>` | 返回值去 `Reorder`。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `apply_element_delete` | `crates/core/archi/src/edit/mod.rs` | 删除 | `pub fn apply_element_delete(source: &str, set: &DeleteSet) -> Result<(String, Reorder), EditError>` | 整件退役（`DeleteSet` 连带）；从无协议 op 可删（同属 D-16 留白） |
| `plan_element_upsert` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn plan_element_upsert(root: &Path, spec: &ElementSpec) -> Result<WriteOutcome, EditError>` | 新建落 `element_path(root, fqn)`；既有落 `element.file`；无 `file` / `create` 前置。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `plan_element_delete` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn plan_element_delete(root: &Path, fqn: &str, expect: Option<&str>) -> Result<WriteOutcome, EditError>` | 去 `cascade` 参数；阻塞 = 子元素 ∪ 入边；真删文件（`removed: true`、`write: None`）；残留多元素回落重写删块；不删空目录。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `plan_relation_upsert` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn plan_relation_upsert(root: &Path, from: &str, to: &str, desc: Option<Option<&str>>, apis: Option<&[String]>, types: Option<&[String]>, expect: Option<&str>) -> Result<WriteOutcome, EditError>` | 新增关系落 `element_path(root, from)`；既有 `(from, to)` 走声明文件；签名不变。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `plan_relation_delete` | `crates/core/archi/src/edit/mod.rs` | 修改 | `pub fn plan_relation_delete(root: &Path, from: &str, to: &str, expect: Option<&str>) -> Result<WriteOutcome, EditError>` | 落点 = 既有 `(from, to)` 声明文件；签名不变。契约：**接口面留白 / 无可用契约**（D-16）——`edit/mod.i.rs` `trait Ops {}` |
| `assets_hash` | `crates/core/archi/src/drift/mod.rs` | 修改 | `pub fn assets_hash(root: &Path) -> String` | 覆盖面加 `.toml`：`models/**/*.toml` + `models/**/*.md` + `models/**/*.schema.json`。契约：**接口面留白 / 无可用契约**（D-16）——`drift/mod.i.rs` 的 `trait Ops` 只有 3 条无关 op |
| `archi_models_dir` | `crates/core/foundation/src/layout/mod.rs` | 修改（语义） | `pub fn archi_models_dir(root: &Path) -> PathBuf` | 返回值不变；语义扩容「模型 + 契约同目录」。契约：`foundation/src/lib.i.rs` doc（**已落盘**） |
| `archi_models_rel_dir` | `crates/core/foundation/src/layout/mod.rs` | 修改（语义） | `pub fn archi_models_rel_dir() -> String` | 同上 |
| `archi_graph_dir` | `crates/core/foundation/src/layout/mod.rs` | 删除 | `pub fn archi_graph_dir(root: &Path) -> PathBuf` | 整族退役（`graph/`） |
| `archi_graph_model_dir` | `crates/core/foundation/src/layout/mod.rs` | 删除 | `pub fn archi_graph_model_dir(root: &Path) -> PathBuf` | 整族退役（`graph/model/`） |
| `archi_graph_rel_dir` | `crates/core/foundation/src/layout/mod.rs` | 删除 | `pub fn archi_graph_rel_dir() -> String` | 整族退役 |
| `archi_graph_model_rel_dir` | `crates/core/foundation/src/layout/mod.rs` | 删除 | `pub fn archi_graph_model_rel_dir() -> String` | 整族退役 |

**工具面（agent tool，本变更的对外 API 面）**

| 面 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `archi_element` 参数面 | `crates/infra/agent/src/sdk/mount.rs` | 修改 | 删 `file` / `create` / `cascade` 三键；`action = delete` 只取 `element` / `expect`；`action = upsert` 由 FQN 自动寻址 |
| `archi_element` 响应面 | `crates/infra/agent/src/sdk/archi_tool.rs` | 修改 | 删 `reordered`；删除臂 `hash: null`、`removed: true`、`file` 恒在场；写回臂 `hash` 照旧 |
| `archi_relation` 参数面 / 响应面 | `crates/infra/agent/src/sdk/archi_tool.rs` / `mount.rs` | 修改（响应面） | 删 `reordered`；参数面零变 |

> **接口面留白 / 无可用契约（D-16 同款）**：工具面三行是 JSON-schema 面的工具定义（名字 / 描述 / 参数原文在 `sdk/mount.rs` 与 `sdk/archi_tool.rs`），不属 `infra/agent/src/lib.i.rs` 的 Rust 协议声明（该协议 9 op 为 `catalog` / `parse_model_spec` / `compose_turn` / `tool_surface` / `write_atomic` / `init_engine_log` / `append_engine_log` / `install_engine_panic_hook` / `session_query`，本批零 diff）——工具面在协议里没有 op / 具名类型落点，改动只在 `mount.rs` / `archi_tool.rs` 的实现面。

### 类型定义

| 类型 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `ArchiDiagnosticKind` | `crates/core/archi/src/dto.rs`（真身）+ `dto.i.rs`（协议，**已落盘**） | 修改 | 11 → 14：追加 `MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned`（新值置末）；线词 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned`；`ALL: [DiagnosticKind; 14]`；doc 十四值 |
| `EditErrorKind` | `crates/core/archi/src/edit/messages.rs`（真身）+ `edit/mod.i.rs`（协议，**已落盘**） | 修改 | 23 → 20：删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`；`DeleteHasRelations` 判据句改「元素仍被入边引用，拒绝删除」；`FqnInvalid` doc 补 `is_fqn` 闸 |
| `ElementSpec` | `crates/core/archi/src/edit/mod.rs` + `edit/mod.i.rs`（协议，**已落盘**） | 修改 | 删 `file: Option<String>`、`create: bool` 两字段 |
| `WriteOutcome` | `crates/core/archi/src/edit/mod.rs` + `edit/mod.i.rs`（协议，**已落盘**） | 修改 | `{ file: PathBuf, removed: bool, write: Option<ModelWrite>, warnings: Vec<EditWarning>, changed: Vec<String>, created: bool, relations: RelationTally, counts: WriteCounts, model: WriteCounts }`；删 `reordered: Reorder` |
| `Reorder` | `crates/core/archi/src/edit/layout.rs` + `edit/mod.i.rs`（协议，**已落盘**） | 删除 | 与 `REORDER_BLOCKS_CAP` 同删 |
| `DeleteSet` | `crates/core/archi/src/edit/mod.rs` + `edit/mod.i.rs`（协议，**已落盘**） | 删除 | 与 `DeleteSet::of` 同删 |

### 配置

<!-- 本变更零新增 / 零修改配置键：无新环境变量、无新 config 键、无 schema 镜像改动（config.schema.json 零改）。以下为不涉改的说明行，无子表。 -->

- `.dev-team/architecture/config.json`：**零改动**（门禁零改动；契约先行窗口的 3 条 apiErrors + 1 条 apiUndeclared 不新增 `ignore`——见 D-8 / Q-3）。
- 模型 TOML 键面：`[element."<FQN>"]` 与 `[[relation]]` 原样不变（`ELEMENT_FIELD_NAMES` 七项零改）；「文件级 `NN-<域>.toml` 序号」约定随布局退役（不是配置键）。

---

## 数据模型 (Data Model)

### 模型声明布局（磁盘事实）

- **路径**：`<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（如 `.dev-team/architecture/models/Backend/Core/Archi.toml`），与 `<叶段>.md` 同目录并排；单段 FQN 期望 `models/<FQN>.toml`。派生单点 `api::paths::element_path(root, fqn)`。
- **文件内容**：`[element."<FQN>"]` 定义 + 以该元素为 `from` 的全部 `[[relation]]`（出边住 `from` 自己的文件；`from` 隐式 = 该文件元素）。
- **表头**：新文件恒 `# <FQN>` 一行（无括号、无计数）；存量文件里既有的 `# NN-<域>（N 元素 / M 关系）` 成为惰性注释（不改不删）。
- **节序**：元素区（`[element.…]`）恒在关系区（`[[relation]]`）之前；`layout::normalize` 只守这一条；同层相对序与块内字节（键序 / decor / 注释 / 空行）逐字保留。
- **不变量（halt 级，任一违反即全图停摆）**：每文件恰 1 个元素（`multipleElementsInFile`）；`element.file` = 路径派生路径（`misfiledElement`）；`relation.file` = `from` 元素文件（`relationNotOwned`）。
- **登记（模型 TOML）**：`Graph → Foundation` 新边已落盘（proposal 相位，`apis` 留空）；`relation.apis` 名单与实现同批定稿（D-8）。

### 线面词汇

- `ArchiDiagnosticKind`：14 值（旧 11 + 置末 3 新词）；`EditErrorKind`：20 值（删 3 旧词）；`ArchiDriftKind` / `ArchiApiFindingKind` / `status` 五值等零改动。
- `WriteOutcome`（协议 + 实现同形）：`{ file, removed, write: Option<ModelWrite>, warnings, changed, created, relations, counts, model }`；`ModelWrite { file, content, hash }` 三元组逐字不变。

### 协议文件（本相位已落盘）

| 协议 | 改动 |
|---|---|
| `crates/core/archi/src/edit/mod.i.rs` | 删 `DeleteSet` / `Reorder`；`EditErrorKind` 23 → 20；`ElementSpec` 去 `file` / `create`；`WriteOutcome` 换形（`file` / `removed` / `write: Option<ModelWrite>` / 去 `reordered`） |
| `crates/core/archi/src/dto.i.rs` | `ArchiDiagnosticKind` +3 变体 + doc 十四值 |
| `crates/core/archi/src/api/mod.i.rs` | `trait Ops` 增 `element_path`（`fn element_path(root: &std::path::Path, fqn: &str) -> Option<std::path::PathBuf>`，默认体转发 `super::paths::element_path`） |
| `crates/core/foundation/src/lib.i.rs` | 删 3 条 `archi_graph_*` op（含转发体）；`archi_models_dir` / `archi_models_rel_dir` doc 语义扩容 |

**未落协议面的函数级条目（接口面留白 / 无可用契约，D-16）**：`parse_dir` / `ModelGraph.diagnostics` / `change_summary` / `apply_*`·`plan_*` 7 项 / `assets_hash` 共 11 条「修改」条目在协议里**没有** op 声明——`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` 的 `trait Ops {}` 与本批零 diff，`drift/mod.i.rs` 只有 3 条既有无关 op（`load_config` / `drift_fix_scope` / `api_fix_scope`）。原因：0.8.19 拆分第一波的既定债务（子协议只钉类型面，`config.json` 21 条 `apiRelationMismatch` 豁免）+ `parse_dir` 的返回类型协议副本 / 实现真身是两个 Rust 类型 + `ModelGraph.diagnostics` 是 `&self` 固有方法；依据见 D-16。这 11 条的**签名与行为以实现文件为唯一事实**。

### 持久化与节拍

- 无数据库、无新存储：文件即真相；写盘单点仍是 `infra/archi` 的原子写（写回分支 `create_dir_all` + `write_atomic`；删除分支 `fs::remove_file`）。
- **节拍（AC-11）**：代码一步切到 `models/**/*.toml`（无迁移器、无双扫、无兼容分支）；仓库自身资产（每元素 toml 重排 + `Desktop` 两条错位 relation 归位到 `Desktop.toml` + `git rm graph/model`）在变更之后的**单独变更**人工完成；其间 `archi_check` / `archi_drift` 对自身跑得空模型（零元素零诊断）——是节拍而非 bug；旧版 app 在资产迁移后读不到新位置（无过渡期的既定代价）。

---

## 依赖 (Dependencies)

| 类别 | 项 | 用途 |
|---|---|---|
| 运行时 | 无新增 crate / 无新增外部库 | `archi` 已依赖 `foundation`（新边 `Graph → Foundation` 走既有依赖）；`edit → api::paths` 的 `element_path` 是同 crate 内调用（既有 `Edit → Api` 边）；`serde` / `specta` / `toml_edit` 等全是既有依赖 |
| 构建 | 无新增 | — |
| 测试 | `pnpm run bindings:export`（顺带 `bindings:zod-check`） | 重生成 `Desktop.GeneratedBindings` 的两张产物（AC-10） |
| 测试 | `DESKTOP_GOLDEN_REWRITE=1`（既有金样重录开关） | 22 份含 `modelHash` 的 golden 与诊断金样重录（归测试面） |

---

## 待决问题 (Open Questions)

- **Q-1 · 禁止修改模块的测试夹具旧引用（必须裁决）**：`Backend.Core.Archi.Scan` / `Resolve` / `Trace` / `Search` / `Suggest` / `Relation` / `Tree` / `Diff`、`Backend.Infra.ArchiRuntime`、`Backend.Shell` 覆盖内的 **16 个测试文件、54 处** 引用了 `archi_graph_model_dir` 或 `graph/model` 字面量（`use foundation::layout::archi_graph_model_dir;` 居多）。`archi_graph_*` 函数删除后这些测试**编译不过**；`graph/model` 夹具也不再入收面。它们在 `### 禁止修改模块` 的覆盖内，而 proposal 的「不属于本相位」又说测试归 test-design / 实现相位——两处冲突。**建议裁决**：允许 test-design / 实现相位对这些测试文件做**机械随动**（只改路径 / 函数名，不改断言语义；清单：`scan/mod_test.rs`、`scan/owner_test.rs`、`resolve_test.rs`、`trace_test.rs`、`search_test.rs`、`suggest_test.rs`、`relation_test.rs`、`tree_test.rs`、`diff_test.rs`、`infra/archi/src/{api_artifacts_test.rs,lib_test.rs,runner_test.rs}`、`src/commands/{archi,changes,change_flow,exec}/mod_test.rs`）；否则本变更无法收口。本相位不改它们。
- **Q-2 · 前端测试夹具**：`packages/desktop/src/lib/ipc.test.ts:1857-1858` 的 `ArchiDiagnosticKind` 长度锚（`toHaveLength(11)` → 14，归属 `Desktop` 元素覆盖）与 `src/views/architecture/**`（**禁止修改模块** `Desktop.Views.Architecture`）13 处 `modelFile` 假数据／测试夹具随生成物值域更新。按 proposal「属测试面，不在本相位列」处理——请确认这同样属于 Q-1 的「机械随动」授权范围（否则 `Desktop.Views.Architecture` 的测试会在生成物重生成后红）。`packages/desktop/src/lib/ipc.test.ts` 已登记在 `### 无归属`（只登记位置与随动面），`tasks.md` 阶段 11 以「测试面交接（非测试执行）」项移交 test-design。
- **Q-3 · 契约先行窗口的读数**：本相位协议已改，实现落盘前 `archi_check` 有 4 条计划读数（`apiUnfulfilled` ×1 `element_path`；`apiRelationMismatch` ×2 `Edit/Parse → Foundation` 的 `archi_graph_model_dir`；`apiUndeclared` ×1 `DeleteSet / Reorder`，warn）。本设计**不**在 `config.json` 加 `ignore` 压制（窗口短、加了要回收）；判定为「窗口读数、实现相位同批归零」。若裁决要求窗口期保持 `apiErrors` 空，则需加 2 条 `ignore`（成对 `from` + `to` + `checks: ["apiRelationMismatch"]`）并记回收条件。
- **Q-4 · spec 文案小差**：`workspace-layout-resolution` 写「4 条 `archi_graph_*` 契约条目删」，盘上 `foundation/src/lib.i.rs` 只有 3 条（`archi_graph_dir` 本就不在协议声明集）。本设计按实盘 3 条落删（D-10），建议归档时把 spec 措辞改成「4 个函数 + 3 条协议条目（+ 2 段名常量）」。
- **Q-5 · `WriteOutcome.removed` 是否出线**：响应 JSON 的 `removed` 键（`archi_element` 删除臂恒 `true`、写回臂可省或 `false`）在 spec 只锚了 `hash: null` 与「其余键恒在场」，未明说 `removed` 是否进响应。本设计按「`removed` 随响应出线（与 `WriteOutcome` 同形，`archi_tool` 直接透传）」，如裁决不要该键则实现期删一行。
- **Q-6 · `diagnostics()` 八类输出序的测试对拍**：proposal 风险段「未决小口」之一。本设计把它写进 D-4（八类固定序），对拍用例归 test-design；如需一个具体断言序（逐字 message 前缀）请 test-design 定。
- **Q-7 · 存量首部注释**：`（N 元素 / M 关系）` 括号成为惰性文本——本设计裁决「不改不删」（同 proposal）。资产迁移（后续单独变更）时如要顺手清，请在那一轮立项，不在本变更补。
- **Q-8 · 禁止修改模块的文档旧词**：`.dev-team/architecture/models/Desktop/Views/Architecture.md:186` 仍写「它来自 `graph/model/*.toml`」——该文档是 `Desktop.Views.Architecture`（**禁止修改模块**）的 doc 资产（`models/**` 不在任何元素 `path` 覆盖内），本相位不越权改。请裁决是否允许随动（机械改词为 `models/**/<叶段>.toml`）或留待该模块下次改动。
- **Q-9 · `config.json` 豁免条目的旧符号文案**：`.dev-team/architecture/config.json` 的 `Backend.Core.Archi → Backend.Core.Archi.Edit` 的 `apiRelationMismatch` 债务 reason 点名 `REORDER_BLOCKS_CAP`（本变更退役该常量）与 `apply_* / plan_*`。按「门禁零改动 / `config.json` 零改动」本相位不改；豁免条目本身仍成立（`apply_*` / `plan_*` / `*_warnings` 仍在 D-16 留白面），只是文本里一个名字成惰性。请裁决是否允许实现相位收口时顺手把该条 reason 的「`REORDER_BLOCKS_CAP（常量）与`」一段删去（纯文案，不改判据与 `checks`）。
