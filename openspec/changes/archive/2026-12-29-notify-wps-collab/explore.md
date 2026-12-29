# 桌面通知接入 WPS 协作：WPS 365 应用机器人渠道（notify-wps-collab）

workflow_type: requirement

> **来源**：`https://github.com/wps365-open/cli`（v0.3.6）+ 官方 OpenAPI spec（`api.yaml` / `curated.yaml`）+ 官方 skills 包（`wps365-skills-0.3.6.zip`）+《WPS 365 CLI 使用指南.md》+ 官方机器人/卡片文档 + 2026-12-25~28 真机实测。`openspec/changes/notify-wps-collab/proposal.md` **由本探索启动变更后 proposal 相位产出**，当前不在仓库里属预期；方案要素全部由本笔记承载。
> **状态**：方案已定（应用身份 + 文本消息 + 系统设置页），**已真机验证发送成功**（2026-12-28）；实现尚未开工。
> **原文需求链接** `https://365.kdocs.cn/wiki/l/0lcqi8RexYzQKD`（企微微知识库）当前 `kdocs-cli` 无法读取，正文未纳入。

## 一句话

在既有通知扇出点（`trait Sink`）之后加一个**外部 IM sink（WPS 协作）**：用**企业自建应用身份**（应用机器人，client_credentials）把「变更完成 / 失败」两条通知以**文本消息**发给**当前用户本人**；配置落全局库（user 维度），新增「系统设置」页；不改通知词表、事件投影、收件箱与前端门面。

## 0. 已裁决决策表

| # | 决策 | 选择 | 依据 |
|---|---|---|---|
| D1 | 发送/接收路线 | **① 应用身份（app）发给当前用户**；不选「delegated 用户发给自己」 | 无需维护用户 token / 重授权 UI；权限面仅应用密钥；长期稳定；可扩群/部门；官方 skill 亦把 app + `batch_create` 定位为通知推送 |
| D2 | 机器人类型 | **应用机器人**（非 webhook / 值班机器人） | 只有应用机器人支持**单聊**；webhook/值班仅单群聊；应用机器人能力表含「响应用户 @ 机器人」（二期可接回复） |
| D3 | 发送接口 | **`POST /v7/messages/create`**（同步、单接收者）；`batch_create` 留作后续批量广播 | `batch_create` 异步、有延迟、不可更新；单用户/即时性场景文档明确推荐 `create` |
| D4 | 消息形态 | **`type: "text"`**（`plain`）；卡片 `type: "card"` 列二期 | 首期仅两条短通知，卡片组件/状态/回调用不上；`messages/{id}/update` 在 spec 中仅 app 安全，delegated 不可用，卡片体验需额外通道 |
| D5 | 转发范围 | 仅 `kind = Event` 且 **level = `Success`（完成）/ `Error`（失败）**；`Warning`（等待回答/确认）、`Info`（已停止）、`Feedback` 忽略 | 用户只要终态 |
| D6 | 接收人 | 当前用户本人（open_id），固定 `receiver_type = user` | 用户指定「仅给我发消息」 |
| D7 | open_id 取法 | **路线 D：delegated 用户授权（设备码流）**——`POST /oauth2/device/authorize`（client_id + scope）→ 用户浏览器确认 → 轮询 `POST /oauth2/token`（device_code grant）→ `GET /v7/users/current` → `data.id`（open_id）+ `user_name`；token 用完即弃不落库。**已裁决 D（2026-12-28）**，详见 §7 | 语义精确＝「当前授权的人」；C（app 成员 owner）是「应用成员」不等于本人，应用共享/转交时会取错人 |
| D8 | 配置存储 | **user 维度全局库**新模型 `NotificationChannelRecord`；**不碰** `KNOWN_KEYS` / `config.schema.json` | 配置跨工作区、用户级；`desktop-workspace-config` 零 diff |
| D9 | 设置入口 | 新增路由 **`/settings`** + 侧栏「系统工具」组「系统设置」项（`nav-settings`） | 用户要求；user 维度不归 workspace「页面」组 |
| D10 | 签名 | KSO-1 签名 **首期不做**（仅后台开启「接口签名」才必需；实测未开时无需签名头可直接调） | 实测 |
| D11 | 失败处理 | 降级留痕（旁路不变量）：队列满丢弃、5xx 有限重试（3 次指数退避）、4xx 永久失败仅留痕、401 重取 token 重试一次 | `notification` crate 三不变量 |
| D12 | 应用凭证来源 | **构建期注入内置**（`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 经 CI secret → 构建 env → `option_env!` 编入二进制）；**源码零明文、设置页不填凭证、全局库不存凭证** | 应用唯一凭证、全用户共用（用户明确要求：编入构建产物但不写入源码）；详见 §10 |
| D13 | 本地 / 测试不发真实通知 | **本地构建不经过 WPS**；测试用**假 HTTP**（`HttpTransport` trait 抽象 + 测试内脚本化 fake，不起本地服务、不引 wiremock、不需要真凭证） | 用户明确（2026-12-28）；详见 §11 |
| D14 | **单元测试零真实 WPS 调用（硬约束）** | 单元 / 集成测试 MUST NOT 向 WPS 任何端点（`openapi.wps.cn` 等）发真实请求；全部经 `FakeTransport`；不以 env / feature 开关放行真调；真机验证属**人工步骤**、不入自动化测试 | 用户补充（2026-12-28）；详见 §11.1「硬约束」 |

## 1. 实测事实（2026-12-25~28，应用 `AK20261225FSTBQX` / 企业 `41000207` / 用户 open_id `W7jZQbm`）

**成功链路**（2026-12-28，审批通过 + 可用范围含本人后）：

1. `POST https://openapi.wps.cn/oauth2/token`，`grant_type=client_credentials&client_id=...&client_secret=...` → `access_token`（JWT，含 `cli` / `cid`，`expires_in` 约 7200s）；
2. `POST https://openapi.wps.cn/v7/messages/create`，`Authorization: Bearer <token>`，`Content-Type: application/json`，body：
   `{"type":"text","receiver":{"type":"user","receiver_id":"W7jZQbm"},"content":{"text":{"type":"plain","content":"...≤1024..."}}}`；
3. 成功返回：`{"code":0,"data":{"chat_id":"120406235","message_id":"6eIAilT2tJf3SDf2f5tG","type":"text","ctime":1798438023857,...}}`；
4. 发送后 `GET /v7/chats/get_p2p_chat?user_id=W7jZQbm` 返回 `{"id":"120406235","name":"张博涵","type":"p2p"}`（应用机器人与用户的单聊会话首次发送后建立）。

**踩过的坑（记录于本笔记 §1）**：

