# 提案：桌面通知接入 WPS 协作 —— WPS 365 应用机器人外部 IM 渠道（notify-wps-collab）

> **变更**: notify-wps-collab（通知旁路新增外部 IM 渠道：WPS 协作应用机器人）
> **日期**: 2026-12-29
> **状态**: draft
> **来源**: 本 change 目录 `explore.md`（决策表 D1–D14、实测事实、§7 路线 D、§8 设计取舍、§10 凭证内置、§11 假 HTTP 与零真网硬约束）
> **性质**: **通知旁路的第二个真实渠道**——新 infra crate（`crates/infra/notify-channel`，实现投递缝）+ 新 user 维度模型（渠道配置）+ 四命令（get / save / test / authorize）+ 新前端视图与路由（`/settings` 系统设置页）+ 构建期凭证注入（CI）；**零改动**通知词表 / 事件投影 / 收件箱 / 前端通知门面 / `KNOWN_KEYS` 与 `config.schema.json`
> **不含**: `wps365-cli` 子进程；delegated 用户授权**作为发送身份**（发送恒走 app 身份；delegated 仅一次性取 open_id）；卡片消息与富媒体；群 / 部门 / 多接收者；`Warning` / `Info` / `Feedback` 外发；送达回执；接收用户回复（二期）；KSO-1 接口签名

## 问题

### 现状一：通知只落在应用内，用户不在场就收不到「变更完成 / 失败」

通知旁路（`desktop-notification-hub`）当前只有两个 sink：落库 sink（`infra/store`）与 in-app sink（壳层 broadcast → `Channel`）。用户离开应用窗口时，「变更完成 / 失败」两条终态通知只留在收件箱里，没有外部触达通道。用户要求：把这两条终态通知推到 **WPS 协作**（WPS 365 应用机器人），发给**当前用户本人**。

### 现状二：渠道缝已留白，但第二渠道从未到场

`desktop-notification-hub`「通知词表与扇出点」明文写死：首批恰两个 sink、无外部渠道 crate、无渠道配置键、无渠道注册表，「第二渠道到场时才裁决落点」。本次即该裁决点：需要新 crate、渠道配置模型、命令面与设置入口——四样都不存在。

### 现状三：前端没有系统设置页

路由表无 `/settings`；侧栏「系统工具」组恰三项（Agent 调试 / Agent 管理 / 数据库）；`views/` 下无设置视图。用户级（跨工作区）配置当前无页面承载。

### 外部事实与硬约束（explore §1 / §7 / §10 / §11）

- **发送链路已真机验证**（2026-12-28）：`client_credentials` 取应用 token → `POST /v7/messages/create`（`type: "text"`、`receiver.type = user`、open_id）成功返回 `code: 0`。
- **接收人取法 = 路线 D**（已裁决）：`GET /v7/users/current` 仅 delegated（app token 返回 `403000004`）→ 用**设备码流**一次性取「当前授权用户」的 open_id + `user_name`，token 用完即弃；发送仍走 app 身份（D1 不变）。设备码端点在线但无正式文档——scope 参数名 / 轮询是否带 `client_secret` / error 词表**尚未实测**。
- **凭证只能构建期注入**（D12）：应用凭证应用唯一、全用户共用 → 编入构建产物但不写入源码；源码零明文、设置页不填、全局库不存。
- **本地与测试不经过 WPS**（D13 / D14）：本地构建未注入凭证即关闸；**单元测试 MUST NOT 向 WPS 任何端点发真实请求**（假 HTTP trait 抽象，零新依赖）。
- **旁路不变量**（D11）：队列满丢弃留痕、5xx 有限重试、4xx 永久失败留痕、401 重取 token 重试一次。

## 提案

### 一 · 渠道落点与投递语义（新 crate `crates/infra/notify-channel`）

