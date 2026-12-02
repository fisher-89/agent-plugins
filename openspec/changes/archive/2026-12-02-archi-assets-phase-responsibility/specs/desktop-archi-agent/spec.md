# desktop-archi-agent Specification（delta: archi-assets-phase-responsibility）

## Purpose

三处随写权分工换面：① `(proposal, executor)` 的工具面收窄（撤 `archi_api` / `archi_generate`、增 `archi_drift`）——接口定义与生成物已不在该相位写，而它声明的边正是 P3 家族（声明有、实现无）的产源，检查点必须在写权窗口内；② 架构会话的系统知识改写为**跨相位表述**：三资产分工之上加一层「拓扑 / 登记」的身份划分，设计顺序由单相位三步改为两段 handoff，且**工具面按可用面分层**（全相位读四件 + 两写；`archi_api` / `archi_generate` 为「两格例外」）；③ 两个工具的**描述与响应契约**随判据面换面：`archi_api` 的冷启动句由 `artifacts.enabled = false` 改为 `schemaMissing` 读数（`check` 的 `artifacts` 少一键），`archi_drift` 的「`gate` 全 `off` 常态」句改为「归属面全量 + 三桶非空即修」（投影去 `mode` / `observations` / `scan.changedFiles`），`archi_scaffold` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话。

- **不变面**：`archi_module` / `archi_search` / `archi_api` / `archi_scaffold` / `archi_drift` / `archi_generate` 六个工具的**参数面**、两模型写工具的「坏文本不可产出」、`archi_preclose` 自检、工具档位归属（五只读 + 三写）、成员校验、沙箱不介入、archi 臂的八工具全开、explore / config / debug 三臂的零 archi 工具——全部逐字保留；变的是 `archi_api` / `archi_drift` 的**描述文本与响应投影**（见 ③），以及知识骨架的**工具行分层**（见 ②）。
- **一处收紧**：写工具 ⇔ 写权锁的同集对拍集合仍恰为 `{archi_element, archi_relation}`；`archi_generate` 仍在对拍集之外（它不写模型）。

## MODIFIED Requirements

### Requirement: archi 工具面注入与 (phase, role) 矩阵

archi 专用工具的**下发面** SHALL 由 `agent-runtime` 组合根以**工具名字清单**表达（`SessionInjections.tools: Option<Vec<String>>`；`None` = 七内建全量），MUST NOT 依赖已退役的枚举式 toolset 概念。清单内每个名字 SHALL 经 `mount::lookup` 成员校验（未知名显式 `Err` 携名与来源，不静默滤过）；自由字符串工具名 MUST NOT 进执行面。

会话装配（`crates/infra/agent/src/compose.rs`）SHALL 按 `(source, phase, role)` 决定下发面：

| phase | role | `archi_module` | `archi_search` | `archi_api` | `archi_drift` | `archi_scaffold` | `archi_element` | `archi_relation` | `archi_generate` |
|---|---|---|---|---|---|---|---|---|---|
| `proposal` | executor | ✅ | ✅ | **❌** | **✅** | ✅ | ✅ | ✅ | **❌** |
| `dev-design` | executor | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `dev-design` | evaluator | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `code-analyze` | executor | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `code-analyze` | evaluator | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `test-design` | executor | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `implement` | executor | ✅ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ |
| `code-review` | evaluator | ✅ | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `acceptance` | evaluator | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| 其余相位（initialize / test-gen / test-execution / archive 的 SpecSync 等） | 任意 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

