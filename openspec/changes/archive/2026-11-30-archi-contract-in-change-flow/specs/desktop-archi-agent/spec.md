# desktop-archi-agent（delta）

> 基线：`openspec/specs/desktop-archi-agent/spec.md`。**本变更**：MODIFIED ×2（矩阵 `code-review/evaluator` 行补 `archi_api`；`archi_generate` 的零产出成因清单随双消费面改准）。归档时 ADDED 原样并入基线、MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

## MODIFIED Requirements

### Requirement: archi_generate 生成物工具（渲染 → 保护 → 写盘端口）

SDK 引擎 SHALL 提供专用工具 `archi_generate`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**按当前模型的契约渲染并写入三类生成物**：

```jsonc
{ "name": "archi_generate", "parameters": {} }   // 无参数：root 取 per-turn 上下文的会话 cwd
```

- **执行链三步，任一步失败即零写盘**：① `archi::workspace_render(root)`（既有单点，纯读、零写盘、零 spawn）；② 对**每一份**目标文件过**同一** `ProtectRules`（规则序与首命中即拒归 `desktop-write-protection`）；③ 全部通过后调端口 `ArchiContext.writer` 的 `write(root, files)`，实现委托 `archi_runtime::api_artifacts::write_artifacts`（唯一写盘单点）。MUST NOT 在执行体内重实现渲染、比对或写盘，MUST NOT 出现第二份 `fs::write` 生成物。
- **响应三字段**：`{ written: string[], unchanged: string[], conflicts: [{ path, reason }] }`（repo 相对 POSIX 串）。`conflicts` 非空 ⇒ `written` 与 `unchanged` 皆空（整批拒绝、零写盘），工具仍返回 `Ok`（冲突要 agent 转告用户处置，不是 run 的错误）。该形状 SHALL 在**工具响应层**拼装：`ArchiApiWriteOutcome` 与 IPC DTO 逐字不变，MUST NOT 为它新增 DTO 字段或枚举。
- **幂等**：字节相同的目标计入 `unchanged` 且不重写（`mtime` 不动）；生成器**从不删除**文件（孤儿生成物只由检查命令报告）。
- **零产出是正常**：`render_all` 对「`path` 为空 / 无 `<叶段>.schema.json` / 接口面留白（无 op 无类型无透传）/ **入口未解析**（目录型根未声明 `entry` 且四个约定候选全不落盘） / 入口形态非法」的元素一律跳过 ⇒ 新模块在起草期零产出常见，MUST NOT 以 `Err` 表达。**「入口文件不在盘」本身不再构成零产出成因**：元素声明了 `entry` 即由生成面信任并从声明派生落点（契约先行的新模块因此有产出，见 `desktop-archi-api`「生成物落点与入口查找」的双消费面）。
- **档位与归属**：`ToolTier::Write`（`default` 档拒绝，`acceptEdits` / `bypassPermissions` 放行，与 `write` / `edit` 同档）、`ToolExec::Archi`、无路径参数（`tools::input_path` 对其恒 `None`，沙箱改写面原样返回）。写入保护对它**有射程**（执行体内逐份判定），MUST NOT 因「无 `path` 入参」判在射程之外。
- **写作范围封闭**：本工具只写三类生成物（架构域 `INDEX.toml`、入口同级 `.i.rs` / `.i.ts`），MUST NOT 写模型 TOML、MUST NOT 写接口定义或契约文档（后者归 `write` / `edit` 与写闸）。
- **上下文缺席**：端口未装配（生产不可达）或 per-turn 上下文缺席 SHALL 以 `is_error` 回灌，MUST NOT panic、MUST NOT 静默成功。
- **描述面（`mount.rs`）SHALL 含五句，且 MUST NOT 省略任意一句**：

  ① **用法与响应**：按当前模型的契约渲染并写入三类生成物，幂等（字节相同即不重写、不动 `mtime`），返回 `written` / `unchanged` / `conflicts`；
  ② **零产出**：入口未解析（目录型根未声明 `entry` 且候选全不落盘）/ 接口面留白 / 未写接口定义的元素不产生生成物——零产出是正常，不是失败（已声明 `entry` 而文件尚未落盘的新模块**会**产出，不在此列）；
  ③ **孤儿**：生成器从不删除孤儿生成物，`orphaned` 非空属常态，MUST NOT 为了清空它去手改生成物；
  ④ **覆盖风险**：生成会覆盖同名 `<入口主干>.i.*`——调用前先 `git status` 确认工作树干净，以便意外可 `git restore` 回滚；
  ⑤ **冲突处置**：`conflicts` 非空即被写保护拒绝、整批零写盘；把冲突报告给用户，MUST NOT 换工具重试。

  描述 MUST NOT 内建本仓专用命令名（生成命令归属各仓文档面）、MUST NOT 把 `.schema.json` 说成生成物。

