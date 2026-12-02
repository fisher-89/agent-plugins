# desktop-archi-canvas Specification（delta: archi-assets-phase-responsibility）

## Purpose

漂移报告的结构换面（`observations` 字段退役、①/①ᵃ 升为漂移条目）连带两处呈现面收口：`unfulfilled` 边标记的取数源由 `observations[]` 改为 `errors[]` ∪ `warnings[]`（P3 两档同读——元素有代码落 `errors[]`，未激活 / 不可判 / 依赖事实取不到落 `warnings[]`，只读 `errors[]` 会漏掉三条降级档的灰虚线），两挂载点不再按 `full` / `incremental` 分流取数（模式轴退役，两处取同一份全仓报告；组件的 `mode` 入参仍保留，只承载「能力差异」的写入口门控）。边四值词汇（`none` / `unfulfilled` / `crossKind` / `exempt`）与样式映射**零改动**。

## MODIFIED Requirements

### Requirement: 漂移标记呈现契约（只认标记，不认判定）

画布 SHALL 接受一组**标记**并按标记渲染，标记的**产生**（何时算漂移、如何判定）MUST NOT 在本能力定义。**可呈现**的标记词汇 SHALL 为封闭集（边）：

```
边标记   none         实线（无标记）
         unfulfilled  灰虚线（声明未兑现）
         crossKind    橙虚线（跨 kind 向上，提示价值而非约束）
         exempt       灰实线（豁免；元素信息面板内呈现 reason）
```

- **节点标记不呈现**：节点标记词汇（`none` / `unfulfilled`）仍由图元素 DTO 的 `mark` 字段承载并纳入 `desktop-archi-model` 的词汇对拍，但本能力 MUST NOT 呈现节点级标记——画布节点与元素树节点只呈短名，无状态点 / 无节点标记样式分支。
- **左栏文件树的归属标记不属本能力**：左栏文件树节点的 `FileTreeMark` 五值（`elementRoot` / `ambiguous` / `member` / `containsElements` / `none`）SHALL NOT 与本条目的节点标记词汇混同——其定义、渲染与优先级归 `desktop-archi-file-tree`；本能力 MUST NOT 借文件树呈现漂移违例、MUST NOT 把 `unfulfilled` 映射到 `FileTreeMark` 任一类。
- **结构错不产生标记**：结构错一律以停摆态替代（见上一条），边级与节点级「结构错」标记 MUST NOT 存在——否则等于承认「残缺图 + 红点」这一被否形态。
- **未知标记值** SHALL 退化为中性样式（`none`）并 MUST NOT 崩溃；词汇扩展 SHALL 走「改本 requirement + 同步词汇对拍语料」两处，MUST NOT 静默新增。
- **标记生产源（本变更换锚）**：标记 SHALL 由漂移报告派生——检查报告（`archi_drift` 的 `errors` / `warnings` / `suppressed` 三段，见 desktop-archi-drift「报告结构与 status 五值」）经**取数侧纯函数**映射为**边**标记：`errors[]` 与 `warnings[]` 中 `kind = unfulfilledDeclaration` 的 `(from, to)` → 该边 `unfulfilled`；`suppressed[]` 的 `(from, to)` → 该边 `exempt`（reason 随元素信息面板呈现）。**取数源由 `observations[]` 改为 `errors[]` ∪ `warnings[]` 的原因**：观察项桶已退役，`unfulfilledDeclaration` 是漂移条目（P3：元素有代码即 `error`、无代码 / 不可判 / 依赖事实取不到为 `warn`）——它是**同一个事实的两种档位**，故 `errors` 与 `warnings` 两段都 MUST 被读（只读 `errors` 会漏掉「未激活 / 不可判 / 依赖事实取不到」三档的灰虚线）。映射 MUST 只读报告、MUST NOT 重算归属或判定（判定在 `desktop-archi-drift`）；MUST NOT 派生节点标记——节点标记不呈现，画布节点与元素树只呈短名。`marks.ts` 的边四值样式映射与词汇契约零改动。**两挂载点 SHALL 同源取数、不再按模式分流（本变更）**：挂载点 A（`/architecture`）与挂载点 B（change 详情）都取**同一形态的全仓报告**（观察根：A = 主仓根、B = `detail.worktree`，归档 change 回落主仓根）——模式轴已退役，MUST NOT 出现第二套标记派生，也 MUST NOT 再按 `mode` 字段分支。

