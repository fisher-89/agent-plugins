# desktop-archi-contract-panel Specification

## Purpose

定义契约面在桌面端的**可操作落点**：左栏第三视图「契约」的两轴并列呈现（`category` 七值含 `doc`）、`archi_api_check` / `archi_api_generate` 两条 IPC 的命令语义与出线 DTO、判定单源与写盘单点、生成交互（二次确认 / 孤儿如实 / 非原子如实）、按 `mode` 的生成权限、面板取数与成本纪律、元素信息面板「契约」段。契约格式、十判据语义、生成物落点与零 diff 门挂载分别归 `desktop-archi-api` / `desktop-archi-api-check`；漂移 `status` 推导归 `desktop-archi-drift`；画布渲染与元素信息面板其余段落归 `desktop-archi-canvas`；左栏另两视图归 `desktop-archi-file-tree`。

## Requirements

### Requirement: 检查命令契约（archi_api_check）

后端 SHALL 提供一条**零写入**的检查命令 `archi_api_check(root: String) -> Result<ArchiApiCheck, String>`，出参 SHALL 为「协议格式与孤儿事实」一条轴的完整事实：

| 字段 | 类型 | 语义 |
|---|---|---|
| `meta` | `ArchiApiMeta` | 载元：`toolVersion`（crate 版本）+ `commonDigest`（规则资产摘要 `sha256:<hex>`，渲染侧截前 12 位）；取自 `api::meta()`，MUST NOT 在命令层重算摘要 |
| `unformatted` | `Vec<String>` | **未格式化**（本变更换面，旧 `mismatched`）：`format_source(原文) != 原文` 的协议文件（头注释块未刷 / 过旧） |
| `orphaned` | `Vec<String>` | 应删未删：盘上存在、命名符合 `.i.*` 判据、不在 TOML 收录集 |

