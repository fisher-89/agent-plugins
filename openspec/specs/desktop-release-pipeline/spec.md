# desktop-release-pipeline Specification

## Purpose

定义 desktop 发版流水线的跨平台发布编排：单 workflow 三段（detect → build matrix → finalize）闭合发版，Windows（nsis）与 macOS（dmg）双平台产物、latest.json 权威合并与更新签名链路保持，图标成套与 RELEASE.md 双平台分发文档收口。

## Requirements

### Requirement: 发版流水线三段结构

desktop 发版流水线 SHALL 由三段 job 组成，并 SHALL 在同一 workflow 内闭合（GITHUB_TOKEN 推的 tag 不触发其他 workflow，检测与发布 MUST 同 workflow）：

1. **detect**（ubuntu）：读取 `packages/desktop/package.json` 的 `version`，经 GitHub API 与仓库最新非 draft / 非 prerelease release 的版本比对（首发无 release 时 API 404 归空、版本按 0.0.0 计），更高则 `should=true`；`workflow_dispatch` 的 `force` 输入 SHALL 跳过版本比较强制发版。**tag `desktop-v<version>` 的创建 SHALL 前移至 detect**（版本比较之后、build 之前），已存在则跳过创建。
2. **build**（matrix）：以 detect 的 `version` 为输入，`windows-latest` 与 `macos-latest` 双腿并行构建（`if: needs.detect.outputs.should == 'true'` 由上游 gate）。
3. **finalize**（ubuntu）：`latest.json` 权威归属方（见「latest.json 权威合并」）。

release 创建与产物上传 SHALL 经 tauri-action 发布到 `fisher-89/agent-plugins` 的 Releases；`releaseDraft: false`（draft 会使 `releases/latest/download/latest.json` 端点 404）、`prerelease: false` SHALL 保持。

#### Scenario: 版本更高自动发版

- **WHEN** master 推送触及 `packages/desktop/**` 且 package.json 版本高于仓库最新 release 版本
- **THEN** detect `should=true`，tag `desktop-v<version>` 建于该 commit，build 双腿并行构建，finalize 上传权威 latest.json

#### Scenario: 版本不高跳过构建

- **WHEN** package.json 版本不高（未升版 / 回退）且非 force 触发
- **THEN** detect `should=false`，build 与 finalize 均跳过（Actions 表现为 release skipped），不建 tag、不发版

#### Scenario: force 跳过版本比较

- **WHEN** `workflow_dispatch` 以 `force=true` 触发
- **THEN** 跳过版本比较按 package.json 版本强制发版；tag 已存在则跳过创建（补跑 / 重发同版本）

#### Scenario: tag 前移单点创建

- **WHEN** 一次发版中 tag 尚不存在
- **THEN** tag `desktop-v<version>` 在 detect 内创建并推送（build 双腿开始前已在远端）；双腿并行时无 tag 创建竞态

### Requirement: 双平台产物矩阵

build matrix SHALL 产出双平台应用：

- **windows-latest**：`--bundles nsis`，产物 `*_x64-setup.exe` + `.sig`（updater 签名工件）。
- **macos-latest**：`--bundles dmg`，产物 `*_aarch64.dmg`；aarch64（Apple Silicon 原生）SHALL 为唯一 mac 架构，MUST NOT 构建 universal / x86_64。

版本 SHALL 单一来源自 `packages/desktop/package.json`（`tauri.conf.json` `version: "../package.json"` + workflow 读 package.json 打 tag），双腿 SHALL 自动同版本（matrix 单版本源，无独立 mac 版本）。`tauri.conf.json` 的 `bundle.targets: "all"` SHALL 保持（仅影响本地构建，CI 经 `--bundles` args 覆盖）、`createUpdaterArtifacts: true` SHALL 保持。

#### Scenario: Windows 腿产物

- **WHEN** Windows 腿构建成功
- **THEN** release 含 `*_x64-setup.exe` 与 `.sig`，`latest.json` 的 `windows-x86_64` 条目由该腿产出（签名形态与现状一致）

#### Scenario: macOS 腿产物

- **WHEN** macOS 腿构建成功
- **THEN** release 含 `*_aarch64.dmg`，且 updater 工件（`.app.tar.gz` + `.sig`）随 `createUpdaterArtifacts` 自动产出；不产出 universal / x86_64 产物

#### Scenario: 双腿同版本

- **WHEN** 一次发版的双腿均成功
- **THEN** Windows 与 macOS 产物版本逐字一致，均等于 package.json 版本

### Requirement: latest.json 权威合并

