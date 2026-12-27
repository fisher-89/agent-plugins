# desktop-archi-gate Specification

## Purpose

定义架构漂移的**门禁挂载**：三个挂载点（initialize 基线终态、code-analyze 与 implement 反馈边，dev-design 与 acceptance 等其余相位零触点，且无运行时开关）、结论语义与反馈边（`passed` 只看 `errors` 与模型结构错，`skipped` / `noChanges` 显式「未检查」非通过，反馈文本有界且含固定处置提示，超限升格相位 fail，不自动改代码）、runner port 与报告落盘（port 落 `orchestration`、实现落 `infra/archi`、零进程故 `fault` 恒 `None`、写盘失败降级 `report_ref = None` 而不阻断结论）、输入口径与观察根（模型与源码同根、判定恒全仓且零 vcs 取数、零读工作区配置）。判定语义本身不在本能力：扫描 / 定级 / 报告结构见 `desktop-archi-drift`，本能力只消费其报告并派生步结论。

## Requirements

### Requirement: 门禁挂载点：initialize 基线、code-analyze 与 implement 反馈边

（挂载点共三处，两类语义仍是 `Terminal` 的基线绿门与 `FeedbackLoop` 的定向反馈边。）

| 挂载点 | 表项声明 | 语义 |
|---|---|---|
| initialize 表头（两表共享 `INITIALIZE_STEPS`） | `on_fail = Terminal` | 基线绿门：**单发一次、失败即停给用户**——零反馈边、零 WorkerAgent 会话、零自动改代码；位于 `StaticCheck` 之后、`TestExecution` 之前 |
| code-analyze 相位（test-only 表） | `on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }` | test-only 的契约作者：逆向测绘既有实现并写契约，实现已在盘 ⇒ 检查有可判事实；违例注入同一 executor 会话修复，超限升格相位 fail |
| implement 相位（requirement 表） | `on_fail = FeedbackLoop { limit: 3 }` | 既有行逐字保留（`limit` 与 `ARCHI_FEEDBACK_LIMIT` 同值，两处常量相等由测试守卫） |

- **initialize 挂**：架构债与静态债、测试债同类——都是「基线里的债不属于本次变更」。基线上模型与代码不一致、或模型文件本身结构错时，必须在流程启动前停给用户。**口径为全仓**（唯一模式，见「门禁输入口径与观察根」）——基线的定义是整个观察根，不是「本 change 改了什么」。
- **code-analyze 挂的理由（检查点 ⊂ 写权窗口）**：该相位是 test-only 的**登记面与接触面的写权相位**（`entry` / `path` / `apis` / schema / doc / 生成物），其测绘对象是**已实现的代码**。门禁若只挂在 implement（test-only 表无该相位），判据发现即「事后判罪」；挂在写权窗口的末端（`ApiGenerate` 之后、`Evaluator` 之前）⇒ 违例在还能改的时候被检出，反馈边落在同一个 executor 会话里。
- **dev-design 不挂**：实现面尚未改动，本相位写下的新契约 API 在实现前天然 `apiMissing`（声明有、实现无），漂移门禁在此必然误红；模型结构 / 契约格式错误已由 `ApiGenerate` 强制拦下（`workspace_render` 对结构诊断 fail-closed），不需要第二道同类判定。实现后的漂移由 implement 的同一检查收敛。
- **implement 仍挂**：实现相位改代码即产 ②（未声明依赖）与 ③（声明有、实现无）；元素事实的 Err 档在此收敛。两个 `FeedbackLoop` 挂载点的反馈计数**各自独立**（互不占用，也不占 static-check 的 5 次）。
- **acceptance 不挂**：模型一致性在三处已收敛；acceptance 关注验收行为，架构问题转新 change 验收——在此重复门禁只会得到一个「修也修不动」的阻断点。
- **其余相位不挂**：`proposal`（只写拓扑与登记预测，其声明的边由 implement 的检查点收敛；本相位零机械步）、`dev-design`（实现面未改，契约先行必然 `apiMissing`，见上条）、`test-design` / `test-gen` / `test-execution` / `code-review` —— 挂上只会得到空转步或与 evaluator 判据重复的阻断点。test-only 表除 initialize 表头与 code-analyze 外的相位同样零挂载。
- 门禁的启用状态 MUST NOT 依赖任何运行时开关（无配置项、无环境变量、无相位名判断）：挂载点与分派语义唯一由相位表声明承载。

#### Scenario: implement 相位必经

- **WHEN** 假引擎驱动一次 requirement 工作流 run 走完 implement 相位（executor → static-check 通过）
- **THEN** 执行图出现 `archi_check` 步节点（位于 static-check 与 evaluator 之间），其结论参与相位推进

#### Scenario: 无运行时开关

