# 实现任务: notify-wps-collab

> 顺序即依赖：每个阶段只依赖前面已完成的阶段。协议 / 模块文档已在 design 相位落盘（契约先行，见 `design.md` 起手块）；模型登记名字面（`relation.apis` / `relation.types` 四边）与 `Desktop.Shell → Desktop.Views.Settings` 边已由 design 相位登记定稿轮落盘（D-18 修订）——本清单不再重写这几份，只在阶段 9 做对账。
> 测试文件与断言随动归 test-design 与实现相位（`design.md` D-20）；本清单只含「测试面交接（非测试执行）」同步项，不设测试编写 / 执行任务。
> 变更清单登记补全（D-10 回溯修订，design 相位）：新测试文件落点（`crates/infra/notify-channel/src/*_test.rs` 7 份、`packages/desktop/src/views/settings/**/*.test.ts(x)` 4 份、`crates/infra/store/src/lib_test.rs`、`packages/desktop/src/main.test.tsx`）、`Desktop.Views.Settings` 契约资产（`Settings.md` / `Settings.toml`）与 `### 无归属` 的 `Settings.toml` 已入册（见 `design.md` D-21；阶段 10 对账项）。
> 回溯补登（D-22，design 相位）：① `Backend.Shell` 修改文件表补登 `packages/desktop/src-tauri/src/commands/db/mod_test.rs`（`db_models` 全局清单 user 四 → 五行随动）——阶段 10 测试面交接清单同步补该文件，阶段 11 已列；② 阶段 11 第一项（三份 formatting-only 文件 `git restore` 落净）改回未完成 `[ ]`（工作区实测三份改动仍在盘，供 implement 重跑时还原；implement 重跑已执行 `git restore` 并以 `git status` / `git diff` 复核落净，该项如实勾选 `[x]`）。
> 回溯补登 2（D-23，design 相位）：`### 无归属` 补登三份需随动的既有测试——`packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs`（Store 新增全局模型 `notification_channel` 后 `db_tables` 17 → 18 行、user 4 → 5 行；归属 `Backend.Infra.AgentRuntime` 不在六组）与 `packages/desktop/src/lib/ipc.test.ts`（生成绑定含合法 `enabled` 字段，零 `enabled` 断言须收窄到 `archiApiCheck` DTO）；阶段 10 测试面交接清单同步补三份文件，阶段 11 增未完成随动项（`[ ]`）；下游 test-design / test-gen 遗留记入 `design.md` Q-9（不越权改）。

## 阶段 1 · 依赖面与新 crate 骨架

- [x] `packages/desktop/src-tauri/Cargo.toml`：`[workspace] members` 增 `"crates/infra/notify-channel"`；`[workspace.dependencies]` 增 `notify-channel = { path = "crates/infra/notify-channel" }`、`reqwest = "0.12"`、`serde_urlencoded = "0.7"`；`[dependencies]` 增 `notify-channel = { workspace = true }`（带用途注释：壳装配渠道 sink / worker 与渠道命令面调用）。crate `version` 行与 `tauri.conf.json` 不动（AC-11）。
- [x] 新建 `packages/desktop/src-tauri/crates/infra/notify-channel/Cargo.toml`：`name = "notify-channel"`、`edition = "2021"`；`[dependencies]` = `notification` + `store`（workspace 内恰两条）+ `reqwest` / `serde_json` / `serde_urlencoded` / `tokio = { workspace = true, features = ["time"] }`；`[dev-dependencies]` = `tokio`（`rt` / `macros` / `test-util`）+ `tempfile`。
- [x] 新建 `crates/infra/notify-channel/src/lib.rs`：模块声明 `credentials` / `transport` / `reqwest_transport` / `protocol` / `api` / `sink` / `worker` + 公共面再导出（`Credentials` / `builtin_credentials` / `HttpRequest` / `HttpResponse` / `TransportError` / `HttpTransport` / `ReqwestTransport` / `ChannelSink` / `channel_sink` / `DeviceCode` / `ReceiverInfo` / `ChannelError` / `request_device_code` / `poll_device_authorization` / `send_test_message` / `run_worker`）；crate doc 写三条不变量与「零 Tauri / 零子进程 / 零配置」边界。协议文件 `src/lib.i.rs` 已在盘（design 相位落盘），本阶段不重写。
- [x] 解析锁面：`cargo metadata --offline`（或 `cargo check -p notify-channel`）确认 `Cargo.lock` 净新增包数为 0（`reqwest` 0.12.28 / `serde_urlencoded` 0.7.1 锁内既有）；`Cargo.lock` 的变更仅为新增 member 与依赖边（AC-10）。

