# desktop-archi-agent Specification（delta: archi-model-path-entry）

## Purpose

工具面随定义重塑换五处口径（五个 MODIFIED 块，均为基线整段拷贝后改）：① `archi_module` 的 `resolvedEntry` 由 `via`（显式 / 约定）改为 `absence`（未声明 / `disabled`），`assets.interface` 增 `categories`，`generatedPath` 随入口三态收紧；② `archi_api` 的描述面把「三类生成物」收为**两类**（`INDEX.toml` 零命中），冷启动 `missing` 由「含索引一条」改为**空集**；③ `archi_scaffold` 模板的 `kind` 收为三值（缺省由 `domain` 改为 `composite`），`path` / `entry` 的纪律句改为覆盖范围 / 三态；④ 架构会话知识文本同批三值化并补 `path` / `entry` 纪律句，`config.json` 由两键改三键；⑤ 写工具响应的第 6 条判据词由 `ambiguousOwner` 换为 `duplicatePath`，`warnings[].kind` 的词汇来源由两集扩为三集。`archi_generate` / 「模型 = 源码」/ 注入矩阵的「三类 → 两类」是纯成员删除，逐条登记在 Module Contract 的机械随动表；`sdk/tools.rs` 射程句去 `INDEX.toml` 属同类纯措辞随动（Module Contract 有行）。

## MODIFIED Requirements

### Requirement: archi_module 只读工具的定位契约

SDK 引擎 SHALL 提供专用只读工具 `archi_module`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控注入），语义为**定位**（已知在看哪个模块），并 SHALL 一次给全该模块的**三份资产**：

```jsonc
{ "name": "archi_module",
  "parameters": { "element": "可选。元素 FQN；省略时返回全部元素的薄概览" } }
```

- 指定 `element` 时响应 SHALL 含：`element`（`fqn` / `kind` / `gate` / `path` / `summary` / `metadata` / `modelFile` / `modelLine` / `entry`）、`dependsOn`（`target` + `description`）、`dependedBy`（`source` + `description`）、`children`（直接子元素 FQN）、`doc`（模型 `doc` 单值，仅 `api = none` 元素可能有值）、`api`（并列契约状态字段）、`resolvedEntry`、`fileHash`、**`assets`（三份资产的结构面）**、**`reading`（一句话读法指引）**。`docs` 数组与 `warnings` 数组两个位次已退役。
- **`assets` 的三段 SHALL 各自独立 `present`，MUST NOT 全或全无**：

  ```jsonc
  "assets": {
    "topology":  { "file": "<模型声明文件>", "line": 105, "out": 0, "in": 3 },
    "interface": {                                       // 唯一凭据
      "path": "<models>/…/<叶段>.schema.json", "present": true, "bytes": 276,
      "ops": [], "types": [], "reexports": [],            // 键名即定义
      "categories": { "class": 1, "reexport": 0 },        // $defs 形状分布（本变更）
      "abstract": "接口面留白（schema 在盘且无 op / 无类型）" },
    "doc": {
      "path": "<models>/…/<叶段>.md", "present": true, "bytes": 3680, "lines": 62,
      "headings": ["职能", "公共面", "不变量", "承载理由"] }
  }
  ```

  - `topology` 取模型事实（`modelFile` / `modelLine` + 出边数 / 入边数），零额外读盘；
  - `interface` **只给键名摘要，不给 content**：`ops` = 带 `x-function` 的 `properties` 键、`types` = `$defs` 本地定义键、`reexports` = 纯 `$ref` alias 键；**`categories` = `$defs` 形状分布（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`，键集合固定、零值可省可留）**——它与前三者同一次 `$defs` 遍历产出（`def_shape` 单点），MUST NOT 另读一次 schema；`abstract` 是四形态的一句话判读；`present = false` 时三数组为空、`categories` 为空表、`bytes = 0`；
  - `doc` 给 **`##` 段名 + 字节 + 行数**，MUST NOT 内联正文；`present = false` 时 `headings` 为空。
- **`reading` SHALL 是工具输出的一部分**（静态文本，零变量插值）：内容须表达三条——① 理解本模块已足够（拓扑看 file/line 与出入边、接口看键名、文档看段名）；② 文档正文用 `read` **整读**（文档无结构，MUST NOT 用 `grep` / `offset` 拼凑）；③ 接口不必整读（`assets.interface` 的键名即定义）。
- 省略 `element` 时 SHALL 返回全部元素的**薄概览**（`fqn` / `kind` / `gate` / 一行 `summary` / `api.status` / `hasPath`），并受既有单结果字节上限约束（超限截断留痕）。薄概览 MUST NOT 携带 `assets` / `reading` / `fileHash`。
- **`resolvedEntry`（入口解析结果，本变更换面）**：SHALL 为 `{ path: string | null, absence: "undeclared" | "disabled" | null, problem: string | null }` 三字段（字段不省略）：

  | 态 | `path` | `absence` | `problem` |
  |---|---|---|---|
  | 有入口且可用 | 入口路径 | `null` | `null` |
  | 未声明 `entry` | `null` | `"undeclared"` | 人读成因（设计阶段；入口判据是 warn） |
  | `entry = "none"` | `null` | `"disabled"` | `null`（合法终态，零判据） |
  | 有值但不可用 | `null` | `null` | 人读成因（形态非法 / 不在盘） |

  判据 SHALL 由 `api::paths::entry_state` **单点**求值（MUST NOT 在工具执行体或 `dto` 内另写入口解析、MUST NOT 复用 `apiFindings` 的判定分支）；该字段 MUST NOT 承载 `entry` 四条判据的长表。**`via` 已退役**：约定候选删除后 `convention` 无产出者，`explicit` 退化为 `path.is_some()` 的同义反复——MUST NOT 以「兼容旧响应」为由保留。
