# workspace-layout-resolution Specification

## Purpose

定义 foundation crate 对用户选定 workspace 根目录的布局解析与架构域路径派生契约：`resolve` 纯函数返回 `Layout` 结构，作为整个 desktop 包内唯一知晓磁盘目录名的位置，支撑 workspace 语义通用化（可读取任意项目根下的 change 记录）。

## Requirements

### Requirement: resolve 函数返回 Layout 结构

foundation crate SHALL 提供纯函数 `resolve(root: &Path) -> Layout`，将用户选定的 workspace 根目录解析为布局结构：

```
Layout {
  changes_root:  PathBuf   # 进行中 change 目录树
  archive_root:  PathBuf   # 已归档 change 目录树
  explores_root: PathBuf   # 探索笔记目录树
}
```

layout/mod.rs SHALL 在模块顶部设**目录名常量组**：域目录名（`DOMAIN_DIR_NAME` = `openspec`）、`changes` / `archive` / `explores` 子目录名、架构域顶层目录名（`ARCHI_ROOT_DIR_NAME` = `.dev-team`）、架构域段名（`architecture`）、`models` / `decisions` 子目录名、`config.json` 文件名。架构域顶层段 `.dev-team` 与架构域段 `architecture`（及其中 `models` / `decisions` 子目录）SHALL 只经本模块的派生函数暴露（见「架构域路径派生」requirement）；架构域 SHALL 与 `openspec` 域根**分树**（顶层隐藏目录 `.dev-team`），MUST NOT 嵌套于域根之下。工作区配置 `config.json` SHALL 锚定架构域顶层目录（`<root>/.dev-team/config.json`，与 `architecture/` 平级），MUST NOT 落 `openspec/` 域根。`Layout` 三字段（`changes_root` / `archive_root` / `explores_root`）SHALL NOT 因架构域新增而增字段或改语义——架构域是第四条独立派生面，不属于 change 树。`resolve` SHALL 全量引用常量组装路径（MUST NOT 行内字面量）；`domain_dir_name` 的 fn 形态 SHALL 收敛为常量（公开形态 design 定夺：导出 `pub const` 或保留 fn 包装），既有消费点（stats 轨道的 tokei `ignored_directories` 通道）随之更新、语义零变化。

`resolve` 与常量组 SHALL 是整个 desktop 包内唯一知晓磁盘目录名、子目录名与 config.json 文件名的位置（字面量隔离执法见 desktop-crate-layout：`openspec` 与 `config.json` 双禁令）；目录或子目录未来改名 SHALL 只需修改 layout/mod.rs 常量组。`resolve` MUST NOT 访问文件系统（纯路径推导），对不存在的 root 亦 SHALL 正常返回 Layout（存在性检查交由上层查询处理）。

#### Scenario: 从任意根解析布局

- **WHEN** 以某个包含 change 数据的项目根目录调用 `resolve(root)`
- **THEN** 返回的 `Layout` 三字段分别指向该根下进行中、归档、探索笔记三个目录树

#### Scenario: 改名只动常量组

- **WHEN** 假设磁盘目录 `openspec/` 或任一子目录 / config.json 文件名更名
- **THEN** 仅需修改 layout/mod.rs 常量组，model / parse / queries / config / desktop-app 与前端零改动

#### Scenario: resolve 全量引用常量

- **WHEN** 审查 `resolve` 实现与 `mod_test` 断言
- **THEN** 路径组装全部经常量引用，无常量组之外的行内目录名 / 文件名字面量；常量组覆盖域目录名、三个域根子目录名（`changes` / `archive` / `explores`）、架构域顶层目录名与 `architecture` 段名、`models` / `decisions` 子目录名与 config.json 文件名

#### Scenario: 架构域不改 Layout 形状

- **WHEN** 审查 `Layout` 定义与 `resolve` 的既有消费点
- **THEN** `Layout` 仍恰为三字段、语义逐字不变；架构域路径只经派生函数取得（见「架构域路径派生」），MUST NOT 出现第四字段或第二份架构域路径拼接

