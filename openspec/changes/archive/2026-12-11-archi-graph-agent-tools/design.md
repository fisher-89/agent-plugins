# 设计: archi-graph-agent-tools

> **变更**: `archi-graph-agent-tools`（工具面重新分工：8 → 8，删 2 / 改名 3 / 新增 2）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md`（五工具契约与矩阵）、`specs/` 下 5 份 delta（`desktop-archi-agent` / `desktop-archi-drift` / `desktop-archi-model` / `desktop-agent-execution` / `desktop-phase-prompts`）；模型声明值经本会话的 `archi_module` 取（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow` / `Desktop.GeneratedBindings` / `Desktop`；机械随动两组另取 `Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime` 的 `path` / `entry`；`Backend.Infra.VcsRuntime` 已在 v4 撤出，见下条）。
> **性质**: 工具面重组，不是加功能。工具名总数 8、`mount::registry()` 19、archi 臂 15、`dev-design/executor` 17 逐项不变；`archi_element` / `archi_relation` 的参数面与响应形状逐字不变；写面与判定面的**判据**零改动（只换投影形状与名字面）。
> **零改动硬约束（v3 修订）**: IPC 命令面（九命令名与签名）、`.dev-team/architecture/graph/model/*.toml`、**除 `Backend/Core/Archi.schema.json` 外的 18 份接口定义**、**除 `crates/core/archi/src/lib.i.rs` 外的 8 份生成物**、前端 binding 的 19 项既有字面量（只多一个枚举值）、`api/` 的**判据逻辑与词汇集**（`api/check.rs` 的十一条判据与成因集、装载闸 ①–⑩、`passed()` 三合取）、`sdk/protect/` 的规则集与判定（只随 `protect/mod_test.rs` 的表名换面）、`sdk/policy.rs` 的准入判据全部零字节改动；其余例外只有 `api/` 内的**指路文案**（`SCHEMA_WRITER_NOTICE`、两处 `ApiError::Contract` 出路句）与同批 doc 注释换名（见「禁止修改文件」的收窄说明）。**v3 新增的唯一契约面改动**是 `Backend.Core.Archi` 的接口定义与它的生成物（P2 全量版，见下条）。
> **一处经裁决的范围修订**：`ArchiDriftKind` 增一类 `apiWithoutPath` 必然带动 `bindings.ts` / `bindings.zod.ts` 的 union 与前端「八值」断言（见 Q-1 与「待决问题」）。裁决为**接受随动**：AC-12 修订为「零 IPC 命令 / 零新 DTO 类型，bindings 仅此一值追加」。
> **本轮修订（回溯重做）**：两处登记面缺陷已修——① **清单补行 + 任务补项**：`sdk/policy_test.rs`（十九项封闭名集 + `unreachable!` 臂）、`crates/core/workflow/src/write/phase_table_test.rs`（`ARCHI_TOOLS` 五旧名对拍 8 份 md）、`crates/infra/agent/src/lib.rs`（`archi_generate` 指路）三处此前无清单行与任务；同批补齐同类硬断的 `sdk/loop_test.rs`（引用 `ARCHI_MODULE_TOOL`，改常量即编译断）、`sdk/protect/mod_test.rs`（八名表）、`lib_test.rs`（断言文案）与 `core/archi` 的 `archi_api` 文案面。② **test sidecar 口径统一**：既有断言与常量表的机械随动（换名 / 换形状 / 门限重测）按阶段并入**所在源码任务的「同批随动」子句**（v5：不另立以测试文件为主语的任务），不再有单文件单列或独立的测试任务；新增行为的用例归独立测试相位（见「变更清单」首段）。③ **阶段 0 增设 proposal 修订项**：`### 禁止修改模块` 的 `Desktop` 行现文仍写「无 `bindings:export` diff」，与 Q-1 裁决互斥（`ipc.test.ts` 属该模块覆盖范围），须与 AC-12 同批修订。④ **AC-9 的零命中面与实测豁免对齐**：AC-9 落点与 `tasks.md` 的终检行把「`crates/**` 产品源码与测试断言」写成无条件零命中，与 Q-10（`crates/core/agent/src/runner_test.rs:613` 的注入面夹具名 `"archi_module"` 不改）互斥；同批实测确认 `crates/core/foundation/src/layout/mod_test.rs:1595` 的负向断言 `!source.contains("archi_api")` 此前零记载——两处落「豁免登记」表两行（本批零改动，且都落在非本批涉及模块的覆盖范围内，见 Q-10 / Q-12），终检行同批注明豁免口径。⑤ **阶段 0 增设 delta 修订项**：`specs/desktop-agent-execution/spec.md` 的 Module Contract 仍要求「改 `src/sdk/policy.rs` 的 `READONLY_TOOLS` 名单」，而代码中不存在该名单，与 Q-4「按现状零改动」互斥——该行在阶段 0 修订为「零改动」，「规格增量修订」表由四行扩为**五行**（`### 无归属` 的行数引用同批跟随）。⑥ **契约面收口（回溯 T14；**该条结论已被下方 v3 推翻**，保留作历史留痕）**：原文「本批两个行为变化模块的接口定义**故意留白**」对 `Backend.Core.Archi` 是**假陈述**（其 schema 在盘且非空：`is_identifier` / `is_fqn` 两 op），且新增 4 函数 + 27 类型与它零交集 ⇒ 改为「**逐元素三态表 + 两表逐条『契约处置』列**」（见「契约资产与规格增量」与「公共函数 / API」「类型定义」）：`Archi` 明写新增面「**无可用契约**」并给四条代码级判据（路径入参 / 具名返回 / `$defs` 与手写类型互斥 / 接收器位），`AgentRuntime` 明写「接口定义不在盘」，`Workflow` 明写「在盘留白」；三份 schema 与全部生成物仍零字节（MUST NOT 为对齐去改契约资产）。⑦ **Workflow 入口同级测试面登记（回溯 T13）**：`crates/core/workflow/src/lib_test.rs`（新）进变更清单，`src/lib.rs` 加 `#[cfg(test)] mod lib_test;` 挂载行——此前该模块入口同级无 `lib_test.rs`，测试相位只能落到 `write/phase_table_test.rs`。 ⑧ **桌面端协议已更新（流程外同步，未经裁决）**：master `0b9f34562959`（0.7.67）已把 `schema_type` 的 `$ref` 归一改为 `Named`（判据②失效）、重写 class 模型并新增 `x-function.mutates`（判据④部分失效）、放宽 `$defs` 内部定义与跨元素 `$ref`；本设计 Q-13 的四条判据不再与代码事实一致——状态表与四条可选路径见 **附 A**，裁决落 **Q-17**。
> **本轮修订 v2（登记面根因，回溯重做第二版）**：三处「清单 ↔ 实现 ↔ 测试相位」互相打架的登记面缺陷已修，同批把五份实测改动（两金样 + 三处守卫 / 断言 / 格式随动）补齐登记——① **三份入口同级 sidecar 的写入相位钉死**：`resolve_test.rs` / `trace_test.rs` / `crates/core/workflow/src/lib_test.rs` 此前既是「本批新增文件」又被写成「归测试相位」，与实现相位的三态对账（计划有、文件不存在 ⇒ 硬 fail）互斥；现统一为「**实现相位建空壳（仅模块 doc、零用例）+ `#[cfg(test)] mod …;` 挂载行；用例归测试相位**」（与 `test-design.md` 的既有落点口径一致，见「变更清单」首段与两处「新增文件」表）。② **语料金样的假前提改正**：原文「corpus 零 `api = "declared"` ⇒ `expected/*.json` 零改动」是**假陈述**——`ApiStatus` 缺省即 `declared`，省略 `api` 键等价于声明；实测 `api-mismatch`（`App` 显式 `path = []`）与 `target-unowned`（`App` 省略 `path`）两语料必各产出一条 `apiWithoutPath`，两份 `.full.json` 已随动 ⇒ 两文件进清单、假前提删除（其余 19 份语料的 `App` 均声明 `path`，零产出，见「语料与金样」注）。**v4 ② 实名更正**：master 改名 + 新增 4 例之后实测为**五份**随动、16 份零改动，本句是 v2 当时的读数。③ **`foundation/layout/mod_test.rs` 进清单**：该文件的 `api段族零兼容壳与转发别名` 用例在全包内扫符号 `archi_contract`，与改名后的**工具名**相撞，守卫已收窄为目录派生符号 `archi_contract_dir` / `archi_contract_rel_dir` ⇒ 文件按模型归属补登为 `Backend.Core.Foundation` 分组；「豁免登记」只保留 `:1595` 的负向断言（该行本批零改动，见 Q-12）。④ **另两处实测随动补登**：`crates/infra/archi/src/lib_test.rs`（`ArchiDriftKind::ALL` 九值断言，属 proposal 禁止修改模块的**窄例外**，见 Q-15）与 `crates/infra/vcs/src/git_test.rs`（`pnpm run check` 的 `cargo fmt --all` 对既有基线偏差的格式化，零语义；`Backend.Infra.VcsRuntime` 分组）。**v4 更正**：`cargo fmt --all -- --check` 实测退出 0、该文件零 diff ⇒ 这条登记不成立，整组撤出（见 v4 ①）。⑤ **实现偏离不改设计口径**：`resolve` 的 `elements` 超限、`check_problems` 的 `artifacts` 入参形状、`preclose` 的 `artifact_check` 失败路径三处现状与 C1 / C9 / C11 不符，另加 `FrontierNode` 的线格式键名与 `apiWithoutPath` 的 `message` 缺 `kind`——**五处**一律按设计改实现，MUST NOT 反向放宽设计（见 Q-16 与 `tasks.md` 阶段 6（重跑修正））；待补的两条 sidecar 随动（`scan/owner_test.rs` / `sdk/protect/mod_test.rs`）在 `tasks.md` 并入所在源码任务的「同批随动」子句（v5：不另立以测试文件为主语的任务）。
> **本轮修订 v3（Q-17 裁决 · P2 全量版「契约拥有响应类型」，回溯重做第三版）**：T14（`design.md` ↔ 接口协议一致性）的根因是**登记口径**而非实现——`Archi.schema.json` 在盘且非空（2 op），所以「接口面留白 / 无可用契约」这一出路**不成立**（T14 的降级只在协议为空 / 缺失时给）。裁决走 **P2 全量版**：本批新增的导出面**由契约拥有**，同批改写接口定义与生成物。六组具体后果：
> ① **接口定义从 2 op / `$defs {}` 变为 8 op / 36 `$defs`**（`resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` + 既有两 op；12 个类型在 `properties` 导出（5 对请求 / 报告 + `PairFacts` + `ArchiDriftKind`），其余 24 个是 `$defs` 内部定义），生成物 `crates/core/archi/src/lib.i.rs` 从「两行见证」变为「36 类型 + 8 行见证」。
> ② **拓扑层从一函数四臂枚举拆成四个 op**：`TraceReport` 是带判别键的 payload union，契约词汇给不了它（`Shape::PayloadUnion` 无 wire 面）⇒ 四个动作各自一个请求类型与一个报告类型，工具面的 `action` 四值不变（分派搬到执行体）。
> ③ **助手一律收 `&str` 形态的 repo 根**（`root: &str`）：契约值位没有「路径」这个标量（附 B.3），保留 `Path` 又要进契约是死路——本批选「改签名」，与 `resolve` / `trace_*` 内部继续用 `Path` 不冲突。
> ④ **内部化（`pub(crate)`）**：`owner_match` / `OwnerMatch` / `OwnerVia` / `ElementKind::requires_path` / `ElementKind::allows_multiple_paths` 实测无跨 crate 消费者，且形态契约表达不了（接收器位 / 非 class 类型上的方法）⇒ 一律降为 crate 内面；`PairFacts` 里对既有手写类型的引用改为 `ResolveEntry` / `TraceOccurrence` 两个**镜像** `$defs` 类型（wire 逐字相同，映射留在领域层）。
> ⑤ **`ArchiDriftKind` 同批迁进 `$defs`**：T14 覆盖「修改」条目，而它本批追加一个值 ⇒ 手写枚举退场、生成枚举进场；**九条变体说明逐字照抄旧 doc**（无句号、含 `P3` / `I5` / `I6` 括注）⇒ `bindings.ts` 的**变体 JSDoc 一字节不变**，diff 只落三处：union 一值、zod literal 一值、该类型自身的 JSDoc（由契约描述重生成，跨类型零影响）。全量常量与 `as_str` / `drift_fix_scope` 的 impl 留在 `drift/report.rs`。
> ⑥ **命名让位生成器的派生名**：函数键 `<F>` 的 PascalCase 别名与同名类型相撞（`pair_facts` → `PairFacts`、`trace_edge` → `TraceEdge`）⇒ 函数改 `edge_facts`、边类型改 `TopologyEdge`。`TraceAction` / `TraceRequest` / `TraceReport` 从公共面退场（动作词表归工具参数面）。
> **落地窗口**：契约先行 ⇒ 在 implement 相位把 `resolve.rs` / `trace.rs` / `relation.rs` / `drift/report.rs` / `lib.rs` 改到生成类型之前，`core/archi` 的编译面与 `apiMissing`（error 档）**是红的**；这是「契约对就改代码追上它」的正常态，`tasks.md` 阶段 7 逐条钉死，MUST NOT 用放宽契约的方式消红。
> **本轮修订 v4（登记面复核 · 回溯重做第四版；只改本 change 的 `design.md` / `tasks.md`）**：对着当前工作树与盘上的契约资产做一次机械复核，六处更正——① **`Backend.Infra.VcsRuntime` 整组撤出**：v2 ④ 登记的「`cargo fmt` 基线偏差」实测**不成立**（`cargo fmt --all -- --check` 在 `packages/desktop/src-tauri` 退出 0，`git status` 对 `crates/infra/vcs/src/git_test.rs` 零 diff）⇒ 该组零文件改动，撤出变更清单（清单是「本批要改的文件」的授权面，不是历史随动目录）。② **语料金样实名更正**：实际随动是 **5 份** `.full.json`——`api-class-missing`（master 由 `api-mismatch` 改名）/ `api-class-ref` / `api-internal-def` / `api-protocol-map` / `target-unowned`，各追加 `apiWithoutPath` 一条；其余 16 份零改动。旧稿写的 `api-mismatch.full.json` 是**不在盘的路径**，且漏登 master 新增的 4 例。③ **P2 / P3 标签统一**：v3 段与附 A 标题里的「P3」是笔误——附 A.4 里 P3 是**被否决**的「只进两个纯值入口」，本批采纳的是 **P2 全量版**。④ **契约面读数复核（实测，可复核）**：`properties` **20 键** = 8 op + 12 类型导出；`$defs` **36**；生成物 36 个 `pub struct` / `pub enum` + **8 行**签名见证；`archi_api check` 的 `artifacts` 三列（`mismatched` / `orphaned` / `missing`）全空 ⇒ 生成物与接口定义同版。⑤ **`TraceDirection` 归类更正**：它是三值封闭词表、在 `$defs` 内、被 `ExpandRequest` / `PathRequest` 的字段位 `$ref` 传递引用，但**不在 `properties` 导出** ⇒ 归**内部定义**；12 个导出型 = 5 对请求 / 报告（`resolve` + 四个 `trace_*`）+ `PairFacts` + `ArchiDriftKind`。⑥ **新增「逐元素接口面三态」表**（见「契约资产与规格增量」）：把「进契约 / 在盘留白 / 无可用契约」逐元素钉死，T14 的复核按该表读。**本版不改任何源码口径**：Q-16 的五处「实现按设计改」与 Q-19 的落地窗口逐字沿用。
> **本轮修订 v5（回溯重做第五版 · proposal 修订落地后收口；只改本 change 的 `design.md` / `tasks.md`）**：proposal 的四处修订已生效（AC-5「预算内逐条」、AC-12「两处经裁决的产品面随动」、`### 禁止修改模块` 的两行窄例外、`### 涉及模块` 的 Archi 行按 8 op / 36 `$defs` 重写），上轮 evaluator 的五条缺陷（D1 / D2 / D3 / D9 / D10）据此逐条收口：① **D1（组件四列）**：C3 / C4 / C5 / C6 / C14 补齐职责与依赖（C5 原只有文件与技术两栏）；② **D2（数据模型表）**：`## 数据模型` 增「模型 \| 字段 \| 关系 \| 持久化」表，持久化逐行明写「无（进程内投影）」——原稿只有代码块、JSON 示例与「持久化：无」一句；**D3（AC-5 口径）**：验收标准落点的 AC-5 行同批改为「预算内逐条」并与 proposal 的修订同口径；③ **D9（任务侧零测试项）**：`tasks.md` 删掉以测试文件为主语的条目与 `cargo test --workspace`，既有断言的机械随动改作所在源码任务的「同批随动」子句，用例编写与执行归独立测试相位；④ **`.dev-team` 契约资产按归属读数归位**：`Archi.schema.json` / `Archi.md` 不在 `Backend.Core.Archi` 的 `path` 覆盖内（全模型无元素覆盖 `.dev-team/**`）⇒ 从模块分组移入 `### 无归属`（覆盖外的文件 MUST NOT 挂进模块）；⑤ **禁止修改文件按 proposal 的窄例外重排（D10 的禁令一侧）**：proposal 两行已明写例外，本表把例外文件从「禁止面」扣除并单列「窄例外（非禁止、已入清单）」，`Backend.Shell` 与两份模块的其余文件仍零改动；**分组一侧**同批按覆盖读数重排（④）——每个变更文件恰在一个模块分组或 `### 无归属`。另同批把四处描述**现工具**的 `archi_generate` 改为 `archi_contract(generate)`（历史留痕处不改）。

> **本轮修订 v6（回溯重做第六版 · D3 收口；只改本 change 的 `design.md` / `tasks.md`）**：D3 是**登记类**缺陷，修面全在 `design.md` / `tasks.md`——C9 的 warn 档聚合形状仍写 `[{kind, count, hint}]`、AC-7 落点漏「每条带 `message`」，与 AC-5 行、proposal 的 AC-5 / AC-7 与 `specs/desktop-archi-agent/spec.md:366/375/378/400` 的 `{kind, count, message, hint}` 互斥（v5 把 D3 归到「AC-5 口径」，本条按 D3 原文更正到聚合形状与 AC-7 落点）。三处同批改：① **C9 的「槽位」bullet** 聚合形状补 `message`（该类问题的**成因与处置方向**）、补 `truncated` 与分槽计数留痕——与 `spec` 的响应骨架同形；② **「验收标准落点」的 AC-7 行** 补齐「**每条聚合项带 `message`**」并明写与 C9 同口径（另补 `truncated = true` 与分槽计数）；**「线面响应」的 `archi_check` 示例**同批加 `truncated` 键；③ **Q-16 由五处扩为六处**：新增第六处「`sdk/archi_drift_view.rs` 的 `budgeted`（`:149` 起，两处 `json!` 聚合块 `:165-183`）的聚合条目仍为 `{kind, count, hint}`、响应体无 `truncated` 键」⇒ 按设计改实现，`tasks.md` 阶段 6 有对应任务。**D3 之外零改动**（D1 / D2 / D4–D10 已通过，不动）；proposal 与 specs 口径正确，不回溯源。

## 与 proposal 的对齐说明

