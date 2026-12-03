# repo-archi-model Specification（delta: archi-model-path-entry）

## Purpose

本仓的模型数据随定义重塑做**六行机械适配**与读数换面：`Desktop.Components.Standard` 由 `domain` 改 `composite`（三值化后 `domain` 非法）；四个有 `.i.rs` 的 crate 各补一行 `entry`（生成物继续合法所需）；`Desktop.GeneratedBindings` 写 `entry = "none"`（三态第二态的首例）。元素 / 关系计数不变（54 / 127），`modelHash` 必变（六行字节）。

- **`entry` 纪律反转**：由「仅在约定默认指不到时声明、全仓恰 2 处」改为「每个持 `path` 的 `package` / `module` 恰一行 `entry`（或 `"none"`）」；本 change 只补「不补就红」的 5 行，余 41 个元素的 `entry` 是**后续治理**（`apiEntryMissing` 41 条 warn 即其账本）。
- **索引不再在 `graph/`**：`graph/` 一级只住 `model/`。

## MODIFIED Requirements

### Requirement: 基线落位与模型文件划分

架构模型基线 SHALL 落位 `<archi_dir>/graph/model/`（架构域根经 `foundation::layout::archi_dir` 派生、模型声明目录经 `archi_graph_model_dir` 派生，本期落点 `.dev-team/architecture/graph/model/`），MUST NOT 落到 `src/`、`docs/`、`openspec/specs/`、`<archi_dir>/models/`（契约资产目录）或任何其它位置。

模型 SHALL 划分为**六个一级文件**，文件名形如 `NN-<域>.toml`，字典序即聚合序，每个元素与每条关系 SHALL 恰在一处声明（跨文件或同文件重复即 `duplicateElement`）：

| 文件 | 内容 | 元素 | 关系 |
|---|---|---|---|
| `01-app.toml` | 两个包根 `Backend` / `Desktop`（`kind = "package"`，各持根路径） | 2 | 0 |
| `02-backend-core.toml` | `Core` 容器（`kind = "composite"`）+ **8** 个 core crate 元素（`package`） | **9** | **10** |
| `03-backend-infra.toml` | `Infra` 容器（`kind = "composite"`）+ **7** 个 infra crate 元素（`package`） | **8** | **25** |
| `04-backend-shell.toml` | Tauri 壳（命令面 / 装配 / bindings 导出） | 1 | **14** |
| `05-backend-tools.toml` | `Tools` 容器（`kind = "composite"`）+ `export-bindings` crate（`package`） | **2** | **1** |
| `06-frontend.toml` | 前端 `Shell` / 9 视图 / 3 视图内子域 / **13** 共享组件 / **目录模块 `Components.Agent`** / `Ui` / **生成物中继元素 `GeneratedBindings`** + **三个**容器（`Desktop` 包根在 `01`） | **32** | **77** |

合计 SHALL 为 **54 元素 / 127 关系**，逐文件可加：元素侧 `2 + 9 + 8 + 1 + 2 + 32 = 54`（纯容器 6 + 其余 48），关系侧 `0 + 10 + 25 + 14 + 1 + 77 = 127`。关系侧另按取数口径分：**127 = 后端 50（`Cargo.toml` `[dependencies]` 的 workspace 内声明，拆在 `02`–`05`：10 + 25 + 14 + 1）+ 前端 77（`import` 证据，全在 `06`）**；两种拆分 MUST 得同值。前端 77 的构成 SHALL 为 **69 条元素 → 元素边 + 8 条 `Desktop.Components.Agent` 的 barrel 端点边**（3 条出边：入口 `index.tsx` 重导出 `AgentInput` / `AgentSessionView` / `SessionPanel`；5 条入边：`Views.AgentDebug` / `Views.Changes.Agent` / `Views.Changes.Flow` / `Views.Config` / `Views.Explores` import `@/components/agent`）。其中 `06-frontend.toml` 的 32 元素 = **3 个容器**（`Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`）+ **29 个其余元素**；`Desktop` 包根 SHALL 只在 `01-app.toml` 声明一次，`06` MUST NOT 重复声明（重复即 `duplicateElement`）。

