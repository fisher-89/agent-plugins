# desktop-phase-prompts Specification

## Purpose

桌面相位角色知识集中地：`core/workflow/src/prompts/` 下 14 个 md（6 executor + 8 evaluator，含 code-analyze 两份）作为 executor / evaluator 会话 prompt 主体的单一真源。每文件 = 角色定位（`## Role`）+ 阶段要求（输入 / 过程 / 输出 / 约束）+ evaluator 的 `## Check List`；文本静态，唯一运行时槽位为 `{{change}}`（由写面 `phase_next` 以记录 name 渲染）；经 `phase_table.rs` 编译期 `include_str!` 显式字面路径装配（无 `<role>` 间接读取）；文本为桌面端自持——按桌面端特性（七工具 / cwd=workspace root / change 名经模板槽位 / 静态脚本外置 / acceptance 可执行真实验收但不得影响生产数据）撰写与维护。

## Requirements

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

即 6 executor + 8 evaluator。`code-analyze` 为 test-only 工作流相位，executor / evaluator 双档俱在（`code-analyze-planner` / `code-analyze-evaluator`，装配见 `CODE_ANALYZE_STEPS` 相位表的 `include_str!` 字面路径）。code-review / acceptance 为 evaluator-only 相位，SHALL NOT 存在对应 executor md（`executor: None` 不变）。test-execution 为确定性相位，executor / evaluator 双档俱缺（`executor: None` / `evaluator: None`，与 archive 同形）——其「首败即交决策」语义由门禁步声明 `OnFail::Escalate` 承载（见 desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」与 desktop-change-orchestration「verdict fail 直接决策分叉」），MUST NOT 以角色 spec 存在性表达。每文件 SHALL 含角色定位（`## Role` 段：身份 / 职责自述）与阶段要求（输入 / 过程 / 输出 / 约束的桌面化表述；章节标题可按文件采用 Role / Task / Input / Output / Rules 等英文短标题，不要求逐文件同构）；8 个 evaluator 文件另 SHALL 含 `## Check List` 静态清单表（检查项 ID + 检查项 + 判断依据）。

**acceptance 与 code-review 的判据分工**：acceptance-evaluator SHALL 只按 `proposal.md` 的目标（验收标准）判断目标是否达成，并 SHALL 可自行构建 / 运行 / 执行测试做真实验收；其验收动作 MUST NOT 影响生产数据（数据库 / 应用启动类验证在临时副本或独立数据根进行）。代码级验收（范围蔓延、`不要修改` 清单、风险缓解措施可见性）SHALL 归 code-review-evaluator 的静态清单（C8 / C9 / C10），MUST NOT 在 acceptance 重复。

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

### Requirement: 模板槽位受控（仅 `{{change}}`）

每个 md SHALL 为静态文本：唯一允许的运行时模板槽位是 Tera 变量 `{{change}}`（由写面 `build_phase_response` 以记录 `name` 渲染，见 desktop-workflow-write-face「PhaseAgentSpec 静态化与通配符退役」）；MUST NOT 含 `<change>` / `<phase>` / `__CALL_AGENT` / `__MCP:*` / `__INCLUDE:*` / `__MODEL_*__` / `__DEV_TEAM_ROOT__` 或任何其它 `{{…}}` / `{%…%}` / `{#…#}` 模板标记。change 名只在 `{{change}}` 槽位出现（渲染后即产物路径与命令中的裸名）；phase / attempt 由 walker 按 provenance 盖戳，agent MUST NOT 回声。MUST NOT 出现「change 名由上下文行给出」类已退役措辞。

#### Scenario: 模板槽位扫描

- **WHEN** 全文扫描 14 个 md
- **THEN** 除 `{{change}}` 外无任何 `{{…}}` / `<change>` / `<phase>` / `__CALL_AGENT` / `__MCP:` / `__INCLUDE:` 等占位符或令牌字样
- **AND** 每份 md 至少一处 `{{change}}`，且以样例 change 名经 Tera 渲染后零占位残留

### Requirement: include_str! 显式字面路径装配

