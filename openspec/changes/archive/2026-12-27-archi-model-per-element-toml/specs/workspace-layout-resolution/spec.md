# workspace-layout-resolution（delta）

## MODIFIED Requirements

### Requirement: 架构域路径派生（archi_dir 族）

foundation crate SHALL 提供架构域的路径派生与判定函数（纯路径推导、零文件系统访问，对不存在的 root 亦正常返回）：

```
archi_dir(root)            → <root>/.dev-team/architecture  （架构域顶层单点，与域根分树）
archi_models_dir(root)     → <archi_dir>/models            （模型声明 + 契约资产目录单点）
archi_decisions_dir(root)  → <archi_dir>/decisions
archi_config_path(root)    → <archi_dir>/config.json      （架构域看护配置单点）
is_archi_rel_path(rel)     → rel 是否落在 <archi_dir> 之内（repo 相对路径判定）
```

- 全部路径组件 SHALL 取自 layout/mod.rs 的目录名常量组，MUST NOT 行内字面量；架构域顶层段（`.dev-team`）与 `architecture` 段 SHALL 只由 `archi_dir` 单点持有，其余各项（含 `archi_config_path`）全从它派生。
- `is_archi_rel_path` SHALL 接受 `/` 分隔的 repo 相对路径，MUST 同时对 `\` 分隔形态归一后判定（Windows 来源清单），并明确区分祖先判定（`.dev-team/architecture` 与 `.dev-team/architecture/models/x.toml` 均命中，`openspec/architecture/...` 与 `.dev-team/archived/...` 不命中）。
- 该判定函数 SHALL 为归档冲突分流（`desktop-change-archive`「worktree 提交与主仓合入」）的唯一合法判据——core 侧 MUST NOT 出现 `architecture` 字面量比较。
- **`archi_config_path`**：`archi_config_path(root)` → `<archi_dir>/config.json`，SHALL 从 `archi_dir` 派生（`architecture` 段与 `config.json` 文件名均取自 layout 常量组，`config.json` 文件名常量沿用既有 `CONFIG_FILE_NAME`）。它 SHALL 是架构域看护配置（`ignore` 按检查项屏蔽 / 扫描排除 glob，见 `desktop-archi-drift`「架构域看护配置」）的**唯一合法定位函数**。工作区配置仍只经 `config_path(root)`。
- **`archi_graph_*` 整族退役（本变更）**：`archi_graph_dir(root)` / `archi_graph_model_dir(root)` 及其 `_rel_dir` 两兄弟（`archi_graph_rel_dir` / `archi_graph_model_rel_dir`）与段名常量 `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` SHALL 全部删除，产品 `.rs`（`*_test.rs` 除）与 `foundation/src/lib.i.rs` 契约条目零命中。**模型声明目录改取既有 `archi_models_dir`**（语义扩容为「模型声明 + 契约资产同目录」——`<FQN 段链去叶段>/<叶段>.toml` 与 `<叶段>.md` 伴生）；模型解析面（`core/archi` 的 `parse_dir` / 漂移面 / 结构 diff 存在判据）与骨架派生族 MUST NOT 行内拼 `graph` / `model` 段。
- **`api` 段一族已退役**：`API_DIR_NAME` / `archi_api_dir(root)` / `archi_api_rel_dir()` SHALL 全部删除，产品 `.rs`（`*_test.rs` 除）内零命中。**模型文件地址不新增目录级派生**——元素 toml 地址归 `api::paths::element_path`（`core/archi` 契约面，文档路径 `contract_path` 的同款单点）。
- 本族函数的落地 SHALL 在 `desktop-crate-layout` 的依赖与消费者登记中同步在案（`archi` crate 为路径派生函数的消费者；`archi_config_path` 的消费者亦在案）。

#### Scenario: 路径派生正确且同源

- **WHEN** 以某 workspace 根分别调用三个派生函数
- **THEN** 结果依次为 `<root>/.dev-team/architecture`、`.../architecture/models`、`.../architecture/decisions`；三者共享同一 `architecture` 段来源（改名只动常量组）
- **AND** 架构域根不以 `openspec` 域根为前缀（两树分居，常量组零复用）

#### Scenario: 相对路径判定正负样本

- **WHEN** 分别以 `.dev-team/architecture/models/02-auth.toml`、`.dev-team/architecture`、`.dev-team\architecture\models\x.toml`、`openspec/changes/x/specs/y.md`、`openspec/architecture/models/x.toml` 调用 `is_archi_rel_path`
- **THEN** 前三者命中（含反斜杠归一），后两者不命中（旧落点已与架构域分树）

#### Scenario: 纯推导无 IO 且配置路径单点

- **WHEN** 以不存在的 root 调用本族派生函数，并审查 `crates/core/archi` 的配置读取面 / 契约面与产品源码字面量
- **THEN** 路径照常返回、无文件系统访问；`archi_config_path(root)` 为 `<root>/.dev-team/architecture/config.json`；源码无行内 `config.json` / `models` 段拼接（唯一触点仍是 `foundation/src/layout/mod.rs`）

#### Scenario: 与工作区配置路径互不遮蔽

- **WHEN** 以同一 root 分别调用 `config_path(root)` 与 `archi_config_path(root)`
- **THEN** 前者为 `<root>/.dev-team/config.json`、后者为 `<root>/.dev-team/architecture/config.json`，两路径无前缀关系；`Layout` 三字段与 `resolve` 语义零变化

#### Scenario: graph 族退役而 models 单点为模型与契约共用

- **WHEN** 审查 `foundation::layout` 的公开面与产品源码
- **THEN** `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` / `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 零命中（含 `lib.i.rs` 契约条目）；模型目录 == `archi_models_dir(root)`、契约资产目录 == `archi_models_dir(root)`（同值同函数）；`archi_models_dir` / `archi_models_rel_dir` 的返回值逐字不变

