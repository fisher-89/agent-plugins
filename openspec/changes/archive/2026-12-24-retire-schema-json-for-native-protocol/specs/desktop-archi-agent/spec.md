## MODIFIED Requirements

### Requirement: archi_check 只读工具的判定契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_check`（语义为**判定**，只给「问题 + 位置 + 原因」）：

```jsonc
{ "name": "archi_check",
  "parameters": {
    "elements": "可选。只查这些元素相关的问题（≤100）",
    "files":    "可选。只查这些路径相关的问题（≤200）" } }
```

- **恒全仓判定 + 范围圈定（逐字沿用）**：本工具 SHALL 以 `change = None` 调判定；判定恒为**全仓单模式**——参数面 MUST NOT 含 `mode`、MUST NOT 含 `root`。不传 `elements` / `files` = 全仓权威判定；传了 = 判定后过滤（过滤判据为「条目的 `element` / `from` / `to` / `target` 任一命中范围即保留」）；`passed` / `status` SHALL 始终按全量判定。
- **响应形状（本变更新增 `artifacts` 换面）**：

  ```jsonc
  { "passed": false, "status": "warnings",
    "errors": [],            // 漂移 error 档（P1 / P3）
    "apiErrors": [],         // 契约判据 error 档（apiUnfulfilled / protocolForeignDep / protocolUndeclaredDep / apiRelationMismatch 等），恒全量
    "warnings": [],          // 漂移 warn 档（预算内为 items；超预算为 [{ kind, count, message, hint }]）
    "apiWarnings": [],       // 契约判据 warn 档（apiUndeclared / docMissing / apiMissing / apiEntryMissing / protocolUnlinked 等；同上形态）
    "modelWarnings": [],     // pathNotFound / noPath / apiWithoutPath（恒全量）
    "structuralErrors": [],  // 模型结构错（ArchiDiagnostic：message + file + line + column）
    "suppressed": [],        // 被压制的问题：kind / element? / from? / to? / reason
    "truncated": false,
    "artifacts": { "unformatted": [], "orphaned": [] } }
  ```

- **`artifacts` 两槽（本变更换面）**：`unformatted`（`format_source(原文) != 原文`——头注释块未刷 / 过旧）与 `orphaned`（盘上 `.i.*` 不在 TOML 收录集，**不删只报**）两列 repo 相对串，取自与 IPC `archi_api_check` 同一份实现（MUST NOT 第二份比对）；**旧 `mismatched` / `missing` 两槽离场**——「缺协议文件」归 `apiMissing` 判据（`apiWarnings` 槽），不是 artifacts 差异。
- **条目形状与 `suppressed` 留痕（逐字沿用）**：`errors` / `warnings` / `apiErrors` / `apiWarnings` / `modelWarnings` 每项含 `kind` + 主体 + `message` + `occurrences[]`；`suppressed` 五键（`kind` / `element` / `from` / `to` / `reason`）与锚点两形态不变。
- **档位分槽 + 预算策略（逐字沿用）**：`error` 档恒全量、永不被裁剪；`warn` 档在 `CHECK_BUDGET_BYTES = 24 * 1024` 预算内全量、超预算时按 `kind` 聚合为 `[{ kind, count, message, hint }]`（聚合条目仍带 `message`）；`truncated` 标记与分槽计数留痕不变；`tier` 不落线。
- **投影单点**：响应 SHALL 由 `sdk/archi_drift_view` 的单一 `check_problems` 投影产出；工具执行体 MUST NOT 另拼一份 JSON；`artifacts` 取自 `archi::api::format::artifact_check`（与 IPC 同源）。
- **错误面**：模型结构错 / 看护配置非法 / 扫描硬失败 SHALL 以 `is_error` 回灌（透传 `CheckError::message`）；**`CheckError::Syntax` 的承接对象换协议文件语法错**（旧 schema JSON 不再是输入）；MUST NOT 返回部分结果、MUST NOT panic。
- **零跨调用缓存**、**只读档位**（`ToolTier::Read`）逐字沿用。
- **描述面读数口径**：工具描述 SHALL 与判定面同向——① 只给「问题 + 位置 + 原因」；② `error` 档（`errors` / `apiErrors`）能阻断归档，`warn` 档不阻断但应逐条修；③ 超大时用 `elements` / `files` 缩小范围；④ 「谁的代码 / 谁的模块」归 `archi_resolve`。描述 MUST NOT 再出现 `scope` / `summary` / `entries` 三档措辞；`artifacts` 的描述句 MUST 只提 `unformatted` / `orphaned` 两列（旧 `mismatched` / `missing` 零命中）；措辞改「协议 ↔ 代码对账」口径。

