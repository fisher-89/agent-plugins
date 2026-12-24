## MODIFIED Requirements

### Requirement: 架构模型文件格式与字段封闭

架构模型 SHALL 落位 `<archi_dir>/graph/model/*.toml`（模型声明目录经 `foundation::layout::archi_graph_model_dir` 派生，MUST NOT 行内字面量），格式 SHALL 为 TOML「一元素一表头」：

```toml
[element."Backend"]
kind = "package"
path = ["./packages/desktop/src-tauri/"]

[element."Backend.Core.Auth"]
kind = "composite"
path = ["./src/auth/", "./src/auth-legacy/"]
summary = "认证与令牌签发"
metadata = { owner = "platform" }

[element."Backend.Core.Auth.Store"]
kind = "module"
path = ["./src/auth/store/"]

# 目录型壳的约定入口已不存在，显式 entry 是唯一写法；api 省略 = 由 entry 派生协议默认地址
[element."Backend.Shell"]
kind = "module"
path = ["./packages/desktop/src-tauri/src/"]
entry = "./packages/desktop/src-tauri/src/lib.rs"

# 尚未定义 i 文件：api = "none"（显式标记，零判据）；无公共 API 的元素同样用它
[element."Backend.Tools.ExportBindings"]
kind = "package"
path = ["./packages/desktop/src-tauri/crates/tools/export-bindings/"]
api = "none"
entry = "./packages/desktop/src-tauri/crates/tools/export-bindings/src/main.rs"

[[relation]]
from  = "Backend.Core.Auth.Store"
to    = "Backend.Core.Auth"
desc  = "复用错误类型"
apis  = ["ErrorCode"]       # 选填：值依赖名（消费侧值使用：TS 无 `type` 标记 / Rust 值引用）
types = ["AuthError"]       # 选填：类型依赖名（消费侧类型使用：TS `import type` / Rust 无值引用）
```

- **键形裁决**：`element` 表的键 SHALL 为**带引号的完整 FQN 单键**（`[element."Backend.Core.Auth"]`），MUST NOT 用未引号点分形式；层级 SHALL 由 **FQN 最长前缀**推导，MUST NOT 由 TOML 表嵌套推导。
- **字段面封闭**：元素字段 SHALL 为标量 / 数组 / **表**三形态；`metadata` 内联表与子表语义等价。元素身份只由表头键决定。子表形态若成为该 FQN 的**唯一**声明（元素表只有 `metadata`、缺必填的 `kind`）即 `missingField`，整份源全或无。
- **关系条目字段面（五键）**：`from` / `to` 必填，`desc` / `apis` / `types` 可选；`apis` 与 `types` SHALL 均为字符串数组（缺省空 = 不声明该种粒度）；`deny_unknown_fields` 语义不变。
- **`apis` 的值面四条**：只许名字（无空白 / 无 `::` / 不表达签名或类型形状）/ 逐项非空 / 同名不重复 / 显式空数组拒收；违反一律 `invalidValue` + 位置，模型停摆。
- **`types` 的值面 = `apis` 四条 + 跨清单同名（第六拒）**：同一 relation 内 `types ∩ apis ≠ ∅` ⇒ `invalidValue`。
- **`apis` / `types` 的取值域 = `to` 元素协议公共面**：名字 MUST 出现在目标元素协议声明集（`pub trait Ops` 方法 / `pub` 类型 / 协议 reexport；旧「`<叶段>.schema.json` 的 `properties` 键」换面），由 `apiRelationMismatch`（P1 恒 `error`）机械判；目标无协议地址（`api = none` / `path` 空 / 派生不出）时判不了、不报；留白面照报。比对 SHALL **逐字符**（MUST NOT 大小写折叠或驼峰归一）。**两张清单是消费侧依赖种类**：`apis` = 值依赖、`types` = 类型依赖；**公共导出名可进任一清单**；未导出的内部定义与协议里完全缺席的名字一律报 `apiRelationMismatch`；名字不可枚举的 import（`use …::*`、`import * as`、`export *`）不逐名对账，漂移面产 `globImport`。
- **`apis` / `types` 是开放值集，不进封闭词汇对拍**。
- **值域封闭**：`kind` 必填且 SHALL 为 `package` / `module` / `composite` 三值之一；`gate` 已退役；**`api`** 可选且 SHALL 为**三态之一**——省略（默认由 `entry` 派生协议地址）/ `"none"`（显式标记尚未定义 i 文件，无协议面期望）/ 单个 repo 相对源文件路径（显式协议地址）；`api` MUST NOT 为数组；`entry` 可选且三态（省略 / `"none"` / 单个 repo 相对路径）；`path` 字符串数组；`doc` 单个字符串（缺省 `null`）；`summary` 可选字符串；`metadata` 字符串→字符串自由表。**`docs` 已退役**（`unknownField`）；**`domain` 已退役**（`invalidValue`）。
- **`api` 的值面（解析期，`invalidValue`）**：`"none"` ∨（repo 相对 POSIX ∧ **以源文件扩展名结尾**：`rs` / `ts` / `tsx` / `js` / `jsx`）。规则同 `entry`：空串 / 无扩展名 / `..` 段 / 盘符 / 数组形态一律 `invalidValue`（并列三态与四扩展名）。`api = "declared"` 及一切旧二值写法**不再是合法值**（`invalidValue` 并列三态）。
- **`api` 的三条判据（与 `entry` 同族）**：① **形态合法**（`invalidValue`）；② **落位**：显式 `api` ∈ `path` 覆盖范围（等于某条文件型，或落在某条目录型之下；违反 ⇒ 装载期停摆 `outsidePath`，`message` 点名 `api` 字段）；③ **唯一**：不与任何其他元素的 `api`（或 `entry` 派生的协议地址）同值（违反 ⇒ 装载期停摆 `duplicatePath`，`message` 点名 `api` 槽）。**派生地址不判落位**（派生公式由 `entry` 保证在 `path` 内：`entry ∈ path` ⇒ 同目录同主干必在 `path` 内）。
- **`api` 省略且 `entry` 缺失 / `"none"` ⇒ 派生不出协议地址 ⇒ 静默**（D24：无入口 ⇒ 无协议，零 `outsidePath` / 零 `apiMissing`）；`outsidePath` 只判「有值但越界」。本仓 `Desktop.GeneratedBindings` 已写 `api = "none"` ⇒ 前后零命中；30 个前端元素无 `entry` / `api` 缺省 ⇒ 静默，**本变更不写模型**（D12 / D26）。
- **`path` = 元素的覆盖范围**：语义为「这个元素持有 / 覆盖哪些代码」，MUST NOT 承担入口推导；条目形态 repo 相对 POSIX；以源扩展名结尾 ⇒ 文件型，否则目录型；本变更不新增解析期形态校验。
- **`path` 的基数是 `kind` 的属性**：`package` 至多 1 条（0 条合法 = 纯容器；≥2 条 `invalidValue` 指向第 2 条，整图停摆）；`module` 不设上界；`composite` 选填。
- **`entry` = 元素的唯一出入口（三态）**：未声明（设计阶段，`apiEntryMissing` warn）/ `entry = "none"`（合法终态，零 finding）/ `entry = "<repo 相对路径>"`（正常，四条判据：基准 / 落位 / 存在 / 唯一）。值面（`invalidValue`）：`"none"` ∨（repo 相对 POSIX ∧ 源扩展名结尾）。②④ 违反为装载期停摆（`outsidePath` / `duplicatePath`），`EntryProblem` 恰两值（`Malformed` / `NotOnDisk`）。
- **存在判据按消费面而异**：检查面要求文件在盘；**协议地址派生面信任声明**——`entry` 或显式 `api` 已声明的新模块因此可获协议地址（写协议 / `format` 不等文件落盘）。
- **`doc` 是入口文档指针（零判据读者）**：单值 repo 相对 POSIX 路径；只有 `api = none` 的元素会写（约定而非机械判据）；值 MUST NOT 指向 `<archi_dir>/models/<分层目录…>/**` 与 `openspec/specs/**`（`invalidValue`）；零判据读者；`archi_module` 照原样投影。
- **三个指针都 MUST NOT 承载协议正文**：`entry` 是位置指针；`api` 是**协议地址 / 状态指针**（三态，见上）；`doc` 是入口文档指针；三者都 MUST NOT 让模型开始携带签名 / 导出符号 / 接口定义。**协议正文搬到入口同级的 `.i.*` 文件**（`desktop-archi-api`），模型只存指针；`api` 由旧二值 `ApiStatus` 改为三态字符串后，元素字段面仍七项（`kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`），`ELEMENT_FIELD_NAMES` 七项同序不变。
- **协议正文不经模型**：元素上 MUST NOT 出现接口 / 导出符号 / 签名一类协议**正文**字段——唯一允许的协议相关字段是三个指针（`api` / `entry` / `doc`）。
- **关系 `apis` / `types` 不属协议正文（边界区分）**：四维度可分（位置在关系 / 只有名字 / 权威在代码导出与协议 / 抗漂移）。
- 新元素不再有 `gate` 字段（已退役）。