## 阶段 2 · 凭证、传输边界与协议层纯函数

- [x] `src/credentials.rs`：两枚**私有** `option_env!` 常量（应用 ID / App Secret，`WPS365_CLIENT_SECRET` 字面只此一处，模块 doc / 注释不重复该字面）；`pub fn builtin_credentials() -> Option<Credentials>`（任一缺失 / 空白 ⇒ `None`）；`Credentials`（字段 `pub(crate)`、`pub fn new(client_id: &str, client_secret: &str) -> Credentials`、手写 `Debug` 遮蔽两字段、不 derive `Debug`）（D-4）。
- [x] `src/transport.rs`：`HttpTransport` trait（`fn send(&self, request: HttpRequest) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send`）、`HttpRequest` / `HttpResponse` / `TransportError`（与协议声明同形）。
- [x] `src/reqwest_transport.rs`：`ReqwestTransport`（`pub fn new()`；`send` 只把 method / url / headers / body 交给 reqwest 并回 `status` + `body` 字节；零 JSON 解析、零状态码判定；全 crate 唯一出现 reqwest 类型处）。
- [x] `src/protocol.rs`：URL 常量（`https://openapi.wps.cn/oauth2/token`、`/oauth2/device/authorize`、`/v7/users/current`、`/v7/messages/create`，无 env 注入）；`serde_urlencoded` 表单编码；JSON 请求体拼装（`messages/create` 的 `type: "text"` / `receiver` / `text`）；响应解析；错误分类（`invalid_client` → `InvalidClient`、`invalid_scope` / `400000003` → `InvalidScope`、`403000001` / `ErrPrivileges` → `Privileges`、`no valid receiver` → `NoValidReceiver`、`access_denied` → `AccessDenied`、`expired_token` → `DeviceCodeExpired`、5xx → 瞬态、其余 4xx → 永久）；`ChannelError`（11 变体）+ `Display` 中文指引串（不含凭证）；消息文本合成与 1024 字符截断（超长取 1023 + `…`）；终态过滤判据（`kind = Event` ∧ `level ∈ {Success, Error}`）。

## 阶段 3 · Store 渠道配置模型

- [x] `crates/infra/store/src/model.rs`：新增 `NotificationChannelRecord`（`native_model(id = 21, version = 1)`、`#[serde(rename_all = "camelCase")]` + `specta::Type`、`///` doc 逐字段、7 字段无凭证）+ `impl NotificationChannelRecord { pub fn default_wps() -> NotificationChannelRecord }` + 私有常量（`"wpsCollaboration"` / `"user"`）。
- [x] `crates/infra/store/src/store.rs`：`global_models()` 增 `NotificationChannelRecord` 注册；`pub fn get_notification_channel(&self) -> Result<Option<NotificationChannelRecord>, StoreError>`（主键直查，未配置 `Ok(None)`）；`pub fn save_notification_channel(&self, record: NotificationChannelRecord) -> Result<NotificationChannelRecord, StoreError>`（主键 upsert，单行覆盖）；`DbDimension::User` doc 增「通知渠道配置」。
- [x] `crates/infra/store/src/envelope.rs`：`MODEL_ENTRIES` 增 `notification_channel` 行（`User` 维度、key_fields `["id"]`、schema `describe::schema_of::<NotificationChannelRecord>`）+ `scan_notification_channels` / `walk_notification_channels` 两函数 + import。
- [x] `crates/infra/store/src/lib.rs`：`pub use model::{…, NotificationChannelRecord, …}`。

