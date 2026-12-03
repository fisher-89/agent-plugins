# desktop-archi-gate Specification（delta: element-root-uniqueness）

## Purpose

定义架构漂移的**门禁挂载**：四处挂载（initialize 基线 + dev-design / code-analyze / implement 的反馈边）、结论语义与反馈边（`passed` 只看 `errors` / 模型结构错 / 错误档接口判据，`skipped` / `noChanges` 显式「未检查」非通过，反馈文本有界，超限升格相位 fail，不自动改代码）、runner port 与报告落盘、输入口径与观察根。判定语义本身不在本能力：扫描 / 定级 / 报告结构见 `desktop-archi-drift`，本能力只消费其报告并派生步结论。

本 delta 只换两处、都在「结论语义与反馈边」内：

- **`error` 档成员**：补入 `ambiguousOwner`（漂移侧 P1「结构 / 自相矛盾」）——重复的元素根是模型自相矛盾，与代码无关，从此阻断。`passed` 的三合取形状、四处挂载相同的判据、`skipped` / `noChanges` 语义逐字不变。
- **反馈文本的取段判据**：由「按报告的桶取段」改为「按判据的**落点层**取段」（`fix_scope(kind).layer()`，映射表单源在 `desktop-archi-drift`）。旧做法今天就在指错路——只含 `pathNotFound` 的报告只出拓扑段，而 `path` 是登记簿字段。两句字面量、单常量（`FIX_HINT`）、装配点（`infra/archi` 的 `compose_text`）、有界性、`walker` 只透传——全部逐字保留。
- **Purpose 的一处校正**：基线 Purpose 写「**两个**挂载点」，实为四处（本节 requirement 已自陈「四处挂载」，`archi-assets-phase-responsibility` 落地后的实际状态）。本 delta 的 Purpose 即更正后的文本。

## MODIFIED Requirements

### Requirement: ArchiCheck 步结论语义与反馈边

ArchiCheck 步 SHALL 按报告派生结论并按所在表项的 `on_fail` 分派（执行体见 desktop-change-orchestration「ArchiCheck 步接线与反馈边」）：

- `passed` SHALL 为 `errors.is_empty() && model.structuralErrors.is_empty() && error 档 apiFindings 为空`；`warnings` / `suppressed` 一律 MUST NOT 影响 `passed`。**该判据对四处挂载完全相同**——同一份代码 MUST NOT 在基线与内容相位得到相反结论（基线不另立更严判据）。
- **`error` 档的成员（本变更换面）**：P1 家族（结构诊断 + 五个契约自相矛盾值 + **漂移侧的 `ambiguousOwner`**）与 P3 家族（`apiMissing` / `apiSignatureMismatch` / `unfulfilledDeclaration` / `unusedDeclaration` 且元素有代码）。`docMissing` / `schemaMissing` / `apiUndeclared` / ② / ②ᵃ / ④ / `noPath` / `apiEntryMissing` 全为 `warn`，MUST NOT 进 `passed`。`ambiguousOwner` 的两条成因（重复 `path` / 目录型根与同主干文件型根共存）**同档**——判别按 `kind`，判据不识别成因（见 `desktop-archi-drift`「三类漂移与定级只看引入方」）。
- `status = clean` / `warnings` → 步 `passed`（detail 携状态词与扫描文件数；**detail MUST NOT 再携 `mode`**——模式轴已退役）；`status = errors` → 步 `failed`，随后按 `on_fail` 分派：`FeedbackLoop { limit }`（dev-design / code-analyze / implement）进定向反馈边，超限升格相位 fail；`Terminal`（initialize）单发终态停止 run。
- `status = skipped`（无模型）/ `noChanges`（无可判文件）→ 步 SHALL `passed`，但 detail MUST 显式写「未检查（无模型）」/「未检查（无可判文件）」，MUST NOT 写成「检查通过」。
- **`Terminal` 臂的结论语义（initialize 专项）**：`passed = false` → 步节点 `failed`（detail 为诊断摘要）并 `Terminal::failed`，终态文案 SHALL 为 initialize 族专用模板「基线架构检查未通过，请在基线上修复模型或代码后重新发起（基线的债不属于本次变更）；报告目录 {dir}」（`{dir}` = `ArchiCheckOutcome.report_dir`），MUST NOT 复用 static-check / test-execution 的基线文案。该臂 MUST NOT 发起 WorkerAgent 会话、MUST NOT 消耗反馈边计数、MUST NOT 自动改写模型或源码。
- **`Err` 臂**：runner 返回 `Err`（看护配置非法 / 扫描硬失败 / 模型结构错停摆以外的一切硬失败）SHALL 由 `run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」，内层文案点名非法条目）——与同相位 static-check 的 `Err` 臂同形。
- 反馈诊断文本 SHALL 由本 runner 侧装配并**有界**：按元素对聚合，逐条渲染 `kind` + 对端 + 出现次数 + 至多两处 `file:line`，整体不超 `MAX_REPORT_CHARS` 量级；全量明细走报告文件，MUST NOT 塞进反馈文本。
- **反馈处置提示按判据的落点层取段（本变更换判据）**：文本 SHALL 含一条固定提示，按报告里命中的判据**类别**给不同落点——① 拓扑层（`ElementExists` / `Kind` / `Hierarchy` / `Relation`）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② 登记层（`Path` / `Entry` / `Schema` / `Doc` / `RelationApis`）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。取段判据 SHALL 是 **`fix_scope(kind).layer()` 的集合**（映射表单源在 `desktop-archi-drift`「处置层派生单点」，两段各出现一次、缺一类即不出现），**MUST NOT 按报告的桶推断**：`pathNotFound` 只落 `warnings[]` 却属登记层，`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两段——按桶取段今天已把 `path` / `apis` 类缺陷指向 proposal。两句来自同一常量模板（`compose_text` 的 `FIX_HINT`，不是两份文案，MUST NOT 拆成两个常量）；装配点仍在 runner（`crates/infra/archi`），`step_archi_check_feedback` 只透传 `outcome.diagnostics`（本层零文案、零类别判断）。
- 步失败 SHALL NOT 触发代码自动改写（无自动修复、无文件写入）：改代码是 executor 的活，改模型要回到对应写权相位。