- **WHEN** 审查 `phase_table.rs`、`steps.rs`、`walker.rs` 与工作区 `config.json`
- **THEN** 门禁的启用与否只由相位表的步声明（两表共享的 `INITIALIZE_STEPS`、`CODE_ANALYZE_STEPS` 与 implement 的步序列）决定；无 `archi` 相关配置键、无环境变量分支、无按相位名硬编码判断

#### Scenario: 三处挂载必经

- **WHEN** 分别驱动一次 requirement 工作流走完 implement、一次 test-only 工作流走完 code-analyze
- **THEN** 两者的执行图各出现 `archi_check` 步节点（implement 序在 `static_check` 之后、`evaluator` 之前；code-analyze 序在 `api_generate` 之后、`evaluator` 之前），其结论参与相位推进

#### Scenario: initialize 表头必经且为全仓

- **WHEN** 驱动一次新建 change 的 run 进入 initialize 表头（worktree 在场、基线 static-check 绿）
- **THEN** 执行图出现 `archi_check` 步节点（位于 `static_check` 与 `test_execution` 之间）；runner 零模式入参、零 vcs 调用；该步 `passed` 后流程继续 test-execution

#### Scenario: 其余相位零触点

- **WHEN** 分别驱动 proposal / dev-design / test-design / test-gen / test-execution / code-review / acceptance / archive 相位
- **THEN** 执行图零 `archi_check` 节点、零 `ArchiCheckRunner` 调用、零报告落盘（initialize 表头的唯一 `archi_check` 不在此列，见上一条 Scenario）

### Requirement: ArchiCheck 步结论语义与反馈边

ArchiCheck 步 SHALL 按报告派生结论并按所在表项的 `on_fail` 分派（执行体见 desktop-change-orchestration「ArchiCheck 步接线与反馈边」）：

