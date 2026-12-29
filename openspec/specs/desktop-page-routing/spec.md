# desktop-page-routing Specification

## Purpose

定义 desktop 前端壳态的页面路由契约：react-router（HashRouter）路由表、change 选中态 URL 化、Sidebar 页面导航 NavLink 化、欢迎态路由隔离，以及路由化对既有集成语义（取数模型、workspace 命令、选中重置）的保留与管线合规。

## Requirements

### Requirement: 路由表与 Router 选型

desktop 前端壳态页面导航 SHALL 以 react-router（v7 declarative 模式，`react-router` 单包）+ HashRouter 承载。路由表 SHALL 为：

- `/` → 重定向 `/changes`（replace 语义由 design 定夺）
- `/changes` → 变更清单页
- `/changes/:id` → 变更详情页（`id` 为 change id 路由参数——身份锚，见 desktop-change-state-store「change 身份锚与 name 属性分离」）
- `/info` → 工作区基础信息页（当前根的代码统计，desktop-workspace-code-stats）
- `/config` → 工作区配置页（当前根的 config.json 解析与呈现，写回语义归 desktop-workspace-config）
- `/agent` → Agent 调试页
- `/explores` → 探索清单页
- `/explores/:name` → 探索详情页（`name` 为路由参数）
- `/db` → 数据库检查页（desktop-db-inspector，现状补记）
- `/agents` → Agent 管理页（desktop-agent-management；provider / agent 定义为全局，默认选择按当前 workspace root 读写）
- `/architecture` → 架构页（当前工作根的模型图与模块文档关联，desktop-archi-canvas「单一画布组件与两处挂载点」；根不来自 URL 参数）
- `/settings` → 系统设置页（user 维度全局配置：通知渠道 · WPS 协作，见 desktop-notification-hub「系统设置页（通知渠道 · WPS 协作）」；根不来自 URL 参数）
- 其余未知路径 → 重定向 `/changes` 兜底

Router 类型 SHALL 为 HashRouter：Tauri 生产构建经自定义协议以静态资源服务，BrowserRouter 的深链 / 刷新 SHALL NOT 采用（无协议层 fallback 配置）。MUST NOT 引入第二路由库。路由表声明 SHALL 独立成组件，MUST NOT 突破 `max-lines-per-function: 50` 管线约束。

#### Scenario: 未知路径回退清单

- **WHEN** 应用处于壳态且 URL 命中路由表之外的路径
- **THEN** 视图落在变更清单页，不渲染空白或崩溃

#### Scenario: 根路径直达清单

- **WHEN** 壳态启动且 URL 为 `/`
- **THEN** 视图落在 `/changes` 变更清单页

#### Scenario: 详情按路由参数渲染

- **WHEN** URL 为 `/changes/<id>` 且该 id 在 db 有记录
- **THEN** 渲染 ChangeDetailView，`get_change_detail` 以 URL 中的 `id` 参数发起 invoke（归档 change 照常全状态面，见 desktop-change-queries）

#### Scenario: 探索详情按路由参数渲染

- **WHEN** URL 为 `/explores/<name>` 且该 explore 记录存在
- **THEN** 渲染探索详情双栏视图，读取与会话还原以 URL 中的 `name` 参数发起

#### Scenario: 基础信息页按当前根渲染

- **WHEN** URL 为 `/info` 且壳态存在当前工作区根
- **THEN** 渲染基础信息页，`code_stats` 以当前根与默认深度发起解析；根不来自 URL 参数（workspace 根为 sidebar 本地态，路由不新增根段）

#### Scenario: 配置页按当前根渲染

- **WHEN** URL 为 `/config` 且壳态存在当前工作区根
- **THEN** 渲染配置页，`workspace_config` 以当前根发起解析；根不来自 URL 参数（路由不新增根段），呈现与写回语义随 desktop-workspace-config 承载

#### Scenario: 管理页定义全局、默认按当前根

- **WHEN** URL 为 `/agents`
- **THEN** 渲染 Agent 管理页（Providers / Agents 两栏）：清单与 CRUD 取数为全局语义（不携带 root）；默认徽标与设默认按当前工作区 root 读写（`get_default_agent_instance(root)` / `set_default_agent_instance(root, id)`，挂载时恰一次读取，无轮询）

#### Scenario: 架构页按当前根渲染