- **模型声明面与契约资产面 SHALL 按目录分家**：模型声明面是 `<archi_dir>/graph/model/` 的**一级**——恰六个 `NN-<域>.toml`，MUST NOT 出现其他一级 `*.toml`；契约资产面是 `<archi_dir>/models/<分层目录…>/`——`<叶段>.md`（理由，无结构）+ `<叶段>.schema.json`（接口，**手写真相**），布局与命名归 `desktop-archi-api`「契约资产形态与唯一手写真相」。两面的分离判据是「目录」与「`.toml` vs `.md` / `.schema.json`」，MUST NOT 引入目录级豁免清单或改名方案。**契约索引 `INDEX.toml` 已删除（本变更）**：`<archi_dir>/graph/` 一级只住 `model/` 子目录，MUST NOT 再出现 `INDEX.toml`；原「索引与模型同树不同层」的论证随标的物一起作废。
- **契约子树不计入模型计数**：`models/<分层目录…>/` 下的任何文件 MUST NOT 改变元素数 / 关系数 / `modelHash`——收面判据是「`graph/model/` 一级 + `.toml` 后缀」，契约目录整体不在收面内。
- **关系归属**：每条 `[[relation]]` SHALL 声明在**其 `from` 元素所在文件**内（定位一致、diff 不跨文件散落）。
- **`gate` 全 `off`**：本基线内每个元素 SHALL 省略 `gate` 或显式写 `off`，MUST NOT 出现 `warn` / `strict`——冷启动 ratchet。
- **`summary`**：每个元素 SHALL 有一行中文职责说明，MUST NOT 用 FQN 字面复述自身名字。
- **`path`**：**模块必填（可多条 = 若干根的清单）；包至多一条包根（0 条 = 纯容器，缺省空，本基线六个容器全部留空）**；`composite` 选填。**本基线六个容器 SHALL 全部为 `kind = "composite"`**（三个纯分组容器 `Backend.Core` / `Backend.Infra` / `Backend.Tools` + 三个业务聚合容器 `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`——本变更把后者由 `domain` 改 `composite`；「仅作分组的包」与「可持文件的业务聚合容器」在 `composite` 上统一，MUST NOT 再用 `kind = "package"` + 空 `path` 表达纯分组）。`./` 前缀、repo 相对、目录以 `/` 结尾、文件精确到扩展名。容器填了即持文件、可作关系端点，但子元素依赖它会写出「子 → 父」并触发 `dependsOnAncestor`。目录模块入口由 `desktop-frontend-module-entry` 承载：`Desktop.Components.Agent` 是 `kind = "module"` 的**叶**元素，`path` 为目录 `./packages/desktop/src/components/agent/`。**生成物中继元素**：`Desktop.GeneratedBindings` 是 `kind = "module"` 的**叶**元素，`path` 为生成目录 `./packages/desktop/src/types/generated/`。
- **`entry`（本变更反转）**：每个 `path` 非空的 `package` / `module` SHALL **恰有一行 `entry`**（三态之一：显式路径 / `"none"` / 未声明是**设计阶段的过渡态**，不是基线终态）。`entry` 值 SHALL 为 repo 相对 POSIX + 源扩展名；`"none"` 只用于「无模块入口」的真形态。
  - **本基线显式 `entry` SHALL 恰为 6 处**：`Backend.Shell` → `./packages/desktop/src-tauri/src/lib.rs`；`Backend.Tools.ExportBindings` → `.../crates/tools/export-bindings/src/main.rs`；**本变更新增四行**（各 crate 的 `src/lib.rs`）：`Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime`。
  - **`"none"` 恰 1 处**：`Desktop.GeneratedBindings`——生成目录内是三个叶子文件、没有模块入口（造一个 `index.ts` 只为消 `apiEntryMissing` 属造假入口）。
  - **`package` 树根无入口是显式事实**：`Backend` / `Desktop` 是兜底归属的包根，本变更**不为它们补 `entry`**（补任何值都会与子元素的入口撞 I8 或与 `path` 撞 I4；「无入口」是它们的真形态，吞并 Shell 属后续治理）。它们因此各产一条 `apiEntryMissing`（warn）。
  - **其余 41 个元素未声明 `entry`**（前端 29 个：`Desktop` / `Desktop.Shell`、12 个视图 / 子域目录模块、`Components.Agent` / `Ui` 目录模块与若干组件文件模块；后端 12 个：`Backend` 包根 + 11 个未补 `entry` 的 crate）——它们是**治理账**（`apiEntryMissing` 共 41 条 = 48 个 `path` 非空元素 − 6 显式 − 1 `"none"`）。本 change MUST NOT 顺手补（补齐要逐个确认入口，属独立治理轮）。
  - 两处声明的后果 SHALL 被接受且可读：壳与工具 crate 的入口就位后，其 `apiEntryMissing` 消失、`docMissing` 相应出现在派生 md 缺失的元素上（入口债与入口文档债是两回事）。
