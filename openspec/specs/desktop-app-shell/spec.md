# desktop-app-shell Specification

## Purpose

定义 dev-team Tauri 壳层的组织契约：command 按 changes / exec / db 等命令组组织（queries 轨道已由 move-queries-command-to-change 消解、三读命令并入 changes 组；exec 轨道已由 agent 执行命令开通；db 轨道已由 数据库命令开通），命令的执行线程由命令形态决定（批量子系统 IO 走阻塞池，不走 IPC 线程），workspace 经文件夹选择器选定，React 前端以显式刷新取数模型收口在 hooks 内。

## Requirements

### Requirement: Tauri command 轨道组织

dev-team SHALL 按 changes / exec / db / notifications / updater 五轨组织 Tauri command（queries 轨道已由 move-queries-command-to-change 消解：三命令全部为 change 域读面，并入 change 域命令组，见下；workspace 注册命令另成一组，见「workspace 注册命令轨道」）：

- `commands/changes/`：change 域命令组（读 + 记录面同组，沿 explores 组先例）——`list_changes`（change 列表）、`get_change_detail`（change 详情）、`read_artifact`（按信封读取单个产物）三读命令与 `create_change`（新建 change，见 desktop-change-create）共组；`commands/queries/` 轨道 MUST NOT 残留（目录、模块声明或 `all_commands!` 登记路径任一存在即违例）；组内 blank root 双口径并存且 MUST NOT 互换——读命令走空结果语义（空清单 / `None`）、写命令走显式 `Err`（写无空结果语义）
- `commands/exec/`：执行轨道。空轨道状态由 desktop-agent-execution 结束，首批命令为 `agent_start`（agent 执行）与 `agent_runs` / `agent_run_events`（run 重放查询）。轨道纪律升级为：MUST NOT 出现空壳 Executor 类 trait（agent 执行的抽象由 `core/agent` 的 `AgentRunner` 承担）；后续 workspace 写文件等执行命令落此轨道时按各自 proposal 定形
- `commands/db/`：db 查看轨道（native-db-store-upgrade 开通），承载只读 db 检查命令 `db_models`（模型清单与计数）与 `db_records`（按模型分页扫描），经 `State<Store>` 调用 store 的记录信封 API（见 desktop-workspace-store「记录信封 API」）。轨道纪律：只读，MUST NOT 出现任何写命令；命令命名 design 可调
- `commands/notifications/`：通知轨道（desktop-notification-hub 开通），承载通知命令面 `notification_subscribe`（订阅，形参 `Channel<Notification>`）/ `notification_list` / `notification_mark_read` / `notification_mark_all_read` / `notification_record`（前端反馈轨落库），以及外部 IM 渠道命令面 `notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`（设备码授权，形参含 `Channel<DeviceAuthEvent>`，见 desktop-notification-hub「通知渠道配置与命令面」）。轨道纪律：**读写同组**——通知是旁路业务面，写命令 MUST NOT 并入只读的 db 查看轨道；各命令的语义、返回形态与过滤口径归 desktop-notification-hub 持有，本条只登记轨道存在与归属
- `commands/updater/`：更新轨道，承载 `update_check` / `update_download`（形参 `Channel<UpdateDownloadEvent>`，线面 `started` / `progress` / `finished`）/ `update_install`；三命令共享 `UpdateSession` 托管态（check 产出的 `Update`、下载后的安装包、互斥闸）。check 构建 updater 时 SHALL 以 `UpdaterBuilder::on_before_exit` 注入关库钩子（关库语义归 desktop-workspace-store）。前端 MUST NOT 使用 `@tauri-apps/plugin-updater` 的 JS check / downloadAndInstall；Windows 插件 `install_inner` 的 `std::process::exit` 因此发生在库已干净关闭之后

每个查询 command SHALL 是无状态薄包装：参数 → core 函数或 store 操作 → DTO 返回，MUST NOT 在 command 层持有或缓存 workspace 状态；所有 workspace 状态访问 SHALL 只经 workflow / foundation 的 core 函数。DTO SHALL 区分 Query Result 与 Command Result 形态。

#### Scenario: 查询命令薄包装

- **WHEN** 前端 invoke `list_changes` / `get_change_detail` / `read_artifact`
- **THEN** command 仅做参数转换并调用 core 查询函数，返回 DTO，自身无状态

#### Scenario: queries 轨道消解不留空壳

- **WHEN** 检查 `src/commands/` 目录树与 `all_commands!` 清单
- **THEN** 无 `queries` 模块（目录与 `pub mod` 声明均不存在）；`list_changes` / `get_change_detail` / `read_artifact` 三命令实现于 `commands/changes/mod.rs`，经 `$crate::commands::changes::*` 路径登记
- **AND** 三命令函数名、签名与返回类型与搬迁前一致（IPC 面零变化，重导出 bindings 零 diff）

#### Scenario: 组内 blank root 双口径不互换

- **WHEN** 分别以空白 root invoke 读命令（`list_changes` / `get_change_detail` / `read_artifact`）与写命令（`create_change`）
- **THEN** 读命令返回空结果语义（空清单 / `None`，不报错）；`create_change` 返回显式 `Err`，不进入写面链路

#### Scenario: 通知轨道读写同组且不并入 db 轨

- **WHEN** 检查 `src/commands/` 目录树、`all_commands!` 清单与 `commands/db/` 的命令集
- **THEN** 九条通知命令（subscribe / list / mark_read / mark_all_read / record / channel_get / channel_save / channel_test / channel_authorize）均实现并登记于 `commands/notifications/`，`all_commands!` 尾部按登记序含这九条（既有五条零位移、新增四条按序追加）；`commands/db/` 内仍只有 `db_models` / `db_records` 两读命令、零写命令

#### Scenario: exec 轨道承载 agent 首批命令

- **WHEN** 检查 `commands/exec/`
- **THEN** `agent_start` / `agent_runs` / `agent_run_events` 三命令落地，无空壳 Executor trait
- **AND** workspace 写文件未在此轨道实现（仍待后续变更定形）

#### Scenario: db 轨道只读薄包装

- **WHEN** 前端 invoke `db_models` / `db_records`
- **THEN** 命令经 `State<Store>` 调用信封 API 返回 DTO，自身无状态且无任何写操作

#### Scenario: 状态访问收敛 core

- **WHEN** 审查 command 层代码
- **THEN** 无直接文件系统访问，workspace 状态一律经 core 函数获取

### Requirement: change 域命令面 id 寻址

desktop-app 全部 change 寻址命令 SHALL 以 change id 作定位参数（参数名 `id`，String）：change 域命令组（`get_change_detail` / `read_artifact` / `archive_change`）与 change flow / archive flow 两命令组（`change_flow_start` / `change_flow_stop` / `change_flow_answer` / `change_flow_confirm` / `change_flow_watch` / `archive_flow_preflight` / `archive_flow_start` / `archive_flow_stop` / `archive_flow_state` / `archive_flow_watch`）MUST NOT 再以 name 定位（name 为可变属性，见 desktop-change-state-store「change 身份锚与 name 属性分离」）。命令 SHALL 以 id 读取记录后供 core 与磁盘 / git 面消费（worktree 路径 / name 分辨率单点收口）；id 不可达（无记录）SHALL 走既有口径：读命令空结果语义、写命令显式 `Err`（组内 blank root 双口径不变）。`list_changes` 返回条目恒携 `id`；`create_change` 返回 `id`（见 desktop-change-create）。薄包装（三件事纪律）与无状态语义 MUST NOT 改变。

#### Scenario: change 域命令 id 寻址

- **WHEN** 前端以 id 分别 invoke `get_change_detail` / `read_artifact` / `archive_change`
- **THEN** 命令以 id 读取记录（worktree / name → 磁盘定位，归档改名与产物读取照常），行为与既有语义一致；name / 前缀目录名不再构成可达寻址

#### Scenario: 无建档 id 写命令显式拒绝

- **WHEN** 以不可达 id invoke `archive_change` 或两 flow 组的写侧命令（start / stop / answer / confirm）
- **THEN** 返回显式 `Err`（无 ChangeRecord / 未建档原因），零落账零磁盘变化

#### Scenario: bindings 再生成跟随

- **WHEN** 命令面与 DTO 演进后执行 bindings 重导出
- **THEN** 全部 change 寻址命令签名定位参数为 `id`，`ChangeSummary` / `ChangeDetail` / `CreateOutcome` 携 `id`；生成物随前置重导出更新（过期由提交前人工核对）

### Requirement: Sidebar 壳层布局

壳态（存在已打开 workspace）SHALL 以 shadcn Sidebar 块承载导航壳：`SidebarProvider` 包裹 `AppSidebar`（workspace 清单侧栏）与主内容区 `main`（2026-10-10 回溯修订：`SidebarInset` 包装撤编，main 直承 `flex min-h-0 flex-col` 高度链；路由内容包裹层为 shadcn `ScrollArea`——`mx-auto w-full flex-1` 居中撑满、内容在其视口内滚动）；main 区居中布局 SHALL 在主内容区内维持（从全宽 body 移入，形态不变）。