| 现象 | 原因 | 处理 |
|---|---|---|
| `403 invalid_scope` / `400000003` | scope `kso.chat_message.readwrite` 未申请/未审批 | 开放平台申请 → 建版本 → 申请发布 → 管理员审批（或免审规则） |
| `no valid receiver`（app token 有效时） | 应用**可用范围为空**（或接收人不在范围） | 开发者后台「应用发布 → 版本管理 → 可用范围」加本人并随版本发布审批 |
| `deMixValue err 1824070141: ... mismatch between encode and decode` | 用了公司账号数字，不是 open_id | 必须用 open_id（`W7jZQbm`） |
| `bogus_xxx` → `alphabet used for hash was different` | 非法 open_id | 同上 |
| `12345` 这种数字 | 非 open_id | 同上 |

**其他接口事实**：

- `GET /v7/users/current`、`/v7/users/current_id` **仅 delegated**（app token 调返回 `403000004 ... does not support app authorization`）；
- `GET /v7/developer/applications/current` 可用 app token 返回应用信息（`company_id` / `name` / `logo` / `description`）；
- `GET /v7/developer/applications/current/members` 可用 app token 返回成员（`user_id` / `name` / `role`）；
- `GET /v7/users/by_emails` 支持 app（需 `kso.contact.read` / `kso.contact.readwrite`，请求 `{emails, status:["active"]}`）；
- `POST /v7/messages/batch_create` 仅 app、异步、不可更新、`receivers[].receiver_ids` ≤100；
- 接收者类型：`create` 支持 `user` / `chat` / `enterprise_partner_user`；`batch_create` 支持 `user` / `chat` / `dept` / `company` / `enterprise_partner*`；给群发消息时机器人须在群内；
- 应用机器人消息正文上限 5000 字符（`text` 结构本体 1024，按 1024 截断）；
- 官方能力对比（值班 / webhook / 应用机器人）：单聊仅应用机器人 ✅；响应用户 @机器人消息 = webhook ✅ + 应用机器人 ✅（值班 ❌）；
- 失败语义：`400000003` / `invalid_scope`（scope 未开通）；`403000001` / `ErrPrivileges`（企业套餐权益不足，非 scope）；`InvalidMessage`（消息体格式错）；`InvalidArgument:no valid receiver`（接收人不在可用范围）；`no valid receiver`。

## 2. 设计要点（启动变更后由 proposal 相位把本节展开为 `openspec/changes/notify-wps-collab/` 正式提案）

### 2.1 渠道落点与 Sink

- 新 infra crate `crates/infra/notify-channel`（名称可调），依赖 `notification` + `reqwest` + `serde_json`；**不依赖 Tauri**。
- 实现 `notification::Sink`，三不变量：`deliver` 同步/无返回/无 `Result`（`try_send` 容量 64 队列，满则丢弃 + `eprintln!` 一行）；单 worker FIFO；失败不外抛、不重发通知；**只转 `Success` / `Error` 的 `Event`**。
- worker：读全局库渠道配置 → 未启用/凭证不全静默丢弃 → 组消息 → 调 `messages/create`；5xx 重试 3 次指数退避、4xx 永久失败仅留痕、401 重取 token 重试一次。
- 装配：`NotificationBus::new` 在 store sink 与 in-app sink 之后追加渠道 sink（顺序：落库 → in-app → 外部渠道）；worker 在 `main.rs setup_hook` 起。

### 2.2 配置模型与命令面

- `NotificationChannelRecord`（全局库 `global_models()` + `MODEL_ENTRIES` + `Store` 读写）：
  `id` / `kind`（`wpsCollaboration`）/ `enabled` / `receiver_type`（`user`）/ `receiver_id`（open_id）/ `receiver_name`（授权回显，可空；D 路线 `users/current` 的 `user_name`）/ `updated_at`；**无凭证字段**（D12 内置，见 §10）；access token 不落库，进程内缓存。
- `commands/notifications/` 命令面：`notification_channel_get` / `notification_channel_save` / `notification_channel_test` + **授权获取 open_id 的 device-flow 命令**（D 路线，形态见 §8.2）；`all_commands!` + `bindings:export`。

### 2.3 前端「系统设置」页

- `/settings` 路由 + `src/views/settings/` + 侧栏「系统工具」组 `nav-settings`；页内「通知渠道 · WPS 协作」区：**内置凭证状态行**（已内置 / 未内置，非输入框——D12）/ 接收人（**「授权获取」→ 设备码流展示链接 + 开浏览器 → 回填 open_id + user_name**）/ 启用开关 / 保存 / 测试发送；失败 inline 呈现不用 toast。

### 2.4 规格与架构面

- `desktop-notification-hub` MODIFIED「通知词表与扇出点」+ ADDED「外部 IM 渠道（WPS 协作）」；
- `desktop-page-routing` ADDED `/settings`；`desktop-app-shell` 加命令；`desktop-data-dimensions` 加 user 维度模型；
- 架构模型新增 `Backend.Infra.NotifyChannel` + 依赖边；`desktop-workspace-config` / `desktop-change-orchestration` 零 delta；
- 版本纪律：`packages/desktop/package.json` patch +1。

## 3. 明确不做

- `wps365-cli` 子进程依赖；delegated 用户授权**作为发送身份**（D1 已否：发送恒走 app 身份；delegated 仅按 D7 用于一次性取 open_id）；卡片消息与富媒体；`config init` 一键注册应用；送达回执/阅读统计；群/部门/多接收者；deep link 注册；`Warning` / `Info` 外发；接收用户回复（二期，需先查证机器人回调/事件订阅文档）。

## 4. 待确认

1. ~~接收人取法最终定 A / B / C~~ → **已裁决：路线 D（delegated 用户授权设备码流，见 §7）**；
2. 公司是否已有可复用的应用凭证 / 免审规则，是否需在设置页提示「企业管理员前置准备」 → 见 §8.1（建议与依据）。

## 5. 对照文档（摘要）

- 官方机器人概述：`https://365.kdocs.cn/3rd/open/documents/app-integration-dev/guide/robot/summary`（已读，三类机器人能力对比）
- 应用机器人：`guide/robot/app`（已读；创建、可见范围、接口发送、推送审核）
- webhook 机器人：`guide/robot/webhook`（已读；仅群内、20 条/分钟、5000 字符、回调仅 @机器人 消息）
- 发送消息接口：`https://open.wps.cn/documents/app-integration-dev/wps365/server/im/message/single-create-msg.html`（`messages/create`，已读）
- 批量发送接口：`.../batch_create_message`（已读）
- KSO-1 签名：`.../api-description/signature-description`（已读，仅后台开启签名时必需）
- 卡片整体结构：`guide/card/card-structure`（已读，二期参考；`card/show-widget/text`、`div` 是卡片内部组件，不是消息级 `text`）

## 6. 启动前评估（2026-12-28，代码库实查）

**结论：可启动。** 探索已定名落盘（`explore` 记录 id=110，`workflowType=requirement`，`promotedTo=null`），闸口条件全部满足，方案成熟度足以进入 proposal 相位。

### 6.1 闸口实查（`promote_explore` 前置条件逐项）

