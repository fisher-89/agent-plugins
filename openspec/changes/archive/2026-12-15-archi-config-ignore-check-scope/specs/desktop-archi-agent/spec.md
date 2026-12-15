# desktop-archi-agent Delta

## MODIFIED Requirements

### Requirement: archi_check 只读工具的判定契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_check`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**判定**（哪里违反了判据），只给「**问题 + 位置 + 原因**」：

```jsonc
{ "name": "archi_check",
  "parameters": {
    "elements": "可选。只查这些元素相关的问题（≤100）",
    "files":    "可选。只查这些路径相关的问题（≤200）" } }
```

- **恒全仓判定 + 范围圈定（本变更换面）**：本工具 SHALL 以 `change = None` 调判定（archi 臂 root = 会话 cwd = 主仓根，无 change 上下文）；判定恒为**全仓单模式**——参数面 MUST NOT 含 `mode`，MUST NOT 含 `root`（取 `PerTurn` 的 `ArchiContext.root`）。**不传 `elements` / `files` = 恒全仓、权威判定**（用于收口自查）；**传了 = 判定后过滤**（仍全仓扫描，零 core 改动），过滤判据为「条目的 `element` / `from` / `to` / `target` 任一命中范围即保留」。`passed` / `status` SHALL 始终按**全量**判定，MUST NOT 被范围影响。三档 `scope` 与 `DRIFT_SCOPES` 常量整体退役——「怕返回太大」不再靠分档解决（见下条预算策略）。
- **响应形状（本变更换面）**：只出结论与条目，MUST NOT 出计数聚合（`counts` / `model` / `modelHash` / `durationMs` 全部退役——需要计数时数 items，或用范围缩小）：

  ```jsonc
  { "passed": false, "status": "warnings",
    "errors": [],            // 漂移 error 档（P1 / P3）
    "apiErrors": [],         // 契约判据 error 档（apiRefMissing / apiSignatureMismatch 等），恒全量
    "warnings": [],          // 漂移 warn 档（预算内为 items；超预算为 [{ kind, count, message, hint }]）
    "apiWarnings": [],       // 契约判据 warn 档（同上形态：全量或按 kind 聚合，聚合条目仍带 message）
    "modelWarnings": [],     // pathNotFound / noPath / apiWithoutPath（恒全量）
    "structuralErrors": [],  // 模型结构错（ArchiDiagnostic：message + file + line + column）
    "suppressed": [],        // 被压制的问题：kind / element? / from? / to? / reason（锚点恰一种形态）
    "truncated": false,      // 两个 warn 槽是否被 24 KB 预算裁剪（true = 已按 kind 聚合）
    "artifacts": { "mismatched": [], "orphaned": [], "missing": [] } }
  ```