header SHALL 瘦身为终态：折叠钮 + 标题（Desktop Terminal）+ 版本/更新指示（`UpdateIndicator`：prod 无可用更新呈「检查更新」主动入口，发现更新呈「更新到 vX」，下载 / 安装失败呈「重试更新」（语义不变）；dev 构建不渲染检查 / 更新入口）+ **通知铃铛**（未读徽标与抽屉收件箱的呈现面归 desktop-notification-hub，本条只登记 header 有它）；workspace `select`、移除、刷新控件 MUST NOT 留在 header。

侧栏 SHALL 采用 `collapsible="icon"`：折叠态仅图标并经 Tooltip 补足信息；SHALL 支持内建 Ctrl/Cmd+B 折叠快捷键；折叠态持久化方式（localStorage vs 会话内 state）由 design 定夺。系统 PC-only：极小分辨率不适配，窗口最小尺寸 SHALL 由 `tauri.conf.json` 限定（minWidth 900 / minHeight 600）。sidebar 导航 SHALL 路由化：页面导航组与列表 ↔ 详情切换均由路由承载（路由表与选中态 URL 化契约见 desktop-page-routing 能力）。

侧栏 SHALL 以两个导航组组织顶层视图入口：「页面」组承载数据视图入口 [变更]；「系统工具」组承载系统级工具入口 [Agent 调试]（自页面组平移）与 [数据库]（desktop-db-inspector，`TopPage` 增 `db` 变体）（AppSidebar 首次出现非 workspace 入口语义）。点击经路由切换顶层视图（`/changes` ↔ `/agent`，NavLink 化契约见 desktop-page-routing 能力）；workspace 清单组语义不变。系统工具页不依赖 change 选中状态，切换页面 MUST NOT 触发 change 取数。

欢迎态（root 为 null）MUST NOT 挂载 `SidebarProvider` / `AppSidebar`：`WelcomeView` 维持全屏现状——系统工具组随壳整体不挂载，数据库页仅壳态可达。Toaster（sonner）SHALL 在 App 根挂载一次，欢迎态与壳态都覆盖。

#### Scenario: 壳态挂载与 header 终态

- **WHEN** workspace 清单非空、应用处于壳态
- **THEN** `SidebarProvider` / `AppSidebar` / 主内容区 `main`（`sidebar-wrapper` 直子级）渲染，路由内容经 `ScrollArea` 根容器（`data-slot="scroll-area"`）居中撑满承载
- **AND** header 仅含折叠钮、标题、版本/更新指示（含 prod「检查更新」动作）与通知铃铛，无 `combobox`、移除、刷新控件；铃铛随壳挂载（欢迎态不渲染，见「欢迎态隔离」）

#### Scenario: 导航组切换

- **WHEN** 用户点击「页面」组的「变更」或「系统工具」组的「Agent 调试」/「数据库」
- **THEN** 主内容区切至对应视图（变更页 ChangeListView / ChangeDetailView、AgentDebugView、DbInspectorView），依赖 router，workspace 清单组仍在
- **AND** 点回「变更」经 `/changes` 路由恢复 change 视图；选中不保留——选中随 URL 消失显示清单（desktop-page-routing 能力「选中重置语义保持」）

#### Scenario: 欢迎态隔离

- **WHEN** `root` 为 null（清单为空或加载失败后无根）
- **THEN** 页面无 `SidebarProvider` / `AppSidebar` DOM（含「页面」与「系统工具」两组），`WelcomeView` 全屏呈现，无 数据库入口可达
- **AND** Toaster 已挂载（欢迎态下添加失败同样可 toast）

#### Scenario: 折叠交互

- **WHEN** 用户点击折叠钮或按下 Ctrl/Cmd+B
- **THEN** 侧栏进入 icon-only 态，悬停清单项出 Tooltip

#### Scenario: 路由化导航

- **WHEN** 检查 desktop 依赖与视图代码
- **THEN** 以 react-router HashRouter 承载导航，列表 ↔ 详情为 `/changes` ↔ `/changes/:id` 路由，Agent 调试页为 `/agent`，数据库页为 `/db`
- **AND** 无 `TopPage` 本地 state / `onPageChange` 回调残留，无第二路由库

### Requirement: workspace 选择

App SHALL 提供 workspace 选择与恢复能力：

- 启动时 SHALL 调用 `list_workspaces`，存在记录时自动恢复默认序（canonical root 升序）第一名并直接进入列表视图；无任何记录时 SHALL 停留在欢迎屏。恢复为纯查询链，MUST NOT 触发任何 workspace 动作命令
- 当前根的取值规则：启动恢复为默认序第一名；sidebar 点击为本地 state 切换（无后端命令）；当前根仍在清单则保持，被移除时顺延剩余清单第一名，清单为空（或被移除一空）时停留在欢迎屏；欢迎屏 SHALL 呈现空态与“添加新文件夹”入口；文件夹选择器 SHALL 仍是添加入口，选定后经 `add_workspace` 入库，成功即以返回记录的 canonical root 为当前根打开（新记录在默认序中未必居首）；壳态下 sidebar「工作区」组标签右侧的 `SidebarGroupAction` 内联图标 SHALL 提供同一文件夹选择器添加流
- 壳态下 sidebar SHALL 为唯一 workspace 清单与切换入口（顶部 `select` 下拉 MUST 移除）：清单项 SHALL 按默认序（canonical root 升序）呈现全部清单，清单顺序与使用时间无关、MUST NOT 因点击切换或打开而重排；点击清单项即本地切换；清单项 name 仅取目录名最后一段，SHALL 以副文本（`SidebarMenuButton` sub）区分同名项（具体内容 design 定，同名场景测试以 testid 承载、不依赖 accessible name），悬停 SHALL 以 Tooltip 展示完整 root；切换 SHALL 清空当前 change 选中并以新根重新取数
- 移除 SHALL 经清单项右键上下文菜单（shadcn `ContextMenu`）调用 `remove_workspace`，仅从清单移除、MUST NOT 删除盘上目录，MUST NOT 引入确认弹窗；移除的是当前根时 SHALL 切换到剩余清单第一名，清单为空时 SHALL 回到欢迎屏；移除非当前项时当前根与视图 SHALL 保持不变

选定 workspace 根后，列表与详情取数均以该根为基准。

#### Scenario: 启动自动恢复

- **WHEN** 应用启动且库中已有 workspace 记录
- **THEN** App 恢复默认序（canonical root 升序）第一名为当前根并进入列表视图，无需用户操作，且无任何 workspace 动作命令发起

#### Scenario: 无记录停留欢迎屏

- **WHEN** 应用启动且 `list_workspaces` 返回空清单
- **THEN** App 停留在欢迎屏，呈现“添加新文件夹”入口

#### Scenario: 欢迎屏添加

- **WHEN** 用户经文件夹选择器添加新目录
- **THEN** App 经 `add_workspace` 入库，成功即以返回记录的 canonical root 为根调用 `list_changes` 进入列表视图（新记录默认序未必居首）

#### Scenario: Sidebar 组动作添加

- **WHEN** 用户点击「工作区」组标签右侧的 `SidebarGroupAction` 内联图标并经文件夹选择器选定目录
- **THEN** 经 `add_workspace` 入库，成功即以返回记录的 canonical root 为根打开列表视图

#### Scenario: Sidebar 列表项切换

- **WHEN** 用户点击 sidebar 中另一 workspace 清单项
- **THEN** 当前根本地切换（无 workspace 动作命令），当前 change 选中被清空，列表以新根重取；清单保持默认序不重排；悬停清单项可见 Tooltip 完整 root，同名项以副文本区分（testid 承载）

#### Scenario: 右键菜单移除当前根

- **WHEN** 用户右键当前打开的 workspace 清单项并点击菜单中的移除
- **THEN** 该项从库中删除，视图切换到剩余清单第一名并以其为根重取列表；无剩余项时回到欢迎屏

#### Scenario: 右键菜单移除非当前项

- **WHEN** 用户右键非当前根的清单项并移除
- **THEN** 该项从清单消失，当前根与当前视图保持不变

### Requirement: React 前端刷新取数模型