## 阶段 4 · 渠道业务层、sink 与 worker

- [x] `src/api.rs`：`DeviceCode` / `ReceiverInfo` 类型；低层 `pub(crate)` async 函数 `client_credentials` / `device_authorize` / `poll_device_token` / `users_current` / `messages_create`（全收 `&T: HttpTransport`）；高层 `pub async fn request_device_code` / `poll_device_authorization`（`authorization_pending` 继续、`slow_down` 间隔 +5s、`expires_in` 截止、成功后 `users/current` 取 `data.id` / `data.user_name`） / `send_test_message`（固定测试文本）；常量 `MAX_TRANSIENT_RETRIES = 3`、`BACKOFF_BASE = 1s`、`TOKEN_EXPIRY_MARGIN = 60s`、`DEVICE_POLL_DEFAULT_INTERVAL_SECS = 5`、`DEVICE_SLOW_DOWN_STEP_SECS = 5`。
- [x] `src/sink.rs`：`ChannelSink`（实现 `notification::Sink`：终态过滤 → `try_send`；`Full` ⇒ 丢弃 + 一行 `eprintln!`（含通知 id、不含正文）；`Closed` ⇒ 静默）；`pub fn channel_sink() -> (ChannelSink, tokio::sync::mpsc::Receiver<Notification>)`（内部 `mpsc::channel(64)`，容量单点，不导出常量）。
- [x] `src/worker.rs`：`pub async fn run_worker<T: HttpTransport>(rx, store: Arc<Store>, transport: T, credentials: Option<Credentials>)`：凭证 `None` ⇒ 排空 `rx` 静默丢弃；逐条 `store.get_notification_channel()`（未启用 / `receiver_id` 空白 ⇒ 静默丢弃；store 读失败一行留痕）；组消息 → 应用 token 缓存（`tokio::time::Instant`，`expires_in - 60s` 余量）→ `messages_create`；5xx / `Transport` 初次 + 3 次重试（1s / 2s / 4s 退避）；其余 4xx 永久仅留痕；401 作废缓存重取 token 重试一次；日志不含 token / secret / 请求体 / `Authorization` 头；退出随 `rx` 关闭（不 flush、无关停握手）。
- [x] `src/lib.rs`：确认公共面再导出与协议 16 个声明（10 类型 + 6 op）逐名一致；`#[path = "lib.i.rs"] pub mod _api;` 接线与 `impl Ops for ()` 见证按 design 阶段 9 的协议对账统一处理（不新增接线时忽略）。

## 阶段 5 · 壳层渠道命令面与扇出点装配

- [x] 新建 `packages/desktop/src-tauri/src/commands/notifications/channel.rs`：DTO `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`（serde camelCase + `specta::Type`，与协议同形）；四命令 `notification_channel_get` / `notification_channel_save` / `notification_channel_test`（`pub async fn`） / `notification_channel_authorize`（`pub async fn`，`on_event: Channel<DeviceAuthEvent>`）；`pub(crate)` 测试缝 `*_with`（接 `&Store` / `T: HttpTransport` / `Option<Credentials>`，不构造 `ReqwestTransport`）。保存校验：trim；`enabled && receiver_id.is_empty()` ⇒ `Err("启用渠道前请先授权获取接收人")`；`receiver_name` trim 后空 ⇒ `None`；`updated_at = now_millis()`。测试发送：接收人空白 ⇒ `Err("尚未配置接收人：请先点击「授权获取」")`；凭证缺失 ⇒ `Err(ChannelError::CredentialsAbsent 指引串)`；不要求 `enabled = true`。授权：凭证缺失先 `Err`；`request_device_code` → `on_event.send(DeviceAuthEvent)`（失败即 `Err("授权已取消：前端通道已关闭")`、不进入轮询）→ `poll_device_authorization` → `ChannelReceiver`。
- [x] `src/commands/notifications/mod.rs`：增 `mod channel;` 与 `pub use channel::{…}`（四命令 + 三 DTO，供 `all_commands!` 路径可达）；`NotificationBus::new(store)` 装配三条 sink（`StoreNotificationSink` → `InAppSink` → `ChannelSink`（经 `notify_channel::channel_sink()`））并 `tauri::async_runtime::spawn(notify_channel::run_worker(receiver, Arc::clone(&store), ReqwestTransport::new(), builtin_credentials()))`；`NotificationBus` 不加泛型、6 处 `new` 调用点零改；模块头 doc 与 `new` 的 doc 措辞随动（三 sink 顺序）。
- [x] `src/commands/mod.rs`：`all_commands!` 尾部按序追加四条（`notification_channel_get` → `notification_channel_save` → `notification_channel_test` → `notification_channel_authorize`），既有 75 条零位移，总数 79。
- [x] 确认 `src/main.rs` 与 `src/commands/change_flow/mod.rs` 零改动（装配在 `NotificationBus::new` 内；既有 fixture 事件 level 为 `Warning` ⇒ 渠道过滤零噪声）。

