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

每个 md SHALL 适配桌面执行环境：只引用桌面七工具（read / grep / glob / ls / write / edit / bash）、**注入矩阵命中的 archi 工具**（五只读：`archi_detail` / `archi_search` / `archi_resolve` / `archi_trace` / `archi_check`；两模型写：`archi_element` / `archi_relation`；一协议格式化：`archi_contract`——矩阵单源见 `desktop-archi-agent`）与 cwd=workspace root；MUST NOT 携带插件 Agent / MCP 工具假设（`__MCP:*` 等）；**静态脚本外置的声明按相位收窄**（逐字沿用）。本条自此为**防回退护栏**：新增或改写 md MUST NOT 反向携带插件时代的工具 / 令牌假设。

**archi 工具引用纪律**：仅矩阵命中该工具的角色 md SHALL 提及它——

| 角色 md | 可提及的 archi 工具 |
|---|---|
| `proposal-planner` | `archi_detail` + `archi_search` + `archi_resolve` + `archi_check` + `archi_element` + `archi_relation`（**零 `archi_contract` / 零 `archi_trace`**：协议与影响面不在本相位） |
| `dev-design-planner` | `archi_detail` + `archi_search` + `archi_resolve` + `archi_trace` + `archi_check` + `archi_contract` + `archi_element` + `archi_relation` |
| `code-analyze-planner` | 同 `dev-design-planner`（test-only 协议作者，工具面同式） |
| `dev-design-evaluator` | `archi_detail` + `archi_search` + `archi_resolve` |
| `code-analyze-evaluator` | `archi_detail` + `archi_search` + `archi_resolve` |
| `test-design-planner` | `archi_search` + `archi_detail` + `archi_resolve` |
| `implementation-generator` | `archi_detail` + `archi_resolve` + `archi_check`（**零 `archi_contract`**：本相位不改协议） |
| `code-review-evaluator` | `archi_detail` + `archi_resolve`（**零 `archi_check`**） |
| `acceptance-evaluator` | 不点名任何 archi 工具 |

未命中角色 MUST NOT 提及任何 archi 工具；archi 工具的提及 SHALL 只给**工具名与何时用**；**MUST NOT 复述工具响应字段、参数结构、返回形状或路径键**（`modelFile` / `modelLine` / `contractPath` / **`apiPath`**（旧 `schemaPath` / `generatedPath` 已退役）/ `assets.interface` / `fileHash` / `region` / `frontier` 等一律不进 prompt；`coverage` / `gaps` 是全局视角句的指定读数，不属此列）；**schema 词汇（`$defs` / `x-function` / `$ref`）已退役**，prompt 内零命中；MUST NOT 插值具体路径模板、MUST NOT 教模型拼架构域目录字面路径。

**模型写面按相位分流（拓扑 / 登记两段 handoff）**：

- **判据一句话**：`graph/model/*.toml` 一个文件两种身份——**拓扑**（真值来自人的决策）与**登记簿**（真值来自代码与磁盘事实）。**该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。**
- **矩阵（两列判据对象名的并集恰九值）**：

  | 拓扑（判据对象四项） | 登记簿（判据对象五项） |
  |---|---|
  | 元素存在 → `elementExists` · `kind` → `kind` · 父子层级 → `hierarchy` · 关系存在 + 方向 → `relation` | `path` → `path` · `entry` → `entry` · 关系名（`relation.apis` / `relation.types`）→ `relationApis` · **协议声明 → `api`（旧 `schema`）** · 模块文档 → `doc` |
  | `desc` / `summary` / `metadata`——**零判据对象、不入 `FixScope`** | —（登记面不出产自由文本字段） |

  - **两处口径**：① **两份契约资产在登记列**——**协议**（i 文件）与模块文档（`.md`）不是模型字段，但真值与 `path` / `entry` / `apis` / `types` 同源、处置同段，故随登记列入表，`FixScope` 的 **`Api`**（旧 `Schema`）/ `Doc` 两值即它们；② **三个自由文本字段不入枚举**（`desc` / `summary` / `metadata` 零判据）。
  - **对象清单同一份**：矩阵两列中作为判据对象出现的名字 MUST ⊆ `FixScope` 九值名字集（`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / **`api`** / `doc`）且两列并集恰为该九值；矩阵 MUST NOT 表达相位。
  - **三层锚点环闭合**：矩阵 → 三份 planner md 与知识骨架的措辞 → `FixScope` 的九值 → `FIX_HINT` 的两段；任一环改动都必须让其余环的机械断言同批更新。
- **`proposal-planner`（拓扑相位）** SHALL 指示八件事：
  1. **拓扑定稿**——元素与边经 `archi_element` / `archi_relation` 维护；只为**已确定**的元素与关系落笔，设计未定的拓扑写入「风险」或待决问题。
  2. **登记预测**——`path` / `entry` / **`api` 三态** / `apis` / `types` 按当前认识写（真值在 dev-design 定稿）。
  3. **文档初稿**——仅对模型已声明的元素写模块文档（理由）初稿，路径经 `archi_detail` 取；本次新建元素先 `archi_element` 登记再写初稿；文档 MUST NOT 列接口（导出名归**协议文件**）。
  4. **两条禁令**——MUST NOT 写协议文件（`.i.rs` / `.i.ts` 归 dev-design / code-analyze）、MUST NOT 调 `archi_contract`（`format` 的对象是协议文件，本相位没有可刷的东西）。
  5. **范围单形态**——写 `### 涉及模块` + 可选 `### 禁止修改模块`，不写文件级清单；架构契约资产清单归 `design.md`。
  6. **测试范围不在 proposal**。
  7. **自查**——写完用 `archi_check` 与 `archi_detail` 自查；`entry` / `apis` / 协议 / doc 类问题属下游相位职责，本相位只处理拓扑类。
  8. **架构盘点与三面表**——先以 explore 代码锚点收敛架构切片：一次 `archi_resolve(files = 锚点)` 取归属与一跳；无归属锚点为候选新模块（显式标为新增并给 `kind` 与预期 `path`）；`### 涉及模块` 按「模块 FQN / 处理 / 预期 path / graph / doc / api」列表；api 只到键名级影响（不写协议）。
