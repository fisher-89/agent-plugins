# Desktop.Views.Explores

## 职能

`/explores` 探索页的路由子树：清单页（`ExploreListView`）与详情页（`ExploreDetailView`）由布局（`ExploreLayout`）包一层并共享同一份清单状态。清单条目来自 store 的探索记录（按当前 workspace root 过滤），覆盖新建（导入已有文档 / 新话题）、改名、删除、标题与工作流类型回填、以及「启动变更」（promote）；详情页是双栏——对话区 + 实时预览。

## 环境背景

- 数据面：列表来自 store 清单命令（不实时扫目录）；详情正文来自磁盘文档（`useExploreDoc`），会话归属与对话走 `useExploreSession`；promote 进度经通道事件送达。
- 目录约定：磁盘笔记由 agent 会话经专用工具定名落盘，记录与文件同名绑定；未落盘期间预览呈空态。
- 不归它管：清单持久化与级联删除归后端 store；会话基础设施归共享 `use-agent-session`；变更创建流程归 `Backend.Core.Orchestration`。

## 部件地图

| 位置 | 内容 |
|---|---|
| `explore-layout.tsx` | `/explores` 父路由：持清单状态并下传路由上下文（切页不重取） |
| `explore-list-view.tsx` | 清单页：条目（title 而非 name）、新建双入口（导入 / 新话题）、删除、promote |
| `explore-detail-view.tsx` | 详情页：按路由参数 name 取记录与文档，双栏装配 |
| `explore-detail-pane.tsx` | 详情主体：对话区 + 实时预览 |
| `components/explore-create-dialog.tsx` | 新话题对话框（需求自然语言输入） |
| `components/explore-composer.tsx` | 对话输入区 |
| `components/explore-preview.tsx` | 文档实时预览 |
| `components/explore-open-file.tsx` | 打开磁盘文件入口 |
| `hooks/use-explore-list.ts` | 清单取数与全部写动作（create / rename / remove / updateTitle / updateWorkflowType / promote） |
| `hooks/use-explore-doc.ts` | 文档正文取数 |
| `hooks/use-explore-session.ts` | 探索会话状态与发送 |

## 模块内共识

- **清单单源在布局**：清单页与详情页共享同一份清单状态（路由上下文），两页切换不重取、不闪缺失态。
- **新建两入口**：导入入口列出 explores 目录里未绑定且 stem 为 kebab-case 的 `*.md`；新话题输入需求自然语言建档（后端同事务生成占位名与临时标题），成功后关窗并携需求自动进入详情发送。
- **删除不动磁盘文件**：删记录即删该记录名下会话与事件（store 级联），笔记文件是唯一保留物。
- **kebab 校验只在导入路径**：新话题不做 kebab 本地校验（空白输入提交时行内拒绝，零 invoke）。

## 特殊场景

- **工作区切换** → 详情路由上的旧 name 不沿用：重置回清单页，避免「新根 + 旧名」中间态发出错误查询。
- **绕过专用工具新建的文件** → 不自动进入清单（绑定是显式动作）。
- **promote 失败** → 错误行内呈现；`create` 类告警经 warning toast 呈现。
