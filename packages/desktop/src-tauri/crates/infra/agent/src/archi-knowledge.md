# 架构模型须知

## 三资产分工
TOML 答拓扑：谁在谁的里面、谁依赖谁。schema（唯一凭据）答接触面：跨过这条边时它长什么样。md 答理由：为什么这样切、有什么坑。过度设计 = 回答自己不该回答的那个。文档是产品面（架构页渲染给用户读）。

## 拓扑与登记两层
拓扑（人的决策）：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记簿（代码与磁盘事实）：`path` / `entry` / 关系上选用的名字。判据：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记，不能 ⇒ 拓扑。

## 设计顺序
跨相位：先拓扑 → 再接触面 → 最后理由。

## 三条不可越界
- 文档不列接口：导出名的唯一持有者是 schema；历史 fence 读面不读、MUST NOT 新增。
- schema 不写理由：`x-function.description` 只写调用方要知道的语义，MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`。
- TOML 不造空元素：每个元素至少一条接触面。

## 工具面
全相位读四件：`archi_search` 发现 / `archi_module` 定位与三资产 / `archi_drift` 漂移读数 / `archi_scaffold` 字段词典；写两件：`archi_element` / `archi_relation`——参数面即字段清单，坏文本零落盘；MUST NOT 手拼 TOML。
两格例外：`archi_api`（三动作 `bootstrap` / `link` / `check`）与 `archi_generate`（生成物重生成、MUST NOT 手改生成物）只在登记与接触面的写权会话下发；本会话未下发者即不属本相位，MUST NOT 调用。
工具表达不了的才手改，改完 `archi_module` 自查（结构诊断带 `file:line`）；`archi_drift` 非空即逐条修；`config.json` 管 `ignore` / `exclude`。

## 留给判断
`kind` / `path` / `api` / 依赖的选择无机械答案；纯分组容器用 `composite`。接口面留白写空 schema（`$defs {}` + `properties {}`），不要编造导出。
