# desktop-archi-file-tree Specification（delta: archi-model-path-entry）

## Purpose

文件树的归属标记随「归属不再有不确定态」由**五值收为四值**：`ambiguous` 退役（同根 / 同入口在装载期停摆，跨候选不同量纲的歧义随 `.i` 归属改 entry-keyed 而消失）。归属判定与判定单源同步换面：`Owner` 两值、生成物归属按入口索引恒等命中、容器示例由 `domain` 改 `composite`。枚举面去 `INDEX.toml` 一句。

## REMOVED Requirements

### Requirement: 归属标记封闭五值词表

**Reason**: 标记值 `ambiguous` 的两条来源在本变更同时消失：① 同一归一 `path` 被多元素声明（I7）改为**装载期停摆**（`DiagnosticKind::duplicatePath`），树拿不到那样的图；② 目录型根与文件型根的去扩展名形态重合只在「三候选并集」判据下可达，而 `.i` 归属改为 **entry-keyed 恒等命中**后不再有跨候选比较。词表因此由五值收为四值，标题含计数，故整条换面。

**Migration**: `FileTreeMark` 删 `Ambiguous` 变体（`ALL` 5 → 4、`as_str` 删 `ambiguous`）；归属判定删 `Ambiguous(fqns)` 分支（见「归属判定与判定单源」）；前端文件树渲染的 `ambiguous` 徽章删分支（本仓预期恒 0，零用户可见行为变化；`lib/marks.ts` 已核实零该分支——它只承载 `EdgeMark` 视觉映射）；测试夹具删 `ambiguous` 语料。

## ADDED Requirements

### Requirement: 归属标记封闭四值词表

文件树节点的归属标记 SHALL 由**封闭词表** `FileTreeMark` 承载，恰四值：

```
elementRoot        本节点恰是一个元素的 path 根（owners 恰 1）
member             位于某元素 path 的严格内部
containsElements   自身无归属，但后代含元素根
none               以上都不成立
```

- **优先级单值**：判据 SHALL 按 `elementRoot > member > containsElements > none` 次序取首个成立者，`mark` MUST NOT 同时取多值。
- **`contains` 正交**：`contains`（后代模块数）SHALL 是与 `mark` 正交的计数，故「`member` 且含 N 个模块」（嵌套元素的父目录）可同时携带；树上仅 `containsElements` 渲计数徽章。
- **`ambiguous` 已退役（本变更）**：MUST NOT 以「保留一个不可达分支」为由保留该值——`Owner` 两态（见下条）与装载期 `duplicatePath` 使「归属不确定」在树侧无对象。新增第五值 MUST 改本 requirement。
- **不复用 `NodeMark`**：`FileTreeMark` MUST NOT 复用画布节点标记 `NodeMark`——两者各自带 `ALL` 与 `as_str`。
- **封闭性机械可验**：`FileTreeMark::ALL` SHALL 为四值常量并与 `as_str` 逐值对拍（长度断言防新增变体漏登）；`FileEntryKind::ALL` 同。
- **不进四面词汇对拍**：`FileTreeMark` MUST NOT 纳入 `desktop-archi-model`「消费面词汇集一致性对拍」的四面；本词表只由本能力自己的 `ALL` 对拍守护。
- **不承载漂移违例**：标记 SHALL 只表达归属，MUST NOT 表达违例 / 门禁 / 契约状态。

#### Scenario: 四值各渲其标记

- **WHEN** 树条目依次为某元素根、元素内文件、含模块的祖先目录、无主文件
- **THEN** 四条分别取 `elementRoot` / `member` / `containsElements` / `none`；`owners` 依次为 1 条 / 1 条 / 空 / 空；`ambiguous` 零出现

#### Scenario: 优先级单值

- **WHEN** 某节点既是元素根（`path` 命中）又位于父元素 `path` 内部
- **THEN** 其 `mark` 取 `elementRoot`（不取 `member`），`owners` 为该元素 FQN

#### Scenario: 正交计数与标记并存

- **WHEN** 某目录位于父元素 `path` 内部，且其后代含 1 个嵌套元素根
- **THEN** 该目录 `mark = member`、`owners = [父元素]`、`contains = 1`；文件树对 `member` 只做名称弱化，计数徽章只归 `containsElements`

#### Scenario: ALL 与 as_str 逐值对拍

- **WHEN** 遍历 `FileTreeMark::ALL` 与 `FileEntryKind::ALL`
- **THEN** 每项 `as_str` 产出唯一且与语料词一致（`elementRoot` / `member` / `containsElements` / `none`、`dir` / `file`）；新增变体未补入 `ALL` 时长度断言失败；`FileTreeMark::ALL` 长度恰 4