| 前置 | 实际值 | 结果 |
|---|---|---|
| 探索已定名（非占位前缀） | `notify-wps-collab`（kebab） | ✅ |
| 同名 active change 冲突 | `change` 表 24 行中 0 条含 `notify` | ✅ |
| 主仓 `openspec/changes/notify-wps-collab/` | 不存在（主仓 changes 下只有 `archive/`） | ✅ |
| branch `change/notify-wps-collab` | 不存在 | ✅ |
| active 建档数上限 5 | 1（`test-tab-mutation-score-invisible`） | ✅ |
| worktree 磁盘实占门槛 7 | `_worktrees/wps-claude-plugin/` 下 1 个目录 | ✅ |
| 子目录跟踪判据 | root 即 git 根（rel=""） | ✅ |
| workflow_type 合法 | `requirement` | ✅ |

### 6.2 启动前建议敲定的 2 个口子（非阻塞）

1. **§4 待确认 1**：接收人取法 A/B/C（笔记推荐 C：`GET /v7/developer/applications/current/members` 用 app token 取 owner `user_id`，零额外 scope）；**新增候选 D：delegated 用户授权**（`GET /v7/users/current` → `data.id`，语义精确但要多开 scope + 设备码流，详见 §7）。
2. **§4 待确认 2**：企业凭证/免审规则是否在设置页做「管理员前置准备」提示。

**关于 proposal.md**：它由启动变更（promote）后的 proposal 相位产出，当前不在仓库里属预期；方案要素（决策表 D1–D11 / 实测 / 设计要点 / 明确不做）全由本笔记承载，proposal 相位以本笔记为输入撰写正式提案。

### 6.3 提案 delta 清单的补漏（笔记 §2.4 已有基础上）

- `desktop-notification-hub`：除 MODIFIED「词表与扇出点」外，**「第二渠道未预铺」Scenario 必改**——现文写死「首批恰两个 sink」「无 `infra/notification` crate」「sink 装配点恰两处」，本次正是「第二渠道到场」的裁决（新 crate `infra/notify-channel`、装配点三处）。
- `desktop-page-routing`：现文「系统工具组 SHALL 为 [Agent 调试][Agent 管理][数据库] 三项」→ 需 **MODIFIED 为四项**（+ `nav-settings` 系统设置），路由表补 `/settings`。
- `desktop-data-dimensions`：ADDED 模型增量（`NotificationChannelRecord` 归 user 维度全局库，先例「模型增量：通知收件箱的维度归属」）。
- `desktop-crate-layout` / archi 模型：新 infra crate 依赖方向 `notify-channel → notification`（infra → core 合法先例）、无 Tauri；archi 元素 `Backend.Infra.NotifyChannel` + 依赖边（现仍是 `models/<FQN>.md` + `graph/model/03-backend-infra.toml` 旧布局，登记处看现状）。
- store：`global_models()` + `MODEL_ENTRIES`（envelope.rs）+ describe 字段说明三处同改，一致性测试双向约束。
- `desktop-app-shell`：三命令 + `all_commands!` 登记 + `bindings:export`（`src/types/generated/bindings.ts` 现已有 `notification*` 五命令先例）。
- 版本纪律：`packages/desktop/package.json` 现 0.8.22 → 0.8.23。

### 6.4 design 阶段要敲定的实现取舍（记录备忘）

- `NotificationBus::new(store)` 现为单参且被多处测试调用（`notifications/mod_test.rs`、`change_flow/mod_test.rs`）；渠道 sink 如何装配（new 内建 vs 壳层传入 sinks）要保住测试缝。
- worker 生命周期：`tokio` workspace 依赖只开了 `sync` 特性；reqwest 在 `Cargo.lock` 已有 0.12.28（rig 传递依赖），需提为 workspace 直接依赖；worker 可挂 `tauri::async_runtime::spawn`，退出路径有 `shutdown.rs` 先例（有界等待）。
- 凭证：应用凭证**构建期内置**（D12，§10）——设置页不填、全局库不存、源码无明文；token 不落库进程内缓存。
- 装配顺序：落库 → in-app → 渠道（`commands/notifications/mod.rs` 里 `sinks` vec 现两项）。

## 7. 用户授权（delegated）获取 user_id —— 路线 D（2026-12-28 调研；**已裁决采用 D**）

**结论：能。** delegated OAuth2 用户授权直接能拿到当前用户的 open_id，作为接收人取法的候选 D。**用户裁决（2026-12-28）：接收人使用方案 D。**

### 7.1 接口事实（api.yaml 实查）

| 接口 | 身份 | scope | 返回 |
|---|---|---|---|
| `GET /v7/users/current` | delegated（**无 app**） | `kso.user_base.read` | `data.id`（= open_id）+ `user_name` / `company_id` / `avatar` / `ex_user_id`（CLI `user me` 即此接口） |
| `GET /v7/users/current_id` | delegated（**无 app**） | `kso.user_current_id.read` | `data.user_id` + `company_id`（面更小，无姓名可回显） |

两接口 security 只列 `delegated`，与既有实测「app token 调 `/v7/users/current` → `403000004 does not support app authorization`」一致（§1）。

### 7.2 桌面端怎样发起用户授权（不起 CLI 子进程）

```
设备码流（推荐；CLI 自身也是「登录一律 --device」）
app                                    WPS 开放平台                          用户
 │ POST /oauth2/device/authorize（表单：client_id + scope）
 │◀─ device_code / user_code / verification_uri(_complete) / interval / expires_in
 │ 设置页展示 verification_uri_complete（+ tauri-plugin-opener 开浏览器） ──▶ 浏览器里确认授权
 │ 轮询 POST /oauth2/token  grant_type=urn:ietf:params:oauth:grant-type:device_code
 │◀─ access_token（可能含 refresh_token —— 不落库）
 │ GET /v7/users/current（Bearer user token）──▶ data.id = open_id
 │ 写入 receiver_id（回显 user_name 供确认）→ 丢弃 token
```

- `POST https://openapi.wps.cn/oauth2/device/authorize` 已探测在线（表单编码；假 client 返回 `401 {"error":"invalid_client",...}` 标准 OAuth 错误体）；token 端点与 client_credentials 同一 `https://openapi.wps.cn/oauth2/token`。
- 设备码 authorize 的 scope 参数名 / 轮询是否需带 `client_secret` / 各字段名等细节**尚未实测**（端点与 grant_type 从 CLI 二进制与 RFC 8628 推得）——design 前建议**人工**实测一次全链路（非单元测试，D14）。
- **授权码流（不推荐）**：`https://openapi.wps.cn/oauth2/auth` + redirect_uri；redirect_uri 必须 http loopback（`http://localhost:<port>/callback`，CLI 默认 18365），且必须**先在开发者后台「安全设置 → 用户授权回调配置」登记**（未登记无法完成授权），桌面端还得自起本地 HTTP 监听端口 —— 成本高于设备码。

### 7.3 前置成本

- `kso.user_base.read`（或 `kso.user_current_id.read`）需在开发者后台「权限管理 → 能力权限」申请开通 → 建版本 → 申请发布 → 管理员审批（与 `kso.chat_message.readwrite` 同一套）；注意同一 scope 可能同时有 app / user 两种权限类型，**要的是 user（用户授权）类型**。
- 是否受企业套餐权益层（`403000001` / `ErrPrivileges`）约束未知。
- 应用当前只开通了 `kso.chat_message.readwrite`，所以走 D 要再跑一轮 scope 审批。

