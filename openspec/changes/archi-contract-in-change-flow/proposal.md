# 提案: archi-contract-in-change-flow

> **变更**: archi-contract-in-change-flow（即 explore 里的「变更流程接入架构契约面」；方案本体 = explore §3–§8 的六条定案 + 本篇四处偏离）
> **日期**: 2026-11-30
> **状态**: draft
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是基线事实、§3–§8 是六条定案、§10–§11 是闭合记录与验证）
> **性质**: **契约优先的流程接线一次交付**——契约在起草相位定稿、实现相位只对着契约写代码。六条定案全部落在**桌面端进程内 / 编译期装配面**（Class B），本轮**零新增元素、零新增导出、零 `.schema.json` 改动**。
> **不含**: `orphaned` 面（无元素认领 / 文件名与叶段不符的 schema 既不校验也不生成）——用户已记录为遗留，单开变更；`x-unexpressible` 一类契约标注位（架构越界不是协议缺陷）；acceptance 相位的契约巡检（它只做 `proposal.md` 的产品级验收）。

---

## 问题

### 一 · 契约写不到代码前面：生成面卡在「入口在盘」

现状「契约优先」在最关键的一步上是断的：生成物渲染要求**声明的入口文件已在盘**（`api/paths.rs` 的 `NotOnDisk` 判据），而新模块在起草相位**必然还没有任何源文件** ⇒ 新模块的 `.i.rs` / `.i.ts` 永远生成不出来，契约无法先于代码落地。

这条判据与它自己的规格并不对称：同一条解析链上，`path` 指不到盘只报 `warn`（规格明写「先行声明可忽略」），`entry` 指不到盘却**判无效**。而该状态在当前规格下**几乎不可达**——「已有入口且在盘」走约定默认，命中即 `Resolved`；只有「显式声明了 `entry` 而文件不在盘」才落到 `NotOnDisk`，而显式 `entry` 的正当用法又被写成穷举的两类（都不是新模块）。⇒ 一条为「先声明、后落地」准备的通道，被「正当用法只有两类」挡在门外。

### 二 · 起草相位没有确定性生成步

「契约冻结后生成物恒新鲜」这条不变量挂在一个**无守卫的假设**上：起草相位确实调了 `archi_generate`。实际 `artifact_check` 的三个调用点全是按需（agent 工具 / 前端 IPC / `remedy` 内部判定）——**没有相位步、没有 `before_done`、没有 check 链**。漏调 ⇒ implement 期生成物陈旧，而 implement 因相位锁无权生成 ⇒ 流程停在等用户。契约优先（定案 A）之后缺口更尖：生成物对新模块也可能存在，陈旧面变大。

### 三 · 实现相位没有「继承生成物类型」的纪律

`implementation-generator.md` 现在只有「不改契约、生成物过期按 `remedy` 交用户」。缺的是另一句：**先整读已生成的 `.i.*`，类型以它为准、不重复声明同名类型**（重复声明必 `E0428`），`impl` 写在本模块手写文件。相位锁两把（模型目录 + 契约资产）已就位，implement 改不了契约——缺的只是知识，不是闸。

### 四 · 下游三个相位各缺一条判据

| 相位 | 缺什么 | 后果 |
|---|---|---|
| test-design | 只「核对」契约与 `design.md` 的一致性，不**从契约派生**用例；章节三级标题左侧只许源文件 | 契约成了被核对的对象，而不是测试设计的输入 |
| test-execution | 覆盖率不达标与测试失败同落 `Conclusion::Fail` ⇒ 直接升格交决策，而决策 prompt 里**没有归因框架**；决策 agent 也不知道 change 目录在哪 | 「补几个测试」成为默认反应，三类根因（用例遗漏 / 文档落后代码 / 模块间依赖与接口设计不合理）根本不在选项里 |
| code-review | Check List 是 C1–C10，零契约条目；注入矩阵只有 `archi_module` | 名字存在性由 `apiMissing`（`error` 档）判、行为由测试判，**语义一致性**无人看 |

### 五 · 一句话结论

**这不是「再加几条 prompt 纪律」，而是把契约面接进流程的五个接口**：生成面（A）、确定性生成步（B）、类型继承（C）、测试派生与覆盖率归因（D-1 / D-2）、一致性判据（E）。全部落点在既有边界内——A 是补一处规格内部不一致，B 只加一个确定性步，C / D / E 是知识面与判据面的增量。

---

## 提案

### 一 · 一条链

```
proposal       写契约（schema）——archi_scaffold 取模板；新模块 bootstrap 无效（无源可抽）
   │           写权：archi_element / archi_relation；生成物写入：archi_generate
   ▼
dev-design     [Executor, ★ApiGenerate, Evaluator]           ★定案 B（确定性步）
   │            契约冻结 → 机械生成一轮 → evaluator 看到新鲜生成物
   │            新模块靠定案 A（生成面信任 entry 声明）才有产出
   ▼
test-design    ★有契约面 ⇒ 严格按契约测；章节左侧写模块根       ★定案 D-1
   ▼
implement      ★继承 i 文件类型（开相时生成物已就位）           ★定案 C
   │            StaticCheck（cargo check 验签名见证）→ ArchiCheck（apiMissing 等十判据）
   ▼
test-execution 失败或覆盖率不达标 ⇒ Escalate 交决策
   │            ★决策 prompt 注入归因框架 ①②③                  ★定案 D-2
   │            ①→test-design ②→dev-design ③→dev-design（依赖 / 接口设计）
   │            ③ 若需范围外重构 ⇒ ★stop 告知用户风险（存量债务，不擅自开工）
   ▼
code-review    ★C11 语义一致性；补 archi_api                     ★定案 E
                名字存在性已由 apiMissing 判过；行为已由测试验证过
                 C11 只剩「文档描述的意图 vs 代码实际行为」

acceptance     不动：只做 proposal 的产品级验收（AC 达成），不做契约巡检
```