#### Scenario: 无参调用逐条给原因（预算内）

- **WHEN** 在本仓以无参调用 `archi_check`
- **THEN** 响应内零 `counts` / `model` / `modelHash` / `durationMs` 键；`suppressed` 每条含 `kind` 与 `reason`；预算内 `errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` 每项均含 `kind` 与 `message`、`truncated = false`；超预算时两个 warn 槽按 `kind` 聚合（**每条聚合项仍含 `message`**）

#### Scenario: artifacts 两槽与 IPC 同源

- **WHEN** 同一根上分别调 `archi_check` 与 IPC `archi_api_check`
- **THEN** 两者的 `unformatted` / `orphaned` 两列逐条相等；`archi_check` 响应内零 `mismatched` / `missing` / `remedy` 键；缺协议文件的那份元素只出现在 `apiWarnings` 的 `apiMissing` 条目里（不在 `artifacts`）

#### Scenario: error 档与软性继承分槽

- **WHEN** 报告含 1 条 `apiUnfulfilled`（error）、1 条 `protocolUndeclaredDep`（error）与 23 条 `protocolUnlinked`（warn）
- **THEN** 前两者进 `apiErrors`（恒全量、逐条）、后者进 `apiWarnings`（预算内逐条 / 超预算按 kind 聚合）；`passed = false`、`status = errors` 只由 error 档决定

#### Scenario: 词汇外参数与坏模型

- **WHEN** 分别以 `scope = "summary"`（已退役的旧参数）与在模型被写坏后调用
- **THEN** 前者 `is_error` 并点名合法参数 `elements` / `files`；后者 `is_error` 且诊断带 `file:line`，run 不中断、进程不 panic

#### Scenario: 描述面零分档措辞与 artifacts 两列

- **WHEN** 读取 `mount.rs` 的 `archi_check` 描述与 `mount_test.rs` 的断言
- **THEN** 描述含「问题 + 位置 + 原因」「`error` 档阻断 / `warn` 档不阻断」「用 `elements` / `files` 缩小范围」三组语义；`artifacts` 句只提 `unformatted` / `orphaned`；旧 `mismatched` / `missing` / `scope` 三档措辞零命中

### Requirement: archi_contract 契约产物工具（起草 → 渲染 → 保护 → 写盘）

**(本变更为「协议格式化工具」：动作封闭为一值 `format`——`bootstrap` 与 `generate` 退役；执行链 = 收录集 × 规则管道 → 保护 → 写盘。)**

SDK 引擎 SHALL 提供专用工具 `archi_contract`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**把协议头注释块（R0 规则）刷到 TOML 收录集内、在盘的协议文件**：

```jsonc
{ "name": "archi_contract",
  "parameters": {
    "action": "必填。封闭一值：format" } }
```