#### Scenario: 对不存在的根仍可解析

- **WHEN** 以一个不存在的路径调用 `resolve`
- **THEN** 不报错，正常返回 Layout 结构；目录缺失由查询层按空结果处理

### Requirement: workspace 语义通用化

App SHALL 支持读取任意用户选定的项目根目录下的 change 记录，MUST NOT 将路径绑定到本仓库。

#### Scenario: 切换 workspace 根

- **WHEN** 用户通过文件夹选择器选定另一个项目根目录
- **THEN** 列表与详情取数均以新根为基准重新扫描

### Requirement: config_path 提供 config.json 路径解析

foundation crate SHALL 提供 config.json 路径解析能力：给定 workspace 根返回 `<root>/.dev-team/config.json` 路径（倾向形态为独立函数 `config_path(root: &Path) -> PathBuf`——config.json 是文件而非目录树，`Layout` 加第四字段不贴切；最终形态 design 定夺并记录理由）。配置 SHALL 与变更语料域根 `openspec/` **分树**，落架构域顶层目录（与 `architecture/` 平级）。路径 SHALL 全量引用目录名常量组，MUST NOT 行内字面量；解析 SHALL 为纯路径推导、无任何文件系统访问（文件存在性交由 `config` crate 读取层处理）；该函数 SHALL 是 `config` crate 获取配置文件路径的唯一通道。

#### Scenario: 路径解析正确

- **WHEN** 以某 workspace 根调用 config.json 路径解析
- **THEN** 返回路径为根目录拼接架构域顶层目录名常量再拼接 config.json 文件名常量的结果，与 `archi_dir` 的顶层推导同源

#### Scenario: 纯推导无 IO

- **WHEN** 以不存在的 root 调用 config.json 路径解析
- **THEN** 正常返回拼接路径，无文件系统访问、不报错

#### Scenario: 唯一通道

