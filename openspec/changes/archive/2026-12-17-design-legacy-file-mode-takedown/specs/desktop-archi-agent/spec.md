# desktop-archi-agent Delta

## ADDED Requirements

### Requirement: 冷启动建模型（无模型目录的首元素写面）

没有模型（模型声明目录缺席）的 workspace 是合法冷启动态——legacy 文件模式退役后，无模型工作区 SHALL 经写面建模型走出冷启动：`archi_element` 在 `create = true` 且模型声明目录缺席时 SHALL 自动建出目录并新建文件（改法 A：局部放行 + `commit` 建目录；不动 `write_atomic`）：

- **建出范围与落点**：目录建出 SHALL 发生在写工具的落盘单点处（`commit` 在 `write_atomic` 之前 `create_dir_all` 目标文件父目录），只建到目标文件父目录一级、不越根；`sdk/atomic.rs::write_atomic` 的「父目录缺失即 `Err`」纪律 MUST NOT 改动（壳层配置写面语义不变，`src/commands/atomic_test.rs` 的两条断言保持绿）。
- **`create` 语义**：`create = true` ⇒ 目录缺席不再拦（`TargetInvalid` 的「目录缺席」臂只在 `create = false` 时成立）；`create = false`（缺省）且目录缺席 ⇒ 仍 `Err`（判据句含「不存在」并指路 `create = true`）；空模型目录（在但为空）行为不变（照常 `Ok`）。
- **建目录失败**：`create_dir_all` 失败 SHALL 以 `Err` 返回，文案点名「目录创建失败（路径）：错误」（对齐生成物写面的文案族），MUST NOT 退到「写入临时文件失败」。
- **冷启动首元素的形态约束（既有，不改）**：首个元素只能单段 FQN + 显式 `file` + `create = true`——多段 FQN 先撞 `ParentMissing`（祖先须显式声明，MUST NOT 自动补声明祖先）；单段 FQN 省略 `file` ⇒ `TargetInvalid`（新建必须给出 `file`）。
- **保护闸与写权面零变化**：`ProtectRules::evaluate_target`（纯字符串判定、不碰盘）与 `model_write_lock`（`**/graph/model/**` 文件 glob）的判据与文案逐字不变；建目录不新增规则、不开新写权口子——谁有权写模型 = 谁有权建目录。
- **warnings 不阻断**：冷启动的 `warnings` 不拦写入（`docMissing` 文案指向 `archi_contract(action = "bootstrap")`；首个 `package` 无 path 的 `noPath` 提示是既有文案，本变更不改）。
- **知识 / 描述随动**：`archi-knowledge.md` 补冷启动句（见「架构会话的系统知识注入」）；`archi_element` 的 `file` / `create` 参数描述补「模型声明目录不存在时自动建出」（见「archi 写工具面」）。

#### Scenario: 目录缺席 + create=true 冷启动成功

- **WHEN** 在模型声明目录不存在的根上调用 `archi_element { action: "upsert", element: "Backend", kind: "package", file: "01-backend.toml", create: true }`
- **THEN** 调用 `Ok`：模型声明目录被建出、`01-backend.toml` 落盘（表头 `# 01-backend（1 元素 / 0 关系）` + `[element.Backend]` / `kind = "package"`）、响应 `created = true`、`hash` 为新值；`warnings` 不阻断（含 `docMissing`；`noPath` 属既有文案）

#### Scenario: 目录缺席 + create=false 仍拒

- **WHEN** 在模型声明目录不存在的根上省略 `create`（或给 `create: false`）调用 `archi_element { action: "upsert", element: "Backend", kind: "package", file: "01-backend.toml" }`
- **THEN** 返回 `Err`（`EditError`，E4 落点层），判据句含「不存在」并指路 `create = true`；零落盘（目录未被建出）

#### Scenario: 多段 FQN 无父与单段省略 file 不变

- **WHEN** 冷启动（目录缺席或空模型）分别以多段 FQN 无父（`Backend.Core` + `file` + `create=true`）与单段 FQN 省略 `file` 调用
- **THEN** 前者 `Err` `ParentMissing`（祖先须显式声明，MUST NOT 自动补声明祖先）；后者 `Err` `TargetInvalid`（单段 FQN 无父，新建必须给出 `file`）——冷启动首元素只能单段 FQN + 显式 `file` + `create = true`

#### Scenario: 建目录失败文案点名

