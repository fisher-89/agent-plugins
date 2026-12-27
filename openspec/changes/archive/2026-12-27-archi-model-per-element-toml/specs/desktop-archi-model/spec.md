# desktop-archi-model（delta）

## RENAMED Requirements

- FROM: `### Requirement: 结构诊断十一类分工与不 panic 纪律`
- TO: `### Requirement: 结构诊断十四类分工与不 panic 纪律`

## MODIFIED Requirements

### Requirement: 架构模型文件格式与字段封闭

架构模型 SHALL 落位 `<archi_dir>/models/<FQN 段链去叶段>/<叶段>.toml`（**每元素一份**、与 `<叶段>.md` 同目录伴生；元素文件路径经 `api::paths::element_path` 派生、模型目录经 `foundation::layout::archi_models_dir` 派生，MUST NOT 行内字面量），格式 SHALL 为 TOML「一元素一表头」：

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

（以上示例为语法示例：实际每个 `.toml` 文件恰携带一个 `[element."<FQN>"]` 表 + 若干以其为 `from` 的 `[[relation]]` 条目。）

- **键形裁决**：`element` 表的键 SHALL 为**带引号的完整 FQN 单键**（`[element."Backend.Core.Auth"]`），MUST NOT 用未引号点分形式；层级 SHALL 由 **FQN 最长前缀**推导，MUST NOT 由 TOML 表嵌套推导。
- **字段面封闭**：元素字段 SHALL 为标量 / 数组 / **表**三形态；`metadata` 内联表与子表语义等价。元素身份只由表头键决定。子表形态若成为该 FQN 的**唯一**声明（元素表只有 `metadata`、缺必填的 `kind`）即 `missingField`，整份源全或无。
- **关系条目字段面（五键）**：`from` / `to` 必填，`desc` / `apis` / `types` 可选；`apis` 与 `types` SHALL 均为字符串数组（缺省空 = 不声明该种粒度）；`deny_unknown_fields` 语义不变。
- **`apis` 的值面四条**：只许名字（无空白 / 无 `::` / 不表达签名或类型形状）/ 逐项非空 / 同名不重复 / 显式空数组拒收；违反一律 `invalidValue` + 位置，模型停摆。
- **`types` 的值面 = `apis` 四条 + 跨清单同名（第六拒）**：同一 relation 内 `types ∩ apis ≠ ∅` ⇒ `invalidValue`。
- **`apis` / `types` 的取值域 = `to` 元素协议公共面**：名字 MUST 出现在目标元素协议声明集（`trait Ops` 方法 / `pub` 类型 / 协议 reexport；旧「`<叶段>.schema.json` 的 `properties` 键」换面），由 `apiRelationMismatch`（P1 恒 `error`）机械判；目标无协议地址（`api = none` / `path` 空 / 派生不出）时判不了、不报；留白面照报。比对 SHALL **逐字符**（MUST NOT 大小写折叠或驼峰归一）。**两张清单是消费侧依赖种类**：`apis` = 值依赖、`types` = 类型依赖；**公共导出名可进任一清单**；未导出的内部定义与协议里完全缺席的名字一律报 `apiRelationMismatch`；名字不可枚举的 import（`use …::*`、`import * as`、`export *`）不逐名对账，漂移面产 `globImport`。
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

#### Scenario: entry 三态可解析且值面四类拒收

- **WHEN** 解析六份模型：① 省略 `entry`；② 写 `entry = "none"`；③ 对目录型壳 `Backend.Shell` 写 `entry = "./packages/desktop/src-tauri/src/lib.rs"`；④ 一个新模块预声明 `entry` 而其文件尚未落盘；⑤ 写 `entry = "a"`（无扩展名）；⑥ 分别写 `entry = ["./a.rs"]` / `entry = "../x.rs"` / `entry = ""`
- **THEN** ①②③④ 解析成功：① 投影 `null`（未声明态）、② 逐字读出 `"none"`、③ 逐字读出该路径、④ 逐字保留；⑤ 与 ⑥ 各报 `invalidValue`（文案并列三态与四扩展名，MUST NOT 静默取首条、MUST NOT 把 `"none"` 当路径）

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

### Requirement: 多文件聚合与声明定位

解析层 SHALL 聚合 `<archi_dir>/models/` 下的**递归** `*.toml`（`**/*.toml`，与 `<叶段>.md` 同目录伴生），按 **repo 相对路径字典序**（`/` 归一）读取并合并为一个 `Model`。每个元素与每条关系 SHALL 携带声明位置：

- `modelFile` = 声明所在文件的 **repo 相对路径**（`/` 分隔）；
- `modelLine` = 元素表头键所在行（1 起始）或关系条目 `from` 键所在行。

位置 SHALL 取自 `toml` + serde 反序列化同时产出的 span（`span` → 行列换算），MUST NOT 以再扫文本、模糊匹配或二次 grep 反推。关系级 span SHALL 保留可选位（`Option<SourceSpan>`），当前只消费行号、不消费列区间。

- **收面判据 SHALL 恰为「递归 + `.toml` 后缀」**（`<archi_models_dir>` 下递归收集、按后缀筛，MUST NOT 按目录名或文件名前缀（`NN-`）白名单筛）：模型声明面与契约资产面**同目录伴生**——`models/<FQN 段链去叶段>/<叶段>.toml` 与 `<叶段>.md` 并排；同目录的 `.md` 与残存 `.schema.json` 按后缀不进收面。`<archi_dir>/graph/` 整族退役：`graph/model/` 下的 `.toml` MUST NOT 再被读取，**不双扫、无兼容分支**。
- **每文件恰 1 元素**：单文件元素表 > 1 SHALL 由 parser 层自实现检出，诊断 `kind = multipleElementsInFile`（取第 2 个元素表头位置，`message` 列出该文件全部 FQN）——「文件即身份」的机械判据，模型停摆。
- **出边归属 = `from` 元素所在文件**：某条关系的 `file` ≠ `from` 元素声明文件的，由装载期诊断 `relationNotOwned`（见「结构诊断十四类分工」）拦下；写面恒写 `element_path(from)`（见「模型写回原语族」），该诊断只可能由手改触发。