- **Sink**：实现 `notification::Sink`（同步、无返回、无 `Result`）；内部 `try_send` 容量 64 队列，满则丢弃 + 一行 `eprintln!`；单 worker FIFO；失败不外抛、不重发、不为自身失败再发通知。
- **只转终态**：仅 `kind = Event` 且 `level ∈ {Success, Error}` 入队；`Warning` / `Info` / `Feedback` 忽略（D5）。
- **worker**：读全局库渠道配置 → 未启用 / 接收人缺失 / 凭证未内置即静默丢弃 → 组消息（正文 ≤1024 字符截断）→ 应用 token（`client_credentials`，进程内缓存不落库）→ `POST /v7/messages/create`（`type: "text"` / `plain`）。
- **失败分类**：5xx 与网络层瞬态错误有限重试 3 次指数退避；4xx 永久失败仅留痕；401 重取 token 重试一次（D11）。
- **装配**：`NotificationBus::new(store)` 内恒装三条 sink——落库 → in-app → 渠道（内部 `tokio::sync::mpsc::channel(64)` → 渠道 sink，worker 经壳的 `tauri::async_runtime::spawn` 起）；`NotificationBus` 不加泛型，真实传输在壳侧具体化；crate 本体零 Tauri、零子进程；worker 退出随进程（不 flush 队列 / in-flight，不加关停握手）。
- **依赖方向**：`notify-channel → notification`（infra → core 合法先例）+ `notify-channel → store`（读渠道配置，先例 `agent-runtime → store`）；壳 `desktop-app → notify-channel`。

### 二 · 渠道配置与命令面（user 维度全局库 + 四命令）

- **`NotificationChannelRecord`**（全局库，`native_model` id = 21 / version = 1，`global_models()` + `MODEL_ENTRIES` + describe 三处同改）：`id` / `kind`（`wpsCollaboration`）/ `enabled` / `receiver_type`（`user`）/ `receiver_id`（open_id）/ `receiver_name`（可空，授权回显）/ `updated_at`；**无凭证字段**（D12 连带简化：无 secret 入库、无遮蔽 DTO、无密码框）。
- **命令面**（`commands/notifications/` 轨道，读写同组，`all_commands!` 尾部按序追加 + `bindings:export`）：

| 命令 | 形态 | 语义 |
|---|---|---|
| `notification_channel_get` | 读 | 返回渠道配置（未配置返回默认：`enabled = false`） |
| `notification_channel_save` | 写 | upsert 渠道配置（无凭证入参）；空 / 非法入参显式 `Err` |
| `notification_channel_test` | 写（async 网络 IO） | 以应用身份向已配置接收人发一条测试文本消息；失败 `Err` 带指引串 |
| `notification_channel_authorize` | 写（async 网络 IO，`on_event: Channel<DeviceAuthEvent>`） | 设备码流：发起授权 → 经 Channel 下发 `verificationUriComplete` / `userCode` / `expiresIn` → 轮询 token → 取当前用户 open_id + 姓名 → 返回 `{ receiverId, receiverName }` |

- **两条网络 IO 命令为 `pub async fn`**（留 tokio 运行时，同 `update_check` 口径，不落阻塞池）；**无凭证入参**（取内置常量，未内置显式 `Err`）。
- **失败语义映射**：后端把已知失败映射成指引串（inline 呈现，前端不解析错误码）：`invalid_client`（凭证无效 / 已重置 → 需新版本）、`400000003` / `invalid_scope`（权限未开通 / 未审批）、`403000001` / `ErrPrivileges`（企业套餐权益）、`no valid receiver`（可用范围不含接收人）、401（内部重取 token 一次）。
- **设备码授权形态取方案 A**（explore §8.2）：一条 async 命令 + `Channel<DeviceAuthEvent>`（先例 `create_change` 的 `Channel<CreateProgressEvent>`），不取 start + poll 两命令（违背仓内无定时轮询纪律）。

### 三 · 应用凭证构建期内置（D12）

