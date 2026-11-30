# desktop-change-orchestration（delta）

> 基线：`openspec/specs/desktop-change-orchestration/spec.md`。**本变更**：ADDED ×1（`ApiGenerate` 步接线与确定性生成）+ MODIFIED ×2（决策 prompt 的覆盖率归因框架与变更目录行 / `DecisionInput.change`）。归档时 ADDED 原样并入基线、MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## ADDED Requirements

### Requirement: ApiGenerate 步接线与确定性生成

Walker SHALL 执行契约生成步（`StepNode::ApiGenerate` / `ToolCommand::ApiGenerate`，相位序列见 `desktop-workflow-write-face`「相位定义有序 step 序列与 artifact 清单」），语义为**契约冻结之后机械生成一轮生成物**：evaluator 因此看到新鲜生成物，`implement` 开相时生成物已就位（`implement` 无写权、相位锁不许它生成）。本步 MUST NOT 被当作门禁：它不判 `passed` 的检查结论、不代写 fail `phase_log`、不触发决策分叉。

- **port 四件**：`orchestration::port` SHALL 定义 `ToolCommand::ApiGenerate { change_id }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`struct ArtifactGenerateOutcome { written: Vec<String>, unchanged: Vec<String>, diagnostics: Vec<String>, fault: Option<RunFault> }`（repo 相对 POSIX 串 + 诊断行，**MUST NOT 出线**：不进 IPC、不进 `RunUpdate` / `RunNodeRecord`、不改 `bindings.ts`，与 `RunFault` 同口径），以及**独立** `trait ArtifactGenerateRunner`。MUST NOT 把生成塞进 `ArchiCheckRunner`——一个 runner 一件事，且那是只读判定、这是写盘动作。
- **写盘单点与零第二份实现**：runner 实现 SHALL 委托 `archi::api::workspace_render`（渲染，纯读、零写盘、零 spawn）+ `api_artifacts::write_artifacts`（唯一写盘单点）。orchestration 侧 MUST NOT 重实现渲染 / 比对 / 写盘，MUST NOT 出现第二份 `fs::write` 生成物，MUST NOT 新增第三方依赖（`infra/archi` 已具备 `archi` 与 `foundation`）。
- **fault 先于结论**（沿用「执行面归因 RunFault 与门禁步分派」的两条收敛语义）：`fault = Stopped` ⇒ 节点 `stopped` + `Terminal::stopped`；`fault = Environment(…)` ⇒ 节点 `failed` + `Terminal::failed`，零 WorkerAgent 会话、零反馈边计数、零 `phase_next` 分叉。
- **失败走定向反馈边**：`diagnostics` 非空（写闸拒收 / IO 失败）⇒ 诊断注入**同一 executor 会话**、反馈计数 +1；超 `ARCHI_FEEDBACK_LIMIT`（3，与 implement 的 archi-check 同源常量）⇒ 升格相位 fail。成功（含 `written` 与 `unchanged` 皆空 = 零产出）⇒ 步 `passed`。
- **零产出是成功**：接口面留白、未写 `.schema.json`、入口未解析（目录型根未声明 `entry` 且候选全不落盘）⇒ `written` / `unchanged` 皆空、步 `passed`，MUST NOT 以 `Err` 或 fail 表达（口径同 `desktop-archi-agent`「archi_generate 生成物工具」）。
- **幂等**：同一契约连跑两次，第二次全部进 `unchanged`（写盘幂等语义归 `write_artifacts`，本步 MUST NOT 另实现一次比对）。
- **装配面**：`LocalToolSteps` SHALL 增 `generate` 字段（构造入参 +1）并在 `execute()` 内分派；shell 装配 SHALL 注入 infra 侧实现。runner 缺席（生产不可达）SHALL 以显式 `Err` 收场，MUST NOT 静默成功、MUST NOT panic。

#### Scenario: 生成成功且第二次幂等

- **WHEN** 在 `(dev-design, executor)` 之后执行同一相位的 `ApiGenerate` 步两次（契约两次之间未变）
- **THEN** 第一次 `written` 与盘上实际变化一一对应、步 `passed`；第二次 `written` 为空、目标全进 `unchanged`、步仍 `passed`；两次期间未变化生成物的 `mtime` 不变

#### Scenario: 生成失败注回同一会话

- **WHEN** 接口文件过不了写闸（诊断非空）第 1 次与第 4 次
- **THEN** 前三次诊断注入同一 executor 会话（反馈计数逐次 +1、无新会话），第 4 次升格相位 fail（`ARCHI_FEEDBACK_LIMIT = 3`）；生成 / 检查之间不出现第二次写盘实现

#### Scenario: 停止与环境错误各自可辨

- **WHEN** 生成过程中用户停止（`fault = Stopped`），以及 runner 以 `fault = Environment(…)` 收场
- **THEN** 前者节点 `stopped`、run 收敛 `Terminal::stopped`（MUST NOT 显为失败）；后者节点 `failed`、run 收敛 `Terminal::failed`，零会话、零反馈边计数、零决策分叉

#### Scenario: 零产出记成功

- **WHEN** 对「接口面留白」与「入口未解析（目录型根、未声明 `entry`、候选全不落盘）」两类元素执行该步
- **THEN** 步 `passed`、`written` 与 `unchanged` 皆空、磁盘零变化；evaluator 步照常执行（零产出不阻断相位）

#### Scenario: 装配缺席不静默成功

- **WHEN** runner 未装配（构造缺席）时执行该步
- **THEN** 返回显式 `Err`（文案点名装配缺失）、零写盘、进程不 panic、run 不静默推进

## MODIFIED Requirements

### Requirement: 决策协议

写面 `phase_next` 返回决策分叉触发（任意相位最新 fail 条目未挂决策会话；或窗口 fail 数达重试上限的标注变体）时，walker SHALL 唤起决策 agent（compose_turn 新会话，`ModelLevel::High`）；walker 自走同相位重跑 SHALL 退役（盲目重跑的会话消耗高于一次决策）。确定性相位（initialize / archive：executor / evaluator 双缺席）不触发决策，fail 落账照常同相位重路由。决策 agent 输入 SHALL 有界且来自 db 状态与写面响应：fail checklist（fail 项 + evidence）、失败条目 `report`（失败报告原文，见「失败升格落账与决策信息面」）、`change`（change **目录名**，供 agent 定位 `openspec/changes/<name>/` 与其中的 `proposal.md` 变更范围）、`allowed_backtrack_phases`（写面 `phase_next` 白名单，**随分叉错误响应下发**——walker MUST NOT 跨轮缓存（run 首轮即分叉时无「上一站」可缓存），MUST NOT 自相位表推导；每项 SHALL 携相位特性描述与该相位声明的可操作产物清单，描述 / 产物单源 = 本期相位表 `PhaseDefinition.description` / `PhaseDefinition.artifact_manifest`，随表分派不串味）、候选相位最近一次 eval report、`backtrack_window`（回溯重做窗口集合，透传自写面 error 响应——每项携发起相位 / 目标相位 / 两个泳道序 / 原因原文；walker MUST NOT 自读 store、MUST NOT 自相位表二次推导，判据单源见 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」）。决策 prompt 白名单段 SHALL 逐条渲染 `- <相位 id>（<特性描述>）：<可操作产物段>`，供决策 agent 判断回溯目标（回溯即重做该相位产物；描述空串退化为 id-only 行，零声明产物渲染「无声明产物」）。决策输入 MUST NOT 携相位 retry 语义标记（retry 已退役，无「评估-only / 带 executor」二分支指引）。决策输出 SHALL 为**经 `finish_step` 工具提交**的封闭集**两动作**（本变更把 `ask` 迁出为独立工具，`ask` 不再是决策动作）：

- `{ action: "backtrack", to ∈ 白名单, reason ≤500 }` — 自治，walker 经写面 `backtrack` 执行；目标为失败相位自身即「重做本相位」（仅当该相位在白名单内）；
- `{ action: "stop", reason }` — 终止 run。

**无法裁决时 SHALL 调用 `ask` 工具**（`ask_user_question`，见 desktop-agent-execution「ask 工具协议与阻塞应答通道」与本文「流程内 ask 停等与双入口应答」）——该工具在同一 turn 内阻塞、应答后模型继续，MUST NOT 以决策动作的形式提交提问（`finish_step` 的 decision 形态 `enum` MUST NOT 含 `ask`，`question` / `options` 两个 property 随之删除）。`finish_step` 的 decision 形态 `description` SHALL 明示该指路（两动作 + 「无法裁决时调用 `ask_user_question` 工具（问题 + 非空选项）」）。

封闭集外的动作（含已退役的 `retry` 与已迁出的 `ask`）与形状漂移 SHALL 由 `finish_step` 的工具校验 `Err` **当场回灌**（is_error ToolResult，模型在同一 turn 内纠正重试）——MUST NOT 一次即打死 run，MUST NOT 跨轮计数。`DecisionAction` SHALL 只含 `backtrack` / `stop` 两变体（`Ask` 历史遗留已删除，不再为历史 `SystemNotice{finish_step}` 载荷保留反序列化兼容）——封闭集外的历史 `ask` 载荷 SHALL 在 schema / `validate` / 载荷提取三层同源拒绝，MUST NOT 保留第三变体、MUST NOT 为它保留 walker 防御臂。重做语义 SHALL 由白名单自含承载（单一载体）：`allowed_backtrack_phases` 含失败相位自身 ⟺ 该相位可重做（其 step 序列含 agent 步）；零 agent 步的相位（test-execution / archive）自身不入白名单——决策上下文里不存在「重做本相位」这个选项。

决策 prompt SHALL 增「回溯重做窗口」段：段内容 SHALL 复用写面渲染单点（MUST NOT 在 orchestration 侧另持第二份文案或第二份判据），只渲染各窗口的原因原文、以 `<backtrack reason>` / `</backtrack>` 定界、零相位 id 与零属性；集合为空时整段省略（不留标题）。段位置 SHALL 在 `## 失败相位报告` **之前**（段序最前，紧跟开头一句「相位…评估失败，需要你做出路由决策」之后）——背景信息比失败明细更宏观。该段与「可回溯白名单」段不构成语义混淆：白名单供 agent 选目标（携相位 id 与产物、有硬约束力），窗口段供 agent 知道为什么被叫回来（零相位 id、零约束力）。

