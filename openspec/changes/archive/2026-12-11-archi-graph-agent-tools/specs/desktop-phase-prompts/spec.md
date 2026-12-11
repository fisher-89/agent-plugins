# desktop-phase-prompts Specification（delta: archi-graph-agent-tools）

## Purpose

角色 md 的 archi 工具可提及面按新矩阵换面：五只读 + 两模型写 + 一契约产物写（`archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check` / `archi_element` / `archi_relation` / `archi_contract`）；`proposal-planner` 的架构盘点改「先 `archi_resolve(files = 锚点)` 取切片」、模式判定改 `coverage` 事实（legacy Step 1）；`code-review-evaluator` 收为 `archi_detail` + `archi_resolve`（不加 `archi_check`）；`archi_scaffold` / `archi_api` / `archi_drift` / `archi_module` / `archi_generate` 五个旧名在 14 份 md 内零命中。

## MODIFIED Requirements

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

（`acceptance-evaluator` 的特殊口径：不点名任何 archi 工具——`archi_detail` / `archi_resolve` 仍由注入矩阵下发，prompt 侧不承诺）；未命中角色（`initialize` 相关、`test-gen`、`test-execution`、`archive` SpecSync，以及 `proposal-evaluator` / `test-design-evaluator` / `implementation-evaluator` / `test-gen-evaluator`）MUST NOT 提及任何 archi 工具——否则等于在 prompt 里许诺一个未下发的工具面（模型会尝试调用并被成员校验拒绝）。archi 工具的提及 SHALL 只给**工具名与何时用**（发现 / 定位 / 坐标 / 拓扑与影响面 / 判定 / 契约产物 / 元素写 / 关系写）；**MUST NOT 复述工具响应字段、参数结构、返回形状或路径键**（`modelFile` / `modelLine` / `contractPath` / `schemaPath` / `generatedPath` / `assets.interface` / `fileHash` / `coverage` / `region` / `frontier` 等一律不进 prompt；`$defs` / `x-function` / `$ref` 只在 `test-design-evaluator` 的 T10 / T11 判据中作为 schema 字面词出现），MUST NOT 插值具体路径模板、MUST NOT 教模型拼架构域目录字面路径、MUST NOT 复述字段形态长表。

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
  3. **文档初稿**——仅对模型已声明的元素写模块文档（理由）初稿，路径经 `archi_detail` 取（勿手拼目录）；本次新建元素先 `archi_element` 登记再写初稿；元素未声明 / 无架构资产时记「待补登记」/「无架构资产，模块文档待后续治理」，MUST NOT 手拼路径；文档 MUST NOT 列接口（导出名归接口定义）。
  4. **两条禁令**——MUST NOT 写接口定义（`.schema.json` 归 dev-design / code-analyze）、MUST NOT 调 `archi_contract`（生成物的渲染输入只有接口定义，本相位没有可渲染的东西）。
  5. **范围双模式与契约资产清单（T11 / CA9 的锚）**——二选一且 MUST NOT 混写：**模块模式（有架构资产）**写 `### 涉及模块`（模块 FQN / 处理 / 预期 path / graph / doc / api 关联）+ 可选 `### 禁止修改模块`（模块 FQN + 原因），不写实现 / 测试文件表；架构契约资产清单归 `design.md`。**legacy 文件模式（无架构资产）**保留 `### 实现文件` / `### 测试文件` / `### 不要修改`，`### 实现文件` 仍列出架构契约资产（模块文档 / 接口定义 / 模型声明）。
  6. **测试范围不在 proposal**——模块模式不在本相位列测试文件；legacy 模式的 `### 测试文件` 按文件计，不展开到操作 / 类型级。
  7. **自查**——写完用 `archi_check`（本相位命中矩阵）与 `archi_detail`（结构诊断）自查；**撤权后的自查边界**：`archi_check` 报出的 `entry` / `apis` / schema / doc 类问题属下游相位职责，本相位只处理拓扑类（缺元素 / 缺边 / `kind`）。
  8. **架构盘点与三面表**——模块模式先以 explore 代码锚点收敛架构切片：一次 `archi_resolve(files = 锚点)` 取归属（含无主）、依赖方向与一跳领域；模式判定读 `coverage` / `gaps.unowned` 事实（**MUST NOT** 再以「元素列表里有无 `path`」推断）；新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用，MUST NOT 新建元素；`### 涉及模块` 按「模块 FQN / 处理 / 预期 path / graph / doc / api」列表；graph 与 doc 只对已确定部分落笔，api 只到键名级影响（不写接口定义）；无归属锚点与未定拓扑写入风险。全局视角 = `archi_resolve` 切片（必要时 `archi_detail` 取键名），MUST NOT 全量读取或逐元素取详情。