#### Scenario: 标记驱动边样式

- **WHEN** 图数据中某边标记为 `unfulfilled`、另一条为 `crossKind`、另一条为 `exempt`
- **THEN** 三条分别呈灰虚线 / 橙虚线 / 灰实线；`exempt` 边在元素信息面板内呈现 reason 文本；无标记（`none`）边呈实线

#### Scenario: 未知标记退化不崩

- **WHEN** 图数据中出现词汇外的边标记值
- **THEN** 该边按中性样式渲染，画布不崩溃、不空白

#### Scenario: 报告驱动标记（两段都读）

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`（`App.Billing` → `App.Auth`）、一条 `warnings[].kind = unfulfilledDeclaration`（元素无代码，`App.Legacy` → `App.Auth`）与一条 `suppressed[]`（`App.Billing` → `App.Legacy`，reason 在位）
- **THEN** 三条边分别呈灰虚线、灰虚线、灰实线（`exempt`，元素信息面板内呈现 reason）；报告未提及的边保持 `none`；取数函数 MUST NOT 读 `observations` 键（该键已不存在）

#### Scenario: 零报告或零漂移零标记

- **WHEN** 检查报告状态为 `clean` / `skipped` / `noChanges`，或取数失败
- **THEN** 全部边为 `none`（实线），画布不空白、不报错、不重复取数；取数失败另呈一行内提示（图照常渲染）

#### Scenario: 标记生产不派生节点标记

- **WHEN** 检查报告含一条 `errors[].kind = unfulfilledDeclaration`
- **THEN** 该边呈灰虚线，而 `from` 节点与元素树对应条目只呈短名、无状态点——节点标记词汇仅由 DTO 的 `mark` 字段承载并纳入词汇对拍，本能力 MUST NOT 呈现节点级标记

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 报告 → 边标记纯函数 | `driftMarks(report, graph) -> ArchiGraph`：只读 `errors` / `warnings`（`kind = unfulfilledDeclaration`）与 `suppressed` 三段、按 `(from, to)` 命中边；MUST NOT 读 `observations`（键已离场）；MUST NOT 派生节点标记；零判定、零 IO、无渲染依赖 |
| `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts` | 漂移取数（**本变更 −1 参**） | `useArchiDrift(root)`（去 `mode`）；`loadedKey` 改 `${root}`；三触发纪律、失败即清空、`report` / `loading` / `error` 返回形状逐字不变 |
| `packages/desktop/src/views/architecture/components/architecture-panel.tsx` | 挂载点 A 调用面 | 调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（只承载写入口门控，MUST NOT 参与报告取数） |
| `packages/desktop/src/views/architecture/lib/drift-marks.test.ts` | 取数语料 | 三段驱动（errors / warnings / suppressed）与「未知标记退化」「零报告零标记」两组既有用例；夹具删 `observations` 键 |

### 模块增量：取数源换锚（archi-assets-phase-responsibility）

| 项 | 变化 | 描述 |
|---|---|---|
| `unfulfilled` 的取数源 | 换锚 | `observations[].kind` → `errors[]` ∪ `warnings[]` 的 `kind = unfulfilledDeclaration`（两段同读，理由见 requirement） |
| 两挂载点的模式分流 | 撤线 | **取数面**的 `full` / `incremental` 分流删除（两处同源同形态，仅观察根不同）；组件的 `mode` 入参仍保留，只承载「能力差异」的写入口门控，MUST NOT 再参与报告取数或标记派生 |
| 边四值词汇与样式映射 | 零改动 | `marks.ts` 的四值样式契约、`none` / `crossKind` / `exempt` 的语义与渲染逐字不变 |
| 「能力差异（全量只读 / 增量可改档）」 | **语义收窄** | 该 requirement 的 `gate` 改档入口与「增量可改档」的能力差异随 `gate` 字段退役归 `archi-model-field-shrink`；**本变更不动它**（`gate` 字段仍在、改档入口仍在），故该 requirement 零 diff |
