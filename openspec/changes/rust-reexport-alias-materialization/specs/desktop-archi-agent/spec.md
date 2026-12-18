## MODIFIED Requirements

### Requirement: archi_detail 只读工具的定位契约

SDK 引擎 SHALL 提供专用只读工具 `archi_detail`（不在七通用工具 `TOOL_NAMES` 封闭集内，经工具名字清单受控注入），语义为**定位**（已知在看哪个模块），并 SHALL 一次给全该模块的**三份资产**：

```jsonc
{ "name": "archi_detail",
  "parameters": { "element": "必填。元素 FQN（坐标问题用 archi_resolve）" } }
```

- **`element` 必填、未知键显式拒绝（本变更）**：省略 `element` SHALL 返回 `is_error` 并指路 `archi_resolve`（坐标）/ `archi_search`（发现），MUST NOT 返回全元素列表；`file` / `files` / `dirs` 一类未知键 SHALL 显式 `Err` 并指路 `archi_resolve`——只加 `required` 拦不住「同时传 `element` 与 `file`」时的静默忽略。
- 指定 `element` 时响应 SHALL 含：`element`（`fqn` / `kind` / `path` / `summary` / `metadata` / `modelFile` / `modelLine` / `entry` / `api` / `doc`）、`dependsOn`（`target` + `description`）、`dependedBy`（`source` + `description`）、`children`（直接子元素 FQN）、`doc`（模型 `doc` 单值，仅 `api = none` 元素可能有值）、`api`（并列契约状态字段）、`resolvedEntry`、`fileHash`、**`assets`（三份资产的结构面）**、**`reading`（一句话读法指引）**。`docs` 数组与 `warnings` 数组两个位次已退役。
- **`assets` 的三段 SHALL 各自独立 `present`，MUST NOT 全或全无**：

  ```jsonc
  "assets": {
    "topology":  { "file": "<模型声明文件>", "line": 105, "out": 0, "in": 3 },
    "interface": {                                       // 唯一凭据
      "path": "<models>/…/<叶段>.schema.json", "present": true, "bytes": 276,
      "ops": [], "classes": [], "types": [], "reexports": [],  // 键名即定义
      "reexportedAs": [],                                      // 一跳再导出别名（本变更）
      "categories": { "class": 1, "reexport": 0 },        // $defs 形状分布
      "abstract": "接口面留白（schema 在盘且无 op / 无类型）" },
    "doc": {
      "path": "<models>/…/<叶段>.md", "present": true, "bytes": 3680, "lines": 62,
      "headings": ["定位与功能", "环境背景", "模块内共识", "关键状态", "特殊场景"] }
  }
  ```

  - `topology` 取模型事实（`modelFile` / `modelLine` + 出边数 / 入边数），零额外读盘；
  - `interface` **只给键名摘要，不给 content**：`ops` = 带 `x-function` 的 `properties` 键 **∪ op reexport 键**（`properties.<k>` 带外部 op 指针者，`is_op_reexport` 单点 predicate，与 `dto::interface_asset` 同源）、`classes` = 带 `x-class` 的条目键（顶层内联与 `$defs` 两处）、`types` = `$defs` 本地定义键、`reexports` = 纯 `$ref` alias 键；**`categories` = `$defs` 形状分布（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`，键集合固定、零值可省可留）**——它与前三者同一次 `$defs` 遍历产出（`def_shape` 单点），MUST NOT 另读一次 schema；`abstract` 是四形态的一句话判读；`present = false` 时四数组为空、`categories` 为空表、`bytes = 0`；
  - **`reexportedAs`（本变更）**：`ArchiInterfaceAsset` 增 `reexportedAs: ArchiReexportAlias[]`，每条一跳：`{ name, element, alias }`——`name` 本元素内的名字（op 名或 `$defs` 名）、`element` 再导出方 FQN、`alias` 再导出名。算法 SHALL 只扫本元素 FQN 的**父链**（前缀 FQN 逐级；不扫全仓、不跑 `load_contracts`）：对每个 schema 在盘的祖先读 JSON——① `properties.<alias>.$ref` 是 op 指针且目标解回 `E.fqn` ⇒ `{ name: <op>, element: 祖先, alias }`；② `$defs.<alias>.$ref` 是纯透传条目且目标同元素 ⇒ `{ name: ref 名, element: 祖先, alias }`。**只有一跳**（不做不动点、不合并调用方、不做 effectiveCallers）；兄弟元素（同 crate 非祖先）不在父链上、扫不到（已知边界）；语言无关（schema 词汇中立，TS 同享）；`interface_asset` 加别名入参（`module_detail` 算好传入，存在性探测仍单点）；`present = false` 时为空数组。`archi_detail(Ask)` 因此能给出「改 `Ask.validate` 前先看再导出方」的指针（再调一次 `archi_detail(Orchestration)` 看 `ask_validate` 的 `dependedBy`，**一跳，不递归**）；
  - `doc` 给 **`##` 段名 + 字节 + 行数**，MUST NOT 内联正文；`present = false` 时 `headings` 为空。
