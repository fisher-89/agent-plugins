## MODIFIED Requirements

### Requirement: 通知词表与扇出点

后端 SHALL 以独立 core crate（`crates/core/notification`）承载通知词表与扇出点，且该 crate MUST 只依赖 `serde` / `specta`（MUST NOT 依赖 workspace 内任何其它 crate、MUST NOT 依赖 `tauri` / `tokio` / `native_db`）：

- **两 kind**：`NotificationKind::Event`（后端事件）与 `NotificationKind::Feedback`（前端动作反馈）——同一模型两用途，MUST NOT 拆两张表。
- **四 level**：`NotificationLevel::{Info, Success, Warning, Error}`——逐档对位 sonner 的四档呈现，MUST NOT 引入第五档或与 level 正交的 `silent` 类字段。
- **载荷**：`Notification { id, kind, level, message, body: Option<String>, root: Option<String>, source_ref: Option<String>, created_at: i64 }`。`id` 是通知的稳定标识（事件为幂等串，反馈为前端铸造的 UUID）；`root` 是工作区归属字符串（记录自带归属，MUST NOT 依赖跨库 join）；`source_ref` 是触发源的引用（事件为 change id）。**读状态 `read_at` MUST NOT 进载荷**——它是收件箱记录面的字段，投递面是「不可变的一条内容」。
- **出线形态**：`Notification` SHALL 全量出线（`Channel<Notification>` 与命令返回同型），MUST NOT 降位为 kind-only 信号——通知是**内容本身**，与 `RunNotice`（「状态已变、请重查」的失效信号）语义不同。
- **Sink 缝**：`trait Sink { fn deliver(&self, n: &Notification); }` SHALL 为同步、无返回值、非 `async`、无 `Result`——重试 / 退避 / 批量 / 排队全部归 sink 内部，core 侧不 await。
- **扇出点**：`Hub { sinks: Vec<Arc<dyn Sink + Send + Sync>> }` 的 `publish(&self, n: &Notification)` SHALL 顺序遍历全部 sink 各投递一次。
- **三条不变量 SHALL 写在 crate doc 而不靠调用方自觉**：① 一个 sink 失败 MUST NOT 影响其他 sink，MUST NOT 让业务动作失败（通知是旁路）；② 通知 MUST NOT 为自己的失败再发通知（递归禁止）；③ core 只保证「投递一次」，重试 / 退避 / 批量归 sink 内部，同一 sink 内 FIFO、跨 sink 不保证顺序。
- **渠道缝与第二渠道到场**：sink 装配 SHALL 恰三处 —— 落库 sink（驻 `infra/store`）、in-app sink（驻壳，broadcast → `Channel`）、外部 IM 渠道 sink（WPS 协作，驻 `crates/infra/notify-channel`，见「外部 IM 渠道（WPS 协作）投递语义」）；装配顺序 SHALL 为 落库 → in-app → 外部渠道。本能力 MUST NOT 建通用渠道注册表、MUST NOT 引入渠道开关配置键（`KNOWN_KEYS` / `config.schema.json` 零新键）；写文件 / 其他应用 CLI 两渠道 MUST NOT 预铺。

#### Scenario: 一 sink 失败不影响其他 sink

- **WHEN** 装配两个 sink 并让第一个在 `deliver` 中 panic 或以「失败」收场（落库 sink 的 `Err` 路径），随后 `publish` 一条通知
- **THEN** 第二个 sink 仍收到恰一次投递，`publish` 本身不返回错误、不 panic、不重投；业务调用方的返回值与状态零变化

#### Scenario: core 侧零基础设施依赖

- **WHEN** 审查 `crates/core/notification` 的 `Cargo.toml` 与源码
- **THEN** 依赖面只有 `serde` / `specta`（及其 derive），无 `tauri` / `tokio` / `native_db` / 其它 workspace 内部包；源码无 `spawn`、无 `async fn deliver`、无 `Result` 返回的投递面

#### Scenario: 第二渠道到场、其余渠道不预铺

- **WHEN** 检索 `crates/infra/` 与 `crates/core/` 的 crate 清单、`KNOWN_KEYS` 与 `config.schema.json`
- **THEN** 存在且仅存在一个外部渠道 crate（`crates/infra/notify-channel`，WPS 协作）；无 file / cli 渠道实现、无通用渠道注册表、无渠道开关配置键；sink 装配点恰三处（store 落库 / 壳 in-app / 渠道 sink）