`finalize`（ubuntu）SHALL 为 `latest.json` 的**唯一权威归属方**：合并双腿产出的 `platforms` 条目后上传权威版本，`releases/latest/download/latest.json` SHALL 同时含 `windows-x86_64` 与 `darwin-aarch64` 两条目。合并 SHALL：

- **幂等**：同版本条目覆盖而非重复（force 重发同版本不产生重复条目）；
- **容忍缺失平台**：某腿失败（如 mac 腿失败）时 SHALL 合并现存平台条目、照常上传，MUST NOT 因缺腿失败（首发组合空窗时 release 仅含 Windows 产物，Windows 条目 SHALL 仍在且形态不变）；
- **回归红线**：`windows-x86_64` 条目的签名与字段形态 SHALL 与单平台现状一致（Windows 更新链路不可坏）。

若实现期验证 tauri-action 对 matrix + updater 场景已内置 latest.json 合并，`finalize` SHALL 退化为「校验权威 latest.json 含双平台条目」（权威归属语义不变，仅实现载体不同）。

#### Scenario: 双腿成功合并双平台

- **WHEN** Windows 与 macOS 双腿均成功，finalize 运行
- **THEN** 上传的 `latest.json` 含 `windows-x86_64` 与 `darwin-aarch64` 两条目，版本一致

#### Scenario: 缺腿容忍

- **WHEN** mac 腿失败（或未产出），finalize 运行
- **THEN** `latest.json` 含现存平台（`windows-x86_64`）条目并照常上传，不报错；Windows 条目签名与形态不变

#### Scenario: 重发幂等

- **WHEN** force 重发同版本（双腿再次产出同版本条目），finalize 运行
- **THEN** `latest.json` 每平台恰一条目（同版本覆盖），无重复条目

### Requirement: 更新工件与签名

更新链路签名 SHALL 保持：Windows 腿以 `TAURI_SIGNING_PRIVATE_KEY`（空密码，`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 定义为空）对 NSIS 安装包做 minisign 签名（pubkey 编译进应用，`tauri.conf.json` `plugins.updater.pubkey` 不变）。macOS 腿 SHALL NOT 配置任何 `APPLE_*` 签名环境变量，也 MUST NOT 引入 `APPLE_CERTIFICATE` / `APPLE_ID` / `APPLE_API_KEY` 等 Apple 开发者账号 secret：mac 版无 Apple Developer ID 签名与公证。macOS 侧的代码签名 SHALL 为 ad-hoc：`tauri.conf.json` 的 `bundle.macOS.signingIdentity` SHALL 为 `"-"`、`bundle.macOS.hardenedRuntime` SHALL 为 `false`（ad-hoc 签名下不启用 hardened runtime）；tauri-bundler 以该身份对 `.app` 整包执行 `codesign`（产出 `_CodeSignature/CodeResources`，签名标识与 bundle id 对齐），MUST NOT 仅依赖主二进制自带的链接器 ad-hoc 签名；dmg 本身不打签名（tauri-bundler 跳过 `-` 身份的自签）。mac updater 工件（`.app.tar.gz` + `.sig`）SHALL 照常产出。

#### Scenario: Windows 签名不变

- **WHEN** Windows 腿构建
- **THEN** 以 `TAURI_SIGNING_PRIVATE_KEY` 签名，`latest.json` 的 `windows-x86_64` 条目 signature 由同一 pubkey 校验通过（与现状同形态）

#### Scenario: mac ad-hoc 整包签名产出

- **WHEN** macOS 腿在无任何 `APPLE_*` env 下构建
- **THEN** `.app` 经 `signingIdentity: "-"` 整包 codesign（`Contents/_CodeSignature/CodeResources` 在场、`codesign -dv` 显示 adhoc 且 identifier 为 `dev.wps.dev-team`）；dmg 与 updater 工件（`.app.tar.gz` + `.sig`）产出；不引入 `APPLE_*` secrets

### Requirement: 图标成套

`src-tauri/icons/` SHALL 含 Windows 与 macOS 打包所需全套图标：`icon.ico`、`icon.icns` 与多尺寸 `png`。图标 SHALL 自程序生成的纯色 1024×1024 PNG 源经 `pnpm tauri icon` 生成（无原始设计稿的落位手段；后续有设计稿仅替换源图重跑）。`tauri.conf.json` 的 `bundle.icon` SHALL 列出 ico / icns / png 全套（MUST NOT 仅剩 `icon.ico`）。

#### Scenario: 全套图标落位

- **WHEN** 检查 `src-tauri/icons/` 与 `tauri.conf.json`
- **THEN** 目录含 `icon.ico` / `icon.icns` 与多尺寸 png；`bundle.icon` 列出 icns 与 png（ico 保留），dmg/app 打包时 icns 生效

#### Scenario: 源图可再生成

- **WHEN** 以纯色源 PNG 重跑 `pnpm tauri icon`
- **THEN** 生成的全套图标与已检入的一致（确定性）；后续替换源图仅需重跑该命令

### Requirement: RELEASE.md 双平台文档

RELEASE.md SHALL 更新为双平台分发说明：mac 首次安装 SHALL 记录 Gatekeeper 对 ad-hoc 签名（无 Developer ID、未公证）的放行步骤——macOS 15 之前右键打开，macOS 15 (Sequoia) 起走「系统设置 → 隐私与安全性 → 仍要打开」，并记录「已损坏」弹窗的 `xattr -cr` 处置；mac 权威升级路径 SHALL 为手动下载 dmg（updater 尽力而为、不承诺自动更新）。Windows 更新链路说明（minisign 校验 / NSIS `/UPDATE` 静默安装 / 密钥管理）SHALL 保持。

#### Scenario: mac 安装与升级说明在案

- **WHEN** 查阅 RELEASE.md
- **THEN** 含 mac 首次安装的 Gatekeeper 放行说明（含 macOS 15 系统设置路径与「已损坏」的 `xattr -cr` 处置）与手动升级路径；Windows 更新链路说明未丢失

### Requirement: 版本交付

本变更 SHALL 将 `packages/desktop/package.json` 的 `version` 由 `0.4.29` 升级为 `0.4.30`（`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动）。

