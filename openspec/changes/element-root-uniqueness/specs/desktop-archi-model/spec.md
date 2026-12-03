# desktop-archi-model Specification（delta: element-root-uniqueness）

## Purpose

写面反馈面（`archi_element` 响应的 `warnings[]`）由**五条**扩为**六条**：新增一条跨元素判据——本元素的 `path` 与另一元素归一后同根。它是「元素根唯一」在写面的反馈时刻（另外两个时刻见 `desktop-archi-api`「元素根唯一（生成前置闸）」与 `desktop-archi-drift`「三类漂移与定级只看引入方」）。

- **一条入参变化**：`upsert_warnings` 收调用方**已装载**的 `&Model`（零额外读盘、零 `drift::check`、零第二套模型），其余五条判据的条件 / `kind` / `severity` 逐字保留。
- **一处档位分叉要写清**：同一个 `kind`（`ambiguousOwner`）在报告面是 `error`、在写面是 `warn`——写面只提示不阻断是**设计选择**，不是「因为报告也 `warn`」。原注释的后者已作废。
- **一条既有陈述的校正**：`severity` SHALL 取自 `drift::report::severity(kind, has_code)`（`ArchiApiFindingKind::severity()` 方法已随 `archi-assets-phase-responsibility` 删除）；同批把两处过期词汇计数改为 `十一值` / `七值`。

## ADDED Requirements

### Requirement: 写面反馈判据（六条 warnings 与降噪不变式）


`archi::edit` SHALL 在写回成功后给出一组**已落盘、未阻断**的事实（下称 warnings），供写工具转述。这组事实 MUST NOT 引入新判据、新词汇或新档位——它只是把既有判据面的词在写面重述一次：

| # | 条件（零成本事实：写工具已持有的字段值 + `Path::exists`） | kind（既有词，取自 `as_str`） | severity | message 尾句 |
|---|---|---|---|---|
| 1 | `package` / `module` 且 `path` 空 | `ArchiDriftKind::NoPath` | warn | 纯分组容器请改 `composite` |
| 2 | 某条 `path` 不在盘 | `ArchiDriftKind::PathNotFound` | warn | 先行声明可忽略 |
| 3 | `created = true` 且派生 `<叶段>.md` 不在盘（与 `api` 无关） | `ArchiApiFindingKind::DocMissing` | warn | 新建元素待补文档：理由写 `.md`、接口写 `.schema.json`（`bootstrap` 取双草稿） |
| 4 | `api = none` 但 `<叶段>.schema.json` 已在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 删该 schema 或改 `declared` |
| 5 | `action = delete` 成功且 `<叶段>.schema.json` 仍在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 一并清理（否则无人看管） |
| 6 | 本元素的某条 `path` 与**另一元素**的某条 `path` 归一后同根（归一与分组归 `api::paths::duplicate_root` 单点） | `ArchiDriftKind::AmbiguousOwner` | warn | 两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；改模型，不要改实现 |

