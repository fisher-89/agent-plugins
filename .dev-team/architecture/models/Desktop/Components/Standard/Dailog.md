# Desktop.Components.Standard.Dailog

## 职能

模态对话框外壳（`StandardDialog`）：统一的标题区、内容区与 footer 双态（取消 / 提交 或 仅关闭）的对话框，供全站新建、确认、表单类弹窗复用。文件名与元素名沿用既有拼写 `dailog`（勿改）。

## 环境背景

- 底座是原语层 `ui/dialog` 的 Dialog 系列；开合态经同目录 `hooks/use-open` 归一（受控 / 非受控同一形态）。
- 调用方持 `open` / `onOpenChange`（受控）或 `trigger`（非受控）之一。

## 模块内共识

- **footer 双态**：`onSubmit` 为函数时呈「取消」+「提交」；否则仅呈「关闭」。提交以 `onSubmit(close)` 回调——**点击提交不自动关窗**，关窗时机由回调内显式调用 `close` 决定。
- **trigger 双态**：不传 `trigger` 时不渲染触发器节点（开合由受控入参承载）；传了则以 render 属性挂到对话框触发器上。
- **开合归一**：受控与非受控经 `useOpen` 统一，外部 prop 变化同步内部态，回调缺省安全。

## 特殊场景

- **`busy` 在飞态** → footer 按钮禁用、X 关闭入口缺席，取消 / 遮罩 / Esc 的关窗请求均不生效（开不受限）；进度呈现由调用方负责（如桌面级 `ProgressOverlay`）。
