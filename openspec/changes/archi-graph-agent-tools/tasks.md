# 任务: archi-graph-agent-tools

> 依据本目录 `design.md`（**v5：proposal 修订落地后收口**——D1 组件四列 / D2 数据模型表 / D9 任务侧零测试项 / `.dev-team` 契约资产归 `### 无归属` / 禁止修改文件按 proposal 窄例外重排；**v6：D3 收口**——C9 槽位聚合形状补 `message`、AC-7 落点同口径、Q-16 由五处扩为六处，阶段 6 增「聚合条目补 `message` + 响应补 `truncated`」任务）与 `specs/` 下 5 份 delta。任务按依赖排序（前置解锁后续）；源码文件范围以 `design.md` 的「变更清单」为唯一权威（**七组模块** + `### 无归属` + 行级豁免两行 + `### 撤出登记` 一条）。
> **任务口径（v5）**：本文件只列**实现任务**——不列测试用例编写 / 测试执行 / 测试框架任务。既有断言的机械随动（换名 / 换形状 / 删除旧用例 / 门限重测）作为**所在任务的「同批随动」子句**登记（不新增用例、不以测试文件为主语另立任务）；新增行为的用例归独立测试相位（`test-design.md` 的章节右侧即落点）。
> **三份入口同级 sidecar 的接线**：`crates/core/archi/src/resolve_test.rs` / `crates/core/archi/src/trace_test.rs` / `crates/core/workflow/src/lib_test.rs` 由本批建**空壳**（仅模块 doc、零用例）并在 `lib.rs` 加 `#[cfg(test)] mod …;` 挂载行——没有挂载行，测试相位的落点不参与编译；**用例归测试相位**。
> **状态口径**：`[x]` = 已在工作树落地；`[ ]` = 待落地。**阶段 7 是本轮关键路径**：接口定义与生成物已在设计相位落地（`properties` 20 键 / `$defs` 36 / 生成物 36 类型 + 8 行签名见证），`core/archi` 的编译面与 `apiMissing`（error 档）**当前仍是红的**，由阶段 7 把代码改到生成类型上收口——MUST NOT 用「删契约 / 放宽判据 / 改 `api = none` / 手改生成物」消红。

## 阶段 -1 · 先裁决（已完成）

- [x] **Q-17 已裁决：P2 全量版**（`design.md` 附 A.4）。四条能力边界各给确定处置：路径位 → `root: &str`、生命周期 → owned 请求类型、payload union → 拆四个 op、接收器位 → 五个成员降 `pub(crate)`。Q-13 的旧结论（「无可用契约」）作废；`design.md` 的验收落点 / 变更清单 / 两表 / 附 A / 附 B 已同批改写。

## 阶段 -0.5 · 措辞与验收口径校正（已完成，只改文档）

- [x] B.1 / B.2：`design.md` 的 AC-5 落点已改为「**预算内**逐条含 `message`」（`CHECK_BUDGET_BYTES = 24 KB`；error 档恒全量、`warn` 档按 `kind` 聚合且聚合条目仍带 `message`），实测数字记在附 B.2（≈45.9 KB / 114 条 vs 50 KB 硬顶）；`proposal.md` 的 AC-5 已同口径。
- [x] B.3 / B.4：`Path` 类型身份不可伪造（改签名为 `&str` 是唯一出路）与「`apiWithoutPath` 恒 warn 不可抬档」钉在附 B.3 / B.4，MUST NOT 留「未来可解决」的口子。
- [x] B.5：AC-12 的收缩措辞（Q-1）已在 `proposal.md` 落地（「零 IPC 命令 / 零新 DTO 类型；`bindings` 仅 `ArchiDriftKind` 一值追加」）。

## 阶段 0 · 口径与规格先行

