# desktop-workspace-store Specification

## Purpose

定义 workspace 注册表与 agent 运行记录的 native_db 本地持久化契约：全局库与 workspace 库双库布局、Store 打开（含 legacy redb 一次性迁移）与命令面、canonical path 作 key 的 upsert 语义、记录模型与清单排序、change 流程状态四模型与 change 域操作面、native_db 类型边界与单进程约束。

## Requirements

### Requirement: Store 打开与命令面

store crate SHALL 暴露 `Store::open(path: &Path)` 打开（不存在则创建）native_db 数据库文件；db 路径 MUST NOT 在 store crate 内解析（home_dir 依赖 Tauri 上下文），SHALL 由 desktop-app 解析后注入。打开流程 SHALL 先探测文件格式：既有 legacy redb 手写表格式 SHALL 按本能力「legacy redb 库一次性迁移」requirement 自动迁移后以 native_db 打开。store SHALL 提供同步操作面（native_db 构建于 redb 之上，事务/ACID 语义不变，同步调用，无需 async）：

- `add_workspace(root) -> WorkspaceRecord`：canonicalize + upsert
- `list_workspaces() -> Vec<WorkspaceRecord>`：默认序（模型主键 canonical root 自然序升序）
- `remove_workspace(root)`：按 canonical key 删除
- 记录信封查询（`list_models` / `scan`，见「记录信封 API」requirement）

agent 会话域操作（会话建立 / 密封追加 / 轮统计收尾 / 会话查询与对账）按 desktop-agent-execution 能力 spec 演进为 write-through 原子操作面，落库载体随会话化平移（见「SessionRecord 模型与会话转录单表」）。MUST NOT 提供「按打开时间刷新/排序」类操作（`touch_workspace` 已移除：sidebar 清单顺序与使用时间无关，不因打开/切换而重排）。

#### Scenario: tempdir 全链路

- **WHEN** 在临时目录打开 Store 依次执行 add / list / remove，并重开同一 db 文件
- **THEN** 各操作返回预期结果，且重开后记录状态与操作结果一致

#### Scenario: db 路径注入

- **WHEN** 审查 store crate 源码
- **THEN** 无 app data 目录解析逻辑，db 文件路径完全来自 `Store::open` 入参

#### Scenario: legacy 格式自动迁移

- **WHEN** `Store::open` 打开一个 legacy redb 手写表格式的存量 db 文件
- **THEN** 迁移自动完成后以 native_db 打开，数据经迁移保留，调用方无感知

### Requirement: canonical path 作 key 的 upsert 语义

