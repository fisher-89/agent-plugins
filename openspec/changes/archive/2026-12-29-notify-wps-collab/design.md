# 设计: notify-wps-collab —— WPS 协作外部 IM 通知渠道

> **输入**：`openspec/changes/notify-wps-collab/proposal.md`（AC-1 ~ AC-12、R-1 ~ R-13）、`explore.md`（D1 ~ D14、实测事实、§7 ~ §11）、`specs/` 七份能力 delta。
> **契约先行轮落盘（D-1）**：`design.md` / `tasks.md` + **3 份协议**（新增 `crates/infra/notify-channel/src/lib.i.rs`；`src-tauri/src/lib.i.rs` 增 3 类型 + 4 op；`crates/infra/store/src/lib.i.rs` 增 `NotificationChannelRecord`）+ **5 份模块文档**（`NotifyChannel.md` / `Settings.md` 定稿，`Shell.md` / `Store.md` / `Desktop/Shell.md` 随动）。代码与测试归实现 / test-design 相位。
> **登记定稿轮（回溯重做，D-18 修订）**：本相位承接模型侧遗留——按代码事实落盘 `relation.apis` / `relation.types` 名字面 4 条边（`Backend.Shell → Backend.Infra.NotifyChannel`：apis 8 + types 3；`Backend.Shell → Backend.Infra.Store`：apis 增 `NotificationChannelRecord`；`Backend.Infra.NotifyChannel → Backend.Infra.Store`：types `Store`；`Backend.Infra.NotifyChannel → Backend.Core.Notification`：apis `NotificationKind` + types `Notification` / `NotificationLevel` / `Sink`）并补落 `Desktop.Shell → Desktop.Views.Settings` 边（无 apis / types，desc「路由表挂载系统设置视图」）。**本轮不动源码 / 协议 / 文档**，只动模型登记 3 份 toml（`Backend/Shell.toml`、`Backend/Infra/NotifyChannel.toml`、`Desktop/Shell.toml`）。
> **登记补全轮（回溯重做，D-10 修订）**：承接 D-10 登记类缺陷——① `### 无归属` 补登模型声明 `.dev-team/architecture/models/Desktop/Views/Settings.toml`；② `Desktop.Views.Settings` 组「契约资产」表交叉登记 `Settings.md` / `Settings.toml`（撤「本组零契约资产」自相矛盾句，按「契约资产落点」口径归 `### 无归属` + 组内交叉登记）；③ 变更清单补登新测试文件落点（`crates/infra/notify-channel/src/*_test.rs` 7 份、`packages/desktop/src/views/settings/**/*.test.ts(x)` 4 份、`crates/infra/store/src/lib_test.rs`、`packages/desktop/src/main.test.tsx`，与 `test-design.md` 模块级 / sidecar 落点逐名一致）。**本轮只动 `design.md` / `tasks.md`，不动源码 / 协议 / 模型 / 文档**；拓扑零改（D-18 修订已落盘）。
> **回溯补登轮（回溯重做，D-22 修订）**：承接回溯两处缺陷——① `Backend.Shell` 组「修改文件」表补登 `packages/desktop/src-tauri/src/commands/db/mod_test.rs`（同批随动（测试面）：`db_models` 全局清单行集加 `notification_channel`，user 四 → 五行；模型归属 `Backend.Shell`，`archi_resolve` 实测 `via = path`）；② `tasks.md` 阶段 11 第一项（三份与本次变更无关的 formatting-only 文件 `git restore` 落净）由 `[x]` 改回 `[ ]`（工作区实测三份改动仍在盘），供 implement 重跑时还原；`tasks.md` 阶段 10 测试面交接清单同步补 `src-tauri/src/commands/db/mod_test.rs`。**本轮只动 `design.md` / `tasks.md`，不动源码 / 协议 / 模型 / 文档**；拓扑零改。
> **回溯补登轮 2（回溯重做，D-23 修订）**：承接回溯「全为测试侧缺口，无产码违约」——`### 无归属` 补登三份需随动的既有测试：① `packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs`（Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 清单 17 → 18 行、`scope = user` 4 → 5 行；模型归属 `Backend.Infra.AgentRuntime`，不在本变更六组 ⇒ 归 `### 无归属`）；② `packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs`（同因：`db_tables` 表清单断言 17 → 18 行、tag「user 4 + workspace 13」→「user 5 + workspace 13」；同归 `### 无归属`）；③ `packages/desktop/src/lib/ipc.test.ts`（生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled` / `NotificationChannelView` 传递）⇒「生成绑定文本面零 enabled」断言须收窄到 `archiApiCheck` DTO，不得对 `bindings.ts` / `bindings.zod.ts` 全文零 `enabled` 断言；模型归属 `Desktop` 包根 ⇒ 归 `### 无归属`）。`tasks.md` 阶段 10 测试面交接清单同步补三份文件，阶段 11 增未完成随动项（D-23）；下游测试侧遗留（`test-design.md` 627 行 `dimension_of("workspace")` 期望错、漏 `envelope_test` 通知表登记行随动、test-gen 的 `static_guard_test.rs` 两处）记入 Q-9，不越权改。**本轮只动 `design.md` / `tasks.md`，不动源码 / 协议 / 模型 / 文档**；拓扑零改。
> **与 proposal 的偏差（显式说明）**：
> 1. proposal「本相位不写协议文件 `.i.*`，由下游契约相位落笔」是 **proposal 相位**口径；本相位按 dev-design 的「契约与 design.md 一致」（本次修改意图为行为变化的模块，`design.md` 的公共函数 / 类型条目必须同批写进协议文件）把协议与模块文档同批落盘（先例 `archi-model-per-element-toml` D-1）。
> 2. 因此 **AC-9 的「本相位零 `.i.*` 写入 / `archi_check` `passed = true`」是 proposal 相位读数**；契约先行后本相位读数为 `status = errors`（3 条计划读数，见下），实现相位归零（`tasks.md` 阶段 9）。
> 3. `Desktop.GeneratedBindings` 在 `### 禁止修改模块`（生成物、MUST NOT 手改）⇒ 生成产物**不进变更清单**；`bindings:export` 刷新是生成动作（`tasks.md` 阶段 7），AC-7 在实现相位验证。
> **起手读数（本相位动手前）**：`status = warnings` / `passed = true`；`pathNotFound` ×2、`apiEntryMissing` ×2、`apiMissing` ×1、`protocolUnlinked` ×22、`unfulfilledDeclaration` ×5（提示档）、`undeclaredDependency` ×27。
> **契约先行后读数（本相位落盘后实测）**：`status = errors` / `passed = false`，`apiErrors` 恰 **1 条**（计划读数）——
> - ① `apiUnfulfilled`（**error 档**）`Backend.Infra.NotifyChannel`：协议 16 个声明（10 类型 + 6 op）实现导出集为空。成因：协议 `src/lib.i.rs` 在盘 ⇒ 该元素 `path` 下首次有源文件（`element_has_code = true`），而实现尚未落地。实现相位写 `src/lib.rs` 及同批模块即归零。
> - `apiWarnings` 新增 2 条 `apiUnfulfilled`（**warn 档，不可判降级**）：`Backend.Shell`（`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView` + 4 op）、`Backend.Infra.Store`（`NotificationChannelRecord`）——两元素协议在盘而实现未写；因两元素源文件命中 unresolved（`all_commands!` 宏 / 孤儿协议）被判「不可判」降 warn，实现相位归零。
> - `apiMissing` 1 → **0**（新 crate 协议已落盘）；`pathNotFound` 2 → **1**（`crates/infra/notify-channel/` 目录已建；剩 `Desktop.Views.Settings`）；`protocolUnlinked` 22 → **23**（新增 NotifyChannel 协议未接线，与既有 22 份同类存量）；`apiEntryMissing` ×2、`unfulfilledDeclaration` ×5、`undeclaredDependency` ×27 不变；`artifacts.unformatted` 空、`orphaned` 4 条存量不动（`archi_contract(format)` 只写了新协议一份）。
> - **契约先行轮不把计划读数当缺陷修**：该轮不改模型、不改 `config.json`、不补 `api` 登记名（D-18 原裁定）；登记名字面与 `Desktop.Shell → Desktop.Views.Settings` 边已由本轮（登记定稿轮，D-18 修订）落盘。
> **登记定稿轮读数（本轮落盘后实测）**：`status = warnings` / `passed = true`；`errors` / `apiErrors` 空；`undeclaredDependency` 29 → **28**（`Desktop.Shell → Desktop.Views.Settings` 1 处命中消失）；`protocolUnlinked` 23 存量不变；四边 `apis` / `types` 落盘后零新增 `undeclaredApi` / `unusedDeclaration`（`NotificationLevel` 按扫描事实归 `types`——`matches!` 模式位非值引用，与 `Backend.Infra.Store → Backend.Core.Notification` 既有登记同形）；`artifacts.unformatted` 空、`orphaned` 4 条存量不动。
> **落笔顺序**：① 写协议（新 `notify-channel/src/lib.i.rs` + Shell / Store 协议增补）→ ② `archi_contract(action = "format")` 刷新协议头块 → ③ 模块文档定稿 / 随动 → ④ 写 `design.md` / `tasks.md` → ⑤ `archi_check` 实测读数回填本块；登记定稿轮：① `archi_trace(edge)` 核对四边代码事实与值 / 类型分类 → ② `archi_element` / `archi_relation` 落盘四边 `apis` / `types` 与 `Desktop.Shell → Desktop.Views.Settings` 边 → ③ `archi_check` 复核 → ④ 修订 `design.md`（D-18 / Q-2 / Q-3）与 `tasks.md`（阶段 9 注记）。

---

## 与 proposal 的对齐说明

| 项 | 对齐结果 |
|---|---|
| `### 涉及模块` 6 组 | 全部入变更清单（`Backend.Infra.NotifyChannel` / `Backend.Shell` / `Backend.Infra.Store` / `Backend.Core.Notification`（零文件改动，说明在组内）/ `Desktop.Shell` / `Desktop.Views.Settings`）。分组身份 = 模型 FQN；`入口` / `覆盖` 取 `archi_detail` 读数，与 proposal 表一致。 |
| `### 禁止修改模块` 4 组 | 经 `archi_detail` 覆盖读数翻成文件写入 `### 禁止修改文件`：`Backend.Core.Orchestration.Control`（5 文件）、`Backend.Core.Config`（5 文件）、`Desktop.Components.Ui`（44 文件）、`Desktop.GeneratedBindings`（3 文件）。**均不进变更清单**。`Desktop.GeneratedBindings` 由 `bindings:export` 刷新（生成动作，非手改；tasks 阶段 7），不属变更清单条目。 |
| 模型声明（`.dev-team/architecture/models/**/*.toml`） | proposal 相位已落：2 新元素 + 5 新边（**拓扑零改**：本相位 MUST NOT 改拓扑）。**登记定稿（本轮，D-18 修订）**：按代码事实补齐 4 条边的 `relation.apis` / `relation.types`（`Backend/Shell.toml` 2 条：`→ Backend.Infra.NotifyChannel` / `→ Backend.Infra.Store`；`Backend/Infra/NotifyChannel.toml` 2 条：`→ Backend.Core.Notification` / `→ Backend.Infra.Store`）并补落 `Desktop.Shell → Desktop.Views.Settings` 边（`Desktop/Shell.toml`）——登记字段对齐代码 / 磁盘事实，非拓扑变更。 |
| 契约资产落点 | 协议文件落在元素覆盖内（`crates/infra/notify-channel/src/lib.i.rs`、`src-tauri/src/lib.i.rs`、`crates/infra/store/src/lib.i.rs`）⇒ 挂所属模块分组；`models/**/*.md` 与 `models/**/*.toml`（模型声明）不在任何元素 `path` 覆盖内（`archi_resolve` 归属 = null）⇒ 按覆盖读数归 `### 无归属`（先例同口径），并在所属模块组的「契约资产」表交叉登记。 |
| 接口面状态（三态） | `Backend.Infra.NotifyChannel`：`api` 省略 ⇒ 由 `entry` 派生 `src/lib.i.rs`，**已落盘**；`Backend.Shell` / `Backend.Infra.Store`：既有协议**已落盘**（本相位增补）；`Backend.Core.Notification`：零改动；`Desktop.Shell` / `Desktop.Views.Settings`：`api = "none"`（前端无对外协议面，**接口面留白 / 无可用契约**）。 |
| 节拍 | 版本 `0.8.23 → 0.8.24`（AC-11）；`tauri.conf.json` 仍 `../package.json`；`src-tauri/Cargo.toml` crate 版本行不随动；`KNOWN_KEYS` / `config.schema.json` 零 diff（`Backend.Core.Config` 禁止修改）；`crates/core/notification` 零 diff。 |
| 测试面 | `*_test.rs` / `*.test.ts(x)` 的用例内容归 **test-design 与实现**（D-20）；本清单登记测试文件的**位置**：既有测试的机械随动面（各模块组「同批随动（测试面）」行 + `### 无归属` 的 `Desktop` 包根测试 + `Backend.Infra.AgentRuntime` 归属测试，D-23）与**新增测试文件落点**（`crates/infra/notify-channel/src/*_test.rs` 7 份、`packages/desktop/src/views/settings/**/*.test.ts(x)` 4 份、`crates/infra/store/src/lib_test.rs`、`packages/desktop/src/main.test.tsx`，与 `test-design.md` 模块级 / sidecar 落点逐名一致）。`tasks.md` 不设测试编写 / 执行任务。 |
| 无归属文件 | 4 个模型缺口 / 包根文件（`.github/workflows/desktop-release.yml`、`packages/desktop/package.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`）+ 5 份模块文档 + 4 份模型声明（`NotifyChannel.toml`、`Settings.toml`、`Shell.toml`、`Desktop/Shell.toml`）+ `Desktop` 包根测试 4 份（`app-sidebar.test.tsx`、`ipc-contract.test.ts`、`main.test.tsx`、`ipc.test.ts`）+ `Backend.Infra.AgentRuntime` 归属既有测试 2 份（`db_tool_test.rs`、`loop_test.rs`，D-23），逐条写原因。 |