- **动作封闭**：`action` SHALL 只接受 `format` 一值；`bootstrap` / `generate` 是已退役动作，词汇外值以 `is_error` 回灌并点名合法值 `format`（MUST NOT 静默退化）；`element` 参数**不存在**（`format` 恒全仓，root 取 per-turn 上下文的会话 cwd）；携带 `element` 同样 `is_error` 点名该参数不存在。
- **`format` = 渲染 → 保护 → 写盘（三步，任一步失败即零写盘）**：① `archi::api::format::plans(root)`（TOML 收录集 `protocol_addresses(root)` × 规则管道 `format_source`——现在只 R0 头注释块；纯读盘、零写盘、零 spawn）——`Err` 面（读盘失败 / 模型结构性错 / 地址非法）走本工具的 `is_error` 且零写盘，文案由 `ApiError::message()` 透传；② 对**每一份**目标文件过**同一** `ProtectRules`（规则序与首命中即拒归 `desktop-write-protection`）；③ 全部通过后调端口 `ArchiContext.writer` 的 `write(root, files)`，实现委托 `archi_runtime::api_artifacts::write_artifacts`（唯一写盘单点）。MUST NOT 在执行体内重实现规则管道、比对或写盘；MUST NOT 出现第二份 `fs::write`。
- **缺盘不造**：收录集里协议地址在盘缺失 ⇒ 不创建（该元素由 `apiMissing` 判据报）；盘上不在收录集的 `.i.*` ⇒ 不改写、不删除（`orphaned` 由检查命令报告）。
- **响应三字段（形状沿用）**：`{ written: string[], unchanged: string[], conflicts: [{ path, reason }] }`（repo 相对 POSIX 串）；`conflicts` 非空 ⇒ `written` 与 `unchanged` 皆空（整批拒绝、零写盘），工具仍返回 `Ok`（冲突要 agent 转告用户处置，不是 run 的错误）；形状在**工具响应层**拼装（`ArchiApiWriteOutcome` 与 IPC DTO 逐字不变）。
- **幂等**：字节相同的目标计入 `unchanged` 且不重写（`mtime` 不动）。
- **零产出是正常**：没有可刷文件（收录集空 / 全部已一致）⇒ `written = []`、`unchanged` 全量或空、`is_error` 为假；MUST NOT 以 `Err` 表达。
- **档位与归属**：仍属 `ToolTier::Write`（`default` 档拒绝，`acceptEdits` / `bypassPermissions` 放行，与 `write` / `edit` 同档）、`ToolExec::Archi`、无路径参数（`tools::input_path` 恒 `None`）；写入保护对有目标文件时的每份目标有射程（执行体内逐份判定）。
- **写作范围封闭**：只写协议文件的**头注释块**（R0），MUST NOT 写模型 TOML、MUST NOT 写模块文档、MUST NOT 写别的文件。
- **上下文缺席**：端口未装配或 per-turn 上下文缺席 SHALL 以 `is_error` 回灌，MUST NOT panic、MUST NOT 静默成功。
- **描述面（`mount.rs`）SHALL 含五句，且 MUST NOT 省略任意一句**：

  ① **用途**：`format` 按当前模型把协议头注释块（规则 R0）刷到在盘协议文件，幂等（字节相同即不重写、不动 `mtime`），返回 `written` / `unchanged` / `conflicts`；
  ② **缺盘不造**：协议地址缺文件的元素不产生文件（由 `apiMissing` 判据报）——不造文件是正常形态；
  ③ **孤儿**：盘上不在收录集的 `.i.*` 不改写、不删除，`orphaned` 非空属常态，MUST NOT 为清空它手改协议；
  ④ **覆盖风险**：`format` 会改协议文件的头注释块——调用前先 `git status` 确认工作树干净，以便意外可 `git restore` 回滚；
  ⑤ **冲突处置**：`conflicts` 非空即被写保护拒绝、整批零写盘；把冲突报告给用户，MUST NOT 换工具重试。

  描述 MUST NOT 出现 `bootstrap` / `generate` 两退役动作、MUST NOT 把 `.schema.json` 说成接口或生成物、MUST NOT 出现 `remedy` 一类处置政策位、MUST NOT 教 agent 手写头注释块。

#### Scenario: 幂等刷头注释块

