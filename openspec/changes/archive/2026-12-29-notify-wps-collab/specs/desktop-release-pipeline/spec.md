## ADDED Requirements

### Requirement: WPS 应用凭证构建期注入（CI）

桌面端发版流水线的 build job SHALL 在构建期把 WPS 应用凭证注入二进制（消费者见 desktop-notification-hub「应用凭证构建期内置与机密边界」）：

- **注入面**：`.github/workflows/desktop-release.yml` 的 build job（`windows-latest` 与 `macos-latest` 两腿）SHALL 在 tauri-action 的 `env:` 注入 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`（值来自 GitHub Actions secrets；secrets 只配 GitHub 仓库——GitLab 远端不跑发版）；构建命令形态与既有「CI 构建恒生产模式」约束不变。
- **缺即失败**：build job SHALL 加一步缺 secret 即失败的守卫（`[ -n "$WPS365_CLIENT_SECRET" ] || exit 1`）——防止发出一个没有内置凭证的版本。
- **日志零泄漏**：CI 日志 MUST NOT echo env 值（不 `set -x`）。
- **本地不注入**：本地 dev 构建不设该 env（未内置 ⇒ 不经过 WPS，见 desktop-notification-hub「本地与测试不经过 WPS（假 HTTP 与零真网约束）」）；CI MUST NOT 出现 dev 侧参数（`--debug` / `--no-bundle` / `CARGO_TARGET_DIR` / `DEV_TEAM_DATA_ROOT` 既有禁令不变）。
- **版本纪律**：本变更落地时 `packages/desktop/package.json` 的 patch 版本 +1（落地时相对 HEAD 现 `0.8.23` → `0.8.24`）；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行不随动。

#### Scenario: 双腿注入凭证

- **WHEN** 一次发版由 build matrix 双腿构建
- **THEN** Windows 与 macOS 两腿的构建环境均含 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`（来自 secrets），产物内置凭证（设置页显示「已内置」）

#### Scenario: 缺 secret 即失败

- **WHEN** build job 未配置 `WPS365_CLIENT_SECRET`
- **THEN** 守卫步失败、构建中止，不产出无内置凭证的版本

#### Scenario: CI 日志零泄漏

- **WHEN** 审阅 `.github/workflows/desktop-release.yml` 的 build 腿
- **THEN** 无 echo env 值的步骤、无 `set -x`；env 段含两枚凭证 secret 与既有签名 secret，无 dev 侧参数

#### Scenario: 版本 bump 一步到位

- **WHEN** 本变更实现完成
- **THEN** `packages/desktop/package.json` 版本由 `0.8.23` 升为 `0.8.24`，`tauri.conf.json` 仍引用 `../package.json`，`src-tauri/Cargo.toml` 版本行不变

## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.NotifyChannel` | `packages/desktop/src-tauri/crates/infra/notify-channel/src/credentials.rs` | 唯一读构建环境的两枚常量（`option_env!`）；CI 注入的消费方；未注入即「未内置」 |

### CI / 脚本

| 项 | 变化 | 描述 |
|---|---|---|
| `.github/workflows/desktop-release.yml`（build job） | 改 | env 段加 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`（GitHub Actions secrets）+ 缺 secret 即失败的守卫步；不 echo env 值；生产模式约束不变 |
| `packages/desktop/package.json` | 改 | 版本权威：本变更实例 `0.8.23 → 0.8.24` |