- **`dev-design-planner` / `code-analyze-planner`（登记与接触面相位）** SHALL 指示五件事：
  1. **登记定稿与源码文件范围**——`path` / `entry` / `relation.apis` / `relation.types` 按代码与磁盘事实定稿（`entry` 决定生成物落点、FQN 是接口定义的路径根、`apis` / `types` 的取值域是代码导出名与类型名）；**变更清单是源码文件范围的唯一权威**（implement / code-review 以它为准）。模块模式：用 `archi_resolve` 一次把「涉及模块 + 禁止修改模块」展开为源码文件与契约资产落点；`archi_trace` 只读确认依赖方向与影响面（MUST NOT 借它补拓扑）；覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单，`### 禁止修改模块` 经模型覆盖翻译为文件、记录在 `### 禁止修改文件` 且 MUST NOT 入清单；proposal 模块与模型归属不一致时以模型归属重分组并说明。legacy 模式：覆盖 proposal「变更范围 - 实现文件」，`### 不要修改` 的源码文件同样记录在 `### 禁止修改文件`。
  2. **接口定义与理由**——`archi_contract(action = "bootstrap")` 取双草稿 → 接口写 `.schema.json`（坏文本零落盘）、理由写模块文档（定稿）；**接口面留白（无对外约定）就写空 schema（`$defs {}` + `properties {}`），MUST NOT 编造导出**。模型在盘时，本次新建 / 补登记的元素先 `archi_element` 登记，再写模块文档与接口定义；无架构资产（legacy）不登记，按文件级范围执行；proposal 只写已声明元素初稿。
  3. **生成物**——`archi_contract(action = "generate")` 刷新生成物，MUST NOT 手改生成物；零产出是正常形态。
  4. **MUST NOT 改拓扑**——缺元素 / 缺边 / `kind` 错不是本相位可修的东西：停下并说明，由用户裁决 `backtrack` 回 proposal（或改用架构页会话）；MUST NOT 在本相位「顺手补个元素 / 连条边」。
  5. **自查**——`archi_check` 与 `archi_detail` 双查（`archi_check` 带 `elements` 范围缩小）；`code-analyze` 另加**执行前提**（见下条）。