WorkspaceRecord 模型 SHALL 以 canonical root path 为 primary key，value SHALL 为记录经 native_model 编码（编码后端由 design 定夺）。`add_workspace` SHALL 即 upsert：同一目录重复添加 MUST NOT 产生第二条记录，原记录 SHALL 原样返回（`added_at` 保留首添值，MUST NOT 刷新任何时间戳）。目录移动 SHALL 视为删旧加新的两次用户操作，store MUST NOT 追踪路径身份连续性（将来需要时再迁 u64 id 方案）。Windows 路径的 canonicalize 口径（UNC `\\?\` 前缀处理、大小写不敏感归一化）SHALL 固定为单一策略并全链路一致：存库 key、去重比较、remove 命中、前端展示同源。

#### Scenario: 等价路径去重

- **WHEN** 对同一目录先后两次 `add_workspace`（路径存在大小写或尾部分隔符等书写差异）
- **THEN** 清单中仅一条记录，第二次调用原样返回首添记录（`added_at` 保留首添值）

#### Scenario: canonical 口径全链路一致

- **WHEN** `add_workspace` 后再以等价路径执行 `remove_workspace`
- **THEN** 命中同一条记录，不产生孤儿条目

### Requirement: WorkspaceRecord 模型与清单排序

`WorkspaceRecord` SHALL 含 `root`（canonical 完整路径）、`name`（目录名最后一段，展示用）、`added_at` 三字段。`list_workspaces` SHALL 按表主键（canonical root）自然序升序返回（默认序）：顺序与添加/打开时间无关、稳定可复现，清单呈现 MUST NOT 因使用而重排。存量库记录中的历史 `lastOpenedAt` 字段在解码时 SHALL 被忽略（serde 默认忽略未知字段），无需数据迁移。

#### Scenario: 默认序与添加顺序无关

- **WHEN** 乱序 add 多个 workspace（如 gamma → alpha → beta）后调用 `list_workspaces`
- **THEN** 返回顺序恒为 canonical root 字典序升序（alpha、beta、gamma），两次调用顺序一致

#### Scenario: name 取目录名最后一段

- **WHEN** `add_workspace("D:\\work\\my-project")`
- **THEN** 记录 `name` 为 `my-project`，`root` 保留完整路径

### Requirement: native_db 类型不泄漏与模型版本治理

store 公共 API SHALL 只暴露自有类型（`WorkspaceRecord` / `AgentRunRecord` / `AgentEventRecord` / `RecordEnvelope` 等）；native_db 与 native_model 类型（`native_db::Database`、`native_model` 派生类型等）MUST NOT 出现在 store 公共签名、desktop-app 命令签名与前端 DTO；legacy 期的 redb 依赖仅限迁移模块内部使用，MUST NOT 出现在迁移模块之外的公共签名。`schema_version` 手工轮账 SHALL 退役：META 表（`user_meta`）随 legacy 迁移删除，模型 shape 演进的版本治理 SHALL 交由 native_model 的类型版本机制承担。db 文件归属（user db，app data dir）SHALL 承载数据维度语义（见 desktop-data-dimensions）。

#### Scenario: 公共 API 无 native_db 类型

- **WHEN** 扫描 store 公共 API、desktop-app 命令签名与前端 `types/dto`
- **THEN** 无任何 native_db / native_model 类型出现，前端 DTO 字段与 store 自有类型一一对应

#### Scenario: schema_version 轮账退役

- **WHEN** 审查 store 源码与迁移后的新格式库
- **THEN** 无 `user_meta` 表与 `schema_version` 写入/校验代码，模型版本经 native_model 版本机制治理

### Requirement: SessionRecord 模型与会话转录单表

store SHALL 以新模型 `SessionRecord`（workspace 维度，落所属 workspace 的独立 db 文件，native_model 分配新 id）承载 agent 会话一等公民：

- `id`：core 铸的会话 id（字符串主键；native_db 对字符串主键的支撑度由 design spike 核实，不支持则退合成数值 id + 会话 id 唯一二级索引，查询形态不变）
- `engine_session_id`：引擎侧标识（双 id 映射的落库半边——**留痕语义**：「这轮落在哪个引擎侧会话」的引擎中立观测/考古事实，每轮随 TurnDone 上报、sdk 每轮铸造；CLI 租户的 claude session id 为历史值）。续会话寻址 SHALL 以会话 id + 全史转录重建为准，MUST NOT 以引擎句柄缺失阻断续会话（寻址硬门槛随 retire-cli-engine 退役）
- `config_snapshot`：装配配置快照（engine / model / 权限档 / **实例外键 `agent_instance_id`**）——SHALL 存快照而非跨库引用（`AgentInstanceRecord` 在全局库、session 在 workspace 库，store 惯例禁跨库引用；实例改名/删除不伤历史会话）。`agent_instance_id: Option<i64>` 为装配时点实例 id 的快照复制值（显式关联键，多 agent 时代的会话↔实例过滤/聚合锚；MUST NOT 引申为跨库 join 或存在性约束）；`engine` 字段保留为历史事实（CLI 租户退役不删字段）
- `source` / `source_ref`：来源归属（`debug` | `explore` | …，缺省 `debug`；explore 指向 `ExploreRecord` 主键）——provenance 持久记录面（后端仍用于来源圈定与 explore 记录级联删除）；前端 SHALL NOT 经 `source_ref` 反查会话（会话寻址与重放走 `sessionId` 直查，见 desktop-agent-execution「session_detail 单查面」）
- `created_at` / `updated_at`（UTC unix 毫秒，同既有时间戳口径）

字段面演进 SHALL 经 native_model 版本链原地升级（`SessionRecord` `version = 2, from = SessionRecordV1`，旧快照 `agent_instance_id` 读出 `None`、其余字段原样；降级半边以缺省占位——只保升级语义真实性），MUST NOT 手工迁移步骤或 legacy 迁移层（`AgentProviderRecordV1→V2`、`ExploreRecord` 三连、`AgentRunRecordV3→V4` 等 6 处先例同模式）。

会话数据 SHALL 收敛为「转录单表 + 轮统计行」：密封事件**直挂 session**（单表，承载模型与键位见「类型化事件模型 AgentEventRecord」）；run 退化为**轮统计行**（每轮一行，挂 session 外键，字段面为 TurnDone 统计口径与时间戳），MUST NOT 再以「单 run 事件 + 链指针」承载会话历史。会话模型 SHALL 随记录信封 API（`list_models` / `scan`）零改动可浏览。

#### Scenario: 会话回环读写

- **WHEN** 建立会话（含 config_snapshot 与来源归属）、追加密封转录与轮统计行后重开同一 db 文件查询
- **THEN** 会话记录、转录与统计行与写入一致（含双 id 映射与时间戳原值）

#### Scenario: 配置快照隔离

- **WHEN** 某会话建立后，其来源 agent 实例在全局库被改名或删除
- **THEN** 会话记录与 config_snapshot 原样可读（快照非引用），历史会话不受影响

#### Scenario: 转录挂 session 与轮统计行

- **WHEN** 审查一个三轮会话的落库形态
- **THEN** 密封事件以 session 为键成单表全史，轮统计行恰三行且各挂该 session，无「按 run 圈定事件」的旧形态残留

#### Scenario: 版本链升级读兼容

- **WHEN** 以新版本打开含 v1 `SessionRecord` 行的存量 workspace 库
- **THEN** 记录经 native_model 版本机制自动升级读出（`config_snapshot.agent_instance_id` 为 `None`、其余字段原样），新写行携 `agent_instance_id`；无手工迁移步骤、无 legacy 迁移层

#### Scenario: 存量库 additive 打开

- **WHEN** 在含存量 workspace 域记录的 workspace 库上以新版本打开
- **THEN** 打开成功，存量记录原样可读，`SessionRecord` 可立即写入读出；store 无迁移代码路径（存量数据处置口径见提案待决问题）

### Requirement: 类型化事件模型 AgentEventRecord

store SHALL 以包装建模类型化 agent 会话事件：包装 struct（承载模型沿 `AgentEventRecord` 形态或按会话化更名，由 design 定稿）打 native_db derive，嵌装 `agent::AgentEvent` 纯类型作载荷（**密封事件 only**：`MessageDelta` 永不落库）；core `agent` 类型 SHALL 保持 derive-free（native_db/native_model derive 与版本治理全部留在 infra 侧）。会话化后主键 SHALL 以 **session 为圈定单位**（转录单表：session id + seq 的复合键——形态由 design spike 验证 native_db 支持度，不支持则退合成键并以 session id 二级索引保查询形态）；轮统计行（run）与转录的归属经 session 外键关联。会话化演进中既有事件行的处置（随零迁移冷启动废弃，或演进挂接）由 design 裁定（提案待决问题）；挂接路径下解不出为密封 `AgentEvent` 的事件行 SHALL 包成 `AgentEventKind::Raw` 落库（`event_type` 与原文完整保留），MUST NOT 丢弃或迁移失败。

#### Scenario: 嵌装载荷读写回环

- **WHEN** 以含 Message / SystemNotice / Raw 变体的密封 `AgentEvent` 序列按 session 写入后读出
- **THEN** 读出记录与写入内容一致（含 `seq` / `timestamp_ms` 与变体载荷），事件按 seq 有序可重放且同会话全史连续

#### Scenario: delta 零落库

- **WHEN** 以含 `MessageDelta` 的事件序列尝试走 store sink
- **THEN** sink 拒绝/忽略 delta（不产生记录），仅密封事件落库——store 中不存在任何 delta 行

#### Scenario: core 保持 derive-free

- **WHEN** 审查 `crates/core/agent` 源码与其 Cargo.toml
- **THEN** 无 native_db / native_model derive 与依赖，`AgentEvent` 等类型未为落库目的改动

### Requirement: legacy redb 库一次性迁移

`Store::open` SHALL 在探测到 legacy redb 手写表格式（`user_workspaces` / `user_agent_runs` / `user_agent_run_events` / `user_meta`）时执行一次性迁移：以 read_only 打开旧文件逐表读出 → 事务内写入 native_db 库（事件行解不出落 `Raw`，见「类型化事件模型 AgentEventRecord」）→ 迁移成功后旧文件 SHALL 改名留档（`.bak` 后缀），MUST NOT 删除。迁移 SHALL 原子（单事务或等价机制），失败时旧文件保持原样、打开流程报错。迁移期 store SHALL 同时保留 redb 直依赖（读旧）与 native_db（写新）；该双依赖为过渡态，迁移稳定一个版本后 SHALL 由后续变更收掉 redb。

#### Scenario: 首启自动迁移数据完整

- **WHEN** 以含 workspace / agent run / 事件记录的 legacy fixture 库启动 `Store::open`
- **THEN** 全部记录出现在新库且字段一致（含 `added_at` 等时间戳原值），后续 `list_workspaces` / run 重放与迁移前行为一致

#### Scenario: 损坏行零丢失

- **WHEN** legacy `user_agent_run_events` 中存在解不出的行
- **THEN** 该行以 `Raw` 兜底落库，其余行正常迁移，迁移整体成功

#### Scenario: 旧文件留档

- **WHEN** 迁移成功完成
- **THEN** 原 db 文件以 `.bak` 改名存在于原目录，新库在原路径以 native_db 格式打开

#### Scenario: 迁移失败不破坏旧库

- **WHEN** 迁移过程中发生错误（读旧失败 / 写新失败）
- **THEN** 旧文件保持原样未被改名或截断，`Store::open` 返回错误

### Requirement: 记录信封 API

store SHALL 暴露只读的通用记录信封 API 穿透模型层类型壁垒：

- `list_models() -> Vec<ModelInfo{ name, count }>`：已注册模型清单与记录计数
- `scan(model, offset, limit) -> RecordsPage{ records: Vec<RecordEnvelope{ key: Value, value: Value }>, total: u64 }`：按模型分页扫描并随页返回分页元数据——`records` 为区间记录信封（`key` / `value` 以 JSON Value 呈现），`total` 为该模型全量计数（与 `records` 同一读事务快照）

native_db 类型 MUST NOT 越信封（信封值经 serde_json 编解码）；API SHALL 只读，MUST NOT 提供写操作。新注册的模型 SHALL 无需改动信封 API 即可被清单与扫描覆盖（查看器零模型特定代码）。

#### Scenario: 新模型零代码可浏览

- **WHEN** store 新增一个模型注册后调用 `list_models` 与 `scan`
- **THEN** 新模型出现在清单（含计数）且可分页扫描，信封 API 与查看器代码均无改动

#### Scenario: 分页扫描

- **WHEN** 对任一模型以 `scan(model, offset, limit)` 分页请求
- **THEN** 返回分页信封：对应区间的记录信封（key/value 为 JSON Value）+ `total` 全量计数（同读事务快照），翻页拼接覆盖全量且不重不漏

#### Scenario: 信封 API 只读

- **WHEN** 审查 store 公共 API 与 db 轨道命令
- **THEN** 信封面仅有 list_models / scan 读操作，无任何写入口

### Requirement: 单进程约束显式化

redb 面向单进程嵌入场景，双开（如 dev 与已装正式版指向同一 db 文件）SHALL 列为已知约束：store MUST NOT 自行实现跨进程锁兜底；进程单实例治理（tauri-plugin-single-instance 等）SHALL 不进本变更范围；该约束 SHALL 以代码注释或 crate 文档显式声明。

#### Scenario: 约束声明可见

- **WHEN** 审查 store crate 文档或代码注释
- **THEN** 单进程模型与双开风险被显式说明，且无自研跨进程锁代码

### Requirement: ExploreRecord 模型与 explore 清单操作面

store SHALL 以 `ExploreRecord` 模型承载 explore 清单条目与 agent 会话绑定。字段面 SHALL 含：独立主键 `id`（写事务内 max+1 分配）、`root`（workspace 归属，canonical 口径与 `WorkspaceRecord` 一致）、`name`（笔记文件 stem 寻址键，kebab-case 口径）、`title`（人类可读标题，恒非空——创建与升级默认 = name（占位建档 = 临时标题，见操作面），agent 产出标题经 `set_explore_title` 回填覆盖）、`workflow_type`（工作流类型，合法值 `requirement` | `test-only`——创建与升级默认 = `requirement`，agent 推算类型经 `set_explore_workflow_type` 回填覆盖）、`promoted_to`（`Option<String>`，指向已 promote 的 **change id** 身份锚，None = 草稿态）、`session_id`（`Option<String>`，归属 agent 会话 id——建档同事务预建空会话并回写；存量记录经 `ensure_explore_session` 归位补齐。前端据此以 `session_detail` 直查重放，取代 `source_ref` 反查）、`created_at` / `updated_at`（UTC unix 毫秒，同既有时间戳口径）。维度声明：`ExploreRecord` 归 **workspace 维度**（workspace 数据分离裁定，落所属 workspace 的独立 db 文件，见 desktop-data-dimensions），内容唯一真源在磁盘 `explore.md`（workspace repo），数据三分——记录（workspace 库）/ 内容（磁盘）/ 对话（同 workspace 库的会话转录 + 轮统计行）。

`ExploreRecord` SHALL 经 native_model 版本升级（v1→v2 decode-only：`from = ExploreRecordV1`，旧记录自动升级读出 `title = name`、`promoted_to = None`；v2→v3 decode-only：`from = ExploreRecordV2`，旧记录自动升级读出 `workflow_type = "requirement"`；v3→v4 decode-only：`from = ExploreRecordV3`，旧记录自动升级读出 `session_id = None`——AgentProviderRecord / ChangeRecord 加字段先例同模式）原地演进，MUST NOT 手工迁移步骤或 legacy 迁移层；存量库 SHALL additive 打开。`name` 校验 SHALL 升级为 kebab-case（等价 `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`、长度 ≤ 128，与写面 `create` 同口径；store 自持校验，MUST NOT 依赖 workflow）——`create_explore_record` / `rename_explore_record` 的非法名称 / 目标名校验均升级。

store SHALL 提供 explore 清单操作面：`list_explore_records(root)`（按 root 过滤）、`create_explore_record(root, name: Option<&str>)`（`Some` 走既有显式名建档——导入绑定路径，`title` 默认 = name；`None` SHALL 同事务生成占位名与临时标题：占位名 = `draft-<epoch-millis 毫秒串>`（kebab 合法——首段字母、次段数字），生成撞名（同毫秒并发或既有同名记录）SHALL 以写事务内**单调 +1** 兜底重试（MUST NOT 依赖事务外时钟推进）；临时标题由同一时间戳派生为 `<yyyy-MM-dd HH:mm:ss>-分析中`（纯展示装饰，后续经 `set_explore_title` 回填覆盖）；占位建档 MUST NOT 触磁盘——store 层零文件操作不变，占位名从未落盘。占位前缀 `draft-` SHALL 为「未定名」判别口径（promote 门禁与前端 stance 分形消费），字面钉死共享）、`delete_explore_record`（删记录 MUST NOT 触碰磁盘文件；记录名下的**会话及其转录与轮统计行** SHALL 随记录**同事务级联删除**——按**记录 `session_id` 指针**圈定（固定锚：指针指向的那条会话即该记录全部对话，`source_ref` 缺席不豁免）；另留 `source_ref` 归属兜底（同记录 id），拾取指针空缺 / 悬空的存量残留，两路取并集。id 为幸存行上 max+1 的可复用计数，级联清理是悬空引用不被复用 id 错挂的引用完整性保证；MUST NOT 波及 debug 来源或其他 `source_ref` 的会话）。store SHALL 新增 `set_explore_title(root, name, title)`（in-place 写 `title` 并刷新 `updated_at`；`title` 空白 → `Err`）、`set_explore_workflow_type(root, name, workflow_type)`（in-place 写 `workflow_type` 并刷新 `updated_at`；非法值 → `Err`）与 `mark_explore_promoted(root, name, change_id)`（in-place 写 `promoted_to = Some(change_id)` 并刷新 `updated_at`；已 promoted → `Err`）三个操作面。`rename_explore_record` 语义不变（in-place 改名保主键 → 保 `session_id` 指针与会话链）——引擎侧定名工具（desktop-agent-execution「会话级工具面注入与 explore 笔记工具」的 `create_explore_note`）与会话外手动改名共用此操作。孤儿语义 SHALL 为：磁盘文件被删记录保留（不自动清理，预览空态、下次落盘重建——文件是记录的可丢弃投影）；promote 后记录保留（`promoted_to` 打标，MUST NOT 删记录，会话链保留）。新模型 SHALL 随既有记录信封 API（`list_models` / `scan`）零改动可浏览。级联删除与会话还原 SHALL 天然收敛于同一 workspace 库实例内（记录与会话同库，无跨库引用）。

#### Scenario: 清单按 root 过滤

- **WHEN** store 中存在归属 workspace A 与 B 的 `ExploreRecord`，以 A 的 root 调用 `list_explore_records`
- **THEN** 仅返回归属 A 的记录，两次调用顺序稳定

#### Scenario: 身份与文件名解耦

- **WHEN** 某 `ExploreRecord` 绑定的文件被改名为 `new-name.md`
- **THEN** 记录主键不变、会话绑定不破；记录更新文件关联后重新可读

#### Scenario: 孤儿保留

- **WHEN** 某 `ExploreRecord` 绑定的磁盘文件被外部删除
- **THEN** 记录仍在清单中；经 `delete_explore_record` 删除记录后磁盘不受影响（文件本已不存在则无操作）

#### Scenario: 删除级联清会话且 id 复用不错链

- **WHEN** 某 `ExploreRecord`（id=N）名下已有会话（含转录与轮统计行；`source_ref` 可缺席——前端发起会话恒不传），执行 `delete_explore_record` 后再新建记录（幸存行 max+1 复用 id=N）
- **THEN** 被删记录名下会话及其转录/统计行已同事务消失（按记录 `session_id` **指针**圈定，`source_ref` 缺席不豁免），新记录名下会话还原为空（`session_id` 空缺，不捞旧聊天）；debug 来源及指向其他记录 id 的会话原样存活

#### Scenario: 信封 API 零改动覆盖

- **WHEN** `SessionRecord` 注册后调用 `list_models` 与 `scan`
- **THEN** 新模型出现在清单（含计数）且可分页扫描，信封 API 与 DB 查看器代码无改动

#### Scenario: workspace 库落位隔离

- **WHEN** 审查 explore 记录与会话的落盘位置
- **THEN** 记录与名下会话转录/统计行位于所属 workspace 的独立 db 文件，全局库与 workspace repo 内无此类数据

#### Scenario: 存量 v1 记录 decode-only 升级

- **WHEN** 打开含 v1 形态 `ExploreRecord`（无 `title` / `promoted_to` / `workflow_type` / `session_id`）的存量 workspace 库并查询
- **THEN** 记录经 native_model 版本机制自动升级可读，`title` 读出 = `name`、`promoted_to` 读出 `None`、`workflow_type` 读出 `"requirement"`、`session_id` 读出 `None`，无手工迁移步骤、无 legacy 迁移层；新建档记录四字段按写入回读一致

#### Scenario: 存量 v2 记录 workflow_type decode-only 升级

- **WHEN** 打开含 v2 形态 `ExploreRecord`（无 `workflow_type`）的存量 workspace 库并查询
- **THEN** 记录经 native_model 版本机制自动升级可读，`workflow_type` 读出 `"requirement"`（默认），`title` / `promoted_to` 原值不变，无手工迁移步骤

#### Scenario: 存量 v3 记录 session_id decode-only 升级

- **WHEN** 打开含 v3 形态 `ExploreRecord`（无 `session_id`）的存量 workspace 库并查询
- **THEN** 记录经 native_model 版本机制自动升级可读，`session_id` 读出 `None`（缺列默认），`title` / `workflow_type` / `promoted_to` 原值不变，无手工迁移步骤

#### Scenario: session_id 归位与直查重放

- **WHEN** 建档 explore（同事务预建空会话并回写 `session_id`）后发起 agent 会话并完成，随后重开库查询
- **THEN** 记录 `session_id` 为最近一次会话 id、`updated_at` 已刷新，`id` / `root` / `name` / `title` / `promoted_to` 不变；前端以该 `session_id` 经 `session_detail` 直查重放（不再经 `source_ref` 反查）

#### Scenario: 名称校验升级为 kebab-case

- **WHEN** 分别以 `"My Feature"`（大写与空格）、`"my_new"`（下划线）、`"1abc"`（前导数字）调用 `create_explore_record` 或 `rename_explore_record`
- **THEN** 均返回显式 `Err`，库内记录数量与内容零变化；合法 kebab（如 `api-retry`）照常成功

#### Scenario: title 回填与 promote 打标

- **WHEN** 对已建档 explore 分别调用 `set_explore_title(root, name, "API 重试调研")` 与 `mark_explore_promoted(root, name, "change-uuid")` 后重开库查询
- **THEN** `title` 与 `promoted_to` 逐字一致，`updated_at` 已刷新，`id` / `root` / `name` / `created_at` 不变；空白 title 与已 promoted 的再次打标均返回 `Err`

#### Scenario: workflow_type 回填

- **WHEN** 对已建档 explore 调用 `set_explore_workflow_type(root, name, "test-only")` 后重开库查询
- **THEN** `workflow_type` 读出 `"test-only"`、`updated_at` 已刷新，`id` / `root` / `name` / `title` / `created_at` / `promoted_to` 不变；非法值（如 `"bug-fix"`）返回 `Err`、库内零变化

#### Scenario: 占位建档（None 入参）

- **WHEN** 以 `name = None` 调用 `create_explore_record(root)`
- **THEN** 返回记录 `name` 匹配 `draft-<毫秒串>`（kebab 合法）、`title` 为同一时间戳派生的 `<yyyy-MM-dd HH:mm:ss>-分析中`、`session_id` 已预建回写、`workflow_type = "requirement"`；库外零文件操作（`.dev-team/explores/` 不出现任何新文件）；以 `name = Some("api-retry")` 建档仍走既有路径（`title = "api-retry"`）

#### Scenario: 占位名撞名单调兜底

- **WHEN** 同一毫秒内两次以 `name = None` 建档（或占位名撞既有同名记录）
- **THEN** 两次均成功且占位名互异（第二次经写事务内单调 +1 兜底），无「记录已存在」错误逃逸、无事务外时钟依赖

### Requirement: AgentRunRecord 来源归属与 resume 链字段

会话一等公民落地后，`AgentRunRecord` SHALL 退化为**轮统计行**（挂 session 外键；字段面 = TurnDone 统计口径 + 起止时间戳 + 状态），以 native_model 版本机制原地演进：

- 来源归属主平移：`source` / `source_ref` 的圈定主归属移至 `SessionRecord`（会话级来源，见「SessionRecord 模型与会话转录单表」）；轮统计行 SHALL 携所属 session 引用，其自身 `source` 系字段随会话化退役或保留为冗余投影由 design 定稿；
- 链指针语义取代：`parent_run_id` 的 resume 链指针语义由**会话归属**取代（同 session 的轮序列即链；`started_at` 有序），是否保留为轮序指针由 design 定稿。

既有记录 SHALL 经 native_model 版本机制自动升级读取（无会话归属的历史 run 行按缺省处置——处置策略随存量数据裁定落 design），MUST NOT 要求手工迁移或引入 legacy 迁移层。单链还原 SHALL 收敛为会话转录重放（store 查询单点），MUST NOT 由多个前端 hook 各自按 run 事件拼链。

#### Scenario: 既有记录自动升级

- **WHEN** 打开含会话化前形态 `AgentRunRecord` 的存量库并查询
- **THEN** 记录经 native_model 版本机制自动升级可读，无手工迁移步骤、无 legacy 迁移层（处置策略见 design 裁定）

#### Scenario: 会话归属还原

- **WHEN** 某 explore 会话含三轮（三行轮统计行同属一个 session）
- **THEN** 按会话归属（source + source_ref → session）查询返回该会话及其三轮统计行（发起顺序排列），转录重放给出全史；前端另以记录回写的 `session_id` 经 `session_detail` 直查同一会话

#### Scenario: 事件重放走会话转录

- **WHEN** 对会话化后的任一会话调用转录重放
- **THEN** 密封事件序列完整（seq 升序），不再经 run 事件表拼链

### Requirement: 会话查询与对账 API

store SHALL 经 workspace 库实例提供会话域查询面（core 查询契约的 infra 实现与命令面直查的共用底座）：

- **会话清单**：按 root（实例即上下文）与来源（`source` / `source_ref`）过滤，排序稳定可复现；每会话附聚合统计——轮数、累计墙钟、累计 token（输入 / 输出 / 缓存读取 / 缓存写入，缓存两项为 `TurnDone.usage` 鸭子键求和）**从轮统计行现算**，MUST NOT 维护累计列；统计字段缺席合法（缺省 `None`，降级不违约）。清单查询 SHALL 支持 `offset` / `limit` 分页并随页返回 `SessionPage { sessions, total }`（`total` 为过滤集全量计数；越界 `offset` 空页恒 `total`；`limit` 超上限截断）；聚合统计仅对返回页会话现算
- **会话转录重放**：按会话返回全史密封事件（seq 有序），MUST NOT 要求运行进程存活
- **对账纠偏重导**：SHALL 为显式调用入口（core 查询路径或维护命令触发）——从转录重建统计/索引作误差校正，非主路径；MUST NOT 隐式挂在读路径，MUST NOT 提供绕过 write-through 的常规写入口

#### Scenario: 清单过滤与统计现算

- **WHEN** 某 workspace 库含 debug 与 explore 两来源会话（各若干轮）后按来源查询清单
- **THEN** 仅返回对应来源会话，聚合统计（轮数/累计墙钟/累计 token）与轮统计行现算一致；无 token 口径的轮按缺省计（不报错）

#### Scenario: 转录重放全史

- **WHEN** 对一个三轮会话调用转录重放
- **THEN** 返回三轮全部密封事件（seq 升序、无 delta 记录），应用重启后结果一致

#### Scenario: 对账纠偏收敛

- **WHEN** 轮统计行与转录可重算口径出现偏差后触发对账重导
- **THEN** 统计/索引从转录重建收敛，重导不改动密封转录本身（转录不可变）

### Requirement: AgentRunRecord 状态字段类型化

`AgentRunRecord` 的 `env` / `permission_mode` / `status` 三字段 SHALL 类型化为 core/agent 枚举（`AgentEnvMode` / `AgentPermissionMode` / 新增 `AgentRunStatus`），MUST NOT 再以 `String` 承载受控值域；「受控字符串」模型约定（store 不引本地枚举）SHALL 退役。`AgentRunStatus` SHALL 定义于 `crates/core/agent`（与既有两枚举同列），变体为 `Running` / `Completed` / `Failed` / `Stopped` / `Interrupted`（camelCase serde rename 与现值域逐字一致；`Interrupted` 为**末位追加**——落库 bincode 变体索引只增不改，旧行解码值不变，零版本递增、零迁移）。`Interrupted` 的语义 SHALL 与 change run 域 `RunStatus::Interrupted` 同义：轮因桌面进程中断而客观终止；该值 SHALL 只由启动标定写入（见「agent 轮启动标定与 running 残留终结」），运行期写路径（轮收口 / 陈旧轮清理）MUST NOT 产生。

serde camelCase 线格式 SHALL 与枚举化前逐字不变（unit variant + `rename_all = "camelCase"`：`AcceptEdits` → `"acceptEdits"` 等）；落库编码形态若因枚举化变化（bincode 的 String 长度前缀与变体索引不等价，变化必然发生），SHALL 经 native_model 版本机制原地演进（`AgentRunRecord` 版本递增，`from` 枚举化前旧形态自动升级），MUST NOT 引入手工迁移步骤或 legacy 迁移层。枚举化前 SHALL 先完成存量库三字段值域扫描，确认无野值；转换遇野值的处理策略（报错 vs 兜底）由 design 定夺。`source` / `source_ref` SHALL 保持 `String`（两侧均为 string，不构成类型降级；收紧另开 change）。

落库写入路径 MUST NOT 再经 `as_str().to_owned()` 字符串降级（直写枚举）；`as_str` 的「与 serde 线格式一致」双轨口径 SHALL 退役。CLI flag 组装等真需字符串值处 SHALL 经单一来源取得，取值行为不变（design 定夺实现形态）。

#### Scenario: 线格式逐字不变

- **WHEN** 对枚举化后的 `AgentRunRecord` 做 serde JSON 序列化并与枚举化前值域比对
- **THEN** `env` / `permission_mode` / `status` 输出逐字一致（`"default"` / `"acceptEdits"` / `"running"` 等），IPC 与前端所见值域不变

#### Scenario: 存量记录自动升级

- **WHEN** 打开含枚举化前形态 `AgentRunRecord` 的存量库并重放历史 run
- **THEN** 记录经 native_model 版本机制自动升级可读，三字段值域正确还原，无手工迁移步骤、无 legacy 迁移层

#### Scenario: 存量值域扫描先行

- **WHEN** 执行枚举化落地
- **THEN** 存量库 `env` / `permission_mode` / `status` 三字段值域扫描先行完成并确认无野值，扫描结论留档

#### Scenario: 写入不再字符串降级

- **WHEN** 审查 run begin / finish 的落库写入路径
- **THEN** 三字段直写枚举，无 `as_str().to_owned()` 降级；`STATUS_RUNNING` 等裸字符串常量随之退役

#### Scenario: 前端 union 不降级

- **WHEN** 审查生成物中 `AgentRunRecord` 的 `status` / `env` / `permissionMode` 类型
- **THEN** 为字面量 union（`'running' | 'completed' | 'failed' | 'stopped' | 'interrupted'` 等），非 `string`——Rust 枚举成为单一事实源，TS 侧类型强度不降

#### Scenario: interrupted 值域往返与旧行解码

- **WHEN** 把一个 `status = Interrupted` 的轮统计行写入库再读出，并对一条中断值引入前落库的旧行（`status` 取既有四值之一）解码
- **THEN** 线格式为 `"interrupted"`、往返后枚举值不变；旧行解码得值与原四值逐一相同（变体索引不位移），无版本递增、无迁移步骤

### Requirement: 全局库与 workspace 库双库布局

store SHALL 按数据维度拆分落盘载体为两组 db 文件：**全局库**注册 user 维度模型组（`WorkspaceRecord` 与 agent 管理两记录 `AgentProviderRecord` / `AgentInstanceRecord`，见「AgentProviderRecord 与 AgentInstanceRecord 模型与管理操作面」；通知收件箱 `NotificationRecord`，见 desktop-notification-hub「收件箱持久化与命令面」；通知渠道配置 `NotificationChannelRecord`，见 desktop-notification-hub「通知渠道配置与命令面」；另有 `AgentInstanceRecordV1` 仅作 v1 → v2 迁移源注册，不是查询面模型）；**workspace 库**按 workspace 分立、每 workspace 恰一个独立 db 文件，注册 `AgentRunRecord`（轮统计行）/ 事件记录（会话转录）/ `ExploreRecord` / `SessionRecord` / `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord` 八个既有 workspace 维度模型（change 流程状态四模型见「ChangeRecord 状态模型组与 change 域操作面」与 desktop-change-state-store）+ `WorkspaceDefaultAgentRecord`（工作区默认 agent 选择，见「workspace 默认 agent 选择记录与操作面」）。全局库 SHALL 位于**数据根**（prod 构建 `<home>/.dev-team`；dev 构建 `<home>/.dev-team/dev`——判别与解析见 desktop-build-modes「数据根三分优先级与路径校验」与「构建模式判别源单点」）并启用与旧单库不同的新文件名；workspace 库 SHALL 位于数据根下 `workspaces/` 子树。store 侧对本分裂零改动：根一分裂，全局库、`workspaces/` 子树与引擎日志 `logs/` 三者自动随根分裂。任一库的模型归属 MUST NOT 混注：workspace 域模型 MUST NOT 出现在全局库注册清单，user 维度模型 MUST NOT 出现在 workspace 库注册清单（维度语义由 db 文件归属承载，见 desktop-data-dimensions）。数据根 SHALL 由 desktop-app 注入，store 内零环境解析（既有 `Store::open` 注入式打开约束不变，MUST NOT 因本分裂新增环境变量读取 / 模式判断 / 第二份根解析）；静态模型注册 SHALL 拆为与两库一一对应的两组 `Models`。

#### Scenario: 模型注册分组

- **WHEN** 审查 store 的静态模型注册与两组 `Models` 的消费方
- **THEN** 全局库组定义 `WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord`（v2）/ `NotificationRecord` / `NotificationChannelRecord` 与迁移源 `AgentInstanceRecordV1`，workspace 库组仅定义 `AgentRunRecord` / 会话转录事件记录 / `ExploreRecord` / `SessionRecord` / `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord` / `WorkspaceDefaultAgentRecord`，无交叉注册

#### Scenario: 数据分流写入

- **WHEN** `add_workspace` 注册目录后，对该 workspace 发起会话运行、新建 change 并推进相位，同时在管理页新建 provider 与 agent
- **THEN** 注册记录、provider / agent 记录、通知收件箱记录与通知渠道配置落在全局库，会话/转录/轮统计行与 change 流程状态落在该 workspace 库，全局库无 workspace 域记录混入

#### Scenario: 收件箱模型维度隔离

- **WHEN** 分别在全局库实例与某个 workspace 库实例上调用通知收件箱的读写方法（`publish_notification` 等，签名见 desktop-notification-hub）
- **THEN** 全局库实例正常读写；workspace 库实例返回 `StoreError::Db`（该库的模型组未注册 `NotificationRecord`，native_db 拒绝该类型操作），MUST NOT 静默写入或跨库委派；`NotificationRecord` 不出现在 workspace 库的模型清单与 db 文件内

#### Scenario: 渠道配置模型维度隔离

- **WHEN** 分别在全局库实例与某个 workspace 库实例上调用通知渠道配置的读写方法（签名见 desktop-notification-hub「通知渠道配置与命令面」）
- **THEN** 全局库实例正常读写；workspace 库实例返回 `StoreError::Db`（该库的模型组未注册 `NotificationChannelRecord`，native_db 拒绝该类型操作），MUST NOT 静默写入或跨库委派；`NotificationChannelRecord` 不出现在 workspace 库的模型清单与 db 文件内

#### Scenario: 注入式打开不变

- **WHEN** 审查 store 公共 API 与打开流程
- **THEN** 两库路径最终均来自调用方注入（数据根由 desktop-app 解析），store 源码无 home_dir / app data 目录解析逻辑、无构建模式判断

#### Scenario: dev 构建根分裂

- **WHEN** 同一 workspace 先后被 dev 构建与 prod 构建打开（两模式数据根分别为 `<home>/.dev-team/dev` 与 `<home>/.dev-team`）
- **THEN** 两库文件是**同名文件、不同父目录**（`<数据根>/workspaces/` 下同名），数据互不可见、无 redb 文件锁冲突；store 无任何跨进程锁或模式探测代码参与

### Requirement: ChangeRecord 状态模型组与 change 域操作面

store SHALL 注册 `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord` 四模型（workspace 维度，落所属 workspace 库；字段面与状态语义见 desktop-change-state-store「change 流程状态 workspace 库单源与双向墙」），native_model id 分配 MUST NOT 与既有已占用 id 冲突（分配值由 design 定稿）。store SHALL 经 workspace 库实例提供 change 域操作面：建档（`ChangeRecord` 写入）、相位落账（`PhaseRecord` + checklist 子行 + `active_phase` 更新 + stale 翻转的写事务原子编排，见 desktop-change-state-store「相位机写面单事务落库」）、步骤审计追加与查询、status 翻转（归档双写的 db 半边）。主键分配沿既有惯例：`PhaseRecord.id` 为库域内写事务 max+1，`ChecklistItemRecord` 打包主键 `(phase_id as u128) << 64 | item_index`；`(change, phase, attempt)` 唯一性在写事务内查重、冲突返回 `StoreError`。四新模型 SHALL 随记录信封 API（`list_models` / `scan`）零改动可浏览；存量库 SHALL additive 打开（新模型注册后立即可写可读，零迁移代码路径）。

#### Scenario: 四模型回环读写

- **WHEN** 建档 change 并推进相位（含 checklist 多条与一条步骤审计行）后重开同一 db 文件查询
- **THEN** 四模型记录逐字段与写入一致（含打包键序与时间戳原值）

#### Scenario: 查重与主键分配

- **WHEN** 重复落账同 `(change, phase, attempt)` 组合，并连续落两条 PhaseRecord
- **THEN** 前者返回 `StoreError` 零写入；后者 id 为写事务内 max+1 连续递增

#### Scenario: 信封 API 零改动覆盖

- **WHEN** 四新模型注册后调用 workspace 库实例的 `list_models` / `scan`
- **THEN** 新模型出现在清单（含计数）且可分页扫描，信封 API 与 DB 查看器代码无改动

#### Scenario: 存量库 additive 打开

- **WHEN** 在含存量会话 / explore 记录的 workspace 库上以新版本打开
- **THEN** 打开成功，存量记录原样可读，change 状态四模型可立即写入读出；store 无迁移代码路径

### Requirement: AgentProviderRecord 与 AgentInstanceRecord 模型与管理操作面

store SHALL 以两个新模型承载全局 agent 管理数据（user 维度，desktop-agent-management），落全局库，native_model 分配新 id（既有 1–4 已占用，分配由 design 定稿）：

- `AgentProviderRecord`：稳定 id 主键（写事务内 max+1 分配，与 `AgentRunRecord` / `ExploreRecord` 同语义）、name（全局唯一）、base_url、api_key、`models { high, medium, low }` 三档。SHALL 破例不 derive `Debug`，手写遮蔽 Debug impl（api_key 位输出 `sk-***abc` 形态，机密边界与统一注释标记见 desktop-agent-management「api_key 机密边界」）；测试比较走 `PartialEq`；
- `AgentInstanceRecord`：稳定 id 主键（同上）、name（全局唯一）、engine（`cli` | `sdk`）、provider_id（**v2 起无默认标记列**——默认选择改落 workspace 库 `WorkspaceDefaultAgentRecord`，见「workspace 默认 agent 选择记录与操作面」）。**engine 值域语义（retire-cli-engine 修订）**：线值 `cli` | `sdk` 双值 SHALL 永久保留——`AgentEngineKind` 变体集与 bincode 变体序号（`Cli`=0 / `Sdk`=1）MUST NOT 增删重排（`Cli` 变体为历史数据的**解码锚**，注释标「解码兼容，不再可选」；删/重排即 `AgentInstanceRecord` + `SessionRecord` 两表报废含 sdk 数据）；写入面 SHALL 仅接受 `engine: sdk`，`upsert_agent_instance` 对 `engine: Cli` 的新建与更新（整行）SHALL 拒绝，`validate_default_agent_instance` 对 `engine: Cli` 实例 SHALL 拒绝——存量 Cli 行可读、可删、不可改；provider_id（`sdk` 必填、引用存在——`sdk` 唯一活档；存量 `cli` 行 provider 可空只读保留）。

`AgentInstanceRecord` SHALL 由 v1 演进到 v2：v1 形态改名 `AgentInstanceRecordV1`（含 `is_default`，注册进全局库模型组作迁移源），当前记录 `#[native_model(id = 6, version = 2, from = AgentInstanceRecordV1)]`，双向 `From`（升级丢 `is_default`，降级补 `false`）。全局库打开时 SHALL 执行一次性 `rw.migrate::<AgentInstanceRecord>()`（写事务内、幂等；无旧表/空表直接通过），存量 agent 定义行迁入 v2 表；该迁移是 native_model 版本升级，不属于旧格式库迁移层。