- **`reading` SHALL 是工具输出的一部分**（静态文本，零变量插值）：内容须表达三条——① 理解本模块已足够（拓扑看 file/line 与出入边、接口看键名、文档看段名）；② 文档正文用 `read` **整读**（文档无结构，MUST NOT 用 `grep` / `offset` 拼凑）；③ 接口不必整读（`assets.interface` 的键名即定义）。
- **`resolvedEntry`（入口解析结果）**：SHALL 为 `{ path: string | null, absence: "undeclared" | "disabled" | null, problem: string | null }` 三字段（字段不省略）：

  | 态 | `path` | `absence` | `problem` |
  |---|---|---|---|
  | 有入口且可用 | 入口路径 | `null` | `null` |
  | 未声明 `entry` | `null` | `"undeclared"` | 人读成因（设计阶段；入口判据是 warn） |
  | `entry = "none"` | `null` | `"disabled"` | `null`（合法终态，零判据） |
  | 有值但不可用 | `null` | `null` | 人读成因（形态非法 / 不在盘） |

  判据 SHALL 由 `api::paths::entry_state` **单点**求值（MUST NOT 在工具执行体或 `dto` 内另写入口解析、MUST NOT 复用 `apiFindings` 的判定分支）；该字段 MUST NOT 承载 `entry` 四条判据的长表。**`via` 已退役**：约定候选删除后 `convention` 无产出者，`explicit` 退化为 `path.is_some()` 的同义反复——MUST NOT 以「兼容旧响应」为由保留。
- **`fileHash`（单文件内容哈希）**：单元素响应 SHALL 含 `fileHash: String`（形态 `sha256:<hex>`），值 SHALL 为「该元素声明文件（`modelFile`）的当前内容哈希」，与 `drift::file_hash` **同一函数产出**，`modelFile` 已在手 ⇒ 零额外读盘。该字段是**写面乐观锁的读侧闭环**：其值可直接作 `archi_element` / `archi_relation` 的 `expect`。语义边界两条：① MUST NOT 与报告里的聚合 `modelHash` 比较（不同粒度，且 `archi_check` 的工具面已不出该字段）；② MUST NOT 承担「模型是否被改动」的判定。
- `modelFile` + `modelLine` SHALL 来自解析器已产出的声明位置（零额外实现）。
- **元素不存在 SHALL 返回可诊断 `Err`（近似候选与总量提示 / 检索指路，两形态见下），MUST NOT 返回空对象**：「附近似 FQN」由下一条判据展开。
- **未知 FQN 的近似候选**：候选 SHALL 由「段序列归一 + 五档可命名判据」产出，MUST NOT 引入加权打分、相关度打分或任何相似度连续量：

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
  - **零候选 ⇒ 零候选句**：文案退回单行原文案，MUST NOT 出占位符、MUST NOT 追加「部分匹配清单」。
  - **文案两形态（四段多行 = 有候选 / 单行 = 零候选，末句本变更换面）**：
    - 有候选：`元素不存在：<输入>（模型共 <N> 个元素）` → `近似候选：` → 候选行（一条以上）→ `不知道 FQN 时用 archi_search 检索`（换行 + 两空格缩进，与 `diagnostics_error` 的多行先例同款）；
    - 零候选：`元素不存在：<输入>（模型共 <N> 个元素；不知道 FQN 时用 archi_search 检索）`（单行）。
  - **候选行形态**：`  <FQN> —— <一行 summary>`；`summary` 缺席时只出 `  <FQN>`（零 `——`、零占位符）；摘要 SHALL 截断到 60 字符以内（含 `…`，上限常量单点；按字符计，不按字节）。
  - **零隐式解析**：档 0 命中 MUST NOT 直接返回该元素的模块详情、MUST NOT 改写 `element` 入参、MUST NOT 在文案里标注「已纠正 / 已解析为」——候选只是提示，是否重调由 agent 决定（与写面 fail-closed 同一条：不代选）。
  - **单一判据**：候选算法与候选行渲染 SHALL 在 `archi::suggest` 单点（入参 `&Model` + 查询串，纯计算、零读盘、零索引——与 `archi_search` 的「每次现算」同纪律）；`archi::dto` 只拼首行与末句，MUST NOT 在投影层另算距离或另拼候选行。**其余三处「元素不存在」（`archi_relation` / `archi_contract` 的 `bootstrap` / 写面反馈）MUST NOT 接线**，文案逐字不变。
  - **不进响应体**：候选只进 `Err: String`——MUST NOT 进 DTO / `specta::Type` / IPC 命令面 / 生成绑定（零 `bindings:export`）。
  - **范围边界**：「近似到某个具体元素」归本工具；「模糊列举」（如 `Runtime` 想找所有 `*Runtime`）归 `archi_search`，候选 MUST NOT 兼任发现面。