前端 SHALL 以 React + TS 实现，取数收在 hooks（`useChangeList` / `useChangeDetail` / `useWorkspaces`）内：由用户显式刷新动作触发 invoke；`useWorkspaces` 为唯一例外——启动时自动触发一次以支撑自动恢复，此后仍由用户动作触发。MUST NOT 实现文件 watch、后台轮询或事件订阅。例外（desktop-agent-execution）：agent 调试页的运行事件经 Tauri Channel 实时订阅——该订阅属执行流通道（`agent_start` 命令作用域流），不属于查询取数模型；agent 域查询取数（历史 run 列表 / 事件重放）仍由用户显式动作触发 invoke。例外（desktop-notification-hub）：壳层的通知收件箱经 Tauri Channel 订阅后端通知事件的实时增量（并取回初值未读计数）——该订阅同属执行流通道（与 agent 执行流同列，且与 change run 的变更通知通道分属不同驱动源），不是查询取数；其时序、初值、失败面与过滤口径归该能力持有，本条只登记例外存在；该例外 MUST NOT 被读作放开后台轮询，通知列表仍由抽屉打开时的显式 invoke 拉取。刷新 SHALL 覆盖两个层级：workspace 级（重取列表）与 change 级（重取当前详情）。未来替换为推送时 SHALL 仅改动 hooks 内部实现，视图层不感知取数方式。

视图 SHALL 至少呈现：change 列表（代际标注、按月分组）、phase 流水线（attempt / verdict）、经 renderer 注册表渲染的产物区（含 markdown 文档与 tasks 进度）、workspace 清单（sidebar 侧栏）、Agent 调试页（事件时间线）。列表刷新入口 SHALL 位于清单页（`ChangeListView`）头部并保留 `disabled={loading}` 语义，MUST NOT 回迁 header。

#### Scenario: 刷新按钮触发重取

- **WHEN** 用户点击清单页头部的刷新按钮
- **THEN** hooks 重新 invoke 对应查询命令并更新视图，期间无自动轮询发生

#### Scenario: agent 实时流例外

- **WHEN** `agent_start` 运行中，调试页时间线逐事件更新
- **THEN** 事件经 Tauri Channel 推送到达；无文件 watch、无定时轮询
- **AND** 历史 run 列表与事件重放仍为用户显式触发的 invoke 查询

#### Scenario: 取数收口 hooks

- **WHEN** 审查视图组件代码
- **THEN** 组件不直接 invoke，取数统一经 hooks（change / workspace 域既有 hooks 与 agent 域新增 hooks）

#### Scenario: 无 watch 依赖

- **WHEN** 检查 desktop 依赖与前端代码
- **THEN** 无文件系统监听（notify 等）依赖、无定时器轮询逻辑

#### Scenario: 通知订阅是通道例外且非取数

- **WHEN** 壳态挂载时 `notification_subscribe` 建立 `Channel<Notification>` 并取回初值未读计数
- **THEN** 该订阅只承载后端通知事件的实时增量与初值，不是查询取数（历史列表仍由抽屉打开时的 `notification_list` 显式拉取）；订阅失败不阻断壳渲染；全仓仍无定时器轮询与文件系统监听依赖，`hooks/use-file-watch-signal.ts` 零 diff

### Requirement: workspace 注册命令轨道

dev-team SHALL 新增 `commands/workspaces` 命令轨道，承载 workspace 注册表（shell 记忆，非 change 域查询）三命令：`list_workspaces`（默认序清单：表主键 canonical root 升序）、`add_workspace`（canonicalize + upsert）、`remove_workspace`。命令 SHALL 经 Tauri `State<Store>` 访问 store（`main.rs` 启动时打开并 `.manage()`），自身 MUST NOT 直接操作 redb 或 db 文件。既有 `commands/changes/` 组读命令的无状态语义与 `commands/exec/` 轨道纪律 SHALL 保持不变。MUST NOT 存在「按打开时间刷新/排序」类命令（`touch_workspace` 已移除）。

本轨道 SHALL 确立后续可失败命令的错误约定模板：命令返回 `Result<T, String>`，`Err` 由 Tauri 转为前端 reject；MUST NOT 静默吞掉 db 打开或读写失败。db 打开失败 SHALL 使应用启动失败并报错，MUST NOT 静默降级为空清单。reject 抵达前端后的呈现 SHALL 按本能力「错误呈现双轨」requirement 分流：动作类命令（add / remove）失败走 toast，查询类命令失败保留 inline error 态持久呈现。

#### Scenario: 命令经 State 访问 store

- **WHEN** 审查 `commands/workspaces` 实现
- **THEN** 三命令均以 `State<Store>` 取得 store，命令体为参数转换 + store 调用 + DTO 返回，签名中无 redb 类型

#### Scenario: 错误以 reject 传达前端

- **WHEN** store 操作失败（如 db 文件损坏、磁盘写失败）
- **THEN** 命令返回 `Err(String)`，前端收到错误字符串并按双轨语义呈现（动作失败 toast / 查询失败 inline 持久），无静默成功

#### Scenario: db 打开失败快速失败

- **WHEN** 启动时 db 文件无法打开
- **THEN** 应用启动失败并给出错误信息，不进入空清单的静默降级

#### Scenario: 既有轨道不受影响

- **WHEN** 检查 `commands/changes` 与 `commands/exec`
- **THEN** 三个读命令语义不变（搬迁仅改落位，不改命令面），exec 轨道已由 agent 执行命令开通、无空壳 Executor trait

### Requirement: 错误呈现双轨

前端错误呈现 SHALL 按接口类别双轨分流：

- 动作类接口（`add_workspace` / `remove_workspace`）失败 SHALL 经 hook 统一以 toast（sonner）呈现，文案 SHALL 含错误信息，MUST NOT 再置入持久 error 态渲染 error-note
- 查询类接口（启动 `list_workspaces` / `list_changes` / `get_change_detail` / `read_artifact`）失败 SHALL 保留 error 态透传，视图 inline 持久渲染（不自动消失）；`WorkspaceState.error` 语义收窄为「清单加载失败」。实证理由：启动 `list_workspaces` 失败时 toast 一闪即逝，用户面对「最近的 workspace (0)」空态会误读为无 workspace，故查询失败必须常驻可见
- updater：下载 / 安装失败（含 start 内的重查失败）保留 error 态与「重试更新」按钮（恢复动作非纯呈现，不经 toast）；用户主动「检查更新」的失败与「已是最新版本」经 `notify` 门面（toast + 反馈落库）；启动静默检查失败零呈现
- 无错误时 MUST NOT 渲染 error-note，也 MUST NOT 出现 toast

hook 形态（hook 内直调 toast vs 保留返回值由视图 effect 触发）由 design 定夺，本 requirement 只约束可观察行为。

#### Scenario: 动作失败走 toast

- **WHEN** `remove_workspace` / `add_workspace` 任一 reject
- **THEN** toast 呈现含错误信息的文案，`queryAllByTestId('error-note')` 为 0，视图停留当前状态不跳转

#### Scenario: 查询失败 inline 持久

- **WHEN** `list_workspaces`（启动加载）或 `list_changes` / `get_change_detail` / `read_artifact` reject
- **THEN** 对应视图 error-note 持久渲染且不自动消失，无 toast 顶替

#### Scenario: 无错误零呈现

- **WHEN** 全部命令成功返回
- **THEN** `queryAllByTestId('error-note')` 为 0 且无 toast 节点存在

### Requirement: command body 纪律与 app 层微形态

dev-team SHALL NOT 抽独立 app 层 crate：command 即应用服务，维持既有命令组（changes / workspaces）加 exec 轨道（已由 agent 执行命令开通）的组织不变。作为补偿纪律，任何 Tauri command body SHALL 只允许三件事：

1. **参数转换**（IPC 入参 → 领域/store 入参）；
2. **调用**（core 函数或 store 操作）；
3. **错误映射**（领域/Store 错误 → `Err(String)`）。

command 层 MUST NOT 实现领域解释（属领域解释的编排 SHALL 下推 core）或跨边界协调（属跨边界协调的编排 SHALL 触发 app crate 决策，见下一 requirement），MUST NOT 以"先塞进命令里"的方式消化编排增长。

`commands/workspaces` 的 `*_inner(&Store)` 纯函数模式 SHALL 视为 app 层微形态（IPC 适配与纯逻辑的函数级分层）予以保留：将来抽 app crate 时 SHALL 将 inner 函数平移复用（函数边界升 crate 边界），MUST NOT 重写。

`commands/exec` 的 `run_agent()` 编排函数 SHALL 与 `*_inner` 同列 app 层微形态（`*_inner` 先例的进化）：`agent_start` 的 tee 协调（组装 runner → 事件流双 sink：Tauri Channel + store 落库 → run 状态收敛）收在编排函数内，命令体仍只做三件事。将来抽 app crate 时编排函数与 inner 函数 SHALL 一并平移复用，MUST NOT 重写。

#### Scenario: 新命令符合三件事

- **WHEN** 新增任一 Tauri command
- **THEN** body 为参数转换 + 调用 + 错误映射三段，无编排逻辑、无领域解释、无跨 store / fs 协调

#### Scenario: run_agent 编排缝保留

- **WHEN** 审查 `commands/exec` 实现
- **THEN** `agent_start` 命令体三段式，runner 组装与 tee 在 `run_agent()` 内，未被内联回命令体