- [x] `proposal.md` 四处修订已落地：AC-5「预算内逐条」、AC-12「两处经裁决的产品面随动」、`### 禁止修改模块` 的 `Desktop` / `Backend.Infra.ArchiRuntime` 两行窄例外、`### 涉及模块` 的 `Backend.Core.Archi` 行按 **8 op / 36 `$defs`** 重写（`api` 列 = 响应类型由契约拥有、`doc` 列 = `Archi.md` 契约面段重写）。
- [x] `specs/desktop-archi-drift/spec.md`：`ArchiDriftKind` 八值 → 九值的 MODIFIED 已落（含「该词表已迁进 `$defs`」）。
- [x] `specs/desktop-archi-model/spec.md`：bindings 口径已改为「零新增命令 / 零新增 DTO 类型；唯一 diff 是 `ArchiDriftKind` 第九值」。
- [x] `specs/desktop-agent-execution/spec.md`：`src/sdk/policy.rs` 行已改为「零改动」（代码中不存在 `READONLY_TOOLS`）。
- [x] `specs/desktop-archi-agent/spec.md` 的 Module Contract 三处收口：① `src/api/paths.rs` 由「改」改「**零改动**」（`range_covers` / `ranges_overlap` 已是 `pub(crate)`，同 crate 可见性足够）；② `src/relation.rs` 行的 `pair_facts` → `edge_facts`；③ `src/dto.rs` 行补「`INTERFACE_UNREADABLE` 文案换名 + 两方法 `pub(crate)`」。（`src/trace.rs` 的四个 op 与「进出面 = 契约拥有响应类型」两处已就位）
- [x] `specs/desktop-archi-model/spec.md` 的三处 `pair_facts`（`:143` / `:194` / `:203`）改名 `edge_facts`（与 C4 单点一致；`archi_relation` 与 `archi_trace(edge)` 的共用句同改）。

## 阶段 1 · `core/archi` 领域原语与文案面

