## ADDED Requirements

### Requirement: infra/notify-channel crate 落地登记与 api 边界首个成员

外部 IM 通知渠道（WPS 协作，见 desktop-notification-hub「外部 IM 渠道（WPS 协作）投递语义」）的执行面 SHALL 落位 `crates/infra/notify-channel`（crate 裸名 `notify-channel`，workspace 内唯一），并在本能力登记其落位、依赖与边界归类：

- **落位与职责**：承载外部 IM 渠道的投递缝实现（渠道 sink：有界队列容量 64，满则丢弃并留一行 `eprintln!`）、单 worker（读全局库渠道配置 → 组消息 → 发送，重试 / 退避 / token 缓存）、HTTP 传输边界（哑管道抽象 + reqwest 唯一真实适配器）、协议层纯函数（URL 拼装、表单与 JSON 编码、响应解析、错误分类）与构建期凭证常量（`credentials.rs` 是 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET` 的唯一环境读取点）。领域规则（通知词表 / 投递缝 / 扇出点）不在此重复——归 `crates/core/notification`。
- **workspace 内依赖**：`notification`（投递缝与通知词表）+ `store`（读全局库渠道配置）。依赖方向 SHALL 为 infra → core 单向（`notify-channel → notification`）与 infra → infra（`notify-channel → store`，先例 `agent-runtime → store`）；MUST NOT 出现 core → infra。
- **零依赖面**：MUST NOT 依赖 Tauri、MUST NOT 依赖 `config` / `workflow` / `orchestration`、MUST NOT 建子进程（零 `std::process` / 零 `tokio::process`），不引入 `wps365-cli` 子进程依赖。
- **外部依赖**：`reqwest`（提为 workspace 直接依赖，版本取锁内既有 0.12.x，无需 `json` / `form` 特性——body 在协议层拼成字节）、`serde_json`（JSON 拼装与解析）、`tokio`（workspace 依赖，自加 `time` 特性用于退避 sleep 与设备码轮询；`sync` 已含 mpsc）；表单编码用锁内既有的 `serde_urlencoded` 或手拼（留 design）。版本 SHALL 取自 workspace 锁内既有版本（零新增包）。
- **入边**：新增入边 SHALL 为一条——`desktop-app → notify-channel`（壳层装配渠道 sink 并起 worker；渠道命令面调设备码授权 / 测试发送），MUST 在 `Cargo.toml` 处带用途注释；`notify-channel` MUST NOT 被 `notification` / `store` / `workflow` 等 core crate 依赖。
- **边界归类（api 边界首个真实成员）**：出站 HTTPS 到外部服务（WPS 365 OpenAPI）归 **api 边界**——该边界原为「未来后端服务（用途未定，先占位留痕）」，本变更兑现为首个真实成员（外部 HTTP 服务接入：出站、禁 Tauri、禁子进程）；七类边界分类学不增类，MUST NOT 预建 `crates/infra/api` 目录。
- **协议层与传输层边界**：HTTP 传输边界 SHALL 为哑管道（只收发字节，不解析 JSON、不判状态码）；reqwest 适配器 SHALL 是唯一出现 reqwest 类型的地方；URL 为生产常量（`https://openapi.wps.cn/...`），MUST NOT 经 env 注入 base URL；业务函数对传输泛型传递、不装箱（若 design 改 `Arc<dyn …>` 则按 boxed future 形态，留 design 定夺）。
- **分层结论不变**：`foundation` 仍零 workspace 内依赖、`config` 仍仅依赖 `foundation`、`store` 仍不依赖 core 行为、core 各 crate 仍零 Tauri；`infra/` 仅新增 `notify-channel` 一个成员。

#### Scenario: 依赖方向与零 Tauri 审查

- **WHEN** 审查 `crates/infra/notify-channel/Cargo.toml` 与壳 `Cargo.toml`
- **THEN** `notify-channel` 的 workspace 内依赖恰为 `notification` + `store`；壳含 `notify-channel = { workspace = true }` 且带用途注释；`notify-channel` 无 Tauri 依赖、无 `config` / `workflow` / `orchestration` 依赖、无子进程创建

#### Scenario: api 边界归类且不预建 infra/api

- **WHEN** 审查 `crates/infra/` 目录树与边界归类
- **THEN** `infra/` 成员为既有六者 + `notify-channel`；不存在 `infra/api` 目录；WPS 365 出站接入登记为 api 边界首个真实成员，七类边界不增类

#### Scenario: 传输层哑管道与 URL 常量

- **WHEN** 审查 `crates/infra/notify-channel/src/` 的传输与协议层
- **THEN** 传输抽象只收发字节；reqwest 类型只出现在唯一适配器文件；URL 字面为生产常量（`https://openapi.wps.cn/...`），无 env 注入 base URL 的读取面

#### Scenario: 分层结论不变

- **WHEN** 复核既有「依赖方向符合分层」「core 零 Tauri」「store 不依赖 core 行为」「config 仅依赖 foundation」断言
- **THEN** 全部原样成立；新增依赖边只发生在 `notify-channel → notification` / `notify-channel → store`（infra → core / infra → infra）与 `desktop-app → notify-channel`（壳 → infra）三个合法方向

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.NotifyChannel` | `packages/desktop/src-tauri/crates/infra/notify-channel/` | 新 crate（package）：workspace 内依赖 `notification` + `store`；外部依赖 reqwest（workspace 直接依赖，锁内既有 0.12.x，无 json / form 特性）+ serde_json + tokio（自加 `time` 特性）；零 Tauri / 零 config / 零 workflow / 零子进程；唯一入边 `desktop-app → notify-channel`；传输抽象为哑管道、reqwest 适配器唯一触点；URL 生产常量；api 边界首个真实成员 |
