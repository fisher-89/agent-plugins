# repo-archi-model Specification

## Purpose

定义本仓库架构模型基线的内容与判据：模型落位 `<archi_dir>/graph/model/` 并划分为六个 `NN-<域>.toml` 文件（字典序即聚合序、每元素每关系恰声明一处），后端下钻到 workspace crate 粒度且关系只取 `Cargo.toml` `[dependencies]` 的 workspace 内声明，前端下钻到视图与共享组件粒度且关系只由 `import` 证据证成，全基线 54 元素 / 127 关系、`gate` 全 `off`，并保证自实现组结构诊断零命中、既有只读检索面零改动可用，以及元素覆盖与关系证据可机械核对、漂移在同一变更内补齐。

## Requirements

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

### Requirement: 后端关系只取 Cargo 依赖声明

后端关系 SHALL 恰为 **`Cargo.toml` `[dependencies]` 段内指向 workspace 内包的声明**（两种书写形式均计：`{ workspace = true }` 与 `{ path = … }`），方向为**依赖者 → 被依赖者**；`[dev-dependencies]` 与 `[build-dependencies]` SHALL 排除。

- **dev 边必须排除**（不是风格偏好）：`workflow --dev--> orchestration` 与生产边 `orchestration --> workflow` 并存，纳入即 `cycle`、整张图停摆。dev 依赖的事实由 `Cargo.toml` 自身承载，模型 MUST NOT 重复表达。
- **反向边是合法事实**：`Backend.Tools.ExportBindings → Backend.Shell`（`path = ../../../`）SHALL 在案——工具 crate 为导出命令面 bindings 而依赖壳包，这一「工具依赖壳」的倒置是本基线的显式产出之一。
- **包含关系 MUST NOT 连边**：属于同一 crate 分组由 FQN 前缀表达；`Backend.Core.Workflow → Backend.Core` 一类「子 → 父」边 MUST NOT 出现（写入即 `dependsOnAncestor` 停摆）。
- **本变更新增的四条边**：`Backend.Infra.ArchiRuntime → Backend.Core.Archi` / `→ Backend.Core.Foundation` / `→ Backend.Core.Orchestration`（`archi-runtime` 的 `[dependencies]`）与 `Backend.Shell → Backend.Infra.ArchiRuntime`（壳的 `[dependencies]`，装配注入 runner）SHALL 在案，`desc` 各写一句用途；外部依赖（`serde_json` 与 `archi` 侧 `oxc_*` / `syn` / `sha2` 等）MUST NOT 连边。
- **`desc`**：一句中文用途（如 `Store → Workflow` 写「change 域记录的类型依赖」），MUST NOT 复制 `Cargo.toml` 段落位置。

#### Scenario: 边集合与 Cargo 声明逐条相等

- **WHEN** 枚举 16 个自研 crate 与壳的 `[dependencies]` 段内 workspace 内声明，与模型 `[[relation]]`（`from` 为后端元素者）比对
- **THEN** 两侧逐条相等（本期 50 条，`02` 段 10 条 + `03` 段 25 条 + `04` 段 14 条 + `05` 段 1 条）；`Backend.Infra.Watch` 与 `Backend.Core.Agent` 出边为零；`Backend.Shell` 出边 14 条

#### Scenario: dev 边零出现

- **WHEN** 检查模型内是否存在 `Backend.Core.Workflow → Backend.Core.Orchestration` 与 `Backend.Core.Orchestration → Backend.Infra.Store` 两条
- **THEN** 两条均不在模型内（它们来自 `[dev-dependencies]`）；模型聚合后无 `cycle` 诊断

#### Scenario: 反向边在案且含父子禁边检查

- **WHEN** 查询 `Backend.Tools.ExportBindings` 的出边，并审查全部后端边是否含「子 → 父」
- **THEN** 出边恰为 `Backend.Shell` 一条（`desc` 说明为导出 bindings 而依赖壳）；全部后端边中零 `dependsOnAncestor` 形态（`ArchiRuntime` 的三条边全为「infra → core / 同层」，其余后端边均不含「子 → 父」）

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

### Requirement: 前端关系只取 import 证据
前端关系 SHALL 只由**已声明元素覆盖范围内**文件的 `import` 语句证成，MUST NOT 凭语义直觉连边：

