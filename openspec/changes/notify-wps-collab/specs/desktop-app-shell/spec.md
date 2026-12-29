## MODIFIED Requirements

### Requirement: Tauri command 轨道组织

dev-team SHALL 按 changes / exec / db / notifications / updater 五轨组织 Tauri command（queries 轨道已由 move-queries-command-to-change 消解：三命令全部为 change 域读面，并入 change 域命令组，见下；workspace 注册命令另成一组，见「workspace 注册命令轨道」）��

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

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/mod.rs`、`src/commands/mod.rs`、`src/main.rs` | notifications 轨道加四条渠道命令（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`，授权命令形参含 `Channel<DeviceAuthEvent>`）；`all_commands!` 尾部按序追加、既有五条零位移；`NotificationBus::new` 在落库与 in-app 之后装配第三条 sink（渠道）并起 worker；两条网络 IO 命令 `pub async fn`（留 tokio 运行时，不落阻塞池）；`Channel<DeviceAuthEvent>` 构造与授权调用收口在设置页 |