- **`api = none` 两处显式留白**：工具 crate（`Backend.Tools.ExportBindings`）与**生成物中继元素**（`Desktop.GeneratedBindings`）SHALL 声明 `api = none`——前者的公共面是 CLI 契约而非库 API、后者是生成物（唯一真相在生成器，手写契约必然漂）。其余元素 SHALL 省略 `api`（取缺省 `declared`）。**`api = none` 不再豁免入口判据（本变更）**：工具 crate 由显式 `entry` 命中、生成物中继元素由 `entry = "none"` 零判据——两者分别验证三态的两条路径。
- **`doc`**：SHALL 为**单值** `Option<String>`（repo 相对 POSIX 路径；无绝对前缀 / 无盘符 / 无 `..` / 无空段）。纪律三条：① 约定只有 `api = none` 元素会写（`declared` 元素的文档在派生落点）——约定而非机械判据；② 值 MUST NOT 指向 `<archi_dir>/models/<分层目录…>/**` 与 `openspec/specs/**`；③ 不写 = 无入口文档声明（合法状态）；`docMissing` 只判**派生 `<叶段>.md` 不在盘**。两个包根 `Backend` / `Desktop` SHALL 零 `doc`。
- **`metadata`**：本基线 SHALL 全空。
- **`desc`**：SHALL 为一句中文用途说明（「为什么依赖」），MUST NOT 写入证据清单。**命令面边的 `desc` SHALL 写明「经生成的 IPC 绑定」**。
- **计数复述单源**：模型文件的表头注释、本要求的逐文件计数表、与裁定记录 `§1` / `§9` 的复算表 SHALL 在同一次模型改动内同步为同值。**本变更零计数变化（同批写实）**：元素 **54** / 关系 **127** 与六个文件段的计数（`01` 2 / 0、`02` 9 / 10、`03` 8 / 25、`04` 1 / 14、`05` 2 / 1、`06` 32 / 77）逐字不变——本变更只改 **6 行**：`06` 的 `Desktop.Components.Standard` 由 `domain` 改 `composite`；`02` / `03` / `05` / `01`（ArchiRuntime 在 `03`）四处各补 `entry`；`06` 的 `Desktop.GeneratedBindings` 补 `entry = "none"`。表头注释与计数表不因本变更改动。**`modelHash` 则随模型字节变化**——六行改动即改字节，故 `modelHash` 必然变，该事实 SHALL 被如实记录，MUST NOT 写成「`modelHash` 逐字不变」。

裁定记录 SHALL 落位 `<archi_dir>/decisions/0001-model-granularity.md`，MUST NOT 只写在 change 目录内。

#### Scenario: 六文件字典序聚合零诊断

- **WHEN** 以仓库根调用 `archi_graph(root)` 并聚合 `<archi_dir>/graph/model/` 一级的六个文件（契约子树在另一目录 `<archi_dir>/models/<分层目录…>/`）
- **THEN** 解析成功、`diagnostics` 为空、`elements` 共 **54** 条、`relations` 共 **127** 条；每条元素与关系的 `modelFile` 指向其声明所在文件、`modelLine` 为该表头 / 该 `from` 键所在行；契约子树内的任何文件 MUST NOT 出现在 `modelFile` 里

#### Scenario: 字段纪律可机械审查

- **WHEN** 对六个文件 `grep` 计数 `kind` / `gate` / `entry` / `api` / `doc` / `apis` 出现行
- **THEN** `kind` 只有 `package` / `module` / `composite` 三值（`domain` 零命中）；`gate` 三档中只出现 `off`（或整行省略）；`metadata` 零命中；`docs` 零命中；`doc` 行数为 0（本基线无 `api = none` 元素声明入口文档）；全部持有文件的元素 `path` 以 `"./` 开头，六个容器 `path` 为空；`entry` **恰 7 行**（6 个显式路径 + 1 个 `"none"`），其中 4 行由本变更新增；`api` **恰两行**且均为 `"none"`；`apis` 零命中

#### Scenario: 落点与裁定记录

- **WHEN** 检查架构域目录树
- **THEN** `<archi_dir>/graph/model/` 的**一级**恰有六个 `NN-<域>.toml`（`find -maxdepth 1 -name '*.toml'` 读数 = 6）；`decisions/` 有 `0001-model-granularity.md`；`graph/` 一级**只有 `model/` 子目录**（无 `INDEX.toml`）；`models/<分层目录…>/` 下为契约资产；`api/` 目录不存在；`src/`、`docs/`、`openspec/specs/` 下无模型文件

#### Scenario: 裁定记录同批换面

- **WHEN** 读取 `decisions/0001-model-granularity.md` 的 §2 / §3 / §7 / §9
- **THEN** §2 / §3 MUST NOT 再出现「业务聚合容器 `kind = "domain"`」或「六个容器按语义分两组」——六个容器一律 `composite`；§3 MUST NOT 再以「入口由入口解析链的 ③ 命中目录内 `index.tsx`」描述 `Desktop.Components.Agent` 的入口（候选派生已删，该元素本批未声明 `entry` ⇒ 计入 41 条账）；§7 对 `Desktop.GeneratedBindings` 的描述为 `api = none` + `entry = "none"`（MUST NOT 仍写「零 `entry`」）；§9 的计数复算与 §1 / 模型表头逐字同值（**54 元素 / 127 关系**），并同批登记入口面账本 **41 = 48 个 `path` 非空元素 − 6 显式 − 1 `"none"`**；§4–§6 / §8 的判据散文与 §9 的「留痕」历史段 MUST NOT 被本变更改写

#### Scenario: 计数复述三处同值

