## MODIFIED Requirements

### Requirement: 基线落位与模型文件划分

架构模型基线 SHALL 落位 `<archi_dir>/graph/model/`（架构域根经 `foundation::layout::archi_dir` 派生、模型声明目录经 `archi_graph_model_dir` 派生，落点 `.dev-team/architecture/graph/model/`），MUST NOT 落到 `src/`、`docs/`、`openspec/specs/`、`<archi_dir>/models/`（契约资产目录）或任何其它位置。

模型 SHALL 划分为**六个一级文件**，文件名形如 `NN-<域>.toml`，字典序即聚合序，每个元素与每条关系 SHALL 恰在一处声明（跨文件或同文件重复即 `duplicateElement`）：

| 文件 | 内容 |
|---|---|
| `01-app.toml` | 两个包根 `Backend` / `Desktop`（`kind = "package"`，各持根路径） |
| `02-backend-core.toml` | `Core` 容器（`kind = "composite"`）+ core crate 元素（`package`） |
| `03-backend-infra.toml` | `Infra` 容器（`kind = "composite"`）+ infra crate 元素（`package`） |
| `04-backend-shell.toml` | Tauri 壳（命令面 / 装配 / bindings 导出） |
| `05-backend-tools.toml` | `Tools` 容器（`kind = "composite"`）+ `export-bindings` crate（`package`） |
| `06-frontend.toml` | 前端 `Shell` / 视图 / 视图内子域 / 共享组件 / 目录模块 `Components.Agent` / `Ui` / 生成物中继元素 `GeneratedBindings` + 三个容器（`Desktop` 包根在 `01`） |

**本 spec 不冻结任何计数**：元素与关系的数量、逐文件分布、前后端拆分均由 `archi_graph` / `archi_drift` 现算，`modelHash` 是唯一版本锚。

判据面 SHALL 恰为三条：① **逐条可加**（`duplicateElement` 零命中）；② 关系侧按取数口径分 **总关系 = 后端（`Cargo.toml` 的 workspace 内声明）+ 前端（`import` 证据）**，两种拆分 MUST 得同值；③ 前端边的构成 SHALL 为**元素 → 元素边 + `Desktop.Components.Agent` 的端点边**。其中 `06-frontend.toml` 的元素 = **三个容器** + 其余叶元素；`Desktop` 包根 SHALL 只在 `01-app.toml` 声明一次。

- **模型声明面与契约资产面 SHALL 按目录分家（本变更换面）**：模型声明面是 `<archi_dir>/graph/model/` 的**一级**——恰六个 `NN-<域>.toml`，MUST NOT 出现其他一级 `*.toml`；契约资产面是 `<archi_dir>/models/<分层目录…>/`——**只住 `<叶段>.md`（理由，无结构）**；**协议面（接口，手写真相）随入口同级**（`<入口目录>/<入口主干>.i.rs` / `.i.ts`，地址由元素的 `api` 字段三态给出：省略 = 由 `entry` 派生 / `"none"` = 显式标记尚未定义 i 文件 / 显式路径），布局与命名归 `desktop-archi-api`「契约资产形态与唯一手写真相」。**`<叶段>.schema.json` 已退役**——`models/` 下的 `*.schema.json` 不再是接口真相（存量死文件在盘，停读停写，数据清理在 change 之外）；本 spec 与判据面 MUST NOT 再把它读成契约资产。**契约索引 `INDEX.toml` 已删除**：`<archi_dir>/graph/` 一级只住 `model/` 子目录。
- **契约子树不计入模型计数**：`models/<分层目录…>/` 下的任何文件 MUST NOT 改变元素数 / 关系数 / `modelHash`——收面判据是「`graph/model/` 一级 + `.toml` 后缀」；**协议文件（源目录里的 `.i.*`）同样不在模型收面内**（它们进 `scan` 的依赖事实，不进 `modelHash`）。
- **关系归属**：每条 `[[relation]]` SHALL 声明在**其 `from` 元素所在文件**内。
- **无 `gate` 字段**：本基线内每个元素 MUST NOT 写 `gate`。
- **`summary`**：每个元素 SHALL 有一行中文职责说明，MUST NOT 用 FQN 字面复述自身名字。
- **`path`**：**模块必填（可多条）；包至多一条包根（0 条 = 纯容器，本基线六个容器全部留空）**；`composite` 选填。**本基线六个容器 SHALL 全部为 `kind = "composite"`**（`domain` 已退役）。`./` 前缀、repo 相对、目录以 `/` 结尾、文件精确到扩展名。容器填了即持文件、可作关系端点，但子元素依赖它会触发 `dependsOnAncestor`。`Desktop.Components.Agent` 与 `Desktop.GeneratedBindings` 均为 `kind = "module"` 的叶元素（`path` 为目录）。
- **`entry`（三态）**：每个 `path` 非空的 `package` / `module` 取**三态之一**：显式路径（repo 相对 POSIX + 源扩展名，须落在自身 `path` 内）/ `"none"`（明说无模块入口）/ 未声明（设计阶段的过渡态，逐条落 `apiEntryMissing`）。
  - **`"none"` 只用于生成物中继元素** `Desktop.GeneratedBindings`。
  - **`package` 树根无入口是显式事实**：`Backend` / `Desktop` MUST NOT 补 `entry`；各产一条 `apiEntryMissing`（`warn`）。
  - **未声明者是治理账**：条数与名单由 `archi_drift` 现算并逐条列名，本 spec MUST NOT 冻结。
  - **本变更不改数据面**：`entry` 三态声明逐条不动（30 个无 `entry` 前端元素保持缺省）。