- **`hasPath`（`path` 事实）**：薄概览每条 SHALL 含 `hasPath: bool`（= 模型 `path` 数组非空，纯投影不补默认值），使「谁缺 `path`」一次调用即可判出。
- **`fileHash`（单文件内容哈希）**：单元素响应 SHALL 含 `fileHash: String`（形态 `sha256:<hex>`），值 SHALL 为「该元素声明文件（`modelFile`）的当前内容哈希」，与 `drift::file_hash` **同一函数产出**，`modelFile` 已在手 ⇒ 零额外读盘。该字段是**写面乐观锁的读侧闭环**：其值可直接作 `archi_element` / `archi_relation` 的 `expect`。语义边界两条：① MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较；② MUST NOT 承担「模型是否被改动」的判定。
- `modelFile` + `modelLine` SHALL 来自解析器已产出的声明位置（零额外实现）。
- 元素不存在 SHALL 返回可诊断 `Err`（附近似 FQN 或总量提示），MUST NOT 返回空对象。
- 模型结构错时 SHALL 返回结构化诊断清单作为 `Err`（绝不 panic）；**新增的两类结构错（`entryOutsidePath` / `duplicatePath`）同样经该面返回**，使 agent 能看出「模型本身坏了」而不是「没有这个模块」。
- 响应 SHALL 经 `archi::dto` 单点投影产出（MUST NOT 在工具执行体内另拼一份 JSON）。
- **`api` 并列字段**：SHALL 仍为四字段对象（`status` / `contractPath` / `schemaPath` / `generatedPath`）——`status` SHALL 为「接口定义在案」的事实值（`declared` ⟺ `<叶段>.schema.json` 在盘）；三条路径 SHALL **各自按自身在盘事实出线**；路径派生全经 `foundation::layout` 与 `api::paths` 单点（MUST NOT 行内拼路径）；`generatedPath` 在入口不可用时为 `null`（生成物路径是入口的函数——三态里只有「有值且形态合法」有路径可派生）。**本变更**：`generatedPath` 的派生子句按三态收紧，MUST NOT 对 `entry = "none"` / 未声明给串。
- **`doc` 并列字段**：`doc` SHALL 为 repo 相对 POSIX 路径单值或 `null`；约定只有 `api = none` 元素会填——该约定**无机械判据**；该字段**零判据**，仅作呈现事实。
- **描述面（`mount.rs`）** SHALL 含六句：① 「**理解模块先调本工具**：三份资产的路径与结构面都在 `assets`；别的工具只给一面」；② 「接口的唯一凭据是 `.schema.json`」；③ 「文档正文用 `read` 整读（无结构），接口不必整读（键名即定义）」；④ 「`resolvedEntry` 给入口三态（未声明 / `disabled` / 有值）；`fileHash` 可直接作写工具的 `expect`」；⑤ 「`contractPath` 是文档路径、`schemaPath` 是接口路径」；⑥ 「`assets.interface.categories` 是 `$defs` 形状分布」。MUST NOT 复制字段语法长表，MUST NOT 残留 `docs` 词汇，MUST NOT 出现 `via` / `入口三态解析链` / `INDEX.toml`。

#### Scenario: 定位单元素一次给全三资产

- **WHEN** 模型会话中调用 `archi_module(element="Backend.Infra.ArchiRuntime")`
- **THEN** 返回元素本体、出入边、子元素、`doc`、`api`、`resolvedEntry`、`fileHash` 与 `assets`（`topology` 的 `file` / `line` / 出入度数、`interface` 的键名摘要 + `categories` + `abstract`、`doc` 的段名 / 字节 / 行数）与 `reading`；响应内 MUST NOT 出现文档正文与 schema 全文

#### Scenario: 三资产各自 present 独立

- **WHEN** 分别对「文档与接口都在盘」「只有接口在盘」「只有文档在盘」「两份都没有」四个元素调用
- **THEN** `assets.interface.present` 与 `assets.doc.present` 逐例为 `(true,true)` / `(true,false)` / `(false,true)` / `(false,false)`；不存在的资产其 `path` 仍给出派生串（或 `null` 仅当元素无 `path`）、`bytes = 0`、数组与 `categories` 为空；MUST NOT 出现「缺一份则三段全空」

#### Scenario: 接口摘要四形态可辨且 categories 同源

- **WHEN** 分别对空 schema、只有 op、只有类型、含透传 alias 的四个元素取 `assets.interface`
- **THEN** `abstract` 依次为「接口面留白」/「只有操作」/「只有类型」/「含透传」；`ops` / `types` / `reexports` 逐键与 schema 逐项相等；`categories` 的六键分布与 `dto::def_shape` 逐项同源（`class` / `reexport` / `enum` / `variant` / `scalar` / `object`），且不同 `$defs` 不做第二次读盘

#### Scenario: 文档段名与整读指引

- **WHEN** 对一份 62 行、6 个 `##` 段的文档取 `assets.doc`
- **THEN** `headings` 恰为 6 个段名（不含 `#` 前缀）、`lines` / `bytes` 与磁盘一致；`reading` 含「整读」与「MUST NOT 用 `grep`」两条

#### Scenario: 薄概览不带三资产

- **WHEN** 省略 `element` 调用
- **THEN** 每条含 `fqn` / `kind` / `gate` / `summary` / `api.status` / `hasPath`，不含 `assets` / `reading` / `fileHash` / 三路径 / `doc` / `resolvedEntry`；超单结果字节上限时截断留痕

#### Scenario: 缺 path 一次判出

- **WHEN** 省略 `element` 调用，模型内既有声明了 `path` 的叶元素、也有无 `path` 的容器元素
- **THEN** 前者 `hasPath = true`、后者 `hasPath = false`（字段不省略）；`path` 数组本身只在单元素响应出线

#### Scenario: 薄概览带 api.status 但不带路径与 doc

- **WHEN** 省略 `element` 调用 `archi_module`
- **THEN** 每条薄概览含 `api.status`（`declared` / `none`）与 `hasPath`，不含 `contractPath` / `schemaPath` / `generatedPath` / `doc` / `resolvedEntry` / `fileHash`；超单结果字节上限时仍按既有纪律截断留痕

#### Scenario: 入口三态可辨

- **WHEN** 分别对「显式 `entry` 命中在盘文件」「未声明 `entry`」「`entry = "none"`」「`entry` 指向不存在文件」四元素调用 `archi_module(element = …)`
- **THEN** 依次为 `{ path: "<显式值>", absence: null, problem: null }` / `{ path: null, absence: "undeclared", problem: "<成因>" }` / `{ path: null, absence: "disabled", problem: null }` / `{ path: null, absence: null, problem: "<成因>" }`；判据与 `apiFindings` 的 `apiEntryMissing` 逐例一致（同一 `entry_state` 求值）；`via` 在响应内零命中

#### Scenario: 坏模型可辨

- **WHEN** 模型文件被写坏（语法错 / 环 / `entryOutsidePath` / `duplicatePath`）后调用 `archi_module`
- **THEN** 返回结构化诊断（含 `file:line`）且 `is_error` 为真；执行体不 panic，run 不中断（agent 可转去修模型）

#### Scenario: api 三路径各自独立且 generatedPath 随入口三态

- **WHEN** 对「接口在盘、文档缺失且入口可用」与「接口缺失、文档在盘且 `entry = "none"`」两元素调用
- **THEN** 前者 `api.status = "declared"`、`schemaPath` 有串、`contractPath` 为 `null`、`generatedPath` 有串；后者 `api.status = "none"`、`contractPath` 有串、`schemaPath` 为 `null`、`generatedPath` 为 **`null`**（无入口即无生成物路径）

#### Scenario: doc 字段原样投影且零判据

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、`api = declared` 的元素调用 `archi_module`
- **THEN** 依次为「路径串」/ `null` / `null`（字段不省略）；`declared` 元素若写了 `doc` 也原样投影、零判据

#### Scenario: fileHash 闭环可走通

- **WHEN** 先 `archi_module(element = X)` 取 `fileHash`，再调 `archi_element { action: "upsert", element: X, summary: "…", expect: <fileHash> }`，随后用响应里的 `hash` 再调一次
- **THEN** 第一次写成功；两次 `hash` 与各自落盘后 `drift::file_hash(声明文件)` 逐字相等；把 `archi_drift` 报告的 `modelHash` 当 `expect` 用则 `Err`

#### Scenario: 契约正文不经工具响应

- **WHEN** 审查 `archi_module` 响应体与体积
- **THEN** 只含 `api` 四字段（状态 + 三路径）、`doc` 单值、`resolvedEntry` 三字段、`fileHash` 与 `hasPath` 布尔，以及 `assets` 的键名 / 段名 / `categories` 摘要与 `reading` 静态一句；零签名、零 `$defs` 正文、零散文、零文档正文