### 7.4 与 A / B / C 的对比

- 定位：D 只当「**一次性取 open_id 的信封**」——授权完调 `users/current` 取 id，token（含 refresh_token）用完即弃，不落库、不维护、无重授权 UI；**发送仍走 app 身份（D1 不变）**。若长期存 refresh_token 定时刷新才违背 D1。
- 语义差异（D vs C）：
  - C（app token + `GET /v7/developer/applications/current/members`）返回的是**应用开发者成员**（`user_id` / `name` / `role ∈ owner|manager|developer|operator`，schema 实证）——「应用成员」不是「正在用这台机器的人」。应用若被共享 / 转交 / 多人协作，取 `role = owner` 不等于用户本人。
  - D 的 `users/current` 语义精确 = **当前登录并授权的那个人**，还带 `user_name` 可回显确认。
  - 现状（应用只有 owner 本人一名成员，实测 `[{"user_id":"W7jZQbm","name":"张博涵","role":"owner"}]`）C 与 D 结果等价；C 零额外 scope、零额外流程。
- 附注：`/v7/messages/create` 的 security 是 `app: kso.chat_message.readwrite | delegated: kso.chat_message.readwrite` —— delegated token 其实也能直接发消息（CLI im skill 也主推 delegated 发消息）；那是 D1 已裁掉的路线（要维护用户 token），这里只取 id 是另一回事。

## 8. C 线调研（2026-12-28）：§4-2 前置准备提示 + §6.4 design 取舍

### 8.1 §4 待确认 2：企业管理员前置准备（建议：放）

「公司有没有可复用凭证」不归代码管；但「拿到凭证后还差哪些后台开关/审批」是页面该解释的。依据文档（`prerequisites.md` / `wps365-shared` / 内部培训助手文档）+ 实测，前置清单：

1. 开发者后台（`https://open.wps.cn/developer`）→ 企业自建应用 → 拿 **应用 ID（client_id）** 与 **App Secret（client_secret）**（→ 由有权限的人在 GitHub Actions secrets 里配 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`，见 §10；不进源码、不进设置页）；
2. 权限管理 → 能力权限：**`kso.chat_message.readwrite`（app 类型，发消息）** + **`kso.user_base.read`（user 用户授权类型，D 路线取 open_id）** → 申请开通；
3. 应用发布 → 版本管理 → 创建版本 → 申请发布 → 企业管理员在 `work.wps.cn`「应用市场 → 应用审核」审批（或配免审规则）；
4. 权限管理 → **可用范围**：把接收人本人加入（否则 `no valid receiver`）；应用能力里开启「协作机器人」（内部文档 1.2 步）；
5. 企业套餐权益：`403000001` / `ErrPrivileges` **不是 scope**，需企业管理员开通商业高级版 / 旗舰版；
6. 若后台开启「接口签名」→ 首期不做 KSO-1（D10），需提示未开启才可用；
7. 「免审规则」仅 CLI README 为 `config init` 场景提及，与桌面端配置无直接关系——不必单列。

呈现建议（与先例对齐）：
- 页面：WPS 协作区一行提示 + 可折叠「前置准备」块（`data-testid` 如 `settings-channel-preflight`，列 1–4 步）；
- 错误面：**后端把已知失败语义映射成指引串**（inline 错误里呈现，前端不解析错误码）：`invalid_client` → 内置凭证无效/已在后台重置 → 需新版本（见 §10）；`400000003` / `invalid_scope` → 权限未开通/未审批 → 管理员开通 + 发布版本审批；`403000001` / `ErrPrivileges` → 企业套餐权益；`no valid receiver` → 可用范围不含接收人；401 → 内部重取 token 一次。
- 先例：`provider-panel` 的 `provider-base-url-hint` 式提示行 + 失败 inline 块（`break-all rounded-md bg-fail-bg px-3 py-2 text-fail`）。

### 8.2 D 路线落地形态（新增命令面）

- 形态候选（**推荐 A**）：
  - **A. 一条 async 命令 + `Channel` 事件**：`notification_channel_authorize(on_event: Channel<DeviceAuthEvent>) -> Result<Receiver, String>`——**无凭证入参**（取内置凭证 D12 / §10）；未内置凭证即显式 `Err`。async 命令（网络 IO 留 tokio 运行时，同 `update_check` 口径，不走 `spawn_blocking`）；内部 `POST /oauth2/device/authorize` → 经 `on_event` 发 `{ kind: 'code', verificationUriComplete, userCode, expiresIn }` → 循环 `sleep(interval)` 轮询 token → `GET /v7/users/current` → 返回 `{ receiverId: data.id, receiverName: data.user_name }`。先例：`create_change` 的 `onEvent: Channel<CreateProgressEvent>`。
  - B. start + poll 两命令（前端定时轮询）→ 违背仓内「无定时轮询」纪律（`use-notifications` 明文），不取。
- 设置页「授权获取」按钮 → `openUrl(verification_uri_complete)`（`@tauri-apps/plugin-opener` 前端已用，ExternalLink 先例）+ 展示 user_code；进行中按钮禁用（busy 闸，`UpdateSession` 三命令 busy 互斥先例可参考）；失败 inline。
- 授权无「表单当前值」入参可传（凭证内置 D12）；授权成功仅回填表单 receiver_id/name，落库仍走 save。
- **尚未实测**：device authorize 的 scope 参数名、轮询 token 是否必须带 `client_secret`、`interval` 缺省值、失败 error 词表（`authorization_pending` 等）——design 前建议**人工**真机跑一次全链路（需 `kso.user_base.read`（user 类型）审批到位；非单元测试，D14）。

### 8.3 §6.4 design 取舍（调研结论）

**A. NotificationBus 装配缝**（现状 `NotificationBus::new(store)` 单参；6 处调用：`main.rs:134` + `notifications/mod_test.rs:54,61` + `change_flow/mod_test.rs:89,107,5384`）
- 方案 A（倾向）：`new(store)` 内恒装三条 sink——内部 `tokio::sync::mpsc::channel(64)` → `notify_channel::ChannelSink::new(tx)` → `tauri::async_runtime::spawn(notify_channel::run_worker(rx, Arc::clone(&store)))`。6 处调用零改。`tauri::async_runtime::spawn` 在测试可用（`RUNTIME` `OnceLock` 懒初始化 default tokio runtime；`spawn_notification_forward` 已在测试走过）。现有测试零噪音：fixture `event()` 的 level 是 `Warning` → 渠道 sink 过滤不入队；worker 空闲挂起，bus drop（tx 断）即退出。
- 方案 B：双构造 `new(store)`（两 sink）+ `new_with_channel(store)`（仅 main.rs 用）→ 现有调用零改但生产/测试装配路径分叉。
- 方案 C：`new(store, extra_sinks)` → 6 处补 `vec![]`，churn 最大，收益仅「可注入」。

**B. worker 生命周期与依赖**
- tokio：workspace 仅 `sync`；notify-channel 自加 `features = ["time"]`（退避 sleep + 设备码轮询；`sync` 已含 mpsc）——先例 `exec` 自加 `["process","io-util","time","macros"]`。crate 只提供 async fn，**零 Tauri**；`spawn` 由壳侧做。
- reqwest：锁内已有 0.12.28（rig → rig-reqwest 传递，native-tls / charset / http2 / system-proxy 已开）；在 `[workspace.dependencies]` 提直接依赖（**无需 `json` / `form` 特性**——body 在协议层拼字节，reqwest 只做「发字节、收状态码 + 字节」，见 §11.1），notify-channel 引用；`ReqwestTransport` 是唯一出现 reqwest 类型的地方。
- 退出：`shutdown.rs` 关库不 flush worker 队列 / in-flight 请求（进程退出即丢）——旁路不变量允许，不加关停握手。
- 测试缝：**假 HTTP**（`HttpTransport` trait + 测试内脚本化 fake，见 §11.1）；消息拼装 / 错误分类抽纯函数。

**C. client_secret 机密边界 → 已被 D12 取代（§10）**：凭证改为构建期内置、不入库 → 原「`NotificationChannelRecord` 遮蔽 Debug / DTO 遮蔽 / 编辑留空回填 / 边界表锚」整族落点作废；仅保留「不进 Debug / 日志 / 错误串」+「源码读取点唯一」+「token 不落库」（§10.3）。

**D. 其他落点事实**
- 装配顺序：落库 → in-app → 渠道（sinks vec 第三位）；渠道 `deliver` 只 `try_send`，不阻塞前两 sink。
- `native_model` id：现役最大 20（`WorkspaceDefaultAgentRecord`）→ `NotificationChannelRecord` 取 **id = 21 / version = 1**；`global_models()` + `MODEL_ENTRIES` 各加一行；describe 从 `///` doc 自动派生。
- 侧栏 `app-sidebar.test.tsx` 对系统工具组有严格断言（组含 `nav-agent` / `nav-db`、页面组不含）→ 加 `nav-settings` 需同改测试与 `desktop-page-routing` 规格（三项 → 四项）。
- `views/settings/` 单文件目录亦须 `index.ts` 入口（desktop-frontend-module-entry）；`routes.tsx` 经入口 import。
- `notification_channel_test` 是网络 IO → `pub async fn`（同 `update_check` 异步网络 IO 口径）。