- **`api` 三态（本变更换面）**：`api` 字段 SHALL 取**三态之一**——省略（省略 `api` = 由 `entry` 派生默认协议地址，`<入口主干>.i.<ext>`）/ `"none"`（显式标记**尚未定义 i 文件**，零判据；旧「无 API 面（永久）」语义已换）/ 单个 repo 相对源文件路径（显式协议地址，须落在自身 `path` 内）。**旧二值 `declared` 不再是合法值**（写即 `invalidValue` 并列三态）；`ApiStatus` 枚举已退休。
  - **本基线两处 `api = "none"` 声明保持 `"none"` 字面**：工具 crate（`Backend.Tools.ExportBindings`，公共面是 CLI 契约而非库 API）与生成物中继元素（`Desktop.GeneratedBindings`，生成物）。**本变更不重写模型**（D12 / D26）：不补 `api` 声明、不新增协议地址、不动 `entry`。
  - **`api = "none"` 不再豁免入口判据**（逐字沿用）。
  - **既有 `.i.rs` 是协议（手写真相）而非生成物**：本仓 25 份 `.i.rs` 全部在案，其中 2 份（`core/archi` / `infra/archi`）已接线；本 change 不新增接线、不重写它们。
- **`doc`**：SHALL 为单值 `Option<String>`；纪律三条逐字沿用（约定只有 `api = "none"` 元素会写；值 MUST NOT 指向 `models/<分层目录…>/**` 与 `openspec/specs/**`；不写 = 无入口文档声明）；`docMissing` 只判**派生 `<叶段>.md` 不在盘**。两个包根 SHALL 零 `doc`。
- **`metadata`**：本基线 SHALL 全空。
- **`desc`**：SHALL 为一句中文用途说明（「为什么依赖」）；**命令面边的 `desc` SHALL 写明「经生成的 IPC 绑定」**。
- **读数归工具，spec 只持判据**：元素数 / 关系数 / 逐文件分布 / `apiFindings` 条数 SHALL 由 `archi_graph` / `archi_drift` 现算；`apiFindings` 的判据词表已换代（十二值：`apiUnfulfilled` / 新 `apiMissing` / 三协议判据进场，`apiRefMissing` / `apiConstructorDeclared` 离场、旧 `apiMissing` → `apiUnfulfilled`）。

裁定记录 SHALL 落位 `<archi_dir>/decisions/0001-model-granularity.md`，MUST NOT 只写在 change 目录内。

#### Scenario: 六文件字典序聚合零诊断

- **WHEN** 以仓库根调用 `archi_graph(root)` 并聚合 `<archi_dir>/graph/model/` 一级的六个文件
- **THEN** 解析成功、`diagnostics` 为空、`elements` / `relations` 非空；每条元素与关系的 `modelFile` 指向其声明所在文件、`modelLine` 为该表头 / 该 `from` 键所在行；`models/` 与源目录协议文件 MUST NOT 出现在 `modelFile` 里

#### Scenario: 字段纪律可机械审查

- **WHEN** 对六个文件 `grep` 计数 `kind` / `entry` / `api` / `doc` / `apis` 出现行
- **THEN** `kind` 只有 `package` / `module` / `composite` 三值（`domain` 零命中）；`gate` 零命中；`metadata` 零命中；`docs` 零命中；`doc` 行数 0；全部持有文件的元素 `path` 以 `"./` 开头，六个容器 `path` 为空；`entry` 只出现已声明形态；`api` 恰为点名两处且均为 `"none"`（`api = "declared"` 零命中）；`apis` 零命中