- **WHEN** 模型声明目录因权限 / 只读盘建不出来
- **THEN** 返回 `Err`，文案含「目录创建失败（路径）：错误」形态（错误串来自 `create_dir_all`），MUST NOT 落为「写入临时文件失败」

#### Scenario: write_atomic 与壳层语义零变化

- **WHEN** 审查 `sdk/atomic.rs::write_atomic` 与壳层 `src/commands/atomic` 的差异
- **THEN** `write_atomic` 的「父目录缺失即 `Err`」语义逐字不变（`src/commands/atomic_test.rs` 的两条断言保持绿）；建目录只在 `archi_tool.rs::commit` 内、`write_atomic` 调用之前发生；保护闸（`ProtectRules`）与写权锁判据零改动

#### Scenario: 空模型目录（在但为空）行为不变

- **WHEN** 模型声明目录在但为空（零 `*.toml`），以单段 FQN + `file` + `create = true` 调用 `archi_element`
- **THEN** 照常 `Ok`（既有行为）；空模型是合法起点，零诊断不拦截

## MODIFIED Requirements

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**：三资产分工 + 模块文档要点 + 拓扑 / 登记两层 + 设计顺序 + 三条不可越界 + 工具面 + 留给判断：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景」（理由）。文档以跨 api 视角写、不按单个接口叙事；单个 api 的语义与约束归 schema 描述位。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。
- **模块文档要点（C）**：文档五类内容——定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界，含不归它管的事项）/ 模块内共识（错误处理、并发、生命周期、命名）/ 关键状态、枚举与配置 / 特殊场景（条件 → 反应，按 Q&A 记）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进 schema 描述位（如 `x-function.description`），类型与签名形状由 schema 承载，文档只写跨 api 的取值语义、默认值与迁移条件。
- **拓扑 / 登记两层**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字，分 `apis`（跨边使用的导出名）与 `types`（跨边引用的类型名）两类；关系方向 = `from` 依赖 `to`）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 元素身份是 FQN、目录只是布局；`summary` 写一句话定位、`desc` 写关系原因，展开的理由与场景归模块文档。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（模块文档）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由（模块级）**——`x-function.description` 写单个 api 的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标：文件或目录 → 归属 · 资产在盘 · 缺口 / `archi_check` 判定：哪里违反判据）；**两格例外**（`archi_trace` 追依赖与影响面 / `archi_contract` 契约产物起草与生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读六件」、MUST NOT 用相位名 / 检查点排布教学；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`；句内零目录字面量，方位在程序追加段）；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物 → `archi_contract`。**读法**：接口看键名即定义、不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑；**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_detail` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_contract` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_check` 非空即逐条修（给范围缩小）；`archi_contract`（`bootstrap`）查契约草稿仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填，非法由 `archi_check` 点名。生成物只有两类（入口同级 `.i.rs` / `.i.ts`），由接口定义渲染——架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；**`api` 两态：`declared` 承诺接口面、`none` 显式无接口面；留白 = 空 schema 在盘，schema 文件不在盘 = 缺失，两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `kind` 的值域 SHALL 由工具面承载（参数 `description`）；`api` 两态语义以散文句进骨架（`declared` / `none`），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）——`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属**工具面纪律句**（写工具参数 `description`），不是值域行；判据长表 MUST NOT 复制进知识文本。
- **`path` / `entry` 的语义句 MUST 在骨架内**：骨架 SHALL 含「`path` = 元素覆盖哪些代码（目录或文件，模块必填、可多条）」与「`entry` = 元素的唯一出入口，三态：省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内」两句；MUST NOT 出现 `domain`、`INDEX.toml`、「入口三态解析链（约定默认）」三类词——`kind` 只剩三值，入口不再由盘面约定推导。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**，枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**判据档位与检查点知识 MUST NOT 进骨架**。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案同批更新。**本变更净变来源**：工具面段 `config.json` 句改写（两键 + `checks` 必填 + 两形态 + `reason` 必填；`pathRules` 整句删除）⇒ 骨架 / 全文两精确值与两门限四数按新实测同批重冻。超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一。**本次冷启动句进骨架**：工具面段补冷启动指引一句 ⇒ 两处精确 `assert_eq!` 与两处门限文案按重测值同批重冻；**门限 9020 / 9209 与派生段 189 B 不动**（余量 783 B，一句话放得下）。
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

#### Scenario: 冷启动指引句在场且体量锚同批重冻

- **WHEN** 对骨架做关键词断言并取 `knowledge()` 输出与骨架字节
- **THEN** 工具面段含冷启动指引句（无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素；首元素只能单段 FQN + 显式 `file`）；句内零目录字面量（模型声明目录方位仍只在程序追加段）
- **AND** 骨架与全文两处精确 `assert_eq!` 与门限文案按重测值同批重冻、门限 9020 / 9209 与派生段 189 B 不动

### Requirement: archi 写工具面（元素 upsert / delete 与关系 upsert / delete）

SDK 引擎 SHALL 提供两个专用**写**工具（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验）：`archi_element`（元素 upsert / delete，可内联出边）与 `archi_relation`（单条关系 upsert / delete）。执行体 SHALL 在 `sdk/archi_tool.rs` 的 `ArchiContext`（第六、七臂），与五只读工具（`detail` / `search` / `resolve` / `trace` / `check`）共用同一 per-turn 上下文与同一 `cap_result` 上限单点：

```jsonc
{ "name": "archi_element",
  "action":   "必填，封闭二值：upsert / delete",
  "element":  "必填，元素完整 FQN",
  "kind":     "enum ← ElementKind::ALL；新建必填，已存在时省略（给了即 ElementAlreadyExists）",
  "api": "enum ← ApiStatus::ALL",
  "path":     "string[]（不传 = 不动；空数组 = 清键）",
  "entry":    "string | null（null = 清键）", "doc": "string | null",
  "summary":  "string | null", "metadata": "object<string,string>（空对象 = 清键）",
  "relations": "[{ to（必填）, desc?, apis?, types?, action? }]（缺省 action = upsert，另一值 delete）",
  "expect":   "sha256:<hex>（可选：目标文件当前内容哈希；省略 = 不校验）",
  "file":     "模型声明目录一级 *.toml（新建落点覆盖；既有元素只允许同值）",
  "create":   "bool（新建文件需显式许可；缺省 false；模型声明目录缺席且 create = true 时自动建出）",
  "cascade":  "bool（仅 action = delete；缺省 false）" }