### 二 · 决策表

| # | 定案 | 内容 | 落点 |
|---|---|---|---|
| D1 = A | **生成面信任声明** | 入口解析提供同一解析链的两个消费面：`entry_state`（检查面，含在盘判据）与 `generation_entry`（生成面，声明即信任）；换生成面的消费者**恰两处**（`render_all`、`generated_path_of`），判据面 / 投影面 / `bootstrap` 不换 | `api/paths.rs` · `api/mod.rs` · `api/check.rs`（文案） |
| D2 = A | **入口正当用法改写成原则 + 显式例外** | 删穷举清单，写「约定默认指不到的场合」这条原则；「契约先行可预声明未落盘的入口」作为**关于存在判据的例外**，单文件根元素禁令逐字保留 | `desktop-archi-model`（字段封闭 req） |
| D3 = B | **dev-design 加确定性 `ApiGenerate` 步** | 步序 `[Executor, ApiGenerate, Evaluator]`（evaluator **之前**）；`on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`（3，与 implement 的 archi-check 同源同预算）；新 runner 委托 `workspace_render` + `write_artifacts` | `port.rs` / `steps.rs` / `walker.rs` / 两处 `state.rs` / `phase_table.rs` / `infra/archi` / shell 装配 |
| D4 = C | **implement 继承 i 文件类型** | 先整读 `<入口主干>.i.*`；类型以它为准、不重复声明（`E0428`）；`impl` 另置 | `implementation-generator.md` |
| D5 = D-1 | **test-design 契约面优先** | 有契约面 ⇒ 三级标题左侧写**模块根**、`#### 待测功能` 从 schema 派生（`x-function` 键 + 非纯 `$ref` 的 `$defs` 类型）；只判「契约面 100% 有用例」这一静态事实；覆盖率归因 MUST NOT 进产物 | `test-design-planner.md` · `test-design-evaluator.md`（T10） |
| D6 = D-2 | **覆盖率不足的归因框架进决策 prompt** | ①②③ 三段 + ③ 的止损（范围外 ⇒ `stop` 且 reason 写清根因 / 影响面 / 建议）；**粗门控**（`phase == "test-execution"` 恒注入）；`DecisionInput.change` 渲染 change **目录名**（非 id），只补路径不预抽内容 | `decision.rs` · `walker.rs` · `prompt.rs` |
| D7 = E | **code-review 补 C11** | C11 判**语义一致性**（名字存在性归 `apiMissing`；无契约面记 pass 并注明）；矩阵 `code-review/evaluator` 加 `archi_api`；C11 唯一落点，acceptance 不复刻 | `code-review-evaluator.md` · `compose.rs` |

### 三 · 与 explore 的四处偏离

| # | explore | 本提案 | 理由 |
|---|---|---|---|
| ① | §4.4 说 B 的 spec 面是「三份」（`desktop-workflow-write-face` / `desktop-archi-agent` / `desktop-change-flow-view`） | **四份**，加 `desktop-change-orchestration` | `ApiGenerate` 是新增 `StepNode` + 新 port 命令 + 新 runner + 新 walker 执行体，其**执行面接线**归 `desktop-change-orchestration`（它已持有 `ArchiCheck 步接线与反馈边` / `MutationTest 步接线与失败升格` 的同形 requirement）。少了这份，步在 orchestration 就成了无 spec 的新行为 |
| ② | §4.4 的 `ArtifactGenerateOutcome { …, fault }` 未说 fault 语义落哪 | fault 收敛语义写进**新的 ADDED requirement**，不改「执行面归因 RunFault 与门禁步分派」 | 那条 requirement 的表锚的是**门禁步**（判 `passed` 的检查步）。生成步不判 `passed`、不代写 fail checklist、不回 `phase_next`，把它塞进该表会把「门禁」与「生成」两类步混成一张表 |
| ③ | §4.4 列了 `ChangeStepKind` / `StepNode` 两处枚举与 `phase_table_test` 的 4 处 `steps.len()` | 额外点名 **`RunStepKind` 与 `StepNode` 同文件、三枚举 1:1 同词面、新变体一律末位追加**，并把「corpus 全词汇样本 +1 + golden 显式重写」写成同批约束 | 三枚举经 `bincode` / 线词双向对齐（`RunNodeRecord.step` 按下标编码）⇒ 中间插变体会让**存量库行静默错位**，这是本变更唯一「错了不报错」的面 |
| ④ | §4.4 / §8 的 spec 面清单未列 `desktop-corpus-regression` | 第六个受影响能力 | 该能力的「run 运行史语料维度」requirement 明确写死「节点全词汇样本（**二十二类**步词汇在场）」⇒ 加第 23 个步词必然 delta，否则 spec 与语料互相矛盾 |

### 四 · 能力清单（八项，全部落在既有能力内）

| 项 | 内容 | 能力 |
|---|---|---|
| A | 双解析面 + 生成面三条信任规则 | `desktop-archi-api` · `desktop-archi-model` |
| A′ | `archi_generate` 的「零产出」成因清单随 A 改准（「入口路径不在盘」不再是零产出成因） | `desktop-archi-agent` |
| B | `ApiGenerate` 确定性步（相位表 + 执行面 + 落点） | `desktop-workflow-write-face` · `desktop-change-orchestration` |
| B′ | 步词 23 值（前端呈现 + corpus 语料） | `desktop-change-flow-view` · `desktop-corpus-regression` |
| C | implement 继承 i 文件类型 | `desktop-phase-prompts` |
| D-1 | test-design 契约面优先（派生 + T10） | `desktop-phase-prompts` |
| D-2 | 覆盖率归因框架 + change 目录路径 | `desktop-change-orchestration` |
| E | C11 + 矩阵补 `archi_api` | `desktop-phase-prompts` · `desktop-archi-agent` |

---