#### Scenario: 落点与裁定记录

- **WHEN** 检查架构域目录树
- **THEN** `<archi_dir>/graph/model/` 的**一级**恰有六个 `NN-<域>.toml`；`decisions/` 有 `0001-model-granularity.md`；`graph/` 一级**只有 `model/` 子目录**（无 `INDEX.toml`）；`models/<分层目录…>/` 下为契约资产（**文档 `<叶段>.md`**）；`api/` 目录不存在；`src/`、`docs/`、`openspec/specs/` 下无模型文件

#### Scenario: 裁定记录只持判据与决策

- **WHEN** 读取 `decisions/0001-model-granularity.md`
- **THEN** 其散文 SHALL 与上文各 Requirement 一致、MUST NOT 出现已退役取值（`domain`、候选入口派生、`declared` 二值）；它 SHALL **不持任何读数**

#### Scenario: 读数只从工具取

- **WHEN** 需要某一版的元素数 / 关系数 / 逐文件分布 / `apiFindings` 条数
- **THEN** 取值面恰为 `archi_graph` / `archi_drift`（配 `modelHash` 定位版本）；本 spec 与裁定记录的散文 MUST NOT 被当作读数来源

#### Scenario: 六个容器全 composite

- **WHEN** 逐个读取六个容器元素的 `kind`
- **THEN** 六者均为 `"composite"`；`domain` 在模型内零命中；`Desktop.Components.Standard` 的 `path` 仍为空

#### Scenario: entry 三态在案

- **WHEN** 逐行读取显式 `entry` 与 `"none"`
- **THEN** 每个 `path` 非空的 `package` / `module` 取值落在三态之一；`Backend` / `Desktop` 两个包根零 `entry`；未声明的元素逐条落 `apiEntryMissing`（`warn`），名单由工具给出

#### Scenario: api 三态与两处 none 在案

- **WHEN** 逐行读取六个模型文件的 `api` 字段
- **THEN** 出现 `api` 的只有点名两处且值均为 `"none"`；其余元素省略 `api`（= 由 `entry` 派生的语义）；`declared` 零命中；`api = "none"` 的两元素因 `entry` 为显式路径 / `"none"` ⇒ 前者（工具 crate）派生出协议地址但被 `"none"` 规避（零判据）、后者派生不出（零判据）

#### Scenario: 契约子树与协议文件不进模型收面

- **WHEN** 在 `models/<分层目录…>/` 放入契约 md 与一份 `*.schema.json`，并在源目录放 / 删一份协议 `.i.rs`，分别取一次 `archi_graph`（元素 / 关系 / 诊断）与一次 `modelHash`
- **THEN** 元素 / 关系读数与 `diagnostics` 空均与放入前逐字相同（`modelHash` 取面恰为 `graph/model/*.toml` 一级、按扩展名）；反向判据：把任意非模型文件放进 `graph/model/` 根后，`modelHash` 立刻变化且模型停摆

#### Scenario: docs 写回即停摆

- **WHEN** 在任一模型文件的元素表内写回 `docs = ["./README.md"]`
- **THEN** 解析返回 `unknownField` 诊断、模型判定为停摆态；`archi_graph` 不再给图数据

#### Scenario: 包根两份根文档不进模型

- **WHEN** 检查 `Backend` / `Desktop` 元素的字段面与 `README.md` / `AGENT.md` 的模型关联
- **THEN** 两者零 `doc`；`archi_module("Backend")` 的响应内不含任何指向两份根文档的字段

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `.dev-team/architecture/graph/model/01-app.toml` … `06-frontend.toml` | 模型基线 **（本变更零字节改动）** | 六文件不变；元素 / 关系 / `kind` / `entry` / `api` / `path` / `doc` 逐字不动（D12 / D26）；`api = "none"` 两处字面不变 |
| `.dev-team/architecture/models/<分层目录…>/<叶段>.md` | 理由资产（不动） | 仍住 `models/`；本变更不删不迁不改；`docMissing` 判据照旧 |
| 协议文件（源目录 `.i.rs`） | 接口资产（手写真相） | 地址由 TOML `api` 三态给出；本变更不重写既有 25 份、不新增接线（D25）；`models/` 下 `.schema.json` 是死文件 |
| `repo-archi-model` 本 spec 的 Purpose / 散文 | 口径随面 | 「`<叶段>.schema.json`（接口，手写真相）」一句必须改写为「协议随入口同级（手写真相）、`models/` 只住 `.md`」；`declared` 二值 / `schema.json` 作为契约资产 / 「`api` 省略取缺省 `declared`」三类措辞零残留 |