- **`(proposal, executor)` 的三个撤格（本变更）**：`archi_api` ❌ 与 `archi_generate` ❌——写权分工把接口定义与生成物归 dev-design / code-analyze（见 `desktop-phase-prompts`「桌面端特性适配」的拓扑 / 登记两段 handoff），本相位没有可 `bootstrap` / `link` / 渲染的东西；接口面的键名摘要经 `archi_module` 的 `assets.interface` 仍可见，不需要 `archi_api` 作为第二次取数面。`archi_scaffold` / 两模型写工具保留（拓扑与登记预测都要写）。
- **`(proposal, executor)` 的 `archi_drift` ✅（本变更新增）**：该相位声明元素与边，而 ①（声明未兑现）在 P3 家族下**有代码即 `error`**——检查点必须落在写权窗口内（P1：窗口外的检查不是检查，是事后判罪）。不给它 `archi_drift` 等于让 ① 的债只能到 dev-design 的检查步才被发现，而那时改拓扑已越权（见下条「dev-design 的拓扑禁改」）。
- **`dev-design` / `code-analyze` 的 executor 格逐字不变（五只读 + 两写 + 一生成物写）**：这两个相位是**登记与接触面**的写权相位——`entry` 决定生成物落点（目录型根四候选全需在盘，否则 `render_all` 静默零产出）、FQN 是接口定义的路径根、`relation.apis` 的取值域是代码导出名；生成物渲染输入只有 schema，故 `archi_generate` 与 `ApiGenerate` 步同批在此闭合。evaluator 取 `archi_module` + `archi_search` 仅核对契约资产落盘与模型声明，零写面。
- **`archi_api` 的可提及格收为四处**（`dev-design/executor`、`code-analyze/executor`、`implement/executor`、`code-review/evaluator`）与 archi 来源臂：其余相位 MUST NOT 下发。`archi_api` 是**只读**档，收面不影响写权。
- **`archi_generate` 的可下发格收为两处**（`dev-design/executor`、`code-analyze/executor`）与 archi 来源臂：理由同 `archi_api` 的收面——生成物的渲染输入只有 schema，而 schema 只在这两个相位写；`implement/executor` MUST NOT 下发（它仍持 `archi_api`，据 `remedy` 的第三态指向架构页会话）。
- **`test-design/executor` 的 `archi_module`**：契约在登记相位定死之后，「对着接口协议设计测试」需要 `assets.interface` 的 `ops` / `types` 键名；该格 SHALL 恰为 `[archi_search, archi_module]`，MUST NOT 追加其它 archi 工具（逐字沿用）。
- **矩阵单源**：`(phase, role)` → archi 工具名清单的映射 SHALL 只在 `archi_matrix` 一处（未命中即零 archi 工具），MUST NOT 在别处再写一份同名映射。`dev-design` 与 `code-analyze` 的 executor / evaluator **各分两行**，MUST NOT 合并成一行后按 role 分支。
- **写权不变量**：矩阵下发**模型写工具**（`archi_element` / `archi_relation`）的 `(phase, role)` 集合 SHALL 与 `compose::model_write_lock` 判定为 `None`（不挂会话锁）的集合**逐格相等**（两条方向都设断言）。**`archi_generate` 不在该对拍集**：它是写工具但不写模型（只写三类生成物）；它在矩阵里的两个格（两处登记相位）与「不挂锁」的集合**不再逐格相等**（`implement/executor` 挂锁且无该工具，两处登记相位不挂锁且有该工具——前者按旧口径也不相等，本变更把这一不等扩大为「两处登记相位有、proposal 与 implement 都无」）。
- **`archi_drift` 的四格**：`proposal/executor`（声明元素与边）、`dev-design/executor`（写登记与契约）、`code-analyze/executor`（同 dev-design）、`implement/executor`（改代码 ⇒ 未声明依赖）。`code-review` / `acceptance` MUST NOT 下发。
- **`archi_scaffold` 只给三处写权相位**（`proposal/executor`、`dev-design/executor`、`code-analyze/executor`）与 archi 来源臂——模型写权之外的下发等于许诺一个不会被允许落地的模板。
- **archi 来源臂**：`source = "archi"` 的会话 SHALL 装配为七内建全量 + **八个** archi 工具名 + `preamble = Some(<架构会话知识文本>)` + `before_done = Some(ArchiPreclose)`。该臂 SHALL 以 `source` 短路命中，MUST NOT 进入 `source_ref` 相位解析。该臂是「full 模式页内会话清理过期生成物」的**唯一通路**。
- `phase` / `role` SHALL 取自既有 provenance `source_ref` 定式 `{change_id}/{phase}/{role}/{attempt}`（不新增契约字段）；解析 SHALL 取尾三段的定式。
- 解析不出该定式（畸形 / 短段 / 未知 phase）SHALL **fail-closed**：零 archi 工具。
- 相位矩阵 SHALL 只对 `source = "change"` 生效（archi 来源臂不查矩阵、恒八工具全开）。
- `source = "explore"` 臂的 **archi 面 SHALL 恒为空**（逐字沿用）；其余**非 change、非 config** 来源 SHALL 恒「七内建全量 + 零 archi 工具 + `ask = Generic`」的显式构造。
- **change 臂的知识段**：`source = "change"` 会话在 `model_write_lock(provenance) == None`（即三处写权相位）时 SHALL 注入**同一份**架构会话知识（单来源）；其余相位（含 `implement/executor`）SHALL 保持 `preamble = None`。判据 MUST NOT 另立一份矩阵命中判定。
- 矩阵只决定**下发面**，不决定 prompt 文本（prompt 侧见 `desktop-phase-prompts`）；`preamble` 位只由装配层按来源决定。

#### Scenario: 逐相位矩阵命中（含 proposal 的三个撤格）