| 项 | 处置 |
|---|---|
| `### 涉及模块` 五项 | 与模型归属逐项一致（`Backend.Core.Archi` / `Backend.Core.Foundation` / `Desktop.GeneratedBindings` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`），**proposal 五项零重分组**；proposal 的 Archi 行已按 P2 全量版重写（`api` 列 = 8 op / 36 `$defs` + `lib.i.rs` 同批重生成、`doc` 列 = `Archi.md` 契约面段重写），与本设计「契约资产与规格增量」逐项一致。清单另含两组机械随动（见本表末行，各一行、非功能面） |
| `### 禁止修改模块` 三项 | 经 `archi_module` 覆盖范围翻译为文件，见「禁止修改文件」；**两处窄例外已由 proposal 的禁令行明写**（`Desktop` 的 `src/lib/ipc.test.ts` 九值断言、`Backend.Infra.ArchiRuntime` 的 `src/lib_test.rs` 九值断言）⇒ 翻译时从禁止面**扣除**并单列「窄例外（非禁止、已入清单）」，不构成静默纳入；`Desktop.GeneratedBindings` 的两份生成物属另一元素、单列于上，不在 `Desktop` 覆盖内，本就不构成本禁令的例外 |
| AC-12「零 bindings 变更」 | 修订为「零 IPC 命令、零新 DTO 类型（`resolve` / `trace_*` 的响应类型只在 crate 内与 agent 工具面出线、不进 IPC 命令签名）；`bindings` 的 diff 只落 `ArchiDriftKind` 一处：union / zod literal 各一值 + 该类型自身的 JSDoc 重生成（九条变体 JSDoc 逐字不变）」 |
| 零 IPC / 零前端 / 零生成物 | 修订（v3）：命令面九条逐字不动、前端只有一条生成的 union 与一条断言——不变；**生成物不再零 diff**：`crates/core/archi/src/lib.i.rs` 随 `Backend.Core.Archi` 的接口定义同批重生成（36 类型 + 8 行见证），其余 8 份 `.i.rs` 与全部 `.i.ts` 零 diff |
| 契约资产（v3：P2 全量版 · 契约拥有响应类型） | 修订：**接口定义与生成物同批改动**——`Backend/Core/Archi.schema.json` 由「2 op / `$defs {}`」变为「8 op / 36 `$defs`」，`Archi.md` 的「契约面」段同批重写；其余 18 份接口定义、其余生成物与全部 `.dev-team/architecture/graph/model/*.toml` 零字节。两表的「契约处置」列因此**逐条为 `进契约`**（6 op + 12 个 `properties` 导出类型）或 `不适用（模块内）`（`pub(crate)` 面 / 被删条目），零「无可用契约」 |
| 测试 sidecar（`*_test.rs` / `*.test.ts`） | 只在「变更清单」登记文件与随动内容；**任务侧不单列测试编写 / 测试执行项**——既有断言的机械随动（换名 / 换形状 / 门限重测）作为**所在源码任务的「同批随动」子句**登记，不成为以测试文件为主语的任务（原有 18 份与本轮补登的 6 份：`crates/infra/agent/src/lib_test.rs` / `policy_test.rs` / `loop_test.rs` / `protect/mod_test.rs` / `phase_table_test.rs` / `api/schema_test.rs`）。**新增 sidecar**（`resolve_test.rs` / `trace_test.rs` / `crates/core/workflow/src/lib_test.rs`）两件事分开登记：**空壳与挂载行由实现相位写**（仅模块 doc、零用例，`tasks.md` 有对应接线子句），**用例由测试相位写**（`test-design.md` 的章节右侧即落点）——清单因此可被实现相位的三态对账满足，不会出现「清单有文件 / 任务无条目 / 实现不产出」的三方互斥 |
| 机械随动两组（`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime`） | 两处**机械随动的最小面**：`layout/mod_test.rs` 的全包守卫收窄、`infra/archi/src/lib_test.rs` 的九值断言。均非功能面、零公开面变化（修改意图 `内部实现`）；按模型归属分组（覆盖内的文件 MUST NOT 进 `### 无归属`）。`Backend.Core.Foundation` 已在 proposal 的 `### 涉及模块` 内（proposal 已重写该行）；`Backend.Infra.ArchiRuntime` 属 proposal `### 禁止修改模块` ⇒ 该行已明写**窄例外一行**（Q-15 + 「禁止修改文件」的窄例外表）。两处均为「清单与磁盘事实对齐」，非范围扩张。**v4**：第三组 `Backend.Infra.VcsRuntime` 因实测零 diff 撤出（见 v4 ① 与「撤出登记」）。**v5**：`.dev-team/**` 的两份契约资产因**无任何元素覆盖**从 `Backend.Core.Archi` 分组移入 `### 无归属`（见 Q-21） |

### 验收标准落点

| AC | 落点 | 判据锚 |
|---|---|---|
| AC-1（锁范围） | C1 `resolve`（契约内 op）；C12 `proposal-planner` 盘点点 | `matches` / `elements[].assets` / `gaps` / `assetFiles` / `neighbors` 一次给全；模式判定读 `coverage` 而非「薄概览有无 `path`」；响应形状由 `$defs` 的 `ResolveReport` 一族**owns**（生成 struct，见 C14） |
| AC-2（影响面） | C2 四个拓扑 op（`trace_expand` + `trace_subtree`） | `trace_expand(direction = in, depth = 2)` 带 `frontier`；`trace_subtree("Backend.Core")` 出 `internal 9 / incoming 28 / outgoing 0`；全程零模型 TOML 读取、零逐邻居 `detail`；一函数四臂的形态已按 P2 全量版拆成四 op（payload union 契约表达不了） |
| AC-3（文件 → 模块） | C1 `matches[].element`；C3 归属原语 | `archi_tool.rs → Backend.Infra.AgentRuntime`（`via = "path"`）；**响应内**的无归属集合 = `matches[]` 中 `element = null` 的条目（与 `gaps.unowned` 同集，proposal AC-3 的修订口径）；`design.md` 的模块分组与归属读数一致——`### 无归属` 另含非源码的外部文件（`package.json` / 规格文稿 / `.dev-team` 契约资产，逐条写原因），MUST NOT 与响应内的源码无归属集合混读；`OwnerMatch` / `OwnerVia` 是 crate 内面，契约里 `via` 落 `string` |
| AC-4（区域） | C1 `region` 四类 + C3 归属原语 | `crates/core` ⇒ `inside 8` / `containing 1`；`src/components` ⇒ `inside 15` / `partial 1`（`in/out` 2/3）/ `containing 1`；`containing` 与 `matches` 分离 |
| AC-5（给原因，**预算内逐条**） | C9 `check_problems`；C8 `check_payload` | **预算内**（`CHECK_BUDGET_BYTES = 24 KB`）六类条目逐条含 `message`（漂移与契约条目另含 `occurrences`）；**超预算**时 `errors` / `apiErrors` 恒全量、`warnings` / `apiWarnings` 按 `kind` 聚合为 `{kind, count, message, hint}`（**聚合条目仍带 `message`** + 指路句）并置 `truncated = true` + 分槽计数留痕；零 `counts` / `model` / `modelHash` / `durationMs`；`suppressed` 含 `via` + `reason`。射程理由：本仓全量载荷实测 ≈45.9 KB / 114 条（附 B.2），`cap_result` 的 50 KB 硬顶一旦触发即按字节截断 |
| AC-6（范围） | C8 范围过滤；C9 `scope` | `elements` / `files` 只过滤条目，`passed` / `status` 恒按全量 |
| AC-7（预算裁剪） | C9 B 方案（槽位与 C9 同口径） | `apiErrors` / `errors` 恒全量；`warnings` / `apiWarnings` 超 24 KB 按 `kind` 聚合为 `{kind, count, message, hint}`——**每条聚合项带 `message`**（该类问题的成因与处置方向）+ `count`（真实条数）+ `hint`（指路句）；响应置 `truncated = true` 并留分槽计数；`passed = false` 时 error 档一条不丢 |
| AC-8（两阶段） | C7 `archi_contract` 定义（Write）+ C8 `contract_payload` | `bootstrap` 出双草稿零写盘、`generate` 渲染 + 逐份保护 + 端口写盘；`default` 档拒 |
| AC-9（改名与移除） | C7 定义面；C12 知识与 8 份 md；C5 删薄概览 + `core/archi` 文案面 | 旧名以**工具名字面量**形态零命中（形态 = `` `archi_api` `` / `"archi_api"` / `ARCHI_API_TOOL` 一类；`archi_api_ref` 这类符号名不算命中；规格 REMOVED 留痕、`.dev-team/**` 契约资产与「豁免登记」表两行除外）：工具面 / 8 份 md / 知识文本 / `crates/**` 产品源码与测试断言（豁免恰两行：`crates/core/agent/src/runner_test.rs:613` 的注入面夹具名见 Q-10、`crates/core/foundation/src/layout/mod_test.rs:1595` 的负向断言见 Q-12——两行均为**断言行级**豁免、本批零改动；同文件其余部分已按 `Backend.Core.Foundation` 分组进清单）；`Backend.Shell` 两处 doc 注释见 Q-9；`archi_detail()` 与 `{file}` 均 `Err` 指路；`archi_detail` 描述 ≤1500 B |
| AC-10（不变量） | C10 `archi_matrix` + `compose_test` 断言 | 「下发 `detail`」⟹「下发 `resolve`」单向断言 + `trace` 只两格 + 写权对拍集不变 |
| AC-11（`apiWithoutPath`） | C6 `drift/{mod,report}`（`ArchiDriftKind` 已迁进 `$defs`）；C13 绑定面；五份语料金样 | `composite + declared + 空 path` 出条目（`kind = apiWithoutPath`）、`passed` 不受影响；`module` 同组合同时出 `noPath` 与 `apiWithoutPath`；`ArchiDriftKind` 九值经 `bindings:export` 一值追加（既有八值的变体文案逐字照抄，绑定文本字节稳定）；语料**五份** `*.full.json` 各追加一条（`api-class-missing` 原 `api-mismatch` / `api-class-ref` / `api-internal-def` / `api-protocol-map` / `target-unowned`；`ApiStatus` 缺省即 `declared`） |
| AC-12（零蔓延） | 变更清单全表 | 工具名 8 / registry 19 / archi 臂 15 / `dev-design/executor` 17；零 IPC 命令、零 config schema diff、零 `graph/model/*.toml` diff、零前端新增字面量；（Q-1）bindings 仅 `ArchiDriftKind` 一值；（v3）**接口定义与生成物各一份**同批改动——`Archi.schema.json`（8 op / 36 `$defs`）与 `crates/core/archi/src/lib.i.rs`（36 类型 + 8 行见证），其余 18 份 schema 与 8 份生成物零 diff |

## 架构组件 (Architecture Components)

### C1 · 坐标层 `resolve`（`core/archi/src/resolve.rs`，新增行为 + 类型退场）

- **职责**：把**文件 / 目录 / 元素集合**翻成一份坐标切片——归属（含无主）、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居。它是 proposal 锁范围与「文件 → 模块」的**原语**。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/resolve.rs`。
- **依赖**：`scan::owner::owner_match`（crate 内面，见 C3）、`api::paths::{normalize_root, range_covers, contract_path, schema_path, generated_path, entry_state}`（三资产派生与入口三态单点，同 crate 可见性足够）、`ElementKind::requires_path`（crate 内面，见 C5）、`std::fs::metadata`（仅在盘判定）、生成类型 `Resolve*`（`crate::{ResolveInput, ResolveReport, …}`，来自 `api_gen`，见 C14）。
- **技术**：
  - **零解析、零扫代码、零 walk**：不读 schema 内容、不读 doc 正文、不遍历目录树；`region` 是逐条 `path` 的前缀比较，`includeFiles` 才读元素 `path` 下的源文件清单。
  - `region` 四类分类：`equal` / `inside` / `containing`；元素级「同时含 inside/equal 与 disjoint」⇒ `partial`（逐条 `insidePaths` / `outsidePaths`）。`containing` 与 `matches` **分开出线**（最长前缀匹配的胜者恒是更深元素，故 `containing` 元素永不进 `matches`）。
  - 缺口六类各为**事实数组**：`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`——判据单点全在既有面（`requires_path()` / `entry_state` / `api::paths`），本文件零第二份。
  - **上限与截断单点**：`files ≤ 200` / `dirs ≤ 50` / `elements ≤ 100` / 每元素邻居 ≤ 20 / `includeFiles` 每元素 ≤ 40 / `region` 每类 ≤ 50；超限置 `truncated = true` + 计数位，MUST NOT 落到 `tools::cap_result`。**六处一律截断、零 `Err`**：输入级截断的载体是 `ResolveCoverage.truncated`，`elements` 同样如此（元素清单超限不得升格为 `Err`，见 Q-16 ①）。
  - **空模型合法**：空模型 ⇒ 全部 `matches[].element = null` + `gaps.unowned`，`is_error` 为假。
  - **响应类型由契约拥有**（C14）：`ResolveInput` / `ResolveReport` 与 15 个嵌套类型在 `$defs`，生成 struct（计数位是 `i64`、可空位是 `Option<…>`、容器级 `rename_all = "camelCase"`）。本文件只填值，**MUST NOT** 另写同名类型（`E0255`）。三处字段形态按契约落：`kind` / `gate` 是 `string`（线格式词，手写枚举不进 `$defs`）、`via` 是 `Option<String>`、`entry` 是镜像类型 `ResolveEntry`（wire 与 `ArchiResolvedEntry` 逐字相同，映射函数留在本文件）。
  - **签名**：`pub fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String>`——`root` 是 repo 根字面量（契约值位没有「路径」标量），内部 `Path::new(root)` 一次。

### C2 · 拓扑层（`core/archi/src/trace.rs`，四 op）

- **职责**：多跳邻域、最短依赖链、子树聚合、元素对边事实。替代「逐邻居调详情」与「自己 BFS」。
- **文件**：`crates/core/archi/src/trace.rs`。
- **依赖**：`graph` / `model`（邻域查询）、`relation::edge_facts`（C4，`edge` 的事实面）、生成类型（`ExpandRequest` / `ExpandReport` / `PathRequest` / `PathReport` / `SubtreeRequest` / `SubtreeReport` / `EdgeRequest` / `EdgeReport` / `TraceDirection` / `TraceNode` / `TopologyEdge` / `FrontierNode` / `TraceCounts` / `SubtreeEdges` / `SubtreeCounts` / `TraceOccurrence`）。
- **技术**：
  - **四个 op**（一函数四臂的形态退场）：`trace_expand(root: &str, request: ExpandRequest) -> Result<ExpandReport, String>`、`trace_path(…) -> Result<PathReport, String>`、`trace_subtree(…) -> Result<SubtreeReport, String>`、`trace_edge(…) -> Result<EdgeReport, String>`。理由：`TraceReport` 是**带判别键的 payload union**，契约的 `Shape::PayloadUnion` 没有 wire 面（生成物不 derive `Serialize` / `specta::Type`）⇒ 契约给不了它。工具面的 `action` 四值**不变**（分派搬到执行体，C8）。
  - 一次 `dto::load` 建邻接表（出 / 入各一张，条目按对端 FQN 排序）⇒ **确定性**：同层按 FQN 序、边按端点序，同输入逐字节相同；**零跨调用缓存**。
  - `expand`：方向 × 1..3 跳；节点带 `kind` / `summary` / `path` + `distance`；边带 `apis` / `types`；`frontier` = 达到跳数仍未被展开的节点 + 出入度数；`nodes ≤ 120` / `edges ≤ 240`，超限 `truncated = true`。
  - `path`：BFS 最短路，找不到回 `found = false`（缺席是事实，不是 `Err`）；多解只取一条确定性链，不承诺唯一。
  - `subtree`：节点 = 自身 + 全部后代（严格 FQN 前缀）；边分三类计数 `internal` / `incoming` / `outgoing`，各带上限内清单（超限聚合为计数）。这是层级容器唯一能回答影响面的形态。
  - `edge`：`declared`（可空）+ `used` + 两桶 + `occurrences` + `scannedFiles`；未声明的元素对同样可查；两桶求差与命中点判断**全走 `edge_facts`**（MUST NOT 第二份对账）；`scannedFiles = 0` 是有效信号。
  - **线格式的键由契约的 property 名决定**：`FrontierNode` 的入边数线上是 `in`（本地名 `r#in`；MUST NOT 派生成 `inDegree`）；`direction` 是线格式词 `string`（`TraceDirection` 只用在请求位）。
  - `TraceAction` / `TraceRequest` / `TraceReport` 从公共面**退场**：动作词表归工具参数面（`mount.rs` 的定义 + 执行体分派），领域层不再类型化「四个动作之一」。

### C3 · 归属原语（`core/archi/src/scan/owner.rs`，转 crate 内面）

- **职责**：把「命中哪条 `path`、走的是 `path` 还是生成物恒等命中」暴露成结构，供 `resolve.matches` 直出。
- **文件**：`crates/core/archi/src/scan/owner.rs`（改）。
- **依赖**：`crate::api::paths::{generated_kind, generated_rel, language_of}`（生成物入口派生路径的恒等命中单点）、`crate::dto::ArchiElement`（元素 `path` 条目与 `entry` 的事实源）。纯内存前缀比较：零 fs 读、零扫描、零新依赖。
- **技术**：`OwnerVia` / `OwnerMatch` / `pub(crate) fn owner_match(&self, rel_path: &str) -> Option<OwnerMatch>` **全部降为 crate 内面**——实测无跨 crate 消费者（`infra/agent` 只吃 `resolve` / `trace_*` 的 JSON），且 `&self` 接收器位契约表达不了（附 A.2 2.4）。`owner_of` 是**既有 pub 方法**：签名与行为逐字不变，实现改 `owner_match` 的薄包装（属实现重构，公共面零变化）。`module_roots` / `contains_count` 的可见性与语义不变。

### C4 · 关系事实单点（`core/archi/src/relation.rs`）

- **职责**：把「一条边的事实面」落成单一实现，`trace_edge` 与 IPC 的关系详情共用一次扫描 / 两桶 / 命中点判断。
- **文件**：`crates/core/archi/src/relation.rs`（改）。
- **依赖**：`crate::dto::{load, ArchiElement, ArchiRelationDetail, EdgeMark}`（模型装载与关系投影）、`crate::drift::{declared_names, api_buckets}`（对账清单与两桶求差，与漂移判定共用同一纯函数）、`crate::scan::{ScanInput, owner::{Owner, OwnerIndex}}`（`from` 元素 `path` 下的源文件枚举与目标归属）、`foundation::cancel::CancelFlag`（既有取消面）、生成类型 `PairFacts` / `PairDeclared` / `TraceOccurrence`（C14）；零新依赖。
- **技术**：`pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String>`（原 `pair_facts` 改名——生成器给函数派生 `<F>` = `PairFacts` 的类型别名，与同名类型相撞）；`from` 元素缺席仍 `Err`，**关系缺席不再 `Err`**（`declared = None`）；`PairFacts` / `PairDeclared` 由契约拥有，`occurrences` 用镜像 `TraceOccurrence`（wire 与 `ArchiDriftOccurrence` 逐字相同，映射在本文件）；`relation_detail` 是既有 pub 函数，签名与行为逐字不变，实现是「要求 `declared` 非空」的薄包装（关系缺席的 `Err` 文案与 `modelFile` / `modelLine` 语义逐字不变）。

### C5 · 详情层收窄与可见性收敛（`core/archi/src/dto.rs`）

- **职责**：把详情层的公共投影面收窄（删薄概览、末句指路改 `archi_search`）、把 `path` 判据收敛到 `ElementKind` 的两个 crate 内方法，并换掉指向已删工具的文案面——公共导出语义与投影字段零变化。
- **文件**：`crates/core/archi/src/dto.rs`（改）。
- **依赖**：`crate::model`（`Element` / `Model` / `Diagnostic`）、`crate::graph::{ModelGraph, Neighborhood}`（1-hop 邻域）、`crate::parse`（装载校验）、`crate::{diff, search, suggest}`（既有投影复用）、`crate::drift::report::ArchiDriftOccurrence`（详情条目形状）；零新依赖（只动投影面与 `&'static str` 文案常量）。
- **技术**：① 删 `pub fn module_overview`（薄概览；唯一产品消费者 `archi_tool::detail_payload` 同批改）；② `missing_element_error` 末句常量改「不知道 FQN 时用 archi_search 检索」；③ `ElementKind::requires_path()` / `allows_multiple_paths()` 落为 **`pub(crate)` 方法**（`resolve.gaps.paths`、`drift` ④ 段 `noPath` 分档、`parse::validate_path` 三处共用同一单点；判据逐字不变）；④ 文案换面（`INTERFACE_UNREADABLE` 与四处注释；作为 **IPC 命令名**的两处 `archi_module` / `archi_drift` 逐字保留）。

### C6 · 判定层补一类诊断 + 词表迁移（`core/archi/src/drift/{mod,report}.rs`）

- **职责**：给「`api = declared` + `path` 空」补一条 warn 级模型诊断；把该封闭词表迁进契约（C14）。
- **文件**：`crates/core/archi/src/drift/mod.rs`（改，④ 段 `model_warnings`）、`crates/core/archi/src/drift/report.rs`（改）。
- **依赖**：`crate::dto::load`（模型与元素事实）、`ElementKind::requires_path`（C5 的判据单点）、`crate::api::paths::{contract_path, schema_path}`（`occurrences` 的派生落点）、`$defs.ArchiDriftKind` 生成枚举（C14）；`drift/report.rs` 的 `ALL` / `as_str` / `drift_fix_scope` 落 inherent impl，零外部依赖。
- **技术**：
  - `mod.rs`：与 `noPath` **并列**产出 `ArchiDriftEntry { kind: ApiWithoutPath, … }`；判据恰两条（`api == Declared && path.is_empty()`，schema 在盘与否不参与判据）；**对所有 `kind` 一致产出**；`occurrences` 单条 = `<叶段>.schema.json` 的派生落点 + `line = 0`；`message` 三要素（FQN + `kind` / 判据射程 / schema 在盘未被读取）；进 `model.warnings` ⇒ 不进 `errors[]` / `apiFindings[]`、不影响 `passed` 与 `status`；`noPath` 的 kind 分档改调 `requires_path()`；`REPORT_VERSION` 仍 `4`。
  - `report.rs`：`ArchiDriftKind` 的**手写枚举退场**，改用生成枚举（`$defs.ArchiDriftKind`，九值 `oneOf`，`properties` 导出）；`impl ArchiDriftKind { as_str, ALL }` 与 `drift_fix_scope` 的第九行（`FixScope::Path`）留在本文件（同 crate 内 inherent impl 合法）。**既有八值的变体文案逐字照抄**契约 → 绑定文本字节稳定（新增的第九值才带新文案）。`ArchiApiFindingKind` 十一值、`FixScope::ALL` 九值零改动。
  - 判据面零改动：`api/check.rs` / `drift/fact.rs` / `api::findings` 与 `passed()` 三合取逐字不变；`api/mod.rs` 只换 `SCHEMA_WRITER_NOTICE` 一句指路文案（见 C5）。


### C7 · 工具面（`infra/agent/src/sdk/mount.rs`）