#### Scenario: 契约路径零 api 段残留

- **WHEN** 对本仓契约在案元素（`Backend.Infra.ArchiRuntime`）取 `archi_module` 响应，并审查三个路径串
- **THEN** `contractPath` 为 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`、`schemaPath` 为同目录的 `.schema.json`；三串内零 `architecture/api` 形态

### Requirement: archi_api 只读工具的自检与草稿契约

SDK 引擎 SHALL 提供专用**只读**工具 `archi_api`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**接口面自检、起草与引用计算**（`check` 自检、`bootstrap` 双草稿、`link` 算 `$ref`）：

```json
{ "name": "archi_api",
  "arguments": { "action": "check" | "bootstrap" | "link", "element": "<FQN>",
                 "from": "<FQN>", "to": "<FQN>", "name": "<导出名>" } }
```

- **三动作封闭**：`action` SHALL 只接受 `check` / `bootstrap` / `link` 三值（封闭值集；词汇外值以 `is_error` 回灌并点名三个合法值，MUST NOT 静默退化）。
- **`check` = 两轴结构化结果**：返回「生成物新鲜度」与「契约 vs 代码」两轴的并列内容——① 三类差异（`mismatched` / `orphaned` / `missing`，repo 相对串，取自与 IPC 同一份比对实现；形状为 `ArchiApiCheck` 的**四键** `meta` + 三列，零 `enabled`）；② 契约判据摘要（按 `category` 计数的映射 + 逐条 `{ kind, category, element, target, message }`）。响应 SHALL 复用既有出线形状（`ArchiApiCheck` 的字段与 `ArchiApiFinding` 的条目），MUST NOT 在工具执行体内另拼一份投影；MUST NOT 各自实现在第二处（判定单源）。**历史 `api-*` fence MUST NOT 产生任何计数或提示**（它已退化为普通文档内容）。
- **`check` 的处置结论 `remedy`**：`check` 响应 SHALL 另含一个顶层 `remedy` 键，按三态取值——① 三类差异全空 ⇒ `null`（无处置可给）；② 有差异且**本轮下发面含** `archi_generate` ⇒ 指向该工具本身（调用即生成，MUST NOT 手改生成物）；③ 有差异且本轮**无**该工具（如 `implement/executor`）⇒ 指向「请用户在架构页会话生成」并明写「MUST NOT 手改生成物」。该键 SHALL 只存在于工具响应层：MUST NOT 进 `ArchiApiCheck` DTO、MUST NOT 进 bindings、MUST NOT 成为枚举或新词汇（与既有「agent 面是文本、人类面是结构化 DTO」的差异同源）。
- **`bootstrap` = 双草稿（起草第一步）**：`element` 必填，返回 `{ schema, doc }` 两段草稿文本——与 `api::bootstrap` 同一份内容（形态归 `desktop-archi-api`「bootstrap 双草稿（schema 骨架 + doc 骨架）」），本能力 MUST NOT 另立第二份形态判据。该动作是新建 / 补接口的**第一步**，描述面 SHALL 说出这句指路（否则 agent 只知它能出草稿、不知该先用它）。`element` 缺失 / 元素不存在 / 无实现入口 ⇒ `is_error` 并透传 `ApiError` 文案。
- **`link` = `$ref` 串计算（纯计算，零读盘写盘）**：
  - 跨元素形态：`{ from, to, name }` → `"<ref_relative(from, to)>#/$defs/<name>"`（例：`"../../Desktop/Components/Agent/AgentInput.schema.json#/$defs/AgentInputProps"`）；
  - 本模块形态：`{ element, name }` → `"#/$defs/<name>"`；
  - `from` / `to` 缺失或非 FQN 形态、`name` 非 ASCII 标识符 ⇒ `is_error` 点名成因；两形态互斥（同给 `to` 与省略 `to` 以外的一切组合都拒）。
  - 描述面 SHALL 明写「跨元素 `$ref` 用 `link` 算，勿手拼」——手算 `../` 层数少一层会绕过 `apiRefMissing`，到编译期才炸。
- **零写盘**：三动作 MUST NOT 创建 / 覆盖 / 删除任何文件——落盘仍由会话经 `write` / `edit`（写闸校验）执行。**生成物过期不再由本工具或「本仓命令」承担**：渲染与写盘由专用工具 `archi_generate` 经端口委托写盘单点完成（见「archi_generate 生成物工具（渲染 → 保护 → 写盘端口）」）；`archi_api` 仍**只读**，且 MUST NOT 因生成工具存在而扩动作或升档。旧句「MUST NOT 存在『写生成物 / 写契约』的专用工具」**作废**：写生成物的专用工具 SHALL 存在（`archi_generate`），但 `archi-runtime` 对 agent 面仍不可达（写盘经 `core/archi` 的端口由壳层注入，见 `desktop-crate-layout`）；写契约仍无专用工具（走 `write` / `edit` + 写闸）。
- **结构错以 `is_error` 回灌**：模型含任一结构诊断时三动作 SHALL 返回 `is_error` ToolResult（诊断清单带 `file:line`），MUST NOT 返回部分结果、MUST NOT 抛 panic。
- **体量受上限约束**：响应 SHALL 经 `tools::cap_result` 的既有 L1 上限单点（MUST NOT 为本工具新增截断逻辑）；超限时摘要（按 `category` 计数）优先保留；`remedy` 是短串，MUST NOT 因它改上限。
- **上下文路由沿用**：执行体 SHALL 经 `LoopTurn` 的 per-turn `ArchiContext` 路由（root + 模型读面），MUST NOT 新增 `ToolExec` 变体、MUST NOT 把 store 句柄塞进七通用工具的 `execute` 签名。
- **无路径参数**：本工具不带 `path` 参数 ⇒ 路径沙箱对它恒原样返回（MUST NOT 因缺字段报错），写入保护对它零射程（读面全开放）。
- **提示面**：被下发本工具的相位 prompt SHALL 有一行说明（沿既有「额外可用只读工具」写法，当前为 `implementation-generator.md`），内容限于「改完代码可自查生成物新鲜度与契约判据（`check`）；**本相位不改契约**——契约不符时改代码追上契约，或停下说明冲突由用户决定 backtrack」；MUST NOT 再写「生成物过期用既有命令重生成」（该指代在通用工作区不成立）。
- **描述面（`mount.rs`，本变更改写第 ③ / ④ 句）**：`archi_api` 的工具描述 SHALL 含四句，且 MUST NOT 复制契约 md 的段形态长表（形态归 `desktop-archi-api`）、MUST NOT 内建本仓专用命令名（生成命令归属各仓文档面）——① `bootstrap` 是新建 / 补接口的第一步（给两份草稿）；② `link` 算 `$ref` 串（勿手拼）；③ **两类**生成物的点名（入口同级 `.i.rs` / `.i.ts`）连同「MUST NOT 手改生成物」，且过期时改由 `archi_generate` 重生成——架构域索引不再是生成物，`INDEX.toml` MUST NOT 出现在描述内；④ 冷启动口径「判据摘要全量、无『接口面是否启用』这一层：没有 schema 时每个 `api = declared` 元素各一条 `schemaMissing`，`warn` 档不阻断」，并补生成物轴的冷启动读数「应生成集为空 ⇒ `mismatched` / `orphaned` / `missing` 三列全空是**正确**读数——MUST NOT 写『`missing` 通常是索引一条』，MUST NOT 写『冷启动没有东西可报』」——描述 MUST NOT 再出现 `enabled` / 「不等于零问题」措辞。MUST NOT 把 `.schema.json` 说成生成物。

#### Scenario: check 返回两轴且历史 fence 零计数

- **WHEN** 在 implement/executor 会话（或架构页 `source = "archi"` 会话）中调用 `archi_api(action = "check")`，某元素的文档仍含两个历史 `api-op` fence
- **THEN** 响应含三类差异与按 `category` 计数的判据摘要（逐条含 `kind` / `element` / `message`）；响应内零「fence 残留」类计数键；调用前后磁盘字节完全相同；`archi_api` 与 IPC 的 `archi_api_check` 报的三类差异集合逐条相等

#### Scenario: remedy 三态

- **WHEN** 分别在「三类差异全空」「有 `mismatched` 且本轮下发 `archi_generate`（`dev-design/executor`）」「有 `mismatched` 且本轮无该工具（`implement/executor`）」三种会话调用 `check`
- **THEN** `remedy` 依次为 `null` / 指向 `archi_generate` 的短串 / 指向「架构页会话生成」且含「MUST NOT 手改生成物」的短串；三例的 `artifacts` 与 `findings` 两轴内容不受 `remedy` 影响

#### Scenario: remedy 不进 DTO 面

- **WHEN** 审查 `check` 响应键集与 `bindings.ts` / `bindings.zod.ts`
- **THEN** 工具响应含 `remedy`，而 `ArchiApiCheck` 的 DTO 键集（四键：`meta` / `mismatched` / `orphaned` / `missing`，零 `enabled`）与两份 bindings 文件逐字不变（零 `remedy` 字样）

#### Scenario: bootstrap 双草稿只出文本

- **WHEN** 调用 `archi_api(action = "bootstrap", element = "App.Auth")`
- **THEN** 返回 `{ schema, doc }`：`schema` 含 `$id` / `title` / `properties` 占位与 `$defs`，`doc` 只有 H1 + 一句指引（形态归 `desktop-archi-api`）；磁盘零变化；缺 `element` 或元素不存在 ⇒ `is_error` 且文案点名成因

#### Scenario: link 两形态各出正确串

- **WHEN** 分别以 `{ from: "Backend.Infra.ArchiRuntime", to: "Backend.Core.Foundation", name: "Summary" }` 与 `{ element: "Backend.Core.Foundation", name: "Summary" }` 调用
- **THEN** 前者出 `"../../Core/Foundation/Backend.Core.Foundation.schema.json#/$defs/Summary"`（前缀与 `paths::ref_relative` 逐字一致）、后者出 `"#/$defs/Summary"`；两次都零写盘

#### Scenario: link 参数面互斥与校验

- **WHEN** 以 `{ from, name }`（缺 `to` 且缺 `element`）、`{ from, to, name: "a.b" }`、`action = "generate"` 分别调用
- **THEN** 三者均 `is_error`：前者点名缺 `to` / `element`，中者点名 `name` 须为标识符，后者点名合法三值（`check` / `bootstrap` / `link`，`generate` 不是本工具的动作）；零写盘

#### Scenario: 词汇外动作被拒

- **WHEN** 调用 `archi_api(action = "generate")` 或 `action = "write"`（词汇外值）
- **THEN** 返回 `is_error` 并点名合法值 `check` / `bootstrap` / `link`；零写盘、零副作用

#### Scenario: 结构错回灌而不崩

- **WHEN** 模型被写成语法错后调用 `archi_api(action = "check")`
- **THEN** 返回 `is_error` ToolResult（诊断带 `file:line`），run 不中断、进程不 panic

#### Scenario: 体量经单点上限

- **WHEN** 契约面有数十条判据时调用 `check`
- **THEN** 响应被 `tools::cap_result` 截断（沿既有 L1 上限），摘要保留；工具执行体内零第二份截断实现

#### Scenario: 冷启动空集

- **WHEN** 在「没有任何元素 schema 在盘」的根上调用 `archi_api(action = "check")`
- **THEN** `missing` / `mismatched` / `orphaned` 三列全空（应生成集为空）；`remedy` 为 `null`；响应内 `INDEX.toml` 零命中；判据轴的 `schemaMissing` 仍逐元素报出

#### Scenario: 描述面冷启动句随 schemaMissing 换面

- **WHEN** 读取 `mount.rs` 的 `archi_api` 描述与 `mount_test.rs` 的断言
- **THEN** 描述含 `schemaMissing` 且含「不阻断」语义；`enabled` / 「不等于零问题」零命中；参数 schema（`action` 三值 / `element` / `from` / `to` / `name` 可选 / `required == ["action"]`）、`MUST NOT` / 手改生成物 / 重生成 / 第一步 / 两类生成物点名逐字保留；`INDEX.toml` 零命中

### Requirement: archi_scaffold 只读工具的新元素模板契约

SDK 引擎 SHALL 提供专用只读工具 `archi_scaffold`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**给字段词典**（要写新元素但记不住字段形态）——草稿同时是最新字段面的可抄改模板，一个工具一个形状（MUST NOT 另设 `mode = "draft" | "dict"` 双形态，亦 MUST NOT 改出纯 Markdown 词典）：

```jsonc
{ "name": "archi_scaffold",
  "parameters": { "kind": "可选。元素 kind 三值之一（值集由 ElementKind::ALL 派生）；省略取 composite" } }