- **三条 `doc` 事实已删除**：旧表里「`api = none` 且 `doc` 空 ⇒ `DocMissing`」「`api = none` 且 `doc` 指不到盘 ⇒ `DocNotFound`（error）」「由 `doc` 诱发 `ApiUnexpected`」三条随 `doc` 字段惰性化与 `DocNotFound` 契约判据值删除；**写面 MUST NOT 读 `doc`**（它的任何取值都不产 warning）。
- **判据单源**：`kind` 字面量 SHALL 取自 `ArchiDriftKind::as_str` / `ArchiApiFindingKind::as_str`（MUST NOT 在写面新写字面量）；`severity` SHALL 取自 `crate::drift::report::severity(kind, element_has_code)` 单点（契约侧，并写面传 `true` 是因为写面只报按类别定档的两条），drift 侧两值（`noPath` / `pathNotFound`）恒 `warn`；路径 SHALL 经单点函数派生——文档走 `api::paths::contract_path`（派生 `<叶段>.md`）、接口走 `api::paths::schema_path`（MUST NOT 在写面拼路径，MUST NOT 再引已退役的 `doc_path`）。
- **第 6 条的事实来源：`&Model`（本变更新增）**：`upsert_warnings` SHALL 增一个 `model: &Model` 参数，取值来自调用方**已装载**的那一份（`plan_element_upsert` 早已持 `&Model`）——MUST NOT 因此在写面新增一次读盘，MUST NOT 构造元素表副本，MUST NOT 引入 `drift::check`。「跨元素」这件事只靠这份模型回答；判据本体 SHALL 复用 `api::paths::duplicate_root`（`pub(crate)`、入参泛化到「FQN + `path` 列表」，归一复用 `checked_root`）——**MUST NOT 在写面另写一份归一或前缀比较**。
- **档位分叉是设计选择（本变更改注释口径）**：同一个 `kind` 在两个面可以不同档——`ambiguousOwner` 在报告面是 `error`（P1，阻断门禁）、在写面是 `warn`（只提示）。理由是「此刻能不能改模型」：写面正是能改的那一刻，提示即够；报告面是结论面，告警会让人以为它还能被忽略。**MUST NOT 把写面档位读成报告档位的投影**（旧注释「drift 侧两值恒落报告的 `warnings` 桶 ⇒ 写面恒 `warn`」已作废）。
- **零 drift 调用**：warnings 的推导 MUST NOT 调 `drift::check`（含 scan），MUST NOT 读 parser 之外的第二套模型（第 6 条消费的是**调用方已装载的** `&Model`，不是第二份读盘）；事实面只有三类：已持有的字段值、`Path::exists`、该模型内其他元素的 `path`。
- **降噪不变式**：`action = upsert` 时，warnings 的 kind 集合 SHALL ⊆ 由 `changed` 诱发的 kind 集合（`created = true` 视为全字段变化）——`noPath` / `pathNotFound` / `ambiguousOwner` 只由 `path`（或 `kind`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由 `created` 诱发（派生 md 的存在性与字段值无关）；**只改 `summary` / `gate` / `metadata` / `doc` ⇒ warnings 恒空**（⇒ 既有冲突不会被一次无关写回重新报出来）。`action = delete` 时仅允许第 5 条（由动作本身解释，不要求 `changed` 在场）。第 6 条的诱发面 MUST NOT 另立开关：它与其他两条路径类判据同族，共用 `path_induced`。
- **不改判据面**：这六条 MUST NOT 进入 `ArchiDriftReport`（不进 `errors` / `warnings` / `apiFindings`、不影响 `status` / `passed`），MUST NOT 让 `ArchiApiFindingKind` / `ArchiDriftKind` 扩张（词汇组仍是十一值 / 七值）。报告里的 `ambiguousOwner` 是**另一个产物**：同一 `kind` 由判定面独立产出，两侧互不引用（第 1~6 条里 `noPath` / `pathNotFound` / `docMissing` / `apiUnexpected` 早已是这个模式）。

#### Scenario: 六条逐条可绿

- **WHEN** 分别构造 ① `package` 空 `path` ② `path` 指向不存在目录 ③ `created = true` 且派生 md 不在盘 ④ `api = none` 但 schema 在盘 ⑤ 删除元素后 schema 仍在盘 ⑥ 本元素 `path` 与另一元素归一后同根（`./src/aa/` 与 `src/aa`）
- **THEN** 六种情形各产一条对应 kind 的 warning，severity 依次为 `warn` / `warn` / `warn` / `warn` / `warn` / `warn`；`kind` 字面量与 `ArchiDriftKind` / `ArchiApiFindingKind` 的 `as_str` 逐字相等；`DocNotFound` 零出现

#### Scenario: 第 6 条的正反例

- **WHEN** ① 把 `A` 的 `path` 写成与 `B` 同根（`B` 已声明该根）② 写一个 `path` 与他人均不相同的元素 ③ 把 `A` 的两条 `path` 写成归一后同一条（同元素内部重复）④ 只改 `A` 的 `summary`
- **THEN** ① 产一条 `ambiguousOwner`（`warn`，`message` 点名两侧 FQN 与归一 `path`）；② 与 ③ 皆零条（③ 不产歧义，归属索引按 FQN 去重）；④ 零条（非 `path` 改动不诱发）

#### Scenario: 写面 warn 与报告 error 的分叉

- **WHEN** 同一模型（含一处重复根）分别取 `archi_element` 响应的 `warnings[]` 与 `archi_drift` 报告的 `errors[]`
- **THEN** 前者含一条 `ambiguousOwner` / `severity = "warn"`，后者含一条 `ambiguousOwner`（`status = errors`、`passed = false`）——两侧独立产出、互不引用；写面不因报告升档而改变档位，报告不因写面提示而软化

#### Scenario: doc 零诱发

- **WHEN** 对同一元素只改 `doc`（写值 / 清键 / 指向不存在文件三种）
- **THEN** 三次 upsert 的 `warnings` 均为 `[]`（`doc` 零判据读者）；`changed = ["doc"]`

#### Scenario: 降噪不变式可断言

- **WHEN** 对同一元素分别只改 `summary`、只改 `gate`、只改 `metadata`，再改 `path`
- **THEN** 前三次 warnings 均为空（既有冲突不被无关写回重新报出）；第四次含 `path` 诱发的条目；任意一次 upsert 的 warnings kind 集合都不超出 `changed` 诱发集合（`created` 情形除外）