## 阶段 6 · 发版流水线注入与版本 bump

- [x] `.github/workflows/desktop-release.yml`（build job）：在 `tauri-action` 前增守卫步（`shell: bash`，`env:` 取两枚 secret，`[ -n "$WPS365_CLIENT_ID" ] || { echo "缺少 WPS365_CLIENT_ID secret"; exit 1; }` 与 `[ -n "$WPS365_CLIENT_SECRET" ] || { echo "缺少 WPS365_CLIENT_SECRET secret"; exit 1; }`；不 echo 值、不 `set -x`）；`tauri-action` 的 `env:` 增 `WPS365_CLIENT_ID: ${{ secrets.WPS365_CLIENT_ID }}` 与 `WPS365_CLIENT_SECRET: ${{ secrets.WPS365_CLIENT_SECRET }}`；无 dev 侧参数（`--debug` / `--no-bundle` / `CARGO_TARGET_DIR` / `DEV_TEAM_DATA_ROOT`）。
- [x] `packages/desktop/package.json`：`version` `0.8.23` → `0.8.24`（`tauri.conf.json` 仍引用 `../package.json`；`src-tauri/Cargo.toml` crate 版本行不动）。

## 阶段 7 · 绑定重生成与清单随动

- [x] 运行 `pnpm run bindings:export`（生成物刷新：四命令 typed 包装、`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView` / `NotificationChannelRecord` 等出线类型与 zod schema），审阅 `packages/desktop/src/types/generated/` 的 git diff 后随批提交（**MUST NOT 手改生成物**；`Desktop.GeneratedBindings` 属禁止修改模块，不进变更清单）。
- [x] 测试面交接（非测试执行）：把 `src/bindings/mod_test.rs`（命令 / DTO 清单 + 尾部追加序）与 `src/lib_test.rs`（登记面 79 条、末项 `notification_channel_authorize`）的随动文件位置登记进 test-design 输入清单。

## 阶段 8 · 前端设置页、路由与侧栏

