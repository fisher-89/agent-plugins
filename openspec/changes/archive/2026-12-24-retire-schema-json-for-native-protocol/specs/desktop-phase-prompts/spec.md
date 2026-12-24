## MODIFIED Requirements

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
  2. **协议与理由**——**协议文件用原生语言手写**（Rust `pub trait Ops` + `impl Ops for ()` 见证 + `#[path = "<入口主干>.i.rs"] pub mod api_gen;`；TS `export declare` + `satisfies typeof apiGen.<名>` 见证 + `import type * as apiGen from './x.i'`）——**`api` 省略时地址由 `entry` 派生（`<入口主干>.i.<ext>`）；无对外约定就写 `api = "none"`，MUST NOT 编造导出**；写闸只查语法 + 命名，跨元素判据由 `archi_check` 轮末报。理由写模块文档（定稿）。本次新建 / 补登记的元素先 `archi_element` 登记，再写模块文档与协议文件。**`archi_contract(action = "bootstrap")` 已退役（零命中）**。
  3. **协议头注释块与格式化**——`archi_contract(action = "format")` 刷协议头注释块（规则 R0），MUST NOT 手改头注释块；零产出是正常形态。**`archi_contract(action = "generate")` 已退役（零命中）**。
  4. **MUST NOT 改拓扑**——缺元素 / 缺边 / `kind` 错不是本相位可修的东西：停下并说明，由用户裁决 `backtrack` 回 proposal（或改用架构页会话）。
  5. **自查**——`archi_check` 与 `archi_detail` 双查；`code-analyze` 另加**执行前提**（逐字沿用）。
- **`code-analyze-planner` 的执行前提**：逐字沿用。
- **设计顺序（跨相位）**：`proposal` 先边界与依赖（拓扑）；`dev-design` / `code-analyze` 再定接触面（**协议声明**）、最后写理由（文档散文）。
- **`test-design-planner` 的契约资产核对**：该 md SHALL 说明 `archi_detail` 返回的**接口面**是**测试面的唯一来源**——有效协议时把每个操作与每个具名类型（纯引用除外）作为 `#### 待测功能` 的派生输入，`### <左侧> -> <测试文件>` 的左侧写**模块 FQN**；测试范围 SHALL 以 proposal 的 `### 涉及模块` 为上限。并 SHALL 明写七件事：① **协议是手写真相**（MUST NOT 用 grep 源码导出的方式替代它）；② 设计期只判**契约面覆盖**这一个静态事实，覆盖率归因 MUST NOT 写进 `test-design.md`；③ 章节粒度（逐字沿用）；④ 契约资产核对（模块文档 / **协议文件** / 模型声明；必须先在盘，缺失时在 `## 不可测试项` 如实记录）；⑤ 契约与 `design.md` 一致性核对（`design.md` 的公共 API / 类型新增或修改条目必须能在**协议声明**找到对应 op / 具名类型，否则在 `## 不可测试项` 点名登记；**接口面留白（`api = "none"`）时 `design.md` 明写留白与原因**，用例条件取 `design.md` 与 spec）；⑥ `## 间接覆盖`；⑦ 测试文件清单唯一表达。该 md MUST NOT 复述**协议写法词汇**（`pub trait Ops` / `export declare` 等语法教学不进 test-design 语料；接口面的派生输入由 `archi_detail` 载荷给出）。
- **清单 ID 序的消费面**：逐字沿用（T1–T14；`finish_step` 的 `id.enum` 由 `checklist_entries(prompt)` 派生）。
- **test-gen 清单 ID 序**：逐字沿用（G1–G9）。
- **`test-design-evaluator` 的 T11**：对象为 `design.md` 变更清单中的架构契约资产（模块文档 / **协议文件** / 架构模型声明）；「由桌面端检查工具承接」不构成落地证据。
- **`implementation-generator` 的契约纪律句**：① **不改协议**（协议与模块文档受相位锁 / 纪律保护；写闸坏文本零落盘）；② **协议未就位 / 对不上时按 `archi_check` 逐条修**（本相位无 `archi_contract`，据响应指路转告用户）；③ **两条出路**（协议对就**改代码追上它**；协议确实不可实现或写错，就停下来说明冲突，由用户裁决 `backtrack` 回 dev-design）；④ **继承协议类型**——先整读**协议文件**（`.i.*`），**类型以它为准，MUST NOT 重复声明同名类型**；实现 `use` 协议（`use …::api_gen::*` / `import type * as apiGen`），签名见证合规（`impl Ops for ()` / `satisfies typeof apiGen.x`）；⑤ **红线**：实现文件不得把协议当生成物改写（协议是手写真相）。
- **`code-analyze-evaluator` 的 CA9 与 `code-review-evaluator` 的 C11**：CA9 核对**协议文件在盘**（留白 `api = "none"` 也算合法态）与模型已声明接口面；C11 判「契约声明的行为在代码中已实现」，名字存在性不归本条、无契约面记 pass 并注明、覆盖面只到本次变更涉及的模块；C11 的接口面读数经 `archi_detail`。
- **其余 md 的写入约束按产物风险分档**：逐字沿用（锁定句 MUST NOT 含 ASCII 子串 `archi`、evaluator md 零 `backtrack` 字样）。
- **两半的落点**：逐字沿用（`implementation-generator` 命中 `archi_detail` / `archi_resolve` / `archi_check`、`code-review-evaluator` 命中 `archi_detail` + `archi_resolve`、`code-analyze-evaluator` 命中 `archi_detail` + `archi_search` + `archi_resolve`，三者 MUST NOT 提及 `archi_contract`）。