#### Scenario: 三态分派

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 dev-design 的检查步
- **THEN** 前两次步 `passed`（detail 分携「零违例」「N 条提示」，零 `mode` 字样），第三次步 `failed` 并注入一条 executor 修复会话（计数 +1）

#### Scenario: 基线三态分派（Terminal）

- **WHEN** 分别以 `status = clean` / `warnings` / `errors` 的报告驱动 initialize 表头的本步
- **THEN** 前两次步 `passed`（detail 携状态词与扫描文件数）、零会话；第三次步 `failed` 且 run 以 `Terminal::failed` 收敛，终态文案为基线架构专用模板并携 `reports/archi` 目录，零反馈边、零会话注入、模型与源码字节零变化

#### Scenario: 未检查不等于通过

- **WHEN** 观察根下无架构模型（`status = skipped`），或全量模式下零可判文件（`noChanges`）
- **THEN** 步 `passed` 且 detail 逐字为「未检查（无模型）」/「未检查（无可判文件）」；报告 `status` 原样保留，MUST NOT 被呈现为 `clean`；initialize 表头因此对未接入架构模型的工作区不构成阻断

#### Scenario: 结构错同样拦截且零 panic

- **WHEN** 模型含 `cycle` 结构错（读盘成功、`structuralErrors` 非空）
- **THEN** 步 `failed`、反馈文本（`FeedbackLoop` 臂）或基线终态文案（`Terminal` 臂）含该结构错（file / line / 元素名），检查过程零 panic、零源码写入