- **`dev-design-planner` / `code-analyze-planner`（登记与接触面相位）** SHALL 指示五件事：
  1. **登记定稿与源码文件范围**——`path` / `entry` / **`api` 三态** / `relation.apis` / `relation.types` 按代码与磁盘事实定稿；**变更清单是源码文件范围的唯一权威**；用 `archi_resolve` 一次把「涉及模块 + 禁止修改模块」展开为源码文件与契约资产落点；`archi_trace` 只读确认依赖方向与影响面；覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单。
  2. **协议与理由**——**协议文件用原生语言手写**（Rust `trait Ops` 默认体（单行转发 `super::` 同名实现）+ 空 `impl Ops for ()` 见证 + `#[path = "<入口主干>.i.rs"] pub mod _api;`；TS `export declare` + `satisfies typeof _api.<名>` 见证 + `import type * as _api from './x.i'`）——**`api` 省略时地址由 `entry` 派生（`<入口主干>.i.<ext>`）；无对外约定就写 `api = "none"`，MUST NOT 编造导出**；写闸只查语法 + 命名，跨元素判据由 `archi_check` 轮末报。理由写模块文档（定稿）。本次新建 / 补登记的元素先 `archi_element` 登记，再写模块文档与协议文件。**`archi_contract(action = "bootstrap")` 已退役（零命中）**。
  3. **协议头注释块与格式化**——`archi_contract(action = "format")` 刷协议头注释块（规则 R0），MUST NOT 手改头注释块；零产出是正常形态。**`archi_contract(action = "generate")` 已退役（零命中）**。
  4. **MUST NOT 改拓扑**——缺元素 / 缺边 / `kind` 错不是本相位可修的东西：停下并说明，由用户裁决 `backtrack` 回 proposal（或改用架构页会话）。
  5. **自查**——`archi_check` 与 `archi_detail` 双查；`code-analyze` 另加**执行前提**（逐字沿用）。
- **`code-analyze-planner` 的执行前提**：逐字沿用。
- **设计顺序（跨相位）**：`proposal` 先边界与依赖（拓扑）；`dev-design` / `code-analyze` 再定接触面（**协议声明**）、最后写理由（文档散文）。
- **`test-design-planner` 的契约资产核对**：该 md SHALL 说明 `archi_detail` 返回的**接口面**是**测试面的唯一来源**——有效协议时把每个操作与每个具名类型（纯引用除外）作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块 FQN**；测试范围 SHALL 以 proposal 的 `### 涉及模块` 为上限。并 SHALL 明写七件事：① **协议是手写真相**（MUST NOT 用 grep 源码导出的方式替代它）；② 设计期只判**契约面覆盖**这一个静态事实，覆盖率归因 MUST NOT 写进 `test-design.md`；③ 章节粒度（逐字沿用）；④ 契约资产核对（模块文档 / **协议文件** / 模型声明；必须先在盘，缺失时在 `## 不可测试项` 如实记录）；⑤ 契约与 `design.md` 一致性核对（`design.md` 的公共 API / 类型新增或修改条目必须能在**协议声明**找到对应 op / 具名类型，否则在 `## 不可测试项` 点名登记；**接口面留白（`api = "none"`）时 `design.md` 明写留白与原因**，用例条件取 `design.md` 与 spec）；⑥ `## 间接覆盖`；⑦ 测试文件清单唯一表达。该 md MUST NOT 复述**协议写法词汇**（`trait Ops` / `export declare` 等语法教学不进 test-design 语料；接口面的派生输入由 `archi_detail` 载荷给出）。
- **清单 ID 序的消费面**：逐字沿用（T1–T14；`finish_step` 的 `id.enum` 由 `checklist_entries(prompt)` 派生）。
- **test-gen 清单 ID 序**：逐字沿用（G1–G9）。
- **`test-design-evaluator` 的 T11**：对象为 `design.md` 变更清单中的架构契约资产（模块文档 / **协议文件** / 架构模型声明）；「由桌面端检查工具承接」不构成落地证据。
- **`implementation-generator` 的契约纪律句**：① **不改协议**（协议与模块文档受相位锁 / 纪律保护；写闸坏文本零落盘）；② **协议未就位 / 对不上时按 `archi_check` 逐条修**（本相位无 `archi_contract`，据响应指路转告用户）；③ **两条出路**（协议对就**改代码追上它**；协议确实不可实现或写错，就停下来说明冲突，由用户裁决 `backtrack` 回 dev-design）；④ **继承协议类型**——先整读**协议文件**（`.i.*`），**类型以它为准，MUST NOT 重复声明同名类型**；实现 `use` 协议（`use …::_api::*` / `import type * as _api`），签名见证合规（空 `impl Ops for ()` / `satisfies typeof _api.x`）；⑤ **红线**：实现文件不得把协议当生成物改写（协议是手写真相）。
- **`code-analyze-evaluator` 的 CA9 与 `code-review-evaluator` 的 C11**：CA9 核对**协议文件在盘**（留白 `api = "none"` 也算合法态）与模型已声明接口面；C11 判「契约声明的行为在代码中已实现」，名字存在性不归本条、无契约面记 pass 并注明、覆盖面只到本次变更涉及的模块；C11 的接口面读数经 `archi_detail`。
- **其余 md 的写入约束按产物风险分档**：逐字沿用（锁定句 MUST NOT 含 ASCII 子串 `archi`、evaluator md 零 `backtrack` 字样）。
- **两半的落点**：逐字沿用（`implementation-generator` 命中 `archi_detail` / `archi_resolve` / `archi_check`、`code-review-evaluator` 命中 `archi_detail` + `archi_resolve`、`code-analyze-evaluator` 命中 `archi_detail` + `archi_search` + `archi_resolve`，三者 MUST NOT 提及 `archi_contract`）。

#### Scenario: 只引桌面七工具与矩阵命中的 archi 工具