---

## 决策留痕（本相位裁定）

| 号 | 裁定 | 依据 / 影响 |
|---|---|---|
| D-1 | **契约先行**：本相位同批落 `design.md` / `tasks.md` + 3 份协议 + 5 份模块文档；实现与测试归下游相位。 | dev-design 架构写面（「契约与 design.md 一致」）；先例 `archi-model-per-element-toml` D-1。 |
| D-2 | **R-6 裁定：保留 `Backend.Infra.NotifyChannel → Backend.Infra.Store` 边**。worker 直接读全局库渠道配置（`store.get_notification_channel()`），不改成壳侧注入「配置读取」闭包；不反转通知方向、不新造「业务向通知词汇」。 | 先例 `agent-runtime → store`；壳侧闭包会把渠道配置模型知识漏进 Shell 且多一层泛型；proposal 拓扑定稿的预测成立。 |
| D-3 | **传输抽象 = 哑管道 trait（泛型、不装箱）**：`HttpTransport::send(&self, HttpRequest) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send`（RPITIT）；`HttpRequest { method, url, headers, body: Vec<u8> }`、`HttpResponse { status, body }`、`TransportError { message }`。状态码判定与 JSON 解析在协议层，不在传输层；`ReqwestTransport` 是唯一出现 reqwest 类型的地方。 | spec `desktop-crate-layout`「传输层哑管道与 URL 常量」；业务函数对 `T: HttpTransport` 泛型传递（`&T` 借用），零 `Arc<dyn …>` 装箱。 |
| D-4 | **凭证读点与字面护栏**：`credentials.rs` 是 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 的唯一读取点（`option_env!` 两枚**私有**常量，不导出常量避免 `undeclaredApi` 债）；对外只暴露 `builtin_credentials() -> Option<Credentials>` 与 `Credentials::new(client_id, client_secret)`（测试假值）。`Credentials` 不 derive `Debug`、手写遮蔽两字段；`WPS365_CLIENT_SECRET` 字面在产品源码（排除 `*_test.rs`）中恰一处（`credentials.rs` 的 `option_env!`）——**协议与其余 `.rs` 文件（含注释 / doc）MUST NOT 出现该字面**，错误串与日志用「WPS 应用凭证」措辞。 | AC-2；spec「源码零明文且读点唯一」。协议文档里已避免该字面（新 `lib.i.rs` 只写「两枚构建期凭证环境变量」）。 |
| D-5 | **渠道 sink 与队列单点**：`ChannelSink` 实现 `notification::Sink`；`deliver` 先过滤（`kind = Event` ∧ `level ∈ {Success, Error}`）再 `try_send`：`Full` ⇒ 丢弃 + 一行 `eprintln!`（含通知 id，不含正文）；`Closed` ⇒ 静默。队列容量 64 由 `channel_sink() -> (ChannelSink, tokio::sync::mpsc::Receiver<Notification>)` 在 crate 内单点建出（不导出常量）。 | AC-1；spec「队列满丢弃留痕」「只转终态」。 |
| D-6 | **R-5 裁定：方案 A（`NotificationBus::new(store)` 内恒装三条 sink）**：`sinks = [StoreNotificationSink, InAppSink, ChannelSink]`（落库 → in-app → 渠道），随后 `tauri::async_runtime::spawn(notify_channel::run_worker(rx, Arc::clone(&store), ReqwestTransport::new(), builtin_credentials()))`；`NotificationBus` 不加泛型；6 处 `new` 调用点（`main.rs` 1 + `notifications/mod_test.rs` 2 + `change_flow/mod_test.rs` 3）零改。既有 fixture 事件 level 为 `Warning` ⇒ 被过滤、零入队零噪声；worker 空闲挂 `rx.recv().await`，bus drop（tx 断）即退出。 | AC-1「sinks 装配顺序」；spec「装配顺序不可颠倒」；proposal §7 §8.3。 |
| D-7 | **worker 语义**：逐条 `store.get_notification_channel()`（不缓存配置，改配置即时生效）；未启用 / `receiver_id` 空白 / 凭证未内置 ⇒ 静默丢弃（凭证缺失时先排空 `rx`，零请求零日志）；消息文本 = `message` +（有非空 `body` 时 `\n` + `body`）按 Unicode 字符截断到 1024（超长取 1023 字符 + `…`）；应用 token 进程内缓存（`expires_in` 减 60s 余量，`tokio::time::Instant`），不落库；5xx / `Transport`：初次 + **最多 3 次重试**（共 4 次尝试），退避 1s → 2s → 4s；其余 4xx 永久失败仅一行留痕；401：作废缓存 → 重取 token → 重试发送一次（再 401 即留痕丢弃）。日志 / 错误串不含 token、secret、请求体与 `Authorization` 头。 | AC-1；spec「重试与 401 语义」；proposal D11。 |
| D-8 | **R-1 / R-8 裁定（设备码授权）**：业务层拆两步——`request_device_code`（`POST /oauth2/device/authorize`，表单 `client_id` + `scope=kso.user_base.read`）→ Shell 下发 `DeviceAuthEvent` → `poll_device_authorization`（按 `interval` 轮询 `POST /oauth2/token`，表单 `grant_type=urn:ietf:params:oauth:grant-type:device_code` + `device_code` + `client_id` + `client_secret`；`authorization_pending` 继续、`slow_down` 间隔 +5s、`access_denied` / `expired_token` 终态），成功后 `GET /v7/users/current`（Bearer 用户 token）取 `data.id` / `data.user_name`，用户 token 用完即弃。**截止**：整段以 `expires_in`（缺省 600s）为上限，到点 `Err(DeviceCodeExpired)`；**取消**：不设取消句柄——`on_event.send` 失败（前端通道已关）即返回 `Err`，不进入轮询。**R-1 未实测项**（scope 参数名 / 轮询是否带 `client_secret` / `interval` 缺省 / error 词表）按 RFC 8628 推演定稿，真机不符时改动限于 `protocol.rs` / `api.rs` 与假脚本（Q-1）。 | AC-4；spec「授权事件流」；proposal R-1 / R-8。 |
| D-9 | **测试发送**：`send_test_message(transport, credentials, receiver_id)` 以应用身份（`client_credentials`）发一条固定文本（`【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。`）；Shell 命令先读全局库记录：接收人空白 ⇒ `Err("尚未配置接收人：请先点击「授权获取」")`，凭证缺失 ⇒ `Err(ChannelError::CredentialsAbsent 指引串)`；**不要求 `enabled = true`**（先测后开是自然顺序）。 | AC-3；spec「已知失败映射指引串」。 |
| D-10 | **保存校验与默认**：`notification_channel_save` 在 Shell 命令层校验（trim `receiver_id` / `receiver_name`；`enabled && receiver_id.is_empty()` ⇒ `Err("启用渠道前请先授权获取接收人")`；`receiver_name` trim 后空 ⇒ `None`；`updated_at = now_millis()`），store 只做主键 upsert 不校验业务；`notification_channel_get` 未配置时返回 `NotificationChannelRecord::default_wps()`（`id = kind = "wpsCollaboration"`、`receiver_type = "user"`、`enabled = false`、`receiver_id = ""`、`receiver_name = None`、`updated_at = 0`）。 | AC-3「保存与读取闭环」；proposal「空 / 非法入参显式 Err」。 |
| D-11 | **读面视图 `NotificationChannelView { channel: NotificationChannelRecord, credentials_builtin: bool }`**：凭证状态行的数据源（`builtin_credentials().is_some()`）；记录本身**无任何凭证字段**（布尔状态不进记录、不进库）。`notification_channel_save` 返回 `NotificationChannelRecord`。 | AC-3 / AC-5；spec「凭证状态行（非输入框）」；避免把凭证状态混进持久化模型。 |
| D-12 | **失败词表 `ChannelError` 11 变体 + `Display` 中文指引串单点**：`CredentialsAbsent` / `InvalidClient`（`invalid_client`）/ `InvalidScope`（`invalid_scope` · `400000003`）/ `Privileges`（`403000001` · `ErrPrivileges`）/ `NoValidReceiver`（`no valid receiver`）/ `AccessDenied` / `DeviceCodeExpired` / `Transport(String)` / `Http { status, detail }` / `Protocol(String)` / `InvalidInput(String)`。Shell 命令 `.map_err(\|e\| e.to_string())`；前端不解析错误码。 | AC-3；spec「失败语义映射」。 |
| D-13 | **Store 模型**：`NotificationChannelRecord` 落 `model.rs`，`native_model(id = 21, version = 1)`（现役最大 id 20 → 21，**不补历史空洞**）、`serde(rename_all = "camelCase")` + `specta::Type`、`///` doc 派生；`global_models()` 增注册；`MODEL_ENTRIES` 增 `notification_channel` 行（`User` 维度、key_fields `["id"]`、schema `describe::schema_of::<NotificationChannelRecord>`、scan/walk 两函数）；`Store::get_notification_channel(&self) -> Result<Option<NotificationChannelRecord>, StoreError>`（主键直查，未配置 `Ok(None)`）；`Store::save_notification_channel(&self, record) -> Result<NotificationChannelRecord, StoreError>`（主键 upsert，单行覆盖）；`NotificationChannelRecord::default_wps()` 构造默认。**方法面协议留白**（Store 协议只钉类型面 + `dimension_of`，D-16 同款）。 | AC-3 / AC-10；spec `desktop-data-dimensions` / `desktop-workspace-store`。 |
| D-14 | **前端页面结构**：`views/settings/` 五文件（`index.ts` / `settings-view.tsx` / `components/channel-section.tsx` / `components/preflight-section.tsx` / `hooks/use-notification-channel.ts`）；`/settings` 路由挂 `<SettingsView />`（无 props、不依赖 root）；系统工具组**尾追加**「系统设置」（`nav-settings`、`SlidersHorizontal` 图标，既有项零位移）；不新增标准组件（前置准备用原生 `<details>`）；接收人**只读展示**（只由授权回填，不提供手输）；`openUrl` 调用唯一在 `use-notification-channel.ts`（授权事件到达自动打开 + 链接点击复用，`.catch(() => {})` 吞失败）；`data-testid` 清单：`settings-view`、`settings-credential-state`、`settings-channel-receiver`、`settings-channel-authorize`、`settings-channel-auth-prompt`、`settings-channel-user-code`、`settings-channel-verify-link`、`settings-channel-enabled`、`settings-channel-save`、`settings-channel-test`、`settings-channel-error`、`settings-channel-notice`、`settings-channel-preflight`。 | AC-5 / AC-8；spec `desktop-page-routing` / `desktop-notification-hub`「系统设置页」；R-11。 |
| D-15 | **零新配置键**：渠道配置落全局库、凭证构建期内置 ⇒ `KNOWN_KEYS` / `config.schema.json` 零 diff（`Backend.Core.Config` 禁止修改）。 | AC-12；spec `desktop-workspace-config` 零 delta。 |
| D-16 | **依赖增补与零新增包**：`[workspace.dependencies]` 增 `notify-channel = { path = "crates/infra/notify-channel" }`、`reqwest = "0.12"`（锁内 0.12.28）、`serde_urlencoded = "0.7"`（锁内 0.7.1）；`notify-channel` 依赖 `notification` + `store`（workspace 内恰两条）+ `reqwest` / `serde_json` / `serde_urlencoded` / `tokio`（features = `["time"]`）；表单编码用 `serde_urlencoded`（不手拼，避免 base64 secret 的百分号编码坑）；`Cargo.lock` 净新增包数 0；前端零新增 npm 依赖（复用 `@tauri-apps/plugin-opener`）。 | AC-10；proposal R-7；spec `desktop-crate-layout`。 |
| D-17 | **R-3 发版流水线**：`.github/workflows/desktop-release.yml` build job 在 `tauri-action` 前加守卫步（`[ -n "$WPS365_CLIENT_ID" ]` 与 `[ -n "$WPS365_CLIENT_SECRET" ]` 任一空即 `exit 1`，不 echo 值、不 `set -x`），`tauri-action` 的 `env:` 增两枚 secret（两腿共用同一 job 定义）；`RELEASE.md` 不随动（人工验证步骤记本稿 §人工验证步骤）。 | AC-2；spec `desktop-release-pipeline`。 |
| D-18 | **登记名字面由本相位（dev-design）定稿**（修订：原裁定把 `relation.apis` / `relation.types` 定稿与 `Desktop.Shell → Desktop.Views.Settings` 边留给实现相位，但实现相位受模型写锁保护无法落盘，属登记类缺陷 ⇒ 由设计相位承接）。本轮按代码事实（`archi_trace(edge)` + 值引用 / 类型引用分类）落盘：`Backend.Shell → Backend.Infra.NotifyChannel` `apis = ["ChannelError", "ReqwestTransport", "builtin_credentials", "channel_sink", "poll_device_authorization", "request_device_code", "run_worker", "send_test_message"]` / `types = ["ChannelSink", "Credentials", "HttpTransport"]`；`Backend.Shell → Backend.Infra.Store` `apis` 增 `NotificationChannelRecord`（`NotificationChannelRecord::default_wps` 值引用）→ `["AgentInstanceRecord", "AgentProviderRecord", "DbDimension", "NotificationChannelRecord", "StoreNotificationSink", "WorkspaceStores"]`（`types` 不变）；`Backend.Infra.NotifyChannel → Backend.Infra.Store` `types = ["Store"]`；`Backend.Infra.NotifyChannel → Backend.Core.Notification` `apis = ["NotificationKind"]` / `types = ["Notification", "NotificationLevel", "Sink"]`（`NotificationLevel` 只在 `matches!` 模式位出现，扫描事实归类型位——与 `Backend.Infra.Store → Backend.Core.Notification` 既有登记同形）；`Desktop.Shell → Desktop.Views.Settings` 无 `apis` / `types`（目标 `api = "none"`，与其余 `Desktop.Views.*` 边同形）。 | 登记真值来自代码与磁盘事实（`archi_trace(edge)` 核对）；`archi_check` 实测 `passed = true`（`undeclaredDependency` 29 → 28，零新增 error / warn）。 |
| D-19 | **计划读数不修（契约先行轮）**：契约先行后 `archi_check` 的 1 条 error 档 `apiUnfulfilled`（NotifyChannel）+ 2 条 warn 档 `apiUnfulfilled`（Shell / Store）是「协议已声明、实现未写」的必然中间态；实现相位补代码后归零（tasks 阶段 9）。该轮不为了绿读数删协议声明、不改 `config.json` 豁免。 | 先例 `archi-model-per-element-toml`「契约先行后读数」。 |
| D-20 | **测试面不进 `tasks.md` 执行任务**：断言随动 / 新用例 / 跑测试归 test-design 与实现；`tasks.md` 只留「测试面交接（非测试执行）」清单同步项；`design.md` 变更清单登记测试文件位置与机械随动面（源码文件范围唯一权威）。 | dev-design 不写测试任务纪律；先例 D-15。 |
| D-21 | **D-10 回溯修订（登记补全）**：① `### 无归属` 补登 `.dev-team/architecture/models/Desktop/Views/Settings.toml`（与 `NotifyChannel.toml` 同类项同形）；② `Desktop.Views.Settings` 组「契约资产」表交叉登记 `Settings.md` / `Settings.toml`（删「本组零契约资产」句，按「契约资产落点」口径：覆盖读数 = null ⇒ 归 `### 无归属` + 组内交叉登记）；③ 变更清单补登新测试文件落点——`crates/infra/notify-channel/src/*_test.rs`（7 份：`lib_test.rs` / `credentials_test.rs` / `protocol_test.rs` / `api_test.rs` / `sink_test.rs` / `worker_test.rs` / `static_guard_test.rs`）、`packages/desktop/src/views/settings/**/*.test.ts(x)`（4 份：`index.test.tsx` / `components/channel-section.test.tsx` / `components/preflight-section.test.tsx` / `hooks/use-notification-channel.test.ts`）、`crates/infra/store/src/lib_test.rs`、`packages/desktop/src/main.test.tsx`（与 `test-design.md` 模块级 / sidecar 落点逐名一致）；`tasks.md` 阶段 10 测试面交接同步随动。用例内容仍归 test-design（D-20）；拓扑零改（D-18 修订已落盘）。 | 回溯重做（D-10 登记类缺陷）；覆盖读数（`archi_resolve`：`store/src/lib_test.rs` → `Backend.Infra.Store`、`notify-channel/src/*_test.rs` → `Backend.Infra.NotifyChannel`、`views/settings/*.test.tsx` → `Desktop.Views.Settings`、`main.test.tsx` → `Desktop` 包根）；`test-design.md` 既有表述对齐。 |
| D-22 | **回溯补登（登记类缺陷，两处）**：① `Backend.Shell` 组「修改文件」表补登 `packages/desktop/src-tauri/src/commands/db/mod_test.rs`（同批随动（测试面）：`db_models` 全局清单行集加 `notification_channel`，user 四 → 五行）——Store 新增 `native_model(id = 21)` 全局模型后既有 `db_models` 断言必改；② `tasks.md` 阶段 11 第一项（三份 formatting-only 文件 `crates/core/archi/src/drift/report.rs` / `crates/core/archi/src/lib_test.rs` / `crates/infra/archi/src/lib_test.rs` 以 `git restore` 落净）由 `[x]` 改回 `[ ]`（工作区实测三份改动仍在盘、未还原，供 implement 重跑时落净）；`tasks.md` 阶段 10 测试面交接清单同步补 `src-tauri/src/commands/db/mod_test.rs`。`test-design.md` 的 `db_models()` 回归行（「既有断言原样复跑（本变更不涉其行为）」）表述陈旧，记入 Q-8（不越权改 `test-design.md`）。 | 回溯重做（回溯原因 ① / ②）；覆盖读数：`archi_resolve` `packages/desktop/src-tauri/src/commands/db/mod_test.rs` → `Backend.Shell`（`via = path`、`excluded = **/*_test.rs`）；拓扑零改。 |
| D-23 | **回溯补登（测试侧随动面，三份既有测试）**：① `packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs` 与 `loop_test.rs`（模型归属 `Backend.Infra.AgentRuntime`，不在本变更六组 ⇒ 归 `### 无归属`）：Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 无参清单 17 → 18 行、`scope = user` 4 → 5 行；`db_tool_test.rs` 命中四处计数锚（`db_tables无参返回十七行清单且不展开字段` 函数名「十七」→「十八」+ `list.len()` 17 → 18、`db_tables_scope三态收窄且下钻按维度派库` user 4 → 5 与无 scope 全列 17 → 18、`同一上下文两工具连续调用互不污染` 清单 17 → 18、`db_tables清单含session_preamble行…` 末 user 侧 4 → 5 行），`loop_test.rs` 命中 `db分派两工具到执行体且结果非错误` 的 `db_tables` 行（`rows.len() == 17` → 18、tag「表清单为 17 行数组（user 4 + workspace 13）」→「user 5 + workspace 13」）；② `packages/desktop/src/lib/ipc.test.ts`（模型归属 `Desktop` 包根 ⇒ 归 `### 无归属`）：生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled`，`bindings.ts` / `bindings.zod.ts` 均已含）⇒「生成绑定文本面零 enabled（类型与 schema 两面同源）」断言须收窄到 `archiApiCheck` DTO（不再对全文零 `enabled` 断言）；`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变；`tasks.md` 阶段 10 测试面交接清单同步补三份文件、阶段 11 增未完成随动项。下游测试侧遗留（`test-design.md` 627 行 `dimension_of("workspace")` 期望错（应 `User`）、漏 `envelope_test` 通知表登记行随动、test-gen 的 `static_guard_test.rs` 两处）记入 Q-9。 | 回溯重做（测试侧缺口，无产码违约）；覆盖读数：`archi_resolve` `crates/infra/agent/src/sdk/{db_tool_test,loop_test}.rs` → `Backend.Infra.AgentRuntime`（`via = path`、`excluded = **/*_test.rs`）、`packages/desktop/src/lib/ipc.test.ts` → `Desktop`（`via = path`、`excluded = **/*.test.ts`）；用例内容仍归 test-design（D-20）；拓扑零改。 |