#### Scenario: 两份资产的债不阻断

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`（`status = warnings`）
- **THEN** 四处挂载的检查步都 `passed`（`warn` 档不进 `passed`）；反馈边零消耗

#### Scenario: 反馈文本有界且提示分两类

- **WHEN** 报告含 12 条 `errors`（其中 6 条为「缺边」、6 条为 `apiMissing`，一条聚合了 40 处 `occurrences`）
- **THEN** 注入 executor 的文本按元素对聚合并截断到 `MAX_REPORT_CHARS` 量级（每条至多两处 `file:line`）；文本含两条处置提示（拓扑类回 proposal / 登记类在本相位修），全量明细可由报告文件回查
- **AND** 两句的取舍四态各成立（按 `fix_scope(kind).layer()` 的集合，不按桶）：① 只含 `pathNotFound`（`warnings[]`、登记层）⇒ **只登记段**；② 只含「缺边」（`errors[]`、拓扑层）⇒ 只拓扑段；③ 只有 `ambiguousOwner`（`errors[]`、登记层）⇒ **只登记段**；④ 混合（拓扑 + 登记）⇒ 各一次。仅 P1 结构错 ⇒ 两句皆不出现（结构错按既有「单列」形态呈现）
- **AND** 两句来自同一常量（`FIX_HINT`，装配在 `crates/infra/archi/src/runner.rs` 的 `compose_text`）、在该 crate 内各恰一处字面量（MUST NOT 第二份副本、MUST NOT 拆成两个常量）；`step_archi_check_feedback` 只透传 `outcome.diagnostics` 逐字（本层零文案）；本步 MUST NOT 依赖任何角色 md 的措辞——`crates/core/workflow/src/prompts/` 的 14 份角色 md **全部字节零变化**（三份 planner md 的「拓扑 / 登记」写权分工措辞按 `desktop-phase-prompts` 既有口径保持；本变更只给它加「判据对象名 ⊆ `FixScope` 名字集」的约束，不改 md）

## Module Contract

### Function: `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `fix_hint` | 换判据 | `(report) -> String`：收集 `report.errors` ∪ `report.warnings` ∪ `report.api_findings` 各条目的 `fix_scope(kind).layer()` 集合，固定序（拓扑段在前、登记段在后）取段；两句皆缺（典型：仅模型结构错）⇒ 返回空串、不追加。MUST NOT 按 `errors` / `warnings` / `apiFindings` 桶推断落点 |
| `FIX_HINT` | 零改动（括注对齐） | 仍**一个常量两段可选句**，两句字面量在当前 crate 内各恰一处（MUST NOT 第二份副本、MUST NOT 拆成两个常量）；文档注释的段名与 `FixScope` 名字集对齐（拓扑层 / 登记层），MUST NOT 出现相位名 |
| `compose_text` 的装配与有界性 | 零改动 | 按元素对聚合、每条至多两处 `file:line`、`MAX_REPORT_CHARS` 截断与尾注逐字保留；`append_fix_hint` 的「取舍后为空即不追加」逐字保留 |
| `report` 落盘 / `fault` / 取消 | 零改动 | 报告槽位、文件名、写盘失败降级、取消以 `fault` 返回逐字不变 |

### API: 结论与反馈面（零形态变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiCheckOutcome` | 零改动 | 字段面（`passed` / `diagnostics` / `fault` / `report_dir` / `report_ref`）与 `passed` 三合取逐字不变；本变更只改「哪些条目进 `errors`」与「反馈文本取哪段提示」 |
| `ArchiCheckRunner` port | 零改动 | `run(root, name, cancel)` 与 `orchestration::port` 的归属不变 |
| `walker.rs` 的 `step_archi_check` | 零改动 | 四处挂载按 `on_fail` 分派（`Terminal` / `FeedbackLoop`）；注入文本仍取 `outcome.diagnostics` 逐字（**本层零文案、零类别判断**） |
| `crates/core/workflow/src/prompts/**` | 零改动 | 14 份角色 md 字节零变化（提示文本的唯一出处仍是本 crate 的 `FIX_HINT`） |

### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../infra/archi/src/runner_test.rs` | 语料（新增） | 取段四态（只 `pathNotFound` ⇒ 只登记段；只「缺边」⇒ 只拓扑段；只有 `ambiguousOwner` ⇒ 只登记段；混合 ⇒ 各一次）+ 仅结构错 ⇒ 两句皆无；`FIX_HINT` 单源锚（一个常量、两句字面量各恰一处）与有界性断言逐字保留。第 ① 态对旧实现是**缺陷证据**（旧实现给拓扑段）|
| `.../orchestration/src/walker_test.rs` | 零改动 | 只断言透传（`fix_prompt` 逐字含 `diagnostics`）；四处分派语料逐字不变 |
| 门禁挂载点与 `passed` 语料（`desktop-workflow-write-face` / `orchestration` 侧） | 零改动 | 四处挂载、`ARCHI_FEEDBACK_LIMIT`、报告槽位、`skipped` / `noChanges` 文案逐字不变 |