- **WHEN** 审查 14 个 md 的工具引用
- **THEN** 通用工具仅出现 read / grep / glob / ls / write / edit / bash 七项，无任何 `__MCP:*` 调用
- **AND** archi 工具只出现在矩阵命中该工具的角色 md 内（`proposal-planner` → `detail` / `search` / `resolve` / `check` / `element` / `relation`——**零 `archi_contract` / 零 `archi_trace`**；`dev-design-planner` 与 `code-analyze-planner` → 全八名；`implementation-generator` → `detail` / `resolve` / `check`；`code-review-evaluator` → `detail` + `resolve`；`acceptance-evaluator` 零 archi 工具字样），其余 md 零 archi 工具字样；`archi_module` / `archi_drift` / `archi_api` / `archi_scaffold` / `archi_generate` 十四份内零命中
- **AND** 无插件侧 `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 片段注入标记

#### Scenario: archi 工具只给工具名与用途

- **WHEN** 读取命中角色的 md 内 archi 工具表述
- **THEN** 只含工具名与「何时用」的用途标注（发现 / 定位 / 坐标 / 拓扑与影响面 / 判定 / 契约产物 / 元素写 / 关系写）；不含工具响应字段 / 参数结构 / 返回形状 / 路径键（`modelFile`、`modelLine`、`contractPath`、`schemaPath`、`generatedPath`、`assets.interface`、`$defs`、`x-function`、`fileHash`、`region`、`frontier` 等零命中——`coverage` / `gaps` 是全局视角句的指定读数，不属此列）；不含具体路径模板、不含教模型拼架构域目录字面路径的措辞、不含字段形态长表

#### Scenario: implementation-generator 契约纪律句换协议口径

- **WHEN** 审查 `implementation-generator.md` 的契约纪律段
- **THEN** 含「不改协议」「`archi_check` 逐条修」「两条出路」「先整读协议文件、类型以它为准、MUST NOT 重复声明同名类型」「`use` 协议 / 见证合规」五条；`archi_contract` 零命中；「继承生成物类型」句零命中（「生成物」改「协议」）；锁定句零 ASCII 子串 `archi`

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

#### Scenario: code-review C6 限定在修改范围

- **WHEN** 读取 `code-review-evaluator.md` 的 C6 行
- **THEN** C6 判据写明「检查修改范围的命名、注释、结构是否与既有模式一致」（可读性判据收在修改范围内，不做全仓风格巡检）；Process 不复述该边界（单点在 C6 行）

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

#### Scenario: dev-design / code-analyze 指示协议写法与 format

- **WHEN** 审查 `dev-design-planner.md` 与 `code-analyze-planner.md` 的协议相关段
- **THEN** 两 md 均含：① 协议文件用原生语言手写（Rust `trait Ops` 默认体 + 空 `impl Ops for ()` 见证 + `#[path] mod _api` 接线；TS `export declare` + `satisfies`）；② `api = "none"` 表达「无对外约定 / 尚未定义」，禁止编造导出；③ `archi_contract(action = "format")` 刷头注释块、`MUST NOT` 手改块内文本；④ 写闸只查语法 + 命名、跨元素判据由 `archi_check` 报；⑤ 零 `bootstrap` / `generate` / `.schema.json`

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

#### Scenario: 矩阵与枚举环闭合

- **WHEN** 对拍 `desktop-phase-prompts` 矩阵两列判据对象名与 `FixScope` 九值
- **THEN** 并集恰九值且含 `api`（`schema` 零命中）；两列零相位名；三份 planner md 的措辞与矩阵同批（`api` 换名一致）；`archi_knowledge_test.rs` 的可指对应断言仍绿

#### Scenario: 三个自由文本字段标明零判据

- **WHEN** 读矩阵的拓扑列
- **THEN** `desc` / `summary` / `metadata` 三项出现且被明写为「零判据对象、不入 `FixScope`」；`FixScope::ALL` 的 `as_str` 集合里三项零命中（反向断言）；矩阵旁注不出现「等」一类开放式收尾

#### Scenario: 矩阵不表达相位

- **WHEN** 审查 `FixScope` / `FixTarget` 的全部取值与 `layer()` 实现，以及矩阵两列的行文
- **THEN** 零相位名（`proposal` / `dev-design` / `code-analyze` / `implement` 逐一零命中）、`layer()` 只返两值

#### Scenario: schema 词汇在 prompt 语料内零命中

- **WHEN** 对 14 个 md 做机械检查
- **THEN** `.schema.json` / `x-function` / `x-class` / `x-constructor` / `x-static` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` 全零命中；`schemaPath` / `generatedPath` 零命中（路径键表换 `contractPath` / `apiPath`）；`api = "none"` 与「协议文件」「`trait Ops`」「`export declare`」在命中写权的三份 planner md 内逐名在场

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
- 判据：`dev-design-evaluator` 的 D10 与 `code-analyze-evaluator` 的 CA2 SHALL 各增补四条归属判据——① 每个变更文件恰在一个模块分组或无归属；② 分组与归属读数一致（MUST NOT 把覆盖内的文件塞进无归属，也 MUST NOT 把覆盖外的文件挂进模块）；③ 无归属逐条写原因；④ 模型已声明入口的模块必须写出该字段。两条另 SHALL 含契约一致性判据：本次修改意图为行为变化的模块，`design.md` 的公共 API / 类型新增或修改条目必须与接口定义一致（同名 / 同签名 / 同类型）；接口定义留白时 `design.md` 必须明写留白与原因。两条的变更清单覆盖判据 SHALL 覆盖 proposal `### 涉及模块` 与 AC，契约资产入清单，禁止修改模块翻译文件记录在 `### 禁止修改文件` 且不入清单。`dev-design-evaluator` 的 D10 另 SHALL 含术语 / 文案影响面判据：术语 / 文案口径 / 协议形态或旧符号改名类变更，须核对变更清单是否覆盖涉及模块内旧词的随动引用（含仅注释 / 文案级的文件）；`design.md` 声明零文件改动而模块内仍有旧词引用时判清单漏登。CA2 不适用该条（`code-analyze` 是 test-only 逆向测绘，不改源码）。两份 evaluator 的既有判据（D1–D9 / CA1、CA3–CA9）逐字保留。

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

### Requirement: 测试生成按 test-design 章节落点执行

`test-gen-generator.md` SHALL 以 `test-design.md` 的章节标题 `### <左侧> -> <测试文件>` 的**右侧为唯一测试文件落点**：模块级章节的测试文件与入口同级；章节标题是落点，也是测试文件清单的唯一表达，MUST NOT 按源文件自行拆文件。生成器 SHALL 只生成 `#### 用例` 表列出的用例（按 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 五列解析，无 `测试文件` 列），读源码只用于实现 / 校验用例（断言以 `预期` 列为准）；唯一例外——`design.md` 无 `## 实现结构测绘` 节时，可读源码按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例，describe 标题带 `[白盒]`；任何情况下 MUST NOT 按源码公开导出枚举另立用例（白盒补用例亦同）；模块级测试只 import 入口公开面，MUST NOT 直接 import 模块内文件；`## 间接覆盖` 表列出的内部文件不生成测试文件。

白盒补用例许可 SHALL 自足：MUST NOT 引用未落地批次（C1）的白盒词表（`白盒词表` 字样在 `test-gen-generator.md` 内零命中），且只以 `design.md` 无 `## 实现结构测绘` 节为前置条件（C1 落地后该条件自动收紧）。同文件过程 3 的「MUST NOT 按源码公开导出枚举或新增 `用例` 表之外的用例」SHALL 同批改为「MUST NOT 按源码公开导出枚举另立用例」——`test-gen-generator.md` 内 MUST NOT 残留「`用例` 表之外的用例」的绝对禁令（过程 3 与 `## Rules` 同口径）。

`test-gen-evaluator.md` 的 Check List SHALL 为 G1–G9：G1 由「源码每个公开方法覆盖」改为「test-design `待测功能` / `用例` 全覆盖」；G2 由「与源码共存同目录」改为「落点等于章节标题右侧，模块级与入口同级，文件级仅降级」；G3 由「`测试文件` 列」改为「章节右侧文件 + 用例行有对应 describe / it + 断言覆盖 `预期` 列」；G9 新增「内部文件零直接测试（不生成测试文件、不被本次新增 / 修改测试文件直接 import）」。G4–G8 逐字保留。