- **WHEN** 逐处读取 `06` 文件表头注释、本要求的计数表与 ADR `§1` / `§9` 的复算表
- **THEN** 三处同值：全基线 **54 元素 / 127 关系**（纯容器 6 + 其余 48；后端 50 + 前端 77）、`06` 段 **32 元素 / 77 关系**、`05` 段 2 元素 / 1 关系、`02` 段 9 元素 / 10 关系、`03` 段 8 元素 / 25 关系、`04` 段 1 元素 / 14 关系；任一处仍写 55 / 129、05 段 3 / 3 或「六个容器 = 3 `composite` + 3 `domain`」即不合格

#### Scenario: 六个容器全 composite

- **WHEN** 逐个读取六个容器元素的 `kind`
- **THEN** 六者均为 `"composite"`（`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`）；`domain` 在模型内零命中；`Desktop.Components.Standard` 的 `path` 仍为空（改 `kind` 不改 `path`）

#### Scenario: entry 七行在案且四行本批新增

- **WHEN** 逐行读取显式 `entry` 与 `"none"`
- **THEN** 6 个显式值为 `Backend.Shell` / `Backend.Tools.ExportBindings` / `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` 各指向其 `src` 入口；`Desktop.GeneratedBindings` 的 `entry = "none"`；`Backend` / `Desktop` 两个包根零 `entry`（兜底归属，无入口是显式事实）；其余元素未声明（治理账，`apiEntryMissing` 41 条 warn）

#### Scenario: 契约子树与索引不改变模型读数

- **WHEN** 在 `models/<分层目录…>/` 放入契约 md 与 `.schema.json`、在 `graph/` 一级放入一个历史 `INDEX.toml` 之后，分别取一次 `archi_graph`（元素 / 关系 / 诊断）与一次 `archi_drift` 的 `modelHash`
- **THEN** 元素 54 / 关系 127 / `diagnostics` 空与放入前逐字相同；`graph/INDEX.toml` 不进模型收面（`modelHash` 取面为 `graph/model/*.toml` 一级、按扩展名）；反向判据：把 `INDEX.toml` 复制到 `graph/model/` 根后 `modelHash` 立刻变化且模型停摆

#### Scenario: docs 写回即停摆

- **WHEN** 在任一模型文件的元素表内写回 `docs = ["./README.md"]`
- **THEN** 解析返回 `unknownField` 诊断、模型判定为停摆态；`archi_graph` 不再给图数据

#### Scenario: 包根两份根文档不进模型

- **WHEN** 检查 `Backend` / `Desktop` 元素的字段面与 `README.md` / `AGENT.md` 的模型关联
- **THEN** 两者零 `doc`；`archi_module("Backend")` 的响应内不含任何指向两份根文档的字段；两份文件仍在仓根、可被文件树与通用文件搜索抵达

### Requirement: 后端下钻到 crate 层的元素覆盖

后端模型 SHALL 下钻到 **crate 粒度**并在此处收敛：`Cargo.toml` `[workspace] members` 内每个 crate 目录 SHALL 对应**恰一个**元素，crate **内部**的 `.rs` 文件 MUST NOT 建立元素。

元素清单 SHALL 为（纯容器 `path` 留空；**crate 元素 `kind = "package"`、`path` 指向 crate 目录、`entry` 指向 crate 的库入口或 `"none"`**；`Backend` 包根 `kind = "package"`、`path` 指向 `src-tauri/`、**无 `entry`**；`Backend.Shell` 是壳内代码、`kind = "module"`、`path` 指向 `src-tauri/src/`）：

| FQN | `kind` | `path` | `entry` |
|---|---|---|---|
| `Backend` | `package` | `./packages/desktop/src-tauri/` | **未声明**（兜底归属，无模块入口） |
| `Backend.Core` | `composite` | 空（分层容器） | — |
| `Backend.Core.Notification` | `package` | `./packages/desktop/src-tauri/crates/core/notification/` | `.../src/lib.rs`（本批补） |
| `Backend.Core.Foundation` | `package` | `./packages/desktop/src-tauri/crates/core/foundation/` | `.../src/lib.rs`（本批补） |
| `Backend.Core.Config` | `package` | `./packages/desktop/src-tauri/crates/core/config/` | 未声明 |
| `Backend.Core.Workflow` | `package` | `./packages/desktop/src-tauri/crates/core/workflow/` | 未声明 |
| `Backend.Core.Archi` | `package` | `./packages/desktop/src-tauri/crates/core/archi/` | `.../src/lib.rs`（本批补） |
| `Backend.Core.Orchestration` | `package` | `./packages/desktop/src-tauri/crates/core/orchestration/` | 未声明 |
| `Backend.Core.Agent` | `package` | `./packages/desktop/src-tauri/crates/core/agent/` | 未声明 |
| `Backend.Core.Checks` | `package` | `./packages/desktop/src-tauri/crates/core/checks/` | 未声明 |
| `Backend.Infra` | `composite` | 空（分层容器） | — |
| `Backend.Infra.AgentRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/agent/` | 未声明 |
| `Backend.Infra.ArchiRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/archi/` | `.../src/lib.rs`（本批补） |
| `Backend.Infra.ChecksRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/checks/` | 未声明 |
| `Backend.Infra.Exec` | `package` | `./packages/desktop/src-tauri/crates/infra/exec/` | 未声明 |
| `Backend.Infra.Store` | `package` | `./packages/desktop/src-tauri/crates/infra/store/` | 未声明 |
| `Backend.Infra.VcsRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/vcs/` | 未声明 |
| `Backend.Infra.Watch` | `package` | `./packages/desktop/src-tauri/crates/infra/watch/` | 未声明 |
| `Backend.Tools` | `composite` | 空（分层容器） | — |
| `Backend.Tools.ExportBindings` | `package` | `./packages/desktop/src-tauri/crates/tools/export-bindings/` | `.../src/main.rs`（既有） |
| `Backend.Shell` | `module` | `./packages/desktop/src-tauri/src/` | `.../src/lib.rs`（既有） |