## MODIFIED Requirements

### Requirement: 归属判定与判定单源

文件树的每个节点 SHALL 按**与架构漂移同一实现**的归属判据定档，树侧 MUST NOT 自建第二套归属 / 前缀匹配 / 生成物剥离：

- **模块根表**：SHALL 由全部 `path` 非空元素展开为 `norm_path → Vec<fqn>`，归一 SHALL 复用 `OwnerIndex::normalize` 同一实现（`./` 前缀剥除、尾 `/` 剥除、`\` → `/`）；MUST NOT 另写一份归一。
- **判据顺序**（逐节点）：
  ```
  ① 节点 path ∈ 模块根表：
       该表项恰 1 个 FQN              → elementRoot，owners = [该 FQN]
       该表项 ≥ 2 个 FQN              → 装载期已停摆（duplicatePath），树不启动
  ② 否则 OwnerIndex::owner_of(path)：
       Element { fqn }                → member，      owners = [fqn]
       None                           → contains > 0 ? containsElements : none
  ③ contains(p) = 模块根表中 path 严格以 "p/" 开头的元素数（按 FQN 去重，不含自身）
  ```
- **`Owner` 两态（本变更）**：`OwnerIndex::owner_of` SHALL 只回 `Element { fqn }` / `None`；`Ambiguous(fqns)` 分支删除（同根 / 同入口在装载期停摆，树拿不到那样的图）。MUST NOT 保留「不任选其一」的第三态。
- **元素根判据是 `path` 非空而非 `kind`**：定档只读 `path`，`kind` 不参与（`composite` / `package` 元素只要 `path` 非空即照常判 `elementRoot`）。本仓六个容器 `path` 皆空。
- **多 `path` 元素**：一个元素的每条 `path` 条目 SHALL 各出 `elementRoot` 节点（每个节点 `owners` 恰一条该 FQN）；`contains` 按 FQN 去重。
- **`elementRoot` 的 owners 恰 1**：同一归一 `path` 被 ≥ 2 个元素声明时**模型在装载期停摆**（`duplicatePath`）——树命令返回结构诊断而非「ambiguous 节点」；MUST NOT 从中任选一个给出 `elementRoot`。
- **嵌套最长前缀**：父子 `path` 前缀重叠时，内层文件 SHALL 归最深前缀者，父子各出各自 `elementRoot`。
- **容器元素零节点（按 `path` 判）**：`path` 为空的容器元素 MUST NOT 出现在文件树上（`composite` 的 `path` 选填，填了即照常作为 `elementRoot` 出现）。
- **生成物归属沿用入口索引（本变更）**：`.i.<ext>` 生成物的归属 SHALL 由 `OwnerIndex` 的**入口索引**直接命中（生成物路径恒为「某元素 `entry` 的同目录、同主干、后缀 `.i.<ext>`」；定义与断言面见 `desktop-archi-api`「生成物落点与入口查找」），树侧 MUST NOT 另加剥离规则。原「三候选并集（整组剥离 ∪ 替换扩展名 ∪ 主干对齐）」整段删除：生成物落点与归属现在是同一纯字符串映射的两个方向，MUST NOT 出现跨候选比较。
- **入口未声明的元素不产生成物节点**：`entry` 未声明（治理账）或 `entry = "none"` 的元素没有 `.i.*` 文件可归属——树侧无需特判（盘上没有该文件即无节点）。

#### Scenario: 目录型元素根与其内部文件

- **WHEN** 元素 `Backend.Core.Archi` 的 `path = ["./crates/core/archi/"]` 且 `entry = "./crates/core/archi/src/lib.rs"`，盘上该目录含 `src/lib.rs` 与 `src/dto.rs`
- **THEN** `crates/core/archi` 节点 `mark = elementRoot`、`owners = ["Backend.Core.Archi"]`；`crates/core/archi/src` 与两个 `.rs` 文件 `mark = member`、`owners = ["Backend.Core.Archi"]`

#### Scenario: 目录模块根与其子元素的文件根并存

- **WHEN** 目录模块 `Desktop.Components.Agent` 的 `path = ["./packages/desktop/src/components/agent/"]`，同目录下 7 个组件文件各是一个子元素的文件型 `path`，另有入口 `index.tsx`
- **THEN** 目录节点 `mark = elementRoot`、`owners = ["Desktop.Components.Agent"]`（`contains` 计 7）；7 个组件文件各判 `elementRoot`；`index.tsx` 判 `member`（最长前缀归目录模块）

#### Scenario: 单文件型元素根

- **WHEN** 元素 `Desktop.Views.Welcome` 的 `path = ["./packages/desktop/src/views/welcome-view.tsx"]`
- **THEN** 该文件节点 `mark = elementRoot`、`owners = ["Desktop.Views.Welcome"]`；同目录其余文件为 `member` 或按各自归属定档

#### Scenario: 多 path 元素与 contains 去重

- **WHEN** 元素 `Desktop.Shell` 声明多条文件形 `path`，且其中一条位于某祖先目录下
- **THEN** 每条各出 `elementRoot` 节点（`owners` 均为该 FQN）；该祖先目录的 `contains` 只计 1（按 FQN 去重）

#### Scenario: 嵌套父子各出根且内层文件归最深

- **WHEN** 父元素 `path = ["./crates/core/archi/"]`、子元素 `path = ["./crates/core/archi/src/scan/"]`，盘上 `crates/core/archi/src/scan/owner.rs` 在场
- **THEN** 两个目录节点各为 `elementRoot`；`owner.rs` 归子元素（最深前缀），父元素目录的 `contains = 1`

#### Scenario: 容器元素零节点

- **WHEN** 树构建输入含 `path` 为空数组的容器元素（`composite` / `package`）
- **THEN** 该元素在文件树上零节点；它只在元素树上以 FQN 节点呈现（本仓 `06` 段的 3 个容器 `Views` / `Components` / `Standard` 即此形态）

#### Scenario: 同根多元素在树命令即停摆

- **WHEN** 两个元素声明同一个 `path`（`./src/shared/` 与 `src/shared`）
- **THEN** `archi_file_tree` 返回模型结构诊断（`duplicatePath`）而非任何 `ambiguous` 标记；MUST NOT 判 `elementRoot`、MUST NOT 任选其一

#### Scenario: 生成物按入口索引归元素

- **WHEN** 盘上分别存在入口同级生成物 `crates/infra/archi/src/lib.i.rs`（元素 `entry = .../src/lib.rs`）与 `views/welcome-view.i.ts`（元素 `entry = .../welcome-view.tsx`）
- **THEN** 两者各自 `mark = member`、`owners` 为对应元素（不落 `none`）；树侧源码零第二份剥离 / 归一 / 前缀匹配实现

### Requirement: 枚举面与漂移判定面逐条一致

文件树的源文件枚举面 SHALL 与架构漂移的扫描面**逐条相同**——树上可见的 = 漂移实际判定的那批文件：

- **遍历**：SHALL 复用扫描单点的 gitignore 感知遍历（`scan::walk_source_files`，提为 `pub(crate)` 供本能力调用）与扩展名判据（`scan::is_source_file`，五种 `.rs` / `.ts` / `.tsx` / `.js` / `.jsx`）；MUST NOT 自建 `read_dir` 遍历、MUST NOT 另写扩展名清单。
- **剪枝**：隐藏项、gitignore 命中项、`target` / `node_modules` / `dist` / `build` / `.git` MUST NOT 进树。
- **排除矩阵**：SHALL 复用 `scan::exclude::ExcludeSet::build(archi_config.exclude)` 的完整矩阵，逐文件以 `matched(rel).is_some()` 丢弃。
- **测试面不在树中**：`**/*.test.{ts,tsx,js,jsx}` / `**/*.spec.{ts,tsx,js,jsx}` / `**/__tests__/**` / `**/*_test.rs` / `**/tests/**` / `**/fixtures/**` / `**/__mocks__/**` 命中项 MUST NOT 出现。
- **契约资产不在树中（本变更去索引）**：`<archi_dir>/models/<分层目录…>/**`（契约 `<叶段>.md` 与 `<叶段>.schema.json`）MUST NOT 出现在树里——它们不是五种源扩展名之一，故被**扩展名判据**排除，与 `ExcludeSet` 的排除矩阵无关。**`<archi_dir>/graph/INDEX.toml` 已删除**，无需再列；`graph/model/` 一级的六个 `NN-<域>.toml` 同样不进树。本能力 MUST NOT 为此新增目录白名单、MUST NOT 为契约文件新增条目类型或标记值。
- **配置 `exclude` 生效**：架构域配置 `exclude` 命中项 MUST NOT 出现；非法配置 SHALL 使命令 `Err`，树进错误态、MUST NOT 阻断画布。
- **目录合成**：每个进树文件与其所属模块根 SHALL 逐级上溯合成目录节点（去重）；**合成目录不需要在盘存在**。

#### Scenario: 测试面不出现

- **WHEN** 盘上存在 `src/views/architecture/components/dashboard/file-tree.test.tsx` 与 `crates/core/archi/src/tree_test.rs`
- **THEN** 两条均不在树中；同目录下的非测试源文件照常出现

#### Scenario: 配置 exclude 命中项不出现

- **WHEN** 架构域配置 `exclude = ["openspec/**"]` 且仓内 `openspec/changes/archive/**/prototypes/index.tsx` 未被 gitignore
- **THEN** 该文件与其各级目录均不在树中

#### Scenario: 构建 / 依赖产物树不出现

- **WHEN** 盘上存在 `packages/desktop/src-tauri/target/debug/x.rs`、`packages/desktop/node_modules/a/index.js`、`.git/hooks/y.ts` 或某隐藏目录下的源文件
- **THEN** 均不在树中；同层正常源文件照常出现

#### Scenario: 非法配置使树进错误态而不阻断画布

- **WHEN** 架构域配置 `exclude` 写一条无通配符的条目（如 `src/legacy`）
- **THEN** `archi_file_tree` 返回 `Err`（文案含非法条目并提示 `/**` 形态）；前端只渲 `archi-file-tree-error` 行内提示，画布与元素信息面板照常渲染

#### Scenario: 契约资产与模型文件都不进树

- **WHEN** 盘上 `<archi_dir>/graph/model/` 一级有六个 `NN-<域>.toml`、`<archi_dir>/models/Infra/` 有 `<叶段>.md` 与 `<叶段>.schema.json`，跑一次 `archi_file_tree`
- **THEN** 上述文件与其合成目录节点均不出现在树里（三者的扩展名都不是五种源扩展名）；`INDEX.toml` 文件不存在（已删）；反向判据：若把某契约 md 改名为 `.ts` 形态放进元素 `path` 内，它会立刻作为普通源文件进树

## Module Contract

### 模块增量：四值词表与 entry-keyed 归属（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/dto.rs` | 出线词表 | `FileTreeMark` 5 → 4（删 `Ambiguous`）；`ALL` 与 `as_str` 双向对拍；零 serde 面变化以外不动 |
| `crates/core/archi/src/tree.rs` | 树构建 | `owner_of` 只余 `Element` / `None`；模块根表命中 ≥ 2 FQN 时**不产节点**（模型装载期已停摆，命令先返回诊断）；生成物归属改入口索引命中；`contains` 去重口径逐字保留 |
| `crates/core/archi/src/tree_test.rs` | 测试面 | `ambiguous` 语料三处（`:424` / `:451` / `:1209`）改为「同根 / 同入口 ⇒ 命令返回结构诊断（`duplicatePath`）」；`FileTreeMark::ALL` 四值、`Owner` 两态；删变体不改即编译红 |
| `packages/desktop/src/views/architecture/lib/marks.ts` 与文件树组件 | 呈现面 | 文件树渲染的 `ambiguous` 徽章分支删除（**`marks.ts` 已核实零该分支**——它只承载 `EdgeMark` 视觉映射 ⇒ 零 diff，实现期须说明）；四值映射与优先级逐字保留；零新增 invoke |
| `packages/desktop/src/views/architecture/**/*.test.tsx` | 夹具 | `ambiguous` 语料删除；`domain` 夹具改 `composite` |

### API: 出线面（一处收缩）

| 项 | 变化 | 描述 |
|---|---|---|
| `FileTreeMark` | 5 → 4 | 联合成员删 `"ambiguous"`；`bindings:export` 重导 |
| `ArchiFileTree` / `ArchiFileEntry` | 零改动 | 字段名 / 顺序 / 语义不变 |
| `owners` 语义 | 零改动 | 仍为 FQN 数组；`elementRoot` 恰 1 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 命令面 | `archi_file_tree(root)` 签名与错误面不变 |
| 画布 / 元素树 | 呈现与 testid 零改动；元素树图标 `domain` 分支改 `composite`（见 proposal 实现文件表） |
| 排除矩阵 / 遍历 | 逐字不动 |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-file-tree:114` / `:118` / `:149` | `domain` / `package` 容器示例 | `composite` / `package` |
| `desktop-archi-file-tree:175` / `:201` | `graph/INDEX.toml` 不在树中 | 删除该分句（文件已不存在） |
| `desktop-archi-file-tree:175` 附近 | 「五种源扩展名」判据 | 逐字保留 |