## 9. AppSecret 安全保管（2026-12-28 调研；**存储结论已被 §10 D12 取代**，本节留作威胁面参考）

> **后续裁决变更（2026-12-28）**：用户明确「App Secret 应用唯一，需要编入构建产物，但不能写入源码暴露」→ **凭证不再入全局库、不在设置页输入，改为构建期注入内置**（D12，见 §10）。本节 9.1 的威胁面分析仍然成立；9.2 选项 A（明文入库）与 9.3 中「库字段 / 前端遮蔽 / db 查看器」等落点**作废**，仅「不进 Debug / 日志 / 错误串」「token 不落库」等通用条款延续到 §10。

**原结论（已失效）：沿 `desktop-agent-management`「api_key 机密边界」同一张边界表（后端全链路明文 + 前端展示遮蔽），静态加密不做（留痕）。** 与既有 2026-09-30 裁决一致；若在意「库文件外泄」再启二期 OS 加密。

### 9.1 威胁面（AppSecret 的特有性质）

- 用途：`client_credentials` 换 app token → 以应用身份发消息（可用范围内用户）/ 拉应用信息；**长期有效、可后台重置（重置后旧密钥立即失效）**；本机必须持有原文（无服务端可代持）。
- 静态落盘：全局库 `~/.dev-team/desktop-global.redb` **明文**（redb 无加密）；同用户进程可读（同权）；**复制 / 备份 / 同步盘 / 误发文件**外泄时可被任意人解出。← OS 加密（DPAPI / Keychain）唯一能防的是这一档。
- 日志 / Debug / 错误串 / 崩溃转储；请求打日志时 body 里含 secret（token 请求必带）。
- IPC 明文（读向 IPC body）+ 前端展示面：**db 查看器是全字段通用查看器**（`scan_model` 把 record 全量 `serde_json::to_value`，无遮蔽、禁模型特定代码）→ `NotificationChannelRecord` 进 `MODEL_ENTRIES` 后 db 页会明文显示 `client_secret`（`agent_provider.api_key` 现状已如此）。设置页 input 需 `type=password` + 遮蔽回显。
- 传输：只走 `POST /oauth2/token` 表单 body（不拼 query）；TLS。
- git：本机的 `~/.dev-team` 不入仓；但 design/tasks/截图/笔记里别贴 secret。

### 9.2 选项对比

| 选项 | 防谁 | 成本 | 结论 |
|---|---|---|---|
| **A. 明文入全局库 + 边界表**（沿 api_key 先例） | 防日志/错误串/git/前端误显；不防同机读、不防库文件外泄 | 零新依赖 | **推荐（本期）** |
| B. OS 加密落盘：Windows DPAPI（`CryptProtectData`）/ macOS Keychain（`security-framework` 锁内已有但是 TLS 传递依赖）/ `keyring` crate 统一 | 库文件/备份被拷走时不可解；**同用户恶意进程照样可解**（DPAPI/Keychain 都是 per-user） | 平台分支 + 测试缝 + 新依赖（锁内无 keyring / stronghold / DPAPI）；windows-sys 已在 exec 但 features 不含 Win32_Security_Cryptography | 二期（合规要求再启）|
| C. 不落库（env `WPS365_CLIENT_SECRET` / 每次手输） | 不防同机；env 同用户进程可读 | 设置页体验崩坏 | 不取（CI 场景才合适；本地 setx 也是明文） |
| D. 主密码派生（stronghold / 自建 vault） | 防同机「非授权时刻」 | 每次解锁 + 主密码遗忘即不可用 | 不取（单用户桌面无此必要） |

- 关键判断（同 api_key 裁决）：**单用户同机威胁模型下 DPAPI 收益边际**；OS 加密的收益只在「文件被复制到别处」这一档——库文件同源放大 `api_key` 的同一风险，要启就两个一起启（不为一列单独加密，免两套机制）。
- 缓解不花钱：数据根目录权限（Windows 用户目录默认 ACL 即当前用户）；提示用户 `~/.dev-team` 别放同步盘/别外发。

### 9.3 若选 A 的落点清单（design 照抄）

