# desktop-archi-agent Specification（delta: archi-module-fuzzy-fallback）

## Purpose

把 `archi_module` 的**失败面**从一句承诺落到判据：元素不存在时给「近似候选」——段序列归一 → 五档可命名判据 → 确定性序（档号 → 档 1 内多余段数 → FQN 字典序）→ 上限 3 条 → 摘要预算 60 字符；零候选退回原文案。候选只进 `Err: String`，**零 DTO / 零 IPC / 零绑定 / 零 `specta::Type`**；八支 archi 工具的参数面与描述面、档位与注入矩阵逐字不变。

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
- **元素不存在 SHALL 返回可诊断 `Err`（近似候选与总量提示 / 薄概览指路，两形态见下），MUST NOT 返回空对象**；「附近似 FQN」由本变更展开成下一条判据。
- **未知 FQN 的近似候选（本变更）**：候选 SHALL 由「段序列归一 + 五档可命名判据」产出，MUST NOT 引入加权打分、相关度打分或任何相似度连续量：

  | 档 | 判据（逐档独立判定） | 典型形态 |
  |---|---|---|
  | 0 | 归一后段序列完全相等 | 只差写法（`backend.core.archi`、`Backend/Infra/ArchiRuntime`） |
  | 1 | 输入段序列是候选段序列的**子序列** | 漏层（`Backend.Archi` ⊂ `Backend.Core.Archi`） |
  | 2 | 段数相等 + 前缀段全等 + 末段是候选末段的**真前缀** | 没打完（`Backend.Inf` → `Backend.Infra`） |
  | 3 | 段数相等 + 前缀段全等 + 末段 **Damerau 距离 ≤ 1** | 拼写（`ArchiRuntim` / `Dialog` → `Dailog`） |
  | 4 | 输入是**单段**且与候选末段相等或 Damerau 距离 ≤ 1 | 单段 + 末段拼写（`ArchiRuntim` → `Backend.Infra.ArchiRuntime`）；末段**全等**的单段输入由档 1 覆盖（最低档），档 4 实际只接单段拼写 |

  - **归一化**：查询串与候选 FQN 各归一成「段序列」——ASCII 小写、非字母数字字符当分隔符、丢弃空段、**不拆驼峰**（`ArchiRuntime` 是一段）；归一后段序列完全相等**仍 `Err`**（见「零隐式解析」）。
  - **Damerau 距离**：相邻字符换位、单字符增 / 删 / 改各计 1（`Dialog → Dailog` 计 1，用 Levenshtein 会误判为 2）。
  - **「前缀段」= 除末段外的所有段**：这是父容器霸榜与真实候选中界——`Backend.Inf.AgentRuntime` 的前缀段是 `backend` / `inf`（缺层），故 MUST NOT 命中 `Backend.Infra.AgentRuntime`；容器元素（`Backend` / `Backend.Infra`）MUST NOT 因「段少」而恒占首位。
  - **排序**：档号升序 → 档 1 内「多余段数」升序 → FQN 字典序（三键确定性序，不是相关度）；**上限 3 条**（常量单点）。同一候选命中多档时**只出一次、取最低档号**；同一查询连续两次调用逐字相等（MUST NOT 跨调用缓存、MUST NOT 建索引）。
  - **零候选 ⇒ 零候选句**：文案退回单行原文案（逐字等于本变更前的串），MUST NOT 出占位符、MUST NOT 追加「部分匹配清单」。
  - **文案两形态（四段多行 = 有候选 / 单行 = 零候选）**：
    - 有候选：`元素不存在：<输入>（模型共 <N> 个元素）` → `近似候选：` → 候选行（一条以上）→ `省略 element 参数可看全部元素薄概览`（换行 + 两空格缩进，与 `diagnostics_error` 的多行先例同款）；
    - 零候选：`元素不存在：<输入>（模型共 <N> 个元素；省略 element 参数可看全部元素薄概览）`（单行，逐字等于本变更前的文案）。
  - **候选行形态**：`  <FQN> —— <一行 summary>`；`summary` 缺席时只出 `  <FQN>`（零 `——`、零占位符）；摘要 SHALL 截断到 60 字符以内（含 `…`，上限常量单点；按字符计，不按字节）。
  - **零隐式解析**：档 0 命中 MUST NOT 直接返回该元素的模块详情、MUST NOT 改写 `element` 入参、MUST NOT 在文案里标注「已纠正 / 已解析为」——候选只是提示，是否重调由 agent 决定（与写面 fail-closed 同一条：不代选）。
  - **单一判据**：候选算法与候选行渲染 SHALL 在 `archi::suggest` 单点（入参 `&Model` + 查询串，纯计算、零读盘、零索引——与 `archi_search` 的「每次现算」同纪律）；`archi::dto` 只拼首行与末句，MUST NOT 在投影层另算距离或另拼候选行。**其余三处「元素不存在」（`archi_relation` / `archi_api` 的 `bootstrap` / 写面反馈）本变更 MUST NOT 接线**，文案逐字不变。
  - **不进响应体**：候选只进 `Err: String`——MUST NOT 进 DTO / `specta::Type` / IPC 命令面 / 生成绑定（零 `bindings:export`）。
  - **范围边界**：「近似到某个具体元素」归本工具；「模糊列举」（如 `Runtime` 想找所有 `*Runtime`）归 `archi_search`，候选 MUST NOT 兼任发现面。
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