#### Scenario: 三值 kind 解析成功

- **WHEN** 以合法模型（含 `package` / `module` / `composite` 三类元素）
- **THEN** 解析成功；每个元素的 `path` 缺省为空数组、`metadata` 缺省为空表、`entry` / `doc` / `api` 缺省为 `null`

#### Scenario: 非法 kind 被拒并列全合法值

- **WHEN** 模型写 `kind = "pakage"` 或 `kind = "domain"`
- **THEN** 解析返回 `invalidValue` 诊断，`message` 含 parser 原文并**列出全部合法值**（`package` / `module` / `composite`），模型整体判定为停摆态

#### Scenario: metadata 子表与内联表等价

- **WHEN** 两份模型只在 metadata 形态上不同：一份写内联表、另一份在带 `kind` 的 `[element."Backend.Core.Auth"]` 之后写子表 `[element."Backend.Core.Auth".metadata]` + 同两项
- **THEN** 两份都解析成功、零诊断；`metadata` 键值逐项相同；元素集里 MUST NOT 出现名为 `Backend.Core.Auth.metadata` 的元素

#### Scenario: metadata 子表成为唯一声明即缺 kind

- **WHEN** 某 FQN 只以子表形态出现（`[element."Backend.Core.Auth".metadata]`，没有带 `kind` 的 `[element."Backend.Core.Auth"]`）
- **THEN** 报 `missingField`（该 FQN 缺 `kind`），整份源全或无

#### Scenario: 未引号点分形式被拒

- **WHEN** 模型以 `[element.Backend.Core.Auth]`（未引号点分）声明层级
- **THEN** 报 `unknownField`：文案点名非法子键 `Auth`，整份源解析失败、不产出任何元素

#### Scenario: package 两条 path 被拒且整图停摆

- **WHEN** 某 `kind = "package"` 元素写两条 `path`
- **THEN** 解析返回一条 `invalidValue`，位置命中**第 2 条** `path` 所在行；此后 `graph_view` 返回 `elements = []` / `relations = []`（整图停摆）

#### Scenario: package 零条 path 与其余 kind 的多条 path 合法