- [x] 新建 `packages/desktop/src/views/settings/index.ts`（`export { SettingsView } from './settings-view';`）与 `settings-view.tsx`（`SettingsView()`：标题「系统设置」+ `<ChannelSection />` + `<PreflightSection />`；`data-testid="settings-view"`；不接 props / 不依赖当前根）。
- [x] 新建 `components/preflight-section.tsx`（原生 `<details data-testid="settings-channel-preflight">`，7 条前置准备：应用凭证、权限申请、版本发布审批、可用范围、企业套餐权益、IP 白名单、接口签名未开启才可用）。
- [x] 新建 `hooks/use-notification-channel.ts`：`useNotificationChannel(): NotificationChannelState`（`loading` / `loadError` / `credentialsBuiltin` / `draft` / `actionError` / `actionNotice` / `authorizing` / `authPrompt` / `setEnabled` / `save` / `test` / `authorize`）；挂载调 `ipc.notificationChannelGet()`；`save` 调 `ipc.notificationChannelSave(enabled, receiverId, receiverName)`；`test` 调 `ipc.notificationChannelTest()`；`authorize` 是 `Channel<DeviceAuthEvent>` 构造唯一处（`onmessage` 置 `authPrompt` 并 `openUrl(event.verificationUriComplete).catch(() => {})`；成功回填 `receiverId` / `receiverName`；失败与加载失败一律置 inline 文案，零 toast）；`openUrl` 调用唯一处（设置页授权区，第二登记调用点）。
- [x] 新建 `components/channel-section.tsx`：凭证状态行（`settings-credential-state`：已内置 / 未内置，非输入框）/ 接收人只读行（`settings-channel-receiver`）+「授权获取」按钮（`settings-channel-authorize`，`authorizing` 时禁用）/ 授权提示区（`settings-channel-auth-prompt`：`settings-channel-user-code` + `settings-channel-verify-link`）/ 启用开关（`settings-channel-enabled`）/ 保存（`settings-channel-save`）/ 测试发送（`settings-channel-test`）/ inline 失败块（`settings-channel-error`）/ 成功提示（`settings-channel-notice`）；无凭证输入框；只消费 `Desktop.Components.Ui` 既有原语。
- [x] `packages/desktop/src/routes.tsx`：`import { SettingsView } from './views/settings';` + 路由表在 `/architecture` 之后、兜底重定向之前增 `<Route path="/settings" element={<SettingsView />} />`（不传 `root`）。
- [x] `packages/desktop/src/components/app-sidebar.tsx`：`SystemToolsGroup` 尾追加「系统设置」项（`NavLink` `data-testid="nav-settings"` `to="/settings"` + `SlidersHorizontal` 图标 + 「系统设置」；active 由 `pathname === '/settings'` 派生；既有项与 testid 零位移）；组注释随动。
- [x] 测试面交接（非测试执行）：把 `src/components/app-sidebar.test.tsx`（系统工具组四项）与 `src/lib/ipc-contract.test.ts`（`channelCommands` 增 `notificationChannelAuthorize`）的随动文件位置登记进 test-design 输入清单。

## 阶段 9 · 架构收口（登记定稿与读数归零）

- [x] 实现落地后 `archi_check` 逐条归零契约先行计划读数：`Backend.Infra.NotifyChannel` 的 error 档 `apiUnfulfilled`（16 声明）与 `Backend.Shell` / `Backend.Infra.Store` 的 warn 档 `apiUnfulfilled` 应在 `lib.rs` 导出与 `pub use` 落地后消失；`apiEntryMissing` 随 `src/lib.rs` 与 `views/settings/index.ts` 落地消失；`pathNotFound`（`Desktop.Views.Settings`）随目录落地消失；`unfulfilledDeclaration` 5 条随依赖事实出现收敛（`Desktop.Shell → Desktop.Views.Settings` 边落盘后其计数按实测复核）。
- [x] `archi_relation` 定稿 `relation.apis` / `relation.types` 名字面（**已由 dev-design 登记定稿轮落盘**，D-18 修订）：`Backend.Shell → Backend.Infra.NotifyChannel`、`Backend.Shell → Backend.Infra.Store`、`Backend.Infra.NotifyChannel → Backend.Infra.Store`、`Backend.Infra.NotifyChannel → Backend.Core.Notification`。原「实现相位落盘」注记作废（实现相位受模型写锁保护无法落盘，属登记类缺陷，由设计相位承接）。落盘载荷（按代码事实 + `archi_trace(edge)` 核对）：
  > - `Backend.Shell → Backend.Infra.NotifyChannel`：`apis = ["ChannelError", "ReqwestTransport", "builtin_credentials", "channel_sink", "poll_device_authorization", "request_device_code", "run_worker", "send_test_message"]`、`types = ["ChannelSink", "Credentials", "HttpTransport"]`（事实来源 `src/commands/notifications/channel.rs` / `mod.rs`）。
  > - `Backend.Shell → Backend.Infra.Store`：既有 `apis` 增 `NotificationChannelRecord`（`NotificationChannelRecord::default_wps` 是值引用）→ `apis = ["AgentInstanceRecord", "AgentProviderRecord", "DbDimension", "NotificationChannelRecord", "StoreNotificationSink", "WorkspaceStores"]`；`types` 不变。
  > - `Backend.Infra.NotifyChannel → Backend.Infra.Store`：`types = ["Store"]`（`worker.rs` 仅 `Arc<Store>` / `&Store` 类型位；crate 内无 `NotificationChannelRecord` 引用）。
  > - `Backend.Infra.NotifyChannel → Backend.Core.Notification`：`apis = ["NotificationKind"]`、`types = ["Notification", "NotificationLevel", "Sink"]`（`NotificationLevel` 只在 `matches!` 模式位出现，扫描事实归类型位——与 `Backend.Infra.Store → Backend.Core.Notification` 既有登记同形；落盘时按 `archi_check` 实测修正了原载荷的 `apis` 归类）。
  > - 复核：`archi_check` 实测四边零新增 `undeclaredApi` / `unusedDeclaration`（`status = warnings` / `passed = true`）。
