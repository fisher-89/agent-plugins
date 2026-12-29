# 测试设计: notify-wps-collab

> **输入**: `proposal.md`（AC-1…AC-12、`### 涉及模块` 6 组 + `### 禁止修改模块` 4 组、风险 R-1…R-13）、`design.md`（C1–C7、D-1…D-23、Q-1…Q-9、变更清单 6 个模块分组 + `### 无归属` + `### 禁止修改文件`、「公共函数 / API」「类型定义」两表、数据模型、路由 / API 设计、依赖、人工验证步骤）、7 份 delta spec（`desktop-notification-hub` / `desktop-page-routing` / `desktop-app-shell` / `desktop-workspace-store` / `desktop-data-dimensions` / `desktop-crate-layout` / `desktop-release-pipeline`，各含 `#### Scenario:` 与 `## Module Contract`）、`tasks.md`（阶段 1–11）。
> **范围**: 只设计单元测试范围、测试面、用例条件与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **变更性质**: 通知旁路新增第二个真实外部 IM 渠道（WPS 协作，新 infra crate `crates/infra/notify-channel`）+ 新 user 维度模型 `NotificationChannelRecord`（全局库）+ 渠道四命令（get / save / test / authorize）+ 系统设置页 `/settings`（`Desktop.Views.Settings`）+ 构建期凭证注入（CI）。零改动通知词表 / 事件投影 / 收件箱 / 前端通知门面 / `KNOWN_KEYS` 与 `config.schema.json`。契约先行已落盘：协议 3 份（`notify-channel/src/lib.i.rs` 新增、`src-tauri/src/lib.i.rs` 增补、`store/src/lib.i.rs` 增补）+ 模块文档 5 份（`NotifyChannel.md` / `Settings.md` 定稿，`Shell.md` / `Store.md` / `Desktop/Shell.md` 随动）；登记定稿轮（D-18 修订）落盘四边 `relation.apis` / `relation.types` 与 `Desktop.Shell → Desktop.Views.Settings` 边（模型声明 4 份 toml：`NotifyChannel.toml` / `Settings.toml` / `Shell.toml` / `Desktop/Shell.toml`，归 `### 无归属`，D-21）；测试文件落点已入 `design.md` 变更清单（D-21），`src-tauri/src/commands/db/mod_test.rs` 随动由 D-22 回溯补登（`db_models` 全局清单 user 四 → 五行）；三份无归属随动测试（`crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs`、`packages/desktop/src/lib/ipc.test.ts`）由 D-23 回溯补登（`db_tables` 清单 17 → 18 行、user 4 → 5 行；生成绑定含合法 `enabled` ⇒ 零 `enabled` 断言收窄到 `archiApiCheck` DTO）；用例内容归本设计、编写归实现相位（D-20）。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`packages/desktop/src-tauri`）：`cargo nextest` 工作区测试；crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载；断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 crate 根 `#![cfg_attr(test, allow(non_snake_case))]` 放行；异步测试用 `#[tokio::test]`，虚拟时间用 `#[tokio::test(start_paused = true)]` + `tokio::time::advance`（`crates/infra/agent/src/compose_test.rs` 先例，`test-util` 进 dev-deps）；真实临时库用 `tempfile::TempDir`（`Store::open_global` / `Store::open_workspace` / `WorkspaceStores::open`）；源码自证用 `include_str!`（仅限 workspace 根内文件；`commands/notifications/mod_test.rs` / `lib_test.rs` / `commands/archi/mod_test.rs` 先例）；仓库根资产的读取与副本安全口径见下条；Tauri 命令面用 `tauri::test::mock_app()` + `tauri::ipc::Channel::new` 捕获出线 JSON（`commands/notifications/mod_test.rs` 先例）。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`：`vite-plus/test`（`vp test`）——`describe` / `it` / `expect` / `vi` 自 `vite-plus/test` 导入；测试文件与源同目录、后缀 `*.test.ts` / `*.test.tsx`（中文标题，jsdom 环境经文件首行 `// @vitest-environment jsdom`）；进程边界 mock 经 `vi.mock('@tauri-apps/api/core', …)`（`invoke` 按命令名分发 + `Channel` 替身，`src/hooks/use-notifications.test.ts` 先例）与 `vi.mock('@tauri-apps/plugin-opener', …)`（`src/components/agent/message-cards/blocks.test.tsx` 先例）；组件测试用 `@testing-library/react`（`render` / `screen` / `fireEvent` / `waitFor` / `renderHook`），`src/test-setup.ts` 已补 ResizeObserver / PointerEvent / 动画开关。测试文件扩展名 `.ts` / `.tsx`。
> - **仓库根文件依赖（cargo-mutants 副本安全口径）**: cargo-mutants 只复制 Cargo workspace 根（`packages/desktop/src-tauri/`）到临时副本，副本内不存在仓库根资产（`.dev-team/**`、`.github/**`、`packages/desktop/package.json`、`packages/desktop/src/types/generated/bindings*.ts`、`openspec/**`）。口径：① **编译期 `include_str!` 只允许引用 workspace 根内文件**（`packages/desktop/src-tauri/**`，如 `include_str!("lib.rs")` / `include_str!("../Cargo.toml")` / `include_str!("../../../Cargo.toml")`），MUST NOT 用 `include_str!` 读仓库根资产（副本内编译失败会让整包全部突变体记 unviable——本次实测 notify-channel 135 + dev-team 14）；② **仓库根资产一律运行期读 + 副本内跳过**：`repo_root()` 返回 `Option<PathBuf>`（自 `CARGO_MANIFEST_DIR` 向上逐级找同时含 `.dev-team` 与 `openspec` 的祖先目录），`None`（副本）即 `return` 跳过该断言块（不 panic、不失败）；含仓库根资产断言的用例与只依赖包内文件的断言拆成独立用例，跳过不得连带吞掉包内断言；③ **包内源码扫描护栏锚 workspace 根而非仓库根**（`CARGO_MANIFEST_DIR` 相对派生：notify-channel `../../..`、壳测试 `..`），副本内照常执行不跳过（`WPS365_CLIENT_SECRET` 字面恰一处、`*_test.rs` 零真实客户端构造、Cargo 依赖面仍可杀突变体）；④ 运行期读仓库根文件（含既有 `bindings/mod_test.rs` 的产物 / `dto.ts` 读取与 `commands/notifications/mod_test.rs` 的 `bindings*.ts` 断言）一律「文件不存在即跳过」，MUST NOT `expect` / panic（否则副本内全部突变体变假 caught）。
> **契约资产核对（`design.md` 变更清单，`archi_detail` 实测；本相位已落盘）**:
> - 协议 3 份在盘且非空：`crates/infra/notify-channel/src/lib.i.rs`（6 op `builtin_credentials` / `channel_sink` / `poll_device_authorization` / `request_device_code` / `run_worker` / `send_test_message` + 10 具名类型 `ChannelError` / `ChannelSink` / `Credentials` / `DeviceCode` / `HttpRequest` / `HttpResponse` / `HttpTransport` / `ReceiverInfo` / `ReqwestTransport` / `TransportError`）；`packages/desktop/src-tauri/src/lib.i.rs`（79 op，其中新增 `notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`；31 具名类型，其中新增 `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`）；`packages/desktop/src-tauri/crates/infra/store/src/lib.i.rs`（1 op `dimension_of` + 39 具名类型，其中新增 `NotificationChannelRecord`）。
> - 模块文档 5 份在盘（`models/Backend/Infra/NotifyChannel.md`、`models/Desktop/Views/Settings.md`、`models/Backend/Shell.md`、`models/Backend/Infra/Store.md`、`models/Desktop/Shell.md`）；模型声明 4 份 toml 在盘（`.dev-team/architecture/models/Backend/Infra/NotifyChannel.toml`、`.dev-team/architecture/models/Desktop/Views/Settings.toml`、`.dev-team/architecture/models/Backend/Shell.toml`、`.dev-team/architecture/models/Desktop/Shell.toml`，均归 `### 无归属`，D-21）；拓扑 2 新元素 + 5 新边、四边 `relation.apis` / `relation.types` 与 `Desktop.Shell → Desktop.Views.Settings` 边已由设计相位登记定稿轮落盘（D-18 修订；Q-2 / Q-3 已关闭）；契约资产无缺失。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `Backend.Infra.NotifyChannel`：有效契约，**一致**。design「公共函数 / API」8 行中 6 行 ↔ 协议 op 逐名（`builtin_credentials` / `channel_sink` / `run_worker` / `request_device_code` / `poll_device_authorization` / `send_test_message`）；`Credentials::new` / `ReqwestTransport::new` 为构造入口（`design.md` D-4 明记「构造入口不声明为 op」）；`ChannelSink::deliver` 是 `notification::Sink` trait 实现、`HttpTransport::send` 是协议类型 `HttpTransport` 的 trait 方法（协议以类型位占位）。design「类型定义」10 行 ↔ 协议 10 具名类型逐名一致。反向：协议 6 op + 10 类型全部在 design 有说明；`channel_sink` 的 receiver 与 `run_worker` 的 rx / store 以 `serde_json::Value` 占位是 design D-3 明记的「跨 crate 类型无协议落点」约定。无缺口。
> - `Backend.Shell`：有效契约，**一致**。design「公共函数 / API」新增 4 行 ↔ 协议 4 新 op 逐名（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`，后两条 `async fn`）；`NotificationBus::new`（修改，签名不变）是协议类型 `NotificationBus` 的构造方法（协议只钉类型位，构造方法不单列 op，既有口径）；design「类型定义」3 行 ↔ 协议 3 新具名类型（`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`，camelCase 与字段一致）。反向：协议 4 新 op + 3 新类型在 design 均有说明；`on_event` / `channel` 的 `serde_json::Value` 占位为 design 明记的跨 crate 类型约定。无缺口。
> - `Backend.Infra.Store`：有效契约（类型面 + `dimension_of` op），**类型面一致**：design「类型定义」`NotificationChannelRecord` ↔ 协议同名类型（camelCase 7 字段）；`dimension_of` 既有 op 签名不变（`DbDimension::User` doc 随动）。**函数面留白（`design.md` D-13 明写「接口面留白 / 无可用契约」及原因；登记 `## 不可测试项 1`）**：design「公共函数 / API」三行（`Store::get_notification_channel` / `Store::save_notification_channel` / `NotificationChannelRecord::default_wps`）在协议无对应 op（`trait Ops` 只有 `dimension_of`）；按过程 3 测试面取 `design.md` 现行设计（三方法落 Store 章 `#### 待测功能` 与 `#### 用例`），缺口点名登记。
> - `Desktop.Shell` / `Desktop.Views.Settings`：`api = "none"`（显式无接口面）⇒ 无有效契约（不是缺口，是显式留白）；测试面取 `design.md` 公共 API 表本组（`AppRoutes` / `AppSidebar`；`SettingsView` / `ChannelSection` / `PreflightSection` / `useNotificationChannel`）+ 类型定义表（`NotificationChannelState`）+ 修改文件表 + spec。
> - `Backend.Core.Notification`：修改意图 `内部实现`（零文件改动）⇒ 无测试变更（三件套登记 `## 不可测试项 2`）；协议 `lib.i.rs`（0 op / 7 类型）与实现零 diff。
> **覆盖读数（`archi_detail`，6 组与 `design.md` 对齐说明一致）**: `Backend.Infra.NotifyChannel` = `./packages/desktop/src-tauri/crates/infra/notify-channel/`（入口 `…/notify-channel/src/lib.rs`，已落盘）；`Backend.Shell` = `./packages/desktop/src-tauri/src/`（入口 `…/src/lib.rs`）；`Backend.Infra.Store` = `./packages/desktop/src-tauri/crates/infra/store/`（入口 `…/store/src/lib.rs`）；`Backend.Core.Notification` = `./packages/desktop/src-tauri/crates/core/notification/`（入口 `…/notification/src/lib.rs`）；`Desktop.Shell` = `./packages/desktop/src/app.tsx`、`routes.tsx`、`main.tsx`、`components/app-sidebar.tsx`、`components/notification-bell.tsx`（入口 `…/src/main.tsx`）；`Desktop.Views.Settings` = `./packages/desktop/src/views/settings/`（入口 `…/views/settings/index.ts`，已落盘）。
> **粒度判定（入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.NotifyChannel`（package，新增行为） | `…/notify-channel/src/lib.rs`（已落盘，`resolvedEntry.path` 有值） | **有效契约且一致**（6 op + 10 具名类型）⇒ op / 具名类型逐条 + design API 构造 / trait 方法条目 + C1 / D-3…D-9 / D-12 + spec | **模块级（恰一个章节）** | 入口同级 `…/notify-channel/src/lib_test.rs` + `credentials_test.rs` / `protocol_test.rs` / `api_test.rs` / `sink_test.rs` / `worker_test.rs` / `static_guard_test.rs`（均新） |
| `Backend.Shell`（module，新增行为） | `…/src/lib.rs`（path 有值、`absence = null`） | **有效契约且一致**（79 op + 31 具名类型；4 新 op + 3 新类型）⇒ 逐条（新增详条 / 既有回归口径）+ design API `NotificationBus::new` + 修改文件表 + spec | **模块级（恰一个章节）** | 入口同级 `…/src/lib_test.rs`（既有，改）+ `…/src/commands/notifications/mod_test.rs`（既有，改）+ `…/src/bindings/mod_test.rs`（既有，改）+ `…/src/commands/db/mod_test.rs`（既有，改）+ `packages/desktop/src/lib/ipc-contract.test.ts`（既有，改；无归属测试文件挂靠，见 `## 不可测试项 5`）+ `packages/desktop/src/lib/ipc.test.ts`（既有，改；无归属测试文件挂靠，见 `## 不可测试项 5`） |
| `Backend.Infra.Store`（package，新增行为） | `…/store/src/lib.rs`（path 有值、`absence = null`） | **有效契约（类型面 + `dimension_of`）+ 函数面留白（D-13）**（`## 不可测试项 1`）⇒ 39 类型 + 1 op 逐条 + design 三方法（现行设计）+ 修改文件表 + spec | **模块级（恰一个章节）** | 入口同级 `…/store/src/lib_test.rs`（新，见 `## 不可测试项 3`）+ `…/model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs`（既有，改）+ `crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs`（既有，改；无归属测试文件挂靠，见 `## 不可测试项 5`） |
| `Backend.Core.Notification`（package，内部实现） | `…/notification/src/lib.rs`（path 有值） | 公开面与实现零 diff（AC-12） | **无测试变更**（三件套见 `## 不可测试项 2`） | —（保留既有 `…/notification/src/lib_test.rs`） |
| `Desktop.Shell`（module，新增行为） | `…/src/main.tsx`（path 有值） | `api = "none"` ⇒ 无有效契约；测试面取 design 公共 API（`AppRoutes` / `AppSidebar`）+ 修改文件表 + C4 + spec | **模块级（恰一个章节）** | 入口同级 `…/src/main.test.tsx`（新）+ `…/src/components/app-sidebar.test.tsx`（既有，改；无归属测试文件挂靠，见 `## 不可测试项 5`） |
| `Desktop.Views.Settings`（module，新增行为） | `…/views/settings/index.ts`（已落盘，`resolvedEntry.path` 有值） | `api = "none"` ⇒ 无有效契约；测试面取 design 公共 API（`SettingsView` / `ChannelSection` / `PreflightSection` / `useNotificationChannel`）+ 类型 `NotificationChannelState` + 修改文件表 + C5 / D-14 + spec | **模块级（恰一个章节）** | 入口同级 `…/views/settings/index.test.tsx`（新）+ `…/components/channel-section.test.tsx` / `…/components/preflight-section.test.tsx` / `…/hooks/use-notification-channel.test.ts`（新） |
| `### 无归属` | — | — | **无独立测试单元**（CI workflow / `package.json` / `Cargo.toml` / `Cargo.lock` / 5 份模块文档 / 4 份模型声明 toml 无独立章节，见 `## 不可测试项 4` / `5`；静态扫描断言落 `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs`；五份测试文件挂靠章节右侧——`app-sidebar.test.tsx` / `ipc-contract.test.ts` / `ipc.test.ts` / `db_tool_test.rs` / `loop_test.rs`） | — |

