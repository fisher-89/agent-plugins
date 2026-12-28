# repo-archi-model Specification

## Purpose

定义本仓库架构模型基线的内容与判据：模型落位 `<archi_dir>/models/<FQN 段链去叶段>/<叶段>.toml`（每元素一份、与 `<叶段>.md` 同目录伴生；每个元素与每条关系恰声明一处，关系住其 `from` 元素自己的文件），后端下钻到 workspace crate 粒度且关系只取 `Cargo.toml` `[dependencies]` 的 workspace 内声明，前端下钻到视图与共享组件粒度且关系只由 `import` 证据证成，全基线无 `gate` 字段，并保证自实现组结构诊断零命中、既有只读检索面零改动可用，以及元素覆盖与关系证据可机械核对、漂移在同一变更内补齐。

## Requirements

### Requirement: 基线落位与模型文件划分

架构模型基线 SHALL 落位 `<archi_dir>/models/`（架构域根经 `foundation::layout::archi_dir` 派生、模型与文档目录经 `foundation::layout::archi_models_dir` 派生，落点 `.dev-team/architecture/models/`），MUST NOT 落到 `src/`、`docs/`、`openspec/specs/` 或任何其它位置。

模型 SHALL 按**每元素一份文件**落位：`models/<FQN 段链去叶段>/<叶段>.toml`（元素文件路径经 `api::paths::element_path` 单点派生，与 `<叶段>.md` 同目录伴生）。文件形态仍是「一元素一表头」`[element."<FQN>"]` + 以该元素为 `from` 的全部出边 `[[relation]]`（显式 `from`）。每个元素与每条关系 SHALL 恰在一处声明，且受三条「文件即身份」停摆级判据约束：**单文件单元素**（`multipleElementsInFile`）、**元素 FQN 与路径派生 FQN 一致**（`misfiledElement`）、**每条 `[[relation]]` 声明在其 `from` 元素自己的文件内**（`relationNotOwned`）；重复元素即 `duplicateElement`；`graph/` 与 `graph/model/` 整族已退役（`archi_graph_*` 函数与 `graph/model` 双扫零命中）。

**本 spec 不冻结任何计数**：元素与关系的数量、逐文件分布、前后端拆分均由 `archi_graph` / `archi_drift` 现算，`modelHash` 是唯一版本锚。

判据面 SHALL 恰为三条：① **逐条可加**（`duplicateElement` 零命中）；② 关系侧按取数口径分 **总关系 = 后端（`Cargo.toml` 的 workspace 内声明）+ 前端（`import` 证据）**，两种拆分 MUST 得同值；③ 前端边的构成 SHALL 为**元素 → 元素边 + `Desktop.Components.Agent` 的端点边**。两个包根 `Backend` / `Desktop` 各只在自己的文件（`models/Backend.toml` / `models/Desktop.toml`）声明一次。

- **模型声明面与文档面同目录伴生**：`models/<FQN 段链去叶段>/` 同目录容纳两份资产——`<叶段>.toml`（拓扑；`archi_models_dir` 下**递归**收集 `**/*.toml`、按 repo 相对路径字典序聚合）与 `<叶段>.md`（理由，无结构）；**协议面（接口，手写真相）随入口同级**（`<入口目录>/<入口主干>.i.rs` / `.i.ts`，地址由元素的 `api` 字段三态给出：省略 = 由 `entry` 派生 / `"none"` = 显式标记尚未定义 i 文件 / 显式路径），布局与命名归 `desktop-archi-api`「契约资产形态与唯一手写真相」。**`<叶段>.schema.json` 已退役且已清盘**（盘上零在盘，停读停写，本 spec 与判据面 MUST NOT 再把它读成契约资产）；**契约索引 `INDEX.toml` 已删除**；`<archi_dir>/graph/` 整族不存在。
- **契约子树与协议文件不计入模型计数**：`models/` 下的 `.md` 与源目录协议文件（`.i.*`）MUST NOT 改变元素数 / 关系数 / `modelHash`——收面判据恰为「`archi_models_dir` 下递归 + `.toml` 后缀」；**协议文件同样不在模型收面内**（它们进 `scan` 的依赖事实，不进 `modelHash`）。
- **关系归属**：每条 `[[relation]]` SHALL 声明在**其 `from` 元素所在文件**内。
- **无 `gate` 字段**：本基线内每个元素 MUST NOT 写 `gate`。
- **`summary`**：每个元素 SHALL 有一行中文职责说明，MUST NOT 用 FQN 字面复述自身名字。
- **`path`**：**模块必填（可多条）；包至多一条包根（0 条 = 纯容器，本基线六个容器全部留空）**；`composite` 选填。**本基线六个容器 SHALL 全部为 `kind = "composite"`**（`domain` 已退役）。`./` 前缀、repo 相对、目录以 `/` 结尾、文件精确到扩展名。容器填了即持文件、可作关系端点，但子元素依赖它会触发 `dependsOnAncestor`。`Desktop.Components.Agent` 与 `Desktop.GeneratedBindings` 均为 `kind = "module"` 的叶元素（`path` 为目录）。
- **`entry`（三态）**：每个 `path` 非空的 `package` / `module` 取**三态之一**：显式路径（repo 相对 POSIX + 源扩展名，须落在自身 `path` 内）/ `"none"`（明说无模块入口）/ 未声明（设计阶段的过渡态，逐条落 `apiEntryMissing`）。
  - **`"none"` 是无模块入口的显式事实**：本基线取 `"none"` 的是 `Desktop`、`Backend.Core`、`Backend.Infra`、`Backend.Tools` 与生成物中继元素 `Desktop.GeneratedBindings`。
  - **无 `path` 的容器不写 `entry`**：`Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard` 零 `entry`；`Backend` 的入口是壳 `main.rs`。
  - **未声明者是治理账**：条数与名单由 `archi_drift` 现算并逐条列名，本 spec MUST NOT 冻结。
- **`api` 三态**：`api` 字段 SHALL 取**三态之一**——省略（省略 `api` = 由 `entry` 派生默认协议地址，`<入口主干>.i.<ext>`）/ `"none"`（显式标记**尚未定义 i 文件**，零判据；旧「无 API 面（永久）」语义已换）/ 单个 repo 相对源文件路径（显式协议地址，须落在自身 `path` 内）。**旧二值 `declared` 不再是合法值**（写即 `invalidValue` 并列三态）；`ApiStatus` 枚举已退休。
  - **本基线 `api = "none"` 的现存声明**（`Backend`、`Backend.Tools.ExportBindings`、`Desktop.Shell`、全部前端视图 / 视图内子域 / 共享组件 / `Ui` / `Desktop.GeneratedBindings`）按新语义是「显式标记尚未定义 i 文件（零判据）」；其余元素省略 `api`，由 `entry` 派生的协议地址与在盘 `.i.rs` 一一对应（`apiMissing` 零命中）。
  - **`api = "none"` 不再豁免入口判据**（逐字沿用）。
  - **既有 `.i.rs` 是协议（手写真相）而非生成物**：在盘协议文件的地址是 `api` 三态派生的结果，不是生成物的产物。