- **条目形状（每条都带原因与位置；「每条」的射程见预算条）**：`errors` / `warnings` / `apiErrors` / `apiWarnings` / `modelWarnings` 的每一项 SHALL 含 `kind` + 主体（`from` / `to` 或 `element` / `target`）+ `message`（人读原因）+ `occurrences[]`（`file` + `line`，可空数组）；漂移条目不再携带 `gate` 字段（已随元素字段退役）。**MUST NOT 出现只有计数的条目**——「有多少条」由 agent 数 items 得出；**warn 档被预算裁剪时，聚合条目 SHALL 仍带 `message`**（形态 `{ kind, count, message, hint }`，其中 `message` 说明该类问题的成因与处置方向，`count` 是其真实条数）。
- **`suppressed` 必留痕**：豁免不等于不存在——每一项 SHALL 含 `kind`（被抑制检查项的线格式词，21 值开放值集）/ 锚点 / `reason`：锚点恰一种形态——单元素条目 `element` 有值、`from` / `to` 为 null；元素对条目 `from` / `to` 有值、`element` 为 null；`via` / `file` / `line` 随内联豁免下线删除；只给计数等于隐瞒，本工具 MUST NOT 回退为计数形态。
- **`artifacts`（吸收 `archi_api.check` 的三类差异）**：`mismatched` / `orphaned` / `missing` 三列 repo 相对串，取自与 IPC `archi_api_check` 同一份比对实现（MUST NOT 第二份比对）；`remedy` 政策位**退役**——读 `artifacts` 与写 `archi_contract(generate)` 是同一批下发面里的同一件事，工具自己知道能不能写。
- **档位分槽 + 预算策略（B 方案）**：`error` 档（`errors` / `apiErrors`）SHALL **恒全量、永不被裁剪**（能阻断归档，必须完整可见）；`warn` 档（`warnings` / `apiWarnings`）SHALL 在 `CHECK_BUDGET_BYTES = 24 * 1024` 预算内全量、超预算时**按 `kind` 聚合**为 `[{ kind, count, message, hint }]`——**聚合条目仍带 `message`**（原因不得因裁剪而丢），`hint` 为指路句（「<kind> 共 N 条（warn 档超预算已聚合）：用 `elements` / `files` 缩小范围逐条查看」），同批置 `truncated = true` 与分槽计数留痕。聚合 MUST NOT 丢原因以外的事实（`error` 档零聚合）。计数只允许出现在**被裁剪的 warn 档**上，作为指路而非常态返回。**「逐条含 `message`」的射程恰是预算内的条目**：本仓全量载荷实测 ≈45.9 KB（`apiFindings` 42,804 B + `modelWarnings` 3,127 B + `errors` 2 B，≈114 条），24 KB 内给全每条在数学上不可能——MUST NOT 以「逐条」为由抬预算到撞 `MAX_RESULT_BYTES` 50 000 B（`cap_result` 按字节盲截断会让 JSON 不可解析，正好丢掉原因，是最坏的失败模式）。
- **档位不落线**：`ArchiApiFinding.tier` 的 `#[serde(skip)]` 语义逐字保留——分槽 SHALL 在投影层按内存态 `Report` 完成，MUST NOT 新增 DTO 字段或把 `tier` 出线；落线形态只用 `apiErrors` / `apiWarnings` 两个槽位表达档位。
- **投影单点**：响应 SHALL 由 `sdk/archi_drift_view` 的**单一** `check_problems` 投影产出（原 `drift_summary` / `drift_entries` / `drift_files` 三函数合并），工具执行体 MUST NOT 另拼一份 JSON。
- **错误面**：模型结构错 / 看护配置非法 / 扫描硬失败 SHALL 以 `is_error` 回灌（透传 `CheckError::message`，`Config` 文案含具体条目，如「`ignore` 第 N 条缺 `checks`」或「`ignore` 第 N 条 `element` 与 `from` / `to` 混写」），MUST NOT 返回部分结果、MUST NOT panic。
- **零跨调用缓存**：每次调用 SHALL 现算（沿 `archi_search` 纪律），MUST NOT 在进程内缓存报告——「重复调用成本可见」不再由 `durationMs` 承载，而由恒全仓判定的固定成本承担。
- **只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（`tools::input_path` 恒 `None`、沙箱原样返回、写入保护零射程），零写盘。
- **描述面读数口径**：工具描述 SHALL 与判定面同向——① 只给「问题 + 位置 + 原因」，每条都带 `message` 与 `occurrences`；② `error` 档（`errors` / `apiErrors`）能阻断归档，`warn` 档不阻断但应逐条修；③ 超大时用 `elements` / `files` 缩小范围（MUST NOT 教 agent 自己数计数位）；④ 「谁的代码 / 谁的模块」这类结构问题归 `archi_resolve`，「有多少元素 / 多少边」归 `archi_resolve.model`，本工具 MUST NOT 承载结构清单。描述 MUST NOT 再出现 `scope` / `summary` / `entries` / `files` 三档措辞与「`gate` 全 `off` 时 `unmatchedFiles` 是数百条量级的常态」一类旧口径。

#### Scenario: 无参调用逐条给原因（预算内）

- **WHEN** 在本仓以无参调用 `archi_check`
- **THEN** 响应内零 `counts` / `model` / `modelHash` / `durationMs` 键；`suppressed` 每条含 `kind` 与 `reason`（锚点按形态：`element` 或 `from` + `to`）；**预算内**（warn 档字节合计 ≤ 24 KB）`errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` 每项均含 `kind` 与 `message`、`truncated = false`，漂移与契约条目另含 `occurrences`（`file` + `line`）
- **AND** 本仓实测 warn 档 ≈45.9 KB > 24 KB ⇒ 该调用实际落在裁剪形态：`truncated = true`、两个 warn 槽按 `kind` 聚合（**每条聚合项仍含 `message`**）、`errors` / `apiErrors` / `modelWarnings` / `suppressed` 逐条全量；两形态都不出现「只有计数的条目」

#### Scenario: suppressed 新形状逐条照录

