# Desktop.Components.Standard.Select

## 职能

受控下拉选择控件（`StandardSelect<T>`）：从给定条目里选一项，支持泛型取值（字符串或数字）。没有「自由输入」——那是 `Combobox` 的职责。

## 环境背景

- 底座是原语层 `ui/select`（Select / SelectTrigger / SelectContent / SelectItem / SelectValue）。
- 入参条目为 `{ value, label }` 列表；`placeholder` 缺省「请选择」。

## 模块内共识

- **值语义**：`value` 为 `T | null`——`null` 表「未选择」，与 `Combobox` 的空串留空语义分开；变更回调整体替换（含 `null`）。
- **受控唯一**：不持内部选择态，选中值完全由调用方传入。

## 特殊场景

- **禁用态**：`disabled` 透传底座，触发器不可展开。