> **测试面与落点的唯一表达**: 入口已声明的 5 个涉改模块（`Backend.Infra.NotifyChannel` / `Backend.Shell` / `Backend.Infra.Store` / `Desktop.Shell` / `Desktop.Views.Settings`）**各恰一个**模块级章节，各章右侧首项为入口同级测试文件（`lib_test.rs` / `lib_test.rs` / `lib_test.rs` / `main.test.tsx` / `index.test.tsx`），并含本次承接修改的既有测试文件（`commands/notifications/mod_test.rs` / `bindings/mod_test.rs` / `commands/db/mod_test.rs` / `ipc-contract.test.ts` / `ipc.test.ts` / `model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs` / `db_tool_test.rs` / `loop_test.rs` / `app-sidebar.test.tsx`）。模块内文件（`credentials.rs` / `transport.rs` / `reqwest_transport.rs` / `protocol.rs` / `api.rs` / `sink.rs` / `worker.rs` / `commands/notifications/mod.rs` / `commands/notifications/channel.rs` / `commands/mod.rs` / `model.rs` / `store.rs` / `envelope.rs` / `lib.rs` / `routes.tsx` / `components/app-sidebar.tsx` / `views/settings/**` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`。本变更**零文件级章节**（无入口未声明 / 显式无入口模块）；**无「无测试变更」章节**——`Backend.Core.Notification` 的三件套登记 `## 不可测试项 2`（不占 `## 单元测试` 章节）。`Desktop.GeneratedBindings`（禁止修改模块）零章节。
> **降级说明（合法状态，不是终态）**: 本变更无入口未声明 / 显式无入口模块 ⇒ 无文件级降级章节。`Backend.Infra.NotifyChannel` / `Desktop.Views.Settings` 的入口为模型已声明且已落盘，按入口同级派生落点（过程 5）。`Backend.Core.Notification` 记「无测试变更」（见 `## 不可测试项 2`）。
> **范围越界面**: proposal `### 涉及模块` 列 6 组（全部入章 / 登记）；`### 禁止修改模块` 4 组（`Backend.Core.Orchestration.Control` / `Backend.Core.Config` / `Desktop.Components.Ui` / `Desktop.GeneratedBindings`）零测试单元（`## 不可测试项 7`）。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面、同批随动）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**: `正向` / `边界` / `异常` / `回归`。
> **边界 / 异常系统化映射**: 各章 `#### 用例` 对参数类型逐类布边界——`str`（`""` / 超长 >1000 字符 / `\n`·`\0`·emoji / `None`）、`bool`（true / false / 缺省）、`list`（`[]` / 单元素 / 多元素 / 超大 / `None`）、`dict`（`{}` / 缺必填字段 / 多余键 / `None`）、`Optional[T]`（`None`）、`Enum`（每个枚举值 + 非法值拒绝）、`int`（0 / -1 / 大值 / `i64::MAX`）。**协议类型形态边界**：`Vec<T>`（`HttpRequest.headers` / `HttpRequest.body` / `HttpResponse.body`）逐字段覆盖空 / 单元素 / 多元素 / 超大四态（Rust `Vec<T>` 非 `Option`，无 `None` 态）；`Option<String>`（`ChannelReceiver.receiver_name` / `ReceiverInfo.receiver_name` / `NotificationChannelRecord.receiver_name`）覆盖 `None`（JSON `null`）态。**并列多非法条件**的用例逐条独立成例（每条非法条件一行，不合并多条件于一行的「分别返回 / 分别映射」写法）。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 12 条 AC（AC-1…AC-12）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **渠道投递语义**：仅 `kind = Event` 且 `level ∈ {Success, Error}` 入队（`Warning` / `Info` / `Feedback` 零发送）；队列容量 64 满则丢弃并留一行 `eprintln!`；渠道未启用 / 接收人缺失 / 凭证未内置时 worker 零请求、零报错；5xx 指数退避 3 次、401 重取 token 重试一次、其余 4xx 永久失败仅留痕；sinks 装配顺序为 落库 → in-app → 渠道；`notify-channel` 零 Tauri 依赖 | `Backend.Infra.NotifyChannel`（模块级：`sink_test.rs` / `worker_test.rs` / `protocol_test.rs` / `static_guard_test.rs`）；`Backend.Shell`（模块级：`commands/notifications/mod_test.rs` 三 sink 装配行 + `lib_test.rs`） |
| AC-2 | **凭证内置与机密边界**：`WPS365_CLIENT_SECRET` 字面在产品源码（排除 `*_test.rs`）中命中恰一处（`credentials.rs`）；全仓无真实 secret 字面；错误串 / 日志 / `Debug` 不含凭证；CI build job 双腿 env 注入两枚 secret 且缺 `WPS365_CLIENT_SECRET` 即失败；本地未设 env 时授权 / 测试发送显式 `Err` 引导、worker 静默丢弃 | `Backend.Infra.NotifyChannel`（模块级：`credentials_test.rs` / `worker_test.rs` 凭证缺行 / `static_guard_test.rs` 字面护栏与 CI 守卫行）；`Backend.Shell`（模块级：`commands/notifications/mod_test.rs` 的 `notification_channel_test` / `notification_channel_authorize` 凭证未内置 Err 行） |
| AC-3 | **渠道配置与命令面**：`NotificationChannelRecord` 只出现在全局库（user 维度，`native_model(id = 21, version = 1)`），字段面无凭证字段；`notification_channel_get` / `notification_channel_save` 闭环（未配置返回默认 `enabled = false`）；`notification_channel_test` / `notification_channel_authorize` 无凭证入参、为 `pub async fn`（留 tokio 运行时，不落阻塞池）；已知失败（`invalid_client` / `invalid_scope` / `ErrPrivileges` / `no valid receiver`）映射为指引串且不含凭证 | `Backend.Infra.Store`（模块级：`lib_test.rs` / `model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs` + `db_tool_test.rs` / `loop_test.rs` 的 `db_tables` 全局清单 17 → 18 / user 4 → 5 随动行）；`Backend.Shell`（模块级：`commands/notifications/mod_test.rs` 四命令行 + `commands/db/mod_test.rs` 的 `db_models` 全局清单 4 → 5 行随动行）；`Backend.Infra.NotifyChannel`（模块级：`protocol_test.rs` 的 `ChannelError` 指引串行） |
| AC-4 | **设备码授权**：`notification_channel_authorize` 先经 `on_event: Channel<DeviceAuthEvent>` 下发含验证链接与用户码的事件，轮询成功后返回 `{ receiverId, receiverName }`；用户 token 用完即弃、不落库；授权进行中设置页按钮禁用 | `Backend.Infra.NotifyChannel`（模块级：`api_test.rs` 的 `request_device_code` / `poll_device_authorization` 行）；`Backend.Shell`（模块级：`commands/notifications/mod_test.rs` 的 `notification_channel_authorize` 行）；`Desktop.Views.Settings`（模块级：`channel-section.test.tsx` / `hooks/use-notification-channel.test.ts` 的授权进行中禁用与回填行） |
| AC-5 | **系统设置页**：路由 `/settings` 壳态可达、欢迎态不可达；侧栏「系统工具」组四项含 `data-testid="nav-settings"`（`/settings` 使 active）；页内含内置凭证状态行（非输入框）/ 接收人授权获取 / 启用开关 / 保存 / 测试发送 / 可折叠前置准备提示；失败 inline 零 toast；页面取数与授权不带 workspace root；opener 调用点恰两处（`ExternalLink` + 设置页授权区） | `Desktop.Views.Settings`（模块级：`index.test.tsx` / `components/channel-section.test.tsx` / `components/preflight-section.test.tsx` / `hooks/use-notification-channel.test.ts`）；`Desktop.Shell`（模块级：`main.test.tsx` 的 `/settings` 路由行 + `components/app-sidebar.test.tsx` 的 `nav-settings` 行） |
| AC-6 | **本地与测试零真网**：全量后端测试在断网 / `--offline` 下全绿；`*_test.rs` 零真实客户端构造（静态扫描守卫）；无 wiremock、无本地 mock 服务、无 `#[ignore]` 真网测试；退避 sleep 用 tokio 虚拟时间；假传输覆盖 `authorization_pending` ×N → `access_token`、5xx 重试、401 重取 token | `Backend.Infra.NotifyChannel`（模块级：`static_guard_test.rs` 零真实客户端构造行 / `api_test.rs` 假传输状态机行 / `worker_test.rs` 虚拟时间退避行）；全量断网运行属命令面事实（`## 不可测试项 6`） |
| AC-7 | **出线面与命令清单随动**：`all_commands!` 尾部按登记序追加四条（既有五条零位移）；`bindings:export` 生成物含四命令 typed 包装与 `DeviceAuthEvent` 等出线类型；`bindings/mod_test.rs` 命令 / DTO 清单与尾部追加序同 change 随动；`pnpm check` 四段全绿 | `Backend.Shell`（模块级：`lib_test.rs` 登记面 79 条与尾锚行 / `commands/notifications/mod_test.rs` 源码锚行 / `bindings/mod_test.rs` 清单与尾部追加序行 / `ipc-contract.test.ts` 的 `channelCommands` 行 / `ipc.test.ts` 的零 `enabled` 断言收窄行）；生成物重生成与 `pnpm check` 属命令面事实（`## 不可测试项 8`） |
| AC-8 | **路由与侧栏规格随动**：路由表含 `/settings`；`app-sidebar` 系统工具组断言随四项同改；既有 testid（`nav-changes` / `nav-agent` / `nav-agents` / `nav-db` 等）语义不变 | `Desktop.Shell`（模块级：`main.test.tsx` 路由行 + `components/app-sidebar.test.tsx` 四项与 active 行） |
| AC-9 | **架构模型**：拓扑落盘 = 2 新元素 + 5 新边；2 份模块文档初稿在场；`archi_check` `passed = true`（新增读数仅「先行声明中间态」warn）；`Desktop.Shell → Desktop.Views.Settings` 边在实现相位补落；本相位零 `.i.*` 写入（design 登记定稿轮修订：该边与四边 `relation.apis` / `relation.types` 已由设计相位落盘、Q-2 / Q-3 关闭，D-18 修订；`archi_check` 实测 `status = warnings` / `passed = true`；协议 3 份 + 模块文档 5 份 + 模型声明 4 份在盘，D-1 / D-21） | 无直接测试单元（静态读数，见 `## 不可测试项 9`）；契约资产在盘由 `Backend.Infra.NotifyChannel` 章 `lib_test.rs` 的契约资产读盘核对行旁证 |
| AC-10 | **分层与边界**：`notify-channel` workspace 内依赖恰为 `notification` + `store`；壳含 `notify-channel = { workspace = true }`（带用途注释）；无 Tauri、无 `config` / `workflow` / `orchestration`、无子进程；`infra/` 成员 = 既有六者 + `notify-channel`，无 `infra/api`；reqwest 提为 workspace 直接依赖取锁内既有版本（`Cargo.lock` 净新增包数为 0） | `Backend.Infra.NotifyChannel`（模块级：`static_guard_test.rs` Cargo 依赖面行）；`Backend.Infra.Store`（模块级：`lib_test.rs` / `store_test.rs` 全局库注册与维度隔离行）；`Cargo.lock` 净新增包数属命令面读数（`## 不可测试项 4`） |
| AC-11 | **版本与范围纪律**：`packages/desktop/package.json` patch +1（落地时相对 HEAD 现 `0.8.23` → `0.8.24`）；`tauri.conf.json` 仍引用 `../package.json`；`src-tauri/Cargo.toml` crate 版本行不随动；`openspec/specs/` 下除本变更 7 份 delta 外零 diff | 无直接测试单元（`package.json` 版本无单测约定，见 `## 不可测试项 4`）；`src-tauri/Cargo.toml` crate 版本行不随动由 `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs` 的 Cargo 依赖面行断言 |
| AC-12 | **零 delta 面**：`KNOWN_KEYS` / `config.schema.json` 零 diff；`RunUpdate` / `RunNotice` 线面与 `notify.rs` 投影零 diff；`NotificationRecord` 收件箱读面与 `src/lib/notify.ts` 门面零 diff；`crates/core/notification` 零 diff | 无测试变更（`Backend.Core.Notification` 三件套见 `## 不可测试项 2`；零改动反向锚 = 既有 `crates/core/notification/src/lib_test.rs` / `store/src/notification_test.rs` / `src/lib/notify.test.ts` 原样复跑，见 `## 不可测试项 2` / `7`） |

> **覆盖方式归处（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）**:
> - AC-1 → `Backend.Infra.NotifyChannel` 章 `ChannelSink::deliver()` / `channel_sink()` / `run_worker()` 全部行 + `static_guard_test.rs` 零 Tauri 行；`Backend.Shell` 章 `NotificationBus::new()` 三 sink 顺序行与源码自证行。
> - AC-2 → `Backend.Infra.NotifyChannel` 章 `builtin_credentials()` / `Credentials()` / `静态护栏` 字面与 CI 行 + `worker_test.rs` 凭证缺行；`Backend.Shell` 章 `notification_channel_test()` / `notification_channel_authorize()` 凭证未内置行。
> - AC-3 → `Backend.Infra.Store` 章 `NotificationChannelRecord()` / `default_wps()` / `get_notification_channel()` / `save_notification_channel()` / `dimension_of()` / `global_models()` / `MODEL_ENTRIES` / `describe` 行 + `envelope_test.rs` 的 `query` 带 `where` walk 通路行 + `db_tool_test.rs` / `loop_test.rs` 的 `db_tables` 全局清单随动行；`Backend.Shell` 章四命令全部行与 `db_models()` 全局清单随动行；`Backend.Infra.NotifyChannel` 章 `ChannelError()` 行。
> - AC-4 → `Backend.Infra.NotifyChannel` 章 `request_device_code()` / `poll_device_authorization()` / `DeviceCode()` / `ReceiverInfo()` 行；`Backend.Shell` 章 `notification_channel_authorize()` / `DeviceAuthEvent()` / `ChannelReceiver()` 行；`Desktop.Views.Settings` 章授权进行中禁用 / 回填行。
> - AC-5 → `Desktop.Views.Settings` 章全部行（含 opener 调用点登记）；`Desktop.Shell` 章 `/settings` 路由行与 `nav-settings` 行。
> - AC-6 → `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs` 零真实客户端构造行 + `api_test.rs` 假传输行 + `worker_test.rs` 虚拟时间行。
> - AC-7 → `Backend.Shell` 章 `all_commands!` / `lib_test.rs` / `bindings/mod_test.rs` / `ipc-contract.test.ts` / `ipc.test.ts` 行。
> - AC-8 → `Desktop.Shell` 章 `AppRoutes()` / `AppSidebar()` 行。
> - AC-9 → `## 不可测试项 9`；契约资产读盘核对行落 `Backend.Infra.NotifyChannel` 章 `lib_test.rs`。
> - AC-10 → `Backend.Infra.NotifyChannel` 章 `静态护栏` Cargo 依赖面行；`Backend.Infra.Store` 章维度隔离行。
> - AC-11 → `## 不可测试项 4`；Cargo 版本行断言落 `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs`。
> - AC-12 → `## 不可测试项 2` / `7`；既有回归锚原样复跑。
> 契约面全覆盖自检见各章 `#### 待测功能` 与 `#### 用例` 的逐条对应（每个 op / 具名类型至少一行用例）。

---

## 单元测试

### Backend.Infra.NotifyChannel -> packages/desktop/src-tauri/crates/infra/notify-channel/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/credentials_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/protocol_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/api_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/sink_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/worker_test.rs / packages/desktop/src-tauri/crates/infra/notify-channel/src/static_guard_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/notify-channel/src/lib.rs`，模型声明值；`resolvedEntry.path` 有值，入口已落盘）⇒ **模块级**、恰一个章节；`lib.rs` / `lib.i.rs` / `Cargo.toml` / `credentials.rs` / `transport.rs` / `reqwest_transport.rs` / `protocol.rs` / `api.rs` / `sink.rs` / `worker.rs` 为模块内文件，登记 `## 间接覆盖`，不另立文件级章节；本章右侧首项 `lib_test.rs` 为入口同级落点（新），其余 6 份 sidecar 同属本模块（均新）。

**测试面**：`crates/infra/notify-channel/src/lib.i.rs` 有效契约（6 op + 10 具名类型）——与 `design.md` 一致性核对通过（见文首）；按过程 4b 取 `archi_detail` 接口面：**6 个操作与 10 个具名类型逐个映射为 `#### 待测功能` 条目**；`design.md` 公共 API 表中非 op 条目（`Credentials::new` / `ChannelSink::deliver` / `HttpTransport::send` / `ReqwestTransport::new`）另起条目；模块内面（协议层纯函数、凭证读点与静态护栏）按 `design.md` C1 / D-3 / D-4 / D-5 / D-7 / D-8 / D-9 / D-12 与修改文件表另起条目。**用例条件**取 `design.md` C1 / D-3…D-9 / D-12 / 数据模型 + `desktop-notification-hub`（外部 IM 渠道投递语义 / 应用凭证构建期内置与机密边界 / 本地与测试不经过 WPS）与 `desktop-crate-layout`（落位 / 依赖 / 传输哑管道 / URL 常量）的 `#### Scenario:` + `desktop-release-pipeline`（CI 注入与守卫）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（新，入口同级） | 公共面再导出 16 声明逐名一致、协议一致性（workspace 根内 `include_str!`）、`HttpTransport` 泛型不装箱、`契约资产读盘核对` 行（协议断言包内直读；5 份模块文档 / 4 份模型声明 toml 为仓库根资产：运行期经 `repo_root()` 读，副本内 `None` 即跳过） |
| `src/credentials_test.rs`（新） | `builtin_credentials()`、`Credentials()` / `Credentials::new()`、Debug 遮蔽、字面护栏（`WPS365_CLIENT_SECRET` 恰一处；产品源码扫描锚 workspace 根 `CARGO_MANIFEST_DIR/../../..`，副本内照常执行） |
| `src/protocol_test.rs`（新） | URL 常量 / 表单编码 / JSON 请求体 / 响应解析 / 错误分类 / `ChannelError()` 11 变体与 Display / 消息文本合成与 1024 截断 / 终态过滤判据 / `DeviceCode()` / `ReceiverInfo()` / `HttpRequest()` / `HttpResponse()` / `TransportError()` |
| `src/api_test.rs`（新） | `request_device_code()` / `poll_device_authorization()` / `send_test_message()`（假传输状态机 + 虚拟时间） |
| `src/sink_test.rs`（新） | `channel_sink()` / `ChannelSink::deliver()`（终态过滤 / 满丢弃留痕 / 关闭静默 / 容量 64） |
| `src/worker_test.rs`（新） | `run_worker()`（未就绪静默 / FIFO / 截断 / 配置逐条读 / 5xx 退避 / 网络错误 / 4xx 永久 / 401 重取一次 / token 缓存与过期余量 / 退出不 flush / 日志无凭证；真实 tempdir 全局库） |
| `src/static_guard_test.rs`（新） | `ReqwestTransport` 唯一触点与测试零构造、`*_test.rs` 零真实客户端扫描、Cargo 依赖面（包内 `include_str!` + workspace 根 `Cargo.toml` 运行期读）、CI 守卫步（`.github/workflows/desktop-release.yml` 仓库根资产：运行期经 `repo_root()` 读，副本内 `None` 即跳过）、无 wiremock / `#[ignore]` 真网测试；除 CI 行外扫描锚 workspace 根，副本内照常执行 |

#### 待测功能

