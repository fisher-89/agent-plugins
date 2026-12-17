# desktop-phase-prompts Delta

## ADDED Requirements

### Requirement: 范围单形态（legacy 文件模式退役）

proposal 的范围形态 SHALL 只有一种——`### 涉及模块`（+ 可选 `### 禁止修改模块`）；「范围双模式」与 legacy 文件模式（原「legacy 文件模式（无架构资产）」的 `### 实现文件` / `### 测试文件` / `### 不要修改` 与「无架构资产，legacy 文件级范围」注记）整体退役，MUST NOT 在 9 份角色 md 与 `desktop-phase-prompts` spec 的现行文本中残留：

- **下线射程（整链 9 份 md）**：`proposal-planner` / `proposal-evaluator` / `dev-design-planner` / `dev-design-evaluator` / `code-analyze-planner` / `code-analyze-evaluator` / `test-design-planner` / `test-design-evaluator` / `code-review-evaluator` 九份的 legacy 分支（约 26 行 `legacy`）全删；`implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` / `acceptance-evaluator` 五份本就不按模式分支，零改动。
- **proposal-evaluator 改判**：R2 SHALL 改为「必须含 `### 涉及模块` 且不得含 `### 实现文件`」（不再二选一）；R11 的「模块模式的 `### 涉及模块` / legacy 的文件范围」SHALL 收敛为 `### 涉及模块` 单一形态。
- **code-review 的 C8 / C9 收成单权威**：C8（源码范围蔓延）SHALL 只对 `design.md` 变更清单、C9（禁止修改源码）SHALL 只对 `design.md` 的「禁止修改文件」；「legacy 文件模式的范围权威」与「legacy 对照 proposal 的实现文件 / 不要修改」两句删。
- **模式概念一起删**：`proposal-planner` 的「架构盘点（模块模式，先于「变更范围」执行）」标题去「模块模式」字样；规则 bullet 的「模块模式下，」前缀去掉；`### 涉及模块` 从「二选一之一」升为 proposal 固定章节。
- **判据句直接删（不对齐 coverage）**：`proposal-planner` 的「先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则」整句删；`phase_table_test.rs` 的对应 needle（`` `archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy ``）同批删。MUST NOT 改为「对齐 coverage」的过渡判据（只剩一种模式，无模式可判）；`archi_resolve` 的响应结构（`model.withPath` 是契约字段）照旧。
- **无归属锚点的出口**：无归属锚点（`coverage.unowned` / `gaps.unowned`）SHALL 视为候选新模块——显式标为新增并给 `kind` 与预期 `path`（嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；模型已有元素时，新文件 / 新目录才先判覆盖、落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；只有未定拓扑才写入「风险」。
- **`coverage` 引用纪律对齐**：`coverage` SHALL 从「MUST NOT 复述工具响应字段」禁用表移出（`coverage` / `gaps` 是全局视角句的指定读数，不属此列）；`phase_table_test.rs` 的禁词 `repeated` 数组本就不含 `coverage`——测试不动，spec 对齐测试。
- **残留校验（三串精确匹配，勿泛搜 `legacy`）**：`legacy 文件模式`、`### 实现文件`（`crates/core/workflow/src/prompts`）、`无架构资产`（`crates/core/workflow`）三串在改完后 SHALL 全零命中；`legacy` 一词另住在 legacy change 记录语义（`ChangeRecord.worktree = None`）与 store / archi ignore 例句里，**不算残留**。
- **测试断言随动**：`phase_table_test.rs` 约 15 处 legacy 断言随句删 / 改；`:5346` 去「模块模式」；`:5356` 换成新句定格（无归属锚点视为候选新模块 + 未定拓扑才写入「风险」）；`:5357` 全局视角 needle 不动；`:6428` 注释去「模式判定与」。

#### Scenario: 9 份 md 零 legacy 分支

- **WHEN** 对 `core/workflow/src/prompts/*.md` 14 份做三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`）
- **THEN** 三串零命中；9 份曾带 legacy 分支的 md 全删（proposal-planner / proposal-evaluator / dev-design-planner / dev-design-evaluator / code-analyze-planner / code-analyze-evaluator / test-design-planner / test-design-evaluator / code-review-evaluator）；其余 5 份零 diff
- **AND** 泛搜 `legacy` 不误伤（其余 5 份原本零 legacy 字样）

#### Scenario: proposal-evaluator R2 改判且模式判词零残留

- **WHEN** 读取 `proposal-evaluator.md` 的 R2 / R11 与 `proposal-planner.md` 的规范段
- **THEN** R2 判「必须含 `### 涉及模块` 且不得含 `### 实现文件`」、R11 只认 `### 涉及模块` 单一形态；`proposal-planner` 零「二选一且 MUST NOT 混写」与「模块模式下，」前缀，`### 涉及模块` 是固定章节

#### Scenario: 判据句删空且不对齐 coverage

- **WHEN** 读 `proposal-planner.md` 的架构盘点段与 `phase_table_test.rs` 的对应断言
- **THEN** 「先判模式——…即 legacy；否则」整句零命中、`phase_table_test.rs` 的对应 needle 已删；无「模式判定读 `coverage` / `gaps.unowned` 事实」句（模式判定句随 legacy 一起删，不做对齐 coverage 的过渡改写）

#### Scenario: 无归属锚点是候选新模块（冷启动出口）

- **WHEN** 读取 `proposal-planner.md` 的无归属锚点条款
- **THEN** 含「无归属锚点（`coverage.unowned` / `gaps.unowned`）是候选新模块——显式标为新增并给 `kind` 与预期 `path`（嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）」；「模型已有元素时…MUST NOT 为其新建元素」与「未定拓扑写入风险」在场的限定语；旧句「每个 explore 锚点 MUST 映射到模块或记入风险」「无归属锚点、未定拓扑写入「风险」」零命中

#### Scenario: coverage 从禁用表移出而其余禁词不动

- **WHEN** 对照 spec 的引用纪律禁用表与 `phase_table_test.rs` 的 `repeated` 数组
- **THEN** spec 禁用表不含 `coverage`（附注 `coverage` / `gaps` 是全局视角句指定读数）；`modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `fileHash` / `region` / `frontier` 逐字仍在禁用表；`repeated` 数组零改动

## MODIFIED Requirements

### Requirement: 14 个静态角色知识文件清单

`core/workflow/src/prompts/` SHALL 含 14 个 md 文件，文件名与角色一一对应：

| 类别 | 角色 | 文件 |
|------|------|------|
| executor | proposal-planner | `prompts/proposal-planner.md` |
| executor | dev-design-planner | `prompts/dev-design-planner.md` |
| executor | code-analyze-planner | `prompts/code-analyze-planner.md` |
| executor | test-design-planner | `prompts/test-design-planner.md` |
| executor | implementation-generator | `prompts/implementation-generator.md` |
| executor | test-gen-generator | `prompts/test-gen-generator.md` |
| evaluator | proposal-evaluator | `prompts/proposal-evaluator.md` |
| evaluator | dev-design-evaluator | `prompts/dev-design-evaluator.md` |
| evaluator | code-analyze-evaluator | `prompts/code-analyze-evaluator.md` |
| evaluator | test-design-evaluator | `prompts/test-design-evaluator.md` |
| evaluator | implementation-evaluator | `prompts/implementation-evaluator.md` |
| evaluator | test-gen-evaluator | `prompts/test-gen-evaluator.md` |
| evaluator | code-review-evaluator | `prompts/code-review-evaluator.md` |
| evaluator | acceptance-evaluator | `prompts/acceptance-evaluator.md` |

即 6 executor + 8 evaluator。`code-analyze` 为 test-only 工作流相位，executor / evaluator 双档俱在（`code-analyze-planner` / `code-analyze-evaluator`，装配见 `CODE_ANALYZE_STEPS` 相位表的 `include_str!` 字面路径）；其中 `code-analyze-planner` 是该工作流的契约作者（写权与工具面同 `dev-design-planner`）。code-review / acceptance 为 evaluator-only 相位，SHALL NOT 存在对应 executor md（`executor: None` 不变）。test-execution 为确定性相位，executor / evaluator 双档俱缺（`executor: None` / `evaluator: None`，与 archive 同形）——其「首败即交决策」语义由门禁步声明 `OnFail::Escalate` 承载（见 desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」与 desktop-change-orchestration「verdict fail 直接决策分叉」），MUST NOT 以角色 spec 存在性表达。每文件 SHALL 含角色定位（`## Role` 段：身份 / 职责自述）与阶段要求（输入 / 过程 / 输出 / 约束的桌面化表述；章节标题可按文件采用 Role / Task / Input / Output / Rules 等英文短标题，不要求逐文件同构）；8 个 evaluator 文件另 SHALL 含 `## Check List` 静态清单表（检查项 ID + 检查项 + 判断依据）。

