# desktop-archi-model Specification（delta: archi-graph-agent-tools）

## Purpose

模型面只随工具面**换名字面量**，语义零变化：三处「消费面」表述里的 `archi_module` 工具响应改指 `archi_detail`；`ELEMENT_FIELD_NAMES` 的消费侧从已删的 `archi_scaffold` 草稿改指写工具入参 schema；IPC 命令面里「`archi_module` 省略 `element` 时的薄概览」一句改指 `archi_search`（IPC 的 `archi_module` 恒要求 `element`，薄概览只由 `archi_search` 出线）。**IPC 命令名 `archi_module` / `archi_drift` 不改**——它们是命令面字面量，与 agent 工具名是两个独立标识；零新命令、零 DTO 字段；绑定的唯一 diff 是 `ArchiDriftKind` 扩为十值（`apiWithoutPath` 与 master 消费侧种类对账带入的 `globImport`；生成物经 `bindings:export`，随动归 `desktop-archi-drift`）。

## MODIFIED Requirements

### Requirement: ModelGraph 单点构建与投影零改写

图 SHALL 在 `archi` 内**只构建一次**（`ModelGraph`，邻接 / 包含两类边由 petgraph 承载），三个消费面（进程内结构校验、`archi_detail` 工具响应、IPC DTO）MUST NOT 各自再建图、再算环、再推祖先。

消费面 MUST 只做**裁剪型投影**（1-hop 邻域 / 字段子集 / 分页），MUST NOT 重算、MUST NOT 推导、MUST NOT 补默认值。投影 SHALL 由 `archi::dto` 单点提供，命令层与 agent 工具执行体 MUST NOT 自行拼装响应 JSON。

邻域查询 SHALL 提供三项：`dependsOn`（出边）、`dependedBy`（入边）、`children`（直接子元素，按 FQN 前缀一级）；画布的 1-hop 投影 SHALL 由 `ModelGraph` 的邻域查询组合而成（聚焦元素的入边 + 出边 + 直接子元素），MUST NOT 在投影层做二次图遍历求可达性。

#### Scenario: 三个消费面同源

- **WHEN** 同一份含环的模型分别经进程内校验、`archi_detail` 响应与 IPC DTO 输出
- **THEN** 三者对「该模型有环」的结论一致；工具响应与 DTO 的元素 / 关系条数、`modelFile` / `modelLine` 逐一相同

#### Scenario: 投影不补默认值

- **WHEN** 某元素无 `path`、无 `doc`、无 `summary`
- **THEN** 投影输出为空数组 / `null` 的显式字段（不省略字段、不填占位字符串），三面形状一致

#### Scenario: 1-hop 由邻域查询组合

- **WHEN** 以 `Backend.Core.Auth` 为聚焦元素请求画布数据
- **THEN** 返回集中于该元素的出边、入边与直接子元素；非邻域元素不出现在图数据内（计数可机械验证），且该集合由 `ModelGraph` 邻域查询直接组合

### Requirement: 消费面词汇集一致性对拍

三个消费面（进程内诊断集、`archi_detail` 工具响应、IPC DTO）SHALL 对同一份模型语料覆盖**相同的词汇集**。需全覆盖的封闭词汇：

```
element kind   package / module / composite
gate 档        off / warn / strict
api 状态       declared / none
结构诊断       syntaxError / missingField / invalidValue / unknownField /
               duplicateElement / cycle / dependsOnAncestor /
               unknownReference / orphanHierarchy / entryOutsidePath / duplicatePath
边标记         none / unfulfilled / crossKind / exempt
节点标记       none / unfulfilled
```

对拍 SHALL 以一份**含全部词汇**的模型语料驱动三面投影，断言三面的词汇集相等；新增或删除任一词汇而语料 / 投影未同步时对拍 MUST 变红（防「新增一个诊断类型、UI 静默不显示」）。对拍 SHALL 为机械测试（形态沿用 `src/views/changes/flow/run-state.test.ts` 的全词汇出图先例）。