- `builtin_credentials()`: 读构建期内置凭证（两枚构建期环境常量任一缺失 / 空白 ⇒ `None`）；本 crate 是两枚环境变量的唯一读取点
- `channel_sink()`: 建容量 64 有界通道 + 渠道 sink（容量单点在本 crate）；返回 `(ChannelSink, Receiver<Notification>)`
- `run_worker()`: 单协程 FIFO worker；凭证缺 / 未启用 / 接收人缺失静默丢弃；组消息（正文 ≤1024 字符截断）→ 应用 token 缓存 → `POST /v7/messages/create`；5xx / 网络瞬态重试 3 次指数退避、4xx 永久仅留痕、401 重取 token 重试一次；退出随 `rx` 关闭（不 flush / 无关停握手）
- `request_device_code()`: `POST /oauth2/device/authorize`（表单 `client_id` + `scope=kso.user_base.read`）→ `DeviceCode`；失败分类见 `ChannelError`
- `poll_device_authorization()`: 按 `interval` 轮询 `POST /oauth2/token`（`authorization_pending` 继续、`slow_down` 间隔 +5s、`access_denied` / `expired_token` 终态），按 `expires_in` 自行截止；成功后 `GET /v7/users/current` 取 open_id 与姓名；用户 token 用完即弃
- `send_test_message()`: 应用身份（`client_credentials`）向指定接收人发固定文本测试消息；失败分类见 `ChannelError`（`Display` 即指引串）
- `Credentials()`: 凭证载体（两字段 `pub(crate)`；不 derive `Debug`、手写遮蔽；不落库 / 不进日志）
- `Credentials::new()`（design API，非 op）: 假凭证 / 测试构造入口
- `HttpRequest()`: 请求哑管道载荷 `{ method, url, headers, body: Vec<u8> }`
- `HttpResponse()`: 响应回执 `{ status: u16, body: Vec<u8> }`
- `TransportError()`: 网络层错误 `{ message: String }`（不含凭证 / 请求体）
- `HttpTransport()`: 传输缝 trait（RPITIT `send`，业务函数对 `T: HttpTransport` 泛型传递、不装箱）
- `HttpTransport::send()`（design API，trait 方法）: 只收发字节（不解析 JSON、不判状态码）
- `ReqwestTransport()`: 唯一真实传输实现（全 crate 唯一出现 reqwest 类型处；测试 MUST NOT 构造）
- `ReqwestTransport::new()`（design API，非 op）: 唯一真实传输构造（仅壳侧装配 / 命令调用）
- `ChannelSink()`: 外部 IM 渠道 sink（实现 `notification::Sink`）
- `ChannelSink::deliver()`（design API，trait 实现）: 终态过滤（`kind = Event` ∧ `level ∈ {Success, Error}`）→ `try_send`；`Full` 丢弃 + 一行 `eprintln!`；`Closed` 静默
- `DeviceCode()`: 设备码授权首跳产物（六字段；不 derive `Debug`）
- `ReceiverInfo()`: 授权取回的接收人信息（`receiver_id` / `receiver_name` 可空）
- `ChannelError()`: 11 变体封闭词表 + `Display` 中文指引串（不含凭证）
- `协议层纯函数（design C1 / D-3 / D-7 / D-12）`: URL 常量（生产常量、无 env 注入）/ 表单编码（`serde_urlencoded`）/ JSON 请求体拼装 / 响应解析 / 错误分类 / 消息文本合成与 1024 字符截断 / 终态过滤判据
- `凭证读点与静态护栏（design D-4 / AC-2 / AC-6 / AC-10）`: `option_env!` 唯一读点；`WPS365_CLIENT_SECRET` 字面恰一处（`credentials.rs`）；`*_test.rs` 零真实客户端构造；Cargo 依赖面；CI 守卫步与 env 注入（仓库根资产运行期读 + 副本内跳过；包内源码扫描锚 workspace 根，副本内照常执行）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `builtin_credentials()` 未内置（本地 / 测试构建） | 边界 | 测试构建未设 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 环境变量（`option_env!` 编译期求值） | 返回 `None`（「未内置」）；不 panic、不读运行时 env | 新增 |
| `builtin_credentials()` 唯一读点与字面护栏 | 异常 | 从 **workspace 根**（`CARGO_MANIFEST_DIR/../../..`，即 `packages/desktop/src-tauri`；cargo-mutants 副本内同一相对路径仍可达，不跳过）递归扫描产品源码（排除 `*_test.rs`）中 `WPS365_CLIENT_SECRET` 字面；同扫 `WPS365_CLIENT_ID` | `WPS365_CLIENT_SECRET` 命中恰一处且位于 `crates/infra/notify-channel/src/credentials.rs`（`option_env!`）；协议与其余 `.rs`（含注释 / doc）零命中；`WPS365_CLIENT_ID` 同口径；全仓无真实 secret 字面 | 新增 |
| `Credentials()` 构造与 Debug 遮蔽 | 正向 | `Credentials::new("fake-id", "fake-secret")`；`format!("{:?}", cred)` | 两字段可经 crate 内读取（`pub(crate)`）；`Debug` 输出为固定遮蔽串，不含 `fake-id` / `fake-secret` 原文；不 derive `Debug`（手写 impl） | 新增 |
| `Credentials()` 值边界 | 边界 | 空串 / 超长（>1000 字符）/ 特殊字符（`\n` `\0` emoji）凭证值构造 | 构造不 panic；`Debug` 遮蔽恒不含原文；错误串 / 日志路径不拼接凭证 | 新增 |
| `channel_sink()` 容量 64 单点 | 正向 | `channel_sink()` 返回 `(sink, rx)`；连续投递 64 条终态 Event | 64 条全部入队（`rx.try_recv()` 逐条可得）；容量常量不导出（crate 内单点） | 新增 |
| `channel_sink()` 容量边界 | 边界 | 队列投递 0 条 / 1 条 / 64 条 / 65 条 | 0 条空队列；64 条满（不再有容量）；第 65 条被丢弃且不阻塞 | 新增 |
| `ChannelSink()` 实现 `notification::Sink` | 正向 | 编译锚 + 行为：`ChannelSink` 作为 `Arc<dyn Sink + Send + Sync>` 装配进 `Hub` 并 `publish` 一条终态 Event | `ChannelSink` 实现 `Sink`（`deliver(&self, &Notification)` 同步、无返回值、无 `Result`）；`Hub::publish` 恰投递一次、失败不外抛；`ChannelSink` 经 `channel_sink()` 构造（无独立公共构造入口） | 新增 |
| `ChannelSink::deliver()` 终态过滤 | 正向 / 边界 | 依次投递：`Event + Success`、`Event + Error`、`Event + Warning`、`Event + Info`、`Feedback + Success`、`Feedback + Error`、`Feedback + Info`、`Feedback + Warning` | 仅 `Event` 且 level ∈ {Success, Error} 的 2 条入队；其余 6 条零入队（队列 len 恰 2） | 新增 |
| `ChannelSink::deliver()` 队列满丢弃留痕 | 边界 / 异常 | 队列已满 64 后再投递第 65 条终态通知 | `deliver` 同步返回、不阻塞、不 panic、不重试；队列仍 64 条（前 64 条 FIFO 保留）；留一行 `eprintln!`（含通知 id、不含正文；eprintln 不捕获，以不 panic + 队列不变为判据） | 新增 |
| `ChannelSink::deliver()` 接收端关闭 | 异常 | drop receiver 后投递终态通知 | 静默（`Closed` 不 panic、零错误外抛、不写库） | 新增 |
| `run_worker()` 凭证缺失排空静默 | 异常 | `credentials = None`；队列投 3 条终态 Event；真实全局库已启用 + 有接收人；fake 传输记录请求 | worker 排空 `rx` 并静默丢弃；fake 传输零请求；零报错、零落库 | 新增 |
| `run_worker()` 未启用静默（`enabled = false`） | 边界 | 真实全局库 `enabled = false` 且 receiver 有值；投一条终态 Event | 静默丢弃：fake 传输零请求、零报错、零落库 | 新增 |
| `run_worker()` 接收人缺失静默（空串） | 边界 | 真实全局库 `enabled = true` 且 `receiver_id = ""`；投一条终态 Event | 静默丢弃：fake 传输零请求、零报错、零落库 | 新增 |
| `run_worker()` 接收人缺失静默（空白串） | 边界 | 真实全局库 `enabled = true` 且 `receiver_id = "   "`；投一条终态 Event | 静默丢弃：fake 传输零请求、零报错、零落库 | 新增 |
| `run_worker()` 正常发送链路（FIFO + 请求形状） | 正向 | 全局库 `enabled = true`、`receiver_id = "open-1"`；投 2 条终态 Event（一条 body 非空 / 一条 body None）；fake：`client_credentials` → 200 `{access_token, expires_in}`，`messages/create` → 200 `{code: 0}` ×2 | 单 worker 按 FIFO 顺序发送；请求形状：POST `https://openapi.wps.cn/oauth2/token`（form `grant_type=client_credentials` + `client_id` + `client_secret`）→ POST `https://openapi.wps.cn/v7/messages/create`（`Authorization: Bearer <app token>`；JSON `type: "text"`、`receiver: { type: "user", receiver_id: "open-1" }`、`content: { text: { type: "plain", content: message + "\n" + body } }` / 无 body 时不拼换行）；token 只取一次（进程内缓存） | 新增 |
| `run_worker()` 消息文本 1024 字符截断 | 边界 | message 为 1024 字符（不截断）/ 1025 字符（超长）/ 1023 字符 + emoji（多字节跨界）；`message + "\n" + body` 合计超长 | 正文 ≤ 1024 Unicode 字符；超长取前 1023 字符 + `…`；按 Unicode 字符截断（不劈裂 UTF-8）；未超长逐字保留 | 新增 |
| `run_worker()` 配置逐条读取（不缓存）：改 `enabled = false` | 边界 | 发送第 1 条后修改全局库 `enabled = false`，再投第 2 条 | 第 2 条按最新配置判定（未启用 ⇒ fake 零请求）——逐条 `get_notification_channel()` | 新增 |
| `run_worker()` 配置逐条读取（不缓存）：更换 `receiver_id` | 边界 | 发送第 1 条后修改全局库 `receiver_id`，再投第 2 条 | 第 2 条按最新配置发送，请求 `receiver.receiver_id` 为新值——逐条 `get_notification_channel()` | 新增 |
| `run_worker()` 5xx 指数退避重试 3 次 | 异常 | fake：`messages/create` 连续 4 次 500；`#[tokio::test(start_paused = true)]` 虚拟时间推进 | 共 4 次尝试（初次 + 3 次重试）；退避间隔 1s → 2s → 4s（虚拟时间 `advance` 驱动，不真实等待）；4 次后放弃、留痕一行、不外抛、不重发通知 | 新增 |
| `run_worker()` 网络层瞬态错误连续 4 次同退避 | 异常 | fake：`messages/create` 返回 `TransportError`（连接失败 / 超时）连续 4 次；`#[tokio::test(start_paused = true)]` 虚拟时间推进 | 同 5xx 口径（初次 + 3 次，1s/2s/4s）；4 次后放弃、留痕一行 | 新增 |
| `run_worker()` 网络层瞬态错误第 2 次成功 | 异常 | fake：`messages/create` 第 1 次返回 `TransportError`、第 2 次 200 | 第 2 次成功即停止重试并继续消费下一条 | 新增 |
| `run_worker()` 其余 4xx 永久失败仅留痕（`no valid receiver`） | 异常 | fake：`messages/create` 返回 4xx 且业务码 `no valid receiver` | 不重试（恰 1 次尝试）；留痕一行；继续消费下一条（不阻塞队列） | 新增 |
| `run_worker()` 其余 4xx 永久失败仅留痕（`ErrPrivileges`） | 异常 | fake：`messages/create` 返回 4xx 且业务码 `ErrPrivileges` | 不重试（恰 1 次尝试）；留痕一行；继续消费下一条（不阻塞队列） | 新增 |
| `run_worker()` 401 重取 token 重试一次 | 异常 | fake：首次 `messages/create` 返回 401 → `client_credentials` 再取 token → 第二次 `messages/create` 200 | 401 作废 token 缓存、重取 token、重试发送恰一次；token 端点 2 次、messages 端点 2 次；成功收尾 | 新增 |
| `run_worker()` 401 再失败留痕丢弃 | 异常 | fake：`messages/create` 两次均 401 | 重取 token 重试一次后仍 401 ⇒ 留痕一行并丢弃该条（不再第三次尝试、不外抛） | 新增 |
| `run_worker()` token 缓存与过期余量 | 边界 | fake：`client_credentials` 返回 `expires_in = 7200`；连续发 3 条；虚拟时间推进越过 `expires_in - 60s` 后再发 1 条 | 有效期内复用同一 token（token 端点恰 1 次）；过期余量（60s）之后重新取 token（token 端点 +1）；token 不落库（全局库零 token 字段 / 零行） | 新增 |
| `run_worker()` 退出随 `rx` 关闭（不 flush） | 边界 | drop sender 后队列中仍有未消费消息 | worker 随 `rx` 关闭退出：不 flush 剩余队列、无关停握手、不 panic | 新增 |
| `run_worker()` 日志 / 错误不含凭证与请求体 | 异常 | 触发失败路径（401 / 5xx / 4xx）后源码自证 | 日志 / 错误构造不拼接 token、secret、请求体与 `Authorization` 头；`ChannelError::Display` 不含凭证 | 新增 |
| `request_device_code()` 请求形状与响应解析 | 正向 | fake 返回 200 JSON `{device_code, user_code, verification_uri, verification_uri_complete, interval, expires_in}` | 请求：POST `https://openapi.wps.cn/oauth2/device/authorize`，表单含 `client_id` 与 `scope=kso.user_base.read`（`application/x-www-form-urlencoded`）；返回 `DeviceCode` 六字段逐值解析；`interval` 缺省 5 | 新增 |
| `request_device_code()` 失败分类：`invalid_client` | 异常 | fake 返回 `invalid_client` | `Err(ChannelError::InvalidClient)`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：`invalid_scope` | 异常 | fake 返回 `invalid_scope` | `Err(ChannelError::InvalidScope)`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：`400000003` | 异常 | fake 返回 `400000003` | `Err(ChannelError::InvalidScope)`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：HTTP 403 | 异常 | fake 返回 403 | `Err(ChannelError::Http { status: 403, .. })`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：HTTP 500 | 异常 | fake 返回 500 | `Err(ChannelError::Http { status: 500, .. })`（或瞬态归类）；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：非 JSON 响应 | 异常 | fake 返回 200 但响应体非 JSON | `Err(ChannelError::Protocol(..))`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 失败分类：缺必填字段 | 异常 | fake 返回 200 JSON 但缺必填字段（如 `device_code`） | `Err(ChannelError::Protocol(..))`；`Display` 为中文指引串且不含凭证 | 新增 |
| `request_device_code()` 入参边界：空凭证 | 边界 | `Credentials::new("", "")` | 表单经 `serde_urlencoded` 正确转义（不手拼）；请求照常发出；无 panic | 新增 |
| `request_device_code()` 入参边界：超长 client_id | 边界 | client_id 超长（>1000 字符） | 表单经 `serde_urlencoded` 正确转义（不手拼）；请求照常发出；无 panic | 新增 |
| `request_device_code()` 入参边界：特殊字符 secret | 边界 | secret 含 `&` `=` `%` `+` 空格 | 表单经 `serde_urlencoded` 正确转义（不手拼）；请求照常发出；无 panic | 新增 |
| `poll_device_authorization()` `authorization_pending` ×N → `access_token` | 正向 | fake：token 端点先返回 `authorization_pending` ×3，第 4 次返回 `access_token`；`users/current` 返回 `{data: {id, user_name}}`；虚拟时间 | 按 `interval`（缺省 5s）轮询（虚拟时间推进）；成功后 GET `https://openapi.wps.cn/v7/users/current`（`Authorization: Bearer <user token>`）取 `receiver_id = data.id` / `receiver_name = data.user_name`；返回 `ReceiverInfo` | 新增 |
| `poll_device_authorization()` `slow_down` 递增间隔 | 边界 | fake：token 端点返回 `slow_down` 一次后 `access_token` | 下一次轮询间隔 = 原间隔 + 5s（虚拟时间推进量断言）；不报错 | 新增 |
| `poll_device_authorization()` `access_denied` 终态 | 异常 | fake：token 端点返回 `access_denied` | `Err(ChannelError::AccessDenied)`；停止轮询、零 `users/current` 请求 | 新增 |
| `poll_device_authorization()` `expired_token` 终态 | 异常 | fake：token 端点返回 `expired_token` | `Err(ChannelError::DeviceCodeExpired)`；停止轮询、零 `users/current` 请求 | 新增 |
| `poll_device_authorization()` `expires_in` 截止 | 边界 | `DeviceCode.expires_in = 30`（短窗），fake 恒返回 `authorization_pending`；虚拟时间推进到窗口终点 | 到点返回 `Err(ChannelError::DeviceCodeExpired)`；不留悬挂轮询；轮询次数与间隔一致 | 新增 |
| `poll_device_authorization()` 用户 token 用完即弃 | 边界 | 成功授权后检查全局库与后续发送路径 | 用户 token 只用于 `users/current`；不落库、不缓存进应用 token 缓存；后续发送仍走应用身份（`client_credentials`） | 新增 |
| `poll_device_authorization()` 异常响应：`users/current` 非 JSON | 异常 | `users/current` 返回非 JSON | `Err(ChannelError::Protocol(..))`（中文指引串，不含凭证） | 新增 |
| `poll_device_authorization()` 异常响应：缺 `data.id` | 异常 | `users/current` 返回 JSON 但缺 `data.id` | `Err(ChannelError::Protocol(..))`（中文指引串，不含凭证） | 新增 |
| `poll_device_authorization()` 网络层 `TransportError` | 异常 | `users/current` 返回网络层 `TransportError` | `Err(ChannelError::Transport(..))`（中文指引串，不含凭证） | 新增 |
| `send_test_message()` 固定文本与请求形状 | 正向 | fake：`client_credentials` 200 → `messages/create` 200 `{code: 0}`；`receiver_id = "open-1"` | 请求序列：token（应用身份）→ POST `https://openapi.wps.cn/v7/messages/create`（`Authorization: Bearer <app token>`；JSON `type: "text"`、`receiver: { type: "user", receiver_id: "open-1" }`、`content.text = { type: "plain", content: "【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。" }`）；返回 `Ok(())` | 新增 |
| `send_test_message()` 失败分类：`no valid receiver` | 异常 | fake 返回 `no valid receiver` | `Err(ChannelError::NoValidReceiver)`；`Display` 含可用范围中文指引；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：`invalid_scope` | 异常 | fake 返回 `invalid_scope` | `Err(ChannelError::InvalidScope)`；`Display` 含权限审批中文指引；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：`ErrPrivileges` | 异常 | fake 返回 `ErrPrivileges` | `Err(ChannelError::Privileges)`；`Display` 含企业套餐权益中文指引；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：`403000001` | 异常 | fake 返回 `403000001` | `Err(ChannelError::Privileges)`；`Display` 含企业套餐权益中文指引；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：`invalid_client` | 异常 | fake 返回 `invalid_client` | `Err(ChannelError::InvalidClient)`；`Display` 含凭证无效或已重置中文指引；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：HTTP 500 | 异常 | fake 返回 500 | `Err(ChannelError::Http { status: 500, .. })`；`Display` 为中文指引串；不含凭证原文 | 新增 |
| `send_test_message()` 失败分类：非 JSON 响应 | 异常 | fake 返回 200 但响应体非 JSON | `Err(ChannelError::Protocol(..))`；`Display` 为中文指引串；不含凭证原文 | 新增 |
| `send_test_message()` 接收人入参边界：空串 | 边界 | `receiver_id = ""` | `Err(ChannelError::InvalidInput(..))`（显式错误）；错误串不含凭证 | 新增 |
| `send_test_message()` 接收人入参边界：空白串 | 边界 | `receiver_id = "   "` | `Err(ChannelError::InvalidInput(..))`（显式错误）；错误串不含凭证 | 新增 |
| `send_test_message()` 接收人入参边界：超长 | 边界 | `receiver_id` 超长（>1000 字符） | 按传入值编码发送、不 panic；错误串不含凭证 | 新增 |
| `send_test_message()` 接收人入参边界：特殊字符 | 边界 | `receiver_id` 含 `\n` / `\0` / emoji | 按传入值编码发送、不 panic；错误串不含凭证 | 新增 |
| `ChannelError()` 11 变体与 Display | 正向 | 穷举 11 变体（`CredentialsAbsent` / `InvalidClient` / `InvalidScope` / `Privileges` / `NoValidReceiver` / `AccessDenied` / `DeviceCodeExpired` / `Transport` / `Http{status, detail}` / `Protocol` / `InvalidInput`） | 每变体 `Display` 非空中文指引串；`CredentialsAbsent` 引导「设 env 再构建或装正式版」；全部串不含凭证；词表封闭（零第 12 变体） | 新增 |
| `DeviceCode()` 字段面与不 derive Debug | 正向 | 构造 `DeviceCode` 六字段；检查 Debug 实现 | 六字段逐值可读；不 derive `Debug`（不暴露 `device_code`） | 新增 |
| `DeviceCode()` 字段边界 | 边界 | `device_code` / `user_code` / `verification_uri` / `verification_uri_complete` ∈ {"", 超长（>1000 字符）, 含 `\n` `\0` emoji}；`interval` / `expires_in` ∈ {0, -1, i64::MAX}（Rust `i64` 无 NaN / ±Infinity 态） | 构造与读取不 panic、逐值保真；`Debug` 仍不暴露 `device_code` | 新增 |
| `ReceiverInfo()` 字段面（`receiver_name` 有值） | 正向 | `receiver_id` 非空、`receiver_name = Some("张三")` | 字段逐值相等 | 新增 |
| `ReceiverInfo()` `receiver_name: Option<String>` 的 `None` 态 | 边界 | `receiver_id` 非空、`receiver_name = None` | `None` 合法、字段逐值相等；不 panic | 新增 |
| `ReceiverInfo()` 字段边界 | 边界 | `receiver_id` ∈ {"", 超长（>1000 字符）, 含 `\n` emoji}；`receiver_name` ∈ {Some(""), Some(超长), None} | 逐字保真、不 panic | 新增 |
| `HttpRequest()` 字段面（空容器态） | 边界 | `HttpRequest { method, url, headers: vec![], body: vec![] }` | `method` / `url` 逐值可读；`headers` 为 `Vec<(String, String)>` 空向量（len 0）；`body` 为 `Vec<u8>` 空向量（len 0） | 新增 |
| `HttpRequest()` `headers: Vec<(String, String)>` 单元素态 | 边界 | `headers = vec![("Authorization".into(), "Bearer t".into())]` | 长度 1；name / value 对逐值保真 | 新增 |
| `HttpRequest()` `headers: Vec<(String, String)>` 多元素态 | 正向 | `headers` 含多对（`Content-Type` + `Authorization` + 自定义头） | 长度等于对数；多元素逐对保真、顺序保持 | 新增 |
| `HttpRequest()` `headers: Vec<(String, String)>` 超大列表 | 边界 | `headers` 含 >100 对（含超长 value >1000 字符） | 构造与读取不 panic、不截断；逐元素保真（`Vec<T>` 非 `Option`，无 `None` 态） | 新增 |
| `HttpRequest()` `body: Vec<u8>` 单元素态 | 边界 | `body = vec![0u8]` | 长度 1、字节值逐位相等 | 新增 |
| `HttpRequest()` `body: Vec<u8>` 多元素态 | 正向 | `body` 为表单 / JSON 编码后的多字节（含 UTF-8 多字节序列） | 长度相等、逐字节保真 | 新增 |
| `HttpRequest()` `body: Vec<u8>` 超大字节体 | 边界 | `body` 超长（>64KB） | 构造与读取不 panic、不截断；逐字节保真（`Vec<T>` 非 `Option`，无 `None` 态） | 新增 |
| `HttpResponse()` 字段面（空 body 态） | 边界 | `HttpResponse { status: 200, body: vec![] }` | `status` 逐值可读；`body` 为空 `Vec<u8>`（len 0） | 新增 |
| `HttpResponse()` `body: Vec<u8>` 单元素态 | 边界 | `body = vec![0x7b]` | 长度 1、字节值逐位相等 | 新增 |
| `HttpResponse()` `body: Vec<u8>` 多元素态 | 正向 | `body` 为完整 JSON 响应字节（多字节） | 长度相等、逐字节保真 | 新增 |
| `HttpResponse()` `body: Vec<u8>` 超大字节体 | 边界 | `body` 超长（>64KB） | 构造与读取不 panic、不截断；逐字节保真（`Vec<T>` 非 `Option`，无 `None` 态） | 新增 |
| `HttpResponse()` `status: u16` 边界 | 边界 | `status ∈ {0, 200, 204, 301, 400, 401, 403, 500, 65535}` | 逐值可读、不 panic；状态码判定归协议层不归传输层 | 新增 |
| `TransportError()` 字段面 | 正向 | 构造 `TransportError { message: "连接超时".into() }` | `message` 逐字可读；不含凭证与请求体 | 新增 |
| `TransportError()` `message: String` 边界 | 边界 | `message` ∈ {"", 超长（>1000 字符）, 含 `\n` `\0` emoji} | 逐字保真、不 panic；不含凭证与请求体 | 新增 |
| `HttpTransport()` 泛型不装箱与 `HttpTransport::send()` | 正向 | 业务函数对 `T: HttpTransport` 泛型调用（编译锚）；fake 实现 trait 记录 `HttpRequest` | 请求记录与 fake 应答 FIFO 逐条对应；无 `Arc<dyn HttpTransport>` 装箱（源码自证） | 新增 |
| `ReqwestTransport()` 唯一触点（crate 源码扫描） | 异常 | 从 workspace 根（`CARGO_MANIFEST_DIR/../../..`，副本内仍可达）递归扫描产品源码（排除 `*_test.rs`）：`reqwest` 类型仅出现在 `reqwest_transport.rs` | 静态扫描零命中其他文件（URL 字面量断言允许） | 新增 |
| `ReqwestTransport::new()` 测试零构造 | 异常 | 从 workspace 根（`CARGO_MANIFEST_DIR/../../..`）扫描 `*_test.rs`：`ReqwestTransport` / `reqwest::Client` / `reqwest::get` 构造 | 零命中；`ReqwestTransport::new()` 仅壳侧调用（`NotificationBus::new` / 命令面），测试零构造 | 新增 |
| `协议层纯函数` URL 常量与无 env 注入 | 正向 | 读 protocol 常量与源码 | 四 URL 常量逐字：`https://openapi.wps.cn/oauth2/token` / `/oauth2/device/authorize` / `/v7/users/current` / `/v7/messages/create`；源码零 env 注入 base URL 读取面 | 新增 |
| `协议层纯函数` 表单编码与 JSON 请求体 | 正向 / 边界 | 特殊字符 client_id / secret（`&` / `=` / `%` / `+` / 空格）；消息文本含 `\n` / emoji | 表单经 `serde_urlencoded` 编码（键序稳定、值正确转义）；JSON 请求体键面 `type` / `receiver` / `content`（`receiver.receiver_id`、`content.text.type = "plain"`、`content.text.content`）与 `explore.md` §1 实测成功体一致 | 新增 |
| `协议层纯函数` 错误分类：`invalid_client` | 异常 | 输入 `invalid_client` | 映射 `ChannelError::InvalidClient` | 新增 |
| `协议层纯函数` 错误分类：`invalid_scope` | 异常 | 输入 `invalid_scope` | 映射 `ChannelError::InvalidScope` | 新增 |
| `协议层纯函数` 错误分类：`400000003` | 异常 | 输入 `400000003` | 映射 `ChannelError::InvalidScope` | 新增 |
| `协议层纯函数` 错误分类：`403000001` | 异常 | 输入 `403000001` | 映射 `ChannelError::Privileges` | 新增 |
| `协议层纯函数` 错误分类：`ErrPrivileges` | 异常 | 输入 `ErrPrivileges` | 映射 `ChannelError::Privileges` | 新增 |
| `协议层纯函数` 错误分类：`no valid receiver` | 异常 | 输入 `no valid receiver` | 映射 `ChannelError::NoValidReceiver` | 新增 |
| `协议层纯函数` 错误分类：`access_denied` | 异常 | 输入 `access_denied` | 映射 `ChannelError::AccessDenied` | 新增 |
| `协议层纯函数` 错误分类：`expired_token` | 异常 | 输入 `expired_token` | 映射 `ChannelError::DeviceCodeExpired` | 新增 |
| `协议层纯函数` 错误分类：`authorization_pending` | 异常 | 输入 `authorization_pending` | 继续轮询信号（不报错） | 新增 |
| `协议层纯函数` 错误分类：`slow_down` | 异常 | 输入 `slow_down` | 继续轮询信号（间隔 +5s） | 新增 |
| `协议层纯函数` 错误分类：未知业务码 | 异常 | 输入未知业务码（不在词表内） | 归 `Http` / `Protocol`；不 panic | 新增 |
| `协议层纯函数` 消息合成与截断 | 边界 | 合成 `message + "\n" + body`（body 非空 / 空串 / None）；1024 字符边界；超长；emoji 跨界 | 超长取 1023 + `…`；空 body 不拼换行；Unicode 字符计数；逐字保真 | 新增 |
| `静态护栏` Cargo 依赖面 | 异常 | 包内清单 `include_str!("../Cargo.toml")`（workspace 根内，编译期合法）+ 壳清单经 workspace 根（`CARGO_MANIFEST_DIR/../../..`）运行期读 `Cargo.toml`（副本内仍在，不跳过） | notify-channel workspace 内依赖恰 `notification` + `store`；外部 `reqwest` / `serde_json` / `serde_urlencoded` / `tokio`（features 含 `time`）；零 `tauri` / `config` / `workflow` / `orchestration` / 子进程；壳依赖含 `notify-channel = { workspace = true }`（带用途注释）；workspace members 含 `crates/infra/notify-channel`、workspace deps 含 `notify-channel` / `reqwest` / `serde_urlencoded`；`src-tauri/Cargo.toml` crate 版本行不随动 | 新增 |
| `静态护栏` CI 守卫步与注入（`.github/workflows/desktop-release.yml`） | 正向 / 异常 | **运行期**经 `repo_root()` 读 `.github/workflows/desktop-release.yml`（仓库根资产：`repo_root()` 自 `CARGO_MANIFEST_DIR` 上溯找 `.dev-team` + `openspec` 标记，返回 `None`（cargo-mutants 副本）即 `return` 跳过本用例；MUST NOT `include_str!` 跨出 workspace 根）：build job 含缺 secret 守卫步（`[ -n "$WPS365_CLIENT_ID" ]` 与 `[ -n "$WPS365_CLIENT_SECRET" ]` 任一空 `exit 1`）；`tauri-action` env 含两枚 secret；无 echo env 值、无 `set -x`、无 dev 侧参数（`--debug` / `--no-bundle` / `CARGO_TARGET_DIR` / `DEV_TEAM_DATA_ROOT`） | 守卫步与 env 逐字在场；日志零泄漏断言（零 `echo $WPS` / `set -x`） | 新增 |
| `静态护栏` 零真实客户端构造（`*_test.rs` 扫描） | 异常 | 从 workspace 根（`CARGO_MANIFEST_DIR/../../..`，副本内仍可达，**不跳过**）递归扫描 `crates/infra/notify-channel/src/*_test.rs` 与壳 / 存储 `*_test.rs`：`reqwest::Client` / `reqwest::get` / `ReqwestTransport::new` | 零命中；无 `#[ignore]` 真网测试；无 wiremock / 本地 mock 服务依赖（dev-deps 零 wiremock） | 新增 |
| `静态护栏` 公共面再导出 16 声明与协议一致性 | 正向 | `include_str!("lib.rs")` 与协议 `include_str!("lib.i.rs")`（均为 workspace 根内文件，编译期 `include_str!` 合法） | 6 op + 10 类型再导出逐名一致（`Credentials` / `builtin_credentials` / `HttpRequest` / `HttpResponse` / `TransportError` / `HttpTransport` / `ReqwestTransport` / `ChannelSink` / `channel_sink` / `DeviceCode` / `ReceiverInfo` / `ChannelError` / `request_device_code` / `poll_device_authorization` / `send_test_message` / `run_worker`）；crate doc 含三条不变量与零 Tauri / 零子进程 / 零配置边界 | 新增 |
| `契约资产读盘核对`（协议部分，包内直读） | 正向 | 3 份协议均以 workspace 根内 `include_str!` 读（`lib.i.rs` / `../../../../src/lib.i.rs` / `../../store/src/lib.i.rs`；副本内仍在，**不跳过**） | 协议文件含 16 / 4+3 / `NotificationChannelRecord` 声明 | 新增 |
| `契约资产读盘核对`（模块文档与模型声明，仓库根资产） | 回归 | **运行期**经 `repo_root()` 读 5 份模块文档（`NotifyChannel.md` / `Settings.md` / `Shell.md` / `Store.md` / `Desktop/Shell.md`）与 4 份模型声明 toml（`NotifyChannel.toml` / `Settings.toml` / `Shell.toml` / `Desktop/Shell.toml`）在盘；`repo_root()` 返回 `None`（cargo-mutants 副本）即 `return` 跳过本用例（与协议断言拆成独立用例，跳过不连带吞掉包内断言）；MUST NOT `include_str!` 跨出 workspace 根 | 文档含关键措辞（三 sink / 队列 64 / 授权事件流 / 接收人只读 / `/settings` 路由）；模型声明含 2 新元素 + 5 新边与四边 `relation.apis` / `relation.types`（含 `Desktop.Shell → Desktop.Views.Settings` 边，D-18 修订） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| HTTP 传输边界（进程边界） | 脚本化 fake `HttpTransport`（FIFO 应答 + 请求记录，可造 `TransportError` 与延迟）；**不构造 `ReqwestTransport`**、不起本地 mock 服务、不引 wiremock | `api_test.rs` / `worker_test.rs` 全部网络行 |
| 本地库（进程边界） | 真实 `tempfile::TempDir` + `Store::open_global`（全局库实例）；维度隔离用 `Store::open_workspace`；不替身 `Store` | `worker_test.rs` 配置读取 / 未就绪静默 / 真实库行 |
| 时钟（运行环境） | tokio 虚拟时间：`#[tokio::test(start_paused = true)]` + `tokio::time::advance`（退避 1s/2s/4s、轮询间隔、`expires_in` 截止、token 过期余量）；不真实 sleep | `worker_test.rs` / `api_test.rs` 退避与轮询行 |
| 凭证（注入依赖） | `Credentials::new("fake-id", "fake-secret")` 显式入参（`Option<Credentials>`）；`builtin_credentials()` 依赖编译期 env（测试构建未设 ⇒ `None`），不 mock | `api_test.rs` / `worker_test.rs` / `credentials_test.rs` |
| 进程边界（`eprintln!`） | 不捕获标准错误输出；判据取「不 panic / 不阻塞 / 队列与库状态不变」 | `ChannelSink::deliver()` 满丢弃留痕 / worker 留痕行 |
| 文件系统 / 构建清单（静态扫描） | 包内文件（`Cargo.toml` / `lib.rs` / `lib.i.rs` / 测试源码）用 `include_str!`（仅 workspace 根内）；仓库根资产（`.dev-team/**` 文档与 toml、`.github/workflows/desktop-release.yml`）运行期经 `repo_root()` 读且副本内（`None`）跳过；包内源码扫描锚 workspace 根（`CARGO_MANIFEST_DIR` 相对）不跳过；不替身 | `static_guard_test.rs` / `lib_test.rs` / `credentials_test.rs` 全部行 |
| 内部模块 | 零 mock：`protocol` / `api` / `sink` / `worker` / `transport` 真实组合 | 全部行 |

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/notifications/mod_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs / packages/desktop/src-tauri/src/commands/db/mod_test.rs / packages/desktop/src/lib/ipc-contract.test.ts / packages/desktop/src/lib/ipc.test.ts

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**、恰一个章节；`commands/notifications/mod.rs` / `commands/notifications/channel.rs` / `commands/mod.rs` / `lib.i.rs` 为模块内文件，登记 `## 间接覆盖`，不另立文件级章节；本章右侧含入口同级 `lib_test.rs`（既有，改）与 `design.md` 修改文件表明列的三份随动测试（`commands/notifications/mod_test.rs` / `bindings/mod_test.rs` / `commands/db/mod_test.rs`——后者 D-22 回溯补登：Store 新增 `native_model(id = 21)` 全局模型 ⇒ `db_models` 全局清单 user 四 → 五行，模型归属 `Backend.Shell`，`archi_resolve` `via = path`、`excluded = **/*_test.rs`），以及无归属测试文件 `packages/desktop/src/lib/ipc-contract.test.ts`（模型归属 `Desktop` 包根；其变更面 = 四新命令的 `Channel<DeviceAuthEvent>` 形参 → `channelCommands` 增 `notificationChannelAuthorize`，与 `bindings/mod_test.rs` 同源同一生成面）与 `packages/desktop/src/lib/ipc.test.ts`（模型归属 `Desktop` 包根，D-23 回溯补登；其变更面 = 生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled` 经 `NotificationChannelView.channel` 传递）⇒「生成绑定文本面零 `enabled`」断言须收窄到 `archiApiCheck` DTO，与 `bindings/mod_test.rs` 同源同一生成面；`Desktop.GeneratedBindings` 属禁止修改模块不立章节，见 `## 不可测试项 5`）。

