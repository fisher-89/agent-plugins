# desktop-archi-agent（delta）

> 基线：`openspec/specs/desktop-archi-agent/spec.md`。**本变更**：MODIFIED ×1（archi_detail 只读工具的定位契约——`categories` 键集合六键 → 八键）。归档时 MODIFIED 原位替换同名 requirement，其余 requirement 逐字不动。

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
  - `interface` **只给键名摘要，不给 content**：`ops` = 带 `x-function` 的 `properties` 键 **∪ op reexport 键**（`properties.<k>` 带外部 op 指针者，`is_op_reexport` 单点 predicate，与 `dto::interface_asset` 同源）、`classes` = 带 `x-class` 的条目键（顶层内联与 `$defs` 两处）、`types` = `$defs` 本地定义键、`reexports` = 纯 `$ref` alias 键；**`categories` = `$defs` 形状分布（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`，键集合固定八键、零值可省可留；`array` / `map` 由条目层具名容器触发）**——它与前三者同一次 `$defs` 遍历产出（`def_shape` 单点），MUST NOT 另读一次 schema；`abstract` 是四形态的一句话判读；`present = false` 时四数组为空、`categories` 为空表、`bytes = 0`；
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
- **THEN** `abstract` 依次为「接口面留白」/「只有操作」/「只有类型」/「含透传」；`ops` / `classes` / `types` / `reexports` 逐键与 schema 逐项相等；`categories` 的八键分布与 `dto::def_shape` 逐项同源（`class` / `reexport` / `enum` / `variant` / `scalar` / `object` / `array` / `map`），且不同 `$defs` 不做第二次读盘；容器条目（`array` / `map`）在场时对应键计数递增（零值键可省可留）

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

## Module Contract

本能力**零产品代码改动**（仅规格表述随动）：`categories` 的八键由 `Backend.Core.Archi` 的 `def_shape` → `dto::interface_asset` 单点投影，`archi_detail` 读面经 `dto` 单点消费，`crates/infra/agent` 的产品代码逐字不变。

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Core.Archi`（`crates/core/archi/src/dto.rs` / `api/mod.rs`） | `categories` 投影源 | `def_shape` 增 `array` / `map` 两臂 ⇒ `ArchiInterfaceAsset.categories` 键集合由六键扩为八键（零值键可省可留，字典序）；`archi_detail` 的 `assets.interface.categories` 随 `dto::interface_asset` 自动得到八键，agent 侧零改动 |

### API / CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|------|------|------|
| `archi_detail` 响应形状 | 零改动 | 字段面与 `categories` 类型（`Record<string, number>`）不变；仅键集合取值域由六形状扩为八形状 |
| `crates/infra/agent/src/sdk/mount.rs` 工具描述 / `archi-knowledge.md` | 零改动 | `categories` 描述句泛型消费；知识文本无受影响表述（体量锚不动） |
| 现有 agent 侧测试夹具（`six_shape_root` 六键断言） | 零改动 | 零值键可省 ⇒ 六形状夹具仍出恰好六键，断言不翻面 |
