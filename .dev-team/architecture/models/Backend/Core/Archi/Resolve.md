# Backend.Core.Archi.Resolve

## 定位与功能

坐标切片（`resolve`）：把文件 / 目录 / 元素集合翻成一份坐标报告——逐文件归属、元素三资产
在盘、缺口六类、区域四类、资产落点、邻居汇总组。

## 环境背景

**零解析、零扫代码、零 walk**：只读模型图（`ModelGraph`）、归属索引（`OwnerIndex`）、
排除集（`ExcludeSet`）与入口三态（`EntryState`），在盘探测只做 `exists` 级。

## 模块内共识

- 只有事实、不给处置（哪个相位修由提示词决定）；无主文件是模型缺口不是错误。
- 区域四类：`equal` / `inside` / `partial` / `containing`（`containing` 是包住该目录的
  祖先——它不拥有目录里的文件，故永不进 `matches`）。
- 输入上限（文件 / 目录 / 元素 50 / 50 / 100 条）超出即截断 + `truncated` 留痕，不 Err。

## 特殊场景

- 空模型合法：全部 `element = null`。
- 某元素 FQN 不在模型 → 结果里该元素缺席（不是 Err）。