**测试面**：`packages/desktop/src-tauri/src/lib.i.rs` 有效契约（79 op + 31 具名类型）——与 `design.md` 一致性核对通过（见文首；4 新 op + 3 新类型逐名一致，`NotificationBus::new` 为类型 `NotificationBus` 的构造方法、协议只钉类型位）。按过程 4b 取 `archi_detail` 接口面：**79 个操作与 31 个具名类型逐个映射为 `#### 待测功能` 条目**（4 新 op / 3 新类型详条，其余按回归口径逐条）；`design.md` 公共 API 表 `NotificationBus::new`（修改，签名不变）另起条目；修改文件表（`all_commands!` 追加、`lib.i.rs`、测试随动）+ C2 / D-6 / D-9 / D-10 / D-11 / D-12 + `desktop-app-shell`（轨道组织 / 外链调用点登记）与 `desktop-notification-hub`（通知渠道配置与命令面）的 `#### Scenario:` 为用例条件来源。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（既有，改） | `all_commands!` 登记面 79 条 / 尾锚 `notification_channel_authorize` 行；壳层入口出口面回归 |
| `src/commands/notifications/mod_test.rs`（既有，改） | `NotificationBus::new()` 三 sink 顺序与 worker spawn 行、四命令行为 / 边界 / 异常行、出线类型行（生成物 `bindings*.ts` 断言运行期读 + 副本内缺文件跳过，MUST NOT `include_str!` 跨出 workspace 根）、既有五命令与装配序断言随动 |
| `src/bindings/mod_test.rs`（既有，改） | 命令 / 包装清单 +4、DTO 清单 +3、通知域登记序与 `notification_` 前缀计数 5 → 9、尾部追加序守卫随动、通知载荷零读状态回归 |
| `src/commands/db/mod_test.rs`（既有，改） | `db_models()` 全局清单 4 → 5 行随动（`db_models_scope_global忽略root仅返回user维度四行且blank_root不影响` 改名「五行」+ 行集增 `("notification_channel", 0)` + 失败消息随动；`两库清单互不混列_跨维度模型名扫描err` 全局行集 / 计数断言随动） |
| `packages/desktop/src/lib/ipc-contract.test.ts`（既有，改） | `channelCommands` 增 `notificationChannelAuthorize`、`channelArgs` 信封面断言随动 |
| `packages/desktop/src/lib/ipc.test.ts`（既有，改） | 零 `enabled` 断言收窄到 `archiApiCheck` DTO（生成绑定新增合法业务字段 `enabled` 随动）；`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变 |

#### 待测功能

- `notification_channel_get()`: 读全局库渠道配置（未配置返回 `default_wps()`）；返回 `NotificationChannelView { channel, credentialsBuiltin }`；workspace 维度库返回 `Err`
- `notification_channel_save()`: upsert 渠道配置（无凭证入参）；trim；`enabled && receiver_id.is_empty()` ⇒ `Err`；`receiver_name` trim 后空 ⇒ `None`；`updated_at = now_millis()`；返回落库记录
- `notification_channel_test()`: `pub async fn` 网络 IO（留 tokio 运行时，不落阻塞池）；接收人空白 / 凭证未内置显式 `Err`；以应用身份发固定测试文本；失败 `Err` 为 `ChannelError::Display` 指引串；不要求 `enabled = true`
- `notification_channel_authorize()`: `pub async fn` 网络 IO；`on_event: Channel<DeviceAuthEvent>`；发起授权 → 下发事件（发送失败即中止、不进入轮询）→ 轮询 → 返回 `ChannelReceiver`；凭证未内置显式 `Err`
- `NotificationBus::new()`（design API，修改）: 签名不变；装配三条 sink（落库 → in-app → 渠道）并 `tauri::async_runtime::spawn(run_worker(...))`；`NotificationBus` 不加泛型；6 处既有调用点零改
- `ChannelReceiver()`: 渠道接收人回填 `{ receiver_id, receiver_name: Option<String> }`（线名 `receiverId` / `receiverName`；授权命令不写库）
- `DeviceAuthEvent()`: 设备码授权事件 `{ verification_uri_complete, user_code, expires_in }`（线名 `verificationUriComplete` / `userCode` / `expiresIn`；`Channel<DeviceAuthEvent>` 载荷）
- `NotificationChannelView()`: 渠道配置读面视图 `{ channel: NotificationChannelRecord, credentials_builtin: bool }`（线名 `channel` / `credentialsBuiltin`；不含凭证值）
- `all_commands! 登记（design 修改文件表）`: 尾部按序追加四条（`notification_channel_get` → `notification_channel_save` → `notification_channel_test` → `notification_channel_authorize`），既有 75 条零位移，总数 75 → 79
- `NotificationBus::new 装配序与 worker spawn（design C2 / D-6）`: sinks 顺序不可颠倒（落库 → in-app → 渠道）；渠道 sink 只入队不阻塞前两个 sink；worker 由壳侧异步运行时起
- `bindings/mod_test.rs 清单守卫（design 修改文件表 / AC-7）`: `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `DTO_TYPES` 随动与尾部追加序守卫
- `ipc-contract.test.ts channelCommands（design `### 无归属` 随动）`: `channelCommands` 增 `notificationChannelAuthorize`
- `ipc.test.ts 零 enabled 断言收窄（design `### 无归属` 随动 / D-23）`: 生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled`）⇒ 全文零 `enabled` 断言收窄到 `archiApiCheck` DTO（`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变）
- `add_workspace()`（既有 op）: 既有行为不变（回归口径）
- `agent_answer()`（既有 op）: 既有行为不变（回归口径）
- `agent_interrupt()`（既有 op）: 既有行为不变（回归口径）
- `agent_queue_prompt()`（既有 op）: 既有行为不变（回归口径）
- `agent_session_transcript()`（既有 op）: 既有行为不变（回归口径）
- `agent_session_watch()`（既有 op）: 既有行为不变（回归口径）
- `agent_sessions()`（既有 op）: 既有行为不变（回归口径）
- `agent_start()`（既有 op）: 既有行为不变（回归口径）
- `agent_steer()`（既有 op）: 既有行为不变（回归口径）
- `agent_stop()`（既有 op）: 既有行为不变（回归口径）
- `archi_api_check()`（既有 op）: 既有行为不变（回归口径）
- `archi_api_format()`（既有 op）: 既有行为不变（回归口径）
- `archi_change_summary()`（既有 op）: 既有行为不变（回归口径）
- `archi_drift()`（既有 op）: 既有行为不变（回归口径）
- `archi_file_tree()`（既有 op）: 既有行为不变（回归口径）
- `archi_graph()`（既有 op）: 既有行为不变（回归口径）
- `archi_module()`（既有 op）: 既有行为不变（回归口径）
- `archive_change()`（既有 op）: 既有行为不变（回归口径）
- `change_flow_answer()`（既有 op）: 既有行为不变（回归口径）
- `change_flow_confirm()`（既有 op）: 既有行为不变（回归口径）
- `change_flow_start()`（既有 op）: 既有行为不变（回归口径）
- `change_flow_stop()`（既有 op）: 既有行为不变（回归口径）
- `change_flow_watch()`（既有 op）: 既有行为不变（回归口径）
- `code_stats()`（既有 op）: 既有行为不变（回归口径）
- `create_change()`（既有 op）: 既有行为不变（回归口径）
- `create_explore_record()`（既有 op）: 既有行为不变（回归口径）
- `db_models()`（既有 op）: 全局清单行集随 Store 新增全局模型随动（user 维度 4 → 5 行，增 `notification_channel`）；命令行为本身不变（全局忽略 root、blank root 同口径、workspace 清单 13 行不变）
- `db_records()`（既有 op）: 既有行为不变（回归口径）
- `delete_agent_instance()`（既有 op）: 既有行为不变（回归口径）
- `delete_agent_provider()`（既有 op）: 既有行为不变（回归口径）
- `delete_change()`（既有 op）: 既有行为不变（回归口径）
- `delete_explore_record()`（既有 op）: 既有行为不变（回归口径）
- `ensure_explore_session()`（既有 op）: 既有行为不变（回归口径）
- `exec_output_path()`（既有 op）: 既有行为不变（回归口径）
- `explore_doc_path()`（既有 op）: 既有行为不变（回归口径）
- `export_bindings()`（既有 op）: 既有行为不变（回归口径）
- `get_change_detail()`（既有 op）: 既有行为不变（回归口径）
- `get_change_test_report()`（既有 op）: 既有行为不变（回归口径）
- `get_default_agent_instance()`（既有 op）: 既有行为不变（回归口径）
- `list_agent_instances()`（既有 op）: 既有行为不变（回归口径）
- `list_agent_providers()`（既有 op）: 既有行为不变（回归口径）
- `list_archi_chat_sessions()`（既有 op）: 既有行为不变（回归口径）
- `list_change_chat_sessions()`（既有 op）: 既有行为不变（回归口径）
- `list_changes()`（既有 op）: 既有行���不变（回归口径）
- `list_config_chat_sessions()`（既有 op）: 既有行为不变（回归口径）
- `list_explore_records()`（既有 op）: 既有行为不变（回归口径）
- `list_model_catalog()`（既有 op）: 既有行为不变（回归口径）
- `list_workspaces()`（既有 op）: 既有行为不变（回归口径）
- `notification_list()`（既有 op）: 既有行为不变（回归口径）
- `notification_mark_all_read()`（既有 op）: 既有行为不变（回归口径）
- `notification_mark_read()`（既有 op）: 既有行为不变（回归口径）
- `notification_record()`（既有 op）: 既有行为不变（回归口径）
- `notification_subscribe()`（既有 op）: 既有行为不变（回归口径）
- `promote_explore()`（既有 op）: 既有行为不变（回归口径）
- `read_artifact()`（既有 op）: 既有行为不变（回归口径）
- `read_exec_command()`（既有 op）: 既有行为不变（回归口径）
- `read_exec_output_delta()`（既有 op）: 既有行为不变（回归口径）
- `read_file()`（既有 op）: 既有行为不变（回归口径）
- `remove_workspace()`（既有 op）: 既有行为不变（回归口径）
- `rename_explore_record()`（既有 op）: 既有行为不变（回归口径）
- `save_agent_instance()`（既有 op）: 既有行为不变（回归口径）
- `save_agent_provider()`（既有 op）: 既有行为不变（回归口径）
- `scan_explores()`（既有 op）: 既有行为不变（回归口径）
- `session_detail()`（既有 op）: 既有行为不变（回归口径）
- `session_tool_surface()`（既有 op）: 既有行为不变（回归口径）
- `set_default_agent_instance()`（既有 op）: 既有行为不变（回归口径）
- `update_check()`（既有 op）: 既有行为不变（回归口径）
- `update_download()`（既有 op）: 既有行为不变（回归口径）
- `update_explore_title()`（既有 op）: 既有行为不变（回归口径）
- `update_explore_workflow_type()`（既有 op）: 既有行为不变（回归口径）
- `update_install()`（既有 op）: 既有行为不变（回归口径）
- `watch_subscribe()`（既有 op）: 既有行为不变（回归口径）
- `watch_unsubscribe()`（既有 op）: 既有行为不变（回归口径）
- `workspace_config()`（既有 op）: 既有行为不变（回归口径）
- `workspace_config_apply()`（既有 op）: 既有行为不变（回归口径）
- `ActiveRunView()`（既有类型）: 字段面不变（回归口径）
- `AgentProviderTuning()`（既有类型）: 字段面不变（回归口径）
- `AppEnvironment()`（既有类型）: 字段面不变（回归口径）
- `ArchiArtifactWriter()`（既有类型）: 字段面不变（回归口径）
- `ChangeDetailUnified()`（既有类型）: 字段面不变（回归口径）
- `CodeStatsReport()`（既有类型）: 字段面不变（回归口径）
- `CodeTotals()`（既有类型）: 字段面不变（回归口径）
- `CreateProgressEvent()`（既有类型）: 字段面不变（回归口径）
- `DataRoot()`（既有类型）: 字段面不变（回归口径）
- `DirNode()`（既有类型）: 字段面不变（回归口径）
- `ExecOutputChunk()`（既有类型）: 字段面不变（回归口径）
- `FileNode()`（既有类型）: 字段面不变（回归口径）
- `FileSlice()`（既有类型）: 字段面不变（回归口径）
- `FileStat()`（既有类型）: 字段面不变（回归口径）
- `FileWatchEvent()`（既有类型）: 字段面不变（回归口径）
- `LanguageStats()`（既有类型）: 字段面不变（回归口径）
- `NotificationBridge()`（既有类型）: 字段面不变（回归口径）
- `NotificationBus()`（既有类型）: 类型位不变（回归口径；`new` 见上条）
- `Probe()`（既有类型）: 字段面不变（回归口径）
- `RootError()`（既有类型）: 字段面不变（回归口径）
- `RootSource()`（既有类型）: 字段面不变（回归口径）
- `Summary()`（既有类型）: 字段面不变（回归口径）
- `TreeEntry()`（既有类型）: 字段面不变（回归口径）
- `UpdateDownloadEvent()`（既有类型）: 字段面不变（回归口径）
- `UpdateInfo()`（既有类型）: 字段面不变（回归口径）
- `UpdateSession()`（既有类型）: 字段面不变（回归口径）
- `WatchRegistry()`（既有类型）: 字段面不变（回归口径）
- `WorkspaceConfigReport()`（既有类型）: 字段面不变（回归口径）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `NotificationBus::new()` 三 sink 顺序 | 正向 | `NotificationBus::new(global_store)`；源码自证 + 行为：投递一条 `Event + Success` | sinks 顺序 = 落库 → in-app → 渠道（`commands/notifications/mod.rs` 源码序断言）；落库恰一行、in-app 订阅端收到；渠道 sink 入队（测试构建凭证未内置 ⇒ worker 静默丢弃、零网络）；`NotificationBus` 不加泛型 | 修改 |
| `NotificationBus::new()` 既有 fixture level = Warning 零噪音 | 回归 | 既有 `event()` fixture（level = Warning）投递 | 渠道过滤不入队（零发送、零等待）；既有 `bus_publish先落库再广播且两sink各恰一次` 等断言语义不变（名称 / 措辞随「三 sink」口径） | 修改 |
| `NotificationBus::new()` worker spawn 在壳侧 | 正向 | 源码自证 `commands/notifications/mod.rs` | `channel_sink()` 与 `run_worker(...)` 调用各一处；`tauri::async_runtime::spawn` 在壳侧；`ReqwestTransport::new()` / `builtin_credentials()` 仅壳侧装配点；crate 本体零 Tauri | 新增 |
| `NotificationBus::new()` 6 处既有调用点零改 | 回归 | 编译面：`main.rs` 1 + `commands/notifications/mod_test.rs` 2 + `commands/change_flow/mod_test.rs` 3 | 调用点均以 `NotificationBus::new(store)` 单参构造（零改动）；既有装配面测试复跑全绿 | 回归 |
| `notification_channel_get()` 未配置返回默认 | 正向 | 空全局库；`notification_channel_get_with(&store)` | 返回 `NotificationChannelView { channel: default_wps(), credentials_builtin: <builtin_credentials().is_some()> }`；`enabled = false`、`receiver_id = ""`、`receiver_name = None`、`updated_at = 0`；不写库（库仍空） | 新增 |
| `notification_channel_get()` 已配置读取与凭证状态 | 正向 | 全局库预置记录（enabled / receiver_id / receiver_name / updated_at）；`notification_channel_get_with(&store)` | 返回逐字段一致；`credentials_builtin` 等于 `builtin_credentials().is_some()`（测试构建 = false）；记录无任何凭证字段 | 新增 |
| `notification_channel_get()` workspace 维度库 Err | 异常 | `notification_channel_get_with(&workspace_store)` | `Err(String)`（store 错误 `.to_string()`）；不静默返回默认、不写库 | 新增 |
| `notification_channel_save()` 保存与读取闭环 | 正向 | `notification_channel_save_with(&store, true, "open-1", Some("张三"))` → `notification_channel_get_with(&store)` | 返回落库记录：`id = kind = "wpsCollaboration"`、`receiver_type = "user"`、`enabled = true`、`receiver_id = "open-1"`、`receiver_name = Some("张三")`、`updated_at = now_millis() > 0`；再 get 逐值一致；二次 save 单行覆盖（库仍 1 行、updated_at 更新） | 新增 |
| `notification_channel_save()` 启用须有接收人：空串 | 异常 | `enabled = true` 且 `receiver_id = ""`（trim 后空） | `Err("启用渠道前请先授权获取接收人")`；零写入（库行数不变） | 新增 |
| `notification_channel_save()` 启用须有接收人：空白串 | 异常 | `enabled = true` 且 `receiver_id = "   "`（trim 后空） | `Err("启用渠道前请先授权获取接收人")`；零写入（库行数不变） | 新增 |
| `notification_channel_save()` 启用须有接收人：换行 | 异常 | `enabled = true` 且 `receiver_id = "\n"`（trim 后空） | `Err("启用渠道前请先授权获取接收人")`；零写入（库行数不变） | 新增 |
| `notification_channel_save()` trim：`receiver_id` 前后空白 | 边界 | `receiver_id = "  open-1  "` | `receiver_id` trim 后落库为 `"open-1"`；`updated_at = now_millis()` | 新增 |
| `notification_channel_save()` `receiver_name` 空白串归一 | 边界 | `receiver_name = Some("   ")` | trim 后空 ⇒ 落库 `receiver_name = None` | 新增 |
| `notification_channel_save()` `receiver_name` 空串归一 | 边界 | `receiver_name = Some("")` | trim 后空 ⇒ 落库 `receiver_name = None` | 新增 |
| `notification_channel_save()` `receiver_name` 非空 trim | 边界 | `receiver_name = Some("  张三  ")` | trim 后落库 `receiver_name = Some("张三")` | 新增 |
| `notification_channel_save()` `receiver_name = None` 落库 None | 边界 | `receiver_name = None`（`Option<&str>` null 态） | 落库 `receiver_name = None`；读回逐值相等 | 新增 |
| `notification_channel_save()` `enabled = false` 且空接收人合法 | 边界 | `enabled = false` 且 `receiver_id = ""` | 保存成功（不触发启用校验）；`updated_at = now_millis()` | 新增 |
| `notification_channel_save()` 无凭证入参 / 记录无凭证字段 | 正向 | 保存后 scan 全局库 `notification_channel` 行 | 命令入参无凭证参数；落库行键面恰 7 个（`id` / `kind` / `enabled` / `receiverType` / `receiverId` / `receiverName` / `updatedAt`），零 secret / token 字段 | 新增 |
| `notification_channel_save()` workspace 维度库 Err | 异常 | `notification_channel_save_with(&workspace_store, …)` | `Err(String)`；零写入 | 新增 |
| `notification_channel_test()` 未配置接收人显式 Err | 异常 | 全局库 `receiver_id = ""`；`notification_channel_test_with(&store, fake, Some(cred))` | `Err("尚未配置接收人：请先点击「授权获取」")`；fake 传输零请求 | 新增 |
| `notification_channel_test()` 凭证未内置显式 Err | 异常 | 全局库已配置接收人；`credentials = None` | `Err` 为 `ChannelError::CredentialsAbsent` 的指引串（含「设 env 再构建或装正式版」口径），不含凭证；fake 传输零请求 | 新增 |
| `notification_channel_test()` 成功发送（不要求 enabled） | 正向 | 全局库 `enabled = false` + receiver 已配置；`credentials = Some(fake)`；fake：token 200 + `messages/create` 200 | 返回 `Ok(())`；fake 记录请求序列（token → `messages/create`；固定测试文本、`receiver.receiver_id` = 配置值）；不要求 `enabled = true`；不写库 | 新增 |
| `notification_channel_test()` 失败映射指引串：`no valid receiver` | 异常 | fake 返回 `no valid receiver` | `Err(String)` 含可用范围中文指引；不含凭证原文；错误为 inline 文案来源 | 新增 |
| `notification_channel_test()` 失败映射指引串：`invalid_scope` | 异常 | fake 返回 `invalid_scope` | `Err(String)` 含权限审批中文指引；不含凭证原文；错误为 inline 文案来源 | 新增 |
| `notification_channel_test()` 失败映射指引串：`ErrPrivileges` | 异常 | fake 返回 `ErrPrivileges` | `Err(String)` 含企业套餐权益中文指引；不含凭证原文；错误为 inline 文案来源 | 新增 |
| `notification_channel_test()` 失败映射指引串：`invalid_client` | 异常 | fake 返回 `invalid_client` | `Err(String)` 含凭证无效或已重置中文指引；不含凭证原文；错误为 inline 文案来源 | 新增 |
| `notification_channel_test()` 异步形态 | 正向 | 签名锚：`pub async fn notification_channel_test(stores: State<WorkspaceStores>) -> Result<(), String>`；`notification_channel_test_with` 为 `pub(crate)` 泛型 async fn | 签名逐字；`#[tauri::command]` + `#[specta::specta]`；不落阻塞池（无 `store_task` 包装 / 无 `spawn_blocking`） | 新增 |
| `notification_channel_authorize()` 授权事件流 | 正向 | `notification_channel_authorize_with(channel, fake, Some(cred))`；fake：device/authorize 200 → token pending ×1 → token 200 → users/current 200；`Channel<DeviceAuthEvent>` 捕获 | 先经 `on_event` 收到一条 `DeviceAuthEvent`（`verificationUriComplete` / `userCode` / `expiresIn` 与 fake 响应逐值一致）；轮询成功后返回 `ChannelReceiver { receiver_id, receiver_name }`；用户 token 不落库（全局库零行 / 零 token 字段） | 新增 |
| `notification_channel_authorize()` 凭证未内置显式 Err | 异常 | `credentials = None` | `Err` 为 `CredentialsAbsent` 指引串；fake 零请求；`on_event` 零事件 | 新增 |
| `notification_channel_authorize()` 事件通道关闭即中止 | 异常 | `on_event` 发送失败（前端通道已关） | 返回 `Err`（授权已取消口径）；不进入轮询（fake 仅 1 次 device/authorize 请求、零 token 请求） | 新增 |
| `notification_channel_authorize()` 授权失败指引串：`access_denied` | 异常 | fake：token 返回 `access_denied` | 返回 `ChannelError::AccessDenied` 的中文指引串 `Err(String)`；不含凭证 | 新增 |
| `notification_channel_authorize()` 授权失败指引串：`expired_token` | 异常 | fake：token 返回 `expired_token` | 返回 `ChannelError::DeviceCodeExpired` 的中文指引串 `Err(String)`；不含凭证 | 新增 |
| `notification_channel_authorize()` 授权失败指引串：`users/current` 网络错误 | 异常 | fake：`users/current` 返回 `TransportError` | 返回 `ChannelError::Transport` 的中文指引串 `Err(String)`；不含凭证 | 新增 |
| `notification_channel_authorize()` 异步形态与 Channel 形参 | 正向 | 签名锚：`pub async fn notification_channel_authorize(on_event: tauri::ipc::Channel<DeviceAuthEvent>) -> Result<ChannelReceiver, String>` | 签名逐字；`Channel<DeviceAuthEvent>` 载荷线名 `verificationUriComplete` / `userCode` / `expiresIn`；不落阻塞池 | 新增 |
| `ChannelReceiver()` 出线类型（`receiverName` 非空） | 正向 | serde 序列化 `ChannelReceiver { receiver_id: "open-1", receiver_name: Some("张三") }`；生成物断言**运行期**读 `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts`（经 `CARGO_MANIFEST_DIR` 上级定位；文件不存在（cargo-mutants 副本）即跳过该断言块，MUST NOT `include_str!` 跨出 workspace 根——否则 dev-team 整包突变体编译失败记 unviable） | 线名 `receiverId` / `receiverName`；`receiverName` = `"张三"`；类型进出线类型集与 zod 表（文件在场时） | 新增 |
| `ChannelReceiver()` `receiver_name: Option<String>` 的 null 态 | 边界 | serde 序列化 `ChannelReceiver { receiver_id: "open-1", receiver_name: None }`；再反序列化往返 | JSON 中 `receiverName` 为 `null`（键仍在场，非缺键）；反序列化 `null` → `None` 往返相等；zod schema 允许 `null`（生成物断言同「运行期读 + 副本内缺文件跳过」口径） | 新增 |
| `ChannelReceiver()` 字段边界 | 边界 | `receiver_id` ∈ {"", 超长（>1000 字符）, 含 `\n` emoji}；`receiver_name` ∈ {Some(""), Some(超长)} | 序列化 / 反序列化往返逐字保真、不 panic | 新增 |
| `DeviceAuthEvent()` 出线类型 | 正向 | serde 序列化三字段；生成物断言**运行期**读 `bindings.ts` / `bindings.zod.ts`（`CARGO_MANIFEST_DIR` 上级定位；文件不存在（cargo-mutants 副本）即跳过该断言块，MUST NOT `include_str!` 跨出 workspace 根） | 线名 `verificationUriComplete` / `userCode` / `expiresIn`；逐值一致；进出线类型集与 zod 表（文件在场时） | 新增 |
| `DeviceAuthEvent()` 字段边界 | 边界 | `verification_uri_complete` / `user_code` ∈ {"", 超长（>1000 字符）, 含 `\n` `\0` emoji}；`expires_in` ∈ {0, -1, i64::MAX} | 序列化 / 反序列化往返逐字保真、不 panic | 新增 |
| `NotificationChannelView()` 出线类型 | 正向 | serde 序列化 `{ channel, credentials_builtin }`；生成物断言**运行期**读 `bindings.ts` / `bindings.zod.ts`（`CARGO_MANIFEST_DIR` 上级定位；文件不存在（cargo-mutants 副本）即跳过该断言块，MUST NOT `include_str!` 跨出 workspace 根） | 线名 `channel` / `credentialsBuiltin`；`channel` 为 camelCase `NotificationChannelRecord`；不含凭证值；进出线类型集与 zod 表（文件在场时） | 新增 |
| `NotificationChannelView()` `credentials_builtin: bool` 两态 | 边界 | `credentials_builtin = true` / `false` | 两态序列化 / 反序列化往返逐值相等（`true` / `false`）；不含凭证值 | 新增 |
| `all_commands!` 尾部追加四条 | 正向 / 边界 | `include_str!("commands/mod.rs")` 与 `crate::all_commands!` 展开 | 条目数 75 → 79；尾部四项按序 `notification_channel_get` → `notification_channel_save` → `notification_channel_test` → `notification_channel_authorize`；既有 75 条零位移（首锚 `list_changes`、原末项 `agent_queue_prompt` 退位）；`pub mod notifications;` 恰一处 | 修改 |
| `lib_test.rs` 登记面尾锚随动 | 正向 | `crate::all_commands!` 展开清单 | 长度 79；末项 `notification_channel_authorize`；倒数第二 `notification_channel_test`；倒数第三 `notification_channel_save`；倒数第四 `notification_channel_get`；原末项 `agent_queue_prompt` 退一位且仍在册；`notification_` 前缀命令恰 9 处（既有 5 + 新 4） | 修改 |
| `bindings/mod_test.rs` 命令 / 包装 / DTO 清单 +4 / +3 | 正向 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `DTO_TYPES` | 四新命令与包装按登记序追加（`notificationChannelGet` / `notificationChannelSave` / `notificationChannelTest` / `notificationChannelAuthorize`）；两清单长度持衡（+4）；`DTO_TYPES` 增 `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`；`dto清单与产物types段全集一致` 复跑相等；既有前缀零位移 | 修改 |
| `bindings/mod_test.rs` 通知域登记序断言随动 | 修改 | 既有 `通知五命令按登记序追加且既有前缀零位移` / `commands登记面通知命令恰五处且模块登记恰一处` | 五命令段保持连续（其后仍 `get_default_agent_instance`）；`notification_` 前缀计数 5 → 9；九条通知命令逐条在册（subscribe / list / mark_read / mark_all_read / record / channel_get / channel_save / channel_test / channel_authorize）；尾部追加序守卫随动（新末条 `notificationChannelAuthorize`） | 修改 |
| `bindings/mod_test.rs` 通知载荷零读状态回归 | 回归 | 既有 `通知载荷出线八字段零读状态且级别联合四字面量` | 原样复跑（`Notification` 载荷不变） | 回归 |
| `ipc-contract.test.ts` `channelCommands` 增 `notificationChannelAuthorize` | 修改 | `channelCommands` 数组 + `channelArgs` 信封面断言 | `channelCommands` 含 `notificationChannelAuthorize`；`channelArgs.notificationChannelAuthorize` 键恰 `['onEvent']` 且值为 `ZodType`；非 Channel 命令表零新增键；`notificationChannelGet` / `Save` / `Test` 在 `channelArgs` 无键 | 修改 |
| `ipc.test.ts` 零 `enabled` 断言收窄到 `archiApiCheck` DTO | 修改 | 既有 `生成绑定文本面零 enabled（类型与 schema 两面同源）` 断言随生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled`，经 `NotificationChannelView.channel` 传递）收窄 | 不再对 `bindings.ts` / `bindings.zod.ts` 全文断言零 `enabled`；收窄到 `archiApiCheck` DTO 面（`parsesApiCheck` 三键 DTO 与「`enabled` 旧报文 → parse 失败」拒收断言不变）；生成绑定含 `NotificationChannelRecord.enabled` 为合法字段 | 修改 |
| `commands/notifications/mod_test.rs` 既有五命令断言随三 sink | 修改 | 既有 `bus_publish先落库再广播且两sink各恰一次` 等 | 断言文案 / 名称随「三 sink」口径；事件 level = Warning 被渠道过滤 ⇒ 既有断言零语义变化（落库 1 行、订阅端 1 条） | 修改 |
| `commands/notifications/mod_test.rs` 真实 bus 三 sink 行为 | 正向 | `app_with(&env)`（真实全局库 + `NotificationBus::new`）投递一条 `Event + Success`；无凭证（测试构建） | 落库 1 行、in-app 订阅端 1 条；渠道 worker 静默丢弃（零网络、零 panic）；bus drop 后 worker 退出（不挂起） | 新增 |
| `commands/notifications/mod_test.rs` 源码自证：三 sink 顺序与 spawn 单点 | 正向 | `include_str!("mod.rs")` 切片 | `sinks` 向量顺序 `StoreNotificationSink` → `InAppSink` → `ChannelSink`；`channel_sink()` 与 `run_worker(...)` 调用各一处；`NotificationBus` 无泛型参数 | 新增 |
| `add_workspace()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_answer()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_interrupt()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_queue_prompt()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_session_transcript()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_session_watch()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_sessions()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_start()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_steer()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `agent_stop()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_api_check()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_api_format()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_change_summary()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_drift()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_file_tree()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_graph()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archi_module()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `archive_change()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `change_flow_answer()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `change_flow_confirm()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `change_flow_start()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `change_flow_stop()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `change_flow_watch()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `code_stats()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `create_change()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `create_explore_record()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `db_models()`（既有 op） | 修改 | Store 新增全局模型（`native_model(id = 21)`）后既有全局清单断言随动：`db_models_scope_global忽略root仅返回user维度四行且blank_root不影响` 改名「五行」+ 行集增 `("notification_channel", 0)` + 失败消息随动；`两库清单互不混列_跨维度模型名扫描err` 全局行集（五行）/ 计数断言随动；blank root 同口径与 workspace 十三行清单不变 | 全局清单 user 五行（workspace / agent_provider / agent_instance / notification / notification_channel，空库计数 0 也列出）；两库清单互不混列；`db_models` 命令行为本身不变 | 修改 |
| `db_records()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `delete_agent_instance()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `delete_agent_provider()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `delete_change()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `delete_explore_record()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `ensure_explore_session()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `exec_output_path()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `explore_doc_path()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `export_bindings()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `get_change_detail()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `get_change_test_report()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `get_default_agent_instance()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_agent_instances()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_agent_providers()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_archi_chat_sessions()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_change_chat_sessions()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_changes()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_config_chat_sessions()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_explore_records()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_model_catalog()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `list_workspaces()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `notification_list()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `notification_mark_all_read()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `notification_mark_read()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `notification_record()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `notification_subscribe()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `promote_explore()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `read_artifact()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `read_exec_command()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `read_exec_output_delta()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `read_file()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `remove_workspace()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `rename_explore_record()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `save_agent_instance()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `save_agent_provider()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `scan_explores()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `session_detail()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `session_tool_surface()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `set_default_agent_instance()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `update_check()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `update_download()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `update_explore_title()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `update_explore_workflow_type()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `update_install()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `watch_subscribe()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `watch_unsubscribe()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `workspace_config()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `workspace_config_apply()`（既有 op） | 回归 | 既有断言原样复跑（本变更不涉其行为） | 既有行为 / 出线形状不变 | 回归 |
| `ActiveRunView()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `AgentProviderTuning()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `AppEnvironment()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `ArchiArtifactWriter()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `ChangeDetailUnified()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `CodeStatsReport()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `CodeTotals()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `CreateProgressEvent()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `DataRoot()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `DirNode()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `ExecOutputChunk()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `FileNode()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `FileSlice()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `FileStat()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `FileWatchEvent()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `LanguageStats()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `NotificationBridge()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `NotificationBus()`（既有类型） | 回归 | 既有类型位 / 字段面断言原样复跑 | 类型位与线名不变 | 回归 |
| `Probe()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `RootError()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `RootSource()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `Summary()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `TreeEntry()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `UpdateDownloadEvent()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `UpdateInfo()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `UpdateSession()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `WatchRegistry()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `WorkspaceConfigReport()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri 运行时边界 | `tauri::test::mock_app()` + `app.manage(WorkspaceStores)` / `app.manage(Arc<NotificationBus>)`；`Channel<DeviceAuthEvent>` 用真实 `tauri::ipc::Channel::new` 捕获出线 JSON（不 mock 转发任务） | `commands/notifications/mod_test.rs` 全部命令行 |
| 本地库（进程边界） | 真实 `tempfile::TempDir` + `WorkspaceStores::open`（全局库实例）/ `Store::open_workspace`（跨维度故障注入面）；不替身 `Store` | `notification_channel_get` / `save` 维度隔离行、bus 行为行 |
| HTTP 传输（注入依赖） | 测试缝 `*_with` 接 `T: HttpTransport` 假传输 + `Option<Credentials>` 假凭证；**不构造 `ReqwestTransport`** | `notification_channel_test` / `notification_channel_authorize` 行 |
| 生成物与清单（静态观察面） | `bindings/mod_test.rs` 既有 `authoritative_snapshot()`（真实 `export_bindings()` + 读盘）+ OS 文件锁；`ipc-contract.test.ts` 真实 import 生成物；**不手写产物副本**；`commands/notifications/mod_test.rs` 的 `bindings*.ts` 断言运行期读（经 `CARGO_MANIFEST_DIR` 上级定位，文件不存在（cargo-mutants 副本）即跳过该断言块，MUST NOT `include_str!` 跨出 workspace 根）；既有 `bindings/mod_test.rs` 对仓库根文件（生成产物 / `dto.ts`）的运行期读取同样「文件不存在即跳过」，不 `expect` / panic | 清单镜像 / 尾部追加序 / `channelCommands` / 出线类型生成物断言行 |
| 源码自证 | `include_str!` 读 `commands/mod.rs` / `commands/notifications/mod.rs` / `lib.rs` | `all_commands!` 尾锚 / 三 sink 顺序行 |
| 内部模块 | 零 mock：`channel.rs` / `notify_channel` / `store` 真实组合（假传输与假凭证为显式入参） | 全部行为行 |