- **WHEN** 解析一份模型：`package` 省略 `path`、`module` 写 5 条 `path`、`composite` 写 2 条 `path`
- **THEN** 三者全部解析成功、零诊断

#### Scenario: 未知字段与元数据未知键的两侧口径

- **WHEN** 元素表写 `gatte = "strict"`，同时 `metadata` 内写 `{ unknownKey = "x" }`
- **THEN** `gatte` 被拒（`unknownField` + 位置）；`metadata.unknownKey` 被接受

#### Scenario: docs 退役与 doc 单值

- **WHEN** 分别解析四份模型：一份写 `docs = ["./README.md"]`、一份省略 `doc`、一份写 `doc = "./README.md"`、一份写 `doc = ["./a.md", "./b.md"]`
- **THEN** 第一份 `unknownField`（模型停摆）；第二份 `doc = null`；第三份原样读出该字符串；第四份 `invalidValue`

#### Scenario: api 三态与旧二值被拒

- **WHEN** 解析四份模型：一份省略 `api`、一份写 `api = "none"`、一份写 `api = "./packages/desktop/x.i.rs"`、一份写 `api = "declared"`
- **THEN** 前三者均解析成功（省略者 `api = null`，语义 = 由 `entry` 派生；`"none"` 原样读出；路径原样读出）；第四份报 `invalidValue`（文案并列三态：省略 / `"none"` / repo 相对源文件路径），MUST NOT 把 `declared` 回落成缺省

#### Scenario: api 值面四类拒收

- **WHEN** 分别写 `api = "a"`（无扩展名）、`api = ["./a.rs"]`、`api = "../x.rs"`、`api = ""`
- **THEN** 四者各报一条 `invalidValue`（文案并列三态与四扩展名），不 panic、不把 `"none"` 当路径

#### Scenario: 单文件根元素声明入口

- **WHEN** 解析一个 `kind = "module"`、`path = ["./packages/desktop/src/views/welcome-view.tsx"]` 的元素，其 `entry = "./packages/desktop/src/views/welcome-view.tsx"`
- **THEN** 解析成功、零诊断

#### Scenario: 关系五键解析与缺省

- **WHEN** 解析四份模型：一份 `[[relation]]` 省略 `apis` 与 `types`、一份写 `apis = ["AgentInput", "SessionPanel"]`、一份写 `apis = ["SessionPanel", "AgentInput"]`、一份写 `types = ["ArchiGraph", "ArchiRelation"]`
- **THEN** 四者均解析成功；第一份 `apis = []` 且 `types = []`；第二 / 第三份逐字读出各自两项（顺序不参与身份）；第四份 `types` 两项且 `apis = []`

#### Scenario: apis 与 types 形状各五类拒收

- **WHEN** 分别写 `apis = ["config_path() -> PathBuf"]`、`apis = ["scan::ImportFact"]`、`apis = [""]`、`apis = ["A", "A"]`、`apis = []`；再把同样五类写到 `types` 上各一次
- **THEN** 十者各报一条 `invalidValue`（带位置），模型整体停摆

#### Scenario: 跨清单同名拒收

- **WHEN** 同一 `[[relation]]` 写 `apis = ["ErrorCode"]` 与 `types = ["ErrorCode"]`
- **THEN** 报一条 `invalidValue`，位置命中 `types` 侧该同名项，模型整体停摆

#### Scenario: 元素上的协议正文仍被拒而关系上的名字清单被接受

- **WHEN** 元素表写 `exports = ["parse"]`（元素级正文类字段），对照在同一模型的某条 `[[relation]]` 上写 `apis = ["parse"]` 与 `types = ["ParseOptions"]`
- **THEN** 前者 `unknownField`；后者解析成功

#### Scenario: 模型不含协议正文且字段面七项不变

- **WHEN** 审查任一模型文件的元素字段面
- **THEN** 元素字段只有 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 七项（`ELEMENT_FIELD_NAMES` 七项同序）；`api` 是三态字符串（`Option<String>`）、不再是 `ApiStatus` 枚举；任何签名 / 导出符号 / 接口定义写在该元素协议地址的 `.i.*` 文件

### Requirement: 结构诊断十一类分工与不 panic 纪律

模型诊断 SHALL 为结构化值（`kind` + `message` + `file` + `line` + 可选 `column`），按来源分两组：

```
parser / serde 免费（文案与 caret 不由本项目撰写）
├── syntaxError       漏引号 / 漏闭合 ] / 非法 TOML
├── missingField      缺 kind
├── invalidValue      kind / entry / api 非法值（列出全部合法值）
├── unknownField      gatte 之类拼错的键
└── duplicateElement  同文件内重复 key（+ 跨文件重复由聚合层补上）

archi 自实现（图规则）
├── cycle             成环（SCC 输出环路径）
├── dependsOnAncestor 元素依赖自己的祖先
├── unknownReference  关系引用不存在的元素
├── orphanHierarchy   子元素声明了而祖先未声明（层级取自 FQN 前缀的必然后果）
├── outsidePath       path / entry / api 声明的地址不在该元素 path 覆盖范围内（I4）
└── duplicatePath     同一归一路径 / 同一入口 / 同一协议地址被两个元素声明（I7 + I8 + I9）
```