---

## 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 渠道投递语义 | C1（`sink.rs` / `worker.rs` / `protocol.rs`：终态过滤、`try_send` 满丢弃留痕、队列 64、重试 / 401 / 4xx 分类、零 Tauri）+ C2（`NotificationBus::new` 三 sink 顺序 + worker spawn）；协议 `notify-channel/src/lib.i.rs`（`ChannelSink` / `channel_sink` / `run_worker` / `ChannelError`）；tasks 阶段 2 / 3 / 4 |
| AC-2 凭证内置与机密边界 | C1（`credentials.rs` 唯一 `option_env!` 读点、`Credentials` 遮蔽 Debug、`builtin_credentials`）+ C6（CI 守卫步 + env 注入）+ C2（未内置显式 `Err` 引导）；协议 `builtin_credentials` / `Credentials`；tasks 阶段 1 / 2 / 6 |
| AC-3 渠道配置与命令面 | C3（`NotificationChannelRecord` + `get/save_notification_channel` + envelope / describe）+ C2（四命令、两条 `pub async fn`、失败映射指引串、无凭证入参）；协议 Store `NotificationChannelRecord`、Shell `ChannelReceiver` / `NotificationChannelView` + 4 op；tasks 阶段 3 / 5 |
| AC-4 设备码授权 | C1（`request_device_code` / `poll_device_authorization`、`DeviceCode`、`ReceiverInfo`）+ C2（`notification_channel_authorize`：下发 `DeviceAuthEvent` → 轮询 → 返回 `ChannelReceiver`；用户 token 不落库）+ C5（授权进行中禁用、提示区）；tasks 阶段 2 / 5 / 8 |
| AC-5 系统设置页 | C5（五文件、`data-testid` 清单、失败 inline、前置准备、opener 第二调用点）+ C4（`/settings` 路由 + `nav-settings`）；协议 `DeviceAuthEvent`；tasks 阶段 8 |
| AC-6 本地与测试零真网 | C1（`HttpTransport` 哑管道 + `ReqwestTransport` 唯一真实实现、URL 常量）；测试面归 test-design（静态守卫扫描 `*_test.rs`、虚拟时间）；`design.md` 不写测试用例 |
| AC-7 出线面与命令清单随动 | C2（`all_commands!` 尾部追加四条；`bindings/mod_test.rs` / `lib_test.rs` 机械随动）+ tasks 阶段 7（`pnpm run bindings:export` 重生成产物，审 diff） |
| AC-8 路由与侧栏规格随动 | C4（`routes.tsx` + `app-sidebar.tsx`）；`app-sidebar.test.tsx` 随动（`### 无归属`）；tasks 阶段 8 |
| AC-9 架构模型 | 本稿起手 / 契约先行 / 登记定稿轮读数块；协议 3 份 + 模块文档 5 份已落盘；模型拓扑零改（proposal 相位已落）；登记定稿轮补齐四边 `apis` / `types` 与 `Desktop.Shell → Desktop.Views.Settings` 边（D-18 修订）；`archi_check` 实测 `passed = true`（`undeclaredDependency` 29 → 28、`protocolUnlinked` 23 存量、零新增 error / warn） |
| AC-10 分层与边界 | D-2 / D-16；C1 `Cargo.toml` 依赖面；C3 全局库注册；`### 无归属` 的 `src-tauri/Cargo.toml` 行；tasks 阶段 1 / 3 |
| AC-11 版本与范围纪律 | `### 无归属` 的 `packages/desktop/package.json` 行（`0.8.23 → 0.8.24`）；`tauri.conf.json` / `src-tauri/Cargo.toml` 版本行零改动；tasks 阶段 6 |
| AC-12 零 delta 面 | `### 禁止修改文件`（`Backend.Core.Config` / `Backend.Core.Orchestration.Control` / `Desktop.Components.Ui` / `Desktop.GeneratedBindings` 不进清单）；`crates/core/notification` 零改动（`Backend.Core.Notification` 组说明）；`src/lib/notify.ts` 零改动 |

---

## 架构组件（Architecture Components）

### C1 `Backend.Infra.NotifyChannel`（新 crate：`crates/infra/notify-channel`）

- **职责**：外部 IM 渠道（WPS 协作）的执行面——渠道 sink（终态过滤 + 有界队列）、单 worker（读配置 → 组消息 → token → 发送，重试 / 退避 / token 缓存）、协议层纯函数（URL / 表单 / JSON 编码、响应解析、错误分类、文本截断）、HTTP 传输边界（哑管道 trait + reqwest 唯一适配器）、构建期凭证常量。
- **文件位置**：`packages/desktop/src-tauri/crates/infra/notify-channel/`（`Cargo.toml` + `src/lib.rs` / `lib.i.rs` / `credentials.rs` / `transport.rs` / `reqwest_transport.rs` / `protocol.rs` / `api.rs` / `sink.rs` / `worker.rs`）。
- **依赖**：workspace 内 `notification`（`Sink` + 词表）+ `store`（`Store::get_notification_channel` / `NotificationChannelRecord`）；外部 `reqwest`（0.12，锁内既有）+ `serde_json` + `serde_urlencoded`（0.7，锁内既有）+ `tokio`（`sync` 来自 workspace，自加 `time`）。**零 Tauri / 零 `config` / 零 `workflow` / 零 `orchestration` / 零子进程**。
- **技术**：RPITIT `HttpTransport` trait（泛型传递、不装箱）；`tokio::sync::mpsc` 有界队列（64）；`tokio::time::sleep`（测试虚拟时间 `pause`/`advance` 可驱动）；纯函数协议层零 IO。
- **关键约束**：`credentials.rs` 唯一 `option_env!` 读点；`reqwest_transport.rs` 唯一 reqwest 类型触点；URL 常量 `https://openapi.wps.cn/...` 不经 env 注入；`WPS365_CLIENT_SECRET` 字面只出现在 `credentials.rs`（D-4）。

