# Desktop.Views.Agents

## 职能

`/agents` Agent 管理页：单页上下两段——上段 **Providers**（连接档案 CRUD：baseUrl、协议、API Key 等），下段 **Agents**（引擎实例 CRUD + 当前工作区默认标记切换）。定义面落全局库（user 维度），默认选择落当前 workspace 库。

## 环境背景

- 数据面来自 store 的 agent 实例 / 供应商记录与模型目录（`list_model_catalog`）；壳态 `root` 由壳层传入，标签随工作区切换。
- 取数收在三个取数 hook：清单挂载 invoke 一次 + 动作轨道刷新、模型目录挂载一次，均无轮询。
- 不归它管：会话发起与调试归 `AgentDebug`；单实例的会话历史归运行史。

## 部件地图

| 位置 | 内容 |
|---|---|
| `agents-view.tsx` | 视图根：三段取数收口 + 上下两段布局 |
| `components/provider-panel.tsx` | 供应商连接档案的清单与表单 |
| `components/agent-panel.tsx` | 引擎实例清单与表单（引擎、模型、档位等） |
| `components/masked-api-key.tsx` | API Key 打码呈现 |
| `hooks/use-agent-providers.ts` | 供应商清单与动作刷新 |
| `hooks/use-agent-instances.ts` | 实例清单与工作区默认标记 |
| `hooks/use-model-catalog.ts` | 模型目录（挂载一次） |

## 模块内共识

- **目录取数收口在视图根、以 `catalog` 下传面板**：面板保持无取数职责（模型下拉选项由根来）。
- **默认选择不是定义面**：实例的「当前工作区默认」经工作区默认标记动作切换，不走保存表单。
- **API Key 打码**：已存密钥只以掩码呈现，编辑时留空表示不改。

## 特殊场景

- **无可用模型目录** → 模型下拉退化为空清单（不报错）；保存前由表单校验拒不完整输入。
- **删除默认实例** → 默认标记随记录消失，壳层回落到无默认（由调用方提示）。