段内条目数 SHALL 由写面下发的集合决定，且该集合的规模语义 MUST 写成双分支（与写面同一双分支，MUST NOT 只写其中一支）：**未超过写面上限（`MAX_BACKTRACK_WINDOWS`，0 / 1 / 2 层）时全量并集**（0 层即整段省略，1 / 2 层全部渲染，多窗互不暂停互不覆盖）；**超过上限时取创建序末位两层**，被裁的恒为创建序最早那条（等价于该组中 `from_index` 最大者；「最旧最宽」只是其常见口语后果）。越限裁剪的**唯一实现点**在写面「回溯重做窗口推导与 prompt 携带」——本侧对传入集合逐条渲染，MUST NOT 自行实现一次上限裁剪（第二套裁剪会与写面的并集语义分叉）；该常量定义在写面 `phase_table.rs`，本侧只引用其语义、不另行定义。

决策面携带窗口的收益 SHALL 如实记为**语义级**而非结构级：窗口段只渲染原因原文（不含 `from` / `to`），故「同一原因再次回跳同一目标」只能靠原因文本的语义理解识别，MUST NOT 宣称其与「渲染 `from` / `to` 的结构判据」等价。该降级已接受（现状决策 prompt 零历史回溯信息，弱化后仍显著优于现状；深层重复回跳仍由 `MAX_ROUNDS=20` 兜底）；升级路径为渲染 fn 单点加回 `from` / `to`，结构体与判据零改动。