### C2 `Backend.Shell`（通知扇出点装配 + 渠道命令面）

- **职责**：把渠道 sink 与 worker 装进通知扇出点；提供渠道四命令（读 / 保存 / 测试发送 / 设备码授权）与出线 DTO；`all_commands!` 单一登记面尾部追加四条。
- **文件位置**：`packages/desktop/src-tauri/src/commands/notifications/mod.rs`（`NotificationBus::new` 装配 + `mod channel; pub use …`）、`commands/notifications/channel.rs`（新：四命令 + DTO + 测试缝 `*_with`）、`commands/mod.rs`（`all_commands!` 追加）、`src/lib.i.rs`（协议，已落盘）。
- **依赖**：`notify_channel`（`channel_sink` / `run_worker` / `ReqwestTransport` / `builtin_credentials` / `request_device_code` / `poll_device_authorization` / `send_test_message` / `ChannelError` / `Credentials`）、`store`（`WorkspaceStores` / `Store` / `NotificationChannelRecord`）、`notification`（`Hub` / `Sink` / 词表）、`tauri`（`Channel` / `State` / `AppHandle` / `async_runtime::spawn`）。
- **技术**：薄包装三件事（参数转换 → 调用 → 错误映射）；两条网络 IO 命令 `pub async fn`（留 tokio 运行时，不落阻塞池）；`*_with` 测试缝接 `&Store` / `T: HttpTransport` / `Option<Credentials>`（测试注入假传输与假凭证，不构造 `ReqwestTransport`）。
- **装配序**（不可颠倒）：`StoreNotificationSink` → `InAppSink` → `ChannelSink`；worker 由 `tauri::async_runtime::spawn` 起；`NotificationBus` 不加泛型。

### C3 `Backend.Infra.Store`（渠道配置模型）

- **职责**：`NotificationChannelRecord` 记录模型（user 维度全局库）、注册与信封登记、读写方法、`///` doc 派生的表 / 字段说明。
- **文件位置**：`crates/infra/store/src/model.rs`（记录 + `default_wps`）、`store.rs`（`global_models()` 注册 + `get_notification_channel` / `save_notification_channel`）、`envelope.rs`（`MODEL_ENTRIES` 行 + scan/walk）、`lib.rs`（`pub use`）、`lib.i.rs`（协议，已落盘）。
- **依赖**：既有 store 依赖面不变（`native_db` / `native_model` / `serde` / `specta`）；零新增依赖。
- **技术**：`native_model(id = 21, version = 1)`（不补空洞）；主键直查 / 主键 upsert；`describe` 全链派生（`///` doc + `rename_all` 归一）零手写文案。

### C4 `Desktop.Shell`（路由 + 侧栏）

- **职责**：路由表挂 `/settings`；侧栏「系统工具」组尾追加「系统设置」项。
- **文件位置**：`packages/desktop/src/routes.tsx`、`packages/desktop/src/components/app-sidebar.tsx`。
- **依赖**：`Desktop.Views.Settings`（经 `./views/settings` 入口 import，**边已由登记定稿轮落盘**，D-18 修订）、`lucide-react`（`SlidersHorizontal`，既有依赖）、`react-router`（既有）。
- **技术**：`<Route path="/settings" element={<SettingsView />} />`（欢迎态不可达由 `App` 只在壳态挂 Router 保证）；`NavLink` + `data-testid="nav-settings"`；`pathname === '/settings'` 派生 active。

### C5 `Desktop.Views.Settings`（系统设置页）

- **职责**：用户级（跨工作区）设置页——首期「通知渠道 · WPS 协作」区：凭证状态行、接收人（授权获取 + 验证链接 / 用户码）、启用开关、保存、测试发送、失败 inline、可折叠前置准备。
- **文件位置**：`packages/desktop/src/views/settings/`（`index.ts` / `settings-view.tsx` / `components/channel-section.tsx` / `components/preflight-section.tsx` / `hooks/use-notification-channel.ts`）。
- **依赖**：`Desktop.GeneratedBindings`（`ipc.notificationChannelGet/Save/Test/Authorize`、`Channel<DeviceAuthEvent>`、`NotificationChannelRecord` 等类型）、`Desktop.Components.Ui`（`Button` / `Input`? 仅 `Button` / `Field` 类原语；`Checkbox` 用 ui 原语）、`@tauri-apps/plugin-opener`（`openUrl`，第二登记调用点）。
- **技术**：hook 收口取数与动作（`loading` / `loadError` / `credentialsBuiltin` / `draft` / `actionError` / `actionNotice` / `authorizing` / `authPrompt`）；`Channel<DeviceAuthEvent>` 构造唯一处；`openUrl` 唯一调用处（`.catch(() => {})`）；前置准备用原生 `<details>`（不新增标准组件）。

### C6 构建期凭证注入与发版流水线（CI）

- **职责**：发版 build job 双腿注入两枚 secret + 缺 secret 守卫步；版本 bump。
- **文件位置**：`.github/workflows/desktop-release.yml`（build job 守卫步 + `tauri-action` env）、`packages/desktop/package.json`（`0.8.23 → 0.8.24`）。
- **依赖**：C1 `credentials.rs` 的 `option_env!` 读点（两枚环境变量在编译期被读取，未注入 ⇒ `None` 关闸）、C2 `builtin_credentials` 消费面（`NotificationBus::new` 装配与渠道命令面取内置常量，未内置显式 `Err`）、GitHub 仓库 secrets 配置（`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 只配 GitHub 仓库，不进仓库文件）。
- **技术**：`shell: bash` 守卫步（`[ -n "$…" ]`，不 echo 值、不 `set -x`）；secrets 只配 GitHub 仓库。

### C7 契约资产（协议 / 模块文档）

- **职责**：本相位落盘的 3 份协议（新增 `crates/infra/notify-channel/src/lib.i.rs`；增补 `src-tauri/src/lib.i.rs` / `crates/infra/store/src/lib.i.rs`）与 5 份模块文档（`NotifyChannel.md` / `Settings.md` 定稿，`Shell.md` / `Store.md` / `Desktop/Shell.md` 随动）——契约先行（D-1）的落盘载体。
- **协议**：`crates/infra/notify-channel/src/lib.i.rs`（新，已落盘 + 头块经 `archi_contract(format)` 刷）、`src-tauri/src/lib.i.rs`（增 3 类型 + 4 op + 转发 + `#[allow(dead_code, async_fn_in_trait)]`）、`crates/infra/store/src/lib.i.rs`（增 `NotificationChannelRecord` + `DbDimension::User` doc 随动）。
- **模块文档**：`models/Backend/Infra/NotifyChannel.md`（定稿：增「契约面」与轮询截止共识 / 场景）、`models/Desktop/Views/Settings.md`（定稿：授权提示 / 只读接收人）、`models/Backend/Shell.md`（79 命令、三 sink、渠道队列 64）、`models/Backend/Infra/Store.md`（全局 6 模型、渠道配置共识与场景）、`models/Desktop/Shell.md`（`/settings` 路由、系统工具组四项）。
- **依赖**：所属模块元素（`Backend.Infra.NotifyChannel` / `Backend.Shell` / `Backend.Infra.Store` / `Desktop.Shell` / `Desktop.Views.Settings`——协议地址由 `entry` 派生、文档落点随模型伴生）与 `archi_contract` 工具（协议头注释块刷新）。
- **技术**：`archi_contract(action = "format")` 刷新协议头注释块（块内文本不手改）；模型文档口径（五类要点段式定稿，声明名与协议逐字一致）。

---

## 变更清单（Change Inventory）

> **登记口径**：模块分组的一级身份是模型 FQN；`入口` / `覆盖` 取 `archi_detail` 读数（不手拼）。`*_test.rs` / `*.test.ts(x)` 的登记行只写**文件位置与机械随动面**（含新增测试文件落点，与 `test-design.md` 逐名一致）；用例内容归 test-design，本清单不写。**契约资产**（协议 / 模块文档 / 模型声明）同批改动已落盘（行内注明「**已落盘**」）：协议 / 模块文档归契约先行轮，模型声明（`relation.apis` / `relation.types` 与 `Desktop.Shell → Desktop.Views.Settings` 边）归登记定稿轮（D-18 修订）；实现相位不再手改这几份。`### 禁止修改文件` 不进清单。**归属说明**：proposal 的 `### 涉及模块` 与模型归属一致（6 组 FQN 逐字相同），无重分组；`src-tauri/Cargo.toml` / `Cargo.lock` 模型归属 `Backend` 包根、`.github/workflows/desktop-release.yml` 与 `packages/desktop/package.json` 无归属元素 ⇒ 归 `### 无归属`（逐条写原因）；`crates/infra/agent/src/sdk/db_tool_test.rs` / `loop_test.rs` 模型归属 `Backend.Infra.AgentRuntime`、`packages/desktop/src/lib/ipc.test.ts` 归属 `Desktop` 包根（均不在本变更六组，D-23）⇒ 同归 `### 无归属`。

### 模块 `Backend.Infra.NotifyChannel`

- **入口**：`packages/desktop/src-tauri/crates/infra/notify-channel/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/notify-channel/`
- **修改意图**：`新增行为`（新 crate：投递缝第二实现 + 渠道协议面）

**新增文件**