- [x] `dto.rs`：`ElementKind::requires_path()` / `allows_multiple_paths()` 已落（**可见性在阶段 7 收为 `pub(crate)`**）；`parse/toml.rs` 的 `validate_path` 已改调后者；`module_overview` 已删；`missing_element_error` 末句已换；`INTERFACE_UNREADABLE` 与四处注释已换名。
- [x] `scan/owner.rs`：`OwnerVia` / `OwnerMatch` / `owner_match` 已落（**可见性在阶段 7 收为 `pub(crate)`**）、`owner_of` 已是薄包装；**同批随动剩余**：`scan/owner_test.rs` 的 `owner_match` `via`（`path` / `generated`）与 `matched` 断言位仍待补（`owner_of` 既有用例逐字保留）。
- [x] `relation.rs`：`PairFacts` / `PairDeclared` / `pair_facts` 已抽出（**阶段 7 改名 `edge_facts` 并改契约类型**）。
- [x] `resolve.rs` / `trace.rs`：`resolve` 与四臂拓扑实现已落地（**阶段 7 换生成类型 + 拆四个 op**）；`lib.rs` 的 `pub mod resolve;` / `pub mod trace;` 已挂（**出口面在阶段 7 收窄**）。
- [x] `drift/report.rs` / `drift/mod.rs`：`ArchiDriftKind` 九值 / `drift_fix_scope` 第九行已落（**阶段 7 把枚举退场改成生成枚举**）；`apiWithoutPath` 已与 `noPath` 并列产出；`noPath` 分档已改调 `requires_path()`。
- [x] `core/archi` 的文案面换名：`api/mod.rs`（`SCHEMA_WRITER_NOTICE` + doc）、`api/schema.rs`（两处 `ApiError::Contract` 出路句）、`api/render.rs` / `api/contract.rs`（各一处 doc 注释）、`model.rs` / `suggest.rs`（各一处注释）——判据与闸序零改动。**同批随动**（既有断言换名 / 换形状，不新增用例）：`dto_test.rs` / `relation_test.rs` / `drift/mod_test.rs` / `drift/report_test.rs` / `api/schema_test.rs` / `tests/vocabulary_test.rs`；五份 corpus 金样（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map` / `target-unowned`）各追加 `apiWithoutPath` 一条；`crates/infra/archi/src/lib_test.rs` 的 `ALL.len()` 8 → 9（proposal 窄例外一行）。

## 阶段 2 · 引擎工具面（`infra/agent`）

- [x] `sdk/archi_tool.rs`：`detail_payload` / `check_payload` / `contract_payload` / `resolve_payload` / `trace_payload` 已落；`api_payload` / `link_payload` / `artifact_remedy` / `scaffold_*` / `SCAFFOLD_TEMPLATE` 已删；`ArchiContext::with_generate` 已退役。**同批随动**：`sdk/archi_tool_test.rs` 的入参校验 / 响应形状断言。
- [x] `sdk/archi_drift_view.rs`：`check_problems`（三函数合一、`DRIFT_SCOPES` 删、24 KB 预算裁剪、零计数键）。**同批随动**：`sdk/archi_drift_view_test.rs` 的槽位断言。
- [x] `sdk/preclose.rs`：载荷换 `check_problems` + `changedAssets`。**同批随动**：`sdk/preclose_test.rs` 的载荷键集断言。
- [x] `sdk/tools.rs` / `sdk/runner.rs` / `compose.rs`：名字清单、`mint_archi_context` 判据（八名任一在场）、archi 臂 15 项与九格矩阵已换面。**同批随动**：`sdk/tools_test.rs` / `sdk/runner_test.rs` / `compose_test.rs` 的既有断言（含计数 17 / 15 与 `detail ⇒ resolve` 方向性）。
- [x] `lib.rs`：两处 `artifact_writer` 注入缝的 doc 指路改 `archi_contract`；`lib_test.rs` 的「端口只在执行臂被调用」断言文案随动。
- [x] `sdk/mount.rs` 的定义面（**已落**：常量 −2 / 改名 3 / +2，`archi_detail` ≤1500 B + `required` + `additionalProperties: false`，`archi_check` / `archi_contract` / `archi_resolve` / `archi_trace` 定义重写，两处 `archi_scaffold` 循环引用清除，`build_registry()` 仍 19 项）；**同批随动剩余**：`sdk/protect/mod_test.rs` 的 `evaluate` 八名表换面（三旧名出、三新名入）+ 只读工具抽样 `archi_module` → `archi_detail`（`mount_test` / `policy_test` / `loop_test` 已随动；`policy.rs` 本身零改动）。
- [x] `crates/core/foundation/src/layout/mod_test.rs`（`Backend.Core.Foundation`，同批随动）：全包 symbol 扫描由单名 `archi_contract` 收窄为 `archi_contract_dir` / `archi_contract_rel_dir` 两名各一轮——工具名与「转发的目录派生函数」是不同对象；`layout/mod.rs` 产品面零改动。

## 阶段 3 · 知识与角色提示词

- [x] `archi-knowledge.md` / `archi_knowledge.rs`：工具面改「全相位读四件 + 两格例外 + 写两件」、五问探索顺序、体量锚重测冻结。**同批随动**：`archi_knowledge_test.rs` 的工具名 needle 集与两处体量精确断言。
- [x] 8 份角色 md 的工具行与盘点点换面：`proposal-planner` / `dev-design-planner` / `code-analyze-planner` / `test-design-planner` / `implementation-generator` / `code-review-evaluator` / `dev-design-evaluator` / `code-analyze-evaluator`。
- [x] `crates/core/workflow/src/write/phase_table_test.rs` 的 `ARCHI_PROMPT_MATRIX` 五维与 `ARCHI_TOOLS` 常量表按八名换面（8 份 md 的矩阵对拍；`非命中md零archi字样` 与 6 份零涉及面逐字保留）。**实况补记（回溯重做后）**：既有 175 支 `#[test]` **全数保留、净删 0**——只对旧工具名 / 旧句做机械换面（`archi_module` → `archi_detail`、`archi_api` / `archi_drift` → `archi_check`、`archi_scaffold` / `archi_generate` → `archi_contract`；旧名一律经片段拼接的 `retired_archi_tools()` 承载，本文件对旧名字面量零命中）；`implementation_generator含archi_api自检句` / `其余md零archi_api` / `三工具名并集与矩阵一致` / `archi工具表述只给用法不复述响应字段` 四组按 `design.md:315` 重写（`（发现` / `（定位` 的用法标注与响应字段黑名单同口径，`assets.interface` 单点为 `code-review-evaluator` 的 C11 判读依据）。
- [x] 14 份角色 md 的旧名与字段面机械核对（旧名 grep 命中面恰 8 份，其余 6 份零涉及）。

## 阶段 4 · 生成面与前端守卫