决策 prompt SHALL 渲染**变更目录**一行（紧随开头一句、不改变既有段序与段内容）：`openspec/changes/<change>/`（`<change>` 取 `DecisionInput.change`，即 change **目录名**；MUST NOT 用 `change_id`——它是 UUID，拼出的路径不存在），并注明提案与变更范围见该目录的 `proposal.md`。该行**只补路径、不预抽内容**：agent 自行决定读不读、读哪一段（把内容塞进 prompt 会多一处文件解析与一处文本裁剪，且 `proposal.md` 形态可能漂移）。

决策 prompt SHALL 增「覆盖率不足的归因框架」段，且注入口径 SHALL 为**粗门控**：`input.phase == "test-execution"` 时恒注入（纯测试失败也会看到该段，属噪声但无害；MUST NOT 为区分「测试失败」与「覆盖率不达标」给 `DecisionInput` 增失败类别字段——那要多一字段 + 一处填充 + 一处测试，收益不足）。段内容 SHALL 给出三类根因与各自的责任相位：

- **① 用例设计遗漏**（契约 / 文档已描述的场景、场景异常、边界没有对应用例）⇒ 回溯 `test-design`，重做测试设计；
- **② 文档落后于代码**（契约没跟上实现）⇒ 回溯 `dev-design`，修订接口定义并重走生成；
- **③ 模块间依赖与接口设计不合理**（模块里出现了与它职责不符的判定——典型形态是本该由调用方经**注入**传入的决策被写成模块内部的分支判断）⇒ 回溯 **`dev-design`** 修订依赖与接口设计（责任相位不是 implement：实现只是照着错误的设计实现了一遍）。**该分支在模块文档里没有场景说明（本不该有），测试设计因此无从派生，覆盖率才出现空洞**——MUST NOT 把它当作契约缺陷：MUST NOT 为它新增 `x-unexpressible` 一类契约标注位，也 MUST NOT 登记为「契约词汇表达不出」。

