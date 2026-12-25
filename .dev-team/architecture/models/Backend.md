# Backend

## 职能

Rust 后端工作区的包根：`packages/desktop/src-tauri` 既是 tauri 壳包（`dev-team`，含 `src/main.rs` 二进制入口与 `src/lib.rs` 库入口），也是 cargo workspace 根。它本身不承载域逻辑——存在的意义是把后端切成单向依赖的若干层：`Core`（领域引擎）、`Infra`（基础设施适配）、`Shell`（Tauri 命令面与装配）、`Tools`（生成工具）各自是独立 crate，由本包统一管成员清单与依赖版本。

## 环境背景

- **依赖方向单向**：`infra → core`，绝不反向；`core` / `infra` 一律禁 Tauri，Tauri 只属于壳（`Shell`）。
- **构建**：`cargo` workspace 根；`[workspace] members` 枚举全部 crate（`crates/core/*`、`crates/infra/*`、`crates/tools/*`）。`src-tauri/Cargo.toml` 保留自己的版本行，不随 `packages/desktop/package.json` 的版本 bump 走。
- **不归它管**：前端 `Desktop` 的来源与构建；各 crate 的领域职责归各自元素；命令词表归 `Shell`；跨 crate 的工作区路径派生归 `Core.Foundation`。

## 模块内共识

- **未认领文件兜底**：除 `Shell`（`src/`）与各 crate 目录外，`src-tauri/` 下剩余文件（`build.rs`、`Cargo.toml`、`tauri.conf.json`、`capabilities/`、`crates/tools/specta-zod-patched` 等）由本包根承接。
- **不做 API 承诺**：本包是 workspace 容器与二进制宿主，没有对外库 API；壳的库入口在同级 `Shell` 元素。
- **配置 schema 手维护**：`crates/core/config/config.schema.json` 是静态镜像（编辑器经原始 URL 消费，不打包），增删 `KNOWN_KEYS` 或 `TestFramework` 变体须同提交同步；一致性测试双向守护。

## 特殊场景

- **`--self-check` 参数** → dev 构建走零窗口自检；prod 构建显式拒绝并 exit 2（MUST NOT 用 `#[cfg]` 把拒绝分支整块删掉）。
- **版本 bump**：桌面源码改动只 bump `packages/desktop/package.json` 的 patch；`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` 不跟随。