- **职责**：8 个 archi 工具的定义面（名字 / 描述 / 参数 / 准入档）是唯一真源；本批换面不改计数。
- **文件**：`crates/infra/agent/src/sdk/mount.rs`（改）。
- **依赖**：`dto::{ElementKind, GateTier}`（词表派生）。
- **技术**：
  - 常量：删 `ARCHI_API_TOOL` / `ARCHI_SCAFFOLD_TOOL`，改名 `ARCHI_MODULE_TOOL → ARCHI_DETAIL_TOOL`、`ARCHI_DRIFT_TOOL → ARCHI_CHECK_TOOL`、`ARCHI_GENERATE_TOOL → ARCHI_CONTRACT_TOOL`，新增 `ARCHI_RESOLVE_TOOL` / `ARCHI_TRACE_TOOL`。
  - 定义：`archi_detail_definition()`（描述收窄至 ≤1500 B、`element` 加 `required`、`additionalProperties: false`）；`archi_check_definition()`（`elements` / `files` 两可选键，零 `scope` / 零 `mode` / 零 `root`）；`archi_contract_definition()`（`action` 二值 + `element` 可选）；`archi_resolve_definition()`（`files` / `dirs` / `elements` / `includeFiles`）；`archi_trace_definition()`（`action` 四值 + `element` / `from` / `to` / `direction` / `depth`）；删 `archi_api_definition()` / `archi_scaffold_definition()`。
  - 循环引用清零：`archi_element` 的 `kind.description` 改短形（「package = 编译单元 / module = 实现单元 / composite = 纯容器；新建必填，在案元素给了即 Err」）、`relations` 段描述删「见 `archi_scaffold` 词典」。
  - `build_registry()` 仍 **19** 项（−2 +2）；档位：五只读（`detail` / `search` / `resolve` / `trace` / `check`）= `Read`，三写（`element` / `relation` / `contract`）= `Write`。

### C8 · 执行体（`infra/agent/src/sdk/archi_tool.rs`）

- **职责**：8 个工具的执行体；本批按「一个问题一个工具」重排 payload，并把范围圈定 / 预算裁剪 / 两阶段契约产物落到执行面。
- **文件**：`crates/infra/agent/src/sdk/archi_tool.rs`（改）。
- **依赖**：`archi::{resolve, trace_expand, trace_path, trace_subtree, trace_edge, edge_facts, artifact_check, bootstrap, ...}`、`tools::cap_result`、`mount::WriteLimits`。
- **技术**：
  - `module_payload → detail_payload`：`element` 必填（空白 / 缺席 → `Err` 指路 `archi_resolve` / `archi_search`）；`file` / `files` / `dirs`（及同族的 `path` / `dir`）**显式点名拒绝**并指路（只加 `required` 拦不住「同时传 `element` 与 `file`」的静默忽略），词汇外键一律点名；删薄概览分支。
  - `drift_payload → check_payload`：零参恒全仓；`elements` / `files` 判定后过滤（`passed` / `status` 恒按全量）；退役 `scope` 键显式拒并点名合法键；响应由 `archi_drift_view::check_problems` 投影（执行体零拼装）；`artifacts` 取 `archi::api::artifact_check(root)` 并**原样传入**——该调用失败即本工具 `Err`（MUST NOT `.ok()` 吞成空三列，见 C9 / Q-16）。
  - `api_payload` / `link_payload` / `artifact_remedy` / `generate_payload` / `scaffold_payload` / `SCAFFOLD_TEMPLATE` / `scaffold_draft`：删除；`generate` 的渲染 → 逐份保护 → 端口写盘三步搬进 `contract_payload` 的 `generate` 支（逐字沿用），`bootstrap` 支调 `archi::bootstrap` 出 `{ schema, doc }`；`ArchiContext::with_generate` 与 `generate: bool` 字段退役（政策位消失）。
  - 新增 `resolve_payload` / `trace_payload`：入参校验（至少一键 / `action` 四值 / 各动作必填）→ 调 core → `serde_json::to_value` → `cap_result`。
  - `execute` 的 match 臂按 8 名重排；`element_payload` / `relation_payload` 逐字不动。

### C9 · 判定投影单点（`infra/agent/src/sdk/archi_drift_view.rs`）

- **职责**：`archi_check` 与收口自检共用的**唯一**问题投影；档位分槽与预算裁剪都在这里做（`tier` 是 `#[serde(skip)]` 的进程内派生态，只能在投影层读）。
- **文件**：`crates/infra/agent/src/sdk/archi_drift_view.rs`（改，约 98 行 → 约 120 行）。
- **依赖**：`archi::drift::{Report, report::{ApiFindingSeverity, ArchiApiFindingKind}}`、`archi::ArchiApiCheck`（`artifacts` 三列）。
- **技术**：
  - `drift_summary` / `drift_entries` / `drift_files` 合并为 `check_problems(report, artifacts, scope)`；`DRIFT_SCOPES` 常量删除。`artifacts` 是**非 `Option` 的 `&ArchiApiCheck`**：本层不做 fail-open，`artifact_check` 的失败由调用方处置（`check_payload` → `Err`、`preclose` → skipped 臂），MUST NOT 退化成空三列。
  - 槽位：`errors` / `apiErrors`（**恒全量**）、`warnings` / `apiWarnings`（预算内全量；超预算按 `kind` 聚合为 `[{kind, count, message, hint}]`——**聚合条目仍带 `message`**（该类问题的成因与处置方向）、`count` 为真实条数、`hint` 为指路句，并置 `truncated = true` + 分槽计数留痕）、`modelWarnings` / `structuralErrors` / `suppressed`（全量）、`passed` / `status` / `truncated` / `artifacts`。
  - **B 方案**：`CHECK_BUDGET_BYTES = 24 * 1024`；先序列化 error 档（永不被裁剪），再量 warn 档字节；超预算只聚合 `warnings` / `apiWarnings`，计数只出现在被裁剪的 warn 槽上。零 `counts` / `model` / `modelHash` / `durationMs` 键。
  - 范围过滤：`scope = Some(elements ∪ files)` 时按「条目的 `element` / `from` / `to` / `target` 命中元素名，或 `occurrences[].file` 命中路径前缀」保留；`passed` / `status` **在过滤前**取值。
  - `suppressed` 直接透传（含 `via` / `reason`），MUST NOT 退化为计数。

### C10 · 装配与端口（`tools.rs` / `runner.rs` / `compose.rs` / `policy.rs`）

- **职责**：名字清单、per-turn 上下文铸造判据、`(phase, role)` 矩阵三处随 8 名换面；计数不变。
- **文件**：`crates/infra/agent/src/sdk/tools.rs`（改）、`crates/infra/agent/src/sdk/runner.rs`（改）、`crates/infra/agent/src/compose.rs`（改）；`crates/infra/agent/src/sdk/policy.rs` **零改动**。
- **依赖**：`mount::{ARCHI_*_TOOL}`（名字单源）。
- **技术**：
  - `tools.rs`：再导出名换面；`input_path` 的八名 `None` 面换面（零路径参数语义不变）。
  - `runner.rs`：`mint_archi_context` 的 present 判据改八名任一在场；`.with_generate(...)` 调用删除。
  - `compose.rs`：archi 臂八名换面（仍 15 项）；`archi_matrix` 九格按 proposal 重列（`proposal` 6 / 两处 executor 8 / 两处 evaluator 3 / `test-design` 3 / `implement` 3 / `code-review` 2 / `acceptance` 2），doc 注释同步；新增矩阵单测缝：`detail ⇒ resolve` 的**方向性**断言（只断一个方向）。
  - `policy.rs`：准入判据单点仍「挂载清单的准入档」（`allows` 四行映射），**零改动**；`desktop-agent-execution` delta 里 `READONLY_TOOLS` 一行按 Q-4 在阶段 0 修订为「零改动」（代码中不存在该名单，准入判据早已单点在挂载清单的 `tier` + `allows` 四行映射），不留「delta 要求改 / 实现不改」的静默分叉。

### C11 · 收口自检载荷（`infra/agent/src/sdk/preclose.rs`）

- **职责**：`archi_preclose` notice 的载荷跟 `archi_check` 同源。
- **文件**：`crates/infra/agent/src/sdk/preclose.rs`（改）。
- **依赖**：`archi_drift_view::check_problems`、`archi::artifact_check`。
- **技术**：`drift_summary(&report, duration_ms)` → `check_problems(&report, &artifacts, None)`；`durationMs` 只留在引擎日志（不进载荷）；`artifacts` 取 `archi::artifact_check(root)`（纯读零写盘、与 IPC 同源）；`artifact_check` 或 `drift::check` 任一 `Err` ⇒ `archi_preclose_skipped`（fail-open 三面逐字不变）；`changedAssets` 仍以 `assets_hash` 前后比较。触发条件 T1 / T2 与事件序零改动。

### C12 · 知识与提示词（`archi-knowledge.md` + 8 份角色 md）

- **职责**：知识骨架的工具面改为「全相位读四件 + 两格例外 + 写两件」，探索顺序按五问给出；8 份角色 md 的工具行与盘点点按新矩阵改。
- **文件**：`crates/infra/agent/src/archi-knowledge.md`（改）、`crates/infra/agent/src/archi_knowledge.rs`（改，体量锚重测冻结）、`crates/core/workflow/src/prompts/{proposal-planner,dev-design-planner,code-analyze-planner,test-design-planner,implementation-generator,code-review-evaluator,dev-design-evaluator,code-analyze-evaluator}.md`（改 8 份）。
- **依赖**：零代码依赖（文本资产）。
- **技术**：知识段「全相位读四件」= `archi_search` / `archi_detail` / `archi_resolve` / `archi_check`，两格例外 = `archi_trace` / `archi_contract`（措辞限定在登记与接触面的写权会话）；`archi_scaffold` / `archi_api` 零命中，`archi_module` / `archi_drift` / `archi_generate` 零命中；`proposal-planner` 的架构盘点改「一次 `archi_resolve(files = 锚点)` 取切片」、模式判定改 `coverage` / `gaps.unowned` 事实；两份登记相位的 md 加「`archi_resolve` 展开模块 → 文件」与「`archi_trace` 只读确认方向与影响面，MUST NOT 借它补拓扑」；`code-review-evaluator` 收为 `detail` + `resolve`（零 `archi_check`）。体量锚 `lf_bytes(trim_end)` 重测后同批冻结。

### C13 · 生成面与前端断言（`Desktop.GeneratedBindings` + 一项 `Desktop` 断言）

- **职责**：`ArchiDriftKind` 增一值的机械后果——重生成绑定 + 更新「八值」守卫。
- **文件**：`packages/desktop/src/types/generated/bindings.ts`、`packages/desktop/src/types/generated/bindings.zod.ts`（改，生成物，经 `bindings:export`）；`packages/desktop/src/lib/ipc.test.ts`（改，`ARCHI_DRIFT_KINDS` 常量与八值断言 → 九值）。
- **依赖**：`cargo run -p export-bindings`（既有脚本 `pnpm bindings:export`）。
- **技术**：`bindings.ts` 的 `ArchiDriftKind` union 与 `bindings.zod.ts` 的 `ArchiDriftKindSchema` 各追加 `"apiWithoutPath"`（末位），`bindings.zod.check.ts` 零改动；前端断言改为「九值，前八值序不变，新值末位」。**零手改生成物**（MUST NOT 手编 `bindings.ts`）。

### C14 · 契约面迁移（接口定义 + 生成物 + 模块文档）

- **职责**：把本批新增的导出面搬进 `Backend.Core.Archi` 的接口定义，让「`design.md` 的公共 API / 类型」与「接口协议」一侧是同一份真值（T14）；同批重写模块文档的「契约面」段，把「只有纯标量操作才进契约」的旧口径换成「契约拥有响应类型」。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（改：2 op / `$defs {}` → 8 op / 36 `$defs`）、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（生成物，经 `archi_contract(generate)`）、`.dev-team/architecture/models/Backend/Core/Archi.md`（改「契约面」段 + 面地图两行）。
- **依赖**：`crates/tools/archi-api-gen` 的既有生成器（`api::render` + `api::emit::rust::type_block`，本批零改动）、`crates/infra/archi` 的写盘单点 `write_artifacts`（本批零改动，经 `archi_contract(generate)` 调用）、`pnpm bindings:export`（C13 的并行生成链路，只旁证 `ArchiDriftKind` 的绑定字节）；契约资产落点经 `archi_module` 的 `api.{contractPath, schemaPath, generatedPath}` 取，MUST NOT 手拼目录。
- **技术**：
  - **8 op**：`is_identifier` / `is_fqn`（既有，逐字不动）+ `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`。返回位一律 `{"outcome": {"$ref": …}}`（`Result<T, String>`），入参位两形态：`{"type": "string"}`（→ `&str`）与 `{"$ref": "#/$defs/<请求类型>"}`（→ 按值具名类型）。
  - **36 `$defs`**：17 个坐标层（`ResolveInput` / `ResolveReport` / `ResolveModel` / `ResolveCoverage` / `ResolveMatch` / `ResolveElement` / `ResolveEntry` / `ResolveAssets` / `ResolveAsset` / `ResolveAssetFiles` / `ResolveAssetFile` / `ResolveGaps` / `ResolveNeighbors` / `ResolveNeighbor` / `ResolveRegion` / `RegionEntry` / `RegionPartial`）、16 个拓扑层（四个 `*Request` + 四个 `*Report` + `TraceDirection` / `TraceNode` / `TopologyEdge` / `FrontierNode` / `TraceCounts` / `SubtreeEdges` / `SubtreeCounts` / `TraceOccurrence`）、2 个边事实（`PairFacts` / `PairDeclared`）、1 个判定词表（`ArchiDriftKind`）。其中 **12 个在 `properties` 用 `$ref` 导出**（5 对请求 / 报告 = `resolve` + 四个 `trace_*`，加 `PairFacts` 与 `ArchiDriftKind`）；其余 24 个是 `$defs` **内部定义**（闸 ⑥ 早已放宽：内部定义合法）——`TraceDirection` 是其中之一：它是三值封闭词表，但只被 `ExpandRequest` / `PathRequest` 的字段位 `$ref` **传递引用**，本身不导出。
  - **契约表达不了的四个落点与处置**（这四条是本设计选 P2 全量版之后仍然存在的能力边界，逐条都能对着 `core/archi/src/api/` 的代码复核）：① **路径值位**——契约没有「路径」标量（`&Path` 归一为 `Named("Path")`，与 `{"type":"string"}` 的 `Str` 恒不等）⇒ 助手一律收 `&str`；② **生命周期 / 泛型**——`ENTRY_STRUCTURAL_KEYS` 无生命周期位、字段位恒渲染 `Vec<T>` ⇒ 请求类型改 owned（`Vec<String>` / `Option<String>`）；③ **带判别键的 payload union**——`Shape::PayloadUnion` 令 `wire = false`（不 derive `Serialize`）⇒ 四臂拆成四个 op；④ **接收器位**——`&self` / by-value `self` 只在 `x-class` 成员上有落点，`OwnerIndex` 的状态字段无从声明 ⇒ `owner_match` / `requires_path` / `allows_multiple_paths` 降 crate 内面。
  - **生成即所有**：`$defs` 条目由 `emit::rust::type_block` 产 `pub struct` / `pub enum`（含 `Serialize` / `Deserialize` / `specta::Type`）⇒ 手写同名定义 MUST 退场（`E0255`）。导入方向：`lib.rs` 的 `#[path = "lib.i.rs"] mod api_gen;` + `pub use api_gen::*;` ⇒ 各模块 `use crate::{…}`。**整数位**一律 `{"type":"integer"}` → 生成 `i64`（`usize` / `u32` / `u8` 在边界 `as i64`）；**可空位**走 nullable 分支（`anyOf: [$ref, {"type":"null"}]` → `Option<T>`）；**容器级 serde** 由 property 名自动选 `camelCase`。
  - **`ArchiDriftKind` 的绑定字节判据**：既有八值的变体说明逐字照抄旧手写枚举的 doc（含 `P3` / `I5` / `I6` 三处括注），故 `bindings.ts` / `bindings.zod.ts` 的 JSDoc 不变，diff 只多第九个值。
  - **落地窗口是红的**：契约先行 ⇒ 生成物一落地，`resolve.rs` / `trace.rs` / `relation.rs` / `drift/report.rs` / `lib.rs` 里的同名手写定义即撞 `E0255`，`archi_api` 的 `apiMissing`（error 档）也点名尚不存在的六个 op 与六个类型——**这是「契约对就改代码追上它」的正常态**，由 implement 相位同批追上（`tasks.md` 阶段 7）；MUST NOT 用删契约、放宽判据或 `api = none` 消红。`archi_contract(generate)` 幂等（第二次 `written: []`），MUST NOT 手改生成物。


## 变更清单 (Change Inventory)

> **登记口径（test sidecar，v5 统一）**：`*_test.rs` / `*.test.ts` 是**文件范围登记**的一部分（既有断言的随动内容写进所属模块的文件表），但**任务侧不出现以测试文件为主语的条目、也不出现测试执行项**——既有断言的机械随动（换名 / 换形状 / 删旧用例 / 门限重测，不新增用例）作为**所在源码任务的「同批随动」子句**登记（`tasks.md` 不设「sidecar 随动」独立任务、不写 `cargo test`）。**新增 sidecar 的写入相位分两段**：三份入口同级文件（`crates/core/archi/src/resolve_test.rs` / `crates/core/archi/src/trace_test.rs` / `crates/core/workflow/src/lib_test.rs`）由**本批（实现相位）建空壳**——仅模块 doc、零用例，同批加 `#[cfg(test)] mod …;` 挂载行（没有挂载行，测试相位的落点不参与编译）——**用例归独立测试相位**；`test-design.md` 的章节右侧即这三份文件的落点。
> **本清单的边界四态**：模块分组（下面七组）= 本批要改的文件；`### 无归属` = 不属任何模块分组的外部文件（`package.json` / 本 change 自己的规格文稿 / **两份 `.dev-team` 契约资产**——覆盖外，见 Q-21）；`### 豁免登记` = 旧名字面量在案但**本批零改动**的两行（**行级**豁免：既不进变更清单、也不属无归属）；`### 撤出登记` = 曾在清单内、实测零改动而撤出的分组。`tasks.md` 的旧名终检按这四态读，两行豁免与一条撤出都不是漏项。
> **分组与 proposal 的差集**：`Backend.Core.Foundation` / `Backend.Infra.ArchiRuntime` 两组不在 proposal 的 `### 涉及模块` 内，是两处机械随动的最小面（各一行登记，零公开面变化；见「与 proposal 的对齐说明」末行与 Q-15）；`Backend.Infra.ArchiRuntime` 的改动面只有一份测试断言，模块其余部分仍锁在「禁止修改文件」。

### 模块 `Backend.Core.Archi`