- **目标归属**：被 import 的路径 SHALL 按「最具体已声明元素」归属（`@/components/ui/button` → `Components.Ui`；`@/components/standard/drawer` → `Standard.Drawer`；`@/components/agent`（barrel）→ `Components.Agent`；`./flow` / `../renderers` 一类目录 specifier 由解析器的 index 折叠落到 `<dir>/index.ts`，归属与折叠前被打到的文件同元素；`@/types/generated/bindings` → **`GeneratedBindings`**）。
- **命令面边（本变更改写）**：`types/generated/bindings` 的 `import` SHALL 映射为**命令面依赖**，指向 **`Desktop.GeneratedBindings`**（`desc` 写明「经生成的 IPC 绑定取数与调用」）——这是前端对「后端命令面」的唯一合法边来源（逻辑关系仍是「前端依赖后端命令面」，代码关系是「前端 → 生成物」；生成物自身的上游不声明，见下条）。**该映射不再落 `observations`**：生成目录已由中继元素持有归属（`path` = 生成目录），扫描解析出目标文件后 `OwnerIndex` 命中该元素 ⇒ 12 条命令面边**有证据、即兑现**。`src/lib` / `src/hooks` 未被建模，故壳层对命令面的依赖仍不可见（已知缺口，见裁定记录 `§8`）。
- **生成链不声明**：`Desktop.GeneratedBindings → Backend.Shell`（或 core 侧任一元素）MUST NOT 出现在模型内——生成器读 `#[tauri::command]` 与 DTO 不是 `import` 事实，声明即永久 `unfulfilledDeclaration`；要表达它得先有「生成链对账」判据（独立能力）。
- **不解析面零边**：指向 `hooks/`、`lib/`、`types/dto` 的 `import` MUST NOT 产生关系（本期不解析）；`Desktop.Views.Welcome` 一类「只经 hooks 取数」的元素因而可无后端边。
- **包含与自环**：子元素归属由 FQN 表达，MUST NOT 连边；`from == to` 的自环 MUST NOT 出现（同元素内部互引不建边）——**12 个目录模块入口的 re-export 正是这一条**：入口与被聚合的直属文件同属一个元素，故补入口**零新边**；生成目录内的三个生成文件同属 `GeneratedBindings`，其互引同样零边。
- **父 → 子的 import 边合法**：`Views.Changes → Views.Changes.Flow`（详情页组装流程画布）是装配依赖，不是包含；禁的只是「子 → 父」。
- **目录模块作端点仅限既有 barrel 一例**：13 个目录型 `path` 的元素中唯一**由入口 re-export 产出端点边**的是 `Desktop.Components.Agent`（其入口 `components/agent/index.tsx` 重导出 3 个子元素的导出，且有 **5** 个元素 import 它）；其端点边 SHALL 恰为 **8 条**——3 条出边（`index.tsx` 重导出 `AgentInput` / `AgentSessionView` / `SessionPanel`）+ **5** 条入边（`Views.AgentDebug` / `Views.Changes.Agent` / `Views.Changes.Flow` / `Views.Config` / `Views.Explores` import `@/components/agent`）。其余三个容器（`Views` / `Components` / `Standard`）在本基线不持 `path`，故 MUST NOT 出现在任何关系的任一端点上（若未来给容器填 `path`，它可以作为端点，但子元素对它的依赖会触发 `dependsOnAncestor`）；其余 12 个目录型根元素的 **re-export 不产出任何端点边**（目标全在本元素直属文件内、自边被丢弃；若出现即说明有跨元素 / 跨子元素 re-export）——该 12 个元素自身作为普通元素仍可有其它 `import` 关系（如 `Views.Changes → Views.Changes.Flow`），MUST NOT 把本条读成「它们不得参与任何关系」。**生成物中继元素只作 `to`**：12 条入边、**零出边**（生成文件不自写 `import` 到其它元素）。
- **计数恒等式**：前端边 SHALL 为 **74 条 / 25 个源**，且 MUST 满足 `74 = 66（叶 → 叶）+ 8（barrel 端点边）`；若某次落笔得到 66，说明这 8 条被漏掉（判据自相矛盾），MUST NOT 以「容器不入边」为由删减——要改只能改本要求的字段规则或映射规则（撤销 `Components.Agent` 的目录模块入口），不能在实现期折中。**12 条命令面边计入 66**（它们的 `from` 是叶、`to` 是叶），改指向不改变总数。

#### Scenario: 每条边可指到 import 语句

- **WHEN** 逐条核对 74 条前端边（25 个源）
- **THEN** 每条均能在其 `from` 元素覆盖范围内的某文件里找到对应 `import`（证据清单在 change 报告留痕）；反向抽查「有 import、无关系」的跨元素引用为零——唯一例外是裁定记录 `§8` 登记的**既有边面缺口**（11 条已建元素间的跨元素 `import` 未声明，其中 `Views.Changes.Flow → Views.Changes` 是「子 → 父」形态、声明即 `dependsOnAncestor` 停摆，故补齐须另开 change），缺口 MUST 单列且 MUST NOT 在本变更内补齐；12 个目录入口的 re-export 属「同元素内互引」，MUST NOT 被算进这 11 条

#### Scenario: 命令面边恰一处来源且已兑现

- **WHEN** 检查全部指向 `Desktop.GeneratedBindings` 的前端边，并同时审查报告的 `observations`
- **THEN** 恰 **12** 条，其来源文件均 import 了 `types/generated/bindings`（`Views.Agents` / `Views.AgentDebug` / `Views.Architecture` / `Views.Changes` / `Views.Changes.Flow` / `Views.Changes.Agent` / `Views.Config` / `Views.DbInspector` / `Views.Explores` / `Views.Info` / `Components.Agent.AgentSessionView` / `Components.Agent.SessionPanel` 一类），MUST NOT 存在以 `hooks` / `lib` 为唯一证据的命令面边；`observations` 内 MUST NOT 出现这 12 个元素对（有主 ⇒ 兑现），MUST NOT 出现 `GeneratedBindings` 的任何出边

#### Scenario: 目录模块端点边恰为 barrel 的 8 条

- **WHEN** 统计模型内全部以 `Desktop.Components.Agent` 为任一端点的前端关系，并另查其余目录型根元素是否有由 re-export 产出的端点边
- **THEN** 前者恰 8 条：出边 `AgentInput` / `AgentSessionView` / `SessionPanel`，入边 `Views.AgentDebug` / `Views.Changes.Agent` / `Views.Changes.Flow` / `Views.Config` / `Views.Explores`；后者（其余 12 个目录型根）**零 re-export 产出的端点边**——它们的目标全在本元素内、自边被丢弃（这 12 个元素自身作为普通元素仍可有其它 `import` 关系）；`Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard` 零端点，前端边总数 74 = 66 + 8

#### Scenario: 不解析面零边与自环零出现