### Backend.Infra.Store -> packages/desktop/src-tauri/crates/infra/store/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/store/src/model_test.rs / packages/desktop/src-tauri/crates/infra/store/src/store_test.rs / packages/desktop/src-tauri/crates/infra/store/src/envelope_test.rs / packages/desktop/src-tauri/crates/infra/store/src/describe_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/store/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**、恰一个章节；`model.rs` / `store.rs` / `envelope.rs` / `lib.rs` / `lib.i.rs` 为模块内文件，登记 `## 间接覆盖`，不另立文件级章节；右侧首项 `lib_test.rs` 为入口同级落点（新，见 `## 不可测试项 3`），其余四份为 `design.md` 修改文件表明列的既有随动测试（`model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs`），以及无归属测试文件 `crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs`（模型归属 `Backend.Infra.AgentRuntime`，不在本变更六组，D-23 回溯补登；其变更面 = Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 清单 17 → 18 行、`scope = user` 4 → 5 行，与 `envelope_test.rs` / `describe_test.rs` 全局模型清单锚同源同一注册表，见 `## 不可测试项 5`）。

**测试面**：`crates/infra/store/src/lib.i.rs` 有效契约（1 op `dimension_of` + 39 具名类型）——类型面与 `design.md` 一致性核对通过（`NotificationChannelRecord` 逐字段一致）；**函数面留白**（`design.md` D-13 明写「接口面留白 / 无可用契约」；`Store::get_notification_channel` / `Store::save_notification_channel` / `NotificationChannelRecord::default_wps` 无对应 op；登记 `## 不可测试项 1`）。按过程 4b 取 `archi_detail` 接口面：**1 个操作与 39 个具名类型逐个映射为 `#### 待测功能` 条目**（`NotificationChannelRecord` 详条，其余按回归口径逐条）；`design.md` 公共 API 表三方法另起条目（测试面取 `design.md` 现行设计）；修改文件表（`model.rs` / `store.rs` / `envelope.rs` / `lib.rs` / `lib.i.rs`）+ C3 / D-13 + `desktop-workspace-store`（全局库与 workspace 库双库布局 / 渠道配置模型维度隔离）与 `desktop-data-dimensions`（通知渠道配置归 user 维度）的 `#### Scenario:` 为用例条件来源。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（新，入口同级） | `NotificationChannelRecord` 出口再导出行、`dimension_of()` 行、`global_models()` 注册与 `MODEL_ENTRIES` 行、`DbDimension::User` doc 行、协议一致性行 |
| `src/model_test.rs`（既有，改） | `NotificationChannelRecord()` id 21 / version 1 / 字段面无凭证 / serde 与 native_model 往返 / 边界 / `default_wps()`；既有 id 注册表断言随动（全册含 21 无冲突） |
| `src/store_test.rs`（既有，改） | `get_notification_channel()` / `save_notification_channel()` 闭环、upsert 单行覆盖、维度隔离、空 / 非法入参；既有全局模型清单 4 → 5 随动 |
| `src/envelope_test.rs`（既有，改） | `MODEL_ENTRIES` 注册行（17 → 18、user 5 行）、`scan("notification_channel")` 信封、`query` 带 `where` 的 `walk` 通路（空库 `Ok(0)` / 一行 `Ok(1)` 计数断言，仿 `session_preamble登记行scan零limit与整页与walk通路` 先例）、空库空分页信封、workspace 零行；既有 entries 清单 / 注册表分组断言随动、通知表登记行（`通知表登记行维度为user且计数与写入量一致`）全局清单 4 → 5 行随动 |
| `src/describe_test.rs`（既有，改） | `describe` 表与字段说明派生、`describe::table(User, "notification_channel")`、ratchet 十八表（样本记录补 `notification_channel`）、USER_TABLES 4 → 5 随动 |
| `crates/infra/agent/src/sdk/db_tool_test.rs`（既有，改；无归属测试文件挂靠） | `db_tables` 清单计数锚随动（17 → 18 行、`scope = user` 4 → 5 行） |
| `crates/infra/agent/src/sdk/loop_test.rs`（既有，改；无归属测试文件挂靠） | `db分派两工具到执行体且结果非错误` 的 `db_tables` 行随动（`rows.len()` 17 → 18、tag「user 4 + workspace 13」→「user 5 + workspace 13」） |