- 模型结构错时 SHALL 返回结构化诊断清单作为 `Err`（绝不 panic）；**两类结构错（`entryOutsidePath` / `duplicatePath`）同样经该面返回**，使 agent 能看出「模型本身坏了」而不是「没有这个模块」。
- 响应 SHALL 经 `archi::dto` 单点投影产出（MUST NOT 在工具执行体内另拼一份 JSON）。
- **`api` 并列字段**：SHALL 仍为四字段对象（`status` / `contractPath` / `schemaPath` / `generatedPath`）——`status` SHALL 为「接口定义在案」的事实值（`declared` ⟺ `<叶段>.schema.json` 在盘）；三条路径 SHALL **各自按自身在盘事实出线**；路径派生全经 `foundation::layout` 与 `api::paths` 单点（MUST NOT 行内拼路径）；`generatedPath` 在入口不可用时为 `null`（生成物路径是入口的函数——三态里只有「有值且形态合法」有路径可派生）。
- **`doc` 并列字段**：`doc` SHALL 为 repo 相对 POSIX 路径单值或 `null`；约定只有 `api = none` 元素会填——该约定**无机械判据**；该字段**零判据**，仅作呈现事实。
- **描述面（`mount.rs`）SHALL 含五句且总量 ≤1500 B**：① 「**理解模块先调本工具**：三份资产的路径与结构面都在 `assets`」；② 「接口的唯一凭据是 `.schema.json`」；③ 「文档正文用 `read` 整读（无结构），接口不必整读（键名即定义）」；④ 「`resolvedEntry` 给入口三态；`fileHash` 可直接作写工具的 `expect`」；⑤ 「坐标问题（文件 / 目录）用 `archi_resolve`，不知道 FQN 用 `archi_search`」。MUST NOT 复制字段语法长表，MUST NOT 残留 `docs` 词汇，MUST NOT 出现 `via` / `入口三态解析链` / `INDEX.toml`，MUST NOT 保留与 `resolve.elements[]` / `resolve.neighbors` 重复的叙述。

#### Scenario: 定位单元素一次给全三资产

- **WHEN** 模型会话中调用 `archi_detail(element="Backend.Infra.ArchiRuntime")`
- **THEN** 返回元素本体、出入边、子元素、`doc`、`api`、`resolvedEntry`、`fileHash` 与 `assets`（`topology` 的 `file` / `line` / 出入度数、`interface` 的键名摘要 + `categories` + `abstract`、`doc` 的段名 / 字节 / 行数）与 `reading`；响应内 MUST NOT 出现文档正文与 schema 全文

#### Scenario: 三资产各自 present 独立

- **WHEN** 分别对「文档与接口都在盘」「只有接口在盘」「只有文档在盘」「两份都没有」四个元素调用
- **THEN** `assets.interface.present` 与 `assets.doc.present` 逐例为 `(true,true)` / `(true,false)` / `(false,true)` / `(false,false)`；不存在的资产其 `path` 仍给出派生串（或 `null` 仅当元素无 `path`）、`bytes = 0`、数组与 `categories` 为空；MUST NOT 出现「缺一份则三段全空」

#### Scenario: 接口摘要四形态可辨且 categories 同源

- **WHEN** 分别对空 schema、只有 op、只有类型、含透传 alias 的四个元素取 `assets.interface`
- **THEN** `abstract` 依次为「接口面留白」/「只有操作」/「只有类型」/「含透传」；`ops` / `classes` / `types` / `reexports` 逐键与 schema 逐项相等；`categories` 的六键分布与 `dto::def_shape` 逐项同源（`class` / `reexport` / `enum` / `variant` / `scalar` / `object`），且不同 `$defs` 不做第二次读盘

#### Scenario: 文档段名与整读指引

- **WHEN** 对一份 62 行、6 个 `##` 段的文档取 `assets.doc`
- **THEN** `headings` 恰为 6 个段名（不含 `#` 前缀）、`lines` / `bytes` 与磁盘一致；`reading` 含「整读」与「MUST NOT 用 `grep`」两条

#### Scenario: 无入参即 Err 并指路

