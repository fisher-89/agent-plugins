## ADDED Requirements

### Requirement: suite_thresholds 缺省档与工作区默认阈值同值

`suite_thresholds` 四档定位（framework + root 精确 → 框架 → 首个 suite → 缺省档）的末档取值 SHALL 与 `core/config` 的默认阈值同值：lines 70 / branches 60 / functions 65（`COVERAGE_LINES_DEFAULT` / `COVERAGE_BRANCHES_DEFAULT` / `COVERAGE_FUNCTIONS_DEFAULT`）；`crates/infra/checks/src/testexec/mod.rs` 的末档兜底 MUST NOT 自持另一组字面量（80 / 70 / 75 旧值零残留）。`checks::CoverageThresholds` 无 `Default` 实现时写字面量即可（不要求为本条新增 `Default`）。四档定位顺序、`coverage_meets_thresholds` 判据与「判定点单源在子报告层（逐 suite）」语义 MUST NOT 因本条改变。

#### Scenario: 空 suites 走缺省档且与 config 默认同值

- **WHEN** `suite_thresholds` 的 `suites` 为空（四档全不命中）
- **THEN** 返回 lines 70 / branches 60 / functions 65，与 `core/config` 的 `CoverageThresholds::default()` 逐值相等；`crates/infra/checks/src/testexec/mod.rs` 内 `80.0` / `70.0` / `75.0` 旧兜底字面量零命中

#### Scenario: 四档定位与判定点零改动

- **WHEN** 对照 `suite_thresholds` 四档与 `coverage_meets_thresholds` 调用点
- **THEN** 四档顺序（framework + root 精确 → 框架 → 首个 suite → 缺省档）逐档保留、无新增档；判定仍只在子报告层（逐 suite）发生，`suite_thresholds` 签名与返回类型零变更

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `crates/infra/checks/src/testexec/mod.rs` | `suite_thresholds` 末档兜底 `.unwrap_or((80.0, 70.0, 75.0))` → `.unwrap_or((70.0, 60.0, 65.0))`（对齐 `core/config` 默认）；四档定位、签名与判定点零改动 |