- **`code-analyze-planner` 的执行前提**：该相位是 test-only 的契约作者，但**只做逆测绘与契约维护，不改实现**。故 SHALL 明写前提——「待分析模块的实现已就位（`path` 下有源文件、能通过既有测试）」；**前提不成立即停**：按缺陷类型 `backtrack` 或 `stop` 告知用户，MUST NOT 在前提不成立时扩大写权去补实现。门禁的 P3 家族（声明有、实现无）在该相位报 `error` 时，指向的正是「**实现还没到位**」而非相位内缺陷——该表述 MUST NOT 被写成「本相位可以改实现」。
- **设计顺序（跨相位）**：`proposal` 先边界与依赖（拓扑）；`dev-design` / `code-analyze` 再定接触面（接口键）、最后写理由（文档散文）。三段的先后 MUST NOT 倒置（先写理由再改接口会让文档反复重写）；单相位内部仍守「先接触面、后理由」。
- **`test-design-planner` 的契约资产核对**：该 md SHALL 说明 `archi_detail` 返回的**接口面**是**测试面的唯一来源**——有效契约时把每个操作与每个具名类型（纯引用除外）作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块 FQN**；测试范围 SHALL 以 proposal 的范围模式为上限（模块模式 = `### 涉及模块`；legacy = proposal 文件范围 / design 文件清单）。并 SHALL 明写七件事：① **接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代它**；② 设计期只判**契约面覆盖**这一个静态事实，**覆盖率归因 MUST NOT 写进 `test-design.md`**；③ **章节粒度**——入口已声明的模块恰一个模块级章节（MUST NOT 按源文件拆章，模块内文件不得另立文件级章节），入口未声明或明说无入口才按源文件出章节；④ **契约资产核对**——模块模式读 `design.md` 变更清单中的架构契约资产（模块文档 / 接口定义 / 模型声明），legacy 读 `proposal.md`「变更范围 - 实现文件」；必须先在盘，缺失时在 `## 不可测试项` 如实记录，MUST NOT 以「由桌面端检查工具承接」一类措辞转交；⑤ **契约与 `design.md` 一致性核对**——`design.md` 的公共 API / 类型新增或修改条目必须能在接口定义找到对应 op / 具名类型，否则在 `## 不可测试项` 点名登记（评估 T14 判 fail）；接口定义留白时 `design.md` 明写留白与原因，用例条件取 `design.md` 与 spec；⑥ **`## 间接覆盖`**——内部文件不生成直接用例，登记到映射表；⑦ **测试文件清单唯一表达**——章节标题右侧就是测试文件清单，修改既有测试文件也必须出现在章节右侧，MUST NOT 另立 `## 测试文件` 表。该 md MUST NOT 复述 `$defs` / `x-function` / `$ref` 等接口字段名。
- **清单 ID 序的消费面**：`test-design-evaluator` 的 Check List 由 T1–T11 扩为 T1–T14，而 `finish_step` evaluator 形态的 `id.enum` SHALL 仍由 `checklist_entries(prompt)` 派生（单源，见 `desktop-change-orchestration`「checklist 项标题的搬运与权威校验」）——故测试面中硬编码清单 ID 序的既有守卫 SHALL **同批随动**为 `T1`…`T14`；**断言语义 MUST NOT 改变**（仍逐值且有序；用例名、八相位结构、其余七个相位的期望序、语料份数断言与同用例的 `id.enum` 对拍段逐字不变）。MUST NOT 为清单在 orchestration 或测试面另立副本。
- **test-gen 清单 ID 序**：`test-gen-evaluator` 的 Check List 由 G1–G8 扩为 G1–G9；`phase_table_test.rs` 的项数与 ID 序守卫与 `finish_test.rs` 的期望 ID 序 SHALL 同批随动为 `G1`…`G9`，断言语义与其余相位不变。
- **`test-design-evaluator` 的 T11**：T11「架构契约资产已落盘」的对象 SHALL 为模块模式的 `design.md` 变更清单中的架构契约资产（模块文档 / 接口定义 / 架构模型声明），或 legacy 模式的 `proposal.md`「变更范围 - 实现文件」中的对应条目；「由桌面端检查工具承接」不构成落地证据。T1–T10 既有判据逐字保留。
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
- **THEN** 只含工具名与「何时用」的用途标注（发现 / 定位 / 坐标 / 拓扑与影响面 / 判定 / 契约产物 / 元素写 / 关系写）；不含工具响应字段 / 参数结构 / 返回形状 / 路径键（`modelFile`、`modelLine`、`contractPath`、`schemaPath`、`generatedPath`、`assets.interface`、`$defs`、`x-function`、`fileHash`、`coverage`、`region`、`frontier` 等零命中）；不含具体路径模板、不含教模型拼架构域目录字面路径的措辞、不含字段形态长表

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

- **WHEN** 读取 `design.md` 变更清单（模块模式）或 `proposal.md`「变更范围 - 实现文件」（legacy）、`test-design.md` 的 `## 不可测试项` 与 `test-design-evaluator.md` 的 T11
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

#### Scenario: proposal 范围双模式与契约资产归属