- **WHEN** 省略 `element` 调用 `archi_detail()`（含 `element = ""` 的空白形态）
- **THEN** 返回 `is_error` 且文案指路 `archi_resolve`（坐标）/ `archi_search`（发现）；响应体 MUST NOT 含全元素列表（零 `fqn` 数组、零 8900 B 量级的薄概览载荷）

#### Scenario: 未知键被显式拒绝

- **WHEN** 以 `{ element: "Backend.Core.Archi", file: "…/archi_tool.rs" }` 或仅 `{ files: [...] }` / `{ dirs: [...] }` 调用
- **THEN** 三者均 `is_error` 且文案点名非法键并指路 `archi_resolve`（`file` MUST NOT 被静默忽略后照常返回详情）；零写盘、零副作用

#### Scenario: 入口三态可辨

- **WHEN** 分别对「显式 `entry` 命中在盘文件」「未声明 `entry`」「`entry = "none"`」「`entry` 指向不存在文件」四元素调用 `archi_detail(element = …)`
- **THEN** 依次为 `{ path: "<显式值>", absence: null, problem: null }` / `{ path: null, absence: "undeclared", problem: "<成因>" }` / `{ path: null, absence: "disabled", problem: null }` / `{ path: null, absence: null, problem: "<成因>" }`；判据与 `apiFindings` 的 `apiEntryMissing` 逐例一致（同一 `entry_state` 求值）；`via` 在响应内零命中

#### Scenario: 坏模型可辨

- **WHEN** 模型文件被写坏（语法错 / 环 / `entryOutsidePath` / `duplicatePath`）后调用 `archi_detail`
- **THEN** 返回结构化诊断（含 `file:line`）且 `is_error` 为真；执行体不 panic，run 不中断（agent 可转去修模型）

#### Scenario: api 三路径各自独立且 generatedPath 随入口三态

- **WHEN** 对「接口在盘、文档缺失且入口可用」与「接口缺失、文档在盘且 `entry = "none"`」两元素调用
- **THEN** 前者 `api.status = "declared"`、`schemaPath` 有串、`contractPath` 为 `null`、`generatedPath` 有串；后者 `api.status = "none"`、`contractPath` 有串、`schemaPath` 为 `null`、`generatedPath` 为 **`null`**（无入口即无生成物路径）

#### Scenario: doc 字段原样投影且零判据

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、`api = declared` 的元素调用 `archi_detail`
- **THEN** 依次为「路径串」/ `null` / `null`（字段不省略）；`declared` 元素若写了 `doc` 也原样投影、零判据

#### Scenario: fileHash 闭环可走通

- **WHEN** 先 `archi_detail(element = X)` 取 `fileHash`，再调 `archi_element { action: "upsert", element: X, summary: "…", expect: <fileHash> }`，随后用响应里的 `hash` 再调一次
- **THEN** 第一次写成功；两次 `hash` 与各自落盘后 `drift::file_hash(声明文件)` 逐字相等；把报告里的聚合 `modelHash` 当 `expect` 用则 `Err`

#### Scenario: 契约正文不经工具响应

- **WHEN** 审查 `archi_detail` 响应体与体积
- **THEN** 只含 `api` 四字段（状态 + 三路径）、`doc` 单值、`resolvedEntry` 三字段、`fileHash`，以及 `assets` 的键名 / 段名 / `categories` 摘要与 `reading` 静态一句；零签名、零 `$defs` 正文、零散文、零文档正文、零全元素列表

#### Scenario: 契约路径零 api 段残留