- **WHEN** 审查模型内前端边集合
- **THEN** 不存在仅由「import `@/hooks/...`」「import `@/lib/...`」「import `@/types/dto`」证成的边；`from == to` 的自环零条；`Components.Ui` 只作为被依赖方出现（出边为零，其内部互引与入口的 `export *`（实测 **41** 条）均不建边）；`GeneratedBindings` 只作为被依赖方出现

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

### Requirement: 模型与裁定记录的可检索性

基线落位后，既有两个只读工具面（`archi_search` / `archi_module`）SHALL 在**零代码改动**下直接检索到模型内容，MUST NOT 需要新增命令、工具、索引或字段：

- **元素检索**：关键词 SHALL 匹配元素 FQN / `summary` / `metadata` 值拼合文本（ASCII 大小写不敏感子串 + 驼峰分词），故 `Backend.Core.Archi` 一类元素 SHALL 可被 `archi` 关键词命中，返回薄条目（`fqn` / `kind` / `gate` / `summary`）。
- **入口文档检索（本变更换面）**：文档检索语料 SHALL 为「`path` 非空元素的**在盘入口文档载体**」——`api = declared` 取派生 `contractPath`、`api = none` 取 `doc` 声明，条目退化为**一条 repo 相对路径字符串**（`ArchiSearchResult.doc: Vec<String>`），`scope` 词为 `elements` / `doc` / `all`；命中判据仍只吃路径与文件名去扩展名（不读正文）。MUST NOT 把 ADR 路径写进元素 `doc` 强行关联。
- **裁定记录的抵达路径（本变更换面，显式承认）**：ADR（`decisions/*.md`）**退出 archi 自动检索语料**——它是原 `docs` 三源的 `text` 源（正文含元素 FQN 即自动关联），该来源随 `docs` 退役消失。ADR 的三条替代抵达路径 SHALL 为：① 入口文档（契约 md 或 `doc`）内的 markdown 链接；② 左栏文件树；③ 通用文件搜索（`grep` / README 索引）。本能力 MUST NOT 为 ADR 新增第四种检索来源，MUST NOT 引入 `specs ↔ element` 映射。
- **一跳定位**：`archi_module(<FQN>)` SHALL 给出该元素的 `dependsOn` / `dependedBy` / `children` / `doc`（单值，仅 `api = none` 有值）与 `modelFile` / `modelLine`（指向声明表头，可直接 `edit`），使 agent 能「查名 → 定位 → 改文件」闭环。
- **契约零变化**：本能力只是给两工具第一份非空语料，其注入矩阵、只读档位与响应形状的其余部分 MUST NOT 因本变更改变（`docs` / `warnings` 两个位次的退场与 `doc` 的进场除外）。

#### Scenario: 关键词检索命中元素与入口文档

- **WHEN** 以 `query = "archi"`、`scope = all` 调用 `archi_search`
- **THEN** `elements` 含 `Backend.Core.Archi`、`Backend.Infra.ArchiRuntime`（`kind = module`、`gate = off`、`summary` 非空）与 `Desktop.Views.Architecture`；`doc` 含 `.dev-team/architecture/models/Infra/Backend.Infra.ArchiRuntime.md`（路径字符串，零四字段、零正文）

#### Scenario: ADR 不再自动入语料

- **WHEN** 以 `query = "granularity"`（只出现在 `decisions/0001-model-granularity.md` 的文件名与正文内）调用 `archi_search(scope = "doc")`
- **THEN** 零条目——`decisions/**` 不在入口文档语料内；该 ADR 仍可经 ① 入口文档链接 / ② 文件树 / ③ 通用文件搜索抵达，三条路径均不改变检索语料

#### Scenario: 单元素详情给出一跳邻域与定位字段

- **WHEN** 调用 `archi_module(element = "Backend.Core.Archi")`
- **THEN** `dependsOn` 恰一条 `Backend.Core.Foundation`，`dependedBy` 含 `Backend.Infra.AgentRuntime`、`Backend.Infra.ArchiRuntime` 与 `Backend.Shell`，`children` 为空，`doc` 为 `null`（该元素 `api = declared`）；`element.modelFile` = `.dev-team/architecture/graph/model/02-backend-core.toml` 且 `modelLine` 指向该元素表头行

### Requirement: 覆盖判据的机械核对与漂移纪律
元素的完整性与关系的证据性 SHALL 可**机械核对**（不靠人读图判断），核对口径恰为三条：

| # | 核对 | 判据 |
|---|---|---|
| 1 | 双向覆盖 | 判据命中的 crate 目录 / 视图目录 / 视图内子域 / 共享组件文件 / `components/ui/` / **生成物目录** 集合 == 模型叶元素 `path` 集合（无漏无多；**既有已知缺口**单列、不计入判红、其余零差集——本期三条：`crates/tools/specta-zod-patched`、`components/file/file-viewer.tsx`、`views/architecture/agent/`，与边面缺口清单同批登记在裁定记录 `§8`） |
| 2 | 关系证据 | 后端逐边等于 `Cargo.toml` `[dependencies]` 的 workspace 内声明集；前端逐边可指到 `import` 语句（**命令面边**同样有证据：声明式约定 + 生成物目录的中继元素归属 ⇒ 12 条 `to = GeneratedBindings` 的边由扫描面命中，MUST NOT 再落 `observations`） |
| 3 | 图自检 | `archi_graph` 正常态、`diagnostics` 空、`warnings` 空 |