## 能力

### 新增能力

无。六条定案改的都是既有能力的正面扩张：入口解析链、生成物工具、相位表步序、决策协议、角色知识、corpus 语料各自已有持有者。拆成新能力会把同一份解析链 / 同一张相位表 / 同一份判据清单变成两份持有者。

### 修改的能力

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-api` | **MODIFIED ×1** | 「生成物落点与入口查找」：入口解析增**双消费面**（`entry_state` 检查面 / `generation_entry` 生成面）+ 生成面三条信任规则（声明即信任 / 文件型根取根自身 / 目录型根未声明 `entry` 仍 `Absent`）+ 消费者名单（恰两处）与反向禁令（判据面 / 投影面 / `bootstrap` MUST NOT 换面）；「存在」判据改写成「两个消费面同一条判据」；新增一条双解析面 scenario |
| `desktop-archi-model` | **MODIFIED ×1** | 「架构模型文件格式与字段封闭」：`entry` 段的「存在 = 盘上必须有」改为**按消费面而异**（归属表述同步 `desktop-archi-api`）；「显式 `entry` 的正当用法只有两类」改写成**原则 + 显式例外**（契约先行可预声明未落盘入口，单文件根禁令逐字保留）；`entry` 单值 scenario 扩为四份模型（新增「新模块预声明、文件未落盘，解析成功且逐字保留」） |
| `desktop-archi-agent` | **MODIFIED ×2** | ① 「archi 工具面注入与 (phase, role) 矩阵」：`code-review/evaluator` 行加 `archi_api`（理由：C11 要 `check` 的 findings / artifact 读数）；`archi_generate` 的恒新鲜论证补机制前提（dev-design 的 `ApiGenerate` 步在 evaluator 之前机械生成一轮）；矩阵 scenario 的 code-review 列改 `module` + `api`。② 「archi_generate 生成物工具」：零产出成因清单随 A 改准（「入口未解析」改述为「目录型根未声明 `entry` 且候选全不落盘 / `path` 为空 / 形态非法」，**已声明 `entry` 的新模块不再零产出**） |
| `desktop-workflow-write-face` | **MODIFIED ×1** | 「相位定义有序 step 序列与 artifact 清单」：`StepNode` 词汇二十二 → **二十三**值（`api_generate` 末位追加、`RunStepKind` / `ChangeStepKind` 1:1 同词面）；`DEV_DESIGN_STEPS` 2 → 3 步（`[Executor, ApiGenerate, Evaluator]`、`on_fail = FeedbackLoop{ARCHI_FEEDBACK_LIMIT}`）；requirement 表步数合计 30 → **31**；`on_fail` 归属守卫与「辅助步零声明」两条 scenario 同步 |
| `desktop-change-orchestration` | **ADDED ×1 + MODIFIED ×2** | ① ADDED「ApiGenerate 步接线与确定性生成」：port 四件（命令 / 输出 / 结果结构 / runner trait）、`step_api_generate` 的 fault 先于结论、失败走 `FeedbackLoop{3}`、写盘单点委托、零新依赖；② MODIFIED「决策协议」：决策 prompt 增「覆盖率不足的归因框架」段（粗门控 + 段序 + ①②③ 与 ③ 的止损），并增「变更目录」路径行；③ MODIFIED「失败升格落账与决策信息面」：`DecisionInput` 增 `change`（change **目录名**，非 `change_id`）、填充取 `detail.name` |
| `desktop-change-flow-view` | **MODIFIED ×1** | 「运行态节点与实时执行视图」：步词汇归一二十二 → **二十三**值（`api_generate` ↔ `apiGenerate`，归 `toolStep`；`STEP_LABEL` 补人读文案）；词汇冻结口径（旧库行解码）逐字保留 |
| `desktop-phase-prompts` | **MODIFIED ×1** | 「桌面端特性适配（迁移是改写非搬运）」：工具引用纪律表 `code-review-evaluator` 行 → `archi_module` + `archi_api`；`implementation-generator` 契约纪律补「继承生成物类型」一条；`test-design-planner` 的契约阅读纪律由「核对」升级为「用例派生的唯一来源」（含模块根章节形态与覆盖率归因不落产物）；新增 `test-design-evaluator` 的 T10 与 `code-review-evaluator` 的 C11 纪律句；scenario 同步（三处改写 + 两处新增） |
| `desktop-corpus-regression` | **MODIFIED ×1** | 「run 运行史语料维度」：节点全词汇样本二十二 → **二十三**类（补 `api_generate` 节点），两条 scenario 的词汇计数与枚举同步 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-api-check` | 十判据、七 `category`、档位单点（`error` 恰两项）、纳管口径、`REPORT_VERSION` 逐字不变。A 只改**入口解析的消费面**，`apiEntryMissing` 仍按检查面判 `Absent` / `Invalid`；`NotOnDisk` 的**文案**改一句（`desktop-archi-api` 的 delta 已登记），`kind` / 档位 / 条数零变化 ⇒ 本能力 spec 零 diff |
| `desktop-archi-drift` / `desktop-archi-gate` | 报告槽位、`status` / `passed` 推导、判据分桶、门禁链四段与命令串逐字不变 |
| `desktop-archi-canvas` / `desktop-archi-contract-panel` | `INDEX.toml` 的 `generated` 列可能对新模块首次出现值，但列的形状与键集合不变，面板只渲键与计数 ⇒ 零 UI 改动 |
| `desktop-crate-layout` | 零依赖变化：`infra/archi` 已具备 `archi` / `foundation` 依赖，新 runner 不引入第三方 crate |
| `desktop-archi-chat` / `desktop-write-protection` / `desktop-config-agent` | 写盘单点、`ProtectRules` 规则序、矩阵来源臂、相位锁两把逐字不变 |
| `desktop-test-execution` / `desktop-mutation-testing` | 覆盖率判定（lines 90 / branches 85 / functions 90）、`determine_conclusion`、`OnFail::Escalate` 零改动——D-2 只改**决策 prompt 的知识面**，不改判定与升格机制 |
| `desktop-ipc-type-bindings` / `desktop-app-shell` | 零 DTO 形态变化（`ArtifactGenerateOutcome` MUST NOT 出线）；唯一变化是 `ChangeStepKind` 新增变体触发的 `bindings:export` 重生成 |
| `ACCEPTANCE_STEPS` / `acceptance-evaluator.md` / `desktop-change-archive` | acceptance 的定位在既有文本里已成立（只判 `proposal.md` 的 AC、prompt 零 archi 工具字样、`ACCEPTANCE_STEPS` 仍 `[Evaluator]`）⇒ 本轮零改动；archive 链与 SpecSync 面零交集 |
| `desktop-change-create` / `desktop-change-queries` / `desktop-change-chat` | 零新增查询 / 零 DTO 字段 / 零前端取数变化 |
| `repo-archi-model` | 模型数据零变化：不新增元素、不新增关系、不改任何 `entry` / `path` / `gate`——`Desktop.GeneratedBindings` 的 `Absent` 是**合法终态**（`api = none` + 刻意无入口），A 之后仍 `Absent`（生成面第三条规则），MUST NOT 为「找正例」给它补 `entry` 或造 `index.ts` |