`core/workflow/src/write/phase_table.rs` 表条目 SHALL 以 `include_str!("prompts/<role>.md")` 显式字面路径装配 `PhaseAgentSpec.prompt`；MUST NOT 按 `<role>` 变量间接读取（无运行时文件 IO、无目录遍历、无动态字符串路径）。任何未被 `include_str!` 引用的 `prompts/*.md` SHALL 为可识别的废弃文件（无引用即死代码）。

#### Scenario: 显式路径无间接读取

- **WHEN** 审查 `phase_table.rs` 对 14 个 md 的装配方式
- **THEN** 每个 prompt 经 `include_str!("prompts/<role>.md")` 字面路径取得
- **AND** 无任何按 `<role>` / 变量拼接路径的动态读取调用

#### Scenario: 无引用即废弃

- **WHEN** 存在未被任何 `include_str!` 引用的 `prompts/*.md`
- **THEN** 该文件可被静态识别为废弃文件（不被装配进任何相位 prompt）

### Requirement: 桌面端特性适配（迁移是改写非搬运）

每个 md SHALL 适配桌面执行环境：只引用桌面七工具（read / grep / glob / ls / write / edit / bash）、**注入矩阵命中的 archi 工具**（五只读：`archi_module` / `archi_search` / `archi_api` / `archi_drift` / `archi_scaffold`；两模型写：`archi_element` / `archi_relation`；一生成物写：`archi_generate`——矩阵单源见 `desktop-archi-agent`「archi 工具面注入与 (phase, role) 矩阵」）与 cwd=workspace root；MUST NOT 携带插件 Agent / MCP 工具假设（`__MCP:spec_list__` / `__MCP:phase_log__` / `__MCP:workflow_files__` / `__MCP:test_detect_frameworks__` 等）；SHALL 明确**静态脚本由桌面端执行、agent 内不重复执行**（static-check / test-execution 等机械步骤已外置，agent 只做知识性工作，省 token 为显式约束）。原文的「迁移」已完成且源侧文件已随插件退役删除——本条自此为**防回退护栏**：新增或改写 md MUST NOT 反向携带插件时代的工具 / 令牌假设。

**archi 工具引用纪律**：仅矩阵命中该工具的角色 md SHALL 提及它——

| 角色 md | 可提及的 archi 工具 |
|---|---|
| `proposal-planner` | `archi_module` + `archi_search` + `archi_api` + `archi_scaffold` + `archi_element` + `archi_relation` + **`archi_generate`** |
| `dev-design-planner` | `archi_module` + `archi_search` + `archi_api` + `archi_drift` + `archi_scaffold` + `archi_element` + `archi_relation` + **`archi_generate`** |
| `dev-design-evaluator` | `archi_module` + `archi_search` |
| `test-design-planner` | **`archi_search` + `archi_module`** |
| `implementation-generator` | `archi_module` + `archi_api` + `archi_drift`（**零 `archi_generate`**：本相位不改契约，生成物恒新鲜） |
| `code-review-evaluator` | `archi_module` + **`archi_api`**（契约一致性判据 C11 取 `check` 的两轴读数） |
| `acceptance-evaluator` | 仅 `archi_module`（工具仍下发，prompt 侧不承诺） |

（`acceptance-evaluator` 的特殊口径：不点名任何 archi 工具——`archi_module` 仍由注入矩阵下发，prompt 侧不承诺）；未命中角色（`initialize` 相关、`test-gen`、`test-execution`、`code-analyze`、`archive` SpecSync、`acceptance-evaluator`，以及 `proposal-evaluator` / `test-design-evaluator` / `implementation-evaluator` / `test-gen-evaluator`）MUST NOT 提及任何 archi 工具——否则等于在 prompt 里许诺一个未下发的工具面（模型会尝试调用并被成员校验拒绝）。archi 工具的提及 SHALL 只给「何时用（定位 / 发现 / 读漂移 / 取模板 / 查接口面 / 写元素与边 / 生成生成物）」与「返回什么（邻接与三份资产、`modelFile` + `modelLine` 可直接 `edit`、漂移计数与明细、字段模板、写回的三通道响应与 `hash`、生成的三字段响应）」两类信息：MUST NOT 插值具体路径模板、MUST NOT 教模型拼架构域目录字面路径（路径知识归工具返回值，接口文件路径经 `archi_module` 的 `assets.interface.path` 取）、MUST NOT 复述字段形态长表（形态归 `archi_scaffold` 的返回值与写工具的参数面）。

