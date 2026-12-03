# workspace-layout-resolution Specification（delta: archi-model-path-entry）

## Purpose

`graph/` 目录的语义随 `INDEX.toml` 删除收窄：它只住模型声明子目录（`model/`），不再承担「契约索引落点」。`archi_graph_dir` / `archi_graph_rel_dir` 两个派生函数**保留**（`model/` 仍从它们派生），但其「索引唯一定位函数」的论证作废；repo 相对路径族的消费者由三处收为两处。

## MODIFIED Requirements

### Requirement: 架构域路径派生（archi_dir 族）

foundation crate SHALL 提供架构域的路径派生与判定函数（纯路径推导、零文件系统访问，对不存在的 root 亦正常返回）：

```
archi_dir(root)            → <root>/.dev-team/architecture  （架构域顶层单点，与域根分树）
archi_models_dir(root)     → <archi_dir>/models            （契约资产目录单点）
archi_decisions_dir(root)  → <archi_dir>/decisions
archi_graph_dir(root)      → <archi_dir>/graph             （模型声明目录的父级单点）
archi_graph_model_dir(root)→ <archi_graph_dir>/model       （模型声明目录单点）
archi_config_path(root)    → <archi_dir>/config.json      （架构域看护配置单点）
is_archi_rel_path(rel)     → rel 是否落在 <archi_dir> 之内（repo 相对路径判定）
```