- **唯一读点**：`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 只经 `option_env!` 读取，落 `crates/infra/notify-channel/src/credentials.rs`；源码 / 注释 / 测试 / 文档零真实 secret 字面。
- **CI 注入**：`.github/workflows/desktop-release.yml` 的 build job（Windows + macOS 两腿）env 加两枚 secret，并加**缺 secret 即失败的守卫步**（`[ -n "$WPS365_CLIENT_SECRET" ] || exit 1`）；不 echo env 值；secrets 只配 GitHub 仓库。
- **本地关闸**：本地构建未设 env ⇒ 凭证为 `None`（「未内置」）⇒ 授权 / 测试发送显式 `Err` 引导，worker 静默丢弃。
- **机密边界**：凭证不进全局库 / 不进设置页 / 不进日志 / 错误串 / `Debug`（手写遮蔽）；`WPS365_CLIENT_SECRET` 字面在产品源码（`*_test.rs` 排除）中只允许出现在 `credentials.rs` 一处（grep 型单测执法）。
- **残余风险留痕**：二进制内常量对持有安装包的人可读（客户端内嵌凭据固有性质）；由 scope 最小化（`kso.chat_message.readwrite` + `kso.user_base.read`）、可用范围限死本人、开放平台重置流程兜底。

### 四 · 系统设置页（`/settings`）

- 新路由 `/settings` + 侧栏「系统工具」组「系统设置」项（`nav-settings`）；视图落 `src/views/settings/`（目录型模块，`index.ts` 入口）。
- 「通知渠道 · WPS 协作」区：**内置凭证状态行**（已内置 / 未内置，非输入框）/ 接收人（「授权获取」→ 展示验证链接 + 用户码 + 打开系统浏览器 → 回填 open_id + 姓名；进行中按钮禁用）/ 启用开关 / 保存 / 测试发送；**失败 inline 不用 toast**；可折叠「前置准备」提示（应用凭证、权限申请、版本发布审批、可用范围、企业套餐权益、IP 白名单、接口签名未开启才可用）。
- 页面取数与授权不带 workspace root（user 维度配置）。
- 验证链接经既有 opener 能力打开——该能力既有「唯一调用点（`ExternalLink`）」约束随本变更 MODIFIED 为**两个登记调用点**（`ExternalLink` + 设置页授权区）。

### 五 · 测试与本地不经过 WPS（D13 / D14）

- **假 HTTP**：HTTP 传输边界抽象为哑管道 trait（只收发字节）；测试只注入脚本化 fake（FIFO 应答 + 请求记录，可造网络错误 / 延迟）；不起本地 mock 服务、不引 wiremock。
- **真实传输唯一实现**：reqwest 适配器是唯一出现 reqwest 类型的地方，测试代码 MUST NOT 构造它（无 live 开关）；静态扫描测试扫 `*_test.rs` 禁止真实客户端构造（URL 字面量断言允许）；不放 `#[ignore]` 真网测试。
- **三层测试**：协议层纯函数（零 IO）→ 业务层（假传输断言请求形状 / 响应解析）→ worker 层（假传输 + tokio 虚拟时间 `pause` / `advance`：FIFO、队列满丢弃、退避重试、401 重取 token）。
- **人工验证**：设备码全链路 / scope 审批 / 消息真发属人工步骤（记录在 design 验证步骤 / RELEASE.md），不进 `cargo test`。

### 六 · 明确不做（explore §3）

`wps365-cli` 子进程依赖；delegated 用户授权作为发送身份；卡片消息与富媒体；`config init` 一键注册应用；送达回执 / 阅读统计；群 / 部门 / 多接收者；deep link 注册；`Warning` / `Info` 外发；接收用户回复（二期，需先查证回调文档）。

### 七 · explore 未决项处置

| explore 条目 | 处置 |
|---|---|
| §4-1 接收人取法 A / B / C | 已裁决**路线 D**（delegated 设备码流一次性取 open_id） |
| §4-2 是否做「管理员前置准备」提示 | **放**：设置页可折叠「前置准备」块（explore §8.1 清单），错误面由后端映射指引串 |
| §8.2 device-flow 命令形态 | **方案 A**：一条 async 命令 + `Channel<DeviceAuthEvent>` |
| §8.3 NotificationBus 装配缝 | **方案 A**：`new(store)` 内恒装三条 sink（6 处调用点零改；既有 fixture 事件 level 为 `Warning` ⇒ 渠道过滤不入队，零噪音） |
| §8.2 设备码参数细节未实测 | 写入风险 R-1（design 前人工真机跑一次全链路） |
| 版本号（explore §6.3 记 0.8.22 → 0.8.23） | explore 读数陈旧：当前 `packages/desktop/package.json` 已是 `0.8.23`，落地按 +1 patch 为 **0.8.24** |

## 能力

**新增能力**：无（全部落在既有能力上）。