**跨文件重复 FQN**：同一 FQN 在一个文件内重复声明由 TOML map 语义天然拒绝；**跨文件**重复 SHALL 由聚合层自实现检出，诊断 `kind = duplicateElement`，`file` / `line` SHALL 指向**后出现**的那条声明（字典序靠后的文件内位置）。聚合层 MUST NOT 静默取其一。

`<archi_dir>/models/` 目录缺席或其中零 `*.toml` SHALL 解析为**空模型**（零元素零关系零诊断），MUST NOT 报错——空模型是冷启动的合法起点。目录存在而其中零 `*.toml` SHALL 按同一口径解析为空模型：零诊断、零元素，MUST NOT 因「目录非空」判为异常。

#### Scenario: 多文件递归聚合且字典序定序

- **WHEN** `<archi_dir>/models/` 内含 `Backend/Core/Zeta.toml` 与 `Backend/Core/Alpha.toml`（各声明不同元素，`Zeta` 引用 `Alpha` 的元素）
- **THEN** 聚合结果含两文件的全部元素与关系，repo 相对路径字典序决定聚合次序（`Alpha` 先于 `Zeta`），跨文件 `unknownReference` 不误报；每条元素 / 关系的 `modelFile` 指向各自文件

#### Scenario: 声明行号可点击

- **WHEN** 查询任一元素的 `modelFile` + `modelLine`
- **THEN** 该文件该行为 `[element."<fqn>"]` 表头；查询任一关系的 `modelLine` 为该 `[[relation]]` 条目 `from` 键所在行

#### Scenario: 跨文件重复 FQN 被拒

- **WHEN** `Backend/Core/Auth.toml` 与 `Backend/Core/Auth2.toml` 都声明 `[element."Backend.Core.Auth"]`
- **THEN** 聚合返回 `duplicateElement` 诊断，`file` 为字典序靠后的那个文件、`line` 为其中的声明行；模型判定为停摆态，MUST NOT 静默保留任一份

#### Scenario: 同文件重复 key 由 parser 拒绝

- **WHEN** 单文件内重复声明 `[element."Backend.Core.Auth"]`
- **THEN** TOML 层直接拒绝（`duplicate key` + 位置 + 指向冲突 key 的 `^^^`），诊断映射为 `duplicateElement`，无需聚合层介入

#### Scenario: 单文件两元素被拒

- **WHEN** 单文件内声明两个不同 FQN 的 `[element."…"]` 表
- **THEN** 返回 `multipleElementsInFile` 诊断，位置指向**第 2 个**元素表头，`message` 列出该文件全部 FQN；模型判定为停摆态

#### Scenario: 空模型合法

- **WHEN** `<archi_dir>/models/` 不存在或其中零 `*.toml`
- **THEN** 返回空模型（零元素 / 零关系 / 零诊断），画布呈现空态而非停摆态，冷启动可继续

#### Scenario: 同目录 md 与残留 schema 不进收面

- **WHEN** `models/Backend/Core/Archi.toml` 与同目录 `Archi.md`、`Archi.schema.json` 并排，跑一次解析
- **THEN** 收面只含 `.toml` 一份；`.md` / `.schema.json` 不进模型收面、不改变元素 / 关系计数与 `diagnostics`；`modelFile` 为该 `.toml`

#### Scenario: graph 目录不再入收面

- **WHEN** `<archi_dir>/graph/model/` 仍有历史 `NN-<域>.toml`，而 `<archi_dir>/models/` 为空或不存在
- **THEN** 解析为空模型（零元素 / 零关系 / 零诊断）——`graph/model/` 的 `.toml` MUST NOT 进收面，MUST NOT 双扫

### Requirement: 结构诊断十四类分工与不 panic 纪律

模型诊断 SHALL 为结构化值（`kind` + `message` + `file` + `line` + 可选 `column`），按来源分三组：

```
parser / serde 免费（文案与 caret 不由本项目撰写）
├── syntaxError       漏引号 / 漏闭合 ] / 非法 TOML
├── missingField      缺 kind
├── invalidValue      kind / entry / api 非法值（列出全部合法值）
├── unknownField      gatte 之类拼错的键
└── duplicateElement  同文件内重复 key（+ 跨文件重复由聚合层补上）

parse 自实现（文件即身份 · 反序列化期）
└── multipleElementsInFile  单文件元素表 > 1（取第 2 个表头位置，message 列全部 FQN）

archi 自实现（图规则 · 固定输出序八类）
├── misfiledElement     element.file ≠ 派生路径（<archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml）
├── relationNotOwned    relation.file ≠ from 元素声明文件（from 缺席归 unknownReference，跳过）
├── orphanHierarchy     子元素声明了而祖先未声明（层级取自 FQN 前缀的必然后果）
├── cycle               成环（SCC 输出环路径）
├── dependsOnAncestor   元素依赖自己的祖先
├── unknownReference    关系引用不存在的元素
├── outsidePath         path / entry / api 声明的地址不在该元素 path 覆盖范围内（I4）
└── duplicatePath       同一归一路径 / 同一入口 / 同一协议地址被两个元素声明（I7 + I8 + I9）
```