#### 待测功能

- `dimension_of()`: 表名 → 所属数据维度（封闭表注册清单唯一查询入口）；`notification_channel` → `Some(DbDimension::User)`；未知表 → `None`
- `NotificationChannelRecord()`: 通知渠道配置记录（`native_model(id = 21, version = 1)`；camelCase 7 字段 `id` / `kind` / `enabled` / `receiver_type` / `receiver_id` / `receiver_name` / `updated_at`；无凭证字段；表名 `notification_channel`，`User` 维度）
- `NotificationChannelRecord::default_wps()`（design API，非 op）: 未配置默认（`id = kind = "wpsCollaboration"`、`receiver_type = "user"`、`enabled = false`、`receiver_id = ""`、`receiver_name = None`、`updated_at = 0`）
- `Store::get_notification_channel()`（design API，非 op）: 全局库主键直查（`id = "wpsCollaboration"`）；未配置 `Ok(None)`；workspace 库实例返回 `StoreError::Db`
- `Store::save_notification_channel()`（design API，非 op）: 主键 upsert（单行覆盖）；不做业务校验（校验在命令层）；返回落库记录
- `global_models()` 注册（design C3 / 修改文件表）: 全局库模型组增 `define::<NotificationChannelRecord>()`（4 → 5 行）
- `MODEL_ENTRIES` 注册行（design C3 / 修改文件表）: `notification_channel` 行（`User` 维度、key_fields `["id"]`、schema `describe::schema_of::<NotificationChannelRecord>`、scan / walk 两函数——`walk` 经 `Store::query` 带 `where` 条件强制走注册表通路，`total` 为逐条回调计数）
- `describe` 全链派生（design C3）: 表 / 字段说明由 `///` doc 派生，线名 camelCase 归一；db 查看器零模型特定代码
- `DbDimension::User` doc 随动（design 修改文件表 / `lib.i.rs`）: doc 增「通知渠道配置」措辞；枚举两值线名不变
- `envelope_test 通知表登记行随动（design 修改文件表 / D-23）`: `通知表登记行维度为user且计数与写入量一致` 的全局清单断言随 Store 新增全局模型随动（4 → 5 行，`notification_channel` 置末）
- `db_tables 清单计数锚随动（design `### 无归属` 随动 / D-23）`: Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 无参清单 17 → 18 行、`scope = user` 4 → 5 行（`db_tool_test.rs` / `loop_test.rs` 机械随动）
- `AgentEffortTiers()`（既有类型）: 字段面不变（回归口径）
- `AgentEngineKind()`（既有类型）: 字段面不变（回归口径）
- `AgentInstanceRecord()`（既有类型）: 字段面不变（回归口径）
- `AgentModelTiers()`（既有类型）: 字段面不变（回归口径）
- `AgentProviderProtocol()`（既有类型）: 字段面不变（回归口径）
- `AgentProviderRecord()`（既有类型）: 字段面不变（回归口径）
- `AgentRunRecord()`（既有类型）: 字段面不变（回归口径）
- `ChangeActivePhase()`（既有类型）: 字段面不变（回归口径）
- `ChangeRecord()`（既有类型）: 字段面不变（回归口径）
- `ChecklistItemRecord()`（既有类型）: 字段面不变（回归口径）
- `DbDimension()`（既有类型）: 两值线名不变（回归口径）
- `ExploreRecord()`（既有类型）: 字段面不变（回归口径）
- `FieldDoc()`（既有类型）: 字段面不变（回归口径）
- `ModelDoc()`（既有类型）: 字段面不变（回归口径）
- `ModelInfo()`（既有类型）: 字段面不变（回归口径）
- `NotificationRecord()`（既有类型）: 字段面不变（回归口径；收件箱零 diff）
- `PhaseRecord()`（既有类型）: 字段面不变（回归口径）
- `QueryCond()`（既有类型）: 字段面不变（回归口径）
- `QueryError()`（既有类型）: 字段面不变（回归口径）
- `QueryOrder()`（既有类型）: 字段面不变（回归口径）
- `QueryPage()`（既有类型）: 字段面不变（回归口径）
- `QuerySpec()`（既有类型）: 字段面不变（回归口径）
- `RecordEnvelope()`（既有类型）: 字段面不变（回归口径）
- `RecordsPage()`（既有类型）: 字段面不变（回归口径）
- `RunEdgeRecord()`（既有类型）: 字段面不变（回归口径）
- `RunNodeRecord()`（既有类型）: 字段面不变（回归口径）
- `RunRecord()`（既有类型）: 字段面不变（回归口径）
- `SessionConfigSnapshot()`（既有类型）: 字段面不变（回归口径）
- `SessionEventRecord()`（既有类型）: 字段面不变（回归口径）
- `SessionPreambleRecord()`（既有类型）: 字段面不变（回归口径）
- `SessionRecord()`（既有类型）: 字段面不变（回归口径）
- `StepRecord()`（既有类型）: 字段面不变（回归口径）
- `Store()`（既有类型）: 既有方法面不变（回归口径）
- `StoreError()`（既有类型）: 四变体与 Display 不变（回归口径）
- `StoreNotificationSink()`（既有类型）: 字段面不变（回归口径）
- `TableDoc()`（既有类型）: 字段面不变（回归口径）
- `WorkspaceRecord()`（既有类型）: 字段面不变（回归口径）
- `WorkspaceStores()`（既有类型）: 字段面不变（回归口径）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `NotificationChannelRecord()` id / version | 正向 | `<NotificationChannelRecord as native_model::Model>::native_model_id()` / `native_model_version()` | id = 21、version = 1；不补历史空洞（id 14 / 3 仍空缺）；与全局组既有 id（1 / 5 / 6 / 18 等）无冲突 | 新增 |
| `NotificationChannelRecord()` 字段面与无凭证字段 | 正向 | 构造记录并 serde 序列化 | 键面恰 7：`id` / `kind` / `enabled` / `receiverType` / `receiverId` / `receiverName` / `updatedAt`；零 secret / clientSecret / token / apiKey 类字段 | 新增 |
| `NotificationChannelRecord()` serde 与 native_model 往返 | 正向 | `serde_json` 往返 + `native_model::encode` / `decode` | 往返逐字段相等；version = 1；`receiverName` null ↔ None | 新增 |
| `NotificationChannelRecord()` `receiver_name: Option<String>` 的 null 态 | 边界 | `receiver_name = None` 记录 serde 序列化 | JSON 中 `receiverName` 为 `null`（键仍在场，非缺键）；反序列化 `null` → `None` 往返相等 | 新增 |
| `NotificationChannelRecord()` 字段边界 | 边界 | `receiver_id ∈ {"", 超长 1200 字符, emoji, "a\nb"}`；`receiver_name ∈ {None, Some(""), Some(超长)}`；`updated_at ∈ {0, -1, i64::MAX}`；`enabled` true / false | 往返逐字保真、不 panic、不截断 | 新增 |
| `NotificationChannelRecord::default_wps()` | 正向 | 调 `default_wps()` | `id = kind = "wpsCollaboration"`、`receiver_type = "user"`、`enabled = false`、`receiver_id = ""`、`receiver_name = None`、`updated_at = 0` | 新增 |
| `Store::get_notification_channel()` 未配置 | 边界 | 空全局库 `get_notification_channel()` | `Ok(None)`（不报错） | 新增 |
| `Store::save_notification_channel()` / `get_notification_channel()` 闭环 | 正向 | save 记录（enabled / receiver_id / name / updated_at）→ get | 返回落库记录逐字段相等；get 得到同一记录 | 新增 |
| `Store::save_notification_channel()` 主键 upsert 单行覆盖 | 边界 | 连续 save 同 id 两次（不同 enabled / receiver_id / updated_at） | 库中仍 1 行（scan total 1）；后值覆盖前值；不做业务校验（`enabled = true` + `receiver_id = ""` 照常落库） | 新增 |
| `Store::get_notification_channel()` / `save_notification_channel()` 维度隔离 | 异常 | 在 workspace 库实例上调用两方法 | 均返回 `Err(StoreError::Db(..))`；workspace 库 `list_models` / scan 零 `notification_channel` 行；MUST NOT 静默写入或跨库委派 | 新增 |
| `Store::save_notification_channel()` 空入参：`id = ""` | 边界 | `id = ""` | store 只做主键 upsert：照常落库（不校验业务） | 新增 |
| `Store::save_notification_channel()` 非默认主键：`id = "other"` | 边界 | `id = "other"` | store 只做主键 upsert：照常落库；不影响 `wpsCollaboration` 行读取 | 新增 |
| `Store::save_notification_channel()` 空 `receiver_type` | 边界 | `receiver_type = ""` | store 只做主键 upsert：照常落库（不校验业务） | 新增 |
| `dimension_of("notification_channel")` | 正向 | `dimension_of("notification_channel")` | `Some(DbDimension::User)` | 修改 |
| `dimension_of("notification")` 既有映射 | 回归 | `dimension_of("notification")` | `Some(DbDimension::User)`（不变） | 回归 |
| `dimension_of("workspace")` 既有映射 | 回归 | `dimension_of("workspace")` | `Some(DbDimension::User)`（不变；注册表 `workspace` 行 `dimension = DbDimension::User`——workspace 注册表落全局库） | 回归 |
| `dimension_of()` 未知表：空串 | 边界 | `dimension_of("")` | `None`（不 panic） | 修改 |
| `dimension_of()` 未知表：`"notifications"` | 边界 | `dimension_of("notifications")` | `None`（不 panic） | 修改 |
| `dimension_of()` 未知表：`"NotificationChannel"` | 边界 | `dimension_of("NotificationChannel")`（大小写不符） | `None`（不 panic） | 修改 |
| `global_models()` 注册与 list_models | 正向 | 打开全局库 `list_models()`；打开 workspace 库 `list_models()` | 全局库模型名序列 = [workspace, agent_provider, agent_instance, notification, notification_channel]（5 行，空库计数 0）；workspace 库仍 13 行且零 `notification_channel` | 修改 |
| `MODEL_ENTRIES` 注册行 | 正向 | `envelope::entries()` / `envelope::entry("notification_channel")` | 条目 17 → 18；user 段五行含 `notification_channel`（置末）；维度 `User`；key_fields `["id"]`；schema = `describe::schema_of::<NotificationChannelRecord>` | 修改 |
| `scan("notification_channel")` 信封（全局库） | 正向 | save 一条后 `global.scan("notification_channel", 0, 10)`；空库同调 | 信封 `records[].key` = `id` 值（`wpsCollaboration`）、`value` 为 camelCase 记录；空库回空分页信封 | 新增 |
| `query` 带 `where` 的 `walk` 通路（`notification_channel`） | 正向 / 边界 | 仿 `envelope_test.rs` `session_preamble登记行scan零limit与整页与walk通路` 先例（`where` 非空强制 `query::run` 走注册表 `walk`，不走 scan 快路径）：① 空全局库 `query(QuerySpec { table: "notification_channel", where: [{ field: "receiverId", op: "LIKE", value: "open-%" }], limit: 10 })`；② `save_notification_channel` 一条 `receiver_id = "open-1"` 记录后同调；③ 再以不匹配条件（`value: "nomatch%"`）同调 | ① 空库：`total == 0`、`matched == 0`、`records.is_empty()`（`walk_notification_channels` 逐条计数为 0 时必须为 0）；② 一行后匹配条件：`total == 1`、`matched == 1`、`records.len() == 1`、`records[0].key == "wpsCollaboration"`、`records[0].value["receiverId"] == "open-1"`、`value` 为 camelCase 七字段（计数为 1 时必须为 1）；③ 不匹配条件：`total == 1`（全表计数）、`matched == 0`、`records.is_empty()`（全表计数与命中数分离） | 新增 |
| `scan("notification_channel")` workspace 库 Err | 异常 | workspace 库实例上 `scan("notification_channel", 0, 10)` | 返回 `Err`；零 `notification_channel` 行 | 新增 |
| `describe` 表与字段说明派生（user 维度） | 正向 | `describe::table(DbDimension::User, "notification_channel")` | 表名 `notification_channel`、维度 user；字段 7 项每项 doc 非空（`///` doc 派生）、线名 camelCase 与 serde 键集双向一致 | 新增 |
| `describe` workspace 维度下钻 Err | 异常 | `describe::table(DbDimension::Workspace, "notification_channel")` | 返回 `Err`（渠道配置只归 user 维度） | 新增 |
| `describe_test` ratchet 随动 | 修改 | `sample_records()` 增 `notification_channel` 样本；`ratchet十七表…` → 十八表；`USER_TABLES` 4 → 5 | 新样本表每字段说明非空、线名集 ↔ serde 键集双向一致；表清单两维度行集随动（user 五行 / workspace 十三行） | 修改 |
| `model_test` 注册面断言随动 | 修改 | 全局 id 清单增 `NotificationChannelRecord`（`十四模型注册workspace组全覆盖…`） | 全册 id 无冲突（含 21）；id 14 / 3 空洞不复用；workspace 组 14 项零变化 | 修改 |
| `store_test` / `envelope_test` 全局清单锚随动 | 修改 | `open_global列user维度四模型…` → 五模型；`注册表按维度分组列出模型…` / `entries长度与登记序与维度分组` / `全部注册模型空库扫描均回空分页信封` | 全局库五行含 `notification_channel`（计数 0 也列出）；entries 18 行（user 五行 / workspace 十三行）；空库 scan 空分页信封 | 修改 |
| `envelope_test` 通知表登记行随动（`通知表登记行维度为user且计数与写入量一致`） | 修改 | 既有断言 `names == ["workspace", "agent_provider", "agent_instance", "notification"]` 随 Store 新增全局模型 `notification_channel` 随动 | 全局清单改五模型序 `["workspace", "agent_provider", "agent_instance", "notification", "notification_channel"]`（`notification_channel` 置末）；`entry("notification")` 仍为 `User`；`notification` 空库计数 0 与写入量 3 断言不变 | 修改 |
| `db_tool_test.rs` `db_tables` 清单计数锚随动（17 → 18 / user 4 → 5） | 修改 | 既有 `db_tables` 断言随 Store 新增全局模型 `notification_channel` 随动：`db_tables无参返回十七行清单且不展开字段`（函数名「十七」→「十八」+ `list.len()` 17 → 18）、`db_tables_scope三态收窄且下钻按维度派库`（`scope user` 4 → 5 行、无 scope 全列 17 → 18）、`同一上下文两工具连续调用互不污染`（清单 17 → 18）、`db_tables清单含session_preamble行且计数与播种量一致`（末 user 侧 4 → 5 行） | 两库全列 18 行（user 5 + workspace 13）；`scope = user` 5 行（含 `notification_channel`）；`scope = workspace` 13 行不变；无 scope 18 行；下钻 / 错误面 / 播种计数断言语义不变 | 修改 |
| `loop_test.rs` `db分派两工具到执行体且结果非错误` 的 `db_tables` 行随动 | 修改 | 既有断言 `rows.len() == 17` 与 tag「表清单为 17 行数组（user 4 + workspace 13）」随 Store 新增全局模型随动 | `rows.len() == 18`、tag「表清单为 18 行数组（user 5 + workspace 13）」；`db_query` 分派行与 `is_error == false` 断言不变 | 修改 |
| `DbDimension::User` doc 随动 | 正向 | 读 `store.rs` / `lib.i.rs` 的 `DbDimension::User` doc | 含「通知渠道配置」措辞；枚举两值线名 `user` / `workspace` 不变 | 修改 |
| `lib_test.rs` 出口再导出与协议一致性 | 正向 | `include_str!("lib.rs")` 与协议 `lib.i.rs` | `NotificationChannelRecord` 经 `pub use model::{…}` 出口可命名；协议 `NotificationChannelRecord` 字段名 / camelCase / Option 与 `model.rs` 一致；`dimension_of` op 签名不变 | 回归 |
| `AgentEffortTiers()`（既有类型） | 回归 | 既有字段面 / serde 往返断言原样复跑 | 字段面与线名不变 | 回归 |
| `AgentEngineKind()`（既有类型） | 回归 | 既有字段面 / 线词断言原样复跑 | 字段面与线名不变 | 回归 |
| `AgentInstanceRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `AgentModelTiers()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `AgentProviderProtocol()`（既有类型） | 回归 | 既有线词断言原样复跑 | 线词集不变 | 回归 |
| `AgentProviderRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `AgentRunRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `ChangeActivePhase()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `ChangeRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `ChecklistItemRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `DbDimension()`（既有类型） | 回归 | 既有两值线名断言原样复跑 | `user` / `workspace` 线名不变 | 回归 |
| `ExploreRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `FieldDoc()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `ModelDoc()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `ModelInfo()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `NotificationRecord()`（既有类型） | 回归 | 既有字段面 / 收件箱往返断言原样复跑（`notification_test.rs` 保留） | 收件箱字段面与行为零 diff | 回归 |
| `PhaseRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `QueryCond()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `QueryError()`（既有类型） | 回归 | 既有错误面断言原样复跑 | 变体与文案不变 | 回归 |
| `QueryOrder()`（既有类型） | 回归 | 既有线词断言原样复跑 | 线词集不变 | 回归 |
| `QueryPage()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `QuerySpec()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `RecordEnvelope()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `RecordsPage()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `RunEdgeRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `RunNodeRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `RunRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `SessionConfigSnapshot()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `SessionEventRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `SessionPreambleRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `SessionRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `StepRecord()`（既有类型） | 回归 | 既有字段面 / native_model 往返断言原样复跑 | 字段面与版本链不变 | 回归 |
| `Store()`（既有类型） | 回归 | 既有方法面断言原样复跑 | 既有方法签名与行为不变 | 回归 |
| `StoreError()`（既有类型） | 回归 | 既有四变体与 Display 断言原样复跑 | 变体与前缀文案不变 | 回归 |
| `StoreNotificationSink()`（既有类型） | 回归 | 既有落库 sink 断言原样复跑 | 字段面与行为不变 | 回归 |
| `TableDoc()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `WorkspaceRecord()`（既有类型） | 回归 | 既有字段面断言原样复跑 | 字段面与线名不变 | 回归 |
| `WorkspaceStores()`（既有类型） | 回归 | 既有双库布局断言原样复跑 | 字段面与行为不变 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 本地库（进程边界） | 真实 `tempfile::TempDir` + `Store::open_global` / `Store::open_workspace`（真实 redb 文件）；维度隔离以两库实例对拍；不替身 `Store` | `get_notification_channel` / `save_notification_channel` / `scan` / `list_models` 行 |
| 文件系统 | 真实临时目录（tempfile RAII）；`describe` 全内存派生（零盘） | 全部行 |
| 无其他 mock | 纯内存记录构造 + `native_model` / `serde_json` 往返；`describe::schema_of` 纯函数 | `model_test` / `describe_test` 行 |
| 内部模块 | 零 mock：`model` / `store` / `envelope` / `describe` 真实组合 | 全部行 |

### Desktop.Shell -> packages/desktop/src/main.test.tsx / packages/desktop/src/components/app-sidebar.test.tsx

**粒度判定**：入口已声明（`packages/desktop/src/main.tsx`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**、恰一个章节；`routes.tsx` / `components/app-sidebar.tsx` 为模块内文件，登记 `## 间接覆盖`，不另立文件级章节；右侧首项 `main.test.tsx` 为入口同级落点（新），并含 `design.md` `### 无归属` 登记的同批随动测试文件 `components/app-sidebar.test.tsx`（模型归属 `Desktop` 包根，其被测对象 `AppSidebar` 在本模块覆盖内，见 `## 不可测试项 5`）。

