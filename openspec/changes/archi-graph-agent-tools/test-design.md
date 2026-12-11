# 测试设计: archi-graph-agent-tools

> **输入**: 本目录 `proposal.md`（AC-1–AC-12 + 「变更范围」三表 + **模块模式** `### 涉及模块` 五项与 `### 禁止修改模块` 三项 + 「不含」八条）、`design.md` **v6**（C1–C14、变更清单**七组**模块 + `### 无归属` + `### 豁免登记` + `### 撤出登记` + 「公共函数 / API」与「类型定义」两表 + **逐元素接口面三态表** + Q-1–Q-21 + 附 A / 附 B）、`specs/` 下 5 份 delta（`desktop-archi-agent` / `desktop-archi-drift` / `desktop-archi-model` / `desktop-agent-execution` / `desktop-phase-prompts`）、`tasks.md`（阶段 −1–7，含阶段 6 的重跑修正与阶段 7 的契约落地窗口）。
> **范围**: 只设计单元测试范围、测试面与断言口径；不写测试命令细节（`cargo nextest` / `vp test` / `clippy` / `pnpm bindings:export` / `git diff` 一类）由执行门禁承接。
> **本稿为回溯重做第四版（对齐 `design.md` v6 / P2 全量版「契约拥有响应类型」）**: 五处内容根因 + 两处结构根因（⑥）——① **T14 契约面收口**：`Backend.Core.Archi` 的接口定义已由「2 op / `$defs {}`」扩为 **8 op / 36 `$defs` / 20 `properties` 键**（在盘、46 467 B，`design.md` 明写「本批已落盘」），与本设计「公共函数 / API」「类型定义」两表**逐条可对**⇒ 该模块测试面取**接口定义**（每个 op + 每个具名类型），上一版「新增面零条目 / 无可用契约」的写法与上一版 `## 不可测试项 1`（Archi 契约缺口）整段**退场**；② **语料金样实名改正**：`ApiStatus` 缺省即 `declared` ⇒ `apiWithoutPath` 实为 **5 份** `*.full.json` 各追加一条（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map` / `target-unowned`），其余 **16 份零改动**；旧稿的 `api-mismatch.full.json` 是已在 master 改名的**不在盘路径**；③ **`Backend.Infra.VcsRuntime` 整组撤出**（`cargo fmt --check` 实测退出 0、`git_test.rs` 零 diff ⇒ v4 ① 的登记不成立），对应登记整组删除；④ **Q-16 六处按设计改实现**（`elements` 超限截断 / `artifacts` 非 `Option` / `preclose` 不吞 `Err` / `FrontierNode` 线上键 `in` / `apiWithoutPath` 的 `message` 含 `kind` / warn 档聚合条目带 `message` 且响应带 `truncated`）——用例条件一律取 `design.md`，MUST NOT 追认实现偏离；⑤ **`TraceDirection` 归内部定义**（在 `$defs`、被 `ExpandRequest` / `PathRequest` 字段位 `$ref` 传递引用，但不在 `properties` 导出）；⑥ **结构收口（T8-U2 / T13 同解）**：`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime` 两组「无测试变更」登记**移出 `## 单元测试`**，并入 `## 不可测试项 12` / `13`——两组修改意图均为 `内部实现`（公开面零变化）⇒ `## 单元测试` 只留三个入口已声明模块的模块级章节（各恰一个），且各章右侧首项与入口同级；移出后既无「`###` 体内缺 `#### 待测功能` / `#### 用例` / `#### Mock策略`」的章节，也无「左侧模块 FQN + 右侧模块内文件、与入口不同级」的落点。**内容面（AC-1–12、8 op / 36 `$defs` 对齐、44 契约条目、异常 / 边界 / 幂等 / 最小 mock）本轮零改动**。
> **性质**: **工具面重组轮**（8 → 8：删 2 / 改名 3 / 新增 2），不是加功能。测试面因此分四类：① **新增行为**（`resolve` / 四个 `trace_*` / `edge_facts` / `owner_match` / `apiWithoutPath` / `check_problems` / 两动作 `contract_payload`）要新用例；② **机械随动**（换名 / 换响应形状 / registry 与矩阵名集 / 8 份 md 矩阵 / 绑定九值 / 五份金样）要改既有断言且**断言语义不变**；③ **零改动回归锚**（`archi_element` / `archi_relation` 参数面与响应形状、`api/` 判据面、IPC 九命令、`config.schema.json`）；④ **无测试变更**（`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime` 两组 `内部实现` 模块：公开面零变化 ⇒ **不设测试单元**，三件套与实现相位的机械随动登记在 `## 不可测试项 12` / `13`，`## 单元测试` 内零章节、零新用例）。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/core/workflow` / `crates/infra/agent`）：crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经 `lib.rs` / `mod.rs` 尾部 `#[cfg(test)] mod <名>_test;` 挂载；集成面落 `crates/core/archi/tests/*.rs`（`golden_test.rs` / `vocabulary_test.rs` / `perf.rs`）；断言一律 `assert!` / `assert_eq!` 带中文失败消息，中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；真实临时目录由 `std::env::temp_dir()` + RAII `TempDir` 在测试内自建；源码形态（单点 / 零随动 / 可见性 / 字段面）的既有判据手法是 `include_str!` 自证（**先剔 `//` / `///` / `//!` 起首行再计数**）。
> - 前端 `packages/desktop/src`：`vite-plus`（`vp test`）——`describe` / `it.each` / `expect`，测试文件 `*.test.ts`；`lib/ipc.test.ts` 的既有手法是 `generatedSource('src/types/generated/bindings.zod.ts')` + `zodLiteralsOf(source, '<Enum>')` 直读生成物文本，`@tauri-apps/api/core` 的 `invoke` / `Channel` 是**进程边界**替身（既有夹具，本批零新增）。`types/generated/bindings.zod.check.ts` 是**编译期自检桩**（零断言、零测试框架），不是测试单元。
> **契约资产核对（`design.md` 变更清单，模块模式）**: ① **模型声明** `.dev-team/architecture/graph/model/*.toml` 在盘（54 元素 / 142 关系），本批**零改动**（proposal ⑤）；② `Backend.Core.Archi` 的**接口定义** `.dev-team/architecture/models/Backend/Core/Archi.schema.json` **在盘且本批已重写**（46 467 B；`archi_module` 读数：`ops` 八条 = `is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`；`types` 36；`properties` 20 键 = 8 op + 12 类型导出；`categories` = enum 2 / object 34）；**模块文档** `Archi.md` 在盘且本批已重写「契约面」段（25 190 B / 263 行 / 六段）；其**生成物** `crates/core/archi/src/lib.i.rs` 在盘（36 个 `pub struct` / `pub enum` + 8 行签名见证），`archi_contract(generate)` 产出、MUST NOT 手改；③ `Backend.Core.Workflow` 的 `Workflow.md`（6391 B）与 `Workflow.schema.json`（426 B、`$defs {}` + `properties {}` 留白）在盘，本批零写入；④ `Backend.Infra.AgentRuntime` / `Desktop` / `Desktop.GeneratedBindings` **无接口定义**（`design.md` R11 + proposal `### 涉及模块` 的 `api` 列明写「无 / 受影响」，AgentRuntime 的 `schemaMissing` / `docMissing` 仍 warn）——这是**登记过的留白**，见 `## 不可测试项`，不是遗漏；⑤ `Backend.Core.Foundation` 的 `Foundation.md`（6131 B / 74 行）与 `Foundation.schema.json`（5411 B、9 个 op、`$defs {}` 零具名类型）均在盘，本批**零写入**；⑥ `Backend.Infra.ArchiRuntime` 的 `ArchiRuntime.md`（6822 B / 85 行）与 `ArchiRuntime.schema.json`（1909 B、op `file_stem` + 类型 `LocalArchiCheck`）均在盘，本批**零写入**（窄例外只动一份测试断言，Q-15）。三份契约资产（`Archi.schema.json` / `Archi.md` / `lib.i.rs`）与模型声明**全部先在盘**，无缺失项。
> **一致性核对（契约面 ⇄ `design.md`，逐模块）**:
> - `Backend.Core.Archi`：`archi_module` 实测 `api.status = declared`、`resolvedEntry.path` 有值（`…/src/lib.rs`、`absence = null`、`problem = null`）⇒ **入口已声明**；接口定义可解析、8 op、36 具名类型 ⇒ **有效契约**。**核对通过**：`design.md`「公共函数 / API」的六个新增函数行 ⇄ 接口的六个新 op（`resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`），`is_identifier` / `is_fqn` 两 op 逐字不动；「类型定义」的 36 个具名类型 ⇄ 接口 `$defs` **36 键逐名相等**（坐标 17 / 拓扑 16 / 边事实 2 / 词表 1）；12 个 `properties` 导出型 ⇄ 两表标注的「公共面」；`TraceAction` / `TraceRequest` / `TraceReport` 不在接口内 ⇄ `design.md`「删除（本就未导出）」；`OwnerVia` / `OwnerMatch` / `CheckScope` 不在接口内 ⇄ `design.md`「不适用（模块内）」。反方向零（接口里本次新增 / 修改的条目在 `design.md` 均有说明；`is_identifier` / `is_fqn` 为既有零改动）。⇒ **无缺口**，本模块测试面取接口定义（每个 op + 每个具名类型），用例条件取 `design.md` C1–C6 / Q-5 / Q-16 / Q-19 / Q-20 与 `desktop-archi-agent` / `desktop-archi-drift` 的 scenario。
> - `Backend.Infra.AgentRuntime`：`api.status = none`、`AgentRuntime.schema.json` / `.md` 均不在盘 ⇒ **无有效契约**；`design.md`「公共函数 / API」7 行 + 类型 `CheckScope` 是本批唯一登记面 ⇒ **测试面取该表**；缺口登记 `## 不可测试项 1`。
> - `Backend.Core.Workflow`：入口已声明；`Workflow.schema.json` 在盘但 `$defs {}` + `properties {}`（零 op / 零类型）⇒ **无有效契约**；`design.md`「公共函数 / API」**零 Workflow 行**（本模块改动全是 `src/prompts/` 文本资产）⇒ 测试面取 C12 + 该组「修改文件」子表（8 份 md 文本资产面）；**入口同级 sidecar `src/lib_test.rs`（新）由 Q-14 登记并接线**（`src/lib.rs` 尾部挂载行）；缺口登记 `## 不可测试项 2`。
> - `Desktop.GeneratedBindings`（`entry = "none"`、`api = none`）/ `Desktop`（`entry` 未声明、`api.status = none` 且 schema 不在盘）：均无契约面 ⇒ 测试面退 `design.md`「类型定义」的 `ArchiDriftKind` 行与文件公开导出；缺口登记 `## 不可测试项 3`。
> - `Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime`：两组的 `resolvedEntry.path` 均可用（入口已声明），修改意图均为 `内部实现`；`design.md`「公共函数 / API」与「类型定义」两表**零本组行**，接口定义（均在盘且非空）本批**零字节**⇒ **两侧零差异，一致性核对通过**（不是缺口）；按过程归入「公开面不变 ⇒ 无测试变更」，**不设测试单元**——三件套（修改意图 / 公开面未变的证据 / 保留的既有测试）登记在 `## 不可测试项 12` / `13`。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_module`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `新增行为`） | `…/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | **有效契约**：接口定义在盘且非空（**8 op / 36 `$defs` / 20 `properties` 键**），与 `design.md` 两表**核对通过** ⇒ 测什么取**每个 op + 每个具名类型**；用例条件取 `design.md` C1–C6 + spec scenario | **模块级（恰一个章节）** | 入口同级 sidecars：`…/src/lib_test.rs`（既有）、`…/src/resolve_test.rs`（新，空壳由实现相位建）、`…/src/trace_test.rs`（新，同上）、`…/src/dto_test.rs`、`…/src/relation_test.rs`、`…/src/scan/owner_test.rs`、`…/src/drift/mod_test.rs`、`…/src/drift/report_test.rs`、`…/src/api/schema_test.rs`、`…/tests/vocabulary_test.rs` |
| `Backend.Infra.AgentRuntime`（`kind = package`、修改意图 `新增行为`） | `…/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 无有效契约（schema 不在盘）⇒ `design.md`「公共函数 / API」7 行 + `CheckScope`；工具定义面 / 矩阵 / 知识文本按 C7–C12 作为模块内面直测 | **模块级（恰一个章节）** | 入口同级 sidecars：`…/src/lib_test.rs`、`…/src/compose_test.rs`、`…/src/archi_knowledge_test.rs`、`…/src/sdk/{mount,archi_tool,archi_drift_view,tools,runner,preclose,policy,loop}_test.rs`、`…/src/sdk/protect/mod_test.rs` |
| `Backend.Core.Workflow`（`kind = package`、修改意图 `修改行为`） | `…/crates/core/workflow/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 无有效契约（schema 留白）+ `design.md` 零公共 API 行 ⇒ 测试面取 C12 与该组「修改文件」子表（8 份 md 文本资产面）；**入口同级测试面由 Q-14 登记** | **模块级（恰一个章节）** | 入口同级 `…/src/lib_test.rs`（**新**，空壳由实现相位建）+ `…/src/write/phase_table_test.rs`（改，md × 矩阵硬断） |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`） | `resolvedEntry.absence = "disabled"`、`path = null` | 无契约面 ⇒ `design.md`「类型定义」`ArchiDriftKind` 修改行（九值）+ 生成面词表 | **文件级（降级；模型显式 `entry = "none"` 是合法终态，不记「建议补入口」）** | 生成面的唯一机械守卫在 `packages/desktop/src/lib/ipc.test.ts`（既有，改） |
| `Desktop`（`kind = package`、`entry` 未声明） | `resolvedEntry.absence = "undeclared"`、`problem` 非空 | 无契约面（schema 不在盘）⇒ 文件公开导出（`lib/ipc.ts`）+ `ARCHI_DRIFT_KINDS` 常量 | **文件级（被迫降级；记「建议补入口」，本相位 MUST NOT 补模型声明）** | `packages/desktop/src/lib/ipc.test.ts`（改） |
| `Backend.Core.Foundation`（`kind = package`、修改意图 `内部实现`；机械随动组） | `…/crates/core/foundation/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 接口定义在盘（9 op、`$defs {}`）但本批零写入；`design.md` 两表零本组行 ⇒ 公开面零变化 | **无测试变更**（`内部实现` ⇒ 不设测试单元；三件套见 `## 不可测试项 12`） | **无落点**——不设模块级章节（入口同级 `…/src/lib_test.rs` 不在盘，本批零用例，MUST NOT 为凑落点新建）；实现相位的机械随动落 `…/src/layout/mod_test.rs` |
| `Backend.Infra.ArchiRuntime`（`kind = package`、修改意图 `内部实现`；proposal 禁止修改模块的窄例外 Q-15） | `…/crates/infra/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 接口定义在盘（op `file_stem` + 类型 `LocalArchiCheck`）本批零写入；`design.md` 两表零本组行 ⇒ 公开面零变化 | **无测试变更**（`内部实现` ⇒ 不设测试单元；三件套见 `## 不可测试项 13`） | **无落点**——不设模块级章节（入口同级 `…/src/lib_test.rs` 虽在盘，本批零用例、零新判据）；实现相位的机械随动落该文件 |
| 其余分组（`### 无归属` / `### 豁免登记` / `### 撤出登记`） | — | 无 | **无测试单元**：`package.json` 版本行、两份 `.dev-team` 契约资产（接口面本体已作 Archi 章的取数源、模块文档属文档读数）、本 change 自身规格文稿、两行旧名豁免、一条撤出登记均为文件读数 ⇒ 见 `## 不可测试项 4` / `6` / `7` | — |