- **`doc`**：SHALL 为单值 `Option<String>`；纪律三条逐字沿用（约定只有 `api = "none"` 元素会写；值 MUST NOT 指向 `models/<分层目录…>/**` 与 `openspec/specs/**`；不写 = 无入口文档声明）；`docMissing` 只判**派生 `<叶段>.md` 不在盘**。本基线全部元素零 `doc`（两个包根亦零 `doc`）。
- **`metadata`**：本基线 SHALL 全空。
- **`desc`**：SHALL 为一句中文用途说明（「为什么依赖」）；**命令面边的 `desc` SHALL 写明「经生成的 IPC 绑定」**。
- **读数归工具，spec 只持判据**：元素数 / 关系数 / 逐文件分布 / `apiFindings` 条数 SHALL 由 `archi_graph` / `archi_drift` 现算；`apiFindings` 的判据词表已换代（十二值：`apiUnfulfilled` / 新 `apiMissing` / 三协议判据进场，`apiRefMissing` / `apiConstructorDeclared` 离场、旧 `apiMissing` → `apiUnfulfilled`）。

裁定记录 SHALL 落位 `<archi_dir>/decisions/0001-model-granularity.md`，MUST NOT 只写在 change 目录内。

#### Scenario: 每元素一份递归聚合零诊断

- **WHEN** 以仓库根调用 `archi_graph(root)`（`parse_dir` 递归收 `<archi_dir>/models/**/*.toml`，按 repo 相对路径字典序聚合）
- **THEN** 解析成功、`diagnostics` 为空、`elements` / `relations` 非空；每条元素的 `modelFile` 指向 `<archi_dir>/models/<FQN 段链去叶段>/<叶段>.toml`、`modelLine` 为该表头 / 该 `from` 键所在行；同目录 `.md` 与源目录协议文件 MUST NOT 出现在 `modelFile` 里

#### Scenario: 文件即身份三条判据在案

- **WHEN** 单个模型文件写两个 `[element."…"]`，或元素 FQN 与文件路径派生 FQN 不一致，或某条 `[[relation]]` 的 `from` 不在该元素声明文件内
- **THEN** 分别产出 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned` 三条停摆级诊断（`graph.rs::diagnostics()` 输出序前两类分别居前两位）；任意一条命中即整图停摆（不产图数据）

#### Scenario: 字段纪律可机械审查

- **WHEN** 对 `<archi_dir>/models/**/*.toml` `grep` 计数 `kind` / `entry` / `api` / `doc` / `apis` 出现行
- **THEN** `kind` 只有 `package` / `module` / `composite` 三值（`domain` 零命中）；`gate` 零命中；`metadata` 零命中；`docs` 零命中；`doc` 行数 0；全部持有文件的元素 `path` 以 `"./` 开头，六个容器 `path` 为空；`entry` 只出现已声明形态；`api` 只出现三态形态（`declared` 零命中）；`apis` / `types` 只出现在 `[[relation]]` 块内

#### Scenario: 落点与裁定记录

- **WHEN** 检查架构域目录树
- **THEN** `<archi_dir>/models/` 下每个元素恰有一份 `<叶段>.toml` 与 `<叶段>.md` 同目录伴生（`composite` 无 md 属存量 doc 债）；`decisions/` 有 `0001-model-granularity.md`；`<archi_dir>/graph/` **不存在**（`graph/model` 与 `INDEX.toml` 均零在盘）；`models/**` 下的残存 `*.schema.json` 不进收面（已停读停写）；`api/` 目录不存在；`src/`、`docs/`、`openspec/specs/` 下无模型文件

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
- **THEN** 每个 `path` 非空的 `package` / `module` 取值落在三态之一；`Desktop` / `Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.GeneratedBindings` 为 `"none"`（无模块入口的显式事实）；无 `path` 的三个容器零 `entry`；未声明的元素逐条落 `apiEntryMissing`（`warn`），名单由工具给出

#### Scenario: 契约子树与协议文件不进模型收面

- **WHEN** 在 `models/<分层目录…>/` 放入 `<叶段>.md`，并在源目录放 / 删一份协议 `.i.rs`，分别取一次 `archi_graph`（元素 / 关系 / 诊断）与一次 `modelHash`
- **THEN** 元素 / 关系读数与 `diagnostics` 空均与放入前逐字相同（`modelHash` 取面恰为 `models/**/*.toml`，按递归路径字典序）；反向判据：把一份多元素 `.toml` 或元素与路径派生的 FQN 不符的 `.toml` 放进 `models/` 后，模型立刻停摆（`multipleElementsInFile` / `misfiledElement`）

#### Scenario: docs 写回即停摆

- **WHEN** 在任一元素文件的元素表内写回 `docs = ["./README.md"]`
- **THEN** 解析返回 `unknownField` 诊断、模型判定为停摆态；`archi_graph` 不再给图数据

#### Scenario: 包根两份根文档不进模型

- **WHEN** 检查 `Backend` / `Desktop` 元素的字段面与 `README.md` / `AGENT.md` 的模型关联
- **THEN** 两者零 `doc`；`archi_module("Backend")` 的响应内不含任何指向两份根文档的字段

#### Scenario: api 三态在案

- **WHEN** 逐行读取全部元素文件的 `api` 字段
- **THEN** `api` 只出现三态形态：一部分元素（前端视图 / 组件 / `Ui` / `Desktop.Shell` / `Backend` / `Backend.Tools.ExportBindings` / `Desktop.GeneratedBindings`）显式 `"none"`（尚未定义 i 文件，零判据），其余元素省略 `api`（= 由 `entry` 派生的语义）；`declared` 零命中；省略 `api` 的元素派生协议地址与在盘 `.i.rs` 一一对应

### Requirement: 后端下钻到 crate 层的元素覆盖

后端模型 SHALL 下钻到 **crate 粒度**并在此处收敛：`Cargo.toml` `[workspace] members` 内每个 crate 目录 SHALL 对应**恰一个**元素，crate **内部**的 `.rs` 文件 MUST NOT 建立元素。