- **词汇组数与历史删除**：「文档诊断 `docNotFound`」一行已随 `docs` 三源退役删除——词汇组数由七组减为六组。谓词不同源：契约判据面另有 `ArchiApiFindingKind`（**十一值**）与 `ArchiApiFinding.category`（开放值集），其词汇对拍归 `desktop-archi-api-check`，MUST NOT 与模型面五组混装进本对拍。
- **`ALL` 全量常量为唯一派生源**：`element kind` / `gate` 档 / **`api` 状态** / 结构诊断四类封闭词汇 SHALL 各自提供全量常量（`ElementKind::ALL`（**三值**）/ `GateTier::ALL` / **`ApiStatus::ALL`** / `DiagnosticKind::ALL`（**十一值**）），且 SHALL 与各自的线格式词函数（`as_str`）逐值对拍。上述常量是**对拍源**：架构会话知识文本（见 `desktop-archi-agent`「架构会话的系统知识注入」）的呈现源是 `archi-knowledge.md`——`kind` 由 `留给判断` 的 bullet 承载（**三值**），`api` 两态语义由散文句承载（`declared` / `none`）；`gate` 值域与缺省档由工具面承载，不进知识文本；结构诊断全量词表不进知识文本。产品源码 MUST NOT 另手抄词表。
- **知识文本的收窄射程**：架构会话知识文本只对 `kind` 与 `api` 承担语义呈现（`kind` 三值 / `api` 两态），`gate` 值域与缺省档不进知识文本；它**不是**结构诊断词的词汇消费面；新增 `kind` 值而 md 未同步、或 md 多出 `ALL` 之外的值 / 改序时，`kind` 的 md ↔ `ALL` 对拍 MUST 变红；`api` 两态句随知识语料同批维护，三面词汇对拍（`ApiStatus::ALL` ↔ DTO）不读 md。
- **`doc` / `entry` 不进词汇对拍**：两者的值域是任意 repo 相对路径（开放集），不是封闭词汇；知识文本只给纪律句，不给词表。`entry` 的三态是**语义**（未声明 / `"none"` / 有值），不是三个封闭词——MUST NOT 把它做成第四个 `ALL` 常量。

可选字段的**线形态**（缺字段 vs `null`）不在本对拍射程内；本对拍只锚定词汇集。

#### Scenario: 语料含全词汇

- **WHEN** 检查对拍语料
- **THEN** 上述每一词汇至少各一条在场（`kind` 三类元素、`gate` 三档、`api` 状态两值、**十一类**结构诊断各一坏点、边标记四值、节点标记两值）；语料 MUST NOT 再含「文档诊断」条目；`domain` 零命中

#### Scenario: 三面（诊断 / 工具 / IPC）词汇集相等

- **WHEN** 同一语料分别经进程内诊断集、`archi_detail` 响应与 IPC DTO 投影
- **THEN** 三面枚举出的词汇集完全相等；任一面的缺失项使测试失败并点名缺失词汇

#### Scenario: 新增词汇未同步即红

- **WHEN** 代码新增一个诊断类型或标记值而语料 / 对拍未同步
- **THEN** 对拍失败（词汇集不等），MUST NOT 静默通过

#### Scenario: 知识文本只承载 kind 与 api 语义

- **WHEN** 取架构会话知识文本（`source = "archi"` 的 `preamble` 内容）并检查其中的封闭词汇
- **THEN** 含 `kind` **三值**语义（bullet 逐值）与 `api` 两态语义（`declared` / `none`）；`gate` 三值与缺省档不出现（由工具面承载）；结构诊断全量词表**不得出现**（`syntaxError` / `missingField` / `invalidValue` / `unknownField` / `duplicateElement` / `cycle` / `unknownReference` / `orphanHierarchy` / `dependsOnAncestor` / `entryOutsidePath` / `duplicatePath` 零命中）；`domain` / `INDEX.toml` 零命中

#### Scenario: ALL 与线格式词逐值对拍

- **WHEN** 遍历 `ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` / `DiagnosticKind::ALL`
- **THEN** 每一项的 `as_str` 产出唯一且与语料词一致；`ElementKind::ALL` 恰 3、`DiagnosticKind::ALL` 恰 11；新增变体未补入对应 `ALL`（长度断言）时测试红

#### Scenario: api 状态词汇三面在场

- **WHEN** 检查对拍语料与三面投影（进程内诊断集 / `archi_detail` 响应 / IPC DTO）
- **THEN** 三面均含 `declared` 与 `none` 两词；知识文本含 `api` 两态语义句（`declared` / `none`）；删掉 `ApiStatus::ALL` 的一项时三面对拍变红

#### Scenario: 五组词汇与契约判据词汇互不混装