- `passed` SHALL 为 `errors.is_empty() && model.structuralErrors.is_empty() && error 档 apiFindings 为空`；`warnings` / `suppressed` 一律 MUST NOT 影响 `passed`。**该判据对三处挂载完全相同**——同一份代码 MUST NOT 在基线与内容相位得到相反结论。
- **`error` 档的成员（本变更换面）**：P1 家族（结构诊断 **11 类**，含 `outsidePath` / `duplicatePath`；契约自相矛盾值：`apiShadowing` / `apiNestedCrossCrate` / `apiRelationMismatch` / `apiUnexpected` / **`protocolForeignDep`** / **`protocolUndeclaredDep`**）与 P3 家族（**`apiUnfulfilled`** / `unfulfilledDeclaration` / `unusedDeclaration` 且元素有代码）。**旧 `apiRefMissing` / `apiConstructorDeclared` 不再是 error 档成员**（已从 `ArchiApiFindingKind` 离场）；`docMissing` / **新 `apiMissing`** / `apiUndeclared` / **`protocolUnlinked`** / ② / ②ᵃ / ④ / `noPath` / `apiEntryMissing` / `pathNotFound` / `siblingOverlap` / `ancestorContainment` 全为 `warn`，MUST NOT 进 `passed`。`ambiguousOwner` 已退役：同根 / 同入口 / **同协议地址**矛盾由装载期 `duplicatePath` 承担（`model.structuralErrors` 非空 ⇒ `passed = false`）。
- `status = clean` / `warnings` → 步 `passed`（detail 携状态词与扫描文件数；**detail MUST NOT 再携 `mode`**）；`status = errors` → 步 `failed`，随后按 `on_fail` 分派：`FeedbackLoop { limit }` 进定向反馈边，超限升格相位 fail；`Terminal` 单发终态停止 run。
- `status = skipped`（无模型）/ `noChanges`（无可判文件）→ 步 SHALL `passed`，但 detail MUST 显式写「未检查（无模型）」/「未检查（无可判文件）」，MUST NOT 写成「检查通过」。
- **`Terminal` 臂的结论语义（initialize 专项）**：逐字沿用。
- **`Err` 臂**：runner 返回 `Err`（看护配置非法 / 扫描硬失败）SHALL 由 `run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」）；看护配置非法（`ignore` 条目缺 `checks` / `checks` 为空 / 未知检查项含旧 `apiConstructorDeclared` / `apiRefMissing` / 锚点形态混写 / 未知键含旧 `pathRules` 等）走本臂。
- **输入资产语法错臂**：`drift::check` 返回 `CheckError::Syntax`（看护配置 `config.json` 非法 JSON / **协议文件 `*.i.rs` / `*.i.ts` 语法错** / `Cargo.toml` 非法 TOML）SHALL 由 runner 转为失败结论 `ArchiCheckOutcome { passed: false, diagnostics: <语法错文案>, fault: None, report_ref: None }`（MUST NOT 返回 `Err`），再按所在表项的 `on_fail` 正常分派；`report_ref = None`；diagnostics 文案含文件相对路径与解析器行列 / 原文。**旧 `.schema.json` 不再是输入**（改成坏 JSON 零影响）。
- 反馈诊断文本 SHALL 由本 runner 侧装配并**有界**：按元素对聚合，逐条渲染 `kind` + 对端 + 出现次数 + 至多两处 `file:line`，整体不超 `MAX_REPORT_CHARS` 量级；全量明细走报告文件，MUST NOT 塞进反馈文本。**结构诊断（含 `outsidePath` / `duplicatePath`）单列**，不铺开成元素对条目。
- **反馈处置提示按判据的落点层取段**：文本 SHALL 含一条固定提示，按报告里命中的判据**类别**给不同落点——① 拓扑层（`ElementExists` / `Kind` / `Hierarchy` / `Relation`）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② 登记层（`Path` / `Entry` / **`Api`**（旧 `Schema`）/ `Doc` / `RelationApis`）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。取段判据 SHALL 是 **`fix_scope(kind).layer()` 的集合**（映射表单源在 `desktop-archi-drift`「处置层派生单点」），**MUST NOT 按报告的桶推断**；两句来自同一常量模板（`compose_text` 的 `FIX_HINT`），装配点仍在 runner，`step_archi_check_feedback` 只透传 `outcome.diagnostics`。
- **协议判据的反馈指路**：`protocolUnlinked` 的 `message` 已点明缺失链接（S1 / S2 / S3）与期望文件；`protocolForeignDep` / `protocolUndeclaredDep` 的 `message` 已点名目标与 relation 名字面——反馈文本 MUST NOT 为它们另写一套说明（沿逐条 `message` 透传）。
- 步失败 SHALL NOT 触发代码自动改写（无自动修复、无文件写入）。

#### Scenario: 三态分派

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 code-analyze 的检查步
- **THEN** 前两次步 `passed`（detail 分携「零违例」「N 条提示」，零 `mode` 字样），第三次步 `failed` 并注入一条 executor 修复会话（计数 +1）

#### Scenario: 基线三态分派（Terminal）

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 initialize 表头的本步
- **THEN** 前两次步 `passed`、零会话；第三次步 `failed` 且 run 以 `Terminal::failed` 收敛，终态文案为基线架构专用模板并携 `reports/archi` 目录，零反馈边、零会话注入、模型与源码字节零变化

#### Scenario: 未检查不等于通过

- **WHEN** 观察根下无架构模型（`status = skipped`），或全量模式下零可判文件（`noChanges`）
- **THEN** 步 `passed` 且 detail 逐字为「未检查（无模型）」/「未检查（无可判文件）」；报告 `status` 原样保留，MUST NOT 被呈现为 `clean`

#### Scenario: 输入资产语法错转失败结论（协议语法）

- **WHEN** 看护配置 `config.json`、**某协议文件**或 `Cargo.toml` 之一含语法错误，驱动 `FeedbackLoop` 臂与 `Terminal` 臂的检查步
- **THEN** runner 返回 `Ok(outcome)` 且 `passed = false`、`fault = None`、`report_ref = None`，`diagnostics` 含文件相对路径与解析器行列 / 原文；两臂均零 panic、零 `archi-check 失败: ` 直达 `Terminal` 的中断形态；把一份 `.schema.json` 改成坏 JSON 不产生 `Syntax`

#### Scenario: 结构错同样拦截且零 panic

- **WHEN** 模型含 `cycle` / `outsidePath` / `duplicatePath` 任一结构错（读盘成功、`structuralErrors` 非空）
- **THEN** 步 `failed`、反馈文本（`FeedbackLoop` 臂）或基线终态文案（`Terminal` 臂）含该结构错（file / line / 元素名），检查过程零 panic、零源码写入

#### Scenario: 两份资产的债不阻断

- **WHEN** 报告含 `docMissing` + 新 `apiMissing` + `apiEntryMissing` + `protocolUnlinked`（`status = warnings`）
- **THEN** 三处挂载的检查步都 `passed`（`warn` 档不进 `passed`）；反馈边零消耗

#### Scenario: 反馈文本有界且提示分两类

- **WHEN** 报告含 12 条 `errors`（其中 6 条为「缺边」、6 条为 `apiUnfulfilled`，一条聚合了 40 处 `occurrences`）
- **THEN** 注入 executor 的文本按元素对聚合并截断到 `MAX_REPORT_CHARS` 量级（每条至多两处 `file:line`）；文本含两条处置提示（拓扑类回 proposal / 登记类在本相位修），全量明细可由报告文件回查
- **AND** 两句的取舍四态各成立（按 `fix_scope(kind).layer()` 的集合，不按桶）：① 只含 `pathNotFound`（`warnings[]`、登记层）⇒ **只登记段**；② 只含「缺边」（`errors[]`、拓扑层）⇒ 只拓扑段；③ 只有 `siblingOverlap`（`warnings[]`、登记层）⇒ **只登记段**；④ 混合（拓扑 + 登记）⇒ 各一次。仅 P1 结构错 ⇒ 两句皆不出现
- **AND** 两句来自同一常量（`FIX_HINT`，装配在 `crates/infra/archi/src/runner.rs` 的 `compose_text`）、在该 crate 内各恰一处字面量；本步 MUST NOT 依赖任何角色 md 的措辞

#### Scenario: 看护配置非法走 Err 臂

- **WHEN** 观察根下 `config.json` 的 `ignore` 条目缺 `checks`（或 `checks: []`），或写旧 `pathRules` 第三键，或写未知检查项 `apiConstructorDeclared`，随后驱动一次 `archi_check` 步
- **THEN** runner 返回 `Err(CheckError::Config)`，`run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」，内层文案点名具体条目）；不产出报告、不落盘、零 panic