元素清单 SHALL 为（纯容器 `path` 留空；**crate 元素 `kind = "package"`、`path` 指向 crate 目录、`entry` 指向 crate 的库入口或 `"none"`**；`Backend` 包根 `kind = "package"`、`path` 指向 `src-tauri/`、**无 `entry`**；`Backend.Shell` 是壳内代码、`kind = "module"`、`path` 指向 `src-tauri/src/`）：

| FQN | `kind` | `path` |
|---|---|---|
| `Backend` | `package` | `./packages/desktop/src-tauri/` |
| `Backend.Core` | `composite` | 空（分层容器） |
| `Backend.Core.Notification` | `package` | `./packages/desktop/src-tauri/crates/core/notification/` |
| `Backend.Core.Foundation` | `package` | `./packages/desktop/src-tauri/crates/core/foundation/` |
| `Backend.Core.Config` | `package` | `./packages/desktop/src-tauri/crates/core/config/` |
| `Backend.Core.Workflow` | `package` | `./packages/desktop/src-tauri/crates/core/workflow/` |
| `Backend.Core.Archi` | `package` | `./packages/desktop/src-tauri/crates/core/archi/` |
| `Backend.Core.Orchestration` | `package` | `./packages/desktop/src-tauri/crates/core/orchestration/` |
| `Backend.Core.Agent` | `package` | `./packages/desktop/src-tauri/crates/core/agent/` |
| `Backend.Core.Checks` | `package` | `./packages/desktop/src-tauri/crates/core/checks/` |
| `Backend.Infra` | `composite` | 空（分层容器） |
| `Backend.Infra.AgentRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/agent/` |
| `Backend.Infra.ArchiRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/archi/` |
| `Backend.Infra.ChecksRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/checks/` |
| `Backend.Infra.Exec` | `package` | `./packages/desktop/src-tauri/crates/infra/exec/` |
| `Backend.Infra.Store` | `package` | `./packages/desktop/src-tauri/crates/infra/store/` |
| `Backend.Infra.VcsRuntime` | `package` | `./packages/desktop/src-tauri/crates/infra/vcs/` |
| `Backend.Infra.Watch` | `package` | `./packages/desktop/src-tauri/crates/infra/watch/` |
| `Backend.Tools` | `composite` | 空（分层容器） |
| `Backend.Tools.ExportBindings` | `package` | `./packages/desktop/src-tauri/crates/tools/export-bindings/` |
| `Backend.Shell` | `module` | `./packages/desktop/src-tauri/src/` |

> 每个元素的 `entry` 取值是登记簿事实（写工具维护、`archi_drift` 现算），本表 MUST NOT 冻结——上表只答「谁存在、什么 `kind`、持哪段 `path`」。

- **包根**：`Backend` 覆盖 `src-tauri/`（未归入更具体元素的文件兜底归属），`Desktop` 覆盖 `src/`；二者 `kind = "package"`，是唯一持根路径的祖先元素，**都无 `entry`**（无模块入口是显式事实，见 `desktop-archi-model` 三态）。
- **命名**：元素段 SHALL 取 crate **裸名**的 CamelCase（`agent-runtime` → `AgentRuntime`）；壳取 `Shell`。
- **覆盖判据（双向）**：「`crates/{core,infra,tools}/<dir>/` 目录集合 + `src-tauri/src/` + 包根路径 `src-tauri/`」与「本要求的 `path` 集合」SHALL 相等——漏一个 crate 与多一个不存在目录同样不合格；下文所列**既有已知缺口**单列为差集，其余两侧 MUST 严格相等。
- **既有已知缺口**：`crates/tools/specta-zod-patched`（vendored 上游 exporter）尚未建元素，其文件由包根 `Backend` 兜底归属；缺口清单的唯一权威是裁定记录 `§8`，MUST NOT 以「顺手补齐」为由扩范围。**自研 crate** 集合 = `crates/{core,infra,tools}/<dir>/` 目录集合减去 vendored 目录（差集清单见裁定记录 `§8`），集合本身由目录枚举现算、spec 不冻结。
- **`entry` 与生成物同源**：盘上存在 `.i.rs` 生成物的元素 SHALL 有可用 `entry`（生成物由 `entry` 派生，缺入口即落 `orphaned`）；反之未声明 `entry` 的元素零生成物，逐条落 `apiEntryMissing`（`warn`）。
- **漂移纪律**：新增 workspace crate SHALL 在引入它的同一 change 内追加元素与容器归属（MUST NOT 等到「下次整理模型」）；删除 crate SHALL 在同一 change 内删除元素与其全部边（不留空元素、不留悬空引用）。

#### Scenario: crate 目录与元素双向覆盖

- **WHEN** 枚举 `crates/core/*`、`crates/infra/*`、`crates/tools/*` 目录名与模型 `path` 集合比对
- **THEN** 两侧集合相等（数量由目录枚举现算、spec 不冻结）；唯一差集恰为 vendored 目录一条既有已知缺口且被单列在案；`Backend.Shell` 覆盖 `src-tauri/src/`，包根 `Backend` 覆盖 `src-tauri/` 并兜底其余未建模文件

#### Scenario: crate 内部不建元素

- **WHEN** 检查模型内元素 FQN 与 `crates/*/*/src/**.rs` 文件名的对应关系
- **THEN** 不存在对 crate 内部模块（如 `archi::parse`、`archi-runtime::runner`）的元素声明；子模块只出现在对应 crate 的 `summary` 与文档描述里，不在元素表内

#### Scenario: 生成物与 entry 同源

- **WHEN** 逐一核对盘上 `.i.rs` 生成物与其派生元素的 `entry`
- **THEN** 每份生成物的 `entry` 都指向同目录入口且 `entry ∈ path`（I4 通过），归属由 entry 索引直接命中；`orphaned` / `mismatched` / `missing` 各零条——缺 `entry` 的元素不产生成物，MUST NOT 出现「有生成物、无入口」的组合

#### Scenario: 新增 crate 未声明即不合格

- **WHEN** 在 `crates/infra/` 下新增一个 crate 目录而模型未追加元素
- **THEN** 双向覆盖核对出现「目录多一个」的差集（既有 `specta-zod-patched` 缺口之外的新差集），判据不合格

#### Scenario: 删除 crate 同 change 删除元素与边

- **WHEN** 删除 `crates/tools/archi-api-gen` 并检查 `05-backend-tools.toml`
- **THEN** 该元素与其全部 `[[relation]]` 同批删除；模型聚合零结构诊断、零悬空引用、双向覆盖差集不含它

### Requirement: 后端关系只取 Cargo 依赖声明