#### Scenario: 编排增长被下推而非上塞

- **WHEN** 某命令需要新增一段编排逻辑（解析、校验、多步写等）
- **THEN** 领域解释部分落入 core crate，命令层仅保留三件事；跨边界协调则触发 app crate 决策，而非继续膨胀命令体

#### Scenario: inner 函数缝保留

- **WHEN** 审查 `commands/workspaces` 实现
- **THEN** IPC 命令为薄包装并经 `*_inner(&Store)` 纯函数调用 store，错误映射在命令层完成；该模式未被"内联回命令体"的重构破坏

### Requirement: 命令执行线程纪律（阻塞成本）

Tauri 命令的执行线程由**命令形态**决定，成本不随命令语义恒定的三类阻塞工作 SHALL 落阻塞池而非 IPC 线程：

1. **批量子系统 IO**：整仓枚举 / 全文件读 / 全模型解析 / 全量 AST 扫描；
2. **workspace 库冷开**：首次 `WorkspaceStores::for_root` / `add_workspace` 预开可能触发 redb 全库修复扫描，成本随库大小（GB 级库秒级），与命令语义无关；
3. **更新安装**：`update_install` 的安装包验签与安装器拉起（Windows 上 `ShellExecuteW` 成功后进程在任务内退出）。

- **同步形态即冻结**：`pub fn` 命令 = `ExecutionContext::Blocking` = 命令体在 IPC 线程（Windows = 主线程）内联执行 = webview 冻结。命令体「看起来快」不构成豁免——同一线程上的慢命令会把快命令一起排队，症状总落在最后未返回的那条命令上。
- **形态**：此类命令 SHALL 为 `#[tauri::command]` + `#[specta::specta]` + `pub async fn`，命令体内经 `tauri::async_runtime::spawn_blocking(move || …)` 执行阻塞段，`.await` 后映射错误。`*_inner` 的签名与语义 MUST NOT 因 async 化而改动（三件事纪律与 `*_inner` 微形态不变），领域组装 MUST NOT 被搬进 async 体的同步段。
- **store 解析必须在阻塞闭包内**：需要冷开 workspace 库的命令，`for_root`（经闭包内 `AppHandle::state::<WorkspaceStores>()` 取注册表）SHALL 在 `spawn_blocking` 闭包内执行；MUST NOT 在 async 体同步段先 `for_root` 再进闭包——那会把修复扫描放到 tokio worker（与 agent 流式任务抢同一池）。
- **反形态 MUST NOT 采用**：`#[tauri::command(async)]` + 保持 `pub fn`——该形态落 tokio **worker** 池（上限 = 核数），与 agent 流式任务抢同一池；blocking 池才是为阻塞 IO 设计的。
- **判据（机械可验）**：命令 future 的**首次 poll MUST 为 `Pending`**。同步实现（async 体内直接调 `*_inner`）在首次 poll 内跑完返回 `Ready`；`spawn_blocking` 实现必然先 `Pending`。带 `AppHandle` 的命令以 `*_with` 测试缝（MockRuntime 句柄、命令体同一份）承受该判据。断言 MUST NOT 被替换为计时断言（时长随机器 / 缓存漂移）。
- **`JoinError` 为前向防御**：阻塞任务 panic 时 `JoinError` SHALL 映射为 `Err`（文案含错误原因）；该分支只在阻塞任务 panic 时出现，属不可测面（前向防御），MUST NOT 为其新增 test-only 注入点。
- **并发度不变**：async 化 MUST NOT 改变并发语义——命令面恒 `CancelFlag::never()`、无 in-flight 去重、无节流，重复触发（连点刷新 / 反复切页 / 刷新触发的 `key` 重挂）SHALL **真正并行**执行每次任务。本纪律 MUST NOT 被读作提供取消 / 去重 / 节流；此类治理属各命令所属能力的独立变更。
- **出线面零变化**：`specta` 显式处理 asyncness ⇒ 生成绑定（typed 包装 / zod 表项 / 逐字签名）与 `all_commands!` 命令清单 SHALL 逐字不变；async 化 MUST NOT 改动命令名、参数、返回类型与错误文案。
- **批量子系统 IO 适用面**：`archi_graph` / `archi_drift` / `archi_file_tree` / `archi_api_check`（既有）。
- **workspace 库冷开适用面**：`list_changes` / `get_change_detail` / `read_artifact` / `exec_output_path` / `read_exec_command` / `read_exec_output_delta` / `archive_change` / `add_workspace` / `scan_explores` / `list_explore_records` / `create_explore_record` / `rename_explore_record` / `delete_explore_record` / `update_explore_title` / `update_explore_workflow_type` / `ensure_explore_session` / `agent_sessions` / `agent_session_transcript` / `session_detail` / `list_change_chat_sessions` / `list_archi_chat_sessions` / `list_config_chat_sessions` / `db_models` / `db_records` / `archi_change_summary`。
- **更新安装适用面**：`update_install` SHALL 为 `pub async fn` + `spawn_blocking`（首 poll Pending）；`update_check` / `update_download` 是异步网络 IO，留 tokio 运行时，MUST NOT 落阻塞池。三命令的 busy 互斥闸属更新会话状态机（防 check / download / install 交叉），不受本条「无 in-flight 去重」约束——该约束只作用于本纪律 async 化的既有查询 / 写命令。
- **明确不在适用面**：只碰全局库的命令（`list_workspaces` / `remove_workspace` / agents 全组 / notifications 全组）——全局库当前为 MB 级、毫秒成本；全局库增长（通知无保留策略）即重议。`workspace_config`（单文件读）、`explore_doc_path`（零 IO）、`archi_module`（点击级单模型解析）、`archi_set_gate`（毫秒级写）、`archi_api_generate`（写命令，成本随模型规模）仍不在适用面。
- **登记债务**：`code_stats`（tokei 全仓解析）保持同步形态，async 化归独立变更；`create_change_with` / `delete_change_with` / `change_flow_start_with` / `agent_start_with` / `promote_explore` 的 `for_root` 仍在 async 体同步段（不冻结窗口，但冷开会占用 tokio worker）；通知全表扫描随全局库增长的重议触发。本纪律 MUST NOT 被读作「全仓已满足」，MUST NOT 为消债顺带改债务项。

#### Scenario: 四条取数命令首次 poll 为 Pending

- **WHEN** 对 `archi_graph` / `archi_drift` / `archi_file_tree` / `archi_api_check` 各取一条命令 future，并以 `Waker::noop()` 的 `Context` 做首次 `poll`
- **THEN** 四次均返回 `Pending`（命令体未在 IPC 线程内联执行）；若把任一命令体改回「async 体内直接调 `*_inner`」，该用例立刻变 `Ready` 而红

#### Scenario: 冷开命令首次 poll 为 Pending

- **WHEN** 对 workspace 库冷开适用面的命令各取一条执行体 future（带 `AppHandle` 的命令取 `*_with` 测试缝），以 `Waker::noop()` 的 `Context` 做首次 `poll`
- **THEN** 均返回 `Pending`；测试取样至少覆盖 `list_changes` / `get_change_detail` / `add_workspace` / explores 组 / `db_models` / `agent_sessions` / `archi_change_summary`

#### Scenario: 新增阻塞成本命令的审查判据

- **WHEN** 新增或改动一条命令，其命令体做整仓枚举 / 全文件读 / 全模型解析 / 全量 AST 扫描，或可能触发 workspace 库冷开（`for_root` / `add_workspace` 预开）
- **THEN** 该命令为 `pub async fn` + `spawn_blocking`，冷开路径的 `for_root` 在闭包内；`*_inner` 签名与语义不变；MUST NOT 以 `#[tauri::command(async)]` + `pub fn` 形态落地；`code_stats` 的 async 化 MUST NOT 被顺带夹带进其他变更

#### Scenario: 出线面与命令清单零变化

- **WHEN** 本纪律适用命令 async 化后执行 `bindings:export` 并审查 `all_commands!`
- **THEN** `src/types/generated/**` 零 diff（typed 包装签名逐字不变）、`all_commands!` 零 diff、命令清单与相邻序断言照旧通过；IPC 参数、返回类型与错误文案逐字不变

#### Scenario: 并发度不承诺取消与去重

- **WHEN** 用户在检查未完成时连点刷新两次（每次刷新经 `key` 重挂重新发起取数）
- **THEN** 两条扫描并行执行、各自产出完整结果（后到者覆盖呈现），命令面零取消、零去重、零节流；该现象 SHALL 被视为「命令不再冻结窗口」的直接后果，MUST NOT 被读作 async 化回归

#### Scenario: JoinError 映射且无注入缝

- **WHEN** 审查本纪律适用命令的 `JoinError` 分支与测试面
- **THEN** 该分支映射为 `Err`（文案含原因）并在本 requirement 登记为前向防御；源码零 test-only 注入点（无「测试用 panic 开关」一类导出）

