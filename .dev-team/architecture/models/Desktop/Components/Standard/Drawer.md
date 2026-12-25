# Desktop.Components.Standard.Drawer

## 职能

抽屉面板外壳（`StandardDrawer`）：从屏幕边缘滑出的面板，统一标题区、可滚动内容区与双态触发器，供详情、收件箱、元素信息等侧滑场景复用。

## 环境背景

- 底座是原语层 `ui/drawer`（Drawer 系列）+ `ui/scroll-area` 滚动容器；开合态经同目录 `hooks/use-open` 归一。
- 调用方持 `open` / `onOpenChange`（受控）或 `trigger`（非受控）之一。

## 模块内共识

- **开合归一**：与 `StandardDialog` 同源（`useOpen`），不另持第二份开关状态。
- **内容滚动**：内容区统一套滚动容器，长内容在面板内部滚动而非撑高页面。
- **trigger 双态**：不传 `trigger` 时不渲染触发器节点。

## 特殊场景

- **`modal` 开关**（缺省 `true`：遮罩 + 点遮罩关闭）：传 `false` 时无遮罩、容器不吃指针事件（页面其余区域仍可交互）。该开关只透传底层 Drawer，不落在内容节点的 DOM 属性上。
- **容器样式**：`containerClassName` 供调用方微调面板容器（如宽度）。