- **WHEN** 分别以 9 行矩阵的 `(phase, role)` 发起会话并审查该轮 definitions
- **THEN** 每行 definitions 中 archi 工具恰为矩阵勾选者（proposal 为 `module` / `search` / `drift` / `scaffold` / `element` / `relation`；dev-design 与 code-analyze 执行为全八名、两者评估为 `module` / `search`；test-design 为 `search` / `module`；implement 为 `module` / `api` / `drift`；code-review 为 `module` / `api`、acceptance 只 `module`），`RunStarted.tools` 与实际下发面逐名一致；proposal 轮零 `archi_api` / 零 `archi_generate` 定义

#### Scenario: 写工具与写权锁同集（对拍集不变）

- **WHEN** 遍历全部 `(phase, role)` 组合，对每个组合分别取矩阵结果与 `model_write_lock` 的返回值
- **THEN** 「矩阵含 `archi_element`」⟺「`model_write_lock` 返回 `None`」，两个方向逐格相等（archi 来源臂同判）；对拍集合恰为 `{archi_element, archi_relation}`；`archi_generate` 不参与该对拍（它在两处登记相位与 archi 臂被下发、在 proposal 与 implement 不被下发）

#### Scenario: proposal 的漂移自查面

- **WHEN** 以 `(proposal, executor)` 发起会话并审查该轮 definitions
- **THEN** 定义含 `archi_drift` 且不含 `archi_api` / `archi_generate`；调用 `archi_drift` 正常返回读数（成员校验通过）；调用 `archi_generate` 被成员校验拒绝（`tool_unavailable` + `is_error`，run 不中断）

#### Scenario: 知识段与写权同源

- **WHEN** 分别以 `(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `(implement, executor)` / `(code-review, evaluator)` 发起 change 会话并审查 `preamble` 位
- **THEN** 前三者 `preamble` 为架构会话知识（与 archi 臂逐字相同）；后两者 `preamble` 为 `None`；五者的工具面仍按矩阵下发

#### Scenario: 矩阵外零 archi 工具

- **WHEN** 以 `(test-gen, executor)` / `(test-execution, executor)` / `(archive, spec_sync)` / `(code-analyze, decision)` 发起会话
- **THEN** definitions 与 `RunStarted.tools` 均不含任何 archi 工具；该轮调用 archi 工具（含 `archi_generate`）按成员校验拒绝

#### Scenario: 畸形 source_ref fail-closed

- **WHEN** `source = "change"` 而 `source_ref` 缺失 / 段数不足 / phase 段不可识别
- **THEN** 装配结果为零 archi 工具（回落七内建全量）、`preamble = None`，MUST NOT 抛出装配错误、MUST NOT 给全量 archi 工具

#### Scenario: archi 来源全工具面加知识

- **WHEN** 以 `source = "archi"`（`source_ref = null`）发起会话并审查该轮请求组装
- **THEN** `tools` 位为七内建全量（含 `write`）另加**八个** archi 工具名、`preamble` 为架构会话知识文本、`before_done` 为 `Some(ArchiPreclose)`；definitions 含八个 archi 定义且 `RunStarted.tools` 逐名一致

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的两写权相位** SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**五段**（本变更是骨架的第四次改写：在三资产分工之上加一层「拓扑 / 登记」的身份划分，并把设计顺序改为跨相位表述）：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「为什么这样切、有什么坑、什么不归它管」（理由）。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。
- **拓扑 / 登记两层（本变更新增，取代「设计顺序」里的单相位三步）**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 落笔顺序跨相位：先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（文档散文）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由**——`x-function.description` 只写调用方要知道的语义（做什么 / 边界 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；本变更按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_module` 定位与三资产 / `archi_drift` 漂移读数 / `archi_scaffold` 字段词典）；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**两格例外**：`archi_api`（接口三动作：`bootstrap` / `link` / `check`）与 `archi_generate`（生成物重生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读五件」、MUST NOT 用相位名 / 检查点排布教学；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_module` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_generate` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_drift` 非空即逐条修；`archi_api`（`check`）查两轴仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude`，非法由 `archi_drift` 点名。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分组容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列「值域不进知识文本」纪律逐字沿用：

- `gate` / `api` / `kind` 的值域与缺省档 SHALL 由工具面承载（参数 `description` 与 `archi_scaffold` 词典），骨架 MUST NOT 再写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）；判据长表 MUST NOT 复制进知识文本。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**（写 `.schema.json` 时要用到的名字），枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**本变更新增的一条禁令**：**判据档位与检查点知识 MUST NOT 进骨架**（四原则 / 元素事实 / 哪几个相位跑检查，都是「写完才判得出的事」，且相位名与检查点排布会漂）。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案（模块头表述 / 测试 doc 的抬锚口径 / 两条失败文案）同批更新。**净增来源只有「拓扑 / 登记」段**：删「设计顺序」的单相位三步表述换成一句跨相位句，其余四段逐字保留；超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 拓扑登记 / 手改出口 / 留给判断四段任一。
- **尽力增强、不炸 run**：知识拼装失败 SHALL 降级为 `preamble = None`，MUST NOT 让发起点 `Err`、MUST NOT 中断 run；知识文本 MUST NOT 含 `<>` 一类占位符。
- **单条 System**：该知识 MUST NOT 以独立第二条 System 消息下发。