- **包根**：`Backend` 覆盖 `src-tauri/`（未归入更具体元素的文件兜底归属），`Desktop` 覆盖 `src/`；二者 `kind = "package"`，是唯一持根路径的祖先元素，**都无 `entry`**（无模块入口是显式事实，见 `desktop-archi-model` 三态）。
- **命名**：元素段 SHALL 取 crate **裸名**的 CamelCase（`agent-runtime` → `AgentRuntime`）；壳取 `Shell`。
- **覆盖判据（双向）**：「`crates/{core,infra,tools}/<dir>/` 目录集合 + `src-tauri/src/` + 包根路径 `src-tauri/`」与「本要求的 `path` 集合」SHALL 相等——漏一个 crate 与多一个不存在目录同样不合格；下文所列**既有已知缺口**单列为差集，其余两侧 MUST 严格相等。
- **既有已知缺口（不在本变更补齐）**：`crates/tools/specta-zod-patched`（vendored 上游 exporter）——先于本变更进入 workspace 而尚未建元素；本变更 MUST NOT 以「顺手补齐」为由扩范围。本基线**自研 crate** 集合 SHALL 为 16（`core` 8 + `infra` 7 + `tools` 1）。
- **`entry` 的覆盖判据（本变更）**：4 个补 `entry` 的 crate SHALL 是「盘上有 `.i.rs` 生成物」的那 4 个（`Archi` / `Foundation` / `Notification` / `ArchiRuntime`）——生成物由 `entry` 派生，不补即落 `orphaned`；其余 crate 未声明 `entry` 是**治理账**（各一条 `apiEntryMissing` warn），MUST NOT 在本 change 内顺手补。
- **漂移纪律**：新增 workspace crate SHALL 在引入它的同一 change 内追加元素与容器归属（MUST NOT 等到「下次整理模型」）；删除 crate SHALL 在同一 change 内删除元素与其全部边（不留空元素、不留悬空引用）。

#### Scenario: crate 目录与元素双向覆盖

- **WHEN** 枚举 `crates/core/*`、`crates/infra/*`、`crates/tools/*` 目录名与模型 `path` 集合比对
- **THEN** 枚举到的 17 个目录中，16 个**自研** crate 目录与 16 个 crate 元素两侧相等（`core` 8 / `infra` 7 / `tools/export-bindings`，无漏无多）；唯一差集恰为 `crates/tools/specta-zod-patched` 一条既有已知缺口且被单列在案；`Backend.Shell` 覆盖 `src-tauri/src/`，包根 `Backend` 覆盖 `src-tauri/` 并兜底其余未建模文件

#### Scenario: crate 内部不建元素

- **WHEN** 检查模型内元素 FQN 与 `crates/*/*/src/**.rs` 文件名的对应关系
- **THEN** 不存在对 crate 内部模块（如 `archi::parse`、`archi-runtime::runner`）的元素声明；子模块只出现在对应 crate 的 `summary` 与文档描述里，不在元素表内

#### Scenario: 四个 crate 补 entry 后生成物继续合法

- **WHEN** 对 `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` 取 `entry` 并跑一次生成物检查
- **THEN** 四者的 `entry` 均指向各自 `.../src/lib.rs` 且 `entry ∈ path`（I4 通过）；盘上 4 份 `.i.rs` 的归属由 entry 索引直接命中（`crates/infra/archi/src/lib.i.rs` → `Backend.Infra.ArchiRuntime`），`orphaned` 零条、`mismatched` 零条、`missing` 零条；四份 `.i.rs` 逐字节不变

#### Scenario: 新增 crate 未声明即不合格

- **WHEN** 在 `crates/infra/` 下新增一个 crate 目录而模型未追加元素
- **THEN** 双向覆盖核对出现「目录多一个」的差集（既有 `specta-zod-patched` 缺口之外的新差集），判据不合格

#### Scenario: 删除 crate 同 change 删除元素与边

- **WHEN** 删除 `crates/tools/archi-api-gen` 并检查 `05-backend-tools.toml`
- **THEN** `Backend.Tools.ArchiApiGen` 元素与其两条 `[[relation]]` 同批删除；`05` 段表头与计数表均为 **2 元素 / 1 关系**；模型聚合零结构诊断、零悬空引用