**模型写面按相位分流**：

- **写权相位（`proposal-planner` / `dev-design-planner`）** SHALL 指示四件事：
  1. **写面与自查**——架构模型经 `archi_element` / `archi_relation` 维护（参数面即字段清单、坏文本零落盘；工具表达不了的才用 `write` / `edit` 手改——**口径**：「表达不了」= 批量整理与同层手排序；子树连续与关系组连续由写面自动维持，故 MUST NOT 把整份文件排序列为手改理由，md 侧保留简写即可）；只为**已确定**的元素与关系落笔，设计未定的留到 `dev-design`；写完用 `archi_drift`（`proposal` 无该工具时省）与 `archi_module`（结构诊断）自查。
  2. **设计顺序**——先画拓扑（边界与依赖），再定接触面（接口 `properties` / `$defs` 键），最后写理由（文档散文）；三者的落笔顺序 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
  3. **接口面纪律**——接口写在接口定义文件里（`archi_api` 的 `bootstrap` 取双草稿、`link` 算跨元素 `$ref`）；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），MUST NOT 编造导出**；改完导出面 MUST 同批改接口定义（**本相位是契约作者**；`implement` 相位不可改契约，见下条其余 md 的纪律）。
  4. **生成物与理由的落点（本变更新增）**——生成物过期时调 `archi_generate`（幂等、只增只改；**入口不在盘 / 接口面留白的新模块零产出是正常的**），MUST NOT 手改生成物；本 change 涉及元素的 `<叶段>.md`（理由）**由本相位写**，路径经 `archi_module` 的 `contractPath` 取（勿手拼目录），且 MUST NOT 在文档里列接口（导出名归 `.schema.json`）。

  该段 MUST NOT 复述字段形态长表（形态归 `archi_scaffold` 的返回值与写工具参数面），MUST NOT 把「读工具」「写工具」「生成工具」以外的 archi 工具名写进本相位；MUST NOT 要求 agent 记得或执行任何文件排序动作（写入序归工具）。