- **WHEN** URL 为 `/architecture` 且壳态存在当前工作区根
- **THEN** 渲染架构页，画布数据与元素详情均以当前根发起取数；根不来自 URL 参数（路由不新增根段），只读与增量两种能力差异由挂载点决定（见 desktop-archi-canvas）

#### Scenario: 设置页按全局配置渲染

- **WHEN** URL 为 `/settings`（壳态）
- **THEN** 渲染系统设置页（通知渠道 · WPS 协作区），渠道配置取数与授权均不携带 workspace root；欢迎态不可达（路由仅在壳态挂载）

### Requirement: change 选中态 URL 化

壳态下 change 选中状态 SHALL 由路由参数承载，MUST NOT 保留独立的 `selectedChange` 本地 state 与路由双轨并存：

- 清单行点击 SHALL 导航至 `/changes/<id>`（行数据携 id——归档条目同样；name 仅作展示）
- 清单行的删除入口 SHALL NOT 触发导航：点击后停留在 `/changes` 并开二次确认弹窗（见 desktop-change-delete）
- 详情页数据参数 SHALL 来自路由参数（`useParams` 或等价 API），`useChangeDetail(root, id)` hook 本体契约不变
- 详情返回 SHALL 显式导航至 `/changes`，MUST NOT 使用 `navigate(-1)` 类历史栈回退（落点不确定）
- workspace 切换或移除当前根 SHALL 导航至 `/changes`（URL 无 `:id` 段），与现行「切换清空 change 选中」语义一致

#### Scenario: 清单行点击进入详情路由

- **WHEN** 用户点击清单中某 change 行（active 或归档组，行携该 change 的 id）
- **THEN** URL 变为 `/changes/<id>`，详情视图渲染且 `get_change_detail` 恰以 `{ root, id }` 参数发起一次

#### Scenario: 归档行经 id 进详情全状态面

- **WHEN** 用户点击归档组中某 change 行（列表 name 为该 change 裸名，磁盘目录带日期前缀）
- **THEN** URL 为 `/changes/<该 change 的 id>`，详情呈现完整状态面（status=archived、pipeline 与 runs 在案），MUST NOT 出现「文档形态」空面

#### Scenario: 返回落清单

- **WHEN** 用户在详情页触发返回操作
- **THEN** URL 变为 `/changes`，清单视图呈现，无 `:id` 段残留

#### Scenario: workspace 切换清选中

- **WHEN** 用户在 `/changes/<id>` 详情页点击 sidebar 另一 workspace 清单项
- **THEN** URL 落在 `/changes`（无 `:id` 段），清单以新根重取，旧 change 详情不呈现

### Requirement: Sidebar 页面导航 NavLink 化

`AppSidebar` 页面导航组 SHALL 以 `NavLink`（或等价路由感知组件）承载，active 态 SHALL 由当前 URL 派生，MUST NOT 经独立 `page` state 或 `onPageChange` 回调同步。「页面」组 SHALL 为 [基础信息] [变更] [探索] [架构] [配置] 五项（五项同属 workspace 域内容页；`/explores` 与 `/explores/:name` 均使探索项 active，`/info` 使基础信息项 active，`/architecture` 使架构项 active，`/config` 使配置项 active；组内排序由 design 定夺）。「系统工具」组 SHALL 为 [Agent 调试] [Agent 管理] [数据库] [系统设置] 四项（[Agent 管理] 项 `data-testid="nav-agents"`，`/agents` 使其 active；[系统设置] 项 `data-testid="nav-settings"`，`/settings` 使其 active；组内排序由 design 定夺）。`TopPage` 类型导出 SHALL 保持删除状态。测试挂钩 `data-testid="nav-changes"` / `data-testid="nav-agent"` SHALL 保持不变，`data-testid="nav-explores"` 随探索页变更新增，`data-testid="nav-info"` 随基础信息页变更新增，`data-testid="nav-config"` 随配置页变更新增，`data-testid="nav-agents"` 随管理页变更新增，`data-testid="nav-architecture"` 随架构页变更新增，`data-testid="nav-settings"` 随系统设置页变更新增。

#### Scenario: active 态由 URL 派生

- **WHEN** URL 为 `/agent`
- **THEN** `nav-agent` 呈现 active 态，`nav-changes` 非 active；反向同理
- **AND** 代码中无 `TopPage` / `onPageChange` 残留（knip 通过）

#### Scenario: 探索入口 active 态

- **WHEN** URL 分别为 `/explores` 与 `/explores/<name>`
- **THEN** `nav-explores` 均呈现 active 态，`nav-changes` 非 active