**测试面**：`api = "none"`（显式无接口面）⇒ **无有效契约**；测试面取 `design.md` 公共 API 表本组（`AppRoutes` 修改 / `AppSidebar` 修改）+ 修改文件表（`routes.tsx` / `app-sidebar.tsx`）+ C4 + `desktop-page-routing`（路由表与 Router 选型 / Sidebar 页面导航 NavLink 化）的 `#### Scenario:` + `desktop-notification-hub`「系统设置页」路由与入口条 + AC-5 / AC-8。跨模块组合用例（路由 → 设置视图 → IPC 取数）按最上层调用方挂靠本章。

#### 待测功能

- `AppRoutes()`: 签名不变（`{ root }`）；路由表在 `/architecture` 之后、兜底重定向之前增 `<Route path="/settings" element={<SettingsView />} />`（不传 `root`）；既有路由项零位移
- `AppSidebar()`: 签名不变；「系统工具」组尾追加「系统设置」项（`NavLink` + `data-testid="nav-settings"` + `SlidersHorizontal` + 文案「系统设置」；`/settings` 使 active；既有项与 testid 零位移）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `AppRoutes()` `/settings` 壳态可达（跨模块组合：路由 → SettingsView → IPC 取数） | 正向 | 壳态（root 存在）+ `window.location.hash = '#/settings'`；mock IPC：`notification_channel_get` 返回 `{ channel: default_wps(), credentialsBuiltin: false }` | 渲染 `settings-view`（SettingsView 真实挂载）；`nav-settings` active；`notification_channel_get` 以零参数发起（不带 workspace root）；无重定向 | 新增 |
| `AppRoutes()` 欢迎态不可达 | 异常 | root = null（欢迎态）+ hash `#/settings` | 渲染欢迎屏；`settings-view` 不在场；`notification_channel_get` 零发起 | 新增 |
| `AppRoutes()` 路由兜底回归：`/settings/xyz` | 边界 | hash `#/settings/xyz` | 兜底重定向 `#/changes`；不渲染设置页、不发起渠道取数 | 修改 |
| `AppRoutes()` 路由兜底回归：`/bogus` | 边界 | hash `#/bogus` | 兜底重定向 `#/changes`；不渲染设置页、不发起渠道取数 | 修改 |
| `AppRoutes()` 既有路由回归 | 回归 | hash `/changes` / `/architecture` / `/config` / `/info` / `/agents` / `/explores` | 各自视图照常渲染、nav active 语义不变（`/settings` 插入不破既有路由与兜底） | 回归 |
| `AppRoutes()` 源码自证 | 正向 | `include_str!("routes.tsx")` | 含 `import { SettingsView } from './views/settings';` 与 `<Route path="/settings" element={<SettingsView />} />`（在 `/architecture` 之后、兜底 `*` 之前；不传 `root` prop）；`AppRoutes` 签名不变 | 新增 |
| `AppSidebar()` 系统工具组四项 | 正向 | `mountNav('/changes')` | 系统工具组组内序恰 `['nav-agents', 'nav-agent', 'nav-db', 'nav-settings']`（尾追加）；`nav-settings` tagName 为 A、href `/settings`、文案「系统设置」、含 svg 图标 | 修改 |
| `AppSidebar()` `/settings` active 态 | 正向 | `mountNav('/settings')` | `nav-settings` `data-active` true；`nav-agents` / `nav-agent` / `nav-db` / `nav-changes` / `nav-config` / `nav-info` / `nav-explores` / `nav-architecture` 均 false | 新增 |
| `AppSidebar()` 点击跳转 | 正向 | `mountNav('/changes')`；点击 `nav-settings` | location-probe 呈 `/settings`；不触发 workspace 回调（onOpen / onAdd / onRemove 零调用） | 新增 |
| `AppSidebar()` 既有 testid 与组序零位移 | 回归 | 页面组五项、系统工具组前三项、`/bogus` 降级 | 页面组序 `['nav-info', 'nav-changes', 'nav-explores', 'nav-architecture', 'nav-config']` 不变；`nav-settings` 不在页面组；既有 testid 语义不变；`/bogus` 下 `nav-settings` `data-active` false | 回归 |
| `AppSidebar()` 清单边界 | 边界 | workspaces = `[]` / 50 项 / 超长 root（>1000 字符） | 侧栏渲染不崩、`nav-settings` 照常在场（既有选择器断言回归） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| IPC 进程边界 | `vi.mock('@tauri-apps/api/core', …)`：`invoke` 按命令名分发（`notification_channel_get` 固定 fixture，可切 resolve / reject）+ `Channel` 替身（`src/hooks/use-notifications.test.ts` 同构） | `main.test.tsx` 路由 → 设置页组合行 |
| 外壳 opener 进程边界 | `vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }))`（`blocks.test.tsx` 先例） | `main.test.tsx` 设置页挂载组合行 |
| 浏览器环境 | 既有 `src/test-setup.ts`（ResizeObserver / PointerEvent / 动画开关）；`app-sidebar.test.tsx` 既有 `ResizeObserverStub`；不 mock React Router / `SidebarProvider` | 全部行 |
| 内部模块 | 零 mock：`AppRoutes` / `AppSidebar` / `SettingsView` 真实组合 | 全部行 |

### Desktop.Views.Settings -> packages/desktop/src/views/settings/index.test.tsx / packages/desktop/src/views/settings/components/channel-section.test.tsx / packages/desktop/src/views/settings/components/preflight-section.test.tsx / packages/desktop/src/views/settings/hooks/use-notification-channel.test.ts

**粒度判定**：入口已声明（`packages/desktop/src/views/settings/index.ts`，模型声明值；`resolvedEntry.path` 有值，入口已落盘）⇒ **模块级**、恰一个章节；`index.ts` / `settings-view.tsx` / `components/channel-section.tsx` / `components/preflight-section.tsx` / `hooks/use-notification-channel.ts` 为模块内文件，登记 `## 间接覆盖`，不另立文件级章节；右侧首项 `index.test.tsx` 为入口同级落点（新），其余三份为同模块 sidecar（均新）。

**测试面**：`api = "none"`（显式无接口面）⇒ **无有效契约**；测试面取 `design.md` 公共 API 表本组（`SettingsView` / `ChannelSection` / `PreflightSection` / `useNotificationChannel`）+ 类型定义表 `NotificationChannelState` + 修改文件表（五新文件）+ C5 / D-14 + `desktop-notification-hub`（系统设置页 / 通知渠道配置与命令面）与 `desktop-app-shell`（外链打开插件调用点登记）的 `#### Scenario:` + AC-4 / AC-5。

#### 待测功能

- `SettingsView()`: 页面根（标题「系统设置」+ `<ChannelSection />` + `<PreflightSection />`；`data-testid="settings-view"`；无 props、不依赖当前根）
- `ChannelSection()`: 「通知渠道 · WPS 协作」区（凭证状态行 `settings-credential-state` / 接收人只读行 `settings-channel-receiver` + 「授权获取」`settings-channel-authorize` / 授权提示区 `settings-channel-auth-prompt`（用户码 `settings-channel-user-code` + 验证链接 `settings-channel-verify-link`）/ 启用开关 `settings-channel-enabled` / 保存 `settings-channel-save` / 测试发送 `settings-channel-test` / inline 失败块 `settings-channel-error` / 成功提示 `settings-channel-notice`）
- `PreflightSection()`: 可折叠前置准备（原生 `<details data-testid="settings-channel-preflight">`，7 条静态文案）
- `useNotificationChannel()`: 取数与动作收口（挂载 `notification_channel_get`；`save` / `test` / `authorize`；`Channel<DeviceAuthEvent>` 构造唯一处；`openUrl` 调用唯一处且 `.catch(() => {})`；失败一律 inline 置 `actionError`；成功置 `actionNotice`）
- `NotificationChannelState()`（design 类型定义）: `{ loading, loadError, credentialsBuiltin, draft, actionError, actionNotice, authorizing, authPrompt, setEnabled, save, test, authorize }` 字段面与动作签名
- `opener 调用点登记（design C5 / desktop-app-shell）`: `@tauri-apps/plugin-opener` 只在 `ExternalLink`（`blocks.tsx`）与设置页授权区（`use-notification-channel.ts`）两处；其余视图层零调用

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `SettingsView()` 渲染组合 | 正向 | mock `notification_channel_get` 返回 `{ channel: default_wps(), credentialsBuiltin: false }`；render `<SettingsView />`（经 `./index` import） | `settings-view` 在场；标题「系统设置」；含 `settings-credential-state` / `settings-channel-receiver` / `settings-channel-authorize` / `settings-channel-enabled` / `settings-channel-save` / `settings-channel-test` / `settings-channel-preflight`；无任何凭证输入框（`input[type=password]` 零命中、无凭证字段标签） | 新增 |
| `SettingsView()` 无 props / 不依赖 root | 正向 | 渲染 `SettingsView()` 无参数；断言 IPC 入参 | 挂载调 `notification_channel_get` 零参数（不带 workspace root）；不读任何 root 上下文 | 新增 |
| `SettingsView()` 凭证状态行：已内置 | 正向 | `credentialsBuiltin = true` | 状态行显示「已内置」；元素为文本行（非 input / 非输入框） | 新增 |
| `SettingsView()` 凭证状态行：未内置 | 边界 | `credentialsBuiltin = false` | 状态行显示「未内置」；元素为文本行（非 input / 非输入框） | 新增 |
| `ChannelSection()` 取数挂载中（pending） | 边界 | `notification_channel_get` 保持 pending | 呈现加载态（不崩、不发起写命令） | 新增 |
| `ChannelSection()` 取数成功 | 正向 | `notification_channel_get` resolve `{ channel, credentialsBuiltin }` | 回填 draft（enabled / receiverId / receiverName）与凭证状态行 | 新增 |
| `ChannelSection()` 取数失败（reject） | 异常 | `notification_channel_get` reject | 呈现 `loadError` inline（`settings-channel-error`），零 toast | 新增 |
| `ChannelSection()` 接收人只读展示（未授权） | 边界 | `receiverId = ""`、`receiverName = null` | 显示未配置；`settings-channel-receiver` 内无 input / 无手输入口 | 新增 |
| `ChannelSection()` 接收人只读展示（已授权） | 正向 | `receiverId = "open-1"`、`receiverName = "张三"` | 显示 open_id 与姓名；`settings-channel-receiver` 内无 input / 无手输入口 | 新增 |
| `ChannelSection()` 启用开关与保存 | 正向 | 点击 `settings-channel-enabled` 切换；点击 `settings-channel-save` | 调 `notification_channel_save(enabled, receiverId, receiverName)` 参数逐值一致；成功后 `settings-channel-notice` 呈现成功提示、`actionError` 清空 | 新增 |
| `ChannelSection()` 保存失败 inline | 异常 | `notification_channel_save` reject（如「启用渠道前请先授权获取接收人」） | `settings-channel-error` inline 呈现后端文案（含指引串）；零 toast（sonner spy 零调用） | 新增 |
| `ChannelSection()` 测试发送成功 | 正向 | 点击 `settings-channel-test`；`notification_channel_test` resolve | `settings-channel-notice` 呈现成功提示；`actionError` 清空；零 toast | 新增 |
| `ChannelSection()` 测试发送失败 | 异常 | 点击 `settings-channel-test`；`notification_channel_test` reject（含指引串） | `settings-channel-error` inline 呈现后端文案；零 toast；在飞期间不重复发起 | 新增 |
| `ChannelSection()` 授权进行中按钮禁用 | 边界 | 点击 `settings-channel-authorize`（`notification_channel_authorize` 保持 pending） | `settings-channel-authorize` `disabled` true（`authorizing` 闸）；完成后恢复可用 | 新增 |
| `ChannelSection()` 授权事件到达呈现提示 | 正向 | `Channel` mock 实例 `onmessage` 投递 `DeviceAuthEvent`（verificationUriComplete / userCode / expiresIn） | `settings-channel-auth-prompt` 在场；`settings-channel-user-code` 文本 = userCode；`settings-channel-verify-link` 文本 / href 含 verificationUriComplete；`openUrl(verificationUriComplete)` 恰调用一次 | 新增 |
| `ChannelSection()` 授权成功回填不落库 | 正向 | `notification_channel_authorize` resolve `{ receiverId: "open-1", receiverName: "张三" }` | draft 回填 receiverId / receiverName 并呈现；授权命令本身零 `notification_channel_save` 调用（落库仍走保存）；`authorizing` 复位 | 新增 |
| `ChannelSection()` 授权失败 inline（凭证未内置） | 异常 | `notification_channel_authorize` reject（凭证未内置指引串） | `settings-channel-error` inline 呈现文案；`authorizing` 复位；零 toast | 新增 |
| `ChannelSection()` 授权失败 inline（授权失败指引串） | 异常 | `notification_channel_authorize` reject（授权失败指引串） | `settings-channel-error` inline 呈现文案；`authorizing` 复位；零 toast | 新增 |
| `ChannelSection()` 验证链接点击重开 | 正向 | 点击 `settings-channel-verify-link` | 再次以 verificationUriComplete 调 `openUrl` | 新增 |
| `ChannelSection()` 验证链接打开失败静默 | 异常 | 点击 `settings-channel-verify-link` 且 `openUrl` reject | 打开失败静默吞掉（`.catch(() => {})`）不打断呈现、不置 `actionError` | 新增 |
| `PreflightSection()` 可折叠 7 条 | 正向 | render `<PreflightSection />` | 原生 `<details data-testid="settings-channel-preflight">` 在场（默认折叠）；展开后含 7 条前置准备（应用凭证 / 权限申请 / 版本发布审批 / 可用范围 / 企业套餐权益 / IP 白名单 / 接口签名未开启才可用） | 新增 |
| `useNotificationChannel()` 状态面与动作 | 正向 | `renderHook(() => useNotificationChannel())`；断言返回对象键面 | 字段：`loading` / `loadError` / `credentialsBuiltin` / `draft` / `actionError` / `actionNotice` / `authorizing` / `authPrompt` + 动作 `setEnabled` / `save` / `test` / `authorize`；挂载恰一次 `notification_channel_get` | 新增 |
| `useNotificationChannel()` Channel 构造与 openUrl 唯一处 | 正向 / 异常 | 源码自证（`use-notification-channel.ts` 与设置页目录） | `new Channel` 恰一处（authorize 内）；`openUrl` 调用恰一处且 `.catch(() => {})`；零定时轮询（无 setInterval / 递归 setTimeout）；不解析错误码（不按错误码字符串分支） | 新增 |
| `useNotificationChannel()` save 入参来源 | 边界 | draft 修改后调用 save | 入参 `(draft.enabled, draft.receiverId, draft.receiverName ?? null)` 逐值 | 新增 |
| `useNotificationChannel()` save 成功状态面 | 正向 | `notification_channel_save` resolve | 置 `actionNotice` 且 `actionError` 清空 | 新增 |
| `useNotificationChannel()` save 失败状态面 | 异常 | `notification_channel_save` reject | 置 `actionError`（inline 文案）且 `actionNotice` 清空 | 新增 |
| `NotificationChannelState()` 类型面 | 正向 | 类型断言（`expectTypeOf` / tsc） | 与 design 类型定义逐字段一致（`draft` 三字段、`authPrompt` 为可空 `DeviceAuthEvent`、动作签名） | 新增 |
| `opener 调用点登记` | 异常 | 全前端源码扫描 `@tauri-apps/plugin-opener` import / `openUrl(` | 仅两处：`src/components/agent/message-cards/blocks.tsx` 与 `src/views/settings/hooks/use-notification-channel.ts`；其余视图层零调用 | 新增 |
| 失败 inline 零 toast：保存失败 | 异常 | 保存失败（`notification_channel_save` reject，sonner toast spy） | toast 零调用；文案落 `settings-channel-error` inline 块 | 新增 |
| 失败 inline 零 toast：测试发送失败 | 异常 | 测试发送失败（`notification_channel_test` reject，sonner toast spy） | toast 零调用；文案落 `settings-channel-error` inline 块 | 新增 |
| 失败 inline 零 toast：授权失败 | 异常 | 授权失败（`notification_channel_authorize` reject，sonner toast spy） | toast 零调用；文案落 `settings-channel-error` inline 块 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| IPC 进程边界 | `vi.mock('@tauri-apps/api/core', …)`：`invoke` 按命令名分发（`notification_channel_get` / `save` / `test` / `authorize`，可切 resolve / reject / pending）+ `Channel` 替身（`onmessage` 可编程投递，`src/hooks/use-notifications.test.ts` 同构） | 全部 IPC 行 |
| 外壳 opener 进程边界 | `vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }))`（可切 resolve / reject；`blocks.test.tsx` 先例） | 授权提示 / 链接重开行 |
| toast 边界 | `vi.mock('sonner', () => ({ toast: { error: vi.fn(), success: vi.fn() } }))`（仅断言零调用，不驱动呈现） | 失败 inline 零 toast 行 |
| 内部模块 | 零 mock：`useNotificationChannel` / `ChannelSection` / `PreflightSection` / `SettingsView` 真实组合 | 全部行 |