{ "name": "archi_relation",
  "action": "必填，upsert / delete", "from": "必填", "to": "必填",
  "desc":   "string | null", "apis": "string[]", "types": "string[]", "expect": "sha256:<hex>（可选）" }
```

- **平铺 schema、逐字段 `description`**：两工具的 `parameters` SHALL 为平铺对象（MUST NOT 用 `oneOf`，MUST NOT 把元素面与关系面合成一个工具——两面字段完全不相交，合一只能靠大量互斥可选位）；每个字段的 `description` SHALL 写明缺省与陷阱（`path` 的基数随 `kind`、`metadata` 值须为字符串、`relations[].action` 缺省 `upsert`、`cascade` 仅 delete、`doc` 仅 `api = none` 可写、`file` 缺省落父元素文件、`create = true` 且模型声明目录缺席时自动建出目录（冷启动首个元素只能单段 FQN + 显式 `file`）、`apis` / `types` 均为「省略 = 不动，`[]` = 清键」且 delete 项不得携带）。
- **值集派生**：`action`（二值）/ `kind` / `api` / `relations[].action` 的合法值 SHALL 由封闭词表派生（`ElementKind::ALL` / `ApiStatus::ALL` / 两处二值词表），MUST NOT 手抄字面量。
- **下发面**：两工具 SHALL 只在 `(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` 与 `source = "archi"` 臂下发（矩阵见「archi 工具面注入与 (phase, role) 矩阵」）；其余相位与来源 MUST NOT 下发，调用由成员校验拒绝。
- **档位**：两者 SHALL 归 `ToolTier::Write`（`default` 档拒绝、`acceptEdits` / `bypassPermissions` 放行）——与 `write` / `edit` 同档；MUST NOT 为两者单开档位。
- **写面语义全在 `desktop-archi-model`**：三态（省略 = 不动 / `null` = 清空 / 值 = 设值）、内联出边的四条约束、落点四情形、`cascade` 的**单文件闭包**、`expect` 乐观锁与 `hash` 回传、**写入序不变量（子树连续 / 关系组连续 / 新边落组尾）**，SHALL 由 `archi::edit` 的写回原语族承载；本工具 MUST NOT 自拼 TOML、MUST NOT 重实现任一判据（含 `path` 形态、`kind × path` 基数、`apis` / `types` 值面与跨清单同名），MUST NOT 自行计算搬迁块。执行体 SHALL 只做「入参 → `ElementSpec` / 关系三态 → `plan_*` → 落盘 → 响应装配」。
- **落盘单点**：执行体 SHALL 以 `write_atomic` 单点落盘（临时文件 + 重命名，与壳层命令面共用同一实现），MUST NOT 复制第二份「临时文件 + rename」逻辑，MUST NOT 在 `archi` crate 内出现写盘调用。**模型声明目录缺席且 `create = true`**：写盘前 SHALL 在目标文件父目录缺席时 `create_dir_all` 建出（只建到目标文件父目录一级，不越根），失败文案点名「目录创建失败（路径）：错误」；`write_atomic` 自身的「父目录缺失即 `Err`」纪律 MUST NOT 改动（壳层配置写面语义不变）。
- **写保护射程**：解析出的目标文件 SHALL 过**同一** `ProtectRules`（内置 → 会话 → 用户三段序、首命中即拒、拒串沿用既有族），判定细则归 `desktop-write-protection`「会话级写入禁区（相位锁）」；MUST NOT 另立规则集或第二份文案。
- **成员校验与上下文**：两工具 SHALL 走既有成员校验（调用名 ∉ 本轮 definitions ⇒ `tool_unavailable` + `is_error` 回灌，run 不中断）；archi 上下文铸造判据 SHALL 由「名字清单含任一 archi 工具名」表达（八名逐一在场，MUST NOT 漏掉新增两名）。
- **工具描述面（四件事）**：两工具的描述 SHALL 说明——① 写盘是原子的且**坏文本不可产出**（自证链，零落盘）；② `expect` 的用法与 `hash` 的闭环（「上一轮响应的 `hash` 或 `archi_detail` 的 `fileHash` 可直接作 `expect`」）；③ `cascade` 只作用于**同一模型文件**内的子树与边；④ **写入会把目标文件归一到规范序**（子树连续 + 关系组连续，见 `desktop-archi-model`「写入序不变量」）——手改拆开的子树会在下一次工具写时被合回，顺带搬家的块经响应 `reordered` 报出（`moved` 真值、`blocks` 有界）。描述 MUST NOT 复述字段形态长表（形态归**各参数 `description`**——原 `archi_scaffold` 词典已删），MUST NOT 教学规范序算法。

#### Scenario: 两写工具在册且档位与下发面对齐

- **WHEN** 审查挂载清单与三个写权装配面的 definitions
- **THEN** `archi_element` / `archi_relation` 均在册且 `ToolTier::Write` / `ToolExec::Archi`；`(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `source = "archi"` 四处 definitions 含两者，`RunStarted.tools` 逐名一致；`(implement, executor)` / `(dev-design, evaluator)` / `(code-analyze, evaluator)` / `explore` / `debug` 零下发且调用被成员校验拒绝（`default` 档下写权相位调用亦被档位拒绝——与 `write` 同款）
- **AND** 五只读工具的档位归属（`ToolTier::Read`）与各自下发面按新矩阵逐格成立

#### Scenario: 元素 upsert 走通工具面

- **WHEN** 调 `archi_element { action: "upsert", element: "Backend.Core.Billing", kind: "module", path: ["./src-tauri/crates/core/billing/src/"], summary: "计费域" }`
- **THEN** 模型文件新增该元素表（字段按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序），响应含 `created = true`、`changed` 覆盖给予的字段、`file` 落父元素所在文件、`hash` 为新值、`reordered.moved ≥ 1`（该元素的父已有后续兄弟，故新表被规范到父的子树区间内）；再以同值调一次 ⇒ `created = false`、`changed = []`、`reordered.moved = 0`、盘上字节零变化

#### Scenario: 内联出边与独立关系工具等价

- **WHEN** 对同一 `(from, to)` 分别用 `archi_element { relations: [{ to: X, desc: "…", apis: ["A"], types: ["T"] }] }` 与 `archi_relation { action: "upsert", from, to, desc: "…", apis: ["A"], types: ["T"] }`
- **THEN** 两者产出的模型文本**逐字节相同**（同一 `apply_*`），两响应的 `reordered` 也逐字段相同（元素面首元素 FQN 与关系面 `from` FQN 各自口径）；`relations` 四计数与入参数组长度守恒；内联边已声明在**别的**模型文件时前者 `Err` 点名该文件并指向 `archi_relation`，后者照常改写

#### Scenario: 级联只作用于同一模型文件

- **WHEN** 对含子元素与出入边、且整棵子树全在同一文件内的元素调 `archi_element { action: "delete", cascade: true }`；另对一个子元素或某条边声明在**另一**模型文件的元素作同样调用
- **THEN** 前者删净子树与相关边、该文件表头计数随动、其余内容逐字保留；后者 `Err` 点名跨向的文件与阻塞项、**零落盘**（盘上字节零变化）

#### Scenario: 值域与上限在入参面即拒

- **WHEN** 分别以 `action: "patch"` / `kind: "service"` / `api: "partial"` / `relations: [{ to: X, action: "keep" }]` / `cascade: true` 配 `action: "upsert"` / 超过八行上限的任一字段（含 `relations[].types` 33 项、单名 129 字符）调用两工具
- **THEN** 一律 `Err` 且**零落盘**；值域错误点名该参数的合法值（由 `ALL` 派生），上限错误点名字段与上限值；`default` 档下更早由档位拒绝

#### Scenario: 描述面四件事齐备且不教算法

- **WHEN** 取两工具的 `description`
- **THEN** 各含「坏文本不可产出」「`expect` / `hash` 闭环」「`cascade` 同一模型文件内」「写入归一到规范序 + `reordered`」四组要点；零字段形态示例（`kind = ` / `[[relation]]` / `path = [` / `metadata = {`）、零规范序算法描述（不含「DFS」「`position`」「`ArrayOfTables`」一类实现词）、零 `archi_scaffold` 指路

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

- **`warnings` 恒在场**：`archi_element` 的判据与降噪不变式归 `desktop-archi-model`「写面反馈判据（六条 warnings 与降噪不变式）」；本工具只负责把它序列化进响应（`kind` / `severity` / `message` 三字段，`kind` 与 `severity` MUST NOT 在此另作裁剪或重定档）。**判据集是六条，第 6 条的 `kind` 为 `duplicatePath`**——同一判据在写面与装载期共用一个诊断词，条件是「同根 ∨ 同入口」两条；工具面 MUST NOT 硬编码 kind 白名单，`warnings[].kind` 的取值面因此横跨三套封闭词汇（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`）。**档位分叉显式在此登记**：同一个 `duplicatePath` 在写面是 `warn`（只提示）、在装载期是**结构化诊断**（整图停摆、读面 `is_error`；报告面落在 `model.structuralErrors`）——这是「此刻能不能改模型」的设计选择，不是本工具的缺陷；工具 MUST NOT 为对齐装载期而把写面档位改成 `error`。`archi_relation` 的 `warnings` SHALL 恒为空数组。**写入序规范化 MUST NOT 新增 warning 条目**（它不是判据）。
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` / `types` 的子集。**`changed` 空而盘上字节变化是正当形态**（首次把含历史错位的文件规范化），判据取 `changed` 空 **且** `reordered.moved = 0`。
- **`reordered` 恒在场**：`{ moved, blocks }`——`moved` 为本次搬迁的**块数真值**（永不截断），`blocks` 为各块首元素 FQN（元素面）/ `from` FQN（关系面），按文件序、**cap 8 项**（超出即截断，MUST NOT 附「…等 N 项」文本）；零值时也写 `{"moved":0,"blocks":[]}`（MUST NOT 省略字段）。语义与 cap 归 `desktop-archi-model`「模型写回原语族」的产出形状条，本工具 MUST NOT 在执行体内另算。
- **`archi_relation` 的响应是薄形**：`{ warnings（恒空数组）, action, from, to, file, hash, created, changed, reordered }`——**键面恰九项**；MUST NOT 携带 `relations` 四计数与 `counts` / `model`（一次写只动一条边，计数另经 `archi_resolve.model` 取，不为一行数据付全量重解析）。`reordered` 照带（规范化已在 `apply_*` 内完成，零额外解析）。
- **`relations` 四计数**：`created + updated + deleted + unchanged` SHALL 恒等于入参 `relations` 数组长度（可直接断言的守恒式）；未给 `relations` 时四项皆 `0`（字段不省略）。
- **`counts` / `model`**：`counts` SHALL 等于写后该文件的重解析计数（与表头括号数字同源），`model` SHALL 等于全模型计数（前值 ± 本次增量），两者 MUST NOT 独立于重解析结果另算。
- **`hash`**：SHALL 与 `drift::file_hash` 同一函数产出、同一 `sha256:` 前缀——与 `expect` 可互喂（连续两次写同一文件零额外读）。首次规范化会让 `hash` 随搬迁变化，这是正当结果（`reordered` 已解释变化来源）。
- **响应不含元素 / 关系全文**（要看现状用 `archi_detail`）；不含协议正文。
- **成功响应永不触达截断**：`warnings` ≤ 7 条 × ≤200 B + `reordered.blocks` ≤ 8 × ≤256 B + 其余计数与短串 ⇒ 结构上界 ≈ 4 KB ≪ `MAX_RESULT_BYTES`（50 000）。故**不设键序断言**——`serde_json` 未开 `preserve_order`，把 `warnings` 写在对象首位不是机制，防御性排布亦不构成契约；真正需要体量纪律的是 `Err`（见下）。

**错误面分层**（判据一律来自既有单点，MUST NOT 另立词汇）：

| 层 | 场景 | 承载 |
|---|---|---|
| E1 入参 | `action` / `element` / `relations[].to` 缺失或空、四处封闭值域、**八行上限** | 执行体显式检查（`ok_or_else` 形态），文案点名参数与合法值 |
| E2 前置读数 | 模型已有结构诊断（含 `entryOutsidePath` / `duplicatePath`） | `dto::graph_diagnostics_error` 的**全量形**（MUST NOT 为写工具另写第二份诊断渲染） |
| E3 语义 | 祖先缺失 / 端点不存在 / 删除有引用 / `kind × path` 冲突 / 批量四条 / 跨文件内联边 | `EditError`（`EditErrorKind` + 事实段） |
| E4 落点 | `file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席且 `create = false`（`create = true` 时自动建出目录） | `EditError` |
| E5 删除 | 元素 / 关系（含内联 `delete`）不存在 | `EditError`（附候选或现有出边） |
| E6 自证 | 渲染后仍有诊断 / 回读不等 | `EditError` + **零落盘** + 「这是工具缺陷」语义 |
| E7 并发 | `expect` 与当前文件哈希不等 | `EditError`（expect / 当前双值 + 两条出路） |

- **四条硬纪律**：① 第一行自足（`Err` 含 `重试：` / `下一步：` / `改用 <工具名>` 之一，或含可复制 JSON 参数片段）；② 字面与词表同源（诊断词不译中文）；③ 不猜（给候选不代选）；④ 一次报全（MUST NOT 首错短路）。**序违例不在任何一层**——规范化没有 `Err` 臂，E1–E7 七层与 `EditErrorKind` 的 23 值面逐字不变。
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` · `relations[].types` 条数不设上限、单项 ≤128（两处参数面的 `types` 共用同一长度上限）/ `summary`·`desc` ≤512 / `entry`·`doc` ≤1024 / `file` ≤256）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。`apis` / `types` 的条数不设上限：高层元素的依赖面 MUST NOT 受人为条数截断——schema 不出 `maxItems`，E1 不做项数检查，单项长度仍受 ≤128 约束。

#### Scenario: 三通道可辨

- **WHEN** 分别以「写坏模型」「只改 `summary` 的合法 upsert」「与现状同值的 upsert」「指向不存在关系的内联 `delete`」调用 `archi_element`
- **THEN** 依次为：`Err` 携诊断清单（零落盘）/ `warnings = []` 且 `changed = ["summary"]` / 幂等（`changed = []` ∧ `reordered.moved = 0`、盘上字节零变化）/ `Err` 列出同 `from` 的现有出边（零落盘）

#### Scenario: 降噪不变式在工具面成立

- **WHEN** 对 `api = declared` 且契约 md 缺失的元素分别调「只改 `summary`」与「改 `path`」两次 upsert
- **THEN** 前者 `warnings = []`；后者 `warnings` 含 `path` 诱发的条目；两次的 `warnings[].kind` 恒为三套既有词汇集的 `as_str` 之一（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`），severity 与判据面单点同值；规范化搬迁块不产任何 warning

#### Scenario: 写面提示与装载期停摆分叉

- **WHEN** 对某元素 upsert 一条与另一元素同根的 `path`，随后对该模型取一次读面（`archi_detail` 或 `archi_check`）
- **THEN** 工具响应 `warnings` 含一条 `kind = "duplicatePath"` / `severity = "warn"`，响应其余键（`hash` / `changed` / `counts` / `model` / `reordered`）照常在位；读面命中同 `kind` 的结构诊断（`elements` / `relations` 清空、`is_error` 为真、`message` 含「重复的根」并点名双方 FQN）——两处同 `kind` 不同面，工具面 MUST NOT 因装载期停摆而改写 `severity`

#### Scenario: 四计数守恒与幂等

- **WHEN** 一次 upsert 传入三条 `relations`（一条新建、一条改 `desc`、一条 `delete`），再一次以完全相同的参数重放
- **THEN** 首次 `relations = { created: 1, updated: 1, deleted: 1, unchanged: 0 }`（四者之和 = 3）且 `changed` 非空；重放时该边已不存在或值已相同 ⇒ 逐项按实计（`unchanged` 吸收），四者之和仍 = 3，`changed = []`，盘上字节零变化

#### Scenario: 成功响应体量与计数可对拍

- **WHEN** 取任一成功响应并序列化，随后对该文件重解析、并以 `archi_resolve` 取模型面读数
- **THEN** 响应长度 < `MAX_RESULT_BYTES`；`counts` 与文件重解析计数及表头括号数字三者相等；`model` 与 `archi_resolve` 的 `model.elements` / `model.relations` 逐值相等（`archi_check` 已不出这两个计数）

#### Scenario: Err 第一行自足且值域点名

- **WHEN** 以非法 `action` 与过期 `expect` 分别调用
- **THEN** 前者文案点名合法值（`upsert` / `delete`）与参数名；后者给 expect / 当前双值并含两条出路之一（`重试：` 或「省略 expect 直接覆盖」）；两例均零落盘

#### Scenario: 搬迁块在两写工具同形

- **WHEN** 新建一个父元素已有后续兄弟的元素；随后对一条 `from` 已有组的 `(from, to)` 调 `archi_relation { action: "upsert" }`；再各重放一次
- **THEN** 元素面响应 `reordered.moved ≥ 1` 且 `blocks` 含该新元素 FQN；关系面响应 `reordered.moved = 1`、`blocks = [<from>]`（新条目落组尾）；两次重放均 `moved = 0` 且盘上字节零变化；`archi_relation` 响应的键面恰九项（含 `reordered`，仍无 `counts` / `model` / `relations`）

#### Scenario: 依赖清单条数不设上限

- **WHEN** 对一条关系写入 100 项 `apis` 或 `types`（两处参数面各试一次）
- **THEN** `archi_element` 的内联 `relations[]` 与 `archi_relation` 均照常落盘（schema 无 `maxItems`、E1 不做项数检查）；单项仍受 ≤128 字符约束，超长单项与非法元素照常 `Err` 且零落盘

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Infra.AgentRuntime`（`packages/desktop/src-tauri/crates/infra/agent/`） | 写工具落盘建目录 + 工具描述与知识骨架冷启动句 | `sdk/archi_tool.rs::commit` 在 `write_atomic` 前 `create_dir_all(parent)`；`sdk/mount.rs` 的 `archi_element` `file` / `create` 描述补句；`archi-knowledge.md` 冷启动句；`archi_knowledge_test.rs` 体量锚重冻（门限 9020 / 9209 不动）；`sdk/atomic.rs` 与 `sdk/protect` 零改动；零新元素、零新边（8 出 / 1 入沿用） |

### Function: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `commit` | 改 | `write_atomic` 前目标文件父目录缺席时 `create_dir_all`；失败文案「目录创建失败（路径）：错误」；保护闸判定与拒串零变化 |

### Component: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_element_definition` 的 `file` / `create` 参数 `description` | 改 | 补「模型声明目录不存在时也自动建出（冷启动首个元素）」；其余字段描述与工具 `description` 四件事逐字不变 |

### Component: `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` 与 `archi_knowledge_test.rs`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| 骨架工具面段 | 加一句 | 冷启动：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素；句内零目录字面量（方位在程序追加段） |
| 体量锚（两处精确 `assert_eq!` + 两处门限文案） | 重冻 | 门限 9020 / 9209 与派生段 189 B 不动（余量 783 B），新实测值按跑出来的值填 |

### API: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| `tool_surface` | 键名零变化 | 只改 `archi_element` 两个参数的 `description` 文本（`file` / `create`） |
| `write_atomic` | 零改动 | 语义（父目录缺失 ⇒ Err）逐字不变；壳层配置写面不受影响 |
| DTO / IPC 绑定 | 零改动 | 零 DTO 变化 |