- **其余 12 份 md**（`test-design-planner` / `implementation-generator` / `test-gen-generator` / `code-analyze-planner` / 8 份 evaluator）SHALL 各含模型锁定表述：或为一句「**架构模型已锁**」并携落地指路（MUST NOT 尝试写模型；需要改模型时把需求写进产物（`design.md` / `tasks.md` / 评审结论）由 `dev-design` 相位落地，或提示用户改用架构页会话），或为只读规则行「**MUST NOT** 修改源码、变更文档、配置、架构模型」（`code-review-evaluator` / `acceptance-evaluator` 重写后采用后者，不再单列已锁句）。该表述 MUST 为**中文措辞**且 MUST NOT 含 ASCII 子串 `archi`（未命中档案的「零 archi 字样」断言在案），MUST NOT 指示任何路由 / 落账工具调用（evaluator md 仍 MUST 保持零 `backtrack` 字样，见「evaluator 知识不含落账 / 路由指令」）。
- **`implementation-generator` 的契约纪律句（本变更反转）**：该 md SHALL 含四条——① **不改契约**：接口定义（`.schema.json`）与模块文档（`.md`）在本相位受相位锁保护，改了会被拒，且校验失败时 MUST 守住「坏文本零落盘」；② **生成物新鲜度自查**：改完代码用 `archi_api` 的 `check` 看两轴（本相位无 `archi_generate`，据 `remedy` 的指路转告用户）；③ **两条出路**：代码与契约不符时先确认哪一方对——契约对就**改代码追上它**；契约确实不可实现或写错，就停下来说明冲突，由用户决定走 `backtrack` 回 `dev-design` 修订（或改用架构页会话）；④ **继承生成物类型**：本模块若已有 `<入口主干>.i.rs` / `.i.ts`（`dev-design` 的确定性生成步已产出），**先整读它**——类型定义以它为准，MUST NOT 在别的文件重复声明同名类型（会 `E0428`）；`impl` 块写在本模块任意手写文件。MUST NOT 再写「改了导出面就同批同步接口定义」一类正句（它把「改契约迎合代码」写成纪律）。
- **`test-design-planner` 的契约阅读纪律（本变更升级）**：该 md SHALL 说明 `archi_module` 的 `assets.interface` 是**用例派生的唯一来源**（不再只是「核对 `design.md` 是否一致」）——**有契约面时报** `$defs` 的非纯 `$ref` 类型与 `properties` 的 `x-function` 键作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块根**（无契约面才降级写源文件）；并 SHALL 明写三件事：① **接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代它**（既有「不得 grep 源文件导出声明或虚构条目」的禁令逐字保留，两者不冲突：前者读 schema、后者扫源码）；② 设计期只判**契约面覆盖**这一个静态事实（每个 op / type 至少一行用例），**覆盖率归因 MUST NOT 写进 `test-design.md`**（设计期没有任何执行数据，覆盖率是执行期事实）；③ 同一模块根可出现多次（每次配一个测试文件）。
- **`test-design-evaluator` 的判据增量（本变更新增）**：该 md 的 Check List SHALL 扩到 **T10**——T8-U1 的三级标题左侧放宽为「文件路径**或模块根路径**」、T2 的「被测文件或模块」列与 heading 左侧**双向一致**（模块根同判）、新增 T10「契约面覆盖：有契约面时 schema 的每个 `x-function` 键与每个非纯 `$ref` 的 `$defs` 类型都有 `#### 待测功能` 条目」。T1–T9 既有判据逐字保留。
- **`code-review-evaluator` 的 C11（本变更新增）**：该 md 的工具行 SHALL 补 `archi_api`（取 `check` 的 findings / artifact 读数），Check List SHALL 追加 **C11「契约声明的行为在代码中已实现，且实现与模块文档的描述一致」**：逐条对照变更涉及元素的 `<叶段>.schema.json`（`x-function.description` 与 `$defs`）与同目录 `<叶段>.md`，检查对应代码是否存在、行为是否吻合。三条边界 MUST 写明：① **名字存在性不归本条**（`apiMissing` 已机器判定，见 implement 的 archi-check）；② **「无契约面」不等于 fail**——按 `archi_module` 的 `assets.interface.abstract` 判，「接口未写」/「接口面留白」记 pass 并注明，「接口文件不可解析」记 fail；③ 覆盖面只到本次变更涉及的模块（`git diff` 命中的元素），不做全仓契约巡检。MUST NOT 写「与 C3 的分工」一类元规则（易与 C3 实际文本漂移），MUST NOT 复述 `apiMissing` 的判据。
- **两半必须对称**：写权指示与「已锁」指路 MUST 按同一张 `(phase, role)` 白名单落地（`proposal` / `dev-design` 的 executor 为写权侧，其余全部为锁定侧）——只写一半（例如 `implement` 既不说明已锁、也不指示写面）会让模型在拒绝串之外没有第二次机会知道边界。写权侧提及**写工具**，锁定侧 MUST NOT 提及任何 archi 工具名（含两模型写工具与 `archi_generate`；例外是命中矩阵的角色 md：`implementation-generator` 命中三只读工具、`code-review-evaluator` 命中 `archi_module` + `archi_api`，但两者 MUST NOT 提及 `archi_generate`）。

#### Scenario: 只引桌面七工具与矩阵命中的 archi 工具