- [x] `archi_relation` 补落 `Desktop.Shell → Desktop.Views.Settings`（**已由 dev-design 登记定稿轮落盘**，D-18 修订；desc「路由表挂载系统设置视图」；无 `apis` / `types`——`Desktop.Views.Settings` 的 `api = "none"`，与其余 `Desktop.Views.*` 边同形）。原「本会话阻塞（同相位锁）」注记作废。复核：`archi_check` 实测该 `undeclaredDependency`（`routes.tsx:11` `./views/settings`）消失，`undeclaredDependency` 29 → 28。
- [x] 复核模块文档与协议无新增偏差：`archi_contract(action = "format")` 后 `artifacts.unformatted` 为空；`archi_check` 复核 `passed = true`（除既有存量警告外无新增 error 档）；`Desktop.GeneratedBindings` / `Backend.Core.Config` / `Backend.Core.Orchestration.Control` / `Desktop.Components.Ui` 零改动。

## 阶段 10 · 测试面交接（非测试执行）

- [x] 把以下测试文件位置与机械随动面登记进 test-design 输入清单（新用例内容归 test-design，本清单不写）：`crates/infra/notify-channel/src/*_test.rs`（新，7 份：`lib_test.rs` / `credentials_test.rs` / `protocol_test.rs` / `api_test.rs` / `sink_test.rs` / `worker_test.rs` / `static_guard_test.rs`，新 crate 的协议层 / 业务层 / worker 层 + 静态守卫扫描）、`crates/infra/store/src/lib_test.rs`（新，模块级落点）、`crates/infra/store/src/model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs`（既有随动）、`src-tauri/src/commands/notifications/mod_test.rs`、`src-tauri/src/bindings/mod_test.rs`、`src-tauri/src/lib_test.rs`、`src-tauri/src/commands/db/mod_test.rs`（既有随动：`db_models` 全局清单 user 四 → 五行）、`crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs`（既有随动：`db_tables` 清单 17 → 18 行、user 4 → 5 行；`Backend.Infra.AgentRuntime` 归属，D-23 回溯补登）、`packages/desktop/src/lib/ipc.test.ts`（既有随动：生成绑定含合法 `enabled`，零 `enabled` 断言收窄到 `archiApiCheck` DTO，D-23 回溯补登）、`packages/desktop/src/components/app-sidebar.test.tsx`、`packages/desktop/src/lib/ipc-contract.test.ts`、`packages/desktop/src/main.test.tsx`（新，模块级落点）、`packages/desktop/src/views/settings/**/*.test.ts(x)`（新，4 份：`index.test.tsx` / `components/channel-section.test.tsx` / `components/preflight-section.test.tsx` / `hooks/use-notification-channel.test.ts`）。
- [x] 确认 `design.md` 变更清单与 `tasks.md` 文件集合一致（同一批文件，无遗漏 / 无多列）；`禁止修改文件` 未进任何任务。

