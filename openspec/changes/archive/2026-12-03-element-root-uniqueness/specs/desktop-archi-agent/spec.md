# desktop-archi-agent Specification（delta: element-root-uniqueness）

## Purpose

工具面承接「元素根唯一」的两个反馈时刻：`archi_element` 的 `warnings[]` 多一种 `kind`（写面提示）、`archi_generate` 的 `is_error` 多一支成因（生成前置闸）。两处都**零参数面变化**、零新词汇、零新工具。

- **写面**：`warnings[]` 的判据集由五种扩为六种（新增 `ambiguousOwner`，仍 `warn`）；工具执行体只负责序列化，MUST NOT 裁剪或重定档。写面 `warn` 与报告面 `error` 的分叉在此显式登记，免得下一读者以为是缺陷。
- **生成面**：`archi_generate` 的 `workspace_render` 单点新增一支 `Err`（元素根重复）——工具仍按既有「坏模型即 `is_error`、零写盘」的口径呈现，文案由 `ApiError` 透传。形状（`written` / `unchanged` / `conflicts`）、档位、写作范围、描述面五句**逐字保留**。
- **不变面**：`archi_api` 的三动作与响应形状、`archi_drift` / `archi_module` / `archi_search` / `archi_scaffold` 的读数、工具面注入矩阵、知识骨架文本、`mount.rs` 的三处描述——全部零改动。

## MODIFIED Requirements

### Requirement: archi_generate 生成物工具（渲染 → 保护 → 写盘端口）

SDK 引擎 SHALL 提供专用工具 `archi_generate`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**按当前模型的契约渲染并写入三类生成物**：

```jsonc
{ "name": "archi_generate", "parameters": {} }   // 无参数：root 取 per-turn 上下文的会话 cwd
```

- **执行链三步，任一步失败即零写盘**：① `archi::workspace_render(root)`（既有单点，纯读、零写盘、零 spawn）——它的 `Err` 面 SHALL 含三支：读盘失败 / 模型结构性错 / **元素根重复**（新增，见 `desktop-archi-api`「元素根唯一（生成前置闸）」），三支一律走本工具的 `is_error` 且零写盘，文案由 `ApiError::message()` 透传（MUST NOT 在执行体内另拼一份「根重复」判据）；② 对**每一份**目标文件过**同一** `ProtectRules`（规则序与首命中即拒归 `desktop-write-protection`）；③ 全部通过后调端口 `ArchiContext.writer` 的 `write(root, files)`，实现委托 `archi_runtime::api_artifacts::write_artifacts`（唯一写盘单点）。MUST NOT 在执行体内重实现渲染、比对或写盘，MUST NOT 出现第二份 `fs::write` 生成物。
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

- **WHEN** 分别在端口未装配的上下文调用 `archi_generate`、在模型被写坏后调用、在模型含一处重复元素根时调用
- **THEN** 三者均 `is_error`：前者文案点名装配缺失；中者诊断带 `file:line`；后者文案含「元素根重复（共 N 处）」与两侧 FQN。三例均零写盘（响应不带 `written` 键——**不是空数组**）、进程不 panic、run 不中断

#### Scenario: 描述面五句与写作范围

- **WHEN** 审查 `mount.rs` 中 `archi_generate` 的定义与描述
- **THEN** `parameters` 无属性（空对象）；描述含用法与三字段、零产出正常、孤儿常态、覆盖风险与 `git status`、冲突处置共五条语义；描述内零本仓命令名（`api:export` 一类零命中）、零「`.schema.json` 是生成物」表述

### Requirement: 写工具的响应体与错误面契约

两个写工具的输出 SHALL 走**三通道**（`Err` 阻塞零落盘 / `warnings` 已落盘有未阻断事实 / `changed` 幂等凭据），MUST NOT 增设 `hints` 一类第二通道（拆开后模型可能只看 message 不看 hint）：