#### Scenario: 未知 FQN 给近似候选（拼写与没打完两档）

- **WHEN** 以 `element = "Backend.Infra.ArchiRuntim"`（末段拼写错）与 `element = "Backend.Inf"`（没打完）分别调用
- **THEN** 两者 `is_error` 为真且响应体为空；文案为四段多行形——首行 `元素不存在：<输入>（模型共 <N> 个元素）`、次行 `近似候选：`、候选行 `  <FQN> —— <一行 summary>`、末行 `省略 element 参数可看全部元素薄概览`；前者首条候选为 `Backend.Infra.ArchiRuntime`（档 3），后者首条候选为 `Backend.Infra`（档 2）；前者候选内 MUST NOT 出现父容器 `Backend.Infra`（候选比输入少一段 ⇒ 档 1 不成立；段数不等 ⇒ 档 2 / 3 不成立；输入非单段 ⇒ 档 4 不成立），也 MUST NOT 出现输入自身

#### Scenario: 零候选退回单行原文案

- **WHEN** 以 `element = "Foo.Bar"` / `"Nonexistent"` / `"Runtime"` 三个无近似候选的输入调用
- **THEN** 三者文案逐字为 `元素不存在：<输入>（模型共 <N> 个元素；省略 element 参数可看全部元素薄概览）`（单行、零 `近似候选：` 行、零占位符）；`is_error` 仍为真；`Runtime` MUST NOT 因 `Backend.Infra.AgentRuntime` 含该词而命中（档 4 要求末段相等或距离 ≤ 1，`runtime` 与 `agentruntime` 距离为 5）

#### Scenario: 只差写法仍 Err（零隐式解析）

- **WHEN** 以 `element = "backend.core.archi"`（大小写）、`"Backend/Infra/ArchiRuntime"`（分隔符）、`"Backend.Core.Archi."`（尾分隔符）调用
- **THEN** 三次均 `Err`（MUST NOT 直接返回该元素的模块详情、响应体为空）；候选首条为对应元素（档 0）；首行逐字回显入参原文；文案内零「已纠正 / 已解析为 / 已替换为」一类改写说明

#### Scenario: 候选上限与摘要预算

- **WHEN** 以命中多条的元素名（如 `Core` / `Agent`）调用，并对摘要超长与摘要缺席的两类元素取候选行
- **THEN** 候选恰 ≤ 3 条，序为「档号升序 → 档 1 内多余段数升序 → FQN 字典序」，同一输入连续两次调用逐字相等（确定性、零缓存）；超预算摘要以 `…` 结尾且该候选行的摘要部分总长 ≤ 60 字符；`summary` 缺席的候选行只出 `  <FQN>`（零 `——` 分隔、零占位符）

#### Scenario: 其余三处「元素不存在」文案零随动

- **WHEN** 以同一个未知 FQN 分别调用 `archi_relation`、`archi_api(action = "bootstrap")` 与 `archi_element`（写面）
- **THEN** 三处文案逐字等于各自基线形（`元素不存在：…（模型共 N 个元素）` / 判据句 + 事实段），零 `近似候选：` 行；候选判据本轮只在 `archi_module` 接线，MUST NOT 顺手接到其余三处

## Module Contract

### 模块增量：archi-module-fuzzy-fallback（失败面判据）

