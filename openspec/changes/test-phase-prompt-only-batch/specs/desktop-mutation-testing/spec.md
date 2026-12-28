## MODIFIED Requirements

### Requirement: score 口径与逐 suite 阈值判定

突变得分 SHALL 沿既有公式：`score = (killed + timeout) / (total - ignored - compileError - runtimeError)`（分母排除 ignored + compileError + runtimeError；分母为 0 → 100.0），MUST NOT 引入百分比平均等新口径。阈值 SHALL 取 suite 配置 `mutation.score`（`.dev-team/config.json` 既有字段：desktop 60 / src-tauri 60）。门禁结论 SHALL 为逐 suite 判定、全过即 pass（任一 suite `score < threshold` 即 fail）。多 suite 计数归并 SHALL 沿 `merge_mutation_blocks` 既有计数求和公式（桶块当输入，MUST NOT 新增归并公式）。归并 MutationBlock SHALL **只服务载荷展示**（`MutationTestOutcome.score` / `threshold` / `counts`），MUST NOT 落 `summary.json`——summary 已无 `mutation` 位（原回填面 `backfill_summary` 与 `aggregate_mutation` 一并退役）。载荷 score 是**展示口径**（计数求和后按首块阈值换算），MUST NOT 作门禁判据——门禁判据恒为逐 suite `pass` 布尔（`suite_results.iter().all(|(_, block)| block.pass)`），本变更对该判据零改动。

#### Scenario: 公式与分母排除

- **WHEN** 某 suite 突变计数为 killed=80 / survived=10 / timeout=5 / ignored=3 / compileError=2 / runtimeError=0 / total=100
- **THEN** score = (80+5)/(100-3-2-0) = 89.47（两位舍入），与既有 score 公式逐字一致

#### Scenario: 逐 suite 判定全过即 pass

- **WHEN** 一次 MutationTest 覆盖 desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68
- **THEN** 门禁结论 fail（desktop 未达标），反馈携未达标 suite 的 score / threshold 与报告路径清单

#### Scenario: 归并块只做载荷不落盘

- **WHEN** 一次 MutationTest 覆盖两 suite 且执行完毕，随后审查 `reports/test/summary.json` 与 `MutationTestOutcome`
- **THEN** summary.json 无 `mutation` 键（`backfill_summary` 面不存在）；载荷 `score` / `threshold` / `counts` 仍在且等于归并块的值，逐 suite 明细在 `feedback_text` 与报告树可查

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| （无代码模块；仅 spec 文本） | `openspec/specs/desktop-mutation-testing/spec.md` | 阈值数字改现行值 desktop 60 / src-tauri 60（与 `.dev-team/config.json` 一致）；逐 suite 判定场景改「一过一不过」的一组数（52 / 68 → desktop 未达标）；`.dev-team/config.json` 零改动 |