- **`EntryOutsidePath` → `OutsidePath`（本变更，D23）**：变体名与线词换为 **`outsidePath`**（旧线词 `entryOutsidePath` 零命中）；**`DiagnosticKind` 仍 11 值**（`ALL` 长度断言不动，只是改名）。
- **三字段同一判据**：`outsidePath` 判「`path` 自身越界（落在观察根外 / 非 repo 相对）/ `entry` 越界 / `api` 越界」三字段；**`message` 必点名字段**（形如「元素 `{fqn}` 的 `{字段}` `{值}` 不在其 path 覆盖范围内…」；字段 ∈ {`path`, `entry`, `api`}）。三字段共用模板，**MUST NOT** 靠 `kind` 区分字段（同词分指，沿 `duplicatePath` 先例）。
- **`duplicatePath` 承载三类对象、message MUST 分指**：重复的 `path`（归一后同根）/ 重复的 `entry`（同值入口）/ 重复的 `api` 协议地址（同值，含显式 `api` 与 `entry` 派生撞车）共用同一 `kind`；`message` 以「重复的根」/「重复的入口」/「重复的协议地址」分指对象，MUST NOT 只写通用「重复」。归一复用 `api::paths::normalize_root` / `checked_root` 同一实现。
- **免费组 MUST NOT 自研**：五类诊断的文案、`line` / `column`、源码片段与 caret 指示 SHALL 原样沿用 parser 输出。`invalidValue` 的射程在 `api` 值面再扩用一次，**零新变体**。
- **自实现组 MUST 带可定位信息**：六类 SHALL 各给出 `file` + `line`（`cycle` 另列环上 FQN 路径；`unknownReference` 另指明引用方与缺失 FQN；`outsidePath` 另点名越界目标与字段；`duplicatePath` 另点名双方 FQN 与重复值）。
- **判定完整覆盖**：`orphanHierarchy` SHALL 在祖先 FQN 无对应元素声明时触发（隐式祖先 MUST NOT 被自动创建）。
- **绝不 panic**：解析 / 校验全过程 MUST NOT `panic` / `unwrap` 于输入数据；坏模型的表现恒为「返回诊断 + 停摆态」。
- **单次加载单次诊断**：一次读取 SHALL 返回全部诊断（不做首个错误短路）。

#### Scenario: 环被检出并给出路径

- **WHEN** 模型声明 `App.A -> App.B` 与 `App.B -> App.A`
- **THEN** 返回 `cycle` 诊断，`message` 含环上 FQN 路径与声明位置

#### Scenario: 依赖祖先被检出

- **WHEN** `Backend.Core.Auth.Store` 依赖自己的祖先 `Backend.Core.Auth`
- **THEN** 返回 `dependsOnAncestor` 诊断并指明元素与祖先

#### Scenario: 未定义引用被检出

- **WHEN** 模型声明 `from = "Backend.Core.Auth.Store"`、`to = "Backend.Core.Auth.Shared"` 而无该元素声明
- **THEN** 返回 `unknownReference` 诊断，指明引用方与缺失目标

#### Scenario: 孤儿层级被检出

- **WHEN** 模型只声明 `[element."Backend.Core.Auth.Store"]` 而无祖先声明
- **THEN** 返回 `orphanHierarchy` 诊断（`file` / `line` 指向该声明），MUST NOT 自动补建隐式祖先

#### Scenario: 三字段越界同词且 message 点名字段

- **WHEN** 分别构造 ① `path = ["./src/auth/"]` 而 `entry = "./src/billing/lib.rs"`；② 某元素 `api = "./src/other/x.i.rs"` 不在 `path` 内；③ `path = ["../outside/"]`（落在观察根外）的模型
- **THEN** 三条均判 `DiagnosticKind::OutsidePath`，`message` 分别点名 `entry` / `api` / `path` 字段与越界值；三者 `graph_view` 的 `elements` / `relations` 清空（整图停摆）；旧线词 `entryOutsidePath` 零命中

#### Scenario: 重复三对象各一条且 message 分指

- **WHEN** ① 两个元素都声明 `path = ["./src/shared/"]`；② 父子元素都声明 `entry = "./a/x.rs"`；③ 两元素 `api` 都写 `./src/shared/x.i.rs`（或一方显式与另一方由 `entry` 派生出同一地址）
- **THEN** 三者各返回 `duplicatePath`，`message` 分指「重复的根」/「重复的入口」/「重复的协议地址」并点名双方 FQN；均使模型停摆

#### Scenario: 一次列全不短路

- **WHEN** 模型同时含环、未定义引用、孤儿层级与一条 `OutsidePath`
- **THEN** 诊断列表同时含四类（不做首个错误短路）

#### Scenario: 坏模型不 panic

- **WHEN** 以语法错、非法枚举值、缺必填字段、越界入口等各类坏模型调用读取面
- **THEN** 均返回结构化诊断且进程不 panic；诊断数量与坏点数一一对应

### Requirement: IPC 命令面契约（七命令）

命令层 SHALL 提供七个命令，全部为薄包装（沿「三件事纪律」：解析入参 → 调 `archi` / store → 映射错误），MUST NOT 承载领域规则：

| 命令 | 入参 | 出参 / 语义 |
|---|---|---|
| `archi_graph` | `root` | `ArchiGraph`：正常态（元素 / 关系 / 标记；元素投影 `ArchiElement` 含 `api: Option<String>` 三态与 `doc` 模型拷贝；关系投影 `ArchiRelation` 含 `apis` 与 `types` 模型拷贝）或停摆态（诊断清单、零图数据） |
| `archi_module` | `root` + `element` | `ArchiModulePage`：`{ detail, slice, rollup }` 三段嵌套——`detail` 为 `ArchiModuleDetail`：元素 + 邻接 + 子元素 + `doc` + `api`（并列字段 = `contractPath` / `apiPath` 两路径）+ `fileHash`；`slice` / `rollup` 同既有；无 `counts`、无 `truncated` |
| `archi_change_summary` | `root` + `change_id` | `Option<ArchiChangeSummary>`：模型结构 diff；目录缺席或两侧等价 → `null` |
| `archi_drift` | `root` + `mode` | `ArchiDriftReport`：全量 / 增量两模式同源判定 |
| `archi_file_tree` | `root` | `ArchiFileTree`：源文件与模块根扁平投影；结构诊断非空 → `Err` |
| `archi_api_check` | `root` | `ArchiApiCheck`：`{ meta, unformatted, orphaned }`——协议格式与孤儿事实；零写盘 |
| `archi_api_format` | `root` | `ArchiApiWriteOutcome`：按 TOML 收录集刷规则管道（头注释块），`written` / `unchanged` 两列；**只增只改、从不删文件**；结构诊断非空 → `Err` 且零写盘 |