#### Scenario: 判据面零变化

- **WHEN** 对同一模型分别取写工具响应的 warnings 与 `archi_drift` 报告
- **THEN** 报告的 `status` / `passed` / `apiFindings` / `warnings` 不因写面 warnings 变化；`ArchiApiFindingKind::ALL` 为**十一值**、`ArchiDriftKind::ALL` 为**七值**（两者皆零变化）；源码中 `edit/` 目录零 `drift::check` 引用

## REMOVED Requirements

### Requirement: 写面反馈判据（五条 warnings 与降噪不变式）

**Reason**: 五条判据的事实面全是**单元素**事实（`path` 是否为空、是否在盘、派生资产是否在盘），跨元素的模型自相矛盾在写面读不到——两个元素声明同一条 `path` 时写工具一声不响，只能等下一次生成面静默零产出或门禁报告间接反推。本变更加第 6 条（跨元素根冲突）并把「入参怎么拿」写成契约（`&Model`，零额外读盘）。同批两处校正：`severity` 的取数点由 `ArchiApiFindingKind::severity()`（方法已删）改为 `drift::report::severity(kind, has_code)`；两处过期词汇计数由「十值 / 五值」改为「十一值 / 七值」。以 ADDED「写面反馈判据（六条 warnings 与降噪不变式）」整段取代，三通道语义、「零 drift 调用」、降噪不变式与「不改判据面」四条纪律逐字保留。

**Migration**: `crates/core/archi/src/edit/warnings.rs` 的 `upsert_warnings` 签名增 `model: &Model`（调用点 `edit/mod.rs` 一处真调用 + 测试面 38 处引用机械补齐：`warnings_test.rs` 36 [35 个调用点 + 1 处单一定义断言] + `mod_test.rs` 2 [1 个调用点 + 1 处 `fn` 类型断言]）；条件表由 5 行扩为 6 行（新增 `ArchiDriftKind::AmbiguousOwner` / `warn` / 由 `path` 诱发）；写工具响应的 `warnings` 三字段形状、`changed` / `reordered` / `hash` 与「恒在场」语义零改动；`ArchiApiFindingKind` 与 `ArchiDriftKind` 的词汇长度与 `as_str` 词面零变化。

## Module Contract

### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/warnings.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `upsert_warnings` | 签名 +1 参 | `(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>`；`model` 由调用方已装载的那一份传入（零额外读盘、零第二套模型） |
| 第 6 条判据 | 新增 | 本元素任一条 `path` 与另一元素的任一条 `path` 归一后同根 ⇒ 一条 `EditWarning { kind: AmbiguousOwner.as_str(), severity: "warn", message: 点名两侧 FQN 与归一 path + 处置出口 }`；归入既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）；判据体复用 `api::paths::duplicate_root`（MUST NOT 另写归一 / 前缀比较） |
| 本地 `drift_severity()` 助手 | 注释换面 | 仍返回 `warn`，但理由改为「写面只提示不阻断是设计选择」（旧注释「drift 侧两值恒落报告的 `warnings` 桶」在 `ambiguousOwner` 升档后成假话） |
| 文档头 | 换面 | 「五条 upsert 判据」→「六条」；条件表加一行，其余五条的条件 / `kind` / `severity` 逐字不变 |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `plan_element_upsert` 的 `upsert_warnings` 调用 | 实参 +1 | 传 `model`（该函数开头已 `let graph = load_model(root)?; let model = graph.model();`，零新读盘）；`WriteOutcome` 字段面零改动 |

### API: 写工具响应面（零形状变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_element` 响应的 `warnings[]` | 语义扩一条 | 可出现第六种 `kind`（`ambiguousOwner`）；三字段形状、`severity` 取值面（仍 `warn`）与「恒在场（空数组 = 无异常）」逐字不变；工具面 MUST NOT 裁剪或重定档（见 `desktop-archi-agent`） |
| `archi_relation` 响应的 `warnings` | 零改动 | 恒空数组（本变更不给关系面加判据） |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `.../archi/src/edit/{mod,warnings}.rs` 之外的 `edit/**` | 零改动 | 文本层 `apply_element_spec` / 关系写回 / 规范化与 `reordered` 逐字不变 |
| `.../archi/src/api/paths.rs` 的对外面 | 零 public 增量 | `duplicate_root` / `RootConflict` 是 `pub(crate)`，写面消费它不构成公共 API（先例 `is_rust_keyword`） |
| `packages/desktop/src/types/generated/**` | 零改动 | 零 DTO 字段增删 ⇒ 不需要 `bindings:export` |