两记录的 name SHALL 走唯一二级索引（或口径一致的等效约束，实现形态由 design spike 定稿）；重名写入 SHALL 返回 `StoreError`。store SHALL 经全局库实例提供管理操作面：provider / agent 的增、改、删、清单与默认候选校验（`validate_default_agent_instance`：存在且非 Cli）；删被 agent 引用的 provider SHALL 返回 `StoreError` 阻止（MUST NOT 级联删除引用方）；agent 删除的跨 workspace 默认清理由 `WorkspaceStores` 编排（见下一要求）。

存量全局库 SHALL additive 兼容：已存在的 `desktop-global.redb` 打开后两新模型即可读写，存量 `WorkspaceRecord` 原样可读；v1 agent 行经上述一次性迁移保留定义，MUST NOT 要求手工迁移（与「全新文件组冷启动与旧库惰性废弃」的零迁移纪律同轨——本处为打开既有新格式库的加法语义 + 单模型版本迁移，非旧格式迁移层）。新模型 SHALL 随记录信封 API（`list_models` / `scan`）零改动可浏览。

#### Scenario: 回环读写

- **WHEN** 在全局库依次新建 provider（含三档 models）与引用它的 sdk agent，重开同一 db 文件后清单查询
- **THEN** 两记录字段与写入一致（含 id 稳定），id 经写事务内 max+1 分配；agent 记录不含默认选择列