- **WHEN** 报告含一条元素级抑制（`kind = apiWithoutPath`、`element` 在、`from` / `to` 为 null、reason 在位）与一条成对抑制（`kind = undeclaredDependency`、`from` / `to` 在、`element` 为 null），随后以无参调用 `archi_check`
- **THEN** 响应 `suppressed` 逐条照录五键（`kind` / `element` / `from` / `to` / `reason`，锚点另一种形态为 null），零 `via` / `file` / `line` 键；带 `elements` 范围时按 `element` / `from` / `to` 命中过滤（元素级条目按 `element` 命中）

#### Scenario: 范围圈定不改变判定

- **WHEN** 分别以 `elements = ["Backend.Core.Checks"]`、`files = ["packages/desktop/src-tauri/crates/core/checks/"]` 与无参调用
- **THEN** 前两者只返回 `element` / `from` / `to` / `target` 命中范围的条目（条目数 ≤ 全量），三者的 `passed` 与 `status` 逐例相等（判定恒全量）；范围外的条目 MUST NOT 因过滤而改变档位

#### Scenario: error 档恒全量而 warn 档按 kind 聚合

- **WHEN** 构造一份超 24 KB 预算的报告（数十条 warn 档资产缺口 + 两条 error 档）
- **THEN** `apiErrors` / `errors` 逐条在响应内（一条不丢）；`apiWarnings` 退化为 `[{ kind, count, message, hint }]`——**每条聚合项仍带 `message`**（该类问题的成因与处置方向）与 `count`（真实条数），`hint` 指向用 `elements` / `files` 缩小范围；响应置 `truncated = true`；`passed = false` 与 `status = errors` 不受裁剪影响

#### Scenario: 词汇外参数与坏模型

- **WHEN** 分别以 `scope = "summary"`（已退役的旧参数）与在模型被写坏后调用
- **THEN** 前者 `is_error` 并点名合法参数 `elements` / `files`；后者 `is_error` 且诊断带 `file:line`，run 不中断、进程不 panic

#### Scenario: 重复调用逐字相同零缓存

- **WHEN** 在同一轮内连续两次无参调用 `archi_check`
- **THEN** 两次响应逐字节相等（零 `durationMs` 一类时间量）；源码复核无跨调用缓存的报告容器

#### Scenario: 归属读数与结构读数归 archi_resolve

- **WHEN** 需要「本仓哪些文件无主」「有多少元素 / 多少边」
- **THEN** 这些读数只由 `archi_resolve`（`coverage` / `gaps.unowned` / `region` / `model`）给出；`archi_check` 的响应内零 `unmatchedFiles` / `matched` / `excluded` / `unresolved` 清单与零 `byGate`（`byGate` 已退役）

#### Scenario: artifacts 与 IPC 同源

- **WHEN** 同一根上分别调 `archi_check` 与 IPC `archi_api_check`
- **THEN** 两者的 `mismatched` / `orphaned` / `missing` 三列逐条相等；`archi_check` 响应内零 `remedy` 键；调用前后磁盘字节完全相同

#### Scenario: 描述面零分档措辞