后端关系 SHALL 恰为 **`Cargo.toml` `[dependencies]` 段内指向 workspace 内包的声明**（两种书写形式均计：`{ workspace = true }` 与 `{ path = … }`），方向为**依赖者 → 被依赖者**；`[dev-dependencies]` 与 `[build-dependencies]` SHALL 排除。

- **dev 边必须排除**（不是风格偏好）：`workflow --dev--> orchestration` 与生产边 `orchestration --> workflow` 并存，纳入即 `cycle`、整张图停摆。dev 依赖的事实由 `Cargo.toml` 自身承载，模型 MUST NOT 重复表达。
- **反向边是合法事实**：`Backend.Tools.ExportBindings → Backend.Shell`（`path = ../../../`）SHALL 在案——工具 crate 为导出命令面 bindings 而依赖壳包，这一「工具依赖壳」的倒置是本基线的显式产出之一。
- **包含关系 MUST NOT 连边**：属于同一 crate 分组由 FQN 前缀表达；`Backend.Core.Workflow → Backend.Core` 一类「子 → 父」边 MUST NOT 出现（写入即 `dependsOnAncestor` 停摆）。
- **外部依赖零边**：`std` 与第三方 crate（`serde_json`、`oxc_*` / `syn` / `sha2` 等）无元素覆盖，MUST NOT 连边。
- **`desc`**：一句中文用途（如 `Store → Workflow` 写「change 域记录的类型依赖」），MUST NOT 复制 `Cargo.toml` 段落位置。

#### Scenario: 边集合与 Cargo 声明逐条相等

- **WHEN** 枚举全部自研 crate 与壳的 `[dependencies]` 段内 workspace 内声明，与模型 `[[relation]]`（`from` 为后端元素者）比对
- **THEN** 两侧逐条相等（条数由对账现算、spec 不冻结）；零出边的 crate 与 `Backend.Shell` 的出边集合均与 `Cargo.toml` 声明一致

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

纯容器 SHALL 为 `Desktop.Views`、`Desktop.Components`、`Desktop.Components.Standard`——`kind = "composite"`、本基线 `path` 留空（**`domain` 已退役：业务聚合容器与纯分组容器同值**）；视图、视图内子域、共享组件文件与 `Desktop.Components.Ui` SHALL 为 `module`；`Desktop` 包根（`kind = "package"`、`path = ./packages/desktop/src/`、**无 `entry`**）承担未被叶元素认领的文件归属；**`Desktop.Components.Agent` SHALL 为目录型 `module`**（`path` 为 `./packages/desktop/src/components/agent/`，`entry` 未声明是治理账）；**`Desktop.GeneratedBindings` SHALL 声明 `entry = "none"`**（生成目录内无模块入口，见「基线落位」）。

- **`components/ui` 收敛的理由**：ui 是 shadcn 原语层，整层文件恒被依赖、不承担「谁能依赖谁」的判定；逐文件建元素只增噪声不增信息。
- **不建独立元素的目录**：`src/hooks/**`、`src/lib/**`、`src/types/**`、`src/components/standard/hooks/**` 不建独立元素，其文件归属落到包根 `Desktop`；`*.test.{ts,tsx}` 与 `src/test-setup.ts` 不参与扫描。
- **目录模块入口不建元素**：各目录的 `index.ts(x)` SHALL 计入其所属元素；入口 MUST NOT 另建元素，也 MUST NOT 被读成「元素面扩容」。
- **视图内子域的分母含 `hooks/`**：判据的「递归非测试源文件 ≥ 3」按**递归**口径计数（子域的分母含其 `hooks/` 下的文件，不是只数直属文件）。分母的实测值由文件枚举现算、spec 不冻结；MUST NOT 混用「不含 hooks」的窄口径。
- **`components/` 排除面对 `views/*/` 全体生效**：路径段含 `components` 的目录 MUST NOT 构成子域（`views/architecture/components/`、`views/config/components/`、`views/explores/components/`、`views/info/components/`、`views/agents/components/`、`views/agent/components/`、`views/changes/components/` 等）。
- **粒度 ≠ 解析面**：视图目录内的 `hooks/` / `lib/` 文件不建元素，但其 `import` 仍计入**所属视图元素**的依赖。
- **覆盖判据（双向）**：上述判据命中的目录 / 文件集合与前端叶元素 `path` 集合 SHALL 相等；唯一例外是裁定记录 `§8` 的**已知缺口清单**（成员只在 `§8`，本 spec 不复述）。缺口 MUST 单列入 `§8` 且 MUST NOT 被读成「判据失效」。

#### Scenario: 视图与子域覆盖

- **WHEN** 枚举 `src/views/*/` 与 `src/views/welcome-view.tsx`、并枚举 `views/changes/` 下满足「非 `components`/`hooks` 且递归非测试源文件 ≥ 3」的子目录
- **THEN** 前者与视图元素一一对应（视图目录集合 == 元素集合）；后者恰为 `Flow` / `Renderers` / `Agent` 三个已建子域元素，其分母按递归口径含 `hooks/`

#### Scenario: 共享组件逐文件与 ui 收敛

- **WHEN** 检查 `src/components/` 的元素声明
- **THEN** `agent/` 下每个源文件各一 `module` 元素（`index.tsx` barrel 排除、由目录型 `module` 元素 `Desktop.Components.Agent` 持有）、`standard/` 下每个 `.tsx` 各一元素、`ui/` 恰 1 个 `module` 元素且 `path` 指向该目录——集合相等即合格，数量不冻结

#### Scenario: 三个业务聚合容器为 composite

- **WHEN** 读取 `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard` 的 `kind` 与 `path`
- **THEN** 三者均为 `composite` 且 `path` 为空；`domain` 在前端段零命中（该值已退役）

#### Scenario: 生成物中继元素 entry = none

- **WHEN** 读取 `Desktop.GeneratedBindings` 的字段与一次全量检查结果
- **THEN** 该元素 `kind = module`、`api = none`、`entry = "none"`、`path = ./packages/desktop/src/types/generated/`、零出边；它零 `apiEntryMissing`、恰一条 `docMissing`；其入边全为「前端元素 → 该元素」、零出边

#### Scenario: 排除面零元素

- **WHEN** 检查 `src/hooks`、`src/lib`、`src/types`、`src/components/standard/hooks`、测试文件与 `test-setup.ts`
- **THEN** 以上位置零元素、零 `path` 引用；`views/*/components/**` 下的任何目录（含二级目录）零元素

### Requirement: 前端关系只取 import 证据
前端关系 SHALL 只由**已声明元素覆盖范围内**文件的 `import` 语句证成，MUST NOT 凭语义直觉连边：