- **WHEN** 在 `(dev-design, executor)` 会话中连续两次调用 `archi_contract(action = "format")`
- **THEN** 第一次的 `written` 与盘上实际被改的头注释块一一对应、第二次 `written` 为空且全部目标进 `unchanged`；两次调用期间未变化文件 `mtime` 不变；响应的三个键恒在场

#### Scenario: 缺盘不造与孤儿不动

- **WHEN** 模型某元素协议地址缺文件、另一元素协议在盘、盘上另有一份不在收录集的 `old.i.rs`，调用 `format`
- **THEN** 缺文件者不被创建（`written` 不含它）；在盘者被替换或 prepend 头注释块（`written` 含它）；`old.i.rs` 字节零变化（`written` / `unchanged` 皆不含它）

#### Scenario: 冲突整批零写盘

- **WHEN** 应刷集里任一份目标命中用户 `write_protection.files` 规则（其余不命中）时调用
- **THEN** `conflicts` 恰含该份及其 `reason`，`written` 与 `unchanged` 皆为空数组，**命中之前的其它目标也不写**（磁盘字节零变化）；工具返回 `Ok` 而非 `Err`

#### Scenario: 退役动作与参数面

- **WHEN** 分别以 `action = "bootstrap"`、`action = "generate"`、`action = "format"` + `element = "App.Auth"` 调用
- **THEN** 三者均 `is_error`：前两者点名合法值只有 `format`（`bootstrap` / `generate` 已退役）；后者点名 `element` 参数不存在；三例零写盘

#### Scenario: 端口缺席与坏模型各自可辨

- **WHEN** 分别在端口未装配的上下文调用、在模型被写坏后调用、在模型含一处重复协议地址时调用
- **THEN** 三者均 `is_error`：前者文案点名装配缺失；中者诊断带 `file:line`；后者文案含 `duplicatePath` 与两侧 FQN。三例均零写盘（响应不带 `written` 键——**不是空数组**）、进程不 panic、run 不中断

#### Scenario: 描述面五句与退役动作零命中

