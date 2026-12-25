# Desktop.Components.Standard.Tooltip

## 职能

文本气泡（`TextTooltip`）：把原语层的 HoverCard 封装成「悬停即显一行说明」的业务组件——包裹任意触发元素，悬停时呈文案。

## 环境背景

- 底座是原语层 `ui` 的 HoverCard 系列（HoverCard / HoverCardTrigger / HoverCardContent）。
- 消费面：图标按钮的语义补足（如探索页新建 / 导入触发器）与列表行的说明文案。

## 模块内共识

- 只承载纯文本说明（`text`）；富内容弹层不用本件。
- 触发器以 render 属性挂到 HoverCardTrigger 上——传任意可渲染元素即可。

## 特殊场景

- **无文案**：调用方不传 text 时应改用裸按钮，而非空气泡。
