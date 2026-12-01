# desktop-archi-api-check（delta）

> 基线：`openspec/specs/desktop-archi-api-check/spec.md`。**本变更**：ADDED ×1（透传条目退出 `apiMissing` 的类型面：判据读同一透传谓词）+ Module Contract 增量 ×1（别名谓词更名并换判据）。判据词汇十值、两支首错序、档位、纳管口径与 `apiFindings` 读数逐字不变。归档时 ADDED 原样并入基线，其余 requirement 逐字不动。

## ADDED Requirements

### Requirement: 透传条目退出 `apiMissing` 的类型面（判据读同一透传谓词）

`apiMissing` 的类型面 SHALL 只对**本地定义**求值：`$defs` 里的**透传条目**（带 `$ref` 且其余键 ⊆ 注记集）MUST NOT 进声明集——它在本文档没有定义，实现由目标元素承担；把它算进声明集会让每个父子接口恒报缺失（契约要求本模块导出、生成物却从不声明它）。

- **判据 SHALL 读同一谓词**：透传分类的唯一实现归 `desktop-archi-api`（定义在接口面，`apiMissing` 的类型面、`Contract` 投影与两个渲染器的分流共用它），本能力 MUST NOT 另写一份（例如「`$ref` 恰一键」这种局部判据——它会让「`$ref` + 注记」的条目重新掉回声明集）。
- **注记不改变分类**：`description` / `$comment` / `title` / `examples` / `x-common` 与 `$ref` 并存时，该条目仍是透传条目，`apiMissing` 的读数与不带注记时**逐字相同**（注记不是定义，也不是断言）。
- **判据面零新增**：`ArchiApiFindingKind` 仍十值、`severity()` 三档、`category` 七值、declared 支四步首错序、`occurrences.line = 0` 口径逐字不变；本要求 MUST NOT 引入新 kind、新档位或新的求值顺序。
- **坏形态在装载期死**：`$ref` 与其他结构关键字并存的条目（本地别名、`$ref` + `type` 等）由装载期 `validate_schema` 判 `ApiError` 停摆，判据面结构上收不到——MUST NOT 为它们产出半真 `apiFindings`。

#### Scenario: 注记与 `$ref` 并存不产 `apiMissing`

- **WHEN** 某元素 schema 的 `$defs` 含一条透传条目 `{"$ref": "<子元素>.schema.json#/$defs/Y", "description": "Y 的透传"}`，代码侧本模块不导出 `Y`；随后把该条目的注记删掉再跑一次
- **THEN** 两次都零 `apiMissing`（`Y` 的实现归目标元素），且两次 `apiFindings` 读数逐字相同；`occurrences` 里零 `Y`

#### Scenario: 坏 `$ref` 形态在装载期停摆

- **WHEN** 某元素 schema 的 `$defs` 含 `{"$ref": "#/$defs/A"}`（本地别名）或 `{"$ref": "<外部串>", "type": "object"}`
- **THEN** 装载以 `ApiError` 停摆（文案点名本地别名 / 结构关键字），**整份报告不产出**（MUST NOT 跳过该元素继续判、MUST NOT 产出半真 `apiFindings`）

## Module Contract

### 模块增量：透传条目谓词单点化（defs-entry-key-closure-gate）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | `apiMissing` 的类型面排除 | 别名谓词**更名并改判据**：由「`$ref` 是唯一键」改为「含 `$ref` ∧ 其余键 ⊆ 注记集」——注记与 `$ref` 并存的条目从此被判为**透传**，不再进 `declared_types` ⇒ 不再产生 `apiMissing`。谓词本体与注记集切片的持有处归 `desktop-archi-api`（落点建议 `contract.rs`，零新增依赖边），本能力只消费；判据两支首错序、`category_of`、`severity()`、`ALL` 长度、`gating_findings` 与 `passed` 推导逐字不变 |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | 别名六形态边界用例按新判据改判（注记 + `$ref` ⇒ 透传；结构关键字 + `$ref` ⇒ 非透传，且该形态在装载期即被拒——判据面收不到）；源码自证用例的计数锚（定义 1 处 + 调用 3 处）随更名与新消费点**重算**，MUST NOT 以放宽计数或删断言代替 |

### API: 判据与报告面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFindingKind` / `ALL` / `as_str` / `severity()` | 零改动 | 仍十值；`error` 仍恰 `apiMissing` / `apiSignatureMismatch`，`off` 恰 `apiUndeclared`，其余七项 `warn` |
| 两支求值序 / pair 锚点 / `category_of` | 零改动 | none 支 2 步、declared 支 4 步（`docMissing` → `apiEntryMissing` → `apiMissing` → 一致性）、pair 锚点 `nested → ref → shadowing` 逐字不变 |
| `apiFindings` 读数与纳管口径 | 零改动 | 本仓在盘 13 份 schema **零 `$ref` 条目** ⇒ 读数逐字不变（基线 35 条 `docMissing`）；纳管 = `declared` ∧ schema 在盘，逐字不变 |
| DTO / IPC / `bindings` | 零改动 | 零新 kind、零字段 ⇒ `bindings:export` 幂等 |