- 全部命令 SHALL 带显式 `root`；错误面 SHALL 为 `Result<T, String>`。
- `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` MUST NOT 写盘；**写命令恰为一条——`archi_api_format`**（旧 `archi_api_generate` 退役，`archi_api_format` 接位；只写头注释块，零删除），其余六条 MUST NOT 触碰磁盘。
- **`archi_module` 的 `fileHash` 并列字段**：`ArchiModuleDetail.fileHash: String`（`sha256:<hex>`）= 该元素声明文件的当前内容哈希，与 `drift::file_hash` 同一函数产出；MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较；薄概览条目 MUST NOT 携带该字段。
- **`archi_module` 的 `slice` 与 `rollup` 嵌套段**：逐字沿用（`subtree_slice` / `subtree_rollup` 投影；无 `counts` / 无 `truncated`；`module_detail_from` 同一次 load 两入口共用）。
- `archi_api_format` 只在 `mode = incremental` 的前端调用路径出现（格式权限归 `desktop-archi-contract-panel`）。
- 七个命令 SHALL 登记进命令清单并随 `bindings:export` 生成到 `bindings.ts`；命令清单与出线类型清单的机械守卫（`bindings/mod_test.rs`）SHALL 在同一 change 内随动。**本变更命令面 7 不变**（`archi_api_generate` → `archi_api_format` 改名接位，零新增命令）；出线 DTO 面按 `desktop-ipc-type-bindings` 同批。
- **`ArchiElement.api` 的投影形态**：`Option<String>`（与 `entry` 逐位同形）——`None` = 省略（由 `entry` 派生）/ `Some("none")` = 明说尚未定义 i 文件 / `Some("<路径>")` = 显式地址；`ApiStatus` 枚举与 `ALL` 常量退休；`ArchiElementBrief` 的五项（`fqn` / `kind` / `api` / `summary` / `hasPath`）不变、`api` 换类型。
- **`ArchiElement.doc` 的授权进场口径**：`doc` 是模型字段的投影拷贝（`api = none` 元素才可能填），与 `ArchiModuleDetail.doc` 同值同源；`api` 非 `none` 者仍可为 `null`（旧「`declared` 恒 `null`」的表述随 `ApiStatus` 退休改口为「`api` 非 `none` 时 `doc` 零判据读者、原样投影」）。
- **`ArchiRelation.apis` / `types` 的授权进场口径**：逐字沿用。
- **`archi_module` 的 `api` 并列字段（换形）**：`ArchiApiRef = { contractPath, apiPath }`（**两字段**，在盘才给串）；旧三路径（`contractPath` / `schemaPath` / `generatedPath`）与 `status` 四字段形态退休。`api` 是否「承诺协议」由 `ArchiElement.api` 唯一持有，`apiPath` 非 `null` ⟺ 协议文件在盘。
- **`archi_module` 的 `doc` 并列字段**：`Option<String>` 单值，**只有 `api` 非协议状态（`api = "none"`）的元素会填**；其余元素入口文档走 `api.contractPath`，MUST NOT 重复出线。

#### Scenario: 读命令零写盘

- **WHEN** 依次调用 `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check`
- **THEN** 磁盘字节零变化（模型、源码、文档与协议文件均只读）；取数结果与 `archi` 投影逐字段一致

#### Scenario: doc 单值与 api 三态在出参可辨

- **WHEN** 分别对 `api = "none"` 且声明了 `doc` 的元素、`api = "none"` 未声明 `doc` 的元素、以及 `api` 省略（由 entry 派生）的元素调用 `archi_module`
- **THEN** 前者 `detail.doc` 为该路径串；中者 `detail.doc = null`；后者 `detail.doc = null` 且入口文档只经 `detail.api.contractPath` 出线；响应内 MUST NOT 出现 `docs` / `warnings` 数组；`detail.element.api` 依次为 `"none"` / `"none"` / `null`

#### Scenario: 元素投影携带 api 三态与 doc 拷贝

- **WHEN** 分别取 `archi_graph` 的 `elements[]`、`archi_module` 的 `detail.element` 与薄概览条目
- **THEN** 前两者的元素对象均含 `api`（`Option<String>`）与 `doc` 字段，且 `archi_graph` 与 `archi_module` 对同一元素给出同值；`api` 不出现在 `ApiStatus` 枚举形态（`status` 键零命中）；薄概览条目零 `doc` 字段（五项不变）

#### Scenario: 关系投影携带 apis 与 types 模型拷贝且不带声明行号

- **WHEN** 取 `archi_graph` 的 `relations[]`（某元素对模型写了 `apis` 与 `types`）并审查命令清单与绑定产物
- **THEN** `ArchiRelation.apis` / `.types` 逐字等于模型原文（字段不省略，空则 `[]`），MUST NOT 含 `modelFile` / `modelLine`；`archi_relation` / `ArchiRelationDetail` 零命中

#### Scenario: archi_module 出参带两路径 api 字段