#### Scenario: 两新闸的 error 档走反馈边

- **WHEN** 报告含一条 `protocolUndeclaredDep`（error 档）与一条 `protocolUnlinked`（warn 档），驱动 code-analyze 的检查步
- **THEN** 步 `failed`（error 档生效）并注入 executor 修复会话；`protocolUnlinked` 只出现在反馈文本的诊断明细里、不单独抬 `passed`

### Requirement: ArchiCheck runner port 与报告落盘

门禁执行 SHALL 经 port 缝下沉、实现落 infra 边界：

- **port 归属**：`ArchiCheckRunner` 定义落 `crates/core/orchestration::port`（port 属于消费者，与 `StaticCheckRunner` / `TestExecutionRunner` / `MutationRunner` 同型），产出统一走 `ToolStepOutput::ArchiCheck(ArchiCheckOutcome)`；`ArchiCheckOutcome { passed, diagnostics, fault: Option<RunFault>, report_dir, report_ref: Option<String> }`（字段面零改动）。
- **模式位退役（本变更）**：`ArchiCheckMode { Full, Incremental }` **删除**；`ToolCommand::ArchiCheck { change_id }`（−1 字段）、`ArchiCheckRunner::run(root, name, cancel)`（−2 参：`mode` 与 `changed`）。**判定恒为全仓**，由 port 形态本身表达——不再有「由消费面声明模式」这一层，也就不存在「runner 推断模式」的错配面。
- **实现落位**：实现落 `crates/infra/archi`（crate 裸名 `archi-runtime`）——判定与解析全部复用 `crates/core/archi`，本层只做「取输入 → 调判定 → 落盘 → 派生 outcome」，MUST NOT 含归属 / 定级 / `status` 推导逻辑。
- **零进程**：本 runner MUST NOT 创建任何进程（无 `std::process` / `tokio::process`，零 shell），因此 `fault` 在生产路径恒 `None`；IO 失败（报告写盘 / 目录创建）MUST NOT 返回 `Err`——降级为 `report_ref = None` 并保留结论。
- **零 vcs**：runner MUST NOT 依赖 `ArchiveVcsPort`（本变更前它也只在 `steps.rs` 消费点取数；现在该取数整体撤线，`infra/archi` 的依赖面不变但语义面收窄）。
- **报告落盘**：三处挂载 SHALL 均落 `reports/archi/<timestamp>.json`（目录经 `foundation::layout::change_reports(root, name, ReportSlot::Archi)` 派生，MUST NOT 行内字面量），成功时 `report_ref` 为该文件路径、`report_dir` 为目录；文件名即时间戳、报告体自述 `version` / `change` / `timestamp`，MUST NOT 新增第四个槽位。判定域本身仍零写盘。MUST NOT 复用 `reports/test` / `reports/baseline`。
- **磁盘面收 name**：port 收 change 磁盘名（`run(root, name, cancel)`——槽位不设形参，恒 `ReportSlot::Archi`），id → 记录 → name 的解析在 `steps.rs` 消费点（未建档显式 `Err`，与既有三 runner 同式）。
- **取消**：`cancel` 置位 SHALL 以 `fault = Some(RunFault::Stopped)` 正常返回（MUST NOT 以 `Err` 表达取消）——检查本身毫秒级，取消只在扫描长尾时命中。

#### Scenario: 报告落盘与引用回填

- **WHEN** 以某已建档 change 的 worktree 为根跑一次检查（零违例）
- **THEN** `reports/archi/<timestamp>.json` 生成且内容等于报告结构；outcome `passed = true`、`report_dir` 为该目录、`report_ref` 为该文件路径

#### Scenario: 写盘失败不阻断结论

- **WHEN** 报告目录不可写（权限 / 只读盘注入）
- **THEN** outcome 仍以 `passed` 与完整 `diagnostics` 返回、`report_ref = None`（`report_dir` 照常给出预期目录），步不因审计面失败而失败

#### Scenario: 槽位不复用

- **WHEN** 检查步跑完后的 change 报告树
- **THEN** 漂移报告只出现在 `reports/archi/`；`reports/test` 与 `reports/baseline` 字节零变化，其 summary 索引不含漂移报告条目

