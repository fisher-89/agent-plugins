## ADDED Requirements

### Requirement: Rust `pub type` 进入导出集后的 `apiUndeclared` 读数口径

Rust 取数面落地 `pub type` 抽取（见 `desktop-archi-api`「Rust 取数面的类型别名抽取（`pub type`）」）后，`apiUndeclared` 的判定规则 SHALL 逐字不变（`External ∧ kind ≠ Function ∧ !type_only` 减去 `$defs` 键集与伴生名豁免），本节只登记两个读数后果与处置裁决：

- **`<F>` 豁免从预付票变生效**：生成物（`.i.rs`）的函数类型别名 `pub type <F> = fn(…) -> …;` 自本批起被抽成 `External` 符号（`kind = Type`）；其名等于 `naming::function_alias(op.id)`，与既有伴生名豁免（`<C>Protocol` / `<C>Constructor` / `<F>`，`companion_map` 同源）一致 ⇒ **零新报**。全仓两处接线（`Backend.Core.Archi` 的 9 名 / `Backend.Infra.ArchiRuntime` 的 `FileStem`）各与 schema 的 `properties` 键逐一对应 ⇒ 零新报、`apiMissing` 零变化。
- **手写别名新进入 `apiUndeclared`（接受留后）**：`Backend.Core.Orchestration.Port` 的 3 个 future 别名（`BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`）、`Backend.Core.Orchestration.State` 的 `NodeKey`、`Backend.Infra.AgentRuntime` 的 `ResumeTranscript` 均不在任何 schema 的 `$defs` / `properties` ⇒ 三个元素各新增一条 `apiUndeclared`（`warn` 档、P2、不进 `passed`；`Port` 一条含 3 名，按既有名字去重口径）。**处置已裁决：接受留后**——本批 MUST NOT 补 schema `$defs`、MUST NOT 加 `config.json` `ignore`，实测计数写入 change `reports/`。
- **判据面零改动**：`check.rs` 的判据求值 / 首错序 / 档位 / 词汇、`severity()`、`category` 八值、`apiUndeclared` 的名字去重与 `type_only` 来源排除逐字不变；本批 MUST NOT 新增判据、MUST NOT 新增 ignore 机制。

#### Scenario: 生成物 `<F>` 别名零新报

- **WHEN** 元素代码写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`（生成物含 `pub type IsIdentifier = fn(&str) -> bool;`）且 schema 以 `is_identifier` 声明同名 op
- **THEN** 该元素 `apiUndeclared` 零条目（`IsIdentifier` 被伴生名豁免吸收）；`apiMissing` 零条目；`status` / `passed` 不因本批变化

#### Scenario: 手写别名三条新 warn 接受留后

- **WHEN** 对含手写 `pub type` 的 `Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State` / `Backend.Infra.AgentRuntime` 跑 `archi_drift` / `archi_check`
- **THEN** 三个元素各新增一条 `apiUndeclared`（`warn`、`category = contract`）：`Port` 的 `message` 名单恰含 `BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`（`occurrences` 聚合三处）、`State` 含 `NodeKey`、`AgentRuntime` 含 `ResumeTranscript`；`warn` 档不抬 `passed`；`config.json` 零新增 `ignore` 条目、三元素 schema 的 `$defs` 零新增键

#### Scenario: 判据面零改动

- **WHEN** 对照本批 `crates/core/archi/src/api/check.rs` 与 `crates/core/archi/src/drift/report.rs` 的判据求值面
- **THEN** `ArchiApiFindingKind` 十一值、`ApiFindingSeverity` 二值、`category` 八值、`apiUndeclared` 的名字去重与 `type_only` 排除零改写（行为差异只来自取数面多抽了 `pub type`）；`REPORT_VERSION = 3` 不变

## Module Contract

### 模块增量：Rust 类型别名进入导出集后的判据读数（archi-rust-type-alias-extraction）

涉及模块：`Backend.Core.Archi`（`api/check.rs` 判据面零改动；`apiUndeclared` 消费面不变）、`Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State` / `Backend.Infra.AgentRuntime`（判据读数各新增一条 `apiUndeclared` warn，代码 / 契约 / 模型零改动）；其余模块零改动。

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/check.rs` | 判据单点求值（零改动） | `apiUndeclared` 判定（`External` ∧ `kind ≠ Function` ∧ `!type_only` − `$defs` 键集 ∪ 伴生名豁免）、`severity()`、`category` 八值、两支首错序与名字去重逐字不变；输出变化只来自取数面多抽 `pub type` |
| `crates/core/archi/src/api/naming.rs` | 伴生名映射（零改动） | `companion_map` 的 `<F>` 豁免（`function_alias(op.id)`；构造器除外）自本批起吸收 `.i.rs` 的函数类型别名 |
| `crates/core/archi/src/drift/report.rs` | 判据词汇（零改动） | `ArchiApiFindingKind` 十一值、`ApiFindingSeverity` 二值、`REPORT_VERSION = 3` 不变 |
| 本能力基线表（spec 面） | 不改写 | 历史快照不逐次回写；本批新读数（3 条 `apiUndeclared`、5 个名字）记入 change `reports/` |
| `crates/core/archi/src/api/check_test.rs` | 判据语料（零改动） | 判据正反例与断言值逐字不变（本批零新判据、零档位变化） |

### API: 判据与报告面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFinding` / `apiFindings` / `byCategory` | 零形状变化 | `apiUndeclared` 三条新条目（warn、`category = contract`、每元素至多一条）随报告照常出线 |
| `archi_check` / `archi_drift` | 零判据变化 | 判据求值、档位与 `passed` 推导零改动；`apiUndeclared` 恒 `warn`，不进 `passed` |
| `config.json` / 三元素 `.schema.json` | 零改动 | MUST NOT 为三条新 warn 加 `ignore`、MUST NOT 补 `$defs` 消红 |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| CLI / IPC 命令面 | 零改动 | 无新命令、无出参形状变化 |
| 契约面板 / 画布 | 零改动 | 判据按既有 `category` 呈现，`apiUndeclared` 新条目自动出线、无前端改动 |