- **WHEN** 审查模型面五组词汇与契约判据面词汇（`ArchiApiFindingKind` 十一值 / `category` 七值）的对拍落点
- **THEN** 前者在 `desktop-archi-model` 的三面词汇对拍内（`vocabulary_test.rs`），后者在 `desktop-archi-api-check` 的词汇对拍内；两处 MUST NOT 互相引用对方的 `ALL`，`WarningKind` 在两处都不出现

### Requirement: 元素字段面的机器可读清单

`crates/core/archi/src/parse/toml.rs` SHALL 在 `RawElement` 定义旁定义 `pub const ELEMENT_FIELD_NAMES: [&str; 8]`（顺序 = 字段声明序：`kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`），并经 `parse/mod.rs` 再导出为 `archi::parse::ELEMENT_FIELD_NAMES`（沿 `TomlParser` 的既有重导出形态）。

- **单点不是第二份事实源**：常量是字段白名单的**机器可读副本**，权威仍是 `RawElement` 的字段定义。两者一致性 SHALL 由同 crate 内的源码自证测试机械对拍（`include_str!("toml.rs")` 取 `struct RawElement { … }` 块内的字段名，滤掉 `///` 与 `#[…]` 行），断言**同序同集**——新增 / 改名 / 删除字段而常量未同批更新即红（范式同 `model_test.rs` 的 `element字段数恰十一个` 与 `toml_test.rs` 的 `解析doc白名单源码自证`）。
- **消费侧零手抄（本变更换消费面）**：消费面 SHALL 为**写工具入参 schema 的字段面断言**（`archi_element` 的 `parameters` 覆盖本常量八项），MUST NOT 在测试或产品代码里另抄八个字段名字面量。原消费面「`archi_scaffold` 草稿的字段全集断言」随该工具删除而退役——`archi_scaffold` 在源码、测试与规格内零命中。
- **不是值域词表**：本清单是字段**名**的封闭白名单，MUST NOT 混入 `ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` 一族封闭**值**词表，亦 MUST NOT 进「消费面词汇集一致性对拍」（那几组词表的域是值，不是字段名）。
- **零线面**：常量 MUST NOT 派生 `Serialize` / `Deserialize` / `specta::Type`，MUST NOT 进 IPC 契约、TS bindings、`types` / `ops` 计数（生成物已无索引）与任何生成物。
- **零字段面扩张**：本常量 MUST NOT 被用来放宽字段白名单——`RawElement` 仍八项、`Element` 仍十一项，`deny_unknown_fields` 语义逐字不变；`docs` 类退役键仍 `unknownField`。

#### Scenario: 常量与字段面同序同集

- **WHEN** 读取 `archi::parse::ELEMENT_FIELD_NAMES` 与 `parse/toml.rs` 的 `struct RawElement { … }` 块（字段行取 `///` 与 `#[…]` 之外以 `,` 收尾的行）
- **THEN** 常量恰八项且逐项同序相等（`kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`）；`docs` 在两侧均零命中；测试内不出现另一份手抄的八字面量

#### Scenario: 字段增删未同批更新即红

- **WHEN** 只在 `RawElement` 增加 / 删除 / 改名一个字段，而 `ELEMENT_FIELD_NAMES` 未同批更新
- **THEN** 源码自证测试红，并按集合差指出缺失或多出的字段名——「新增字段未补词典」不再可能以全绿形态漏过

#### Scenario: 消费面换到写工具参数面

- **WHEN** 遍历 `ELEMENT_FIELD_NAMES` 检查消费面断言
- **THEN** 断言对象为 `archi_element` 的 `parameters` 属性键集（八项逐名在场）；`archi_scaffold` 与 `SCAFFOLD_TEMPLATE` 在 `archi` / `agent` 两 crate 的源码与测试内零命中

#### Scenario: 常量不进线面与生成物

- **WHEN** 执行生成（IPC `archi_api_generate`）与 `bindings:export` 并与盘上产物比对
- **THEN** `ELEMENT_FIELD_NAMES` 在生成物内零命中、不计入任何 `types` / `ops` 计数；除本变更已裁决的两处随动（`Backend.Core.Archi.schema.json` 的 8 op / 36 `$defs` 与其生成物 `crates/core/archi/src/lib.i.rs`；`bindings.ts` / `bindings.zod.ts` 的 `ArchiDriftKind` 末两位十值）之外，架构域生成物与绑定面零 diff