#### Scenario: 版本号升级

- **WHEN** 本变更实现完成
- **THEN** `packages/desktop/package.json` version 为 0.4.30，`src-tauri/Cargo.toml` 版本不随动

### Requirement: 版本交付纪律

仓库只有 `packages/desktop` 一个可分发包，版本交付 SHALL 按单包纪律执行，MUST NOT 存在第二个包的 bump / rebuild 步骤：

- 每次桌面源码变更 SHALL 在同一变更内把 `packages/desktop/package.json` 的 patch 版本 +1；
- `src-tauri/tauri.conf.json` 的 `version` SHALL 维持对 `../package.json` 的引用（自动跟随），MUST NOT 手写固定版本；
- `src-tauri/Cargo.toml` 的版本 MUST NOT 随包版本 bump 而动（crate 版本线独立）；
- 发版 SHALL 经 `.github/workflows/desktop-release.yml` 的 detect（版本比较 → `should` → tag）→ build matrix → finalize 链闭合；不 bump 版本时 `should=false` 自动跳过，MUST NOT 手工造 tag。

#### Scenario: 单包 bump 一步到位

- **WHEN** 某变更改动了 `packages/desktop` 的源码或资产
- **THEN** 该变更内 `packages/desktop/package.json` patch 版本 +1，`tauri.conf.json` 仍引用 `../package.json`，`src-tauri/Cargo.toml` 版本不变
- **AND** 仓库内无第二份需同步 bump 或重建的产物

#### Scenario: 本变更的版本实例

- **WHEN** 本变更（退役仓库内插件层）实现完成
- **THEN** `packages/desktop/package.json` 由 `0.5.30` 升级为 `0.5.31`，`src-tauri/Cargo.toml` 版本不随动

#### Scenario: 不 bump 即不触发发版

- **WHEN** 变更只动文档 / 语料等不影响包版本的内容且未 bump 版本
- **THEN** `desktop-release.yml` 的 detect 判定 `should=false` 并跳过 build / finalize（无 tag、无发布）

### Requirement: CI 构建恒生产模式（不经 pnpm 脚本）

desktop 发版流水线的 build matrix SHALL 恒产**生产模式**产物，且该性质 MUST NOT 依赖任何脚本默认值：

- build 腿 SHALL 经 tauri-action 直接驱动 tauri CLI（`tauri build`，`args` 仅 `--bundles …`），MUST NOT 改为调用 `pnpm build` / `pnpm run build` / 任何仓内 npm 脚本——`packages/desktop/package.json` 的 `build` 已倒置为 **dev**（`--debug --no-bundle`），改走脚本会让 CI 悄悄产出 dev 构建；
- workflow MUST NOT 出现 `--debug`、`--no-bundle`、`CARGO_TARGET_DIR`、`DEV_TEAM_DATA_ROOT` 任何一项（dev 侧参数与验收用环境变量 MUST NOT 进入发版链路）；
- CI 产物 SHALL 落 prod 侧全部取值：cargo release profile、单实例插件注册、数据根 `<home>/.dev-team`、`--self-check` 不可用（prod 侧拒绝）；判别源与取值的定义见 desktop-build-modes「构建模式判别源单点」与「数据根三分优先级与路径校验」；
- `build.beforeBuildCommand` SHALL 保持 `pnpm client:build`（仅前端构建），MUST NOT 被替换为含 server 构建的整链脚本；
- 发版侧的签名前置（`TAURI_SIGNING_PRIVATE_KEY` + 空密码）MUST NOT 因本变更松动——`--debug --no-bundle` 免私钥的便利**只属本地 dev 构建**。

