# desktop-archi-gate Delta

## MODIFIED Requirements

### Requirement: ArchiCheck 步结论语义与反馈边

ArchiCheck 步 SHALL 按报告派生结论并按所在表项的 `on_fail` 分派（执行体见 desktop-change-orchestration「ArchiCheck 步接线与反馈边」）：

- `passed` SHALL 为 `errors.is_empty() && model.structuralErrors.is_empty() && error 档 apiFindings 为空`；`warnings` / `suppressed` 一律 MUST NOT 影响 `passed`。**该判据对三处挂载完全相同**——同一份代码 MUST NOT 在基线与内容相位得到相反结论。
- **`error` 档的成员（本变更换面）**：P1 家族（结构诊断 **11 类**，含新增的 `entryOutsidePath` / `duplicatePath`；六个契约自相矛盾值，含 `apiRelationMismatch`）与 P3 家族（`apiMissing` / `unfulfilledDeclaration` / `unusedDeclaration` 且元素有代码）。`docMissing` / `schemaMissing` / `apiUndeclared` / ② / ②ᵃ / ④ / `noPath` / `apiEntryMissing` / `pathNotFound` / `siblingOverlap` / `ancestorContainment` 全为 `warn`，MUST NOT 进 `passed`。**`ambiguousOwner` 已退役**：同根 / 同入口矛盾由装载期 `duplicatePath` 承担（`model.structuralErrors` 非空 ⇒ `passed = false`，走既有结构错路），MUST NOT 在漂移 `errors[]` 里保留同名条目。
- `status = clean` / `warnings` → 步 `passed`（detail 携状态词与扫描文件数；**detail MUST NOT 再携 `mode`**）；`status = errors` → 步 `failed`，随后按 `on_fail` 分派：`FeedbackLoop { limit }`（code-analyze / implement）进定向反馈边，超限升格相位 fail；`Terminal`（initialize）单发终态停止 run。
- `status = skipped`（无模型）/ `noChanges`（无可判文件）→ 步 SHALL `passed`，但 detail MUST 显式写「未检查（无模型）」/「未检查（无可判文件）」，MUST NOT 写成「检查通过」。
- **`Terminal` 臂的结论语义（initialize 专项）**：`passed = false` → 步节点 `failed`（detail 为诊断摘要）并 `Terminal::failed`，终态文案 SHALL 为 initialize 族专用模板「基线架构检查未通过，请在基线上修复模型或代码后重新发起（基线的债不属于本次变更）；报告目录 {dir}」，MUST NOT 复用 static-check / test-execution 的基线文案。该臂 MUST NOT 发起 WorkerAgent 会话、MUST NOT 消耗反馈边计数、MUST NOT 自动改写模型或源码。
- **`Err` 臂**：runner 返回 `Err`（看护配置非法 / 扫描硬失败 / 模型结构错停摆以外的一切硬失败）SHALL 由 `run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」，内层文案点名非法条目）——与同相位 static-check 的 `Err` 臂同形。**看护配置非法（`ignore` 条目缺 `checks` / `checks` 为空 / 未知检查项 / 锚点形态混写 / 未知键含旧 `pathRules` 等）**，走本臂。
- 反馈诊断文本 SHALL 由本 runner 侧装配并**有界**：按元素对聚合，逐条渲染 `kind` + 对端 + 出现次数 + 至多两处 `file:line`，整体不超 `MAX_REPORT_CHARS` 量级；全量明细走报告文件，MUST NOT 塞进反馈文本。**结构诊断（含两条新诊断）单列**，不铺开成元素对条目。
- **反馈处置提示按判据的落点层取段**：文本 SHALL 含一条固定提示，按报告里命中的判据**类别**给不同落点——① 拓扑层（`ElementExists` / `Kind` / `Hierarchy` / `Relation`）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② 登记层（`Path` / `Entry` / `Schema` / `Doc` / `RelationApis`）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。取段判据 SHALL 是 **`fix_scope(kind).layer()` 的集合**（映射表单源在 `desktop-archi-drift`「处置层派生单点」，两段各出现一次、缺一类即不出现），**MUST NOT 按报告的桶推断**：`pathNotFound` / `siblingOverlap` / `ancestorContainment` 只落 `warnings[]` 却属登记层，`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两段。两句来自同一常量模板（`compose_text` 的 `FIX_HINT`），装配点仍在 runner（`crates/infra/archi`），`step_archi_check_feedback` 只透传 `outcome.diagnostics`。
- 步失败 SHALL NOT 触发代码自动改写（无自动修复、无文件写入）：改代码是 executor 的活，改模型要回到对应写权相位。