- **入口**：`./packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`新增行为`（新增六个契约内 op 与一类模型诊断；**响应类型由契约拥有**⇒ 接口定义与生成物同批改动；既有导出语义不变）

**新增文件**

| 路径 | 说明 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/resolve.rs` | 坐标层：`resolve(root: &str, input: ResolveInput)`（C1）。**响应类型不在本文件**——`Resolve*` 一族由契约生成（C14），本文件只填值 + 两处镜像映射（`ResolveEntry` / `via` 词） |
| `packages/desktop/src-tauri/crates/core/archi/src/trace.rs` | 拓扑层：四个 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`，C2）。**响应类型不在本文件**——`*Request` / `*Report` 一族由契约生成（C14）；`TraceAction` / `TraceRequest` / `TraceReport` 退场 |
| `packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs` | **空壳**（仅模块 doc、零用例）：`resolve` 的 sidecar 落点；本批由实现相位建出并挂载，用例（空模型 / 无主 / excluded / 三资产缺口 / `region` 四类 / 上限与确定性）归测试相位 |
| `packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs` | **空壳**（同上）：`trace` 的 sidecar 落点；用例（出入 / 多跳 / 环 / frontier / path / subtree / 上限 / 确定性）归测试相位 |

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/lib.rs` | `pub mod resolve; pub mod trace;` + 出口面**只 `pub use` 六个函数**（生成类型经 `pub use api_gen::*` 出线，MUST NOT 再逐个 `pub use` 手写名）；删 `pub use relation::pair_facts` → `edge_facts`，删 `pub use scan::owner::{OwnerMatch, OwnerVia}` 与 `resolve` / `trace` 的类型再导出；测试面加 `#[cfg(test)] mod resolve_test;` / `mod trace_test;` 两行挂载 | 单点出口纪律不变；`relation_detail` / `owner_of` 出口面保留；挂载行是本批新增 sidecar 的**唯一接线点**——缺它空壳不参与编译 |
| `crates/core/archi/src/scan/owner.rs` | 新增 `pub(crate)` 的 `OwnerVia` / `OwnerMatch` / `owner_match`；`owner_of` 改薄包装（签名与行为不变）；`lib.rs` 的再导出同步收掉两名 | C3（**转 crate 内面**：实测无跨 crate 消费者，且 `&self` 接收器位契约表达不了） |
| `crates/core/archi/src/relation.rs` | 抽 `pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String>`（原 `pair_facts`，改名避开派生别名 `PairFacts`）；`PairFacts` / `PairDeclared` 退场改生成类型，`occurrences` 由 `ArchiDriftOccurrence` 映射成 `TraceOccurrence`；`relation_detail` 变「要求 `declared` 非空」的薄包装 | C4；`from_side_sources` 逐字不动；`&Path` → `&str` 后内部 `Path::new(root)` 一次 |
| `crates/core/archi/src/dto.rs` | 删 `module_overview`；`missing_element_error` 末句改「不知道 FQN 时用 archi_search 检索」；`ElementKind::requires_path()` / `allows_multiple_paths()` 落为 **`pub(crate)`**；`INTERFACE_UNREADABLE` 文案由「用 `archi_api` 的 `check` 看诊断」改「用 `archi_check` 看诊断」；四处注释的 `archi_module` / `archi_api` 换名（`:691` / `:707` / `:708` / `:1005`） | C5；`ArchiElementBrief` / `to_brief` 零改动；作为 **IPC 命令名**的两处 `archi_module` / `archi_drift`（`:843` / `:866`）逐字保留；两方法 `pub` → `pub(crate)` 是因为枚举不是 class，契约的 op 没有 by-value `self` 位 |
| `crates/core/archi/src/parse/toml.rs` | `validate_path` 的 `kind != ElementKind::Package` 改调 `allows_multiple_paths()`；`ELEMENT_FIELD_NAMES` 头注释的「`archi_scaffold` 草稿的字段全集断言」改「`archi_element` 参数面的字段全集」（`:69`） | 纯重构，零行为变化（文案与 `invalidValue` 逐字不变） |
| `crates/core/archi/src/api/mod.rs` | `SCHEMA_WRITER_NOTICE` 的「改完用 `archi_api` 的 `check` 自查」改「改完用 `archi_check` 自查」；`findings`（`:303`）与 `json_type`（`:679`）的两处 doc 注释把 `archi_api` 指路换成 `archi_check` / 规范形写法（`link` 已删） | 只动**指路文案**：装载闸 ①–⑩、`findings` 的十一条判据装配与 `entry_problem_reason` 逐字不动；`archi_api_check` 这类 **IPC 命令名**（`:284`）保留 |
| `crates/core/archi/src/api/schema.rs` | 两处 `ApiError::Contract` 文案去掉「（用 `archi_api` 的 `link` 算）」，改述「按 `ref_relative(本元素, 目标元素)` 的规范形直接写」；`json_type` 的 doc 注释同 | 闸 ⑦ 的判据与「当前串 / 期望串」并列逐字不变，只换出路句 |
| `crates/core/archi/src/api/render.rs` | 头注释 `archi_generate` → `archi_contract`（`:5`） | 渲染单点零行为变化 |
| `crates/core/archi/src/api/contract.rs` | ASCII 标识符判据的 doc 注释去掉「`archi_api` 的 `link`」指路（`:630`） | 判据零改动 |
| `crates/core/archi/src/model.rs` | `doc` 字段注释 `archi_module` → `archi_detail`（`:72`） | 零行为变化 |
| `crates/core/archi/src/suggest.rs` | 头注释 `archi_module` → `archi_detail`（`:3`） | 候选算法与候选行渲染逐字不动 |
| `crates/core/archi/src/drift/mod.rs` | ④ 段 `model_warnings` 与 `noPath` 并列加 `ApiWithoutPath` 条目（判据两条 = `api == Declared && path.is_empty()`、恒 warn、`occurrences` 单条派生 schema 落点、`message` 三要素 = FQN + `kind` / 判据射程 / schema 在盘未被读取）；同处 `noPath` 的 kind 分档改调 `ElementKind::requires_path()`（单点复用，判据逐字不变） | C6；扫描 / 对账 / 豁免 / `status` 推导零改动 |
| `crates/core/archi/src/drift/report.rs` | `ArchiDriftKind` 的**手写枚举退场**（类型改由 `$defs.ArchiDriftKind` 生成，九值 `oneOf`）；`impl ArchiDriftKind { ALL 九值 / as_str 一词 }` 与 `drift_fix_scope` 第九行（`Path`）留在本文件的 inherent impl | C6 + C14；`ArchiApiFindingKind` 十一值、`FixScope::ALL` 九值、`REPORT_VERSION` 4 零改动；既有八值的变体文案逐字照抄契约以保绑定字节稳定 |
| `crates/core/archi/src/dto_test.rs` | `module_overview` 相关用例改由 `search` 承载（`ArchiElementBrief` 的唯一产品消费者；薄条目三形态 / `hasPath` 逐条投影 / 坏模型与空模型四组断言同源保留，`dto::module_overview` 零调用）；「元素不存在」末句断言随动；`INTERFACE_UNREADABLE` 的 `abstract_note` 断言与相关 doc 注释换名（`contains("check")` 判据不变） | 仅测试面换消费入口，断言语义不变；`ArchiElementBrief` 的六字段形状与 `has_path` 保留（Q-3） |
| `crates/core/archi/src/api/schema_test.rs` | `SCHEMA_WRITER_NOTICE` 的 needle 由「`archi_api` 的 `check`」改「`archi_check`」（`:1171` / `:1181`） | 既有断言随动，不新增用例 |
| `crates/core/archi/src/relation_test.rs` | 加 `edge_facts` 的「声明可空 / 未声明非空 / `scannedFiles = 0`」与 `TraceOccurrence` 映射等价用例；`relation_detail` 既有断言保持 | 同一对账的等价性证据；**用例内容归测试相位**，本行只登记随动面 |
| `crates/core/archi/src/scan/owner_test.rs` | 加 `owner_match` 的 `via`（`path` / `generated`）与 `matched` 断言位（`pub(crate)` 面，测试与实现同 crate 故可达） | `owner_of` 既有用例逐字保留 |
| `crates/core/archi/src/drift/mod_test.rs` | 既有断言的机械随动：`package空path仍记模型警告` / `noPath警告` 的 `model.warnings` 计数 1 → 2（`noPath` + `apiWithoutPath`）、`四kind空path只有package与module记警告` 拆出 `apiWithoutPath` 集（2 + 2 条）且两个 `composite` 用例明写 `api = "none"` 以保留原读数、`升档零词表变化` 改九值 | 判据变化后既有读数必变，属随动；**新增行为的构造用例**（`composite + declared + 空 path` 出条目、`module` 同组合并列两条）归测试相位（`test-design.md` 的 `apiWithoutPath` 五行），本批不新增用例 |
| `crates/core/archi/src/drift/report_test.rs` | 「漂移八值」断言改九值（`ALL.len()`、末位词、`drift_fix_scope` 九行对拍） | 长度断言即红灯 |
| `crates/core/archi/src/lib.i.rs` | **生成物**（`archi_contract(generate)` 重生成）：36 个 `$defs` 类型 + 8 行签名见证（原 2 行）；幂等，MUST NOT 手改 | C14；这是本批**唯一**改动的生成物（其余 8 份 `.i.rs` 与全部 `.i.ts` 零 diff） |
| `crates/core/archi/src/lib_test.rs` | `详情投影零types键且字段数不变` 的 `relation.rs` 源码锚随抽取改为 `declared_names(&declared.apis, &declared.types)`；`封闭词汇计数零改动` 的 `ArchiDriftKind::ALL.len()` 8 → 9（断言文案改「九值」）；**出口面清单随契约面换面**（六个函数名 + `edge_facts`，类型出口经 `api_gen` 不再逐名列出） | 既有锚点与计数的机械随动、不新增用例；两份 sidecar 挂载行由 `lib.rs` 自己的改动承担 |
| `crates/core/archi/tests/vocabulary_test.rs` | 「`ArchiDriftKind` 八值」逐值对拍改九值（新值末位） | 词汇封闭的机械守卫；`DiagnosticKind` 十一值等其余词表零改动 |
| `crates/core/archi/tests/corpus/drift/expected/api-class-missing.full.json` | `modelWarnings[]` 末尾追加 `apiWithoutPath` 一条（`App`：显式 `path = []` + `api` 省略 = 缺省 `declared`；`occurrences` 单条 = 派生 schema 落点 + `line = 0`）。该语料在 master `aa0d0f5bda29` 由 `api-mismatch` **改名**而来 | **金样随动**：判据面零改动，`status` / `passed` 不受影响（warn 档新条目） |
| `crates/core/archi/tests/corpus/drift/expected/api-class-ref.full.json` | 同上（master 新增的判定语料，`App` 无 `path` ⇒ 缺省 `declared`） | 同上 |
| `crates/core/archi/tests/corpus/drift/expected/api-internal-def.full.json` | 同上（master 新增） | 同上 |
| `crates/core/archi/tests/corpus/drift/expected/api-protocol-map.full.json` | 同上（master 新增） | 同上 |
| `crates/core/archi/tests/corpus/drift/expected/target-unowned.full.json` | 同上（`App` 省略 `path`，`api` 同样缺省即 `declared`） | 同上；这**五份**是 21 份 `.full.json` 中仅有新增条目的五份（其余 **16 份零改动**） |

> **两份 `.dev-team` 契约资产的归属不在这张表**（v5）：`Archi.schema.json` / `Archi.md` 由元素身份经 `api.{contractPath, schemaPath}` 派生，落点**不在** `Backend.Core.Archi` 的 `path` 覆盖内（`archi_module` 覆盖读数只有 `./packages/desktop/src-tauri/crates/core/archi/`；全模型无元素覆盖 `.dev-team/**`）⇒ 按覆盖读数归 `### 无归属`（Q-21），MUST NOT 挂在本分组下。本组只留覆盖内的 **31 个文件**（4 新增 + 27 修改，逐条落在 `./packages/desktop/src-tauri/crates/core/archi/` 下；`lib.i.rs` 是入口同级生成物，同样在覆盖内）。
> `api/paths.rs` **零改动**：proposal 的「放开 `range_covers`」按 `desktop-archi-agent` Module Contract 的「或包一层」口径**无需落地**——`range_covers` / `ranges_overlap` 已是 `pub(crate)`，而 `resolve.rs` / `trace.rs` 与 `api::paths` 同 crate（`pub mod paths`），可见性足够；扩公开面反而要进接口定义，MUST NOT 为它加行。
> 语料与金样（**v4 实名更正**）：`ApiStatus` 缺省即 `declared`——语料里省略 `api` 键与写 `api = "declared"` 等价，故 `apiWithoutPath` 的判据面是「所有 `path` 为空的元素」，不是「显式写了 declared 的元素」。实测随动为**五份** `.full.json`：`api-class-missing`（master 由 `api-mismatch` 改名）/ `api-class-ref` / `api-internal-def` / `api-protocol-map`（后三份是 master 新增的判定语料）/ `target-unowned`，各追加一条；**其余 16 份零改动**。`dsl/**`、`golden_test.rs`、`perf.rs` 零改动。

### 模块 `Backend.Infra.AgentRuntime`

- **入口**：`./packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`（单条）
- **修改意图**：`新增行为`（8 个工具的名字 / 参数 / 响应形状换面，新增两个工具）

**新增文件**

<!-- 本模块零新增源文件：新工具的定义落既有 `sdk/mount.rs`、执行体落既有 `sdk/archi_tool.rs`、投影落既有 `sdk/archi_drift_view.rs`，测试一律落既有 sidecar。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/agent/src/sdk/mount.rs` | 常量 −2 / 改名 3 / +2；`archi_detail_definition`（描述 ≤1500 B、`required`、`additionalProperties: false`）；`archi_check_definition`（`elements` / `files`）；`archi_contract_definition`（`action` 二值 + `element`）；`archi_resolve_definition`（`elements` 的参数描述按 C1 的**截断**口径写，不写 `Err`）；`archi_trace_definition`；删 `archi_api_definition` / `archi_scaffold_definition`；两处 `archi_scaffold` 循环引用清除 + `kind.description` 短形；`build_registry` 仍 19 项、档位换成员 | C7；`elements` 描述与 C1 / Q-16 同口径 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | `module_payload → detail_payload`（必填 + 未知键拒绝 + 删薄概览）；`drift_payload → check_payload`（零参恒全仓 / 范围过滤 / 退役 `scope` 显式拒 / `artifact_check` 失败即 `Err`）；`api_payload` / `link_payload` / `artifact_remedy` / `scaffold_payload` / `scaffold_draft` / `SCAFFOLD_TEMPLATE` 删除；`generate_payload → contract_payload`（`bootstrap` + `generate` 两动作）；新增 `resolve_payload` / `trace_payload`；`ArchiContext::with_generate` 与 `generate` 字段退役；模块头 doc 重写 | C8；`element_payload` / `relation_payload` / `commit` / `ensure_model_clean` 逐字不动 |
| `crates/infra/agent/src/sdk/archi_drift_view.rs` | 三函数合并为 `check_problems(report, artifacts, scope)`；`DRIFT_SCOPES` 删除；档位分槽 + `CHECK_BUDGET_BYTES = 24 * 1024` 的 warn 档聚合（聚合项 `{kind, count, message, hint}`——**仍带 `message`**）与 `truncated` 标记；删 `counts` / `model` / `modelHash` / `durationMs` | C9；`tier` 仍 `#[serde(skip)]`，零新 DTO 字段 |
| `crates/infra/agent/src/sdk/preclose.rs` | 载荷 `drift_summary(&report, duration_ms)` → `check_problems(&report, &artifacts, None)` + `changedAssets`；`artifact_check` 与 `drift::check` 同走 skipped 臂；`durationMs` 只留引擎日志 | C11；触发条件 / 事件序 / fail-open 三面零改动 |
| `crates/infra/agent/src/sdk/tools.rs` | archi 名再导出换面（删 3 旧名 / 加 3 新名）；`input_path` 的八名 `None` 面换面 | C10；七通用工具行为零改动 |
| `crates/infra/agent/src/sdk/runner.rs` | `mint_archi_context` 的 present 判据改八名任一在场；`.with_generate(...)` 删除 | C10；per-turn 铸造判据形态不变（名字清单包含） |
| `crates/infra/agent/src/compose.rs` | archi 臂八名换面；`archi_matrix` 九格按 proposal 重列；模块头 doc 的臂描述与矩阵注释随动 | C10；`db_tables` / `db_query` 恒 push、`ask` / `finish` / `protect` / `preamble` 四位判定逐字不变 |
| `crates/infra/agent/src/archi-knowledge.md` | 工具面改「全相位读四件 + 两格例外 + 写两件」；探索顺序五问；`archi_module` / `archi_drift` / `archi_generate` / `archi_api` / `archi_scaffold` 零命中 | C12；七段结构逐段保留 |
| `crates/infra/agent/src/archi_knowledge.rs` | 模块头 doc 的骨架描述随工具面换面 | `build` / `knowledge` 的降级语义逐字不变 |
| `crates/infra/agent/src/sdk/mount_test.rs` | 定义面断言换名；新增「`archi_detail` 描述 ≤1500 B」「`archi_check` 零 `scope` 措辞」「`archi_contract` 写面」「registry 19」「`archi_scaffold` / `archi_api` 零命中」；`ELEMENT_FIELD_NAMES` 的消费侧断言迁到 `archi_element` 参数面 | 计数断言 8 / 8 / 17 / 19 / 15 逐字保留 |
| `crates/infra/agent/src/sdk/archi_tool_test.rs` | 8 名的入参校验 / 响应形状断言换面（含未知键拒绝、`scope` 退役拒、`contract` 两动作、`resolve` / `trace` 上限与确定性） | 写工具既有用例逐字保留 |
| `crates/infra/agent/src/sdk/archi_drift_view_test.rs` | `check_problems` 三档断言重写（逐条 `message` / `suppressed` 行 / `artifacts` / B 方案聚合 / 零计数键） | 旧 `drift_summary` / `drift_entries` / `drift_files` 用例整体替换 |
| `crates/infra/agent/src/compose_test.rs` | 九格矩阵断言重写 + `detail ⇒ resolve` 方向性断言 + `trace` 只两格 + 写权对拍集不变 | 计数断言 17 / 15 逐字保留 |
| `crates/infra/agent/src/sdk/tools_test.rs` | archi 名清单与 `input_path` 断言换面 | 七通用工具用例零改动 |
| `crates/infra/agent/src/sdk/runner_test.rs` | `mint_archi_context` 八名判据断言换面 | 铸造形态（名字包含）不变 |
| `crates/infra/agent/src/archi_knowledge_test.rs` | 工具名 needle 集换面；`lf_bytes(trim_end)` 的两处精确断言与三处门限文案按重测值同批冻结 | MUST NOT 删七段中任一段 |
| `crates/infra/agent/src/sdk/preclose_test.rs` | 载荷键集断言换面（`check_problems` 槽位 + `changedAssets`；零 `counts` / `modelHash` / `durationMs`） | skipped 三臂逐字保留 |
| `crates/infra/agent/src/lib.rs` | 两处 `artifact_writer` 注入缝（字段 `:82` / builder `with_artifact_writer` `:234`）的 doc 注释指路：`archi_generate` 执行体 → `archi_contract` 执行体 | 零代码面：字段类型与 `with_artifact_writer` 行为逐字不动 |
| `crates/infra/agent/src/lib_test.rs` | 「端口只在 `archi_generate` 执行臂被调用」的断言文案改 `archi_contract`（`:1628`） | 断言对象（写盘零触发）不变 |
| `crates/infra/agent/src/sdk/policy_test.rs` | `十九项挂载逐工具三档等价于原三张按名常量表` 的**封闭名集**换面：只读组 `archi_module` → `archi_detail`、`archi_drift` → `archi_check`，去 `archi_api` / `archi_scaffold`、加 `archi_resolve` / `archi_trace`；写组 `archi_generate` → `archi_contract`；`unreachable!("挂载清单封闭集外名 {other}")` 臂零改动；`tier("archi_module")` 抽样改 `tier("archi_detail")` | 断言语义（十九项 × 三档逐格对拍）不变；`policy.rs` 本身零改动 |
| `crates/infra/agent/src/sdk/loop_test.rs` | `use crate::sdk::mount::{ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL}` 与全部引用改 `ARCHI_DETAIL_TOOL`（常量改名即编译断）；断言文案「七通用工具保序 + `archi_module` + `archi_search`」同步 | 执行臂分派 / 档位 / 直改主仓 / 自修四条用例的判据不变 |
| `crates/infra/agent/src/sdk/protect/mod_test.rs` | `evaluate分派逐字不变` 的八名表换面（`archi_api` / `archi_scaffold` / `archi_generate` 三旧名出、`archi_resolve` / `archi_trace` / `archi_contract` 三新名入）；只读工具零介入抽样的 `archi_module` → `archi_detail` | `evaluate` 三路分派与 `ProtectRules` 规则集零改动 |

### 模块 `Backend.Core.Workflow`

- **入口**：`./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/workflow/`（单条）
- **修改意图**：`修改行为`（角色提示词的 archi 工具面与盘点点换面；另加入口同级测试面挂载行，产品行为零变化）

**新增文件**

| 路径 | 说明 |
|---|---|
| `crates/core/workflow/src/lib_test.rs` | **入口同级测试面**（本批首次建立、与 `state_test.rs` 同形）：**空壳**（仅模块 doc、零用例）由实现相位建出并挂载（`lib.rs` 的 `#[cfg(test)] mod lib_test;`，见下一表首行）；**用例归测试相位**（`test-design.md` 的 Workflow 章右侧即本文件）。此前该模块入口同级无 sidecar，测试相位只能落到子模块 `write/phase_table_test.rs` |

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/workflow/src/lib.rs` | 尾部加 `#[cfg(test)] mod lib_test;` 挂载行（与既有 `#[cfg(test)] mod state_test;` 同形，**与空壳同批落地**），模块边界 doc 的五块清单零改动 | 入口同级测试面的唯一接线点；**零产品代码面**（`pub mod` 五项与出口面逐字不动）——用例归独立测试相位 |
| `crates/core/workflow/src/prompts/proposal-planner.md` | 工具行换面（`detail` / `search` / `resolve` / `check` / `element` / `relation`，零 `archi_contract` / 零 `archi_trace`）；架构盘点改「一次 `archi_resolve(files = 锚点)` 取切片」；模式判定改 `coverage` / `gaps.unowned` 事实；自查句 `archi_drift → archi_check`；禁令句 `archi_generate → archi_contract` | C12 |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 加 `archi_resolve`（涉及模块 + 禁止修改模块 → 文件与资产落点）与 `archi_trace`（只读确认方向与影响面、MUST NOT 借它补拓扑）；`archi_api` → `archi_check` + `archi_contract`；`archi_generate` → `archi_contract`；`archi_module` → `archi_detail` | C12 |
| `crates/core/workflow/src/prompts/code-analyze-planner.md` | 同 `dev-design-planner`（工具面同式） | C12 |
| `crates/core/workflow/src/prompts/test-design-planner.md` | 工具行加 `archi_resolve`；接口面来源 `archi_module` → `archi_detail` | C12 |
| `crates/core/workflow/src/prompts/implementation-generator.md` | 「`archi_module` 定位」→「`archi_resolve` 定位」；`archi_api` + `archi_drift` → `archi_check`（带 `elements` 范围）；零 `archi_contract` | C12 |
| `crates/core/workflow/src/prompts/code-review-evaluator.md` | 工具行 `archi_module` → `archi_detail`、删 `archi_api`、加 `archi_resolve`（零 `archi_check`）；C11 正文的接口面读数改 `archi_detail` | C12 |
| `crates/core/workflow/src/prompts/dev-design-evaluator.md` | `archi_module` → `archi_detail`、加 `archi_resolve` | C12 |
| `crates/core/workflow/src/prompts/code-analyze-evaluator.md` | `archi_module` → `archi_detail`、加 `archi_resolve`（CA9 读数同步换名） | C12 |
| `crates/core/workflow/src/write/phase_table_test.rs` | `ARCHI_PROMPT_MATRIX` 的五维（`archi_module` / `archi_search` / `archi_api` / `archi_drift` / `archi_scaffold`）与 `ARCHI_TOOLS: [&str; 5]` 换成本批八名 + 对应列的命中矩阵；`implementation_generator含archi_api自检句` / `其余md零archi_api` / `三工具名并集与矩阵一致` / `archi工具表述只给用法不复述响应字段` 四组断言按新工具面重写（`（发现` / `（定位` 的用法标注与响应字段黑名单保持同一口径） | 8 份 md 的矩阵对拍是跨模块硬断（prompt 改了而它不改即红灯）；`非命中md零archi字样` 与 6 份零涉及面逐字保留 |

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`，生成面即本模块的产出）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`修改行为`（生成面追加一个封闭词汇值；经 Q-1 裁决开放）

**新增文件**

<!-- 零新增：`bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts` 三份既有产物，本批只重生成其中两份。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | `ArchiDriftKind` union 末位追加 `"apiWithoutPath"` | **生成物**：由 `pnpm bindings:export` 重生成，MUST NOT 手改 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | `ArchiDriftKindSchema` 末位追加 `z.literal("apiWithoutPath")` | 同上；`bindings.zod.check.ts` 零改动 |

### 模块 `Desktop`

- **入口**：未声明（模型 `entry` 省略；本批 MUST NOT 编造，亦不补）
- **覆盖**：`./packages/desktop/src/`（单条）
- **修改意图**：`修改行为`（仅一个前端守卫断言；经 Q-1 裁决开放）
- **本组只含一个经裁决开放的文件**：`Desktop` 是 proposal 的**禁止修改模块**，其余文件仍锁在「禁止修改文件」内，MUST NOT 改动。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/lib/ipc.test.ts` | `ARCHI_DRIFT_KINDS` 常量与「`ArchiDriftKind` 八值且前六值序不变」断言改为九值（前八值序不变、新值末位） | 与 `bindings.zod.ts` 的生成面同批；断言语义（逐值且有序）不变 |