```jsonc
{ "warnings": [ … ],                                   // 恒在场；空数组 = 无异常
  "action": "upsert", "element": "Backend.Core.Billing",
  "file": ".dev-team/architecture/graph/model/02-backend-core.toml",
  "hash": "sha256:9c2e…",                              // 写后新值 = 下一次 expect
  "created": true, "changed": ["kind", "summary"],
  "relations": { "created": 1, "updated": 0, "deleted": 1, "unchanged": 2 },
  "counts": { "elements": 10, "relations": 10 },       // 本文件（重解析结果）
  "model":  { "elements": 56, "relations": 129 },      // 全模型（前值 ± 增量）
  "reordered": { "moved": 3, "blocks": ["Desktop.Views.Changes.Flow",   // 搬迁块（cap 8）
                 "Desktop.Views.Changes.Renderers", "Desktop.Views.Changes.Agent"] } }
```

- **`warnings` 恒在场**：`archi_element` 的判据与降噪不变式归 `desktop-archi-model`「写面反馈判据（六条 warnings 与降噪不变式）」；本工具只负责把它序列化进响应（`kind` / `severity` / `message` 三字段，`kind` 与 `severity` MUST NOT 在此另作裁剪或重定档）。**判据集本变更由五种扩为六种**（新增 `ambiguousOwner`），工具面因此 MUST NOT 硬编码 kind 白名单。**档位分叉显式在此登记**：同一个 `ambiguousOwner` 在写面是 `warn`（只提示）、在 `archi_drift` 报告面是 `error`（阻断门禁）——这是「此刻能不能改模型」的设计选择，不是本工具的缺陷；工具 MUST NOT 为对齐报告而把写面档位改成 `error`。`archi_relation` 的 `warnings` SHALL 恒为空数组。**写入序规范化 MUST NOT 新增 warning 条目**（它不是判据）。
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` 的子集。**`changed` 空而盘上字节变化是正当形态**（首次把含历史错位的文件规范化），判据取 `changed` 空 **且** `reordered.moved = 0`。
- **`reordered` 恒在场（上一轮新增，逐字保留）**：`{ moved, blocks }`——`moved` 为本次搬迁的**块数真值**（永不截断），`blocks` 为各块首元素 FQN（元素面）/ `from` FQN（关系面），按文件序、**cap 8 项**（超出即截断，MUST NOT 附「…等 N 项」文本）；零值时也写 `{"moved":0,"blocks":[]}`（MUST NOT 省略字段）。语义与 cap 归 `desktop-archi-model`「模型写回原语族」的产出形状条，本工具 MUST NOT 在执行体内另算。
- **`archi_relation` 的响应是薄形**：`{ warnings（恒空数组）, action, from, to, file, hash, created, changed, reordered }`——**键面恰九项**；MUST NOT 携带 `relations` 四计数与 `counts` / `model`（一次写只动一条边，计数另经 `archi_drift` 取，不为一行数据付全量重解析）。`reordered` 照带（规范化已在 `apply_*` 内完成，零额外解析）。
- **`relations` 四计数**：`created + updated + deleted + unchanged` SHALL 恒等于入参 `relations` 数组长度（可直接断言的守恒式）；未给 `relations` 时四项皆 `0`（字段不省略）。
- **`counts` / `model`**：`counts` SHALL 等于写后该文件的重解析计数（与表头括号数字同源），`model` SHALL 等于全模型计数（前值 ± 本次增量），两者 MUST NOT 独立于重解析结果另算。
- **`hash`**：SHALL 与 `drift::file_hash` 同一函数产出、同一 `sha256:` 前缀——与 `expect` 可互喂（连续两次写同一文件零额外读）。首次规范化会让 `hash` 随搬迁变化，这是正当结果（`reordered` 已解释变化来源）。
- **响应不含元素 / 关系全文**（要看现状用 `archi_module`）；不含协议正文。
- **成功响应永不触达截断**：`warnings` ≤ 7 条 × ≤200 B + `reordered.blocks` ≤ 8 × ≤256 B + 其余计数与短串 ⇒ 结构上界 ≈ 4 KB ≪ `MAX_RESULT_BYTES`（50 000）。故**不设键序断言**——`serde_json` 未开 `preserve_order`，把 `warnings` 写在对象首位不是机制，防御性排布亦不构成契约；真正需要体量纪律的是 `Err`（见下）。

**错误面分层**（判据一律来自既有单点，MUST NOT 另立词汇）：

| 层 | 场景 | 承载 |
|---|---|---|
| E1 入参 | `action` / `element` / `relations[].to` 缺失或空、四处封闭值域、**八行上限** | 执行体显式检查（`ok_or_else` 形态），文案点名参数与合法值 |
| E2 前置读数 | 模型已有结构诊断 | `dto::graph_diagnostics_error` 的**全量形**（MUST NOT 为写工具另写第二份诊断渲染） |
| E3 语义 | 祖先缺失 / 端点不存在 / 删除有引用 / `kind × path` 冲突 / 批量四条 / 跨文件内联边 | `EditError`（`EditErrorKind` + 事实段） |
| E4 落点 | `file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席 | `EditError` |
| E5 删除 | 元素 / 关系（含内联 `delete`）不存在 | `EditError`（附候选或现有出边） |
| E6 自证 | 渲染后仍有诊断 / 回读不等 | `EditError` + **零落盘** + 「这是工具缺陷」语义 |
| E7 并发 | `expect` 与当前文件哈希不等 | `EditError`（expect / 当前双值 + 两条出路） |