- **WHEN** 读取 `proposal-planner.md`、`proposal-evaluator.md`、`test-design-evaluator.md` 与 `dev-design-evaluator.md`
- **THEN** proposal 的范围二选一且 MUST NOT 混写：模块模式写 `### 涉及模块` + 可选 `### 禁止修改模块`，不写实现 / 测试文件表，契约资产清单归 `design.md`；legacy 文件模式保留 `### 实现文件` / `### 测试文件` / `### 不要修改`；proposal-evaluator R2 按模式判；T11 / CA9 模块模式读 `design.md` 变更清单、legacy 读 proposal

#### Scenario: proposal 架构盘点与三面表

- **WHEN** 读取 `proposal-planner.md`
- **THEN** 含模块模式的架构盘点流程（**一次 `archi_resolve(files = 锚点)` 取切片** → 需要时 `archi_detail` 取键名 → `archi_search` 补发现）与 `### 涉及模块` 的 graph / doc / api 三面列；模式判定读 `coverage` / `gaps.unowned` 事实（对「元素列表有无 `path`」的旧判据零命中）；graph 与 doc 只对已确定部分落笔、api 只到键名级影响（不写接口定义）；含「无归属锚点 / 未定拓扑写入风险」与「全局视角…MUST NOT 全量读取或逐元素取详情」；零架构域路径模板、零工具响应字段复述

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

## Module Contract

### `Backend.Core.Workflow`（`./packages/desktop/src-tauri/crates/core/workflow/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/prompts/proposal-planner.md` | 改 | 工具行换面（`detail` / `search` / `resolve` / `check` / `element` / `relation`）；架构盘点改 `archi_resolve(files = 锚点)` 取切片；模式判定改 `coverage` 事实（legacy Step 1）；自查句 `archi_drift` → `archi_check`；`archi_generate` → `archi_contract`（禁令句） |
| `src/prompts/dev-design-planner.md` · `code-analyze-planner.md` | 改 | 加 `archi_resolve`（「涉及模块 + 禁止修改模块 → 文件与资产落点」）与 `archi_trace`（只读确认方向与影响面）；`archi_api` → `archi_contract`；`archi_generate` → `archi_contract`；自查 `archi_drift` → `archi_check` |
| `src/prompts/test-design-planner.md` | 改 | 接口面来源 `archi_module` → `archi_detail`；工具行加 `archi_resolve` |
| `src/prompts/dev-design-evaluator.md` · `code-analyze-evaluator.md` | 改 | `archi_module` → `archi_detail`、加 `archi_resolve`（矩阵 `detail · search · resolve`；`code-analyze-evaluator` 的 CA9 读数同步换名） |
| `src/prompts/implementation-generator.md` | 改 | 「`archi_module` 定位」→「`archi_resolve` 定位」；自查「`archi_api`」→「`archi_check`」；零 `archi_contract` |
| `src/prompts/code-review-evaluator.md` | 改 | 工具行 `archi_module` → `archi_detail`、删 `archi_api`、加 `archi_resolve`；C11 正文改 `archi_detail` |
| `src/prompts/acceptance-evaluator.md` | 零改动 | 不点名任何 archi 工具（既有口径） |
| 其余 5 份（`proposal-evaluator` / `implementation-evaluator` / `test-design-evaluator` / `test-gen-evaluator` / `test-gen-generator`） | 零改动 | 零 archi 工具字样（含五个旧名）；8 改 + 6 零涉及 = 14 份 |
| `src/write/phase_table_test.rs` | 改（测试面随动） | `ARCHI_PROMPT_MATRIX` 由「8 份 md × 五维（`archi_module` / `archi_search` / `archi_api` / `archi_drift` / `archi_scaffold`）」换为「8 份 md × 八维（`archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check` / `archi_contract` / `archi_element` / `archi_relation`）」，与 `compose::archi_matrix` 同形；同文件的「14 份 md 零旧 archi 工具名」负向断言随五名退役 |

清单 ID 序与项数守卫（`src/write/phase_table_test.rs` 的 evaluator 语料段、`core/orchestration/src/finish_test.rs`）**零改动**——本批不动 Check List 项数，故 `desktop-change-orchestration` 不在本批涉及模块内。`phase_table_test.rs` 的 diff 限 `ARCHI_PROMPT_MATRIX` 与旧名负向断言两段（`T1–T14` / 语料份数断言逐字不变）。