#### Scenario: 模块级章节只生成入口级测试文件

- **WHEN** `test-design.md` 含 `[模块 FQN] -> [入口同级的测试文件]` 章节
- **THEN** generator 只写该右侧文件，不生成模块内源文件旁的测试文件；evaluator G2 判 pass
- **AND** 测试文件只 import 入口公开面；G9 对模块内文件零直接 import 判 pass

#### Scenario: 内部文件不生成测试

- **WHEN** `test-design.md` 的 `## 间接覆盖` 表列出某内部文件
- **THEN** generator 不生成该文件的测试文件，也不把该文件加入 `用例` 表；evaluator G9 判 pass
- **AND** 既有测试文件保留，不因本条被删改

#### Scenario: 用例表五列与章节右值

- **WHEN** 读取 `test-gen-generator.md` / `test-gen-evaluator.md`
- **THEN** 两者均按五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型` 解析 `用例` 表，`测试文件` 列零命中；generator 的落点句含 `章节标题` 与 `唯一落点`、断言句含「断言以 `预期` 列为准」，evaluator 的 G2 含 `章节标题右侧` 与 `入口同级`、G3 含「断言覆盖 `预期` 列」

#### Scenario: 白盒补用例以缺 `## 实现结构测绘` 节为条件

- **WHEN** 读 `test-gen-generator.md` 的「只生成 test-design `用例` 表列出的用例」那条 Rule
- **THEN** 该条含「`design.md` 无 `## 实现结构测绘` 节时」这一前置条件、「按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例」、「describe 标题带 `[白盒]`」与「仍 MUST NOT 按源码公开导出另立用例」；`## 间接覆盖` 表列出的内部文件不生成测试文件的禁令逐字保留
- **AND** 同文件过程 3 的同一禁令同为「MUST NOT 按源码公开导出枚举另立用例」，`test-gen-generator.md` 内「`用例` 表之外的用例」绝对禁令零残留（过程 3 与 `## Rules` 同口径）

#### Scenario: 与未落地批次解耦

- **WHEN** 对 `test-gen-generator.md` 做词表检查
- **THEN** 「白盒词表」零命中；白盒补用例句只以 `## 实现结构测绘` 节之有无为条件（C1 落地后该条件自动收紧）

### Requirement: 用例表的 `预期` 列（真值独立面）

`test-design-planner.md` 的 `#### 用例` 表列 SHALL 为五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`，并 SHALL 含句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」——真值独立（`[spec]` 及以上），MUST NOT 下沉到读实现推。`test-design-evaluator.md` 的 T8-U4 判据 SHALL 以同一五列表头为准（无 `测试文件` 列）。`test-gen-generator.md` SHALL 按同一五列解析 `用例` 表，逐行实现时断言以 `预期` 列为准；`test-gen-evaluator.md` 的逐表对照 SHALL 增 `预期`，G3 SHALL 增「断言覆盖 `预期` 列」。列名在四份 md 内逐字一致（分隔符 ` | `、次序同上），MUST NOT 出现「四列」口径的残留。

#### Scenario: 五列表头在四份 prompt 内一致

- **WHEN** 对 `test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` 做列名字面检查
- **THEN** 四份内「`测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`」逐字在场；旧四列串「`测试对象 | 路径类型 | 测试条件 | 迭代类型`」零命中；「四列」字样四份内零命中
- **AND** `测试文件` 列的禁令（无 `测试文件` 列）逐字仍在

#### Scenario: `预期` 真值来源句在场

- **WHEN** 读 `test-design-planner.md` 的 `#### 用例` 表列定义句
- **THEN** 该节含「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；用例条件句（用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述）逐字保留

#### Scenario: 判定面随列名同批随动

- **WHEN** 读 `test-design-evaluator.md` 的 T8-U4 与 `test-gen-evaluator.md` 的 G3 / 逐表对照句
- **THEN** T8-U4 的列名为五列；逐表对照句含 `预期`；G3 含「断言覆盖 `预期` 列」
- **AND** `.rs` 语料对四列列名字串零命中 ⇒ 0 条既有 Rust 断言必改

### Requirement: 边界用例由协议类型形态派生（T3 / T10 同形同序）

`test-design-evaluator.md` 的 T3 判断依据 SHALL 扩写为：每个测试对象至少有一个异常用例；每个参数按数据类型选择边界用例——有协议文件时，边界取**协议类型形态**：`Option<bool>` / `x?: boolean` → 三态（显式开 / 显式关 / 缺省未传），`bool` / `x: boolean` → 两态（MUST NOT 要求「缺省未传」），`Option<T>` → 补 null 态，`enum` 变体 / 字面量 union → 每枚举值 + 非法值，`Vec<T>` / `T[]` → 空 / 单 / 多，返回 `Result<T, E>` 或抛错签名 → 至少一条异常用例；无协议或无该形态，按下方「参数类型边界映射参考」兜底。T3 SHALL 另带两格：「**每个非法条件独立成例**（一条用例不得并列两个及以上独立非法条件）」与「**负向路径**（拒绝 / 无变更 / 空输入）显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象）」。

`test-design-evaluator.md` 的 T10 判断依据 SHALL 增「协议文件原文的类型形态亦各自有边界行」，其形态清单（`Option<bool>` / `x?: boolean` 三态（显式开 / 显式关 / 缺省未传）、`bool` / `x: boolean` 两态、`Option<T>` 可空 null 态、枚举变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例）SHALL 与 T3 的清单**同形同序**（同一组形态、同一次序）；T10 既有四条字面（「协议的每个 `trait Ops` 方法 / `export declare` 与类型声明」「在 `#### 待测功能` 里有条目」「在 `#### 用例` 里有用例」「判据取引擎的接口面读数」）与 `| T10 | 契约面覆盖 |` 整串 SHALL 逐字保留。

`test-design-evaluator.md` 读协议文件的授权 SHALL 从 T14 扩到 **T10 类型形态 + T14**（T11 仍只核存在性与明示的目标声明）；过程 3 的读取句 SHALL 同批改为「按 T10 / T14 读取协议文件」。

#### Scenario: T3 判据行含协议类型形态与两格

- **WHEN** 读 `test-design-evaluator.md` 的 `| T3 |` 行
- **THEN** 该行含六形态清单（`Option<bool>` / `x?: boolean` 三态、`bool` / `x: boolean` 两态且 MUST NOT 要求缺省未传、`Option<T>` null 态、enum 变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例）
- **AND** 该行含「每个非法条件独立成例」与「负向路径…零副作用（零写盘、零计数、零广播）」；无协议时回落「参数类型边界映射参考」的兜底句在场