#### Scenario: 基础信息入口 active 态

- **WHEN** URL 为 `/info`
- **THEN** `nav-info` 呈现 active 态，`nav-changes` / `nav-explores` / `nav-config` 非 active

#### Scenario: 配置入口 active 态

- **WHEN** URL 为 `/config`
- **THEN** `nav-config` 呈现 active 态，`nav-changes` / `nav-explores` / `nav-info` 非 active

#### Scenario: 管理入口 active 态

- **WHEN** URL 为 `/agents`
- **THEN** `nav-agents` 呈现 active 态，`nav-agent` / `nav-changes` / `nav-config` 非 active

#### Scenario: 导航 testid 稳定

- **WHEN** 检查 `AppSidebar` 渲染产物
- **THEN** `nav-changes` / `nav-agent` testid 存在且语义与路由化前一致，`nav-explores` / `nav-info` / `nav-config` 在「页面」组内可达，`nav-agents` 在「系统工具」组内可达

#### Scenario: 架构入口 active 态

- **WHEN** URL 为 `/architecture`
- **THEN** `nav-architecture` 呈现 active 态，`nav-changes` / `nav-info` / `nav-explores` / `nav-config` 非 active；「系统工具」组各项亦非 active

#### Scenario: 导航 testid 稳定（含架构项）

- **WHEN** 检查 `AppSidebar` 渲染产物
- **THEN** `nav-changes` / `nav-agent` testid 存在且语义与路由化前一致，`nav-explores` / `nav-info` / `nav-config` / `nav-architecture` 在「页面」组内可达，`nav-agents` / `nav-settings` 在「系统工具」组内可达

#### Scenario: 设置入口 active 态

- **WHEN** URL 为 `/settings`
- **THEN** `nav-settings` 呈现 active 态，`nav-agents` / `nav-changes` / `nav-config` 非 active

### Requirement: 欢迎态路由隔离

Router SHALL 仅在壳态（`root` 非 null）挂载：欢迎态（`root === null`）MUST NOT 渲染路由出口与壳 DOM（`SidebarProvider` / `AppSidebar`），`WelcomeView` 维持全屏。MUST NOT 引入 `/welcome` 路由将欢迎态纳入路由树。

#### Scenario: 欢迎态无路由出口

- **WHEN** `root === null`（清单为空或加载失败后无根）
- **THEN** 页面无路由出口 / `SidebarProvider` / `AppSidebar` DOM，`WelcomeView` 全屏呈现
- **AND** `nav-changes` / `nav-agent` 不在场

### Requirement: 既有集成语义保留

路由化 MUST NOT 改变既有可观察行为：

- `list_workspaces` 数据驻留 App 层，切页往返 MUST NOT 重发；change 清单改为清单页自取数（`useChangeList` 挂清单页、目录就近 `views/changes/hooks/`），落回 `/changes` 清单页重挂即重取 `list_changes`（挂载 / 显式刷新触发，无轮询）
- 导航点击本身 MUST NOT 触发 workspace 写命令（`add_workspace` / `remove_workspace` 等）；各页面挂载取数按自身语义（`/agents` 挂载时读一次当前工作区默认选择，见 desktop-agent-management）
- 进入详情 → 切 Agent 页 → 切回：选中随 URL 消失，显示清单，`get_change_detail` MUST NOT 以旧选中重发（现行 D10 语义）
- 刷新取数模型不变：取数收口 hooks、无定时轮询；文件 watch 为 desktop-file-watch 认可的唯一推送例外（失效信号通道，非数据通道），既有页面的取数语义不变
- `desktop-app-shell` 的错误呈现双轨、header 终态、折叠交互、workspace 选择契约不受影响

#### Scenario: 切页查询语义

- **WHEN** 用户在变更页与 Agent 页之间往返切换
- **THEN** `list_workspaces` 调用次数不增加（驻留 App 层）；每次落回 `/changes` 清单页重挂、`list_changes` 重取一次，清单数据照常呈现

#### Scenario: 导航零 workspace 命令

- **WHEN** 用户点击 `nav-agent` / `nav-changes` / `nav-explores`
- **THEN** `list_workspaces` / `add_workspace` / `remove_workspace` 调用次数均不变

#### Scenario: 选中重置语义保持

- **WHEN** 用户进入 change 详情后切至 Agent 页再切回变更页
- **THEN** 显示清单而非旧详情，`get_change_detail` 不以旧选中再次发起

