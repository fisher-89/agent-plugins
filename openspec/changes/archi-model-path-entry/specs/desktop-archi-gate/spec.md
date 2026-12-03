# desktop-archi-gate Specification（delta: archi-model-path-entry）

## Purpose

门禁结论语义只动一处：`error` 档的漂移成员删去 `ambiguousOwner`（该 kind 随 I7 搬装载期而退役）。`path` 的同根 / 同入口矛盾现在由 `model.structuralErrors`（`duplicatePath`）承担，仍走既有「结构错 ⇒ 不通过」的路。反馈取段规则（按 `fix_scope(kind).layer()`）逐字保留，语料中的 `ambiguousOwner` 一臂换为 `siblingOverlap`（登记层、`warnings[]`）。

## MODIFIED Requirements

### Requirement: ArchiCheck 步结论语义与反馈边

ArchiCheck 步 SHALL 按报告派生结论并按所在表项的 `on_fail` 分派（执行体见 desktop-change-orchestration「ArchiCheck 步接线与反馈边」）：

- `passed` SHALL 为 `errors.is_empty() && model.structuralErrors.is_empty() && error 档 apiFindings 为空`；`warnings` / `suppressed` 一律 MUST NOT 影响 `passed`。**该判据对四处挂载完全相同**——同一份代码 MUST NOT 在基线与内容相位得到相反结论。
- **`error` 档的成员（本变更换面）**：P1 家族（结构诊断 **11 类**，含新增的 `entryOutsidePath` / `duplicatePath`；五个契约自相矛盾值）与 P3 家族（`apiMissing` / `apiSignatureMismatch` / `unfulfilledDeclaration` / `unusedDeclaration` 且元素有代码）。`docMissing` / `schemaMissing` / `apiUndeclared` / ② / ②ᵃ / ④ / `noPath` / `apiEntryMissing` / `pathNotFound` / `siblingOverlap` / `ancestorContainment` 全为 `warn`，MUST NOT 进 `passed`。**`ambiguousOwner` 已退役**：同根 / 同入口矛盾由装载期 `duplicatePath` 承担（`model.structuralErrors` 非空 ⇒ `passed = false`，走既有结构错路），MUST NOT 在漂移 `errors[]` 里保留同名条目。
- `status = clean` / `warnings` → 步 `passed`（detail 携状态词与扫描文件数；**detail MUST NOT 再携 `mode`**）；`status = errors` → 步 `failed`，随后按 `on_fail` 分派：`FeedbackLoop { limit }`（dev-design / code-analyze / implement）进定向反馈边，超限升格相位 fail；`Terminal`（initialize）单发终态停止 run。
- `status = skipped`（无模型）/ `noChanges`（无可判文件）→ 步 SHALL `passed`，但 detail MUST 显式写「未检查（无模型）」/「未检查（无可判文件）」，MUST NOT 写成「检查通过」。
- **`Terminal` 臂的结论语义（initialize 专项）**：`passed = false` → 步节点 `failed`（detail 为诊断摘要）并 `Terminal::failed`，终态文案 SHALL 为 initialize 族专用模板「基线架构检查未通过，请在基线上修复模型或代码后重新发起（基线的债不属于本次变更）；报告目录 {dir}」，MUST NOT 复用 static-check / test-execution 的基线文案。该臂 MUST NOT 发起 WorkerAgent 会话、MUST NOT 消耗反馈边计数、MUST NOT 自动改写模型或源码。
- **`Err` 臂**：runner 返回 `Err`（看护配置非法 / 扫描硬失败 / 模型结构错停摆以外的一切硬失败）SHALL 由 `run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」，内层文案点名非法条目）——与同相位 static-check 的 `Err` 臂同形。**`pathRules` 非法（未知规则名 / 缺 `reason`）属看护配置非法**，走本臂。
- 反馈诊断文本 SHALL 由本 runner 侧装配并**有界**：按元素对聚合，逐条渲染 `kind` + 对端 + 出现次数 + 至多两处 `file:line`，整体不超 `MAX_REPORT_CHARS` 量级；全量明细走报告文件，MUST NOT 塞进反馈文本。**结构诊断（含两条新诊断）单列**，不铺开成元素对条目。
- **反馈处置提示按判据的落点层取段**：文本 SHALL 含一条固定提示，按报告里命中的判据**类别**给不同落点——① 拓扑层（`ElementExists` / `Kind` / `Hierarchy` / `Relation`）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② 登记层（`Path` / `Entry` / `Schema` / `Doc` / `RelationApis`）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。取段判据 SHALL 是 **`fix_scope(kind).layer()` 的集合**（映射表单源在 `desktop-archi-drift`「处置层派生单点」，两段各出现一次、缺一类即不出现），**MUST NOT 按报告的桶推断**：`pathNotFound` / `siblingOverlap` / `ancestorContainment` 只落 `warnings[]` 却属登记层，`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两段。两句来自同一常量模板（`compose_text` 的 `FIX_HINT`），装配点仍在 runner（`crates/infra/archi`），`step_archi_check_feedback` 只透传 `outcome.diagnostics`。
- 步失败 SHALL NOT 触发代码自动改写（无自动修复、无文件写入）：改代码是 executor 的活，改模型要回到对应写权相位。

#### Scenario: 三态分派

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 dev-design 的检查步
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
- **THEN** 四处挂载的检查步都 `passed`（`warn` 档不进 `passed`）；反馈边零消耗

#### Scenario: 反馈文本有界且提示分两类

- **WHEN** 报告含 12 条 `errors`（其中 6 条为「缺边」、6 条为 `apiMissing`，一条聚合了 40 处 `occurrences`）
- **THEN** 注入 executor 的文本按元素对聚合并截断到 `MAX_REPORT_CHARS` 量级（每条至多两处 `file:line`）；文本含两条处置提示（拓扑类回 proposal / 登记类在本相位修），全量明细可由报告文件回查
- **AND** 两句的取舍四态各成立（按 `fix_scope(kind).layer()` 的集合，不按桶）：① 只含 `pathNotFound`（`warnings[]`、登记层）⇒ **只登记段**；② 只含「缺边」（`errors[]`、拓扑层）⇒ 只拓扑段；③ 只有 `siblingOverlap`（`warnings[]`、登记层）⇒ **只登记段**；④ 混合（拓扑 + 登记）⇒ 各一次。仅 P1 结构错 ⇒ 两句皆不出现（结构错按既有「单列」形态呈现）
- **AND** 两句来自同一常量（`FIX_HINT`，装配在 `crates/infra/archi/src/runner.rs` 的 `compose_text`）、在该 crate 内各恰一处字面量；`step_archi_check_feedback` 只透传 `outcome.diagnostics` 逐字；本步 MUST NOT 依赖任何角色 md 的措辞——14 份角色 md 字节零变化

## Module Contract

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

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-gate:57` | `ambiguousOwner` 属 P1 家族、两条成因同档 | 删；同根 / 同入口由装载期 `duplicatePath` 承担 |
| `desktop-archi-gate:95` | 只有当 `ambiguousOwner`（`errors[]`、登记层）⇒ 只登记段 | 只有 `siblingOverlap`（`warnings[]`、登记层）⇒ 只登记段 |
| `desktop-archi-gate:216` 等 Module Contract 历史行 | `ambiguousOwner` 进 error 档 | 历史增量留档 |