- **WHEN** 调用 `archi_module(root, element = "Backend.Infra.ArchiRuntime")`（协议与文档都在盘）与另一无协议元素
- **THEN** 前者 `detail.api.contractPath` 指向 `models/Backend/Infra/ArchiRuntime.md`、`detail.api.apiPath` 指向 `crates/infra/archi/src/lib.i.rs`；后者两字段按在盘事实（缺即 `null`）；响应内零 `schemaPath` / `generatedPath` / `status` 键；命令总数恰为七条

#### Scenario: 七命令在册且恰一个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰七条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_format`），每条各有对应包装；`archi_api_generate` / `archiApiGenerate` 零命中；源码中含写盘调用的命令恰为 `archi_api_format` 一条

#### Scenario: archi_module 的 apiPath 在盘才给串

- **WHEN** 某元素 `api` 省略且 `entry` 可用，但派生地址上的 `.i.rs` 不在盘；随后创建该文件再调一次
- **THEN** 第一次 `detail.api.apiPath == null`（元素 `api` 仍为 `null`）；第二次 `apiPath` 为该 repo 相对路径；两态都可辨，不靠 `status` 枚举

### Requirement: 写面反馈判据（六条 warnings 与降噪不变式）

`archi::edit` SHALL 在写回成功后给出一组**已落盘、未阻断**的事实（下称 warnings），供写工具转述。这组事实 MUST NOT 引入新判据、新词汇或新档位——它只是把既有判据面的词在写面重述一次：

| # | 条件（零成本事实：写工具已持有的字段值 + `Path::exists`） | kind（既有词，取自 `as_str`） | severity | message 尾句 |
|---|---|---|---|---|
| 1 | `package` / `module` 且 `path` 空 | `ArchiDriftKind::NoPath` | warn | 纯分组容器请改 `composite` |
| 2 | 某条 `path` 不在盘 | `ArchiDriftKind::PathNotFound` | warn | 先行声明可忽略 |
| 3 | `created = true` 且派生 `<叶段>.md` 不在盘（与 `api` 无关） | `ArchiApiFindingKind::DocMissing` | warn | 新建元素待补文档：理由写 `.md`、协议写 `<入口主干>.i.<ext>`（`archi_contract` 的 `format` 刷头注释块） |
| 4 | `api = "none"` 但派生协议地址上 **i 文件**已在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 删该协议文件或改 `api`（去掉 `"none"`） |
| 5 | `action = delete` 成功且该元素协议地址上 i 文件仍在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 一并清理（否则无人看管） |
| 6 | 本元素的某条 `path` 与**另一元素**的某条 `path` 归一后同根，**或**本元素的 `entry` 与另一元素的 `entry` 同值，**或**本元素的 `api` 与另一元素的协议地址同值（归一与分组归 `api::paths::duplicate_root` 单点） | `DiagnosticKind::DuplicatePath` | warn | 两个元素不得声明同一条 `path` / 同一个入口 / 同一个协议地址——重复会让双方都拿不到协议地址；改模型，不要改实现 |

- **第 3–5 条的换面**：`api` 由二值枚举改三态后，「`api = none` 而 schema 在盘」的条件换「`api = "none"` 而**协议 i 文件**在盘」（旧 schema 不再被读）；第 3 条尾句的 `.schema.json` / `bootstrap` 改为协议与 `format`。
- **第 6 条的 `kind`**：`ArchiDriftKind::AmbiguousOwner` 已退役（同根 / 同入口 / 同协议地址搬装载期 `duplicatePath`），写面 MUST 取 `DiagnosticKind::DuplicatePath.as_str()`；条件是「同根 ∨ 同入口 ∨ 同协议地址」三条——一次写回既可能制造重复的根 / 入口，也可能制造重复的协议地址。
- **三条 `doc` 事实已删除**：写面 MUST NOT 读 `doc`。
- **判据单源**：`kind` 字面量 SHALL 取自 `ArchiDriftKind::as_str` / `ArchiApiFindingKind::as_str` / `DiagnosticKind::as_str`；`severity` SHALL 取自 `crate::drift::report::severity(kind, element_has_code)` 单点；路径 SHALL 经单点函数派生——文档走 `api::paths::contract_path`、协议地址走 `api::paths::api_path` / `api_rel`（MUST NOT 在写面拼路径）。
- **第 6 条的事实来源：`&Model`**：`upsert_warnings` SHALL 收一个 `model: &Model` 参数（取值来自调用方已装载的那一份）；判据本体 SHALL 复用 `api::paths::duplicate_root`（入参泛化到「FQN + `path` 列表 + `api` 地址」）——MUST NOT 在写面另写一份归一或前缀比较。
- **写面只提示不阻断是设计选择**：写面 `load_model` 的结构诊断前置只查 parser 诊断（`parse_dir`），不查图诊断；第 6 条给同一诊断词的即时提示，下一次装载 / 检查会停摆。
- **零 drift 调用**：warnings 的推导 MUST NOT 调 `drift::check`（含 scan），MUST NOT 读 parser 之外的第二套模型；事实面只有三类：已持有的字段值、`Path::exists`、该模型内其他元素的 `path` / `entry` / `api`。
- **降噪不变式**：`action = upsert` 时，warnings 的 kind 集合 SHALL ⊆ 由 `changed` 诱发的 kind 集合（`created = true` 视为全字段变化）——`noPath` / `pathNotFound` / `duplicatePath` 只由 `path`（或 `kind` / `entry` / `api`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由 `created` 诱发；**只改 `summary` / `metadata` / `doc` ⇒ warnings 恒空**。`action = delete` 时仅允许第 5 条。第 6 条的诱发面共用路径类族（`api` 变动并入该族）。
- **不改判据面**：这六条 MUST NOT 进入 `ArchiDriftReport`（不进 `errors` / `warnings` / `apiFindings`、不影响 `status` / `passed`），MUST NOT 让 `ArchiApiFindingKind` / `ArchiDriftKind` 扩张（词汇组仍是**十二值** / 十值）；`DiagnosticKind::OutsidePath` / `DuplicatePath` 是**装载期**词汇，写面只是借用同一个词。