#### Scenario: 重名报错

- **WHEN** 以已有 provider（或 agent）的 name 再次写入同类型记录
- **THEN** 写入返回 `StoreError`（重名），记录数量不变；agent 与 provider 两类的 name 空间相互独立不互斥

#### Scenario: agent v1 存量行迁移

- **WHEN** 以仅含 v1 `AgentInstanceRecordV1` 行的全局库启动新版本（`open_global`）
- **THEN** 一次性 `migrate` 将行迁入 v2 表：id / name / engine / provider_id 原样保留，`is_default` 丢弃；重开幂等（不重复迁移、不 panic）

#### Scenario: 引用删除阻止

- **WHEN** 删除仍被 agent 引用的 provider
- **THEN** 返回 `StoreError`，provider 与引用它的 agent 均原样保留；解除引用（改指他者或删 agent）后删除成功

#### Scenario: 变体序号锚定

- **WHEN** 对含存量 `Cli` / `Sdk` 两类行的全局库做读取与 roundtrip（含嵌 `engine` 的 `SessionRecord` 快照）
- **THEN** `AgentEngineKind` bincode 序号不变（`Cli` 编码首字节 0 / `Sdk` 1，锁定测试断言），两行照读无错位污染

#### Scenario: cli 写面拒收

- **WHEN** 新建或更新 `engine: Cli` 的 agent 实例，或对 Cli 实例调用 `validate_default_agent_instance`
- **THEN** 返回 `StoreError`（CLI 租户已下线口径），存量行不变；对存量 Cli 行的读取与删除照常可用