- **WHEN** 审查 `mount.rs` 中 `archi_contract` 的定义与描述
- **THEN** 描述含用途 / 缺盘不造 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置共五条语义；`bootstrap` / `generate` / `remedy` / `.schema.json` 零命中；`parameters` 只有 `action`（封闭一值），`required = ["action"]`，无 `element`

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**（**协议换面**：三资产分工的资产②从 schema.json 换成原生协议文件；`x-` 面五项枚举退役）：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；**协议文件**（`<入口主干>.i.rs` / `.i.ts`，**手写真相**，地址由 TOML `api` 三态给出：省略 = 由 `entry` 派生 / `"none"` = 尚未定义 / 路径 = 显式地址）答「跨过这条边时接触面长什么样」；`<叶段>.md`（`<archi_models_dir>/<分层目录…>/`）答「跨 api 的模块知识」（理由）。**协议写法是语言原生**：Rust `pub trait Ops`（RPITIT `-> impl Future<Output = T> + Send`）+ `impl Ops for ()` 见证 + `#[path = "<入口主干>.i.rs"] pub mod api_gen;`；TS `export declare function/const/class`（成员 `public`、constructor 不写 `public`）+ `Promise<T>`（不可 `declare async`）+ `satisfies typeof apiGen.<名>` 见证 + `import type * as apiGen`。**红线**：协议 `use`/`import` 只指向别的元素的协议文件（+ std / 外部类型库）；名字必须在 relation `apis ∪ types`；协议 MUST NOT `use` 实现文件（见证的 `super::…` 是路径引用）。**`<叶段>.schema.json` 已退役**（`x-function` / `x-class` / `$ref` / `$defs` 等 schema 词汇零命中）；文档以跨 api 视角写业务功能与注意事项、不按单个接口叙事；**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、不写协议语法、协议不写理由（模块级）、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读。
- **模块文档要点（C）**：五类内容（定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景：条件 → 反应）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进协议的文档注释（Rust `///` / 参数用行内 `//`）；文档写业务功能与注意事项、跨 api 语义 / 默认值 / 迁移条件，不写协议语法（`trait Ops` / `export declare` 写法 / 写闸 / 头注释块 / 对账）。
- **拓扑 / 登记两层**：逐字沿用（拓扑 = 人的决策；登记簿 = 代码与磁盘事实：`path` / `entry` / 关系名 `apis` / `types`，**`api` 三态是登记字段**；关系方向 = `from` 依赖 `to`；判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑；元素身份是 FQN、目录只是布局；`summary` 一句话定位、`desc` 关系原因）。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（协议声明）→ 最后理由（模块文档）；三者 MUST NOT 倒置。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状 / 协议写法的唯一持有者是协议文件（文档也不写协议语法）；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **协议不写理由（模块级）**——文档注释写单个声明的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；**schema 词汇（`x-` 面五项 / `$ref` / `$defs`）已退役，零命中**；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）；**两格例外**（`archi_trace` / `archi_contract`）只在登记与接触面的写权会话下发（`archi_contract` 的动作只有 `format`）；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)`；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；协议格式化 → `archi_contract`。**读法**：协议看声明即定义、不必整读；文档正文必须整读（MUST NOT 用 grep / offset 拼凑）；**可用性**：工具面以本会话实际下发为准；**手改出口（永久内容）**：工具表达不了的才手改 TOML（物理边界 = 批量整理 / 同层手排序），改完必须 `archi_detail` 自查；**协议头注释块由 `archi_contract(format)` 维护、MUST NOT 手改**（该句限定在已下发该工具的会话）。自检纪律：改完 `archi_check` 非空即逐条修；`config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（元素级写 `element`、成对写 `from` + `to`，`reason` 必填）。**协议文件是手写真相，无生成物**；架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 取哪一态、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**协议留白（无对外约定）就写 `api = "none"`（零判据）；`api` 省略则由 `entry` 派生地址**；**协议地址可派生而 i 文件不在盘 = `apiMissing`（warn），两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写协议文件，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `kind` 的值域 SHALL 由工具面承载（参数 `description`）；`api` 三态语义以散文句进骨架（省略 / `"none"` / 路径），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）；`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属工具面纪律句。
- **`path` / `entry` 的语义句 MUST 在骨架内**（逐字沿用）；`api` 三态语义句 MUST 在骨架内。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项枚举**已退役**（不再逐名列出）；协议的三条约定的名字（`Ops` / `impl Ops for ()` / `#[path] mod api_gen`）是**协议词汇**，SHALL 在骨架内逐名列出；判据档位与检查点知识 MUST NOT 进骨架。
- **体量锚（本变更重测）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`）；两处精确 `assert_eq!` 与三处门限文案同批更新。**本变更净变来源**：删 schema / `x-` 面五项 / reexport 形态语法教学，增协议写法（`trait Ops` / `export declare` / 见证 / 接线 / 红线三句）⇒ 体量按新实测同批重冻；超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一。
- **尽力增强、不炸 run**、**单条 System**：逐字沿用。

#### Scenario: 七段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含七段语义：三资产分工（含「文档是产品面」与原生协议三约定）、模块文档要点、拓扑 / 登记两层、设计顺序、三条不可越界、工具面（全相位读四件 + 两格例外 + 写两件 + 探索顺序 + 读法 + 可用性 + 手改出口 + 自检纪律）、留给判断 + 兼容（`api` 三态与留白 ≠ 缺失）；MUST NOT 出现语法教学段

#### Scenario: schema 词汇零残留且协议约定逐名在场

- **WHEN** 对骨架做机械检查
- **THEN** `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` / `$ref` / `$defs` / `.schema.json` / `bootstrap` / `generate` 全零命中；`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen` 逐名在场；零示例 TOML 围栏、零 `[element.` 前缀、零字段值域行、零结构诊断词

#### Scenario: 三条不可越界逐条在场（协议版）

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；「文档不列接口」句含「导出名 / 签名 / 类型形状」；协议句含「模块级」与「失败条件」；TOML 句含「`path` / 边 / 导出」；「`api = "none"`」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两写工具的 `parameters`
- **THEN** 骨架零值域行；`kind` 三值语义在枚举描述内逐值在场；`api` 的三态语义在 `archi_element.api` 的 `description` 内逐值在场（`ApiStatus::ALL` 已退役，描述为散文字面）；`entry` / `doc` 仍不入值域词表

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进，MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_check` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_detail` 带 `file:line`」「协议头注释块由 `archi_contract(format)` 维护、MUST NOT 手改（**仅已下发该工具的会话**）」「协议看声明即定义、文档正文必须整读」「工具面以本会话实际下发为准」五条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 `<叶段>.md` 一条方位）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述；零四原则 / 零「元素有代码 ⇒ error」/ 零相位表；工具名 `archi_check` 只作为工具名出现；字节门限按重测值同批冻结

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件与两件写工具逐名在场；`archi_trace` / `archi_contract` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；`archi_contract` 处只提 `format`（`bootstrap` / `generate` 零命中）；`archi_scaffold` / `archi_api` 零命中

#### Scenario: 知识文本三值与无索引

- **WHEN** 取架构会话知识文本并检查封闭词汇与遗留概念
- **THEN** 含 `kind` 三值语义与 `api` 三态语义（省略 / `"none"` / 路径）；`domain` / `INDEX.toml` / `archi_scaffold` / `archi_api` / `ApiStatus` 零命中；结构诊断全量词表不出现

### Requirement: 收口前引擎自检（架构判据读数）

archi 会话（装配层在 `SessionInjections.before_done` 置位 `ArchiPreclose` 档位）在**自然收敛**收口前 SHALL 由引擎执行一次架构判据自检，结果作为一条 `SystemNotice` 落转录并写引擎日志——不回灌模型、不催轮次、不发新请求：

- **唯一挂点 / 装配判据 / 触发两条件 / 事件序 / fail-open 三面 / 知识文本随动 / 零缓存**：逐字沿用（T1 本轮写过架构域：`write` / `edit` 的 sandboxed path、`bash` 经 `protect::written_paths` 命中 `<archi_dir>/graph/**` 或 `<archi_dir>/models/**`；**协议文件落在源目录 ⇒ T1 不命中它；协议改动由 T2 `assets_hash` 变化（若含协议地址）与轮末 `archi_check` 覆盖**——见风险）。
- **执行面**：判据 SHALL 为 `archi::drift::check(CheckInput { root, mode: Full, changed: &[], change: None, cancel })`（与命令面同源，零第二套判定）；**`artifacts` 两槽 SHALL 取 `archi::api::format::artifact_check(root)`**（纯读零写盘、与 IPC `archi_api_check` 同源）——`unformatted` / `orphaned` 两列，旧 `mismatched` / `missing` 不再存在；该调用失败与 `drift::check` 失败同走 skipped 臂（MUST NOT `.ok()` 吞成空两列）；`spawn_blocking` 执行；`CancelFlag::never()`。
- **载荷（换面）**：`SystemNotice{subtype: "archi_preclose", payload}`，载荷 = **`check_problems` 投影**（与 `archi_check` 工具共用同一投影单点，含 `truncated` 预算标记）+ `changedAssets: bool`；`counts` / `modelHash` / `durationMs` MUST NOT 进载荷；整份 `Report` MUST NOT 入转录。
- **判据读数与 `artifacts` 的关系**：`unformatted` 非空 ⇒ 载荷带提示「跑 `archi_api_format` / `archi_contract(format)`」（不阻断、不改 `passed`）；缺协议文件的元素在 `apiWarnings` 的 `apiMissing` 条目里，不在 `artifacts`。

#### Scenario: 写模型的会话收口带读数

- **WHEN** archi 页面会话中用 `write` 改 `<archi_dir>/graph/model/*.toml`，随后模型给出无工具调用的收口终答
- **THEN** 事件流在该轮 `TurnDone` **之前**含一条 `SystemNotice{subtype:"archi_preclose"}`，载荷含 `status` / `passed` / `errors` / `warnings` / `apiWarnings` / `modelWarnings` / `suppressed` / `artifacts`（`unformatted` / `orphaned` 两槽）/ `changedAssets: true`；请求数与本变更前相同；对话历史无新增消息

#### Scenario: 纯问答零 notice

- **WHEN** archi 页面会话整轮零写盘、资产哈希前后相等，模型自然收敛
- **THEN** 事件流零 `archi_preclose` notice，引擎日志含一行 skip 记录；`TurnDone` 与既有语义逐字一致

#### Scenario: 判据失败不改收敛

- **WHEN** 收口时架构域看护配置非法（`CheckError::Config`）、输入资产语法错（`CheckError::Syntax` — 协议文件语法）或模型结构坏（`CheckError::Scan`）
- **THEN** 流出 `SystemNotice{subtype:"archi_preclose_skipped"}`（载荷含成因），`TurnDone{subtype:"success", is_error:false}` 照常；run 不中断、模型未被催问

#### Scenario: 非 archi 会话零射程

- **WHEN** 以 `source = "change"` 与 `source = "debug"` 发起会话并自然收敛
- **THEN** 两者零 `archi_preclose` / `archi_preclose_skipped` notice

### Requirement: archi 写工具面（元素 upsert / delete 与关系 upsert / delete）

SDK 引擎 SHALL 提供两个专用**写**工具：`archi_element`（元素 upsert / delete，可内联出边）与 `archi_relation`（单条关系 upsert / delete）。执行体 SHALL 在 `sdk/archi_tool.rs` 的 `ArchiContext`（第六、七臂），与只读工具共用同一 per-turn 上下文与同一 `cap_result` 上限单点：

```jsonc
{ "name": "archi_element",
  "action":   "必填，封闭二值：upsert / delete",
  "element":  "必填，元素完整 FQN",
  "kind":     "enum ← ElementKind::ALL；新建必填，已存在时省略（给了即 ElementAlreadyExists）",
  "api":      "string（三态）：省略 = 由 entry 派生协议默认地址；\"none\" = 显式标记尚未定义 i 文件；repo 相对源文件路径 = 显式协议地址（须落在 path 内）；null = 清键",
  "path":     "string[]（不传 = 不动；空数组 = 清键）",
  "entry":    "string | null（null = 清键）", "doc": "string | null",
  "summary":  "string | null", "metadata": "object<string,string>（空对象 = 清键）",
  "relations": "[{ to（必填）, desc?, apis?, types?, action? }]（缺省 action = upsert，另一值 delete）",
  "expect":   "sha256:<hex>（可选：目标文件当前内容哈希；省略 = 不校验）",
  "file":     "模型声明目录一级 *.toml（新建落点覆盖；既有元素只允许同值）",
  "create":   "bool（新建文件需显式许可；缺省 false；模型声明目录缺席且 create = true 时自动建出）",
  "cascade":  "bool（仅 action = delete；缺省 false）" }
```

- **`api` 由枚举换三态字符串**：`ApiStatus::ALL` 退休；参数 `description` SHALL 以散文列出三态（省略 / `"none"` / 路径）与形态约束（repo 相对 + 源扩展名 + 须在 `path` 内），MUST NOT 再引 `declared`；值域派生（`action` / `kind` / `relations[].action`）不变、`api` 不再进派生词表（开放三态由散文承载）。
- **写面反馈（warnings）随动**：六条 warnings 的 `apiUnexpected` 判「`api = "none"` 而协议 i 文件在盘」、`duplicatePath` 增「重复的协议地址」、`docMissing` 尾句换协议 / `format`（详见 `desktop-archi-model`「写面反馈判据」）。
- **其余逐字沿用**：三态字段语义（省略 = 不动 / null = 清键 / 有值 = 设值）、乐观锁 `expect`、`cascade` 同文件约束、写后归一与 `reordered`、`archi_relation` 的单条边语义与 `apis` / `types` 只写名字、坏文本零落盘、`Err` 面文案。

#### Scenario: api 三态经写工具落盘

- **WHEN** 依次经 `archi_element(upsert)` 写 `api = "none"`、`api = "./packages/desktop/x.i.rs"`、`api = null`（清键）
- **THEN** 三次写回后模型分别为 `api = "none"` / 该路径 / 省略（`null` 投影）；写 `api = "declared"` ⇒ 写面 `Err`（`invalidValue` 并列三态），盘上字节零变化；`api` 的 `description` 中 `declared` 零命中

#### Scenario: 写面 warnings 随三态

- **WHEN** 经 `archi_element` 把某元素 `api` 设为 `"none"` 而其派生协议地址上 `x.i.rs` 在盘；另一次把两元素 `api` 写同值
- **THEN** 前者的 warnings 含一条 `apiUnexpected`（warn）；后者含一条 `duplicatePath`（warn，message 含「重复的协议地址」并点名双方 FQN）；两次其余 warnings 语义不变

#### Scenario: 参数面与值域派生

- **WHEN** 审查 `mount.rs` 的 `archi_element` 参数面与 `mount_test.rs` 断言
- **THEN** `api` 参数描述列出三态与形态约束（`"none"` / 路径 / 省略）；`ElementKind::ALL` / 两处二值词表派生不变；`ApiStatus` 在源码与测试内零命中

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/agent/src/sdk/tools.rs` | 写闸执行体 | `validate_interface` 射程换文件名 `<主干>.i.rs` / `<主干>.i.ts`（`scan::is_generated_file_name`），判据换语法 + `api::naming::verify_protocol`（单文件、零模型）；回执「协议已校验」；`write` / `edit` 其余语义不变 |
| `crates/infra/agent/src/sdk/mount.rs` | 工具描述面 | `archi_contract` 描述换五句（`format` 一值、缺盘不造、孤儿常态、覆盖风险、冲突处置）；`archi_check` 的 `artifacts` 句换 `unformatted` / `orphaned`；`archi_element.api` 描述换三态；`archi_contract` 的 `parameters` 去掉 `element`、`action` 封闭一值 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | 执行体 | `archi_contract` 只有 `format` 分支（`api::format::plans` → `ProtectRules` → `ArchiContext.writer`）；`archi_check` 读 `artifacts` 两槽；`api` 参数解析三态字符串 |
| `crates/infra/agent/src/sdk/archi_drift_view.rs` | 投影单点 | `check_problems` 的 `artifacts` 两槽（`unformatted` / `orphaned`）；`apiErrors` / `apiWarnings` 分槽随 12 值词表 |
| `crates/infra/agent/src/sdk/preclose.rs` | 收口自检 | `artifact_check` 换 `format::artifact_check`（两槽）；载荷随 `check_problems` |
| `crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge.rs` + `archi_knowledge_test.rs` | 知识文本与体量锚 | 删 schema / `x-` 五项 / reexport 语法教学；增协议写法（`trait Ops` / RPITIT / 见证 / 接线 / `export declare` / `satisfies` / 红线三句）；三资产分工、`api` 三态、工具面 `format`；体量四数（两处精确 `assert_eq!` + 两门限）按重测同批重冻；派生词表去 `ApiStatus::ALL` |
| `crates/infra/agent/src/sdk/archi_drift_view_test.rs` / `mount_test.rs` / `archi_tool_test.rs` | 语料 | `artifacts` 两槽断言、`archi_contract` 一值动作面、`api` 三态参数面、`archi_check` 描述五组语义、知识 needle 集（协议约定逐名 + schema 词汇零命中） |
| `desktop-archi-api` / `desktop-archi-api-check` | 上游面（同批引） | `verify_protocol`（`api/naming.rs`）、`format::artifact_check`、`ArchiApiFindingKind` 12 值与 `category` 八组 |