- **分组口径**：`parser 免费五 + parse 自实现一（multipleElementsInFile）+ graph 自实现八（原六 + misfiledElement + relationNotOwned）` = **十四值**；`DiagnosticKind::ALL` 长度 14、与线词 `as_str` 逐值对拍。
- **三条新诊断全 halt 级**：`multipleElementsInFile` / `misfiledElement` / `relationNotOwned` 与其他结构诊断同档——有诊断即停摆（`graph_view` 的 `elements` / `relations` 清空），`MUST NOT` 为它们降档为 warn。
- **`graph.rs::diagnostics()` 固定输出序八类**：`misfiledElement` → `relationNotOwned` → `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` → `outsidePath` → `duplicatePath`。前两条是 O(n) 单趟的「声明位置」不变量（不依赖图构建），先报——图判据（成环 / 祖先）不在身份不可信的模型上判；`multipleElementsInFile` 仍归 `parse/toml.rs`，不在这八类里。
- **`misfiledElement` 的派生**：`graph.rs` 经 `foundation::layout::archi_models_rel_dir` 派生期望路径比对 `element.file`（单段 FQN 目录段为空 ⇒ 期望 `models/<FQN>.toml`）；`message` 点名实际声明文件与期望路径。
- **`relationNotOwned` 的判据**：`relation.file != model.element(relation.from).file`（`from` 须在案；缺席归 `unknownReference`，不另报）——它是「删文件 = 删该元素及其出边」这一删除语义成立的前提：若别处文件的边能住在 `A.toml`，删 `A.toml` 就静默删掉了别人的出边。
- **三字段同一判据**：`outsidePath` 判「`path` 自身越界（落在观察根外 / 非 repo 相对）/ `entry` 越界 / `api` 越界」三字段；**`message` 必点名字段**（形如「元素 `{fqn}` 的 `{字段}` `{值}` 不在其 path 覆盖范围内…」；字段 ∈ {`path`, `entry`, `api`}）。三字段共用模板，**MUST NOT** 靠 `kind` 区分字段（同词分指，沿 `duplicatePath` 先例）。
- **`duplicatePath` 承载三类对象、message MUST 分指**：重复的 `path`（归一后同根）/ 重复的 `entry`（同值入口）/ 重复的 `api` 协议地址（同值，含显式 `api` 与 `entry` 派生撞车）共用同一 `kind`；`message` 以「重复的根」/「重复的入口」/「重复的协议地址」分指对象，MUST NOT 只写通用「重复」。归一复用 `api::paths::normalize_root` / `checked_root` 同一实现。
- **免费组 MUST NOT 自研**：五类诊断的文案、`line` / `column`、源码片段与 caret 指示 SHALL 原样沿用 parser 输出。`invalidValue` 的射程在 `api` 值面再扩用一次，**零新变体**。
- **自实现组 MUST 带可定位信息**：九类（parse 一 + graph 八）SHALL 各给出 `file` + `line`（`cycle` 另列环上 FQN 路径；`unknownReference` 另指明引用方与缺失 FQN；`outsidePath` 另点名越界目标与字段；`duplicatePath` 另点名双方 FQN 与重复值；`multipleElementsInFile` 另列全部 FQN；`misfiledElement` 另点名期望路径；`relationNotOwned` 另点名 `from` 元素文件）。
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

#### Scenario: 文件身份错位被检出（misfiledElement）

- **WHEN** `models/Backend/Core/Archi.toml` 里写 `[element."Backend.Core.X"]`；另一处 `models/Backend.toml` 里写 `[element."Backend.Core.Y"]`
- **THEN** 各返回 `misfiledElement`（`message` 点名实际文件与期望路径；单段 FQN 的期望为 `models/<FQN>.toml`）；模型停摆

#### Scenario: 出边不在 from 元素文件被检出（relationNotOwned）

- **WHEN** `B.toml` 里声明 `[[relation]] from = "A"` 而 `A` 元素在 `A.toml`；另一处 `[[relation]] from = "Ghost"` 指向不存在的元素
- **THEN** 前者返回 `relationNotOwned`（点名 `from` 元素文件）；后者归 `unknownReference`，不另报 `relationNotOwned`

#### Scenario: 图诊断输出序固定八类

- **WHEN** 同一坏模型同时触发 `misfiledElement`、`relationNotOwned`、`orphanHierarchy`、`unknownReference` 与 `outsidePath`
- **THEN** 诊断按固定序输出（`misfiledElement` → `relationNotOwned` → `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` → `outsidePath` → `duplicatePath` 的相对顺序）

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

### Requirement: 消费面词汇集一致性对拍

三个消费面（进程内诊断集、`archi_detail` 工具响应、IPC DTO）SHALL 对同一份模型语料覆盖**相同的词汇集**。需全覆盖的封闭词汇：

```
element kind   package / module / composite
api 状态       declared / none
结构诊断       syntaxError / missingField / invalidValue / unknownField /
               duplicateElement / multipleElementsInFile / cycle / dependsOnAncestor /
               unknownReference / orphanHierarchy / outsidePath / duplicatePath /
               misfiledElement / relationNotOwned
边标记         none / unfulfilled / crossKind / exempt
节点标记       none / unfulfilled
```