- **WHEN** 对本仓契约在案元素（`Backend.Infra.ArchiRuntime`）取 `archi_detail` 响应，并审查三个路径串
- **THEN** `contractPath` 为 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`、`schemaPath` 为同目录的 `.schema.json`；三串内零 `architecture/api` 形态

#### Scenario: 未知 FQN 给近似候选（拼写与没打完两档）

- **WHEN** 以 `element = "Backend.Infra.ArchiRuntim"`（末段拼写错）与 `element = "Backend.Inf"`（没打完）分别调用
- **THEN** 两者 `is_error` 为真且响应体为空；文案为四段多行形——首行 `元素不存在：<输入>（模型共 <N> 个元素）`、次行 `近似候选：`、候选行 `  <FQN> —— <一行 summary>`、末行 `不知道 FQN 时用 archi_search 检索`；前者首条候选为 `Backend.Infra.ArchiRuntime`（档 3），后者首条候选为 `Backend.Infra`（档 2）；前者候选内 MUST NOT 出现父容器 `Backend.Infra`（候选比输入少一段 ⇒ 档 1 不成立；段数不等 ⇒ 档 2 / 3 不成立；输入非单段 ⇒ 档 4 不成立），也 MUST NOT 出现输入自身

#### Scenario: 零候选退回单行文案

- **WHEN** 以 `element = "Foo.Bar"` / `"Nonexistent"` / `"Runtime"` 三个无近似候选的输入调用
- **THEN** 三者文案逐字为 `元素不存在：<输入>（模型共 <N> 个元素；不知道 FQN 时用 archi_search 检索）`（单行、零 `近似候选：` 行、零占位符）；`is_error` 仍为真；`Runtime` MUST NOT 因 `Backend.Infra.AgentRuntime` 含该词而命中（档 4 要求末段相等或距离 ≤ 1，`runtime` 与 `agentruntime` 距离为 5）

#### Scenario: 只差写法仍 Err（零隐式解析）

- **WHEN** 以 `element = "backend.core.archi"`（大小写）、`"Backend/Infra/ArchiRuntime"`（分隔符）、`"Backend.Core.Archi."`（尾分隔符）调用
- **THEN** 三次均 `Err`（MUST NOT 直接返回该元素的模块详情、响应体为空）；候选首条为对应元素（档 0）；首行逐字回显入参原文；文案内零「已纠正 / 已解析为 / 已替换为」一类改写说明

#### Scenario: 候选上限与摘要预算

- **WHEN** 以命中多条的元素名（如 `Core` / `Agent`）调用，并对摘要超长与摘要缺席的两类元素取候选行
- **THEN** 候选恰 ≤ 3 条，序为「档号升序 → 档 1 内多余段数升序 → FQN 字典序」，同一输入连续两次调用逐字相等（确定性、零缓存）；超预算摘要以 `…` 结尾且该候选行的摘要部分总长 ≤ 60 字符；`summary` 缺席的候选行只出 `  <FQN>`（零 `——` 分隔、零占位符）

#### Scenario: 其余三处「元素不存在」文案零随动

- **WHEN** 以同一个未知 FQN 分别调用 `archi_relation`、`archi_contract(action = "bootstrap")` 与 `archi_element`（写面）
- **THEN** 三处文案逐字等于各自基线形（`元素不存在：…（模型共 N 个元素）` / 判据句 + 事实段），零 `近似候选：` 行；候选判据只在 `archi_detail` 接线，MUST NOT 顺手接到其余三处

#### Scenario: reexportedAs 只扫父链且恰一跳

- **WHEN** 对 `Backend.Core.Orchestration.Ask` 取 `assets.interface.reexportedAs`（父 `Backend.Core.Orchestration` 的 schema 在盘，`properties.ask_validate.$ref = "./Orchestration/Ask.schema.json#/properties/validate"`）；对 `Backend.Core.Orchestration` 取同字段；对父 schema 缺席的元素取同字段
- **THEN** `Ask` 的 `reexportedAs` 恰 `[{ name: "validate", element: "Backend.Core.Orchestration", alias: "ask_validate" }]`（父链只查一跳前缀，零 `load_contracts`、零全仓扫描）；`Orchestration` 自身无祖先再导出 ⇒ 空数组；父 schema 缺席 ⇒ 空数组（零报错）

#### Scenario: reexportedAs 含 $defs 类型透传同表

- **WHEN** 祖先 schema 的 `$defs.Y = { "$ref": "<本元素>.schema.json#/$defs/Y" }`（纯透传条目）
- **THEN** `reexportedAs` 记 `{ name: "Y", element: 祖先 FQN, alias: "Y" }`（与 op 指针同表、同排序规则）；兄弟元素（同 crate 非祖先）的 reexport 不在父链上 ⇒ 零命中（已知边界）

#### Scenario: interface.ops 含 op reexport 键

- **WHEN** 某元素 schema 的 `properties` 同时含 `x-function` 键 `parse` 与 op reexport 键 `ask_validate`
- **THEN** `assets.interface.ops` 含两名（`ask_validate` 与 `parse` 同列）；`classes` / `types` / `reexports` 与 `categories` 逐字不变；两键共用 `is_op_reexport` 判据、不另写局部判据

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**：三资产分工 + 模块文档要点 + 拓扑 / 登记两层 + 设计顺序 + 三条不可越界 + 工具面 + 留给判断：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；`<叶段>.schema.json`（与文档同目录）答「跨过这条边时接触面长什么样」（接口，**唯一凭据**）；`<叶段>.md`（同目录）答「跨 api 的模块知识：定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景」（理由）。文档以跨 api 视角写、不按单个接口叙事；单个 api 的语义与约束归 schema 描述位。**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、schema 不写理由、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读，人 + AI 共读；接口由写闸校验、人经 UI 阅读。**接口导出面的 reexport 形态（本变更）**：`properties.<别名>` 可用 `$ref` 指向同 crate 子元素 schema 的 op（`<相对前缀><叶段>.schema.json#/properties/<op>`）——父以别名 reexport 子元素 op（子留 `validate`、父出 `ask_validate`），同名消歧；跨元素复用类型的生成形态 `.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`（手写父 `pub use ask::validate as ask_validate;`）、`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`。
- **模块文档要点（C）**：文档五类内容——定位与功能 / 环境背景（`apis` / `types` 依赖之外的边界，含不归它管的事项）/ 模块内共识（错误处理、并发、生命周期、命名）/ 关键状态、枚举与配置 / 特殊场景（条件 → 反应，按 Q&A 记）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进 schema 描述位（如 `x-function.description`），类型与签名形状由 schema 承载，文档只写跨 api 的取值语义、默认值与迁移条件。
- **拓扑 / 登记两层**：同一个模型文件里两种身份——**拓扑**（真值来自人的决策：元素存在 / `kind` / 父子层级 / 关系存在 + 方向 + `desc` / `summary` / `metadata`）与**登记簿**（真值来自代码与磁盘事实：`path` / `entry` / 关系上选用的名字，分 `apis`（跨边使用的导出名）与 `types`（跨边引用的类型名）两类；关系方向 = `from` 依赖 `to`）。**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。** 元素身份是 FQN、目录只是布局；`summary` 写一句话定位、`desc` 写关系原因，展开的理由与场景归模块文档。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（接口键）→ 最后理由（模块文档）；三者 MUST NOT 倒置（先写理由再改接口会让文档反复重写）。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状的唯一持有者是 schema；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **schema 不写理由（模块级）**——`x-function.description` 写单个 api 的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` **五项**（逐名列出，MUST NOT 写成「见 spec」），MUST NOT 自造新前缀键；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与计数全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**各一句「何时用」（`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标：文件或目录 → 归属 · 资产在盘 · 缺口 / `archi_check` 判定：哪里违反判据）；**两格例外**（`archi_trace` 追依赖与影响面 / `archi_contract` 契约产物起草与生成）只在**登记与接触面的写权会话**（dev-design / code-analyze 的 executor 与 archi 来源臂）下发，骨架 SHALL 以「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句表述，MUST NOT 把两者与四件并列成「读六件」、MUST NOT 用相位名 / 检查点排布教学；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`；句内零目录字面量，方位在程序追加段）；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物 → `archi_contract`。**读法**：接口看键名即定义、不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑；**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话；**手改出口（永久内容）**：工具表达不了的才手改 TOML（**适用边界** = 批量整理 / 同层手排序——子树连续与关系组连续由写面自动维持，手改拆开的子树会在下一次工具写时被合回，故「重排文件」不在边界内），改完必须 `archi_detail` 自查——坏模型由读取面报错（结构诊断带 `file:line`）；**生成物过期调 `archi_contract` 重生成、MUST NOT 手改——该句限定在已下发该工具的会话**。自检纪律：改完 `archi_check` 非空即逐条修（给范围缩小）；`archi_contract`（`bootstrap`）查契约草稿仅在已下发该工具的会话。契约资产 `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填，非法由 `archi_check` 点名。生成物只有两类（入口同级 `.i.rs` / `.i.ts`），由接口定义渲染——架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 是否 `declared`、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**接口面留白（无对外约定）就写一个空 schema（`$defs {}` + `properties {}`），不要编造导出**；**`api` 两态：`declared` 承诺接口面、`none` 显式无接口面；留白 = 空 schema 在盘，schema 文件不在盘 = 缺失，两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写 `.schema.json`，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `kind` 的值域 SHALL 由工具面承载（参数 `description`）；`api` 两态语义以散文句进骨架（`declared` / `none`），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）——`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属**工具面纪律句**（写工具参数 `description`），不是值域行；判据长表 MUST NOT 复制进知识文本。
- **`path` / `entry` 的语义句 MUST 在骨架内**：骨架 SHALL 含「`path` = 元素覆盖哪些代码（目录或文件，模块必填、可多条）」与「`entry` = 元素的唯一出入口，三态：省略 = 设计阶段 / `"none"` = 明说无入口 / 有值 = repo 相对 + 源扩展名且 MUST 在 `path` 范围内」两句；MUST NOT 出现 `domain`、`INDEX.toml`、「入口三态解析链（约定默认）」三类词——`kind` 只剩三值，入口不再由盘面约定推导。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项是**协议词汇**，枚举本身 SHALL 在骨架内逐名列出；而「每个 `x-class` 至少一条构造通路」是跨元素判据面的事实，MUST NOT 进骨架。**判据档位与检查点知识 MUST NOT 进骨架**。
- **体量锚（本变更重测，MUST NOT 抬锚恢复语法教学）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`——LF 归一、去尾随换行）；两处精确 `assert_eq!` 与三处门限文案同批更新。**本变更净变来源**：`archi-knowledge.md` 补两句 reexport 形态（接口导出面的 op reexport 形态 + 跨元素复用类型的生成形态）⇒ 骨架 / 全文两精确值与门限文案按新实测同批重冻；超限 SHALL 压缩同段冗余表述（该两句亦须压字），MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一；**门限 9020 / 9209 与派生段 189 B 不动**。
- **尽力增强、不炸 run**：知识拼装失败 SHALL 降级为 `preamble = None`，MUST NOT 让发起点 `Err`、MUST NOT 中断 run；知识文本 MUST NOT 含 `<>` 一类占位符。
- **单条 System**：该知识 MUST NOT 以独立第二条 System 消息下发。

