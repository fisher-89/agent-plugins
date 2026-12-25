# Desktop.Views.Changes.Flow

## 职能

变更详情「流程」页签：把运行执行史画成 react-flow 流程图（单分类 runtime step 节点、相位列布局），并提供运行控制（start / stop / confirm / answer）与节点详情抽屉（产物、stdout、会话转录）。转换层是纯函数，渲染是薄层。

## 环境背景

- 数据面：`runs[].nodes` 库读史 ∪ 在飞 run 活面（详情读面已并好），经 `run-state.ts` 归一为统一节点 / 边集；节点按后端稳定身份键 `(phase, attempt, step, instanceNo)` 直渲染。
- 布局：相位列为手工坐标（列序以 `detail.pipeline` 出线序为准）；边按时间序推导。
- 抽屉单一交互入口：节点点击 → `DetailDrawer`（复用 `StandardDrawer`），内挂产物渲染器（`Renderers` 入口）与转录 / stdout 面板。
- 不归它管：状态机与调度归后端 `Backend.Core.Orchestration`；产物按 kind 路由归 `Renderers`；详情取数归 `Views.Changes` 的 hook。

## 部件地图

| 位置 | 内容 |
|---|---|
| `graph.ts` / `layout.ts` / `run-state.ts` / `metrics.ts` / `attachments.ts` | 纯函数转换层：建图、列布局、节点 / 边归一、指标、过程素材挂载 |
| `change-flow-graph.tsx` | react-flow 画布薄层（节点 / 边组件注册） |
| `run-control-panel.tsx` | 运行控制面（发起 / 停止 / 确认 / 应答） |
| `detail-drawer.tsx` | 节点详情抽屉（产物 / stdout / 会话转录 / ask 应答） |
| `stdout-panel.tsx` / `session-transcript-panel.tsx` | 执行输出与会话转录的呈现 |
| `phase-column-node.tsx` / `run-step-node.tsx` / `labeled-edge.tsx` | 节点与边的渲染件 |
| `types.ts` | 流程词汇类型（节点、图、素材、抽屉选择） |

## 模块内共识

- **节点模型单一**：只有 runtime step 节点（running 脉冲 / failed 红 / stopped 灰 / passed 常态）；`interrupted[]` 留档不上图（读面不解析该字段，磁盘数据原样保留）。
- **纯函数先于渲染**：图 / 布局 / 归一 / 指标都在无副作用模块里，画布组件只做映射与事件接线。
- **时间序边**：以节点时间坐标推导依赖边，不依赖 eval 排列，不依赖前端相位常量。
- **抽屉身份源 = URL id**：会话转录反查的 `sourceRef` 按 `<id>/<phase>/<role>/<attempt>` 组装。

## 特殊场景

- **运行中**：running 节点脉冲；控制面呈停止入口；页面顶部提示在跑门禁步。
- **归档 change**：只读呈现（禁运行控制），抽屉仍可看产物与转录。
- **无运行史（新 change）** → 空图配发起入口，不报错。