### Requirement: 前端下钻到视图与组件层的元素覆盖

前端模型 SHALL 下钻到**视图**与**组件**两层，并按三条机械判据推导元素，MUST NOT 按个人口味挑选：

| 档 | 判据 | 元素 |
|---|---|---|
| 页 / 壳 | `src/app.tsx` + `routes.tsx` + `main.tsx` + `app-sidebar.tsx` 合成 `Desktop.Shell`；`views/<view>/` 每目录一元素；`views/welcome-view.tsx` 单文件一元素 | `Desktop.Shell`、`Desktop.Views.{Agents,AgentDebug,Architecture,Changes,Config,DbInspector,Explores,Info,Welcome}` |
| 视图内子域 | `views/<view>/` 下**除 `components` / `hooks` 外**、递归非测试源文件 **≥ 3** 的子目录 | `Desktop.Views.Changes.{Flow,Renderers,Agent}` |
| 共享组件 | `src/components/agent/*.{ts,tsx}` 与 `src/components/standard/*.tsx` 每文件一元素（排除 `*.test.*` 与 barrel `index.tsx`）；`src/components/ui/` **收敛为 1 元素**；`components/agent/` 的 barrel `index.tsx` 由目录模块 `Desktop.Components.Agent` 持有 | `Desktop.Components.Agent.{AgentBlocks,AgentError,AgentInput,AgentMessages,AgentSessionView,SessionPanel,ToolCards}`、`Desktop.Components.Standard.{Dailog,Drawer,Pagination,Select,Tooltip}`、`Desktop.Components.Ui` |

纯容器 SHALL 为 `Desktop.Views`、`Desktop.Components`、`Desktop.Components.Standard`——`kind = "composite"`、本基线 `path` 留空（**本变更：`Standard` 由 `domain` 改 `composite`，三个业务聚合容器与三个纯分组容器同值**）；视图、视图内子域、共享组件文件与 `Desktop.Components.Ui` SHALL 为 `module`；`Desktop` 包根（`kind = "package"`、`path = ./packages/desktop/src/`、**无 `entry`**）承担未被叶元素认领的文件归属；**`Desktop.Components.Agent` SHALL 为目录型 `module`**（`path` 为 `./packages/desktop/src/components/agent/`，`entry` 未声明是治理账）；**`Desktop.GeneratedBindings` SHALL 声明 `entry = "none"`**（生成目录内无模块入口，见「基线落位」）。

- **`components/ui` 收敛的理由**：ui 是 shadcn 原语层，**39** 个文件恒被依赖、不承担「谁能依赖谁」的判定；逐文件建元素只增噪声不增信息。
- **不建独立元素的目录**：`src/hooks/**`、`src/lib/**`、`src/types/**`、`src/components/standard/hooks/**` 不建独立元素，其文件归属落到包根 `Desktop`；`*.test.{ts,tsx}` 与 `src/test-setup.ts` 不参与扫描。
- **目录模块入口不建元素**：12 个 `index.ts(x)` SHALL 计入其所属元素；入口 MUST NOT 另建元素，也 MUST NOT 被读成「元素面扩容」。
- **视图内子域的分母含 `hooks/`**：判据的「递归非测试源文件 ≥ 3」按**递归**口径计数（`views/changes/agent/` 的 3 = 2 个直属文件 + `hooks/use-change-chat.ts`）。barrel 落地后本仓三处子域的分母为 `flow` **16** / `renderers` **8** / `agent` **4**；MUST NOT 混用「不含 hooks」的窄口径。
- **`components/` 排除面对 `views/*/` 全体生效**：路径段含 `components` 的目录 MUST NOT 构成子域（`views/architecture/components/`、`views/config/components/`、`views/explores/components/`、`views/info/components/`、`views/agents/components/`、`views/agent/components/`、`views/changes/components/` 等）。
- **粒度 ≠ 解析面**：视图目录内的 `hooks/` / `lib/` 文件不建元素，但其 `import` 仍计入**所属视图元素**的依赖。
- **覆盖判据（双向）**：上述判据命中的目录 / 文件集合与前端叶元素 `path` 集合 SHALL 相等；唯一例外是裁定记录 `§8` 的**已知缺口清单**——本期前端两条：`components/file/file-viewer.tsx` 与 `views/architecture/agent/`。缺口 MUST 单列入 `§8` 且 MUST NOT 被读成「判据失效」。

#### Scenario: 视图与子域覆盖

- **WHEN** 枚举 `src/views/*/` 与 `src/views/welcome-view.tsx`、并枚举 `views/changes/` 下满足「非 `components`/`hooks` 且递归非测试源文件 ≥ 3」的子目录
- **THEN** 前者与 9 个视图元素一一对应；后者恰为 `flow`（16 源文件）、`renderers`（8）、`agent`（4，含其 `hooks/`）三个已建元素的子域

#### Scenario: 共享组件逐文件与 ui 收敛