---

## 变更范围

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs` | 解析链拆两薄入口：内部 `resolve(…, require_present: bool)` 单点 + `entry_state`（`true`，行为逐字不变）/ `generation_entry`（`false`，显式 `entry` 跳过在盘判据）。判序、四条判据（基准 / 落位 / 存在 / 唯一）、`normalize_root` / `entry_candidates` / `form_of` / `language_of` 逐字不变；MUST NOT 为目录型根造语言或位置启发式（那是第二份判定） |
| `.../api/mod.rs` | **同批两处**换生成面：`render_all`（产出 `.i.rs` / `.i.ts`）与 `generated_path_of`（`index_entries` 的 `generated` 列——只换前者的后果是文件已落盘而索引说无生成物）。`element_symbols` / `api_ref_of` / `bootstrap` 仍取 `entry_state`；`def_shape` / `categories_of` / `index_entries` 的其余列零改动 |
| `.../api/check.rs` | `NotOnDisk` 文案改为「入口尚未落地（契约先行中间态）」，删掉「写接口定义之前先修入口或删掉声明」这条反向指引；`apiEntryMissing` 的判据与档位零改动 |
| `.../crates/core/orchestration/src/port.rs` | `ToolCommand::ApiGenerate { change_id }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`struct ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }`、`trait ArtifactGenerateRunner`（MUST NOT 塞进 `ArchiCheckRunner`：一个 runner 一件事，且那是只读判定） |
| `.../orchestration/src/steps.rs` | `LocalToolSteps` 加 `generate` 字段 + `new()` 形参 +1 + `execute()` 分派 |
| `.../orchestration/src/walker.rs` | `run_step` 加 `StepNode::ApiGenerate` 分派 + `step_api_generate` 执行体（照 `step_static_check` 的 FeedbackLoop 臂：fault 先于结论、失败注回同一 executor 会话、超限升格相位 fail）；`build_decision_input` 填 `detail.name` 进 `DecisionInput.change` |
| `.../orchestration/src/state.rs` | `ChangeStepKind::ApiGenerate` + `as_str() = "api_generate"`（**末位追加**，MUST NOT 重排变体序） |
| `.../orchestration/src/decision.rs` | `DecisionInput` 加 `change: String`（change **目录名**；MUST NOT 用 `change_id`——那是 UUID，拼出的路径不存在） |
| `.../orchestration/src/prompt.rs` | `decision_prompt` 加「覆盖率不足的归因框架」段（`input.phase == "test-execution"` 粗门控、段序在「失败清单」之后 / 「可回溯白名单」之前）+ 段首「变更目录：`openspec/changes/<change>/`（提案与变更范围见其 `proposal.md`）」。其余段、`decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 逐字不变；MUST NOT 引入 Tera（orchestration 零 tera 依赖，加一个插值位等价） |
| `.../crates/core/workflow/src/state.rs` | `StepNode::ApiGenerate`、`RunStepKind::ApiGenerate` + 两处 `as_str()`（`"api_generate"`）；三枚举 1:1 同词面，**均末位追加** |
| `.../workflow/src/write/phase_table.rs` | `DEV_DESIGN_STEPS` → `[Executor, ApiGenerate, Evaluator]`，`ApiGenerate.on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`；`INITIALIZE_STEPS` / `IMPLEMENT_STEPS` / `TEST_EXECUTION_STEPS` / `ARCHIVE_STEPS` / `CODE_ANALYZE_STEPS` 逐字不变 |
| `.../crates/infra/archi/src/runner.rs`（+ `lib.rs` 装配） | 新 `ArtifactGenerateRunner` 实现：委托 `archi::api::workspace_render` 与 `api_artifacts::write_artifacts`（零新增依赖、零第二份写盘、零第二份渲染） |
| `packages/desktop/src-tauri/src/commands/change_flow/mod.rs` | 装配 +1 行（新 runner 挂进 `LocalToolSteps`） |
| `.../workflow/src/prompts/test-design-planner.md` | 过程 4a 三级标题左侧 = **有契约面写模块根** / 无契约面写源文件（降级路径）；4b `#### 待测功能` 从 schema 派生（`$defs` 非纯 `$ref` 类型 + `properties` 的 `x-function` 键）；4c 用例覆盖契约声明的场景 + 场景异常 + 边界；新增一条自检（契约面每个 op / type 至少一行用例）；明写覆盖率归因 MUST NOT 进 `test-design.md` |
| `.../prompts/test-design-evaluator.md` | T8-U1 左侧放宽为「文件路径**或模块根路径**」；T2 的「被测文件或模块」列与 heading 左侧双向一致（模块根同判）；新增 T10 契约面覆盖 |
| `.../prompts/implementation-generator.md` | 契约纪律补一条：本模块若已有 `<入口主干>.i.rs` / `.i.ts`，**先整读**、类型以它为准、MUST NOT 重复声明同名类型（`E0428`）、`impl` 写在本模块手写文件 |
| `.../prompts/code-review-evaluator.md` | 工具行补 `archi_api`；Check List 追加 C11（判「契约声明的行为在代码中是否落实」；名字存在性不归本条；无契约面按 `assets.interface.abstract` 记 pass 并注明）；MUST NOT 写与 C3 的分工说明 |
| `.../crates/infra/agent/src/compose.rs` | `archi_matrix` 的 `("code-review", "evaluator")` 行加 `ARCHI_API_TOOL`（只读档，不参与「模型写工具 ⟺ 无锁」对拍） |
| `packages/desktop/src/views/changes/flow/run-state.ts` | `normalizeKind` 补 `'api_generate' → 'apiGenerate'`、`stepWord` 补反向、`groupOf` 走 default 归 `toolStep`（二十三值逐词对应） |
| `packages/desktop/src/views/changes/flow/run-step-node.tsx` | `STEP_LABEL` 穷尽 Record 补 `apiGenerate` 人读文案（类型是 `Record<ChangeStepKind, string>` ⇒ 缺键即编译失败） |
| `packages/desktop/package.json` | `version` 相对落地时 `HEAD` +1 patch（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）；`check` 的三段命令串（`server:check` → `bindings:export` → `client:check`）逐字不变 |