（结构诊断一行为**现行十四线词**：`outsidePath` 为改名后线词、`entryOutsidePath` 零命中；三条新增词为 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned`。）

对拍 SHALL 以一份**含全部词汇**的模型语料驱动三面投影，断言三面的词汇集相等；新增或删除任一词汇而语料 / 投影未同步时对拍 MUST 变红（防「新增一个诊断类型、UI 静默不显示」）。对拍 SHALL 为机械测试（形态沿用 `src/views/changes/flow/run-state.test.ts` 的全词汇出图先例）。

- **词汇组数与历史删除**：「文档诊断 `docNotFound`」一行已随 `docs` 三源退役删除——词汇组数由七组减为六组。谓词不同源：契约判据面另有 `ArchiApiFindingKind`（**十一值**）与 `ArchiApiFinding.category`（开放值集），其词汇对拍归 `desktop-archi-api-check`，MUST NOT 与模型面五组混装进本对拍。
- **`ALL` 全量常量为唯一派生源**：`element kind` / **`api` 状态** / 结构诊断三类封闭词汇 SHALL 各自提供全量常量（`ElementKind::ALL`（**三值**）/ **`ApiStatus::ALL`** / `DiagnosticKind::ALL`（**十四值**）），且 SHALL 与各自的线格式词函数（`as_str`）逐值对拍。上述常量是**对拍源**：架构会话知识文本（见 `desktop-archi-agent`「架构会话的系统知识注入」）的呈现源是 `archi-knowledge.md`——`kind` 由 `留给判断` 的 bullet 承载（**三值**），`api` 两态语义由散文句承载（`declared` / `none`）；结构诊断全量词表不进知识文本。产品源码 MUST NOT 另手抄词表。
- **知识文本的收窄射程**：架构会话知识文本只对 `kind` 与 `api` 承担语义呈现（`kind` 三值 / `api` 两态）；它**不是**结构诊断词的词汇消费面；新增 `kind` 值而 md 未同步、或 md 多出 `ALL` 之外的值 / 改序时，`kind` 的 md ↔ `ALL` 对拍 MUST 变红；`api` 两态句随知识语料同批维护，三面词汇对拍（`ApiStatus::ALL` ↔ DTO）不读 md。
- **`doc` / `entry` 不进词汇对拍**：两者的值域是任意 repo 相对路径（开放集），不是封闭词汇；知识文本只给纪律句，不给词表。`entry` 的三态是**语义**（未声明 / `"none"` / 有值），不是三个封闭词——MUST NOT 把它做成第四个 `ALL` 常量。

可选字段的**线形态**（缺字段 vs `null`）不在本对拍射程内；本对拍只锚定词汇集。

#### Scenario: 语料含全词汇

- **WHEN** 检查对拍语料
- **THEN** 上述每一词汇至少各一条在场（`kind` 三类元素、`api` 状态两值、**十四类**结构诊断各一坏点、边标记四值、节点标记两值）；语料 MUST NOT 再含「文档诊断」条目；`domain` 零命中

#### Scenario: 三面（诊断 / 工具 / IPC）词汇集相等

- **WHEN** 同一语料分别经进程内诊断集、`archi_detail` 响应与 IPC DTO 投影
- **THEN** 三面枚举出的词汇集完全相等；任一面的缺失项使测试失败并点名缺失词汇

#### Scenario: 新增词汇未同步即红

- **WHEN** 代码新增一个诊断类型或标记值而语料 / 对拍未同步
- **THEN** 对拍失败（词汇集不等），MUST NOT 静默通过

#### Scenario: 知识文本只承载 kind 与 api 语义

- **WHEN** 取架构会话知识文本（`source = "archi"` 的 `preamble` 内容）并检查其中的封闭词汇
- **THEN** 含 `kind` **三值**语义（bullet 逐值）与 `api` 两态语义（`declared` / `none`）；结构诊断全量词表**不得出现**（十四个结构诊断线词 `syntaxError` / `missingField` / `invalidValue` / `unknownField` / `duplicateElement` / `multipleElementsInFile` / `cycle` / `dependsOnAncestor` / `unknownReference` / `orphanHierarchy` / `outsidePath` / `duplicatePath` / `misfiledElement` / `relationNotOwned` 零命中）；`domain` / `INDEX.toml` 零命中

#### Scenario: ALL 与线格式词逐值对拍

- **WHEN** 遍历 `ElementKind::ALL` / `ApiStatus::ALL` / `DiagnosticKind::ALL`
- **THEN** 每一项的 `as_str` 产出唯一且与语料词一致；`ElementKind::ALL` 恰 3、`DiagnosticKind::ALL` 恰 14；新增变体未补入对应 `ALL`（长度断言）时测试红

#### Scenario: api 状态词汇三面在场

- **WHEN** 检查对拍语料与三面投影（进程内诊断集 / `archi_detail` 响应 / IPC DTO）
- **THEN** 三面均含 `declared` 与 `none` 两词；知识文本含 `api` 两态语义句（`declared` / `none`）；删掉 `ApiStatus::ALL` 的一项时三面对拍变红

#### Scenario: 五组词汇与契约判据词汇互不混装

- **WHEN** 审查模型面五组词汇与契约判据面词汇（`ArchiApiFindingKind` 十一值 / `category` 七值）的对拍落点
- **THEN** 前者在 `desktop-archi-model` 的三面词汇对拍内（`vocabulary_test.rs`），后者在 `desktop-archi-api-check` 的词汇对拍内；两处 MUST NOT 互相引用对方的 `ALL`，`WarningKind` 在两处都不出现

### Requirement: 模型写回原语族（元素 / 关系 upsert 与 delete）

`archi` SHALL 提供**模型写回原语族**：纯函数层 `apply_*`（源文本进、改写后的完整源文本出），计划层 `plan_*`（读盘定位 + 纯函数 + 待落盘产物 + 反馈面）。`gate` 改档命令已随字段退役，写回统一经 `ElementSpec` 字段三态：

- **七函数两面**：`apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete` 为纯函数（零文件系统触碰）；`plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete` 为计划函数（`parse_dir` 结构诊断前置 → 存在性前置 → 读源 → `apply_*`（删除除外）→ 填 `hash` → 装反馈面），**零写盘**。写盘单点仍是 `write_atomic`（同目录临时文件 + rename）与**真删文件**（`fs::remove_file`）两形态：壳层命令面与 agent 写工具 SHALL 共用同一实现，MUST NOT 各自复制一份。**删除侧无纯函数**：真删文件后删除不再改写文本 ⇒ `apply_element_delete` / `DeleteSet` 整族退役、MUST NOT 保留第二形态；`plan_element_delete` 变薄 = 存在性 → 阻塞（子元素 / 入边）→ `read_source` → `check_expect` → 装 `WriteOutcome { removed: true, write: None, … }`（无渲染、无自证链）。三个 `apply_*` 的产出 SHALL 为**交付文本**（`Reorder` 随规范化报告退役）。
- **产出形状**：`plan_*` SHALL 返回 `WriteOutcome`——`file: PathBuf`（目标文件，写与删共用）+ `removed: bool`（本次是否真删文件）+ `write: Option<ModelWrite>`（`ModelWrite { file, content, hash }` 三元组逐字不变；写回时 `Some`，删除时 `None`——没有待写文本 / 没有写后哈希）+ `warnings: Vec<EditWarning>` + `changed: Vec<String>` + `created: bool` + `relations: RelationTally { created, updated, deleted, unchanged }` + `counts: { elements, relations }`（本文件重解析）+ `model: { elements, relations }`（全模型）。`changed` SHALL 为**参数面字段名的子集**（实际变化者；空 = 字段零变化——**幂等的可断言形态 = `changed` 为空 ⇔ 产出与源逐字节相等**）；`relations` 四计数之和 SHALL 恒等于本次 `relations` 入参长度（未给则四项皆 0）；`counts` SHALL 等于写后该文件的重解析计数；`model` SHALL 等于前值 ± 本次增量（元素 ±1、关系 ±added/−deleted；删除时关系 −该文件 `[[relation]]` 条数），可对拍写后 `drift` 报告的 `model.elements` / `model.relations`。**`reordered` 已退役**：`Reorder` 结构、`moved` / `blocks` 及「至多 8 项」cap 条款一并删除，写面回执 MUST NOT 再出现搬迁报告字段。
- **渲染纪律（基线三条逐字保留）**：渲染 SHALL 经 `toml_edit`（解析 → 改 AST → 渲染），MUST NOT 字符串正则替换；改写后**每个元素块 / 关系条目块内部的字节**（键序 / decor / 注释 / 空行）SHALL 原样保留，**块在文件内的相对位置**则由「写入序不变量」决定（那是渲染前对 AST 的位置重编号与成员重排的结果，不是重写块内容）；**既有键序 MUST NOT 重排**——新键追加到元素表尾，新建元素的表按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序整体写出（MUST NOT 为「重排既有元素的键」引入第二份字段序常量）。
- **写入序不变量（本变更改写为 section 序）**：每次写回的交付文本 SHALL 满足**section 序**——**元素区恒在关系区之前**（`[element."<FQN>"]` 一行 + 其后的若干 `[[relation]]`；手改把 `[[relation]]` 写在元素表之前会被归位）。原三条不变量（E1 父先于子 / E2 子树连续 / R1 同一 `from` 组连续）在「1 元素 + 1 个 `from` 组」的文件上恒成立，**规范化 MUST NOT 再产搬迁报告**（`Reorder` / 最小移动 LCS / 块归组退役）；多元素残留文件（手改）仍按既有元素面 DFS + 同层首次出现序归一，但**零暴露面**：序违例 MUST NOT 变成诊断或 warning（`DiagnosticKind` 十四值 / `ArchiDriftKind` 九值 / `ArchiApiFindingKind` 值集与 `EditErrorKind` 的 20 值面逐字不变，规范化**无 `Err` 臂**），MUST NOT 进入 `finish` 的运行时自证链，MUST NOT 提供任何手动触发入口（无 `archi_sort` 一类工具）。
- **三态语义**：可清空位（`entry` / `doc` / `summary` / `path` / `metadata` / 关系 `desc` / 关系 `apis` / 关系 `types`）SHALL 以 `Option<Option<T>>`（或「`Some` 空集合」的同构形态）表达三种意图——`None` = 不动、`Some(None)` = 删键（`path` / `metadata` / `apis` / `types` 以 `Some(空集合)` 表达同一意图）、`Some(Some(v))` = 设值。封闭枚举位（`kind` / `api`）无清空臂：`Some(ApiStatus::Declared)` 是**显式化缺省**，不是清空。MUST NOT 用 `Option<T>` 混过三态，使「不动」与「清空」不可辨。
- **内联出边**：`ElementSpec.relations: Vec<RelationSpec>`（`{ to, desc, apis, types, action }`）SHALL 在一次元素写回里批量处理出边，四条约束逐条成立——① **同一 `to` 在一批里只出现一次**（重复即 `Err`，错误定位用 **1 基下标**且与 `action` / `to` 同时出现）；② `action = delete` 项 MUST NOT 带 `desc` / `apis` / `types`（带了即 `Err`）；③ **内联边只作用于目标文件**——即 `from` 元素的派生文件（`element_path(from)`）；`RelationOwnedElsewhere` 变体退役（内联边只可能落在 `from` 自己的文件，错位由装载期 `relationNotOwned` 诊断挡下，写面不再有该 `Err` 臂）；④ **未列出的既有边保持不动**。内联 `delete` 与独立 `apply_relation_delete` SHALL 共用同一判据与同一文案族（MUST NOT 为内联路径另写「不存在就静默跳过」的宽松版）。
- **自证对象 = 交付文本**：产出顺序 SHALL 固定为「改 AST → 规范化 → 渲染 → 重解析自证零诊断 → 回读逐字段一致」；重解析出任何诊断、或回读值与规格不一致即 `Err` 且零文本产出——MUST NOT 把坏文本交给调用方落盘，MUST NOT 先验后改（被验的文本必须逐字等于交付的 `content`）。规范化的成败**不进**该链：它没有 `Err` 臂，MUST NOT 在自证里断言序。
- **表头（本变更改写）**：新建文件首行 SHALL 为 `# <FQN>` 一行（无括号、无计数）；`backfill_header_counts` / `header_block_end` / `digit_end` 退役——写回 MUST NOT 回填或删除首部注释块内的任何 `（N 元素 / M 关系）` 文本（存量括号为惰性注释，不改不删）。`WriteOutcome.counts` 仍为写后该文件的重解析计数（不再与任何表头数字同源）。
- **乐观锁 `expect`**：`plan_*` SHALL 接受可选的 `expect`（目标文件**当前**内容哈希，`sha256:…` 形态）并在读源之后、渲染之前校验：不匹配即 `Err` 且零文本产出（目标文件缺席而给了 `expect` 同判不匹配；`None` = 不校验）。`ModelWrite.hash` SHALL 为**写后**内容哈希，与 `drift::file_hash` 同口径，使调用方能把它直接作为下一次 `expect`。三条写面（画布改档 + 两个 agent 写工具）共用同一校验点；删除臂同样在读源之后校验 `expect`。规范化落在 `expect` 校验之后、`hash` 计算之前，MUST NOT 改动这条链的顺序。
- **落点（本变更改写：自动寻址）**：落点 SHALL 由 FQN 派生——`api::paths::element_path(root, fqn)`（`<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`，与 `contract_path` 同款单点）。**既有元素** SHALL 落其 `element.file`（声明处是真相）；**新建元素** SHALL 落 `element_path(fqn)`（父目录由写盘消费面 `create_dir_all` 建出——冷启动无需开关）。`ElementSpec.file` / `create` 参数、`is_single_model_file_name` 判据与其四分支 `check_target` 一并退役，MUST NOT 保留「按 `file` 改落点」的第二形态；新建时 `kind` 必填；父元素缺席（`ParentMissing`——祖先须显式声明是既有前置）、目标 FQN 已在案 ⇒ 一律 `Err`。**新建元素的 FQN 形态**卫生前置：MUST NOT 含空白 / `"` / `[` / `]` / `#` / 换行，且 SHALL 过 `api::paths::is_fqn`（拦 `/`、`\`、空段——FQN 直接当路径拼，含这些字符会逃出 models 目录）。删除与关系两侧另有「元素必须存在」前置：缺席即 `Err` 并附现有 FQN 清单或模型元素总数。
- **删除（本变更改写）**：`plan_element_delete(root, fqn, expect)`——**`cascade` 参数退役**（`CascadeCrossFile` 变体删，MUST NOT 保留级联语义）。阻塞判据 = 「该元素仍有已声明子元素」（`DeleteHasChildren`）或「仍被**入边**引用」（`DeleteHasRelations`，判据句改「被入边引用」——出边住 `from` 自己的文件、随文件同生共死，不再构成阻塞）。放行 ⇒ `WriteOutcome { removed: true, write: None, file: element_path(fqn), … }`；`commit` 对 `removed` 走 `evaluate_target` 照旧 → `fs::remove_file`（**不删空目录**——空目录清理归用户）。**过渡兼容**：写后重解析 `elements.len() == 0` 才走 remove 分支；被删元素与别的元素同文件（手改多元素残留）时回落为「重写文件删块」。
- **关系落点**：新关系 SHALL 落 `element_path(from)`（= `from` 元素声明所在文件）；`from` / `to` 端点元素缺席即 `Err` 并点名缺失端；既有 `(from, to)` 走更新（改 `desc` / `apis` / `types`）而非重复追加；模型面同一 `(from, to)` 多处声明即 fail-closed（既有裁定逐字保留）。新建关系条目 SHALL 按 `from` / `to` / `desc` / `apis` / `types` 的键序渲染（缺省字段不写行；空集合 = 删键，MUST NOT 写成 `= []`），落在该文件关系区尾。
- **值域与形态判据归既有单点**：`kind` / `api` 的非法值由封闭枚举 + IPC 反序列化拒绝（列全合法值的文案归 serde），写面 MUST NOT 重写一份值域表；`path` / `apis` / `types` / `entry` / `doc` 的形态仍由 parser 判（写面 MUST NOT 重写第二份形态判据，含跨清单同名），越界值经自证链以结构化诊断落地并令写回失败。
- **错误面**：所有失败 SHALL 为封闭枚举 `EditErrorKind`（附 `ALL`，本变更由 23 缩为 **20** 值：删「级联闭包跨文件」「内联边声明在他处」「落点非法」三条）+ 事实段组成的 `EditError`，`message()` 形态恒为「判据句：当前事实 + 下一步」；壳层与工具面经 `EditError::message()` 映射进既有 `Result<T, String>` 错误面。MUST NOT 出现裸 `String` 错误的第二路径；`ALL` 与 `criterion()` 的 `match` 分支集合 SHALL 逐值相等（新增变体未同批补 `ALL` 即测试红）。
- 该族 MUST NOT 触碰文件系统的**写**动作（读盘归 `plan_*`，写盘归消费面）；`archi` 内 MUST NOT 出现写盘调用。判定域既有边界不变：零 spawn、零 Tauri、零 store、零 `workflow` 依赖。

#### Scenario: 写回保留注释与其余内容

- **WHEN** 对含注释、空行与多个元素的源文本把 `Backend.Core.Billing` 的 `summary` 由旧值改为新值
- **THEN** 返回文本中该元素 `summary = "<新值>"`，其余元素、注释、空行与键序逐字保留（例外仅一处：块的相对位置按「section 序」归一）；再解析该文本得到新值且零诊断

#### Scenario: 元素缺席分两路

- **WHEN** 以不存在的 FQN 且不给 `kind` 调 `plan_element_upsert`；另以不存在的 FQN 调 `plan_element_delete`
- **THEN** 前者 `Err`（判据句点名新建缺 `kind`，事实段点名该 FQN 不在案——缺席在 upsert 里是**新建分支**，不是错误本身）；后者 `Err`（判据句点名元素不存在，事实段列出模型现有 FQN 清单或元素总数）；两者零文本产出

#### Scenario: 渲染不可解析或回读不一致即不产出

- **WHEN** 渲染路径产出的文本无法被解析器读回，或回读到的字段值与规格不一致
- **THEN** 返回 `Err` 且不产出任何待落盘文本（自证不可解析即失败、回读不一致即失败），调用方零写入

#### Scenario: 三态逐位可辨

- **WHEN** 对同一元素分三次调用 `plan_element_upsert`，依次传 `summary = None`、`summary = Some(None)`、`summary = Some(Some("一句话"))`
- **THEN** 第一次该键字节不变；第二次该键从源中消失；第三次写入新值；`path` / `metadata` 以 `Some(空集合)` 表达清空（回读为空数组 / 空表、键不在源）

#### Scenario: 新建元素自动寻址

- **WHEN** 对一个缺席 FQN（父元素已在案）调 `plan_element_upsert`；再对一个单段 FQN 调一次；再以含 `/` 或空段的 FQN 调一次
- **THEN** 前者落 `element_path(fqn)`（`models/<段链去叶段>/<叶段>.toml`）、新增一张 `[element."<FQN>"]` 表（表头 `# <FQN>` 一行）、字段按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序写出；第二个 `Err` `ParentMissing`（祖先须显式声明，MUST NOT 自动补声明祖先）；第三个 `Err` `FqnInvalid`（`is_fqn` 形态闸）。缺 `kind`、FQN 已在案、FQN 含空白 / 引号 / 方括号 / `#` / 换行——各返回 `Err` 并点名成因