```

- **值集封闭且派生**：`kind` 的合法值 SHALL 由 `ElementKind::ALL` 派生（MUST NOT 手抄三值）；词汇外值 SHALL 以 `is_error` 回灌并**点名**合法值（MUST NOT 静默退化为缺省）。
- **缺省档随 `domain` 退役换面（本变更）**：缺省值 SHALL 为 `composite`——`domain` 退役后它是唯一的纯分层容器（P6 之后 `composite` 亦可持 `path`），也是「只给字段词典、不预设这是编译单元」的最中性取值；参数 `description`、工具描述、执行体的 kind 解析缺省与草稿 `__KIND__` 替换 SHALL 同批换，MUST NOT 残留「省略取 domain」。
- **响应形状**：`{ "draft": "<TOML 片段>" }`——**一段**元素表模板，字段按模型字段面顺序列出（`kind` 实值；`gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 以注释行给出并各附一行纪律），另附一条 `[[relation]]` 模板注释。字段顺序 SHALL 与 `archi::parse::ELEMENT_FIELD_NAMES` 同序（= `RawElement` 声明序，见 `desktop-archi-model`「元素字段面的机器可读清单」）。
- **描述面不枚举字段名**：工具定义（`mount.rs` 的 `archi_scaffold_definition()`）的描述 SHALL 以词典措辞表述（「字段词典 / 逐字段一行纪律 / 值域 / 关系四键」），MUST NOT 内联枚举具体字段名（如「字段序 / 内联 `metadata` / `path` 必填提示 / 关系模板」）——枚举会随字段面扩容静默陈旧，与 `archi_module` 描述「MUST NOT 复制字段语法长表」同一条纪律。
- **字段词典语义（每个字段一行纪律）**：草稿 SHALL 对八个字段面字段逐一到场并各给一行纪律，覆盖四类事实（字段各取其一或多项）——① 值域（`kind` 三值语义 / `gate` 三值 / `api` 二值）；② 缺省档与三态（`gate` 缺省 `off` / `api` 缺省 `declared` / **`entry` 三态：省略 = 设计阶段、`"none"` = 明说无入口、有值 = repo 相对 POSIX + 源扩展名且 MUST 落在 `path` 范围内** / `doc` 选填）；③ 基数与形状（`path` 随 `kind` 的基数与**覆盖范围**语义、`./` 前缀、目录尾 `/`、文件到扩展名）；④ 单值性（`entry` / `doc` 是单值）。纪律 MUST 与模型侧判据同源：`metadata` SHALL 写明值 MUST 是字符串（数字 / 布尔等非字符串值被拒）；关系 `apis` SHALL 写明四条——只写名字（禁签名 / 类型形状 / `::` 限定路径 / 空白）、逐项非空、同名不重复、`apis = []` 与省略同义（显式空数组被拒）。
- **字段面全集对拍**：草稿 SHALL 含字段面全集的逐字段行——断言 SHALL 遍历 `archi::parse::ELEMENT_FIELD_NAMES` 做**行首匹配**（`{field} = ` / `# {field}：` / `# {field} = `），MUST NOT 退化为整串 `contains(field)`（`apis` 会让 `api` 假命中，`doc` 一类行内复述会掩盖整行缺失）。消费侧 MUST NOT 手抄八个字段名字面量。
- **值域派生对拍**：草稿的门 / 状态纪律行 SHALL 逐值覆盖 `GateTier::ALL`（`off` / `warn` / `strict`）与 `ApiStatus::ALL`（`declared` / `none`），且缺省档（`off` / `declared`）以「缺省」字样在场；`kind` 三值语义由 `ElementKind::ALL` 逐值覆盖。三组枚举新增变体而未补词典即红。
- **模板自证可解析且零结构诊断词**：草稿 SHALL 为合法 TOML 且经 `archi::parse` 的 `TomlParser` 解析后**零结构诊断**（机械锚：字段名 / 键形 / `metadata` 形态 / `kind` 三值语义任一漂移即红）。纪律性提示 SHALL 只出现在注释行——MUST NOT 以注释外的非法行（如 `path = "<待填>"`）破坏可解析性。草稿 MUST NOT 含结构诊断词（`invalidValue` / `unknownField` / `missingField` / `syntaxError` 零命中）：值面规则只写行为（「被拒」），诊断词表不进词典（与「结构诊断全量词表 MUST NOT 进知识文本」同源）。
- **零写盘**：本工具 MUST NOT 创建 / 覆盖 / 删除任何文件（与 `archi_api` 的 `bootstrap` 同款「只出 stdout 语义」）；MUST NOT 成为「写模型工具」——写模型的 canonical 入口是 `archi_element` / `archi_relation`，手改面仍是既有 `write` / `edit`（见「模型 = 源码（两条写入口与写纪律）」）。
- **体量受上限约束**：响应 SHALL 经 `tools::cap_result` 的既有 L1 上限单点（MUST NOT 为本工具新增截断逻辑）；草稿体量 SHALL 远低于该上限（字段词典是「一行一字段」，MUST NOT 演化成判据长表）。
- **只读档位**：归 `ToolTier::Read`（三档全放行），无路径参数（沙箱原样返回、写入保护零射程）。