| 路径 | 说明 |
|---|---|
| `crates/infra/notify-channel/Cargo.toml` | 新 crate 清单（无公共符号；依赖面见 §依赖）：workspace 内依赖 `notification` + `store`；外部 `reqwest = { workspace = true }` / `serde_json = { workspace = true }` / `serde_urlencoded = { workspace = true }` / `tokio = { workspace = true, features = ["time"] }`；dev-deps `tokio`（`rt` / `macros` / `test-util`）+ `tempfile`（测试用全局库临时目录） |
| `crates/infra/notify-channel/src/lib.rs` | crate 根（无独立符号行；公共面即本组「公共函数 / API」与「类型定义」全部条目的再导出）：模块声明（`credentials` / `transport` / `reqwest_transport` / `protocol` / `api` / `sink` / `worker`）+ 公共面再导出（`Credentials` / `builtin_credentials` / `HttpRequest` / `HttpResponse` / `TransportError` / `HttpTransport` / `ReqwestTransport` / `ChannelSink` / `channel_sink` / `DeviceCode` / `ReceiverInfo` / `ChannelError` / `request_device_code` / `poll_device_authorization` / `send_test_message` / `run_worker`）；crate doc 记三条不变量（旁路 / 不递归 / 只投一次）与「零 Tauri / 零子进程 / 零配置」边界 |
| `crates/infra/notify-channel/src/lib.i.rs` | **协议（契约先行，已落盘）**：10 类型（`Credentials` / `HttpRequest` / `HttpResponse` / `TransportError` / `HttpTransport` / `ReqwestTransport` / `ChannelSink` / `DeviceCode` / `ReceiverInfo` / `ChannelError`）+ `trait Ops` 6 op（`builtin_credentials` / `channel_sink` / `run_worker` / `request_device_code` / `poll_device_authorization` / `send_test_message`）+ `impl Ops for ()` 见证；头块由 `archi_contract(format)` 生成 |
| `crates/infra/notify-channel/src/credentials.rs` | 唯一读构建环境的文件：两枚**私有** `option_env!` 常量（应用 ID / App Secret）+ `builtin_credentials()` + `Credentials`（`new`、字段 `pub(crate)`、手写 `Debug` 遮蔽两字段、不 derive `Debug`）；模块 doc 不写环境变量字面（D-4） |
| `crates/infra/notify-channel/src/transport.rs` | 哑管道边界：`HttpTransport` trait（`fn send(&self, request: HttpRequest) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send`）、`HttpRequest` / `HttpResponse` / `TransportError` |
| `crates/infra/notify-channel/src/reqwest_transport.rs` | 唯一出现 reqwest 类型的适配器 `ReqwestTransport`（`new()`；`send` 只发字节、回状态码 + 字节；零 JSON 解析、零状态码判定） |
| `crates/infra/notify-channel/src/protocol.rs` | 纯函数：URL 常量（`https://openapi.wps.cn/oauth2/token` / `/oauth2/device/authorize` / `/v7/users/current` / `/v7/messages/create`）、表单编码（`serde_urlencoded`）、JSON 请求体拼装、响应解析、错误分类（`invalid_client` / `invalid_scope` / `400000003` / `403000001` / `ErrPrivileges` / `no valid receiver` / 401 / 5xx / 4xx）、`ChannelError`（11 变体 + `Display` 指引串）、消息文本合成与 1024 字符截断、终态过滤判据 |
| `crates/infra/notify-channel/src/api.rs` | 业务层 async 函数：`DeviceCode` / `ReceiverInfo` 类型；`pub` 高层 `request_device_code` / `poll_device_authorization` / `send_test_message`；`pub(crate)` 低层 `client_credentials` / `device_authorize` / `poll_device_token` / `users_current` / `messages_create`（全收 `&T: HttpTransport`）；常量 `MAX_TRANSIENT_RETRIES = 3`、`BACKOFF_BASE = 1s`、`TOKEN_EXPIRY_MARGIN = 60s`、`DEVICE_POLL_DEFAULT_INTERVAL_SECS = 5`、`DEVICE_SLOW_DOWN_STEP_SECS = 5` |
| `crates/infra/notify-channel/src/sink.rs` | `ChannelSink`（实现 `notification::Sink`：过滤 `Event` + `Success`/`Error` → `try_send`；`Full` ⇒ 丢弃 + 一行 `eprintln!`；`Closed` ⇒ 静默）+ `channel_sink()` 工厂（内部 `tokio::sync::mpsc::channel(64)`，容量单点） |
| `crates/infra/notify-channel/src/worker.rs` | `run_worker`：凭证缺 ⇒ 排空静默丢弃；逐条读 `store.get_notification_channel()`（未启用 / 接收人空白 ⇒ 静默丢弃）；组消息（`compose_message_text`）→ 应用 token 缓存（`tokio::time::Instant`）→ `messages_create`；5xx / `Transport` 重试（初次 + 3 次，1s/2s/4s）；其余 4xx 永久仅留痕；401 作废缓存重取 token 重试一次；日志不含 token / secret / 请求体 |
| `crates/infra/notify-channel/src/lib_test.rs` | 新测试文件（测试面，test-design 模块级落点，**不在盘**）：公共面再导出 16 声明与协议一致性 / 契约资产读盘核对（用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/credentials_test.rs` | 新测试文件（测试面）：`builtin_credentials` / `Credentials` / 字面护栏（用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/protocol_test.rs` | 新测试文件（测试面）：协议层纯函数（URL / 表单 / JSON / 错误分类 / 文本截断 / 终态判据）与 `ChannelError` 指引串（用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/api_test.rs` | 新测试文件（测试面）：`request_device_code` / `poll_device_authorization` / `send_test_message`（假传输；用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/sink_test.rs` | 新测试文件（测试面）：`channel_sink` 容量 64 / `ChannelSink::deliver` 终态过滤与满丢弃留痕（用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/worker_test.rs` | 新测试文件（测试面）：`run_worker` FIFO / 未就绪静默 / 退避重试 / 401 重取 token / token 缓存（虚拟时间；用例内容归 test-design，D-20） |
| `crates/infra/notify-channel/src/static_guard_test.rs` | 新测试文件（测试面）：Cargo 依赖面 / CI 守卫步与注入 / 零真实客户端构造 / `ReqwestTransport` 唯一触点静态扫描（用例内容归 test-design，D-20） |

**修改文件**

<!-- 本组零修改文件（新 crate 全量新增）。 -->

**公共函数 / API**

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `builtin_credentials` | `crates/infra/notify-channel/src/credentials.rs` | 新增 | `pub fn builtin_credentials() -> Option<Credentials>` | 两枚构建期环境常量任一缺失 / 空白 ⇒ `None`；契约：`src/lib.i.rs` op（**已落盘**） |
| `Credentials::new` | `crates/infra/notify-channel/src/credentials.rs` | 新增 | `pub fn new(client_id: &str, client_secret: &str) -> Credentials` | 假凭证 / 测试构造（字段私有；`Debug` 遮蔽）；构造入口不声明为 op（契约 doc 已记） |
| `channel_sink` | `crates/infra/notify-channel/src/sink.rs` | 新增 | `pub fn channel_sink() -> (ChannelSink, tokio::sync::mpsc::Receiver<Notification>)` | 建容量 64 有界通道 + 渠道 sink（容量单点）；协议 op 以 `serde_json::Value` 占位 receiver（跨 crate 类型无协议落点，D-3） |
| `ChannelSink::deliver` | `crates/infra/notify-channel/src/sink.rs` | 新增 | `fn deliver(&self, notification: &Notification)` | `notification::Sink` 实现：终态过滤 + 非阻塞 `try_send`；失败不上抛 |
| `run_worker` | `crates/infra/notify-channel/src/worker.rs` | 新增 | `pub async fn run_worker<T: HttpTransport>(rx: tokio::sync::mpsc::Receiver<Notification>, store: std::sync::Arc<Store>, transport: T, credentials: Option<Credentials>)` | 单协程 FIFO；退出随 `rx` 关闭（不 flush / 无关停握手）；协议 op 同形（`rx` / `store` 以 `serde_json::Value` 占位） |
| `request_device_code` | `crates/infra/notify-channel/src/api.rs` | 新增 | `pub async fn request_device_code<T: HttpTransport>(transport: &T, credentials: &Credentials) -> Result<DeviceCode, ChannelError>` | 发起设备码授权（首跳）；契约 op（**已落盘**） |
| `poll_device_authorization` | `crates/infra/notify-channel/src/api.rs` | 新增 | `pub async fn poll_device_authorization<T: HttpTransport>(transport: &T, credentials: &Credentials, code: &DeviceCode) -> Result<ReceiverInfo, ChannelError>` | 轮询 token → `users/current`；按 `expires_in` 截止；契约 op（**已落盘**） |
| `send_test_message` | `crates/infra/notify-channel/src/api.rs` | 新增 | `pub async fn send_test_message<T: HttpTransport>(transport: &T, credentials: &Credentials, receiver_id: &str) -> Result<(), ChannelError>` | 应用身份发固定测试文本；契约 op（**已落盘**） |
| `HttpTransport::send` | `crates/infra/notify-channel/src/transport.rs` | 新增 | `fn send(&self, request: HttpRequest) -> impl std::future::Future<Output = Result<HttpResponse, TransportError>> + Send` | 哑管道（trait 方法；协议以 `HttpTransport` 类型占位） |
| `ReqwestTransport::new` | `crates/infra/notify-channel/src/reqwest_transport.rs` | 新增 | `pub fn new() -> ReqwestTransport` | 唯一真实传输构造（仅壳侧 `NotificationBus::new` / 命令调用；测试代码 MUST NOT 构造） |

**类型定义**

| 类型 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `Credentials` | `credentials.rs`（真身）+ `src/lib.i.rs`（协议，**已落盘**） | 新增 | 凭证载体：两字段 `pub(crate)`、不 derive `Debug`、手写遮蔽；不落库 / 不进日志 |
| `HttpRequest` | `transport.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | `{ method: String, url: String, headers: Vec<(String, String)>, body: Vec<u8> }` |
| `HttpResponse` | `transport.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | `{ status: u16, body: Vec<u8> }` |
| `TransportError` | `transport.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | `{ message: String }`（网络层错误，不含凭证 / 请求体） |
| `HttpTransport` | `transport.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | 传输缝 trait（协议按类型位占位声明） |
| `ReqwestTransport` | `reqwest_transport.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | 唯一 reqwest 适配器 |
| `ChannelSink` | `sink.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | 渠道 sink（`notification::Sink` 实现） |
| `DeviceCode` | `api.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | `{ device_code, user_code, verification_uri, verification_uri_complete, interval, expires_in }`（不 derive `Debug`） |
| `ReceiverInfo` | `api.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | `{ receiver_id: String, receiver_name: Option<String> }` |
| `ChannelError` | `protocol.rs` + `src/lib.i.rs`（**已落盘**） | 新增 | 11 变体封闭词表 + `Display` 中文指引串（不含凭证） |

**配置**

<!-- 本组零配置键：渠道配置落全局库模型（Backend.Infra.Store），凭证为构建期内置常量；KNOWN_KEYS / config.schema.json 零新键。 -->

**契约资产**

| 资产 | 路径 | 变化 | 说明 |
|---|---|---|---|
| 协议 | `crates/infra/notify-channel/src/lib.i.rs` | 新增（**已落盘**） | 新 crate 的协议地址由 `entry` 派生；头块由 `archi_contract(format)` 生成；本相位 `archi_check` 该元素 1 条 error 档 `apiUnfulfilled`（计划读数，D-19） |
| 模块文档 | `.dev-team/architecture/models/Backend/Infra/NotifyChannel.md` | 定稿（**已落盘**，落点归 `### 无归属`） | 增「契约面」段 + 轮询截止共识 / 场景 |
| 模型声明 | `.dev-team/architecture/models/Backend/Infra/NotifyChannel.toml` | 登记定稿（**已落盘**，落点归 `### 无归属`） | 登记定稿轮（D-18 修订）：`→ Backend.Core.Notification` `apis = ["NotificationKind"]` / `types = ["Notification", "NotificationLevel", "Sink"]`；`→ Backend.Infra.Store` `types = ["Store"]` |

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/src/`
- **修改意图**：`新增行为`（四条渠道命令 + 通知扇出点第三条 sink 装配）

**新增文件**

| 路径 | 说明 |
|---|---|
| `packages/desktop/src-tauri/src/commands/notifications/channel.rs` | 渠道四命令 + 出线 DTO（`ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`）+ `pub(crate)` 测试缝 `notification_channel_get_with` / `notification_channel_save_with` / `notification_channel_test_with` / `notification_channel_authorize_with`（沿 `exec/agent.rs` 子模块先例） |

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/notifications/mod.rs` | 增 `mod channel;` 与 `pub use channel::{notification_channel_authorize, notification_channel_get, notification_channel_save, notification_channel_test, ChannelReceiver, DeviceAuthEvent, NotificationChannelView};`；`NotificationBus::new(store)` 装配三条 sink（落库 → in-app → 渠道：`let (sink, receiver) = notify_channel::channel_sink();`）并 `tauri::async_runtime::spawn(notify_channel::run_worker(receiver, Arc::clone(&store), ReqwestTransport::new(), builtin_credentials()))`；模块头 doc 与 `new` 的 doc 措辞随动（三 sink 顺序 / 渠道旁路） | C2；AC-1 / AC-3 / AC-4 |
| `packages/desktop/src-tauri/src/commands/mod.rs` | `all_commands!` 尾部按序追加四条：`$crate::commands::notifications::notification_channel_get,` → `notification_channel_save,` → `notification_channel_test,` → `notification_channel_authorize,`（既有 75 条零位移，总数 75 → 79） | C2；AC-7 |
| `packages/desktop/src-tauri/src/lib.i.rs` | 协议增补（**已落盘**）：类型 `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`（`channel: serde_json::Value` 占位跨 crate 记录）；`trait Ops` 尾追加 4 op（`notification_channel_get` / `notification_channel_save` / `notification_channel_test` / `notification_channel_authorize`，后两条 `async fn`）+ `impl Ops for ()` 转发；`trait Ops` 头加 `#[allow(dead_code, async_fn_in_trait)]` | 契约先行；`archi_check` 该元素 1 条 warn 档 `apiUnfulfilled`（不可判降级，计划读数） |
| `packages/desktop/src-tauri/src/commands/notifications/mod_test.rs` | 同批随动（测试面）：既有五命令 / 装配序断言随三 sink；渠道命令新用例归 test-design | 机械随动 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 同批随动（测试面）：命令清单 / 尾部追加序 / DTO 清单加四命令与 `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView`（生成物断言随 `bindings:export` 之后） | 机械随动（AC-7） |
| `packages/desktop/src-tauri/src/lib_test.rs` | 同批随动（测试面）：登记面条目数 75 → 79、末项 `notification_channel_authorize`、倒数第二 `notification_channel_test`（原末项 `agent_queue_prompt` 退一位） | 机械随动（AC-7） |
| `packages/desktop/src-tauri/src/commands/db/mod_test.rs` | 同批随动（测试面）：`db_models` 全局清单行集加 `notification_channel`（user 四 → 五行）——`db_models_scope_global忽略root仅返回user维度四行且blank_root不影响`（改名「五行」+ 行集增 `("notification_channel", 0)` + 失败消息随动）与 `两库清单互不混列_跨维度模型名扫描err`（全局行集 / 计数断言随动） | 机械随动（Store 新增 `native_model(id = 21)` 全局模型 ⇒ `db_models` 全局清单 4 → 5 行，测试必改）；模型归属 `Backend.Shell`（`archi_resolve` `via = path`、`excluded = **/*_test.rs`）；D-22 回溯补登 |