#### Scenario: 内联出边四条约束

- **WHEN** 一次 `plan_element_upsert` 传入 `relations = [{to: A, apis: Some(["open"]), types: Some(["Handle"])}, {to: B, desc: Some(None)}, {to: C, action: delete}]`；另构造同批重复 `to`、`delete` 项带 `desc` / `apis` / `types` 两种违例
- **THEN** 前者建 A（两张清单各就位）、清 B 的 `desc`、删 C，未列出的既有边零改动，`relations` 四计数之和 = 3；两种违例分别 `Err`（重复项以 1 基下标 + `action` + `to` 定位；带字段项点名「desc / apis / types」互斥），全部零文本产出

#### Scenario: 删除真删文件且阻塞只看子元素与入边

- **WHEN** 分别对「有子元素」「有入边（别文件 `B.toml` 里有 `B → A`）」「无子且无入边、只有出边」三种元素调 `plan_element_delete`
- **THEN** 前两者 `Err`（`DeleteHasChildren` / `DeleteHasRelations`，后者判据句为「被入边引用」）；后者 `Ok`：`WriteOutcome.removed = true`、`write = None`、目标 toml 被删、出边随文件消失，其余文件逐字不变，空目录保留

#### Scenario: 反馈面四组可对拍

- **WHEN** 对同一元素以完全相同的参数连调两次 upsert（第二次之前文件已收敛到 section 序），并在第一次之后取 `counts` / `model` / `changed` / `relations`
- **THEN** 第一次 `created = true`、`changed` 覆盖给予的字段、`counts` 与该文件重解析计数相等、`model` 与写后 `drift` 报告的 `model.elements` / `model.relations` 相等；第二次 `created = false`、`changed = []`、`content` 与源逐字节相等；响应与回执内零 `reordered` 字段