**③ 的止损 SHALL 写进同一段**：此类问题往往是存量债务，修复可能牵动本次变更范围之外的模块 ⇒ agent 动手前 SHALL 对比 `proposal.md` 的「变更范围」：改动落在范围内 ⇒ `backtrack` 到 `dev-design`；需要范围外重构 ⇒ `stop`（`reason` MUST 写清**根因**（哪个模块的哪条依赖 / 接口设计不合理）、**影响面**（需要动哪些范围外的文件 / 模块）、**建议**（是否值得单开变更））或先经 `ask_user_question` 征询用户后再决定——MUST NOT 擅自动范围外的代码。段位置 SHALL 在「失败清单」之后、「可回溯白名单」之前（先给判断依据，再给可选动作）；非 `test-execution` 相位的决策 prompt MUST NOT 含该段。

决策决议的兑现 SHALL 依赖「每个 fail 条目只触发一次决策」语义：决策会话挂账（decision_session_id）后的同一条目 MUST NOT 重复触发决策分叉（该条目已进入过决策，不再重复分叉）。唯一合法重入路径 SHALL 为决策 backtrack——写面改写最新条目 `backtrack_to` → 下一轮 `phase_next` 的回溯分支先手接管路由（走不到两道分叉判断）→ 目标相位真执行 → 新落账 fail 条目无决策标记，触发点对新条目照常生效。MUST NOT 以「放行同相位重跑」作为兑现面：删掉该幂等闸后，fail 过的相位在重做 pass 后仍会因最新 fail 条目再次分叉、相位永不执行，直烧到 `MAX_ROUNDS=20` 硬失败。

写面 `backtrack` SHALL 对 `backtrack_to` 做白名单二次校验（工具侧兜底）：越权目标 SHALL 被拒绝且不落任何越权回跳账（状态库零变更）。决策收口后 walker SHALL 仍执行 `ensure_backtrack_allowed`（自包含校验无法覆盖的运行时门：白名单随 `phase_next` 动态下发）：通过则返回动作；越权 SHALL **一次即** `Terminal::failed`（文案携 `allowed` 列表；自环文案提示零 agent 步相位不支持重做）——动作裁决 SHALL 写 decision 节点 detail（见「驳回与动作裁决经节点 detail 可见」），MUST NOT 另立 gate 节点。

#### Scenario: 白名单条目携相位特性描述与可操作产物

