## ADDED Requirements

### Requirement: 决策 prompt 的测试代码自身归因（F1–F6）

`phase == "test-execution"` 的决策 prompt 的「覆盖率不足的归因框架」段 SHALL 在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前增一段 F1–F6 归因序（同一字符串字面量内，沿既有 `\n\` 续行风格）：**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）；字面序 SHALL 为 F1 → F2 → F3 → F5 → F4 → F6——**F5 排在 F4 之前**（先疑产码违约、后疑测试期望笔误）；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。

该新增 SHALL NOT 改动既有三根因（① 用例设计遗漏 / ② 文档落后于代码 / ③ 模块间依赖与接口设计不合理）、③ 的止损（范围外 ⇒ `stop`，`reason` 写清根因 / 影响面 / 建议；或先 `ask_user_question`）与 `MUST NOT 擅自动范围外的代码` 的任何字面；`prompt_test.rs` 在该段的 9 条既有 needle 逐字保留。新增文本 MUST NOT 含其它相位零注入断言的 leak 串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`），故非 `test-execution` 相位的零注入断言零改动。

#### Scenario: test-execution 归因段含 F1–F6 且 F5 先于 F4

- **WHEN** 以 `phase = "test-execution"` 组装决策 prompt
- **THEN** prompt 含「先排除测试代码自身缺陷」（F1 编译 → F2 夹具 / 前置 → F3 时序）、「再疑**产码违约**（F5）」、「再疑**测试期望笔误**（F4）」、「最后是规范存疑（F6）」；字面序为 F1 → F2 → F3 → F5 → F4 → F6，F5 字面排在 F4 之前、与收束句 `MUST NOT 改断言迁就实现` 相邻；含「F5 只允许『按正确契约修产码』或 `stop` / `ask_user_question`」与「MUST NOT 改断言迁就实现」

#### Scenario: 既有三根因与 9 条 needle 逐字保留

- **WHEN** 读 `prompt.rs` 的 `phase_attribution_section("test-execution")` 与 `prompt_test.rs` 的 needle 数组
- **THEN** ① / ② / ③ 三行、「回溯 `test-design`」、「回溯 **契约写权相位**」、「test-only 的 `code-analyze`」、「`proposal` 亦可承接」、「`stop`，`reason` 写清根因 / 影响面 / 建议」、「`ask_user_question`」与 `MUST NOT 擅自动范围外的代码` 逐字在场
- **AND** 新增段插在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前；段题 `## 覆盖率不足的归因框架` 仍恰一处（不新增标题）

#### Scenario: 其它相位零泄漏

- **WHEN** 以 `implement` / `dev-design` / `code-review` / `test-gen` / 空串 / `test-execution ` 组装决策 prompt
- **THEN** 零「覆盖率不足的归因框架」段、零 leak 串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`）；新增文本不含这三串，故 `decision_prompt归因段其它相位零注入` 的既有断言零改动

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Core.Orchestration.Protocol` | `crates/core/orchestration/src/protocol/prompt.rs` | `phase_attribution_section("test-execution")` 段内增 F1–F6 归因序（F5 排 F4 之前）；`decision_prompt` 签名与出参零变化，既有三根因字面零改动 |
| `Backend.Core.Orchestration.Protocol` | `crates/core/orchestration/src/protocol/prompt_test.rs` | 既有 9 条 needle 与其它相位零注入断言零改动；新增 needle `测试代码自身`（或 `F5`）可选 |
