# desktop-archi-file-tree Specification（delta: element-root-uniqueness）

## Purpose

本 delta 是**措辞校正，零行为变化**：文件树 `ambiguous` 标记的第二条来源由「同长不同前缀」改为「跨候选不同量纲等长」（目录型根的归一形态与文件型根的去扩展名形态重合）。

- **为什么必须改**：「同长不同前缀」描述的构造不存在——源文件的归属取最长前缀，两条**不同**路径若都命中同一文件，长度必不等；长度相等只可能是同一条归一字符串。真实可达的第二条来源在**生成物**的候选并集上：整组剥离候选命中目录型根、主干对齐候选命中文件型根（`.i.ts` 探针），两者等长但量纲不同。
- **不变面**：`FileTreeMark` 五值词表、优先级（`elementRoot > ambiguous > member > containsElements > none`）、`owners` 语义、`contains` 正交计数、生成物三候选并集判据、判定单源——逐字保留。**零呈现面变化**（徽章文案与交互不动）。
- **与根唯一的关系**：`ambiguous` 的两条来源在漂移侧同档（P1），但**成因 1（重复 `path`）的那一类有一个额外的最小前置**：同一条归一 `path` 被多元素声明时该节点必判 `ambiguous`，MUST NOT 任选（本 delta 逐字保留该条）。

## MODIFIED Requirements

### Requirement: 归属标记封闭五值词表

文件树节点的归属标记 SHALL 由**新封闭词表** `FileTreeMark` 承载，恰五值：

```
elementRoot        本节点恰是一个元素的 path 根（owners 恰 1）
ambiguous          归属不确定（≥ 2 个元素；两条来源：① 同一归一 `path` 被多元素声明；② 跨候选不同量纲等长——目录型根的归一形态与文件型根的去扩展名形态重合，只在 `.i.<ext>` 生成物上可达）
member             位于某元素 path 的严格内部
containsElements   自身无归属，但后代含元素根
none               以上都不成立
```

- **优先级单值**：判据 SHALL 按 `elementRoot > ambiguous > member > containsElements > none` 次序取首个成立者，`mark` MUST NOT 同时取多值。
- **`contains` 正交**：`contains`（后代模块数）SHALL 是与 `mark` 正交的计数，故「`member` 且含 N 个模块」（嵌套元素的父目录）可同时携带；树上仅 `containsElements` 渲计数徽章（呈现面归「左栏文件树呈现」）。
- **不复用 `NodeMark`**：`FileTreeMark` MUST NOT 复用画布节点标记 `NodeMark`（后者归画布节点、生命周期在漂移报告）——同名不同义会让两处语义相互污染；两者各自带 `ALL` 与 `as_str`。
- **封闭性机械可验**：`FileTreeMark::ALL` SHALL 为五值常量并与 `as_str` 逐值对拍（长度断言防新增变体漏登）；`FileEntryKind::ALL` 同。
- **不进四面词汇对拍**：`FileTreeMark` MUST NOT 纳入 `desktop-archi-model`「消费面词汇集一致性对拍」的四面（那四面锚定模型 / 报告词汇，另一条生命周期）；本词表只由本能力自己的 `ALL` 对拍守护。
- **不承载漂移违例**：标记 SHALL 只表达归属，MUST NOT 表达违例 / 门禁 / 契约状态；违例仍只经画布边与元素信息面板呈现。

#### Scenario: 五值各渲其标记

- **WHEN** 树条目依次为某元素根、跨候选不同量纲等长项（`.i.<ext>` 生成物）、元素内文件、含模块的祖先目录、无主文件
- **THEN** 五条分别取 `elementRoot` / `ambiguous` / `member` / `containsElements` / `none`；`owners` 依次为 1 条 / ≥ 2 条 / 1 条 / 空 / 空

#### Scenario: 优先级单值