- **WHEN** 检查 `src/components/` 的元素声明
- **THEN** `agent/` 下 7 个源文件各一 `module` 元素（`index.tsx` barrel 排除、由目录型 `module` 元素 `Desktop.Components.Agent` 持有）、`standard/` 下 5 个 `.tsx` 各一元素、`ui/` 恰 1 个 `module` 元素且 `path` 指向该目录

#### Scenario: 三个业务聚合容器改 composite

- **WHEN** 读取 `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard` 的 `kind` 与 `path`
- **THEN** 三者均为 `composite` 且 `path` 为空；`Standard` 的 `kind` 由 `domain` 改 `composite`（本变更唯一 `kind` 改动）；`domain` 在前端段零命中

#### Scenario: 生成物中继元素 entry = none

- **WHEN** 读取 `Desktop.GeneratedBindings` 的字段与一次全量检查结果
- **THEN** 该元素 `kind = module`、`api = none`、`entry = "none"`、`path = ./packages/desktop/src/types/generated/`、零出边；它零 `apiEntryMissing`、恰一条 `docMissing`；12 条入边全为「前端元素 → 该元素」

#### Scenario: 排除面零元素

- **WHEN** 检查 `src/hooks`、`src/lib`、`src/types`、`src/components/standard/hooks`、测试文件与 `test-setup.ts`
- **THEN** 以上位置零元素、零 `path` 引用；`views/*/components/**` 下的任何目录（含二级目录）零元素

### Requirement: 图自洽与停摆禁令

基线模型 SHALL 使**十一类**结构诊断全部零命中（`cycle` / `dependsOnAncestor` / `unknownReference` / `orphanHierarchy` / `entryOutsidePath` / `duplicatePath` 等）；`archi_graph(root)` SHALL 返回正常态（元素与关系完整、`diagnostics` 为空），MUST NOT 停摆。

- **祖先显式声明**：所有容器元素 SHALL 在模型内声明；MUST NOT 依赖「隐式祖先自动补建」。
- **停摆零容忍**：交付面 MUST NOT 以「结构错 + 停摆面板」形态收尾。
- **入口面读数（本变更改写）**：`apiEntryMissing` SHALL 为 **41 条**（全 `warn`、不纳管）：`48` 个 `path` 非空元素 − `6` 个显式 `entry` − `1` 个 `"none"`。`docMissing` SHALL 为 **35 条**（`warn`、不纳管；`48` 个 `path` 非空元素 − `13` 份在盘派生 md，四个补 `entry` 的 crate 派生 md 都在盘 ⇒ 零新增、`GeneratedBindings` 一条在内）。`apiUnexpected` / `apiMissing` / `apiSignatureMismatch` SHALL 各零命中。`status` SHALL 为 **`warnings`**、`passed` SHALL 仍为 `true`——顶层 `warnings` SHALL 恰为**存量 92 条**（`unfulfilledDeclaration` 50 + `undeclaredDependency` 42；本变更零改动），按 `desktop-archi-drift` 的推导序（`skipped → errors → noChanges → warnings → clean`，`warnings` 分支先于 `clean`）`clean` 在本仓**不可达**，MUST NOT 被写成目标值或「判据缺陷」。
- **结构性矛盾面零命中**：`path` 指向现存目录 / 文件 ⇒ `pathNotFound` 零命中；六个容器空 `path` 是 `composite` 的标准形态 ⇒ `noPath` 零命中（`model.warnings` 为空）；I5 / I6 在本仓存量 0 违例 ⇒ `siblingOverlap` / `ancestorContainment` 零命中；`ambiguousOwner` 已退役（零命中）。两层 MUST NOT 记混（`noPath` / `pathNotFound` 落 `model.warnings`，其余落顶层）。
- **声明未兑现读数**：本变更不动关系面 ⇒ 既有读数逐字沿用（后端 50 条仍全部未兑现——它们正是顶层 `warnings` 92 条里的 `unfulfilledDeclaration` 50；前端命令面边已兑现）。
- **`modelHash` 必变（本变更）**：六行模型字节改动 ⇒ 报告 `modelHash` 与改前不同；MUST NOT 写成「逐字不变」。

#### Scenario: 正常态而非停摆态

- **WHEN** 调用 `archi_graph(root)`
- **THEN** 返回正常态：`elements` 54、`relations` 127（后端 50 + 前端 77）、`diagnostics` 空；`/architecture` 页面呈现左栏树 + 右栏元素信息与画布两栏，无结构错面板

#### Scenario: 成环与祖先禁边被机械拦住

- **WHEN** 假设模型被写成含 `orchestration ⇄ workflow`（纳入 dev 边）或 `Standard.Dailog → Standard`（把 hooks 归给容器）一类错误
- **THEN** 结构诊断立即返回 `cycle` / `dependsOnAncestor` 且画布停摆

#### Scenario: 新两条诊断零命中

