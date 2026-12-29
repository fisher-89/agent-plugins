# Desktop.Shell

## 职能

前端页壳：应用引导（`main.tsx`）、根组件 `App`（`app.tsx`）、HashRouter 路由表（`routes.tsx`）、侧栏（`components/app-sidebar.tsx`）与顶栏收件箱（`components/notification-bell.tsx`）。它决定「哪些页面经路由可达、侧栏怎么分组导航、顶栏有哪些全局入口」，自身不承载页面业务。

## 环境背景

- **引导链**：`main.tsx` 把 `App` 挂到 `#root`（并引全局样式）；`App` 持工作区清单与更新状态，装载 `HashRouter` + 侧栏 + 路由表。
- **路由表**：`/` 与未知路径 replace 重定向 `/changes`；顶层路由覆盖变更、信息、配置、架构、agent 管理、agent 调试、探索、数据库、系统设置（`/settings`，user 维度全局配置，不依赖当前根）；change 选中与 explore 选中均由 URL 承载。
- **侧栏分组**：「页面」组 = 基础信息 / 变更 / 探索 / 架构 / 配置（NavLink 路由入口，active 由当前 URL 派生）；「系统工具」组 = Agent 调试 / Agent 管理 / 数据库 / 系统设置（同组 NavLink 路由入口，`nav-settings` 由 `/settings` 激活）。
- **不归它管**：各页面内部业务归各视图元素；通知词表与收件箱投影归后端与 `lib`；侧栏组件本身只用原语层。

## 模块内共识

- **欢迎态隔离**：`root === null` 时 `App` 不挂 Router / 侧栏 / 顶栏，直接渲染 `WelcomeView`（因此壳态下的顶栏与侧栏组件恒有 `root`）。
- **顶栏全局件**：版本与更新指示（prod 才可检查更新；dev 不渲染检查入口）、工作区切换、收件箱铃铛、`Toaster`。
- **收件箱零新增导航**：只在顶栏抽屉里，不新增路由或侧栏项；跨工作区条目点击**先**切根**再** `navigate('/changes/{source_ref}')`（切根会重置当前视图，顺序不可颠倒）；`source_ref` 缺位或不可达的行点击惰性；灰态（已读）是会话本地态，不持久化。
- **回跳**：路由表挂载各视图入口（`views/<域>` 的目录入口），不直引视图内部文件。

## 特殊场景

- **启动恢复**：workspace 清单非空时启动即恢复第一名并进壳态，不停留欢迎屏。
- **更新下载 / 安装**：更新指示按状态机呈现（检查中 → 更新到 vX → 下载进度 → 正在安装 / 失败重试）；Windows 上 NSIS 安装器接管重启后无回调。
