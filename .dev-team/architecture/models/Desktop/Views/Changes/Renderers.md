# Desktop.Views.Changes.Renderers

## 职能

产物渲染器注册表与兜底呈现：把「产物信封（`envelope.kind` + payload）」路由到对应的 React 渲染组件。注册表是**纯映射**（`registry.ts` 的 `resolveRenderer`），未注册的 kind 一律落 `Fallback`（永不白屏）——未知产物是常态而不是错误。

## 环境背景

- 消费面：变更详情流程抽屉的产物页签（`ArtifactTabs` / `ArtifactView`）与节点详情。
- 渲染器入参恒为单个 `ArtifactEnvelope`；payload 是 `unknown`，各渲染器以类型守卫按形状收窄，不做 `as` 断言。
- 当前注册两类：`markdown-doc`（react-markdown + GFM）与 `tasks-progress`（任务清单进度）。

## 部件地图

| 位置 | 内容 |
|---|---|
| `registry.ts` | 注册表（kind → 渲染组件）与 `resolveRenderer` 路由 |
| `artifact-view.tsx` | 单信封卡片：kind 徽标 + 标题 + 版本 + 渲染器 |
| `artifact-tabs.tsx` | 多产物页签装配（单产物时直出卡片） |
| `markdown-doc-renderer.tsx` | markdown-doc 渲染器（GFM 表格 / 任务列表） |
| `tasks-progress-renderer.tsx` | tasks-progress 渲染器（逐项清单与状态） |
| `fallback.tsx` | 未注册 kind 兜底：`fallbackText` 原文 + 提示（缺文本时呈固定文案） |

## 模块内共识

- **新增产物 = 新增一个渲染模块 + 注册表追加一行**——不在别处开分支。
- **渲染器零取数、零状态**：只消费信封自带的内容；取数归抽屉 / 视图。
- **payload 先守卫再读字段**：渲染器自己判形状，形状不符退化为兜底 / 空态，不抛错。

## 特殊场景

- **未注册 kind** → `Fallback` 渲染 `fallbackText` 原文；无保底文本时呈「该产物类型暂无渲染器，且无保底文本」。
- **单产物** → 不出页签条，直出 `ArtifactView`。