- **WHEN** 对基线模型取 `diagnostics`
- **THEN** `entryOutsidePath` 与 `duplicatePath` 各零条（七行 `entry` 全在各自 `path` 内、六行路径互不相同）；把任一 `entry` 改到另一元素的目录内会立刻产一条 `entryOutsidePath`（停摆）

#### Scenario: 入口债与文档债的读数

- **WHEN** 以本仓根跑一次全量检查
- **THEN** `apiFindings` 含 **41** 条 `apiEntryMissing`（全 `warn`）与 **35** 条 `docMissing`（全 `warn`），以及既有的 `schemaMissing` / `apiUndeclared` 读数；`errors` 为空、`model.structuralErrors` 为空、`model.warnings` 为空；顶层 `warnings` 为**存量 92 条**（`unfulfilledDeclaration` 50 + `undeclaredDependency` 42）、本变更零改动；`status = warnings`、`passed = true`（`warn` 档不抬 `passed`；`warnings[]` 非空 ⇒ 推导序先命中 `warnings`，`clean` 在本仓不可达——MUST NOT 把这条存量读数当缺陷，也 MUST NOT 以「抬成 `warnings`」为由判本场景失败）

#### Scenario: modelHash 随六行改动变化

- **WHEN** 比较本变更落地前后两次全量检查的 `modelHash`
- **THEN** 两值不同（六行 `kind` / `entry` 改了模型字节）；元素 / 关系计数与关系面读数逐字相同

## Module Contract

### 模块增量：六行数据适配与读数（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/graph/model/06-frontend.toml` | 前端模型 | `Desktop.Components.Standard` 的 `kind` 由 `domain` 改 `composite`；`Desktop.GeneratedBindings` 补 `entry = "none"` |
| `.dev-team/architecture/graph/model/02-backend-core.toml` | core 模型 | `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` 各补 `entry = "./packages/desktop/src-tauri/crates/core/<dir>/src/lib.rs"` |
| `.dev-team/architecture/graph/model/03-backend-infra.toml` | infra 模型 | `Backend.Infra.ArchiRuntime` 补 `entry = "./packages/desktop/src-tauri/crates/infra/archi/src/lib.rs"` |
| `.dev-team/architecture/graph/INDEX.toml` | 删除 | 与索引符号同批 `git rm` |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 裁定记录 | §2 / §3 的「六个容器分两组」改为「六个容器全 `composite`」；§3 删「入口由入口解析链的 ③ 命中目录内 `index.tsx`」候选句；§7 的 `Desktop.GeneratedBindings`「零 `entry`」改 `entry = "none"`；§1 / §9 计数复述与模型同值（54 / 127 逐字不变），§9 同批补入口面账本 41 = 48 − 6 − 1 |

### API: 读数（验收锚，不是判据）

| 项 | 变化 | 描述 |
|---|---|---|
| 元素 / 关系 | 54 / 127 | 零变化 |
| `apiEntryMissing` | 0 → 41 | 全 warn、不纳管 |
| `docMissing` | 35 | 零新增（`48` 个 `path` 非空元素 − `13` 份在盘派生 md；4 个补 `entry` 的 crate 派生 md 在盘；`GeneratedBindings` 一条在内） |
| 顶层 `warnings` | **92（存量）** | `unfulfilledDeclaration` 50 + `undeclaredDependency` 42；本变更零改动 |
| `model.warnings` | 0 | `pathNotFound` / `noPath` 零命中（模型面两层不混记） |
| `status` / `passed` | **`warnings`** / `true` | 推导序 `warnings` 先于 `clean`（存量 92 条 `warn` ⇒ `clean` 不可达）；`passed` 三合取不含 `warn` 档 |
| `pathNotFound` / `noPath` / `siblingOverlap` / `ancestorContainment` / `ambiguousOwner` | 0 | 存量零违例 |
| `orphaned` / `mismatched` / `missing` | 0 | 4 份 `.i.rs` 仍合法 |
| `modelHash` | 变 | 六行字节改动 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 关系面 | 127 条关系逐字不动（本变更零拓扑） |
| 契约资产 | `models/**` 零字节改动（`Archi.md` / `ArchiRuntime.md` 由本相位初稿更新，见 proposal 清单） |
| 生成物 | 4 份 `.i.rs` 逐字节不变；`INDEX.toml` 删除 |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `repo-archi-model:26` / `:65` / `:79` / `:80` | `graph/INDEX.toml` 在树 / 读数 / 反向判据 | `graph/` 一级只有 `model/` |
| `repo-archi-model:151` | `INDEX.toml` 无该元素条目 | 生成物面零该元素条目（索引已删） |
| `repo-archi-model:250` / `:271` | 36 / 38 条 `docMissing` 并存、3 `composite` + 3 `domain` | 35 条（本相位 `archi_drift` 实测：`docMissing` 35 / `schemaMissing` 33 / `apiUndeclared` 12）、六个 `composite` |
| `repo-archi-model:390` / `:415` / `:426` / `:436` / `:464` / `:479`（Module Contract 历史行） | `INDEX.toml` 迁移 / 重导读数 | 历史增量留档 |