- **「生成物目录」是第 4 类覆盖判据（本变更新增）**：`packages/desktop/src/types/generated/` 必须恰由 `Desktop.GeneratedBindings` 持有（`kind = module` / `api = none` / 零 `entry` / 零出边）；该判据的正当性不是「觉得该有个元素」，而是「不归属则目标不可归属、`apis` 在 12 条最强名字面上永远判不了」——引用该目录的文件是既建元素（视图与组件），归属它使代码关系与逻辑关系的差被一次消除。MUST NOT 用该条为「其它无主目录」开脱（新增此类元素须改本 requirement 并同批计数）。
- 本期核对 SHALL 以**命令 + 留痕**执行（当次 change 的 `reports/archi/` 核对留痕内），MUST NOT 把本仓模型塞进 `crates/core/archi/tests/corpus/**` 作语料——crate 语料必须自足可移植，耦合本仓内容会让 crate 单测随仓库演进变红。机制化（漂移判定进流程门禁）归 `desktop-archi-gate`；本能力只定义模型内容与核对判据。
- **漂移纪律**：新增 / 删除 crate、视图、视图内子域、共享组件、**生成物目录**，或新增跨元素 `import` 依赖时，SHALL 在同一 change 内同步模型（元素 / 关系 / `path`），MUST NOT 留待「下次整理」；判据之外的元素与关系 MUST NOT 存在（「觉得该有」不是判据）。
- **「同一 change 内同步」的核对口径**：当 change 新增 crate 时，核对 SHALL 同时看三件事——元素与容器归属在案、该 crate 的 `[dependencies]` 边逐条在案、涉及文件的计数（元素 / 关系）同步为同值；三者缺一即判不合格（只补元素不补边、或只改模型不改计数，都是漂移）。已知缺口清单 SHALL 只含「先于该 change 存在」的条目，MUST NOT 用「已在缺口清单里」为本次新增项开脱。本期前端边面缺口 SHALL 逐条列在裁定记录 `§8`（11 条已建元素间的跨元素 `import` 未声明），普查口径为「`06` 已建元素覆盖范围内文件的跨元素 `import`」与「`[[relation]]` 集合」两侧求差；缺口是既有事实、MUST NOT 被抹成零差集结论。

#### Scenario: 双向覆盖零差集

- **WHEN** 以判据枚举两侧集合并求差集
- **THEN** 两个方向差集均为空（含生成物目录 ↔ `Desktop.GeneratedBindings` 一条）；任一新增目录 / 文件未声明即出现非空差集，核对失败（唯一例外为裁定记录 `§8` 的既有已知缺口清单：`crates/tools/specta-zod-patched`、`components/file/file-viewer.tsx`、`views/architecture/agent/` 三条 SHALL 各自单条出现，MUST NOT 被算作本变更的差集，也不得掩盖其它差集）

#### Scenario: 判据之外零元素零边

- **WHEN** 审查模型内元素与关系的来源
- **THEN** 每个元素可归属到某条覆盖判据（crate / 视图 / 子域 / 共享组件 / `ui` / 壳 / 容器 / **生成物目录**），每条关系可归属到 `Cargo.toml` 声明或 `import` 语句；无「直觉元素」与「直觉边」

#### Scenario: 漂移在同一变更内补齐

- **WHEN** 某 change 新增一个视图并新增一条跨视图 `import`
- **THEN** 该 change 的交付内含新增视图元素与其关系；未补齐时双向覆盖核对与「有 import 无关系」抽查同时失败

#### Scenario: 新增 crate 的三件套核对

- **WHEN** 对新增 `crates/infra/archi` 的 change 执行覆盖核对
- **THEN** 三件事同时成立：`Backend.Infra.ArchiRuntime` 元素与 `Backend.Infra` 容器归属在案；`archi-runtime` 的三条 `[dependencies]` 边与壳指向它的那条边逐条在案；`03` 段 8 元素 / 24 关系与全基线 55 / 123 在模型表头、计数表与 ADR `§9` 三处同值——缺任一件即不合格

#### Scenario: 生成物目录的归属判据单独成立

- **WHEN** 审查 `packages/desktop/src/types/generated/` 的归属与它的关系面
- **THEN** 该目录恰由一个元素持有（`Desktop.GeneratedBindings`，`kind = module` / `api = none` / `path` 指向该目录 / 零 `entry` / 零出边）；12 条入边全为「前端元素 → 该元素」；把它从模型移除会让 12 条边退回 `observations`（即本条判据的存在理由），MUST NOT 以「生成物不该建模」为由删除它而不改本 requirement

### Requirement: 本仓架构域看护配置与排除留痕
本仓库 SHALL 落位一份**架构域看护配置** `<archi_dir>/config.json`（本期落点 `.dev-team/architecture/config.json`），内容 SHALL 恰为扫描排除一条：

```json
{ "exclude": ["openspec/**"] }
```