**修改的能力（7 个）**：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-notification-hub` | 修改 | MODIFIED「通知词表与扇出点」：渠道缝由「首批恰两个 sink / MUST NOT 预铺」改为「恰三处装配（落库 → in-app → 外部渠道）/ 仍不建注册表与配置键」，「第二渠道未预铺」Scenario 改写为「第二渠道到场、其余渠道不预铺」。ADDED ×5：外部 IM 渠道（WPS 协作）投递语义 / 应用凭证构建期内置与机密边界 / 通知渠道配置与命令面 / 系统设置页（通知渠道 · WPS 协作）/ 本地与测试不经过 WPS（假 HTTP 与零真网约束） |
| `desktop-page-routing` | 修改 | MODIFIED「路由表与 Router 选型」：路由表补 `/settings` + 一条 Scenario；MODIFIED「Sidebar 页面导航 NavLink 化」：「系统工具」组三项 → 四项（+ [系统设置]，`nav-settings`）+ 一条 Scenario + testid 稳定性 Scenario 随动 |
| `desktop-data-dimensions` | 修改 | ADDED「通知渠道配置归 user 维度」：`NotificationChannelRecord` 落全局库、不落 workspace 库、无凭证字段 |
| `desktop-workspace-store` | 修改 | MODIFIED「全局库与 workspace 库双库布局」：全局库模型组补 `NotificationChannelRecord`（正文 + 模型注册分组 / 数据分流 Scenario），新增「渠道配置模型维度隔离」Scenario |
| `desktop-app-shell` | 修改 | MODIFIED「Tauri command 轨道组织」：notifications 轨道补四条渠道命令（五条 → 九条）+ Scenario 随动；MODIFIED「外链打开插件与 capabilities 最小权限面」：opener 调用点由一处 → 两处登记（+ 设置页授权验证链接） |
| `desktop-crate-layout` | 修改 | ADDED「infra/notify-channel crate 落地登记与 api 边界首个成员」：落位 / 依赖面（`notification` + `store`；外部 reqwest / serde_json / tokio `time`）/ 零 Tauri 零子进程 / 唯一入边 `desktop-app → notify-channel` / **api 边界首个真实成员**（七类不增类，不预建 `infra/api`） |
| `desktop-release-pipeline` | 修改 | ADDED「WPS 应用凭证构建期注入（CI）」：build job 双腿注入两枚 secret + 缺 secret 即失败守卫 + 日志零泄漏 + 版本 bump 实例（0.8.23 → 0.8.24） |

**零 delta 的能力（出现 spec diff 即误改）**：

| 能力 | 理由 |
|---|---|
| `desktop-workspace-config` | 零新配置键：`KNOWN_KEYS` / `config.schema.json` 零 diff（渠道配置落全局库、凭证构建期内置） |
| `desktop-change-orchestration` | `RunUpdate` / `RunNotice` / 广播面与通知投影（`notify.rs`）零改动；渠道只消费已投影的 `Notification` |
| `desktop-change-flow-view` | 通知不是视图取数通道，例外面零变化 |
| `desktop-file-watch` | 划界原则只约束文件失效信号；`Channel<DeviceAuthEvent>` 是命令作用域流（同 `create_change` 先例），不属其管辖 |
| `desktop-db-inspector` | 自动表格零模型特定代码，新模型随全局库 scope 自动出现 |
| `desktop-standard-components` | 设置页只消费既有原语，标准组件零改动 |
| `desktop-ipc-type-bindings` | 「清单守卫随单 change 随动」已是通则（`bindings/mod_test.rs` 清单 + 尾部追加序在同一 change 内随动） |
| `desktop-ipc-runtime-guard` | 新命令自动进生成面，args 走既有 strict 校验 |
| `desktop-frontend-module-entry` | 新视图目录 `views/settings/` 按既有约定补 `index.ts` 入口（「目录 = 模块」通则已覆盖，无陈述需改） |
| `desktop-build-modes` | 构建模式判别与数据根三分零改动（凭证「未内置」只是构建期 env 有无，不构成第三态） |
| `repo-archi-model` | 该能力不冻结任何计数（读数归 `archi_graph` / `archi_drift` 现算）；模型字段纪律零变化 |

## 变更范围

**架构盘点（先于本段执行）**：explore 的 10 个代码锚点经 `archi_resolve` 一次取归属（`coverage.owned = 9` / `unowned = 1` / 无 `gaps`）：`crates/infra/store/src/model.rs`、`crates/infra/store/src/envelope.rs` → `Backend.Infra.Store`；`src-tauri/src/commands/notifications/mod.rs`、`src-tauri/src/main.rs`、`src-tauri/src/commands/mod.rs` → `Backend.Shell`；`crates/core/notification/src/lib.rs` → `Backend.Core.Notification`；`src/routes.tsx`、`src/components/app-sidebar.tsx` → `Desktop.Shell`；`src-tauri/Cargo.toml` → `Backend`（包根）；`.github/workflows/desktop-release.yml` **无归属元素**（发版流水线不在架构模型内，属既知模型缺口 → 记入风险 R-3，不新建元素）。两个新落点（`crates/infra/notify-channel/`、`src/views/settings/`）不在任何既有元素 `path` 内 → 显式标为**新增元素**（见下表）。一跳邻域确认：`Backend.Core.Notification`（新渠道的依赖目标）、`Desktop.Components.Ui` / `Desktop.GeneratedBindings`（设置页依赖目标，零改动）。

**本相位架构写面（拓扑定稿 + 登记预测 + 文档初稿）**：

- **新增元素 2**：`Backend.Infra.NotifyChannel`（`package`，父 `Backend.Infra`）、`Desktop.Views.Settings`（`module`，父 `Desktop.Views`）。
- **新增边 5**（`from` → `to`，方向为依赖方 → 被依赖方）：`Backend.Infra.NotifyChannel → Backend.Core.Notification`（实现投递缝）、`Backend.Infra.NotifyChannel → Backend.Infra.Store`（读全局库渠道配置）、`Backend.Shell → Backend.Infra.NotifyChannel`（装配渠道 sink 与 worker；渠道命令面调设备码授权 / 测试发送）、`Desktop.Views.Settings → Desktop.GeneratedBindings`、`Desktop.Views.Settings → Desktop.Components.Ui`。
- **文档初稿 2**：`Backend.Infra.NotifyChannel` 与 `Desktop.Views.Settings` 的模块文档（已按 `archi_detail` 派生路径落盘）。
- **待实现相位落盘边 1**：`Desktop.Shell → Desktop.Views.Settings`（路由表挂载设置视图）——源元素有代码、目标模块尚未落地，本相位落边即触发 `unfulfilledDeclaration`（`passed = false`），故延后到实现相位（`routes.tsx` import `views/settings` 入口时同批落边），见风险 R-2。
- **本相位不写协议文件 `.i.*`**；新 crate 的协议地址由 `entry` 派生（`src/lib.i.rs`），由下游契约相位落笔。`archi_check` 自查：`status = warnings` / `passed = true`；新增读数均为「先行声明中间态」已知项（`pathNotFound` ×2、`apiEntryMissing` ×2、`apiMissing` ×1、新元素 5 条 `unfulfilledDeclaration` 提示档），MUST NOT 在本相位补写。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.NotifyChannel`（**新增**，`kind = package`，父 `Backend.Infra`） | 新增：WPS 协作外部 IM 渠道 crate——投递缝实现、单 worker、协议层纯函数、HTTP 传输边界、构建期凭证常量 | `./packages/desktop/src-tauri/crates/infra/notify-channel/`（规划值） | 新增元素 + 新增出边 2：→ `Backend.Core.Notification`（实现投递缝并复用通知词表）、→ `Backend.Infra.Store`（读全局库渠道配置）；入边 1：`Backend.Shell → Backend.Infra.NotifyChannel` | 初稿（已写） | 新增接口面：渠道 sink / worker 启动 / 协议与业务函数（设备码授权、token、发送）/ 传输抽象 / 凭证常量（键名清单本相位留空，归下游契约相位；本相位不写协议文件 `.i.rs`） |
| `Backend.Shell` | 修改：渠道四命令落 notifications 轨道（`all_commands!` 追加）；`NotificationBus::new` 装配第三条 sink 并起 worker | `./packages/desktop/src-tauri/src/`（模型声明值） | 新增边 1：→ `Backend.Infra.NotifyChannel`（装配渠道 sink 与 worker；渠道命令面调设备码授权 / 测试发送）；既有 → `Backend.Core.Notification` / `Backend.Infra.Store` 边沿用 | 无（既有 `Shell.md` 在案，本相位不更新） | 新增命令 `notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`（+ 出线类型 `DeviceAuthEvent`、渠道配置 DTO）；不写协议文件 |
| `Backend.Infra.Store` | 修改：`NotificationChannelRecord` 入全局库（`global_models()` / `MODEL_ENTRIES` / describe / 读写方法） | `./packages/desktop/src-tauri/crates/infra/store/`（模型声明值） | 沿用（零新增元素、零新增 / 改动边） | 无（既有 `Store.md` 在案） | 新增类型 `NotificationChannelRecord` + store 读写方法（get / upsert）；不写协议文件 |
| `Backend.Core.Notification` | 沿用（零改动）：词表 / 投递缝 / 扇出点不变，新渠道是投递缝的第二实现 | `./packages/desktop/src-tauri/crates/core/notification/`（模型声明值） | 沿用（新增入边 `Backend.Infra.NotifyChannel → Backend.Core.Notification` 由对方文件声明） | 无（既有 `Notification.md` 在案） | 无（`Sink` 缝与 `Notification` 词表形状零变化）；不写协议文件 |
| `Desktop.Shell` | 修改：路由表加 `/settings`；侧栏「系统工具」组加「系统设置」项（`nav-settings`） | `./packages/desktop/src/app.tsx`、`./packages/desktop/src/routes.tsx`、`./packages/desktop/src/main.tsx`、`./packages/desktop/src/components/app-sidebar.tsx`、`./packages/desktop/src/components/notification-bell.tsx`（模型声明值） | 新增边 1（**待实现相位落盘**）：→ `Desktop.Views.Settings`（路由表挂载系统设置视图） | 无（既有 `Shell.md` 在案） | 无（前端视图无协议文件，`api = "none"` 沿用） |
| `Desktop.Views.Settings`（**新增**，`kind = module`，父 `Desktop.Views`） | 新增：系统设置页——凭证状态行 / 授权获取 / 启用开关 / 保存 / 测试发送 / 前置准备提示 | `./packages/desktop/src/views/settings/`（规划值） | 新增元素 + 新增出边 2：→ `Desktop.GeneratedBindings`（经生成的 IPC 绑定读写渠道配置与发起授权）、→ `Desktop.Components.Ui`（按钮与表单原语）；入边 1（待实现相位落盘）：`Desktop.Shell → Desktop.Views.Settings` | 初稿（已写） | 无（`api = "none"`：前端视图无对外协议面） |

