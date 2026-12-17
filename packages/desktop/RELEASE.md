# Desktop 发版与自动更新

发版链路:`tauri build` 产出带签名的安装包 → master 推送且 package.json
版本高于仓库最新 release 的版本时,GitHub Actions
(`.github/workflows/desktop-release.yml`)自动打 tag(三段:detect 建 tag →
build matrix 双平台并行构建 → finalize 合并 `latest.json` 后上传权威版本)并由
tauri-action 发布到
[fisher-89/agent-plugins](https://github.com/fisher-89/agent-plugins) 的 Releases →
已安装的 Windows 应用启动时拉取 `releases/latest/download/latest.json` 比对版本 →
顶栏出现「更新到 vX.Y.Z」→ 点击下载(带进度)→ NSIS 安装器静默安装并自动重启。

分发两个平台:

- **Windows**:安装版,自动更新链路完整(见上)。
- **macOS**(Apple Silicon / aarch64):手动安装 dmg;升级的权威路径是手动下载新版
  dmg,应用内更新「尽力而为、不承诺」(见「macOS 安装与升级」)。

两个平台共用一份版本号(权威是 `packages/desktop/package.json`)与一把 minisign
更新签名密钥:Tauri updater 内置的 minisign 签名校验不可关闭,使用下方本地密钥对。
macOS 侧不配置任何 Apple 签名(`APPLE_*`)secret——无 Apple 开发者账号,不做 Apple
Developer ID 签名与公证。为避开 Gatekeeper 对「未封签 bundle」误报「已损坏」,
`tauri.conf.json` 配置 `bundle.macOS.signingIdentity: "-"`(ad-hoc 身份,无证书、
无 `APPLE_*` secret),由 tauri-bundler 对 `.app` 整包执行 `codesign`(生成
`_CodeSignature/CodeResources`,签名标识与 bundle id 对齐);`hardenedRuntime: false`
(ad-hoc 签名下不启用)。dmg 本身不做签名(tauri-bundler 跳过 `-` 身份的自签)。
系统因此把安装包识别为「未验证开发者」而非「已损坏」,首次打开需按「macOS 安装
与升级」放行。

## 一次性准备(已完成则跳过)

1. 生成签名密钥对(密码为空):

   ```powershell
   pnpm -C packages/desktop exec tauri signer generate -w "$env:USERPROFILE\.tauri\desktop-terminal.key" --ci
   ```

2. 公钥已写入 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`。
3. 在 GitHub 仓库 **Settings → Secrets and variables → Actions** 添加
   `TAURI_SIGNING_PRIVATE_KEY` = 私钥文件(`~/.tauri/desktop-terminal.key`)的完整内容。

   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` **无需创建**:密钥密码为空,而 GitHub
   secret 不接受空串;workflow 引用未定义 secret 会解析为空字符串,env 变量以
   「已定义、值为空」传给 tauri CLI,即等价于显式空密码(本地已验证不触发密码
   提示)。若将来换成带密码的密钥,再创建该 secret 即可,workflow 无需改动。

   Windows 与 macOS 双腿都用这把密钥签名各自平台的 updater 工件(NSIS 安装包 /
   `.app.tar.gz`),不额外配置 Apple 签名相关 secret。

> **私钥必须离机备份。** 公钥编译进应用,私钥丢失后现有安装的更新通道即报废,
> 只能发新安装包重建。密码同样遗失则密钥作废。

## 本地构建须知

本地构建按**构建模式**拆两档,默认档不再是生产档:

### 档① `build` —— dev 构建(默认,零配置)

```powershell
pnpm -C packages/desktop run build
```

- 等价 `tauri build --debug --no-bundle`:debug profile + 前端资源内嵌 ⇒ 产物
  `src-tauri/target/dev-build/debug/dev-team.exe` 可**脱离 dev server 双击运行**;
- **不需要任何签名环境变量**(不打包 ⇒ `createUpdaterArtifacts` 与私钥前置都不
  参与),也不产出安装包;
- 隔离的 cargo target 目录(`src-tauri/target/dev-build`)与 `tauri dev` 的
  `src-tauri/target/debug` 分开,两者互不因 feature 翻转触发全量重编译;
- 运行期 `mode=dev`:数据根落 `<home>/.dev-team/dev`(与已装生产版的
  `<home>/.dev-team` 数据互不可见),不注册单实例(可与已装生产版同时运行),
  顶栏带 `DEV` 徽标(悬停显示数据根),且**不检查更新**;
- 数据根可用 `DEV_TEAM_DATA_ROOT` 覆盖(绝对路径;不得等于 / 位于
  `<home>/.dev-team` 之上,否则硬失败并双写 `<home>/.dev-team/logs/boot-error.log`);
- 自检入口(零窗口,agent 验收用):

  ```powershell
  $env:DEV_TEAM_DATA_ROOT = "$env:USERPROFILE\dev-team-data\accept-1"
  & packages/desktop/src-tauri/target/dev-build/debug/dev-team.exe --self-check
  ```

  逐行 `key=value`(`mode` / `home` / `data_root` / `data_root_source` /
  `global_db` / `global_db_open` / `workspaces_dir` / `workspaces_dir_exists` /
  `workspace_count` / `models`),退出码即结论:0 全通、1 库或数据根失败(附
  `error=`)、2 用法或环境非法。

  > **验收红线**:脚本 / agent 起 desktop 做验收必须显式设**独立**的
  > `DEV_TEAM_DATA_ROOT`,不要复用人工 dev 根——第二个进程会在 redb 文件锁上
  > fail fast,形似应用故障的假红。

### 档② `build:prod` —— 生产构建(发版同款)

```powershell
pnpm -C packages/desktop run build:prod
```

`tauri.conf.json` 配置 `createUpdaterArtifacts` + `pubkey` 后,生产构建**必须**先设
两个签名环境变量:缺私钥构建直接报错;只设私钥不设密码变量,CLI 会在打包完成后卡在
`Decrypting updater signing key, expect a prompt for password` 等 stdin 输入(密钥
密码为空也要显式设空):

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\desktop-terminal.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
pnpm -C packages/desktop run build:prod
```

(`tauri dev` 不打包,不受影响。在 mac 上本地打包同理,只是 `$env:` 换成 `export`。
私钥前置**只约束档②**:档① 免私钥。CI 不消费这两个脚本,它恒走裸 `tauri build`,
故发版产物恒为生产档。)

## 每次发版

1. 改版本号——权威是 `package.json` 的 `version`(`tauri.conf.json` 以
   `"version": "../package.json"` 引用;`src-tauri/Cargo.toml` 的版本是 crate
   自身版本,与应用版本无关)。双腿都读这份版本,自动同版本。
2. commit 后 `git push origin master` 即可:workflow 触发时读取 package.json 版本,
   经 GitHub API 与仓库最新 release 的版本比对,更高则在该 commit 上自动
   创建 tag,双腿(Windows / macOS)并行构建,finalize 合并双平台 `latest.json`;
   不高(未升版/回退)则 build 与 finalize 都跳过,Actions 里表现为 detect 通过、
   build/finalize skipped。
3. 补跑/重发同版本:Actions → desktop-release → Run workflow,勾选 `force`
   (跳过版本比较;tag 已存在时自动跳过创建)。

   > **绝不 `git push --tags`**:本地仓库带有 276 个内部 gitlab(kso)历史遗留 tag,
   > 全量推送会污染 GitHub 仓库。workflow 不监听 tag 推送,手动打 tag 无发版效果,
   > 重发一律走上面的 force 入口。

4. Actions 跑完后核对 release 产物:
   - `dev-team_X.Y.Z_x64-setup.exe`(Windows NSIS 安装包)+ `.sig`(签名)
   - `dev-team_X.Y.Z_aarch64.dmg`(macOS 安装包)
   - `dev-team_aarch64.app.tar.gz`(macOS updater 工件)+ `.sig`(签名)
   - `latest.json`(`version` 为 X.Y.Z、`platforms` 含 `windows-x86_64` 与
     `darwin-aarch64`)

   mac 腿失败时不会有后两项里的 mac 产物,`latest.json` 只含 `windows-x86_64`
   (finalize 容忍缺腿,Windows 更新链路照常)。

## macOS 安装与升级

- **首次安装**:从 Releases 下载 `dev-team_X.Y.Z_aarch64.dmg` → 打开并把 App
  拖进「应用程序」→ 双击启动会被 Gatekeeper 拦下(`signingIdentity: "-"` 的
  ad-hoc 签名不是 Developer ID,未经 Apple 公证,提示「无法验证开发者」/
  「Apple 无法检查其是否包含恶意软件」)→ 放行:macOS 15 之前可在访达中
  **右键 App 图标 → 「打开」→ 再点「打开」**;macOS 15 (Sequoia) 起右键「打开」
  不再提供绕过路径,改到 **系统设置 → 隐私与安全性 → 底部「已阻止
  dev-team」→ 「仍要打开」**。放行一次后即可双击启动。
  若弹窗显示「dev-team 已损坏,你应该将它移到废纸篓」而非「未验证开发者」,
  通常是安装包仍带隔离属性或系统缓存了旧版未封签状态,执行
  `xattr -cr /Applications/dev-team.app` 后重开即可。
  原因:团队无 Apple 开发者账号,mac 版不做 Developer ID 签名与公证——这是预期
  行为,不是构建故障。
- **升级**:权威路径 = 手动下载新版 dmg,退出应用后覆盖安装。
  应用内更新对 mac 是「尽力而为、不承诺」:启动检查若有新版本会显示入口,但 mac
  更新路径未纳入验收,失败静默;不要把应用内更新当作 mac 的升级依据。
- 仅构 aarch64(Apple Silicon);不产 universal / x86_64 产物。

## 约束与已知行为

- **本仓库只能发 desktop release**:`releases/latest/download/latest.json` 端点跟随
  仓库最新非 draft、非 prerelease 的 release。若发布任何不带 `latest.json` 的其他
  release,已安装应用的更新检查会静默失败(hook 设计为启动期失败不报错)。
- workflow 双腿各固定 bundle:Windows 腿 `--bundles nsis`,mac 腿
  `--bundles app,dmg`(mac 的 `app` 目标是 updater 工件 `.app.tar.gz` + `.sig` 的
  产出前提,`dmg` 是安装包);conf 里 `targets: "all"` 只影响本地构建,CI 只打这两类,
  保证 `latest.json` 的平台条目确定。
- `latest.json` 的权威归属是 `finalize` job:它合并双腿产物后
  `gh release upload --clobber` 覆盖双腿各自上传的同名资产(否则后结束的腿会把另一
  平台条目覆盖掉)。合并幂等(同版本条目覆盖、不重复)、容忍缺腿,`windows-x86_64`
  条目由 Windows 腿逐字提供。
- 更新交互(Windows):启动后台检查(失败静默),有新版本才在顶栏显示入口;下载完成后
  NSIS 安装器以 `/UPDATE` 静默安装并自动重启应用,无「重启生效」按钮。
- dev 构建按 `app_environment` 的 `mode` 判据不检查更新(dev 构建不会去查生产
  release,`tauri dev` 同理),更新路径只有安装版能走到。
- **验收专用红线**:脚本 / agent 起 desktop 做验收 MUST 显式设独立的
  `DEV_TEAM_DATA_ROOT`,MUST NOT 复用人工 dev 根(第二个进程会在 redb 文件锁上
  fail fast,形似应用故障的假红)。
- 首次从网页下载安装会有 SmartScreen 警告(Windows,无 Authenticode 的预期行为);
  mac 侧对应的是上面的 Gatekeeper 放行(ad-hoc 签名,无 Developer ID)。应用内自动
  更新不经过浏览器,无此提示。
- 密钥生成与 secrets 配置详见上节;私钥遗失 = 更新通道报废。