主基线既有行逐字沿用；本变更只动 `Backend.Core.Archi` 的候选面与 `archi_module` 的 `Err` 文案（参数面、描述面、档位、注入矩阵、DTO、IPC、绑定全部零改动），受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/suggest.rs`（新） | 候选判据单点（本变更新增） | 段序列归一（ASCII 小写 + 非字母数字作分隔 + 丢空段 + **不拆驼峰**）→ 五档判据（0 全等 / 1 子序列 / 2 末段真前缀 / 3 末段 Damerau ≤1 / 4 单段末段相等或 ≤1）→ 排序（档号 → 档 1 多余段数 → FQN 字典序）→ 上限；纯计算、入参 `&Model` + 查询串、零读盘、零索引、零跨调用缓存 |
| `crates/core/archi/src/suggest.rs`（渲染面） | 候选行渲染单点 | 每条 `  <FQN> —— <summary>`；`summary` 缺席只出 `  <FQN>`；摘要按字符截断到 60（含 `…`）；零候选 ⇒ 空（调用方零追加句）；两个上限常量在本文件单点（MUST NOT 在 `dto` 写字面量） |
| `crates/core/archi/src/suggest.rs`（类型面） | 进程内类型 | 候选项结构（FQN + `summary: Option<String>`）——**零 `specta::Type`、零 serde、不进 DTO** |
| `crates/core/archi/src/dto.rs` | 投影单点（本变更改一处分支） | `module_detail` 的未命中分支改为「首行 + 候选块 + 末句」；候选经 `suggest` 单点取用，本层零距离计算、零第二份候选行拼装；零候选时逐字退回基线单行；命中路径（详情投影）与结构诊断分支逐字不变 |
| `crates/core/archi/src/lib.rs` | crate 根（本变更一行） | `pub mod suggest;`（与 `search` 同址同形）；模块头 doc 的模块清单一并点到候选面；**零新增 `pub use`**（无跨 crate 消费者，候选不进 crate 根出口） |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/**`（候选面）

| 项 | 变化 | 描述 |
|---|---|---|
| `suggest::near` | 新增 | `&Model` + 查询串 → 候选项有序表（上限 3）；判据五档逐档独立、无权重 |
| `suggest::block` | 新增 | 候选项表 → 多行块或空；行形 / 缩进 / 摘要预算的单点 |
| 常量（条数上限 / 摘要预算） | 新增 | 两个数字单点持有；测试以常量锚定（MUST NOT 散落字面量） |
| `dto::module_detail` | 改 | 未命中分支拼两形态文案 |
| `dto` 其余投影入口 | 零改动 | `graph_view` / `module_overview` / `search` / 详情投影逐字不变 |

### API: 工具响应（不进 DTO）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_module` 的未知元素 `Err` | 改 | 两形态：四段多行（有候选）/ 单行逐字（零候选）；`is_error` 恒为真、响应体恒为空、`cap_result` 截断单点不变 |
| `archi_module` 参数面 / 描述面 | 零改动 | `element` 单字段、六句描述、`ToolTier::Read`、注入矩阵逐字不变 |
| 其余三处「元素不存在」 | 零改动 | `archi_relation` / `archi_api` 的 `bootstrap` / 写面反馈文案逐字不变 |
| DTO / IPC / 绑定 | 零改动 | 候选只进 `Err: String` ⇒ 零 `specta::Type`、零命令、零 `bindings:export` |

### 测试增量

| 文件 | 断言 |
|---|---|
| `crates/core/archi/src/suggest_test.rs`（新） | 五档正例逐档（档 0 `backend.core.archi` / 档 1 `Backend.Archi` / 档 2 `Backend.Inf` / 档 3 `Backend.Infra.ArchiRuntim` / 档 4 `ArchiRuntim`）；零候选四例（`Nonexistent` / `xyzzy` / `Foo` / `Runtime`）；父容器不霸榜与复合错法四例零候选；排序三键与「多档只出一次」；上限与摘要预算（CJK / ASCII 各一例，摘要缺席只出 FQN）；归一化不拆驼峰；纯函数性（连续两次逐字相等，零缓存） |
| `crates/core/archi/src/dto_test.rs` | `module_detail` 未知 FQN 两形态逐字断言（有候选四段多行 / 零候选单行 = 本变更前文案）；既有「元素不存在 + 总数」断言保留；结构诊断分支零改动 |
| `crates/core/archi/src/lib.rs` | `#[cfg(test)] mod suggest_test;` 挂载行（与既有 `mod search_test;` 同址同形） |

### Component / CLI: 范围面

| 项 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/package.json` | 改 | patch +1（desktop 源码改动一条 patch；`tauri.conf.json` 经 `"version": "../package.json"` 跟随，`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |
| 前端组件 / 画布 / 契约面板 | 零改动 | 候选不进任何 DTO 与 UI；无 IPC 变化 |
| `.dev-team/architecture/**` | 拓扑 / 接口定义 / 生成物零改动；**模块文档补初稿** | 零新增元素 / 关系（54 元素 / 142 关系）；`.schema.json` 与 `.i.*` 零变化（候选面无可进契约的纯标量操作）；`Backend/Core/Archi.md` 补两处——面地图加「候选兜底」一行、不变量加「候选是提示，不是解析」一条（MUST NOT 列导出名） |
| `archi-knowledge.md` / 相位 prompt | 零改动 | 候选在工具响应里自解释；知识骨架体量锚与 14 份 prompt 逐字不变 |