- **目标归属**：被 import 的路径 SHALL 按「最具体已声明元素」归属（`@/components/ui/button` → `Components.Ui`；`@/components/standard/drawer` → `Standard.Drawer`；`@/components/agent`（barrel）→ `Components.Agent`；`./flow` / `../renderers` 一类目录 specifier 由解析器的 index 折叠落到 `<dir>/index.ts`，归属与折叠前被打到的文件同元素；`@/types/generated/bindings` → **`GeneratedBindings`**）。
- **命令面边**：`types/generated/bindings` 的 `import` SHALL 映射为**命令面依赖**，指向 **`Desktop.GeneratedBindings`**（`desc` 写明「经生成的 IPC 绑定取数与调用」）——这是前端对「后端命令面」的唯一合法边来源（逻辑关系仍是「前端依赖后端命令面」，代码关系是「前端 → 生成物」；生成物自身的上游不声明，见下条）。**该映射不再落 `observations`**：生成目录已由中继元素持有归属（`path` = 生成目录），扫描解析出目标文件后 `OwnerIndex` 命中该元素 ⇒ 命令面边**有证据、即兑现**。`src/lib` / `src/hooks` 未被建模，故壳层对命令面的依赖仍不可见（已知缺口，见裁定记录 `§8`）。
- **生成链不声明**：`Desktop.GeneratedBindings → Backend.Shell`（或 core 侧任一元素）MUST NOT 出现在模型内——生成器读 `#[tauri::command]` 与 DTO 不是 `import` 事实，声明即永久 `unfulfilledDeclaration`；要表达它得先有「生成链对账」判据（独立能力）。
- **不解析面零边**：指向 `hooks/`、`lib/`、`types/dto` 的 `import` MUST NOT 产生关系（当前不解析）；`Desktop.Views.Welcome` 一类「只经 hooks 取数」的元素因而可无后端边。
- **包含与自环**：子元素归属由 FQN 表达，MUST NOT 连边；`from == to` 的自环 MUST NOT 出现（同元素内部互引不建边）——**目录模块入口的 re-export 正是这一条**：入口与被聚合的直属文件同属一个元素，故补入口**零新边**；生成目录内的生成文件同属 `GeneratedBindings`，其互引同样零边。
- **父 → 子的 import 边合法**：`Views.Changes → Views.Changes.Flow`（详情页组装流程画布）是装配依赖，不是包含；禁的只是「子 → 父」。
- **目录模块作端点的唯一例外是 `Desktop.Components.Agent`**，且端点边是**集合判据**而非条数：
  - **入边集合** SHALL 恰为「所有 import `@/components/agent`（barrel）的已声明元素」；
  - **出边集合** SHALL 恰为「barrel `index.tsx` 重导出的直属文件 ∪ 直属文件 import 的其它元素」。
  两侧按扫描事实求值，MUST NOT 冻结条数。其余三个容器（`Views` / `Components` / `Standard`）在本基线不持 `path`，故 MUST NOT 出现在任何关系的任一端点上（若未来给容器填 `path`，它可以作为端点，但子元素对它的依赖会触发 `dependsOnAncestor`）；其余目录型根元素的 **re-export 不产出任何端点边**（目标全在本元素直属文件内、自边被丢弃；若出现即说明有跨元素 / 跨子元素 re-export）——这些元素自身作为普通元素仍可有其它 `import` 关系（如 `Views.Changes → Views.Changes.Flow`），MUST NOT 把本条读成「它们不得参与任何关系」。**生成物中继元素只作 `to`**：零出边（生成文件不自写 `import` 到其它元素）。
- **前端边的自洽判据**：前端边 SHALL 同时满足三条——① 每条边都能指到一条 `import` 语句；② 同元素内互引零边、`from == to` 自环零条；③ 端点边集合与上一条的定义一致。任一不成立即判据自相矛盾；此时要改的是本要求的字段规则或映射规则（例如撤销 `Components.Agent` 的目录模块入口），MUST NOT 在实现期以条数凑合，MUST NOT 以「容器不入边」为由删减。

#### Scenario: 每条边可指到 import 语句

- **WHEN** 逐条核对前端边集合
- **THEN** 每条均能在其 `from` 元素覆盖范围内的某文件里找到对应 `import`；反向抽查「有 import、无关系」的跨元素引用与 §8 登记的既有边面缺口之差为空——缺口**清单与成因只在裁定记录 `§8`**，本 spec MUST NOT 复述其成员与条数；目录入口的 re-export 属「同元素内互引」，MUST NOT 被算进缺口

#### Scenario: 命令面边恰一处来源且已兑现

- **WHEN** 检查全部指向 `Desktop.GeneratedBindings` 的前端边，并同时审查报告的 `observations`
- **THEN** 每条命令面边的来源文件都 import 了 `types/generated/bindings`（来源集合按扫描事实求值，spec 不冻结成员）；MUST NOT 存在以 `hooks` / `lib` 为唯一证据的命令面边；`observations` 内 MUST NOT 出现任何「已声明元素 → `GeneratedBindings`」对（有主 ⇒ 兑现），MUST NOT 出现 `GeneratedBindings` 的任何出边

#### Scenario: 目录模块端点边为集合完备

- **WHEN** 取 `Desktop.Components.Agent` 的入边与出边集合，并另查其余目录型根元素是否有由 re-export 产出的端点边
- **THEN** 入边集合 == 「import `@/components/agent` 的已声明元素集合」，出边集合 == 「barrel 重导出的直属文件 ∪ 直属文件 import 的其它元素」；其余目录型根元素**零 re-export 产出的端点边**（目标全在本元素内、自边被丢弃）；`Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard` 零端点

#### Scenario: 不解析面零边与自环零出现

- **WHEN** 审查模型内前端边集合
- **THEN** 不存在仅由「import `@/hooks/...`」「import `@/lib/...`」「import `@/types/dto`」证成的边；`from == to` 的自环零条；`Components.Ui` 只作为被依赖方出现（出边为零，其内部互引与入口的 `export *` 均不建边）；`GeneratedBindings` 只作为被依赖方出现

### Requirement: 图自洽与停摆禁令

基线模型 SHALL 使**十一类**结构诊断全部零命中（`cycle` / `dependsOnAncestor` / `unknownReference` / `orphanHierarchy` / `entryOutsidePath` / `duplicatePath` 等）；`archi_graph(root)` SHALL 返回正常态（元素与关系完整、`diagnostics` 为空），MUST NOT 停摆。