- **四条硬纪律**：① 第一行自足（`Err` 含 `重试：` / `下一步：` / `改用 <工具名>` 之一，或含可复制 JSON 参数片段）；② 字面与词表同源（`gate` 不写「档位」、诊断词不译中文）；③ 不猜（给候选不代选）；④ 一次报全（MUST NOT 首错短路）。**序违例不在任何一层**——规范化没有 `Err` 臂，E1–E7 七层与 `EditErrorKind` 的 23 值面逐字不变。
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` ≤32 × ≤128 / `summary`·`desc` ≤512 / `entry`·`doc` ≤1024 / `file` ≤256）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。

#### Scenario: 三通道可辨

- **WHEN** 分别以「写坏模型」「只改 `summary` 的合法 upsert」「与现状同值的 upsert」「指向不存在关系的内联 `delete`」调用 `archi_element`
- **THEN** 依次为：`Err` 携诊断清单（零落盘）/ `warnings = []` 且 `changed = ["summary"]` / 幂等（`changed = []` ∧ `reordered.moved = 0`、盘上字节零变化）/ `Err` 列出同 `from` 的现有出边（零落盘）

#### Scenario: 降噪不变式在工具面成立

- **WHEN** 对 `api = declared` 且契约 md 缺失的元素分别调「只改 `gate`」与「改 `path`」两次 upsert
- **THEN** 前者 `warnings = []`；后者 `warnings` 含 `path` 诱发的条目；两次的 `warnings[].kind` 恒为既有两词汇集的 `as_str` 之一（`ArchiDriftKind` / `ArchiApiFindingKind`），severity 与判据面单点同值；规范化搬迁块不产任何 warning

#### Scenario: 写面提示与报告档位分叉

- **WHEN** 对某元素 upsert 一条与另一元素同根的 `path`，随后取同一模型的 `archi_drift` 报告
- **THEN** 工具响应 `warnings` 含一条 `kind = "ambiguousOwner"` / `severity = "warn"`，响应其余键（`hash` / `changed` / `counts` / `model` / `reordered`）照常在位；报告 `errors[]` 含一条同 `kind` 条目且 `passed = false`——两处同 `kind` 不同档，工具面 MUST NOT 因报告升档而改写 `severity`

#### Scenario: 四计数守恒与幂等

- **WHEN** 一次 upsert 传入三条 `relations`（一条新建、一条改 `desc`、一条 `delete`），再一次以完全相同的参数重放
- **THEN** 首次 `relations = { created: 1, updated: 1, deleted: 1, unchanged: 0 }`（四者之和 = 3）且 `changed` 非空；重放时该边已不存在或值已相同 ⇒ 逐项按实计（`unchanged` 吸收），四者之和仍 = 3，`changed = []`，盘上字节零变化

#### Scenario: 成功响应体量与计数可对拍

- **WHEN** 取任一成功响应并序列化，随后对该文件重解析、对全模型取 `archi_drift`
- **THEN** 响应长度 < `MAX_RESULT_BYTES`；`counts` 与文件重解析计数及表头括号数字三者相等；`model` 与 `archi_drift` 报告的 `model.elements` / `model.relations` 逐值相等

#### Scenario: Err 第一行自足且值域点名

- **WHEN** 以非法 `action` 与过期 `expect` 分别调用
- **THEN** 前者文案点名合法值（`upsert` / `delete`）与参数名；后者给 expect / 当前双值并含两条出路之一（`重试：` 或「省略 expect 直接覆盖」）；两例均零落盘

#### Scenario: 搬迁块在两写工具同形

- **WHEN** 新建一个父元素已有后续兄弟的元素；随后对一条 `from` 已有组的 `(from, to)` 调 `archi_relation { action: "upsert" }`；再各重放一次
- **THEN** 元素面响应 `reordered.moved ≥ 1` 且 `blocks` 含该新元素 FQN；关系面响应 `reordered.moved = 1`、`blocks = [<from>]`（新条目落组尾）；两次重放均 `moved = 0` 且盘上字节零变化；`archi_relation` 响应的键面恰九项（含 `reordered`，仍无 `counts` / `model` / `relations`）

## Module Contract

### Function: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_generate` 的执行体 | 零改动（`Err` 面扩一支） | 仍 `archi::workspace_render(&self.root).map_err(\|error\| error.message())?` 三段串接；元素根重复由该单点返回 `ApiError::Element`，本层只透传文案，MUST NOT 另判一次 |
| `archi_element` 的执行体 | 零改动 | `warnings` 的三字段序列化原样；`kind` / `severity` 不在工具面裁剪或重定档（第六种 `kind` 自动流出） |
| `archi_api(action = "check")` | 零改动（`Err` 面扩一支） | 经 `api::artifact_check` → `workspace_render`，同一模型下同样 `is_error`；三动作与参数面逐字不变 |