- **WHEN** 审查 14 个 md 的工具引用
- **THEN** 通用工具仅出现 read / grep / glob / ls / write / edit / bash 七项，无任何 `__MCP:*` 调用
- **AND** archi 工具只出现在矩阵命中该工具的角色 md 内（`proposal-planner` → `module` / `search` / `api` / `scaffold` / `element` / `relation` / `generate`；`dev-design-planner` → `module` / `search` / `api` / `drift` / `scaffold` / `element` / `relation` / `generate`；`dev-design-evaluator` → `module` / `search`；`test-design-planner` → `search` / `module`；`implementation-generator` → `module` / `api` / `drift`；`code-review-evaluator` → `module` + `api`；`acceptance-evaluator` 零 archi 工具字样——工具仍下发但 prompt 侧不承诺），其余 md 零 archi 工具字样（含 `archi_generate` 与两写工具零命中）
- **AND** 无插件侧 `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 片段注入标记

#### Scenario: archi 工具只给用法不给路径

- **WHEN** 读取命中角色的 md 内 archi 工具表述
- **THEN** 只含「何时用（定位 / 发现 / 读漂移 / 取模板 / 查契约面 / 写元素与边 / 生成生成物）」与「返回什么（邻接、文档引用、`modelFile` + `modelLine` 可直接 `edit`、漂移计数与明细、字段模板、写回三通道与 `hash`、生成三字段与零产出）」；不含具体路径模板、不含教模型拼架构域目录字面路径的措辞、不含字段形态长表（形态归 `archi_scaffold` 与写工具参数面）

#### Scenario: 写权相位含设计顺序与留白写法

- **WHEN** 读取 `proposal-planner.md` 与 `dev-design-planner.md`
- **THEN** 两者均含写工具句（点名 `archi_element` / `archi_relation` 为写面、「工具表达不了的才手改」）、设计顺序句（「先拓扑、后接触面、最后理由」同义表述）与接口面纪律句（`archi_api` 的 `bootstrap` / `link`；空 schema 形态 `$defs {}` + `properties {}`；MUST NOT 编造导出）；两者均含 `archi_generate` 句（含「零产出正常」语义）与「MUST NOT 手改生成物」；`proposal-planner` 另含 md 责任句（本 change 元素的 `.md` 由本相位写、路径经 `contractPath` 取）；两者均零字段形态长表、零架构域路径模板

#### Scenario: implementation-generator 契约纪律句反转

- **WHEN** 读取 `implementation-generator.md`
- **THEN** 含「不改契约（受相位锁）」「用 `archi_api` 的 `check` 自查生成物新鲜度」「两条出路（改代码追上契约 / 停下述冲突由用户 backtrack）」三要素，并含**第四要素「继承生成物类型」**（先整读 `<入口主干>.i.*`、类型以它为准、MUST NOT 重复声明同名类型「会 `E0428`」、`impl` 写在本模块手写文件）；对「同批同步接口定义」「生成物过期用既有命令重生成」两类正句零命中；其 archi 工具集合仍为 `archi_module` / `archi_api` / `archi_drift` 三名（不新增 `archi_generate`）

#### Scenario: 写权相位指示写面与自查

- **WHEN** 读取 `proposal-planner.md` 与 `dev-design-planner.md`
- **THEN** 两者均含写工具句（点名 `archi_element` / `archi_relation` 为写面、「工具表达不了的才手改」的边界）与自查句（`archi_drift` / `archi_module`）；`proposal-planner` 另含「只为已确定元素落笔」一句；两者均零字段形态长表、零架构域路径模板；两者 MUST NOT 再出现「无专用写工具」一类已失效的绝对表述，亦 MUST NOT 出现「重排文件」一类把整份文件排序推给 agent 的表述；两者 MUST NOT 出现「（实现相位同一条）」一类把契约作者纪律复制到实现相位的括注

#### Scenario: test-design-planner 读接口定义而非 grep 源码

- **WHEN** 读取 `test-design-planner.md`
- **THEN** 含 `archi_module` 的两句用法：**用例派生的唯一来源**（`$defs` 非纯 `$ref` 类型 + `properties` 的 `x-function` 键 ⇒ `#### 待测功能`；三级标题左侧写模块根）与「接口定义是手写真相、MUST NOT 用 grep 源码导出替代它」的边界句；另含「设计期只判契约面覆盖」「覆盖率归因 MUST NOT 进 `test-design.md`」两句；「不得 grep 源文件导出声明或虚构条目」的既有禁令逐字仍在场

