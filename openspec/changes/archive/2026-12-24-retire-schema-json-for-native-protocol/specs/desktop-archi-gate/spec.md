## MODIFIED Requirements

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

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/infra/archi/src/runner.rs` | 门禁执行体 | `CheckError::Syntax` 范围换协议语法错；`ArchiCheckOutcome` 派生、报告落盘、`MAX_REPORT_CHARS` 与 `FIX_HINT` 两常量逐字沿用（提示句的 scope 名随 `FixScope::Api`）；`diagnostics` 聚合不变 |
| `crates/infra/archi/src/report.rs` | 报告落盘 | 文件名 / 目录派生 / 槽位不变 |
| `crates/core/orchestration/src/port.rs` + `steps.rs` + `run/walker.rs` | port 与反馈边 | `ArchiCheckRunner` / `ToolCommand::ArchiCheck` / `ArchiCheckOutcome` 形状不变；`step_archi_check_feedback` 只透传 `outcome.diagnostics`；反馈计数 `ARCHI_FEEDBACK_LIMIT` 不变 |
| `desktop-archi-api-check` / `desktop-archi-drift` | 上游面（同批引） | 十二判据词表、`error` 档成员、`FixScope::Api`、`severity` 单点 |