- `NotificationChannelRecord`：**不 derive `Debug`**，手写遮蔽 impl（client_secret 位 → 末 3 位或固定 `***`）；`// 机密面有意放宽:…，边界表见 specs/desktop-notification-hub` 统一 token 标在记录类型 / 字段 / 读写 DTO / 前端遮蔽组件。
- 错误串：save / test / authorize 全部 `Err(String)` 不得拼接 secret（专测：`全部命令面err错误串不含client_secret明文`，先例 `mod_test.rs:656`）；HTTP 请求体/响应体/Authorization header 不进 `eprintln!` / 日志；reqwest 错误（含 URL）需确认不含 secret（secret 在 body → 安全）。
- 前端：设置页 secret input `type=password`（或遮蔽回显）、写后遮蔽展示、编辑留空回填（`save_agent_provider` 先例）。
- db 查看器：**接受明文展示**（通用查看器无模型代码；与 `api_key` 同现状）——在边界表里写清。
- token：app token 进程内缓存不落库；设备码流的 user token 即用即弃；`SENSITIVE` 不进 spec/笔记（本笔记 §1 的实测仅记录应用 id 与 open_id，未含 secret）。
- 重置语义：发现 `invalid_client` 时错误串引导「检查 / 在开放平台重置应用密钥」（重置后旧 secret 立即失效，无自动修复）。
- 可选加固（零成本）：不做 `Debug` 的 local variable 打印约定；错误串只含 `client_id` 情境（先例「错误只含 name 与 id 语境」）。

## 10. AppSecret 构建期注入内置（D12，2026-12-28 裁决）

**需求原话**：「App Secret 应用唯一，需要编入构建产物，但不能写入源码暴露」。

### 10.1 机制（源码零明文 + 构建期注入）

```rust
// crates/infra/notify-channel/src/credentials.rs —— 唯一读 env 的入口
pub const CLIENT_ID: Option<&str> = option_env!("WPS365_CLIENT_ID");
pub const CLIENT_SECRET: Option<&str> = option_env!("WPS365_CLIENT_SECRET");
```

- 环境变量名与 `wps365-cli` 的口径一致（`WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`），本地开发时可直接沿用。
- **CI 接法**（先例 `TAURI_SIGNING_PRIVATE_KEY`）：GitHub 仓库 Settings → Secrets and variables → Actions 加 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`；`.github/workflows/desktop-release.yml` 的 `build` job（windows + macos 两条腿）在 `tauri-apps/tauri-action@v0` 的 `env:` 里加这两项。
- **缺 secret 宁可失败**：build job 加一步 `[ -n "$WPS365_CLIENT_SECRET" ] || exit 1`（同「缺即真失败」的 latest.json 捕获步先例）—— 防止发出一个没有内置凭证的版本。
- **重编触发已验证**：`option_env!` 的 env 变化会被 rustc 记入 dep-info → cargo 重新编译该 crate（/tmp 探针实测：未设→设、one→two 都触发了重编并读到新值），**不需要给 notify-channel 加 build.rs**。若担心，可在 crate 内加 build.rs 写 `cargo:rerun-if-env-changed=WPS365_CLIENT_SECRET`（可省）。
- CI 日志不得 echo env 值（`set -x` 之类会带出来——workflow 里现有步骤没开 `set -x`，别顺手开）。
- 另注：本仓同时有一个 kso GitLab 远端（`git@ksogitlab.kso.net:zhangbohan3/wps-agent-plugin.git`）；发布 workflow 只在 GitHub 跑 → secrets 只配在 GitHub 仓库。

### 10.2 各档行为

| 档 | 凭证 | 行为 |
|---|---|---|
| 发布版（CI） | 已注入 | 设置页「内置凭证：已内置」；授权/发送正常 |
| 本地 `pnpm build`（tauri build --debug） | 未设 env → `None` | **本地不经过 WPS（D13）**：设置页「此构建未内置 WPS 应用凭证」；授权/测试/发送显式 `Err` 引导（设 env 再构建，或装正式版） |
| `cargo test` / `cargo check` | 通常 `None` | 单测**不得依赖真实 env**：`builtin()` 只做一次读取，业务逻辑一律吃 `&Credentials` 参数（测试传假值）；网络面走假 HTTP（`HttpTransport` fake，§11.1） |

- 本地要实测内置路径：PowerShell `$env:WPS365_CLIENT_SECRET="..."`（不落盘，仅当前 shell）→ 构建；别写进任何文件。
- `--self-check` 可加一行 `wps_credentials=builtin|absent`（只报有无，不吐值）。

### 10.3 源码侧护栏（防「写入源码暴露」）

- **产品源码里 `WPS365_CLIENT_SECRET` 只允许出现在 `credentials.rs` 一处**：grep 型单测（扫 `src-tauri/crates` + `src-tauri/src`，`*_test.rs` 排除，参照 `mod_test.rs` 的命名隔离扫描先例）。
- 任何源码/注释/测试/文档不得出现真实 secret 字面（本笔记 §1 实测只记了应用 id `AK…`、企业号、open_id，无 secret——保持这样）。
- `Debug` 遮蔽：`Credentials` 不 derive `Debug`，手写 impl（secret 位 `***`）；**不进 `eprintln!` / 日志 / 错误串**（沿用 §9.3 的「错误串不含 secret」专测口径，把 `client_secret` 换成本地内置常量）。
- HTTP 请求体/响应体/`Authorization` header 不进日志（secret 只在 `POST /oauth2/token` 表单 body 里 → reqwest 的 error 不含 body，URL 里也不带 secret）。

### 10.4 必须直面的事实：产物里的 secret 可被提取

- `option_env!` 编入的是二进制 `.rdata` 的明文字符串常量。安装包分发给谁，谁就能 `strings` / 反编译 / 调试器拿到它。
- 分发面：`tauri.conf.json` 的 updater 端点是 `https://github.com/fisher-89/agent-plugins/releases/latest/download/latest.json`（Tauri updater 不走鉴权）⇒ Releases 必须公开可下 ⇒ **谁下载安装包，谁就有 secret**。
- 所以「不能写入源码暴露」只挡住「源码仓泄露」这一档；**构建产物暴露挡不住**。这是「客户端内嵌凭据」的固有性质——它不是秘密，只是把门槛从「看源码」抬到「拆二进制」。
- 能不能不改方案就降低风险：
  1. **收紧爆炸半径**：scope 只开 `kso.chat_message.readwrite` + `kso.user_base.read`；**可用范围限死本人**（被泄露者只能以应用身份给本人发消息、读应用信息/成员列表，不能加人、不能改配置）。
  2. **轮换**：在开放平台重置 App Secret（旧密钥立即失效）→ 更新 GitHub secret → bump 版本重新发版；泄露后按此处置。
  3. **轻量混淆**（可选）：把 secret 拆段 + 运行时拼 / 逐字节 XOR——只挡 `strings` 随手搜，不挡有意拆解，属「抬门槛」非「安全边界」；是否做由 design 定（成本低）。
  4. **不留内置、改回用户输入**（原计划）——已被 D12 否掉；
  5. **delegated-only**（若设备码流不强制 client_secret 才可行，尚未验证；且推翻 D1 发送身份）——不取。
- 记录「接受的残余风险」：**AppSecret 对任何持有安装包的人可读**，由 scope 最小化 + 可用范围 + 重置流程兜底（写进 spec 的「本期边界与后续路线」留痕，参照 `desktop-agent-management` 的边界留痕写法）。