#### Scenario: 有契约面时按模块根分章并派生待测功能

- **WHEN** 读取 `test-design-planner.md` 与 `test-design-evaluator.md`，对照某有契约面模块的 `test-design.md`
- **THEN** 三级标题形如 `[模块根路径] -> [测试文件路径]`（同一模块根可出现多次）、`#### 待测功能` 的条目与 schema 的 `x-function` 键 + 非纯 `$ref` 的 `$defs` 类型**一一对应**；evaluator 的 Check List 含 T8-U1（左侧放宽为「文件或模块根」）、T2（双向一致）与 T10（契约面覆盖）；`test-design.md` 全文零覆盖率归因字样（该归因归 test-execution 的决策步）

#### Scenario: code-review C11 只判语义一致性

- **WHEN** 读取 `code-review-evaluator.md`
- **THEN** 工具行含 `archi_api`；Check List 含 C11，其判断依据只锚「契约声明的行为在代码中是否落实」，并写明三条边界（名字存在性归 `apiMissing` / 无契约面按 `assets.interface.abstract` 记 pass 并注明 / 覆盖面只到本次变更涉及的模块）；零「与 C3 的分工」类元规则、零 `apiMissing` 判据复述、零落账与路由指令

#### Scenario: 静态脚本外置声明

- **WHEN** 读取 executor / evaluator md 中对 static-check / test-execution 等机械步骤的表述
- **THEN** 含「由桌面端执行、agent 内不重复执行」类说明，agent 不承担重复运行测试执行门禁或静态检查脚本的职责
- **AND** acceptance 的构建 / 运行 / 测试动作以「验收手段」定位与上述门禁区分，不构成重复执行门禁

#### Scenario: 其余十二份含模型锁定表述且不越权

- **WHEN** 逐份读取其余 12 个 md
- **THEN** 各含模型锁定表述（「架构模型已锁」+ 需求写进产物交由 `dev-design` 落地的指路，或只读规则行「MUST NOT 修改源码、变更文档、配置、架构模型」）；该表述为中文措辞、零 ASCII `archi` 字样；8 份 evaluator md 仍零 `backtrack` / `phase_log` / `phase_next` 字样；未命中工具面的 md 零 archi 工具名（`archi_element` / `archi_relation` / `archi_generate` 同样零命中）

### Requirement: evaluator 知识不含落账 / 路由指令

8 个 evaluator md MUST NOT 含 "Call phase_log" / `phase_next` / `phase_start` / `backtrack` 等落账或路由指令（落账由 walker 代写；这些名字属插件时代的 MCP 工具面，桌面端不存在）；evaluator SHALL 只产出评估结论（经 `finish_step` 工具收口，形状见 desktop-change-orchestration「evaluator 输出协议瘦身」），MUST NOT 指示用 Write/Edit/Bash 写 `eval.json` / `workflow.json`。

#### Scenario: evaluator md 零落账指令