- **WHEN** 决策 prompt 渲染可回溯白名单
- **THEN** 完整决策 prompt 的每条白名单行形如 `- <相位 id>（<相位特性描述>）：<可操作产物段>`（描述取本期相位表 `PhaseDefinition.description`、产物取 `PhaseDefinition.artifact_manifest`，随 workflow_type 分派——requirement / test-only 同名相位描述与产物不串味），产物段逐项渲染 `` `<相对路径>`（<产物标题>） ``、多项以「、」分隔，相位零声明产物时显式渲染「无声明产物」；评估 checklist MUST NOT 出现在产物段（PhaseRecord 投影、非相位声明产物），失败相位自身条目在描述后追加「（= 重做本相位）」

#### Scenario: 白名单内自治回跳

- **WHEN** test-execution#1 fail 且决策 agent 经 `finish_step` 提交 `{action:"backtrack", to:"test-gen", reason:...}`（test-gen 在白名单内）
- **THEN** walker 经写面 `backtrack` 落回跳记录（落库），`phase_next` 随后路由至 test-gen 重做，reason 随边标签可读；重做相位首节点 incoming 边为 `backtrack`

#### Scenario: 越权决议被兜底拦截

- **WHEN** 决策 agent 输出的 backtrack_to 不在 allowed_backtrack_phases 内（或写面 `backtrack` 被直接以越权目标调用）
- **THEN** walker 侧 `ensure_backtrack_allowed` 一次即判：decision 节点终态 failed、detail 携拒绝文案与 `allowed` 列表，run `Terminal::failed`（无第二轮纠正、无独立 gate 节点）；写面 `backtrack` 的二次校验对越权目标仍显式拒绝且状态库零变更（不落任何越权回跳账）

#### Scenario: ask 不再是决策动作

- **WHEN** 决策 agent 尝试经 `finish_step` 提交 `{action:"ask", question, options}`
- **THEN** 工具校验 `Err` 当场回灌（`action` 枚举只含 `backtrack` / `stop`，文案指路调用 `ask_user_question` 工具），run 不中断、不进入停等；同一 turn 内模型改为调用 ask 工具后问答照常成立

#### Scenario: 决策 ask 往返不再消耗整轮

- **WHEN** 决策会话中模型调用 `ask_user_question` 并获用户应答
- **THEN** 该决策 turn 继续（零 `Continue` 重开、零 `decision_answer_prompt`），模型随后在同一 turn 内以 `finish_step` 提交 `backtrack` 或 `stop`；决策会话数 1

#### Scenario: verdict fail 分叉与重做自含

- **WHEN** code-review#1 落 verdict=fail（评估-only 相位，自身在白名单内）且决策 agent 经 `finish_step` 提交 `{action:"backtrack", to:"code-review", reason:...}`
- **THEN** walker 唤起决策 agent 恰一次，回溯落账后同相位以新 attempt 真执行（重做本相位由白名单自含表达，`retry` 动作不存在）；重跑再落新 fail 条目时决策分叉对新条目照常触发。带 executor 相位（如 implement）verdict fail 同式分叉，重做携带失败清单段

#### Scenario: verdict fail 分叉与 retry 兑现

- **WHEN** 审查决策协议的兑现路径（本条为历史 scenario 名的存续面）
- **THEN** 原「`retry` 决议兑现」路径已退役（`DecisionAction::Retry` 删除、未知名由 `finish_step` 校验 Err 当场回灌），兑现语义改为「每个 fail 条目只触发一次决策」幂等闸 + 决策 backtrack 重入；重做本相位经回溯到自身兑现（见「verdict fail 分叉与重做自含」与「已决条目不重复分叉」）

#### Scenario: 已决条目不重复分叉

- **WHEN** 某相位最新 fail 条目已挂决策会话（decision_session_id 在案）后 `phase_next` 再被调用
- **THEN** 该条目不触发第二次决策分叉（幂等闸生效）；决策回溯到上游后重入产生的新 fail 条目（无决策槽位）照常分叉

#### Scenario: 决策 prompt 携回溯重做窗口段