#### Scenario: 生成成功且第二次幂等

- **WHEN** 在 `(dev-design, executor)` 会话中连续两次调用 `archi_generate`
- **THEN** 第一次的 `written` 与盘上实际变化一一对应、第二次 `written` 为空且全部目标进 `unchanged`；两次调用期间未变化的生成物 `mtime` 不变；响应的三个键恒在场

#### Scenario: 零产出三成因不被当作失败

- **WHEN** 对「模型有元素但没写 `.schema.json`」「schema 在盘但 `properties` 与 `$defs` 皆空」「schema 有 op 但入口未解析（目录型根、未声明 `entry`、四个约定候选全不落盘）」三类元素调用 `archi_generate`
- **THEN** 三次均返回 `written = []` 与 `unchanged = []`、`is_error` 为假；磁盘零变化；坏模型（结构错）才走 `is_error`
- **AND** 对照第四例：schema 有 op、元素**显式声明了 `entry` 而该文件尚未落盘** ⇒ 产出该入口同级的 `.i.*`（`written` 非空）——此形态不属零产出（见 `desktop-archi-api` 的双消费面）

#### Scenario: 冲突整批零写盘

- **WHEN** 应生成集里任一份目标命中用户 `write_protection.files` 规则（其余不命中）时调用
- **THEN** `conflicts` 恰含该份及其 `reason`，`written` 与 `unchanged` 皆为空数组，**命中之前的其它目标也不写**（磁盘字节零变化）；工具返回 `Ok` 而非 `Err`

#### Scenario: 端口缺席与坏模型各自可辨

- **WHEN** 分别在端口未装配的上下文调用 `archi_generate`、在模型被写坏后调用
- **THEN** 前者 `is_error`（文案点名装配缺失）、后者 `is_error` 且诊断带 `file:line`；两例均零写盘、进程不 panic、run 不中断

#### Scenario: 描述面五句与写作范围

- **WHEN** 审查 `mount.rs` 中 `archi_generate` 的定义与描述
- **THEN** `parameters` 无属性（空对象）；描述含用法与三字段、零产出正常、孤儿常态、覆盖风险与 `git status`、冲突处置共五条语义；描述内零本仓命令名（`api:export` 一类零命中）、零「`.schema.json` 是生成物」表述

### Requirement: archi 工具面注入与 (phase, role) 矩阵

archi 专用工具的**下发面** SHALL 由 `agent-runtime` 组合根以**工具名字清单**表达（`SessionInjections.tools: Option<Vec<String>>`；`None` = 七内建全量），MUST NOT 依赖已退役的枚举式 toolset 概念。清单内每个名字 SHALL 经 `mount::lookup` 成员校验（未知名显式 `Err` 携名与来源，不静默滤过）；自由字符串工具名 MUST NOT 进执行面。

会话装配（`crates/infra/agent/src/compose.rs`）SHALL 按 `(source, phase, role)` 决定下发面：

| phase | role | `archi_module` | `archi_search` | `archi_api` | `archi_drift` | `archi_scaffold` | `archi_element` | `archi_relation` | `archi_generate` |
|---|---|---|---|---|---|---|---|---|---|
| `proposal` | executor | ✅ | ✅ | **✅** | ❌ | ✅ | ✅ | ✅ | **✅** |
| `dev-design` | executor | ✅ | ✅ | **✅** | ✅ | ✅ | ✅ | ✅ | **✅** |
| `dev-design` | evaluator | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `test-design` | executor | **✅** | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| `implement` | executor | ✅ | ❌ | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ |
| `code-review` | evaluator | ✅ | ❌ | **✅** | ❌ | ❌ | ❌ | ❌ | ❌ |
| `acceptance` | evaluator | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| 其余相位（initialize / test-gen / test-execution / code-analyze / archive 的 SpecSync 等） | 任意 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