**acceptance 与 code-review 的判据分工**：acceptance-evaluator SHALL 只按 `proposal.md` 的目标（验收标准）判断目标是否达成，并 SHALL 可自行构建 / 运行 / 执行测试做真实验收；其验收动作 MUST NOT 影响生产数据（数据库 / 应用启动类验证在临时副本或独立数据根进行）。文档 / 契约 / 配置类 AC 的达成证据 SHALL 为被点名产物在盘（或真实执行输出），MUST NOT 以「由前置检查 / 工具承接」代替。代码级验收（**源码**范围蔓延、禁止修改源码、风险缓解措施可见性）SHALL 归 code-review-evaluator 的静态清单（C8 / C9 / C10），MUST NOT 在 acceptance 重复；C8 / C9 的源码范围权威：`design.md` 变更清单（唯一形态，无第二权威）；测试文件范围不在 code-review，也不按模块检查。

#### Scenario: 清单齐全与确定性相位无角色文件

- **WHEN** 列出 `core/workflow/src/prompts/` 下全部 md
- **THEN** 恰好 14 个文件，角色清单与上表一一对应（6 executor + 8 evaluator）
- **AND** 无 `code-review-*.md` / `acceptance-*.md` 的 executor 文件（只有 evaluator 文件）
- **AND** 无 `test-execution-*.md`（确定性相位零角色知识文件）
- **AND** 每个 evaluator 文件含 `## Check List` 表，每个 executor 文件含阶段要求

#### Scenario: acceptance 只判目标达成且代码级验收归 code-review

- **WHEN** 读取 acceptance-evaluator md 与 code-review-evaluator md 的静态清单
- **THEN** acceptance 清单只含「proposal 目标是否达成」与「验收动作未影响生产数据」两类判据，且正文允许自行构建 / 运行 / 测试做真实验收
- **AND** 范围蔓延 / `不要修改` 清单 / 风险缓解措施三类判据只出现在 code-review 清单（C8 / C9 / C10），acceptance 零复述

### Requirement: 桌面端特性适配（迁移是改写非搬运）

每个 md SHALL 适配桌面执行环境：只引用桌面七工具（read / grep / glob / ls / write / edit / bash）、**注入矩阵命中的 archi 工具**（五只读：`archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check`；两模型写：`archi_element` / `archi_relation`；一契约产物写：`archi_contract`——矩阵单源见 `desktop-archi-agent`「archi 工具面注入与 (phase, role) 矩阵」）与 cwd=workspace root；MUST NOT 携带插件 Agent / MCP 工具假设（`__MCP:spec_list__` / `__MCP:phase_log__` / `__MCP:workflow_files__` / `__MCP:test_detect_frameworks__` 等）；**静态脚本外置的声明按相位收窄**——产出代码 / 测试的 `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` 四份 md SHALL 明确**静态脚本由桌面端执行、agent 内不重复执行**，设计相位（proposal / dev-design / code-analyze / test-design）的 md 无需复述该声明。原文的「迁移」已完成且源侧文件已随插件退役删除——本条自此为**防回退护栏**：新增或改写 md MUST NOT 反向携带插件时代的工具 / 令牌假设。

**archi 工具引用纪律**：仅矩阵命中该工具的角色 md SHALL 提及它——

| 角色 md | 可提及的 archi 工具 |
|---|---|
| `proposal-planner` | `archi_detail` + `archi_search` + **`archi_resolve`** + **`archi_check`** + `archi_element` + `archi_relation`（**零 `archi_contract` / 零 `archi_trace`**：契约产物与影响面分析不在本相位，见「模型写面按相位分流」） |
| `dev-design-planner` | `archi_detail` + `archi_search` + `archi_resolve` + `archi_trace` + `archi_check` + `archi_contract` + `archi_element` + `archi_relation` |
| `code-analyze-planner` | 同 `dev-design-planner`（test-only 契约作者，工具面与 dev-design 同式） |
| `dev-design-evaluator` | `archi_detail` + `archi_search` + `archi_resolve` |
| `code-analyze-evaluator` | `archi_detail` + `archi_search` + `archi_resolve`（核对契约资产落盘与模型声明） |
| `test-design-planner` | `archi_search` + `archi_detail` + `archi_resolve` |
| `implementation-generator` | `archi_detail` + `archi_resolve` + `archi_check`（**零 `archi_contract`**：本相位不改契约，生成物恒新鲜） |
| `code-review-evaluator` | `archi_detail` + `archi_resolve`（C8/C9 只要坐标、C11 只要接口面键名——**零 `archi_check`**） |
| `acceptance-evaluator` | 不点名任何 archi 工具（工具仍下发，prompt 侧不承诺） |