**公共函数 / API**

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `NotificationBus::new` | `commands/notifications/mod.rs` | 修改 | `pub fn new(store: Arc<Store>) -> Self` | 签名不变；装配三条 sink（落库 → in-app → 渠道）并起 worker；6 处调用点零改（D-6） |
| `notification_channel_get` | `commands/notifications/channel.rs`（经 `mod.rs` 重导出） | 新增 | `pub fn notification_channel_get(stores: tauri::State<'_, WorkspaceStores>) -> Result<NotificationChannelView, String>` | 读全局库渠道配置（未配置返回 `default_wps()`）；`credentials_builtin = builtin_credentials().is_some()`；契约：`lib.i.rs` op（**已落盘**） |
| `notification_channel_save` | `commands/notifications/channel.rs` | 新增 | `pub fn notification_channel_save(stores: tauri::State<'_, WorkspaceStores>, enabled: bool, receiver_id: &str, receiver_name: Option<&str>) -> Result<NotificationChannelRecord, String>` | trim + 启用须有接收人（否则 `Err`）；`updated_at = now_millis()`；store upsert；契约：`lib.i.rs` op（协议以 `serde_json::Value` 占位返回记录） |
| `notification_channel_test` | `commands/notifications/channel.rs` | 新增 | `pub async fn notification_channel_test(stores: tauri::State<'_, WorkspaceStores>) -> Result<(), String>` | `async` 网络 IO（留 tokio 运行时）；接收人空白 / 凭证缺失显式 `Err`；失败 `Err` 为 `ChannelError::Display` 指引串；契约：`lib.i.rs` op |
| `notification_channel_authorize` | `commands/notifications/channel.rs` | 新增 | `pub async fn notification_channel_authorize(on_event: tauri::ipc::Channel<DeviceAuthEvent>) -> Result<ChannelReceiver, String>` | 发起授权 → `on_event.send(DeviceAuthEvent)`（失败即中止）→ 轮询 → 返回 `ChannelReceiver`；契约：`lib.i.rs` op（`on_event` 以 `serde_json::Value` 占位） |

> **内部测试缝（`pub(crate)`，不属导出面，不声明为 op）**：`notification_channel_get_with(store: &Store) -> Result<NotificationChannelView, String>`、`notification_channel_save_with(store: &Store, enabled: bool, receiver_id: &str, receiver_name: Option<&str>) -> Result<NotificationChannelRecord, String>`、`notification_channel_test_with<T: HttpTransport>(store: &Store, transport: T, credentials: Option<Credentials>) -> Result<(), String>`、`notification_channel_authorize_with<T: HttpTransport>(on_event: Channel<DeviceAuthEvent>, transport: T, credentials: Option<Credentials>) -> Result<ChannelReceiver, String>`（测试注入假传输 / 假凭证，不构造 `ReqwestTransport`）。

**类型定义**

| 类型 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `ChannelReceiver` | `commands/notifications/channel.rs` + `lib.i.rs`（**已落盘**） | 新增 | `{ receiver_id: String, receiver_name: Option<String> }`；serde camelCase + `specta::Type`（线名 `receiverId` / `receiverName`） |
| `DeviceAuthEvent` | `commands/notifications/channel.rs` + `lib.i.rs`（**已落盘**） | 新增 | `{ verification_uri_complete: String, user_code: String, expires_in: i64 }`；线名 `verificationUriComplete` / `userCode` / `expiresIn`；`Channel<DeviceAuthEvent>` 载荷 |
| `NotificationChannelView` | `commands/notifications/channel.rs` + `lib.i.rs`（**已落盘**） | 新增 | `{ channel: NotificationChannelRecord, credentials_builtin: bool }`（协议副本 `channel` 以 `serde_json::Value` 占位，跨 crate 类型无协议落点） |

**配置**

<!-- 本组零配置键：无 KNOWN_KEYS 变更。 -->

**契约资产**

| 资产 | 路径 | 变化 | 说明 |
|---|---|---|---|
| 协议 | `packages/desktop/src-tauri/src/lib.i.rs` | 修改（**已落盘**） | 3 类型 + 4 op + 转发 + trait 属性；协议未接线（存量 `protocolUnlinked`） |
| 模块文档 | `.dev-team/architecture/models/Backend/Shell.md` | 随动（**已落盘**，落点归 `### 无归属`） | 79 条命令、三 sink 装配与渠道四命令、渠道队列 64 |
| 模型声明 | `.dev-team/architecture/models/Backend/Shell.toml` | 登记定稿（**已落盘**，落点归 `### 无归属`） | 登记定稿轮（D-18 修订）：`→ Backend.Infra.NotifyChannel` `apis` 8 名 / `types` 3 名；`→ Backend.Infra.Store` `apis` 增 `NotificationChannelRecord`（`types` 不变） |

### 模块 `Backend.Infra.Store`

- **入口**：`packages/desktop/src-tauri/crates/infra/store/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/store/`
- **修改意图**：`新增行为`（`NotificationChannelRecord` 模型 + 读写方法）

**新增文件**

| 路径 | 说明 |
|---|---|
| `crates/infra/store/src/lib_test.rs` | 新测试文件（测试面，test-design 模块级落点，**不在盘**）：`NotificationChannelRecord` 出口面 / `dimension_of()` / `global_models()` 注册 / `MODEL_ENTRIES` / `DbDimension::User` doc / 协议一致性（用例内容归 test-design，D-20；实现相位新建并在 `lib.rs` 尾挂 `#[cfg(test)] mod lib_test;`） |

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/infra/store/src/model.rs` | 新增 `NotificationChannelRecord`（`native_model(id = 21, version = 1)`、`serde(rename_all = "camelCase")` + `specta::Type`、`///` doc、7 字段无凭证）+ `NotificationChannelRecord::default_wps()` + 私有常量（`"wpsCollaboration"` / `"user"`） | C3；AC-3 |
| `crates/infra/store/src/store.rs` | `global_models()` 增 `define::<NotificationChannelRecord>()`；新增 `get_notification_channel`（主键直查，`Ok(None)` = 未配置）与 `save_notification_channel`（主键 upsert，单行覆盖，返回落库记录）；`DbDimension::User` doc 随动 | C3；AC-3 / AC-10 |
| `crates/infra/store/src/envelope.rs` | `MODEL_ENTRIES` 增 `notification_channel` 行（`User` 维度、key_fields `["id"]`、schema `describe::schema_of::<NotificationChannelRecord>`）+ `scan_notification_channels` / `walk_notification_channels` 两函数 + import | C3；AC-3 |
| `crates/infra/store/src/lib.rs` | `pub use model::{…, NotificationChannelRecord, …}` | C3 |
| `crates/infra/store/src/lib.i.rs` | 协议增补（**已落盘**）：`NotificationChannelRecord` 类型（camelCase）；`DbDimension::User` doc 增「通知渠道配置」 | 契约先行；`archi_check` 该元素 1 条 warn 档 `apiUnfulfilled`（不可判降级，计划读数） |
| `crates/infra/store/src/model_test.rs` | 同批随动（测试面）：id 21 / version 1 / 字段面锚；新用例归 test-design | 机械随动 |
| `crates/infra/store/src/store_test.rs` | 同批随动（测试面）：全局模型清单断言加 `notification_channel`（`open_global列user维度…` 等计数锚）；新用例归 test-design | 机械随动 |
| `crates/infra/store/src/envelope_test.rs` | 同批随动（测试面）：`注册表按维度分组…` 全局模型行集加 `notification_channel` | 机械随动 |
| `crates/infra/store/src/describe_test.rs` | 同批随动（测试面）：表清单两维度行集 / 字段说明派生锚加 `notification_channel` | 机械随动 |

**公共函数 / API**

> **接口面留白 / 无可用契约（D-13）**：Store 协议只钉类型面与自由函数 `dimension_of`（`trait Ops` 1 op）；库句柄的读写方法面在协议里**无 op 声明**（方法签名携跨 crate 具名类型，既有 20 余方法同款留白）。下表三条为新增公开方法，签名与行为以实现文件为唯一事实。

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `Store::get_notification_channel` | `crates/infra/store/src/store.rs` | 新增 | `pub fn get_notification_channel(&self) -> Result<Option<NotificationChannelRecord>, StoreError>` | 全局库主键直查（`id = "wpsCollaboration"`）；未配置 `Ok(None)`；workspace 库实例返回 `StoreError::Db`（模型组未注册） |
| `Store::save_notification_channel` | `crates/infra/store/src/store.rs` | 新增 | `pub fn save_notification_channel(&self, record: NotificationChannelRecord) -> Result<NotificationChannelRecord, StoreError>` | 主键 upsert（单行覆盖）；不做业务校验（校验在命令层）；返回落库记录 |
| `NotificationChannelRecord::default_wps` | `crates/infra/store/src/model.rs` | 新增 | `pub fn default_wps() -> NotificationChannelRecord` | 未配置默认：`id = kind = "wpsCollaboration"`、`receiver_type = "user"`、`enabled = false`、`receiver_id = ""`、`receiver_name = None`、`updated_at = 0` |

**类型定义**

| 类型 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `NotificationChannelRecord` | `model.rs`（真身）+ `lib.i.rs`（协议，**已落盘**） | 新增 | `{ id: String, kind: String, enabled: bool, receiver_type: String, receiver_id: String, receiver_name: Option<String>, updated_at: i64 }`；`native_model(id = 21, version = 1)`；无凭证字段；表名 `notification_channel`（`User` 维度） |

**配置**

<!-- 本组零配置键。 -->

**契约资产**

| 资产 | 路径 | 变化 | 说明 |
|---|---|---|---|
| 协议 | `packages/desktop/src-tauri/crates/infra/store/src/lib.i.rs` | 修改（**已落盘**） | 增 `NotificationChannelRecord` 类型（camelCase 与实现一致） |
| 模块文档 | `.dev-team/architecture/models/Backend/Infra/Store.md` | 随动（**已落盘**，落点归 `### 无归属`） | 全局 6 模型、渠道配置单行无凭证共识、workspace 库误读场景 |

### 模块 `Backend.Core.Notification`

- **入口**：`packages/desktop/src-tauri/crates/core/notification/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/notification/`
- **修改意图**：`内部实现`（**本组零文件改动**：词表 / 投递缝 / 扇出点形状不变，新渠道是投递缝的第二实现；公开面与实现均零 diff）

<!-- 本组零新增 / 修改文件、零公共函数 / 类型 / 配置 / 契约资产改动：Sink 缝与 Notification 词表零变化（AC-12）。 -->

### 模块 `Desktop.Shell`

- **入口**：`packages/desktop/src/main.tsx`
- **覆盖**：`./packages/desktop/src/app.tsx`、`./packages/desktop/src/routes.tsx`、`./packages/desktop/src/main.tsx`、`./packages/desktop/src/components/app-sidebar.tsx`、`./packages/desktop/src/components/notification-bell.tsx`
- **修改意图**：`新增行为`（`/settings` 路由 + `nav-settings`）

**新增文件**

<!-- 本组零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/routes.tsx` | `import { SettingsView } from './views/settings';`；路由表在 `/architecture` 之后、兜底重定向之前增 `<Route path="/settings" element={<SettingsView />} />`（不传 `root`） | C4；AC-5 / AC-8；`Desktop.Shell → Desktop.Views.Settings` 边已由登记定稿轮落盘（D-18 修订） |
| `packages/desktop/src/components/app-sidebar.tsx` | `SystemToolsGroup` 尾追加「系统设置」项：`<NavLink data-testid="nav-settings" to="/settings">` + `<SlidersHorizontal />` + 「系统设置」；active 由 `pathname === '/settings'` 派生；组注释随动 | C4；AC-8（既有 `nav-changes` / `nav-agent` / `nav-agents` / `nav-db` 语义与位序不变） |

**公共函数 / API**

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `AppRoutes` | `packages/desktop/src/routes.tsx` | 修改 | `export function AppRoutes({ root }: { root: string }): React.JSX.Element` | 签名不变；路由表新增 `/settings`（`SettingsView` 不消费 `root`） |
| `AppSidebar` | `packages/desktop/src/components/app-sidebar.tsx` | 修改 | `export function AppSidebar(props: AppSidebarProps): React.JSX.Element` | 签名不变；系统工具组四项（尾追加 `nav-settings`） |

**类型定义**

<!-- 本组零类型改动（前端无协议面，api = "none"）。 -->

**配置**

<!-- 本组零配置键。 -->

**契约资产**

| 资产 | 路径 | 变化 | 说明 |
|---|---|---|---|
| 模型声明 | `.dev-team/architecture/models/Desktop/Shell.toml` | 登记定稿（**已落盘**，落点归 `### 无归属`） | 登记定稿轮（D-18 修订）：补落 `Desktop.Shell → Desktop.Views.Settings` 边（desc「路由表挂载系统设置视图」，无 `apis` / `types`） |

<!-- 本组无协议资产（api = "none"：接口面留白 / 无可用契约）。 -->

### 模块 `Desktop.Views.Settings`

- **入口**：`packages/desktop/src/views/settings/index.ts`
- **覆盖**：`./packages/desktop/src/views/settings/`
- **修改意图**：`新增行为`（新视图：通知渠道配置 / 授权 / 测试发送）

**新增文件**