#### Scenario: T10 同形同序且四条既有 needle 保留

- **WHEN** 读 `test-design-evaluator.md` 的 `| T10 |` 行
- **THEN** 该行含「协议文件原文的类型形态」与跟 T3 同形同序的六形态清单；四条既有字面（「协议的每个 `trait Ops` 方法 / `export declare` 与类型声明」「在 `#### 待测功能` 里有条目」「在 `#### 用例` 里有用例」「判据取引擎的接口面读数」）逐字在场
- **AND** `| T10 | 契约面覆盖 |` 整串仍在；`phase_table_test.rs` 的 T10 needle 数组零改动亦全绿

#### Scenario: evaluator 读协议文件授权覆盖 T10

- **WHEN** 读 `test-design-evaluator.md` 的输入段授权句与过程 3
- **THEN** 授权句为「读取协议文件用于 T10 类型形态与 T14 一致性核对」，并注明 T11 只核存在性与明示的目标声明、T10 核协议类型形态在 `#### 用例` 表有对应边界行；过程 3 写成「按 T10 / T14 读取协议文件…并核 T10 的类型形态边界行」

#### Scenario: T3 与 T10 的形态清单同形同序

- **WHEN** 对 T3 与 T10 两行的六形态清单做并排比对
- **THEN** 形态次序一致（`Option<bool>` / `x?: boolean` → `bool` / `x: boolean` → `Option<T>` → enum → `Vec<T>` / `T[]` → `Result<T, E>` / 抛错）；任一侧改动 MUST 同批随动另一侧

### Requirement: test-gen-generator 的诚实红灯

`test-gen-generator.md` 的 `## Rules` SHALL 增一条（置于「只生成 test-design `用例` 表列出的用例」一条相邻）：不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突。

#### Scenario: 诚实红灯句在场

- **WHEN** 读 `test-gen-generator.md` 的 `## Rules`
- **THEN** 含「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」

### Requirement: 参数类型边界映射表三表同口径

`test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` 三份 md 的边界映射表 SHALL 同口径（表名各沿既有，行文一致）：`bool` 行 SHALL 标三态（`True` / `False` / `None（缺省未传）`）；`number` 行 SHALL 补齐 `NaN`、`±Infinity`、`-0`。三表同类型行的边界值集合与「最少用例数」列 SHALL 一致，MUST NOT 出现仅一份表改了的口径分叉。

#### Scenario: bool 行标三态

- **WHEN** 读三份 md 的边界表 `bool` 行
- **THEN** 三表均标出 `True` / `False` / `None（缺省未传）` 三态且逐字同文

#### Scenario: number 行补 NaN / ±Infinity / -0

- **WHEN** 读三份 md 的边界表数值行
- **THEN** 数值行的边界值集合含 `NaN`、`±Infinity`、`-0`（既有 `0` / `-1` / `MAX_INT` / `None` 边界保留）；三表「最少用例数」列同值

#### Scenario: 三表零分叉

- **WHEN** 并排比对三份 md 的同名类型行
- **THEN** 边界值集合与最少用例数逐行一致；`str` / `list` / `dict` / `Optional[T]` / `Enum` 各行逐字保留

### Requirement: evaluator 知识不含落账 / 路由指令

8 个 evaluator md MUST NOT 含 "Call phase_log" / `phase_next` / `phase_start` / `backtrack` 等落账或路由指令（落账由 walker 代写；这些名字属插件时代的 MCP 工具面，桌面端不存在）；evaluator SHALL 只产出评估结论（经 `finish_step` 工具收口，形状见 desktop-change-orchestration「evaluator 输出协议瘦身」），MUST NOT 指示用 Write/Edit/Bash 写 `eval.json` / `workflow.json`。

#### Scenario: evaluator md 零落账指令