- [x] `pnpm bindings:export` 重生成 `bindings.ts` / `bindings.zod.ts`（diff 只含 `ArchiDriftKind` 的 `"apiWithoutPath"` 一值；**阶段 7 迁移后须重跑复核**）。**同批随动**：`packages/desktop/src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 与两处值数断言改九值（proposal `Desktop` 行的窄例外一行）。

## 阶段 5 · 机械随动补登（已并入各阶段任务的「同批随动」子句）

- [x] 五份 corpus 金样、`foundation/layout/mod_test.rs`、`infra/archi/lib_test.rs` 的随动均已在阶段 1 / 阶段 2 的对应任务内落地（本阶段只留撤出登记，无独立条目）。
- [x] **撤出登记**：`crates/infra/vcs/src/git_test.rs` 实测零 diff（`cargo fmt --all -- --check` 退出 0）⇒ 该文件与 `Backend.Infra.VcsRuntime` 分组**不进本批清单**；本文件不为它设任务，MUST NOT 为凑清单去动它。

## 阶段 6 · 重跑修正（实现偏离按设计改，MUST NOT 反向放宽设计）

- [x] 入口同级落点接线（**只建空壳与挂载行、零用例**，用例归测试相位）：`crates/core/archi/src/resolve_test.rs` / `crates/core/archi/src/trace_test.rs` 两份空壳 + `crates/core/archi/src/lib.rs` 的 `#[cfg(test)] mod resolve_test;` / `mod trace_test;`；`crates/core/workflow/src/lib_test.rs` 空壳 + `crates/core/workflow/src/lib.rs` 尾部 `#[cfg(test)] mod lib_test;`（与既有 `mod state_test;` 同形）。
- [x] `crates/core/archi/src/resolve.rs`：`elements` 超上限按 **C1 截断**（`ResolveCoverage.truncated = true`），删掉当前的 `Err` 分支；同批把 `sdk/mount.rs` 的 `archi_resolve_definition` 里 `elements` 参数描述改为「超限即截断（`coverage.truncated`）」。
- [x] `crates/core/archi/src/resolve.rs`：`region` 的等值判据按 **C1 用 `paths::normalize_root` 归一**（`query` 回显与元素 `path` 条目两侧同归一）——原实现用不剥尾 `/` 的 `scan::posix`，模型侧 `path` 带 `./` 前缀与尾 `/`，与查询目录永不 `equal`（`region.equal` 恒空）；出线的 `paths` / `insidePaths` / `outsidePaths` 仍是模型 `path` 条目原文（`RegionEntry` 的读面口径），归一只在比较面用。
- [x] `sdk/archi_drift_view.rs` + `sdk/archi_tool.rs`：`check_problems` 的 `artifacts` 改回**非 `Option`**（`&archi::ArchiApiCheck`）；`check_payload` 的 `artifact_check` 失败即本工具 `Err`（MUST NOT `.ok()`）。
- [x] `sdk/preclose.rs`：删 `artifact_check(...).ok()`——`drift::check` 与 `artifact_check` 任一 `Err` 同走 `archi_preclose_skipped`。
- [x] `drift/mod.rs`：`apiWithoutPath` 的 `message` 补齐 `kind` 要素；**五份**金样的该条 `message` 文本同批随动（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map` / `target-unowned`，同一批文件、不新增行）。
- [x] `sdk/archi_drift_view.rs`：`budgeted`（`:149` 起，两处 `json!` 聚合块 `:165-183`）的 warn 档聚合条目由 `{kind, count, hint}` 补成 **`{kind, count, message, hint}`**——`message` 写该类问题的**成因与处置方向**（`hint` 仍是指路句）、`count` 保持真实条数；响应体同批补 `truncated`（预算内 `false` / 任一 warn 槽被裁剪 `true`）+ 分槽计数留痕。与 C9 槽位、AC-5 / AC-7 行、`specs/desktop-archi-agent/spec.md:366/375/378/400` 同形（Q-16 ⑥；MUST NOT 反向放宽设计）。**同批随动**：`sdk/archi_drift_view_test.rs` 的 B 方案聚合断言（既有断言的机械随动，不新增用例）。
- [x] `sdk/archi_tool.rs`：`execute` 的出口收口按**工具分口径**——`archi_resolve` / `archi_trace` **免 L1 截断**（原按名字统一 `tools::cap_result`，100 元素 + `assetFiles` ≈56 KB 的合法读数被截成半截 JSON、解析红），其余六支仍走同一 L1 单点（`tools::cap_result(` 在源内仍恰一处，零第二份上限实现）。依据：`specs/desktop-archi-agent/spec.md:67` 的「MUST NOT 依赖 `tools::cap_result` 截断 JSON」与 `:130` 的「MUST NOT 返回半截 JSON」优先于 C8 技术列「→ `cap_result`」一句；C1 / C2 与本文件「上限单点」段同口径（`truncated` + 计数位）。**同批随动**：`sdk/archi_tool_test.rs` 的 `resolve` / `trace` 上限形态断言（合法 JSON，零半截）。

## 阶段 7 · 契约面收口（本轮关键路径：代码追上生成类型）

> 前置：接口定义与 `lib.i.rs` 已在设计相位落地（`properties` 20 键 = 8 op + 12 类型导出 / `$defs` 36 / 生成物 36 类型 + 8 行见证）。**本阶段之前 `core/archi` 的编译面是红的**（手写同名类型与生成类型撞 `E0255`，`apiMissing` 报 error 档）。成功判据：编译绿 + `archi_check` 对 `Backend.Core.Archi` 零 `apiMissing` / 零 `apiSignatureMismatch` / 零 `apiUnexpected`。

- [x] `crates/core/archi/src/resolve.rs`：删 17 个手写类型定义（`ResolveInput` … `RegionPartial`），改 `use crate::{…}` 取生成类型；`pub fn resolve(root: &str, input: ResolveInput)`；`ResolveInput` 四字段按值；三处字段形态落地——`via` → `Option<String>`（走 `OwnerVia::as_str`）、`kind` / `gate` → `String`、`entry` 由 `ArchiResolvedEntry` 映射成 `ResolveEntry`（`absence` 用 `EntryAbsence::as_str`）；计数位一律 `as i64`。
- [x] `crates/core/archi/src/trace.rs`：删 14 个手写类型（含 `TraceAction` / `TraceRequest` / `TraceReport`）；实现四个 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`，各收 `&str` + 自己的 `*Request`）；`TopologyEdge` 取代 `TraceEdge`；`FrontierNode { r#in }`（线上键 `in`，MUST NOT 派生 `inDegree`）；`depth` / 计数位 `as i64`；`direction` 落 `String`；`occurrences` 由 `ArchiDriftOccurrence` 映射成 `TraceOccurrence`。
- [x] `crates/core/archi/src/relation.rs`：`pair_facts` → `pub fn edge_facts(root: &str, from: &str, to: &str)`；删 `PairFacts` / `PairDeclared` 手写定义改生成类型；`occurrences` 同上映射；`relation_detail` 内部 `Path::new(root)` 一次，签名与行为逐字不变。
- [x] `crates/core/archi/src/drift/report.rs`：删 `ArchiDriftKind` 手写枚举（保留 `impl ArchiDriftKind { ALL / as_str }` 与 `drift_fix_scope` 的 inherent impl / 函数）；确认 `ArchiApiFindingKind` 十一值、`FixScope::ALL`、`REPORT_VERSION` 零改动。
- [x] `crates/core/archi/src/lib.rs`：出口面只 `pub use` 六个函数（`resolve` / `edge_facts` / 四个 `trace_*`）；删 `pub use relation::{pair_facts, PairDeclared, PairFacts}`、`pub use scan::owner::{OwnerMatch, OwnerVia}` 与 `resolve` / `trace` 的类型再导出；保留 `#[path = "lib.i.rs"] mod api_gen;` + `#[allow(unused_imports)] pub use api_gen::*;`（生成类型与见证行的唯一接线点）。
- [x] `crates/core/archi/src/scan/owner.rs`：`OwnerVia` / `OwnerMatch` / `owner_match` 收为 `pub(crate)`；`owner_of` 保持 `pub` 且行为逐字不变。
- [x] `crates/core/archi/src/dto.rs`：`ElementKind::requires_path` / `allows_multiple_paths` 收为 `pub(crate)`（三处调用点同 crate，零改动调用形态）。
- [x] `crates/infra/agent/src/sdk/archi_tool.rs`：`resolve_payload` 构造 owned `ResolveInput`（`files` / `dirs` / `elements` 按值移动）；`trace_payload` 按 `action` 四值分派到四个 `archi::trace_*`（动作词表留在本层），构造对应 `*Request`（`direction` 用 `TraceDirection`、`depth` `as i64`），序列化后**插入 `"action"` 键**再 `cap_result`。**同批随动**（既有断言换形状，不新增用例）：`crates/infra/agent/src/sdk/archi_tool_test.rs`（`resolve` / `trace` 两个 payload 的响应形状与 `action` 键）、`crates/core/archi/src/lib_test.rs`（出口面清单 → 六个函数名）、`relation_test.rs`（`edge_facts` 名 + `TraceOccurrence` 映射）、`scan/owner_test.rs`（`owner_match` 断言位）。
- [x] 契约资产与生成物：`Backend/Core/Archi.schema.json`（8 op / 36 `$defs`，**已落盘**）与 `Backend/Core/Archi.md` 的契约面段（**已落盘**）就位；`archi_contract(generate)` 重生成 `lib.i.rs`，第二次应 `written: []`（幂等，MUST NOT 手改生成物）。
- [x] 编译面：`cargo check --workspace --all-targets` 零错、`cargo clippy --workspace --all-targets` 零告警、`cargo fmt --all` 干净（`packages/desktop/src-tauri`）。
- [x] `pnpm bindings:export` 复核（迁移后重跑）：diff 只落 `ArchiDriftKind` 一处——union / zod literal 各多 `apiWithoutPath` 一值、**九条变体 JSDoc 零文本改动**、该类型自身的 JSDoc 允许重排；其余类型与 `bindings.zod.check.ts` 零 diff。**回溯重做后复核**：`ArchiDriftModel.warnings` 的 doc 已撤回未登记改写（零 diff），diff 面仍只落 `ArchiDriftKind`。

## 阶段 8 · 版本与收口自查

- [x] `packages/desktop/package.json` 的 `version` patch +1。
- [x] 编译期穷尽性核对：`drift_fix_scope` 九值 match、四个 `trace_*` 的调用臂、`archi_tool::execute` 的八名 match 全部无遗漏；`loop_test` / `compose_test` / `policy_test` / `protect/mod_test` 零旧常量残留。
- [x] 跑一次 `archi_check`（带 `elements` 缩小范围）：`Backend.Core.Archi` 零 `apiMissing` / 零 `apiSignatureMismatch` / 零 `apiUnexpected`；`apiUndeclared` 的 `target` 名单随新声明集收缩；`git diff .dev-team/architecture/graph/model` 为空（零拓扑改动）。
- [x] 契约面目标态复核（`design.md`「契约资产与规格增量」的接口面读数 + 「逐元素接口面三态」两表逐项）：`Archi.schema.json` 为 `properties` 20 键（8 op + 12 类型导出）+ `$defs` 36；`lib.i.rs` 为 36 个 `pub struct` / `pub enum` + 8 行签名见证；`archi_check` 的 `artifacts` 三列（`mismatched` / `orphaned` / `missing`）空；`archi_detail` 对 `Backend.Infra.AgentRuntime` 报 `present: false`、对 `Backend.Core.Workflow` 报 `present: true` / `ops: []` / `types: []`；`git status` 命中的契约资产恰三份（`Archi.schema.json` / `Archi.md` / `lib.i.rs`）。
- [x] 零蔓延核对：工具名 8、`mount::registry()` 19、archi 臂 15、`dev-design/executor` 17；`bindings` 的 diff 只落 `ArchiDriftKind`；其余 18 份 schema 与 8 份生成物零 diff；`.dev-team/architecture/config.json` 与 `crates/core/config/config.schema.json` 零 diff；IPC 九命令名与签名零 diff；`tests/corpus/drift/expected/*.full.json` 的 diff 恰五份。
- [x] 旧名终检（范围 = `crates/**` 的产品源码与测试断言 + 8 份 md + 知识文本；**命中口径是工具名字面量**）：`archi_scaffold` / `archi_api` 零命中（`SCAFFOLD_TEMPLATE` 一并零命中）；`archi_module` / `archi_drift` 仅允许作为 **IPC 命令名**与基线 spec 留痕出现；`archi_generate` 零命中。**豁免恰两行**（断言行级、本批零改动）：`crates/core/agent/src/runner_test.rs:613` 的注入面夹具名（Q-10）与 `crates/core/foundation/src/layout/mod_test.rs:1595` 的负向断言（Q-12）。**实测重勾（回溯重做后，实跑 grep）**：`archi_scaffold` 0 / `archi_generate` 0 / `SCAFFOLD_TEMPLATE` 0 / 大写旧常量 0；`archi_api` 命中 1（即 `layout/mod_test.rs:1595` 的豁免行）；`archi_module` / `archi_drift` 各命中 5，逐条为 **IPC 命令名**——`dto.rs:860` / `dto.rs:883` / `api/check.rs:47` / `drift/mod.rs:3` 的 doc 面与 `lib_test.rs:1316/1321/1325` 的「命令面零改」守卫（`core/agent/src/runner_test.rs:613` 另计一行豁免）。测试文件的残留横幅 / 旧节标题 / 旧测试名已全数换面（`module→detail`、`api` / `drift`→`check`、`generate`→`contract`、`scaffold` 段退场）；负向守卫的旧名针一律改由片段拼接承载（`archi/schema_test.rs` / `mount_test.rs` / `workflow/lib_test.rs` / `archi_tool_test.rs` 各本地一个拼接载体），断言保留、零放松。
- [x] 复核口径交接（**只改 `test-design.md` 的文档口径，不写用例**）：`Backend.Core.Archi` 章节按「每个 op + 每个导出的具名类型」从接口定义派生 `#### 待测功能`（8 op / 12 个 `properties` 导出 + 24 个 `$defs` 内部定义，纯引用除外），`## 不可测试项 1` 整段退场；`## 不可测试项 2` / `11` 保留并按 Q-16 口径复核；语料实名为 `api-class-missing` 等**五份**（「其余 16 份零改动」）；删除 `Backend.Infra.VcsRuntime` 章；`TraceDirection` 表述改为「内部定义」。
- [x] 旧约束清理（自查清单，非新任务）：`design.md` / `tasks.md` 里凡仍写「`TraceReport` 四臂」「`pair_facts`」「`TraceEdge`」「`archi.rs` 零 `specta::Type`」「两份金样」「`api-mismatch`（作为在盘文件）」的表述一律按 v3 / v4 / v5 改完。

## 阶段 9 · 回溯重做（第 7 轮 · 实现缺陷逐条修，只改代码与提示词）

> 来源：回溯原因列的五条（①–⑤）全为实现产物缺陷，设计意图本身正确 ⇒ 一律改实现，MUST NOT 反向放宽设计。**契约面零改动**：`Archi.schema.json` / `Archi.md` / `lib.i.rs` 三份资产本阶段零字节（`includeFiles` 的截断留痕因此落既有的 `ResolveCoverage.truncated`，不新增契约字段）。

- [x] ① `crates/core/archi/src/resolve.rs`：`files` 入参加 **repo 相对形态闸** `repo_relative()`（复用 `api::paths::is_repo_relative` 的唯一实现）——绝对路径 / 盘符 / `~` / `.` / `..` / 空段一律 `Err` 点名合法形态，`match_facts` 因此只在仓库内拼 `exists` 的路径（`root.join` 的替换 / 上溯语义封死）；`tools::input_path` 对八个 archi 工具恒 `None` 的口径不变（沙箱改写面不介入，判据落领域层），模块 doc 增「在盘探测的边界」一段。
- [x] ② `crates/core/archi/src/resolve.rs`：`owned_files` 返回 `(Vec<String>, bool)`、`element_facts` 返回 `(ResolveElement, bool)`，`includeFiles` 每元素 > 40 的截断并入 `coverage.truncated`（C1 的六处上限留痕齐备；`ResolveElement` 无该位，载体仍是 `ResolveCoverage.truncated`）。
- [x] ③ 可见性与重复实现收口：`lib.rs` 删两处**零消费者**再导出（`ArchiDriftSuppressedEntry`、`scan::owner::{Owner, OwnerIndex}`——其余模块经 `archi::drift::…` / `crate::scan::owner::…` 取用，公共可达性不变）；`scan/owner.rs` 删 `OwnerVia` 的 `Serialize` 派生与 `serde` 属性（crate 内面，线格式词走 `as_str`）；`trace.rs` 的 `TopologyEdge` 构造与边比较器各收成单点（`edge_of(&Relation)` 三臂共用、`edge_order` 两处排序共用）。
- [x] ④ 描述面正文修订：`sdk/mount.rs` 的 `archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check` 五处描述按邻域既有形态改 `concat!` / `\` 续行分段（清掉行内 13 连空格）；`dto.rs` 的 `interface_asset` doc 重字（「的 的」）修正。
- [x] ⑤ `prompts/proposal-planner.md` 的两处「薄概览」按已删 `module_overview` 换面：全局视角改 `archi_resolve` 的 `coverage` / `gaps` 事实、FQN 指认改「检索结果或 `archi_resolve` 的 `matches`」；同批 `dto.rs` 的 `ArchiElementBrief` / `to_brief` 注释改「薄条目」（`module_overview` 退役后不存在「省略元素即看全量薄概览」的形态）。**同批随动**：`write/phase_table_test.rs` 的对应 needle 换面（既有断言，不新增用例）。
- [x] 版本面：`packages/desktop/package.json` 再 patch +1（0.7.68 → 0.7.69；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随，`Cargo.toml` 不跟）。

## 阶段 10 · 回溯重做（第 8 轮 · `path` 臂的方向判据，只改代码）

> 来源：回溯原因列的单条——`trace_payload` 的 `path` 臂未做 per-action 的 `direction` 校验，`both` 直落 `PathRequest`，被领域层静默归一为 `out` 故返回 `Ok`。口径见 `specs/desktop-archi-agent/spec.md` 的 `archi_trace` 参数面（`path` 只收 `out` / `in`）与 `test-design.md` 的 `trace_path 方向与必填` 行：**`both` 由执行体 `Err` 点名 `in` / `out`，领域层承三值词表、不收窄**。设计意图本身正确 ⇒ 一律改实现，契约面零改动。

- [x] `crates/infra/agent/src/sdk/archi_tool.rs`：`trace_payload` 的 `path` 臂在必填校验前显式拒 `direction = both`（`Err` 文案点名只收 `in` / `out`，并指 `both` 是 `expand` 的取值）——MUST NOT 静默按出向执行（那会把「入向链」读成「无链」）。
- [x] `crates/core/archi/src/trace.rs`：`path_report` 删 `TraceDirection::Both => TraceDirection::Out` 的归一，`direction` 原样承接（领域层只照方向走 BFS；报告侧的 `direction` 词由 `direction_str` 直出）。
- [x] 版本面：`packages/desktop/package.json` patch +1（0.7.69 → 0.7.70；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随，`Cargo.toml` 不跟）。

## 合并 master 后的复核对账（rebase 至 0.7.72）

master 侧先行合入了「消费侧依赖种类与严格对账」（`747d198`，含 `ArchiDriftKind` 的 `globImport`、`edge_used_for` + `api_buckets_by_kind`、`scan` 的 `type_names` / `name_blind` / `reexport` 与 `.i.*` 不产事实）与「dev-design 停挂 `ArchiCheck`」（`39fdc30`，`DEV_DESIGN_STEPS` 三处挂载点，`code-analyze` 不变）。本变更 rebase 后与之的事实面合流，下列口径以上文正文为准：

- [x] `ArchiDriftKind` 的最终值数为**十值**（`apiWithoutPath` 与 `globImport`），正文中「八值 → 九值 / 第九值」的表述一律读作「九值 → 十值」；`drift_fix_scope` **十行**、`FixScope` 仍九值、报告 `version` 仍 `4`。
- [x] 关系事实面改吃 `drift::edge_used_for` + `drift::api_buckets_by_kind`（`edge_names_for` 已由 master 降为 `#[cfg(test)]`）；`declared_names` 只剩并集定义与 `relation_detail` 投影。
- [x] `PairFacts` / `EdgeReport` 增 `nameBlind`（经裁决的产品面增项）：元素对含名字不可枚举的 import 时 `nameBlind = true` 且 `declaredNotUsed` 留空（与判定面抑制 `declared ∖ used` 同口径）；两者是工具线面，零 `bindings` 键。
- [x] `archi_scaffold` 退役后，master 的「关系种类知识文本」改落 `mount.rs` 四处 `description` 与 `archi-knowledge.md` 的关系方向句（`SCAFFOLD_TEMPLATE` 零复活）。
- [x] `tests/vocabulary_test.rs` / `drift/report_test.rs` / `drift/mod_test.rs` / `lib_test.rs` / `ipc.test.ts` 的「八值 / 九值」断言全部按十值随动；`src/types/generated/**` 经 `bindings:export` 重生成。
- [x] 再生成面：`lib.i.rs`（九份，含 master 0.7.72 的函数类型别名发射在新版 emitter 下的落地）与漂移语料金样（`DESKTOP_GOLDEN_REWRITE=1` 复核为零 diff）。
- [x] 版本面：`packages/desktop/package.json` patch +1（0.7.72 → 0.7.73）。