- **祖先显式声明**：所有容器元素 SHALL 在模型内声明；MUST NOT 依赖「隐式祖先自动补建」。
- **停摆零容忍**：交付面 MUST NOT 以「结构错 + 停摆面板」形态收尾。
- **入口债与文档债全 `warn`、不影响 `passed`**：`apiEntryMissing`（未声明 `entry` 的元素）与 `docMissing`（派生 md 不在盘的元素）**逐条列名**，名单与条数由 `archi_drift` 现算，本 spec MUST NOT 冻结；`apiUnexpected` / `apiMissing` SHALL 零命中；`apiRelationMismatch` 在 A1 扩射程后带存量迁移债（299 条、53 对），由后续数据面 change 补契约归零。
- **`warnings` 是合法终态**：`status = warnings` 且 `passed = true` SHALL 被判为合规（`warn` 档不抬 `passed`）。按 `desktop-archi-drift` 的推导序（`skipped → errors → noChanges → warnings → clean`，`warnings` 分支先于 `clean`），只要存在存量 `warn`，`clean` 在本仓**不可达**——MUST NOT 被写成目标值，MUST NOT 被读成「判据缺陷」。
- **结构性矛盾面零命中**：`path` 指向现存目录 / 文件 ⇒ `pathNotFound` 零命中；六个容器空 `path` 是 `composite` 的标准形态 ⇒ `noPath` 零命中（`model.warnings` 为空）；I5 / I6 在本仓存量 0 违例 ⇒ `siblingOverlap` / `ancestorContainment` 零命中；`ambiguousOwner` 已退役（零命中）。两层 MUST NOT 记混（`noPath` / `pathNotFound` 落 `model.warnings`，其余落顶层）。

#### Scenario: 正常态而非停摆态

- **WHEN** 调用 `archi_graph(root)`
- **THEN** 返回正常态：`elements` / `relations` 非空、`diagnostics` 空；`/architecture` 页面呈现左栏树 + 右栏元素信息与画布两栏，无结构错面板

#### Scenario: 成环与祖先禁边被机械拦住

- **WHEN** 假设模型被写成含 `orchestration ⇄ workflow`（纳入 dev 边）或 `Standard.Dailog → Standard`（把 hooks 归给容器）一类错误
- **THEN** 结构诊断立即返回 `cycle` / `dependsOnAncestor` 且画布停摆

#### Scenario: 新两条诊断零命中

- **WHEN** 对基线模型取 `diagnostics`
- **THEN** `entryOutsidePath` 与 `duplicatePath` 各零条（所有已声明 `entry` 全在各自 `path` 内、六个容器之外的 `path` 互不相同）；把任一 `entry` 改到另一元素的目录内会立刻产一条 `entryOutsidePath`（停摆）

### Requirement: 模型与裁定记录的可检索性

基线落位后，既有两个只读工具面（`archi_search` / `archi_module`）SHALL 在**零代码改动**下直接检索到模型内容，MUST NOT 需要新增命令、工具、索引或字段：

- **元素检索**：关键词 SHALL 匹配元素 FQN / `summary` / `metadata` 值拼合文本（ASCII 大小写不敏感子串 + 驼峰分词），故 `Backend.Core.Archi` 一类元素 SHALL 可被 `archi` 关键词命中，返回薄条目（`fqn` / `kind` / `api` / `summary` / `hasPath`）。
- **入口文档检索**：文档检索语料 SHALL 为「`path` 非空元素的**在盘入口文档载体**」——按 `contract_path` 派生的 `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.md` 在盘者，条目退化为**一条 repo 相对路径字符串**（`ArchiSearchResult.doc: Vec<String>`），`scope` 词为 `elements` / `doc` / `all`；命中判据仍只吃路径与文件名去扩展名（不读正文）。MUST NOT 把 ADR 路径写进元素 `doc` 强行关联。
- **裁定记录的抵达路径**：ADR（`decisions/*.md`）**退出 archi 自动检索语料**——它是原 `docs` 三源的 `text` 源（正文含元素 FQN 即自动关联），该来源随 `docs` 退役消失。ADR 的三条替代抵达路径 SHALL 为：① 入口文档（契约 md 或 `doc`）内的 markdown 链接；② 左栏文件树；③ 通用文件搜索（`grep` / README 索引）。本能力 MUST NOT 为 ADR 新增第四种检索来源，MUST NOT 引入 `specs ↔ element` 映射。
- **一跳定位**：`archi_module(<FQN>)` SHALL 给出该元素的 `dependsOn` / `dependedBy` / `children` / `doc`（单值，仅 `api = none` 有值）与 `modelFile` / `modelLine`（指向声明表头，可直接 `edit`），使 agent 能「查名 → 定位 → 改文件」闭环。
- **契约零变化**：两工具的注入矩阵、只读档位与响应形状 MUST NOT 因语料变化而改变。

#### Scenario: 关键词检索命中元素与入口文档

