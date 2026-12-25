# Backend.Core.Archi.Parse

## 定位与功能

TOML 源解析面：`SourceParser` 契约 + `TomlParser` 实现。把 `<架构域>/models/**/*.toml`
（每元素一份）递归读成格式无关 AST（`Model`），按 repo 相对路径字典序合并，十四类结构
诊断逐条产出。

## 环境背景

只读盘（模型目录由 `foundation::layout::archi_models_dir` 派生、递归收集），零写盘。不
依赖任何上层 crate，供 Graph / Dto / Diff / Resolve 等面取模型。

## 模块内共识

- **目录缺席与停摆可分**：模型目录不在或零个 `.toml` = 空模型、零诊断；单个文件读不
  出来必报 `syntaxError`，MUST NOT 静默丢文件。
- 未知键、缺必填、值不在封闭值域各成一类诊断；值域类错误列出全部合法值。
- **一文件一个元素**：单文件元素表 > 1 即 `multipleElementsInFile`（parse 层自实现；
  位置取第 2 个元素表头，message 列全部 FQN）。
- 解析产出的关系名单保持原序——不重排、不去重。

## 特殊场景

- 空目录 / 冷启动 → 合法空模型，不报错。
- 结构诊断非空 → 下游（图投影 / 生成批入口 / 门禁）整图停摆。