#### Scenario: 乐观锁不匹配零文本产出

- **WHEN** 以过期的 `expect`（目标文件在取哈希之后已被改动）调用任一 `plan_*`，随后以 `file_hash` 取到的当前值重试
- **THEN** 前者 `Err`（判据句点名期望与实际的摘要），零文本产出；后者 `Ok`，且 `ModelWrite.hash` 与 `content` 落盘后 `file_hash(file)` 的返回值逐字相等

#### Scenario: 表头为 FQN 一行且不回填计数

- **WHEN** 新建一个元素文件；另对一份带存量 `（9 元素 / 10 关系）` 首部注释的旧文件做一次「把 `summary` 改成其当前值」的写回
- **THEN** 前者首行为 `# <FQN>`（无括号、无计数）；后者产出与源逐字节相等（存量括号注释原样保留、MUST NOT 被回填或删除）

#### Scenario: 删除 fail-closed

- **WHEN** 分别对「仍有已声明子元素」「仍被入边引用」「无子无入边」三种元素调 `plan_element_delete`
- **THEN** 前两者 `Err`：事实段点名阻塞的子元素 FQN / 入边关系对；后者 `Ok`：该元素 toml 被真删（`removed = true`）、`counts = { elements: 0, relations: 0 }`

#### Scenario: 关系 upsert 三态与落点