### 模块 `Backend.Core.Foundation`

- **入口**：`./packages/desktop/src-tauri/crates/core/foundation/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/foundation/`（单条）
- **修改意图**：`内部实现`（公开面零变化；只收窄一条既有测试守卫的判据面）
- **登记理由**：proposal 未列本模块，但 `layout/mod_test.rs` 的 `api段族零兼容壳与转发别名` 在**全包**内扫符号 `archi_contract`——与改名后的**工具名**字面量相撞（`ARCHI_CONTRACT_TOOL` / `"archi_contract"` / `mod.rs` 注释里的 `archi_contract(…)` 文本都会命中该扫描）。守卫的对象是**目录派生族**（`archi_contract_dir` / `archi_contract_rel_dir`，即「一个目录两个名字」的转发函数），故判据收窄到这两个符号；产品面（`layout/mod.rs`）仍零改动，「`api` 段族零残留」的语义逐字不变。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/foundation/src/layout/mod_test.rs` | `api段族零兼容壳与转发别名` 的全包 symbol 扫描由单名 `archi_contract` 收窄为 `archi_contract_dir` / `archi_contract_rel_dir` 两名各一轮（失败消息带被判名），并加一行注释说明「工具名 ≠ 目录派生符号」；`scan_for_symbol` 与其余循环逐字不动 | 判据从「字符串片段」收到「目录派生符号」：工具名 `archi_contract` 与「转发的目录派生函数」是不同对象。同文件的 `契约目录复用相对族与绝对族同源`、`契约目录两函数体形态` 与 `:1595` 的 `graph_dir_name零字面量纪律` 均零改动 |

### 模块 `Backend.Infra.ArchiRuntime`

- **入口**：`./packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/archi/`（单条）
- **修改意图**：`内部实现`（公开面零变化；只跟一个封闭词汇的长度断言）
- **登记理由**：proposal 的 `### 禁止修改模块` 含本模块（理由：生成物写盘单点 `write_artifacts` 与报告落盘零变化）。`src/lib_test.rs` 是该模块的**测试 sidecar**，其中 `零漂移判据新增` 断言 `ArchiDriftKind::ALL.len() == 8`——Q-1 裁决的九值使这条断言必然红灯。禁令理由（写盘端口与报告落盘）**不覆盖测试断言**，故按**窄例外**登记（Q-15，形态同 `Desktop` 的 `ipc.test.ts`）；模块的**产品面零字节改动**（`write_artifacts`、报告落盘、`runner.rs` 全不动）。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/archi/src/lib_test.rs` | `零漂移判据新增` 的 `ArchiDriftKind::ALL.len()` 断言 8 → 9，失败消息文案随动（「漂移判据九值」） | 九值的机械随动；同用例内 `FixScope::ALL` 九值与「`types` 不进任何漂移判据」的代码面判据逐字不变 |

### 撤出登记（v4 · 非变更面）

| 曾登记的组 | 曾登记的改动 | 撤出理由（实测） |
|---|---|---|
| `Backend.Infra.VcsRuntime`（`./packages/desktop/src-tauri/crates/infra/vcs/`） | `crates/infra/vcs/src/git_test.rs`：`pnpm run check` 的 `cargo fmt --all` 对该文件的重排 | **不成立**：`cargo fmt --all -- --check`（`packages/desktop/src-tauri`）退出 0、`git status` 对该文件零 diff ⇒ 该组零文件改动，整组撤出。MUST NOT 为凑清单去动该文件 |

### 契约资产与规格增量

> **本批的契约面改动是「一份接口定义 + 它自己的生成物」**（v3 / P2 全量版）。其余 18 份接口定义、其余 8 份生成物、全部 `graph/model/*.toml` 与 `config.json` 零字节；`archi_element` / `archi_relation` **零调用**（拓扑不动）。

> **归属读数（v5）**：下表三份产物按 `archi_module` 的 `api.{contractPath, schemaPath, generatedPath}` 取落点，但**归属分组按 `path` 覆盖读数判**：`lib.i.rs` 落入口同级 → 在 `Backend.Core.Archi` 覆盖内（留模块分组）；两份 `.dev-team` 资产在覆盖外 → 归 `### 无归属`（Q-21）。本表只登记改动内容与读数，**不构成第二个归属**（`MUST NOT` 读成「同一文件两处归属」）。