---

## 间接覆盖

<!-- 本次修改 / 新增的内部文件（入口已声明模块内、导出不在测试面内、或未设直接用例的文件）逐条登记；未修改 / 未新增的既有内部文件不登记（`main.tsx` / `app.tsx` / `notification-bell.tsx` / `store/src/notification.rs` / `store/src/notification_test.rs` 等零改动文件；测试文件列章节右侧，不在此表；`Backend.Core.Notification` 零文件改动，不登记）。 -->

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/Cargo.toml`（新增：workspace 依赖 notification + store；外部 reqwest / serde_json / serde_urlencoded / tokio(time)；dev-deps tokio(rt/macros/test-util) + tempfile） | `static_guard_test.rs` 的「Cargo 依赖面」「零真实客户端构造」行 | `design.md` C1 / 修改文件表 / AC-10 / D-16 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/lib.rs`（新增：模块声明 + 公共面再导出 + crate doc 三不变量） | `lib_test.rs` 的「公共面再导出 16 声明与协议一致性」行 | `design.md` C1 / 修改文件表 / 公共 API 表 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/lib.i.rs`（**协议已落盘**：6 op + 10 类型） | `lib_test.rs` 的「协议一致性」「契约资产读盘核对」行 + 一致性核对 | `design.md` 契约资产表 / D-1 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/credentials.rs`（新增：两枚私有 `option_env!` 常量、`builtin_credentials`、`Credentials` + `new` + 手写 Debug 遮蔽） | `credentials_test.rs` 的 `builtin_credentials()` / `Credentials()` / 字面护栏行 | `design.md` C1 / D-4 / 修改文件表 / AC-2 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/transport.rs`（新增：`HttpTransport` trait + `HttpRequest` / `HttpResponse` / `TransportError`） | `lib_test.rs` 的 `HttpTransport()` 行 + `protocol_test.rs` 三类型字段面行 | `design.md` D-3 / 修改文件表 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/reqwest_transport.rs`（新增：`ReqwestTransport` 唯一 reqwest 适配器） | `static_guard_test.rs` 的「`ReqwestTransport()` 唯一触点与测试零构造」行 | `design.md` D-3 / 修改文件表 / AC-6 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/protocol.rs`（新增：URL 常量 / 表单与 JSON 编解码 / 响应解析 / 错误分类 / `ChannelError` 11 变体 + Display / 文本合成与 1024 截断 / 终态判据） | `protocol_test.rs` 的「协议层纯函数」各行（URL / 表单 / JSON / 错误分类逐条 / 消息合成与截断）+ `ChannelError()` 行 + `worker_test.rs` 截断行 | `design.md` C1 / D-7 / D-12 / 修改文件表 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/api.rs`（新增：`DeviceCode` / `ReceiverInfo`；`request_device_code` / `poll_device_authorization` / `send_test_message` 与低层函数、常量） | `api_test.rs` 的 `request_device_code()` / `poll_device_authorization()` / `send_test_message()` 全部行 | `design.md` C1 / D-8 / D-9 / 修改文件表 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/sink.rs`（新增：`ChannelSink` 实现 `notification::Sink` + `channel_sink()` 容量 64 单点） | `sink_test.rs` 的 `channel_sink()` / `ChannelSink::deliver()` 行 | `design.md` D-5 / 修改文件表 / AC-1 |
| `Backend.Infra.NotifyChannel` | `crates/infra/notify-channel/src/worker.rs`（新增：`run_worker` 单协程 FIFO / 未就绪静默 / 重试 / 401 / token 缓存 / 退出随 rx 关闭） | `worker_test.rs` 的 `run_worker()` 全部行 | `design.md` D-7 / 修改文件表 / AC-1 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/mod.rs`（修改：`mod channel` + 重导出 + `NotificationBus::new` 三 sink 装配与 worker spawn） | Shell 章 `NotificationBus::new()` 三 sink 顺序 / 源码自证行 + `commands/notifications/mod_test.rs` 真实 bus 行 | `design.md` C2 / D-6 / 修改文件表 / AC-1 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/notifications/channel.rs`（新增：四命令 + 三 DTO + `*_with` 测试缝） | Shell 章 `notification_channel_get/save/test/authorize()` 行 + 出线类型行 | `design.md` C2 / D-9 / D-10 / D-11 / 修改文件表 / AC-3 / AC-4 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/mod.rs`（修改：`all_commands!` 尾部追加四条） | Shell 章 `all_commands!` 尾部追加行 + `lib_test.rs` 登记面尾锚行 | `design.md` C2 / 修改文件表 / AC-7 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/lib.i.rs`（**协议已落盘**：3 类型 + 4 op + 转发 + trait 属性） | Shell 章 4 op / 3 类型行 + 协议一致性 | `design.md` 契约资产表 / 修改文件表 |
| `Backend.Infra.Store` | `crates/infra/store/src/model.rs`（修改：`NotificationChannelRecord` + `default_wps()` + 私有常量） | Store 章 `NotificationChannelRecord()` / `default_wps()` 行 | `design.md` C3 / D-13 / 修改文件表 / AC-3 |
| `Backend.Infra.Store` | `crates/infra/store/src/store.rs`（修改：`global_models()` 注册 + `get_notification_channel` / `save_notification_channel` + `DbDimension::User` doc） | Store 章 `get_notification_channel()` / `save_notification_channel()` / `global_models()` / `DbDimension::User` doc 行 | `design.md` C3 / D-13 / 修改文件表 |
| `Backend.Infra.Store` | `crates/infra/store/src/envelope.rs`（修改：`MODEL_ENTRIES` 行 + scan / walk 两函数） | Store 章 `MODEL_ENTRIES 注册行` / `scan("notification_channel")` 行 / `query` 带 `where` 的 `walk` 通路行 | `design.md` C3 / 修改文件表 / AC-3 |
| `Backend.Infra.Store` | `crates/infra/store/src/lib.rs`（修改：`pub use model::{…, NotificationChannelRecord, …}`） | Store 章 `lib_test.rs` 出口再导出行 | `design.md` 修改文件表 |
| `Backend.Infra.Store` | `crates/infra/store/src/lib.i.rs`（**协议已落盘**：`NotificationChannelRecord` 类型 + `DbDimension::User` doc） | Store 章 `NotificationChannelRecord()` 行 + 协议一致性行 | `design.md` 契约资产表 / 修改文件表 |
| `Desktop.Shell` | `packages/desktop/src/routes.tsx`（修改：`/settings` 路由 + import 设置视图入口） | Desktop.Shell 章 `AppRoutes()` 全部行 | `design.md` C4 / 修改文件表 / AC-5 / AC-8 |
| `Desktop.Shell` | `packages/desktop/src/components/app-sidebar.tsx`（修改：系统工具组尾追加 `nav-settings`） | Desktop.Shell 章 `AppSidebar()` 全部行 | `design.md` C4 / 修改文件表 / AC-8 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/index.ts`（新增：目录入口 `export { SettingsView }`） | Settings 章 `SettingsView()` 行（经 `./index` import） | `design.md` 修改文件表 / 入口读数 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/settings-view.tsx`（新增：`SettingsView`） | Settings 章 `SettingsView()` 全部行 | `design.md` C5 / D-14 / 修改文件表 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/components/channel-section.tsx`（新增：`ChannelSection` + 全部 `data-testid`） | Settings 章 `ChannelSection()` 全部行 | `design.md` C5 / D-14 / 修改文件表 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/components/preflight-section.tsx`（新增：`PreflightSection` 原生 `<details>` 7 条） | Settings 章 `PreflightSection()` 行 | `design.md` C5 / D-14 / 修改文件表 |
| `Desktop.Views.Settings` | `packages/desktop/src/views/settings/hooks/use-notification-channel.ts`（新增：`useNotificationChannel` + `NotificationChannelState`；`Channel` 构造与 `openUrl` 唯一处） | Settings 章 `useNotificationChannel()` / `NotificationChannelState()` / `opener 调用点登记` 行 | `design.md` C5 / D-14 / 修改文件表 |

---

## 不可测试项

1. **契约面缺口与一致性核对（过程 3 点名两侧条目与出处）** ——
   ① `Backend.Infra.Store` **函数面留白（`design.md` D-13 明写「接口面留白 / 无可用契约」及原因）**：`design.md`「公共函数 / API」表三行 `Store::get_notification_channel` / `Store::save_notification_channel` / `NotificationChannelRecord::default_wps` 在协议 `packages/desktop/src-tauri/crates/infra/store/src/lib.i.rs` 无对应 op（`trait Ops` 只有 `dimension_of`；方法签名携跨 crate 具名类型，既有 20 余方法同款留白）。按过程 3：**测试面以 `design.md` 现行设计为准**（三条目落 Store 章 `#### 待测功能` 与 `#### 用例`），协议 op 面缺口如实登记，MUST NOT 用协议静默省略，MUST NOT 以「由桌面端检查工具承接」转交。
   ② 一致性核对**通过**的三组：`Backend.Infra.NotifyChannel`（6 op + 10 类型 ↔ design 公共 API / 类型定义逐名一致；`Credentials::new` / `ReqwestTransport::new` 构造入口与 `ChannelSink::deliver` / `HttpTransport::send` trait 实现为 design D-4 / D-3 明记的「不单列 op」条目；`serde_json::Value` 占位为 D-3 明记的跨 crate 类型约定）；`Backend.Shell`（4 新 op + 3 新类型 ↔ design 逐名一致；`NotificationBus::new` 为协议类型 `NotificationBus` 的构造方法、协议只钉类型位）；`Backend.Infra.Store` 类型面（`NotificationChannelRecord` ↔ design 类型定义逐字段一致；`dimension_of` 既有 op 签名不变）。
   ③ `Desktop.Shell` / `Desktop.Views.Settings`：`api = "none"`（显式无接口面）⇒ 无有效契约（不是缺口，是显式留白）；测试面取 `design.md` 公共 API 表 + 类型定义表 + 修改文件表 + spec，不补写 `.i.*`。
   ④ `Backend.Core.Notification`：协议 `crates/core/notification/src/lib.i.rs`（0 op / 7 具名类型 `Hub` / `Notification` / `NotificationFeedbackInput` / `NotificationKind` / `NotificationLevel` / `NotificationPage` / `Sink`）与实现零 diff ⇒ 无测试变更（见第 2 条）。
2. **「无测试变更」登记（`Backend.Core.Notification`，三件套）** —— ① **修改意图**：`design.md` 记 `内部实现`（**本组零文件改动**：词表 / 投递缝 / 扇出点形状不变，新渠道是投递缝的第二实现）；② **公开面未变的证据**：`crates/core/notification/src/lib.i.rs` 零 diff（0 op / 7 类型逐名不变）、`crates/core/notification/` 源码零 diff（AC-12）、`Sink` 缝（同步、无返回、无 `Result`）与 `Notification` 词表形状零变化、`crates/core/notification/src/lib_test.rs` 既有断言不涉本变更；③ **保留的既有测试**：`crates/core/notification/src/lib_test.rs`（装配序即投递序 / 逐 sink 投一次 / 一 sink 失败不影响后续 / 词表线形与解码拒绝）原样复跑，不设新用例。判据是公开面是否变化：此处不变 ⇒ 无测试变更；若实现期发现公开面实际变化，即按变更处理、必须补用例。
3. **`Backend.Infra.Store` 模块级测试落点 = 入口同级 `lib_test.rs`（新增落点）** —— 入口已声明（`crates/infra/store/src/lib.rs`）⇒ 模块级、恰一个章节；按落点规则（`<入口目录>/<入口主干><测试后缀>`，`lib.rs → lib_test.rs`）本模块级测试文件为 `packages/desktop/src-tauri/crates/infra/store/src/lib_test.rs`——该文件当前不在盘，本相位设计为新增模块级测试文件（承载 `NotificationChannelRecord` 出口面 / `dimension_of()` / `global_models()` 注册 / `MODEL_ENTRIES` / `DbDimension::User` doc / 协议一致性行）；实现相位新建并在 `lib.rs` 尾按既有惯例挂载 `#[cfg(test)] mod lib_test;`（`lib.rs` 入 `## 间接覆盖`）。既有 sidecar（`model_test.rs` / `store_test.rs` / `envelope_test.rs` / `describe_test.rs`）保留既有断言、仅按清单 / 计数锚随动，同列本章右侧（不替代 `lib_test.rs`、不另立章节）。`notification_test.rs` 零改动、不登记。
4. **`### 无归属` 文件与契约资产（无独立测试单元 / 静态读数）** ——
   ① `.github/workflows/desktop-release.yml`：无归属文件、无测试文件约定 ⇒ 不立章节；CI 守卫步 + env 注入 + 日志零泄漏的静态扫描断言落 `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs` 的「CI 守卫步与注入」行（运行期经 `repo_root()` 读，cargo-mutants 副本内 `repo_root()` 为 `None` 即跳过）；真实双腿发版与 secrets 配置属人工步骤（`design.md` §人工验证步骤 1 / 7），不进自动化测试。
   ② `packages/desktop/package.json`：`version` `0.8.23` → `0.8.24`（`tauri.conf.json` 仍引用 `../package.json`）——仓库无「断言版本号」测试约定，无单测路径（人工 / `git diff` 读数）。
   ③ `packages/desktop/src-tauri/Cargo.toml` / `Cargo.lock`：依赖面（workspace members 含 `crates/infra/notify-channel`、workspace deps 含 `notify-channel` / `reqwest` / `serde_urlencoded`、壳依赖含 `notify-channel = { workspace = true }` 带用途注释、crate `version` 行不随动）由 `Backend.Infra.NotifyChannel` 章 `static_guard_test.rs` 的「Cargo 依赖面」行静态扫描；`Cargo.lock` 净新增包数 0 属命令面 / `git diff` 读数，无单测落点。
   ④ 5 份模块文档（`NotifyChannel.md` / `Settings.md` / `Shell.md` / `Store.md` / `Desktop/Shell.md`）：契约资产，无独立测试单元；读盘核对行落 `Backend.Infra.NotifyChannel` 章 `lib_test.rs`。
   ⑤ 模型声明 4 份 toml（`NotifyChannel.toml` / `Settings.toml` / `Shell.toml` / `Desktop/Shell.toml`，均归 `### 无归属`，D-21）：无独立测试单元；2 新元素 + 5 新边（含 `Desktop.Shell → Desktop.Views.Settings` 边）与四边 `relation.apis` / `relation.types` 已由设计相位登记定稿轮落盘（D-18 修订；Q-2 / Q-3 关闭）。
5. **无归属测试文件挂靠说明（`design.md` Q-7 / D-23）** —— 五份无归属测试文件（模型归属不在 `### 涉及模块` 六组内）为本次同批随动测试文件，按「修改既有测试文件必须出现在章节右侧」挂靠章节右侧：
   - `packages/desktop/src/components/app-sidebar.test.tsx`（`Desktop` 包根）→ `Desktop.Shell` 章（被测 `AppSidebar` 在该模块覆盖内）；
   - `packages/desktop/src/lib/ipc-contract.test.ts`（`Desktop` 包根）→ `Backend.Shell` 章（变更面 = 四新命令的 `Channel<DeviceAuthEvent>` 形参 → `channelCommands` 增 `notificationChannelAuthorize`，与 `bindings/mod_test.rs` 同源同一生成面）；
   - `packages/desktop/src/lib/ipc.test.ts`（`Desktop` 包根，D-23 回溯补登）→ `Backend.Shell` 章（变更面 = 生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled` 经 `NotificationChannelView.channel` 传递）⇒「生成绑定文本面零 `enabled`」断言收窄到 `archiApiCheck` DTO；`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变，与 `bindings/mod_test.rs` 同源同一生成面）；
   - `packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs` 与 `loop_test.rs`（`Backend.Infra.AgentRuntime` 归属，D-23 回溯补登）→ `Backend.Infra.Store` 章（变更面 = Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 清单 17 → 18 行、`scope = user` 4 → 5 行；与 `envelope_test.rs` / `describe_test.rs` 全局模型清单锚同源同一注册表）。
   另：`packages/desktop/src-tauri/src/commands/db/mod_test.rs` 模型归属 `Backend.Shell`（`archi_resolve` `via = path`、`excluded = **/*_test.rs`，D-22），非无归属，已列 `Backend.Shell` 章右侧；`Desktop.GeneratedBindings` 属禁止修改模块（生成物由 `bindings:export` 刷新）不立章节。
6. **全量断网运行与人工验证（AC-6 / R-12 / D-14）** —— 全量后端测试在断网 / `--offline` 下全绿、`pnpm check` 四段全绿属命令面过程事实，无单测落点（测试用例本身以假传输 + 虚拟时间 + 零真实客户端静态扫描承接 AC-6）；设备码全链路、scope 审批、`messages/create` 真发、CI 发版实跑属人工步骤（`design.md` §人工验证步骤 2–7），不进 `cargo test` / `vp test`。
7. **禁止修改模块（proposal 4 组）零测试单元** —— `Backend.Core.Orchestration.Control`（5 文件：`notify.rs` 投影零改动，渠道只消费已投影的 `Notification`）、`Backend.Core.Config`（5 文件：`KNOWN_KEYS` / `config.schema.json` 零 diff）、`Desktop.Components.Ui`（44 文件：只被设置页消费，原语零改动）、`Desktop.GeneratedBindings`（3 文件：生成物，由 `bindings:export` 刷新，MUST NOT 手改；其生成面断言由 `Backend.Shell` 章 `bindings/mod_test.rs` 与 `ipc-contract.test.ts` 承接）。四组零测试单元、不越权改写。
8. **生成物重生成与编译面自检（AC-7）** —— `pnpm run bindings:export`（重生成 `bindings.ts` / `bindings.zod.ts` 并审 diff）属命令面过程事实；生成物值域（四命令 typed 包装、`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView` / `NotificationChannelRecord` 出线类型与 zod schema）由 `Backend.Shell` 章 `bindings/mod_test.rs` 与 `ipc-contract.test.ts` 用例行承接。
9. **架构模型与读数（AC-9）** —— 拓扑落盘（2 新元素 + 5 新边）、四边 `relation.apis` / `relation.types` 与 `Desktop.Shell → Desktop.Views.Settings` 边已由设计相位登记定稿轮落盘（D-18 修订；Q-2 / Q-3 关闭）、`archi_check` 实测 `status = warnings` / `passed = true`（零 error 档）、协议 3 份 + 模块文档 5 份 + 模型声明 4 份在盘（契约先行 D-1；proposal「本相位零 `.i.*` 写入」为 proposal 相位口径，`design.md` 已显式记偏差）——静态 / 工具读数，无单测落点。
10. **`Backend.Infra.NotifyChannel` / `Desktop.Views.Settings` 入口与测试文件落盘时序** —— 两模块入口已落盘（`resolvedEntry.path` 有值）；本设计按入口同级派生模块级落点（`lib_test.rs` / `index.test.tsx`），两份测试文件（连同本变更其余新测试文件）当前不在盘，由实现相位新建并在 `lib.rs` 尾挂 `#[cfg(test)] mod lib_test;` / 经既有 import 约定挂载；不属不可测试项，仅为落点时序说明。
11. **版本与范围纪律（AC-11）** —— `packages/desktop/package.json` patch +1、`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` crate 版本行不随动、`openspec/specs/` 除 7 份 delta 外零 diff：静态 / `git diff` 读数（`src-tauri/Cargo.toml` 版本行由 `static_guard_test.rs` 静态扫描旁证），无独立单测落点。
12. **仓库根资产断言的 cargo-mutants 副本行为（副本内跳过，不是缺失覆盖）** —— `.dev-team/**` 模块文档与模型声明 toml、`.github/workflows/desktop-release.yml`、`packages/desktop/src/types/generated/bindings*.ts` 位于 Cargo workspace 根（`packages/desktop/src-tauri/`）之外，cargo-mutants 副本内不存在 ⇒ 相关断言按文首「仓库根文件依赖（cargo-mutants 副本安全口径）」运行期读 + 副本内跳过（不 panic / 不失败）；包内源码扫描（`WPS365_CLIENT_SECRET` 字面护栏 / `*_test.rs` 零真实客户端构造 / Cargo 依赖面）锚 workspace 根（`CARGO_MANIFEST_DIR` 相对派生），副本内照常执行。真实仓库全量运行仍执行全部断言；`include_str!` 一律只引用 workspace 根内文件。