#### Scenario: 存量库 additive 打开

- **WHEN** 在含存量 `WorkspaceRecord` 的 `desktop-global.redb` 上以新版本打开
- **THEN** 打开成功，存量记录原样可读（含存量 Cli 行），两新模型可立即写入读出；store 无迁移代码路径

#### Scenario: 信封 API 零改动覆盖

- **WHEN** 两新模型注册后调用全局库实例的 `list_models` / `scan`
- **THEN** 新模型出现在清单（含计数）且可分页扫描，信封 API 与 DB 查看器代码无改动

### Requirement: workspace 默认 agent 选择记录与操作面

默认 agent 选择 SHALL 为 workspace 维度数据，落所属 workspace 库：

- **模型**：`WorkspaceDefaultAgentRecord { key: String, agent_instance_id: i64 }`，`#[native_model(id = 20, version = 1)]`（id 取现役最大值 + 1，不补历史空洞），固定单键 `"default"`、单行；`agent_instance_id` 为全局库 `AgentInstanceRecord.id` 的**复制引用**（非外键，不引申存在性约束）；登记进 `MODEL_ENTRIES`（表名 `workspace_default_agent`，五件套与既有行同型）。
- **操作面**（workspace 库实例）：`default_agent_instance_id()`（无行 = 未设置）、`set_default_agent_instance_id(id)`（固定单键 upsert，覆盖即切换）、`clear_default_agent_instance(id)`（单写事务内读单行，匹配才删，幂等返回是否清除）。
- **`WorkspaceStores` 编排**：`default_agent_instance_for_root(root)`（读语义：库文件缺席返回 `None`，MUST NOT 新建库文件）、`set_default_agent_instance_for_root(root, id)`（写语义，可创建库文件）、`remove_agent_instance(id)`（global miss 幂等 `Ok(false)`；命中则先清所有可访问 workspace 库中匹配的默认行——已注册 + 已缓存、只打开已存在库文件、MUST NOT 新建库文件——再删全局行；清理失败中止删除并返回 `Err`，可重试）。
- **id 复用防线**：agent id 由全局库 max+1 分配、删除后可能复用；删除时跨库清引用使残留默认不静默错挂后续同 id 新实例。未注册的孤儿库文件不在清理面（与「移除工作区保留 db 文件」语义一致）。

#### Scenario: 单行写读与切换

- **WHEN** 对同一 workspace 库依次 `set_default_agent_instance_id(3)`、`set_default_agent_instance_id(7)`，再 `clear_default_agent_instance(3)` 与 `clear_default_agent_instance(7)`
- **THEN** 读回依次为 `Some(3)` / `Some(7)`（切换即覆盖）；对 3 的清除返回 `false` 且 7 保留；对 7 的清除返回 `true` 后读回 `None`，再次清除幂等 `false`

#### Scenario: per-root 隔离与读不建库

- **WHEN** 仅对工作区 A 设置默认后读取 A / B 的默认
- **THEN** A 返回所设 id、B 返回 `None`；对从未落盘的已注册工作区读取默认不创建 `workspaces/*.redb`，设置默认时才创建对应库文件

#### Scenario: 删除 agent 跨库清引用

- **WHEN** 工作区 A 默认 agent1、工作区 B 默认 agent2，删除全局 agent1，以及删除不存在的 agent 999
- **THEN** A 的默认行被清除、B 保留 agent2；999 miss 幂等 `Ok(false)` 且不产生库文件 / 不改任何默认；清理前后 `workspaces/` 文件清单不变（不新建库文件）

#### Scenario: 信封与说明自动出表

- **WHEN** 在 workspace 库上调用 `list_models` / `scan("workspace_default_agent", …)` / `describe` / `describe_table("workspace_default_agent")`
- **THEN** 表清单含该行且维度为 `workspace`；`scan` 返回记录信封（key = `key`）；字段说明含 `key` / `agentInstanceId` 与各自 doc 文本（零模型特定代码）

### Requirement: workspace 库文件确定性寻址

workspace 库文件路径 SHALL 由 canonical root 经**单点纯函数**确定性派生：同根恒同名（跨重启、跨进程可复现），异根必不同名（哈希成分抗碰撞），文件名 MUST NOT 含路径分隔符或 OS 非法字符。派生函数 SHALL 是 workspace 库文件名的唯一组装点，消费侧（desktop-app 命令层、前端）MUST NOT 出现派生逻辑或路径字符串拼接。哈希算法与文件名组成（可读目录段 + 哈希长度）由 dev-design 定夺；派生入参 SHALL 为已 canonical 化的 root 与注入的数据目录根，复用 store 既有 canonical 口径（UNC 前缀、大小写归一策略同源）。

#### Scenario: 同根跨重开同路径

- **WHEN** 对同一 canonical root 先后两次（重启之间）调用路径派生
- **THEN** 两次返回完全相同的文件路径；对两个仅大小写或尾部分隔符不同的等价路径派生，结果亦一致（canonical 口径归一在前）

#### Scenario: 异根不同名

- **WHEN** 对两个不同 workspace root 调用路径派生
- **THEN** 得到不同文件路径，不存在碰撞覆盖

### Requirement: workspace store 注册表与进程内单开

store SHALL 提供两级解析入口：全局注册操作（`add_workspace` / `list_workspaces` / `remove_workspace` 等）走全局库实例；workspace 域操作（run / 事件 / explore 记录面）经 `for_root(root)` 解析对应 workspace 库实例。同一 workspace db 文件在进程内 MUST NOT 重复打开（redb/native_db 单文件写锁硬约束）：注册表 SHALL 按 root 缓存并复用已打开实例；不同 root 各自独立实例。`Store` 类型与 `Store::open(path)` 单文件句柄语义不变；注册表类型（挂 Tauri State）SHALL 由 store crate 提供、desktop-app 挂载。`add_workspace` SHALL 在注册成功后预开对应 workspace 库（坏文件注册时即报错，fail fast 口径同 setup，不留给首个业务命令）。`remove_workspace` SHALL 仅删注册记录，workspace db 文件 MUST NOT 随之删除或改名（移除注册 ≠ 销毁历史；重新添加同 root 时清单与会话链历史完整恢复）；孤儿文件治理留待二期。缓存淘汰策略（进程生命周期常开 vs LRU）由 dev-design 定夺，默认进程生命周期常开。

#### Scenario: 同 root 实例复用

- **WHEN** 对同一 workspace root 连续多次发起 workspace 域命令
- **THEN** 均复用同一打开实例，不产生对同一 db 文件的第二次打开（无文件锁冲突）

#### Scenario: 异 root 独立实例

- **WHEN** 依次对 workspace A 与 B 发起 workspace 域命令
- **THEN** 两库各自独立打开、数据互不可见（A 的 runs / explore 清单不出现在 B 的任何查询结果中）

#### Scenario: 注册时预开校验

- **WHEN** `add_workspace` 选定一个 workspace 库文件已损坏（不可打开）的目录
- **THEN** 注册返回 `Err`，损坏文件在注册时暴露；健康目录注册成功且库文件就绪

#### Scenario: remove 后文件保留

- **WHEN** `remove_workspace` 移除某注册项后重新 `add_workspace` 同一根目录
- **THEN** remove 后 workspace db 文件仍存在于原位；重新添加后 explore 清单与会话链历史完整可读

### Requirement: 全新文件组冷启动与旧库惰性废弃

存量单库（四模型混居的旧 `desktop-store.redb`）SHALL **零迁移**处置（用户裁定，2026-09-29：无需考虑兼容历史数据）：新布局以全新文件组冷启动，应用启动与运行 MUST NOT 读取旧单库文件，MUST NOT 对其改名、删除或做任何格式探测；store MUST NOT 引入拆分搬移、格式探测或迁移层代码（与既有「不做旧库兼容」立场同轨）。旧文件作为磁盘惰性残留保持原样；新布局首启后全局库与 workspace 库均从空开始写入（workspace 清单从空开始，由用户重新添加目录重建）。

#### Scenario: 旧库存在时冷启动

- **WHEN** 全局数据目录下存在旧四模型单库文件，以新布局启动应用
- **THEN** 启动照常成功，旧文件字节原样未动（未读、未改名、未删除），新库文件从空开始按新布局写入

#### Scenario: 零迁移代码

- **WHEN** 审查 store 源码
- **THEN** 无拆分搬移、格式探测、迁移模块或旧格式读取代码路径

### Requirement: workspace 域命令 root 寻址解析入口

workspace 域命令（run / 事件 / explore 记录面）SHALL 携 root 寻址：命令层以 root 调 `for_root` 解析所属 workspace 库后调用 store 操作，store 操作面签名不变（实例即上下文）。blank root 纪律不变（空/空白 root 不进入解析与 store 链路，直接空结果语义）。全局轨命令（workspace 注册三命令）SHALL 经全局库实例执行，MUST NOT 误路由至 workspace 库。db 查看命令的 scope 寻址见 desktop-db-inspector 能力。

#### Scenario: 命令路由正确

- **WHEN** 分别以 workspace A 与 B 的 root 调用 `list_explore_records` 与 `agent_runs`
- **THEN** 各自返回对应 workspace 库的数据，路由无串库

#### Scenario: blank root 直达空结果

- **WHEN** 以空白 root 调用任一 workspace 域命令
- **THEN** 不触发库解析与打开，直接返回空结果语义（既有口径不变）

### Requirement: workspace 库格式版本与旧库作废重建

workspace 库 SHALL 承载 store 格式版本（change 身份锚形态版本——本变更随 name 主键 → id 主键 + name 属性换锚 bump）。库打开 SHALL 探测该版本：**版本缺失（旧形态库——含 name 主键 `ChangeRecord` 的存量库）或低于当前版本 → 旧库整体作废并重建全新空库**；版本一致 → 照常打开。作废 SHALL 丢弃旧库全部数据（存量 change / 相位 / run / 会话转录 / explore 记录的损失为既定接受面——用户拍板），MUST NOT 读取、解码、搬移、迁移或以任何方式消费旧形态行，MUST NOT 引入 name → id 迁移链或迁移层。作废与探测的实现形态（库级版本标记 + 文件删除重建 vs 旧文件换名留档后新建）由 design 定稿；无论形态，作废后读面 MUST 为**全新空库**（旧数据零可达），探测与作废 MUST 幂等（同库重复打开不作废已就绪的新库）；打开路径 MUST NOT 因旧形态库报错。全局库（user 维度：`WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord`）SHALL NOT 受本作废影响——workspace 注册表保留，壳态照常从注册表恢复；`remove_workspace` 不留库文件与重新添加恢复历史的既有语义在新格式下照旧。

#### Scenario: 旧形态库打开即作废重建

- **WHEN** 打开含 name 主键形态 `ChangeRecord` 行的存量 workspace 库（旧格式 / 版本缺失）
- **THEN** 打开成功且不报错：旧数据零可达（新库为空，change / run / 会话转录零残留）、零迁移代码路径参与；store 源码无 name → id 迁移 / 解码链