#### Scenario: 五段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含五段语义：三资产分工（含「文档是产品面」）、**拓扑 / 登记两层（含可读出判据与跨相位落笔顺序）**、三条不可越界（文档不列接口 / schema 不写理由 / TOML 不造空元素）、工具面（**全相位读四件**的「何时用」+ **两格例外**（`archi_api` / `archi_generate`）+ 写两件的「参数面即字段清单」+ 手改出口一句 + 自检纪律）、留给判断 + 兼容；MUST NOT 出现语法教学段

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 判据与相位知识不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零四原则 / 零「元素有代码 ⇒ error」/ 零「哪几个相位跑架构检查」类表述；零 `archi_check` / `apicheck` 一类步名与报告版本号；`x-` 面五项枚举仍逐名在场

#### Scenario: 语法知识零残留

- **WHEN** 对骨架做机械检查
- **THEN** 零示例 TOML 围栏（` ``` ` 计数为 0）、零 `[element.` 前缀、零字段值域行、零结构诊断词（`orphanHierarchy` / `dependsOnAncestor` / `invalidValue` / `unknownField` / `missingField` / `syntaxError` 全零命中）、零 `entry` 三档长表

#### Scenario: 三条不可越界逐条在场

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；`x-` 面封闭**五项逐名**在场；「空 schema」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 + 接口两条同目录资产）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进（七工具面 + 八 archi 工具不变），MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_drift` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_module` 带 `file:line`」「契约面可调 `archi_api` 查两轴（**仅已下发该工具的会话**）」「生成物过期调 `archi_generate` 重生成、MUST NOT 手改生成物（**仅已下发该工具的会话**）」「写盘后画布不自动更新、提示用户刷新」「续接历史会话先取当下模型」六条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件（`archi_search` / `archi_module` / `archi_drift` / `archi_scaffold`）与两件写工具（`archi_element` / `archi_relation`）逐名在场；`archi_api` / `archi_generate` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），MUST NOT 出现「读五件」式并列、MUST NOT 写成无条件可用；含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`

### Requirement: archi_api 只读工具的自检与草稿契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_api`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**接口面自检、起草与引用计算**（`check` 自检、`bootstrap` 双草稿、`link` 算 `$ref`）：

```json
{ "name": "archi_api",
  "arguments": { "action": "check" | "bootstrap" | "link", "element": "<FQN>",
                 "from": "<FQN>", "to": "<FQN>", "name": "<导出名>" } }
```

- **三动作封闭**：`action` SHALL 只接受 `check` / `bootstrap` / `link` 三值（封闭值集；词汇外值以 `is_error` 回灌并点名三个合法值，MUST NOT 静默退化）。
- **`check` = 两轴结构化结果**：返回「生成物新鲜度」与「契约 vs 代码」两轴的并列内容——① 三类差异（`mismatched` / `orphaned` / `missing`，repo 相对串，取自与 IPC 同一份比对实现；形状为 `ArchiApiCheck` 的**四键** `meta` + 三列，本变更后**无 `enabled`**）；② 契约判据摘要（按 `category` 计数的映射 + 逐条 `{ kind, category, element, target, message }`）。响应 SHALL 复用既有出线形状（`ArchiApiCheck` 的字段与 `ArchiApiFinding` 的条目），MUST NOT 在工具执行体内另拼一份投影；MUST NOT 各自实现在第二处（判定单源）。**历史 `api-*` fence MUST NOT 产生任何计数或提示**（它已退化为普通文档内容）。
- **`check` 的处置结论 `remedy`（本变更新增，工具响应层）**：`check` 响应 SHALL 另含一个顶层 `remedy` 键，按三态取值——① 三类差异全空 ⇒ `null`（无处置可给）；② 有差异且**本轮下发面含** `archi_generate` ⇒ 指向该工具本身（调用即生成，MUST NOT 手改生成物）；③ 有差异且本轮**无**该工具（如 `implement/executor`）⇒ 指向「请用户在架构页会话生成」并明写「MUST NOT 手改生成物」。该键 SHALL 只存在于工具响应层：MUST NOT 进 `ArchiApiCheck` DTO、MUST NOT 进 bindings、MUST NOT 成为枚举或新词汇（与既有「agent 面是文本、人类面是结构化 DTO」的差异同源）。
- **`bootstrap` = 双草稿（起草第一步）**：`element` 必填，返回 `{ schema, doc }` 两段草稿文本——与 `api::bootstrap` 同一份内容（形态归 `desktop-archi-api`「bootstrap 双草稿（schema 骨架 + doc 骨架）」），本能力 MUST NOT 另立第二份形态判据。该动作是新建 / 补接口的**第一步**，描述面 SHALL 说出这句指路（否则 agent 只知它能出草稿、不知该先用它）。`element` 缺失 / 元素不存在 / 无实现入口 ⇒ `is_error` 并透传 `ApiError` 文案。
- **`link` = `$ref` 串计算（纯计算，零读盘写盘）**：
  - 跨元素形态：`{ from, to, name }` → `"<ref_relative(from, to)>#/$defs/<name>"`（例：`"../../Desktop/Components/Agent/AgentInput.schema.json#/$defs/AgentInputProps"`）；
  - 本模块形态：`{ element, name }` → `"#/$defs/<name>"`；
  - `from` / `to` 缺失或非 FQN 形态、`name` 非 ASCII 标识符 ⇒ `is_error` 点名成因；两形态互斥（同给 `to` 与省略 `to` 以外的一切组合都拒）。
  - 描述面 SHALL 明写「跨元素 `$ref` 用 `link` 算，勿手拼」——手算 `../` 层数少一层会绕过 `apiRefMissing`，到编译期才炸。
- **零写盘（本变更改写）**：三动作 MUST NOT 创建 / 覆盖 / 删除任何文件——落盘仍由会话经 `write` / `edit`（写闸校验）执行。**生成物过期不再由本工具或「本仓命令」承担**：渲染与写盘由专用工具 `archi_generate` 经端口委托写盘单点完成（见「archi_generate 生成物工具（渲染 → 保护 → 写盘端口）」）；`archi_api` 仍**只读**，且 MUST NOT 因生成工具存在而扩动作或升档。旧句「MUST NOT 存在『写生成物 / 写契约』的专用工具」**作废**：写生成物的专用工具 SHALL 存在（`archi_generate`），但 `archi-runtime` 对 agent 面仍不可达（写盘经 `core/archi` 的端口由壳层注入，见 `desktop-crate-layout`）；写契约仍无专用工具（走 `write` / `edit` + 写闸）。
- **结构错以 `is_error` 回灌**：模型含任一结构诊断时三动作 SHALL 返回 `is_error` ToolResult（诊断清单带 `file:line`），MUST NOT 返回部分结果、MUST NOT 抛 panic。
- **体量受上限约束**：响应 SHALL 经 `tools::cap_result` 的既有 L1 上限单点（MUST NOT 为本工具新增截断逻辑）；超限时摘要（按 `category` 计数）优先保留；`remedy` 是短串，MUST NOT 因它改上限。
- **上下文路由沿用**：执行体 SHALL 经 `LoopTurn` 的 per-turn `ArchiContext` 路由（root + 模型读面），MUST NOT 新增 `ToolExec` 变体、MUST NOT 把 store 句柄塞进七通用工具的 `execute` 签名。
- **无路径参数**：本工具不带 `path` 参数 ⇒ 路径沙箱对它恒原样返回（MUST NOT 因缺字段报错），写入保护对它零射程（读面全开放）。
- **提示面（本变更改写）**：被下发本工具的相位 prompt SHALL 有一行说明（沿既有「额外可用只读工具」写法，当前为 `implementation-generator.md`），内容限于「改完代码可自查生成物新鲜度与契约判据（`check`）；**本相位不改契约**——契约不符时改代码追上契约，或停下说明冲突由用户决定 backtrack」；MUST NOT 再写「生成物过期用既有命令重生成」（该指代在通用工作区不成立）。
- **描述面（`mount.rs`，本变更改写第 ④ 句）**：`archi_api` 的工具描述 SHALL 含四句，且 MUST NOT 复制契约 md 的段形态长表（形态归 `desktop-archi-api`）、MUST NOT 内建本仓专用命令名（生成命令归属各仓文档面）——① `bootstrap` 是新建 / 补接口的第一步（给两份草稿）；② `link` 算 `$ref` 串（勿手拼）；③ **三类**生成物的点名（架构域 `INDEX.toml`、入口同级 `.i.rs` / `.i.ts`）连同「MUST NOT 手改生成物」，且过期时改由 `archi_generate` 重生成；④ **冷启动口径换面**「判据摘要全量、无『接口面是否启用』这一层：没有 schema 时每个 `api = declared` 元素各一条 `schemaMissing`，`warn` 档不阻断」——描述 MUST NOT 再出现 `enabled` / 「不等于零问题」措辞。MUST NOT 把 `.schema.json` 说成生成物。

#### Scenario: check 返回两轴且历史 fence 零计数

- **WHEN** 在 implement/executor 会话（或架构页 `source = "archi"` 会话）中调用 `archi_api(action = "check")`，某元素的文档仍含两个历史 `api-op` fence
- **THEN** 响应含三类差异与按 `category` 计数的判据摘要（逐条含 `kind` / `element` / `message`）；响应内零「fence 残留」类计数键；调用前后磁盘字节完全相同；`archi_api` 与 IPC 的 `archi_api_check` 报的三类差异集合逐条相等

#### Scenario: remedy 三态

- **WHEN** 分别在「三类差异全空」「有 `mismatched` 且本轮下发 `archi_generate`（`dev-design/executor`）」「有 `mismatched` 且本轮无该工具（`implement/executor`）」三种会话调用 `check`
- **THEN** `remedy` 依次为 `null` / 指向 `archi_generate` 的短串 / 指向「架构页会话生成」且含「MUST NOT 手改生成物」的短串；三例的 `artifacts` 与 `findings` 两轴内容不受 `remedy` 影响

#### Scenario: remedy 不进 DTO 面

- **WHEN** 审查 `check` 响应键集与 `bindings.ts` / `bindings.zod.ts`
- **THEN** 工具响应含 `remedy`，而 `ArchiApiCheck` 的 DTO 键集（**本变更后四键**：`meta` / `mismatched` / `orphaned` / `missing`，零 `enabled`）与两份 bindings 文件逐字不变（零 `remedy` 字样）

#### Scenario: bootstrap 双草稿只出文本

- **WHEN** 调用 `archi_api(action = "bootstrap", element = "App.Auth")`
- **THEN** 返回 `{ schema, doc }`：`schema` 含 `$id` / `title` / `properties` 占位与 `$defs`，`doc` 只有 H1 + 一句指引（形态归 `desktop-archi-api`）；磁盘零变化；缺 `element` 或元素不存在 ⇒ `is_error` 且文案点名成因

#### Scenario: link 两形态各出正确串

- **WHEN** 分别以 `{ from: "Backend.Infra.ArchiRuntime", to: "Backend.Core.Foundation", name: "Summary" }` 与 `{ element: "Backend.Core.Foundation", name: "Summary" }` 调用
- **THEN** 前者出 `"../../Core/Foundation/Backend.Core.Foundation.schema.json#/$defs/Summary"`（前缀与 `paths::ref_relative` 逐字一致）、后者出 `"#/$defs/Summary"`；两次都零写盘

#### Scenario: link 参数面互斥与校验

- **WHEN** 以 `{ from, name }`（缺 `to` 且缺 `element`）、`{ from, to, name: "a.b" }`、`action = "generate"` 分别调用
- **THEN** 三者均 `is_error`：前者点名缺 `to` / `element`，中者点名 `name` 须为标识符，后者点名合法三值（`check` / `bootstrap` / `link`，`generate` 不是本工具的动作）；零写盘

#### Scenario: 词汇外动作被拒

- **WHEN** 调用 `archi_api(action = "generate")` 或 `action = "write"`（词汇外值）
- **THEN** 返回 `is_error` 并点名合法值 `check` / `bootstrap` / `link`；零写盘、零副作用

#### Scenario: 结构错回灌而不崩

- **WHEN** 模型被写成语法错后调用 `archi_api(action = "check")`
- **THEN** 返回 `is_error` ToolResult（诊断带 `file:line`），run 不中断、进程不 panic

#### Scenario: 体量经单点上限

- **WHEN** 契约面有数十条判据时调用 `check`
- **THEN** 响应被 `tools::cap_result` 截断（沿既有 L1 上限），摘要保留；工具执行体内零第二份截断实现

#### Scenario: 描述面冷启动句随 schemaMissing 换面

- **WHEN** 读取 `mount.rs` 的 `archi_api` 描述与 `mount_test.rs` 的断言
- **THEN** 描述含 `schemaMissing` 且含「不阻断」语义；`enabled` / 「不等于零问题」零命中；参数 schema（`action` 三值 / `element` / `from` / `to` / `name` 可选 / `required == ["action"]`）、`MUST NOT` / 手改生成物 / 重生成 / 第一步 / 三类生成物点名逐字保留

### Requirement: archi_drift 只读工具的漂移读数契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_drift`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**读漂移判据**（写完模型 / 改完代码后自查覆盖、归属与契约面）：

```jsonc
{ "name": "archi_drift",
  "parameters": { "scope": "可选。'summary'（缺省）| 'entries' | 'files'" } }
```

- **恒全仓、参数面封闭（本变更换面）**：本工具 SHALL 以 `change = None` 调判定（archi 臂 root = 会话 cwd = 主仓根，无 change 上下文）；判定恒为**全仓单模式**（模式轴与变更集整体退役，见 `desktop-archi-drift`）——参数面 MUST NOT 含 `mode`，MUST NOT 含 `root`（取 `PerTurn` 的 `ArchiContext.root`），判定 MUST NOT 派生或接收变更集。
- **三值 `scope`**：值名 SHALL 恰为 `summary` / `entries` / `files`（与 `archi_search` 的 `elements` / `doc` / `all` 同风格）；词汇外值 SHALL 以 `is_error` 回灌并点名三个合法值，MUST NOT 静默退化或缺省。
- **逐级追加的响应形状（本变更换面）**（同一投影逐级加字段，MUST NOT 三份拼装）：
  - `summary`（缺省）：`status` / `passed` / `modelHash` / `model`（元素数、关系数、`byGate` 分布、`structuralErrors` 计数与明细）/ `counts`（`errors` / `warnings` / `suppressed` / 契约判据三档计数 / 扫描四项计数，**无 `observations`**）/ **`errors` 与 `warnings` 与 `modelWarnings` 全量明细** / 契约判据 `byKind` 计数 / `durationMs`。**无 `mode` 键**。
  - `entries`：追加契约判据条目全量（`observations` 桶已随报告 `version 4` 退役，本层 MUST NOT 再注入）。
  - `files`：追加 `files`（`unmatched` / `matched` / `excluded` / `unresolved` 全量）。
- **描述面读数口径（本变更改写）**：工具描述 SHALL 与判定面同向——① 归属面覆盖全部 `path` 非空元素（`gate` **不参与匹配**），`unmatchedFiles` 只剩**真无主**文件（明细只在 `scope = files` 出现，计数位在 `summary`）；② `errors` / `warnings` / `apiFindings` 非空即逐条修，`warn` 档（未声明的实现、资产缺口、判不了）不阻断、`errors` 档阻断；③ `files` 只在排查归属问题时用。描述 MUST NOT 再出现「`gate` 全 `off` 时 `unmatchedFiles` 是数百条量级的常态」一类旧口径（`gate` 已不参与归属，旧句会教模型把「真无主文件」读成常态）。
- **投影单点**：响应 SHALL 由 `sdk/archi_drift_view` 的 `drift_summary` （及 `drift_entries` / `drift_files`）投影产出，工具执行体 MUST NOT 另拼一份 JSON；`durationMs` SHALL 由执行体以 `std::time::Instant` 计时（MUST NOT 改 `core/archi` 的报告结构）。
- **错误面**：模型结构错 / 看护配置非法 / 扫描硬失败 SHALL 以 `is_error` 回灌（透传 `CheckError::message`，`Config` 文案含具体条目，如「`ignore` 第 N 条缺 `to`」），MUST NOT 返回部分结果、MUST NOT panic。
- **零跨调用缓存**：每次调用 SHALL 现算（沿 `archi_search` 纪律），MUST NOT 在进程内缓存报告；`durationMs` 是让重复调用成本可见的唯一手段。
- **体量受上限约束**：响应 SHALL 经 `tools::cap_result`（摘要优先保留：截断时计数仍在）；描述 SHALL 提示 `files` 只在排查归属问题时用。
- **只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（沙箱原样返回、写入保护零射程）。

#### Scenario: 三 scope 逐级追加

- **WHEN** 依次以 `scope = "summary"` / `"entries"` / `"files"` 调用 `archi_drift`
- **THEN** `summary` 含 `status` / `passed` / `counts` / `errors` / `warnings` / `modelWarnings` / 判据 `byKind` 计数与 `durationMs`，但无 `mode` / `observations` / 判据条目 / 文件清单；`entries` 追加判据条目（零 `observations` 键）；`files` 再追加扫描四类清单；三者的 `counts` 逐字段相等

#### Scenario: 归属面全量与描述面同向

- **WHEN** 在本仓（54 元素全 `off`）以缺省 scope 调用
- **THEN** `counts.scan.unmatched` 只剩真无主文件的计数（本仓为个位数），`matched` 非空；`summary` 零 `unmatchedFiles` 路径串（明细只在 `scope = "files"` 并经 `cap_result` 截断留痕）；工具描述含「归属面覆盖全部 `path` 非空元素」与「`errors` / `warnings` / `apiFindings` 非空即逐条修」，零「`gate` 全 `off` 时 `unmatchedFiles`」句

#### Scenario: 词汇外 scope 与坏模型

- **WHEN** 分别以 `scope = "full"`（词汇外）与在模型被写坏后以缺省 scope 调用
- **THEN** 前者 `is_error` 并点名 `summary` / `entries` / `files` 三值；后者 `is_error` 且诊断带 `file:line`，run 不中断、进程不 panic

#### Scenario: 重复调用各自计时零缓存

- **WHEN** 在同一轮内连续两次调用 `archi_drift`
- **THEN** 两次响应各自含独立 `durationMs`、`modelHash` 逐字相同；源码复核无跨调用缓存的报告容器

#### Scenario: 描述面旧口径零残留

- **WHEN** 读取 `mount.rs` 的 `archi_drift` 描述与 `mount_test.rs` 的断言
- **THEN** 描述零「`gate` 全 off 时」「常态不是错误」措辞；参数面（`scope` 三值、`required == []`、零 `mode` / 零 `root`）与「恒全仓、零写盘」语义逐字保留

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/compose.rs` | 矩阵单源 | `("proposal", "executor")` = `[archi_module, archi_search, archi_drift, archi_scaffold, archi_element, archi_relation]`；其余八行逐字不变；写工具 ⇔ `model_write_lock` 同集对拍集仍恰 `{archi_element, archi_relation}` |
| `crates/infra/agent/src/archi_knowledge.rs` + `archi-knowledge.md` | 知识骨架 | 五段（三资产 / 拓扑登记 / 三条不可越界 / 工具面 / 留给判断）；**工具行按可用面分层（全相位读四件 + 写两件；`archi_api` / `archi_generate` 为「两格例外」）**；体量锚按重测值冻结；零判据与相位知识；`x-` 面五项逐名 |
| `crates/infra/agent/src/sdk/mount.rs` | 工具描述面（**本变更三处**） | `archi_api_definition` 第 ④ 句改 `schemaMissing` 冷启动（零 `enabled`）；`archi_drift_definition` 改「归属面全量 + 三桶非空即修」（零「`gate` 全 off」）；`archi_scaffold_definition` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话；参数面 / 工具名 / 档位 / `build_registry` 项数零变化 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | `CheckInput` 第二驱动面 | `archi_drift` 改 `CheckInput { root, change: None, cancel }`；`archi_api check` 构造 `ElementFacts::build(root, elements, &[])` 传给 `api::findings`；参数面与响应投影单源不变 |
| `crates/infra/agent/src/sdk/preclose.rs` | 收口自检驱动面 | `CheckInput` 去 `mode` / `changed`；fail-open 三面（notice / 不改 `TurnDone` subtype / 不可阻断收敛）逐字不变 |
| `crates/infra/agent/src/sdk/archi_drift_view.rs` | 投影单点 | `drift_summary` 去 `mode` / `counts.observations` / `scan.changedFiles`；`bySeverity` 读 `finding.tier`；`drift_entries` 不注入 `observations`；三 scope 层级（summary ⊂ entries ⊂ files）不变 |
| `crates/infra/agent/src/{compose,archi_knowledge}_test.rs` | 双语料 | 矩阵九行逐格断言（含 proposal 三个撤格与 `archi_drift` 新增格）；写工具对拍两个方向；骨架五段 / 可读出判据 / **工具行两格例外** / 体量 / 零判据知识五组断言 |
| `crates/infra/agent/src/sdk/mount_test.rs` | 描述断言面 | `archi_api` 冷启动句换 `schemaMissing`（`enabled` 零命中）、`archi_drift` 归属与读数句换面（「`gate` 全 off」零命中）、`archi_scaffold` 的 `bootstrap` 指路限定；参数面与单源断言逐字不变 |

### 模块增量：工具面收面与知识跨相位改写（archi-assets-phase-responsibility）

主基线既有行逐字沿用；本变更受影响模块如下：

| 项 | 变化 | 描述 |
|---|---|---|
| `(proposal, executor)` 行 | 撤两格 / 增一格 | 撤 `archi_api` / `archi_generate`、增 `archi_drift`（六名集合） |
| `archi_api` 的「三格扩面」 | 收为两格 | 起草相位由三处收为两处（dev-design / code-analyze）+ implement / code-review 两处只读消费 |
| `archi_generate` 的可下发格 | 收为两格 | dev-design / code-analyze + archi 臂；proposal 与 implement 均无 |
| 知识骨架 | 第四次改写 | 加「拓扑 / 登记」段与可读出判据；设计顺序改跨相位一句；**工具行按可用面分层（全相位读四件 + 两写；`archi_api` / `archi_generate` 为两格例外）**；新增「判据与相位知识不进骨架」禁令；体量锚重测 |
| 工具描述面（`mount.rs` / `mount_test.rs`） | 三处换面 | `archi_api` 冷启动句（`enabled` → `schemaMissing`）、`archi_drift` 归属与读数句（「`gate` 全 off」→「归属面全量 + 三桶非空即修」）、`archi_scaffold` 的 `bootstrap` 指路（限定两格例外）；参数面与档位零变化 |
| 知识注入面 | 零改动 | 三处写权相位 + archi 臂仍注入同一份（`model_write_lock == None` 单判据） |