- 全部路径组件 SHALL 取自 layout/mod.rs 的目录名常量组，MUST NOT 行内字面量；架构域顶层段（`.dev-team`）与 `architecture` 段 SHALL 只由 `archi_dir` 单点持有，其余各项（含 `archi_config_path` 与 `archi_graph_dir`）全从它派生。
- `is_archi_rel_path` SHALL 接受 `/` 分隔的 repo 相对路径，MUST 同时对 `\` 分隔形态归一后判定（Windows 来源清单），并明确区分祖先判定（`.dev-team/architecture` 与 `.dev-team/architecture/models/x.toml` 均命中，`openspec/architecture/...` 与 `.dev-team/archived/...` 不命中）。
- 该判定函数 SHALL 为归档冲突分流（`desktop-change-archive`「worktree 提交与主仓合入」）的唯一合法判据——core 侧 MUST NOT 出现 `architecture` 字面量比较。
- **`archi_config_path`**：`archi_config_path(root)` → `<archi_dir>/config.json`，SHALL 从 `archi_dir` 派生（`architecture` 段与 `config.json` 文件名均取自 layout 常量组，`config.json` 文件名常量沿用既有 `CONFIG_FILE_NAME`）。它 SHALL 是架构域看护配置（豁免元素对 / 扫描排除 glob / `pathRules` 开关，见 `desktop-archi-drift`「架构域看护配置」）的**唯一合法定位函数**。工作区配置仍只经 `config_path(root)`。
- **`archi_graph_dir`（本变更收窄）**：`archi_graph_dir(root)` → `<archi_dir>/graph`，SHALL 从 `archi_dir` 派生（`graph` 段取自 layout 常量组 `GRAPH_DIR_NAME`）。它 SHALL 是模型声明目录（`archi_graph_model_dir`）的**父级派生单点**——消费者（`crates/core/archi` 的契约面 / `crates/infra/archi` 的写盘单点）MUST NOT 行内拼 `graph` 段。**`INDEX.toml` 已删除**：本目录**只住 `model/` 一份**，MUST NOT 是任何索引文件的落点；原「契约索引唯一定位函数」的论证作废，MUST NOT 因「目录还在」而复活索引。
- **`archi_graph_model_dir`**：`archi_graph_model_dir(root)` → `<archi_graph_dir>/model`，SHALL 从 `archi_graph_dir` 派生（`model` 段取自 layout 常量组 `MODEL_DIR_NAME`）。它 SHALL 是模型声明 `NN-<域>.toml`（`repo-archi-model`「基线落位与模型文件划分」）的**唯一合法定位函数**——模型解析面（`core/archi` 的 `parse_dir` / 漂移面 / 结构 diff 存在判据）MUST NOT 行内拼 `model` 段。子目录形态（而非 `graph/` 一级平铺）保留：它让「`graph/` 一级只此一份解」与「任何 `.toml` 落地即被当模型解析」的边界保持单义。
- **`api` 段一族已退役**：`API_DIR_NAME` / `archi_api_dir(root)` / `archi_api_rel_dir()` SHALL 全部删除，产品 `.rs`（`*_test.rs` 除）内零命中。**契约资产目录不新增派生函数**——它 SHALL 直接取既有 `archi_models_dir(root)`；模型声明目录是另一个派生（`archi_graph_model_dir`）。
- 本族函数的落地 SHALL 在 `desktop-crate-layout` 的依赖与消费者登记中同步在案（`archi` crate 为路径派生函数的消费者；`archi_config_path` 与 `archi_graph_dir` 的消费者亦在案）。

#### Scenario: 路径派生正确且同源

- **WHEN** 以某 workspace 根分别调用三个派生函数
- **THEN** 结果依次为 `<root>/.dev-team/architecture`、`.../architecture/models`、`.../architecture/decisions`；三者共享同一 `architecture` 段来源（改名只动常量组）
- **AND** 架构域根不以 `openspec` 域根为前缀（两树分居，常量组零复用）

#### Scenario: 相对路径判定正负样本

- **WHEN** 分别以 `.dev-team/architecture/models/02-auth.toml`、`.dev-team/architecture`、`.dev-team\architecture\models\x.toml`、`openspec/changes/x/specs/y.md`、`openspec/architecture/models/x.toml` 调用 `is_archi_rel_path`
- **THEN** 前三者命中（含反斜杠归一），后两者不命中（旧落点已与架构域分树）

#### Scenario: 纯推导无 IO 且配置路径单点

- **WHEN** 以不存在的 root 调用五个派生函数，并审查 `crates/core/archi` 的配置读取面 / 契约面与产品源码字面量
- **THEN** 路径照常返回、无文件系统访问；`archi_config_path(root)` 为 `<root>/.dev-team/architecture/config.json`、`archi_graph_dir(root)` 为 `<root>/.dev-team/architecture/graph`；源码无行内 `config.json` / `graph` / `models` 段拼接（唯一触点仍是 `foundation/src/layout/mod.rs`）

#### Scenario: 与工作区配置路径互不遮蔽

- **WHEN** 以同一 root 分别调用 `config_path(root)` 与 `archi_config_path(root)`
- **THEN** 前者为 `<root>/.dev-team/config.json`、后者为 `<root>/.dev-team/architecture/config.json`，两路径无前缀关系；`Layout` 三字段与 `resolve` 语义零变化

#### Scenario: archi_graph_dir 与其他派生互不遮蔽

- **WHEN** 以同一 root 分别调用 `archi_graph_dir(root)` 与 `archi_models_dir(root)` / `archi_decisions_dir(root)` / `archi_config_path(root)`
- **THEN** 依次为 `<root>/.dev-team/architecture/graph`、`.../models`、`.../decisions`、`.../config.json`；四者互不为前缀、共享同一 `architecture` 段来源
- **AND** 契约资产目录 == `archi_models_dir(root)`（同值、零新增函数）；模型声明目录 == `archi_graph_model_dir(root)`；`archi_graph_dir` 的**唯一住户**是 `model/`（`INDEX.toml` 零命中）

### Requirement: 架构域 repo 相对路径派生（会话知识用）

foundation crate SHALL 提供架构域的 **repo 相对路径**派生函数（与服务绝对路径族并列，纯路径推导、零文件系统访问）：

```
archi_rel_dir()          → 架构域根的 repo 相对路径（`/` 分隔）
archi_models_rel_dir()   → <archi_rel_dir>/models          （契约资产目录）
archi_decisions_rel_dir()→ <archi_rel_dir>/decisions
archi_graph_rel_dir()    → <archi_rel_dir>/graph           （模型声明目录的父级）
archi_graph_model_rel_dir() → <archi_graph_rel_dir>/model  （模型声明目录）
```

- 全部函数 SHALL 从 `archi_rel_dir()` 派生（段名常量与服务族共用），MUST NOT 行内字面量、MUST NOT 拼接绝对路径。
- 消费者 SHALL 限于**两处（本变更由三处收窄）**：架构会话知识文本（`desktop-archi-agent`「架构会话的系统知识注入」——`<archi_graph_model_rel_dir>` / `<archi_models_rel_dir>` 两个方位）与 `desktop-crate-layout` 的段名纪律登记。**第三处「契约索引 `INDEX.toml` 的说明段」随索引删除退出**：`<archi_graph_rel_dir>` 仍可用于表述「模型声明在 `graph/model/`」，但 MUST NOT 被用来拼索引路径。
- 本族 MUST NOT 在产品源码被用作「读盘路径」——它们是呈现用的相对串；绝对路径一律走服务族。
- 新增段名 MUST 同时补进服务族与相对族（两族同源）；本变更零新增段名。

#### Scenario: 相对串与服务族逐段一致

- **WHEN** 以同一 root 分别取 `archi_rel_dir()` / `archi_models_rel_dir()` / `archi_graph_rel_dir()` / `archi_graph_model_rel_dir()` 与对应服务族返回值
- **THEN** 相对串逐段等于服务族路径剥掉 root 前缀后的形态（`/` 分隔、无前导 `./`）；`archi_rel_dir()` 以 `.dev-team/architecture` 结尾

#### Scenario: 消费者两处且零索引串

- **WHEN** 审查 `<archi_graph_rel_dir>` / `<archi_models_rel_dir>` 在产品源码内的消费点
- **THEN** 消费者恰两处（知识文本 + crate-layout 段名登记）；`INDEX.toml` / `graph/INDEX` 形态的拼接零命中；知识文本内 `<archi_graph_model_rel_dir>` 用于指明模型声明目录

#### Scenario: 纯推导零 IO

- **WHEN** 在无盘面的进程内调用本族全部函数
- **THEN** 均返回确定的相对串、零 panic、零文件系统访问

## Module Contract

### 模块增量：graph 目录语义收窄（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/foundation/src/layout/mod.rs` | 路径派生（零函数变化） | `archi_graph_dir` / `archi_graph_model_dir` / `*_rel_dir` 的函数体与返回值逐字不变；仅 doc 去掉「契约索引落点」措辞；`GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 保留 |
| `crates/core/foundation/src/layout/mod_test.rs` | 断言面 | 既有派生断言逐字保留；新增一条「`graph/` 一级只住 `model/`」的目录树读数（仓内实测） |

### API: 派生面（零签名变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_graph_dir` / `archi_graph_rel_dir` | 语义收窄 | 仍是 `model/` 的父级；不再承担索引定位 |
| `archi_graph_model_dir` / `archi_graph_model_rel_dir` | 零改动 | 模型声明目录唯一入口 |
| `archi_models_dir` / `archi_models_rel_dir` | 零改动 | 契约资产目录唯一入口 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 产品源码的路径字面量隔离纪律 | 逐字不变（唯一触点是 `foundation/src/layout/mod.rs`） |
| 会话知识文本的目录串 | 由知识文本自身换面（见 `desktop-archi-agent`），函数零改动 |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `workspace-layout-resolution:96` | 「`INDEX.toml` 的唯一合法定位函数」「本目录住索引与模型声明子目录两份」 | 「模型声明目录的父级派生单点」「只住 `model/` 一份」 |
| `workspace-layout-resolution:97` | 子目录形态「保证索引与模型不同层」 | 「保证 `graph/` 一级只此一份解」 |
| `workspace-layout-resolution:142` | 消费者三处（含索引说明段） | 两处 |
| `workspace-layout-resolution:177` / `:181` / `:186`（Module Contract 历史行） | 索引消费者 | 历史增量留档 |