### Requirement: IPC 命令面契约（九命令）

命令层 SHALL 提供九个命令，全部为薄包装（沿「三件事纪律」：解析入参 → 调 `archi` / store → 映射错误），MUST NOT 承载领域规则（投影、诊断、diff、API 求差全在 `archi`）：

| 命令 | 入参 | 出参 / 语义 |
|---|---|---|
| `archi_graph` | `root` | `ArchiGraph`：正常态（元素 / 关系 / 标记；元素投影 `ArchiElement` 含 `doc` 模型拷贝，`api = declared` 者恒 `null`；关系投影 `ArchiRelation` 含 `apis` 与 `types` 模型拷贝）或停摆态（诊断清单、零图数据） |
| `archi_module` | `root` + `element` | `ArchiModuleDetail`（与 agent 工具同一投影）：元素 + 邻接 + 子元素 + **`doc`（单值，仅 `api = none` 有值）** + **`api`（并列字段）** + **`fileHash`（声明文件单文件内容哈希）**；`docs` 与 `warnings` 两个位次已退役 |
| `archi_change_summary` | `root` + `change_id` | `Option<ArchiChangeSummary>`：以 change 记录解析 worktree（归档 change 回落主仓根），两侧模型结构 diff；模型目录缺席或两侧等价 → `null` |
| `archi_set_gate` | `root` + `element` + `gate` | 写前校验（结构诊断非空即拒 / 元素存在 / 渲染自证可解析 / 回读一致）通过后原子写回该模型文件，并顺带把该文件首部注释的「（N 元素 / M 关系）」计数括号按重解析结果回填；失败零写入并显式 `Err` |
| `archi_drift` | `root` + `mode` | `ArchiDriftReport`：全量 / 增量两模式同源判定（`mode` = `full` \| `incremental`）；命令层零判定规则 |
| `archi_file_tree` | `root` | `ArchiFileTree`：仓库源文件与模块根的扁平条目投影（左栏文件树，契约归 `desktop-archi-file-tree`）；结构诊断非空 → `Err` |
| `archi_api_check` | `root` | `ArchiApiCheck`：两类生成物与契约渲染结果的**三类差异**（`mismatched` / `orphaned` / `missing`）+ `meta`；零写盘（契约归 `desktop-archi-contract-panel`） |
| `archi_api_generate` | `root` | `ArchiApiWriteOutcome`：把应生成物写盘（`written` / `unchanged` 两列）；**只增只改、从不删文件**；结构诊断非空 → `Err` 且零写盘 |
| `archi_relation` | `root` + `from` + `to` | `ArchiRelationDetail`：模型面（`from` / `to` / `description` / `mark` / `reason` / `modelFile` / `modelLine` / `declared`（= 模型 `apis ∪ types`））+ 事实面（`used`）+ 两桶（`usedNotDeclared` / `declaredNotUsed`，按消费侧种类严格对账后取并集）+ `occurrences`；**零写盘**、命令层零判定规则（求差调 `drift` 的 `api_buckets_by_kind` 同一装配）；**零新增字段**（`types` 不进 detail，声明清单从图载荷读；纯 `types` 边与 `apis` 边同权取事实面） |

文档正文读取 SHALL 由通用 `commands::fs::read_file`（见 `desktop-file-read`）按绝对路径承担：架构域不持有专用文档读取命令，原 `archi_read_doc`（关联集成员校验 + 读盘）与关联集路径集函数 `dto::linked_doc_paths` 均已退役。