#### Scenario: 草稿可解析且含必填提示

- **WHEN** 调用 `archi_scaffold()`（省略 `kind`）与 `archi_scaffold(kind = "module")`
- **THEN** 两次均返回单段元素表草稿（前者 `kind` 行取缺省 `composite`，后者取 `module`）；草稿经 `TomlParser` 解析零结构诊断；`path` 的「模块必填（可多条）/ 包至多一条包根 / `composite` 选填」与 `metadata` 的「内联表与子表等价」两句以注释行在场，MUST NOT 再出现「子表会被读成另一个元素」一类假因果

#### Scenario: 模板 kind 行覆盖三值语义

- **WHEN** 遍历 `ElementKind::ALL` 三次调用 `archi_scaffold(kind = …)`
- **THEN** 每次草稿的 `kind` 纪律注释都列出三个值各自的语义（`package` 至多一条包根 / `module` 模块 / `composite` 纯分层容器），MUST NOT 缺任一值；`domain` 零命中——`composite` 是唯一的纯分组 / 纯分层容器

#### Scenario: 词汇外 kind 被拒

- **WHEN** 调用 `archi_scaffold(kind = "service" )`（词汇外值）
- **THEN** 返回 `is_error` 并点名 `package` / `module` / `composite` 三值；零写盘、零副作用

#### Scenario: 模板不写盘

- **WHEN** 在任一相位调用 `archi_scaffold` 并比对调用前后的架构域字节
- **THEN** 磁盘零变化（模型文件、契约资产、生成物均逐字不变）

#### Scenario: 草稿覆盖元素字段面全集（行首匹配，子串不顶替）

- **WHEN** 遍历 `archi::parse::ELEMENT_FIELD_NAMES`（八项：`kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`）并逐字段在草稿里找**行首形态**（`{field} = ` / `# {field}：` / `# {field} = `）
- **THEN** 每个字段名都恰有一个行首载体（`kind` 是唯一的实值行，其余为注释行）；删掉任一行首载体即红——删 `# api：` 行后 `apis` MUST NOT 顶替 `api`；新增字段而未补词典（草稿缺该字段的行首载体）同样即红

#### Scenario: 值域逐值在场且缺省档可辨

- **WHEN** 调用 `archi_scaffold` 并遍历 `GateTier::ALL` / `ApiStatus::ALL` 检查草稿
- **THEN** `gate` 纪律行逐值含 `off` / `warn` / `strict` 且 `off` 以「缺省」字样在场；`api` 纪律行逐值含 `declared` / `none` 且 `declared` 以「缺省」字样在场；`kind` 纪律行三值与 `ElementKind::ALL` 同序；新增任一变体而未补词典即红；同一次响应里草稿对 `invalidValue` / `unknownField` / `missingField` / `syntaxError` 四词零命中

#### Scenario: entry 三态与 path 覆盖范围纪律在场

- **WHEN** 审查草稿的 `entry` 与 `path` 两段注释
- **THEN** `entry` 行以 `# entry：` 起首，含「单值」与三态（省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内）；`path` 行写「覆盖范围」语义（模块必填可多条 / 包至多一条包根 / `composite` 选填），不再出现「约定默认入口」一类措辞；两行均不点名诊断词

#### Scenario: metadata 与 apis 的值面纪律在场