#### Scenario: 新库版本标记幂等

- **WHEN** 新建 workspace 库并写入数据后重复打开同一文件
- **THEN** 版本标记就位，第二次打开非作废路径（数据原样可读），作废探测幂等

#### Scenario: 全局库不受波及

- **WHEN** 任一 workspace 库经作废重建
- **THEN** 全局库 workspace 注册记录原样可读，壳态恢复当前根照常；工作区注册（add / remove）语义零变化

### Requirement: 信封新增字段的零迁移口径

会话转录的事件载荷 SHALL 以 **JSON 原文**存储（`SessionEventRecord.event: Box<RawValue>`，写入时序列化一次、读取时现场反序列化），MUST NOT 以类型化重建回写。由此确立信封字段增量的落库纪律：

- **零结构迁移**：`AgentEvent` 增字段（带 `#[serde(default)]`）SHALL NOT 触发新增列、`#[native_model]` 版本号提升、版本升级链或任何迁移代码路径——转录模型版本头保持不变，既有 workspace 库文件照常打开（`event_key` 打包键 = `(hash64(session_id), seq)` 亦不变，因为新字段不参与键）。
- **旧行可读**：缺该键的存量行经 `SessionEventRecord::event()` 读出 SHALL 得默认值（如 `turn_id = None`），MUST NOT 因缺键使**整条事件**解码失败。
- **字节不变**：旧行 record 层 decode → encode SHALL 逐字节不变（`native_db` 的 `remove` 以「库内字节 == 当前重编码字节」严格判等，补默认值即误报 `IncorrectInputData`）——这是「载荷原文回写、不做类型化重建」的直接推论。注意两层不可混：`AgentEvent` 层往返会给 `None` 落出显式的 `"turnId":null`（键恒在纪律），故 MUST NOT 以「读出 `AgentEvent` → 重新序列化 → 覆盖存量行」的方式改写既有转录原文；新字段只随之进入**新写入**的行。
- **字段不参与键与统计**：新字段 MUST NOT 进入转录主键、二级索引、查询过滤面或轮统计聚合（`list_session_events` / `transcript()` 仍按 `(session_id, seq)` 扫描）。

**按轮查询为后续能力**：载荷携带轮归属（见 desktop-agent-execution「AgentEvent 信封与 loop 可见性」）使「按轮分页加载 / 跳到某一轮」**在数据上可行**，但本要求 MUST NOT 被解读为已具备该能力——本期不建按轮索引、不加按轮查询 API、不改转录表结构；需要时以其自身变更在既有主键上扩展。

#### Scenario: 加字段不迁库

- **WHEN** 在带存量转录行的 workspace 库上以新增了信封字段的版本打开并继续写入
- **THEN** 打开成功、存量行原样可读；`SessionEventRecord` 字段面与 `native_model` 版本头零改动；无迁移代码路径被执行

#### Scenario: 旧行缺键读出默认值

- **WHEN** 取一条载荷缺新字段键的存量转录行，经 `SessionEventRecord::event()` 读出类型化事件
- **THEN** 新字段读出默认值（如 `turn_id = None`），其余字段与原值逐字段相等，整条事件解码不失败

#### Scenario: 旧行解码重编码字节不变

- **WHEN** 对缺新字段键的存量转录行执行 `native_model::decode` → `native_model::encode`（记录层，不经 `AgentEvent` 类型化重建）
- **THEN** 重编码字节与原文逐字节相同（缺键未被补成显式默认值）；该行仍可被 `native_db` `remove`（严格字节判等不破）

#### Scenario: 类型化重写口径被禁止

- **WHEN** 审查 store 的新增 / 更新路径
- **THEN** 既有转录行不经「读出 `AgentEvent` → 重新序列化 → 覆盖」的批量重写；`AgentEvent` 层往返（`None` → 显式 `"turnId":null`）只作用于新写入行，既有行原文一字不动

#### Scenario: 新行往返保真

- **WHEN** 以新字段有值（如 `turn_id = Some(7)`）的密封事件写入后回读
- **THEN** 载荷含该键且值相等，`seq` 排序与同会话全史连续性不变

#### Scenario: 按轮查询未随本要求落地

- **WHEN** 检索 store 的转录查询 API 与表结构
- **THEN** 仍只有 `(session_id, seq)` 扫描面，无按轮索引 / 按轮查询方法 / 新列；按轮能力属后续变更

### Requirement: agent 轮启动标定与 running 残留终结

store SHALL 提供 agent 轮启动标定操作 `calibrate_interrupted_agent_turns(now)`，在**所属 workspace 库首次打开**时执行——调用点与既有 change run 标定 `calibrate_interrupted_runs` 同址同层（`open_workspace`，先例见 desktop-change-state-store「启动标定与 active_phase 悬挂处置」）。判据是**真事实而非猜测**：启动瞬间 `AskRegistry` / `StopRegistry` / `SessionStreamRegistry` 均为空 ⇒ 库中仍为 `status = running` 的轮在数学上全部可证已死；判据 MUST NOT 依赖「该轮卡在哪个工具」（ask 只是工具之一，工具执行体三条动作注册 / 阻塞 / 回灌全在内存面，「仍在执行」在库里没有任何 durable 痕迹）。

标定语义 SHALL 为：

- **扫描面**：只扫 `AgentRunRecord.status == Running` 的行；MUST NOT 触碰 change run 域 `RunRecord`（由既有标定负责）、MUST NOT 触碰 `SessionRecord` 与 sealed 转录（转录是事实，不改写）；
- **写入**：`status` → `Interrupted`、`finished_at` → `Some(now)`、`error` → 记因定式（「重启标定：桌面进程中断，会话轮客观已终止」）；统计三字段（`num_turns` / `cost_usd` / `duration_ms`）MUST NOT 虚构；
- **幂等**：读扫零残留即不开写事务（沿既有标定「先读扫、有残留才写」两段形态）；二次调用零变化；已 `interrupted` 的行 MUST NOT 被二次改写；
- **不动已终态**：`completed` / `failed` / `stopped` 行 MUST NOT 被改写（标定只终结「未收口」的轮）；
- **返回**：被标定轮 id 清单（`pub`，测试与语料构造中断样本直调，沿既有标定形态）。

`interrupted` SHALL 是 agent 轮状态的**唯一非运行期值**：标定是它唯一的写入点。由此「这一轮还在跑吗」只有一个权威答案（库态），会话查询面（`session_detail` / `SessionSummary.turns`）与 `AgentRunStatus` 前端 union 自动跟随，无需第二套「是否存活」判据。

#### Scenario: 残留 running 轮被标定

- **WHEN** 构造库中含 `status = running` 的 agent 轮行（模拟工具执行中进程死亡）后执行启动标定
- **THEN** 该行翻为 `interrupted`、`finished_at` 落标定时刻、`error` 为标定记因定式；统计三字段保持原值（不虚构）；同会话的其他已终态轮行零变化

#### Scenario: 幂等与零写入

- **WHEN** 对同一库连续两次执行标定
- **THEN** 第一次返回被标定轮 id 清单，第二次返回空清单且库内零写入（无残留时不开写事务）；已 `interrupted` 的行不被二次改写

#### Scenario: 不误伤 change run 与转录

- **WHEN** 库中同时存在 `RunRecord.status = running`（change 流程残留）与 sealed 转录事件后执行 agent 轮标定
- **THEN** 只有 `AgentRunRecord` 行被翻转，`RunRecord` 状态原样保留（交由既有 change run 标定），转录事件零改动

#### Scenario: 运行期零写入

- **WHEN** 审查轮收口（`finish_agent_turn`）与陈旧轮清理等运行期写路径
- **THEN** 无任何运行期路径写入 `interrupted`；该值只出现在标定实现与标定后的库读史中

### Requirement: 会话系统提示词快照记录（写一次冻结）

store SHALL 以**独立模型** `SessionPreambleRecord` 承载 agent 会话的系统提示词快照（语义与拍存时机归 `desktop-agent-execution`「会话系统提示词快照的拍存与续轮复用」；本能力只承载持久形态与操作面）：

- **模型形态**：workspace 维度（落所属 workspace 的独立 db 文件，进 workspace 模型组与记录信封注册表）；`#[native_model(id = 19, version = 1)]`——id 取现役最大值 + 1（沿 `NotificationRecord` 注释约定：不补历史空洞 3 / 14，上界之外必不冲突）+ `#[native_db]`；`#[serde(rename_all = "camelCase")]` + `specta::Type`（表与字段说明经 `///` doc 由 `describe` 自动派生，db 检视页与 `db_tables` 零模型特定代码）。
- **字段面**：`session_id: String`（`#[primary_key]`，core 铸会话 id，与 `SessionRecord` 一对一；**非外键约束**——跨表引用不引申为存在性检查或级联删除）；`content: String`（快照正文；**空串 = 快照成立但无正文**，与「无行 = 未快照」是两个不同状态，MUST NOT 混用）；`saved_at: i64`（拍存时刻，UTC unix 毫秒，由 store 侧时钟取）。其余元信息（体量 / 摘要 / 指纹）MUST NOT 落库——体量按 `content` 长度导出，「文件是否已变更」的检测面不在本模型内。
- **无版本链**：本模型为**新增**模型而非既有模型的字段演进，`SessionRecord`（现 `version = 2`）与全部既有行零改动、零 `from` 链、零迁移代码路径；「未快照」由**行缺席**表达，MUST NOT 以 nullable 列或哨兵值表达。
- **写一次语义**：`stamp_session_preamble(session_id, content) -> Result<bool, StoreError>` SHALL 在单写事务内先查主键——行已存在 → 不写入并返回 `Ok(false)`（快照不可变）；不存在 → 写入并返回 `Ok(true)`。`saved_at` 由 store 侧取时钟（`now_millis` 口径，与 `create_session` / `bind_session_remote` 同源）。MUST NOT 提供「更新 / 覆盖 / 重置」语义的快照写函数。
- **读面**：`find_session_preamble(session_id) -> Result<Option<SessionPreambleRecord>, StoreError>` 按主键直查（miss → `Ok(None)`）。会话清单读面（`query_sessions` 系）MUST NOT 读取本模型（清单载荷与全表扫描成本纪律见 `desktop-agent-execution`「session_detail 单查面」）；`find_session_summary` SHALL 读本模型并把 `saved_at` / `content` 映射为出线 DTO。
- **信封与说明**：`MODEL_ENTRIES` SHALL 增 `session_preamble` 一行（`count` / `scan` / `key_fields` / `schema` / `walk` 五件与既有行同型），使 `list_models` / `scan` / `describe` / `describe_table` / `db_query` 自动覆盖；`store_meta` 之外的模型清单计数随之 +1（workspace 维度）。MUST NOT 出现 per-table 手写清单或第二份字段说明。
- **不可变与保留**：本模型 MUST NOT 提供删除 / 修改操作面；会话与其快照同生命周期（同落一个 workspace 库文件，随库整体作废口径，见「workspace 库格式版本与旧库作废重建」），MUST NOT 新增级联删除代码路径。

#### Scenario: 写一次不改写

- **WHEN** 对同一 `session_id` 连续两次调用 `stamp_session_preamble`（正文不同）
- **THEN** 首次返回 `Ok(true)` 且行内容为首次正文；第二次返回 `Ok(false)`，库中 `content` / `saved_at` 均保持首次值

#### Scenario: 主键直查与缺席

- **WHEN** 分别对已拍快照会话与存量（无行）会话调用 `find_session_preamble`
- **THEN** 前者返回该行（含 `content` / `saved_at`）；后者返回 `Ok(None)`（不伪造空行、不报错）

#### Scenario: 信封与说明自动出表