#### Scenario: 通知载荷全量出线

- **WHEN** 对一条通知经 `Channel<Notification>` 出线并在前端读其字段
- **THEN** `id` / `kind` / `level` / `message` / `body` / `root` / `source_ref` / `created_at` 逐字段在场且语义与后端一致；`read_at` 不在出线类型中（若出现在生成的 `Notification` 类型上即违本条）

## ADDED Requirements

### Requirement: 外部 IM 渠道（WPS 协作）投递语义

桌面端 SHALL 以新 infra crate `crates/infra/notify-channel` 实现通知扇出点的外部 IM 渠道（WPS 协作）：以**企业自建应用身份（应用机器人）**把「变更完成 / 失败」两条通知以**文本消息**发给**当前用户本人**（`receiver_type = user`，open_id）。

- **Sink 形态**：实现通知投递缝（同步、无返回、无 `Result`）；内部有界队列容量 64，满则丢弃并留一行 `eprintln!`；单 worker FIFO；失败不外抛、不重发通知、不为自身失败再发通知（旁路不变量）。
- **只转终态**：仅 `kind = Event` 且 `level ∈ {Success, Error}` 的通知入队；`Warning`（等待回答 / 确认）、`Info`（已停止）、`Feedback` 一律忽略。
- **worker 链路**：读全局库渠道配置 → 未启用 / 接收人缺失 / 凭证未内置即静默丢弃 → 组消息（正文按 1024 字符截断）→ 以应用 token（`client_credentials`，进程内缓存、不落库）调 `POST /v7/messages/create`（`type: "text"`、`plain`）。
- **失败分类**：5xx 与网络层瞬态错误有限重试 3 次指数退避；4xx 永久失败仅留痕；401 重取 token 重试一次；错误串 MUST NOT 拼接凭证。
- **装配**：壳层通知扇出点 SHALL 在落库 sink 与 in-app sink 之后追加渠道 sink（内部通道 → 渠道 sink，worker 经壳的异步运行时起）；装配顺序 MUST NOT 颠倒（落库 → in-app → 外部渠道）；crate 本体 MUST NOT 依赖 Tauri（spawn 由壳侧做）；worker 退出随进程（不 flush 队列与在飞请求，不加关停握手）。
- **凭证与 token**：应用凭证为构建期注入的内置常量（见「应用凭证构建期内置与机密边界」）；access token 不落库；设备码流的用户 token 用完即弃。

#### Scenario: 只转终态

- **WHEN** 对 `Success` / `Error` 的 `Event`、`Warning` / `Info` 的 `Event` 与 `Feedback` 各投递一次
- **THEN** 仅 `Success` / `Error` 的 `Event` 入队并触发发送；其余三类零入队、零发送

#### Scenario: 队列满丢弃留痕

- **WHEN** 队列已满（容量 64）时再投递一条通知
- **THEN** 该条被丢弃并留一行 `eprintln!`；投递面不阻塞、不重试、不 panic

#### Scenario: 未就绪静默丢弃

- **WHEN** 渠道未启用 / 接收人缺失 / 凭证未内置（本地构建）
- **THEN** worker 不发起任何 HTTP 请求、不报错、不落库

#### Scenario: 重试与 401 语义

- **WHEN** 发送返回 5xx（连续三次）/ 401（一次）/ 其余 4xx
- **THEN** 5xx 按指数退避重试 3 次后放弃；401 重取 token 后重试一次；其余 4xx 永久失败仅留痕、不再重试

#### Scenario: 装配顺序不可颠倒

- **WHEN** 审查通知扇出点装配代码
- **THEN** sinks 顺序为 落库 → in-app → 渠道；渠道 sink 只入队不阻塞前两个 sink；crate 本体零 Tauri 依赖

### Requirement: 应用凭证构建期内置与机密边界

WPS 应用凭证（`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`）SHALL 为**构建期注入的内置常量**，且遵守最小机密边界：