#### Scenario: CI 产物落生产侧

- **WHEN** 一次发版由 build matrix 双腿构建完成并安装产物
- **THEN** 产物为 release profile、单实例注册生效、数据根为 `<home>/.dev-team`；带 `--self-check` 启动会被拒绝（退出码 2），不出现 `DEV` 徽标

#### Scenario: 脚本默认值不得渗入 CI

- **WHEN** 审阅 `.github/workflows/desktop-release.yml` 的 build 腿
- **THEN** 构建入口为 tauri-action（未改为 `pnpm build`），`args` 无 `--debug` / `--no-bundle`，env 段无 `CARGO_TARGET_DIR` / `DEV_TEAM_DATA_ROOT`

#### Scenario: 签名前置不削弱

- **WHEN** Windows 腿构建（私钥 secret 未配置或失效）
- **THEN** 构建如现状失败；配齐私钥后产出带签名的 NSIS 安装包与 `.sig`（与既有更新链路同形态）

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

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.github/workflows/desktop-release.yml` | 发版流水线载体 | detect（版本比较 + tag 前移）→ build matrix（win nsis / mac dmg）→ finalize（latest.json 权威合并）；单 workflow 闭合；`permissions: contents: write` 与 `concurrency: group desktop-release` 保持；不 bump 版本时自动跳过；`packages/desktop/**` 内新增非源码资产（如 `crates/core/config/config.schema.json`）只影响 detect 输入面，不改流水线语义 |
| `detect` job | 版本 gate + tag 创建 | 读 package.json 版本 → 与 `releases/latest` tag 比对（`desktop-v` 前缀剥离 + 格式过滤）→ `should`；`force` 跳过比较；tag 已存在跳过创建 |
| `build` job（matrix） | 双平台产物 | `windows-latest --bundles nsis` / `macos-latest --bundles dmg`；tauri-action `tagName` / `releaseName` / `projectPath` 语义不变；签名 env 按腿分流 |
| `finalize` job | latest.json 权威归属 | 合并双腿 `platforms`（幂等覆盖 / 容忍缺腿）→ 上传权威版本；tauri-action 内置合并时退化为校验 |
| `packages/desktop/package.json` | 唯一版本权威 | patch +1 纪律；本变更实例 `0.5.30 → 0.5.31` |
| `src-tauri/tauri.conf.json` | 打包配置 | `bundle.icon` 补 icns/png；`version` 恒为 `../package.json` 引用（MUST NOT 手写固定值）；`targets` / `createUpdaterArtifacts` / `plugins.updater` 不变 |
| `src-tauri/Cargo.toml` | crate 版本线 | 不随包版本 bump 而动 |
| `src-tauri/icons/` | 图标资产 | 纯色源 PNG → `pnpm tauri icon` 生成 ico/icns/png 全套 |
| `RELEASE.md` | 双平台发版文档 | mac 右键打开 + 手动升级路径；Windows 更新链路说明保持 |
| `.github/workflows/desktop-release.yml`（build matrix） | 发版构建模式（本变更新增） | 经 tauri-action 直调 `tauri build`；`args` 仅 bundles 项；零 `pnpm build`、零 dev 侧参数、零 `DEV_TEAM_DATA_ROOT`；本变更对该文件零改动 |
| `packages/desktop/package.json`（`build:prod` / `server:build`） | 生产构建脚本入口（本变更新增） | 生产构建的唯一脚本入口（bundle + 签名 + release profile）；CI 不消费但与之同语义，避免两条产线口径分叉 |

### 模块增量：WPS 应用凭证构建期注入（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.NotifyChannel` | `packages/desktop/src-tauri/crates/infra/notify-channel/src/credentials.rs` | 唯一读构建环境的两枚常量（`option_env!`）；CI 注入的消费方；未注入即「未内置」 |

#### CI / 脚本

| 项 | 变化 | 描述 |
|---|---|---|
| `.github/workflows/desktop-release.yml`（build job） | 改 | env 段加 `WPS365_CLIENT_ID` / `WPS365_CLIENT_SECRET`（GitHub Actions secrets）+ 缺 secret 即失败的守卫步；不 echo env 值；生产模式约束不变 |
| `packages/desktop/package.json` | 改 | 版本权威：本变更实例 `0.8.23 → 0.8.24` |