（`acceptance-evaluator` 的特殊口径：不点名任何 archi 工具——`archi_detail` / `archi_resolve` 仍由注入矩阵下发，prompt 侧不承诺）；未命中角色（`initialize` 相关、`test-gen`、`test-execution`、`archive` SpecSync，以及 `proposal-evaluator` / `test-design-evaluator` / `implementation-evaluator` / `test-gen-evaluator`）MUST NOT 提及任何 archi 工具——否则等于在 prompt 里许诺一个未下发的工具面（模型会尝试调用并被成员校验拒绝）。archi 工具的提及 SHALL 只给**工具名与何时用**（发现 / 定位 / 坐标 / 拓扑与影响面 / 判定 / 契约产物 / 元素写 / 关系写）；**MUST NOT 复述工具响应字段、参数结构、返回形状或路径键**（`modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `assets.interface` / `fileHash` / `region` / `frontier` 等一律不进 prompt——`coverage` / `gaps` 是全局视角句的指定读数，不属此列；`$defs` / `x-function` / `$ref` 只在 `test-design-evaluator` 的 T10 / T11 判据中作为 schema 字面词出现），MUST NOT 插值具体路径模板、MUST NOT 教模型拼架构域目录字面路径、MUST NOT 复述字段形态长表。

**模型写面按相位分流（拓扑 / 登记两段 handoff）**：

- **判据一句话**：`graph/model/*.toml` 一个文件两种身份——**拓扑**（真值来自人的决策）与**登记簿**（真值来自代码与磁盘事实）。**该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 这句 SHALL 同时是矩阵分栏与本能力「处置分界」的唯一判据（`layer()` 的派生依据同此句，映射表单源在 `desktop-archi-drift`「处置层派生单点」）。
- **矩阵（两列判据对象名的并集恰九值）**：

  | 拓扑（判据对象四项） | 登记簿（判据对象五项） |
  |---|---|
  | 元素存在 → `elementExists` · `kind` → `kind` · 父子层级 → `hierarchy` · 关系存在 + 方向 → `relation` | `path` → `path` · `entry` → `entry` · 关系名（`relation.apis` / `relation.types`）→ `relationApis` · 接口定义 → `schema` · 模块文档 → `doc` |
  | `desc` / `summary` / `metadata`——**零判据对象、不入 `FixScope`**（自由文本；当前没有任何判据因它们产出报告条目，计入矩阵但**不计入判据对象名**） | —（登记面不出产自由文本字段） |

  - **两处口径**：① **两份契约资产在登记列**——接口定义（`.schema.json`）与模块文档（`.md`）不是模型字段，但真值与 `path` / `entry` / `apis` / `types` 同源（代码导出名与磁盘事实）、处置同段（登记相位可写、MUST NOT 改拓扑来迁就实现），故随登记列入表，`FixScope` 的 `Schema` / `Doc` 两值即它们。② **三个自由文本字段不入枚举**——`desc` / `summary` / `metadata` 是真拓扑字段，但**零判据**：矩阵 SHALL 就地为它们写明「零判据对象、不入 `FixScope`」，MUST NOT 为「凑齐矩阵」把它们塞进枚举。
- **对象清单同一份**：矩阵两列中**作为判据对象出现的名字** MUST ⊆ `FixScope` 的九值名字集（`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`），且两列的**并集恰为该九值**（零遗漏、零多余）；矩阵是 prose、MUST NOT 被代码化（它带工具面，代码化会牵动相位表与 prompt 生成）——约束只落在「判据对象名不许出现枚举外的对象，三个自由文本字段必须带零判据括注」。
- **矩阵 MUST NOT 表达相位**：两列零相位名（`proposal` / `dev-design` / `code-analyze` / `implement` 逐一零命中）；`FixScope` / `FixTarget` 只有两层。写权「谁在哪个相位能写」与回退目标知识仍只由三份 planner md 与决策 prompt 承载——给枚举加相位维度即等于把相位表复制进判据面。
- **三层锚点环闭合**：矩阵（本能力）→ 三份 planner md 与知识骨架的措辞（判据同一句）→ `FixScope` 的九值 → `FIX_HINT` 的两段。任一环改动都必须让其余环的机械断言同批更新：矩阵的判据对象名由本 requirement 的 scenario 对拍，骨架与枚举的对应由 `archi_knowledge_test.rs` 的可指对应断言守护。
- **`proposal-planner`（拓扑相位）** SHALL 指示八件事：
  1. **拓扑定稿**——元素与边经 `archi_element` / `archi_relation` 维护（参数面即字段清单、坏文本零落盘；工具表达不了的才用 `write` / `edit` 手改——**口径**：「表达不了」= 批量整理与同层手排序）；只为**已确定**的元素与关系落笔，设计未定的拓扑写入「风险」或待决问题，MUST NOT 静默留空。
  2. **登记预测**——`path` / `entry` / `apis` / `types` 按当前认识写（登记的真值在 dev-design 定稿，本相位写的是预测值，可被下游纠正）。
  3. **文档初稿**——仅对模型已声明的元素写模块文档（理由）初稿，路径经 `archi_detail` 取（勿手拼目录）；本次新建元素先 `archi_element` 登记再写初稿；元素未声明时记「待补登记」，MUST NOT 手拼路径；文档 MUST NOT 列接口（导出名归接口定义）。
  4. **两条禁令**——MUST NOT 写接口定义（`.schema.json` 归 dev-design / code-analyze）、MUST NOT 调 `archi_contract`（生成物的渲染输入只有接口定义，本相位没有可渲染的东西）。
  5. **范围单形态与契约资产清单（T11 / CA9 的锚）**——写 `### 涉及模块`（模块 FQN / 处理 / 预期 path / graph / doc / api 关联）+ 可选 `### 禁止修改模块`（模块 FQN + 原因），不写 `### 实现文件` / `### 测试文件` / `### 不要修改`（无第二形态可混写）；架构契约资产清单归 `design.md`。
  6. **测试范围不在 proposal**——不在本相位列测试文件。
  7. **自查**——写完用 `archi_check`（本相位命中矩阵）与 `archi_detail`（结构诊断）自查；**撤权后的自查边界**：`archi_check` 报出的 `entry` / `apis` / schema / doc 类问题属下游相位职责，本相位只处理拓扑类（缺元素 / 缺边 / `kind`）。
  8. **架构盘点与三面表**——先以 explore 代码锚点收敛架构切片：一次 `archi_resolve(files = 锚点)` 取归属（含无主）、依赖方向与一跳领域；无归属锚点（`coverage.unowned` / `gaps.unowned`）是候选新模块——显式标为新增并给 `kind` 与预期 `path`（嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；未定拓扑写入风险；模型已有元素时，新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用，MUST NOT 为其新建元素；`### 涉及模块` 按「模块 FQN / 处理 / 预期 path / graph / doc / api」列表；graph 与 doc 只对已确定部分落笔，api 只到键名级影响（不写接口定义）。全局视角 = `archi_resolve` 切片（必要时 `archi_detail` 取键名），MUST NOT 全量读取或逐元素取详情。
- **`dev-design-planner` / `code-analyze-planner`（登记与接触面相位）** SHALL 指示五件事：
  1. **登记定稿与源码文件范围**——`path` / `entry` / `relation.apis` / `relation.types` 按代码与磁盘事实定稿（`entry` 决定生成物落点、FQN 是接口定义的路径根、`apis` / `types` 的取值域是代码导出名与类型名）；**变更清单是源码文件范围的唯一权威**（implement / code-review 以它为准）。用 `archi_resolve` 一次把「涉及模块 + 禁止修改模块」展开为源码文件与契约资产落点；`archi_trace` 只读确认依赖方向与影响面（MUST NOT 借它补拓扑）；覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单，`### 禁止修改模块` 经模型覆盖翻译为文件、记录在 `### 禁止修改文件` 且 MUST NOT 入清单；proposal 模块与模型归属不一致时以模型归属重分组并说明。
  2. **接口定义与理由**——`archi_contract(action = "bootstrap")` 取双草稿 → 接口写 `.schema.json`（坏文本零落盘）、理由写模块文档（定稿）；**接口面留白（无对外约定）就写空 schema（`$defs {}` + `properties {}`），MUST NOT 编造导出**。本次新建 / 补登记的元素先 `archi_element` 登记，再写模块文档与接口定义；proposal 只写已声明元素初稿。
  3. **生成物**——`archi_contract(action = "generate")` 刷新生成物，MUST NOT 手改生成物；零产出是正常形态。
  4. **MUST NOT 改拓扑**——缺元素 / 缺边 / `kind` 错不是本相位可修的东西：停下并说明，由用户裁决 `backtrack` 回 proposal（或改用架构页会话）；MUST NOT 在本相位「顺手补个元素 / 连条边」。
  5. **自查**——`archi_check` 与 `archi_detail` 双查（`archi_check` 带 `elements` 范围缩小）；`code-analyze` 另加**执行前提**（见下条）。
- **`code-analyze-planner` 的执行前提**：该相位是 test-only 的契约作者，但**只做逆测绘与契约维护，不改实现**。故 SHALL 明写前提——「待分析模块的实现已就位（`path` 下有源文件、能通过既有测试）」；**前提不成立即停**：按缺陷类型 `backtrack` 或 `stop` 告知用户，MUST NOT 在前提不成立时扩大写权去补实现。门禁的 P3 家族（声明有、实现无）在该相位报 `error` 时，指向的正是「**实现还没到位**」而非相位内缺陷——该表述 MUST NOT 被写成「本相位可以改实现」。
- **设计顺序（跨相位）**：`proposal` 先边界与依赖（拓扑）；`dev-design` / `code-analyze` 再定接触面（接口键）、最后写理由（文档散文）。三段的先后 MUST NOT 倒置（先写理由再改接口会让文档反复重写）；单相位内部仍守「先接触面、后理由」。
- **`test-design-planner` 的契约资产核对**：该 md SHALL 说明 `archi_detail` 返回的**接口面**是**测试面的唯一来源**——有效契约时把每个操作与每个具名类型（纯引用除外）作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块 FQN**；测试范围 SHALL 以 proposal 的 `### 涉及模块` 为上限。并 SHALL 明写七件事：① **接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代它**；② 设计期只判**契约面覆盖**这一个静态事实，**覆盖率归因 MUST NOT 写进 `test-design.md`**；③ **章节粒度**——入口已声明的模块恰一个模块级章节（MUST NOT 按源文件拆章，模块内文件不得另立文件级章节），入口未声明或明说无入口才按源文件出章节；④ **契约资产核对**——读 `design.md` 变更清单中的架构契约资产（模块文档 / 接口定义 / 模型声明）；必须先在盘，缺失时在 `## 不可测试项` 如实记录，MUST NOT 以「由桌面端检查工具承接」一类措辞转交；⑤ **契约与 `design.md` 一致性核对**——`design.md` 的公共 API / 类型新增或修改条目必须能在接口定义找到对应 op / 具名类型，否则在 `## 不可测试项` 点名登记（评估 T14 判 fail）；接口定义留白时 `design.md` 明写留白与原因，用例条件取 `design.md` 与 spec；⑥ **`## 间接覆盖`**——内部文件不生成直接用例，登记到映射表；⑦ **测试文件清单唯一表达**——章节标题右侧就是测试文件清单，修改既有测试文件也必须出现在章节右侧，MUST NOT 另立 `## 测试文件` 表。该 md MUST NOT 复述 `$defs` / `x-function` / `$ref` 等接口字段名。
- **清单 ID 序的消费面**：`test-design-evaluator` 的 Check List 由 T1–T11 扩为 T1–T14，而 `finish_step` evaluator 形态的 `id.enum` SHALL 仍由 `checklist_entries(prompt)` 派生（单源，见 `desktop-change-orchestration`「checklist 项标题的搬运与权威校验」）——故测试面中硬编码清单 ID 序的既有守卫 SHALL **同批随动**为 `T1`…`T14`；**断言语义 MUST NOT 改变**（仍逐值且有序；用例名、八相位结构、其余七个相位的期望序、语料份数断言与同用例的 `id.enum` 对拍段逐字不变）。MUST NOT 为清单在 orchestration 或测试面另立副本。
- **test-gen 清单 ID 序**：`test-gen-evaluator` 的 Check List 由 G1–G8 扩为 G1–G9；`phase_table_test.rs` 的项数与 ID 序守卫与 `finish_test.rs` 的期望 ID 序 SHALL 同批随动为 `G1`…`G9`，断言语义与其余相位不变。
- **`test-design-evaluator` 的 T11**：T11「架构契约资产已落盘」的对象 SHALL 为 `design.md` 变更清单中的架构契约资产（模块文档 / 接口定义 / 架构模型声明）；「由桌面端检查工具承接」不构成落地证据。T1–T10 既有判据逐字保留。
- **清单 ID 序的消费面（T1–T13）**：`test-design-evaluator` 的 Check List 由 T1–T11 扩为 T1–T13（两条新判据见「测试单元粒度与测试文件落点由契约面与入口共同决定」），而 `finish_step` evaluator 形态的 `id.enum` SHALL 仍由 `checklist_entries(prompt)` 派生——故测试面中硬编码清单 ID 序的既有守卫 SHALL **同批随动**为 `T1`…`T13`；**断言语义 MUST NOT 改变**。MUST NOT 为清单另立副本，MUST NOT 把 T12 / T13 / T14 硬编码进 `finish.rs` 的派生逻辑；漏登任何一处守卫即测试红。
- **`implementation-generator` 的契约纪律句**：① **不改契约**（接口定义与模块文档受相位锁保护，改了会被拒，校验失败时守住「坏文本零落盘」）；② **生成物新鲜度自查**（改完代码用 `archi_check` 自查，本相位无 `archi_contract`，据响应指路转告用户）；③ **两条出路**（契约对就**改代码追上它**；契约确实不可实现或写错，就停下来说明冲突，由用户裁决）；④ **继承生成物类型**（先整读 `.i.*`，类型以它为准，MUST NOT 重复声明同名类型）。
- **`code-analyze-evaluator` 的 CA9 与 `code-review-evaluator` 的 C11**：CA9 核对接口定义在盘（留白空 schema 也算在盘）与模型已声明接口面；C11 判「契约声明的行为在代码中已实现」，名字存在性不归本条、无契约面记 pass 并注明、覆盖面只到本次变更涉及的模块；C11 的接口面读数经 `archi_detail`（原 `archi_module`）。
- **其余 md 的写入约束按产物风险分档**：① 产出代码 / 测试的生成相位各含一句「**架构模型已锁**」并只述禁令；② 评估者 md 各含只读声明；③ 设计相位（`proposal` / `code-analyze` / `test-design`）的修改范围由产物清单与输出节明确，无需复述模型锁定句。锁定句若在场 MUST 为中文措辞且 MUST NOT 含 ASCII 子串 `archi`，MUST NOT 指示任何路由 / 落账工具调用（evaluator md 仍 MUST 保持零 `backtrack` 字样），且 MUST NOT 携带其他相位的落地指路——**写权归属与回退目标知识只在决策 prompt 承载**。
- **两半的落点**：写权指示与锁定表述 MUST 按同一张 `(phase, role)` 白名单落地（`proposal` / `dev-design` / `code-analyze` 的 executor 为写权侧，其余全部为锁定侧）。写权侧提及**写工具**；锁定侧 MUST NOT 提及任何 archi 工具名（例外是命中矩阵的角色 md：`implementation-generator` 命中 `archi_detail` / `archi_resolve` / `archi_check`、`code-review-evaluator` 命中 `archi_detail` + `archi_resolve`、`code-analyze-evaluator` 命中 `archi_detail` + `archi_search` + `archi_resolve`，三者 MUST NOT 提及 `archi_contract`）。

#### Scenario: 只引桌面七工具与矩阵命中的 archi 工具

- **WHEN** 审查 14 个 md 的工具引用
- **THEN** 通用工具仅出现 read / grep / glob / ls / write / edit / bash 七项，无任何 `__MCP:*` 调用
- **AND** archi 工具只出现在矩阵命中该工具的角色 md 内（`proposal-planner` → `detail` / `search` / `resolve` / `check` / `element` / `relation`——**零 `archi_contract` / 零 `archi_trace`**；`dev-design-planner` 与 `code-analyze-planner` → 全八名；`dev-design-evaluator` / `code-analyze-evaluator` → `detail` / `search` / `resolve`；`test-design-planner` → `search` / `detail` / `resolve`；`implementation-generator` → `detail` / `resolve` / `check`；`code-review-evaluator` → `detail` + `resolve`；`acceptance-evaluator` 零 archi 工具字样），其余 md 零 archi 工具字样（含 `archi_contract` 与两写工具零命中）；`archi_module` / `archi_drift` / `archi_api` / `archi_scaffold` / `archi_generate` 十四份内零命中
- **AND** 无插件侧 `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 片段注入标记

#### Scenario: archi 工具只给工具名与用途

- **WHEN** 读取命中角色的 md 内 archi 工具表述
- **THEN** 只含工具名与「何时用」的用途标注（发现 / 定位 / 坐标 / 拓扑与影响面 / 判定 / 契约产物 / 元素写 / 关系写）；不含工具响应字段 / 参数结构 / 返回形状 / 路径键（`modelFile`、`modelLine`、`contractPath`、`schemaPath`、`generatedPath`、`assets.interface`、`$defs`、`x-function`、`fileHash`、`region`、`frontier` 等零命中——`coverage` / `gaps` 是全局视角句的指定读数，不属此列）；不含具体路径模板、不含教模型拼架构域目录字面路径的措辞、不含字段形态长表

#### Scenario: implementation-generator 契约纪律句反转

- **WHEN** 读取 `implementation-generator.md`
- **THEN** 含「不改契约（受相位锁）」「用 `archi_check` 自查生成物新鲜度与契约判据」「两条出路（改代码追上契约 / 停下述冲突由用户裁决）」三要素，并含**第四要素「继承生成物类型」**（本模块若已有生成物、先整读它、类型以它为准、MUST NOT 重复声明同名类型「会 `E0428`」、`impl` 写在本模块手写文件）；对「同批同步接口定义」「生成物过期用既有命令重生成」两类正句零命中；其 archi 工具集合仍为 `archi_detail` / `archi_resolve` / `archi_check` 三名（不新增 `archi_contract`）；零工具响应字段复述（`artifacts` / `apiErrors` 等）

#### Scenario: 写权相位指示写面与自查

- **WHEN** 读取 `proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md`
- **THEN** 三者均含写工具句（点名 `archi_element` / `archi_relation` 为写面、「工具表达不了的才手改」的边界）与自查句（`archi_check` / `archi_detail`）；`proposal-planner` 另含「只为已确定元素落笔」一句；三者均零字段形态长表、零架构域路径模板；三者 MUST NOT 再出现「无专用写工具」一类已失效的绝对表述，亦 MUST NOT 出现「重排文件」一类把整份文件排序推给 agent 的表述

#### Scenario: test-design-planner 读接口定义而非 grep 源码

- **WHEN** 读取 `test-design-planner.md`
- **THEN** 含 `archi_detail` 的两句用法：**测试面的唯一来源**（每个操作与每个具名类型（纯引用除外）⇒ `#### 待测功能`；入口已声明的模块级章节左侧写模块 FQN）与「接口定义是手写真相、MUST NOT 用 grep 源码导出替代它」的边界句；另含「设计期只判契约面覆盖」「覆盖率归因 MUST NOT 进 `test-design.md`」「用例条件取 `design.md` 与 spec」三句；「不得 grep 源文件导出声明或虚构条目」的既有禁令逐字仍在场；`$defs` / `x-function` / `$ref` 等接口字段名零命中；`archi_module` 零命中

#### Scenario: 有契约面时按模块根分章并派生待测功能

- **WHEN** 读取 `test-design-planner.md` 与 `test-design-evaluator.md`，对照某有契约面模块的 `test-design.md`
- **THEN** 三级标题形如 `[模块 FQN] -> [测试文件路径]`（入口已声明的模块恰一个章节，MUST NOT 按源文件拆章）；`#### 待测功能` 的条目与接口面的每个操作 / 每个具名类型**一一对应**；evaluator 的 Check List 含 T8-U1、T2、T10、T11、T12、T13 与 T14；`test-design.md` 全文零覆盖率归因字样

#### Scenario: 测试设计前架构契约资产已落盘

- **WHEN** 读取 `design.md` 变更清单、`test-design.md` 的 `## 不可测试项` 与 `test-design-evaluator.md` 的 T11
- **THEN** 对应契约资产（模块文档 / 接口定义 / 模型声明）逐条有落盘判据；T11 明确生成物（索引与 `.i.*`）与源码文件不归本条
- **AND** `test-design.md` 以「由桌面端检查工具承接」转交契约资产不构成落地证据（T11 fail），planner 在资产缺失时如实记录于 `## 不可测试项`

#### Scenario: 清单 ID 序的两处守卫同批随动

- **WHEN** 读取 `test-design-evaluator.md` 的 `## Check List`、`finish_step` evaluator 形态参数面的 `id.enum`，以及测试面两处清单守卫
- **THEN** 清单为 T1–T14；`id.enum` 逐值有序等于 `checklist_entries` 的 ID 序（`finish.rs` 零 diff、零第二份清单副本）
- **AND** `.../workflow/src/write/phase_table_test.rs` 的 `evaluator语料逐份项数与id序列守卫` 与 `.../core/orchestration/src/finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料` **同批**随动；两处的断言语义、用例名、其余七个相位的期望序与语料份数断言逐字不变

#### Scenario: code-review C11 只判语义一致性

- **WHEN** 读取 `code-review-evaluator.md`
- **THEN** 工具行含 `archi_detail` 与 `archi_resolve`（且**零 `archi_check`**：C1–C11 无一引用生成物差异）；Check List 含 C11，其判断依据只锚「契约声明的行为在代码中是否落实」，并写明三条边界（名字存在性归机器门禁 / 无契约面按 `archi_detail` 的接口面判读记 pass 并注明 / 覆盖面只到本次变更涉及的模块）；零「与 C3 的分工」类元规则、零接口判据字段名复述、零落账与路由指令

#### Scenario: 静态脚本外置声明（实现 / 测试相位）

- **WHEN** 读取 `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` 四份 md 中对静态检查 / 测试执行等机械步骤的表述
- **THEN** 含「由桌面端执行、agent 内不重复执行」类说明
- **AND** 设计相位（`proposal` / `dev-design` / `code-analyze` / `test-design`）的 md 无需复述该声明
- **AND** acceptance 的构建 / 运行 / 测试动作以「验收手段」定位与上述门禁区分，不构成重复执行门禁

#### Scenario: 其余十一份写入约束按产物分档且不越权

- **WHEN** 逐份读取其余 11 个 md
- **THEN** 8 份 evaluator md 各含只读声明；`implementation-generator` / `test-gen-generator` 各含「架构模型已锁」禁令；锁定句若在场为中文措辞、零 ASCII `archi` 字样、零其他相位 id / 落地指路；8 份 evaluator md 仍零 `backtrack` / `phase_log` / `phase_next` 字样；未命中工具面的 md 零 archi 工具名

#### Scenario: 角色 md 零跨相位落地指路

- **WHEN** 逐份读取 14 个角色 md
- **THEN** 不出现其他相位的落地指路；零 `backtrack` 等路由工具名；写权归属与回退目标知识只出现在决策 prompt——**唯一例外**是本 delta 明文要求的「MUST NOT 改拓扑 ⇒ 回 proposal」（写权归属句，不是路由指令；出现在两份登记相位的 md 内且不含路由工具名）

#### Scenario: code-analyze 承担 test-only 契约维护

- **WHEN** 读取 `code-analyze-planner.md` / `code-analyze-evaluator.md` 与 `TEST_ONLY_TABLE` 的 code-analyze 步序列
- **THEN** planner 含写权句与契约落盘责任（工具面与 dev-design 同式：`archi_contract` 起草、`archi_element` 声明接口面、`archi_contract` 刷新生成物、文档不列接口）；evaluator 含 CA9「接口协议已落盘」；步序列为 `Executor → ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → Evaluator`

#### Scenario: 拓扑 / 登记两段 handoff 可指认

- **WHEN** 读取 `proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md`
- **THEN** 三份都含「拓扑 / 登记」的分层表述与判据句（该字段的值能否从代码或磁盘事实读出）；`proposal-planner` 含「拓扑定稿 + 登记预测 + 文档初稿」与两条禁令（MUST NOT 写接口定义 / MUST NOT 调 `archi_contract`）与自查边界（只处理拓扑类问题）；`dev-design-planner` / `code-analyze-planner` 含「登记定稿 + 接口定义 + 模块文档 + 生成物」与「MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal）」；三份均零字段形态长表、零架构域路径模板、零工具响应字段复述

#### Scenario: proposal 范围单形态与契约资产归属

- **WHEN** 读取 `proposal-planner.md`、`proposal-evaluator.md`、`test-design-evaluator.md` 与 `dev-design-evaluator.md`
- **THEN** proposal 的范围只有单形态（无二选一、无第二形态可混写）：写 `### 涉及模块` + 可选 `### 禁止修改模块`，不写 `### 实现文件` / `### 测试文件` / `### 不要修改`，契约资产清单归 `design.md`；proposal-evaluator R2 判「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；T11 / CA9 读 `design.md` 变更清单

#### Scenario: proposal 架构盘点与三面表

- **WHEN** 读取 `proposal-planner.md`
- **THEN** 含架构盘点流程（**一次 `archi_resolve(files = 锚点)` 取切片** → 需要时 `archi_detail` 取键名 → `archi_search` 补发现）与 `### 涉及模块` 的 graph / doc / api 三面列；无归属锚点（`coverage.unowned` / `gaps.unowned`）是候选新模块——显式标为新增并给 `kind` 与预期 `path`（模型为空时全部锚点皆如此）、未定拓扑写入风险（对「`model.elements` 为 0 或 `withPath` 为 0 即 legacy」的旧判据零命中）；graph 与 doc 只对已确定部分落笔、api 只到键名级影响（不写接口定义）；含「全局视角…MUST NOT 全量读取或逐元素取详情」；零架构域路径模板、零工具响应字段复述

#### Scenario: 测试文件由 test-design 章节定义

- **WHEN** 读取 `test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md`
- **THEN** `### <左侧> -> <测试文件>` 章节标题右侧是测试文件清单的唯一表达；修改既有测试文件也必须出现在章节右侧。test-gen 按章节右侧落点生成 / 核对，G1–G9 不变；code-review 不检查测试文件范围

#### Scenario: code-analyze 的执行前提

- **WHEN** 读取 `code-analyze-planner.md`
- **THEN** 含「待分析模块的实现已就位（`path` 下有源文件、能通过既有测试）」这一前提句与「前提不成立即停（`backtrack` 或 `stop` 告知用户，MUST NOT 扩大写权去补实现）」；含「P3 的 `error` 指向实现未到位」的边界句；写权与工具面仍与 `dev-design-planner` 同式

#### Scenario: 写权相位的自查与生成物纪律

- **WHEN** 读取三份 planner md 的自查段
- **THEN** `proposal-planner` 的自查只承诺拓扑类处置（`archi_check` + `archi_detail`），并明写「`entry` / `apis` / schema / doc 类问题属下游职责」；两份登记相位含 `archi_check` / `archi_detail` 双查与「生成物过期调 `archi_contract`、MUST NOT 手改生成物、零产出是正常形态」

#### Scenario: 矩阵判据对象名 ⊆ FixScope 名字集

- **WHEN** 取本 requirement 的写权矩阵两列中**作为判据对象出现**的名字，与 `drift/report.rs` 的 `FixScope::ALL` 的 `as_str` 集合逐名比对
- **THEN** 每个判据对象名都能在九个名字里指到同一个；矩阵里不出现九个名字之外的判据对象名（`desc` / `summary` / `metadata` 按下一 scenario 标为零判据对象、不计入）
- **AND** 两列判据对象名的**并集恰等于九值**（零遗漏、零多余）

#### Scenario: 三个自由文本字段标明零判据

- **WHEN** 读矩阵的拓扑列
- **THEN** `desc` / `summary` / `metadata` 三项出现且被明写为「零判据对象、不入 `FixScope`」；`FixScope::ALL` 的 `as_str` 集合里三项零命中（反向断言）；矩阵旁注不出现「等」一类开放式收尾

#### Scenario: 矩阵不表达相位

- **WHEN** 审查 `FixScope` / `FixTarget` 的全部取值与 `layer()` 实现，以及矩阵两列的行文
- **THEN** 零相位名（`proposal` / `dev-design` / `code-analyze` / `implement` 逐一零命中）、`layer()` 只返两值

#### Scenario: 与骨架措辞的三层锚点

- **WHEN** 同时取矩阵两列、三份 planner md 的判据句、知识骨架的「拓扑与登记两层」段与 `FixScope::ALL`
- **THEN** 四处的判据句是同一句（「该字段的值能不能从代码或磁盘事实里读出来」）；骨架的七个字段族与 `FixScope` 的七个字段值一一可指，`Schema` / `Doc` 两值在骨架的「三资产分工」段可指认，骨架多出的 `desc` / `summary` / `metadata` 在枚举内零对应；三份 planner md 的判据句字节不变

### Requirement: `design.md` 的模块层级与归属对齐

`dev-design-planner.md` 与 `code-analyze-planner.md` SHALL 要求 `design.md` 的变更清单在**文件清单之上加一级模块分组**；分组 SHALL 对齐架构模型的归属读数——分组是**登记层**事实（登记磁盘上已有的分组，判定归 `path`），MUST NOT 是设计者的裁量空间。每个分组 SHALL 为 `### 模块 <FQN>` 三级标题（FQN 是身份与对齐键），其下至少写三项：

| 字段 | 回答 | 取值 |
|---|---|---|
| `入口` | 实现从哪进 / 测试文件放哪 | 模型声明的入口（单值；**仅当已声明时写出**） |
| `覆盖` | 这个文件归谁 | 模型声明的覆盖范围（可多条） |
| `修改意图` | 本次对模块做什么 | **四值封闭**：`新增行为` / `修改行为` / `纯重构` / `内部实现` |

- `修改意图` 的四值 MUST 封闭（开放取值即把「无测试变更」的判断推回人）；`纯重构` / `内部实现` 均表示公开面不变。
- `dev-design-planner` SHALL 保留「新增文件 / 修改文件」子表、`code-analyze-planner` SHALL 保留「被测文件」子表，两者**同形**（同一组字段名与顺序；差异只在子表语义）；子表 MUST NOT 新增「测试单元」列——粒度由 `test-design` 判，`design.md` 只登记归属与意图。
- **无归属**：不属于任何模块分组的文件 SHALL 单列 `### 无归属` 段，每条 MUST 写原因；允许两类（不在任何模块的覆盖范围内 / 落在两个元素范围重叠处——范围重叠只到 `warn`，重叠形态的模型能存在，这类文件确实可能有两解），禁止两类（模块覆盖范围之内的实现文件——应留在模块分组内做补充测试；为图省事而拆出的文件）。
- 模型已声明入口的模块 MUST 写出该入口；未声明 MUST NOT 编造（含「按语言约定推定默认入口」一类补法）——未声明的后果（测试降级为文件级）交由「测试单元粒度与测试文件落点由契约面与入口共同决定」承接。
- 判据：`dev-design-evaluator` 的 D10 与 `code-analyze-evaluator` 的 CA2 SHALL 各增补四条归属判据——① 每个变更文件恰在一个模块分组或无归属；② 分组与归属读数一致（MUST NOT 把覆盖内的文件塞进无归属，也 MUST NOT 把覆盖外的文件挂进模块）；③ 无归属逐条写原因；④ 模型已声明入口的模块必须写出该字段。两条另 SHALL 含契约一致性判据：本次修改意图为行为变化的模块，`design.md` 的公共 API / 类型新增或修改条目必须与接口定义一致（同名 / 同签名 / 同类型）；接口定义留白时 `design.md` 必须明写留白与原因。两条的变更清单覆盖判据 SHALL 覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单，禁止修改模块翻译文件记录在 `### 禁止修改文件` 且不入清单。两份 evaluator 的既有判据（D1–D9 / CA1、CA3–CA9）逐字保留。

#### Scenario: 模块分组的三要素与「无测试单元列」禁令

- **WHEN** 读取 `dev-design-planner.md` / `code-analyze-planner.md` 的变更清单条款
- **THEN** 两份都含 `### 模块 <FQN>` 的分组形态与 `入口` / `覆盖` / `修改意图` 三字段，`修改意图` 四值封闭且含「公开面不变」两个值
- **AND** 两份都含「子表 MUST NOT 新增『测试单元』列」的禁令（粒度由 `test-design` 判）
- **AND** 两份的字段名与顺序逐字一致（差异只在文件子表的语义）

#### Scenario: 无归属的两类允许与两类禁止

- **WHEN** 某变更文件既不落在任何模块的覆盖范围内，又不在范围重叠处
- **THEN** 它 SHALL 进 `### 无归属` 段；落在模块覆盖范围内的实现文件 MUST NOT 进无归属（应留在模块分组做补充测试）
- **AND** 每条无归属记录 MUST 写原因；「为图省事而拆出」不构成原因

#### Scenario: 入口未声明时不编造

- **WHEN** 某模块的模型声明里没有入口（含显式「无入口」的模块）
- **THEN** `design.md` MUST NOT 写出推定的入口路径（含「按语言约定补默认入口」一类写法）
- **AND** 该模块的测试降级（文件级、无模块级章节）由测试单元的粒度映射承接，`design.md` 不提前判粒度

#### Scenario: D10 / CA2 的归属判据

- **WHEN** 读取 `dev-design-evaluator.md` 的 D10 与 `code-analyze-evaluator.md` 的 CA2
- **THEN** 两条各含四条归属判据（每文件恰一模块或无归属 / 分组与归属读数一致 / 无归属写原因 / 已声明入口必须写出）
- **AND** 两条另含契约一致性判据（`design.md` 的公共 API / 类型新增或修改条目与接口定义一致；留白时 `design.md` 明写留白与原因）
- **AND** 两条的覆盖判据覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单，禁止修改模块翻译文件记录且不入清单
- **AND** D1–D9 与 CA1、CA3–CA9 逐字保留；两份 evaluator 零字段形态长表、零架构域路径模板

### Requirement: 测试单元粒度与测试文件落点由契约面与入口共同决定

`test-design-planner.md` SHALL 以**两个正交判据**确定每个分组的测试单元：**入口决定「测试单元、测试文件放哪、能不能做模块级」**，**契约面决定「测什么」**；只看其一 MUST NOT 判出完整的模块级测试。测试面 SHALL 按「有效契约 > `design.md` 公共 API 表 > 空章节框架」递降；**用例条件（行为 / 场景 / 异常 / 边界）取 `design.md` 与 spec**，MUST NOT 用接口定义替代行为来源。映射 SHALL 为：

| `design.md` 分组 | 契约面 / 意图 | 测试单元 | 测试面 | 测试文件落点 |
|---|---|---|---|---|
| 模块（入口已声明） | 有效契约 | 模块级 | 接口定义的 op / 具名类型 | 入口同级 |
| 模块（入口已声明） | 无有效契约但有公共 API 表 | 模块级 | `design.md` 的公共 API | 入口同级 |
| 模块（入口已声明） | 无有效契约也无公共 API 表 | 模块级（空章节框架） | — | 入口同级 |
| 模块（入口声明为「无入口」） | 任意 | 文件级（降级） | 契约面 / `design.md` API / 文件公开导出 | 按文件约定 |
| 模块（**入口未声明**） | 任意 | 文件级（被迫降级） | 契约面 / `design.md` API / 文件公开导出 | 按文件约定 |
| 模块 | 纯重构 / 内部实现（公开面不变） | 无测试变更 | 既有测试 | — |
| 无归属 | — | 文件级（降级） | 文件公开导出 | 按文件约定 |

- **入口已声明的模块恰一个模块级章节**：MUST NOT 按源文件拆章；模块内文件（含元素内文件、无独立入口的文件）MUST NOT 另立文件级章节。内部文件的行为由模块级用例经入口间接覆盖，或保留既有测试；本次修改 / 新增的内部文件 SHALL 登记到 `## 间接覆盖` 表（列：`模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据`），不生成直接用例。该表是设计期映射，不是覆盖率归因。
- **测试范围输入**：proposal 的 `### 涉及模块`、`design.md` 的接口改动、`design.md` 的独立文件设计；章节标题 `### <左侧> -> <测试文件>` 是测试文件清单的唯一表达，修改既有测试文件也必须出现在章节右侧，MUST NOT 另立 `## 测试文件` 表。
- **有效契约** SHALL 指接口定义可解析且有 op 或具名类型；`unreadable`（不可解析）或 AC 要求接口协议而接口定义缺失 ⇒ 记 `## 不可测试项`，MUST NOT 静默降级（T11 仍判 fail）。
- **契约与 `design.md` 一致性**：有效契约时，`design.md` 的「公共函数 / API」与「类型定义」中标记为新增 / 修改的条目必须都能在接口定义里找到对应 op / 具名类型；接口定义里本次新增 / 修改的条目必须在 `design.md` 有说明。不一致 ⇒ 在 `## 不可测试项` 点名两侧条目与出处，测试面以 `design.md` 的现行设计为准（协议待同步），T14 fail；MUST NOT 用落后的一方静默生成用例。接口定义为空 / 缺失 ⇒ 测试面退回 `design.md` 公共 API 表，`## 不可测试项` 登记契约缺口，T14 pass（降级）。
- **落点**：模块级测试文件 SHALL 由入口派生——`<入口目录>/<入口主干><测试后缀>`；命名 SHALL 至少覆盖 `lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx` 三例；`main.rs` 例外（无库目标 ⇒ 内联 `#[cfg(test)]` 或记 `## 不可测试项`）。入口已声明但尚未落盘（契约先行）仍按声明路径派生落点。
- **入口未声明（含显式「无入口」）** ⇒ MUST NOT 出模块级章节；测试面按有效契约 > `design.md` 公共 API 表 > 文件公开导出递降，落点按文件约定。planner SHALL 记「建议补入口」——降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明（写权不在本相位）。
- **「无测试变更」不能是空白产物**：SHALL 写清 `design.md` 的意图、公开面未变的证据、保留的既有测试；判据是**公开面是否变化**，不是意图字段的字面或 commit 措辞——公开面变化时仍 MUST 更新测试。
- **test-only 补测例外**：验收标准明确要求为既有公开面补测时，不适用「无测试变更」；按入口已声明的模块级补测（测试面取有效契约 > `design.md` 公共 API 表），内部文件仍不另立章节。
- **取数面只到接口定义**：测试面 SHALL 取接口定义（与该模块的源公开导出）；生成物（`.i.*`）与任何生成物读数 MUST NOT 进入 `test-design` 的取数面（生成物归 `test-gen` 相位，那时入口已落盘）。
- **字段名纪律**：两份 `test-design` md SHALL 用「入口」表述，MUST NOT 出现 `entry` / `resolvedEntry` 等字段名（不复述工具响应字段）。
- **判据增量**：`test-design-evaluator` 的 Check List SHALL 为 T1–T14——T2 的「被测文件或模块」列与 `###` 左侧双向一致且**左侧按粒度判**，内部文件不在 heading 中是预期（由 `## 间接覆盖` 核对）；T8-U1 的左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）；T12 改为「本次有测试变更、入口已声明的模块恰一个模块级章节，模块内文件不得另立文件级章节」；T13 落点由入口派生、入口未声明时 MUST NOT 出模块级章节；T14 为 `design.md` 与接口协议一致性；T1–T11 逐字保留，T11 的语义（契约资产落盘）不变；T5 / T6 / T8-U6 承接 `## 间接覆盖` 与内部文件不要求直接单元。

#### Scenario: 入口已声明且有效契约 ⇒ 模块级单章节

- **WHEN** 某模块有可解析且含 op / 具名类型的接口定义，且模型已声明入口
- **THEN** `test-design.md` 恰有一个 `[模块 FQN] -> [入口同级的测试文件]` 章节，`#### 待测功能` 与该接口定义的每个操作 / 每个具名类型（纯引用除外）一一对应
- **AND** T12 与 T13 均 pass；T8-U1 判该章节左侧为模块 FQN

#### Scenario: 入口已声明但契约留白 ⇒ 仍单章节，不拆文件级

- **WHEN** 某模块入口已声明，但接口定义为空（0 op / 0 具名类型）或缺失，`design.md` 有公共 API 表
- **THEN** `test-design.md` 仍恰一个模块级章节，测试面取 `design.md` 公共 API 表；模块内文件 MUST NOT 另立文件级章节或生成直接用例
- **AND** `## 不可测试项` 登记契约缺口；T14 pass（降级）；T12 pass

#### Scenario: 入口未声明 / 明说无入口 ⇒ 被迫降级为文件级

- **WHEN** 某模块未声明入口，或显式 `无入口`
- **THEN** 章节按源文件出（文件级），测试面按有效契约 > `design.md` 公共 API 表 > 文件公开导出递降，落点按文件约定
- **AND** MUST NOT 出模块级章节（T13 判据），产物记「建议补入口」
- **AND** evaluator MUST NOT 因降级判 fail（降级是合法读数，不是缺陷）

#### Scenario: 内部文件只做间接覆盖

- **WHEN** 某入口已声明模块本次修改 / 新增了内部文件（导出不在测试面内、无独立入口）
- **THEN** 该文件不出 `###` 章节、不出 `#### 待测功能` / `#### 用例`；它登记在 `## 间接覆盖` 表并映射到覆盖它的模块级用例与依据（模块文档 / `design.md` / 入口实现调用链）
- **AND** 本次未修改 / 未新增的既有内部文件不登记；既有测试文件保留即可

#### Scenario: 契约与 design.md 不一致 ⇒ T14 fail

- **WHEN** 接口协议非空，但 `design.md` 的公共 API / 类型新增或修改条目在接口协议里找不到对应项（或反之）
- **THEN** planner 在 `## 不可测试项` 点名两侧条目与出处，测试面按 `design.md` 现行设计；T14 判 fail
- **AND** 决策步按「架构契约资产缺失 / 不一致的归因」回溯契约写权相位，MUST NOT 用落后协议继续生成测试

#### Scenario: 契约留白 ⇒ 降级而非 fail

- **WHEN** 接口定义为空 / 缺失，`design.md` 有公共 API 表
- **THEN** 测试面退回 `design.md` 公共 API 表，`## 不可测试项` 登记缺口；T14 pass
- **AND** T11 仍按契约资产是否在盘判；缺资产且 AC 要求接口协议时仍 fail

#### Scenario: 纯重构的「无测试变更」需要证据

- **WHEN** `design.md` 把某模块标为 `纯重构` 或 `内部实现`
- **THEN** `test-design.md` 写清 design 意图、公开面未变的证据、保留的既有测试三件事，MUST NOT 只留空白或一句「无测试变更」
- **AND** 公开面实际变化时仍 MUST 更新测试（判据是公开面，不是意图字段的字面）

#### Scenario: test-only 补测不按「无测试变更」跳过

- **WHEN** proposal 的测试范围 / 验收标准明确要求为既有公开面补测，且 `design.md` 的修改意图为 `内部实现`
- **THEN** `test-design.md` 仍按入口已声明的模块级补测（测试面取有效契约 > `design.md` 公共 API 表），MUST NOT 以「无测试变更」跳过
- **AND** 模块内内部文件仍不另立文件级章节

#### Scenario: Rust 二进制入口的例外

- **WHEN** 模块的入口是 `main.rs`（无库目标）
- **THEN** 走内联 `#[cfg(test)]` 或记 `## 不可测试项`，MUST NOT 为凑落点新建库目标

#### Scenario: 不可测试项不静默降级

- **WHEN** 接口定义不可解析，或 AC 要求接口协议而接口定义不在盘
- **THEN** 该模块记 `## 不可测试项` 并写明原因，MUST NOT 用文件级或 `design.md` 的公共 API 降级冒充
- **AND** T11 仍判 fail（契约资产未落盘不因产物记了不可测试项而豁免）

#### Scenario: 判据与断言面

- **WHEN** 读取 `test-design-evaluator.md` 的 Check List 与两处测试面守卫（`phase_table_test.rs` 的断言面 / `orchestration/src/finish_test.rs` 的清单 ID 序守卫）
- **THEN** 清单含 `T1–T14` 口径、`| T12 |` / `| T13 |` / `| T14 |` 三行；T8-U1 含「左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）」，`左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径` 三串零命中
- **AND** 清单口径的**两处**测试面守卫同批随动：`phase_table_test.rs` 的 `evaluator语料逐份项数与id序列守卫`（14 项）与 `.../core/orchestration/src/finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料`（期望 ID 序 `T1`…`T14`）；两处断言语义（逐值且有序）与其余七个相位的期望序不变，`finish.rs` 零 diff
- **AND** planner 侧断言含 `入口已声明的模块恰一个模块级章节`、「入口未声明或明说无入口 ⇒ 降级写源文件路径」、「测试文件与入口同级」、`lib.rs → lib_test.rs` 与 `MUST NOT 另立文件级章节`；旧串 `有契约面 ⇒ 左侧写模块 FQN` / `有效契约且入口已声明` 零命中
- **AND** 两份 test-design md 的 `entry` / `resolvedEntry` 零命中，`test-design-evaluator` 仍整篇零 archi 工具名（矩阵外）

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Core.Workflow`（`packages/desktop/src-tauri/crates/core/workflow/`） | 9 份角色 prompt 去 legacy + 静态断言面随动 | `prompts/*.md`：26 行 `legacy` 全删、判据句删、无归属锚点改候选新模块、`coverage` 从禁用表移出；`phase_table_test.rs` 约 15 处 legacy 断言随动（:5346 换 / :5347 删 / :5356 换 / :5357 不动 / :6428 注释去「模式判定与」） |

### CLI: `packages/desktop/src-tauri/crates/core/workflow/src/prompts/*.md`（改 9 / 零改动 5）

| 文件 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` | 改 | 判据句删（D4）；「架构盘点（模块模式」→「架构盘点（」；无归属锚点改候选新模块（显式标为新增并给 `kind`，嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；「模型已有元素时…MUST NOT 新建元素」限定；23 / 40 行 legacy 正文删；41–44 的「模块模式下，」前缀去掉 |
| `proposal-evaluator.md` | 改 | R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；R11 去 legacy 形态 |
| `dev-design-planner.md` / `code-analyze-planner.md` | 改 | 22 / 24 行 legacy 分支删；49 / 61 行「无架构资产（legacy）不登记，按文件级范围执行」删 |
| `dev-design-evaluator.md` / `code-analyze-evaluator.md` | 改 | D10 / CA2 的 legacy 分支删（「两种模式下」改单形态） |
| `test-design-planner.md` / `test-design-evaluator.md` | 改 | 范围上限改 `### 涉及模块`；契约资产核对去 legacy 读法；T6 / T11 去 legacy |
| `code-review-evaluator.md` | 改 | 8 / 14 / 19 行「（legacy 文件模式的范围权威）」删；C8 / C9 去 legacy 分支（权威只剩 `design.md` 变更清单 / 禁止修改文件） |
| `implementation-generator.md` / `implementation-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` / `acceptance-evaluator.md` | 零改动 | 原本零 legacy 字样（不按模式分支） |

### Component: `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（改）

| 位置（explore §3.3 实测行） | 现断言 | 本 delta |
|---|---|---|
| `:5346` | `"架构盘点（模块模式"` | 换「架构盘点（」（去「模块模式」） |
| `:5347` | `` "`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy" `` | 删（D4） |
| `:5356` | `"无归属锚点、未定拓扑写入「风险」"` | 换新句定格（无归属锚点视为候选新模块 + 未定拓扑才写入「风险」） |
| `:5357` | 全局视角 needle | 不动 |
| `:5270` / `:5275` / `:5277` / `:5278` / `:5281–5282` / `:5320` / `:5329` 等约 15 处 legacy 断言 | legacy 句断言 | 随句删 / 改 |
| `:6428` 注释 | 「proposal-planner 模式判定与全局视角的设计指定读数」 | 去「模式判定与」 |
| 「实现文件」字样断言（5011 / 5019 / 5330 / 5561 / 5568 / 5641 / 5649 / 5832 / 5847 / 6350） | 逐条按语义分半 | 与 legacy 相关者随删 / 改，其余保留 |

### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `phase_table` | 返回文本变化 | 9 份 prompt 文本内容变更（装配式不变）；`checklist_entries` / `derive_verdict` 等其余 op 零变化 |
| `PhaseAgentSpec.prompt` 装配面 | 装配式零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；只改被装配文本内容 |
| 注入矩阵 / 工具面 | 零改动 | `(phase, role)` 白名单不变；`proposal-planner` 仍零 `archi_contract` / 零 `archi_trace` |
| DTO / IPC 绑定 | 零改动 | 零 DTO 变化 ⇒ 不需要 `bindings:export` |
