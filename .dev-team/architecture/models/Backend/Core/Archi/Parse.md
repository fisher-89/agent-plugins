# Backend.Core.Archi.Parse

## 定位与功能

TOML 源解析面：`SourceParser` 契约 + `TomlParser` 实现。把 `<架构域>/graph/model/*.toml`
读成格式无关 AST（`Model`），多文件按文件名序合并，十一类结构诊断逐条产出。

## 环境背景

只读盘（模型目录由 `foundation::layout::archi_graph_model_dir` 派生），零写盘。不依赖
任何上层 crate，供 Graph / Dto / Diff / Resolve 等面取模型。

## 模块内共识

- **目录缺席与停摆可分**：模型目录不在或零个 `.toml` = 空模型、零诊断；单个文件读不
  出来必报 `syntaxError`，MUST NOT 静默丢文件。
- 未知键、缺必填、值不在封闭值域各成一类诊断；值域类错误列出全部合法值。
- 解析产出的关系名单保持原序——不重排、不去重。

## 特殊场景

- 空目录 / 冷启动 → 合法空模型，不报错。
- 结构诊断非空 → 下游（图投影 / 生成批入口 / 门禁）整图停摆。