- **WHEN** 在 workspace 库上调用 `list_models` / `scan("session_preamble", …)` / `describe` / `describe_table("session_preamble")`
- **THEN** 表清单含 `session_preamble` 且维度为 `workspace`；`scan` 返回记录信封（key = `sessionId`）；字段说明含 `sessionId` / `content` / `savedAt` 与各自 doc 文本（零模型特定代码）

#### Scenario: 旧库与旧会话前向兼容

- **WHEN** 以新版本打开本变更前的存量 workspace 库（无 `session_preamble` 表数据）
- **THEN** 打开成功、既有记录原样可读、`SessionRecord` 行零改动；`find_session_preamble` 对任一会话返回 `Ok(None)`，无迁移步骤、无版本 bump

### Requirement: 退出显式关库与 Closed 面

进程退出路径 SHALL 显式关闭全部已打开库，使下一次打开走 redb 快路径；MUST NOT 依赖 App / managed state 的析构（Windows 退出经 `std::process::exit`，析构不保证执行）。

- **关库语义**：`Store::close(&self)` SHALL 取走底层 native_db/redb 句柄并释放；最后一个句柄引用释放时 redb 的 Drop 执行 quick-repair commit（写 allocator state、置 two-phase）并清 `recovery_required`。`close` 幂等；不等待在途调用（它们持已克隆句柄安全收尾）。
- **Closed 面**：关闭后任何操作 SHALL 返回 `StoreError::Closed`（`Display` 前缀 `closed:`）；port 适配器映射到既有故障面（`StoreFault::Db` / `QueryError::Db`），MUST NOT panic。
- **注册表关库**：`WorkspaceStores::close_all(&self)` SHALL 置 closed 闸（此后 `for_root` 返回 `Closed`，MUST NOT 再开新库）、关全部已缓存 workspace 库、关全局库；幂等；与并发 `for_root` 的竞态由 cache 锁 + closed 双检收敛。
- **Shell 钩子**：desktop-app SHALL 在 `RunEvent::Exit` 调 `shutdown_stores`（关库线程 + 有界等待，上限 3s；超时留痕并放弃）。`ExitRequested` MUST NOT 关库（该事件可被 prevent）。
- **更新安装器钩子（Windows）**：`update_install` SHALL 以 `UpdaterBuilder::on_before_exit` 注入钩子——安装器拉起前先 `shutdown_stores`（同一有界等待）后 `AppHandle::cleanup_before_exit`；插件随后的 `std::process::exit(0)` 因此发生在库已干净关闭之后。钩子已执行而 `ShellExecuteW` 失败（如 UAC 拒绝）时库已关闭且不可重开，命令 SHALL 返回显式 `Err` 并提示重启（mac / linux 插件不调用该钩子，库保持打开，保持手动重启现状）。
- **边界（MUST NOT 视为数据损坏）**：进程崩溃、强杀、断电不经过 `RunEvent::Exit`；此时本次退出可能留脏，下次打开做一次全库修复（UI 不冻结由 `desktop-app-shell` 命令执行线程纪律保证）。redb 事务原子保证无数据丢失。
- **不变量**：关库 MUST NOT 改变 data 面（记录 / 转录 / 注册表原样），只影响下次打开的恢复路径（allocator-state 快路径 vs 全库修复）。

#### Scenario: 正常退出后恢复标记清除

- **WHEN** 打开 workspace 库并写入记录后调用 `Store::close` 并释放全部句柄
- **THEN** 文件头 `recovery_required` 位为 0、`two_phase_commit` 位为 1（quick-repair 标记已落盘）；重开同一库数据完整

#### Scenario: 关闭后操作被显式拒绝

- **WHEN** 在 `Store::close` 之后（含外部仍持 `Arc<Store>` 克隆的情形）调用任一 store 操作
- **THEN** 返回 `StoreError::Closed`；重复 `close` 零副作用

#### Scenario: close_all 阻断再开库

- **WHEN** 对 `WorkspaceStores` 调用 `close_all` 后再调用 `for_root`
- **THEN** 返回 `StoreError::Closed`，且全局库与已缓存 workspace 库的操作同样返回 `Closed`；二次 `close_all` 幂等

#### Scenario: 更新安装前关库

- **WHEN** Windows 上 `update_install` 执行到安装器拉起前（`on_before_exit` 钩子内）
- **THEN** 全局库与全部已缓存 workspace 库均返回 `StoreError::Closed`、`for_root` 拒绝新开；安装器接管退出后，新版首次打开走 redb allocator-state 快路径，不做全库修复扫描（库的恢复标记已清）

#### Scenario: 强杀边界不承诺关库

- **WHEN** 进程被强杀、崩溃或断电后再次打开同一库
- **THEN** 允许出现一次全库修复扫描（恢复标记仍在），数据完整、读取正确；该路径 MUST NOT 被登记为缺陷

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/store`（crate 名 `store`） | native_db 本地库，db 边界第一成员 | 双库布局：全局库（`WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord` v2 / `NotificationRecord`；`AgentInstanceRecordV1` 仅迁移源）+ `workspaces/` 子树 per-workspace 库（`AgentRunRecord` / 会话转录事件记录 / `ExploreRecord` / `SessionRecord` / `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord` / `WorkspaceDefaultAgentRecord`）；`Store::open(path)` 注入式打开不变；数据目录根注入、零环境解析；零旧格式迁移（旧单库惰性废弃），agent v1 → v2 一次性版本迁移 |
| 静态模型注册（两组 `Models`） | 两库模型清单 | 全局组 `WorkspaceRecord` + `AgentProviderRecord` + `AgentInstanceRecordV1`（legacy 迁移源）+ `AgentInstanceRecord`；workspace 组九逻辑模型（run / 会话转录事件 / explore / session + change 状态四模型 + workspace 默认 agent 选择）；无交叉注册 |
| `AgentProviderRecord`（模型，新） | provider 实例（user 维度） | id 主键（max+1）/ name 唯一 / base_url / api_key / models 三档；不 derive `Debug`，手写遮蔽 impl；落全局库 |
| `AgentInstanceRecord`（模型） | agent 实例（user 维度） | id 主键 / name 唯一 / engine `cli\|sdk` / provider_id（sdk 必填 cli 可空）；**v2 无默认标记**；落全局库 |
| `WorkspaceDefaultAgentRecord`（模型，新） | 当前工作区默认 agent 选择（workspace 维度） | 固定单键 `"default"` / `agent_instance_id`；落 workspace 库；`MODEL_ENTRIES` 登记一行 |
| 管理操作面（全局库实例） | provider / agent CRUD + 默认候选校验 | 唯一约束报 `StoreError`；引用删除阻止；`validate_default_agent_instance` 拒 Cli；信封 API 零改动覆盖 |
| 默认选择操作面（workspace 库 + `WorkspaceStores`） | 单行读写 / 切换 / 跨库清理 | `default_agent_instance_id` / `set_default_agent_instance_id` / `clear_default_agent_instance`；`*_for_root` 编排（读不建库）；`remove_agent_instance` 先清引用再删全局行 |
| `crates/infra/store/src/model.rs` | 模型面 | `SessionRecord`（新，workspace 维度：core 铸 id / engine_session_id / config_snapshot / source / source_ref / 时间戳）；`AgentRunRecord` 轮统计行化（native_model 版本演进）；事件记录 session 键化（spike 定形态）；core 类型 derive-free 不变 |
| `crates/infra/store/src/store.rs` | 操作面 | 会话域 write-through 原子操作（会话建立/密封追加/轮收尾）；旧 begin/append/finish 平移退役；静态模型注册 workspace 组增 `SessionRecord` |
| 会话查询与对账面（新） | core 查询契约的 infra 实现 | 会话清单（来源过滤 + 分页信封 + 聚合现算 + 缺省合法）；转录重放（全史 seq 序）；对账重导（显式入口、误差校正、不动转录） |
| workspace 库路径派生（新，单点） | canonical root → db 文件路径 | 纯函数、确定性、抗碰撞、无路径成分；store 内唯一组装点，消费侧零派生逻辑 |
| `WorkspaceStores`（新） | 两级解析与实例缓存 | `global()` → 全局库；`for_root(root)` → workspace 库（per-root 缓存复用，进程内单开）；挂 Tauri State；`add_workspace` 预开校验；`remove_workspace` 文件保留 |
| `WorkspaceRecord`（模型） | workspace 注册记录（user 维度） | PK = canonical root；root / name / added_at；落全局库 |
| `SessionRecord`（模型，新） | agent 会话一等公民（workspace 维度） | core 铸 id 主键（spike 裁定形态）/ engine_session_id 双 id 映射落库半边 / config_snapshot 快照非引用 / source / source_ref / 时间戳；落所属 workspace 库 |
| `ExploreRecord`（模型） | explore 清单与绑定记录（workspace 维度） | 落所属 workspace 库；PK 独立自增 id；字段含 `session_id`（归属 agent 会话 id，建档同事务预建空会话回写、存量经 ensure 归位，前端据此经 `session_detail` 直查重放）；级联删除按记录 `session_id` 指针圈定（固定锚，`source_ref` 缺席不豁免；转录 + 轮统计行同事务删）与会话还原同库收敛；孤儿保留 |
| `AgentRunRecord`（模型，轮统计行） | agent 会话轮统计（workspace 维度） | PK = id（workspace 库域内自增）；挂 session 外键；字段面 = TurnDone 统计口径 + 起止时间戳 + 状态；native_model 版本原地演进，无迁移层 |
| `AgentEventRecord`（模型，新） | 类型化事件记录（workspace 维度，会话转录） | PK 以 session 圈定（session id + seq 复合键，spike 裁定退路合成键 + session id 二级索引）；仅密封事件（delta 永不落库）；嵌装 `agent::AgentEvent`（含 Raw 逃生舱）；core 类型 derive-free |
| legacy 迁移模块（新） | 一次性迁移 | read_only 读旧 redb → 事务写 native_db → 旧文件 `.bak` 留档；失败不破坏旧库；过渡期后收 redb |
| 记录信封 API（新） | 模型层通用读面 | `list_models()` / `scan(model, offset, limit)` 按实例生效（每库各自清单与计数）；只读；新模型注册即覆盖（`SessionRecord` 注册即覆盖，零改动可浏览） |
| `crates/core/agent/src/runner.rs`（`AgentRunStatus` 新增） | run 状态枚举契约 | `Running` / `Completed` / `Failed` / `Stopped` 四变体；serde camelCase 与现值域逐字一致；与 `AgentEnvMode` / `AgentPermissionMode` 同列承载 `specta::Type` |
| `crates/infra/store/src/model.rs`（`AgentRunRecord`） | 三字段类型化 + 版本演进 | `env` / `permission_mode` / `status` String → 枚举；native_model 版本原地演进（from 旧形态自动升级）；`source` / `source_ref` 保持 String；无迁移层 |
| 落库写入路径（内核持久面编排） | 写入类型化 | 直写枚举，`as_str().to_owned()` 降级与 `STATUS_*` 裸常量退役；flag 组装字符串值单一来源（行为不变） |
| `crates/infra/store/src/model.rs`（四模型增量） | change 状态模型面 | `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord`；native_model id 分配 design 定稿不冲突；core 类型 derive-free 纪律不变（change 状态类型直接驻 infra，无 core 嵌装需求） |
| `crates/infra/store/src/store.rs`（workspace 组注册 + 操作面增量） | 双库注册分组与 change 域操作 | workspace 组由四模型扩至八模型；建档 / 相位落账 / 步骤追加 / status 翻转；写事务原子与查重 |
| 记录信封 API（不改） | 通用读面 | 新模型注册即覆盖（零改动可浏览）；只读边界不变 |
| `crates/infra/store/src/store.rs`（open 路径） | 格式版本探测与作废重建 | 版本缺失 / 低于当前 → 旧库整体作废并重建空库（实现形态 design 定稿）；幂等、零报错、零迁移层；`open_with` 的建 / 开分支语义与 `for_root` 缓存复用不变 |
| `crates/infra/store/src/model.rs` + `lib.rs`（版本载体） | 格式版本标记 | store 格式版本常量与载体（库级标记记录形态 design 定稿）单点定义；与 native_model 模型版本段换锚（表名含版本与主键段，旧表对新读面不可见）两层衔接 |
| `crates/infra/store/src/store.rs`（`create_explore_record`） | 建档操作面 | 签名 `name: Option<&str>`；`None` 分支同事务生成 `draft-<epoch-millis>` 占位名 + `<时间戳>-分析中` 临时标题 + 预建空会话；撞名写事务内单调 +1 兜底；`Some` 分支既有行为零变化；store 层零磁盘操作不变 |
| `crates/infra/store/src/store.rs`（`rename_explore_record`） | 改名操作面 | 语义不变（in-place 保主键保会话链）；新增消费方为引擎 `create_explore_note` 执行体（desktop-agent-execution），命令面仍不接线 |
| 全局库路径（不改） | 零触点 | 全局库打开 / 模型组 / workspace 注册命令零改动 |
| `WorkspaceStores::open(data_root: &Path)` | 数据根注入打开面 | 语义零改动：只接收调用方注入的数据根，由此派生全局库文件与 `workspaces/` 子树；本变更只改变调用方传入的根（prod / dev 子根），store 内零模式判断、零环境变量读取、零第二份根解析 |
| `GLOBAL_DB_FILE_NAME` / `WORKSPACES_DIR_NAME`（`crates/infra/store`） | 名字单点（可见性） | 由 `pub(crate)` 升 `pub` 并在 crate 根重导出：零行为改动，唯一用途是让 desktop 壳的 `--self-check` 摘要与 `app_environment` IPC 不复写库文件名 / 子树名 |
| 数据根注入面（store 边界） | 根分裂收敛点 | 根分裂的**全部**影响收敛于注入值：全局库 / `workspaces/` / 引擎日志三者随根走；store MUST NOT 因本变更引入模式参数、双根并存或迁移逻辑 |
| `packages/desktop/src-tauri/crates/infra/store/src/model.rs` | 转录形与载荷存取（**零改动**） | `SessionEventRecord { event_key, session_id, event: Box<RawValue> }` 字段面与 `#[native_model(id = 8, version = 1)]` 版本头逐字不变；`new()` 序列化原文、`event()` 现场反序列化（旧行缺键按 `#[serde(default)]` 补默认值，`None` 形态键恒在） |
| `packages/desktop/src-tauri/crates/infra/store/src/store.rs` | 转录查询面（**零改动**） | `list_session_events` / `transcript()` 仍按 `(session_id, seq)` 扫描；新字段不进键、不进过滤面、不进统计聚合 |
| `packages/desktop/src-tauri/crates/infra/store/src/model_test.rs` | 零迁移口径回归 | 旧 schema 行（含缺新字段键形态）decode → encode 逐字节不变；`event()` 读出默认值；新行往返保真；`native_db` insert / scan / remove 全链不破 |