- **出参字段面恰三键：`meta` + `unformatted` + `orphaned`**（旧 `mismatched` / `missing` 两列离场——旧 `missing` 归 `apiMissing` 判据、旧 `mismatched` 语义变 `unformatted`）；`enabled` 字段已退役（同既有口径）。
- **`unformatted` 的判定**：`format_source`（规则管道，现在只 R0 头注释块）与盘上原文逐字比对；不比换行 / 缩进（那是 rustfmt / `vp fmt` 的活）。**缺协议文件的元素不进本列**（由判据轴 `apiMissing` 报）；`api = "none"` / 派生不出元素不进收录集、不进本列。
- **`orphaned` 的判定**：盘上 `.i.<ext>` 命名判据 + 全仓源文件遍历 + 不在 `protocol_addresses(root)` 收录集；**不删只报**。
- **薄包装形态**：命令 SHALL 为薄包装（`check_root` → 调 `core/archi` 领域函数 → 映射错误），领域装配在 `archi_api_check_inner(root: &Path)` 内；命令层 MUST NOT 承载规则管道、比对或路径归一。
- **零写盘零 spawn**：命令 MUST NOT 创建 / 覆盖 / 删除任何文件，MUST NOT 派生进程，MUST NOT 引入 watch 或轮询。
- **路径串口径**：两列元素 SHALL 为 repo 相对 POSIX 串（剥 `root` 前缀、`\` → `/`、去前导 `./`），经 `archi::display` 单点产出。
- **错误面**：空白 / 不可读 / 非目录 root、模型结构诊断非空（含 `outsidePath` / `duplicatePath`）、协议文件语法错 SHALL 以 `Result<T, String>` 的 `Err` 返回且零部分结果。
- **出线形状**：`ArchiApiCheck` / `ArchiApiMeta` SHALL 带 `specta::Type` 与 `serde(rename_all = "camelCase")`，经 `bindings:export` 生成到 `bindings.ts` / `bindings.zod.ts`；MUST NOT 手写前端类型镜像。

#### Scenario: 零写盘且两列齐备

- **WHEN** 在本仓根分别于调用前后对工作树取字节快照并调用 `archi_api_check`
- **THEN** 两次快照完全相同；出参恰 `meta` / `unformatted` / `orphaned` 三键（无 `mismatched` / `missing` / `enabled` 键）；`meta.toolVersion` 与 crate 版本一致

#### Scenario: 缺协议文件不进本列

- **WHEN** 某元素协议地址上的 `.i.rs` 被删后调用 `archi_api_check`
- **THEN** 该文件零出现（既不在 `unformatted` 也不在 `orphaned`）；结论由判据轴的 `apiMissing` 条目录给出

#### Scenario: 结构错与语法错一律 Err

- **WHEN** 模型含任一结构诊断（含 `outsidePath` / `duplicatePath`）后调用该命令，或把某份协议文件改成语法不合法
- **THEN** 命令返回 `Err`（文案点名成因），两列不出线；磁盘字节零变化

#### Scenario: 两列路径串同源

- **WHEN** 审查出参两列的串形态与 `archi::display` 的输出
- **THEN** 逐条相等（反斜杠归一为 `/`、无前导 `./`、无绝对路径）；串形如 `packages/.../lib.i.rs`；源码内零第二份「strip 前缀」实现

### Requirement: 生成命令契约（archi_api_generate）

**(本变更为「整理格式命令契约」：`archi_api_generate` 退役，`archi_api_format` 接位；语义从「渲染并写入生成物」换「按 TOML 收录集刷规则管道（头注释块）」。)**

后端 SHALL 提供一条**写盘**命令 `archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>`：

| 字段 | 类型 | 语义 |
|---|---|---|
| `written` | `Vec<String>` | 本次实际写入的文件（头注释块被替换或 prepend） |
| `unchanged` | `Vec<String>` | 在收录集且在盘、规则管道后与盘上字节一致（本次零写入） |

- **先比对后写**：命令 SHALL 对每份在盘目标先读盘比对，字节相同即计入 `unchanged` 并**不重写**（不触碰 mtime）；不同才 `create_dir_all` + 写入。
- **缺盘不造、从不删文件**：收录集里缺文件的元素不被创建（`apiMissing` 判据的事）；盘上不在收录集的 `.i.*` 不改写、不删除；写盘语义因此是「只改在盘、只增目录」——MUST NOT 在任何路径上退化出删除分支。
- **越根复核**：每份目标路径 SHALL 在写入前以 `starts_with(root)` 复核确实落在观察根之下，越根即 `Err` 且**该份不写**。
- **非原子，如实呈现**：写盘为逐份 `fs::write`，中途失败 SHALL 返回 `Err` 且**不回滚已写部分**；错误文案 MUST NOT 声称「全或无」，面板侧文案亦同。
- **结构错即零写盘**：模型含任一结构诊断 ⇒ 收录集不可得 ⇒ 命令返回 `Err` 且零写盘。
- **薄包装形态**：命令 SHALL 为薄包装（`check_root` → `archi::api::format` 产 `Vec<GeneratedFile>` → `write_artifacts` 写盘单点 → 映射错误），装配在 `archi_api_format_inner(root: &Path)` 内；命令层 MUST NOT 自行拼头注释块或路径。
- **写命令身份**：本命令是 archi 段**唯一**写命令；其余六条命令 MUST NOT 写盘。
- **失败面**：协议文件语法错（plan 阶段 `Err` 带 `file:line`）、头块标记坏（`ApiError::Contract`）、模型结构错 ⇒ 整批 `Err` 零写盘。

#### Scenario: 首刷后检查两列清空

- **WHEN** 在一个有 `unformatted` 差异的观察根调用 `archi_api_format`，随后再调一次 `archi_api_check`
- **THEN** 首次 `written` 非空、`unchanged` 为另一集合（两者不交叠）；随后 `unformatted` 为空；若盘上原有孤儿，`orphaned` **仍在**（不改不删）且该文件仍在盘

#### Scenario: 幂等且不动 mtime

- **WHEN** 连续两次调用 `archi_api_format`（中间无任何改动）
- **THEN** 第二次 `written` 为空、`unchanged` 为全部在盘目标；各文件内容与 mtime 均与第一次之后相同

#### Scenario: 越根目标被拒且零写盘

- **WHEN** 构造一份目标路径落在观察根之外的应刷集并触发写盘
- **THEN** 命令返回 `Err`（文案含「越出观察根」类表述），该份未被创建，观察根外零文件产生

#### Scenario: 中途失败不回滚

- **WHEN** 让第 k 份的目标父目录不可写（只读目录）后调用
- **THEN** 命令返回 `Err`；第 1..k−1 份已落盘（不回滚、不清理）、第 k 份起未写；错误文案与面板文案均不声称「已全部写入」或「已全部回滚」

#### Scenario: 结构错零写盘

- **WHEN** 模型含结构诊断后调用 `archi_api_format`
- **THEN** 返回 `Err` 且盘上零变化（既有协议文件字节与 mtime 均不变）

### Requirement: 判定单源与写盘单点

本能力的判定与写盘 SHALL 各有唯一落点，各驱动面（IPC / agent 工具）SHALL 消费同一实现：

- **判定与规则管道在 `core/archi`**：收录集（`api::format::protocol_addresses`）、规则管道（`format_source`，现在只 R0 头注释块）、`unformatted` / `orphaned` 比对（`api::format::artifact_check`）SHALL 在 `crates/core/archi/src/api/format.rs` 单点实现，纯读盘、零写盘、零 `std::process`；命令面（`archi_api_check` / `archi_api_format`）与 agent 工具（`archi_contract(format)` / `archi_check` 的 `artifacts`）MUST NOT 各写一份。
- **写盘单点在 `infra/archi`**：目录创建与文件写入 SHALL 仅在 `crates/infra/archi` 的单一函数（`write_artifacts`）内出现，与报告落盘（`report.rs`）并列为该 crate 的第二处写盘单点；壳层命令 MUST NOT 出现 `fs::write` / `create_dir_all` / `File::create`。
- **`core/archi` 零写盘纪律不动**：写盘上移到 `infra/archi` MUST NOT 反向稀释 core 的零写盘纪律（core 仍零 `fs::write` / 零 `create_dir*`）。
- **`passed` 面零改动**：本能力的两条命令 MUST NOT 改变门禁布尔——门禁 `passed` 仍只看 `errors`、`model.structuralErrors` 与 `error` 档 `apiFindings`；`unformatted` / `orphaned` 只作提示（`unformatted` 非空 ⇒ 指路 `archi_api_format`，不改 `passed`）。

#### Scenario: 两驱动面逐字段同源

- **WHEN** 在同一观察根分别调用 IPC `archi_api_check` 与 agent 工具 `archi_check`（差异场景）
- **THEN** 两者 `unformatted` / `orphaned` 两列的文件集合逐条相等、顺序按同一稳定序

#### Scenario: 写盘实现单点

- **WHEN** 审查 `crates/core/archi/src/**` / `crates/infra/archi/src/**` / `src-tauri/src/commands/archi/**` 的文件系统调用
- **THEN** `fs::write` 与 `create_dir_all` 仅在 `crates/infra/archi/src/api_artifacts.rs` 出现（各恰一处）；`core/archi` 侧零写盘调用；命令层零写盘调用

### Requirement: 两轴并列呈现与状态矩阵

左栏第三视图 SHALL 把两个正交事实并列呈现，MUST NOT 混成一个「问题总数」：

| 轴 | 事实源 | 谁修 | 呈现 |
|---|---|---|---|
| **协议格式与孤儿** | `archi_api_check`（两列：`unformatted` / `orphaned`） | 机器（点「整理格式」）或人 | 上区：**两列**分组 + 各自计数 |
| **协议 ↔ 代码对账** | 漂移报告的 `apiFindings`（既有取数，父级已取） | 人或 agent | 下区：按 `category` **八组** chip 筛选 + 各自计数 |

- **两轴分区独立计数**：两区各自呈现计数，MUST NOT 出现跨轴求和的总数。
- **`category` 词汇零前端硬编码**：chip 取值 SHALL 取自报告既有开放值集——`entry` / `contract` / `relation` / `reexport` / `nesting` / **`protocol`** / `doc` / **`api`**（仍八组；`constructor` 已随判据退役离场、`schema` 改名 `api`）；chip 由 `apiFindings` 数据聚合、空组自然不渲，MUST NOT 在前端另立词表或类别常量。
- **词表收缩零前端硬编码**：前端 MUST NOT 残留任何按 `kind` 的分支或常量。
- **条目点击 = 聚焦**：点击判据条目 SHALL 调既有 `onFocus(element)`；`element` 为空的条目只呈文本、不聚焦。
- **「打开」走通用读面**：契约 md / 协议文件 / 入口文档的路径行 SHALL 经既有 `FileViewerDrawer` + `read_file` 打开，MUST NOT 为面板新增专用读命令。
- **四态全画**：

| 态 | 呈现 |
|---|---|
| `loading` | 「解析中…」 |
| 零差异 + 零判据 | 「协议格式最新，判据 0 条」 |
| 检查 invoke reject | 面板内行内错误，画布与元素信息面板照常可用 |
| 整理失败 | 错误回显在面板顶部，文案如实（非原子、失败点之前已写） |

- **不阻断画布**：检查或整理失败 MUST NOT 阻断图渲染、MUST NOT 使画布进入停摆态（停摆态的唯一成因仍是模型结构错）。
- **`doc` / `api` 两组的呈现语义**：`doc` chip 下只剩 `docMissing`、`api` chip 下只剩新 `apiMissing`（都 `warn`）——表现为「该模块还没有文档 / 协议」的迁移待办，永不纳管 `passed` / `status`；两组 MUST NOT 被计入「协议格式与孤儿」轴。

#### Scenario: 两轴并列且计数不合并

- **WHEN** 打开契约视图，检查返回 3 条差异（2 未格式化 + 1 孤儿）且报告含 38 条 `docMissing`
- **THEN** 上区呈「未格式化 2 条 / 孤儿 1 条」、下区呈「判据 38 条」并按 `category` 分 chip 计数；界面上不出现跨轴汇总

#### Scenario: chip 过滤与聚焦

- **WHEN** 点下 `doc` chip 并点击其中一条 `docMissing` 条目
- **THEN** 列表只剩该 category 的条目（计数不变、只筛显示）；条目点击触发一次 `onFocus(element)`

#### Scenario: chip 集合由 category 派生

- **WHEN** 审查 `contract-panel.tsx` 与该视图的测试夹具
- **THEN** chip 集合由 `apiFindings` 的 `category` 派生；`protocol` 组出现（三成员）；`constructor` / `schema` 组零命中；删除某 `kind` 不改前端常量

#### Scenario: 冷启动态 = 两列空 + 判据债

- **WHEN** `archi_api_check` 返回两列全空且报告含每个协议地址缺文件的元素一条 `apiMissing`
- **THEN** 面板上区呈「零差异」，下区照实列出 `apiMissing` 并按 `api` chip 计数；MUST NOT 呈现为错误态、MUST NOT 阻断画布

#### Scenario: 检查失败不阻断画布

- **WHEN** `archi_api_check` 以 `Err` 返回（模型结构错 / 协议语法错）
- **THEN** 面板呈行内错误并可重试；画布与元素信息面板照常渲染（图零降级），MUST NOT 进入停摆态

### Requirement: 生成交互与模式权限

**(本变更为「整理格式交互」：按钮语义从「生成」换「整理格式（`archi_api_format`）」；写工作树纪律不变。)**

整理格式是**写工作树**的动作，交互 SHALL 与既有「写要开 change」纪律同构：

- **二次确认**：点击「整理格式」SHALL 弹二次确认（`StandardDialog` 既有原语），文案 SHALL 含三件事——① 「将改写 N 份协议的头注释块（未格式化 X + 已一致 Y）」；② 「保留 M 份孤儿协议文件不做处理」（M 为当前 `orphaned` 长度）；③ 写盘非原子的如实表述。MUST NOT 以轻量 toast 代替确认。
- **成功后重跑检查**：整理成功后 SHALL 触发一次检查重取（用取数 hook 自身的刷新，不重挂整页），并 toast 报 `written` / `unchanged` 两份计数；MUST NOT 让面板停留在陈旧差异上。
- **模式权限**：整理入口 SHALL 仅出现在 `mode = incremental`（change 详情「架构」页签）；`mode = full`（`/architecture`）MUST NOT 出现可提交的整理入口，改为一行提示「**整理格式需开 change，或让左侧会话调用工具**」，形态沿既有 `archi-gate-readonly` 提示。该文案 MUST NOT 再出现「本仓的生成命令」一类死指代——页内会话的协议格式化能力由 `archi_contract`（动作 `format`）工具承载。
- **只读对象的延伸**：画布「只读约束的对象 = 画布的人类可提交入口」同样覆盖本面板的整理按钮——MUST NOT 为 `full` 模式新增入口，亦 MUST NOT 以「画布只读」为理由禁止页内会话整理；**「页内会话整理」是既有条款的兑现，不是新入口**。
- **整理期间零并发**：整理进行中 SHALL 禁用整理与检查按钮（防并发写同一批文件）；MUST NOT 在整理未完成时重跑检查。

#### Scenario: 二次确认与重跑检查

- **WHEN** 在 `incremental` 模式下点「整理格式」并确认
- **THEN** dialog 文案含「改写 N 份协议的头注释块」「保留 M 份孤儿协议文件不做处理」与非原子表述；确认后 `archi_api_format` 恰调用一次，toast 报 written / unchanged 计数，随后 `archi_api_check` 恰调用一次；面板差异按新结果刷新

#### Scenario: 取消零写盘

- **WHEN** 点「整理格式」后在 dialog 选择取消
- **THEN** `archi_api_format` 零调用、磁盘字节零变化；面板维持原差异

#### Scenario: full 模式零整理入口且文案无死指代

- **WHEN** 在 `/architecture`（`mode = full`）审查契约视图与源码
- **THEN** 无任何可提交的整理按钮，呈一行「整理格式需开 change，或让左侧会话调用工具」提示；源码内 `full` 分支零 `archiApiFormat` 调用路径；提示文案对「本仓的生成命令」零命中

#### Scenario: 整理中禁并发

- **WHEN** 一次整理尚未返回时再次点击整理或检查
- **THEN** 两个按钮均为禁用态、无第二次 invoke；返回后按钮恢复

#### Scenario: 页内会话整理不代理面板按钮

- **WHEN** 在 `full` 模式让左侧会话调用 `archi_contract(action = "format")` 写入主仓协议头注释块后回到契约视图
- **THEN** 面板仍无整理按钮（模式权限不变），用户点刷新后两列按新结果呈现；两条路径互不调用、互不隐藏

### Requirement: 面板取数与成本纪律

契约视图取数 SHALL 显式、按需、零轮询：

- **三触发**：`archi_api_check` SHALL 只在三处发起——契约视图首次挂载、`root` 变化、用户点「检查」或生成成功后的显式刷新；MUST NOT 引入目录 watch、定时轮询或事件订阅（沿 `desktop-archi-canvas`「三触发取数与零监听」同一红线）。
- **模式未选零 invoke**：左栏停留在文件 / 元素视图时 MUST NOT 调用 `archi_api_check`（MUST NOT 随画布 `refresh` 自动跑全量渲染——`workspace_render` 是「模型元素 × 契约 × 声明抽取」的全量成本）。
- **`root` 为空零 invoke**：`root === null` 时 MUST NOT 发起任何 invoke（沿既有约定）。
- **判据轴零新取数**：`category` chip 与判据列表 SHALL 复用父级画布已取的漂移报告 `apiFindings`，MUST NOT 为判据轴新增 IPC 或重复 invoke 同一报告。
- **失败清旧数据**：取数失败 SHALL 清空上一次的三类差异（旧结果 MUST NOT 冒充本次结论），与既有 `use-archi-drift` 的同款纪律一致。
- **新 hook 必须被真实消费**：取数 hook SHALL 由面板组件真实消费，MUST NOT 只被测试引用（`knip` 死码扫描会把仅测试引用的导出报为未使用）。

#### Scenario: 切到契约视图才取数

- **WHEN** 打开 `/architecture`（缺省文件视图）后观察到画布已渲染，再切到契约视图
- **THEN** 切换前 `archi_api_check` 零调用；切到契约视图后恰一次调用；点「检查」再恰一次；期间 `archi_drift` / `archi_graph` / `archi_module` 调用次数不因切换增加

#### Scenario: 画布刷新不连带全量渲染

- **WHEN** 在文件视图点页面「刷新」触发画布重挂
- **THEN** `archi_api_check` 零调用（全量渲染不随刷新自动跑）；`archi_graph` / `archi_drift` 按既有三触发各重取一次

#### Scenario: 无 root 零 invoke

- **WHEN** `root = null` 时切到契约视图
- **THEN** 三次 invoke 均为零次，面板呈空态提示；不抛错、不崩溃

### Requirement: 元素信息面板契约段

本元素的契约判据事实 SHALL 由右栏「警告」分段呈现，数据来源零新增：

- **本元素判据**：SHALL 从父级同一份 `apiFindings` 按 `element === fqn` 过滤后逐条列出 `Alert`（标题 `{kind} · {target}`、正文 `message`；`target` 为 null 时只出 `kind`），零命中时不渲染任何内容；MUST NOT 为该分段单独 invoke 检查或报告。`docMissing` / 新 `apiMissing` / `protocolUnlinked` 按同一规则呈现，MUST NOT 为它们另写分支。
- **两路径面归右栏「文档」分段（换面）**：`ArchiApiRef` 的两条路径 SHALL 由右栏 `CardContent` 的「文档」分段承接——按**各自非空**逐条出文件页签并挂载 `FileViewerBlock`（首条页签缺省激活、正文经通用 `read_file` 自取）。两条路径是各自独立的事实（`contractPath` = 文档、`apiPath` = 协议，在盘才给串），故「只有协议在盘」或「只有文档在盘」时 MUST NOT 出现「两条全空」；元素信息面板 MUST NOT 再渲路径行、MUST NOT 内联路径串。
- **文档页签＝资产①**：`contractPath` 承担「入口文档」的呈现职责——面板 MUST NOT 为同一份派生 `<叶段>.md` 另渲第二条路径行；`api = "none"` 元素的入口文档行不呈现（`ArchiModuleDetail.doc` 仅数据面）。
- **协议页签＝资产②**：`apiPath` 的页签呈现的是**手写真相**（协议文件，不是生成物），故本段 MUST NOT 给它挂「生成物 / 勿手改」一类标记；`generatedPath` 页签随生成物机制退役**离场**。
- **零新取数**：本段数据 SHALL 全部来自父级已取的报告（`apiFindings`）与既有 `useArchiModule` 的同一次取数；MUST NOT 新增 IPC。
- **不与入口文档混装**：契约正文 MUST NOT 进面板正文通路（正文仍由通用 `read_file` 按路径承担）；本段只呈判据，MUST NOT 内联契约 md 内容。

#### Scenario: 有协议与文档元素的页签集合

- **WHEN** 聚焦协议与文档都在案的元素（如 `Backend.Infra.ArchiRuntime`）
- **THEN** 右栏「文档」分段按 `contractPath` / `apiPath` 的非空项出两条页签（零 `generatedPath` 页签），首条页签激活即经 `read_file` 取正文；右栏「警告」分段只列本元素判据，判据 0 条时不渲染任何内容

#### Scenario: 只有协议在盘

- **WHEN** 聚焦「协议在盘、文档缺失」的元素
- **THEN** 「文档」分段只出协议一条页签（文档页签不渲、不显示失效路径）；「警告」分段可能同时呈一条 `docMissing` 的 `Alert`

#### Scenario: 零判据元素的空态

- **WHEN** 聚焦 `api = "none"` 或无任何资产的元素
- **THEN** 「警告」分段不渲任何 `Alert`、不渲任何路径行；不报错、不显示失效路径

#### Scenario: 协议页签与文档页签恰各一条

- **WHEN** 聚焦任一 `api` 省略（由 entry 派生）的元素并审查指向入口文档与协议的呈现位
- **THEN** 文档页签恰一条、协议页签恰一条（`apiPath` 非空时）；`schemaPath` / `generatedPath` 零命中；两条同时指向同一路径即判违例

#### Scenario: 元素信息面板零新 invoke

- **WHEN** 打开任意元素信息面板并审查 invoke 次数
- **THEN** `archi_module` 恰两次（元素信息面板与右栏视图各一次，同一 hook / 同一载荷）；`archi_api_check` / `archi_drift` 均零新增调用

## Module Contract

### API: `packages/desktop/src-tauri/src/commands/archi/mod.rs`（命令面）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_api_check` | 新增 | `(root: String) -> Result<ArchiApiCheck, String>`；`check_root` → `archi_api_check_inner` → 错误映射；零写盘、零 spawn、零领域规则 |
| `archi_api_check_inner` | 新增 | `(root: &Path) -> Result<ArchiApiCheck, String>`：调 `archi::api::artifact_check`（内部 = `workspace_render` + `compare` + `meta` 投影）；离 Tauri 可测 |
| `archi_api_generate` | 新增 | `(root: String) -> Result<ArchiApiWriteOutcome, String>`；第二条写命令；只增只改不删 |
| `archi_api_generate_inner` | 新增 | `(root: &Path) -> Result<ArchiApiWriteOutcome, String>`：`api::workspace_render` → `archi_runtime::write_artifacts` |
| 既有六命令与六个 `*_inner` | 零改动 | 签名 / 语义逐字不变；文件头注释「六命令」→「八命令」、「唯一写命令」→「写命令两条」 |

### API: `packages/desktop/src-tauri/crates/core/archi/src/api/{render,diff}.rs`（判定面）

| 项 | 变化 | 描述 |
|---|---|---|
| `api::render::workspace_render` | 新增 | `(root) -> Result<Vec<GeneratedFile>, ApiError>`：`dto::graph_view`（结构诊断 → `Err`）→ `load_contracts` → `render_all`；纯读盘 |
| `api::diff::compare` | 新增 | `(root) -> Result<ArtifactDiff, ApiError>`：三类差异 + `generated_files_on_disk`（`ignore` 感知遍历）；repo 相对串经 `archi::display` |
| `api::artifact_check` | 新增 | `(root) -> Result<ArchiApiCheck, ApiError>`：`compare` + `meta()` 的 DTO 投影单点（命令层零投影） |
| `api::gating_findings` | 新增 | `(root, &[ArchiElement], &[ArchiApiFinding]) -> Vec<ArchiApiFinding>`：纳管子集筛选单点（「契约文件在案」判据与 `api_ref` 同源） |
| `api::check` / `contract` / `schema` / `paths` / `emit` / `extract` | 判据面语义见 `desktop-archi-api-check` | 十三条判据与两支首错求值序、`doc_facts` 事实装配、`gating_findings` 纳管口径归 `desktop-archi-api-check`；契约格式、`$defs` 规则、生成物落点与命名判据逐字不变 |

### API: `packages/desktop/src-tauri/crates/infra/archi/src/api_artifacts.rs`（写盘面）

| 项 | 变化 | 描述 |
|---|---|---|
| `write_artifacts` | 新增 | `(root: &Path, &[GeneratedFile]) -> Result<ArchiApiWriteOutcome, String>`：越根复核 → 读盘比对 → `create_dir_all` + `fs::write`；不删文件、不回滚、路径串 repo 相对 |
| `report::write_report` | 零改动 | 报告落盘单点逐字不变（本 crate 现有两处写盘单点并列） |

### Component: `packages/desktop/src/views/architecture/**`

| 项 | 变化 | 描述 |
|---|---|---|
| `hooks/use-archi-api-check.ts` | 新增 | `{ root }` → `{ check, loading, error, refresh }`：三触发（挂载 / `root` 变化 / `refresh`）、`root === null` 零 invoke、零轮询；失败清旧数据 |
| `components/dashboard/contract-panel.tsx` | 新增 | 左栏契约视图：两轴分区 + chip 过滤 + 条目聚焦 + 路径行 `FileViewerDrawer` + `[检查]` / 按模式的 `[生成]` + 五态；`data-testid` = `archi-contract-panel` / `archi-contract-axis-artifacts` / `archi-contract-axis-findings` / `archi-contract-chip` / `archi-contract-item` / `archi-contract-check` / `archi-contract-generate` / `archi-contract-status` / `archi-contract-error` |
| `components/architecture-panel.tsx` + `components/dashboard/architecture-dashboard.tsx` | 改 | 面板拆为薄壳（graph / drift 取数 + 停摆 / 空态早退）与 `ArchitectureDashboard`（两栏布局 + 聚焦 / 选中状态）；左栏 `ResizablePanel` 内的 base-ui `Tabs` 三视图分支在 `dashboard/tree-column.tsx`（第三臂 `value="contract"` 渲 `ContractPanel`；三视图共用同一面板，`defaultSize={300}` / `minSize={200}`）；把 `report.apiFindings` 与本元素过滤结果传给面板与元素信息面板；`mode` 决定生成按钮可用性；渲染与标记面零改动 |
| `components/model-info.tsx` | 改 | 概览与入口文档之间插「契约」段（仅本元素判据 + 「本元素无漂移」空态；三路径面归右栏「文档」分段）；零新 invoke |
| `components/dashboard/file-tree.tsx` | 改 | `TreeMode` 三值枚举已移至 `dashboard/tree-column.tsx`（含 `'contract'`）；分段控件本体在 `dashboard/tree-column.tsx` 的 `Tabs`（`TreeModeSwitch` 退役）；文件 / 元素两视图行渲染零改动 |
| 零改动面 | — | `use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-module.ts` / `use-archi-file-tree.ts`、`lib/marks.ts` / `lib/drift-marks.ts` / `lib/fqn.ts`、`structure-error-panel.tsx`、`dashboard/element-tree.tsx` |

### 模块增量：E-1 目录迁移（module-entry-docs-semantics）

命令形态、出参字段、三类差异语义、错误面与面板呈现逐字不变——本变更零前端产品代码改动，变的只是后端派生出的路径串（前端仍只消费 DTO 字符串）：

| 模块 | 变化 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 零改动 | `archi_api_check(root) -> Result<ArchiApiCheck, String>` 薄包装、`*_inner` 测试缝、`Err` 面与 `display` 单点逐字不变；`enabled` / 三列全部来自 `core/archi` |
| `crates/core/archi/src/api/mod.rs::enabled` | 改（换根） | 契约面启用判据 = `<archi_models_dir>` 递归含 ≥1 份 `*.md`（判据形态零变化）；命令层 MUST NOT 另判一套 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` + `hooks/use-archi-api-check.ts` | 零改动 | 两轴呈现、状态矩阵、「契约面未启用」文案分支与三类差异渲染逐字不变（`enabled` 语义与字段名均未变，变的只是后端填值口径中的目录） |
| `packages/desktop/src/views/architecture/**` 的测试 | 零改动 | 面板用例的 `enabled` / 三列均为 DTO 载荷样例，不参与路径派生；测试内的契约路径串保持为 DTO 载荷样例（fixture 契约） |
| `packages/desktop/src/types/generated/` | 仅 `bindings.ts` 的 2 行 doc 注释 | 出参形状零改动；`dto.rs` 的 doc 换段经 specta 进 `bindings.ts`（`ApiStatus` / `ArchiApiRef.contractPath`）⇒ 恰 2 行注释随动，`bindings.zod.ts` 零 diff、`bindings:export` 幂等 |

### CLI: 脚本面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `package.json` 的 `api:export` / `api:check` / `check` | 零改动 | 三段命令形态逐字不变（写盘实现换落点、命令串不变）；`version` 相对 `HEAD` 现值 +1 patch |
| `src-tauri/Cargo.toml` | 零改动 | 无新 crate、无新 workspace 依赖项；crate 版本行不随前端 patch |

### 模块增量：契约面启用判据收紧与 `doc` 分组（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 零改动 | `archi_api_check(root) -> Result<ArchiApiCheck, String>` 薄包装与 `*_inner` 测试缝逐字不变；`enabled` / 三列全部来自 `core/archi` |
| `crates/core/archi/src/api/mod.rs::enabled` | 改（判据收紧） | 启用判据 = 任一 `path` 非空元素的载体在盘且 `DocFact::Present { has_api_fence: true }`（不再等价于「递归任意 `*.md`」）；命令层 MUST NOT 另判一套、MUST NOT 缓存 |
| `crates/core/archi/src/api/artifact_check` | 改（签名透传） | 因 `enabled` 需元素表，`artifact_check` 内部经 `elements_of` 单点取模型后调用 `enabled(root, elements)`；DTO 形状与命令层零改动 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` + `hooks/use-archi-api-check.ts` | 零改动（数据驱动） | 两轴呈现、状态矩阵、「契约面未启用」文案分支与三类差异渲染逐字不变；`category` chip 集合由 `apiFindings` 聚合得出，新增 `doc` 档不要求前端改常量 |
| `packages/desktop/src/views/architecture/components/model-info.tsx` | 改（契约段） | 本元素判据过滤与「本元素无漂移」空态；三路径面归右栏「文档」分段（`FileViewerBlock`），抽屉零路径行、零第二条入口文档行 |

### 模块增量：enabled 换锚与三路径独立（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 命令面（**零改动**） | `archi_api_check` / `archi_api_generate` 的签名、薄包装、`*_inner` 测试缝、`Err` 面与 `display` 单点逐字不变；`enabled` 与三列全部来自 `core/archi` |
| `crates/core/archi/src/api/mod.rs::enabled` | 启用判据（换锚） | = 任一 `path` 非空 ∧ `api = declared` 元素 `<叶段>.schema.json` 在盘；命令层 MUST NOT 另判一套、MUST NOT 缓存 |
| `crates/core/archi/src/api/diff.rs::api_dir_artifacts` | 收面（少一类） | 只枚举 `<archi_graph_dir>/INDEX.toml`；`*.schema.json` 退出孤儿扫描 ⇒ 面板三列永不含手写接口文件 |
| `crates/core/archi/src/api/render.rs::workspace_render` | 应生成集（少一类） | 只产出 `INDEX.toml` / `.i.rs` / `.i.ts`；命令与 CLI 共用（零第二份渲染） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` + `hooks/use-archi-api-check.ts` | 呈现面（零功能改动） | 两轴呈现 / 五态 / chip 聚合 / 聚焦与打开通路逐字不变；`category` chip 由数据聚合（成员收缩自动生效）；「契约面未启用」文案改为「接口面未启用」 |
| `packages/desktop/src/views/architecture/components/model-info.tsx` | 元素态面板（零功能改动） | 契约段与右栏「文档」分段承接三路径；三路径各自非空出页签（换语义不改结构）；「入口文档」段与改档入口逐字不变 |
| `packages/desktop/src/views/architecture/components/dashboard/{architecture-node.tsx,architecture-panel.tsx,architecture-dashboard.tsx}` | 右栏与取数传递（零功能改动） | `CardContent` 三段 Tabs 与 `report.apiFindings` 传递逐字不变；文档段只渲非空项（因此三路径独立后自然正确） |

### API: 命令出参（形状零变化，取值面换锚）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiCheck.enabled` | 语义换锚 | 由「载体带 fence」改为「schema 在盘」；字段名 / 类型零变化 |
| `ArchiApiCheck.{mismatched,orphaned,missing}` | 内容少一类 | 只含三类生成物；手写 `.schema.json` 零出现 |
| `ArchiApiWriteOutcome` | 零变化 | 只增只改不删的写盘语义不变（写盘单点未动） |

### Component: 文案与测试

| 项 | 变化 | 描述 |
|---|---|---|
| 面板冷启动文案 | 改 | 「契约面未启用」→「接口面未启用」（与 `enabled` 的新语义一致） |
| `contract-panel.test.tsx` / `model-info.test.tsx` / `architecture-node.test.tsx` / `use-archi-module.test.ts` | 夹具随动 | `category` 夹具按新成员集收缩；`enabled=false` 用例的 `missing` 仍为 `INDEX.toml` 一条；三路径夹具补「只有一条非空」形态 |

### 模块增量：生成提示文案换指（archi-generator-access-gap）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Component: `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| `full` 模式提示 | 改 | 文案由「生成需开 change（或让左侧会话执行本仓的生成命令）」改为「生成需开 change，或让左侧会话生成」；形态类名与位次不变 |
| 生成按钮 / 二次确认 / 并发禁用 / 重跑检查 | 零改动 | 逐字不变（`incremental` 分支的 `archiApiGenerate` 调用面零变化） |

#### Component: `contract-panel.test.tsx`

| 项 | 变化 | 描述 |
|---|---|---|
| 提示文案断言 | 改 | 断言串逐字改为新文案；`full` 分支零 `archiApiGenerate` 的断言逐字不变 |

### 模块增量：enabled 字段退役（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 命令面薄包装 | `archi_api_check` / `archi_api_check_inner` 出参去 `enabled`；`meta` + 三列字段面与路径归一逐字不变 |
| `crates/core/archi/src/dto.rs` | 出参 DTO | `ArchiApiCheck` 删 `enabled`（五键 → 四键）；`ArchiApiMeta` 与其余 DTO 零改动 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 生成物轴呈现 | 去 `enabled` 分支；冷启动态改由判据轴（`schemaMissing` / `docMissing`）呈现 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 出线清单 | `ArchiApiCheck` 字段面四键；`DTO_TYPES` 清单零增删（`enabled` 是字段不是类型） |

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiCheck.enabled` | 删除 | 出参五键 → 四键；冷启动态由判据轴承担 |
| 「`enabled = false` 仍照跑」 | 改口 | 改为「零 schema 时仍照跑」——`Ok` 与三类差异的计算口径逐字不变，只是不再有一个布尔位描述它 |
| 判定单源与两轴并列 | 零改动 | 两轴（判据轴 / 生成物轴）仍各取一条命令的产物、零重算、零二次 invoke；生成轴的写盘单点与 `archi_api_generate` 契约逐字不变 |

### 模块增量：应生成集两类与冷启动空集（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/diff.rs` | 三列差异 | 应生成集两类；孤儿扫描「`.i.<ext>` 命名判据 + 全仓源文件遍历」；`INDEX.toml` 零枚举 |
| `crates/core/archi/src/api/render.rs` | 应生成集 | 只产 `.i.rs` / `.i.ts` |
| `src-tauri/src/commands/archi/mod.rs` | 命令面 | `archi_api_check` 出参四键不变；`Err` 面文案随结构诊断（`entryOutsidePath` / `duplicatePath`）；`archi_api_check_inner` 的冷启动注释**修正假陈述**：「应生成集只含 `INDEX.toml`」→「应生成集为空 ⇒ 三列全空是正确读数」；「三类差异」一词保留（差异列仍三列） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 呈现 | 上区「两类差异」；删 `enabled = false` 分支与 `INDEX.toml` 冷启动说明；零第二份判据 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx` | 测试面 | 冷启动用例由「`missing = ['INDEX.toml']` 列一条」改为「三列全空 + 下区 `schemaMissing` 计数」；`enabled` / 「接口面未启用」零命中断言保留 |

### API: 出线面（零字段变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiCheck` / `ArchiApiMeta` | 零改动 | 四键 / 两键；字段序不变 |
| `missing` 的语义 | 变化 | 冷启动为空集（不是「索引一条」） |
| `mismatched` / `orphaned` | 语义零改动 | 只含 `.i.rs` / `.i.ts` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 生成交互与模式权限 | 零改动（写要开 change 的同构纪律逐字保留） |
| 面板取数与成本纪律 | 零改动（父级已取报告，面板零新增 invoke） |
| 元素信息面板 | 契约段呈现零改动；`categories` 属接口资产的出线字段，面板暂不渲染 |

### 模块增量：出线返回页与元素面板豁免段（archi-detail-vs-relation-graph-data）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `src/views/architecture/hooks/use-archi-module.ts`（`Desktop.Views.Architecture`） | 取数 hook | 返回类型换 `ArchiModulePage`（`detail` / `slice` / `rollup`）；触发条件、组合键与调用次数（每聚焦恰两次）零改动 |
| `src/views/architecture/components/model-info.tsx`（`Desktop.Views.Architecture`） | 元素信息面板 | 契约段过滤（`finding.element === fqn` / `archi-contract-drawer-empty` 空态）逐字不变；`detail.api` 取路径；`ElementDrawerProps` 加 `exemptKinds` prop |
| `src/views/architecture/components/dashboard/architecture-node.tsx`（`Desktop.Views.Architecture`） | 右栏载荷分发 | 同一 `useArchiModule` 载荷供文档段三路径（`detail.api.contractPath` / `schemaPath` / `generatedPath`）与公共面（`detail.assets.interface`）与关系图分段（`slice` / `rollup`）；零新增 invoke |
| `src/views/architecture/components/architecture-panel.tsx`（`Desktop.Views.Architecture`） | 薄壳取数分发 | `apiFindings` 与本元素过滤结果照旧传给面板；`exemptKinds` 构造保留；零新增 invoke |
| `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts`（`Desktop.GeneratedBindings`） | 绑定再生成 | `archiModule` 返回类型换 `ArchiModulePage`（`detail` / `slice` / `rollup` 嵌套）；`archiRelation` 包装离场；其余命令签名逐字不变 |

### 模块增量：检查异常与屏蔽的异常移入右栏「警告」分段（archi-warnings-tab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `src/views/architecture/components/dashboard/architecture-node.tsx`（`Desktop.Views.Architecture`） | 右栏「警告」分段 | `ContractSection`（本元素判据 `Alert`，零命中不渲内容）与 `ExemptSection`（成对锚点 `exempt` 边 `Alert`，标题 `→ {to} 临时屏蔽（{kinds.join(' / ')}）`；单元素锚点 `element` 条目合并为 `本元素 临时屏蔽（{kinds.join(' / ')}）` 行）自 `model-info.tsx` 迁入，作为 `CardContent` 第四分段 `value="warnings"` 的内容；面板不再渲染契约判据 |
| `src/views/architecture/components/model-info.tsx`（`Desktop.Views.Architecture`） | 元素信息面板 | 仅保留概览与取数错误 `Alert`；入口文档段随本变更删除（`api = none` 的 `doc` 路径行不再渲） |

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 命令面 | `archi_api_check` 出参 `{ meta, unformatted, orphaned }`；新增 `archi_api_format` / `archi_api_format_inner`（`check_root` → `api::format::plans` → `write_artifacts` → 错误映射）；`archi_api_generate` 退役；命令层零领域规则 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 两轴呈现 | 上区两列（`unformatted` / `orphaned`）+ 下区 `category` 八组 chip（`protocol` 新组、`api` 换名、`constructor` 零命中）；「整理格式」交互（二次确认 / 重跑检查 / 并发禁用 / 模式权限） |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 面板载荷 | props `schemaPath` / `generatedPath` 合成一个 `apiPath`；`SummaryLayer` 随 `categories` 去留（`categories` 删则一并删）；四数组仍展示 |
| `packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx` | 条目抽屉 | 删「属性 / 签名」页签（`interface-detail.ts` 退役）；「类型代码」改读 `apiPath`（`interface-snippet.ts` native pattern：op 在 `pub trait Ops` 块内找 `fn <name>(` + `///` 块）；「被引用」保留 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | 右栏文档分段 | `docFilesOf` 的 `schemaPath` → `apiPath`、`generatedPath` 分支删 |
| `packages/desktop/src/views/architecture/lib/interface-detail.ts` + test | **退役** | 整件删除（`JSON.parse` schema 的第二解析面随 schema 退役）；`interface-detail.test.ts` 同退 |
| `packages/desktop/src/views/architecture/lib/interface-snippet.ts` + test | 保留改造 | `declarationPatterns` 按 native 重写（Rust op 在 `pub trait Ops` 块内；TS `export declare`；`functionAlias` / `candidateNames` 的旧伴生名 `<C>Protocol` / `<C>Constructor` / `<F>` 退役） |
| `packages/desktop/src/views/architecture/lib/surface-items.ts` + test | 保留 | 仍读四数组（`ops` / `classes` / `types` / `reexports`）；`categories` 随删 |
| `packages/desktop/src/views/architecture/hooks/use-archi-api-check.ts`（既有 hook） | 取数面 | 返回 `ArchiApiCheck` 新形状（`meta` / `unformatted` / `orphaned`）；触发纪律（三触发 / 模式未选零 invoke / 失败清旧数据）逐字不变 |
| `desktop-archi-api` / `desktop-ipc-type-bindings` | 上游面（同批引） | `format::artifact_check` / `protocol_addresses` / `ArchiApiCheck` 新形状 / `archiApiFormat` 包装 |