- 全部命令 SHALL 带显式 `root`（MUST NOT 依赖「当前选中 change」一类隐式上下文）；错误面 SHALL 为 `Result<T, String>`（沿既有命令面口径）。`archi_relation` 的两个 FQN 入参 SHALL 显式给定（MUST NOT 由「当前聚焦元素」一类隐式上下文推导），元素或关系缺席即 `Err` 并点名。
- `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_relation` MUST NOT 写盘；写命令 SHALL 恰为两条——`archi_set_gate`（只改 `gate` 单字段 + 该文件表头注释的计数括号回填，零其它字段改写）与 `archi_api_generate`（只写四类生成物，零删除），其余七条 MUST NOT 触碰磁盘。
- **`archi_module` 的 `fileHash` 并列字段**：`ArchiModuleDetail.fileHash: String`（`sha256:<hex>`）SHALL 为「该元素声明文件的当前内容哈希」，与 `drift::file_hash` **同一函数产出**（命令层零新增计算逻辑，投影在 `dto::module_detail` 内完成）。它是 agent 写工具 `expect` 的**读侧闭环**——同一字段名、同一函数、同一前缀；MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合，非同粒度），MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。薄概览条目 MUST NOT 携带该字段。
- **`archi_set_gate` 与写工具同实现**：该命令 SHALL 走与 agent 写工具**同一** `plan_element_upsert`（取 `WriteOutcome.write` 落盘），产出的文本 SHALL 与 `archi_element(gate = …)` 逐字节相同；命令面 MUST NOT 暴露 `expect`（前端单会话、无并发写场景，暴露只增 IPC 面）——该省略 MUST NOT 被读作「命令面绕过乐观锁校验」（校验点在同一 `plan_*` 入参，`None` 即不校验）。
- `archi_relation` 是一次按需事实取样，不是一次检查：它 MUST NOT 组装 / 落盘 `ArchiDriftReport`，MUST NOT 产出 `status` / `passed`，MUST NOT 缓存跨调用结果；扫描面 SHALL 限于 `from` 元素 `path` 下的源文件（机制借 `ScanInput.mode = Incremental` 的 `changed` 白名单，字面语义即「只扫其中的源文件」），看护配置经既有 `drift::config::load_config` 单点读取（MUST NOT 第二份配置解析），目标归属仍走既有 `OwnerIndex`（不解析目标）。`used` SHALL 取该次扫描 `edges` 中 **`(from, to)` 命中**的那些边的 `names` 并集（去重 + 字典序），`occurrences` 取同一批边（复用既有聚合形状）；扫描顺带产出的 `findings` / `unmatchedFiles` / `unresolved` MUST NOT 进入响应。两桶求差 MUST NOT 另写一份：与 drift 对账共用 `drift` 的 `edge_used_for` + `api_buckets_by_kind`（零第二套判定、零第二套种类分类）。**该 `edge_facts` 单点同时供 `archi_trace(edge)` 复用**（agent 面见 `desktop-archi-agent`「archi_trace 只读工具的拓扑契约」）。
- `archi_set_gate` MUST NOT 出现在 `mode = full` 的前端调用路径（只读视图约束由前端承载、由命令可用性背书——命令本身不区分模式）；`archi_api_generate` 同理只在 `mode = incremental` 的前端调用路径出现（生成权限归 `desktop-archi-contract-panel`）；`archi_relation` 属只读取数，两处挂载点均可用（呈现归 `desktop-archi-canvas`）。
- 九个命令 SHALL 登记进命令清单并随 `bindings:export` 生成到 `bindings.ts`（再生成后入库，过期由提交前 `git status` / `git diff` 人工核对——零 diff 守卫已退役，`check` 链只前置重导出、不做生成物比对）。命令清单与出线类型清单的机械守卫（`bindings/mod_test.rs`）SHALL 在同一 change 内随动（条数断言只作清单长度连带核对，MUST NOT 作为语义判据）。**本变更命令清单仍九条、零新增命令、零新增 DTO 类型**：字段级 diff 为零（agent 侧工具改名不出 IPC 面）；绑定面的唯一 diff 是 `ArchiDriftKind` 扩为十值（`apiWithoutPath` 与 `globImport` 在末两位，见 `desktop-archi-drift`「报告结构与 status 五值」）。
- **`ArchiElement.doc` 的授权进场口径**：判据 / 纳管 / 检索的入参是 `ArchiElement` 而非模型 AST，故 `paths::carrier_path`、`api::doc_facts`、`api::gating_findings` 的 `none` 支与 `check` 的两支求值都只能从该字段取 `doc` 事实——它是**同一事实的投影拷贝**，不是第二个事实源：与 `ArchiModuleDetail.doc` 同值同源（均拷自模型 `doc` 原文），`api = declared` 元素恒 `null`；`ArchiElementBrief` MUST NOT 带 `doc`（薄条目仍只有 `fqn` / `kind` / `gate` / `api` / `summary` 五项），`ArchiApiRef` 逐字不变。
- **`ArchiRelation.apis` / `ArchiRelation.types` 的授权进场口径**：画布侧需要「这条边声明了哪几个名字」才能在点开前先呈现声明清单（两张清单并列），故 `ArchiRelation` SHALL 带 `apis: Vec<String>` 与 `types: Vec<String>`（模型字段的拷贝、缺省空数组、**字段不省略**）；两者都是**同一事实的投影拷贝**，不是第二个事实源，投影 MUST NOT 归一 / 排序以外的改写（顺序由模型原文保留，比对在 `archi` 判定侧做）。`modelFile` / `modelLine` MUST NOT 随这两个字段一起进 `ArchiRelation`（142 条边的图载荷不为「点开才用的两个字段」付账）——它们只在 `ArchiRelationDetail` 出线。**`ArchiRelationDetail` 零新增字段**：`declared` 取 `apis ∪ types`（事实面两桶按消费侧种类严格对账后取并集），`types` 不进 detail——面板从图载荷的 `ArchiRelation.types` 读声明清单；纯 `types` 边与 `apis` 边同权发起 `archi_relation`。
- **`archi_module` 的 `api` 并列字段**：`ArchiModuleDetail` 的并列字段 `api`（`ArchiElement` 与薄概览条目同步带 `api` 状态），语义为「该元素的契约是否在案」——按 `<archi_models_dir>/<分层目录…>/<叶段>.md` 约定定位（模型声明迁入 `graph/model/` 后，`models/` 即契约资产目录，契约落其 `<分层目录…>/` 子目录内），文件不存在即 `status = none`（零配置，且「有契约 / 无契约」成为可枚举事实）。字段结构与定位规则定义归 `desktop-archi-api`，本能力只登记「`archi_module` 出参形状扩展、命令层仍零领域规则」。该字段 MUST NOT 承载协议正文（契约正文与模块文档正文同一通路：由调用方经 `read_file` 自取）。
- **`archi_module` 的 `doc` 并列字段**：`ArchiModuleDetail.doc: Option<String>` 为 repo 相对 POSIX 路径单值（无 `title` / `kind` / `source`），**只有 `api = none` 元素会填**；`api = declared` 元素的入口文档走既有 `api.contractPath`，MUST NOT 在 `doc` 里重复出线（否则元素信息面板会出现两条入口文档）。

