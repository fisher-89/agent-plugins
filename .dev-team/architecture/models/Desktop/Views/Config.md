# Desktop.Views.Config

## 职能

`/config` 工作区配置页：把当前 workspace 的配置报告（合法字段 + 违例诊断）摊开成左右两栏——左栏分段呈现基本项、测试 suite、写保护与诊断，右栏是配置对话面板（agent 就此配置提问 / 起草改动）。**写回只走提案**：页头只有刷新钮，配置写回的唯一入口在左栏提案卡上。

## 环境背景

- 数据面：单命令取「配置报告」（永远合法的完整配置 + 逐条诊断，正文/违例/吃默认同一次组装）；取数收在 `useWorkspaceConfig`——进入页面 / 点刷新各发起一次，无轮询、无 watch、无缓存，切根过渡轮不呈现旧根报告。
- 右栏对话面 `config-chat-panel` 与 `use-config-chat` 管配置会话归属与判据；段件只做呈现。
- 不归它管：配置的读取 / 校验 / 默认值归后端 `Backend.Core.Config`；写盘保护规则归后端；对话模型归会话基础设施。

## 部件地图

| 位置 | 内容 |
|---|---|
| `config-view.tsx` | 视图根：状态面（加载 / 空态 / 错误）+ 左右两栏 |
| `components/basic-config-section.tsx` | 基本项（schema / context / rules / 静态分析 / 项目锚点等） |
| `components/tests-section.tsx` | 测试 suite 段 |
| `components/write-protection-section.tsx` | 写入保护段 |
| `components/diagnostics-section.tsx` | 逐条诊断（违例与吃默认） |
| `components/extra-fields-section.tsx` | 未知字段 passthrough |
| `components/config-chat-panel.tsx` | 右栏配置对话面板 |
| `hooks/use-workspace-config.ts` | 配置报告取数（显式刷新模型） |

## 模块内共识

- **报告即真相**：呈现的字段值与诊断都来自同一份报告，前端不重算默认值、不二次套模板。
- **错误走 inline 持久面**：命令 reject 与文件级 fatal 诊断（读失败 / JSON 非法）并列呈 inline 错误条，不以 toast 顶替。
- **文件缺失不是错误**：诊断里的「文件缺失」走空态文案，说明其后按默认值行为。

## 特殊场景

- **违例字段** → 该字段吃默认并在诊断段列出原值；页面不阻断其余字段呈现。
- **工作区切换** → 过渡轮旧根报告不呈现（根切换后重取）。