- **WHEN** 审查草稿的 `metadata` 与关系 `apis` 两段注释
- **THEN** `metadata` 段含「值 MUST 是字符串」与「非字符串值被拒」，且「子表与内联表等价」仍在场；`apis` 段含「只写名字」「逐项非空」「同名不重复」「`apis = []` 与省略同义」「显式空数组被拒」「生成物面留空」「`archi_drift`」；`entry` 的注释行以 `# entry：` 起首且含「单值」（`doc` 行的「单值」MUST NOT 顶替它）；三段均不点名诊断词

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的两写权相位** SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**五段**（骨架的又一次改写：三资产分工 + 拓扑 / 登记两层 + 三条不可越界 + 工具面 + 留给判断；本变更把 `kind` 收为三值、补 `path` / `entry` 纪律句、把看护配置改三键）：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「为什么这样切、有什么坑、什么不归它管」（理由）。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。
- **拓扑 / 登记两层**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 落笔顺序跨相位：先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（文档散文）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由**——`x-function.description` 只写调用方要知道的语义（做什么 / 边界 / 为什么），MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_module` 定位与三资产 / `archi_drift` 漂移读数 / `archi_scaffold` 字段词典）；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**两格例外**：`archi_api`（接口三动作：`bootstrap` / `link` / `check`）与 `archi_generate`（生成物重生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读五件」、MUST NOT 用相位名 / 检查点排布教学；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_module` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_generate` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_drift` 非空即逐条修；`archi_api`（`check`）查两轴仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude` / `pathRules`，非法由 `archi_drift` 点名。生成物只有两类（入口同级 `.i.rs` / `.i.ts`）——架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分组容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列「值域不进知识文本」纪律逐字沿用：

- `gate` / `api` / `kind` 的值域与缺省档 SHALL 由工具面承载（参数 `description` 与 `archi_scaffold` 词典），骨架 MUST NOT 再写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）——`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属**工具面纪律句**（`archi_scaffold` / 写工具参数 `description`），不是值域行；判据长表 MUST NOT 复制进知识文本。
- **`path` / `entry` 的语义句 MUST 在骨架内（本变更新增）**：骨架 SHALL 含「`path` = 元素覆盖哪些代码（目录或文件，模块必填、可多条）」与「`entry` = 元素的唯一出入口，三态：省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内」两句；MUST NOT 出现 `domain`、`INDEX.toml`、「入口三态解析链（约定默认）」三类词——`kind` 只剩三值，入口不再由盘面约定推导。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**（写 `.schema.json` 时要用到的名字），枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**判据档位与检查点知识 MUST NOT 进骨架**（四原则 / 元素事实 / 哪几个相位跑检查，都是「写完才判得出的事」，且相位名与检查点排布会漂）。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案（模块头表述 / 测试 doc 的抬锚口径 / 两条失败文案）同批更新。**净增来源是 `path` / `entry` 两句与三值换面**：其余段落逐字保留；超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 拓扑登记 / 手改出口 / 留给判断四段任一。
- **尽力增强、不炸 run**：知识拼装失败 SHALL 降级为 `preamble = None`，MUST NOT 让发起点 `Err`、MUST NOT 中断 run；知识文本 MUST NOT 含 `<>` 一类占位符。
- **单条 System**：该知识 MUST NOT 以独立第二条 System 消息下发。

#### Scenario: 五段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含五段语义：三资产分工（含「文档是产品面」）、拓扑 / 登记两层（含可读出判据与跨相位落笔顺序）、三条不可越界（文档不列接口 / schema 不写理由 / TOML 不造空元素）、工具面（**全相位读四件**的「何时用」+ **两格例外**（`archi_api` / `archi_generate`）+ 写两件的「参数面即字段清单」+ 手改出口一句 + 自检纪律）、留给判断 + 兼容；MUST NOT 出现语法教学段

#### Scenario: 语法知识零残留