### 契约资产（理由文档；本相位写）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「入口解析三态」段改准：入口解析是**同一条链、两个消费面**——检查面（判据 / 投影 / `bootstrap`）要求入口在盘，生成面（生成物渲染与索引 `generated` 列）**信任声明**；「不可用恰四种理由」标明是**检查面**读数，并补一句「契约先行的新模块靠生成面获得生成物，其入口在落地前恒为检查面的 `Invalid`——这是中间态，不是债」。MUST NOT 列导出名、MUST NOT 复述判据清单 |
| 12 份 `<叶段>.schema.json` + `graph/model/*.toml` | **零改动**（本变更不新增 / 删除任何元素、关系、op、类型；`.i.*` 存量逐字节不变） |

### 测试文件

| 文件 | 改动 |
|---|---|
| `.../archi/src/api/paths_test.rs` | 新增双解析面正反例：① 声明 `entry` 而文件不在盘 ⇒ `entry_state = Invalid(NotOnDisk)` 且 `generation_entry = Resolved`（同一元素、同一次调用）；② 目录型根未声明 `entry` 且四候选全不落盘 ⇒ 两面皆 `Absent`；③ 文件型根 ⇒ 两面同 `Resolved`（根自身）；④ `generation_entry` 仍守基准 / 落位 / 唯一三条判据（反例逐条与检查面同值）。既有 `entry_state` 用例逐字不变 |
| `.../archi/src/api/mod_test.rs` | 新增生成面用例：临时目录 + 预声明未落盘的 `entry` + 非空接口面 ⇒ `render_all` 产出 `.i.rs` 且 `index_entries` 的 `generated` 列有值（**两处同批**：只换 `render_all` 会在此红）；同例 `api_ref_of` 仍呈「入口不可用」（证明投影面未换）；`Desktop.GeneratedBindings` 形态（目录型根、`api = none`、无 `entry`）仍零产出 |
| `.../archi/src/api/check_test.rs` | `NotOnDisk` 文案断言（含「尚未落地」类措辞、零「先修入口或删掉声明」）；`apiEntryMissing` 条数与档位在同例上不变 |
| `.../orchestration/src/{port,steps,walker}_test.rs` | 新步分派：`StepNode::ApiGenerate` 走到新执行体；成功 ⇒ 步 `passed` + `written/unchanged` 进 detail；生成失败 ⇒ 注回同一 executor 会话、计数 ≤3 后升格相位 fail；`fault = Stopped` ⇒ 节点 `stopped` / run `stopped`（MUST NOT 记为失败） |
| `.../orchestration/src/decision_test.rs` / `prompt_test.rs` | `DecisionInput.change` 字段；`phase == "test-execution"` 时归因段在场且段序（失败清单 < 归因段 < 可回溯白名单）、`<change>` 渲染为**目录名**（UUID 形态的 id 用例必须不出现）；非 test-execution 相位零该段；既有失败清单 / 失败相位报告 / 窗口段逐字不变 |
| `.../infra/archi/src/runner_test.rs` | 新 runner 委托断言（源码锚：`workspace_render` + `write_artifacts` 各恰一处调用、`fs::write` 零命中）、幂等两跑（第二次全 `unchanged`）、`conflicts` 整批零写盘（沿 `write_artifacts` 既有语义） |
| `.../workflow/src/write/phase_table_test.rs` | 4 处 `steps.len()` 硬断言（`:1458` / `:2135` / `:3546` / `:3557`）与步数合计 **30 → 31**；dev-design 三步序断言；`on_fail` 归属守卫把 `ApiGenerate` 并入 `FeedbackLoop` 允许集；`StepNode` 二十三值冻结断言（变体序：新增在末位） |
| `.../workflow/src/state_test.rs` | `StepNode` / `RunStepKind` / `ChangeStepKind` 二十三值 1:1 同词面（`api_generate` 三处逐字一致）；旧库行解码回归（22 值样本解码结果不变） |
| `.../workflow/tests/corpus_golden_test.rs` + `tests/fixtures/` | 全词汇样本补一条 `api_generate` 节点（dev-design 相位），`golden/` 经 `DESKTOP_GOLDEN_REWRITE=1` **显式重写并人工确认 diff 范围**（预期差异 = 仅该节点 + 词汇计数），MUST NOT 静默重写 |
| `.../infra/agent/src/compose_test.rs` | 矩阵表 `code-review/evaluator` 行 = `[archi_module, archi_api]`；写权对拍断言逐字不变（对拍集仍恰 `{archi_element, archi_relation}`） |
| `packages/desktop/src/views/changes/flow/run-state.test.ts` | 步词汇 22 → **23**（词汇表 / 逐词对拍 / 身份键三处锚）；`apiGenerate` 归 `toolStep` |
| `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs` | 装配链路断言（新 runner 在位、缺装配时不静默成功） |
| prompt 断言面（`phase_table_test.rs` 内的 md 断言 + `prompt_test.rs`） | `code-review-evaluator.md` 提及 `archi_api` 且含 C11；`implementation-generator.md` 含 i 文件继承句、archi 工具集合仍三名（零 `archi_generate`）；`test-design-planner.md` 含派生句与模块根章节形态；`test-design-evaluator.md` 含 T10；其余 md 零 archi 工具字样逐字不变 |

