# Desktop.Views.Changes.Agent

## 职能

变更详情左栏的 agent 对话面板：围绕当前 change 归属的会话做「新会话 / 历史切换 + 发消息 + 停止」。它是 `Desktop.Components.Agent` 会话骨架的消费者——面板只供状态与判据，渲染经 `SessionPanel` 与注入的 composer 插槽。

## 环境背景

- 会话状态经共享 `hooks/use-agent-session`（以 `sessionId` 直查重放）；会话归属 `source_ref` = change id，执行根取详情视图下传的 `cwd`（`detail.execRoot ?? detail.worktree`；归档回落 root）。
- 历史清单用专用薄命令分页（页宽 20，「加载更多」按页累加），清单只作探测——选中后仍以 `sessionId` 直查。
- 不归它管：会话事件流与会话状态机归后端与共享 hook；消息渲染归 `Components.Agent` 一族。

## 部件地图

| 位置 | 内容 |
|---|---|
| `change-chat-panel.tsx` | 面板主体：骨架消费者，接 `SessionPanel` 与 composer 插槽 |
| `change-chat-composer.tsx` | 输入区（`AgentInput` 的业务壳）：发送、停止、禁用理由呈现 |
| `hooks/use-change-chat.ts` | 状态与判据单源：`sessionId` 本地态、历史清单探测、禁发 / 只读矩阵 |

## 模块内共识

- **判据单源**：禁发 / 只读矩阵与状态行文案只在 `useChangeChat` 一处推导，面板与 composer 都消费它。
- **空态即草案态**：无会话（`sessionId` 为 null）是「发送首条消息即开启新会话」，不是禁发理由。
- **hook 不拼来源词**：`source_ref` / `cwd` 的字符串由调用方给，hook 不按来源反查会话、不直调通用清单命令。

## 特殊场景

- **归档 change（只读）** → 全禁发（历史仍可浏览）；**在飞 change flow run** → 禁发并呈禁用理由。
- **change id 变化** → 面板状态重置（新 change 不沿用上一会话选择）。
- **无身份源（`changeId` 为 null）** → 零 invoke，只呈空面板。
