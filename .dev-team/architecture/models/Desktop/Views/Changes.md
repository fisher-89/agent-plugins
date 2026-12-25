# Desktop.Views.Changes

## 职能

变更页：`/changes` 变更清单 + `/changes/:id` 变更详情。清单按月分组呈现 DB 单源的变更记录并承接新建 / 删除；详情是编排容器——左侧 agent 对话面板 + 右侧内容区（页签：流程 / 架构 / 测试），并在此派生执行根、取数 detail 与测试报告重取键。

## 环境背景

- 数据面：清单与详情均来自后端读命令（change 列表 / 单 change 聚合详情，库读史 ∪ 在飞 run 活面一次返回）；取数收在 `hooks/`（`use-change-list` / `use-change-detail` / `use-change-flow-run` / `use-exec-output`）。
- 详情右栏页签复用 `ArchitecturePanel`（增量模式）与 `ChangeTestReportPanel`，流程区复用 `Desktop.Views.Changes.Flow` 的入口导出，对话面板是 `Desktop.Views.Changes.Agent`。
- 不归它管：状态机与调度归后端 `Backend.Core.Orchestration`；流程图布局与节点模型归 `Flow`；渲染器归 `Renderers`。

## 部件地图

| 位置 | 内容 |
|---|---|
| `change-list-view.tsx` | 清单页：按月分组、新建 / 删除入口、行内进详情 |
| `change-detail-view.tsx` | 详情页：左对话面板 + 右内容区（流程 / 架构 / 测试三页签）与 `ResizablePanelGroup` |
| `components/change-create-dialog.tsx` | 新建变更对话框 |
| `components/change-delete-dialog.tsx` | 删除变更二次确认 |
| `hooks/use-change-list.ts` | 清单取数与动作后刷新 |
| `hooks/use-change-detail.ts` | 详情取数（按 change id 寻址） |
| `hooks/use-change-flow-run.ts` | 流程运行控制（start / stop / confirm / answer）与运行通知 |
| `hooks/use-exec-output.ts` | 执行输出取数（stdout 增量） |

## 模块内共识

- **change 身份锚是 id**：详情按 change id 寻址（`/changes/:id`），name 只作展示；归档 change 为只读（禁发）。
- **执行根单点解析**：`detail.execRoot ?? detail.worktree`（归档回落主仓根）——下游（流程、会话、测试报告、架构增量画布）都用这同一份。
- **重取键由门禁步派生**：测试报告重取只看 `testExecution` / `mutationTest` 两步的身份与收口时刻；统一视图的聊天通知 `refreshTick` 不进测试页签。
- **取数无轮询**：挂载 / 显式刷新 / 动作后重取；运行态由事件通道推送。

## 特殊场景

- **详情未找到（id 未知）** → 空面而非错误（读命令的 Ok(None) 语义）。
- **在飞 run** → 页签顶部提示运行态，流程区呈 running 节点；对话面板按运行判据禁发。
- **删除当前选中 change** → 删后回清单页（导航回 `/changes`）。