#### Scenario: 三处挂载同槽位同命名

- **WHEN** 在同一 change 的 code-analyze / implement 两处各跑一次检查（外加 initialize 表头一次）
- **THEN** 三份报告都落 `reports/archi/`，文件名各为时间戳、报告体 `change` 为该 change 名；`reports/test` 与 `reports/baseline` 字节零变化

#### Scenario: 零进程零第二套判定

- **WHEN** 审查 `crates/infra/archi` 源码
- **THEN** 无进程创建、无 git 调用、无归属 / 定级 / status 推导实现；判定全部来自 `archi` 的漂移判定纯函数；`ArchiCheckMode` 在 crate / port / report 三层零命中

### Requirement: 门禁输入口径与观察根

门禁的检查输入 SHALL 与 run 的执行根严格同源，且**三处挂载点口径完全相同**（无模式分叉）：

- **root**：SHALL 为 run 的 exec root（有 worktree 时 `detail.worktree`，legacy change 为主仓根）——模型与源码同根读盘，MUST NOT 混根。initialize 表头同守本条（其 `Clean` 步已把 worktree 恢复为基线态，故观察根即基线快照）。
- **变更集（本变更撤线）**：检查 MUST NOT 取变更集——`steps.rs` 的 `ArchiCheck` 臂零 `change_edit_set` 调用、零 `ArchiveVcsPort` 触碰。「变更集取数失败即步失败」这一失败面随之消失（它是由模式轴引入的，不是判定语义的一部分）。
- **扫描面**：全仓扫描（遍历 + 排除约定见 desktop-archi-drift「扫描范围与测试文件排除正交」），归属面覆盖全部 `path` 非空元素（元素 `gate` 字段已退役，不参与匹配，见 desktop-archi-drift「三类漂移与定级只看引入方」）。
- **模型**：SHALL 读同一 root 下的架构模型（`<archi_dir>/models/**/*.toml`——与契约文档同目录伴生，递归收面；`graph/model` 不再被读）；模型不存在即 `skipped`（不阻断），模型结构错即不通过（阻断）——三处挂载同一口径。
- **不读工作区配置**：本步 MUST NOT 读 `.dev-team/config.json`（不含 `tests[]` 扩展名矩阵、不含 `static_analysis`）；扫描排除与豁免只来自架构域配置（见 desktop-archi-drift「架构域看护配置」）。
- **成本锚**：单次全仓检查 release 构建 p95 ≤ 3 s（本仓 432 可扫文件）；该步在三处挂载上各跑一次，总开销由相位粒度决定（每相位至多一次，无重试以外的重复——重试属 `FeedbackLoop` 的既有语义）。

#### Scenario: worktree 根下模型与源码同根

- **WHEN** 某 change 有 worktree，其模型被本 change 修改过，跑 implement 相位门禁
- **THEN** 检查读到的是 worktree 内的模型与 worktree 内的源码；主仓模型与源码零读取

#### Scenario: 工作区配置零读取

- **WHEN** 审查 `crates/infra/archi` 与门禁链路的配置读取面
- **THEN** 零 `config` crate 依赖、零 `tests[]` / `static_analysis` 读取；`desktop-workspace-config` 的 `KNOWN_KEYS` 与 schema 镜像零变化

#### Scenario: 零 vcs 触碰

- **WHEN** 在三处挂载中的任一处跑本步
- **THEN** `change_edit_set` 零调用、`changed` 概念不存在、报告无 `mode` / `base` / `changedFiles` 三键；即便 git 不可达，该步也不因取数失败而失败

#### Scenario: 模型缺席与结构错的两臂