- **字段面只用 `exclude`**：本次不引入 `ignore`（零豁免条目）——配置缺失与「有配置但 `ignore` 为空」在语义上等价，故 MUST NOT 为凑形态写空 `ignore` 数组。
- **MUST NOT 带 `$schema` 键**：该文件的读取面是 `desktop-archi-drift`「架构域看护配置」的严格解析（`deny_unknown_fields`，只登记 `ignore` / `exclude` 两键，`$schema` 既无 `rename` 也无容忍分支）；写 `$schema` 会让配置解析直接 `Err`，同时打断漂移命令、门禁 runner 与文件树三条消费面。本文件与工作区 `.dev-team/config.json`（带 `$schema`）形态不同，两者 MUST NOT 类比照抄。
- **排除理由**：`openspec/` 下存在**未被 gitignore** 的源文件（实测 `openspec/changes/archive/2026-09-28-agent-component-ai-sdk/prototypes/{index,agent-input,agent-messages}.tsx` 三个原型），它们不在 `decisions/0001-model-granularity.md` §7 的封闭排除面内、也不被默认测试面约定命中，故必须经配置排除，MUST NOT 以「代码里写死一条 `openspec/` 前缀」替代（那会让「什么进扫描面」变成第二套判据）。
- **连带留痕（必须如实登记，不是零改动）**：该文件生效后，上述三个文件在漂移报告中由 `scan.unmatchedFiles[]` 移入 `scan.excluded[]`（`{ file, rule }`，`rule = "openspec/**"`）——`unmatchedFiles` −3 / `excluded` +3；文件树的枚举面（`desktop-archi-file-tree`「枚举面与漂移判定面逐条一致」）随之同源变化（实测进树文件 667 → 358 中 −3 归此、−306 归测试面约定）。判定规则、`status` 推导与报告结构零变化。
- **模型资产零变化**：该配置 MUST NOT 引起任何模型改动——元素 / 关系 / `path` / `gate` / 计数（53 元素 / 120 关系、`06` 段 30 / 71）与裁定记录 `§9` 复算表逐字不变；`views/architecture/**` 已是单元素 `Desktop.Views.Architecture`，本变更在该目录内新增的 `components/dashboard/file-tree.tsx` / `hooks/use-archi-file-tree.ts` 不建元素、不贡献新边（视图内 `lib/` 与 `hooks/` 的依赖计入该视图元素）。
- **工作区配置零触碰**：本文件 MUST NOT 被工作区配置 crate 读取；`.dev-team/config.json` 的 `KNOWN_KEYS`、`config.schema.json` 镜像与前端 config 页零变化（归属面写死：工作区配置管执行，架构域配置管看护策略）。

#### Scenario: 配置文件在案且形态正确

- **WHEN** 读取 `.dev-team/architecture/config.json`
- **THEN** 内容为 `{ "exclude": ["openspec/**"] }`（单键、单条、目录形 glob）；`grep '$schema'` 该文件零命中；`archi_drift` 与 `archi_file_tree` 均正常返回（配置解析零 `Err`）

#### Scenario: 排除生效与报告留痕

- **WHEN** 在真仓执行全量漂移检查与文件树取数
- **THEN** 漂移报告 `scan.excluded[]` 含 `openspec/changes/archive/2026-09-28-agent-component-ai-sdk/prototypes/{index,agent-input,agent-messages}.tsx`（`rule = "openspec/**"`），这三条 MUST NOT 出现在 `scan.unmatchedFiles[]`；文件树中 `openspec/` 前缀下零节点

#### Scenario: 模型与计数零漂移

- **WHEN** 对比配置加入前后的模型资产与计数复述
- **THEN** `graph/model/` 六个文件逐字不变（53 元素 / 120 关系、`06` 段 30 / 71、`gate` 全 `off`）、`decisions/0001-model-granularity.md` 的 `§9` 复算表逐字不变；`archi_graph(root)` 仍为正常态（零诊断、零告警）

#### Scenario: 工作区配置零影响