（本节六个 FQN 是涉及的模块全集 = 各能力 spec `## Module Contract` 的模块集合。）

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Orchestration.Control` | 通知投影单点（`notify.rs`）与词表投影零改动：渠道只消费已投影的 `Notification`，不改白名单与文案 |
| `Backend.Core.Config` | 零新配置键：`KNOWN_KEYS` / `config.schema.json` 零 diff（渠道配置落全局库、凭证构建期内置） |
| `Desktop.Components.Ui` | 只被设置页消费，原语零改动 |
| `Desktop.GeneratedBindings` | 生成物（`bindings:export` 刷新），MUST NOT 手改 |

## 验收标准

- **AC-1 渠道投递语义**：仅 `kind = Event` 且 `level ∈ {Success, Error}` 入队（`Warning` / `Info` / `Feedback` 零发送）；队列容量 64 满则丢弃并留一行 `eprintln!`；渠道未启用 / 接收人缺失 / 凭证未内置时 worker 零请求、零报错；5xx 指数退避 3 次、401 重取 token 重试一次、其余 4xx 永久失败仅留痕；sinks 装配顺序为 落库 → in-app → 渠道；`notify-channel` 零 Tauri 依赖。
- **AC-2 凭证内置与机密边界**：`WPS365_CLIENT_SECRET` 字面在产品源码（排除 `*_test.rs`）中命中恰一处（`credentials.rs`）；全仓无真实 secret 字面；错误串 / 日志 / `Debug` 不含凭证；CI build job 双腿 env 注入两枚 secret 且缺 `WPS365_CLIENT_SECRET` 即失败；本地未设 env 时授权 / 测试发送显式 `Err` 引导、worker 静默丢弃。
- **AC-3 渠道配置与命令面**：`NotificationChannelRecord` 只出现在全局库（user 维度，`native_model(id = 21, version = 1)`），字段面无凭证字段；`notification_channel_get` / `notification_channel_save` 闭环（未配置返回默认 `enabled = false`）；`notification_channel_test` / `notification_channel_authorize` 无凭证入参、为 `pub async fn`（留 tokio 运行时，不落阻塞池）；已知失败（`invalid_client` / `invalid_scope` / `ErrPrivileges` / `no valid receiver`）映射为指引串且不含凭证。
- **AC-4 设备码授权**：`notification_channel_authorize` 先经 `on_event: Channel<DeviceAuthEvent>` 下发含验证链接与用户码的事件，轮询成功后返回 `{ receiverId, receiverName }`；用户 token 用完即弃、不落库；授权进行中设置页按钮禁用。
- **AC-5 系统设置页**：路由 `/settings` 壳态可达、欢迎态不可达；侧栏「系统工具」组四项含 `data-testid="nav-settings"`（`/settings` 使 active）；页内含内置凭证状态行（非输入框）/ 接收人授权获取 / 启用开关 / 保存 / 测试发送 / 可折叠前置准备提示；失败 inline 零 toast；页面取数与授权不带 workspace root；opener 调用点恰两处（`ExternalLink` + 设置页授权区）。
- **AC-6 本地与测试零真网**：全量 `cargo test` 在断网 / `--offline` 下全绿；`*_test.rs` 零真实客户端构造（静态扫描守卫）；无 wiremock、无本地 mock 服务、无 `#[ignore]` 真网测试；退避 sleep 用 tokio 虚拟时间；假传输覆盖 `authorization_pending` ×N → `access_token`、5xx 重试、401 重取 token。
- **AC-7 出线面与命令清单随动**：`all_commands!` 尾部按登记序追加四条（既有五条零位移）；`bindings:export` 生成物含四命令 typed 包装与 `DeviceAuthEvent` 等出线类型；`bindings/mod_test.rs` 命令 / DTO 清单与尾部追加序同 change 随动；`pnpm check` 四段全绿。
- **AC-8 路由与侧栏规格随动**：路由表含 `/settings`；`app-sidebar` 系统工具组断言随四项同改；既有 testid（`nav-changes` / `nav-agent` / `nav-agents` / `nav-db` 等）语义不变。
- **AC-9 架构模型**：拓扑落盘 = 2 新元素（`Backend.Infra.NotifyChannel` package / `Desktop.Views.Settings` module）+ 5 新边；2 份模块文档初稿在场；`archi_check` `passed = true`（新增读数仅「先行声明中间态」warn：`pathNotFound` ×2、`apiEntryMissing` ×2、`apiMissing` ×1、5 条 `unfulfilledDeclaration` 提示档）；`Desktop.Shell → Desktop.Views.Settings` 边在实现相位补落；本相位零 `.i.*` 写入。
- **AC-10 分层与边界**：`notify-channel` workspace 内依赖恰为 `notification` + `store`；壳含 `notify-channel = { workspace = true }`（带用途注释）；无 Tauri、无 `config` / `workflow` / `orchestration`、无子进程；`infra/` 成员 = 既有六者 + `notify-channel`，无 `infra/api`；reqwest 提为 workspace 直接依赖取锁内既有版本（`Cargo.lock` 净新增包数为 0）。
- **AC-11 版本与范围纪律**：`packages/desktop/package.json` patch +1（落地时相对 HEAD 现 `0.8.23` → `0.8.24`）；`tauri.conf.json` 仍引用 `../package.json`；`src-tauri/Cargo.toml` crate 版本行不随动；`openspec/specs/` 下除本变更 7 份 delta 外零 diff。
- **AC-12 零 delta 面**：`KNOWN_KEYS` / `config.schema.json` 零 diff；`RunUpdate` / `RunNotice` 线面与 `notify.rs` 投影零 diff；`NotificationRecord` 收件箱读面与 `src/lib/notify.ts` 门面零 diff；`crates/core/notification` 零 diff。