- **WHEN** 观察根下无 `models/**/*.toml`；另一根有模型但含一条结构错
- **THEN** 前者 `status = skipped`、步 `passed` 且 detail 为「未检查（无模型）」；后者步 `failed`（`error` 档 / 结构错），`Terminal` 臂停 run、`FeedbackLoop` 臂进反馈边

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/orchestration/src/port.rs` | port 与产出封闭集 | `ArchiCheckRunner`（`run(root, name, changed, cancel)`——槽位恒 `Archi`）、`ArchiCheckOutcome`、`ToolCommand::ArchiCheck`、`ToolStepOutput::ArchiCheck`（定义与分派见 desktop-change-orchestration） |
| `crates/infra/archi/Cargo.toml`（新） | crate 落位 | 裸名 `archi-runtime`；workspace 内依赖 `archi` + `orchestration`（port 类型）+ `foundation`（报告路径派生）；外部依赖 `serde_json`；零 Tauri / 零 spawn / 零 vcs |
| `crates/infra/archi/src/lib.rs` | 装配出口 | `pub use runner::LocalArchiCheck;`（结构体名 design 可定，零参构造） |
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | `impl ArchiCheckRunner for LocalArchiCheck`：调 `archi::drift::check` → 落 `reports/archi/<timestamp>.json` → 派生 `passed` / `diagnostics` / `report_dir` / `report_ref`；`fault` 除取消外恒 `None`；写盘失败降级 `None` |
| `crates/infra/archi/src/report.rs` | 落盘单点 | 报告文件名（`<timestamp>.json`）与目录创建；经 `foundation::layout` 派生目录，零行内路径字面量 |
| `src-tauri/src/commands/change_flow/mod.rs` | 装配 | `LocalToolSteps::new` 增第四 runner `Arc::new(LocalArchiCheck::new())`；装配层零判定 |
| `src-tauri/Cargo.toml` + workspace 清单 | 依赖登记 | `[workspace.dependencies]` 增 `archi-runtime = { path = "crates/infra/archi" }`；壳 `[dependencies]` 增 `archi-runtime`（带用途注释）；`members` 增 `crates/infra/archi` |

### 模块增量：initialize 基线架构检查（init-check-archi）

主基线既有行逐字沿用；本 delta 受影响模块如下：

| 模块 | 职责 | 关键契约（API / 类型面） |
|------|------|------|
| `crates/core/orchestration/src/port.rs` | port 与产出封闭集 | `ArchiCheckMode { Full, Incremental }`（`as_str()` → `full` / `incremental`，零 serde / 零 specta）；`ArchiCheckRunner::run(root, name, mode, changed, cancel)`；`ToolCommand::ArchiCheck { change_id, mode }`；`ArchiCheckOutcome` 字段面零变化 |
| `crates/core/orchestration/src/steps.rs` | 命令面消费点 | `ArchiCheck` 臂按 `mode` 分派：`Incremental` → `change_edit_set` 取数（失败显式传播）；`Full` → `changed = Vec::new()` + 零 vcs 调用；name 解析与审计行语义不变 |
| `crates/core/orchestration/src/walker.rs` | 两挂载点分派 | `step_archi_check` 按 `on_fail` 分派（`Terminal` → `step_archi_check_terminal`；`FeedbackLoop` → 既有反馈边体；`Escalate` / `None` → 计划图漂移 `Err`）；新增 `TXT_BASELINE_ARCHI_FAILED`（携 `{dir}`） |
| `crates/core/workflow/src/write/phase_table.rs` | 挂载点声明 | `INITIALIZE_STEPS` = `Clean → StaticCheck → ArchiCheck(Terminal) → TestExecution(Terminal)`；implement 表项 `ArchiCheck(FeedbackLoop { limit: 3 })` 逐字不变 |
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | `impl ArchiCheckRunner for LocalArchiCheck`：`mode` → `ArchiDriftMode` 唯一映射 → `archi::drift::check` → 落 `reports/archi/<timestamp>.json` → 派生 `passed` / `diagnostics` / `report_dir` / `report_ref`；`fault` 除取消外恒 `None`；写盘失败降级 `None` |
| `crates/infra/archi/src/report.rs` | 落盘单点 | 文件名（`<timestamp>.json`）与目录创建零改动；全量 / 增量同树同命名规则 |
| `crates/core/foundation/src/layout/mod.rs` | 槽位派生（零逻辑改动） | `ReportSlot::Archi` 由两挂载点共用；`Baseline` 槽位的 doc 措辞收敛为「static-check / test-execution 两步」（archi 基线检查不走该槽位） |
| `src-tauri/src/commands/change_flow/mod.rs` | 装配（零改动） | `LocalToolSteps::new` 的 runner 装配面不变（`archi-runtime` 仍是第四 runner） |

### 模块增量：三处挂载与模式退役（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/orchestration/src/port.rs` | port 与产出封闭集 | `ArchiCheckMode` 删除；`ArchiCheckRunner::run(root, name, cancel)`；`ToolCommand::ArchiCheck { change_id }`；`ArchiCheckOutcome` 字段面零改动 |
| `crates/core/orchestration/src/steps.rs` | 命令面消费点 | `ArchiCheck` 臂零 `change_edit_set`、零 `ArchiveVcsPort`；name 解析与审计行语义不变 |
| `crates/core/orchestration/src/walker.rs` | 三处挂载分派 | `step_archi_check` 按 `on_fail` 分派（`Terminal` → 终态臂；`FeedbackLoop` → 反馈边臂；`Escalate` / `None` → 计划图漂移 `Err`）；detail 去 `mode`；注入文本取 `outcome.diagnostics` 逐字（**本层零文案**，语料 `walker_test.rs`：透传 + 三处分派） |
| `crates/core/workflow/src/write/phase_table.rs` | 挂载点声明 | `INITIALIZE_STEPS` / `IMPLEMENT_STEPS` 逐字不变；`CODE_ANALYZE_STEPS` +1 `ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`（位于 `ApiGenerate` 之后、`Evaluator` 之前）；`DEV_DESIGN_STEPS` 不挂该步（实现面未改动，契约先行必然 `apiMissing`；模型结构 / 契约格式错误由同相位的 `ApiGenerate` 拦下） |
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | `impl ArchiCheckRunner for LocalArchiCheck`：`run(root, name, cancel)` 恒全仓 → `archi::drift::check` → 落 `reports/archi/<timestamp>.json` → 派生 `passed` / `diagnostics` / `report_dir` / `report_ref`；`fault` 除取消外恒 `None`；写盘失败降级 `None`；`compose_text` 的有界装配与末行处置提示（`FIX_HINT` 单常量的两段可选句、按命中类别取舍；语料 `runner_test.rs`，见 proposal AC-18） |
| `crates/infra/archi/src/report.rs` | 落盘单点 | 文件名与目录创建零改动 |
| `crates/core/foundation/src/layout/mod.rs` | 槽位派生（零改动） | `ReportSlot::Archi` 由三处挂载共用 |