| 路径 | 说明 |
|---|---|
| `packages/desktop/src/views/settings/index.ts` | 目录入口：`export { SettingsView } from './settings-view';`（路由表经此 import） |
| `packages/desktop/src/views/settings/settings-view.tsx` | `SettingsView`：页标题「系统设置」+ `<ChannelSection />` + `<PreflightSection />`（无 props、不依赖当前根；`data-testid="settings-view"`） |
| `packages/desktop/src/views/settings/components/channel-section.tsx` | 「通知渠道 · WPS 协作」区：凭证状态行（`settings-credential-state`：已内置 / 未内置）/ 接收人只读行（`settings-channel-receiver`）+「授权获取」按钮（`settings-channel-authorize`，`authorizing` 时禁用）+ 授权提示区（`settings-channel-auth-prompt`：用户码 `settings-channel-user-code` + 验证链接 `settings-channel-verify-link`）/ 启用开关（`settings-channel-enabled`）/ 保存（`settings-channel-save`）/ 测试发送（`settings-channel-test`）/ inline 失败块（`settings-channel-error`）/ 成功提示（`settings-channel-notice`） |
| `packages/desktop/src/views/settings/components/preflight-section.tsx` | 可折叠「前置准备」（原生 `<details data-testid="settings-channel-preflight">`，7 条：应用凭证、权限申请、版本发布审批、可用范围、企业套餐权益、IP 白名单、接口签名未开启才可用） |
| `packages/desktop/src/views/settings/hooks/use-notification-channel.ts` | `useNotificationChannel`：挂载 `ipc.notificationChannelGet()`；`save()` → `ipc.notificationChannelSave(enabled, receiverId, receiverName)`；`test()` → `ipc.notificationChannelTest()`；`authorize()` → `new Channel<DeviceAuthEvent>()` + `ipc.notificationChannelAuthorize(channel)`（`onmessage` 置 `authPrompt` 并 `openUrl(verificationUriComplete).catch(() => {})`；成功回填 `receiverId` / `receiverName`）；失败一律置 `actionError`（inline），成功置 `actionNotice` |
| `packages/desktop/src/views/settings/index.test.tsx` | 新测试文件（测试面，test-design 模块级落点，**不在盘**）：设置页入口与组合（用例内容归 test-design，D-20） |
| `packages/desktop/src/views/settings/components/channel-section.test.tsx` | 新测试文件（测试面）：渠道区（凭证状态行 / 授权 / 保存 / 测试发送 / inline 失败，用例内容归 test-design，D-20） |
| `packages/desktop/src/views/settings/components/preflight-section.test.tsx` | 新测试文件（测试面）：前置准备可折叠块（用例内容归 test-design，D-20） |
| `packages/desktop/src/views/settings/hooks/use-notification-channel.test.ts` | 新测试文件（测试面）：取数与动作 / `Channel<DeviceAuthEvent>` / `openUrl`（用例内容归 test-design，D-20） |

**修改文件**

<!-- 本组零修改文件（新视图全量新增）。 -->

**公共函数 / API**

| 标识符 | 所在文件 | 变化 | 完整签名 | 说明 |
|---|---|---|---|---|
| `SettingsView` | `settings-view.tsx`（经 `index.ts` 导出） | 新增 | `export function SettingsView(): React.JSX.Element` | 页面根；无 props（不携带 workspace root） |
| `ChannelSection` | `components/channel-section.tsx` | 新增 | `export function ChannelSection(): React.JSX.Element` | 「通知渠道 · WPS 协作」区（内部消费 `useNotificationChannel`）；`data-testid` 清单见 D-14 |
| `PreflightSection` | `components/preflight-section.tsx` | 新增 | `export function PreflightSection(): React.JSX.Element` | 可折叠前置准备（原生 `<details>`，7 条静态文案） |
| `useNotificationChannel` | `hooks/use-notification-channel.ts` | 新增 | `export function useNotificationChannel(): NotificationChannelState` | 取数与动作收口；`Channel<DeviceAuthEvent>` 构造与 `openUrl` 调用唯一处 |

**类型定义**

| 类型 | 所在文件 | 变化 | 说明 |
|---|---|---|---|
| `NotificationChannelState` | `hooks/use-notification-channel.ts` | 新增 | `{ loading: boolean; loadError: string \| null; credentialsBuiltin: boolean; draft: { enabled: boolean; receiverId: string; receiverName: string \| null } \| null; actionError: string \| null; actionNotice: string \| null; authorizing: boolean; authPrompt: DeviceAuthEvent \| null; setEnabled: (enabled: boolean) => void; save: () => Promise<void>; test: () => Promise<void>; authorize: () => Promise<void> }` |

**配置**

<!-- 本组零配置键。 -->

**契约资产**

| 资产 | 路径 | 变化 | 说明 |
|---|---|---|---|
| 模块文档 | `.dev-team/architecture/models/Desktop/Views/Settings.md` | 定稿（**已落盘**，落点归 `### 无归属`） | 授权提示 / 接收人只读共识 |
| 模型声明 | `.dev-team/architecture/models/Desktop/Views/Settings.toml` | 新增元素声明（**已落盘**，落点归 `### 无归属`） | 元素 `Desktop.Views.Settings`（`kind = "module"`、`api = "none"`、`entry` / `path` 见模型）+ 出边 2 条（`→ Desktop.GeneratedBindings`、`→ Desktop.Components.Ui`）；入边 `Desktop.Shell → Desktop.Views.Settings` 落于 `Desktop/Shell.toml`（登记定稿轮 D-18 修订） |

<!-- 本组无协议资产（api = "none"：接口面留白 / 无可用契约——前端视图无对外协议面）。 -->

### 无归属