- **WHEN** 失败相位落在某开放回溯窗口内且 walker 组装决策 prompt
- **THEN** prompt 含 `## 回溯重做窗口` 段，段内按创建序逐条渲染 `<backtrack reason>` / `</backtrack>` 包裹的原因原文；段索引小于 `## 失败相位报告` 索引；`input.backtrack_window` 的 `from_phase` / `to_phase` 字面量在 prompt 正文零命中

#### Scenario: 决策 prompt 的条目数与双分支一致且零二次裁剪

- **WHEN** 决策 prompt 用例分别以 2 条与 3 条窗口的 `DecisionInput.backtrack_window` 组装（生产路径上写面已按上限裁剪，3 条为直接构造的边界用例）
- **THEN** 2 条时两条原因全部渲染（≤ 上限的全量并集，按创建序升序）；3 条时同样逐条渲染输入集合、本侧不做任何裁剪（orchestration 只消费写面集合，`MAX_BACKTRACK_WINDOWS` 的裁剪不在此处发生）
- **AND** 生产路径不变式：写面下发的集合长度恒 ≤ `MAX_BACKTRACK_WINDOWS`，故 ≥3 层时决策 prompt 实际只见创建序末位两条（创建序最早那条、即该组 `from_index` 最大者已在写面被裁）

#### Scenario: 空窗口整段省略

- **WHEN** `DecisionInput.backtrack_window` 为空集合
- **THEN** 决策 prompt 零 `## 回溯重做窗口` 字样、零空标题残留；其余段序与内容逐字不变

#### Scenario: 窗口背景由写面透传而非本地推导

- **WHEN** 审查 `build_decision_input` 的取数面
- **THEN** 字段值原样取自写面 error 响应的 `backtrack_window`；函数体内零 store 读取、零相位表遍历推导窗口

#### Scenario: 覆盖率归因段按相位注入且段序固定

- **WHEN** 分别以 `phase = "test-execution"` 与 `phase = "implement"` 组装决策 prompt
- **THEN** 前者含三类根因（① 用例设计遗漏 → test-design、② 文档落后于代码 → dev-design、③ 依赖 / 接口设计不合理 → dev-design）与 ③ 的止损（范围外 ⇒ `stop`，`reason` 含根因 / 影响面 / 建议；或先经 `ask_user_question`）；后者零该段、零残留标题。前者段索引起点 SHALL 大于「失败清单」段末、小于「可回溯白名单」段起点（先判断依据、后可选动作）；粗门控如实成立（纯测试失败也会注入，属已接受的噪声）

#### Scenario: 变更目录渲染为目录名而非 id

- **WHEN** 以 `DecisionInput.change = "archi-contract-in-change-flow"` 与同一 run 的 `change_id`（UUID 形态）组装决策 prompt
- **THEN** prompt 正文出现 `openspec/changes/archi-contract-in-change-flow/` 与「`proposal.md`」指引（其余段序与段内容逐字不变）；UUID 字面量在 prompt 正文零命中；`build_decision_input` 的填充取 `ChangeDetail.name`（源码锚：函数体内零 `change_id` 参与该字段）

### Requirement: 失败升格落账与决策信息面

失败升格落账（test-execution / mutation-test 首败及此后每次失败）SHALL 写一条 fail PhaseRecord：`report` 携完整失败明细（test-execution = `findings_detail`、mutation-test = `feedback_text`，上限 `MAX_REPORT_CHARS = 2000` 字符，超长截断留省略号），`checklist` 恰一条 `pass=false`，evidence 为诊断摘要（`diagnose_brief` 口径）+ 报告目录，executor / evaluator / decision 三会话槽位恒 `None`（本相位零会话；决策会话槽位由 `decision-log` 另行挂账）。决策有界输入 `DecisionInput` SHALL 增 `fail_report: String`（取失败条目 `report` 原文）、`change: String`（change **目录名**，填充取 `ChangeDetail.name`——MUST NOT 用 `change_id`，渲染与用途见「决策协议」），并保留 fail checklist（fail 项 + evidence）、`allowed`（白名单，项 = 相位 id + 特性描述）、`candidates`（候选相位最近一次 eval report）、`backtrack_window`（回溯重做窗口集合，透传自 error 响应；渲染与判据归「决策协议」与 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」，本条只登记它是决策输入的第五个有界面）；`eval_only` 字段 SHALL 删除（retry 退役后无消费者）。决策 prompt SHALL 增「失败相位报告」段（渲染 `fail_report`），并 SHALL 明示决策 agent 可用 `read` 工具读取报告文件（test-execution 的 `reports/test/summary.json`、突变的段级 / 归并报告）取全量明细。决策输入 MUST NOT 内联全量 findings / 存活突变体清单（有界：报告文本 ≤2000 字符 + checklist 项 + 候选 report）。