- **`archi_api` 的两格扩面（本变更）**：`(proposal, executor)` / `(dev-design, executor)` 由 ❌ 改 ✅。理由：接口定义成了手写真相，`bootstrap` 双草稿与 `link` 的 `$ref` 计算价值恰在起草相位；不补则 `archi_scaffold` 描述里「接口草稿用 `archi_api` 的 `bootstrap`」指向一个未下发的工具。`archi_api` 是**只读**档，扩面不扩写权（两**模型**写工具的矩阵集与 `model_write_lock` 的同集纪律逐字不变）。
- **`archi_generate` 的两格 + 臂（本变更新增）**：只给两处**契约起草相位**（`proposal/executor`、`dev-design/executor`）与 archi 来源臂。理由：生成物的渲染输入只有 schema，代码变化不影响生成物，**且 `dev-design` 相位的 `ApiGenerate` 确定性步在 evaluator 之前机械生成一轮**（该步之后契约不再变化）⇒ `implement` 期生成物恒新鲜，不给即正确；而通用工作区没有「本仓生成命令」，起草相位与架构页会话是唯一可行落点。`implement/executor` MUST NOT 下发（它仍持 `archi_api`，据 `remedy` 的第三态指向架构页会话）。
- **`test-design/executor` 加 `archi_module`（本变更新增）**：契约在 `dev-design` 定死之后，「对着接口协议设计测试」需要 `assets.interface` 的 `ops` / `types` 键名，而 `archi_search` 只给发现面。该格 SHALL 恰为 `[archi_search, archi_module]`，MUST NOT 追加其它 archi 工具。
- **矩阵单源**：`(phase, role)` → archi 工具名清单的映射 SHALL 只在 `archi_matrix` 一处（未命中即零 archi 工具），MUST NOT 在别处再写一份同名映射。`dev-design` 的 executor / evaluator **分两行**（`drift` 与两写工具只给写模型的执行侧），MUST NOT 合并成一行后按 role 分支。
- **写权不变量收窄（本变更改写）**：矩阵下发**模型写工具**（`archi_element` / `archi_relation`）的 `(phase, role)` 集合 SHALL 与 `compose::model_write_lock` 判定为 `None`（不挂会话锁）的集合**逐格相等**——MUST NOT 出现「矩阵给了工具但写权锁着」或「锁开了却没有写工具」的错配（两条方向都设断言）。**`archi_generate` 不在该对拍集**：它是写工具但不写模型（只写三类生成物），相位锁对它零射程，MUST NOT 为凑对拍而把它下发给 `implement` 或从起草相位撤掉。
- **`archi_drift` 只给两处直接产出漂移的相位**：`dev-design/executor`（写元素与边）与 `implement/executor`（改代码 ⇒ 未声明依赖）。`code-review` / `acceptance` MUST NOT 下发（越界判断仍只读模型面；「时机差」作为将来放宽的理由需独立裁决，MUST NOT 由本期实现顺手放开）。
- **`archi_scaffold` 只给两处写权相位**（`proposal/executor`、`dev-design/executor`）与 archi 来源臂——模型写权之外的下发等于许诺一个不会被允许落地的模板。
- **`archi_api` 只给四处并集**（`proposal/executor`、`dev-design/executor`、`implement/executor`、**`code-review/evaluator`**）与 archi 来源臂：其余相位 MUST NOT 下发（生成物新鲜度由门禁与契约面板承担）。`code-review/evaluator` 那一格的用途是契约一致性判据（C11）：`check` 的响应已含 `findings.items`（十判据）+ `artifacts` + 矩阵感知的 `remedy`，evaluator 只读不生成；`archi_api` 是只读档，扩面不扩写权。
- **archi 来源臂**：`source = "archi"` 的会话 SHALL 装配为七内建全量（含 `write` / `edit` / `bash`）+ **八个** archi 工具名（`archi_module` / `archi_search` / `archi_api` / `archi_drift` / `archi_scaffold` / `archi_element` / `archi_relation` / `archi_generate`）+ `preamble = Some(<架构会话知识文本>)`（知识内容见「架构会话的系统知识注入」）+ `before_done = Some(ArchiPreclose)`（收口前自检装配档位，见「收口前引擎自检（架构判据读数）」）。该臂 SHALL 以 `source` 短路命中，MUST NOT 进入 `source_ref` 相位解析——`source_ref` 为 null（一 workspace 一份历史）与该定式无关，且其取任意值（含畸形四段）MUST NOT 改变该臂的下发面，MUST NOT 因解析失败退化为零 archi 工具。该臂是「full 模式页内会话清理过期生成物」的**唯一通路**（画布仍零生成入口，见 `desktop-archi-canvas`）。
- `phase` / `role` SHALL 取自既有 provenance `source_ref` 定式 `{change_id}/{phase}/{role}/{attempt}`（不新增契约字段）；解析 SHALL 取尾三段的定式（`attempt` → `role` → `phase`），段数 < 4 或末段非数字即 `None`。
- 解析不出该定式（畸形 / 短段 / 未知 phase）SHALL **fail-closed**：零 archi 工具（MUST NOT 退化为"给全部工具"）。
- 相位矩阵 SHALL 只对 `source = "change"` 生效（archi 来源臂不查矩阵、恒八工具全开）。
- `source = "explore"` 臂的 **archi 面 SHALL 恒为空**（零 archi 工具，逐字沿用）；该臂的**完整**名字清单（六工具收窄 + `create_explore_note` + 只读 DB 工具 `db_tables` / `db_query` 两件）单源见 `desktop-agent-execution`「会话级工具面注入与 explore 笔记工具」与 `desktop-agent-db-tools`，本能力 MUST NOT 另写一份；其余**非 change、非 config** 来源（debug 等）SHALL 恒「七内建全量 + 零 archi 工具 + `ask = Generic`」的显式构造（`source = "config"` 臂的名字清单与位取值单源见 `desktop-config-agent` 与 `desktop-agent-execution`「会话级工具面注入与 explore 笔记工具」；该臂零 archi 工具、`preamble` 为配置协议知识而非架构会话知识，本能力 MUST NOT 另写一份；MUST NOT 以默认构造兜底——默认值的 `ask = None` 即静默禁用）。
- **change 臂的知识段（本变更）**：`source = "change"` 会话在 `model_write_lock(provenance) == None`（即两个写权相位）时 SHALL 注入**同一份**架构会话知识（`archi_knowledge::knowledge()`，单来源）；其余相位（含 `implement/executor` —— 它有 archi 只读工具但不能写模型，也**没有** `archi_generate`）SHALL 保持 `preamble = None`。判据 MUST NOT 另立一份矩阵命中判定（写权与知识同源）。知识拼装失败 SHALL 降级为 `None`，MUST NOT 影响工具面与 run。
- 矩阵只决定**下发面**，不决定 prompt 文本（prompt 侧见 `desktop-phase-prompts`）；`preamble` 位只由装配层按来源决定（生产者 = archi 臂 / change 写权相位 / config 臂），前端 / 自由字符串 MUST NOT 直接供给。