- **WHEN** 某节点既是元素根（`path` 命中）又位于父元素 `path` 内部
- **THEN** 其 `mark` 取 `elementRoot`（不取 `member`），`owners` 为该元素 FQN；父元素不因此多出 `contains` 计数外的任何表达

#### Scenario: 正交计数与标记并存

- **WHEN** 某目录位于父元素 `path` 内部，且其后代含 1 个嵌套元素根
- **THEN** 该目录 `mark = member`、`owners = [父元素]`、`contains = 1`；文件树对 `member` 只做名称弱化（不渲标记节点、不渲计数徽章），计数徽章只归 `containsElements`

#### Scenario: ALL 与 as_str 逐值对拍

- **WHEN** 遍历 `FileTreeMark::ALL` 与 `FileEntryKind::ALL`
- **THEN** 每项 `as_str` 产出唯一且与语料词一致（`elementRoot` / `ambiguous` / `member` / `containsElements` / `none`、`dir` / `file`）；新增变体未补入 `ALL` 时长度断言失败

### Requirement: 归属判定与判定单源

文件树的每个节点 SHALL 按**与架构漂移同一实现**的归属判据定档，树侧 MUST NOT 自建第二套归属 / 前缀匹配 / 生成物剥离：

- **模块根表**：SHALL 由全部 `path` 非空元素展开为 `norm_path → Vec<fqn>`，归一 SHALL 复用 `OwnerIndex::normalize` 同一实现（`./` 前缀剥除、尾 `/` 剥除、`\` → `/`）；MUST NOT 另写一份归一。
- **判据顺序**（逐节点）：
  ```
  ① 节点 path ∈ 模块根表：
       该表项恰 1 个 FQN              → elementRoot，owners = [该 FQN]
       该表项 ≥ 2 个 FQN（同路径多元素声明）→ ambiguous， owners = 全部 FQN（字典序）
  ② 否则 OwnerIndex::owner_of(path)：
       Element { fqn }                → member，      owners = [fqn]
       Ambiguous(fqns)                → ambiguous，   owners = fqns
       None                           → contains > 0 ? containsElements : none
  ③ contains(p) = 模块根表中 path 严格以 "p/" 开头的元素数（按 FQN 去重，不含自身——自身 path 恰为 p，不满足严格前缀）
  ```
- **元素根判据是 `path` 非空而非 `kind`**：定档只读 `path`，`kind` 不参与（`domain` / `package` 元素只要 `path` 非空即照常判 `elementRoot`）。本仓现基线**无「`domain` 但 `path` 非空」实例**——原 `Desktop.Components.Agent`（持 barrel 文件型 `path`）已随 `frontend-barrel-entry-migration` 翻转为目录型 `module`，其目录 `path` 与 12 个目录模块入口同形。
- **多 `path` 元素**：一个元素的每条 `path` 条目 SHALL 各出 `elementRoot` 节点（每个节点 `owners` 恰一条该 FQN）；`contains` 按 FQN 去重，同一元素 MUST NOT 被重复计数。
- **`elementRoot` 的 owners 恰 1**：同一归一 `path` 被 ≥ 2 个元素声明时该节点 SHALL 判 `ambiguous`（`owners` ≥ 2），MUST NOT 从中任选一个给出 `elementRoot`——该形态与「跨候选不同量纲等长」（目录型根与文件型根的去扩展名形态重合）同为归属不确定，两者都不得任选。前者在漂移侧是 P1（模型自相矛盾）、后者是合法模型的形态差异，但**树侧口径相同**：都不任选、都列全量 `owners`（树只表达归属，不表达档位，见「不承载漂移违例」）。
- **嵌套最长前缀**：父子 `path` 前缀重叠时，内层文件 SHALL 归最深前缀者（既有最长前缀语义），父子各出各自 `elementRoot`。
- **容器元素零节点（按 `path` 判）**：`path` 为空的容器元素 MUST NOT 出现在文件树上（判据是 `path` 非空而非 `kind`——`domain` / `composite` 的 `path` 选填，填了即照常作为 `elementRoot` 出现）；本基线六个容器均未填 `path`，故只在元素树（FQN 前缀派生）上可见。
- **`ambiguous` 必须实现**：归属不确定（两条来源任一命中）SHALL 记 `ambiguous` 并保留全量候选于 `owners`，MUST NOT 任选其一；本仓预期恒 0，但分支 MUST 实现并由合成用例覆盖（不实现即退化成「任选其一」，与判定单源纪律冲突）。
- **生成物归属沿用三候选并集判据**：`.i.<ext>` 生成物的归属 SHALL 由 `OwnerIndex` 的「整组剥离 ∪ 替换扩展名 ∪ **主干对齐**（与文件型 `path` 的去扩展名形态全等）」三候选并集判据给出（定义与断言面见 `desktop-archi-api`「生成物落点与入口查找」与 `desktop-archi-drift`「文件归属」），树侧 MUST NOT 另加剥离规则（否则树与漂移对同一文件给出不同归属）。生成物落点已改为**入口同级**：目录型根下仍在元素根之内（`crates/infra/archi/src/lib.i.rs`、目录模块入口 `components/agent/index.i.ts`），文件型根下是根的兄弟文件（`views/welcome-view.i.ts`），后者只有主干对齐候选能命中。

#### Scenario: 目录型元素根与其内部文件

- **WHEN** 元素 `Backend.Core.Archi` 的 `path = ["./crates/core/archi/"]`，盘上该目录含 `src/lib.rs` 与 `src/dto.rs`
- **THEN** `crates/core/archi` 节点 `mark = elementRoot`、`owners = ["Backend.Core.Archi"]`；`crates/core/archi/src` 与两个 `.rs` 文件 `mark = member`、`owners = ["Backend.Core.Archi"]`

#### Scenario: 目录模块根与其子元素的文件根并存

- **WHEN** 目录模块 `Desktop.Components.Agent` 的 `path = ["./packages/desktop/src/components/agent/"]`，同目录下 7 个组件文件各是一个子元素的文件型 `path`，另有入口 `index.tsx`
- **THEN** `packages/desktop/src/components/agent` 目录节点 `mark = elementRoot`、`owners = ["Desktop.Components.Agent"]`（`contains` 计 7 个子元素）；7 个组件文件各判 `elementRoot`、`owners` 为其子元素；`index.tsx` 判 `member`、`owners = ["Desktop.Components.Agent"]`（无子元素认领它，最长前缀归目录模块）——该分工与 `desktop-frontend-module-entry` 的 7 条 barrel 端点边归属同源

#### Scenario: 单文件型元素根

- **WHEN** 元素 `Desktop.Views.Welcome` 的 `path = ["./packages/desktop/src/views/welcome-view.tsx"]`
- **THEN** 该文件节点 `mark = elementRoot`、`owners = ["Desktop.Views.Welcome"]`；同目录其余文件为 `member` 或按各自归属定档

#### Scenario: 多 path 元素与 contains 去重

- **WHEN** 元素 `Desktop.Shell` 声明四条文件形 `path`，且其中一条位于某祖先目录下
- **THEN** 四条各出 `elementRoot` 节点（`owners` 均为该 FQN）；该祖先目录的 `contains` 只计 1（按 FQN 去重），MUST NOT 计 4

#### Scenario: 嵌套父子各出根且内层文件归最深

- **WHEN** 父元素 `path = ["./crates/core/archi/"]`、子元素 `path = ["./crates/core/archi/src/scan/"]`，盘上 `crates/core/archi/src/scan/owner.rs` 在场
- **THEN** 两个目录节点各为 `elementRoot`（各有其 `owners`）；`owner.rs` 归子元素（最深前缀），父元素目录的 `contains = 1`

#### Scenario: 容器元素零节点

- **WHEN** 树构建输入含 `path` 为空数组的容器元素（`domain` / `package`）
- **THEN** 该元素在文件树上零节点、不产生任何 `owners` 引用；它只在元素树上以 FQN 节点呈现（本仓 `06` 段的 3 个容器 `Views` / `Components` / `Standard` 即此形态，`Components.Agent` 已翻转为目录模块、有节点）

#### Scenario: 跨候选不同量纲等长判 ambiguous 不任选

- **WHEN** 目录型元素 `App.Views.WelcomeRoot` 声明 `path = ["./packages/desktop/src/views/welcome-view"]`、文件型元素 `App.Views.Welcome` 声明 `path = ["./packages/desktop/src/views/welcome-view.tsx"]`，盘上存在入口同级生成物 `packages/desktop/src/views/welcome-view.i.ts`（合成语料）
- **THEN** 该生成物 `mark = ambiguous`、`owners = ["App.Views.Welcome", "App.Views.WelcomeRoot"]`（字典序），MUST NOT 只给其一——整组剥离候选命中目录型根、主干对齐候选（文件型根的去扩展名形态）命中文件型根，两者等长但量纲不同；对照：同目录的 `.tsx` 源文件自身仍判 `elementRoot`（归 `App.Views.Welcome`），歧义只在生成物的三候选并集上出现

#### Scenario: 同一归一路径被多元素声明判 ambiguous

- **WHEN** 两个元素声明同一个 `path`（如均写 `./src/shared/`，含 `./` 前缀与尾 `/` 两种拼法归一后相同）
- **THEN** 该路径节点 `mark = ambiguous`、`owners` 为两个 FQN；MUST NOT 判 `elementRoot`（`owners` 恰 1 才是 `elementRoot`）

#### Scenario: 生成物按三候选并集归元素

- **WHEN** 盘上分别存在入口同级生成物 `crates/infra/archi/src/lib.i.rs`（元素根目录形 `path = ["./crates/infra/archi/"]`）与 `packages/desktop/src/views/welcome-view.i.ts`（元素根文件形 `path = ["./packages/desktop/src/views/welcome-view.tsx"]`）
- **THEN** 两者各自 `mark = member`、`owners` 为对应元素（不落 `none`）；文件型根一例只有「主干对齐」候选能命中；树侧源码零第二份剥离 / 归一 / 前缀匹配实现

## Module Contract

### Function: `packages/desktop/src-tauri/crates/core/archi/src/tree.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `mark_of` 的两条 `ambiguous` 来源 | 零改动 | ①「模块根表里该归一路径对应 ≥ 2 个 FQN」与 ②「`OwnerIndex::owner_of` 返回 `Ambiguous`」同走一条分支（源码零特判）；本 delta 只校正 spec 对第二条来源的描述与 scenario 构造 |
| `FileTreeMark`（`dto.rs`） | 零改动 | 封闭五值 + `ALL` + `as_str` 逐字不变；`ambiguous` 的呈现（警示色徽章「多归属」、`owners` 全量）零变化 |

### API: `archi_file_tree` 命令面（零形态变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `FileTreeEntry` / `owners` / `contains` | 零改动 | 字段面与语义（`elementRoot` 的 `owners` 恰 1、`ambiguous` ≥ 2、其余空数组）逐字不变 |
| 归属判定与判定单源 | 零改动 | 归一复用 `OwnerIndex::normalize`、最长前缀复用 `owner_of`、生成物三候选并集判据——本 delta 零代码改动 |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `.../archi/src/tree_test.rs` | 零改动 | 「同一归一路径被多元素声明」两例既有语料（目录条目 / 目录内部文件）逐字保留；本 delta 不改判据，故不新增用例 |
| `packages/desktop/src/views/architecture/components/dashboard/file-tree.tsx` | 零改动 | 徽章文案、`data-testid`、点击两义与交互纪律逐字不变 |
| `desktop-archi-canvas` / `desktop-archi-drift` 的文件树侧口径 | 零改动 | 树只表达归属、不表达档位与违例（`ambiguousOwner` 升档对本面零影响） |