#### Scenario: 七段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含七段语义：三资产分工（含「文档是产品面」）、模块文档要点（五类内容 / 跨 api 视角 / 段名自定）、拓扑 / 登记两层（含可读出判据、关系方向与 `apis` / `types`、身份是 FQN）、设计顺序（跨相位）、三条不可越界（文档不列接口 / schema 不写理由 / TOML 不造空元素）、工具面（**全相位读四件**的「何时用」+ **两格例外**（`archi_trace` / `archi_contract`）+ 写两件的「参数面即字段清单」+ 探索顺序 + 读法 + 可用性 + 手改出口一句 + 自检纪律）、留给判断 + 兼容（`api` 两态与留白 ≠ 缺失）；MUST NOT 出现语法教学段

#### Scenario: 语法知识零残留

- **WHEN** 对骨架做机械检查
- **THEN** 零示例 TOML 围栏（` ``` ` 计数为 0）、零 `[element.` 前缀、零字段值域行、零结构诊断词（`orphanHierarchy` / `dependsOnAncestor` / `invalidValue` / `unknownField` / `missingField` / `syntaxError` 全零命中）、零 `entry` 三档长表

#### Scenario: 三条不可越界逐条在场

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；「文档不列接口」句含「导出名 / 签名 / 类型形状」，schema 句含「模块级」与「失败条件」，TOML 句含「`path` / 边 / 导出」；`x-` 面封闭**五项逐名**在场；「空 schema」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 五项枚举有机械守卫

- **WHEN** 从骨架的 `x-` 面枚举里删掉一项（如删 `x-constructor`）后跑知识语料测试
- **THEN** 测试红（`指令表收窄且新行集可判` 的 needle 集逐名核对两新键的带反引号原样文本）；恢复该项后绿——枚举本身不得只靠人眼守

#### Scenario: 手改出口是永久内容

- **WHEN** 审查骨架「工具面」段的最后一句
- **THEN** 该句含三要素：①「工具表达不了的才手改」的适用边界；②「改完必须自查」（点名 `archi_detail`）；③ 坏模型由读取面报错（带 `file:line`）；MUST NOT 被表述为过渡措施或待删项；且句内不含「重排」一类已被写面接管的动作

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两写工具的 `parameters`
- **THEN** 骨架零值域行；`api` 的合法值与缺省档在 `archi_element` 的对应 `description` 内逐值在场（由 `ALL` 派生）；`kind` 三值语义在枚举描述内逐值在场——「散文删掉的」都能在工具面查到

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进（七工具面 + 八 archi 工具不变），MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_check` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_detail` 带 `file:line`」「契约面可调 `archi_contract`（`bootstrap` / `generate`，**仅已下发该工具的会话**）」「生成物过期调 `archi_contract` 重生成、MUST NOT 手改生成物（**仅已下发该工具的会话**）」「接口看键名即定义、文档正文必须整读」「工具面以本会话实际下发为准」六条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段含模型声明目录与契约资产目录（文档 + 接口两条同目录资产）两处方位，零契约索引串，骨架零目录字面量

#### Scenario: 知识 config 句两键且 checks 必填

- **WHEN** 检查骨架「工具面」段的 `config.json` 句与知识全文
- **THEN** 句含 `` `config.json` ``、`` `ignore` / `exclude` ``、`checks` 必填（缺 `checks` 即非法）、两形态（元素级写 `element` / 成对写 `from` + `to`）与 `reason` 必填；`pathRules` 与 `archi-ignore-next-line` 在知识全文（骨架 + 派生段）零命中；体量四数（两处精确 `assert_eq!` + 两门限）按改写后新实测同批重冻

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述（它属 `desktop-archi-api` 与后续 change 的判据面）；零「object 等同 JSON 对象」的复述；字节门限按重测值同批冻结

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「关系方向 = `from` 依赖 `to`」「`apis` = 跨边使用的导出名 / `types` = 跨边引用的类型名」「元素身份是 FQN」「`summary` 一句话定位 / `desc` 关系原因」；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 判据与相位知识不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零四原则 / 零「元素有代码 ⇒ error」/ 零「哪几个相位跑架构检查」类表述；零 `archi_check` / `apicheck` 一类步名与报告版本号——**工具名 `archi_check` 本身只在工具面段作为工具名出现，MUST NOT 被读成步名**；`x-` 面五项枚举仍逐名在场

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）与两件写工具（`archi_element` / `archi_relation`）逐名在场；`archi_trace` / `archi_contract` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），MUST NOT 出现「读六件」式并列、MUST NOT 写成无条件可用；含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；含「工具面以本会话实际下发为准」「接口看键名即定义、文档正文必须整读」「生成物两类由接口定义渲染」；`archi_scaffold` / `archi_api` 零命中；骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`

#### Scenario: 知识文本三值且无索引

- **WHEN** 取架构会话知识文本并检查封闭词汇与遗留概念
- **THEN** 含 `kind` 三值语义与 `api` 两态语义（`declared` / `none`）；`domain` / `INDEX.toml` / `archi_scaffold` / `archi_api` 零命中；结构诊断全量词表不出现

#### Scenario: 冷启动指引句在场且体量锚同批重冻

- **WHEN** 对骨架做关键词断言并取 `knowledge()` 输出与骨架字节
- **THEN** 工具面段含冷启动指引句（无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素；首元素只能单段 FQN + 显式 `file`）；句内零目录字面量（模型声明目录方位仍只在程序追加段）
- **AND** 骨架与全文两处精确 `assert_eq!` 与门限文案按重测值同批重冻、门限 9020 / 9209 与派生段 189 B 不动

#### Scenario: reexport 形态句进骨架且体量四数重冻

- **WHEN** 检查骨架「三资产分工」段的两条 reexport 句并取 `knowledge()` 输出与骨架字节
- **THEN** 含 op reexport 形态句（`properties.<别名>` 用 `$ref` 指向同 crate 子元素 schema 的 op：`<相对前缀><叶段>.schema.json#/properties/<op>`；子留 `validate`、父出 `ask_validate`）与生成形态句（`.i.rs` 的 `pub type AskValidate = crate::ask::Validate;` / 手写 `pub use ask::validate as ask_validate;`、`.i.ts` 的 `export type { Validate as AskValidate } from '<specifier>';`）；骨架 / 全文两精确值与两门限文案按新实测同批重冻、门限 9020 / 9209 与派生段 189 B 不动；零围栏、零 `<>` 占位、零 `[element."` / `kind = ` 行首、零诊断词

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/dto.rs` | 接口摘要投影（本变更：ops 口径 + 一跳别名） | `ArchiInterfaceAsset.ops` 收集扩到「带 `x-function` ∨ op reexport（`is_op_reexport`，共享 predicate）」；新增出线类型 `ArchiReexportAlias { name: String, element: String, alias: String }`（`specta::Type` + `rename_all = "camelCase"`）；`ArchiInterfaceAsset` 增 `reexportedAs: Vec<ArchiReexportAlias>`（声明序在 `abstract` 之后，存在性探测仍单点）；`interface_asset` 加别名入参（`module_detail` 经 `api::mod::reexport_aliases_of` 算好传入）；`present = false` 时为空数组；零额外读盘（祖先 schema 读盘仅在 `reexport_aliases_of` 内、只沿父链） |
| `crates/core/archi/src/api/mod.rs` | 父链别名扫描 | `reexport_aliases_of(root, elements, target_fqn) -> Vec<ArchiReexportAlias>`：FQN 前缀链逐级 + 祖先 schema 在盘读 JSON + `reexport_target` + `is_reexport_entry` + `is_op_reexport`；一跳、零全仓扫描、零 `load_contracts`、确定性序 |
| `crates/infra/agent/src/archi-knowledge.md` | 知识静态骨架（`include_str!`） | 「三资产分工」段补两条 reexport 句（op reexport 形态 + 跨元素复用类型生成形态）；正文密实、零围栏、零 `<>` 占位、零 `[element."` / `kind = ` 行首、零诊断词；体量四数（骨架 / 全文精确值 + 两门限文案）按新实测同批重冻，门限 9020 / 9209 与派生段 189 B 不动 |
| `crates/infra/agent/src/sdk/archi_tool.rs` | `archi_detail` 执行体（零改动） | 响应仍经 `archi::dto` 单点投影：`assets.interface.reexportedAs` 与扩后的 `ops` 随 `module_detail` 自动带出，执行体零新分支、零新参数 |
| `crates/infra/agent/src/sdk/mount.rs` | 工具描述面（零改动） | 五句 ≤1500 B 与 `archi_contract_definition` 逐字不变（不改） |