| 文件 | 原因 | 变化 |
|---|---|---|
| `.github/workflows/desktop-release.yml` | 不在任何模块覆盖范围内（发版流水线不在架构模型内，R-3） | build job 在 `tauri-action` 前加守卫步（`[ -n "$WPS365_CLIENT_ID" ]` / `[ -n "$WPS365_CLIENT_SECRET" ]`，任一空 `exit 1`，不 echo 值）；`tauri-action` 的 `env:` 增 `WPS365_CLIENT_ID: ${{ secrets.WPS365_CLIENT_ID }}` 与 `WPS365_CLIENT_SECRET: ${{ secrets.WPS365_CLIENT_SECRET }}`；无 `set -x`、无 dev 侧参数 |
| `packages/desktop/package.json` | 不在任何模块覆盖范围内（版本权威文件，AC-11） | `version`: `0.8.23` → `0.8.24` |
| `packages/desktop/src-tauri/Cargo.toml` | 模型归属 `Backend` 包根（不在本变更六组） | `[workspace] members` 增 `"crates/infra/notify-channel"`；`[workspace.dependencies]` 增 `notify-channel = { path = "crates/infra/notify-channel" }`、`reqwest = "0.12"`、`serde_urlencoded = "0.7"`；`[dependencies]` 增 `notify-channel = { workspace = true }`（带用途注释）；crate `version` 行不随动 |
| `packages/desktop/src-tauri/Cargo.lock` | 模型归属 `Backend` 包根 | `cargo` 解析更新：新增 member 与依赖边；**净新增包数 0**（reqwest 0.12.28 / serde_urlencoded 0.7.1 锁内既有） |
| `.dev-team/architecture/models/Backend/Infra/NotifyChannel.md` | 契约资产，不在任何元素 `path` 覆盖范围内 | 定稿（**已落盘**）：增「契约面」+ 轮询截止共识 / 场景 |
| `.dev-team/architecture/models/Desktop/Views/Settings.md` | 契约资产，不在任何元素 `path` 覆盖范围内 | 定稿（**已落盘**）：授权提示 / 接收人只读共识 |
| `.dev-team/architecture/models/Backend/Shell.md` | 契约资产，不在任何元素 `path` 覆盖范围内 | 随动（**已落盘**）：79 命令、三 sink 装配、渠道队列 64 |
| `.dev-team/architecture/models/Backend/Infra/Store.md` | 契约资产，不在任何元素 `path` 覆盖范围内 | 随动（**已落盘**）：全局 6 模型、渠道配置共识与场景 |
| `.dev-team/architecture/models/Desktop/Shell.md` | 契约资产，不在任何元素 `path` 覆盖范围内 | 随动（**已落盘**）：`/settings` 路由、系统工具组四项 |
| `.dev-team/architecture/models/Backend/Infra/NotifyChannel.toml` | 模型声明，不在任何元素 `path` 覆盖范围内 | 登记定稿（**已落盘**，登记定稿轮 D-18 修订）：`→ Backend.Core.Notification` `apis` / `types`；`→ Backend.Infra.Store` `types` |
| `.dev-team/architecture/models/Backend/Shell.toml` | 模型声明，不在任何元素 `path` 覆盖范围内 | 登记定稿（**已落盘**，登记定稿轮 D-18 修订）：`→ Backend.Infra.NotifyChannel` `apis` / `types`；`→ Backend.Infra.Store` `apis` 增 `NotificationChannelRecord` |
| `.dev-team/architecture/models/Desktop/Shell.toml` | 模型声明，不在任何元素 `path` 覆盖范围内 | 登记定稿（**已落盘**，登记定稿轮 D-18 修订）：补落 `Desktop.Shell → Desktop.Views.Settings` 边（无 `apis` / `types`） |
| `.dev-team/architecture/models/Desktop/Views/Settings.toml` | 模型声明，不在任何元素 `path` 覆盖范围内 | 新增元素声明（**已落盘**，proposal 相位落拓扑）：元素 `Desktop.Views.Settings`（`kind = "module"`、`api = "none"`、`entry` / `path` / `summary`）+ 出边 2 条（`→ Desktop.GeneratedBindings`、`→ Desktop.Components.Ui`）；入边 `Desktop.Shell → Desktop.Views.Settings` 落于 `Desktop/Shell.toml`（登记定稿轮 D-18 修订） |
| `packages/desktop/src/components/app-sidebar.test.tsx` | 模型归属 `Desktop`（包根，不在本变更六组） | 同批随动（测试面）：系统工具组四项断言（`nav-settings`、active 语义、既有项零位移） |
| `packages/desktop/src/lib/ipc-contract.test.ts` | 模型归属 `Desktop`（包根，不在本变更六组） | 同批随动（测试面）：`channelCommands` 增 `notificationChannelAuthorize` |
| `packages/desktop/src/main.test.tsx` | 模型归属 `Desktop`（包根，不在本变更六组；`Desktop.Shell` 覆盖为单文件清单不含此路径） | 新测试文件（测试面，test-design 模块级落点，**不在盘**）：`/settings` 路由与设置页挂载（用例内容归 test-design，D-20） |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/db_tool_test.rs` | 模型归属 `Backend.Infra.AgentRuntime`（不在本变更六组；`archi_resolve` `via = path`、`excluded = **/*_test.rs`） | 同批随动（测试面）：Store 新增全局模型 `notification_channel`（`native_model(id = 21)`）后 `db_tables` 清单计数锚随动——`db_tables无参返回十七行清单且不展开字段`（函数名「十七」→「十八」+ `list.len()` 17 → 18）、`db_tables_scope三态收窄且下钻按维度派库`（`scope user` 4 → 5 行、无 scope 全列 17 → 18）、`同一上下文两工具连续调用互不污染` 清单 17 → 18、`db_tables清单含session_preamble行…` 末 user 侧 4 → 5 行（D-23 回溯补登） |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs` | 模型归属 `Backend.Infra.AgentRuntime`（不在本变更六组；`archi_resolve` `via = path`、`excluded = **/*_test.rs`） | 同批随动（测试面）：`db分派两工具到执行体且结果非错误` 的 `db_tables` 行——`rows.len() == 17` → 18、tag「表清单为 17 行数组（user 4 + workspace 13）」→「user 5 + workspace 13」（D-23 回溯补登） |
| `packages/desktop/src/lib/ipc.test.ts` | 模型归属 `Desktop`（包根，不在本变更六组；`archi_resolve` `via = path`、`excluded = **/*.test.ts`） | 同批随动（测试面）：生成绑定新增合法业务字段 `enabled`（`NotificationChannelRecord.enabled`）⇒「生成绑定文本面零 enabled（类型与 schema 两面同源）」断言须收窄到 `archiApiCheck` DTO（不再对 `bindings.ts` / `bindings.zod.ts` 全文断言零 `enabled`）；`parsesApiCheck` 三键 DTO 与旧报文拒收断言不变（D-23 回溯补登） |

### 禁止修改文件

> 由 `### 禁止修改模块` 经 `archi_detail` 覆盖读数翻译而来；**不进变更清单**。越界需求进 `待决问题`。

| 模块 FQN | 覆盖读数 → 文件 |
|---|---|
| `Backend.Core.Orchestration.Control` | `./packages/desktop/src-tauri/crates/core/orchestration/src/control/`（5 文件：`mod.rs` / `mod.i.rs` / `notify.rs` / `control_test.rs` / `notify_test.rs`） |
| `Backend.Core.Config` | `./packages/desktop/src-tauri/crates/core/config/`（5 文件：`Cargo.toml` / `config.schema.json` / `src/lib.rs` / `src/lib.i.rs` / `src/lib_test.rs`） |
| `Desktop.Components.Ui` | `./packages/desktop/src/components/ui/`（44 文件：`index.ts`、`button.tsx`、`input.tsx`、`checkbox.tsx`、`field.tsx`、`sidebar.tsx`、`sonner.tsx`、`hooks/use-highlighted-code.ts`、`lib/highlighter.tsx`、`message-scroller.tsx`、`message-scroller.test.tsx` 等原语层全量） |
| `Desktop.GeneratedBindings` | `./packages/desktop/src/types/generated/`（3 文件：`bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts`）——生成物，由 `pnpm run bindings:export` 刷新（**生成动作，非手改**；AC-7 在实现相位验证，不进变更清单） |

---

## 数据模型（Data Model）

**`NotificationChannelRecord`（user 维度 · 全局库 · 表名 `notification_channel`）**

| 字段 | 类型 | 线名 | 说明 |
|---|---|---|---|
| `id` | `String`（主键） | `id` | 稳定标识：恒 `wpsCollaboration`（单行单键） |
| `kind` | `String` | `kind` | 渠道类别：恒 `wpsCollaboration` |
| `enabled` | `bool` | `enabled` | 启用开关（`false` ⇒ worker 静默丢弃） |
| `receiver_type` | `String` | `receiverType` | 接收人类型：恒 `user`（open_id） |
| `receiver_id` | `String` | `receiverId` | 接收人 open_id；空串 = 未配置 |
| `receiver_name` | `Option<String>` | `receiverName` | 接收人姓名（授权回显；可空） |
| `updated_at` | `i64` | `updatedAt` | 最近更新时间（UTC unix 毫秒） |

- **持久化**：`native_model(id = 21, version = 1)`（现役最大 id 20 → 21，不补空洞）；`native_db` 注册进 `global_models()`（`MODEL_ENTRIES` 同批登记一行，`User` 维度）；`///` doc 经 `describe` 全链派生表 / 字段说明（db 查看器零模型特定代码）。
- **关系**：无外键 / 无跨库关联（`receiver_id` 是外部系统标识，不校验存在性）；无凭证字段；access token 不落库。
- **读写**：`Store::get_notification_channel`（主键直查）/ `Store::save_notification_channel`（主键 upsert）；未配置读面 `None`，命令层以 `default_wps()` 补默认。
- **设备码授权临时数据**：`device_code` / 用户 token 只在内存（`DeviceCode` / 局部变量），用完即弃，不落库、不进日志。

---

## 路由 / API 设计（Route / API Design）

### 前端路由

| method | path | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|---|
| GET（HashRouter） | `/settings` | 系统设置页（壳态可达；欢迎态不可达——`App` 只在壳态挂 Router）；不携带 workspace root | — | `SettingsView` | — |

### IPC 命令（`all_commands!` 尾部按序追加，既有 75 条零位移）

| 命令 | 形态 | 输入 | 输出 | 失败面 |
|---|---|---|---|---|
| `notification_channel_get` | 同步读 | `stores: State<WorkspaceStores>` | `NotificationChannelView { channel, credentialsBuiltin }`（未配置 `channel = default_wps()`） | `Err(String)`（store 错误 `.to_string()`） |
| `notification_channel_save` | 同步写 | `enabled: bool, receiverId: string, receiverName: string \| null` | `NotificationChannelRecord` | `Err(String)`：启用且接收人空白 / store 错误 |
| `notification_channel_test` | `async` 网络 IO | `stores: State<WorkspaceStores>`（无凭证入参） | `void` | `Err(String)`：接收人空白 / 凭证未内置 / `ChannelError::Display` 指引串 |
| `notification_channel_authorize` | `async` 网络 IO | `onEvent: Channel<DeviceAuthEvent>`（无凭证入参） | `ChannelReceiver { receiverId, receiverName }` | `Err(String)`：凭证未内置 / 授权失败指引串 / 通道关闭 |

### 外部 HTTP（WPS 365 OpenAPI，`https://openapi.wps.cn`，生产常量）

| method | path | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|---|
| POST | `/oauth2/device/authorize` | 发起设备码授权 | form：`client_id` + `scope=kso.user_base.read` | JSON：`device_code` / `user_code` / `verification_uri` / `verification_uri_complete` / `interval`（缺省 5）/ `expires_in`（约 600） | 应用凭证（`client_id`；`client_secret` 见 D-8 待实测项） |
| POST | `/oauth2/token` | 设备码轮询换用户 token | form：`grant_type=urn:ietf:params:oauth:grant-type:device_code` + `device_code` + `client_id` + `client_secret` | `access_token` 或 `error`（`authorization_pending` / `slow_down` / `access_denied` / `expired_token`） | 同上 |
| GET | `/v7/users/current` | 取当前授权用户 open_id 与姓名 | `Authorization: Bearer <user token>` | JSON：`data.id` / `data.user_name` | 用户 token（用完即弃） |
| POST | `/oauth2/token` | 应用 token（`client_credentials`） | form：`grant_type=client_credentials` + `client_id` + `client_secret` | `access_token` / `expires_in`（约 7200） | 应用凭证 |
| POST | `/v7/messages/create` | 发文本消息（测试发送与 worker 共用） | `Authorization: Bearer <app token>`；JSON：`type: "text"`、`receiver: { type: "user", receiver_id: <open_id> }`、`content: { text: { type: "plain", content: <≤1024 字符> } }`（照抄 `explore.md` §1 真机实测成功体） | JSON：`code: 0`（成功）；非 0 带 `message`（`ErrPrivileges` / `no valid receiver` 等） | 应用 token（进程内缓存） |

> 设备码流的 scope 参数名 / 轮询是否带 `client_secret` / `interval` 缺省 / error 词表属 **R-1 未实测项**（D-8、Q-1）。

---

## 依赖（Dependencies）

**运行时依赖（Rust）**

| 依赖 | 落点 | 用途 |
|---|---|---|
| `notify-channel`（新 workspace 成员） | `src-tauri/Cargo.toml` `[dependencies]` | 壳装配渠道 sink / worker 与渠道命令面调用 |
| `reqwest = "0.12"`（workspace 直接依赖，锁内 0.12.28，零新增包） | `notify-channel` | 唯一真实 HTTP 传输（`ReqwestTransport`） |
| `serde_urlencoded = "0.7"`（workspace 直接依赖，锁内 0.7.1，零新增包） | `notify-channel` | 表单编码（OAuth2 表单；避免手拼百分号编码） |
| `serde_json`（既有） | `notify-channel` | JSON 拼装与解析 |
| `tokio`（既有；`notify-channel` 自加 `time` 特性） | `notify-channel` | `mpsc` 有界队列、退避 `sleep`、设备码轮询间隔 |
| `notification` / `store`（既有 workspace 依赖） | `notify-channel` | 投递缝 + 词表；读全局库渠道配置 |

**前端依赖**：零新增 npm 依赖——`@tauri-apps/plugin-opener`（既有 2.7.2）用于授权验证链接；`lucide-react`（既有）`SlidersHorizontal` 图标。

**构建 / 测试依赖**

| 依赖 | 落点 | 用途 |
|---|---|---|
| `tokio`（`rt` / `macros` / `test-util`，dev-deps） | `notify-channel` | 虚拟时间（`pause` / `advance`）驱动退避与轮询测试 |
| `tempfile`（既有 dev-dep） | `notify-channel` | 测试用全局库临时目录 |
| `pnpm run bindings:export`（既有脚本） | 实现阶段 | 重生成 `bindings.ts` / `bindings.zod.ts`（生成物，不手改） |
| GitHub Actions secrets `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` | 仓库设置 | 发版构建期注入凭证（仅 CI，本地不设） |

---

## 人工验证步骤

> 真网路径无自动化覆盖（R-12）；以下为人工步骤，不进 `cargo test` / `vp test`。

1. **secrets 配置**：GitHub 仓库 Settings → Secrets 增 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`（值取开放平台企业自建应用）。
2. **本地构建注入**：PowerShell 设 `$env:WPS365_CLIENT_ID` / `$env:WPS365_CLIENT_SECRET`（不落盘、不进 shell 历史）→ `pnpm run build`（或 dev 构建）→ 启动 → `/settings` 状态行显示「已内置」。
3. **设备码全链路（R-1 实测）**：点「授权获取」→ 页面展示验证链接与用户码并自动打开系统浏览器 → 用本人账号确认 → 页面回填 open_id 与姓名 → 保存 → 启用 → 「测试发送」→ WPS 协作收到测试文本消息。
4. **失败指引核对**：未授权时点测试发送（应 inline 提示先授权）；未审批 scope / 不在可用范围时观察 inline 指引串（`invalid_scope` / `no valid receiver` 文案）。
5. **R-1 参数核对**：核对设备码端点实际接受的 scope 参数名、轮询是否必须 `client_secret`、`interval` 缺省、错误词表；与推演不符时改 `protocol.rs` / `api.rs` + 假脚本（不动拓扑与配置模型）。
6. **端到端**：跑一次 change 流程至完成 / 失败（需应用发布审批通过 + 可用范围含本人），确认收到终态文本消息；`Warning` 停等通知不外发。
7. **发版验证**：一次发版（或 `workflow_dispatch` force）确认双腿 build 成功、产物设置页显示「已内置」；缺 secret 时守卫步失败、不发版。

---

## 待决问题（Open Questions）

| 号 | 事项 | 处置建议 |
|---|---|---|
| Q-1 | **R-1 设备码流细节未实测**：`POST /oauth2/device/authorize` 的 scope 参数名、轮询 token 是否必须带 `client_secret`、`interval` 缺省、失败 error 词表（`authorization_pending` / `slow_down` / `access_denied` / `expired_token`）与 `kso.user_base.read` 权限审批均未真机验证。设计按 RFC 8628 推演定稿（D-8）。 | 实现后按 §人工验证步骤 3 / 5 跑一次全链路；不符时改动限于 `protocol.rs` / `api.rs` 与假脚本，不影响拓扑与配置模型。 |
| Q-2 | **已关闭（登记定稿轮）**：`Desktop.Shell → Desktop.Views.Settings` 边已由本相位落盘（`Desktop/Shell.toml`，desc「路由表挂载系统设置视图」，无 `apis` / `types`）；`archi_check` 实测该 `undeclaredDependency`（`routes.tsx:11`）消失（29 → 28）。原「实现相位补落」处置作废（实现相位受模型写锁保护，见 D-18 修订）。 | 无待决。 |
| Q-3 | **已关闭（登记定稿轮）**：四边 `relation.apis` / `relation.types` 已按代码事实落盘（见 D-18 修订）；`NotificationLevel` 按扫描事实归 `types`（`matches!` 模式位非值引用）。 | 无待决。 |
| Q-4 | **`Desktop.GeneratedBindings` 属禁止修改模块（生成物）**：`bindings.ts` / `bindings.zod.ts` 会因 `bindings:export` 改变，但不进变更清单。 | 实现相位运行 `pnpm run bindings:export` 并审 diff（AC-7）；MUST NOT 手改产物。 |
| Q-5 | **模型缺口文件**：`.github/workflows/desktop-release.yml`、`packages/desktop/package.json` 无归属元素；`src-tauri/Cargo.toml` / `Cargo.lock` 归属 `Backend` 包根。 | 不新建元素（R-3）；已列 `### 无归属` 逐条写原因。 |
| Q-6 | **既有模块文档的陈旧措辞**：`Backend/Shell.md` 与 `Backend/Infra/Store.md` 的「契约面」段仍描述已退役的 `*.schema.json` 口径（前序变更存量），本相位只随动本变更相关事实（命令数、模型数、sink 装配、渠道共识），未重写整段。 | 留待专门的文档回收变更统一订正，避免本变更夹带无关改写。 |
| Q-7 | **`Desktop.Shell` 测试文件归属**：`app-sidebar.test.tsx` / `ipc-contract.test.ts` / `main.test.tsx` 模型归属 `Desktop` 包根（非 `Desktop.Shell`；其覆盖为单文件清单，不含测试文件）。 | 已归 `### 无归属` 并写原因；`test-design` 据此登记输入清单。 |
| Q-8 | **`test-design.md` 的 `db_models()` 表述陈旧**：`test-design.md` 两处把 `db_models()` 记为「既有行为不变（回归口径）/ 既有断言原样复跑（本变更不涉其行为）」，但 Store 新增全局模型（`id = 21`）后 `commands/db/mod_test.rs` 的全局清单断言必改（user 四 → 五行）。 | 由 test-design 相位随动该两处表述为「修改（全局清单 4 → 5 行随动）」；本相位不越权改 `test-design.md`，已在 `Backend.Shell` 修改文件表登记该文件（D-22）。 |
| Q-9 | **下游测试侧遗留（D-23 回溯记录，本相位不越权改）**：① `test-design.md` 627 行 `dimension_of("workspace")` 期望写 `Some(DbDimension::Workspace)`，与注册表事实不符（`envelope.rs` 的 `workspace` 行 `dimension = DbDimension::User` ⇒ `dimension_of("workspace") = Some(DbDimension::User)`）；② `test-design.md` 漏 `envelope_test.rs` 通知表登记行随动（`notification_channel` 入全局模型行集）；③ test-gen 的 `crates/infra/notify-channel/src/static_guard_test.rs` 两处：`[package]` 解析命中注释、`ReqwestTransport::new` 扫描与 `mod_test.rs` 冲突。覆盖率缺失系 suite 非零退出连带。 | 由 test-design / test-gen 相位各自订正（本相位只登记，不改 `test-design.md` 与新测试文件）；三份既有测试的随动已入本稿 `### 无归属` 与 `tasks.md` 阶段 10 / 11（D-23）。 |