#### Scenario: 六条逐条可绿

- **WHEN** 分别构造 ① `package` 空 `path` ② `path` 指向不存在目录 ③ `created = true` 且派生 md 不在盘 ④ `api = "none"` 但派生协议地址上 i 文件在盘 ⑤ 删除元素后 i 文件仍在盘 ⑥ 本元素 `path` 与另一元素归一后同根（`./src/aa/` 与 `src/aa`）
- **THEN** 六种情形各产一条对应 kind 的 warning，severity 均为 `warn`；`kind` 字面量与 `ArchiDriftKind` / `ArchiApiFindingKind` / `DiagnosticKind` 的 `as_str` 逐字相等

#### Scenario: 第 6 条的三对象

- **WHEN** ① 把 `A` 的 `path` 写成与 `B` 同根；② 把子元素的 `entry` 写成与父元素相同的文件；③ 把 `A` 的 `api` 写成与 `B` 的协议地址同值；④ 写一个 `path` / `entry` / `api` 与他人均不相同的元素；⑤ 只改 `A` 的 `summary`
- **THEN** ①②③ 各产一条 `duplicatePath`（`warn`，message 分指「重复的根」/「重复的入口」/「重复的协议地址」并点名两侧 FQN）；④⑤ 零条

#### Scenario: 写面 warn 与装载期停摆的分叉

- **WHEN** 同一模型（含一处重复根）分别取 `archi_element` 响应的 `warnings[]` 与 `archi_graph` / `archi_drift` 的读数
- **THEN** 前者含一条 `duplicatePath` / `severity = "warn"`；后者 `diagnostics` 含同 kind、`elements` / `relations` 清空；两侧独立产出、互不引用

#### Scenario: doc 零诱发

- **WHEN** 对同一元素只改 `doc`（写值 / 清键 / 指向不存在文件三种）
- **THEN** 三次 upsert 的 `warnings` 均为 `[]`；`changed = ["doc"]`

#### Scenario: 判据面零变化

- **WHEN** 对同一模型分别取写工具响应的 warnings 与 `archi_drift` 报告
- **THEN** 报告的 `status` / `passed` / `apiFindings` / `warnings` 不因写面 warnings 变化；`ArchiApiFindingKind::ALL` 为**十二值**、`ArchiDriftKind::ALL` 为十值、`DiagnosticKind::ALL` 为十一值；源码中 `edit/` 目录零 `drift::check` 引用

### Requirement: `path` 与 `entry` 的范围不变式

模型元素的范围字段 SHALL 满足下表不变式（I1–I10，**本变更把 `api` 并入 I4 / I8 家族**）。分级尺子只有一条：**「此刻能否算出唯一答案」**——归属函数无定义（I4 / I7 / I8，其中 I4 以 `path` 非空为前置）必须**装载期停摆**；能算出唯一答案但声明未完成 / 存量不合理（I1 / I2 / I3 / I5 / I6）一律 **warn**。

| # | 不变式 | 违反时能否算出唯一答案 | 级别 | 判据机制 |
|---|---|---|---|---|
| **I1** | `entry` 三态之一必须显式给出 | 能（零实体） | warn | `apiEntryMissing`（未声明）；`"none"` 零判据 |
| **I2** | `entry` 单值、repo 相对、以源扩展名结尾（`"none"` 除外） | 能（零实体） | warn | `EntryProblem::Malformed` |
| **I3** | `path` ≥ 1 条（`module` / `package`） | 能（不归属） | warn | `noPath` |
| **I4** | **`entry ∈ path` 且显式 `api ∈ path`**（等于文件型 / 落在目录型之下）；**前置 = `path` 非空**（`path` 空时元素不持有覆盖范围、无落位矛盾可判，不产 `OutsidePath`——该形态归漂移面 `noPath` / `apiWithoutPath` warn） | **不能**（落位无定义） | **停摆** | `DiagnosticKind::OutsidePath`（三字段同词，`message` 点名字段；`path` 自身越界同判） |
| **I5** | 同级 `path` 范围互不包含（含相等），不分型态 | 能（最长前缀） | warn + 开关 | `ArchiDriftKind::siblingOverlap` |
| **I6** | 子范围 ⊂ 最近持 `path` 祖先的范围（严格） | 能 | warn + 开关 | `ArchiDriftKind::ancestorContainment` |
| **I7** | 同一归一路径被两元素声明 | **不能**（同长同前缀，无最长） | **停摆** | `DiagnosticKind::duplicatePath`（重复的根） |
| **I8** | 跨元素 `entry` 唯一 | **不能**（两元素要写同一个 `.i`） | **停摆** | `DiagnosticKind::duplicatePath`（重复的入口） |
| **I9** | **跨元素协议地址唯一**（显式 `api` 互不同值，且不与任何 `entry` 派生地址撞车） | **不能**（两元素共用一份协议） | **停摆** | `DiagnosticKind::duplicatePath`（重复的协议地址） |
| **I10** | `composite` 可空 `path`；非空时受 I5 / I6 | — | 同一判据面 | — |
| **I11** | `.i` 归属由协议地址（`api` 显式或 `entry` 派生）直连，不经 `path` | — | — | 地址索引直接命中（见 `desktop-archi-api`） |