- **WHEN** 读取 `mount.rs` 的 `archi_check` 描述与 `mount_test.rs` 的断言
- **THEN** 描述含「问题 + 位置 + 原因」「`error` 档阻断 / `warn` 档不阻断」「用 `elements` / `files` 缩小范围」三组语义，零 `scope` / `summary` / `entries` / `files` 三档措辞、零「常态不是错误」句；参数面为 `elements` / `files` 两可选键（`required` 为空、零 `mode` / 零 `root`）

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**：三资产分工 + 模块文档要点 + 拓扑 / 登记两层 + 设计顺序 + 三条不可越界 + 工具面 + 留给判断：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景」（理由）。文档以跨 api 视角写、不按单个接口叙事；单个 api 的语义与约束归 schema 描述位。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。
- **模块文档要点（C）**：文档五类内容——定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界，含不归它管的事项）/ 模块内共识（错误处理、并发、生命周期、命名）/ 关键状态、枚举与配置 / 特殊场景（条件 → 反应，按 Q&A 记）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进 schema 描述位（如 `x-function.description`），类型与签名形状由 schema 承载，文档只写跨 api 的取值语义、默认值与迁移条件。
- **拓扑 / 登记两层**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字，分 `apis`（跨边使用的导出名）与 `types`（跨边引用的类型名）两类；关系方向 = `from` 依赖 `to`）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 元素身份是 FQN、目录只是布局；`summary` 写一句话定位、`desc` 写关系原因，展开的理由与场景归模块文档。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（模块文档）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由（模块级）**——`x-function.description` 写单个 api 的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标：文件或目录 → 归属 · 资产在盘 · 缺口 / `archi_check` 判定：哪里违反判据）；**两格例外**（`archi_trace` 追依赖与影响面 / `archi_contract` 契约产物起草与生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读六件」、MUST NOT 用相位名 / 检查点排布教学；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物 → `archi_contract`。**读法**：接口看键名即定义、不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑；**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_detail` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_contract` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_check` 非空即逐条修（给范围缩小）；`archi_contract`（`bootstrap`）查契约草稿仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填，非法由 `archi_check` 点名。生成物只有两类（入口同级 `.i.rs` / `.i.ts`），由接口定义渲染——架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；**`api` 两态：`declared` 承诺接口面、`none` 显式无接口面；留白 = 空 schema 在盘，schema 文件不在盘 = 缺失，两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `kind` 的值域 SHALL 由工具面承载（参数 `description`）；`api` 两态语义以散文句进骨架（`declared` / `none`），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）——`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属**工具面纪律句**（写工具参数 `description`），不是值域行；判据长表 MUST NOT 复制进知识文本。
- **`path` / `entry` 的语义句 MUST 在骨架内**：骨架 SHALL 含「`path` = 元素覆盖哪些代码（目录或文件，模块必填、可多条）」与「`entry` = 元素的唯一出入口，三态：省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内」两句；MUST NOT 出现 `domain`、`INDEX.toml`、「入口三态解析链（约定默认）」三类词——`kind` 只剩三值，入口不再由盘面约定推导。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**，枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**判据档位与检查点知识 MUST NOT 进骨架**。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案同批更新。**本变更净变来源**：工具面段 `config.json` 句改写（两键 + `checks` 必填 + 两形态 + `reason` 必填；`pathRules` 整句删除）⇒ 骨架 / 全文两精确值与两门限四数按新实测同批重冻。超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一。
- **尽力增强、不炸 run**：知识拼装失败 SHALL 降级为 `preamble = None`，MUST NOT 让发起点 `Err`、MUST NOT 中断 run；知识文本 MUST NOT 含 `<>` 一类占位符。
- **单条 System**：该知识 MUST NOT 以独立第二条 System 消息下发。

#### Scenario: 七段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含七段语义：三资产分工（含「文档是产品面」）、模块文档要点（五类内容 / 跨 api 视角 / 段名自定）、拓扑 / 登记两层（含可读出判据、关系方向与 `apis` / `types`、身份是 FQN）、设计顺序（跨相位）、三条不可越界（文档不列接口 / schema 不写理由 / TOML 不造空元素）、工具面（**全相位读四件**的「何时用」+ **两格例外**（`archi_trace` / `archi_contract`）+ 写两件的「参数面即字段清单」+ 探索顺序 + 读法 + 可用性 + 手改出口一句 + 自检纪律）、留给判断 + 兼容（`api` 两态与留白 ≠ 缺失）；MUST NOT 出现语法教学段

#### Scenario: 语法知识零残留