- **唯一读点**：两枚环境变量 SHALL 只经构建期环境读取（`option_env!`）且落 `crates/infra/notify-channel/src/credentials.rs` 唯一一处；源码 / 注释 / 测试 / 文档 MUST NOT 出现真实凭证字面。
- **不落库、不入口、不落日志**：凭证 MUST NOT 进全局库 / workspace 库、MUST NOT 进设置页输入框、MUST NOT 进日志 / 错误串 / `Debug` 输出（凭证载体不 derive `Debug`，手写遮蔽）。
- **CI 注入**：`.github/workflows/desktop-release.yml` 的 build job（Windows + macOS 两腿）SHALL 从 GitHub Actions secrets 注入 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`，并加缺 secret 即失败的守卫步（`[ -n "$WPS365_CLIENT_SECRET" ] || exit 1`）；CI 日志 MUST NOT echo env 值。
- **本地关闸**：本地构建未设 env ⇒ 凭证为 `None`（「未内置」）⇒ 授权 / 测试发送显式 `Err` 引导，worker 静默丢弃（本地不经过 WPS）。
- **源码护栏**：`WPS365_CLIENT_SECRET` 字面在产品源码（`*_test.rs` 排除）中只允许出现在 `credentials.rs` 一处（grep 型单测执法）。
- **残余风险留痕**：二进制内常量对持有安装包的人可读（客户端内嵌凭据的固有性质）；由 scope 最小化（`kso.chat_message.readwrite` + `kso.user_base.read`）、可用范围限死本人、开放平台重置流程兜底。

#### Scenario: 源码零明文且读点唯一

- **WHEN** 扫描产品源码（排除 `*_test.rs`）中的 `WPS365_CLIENT_SECRET` 字面
- **THEN** 命中恰一处（`crates/infra/notify-channel/src/credentials.rs`）；全仓无真实 secret 字面

#### Scenario: 凭证不进日志与错误串

- **WHEN** 触发授权 / 测试发送 / 发送失败
- **THEN** 错误串、日志输出与 `Debug` 渲染均不含凭证原文（遮蔽为固定串）

#### Scenario: CI 缺 secret 即失败

- **WHEN** build job 未配置 `WPS365_CLIENT_SECRET`
- **THEN** 守卫步失败，构建中止、不发版

#### Scenario: 本地未内置显式失败

- **WHEN** 本地构建（未设 env）调用授权或测试发送
- **THEN** 返回显式 `Err` 引导（设 env 再构建或装正式版）；worker 静默丢弃

### Requirement: 通知渠道配置与命令面

后端 SHALL 以 user 维度模型 `NotificationChannelRecord` 持久化通知渠道配置，并在通知命令轨道提供渠道命令面：

- **记录**：`NotificationChannelRecord` SHALL 归 **user 维度**全局库（`global_models()` + `MODEL_ENTRIES` + `describe` 字段说明三处同改；`native_model` 新 id = 21 / version = 1），字段 `id` / `kind`（`wpsCollaboration`）/ `enabled` / `receiver_type`（`user`）/ `receiver_id`（open_id）/ `receiver_name`（可空，授权回显）/ `updated_at`；**无凭证字段**；access token 不落库。
- **命令面**（`commands/notifications/` 轨道，读写同组；`all_commands!` 尾部按登记序追加 + `bindings:export`）：

| 命令 | 形态 | 语义 |
|---|---|---|
| `notification_channel_get` | 读 | 返回渠道配置（未配置时返回默认：`enabled = false`） |
| `notification_channel_save` | 写 | upsert 渠道配置（无凭证入参）；空 / 非法入参显式 `Err` |
| `notification_channel_test` | 写（async 网络 IO） | 以应用身份向已配置接收人发送一条测试文本消息；失败 `Err` 带指引串 |
| `notification_channel_authorize` | 写（async 网络 IO，`on_event: Channel<DeviceAuthEvent>`） | 设备码流：发起授权 → 经 Channel 下发 `verificationUriComplete` / `userCode` / `expiresIn` → 轮询 token → 取当前用户 open_id 与姓名 → 返回 `{ receiverId, receiverName }`；用户 token 用完即弃、不落库 |

- **无凭证入参**：`notification_channel_test` / `notification_channel_authorize` MUST NOT 接收凭证入参（取构建期内置常量）；未内置凭证显式 `Err`。
- **异步形态**：两条网络 IO 命令 SHALL 为 `pub async fn`（留 tokio 运行时，同 `update_check` 口径），MUST NOT 落阻塞池。
- **失败语义映射**：后端 SHALL 把已知失败语义映射成指引串（inline 呈现，前端不解析错误码）：`invalid_client`（凭证无效 / 已重置 → 需新版本）、`400000003` / `invalid_scope`（权限未开通 / 未审批）、`403000001` / `ErrPrivileges`（企业套餐权益）、`no valid receiver`（可用范围不含接收人）、401（内部重取 token 一次）。
- **设备码授权细节待人工实测**：scope 参数名 / 轮询是否带 `client_secret` / 失败 error 词表尚未实测（设计前人工真机跑一次全链路，非单元测试）。

#### Scenario: 渠道配置归全局库且无凭证字段

- **WHEN** 写入渠道配置后分别以全局库与 workspace 库 scope 查看模型清单与记录
- **THEN** 记录只在全局库出现；字段面不含任何凭证字段；db 查看器零模型特定代码即可列出该表与字段说明

#### Scenario: 保存与读取闭环

- **WHEN** `notification_channel_save` 后调 `notification_channel_get`
- **THEN** 字段逐值一致；未配置时 `notification_channel_get` 返回默认（`enabled = false`）

#### Scenario: 渠道命令无凭证入参

- **WHEN** 检查 `notification_channel_authorize` / `notification_channel_test` 签名
- **THEN** 无凭证入参；未内置凭证时显式 `Err`

#### Scenario: 已知失败映射指引串

- **WHEN** 测试发送收到 `no valid receiver` 或 `invalid_scope`
- **THEN** `Err` 文案含对应指引（可用范围 / 权限审批），不含凭证原文

#### Scenario: 授权事件流

- **WHEN** 调用 `notification_channel_authorize`
- **THEN** 先经 `on_event` 收到含验证链接与用户码的事件，轮询成功后返回 `{ receiverId, receiverName }`；用户 token 不落库

### Requirement: 系统设置页（通知渠道 · WPS 协作）

前端 SHALL 新增系统设置页承载通知渠道配置：

- **路由与入口**：新增路由 `/settings`（壳态可达、欢迎态不可达）+ 侧栏「系统工具」组「系统设置」项（`data-testid="nav-settings"`）；视图落 `src/views/settings/`（目录型模块，须 `index.ts` 入口，路由表经入口 import）。
- **页面内容**：「通知渠道 · WPS 协作」区 SHALL 含：**内置凭证状态行**（已内置 / 未内置，非输入框）/ 接收人（「授权获取」按钮 → 展示验证链接 + 用户码 + 打开系统浏览器 → 授权成功回填 open_id 与姓名）/ 启用开关 / 保存 / 测试发送；授权进行中按钮禁用（busy 闸）。
- **失败 inline**：保存 / 授权 / 测试失败 SHALL 在区内 inline 呈现（不用 toast）；后端已映射指引串，前端 MUST NOT 解析错误码。
- **前置准备提示**：可折叠块列出管理员侧前置步骤（应用凭证、权限申请、版本发布审批、可用范围、企业套餐权益、IP 白名单、接口签名未开启才可用）。
- **不依赖当前根**：页面取数与授权 MUST NOT 携带 workspace root（user 维度配置）。
- **外链打开**：授权验证链接经既有 opener 能力打开（调用点登记见 desktop-app-shell「外链打开插件与 capabilities 最小权限面」）。

#### Scenario: 设置页呈现与交互

- **WHEN** 壳态进入 `/settings`
- **THEN** 呈现「通知渠道 · WPS 协作」区（凭证状态行 / 接收人 / 启用开关 / 保存 / 测试发送 / 前置准备提示），无凭证输入框；侧栏 `nav-settings` active

#### Scenario: 授权回填不落库

- **WHEN** 用户点击「授权获取」并在浏览器完成授权
- **THEN** 页面展示验证链接与用户码并打开浏览器，成功后回填接收人 open_id 与姓名；授权命令本身不写库（落库仍走保存）

#### Scenario: 失败 inline 不用 toast

- **WHEN** 保存 / 测试发送 / 授权任一失败
- **THEN** 对应失败信息 inline 呈现在区内（含后端映射的指引串），零 toast

#### Scenario: 授权进行中禁用按钮

- **WHEN** 一次授权请求在飞
- **THEN** 「授权获取」按钮禁用，完成后恢复

### Requirement: 本地与测试不经过 WPS（假 HTTP 与零真网约束）

渠道的 HTTP 传输边界 SHALL 可注入假实现，且测试与本地构建 MUST NOT 触碰 WPS：

- **本地关闸**：本地构建未内置凭证 ⇒ 不经过 WPS（见「应用凭证构建期内置与机密边界」）；本地要演示须手动设 env 再构建。
- **测试零真实 WPS 调用（硬约束）**：任何 `cargo test` / `vp test` 用例 MUST NOT 向 `openapi.wps.cn`（或任何 WPS 端点）发起真实 HTTP 请求；测试 MUST NOT 依赖网络或真凭证（`cargo test --offline` 亦全绿）。
- **假 HTTP 形态**：HTTP 传输边界 SHALL 为抽象哑管道（只收发字节：method / url / headers / body → status + body，另有网络层错误面）；测试 SHALL 只注入脚本化 fake（FIFO 应答 + 请求记录，可造网络错误与延迟），MUST NOT 起本地 mock HTTP 服务、MUST NOT 引入 wiremock。
- **真实传输唯一实现**：reqwest 适配器 SHALL 是唯一真实传输实现与唯一出现 reqwest 类型的地方；测试代码 MUST NOT 构造它（无测试放行开关、无 live feature 开关）。
- **静态守卫**：SHALL 有一条静态扫描测试（扫 `*_test.rs`），不得出现真实传输实现构造 / `reqwest::Client` / `reqwest::get` 等真实客户端（URL 字面量允许出现在断言里）；MUST NOT 放 `#[ignore]` 真网测试。
- **分层**：协议层纯函数（拼 URL / 表单 / JSON、响应解析、错误分类）零 IO 纯单测；业务层吃假传输断言请求形状与响应解析；worker 层用假传输 + tokio 虚拟时间（`pause` / `advance`）覆盖 FIFO、队列满丢弃、退避重试、401 重取 token。
- **人工验证**：设备码全链路 / scope 审批 / 消息真发属人工步骤（记录在 design 验证步骤 / RELEASE.md），不进 `cargo test`。