- **WHEN** 审查 `config` crate 的取路径方式
- **THEN** config.json 路径仅来自 foundation 的该解析能力，crate 内无第二处路径拼接、无文件名字面量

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
| `foundation::layout` | 磁盘布局解析 + 目录名常量组 | `resolve(root: &Path) -> Layout`；常量组覆盖域目录名 / `changes` / `archive` / `explores` / 架构域顶层目录名 / `config.json`；`config_path`（形态 design 定夺）同源引用常量（落架构域顶层，与变更语料分树）；纯路径推导、无 IO；全包唯一字面量触点（`openspec` + `config.json` 双禁令） |
| `domain_dir_name`（fn → 常量形态） | 域目录名裸名消费通道 | tokei `ignored_directories` 等裸名语义消费方经此取字面量；公开形态（`pub const` vs fn 包装）design 定夺，消费点语义零变化 |
| `dev-team`（workspace 状态） | 当前 workspace 持有 | 持有选定的根目录 |
| `foundation::layout`（常量组扩展，架构域段） | 架构域段名单点 | 新增架构域顶层目录名 `.dev-team`、`architecture` 段名与 `models` / `decisions` 子目录名常量；架构域与 `openspec` 域根分树；`Layout` 三字段与 `resolve` 语义零变化 |
| `foundation::layout::archi_dir` | 架构域根派生单点 | `<root>/.dev-team/architecture`；架构域顶层段与架构域段唯一持有者 |
| `foundation::layout::archi_models_dir` / `archi_decisions_dir` | 子目录派生 | 全从 `archi_dir` 派生；`archi_models_dir` 是契约资产目录（`<分层目录…>/<叶段>.md` + `.schema.json`）唯一入口；纯推导无 IO |
| `foundation::layout::is_archi_rel_path` | 相对路径判定 | 反斜杠归一 + 祖先判定；core 侧归档冲突分流的唯一判据（零 `architecture` 字面量比较） |
| `foundation::layout::archi_rel_dir` | 架构域根相对路径 | 由目录名常量组派生；`/` 分隔、零前导 `./`；零 IO |
| `foundation::layout::archi_models_rel_dir` / `archi_decisions_rel_dir` | 子目录相对路径 | 全从 `archi_rel_dir` 派生；`archi_models_rel_dir` 供架构会话知识文本与契约索引 `INDEX.toml` 说明段（契约面目录）两处消费 |
| `crates/infra/agent/src/archi_knowledge.rs`（消费点，见 desktop-archi-agent） | 知识拼装 | 以相对路径派生族（`archi_rel_dir` / `archi_graph_model_rel_dir` / `archi_models_rel_dir` / `archi_graph_rel_dir` / `archi_decisions_rel_dir`）注入目录方位，MUST NOT 手写相对路径字面量 |
| `foundation::layout::archi_config_path` | 看护配置路径单点 | `archi_config_path(root: &Path) -> PathBuf` = `<archi_dir>/config.json`；从 `archi_dir` 派生、文件名复用既有常量；纯推导零 IO |
| `crates/core/archi/src/drift/config.rs`（消费点） | 配置读取面 | 只经 `archi_config_path` 定位文件；缺失即空配置；`deny_unknown_fields` + reason 必填 + FQN 存在性校验 |
| `foundation::layout::archi_graph_dir`（新增） | 契约索引派生单点 | `archi_graph_dir(root: &Path) -> PathBuf` = `<archi_dir>/graph`；从 `archi_dir` 派生、段名取常量 `GRAPH_DIR_NAME`；纯推导零 IO；契约索引 `INDEX.toml` 的唯一定位入口 |
| `foundation::layout::archi_graph_rel_dir`（新增） | 契约索引相对路径 | `archi_graph_rel_dir() -> String` = `<archi_rel_dir>/graph`；`/` 分隔、零前导 `./`；消费者限于知识文本与段名纪律登记 |
| `foundation::layout::archi_graph_model_dir`（新增） | 模型声明目录派生单点 | `archi_graph_model_dir(root: &Path) -> PathBuf` = `<archi_graph_dir>/model`；从 `archi_graph_dir` 派生、段名取常量 `MODEL_DIR_NAME`；纯推导零 IO；模型声明 `NN-<域>.toml` 的唯一定位入口 |
| `foundation::layout::archi_graph_model_rel_dir`（新增） | 模型声明相对路径 | `archi_graph_model_rel_dir() -> String` = `<archi_graph_rel_dir>/model`；`/` 分隔、零前导 `./`；消费者限于知识文本 |
| `foundation::layout::archi_api_dir` / `archi_api_rel_dir` / `API_DIR_NAME` | **删除** | `api` 段退役；契约资产目录改取既有 `archi_models_dir`，MUST NOT 保留改指型别名；产品 `.rs` 三符号零命中 |
| `foundation::layout::archi_models_dir` / `archi_models_rel_dir` | 语义零变化、消费者扩容 | 追加契约面（`crates/core/archi` 的路径单点、`crates/infra/archi` 的写盘单点）与 `INDEX.toml` 说明段为消费者；函数体与返回值逐字不变 |
| `foundation::layout`（常量组增删同批） | 段名单点 | 新增 `GRAPH_DIR_NAME = "graph"`；删除 `API_DIR_NAME`；`archi_dir` 族其余函数语义零变化、`Layout` 三字段零变化 |
| `foundation::layout::change_reports`（槽位复用） | 报告目录派生 | `ReportSlot::Archi` 经既有单点派生 `reports/archi`（槽位三值见 desktop-checks-domain）；`Layout` 三字段与 `resolve` 零变化 |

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


### 模块增量：ignore 按检查项屏蔽与 suppressed 五键换面（archi-config-ignore-check-scope）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Core.Foundation`（`packages/desktop/src-tauri/crates/core/foundation/`） | 架构域路径派生 | 零改动：`archi_config_path(root)` 仍为 `<archi_dir>/config.json` 唯一合法定位函数（本变更只改 `desktop-archi-drift` 侧对该文件内容形状的描述措辞） |

### 模块增量：每元素 TOML 模型与契约同目录伴生（archi-model-per-element-toml）

主基线既有行逐字沿用；本变更受影响模块如下：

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