- **WHEN** 审查工作区 `.dev-team/config.json`、`crates/core/config` 的 `KNOWN_KEYS` 与 `config.schema.json` 镜像
- **THEN** 三者与本变更前逐字一致；架构域配置只经 `foundation::layout::archi_config_path` 派生路径读取，未被工作区配置 crate 读取

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/graph/model/01-app.toml` | 包根与域容器 | `App`（`package`，**零 `doc`**：两份根文档由仓库结构表达、不进模型）、`App.Backend`、`App.Frontend`；零关系；`docs` 一行删除（与字段白名单同批，删后文件其余字节不变） |
| `.dev-team/architecture/graph/model/02-backend-core.toml` | core 引擎侧分层 | `Backend.Core` 容器 + 7 crate 元素；9 条 core 内边（`foundation` 与 `agent` 无出边，其余 core crate 只向内依赖） |
| `.dev-team/architecture/graph/model/03-backend-infra.toml` | infra 适配侧分层 | `Backend.Infra` 容器 + **7** crate 元素（新增 `ArchiRuntime`，`path` 指 `./packages/desktop/src-tauri/crates/infra/archi/`、`gate = off`、中文 `summary`）；**24** 条边（新增 `ArchiRuntime → Core.Archi` / `Core.Foundation` / `Core.Orchestration`；`store → workflow` 跨界边与其余 21 条不变） |
| `.dev-team/architecture/graph/model/04-backend-shell.toml` | Tauri 壳 | `Backend.Shell`（`path` = `src-tauri/src/`）+ **13** 条装配出边（新增 `→ Backend.Infra.ArchiRuntime`，`desc` 写「架构门禁步骤的 runner 构造与注入」）；加一行 `entry = "./packages/desktop/src-tauri/src/lib.rs"`（单值、`./` 前缀、落在 `path` `./packages/desktop/src-tauri/src/` 之内）；`kind` / `gate` / `path` / `summary` 与 13 条出边逐字不变，表头计数仍为「1 元素 / 13 关系」 |
| `.dev-team/architecture/graph/model/05-backend-tools.toml` | 工具层模型数据 | `Backend.Tools` 容器 + `ExportBindings` + **`ArchiApiGen`** 三元素 / 3 关系；反向边 `ExportBindings → Backend.Shell` 与 `ArchiApiGen → Core.Archi` / `Core.Foundation` 各一句中文 `desc`；两个工具 crate 的 `api = "none"` 与一行 `entry`（`.../crates/tools/export-bindings/src/main.rs` / `.../crates/tools/archi-api-gen/src/main.rs`）**保留不动**（`doc` 行属数据面后置：两份 README 尚未创建，写入即 `docNotFound`）；3 条关系与表头计数（3 元素 / 3 关系）逐字不变 |
| `.dev-team/architecture/graph/model/06-frontend.toml` | 前端视图与组件层 | 30 元素 = **3 容器**（`Views` / `Components` / `Standard`）+ **27 叶**（`Shell` / 9 视图 / 3 子域 / 12 共享组件 / `Components.Agent`（`kind = "module"`、`path = ./packages/desktop/src/components/agent/`、**零 `entry`**）/ `Ui`）+ **71 条 import 边**（24 个源；`Ui` 恒为被依赖方，`Components.Agent` 的 3 出 / 4 入共 7 条 barrel 端点边）；表头注释为「3 个容器」 |
| `.dev-team/architecture/graph/model/{01-app,02-backend-core,03-backend-infra}.toml` | 其余模型数据 | 零改动（元素 / 关系 / `path` 逐字不变；`gate` 全 `off` 不动；03 段 8 / 24 不变；`entry` 零行——单文件根与 14 个 `src/lib.rs` 命中的 crate 均由约定默认覆盖） |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 粒度与口径裁定 | §3 为「容器 `path` 恒空（零例外）；barrel 是目录模块的入口，不是容器的特权」（7 条端点边与「父 import 子合法」两句保留）；§1 / §9 计数为 53 / 120（容器 9 + 叶 44、前端 71）、后端 49、`Shell` 出边 13、`05` 段 3 / 3、`06` 段 30 / 71、barrel 端点边 3 出 + 4 入 = 7；§2 子域计数 `flow` 16 / `renderers` 8 / `agent` 4、ui 39 文件、`views/changes/components` 2 文件；`entry` / `api` 是字段面扩容、不构成新粒度判据，故 ADR MUST NOT 为此新增判据条目 |
| `openspec/changes/**/reports/**`（本 change 内） | 核对留痕 | 双向覆盖差集、后端边逐条比对、前端边 import 证据清单三份结果 |
| 核对口径（命令 + 留痕） | 双向覆盖比对 | `crates/{core,infra,tools}/<dir>/` 目录集合 ↔ 元素 `path` 集合（自研 16 ↔ 16，`specta-zod-patched` 单列差集）；`archi_graph(root)` 正常态 53 / 120 零诊断零告警 |
| `crates/core/archi/**`（模型读面） | 只读消费方 | `parse_dir` 聚合、`ModelGraph` 校验、`dto` 投影与结构诊断零改动（本变更只在同 crate 新增 `scan/` / `drift/`）；模型 MUST NOT 因新增扫描面扩字段 |
| `src/views/architecture/**` | 画布 | 只被使用：`/architecture` 正常态渲染 53 节点 / 120 边；视图内 `lib/` 与 `hooks/` 不建元素（粒度 ≠ 解析面），本变更新增的 `lib/drift-marks.ts` 与 `hooks/use-archi-drift.ts` 依赖计入 `Views.Architecture` |
| `.dev-team/architecture/config.json`（新增） | 架构域看护配置 | `{ "exclude": ["openspec/**"] }`；**不带 `$schema`**（读取面 `deny_unknown_fields` 只认 `ignore` / `exclude`）；生效后 `openspec/` 下三个原型 tsx 由 `unmatchedFiles[]` 移入 `excluded[]` |
| `.dev-team/architecture/graph/model/**`（一级六 toml）/ `decisions/0001-model-granularity.md` | 模型与裁定记录（零内容改动） | 元素 / 关系 / `path` / `gate` / 计数与 ADR 复算表逐字不变；ADR §1 / §2 / §3 / §9 的计数与口径本变更零触及（契约目录不在其计数面内） |
| `.dev-team/architecture/models/<分层目录…>/**`（契约资产落点） | 契约资产 | 不在 `graph/model/` 内 ⇒ 不进模型收面 |
| `.dev-team/architecture/graph/INDEX.toml`（契约索引迁移落点） | 迁移 | 由 `<archi_dir>/api/INDEX.toml` 搬入并重生成；不在 `graph/model/` 内 ⇒ 不进模型收面，`modelHash` 零变化 |
| `.dev-team/architecture/api/**` | **删除** | `api` 段退役；迁移后该目录不存在（缺席由迁移动作与目录树读数守，不进 `api:check` 的枚举面） |
| `packages/desktop/src/views/architecture/**`（见 `desktop-archi-file-tree`） | 画布（零模型漂移） | 该目录已是单元素 `Desktop.Views.Architecture`；新增 `components/dashboard/file-tree.tsx` 与 `hooks/use-archi-file-tree.ts` 不建元素，其 import 计入该视图元素（计数零变化） |

### 模块增量：`docs` → `doc` 字段换面（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 裁定记录 | 文件本体留在盘上；`archi_decisions_dir` / `archi_decisions_rel_dir` / `DECISIONS_DIR_NAME` 三个派生符号已删除 ⇒ 程序化访问面归零（将来需要须重新引入单点，MUST NOT 手写字面量） |
| `.dev-team/architecture/models/Infra/Backend.Infra.ArchiRuntime.md` + `.schema.json` | 试点契约 | 零改动——它是第六段唯一零判据样本，也是 `enabled` 判据的唯一在案证据（在盘且含 `api-op` / `api-types` fence） |
| `crates/core/archi/src/model.rs` | 字段面 | `Element.doc: Option<String>`（缺省 `None`）；`docs: Vec<String>` 已删 |
| `crates/core/archi/src/parse/toml.rs` | 字段白名单 | `RawElement` 含 `doc: Option<String>`、不含 `docs`；`deny_unknown_fields` 主体不变（`docs` 写成即 `unknownField`；`doc` 写成数组由 serde `invalid type` 归 `invalidValue`） |
| `crates/core/archi/src/api/paths.rs` | 载体派生单点 | declared → `contract_path`；none → `doc` 归一后 join root（形态校验复用 `normalize_root` + `is_repo_relative`，后者提 `pub(crate)`） |

### 模块增量：生成物中继元素与计数写实（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/graph/model/06-frontend.toml` | 前端模型数据 | **+1 元素** `Desktop.GeneratedBindings`（`module` / `gate = off` / `api = none` / `path = ["./packages/desktop/src/types/generated/"]` / `summary` 中文一行 / 无 `entry` / 无 `doc`）；**12 条关系** `to = "Backend.Shell"` → `to = "Desktop.GeneratedBindings"` 且 `desc` 微调为「经生成的 IPC 绑定取数与调用」；表头注释「30 元素 / 72 关系」→「**32 元素 / 74 关系**」与元素构成行（含共享组件 13、生成物中继 1） |
| 其余五个模型文件 | 零改动 | `01` / `02` / `03` / `04` / `05` 的元素、关系、表头计数逐字不变 |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 裁定记录 | `§1` / `§9` 计数写实（53 / 121 → **55 / 123**（容器 9 + 叶 46）；`06` 30 / 72 → **32 / 74**；`§9` 的前端恒等式 65 + 7 = 72 → **66 + 8 = 74**）；`§8` 的「命令面边落 `observations`」段改写为「已归属生成物中继元素 ⇒ 边即兑现」；新增「生成物目录」覆盖判据一行与「上游生成链不声明」的理由一行 |
| `.dev-team/architecture/graph/INDEX.toml` | 生成物（非手改） | `pnpm api:export` 重导：条目 45 → **46**（新元素 `status = "absent"`、`types = 0`、`ops = 0`） |
| `crates/core/archi/src/scan/owner.rs` | 归属判据（零改动） | 新元素走既有最长前缀；`gate = off` 的文件仍计入 `unmatchedFiles[]`（本仓 3 个生成文件因此仍在 `unmatchedFiles` 内——**报告字段集**零变化，MUST NOT 被读成「归属没生效」；`unmatchedFiles[]` 的**条目集合**另含本变更新增 3 源、计数 412 → 415，验收口径见 `desktop-archi-drift`「报告结构与 status 五值」的条目级账目） |
| 本能力实测段（spec 面） | 改 | 55 / 123（容器 9 + 叶 46）、`06` 32 / 74、前端恒等式 74 = 66 + 8、`observations` 62 → **50**、`docMissing` **35 → 36**（spec 旧读数 43 是两次变更之前的数）；并写明「53 / 120 与 30 / 72（ADR 为 53 / 121）的既有陈旧由本变更同批校正」 |

### CLI: 核对命令（本能力「命令 + 留痕」口径）

| 命令 | 用途 | 本变更期望读数 |
|---|---|---|
| `archi_graph(root)` | 元素 / 关系 / 诊断 | `elements = 55`、`relations = 129`、`diagnostics = []` |
| `archi_drift(root, "full")` | 覆盖 / 归属 / 契约判据 | `observations` = 53（52 后端 + 1 既有边面缺口）、`apiFindings` 的 `docMissing` = 39、`model.warnings` = 6 条 `noPath`（纯容器面）、`status = clean`、`passed = true`；`scan` = `scannedFiles` / `unmatchedFiles` 412 → **415**、`excluded` 341 → **352**、`matched` 0、`unresolved` 0（候选 = `scannedFiles + excluded`：753 → **767** 自洽）——**既有 `excluded[]` / `unmatchedFiles[]` 条目零增删改、新增条目全部命中既有规则**（+3 源文件落 unmatched / +11 测试与语料落 excluded，逐条点名见 `desktop-archi-drift`「报告结构与 status 五值」的条目级账目），故 `scan.unmatchedFiles` 仍含 3 个生成文件（`gate` 全 `off` 的既有分支）；MUST NOT 用三面计数相等验收归属（判定口径见 `desktop-archi-drift`「报告结构与 status 五值」） |
| `archi_file_tree(root)` | 文件树归属标记 | 生成目录的三个文件呈 `FileTreeMark::elementRoot` 归属（元素根标记），不再是「无主」 |
| `pnpm api:export` | 契约索引与生成物重导 | `graph/INDEX.toml` 45 → 46 条（新元素 `status = absent`）；`api:check` 零 diff |

### 模型增量：core 通知 crate 与一条前端 import 边（backend-notification-hub）

| 文件 | 增量 | 读数 |
|---|---|---|
| `02-backend-core.toml` | 新元素 `Backend.Core.Notification`（`kind = "module"`、`gate = "off"`、`path = ["./packages/desktop/src-tauri/crates/core/notification/"]`、一行中文 `summary`，零 `entry` / 零 `api` / 零 `doc`）+ 关系 `Orchestration → Core.Notification`（「终态与停等更新投影为通知词表」） | 8 / 9 → **9 / 10** |
| `03-backend-infra.toml` | 关系 `Store → Core.Notification`（「收件箱记录字段复用通知词表并实现落库 sink」） | 8 / 24 → **8 / 25** |
| `04-backend-shell.toml` | 关系 `Shell → Core.Notification`（「通知命令面装配扇出点与事件投影」） | 1 / 13 → **1 / 14** |
| `06-frontend.toml` | `Desktop.Shell` 的 `path` 追加 `./packages/desktop/src/components/notification-bell.tsx`（文件随元素，非新元素）+ 关系 `Shell → Components.Standard.Drawer`（「收件箱抽屉复用标准抽屉」） | 32 / 74 → **32 / 75** |
| `.dev-team/architecture/graph/INDEX.toml` | `api:export` 重生成（勿手改） | 机械面 |
| `decisions/0001-model-granularity.md` | `§1` / `§9` 复算表与 `§3` 已知缺口旁证随计数换段 | 同上 |

### 判据面（零变化，backend-notification-hub）

| 面 | 理由 |
|---|---|
| 覆盖判据四档 / 关系取数口径（`[dependencies]`、`import`） | 新元素与新边逐条命中既有判据（crate 粒度 / `[dependencies]` 段内 `{ workspace = true }` / `import` 证据），未新增任何判据档 |
| 字段纪律（`entry` 恰三处、`api = none` 恰三处、`doc` 仅 `api = none` 可写、`metadata` 全空） | 新元素零 `entry` / 零 `api` / 零 `doc` / 零 `metadata`，三处计数不变 |
| 前 11 条「已知缺口」登记 | 本 delta 只新增 `Shell → Components.Standard.Drawer` 一条**已声明**边，缺口清单其余条目（含 `Views.Changes → Components.Standard.Drawer`）逐字不动 |

### 模块增量：纯分组容器改 composite 与读数写实（archi-model-path-and-silent-trap）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/graph/model/02-backend-core.toml` | 基线数据（1 行） | `Backend.Core` 的 `kind` `package` → `composite`；`path` 仍空；表头 9 / 10 与其余 8 元素逐字不变 |
| `.dev-team/architecture/graph/model/03-backend-infra.toml` | 基线数据（1 行） | `Backend.Infra` 的 `kind` `package` → `composite`；表头 8 / 25 与其余 7 元素逐字不变 |
| `.dev-team/architecture/graph/model/05-backend-tools.toml` | 基线数据（1 行） | `Backend.Tools` 的 `kind` `package` → `composite`；表头 3 / 3 不变（两个工具 crate 仍 `package`） |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 裁定记录 | §2 末段：分层容器「同为 `package`」→「纯分组容器 `kind = "composite"`」；§3 首句：六个容器拆两组（`composite` 纯分组 / `domain` 业务聚合），删「`composite` 本仓当前无实例」 |
| `.dev-team/architecture/graph/model/{01-app,04-backend-shell,06-frontend}.toml` | 零改动 | 包根 / 壳 / 前端三文件的元素、关系与表头计数逐字不变 |

### CLI: 核对命令（本能力「命令 + 留痕」口径）

| 命令 | 用途 | 本变更期望读数 |
|---|---|---|
| `archi_graph(root)` | 元素 / 关系 / 诊断 | `elements = 55`、`relations = 129`、`diagnostics = []`（不变） |
| `archi_drift(root, "full")` | 覆盖 / 归属 / 契约判据 | `model.warnings` = **0 条**（六个容器 = 3 `composite` + 3 `domain`，空 `path` 合法）；`observations` = 53、`docMissing` = 39、`status = clean`、`passed = true`、`scan.*` 三项逐字段不变 |
| `archi_module(root, "Backend.Core")` | 单个元素邻接 | `kind = "composite"`、`hasPath = false`、出边 / 入边与迁移前相同 |
| `pnpm api:export` / `api:check` | 契约索引与生成物 | `INDEX.toml` / `.schema.json` / `.i.*` 零 diff（`kind` 不进索引） |

### API / Component: 零改动面

| 项 | 描述 |
|---|---|
| 模型 DTO / 画布 / 文件树 | `kind` 只影响元素树图标（`composite → LayersIcon` 已就位）；文件树按 `path` 非空判，六个容器仍不出节点 |
| 契约面判据 | `path` 空 ⇒ `contract_path` 不派生；`docMissing` 39 与 `api = none` 三处留白不变 |

### 模块增量：契约资产面与基线读数（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/graph/model/*.toml` | 数据面（**零改动**） | 55 元素 / 129 关系 / `gate` 全 `off` / 三处 `api = none` 逐字不变；本变更不动模型 |
| `.dev-team/architecture/models/**` | 资产面（**零正文改动**） | 11 份 `<叶段>.md`（文档）+ 11 份 `<叶段>.schema.json`（接口）在盘；`doc` 使用仍为 0 |
| `.dev-team/architecture/graph/INDEX.toml` | 索引 | `declared` 的判定改判「schema 在盘」（本仓与改前同值 ⇒ 除头注释一句外逐字节不变）；`generated` 列与条目字典序零变化 |
| 本能力实测段（spec 面） | 读数随仓演进 | 判据面分母 49、`docMissing` **38**（35 条 `declared` 侧 + 3 条 `api = none` 侧，均因派生 md 不在盘）、其余九值 0、`status = clean`、`passed = true`；历史链末段由「0 + 36 = 36（分母 46）」推进为「0 + 38 = 38（分母 49，资产齐全 11）」 |

### 模块增量：三资产切换后的基线读数

| 项 | 改前 | 改后 |
|---|---|---|
| `path` 非空元素 | 49 | 49 |
| 资产齐全（文档 + 接口都在盘） | 11（md 曾兼作接口真相） | 11（文档与接口分列两份） |
| `apiFindings` | 38（全 `docMissing`） | 38（全 `docMissing`，`message` 文案换面） |
| `api = none` 元素 | 3 | 3（均无 schema ⇒ 零 `apiUnexpected`） |
| `status` / `passed` | `clean` / `true` | `clean` / `true` |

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