#### Scenario: 只引桌面七工具与矩阵命中的 archi 工具

- **WHEN** 审查 14 个 md 的工具引用
- **THEN** 通用工具仅出现 read / grep / glob / ls / write / edit / bash 七项，无任何 `__MCP:*` 调用
- **AND** archi 工具只出现在矩阵命中该工具的角色 md 内（`proposal-planner` → `detail` / `search` / `resolve` / `check` / `element` / `relation`——**零 `archi_contract` / 零 `archi_trace`**；`dev-design-planner` 与 `code-analyze-planner` → 全八名；`implementation-generator` → `detail` / `resolve` / `check`；`code-review-evaluator` → `detail` + `resolve`；`acceptance-evaluator` 零 archi 工具字样），其余 md 零 archi 工具字样；`archi_module` / `archi_drift` / `archi_api` / `archi_scaffold` / `archi_generate` 十四份内零命中
- **AND** 无插件侧 `__DEV_TEAM_ROOT__` / `__INCLUDE:*` / `__MODEL_*__` 片段注入标记

#### Scenario: schema 词汇在 prompt 语料内零命中

- **WHEN** 对 14 个 md 做机械检查
- **THEN** `.schema.json` / `x-function` / `x-class` / `x-constructor` / `x-static` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` 全零命中；`schemaPath` / `generatedPath` 零命中（路径键表换 `contractPath` / `apiPath`）；`api = "none"` 与「协议文件」「`pub trait Ops`」「`export declare`」在命中写权的三份 planner md 内逐名在场

#### Scenario: dev-design / code-analyze 指示协议写法与 format

- **WHEN** 审查 `dev-design-planner.md` 与 `code-analyze-planner.md` 的协议相关段
- **THEN** 两 md 均含：① 协议文件用原生语言手写（Rust `pub trait Ops` + `impl Ops for ()` 见证 + `#[path] mod api_gen` 接线；TS `export declare` + `satisfies`）；② `api = "none"` 表达「无对外约定 / 尚未定义」，禁止编造导出；③ `archi_contract(action = "format")` 刷头注释块、`MUST NOT` 手改块内文本；④ 写闸只查语法 + 命名、跨元素判据由 `archi_check` 报；⑤ 零 `bootstrap` / `generate` / `.schema.json`

#### Scenario: implementation-generator 契约纪律句换协议口径

- **WHEN** 审查 `implementation-generator.md` 的契约纪律段
- **THEN** 含「不改协议」「`archi_check` 逐条修」「两条出路」「先整读协议文件、类型以它为准、MUST NOT 重复声明同名类型」「`use` 协议 / 见证合规」五条；`archi_contract` 零命中；「继承生成物类型」句零命中（「生成物」改「协议」）；锁定句零 ASCII 子串 `archi`

#### Scenario: 矩阵与枚举环闭合

- **WHEN** 对拍 `desktop-phase-prompts` 矩阵两列判据对象名与 `FixScope` 九值
- **THEN** 并集恰九值且含 `api`（`schema` 零命中）；两列零相位名；三份 planner md 的措辞与矩阵同批（`api` 换名一致）；`archi_knowledge_test.rs` 的可指对应断言仍绿

## Module Contract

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