- **I4 的扩面**：`api` 显式路径必须落在元素 `path` 覆盖范围内（派生地址由 I4 的 `entry ∈ path` 自然保证）；违反即装载期停摆 `OutsidePath`，**不另立 kind、不另立字段分派**（message 点名字段即可）。**`path` 非空是 `entry` / `api` 两支的落位前置**（见 `desktop-archi-drift` 的 `apiWithoutPath`）：`path` 空能算出唯一答案（元素无归属），归 warn 不归停摆。
- **I9 不能被 I4 / I7 / I8 覆盖**：两元素 `path` 不相交、`entry` 不同，却写同一个显式 `api`（或一方显式、一方由 `entry` 派生出同一地址）⇒ I4 / I7 / I8 全过，但协议地址撞车；只能由 I9 抓。
- **I10 旧称 `I9′`（反向纪律，散文）**：容器持 `path` 只在「该范围内没有任何应被单独建模的东西」时成立——非机械判据。
- **两条判据只归属一个机制**：I4 / I7 / I8 / I9 是装载期停摆且**不进** `EntryState` / `EntryProblem`；I2 与存在判据是检查期 warn。

#### Scenario: I1–I3 三级 warn 可辨

- **WHEN** 分别构造：① 一个 `path` 非空、未声明 `entry` 的元素；② 一个 `entry = "a"`（无扩展名）的元素；③ 一个 `module` 且 `path = []` 的元素
- **THEN** ① 产一条 `apiEntryMissing`（warn）；② 产一条 `apiEntryMissing`（经 `EntryProblem::Malformed`）；③ 产一条 `noPath`（warn），三者均不使模型停摆

#### Scenario: I4 / I7 / I8 / I9 停摆四例

- **WHEN** 分别构造越界 `entry`（I4）、越界显式 `api`（I4）、同根两元素（I7）、同入口两元素（I8）、协议地址撞车两元素（I9）
- **THEN** 五例各产一条结构化诊断（`outsidePath` / `outsidePath` / `duplicatePath` / `duplicatePath` / `duplicatePath`），模型整体停摆（`elements` / `relations` 清空）；MUST NOT 落成 `apiEntryMissing` 或任何 warn

#### Scenario: api 省略且无 entry 不产任何判据（D24）

- **WHEN** 一个 `path` 非空元素写 `entry = "none"` 且省略 `api`
- **THEN** 零 `outsidePath`、零 `duplicatePath`、零 `apiMissing`（无入口 ⇒ 无协议）；不因「派生不出协议地址」报任何装载期诊断

#### Scenario: 不变式与判据表逐条对表

- **WHEN** 遍历 I1–I11 与 `DiagnosticKind::ALL` / `ArchiDriftKind::ALL` 的取值面
- **THEN** 每条不变式都能指出唯一机制（或显式标注「散文 / 无判据」）；`DiagnosticKind` 中承载 I4 / I7 / I8 / I9 的恰为 `outsidePath` / `duplicatePath`（三字段 / 三对象）；`EntryProblem` 中承载 I2 / 存在判据的恰为 `Malformed` / `NotOnDisk`

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/parse/toml.rs` | `api` 三态解析 | `RawElement.api: Option<String>`（`#[serde(default)]`）；三态形态判据同 `entry`（`"none"` ∨ repo 相对源文件路径；空串 / 无扩展名 / `..` / 盘符 / 数组 / `declared` 一律 `invalidValue`）；`ELEMENT_FIELD_NAMES` 七项同序不变 |
| `crates/core/archi/src/model.rs` | AST | `Element.api: Option<String>`（`ApiStatus` 枚举删除）；`Element.entry` / `doc` / `path` 字段不变 |
| `crates/core/archi/src/graph.rs` | 装载期判据 | `entry_outside_path()` → `outside_path()`（一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `OutsidePath`）；`duplicatePath` 三对象（根 / 入口 / 协议地址，message 分指）；`DiagnosticKind::OutsidePath`（线词 `outsidePath`，`ALL` 仍 11 值） |
| `crates/core/archi/src/edit/**` | 写面 warnings | 六条 warnings 的条件换面（`apiUnexpected` 判 i 文件在盘；`duplicatePath` 增协议地址；第 3 条尾句换协议 / `format`）；路径派生走 `api::paths::contract_path` / `api_rel`；`upsert_warnings` 的 `&Model` 入参不变 |
| `crates/core/archi/src/dto.rs` | 投影面 | `ArchiElement.api: Option<String>`（三态）；`ArchiApiRef { contractPath, apiPath }`；`DiagnosticKind::OutsidePath`；`ArchiElementBrief.api` 换类型；`ArchiModuleDetail.api` 两字段 |
| `crates/core/archi/src/api/paths.rs` | 地址派生 | `api_rel` / `api_path` / `api_fqn`；`generated_rel` 升格协议默认地址；`normalize_root` / `checked_root` 不动 |
| `src-tauri/src/commands/archi/mod.rs` + `bindings/mod_test.rs` | 命令面 | 七命令不变名（`archi_api_generate` → `archi_api_format` 接位）；`archi_api_check` 出参 `{ meta, unformatted, orphaned }`；清单守卫随动（命令名 / DTO 清单，见 `desktop-ipc-type-bindings`） |
| `crates/core/archi/src/model_test.rs` + `parse/toml_test.rs` | 语料 | `api` 三态 / 旧二值被拒 / 值面四类拒收；`OutsidePath` 三字段 message 点名；`duplicatePath` 三对象；`ELEMENT_FIELD_NAMES` 七项断言不变 |
| 本能力 `## Purpose` | 口径随面 | Purpose 的 `api` 语义描述按三态改写（`declared` 二值不再存在） |