#### Scenario: 逐相位矩阵命中（含 generate 与 test-design 两格）

- **WHEN** 分别以 8 行矩阵的 `(phase, role)` 发起会话并审查该轮 definitions
- **THEN** 每行 definitions 中 archi 工具恰为矩阵勾选者（proposal 为 `module` / `search` / `api` / `scaffold` / `element` / `relation` / `generate`；dev-design 执行为 `module` / `search` / `api` / `drift` / `scaffold` / `element` / `relation` / `generate`、评估为 `module` / `search`；test-design 为 `search` / `module`；implement 为 `module` / `api` / `drift`（**零 `generate`**）；code-review 为 `module` / `api`、acceptance 只 `module`），`RunStarted.tools` 与实际下发面逐名一致

#### Scenario: 写工具与写权锁同集（收窄到模型写工具）

- **WHEN** 遍历全部 `(phase, role)` 组合，对每个组合分别取矩阵结果与 `model_write_lock` 的返回值
- **THEN** 「矩阵含 `archi_element`」⟺「`model_write_lock` 返回 `None`」，两个方向逐格相等（archi 来源臂同判）；对拍集合恰为 `{archi_element, archi_relation}`——`archi_generate` 在「矩阵含它」而「挂锁」的格（`implement/executor`）为假、在「不挂锁」的格（两起草相位、archi 臂）为真，且它 MUST NOT 参与该对拍；任一格不成立即测试红