### Function: `packages/desktop/src-tauri/crates/infra/store/src/model.rs`（零改动）

| 项 | 签名 | 描述 |
|------|------|------|
| `SessionEventRecord::new` | `(session_id: &str, event: AgentEvent) -> Self` | 载荷一次序列化为 `Box<RawValue>` 原文（新字段随之自然落键），`event_key` 打包不变 |
| `SessionEventRecord::event` | `(&self) -> Result<AgentEvent, serde_json::Error>` | 现场反序列化；旧行缺键按 `#[serde(default)]` 补默认值 |
| `SessionEventRecord::{seq, session_id}` | `(&self) -> u64` / `(&self) -> &str` | 自打包键 / 索引列读取，不受信封字段增量影响 |

### API: `packages/desktop/src-tauri/crates/infra/store/src/store.rs`（零改动）

| 命令 / 方法 | 签名 | 描述 |
|------|------|------|
| `list_session_events` | `(&self, session_id: &str) -> Result<Vec<AgentEvent>, String>` | 按 `(session_id, seq)` 全量扫描；信封新字段只随载荷透出，不参与过滤 |
| `sum_usage_tokens`（复用 `core/agent` 实现） | `(&[AgentEvent], &str) -> Option<u64>` | 只读 `TurnDone.usage`，信封字段透明 |
| 会话统计 / 对账 | 既有签名不变 | 轮统计行与聚合统计字段面零演进（不取 `turn_id`） |

### 模块增量：agent 轮启动标定与 interrupted 值域（session-midturn-history-overwrite）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / Enum / Type） |
|------|------|------|
| `crates/infra/store/src/store.rs`（`calibrate_interrupted_agent_turns`，新） | 启动标定 | `pub fn calibrate_interrupted_agent_turns(&self, now: i64) -> Result<Vec<i64>, StoreError>`：只扫 `AgentRunRecord.status == Running`，翻 `Interrupted` + `finished_at` + 记因；读扫零残留不开写事务；幂等；返回被标定轮 id 清单 |
| `crates/infra/store/src/store.rs`（`open_workspace`，改） | 调用点 | 追加一次标定调用：与既有 `calibrate_interrupted_runs` 同层同址（吞错形态沿用现状——播种修复是不依赖标定成功的独立防线，见 desktop-agent-chat-infra） |
| `crates/core/agent/src/runner.rs`（`AgentRunStatus`，改） | 枚举值域 | 末位增 `Interrupted`：既有契约行「四变体」口径随本 delta 扩为五变体（`Running` / `Completed` / `Failed` / `Stopped` / `Interrupted`，序不变）；线格式 `"interrupted"`；bincode 变体索引只增不改 ⇒ 旧行解码值不变；仅启动标定写入 |
| `packages/desktop/src/types/generated/bindings.ts` + `bindings.zod.ts`（生成物） | 前端值域 | `AgentRunStatus` 再生成：TS union 增 `"interrupted"`、zod literal union 随动；`TurnSummary.status` / `AgentRunRecord.status` 自动跟随，命令签名零改动 |
| `crates/infra/store/src/model.rs` | 零改动面 | `AgentRunRecord` 字段面零改动（值域由枚举承载）；仅随枚举更新注释 |
| `RunRecord` / `calibrate_interrupted_runs` | 零改动面 | change run 域标定与状态词面零改动 |
| `SessionRecord` / `SessionEventRecord` | 零改动面 | 标定不改写会话行与转录（转录不可变） |
| `finish_agent_turn` / `begin_agent_turn` | 零改动面 | 运行期写路径零改动（MUST NOT 写入 `interrupted`） |

### 模块增量：全局库模型组（backend-notification-hub）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块/概念 | 维度 | 关键契约 |
|---|---|---|
| 全局库模型组（`global_models()`） | user | 四模型：`WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord` / `NotificationRecord`（新） |
| `NotificationRecord`（模型） | user | 主键 `id`（事件为幂等串、反馈为前端铸造 UUID）+ 载荷字段 + `read_at`；表与字段说明由 `///` doc 派生；`MODEL_ENTRIES` 登记一行 ⇒ db 查看器零模型特定代码可见；字段面与语义归 desktop-notification-hub |
| `Store` 的通知读写面 | user | `publish_notification` / `list_notifications` / `unread_notification_count` / `mark_notifications_read` / `mark_all_notifications_read` / `retire_run_notifications`；只在全局库实例可用（workspace 实例返回 `StoreError::Db`） |
| `StoreNotificationSink`（`crates/infra/store`） | user | `impl notification::Sink`：落库 + 失败 `eprintln!` 一行降级（通知是旁路，MUST NOT 上抛到业务调用） |
| workspace 库模型组 | workspace | 零改动（`NotificationRecord` MUST NOT 注册进该组） |

### 模块增量：会话系统提示词快照模型与写一次操作面（session-preamble-snapshot）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI） |
|------|------|----------|
| `crates/infra/store/src/model.rs` | 模型定义 | `SessionPreambleRecord`（`id = 19, version = 1`，workspace 维度；主键 `session_id`；`content` / `saved_at`；`///` doc 供 `describe` 派生） |
| `crates/infra/store/src/store.rs` | 模型注册与操作面 | `workspace_models()` 注册（doc 模型计数同步）；`stamp_session_preamble`（写一次，行存在即 `Ok(false)`）/ `find_session_preamble`（主键直查）/ `find_session_summary` 读快照并填 DTO；清单读面零读 |
| `crates/infra/store/src/envelope.rs` | 信封注册 | `MODEL_ENTRIES` 增 `session_preamble`（count / scan / key_fields / schema / walk） |
| `crates/core/agent/src/session.rs` | 出线 DTO（消费方） | `SessionPreambleInfo { saved_at, content }` 与 `SessionSummary.preamble`（见 `desktop-agent-execution`）；本能力不定义 DTO、只提供持久形态 |

### 模块增量：退出显式关库（desktop-startup-store-close）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/store/src/store.rs`（`Store`，改） | 可关句柄 | `db: RwLock<Option<Arc<Database>>>`；私有 `db()` 短锁 clone 句柄（不与嵌套 store 调用互等）；`pub fn close(&self)` 取走句柄（幂等；在途调用持 clone 收尾）；操作面签名零变化 |
| `crates/infra/store/src/store.rs`（`StoreError`，改） | 错误面 | 增 `Closed` 变体（`Display` = `closed: store 已关闭`）；`change_port::fault` 映射 `StoreFault::Db`；`describe::store_err` 走既有 `other` 分支 |
| `crates/infra/store/src/store.rs`（`WorkspaceStores`，改） | 注册表关库 | 增 `closed: AtomicBool`；`for_root` 闸前 + cache 锁内双检；`pub fn close_all(&self)` 幂等关全局 + 清缓存逐库关闭 |
| `packages/desktop/src-tauri/src/shutdown.rs`（新） | 退出钩子 | `shutdown_stores<R>(&AppHandle<R>)`：关库线程 + `recv_timeout(3s)`；超时 `eprintln!` 留痕并放弃（下次修复，UI 不冻结） |
| `packages/desktop/src-tauri/src/main.rs`（改） | 退出接线 | `app.run` 回调在 `RunEvent::Exit` 调 `shutdown_stores`；`ExitRequested` 不关库；`run_return` 零改动 |
| `packages/desktop/src-tauri/src/lib.rs`（改） | 模块面 | `pub mod shutdown;`（main 与测试共用） |
| `crates/infra/store/src/store_test.rs` / `packages/desktop/src-tauri/src/shutdown_test.rs`（新测试） | 回归 | 关库后文件头两标志位断言（非计时）、Closed 面、幂等、外部 Arc 不阻止关库、close_all 闸断新开；mock app 退出钩子端到端 |
| 前端 / bindings / `all_commands!` | 零改动 | 命令名 / 参数 / 返回 / 错误文案零变化；`bindings:export` 逐字节不变 |

### 模块增量：通知渠道配置模型（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.Store` | `packages/desktop/src-tauri/crates/infra/store/src/model.rs`、`store.rs`、`envelope.rs` | `NotificationChannelRecord`（`native_model(id = 21, version = 1)`，`serde(rename_all = "camelCase")` + `specta::Type`，`///` doc 派生；字段 `id` / `kind` / `enabled` / `receiver_type` / `receiver_id` / `receiver_name` / `updated_at`，无凭证字段）；`global_models()` + `MODEL_ENTRIES`（表名 `notification_channel`，user 维度）+ 读写方法（get / upsert） |