### Requirement: app crate 翻转信号

出现下列任一信号时 SHALL 重新决策是否抽独立 app 层 crate（决策触发，不等架构回顾）：

1. Rust 侧引入 phase lifecycle 类命令（parse + validate + mutate + write 的真编排；TS 端 phase_start / phase_log 已落地，Rust 对齐时即触发）；
2. exec 轨道第一条真实命令落地（写 repo：保护检查 + 审计 + 执行 + touch 协调）；
3. 命令出现跨 store + fs 协调（如 add workspace 后自动 rescan）；
4. CLI / headless 复用桌面后端逻辑的需求出现；
5. 机械判据兜底：单命令非 IPC 样板逻辑超过一屏（约 30 行），或 `commands/` 非样板逻辑合计持续增长。

翻转信号清单 SHALL 保持可机械判定（命令类型可枚举、行数可数、复用需求可证），SHALL 随本能力 spec 存档，供代码评审与后续变更 proposal 引用。

信号 #2 已由 desktop-agent-execution 触发（exec 轨道首条真实命令 `agent_start` 落地），重新裁决为：**仍不抽独立 app crate**——编排以 `run_agent()` 微形态承接（编排单点、仍在一屏内，无跨 store + fs 多点协调），裁决落痕于本 spec；后续信号再次触发时按清单重议，MUST NOT 沿袭本次结论。

#### Scenario: 信号可机械判定

- **WHEN** 审查翻转信号清单
- **THEN** 每条信号可由代码状态直接判定（特定命令是否出现 / 命令体行数 / 复用需求是否提出），无需主观架构评价

#### Scenario: 信号 #2 裁决落痕

- **WHEN** 查阅本 spec 的翻转信号清单
- **THEN** #2 已由 desktop-agent-execution 触发与「仍不抽」裁决及其理由（`run_agent()` 微形态、协调单点）可考

#### Scenario: 信号触发即重议

- **WHEN** 任一翻转信号再次出现（如 phase lifecycle 命令进入 design）
- **THEN** 对应变更的 proposal 显式回应"是否抽 app crate"的重新决策，而不是默认沿袭"不建"

### Requirement: Tailwind v4 单一样式体系

desktop 前端样式 SHALL 以 Tailwind v4 为唯一样式体系:

- 样式入口 SHALL 为正式 CSS 文件(`@import "tailwindcss"`);`index.html` 内联 `<style>` MUST 移除,MUST NOT 长期并存第二套手写 CSS 体系
- 迁移 SHALL 两步走:步骤① 元素级全局样式(`body` / `button` / `#root`)与设计 token 翻入 `@layer base`,与旧类 CSS 共存且视觉零变;步骤② 单 commit 完成类名全量 utilities 化
- 设计 token SHALL 沿 shadcn 结构命名(`--background` / `--card` / `--border` / `--foreground` / `--muted-foreground` / `--primary` / `--muted` / `--ring` 等),值 SHALL 直写一整套固定深色 hex(蓝色 accent 主色身份保留;浅色阶段基色 `#2563eb` 在深色面上以提亮蓝承载,原始 hex 直写深色面不再可读),SHALL NOT 换用 shadcn 默认 zinc 主题色;`--pass/--fail/--warn/--active` 语义色 SHALL 以自定义 `@theme` token 承载(深色下取「暗底 tint + 亮字」配对);app SHALL 固定深色主题:`:root` 直填 dark 值并声明 `color-scheme: dark`,MUST NOT 引入 `.dark` class / `prefers-color-scheme` 媒体查询 / 主题切换入口
- 布局冻结 SHALL 仅约束迁移步骤①②:期间 main 区 max-width 1100px 居中、header 信息架构、欢迎态/壳态 DOM 结构(控件替换除外)MUST NOT 变化;迁移完成后布局演化由壳层 requirement 承载(如「Sidebar 壳层布局」),main 区 max-width 1100px 居中作为长期形态延续
- markdown 产物样式 SHALL 经 `@tailwindcss/typography`(`prose`)承载:react-markdown 输出裸元素无类名钩子,MUST NOT 依赖自定义类后代选择器(如 `.markdown-doc pre`);深色观感由 `prose-invert` 承载,链接色对齐 `--primary`

#### Scenario: 步骤① 共存且视觉零变

- **WHEN** 步骤① 落地
- **THEN** CSS 入口以 `@layer base` 承载元素级样式与 token,旧类 CSS 照常生效
- **AND** `vp build` 成功,前后截图对比布局、配色、结构一致

#### Scenario: 步骤② 内联样式清零

- **WHEN** 步骤② 合入
- **THEN** `index.html` 无 `<style>` 块,组件类名为 utilities
- **AND** `.panel` / `.badge-*` / `.attempt` 等旧自定义样式类不复存在

#### Scenario: 固定深色 token 单一来源

- **WHEN** 审查 CSS 入口的 token 定义
- **THEN** `:root` 直填一整套深色 hex,蓝色 accent 主色身份保留,未引入 shadcn 默认 zinc 主题色
- **AND** `color-scheme: dark` 已声明,样式表无 `.dark` class、无 `prefers-color-scheme` 媒体查询、无主题切换入口

#### Scenario: markdown 经 prose 承载

- **WHEN** 渲染含表格、代码块的 markdown 产物
- **THEN** 表格边框、代码底色等样式经 `prose` 生效
- **AND** 样式表中无 `.markdown-doc` 后代选择器

### Requirement: shadcn 控件替换与 vendored 内部化

交互控件 SHALL 直接替换为 shadcn 组件并接受观感变化:全局 `button` 样式供养的按钮 → `Button`;`.badge-*` 全部变体(`.badge-inv0` / `.badge-inv1` / `.badge-inv2`(现状经模板串 `badge-in${inventory}` 动态拼出)/ `.badge-pass` / `.badge-fail` / `.badge-kind` / `.badge-active`)→ `Badge`,动态拼接 SHALL 收敛为显式 variant 映射(Tailwind 无法静态识别模板串类名);`.filelog-table` / `.interrupted-list` → `Table`;`.progress-track/fill` → `Progress`。纯布局容器类(`.panel` / `.muted` / `.attempt` / `.station` / `.artifact-card` 等)SHALL 翻为 utilities,MUST NOT 为其另造组件。

`src/components/ui/**` SHALL 视为内部组件而非外来 vendored 物:照常过 fmt / lint / knip 全管线,SHALL NOT 为其新增 ignorePatterns 或管线豁免;knip 报出的未用导出 SHALL 删减;超 `max-lines-per-function` 的生成件 SHALL 拆解消化。不考虑 shadcn 上游升级,MUST NOT 保留 Next 语境残留(如 cookie 持久化)。

#### Scenario: 交互控件组件化

- **WHEN** 审查视图与 renderer 代码
- **THEN** 按钮、徽标、文件日志表、任务进度条分别由 `Button` / `Badge` / `Table` / `Progress` 渲染
- **AND** 原 `button` 全局供养样式与 `.badge-*` / `.filelog-table` / `.progress-track` CSS 定义不再存在

#### Scenario: 全管线无豁免

- **WHEN** 运行 `pnpm -C packages/desktop run client:check`(vp check --fix + knip)
- **THEN** fmt / lint / knip 覆盖 `src/components/ui/**` 且通过
- **AND** vite.config.ts 与 knip.json 无新增 ignorePatterns 或豁免条目

#### Scenario: 超线拆解消化

- **WHEN** 某生成组件超出 `max-lines-per-function: 50`
- **THEN** 按内部组件拆文件消化,而非以 lint 规则豁免

### Requirement: data-testid 测试挂钩

组件测试 MUST NOT 以样式类名作为查询挂钩(Tailwind 为唯一样式体系后类名不再是稳定契约)。测试 SHALL 以 `data-testid`(或语义 data-* 属性)标注挂钩元素;嵌套与计数断言(如 badge 计数、`.attempt-meta .badge-pass` 嵌套查询)SHALL 经 testid 容器组织。类名全量溶解与 testid 改造 SHALL 同 commit 落地,保证任一 commit 状态测试全绿。

#### Scenario: 类名查询清零

- **WHEN** 检索全部 `*.test.tsx` 中的 `querySelector` / `getElementsByClassName`
- **THEN** 无样式类名查询(迁移前 56 处、9 文件清零)

#### Scenario: 迁移原子性

- **WHEN** 步骤② 合入
- **THEN** 同一 commit 内 testid 改造完成,`vp test` 全绿

#### Scenario: testid mutant 不稀释分数

- **WHEN** mutation 报告中存在 `data-testid` 字符串 mutant
- **THEN** 测试断言(按 testid 查询)可将其杀死,不构成分数稀释来源

### Requirement: 变异测试守线与生成件 mutate 处置