### API: 工具面（参数面与描述面零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `mount.rs` 的 `archi_generate` / `archi_api` 描述 | 零改动 | 描述面五句 / 四句逐字保留——「坏模型 → `is_error`」一支的**文案**由 `ApiError` 承载，描述不逐列错误成因（否则每加一支判据就要改描述） |
| `mount.rs` 的其余工具描述与工具名常量 | 零改动 | 五只读 + 三写的档位、成员校验、参数 schema 逐字不变 |
| `crates/infra/agent/src/archi-knowledge.md` | 零改动 | 骨架字节零变化；与 `FixScope` 的可指对应由本 crate 的 `archi_knowledge_test.rs` 断言守护（映射表单源在 `desktop-archi-drift`「处置层派生单点」；见 proposal AC-7） |
| `crates/infra/agent/src/compose.rs` 的注入矩阵 | 零改动 | `(phase, role)` 矩阵与工具集合逐字不变（本变更零新工具、零撤工具） |

### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../infra/agent/src/sdk/archi_tool_test.rs` | 语料（新增） | 重复根模型下 `archi_generate` 与 `archi_api(check)` 均 `is_error`、零写盘、`written` 键缺席（不是空数组）；`archi_element` 的 `warnings` 含 `ambiguousOwner` / `warn` 且其余键照常 |
| `.../infra/agent/src/archi_knowledge_test.rs` | 语料（新增） | 骨架字段清单与 `FixScope` 的可指对应（七族逐对 + `Schema` / `Doc` 在「三资产分工」段可指认 + `desc` / `summary` / `metadata` 反向零对应）；骨架**字节零变化** |
| `.../infra/agent/src/sdk/mount_test.rs` | 零改动 | 三处描述断言、参数面、单源与单行散文断言逐字保留 |