- **WHEN** 读取 8 个 evaluator md
- **THEN** 无 phase_log / phase_next / phase_start / backtrack 调用指令
- **AND** 无「写入 eval.json / workflow.json」指令；输出面仅为经 `finish_step` 提交的评估结论

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/prompts/`（14 份 md） | 相位角色知识单一真源 | 6 executor + 8 evaluator；静态文本 + 唯一模板槽位 `{{change}}`；`code-analyze-planner` / `code-analyze-evaluator` 两份**登记入表**（此前漏登导致 spec 计数漂移）；test-execution 确定性相位零角色文件 |
| `crates/core/workflow/src/write/phase_table.rs` | 静态装配单源 | 14 条 `include_str!("../prompts/<role>.md")` 字面路径；`CODE_ANALYZE_EXECUTOR_PROMPT` / `CODE_ANALYZE_EVALUATOR_PROMPT` 与其余 12 条同权 |
| `crates/core/workflow/src/prompts/*.md`（矩阵命中 6 份：proposal-planner / dev-design-planner / dev-design-evaluator / test-design-planner / implementation-generator / code-review-evaluator） | 角色知识补充 | 各补 archi 工具「何时用 / 返回什么」一句（按矩阵勾选，不越权提及未下发工具）；仅 `{{change}}` 槽位、零 MCP、零路径模板、零写模型指令 |
| `crates/core/workflow/src/prompts/*.md`（其余 8 份） | 零 archi 字样 | 矩阵未命中者（含 `acceptance-evaluator`）MUST NOT 出现任何 archi 工具字样（防"许诺未下发工具面"） |
| `crates/core/workflow/src/write/phase_table.rs`（装配零改动） | 装配零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；工具面真源仍在 infra 挂载清单，prompt 不含工具清单真源 |

### 模块增量：架构规则与 agent prompt 同步（archi-rule-agent-prompt-sync）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/prompts/proposal-planner.md` | 写权相位 | 工具行补 `archi_module` / `archi_scaffold`；写面句（`write` / `edit` 维护模型、「只为已确定元素落笔」、写完自查） |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 写权相位 | 工具行补 `archi_drift` / `archi_scaffold`；写面自查句 |
| `crates/core/workflow/src/prompts/implementation-generator.md` | 锁定相位 + 已有 `archi_api` | 工具行补 `archi_drift`（改完代码自查未声明依赖）；补「架构模型已锁」一句 |
| `crates/core/workflow/src/prompts/*.md`（其余 11 份） | 锁定相位 | 各补「架构模型已锁」一句（中文、零 ASCII `archi`、零路由工具指示） |
| `crates/core/workflow/src/prompts/dev-design-evaluator.md` / `test-design-planner.md` / `code-review-evaluator.md` / `acceptance-evaluator.md` | 矩阵不变 | 工具行逐字不变；仅补「已锁」一句 |
| `crates/core/workflow/src/write/phase_table.rs` | 装配零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；工具面真源仍在 infra 挂载清单 |

### 模块增量：写权相位补接口面纪律（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/prompts/proposal-planner.md` | 写权相位角色知识 | 工具行补 `archi_api`（`bootstrap` 取双草稿 / `link` 算 `$ref`）；写面句追加「设计顺序」（先拓扑、后接触面、最后理由）与「接口面留白写空 schema、不编造导出」；零路径模板、零字段长表 |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 写权相位角色知识 | 同上；工具行补 `archi_api`（矩阵已补该格）；既有 `archi_drift` / `archi_scaffold` 行逐字保留 |
| `crates/core/workflow/src/prompts/implementation-generator.md` | 锁定相位角色知识 | 单加一句「改了导出面就同批同步接口定义 + `archi_api` 的 `check` 自查」；工具行三名逐字不变 |
| `crates/core/workflow/src/prompts/*.md`（其余 11 份） | 锁定相位角色知识 | **零改动**（工具行与「已锁」句逐字不变；`archi_api` 零新增提及） |
| `crates/core/workflow/src/write/phase_table.rs` | 静态装配单源 | 14 条 `include_str!` 字面路径与角色表逐字不变 |

### CLI: 相位 prompt 断言面

| 项 | 变化 | 描述 |
|---|---|---|
| 三份 md 的断言 | 新增 / 改写 | 工具清单按新表断言；设计顺序三句 + 空 schema 句 + 接口同步句在场；`proposal-planner` / `dev-design-planner` 零字段长表与零路径模板仍绿 |
| 其余 11 份 | 零改动 | 零 archi 工具字样 / 零 `backtrack` / 零占位符三条断言逐字不变 |

### 模块增量：手改出口口径校正（toml-sorting-and-layout）

主基线既有行逐字沿用；本变更受影响模块如下（只校正 spec 侧对「手改出口」适用边界的引述，md 字节零改动）：

### Component: `crates/core/workflow/src/prompts/`

| 项 | 变化 | 描述 |
|---|---|---|
| `prompts/proposal-planner.md` / `prompts/dev-design-planner.md` | **零改动** | 现文「工具表达不了的才手改 `write` / `edit`」不含「重排」字样，与规范化相容；本 delta 校正的是 spec 侧对该句适用边界的引述（`重排文件` → `批量整理 / 同层手排序`），md 字节不变、`include_str!` 装配面不变 |
| 其余 12 份 md | 零改动 | 工具引用纪律、锁定表述、零 `backtrack` 断言逐字不变 |
| `crates/core/workflow/src/write/phase_table.rs` / `phase_table_test.rs` | 零改动 | 装配路径与既有断言（含「无专用写工具」零残留的机械守卫）逐字不变；本 delta 不新增断言串 |

### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `PhaseAgentSpec.prompt` 装配面 | 零改动 | 14 份 md 的 `include_str!` 字面路径与内容逐字不变 |
| 注入矩阵 / 工具面 | 零改动 | 写权相位与锁定相的 `(phase, role)` 白名单、下发工具清单逐字不变 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 知识骨架（`archi-knowledge.md`） | 零字节改动：口径校正落在本 delta 与 `desktop-archi-agent` 的 spec 文本，不进骨架（1777 B / 1800 B 门限不动） |
| 前端 / IPC | 与本变更无交集 |

### 模块增量：prompt 面的 archi_generate 与契约纪律反转（archi-generator-access-gap）

主基线既有行逐字沿用；本变更受影响模块如下：

#### CLI: `crates/core/workflow/src/prompts/*.md`

| 文件 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` | 改 | 补 `archi_generate` 句（含零产出正常）+ md 责任句（`contractPath` 取路径）；接口面纪律去掉「实现相位同一条」 |
| `dev-design-planner.md` | 改 | 补 `archi_generate` 句；删「（实现相位同一条纪律）」 |
| `test-design-planner.md` | 改 | 补 `archi_module` 用法 + 接口定义优先于 grep 的边界句（4b 禁令逐字保留） |
| `implementation-generator.md` | 改 | 契约纪律三要素（不改契约 / `check` 自查 / 两条出路）；零「同批同步接口定义」、零「既有命令」 |
| 其余 10 份 md | 零改动 | 矩阵未命中者 MUST NOT 出现 archi 工具字样（防许诺未下发工具面） |

### 模块增量：契约面三处 prompt 改写与 C11 / T10 判据（archi-contract-in-change-flow）

主基线既有行逐字沿用；本变更受影响模块如下：

#### CLI: `crates/core/workflow/src/prompts/*.md`

| 文件 | 变化 | 描述 |
|---|---|---|
| `test-design-planner.md` | 改 | 4a 三级标题左侧「有契约面写模块根 / 否则写源文件」；4b `#### 待测功能` 从 schema 派生；4c 用例覆盖契约声明场景 + 场景异常 + 边界；自检「契约面每个 op / type 至少一行用例」；明写覆盖率归因 MUST NOT 进产物 |
| `test-design-evaluator.md` | 改 | T8-U1 左侧放宽为「文件或模块根」；T2 双向一致同判；新增 T10；T1–T9 逐字保留 |
| `implementation-generator.md` | 改 | 契约纪律补第 ④ 条「继承生成物类型」（先整读 `.i.*`、不重复声明、`impl` 另置）；①②③ 与工具三名逐字不变 |
| `code-review-evaluator.md` | 改 | 工具行补 `archi_api`；Check List 追加 C11（三条边界写死）；既有 C1–C10 逐字保留 |
| 其余 10 份 md | 零改动 | 工具引用纪律、锁定表述、零 `backtrack` / 零落账指令断言逐字不变（`proposal-planner` / `dev-design-planner` 亦零改动——本轮不加「勿跑 cargo」类禁令） |

#### API: 装配面

| 项 | 变化 | 描述 |
|---|---|---|
| `phase_table.rs` 的 `include_str!` 装配 | 零改动 | 14 条字面路径与角色表逐字不变 |
| 注入矩阵 | 见 `desktop-archi-agent` | 本能力只登记 prompt 侧引用纪律，工具面真源仍在 infra |