迁移完成后 SHALL 全量运行一次 `pnpm -C packages/desktop run mutation-test`,实测分数 SHALL 不低于 `stryker.config.json` break 线 50。`src/components/ui/**` 是否纳入 mutate glob SHALL 由 design 定夺并记录理由:维持纳入则补对应测试;选择排除则以「无对应测试投入的组件代码纳入 mutate 只产噪声」为由(与 `.dev-team/config.json` desktop 套件已预置的 `excludes: ["src/components/ui/**/*"]` 口径一致)。全局 `mutator.excludedMutations: ["StringLiteral"]` MUST NOT 作为首选手段——仅作漂移不可接受时的第二档兜底,且 MUST 记入 design(代价:连带放过 IPC 契约字符串等健康 mutant)。

#### Scenario: 实测守线

- **WHEN** 迁移完成后运行全量 mutation test
- **THEN** 实测分数 ≥ 50 且记录在案,供 design 定夺 ui/** 处置

#### Scenario: 处置与理由成对

- **WHEN** 审查 `stryker.config.json` 的 mutate glob 与 design 文档
- **THEN** `src/components/ui/**` 的纳入/排除处置均有成对理由,无无理由排除

### Requirement: 外链打开插件与 capabilities 最小权限面

壳层 SHALL 提供**受控的外链打开能力**（供 agent 搜索来源与引用列表点击使用），并把权限面收窄到最小：

- **插件注册**：`tauri-plugin-opener` SHALL 加入 workspace 依赖（`packages/desktop/src-tauri/Cargo.toml` 版本 `2`）与 `src-tauri` 根依赖，并 SHALL 在 app builder 链注册（`.plugin(tauri_plugin_opener::init())`，与既有 `dialog` 插件同位——位置与形态沿 `tauri-plugin-dialog` 先例，MUST NOT 自造第二种注册形态）。
- **权限面**：`capabilities/default.json` SHALL 增 opener 的**打开 URL** 权限项，且 scope MUST 只含 `http://*` / `https://*`；MUST NOT 引入任何连带放开 `mailto:` / `tel:` / `file:` 的粗粒度项（如仅提供「默认 URL 集」形态的权限项则 MUST NOT 采用，回落显式 `allow-open-url` + scope 形态）。`capabilities/default.json` 的 `description` SHALL 同步更新（不再声称「无其他权限」）。
- **调用点收敛**：前端外链打开 SHALL 只有两个登记调用点——`packages/desktop/src/components/agent/message-cards/blocks.tsx` 的 `ExternalLink`（见 desktop-agent-chat-infra「web 搜索活动与引用来源呈现」）与系统设置页的授权验证链接打开（desktop-notification-hub「系统设置页（通知渠道 · WPS 协作）」）；MUST NOT 在其他视图层散落 opener 调用或自行拼 shell 命令打开浏览器。
- **前端依赖**：`@tauri-apps/plugin-opener` SHALL 加入 `packages/desktop/package.json` 依赖（版本沿 `@tauri-apps/plugin-dialog` 的 `^2` 系形态）。
- **失败面**：打开失败（scope 拒绝 / 系统无默认浏览器）SHALL 不抛出到会话渲染层（不打断呈现、不炸消息面板），MUST NOT 静默改为其他打开通道（如 shell 命令）。

#### Scenario: 插件注册与 dialog 同位

- **WHEN** 审查 `packages/desktop/src-tauri/src/lib.rs` 的 builder 链与 `Cargo.toml` 依赖
- **THEN** `tauri_plugin_opener::init()` 与 `tauri_plugin_dialog` 在同一 builder 链注册，workspace 与 crate 两侧依赖均在场

#### Scenario: 权限只放 http(s)

- **WHEN** 逐项审阅 `capabilities/default.json` 的 `permissions`
- **THEN** opener 相关项只授予 http / https 目标的打开能力，无 `mailto:` / `tel:` / `file:` 或「默认 URL 集」类宽权限项；`description` 与权限实况一致

#### Scenario: 调用点登记为两处

- **WHEN** 检索 `@tauri-apps/plugin-opener` 的 import 来源与打开 URL 的调用
- **THEN** 仅出现在 `ExternalLink` 与系统设置页授权区两处；其余视图层零调用

#### Scenario: 打开失败不炸呈现

- **WHEN** 目标 url 因 scope 拒绝或系统无默认浏览器而打开失败
- **THEN** 消息面板照常渲染（搜索卡与引用列表在场），失败不升级为会话错误态、不改用其他打开通道

### Requirement: 窗口几何持久化

壳层 SHALL 在启动时恢复上次退出时的窗口位置与尺寸，而非每次重置为 `tauri.conf.json` 默认值。持久化 SHALL 经官方 `tauri-plugin-window-state` 插件承载（app builder 链注册，默认状态旗标：尺寸 / 位置 / 最大化 / 可见性 / 装饰 / 全屏）：窗口就绪时从 app config 目录的状态文件恢复，移动 / 缩放事件更新内存缓存，`RunEvent::Exit` 时落盘。首次启动无状态文件时 SHALL 以 `tauri.conf.json` 的 1200×800 默认尺寸打开。dev 构建与安装版共用同一 identifier 且可并存，状态文件 SHALL 按构建模式分名（dev `.window-state.dev.json` / prod `.window-state.json`），MUST NOT 互相覆盖。恢复与保存均在 Rust 侧插件内完成，MUST NOT 新增前端调用面或 capabilities 权限项。

#### Scenario: 首次启动用默认几何

- **WHEN** app config 目录无窗口状态文件（首次启动，或状态文件损坏被插件忽略）
- **THEN** 窗口以 `tauri.conf.json` 的 1200×800 默认尺寸打开，位置由系统决定，启动不报错

#### Scenario: 再次启动恢复上次几何

- **WHEN** 用户移动 / 缩放窗口后正常退出，再次启动应用
- **THEN** 窗口恢复上次退出时的位置与尺寸（含最大化态）；已保存位置不在任何可用显示器内时位置交由系统决定，尺寸仍恢复

#### Scenario: dev 与安装版状态隔离

- **WHEN** dev 构建与安装版先后退出（两者同一 identifier、可并存）
- **THEN** 各自读写 `.window-state.dev.json` / `.window-state.json`，一方退出不改变另一方下次启动的窗口几何

### Requirement: 崩溃原因日志

壳层 SHALL 在**能当场确认成因**的崩溃退出路径上记录一份 JSON Lines 日志到 `<home>/.dev-team/logs/crash.log`（锚 prod 根 `logs/`，与 `boot-error.log` / `ignored-env.log` 同列，不受数据根分裂影响；日志不是数据）。覆盖三类：

- **Rust panic**（主线程或逃逸 worker 线程）：panic hook 先追加 `kind = "panic"` 行（字段：`at` / `pid` / `version` / `mode` / `thread` / `location` / `message` / `backtrace`，backtrace 经 `Backtrace::force_capture()` 不依赖环境变量；非字符串载荷写占位文本），再链式转发既有 hook（`engine.log` 的 `panic:` 行与 stderr 输出不变）；hook 自身不得向上抛 panic。
- **Windows 原生异常**（访问违例 / 除零 / 栈溢出等经 `SetUnhandledExceptionFilter` 到达）：写 `kind = "windowsException"` 行（`exceptionCode` / `address` / 模块名 + `moduleOffset`（`GetModuleHandleExW` + `GetModuleFileNameW` 派生，不依赖运行时符号化）/ 寄存器快照 / 自 `rsp` 起的原始栈字），零堆分配、无锁，写完后交回系统终止流程。
- **堆 OOM**（分配器返回空指针）：`GlobalAlloc` 包装透传 `System`，空指针时记录一次 `kind = "oom"`（`size` / `align` / `thread`），写盘同样零堆分配，随后原样返回空指针交给 std 的分配失败路径。

约束：

- 安装点（`crash::install`）在 `main` 中 `--self-check` 分支之后、`app.run` 之前，且**不触盘**——目录与文件只在真正发生崩溃时按需创建（正常启动 / 正常退出不产生 `crash.log`，dev 构建默认启动不在 prod 根新增写入）；
- 外部强杀（`taskkill /F` 等）、断电、fastfail/abort 无执行机会的路径**不记录、不猜测**，MUST NOT 做启动期「上次异常退出」类补记；
- 写盘失败一律静默，不得阻断启动、panic 传播或系统终止；
- 不引入 IPC 命令、DTO 或前端触点；bindings 零 diff。

#### Scenario: panic 当场落盘

- **WHEN** 进程内触发一次 Rust panic
- **THEN** `crash.log` 追加一行 `kind = "panic"`（含线程 / 位置 / 消息 / backtrace），同一次 panic 的 `engine.log` `panic:` 行照常出现

#### Scenario: 原生访问违例当场落盘

- **WHEN** 进程触发一次原生访问违例（0xC0000005）
- **THEN** 进程被系统终止前，`crash.log` 写入一行 `kind = "windowsException"`（异常码 / 地址 / 命中模块名 + 偏移 / 寄存器 / 栈字），log 可按 JSON 解析

#### Scenario: 正常启动与正常退出零写入

- **WHEN** 应用正常启动并正常退出（含 `--self-check` 路径）
- **THEN** `<home>/.dev-team/logs/crash.log` 不被创建（或没有新增行），`logs/` 目录不因安装而提前创建

#### Scenario: 强杀不产生记录

- **WHEN** 进程被强杀（无执行机会的死法）
- **THEN** 不产生任何崩溃记录，也不在下次启动补写猜测性记录

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `dev-team::commands::changes` | change 域命令组 id 寻址 | `get_change_detail` / `read_artifact` / `archive_change` 参数 `id`；`create_change` 返回 `CreateOutcome.id`；读空结果 / 写显式 Err 双口径不变；无状态薄包装；返回 DTO |
| `dev-team::commands::change_flow` + `commands::archive_flow` | 两 flow 命令组 id 寻址 | 全域命令定位参数 `id`；装配（exec root 解析 / 互斥校验 / 前置 gate）以 id 读取记录；`Result<T, String>` 模板不变 |
| 前端页面域 hooks（`views/changes/hooks/`） | 取数契约 id 化 | `useChangeDetail(root, id)` / `useChangeFlowRun({ root, id })` / `useArchiveFlow({ root, id })` 等；显式刷新取数模型与 hooks 收口不变 |
| `dev-team::commands::workspaces` | workspace 注册命令轨道 | list_workspaces / add_workspace / remove_workspace；`State<Store>`；`Result<T, String>` |
| `dev-team::commands::exec` | 执行轨道（已开通） | `agent_start`（三件事，编排收 `run_agent()`）/ `agent_runs` / `agent_run_events`（薄包装）；`Result<T, String>`；无空壳 Executor trait |
| `dev-team::commands::db`（新轨道） | db 查看命令轨道 | `db_models` / `db_records` 只读薄包装；`State<Store>` → 信封 API；`Result<T, String>`；命名 design 可调 |
| 前端 hooks | 取数收口 | useWorkspaces / useUpdater 留 App 域（`src/hooks/`）；页面域取数 hooks 就近页面（`views/**/hooks/`，如 use-change-list / use-change-detail）；显式刷新触发（useWorkspaces 启动自动一次） |
| agent 域前端 hooks（新） | 流订阅 + 查询 | Tauri Channel 实时订阅（执行流通道例外）+ invoke 重放查询；查询仍显式触发 |
| `packages/desktop/src/hooks/use-workspaces.ts` | 错误双轨收口 | 动作失败 toast（add/remove）；error 态收窄为清单加载失败（查询 inline 持久）；切换为本地 select（清单默认序不重排；root 在清单则保持、被移除顺延第一名）；add 成功直接以返回记录 root 为当前根 |
| 前端视图 | 列表 / 流水线 / 产物区渲染 + 欢迎屏空态 / sidebar 侧栏 | 消费 DTO 与 ArtifactEnvelope；未注册 kind 由 Fallback 兜底 |
| `packages/desktop/src/app.tsx` + `routes.tsx` | 壳布局 + 路由表随动 | `SidebarProvider` + `AppSidebar` + 主内容区 `main`（`SidebarInset` 撤编，路由内容经 `ScrollArea` 承载）；header 终态（折叠钮/标题/版本更新）；Toaster App 根挂载一次；欢迎态不挂壳；路由表 `/changes` / `/changes/:id`（原 `:name`） / `/agent`；`ChangeListView` / `ChangeDetailView` 路由挂载与选中重置语义不变（契约见 desktop-page-routing） |
| `packages/desktop/src/components/app-sidebar.tsx` | NavLink 页面导航组 + workspace 清单侧栏 | NavLink 导航（active 由 URL 派生，`TopPage` / `onPageChange` 删除，testid `nav-changes` / `nav-agent` 保持）；`SidebarMenuButton` 列表项（点击本地切换 / 副文本 testid 区分同名 / Tooltip 完整 root）；`SidebarGroupAction` 添加流；`ContextMenu` 右键移除 |
| `packages/desktop/src/views/changes/change-list-view.tsx` | 刷新入口 | 头部刷新按钮 `disabled={loading}`；列表加载失败 error-note inline 保留 |
| `packages/desktop/src/views/welcome-view.tsx` | 欢迎态 | error-note 仅清单加载失败；「添加新文件夹」入口保留 |
| `dev-team::commands::*`（全体命令） | 应用服务（command 即应用服务） | body 三件事：参数转换 / 调用 / 错误映射；无独立 app crate；编排下推 core 或触发翻转 |
| `commands::workspaces::{list,add,remove}_workspace_inner` | app 层微形态 | 纯函数 + `&Store` 入参；将来抽 crate 时平移复用，不重写 |
| `run_agent()` 编排函数 | app 层微形态（`*_inner` 先例进化） | 组装 runner → tee 双 sink（Tauri Channel + store）→ 状态收敛；将来抽 crate 时与 inner 函数一并平移复用，不重写 |
| app crate 翻转信号 | 决策触发器 | 五条信号（phase lifecycle 命令 / exec 首命令 / 跨 store+fs 协调 / CLI 复用 / 行数机械判据）；#2 已触发、裁决「仍不抽」落痕；后续触发按清单重议 |
| `packages/desktop/src/styles/global.css` | Tailwind 样式入口 | `@import "tailwindcss"`;`@theme` token(hex 直写、shadcn 结构命名);`@layer base` 元素级样式 |
| `cn`（npm 依赖，shadcn 官方包） | 类名合并 | `cn()` 收口于依赖包（原 `src/lib/utils.ts` 自实现撤编） |
| `packages/desktop/src/components/ui/**` | shadcn 内部化控件 | Button / Badge / Table / Progress 及 sidebar 系生成件(sidebar / separator / tooltip / context-menu / sonner 按需);过 fmt/lint/knip 全管线无豁免;无 Next 语境残留 |
| `packages/desktop/components.json` | shadcn 生成配置 | alias `@/*`;内部化纪律适用 |
| `packages/desktop/src-tauri/tauri.conf.json` | 窗口与打包配置 | 首次启动默认窗口 1200×800、最小 900×600（PC-only 兜底：极小分辨率不适配,由窗口最小尺寸约束保证;后续启动恢复上次几何,见「窗口几何持久化」）;窗口固定 dark 主题与 `backgroundColor`（同 `--background`,消启动白闪）;updater endpoint 与 pubkey |
| `@/*` 路径别名(tsconfig + vite 双处) | ui/** import 解析 | 双处同步配置 |
| `src/views/changes/renderers/markdown-doc-renderer.tsx` | markdown 渲染 | `prose` 接管后代样式;无自定义类后代选择器 |
| `src/views/changes/renderers/tasks-progress-renderer.tsx` | 任务进度渲染 | Progress 组件 value 承载百分比;无内联 `style={{ width }}` |
| `*.test.tsx` | 测试挂钩 | data-testid;无样式类名查询;与步骤② 同 commit;右键经 `fireEvent.contextMenu`;toast 断言经 sonner 文本;同名场景 testid 承载 |
| `packages/desktop/package.json` | 依赖 | `@base-ui/react`（base-nova 控件底座，radix 系已替）、`cn`（类名合并）、`lucide-react`、`sonner` |
| `stryker.config.json` | mutate 范围守线 | ui/** 处置 design 定夺有据;break 50 守线;StringLiteral 全局排除仅兜底 |
| `packages/desktop/src-tauri/Cargo.toml`（workspace 与 crate 依赖） | 外链插件依赖 | workspace `tauri-plugin-opener = "2"`；`src-tauri` 根依赖引用；与 `tauri-plugin-dialog` 同形态 |
| `packages/desktop/src-tauri/src/lib.rs` | app builder 链 | `.plugin(tauri_plugin_opener::init())` 与 dialog 同位；无第二种注册形态 |
| `packages/desktop/src-tauri/capabilities/default.json` | 最小权限面 | 增 opener 打开 URL 权限项，scope 仅 `http://*` / `https://*`；`description` 同步；无宽权限项 |
| `packages/desktop/package.json` | 前端依赖 | 增 `@tauri-apps/plugin-opener`（`^2` 系）；版本号随用户可见功能变更上抬 |
| `packages/desktop/src/components/agent/message-cards/blocks.tsx` | 唯一外链调用点 | `ExternalLink` 经 opener 打开 http(s) 目标；非 http(s) 不渲染为链接；失败不上抛 |

### 模块增量：命令执行线程纪律落地（archi-file-tree-lazy-load）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs`（`archi_graph` / `archi_drift` / `archi_file_tree` / `archi_api_check`） | 命令面形态 | `pub fn` → `pub async fn` + `tauri::async_runtime::spawn_blocking(move \|\| *_inner(…))`，`.await` 后 `JoinError` 映射为 `Err`。IPC 签名（命令名 / 参数 / 返回类型 / 错误文案）逐字不变 ⇒ 出线面零 diff |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs`（其余四命令） | 命令面形态 | 本变更内零改动：`archi_module` / `archi_change_summary` / `archi_set_gate` / `archi_api_generate` 保持同步形态（理由见「命令执行线程纪律」的「明确不在适用面」），`workspace_config` 同理。后续沉淀：`archi_change_summary` 因记录解析需冷开 workspace 库，已归「workspace 库冷开适用面」改为 async + `spawn_blocking`（见「模块增量：冷开 store 出 IPC 线程」） |
| `archi_graph_inner` / `archi_drift_inner` / `archi_file_tree_inner` / `archi_api_check_inner` | 领域组装（零变化） | 签名（`&Path` / `&dyn ArchiveVcsPort` / `ArchiDriftMode`）、语义、错误文案逐字不变；只被移入阻塞闭包 |
| `check_root` 与领域投影（`archi::dto` / `archi::tree` / `archi::drift` / `archi::api`） | 零改动 | root 校验与全部领域规则仍在闭包内执行，命令层零规则不变 |
| `bindings:export` / `all_commands!` / `pnpm check` 链（`server:check` → `bindings:export` → `api:check` → `client:check`） | 零变化 | specta 显式处理 asyncness ⇒ 产物逐字节不变（幂等）；命令清单与顺序逐字不变；段序与命令串不变 |
| 前端调用面 | 零改动 | 生成的 typed 包装仍返回 `Promise<T>`，hooks 与视图无感（本纪律无前端改动） |

### 零 delta 的能力交叉点（archi-file-tree-lazy-load）

| 能力 | 理由 |
|---|---|
| `desktop-archi-model`（IPC 八命令契约） | 其陈述「八命令薄包装 + 各配 `*_inner`」在 async 化后仍成立（wrapper 仍是薄包装）；线程形态的唯一持有者是「命令执行线程纪律」，MUST NOT 在两处复述 |
| `desktop-ipc-type-bindings` | 生成物零 diff、清单零改动 |
| `desktop-workspace-config` | 其 spec 未陈述错误事实；`workspace_config` 不在适用面内 |


### 模块增量：通知轨道与 header 铃铛（backend-notification-hub）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/notifications/`（新轨道） | 通知命令面（读写同组） | `notification_subscribe`（`Channel<Notification>` 形参；先订阅后读未读计数）/ `notification_list` / `notification_mark_read` / `notification_mark_all_read` / `notification_record`；`Result<T, String>`；命令体三件事；语义与过滤口径归 desktop-notification-hub |
| `packages/desktop/src-tauri/src/commands/mod.rs` | 命令登记面 | `pub mod notifications;` + `all_commands!` 尾部按登记序追加五条（既有条目零位移） |
| `packages/desktop/src/app.tsx`（`ShellHeader`） | 页壳顶栏 | 终态 = 折叠钮 + 标题 + 版本/更新指示 + 通知铃铛；欢迎态不渲染 header（`root === null` 走 `WelcomeView`）；`<Toaster />` 与 `AppRoutes` 零改动 |
| `packages/desktop/src/components/notification-bell.tsx`（新） | 顶栏铃铛 + 抽屉收件箱 | 未读徽标（99+）+ `StandardDrawer` 列表；文件落 `Desktop.Shell` 的 `path` 之内；跨根点击先 `select` 再 navigate |
| `packages/desktop/src/hooks/use-notifications.ts`（新） | 通知订阅与收件箱取数 | `Channel<Notification>` 构造 1 处 + `notification_subscribe` 调用 1 处；`Info` 不弹 toast；订阅失败静默、列表失败 inline |

### 零 delta 的陈述面（backend-notification-hub）

| 面 | 理由 |
|---|---|
| 三件事纪律 / `*_inner` 微形态 / `run_agent()` 编排缝 | 五条新命令同守（薄包装 + 错误映射），无第二形态 |
| 错误呈现双轨 | 动作失败仍走 toast（实现形态经 `lib/notify.ts` 门面，可观察行为不变）；订阅失败静默、列表失败 inline 均按双轨语义分流 |
| 命令执行线程纪律 | 五命令均为毫秒级读写（单行 upsert / 分页扫描 / 计数），只碰全局库，不在「批量子系统 IO / workspace 库冷开」适用面内 |
| workspace 选择 / 侧栏导航组 / 命令 body 纪律 | 零改动 |

### 模块增量：冷开 store 出 IPC 线程（desktop-startup-store-offload）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/store_task.rs`（新） | 冷开统一出口 | `run_store_task<R, T, F>(context, app: AppHandle<R>, task: FnOnce(&WorkspaceStores) -> Result<T, String>)`：闭包内 `app.state::<WorkspaceStores>()` 后执行；`JoinError` → `format!("{context}: {error}")`；零计时 |
| `packages/desktop/src-tauri/src/crash.rs`（新） | 崩溃原因日志 | `install(home, version)`：配置单点 + panic hook（链式转发既有 hook）+ Windows 原生异常滤镜 + `GlobalAlloc` 包装的 OOM 记录；落 `<prod 根>/logs/crash.log` JSON Lines，写盘失败静默；安装不触盘 |
| `packages/desktop/src-tauri/src/crash_win.rs`（新，`cfg(windows)`） | Windows 零分配写盘与异常格式化 | `SetUnhandledExceptionFilter` + `SetThreadStackGuarantee(64KiB)` + 原始 `CreateFileW`/`WriteFile` 追加行；`format_exception_json` / `format_oom_json` 写进栈缓冲，超界放弃该行 |
| `dev_team::env::crash_log_path` | Function | `<prod 根>/logs/crash.log` 路径推导单点（复用 `PROD_DIR` / `LOGS_DIR_NAME` / `CRASH_LOG_NAME` 常量） |
| `packages/desktop/src-tauri/src/commands/mod.rs`（改） | 模块登记 + 测试判据 | `pub(crate) mod store_task;`；`#[cfg(test)] assert_offloaded`（`Waker::noop` 首 poll 断言） |
| `packages/desktop/src-tauri/src/commands/changes/mod.rs`（改） | 七命令 async 化 | `list_changes` / `get_change_detail` / `read_artifact` / `exec_output_path` / `read_exec_command` / `read_exec_output_delta` / `archive_change`：`pub async fn` + `*_with`（泛型测试缝）+ `*_inner`（语义单点）；`list_changes` 开库失败仍空列表、`get_change_detail` 开库失败仍 `Ok(None)`、读失败仍 `Err` |
| `packages/desktop/src-tauri/src/commands/workspaces/mod.rs`（改） | 注册预开 async 化 | `add_workspace`：注册 + 预开整体落阻塞池；`add_workspace_inner(&WorkspaceStores, &Path)` 保留 |
| `packages/desktop/src-tauri/src/commands/explores/mod.rs`（改） | 八命令 async 化 | `scan_explores` / `list_explore_records` / `create` / `rename` / `delete` / `update_title` / `update_workflow_type` / `ensure_session`：同形态；blank root / 校验文案逐字不变 |
| `packages/desktop/src-tauri/src/commands/exec/mod.rs`（改） | 六命令 async 化 | `agent_sessions` / `agent_session_transcript` / `session_detail` / 三条 chat 会话清单：同形态；分页 / 来源词 / blank root 空页语义不变 |
| `packages/desktop/src-tauri/src/commands/db/mod.rs`（改） | 两命令 async 化 | `db_models` / `db_records`：User 走全局库、Workspace 走 `for_root`，整体落阻塞池；blank root 空结果语义不变 |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs`（改） | 归档摘要 async 化 | `archi_change_summary` 归冷开适用面；`resolve_change_summary` 为记录解析 + 纯函数组装测试缝；`archi_change_summary_inner` 零改动 |
| 各命令 `mod_test.rs`（改） | 回归与判据 | 既有同步调用改为本地测试缝（`State` → `*_inner`），调用体零改动；新增各组首 poll `Pending` 用例（7 条） |
| 前端 / `bindings.ts` / `bindings.zod.ts` / `all_commands!` | 零改动 | asyncness 对 specta 透明 ⇒ 生成物与命令清单逐字不变；前端仍见 `Promise<T>`，加载态沿用 |

### 模块增量：通知渠道命令面与设置页授权入口（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/mod.rs`、`src/commands/mod.rs`、`src/main.rs` | notifications 轨道加四条渠道命令（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`，授权命令形参含 `Channel<DeviceAuthEvent>`）；`all_commands!` 尾部按序追加、既有五条零位移；`NotificationBus::new` 在落库与 in-app 之后装配第三条 sink（渠道）并起 worker；两条网络 IO 命令 `pub async fn`（留 tokio 运行时，不落阻塞池）；`Channel<DeviceAuthEvent>` 构造与授权调用收口在设置页 |
