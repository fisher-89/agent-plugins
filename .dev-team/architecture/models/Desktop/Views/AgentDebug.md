# Desktop.Views.AgentDebug

## 职能

`/agent` Agent 调试页：给定当前 workspace，提供「运行表单（发起一次 agent 会话）+ 历史运行清单 + 实况流」三件套，用于直接观察引擎回合的事件流。它是调试工具，不是面向最终用户的业务页（业务面板见 `Desktop.Views.Changes.Agent` 与探索会话）。

## 环境背景

- 会话状态面经共享 `hooks/use-agent-session`（source = debug）持有；消息与工具卡呈现复用 `Desktop.Components.Agent` 的会话视图（注入形态）。
- 历史运行清单来自运行史（debug 来源）；模型 / 供应商可选项经 `useAgentOptions` 取当前 workspace 的配置。
- 只读边界：页面不写 workspace 配置，不建变更；运行与停止经会话命令面。

## 部件地图

| 位置 | 内容 |
|---|---|
| `agent-debug-view.tsx` | 页面主体：表单 / 历史 / 流三段装配，页面级 chrome（视图切换行） |
| `components/agent-run-form.tsx` | 运行表单（引擎、模型、思考强度、权限档位等入参） |
| `components/agent-run-history.tsx` | 历史运行清单（点击回放该次会话） |
| `components/agent-raw-stream.tsx` | 原始事件流（JSONL 形态） |
| `hooks/use-agent-options.ts` | 模型目录 / 档位选项取数 |
| `hooks/use-agent-run-history.ts` | 历史运行清单取数（挂载一次 + 刷新） |

## 模块内共识

- **每跑重置（每跑 New 会话）**：发起新一跑时清空上一跑的 messages / events / chain 与会话镜像，不串场。
- **取数无轮询**：选项与历史只在挂载 / 显式刷新 / 动作后重取；实况流经会话事件通道推送。
- **视图切换行**：时间线 / 原始 JSONL 二选一（`aria-pressed` 标当前），运行中才呈「停止运行」入口。

## 特殊场景

- **`root` 为 null** → 只呈「请先在侧栏选择一个 workspace」，不挂表单与流。
- **启动阶段失败**（CLI 缺失 / spawn 失败 / store 失败）→ 顶部错误横幅直出后端原文。