## 风险

- **R-1 设备码流细节未实测（explore §7.2 / §8.2 / §11.2）**：`POST /oauth2/device/authorize` 的 scope 参数名、轮询 token 是否必须带 `client_secret`、`interval` 缺省值、失败 error 词表（`authorization_pending` / `slow_down` 等）均未实测；`kso.user_base.read`（user 类型）尚需后台申请 + 审批。**处置**：design 前人工真机跑一次全链路（非单元测试，D14）；接口若与推演不符，改动限于协议层 / api 层与假脚本，不影响拓扑与配置模型。
- **R-2 `Desktop.Shell → Desktop.Views.Settings` 边本相位未落盘**：源元素 `Desktop.Shell` 有代码而目标模块尚未落地，落边即触发 `unfulfilledDeclaration`（`passed = false`）。**处置**：实现相位在 `routes.tsx` import 设置视图入口时同批落边；在此之前设置页无入边属预期。
- **R-3 模型未覆盖的锚点**：`.github/workflows/desktop-release.yml` 无归属元素（发版流水线不在架构模型内）。**处置**：不新建元素；CI 改动只记入 `desktop-release-pipeline` 能力与 `desktop-notification-hub`「应用凭证构建期内置与机密边界」。
- **R-4 凭证可被从安装包提取（explore §10.4，已接受）**：`option_env!` 编入二进制 `.rdata` 明文常量，任何持有安装包的人可读；「不写入源码」只挡源码泄露一档。**处置**：scope 最小化 + 可用范围限死本人 + 开放平台重置流程；spec 已留痕。
- **R-5 `NotificationBus::new(store)` 装配缝与既有测试**：6 处调用（`main.rs` 1 + `commands/notifications/mod_test.rs` 2 + `commands/change_flow/mod_test.rs` 3）。方案 A（`new` 内恒装三条 sink）保调用点零改；既有测试 fixture 的 event level 为 `Warning` ⇒ 渠道过滤不入队（零噪音），worker 空闲挂起、bus drop（tx 断）即退出。若 design 选 B（双构造）或 C（注入 sinks），调用点改动面随之扩大。
- **R-6 `notify-channel → store` 边是拓扑定稿的预测**：worker 读全局库渠道配置走直接依赖 `store`（explore §8.3 方案 A 的 `run_worker(rx, Arc::clone(&store))`）。若 design 改为壳侧注入「配置读取」闭包，该边须在 design 相位撤回（登记字段调整）。
- **R-7 依赖特性面**：reqwest 提为 workspace 直接依赖（锁内既有 0.12.28，`native-tls` / `charset` / `http2` / `system-proxy` 已开），无需 `json` / `form` 特性；`tokio` 在 notify-channel 自加 `time` 特性（`sync` 已含 mpsc）；表单编码用 `serde_urlencoded` 或手拼。**处置**：`Cargo.lock` 净新增包数须为 0；若偏离按回退序收紧。
- **R-8 设备码长轮询的收敛语义**：`notification_channel_authorize` 在 async 命令内循环轮询（设备码 10 分钟过期）；前端丢弃 future 时轮询须按 `expires_in` 自行截止（不留悬挂任务）。**处置**：由 design 定夺截止与取消形态并落测试（虚拟时间）。
- **R-9 既有侧栏测试断言随动**：`app-sidebar` 对系统工具组有严格断言（含组内项与「页面组不含」），加 `nav-settings` 需同改断言与 `desktop-page-routing` 规格。**处置**：测试由 test-design 章节定义，本相位不列测试文件。
- **R-10 版本号读数**：explore §6.3 记「0.8.22 → 0.8.23」为陈旧读数；当前 `packages/desktop/package.json` 为 `0.8.23`，落地按 +1 patch 为 `0.8.24`。
- **R-11 前置准备提示为文案面**：可折叠块内容随实现落，不设接口与测试挂钩（`data-testid` 由 design 定）。
- **R-12 真网路径无自动化覆盖**：设备码全链路、scope 审批、`messages/create` 真发属人工步骤（记录在 design 验证步骤 / RELEASE.md）；自动化测试只覆盖假传输路径（D14）。
- **R-13 模型计数不冻结**：`repo-archi-model` 不持任何读数（读数归 `archi_graph` / `archi_drift` 现算），本变更不改写任何计数文本。