> **测试面与落点的唯一表达**: 三个有测试面的入口已声明模块（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`）**各恰一个**模块级章节，各章右侧首项均为入口同级 sidecar（`src/lib_test.rs`）。两组机械随动模块（`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime`）**不设测试单元、不出现在 `## 单元测试`**——它们修改意图为 `内部实现`（公开面零变化），三件套与机械随动登记在 `## 不可测试项 12` / `13`，落点是实现相位改既有 sidecar，不是新派生的模块级测试文件。`resolve.rs` / `trace.rs` / `dto.rs` / `relation.rs` / `owner.rs` / `drift/*` / `api/*` / `lib.i.rs` / `mount.rs` / `archi_tool.rs` / `archi_drift_view.rs` / 8 份角色 md 都是**模块内文件**，**MUST NOT** 另立文件级章节——sidecar 分配只是同一模块级单元内的文件划分（各章标题即该模块全部测试文件清单）。
> **用例条件来源**: 行为 / 场景 / 异常 / 边界取 `design.md`（C1–C14、Q-1 / Q-5 / Q-6 / Q-11 / Q-15 / **Q-16 / Q-17 / Q-19 / Q-20**、变更清单逐行、矩阵两不变量）与 5 份 spec delta 的判据条与 `#### Scenario:`；接口定义给出**测试面**（op 与具名类型的键名与键形）与键形断言，MUST NOT 用它替代行为来源、MUST NOT 只从它复述。`design.md` 与 spec delta 在 `resolve` 上限于截断口径 / `coverage.truncated` 键上不一致时**取 `design.md`**（最新设计，见 `## 不可测试项 10`）。
> **取数面边界**: 待测功能的派生源只到接口定义与 `design.md` 两表。生成物（`.i.rs` / `.i.ts` / `bindings.*`）**不进入**待测功能的派生源——`lib.i.rs` 的 36 类型与 `ArchiDriftKind` 九值均取自接口定义（`properties` / `$defs`），生成物只在**用例的观察面**上被读（重生成幂等、绑定字节），MUST NOT 反向用生成物清单替代契约面。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 12 条 AC；每条都必须在此出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **锁范围**：一次 `archi_resolve(files = 5 个锚点)` 给出归属（含无主）、三资产在盘、缺口分类、资产落点与一跳邻居；`### 涉及模块` 可逐项引用，且模式判定不再靠「薄概览有无 `path`」 | `.../core/archi/src/resolve.rs`（`resolve`）→ `.../core/archi/src/resolve_test.rs`；工具面 `.../infra/agent/src/sdk/archi_tool.rs`（`resolve_payload`）→ `.../infra/agent/src/sdk/archi_tool_test.rs`；`.../core/workflow/src/prompts/proposal-planner.md`（盘点点 + 模式判定）→ `.../core/workflow/src/lib_test.rs`（新，入口同级读数）+ `.../core/workflow/src/write/phase_table_test.rs`（md × 矩阵硬断） |
| AC-2 | **影响面**：`trace_expand(direction = in, depth = 2)` 一次给 2 跳入向子图 + `frontier`；`trace_subtree("Backend.Core")` 给 9 internal / 28 incoming / 0 outgoing；全程不读模型 TOML、不逐邻居调 `detail` | `.../core/archi/src/trace.rs`（四个 `trace_*` op）→ `.../core/archi/src/trace_test.rs`；`.../infra/agent/src/sdk/archi_tool.rs`（`trace_payload`）→ `.../infra/agent/src/sdk/archi_tool_test.rs` |
| AC-3 | **文件 → 模块**：`resolve(files = [.../archi_tool.rs]).matches[].element` 一步给 `Backend.Infra.AgentRuntime`；无归属集合 = `matches[]` 中 `element = null` 的条目（与 `gaps.unowned` 同集）；`design.md` 的模块分组与 `matches[]` 的归属读数一致 | `.../core/archi/src/resolve.rs`（`matches` / `ResolveMatch`）→ `.../core/archi/src/resolve_test.rs`；`.../core/archi/src/scan/owner.rs`（`owner_match` / `OwnerMatch`）→ `.../core/archi/src/scan/owner_test.rs` |
| AC-4 | **区域查询**：`crates/core` ⇒ inside 8 / containing 1（`Backend`）；`src/components` ⇒ inside 15 / partial 1（`Desktop.Shell`，insidePaths 2 / outsidePaths 3）/ containing 1（`Desktop`）；`containing` 与 `matches` 分离 | `.../core/archi/src/resolve.rs`（`region` 四类 / `RegionEntry` / `RegionPartial`）→ `.../core/archi/src/resolve_test.rs`；`.../core/archi/src/scan/owner.rs`（`module_roots` / `contains_count` 可见性）→ `.../core/archi/src/scan/owner_test.rs` |
| AC-5 | **给原因（预算内逐条）**：`archi_check()` 无参时响应内零 `counts` / `model` / `modelHash` / `durationMs`；`suppressed[]` 每条含 `via` + `reason`；**预算内**（`CHECK_BUDGET_BYTES = 24 KB`）五类条目逐条含 `message`（漂移与契约条目另含 `occurrences`）；**超预算**时 `error` 档恒全量、`warn` 档按 `kind` 聚合为 `{kind, count, message, hint}` 且置 `truncated = true` + 分槽计数；`artifacts` 三类差异 | `.../infra/agent/src/sdk/archi_drift_view.rs`（`check_problems`）→ `.../infra/agent/src/sdk/archi_drift_view_test.rs`；`.../infra/agent/src/sdk/archi_tool.rs`（`check_payload`）→ `.../infra/agent/src/sdk/archi_tool_test.rs` |
| AC-6 | **范围**：`archi_check(elements = […])` / `files` 只返回相关条目；过滤后 `passed` 仍按全量判定 | `.../infra/agent/src/sdk/archi_drift_view.rs`（`CheckScope` 过滤）→ `.../infra/agent/src/sdk/archi_drift_view_test.rs`；`.../infra/agent/src/sdk/archi_tool.rs`（`check_payload` 键集与退役键拒绝）→ `.../infra/agent/src/sdk/archi_tool_test.rs` |
| AC-7 | **预算裁剪**：`apiErrors` / `errors` 恒全量；`warnings` / `apiWarnings` 超 24 KB 按 `kind` 聚合为 `{kind, count, message, hint}`——**每条聚合项带 `message`**（成因与处置方向）+ `hint` 指路句；响应置 `truncated = true` 并留分槽计数；`passed = false` 时 error 档一条不丢 | `.../infra/agent/src/sdk/archi_drift_view.rs`（`CHECK_BUDGET_BYTES` B 方案）→ `.../infra/agent/src/sdk/archi_drift_view_test.rs` |
| AC-8 | **契约两阶段**：`archi_contract(bootstrap, element)` 出双草稿且零写盘；`archi_contract(generate)` 渲染 + 逐份保护 + 端口写盘（幂等 / 冲突整批拒绝 / 零产出正常）；`bootstrap` 在 `default` 档被拒（写面） | `.../infra/agent/src/sdk/archi_tool.rs`（`contract_payload`）→ `.../infra/agent/src/sdk/archi_tool_test.rs`；`.../infra/agent/src/sdk/mount.rs`（`ToolTier::Write`）→ `.../infra/agent/src/sdk/mount_test.rs`；端口注入缝 `.../infra/agent/src/lib.rs` → `.../infra/agent/src/lib_test.rs` |
| AC-9 | **改名与移除**：`archi_scaffold` / `archi_api` 在 registry / 矩阵 / 提示词 / 知识 / 产品源码内零命中（射程三条：IPC 命令名 `archi_api_check` / `archi_api_generate` 不属射程、负向断言里的旧名字面量不属射程、规格 REMOVED 留痕不属射程；两处断言行级豁免见 `## 不可测试项 6`）；`archi_detail()` 与 `{file}` 均 `Err` 指路；`archi_detail` 定义 ≤1500 B | `.../infra/agent/src/sdk/mount.rs` → `sdk/mount_test.rs`、`sdk/policy_test.rs`、`sdk/protect/mod_test.rs`；`.../infra/agent/src/sdk/archi_tool.rs` → `sdk/archi_tool_test.rs`；`.../infra/agent/src/compose.rs` → `compose_test.rs`；`.../infra/agent/src/sdk/tools.rs` → `sdk/tools_test.rs`、`sdk/loop_test.rs`；`.../infra/agent/src/sdk/runner.rs` → `sdk/runner_test.rs`；`.../infra/agent/src/archi-knowledge.md` → `archi_knowledge_test.rs`；`.../core/archi/src/dto.rs` → `dto_test.rs`、`.../core/archi/src/api/schema_test.rs`；8 份角色 md → `.../core/workflow/src/lib_test.rs`（新，经 `write::phase_table` 公开入口读 prompt）+ `.../core/workflow/src/write/phase_table_test.rs`（矩阵单源对拍）；**无测试单元**：`.../core/foundation/src/layout/mod_test.rs` 的守卫收窄（`api段族零兼容壳与转发别名` 收窄为 `archi_contract_dir` / `archi_contract_rel_dir` 两名、工具名 ≠ 目录派生符号）是 `内部实现` 的机械随动，三件套见 `## 不可测试项 12` |
| AC-10 | **不变量**：遍历全部 `(phase, role)`，「下发 `detail`」⟹「下发 `resolve`」成立且有断言；`trace` 只在两处登记相位的 executor + archi 臂 | `.../infra/agent/src/compose.rs`（`archi_matrix`）→ `.../infra/agent/src/compose_test.rs`；提示词侧对拍 `.../core/workflow/src/write/phase_table_test.rs`（矩阵常量 × 8 份 md） |
| AC-11 | **`apiWithoutPath`**：`composite + declared + 空 path` 出 `modelWarnings[]` 条目（`kind = apiWithoutPath`、`message` 三要素含 FQN 与 `kind`、「接口面不在判据射程」、「schema 在盘但从未被读取」）；`passed` 不受影响；`module` 同组合同时出 `noPath` 与 `apiWithoutPath`；`ArchiDriftKind` 九值一线面（bindings 一值追加）；五份语料金样各追加一条 | `.../core/archi/src/drift/mod.rs` → `.../core/archi/src/drift/mod_test.rs`；`.../core/archi/src/drift/report.rs` → `drift/report_test.rs`、`.../core/archi/tests/vocabulary_test.rs`；**语料金样**（五份 `.full.json`，既有 `tests/golden_test.rs` 零改动复跑，见 `## 间接覆盖`）；生成面 `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` → `packages/desktop/src/lib/ipc.test.ts`；前端常量 `packages/desktop/src/lib/ipc.ts` → 同文件；**无测试单元**：`.../infra/archi/src/lib_test.rs` 的 `ArchiDriftKind::ALL` 长度断言 8 → 9 是 `内部实现` 的机械随动（Q-15 窄例外），三件套见 `## 不可测试项 13` |
| AC-12 | **零蔓延 + 两处经裁决的产品面随动**：工具总数 8、registry 19、archi 臂 15、`dev-design/executor` 17 逐项不变；零 IPC 命令、零新增 DTO 类型、`config.schema.json` 零变更、`graph/model/*.toml` 零 diff；**产品面随动恰两处**——`bindings` 的 `ArchiDriftKind` 末位追加 `apiWithoutPath`（`bindings.ts` / `bindings.zod.ts` 经 `bindings:export` 重生成）与 `crates/core/archi/src/lib.i.rs` 重生成（8 op / 36 `$defs` 的渲染结果，36 类型 + 8 行见证）；`package.json` patch +1 | `.../infra/agent/src/sdk/mount.rs` → `sdk/mount_test.rs`（19 / 8 / 档位）；`.../infra/agent/src/compose.rs` → `compose_test.rs`（15 / 17 / 九格）；`.../infra/agent/src/sdk/tools.rs` → `sdk/tools_test.rs`（八名再导出）；绑定面 `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` → `packages/desktop/src/lib/ipc.test.ts`（一值追加，其余零 diff）；生成物 `.../core/archi/src/lib.i.rs` → 由契约类型行（36 个具名类型的键形断言）+ `contract_payload` generate 幂等行间接覆盖（`## 间接覆盖`）；其余读数组见 `## 不可测试项 4` |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1 / AC-3 / AC-4** → Archi 章 `resolve` 十二行 + `Resolve*` 十七类型行 + `owner_match` / `owner_of` 两行 + `OwnerVia` / `OwnerMatch` 一行。
> - **AC-2** → Archi 章四个 `trace_*` op 十二行 + `Trace*` / `PairFacts` 十六类型行 + `relation_detail` / `edge_facts` 等价两行（`relation_test.rs`）。
> - **AC-5 / AC-6 / AC-7** → AgentRuntime 章 `check_problems` 九行（含 B 方案聚合与 `truncated`）+ `check_payload` 六行（含 `artifacts` 失败即 `Err`、`truncated` 键）。
> - **AC-8** → `contract_payload` 七行 + 定义面 `Write` 档一行 + `generate` 幂等行（同时是 `lib.i.rs` 的间接覆盖锚）。
> - **AC-9** → 定义面与旧名零命中四行 + `detail_payload` 三行 + 文案面两行 + 知识面三行 + 8 份 md 相关十八行（其中入口可达面四行落 `workflow/src/lib_test.rs`，矩阵与旧名对拍十四行落 `write/phase_table_test.rs`）；`foundation/layout/mod_test.rs` 的守卫收窄不产生用例（`内部实现`，见 `## 不可测试项 12`）。
> - **AC-10** → `archi_matrix` 七行（九格 / 不变量 / trace 两格 / contract 两格 / 写权对拍 / 臂 / 计数）。
> - **AC-11** → `apiWithoutPath` 五行（末行为**五份金样各一条**，其余 16 份零改动）+ `ArchiDriftKind` 一行 + 生成面四行；`infra/archi/src/lib_test.rs` 的九值长度断言不产生用例（`内部实现`，见 `## 不可测试项 13`）。
> - **AC-12** → registry 一行 + 矩阵计数两行 + 八名再导出一行 + 绑定面「一值追加」一行 + `lib.i.rs` 间接覆盖（`ArchiDriftKind` 生成枚举行 + 类型键形行）；零 diff 读数组归 `## 不可测试项 4`。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs / packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/owner_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs

**粒度判定**：入口已声明（`…/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`resolve.rs` / `trace.rs` / `dto.rs` / `relation.rs` / `scan/owner.rs` / `drift/*` / `api/*` / `lib.i.rs` 都是模块内文件，各自**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（10 份；`lib.i.rs` 是生成物、不作测试单元，见 `## 间接覆盖`）。

**测试面**：**有效契约**——`Backend/Core/Archi.schema.json` 在盘（46 467 B）且非空：**8 个 op**（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`）+ **36 个 `$defs` 具名类型**（12 个在 `properties` 用 `$ref` 导出 = 5 对请求 / 报告 + `PairFacts` + `ArchiDriftKind`；24 个是 `$defs` 内部定义，含被字段位 `$ref` 传递引用的 `TraceDirection`）。与 `design.md` 两表**逐条核对通过**（见首部一致性核对）⇒ `#### 待测功能` 按「每个 op + 每个具名类型」从接口定义派生；**用例条件**取 `design.md`（C1–C6、Q-5、Q-16、Q-19、Q-20）与 `desktop-archi-agent` / `desktop-archi-drift` 的判据条与 `#### Scenario:`，MUST NOT 只从接口定义复述。`design.md` 两表里契约处置为 `—（公共面不变）` / `不适用（模块内）` / `删除·本就未声明` 的条目单列在「非契约的模块内面」，保留为回归锚与间接面，**不是**契约义务。

**契约面派生（T14 的机械读面）**：8 op + 36 类型 = **44 个条目**全部进 `#### 待测功能`，每个条目在 `#### 用例` 至少一行；`is_identifier` / `is_fqn` 是本批零借用的**回归锚**（两 op 不在 `design.md` 新增行内，但仍在接口内 ⇒ 仍须有用例）。零猜测：条目全部来自接口定义键名与 `design.md` 两表 / C1–C6 / spec scenario，**无一条来自 grep 源文件的导出声明**。

**夹具**：真实 `TempDir` + 真实 `graph/model/*.toml` + `models/**` + 源码文件（沿用 `dto_test.rs` 的 `healthy_dir`（4 元素 / 3 关系）、`scan/owner_test.rs` 的 `OwnerIndex` 构造与 `relation_test.rs` 的扫描夹具形制）；region / subtree / expand 的**预期读数**用本仓真实语料的内存快照（54 元素 / 142 关系；`Backend.Core.Archi` 入向 2 跳、`Backend.Core` 子树 9 节点）与合成语料各一组。

**用例分配**：

| 测试文件 | 承载的用例 | 说明 |
|---|---|---|
| `resolve_test.rs`（新，空壳由实现相位建） | `resolve` 十二行 + `ResolveInput` / `ResolveReport` / `ResolveModel` / `ResolveCoverage` / `ResolveMatch` / `ResolveElement` / `ResolveEntry` / `ResolveAssets` / `ResolveAsset` / `ResolveAssetFiles` / `ResolveAssetFile` / `ResolveGaps` / `ResolveNeighbors` / `ResolveNeighbor` / `ResolveRegion` / `RegionEntry` / `RegionPartial` 十七类型行 | 落点与 `lib.rs` 的 `#[cfg(test)] mod resolve_test;` 同批接线（`tasks.md` 有对应子句） |
| `trace_test.rs`（新，空壳由实现相位建） | 四个 `trace_*` op 十二行 + `ExpandRequest` / `ExpandReport` / `PathRequest` / `PathReport` / `SubtreeRequest` / `SubtreeReport` / `EdgeRequest` / `EdgeReport` / `TraceNode` / `TopologyEdge` / `FrontierNode` / `TraceCounts` / `SubtreeEdges` / `SubtreeCounts` / `TraceOccurrence` / `TraceDirection` / `PairFacts` / `PairDeclared` 十八类型行 | 同上；`PairFacts` / `PairDeclared` 的事实面同时由 `relation_test.rs` 的 `edge_facts` 行承载 |
| `relation_test.rs`（改） | `edge_facts` 缺席面 + 两桶与扫描面两行 + `relation_detail` 薄包装等价一行 | 既有 `relation_detail` 断言逐字保留；`pair_facts` → `edge_facts` 改名随动 |
| `scan/owner_test.rs`（改） | `owner_match` 一行 + `owner_of` 等价一行 + `OwnerVia` / `OwnerMatch` 一行 | `owner_of` 既有用例逐字保留；`owner_match` 的 `via`（`path` / `generated`）与 `matched` 断言位由实现相位补登（Q-16 尾注） |
| `drift/mod_test.rs`（改） | `apiWithoutPath` 五行（末行为**五份金样各一条**） | 与 `desktop-archi-drift` delta 三条 scenario 对齐；既有读数随动归实现相位 |
| `drift/report_test.rs`（改） | `ArchiDriftKind` 九值一行（`ALL.len()` / 末位词 / `drift_fix_scope` 九行对拍） | 长度断言即红灯 |
| `api/schema_test.rs`（改） | 文案换名一行（`SCHEMA_WRITER_NOTICE` needle 改 `archi_check`） | 既有断言随动，不新增用例 |
| `lib_test.rs`（既有） | `is_identifier` / `is_fqn` 契约 op 回归两行 + `lib.rs` 出口面一行 + `module_overview` 删除一行 + `IPC 命令名保留` 一行 | 该文件已有「契约 op 与封闭词汇」回归段；`edge_facts` 源码锚与 `ArchiDriftKind::ALL` 长度断言的随动归实现相位 |
| `dto_test.rs`（改） | `missing_element_error` 末句一行 + `ElementKind::requires_path` / `allows_multiple_paths` 两行 + `其余三处「元素不存在」零随动` 一行 | `module_overview` 相关用例改由 `search` 承载（同一 `ArchiElementBrief` 消费者） |
| `tests/vocabulary_test.rs`（改） | `ArchiDriftKind` 逐值九值对拍一行 | `DiagnosticKind` 十一值等其余词表零改动 |

> **语料金样**：`tests/corpus/drift/expected/{api-class-missing,api-class-ref,api-internal-def,api-protocol-map,target-unowned}.full.json` 是既有 `tests/golden_test.rs` 的**夹具**（`golden_test.rs` 本批零改动），五份各追加一条 `apiWithoutPath`，其余 **16 份 `.full.json`** 与 3 份 `.incremental.json` 逐字节不变；它们是变更清单内的文件、但不对应独立测试文件，按过程登记到 `## 间接覆盖`。

#### 待测功能

**契约面 · 8 个 op（`Archi.schema.json` 的 `properties` 中带 `x-function` 的 8 键）**

- `is_identifier(token: string) -> boolean`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 的键、操作名、参数名、`$ref` 末段名共用这一条实现；调用方 MUST NOT 自写字符集判定。本批零借用（`resolve` 自持前缀归一）
- `is_fqn(fqn: string) -> boolean`: 元素 FQN 的形态判据（非空 / 不含路径分隔符与盘符前缀 / 无空段）——FQN 是契约资产文件名（叶段）与分层目录段的唯一前置。本批零借用（`resolve` 的 `region` 判据 MUST NOT 借它）
- `resolve(root: string, input: ResolveInput) -> ResolveReport`: 坐标切片——文件 / 目录 / 元素 FQN 翻成「归谁管、区域四类、三份资产在不在盘、缺什么、资产落在哪、一跳邻居是谁」。零解析零扫代码（不读 schema 正文 / 文档正文 / 不遍历目录树，`includeFiles` 才读源文件清单）；空模型合法（归属全 `null` + `gaps.unowned`）；**六处上限一律截断并以 `coverage.truncated` 留痕，MUST NOT 升格为错误**
- `edge_facts(root: string, from: string, to: string) -> PairFacts`: 元素对的边事实——声明（可空）+ 代码实际使用名 + 两桶求差 + 命中点 + 取样面大小；**未声明的元素对同样是有效查询对象**（「代码有依赖、模型未声明」正是要靠它看出来）；起点元素不存在才 `Err`；两桶与命中点判定是本元素唯一一份
- `trace_expand(root: string, request: ExpandRequest) -> ExpandReport`: 多跳邻域——起点 + 方向 + 1..3 跳一次给子图与收敛点；节点 BFS 层序 + 同层 FQN 序、边按端点序 ⇒ 同输入逐字节相同；`nodes ≤ 120` / `edges ≤ 240`，超限 `truncated` 且计数位仍是真值
- `trace_path(root: string, request: PathRequest) -> PathReport`: 最短依赖链——找不到链回 `found = false`（缺席是事实，不是错误）；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝
- `trace_subtree(root: string, request: SubtreeRequest) -> SubtreeReport`: 子树聚合——「这一层整体依赖谁、谁依赖它」按 `internal` / `incoming` / `outgoing` 三类边一次算清；层级容器的直接出入边常为零，本操作是它唯一能回答影响面的形态；`counts` 是真值、清单受上限约束
- `trace_edge(root: string, request: EdgeRequest) -> EdgeReport`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账，以元素对为入口供「这条边真的存在吗」；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝

**契约面 · 36 个具名类型（`$defs`；12 个在 `properties` 导出、24 个内部定义）**

坐标层（17）：

- `ResolveInput`: `{ files, dirs, elements, includeFiles }`——三组坐标至少给一组（全空由调用方与领域层各自拒，不产出空切片）；四键皆 `required`，owned 请求类型（零生命周期位）；`files` 入参序即出线序
- `ResolveReport`: 七键恒在场（`model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region`），空输入下各数组为空
- `ResolveModel`: 模型规模三计数（`elements` / `withPath` / `relations`），供调用方判断读数是否可信
- `ResolveCoverage`: 六键（`files` / `owned` / `unowned` / `excluded` / `elements` / `truncated`）——`files` 是输入真值，其余按输入算出的分类计数；超上限只截断出线数组、计数位不受影响；`truncated` 是**输入级**截断的唯一载体（`files` / `dirs` / `elements` 任一路超上限）
- `ResolveMatch`: 单文件归属八字段（`file` / `element` / `via` / `matched` / `exists` / `source` / `excluded` / `containsElements`）；`element = null` 即无主（事实，不是错误）
- `ResolveElement`: 单元素结构与资产事实（`fqn` / `kind` / `gate` / `summary` / `modelFile` / `modelLine` / `path` / `entry` / `children` / `descendants` / `assets` / `gaps` / `neighbors` / `files`）；`files` 仅 `includeFiles = true` 时非 `null`
- `ResolveEntry`: 入口三态出线形态（`path` / `absence` / `problem`，三字段互斥、最多一者非空）；`absence` 两态 `undeclared` / `disabled`；wire 与 `ArchiResolvedEntry` 逐字相同（镜像映射在 `resolve.rs`）
- `ResolveAssets`: `{ applicable, doc, schema, generated }`——`applicable = false`（`composite` / 无 `path`）时三段恒「无路径、不在盘」，MUST NOT 读成缺口；三段各自独立 `present`
- `ResolveAsset`: `{ path, present }`——`path = null` 是「该元素无落点（不适用）」，与「有落点但不在盘」两件事
- `ResolveAssetFiles`: 四列（`model` / `doc` / `schema` / `generated`），每项是 `ResolveAssetFile`；`model` 列可多条、恒在场
- `ResolveAssetFile`: 单条资产落点 `{ element, path, present }`
- `ResolveGaps`: 六数组事实面（`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`），零政策位、空数组即该类无缺口
- `ResolveNeighbors`: `{ dependsOn, dependedBy, truncated }`——只出直接对端；每侧 ≤ 20，超限截断并置 `truncated`
- `ResolveNeighbor`: 邻居对端 `{ target, description }`（出入同形）
- `ResolveRegion`: 六键（`query` / `equal` / `inside` / `partial` / `containing` / `truncated`）——`containing` 是「路径包住查询目录」的祖先方向，与 `matches` 是两个键（祖先永不进 `matches`）；每类 ≤ 50
- `RegionEntry`: 区域内元素 `{ fqn, paths, children }`——`paths` 是命中的 `path` 条目原文（不是归一后的路径）
- `RegionPartial`: 跨区域边界的元素 `{ fqn, insidePaths, outsidePaths }`——两份清单合计为该元素的全部 `path` 条目

拓扑层（16）：

- `ExpandRequest`: `{ element, direction, depth }`——`element` 必填；`direction` 用 `TraceDirection`（`$ref`）；`depth` 闭区间 1..3；owned
- `ExpandReport`: 八键（`root` / `direction` / `depth` / `nodes` / `edges` / `frontier` / `counts` / `truncated`）；节点 BFS 层序、同层 FQN 序、边端点序
- `PathRequest`: `{ from, to, direction }`——`from` / `to` 必填；`direction` 只收 `in` / `out`
- `PathReport`: 七键（`from` / `to` / `direction` / `found` / `nodes` / `edges` / `counts`）；`found = false` 是事实、不是错误
- `SubtreeRequest`: `{ element }`——子树根必填
- `SubtreeReport`: 五键（`element` / `nodes` / `edges` / `counts` / `truncated`）；节点 = 自身 + 全部后代（严格 FQN 前缀、FQN 序）
- `EdgeRequest`: `{ from, to }`——未声明的元素对同样可作请求
- `EdgeReport`: 八字段（`from` / `to` / `declared` / `used` / `usedNotDeclared` / `declaredNotUsed` / `occurrences` / `scannedFiles`）；`scannedFiles = 0` 是有效信号（元素自身无源文件）
- `TraceNode`: `{ fqn, kind, summary, path, distance }`——已带 `kind` / `summary` / `path`，调用方不必为邻居再调 `archi_detail`
- `TopologyEdge`: `{ from, to, description, apis, types }`——带模型声明的两份名字清单，与边事实面两桶同源（原 `TraceEdge` 因派生别名 `TraceEdge` 撞名而改名）
- `FrontierNode`: `{ fqn, out, in }`——线上入边数键**恒为 `in`**（本地 `r#in`），MUST NOT 派生成 `inDegree`（Q-16 ④）
- `TraceCounts`: `{ nodes, edges, frontier }`——与三个数组长度对拍；被截断时仍是真值
- `SubtreeEdges`: `{ internal, incoming, outgoing }`——三类边清单，每类受上限约束
- `SubtreeCounts`: `{ internal, incoming, outgoing }`——三类边计数真值，不受清单上限影响
- `TraceOccurrence`: `{ file, line, specifier, typeOnly }`——`ArchiDriftOccurrence` 的 wire 镜像
- `TraceDirection`: 三值封闭（`in` / `out` / `both`）；**内部定义**——被 `ExpandRequest` / `PathRequest` 的字段位 `$ref` 传递引用、不在 `properties` 导出；`trace_path` 只收 `in` / `out`

边事实（2）：

- `PairFacts`: 六字段（`declared` 可空 / `used` / `usedNotDeclared` / `declaredNotUsed` / `occurrences` / `scannedFiles`）——与边事实查询同一份对账
- `PairDeclared`: 五字段（`description` / `apis` / `types` / `modelFile` / `modelLine`）——一条关系的模型声明面

判定词表（1）：

- `ArchiDriftKind`: 九值封闭（末位 `apiWithoutPath`，前八值序不变）；`ALL` 九值 / `as_str` / `drift_fix_scope` 九行留在 `drift/report.rs` 的 inherent impl；手写枚举退场、由 `$defs` 生成（既有八值变体文案逐字照抄 ⇒ 绑定 JSDoc 不变，Q-20）

**非契约的模块内面（`design.md` 两表登记、契约处置为 `—（公共面不变）` / `不适用（模块内）` / `删除·本就未声明` 的条目；不是契约义务，保留为回归锚与间接面）**

- `relation_detail(root: &Path, from: &str, to: &str) -> Result<ArchiRelationDetail, String>`: 签名与行为逐字不变，改为「要求 `declared` 非空」的薄包装（缺席 `Err` 文案与 `modelFile` / `modelLine` 语义不变）
- `owner_of(&self, rel_path: &str) -> Owner`: 签名与行为逐字不变，改为 `owner_match` 的薄包装
- `owner_match(&self, rel_path: &str) -> Option<OwnerMatch>`（`pub(crate)`）: 归属结构面——`via = Path` 命中 `path` 条目、`via = Generated` 恒等命中且 `matched = null`、未命中 `None`
- `OwnerVia` / `OwnerMatch`（`pub(crate)`）: 两变体 / 三字段（进程内结构，零 `Serialize` / 零 `specta::Type`）
- `module_overview`: **删除**（唯一产品消费者同批删除）；`ArchiElementBrief` / `to_brief` / `has_path` 保留给 `archi_search`
- `ElementKind::requires_path(self) -> bool`（`pub(crate)`）: `path` 必填的 kind 判据单点（`Package` / `Module`）；`resolve.gaps.paths` 与 `drift` ④ 段 `noPath` 分档共用
- `ElementKind::allows_multiple_paths(self) -> bool`（`pub(crate)`）: `path` 基数上界单点（`!Package`）；`parse::validate_path` 改调它（纯重构）
- `missing_element_error` 末句: 改「不知道 FQN 时用 archi_search 检索」（零候选 / 有候选两形态）
- 文案换名面（`INTERFACE_UNREADABLE` + `api/` 两处出路句 + 四处注释 + `SCHEMA_WRITER_NOTICE`）: 旧工具指路改 `archi_check` / 规范形写法；作为 **IPC 命令名**的两处 `archi_module` / `archi_drift` 逐字保留
- 六个 op 的 crate 根出口（`lib.rs`）: `pub use resolve::resolve;` + `pub use trace::{trace_expand, trace_path, trace_subtree, trace_edge};` + `pub use relation::edge_facts;`；**类型出口随 `pub use api_gen::*`**（MUST NOT 再逐个 `pub use` 生成类型）；`relation_detail` / `owner_of` 出口保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `is_identifier` | 回归 | 既有 `lib_test.rs::契约op回归` 语料逐条复跑（`App` / `_a1` 真；`""` / `1a` / `a-b` / `App.Auth` / `类型` 假）；形态越界逐例（`"a\nb"` / `"a\0b"` / `"🚀"` 假；`"a".repeat(1001)` **真**——字符集判据不是长度闸）；本批零借用 | 回归 |
| `is_fqn` | 回归 | 既有语料复跑（`App` / `App.Auth` 真；`""` / `App..Auth` / `src/auth` / `C:x` 假）；边界 `App.Auth.` 假（尾分隔符 ⇒ 空段）、`" "` / `"X".repeat(1200)` **真**；`resolve` 的 `region` 判据 MUST NOT 借它 | 回归 |
| `resolve` 单文件归属 | 正向 | `files = [crates/infra/agent/src/sdk/archi_tool.rs, <新文件>]` ⇒ `matches` 恰两条：前者 `element = "Backend.Infra.AgentRuntime"` / `via = "path"` / `matched = "…/crates/infra/agent/"` / `exists = true` / `source = true`；后者全 `null` 且进 `gaps.unowned`；`coverage` 的 `files` / `owned` / `unowned` 与 `matches` 逐条对拍（AC-1 / AC-3） | 新增 |
| `resolve` 目录区域（core） | 正向 | `dirs = [packages/desktop/src-tauri/crates/core]` ⇒ `region.inside` 恰 8 个 `Backend.Core.*`、`containing` 恰 1 个（`Backend`）、`equal` 空；`containing` 元素在 `matches` 内零命中（它不拥有查询目录里的文件）（AC-4 第一例） | 新增 |
| `resolve` 目录区域（components） | 正向 | `dirs = [packages/desktop/src/components]` ⇒ `inside` 15 个、`partial` 恰 1 个（`Desktop.Shell`，`insidePaths` 2 条 / `outsidePaths` 3 条）、`containing` 恰 1 个（`Desktop`）；与手工核对逐项一致（AC-4 第二例） | 新增 |
| `resolve` 区域上限与序 | 边界 | 四类各自序 = FQN 字典型；某类超 50 ⇒ `region.truncated = true` + 计数位；响应仍是**合法 JSON**（零 `cap_result` 半截）；`query` 回显归一后目录串 | 新增 |
| `resolve` 入参非法 | 异常 | `files` / `dirs` / `elements` 三组全空 ⇒ `Err` 点名参数与合法形态（MUST NOT 返回全量、MUST NOT 静默退化）；词汇外键（`file` / `paths` / `roots`）⇒ `Err` 点名（执行体与领域层各自拒，见本表 `ResolveInput` 行与 AgentRuntime 章 `resolve_payload` 行） | 新增 |
| `resolve` 元素数上限 | 边界 | `elements` > 100 ⇒ **截断**：`coverage.truncated = true`、`coverage.elements` 为真值（输入条数）、`elements[]` 截断至 100，**零 `Err`**（C1 / Q-16 ①：元素数不升格为 `Err`，与 `files` / `dirs` 同一截断口径；spec delta 的「显式 `Err`」句见 `## 不可测试项 10`） | 新增 |
| `resolve` 文件与目录上限 | 边界 | `files` > 200 / `dirs` > 50 ⇒ `coverage.truncated = true` + 计数位；每元素邻居 > 20 ⇒ `neighbors.truncated = true`；`includeFiles` 每元素 > 40 ⇒ 清单截断至 40；`region` 每类 > 50 ⇒ `region.truncated`；六处一律零 `Err`、响应仍是合法 JSON | 新增 |
| `resolve` 空模型 | 边界 | 无任何模型元素的根 + `files = [<任一源文件>]` ⇒ `model.elements = 0`、`matches[].element = null`、`gaps.unowned` 含该文件、`is_error` 为假；`region` 四类全空而键在场（冷启动不是错误） | 新增 |
| `resolve` 三资产缺口四类 | 正向 | 四类元素（有 doc 无 schema / 有 schema 无 doc / `entry` 未声明 / 入口可用而生成物不在盘）分别进 `gaps.docs` / `gaps.schemas` / `gaps.entries` / `gaps.generated`；`elements[].assets` 三段 `present` 与盘上事实逐项相等 | 新增 |
| `resolve` `applicable = false` | 边界 | `composite` 与无 `path` 元素 ⇒ `assets.applicable = false`、三段 `present` 恒 `false`、不进任何 `gaps` 数组、`elements[].gaps` 空；有 `path` 而 doc 缺失 ⇒ `applicable = true` 且进 `gaps.docs` | 新增 |
| `resolve` 零解析 / 零扫代码 | 边界 | **代码面**（剔注释）`include_str!("resolve.rs")`：零 schema 正文读取、零目录递归遍历（在盘判定只用 `is_file` / `metadata`）；响应内零文档正文、零 schema 正文；`includeFiles = false` 时零 `read_dir` | 新增 |
| `resolve` 确定性 | 边界 | 同输入连续两次调用逐字相等；`matches` 序 = 入参文件序、`elements` 序 = FQN 序、`region` 每类 = FQN 序（零哈希序渗入） | 新增 |
| `edge_facts` 缺席面 | 异常 | `from` 元素缺席 ⇒ `Err`（文案与 `relation_detail` 同口径）；关系缺席 ⇒ **不** `Err`（`declared = null`）；目标归属不解析（走 `OwnerIndex`，目标缺席零 `Err`） | 新增 |
| `edge_facts` 两桶与扫描面 | 边界 | `scannedFiles` = 该次取样面大小（自身无源文件时为 0，零 `Err`）；两桶求差经 `drift::api_buckets` 单点——**代码面** `include_str!("relation.rs")` 零第二份求差 / 零第二份命中点判断 | 新增 |
| `trace_expand` 两跳入向 | 正向 | `element = "Backend.Core.Archi"`、`direction = "in"`、`depth = 2` ⇒ 根 `distance = 0` + 入向 ≤ 2 跳节点各带 `kind` / `summary` / `path`；`edges` 只含两端都在 `nodes` 内的边且逐条带 `apis` / `types`；`frontier` 列出达上限仍有未展开边的节点 + 出入度数；`counts` 与三数组长度对拍（AC-2 前半） | 新增 |
| `trace_expand` 方向与深度 | 边界 | `direction ∈ {in, out, both}` × `depth ∈ {1,2,3}` 九格逐格：`depth = 1` 只一层、`depth = 3` 三层、`both` 出入都收；`depth = 0` / `4` 由执行体 `Err`（领域层按 1..3 契约值与调用方校验并测） | 新增 |
| `trace_expand` 上限 | 边界 | 高出入度元素 + `depth = 3` ⇒ `truncated = true`、`nodes ≤ 120` / `edges ≤ 240`、`counts` 为真值（MUST NOT 只给前 N 条而无标记）；响应仍是合法 JSON | 新增 |
| `trace_path` 有链 | 正向 | 有依赖链元素对 ⇒ `found = true`、`counts.nodes = counts.edges + 1`、`nodes` 首尾为 `from` / `to`；两次调用逐字节相等 | 新增 |
| `trace_path` 无链 | 异常 | 无链元素对 ⇒ `found = false`、`is_error` 假、`nodes` / `edges` 空数组（缺席是事实，不是 `Err`） | 新增 |
| `trace_path` 方向与必填 | 异常 | 缺 `from` / 缺 `to` ⇒ 请求类型拒绝（执行体 `Err` 点名必填，MUST NOT 按缺省执行）；`direction = "both"` 在该动作 ⇒ `Err` 点名只收 `in` / `out` | 新增 |
| `trace_subtree` 层级容器 | 正向 | `element = "Backend.Core"` ⇒ `nodes` 恰 9（Core + 8 子元素）、`counts` 为 `internal 9 / incoming 28 / outgoing 0`；同一元素的 `archi_detail` 直接入边为 0（这正是本操作存在的理由）（AC-2 后半） | 新增 |
| `trace_subtree` 叶子与裁剪 | 边界 | 叶子元素（零后代）⇒ `nodes` 1、`internal 0`、出入按其直接边；三类清单超上限时聚合为计数且 `counts` 仍真值 + `truncated = true` | 新增 |
| `trace_edge` 未声明对 | 正向 | 模型未声明但代码 import 的元素对 ⇒ `declared = null`、`used` 非空、`usedNotDeclared` == `used` 全集、`occurrences` 带 `file` / `line` / `specifier` / `typeOnly`；同一对经 IPC `archi_relation` 取两桶逐名一致（同一 `edge_facts`） | 新增 |
| `trace_edge` 已声明与零扫描 | 边界 | 已声明对 ⇒ `declared` 五字段 + 两桶求差；`scannedFiles = 0` 是有效信号（元素自身无源文件，应改 `subtree` 或对子元素查）——零 `Err`、零空判定 | 新增 |
| 四个 `trace_*` 请求面与 `root` 签名 | 边界 | 四 op 签名按契约：`root: &str`（零 `&Path`），请求类型按值、owned（零生命周期 / 零借用字段）；各请求 `required` 字段齐备（`ExpandRequest.element` / `PathRequest.from,to` / `SubtreeRequest.element` / `EdgeRequest.from,to`）；`action` 四值词表**不在领域层**（`TraceAction` 退场，分派归 `trace_payload`） | 新增 |
| `trace_*` 零解析与确定性 | 边界 | 一次 load + 遍历：代码面零 schema 正文读取、零 doc 正文读取；同输入两次逐字节相等（邻接按 FQN 序、边按 `(from, to)` 序），零跨调用缓存（连续两次调用间无 `static` / `OnceCell` 单点） | 新增 |
| `ResolveInput` | 边界 | 四键齐备（三组 owned `Vec<String>` + `includeFiles: bool`）；三键任意单给 / 两两组合 / 三者全给均可调用（三组全空由调用方与领域层各自拒，不产出空切片）；`files` 入参序即出线序；`elements` 的参数描述按截断口径（见 AgentRuntime 章 `resolve_payload` 行） | 新增 |
| `ResolveReport` | 边界 | 七键在空输入与满输入两场景下恒在场（含空数组），`serde` 的 `skip_serializing_if` 在 `resolve.rs` 代码面零命中 | 新增 |
| `ResolveModel` | 正向 | 三计数与语料对拍：本仓实测 54 / 48 / 142；合成语料（3 元素 / 2 带 path / 1 关系）逐项 | 新增 |
| `ResolveCoverage` | 边界 | 六键（含 `truncated`）；五计数与 `matches` / `elements` / 入参对拍；排除面命中（既有 `exclude` 规则）时 `excluded = 1` 且该条 `element = null`、`excluded` 非空串；`elements` 计数 = `elements[]` 长度；`files` 是输入真值（输入级截断后仍为真值，`truncated` 单独标记）；输入未超上限（单键 / 两两组合 / 三键全给）⇒ `truncated = false` | 新增 |
| `ResolveMatch` | 边界 | 八字段；`via` 三态：`path` 命中（`matched` 非空）/ `generated` 恒等命中（`matched = null`）/ 无主（三字段皆 `null`）；`containsElements` 按 Q-5 正文口径 = 覆盖该文件的元素数（去重；`archi_tool.rs` 实测 2，非示例占位 `0`）；非源码文件 `source = false` 不入 `gaps.unowned` | 新增 |
| `ResolveElement` | 正向 | 十四字段逐项（`fqn` / `kind` / `gate` / `summary` / `modelFile` / `modelLine` / `path` / `entry` / `children` / `descendants` / `assets` / `gaps` / `neighbors` / `files`）；`files` 仅 `includeFiles = true` 时非 `null`；`elements[]` 只对本次命中元素出线（去重） | 新增 |
| `ResolveEntry` | 边界 | 三字段互斥且最多一者非空：`path` 有值 / `absence ∈ {undeclared, disabled}` / `problem` 非空三态各一例；`entry` 是 `ArchiResolvedEntry` 的镜像（wire 逐字相同、映射在 `resolve.rs`）；`absence` 是线格式 `string`、`path` 可空 | 新增 |
| `ResolveAssets` | 边界 | `applicable` + 三段独立 `present` 的四组合 `(true,true)` / `(true,false)` / `(false,true)` / `(false,false)` 逐例；MUST NOT 出现「缺一份则三段全空」 | 新增 |
| `ResolveAsset` | 边界 | 两键 `{path, present}`；`path = null`（无落点）与 `present = false`（有落点但不在盘）两态可辨；`ResolveAsset.path` 在资产缺失时仍给派生串（仅无 `path` 元素为 `null`） | 新增 |
| `ResolveAssetFiles` | 正向 | 四列各出 `ResolveAssetFile`；零资产元素在该列零条目；`model` 列恒在场（每条被查元素一条） | 新增 |
| `ResolveAssetFile` | 边界 | 三键 `{element, path, present}`；`element` 为拥有该落点的 FQN；模型声明列可多条 | 新增 |
| `ResolveGaps` | 边界 | 六数组键恒在场、空则 `[]`；`unowned` 只收源码文件；`paths` 只收 `requires_path()` 且 `path` 空（`composite` 豁免）；`entries` 三态非 `Resolved` 且非 `Disabled` 才入 | 新增 |
| `ResolveNeighbors` | 边界 | 一跳双侧各 ≤ 20、超限 `truncated = true` 且清单截断；`dependsOn` / `dependedBy` 与 `archi_detail` 同名同序（同 `ModelGraph` 单点） | 新增 |
| `ResolveNeighbor` | 边界 | 两键 `{target, description}`；出 / 入同形；零占位符（`description` 缺席按模型原文，不补 `——`） | 新增 |
| `ResolveRegion` | 边界 | 六键恒在场（含 `query` 回显与 `truncated`）；四类；`equal` 与 `inside` 不重复计入（`p == Q` 只入 `equal`）；`partial` 元素不出现在 `inside`；每类序 = FQN 序 | 新增 |
| `RegionEntry` | 边界 | 三键 `{fqn, paths, children}`；`paths` 是命中的 `path` 条目原文（不是归一后的路径） | 新增 |
| `RegionPartial` | 边界 | 三键 `{fqn, insidePaths, outsidePaths}`；两份清单合计为该元素的全部 `path` 条目；`Desktop.Shell` 实测 2 / 3（AC-4 第二例的读数锚） | 新增 |
| `ExpandRequest` | 边界 | 三键 `{element, direction, depth}`；`element` 必填；`direction` 走 `TraceDirection`（`$ref`）；`depth` 闭区间 1..3；owned 请求类型（零生命周期位，C14 能力边界②） | 新增 |
| `ExpandReport` | 正向 | 八键恒在场（`root` / `direction` / `depth` / `nodes` / `edges` / `frontier` / `counts` / `truncated`），空邻域时三数组为 `[]` 而键不省略 | 新增 |
| `PathRequest` | 边界 | 三键 `{from, to, direction}`；`from` / `to` 必填；`direction` 只收 `in` / `out`（`both` 在该动作由执行体 `Err`） | 新增 |
| `PathReport` | 正向 | 七键恒在场；`found = true` 时 `counts.nodes = counts.edges + 1` 且首尾节点为 `from` / `to`；`found = false` 时 `nodes` / `edges` 为空数组、`counts` 与两数组长度一致（本行只钉 `design.md` 明写的关系，MUST NOT 额外钉 `counts` 的具体零值形态） | 新增 |
| `SubtreeRequest` | 边界 | 单键 `{element}` 必填；缺键 ⇒ 请求类型反序列化拒绝（执行体 `Err`） | 新增 |
| `SubtreeReport` | 边界 | 五键恒在场（`element` / `nodes` / `edges` / `counts` / `truncated`）；清单被裁剪时 `counts` 仍真值（MUST NOT 用清单长度充当计数） | 新增 |
| `EdgeRequest` | 边界 | 两键 `{from, to}` 必填；未声明的元素对同样可作请求（`declared = null` 不是错误） | 新增 |
| `EdgeReport` | 边界 | 八字段恒在场；`declared` 两态（`null` / `PairDeclared` 五字段）；`occurrences` 形状与 `drift` 同一聚合；零 `remedy` 一类政策位 | 新增 |
| `TraceNode` | 正向 | 五字段；根的 `distance = 0`、`distance ≤ depth`；`summary` 缺席为 `null`（零 `——` 拼接、零占位符）；`path` 为数组（多 `path` 元素逐条） | 新增 |
| `TopologyEdge` | 边界 | 五字段；`apis` / `types` 缺省空数组且**字段不省略**；顺序 = 模型原文（不排序、不归一）；类型名是 `TopologyEdge`（`trace_edge` 的派生别名 `TraceEdge` 与它相撞，`design.md` C14 ⑥） | 新增 |
| `FrontierNode` | 边界 | 三键；线上入边数键名恒为 `in`（`#[serde(rename = "in")]`、本地名 `r#in`），**MUST NOT** 出现 `inDegree`（Q-16 ④ 的机械读面）；`out` / `in` 与 `counts.frontier` 对拍 | 新增 |
| `TraceCounts` | 边界 | 三键 `{nodes, edges, frontier}`；与三个数组长度逐项相等；被截断时仍是真值 | 新增 |
| `SubtreeEdges` | 边界 | 三列 `{internal, incoming, outgoing}`，每类受上限约束；与 `SubtreeCounts` 分类型（清单与真值两件事） | 新增 |
| `SubtreeCounts` | 正向 | 三类边计数真值（不受清单上限影响）；`Backend.Core` 实测 `internal 9 / incoming 28 / outgoing 0`（AC-2 的读数锚） | 新增 |
| `TraceOccurrence` | 边界 | 四键 `{file, line, specifier, typeOnly}`；wire 与 `ArchiDriftOccurrence` 逐字相同（镜像映射在 `relation.rs`）；`line = 0` 只在无具体行时出现 | 新增 |
| `TraceDirection` | 边界 | 三值封闭（`in` / `out` / `both`）；**内部定义**——被 `ExpandRequest` / `PathRequest` 字段位 `$ref` 传递引用、不在 `properties` 导出（`design.md` v4 ⑤）；`trace_path` 只收 `in` / `out` | 新增 |
| `PairFacts` | 正向 | 六字段恒在场；未声明对 ⇒ `declared = null` 且 `used` 非空；已声明对 ⇒ `PairDeclared` 五字段；`scannedFiles` 为真值（0 是有效信号） | 新增 |
| `PairDeclared` | 边界 | 五字段 `{description, apis, types, modelFile, modelLine}`；缺省清单为空数组、字段不省略 | 新增 |
| `ArchiDriftKind` | 边界 | 九值封闭（末位 `apiWithoutPath`、前八序不变）；`ALL.len() == 9`、逐值 `as_str`、`drift_fix_scope` 九行（新值 → `FixScope::Path`）；`REPORT_VERSION` 仍 4；`ArchiApiFindingKind` 十一值与 `FixScope::ALL` 九值零改动；手写枚举退场、由 `$defs` 生成枚举（Q-20：既有八值变体文案逐字照抄 ⇒ 绑定 JSDoc 不变） | 修改 |
| `relation_detail` 薄包装 | 回归 | 同一 `(from, to)`：`relation_detail` 结果 == `edge_facts` 投影 + 「`declared` 非空」约束（等价性断言）；关系缺席时 `Err` 文案与 `modelFile` / `modelLine` 语义**逐字不变**；既有 `relation_test.rs` 断言逐条复跑仍绿 | 回归 |
| `owner_match` | 正向 | `via = Path`：命中 `path` 条目 ⇒ `{ fqn, matched: Some(<归一后条目>), via: Path }`；`via = Generated`：生成物恒等命中 ⇒ `matched = null`；未命中 ⇒ `None` | 新增 |
| `owner_of` 等价 | 回归 | 既有 `owner_test.rs` 用例逐条复跑（签名与行为不变）；等价性断言：`owner_of(p)` 的 `Element{fqn}` == `owner_match(p)` 的 `fqn` 投影、`None` 两侧同判 | 回归 |
| `OwnerVia` / `OwnerMatch` | 边界 | `OwnerVia` 恰两变体（零 `ALL` 常量、零 `as_str`——进程内派生态）；`OwnerMatch` 三字段；两类型零 `Serialize` / 零 `specta::Type` 派生（源码自证 `pub(crate)`、不进契约） | 新增 |
| `module_overview` 删除 | 回归 | **代码面** `include_str!("dto.rs")` 零 `fn module_overview`；`dto_test.rs` 内 `module_overview` 用例与断言已移除、原判据改由 `search` 承载；`ArchiElementBrief` / `to_brief` / `has_path` 仍在（`archi_search` 仍用——既有 `dto_test` / `search_test` 断言复跑） | 修改 |
| `ElementKind::requires_path` | 边界 | 三值全遍历：`Package` / `Module` ⇒ `true`、`Composite` ⇒ `false`；`resolve.gaps.paths` 与 `drift` ④ 段 `noPath` 分档同用它——代码面零 `matches!(kind, …)` 第二份判据 | 新增 |
| `ElementKind::allows_multiple_paths` | 边界 | `Package` ⇒ `false`、`Module` / `Composite` ⇒ `true`；`parse/toml.rs` 的行内 `kind != ElementKind::Package` 已改调本方法（**代码面**自证零命中该行内比较）；既有「`package` 双 `path` ⇒ `invalidValue`」断言与文案逐字不变 | 修改 |
| `missing_element_error` 末句 | 修改 | 两形态末句均为「不知道 FQN 时用 archi_search 检索」：有候选四段多行（首行回显原文 → `近似候选：` → 候选行 → 末句）/ 零候选单行；候选算法与候选行渲染**逐字不动**（`suggest_test.rs` 既有断言复跑）；「省略 element 参数可看全部元素薄概览」全文零命中 | 修改 |
| 其余三处「元素不存在」零随动 | 回归 | 源码自证：`relation.rs` 的 `元素不存在：{from}（模型共 {} 个元素）`、`api/mod.rs` 的 `元素不存在：{element}（模型共 {} 个元素）`、`edit/messages.rs` 的 `ElementNotFound` 逐字在位；三者与 `bootstrap` 支零 `近似候选` 行 | 回归 |
| 文案换名面 | 回归 | `api/schema_test.rs` 的 `SCHEMA_WRITER_NOTICE` needle 由「`archi_api` 的 `check`」改「`archi_check`」，`archi_schema` 生成片段内旧句零命中；`dto.rs` 的 `INTERFACE_UNREADABLE` 含 `archi_check`（`abstract_note` 断言 `contains("check")` 判据不变）；`api/schema.rs` 两处 `ApiError::Contract` 改述「按 `ref_relative(本元素, 目标元素)` 的规范形直接写」且「当前串 / 期望串」并列逐字保留；`api/render.rs` / `api/contract.rs` / `model.rs` / `suggest.rs` 四头注释换名（代码面零 `archi_api` / 零 `archi_generate`） | 修改 |
| IPC 命令名保留 | 回归 | **代码面**自证 `dto.rs` 内作为 IPC 命令名的 `archi_module` / `archi_drift` 两处逐字保留（`:843` / `:866` 两行上下文），`api/mod.rs` 的 `archi_api_check` 同理；零改命令名 | 回归 |
| `ArchiDriftKind` 九值（词表面） | 边界 | `ALL.len() == 9`、逐值 `as_str`（末位 `apiWithoutPath`、前八序不变）、`drift_fix_scope` 九行（新值 → `FixScope::Path`）；`REPORT_VERSION` 仍 4；`ArchiApiFindingKind` 十一值与 `FixScope::ALL` 九值零改动；`tests/vocabulary_test.rs` 的逐值对拍同批改九值 | 修改 |
| `apiWithoutPath` composite 构造 | 正向 | `kind = composite`、`api = declared`、`path` 空、`<叶段>.schema.json` 在盘 ⇒ `model.warnings` 含一条 `kind = "apiWithoutPath"`：`from` = 该 FQN、`message` **三要素**（点名 FQN 与 `kind` / 「接口面不在任何判据射程」/ 「`schema` 在盘但从未被读取」+ 派生路径串）、`occurrences` 该元素一条；`noPath` **不**产出（`composite` 豁免） | 新增 |
| `apiWithoutPath` 与 `noPath` 并列 | 边界 | `kind = module` 同组合 ⇒ `model.warnings` **同时**含 `noPath` 与 `apiWithoutPath` 两条、各带自己的 `message`（前者只说缺 `path`）；`apiWithoutPath` 的 `occurrences` 恰一条（schema 派生落点 + `line = 0`）、`noPath` 的为空数组；删掉任一条即测试红 | 新增 |
| `apiWithoutPath` 不进 `passed` | 回归 | 报告除该条目外零 `errors` / 零结构错 / 零 error 档 `apiFindings` ⇒ `passed = true`、`status = "warnings"`；条目不出现在 `errors[]` 与 `apiFindings[]`；`passed()` 三合取与 `status` 推导零改动 | 回归 |
| `apiWithoutPath` 判据恰两条 | 异常 | `api = none` + `path` 空 ⇒ 零 `apiWithoutPath`（`composite` 与 `module` 各一例）；`declared` + 有 `path` ⇒ 零条目；`declared` + 空 `path` + schema **不在盘** ⇒ 仍产出（不把在盘当门槛）；不判 `kind`（`package` / `module` / `composite` 一致产出） | 新增 |
| `apiWithoutPath` 语料与金样 | 回归 | **前提改正**（`ApiStatus` 缺省即 `declared`，省略 `api` 键等价于声明）：`expected/api-class-missing.full.json`（`App` 显式 `path = []`）/ `api-class-ref.full.json` / `api-internal-def.full.json` / `api-protocol-map.full.json` / `target-unowned.full.json`（`App` 省略 `path`）的 `modelWarnings[]` **各恰新增一条** `apiWithoutPath`（`from` = `App`、`occurrences` 单条派生 schema 落点 + `line = 0`、`message` 三要素含 `kind`）；其余 **16 份 `.full.json`** 与 3 份 `.incremental.json` 逐字节不变；`status` / `passed` 不受影响、`dsl/**` 与 `perf.rs` 零改动（既有 `golden_test.rs` 复跑逐字相等） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 `TempDir` 模型树） | 测试内自建 `TempDir` + 真实 `graph/model/*.toml` + `models/**/*.{md,schema.json}` + 源码文件；**不注入 fs 替身**——`resolve` 的三资产在盘与 `trace` 的装载都依赖真实盘面，替身会让「缺口分类」与「空模型合法」不可辨 | `resolve` / `trace_*` / `edge_facts` / `owner_match` / `apiWithoutPath` 全部用例 |
| 无 mock（真实扫描面） | `edge_facts` 与 `trace_edge` 走真实 `scan`（沿用 `relation_test.rs` 同款夹具）；**不替身**源码扫描器——替身会让「同一 `edge_facts` 单点」失去可判形态（两处各自求差也照样绿） | `trace_edge` / `edge_facts` 两桶与扫描面 / `scannedFiles = 0` |
| 无 mock（语料内存快照） | 本仓真实语料快照（54 元素 / 142 关系 / `Backend.Core` 子树 9 节点 / `archi_tool.rs` 覆盖元素 2 个）以 `Model` 直构造，不经读盘；合成语料按 `search_test.rs` 的 `element(fqn)` 构造器形制 | 两个绝对读数行（expand 2 跳、subtree 9/28/0）与各计数行 |
| 无 mock（源码自证 `include_str!`） | 单点、零解析、零第二份对账、零线面、字段面与换名一律读真实源文件（`resolve.rs` / `trace.rs` / `relation.rs` / `dto.rs` / `parse/toml.rs` / `api/*.rs`），**先剔注释行再计数**（`dto.rs` 的注释面含与代码面同形字样，未过滤即恒红） | 零解析 / 零第二份求差 / 零 `specta` / `module_overview` 删除 / `requires_path` 单点 / 文案换名 / IPC 命令名保留 |
| 无 mock（零时钟 / 零网络 / 零子进程 / 零随机） | 判据全是纯计算 + 进程内目录；唯一「外部状态」是 `TempDir` 的进程内计数器，不影响断言 | 全部用例 |

---

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/runner_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/policy_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/mod_test.rs

**粒度判定**：入口已声明（`…/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/*.rs` / `compose.rs` / `archi-knowledge.md` 都是模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（12 份，全部为既有 sidecar）。

**测试面**：无有效契约（`AgentRuntime.schema.json` 不在盘，`design.md` R11 明写契约真值归后续 change）⇒ 取 `design.md`「公共函数 / API」7 行 + 类型 `CheckScope`（缺口见 `## 不可测试项 1`）；工具定义面、名字清单、矩阵、知识文本、收口载荷按 C7–C12 作为**模块内面**直测（它们是本批行为变化的载体，且 `design.md` 变更清单逐行为其登记了 sidecar 随动）。

**用例分配**（只列本次承载新判据的分配；其余既有断言在各自 sidecar 原地复跑）：

| 测试文件 | 承载的用例 |
|---|---|
| `sdk/archi_tool.rs` → `sdk/archi_tool_test.rs` | `detail_payload` / `check_payload` / `contract_payload` / `resolve_payload` / `trace_payload` 全部行 |
| `sdk/archi_drift_view.rs` → `sdk/archi_drift_view_test.rs` | `check_problems` 九行 + `CheckScope` 一行 |
| `sdk/mount.rs` → `sdk/mount_test.rs` | 定义面六行（registry 19 / 五只读三写 / `detail` ≤1500 B / `check` 参数面 / `contract` 六句 / `resolve`+`trace` 四句）+ 旧名零命中一行 + 写工具定义零随动一行 |
| `sdk/runner.rs` → `sdk/runner_test.rs` | `mint_archi_context` 三行 |
| `compose.rs` → `compose_test.rs` | `archi_matrix` 七行（九格 / `detail ⇒ resolve` / `trace` 两格 / `contract` 两格 / 写权对拍 / 臂 15 / 计数 17） |
| `sdk/tools.rs` → `sdk/tools_test.rs` | 八名再导出与 `input_path` 恒 `None` 一行 |
| `archi-knowledge.md` → `archi_knowledge_test.rs` | 知识面四行 |
| `sdk/preclose.rs` → `sdk/preclose_test.rs` | 收口载荷四行 |
| `lib.rs` → `lib_test.rs` | 写盘端口注入面一行（「端口只在 `archi_contract` 执行臂被调用」文案换名） |
| `sdk/policy_test.rs` / `sdk/loop_test.rs` / `sdk/protect/mod_test.rs` | 19 项封闭名集换面 / 常量改名编译断 / 八名表换面（各一行，均在模块级章节内） |

#### 待测功能

**`design.md`「公共函数 / API」（7 行；本模块无接口定义）**

- `detail_payload(&self, input: &Value) -> Result<Value, String>`: `element` 必填（空白 / 缺席 ⇒ `Err` 指路）；`file` / `files` / `dirs`（及同族 `path` / `dir`）显式点名拒绝；词汇外键一律点名；删薄概览分支
- `check_payload(&self, input: &Value) -> Result<Value, String>`: 零参恒全仓；`elements` / `files` 判定后过滤（`passed` / `status` 恒按全量）；退役键 `scope` / `mode` / `root` 显式拒；响应由 `check_problems` 投影（执行体零拼装）；`artifacts` 取 `archi::api::artifact_check(root)` 并**原样传入**——该调用失败即本工具 `Err`（MUST NOT `.ok()` 吞成空三列，C8 / C9 / Q-16 ②③）
- `contract_payload(&self, input: &Value) -> Result<Value, String>`: `action ∈ {bootstrap, generate}`；`bootstrap` 调 `archi::bootstrap` 出 `{schema, doc}` 零写盘；`generate` 渲染 → 逐份 `ProtectRules` → 端口写盘（原 `generate_payload` 三步逐字沿用）
- `resolve_payload(&self, input: &Value) -> Result<Value, String>`: 键集校验（至少一键、词汇外键拒、`includeFiles` 非 bool 拒）→ `archi::resolve` → `to_value` → `cap_result`；按值构造 `ResolveInput`（零借用）
- `trace_payload(&self, input: &Value) -> Result<Value, String>`: `action` 四值分派到四个 `archi::trace_*`（动作词表在本层）→ 各动作必填校验 → `to_value` → 插入 `action` 键 → `cap_result`
- `check_problems(report: &Report, artifacts: &archi::ArchiApiCheck, scope: Option<&CheckScope>) -> Value`: 工具响应与收口 notice 的唯一投影；档位分槽 + `CHECK_BUDGET_BYTES = 24 KB` 预算聚合（warn 档超预算聚合为 `{kind, count, message, hint}`，**聚合项仍带 `message`**）+ `truncated` 与分槽计数；零计数键。`artifacts` **非 `Option`**（C9）
- `mint_archi_context(names: &[String], workspace_root: &Path) -> Option<ArchiContext>`: 签名不变；present 判据改八名任一在场；不再接 `with_generate`

**`design.md`「类型定义」**

- `CheckScope { elements: Vec<String>, files: Vec<String> }`: 两键并集语义（条目 `element` / `from` / `to` / `target` 或 `occurrences[].file` 前缀任一命中即保留）；空则不过滤

**本次变更的模块内面（`design.md` C7–C12 + 变更清单 + spec scenarios；承载 AC-8 / AC-9 / AC-10 / AC-12 的定义面与矩阵面）**

- 八个工具定义与准入档（`sdk/mount.rs`）: `build_registry()` 仍 19 项、五只读 `ToolTier::Read` / 三写 `ToolTier::Write`、八个均 `ToolExec::Archi`；`archi_detail` 描述 ≤1500 B + `element` required + `additionalProperties: false`；`archi_check` 零 `scope` / 零 `mode` / 零 `root`；`archi_contract` `action` 二值 + `element` 可选 + 六句描述；`archi_resolve` / `archi_trace` 四句描述（`archi_resolve` 的 `elements` 参数描述按 C1 截断口径，不写 `Err`）；两处 `archi_scaffold` 循环引用清零
- archi 名清单与路径参数面（`sdk/tools.rs`）: 八名再导出换面、`input_path` 对八名恒 `None`（沙箱改写面原样返回）
- `(phase, role)` 矩阵与 archi 臂（`compose.rs`）: `archi_matrix` 九格（6 / 8 / 3 / 8 / 3 / 3 / 3 / 2 / 2）、`detail ⇒ resolve` 单向不变量、`trace` 只两处 + 臂、`contract` 只两处 + 臂、写权对拍集 `{element, relation}`、archi 臂 15 项
- 知识骨架（`archi-knowledge.md` + `archi_knowledge.rs`）: 「全相位读四件 + 两格例外 + 写两件」、探索顺序五问、五个旧名零命中、七段结构逐段保留、体量锚重测冻结
- 收口载荷（`sdk/preclose.rs`）: `check_problems(&report, &artifacts, None)` + `changedAssets`；`artifacts` 取 `archi::artifact_check`；`drift::check` 与 `artifact_check` 任一 `Err` 走 `archi_preclose_skipped`
- 写盘端口注入面（`lib.rs` + `sdk/protect/mod.rs`）: 两处 doc 注释指路 `archi_contract`；`ProtectRules` 八名表换面（规则集与三路分派零改动）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `detail_payload` 命中面 | 正向 | `element = "Backend.Core.Archi"` ⇒ 响应键面含 `element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash` / `assets` / `reading`；零 `module_overview` 薄概览键、零 `docs` / `warnings` 数组 | 修改 |
| `detail_payload` 无参 | 异常 | `{}` / `element = ""` / `element = "   "` ⇒ `Err` 且文案同时指路 `archi_resolve`（坐标）与 `archi_search`（发现）；响应体为空（零 `fqn` 数组、零 8900 B 量级载荷） | 新增 |
| `detail_payload` 未知键 | 异常 | `{element, file}` / 仅 `{files}` / 仅 `{dirs}` 三例 ⇒ 均 `Err` 且文案点名非法键并指路 `archi_resolve`；`file` MUST NOT 被静默忽略后照常返回详情；三例零写盘、零副作用（AC-9） | 新增 |
| `detail_payload` 与 `dto` 单点等价 | 边界 | 同一 `element` 下 `detail_payload` 输出 == `dto::module_detail` 投影（执行体零拼装、零二次投影——同一份 `Value` 逐键相等） | 新增 |
| `check_payload` 零参形状 | 正向 | `{}` ⇒ 全仓判定；键集恰 `passed` / `status` / `errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` / `structuralErrors` / `suppressed` / `truncated` / `artifacts`；零 `counts` / `model` / `modelHash` / `durationMs`（AC-5） | 修改 |
| `check_payload` 范围过滤 | 正向 | `elements = ["Backend.Core.Checks"]` ⇒ 只保留 `element` / `from` / `to` / `target` 命中者；`files = ["packages/…/crates/core/checks/"]` ⇒ 按 `occurrences[].file` 前缀命中；两者 `passed` / `status` 与无参**逐例相等**（判定恒全量）（AC-6） | 新增 |
| `check_payload` 退役键 | 异常 | `scope = "summary"` / `mode = "full"` / `root = "…"` ⇒ 各 `Err` 并点名合法键 `elements` / `files`（MUST NOT 静默忽略、MUST NOT 按缺省执行） | 新增 |
| `check_payload` 坏输入面 | 异常 | 坏模型 ⇒ `Err` 携 `file:line` 诊断；配置非法（`ignore` 第 N 条缺 `to`）⇒ `Err` 携具体条目；扫描硬失败 ⇒ `Err` 透传 `CheckError::message`；三例 MUST NOT 返回部分结果、MUST NOT panic | 修改 |
| `check_payload` 重复调用 | 边界 | 同一轮内连续两次零参调用 ⇒ 两次响应逐字节相等（零 `durationMs` 一类时间量、零跨调用缓存） | 新增 |
| `check_payload` artifacts 失败即 `Err` | 异常 | `archi::api::artifact_check(root)` 失败（构造坏 schema / 坏装载）⇒ 本工具 `Err` 透传诊断（**MUST NOT** `.ok()` 吞成空三列、**MUST NOT** 返回 `{ mismatched: [], orphaned: [], missing: [] }` 的 fail-open 形态）；同场景下 `preclose` 走 `archi_preclose_skipped` 而非空 artifacts（C8 / C9 / Q-16 ②③；**代码面**自证 `check_problems` 的 `artifacts` 形参非 `Option`） | 新增 |
| `contract_payload` bootstrap | 正向 | `action = "bootstrap"`、`element = "App.Auth"` ⇒ `{ schema, doc }` 两段：`schema` 含 `$id` / `title` / `properties` 占位与 `$defs`，`doc` 只有 H1 + 一句指引；调用前后架构域字节逐字不变（AC-8） | 新增 |
| `contract_payload` generate 幂等 | 正向 | `action = "generate"` 连续两次 ⇒ 第一次 `written` 与盘上实际变化一一对应、第二次 `written` 为空且全部目标进 `unchanged`；期间未变生成物 `mtime` 不变；三键恒在场；第二次调用前后 `lib.i.rs` 字节不变（生成物随 §C14 由 `archi_contract(generate)` 产出，MUST NOT 手改） | 新增 |
| `contract_payload` 动作与互斥 | 异常 | `action = "check"` ⇒ `Err` 点名 `bootstrap` / `generate` 并指路 `archi_check`；`action = "generate"` + `element` ⇒ `Err` 点名互斥；`bootstrap` 缺 `element` ⇒ `Err` 点名必填；三例零写盘（AC-9 迁移面） | 新增 |
| `contract_payload` 上下文与坏模型 | 异常 | 端口未装配 ⇒ `Err` 点名装配缺失（响应**不带** `written` 键，不是空数组）；坏模型 ⇒ `Err` 带 `file:line`；元素根重复 ⇒ `Err` 含「元素根重复（共 N 处）」+ 两侧 FQN；三例零写盘、不 panic、run 不中断 | 新增 |
| `contract_payload` 冲突整批 | 边界 | 应生成集里任一份命中 `write_protection.files` 规则（其余不命中）⇒ `conflicts` 恰含该份 + `reason`、`written` / `unchanged` 皆空数组、命中之前的其它目标也不写（字节零变化）；返回 `Ok` 而非 `Err` | 新增 |
| `contract_payload` 零产出 | 边界 | 三成因（未写 `.schema.json` / `properties` 与 `$defs` 皆空 / 入口未解析）⇒ `written = []` + `unchanged = []` 且 `Ok`；对照「schema 有 op + 显式声明 `entry` 而文件未落盘」⇒ `written` 非空 | 新增 |
| `contract_payload` 政策位退役 | 边界 | `ArchiContext` 字段面零 `generate`、零 `with_generate`（**代码面**自证 `archi_tool.rs` / `runner.rs`）；响应零 `remedy` 键；`SCAFFOLD_TEMPLATE` / `scaffold_draft` / `scaffold_payload` / `api_payload` / `link_payload` 零命中 | 修改 |
| `resolve_payload` 透传 | 正向 | `files` 单键 ⇒ 调 `archi::resolve` 后 `to_value`（键集与 core `ResolveReport` 同构、零改写零重排）；结果经 `cap_result` 出线 | 新增 |
| `resolve_payload` 入参校验 | 异常 | 三键全缺 ⇒ `Err`（至少一键）；词汇外键 ⇒ `Err` 点名；`includeFiles` 非 bool ⇒ `Err`；`elements` 超 100 **不在执行体判 `Err`**——core 截断后原样透传（`coverage.truncated = true`，C1 / Q-16 ①） | 新增 |
| `resolve_payload` 上限形态 | 边界 | core 返回 `truncated = true`（输入级 `files` / `dirs` / `elements` 与邻居 / `region` 各处）时响应仍是**合法 JSON**（零 `cap_result` 半截）；`includeFiles = true` 时 `elements[].files` 非 `null` 且截断留痕；`elements` > 100 走 `coverage.truncated = true` 而非 `Err` | 新增 |
| `trace_payload` 四臂 | 正向 | `action` 四值逐格 ⇒ core 对应 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`），响应以 `action` 打标；四臂键集各自完整（`expand` 有 `frontier`、`edge` 有 `declared`） | 新增 |
| `trace_payload` 校验 | 异常 | `action` 词汇外 ⇒ `Err` 点名四值；`expand` / `subtree` 缺 `element`、`path` / `edge` 缺 `from` / `to` ⇒ 各 `Err`；`depth = 0` / `4` ⇒ `Err` | 新增 |
| `trace_payload` 确定性 | 边界 | 同一入参连续两次调用逐字节相等（执行体零重排、零缓存） | 新增 |
| `check_problems` 逐条给原因 | 正向 | 五类条目槽位（`errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings`）每项均含 `kind` + 主体 + `message`；漂移与契约条目另含 `occurrences`（`file` + `line`）；`suppressed` 每条含 `from` / `to` / `via` / `reason` / `file` / `line`（MUST NOT 退化为计数）（AC-5，预算内口径） | 新增 |
| `check_problems` artifacts 同源 | 正向 | `artifacts` 三列（`mismatched` / `orphaned` / `missing`）与 IPC `archi_api_check` 逐条相等（同一 `archi::artifact_check`）；响应零 `remedy` 键；调用前后磁盘字节相同 | 新增 |
| `check_problems` B 方案裁剪 | 边界 | 构造超 24 KB 报告（数十条 warn 资产缺口 + 两条 error 档）⇒ `errors` / `apiErrors` 逐条全量（一条不丢）；`apiWarnings` / `warnings` 退化为 `[{kind, count, message, hint}]`——**每条聚合项带 `message`**（该类问题的成因与处置方向）且 `count` 为真实条数、`hint` 指向「用 `elements` / `files` 缩小范围」；`truncated = true` 且分槽计数留痕；`passed` / `status` 不受裁剪影响（AC-7） | 新增 |
| `check_problems` 预算内 | 边界 | 预算内 ⇒ 五槽位全量、`truncated = false`、零计数位（计数只允许出现在**被裁剪的 warn 槽**）；`CHECK_BUDGET_BYTES` 是唯一数字单点（源码自证 `24 * 1024` 恰一处） | 新增 |
| `check_problems` 范围过滤 | 边界 | `scope = Some({elements, files})` ⇒ 只保留命中条目；`passed` / `status` **在过滤前**取值；过滤不改条目档位（同一条在范围内外 `kind` 与槽位不变） | 新增 |
| `check_problems` 零计数键 | 边界 | 响应键集零 `counts` / `model` / `modelHash` / `durationMs`；`ArchiApiFinding.tier` 仍 `#[serde(skip)]`（**代码面**自证）、零新增 DTO 字段、分槽在投影层按内存态完成 | 新增 |
| `check_problems` 空报告 | 边界 | 零 findings / 零 warnings 的报告 ⇒ 九键（`errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` / `structuralErrors` / `suppressed` / `truncated` / `artifacts`）恒在场且数组位为空数组（`truncated = false`）、`passed` / `status` 按全量取值 | 新增 |
| `mint_archi_context` 八名判据 | 正向 | 八名逐一单名在场 ⇒ `Some(ctx)`；全部不在（如 `["read"]`）⇒ `None`；判据仍「名字清单包含」，零 phase 依赖 | 修改 |
| `mint_archi_context` 新两名不漏 | 边界 | 清单仅含 `archi_trace` / 仅含 `archi_resolve` ⇒ 均铸造 `Some(ctx)`（旧判据漏这两名即红）；`archi_contract` 单名亦铸造 | 新增 |
| `mint_archi_context` 铸造面 | 回归 | 铸造形态不变：签名与返回类型逐字相同、`.with_generate(...)` 调用在 `runner.rs` 代码面零命中、per-turn 上下文携带 root + 模型读面 + 写盘端口 | 回归 |
| `CheckScope` | 边界 | 两字段皆 `Vec<String>`；`elements = []` 且 `files = []` 等同「不过滤」（零条目被剔除）；两键并集语义（同一报告下 `elements` 命中与 `files` 命中的条目都保留）；大小写与短名不命中（严格等值 / 前缀比较） | 新增 |
| 定义面 registry 与档位 | 正向 | `build_registry()` 恰 **19** 项（七内建 + `create_explore_note` + 五 archi 只读 + 三 archi 写 + 两 DB 只读 + `propose_config`）；五只读项 `ToolTier::Read`、三写项 `ToolTier::Write`、八个 archi 项均 `ToolExec::Archi`（AC-12） | 修改 |
| 定义面 `archi_detail` | 边界 | `element` 在 `required`、`additionalProperties: false`、描述字节 ≤1500 B；描述含五句语义（理解先调本工具 / schema 是唯一凭据 / 文档整读接口不必整读 / `resolvedEntry`+`fileHash` / 坐标与发现指路）；零 `docs`、零 `via`、零 `INDEX.toml`、零字段语法长表 | 修改 |
| 定义面 `archi_check` | 边界 | `parameters` 恰 `elements` / `files` 两可选键、`required` 为空、零 `scope` / `mode` / `root`；描述含「问题 + 位置 + 原因」「`error` 档阻断 / `warn` 档不阻断」「用 `elements` / `files` 缩小范围」三组语义，零三档措辞与零「`gate` 全 off 时」旧口径 | 修改 |
| 定义面 `archi_contract` | 边界 | `required = ["action"]`、`action` enum 二值、`element` 可选；描述六句齐备（起草 / 用法与三字段 / 零产出正常 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置）；零本仓命令名、零 `.schema.json` 是生成物表述、零 `remedy`；档位 `ToolTier::Write`（AC-8 档位支） | 修改 |
| 定义面 `archi_resolve` / `archi_trace` | 边界 | `resolve` 参数 `files` / `dirs` / `elements` / `includeFiles`（零 required，至少一键由执行体判）；`elements` 的参数描述按 C1 **截断口径**写（「超限即截断 / `coverage.truncated`」，零「`Err` 点名上限」措辞，Q-16 ①）；`trace` 的 `action` 在 `required`、四值 enum，`element` / `from` / `to` / `direction` / `depth` 可选；两份描述各四句语义与 spec 逐句对齐 | 新增 |
| 定义面旧名零命中 | 异常 | **代码面** `include_str!("mount.rs")`：`ARCHI_API_TOOL` / `ARCHI_SCAFFOLD_TOOL` / `archi_api_definition` / `archi_scaffold_definition` 零命中；`archi_element` 的 `kind.description` 与 `relations` 描述零 `archi_scaffold`（循环引用清零）、`kind.description` 为短形三值句（AC-9） | 修改 |
| 写工具定义零随动 | 回归 | `archi_element` / `archi_relation` 的 `parameters` 键集与值域、响应形状断言逐字保留；`ELEMENT_FIELD_NAMES` 八项在 `archi_element.parameters` 逐名在场（消费面从已删的 scaffold 草稿换到写工具参数面）；`SCAFFOLD_TEMPLATE` 在两 crate 源码与测试内零命中 | 回归 |
| 名清单与 `input_path` | 边界 | `sdk/tools.rs` 再导出：`ARCHI_DETAIL_TOOL` / `ARCHI_CHECK_TOOL` / `ARCHI_CONTRACT_TOOL` / `ARCHI_RESOLVE_TOOL` / `ARCHI_TRACE_TOOL` 在场，`ARCHI_MODULE_TOOL` / `ARCHI_DRIFT_TOOL` / `ARCHI_GENERATE_TOOL` / `ARCHI_API_TOOL` / `ARCHI_SCAFFOLD_TOOL` 零命中；`input_path` 对八名恒 `None`（沙箱改写面原样返回） | 修改 |
| `archi_matrix` 九格 | 正向 | 九格名字清单与 `design.md` 矩阵表逐字相等（`proposal` 6 / 两 executor 8 / 两 evaluator 3 / `test-design` 3 / `implement` 3 / `code-review` 2 / `acceptance` 2）；下发序即向量序；矩阵外 `(phase, role)` 零 archi 工具（AC-12） | 修改 |
| `detail ⇒ resolve` 不变量 | 边界 | 遍历全部 `(phase, role)` 与 archi 臂：凡清单含 `archi_detail` 必含 `archi_resolve`（九格 + 臂全成立）；**反向不成立**（存在含 `resolve` 不含 `detail` 的格——本批为 0 例，断言写成「只断一个方向」而非等价）（AC-10） | 新增 |
| `trace` 只两处 | 边界 | `archi_trace` 恰出现在 `(dev-design, executor)` / `(code-analyze, executor)` 与 archi 臂；`proposal` / 两 evaluator / `code-review` / `acceptance` / `test-design` 零命中 | 新增 |
| `contract` 只两处 | 边界 | `archi_contract` 恰出现在两处登记相位 executor 与 archi 臂；`proposal` / `implement` / `code-review` / `acceptance` 零命中（`implement` 持 `check`，`artifacts` 非空即转告用户） | 新增 |
| 写权对拍集不变 | 回归 | 遍历全部 `(phase, role)`：矩阵含 `archi_element` ⟺ `model_write_lock == None`（两方向逐格相等，臂同判）；对拍集恰 `{archi_element, archi_relation}`；`archi_contract` **不参与**（它在两处登记相位与臂被下发、`proposal` / `implement` 不被下发） | 回归 |
| archi 臂与计数 | 回归 | archi 臂 15 项、七内建全量 + 八名 + `preamble = Some(知识)` + `before_done = Some(ArchiPreclose)`；`dev-design/executor` 总名数 **17**；`db_tables` / `db_query` 恒 push 与 `ask` / `finish` / `protect` / `preamble` 四位判定逐字不变（AC-12） | 回归 |
| fail-closed 与零 archi 臂 | 回归 | `source_ref` 缺失 / 段数不足 / phase 不可识别 ⇒ 零 archi 工具 + `preamble = None`、零装配错误；`explore` / `debug` / `(test-gen, executor)` / `(archive, spec_sync)` ⇒ 零 archi 工具（既有断言按新名清单复跑） | 回归 |
| 知识面工具分层 | 边界 | `archi-knowledge.md` 含「全相位读四件」（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）+「两格例外」（`archi_trace` / `archi_contract`，措辞限定在登记与接触面的写权会话）+「写两件」（`archi_element` / `archi_relation`） | 修改 |
| 知识面旧名零命中 | 异常 | 五个旧名（`archi_module` / `archi_drift` / `archi_generate` / `archi_api` / `archi_scaffold`）与 `SCAFFOLD_TEMPLATE` 在知识文本内零命中；「读五件 / 读六件」并列零命中（AC-9） | 修改 |
| 知识面七段与体量 | 回归 | 七段结构逐段可指认（三资产分工 / 模块文档要点 / 拓扑登记两层 / 设计顺序 / 三条不可越界 / 工具面 / 留给判断）——MUST NOT 删任一段；`lf_bytes(trim_end)` 的两处精确断言与三处门限按重测值同批冻结；`build` / `knowledge` 的降级语义逐字不变 | 回归 |
| 知识面探索顺序 | 边界 | 五问逐条在场：文件 / 目录 → `resolve`；已知模块 → `detail`；追依赖 / 影响 → `trace`；哪里违反判据 → `check`；契约产物 → `contract` | 新增 |
| 收口载荷同源 | 正向 | `archi_preclose` notice 载荷 == `check_problems(&report, &artifacts, None)` + `changedAssets`（零范围过滤）；与 `archi_check` 键集逐项相等（含 `truncated`） | 修改 |
| 收口 fail-open | 异常 | `artifact_check` 或 `drift::check` 任一 `Err` ⇒ `archi_preclose_skipped`（三面逐字不变）；`durationMs` 只留引擎日志、载荷内零命中（MUST NOT `.ok()` 吞成空 artifacts，Q-16 ③） | 回归 |
| 收口载荷零计数键 | 边界 | 载荷键集零 `counts` / `modelHash` / `durationMs`；`changedAssets` 仍以 `assets_hash` 前后比较；触发条件 T1 / T2 与事件序零改动（纯问答零 notice 复跑） | 回归 |
| 写盘端口注入面 | 回归 | 「写盘端口只在 `archi_contract` 执行臂被调用」断言文案换名后语义不变：零写盘用例仍以端口调用次数为判据；`with_artifact_writer` 字段类型与 builder 行为逐字不动 | 修改 |
| `policy` 十九项封闭集 | 修改 | `policy_test.rs` 的封闭名集换面：只读组 `archi_module` → `archi_detail`、`archi_drift` → `archi_check`，去 `archi_api` / `archi_scaffold`、加 `archi_resolve` / `archi_trace`；写组 `archi_generate` → `archi_contract`；`unreachable!("挂载清单封闭集外名 {other}")` 臂零改动；三档逐格对拍语义不变（`policy.rs` 零字节改动） | 修改 |
| `loop` 常量改名 | 修改 | `loop_test.rs` 的 `use crate::sdk::mount::{ARCHI_DETAIL_TOOL, ARCHI_SEARCH_TOOL}` 与全部引用改名（常量改名即编译断），断言文案「七通用工具保序 + `archi_detail` + `archi_search`」同步；执行臂分派 / 档位 / 直改主仓 / 自修四条用例判据不变 | 修改 |
| `protect` 八名表 | 修改 | `protect/mod_test.rs` 的 `evaluate分派逐字不变` 八名表换面（三旧名出、`archi_resolve` / `archi_trace` / `archi_contract` 三新名入）；只读工具零介入抽样的 `archi_module` → `archi_detail`；`evaluate` 三路分派与 `ProtectRules` 规则集零改动 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 写盘端口（`ArchiContext.writer`，**显式注入依赖**） | 记录型替身（沿既有 `lib_test.rs` 的 `with_artifact_writer` 注入缝）：记录调用次数与 `write(root, files)` 入参，按用例返回 `written` / `unchanged` / `conflicts` 或 `Err` | `contract_payload` 的 generate / 幂等 / 冲突整批 / 端口缺席 / 写盘零触发 |
| 模型装载错误面 | **不替身** `dto::load`：用真实坏模型 TOML（语法错 / 环 / `entryOutsidePath` / `duplicatePath` / 根重复）落 `TempDir` | `check_payload` 坏输入面 / `contract_payload` 上下文与坏模型 / `detail_payload` 坏模型 |
| 无 mock（内存 `Report` + `ArchiApiCheck` 字面量） | `check_problems` 只吃内存报告与 artifacts 值，直接构造（零 fs、零扫描）；超预算样本用「数十条 warn 条目 + 两条 error 条目」合成 | `check_problems` 九行 |
| 无 mock（真实装配） | 直接调 `build_registry()` / `mount::lookup` / `compose::archi_matrix(...)` / `mint_archi_context(...)`，不替身组合根——替身会让「矩阵单源」与「写权对拍集」失去可判形态 | 定义面五行 / 矩阵七行 / 铸造三行 / `policy` / `loop` / `protect` 三行 |
| 无 mock（真实知识文本） | 读真实 `archi-knowledge.md`（`include_str!`）与 `archi_knowledge::build` 产物，零文本替身 | 知识面四行 |
| 进程边界（文件系统） | `contract_payload` 的 `generate` 用真实 `TempDir` 模型 + schema + 入口文件；只替身**写盘端口**（进程外单点），渲染与逐份保护走真实实现 | generate 幂等 / 冲突整批 / 零产出 |

---

### Backend.Core.Workflow -> packages/desktop/src-tauri/crates/core/workflow/src/lib_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 该模块无有效契约（`Workflow.schema.json` 在盘但 `$defs {}` + `properties {}`，零 op 零类型）且 design.md 未声明公共 API 变更（本模块改动全是 src/prompts/ 文本资产 + 一行 `#[cfg(test)] mod lib_test;` 挂载，design.md 明写「prompt 是文本资产，无接口面」）；测试面改取 design.md C12 / Q-14 与该组「修改文件」子表声明的文本资产行为（8 份 md 的工具行与盘点点 + 入口同级 `lib_test.rs` 读数），用例条件取 C12 / spec `desktop-phase-prompts` 与 AC-1 / AC-9 / AC-10。 -->

**粒度判定**：入口已声明（`…/core/workflow/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；8 份 `src/prompts/*.md` 是模块内文件，**不另立文件级章节**。

**落点说明**：`design.md` 已把 `crates/core/workflow/src/lib_test.rs`（**新**）登记为**入口同级测试面**，并在 `src/lib.rs` 尾部加 `#[cfg(test)] mod lib_test;` 挂载行（与既有 `#[cfg(test)] mod state_test;` 同形；`pub mod` 五项与出口面**逐字不动**）⇒ 章节右侧的**主落点是 `src/lib_test.rs`**，承载模块级读数（出口面零随动 + 挂载行接线 + 8 份 md 经 `write::phase_table` 公开入口的可达面）；`src/write/phase_table_test.rs`（既有，改）继续承载 8 份 md × 矩阵的**跨模块硬断**（prompt 改了而它不改即红灯），按「修改既有测试文件也必须出现在章节右侧」同列。MUST NOT 把矩阵硬断搬进 `lib_test.rs`（`design.md` 明写它测的是 8 份 md 与相位表常量的对拍，不是入口级读数）。

**测试面**：无有效契约（schema 留白）+ `design.md` 零公共 API 行（修改意图 `修改行为`、产品行为零变化）⇒ 测试面取 C12 与 Workflow 组「修改文件」子表声明的**文本资产行为**（8 份 md 的工具行与盘点点）+ 既有矩阵常量（`ARCHI_TOOLS` / `ARCHI_PROMPT_MATRIX`）+ Q-14 登记的入口同级读数面。零猜测：条目全部来自 `design.md` C12 / Q-14 与 Workflow 组逐行 + spec「可提及面」表与 `#### Scenario:`，**无一条来自 grep 源文件导出声明**（本模块无新增代码导出可 grep）。

#### 待测功能

- `proposal-planner.md`: 工具行恰 6 名（`detail` / `search` / `resolve` / `check` / `element` / `relation`，零 `contract` / 零 `trace`）；架构盘点改「先 `archi_resolve(files = 锚点)` 取切片」；模式判定改 `coverage` / `gaps.unowned` 事实；自查换 `archi_check`、禁令句换 `archi_contract`
- `dev-design-planner.md`: 全八名；加 `resolve`（「涉及模块 + 禁止修改模块」→ 文件与资产落点）与 `trace`（只读确认方向与影响面、MUST NOT 借它补拓扑）；`api` → `check` + `contract`、其余三旧名换名
- `code-analyze-planner.md`: 工具面与 `dev-design-planner` 同式；执行前提句（实现已就位、前提不成立即停）在场
- `test-design-planner.md`: 工具行恰 `search` / `detail` / `resolve`；接口面来源句由 `archi_module` 改 `archi_detail`
- `implementation-generator.md`: 工具行恰 `detail` / `resolve` / `check`（零 `archi_contract`）；「定位」改 `archi_resolve`；自查句带 `elements` 范围
- `code-review-evaluator.md`: 工具行恰 `detail` + `resolve`（零 `archi_check`）；C11 正文接口面读数换 `archi_detail`
- `dev-design-evaluator.md`: `archi_detail` + `archi_search` + `archi_resolve`（零写工具、零 `check`）
- `code-analyze-evaluator.md`: `archi_detail` + `archi_search` + `archi_resolve`（CA9 读数换名）
- `src/lib_test.rs`（**入口同级读数面**，Q-14 登记）: 出口面零随动（`pub mod` 五项 + 模块边界五块清单）；挂载行接线（`#[cfg(test)] mod lib_test;` 与既有 `mod state_test;` 同形）；8 份 md 的 prompt 经 `write::phase_table(...)` 的**公开字段** `PhaseAgentSpec.prompt` 可达且工具行与本批矩阵一致；另 6 份经同一入口零 archi 字样
- 入口公开面与相位表装配（`src/lib.rs` + `src/write/phase_table.rs`，产品代码零改动）: `phase_table(workflow_type)` 两表键（`requirement` / `test-only`）与 `None` 面；`include_str!` 编译期装配（零运行时拼装、零读盘）
- 矩阵常量面（`ARCHI_TOOLS` / `ARCHI_PROMPT_MATRIX`）: `ARCHI_TOOLS` 由五旧名换本批八名、逐 md × 逐名命中与可提及面表逐格相等；四组既有断言按新工具面重写

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `proposal-planner.md` 工具行 | 正向 | 工具行恰 6 名（`archi_detail` / `archi_search` / `archi_resolve` / `archi_check` / `archi_element` / `archi_relation`）；`archi_contract` 与 `archi_trace` **零命中**（proposal 的两个撤格） | 修改 |
| `proposal-planner.md` 盘点点 | 正向 | 架构盘点句含「一次 `archi_resolve`（`files` = 锚点）取切片」与「全局视角 = `resolve` 切片（必要时 `detail` 取键名），MUST NOT 全量读取或逐元素取详情」；模式判定句读 `coverage` / `gaps.unowned` 事实，**「元素列表里有无 `path`」一类推断零命中**（AC-1 提示词支） | 修改 |
| `proposal-planner.md` 自查与禁令 | 修改 | 自查句为 `archi_check`（带拓扑类边界）+ `archi_detail`；禁令句为「MUST NOT 写接口定义 / MUST NOT 调 `archi_contract`」；`archi_drift` / `archi_generate` 零命中 | 修改 |
| `dev-design-planner.md` | 正向 | 八名齐备；含 `archi_resolve` 展开「涉及模块 + 禁止修改模块」为源码文件与契约资产落点的指示；含 `archi_trace` 的「只读确认依赖方向与影响面、MUST NOT 借它补拓扑」限定句 | 修改 |
| `code-analyze-planner.md` | 正向 | 工具面与 `dev-design-planner` 同式（八名）；执行前提句（待分析模块实现已就位、前提不成立即 `backtrack` / `stop`）在场 | 修改 |
| `test-design-planner.md` | 正向 | 工具行恰 `archi_search` / `archi_detail` / `archi_resolve`；接口面来源句为「`archi_detail` 返回的接口面是测试面的唯一来源」；`archi_module` 零命中 | 修改 |
| `implementation-generator.md` | 正向 | 工具行恰 `archi_detail` / `archi_resolve` / `archi_check`；「定位」句换 `archi_resolve`；自查句带 `elements` 范围；`archi_contract` 零命中（本相位不改契约） | 修改 |
| `code-review-evaluator.md` | 正向 | 工具行恰 `archi_detail` + `archi_resolve`；`archi_check` 零命中；C11 的接口面读数句换 `archi_detail`（原 `archi_module` 零命中） | 修改 |
| `dev-design-evaluator.md` | 正向 | 工具行 `archi_detail` + `archi_search` + `archi_resolve`；零写工具、零 `archi_check` | 修改 |
| `code-analyze-evaluator.md` | 正向 | 工具行 `archi_detail` + `archi_search` + `archi_resolve`；CA9 读数句换 `archi_detail` | 修改 |
| 八份 md 合计（旧名） | 异常 | 五个旧名（`archi_module` / `archi_drift` / `archi_api` / `archi_scaffold` / `archi_generate`）在 8 份内**零命中**；`SCAFFOLD_TEMPLATE` 零命中；`__MCP:*` / `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 零命中（AC-9） | 修改 |
| 八份 md 合计（引用纪律） | 边界 | archi 工具只给名字与用途：零响应字段复述（`modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `assets.interface` / `fileHash` / `coverage` / `region` / `frontier` 零命中）、零 `$defs` / `x-function` / `$ref`（`test-design-evaluator` 的既有例外不在本批 8 份内）、零路径模板插值 | 修改 |
| 六份零涉及 md | 回归 | `acceptance-evaluator` / `proposal-evaluator` / `implementation-evaluator` / `test-design-evaluator` / `test-gen-evaluator` / `test-gen-generator` 零 archi 工具字样（含 `archi_scaffold` / `archi_api`）——既有 `非命中md零archi字样` 断言逐字保留 | 回归 |
| `workflow` 入口出口面与挂载行（含 `src/lib_test.rs` 接线） | 边界 | **代码面** `include_str!("lib.rs")`（剔注释）：`pub mod artifacts` / `model` / `queries` / `state` / `write` 五项逐字在位、零 `pub use` 增删、模块边界 doc 的五块清单与五项逐条对应；`#[cfg(test)] mod lib_test;` 与既有 `#[cfg(test)] mod state_test;` 各一行且同形；`src/lib_test.rs` 在盘（本测试文件可编译即接线在位）。依据 Q-14「零产品代码面」 | 新增 |
| 8 份 md 经公开入口可达 | 正向 | `write::phase_table("requirement")` 与 `phase_table("test-only")` 逐相位取 `executor` / `evaluator` 的公开字段 `PhaseAgentSpec.prompt`：8 份受改 md 的 prompt 分别含其新工具行（`proposal-planner` 6 名 / `dev-design-planner` 与 `code-analyze-planner` 各 8 名 / `test-design-planner` 3 名 / `implementation-generator` 3 名 / `dev-design-evaluator` 与 `code-analyze-evaluator` 各 3 名 / `code-review-evaluator` 2 名），且五个旧名零命中；`code-analyze` 相位只在 `test-only` 表出线（`requirement` 表零该 id）、`dev-design` 只在 `requirement` 表 | 新增 |
| 6 份零涉及经入口零 archi | 回归 | 另 6 份（`acceptance-evaluator` / `proposal-evaluator` / `implementation-evaluator` / `test-design-evaluator` / `test-gen-evaluator` / `test-gen-generator`）经同一入口读到的 prompt 内零 archi 工具字样（五旧名与八新名）——既有 `非命中md零archi字样` 的入口侧等价读数，语义不变 | 回归 |
| 入口装配确定性与 `None` 面 | 边界 | 同一 `workflow_type` 连续两次 `phase_table(...)` 返回同一 `&'static [PhaseDefinition]`（`std::ptr::eq`）且 prompt 文本逐字节相等（`include_str!` 编译期装配，零运行时拼装 / 零读盘）；词汇外 `workflow_type`（含 `""`）⇒ `None`（零 panic、零空表回退） | 回归 |
| 矩阵常量面 | 修改 | `ARCHI_TOOLS` 由五旧名换本批八名（长度 8）；`ARCHI_PROMPT_MATRIX` 逐 md × 逐名命中与「可提及面」表**逐格相等**（8 改 + 6 零涉及 = 14 份）；「三工具名并集与矩阵一致」断言按新面重写后仍成立（AC-10 的提示词侧对拍） | 修改 |
| 用法标注与黑名单口径 | 修改 | 「（发现 / 定位 / 坐标 / 拓扑 / 判定 / 契约产物 / 写）」的用法标注与「零响应字段复述」黑名单保持同一口径；`implementation_generator含archi_api自检句` / `其余md零archi_api` 两组断言按新工具面重写（前者改为「含 `archi_check` 自查句」，后者改为「其余 md 零 `archi_api`」仍成立） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 md 文本） | 直接读真实 8 份 md（`lib_test.rs` 经 `write::phase_table` 的 `PhaseAgentSpec.prompt`，`phase_table_test.rs` 沿既有 `fs::read_to_string` / `include_str!` 手法），零文本替身——替身会让「零旧名命中」与「可提及面逐格」失去可判形态 | 8 份 md 的全部用例 |
| 无 mock（真实相位表装配） | 直接调公开入口 `write::phase_table(...)`、读 `PhaseAgentSpec.prompt` 公开字段；不替身相位表、不另抄一份 prompt 文本 | 入口出口面与挂载行 / 入口可达面 / 6 份零涉及经入口 / 装配确定性 |
| 无 mock（真实矩阵常量） | 直接读 `ARCHI_TOOLS` / `ARCHI_PROMPT_MATRIX` 常量并与 md 文本对拍，零第二份手抄矩阵 | 矩阵常量面 / 用法标注口径 |
| 无 mock（零时钟 / 零网络 / 零子进程） | 全部判据是文本匹配与常量对拍 | 全部用例 |

---

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop.GeneratedBindings`：`entry = "none"`（模型显式声明，`resolvedEntry.absence = "disabled"`）+ `api = none` ⇒ **无入口 / 无契约面**，按过程降级为**文件级**章节，左侧写源文件路径。**不记「建议补入口」**——`entry = "none"` 是模型声明过的合法终态（生成面即该模块的产出，无入口可指）。

**测试面**：无契约面 ⇒ 取 `design.md`「类型定义」的 `ArchiDriftKind`（修改：八值 → 九值）与生成面的既有词表回归；入口读数不提供 `lib_test.rs` 一类同级 sidecar，该模块的机械守卫是 `lib/ipc.test.ts` 的 `generatedSource` / `zodLiteralsOf`（直读生成物文本，既有手法）。

#### 待测功能

- `ArchiDriftKind`（`bindings.ts` union / `bindings.zod.ts` 的 `ArchiDriftKindSchema`）: 九值、末位 `apiWithoutPath`、前八值序不变；变体 JSDoc 逐字不变（契约描述逐字照抄旧手写 doc，Q-20）
- 生成面其余词表: `ElementKind` 三值 / `FileTreeMark` 四值 / 命令与类型表零新增（本批零 IPC 命令、零新 DTO 类型）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchiDriftKind` 九值 | 边界 | `zodLiteralsOf(bindings.zod.ts, 'ArchiDriftKind')` 恰九值、末位 `apiWithoutPath`、前八值序不变（`slice(0, 8)` 逐值对拍）；`not.toContain('ambiguousOwner')` 保留（AC-11 线面支） | 修改 |
| `ArchiDriftKind` union | 边界 | `bindings.ts` 的 union 同批九值且有序（与 zod literal 逐值相等）；`bindings.zod.check.ts` **零改动**（编译期自检桩仍通过，见 `## 不可测试项 5`） | 修改 |
| 生成面零越界 | 回归 | 重生成后 diff **只**含该一值：`ArchiDriftKind` 以外类型与命令表零 diff、`bindings.zod.check.ts` 零 diff；MUST NOT 手改生成物（由 `pnpm bindings:export` 产出） | 回归 |
| 其余词表 | 回归 | `ElementKind` 恰 `['package','module','composite']`、`FileTreeMark` 四值、`ArchiObservationKind` / `ArchiDriftMode` 等退役名零命中——既有断言逐条复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（直读生成物文本） | 既有 `generatedSource('src/types/generated/bindings.zod.ts')` + `zodLiteralsOf` 手法，零替身（替身会让「生成面九值有序」不可判） | 九值 / union 两行 |
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`，既有夹具） | 沿用 `ipc.test.ts` 既有替身；本组用例不触 `invoke`（只读文本），替身仅为同文件其余断言组共存 | 生成面零越界 / 其余词表 |

---

### packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop`：`entry` **未声明**（`resolvedEntry.absence = "undeclared"`、`problem` 非空）+ `api.status = none`（`Desktop.schema.json` 不在盘）⇒ 按过程**被迫降级**为**文件级**章节，左侧写源文件路径。**建议补入口**（`packages/desktop/src/lib/ipc.ts` 的显式 `entry`）——降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明。本组只含经裁决开放的**一个**文件：`src/lib/ipc.test.ts`（`proposal.md` 的 `Desktop` 行明写窄例外「`ARCHI_DRIFT_KINDS` 数组与两处八值 / 九值断言随九值随动」）。

**测试面**：无契约面 ⇒ 文件公开导出（`ipc` 的 IPC 运行期校验装配）+ 模块内常量 `ARCHI_DRIFT_KINDS`。

#### 待测功能

- `ARCHI_DRIFT_KINDS: readonly string[]`: 九值常量（末位 `apiWithoutPath`、前八序不变）
- `ipc`（`ipc.<cmd>` 的运行期参数 / 结果校验装配）: 本批零行为改动——只承载「新词汇值同批进入校验面」与其余断言组的零副作用

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ARCHI_DRIFT_KINDS` | 修改 | 常量扩为九项，末位 `apiWithoutPath`，`slice(0, 8)` 与 `slice(8)` 逐值对拍（前八值序不变、新值末位）；断言「逐值且有序」的语义不变（AC-11 前端面） | 修改 |
| `ARCHI_DRIFT_KINDS` 逐值放行 | 正向 | `errors[0].kind` / `warnings[0].kind` 两组 `it.each` 由八值扩到九值：九个合法值 parse 通过（含新值 `apiWithoutPath`） | 修改 |
| `ARCHI_DRIFT_KINDS` 词外拒绝 | 异常 | 词外与大小写变体一律 parse 失败：`unfulfilleddeclaration` / `unuseddeclaration` / `undeclared_dependency` / `ambiguousOwner` / **`apiwithoutpath`**（新值的小写变体）——封闭词表语义不变 | 修改 |
| `ipc` 零副作用 | 回归 | 九值随动不改变其余断言组：信封投影、参数校验失败文案、漂移上报（`ipc-drift`）三条既有组逐字不变且全绿；`bindings.ts` / `bindings.zod.ts` / `ipc-drift.ts` 仍**真实组合**（零替身） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `ipc.test.ts` 夹具（`ChannelMock` / `AccessorChannelMock`），本批零新增；生成物与 `ipc-drift` 仍真实组合 | 九值 / 逐值放行 / 词外拒绝 / 零副作用 |
| 无 mock（生成物真实读取） | `generatedSource` + `zodLiteralsOf` 直读 `bindings.zod.ts` 文本 | 九值对拍行 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|----------|----------|--------------------|------|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`（改：`validate_path` 改调 `allows_multiple_paths()`；`ELEMENT_FIELD_NAMES` 头注释换面） | `ElementKind::allows_multiple_paths` 行（源码自证 + 既有 `package` 双 `path` 的 `invalidValue` 断言复跑）；`mod_test.rs` 与 `parse/toml_test.rs` 的既有用例零改写复跑 | `design.md` C5 ③「纯重构、零行为变化（文案与 `invalidValue` 逐字不变）」 |
| `Backend.Core.Archi` | `.../core/archi/src/api/mod.rs`（改：`SCHEMA_WRITER_NOTICE` + 两处 doc 注释） | 文案换名面行（`SCHEMA_WRITER_NOTICE` needle）+ 既有 `api/check_test.rs` / `api/mod_test.rs` 的十一条判据与闸序断言零改写复跑 | 变更清单（只动**指路文案**，判据与闸序逐字不动） |
| `Backend.Core.Archi` | `.../core/archi/src/api/schema.rs`（改：两处 `ApiError::Contract` 出路句） | 文案换名面行（「当前串 / 期望串」并列逐字保留断言复跑） | 变更清单（闸 ⑦ 判据零改动） |
| `Backend.Core.Archi` | `.../core/archi/src/api/render.rs` · `api/contract.rs` · `model.rs` · `suggest.rs`（各一处注释换名） | 文案换名面行（**代码面**零 `archi_api` / 零 `archi_generate` 自证）+ 各文件既有断言复跑 | 变更清单四行（零行为变化） |
| `Backend.Core.Archi` | `.../core/archi/src/lib.rs`（改：`pub mod resolve; pub mod trace;` + 六个 op 出口 + `api_gen` glob 导出 + 两行 `#[cfg(test)] mod resolve_test; / mod trace_test;` 挂载） | `lib.rs` 出口面行 + `resolve_test.rs` / `trace_test.rs` 的编译闭合（模块能被命名即接线在位） | C1 / C2 / C14「`lib.rs` 挂 `pub mod`、六函数单点出口、类型经 `api_gen` 出线」 |
| `Backend.Core.Archi` | `.../core/archi/src/lib.i.rs`（**生成物**，改：36 类型 + 8 行签名见证，经 `archi_contract(generate)`） | 36 个具名类型行（键形与序列化面直接观察生成 struct / enum）+ `contract_payload` generate 幂等行（第二次调用 `written: []`、字节不变） | `design.md` C14 / Q-19：契约拥有响应类型、生成物 MUST NOT 手改、幂等 |
| `Backend.Core.Archi` | `.../core/archi/tests/corpus/drift/expected/{api-class-missing,api-class-ref,api-internal-def,api-protocol-map,target-unowned}.full.json`（改：`modelWarnings[]` 各追加一条 `apiWithoutPath`，`message` 含 `kind` 三要素） | `apiWithoutPath` 语料与金样行（既有 `tests/golden_test.rs` **零改动**复跑即判：五份各恰一条、其余 16 份 `.full.json` 与 3 份 `.incremental.json` 逐字节不变） | `design.md` 变更清单五行 + v4 ②「`ApiStatus` 缺省即 `declared`」的前提改正 + Q-16 ⑤；夹具随判据面改动，本身不作测试单元 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/*.md`（8 份，改） | 本模块章 8 行 md 用例 + 矩阵常量面 + 用法标注口径（md 即该模块的测试面本体：经 `lib_test.rs` 的公开入口读数与 `phase_table_test.rs` 的文本直读两路观察） | `design.md` C12 与 Workflow 组「修改文件」8 行（8 改 + 6 零涉及） |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（改：尾部 `#[cfg(test)] mod lib_test;` 挂载行；`pub mod` 五项与出口面逐字不动） | `workflow` 入口出口面与挂载行行（源码自证五项在位的同一用例即证明挂载行未扰动产品面） | `design.md` Q-14「本批只登记文件与接线，零产品代码面；用例归独立测试相位」 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（改：两处 doc 注释指路） | `contract_payload` 端口注入行 + `lib_test.rs` 写盘端口注入面行 | 变更清单（零代码面：字段类型与 `with_artifact_writer` 行为逐字不动） |
| `Backend.Infra.AgentRuntime` | `.../infra/agent/src/sdk/policy.rs`（**零改动**） | 定义面 registry 与档位行 + 写权对拍集行 + `policy_test.rs` 十九项封闭集行 | C10「准入判据单点仍『挂载清单的准入档』，零改动」（Q-4） |
| `Backend.Infra.AgentRuntime` | `.../infra/agent/src/sdk/loop.rs`（**零改动**） | 名清单与 `input_path` 行 + `loop` 常量改名行（常量改名即编译断） | 变更清单（`loop_test.rs` 仅引用面随动） |
| `Backend.Infra.AgentRuntime` | `.../infra/agent/src/sdk/protect/mod.rs`（**零改动**，仅 sidecar 八名表换面） | 定义面 registry 行 + `protect` 八名表行 | 变更清单（「`evaluate` 三路分派与 `ProtectRules` 规则集零改动」） |
| `Backend.Infra.AgentRuntime` | `.../infra/agent/src/archi-knowledge.md`（改：工具面「全相位读四件 + 两格例外 + 写两件」+ 探索顺序五问） | 知识面四行（七段结构 / 旧名零命中 / 体量锚重测 / 探索顺序五问） | 变更清单（C12；七段逐段保留、五个旧名零命中、`lf_bytes(trim_end)` 重测后同批冻结） |
| `Backend.Infra.AgentRuntime` | `.../infra/agent/src/archi_knowledge.rs`（改：模块头 doc + 体量重测冻结） | 知识面四行（七段 / 旧名零命中 / 体量 / 探索顺序） | 变更清单（`build` / `knowledge` 降级语义逐字不变） |
| `Desktop` | `packages/desktop/src/lib/ipc.ts`（**零改动**，仅 sidecar 断言随动） | `ipc` 零副作用行 + 逐值放行 / 词外拒绝两行 | 变更清单 `Desktop` 组（本组只含 `ipc.test.ts` 一个经裁决开放的文件） |

> 不登记：`.../core/archi/src/api/paths.rs`（**零改动**——`range_covers` / `ranges_overlap` 已是 `pub(crate)`，同 crate 可见性足够，`design.md` 明写不为它加行）；`.../core/archi/src/dto.rs` / `relation.rs` / `scan/owner.rs` / `drift/{mod,report}.rs` / `resolve.rs` / `trace.rs` 与 `.../infra/agent/src/sdk/{mount,archi_tool,archi_drift_view,tools,runner,preclose}.rs`、`.../infra/agent/src/compose.rs`（它们的公开面**就在**测试面内，已获直接用例：契约 op / 类型 / 定义面 / 载荷 / 名清单 / 铸造 / 投影 / 矩阵九格）；两组机械随动模块（`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime`）的**产品文件**（`layout/mod.rs`、`infra/archi/src/**`）本批零字节改动 ⇒ 不登记，其测试 sidecar 与三件套登记在 `## 不可测试项 12` / `13`（`内部实现` ⇒ 无模块级用例可映射）；`### 无归属` 的 `package.json` / 两份 `.dev-team` 契约资产 / 本 change 自己的规格文稿是文件读数（见 `## 不可测试项 4` / `7`）；未修改 / 未新增的既有内部文件（保留其既有测试即可）。

---

## 不可测试项

<!-- 编号已随上一版第 1 项（`Backend.Core.Archi` 的「新增面零条目 / 无可用契约」）退场而前移；`design.md` 引用的「不可测试项 2」= 本表第 1 项，「不可测试项 11」= 本表第 10 项。第 12 / 13 项是**无测试变更登记**（`内部实现` 模块，公开面零变化），不进 `## 单元测试`。 -->

1. **`Backend.Infra.AgentRuntime` 无接口定义（契约资产缺口，`design.md` R11 明写留白）**：`AgentRuntime.schema.json` 与 `AgentRuntime.md` 均不在盘 ⇒ 8 个 agent 工具的名字 / 参数面 / 响应形状与 `check_problems` / `CheckScope` **无任何契约承载**；`archi_check` 会继续报 `schemaMissing` / `docMissing`（皆 warn），本批 MUST NOT 顺手补写（`design.md` R11：唯一例外是本批自己的行为变化必须兑现的契约——`Backend.Core.Archi` 的接口定义与生成物，已同批落地）。测试面取 `design.md`「公共函数 / API」7 行 + `CheckScope`；工具定义面 / 矩阵 / 知识文本按 C7–C12 作模块内面直测。接口真值归后续 change（`design.md` 明写「后续 change 按其逐条补写接口定义」）。
2. **`Backend.Core.Workflow` 契约面留白 + 零公共 API 行**：`Workflow.schema.json`（426 B）在盘但 `$defs {}` + `properties {}`（零 op / 零类型）⇒ **无有效契约**；`design.md`「公共函数 / API」与「类型定义」**零 Workflow 行**（本模块改动是 `src/prompts/` 文本资产 + 一行测试挂载，`design.md` 明写「无：prompt 是文本资产，无接口面」）。测试面因此取 C12 / Q-14 与该组「修改文件」子表（文本资产面，见该章 HTML 注释）；入口已声明、契约留白 ⇒ 仍是**模块级**章节，主落点由 Q-14 登记为入口同级 `src/lib_test.rs`（新）+ `src/lib.rs` 挂载行。**该 schema 的 `$comment` 仍含旧句「改完用 `archi_api` 的 `check` 自查」**，按 Q-11 本批零改动（其余 18 份 `.schema.json` 同款有意留存差异），MUST NOT 读成漏项或本批要改的文件。
3. **`Desktop` / `Desktop.GeneratedBindings` 无契约面**：`Desktop.schema.json` 不在盘（`api.status = none`）、`Desktop.GeneratedBindings` 的 `api = none` + `entry = "none"` ⇒ 两组按过程降级为**文件级**章节（左侧写源文件路径），测试面退文件公开导出与 `design.md`「类型定义」的 `ArchiDriftKind` 行。`Desktop` 另记**建议补入口**（`resolvedEntry.absence = "undeclared"`、`problem` 非空）；`Desktop.GeneratedBindings` 的 `entry = "none"` 是合法终态，**不记**建议补入口。本相位 MUST NOT 自行补模型声明。
4. **AC-12 的零蔓延读数组**：工具名 8 / `mount::registry()` 19 / archi 臂 15 / `dev-design/executor` 17 有机械断言（见 `mount_test.rs` 与 `compose_test.rs` 的行）；其余为**文件读数**，不设测试单元——零 IPC 命令与零签名 diff（九命令名与出参逐字不变）、零新增 DTO 类型、**除 `crates/core/archi/src/lib.i.rs` 外的 8 份 `.i.rs` 与全部 `.i.ts` 零 diff**、**除 `Backend/Core/Archi.{schema.json,md}` 外的 18 份接口定义与全部 `.dev-team/architecture/graph/model/*.toml` 零 diff**、`crates/core/config/config.schema.json` 零 diff、`src-tauri/Cargo.toml` crate 版本行不变、`packages/desktop/package.json` patch +1。这些由收口相位的 `git diff` / `git status` 核对（`design.md` 变更清单与 `tasks.md` 已列）；两处**经裁决的产品面随动**（`bindings` 一值追加、`lib.i.rs` 重生成）在产品面有断言、在文件面按变更清单读数。
5. **`Desktop.GeneratedBindings` 的生成物自检与手改禁令**：`bindings.ts` / `bindings.zod.ts` 是**生成物**（`pnpm bindings:export` 产出，MUST NOT 手改）；`types/generated/bindings.zod.check.ts` 是**编译期自检桩**（零断言、零测试框架，判据是「能编译」）⇒ 无单元测试单元。九值的**运行期**断言落在 `packages/desktop/src/lib/ipc.test.ts`（见 `Desktop.GeneratedBindings` 章与 `Desktop` 章，同一测试文件承载两组的判据面）。
6. **两行旧名豁免（本批零改动，不在任何测试单元内，也不是漏项）**：① `crates/core/agent/src/runner_test.rs:613` 的注入面夹具名 `"archi_module"`（Q-10：被测语义是「`SessionInjections.tools` 名字清单原样透传」，该字面量是任意名字，零工具依赖；`Backend.Core.Agent` 不属本批涉及模块）；② `crates/core/foundation/src/layout/mod_test.rs:1595` 的负向断言 `!source.contains("API_DIR_NAME") && !source.contains("archi_api")`（断言退役 `api` 段族零残留；删掉工具后该断言恒真，改它等于删守卫）。**② 是行级豁免、不是文件级**：同文件 `:1863` 起的 `archi_contract` 全包 symbol 扫描与改名后的工具名相撞，已按 `Backend.Core.Foundation` 分组进变更清单并收窄为 `archi_contract_dir` / `archi_contract_rel_dir`（见 `## 不可测试项 12`）——`design.md` 明确「豁免的『零改动』应只指 `:1595`」。AC-9 的「旧名零命中」按此豁免口径读；`archi_api_dir` / `archi_api_rel_dir` 一类**符号名**不在命中形态内。**同类登记**：`crates/infra/archi/src/lib_test.rs` 是 proposal `禁止修改模块` 的**窄例外**（Q-15，只动九值长度断言、产品面零字节），三件套见 `## 不可测试项 13`。
7. **`### 无归属` 各行均为文件读数**：① `packages/desktop/package.json`（版本纪律 patch +1，全仓无「断言版本号」的测试约定）；② `### 无归属` 的两份 `.dev-team` 契约资产——`Archi.schema.json` 是**接口面本体**（已作 Archi 章 `#### 待测功能` 的取数源，键名与键形由契约 op / 类型行覆盖，不另设「schema 自测」单元）、`Archi.md` 是**模块文档**（「契约面」段重写属文档读数，无断言面）；③ 本 change 自己的 `specs/**` + `proposal.md` + `design.md` + `tasks.md`（规格文本形态：RENAMED / REMOVED 留痕、每条 requirement 带 `#### Scenario:`、`## Module Contract` 逐组表行）= 无测试单元；由收口相位的形态核对与 `git diff` 承接。本批的**规格增量修订共五行**（`desktop-archi-drift` 九值 + 「词表已迁进 `$defs`」/ `desktop-archi-model` 的 bindings 口径与 `pair_facts` → `edge_facts` / `desktop-archi-agent` 的 Module Contract 五处 + 两处必改 / `desktop-agent-execution` 的 `READONLY_TOOLS` 行改「零改动」/ `proposal.md` 的 AC-12 与 `Desktop` 行），均在**阶段 0** 落地；落盘前若 delta 现文与 `design.md` 冲突（例：`desktop-archi-drift` 旧文「`drift_fix_scope` 的八行映射逐字不变」vs `design.md`「第九行 → `FixScope::Path`」），**用例条件取 `design.md`**（当前变更的最新设计），该 delta 行按修订表随动，MUST NOT 以落后一方生成用例。
8. **`Backend.Shell` 的两处 `archi_generate` doc 注释（Q-9 待裁）**：`packages/desktop/src-tauri/src/commands/archi/mod.rs:20` / `:60`。裁决前本批按禁令零改动；若裁决放开，则两处注释进变更清单并把旧名终检范围扩到 `src/**`。**不为其设测试单元**——注释换名产不出断言面，且 `Backend.Shell` 是 `proposal.md` 的禁止修改模块（零 IPC 命令、零签名变化）。
9. **`sdk/tools.rs` / `sdk/policy.rs` 的「八名 / 十九项」计数表述与 spec delta 的零漂移复核**：`desktop-agent-execution` delta 里 `READONLY_TOOLS` 一行按 Q-4 修订为「零改动」——代码中不存在该名单，准入判据早已单点在挂载清单的 `tier` + `policy::allows` 四行映射。该复核是**规格文本动作**（阶段 0），本测试设计不为它设用例；`policy_test.rs` 的十九项封闭名集换面已在模块级章节登记。
10. **`resolve` 上限口径的 spec ⇄ `design.md` 不一致（两侧已点名；用例条件取 `design.md`）**：`specs/desktop-archi-agent/spec.md` 的响应骨架 `coverage` 只列五键（`files` / `owned` / `unowned` / `excluded` / `elements`）；而 `design.md` C1 与 Q-16 ① 定稿为**六处一律截断、零 `Err`**，`ResolveCoverage` 是**六键**（含 `truncated`——输入级截断的唯一载体），接口定义亦已按六键落地。本稿按 `design.md` 与接口定义（当前最新设计）生成用例（见 `resolve` 元素数上限 / `resolve` 文件与目录上限 / `ResolveCoverage` / `resolve_payload` 入参校验四行），spec delta 的该处为**落后一方**、待随动修订（不在 `design.md`「规格增量修订」五行的现列内，属 delta 与设计的口径缺口），**MUST NOT** 用落后一方生成用例，也 MUST NOT 把「`elements` 超限 ⇒ `Err`」读成设计口径（Q-16 ① 明写「一律改实现，MUST NOT 反向放宽设计」）。
11. **契约先行的中间态与生成物新鲜度（本批设计的一部分，不设测试单元）**：`lib.i.rs` 一落地就与手写同名类型撞 `E0255`，且 `apiMissing`（error 档）会点名尚不存在的六个 op 与类型——这是「契约对就改代码追上它」的正常态，由 implement 相位同批追上（`tasks.md` 阶段 7），MUST NOT 用「删契约条目 / 放宽判据 / 改 `api = none` / 手改生成物」消红（Q-19）。测试相位的用例只断言**设计目标形态**（`root: &str`、四个 `trace_*` op、生成类型键形、`edge_facts` 改名、`ArchiDriftKind` 九值），不以当前工作树的中间态为期望值；`lib.i.rs` 的新鲜度由 `archi_api check` 的 `artifacts` 三列（`mismatched` / `orphaned` / `missing` 全空）核对——属工具读数，不设单元测试单元。
12. **`Backend.Core.Foundation` —— 无测试变更（`内部实现`，公开面零变化）**：入口已声明（`…/core/foundation/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`），但修改意图为 `内部实现` ⇒ 按过程**不设测试单元**、不出章节；本组不在 proposal 的 `### 涉及模块`（五项零重分组），是 `design.md` 变更清单补登的**机械随动最小面**（`design.md` 明写「每个变更文件恰在一个模块分组或 `### 无归属`」）。三件套：
    1. **修改意图**：`layout/mod_test.rs` 的 `api段族零兼容壳与转发别名` 在**全包**内扫符号 `archi_contract`，与改名后的**工具名**字面量相撞（`ARCHI_CONTRACT_TOOL` / `"archi_contract"` / 注释文本都会命中）；守卫对象是**目录派生族**（`archi_contract_dir` / `archi_contract_rel_dir`，即「一个目录两个名字」的转发函数）⇒ 判据从「字符串片段」收窄到「目录派生符号」（失败消息带被判名）。同文件 `:1595` 的 `graph_dir_name零字面量纪律`（含 `!source.contains("archi_api")` 负向针）**本批零改动**（行级豁免，见本表第 6 项）。
    2. **公开面未变的证据**：产品文件 `crates/core/foundation/src/layout/mod.rs` 与模块出口面**零字节改动**；`design.md`「公共函数 / API」与「类型定义」两表**零 Foundation 行**；接口定义 `Foundation.schema.json`（9 个 op、`$defs {}`，本相位经 `archi_module` 复核：`ops` 九条、`types` 零条）本批零写入；`resolvedEntry` 仍可用 ⇒ 公开面零变化。收窄只发生在测试判据一侧，且收窄后仍能命中真正的转发别名（判据未被放弃）。
    3. **保留的既有测试**：`api段族零兼容壳与转发别名`（收窄后复跑）、`契约目录复用相对族与绝对族同源`、`契约目录两函数体形态`、`graph_dir_name零字面量纪律` 与同文件其余用例**逐条原地保留、零改写**；本模块其余 sidecar（`cancel_test.rs` / `identity_test.rs` / `prune_test.rs` / `windows_name_test.rs`）与产品测试不动。
    > **落点与相位**：本组**无模块级测试文件**——入口同级 `…/src/lib_test.rs` 不在盘，且本批零用例，MUST NOT 为凑落点新建（判据是「无测试变更」，不是「补一个空壳」）。机械随动归实现相位改既有 sidecar（`tasks.md` 已勾选），本相位不虚构新用例。
13. **`Backend.Infra.ArchiRuntime` —— 无测试变更（`内部实现`，Q-15 窄例外）**：入口已声明（`…/infra/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`），修改意图 `内部实现`（只跟一个封闭词汇的长度断言）⇒ 不设测试单元、不出章节。该模块在 proposal 的 `### 禁止修改模块` 内（禁令理由：`write_artifacts` 与报告落盘零变化）——例外只覆盖测试断言，不覆盖产品面。三件套：
    1. **修改意图**：`src/lib_test.rs` 的 `零漂移判据新增` 断言 `ArchiDriftKind::ALL.len() == 8`，Q-1 裁决的九值使该断言必然红灯 ⇒ 长度断言 8 → 9 并随动一句失败文案（「漂移判据九值」）。`FixScope::ALL` 九值与「`types` 不进任何漂移判据」的代码面判据**逐字不变**。
    2. **公开面未变的证据**：`design.md`「公共函数 / API」与「类型定义」两表**零 ArchiRuntime 行**；接口定义 `ArchiRuntime.schema.json`（op `file_stem` + 类型 `LocalArchiCheck`，本相位经 `archi_module` 复核）本批**零写入**；产品面（`write_artifacts`、报告落盘、`runner.rs`）**零字节改动**——真正判定九值的机械守卫在 `core/archi` 的 `drift/report_test.rs` 与 `tests/vocabulary_test.rs`（见 Archi 章 `ArchiDriftKind` 九值行）。
    3. **保留的既有测试**：`零漂移判据新增` 的其余断言、该文件的写盘端口断言与报告落盘用例**逐条原地保留、零改写**（同模块另三份 sidecar `api_artifacts_test.rs` / `report_test.rs` / `runner_test.rs` 一并零改写；本批零新增用例）。
    > **落点与相位**：入口同级 `…/src/lib_test.rs` 虽在盘，但本批零用例、零新判据 ⇒ 不设模块级章节（否则左侧须写模块 FQN、右侧为无用例文件，与「章节即测试文件清单」口径冲突）；8 → 9 的一次替换无需其他连带，机械随动归实现相位，本相位只登记三件套与「例外只及测试断言」的边界。
