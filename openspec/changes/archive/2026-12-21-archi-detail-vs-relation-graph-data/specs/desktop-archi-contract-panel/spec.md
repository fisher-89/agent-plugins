## MODIFIED Requirements

### Requirement: 元素信息面板契约段

元素信息面板（`ModelInfo`）SHALL 在「概览」与「入口文档」之间呈现本元素的契约判据事实，数据来源零新增：

- **本元素判据**：SHALL 从父级同一份 `apiFindings` 按 `element === fqn` 过滤后逐条列出（`kind` + `message`），零命中时一句「本元素无漂移」（空态 testid `archi-contract-drawer-empty`，不按 `api.status` 分叉）；MUST NOT 为面板单独 invoke 检查或报告。`docMissing` 按同一规则呈现，MUST NOT 为它另写分支。
- **三路径面归右栏「文档」分段（换语义）**：`ArchiApiRef` 的三条路径 SHALL 由右栏 `CardContent` 的「文档」分段承接——按**各自非空**逐条出文件页签并挂载 `FileViewerBlock`（首条页签缺省激活、正文经通用 `read_file` 自取）。三条路径现在是**各自独立**的事实（`contractPath` = 文档、`schemaPath` = 接口、`generatedPath` = 生成物），故「只有接口在盘」或「只有文档在盘」时 MUST NOT 出现「三条全空」；元素信息面板 MUST NOT 再渲路径行、MUST NOT 内联路径串。
- **文档页签＝资产①**：`declared` 元素的第一条非空路径（`contractPath`）承担「入口文档」的呈现职责——面板 MUST NOT 为**同一份派生 `<叶段>.md`** 另渲第二条路径行；`api = none` 元素的入口文档走面板的「入口文档」段（`ArchiModuleDetail.doc`，见 `desktop-archi-canvas`「元素信息面板内容与本期边界」），`declared` 元素若写了 `doc` 也照原样投影（该字段零判据，本变更不为它新增呈现规则）。
- **接口页签＝资产②**：`schemaPath` 的页签呈现的是**手写真相**（不是生成物），故本段 MUST NOT 给它挂「生成物 / 勿手改」一类标记；生成物页签（`generatedPath`）沿用既有呈现。
- **零新取数**：本段数据 SHALL 全部来自父级已取的报告（`apiFindings`）——MUST NOT 新增 IPC、MUST NOT 为契约段发起额外 `archi_module`（元素信息面板与右栏视图各自复用既有 `useArchiModule` 的同一次取数；该 hook 的载荷换 `ArchiModulePage`，`detail` 段承载契约 / 文档路径，`slice` / `rollup` 供关系图分段，取数次数与触发条件不变）。
- **不与入口文档段混装**：契约正文 MUST NOT 进面板正文通路（正文仍由通用 `read_file` 按路径承担，原「`docs` 关联集」一说不存在）；本段只呈判据，MUST NOT 内联契约 md 内容。

#### Scenario: 有接口元素的页签集合

- **WHEN** 聚焦接口与文档都在案的元素（如 `Backend.Infra.ArchiRuntime`）
- **THEN** 右栏「文档」分段按 `contractPath` / `schemaPath` / `generatedPath` 的非空项出三条页签，首条页签激活即经 `read_file` 取正文；元素信息面板契约段只列本元素判据，判据 0 条时呈「本元素无漂移」

#### Scenario: 只有接口在盘

- **WHEN** 聚焦「schema 在盘、文档缺失」的元素
- **THEN** 「文档」分段只出接口与生成物两条页签（文档页签不渲、不显示失效路径）；契约段可能同时呈一条 `docMissing`（本元素的文档迁移待办）

#### Scenario: 零判据元素的空态

- **WHEN** 聚焦 `api = none` 或无任何资产的元素
- **THEN** 契约段呈一行「本元素无漂移」说明（零判据），不渲任何路径行；不报错、不显示失效路径

#### Scenario: declared 元素零第二条入口文档

- **WHEN** 聚焦任一 `api = declared` 元素并审查指向入口文档的呈现位
- **THEN** 恰一条（右栏「文档」分段的文档页签）；「入口文档」段不渲染（`doc` 为 `null`）；两条同时出现即判违例

#### Scenario: 元素信息面板零新 invoke

- **WHEN** 打开任意元素信息面板并审查 invoke 次数
- **THEN** `archi_module` 恰两次（元素信息面板与右栏视图各一次，同一 hook / 同一载荷；右栏同一载荷承载文档 / 公共面 / 关系图三分段与 `slice` / `rollup`），`archi_api_check` / `archi_drift` 均零新增调用；`archi_relation` 零调用（命令已退役）

## Module Contract

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `src/views/architecture/hooks/use-archi-module.ts`（`Desktop.Views.Architecture`） | 取数 hook | 返回类型换 `ArchiModulePage`（`detail` / `slice` / `rollup`）；触发条件、组合键与调用次数（每聚焦恰两次）零改动 |
| `src/views/architecture/components/model-info.tsx`（`Desktop.Views.Architecture`） | 元素信息面板 | 契约段过滤（`finding.element === fqn` / `archi-contract-drawer-empty` 空态）逐字不变；`detail.api` 取路径；`ElementDrawerProps` 加 `exemptKinds` prop |
| `src/views/architecture/components/dashboard/architecture-node.tsx`（`Desktop.Views.Architecture`） | 右栏载荷分发 | 同一 `useArchiModule` 载荷供文档段三路径（`detail.api.contractPath` / `schemaPath` / `generatedPath`）与公共面（`detail.assets.interface`）与关系图分段（`slice` / `rollup`）；零新增 invoke |
| `src/views/architecture/components/architecture-panel.tsx`（`Desktop.Views.Architecture`） | 薄壳取数分发 | `apiFindings` 与本元素过滤结果照旧传给面板；`exemptKinds` 构造保留；零新增 invoke |
| `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts`（`Desktop.GeneratedBindings`） | 绑定再生成 | `archiModule` 返回类型换 `ArchiModulePage`（`detail` / `slice` / `rollup` 嵌套）；`archiRelation` 包装离场；其余命令签名逐字不变 |