- **WHEN** 对既有 `(from, to)` 调 `plan_relation_upsert` 改 `desc`；对缺席 `(from, to)` 调一次新增（同时给 `apis` 与 `types`）；再以 `apis = Some(&[])` 清空该项、以 `types = Some(&[])` 清空另一项
- **THEN** 更新情形关系条数不变且 `desc` 为新值；新增情形落在 `element_path(from)`（回读 `modelFile` 命中该派生路径）、条目键序为 `from` / `to` / `desc` / `apis` / `types` 且位于文件关系区尾；清空情形对应键从源中消失（MUST NOT 写成 `apis = []` / `types = []`）；端点元素缺席 ⇒ `Err` 点名缺失端

#### Scenario: 结构错模型拒绝全部写回

- **WHEN** 模型含任一结构诊断（如 `cycle`）时依次调用四个 `plan_*`
- **THEN** 四次全 `Err`，判据句为「模型存在结构诊断，拒绝写回」、事实段列出诊断种类，零文本产出

#### Scenario: section 序归一且无搬迁报告

- **WHEN** 对一份把 `[[relation]]` 写在元素表之前的源做一次「`summary` 改成其当前值」的写回；另对合规文件做一次同样写回
- **THEN** 前者产出中元素区在关系区之前、块内部字节逐字保留、`changed = []`；后者产出与源**逐字节相等**；两者均无任何搬迁报告字段

#### Scenario: 序违例不产诊断也不失败

- **WHEN** 以一份 section 序违例的源调任一 `apply_*`；随后取该文件的结构诊断与写面 `warnings`
- **THEN** 调用返回 `Ok`（序违例不是 `Err`——规范化没有失败臂）；结构诊断零新增、`warnings` 不因归一新增条目；`finish` 的自证链里零序断言

#### Scenario: 模型目录缺席时新建落派生路径

- **WHEN** 在模型目录不存在的根上对一个单段 FQN（`kind` 必填）调 `plan_element_upsert`
- **THEN** `Ok`（`created = true`，落点 = `element_path(fqn)`；plan 层零文件系统写——目录与文件的建出归写盘消费面 `commit` 的 `create_dir_all`）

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

#### Scenario: 降噪不变式可断言

- **WHEN** 对同一元素分别只改 `summary`、只改 `metadata`，再改 `path`
- **THEN** 前三次 warnings 均为空；第四次含 `path` 诱发的条目；任意一次 upsert 的 warnings kind 集合都不超出 `changed` 诱发集合（`created` 情形除外）

#### Scenario: 判据面零变化