- **WHEN** 对骨架做机械检查
- **THEN** 零示例 TOML 围栏（` ``` ` 计数为 0）、零 `[element.` 前缀、零字段值域行、零结构诊断词（`orphanHierarchy` / `dependsOnAncestor` / `invalidValue` / `unknownField` / `missingField` / `syntaxError` 全零命中）、零 `entry` 三档长表

#### Scenario: 三条不可越界逐条在场

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；`x-` 面封闭**五项逐名**在场；「空 schema」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 五项枚举有机械守卫

- **WHEN** 从骨架的 `x-` 面枚举里删掉一项（如删 `x-constructor`）后跑知识语料测试
- **THEN** 测试红（`指令表收窄且新行集可判` 的 needle 集逐名核对两新键的带反引号原样文本）；恢复该项后绿——枚举本身不得只靠人眼守

#### Scenario: 手改出口是永久内容

- **WHEN** 审查骨架「工具面」段的最后一句
- **THEN** 该句含三要素：①「工具表达不了的才手改」的适用边界；②「改完必须自查」（点名 `archi_module`）；③ 坏模型由读取面报错（带 `file:line`）；MUST NOT 被表述为过渡措施或待删项；且句内不含「重排」一类已被写面接管的动作

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两工具的 `parameters` / `archi_scaffold` 草稿
- **THEN** 骨架零值域行；`gate` / `api` 的合法值与缺省档在 `archi_element` 的对应 `description` 内逐值在场（由 `ALL` 派生）且在草稿词典各有一行；`kind` 三值语义在枚举描述与草稿词典内逐值在场——「散文删掉的」都能在工具面查到

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进（七工具面 + 八 archi 工具不变），MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_drift` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_module` 带 `file:line`」「契约面可调 `archi_api` 查两轴（**仅已下发该工具的会话**）」「生成物过期调 `archi_generate` 重生成、MUST NOT 手改生成物（**仅已下发该工具的会话**）」「写盘后画布不自动更新、提示用户刷新」「续接历史会话先取当下模型」六条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 + 接口两条同目录资产）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述（它属 `desktop-archi-api` 与后续 change 的判据面）；零「object 等同 JSON 对象」的复述（写闸已强制，骨架再加只是复述）；字节门限按重测值同批冻结

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 判据与相位知识不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零四原则 / 零「元素有代码 ⇒ error」/ 零「哪几个相位跑架构检查」类表述；零 `archi_check` / `apicheck` 一类步名与报告版本号；`x-` 面五项枚举仍逐名在场

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件（`archi_search` / `archi_module` / `archi_drift` / `archi_scaffold`）与两件写工具（`archi_element` / `archi_relation`）逐名在场；`archi_api` / `archi_generate` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），MUST NOT 出现「读五件」式并列、MUST NOT 写成无条件可用；含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`

#### Scenario: 知识文本三值且无索引

- **WHEN** 取架构会话知识文本（`source = "archi"` 的 `preamble`）并检查封闭词汇
- **THEN** `kind` 三值与 `ElementKind::ALL` 同序相等；`domain` / `INDEX.toml` / 「入口三态解析链」零命中；`entry` 三态句与 `path` 覆盖范围句在场；`gate` / `api` 两组逐字保留；看护配置句为 `ignore` / `exclude` / `pathRules` 三键

### Requirement: 写工具的响应体与错误面契约

两个写工具的输出 SHALL 走**三通道**（`Err` 阻塞零落盘 / `warnings` 已落盘有未阻断事实 / `changed` 幂等凭据），MUST NOT 增设 `hints` 一类第二通道（拆开后模型可能只看 message 不看 hint）：

```jsonc
{ "warnings": [ … ],                                   // 恒在场；空数组 = 无异常
  "action": "upsert", "element": "Backend.Core.Billing",
  "file": ".dev-team/architecture/graph/model/02-backend-core.toml",
  "hash": "sha256:9c2e…",                              // 写后新值 = 下一次 expect
  "created": true, "changed": ["kind", "summary"],
  "relations": { "created": 1, "updated": 0, "deleted": 1, "unchanged": 2 },
  "counts": { "elements": 10, "relations": 10 },       // 本文件（重解析结果）
  "model":  { "elements": 56, "relations": 129 },      // 全模型（前值 ± 增量）
  "reordered": { "moved": 3, "blocks": ["Desktop.Views.Changes.Flow",   // 搬迁块（cap 8）
                 "Desktop.Views.Changes.Renderers", "Desktop.Views.Changes.Agent"] } }
```

- **`warnings` 恒在场**：`archi_element` 的判据与降噪不变式归 `desktop-archi-model`「写面反馈判据（六条 warnings 与降噪不变式）」；本工具只负责把它序列化进响应（`kind` / `severity` / `message` 三字段，`kind` 与 `severity` MUST NOT 在此另作裁剪或重定档）。**判据集是六条，第 6 条的 `kind` 由 `ambiguousOwner` 换为 `duplicatePath`（本变更）**——同一判据在写面与装载期共用一个诊断词，条件是「同根 ∨ 同入口」两条；工具面 MUST NOT 硬编码 kind 白名单，`warnings[].kind` 的取值面因此横跨三套封闭词汇（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`）。**档位分叉显式在此登记**：同一个 `duplicatePath` 在写面是 `warn`（只提示）、在装载期是**结构化诊断**（整图停摆、读面 `is_error`；报告面落在 `model.structuralErrors`）——这是「此刻能不能改模型」的设计选择，不是本工具的缺陷；工具 MUST NOT 为对齐装载期而把写面档位改成 `error`。`archi_relation` 的 `warnings` SHALL 恒为空数组。**写入序规范化 MUST NOT 新增 warning 条目**（它不是判据）。
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` 的子集。**`changed` 空而盘上字节变化是正当形态**（首次把含历史错位的文件规范化），判据取 `changed` 空 **且** `reordered.moved = 0`。
- **`reordered` 恒在场**：`{ moved, blocks }`——`moved` 为本次搬迁的**块数真值**（永不截断），`blocks` 为各块首元素 FQN（元素面）/ `from` FQN（关系面），按文件序、**cap 8 项**（超出即截断，MUST NOT 附「…等 N 项」文本）；零值时也写 `{"moved":0,"blocks":[]}`（MUST NOT 省略字段）。语义与 cap 归 `desktop-archi-model`「模型写回原语族」的产出形状条，本工具 MUST NOT 在执行体内另算。
- **`archi_relation` 的响应是薄形**：`{ warnings（恒空数组）, action, from, to, file, hash, created, changed, reordered }`——**键面恰九项**；MUST NOT 携带 `relations` 四计数与 `counts` / `model`（一次写只动一条边，计数另经 `archi_drift` 取，不为一行数据付全量重解析）。`reordered` 照带（规范化已在 `apply_*` 内完成，零额外解析）。
- **`relations` 四计数**：`created + updated + deleted + unchanged` SHALL 恒等于入参 `relations` 数组长度（可直接断言的守恒式）；未给 `relations` 时四项皆 `0`（字段不省略）。
- **`counts` / `model`**：`counts` SHALL 等于写后该文件的重解析计数（与表头括号数字同源），`model` SHALL 等于全模型计数（前值 ± 本次增量），两者 MUST NOT 独立于重解析结果另算。
- **`hash`**：SHALL 与 `drift::file_hash` 同一函数产出、同一 `sha256:` 前缀——与 `expect` 可互喂（连续两次写同一文件零额外读）。首次规范化会让 `hash` 随搬迁变化，这是正当结果（`reordered` 已解释变化来源）。
- **响应不含元素 / 关系全文**（要看现状用 `archi_module`）；不含协议正文。
- **成功响应永不触达截断**：`warnings` ≤ 7 条 × ≤200 B + `reordered.blocks` ≤ 8 × ≤256 B + 其余计数与短串 ⇒ 结构上界 ≈ 4 KB ≪ `MAX_RESULT_BYTES`（50 000）。故**不设键序断言**——`serde_json` 未开 `preserve_order`，把 `warnings` 写在对象首位不是机制，防御性排布亦不构成契约；真正需要体量纪律的是 `Err`（见下）。

**错误面分层**（判据一律来自既有单点，MUST NOT 另立词汇）：

| 层 | 场景 | 承载 |
|---|---|---|
| E1 入参 | `action` / `element` / `relations[].to` 缺失或空、四处封闭值域、**八行上限** | 执行体显式检查（`ok_or_else` 形态），文案点名参数与合法值 |
| E2 前置读数 | 模型已有结构诊断（含本变更新增的 `entryOutsidePath` / `duplicatePath`） | `dto::graph_diagnostics_error` 的**全量形**（MUST NOT 为写工具另写第二份诊断渲染） |
| E3 语义 | 祖先缺失 / 端点不存在 / 删除有引用 / `kind × path` 冲突 / 批量四条 / 跨文件内联边 | `EditError`（`EditErrorKind` + 事实段） |
| E4 落点 | `file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席 | `EditError` |
| E5 删除 | 元素 / 关系（含内联 `delete`）不存在 | `EditError`（附候选或现有出边） |
| E6 自证 | 渲染后仍有诊断 / 回读不等 | `EditError` + **零落盘** + 「这是工具缺陷」语义 |
| E7 并发 | `expect` 与当前文件哈希不等 | `EditError`（expect / 当前双值 + 两条出路） |

- **四条硬纪律**：① 第一行自足（`Err` 含 `重试：` / `下一步：` / `改用 <工具名>` 之一，或含可复制 JSON 参数片段）；② 字面与词表同源（`gate` 不写「档位」、诊断词不译中文）；③ 不猜（给候选不代选）；④ 一次报全（MUST NOT 首错短路）。**序违例不在任何一层**——规范化没有 `Err` 臂，E1–E7 七层与 `EditErrorKind` 的 23 值面逐字不变。
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` ≤32 × ≤128 / `summary`·`desc` ≤512 / `entry`·`doc` ≤1024 / `file` ≤256）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。

#### Scenario: 三通道可辨

- **WHEN** 分别以「写坏模型」「只改 `summary` 的合法 upsert」「与现状同值的 upsert」「指向不存在关系的内联 `delete`」调用 `archi_element`
- **THEN** 依次为：`Err` 携诊断清单（零落盘）/ `warnings = []` 且 `changed = ["summary"]` / 幂等（`changed = []` ∧ `reordered.moved = 0`、盘上字节零变化）/ `Err` 列出同 `from` 的现有出边（零落盘）

#### Scenario: 降噪不变式在工具面成立

- **WHEN** 对 `api = declared` 且契约 md 缺失的元素分别调「只改 `gate`」与「改 `path`」两次 upsert
- **THEN** 前者 `warnings = []`；后者 `warnings` 含 `path` 诱发的条目；两次的 `warnings[].kind` 恒为三套既有词汇集的 `as_str` 之一（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`），severity 与判据面单点同值；规范化搬迁块不产任何 warning

#### Scenario: 写面提示与装载期停摆分叉

- **WHEN** 对某元素 upsert 一条与另一元素同根的 `path`，随后对该模型取一次读面（`archi_module` 或 `archi_drift`）
- **THEN** 工具响应 `warnings` 含一条 `kind = "duplicatePath"` / `severity = "warn"`，响应其余键（`hash` / `changed` / `counts` / `model` / `reordered`）照常在位；读面命中同 `kind` 的结构诊断（`elements` / `relations` 清空、`is_error` 为真、`message` 含「重复的根」并点名双方 FQN）——两处同 `kind` 不同面，工具面 MUST NOT 因装载期停摆而改写 `severity`

#### Scenario: 四计数守恒与幂等

- **WHEN** 一次 upsert 传入三条 `relations`（一条新建、一条改 `desc`、一条 `delete`），再一次以完全相同的参数重放
- **THEN** 首次 `relations = { created: 1, updated: 1, deleted: 1, unchanged: 0 }`（四者之和 = 3）且 `changed` 非空；重放时该边已不存在或值已相同 ⇒ 逐项按实计（`unchanged` 吸收），四者之和仍 = 3，`changed = []`，盘上字节零变化

#### Scenario: 成功响应体量与计数可对拍

- **WHEN** 取任一成功响应并序列化，随后对该文件重解析、对全模型取 `archi_drift`
- **THEN** 响应长度 < `MAX_RESULT_BYTES`；`counts` 与文件重解析计数及表头括号数字三者相等；`model` 与 `archi_drift` 报告的 `model.elements` / `model.relations` 逐值相等

#### Scenario: Err 第一行自足且值域点名

- **WHEN** 以非法 `action` 与过期 `expect` 分别调用
- **THEN** 前者文案点名合法值（`upsert` / `delete`）与参数名；后者给 expect / 当前双值并含两条出路之一（`重试：` 或「省略 expect 直接覆盖」）；两例均零落盘

#### Scenario: 搬迁块在两写工具同形

- **WHEN** 新建一个父元素已有后续兄弟的元素；随后对一条 `from` 已有组的 `(from, to)` 调 `archi_relation { action: "upsert" }`；再各重放一次
- **THEN** 元素面响应 `reordered.moved ≥ 1` 且 `blocks` 含该新元素 FQN；关系面响应 `reordered.moved = 1`、`blocks = [<from>]`（新条目落组尾）；两次重放均 `moved = 0` 且盘上字节零变化；`archi_relation` 响应的键面恰九项（含 `reordered`，仍无 `counts` / `model` / `relations`）

## Module Contract

### 模块增量：工具面口径（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/sdk/archi_tool.rs` | scaffold 模板 | `SCAFFOLD_TEMPLATE`：`kind` 三值（`domain` 零命中）、`entry` 三态注释、`path` 覆盖范围注释；`scaffold_payload` 的缺省 kind 改 `composite`；`__KIND__` 替换与 `ElementKind::ALL` 派生不变 |
| `crates/infra/agent/src/sdk/archi_tool.rs`（`archi_api` / `archi_generate` 执行体） | 响应面 | `archi_api` 描述面两类生成物 + 冷启动空集；`archi_generate` 响应 `written` / `unchanged` / `conflicts` 零 `INDEX.toml` 路径 |
| `crates/infra/agent/src/sdk/archi_tool.rs`（写工具响应装配） | warnings 序列化 | 第 6 条 `kind` 取 `DiagnosticKind::duplicatePath.as_str()`；`warnings[].kind` 面横跨三套封闭词汇；`archi_relation` 仍恒空数组 |
| `crates/infra/agent/src/sdk/mount.rs` | 工具描述 | `archi_module_definition()` 六句（`absence` / `categories` / `generatedPath` 三态）；`archi_api_definition()` 两类生成物 + 冷启动空集；`archi_scaffold_definition()` 的 `kind` 三值与「省略取 `composite`」；`archi_generate` 两类射程；`INDEX.toml` / `via` / `domain` 零命中 |
| `crates/infra/agent/src/archi-knowledge.md` | 知识骨架 | `kind` 三值 bullet；`path` / `entry` 纪律句；`config.json` 三键；生成物两类；`INDEX.toml` / `domain` / 「入口三态解析链」零命中；`gate` / `api` 逐字保留 |
| `crates/infra/agent/src/archi_knowledge.rs` | 注入拼装（零代码面变化） | 词表注入仍取 `ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` / `DiagnosticKind::ALL`；`DiagnosticKind::ALL` 长度随 11 值（对拍自动红/绿）；`entry` / `doc` 仍不进派生词表 |
| `crates/infra/agent/src/sdk/tools.rs` | 接口定义写闸的射程说明（纯措辞随动） | `validate_interface` 的「其余一切路径（源码 / 文档 / 模型 TOML / `INDEX.toml` / `.i.rs` / `.i.ts`）写前零校验」删 `INDEX.toml` 一词（生成物只剩两类）；射程封闭、`INTERFACE_VERIFIED_NOTE` 回执与「校验单点 = `archi::validate_schema`」零改动 |

### API: 工具响应（线面三处）

| 项 | 变化 | 描述 |
|---|---|---|
| `resolvedEntry` | `via` → `absence` | 三字段形状不变；`EntryAbsence` 两值 + `null` |
| `assets.interface.categories` | 新增 | `BTreeMap<String, usize>`，与 `def_shape` 同源 |
| `generatedPath` | 三态收紧 | 仅「有值且形态合法」给串；`none` / 未声明为 `null` |
| 工具注入矩阵 / 档位 | 零改动 | 五只读 + 三写的成员与 `(phase, role)` 矩阵逐字不变 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 知识文本以外的 prompt / 会话 story | 零改动 |
| 工具名 / 参数 schema / `ToolTier` / `ToolExec` | 零改动 |
| `archi_search` / `archi_drift` | 零改动（`archi_drift` 的响应面换面属 `desktop-archi-drift`） |
| `archi_element` 的 `warnings` 判据本体 | 零改动（第 6 条换词属 `desktop-archi-model`，本能力只序列化） |

### 机械随动登记（纯成员删除，实现期按行替换，不改规则）

| 位置 | 旧文 | 新文 |
|---|---|---|
| 「archi_generate 生成物工具」的语义句 / 写作范围 / 用法响应（基线 `:351` / `:362` / `:366`） | 三类生成物（含架构域 `INDEX.toml`） | 两类生成物（入口同级 `.i.rs` / `.i.ts`）；「只写全部生成物」的规则不变 |
| 「模型 = 源码（两条写入口与写纪律）」（基线 `:559` / `:590` / `:605`） | 生成物只剩 `INDEX.toml` / `.i.rs` / `.i.ts` 三类 | 生成物只剩 `.i.rs` / `.i.ts` 两类；「MUST NOT 手改生成物」「`archi_generate` 只写生成物」逐字保留 |
| 「archi 工具面注入与 (phase, role) 矩阵」（基线 `:426`） | 只写三类生成物 | 只写两类生成物 |
| 「知识分层与工具面同批移动」的移动清单（基线 `:743` / `:746` / `:755`） | `kind` 四值语义（454 B） | 历史增量留档：该清单记录上一轮移动量，`四值` 一词指当时值集；活规则由本 delta 的三值句承载 |
| `desktop-archi-agent` 的 Module Contract 历史行（基线 `:953` / `:1022` / `:1083` / `:1084` / `:1115` / `:1116` / `:1143` / `:1153` / `:1161`） | `INDEX.toml` / `domain` / 四值 | 历史增量留档；活规则以上文 MODIFIED 块与本表为准 |