### 生成物

| 产物 | 期望 |
|---|---|
| `crates/core/{archi,foundation}/src/lib.i.rs`、`crates/infra/archi/src/lib.i.rs`、`.dev-team/architecture/graph/INDEX.toml` | 重跑生成（`archi_generate` 工具或等价 IPC）后**逐字节不变**（零导出变化、零 `$defs` 变化）⇒ `archi_api check` 的三类差异仍空 |
| `packages/desktop/src/types/generated/**` | 随 `bindings:export` 重生成（唯一差异 = `changeStepKind` 多一个 `api_generate`），MUST NOT 手改；提交前 review diff |
| corpus golden（`.../workflow/tests/golden/*.json`） | 显式重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认范围留痕） |

### 不要修改

| 对象 | 理由 |
|---|---|
| `.../workflow/src/prompts/proposal-planner.md` / `dev-design-planner.md` | **已裁定不加约束**：已有 crate 扩 op 的红窗（`.i.rs` 签名见证悬空）是可接受代价，额外禁令无法自验且增加提示词负担。两份 md 的既有纪律句（含 `archi_generate` 与「零产出正常」）逐字不变 |
| `.../archi/src/api/emit/**`、`.../api/schema.rs`、`.../api/common.json` | 本变更零契约词汇 / 零渲染规则 / 零写闸变化；改它们会污染「存量生成物零 diff」这条验收锚 |
| `.../archi/src/api/drift/**`、`.../api/check.rs` 的判据与档位 | 十判据、七 `category`、`error` 恰两项、纳管口径逐字不变（`check.rs` 只动一句文案） |
| `.../workflow/src/write/phase_next.rs`、`.../orchestration/src/verdict.rs`、`.../checks/aggregate.rs` | 决策分叉判据（`evaluator.is_some()` 或含 `Escalate` 步）在加入 `ApiGenerate`（`FeedbackLoop`）后逐字成立；覆盖率判定与升格机制零改动 |
| `.../prompts/acceptance-evaluator.md`、`ACCEPTANCE_STEPS` | acceptance 只做 proposal 的产品级验收；C11 的唯一落点是 code-review，MUST NOT 在此复刻契约巡检 |
| `.../crates/*/Cargo.toml`（含 `src-tauri/Cargo.toml`） | 零依赖变化、零 crate 版本跟随（`AGENT.md` 版本纪律） |
| `.dev-team/architecture/graph/**`、`INDEX.toml`、`.i.*` | 拓扑与生成物零数据变化；生成物 MUST NOT 手改 |
| `x-unexpressible` 一类 `x-` 新键 | 归因 ③ 是架构越界，不是协议缺陷；MUST NOT 为它新增契约标注位 |
| `knip` 配置与被引用的生态行为 | 前端孤儿 `.i.ts` 的连带生成由 `§3.5` 三条信任规则兜；MUST NOT 以 `knip` 行为为本变更加判据 |

---

## 验收标准