- **WHEN** 以 `query = "archi"`、`scope = all` 调用 `archi_search`
- **THEN** `elements` 含 `Backend.Core.Archi`、`Backend.Infra.ArchiRuntime`（`kind = module`、`summary` 非空）与 `Desktop.Views.Architecture`；`doc` 含 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`（路径字符串，零四字段、零正文）

#### Scenario: ADR 不再自动入语料

- **WHEN** 以 `query = "granularity"`（只出现在 `decisions/0001-model-granularity.md` 的文件名与正文内）调用 `archi_search(scope = "doc")`
- **THEN** 零条目——`decisions/**` 不在入口文档语料内；该 ADR 仍可经 ① 入口文档链接 / ② 文件树 / ③ 通用文件搜索抵达，三条路径均不改变检索语料

#### Scenario: 单元素详情给出一跳邻域与定位字段

- **WHEN** 调用 `archi_module(element = "Backend.Core.Archi")`
- **THEN** `dependsOn` 恰一条 `Backend.Core.Foundation`，`dependedBy` 含 `Backend.Infra.AgentRuntime`、`Backend.Infra.ArchiRuntime` 与 `Backend.Shell`，`children` 为空，`doc` 为 `null`；`element.modelFile` = `.dev-team/architecture/models/Backend/Core/Archi.toml` 且 `modelLine` 指向该元素表头行

### Requirement: 覆盖判据的机械核对与漂移纪律
元素的完整性与关系的证据性 SHALL 可**机械核对**（不靠人读图判断），核对口径恰为三条：

| # | 核对 | 判据 |
|---|---|---|
| 1 | 双向覆盖 | 判据命中的 crate 目录 / 视图目录 / 视图内子域 / 共享组件文件 / `components/ui/` / **生成物目录** 集合 == 模型叶元素 `path` 集合（无漏无多；**既有已知缺口**单列、不计入判红、其余零差集——缺口清单的唯一权威是裁定记录 `§8`，本 spec MUST NOT 复述成员） |
| 2 | 关系证据 | 后端逐边等于 `Cargo.toml` `[dependencies]` 的 workspace 内声明集；前端逐边可指到 `import` 语句（**命令面边**同样有证据：声明式约定 + 生成物目录的中继元素归属 ⇒ `to = GeneratedBindings` 的边由扫描面命中，MUST NOT 再落 `observations`） |
| 3 | 图自检 | `archi_graph` 正常态、`diagnostics` 空、`warnings` 空 |

- **「生成物目录」是第 4 类覆盖判据**：`packages/desktop/src/types/generated/` 必须恰由 `Desktop.GeneratedBindings` 持有（`kind = module` / `api = none` / 零 `entry` / 零出边）；该判据的正当性不是「觉得该有个元素」，而是「不归属则目标不可归属、`apis` 在该元素的最强名字面上永远判不了」——引用该目录的文件是既建元素（视图与组件），归属它使代码关系与逻辑关系的差被一次消除。MUST NOT 用该条为「其它无主目录」开脱（新增此类元素须改本 requirement 并同批计数）。
- 核对 SHALL 以**命令 + 留痕**执行（当次 change 的 `reports/archi/` 内），MUST NOT 把本仓模型塞进 `crates/core/archi/tests/corpus/**` 作语料——crate 语料必须自足可移植，耦合本仓内容会让 crate 单测随仓库演进变红。机制化（漂移判定进流程门禁）归 `desktop-archi-gate`；本能力只定义模型内容与核对判据。
- **漂移纪律**：新增 / 删除 crate、视图、视图内子域、共享组件、**生成物目录**，或新增跨元素 `import` 依赖时，SHALL 在同一 change 内同步模型（元素 / 关系 / `path`），MUST NOT 留待「下次整理」；判据之外的元素与关系 MUST NOT 存在（「觉得该有」不是判据）。
- **「同一 change 内同步」的核对口径**：当 change 新增 crate 时，核对 SHALL 同时看两件事——元素与容器归属在案、该 crate 的 `[dependencies]` 边逐条在案；两者缺一即判不合格（只补元素不补边）。**读数不在此列**：它由 `archi_graph` 现算，人工「同步计数」这个动作本就不该存在。已知缺口清单 SHALL 只含「先于该 change 存在」的条目，MUST NOT 用「已在缺口清单里」为本次新增项开脱。前端边面缺口 SHALL 逐条列在裁定记录 `§8`（条数与成员只在 §8），普查口径为「`06` 已建元素覆盖范围内文件的跨元素 `import`」与「`[[relation]]` 集合」两侧求差；缺口是既有事实、MUST NOT 被抹成零差集结论。

#### Scenario: 双向覆盖零差集

- **WHEN** 以判据枚举两侧集合并求差集
- **THEN** 两个方向差集均为空（含生成物目录 ↔ `Desktop.GeneratedBindings` 一条）；任一新增目录 / 文件未声明即出现非空差集，核对失败（唯一例外为裁定记录 `§8` 的既有已知缺口清单——成员只在 `§8`、逐条单列，MUST NOT 被算作该 change 的差集，也不得掩盖其它差集）

#### Scenario: 判据之外零元素零边

- **WHEN** 审查模型内元素与关系的来源
- **THEN** 每个元素可归属到某条覆盖判据（crate / 视图 / 子域 / 共享组件 / `ui` / 壳 / 容器 / **生成物目录**），每条关系可归属到 `Cargo.toml` 声明或 `import` 语句；无「直觉元素」与「直觉边」

#### Scenario: 漂移在同一变更内补齐

- **WHEN** 某 change 新增一个视图并新增一条跨视图 `import`
- **THEN** 该 change 的交付内含新增视图元素与其关系；未补齐时双向覆盖核对与「有 import 无关系」抽查同时失败

#### Scenario: 新增 crate 的归属与边核对

- **WHEN** 对新增 `crates/infra/archi` 的 change 执行覆盖核对
- **THEN** 两件事同时成立：新元素与容器归属在案；该 crate 的 `[dependencies]` 边与指向它的边逐条在案——缺任一件即不合格；读数由 `archi_graph` 现算，MUST NOT 手改任何「计数」文本

#### Scenario: 生成物目录的归属判据单独成立

- **WHEN** 审查 `packages/desktop/src/types/generated/` 的归属与它的关系面
- **THEN** 该目录恰由一个元素持有（`Desktop.GeneratedBindings`，`kind = module` / `api = none` / `path` 指向该目录 / `entry = "none"` / 零出边）；其入边全为「前端元素 → 该元素」；把它从模型移除会让这些边退回 `observations`（即本条判据的存在理由），MUST NOT 以「生成物不该建模」为由删除它而不改本 requirement

### Requirement: 本仓架构域看护配置与排除留痕
本仓库 SHALL 落位一份**架构域看护配置** `<archi_dir>/config.json`（落点 `.dev-team/architecture/config.json`），内容 SHALL 恰为扫描排除一条：

```json
{ "exclude": ["openspec/**"] }
```

- **字段面只用 `exclude`**：本基线不登记 `ignore`（零豁免条目）——配置缺失与「有配置但 `ignore` 为空」在语义上等价，故 MUST NOT 为凑形态写空 `ignore` 数组。
- **MUST NOT 带 `$schema` 键**：该文件的读取面是 `desktop-archi-drift`「架构域看护配置」的严格解析（`deny_unknown_fields`，只登记 `ignore` / `exclude` 两键，`$schema` 既无 `rename` 也无容忍分支）；写 `$schema` 会让配置解析直接 `Err`，同时打断漂移命令、门禁 runner 与文件树三条消费面。本文件与工作区 `.dev-team/config.json`（带 `$schema`）形态不同，两者 MUST NOT 类比照抄。
- **排除理由**：`openspec/` 下存在**未被 gitignore** 的源文件（历史变更目录内的原型等），它们不在 `decisions/0001-model-granularity.md` §7 的封闭排除面内、也不被默认测试面约定命中，故必须经配置排除，MUST NOT 以「代码里写死一条 `openspec/` 前缀」替代（那会让「什么进扫描面」变成第二套判据）。判据按**全量**给，MUST NOT 依赖某一具体历史文件是否仍在盘。
- **连带留痕（必须如实登记，不是零改动）**：该文件生效后，上述文件在漂移报告中由 `scan.unmatchedFiles[]` 移入 `scan.excluded[]`（`{ file, rule }`，`rule = "openspec/**"`）；文件树的枚举面（`desktop-archi-file-tree`「枚举面与漂移判定面逐条一致」）随之同源变化。判定规则、`status` 推导与报告结构零变化。
- **模型资产零变化**：该配置 MUST NOT 引起任何模型改动——元素 / 关系 / `path` 及其读数逐字不变；`views/architecture/**` 是单元素 `Desktop.Views.Architecture`，其目录内新增文件不建元素、不贡献新边（视图内 `lib/` 与 `hooks/` 的依赖计入该视图元素）。
- **工作区配置零触碰**：本文件 MUST NOT 被工作区配置 crate 读取；`.dev-team/config.json` 的 `KNOWN_KEYS`、`config.schema.json` 镜像与前端 config 页零变化（归属面写死：工作区配置管执行，架构域配置管看护策略）。

#### Scenario: 配置文件在案且形态正确

- **WHEN** 读取 `.dev-team/architecture/config.json`
- **THEN** 内容为 `{ "exclude": ["openspec/**"] }`（单键、单条、目录形 glob）；`grep '$schema'` 该文件零命中；`archi_drift` 与 `archi_file_tree` 均正常返回（配置解析零 `Err`）

#### Scenario: 排除生效与报告留痕

- **WHEN** 在真仓执行全量漂移检查与文件树取数
- **THEN** `openspec/` 下的全部源文件 SHALL 出现在 `scan.excluded[]`（`rule = "openspec/**"`），且 `scan.unmatchedFiles[]` 中 `openspec/` 前缀零条；文件树中 `openspec/` 前缀下零节点——判据是全量集合关系，MUST NOT 退化为对某几个具体文件的点名断言

#### Scenario: 模型零漂移

- **WHEN** 对比配置加入前后的模型资产
- **THEN** `models/**/*.toml` 逐字不变、`modelHash` 不变；`archi_graph(root)` 仍为正常态（零结构诊断）

#### Scenario: 工作区配置零影响

- **WHEN** 审查工作区 `.dev-team/config.json`、`crates/core/config` 的 `KNOWN_KEYS` 与 `config.schema.json` 镜像
- **THEN** 三者保持逐字一致；架构域配置只经 `foundation::layout::archi_config_path` 派生路径读取，未被工作区配置 crate 读取

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `.dev-team/architecture/models/<FQN 段链去叶段>/<叶段>.toml` | 模型声明面 | 每元素一份、与 `<叶段>.md` 同目录伴生；该元素的定义 + 以其为 `from` 的全部出边；单文件单元素（`misfiledElement` / `relationNotOwned`）；无 `gate` 字段 |
| `.dev-team/architecture/models/<FQN 段链去叶段>/<叶段>.md` | 模块文档面 | 跨 api 视角的模块知识（理由）；不列接口、不写协议语法；与元素 toml 伴生，不进模型收面 |
| `.dev-team/architecture/decisions/*.md` | 裁定记录 | 判据的合法性来源与已登记缺口（缺口清单的唯一权威是裁定记录 `§8`）；退出 archi 自动检索语料，抵达路径见「模型与裁定记录的可检索性」 |
| `.dev-team/architecture/config.json` | 架构域看护配置 | `exclude` 追加项；**不带 `$schema`**；只经 `foundation::layout` 派生路径读取，MUST NOT 被工作区配置 crate 读取 |
| `crates/core/archi/**` | 模型读面与判定域 | 解析 / 图投影 / 扫描 / 漂移判定 / 契约判据；MUST NOT 因扫描面扩模型字段 |
| `crates/infra/archi/**` | 门禁执行体与写盘单点 | 取输入 → 调判定 → 落报告 → 派生结论；生成物写盘只此一处 |
| `packages/desktop/src/views/architecture/**` | 架构页 | 只读消费模型；视图内 `lib/` 与 `hooks/` 不建元素，其 import 计入该视图元素 |

> 模块的元素 / 关系 / `path` 读数由 `archi_graph` 现算；职责的完整叙述归各 `desktop-*` capability 与模型元素的 `summary`，本表只锚「哪块归谁、边界在哪」。

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `.dev-team/architecture/graph/model/01-app.toml` … `06-frontend.toml` | 模型基线 **（本变更零字节改动）** | 六文件不变；元素 / 关系 / `kind` / `entry` / `api` / `path` / `doc` 逐字不动（D12 / D26）；`api = "none"` 两处字面不变 |
| `.dev-team/architecture/models/<分层目录…>/<叶段>.md` | 理由资产（不动） | 仍住 `models/`；本变更不删不迁不改；`docMissing` 判据照旧 |
| 协议文件（源目录 `.i.rs`） | 接口资产（手写真相） | 地址由 TOML `api` 三态给出；本变更不重写既有 25 份、不新增接线（D25）；`models/` 下 `.schema.json` 是死文件 |
| `repo-archi-model` 本 spec 的 Purpose / 散文 | 口径随面 | 「`<叶段>.schema.json`（接口，手写真相）」一句必须改写为「协议随入口同级（手写真相）、`models/` 只住 `.md`」；`declared` 二值 / `schema.json` 作为契约资产 / 「`api` 省略取缺省 `declared`」三类措辞零残留 |

### 模块增量：每元素一份 toml 布局迁移（archi-model-per-element-toml 的数据面）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `.dev-team/architecture/models/**/<叶段>.toml` | 模型声明面（**布局换面**） | 79 份元素 toml（每元素一份，与 `<叶段>.md` 同目录伴生）：每份 = `# <FQN>` 表头 + `[element."<FQN>"]` + 以其为 `from` 的 `[[relation]]`；`Desktop` 的两条错位 relation（→ `Components.Ui` / → `GeneratedBindings`）归位到 `models/Desktop.toml`；`graph/model/` 六文件 `git rm` |
| `.dev-team/architecture/graph/**` | 删除 | `graph/model/` 六文件与 `graph/` 整目录退役（`parse_dir` 只扫 `models/**/*.toml`） |
| `.dev-team/architecture/models/**/<叶段>.schema.json` | 删除 33 / 留 2 | 33 份 schema 死文件清盘；`Backend/Core/Archi.schema.json` 与 `Backend/Shell.schema.json` 两份保留（存量同源测试仍直读），均已停读停写、不进收面 |
| `.dev-team/architecture/decisions/0001-model-granularity.md`、`0002-contract-dir-mirrors-fqn-layers.md` | 记录随面 | 记录句与布局/派生单点措辞对齐（`element_path`、`<叶段>.toml` 与 `<叶段>.md` 同目录、schema 退役）；仍不持读数 |