### 10.5 连带简化（相对 §2.2 / §2.3 / §9.3）

- `NotificationChannelRecord` **无凭证字段** → 没有 secret 进全局库 → 没有 db 查看器明文、没有遮蔽 DTO、没有「编辑留空回填」、没有 `type=password` input、没有遮蔽展示组件——原先一整族机密边界落点（§9.3）随 D12 消失。
- 剩余机密边界只剩「二进制内常量不进 Debug/日志/错误串 + 不在源码」。
- 设置页少两个输入框，多一行「内置凭证：已内置 / 未内置」状态（`data-testid` 如 `settings-credential-state`）；`notification_channel_authorize` / `notification_channel_test` 均无凭证入参（§8.2 已改）。
- 契约面要求（design 写进 `desktop-notification-hub` 新 requirement）：「应用凭证 SHALL 为构建期注入的内置常量，MUST NOT 落库、MUST NOT 出现在源码 / 日志 / 错误串；源码中 env 读取点唯一（credentials.rs）」。

## 11. 本地 / 测试不经过 WPS + SDK/API 调研（2026-12-28）

### 11.1 本地与测试（D13）：假 HTTP（trait 抽象，不起本地服务）

- **本地构建不发真实通知、不碰 WPS**：本地 env 未设 → `Credentials` 为 `None` → 授权 / 测试发送显式 `Err`，worker 静默丢弃（「未内置凭证」即天然的关闸）。本地要演示/调试也要手动设 env 并自己控制。
- **测试形态：假 HTTP**（用户裁决 2026-12-28）——**不**起本地 mock HTTP 服务、**不**引 `wiremock`（锁内无此包）；在 HTTP 传输边界抽一个 trait，测试注入脚本化 fake。零端口绑定、零新依赖、确定序、可记录请求逐条断言。

```
notify-channel crate
├── protocol.rs     纯函数：拼 URL / 表单 body / JSON body、解析响应、错误分类（零 IO，纯单测）
├── api.rs          async 业务函数（device_authorize / poll_token / users_current / client_credentials / messages_create）
│                      └─ 全部收 &impl HttpTransport 参数
├── transport.rs    trait HttpTransport { fn send(&self, HttpRequest) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send }
│                   HttpRequest { method, url, headers: Vec<(String,String)>, body: Vec<u8> }
│                   HttpResponse { status: u16, body: Vec<u8> }
│                   TransportError（网络层：超时 / 连不上——与 HTTP 非 2xx 是两类）
├── reqwest_transport.rs   ReqwestTransport：唯一出现 reqwest 类型的地方（薄适配，零逻辑）
└── worker.rs       run_worker(rx, deps{ transport, credentials, ... })（retry/backoff/token 缓存在这里）
测试侧（*_test.rs，crate 内）
└── FakeTransport：脚本化应答 FIFO + 请求记录 Vec<HttpRequest>（+ 可造 TransportError / 延迟）
```

- **trait 形态**：签名写 `fn send(&self, req: HttpRequest) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send`（RPITIT；**不写裸 `async fn`**——`async fn` in trait 不承诺 Future 是 `Send`，而 worker 要 `tauri::async_runtime::spawn`（要求 `Send + 'static`），裸 `async fn` 会在泛型体里编译失败）。trait 不 dyn 兼容 → **泛型** `T: HttpTransport` 传递（不装箱、零新依赖）。真实实现 `ReqwestTransport` 在壳侧 `NotificationBus::new` / 命令里实例化；`NotificationBus` 本身不加泛型（调用点具体化）。**若**壳层测试要注入 fake：命令的 `*_with<R: Runtime, T: HttpTransport>(app, transport)` 测试缝 + 测试内自写 15 行小 fake（trait 只 1 个方法）；不给 notify-channel 加 `test-support` feature、不导出 test-only 符号。若 design 更想要 `Arc<dyn HttpTransport>`（存 app state / 运行时换实现）→ 改 boxed future（`Pin<Box<dyn Future<…> + Send + '_>>`），代价是每次请求一次 `Box::pin`，收益是 dyn 兼容；**默认取泛型**。
- **URL 是生产常量、不靠 env 注入**：请求里的 `url` 就是 `https://openapi.wps.cn/oauth2/token` 等真串（测试断言这些串逐字正确）；fake 不路由 URL，不需要「base URL 可注入」；`Endpoint { oauth_base, api_base }` 只作常量组放 `api.rs`（或构造参数，留 design 定）。
- **传输层是哑管道**：trait 只收发字节（不解析 JSON、不判状态码）——URL 拼法、表单编码、JSON 解析、`code` 判定、重试分类、token 缓存、level 过滤全部在协议层/worker，被 fake 完整覆盖。`reqwest` 的 `json`/`form` 特性都不需要（body 在协议层拼成字节：表单 `serde_urlencoded` 在锁内（reqwest 传递依赖）或手拼；JSON 走 `serde_json`）。
- **重试退避的 sleep 用 tokio 虚拟时间**：`tokio::time::pause()` / `advance()`（dev-dependency `tokio = { workspace = true, features = ["test-util"] }`——先例 `agent-runtime` / `checks-runtime` / `exec`），退避测试瞬时且确定；worker 用 `tokio::time::sleep`。
- **fake 要按的协议（已实测/文档确认的四条，响应体照 §1 实测形状）**：

| # | 请求 | 请求形状（断言点） | 成功应答形状（fake 脚本） |
|---|---|---|---|
| 1 | `POST {oauth}/oauth2/device/authorize` | 表单：`client_id` + `scope`（scope 参数名待实测；414/415 说明必须 form-urlencoded） | `200` JSON：`device_code` / `user_code`（形如 `ABCD-EFGH`）/ `verification_uri` / `verification_uri_complete` / `interval`（秒）/ `expires_in`（约 600） |
| 2 | `POST {oauth}/oauth2/token`（device_code grant） | 表单：`grant_type=urn:ietf:params:oauth:grant-type:device_code` + `device_code`（+ 是否带 `client_secret` 待实测） | 轮询期：`error=authorization_pending`；成功：`access_token`（+ 可能 `refresh_token`） |
| 3 | `GET {api}/v7/users/current` | `Authorization: Bearer <user token>` | `{"code":0,"data":{"id":"<open_id>","user_name":"…","company_id":"…","avatar":"…","ex_user_id":"…"}}` |
| 4 | 发送链路：`POST {oauth}/oauth2/token`（client_credentials）→ `POST {api}/v7/messages/create` | token：表单 `grant_type=client_credentials&client_id&client_secret`；消息：JSON `{"type":"text","receiver":{"type":"user","receiver_id":"<open_id>"},"content":{"text":{"type":"plain","content":"…"}}}` | token：`access_token`（`expires_in` ≈7200）；消息：`{"code":0,"data":{"chat_id":"…","message_id":"…","type":"text","ctime":…}}`（实测成功体见 §1） |
| 失败面 | 401 / 4xx / 5xx / 网络错 | — | 错误体 `{"code":…,"message":"…"}`（`invalid_client` / `invalid_scope` / `403000001`…）；`TransportError` 造连接失败/超时 → 驱动重试/降级分支（D11） |