### Requirement: 架构域 repo 相对路径派生（会话知识用）

foundation crate SHALL 提供架构域的 **repo 相对路径**派生函数（与服务绝对路径族并列，纯路径推导、零文件系统访问）：

```
archi_rel_dir()          → 架构域根的 repo 相对路径（`/` 分隔）
archi_models_rel_dir()   → <archi_rel_dir>/models          （模型 + 契约资产目录）
archi_decisions_rel_dir()→ <archi_rel_dir>/decisions
```

- 全部函数 SHALL 从 `archi_rel_dir()` 派生（段名常量与服务族共用），MUST NOT 行内字面量、MUST NOT 拼接绝对路径。
- 消费者 SHALL 限于**两处**：架构会话知识文本（`desktop-archi-agent`「架构会话的系统知识注入」——`<archi_models_rel_dir>` 一处方位）与 `desktop-crate-layout` 的段名纪律登记；另加锁面 glob 派生（`desktop-write-protection`「会话级写入禁区（相位锁）」的一条 `**/{archi_models_rel_dir}/**` 规则）与 preclose `touched` 单前缀。
- **`archi_graph_rel_dir` / `archi_graph_model_rel_dir` 随 `graph/` 整族退役删除**（产品 `.rs` 与 `lib.i.rs` 契约条目零命中）；本族不再派生 `graph/model` 方位。
- 本族 MUST NOT 在产品源码被用作「读盘路径」——它们是呈现用的相对串；绝对路径一律走服务族。
- 新增段名 MUST 同时补进服务族与相对族（两族同源）；本变更为**删除**段名（零新增）。

#### Scenario: 相对串与服务族逐段一致

- **WHEN** 以同一 root 分别取 `archi_rel_dir()` / `archi_models_rel_dir()` / `archi_decisions_rel_dir()` 与对应服务族返回值
- **THEN** 相对串逐段等于服务族路径剥掉 root 前缀后的形态（`/` 分隔、无前导 `./`）；`archi_rel_dir()` 以 `.dev-team/architecture` 结尾

#### Scenario: 三函数同源且前缀一致

- **WHEN** 分别调用 `archi_rel_dir()` / `archi_models_rel_dir()` / `archi_decisions_rel_dir()`
- **THEN** 结果依次为架构域根、`<根>/models`、`<根>/decisions`（后两者以第一者为前缀），全部 `/` 分隔、零反斜杠、零前导 `./`

#### Scenario: 消费者与零 graph 串

- **WHEN** 审查 `<archi_models_rel_dir>` / `archi_graph_rel_dir` 在产品源码内的消费点
- **THEN** `archi_graph_rel_dir` / `archi_graph_model_rel_dir` 零命中；`<archi_models_rel_dir>` 消费者为知识文本（一处方位）、锁面 glob 派生、preclose `touched`、crate-layout 段名登记；`INDEX.toml` 形态拼接零命中

#### Scenario: 纯推导零 IO

- **WHEN** 在无盘面的进程内调用本族全部函数
- **THEN** 均返回确定的相对串、零 panic、零文件系统访问

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/foundation/src/layout/mod.rs` | 路径派生（退役一族人） | 删 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` 与 `GRAPH_DIR_NAME` / `MODEL_DIR_NAME`；`archi_models_dir` / `archi_models_rel_dir` 返回值不变、语义扩容为「模型 + 契约同目录」 |
| `crates/core/foundation/src/lib.i.rs` | 布局协议 | 4 条 `archi_graph_*` 契约条目删；其余派生条目零改 |
| `crates/core/foundation/src/layout/mod_test.rs` | 测试面 | `archi_graph_*` 断言删；`archi_models_*` 断言逐字保留 |

### API: 派生面（净删四个 + 两常量）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_graph_dir` / `archi_graph_model_dir` / `*_rel_dir` | 删除 | `graph/` 整族退役；产品源码与协议条目零命中 |
| `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` | 删除 | 段名常量随族退役 |
| `archi_models_dir` / `archi_models_rel_dir` | 零签名改动 | 返回值逐字不变；语义扩容为模型声明 + 契约资产同目录 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| `archi_dir` / `archi_decisions_dir` / `archi_config_path` / `is_archi_rel_path` / `archi_rel_dir` / `archi_decisions_rel_dir` | 零改动 |
| 产品源码的路径字面量隔离纪律 | 逐字不变（唯一触点是 `foundation/src/layout/mod.rs`） |