#### Scenario: 知识段与写权同源

- **WHEN** 分别以 `(proposal, executor)` / `(dev-design, executor)` / `(implement, executor)` / `(code-review, evaluator)` 发起 change 会话并审查 `preamble` 位
- **THEN** 前两者 `preamble` 为架构会话知识（与 archi 臂逐字相同）；后两者 `preamble` 为 `None`；四者的工具面仍按矩阵下发（`implement` 有 `api` / `drift` 但零 `generate`）

#### Scenario: 知识降级不影响工具面

- **WHEN** 知识拼装失败（派生异常）后以 `(dev-design, executor)` 发起会话
- **THEN** `preamble = None`，会话照常发起、矩阵命中的工具面与 `before_done` 位不变

#### Scenario: 矩阵外零 archi 工具

- **WHEN** 以 `(test-gen, executor)` / `(test-execution, executor)` / `(archive, spec_sync)` / `(code-analyze, executor)` 发起会话
- **THEN** definitions 与 `RunStarted.tools` 均不含任何 archi 工具；该轮调用 archi 工具（含 `archi_generate`）按成员校验拒绝

#### Scenario: 畸形 source_ref fail-closed

- **WHEN** `source = "change"` 而 `source_ref` 缺失 / 段数不足 / phase 段不可识别
- **THEN** 装配结果为零 archi 工具（回落七内建全量）、`preamble = None`（写权判据亦不成立），MUST NOT 抛出装配错误、MUST NOT 给全量 archi 工具

#### Scenario: archi 来源全工具面加知识

- **WHEN** 以 `source = "archi"`（`source_ref = null`）发起会话并审查该轮请求组装
- **THEN** `tools` 位为七内建全量（含 `write`）另加**八个** archi 工具名、`preamble` 为架构会话知识文本、`before_done` 为 `Some(ArchiPreclose)`；definitions 含八个 archi 定义且 `RunStarted.tools` 逐名一致

#### Scenario: archi 臂不因 source_ref 变形漂移

- **WHEN** 分别以 `source_ref = null`、`source_ref = "some-id"`、`source_ref = "a/b/c/1"` 发起 `source = "archi"` 会话
- **THEN** 三者装配结果完全相同（同一 archi 臂：八工具全开 + 七内建全量 + 知识 preamble）；MUST NOT 因 `source_ref` 形态触发相位解析或 fail-closed

#### Scenario: explore 与 debug 来源零 archi 工具

- **WHEN** 分别以 `source="explore"` 与 `source="debug"` 发起会话
- **THEN** explore 为 read / grep / glob / ls / edit / bash + `create_explore_note` + `db_tables` / `db_query`（只读 DB 工具两件，清单单源见 desktop-agent-db-tools），debug 为七内建（含 `write`）；两者均无 archi 工具、`preamble` 均为 `None`

## Module Contract

### Function: `crates/infra/agent/src/compose.rs`（矩阵单源）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_matrix("code-review", "evaluator")` | 改 | 由 `[archi_module]` 改为 `[archi_module, archi_api]`（C11 取 `check` 的 findings / artifact / `remedy` 读数）；只读档，不参与「模型写工具 ⟺ `model_write_lock` 为 None」对拍 |
| 其余七行 | 零改动 | 逐格与基线相同；`implement/executor` 仍零 `archi_generate`、两起草相位仍全开 |
| archi 来源臂 | 零改动 | 仍为七内建全量 + 八个 archi 工具 |

### Component: `archi_generate` 工具面

| 项 | 变化 | 描述 |
|---|---|---|
| `mount.rs` 的工具定义 / 描述五句 / 响应三字段 / 档位 | 零改动 | 工具面逐字不变；本变更只改「谁在什么时候调它」（dev-design 的确定性步）与「哪些形态算零产出」 |
| 零产出成因清单 | 改述 | 「入口文件不在盘」不再是成因（声明即信任）；成因只剩 `path` 为空 / 未写 schema / 接口面留白 / 入口未解析（目录型根无 `entry` 且候选全不落盘）/ 形态非法 |