- **fake 脚本要覆盖的状态机**：`authorization_pending` ×N → `access_token`（授权在飞）；`slow_down` / 超时；`messages/create` 5xx→重试 3 次、401→重取 token 重试一次、4xx→永久失败只留痕、`TransportError`→按瞬态重试；脚本耗尽即 panic（漏配可见）。
- **测试分三层**：①**纯函数**（消息拼装、截断 ≤1024、错误分类、level 过滤）零 HTTP；②**api 层**（fake transport：断言请求 URL/头/体 + 响应解析）；③**worker**（fake + `tokio::time` 虚拟时间：FIFO、队列满丢弃、退避重试、401 重取 token）。

#### 硬约束（用户补充 2026-12-28，D14）：单元测试不可以真的调用 WPS 接口

- **MUST NOT**：任何 `cargo test` / `vp test` 用例向 `openapi.wps.cn`（或任何 WPS 端点）发起真实 HTTP 请求；测试**不依赖网络、不依赖真凭证**（`cargo test --offline` 也能全绿）。
- **落地形态**：api 层函数只收 `&impl HttpTransport`；测试**只**构造 `FakeTransport`。`ReqwestTransport` 是唯一真传输实现，**不在测试代码中构造**（不给它「测试里可用」的入口、不加 `#[cfg(feature = "live")]` 之类的放行开关）。
- **静态守卫（design 写成测试）**：扫 `*_test.rs`，不得出现 `ReqwestTransport` 构造 / `reqwest::Client` / `reqwest::get` 等真实客户端（URL 字面量 `https://openapi.wps.cn/...` **允许**出现在断言里——那只是字符串比较）。与 `mod_test.rs` 命名隔离扫描同款做法。
- **不放 `#[ignore]` 真网测试**：需要真机验证的（设备码全链路、scope 审批、`messages/create` 真发）是**人工步骤**（记录在 design 的验证步骤 / `RELEASE.md`），用 dev 构建 + 手设 env 手工跑，**不进 `cargo test`**。
- 说明：§7.2 / §8.2「design 前建议真机跑一次全链路」属上述**人工验证**，与单元测试无关。

### 11.2 SDK / API 调研（WPS 365 文档 + npm/crates 实测）

**结论：有 API（就是我们在用的 OpenAPI）；没有官方「客户端 SDK」可用于本桌面端发消息 / 取 open_id。** 官方最接近「SDK」的两种形态是 CLI 与 MCP，均为进程级工具、不是可链接的库，已否（不起子进程）。

| 官方提供 | 形态 | 能否用于本需求 |
|---|---|---|
| **WPS 365 OpenAPI**（REST `/v7`，`https://openapi.wps.cn`） | HTTPS + OAuth2；文档在 `365.kdocs.cn/3rd/open/documents/app-integration-dev/…`（markdown 源 `open-docs.wpscdn.cn/docs-md/zh/...`） | ✅ **采用**（reqwest 直连，D3） |
| 官方 OpenAPI spec（`api.yaml` / `curated.yaml`，CLI 自带） | OpenAPI 3 YAML（api.yaml 约 8.1 万行） | 用来核对/生成客户端可用；无官方 Rust 生成物 |
| **WPS 365 CLI**（`wps365-cli`，Go 二进制） | 封装 OpenAPI（`api get/post` 兜底 + 120 条精装命令）、自动管理 token、keyring 存凭证 | ✗ 不起子进程（§3 明确不做） |
| **MCP server**（`wps365-cli mcp serve`，stdio） | 把 CLI 暴露为 MCP 工具给 WorkBuddy/Claude/Cursor | ✗ 面向 Agent，且底层仍是 CLI |
| **Teams SDK**（官网「协作中台」产品线） | 首页文案：「基于即时通讯场景，提供消息、群组、云文档等 SDK 与 API，可自建 IM 系统」；文档站无公开 SDK 文档/包 | ✗ 商业产品线，不是 app 机器人发消息的客户端库 |
| **客户端 JSSDK / JSAPI / Deeplink** | 跑在 WPS 协作客户端内 H5 的 JSAPI（需在后台配「H5 可信域名」） | ✗ 只能跑在 WPS 客户端 H5 里，不是外部程序调用 |
| **长连接事件接收 SDK** | 事件订阅方向（长连接通道收事件） | ✗ 收事件用，不是发消息 |
| WebOffice Web SDK | 文档编辑嵌入（`web-office-sdk-solution`） | ✗ 与通知无关 |
| npm / crates.io 官方 SDK | **无**（npm 只有第三方 `@wps-agent/wps-sdk`：个人维护、无仓库/主页链接，不取；crates.io 无 WPS 相关包） | — |

**文档侧值得记的协议事实**（本轮新查到）：

- **设备码流有端点、没正式文档**：官方《用户授权流程》文档页只写**授权码流**（`GET https://openapi.wps.cn/oauth2/auth?response_type=code&client_id&redirect_uri&scope&state` → `redirect_uri?code=…` → 用 code 换 token → user-info；`redirect_uri` 必须先在「开发者后台 > 安全配置 > 用户授权回调配置」登记）。设备码流的授权页实测在线：`https://openapi.wps.cn/oauth2/device/verify?user_code=<XXXX-XXXX>`（无/错参回 HTML「授权出错 / 授权码无效或已过期，请在设备上重新发起授权」）；文档站前端文案含 `deviceVerifyUrl=https://openapi.wps.cn/oauth2/device/verify`、`deviceCode` 样例 `RDVN-THDK`、「等待授权…（10 分钟内过期）」。→ 设备码 user_code 形如 `XXXX-XXXX`、T 至 10 分钟过期；design 前**人工**实测一次全链路仍建议（scope 参数名 / 轮询是否带 client_secret 未知；非单元测试，D14）。
- 文档明说 **scope 必须先在后台权限管理勾选申请**、否则报错；**「单点场景获取当前用户信息只需申请 `kso.user_base.read`」**（正是 D 路线所用）——官方文档原句，写进 §8.1 前置准备可引用。
- 安全设置 5 项（文档 `guide/self-app/develop-app`）：授权回调地址 /**IP 白名单（可选；开启则仅白名单来源可调 API）**/ 接口签名（D10 已否）/ H5 可信域名 / 用户使用条款。→ 前置准备提示可加一句「若开启 IP 白名单，需把本机出口 IP 加白」（桌面应用出口 IP 不固定，通常不开）。
- 文档确认可用范围：「应用机器人只能给应用可见范围内的用户发送消息」「接收者需要在应用可用范围内」「给群组发消息时机器人需在该群组中」——与实测 `no valid receiver` 一致。
- 服务端文档的调用流程 7 步（`wps365/server/api-description/flow`）：建应用 → 申请 API 权限 → 获取访问凭证 → 配置数据权限 → 设置 IP 白名单（可选）→ 通用参数 → 通用错误码。与 §8.1 的前置清单一致。