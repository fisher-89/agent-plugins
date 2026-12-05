# desktop-phase-prompts Specification（delta: proposal-test-file-granularity）

## Purpose

`proposal-planner` 的「变更范围 - 测试文件」从「按源文件的公开导出逐条铺开」改为**按模块计量、以该模块的接口协议为表述口**：一个模块计一处测试范围，其下源文件按 `模块 -> 文件` 二级从属，模块无接口定义时才退回按文件计；本相位只定范围粒度，不展开到操作 / 类型级。

- **只加告知、不加闸**：本 delta 不改 proposal 列文件的规则，不新增 evaluator 判据、不改 Check List、不加相位检查步——载体是一句 prompt 约束 + 一条静态断言。既有的「测试单元粒度与测试文件落点由契约面与入口共同决定」逐字保留（落点仍只归 `test-design`）。
- **三级词汇同构**：proposal 的 `模块 -> 文件`（本 delta）→ `design.md` 的模块分组（既有「`design.md` 的模块层级与归属对齐」）→ `test-design` 的模块级章节（既有「测试单元粒度与测试文件落点由契约面与入口共同决定」）。零新词，不新造词汇。
- **判据仍单点**：粒度判据（契约面 × 入口）只在 `test-design`；本 delta 只给计量单位与表述口，不复制映射表、不产出模块分组——故不与「`proposal.md` 只列文件、分组在 `design.md`」的历史裁决冲突。
- **计数漂移同批清零**：`proposal-planner` 段的「SHALL 指示五件事」实列 6 条（`openspec/specs/desktop-phase-prompts/spec.md:107`），插入一条后为「七件事」实列 7 条；`dev-design-planner` / `code-analyze-planner` 段的「五件事」实列 5 条（`spec.md:114`）**计数正确、MUST NOT 被顺手改**。
- **零仓内样本**：`openspec/changes/archive/*/workflow.json` 无 test-only 样本（requirement ×12、bug-fix ×1）⇒ 本 delta 的验收只能靠 prompt 静态断言；实跑观察进 proposal 的风险表，不设「取既有 change 重排演练」类 AC。

## MODIFIED Requirements

### Requirement: 桌面端特性适配（迁移是改写非搬运）

每个 md SHALL 适配桌面执行环境：只引用桌面七工具（read / grep / glob / ls / write / edit / bash）、**注入矩阵命中的 archi 工具**（五只读：`archi_module` / `archi_search` / `archi_api` / `archi_drift` / `archi_scaffold`；两模型写：`archi_element` / `archi_relation`；一生成物写：`archi_generate`——矩阵单源见 `desktop-archi-agent`「archi 工具面注入与 (phase, role) 矩阵」）与 cwd=workspace root；MUST NOT 携带插件 Agent / MCP 工具假设（`__MCP:spec_list__` / `__MCP:phase_log__` / `__MCP:workflow_files__` / `__MCP:test_detect_frameworks__` 等）；**静态脚本外置的声明按相位收窄**——产出代码 / 测试的 `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` 四份 md SHALL 明确**静态脚本由桌面端执行、agent 内不重复执行**，设计相位（proposal / dev-design / code-analyze / test-design）的 md 无需复述该声明。原文的「迁移」已完成且源侧文件已随插件退役删除——本条自此为**防回退护栏**：新增或改写 md MUST NOT 反向携带插件时代的工具 / 令牌假设。

**archi 工具引用纪律**：仅矩阵命中该工具的角色 md SHALL 提及它——

| 角色 md | 可提及的 archi 工具 |
|---|---|
| `proposal-planner` | `archi_module` + `archi_search` + **`archi_drift`** + `archi_scaffold` + `archi_element` + `archi_relation`（**零 `archi_api` / 零 `archi_generate`**：接口定义与生成物不在本相位写，见「模型写面按相位分流」） |
| `dev-design-planner` | `archi_module` + `archi_search` + `archi_api` + `archi_drift` + `archi_scaffold` + `archi_element` + `archi_relation` + `archi_generate` |
| `code-analyze-planner` | `archi_module` + `archi_search` + `archi_api` + `archi_drift` + `archi_scaffold` + `archi_element` + `archi_relation` + `archi_generate`（test-only 契约作者，工具面与 dev-design 同式） |
| `dev-design-evaluator` | `archi_module` + `archi_search` |
| `code-analyze-evaluator` | `archi_module` + `archi_search`（核对契约资产落盘与模型声明） |
| `test-design-planner` | `archi_search` + `archi_module` |
| `implementation-generator` | `archi_module` + `archi_api` + `archi_drift`（**零 `archi_generate`**：本相位不改契约，生成物恒新鲜） |
| `code-review-evaluator` | `archi_module` + `archi_api`（契约一致性判据 C11 取 `check` 的两轴读数） |
| `acceptance-evaluator` | 仅 `archi_module`（工具仍下发，prompt 侧不承诺） |