#### Scenario: 读命令零写盘

- **WHEN** 依次调用 `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_relation`
- **THEN** 磁盘字节零变化（模型、源码、文档与四类生成物均只读）；取数结果与 `archi` 投影逐字段一致（命令层零改写）

#### Scenario: doc 单值与 docs 退役在出参可辨

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、以及 `api = declared` 的元素调用 `archi_module`
- **THEN** 前者 `doc` 为该路径串；中者 `doc = null`（字段不省略）；后者 `doc = null` 且入口文档只经 `api.contractPath` 出线；三者响应内 MUST NOT 出现 `docs` 数组、MUST NOT 出现 `warnings` 数组

#### Scenario: 元素投影携带 doc 模型拷贝

- **WHEN** 分别取 `archi_graph` 的 `elements[]`、`archi_module` 的 `element`，以及**薄概览条目**（`ArchiElementBrief`，本仓由 `archi_search` 出线；agent 侧 `archi_detail` 已不出薄概览）
- **THEN** 前两者的元素对象均含 `doc` 字段：`api = none` 者为模型原文、`api = declared` 者为 `null`（字段不省略），且 `archi_graph` 与 `archi_module` 对同一元素给出同一个值；薄概览条目零 `doc` 字段（五项不变）

#### Scenario: 关系投影携带 apis 与 types 模型拷贝且不带声明行号

- **WHEN** 分别取 `archi_graph` 的 `relations[]` 与 `archi_relation(root, from, to)` 的响应（同一元素对，模型写了 `apis = ["AgentInput", "SessionPanel"]` 与 `types = ["ArchiGraph", "ArchiRelation"]`）
- **THEN** 前者的 `ArchiRelation.apis` 与 `ArchiRelation.types` 逐字等于模型原文（字段不省略，空则 `[]`），且 MUST NOT 含 `modelFile` / `modelLine`；后者的 `declared` 等于 `apis ∪ types`（`apis` 在前、`types` 在后，各自原文序）并另带 `modelFile` / `modelLine`（指向该 `[[relation]]` 的 `from` 键行）；后者 MUST NOT 含 `types` 字段（detail 字段面零变化）

#### Scenario: gate 写回原子与零残留