#### Scenario: 三态分派

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 code-analyze 的检查步
- **THEN** 前两次步 `passed`（detail 分携「零违例」「N 条提示」，零 `mode` 字样），第三次步 `failed` 并注入一条 executor 修复会话（计数 +1）

#### Scenario: 基线三态分派（Terminal）

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 initialize 表头的本步
- **THEN** 前两次步 `passed`、零会话；第三次步 `failed` 且 run 以 `Terminal::failed` 收敛，终态文案为基线架构专用模板并携 `reports/archi` 目录，零反馈边、零会话注入、模型与源码字节零变化

#### Scenario: 未检查不等于通过

- **WHEN** 观察根下无架构模型（`status = skipped`），或全量模式下零可判文件（`noChanges`）
- **THEN** 步 `passed` 且 detail 逐字为「未检查（无模型）」/「未检查（无可判文件）」；报告 `status` 原样保留，MUST NOT 被呈现为 `clean`

#### Scenario: 结构错同样拦截且零 panic

- **WHEN** 模型含 `cycle` / `entryOutsidePath` / `duplicatePath` 任一结构错（读盘成功、`structuralErrors` 非空）
- **THEN** 步 `failed`、反馈文本（`FeedbackLoop` 臂）或基线终态文案（`Terminal` 臂）含该结构错（file / line / 元素名），检查过程零 panic、零源码写入

#### Scenario: 两份资产的债不阻断

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing` + 41 条 `apiEntryMissing`（`status = warnings`）
- **THEN** 三处挂载的检查步都 `passed`（`warn` 档不进 `passed`）；反馈边零消耗

#### Scenario: 反馈文本有界且提示分两类

- **WHEN** 报告含 12 条 `errors`（其中 6 条为「缺边」、6 条为 `apiMissing`，一条聚合了 40 处 `occurrences`）
- **THEN** 注入 executor 的文本按元素对聚合并截断到 `MAX_REPORT_CHARS` 量级（每条至多两处 `file:line`）；文本含两条处置提示（拓扑类回 proposal / 登记类在本相位修），全量明细可由报告文件回查
- **AND** 两句的取舍四态各成立（按 `fix_scope(kind).layer()` 的集合，不按桶）：① 只含 `pathNotFound`（`warnings[]`、登记层）⇒ **只登记段**；② 只含「缺边」（`errors[]`、拓扑层）⇒ 只拓扑段；③ 只有 `siblingOverlap`（`warnings[]`、登记层）⇒ **只登记段**；④ 混合（拓扑 + 登记）⇒ 各一次。仅 P1 结构错 ⇒ 两句皆不出现（结构错按既有「单列」形态呈现）
- **AND** 两句来自同一常量（`FIX_HINT`，装配在 `crates/infra/archi/src/runner.rs` 的 `compose_text`）、在该 crate 内各恰一处字面量；`step_archi_check_feedback` 只透传 `outcome.diagnostics` 逐字；本步 MUST NOT 依赖任何角色 md 的措辞——14 份角色 md 字节零变化

#### Scenario: 看护配置非法走 Err 臂

- **WHEN** 观察根下 `config.json` 的 `ignore` 条目缺 `checks`（或 `checks: []`），或写旧 `pathRules` 第三键，随后驱动一次 `archi_check` 步
- **THEN** runner 返回 `Err(CheckError::Config)`，`run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」，内层文案点名具体条目）；不产出报告、不落盘、零 panic

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Infra.ArchiRuntime`（`packages/desktop/src-tauri/crates/infra/archi/`） | 结论派生与错误透传 | `runner.rs` 零逻辑改动：`CheckError::Config(message)` 经 `Err` 臂透传（本变更只改消息来源的配置校验）；`passed` 口径经 `drift::check` 单点传导（被抑条目已在判定域 `derive_status` 之前滤除）；`runner_test.rs`：跨 crate 嵌套夹具的 `pathRules.disabled` 配置改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`），`Err` 臂文案断言随新配置非法形态（缺 `checks` / 未知键 `pathRules`） |

### API: 门禁语义

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiCheck` 步 `Err` 臂 | 文案来源变化 | 看护配置非法示例由 `pathRules` 换为新 `ignore` 严格性；臂的路由与失败形态逐字不变 |
| `passed` / `status` 语义 | 零改动 | 三合取与五值推导逐字不变（按检查项屏蔽的效果由 `desktop-archi-drift` 在 `derive_status` 之前传导） |