（`acceptance-evaluator` 的特殊口径：不点名任何 archi 工具——`archi_module` 仍由注入矩阵下发，prompt 侧不承诺）；未命中角色（`initialize` 相关、`test-gen`、`test-execution`、`archive` SpecSync，以及 `proposal-evaluator` / `test-design-evaluator` / `implementation-evaluator` / `test-gen-evaluator`）MUST NOT 提及任何 archi 工具——否则等于在 prompt 里许诺一个未下发的工具面（模型会尝试调用并被成员校验拒绝）。archi 工具的提及 SHALL 只给**工具名与何时用**（发现 / 定位 / 漂移读数 / 字段模板 / 接口面 / 元素写 / 关系写 / 生成物刷新）；**MUST NOT 复述工具响应字段、参数结构、返回形状或路径键**（`modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `assets.interface` / `fileHash` 等一律不进 prompt；`$defs` / `x-function` / `$ref` 只在 `test-design-evaluator` 的 T10 / T11 判据中作为 schema 字面词出现），MUST NOT 插值具体路径模板、MUST NOT 教模型拼架构域目录字面路径、MUST NOT 复述字段形态长表。

**模型写面按相位分流（本变更换面：拓扑 / 登记两段 handoff）**：

- **判据一句话**：`graph/model/*.toml` 一个文件两种身份——**拓扑**（真值来自人的决策）与**登记簿**（真值来自代码与磁盘事实）。**该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 这句 SHALL 同时是矩阵分栏与本能力「处置分界」的唯一判据（`layer()` 的派生依据同此句，映射表单源在 `desktop-archi-drift`「处置层派生单点」）。
- **矩阵（本变更换面：两列判据对象名的并集恰九值）**：

  | 拓扑（判据对象四项） | 登记簿（判据对象五项） |
  |---|---|
  | 元素存在 → `elementExists` · `kind` → `kind` · 父子层级 → `hierarchy` · 关系存在 + 方向 → `relation` | `path` → `path` · `entry` → `entry` · 关系名 `relation.apis` → `relationApis` · 接口定义 → `schema` · 模块文档 → `doc` |
  | `desc` / `summary` / `metadata`——**零判据对象、不入 `FixScope`**（自由文本；当前没有任何判据因它们产出报告条目，计入矩阵但**不计入判据对象名**） | —（登记面不出产自由文本字段） |

  - **两处口径**：① **两份契约资产在登记列**——接口定义（`.schema.json`）与模块文档（`.md`）不是模型字段，但真值与 `path` / `entry` / `apis` 同源（代码导出名与磁盘事实）、处置同段（登记相位可写、MUST NOT 改拓扑来迁就实现），故随登记列入表，`FixScope` 的 `Schema` / `Doc` 两值即它们（旧矩阵的登记列只写 `path` / `entry` / `relation.apis`，漏了这两份资产）。② **三个自由文本字段不入枚举**——`desc` / `summary` / `metadata` 是真拓扑字段，但**零判据**：矩阵 SHALL 就地为它们写明「零判据对象、不入 `FixScope`」，MUST NOT 为「凑齐矩阵」把它们塞进枚举；将来某条判据点名它们时，与「新增 `kind` ⇒ `match` 编译期红」同批扩。
- **对象清单同一份（本变更新增约束）**：矩阵两列中**作为判据对象出现的名字** MUST ⊆ `FixScope` 的九值名字集（`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`），且两列的**并集恰为该九值**（零遗漏、零多余）；矩阵是 prose、MUST NOT 被代码化（它带工具面，代码化会牵动相位表与 prompt 生成）——约束只落在「判据对象名不许出现枚举外的对象，三个自由文本字段必须带零判据括注」。
- **矩阵 MUST NOT 表达相位（本变更新增约束）**：两列零相位名（`proposal` / `dev-design` / `code-analyze` / `implement` 逐一零命中）；`FixScope` / `FixTarget` 只有两层。写权「谁在哪个相位能写」与回退目标知识仍只由三份 planner md 与决策 prompt 承载——给枚举加相位维度即等于把相位表复制进判据面。
- **三层锚点环闭合（本变更新增）**：矩阵（本能力）→ 三份 planner md 与知识骨架的措辞（判据同一句）→ `FixScope` 的九值 → `FIX_HINT` 的两段。任一环改动都必须让其余环的机械断言同批更新：矩阵的判据对象名由本 requirement 的 scenario 对拍，骨架与枚举的对应由 `archi_knowledge_test.rs` 的可指对应断言守护（映射表单源同上）。
- **`proposal-planner`（拓扑相位）** SHALL 指示七件事：
  1. **拓扑定稿**——元素与边经 `archi_element` / `archi_relation` 维护（参数面即字段清单、坏文本零落盘；工具表达不了的才用 `write` / `edit` 手改——**口径**：「表达不了」= 批量整理与同层手排序）；只为**已确定**的元素与关系落笔，设计未定的拓扑写入「风险」或待决问题，MUST NOT 静默留空。
  2. **登记预测**——`path` / `entry` / `apis` 按当前认识写（登记的真值在 dev-design 定稿，本相位写的是预测值，可被下游纠正）。
  3. **文档初稿**——本 change 涉及元素的模块文档（理由）写初稿，路径经 `archi_module` 取（勿手拼目录），且 MUST NOT 在文档里列接口（导出名归接口定义）。
  4. **两条禁令**——MUST NOT 写接口定义（`.schema.json` 归 dev-design / code-analyze）、MUST NOT 调 `archi_generate`（生成物的渲染输入只有接口定义，本相位没有可渲染的东西）。
  5. **契约资产清单（本变更新增，T11 的锚）**——`proposal.md` 的「变更范围 - 实现文件」MUST 列出本 change 的**架构契约资产**条目（模块文档 / 接口定义 / 模型声明变更），使 `test-design-evaluator` 的 T11 与 `code-analyze-evaluator` 的 CA9 有可核对的对象；MUST NOT 只写源码文件。
  6. **测试范围的计量单位（本变更新增）**——「变更范围 - 测试文件」SHALL 以**模块**为计量单位、以该模块的**接口协议**为表述口：一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），MUST NOT 按源文件的公开导出逐条铺开；模块无接口定义时才退回按文件计。proposal 只定范围粒度，MUST NOT 展开到操作 / 类型级（接口面的键名归契约写权相位与测试设计）。
  7. **自查**——写完用 `archi_drift`（本相位起命中矩阵）与 `archi_module`（结构诊断）自查；**撤权后的自查边界**：`archi_drift` 报出的 `entry` / `apis` / schema / doc 类问题属下游相位职责，本相位只处理拓扑类（缺元素 / 缺边 / `kind`）。
- **`dev-design-planner` / `code-analyze-planner`（登记与接触面相位）** SHALL 指示五件事：
  1. **登记定稿**——`path` / `entry` / `relation.apis` 按代码与磁盘事实定稿（`entry` 决定生成物落点、FQN 是接口定义的路径根、`apis` 的取值域是代码导出名）。
  2. **接口定义与理由**——`archi_api` 起草（`bootstrap` 取双草稿 / `link` 算引用）→ 接口写 `.schema.json`（坏文本零落盘）、理由写模块文档（定稿）；**接口面留白（无对外约定）就写空 schema（`$defs {}` + `properties {}`），MUST NOT 编造导出**。
  3. **生成物**——`archi_generate` 刷新生成物，MUST NOT 手改生成物；零产出是正常形态。
  4. **MUST NOT 改拓扑**——缺元素 / 缺边 / `kind` 错不是本相位可修的东西：停下并说明，由用户裁决 `backtrack` 回 proposal（或改用架构页会话）；MUST NOT 在本相位「顺手补个元素 / 连条边」。
  5. **自查**——`archi_drift` 与 `archi_module` 双查；`code-analyze` 另加**执行前提**（见下条）。
- **`code-analyze-planner` 的执行前提（本变更新增）**：该相位是 test-only 的契约作者，但**只做逆测绘与契约维护，不改实现**。故 SHALL 明写前提——「待分析模块的实现已就位（`path` 下有源文件、能通过既有测试）」；**前提不成立即停**：按缺陷类型 `backtrack` 或 `stop` 告知用户，MUST NOT 在前提不成立时扩大写权去补实现。门禁的 P3 家族（声明有、实现无）在该相位报 `error` 时，指向的正是「**实现还没到位**」而非相位内缺陷——该表述 MUST NOT 被写成「本相位可以改实现」。
- **设计顺序（本变更改为跨相位）**：`proposal` 先边界与依赖（拓扑）；`dev-design` / `code-analyze` 再定接触面（接口键）、最后写理由（文档散文）。三段的先后 MUST NOT 倒置（先写理由再改接口会让文档反复重写）；单相位内部仍守「先接触面、后理由」。
- **`test-design-planner` 的契约资产核对**：该 md SHALL 说明 `archi_module` 返回的**接口面**是**用例派生的唯一来源**——有契约面时把每个操作与每个具名类型（纯引用除外）作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块 FQN**；并 SHALL 明写四件事：① **接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代它**；② 设计期只判**契约面覆盖**这一个静态事实，**覆盖率归因 MUST NOT 写进 `test-design.md`**；③ **章节粒度**——有效契约且入口已声明的模块恰一个模块级章节（MUST NOT 按源文件拆章），其余按源文件出章节（判据与映射见「测试单元粒度与测试文件落点由契约面与入口共同决定」）；④ **契约资产核对**——`proposal.md`「变更范围 - 实现文件」列出的架构契约资产（模块文档 / 接口定义 / 模型声明）必须先在盘，缺失时在 `## 不可测试项` 如实记录，MUST NOT 以「由桌面端检查工具承接」一类措辞转交。该 md MUST NOT 复述 `$defs` / `x-function` / `$ref` 等接口字段名。
- **`test-design-evaluator` 的 T11（语义随本变更收紧）**：T11「架构契约资产已落盘」的对象 SHALL 为 `proposal.md`「变更范围 - 实现文件」中属于架构契约资产的条目（模块文档 / 接口定义 / 架构模型声明）——proposal 侧现已**被要求**列出该清单（见上），故 T11 不再是空转判据；「由桌面端检查工具承接」不构成落地证据。T1–T10 既有判据逐字保留。
- **清单 ID 序的消费面（本变更新增）**：`test-design-evaluator` 的 Check List 由 T1–T11 扩为 T1–T13（两条新判据见「测试单元粒度与测试文件落点由契约面与入口共同决定」），而 `finish_step` evaluator 形态的 `id.enum` SHALL 仍由 `checklist_entries(prompt)` 派生（单源，见 `desktop-change-orchestration`「checklist 项标题的搬运与权威校验」）——故测试面中硬编码清单 ID 序的既有守卫 SHALL **同批随动**为 `T1`…`T13`；**断言语义 MUST NOT 改变**（仍逐值且有序；用例名、八相位结构、其余七个相位的期望序、语料份数断言与同用例的 `id.enum` 对拍段逐字不变）。MUST NOT 为清单在 orchestration 或测试面另立副本，MUST NOT 把 T12 / T13 硬编码进 `finish.rs` 的派生逻辑；漏登任何一处守卫即测试红。
- **`implementation-generator` 的契约纪律句**（逐字沿用）：① **不改契约**（接口定义与模块文档受相位锁保护，改了会被拒，校验失败时守住「坏文本零落盘」）；② **生成物新鲜度自查**（改完代码用 `archi_api` 自查，本相位无 `archi_generate`，据响应指路转告用户）；③ **两条出路**（契约对就**改代码追上它**；契约确实不可实现或写错，就停下来说明冲突，由用户裁决）；④ **继承生成物类型**（先整读 `.i.*`，类型以它为准，MUST NOT 重复声明同名类型）。
- **`code-analyze-evaluator` 的 CA9 与 `code-review-evaluator` 的 C11**（逐字沿用）：CA9 核对接口定义在盘（留白空 schema 也算在盘）与模型已声明接口面；C11 判「契约声明的行为在代码中已实现」，名字存在性不归本条、无契约面记 pass 并注明、覆盖面只到本次变更涉及的模块。
- **其余 md 的写入约束按产物风险分档**（逐字沿用）：① 产出代码 / 测试的生成相位各含一句「**架构模型已锁**」并只述禁令；② 评估者 md 各含只读声明；③ 设计相位（`proposal` / `code-analyze` / `test-design`）的修改范围由产物清单与输出节明确，无需复述模型锁定句。锁定句若在场 MUST 为中文措辞且 MUST NOT 含 ASCII 子串 `archi`，MUST NOT 指示任何路由 / 落账工具调用（evaluator md 仍 MUST 保持零 `backtrack` 字样），且 MUST NOT 携带其他相位的落地指路——**写权归属与回退目标知识只在决策 prompt 承载**。
- **两半的落点**：写权指示与锁定表述 MUST 按同一张 `(phase, role)` 白名单落地（`proposal` / `dev-design` / `code-analyze` 的 executor 为写权侧，其余全部为锁定侧）。写权侧提及**写工具**；锁定侧 MUST NOT 提及任何 archi 工具名（例外是命中矩阵的角色 md：`implementation-generator` 命中三只读工具、`code-review-evaluator` 命中 `archi_module` + `archi_api`、`code-analyze-evaluator` 命中 `archi_module` + `archi_search`，三者 MUST NOT 提及 `archi_generate`）。

#### Scenario: 只引桌面七工具与矩阵命中的 archi 工具

- **WHEN** 审查 14 个 md 的工具引用
- **THEN** 通用工具仅出现 read / grep / glob / ls / write / edit / bash 七项，无任何 `__MCP:*` 调用
- **AND** archi 工具只出现在矩阵命中该工具的角色 md 内（`proposal-planner` → `module` / `search` / `drift` / `scaffold` / `element` / `relation`——**零 `archi_api` / 零 `archi_generate`**；`dev-design-planner` 与 `code-analyze-planner` → 全八名；`dev-design-evaluator` / `code-analyze-evaluator` → `module` / `search`；`test-design-planner` → `search` / `module`；`implementation-generator` → `module` / `api` / `drift`；`code-review-evaluator` → `module` + `api`；`acceptance-evaluator` 零 archi 工具字样），其余 md 零 archi 工具字样（含 `archi_generate` 与两写工具零命中）
- **AND** 无插件侧 `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 片段注入标记

#### Scenario: archi 工具只给工具名与用途

- **WHEN** 读取命中角色的 md 内 archi 工具表述
- **THEN** 只含工具名与「何时用」的用途标注（发现 / 定位 / 漂移读数 / 字段模板 / 接口面 / 元素写 / 关系写 / 生成物刷新）；不含工具响应字段 / 参数结构 / 返回形状 / 路径键（`modelFile`、`modelLine`、`contractPath`、`schemaPath`、`generatedPath`、`assets.interface`、`$defs`、`x-function`、`fileHash` 等零命中）；不含具体路径模板、不含教模型拼架构域目录字面路径的措辞、不含字段形态长表

#### Scenario: implementation-generator 契约纪律句反转

- **WHEN** 读取 `implementation-generator.md`
- **THEN** 含「不改契约（受相位锁）」「用 `archi_api` 自查生成物新鲜度与契约判据」「两条出路（改代码追上契约 / 停下述冲突由用户裁决）」三要素，并含**第四要素「继承生成物类型」**（本模块若已有生成物、先整读它、类型以它为准、MUST NOT 重复声明同名类型「会 `E0428`」、`impl` 写在本模块手写文件）；对「同批同步接口定义」「生成物过期用既有命令重生成」两类正句零命中；其 archi 工具集合仍为 `archi_module` / `archi_api` / `archi_drift` 三名（不新增 `archi_generate`）；零工具响应字段复述（`check` / `remedy` 等）

#### Scenario: 写权相位指示写面与自查

- **WHEN** 读取 `proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md`
- **THEN** 三者均含写工具句（点名 `archi_element` / `archi_relation` 为写面、「工具表达不了的才手改」的边界）与自查句（`archi_drift` / `archi_module`）；`proposal-planner` 另含「只为已确定元素落笔」一句；三者均零字段形态长表、零架构域路径模板；三者 MUST NOT 再出现「无专用写工具」一类已失效的绝对表述，亦 MUST NOT 出现「重排文件」一类把整份文件排序推给 agent 的表述；三者 MUST NOT 出现「（实现相位同一条）」一类把契约作者纪律复制到实现相位的括注

#### Scenario: test-design-planner 读接口定义而非 grep 源码

- **WHEN** 读取 `test-design-planner.md`
- **THEN** 含 `archi_module` 的两句用法：**用例派生的唯一来源**（每个操作与每个具名类型（纯引用除外）⇒ `#### 待测功能`；模块级章节左侧写模块 FQN）与「接口定义是手写真相、MUST NOT 用 grep 源码导出替代它」的边界句；另含「设计期只判契约面覆盖」「覆盖率归因 MUST NOT 进 `test-design.md`」两句；「不得 grep 源文件导出声明或虚构条目」的既有禁令逐字仍在场；`$defs` / `x-function` / `$ref` 等接口字段名零命中

#### Scenario: 有契约面时按模块根分章并派生待测功能

- **WHEN** 读取 `test-design-planner.md` 与 `test-design-evaluator.md`，对照某有契约面模块的 `test-design.md`
- **THEN** 三级标题形如 `[模块 FQN] -> [测试文件路径]`（有效契约且入口已声明的模块恰一个章节，MUST NOT 按源文件拆章；入口未声明者按源文件出章节）、`#### 待测功能` 的条目与接口面的每个操作 / 每个具名类型（纯引用除外；evaluator T10 以 schema 词汇表达为 `x-function` 键与非纯 `$ref` 的 `$defs` 类型）**一一对应**；evaluator 的 Check List 含 T8-U1（左侧按粒度判：模块级 = 模块 FQN / 文件级 = 文件路径）、T2（双向一致）、T10（契约面覆盖）、T11（架构契约资产已落盘）、T12（模块级章节唯一）与 T13（落点由入口派生）；`test-design.md` 全文零覆盖率归因字样（该归因归 test-execution 的决策步）

#### Scenario: 测试设计前架构契约资产已落盘

- **WHEN** 读取 `proposal.md`「变更范围 - 实现文件」、`test-design.md` 的 `## 不可测试项` 与 `test-design-evaluator.md` 的 T11
- **THEN** proposal 列出的架构契约资产（模块文档 / 接口定义 / 模型声明）逐条有落盘判据：路径在盘、模型声明已是 proposal 明示的目标状态（T11 以 `api = none → declared` 为示例）、AC 要求接口协议的模块接口定义在盘且模型已声明接口面；T11 明确生成物（索引与 `.i.*`）与源码文件不归本条
- **AND** `test-design.md` 以「由桌面端检查工具承接」转交契约资产不构成落地证据（T11 fail），planner 在资产缺失时如实记录于 `## 不可测试项`

#### Scenario: 清单 ID 序的两处守卫同批随动

- **WHEN** 读取 `test-design-evaluator.md` 的 `## Check List`、`finish_step` evaluator 形态参数面的 `id.enum`，以及测试面两处清单守卫
- **THEN** 清单为 T1–T13；`id.enum` 逐值有序等于 `checklist_entries` 的 ID 序（`finish.rs` 零 diff、零第二份清单副本）
- **AND** `.../workflow/src/write/phase_table_test.rs` 的 `evaluator语料逐份项数与id序列守卫`（`test-design` 13 项）与 `.../core/orchestration/src/finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料`（期望 ID 序 `T1`…`T13`）**同批**随动；两处的断言语义（逐值且有序）、用例名、其余七个相位的期望序与语料份数断言逐字不变；`prompt_test.rs` 的 `T11` needle 零改动（T11 语义不变、与清单项数无关）

#### Scenario: code-review C11 只判语义一致性

- **WHEN** 读取 `code-review-evaluator.md`
- **THEN** 工具行含 `archi_api`；Check List 含 C11，其判断依据只锚「契约声明的行为在代码中是否落实」，并写明三条边界（名字存在性归机器门禁 / 无契约面按 `archi_module` 的接口面判读记 pass 并注明 / 覆盖面只到本次变更涉及的模块）；零「与 C3 的分工」类元规则、零接口判据字段名复述（`apiMissing` / `assets.interface.abstract` 等）、零落账与路由指令

#### Scenario: 静态脚本外置声明（实现 / 测试相位）

- **WHEN** 读取 `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` 四份 md 中对静态检查 / 测试执行等机械步骤的表述
- **THEN** 含「由桌面端执行、agent 内不重复执行」类说明，agent 不承担重复运行测试执行门禁或静态检查脚本的职责
- **AND** 设计相位（`proposal` / `dev-design` / `code-analyze` / `test-design`）的 md 无需复述该声明（这些相位不承担机械门禁执行）
- **AND** acceptance 的构建 / 运行 / 测试动作以「验收手段」定位与上述门禁区分，不构成重复执行门禁

#### Scenario: 其余十一份写入约束按产物分档且不越权

- **WHEN** 逐份读取其余 11 个 md
- **THEN** 8 份 evaluator md 各含只读声明；`implementation-generator` / `test-gen-generator` 各含「架构模型已锁」禁令；锁定句若在场为中文措辞、零 ASCII `archi` 字样、零其他相位 id / 落地指路；8 份 evaluator md 仍零 `backtrack` / `phase_log` / `phase_next` 字样；未命中工具面的 md 零 archi 工具名

#### Scenario: 角色 md 零跨相位落地指路

- **WHEN** 逐份读取 14 个角色 md
- **THEN** 不出现其他相位的落地指路（「由 X 相位落地」/「回 X 修订」/「后续相位」等编排知识），零 `backtrack` 等路由工具名；写权归属与回退目标知识只出现在决策 prompt（见 `desktop-change-orchestration`「决策协议」）——**唯一例外**是本 delta 明文要求的「MUST NOT 改拓扑 ⇒ 回 proposal」（它是写权归属句，不是路由指令；出现在两份登记相位的 md 内且不含路由工具名）

#### Scenario: code-analyze 承担 test-only 契约维护

- **WHEN** 读取 `code-analyze-planner.md` / `code-analyze-evaluator.md` 与 `TEST_ONLY_TABLE` 的 code-analyze 步序列
- **THEN** planner 含写权句与契约落盘责任（工具面与 dev-design 同式：`archi_api` 起草、`archi_element` 声明接口面、`archi_generate` 刷新生成物、文档不列接口）；evaluator 含 CA9「接口协议已落盘」（接口定义在盘、模型已声明接口面）；步序列为 `Executor → ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}) → Evaluator`（生成步的确定性刷新由步本身承载，不在 CA9 重复判定）

#### Scenario: 拓扑 / 登记两段 handoff 可指认

- **WHEN** 读取 `proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md`
- **THEN** 三份都含「拓扑 / 登记」的分层表述与判据句（该字段的值能否从代码或磁盘事实读出）；`proposal-planner` 含「拓扑定稿 + 登记预测 + 文档初稿」与两条禁令（MUST NOT 写接口定义 / MUST NOT 调 `archi_generate`）与自查边界（只处理拓扑类问题）；`dev-design-planner` / `code-analyze-planner` 含「登记定稿 + 接口定义 + 模块文档 + 生成物」与「MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal）」；三份均零字段形态长表、零架构域路径模板、零工具响应字段复述

#### Scenario: proposal 列出契约资产清单

- **WHEN** 读取 `proposal-planner.md` 的输出节与 `test-design-evaluator.md` 的 T11
- **THEN** 前者含「『变更范围 - 实现文件』MUST 列出架构契约资产（模块文档 / 接口定义 / 模型声明）」一句；后者 T11 以该清单为核对对象并明写「『由桌面端检查工具承接』不构成落地证据」；两处的资产类别名逐字一致

#### Scenario: 测试范围按模块计量

- **WHEN** 读取 `proposal-planner.md` 的约束节与某 test-only change 的「变更范围 - 测试文件」
- **THEN** 约束节含五串：`以**模块**为计量单位` / `接口协议` / `模块 -> 文件` 二级从属 / `不按源文件的公开导出逐条铺开` / `退回按文件计`；另含一句边界「本相位只定范围粒度，不展开到操作 / 类型级」
- **AND** 该表按模块列范围（一个模块一处，其下源文件按二级从属），且零操作 / 类型级枚举要求——计量单位与表述口在场即为满足；proposal MUST NOT 因此产出模块分组或测试文件落点（落点由 `test-design` 按入口派生，见「测试单元粒度与测试文件落点由契约面与入口共同决定」）

#### Scenario: code-analyze 的执行前提

- **WHEN** 读取 `code-analyze-planner.md`
- **THEN** 含「待分析模块的实现已就位（`path` 下有源文件、能通过既有测试）」这一前提句与「前提不成立即停（`backtrack` 或 `stop` 告知用户，MUST NOT 扩大写权去补实现）」；含「P3 的 `error` 指向实现未到位、不是本相位可改实现」的边界句；写权与工具面仍与 `dev-design-planner` 同式

#### Scenario: 写权相位的自查与生成物纪律

- **WHEN** 读取三份 planner md 的自查段
- **THEN** `proposal-planner` 的自查只承诺拓扑类处置（`archi_drift` + `archi_module`），并明写「`entry` / `apis` / schema / doc 类问题属下游职责」；两份登记相位含 `archi_drift` / `archi_module` 双查与「生成物过期调 `archi_generate`、MUST NOT 手改生成物、零产出是正常形态」

#### Scenario: 矩阵判据对象名 ⊆ FixScope 名字集

- **WHEN** 取本 requirement 的写权矩阵两列中**作为判据对象出现**的名字，与 `drift/report.rs` 的 `FixScope::ALL` 的 `as_str` 集合逐名比对
- **THEN** 每个判据对象名都能在九个名字里指到同一个（元素存在 / `kind` / 父子层级 / 关系存在 + 方向 → `elementExists` / `kind` / `hierarchy` / `relation`；`path` / `entry` / 关系名 `relation.apis` / 接口定义 / 模块文档 → `path` / `entry` / `relationApis` / `schema` / `doc`）；矩阵里不出现九个名字之外的判据对象名（`desc` / `summary` / `metadata` 按下一 scenario 标为零判据对象、不计入）
- **AND** 两列判据对象名的**并集恰等于九值**（零遗漏、零多余）——旧矩阵只有七项（拓扑列把 `desc` / `summary` / `metadata` 当判据对象、登记列缺 schema / doc），故本 scenario 对旧文本**必然判红**，这是换面的验收锚

#### Scenario: 三个自由文本字段标明零判据

- **WHEN** 读矩阵的拓扑列
- **THEN** `desc` / `summary` / `metadata` 三项出现且被明写为「零判据对象、不入 `FixScope`」；`FixScope::ALL` 的 `as_str` 集合里三项零命中（反向断言）；矩阵旁注不出现「等」一类开放式收尾（枚举边界必须可数）

#### Scenario: 矩阵不表达相位

- **WHEN** 审查 `FixScope` / `FixTarget` 的全部取值与 `layer()` 实现，以及矩阵两列的行文
- **THEN** 零相位名（`proposal` / `dev-design` / `code-analyze` / `implement` 逐一零命中）、`layer()` 只返两值；两列同样零相位名——写权「谁在哪个相位能写」仍只由三份 planner md 与决策 prompt 承载

#### Scenario: 与骨架措辞的三层锚点

- **WHEN** 同时取矩阵两列、三份 planner md 的判据句、知识骨架的「拓扑与登记两层」段与 `FixScope::ALL`
- **THEN** 四处的判据句是同一句（「该字段的值能不能从代码或磁盘事实里读出来」）；骨架的七个字段族与 `FixScope` 的七个字段值一一可指，`Schema` / `Doc` 两值在骨架的「三资产分工」段可指认，骨架多出的 `desc` / `summary` / `metadata` 在枚举内零对应（跨 crate 以 `include_str!` 的文本断言承载，见 proposal AC-7）；三份 planner md 与骨架**字节零变化**

## Module Contract

### Function: 角色 prompt 文本（`packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`）

| 文件 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` | 改（+1 行） | 约束节新增一条 bullet，落在「理由文档的落点」（`:39`）与「叙事内容用简体中文」（`:40`）之间：`- 「变更范围 - 测试文件」以**模块**为计量单位、以**该模块的接口协议**为表述口——一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），不按源文件的公开导出逐条铺开；模块没有接口定义时，才退回按文件计。本相位只定范围粒度，不展开到操作 / 类型级。` |
| 同上 · 零改动面 | 零 diff | 过程 4（`:20`，实测 686 字符）的契约资产清单句逐字不变——新条款 MUST NOT 追加到该行（追加后超 800 字符，且该行已有四条断言依赖）；工具行六名（`:34`）/ 拓扑与登记三件套（`:35`）/ 两条禁令（`:36`）/ 写面与边界（`:37`）/ 自查边界（`:38`）/ md 落点（`:39`）/ 语言纪律（`:40`）逐字不变 |
| 其余 13 份 md | 零 diff | `proposal-evaluator.md` 与其余 12 份一字不动（含 `test-gen-*` 的 G1–G3、`test-design-*` 的 T1–T13） |

### Component: `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（静态断言面）

| 位置（0.7.42 实测行） | 现断言 | 本 delta |
|---|---|---|
| `:4986`（`提案规划者只写拓扑且两条禁令在场`） | 四串拓扑纪律 needle + 四条 retired + `!contains("dev-design")` | 零改动——新 bullet 不含 `dev-design` / `契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 `` |
| `:5204`（`提案规划者契约资产清单责任`） | 定位含「架构契约资产清单」的行并断言 7 个 piece | 零改动——新 bullet 不含该串，`lines().find` 仍唯一命中过程 4 行 |
| `:5229`（`提案规划者自查边界只到拓扑类`） | 定位含「自查边界」的行并断言 7 个 piece | 零改动——新 bullet 不含该串 |
| `:4644`（`起草相位工具行零死指代与路径模板`） | `line_with` 取含 `archi_generate` 的**首个**命中行 | 零改动——`archi_generate` 仍只在「两条禁令」行（`:36`）出现 |
| `:4725`（`起草相位md责任句零手拼路径`） | `split('。')` 后含「理由文档的落点」的句段零路径模板 | 零改动——新 bullet 插在该句段之后、自成一段，该句段仍止于「（导出名归接口定义）」 |
| `:5016`（`角色md零跨相位落地指路`） | 14 份 md 零 `相位落地` / `后续相位` / `测试向工作流没有` / `backtrack` | 零改动——新 bullet 四串零命中 |
| 新增（`提案规划者自查边界只到拓扑类` 之后） | — | 用例 `提案规划者测试范围按模块计量`：五串 needle 在场（`以**模块**为计量单位` / `接口协议` / `模块 -> 文件` 二级从属 / `不按源文件的公开导出逐条铺开` / `退回按文件计`）+ 边界句 `不展开到操作 / 类型级` 在场；**零 retired 断言**（新规则无旧形态，且「不按源文件的公开导出逐条铺开」自身含旧形态子串——照「旧表述零命中」惯例写 retired 会自打） |
| 零改动面 | — | `ARCHI_PROMPT_MATRIX`（`:3023`，5 维）、`archi工具引用与注入矩阵逐文件一致`（`:3045`）、`起草相位工具行名字集合逐份一致`（`:4599`）、`起草相位零失效绝对表述`（`:4705`）、`compose_test.rs` / `archi_knowledge_test.rs`（跨 crate 骨架断言）/ `finish_test.rs` / `prompt_test.rs` |

### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `PhaseAgentSpec.prompt` 装配面 | 零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；本 delta 只改被装配的文本内容（字节随动，装配式不变） |
| 注入矩阵 / 工具面 | 零改动 | `(phase, role)` 白名单五维不变；`proposal-planner` 仍 `[module, search, api=false, drift, scaffold]`，零 `archi_api` |
| DTO / IPC 绑定 | 零改动 | 零 DTO 变化 ⇒ 不需要 `bindings:export` |

### CLI: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| 相位步序列（`*_STEPS`） | 零改动 | 不加前置步、不改 `FeedbackLoop` 上限 |
| 写权矩阵 / 决策 prompt | 零改动 | 写权归属与回退目标知识逐字不变；`proposal-evaluator` 的 Check List（R1–R11）零增删 |
| archi 工具命令面 | 零改动 | 不新增工具、不改任何工具的入参 / 出参 |