### Requirement: 管线合规

路由化后 desktop 前端 SHALL 维持全管线通过：`vp check --fix`（fmt / lint，含 `max-lines-per-function: 50`）、knip（无 `TopPage` 等未用导出残留）、`vp test` 全绿。测试 SHALL 不以样式类名作为查询挂钩（沿用 data-testid 纪律）；路由测试的挂载方式（MemoryRouter 包裹 vs 驱动真实 HashRouter）由 design 定夺并记录理由。

#### Scenario: 全管线通过

- **WHEN** 运行 `pnpm -C packages/desktop run client:check` 与 `pnpm -C packages/desktop run test`
- **THEN** fmt / lint / knip / 测试全部通过，无路由化引入的豁免条目（vite.config.ts 与 knip.json 无新增 ignorePatterns）

#### Scenario: 无类名查询回潮

- **WHEN** 检索新增 / 改造的 `*.test.tsx`
- **THEN** 无 `querySelector` / `getElementsByClassName` 样式类名查询，挂钩均为 data-testid

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `react-router`（新依赖，`packages/desktop/package.json`） | 路由运行时 | v7 declarative 模式（`react-router` 单包）；HashRouter；无第二路由库 |
| `packages/desktop/src/routes.tsx` | 路由表 id 化 | `/`→`/changes` 重定向、`/changes`、`/changes/:id`（原 `:name`）、`/info`、`/config`、`/agent`、`/db`、`/agents`、`/architecture`、`/explores`、`/explores/:name`、`*` 兜底；表声明独立组件不破函数行数约束 |
| `packages/desktop/src/app.tsx` | 路由挂载 + 壳布局 | 挂载 `routes.tsx` 路由表；欢迎态 gate 在 Router 外；壳态 DOM 契约不变 |
| `packages/desktop/src/components/app-sidebar.tsx` | NavLink 页面导航组 | 「页面」组 [基础信息] [变更] [探索] [架构] [配置] 五项 + 「系统工具」组 [Agent 调试] [Agent 管理] [数据库]；active 由 URL 派生；`TopPage` / `onPageChange` 删除；testid `nav-changes` / `nav-agent` 保持，`nav-explores` / `nav-info` / `nav-config` / `nav-architecture` 在「页面」组内可达，`nav-agents` 在「系统工具」组内可达 |
| `packages/desktop/src/views/agents/`（新） | 管理页视图 | 路由 `/agents` 挂载；两栏 CRUD + 遮蔽展示（内容契约见 desktop-agent-management「Agent 管理页」） |
| `packages/desktop/src/views/changes/change-list-view.tsx` | 变更清单页（自取数，行键 / 导航 id 化） | `useChangeList(root)` 挂本页，重挂即重取；行 `key` 与 `navigate('/changes/<id>')` 均取 `summary.id`；行展示文案取裸名 name；归档组 / 月分组结构不变 |
| `packages/desktop/src/views/changes/change-detail-view.tsx` | 变更详情页（自取数 + 选中态 id 化） | `useParams<'id'>` 承载选中；`useChangeDetail(root, id)` 按路由参数取数；返回显式 `navigate('/changes')`；workspace 切换（根变更且带旧选中）过渡轮抑制取数并 replace 落 `/changes` |
| `packages/desktop/src/views/changes/hooks/`（use-change-list / use-change-detail） | 取数契约 | hook 本体不变（目录随页面就近）；显式刷新模型不变 |
| `packages/desktop/src/app.test.tsx` + 路由级测试 | 深链与选中断言 id 化 | 深链 `#/changes/<id>` → `get_change_detail` 携 `{ root, id }`；切页 / 切根重置语义不变；data-testid 挂钩；MemoryRouter vs HashRouter 挂载 design 定夺有据 |

### 模块增量：系统设置页路由与侧栏入口（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Desktop.Shell` | `packages/desktop/src/routes.tsx`、`packages/desktop/src/components/app-sidebar.tsx` | 路由表加 `/settings`（挂系统设置视图入口）；侧栏「系统工具」组四项（+ [系统设置]，`data-testid="nav-settings"`，`/settings` 使 active）；「页面」组与既有 testid 零改动 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/` | 新视图（module，`index.ts` 入口）：路由 `/settings` 挂载；内容契约见 desktop-notification-hub「系统设置页（通知渠道 · WPS 协作）」 |