主基线既有行逐字沿用；本变更受影响模块与「被取代的原文」如下：

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiCheckMode::Full` 的论证 | **取代** | 基线「initialize 的检查口径 SHALL 为全量（`ArchiCheckMode::Full`）」与「增量口径在 initialize 时刻恒零 ⇒ 空转步」两段由「唯一模式 = 全仓」取代；`Incremental` 分支、`as_str` 词面、port → `ArchiDriftMode` 的映射函数一并删除 |
| 反馈提示（`FIX_HINT`） | 一句 → 两句可选句 | 载体仍在 `crates/infra/archi/src/runner.rs` 的 `compose_text`：同一常量内两段可选句（拓扑类 / 登记类），按报告命中类别各出现一次、缺一类即不出现；既有「MUST NOT 在此处硬改代码消违例」句保留在拓扑类一句内；`walker.rs` 零文案改动（透传 `diagnostics`）；语料 `runner_test.rs`（三态取舍 + 单源锚 + 有界性）与 `walker_test.rs`（透传） |
| `on_fail` 归属守卫（两表） | 扩面 | `FeedbackLoop` 允许集为「implement / test-gen 的 StaticCheck、implement / code-analyze 的 ArchiCheck、dev-design / code-analyze 的 ApiGenerate」（dev-design 的 ArchiCheck 已撤除：实现面未改，契约先行必然 `apiMissing`）；`Terminal` 仍只允许 initialize 表头三步 |
| 反馈上限常量 | 加约束 | `ARCHI_FEEDBACK_LIMIT` 与 implement 的 `limit: 3` 必须相等（两处常量对拍），两处 `FeedbackLoop` 挂载点共用同一预算语义 |
| 报告 `change` 字段 | 语义随动 | 三处挂载都携 change 磁盘名（命令面无 change 上下文时为 `null`）；`mode` 键随模式轴一起消失 |

### 模块增量：ambiguousOwner 进 error 档与反馈取段换判据（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `fix_hint` | 换判据 | `(report) -> String`：收集 `report.errors` ∪ `report.warnings` ∪ `report.api_findings` 各条目的 `fix_scope(kind).layer()` 集合，固定序（拓扑段在前、登记段在后）取段；两句皆缺（典型：仅模型结构错）⇒ 返回空串、不追加。MUST NOT 按 `errors` / `warnings` / `apiFindings` 桶推断落点 |
| `FIX_HINT` | 零改动（括注对齐） | 仍**一个常量两段可选句**，两句字面量在当前 crate 内各恰一处（MUST NOT 第二份副本、MUST NOT 拆成两个常量）；文档注释的段名与 `FixScope` 名字集对齐（拓扑层 / 登记层），MUST NOT 出现相位名 |
| `compose_text` 的装配与有界性 | 零改动 | 按元素对聚合、每条至多两处 `file:line`、`MAX_REPORT_CHARS` 截断与尾注逐字保留；`append_fix_hint` 的「取舍后为空即不追加」逐字保留 |
| `report` 落盘 / `fault` / 取消 | 零改动 | 报告槽位、文件名、写盘失败降级、取消以 `fault` 返回逐字不变 |

#### API: 结论与反馈面（零形态变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiCheckOutcome` | 零改动 | 字段面（`passed` / `diagnostics` / `fault` / `report_dir` / `report_ref`）与 `passed` 三合取逐字不变；本变更只改「哪些条目进 `errors`」与「反馈文本取哪段提示」 |
| `ArchiCheckRunner` port | 零改动 | `run(root, name, cancel)` 与 `orchestration::port` 的归属不变 |
| `walker.rs` 的 `step_archi_check` | 零改动 | 三处挂载按 `on_fail` 分派（`Terminal` / `FeedbackLoop`）；注入文本仍取 `outcome.diagnostics` 逐字（**本层零文案、零类别判断**） |
| `crates/core/workflow/src/prompts/**` | 零改动 | 14 份角色 md 字节零变化（提示文本的唯一出处仍是本 crate 的 `FIX_HINT`） |

#### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../infra/archi/src/runner_test.rs` | 语料（新增） | 取段四态（只 `pathNotFound` ⇒ 只登记段；只「缺边」⇒ 只拓扑段；只有 `ambiguousOwner` ⇒ 只登记段；混合 ⇒ 各一次）+ 仅结构错 ⇒ 两句皆无；`FIX_HINT` 单源锚（一个常量、两句字面量各恰一处）与有界性断言逐字保留。第 ① 态对旧实现是**缺陷证据**（旧实现给拓扑段）|
| `.../orchestration/src/walker_test.rs` | 零改动 | 只断言透传（`fix_prompt` 逐字含 `diagnostics`）；三处分派语料逐字不变 |
| 门禁挂载点与 `passed` 语料（`desktop-workflow-write-face` / `orchestration` 侧） | 零改动 | 三处挂载、`ARCHI_FEEDBACK_LIMIT`、报告槽位、`skipped` / `noChanges` 文案逐字不变 |

### 模块增量：error 档换面（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/archi/src/runner.rs` | 结论与反馈装配 | `ambiguousOwner` 零引用；`FIX_HINT` 两段字面量各恰一处、按 `fix_scope(kind).layer()` 取段；`drift_fix_scope` 八行对表（两新 kind → `Path`）；结构诊断单列 |
| `crates/core/archi/src/drift/report.rs` | 档位表 | `drift_fix_scope` 八行；`drift_severity` 不再有 `AmbiguousOwner` 臂 |
| `crates/core/orchestration/src/**` | 步与端口 | 零改动（本变更不动步序 / 端口） |

### API: 门禁结论（零形状变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `error` 档成员 | 换面 | 删 `ambiguousOwner`；结构诊断 11 类（含两新值）经 `structuralErrors` 进 `passed = false` |
| `warn` 档成员 | 扩面 | `siblingOverlap` / `ancestorContainment` / 41 条 `apiEntryMissing` 全 `warn` |
| `FIX_HINT` / 取段 | 零改动 | 两句、单常量、按层取段 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 步序 / `on_fail` / 相位表 | 零改动 |
| 报告落盘与终态文案 | 零改动 |
| 角色 md | 14 份字节零变化 |


### 模块增量：ignore 按检查项屏蔽与 suppressed 五键换面（archi-config-ignore-check-scope）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Infra.ArchiRuntime`（`packages/desktop/src-tauri/crates/infra/archi/`） | 结论派生与错误透传 | `runner.rs` 零逻辑改动：`CheckError::Config(message)` 经 `Err` 臂透传（本变更只改消息来源的配置校验）；`passed` 口径经 `drift::check` 单点传导（被抑条目已在判定域 `derive_status` 之前滤除）；`runner_test.rs`：跨 crate 嵌套夹具的 `pathRules.disabled` 配置改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`），`Err` 臂文案断言随新配置非法形态（缺 `checks` / 未知键 `pathRules`） |

### API: 门禁语义

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiCheck` 步 `Err` 臂 | 文案来源变化 | 看护配置非法示例由 `pathRules` 换为新 `ignore` 严格性；臂的路由与失败形态逐字不变 |
| `passed` / `status` 语义 | 零改动 | 三合取与五值推导逐字不变（按检查项屏蔽的效果由 `desktop-archi-drift` 在 `derive_status` 之前传导） |

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | `CheckError::Syntax` 范围换协议语法错；`ArchiCheckOutcome` 派生、报告落盘、`MAX_REPORT_CHARS` 与 `FIX_HINT` 两常量逐字沿用（提示句的 scope 名随 `FixScope::Api`）；`diagnostics` 聚合不变 |
| `crates/infra/archi/src/report.rs` | 报告落盘 | 文件名 / 目录派生 / 槽位不变 |
| `crates/core/orchestration/src/port.rs` + `steps.rs` + `run/walker.rs` | port 与反馈边 | `ArchiCheckRunner` / `ToolCommand::ArchiCheck` / `ArchiCheckOutcome` 形状不变；`step_archi_check_feedback` 只透传 `outcome.diagnostics`；反馈计数 `ARCHI_FEEDBACK_LIMIT` 不变 |
| `desktop-archi-api-check` / `desktop-archi-drift` | 上游面（同批引） | 十二判据词表、`error` 档成员、`FixScope::Api`、`severity` 单点 |

### 模块增量：每元素 TOML 模型与契约同目录伴生（archi-model-per-element-toml）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/mod.rs` | 输入模型收面 | `check` 的模型读面换 `models/**/*.toml`（见 desktop-archi-drift）；门禁 runner 代码零改动（「门禁零改动」裁决） |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 三处挂载点与 `ArchiCheck` 步 | 签名 / 结论语义 / 反馈边逐字不变（「门禁零改动」裁决） |