- **WHEN** 对同一模型分别取写工具响应的 warnings 与 `archi_drift` 报告
- **THEN** 报告的 `status` / `passed` / `apiFindings` / `warnings` 不因写面 warnings 变化；`ArchiApiFindingKind::ALL` 为**十二值**、`ArchiDriftKind::ALL` 为十值、`DiagnosticKind::ALL` 为**十四值**；源码中 `edit/` 目录零 `drift::check` 引用

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/parse/mod.rs` | 多文件聚合（收面改写） | `parse_dir(root) -> ParseOutcome`：收面改「`archi_models_dir(root)` 下**递归** `*.toml`（按 repo 相对路径字典序）」，跨文件 `duplicateElement`、位置回填、空目录 → 空模型逐字保留；`graph/model` 不再入收面（不双扫） |
| `crates/core/archi/src/parse/toml.rs` | TOML 实现（诊断补一） | `to_model()` 新增 `multipleElementsInFile`（第 2 个元素表头位置、message 列全部 FQN）；`RawElement` / `RawRelation` 字段面与 `deny_unknown_fields` 逐字不变 |
| `crates/core/archi/src/graph.rs` | 图单点（诊断八类） | `diagnostics()` 固定输出序八类（`misfiledElement` / `relationNotOwned` 前置 + 原六类）；`misfiledElement` 经 `foundation::layout::archi_models_rel_dir` 派生期望路径；`relationNotOwned` 判 `relation.file != element(from).file`（`from` 缺席跳过） |
| `crates/core/archi/src/dto.rs` | 线面词汇单点 | `ArchiDiagnosticKind` 11 → **14** 变体（`MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned` + `as_str` 分支 + `ALL: [Self; 14]`）；doc 措辞改「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」；`model_diff` 的模型目录源换 `archi_models_dir`；其余投影零改 |
| `crates/core/archi/src/dto.i.rs` | 协议手写真相（同批两处） | `ArchiDiagnosticKind` 新变体与 doc 措辞同批（契约与实现两处一致） |
| `crates/core/archi/src/edit/mod.rs` | 写回原语族（大改） | `check_target` 缩为自动寻址（新建落 `element_path(fqn)`、既有落 `element.file`）；`ElementSpec` 去 `file` / `create`；`plan_element_delete` 去 `cascade`、阻塞只看子元素 / 入边；删文件分支（`WriteOutcome { file, removed, write: Option<ModelWrite> }`）；`apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree` 删；`new_file_content` 表头 = `# <FQN>`；`backfill_header_counts` / `header_block_end` / `digit_end` 删；`FqnInvalid` 接 `api::paths::is_fqn` |
| `crates/core/archi/src/edit/layout.rs` | 写入序规范化（瘦身） | 只留 section 序（元素区前、关系区后）；删 `Reorder` / `REORDER_BLOCKS_CAP` / `minimal_moved` / `blocks_of` / `moved_root`；`normalize` 去返回值 |
| `crates/core/archi/src/edit/messages.rs` | 错误面 | `EditErrorKind` 23 → **20**（删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`；`ALL` 与 `criterion()` 同批）；`DeleteHasRelations` 判据句改「被入边引用」 |
| `crates/core/archi/src/api/paths.rs` | 路径派生单点（新增一函数） | 新增 `element_path(root, fqn) -> Option<PathBuf>`（`<archi_models_dir>/<段链>/<叶段>.toml`，与 `contract_path` 同款、共用 `dir_of` / `leaf_name`）；`contract_path` / `api_path` / `is_fqn` 等既有函数零改 |
| `crates/core/archi/src/drift/mod.rs` | 漂移判定（覆盖面换面） | `model_files` / `model_hash` 扫 `models/**/*.toml`；`collect_assets` 的 keep 判据加 `.toml`；`assets_hash` / `file_hash` / `file_hash_of` 累加口径逐字不变 |
| `crates/core/archi/src/lib.rs` | 包根出口 | 删 `apply_element_delete` / `DeleteSet` 两导出；`element_path` 经 `api` 面出口（或随 `api::paths` 既有出口形态）；其余出口零改 |
| `crates/core/archi/src/lib.i.rs` | 包根协议（契约条目随动） | 诊断 doc「封闭十四值」；`WriteOutcome` 形态（去 `reordered`、+`removed`、`write: Option<ModelWrite>`）；`ElementSpec` 去 `file` / `create`；`DeleteSet` 条目删；`EditErrorKind` 20 值 |
| `crates/core/foundation/src/layout/mod.rs` | 路径派生（退役一族人） | 删 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir` + `GRAPH_DIR_NAME` / `MODEL_DIR_NAME`；`archi_models_dir` / `archi_models_rel_dir` 返回值不变、语义扩容为「模型 + 契约同目录」 |
| `crates/core/foundation/src/lib.i.rs` | 布局协议（契约条目删） | 4 条 `archi_graph_*` 契约条目删 |
| `packages/desktop/src/types/generated/bindings.ts` + `bindings.zod.ts` | 生成物（重生成） | `ArchiDiagnosticKind` → 14 值（`bindings:export` 重导，MUST NOT 手改）；`bindings.zod.ts` 同一值域 |
| `crates/core/archi/tests/` | 语料与 golden | `corpus/**` 每元素一文 + 目录镜像 FQN；`vocabulary_test` 14 值 + 3 条新坏点；golden `DESKTOP_GOLDEN_REWRITE=1` 重生；`perf` 300 文件阈值重测 |

### Function: 写面 / 诊断单点

| 项 | 变化 | 描述 |
|---|---|---|
| `api::paths::element_path` | 新增 | `element_path(root, fqn)`：`is_fqn` 闸 → `dir_segments` → `dir_of(archi_models_dir)` → `leaf_name` + `.toml` |
| `graph::diagnostics()` | 改 | 八类固定序；新增两条声明位置判据（O(n) 单趟） |
| `parse_dir` | 改 | 递归收 `models/**/*.toml`、repo 相对路径字典序 |
| `layout::normalize` | 改 | 只保 section 序、去返回值与 `Reorder` |
| `plan_element_delete` | 改 | 去 `cascade`；真删文件；阻塞只看子元素 / 入边 |

### API: 线面与协议条目

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDiagnosticKind` | 11 → 14 | 新增 `MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned` |
| `WriteOutcome` | 改形 | `+ file` / `+ removed` / `write: Option<ModelWrite>` / 去 `reordered` |
| `ElementSpec` | 改形 | 去 `file` / `create` |
| `EditErrorKind` | 23 → 20 | 删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` |
| `DeleteSet` | 删 | 契约条目退役 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| IPC 七命令签名与语义 | 逐字不变（数据形状除 `ArchiDiagnosticKind` 值域外零改） |
| `api::diff` / `api::check` / `drift::check` 判定本体 | 逐字不变（仅哈希覆盖面随本表） |