1. **AC-1 · 生成面正例（A 的唯一可执行证据）**：临时目录构造「显式声明 `entry` 而文件不在盘 + 非空接口面」的元素 ⇒ `generation_entry = Resolved`、`render_all` 产出 `<入口主干>.i.rs`、`INDEX.toml` 的 `generated` 列有值；**同一元素**的 `entry_state` 仍 `Invalid(NotOnDisk)`。三条信任规则的另两条各一反例：目录型根 + 未声明 `entry` + 四候选全不在盘 ⇒ 两面皆 `Absent` 且零产出；文件型根 ⇒ 两面皆取根自身。**本仓基线找不到正例**（新模块 0 例、`Desktop.GeneratedBindings` 刻意无入口且 `api = none`）——本 AC 的证据形态**只有**单测构造，acceptance 不得以「仓内找不到例子」判 AC 未达成。
2. **AC-2 · 检查面零漂移**：`archi_api check` 的 `artifacts` 三面（`mismatched` / `missing` / `orphaned`）皆空、`findings` 无新增条目（与落地时基线逐条相等）；`apiFindings` 的 `kind` 构成与条数与**落地时**的基线读数逐字相同（`apiEntryMissing` 仍 0；`docMissing` 的数字随文档债推进而变化，MUST NOT 在断言里硬编码 38 一类历史值）；`archi_module` 的 `resolvedEntry` 与 `bootstrap` 行为逐字不变（源码锚：这两处仍调 `entry_state`）；`apiMissing` / `apiSignatureMismatch` 仍 `error` 档。
3. **AC-3 · 存量生成物零 diff**：3 份 `lib.i.rs` 与 `INDEX.toml` 逐字节不变；12 份 `.schema.json` 与全部模型 TOML 逐字节不变。
4. **AC-4 · `NotOnDisk` 文案改准**：文案不再引导「写接口定义之前先修入口或删掉声明」，改为契约先行中间态表述；`apiEntryMissing` 的 `kind` / 档位 / 条数不变。
5. **AC-5 · 相位表**：dev-design 的 `steps` 恰为 `[Executor, ApiGenerate, Evaluator]`，`ApiGenerate.on_fail = FeedbackLoop { limit: 3 }`；requirement 表步数合计 31、test-only 表仍 24；`StepNode` / `RunStepKind` / `ChangeStepKind` 三处均 23 值且 `as_str()` 逐字为 `"api_generate"`；新变体在**末位**（既有 22 词的索引与线词逐字不变）。
6. **AC-6 · 生成步执行链**：成功 ⇒ 步 `passed`、`written` / `unchanged` 进节点 detail；生成失败 ⇒ 诊断注入同一 executor 会话、≤3 次后升格相位 fail；`fault = Stopped` ⇒ 节点 `stopped` / run `stopped`（MUST NOT 显为失败）；`Environment` ⇒ `Terminal::failed` 且零会话、零 `phase_next` 分叉。写盘仍单点（源码锚：`infra/archi` 内零第二份 `fs::write`、零第二份渲染）。
7. **AC-7 · `archi_generate` 工具面零变化**：工具的参数面、响应三字段、描述五句与档位逐字不变；其「零产出」成因清单只剩五项「`path` 为空 / 未写 `.schema.json` / 接口面留白 / 目录型根未声明 `entry` 且候选全不落盘 / 入口形态非法」，**已声明 `entry` 的新模块不再落此清单**。
8. **AC-8 · implement 继承纪律**：`implementation-generator.md` 含「先整读 `<入口主干>.i.*`」「类型以它为准、不重复声明（`E0428`）」「`impl` 另置」三句；其 archi 工具集合仍为 `archi_module` / `archi_api` / `archi_drift`（零 `archi_generate`）；「不改契约 / `check` 自查 / 两条出路」三要素逐字保留。
9. **AC-9 · test-design 契约面优先**：`test-design-planner.md` 含「有契约面 ⇒ 左侧写模块根」「`#### 待测功能` 从 schema 派生（`x-function` 键 + 非纯 `$ref` 类型）」「覆盖率归因 MUST NOT 进产物」；`test-design-evaluator.md` 含 T8-U1 放宽、T2 双向一致、T10 契约面覆盖；T1–T9 既有判据逐字保留。
10. **AC-10 · 覆盖率归因进决策 prompt**：`phase == "test-execution"` 的决策 prompt 含 ①②③ 归因框架与 ③ 的止损（范围外 ⇒ `stop`，reason 写清根因 / 影响面 / 建议）与「变更目录：`openspec/changes/<name>/`」；非 test-execution 相位零该段；段序（窗口（最前，紧随开头句）→ 失败相位报告 → 失败清单 → **归因段** → 可回溯白名单 → 候选 → 报告文件）与既有段逐字兼容；`DecisionInput.change` 取 `detail.name`（用 UUID 形态的 `change_id` 构造用例必须红）。
11. **AC-11 · code-review 契约一致性**：`code-review-evaluator.md` 的 Check List 含 C11 且其判断依据只锚「契约声明的行为是否落实」；`compose.rs` 的 `("code-review","evaluator")` 行恰为 `[archi_module, archi_api]`；写权对拍集仍恰 `{archi_element, archi_relation}`（`archi_api` 不入对拍）；`acceptance-evaluator.md` 零 archi 工具字样、判据仍 A1 / A2。
12. **AC-12 · 前端与语料**：`STEP_LABEL` / `normalizeKind` / `stepWord` / `groupOf` 二十三值逐词对应（`apiGenerate` 归 `toolStep`）；`run-state.test.ts` 词汇表 23；`bindings.ts` / `bindings.zod.ts` 由 `bindings:export` 重生成（唯一差异 = `api_generate`）；corpus 全词汇样本含 `api_generate` 节点且 golden 差异经显式重写留痕。
13. **AC-13 · 改动集与版本**：`git status --porcelain` 的改动集 ⊆ 本提案「变更范围」所列文件（另加本 change 目录全量：`proposal.md` / `explore.md` / `design.md` / `tasks.md` / `test-design.md` / `specs/**` / `reports/**`）；`package.json` version 恰 +1 patch、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` 基线零改动（delta-only）。
14. **AC-14 · spec delta 形态**：`specs/` 恰 8 个能力目录（`desktop-archi-api` / `desktop-archi-model` / `desktop-archi-agent` / `desktop-workflow-write-face` / `desktop-change-orchestration` / `desktop-change-flow-view` / `desktop-phase-prompts` / `desktop-corpus-regression`）；MODIFIED 块为基线整段拷贝后改（diff 只含本提案声明的差异），未丢任何未冲突条目；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（恰 4 个 `#`）。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R-1 | **A 在本仓无可验证正例**：三条模块形态里「已有入口在盘」不需要 A、「`api = none` 且刻意无入口」不该生成、「新模块」本轮 0 例 ⇒ 真实基线上找不到能证明 A 生效的元素。 | AC-1 把验收证据限定为**单测构造**（临时目录 + 预声明 `entry`），并写明 acceptance 不得以「仓内无正例」判未达成；反向以 AC-2 锚「检查面零漂移」，两条合起来才是 A 的完整证据（只证正面会放过「顺手放宽了检查面」） |
| R-2 | **只换一处的自相矛盾**：`render_all` 换生成面而 `generated_path_of` 不换（或反之）⇒ 文件已落盘而 `INDEX.toml` 说「无生成物」；或索引说有而文件不产。 | AC-1 与 `mod_test.rs` 的用例**同时**断言两处（同一夹具），并在变更范围里把「同批两处」写成明文；`generated_path_of` 的调用点（`index_entries`）在实现注释里标注同源 |
| R-3 | **`apiMissing` 误红**：把 `generation_entry` 误用到 `check.rs` 的 ⑤⑥ 门控，会让契约先行中间态「接口声明有、代码导出空」全部判 `apiMissing`（`error` 档、进 `passed`）。 | 变更范围显式列「不换面」的四处（判据 / 投影 / `bootstrap` / `element_symbols`），AC-2 用全仓 `apiFindings` 零差异兜；`paths.rs` 的两个薄入口命名本身承载「谁用哪个面」 |
| R-4 | **bincode 变体序**：`RunNodeRecord.step` 按下标编码 ⇒ 在枚举中间插变体让**存量库行静默错位**（这是本变更唯一「错了不报错」的面）。 | 三枚举一律**末位追加**（AC-5 断言既有 22 词的线词与位置不变）；corpus 的旧值样本继续解码（`state_test.rs` 的解码回归）；R-4 的实现约束同时写进 `desktop-workflow-write-face` 的 delta |
| R-5 | **相位表硬断言散落**：`phase_table_test.rs` 有 4 处 `steps.len()`、步数合计 30/24 与 `on_fail` 归属守卫三组断言，漏改任一处表现为「实现对了测试红了」。 | 变更范围逐处列出行号级锚点；AC-5 把「三步序 + 合计 31/24 + 守卫允许集 + 23 值冻结」四项一次断言 |
| R-6 | **已有 crate 扩 op 的红窗变长**（**已裁定可接受**）：`.i.rs` 的签名见证立刻悬空，从 proposal 红到 implement 的 StaticCheck。 | 中间三相位零编译门禁 ⇒ 对流程无害，只对 agent 途中 `cargo check` 与本机开发有噪声；新 crate 安全（不在 `members`）。明确**不**在 prompt 里加「此阶段勿跑 cargo」——禁令无法自验且增加提示词负担 |
| R-7 | **前端孤儿 `.i.ts` 的连带风险**：`tsc` / `vp check` 按 `src/**` 扫，若新模块 `.i.ts` reexport 到尚不存在的 `.i` 则 `client:check` 红。 | 判据就是 §3.5 的三条信任规则，**不新增**「新模块 schema MUST NOT 含跨元素 `$ref`」这类形态禁令（含透传时连带生成是使用者责任）；`knip` 的行为 MUST NOT 作为本变更的判据依据（AC-13 的改动集以文件清单为准） |
| R-8 | **归因段是知识层引导**：agent 不读 `proposal.md`，③ 的影响面判断仍会落空。 | 接受该风险（无机器兜底是**刻意选择**：把内容塞进 prompt 会多一处文件解析 + 一处文本裁剪，且 `proposal.md` 形态可能漂移）；决策 prompt 只补**路径**，并保留 `ask_user_question` 这条软路径（先问再做，不擅自动范围外代码） |
| R-9 | **粗门控的噪声**：纯测试失败时也会看到覆盖率归因段。 | 属噪声但无害（归因段只给判断依据、不改变可选动作集）；细门控需给 `DecisionInput` 加失败类别字段 + 一处填充 + 一处测试，收益不足——已裁定不做 |
| R-10 | **C11 与 `apiMissing` 写成重复判据**：让 evaluator 去判「名字在不在」只会浪费上下文，并把机器能判的事变成 LLM 的主观题。 | C11 的判据文本只锚**语义一致性**并明写「名字存在性不归本条」；「无契约面」按 `assets.interface.abstract` 记 pass；覆盖面限定本次变更涉及的模块（`git diff` 命中的元素），不做全仓契约巡检；MUST NOT 写与 C3 的分工说明（元规则易与 C3 实际文本漂移） |
| R-11 | **C 在 `.i.ts` 零实例**：前端目前没有任何 `.i.ts`，C 对前端只能是预防性的。 | 接受「C 本轮只在 Rust 侧可验证」；C 的语义（先读生成物 / 不重复声明 / `impl` 另置）两语言同构，Rust 侧跑通即作机制证据，`.i.ts` 落地时按同一纪律适用 |
| R-12 | **Class B 自举边界**：六条定案分别落在 `paths.rs`、`phase_table.rs`、walker、`prompt.rs` 与各 prompt md（都是桌面端进程内或 `include_str!` 编译期装配）⇒ **本条变更的门禁无法用新行为自验**，只能靠单测 / 源码锚 / corpus golden。 | 验证策略写成「一次写好 + 单调断言」，MUST NOT 靠「跑一遍看看」；AC-1 / AC-5 / AC-10 三条都是可直接执行的单测锚，不依赖流程行为 |
| R-13 | **`decision_prompt` 用错标识**：`change_id` 是 UUID，`openspec/changes/<id>/` 是不存在的路径——用错会让 ③ 的影响面判断从「读错目录」变成「读不到」。 | `DecisionInput.change` 的类型与注释都写明「目录名」；AC-10 用 UUID 形态 id 构造用例必须红；填充点单处（`build_decision_input` 取 `detail.name`） |
| R-14 | **corpus golden 重写的范围漂移**：词汇 +1 触发的 golden diff 若被「一把接受」，可能连带吞掉其它字段漂移。 | golden 重写走 `DESKTOP_GOLDEN_REWRITE=1` + **人工确认 diff 范围留痕**（预期差异 = 仅新增 `api_generate` 节点 + 词汇计数）；AC-12 把「唯一预期差异」写成显式断言面 |
| R-15 | **A 被误读成「契约优先全流通」**：`bootstrap` 对新模块**仍无效**（无源可抽），「零产出是正常的」这条口径在 A 之后只对「目录型根未声明 `entry`」等情形成立。 | 提案与两份 spec delta 同时写明：契约先行的正路是 `archi_scaffold`（模板）+ `archi_api` 的 `bootstrap` 只对已有源码的元素有效；`archi_generate` 的零产出成因清单在 AC-7 里逐条列出 |