#### Scenario: 测试零真网

- **WHEN** 运行全量 `cargo test`（断网 / `--offline`）
- **THEN** 全绿；测试代码不构造真实传输实现、无任何真实网络请求

#### Scenario: 静态守卫扫描

- **WHEN** 扫描 `*_test.rs` 中的真实客户端构造
- **THEN** 零命中（`https://openapi.wps.cn/...` 一类 URL 字面量断言不算违例）

#### Scenario: 假传输驱动状态机

- **WHEN** fake 脚本编排 `authorization_pending` ×N → `access_token`、5xx → 重试、401 → 重取 token
- **THEN** 状态机分支全部可达，断言请求 URL / 头 / 体与响应解析结果

#### Scenario: 虚拟时间退避

- **WHEN** 5xx 重试测试运行
- **THEN** 用 tokio 虚拟时间推进退避 sleep，不真实等待

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.NotifyChannel` | `packages/desktop/src-tauri/crates/infra/notify-channel/` | 新 crate（package）：实现通知投递缝（渠道 sink）+ 单 worker + 协议层纯函数 + HTTP 传输边界 + 构建期凭证常量；只转 `kind = Event` 且 `level ∈ {Success, Error}`；5xx 3 次退避 / 4xx 永久 / 401 重取一次；队列 64 满则丢弃留痕；零 Tauri 依赖 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/mod.rs`、`src/commands/mod.rs`、`src/main.rs` | 渠道命令面四命令（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`）落 notifications 轨道；`NotificationBus::new` 装配三条 sink（落库 → in-app → 渠道）并起 worker；`all_commands!` 尾部追加；两条网络 IO 命令 `pub async fn` |
| `Backend.Infra.Store` | `packages/desktop/src-tauri/crates/infra/store/src/model.rs`、`store.rs`、`envelope.rs` | `NotificationChannelRecord`（user 维度全局库，`native_model(id = 21, version = 1)`，无凭证字段）；`global_models()` + `MODEL_ENTRIES` + 读写方法（get / upsert） |
| `Backend.Core.Notification` | `packages/desktop/src-tauri/crates/core/notification/` | 零改动：词表 / 投递缝 / 扇出点不变；新渠道是投递缝的第二实现 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/` | 新视图（module，`index.ts` 入口）：凭证状态行 / 授权获取 / 启用开关 / 保存 / 测试发送 / 前置准备提示；失败 inline；不依赖当前根 |
| `Desktop.Shell` | `packages/desktop/src/routes.tsx`、`packages/desktop/src/components/app-sidebar.tsx` | 路由表加 `/settings`；侧栏「系统工具」组加「系统设置」项（`data-testid="nav-settings"`） |