| 资产 | 路径 | 新增 / 修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **修改（本批已落盘）** | 8 op / 36 `$defs` / 20 `properties` 键 = 8 op + 12 类型导出（5 对请求 / 报告 + `PairFacts` + `ArchiDriftKind`）；坐标为 `resolve`、边事实为 `edge_facts`、拓扑为四个 `trace_*`；其余 24 个 `$defs` 是内部定义（含 `TraceDirection`）。`$comment` 同批换新句（用 `archi_check` 自查），故 `Q-11` 的「19 份旧句」变 18 份 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi.md` | **修改（本批已落盘）** | 「契约面」段重写：删「签名位指不到具名类型」「只有纯标量操作进契约面」两条已失效表述，改为「响应类型由契约拥有 + 四条能力边界（路径位 / 生命周期 / payload union / 接收器位）与对应处置」；「面地图」补 `resolve` / `trace` 两行 |
| 生成物 | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **修改（`archi_contract(generate)` 重生成）** | 36 类型 + 8 行签名见证（原 2 行）；幂等（第二次 `written: []`）；MUST NOT 手改 |
| 模型声明 | `.dev-team/architecture/graph/model/*.toml` | **零改动** | 零新元素 / 零新边 / 零 `path` / `entry` 改动（proposal ⑤） |

**接口面读数（本批前后，可复核）**

| 元素 | 读数 | 本批 diff |
|---|---|---|
| `Backend.Core.Archi` | 前：`ops: [is_identifier, is_fqn]` / `$defs {}`；后：`ops` 八条 / 36 具名类型 / `abstract` 从「只有操作」变为「有操作与类型」 | 两份（接口定义 + 生成物） |
| `Backend.Infra.AgentRuntime` | `present: false`（接口未写） | 无文件；`schemaMissing` / `docMissing` 仍为 warn（R11：本批 MUST NOT 顺手补写） |
| `Backend.Core.Workflow` | `present: true` / `ops: []` / `types: []`（真留白） | 零字节（本批零公共 API 变化） |

**逐元素接口面三态（v4 复核 · T14 的机械读面）**：

| 元素 | 接口面事实（实测） | 本批写入 | 「公共函数 / API」「类型定义」两表的处置与理由 |
|---|---|---|---|
| `Backend.Core.Archi` | schema 在盘且非空：8 op / 36 `$defs` / 20 `properties` 键（8 op + 12 类型导出） | **改**（接口定义 + 生成物 + 模块文档同批） | 6 个函数行与 36 个具名类型行**逐条进契约**（`properties` 导出 12 / `$defs` 内部定义 24）；零「无可用契约」 |
| `Backend.Infra.AgentRuntime` | **接口定义不在盘**（`Backend/Infra/AgentRuntime.schema.json` 缺失）⇒ **无可用契约** | 零文件（R11：MUST NOT 顺手补写；`schemaMissing` / `docMissing` 仍 warn） | 「公共函数 / API」里本模块的 7 行（`detail_payload` / `check_payload` / `contract_payload` / `resolve_payload` / `trace_payload` / `check_problems` / `mint_archi_context`）与类型 `CheckScope` 一律 `不适用（模块内）`。**理由**：它们是工具执行体（crate 内面），且本批明确不补接口面 |
| `Backend.Core.Workflow` | schema 在盘但 `$defs {}` + `properties {}`（**在盘留白**） | 零字节 | 本批零公共 API / 零类型（改动全是 `src/prompts/` 文本 + 入口同级测试面挂载行）⇒ 留白与两表**两侧一致**，不是遗漏 |

**复核工具版本注记（v4）**：本相位实测所用的 `archi_drift` / `archi_api` 是**改动前构建**的工具（`archi_drift` 仍返回退役的 `scope` / `counts` / `modelHash` / `durationMs` 形状，`modelWarnings` 尚未含 `apiWithoutPath`）。因此它们的读数只有两项可用：① `archi_api check` 的 `artifacts` 三列（生成物新鲜度）；② `apiFindings` 的成因集与计数。**`apiWithoutPath` 的仓内读数不从这些工具取**——它由 `drift/mod_test.rs` 的既有断言与五份语料金样承担（本仓 `api = declared` + 空 `path` 恰 6 个 `composite`，恒 warn）。

**契约能力边界（P2 之后仍然成立的四条，全部对着 `core/archi/src/api/` 的代码可复核）**：① **路径值位**（契约无「路径」标量 ⇒ 助手收 `&str`）；② **生命周期 / 泛型**（`ENTRY_STRUCTURAL_KEYS` 无生命周期位 ⇒ 请求类型 owned）；③ **带判别键的 payload union**（`Shape::PayloadUnion` 无 wire 面 ⇒ 拆四 op）；④ **接收器位**（`&self` / by-value `self` 只在 `x-class` 成员上有落点 ⇒ 五个 crate 内成员）。**这四条不是待办**——它们是「为什么某条面在契约里长得不直白」的唯一理由，MUST NOT 被读成「还有一部分接口没写」。

**规格增量修订**（本 change 自己的 `specs/`）：

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `openspec/changes/archi-graph-agent-tools/specs/desktop-archi-drift/spec.md` | 加一条 MODIFIED：`ArchiDriftKind` 由八值扩为**九值**（`ALL` 九值、`as_str` 一词、`drift_fix_scope` 九行），报告 `version` 仍 4；**并声明该封闭词表已迁进接口定义**（`$defs.ArchiDriftKind`，`properties` 导出） | 与基线 `desktop-archi-drift` 的封闭词汇条款同址修订 |
| `openspec/changes/archi-graph-agent-tools/specs/desktop-archi-model/spec.md` | 「本变更 `bindings.ts` 零 diff」一句改为「零新增命令 / 零新增 DTO 类型；`bindings` 仅 `ArchiDriftKind` 一值追加」；并补一句「`Backend.Core.Archi` 的接口定义与其生成物同批改动（P2 全量版：契约拥有响应类型），其余 18 份零字节」；同文件三处 `pair_facts`（`:143` / `:194` / `:203`）改名 `edge_facts`（`archi_relation` 与 `archi_trace(edge)` 的共用句同改） | 与 AC-12 的修订一致；改名与 C4 单点一致 |
| `openspec/changes/archi-graph-agent-tools/specs/desktop-archi-agent/spec.md` | Module Contract **五处**随本设计定稿：① `src/api/paths.rs` 由「改」改「零改动」；② `src/dto.rs` 行补 `INTERFACE_UNREADABLE` 文案换名与两方法的 `pub(crate)` 可见性；③ `Backend.Core.Archi` 表补两行——「`src/api/` 指路文案换名（判据与闸序零改动）」与「**接口定义 + 生成物同批迁移**（8 op / 36 `$defs`）」；④ `src/relation.rs` 行改名 `edge_facts`；⑤ `src/trace.rs` 行改为**四个 op**（一函数四臂退场）。**另两处随 v3 必改**：⑥ 工具契约段的「**零线面**：响应类型 MUST NOT 派生 `specta::Type`，MUST NOT 进 IPC 命令面、TS bindings 与生成物（agent-only 投影）」须改写为「不进 IPC 命令面、不进 `bindings`；响应类型由 `Backend.Core.Archi` 的接口定义拥有（`properties` 导出 12 / `$defs` 内部定义 24），生成物只有入口同级的 `lib.i.rs`」；⑦ 同文件三处 `pair_facts`（`archi_trace(edge)` 的复用句）改名 `edge_facts` | 契约面口径与「清单里的文件 = 实际改的文件」对齐；⑥ 是 v3 唯一与 spec 原文**直接互斥**的一句（生成类型确实 derive `specta::Type`、确有生成物） |
| `openspec/changes/archi-graph-agent-tools/specs/desktop-agent-execution/spec.md` | Module Contract 的 `src/sdk/policy.rs` 行由「改：`READONLY_TOOLS` 名单换面」改为「**零改动**」；**不删行**；同批复核计数表述（工具名 8 / archi 臂 8 / `dev-design/executor` 17 / `registry()` 19、五只读 + 三写） | Q-4：消除「delta 要求改一个不存在的常量清单」与「`policy.rs` 零字节改动」的互斥 |
| `openspec/changes/archi-graph-agent-tools/proposal.md` | AC-12 与「不含」④ 表述按 Q-1 修订；`### 禁止修改模块` 的 `Desktop` 行按 Q-1 修订；**v3 新增**：`### 涉及模块` 的 `Backend.Core.Archi` 行 `api` 列由「**agent-only 投影，不加 `specta::Type`、不进 schema、不进 bindings**」改为「**响应类型由契约拥有**（8 op / 36 `$defs`，手写侧只填值）；仍不进 IPC 命令签名、不进 `bindings`」，`graph` 列注明「生成物 `lib.i.rs` 同批重生成」 | 三处范围修订留痕；改后「禁令 / 清单 / 契约」三方不再互斥 |


### 无归属

| 路径 | 原因 |
|---|---|
| `packages/desktop/package.json` | 不在任何元素的覆盖范围内（模型未声明 `packages/desktop` 包根）；版本纪律要求每个桌面源码变更 patch +1 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **契约资产（接口定义）**：**不在任何元素的覆盖范围内**——元素 `path` 只覆盖源码目录，`.dev-team/**` 全模型零覆盖（`archi_module` 覆盖读数与 `archi_drift` 的归属读数同源）⇒ 按覆盖读数归本段（Q-21）。改动内容：2 op / `$defs {}` → 8 op / 36 `$defs`（C14） |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | **契约资产（模块文档）**：同上——覆盖外、归本段。改动内容：`## 契约面` 段重写（响应类型由契约拥有 + 四条能力边界）、面地图补 `resolve` / `trace` 两行（C14） |
| `openspec/changes/archi-graph-agent-tools/specs/**` 与 `proposal.md` | 本 change 自己的规格 / 提案增量，不在模型覆盖范围（`openspec/**` 亦是扫描排除面）；见「规格增量修订」表五行 |
| `openspec/changes/archi-graph-agent-tools/design.md` · `tasks.md`（以及测试相位会改的 `test-design.md`） | 本相位的产物，同上。**`test-design.md` 的复核口径变了（v3）**：`Backend.Core.Archi` 的接口定义现在**非空且与两表一致**，故该模块的 `#### 待测功能` 必须按「每个 op + 每个具名类型」从接口定义派生（原「新增面零条目」的写法作废），`## 不可测试项 1` 的整段论证也随之退场；`## 不可测试项 2`（`AgentRuntime` 无接口定义）与 `11`（`elements` 超限口径 / `coverage` 五键）保留 |

### 豁免登记（旧名字面量在案、本批零改动）

> 两条都是**单个断言行**级的豁免，不是文件级：`crates/core/foundation/src/layout/mod_test.rs` 的**其余部分已进变更清单**（`Backend.Core.Foundation` 分组，`api段族零兼容壳与转发别名` 的守卫收窄），只有 `:1595` 那一行保持零改动。两条都落在 **proposal `### 涉及模块` 之外**的模块覆盖范围内（`Backend.Core.Agent` / `Backend.Core.Foundation`，覆盖范围经 `archi_module` 取；后者只是本批的机械面、不是功能面）——登记在此只为把 AC-9 的「旧名零命中」与 `tasks.md` 终检行的实测口径钉死：**两行都不是漏项**，本批 MUST NOT 为对齐旧名去改它们。

| 路径:行 | 旧名形态 | 所属模块（覆盖范围） | 零改动理由 |
|---|---|---|---|
| `packages/desktop/src-tauri/crates/core/agent/src/runner_test.rs:613` | 字符串字面量 `"archi_module"`（`tools: Some(vec!["read".to_owned(), "archi_module".to_owned()])`） | `Backend.Core.Agent`（`./packages/desktop/src-tauri/crates/core/agent/`） | Q-10：被测语义是「`SessionInjections.tools` 的名字清单**原样透传**」，该字面量是注入面夹具的**任意名字**（零工具依赖）。改它会把本批推进一个无关模块（`Backend.Core.Agent` 在本批零代码改动），MUST NOT 为对齐旧名扩范围 |
| `packages/desktop/src-tauri/crates/core/foundation/src/layout/mod_test.rs:1595` | 负向断言 `!source.contains("API_DIR_NAME") && !source.contains("archi_api")`（用例 `graph_dir_name零字面量纪律`） | `Backend.Core.Foundation`（`./packages/desktop/src-tauri/crates/core/foundation/`） | Q-12：断言对象是 `foundation/src/layout/mod.rs` 里**退役 `api` 段族**（`API_DIR_NAME` / `archi_api_dir` / `archi_api_rel_dir`）零残留；`"archi_api"` 只作「不得出现」的针，删掉工具后该断言恒真 ⇒ **与本批同向**，改了反而是删守卫。**本行零改动 ≠ 文件零改动**：同文件 `:1863` 起的 `archi_contract` 全包守卫与工具名相撞，已按 `Backend.Core.Foundation` 分组进清单（见上）；同文件 `:1766` / `:1813` / `:1830` / `:1849` 的 `archi_api_dir` / `archi_api_rel_dir` 属符号名，不在 AC-9 的命中形态内 |

### 禁止修改文件

经 `archi_module` 的覆盖范围翻译（proposal `### 禁止修改模块` → 文件；**proposal 的两行窄例外已从禁止面扣除**，其余文件 MUST NOT 进入变更清单）：

| 模块 FQN | 覆盖范围（模型声明） | 禁止修改的文件 | 原因 |
|---|---|---|---|
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | `packages/desktop/src-tauri/src/**`（含 `commands/archi/mod.rs`；其两处 doc 注释见 Q-9 待裁，裁决前零改动） | IPC 命令面零变化：`archi_module` / `archi_drift` 是**命令名**，与 agent 工具名是两个独立字面量；零新命令、零 DTO 字段、零 `bindings:export` 结构变化 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 上述目录下除 `src/lib_test.rs`（proposal 窄例外）的**全部文件**：`api_artifacts.rs` / `lib.rs` / `report.rs` / `runner.rs` / `lib.i.rs` | 生成物写盘单点（`write_artifacts`）与报告落盘零变化：`archi_contract` 只是把端口调用挂到工具面 |
| `Desktop` | `./packages/desktop/src/` | 上述目录下除 `src/lib/ipc.test.ts`（proposal 窄例外）的**全部文件** | 前端零**行为**改动：无新 IPC、无新 DTO 字段；proposal 该行已明写九值断言的窄例外 |
| `Backend.Core.Archi` 的判据面 | `./packages/desktop/src-tauri/crates/core/archi/src/api/` | `api/**` 扣除四类文案例外（见下段）：`api/check.rs` / `api/extract/**` / `api/emit/**` / `api/naming.rs` / `api/paths.rs` / `api/diff.rs` 等逐字不动 | `apiFindings` 成因集、档位、装载闸 ①–⑩、`passed()` 三合取逐字不变；本批只换**指路文案** |

**窄例外（非禁止面、已入变更清单；proposal 禁令行明写，不属静默纳入）**：

| 文件 | proposal 依据 | 变更清单落点 | 改动面 |
|---|---|---|---|
| `packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs` | `### 禁止修改模块` 的 `Backend.Infra.ArchiRuntime` 行「窄例外一行」 | 模块 `Backend.Infra.ArchiRuntime`（修改意图 `内部实现`） | `ArchiDriftKind::ALL.len()` 8 → 9 的既有断言随动；该模块**产品面零字节** |
| `packages/desktop/src/lib/ipc.test.ts` | `### 禁止修改模块` 的 `Desktop` 行「窄例外一行」 | 模块 `Desktop`（修改意图 `修改行为`） | `ARCHI_DRIFT_KINDS` 与两处值数断言的九值随动；前端**行为零改动** |

`Backend.Core.Archi` 判据面的**文案例外**（已入清单，非禁令）：`api/mod.rs`（`SCHEMA_WRITER_NOTICE` + 一处 doc 注释）、`api/schema.rs`（两处 `ApiError::Contract` 出路句）、`api/render.rs` / `api/contract.rs`（各一处 doc 注释）、`api/schema_test.rs`（一处 needle）——全是 `archi_api` / `archi_contract` 的**指路文案**：删了工具却留着「去调它」的句子会直接误导调用方；判据逻辑、闸序与产物形态零改动。

> 除上述窄例外与文案例外，禁止修改文件**零字节改动**，MUST NOT 以「改名顺手」「格式顺手」为由纳入；`Desktop.GeneratedBindings` 的两份生成物在 `packages/desktop/src/types/generated/`（不属 `Desktop` 的覆盖范围，是另一元素），不构成本禁令的例外。

### 公共函数 / API

> **「契约处置」列取值封闭**：`进契约` / `不适用（模块内）` / `删除·本就未声明` / `—（公共面不变）`。**标记规则**：只有**公共面**（导出名 / 签名 / 返回类型 / 行为语义）的增删改才标「新增 / 修改」；纯实现重构（含 `relation_detail` / `owner_of` 改薄包装）标「—」并登记在本表下方的「内部接线面」——它们不构成契约义务。
> **契约面迁移之后本表与接口定义一一对应**：六个函数行逐条是 `Archi.schema.json` 的 `properties` 键（`resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`）；`infra/agent` 的五个执行体与两个投影 / 铸造函数是 crate 内面。**为什么 crate 内面仍列此表**：它们是 8 个 agent 工具的**唯一行为面**，而 `Backend.Infra.AgentRuntime` 的接口定义不在盘（见「逐元素接口面三态」）——列此只为把「入参键集 / 响应形状」的增删改登记在案；其「契约处置」一律 `不适用（模块内）`，MUST NOT 被读成「该模块有未写的契约」。

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `resolve` | `crates/core/archi/src/resolve.rs` | 新增 | `pub fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String>` | 坐标切片唯一入口：一次模型 load + 前缀比较 + 在盘判定；错误面为模型结构诊断文案（与 `dto` 同口径）；空模型返回全 `null` 归属而非 `Err`；六处上限（含 `elements`）一律以 `truncated` 表达、零 `Err` | 进契约 |
| `edge_facts` | `crates/core/archi/src/relation.rs` | 新增（原名 `pair_facts`） | `pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String>` | 元素对事实单点：`declared` **可空**（未声明不 `Err`）；起点元素缺席仍 `Err`；`scannedFiles` = 该次取样面大小；两桶求差走 `drift::api_buckets`。改名理由：`pair_facts` 的派生别名 `PairFacts` 与同名类型相撞（生成器错误面） | 进契约 |
| `trace_expand` | `crates/core/archi/src/trace.rs` | 新增 | `pub fn trace_expand(root: &str, request: ExpandRequest) -> Result<ExpandReport, String>` | 多跳邻域：BFS 层序 + 同层 FQN 序 ⇒ 同输入逐字节相同；`frontier` 给收敛点；`nodes ≤ 120` / `edges ≤ 240` 超限 `truncated` | 进契约 |
| `trace_path` | 同上 | 新增 | `pub fn trace_path(root: &str, request: PathRequest) -> Result<PathReport, String>` | 最短依赖链；`found = false` 是事实不是 `Err`；多解只取一条确定性链 | 进契约 |
| `trace_subtree` | 同上 | 新增 | `pub fn trace_subtree(root: &str, request: SubtreeRequest) -> Result<SubtreeReport, String>` | 子树聚合：`internal` / `incoming` / `outgoing` 三类边计数为真值，清单受上限约束 | 进契约 |
| `trace_edge` | 同上 | 新增 | `pub fn trace_edge(root: &str, request: EdgeRequest) -> Result<EdgeReport, String>` | 元素对事实的拓扑投影（与 `edge_facts` 同一份对账）；`declared = null` 不是错误 | 进契约 |
| `relation_detail` | `crates/core/archi/src/relation.rs` | —（公共面不变） | `pub fn relation_detail(root: &Path, from: &str, to: &str) -> Result<ArchiRelationDetail, String>` | 签名与行为逐字不变；实现是「要求 `declared` 非空」的薄包装（关系缺席文案与 `modelFile` / `modelLine` 语义不变） | —（公共面不变） |
| `owner_of` | `crates/core/archi/src/scan/owner.rs` | —（公共面不变） | `pub fn owner_of(&self, rel_path: &str) -> Owner` | 签名与行为逐字不变；实现改 `owner_match` 的薄包装 | —（公共面不变） |
| `module_overview` | `crates/core/archi/src/dto.rs` | 删除 | — | 薄概览；唯一产品消费者（`archi_tool::detail_payload` 的薄概览支）同批删除；`ArchiElementBrief` / `to_brief` 保留给 `archi_search` | 删除·本就未声明 |
| 六个 op 的 crate 根出口 | `crates/core/archi/src/lib.rs` | 新增 | （`pub use resolve::resolve;` + `pub use trace::{trace_expand, trace_path, trace_subtree, trace_edge};` + `pub use relation::edge_facts;`） | 跨 crate 单点出口；**类型出口随 `pub use api_gen::*`**（见 C14），MUST NOT 再逐个 `pub use` 生成类型 | 进契约（随六个 op） |
| `detail_payload` | `crates/infra/agent/src/sdk/archi_tool.rs` | 修改（改名 + 收窄） | `fn detail_payload(&self, input: &Value) -> Result<Value, String>` | `element` 必填；`file` / `files` / `dirs`（及 `path` / `dir`）显式拒并指路，词汇外键一律点名；删薄概览 | 不适用（模块内） |
| `check_payload` | 同上 | 修改（改名 + 换面） | `fn check_payload(&self, input: &Value) -> Result<Value, String>` | 零参恒全仓；`elements` / `files` 判定后过滤；`scope` / `mode` / `root` 显式拒；响应由 `check_problems` 投影；`artifact_check` 失败即 `Err` | 不适用（模块内） |
| `contract_payload` | 同上 | 新增（吸收两处） | `fn contract_payload(&self, input: &Value) -> Result<Value, String>` | `action ∈ {bootstrap, generate}`；`bootstrap` 调 `archi::bootstrap` 出 `{schema, doc}` 零写盘；`generate` 渲染 → 逐份 `ProtectRules` → 端口写盘（原 `generate_payload` 三步逐字沿用） | 不适用（模块内） |
| `resolve_payload` | 同上 | 新增 | `fn resolve_payload(&self, input: &Value) -> Result<Value, String>` | 键集校验（至少一键、词汇外键拒）→ `archi::resolve` → `to_value` → `cap_result`；按值构造 `ResolveInput`（零借用） | 不适用（模块内） |
| `trace_payload` | 同上 | 新增 | `fn trace_payload(&self, input: &Value) -> Result<Value, String>` | `action` 四值分派到四个 `archi::trace_*`（动作词表在本层），各动作必填校验 → `to_value` → 插入 `action` 键 → `cap_result` | 不适用（模块内） |
| `check_problems` | `crates/infra/agent/src/sdk/archi_drift_view.rs` | 新增（替三函数） | `pub(crate) fn check_problems(report: &Report, artifacts: &archi::ArchiApiCheck, scope: Option<&CheckScope>) -> Value` | 工具响应与收口 notice 的唯一投影；档位分槽 + 24 KB 预算聚合（warn 档超预算聚合为 `{kind, count, message, hint}`，**聚合项仍带 `message`**）+ `truncated` 与分槽计数；零计数键。`artifacts` **非 `Option`**：`artifact_check` 的失败由调用方各自处置（C9） | 不适用（模块内） |
| `mint_archi_context` | `crates/infra/agent/src/sdk/runner.rs` | 修改（判据名换面） | `pub(crate) fn mint_archi_context(names: &[String], workspace_root: &Path) -> Option<ArchiContext>` | 签名不变；present 判据改八名任一在场；不再接 `with_generate` | 不适用（模块内） |

> `archi_detail` / `archi_check` / `archi_contract` / `archi_resolve` / `archi_trace` / `archi_element` / `archi_relation` / `archi_search` 是 **agent 工具**，不是 IPC 命令：执行体即其全部执行面，命令面仍九条（见「路由 / API 设计」）。`archi_trace` 的工具面仍是**一个**带 `action` 四值的工具——四个 op 是它的领域面，不是工具面。

**内部接线面**（非公共 API；登记落位与签名，防实现分叉）

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 |
|---|---|---|---|---|
| `owner_match` | `crates/core/archi/src/scan/owner.rs` | 新增（`pub(crate)`） | `pub(crate) fn owner_match(&self, rel_path: &str) -> Option<OwnerMatch>` | 归属结构面：`matched` = 命中的归一后 `path` 条目（`via = Generated` 时为 `None`）；契约表达不了接收器位，故只在本 crate 可见 |
| `OwnerVia` / `OwnerMatch` | 同上 | 新增（`pub(crate)`） | `OwnerVia { Path, Generated }` / `OwnerMatch { fqn, matched, via }` | 供 `resolve.matches` 直出；跨元素一律经 `ResolveMatch` 的 `string` 字段 |
| `ElementKind::requires_path` | `crates/core/archi/src/dto.rs` | 新增（`pub(crate)`） | `pub(crate) fn requires_path(self) -> bool` | `path` 必填的 kind 判据单点（`Package` / `Module`）；`resolve.gaps.paths` 与 `drift` ④ 段 `noPath` 分档共用 |
| `ElementKind::allows_multiple_paths` | 同上 | 新增（`pub(crate)`） | `pub(crate) fn allows_multiple_paths(self) -> bool` | `path` 基数上界单点（`!Package`）；`parse::validate_path` 改调它（纯重构） |
| `asset_facts` | `crates/core/archi/src/resolve.rs` | 新增（文件内私有） | `fn asset_facts(root: &Path, element: &ArchiElement) -> ResolveAssets` | 三资产在盘（派生 + `is_file`）；`composite` / 无 `path` ⇒ `applicable = false` |
| `region_of` / `neighbors_of` | 同上 | 新增（文件内私有） | `fn region_of(…) -> ResolveRegion` / `fn neighbors_of(…) -> ResolveNeighbors` | 四类分类 + `partial` 双清单 + 每类上限 / 1-hop（每侧 ≤ 20） |
| `adjacency` / `frontier_of` | `crates/core/archi/src/trace.rs` | 新增（文件内私有） | `fn adjacency<'a>(model: &'a Model) -> Adjacency<'a>` / `fn frontier_of(…) -> Vec<FrontierNode>` | 出 / 入边邻接表（按对端 FQN 排序，确定性的唯一来源）/ 收敛点 |
| `CHECK_BUDGET_BYTES` | `crates/infra/agent/src/sdk/archi_drift_view.rs` | 新增 | `const CHECK_BUDGET_BYTES: usize = 24 * 1024;` | warn 档预算的唯一数字单点（error 档不参与） |

### 类型定义

> **契约面迁移之后本表与接口定义一一对应**：36 个具名类型全部是 `Archi.schema.json` 的 `$defs` 键（生成 `pub struct` / `pub enum`），手写侧零同名定义。**12 个类型在 `properties` 用 `$ref` 导出**（公共面：5 对请求 / 报告 = `resolve` + 四个 `trace_*`，加 `PairFacts` 与 `ArchiDriftKind`），其余 24 个是内部定义（含被请求类型 `$ref` 传递引用、自己不导出的 `TraceDirection`）。**标记规则同「公共函数 / API」**：只有**公共面**（导出名 / 类型形状）的增删改才标「新增 / 修改」；`pub(crate)` 类型标 `—（crate 内面）` 并登记在「内部接线面」——它们不构成契约义务，也 MUST NOT 被读成「漏写的导出」。

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ResolveInput` · `ResolveReport` · `ResolveModel` · `ResolveCoverage` · `ResolveMatch` · `ResolveElement` · `ResolveEntry` · `ResolveAssets` · `ResolveAsset` · `ResolveAssetFiles` · `ResolveAssetFile` · `ResolveGaps` · `ResolveNeighbors` · `ResolveNeighbor` · `ResolveRegion` · `RegionEntry` · `RegionPartial`（17） | `Archi.schema.json` → `lib.i.rs` | 新增 | 坐标层报告一族。**`ResolveInput` / `ResolveReport` 是公共面**（后者是 `resolve` 的返回），其余 15 个是内部定义。字段形态按契约落：计数 `i64`、可空 `Option<…>`、`kind` / `gate` / `via` / `absence` 是线格式 `string`；`entry` 用 `ResolveEntry` 镜像（wire 与 `ArchiResolvedEntry` 逐字相同） | 进契约 |
| `ExpandRequest` · `ExpandReport` · `PathRequest` · `PathReport` · `SubtreeRequest` · `SubtreeReport` · `EdgeRequest` · `EdgeReport`（8，`properties` 导出）；`TraceDirection` · `TraceNode` · `TopologyEdge` · `FrontierNode` · `TraceCounts` · `SubtreeEdges` · `SubtreeCounts` · `TraceOccurrence`（8，内部定义） | 同上 | 新增 | 拓扑层请求 / 报告族。`TraceDirection` 是三值封闭词表，被 `ExpandRequest` / `PathRequest` 的字段位 `$ref` 传递引用，但**不在 `properties` 导出**；`FrontierNode` 的线上入边数键是 `in`（本地 `r#in`），**MUST NOT** 派生成 `inDegree`；`TraceOccurrence` 是 `ArchiDriftOccurrence` 的镜像（wire 逐字相同）；边类型本批**改名** `TopologyEdge`（`trace_edge` 的派生别名 `TraceEdge` 与它相撞） | 进契约 |
| `PairFacts` · `PairDeclared` | 同上 | 新增 | 元素对事实面：`PairFacts` 是 `edge_facts` 的返回（公共面），`PairDeclared` 是内部定义；`occurrences` 用镜像 `TraceOccurrence` | 进契约 |
| `ArchiDriftKind` | 同上（`$defs` 九值 `oneOf`）→ `lib.i.rs` | 修改（八值 → 九值；手写枚举 → 生成枚举） | 末位追加 `ApiWithoutPath`（`"apiWithoutPath"`）；`ALL` 九值 / `as_str` / `drift_fix_scope` 九行留在 `drift/report.rs` 的 inherent impl。**既有八值的变体文案逐字照抄** ⇒ `bindings` 的 JSDoc 不变，diff 只多第九值 | 进契约 |
| `OwnerVia` · `OwnerMatch` | `crates/core/archi/src/scan/owner.rs` | —（crate 内面，见「内部接线面」；公共面无变化） | 归属结构面；`pub(crate)`，不进契约（接收器位与内部状态都无落点） | 不适用（模块内） |
| `TraceAction` · `TraceRequest` · `TraceReport` | `crates/core/archi/src/trace.rs` | 删除（本就未导出） | 一函数四臂的形态退场：动作词表归工具参数面，请求 / 报告按动作拆成四个契约类型 | 删除·本就未声明 |
| `CheckScope` | `crates/infra/agent/src/sdk/archi_drift_view.rs` | —（crate 内面；公共面无变化） | `{ elements: Vec<String>, files: Vec<String> }`（空则不过滤）；`Backend.Infra.AgentRuntime` 无接口定义，故不进契约（见「逐元素接口面三态」） | 不适用（模块内） |

<!-- 配置：本变更零新增 / 零修改配置键（无 `config.json` 键、无环境变量、无构建特性）。子表整段省略。 -->

<!-- CLI：本变更零 CLI 改动（`crates/tools/archi-api-gen` 不在本批涉及范围）。子表整段省略。 -->

## 数据模型 (Data Model)

**模型总表**（字段取要义；关系列写「谁读谁写」；持久化列是本批的零改动声明）：

| 模型 | 字段（要义） | 关系 | 持久化 |
|---|---|---|---|
| `ResolveInput`（契约，`properties` 导出） | `files: Vec<String>` / `dirs: Vec<String>` / `elements: Vec<String>`（三组坐标，按值；至少一组）/ `includeFiles: bool` | `resolve` 的唯一入参；`coverage` 回写三组输入的读数 | 无——进程内请求值 |
| `ResolveReport`（契约，`properties` 导出） | `model`（54 / 48 / 142 一类规模读数）/ `coverage`（六键，含 `truncated`）/ `matches[]` / `elements[]` / `assetFiles` / `gaps`（六类事实数组）/ `region`（四类） | `resolve` 的返回；`matches[].element` 是「文件 → 模块」的唯一事实源（`resolve` → `matches` → `elements` 单向） | 无——每次现算、零跨调用缓存 |
| `ExpandReport` · `PathReport` · `SubtreeReport` · `EdgeReport`（契约，四个 `properties` 导出） | 节点集（`TraceNode`：`fqn` / `kind` / `summary` / `path` / `distance`）+ 边集（`TopologyEdge`：`apis` / `types`）+ `frontier` / `counts` / `truncated`；`EdgeReport` 另含 `declared` / `used` / 两桶 / `occurrences` / `scannedFiles` | 四个 `trace_*` op 各一的返回；`EdgeReport` 事实源 = `PairFacts`（不重算）；节点只读模型声明，不读源码 | 无 |
| `PairFacts` / `PairDeclared`（契约；前者 `properties` 导出） | `declared`（可空：`description` / `apis` / `types` / `modelFile` / `modelLine`）+ `used` + `usedNotDeclared` / `declaredNotUsed` + `occurrences`（`TraceOccurrence` 镜像）+ `scannedFiles: i64` | `edge_facts` 的返回；`relation_detail` 的薄包装对象与 `trace_edge` 的事实源（同一对账） | 无 |
| `ArchiDriftKind`（契约，`$defs` 九值 `oneOf`，`properties` 导出） | 九变体（末位 `apiWithoutPath`）+ 本文件的 `ALL` / `as_str` / `drift_fix_scope` 九行 | 报告条目与 `modelWarnings[]` 的 `kind` 词汇；与 `FixScope` 逐值对拍 | 无（报告落盘由 `crates/infra/archi` 的既有面承担，本批零改动） |
| `ArchiDriftEntry` 的 `apiWithoutPath` 条目（既有类型 + 新 kind 值） | 判据两条：`api == Declared` 且 `path` 为空；`occurrences` 单条 = `<叶段>.schema.json` 的派生落点 + `line = 0`；`message` 三要素 = FQN + `kind` / 判据射程 / schema 在盘未被读取 | 进 `model.warnings` ⇒ 不进 `errors[]` / `apiFindings[]`、不影响 `passed` / `status`；与同组合的 `noPath` 并列 | 无（随既有报告结构出线，报告 `version` 仍 4、零字段变化） |
| `CheckScope`（crate 内面） | `elements: Vec<String>` / `files: Vec<String>`（空则不过滤） | `check_payload` → `check_problems` 的唯一范围入参；`passed` / `status` 在过滤前取值 | 无 |
| `OwnerMatch` / `OwnerVia`（crate 内面） | `fqn` / `matched: Option<String>`（命中的归一 `path` 条目；`Generated` 时为 `None`）/ `via: Path \| Generated` | `resolve.matches` 直出；跨元素只经 `ResolveMatch` 的 `string` 字段（`via` 落 `string`） | 无 |


### 进程内结构（零持久化改动）

```text
resolve::ResolveReport   ── 契约拥有（`$defs` 生成 struct）：一次 load + 前缀比较 + 在盘判定（零解析 / 零扫代码 / 零 walk）
trace::*Report（四）     ── 契约拥有：一次 load + 邻接表（BTreeMap，按 FQN 排序）+ BFS；一函数四臂已拆成四个 op
relation::PairFacts      ── 契约拥有：声明（可空）+ 事实 + 两桶 + 命中点 + scannedFiles（`occurrences` 是镜像 `TraceOccurrence`）
scan::owner::OwnerMatch  ── crate 内面：{ fqn, matched: Option<path 条目>, via: Path | Generated }（跨元素只经 `ResolveMatch` 的 string 字段）
```

- **零新表 / 零新库字段 / 零新事件类型**：上表的结构都是「按需现算」的投影（与 `archi_search` 同纪律），四族新类型由契约拥有、形状在接口定义里可核对——代码里不留第二份。
- **确定性**：`trace_*` 的节点序 = BFS 层序 + 同层 FQN 序，边序 = `(from, to)` 序；`resolve` 的 `matches` 序 = 入参文件序，`elements` 序 = FQN 序，`region` 每类序 = FQN 序。
- **上限单点**：`resolve` 的六处上限与 `trace_expand` / `trace_subtree` 的两处上限各自是常量单点，超限置 `truncated` + 计数位，MUST NOT 落到 `cap_result`。

### 线面响应（agent 工具）

```jsonc
// archi_resolve（键恒在场；示例值取自本仓）
{ "model": { "elements": 54, "withPath": 48, "relations": 142 },
  "coverage": { "files": 2, "owned": 1, "unowned": 1, "excluded": 0, "elements": 1, "truncated": false },
  "matches": [ { "file": "…/archi_tool.rs", "element": "Backend.Infra.AgentRuntime",
                 "via": "path", "matched": "…/crates/infra/agent/",
                 "exists": true, "source": true, "excluded": null, "containsElements": 2 },
               { "file": "…/new/feature.ts", "element": null, "via": null, "matched": null,
                 "exists": true, "source": true, "excluded": null, "containsElements": 0 } ],
  "elements": [ … ], "assetFiles": { "model": [], "doc": [], "schema": [], "generated": [] },
  "gaps": { "unowned": [], "paths": [], "entries": [], "docs": [], "schemas": [], "generated": [] },
  "region": { "query": [], "equal": [], "inside": [], "partial": [], "containing": [], "truncated": false } }

// archi_trace（工具面：action 四值；`action` 由执行体插入，其余键直接来自对应臂的契约类型）
{ "action": "subtree",   // 执行体插入；下面四个键来自 SubtreeReport 原样序列化
  "element": "Backend.Core", "nodes": [ … ], "edges": { "internal": [], "incoming": [], "outgoing": [] },
  "counts": { "internal": 9, "incoming": 28, "outgoing": 0 }, "truncated": false }

// archi_check（零计数键；error 档恒全量）
{ "passed": false, "status": "warnings",
  "errors": [], "apiErrors": [], "warnings": [], "apiWarnings": [],
  "modelWarnings": [], "structuralErrors": [], "suppressed": [],
  "truncated": false,      // 两个 warn 槽是否被 24 KB 预算裁剪：true = 已按 kind 聚合为 {kind, count, message, hint}
  "artifacts": { "mismatched": [], "orphaned": [], "missing": [] } }

// archi_contract
{ "action": "bootstrap", "element": "…" } → { "schema": "<骨架>", "doc": "# <FQN>\n…" }
{ "action": "generate" }                    → { "written": [], "unchanged": [], "conflicts": [] }
```

- **持久化**：无。模型声明 / 报告 / 配置落盘面零改动（契约资产只在**本批的契约面迁移**里改一次：`Archi.schema.json` 与其生成物）；
- **`archi_preclose` 载荷**：`check_problems(&report, &artifacts, None)` + `changedAssets`（与 `archi_check` 同源同形，无范围过滤）。

## 路由 / API 设计 (Route / API Design)

**HTTP / IPC：不涉及。** 九条 IPC 命令（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_set_gate` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate` / `archi_relation`）的名字、签名与出参形状逐字不变 —— `archi_module` / `archi_drift` 是**命令名**，与 agent 工具名是两个独立字面量。`auth`：不适用（本机进程内 agent 工具面，无鉴权层）。

**领域面与工具面的关系（v3）**：`archi_trace` 的**工具面**是一个带 `action` 四值的工具；它在 `core/archi` 的**领域面**是四个 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`）——契约表达不了带判别键的 payload union（附 A.2 2.6），故拆在领域面、合在工具面。`archi_resolve` 与 `resolve` 是一对一。

**agent 工具面（8 名，名字 / 入参 / 出参 / 档位）**：

| 工具 | 入参 | 出参 | 档位 | 变化 |
|---|---|---|---|---|
| `archi_search` | `query` / `scope` | 元素薄条目 + 资产路径 | Read | 零改动 |
| `archi_resolve` | `files?` / `dirs?` / `elements?` / `includeFiles?`（至少一键） | `model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region` | Read | **新增** |
| `archi_detail` | `element`（必填；`file` / `files` / `dirs` 显式拒） | 元素 + 邻接 + 子元素 + `doc` / `api` + `resolvedEntry` / `fileHash` / `assets` / `reading` | Read | 改名 + 删薄概览 + 描述 ≤1500 B |
| `archi_trace` | `action`（四值）+ `element?` / `from?` / `to?` / `direction?` / `depth?` | 对应臂的报告（`action` 由执行体补；四个 `*Report` 是契约类型） | Read | **新增** |
| `archi_check` | `elements?` / `files?` | `passed` / `status` / 六条目槽 + `suppressed` / `artifacts` | Read | 改名 + 换响应形状 + 删 `scope` |
| `archi_contract` | `action`（`bootstrap` / `generate`）+ `element?`（仅 bootstrap） | 双草稿 / 写盘三分列 | **Write** | 改名 + 吸收 `bootstrap`、`remedy` 退役 |
| `archi_element` | 逐字段（不变） | 写结果（不变） | Write | 零改动（仅描述面去 `archi_scaffold` 指路） |
| `archi_relation` | `action` / `from` / `to` / …（不变） | 写结果（不变） | Write | 同上 |

**`(phase, role)` 矩阵（下发序即向量序）**：

| `(phase, role)` | 下发 | 名数 |
|---|---|---|
| `proposal` / executor | detail · search · resolve · check · element · relation | 6 |
| `dev-design` / executor | detail · search · resolve · trace · check · contract · element · relation | 8 |
| `dev-design` / evaluator | detail · search · resolve | 3 |
| `code-analyze` / executor | 同 dev-design / executor | 8 |
| `code-analyze` / evaluator | detail · search · resolve | 3 |
| `test-design` / executor | search · detail · resolve | 3 |
| `implement` / executor | detail · resolve · check | 3 |
| `code-review` / evaluator | detail · resolve | 2 |
| `acceptance` / evaluator | detail · resolve | 2 |
| archi 来源臂 | 全 8 名 | 8 |

两条不变量：**`detail ⇒ resolve`**（单向断言，不写成等价）；**`trace` 只出现在两处登记相位的 executor 与 archi 臂**（`code-review` / `acceptance` 零 `trace`）。写权对拍集不变：`{archi_element, archi_relation}` ⟺ `model_write_lock == None`（`archi_contract` 不参与）。计数不变：工具名 8、`registry()` 19、archi 臂 15、`dev-design/executor` 17。

## 依赖 (Dependencies)

### 运行时依赖

<!-- 零新增：`resolve` / `trace` 只用既有 `serde_json`、`BTreeMap` 邻接与既有 `archi` 内部单点；不引入图库、不引缓存。 -->

### 构建 / 测试依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `pnpm bindings:export`（`export-bindings` crate + `tsc -p tsconfig.zod.json`） | 重生成 `bindings.ts` / `bindings.zod.ts`（`ArchiDriftKind` 一值） | 既有脚本，零新增依赖 |
| `cargo nextest` / `cargo clippy`（既有工作流） | 编译期穷尽性（`drift_fix_scope` 新增 match 臂、8 名 match 臂） | 既有工具链 |

## 待决问题

| # | 事项 | 状态 / 处置 |
|---|---|---|
| Q-1 | **`ArchiDriftKind` 九值 vs AC-12「零 bindings 变更」**：`modelWarnings[]` 的 `kind` 是 `specta::Type` 出线类型，新增一类必然改 `bindings.ts` / `bindings.zod.ts` / 前端「八值」断言 / 基线 spec 的「八值 / 八行」表述 | **已裁决：接受随动**。AC-12 修订为「零 IPC 命令 / 零新 DTO 类型、bindings 仅此一值追加」；`Desktop.GeneratedBindings` 与 `Desktop` 的一个断言文件经裁决开放（见变更清单对应组）；`desktop-archi-drift` delta 加一条 MODIFIED 与 `proposal.md` AC-12 同批修订。**v5**：proposal 的两处修订已落地（AC-12 与 `### 禁止修改模块` 的 `Desktop` 行窄例外），本设计不再有「等待 proposal 改」的悬空项 |
| Q-2 | `drift_fix_scope` 新增一行的取值（`Path` vs `Schema`） | **定为 `Path`**（处置面是「补 `path` 让接口面进射程，或撤 `declared`」；`Schema` 保留给 `$defs` / op 与代码不一致一族）。若评审认为应归 `Schema`，改一处 match 臂即可，报告与判据面零连带 |
| Q-3 | `ArchiElementBrief` 实为**六**字段（含 `has_path`），基线 `desktop-archi-model` 表述为「五项」 | **本批零改动**（`archi_search` 的检索条目形状不动、`has_path` 保留）。属既有表述债，MUST NOT 借本批顺手删字段（会牵动 IPC DTO 与 bindings）；归后续清理 |
| Q-4 | `desktop-agent-execution` delta 的 Module Contract 列有「`sdk/policy.rs` 的 `READONLY_TOOLS` 名单换面」 | 代码中**不存在** `READONLY_TOOLS`——准入判据早已单点在挂载清单的 `tier` + `policy::allows` 四行映射。**按现状零改动**落地；该 delta 行在**阶段 0** 同批修订为「零改动」（不删行、不改表行数，见「规格增量修订」表第四行），使 delta 与实现不再互斥；MUST NOT 为对齐它新造常量清单 |
| Q-5 | `ResolveMatch.containsElements` 的语义：delta 正文写「该文件落在其 `path` 内」的元素个数，响应骨架示例两处写 `0` | **按正文实现**（覆盖该文件的元素数，含归属者与包住它的祖先，按元素去重）——`archi_tool.rs` 的实测值为 `2`（`AgentRuntime` + `Backend`）；示例的 `0` 视为占位值，AC-1 / AC-3 / AC-4 均不依赖该字段。落地后若需与示例对齐，改骨架示例而非改语义 |
| Q-6 | `archi_preclose` 载荷要不要 `artifacts` | **要**（与 `archi_check` 同一 `check_problems` 单点，避免「同源」变成同源不同形）；代价是收口自检多一次 `artifact_check`（纯读零写盘，仅在 T1 / T2 成立时发生），其 `Err` 与 `drift::check` 的 `Err` 同走 `archi_preclose_skipped`（fail-open 三面不变） |
| Q-7 | `composite` + `api = declared` 是否应从 warn 抬为 `error` | **不在本批**（proposal R7 / §十五 待决 A）：本批只做纯事实的 `apiWithoutPath`（warn，不进 `passed`）；抬档属独立设计决定 |
| Q-8 | legacy Step 2（删 legacy 分支与 `### 实现文件` 表述）与 `ref_missing` 超根盲区 | **不在本批**（proposal 十二 / §十五 待决 E、B）；本批只做 Step 1（模式判定改 `coverage` 事实） |
| Q-9 | **`Backend.Shell` 的两处 `archi_generate` doc 注释**（`packages/desktop/src-tauri/src/commands/archi/mod.rs:20`、`:60`：「agent 工具 `archi_generate` 经本模块的 `ArchiArtifactWriter`…」）随改名变成旧面，但 `Backend.Shell` 是 proposal 的**禁止修改模块**（理由：IPC 命令面零变化），注释不在禁令理由的射程内 | **待裁**（推荐放开两行注释换名 `archi_contract`：零 IPC 影响、零签名变化）。裁决前本批按禁令零改动，`tasks.md` 的旧名终检据此把范围写成「`crates/**` + 8 份 md + 知识文本 + 工具面」；若采纳放开，则两处注释进本清单并把终检范围扩到 `src/**` |
| Q-10 | **`crates/core/agent/src/runner_test.rs:613` 的 `"archi_module"` 字面量**（`tools: Some(vec!["read", "archi_module"])`） | **不改**：`Backend.Core.Agent` 不属 proposal 涉及模块，该字面量是注入面夹具的任意名字（被测语义是「名字清单原样透传」，零工具依赖）；改它会把本批推进一个无关模块，MUST NOT 为对齐旧名而扩范围。已登记于「豁免登记」表第一行，`tasks.md` 终检行按该口径豁免 |
| Q-11 | **既有 19 份 `.schema.json` 的 `$comment` 仍含「用 `archi_api` 的 `check` 自查」**，而本批把 `SCHEMA_WRITER_NOTICE` 换成新句 | **有意留存的差异**（R11：契约资产零改动）。既有文件归后续 change 重写时收敛；本批 MUST NOT 为对齐去改 `.dev-team/architecture/models/**`，MUST NOT 把这 19 份读成漏项。**v3 收敛**：本句此后只覆盖**其余 18 份**——`Backend/Core/Archi.schema.json` 按 C14 同批改写（Q-17 裁决的契约面迁移），不是「为对齐去改」 |
| Q-12 | **`crates/core/foundation/src/layout/mod_test.rs:1595` 的 `!source.contains("archi_api")`（负向断言）** 落在 AC-9 的 `crates/**` 零命中面内，而 `Backend.Core.Foundation` 不属本批涉及模块 | **该行不改，按豁免登记（行级，非文件级）**：断言对象是 `foundation/src/layout/mod.rs` 的退役 `api` 段族（`API_DIR_NAME` / `archi_api_dir` / `archi_api_rel_dir`）零残留，`"archi_api"` 只作「不得出现」的针——删掉工具后断言恒真、与本批同向，改它等于删守卫。**同文件的另一处守卫（`:1863` 起 `archi_contract` 全包 symbol 扫描）与改名后的工具名相撞，必须收窄 ⇒ 该文件整体按 `Backend.Core.Foundation` 分组进变更清单**（见该组「修改文件」），豁免只钉 `:1595` 这一行；同文件的 `archi_api_dir` / `archi_api_rel_dir` 是符号名，本不在 AC-9 的命中形态内 |
| Q-13 | **`Backend.Core.Archi` 的新增导出面与在盘接口定义零交集**：改写接口定义还是明写「无可用契约」？ | **已由 Q-17 改判（v3）**：原「明写无可用契约、零字节改契约」的结论**作废**——T14 的降级只在「协议为空 / 缺失」时给，而本元素协议非空，故该出路不成立。现行结论是 **P2 全量版：契约拥有响应类型**（8 op / 36 `$defs`，接口定义与生成物同批改；见 C14 与「契约资产与规格增量」）。四条能力边界仍然存在，但处置从「不进契约」改成「按可表达形态落地」：路径位 → `&str`、生命周期 → owned 请求类型、payload union → 拆四个 op、接收器位 → 五个 crate 内成员 |
| Q-14 | **`Backend.Core.Workflow` 入口同级无测试文件**：`src/lib.rs` 同级只有 `state_test.rs`（属 `state.rs`），测试相位只能落到子模块 `write/phase_table_test.rs`（回溯 T13 根因） | **已裁决：登记 `crates/core/workflow/src/lib_test.rs`（新）为入口同级测试面**，并在 `src/lib.rs` 尾部加 `#[cfg(test)] mod lib_test;` 挂载行（与既有 `state_test` 同形）——**空壳（仅模块 doc、零用例）与挂载行由本批实现相位落地，用例归独立测试相位**（与 `resolve_test.rs` / `trace_test.rs` 同口径）；`phase_table_test.rs` 的矩阵对拍行保留（它测的是 8 份 md 与相位表的对拍，不是入口级读数）。`lib.rs` 的 `pub mod` 五项与出口面逐字不动（零产品代码面） |
| Q-15 | **`crates/infra/archi/src/lib_test.rs` 落在 proposal 的禁止修改模块内**（`Backend.Infra.ArchiRuntime`，禁令理由：生成物写盘单点与报告落盘零变化），而它的 `零漂移判据新增` 断言 `ArchiDriftKind::ALL.len() == 8` 被 Q-1 的九值裁决打破 | **已裁决：按窄例外纳入本批**（形态同 Q-1 对 `Desktop` 的 `ipc.test.ts`）。理由三条：① 禁令理由指向**产品面的写盘端口与报告落盘**，测试断言不在其射程内（该模块产品面本批零字节改动）；② 断言必然红灯，不纳入就无法过编译与门禁——「不改」不是可选项；③ 改动面恰一行（长度断言 + 一句失败文案），`FixScope::ALL` 九值与「`types` 不进任何漂移判据」的判据逐字不动。proposal 的该行**已补窄例外一行**（v5 落地，陈述仍为真），例外登记在「禁止修改文件」的窄例外表与 `Backend.Infra.ArchiRuntime` 分组；MUST NOT 以本例外为由改动该模块的其余文件 |
| Q-16 | **六处实现现状与设计不一致**（`resolve` 的 `elements` 超限 `Err`、`check_problems` 的 `artifacts: Option<&ArchiApiCheck>`、`preclose` 的 `artifact_check(...).ok()`、`FrontierNode` 线格式键 `inDegree`、`apiWithoutPath` 的 `message` 缺 `kind`、warn 档聚合条目缺 `message` 且响应缺 `truncated`） | **一律改实现，MUST NOT 放宽设计**（C1 / C6 的 `message` 三要素 / C9 / C11 / 类型定义四处口径不变）：① `elements` 超限按 C1 **截断**（`ResolveCoverage.truncated`），与 `files` / `dirs` / 邻居 / `region` 同类；同批改 `mount.rs` 里 `archi_resolve_definition` 的 `elements` 参数描述（「超限即 Err 点名上限」→「超限即截断」）；② `check_problems` 的 `artifacts` **非 `Option`**（C9 签名），投影层不得吞成空三列；③ `preclose` 删 `artifact_check(...).ok()`——`drift::check` 与 `artifact_check` 任一 `Err` 同走 `archi_preclose_skipped`（C11 的 fail-open 三面不变）；④ `FrontierNode` 的线上键名恒为 `in`（`#[serde(rename = "in")]`）；⑤ `apiWithoutPath` 的 `message` 缺 delta 要求的 `kind` 要素（现文只点名 FQN），按三要素补齐，两金样的 `message` 文本同批随动（同一文件、不新增行）；⑥ `sdk/archi_drift_view.rs` 的 `budgeted`（`:149` 起，两处 `json!` 聚合块 `:165-183`）的 warn 档聚合条目仍为 `{kind, count, hint}`、响应体无 `truncated` 键 ⇒ 按 C9 槽位补成 `{kind, count, message, hint}`（`message` = 该类问题的成因与处置方向，`hint` 仍是指路句）并置 `truncated`（预算内 `false` / 被裁剪 `true`）+ 分槽计数（D3 的三处登记面改正之一，见 `tasks.md` 阶段 6）。同一批还须补两条**未落地的 sidecar 随动**：`core/archi/src/scan/owner_test.rs`（`owner_match` 的 `via` / `matched` 断言位）与 `sdk/protect/mod_test.rs`（八名表换面）——`tasks.md` 阶段 5 的对应行重新拆出。另注：`test-design.md` 有两栏须随本设计改回——「`elements` 超 100 ⇒ `Err`」（对上述偏离的追认，改回 C1 的截断口径）与「语料零 declared ⇒ 零 `apiWithoutPath` 产出 / `expected/*.json` 逐字节不变」（同一假前提，改回**五份金样各一条**，见 v4 ②；两处均属测试相位复核面，本相位不改 `test-design.md`） |
| Q-17 | **桌面端已在 master 侧更新契约词汇**（`$ref` → `Named`、class 模型 + `mutates`、`$defs` 内部定义放宽），本设计 Q-13 的四条判据里有两条已与代码事实不符 | **已裁决：走 P2 全量版（契约拥有响应类型）**。理由：① T14 的机械判据要求「`design.md` 的新增 / 修改条目能在协议里找到 op / 具名类型」，而 `Archi` 的协议非空（降级出路不成立）；② `1ea40ce6ce1f` 之后签名位 `$ref` 已能落 `Named`（判据②失效），`$defs` 内部定义已合法（判据③变形但结论不变），故「签名位引具名类型」不再是障碍；③ 手写侧必须同批退场（`E0255`），本批即那「独立一轮」。选 P2 而非 P1 的代价是：接口定义与生成物各一份 diff、`Archi.md` 的「契约面」段重写、五个成员降 `pub(crate)`、`ArchiDriftKind` 同批迁移 |
| Q-18 | **附 B 的五条结构性硬边界**（门禁无自证力 / 载荷贴 50 KB 硬顶 / `Path` 类型身份 / `apiWithoutPath` 恒 warn / AC-12 原文不可达） | **不属待裁，属必须接受**：无论怎么改设计实现都消不掉，只能改**措辞与验收口径**（见 `tasks.md` 阶段 -0.5）。B.5 已由 Q-1 闭环；B.1–B.4 的约束 MUST 在文档里显式声明，MUST NOT 留「未来可解决」的口子。**v3 之后 B.3 的形态变了**：`Path` 类型身份仍不可伪造，但本批选了它的第一条出路（改签名为 `&str`），故不再是「不进契约」的理由 |
| Q-19 | **契约先行的中间态**：`lib.i.rs` 一落地就与手写同名类型撞 `E0255`，且 `apiMissing`（error 档）点名尚不存在的六个 op 与六个类型 | **接受，且这是设计的一部分**：契约是真相，实现同批追上（`tasks.md` 阶段 7）。MUST NOT 用「删契约条目 / 放宽判据 / 把元素改成 `api = none` / 手改生成物」四条任一路径消红；implement 相位的成功判据是「`archi_check` 的 `Backend.Core.Archi` 零 `apiMissing` / 零 `apiSignatureMismatch` / 零 `apiUnexpected`」 |
| Q-20 | **`ArchiDriftKind` 的绑定文本稳定性**：类型从手写枚举迁成生成枚举，变体 doc 是 `bindings.ts` 的 JSDoc 源 | **已处置**：契约的 `oneOf[].description` 逐字照抄旧手写 doc（无句号、含 `P3` / `I5` / `I6` 三处括注）⇒ **九条变体 JSDoc 逐字不变**；类型自身的 JSDoc 由契约描述重生成（内容等价、换行不同，跨类型零影响）。`bindings:export` 后必须人工核对：union / zod literal 各只多 `apiWithoutPath`，除该枚举外零类型 diff |
| Q-21 | **`.dev-team/**` 契约资产的归属**：`Backend.Core.Archi` 的接口定义与模块文档由元素身份派生（`api.{contractPath, schemaPath}`），但落点不在其 `path` 覆盖内；全模型无任何元素覆盖 `.dev-team/**`（`archi_module` 覆盖读数与 `archi_drift` 归属读数同源，`archi_drift` 的 `scan.excluded` / `unmatchedFiles` 亦不含该目录） | **定为 `### 无归属`**：覆盖外的文件 MUST NOT 挂进模块分组（D10 的归属判据）。三份产物按落点分治——`lib.i.rs` 落入口同级、在覆盖内 ⇒ 留模块分组；`Archi.schema.json` / `Archi.md` 在覆盖外 ⇒ `无归属`，逐条写原因。MUST NOT 为「让三份资产在一组」而扩元素 `path`（拓扑变更，属独立 change，见「MUST NOT 改拓扑」） |

---

## 附 A · 桌面端协议已更新（Q-17 复核，**已裁决走 P2 全量版**）

> **本附由「流程外」的同步工作写入；裁决已在 v3 落定（P2 全量版），A.2 的「仍阻塞」表仍是本批唯一的现状事实源。** A.3 的判据②已失效、③④改写，四条里只有 ①（路径位）仍作为「助手收 `&str`」的理由。
> 写入时间点：change 分支与 master 同步到 `0b9f34562959`（`0.7.67`）之后。

### A.0 同步事实（可复核）

| 项 | 内容 |
|---|---|
| 合并基线 | `e99651a27610`（`0.7.54`）→ **`0b9f34562959`（`0.7.67`）**，13 个提交，快进合并 |
| 本分支独有提交 | **零**（本批全部工作是工作区改动，未提交） |
| 冲突处置 | `package.json`（版本取 `0.7.68`）/ `relation.rs`（master 的契约投影 + 本批 `pair_facts` 形态合并）/ `mount.rs`·`archi_tool.rs`（取本批：删 `archi_api` 面）/ `archi_tool_test.rs`（取本批整版，master 对该文件的改动全在已删的 `archi_api` 用例内）/ `archi_knowledge_test.rs`（取 master 的结构 + 体量锚重冻） |
| 机械随动 | `cargo fmt` 重排；金样经 `DESKTOP_GOLDEN_REWRITE=1` 重写 4 例（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map`，差量只有 `apiWithoutPath` 一条）；`bindings:export` 重生成（`ArchiDriftKind` 九值） |
| 验证 | `cargo check --workspace --all-targets` 零错；`cargo clippy --workspace --all-targets` 零告警；`cargo fmt --check` 干净；`cargo test --workspace` **41 组全绿**；`pnpm run client:check`（`vp check --fix` + `knip`）通过；`pnpm run client:test` **4190 例全绿** |
| 被丢弃的一处本地改动 | `tests/corpus/drift/expected/api-mismatch.full.json` 已被 master **改名**为 `api-class-missing.full.json`；该项的 `apiWithoutPath` 增量由金样重写在新文件上重新落地，原 diff 不再单独存在 |

### A.1 桌面端在这 13 个提交里做了什么（与本文相关的部分）

| 提交 | 与契约词汇相关的结果 |
|---|---|
| `2b427c3094b2` · `58bcf458fe2c` · `9b914968cf93`（0.7.58 / 0.7.61 / 0.7.62） | **class 模型重写**：`x-class` 由 `pub trait`（字段访问器）改为 **`pub struct`（`pub(crate)` 字段）+ `pub trait <C>Protocol`（构造 / 静态 / 方法）+ 手写 `impl`**；`properties` 由「必须导出」改为「**唯一导出面，`$defs` 未导出即内部定义**」；新增 `api/naming.rs`（`<C>Protocol` / `<C>Constructor` / `<F>` 伴生名映射） |
| `d6fbb088922e`（0.7.60） | **`x-function.mutates`**：class 实例方法的接收器（`true ⇒ &mut self`，缺省 / `false ⇒ &self`），落点封闭、值 MUST boolean |
| `3bc5f9b31c6c`（0.7.63） | 跨元素 `$ref` 由「**直接子元素**」放宽为「**同 crate 且非引用方祖先**」（兄弟 / 更深 / 旁支均可）；新增 `apiRelationMismatch` 判据（`ArchiApiFindingKind` 十一值） |
| `1ea40ce6ce1f` | **`schema_type` 的 `$ref` 分支由 `ApiType::Unknown(<名>)` 改为 `ApiType::Named(<名>)`**——契约签名位的具名类型与代码侧归一后**相等** |
| `0e8d291b00f5` · `1976958f2193` · `0b9f34562959`（0.7.64 / 0.7.65 / 0.7.67） | TS 侧 `import type` 由入口到入口派生；TS 导出面加 `face`（value / type / both）轴、class 成员抽取；schema 名与源标识符对齐（`field_ident` 一族） |
| `aa0d0f5bda29`（0.7.59） | 协议计划收口 + 判定语料整体重写（`api-mismatch` → `api-class-missing` 等 4 例新增 / 改名） |

对应规格章节：`desktop-archi-api` 的「`x-class` / `x-function` 映射表」「接收者变异标记（`x-function.mutates`）」「唯一导出面」「引用与命名规则」「透传六条结构规则」「条目层与值位的键集封闭」。

### A.2 八条语义缺口的最新状态（对着 `0b9f34562959` 的代码复核）

| # | 语义 | 状态 | 依据 |
|---|---|---|---|
| 2.2 | 签名位指不到具名类型 | **已关闭** | `api/extract/mod.rs::schema_type` 的 `$ref` → `ApiType::Named`，与代码侧 `convert_type` 的 `Named` 逐字相等；master 自带断言 `schema_type的ref与unknown分派` 直接钉住该行为 |
| 2.3 | `$defs` 只能定义、不能「仅登记手写类型」 | **部分关闭** | 闸 ⑥ 放宽：`$defs` 键**不必**在 `properties` 导出（内部定义合法）；但 `$defs` 条目**仍会被生成**（`struct_block` / `class_block`），故「手写类型 + 同名 `$defs` 登记」仍会撞车——现形态是「类型由契约拥有、实现侧只写 `impl`」 |
| 2.4 | 接收器位 | **部分关闭** | class 实例方法有 `&self` / `&mut self`（`mutates`）；**无 by-value `self`**；非 class 类型上的方法仍无落点 |
| 2.1 | 值位没有「路径」这个标量 | **仍阻塞** | `convert_type` 无 `Path` 特例（`&Path` → `Named("Path")`）；契约侧写 `{"type":"string"}` 落 `Str`，写 `$ref` 又要求 `Path` 是**可生成的类型**（生成 `pub struct Path` 与 `std::path::Path` 不同型）⇒ 见证行 E0308 |
| 2.2′ | 入参位的引用（`&T`） | **仍阻塞** | 归一后引用性被丢弃（`&OwnerIndex` → `Named("OwnerIndex")`），而见证行 `const _: fn(OwnerIndex) -> … = super::f;` 要求**按值**；只有 `&str`（→`Str`）与 `&[T]`（→`List`）两形态例外 |
| 2.5 | 借用字符串返回 | **仍阻塞**（本批无实例） | `Position::Return` → `OwnedString`（`String`），代码侧 `&'static str` 落 `Str` |
| 2.6 | 带判别键的 payload union | **仍阻塞** | `facets` 对 `Shape::PayloadUnion` 令 `wire = false` ⇒ 生成物不 derive `Serialize` / `specta::Type`，无 `#[serde(tag)]` 落点 |
| 2.7 | 生命周期 / 泛型参数 | **仍阻塞** | `ENTRY_STRUCTURAL_KEYS` 无泛型 / 生命周期位；字段位 `array` 恒渲染 `Vec<T>`，`&'a [T]` 无从表达 |
| 2.8 | 整数宽度 | **仍阻塞** | `integer_type` 只认 `u32` / `u64` / `i32` 三个完整值域，其余 `i64`；`usize` / `u8` / `u16` 无表达 |

### A.3 对本设计「四条判据」的影响（`契约资产与规格增量` 与 Q-13 引用处）

| 原判据 | 现状 | 处置提示 |
|---|---|---|
| ① 路径入参无契约位置 | **成立** | 本批处置：助手一律收 `&str`（B.3 的第一条出路）；MUST NOT 再作为「不进契约」的理由 |
| ② 签名位具名类型落不出短形（`?<名>` vs 裸名） | **已失效** | 该条 MUST NOT 再被引用；本批正因它失效才能把 12 个签名位类型写进 `properties` |
| ③ `$defs` 与手写类型互斥（`E0255`） | **变形但成立** | master 的 `usage_lines` 模板要求入口显式 `pub use api_gen::{…}`（点名），此时手写同名定义即 `E0255`；即便用 glob，生成物也会在 `api_gen` 内**遮蔽**手写定义，见证行因**类型身份不同**落 `E0308`——结论（不能并存）不变，错误码分两档 |
| ④ 接收器位不在契约内 | **部分失效** | class 实例方法已有 `&self` / `&mut self`；对 `owner_match(&self, …)` 与 `ElementKind::requires_path(self)` 仍成立（前者可改写成 class、后者无 by-value `self` 位） |

### A.4 变更侧可选路径（**已裁决 P2 全量版**；P1 / P3 / P4 被否决，理由留痕）

| 路径 | 需要动什么 | 代价 |
|---|---|---|
| **P1 · 维持留白**（**否决**：T14 的降级只在协议为空 / 缺失时给，本元素协议非空） | 只改 Q-13 的判据表述 | 零代码面；但「新增 6 op + 36 类型零契约条目」的事实仍在，且 evaluator 的 T14 会一直 fail |
| **P2 · 实现配合契约（全量版）** —— **本批采纳**：`root: &Path` → `&str`；`resolve` / `trace` 的入参改 owned 请求类型（去生命周期）；计数位接受生成侧 `i64`；响应类型与 `ArchiDriftKind` 迁 `$defs` 由生成器产出；一函数四臂拆成四个 op；契约表达不了的五个成员降 `pub(crate)` | 同左：改签名 + 去生命周期 + 计数改 `i64` + 响应类型迁 `$defs`（手写只填值） | 与 proposal「agent-only 投影，不加 `specta::Type`、不进 schema」直接冲突 ⇒ **proposal `### 涉及模块` 的 `api` 列同批修订**；36 类型一次性迁移、生成物多一份 diff；换来 T14 机械通过 + 契约成为唯一真值 |
| **P3 · 只进两个「纯值」入口**（**否决**：契约面出现「6 个里 1 个有」的不对称，`Archi.md` 得为此写一条例外说明） | `edge_facts` 可进；`resolve` / `trace_*` 受 2.7 / 2.6 阻；`owner_match` / `requires_path` 受 2.4 阻 | 不对称的契约面比全量迁移更难读，且 T14 仍会因缺失条目 fail |
| **P4 · 扩词汇**（原 Q-13 的「后续 change 前置」） | 路径位 / `x-handwritten` / `x-function.receiver`（by-value `self` / `&T`）/ `x-tag` / 宽度标记 / 生命周期位 | 独立 change，本批零改动 |

**计数修正（历史留痕）**：早前正文与 Q-13 写的「27 / 34 个具名类型」是**迁移前的候选面**；P2 全量版落地后的实际 `$defs` 是 **36**（坐标 17 + 拓扑 16 + 边事实 2 + 词表 1），其中 12 个在 `properties` 导出（5 对请求 / 报告 + `PairFacts` + `ArchiDriftKind`），24 个是内部定义。当时的候选面估算为 34（`resolve.rs` 16 + `trace.rs` 14 + `relation.rs` 2 + `scan/owner.rs` 2）——差额来自「四臂拆四 op 后新增 2 个请求类型 + 1 个镜像 + `OwnerMatch` / `OwnerVia` 降为 crate 内面」。

### A.5 裁决结论与落地前提

1. **裁决 Q-17（已落定：P2 全量版）**：选 P1 / P2 / P3 / P4 里的哪条；本批取 P2 并把 Q-13 判据②删去、③④按 C14 改写。若改选 P1 则同批改 Q-13 与「契约资产与规格增量」的判据表述（删判据②、改写③④、27→34）。
2. **重核两处被 master 改动推翻的设计前提**：`api::findings` 的签名现为 `findings(root, elements, relations, facts)`（多一个 `relations`）；`ArchiApiFindingKind` 现有 **11** 值（新增 `apiRelationMismatch`，`check_problems` 按 `tier` 分槽故无需改映射）。
3. **重跑 `DESKTOP_GOLDEN_REWRITE=1` 之外的金样自查**：master 新增 4 例判定语料（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map`），本批的 `apiWithoutPath` 已随金样重写落在其上，`test-design.md` 的「语料零 declared ⇒ 零产出」表述需按同一口径复核。

### A.6 桌面端自身尚未收敛的一处（v3：本批同批改掉）

`.dev-team/architecture/models/Backend/Core/Archi.md:189-190` 的「契约面」段仍写「**签名位也指不到具名类型（`$ref` 在操作签名里落不出具名短形）**」——该句在 `1ea40ce6ce1f` 之后**已为假**（`schema_type` 现已归 `Named`）。master 的 13 个提交**零改 `.dev-team/**`**，故这是桌面端文档与实现的既有不一致，不是本批引入的。

处置（v3）：**本批同批改掉**——`Archi.md` 的 `## 契约面` 段整段重写，删掉这条已为假的句子，并把「只有纯标量操作进契约面」换成「响应类型由契约拥有 + 四条能力边界」。这是 P2 全量版的必然连带（该段的每一句都在描述「为什么进不了契约」），MUST NOT 留着让文档与实现各说一套。

---

## 附 B · 结构性硬边界（**设计 + 实现都改不掉**，只能接受并声明）

> 本节只收「无论怎么改设计、怎么改实现，都无法消除」的事实，全部带实测数字。
> 其余可闭环项（规格修订、sidecar 空壳、Q-16 六偏离、判据表述）**不在本节**——它们改设计与实现即可，已登记在 Q-17 / 阶段 -1 / 阶段 6。

### B.0 先钉死一个前提：本仓架构门禁当前是**绿的**（不阻塞本批）

对 `0b9f34562959` + 本工作树实测（`archi::drift::check` 直调，一次全仓判定）：

```text
passed = true · status = Warnings · errors = 0 · warnings = 114 · suppressed = 1
structuralErrors = 0
apiFindings（114 条，**全部 warn 档**）：apiEntryMissing 29 / docMissing 29 / schemaMissing 27 / apiUndeclared 9 / 其余
modelWarnings：apiWithoutPath 6
元素 gate：54/54 全 `off`
流程会话权限档：`AgentPermissionMode::BypassPermissions`（`walker.rs:3681`）⇒ Write 工具不被准入层拒
```

⇒ `initialize` 相位的 `ArchiCheck` 是 `on_fail = Terminal` 的基线绿门，**它不会因 warn 档新条目转红**（本批在 `modelWarnings[]` 只增 `apiWithoutPath` 六条，恒 warn、不进 `passed`）。

**v3 之后唯一新增的 error 档风险正是本批自己引入的**：P2 全量版把 6 个 op 与 36 个 `$defs` 写进 `Backend.Core.Archi` 的接口定义（Q-17），而代码侧尚未迁到生成类型 ⇒ 阶段 7 之前 `apiMissing`（点名 `edge_facts` / 四个 `trace_*`）与 `E0255` **是红的**，这是「契约先行」的设计中间态（Q-19），由阶段 7 同批追上；MUST NOT 用删契约 / 放宽判据 / `api = none` 消红。除此之外本批零 error 档新增（判据面零改动、拓扑零改动）。

### B.1 硬边界 ①：本仓没有架构门禁，「用门禁自证未偏离架构」结构性不可得

- **事实**：54/54 元素 `gate = "off"`；`passed()` 三合取里只有 `api_findings` 的 **error 档**参与，而漂移条目的档位由目标元素 gate 派生 ⇒ gate=off 使漂移条目**恒 warn**、恒不进 `passed`。
- **为什么改不掉**：提档要改 `graph/model/*.toml` 的 54 行 gate，属**拓扑/ratchet 决策**，被 proposal ⑤「不动模型拓扑」与 R11 双重禁止；且即使本批提档，也是"改判据面档位"，与「本批不动判据面」（proposal ③）冲突。
- **对本设计的约束**：`archi_check` 在本仓能证明的只有「**没有 error 档问题**」，不能证明「未偏离架构」。凡是把 `passed = true` 当"架构未偏离"证据的措辞，MUST 降级为「门禁不阻塞」。
- **可闭环部分**：设计里的措辞（可改）；**不可闭环部分**：门禁的证明力（本批拿不到）。

### B.2 硬边界 ②：判据载荷已贴到物理上限，AC-5 的「逐条给 message」在本仓不可达

- **事实（实测字节）**：本仓一次全仓判定 → `apiFindings` JSON = **42,804 B**、`modelWarnings` = 3,127 B、`errors` = 2 B，合计 **45,933 B ≈ 45.9 KB**（全 warn 档）。
- 设计常数 `CHECK_BUDGET_BYTES = 24 * 1024`（已在落地代码 `archi_drift_view.rs:19`）：**首次在本仓跑就会截掉约一半条目**。
- 抬预算也抬不动多少：`cap_result` 的硬顶是 `MAX_RESULT_BYTES = 50_000`（`tools.rs:30`），且它按字节截断并追加提示 ⇒ **一旦触发，`archi_check` 的 JSON 就不再可解析**。24 KB → 48 KB 只剩约 2 KB 余量。
- **为什么改不掉**：45.9 KB 是仓库现状（元素数 × 判据种类 × message 长度），不是本批造成的；提高判据数量或元素数量只会更接近 50 KB。**24 KB 内给全 114 条 message 在数学上不可能**。
- **对本设计的约束**：AC-5「六类条目逐条含 `message`」只能读成「**预算内**逐条含 `message`，超出以 `truncated` + 分槽计数留痕」。要么改这条验收措辞，要么把输出改成分页——后者与「一次给全」的 AC-1/AC-4 冲突，属独立决策。
- **可闭环部分**：截断策略（分页 / 按 kind 分组 / error 全量 + warn 摘要）与预算常数；**不可闭环部分**：在本仓「一次给全且逐条带原因」这件事本身。

### B.3 硬边界 ③：`std::path::Path` 的类型身份不可伪造（v3：本批选了「改签名」这条出路）

- **事实**：`convert_type` 对 `&Path` 归一为 `Named("Path")`；契约侧 `{"type":"string"}` 归一为 `Str`，`$ref` 归一为 `Named(<名>)` 但只能在**同时存在**同名 `$defs`（会被生成成 `pub struct Path`）与手写 `std::path::Path` 时择一 ⇒ 两者**永远不同型**，见证行必 E0308。
- **为什么改不掉**：这是 Rust 的类型身份规则，不是契约词汇的疏漏。任何 `design + impl` 组合只能二选一：**改签名为 `&str`**（丢路径自证）或**不进契约**（当前 Q-13 的选择）。
- **对本设计的约束**：「保留 `resolve` / `trace` / `pair_facts` 真实签名 **且** 进契约」是死路，MUST NOT 在续流程时被重新提出为"可以实现配合"的选项。

### B.4 硬边界 ④：`apiWithoutPath` 必须恒 warn——提档会让**所有后续变更**停摆

- **事实**：本仓 `composite` 恰 **6** 个（`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`），**全部无 `path`**，且 `ApiStatus` 缺省即 `declared` ⇒ 新条目 `apiWithoutPath` 在**每一次**全仓判定里恒产出 6 条。
- **为什么改不掉**：若按 Q-7 设想的"抬 error 档"落地，则 `passed = false` 恒定 ⇒ `initialize` 相位的 `ArchiCheck`（`on_fail = Terminal`）会在**每一个**变更开相时失败、流程无法启动。这不是本批的选择题，而是全仓 6 个 composite 的既成事实。
- **对本设计的约束**：Q-7「是否抬 error」的答案**必须**是"不抬"（本批与后续都不行，除非先给 6 个 composite 补 `path` 或改 `api = none`，属拓扑变更）。设计里 MUST NOT 出现"未来可考虑抬档"一类留白。

### B.5 硬边界 ⑤（已解的实例）：AC-12 原文在因果上不可达

- **事实**：新增 `ArchiDriftKind` 一值 → 该枚举派生 `specta::Type` → `bindings.ts` / `bindings.zod.ts` **必变**。AC-12 原文「零 `bindings` 变更」无论怎么设计实现都不可能成立。
- **处置**：已由 Q-1 把**目标本身**收缩为「零 IPC 命令 / 零新 DTO 类型，`bindings` 仅此一值追加」。这是本变更里**唯一**「目标措辞必须让步」的实例，且已闭环。