## 阶段 11 · 回溯清理（实现侧测试随动与无关格式化回退）

- [x] 还原三处与本次变更无关的格式化改动（`cargo fmt --all` 顺带改写的存量文件）：`crates/core/archi/src/drift/report.rs`、`crates/core/archi/src/lib_test.rs`、`crates/infra/archi/src/lib_test.rs` 以 `git restore` 撤销（净 untouched，不进变更面）。（**已还原**：implement 重跑执行 `git restore` 撤销三份文件，`git status` / `git diff` 复核三份均净 untouched；D-22 回溯修订）
- [x] 实现侧测试随动（`design.md` 变更清单「同批随动（测试面）」行）：
  - `crates/infra/store/src/model_test.rs`：全册 id 链补 `NotificationChannelRecord`（id 21）；新增 id 21 / version 1 / 七字段线形与 `default_wps()` / 结构锚用例。
  - `crates/infra/store/src/store_test.rs` / `envelope_test.rs` / `describe_test.rs`：全局库模型行集与计数锚加 `notification_channel`（user 四 → 五行、`entries()` 十七 → 十八行、`USER_TABLES` 四 → 五、`sample_records()` 补样本、`describe().len()` 4 → 5）。
  - `src-tauri/src/lib_test.rs`：登记面条目数 75 → 79、末项 `notification_channel_authorize`、倒数第二 `notification_channel_test`。
  - `src-tauri/src/bindings/mod_test.rs`：`COMMAND_WRAPPERS` / `COMMAND_NAMES` 各 +4（68 → 72）、`DTO_TYPES` +3（122 → 125：`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`）、尾部追加序、`notification_` 前缀计数 5 → 9、`degraded(` 9 → 10、各尾锚断言随动。
  - `src-tauri/src/commands/notifications/mod_test.rs`：既有装配序断言随「三 sink」口径（事件 `Warning` 被渠道过滤，断言零语义变化）。
  - `src-tauri/src/commands/db/mod_test.rs`：`db_models` 全局清单行集加 `notification_channel`（user 四 → 五行）。
  - `packages/desktop/src/components/app-sidebar.test.tsx`：系统工具组组内序断言随四项（尾追加 `nav-settings`）。
  - `packages/desktop/src/lib/ipc-contract.test.ts`：`channelCommands` 增 `notificationChannelAuthorize`、`degraded(` 计数 9 → 10。
- [x] 回溯补登的测试侧随动（D-23，`design.md` `### 无归属` 三行）：
  - `packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs`：`db_tables` 清单计数锚随 Store 新增全局模型 `notification_channel` 随动——`db_tables无参返回十七行清单且不展开字段`（函数名「十七」→「十八」+ `list.len()` 17 → 18）、`db_tables_scope三态收窄且下钻按维度派库`（`scope user` 4 → 5 行、无 scope 全列 17 → 18）、`同一上下文两工具连续调用互不污染` 清单 17 → 18、`db_tables清单含session_preamble行…` 末 user 侧 4 → 5 行。
  - `packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs`：`db分派两工具到执行体且结果非错误` 的 `db_tables` 行——`rows.len() == 17` → 18、tag「表清单为 17 行数组（user 4 + workspace 13）」→「user 5 + workspace 13」。
  - `packages/desktop/src/lib/ipc.test.ts`：「生成绑定文本面零 enabled（类型与 schema 两面同源）」断言收窄到 `archiApiCheck` DTO（生成绑定已含合法 `enabled` 字段：`NotificationChannelRecord.enabled`）；`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变。
- [x] 收口自查：`archi_check` 实测 `status = warnings` / `passed = true`（`errors` / `apiErrors` 空，`undeclaredDependency` 28 与 `protocolUnlinked` 23 为存量）；新测试文件（`crates/infra/notify-channel/src/*_test.rs` 7 份、`crates/infra/store/src/lib_test.rs`、`packages/desktop/src/views/settings/**/*.test.ts(x)` 4 份、`packages/desktop/src/main.test.tsx`）归 test-gen 落盘，本阶段不建。