- **WHEN** 调用 `archi_set_gate` 改合法元素的 `gate`，以及以非法值 / 不存在元素调用
- **THEN** 前者目标行变为新档位且其余内容与注释逐字保留（唯一例外：首部注释块的「（N 元素 / M 关系）」计数括号按重解析结果回填，计数本就准确时零差异）；后者显式 `Err` 且该文件字节零变化（校验先于任何写动作）

#### Scenario: archi_module 出参带 api 并列字段

- **WHEN** 调用 `archi_module(root, element = "Backend.Infra.ArchiRuntime")`（该元素契约在案）与另一无契约元素
- **THEN** 前者 `api.status = "declared"` 且 `contractPath` / `schemaPath` 指向 `<archi_models_dir>/Infra/` 下的实际文件；后者 `api.status = "none"` 且三个路径字段为 `null`；两者其余字段（元素 / 邻接 / 子元素 / `doc` / `fileHash`）语义按本条要求，命令总数仍为九个

#### Scenario: fileHash 与写工具一致

- **WHEN** 对同一元素分别取 `archi_module` 的 `fileHash` 与 `drift::file_hash(该元素声明文件)`
- **THEN** 两者逐字相等（同函数同前缀）；把 `archi_drift` 报告的 `modelHash` 与之比较则不等（不同粒度，MUST NOT 互比）；命令层零新增哈希实现

#### Scenario: 九命令在册且恰两个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰九条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_set_gate` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate` / `archi_relation`），每条各有对应包装；源码中含写盘调用的命令恰为 `archi_set_gate` 与 `archi_api_generate` 两条；本变更零新增命令、零新增 DTO 类型；`bindings.ts` 的唯一 diff 是 `ArchiDriftKind` 扩为十值（`apiWithoutPath` 与 `globImport`，生成物经 `bindings:export`）

#### Scenario: archi_relation 与 archi_drift 同一两桶

- **WHEN** 对同一 `(from, to)` 分别取 `archi_relation` 的两桶与 `archi_drift` 报告中该元素对的条目（模型写了三项目、代码只用其中两项且多用了一项，`from.gate = warn`）
- **THEN** `archi_relation` 的 `declaredNotUsed` 恰为该一项、`usedNotDeclared` 恰为多出的那一项，与漂移面的 `warnings[].kind = undeclaredApi` 逐名一致（两桶按消费侧种类严格对账，调同一 `api_buckets_by_kind`）；`archi_relation` 的响应内零 `status` / `passed` 字段；同一纯函数（`edge_facts`）在 agent 面供 `archi_trace(edge)` 复用

## Module Contract

### `Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/dto.rs` / `src/dto_test.rs` | 改 | 删 `module_overview`（`to_brief` 保留给 `archi_search`）；三面词汇对拍的「工具响应」面对拍对象改 `archi_detail` 的投影 |
| `src/relation.rs` | 改 | 抽 `edge_facts(root, from, to)` 单点（关系声明可空；名字避开生成器派生的 `PairFacts` 别名），`relation_detail` 与 `archi_trace(edge)` 共用 |
| `src/drift/mod.rs` | 零改动 | 判定面与报告字段面逐字不变（本批只加一类 `modelWarnings`，归 `desktop-archi-drift`） |
| `src/parse/toml.rs` | 改 | `ELEMENT_FIELD_NAMES` 的 doc 指路从 `archi_scaffold` 草稿改为 `archi_element` 参数面；`validate_path` 的单条上限判据改走 `ElementKind::allows_multiple_paths()`（与 `requires_path()` 同批收口），常量本身与源码自证逐字不变 |
| `src/parse/toml_test.rs` | 零改动 | `ELEMENT_FIELD_NAMES` 的源码自证（同序同集）逐字不变；消费侧断言在 `archi_element` 的参数面（`agent` crate），不在本文件 |

`Backend.Shell` 与**命令面**零改动（禁止修改模块，见 proposal）：九命令名与签名逐字不变（`archi_module` / `archi_drift` 是 IPC 命令名，与 agent 工具名是两个独立字面量），`archi_module_inner` 仍只调 `dto::module_detail`；绑定面唯一 diff 是 `ArchiDriftKind` 扩为十值（`apiWithoutPath` 与 `globImport`，生成物经 `bindings:export`，归 `Desktop.GeneratedBindings`）。