- **WHEN** 读取 8 个 evaluator md
- **THEN** 无 phase_log / phase_next / phase_start / backtrack 调用指令
- **AND** 无「写入 eval.json / workflow.json」指令；输出面仅为经 `finish_step` 提交的评估结论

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

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/prompts/`（14 份 md） | 相位角色知识单一真源 | 6 executor + 8 evaluator；静态文本 + 唯一模板槽位 `{{change}}`；`code-analyze-planner` / `code-analyze-evaluator` 两份**登记入表**（此前漏登导致 spec 计数漂移）；test-execution 确定性相位零角色文件 |
| `crates/core/workflow/src/write/phase_table.rs` | 静态装配单源 | 14 条 `include_str!("../prompts/<role>.md")` 字面路径；`CODE_ANALYZE_EXECUTOR_PROMPT` / `CODE_ANALYZE_EVALUATOR_PROMPT` 与其余 12 条同权 |
| `crates/core/workflow/src/prompts/*.md`（矩阵命中 8 份：proposal-planner / dev-design-planner / code-analyze-planner / dev-design-evaluator / code-analyze-evaluator / test-design-planner / implementation-generator / code-review-evaluator） | 角色知识补充 | 各给 archi 工具名与「何时用」用途标注（按矩阵勾选，不越权提及未下发工具）；MUST NOT 复述工具响应字段 / 参数结构 / 返回形状 / 路径键；仅 `{{change}}` 槽位、零 MCP、零路径模板、零写模型指令 |
| `crates/core/workflow/src/prompts/*.md`（其余 6 份） | 零 archi 字样 | 矩阵未命中者（含 `acceptance-evaluator`）MUST NOT 出现任何 archi 工具字样（防"许诺未下发工具面"） |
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

### 模块增量：写权两段 handoff（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/workflow/src/prompts/proposal-planner.md` | 拓扑相位 | 工具行六名（module / search / drift / scaffold / element / relation）；「拓扑定稿 + 登记预测 + 文档初稿」；两条禁令（零 `.schema.json`、零 `archi_generate`）；契约资产清单责任；自查边界（只处理拓扑类） |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 登记与接触面相位 | 工具行八名逐字不变；「登记定稿 + 接口定义 + 模块文档 + 生成物」；MUST NOT 改拓扑（回 proposal）；设计顺序段（接触面先于理由） |
| `crates/core/workflow/src/prompts/code-analyze-planner.md` | test-only 契约作者 | 同 dev-design；另加执行前提（实现已就位）与「P3 的 `error` 不代表本相位可改实现」边界句 |
| `crates/core/workflow/src/prompts/test-design-planner.md` / `test-design-evaluator.md` | 契约消费面（**字节零变化**） | 派生纪律逐字不变；T11 的核对对象改为 proposal 必须列出的契约资产清单（语义收紧，**md 文本不动**——T11 的对象口径由 proposal 侧新增的清单责任兑现） |
| `crates/core/workflow/src/prompts/*.md`（其余 9 份；14 − 3 份 planner − 2 份 test-design 消费面） | 零改动 | 工具引用纪律、锁定表述、零 `backtrack` / 零落账指令断言逐字不变。与「其余 **11 份**字节零变化」口径互补：11 = 14 − 3 份 planner，含本行 9 份与 test-design 两份（`desktop-archi-gate` / `desktop-change-orchestration` 的 md 断言按 11 份口径，三份 planner 按 proposal 的 AC-11 断言） |
| `crates/core/workflow/src/write/phase_table.rs` | 静态装配单源 | 14 条 `include_str!` 字面路径与角色表逐字不变 |

| 项 | 变化 | 描述 |
|---|---|---|
| 三份 planner md | 改写 | 写面集合按相位切开（见上表）；「本相位是契约作者」的单相位表述**作废**——契约作者收敛为 dev-design / code-analyze |
| `proposal-planner` 的 archi 工具面 | 收窄 | 撤 `archi_api` / `archi_generate`、增 `archi_drift`（矩阵同批改，见 `desktop-archi-agent`） |
| 设计顺序 | 跨相位 | 「先拓扑、后接触面、最后理由」由单相位三步改为两段：拓扑@proposal → 接触面/理由@dev-design；单相位内仍守「先接触面后理由」 |
| 断言面 | 换面 | 「写权相位含设计顺序与留白写法」的旧断言改为「拓扑 / 登记两段 handoff 可指认」+ 「proposal 列出契约资产清单」+「code-analyze 执行前提」三组；其余 md 的零字样断言逐字保留 |

### 模块增量：写权矩阵判据对象名对齐 FixScope（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### CLI / Component: `packages/desktop/src-tauri/crates/core/workflow/src/prompts/**`

| 项 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md` | 零改动 | 写权指示（拓扑定稿 / 登记定稿 / 文档 / 生成物）、禁令（MUST NOT 写 schema、MUST NOT 调 `archi_generate`、MUST NOT 改拓扑）与自查边界逐字不变；本 delta 不新增任何措辞 |
| 其余 11 份角色 md | 零改动 | 工具引用纪律、锁定句、零路由纪律逐字不变 |
| 工具引用纪律表（`(phase, role)` 白名单对照） | 零改动 | `proposal-planner` 仍零 `archi_api` / 零 `archi_generate`；两格例外的措辞不变 |

#### API: 写权矩阵（prose，本能力持有）

| 项 | 变化 | 描述 |
|---|---|---|
| 矩阵本体（「模型写面按相位分流」的判据句） | 换面 | 由单段 prose 改为两列表：拓扑列四项判据对象（元素存在 · `kind` · 父子层级 · 关系存在 + 方向）+ 一行零判据的自由文本字段；登记列五项判据对象（`path` · `entry` · 关系名 `relation.apis` · 接口定义 `schema` · 模块文档 `doc`）。两列**判据对象名的并集恰九值**（零遗漏、零多余），与 `FixScope` 的九值名字集一一对应 |
| `desc` / `summary` / `metadata` | 加括注 | 仍留在拓扑列（真值来自人的决策），但明写「**零判据对象、不入 `FixScope`**」——自由文本，当前无任何判据因它们产出报告条目；**不计入**判据对象名 |
| 接口定义 / 模块文档 | 新增进表 | 两份**契约资产**随登记列入表（不是模型字段，但真值与 `path` / `entry` / `apis` 同源、处置同段）——`FixScope` 的 `Schema` / `Doc` 两值即它们；这是旧矩阵「登记列缺 schema / doc」的补齐 |
| 「矩阵 MUST NOT 表达相位」 | 新增约束 | 两列零相位名；`FixScope` / `FixTarget` 只有两层；写权归属与回退目标知识仍只由决策 prompt 承载（角色 md 的零跨相位指路约束逐字不变） |
| 「设计顺序」段 | 零改动 | 跨相位三段（先拓扑 → 再接触面 → 最后理由）逐字保留 |

#### Function: `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs` / `archi-knowledge.md`

| 项 | 变化 | 描述 |
|---|---|---|
| 骨架文本 | 零改动（字节） | 「拓扑与登记两层」段与「三资产分工」段逐字不变（本 delta 只加跨 crate 对照断言，不改文本） |
| `archi_knowledge_test.rs` | 语料（新增） | 三层锚点的可指对应：七个字段族与 `FixScope` 七值逐对、`Schema` / `Doc` 在两资产段可指认、`desc` / `summary` / `metadata` 反向零对应；骨架体量锚与既有三条禁令断言逐字保留 |

#### CLI: 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../workflow/src/write/phase_table_test.rs`（md 断言面） | 零改动 | 三份 planner md 的写面集合与禁令断言、其余 11 份零 archi 工具字样逐字保留 |
| `.../archi/src/drift/report_test.rs` | 语料（本变更另册） | `FixScope::ALL` 九值与其 `as_str` 词面（本 requirement 的「名字集」以上述词面为准，见 `desktop-archi-drift`） |

### 模块增量：模块分组与测试单元粒度（module-definition-test-unit-alignment）

#### Function: 角色 prompt 文本（`packages/desktop/src-tauri/crates/core/workflow/src/prompts/*.md`）

| 文件 | 变化 | 描述 |
|---|---|---|
| `dev-design-planner.md` | 改 | 变更清单条款加模块分组（`### 模块 <FQN>` + `入口` / `覆盖` / `修改意图` 三字段，`修改意图` 四值封闭）+ `### 无归属`（允许 / 禁止两类、每条写原因）+「子表 MUST NOT 新增『测试单元』列」+「已声明入口必须写出、未声明 MUST NOT 编造」；其余条款（公共函数签名、任务序、archi 写面四段 handoff）逐字保留 |
| `dev-design-evaluator.md` | 改 | D10 加四条归属判据；D1–D9 逐字保留；措辞用「入口」/「覆盖」，不复述模型字段名；零路径模板 |
| `code-analyze-planner.md` | 改 | 与 dev-design **同形**（字段名与顺序逐字一致），差异只在「被测文件」子表；执行前提 / 拓扑禁令 / 生成物纪律逐字保留 |
| `code-analyze-evaluator.md` | 改 | CA2 加同一组四条归属判据；CA1、CA3–CA9 逐字保留 |
| `test-design-planner.md` | 改 | 过程 1（分组键取自 `design.md` 的模块分组）/ 3（映射对左侧按粒度）/ 4a（模块级写 FQN、入口未声明或显式「无入口」⇒ 文件级、同一模块 MUST NOT 重复出章节）/ 4b（`#### 待测功能` 仍从接口面派生，逐字保留）/ 4e（把每个测试单元填入 `被测文件或模块` 列）/ 5–7（不可测试项与自检）换面；新增落点派生 + 命名三例 + `main.rs` 例外 + 「无测试变更」三件套 + 「建议上游补入口」+ 两个正交判据句；工具行仍 `archi_search` / `archi_module`，零 `entry` / `resolvedEntry` |
| `test-design-evaluator.md` | 改 | T2 改为左侧按粒度判；T8-U1 取消「两者同判」；新增 T12 / T13；过程 4 与清单口径 `T1–T11` → `T1–T13`；T1–T11 逐字保留；仍整篇零 archi 工具名 |
| `proposal-planner.md` / `proposal-evaluator.md` / `implementation-generator.md` / `implementation-evaluator.md` / `code-review-evaluator.md` / `acceptance-evaluator.md` | 零改动 | 工具行、写权 handoff、契约资产清单责任、零路由纪律逐字不变 |
| `test-gen-generator.md` / `test-gen-evaluator.md` | 零改动 | 不同批：5 列用例表、与源文件同目录、G1 / G2 / G3 逐字保留（窗口期见 proposal「不含 ①」） |

#### Component: `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（静态断言面）

| 位置（0.7.40 实测行） | 现断言 | 本 delta |
|---|---|---|
| `:4822`（`测试设计规划者契约面优先与派生来源`） | `"有契约面 ⇒ 左侧写模块根路径"` | 换 needle 为 `"有契约面 ⇒ 左侧写模块 FQN"` |
| `:4823` | `"无契约面（该模块没有接口定义）⇒ 降级写源文件路径"` | 拆为两段 needle：`"无契约面（该模块没有接口定义）"` + `"或入口未声明 ⇒ 降级写源文件路径"` |
| `:4838-4843` | `text.matches("### <左侧> -> <测试文件>").count() == 1` | **保留 count == 1**，只把注释口径改为「FQN / 源文件两形态」 |
| `:4848-4852` | 自检句在位 | 保留（若有措辞随 4a 换面，仍须含「契约面每个操作 / 具名类型至少有一行用例」） |
| `:4853-4862` | 旧「左侧只许源文件」三条 retired | 保留；**新增 retired**：`"左侧写模块根路径"`、`"同一模块根可出现多次"` |
| `:4900` | `"左侧为文件路径或模块根路径"` | 删；换 `"左侧按粒度判"` |
| `:4901` | `"有契约面的模块写模块根，两者同判"` | 删；换 `"模块级 = 模块 FQN"` 与 `"文件级 = 文件路径"` |
| `:4902` | `` "`被测文件或模块`" `` | 保留 |
| `:4903` | `"双向没有缺失"` | 保留 |
| `:4907` | `"T1–T11"` | 换 `"T1–T13"` |
| `:4926-4931`（T1–T9 逐行） | 逐行保留 | 保留；**新增** T12 / T13 两行断言（`"\| T12 \|"`、`"\| T13 \|"`） |
| `:5028`（`测试设计评估者旧强约束零残留且工具位不变`） | `"**左侧为文件路径或模块根路径**"` | 删；换 `"**左侧按粒度判**"` |
| `:5023-5026` | `!contains("左右两侧为文件路径")` | 保留 |
| `:5030-5045` | `test-design-evaluator` 零 archi 工具名 | 保留 |
| 新增（`test-design` 侧） | — | T13 落点：含 `"测试文件与入口同级"` 与 `"lib.rs → lib_test.rs"`；被迫降级：含 `"入口未声明 ⇒ 文件级"`、`"MUST NOT 出模块级章节"` 与 `"建议上游补入口"`；取数面：含 `"从入口读数取"` 且 `"entry"` / `"resolvedEntry"` 零命中 |
| 新增（design 侧） | — | `dev-design-planner` / `code-analyze-planner` 含 `"模块 FQN"` / `"入口"` / `"覆盖"` / `"修改意图"` / `"无归属"` / `"测试单元"`（禁令句内）且两份字段名逐字一致；两份 evaluator 含四条归属判据 needle |
| 零改动面 | — | `ARCHI_PROMPT_MATRIX`（5 维）、`compose_test.rs` 的工具集合断言、`test-gen-*` 的全部断言 |

#### Component: `packages/desktop/src-tauri/crates/core/orchestration/src/finish_test.rs`（清单 ID 序的第二处守卫）

| 位置（0.7.40 实测行） | 现断言 | 本 delta |
|---|---|---|
| `:203-205`（`parameters的evaluator臂enum逐值对拍八份语料`） | `test-design` 期望 ID 序 `T1`…`T11` | **随动**为 `T1`…`T13`（逐值且有序）；用例名、`expected_ids` 的八相位结构、其余七个相位的期望序逐字不变 |
| 同用例的 `prompts.len() == 8` 断言 | 两表 evaluator 语料去重后恰 8 份 | 零改动（语料份数不随清单项数变化） |
| 同用例的 `id.enum` 逐值对拍段 | `enum` 逐值有序等于 prompt 静态清单 ID 序 | 零改动（`id.enum` 仍由 `checklist_entries(prompt)` 派生；追加清单两行即自动随动） |
| `.../orchestration/src/finish.rs`（零改动面） | `id.enum` 的派生规则 | 零改动——MUST NOT 把 T12 / T13 硬编码进派生逻辑 |
| `.../orchestration/src/prompt_test.rs`（零改动面） | 决策 prompt 归因段的 `T11` needle | 零改动（T11 逐字保留、语义不变，与清单项数无关） |

#### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `PhaseAgentSpec.prompt` 装配面 | 零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；本变更只改被装配的文本内容 |
| 注入矩阵 / 工具面 | 零改动 | `(phase, role)` 白名单五维不变；`test-design-planner` 仍 `[archi_module, archi_search]`，`test-design-evaluator` 仍矩阵外 |
| DTO / IPC 绑定 | 零改动 | 零 DTO 变化 ⇒ 不需要 `bindings:export` |

#### CLI: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| 相位步序列（`*_STEPS`） | 零改动 | 不加前置检查步、不改 `FeedbackLoop` 上限 |
| 写权矩阵 / 决策 prompt | 零改动 | 写权归属与回退目标知识逐字不变 |
| archi 工具命令面 | 零改动 | 不新增工具、不改任何工具的入参 / 出参 |

### 模块增量：测试范围按模块计量（proposal-test-file-granularity）

#### Function: 角色 prompt 文本（`packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`）

| 文件 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` | 改（+1 行） | 约束节新增一条 bullet，落在「理由文档的落点」（`:39`）与「叙事内容用简体中文」（`:40`）之间：`- 「变更范围 - 测试文件」以**模块**为计量单位、以**该模块的接口协议**为表述口——一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），不按源文件的公开导出逐条铺开；模块没有接口定义时，才退回按文件计。本相位只定范围粒度，不展开到操作 / 类型级。` |
| 同上 · 零改动面（本 delta 时点） | 零 diff | 过程 4（`:20`，实测 686 字符）的契约资产清单句逐字不变——新条款 MUST NOT 追加到该行（追加后超 800 字符，且该行已有四条断言依赖）；工具行六名（`:34`）/ 拓扑与登记三件套（`:35`）/ 两条禁令（`:36`）/ 写面与边界（`:37`）/ 自查边界（`:38`）/ md 落点（`:39`）/ 语言纪律（`:40`）逐字不变。后续「架构盘点与三面表」变更已改写过程 4 与 Rules，以当前 requirement 为准 |
| 其余 13 份 md | 零 diff | `proposal-evaluator.md` 与其余 12 份一字不动（含 `test-gen-*` 的 G1–G3、`test-design-*` 的 T1–T13） |

#### Component: `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（静态断言面）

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

#### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `PhaseAgentSpec.prompt` 装配面 | 零改动 | 14 条 `include_str!` 字面路径与角色表逐字不变；本 delta 只改被装配的文本内容（字节随动，装配式不变） |
| 注入矩阵 / 工具面 | 零改动 | `(phase, role)` 白名单五维不变；`proposal-planner` 仍 `[module, search, api=false, drift, scaffold]`，零 `archi_api` |
| DTO / IPC 绑定 | 零改动 | 零 DTO 变化 ⇒ 不需要 `bindings:export` |

#### CLI: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| 相位步序列（`*_STEPS`） | 零改动 | 不加前置步、不改 `FeedbackLoop` 上限 |
| 写权矩阵 / 决策 prompt | 零改动 | 写权归属与回退目标知识逐字不变；`proposal-evaluator` 的 Check List（R1–R11）零增删 |
| archi 工具命令面 | 零改动 | 不新增工具、不改任何工具的入参 / 出参 |

### 模块增量：legacy 文件模式退役与范围单形态（design-legacy-file-mode-takedown）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Core.Workflow`（`packages/desktop/src-tauri/crates/core/workflow/`） | 9 份角色 prompt 去 legacy + 静态断言面随动 | `prompts/*.md`：26 行 `legacy` 全删、判据句删、无归属锚点改候选新模块、`coverage` 从禁用表移出；`phase_table_test.rs` 约 15 处 legacy 断言随动（:5346 换 / :5347 删 / :5356 换 / :5357 不动 / :6428 注释去「模式判定与」） |

### CLI: `packages/desktop/src-tauri/crates/core/workflow/src/prompts/*.md`（改 9 / 零改动 5）

| 文件 | 变化 | 描述 |
|---|---|---|
| `proposal-planner.md` | 改 | 判据句删（D4）；「架构盘点（模块模式」→「架构盘点（」；无归属锚点改候选新模块（显式标为新增并给 `kind`，嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；「模型已有元素时…MUST NOT 新建元素」限定；23 / 40 行 legacy 正文删；41–44 的「模块模式下，」前缀去掉 |
| `proposal-evaluator.md` | 改 | R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；R11 去 legacy 形态 |
| `dev-design-planner.md` / `code-analyze-planner.md` | 改 | 22 / 24 行 legacy 分支删；49 / 61 行「无架构资产（legacy）不登记，按文件级范围执行」删 |
| `dev-design-evaluator.md` / `code-analyze-evaluator.md` | 改 | D10 / CA2 的 legacy 分支删（「两种模式下」改单形态）；仅 `dev-design-evaluator` 的 D10 另含术语 / 文案影响面判据（清单覆盖模块内旧词随动引用） |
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

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/workflow/src/prompts/proposal-planner.md` | 拓扑相位 prompt | 两条禁令换协议口径（MUST NOT 写 `.i.rs` / `.i.ts`、MUST NOT 调 `archi_contract`）；`api` 三态进登记预测；文档初稿句「导出名归协议文件」 |
| `crates/core/workflow/src/prompts/dev-design-planner.md` | 接触面相位 prompt | 协议原生写法（`trait Ops` / `export declare` / 见证 / 接线 / 红线）；`api = "none"` 留白；`archi_contract(action = "format")`；写闸面；零 `bootstrap` / `generate` / `.schema.json` |
| `crates/core/workflow/src/prompts/code-analyze-planner.md` | 接触面相位 prompt | 同 dev-design（test-only 协议作者） |
| `crates/core/workflow/src/prompts/implementation-generator.md` | 实现相位 prompt | 契约纪律句换协议口径（不改协议 / `archi_check` 逐条修 / 两条出路 / 继承协议类型 / 红线）；零 `archi_contract` |
| `crates/core/workflow/src/prompts/test-design-planner.md` + `test-design-evaluator.md` | 测试设计 prompt | 契约资产核对对象换协议文件；接口面留白写 `api = "none"`；零协议语法教学、零 schema 词汇 |
| `crates/core/workflow/src/prompts/dev-design-evaluator.md` + `code-analyze-evaluator.md` + `code-review-evaluator.md` | 评估 prompt | 接口面读数经 `archi_detail`；CA9 / C11 对象换协议文件；零 `archi_contract` |
| `crates/core/workflow/src/write/phase_table_test.rs` + 各 `*_test.rs` | 语料 | 工具名矩阵 / `archi_contract` 零命中（除命中角色）/ schema 词汇零命中 / 清单 ID 序逐字不变 |
| `desktop-archi-agent` / `desktop-archi-api-check` | 上游面（同批引） | 工具面注入矩阵、`FixScope` 九值（`api` 换名）、十二判据词表 |

### 模块增量：测试环节 prompt-only 第一批（test-phase-prompt-only-batch）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-design-planner.md` | `#### 用例` 表列五列（含 `预期`）；`预期` 真值来源句（取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推）；下方边界表 `bool` / `number` 行对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-design-evaluator.md` | T3 扩写（协议类型形态 + 每非法条件独立成例 + 负向零副作用）；T10 增「协议文件原文的类型形态」与同形同序清单；读协议文件授权扩到 T10 类型形态 + T14（输入段授权句与过程 3）；T8-U4 五列；边界表对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-gen-generator.md` | 五列解析 + 断言以 `预期` 列为准；`## Rules` 增诚实红灯、松「只生成用例表用例」一条（白盒补用例 + `[白盒]` 标题）；边界表对齐 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/prompts/test-gen-evaluator.md` | 逐表对照增 `预期`；G3 增「断言覆盖 `预期` 列」 |
| `Backend.Core.Workflow` | `crates/core/workflow/src/write/phase_table_test.rs` | 语料守卫：0 条既有断言必改；新增 needle（`协议文件原文的类型形态`、T3 扩写三串、五列列名）可选 |