#### Scenario: 决策输入携完整失败报告

- **WHEN** test-execution 升格落账后唤起决策会话（findings 明细 1500 字符）
- **THEN** `DecisionInput.fail_report` 为该明细原文、决策 prompt 含「失败相位报告」段与读报告文件指引；`DecisionInput` 无 `eval_only` 字段

#### Scenario: 决策输入有界

- **WHEN** 失败明细超 2000 字符
- **THEN** 落账 `report` 与 `DecisionInput.fail_report` 均按 2000 字符截断（省略号留痕），决策 prompt 不含全量 findings 数组 / 存活突变体清单

#### Scenario: 报告目录可回查

- **WHEN** 决策 agent 依指引 `read` 报告树
- **THEN** evidence 中的报告目录路径可解析到 `summary.json` 与逐 suite / 段级报告（升格落账与 runner 落盘同锚，路径零改写）

#### Scenario: 决策输入窗口字段与既有面并列

- **WHEN** 升格落账后唤起决策会话且失败相位落在开放窗口内
- **THEN** `DecisionInput` 同时携 fail checklist / `fail_report` / `allowed` / `candidates` / `backtrack_window` 五面；新增字段不改变其余四面的取值与有界纪律（报告 ≤2000 字符、候选 report 不内联全量 findings）

## Module Contract

### Function: `crates/core/orchestration/src/port.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `ToolCommand::ApiGenerate { change_id }` | 新增 | 生成步的命令载荷 |
| `ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)` | 新增 | 步输出；结果结构不出线 |
| `struct ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` | 新增 | 三实例字段 + `fault`（沿用 `RunFault` 两条收敛语义） |
| `trait ArtifactGenerateRunner` | 新增 | 独立 trait（MUST NOT 并入 `ArchiCheckRunner`） |

### Function: `crates/core/orchestration/src/{steps,walker}.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `LocalToolSteps`（`generate` 字段 / `new()` 形参 / `execute()` 分派） | 改 | 装配面 +1；分派 `StepNode::ApiGenerate` |
| `run_step` + `step_api_generate` | 新增 | 照 `step_static_check` 的 FeedbackLoop 臂：fault 先于结论、失败注回同一会话、超 `ARCHI_FEEDBACK_LIMIT` 升格 |
| `build_decision_input` | 改 | 填 `DecisionInput.change = detail.name.clone()`（目录名，非 id） |

### Function: `crates/core/orchestration/src/{state,decision,prompt}.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `ChangeStepKind::ApiGenerate` + `as_str()` | 新增 | `"api_generate"`，末位追加 |
| `DecisionInput.change` | 新增 | change 目录名 |
| `decision_prompt` | 改 | 首行变更目录 + 「覆盖率不足的归因框架」段（`phase == "test-execution"` 粗门控、段序在失败清单之后 / 白名单之前）；其余段与 `decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 逐字不变；不引入 Tera |

### Component: `crates/infra/archi` + shell 装配

| 项 | 变化 | 描述 |
|---|---|---|
| `crates/infra/archi/src/runner.rs`（新 runner 实现） | 新增 | 委托 `archi::api::workspace_render` + `api_artifacts::write_artifacts`；零第二份写盘 |
| `src-tauri/src/commands/change_flow/mod.rs` | 改 | 装配 +1 行 |