- **WHEN** 对骨架做机械检查
- **THEN** 零示例 TOML 围栏（` ``` ` 计数为 0）、零 `[element.` 前缀、零字段值域行、零结构诊断词（`orphanHierarchy` / `dependsOnAncestor` / `invalidValue` / `unknownField` / `missingField` / `syntaxError` 全零命中）、零 `entry` 三档长表

#### Scenario: 三条不可越界逐条在场

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；「文档不列接口」句含「导出名 / 签名 / 类型形状」，schema 句含「模块级」与「失败条件」，TOML 句含「`path` / 边 / 导出」；`x-` 面封闭**五项逐名**在场；「空 schema」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 五项枚举有机械守卫

- **WHEN** 从骨架的 `x-` 面枚举里删掉一项（如删 `x-constructor`）后跑知识语料测试
- **THEN** 测试红（`指令表收窄且新行集可判` 的 needle 集逐名核对两新键的带反引号原样文本）；恢复该项后绿——枚举本身不得只靠人眼守

#### Scenario: 手改出口是永久内容

- **WHEN** 审查骨架「工具面」段的最后一句
- **THEN** 该句含三要素：①「工具表达不了的才手改」的适用边界；②「改完必须自查」（点名 `archi_detail`）；③ 坏模型由读取面报错（带 `file:line`）；MUST NOT 被表述为过渡措施或待删项；且句内不含「重排」一类已被写面接管的动作

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两写工具的 `parameters`
- **THEN** 骨架零值域行；`api` 的合法值与缺省档在 `archi_element` 的对应 `description` 内逐值在场（由 `ALL` 派生）；`kind` 三值语义在枚举描述内逐值在场——「散文删掉的」都能在工具面查到

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进（七工具面 + 八 archi 工具不变），MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_check` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_detail` 带 `file:line`」「契约面可调 `archi_contract`（`bootstrap` / `generate`，**仅已下发该工具的会话**）」「生成物过期调 `archi_contract` 重生成、MUST NOT 手改生成物（**仅已下发该工具的会话**）」「接口看键名即定义、文档正文必须整读」「工具面以本会话实际下发为准」六条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 + 接口两条同目录资产）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 知识 config 句两键且 checks 必填

- **WHEN** 检查骨架「工具面」段的 `config.json` 句与知识全文
- **THEN** 句含 `` `config.json` ``、`` `ignore` / `exclude` ``、`checks` 必填（缺 `checks` 即非法）、两形态（元素级写 `element` / 成对写 `from` + `to`）与 `reason` 必填；`pathRules` 与 `archi-ignore-next-line` 在知识全文（骨架 + 派生段）零命中；体量四数（两处精确 `assert_eq!` + 两门限）按改写后新实测同批重冻

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述（它属 `desktop-archi-api` 与后续 change 的判据面）；零「object 等同 JSON 对象」的复述；字节门限按重测值同批冻结

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「关系方向 = `from` 依赖 `to`」「`apis` = 跨边使用的导出名 / `types` = 跨边引用的类型名」「元素身份是 FQN」「`summary` 一句话定位 / `desc` 关系原因」；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 判据与相位知识不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零四原则 / 零「元素有代码 ⇒ error」/ 零「哪几个相位跑架构检查」类表述；零 `archi_check` / `apicheck` 一类步名与报告版本号——**工具名 `archi_check` 本身只在工具面段作为工具名出现，MUST NOT 被读成步名**；`x-` 面五项枚举仍逐名在场

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）与两件写工具（`archi_element` / `archi_relation`）逐名在场；`archi_trace` / `archi_contract` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），MUST NOT 出现「读六件」式并列、MUST NOT 写成无条件可用；含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；含「工具面以本会话实际下发为准」「接口看键名即定义、文档正文必须整读」「生成物两类由接口定义渲染」；`archi_scaffold` / `archi_api` 零命中；骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`

#### Scenario: 知识文本三值且无索引

- **WHEN** 取架构会话知识文本并检查封闭词汇与遗留概念
- **THEN** 含 `kind` 三值语义与 `api` 两态语义（`declared` / `none`）；`domain` / `INDEX.toml` / `archi_scaffold` / `archi_api` 零命中；结构诊断全量词表不出现

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Infra.AgentRuntime`（`packages/desktop/src-tauri/crates/infra/agent/`） | 判据投影与知识面 | `sdk/archi_drift_view.rs`：`suppressed` 范围过滤改用 `[entry.from, entry.to, entry.element]`（三锚点皆 `Option<String>`；`file` 字段已删，files 入参传空）；`check_problems` 其余槽位与预算逻辑零改动；`sdk/archi_drift_view_test.rs`：`逐条给原因且抑制面带六字段` 改新五键形状断言（`kind` / `element` / `from` / `to` / `reason`；`via` / `file` / `line` 零命中）；`archi-knowledge.md`：「工具面」段 `config.json` 句改写（两键 + `checks` 必填 + 两形态 + `reason` 必填；`pathRules` 零残留）+ 体量按实测重冻；`archi_knowledge_test.rs`：`知识config三键且索引与入口三态链零命中` 改两键 + `checks` 必填断言（`pathRules` 逐键断言删）、`骨架与全文双门限冻结` / `体量冻结重冻实测值与门限一致` 四数同批更新；`sdk/mount.rs`：`archi_check` 描述可选随动（补「每条 `suppressed` 带 `kind`」，零必需改动） |

### Function: `crates/infra/agent/src/sdk/archi_drift_view.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `check_problems` 的 `suppressed` 过滤 | 改 | 范围过滤从 `[from, to]` + `file` 改 `[from, to, element]`（三锚点皆 `Option`）；`suppressed` 出线形状随 `ArchiDriftSuppressedEntry` 换面（`crates/core/archi` 单点） |
| `budgeted` / 分槽逻辑 | 零改动 | 预算与聚合语义逐字不变 |

### API: 工具响应面

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_check` 的 `suppressed` 槽 | 形状换面 | 每条五键 `kind` / `element` / `from` / `to` / `reason`；`via` / `file` / `line` 消失 |
| `archi_check` 其余槽位 | 零改动 | `errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` / `structuralErrors` / `truncated` / `artifacts` 逐字不变 |
