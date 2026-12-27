# desktop-archi-model Specification

## Purpose

定义架构模型的格式与解析契约：`<archi_dir>/graph/model/*.toml` 的「一元素一表头」格式与字段封闭（含 `doc` 单值入口文档指针，零判据读者）、多文件聚合与声明位置回填、结构诊断十一类分工（parser 免费组 / archi 自实现组）、`ModelGraph` 单点构建与三消费面裁剪型投影、消费面词汇集对拍（三面：进程内诊断 / 工具响应 / IPC DTO）、模型写回原语族、模型结构 diff 与七命令（含契约面命令）IPC 契约。

## Requirements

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

### Requirement: ModelGraph 单点构建与投影零改写

图 SHALL 在 `archi` 内**只构建一次**（`ModelGraph`，邻接 / 包含两类边由 petgraph 承载），三个消费面（进程内结构校验、`archi_detail` 工具响应、IPC DTO）MUST NOT 各自再建图、再算环、再推祖先。

消费面 MUST 只做**裁剪型投影**（邻域 / 字段子集 / 分页），MUST NOT 重算、MUST NOT 推导、MUST NOT 补默认值。投影 SHALL 由 `archi::dto` 单点提供，命令层与 agent 工具执行体 MUST NOT 自行拼装响应 JSON。

邻域 SHALL 由两个领域原语单点产出（`subtree_slice` / `subtree_rollup`，见「子树邻域原语单点（subtree_slice / subtree_rollup）」）：对外的 `dependsOn` / `dependedBy` SHALL 为 `subtree_rollup` 的汇总组（整棵子树口径，**不再**是直接出边 / 入边列表）；`children` 仍为 `ModelGraph` 的直接子元素（按 FQN 前缀一级）；`ModelGraph::neighborhood` 保留，但只作 `edit` 报错文案的「现有出边」来源，MUST NOT 承担对外邻域语义。画布的 1-hop 分区由 IPC `archi_module` 的 `slice` / `rollup` 与 `detail.children` 在前端视图层派生，MUST NOT 在投影层做二次图遍历求可达性。

#### Scenario: 三个消费面同源

- **WHEN** 同一份含环的模型分别经进程内校验、`archi_detail` 响应与 IPC DTO 输出
- **THEN** 三者对「该模型有环」的结论一致；工具响应与 DTO 的元素 / 关系条数、`modelFile` / `modelLine` 逐一相同

#### Scenario: 投影不补默认值

- **WHEN** 某元素无 `path`、无 `doc`、无 `summary`
- **THEN** 投影输出为空数组 / `null` 的显式字段（不省略字段、不填占位字符串），三面形状一致

#### Scenario: 邻域由领域原语单点产出

- **WHEN** 以 `Backend.Core.Auth` 为聚焦元素请求画布数据与 `archi_detail`
- **THEN** 画布数据取 `archi_module` 的 `slice` / `rollup` 与 `detail.children`；`archi_detail` 的 `dependsOn` / `dependedBy` 与 `archi_module.rollup` 同源（同目标、同拼接 description）；`ModelGraph::neighborhood` 不再喂任何对外邻域，只被 `edit` 报错文案消费

### Requirement: 子树邻域原语单点（subtree_slice / subtree_rollup）

`crates/core/archi` SHALL 提供两个**邻域领域原语**（整棵子树口径，单一实现；MUST NOT 存在第二套邻域分组 / 集合差 / 拼接实现）：

```text
T         = { focus } ∪ { e | e.fqn.startsWith(focus + ".") }     // 整棵子树（不是只直接子元素）
internal  = { r | from ∈ T ∧ to ∈ T }                             // 子树内部边，不参与汇总
outgoing  = group_by(to)   for r: from ∈ T ∧ to ∉ T              // 「我依赖谁」
incoming  = group_by(from) for r: to ∈ T ∧ from ∉ T              // 「谁依赖我」
RollupGroup = { target, description, apis: String[], types: String[], edges: { from, to }[] }
```

- **`subtree_slice(model, fqn)`** → `{ members, internal, incoming, outgoing }`：成员 = T ∪ 跨界端点；边 = 触及 T 的叶子边。消费面 SHALL 为 IPC `archi_module` 的 `slice` 与 `trace.rs::subtree`（**同一 slice**；节点 ≤ 120 / 边 ≤ 240 的上限与 `truncated` 留 trace 层，`counts` 的 `internal` / `incoming` / `outgoing` 口径逐字不变）。
- **`subtree_rollup(model, fqn)`** → `{ outgoing: RollupGroup[], incoming: RollupGroup[] }`：消费面 SHALL 为 IPC `archi_module` 的 `rollup`、`archi_detail` 的 `dependsOn` / `dependedBy`、`dto::topology_asset` 的 `out` / `in`、`archi_resolve.neighbors`。
- **组内并集**：`apis` / `types` = 组内贡献子边的并集 → 去重 → 字典序（底层算好，消费面 MUST NOT 再归并）；`edges` = 贡献叶子边 `{ from, to }`（模型里 `(from, to)` 唯一；组的 mark 最严重、exemptKinds 并集、`surfaceUsage` 反查都以它为准）。
- **`description` 拼接（所有组含单边统一）**：每条贡献子边一行 `[<实际from> -> <实际to>]\n <description>\n`；子边顺序按模型 `(from, to)` 序（同一输入逐字节同）；`desc` 为 `None`（模型 `Relation.description: Option<String>`）时**头行仍在**、只缺正文行（渲染侧折叠）。
- **度数口径对齐**：`dto::topology_asset` 的 `out` / `in` SHALL 为 `rollup.outgoing.len()` / `rollup.incoming.len()`（**组数**，取代直接边数）；`archi_resolve.neighbors` 的 `MAX_NEIGHBORS = 20` 切的是**组数**（每侧）。
- **`children` 不变**：直接子元素仍由 `ModelGraph` 按 FQN 前缀一级给出；`ModelGraph::neighborhood` 保留（`edit` 报错文案来源），MUST NOT 作为对外邻域语义。

#### Scenario: 整棵子树汇总（容器不再恒 0）

- **WHEN** 对 `Backend.Core`（`composite`，直接出入边均为 0）取 `subtree_rollup`
- **THEN** `incoming` 非空（整棵子树入向汇总组，本仓实测 7 组）、`outgoing` 为空数组；`dto::topology_asset` 的 `out` / `in` 读数为 0 / 7（不再是 0 / 0）

#### Scenario: 组内并集与贡献边

- **WHEN** 某汇总组由三条叶子边贡献（其中两条声明同一 `apis` 名、另一条声明一个 `types` 名）
- **THEN** 组的 `apis` / `types` 为去重后的字典序并集；`edges` 恰三条 `{ from, to }` 且按模型 `(from, to)` 序；同输入两次调用逐字节相等

#### Scenario: description 统一前缀与无 desc 规则

- **WHEN** 分取单边组、多边组、以及一条 `desc = None` 的子边所在组
- **THEN** 单边组与多边组的 `description` 都带 `[<实际from> -> <实际to>]\n` 前缀（单边不省略）；`desc = None` 的子边仍输出头行 `[<from> -> <to>]\n`、无正文行；多边组按模型 `(from, to)` 序逐行拼接

#### Scenario: 单一实现与单一消费面切片

- **WHEN** 审查 `core/archi` 与各消费面源码
- **THEN** 邻域分桶 / 组内并集 / 拼接只在两个原语内出现一次；`trace.rs::subtree` 与 IPC `slice` 共用 `subtree_slice`；`archi_detail` / IPC `rollup` / `topology_asset` / `resolve.neighbors` 共用 `subtree_rollup`；画布三分桶（inside / outgoing / incoming）不在 IPC 出线面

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

### Requirement: 模型结构 diff

`archi` SHALL 提供两模型的结构 diff 纯函数，输出：元素新增 / 删除计数与 FQN 清单、关系新增 / 删除计数。diff SHALL 以 FQN（元素）与 `(from, to)`（关系）为身份键，MUST NOT 以文件或行号为身份。

diff 的消费面为归档确认面的「架构变更」区块（数据源经命令面取数）；两侧模型的**取自哪个工作根**不由本函数决定（主仓基线 vs worktree 的取数归命令层）。

#### Scenario: 增删与改档计数

- **WHEN** 对基线与新模型（新增 `Backend.Core.Billing` / `Backend.Core.Billing.Invoice`、删除 `Backend.Core.Legacy`、关系 +3 −1）求 diff
- **THEN** 输出元素 +2 / −1（含 FQN 清单）、关系 +3 / −1

#### Scenario: 等价模型零差异

- **WHEN** 两侧模型元素 / 关系 / 档位完全相同（文件划分或行序不同）
- **THEN** diff 输出全零（元素 / 关系两组均空），MUST NOT 因文件或行序差异报告变更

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

#### Scenario: fileHash 与写工具一致

- **WHEN** 对同一元素分别取 `archi_module` 的 `detail.fileHash` 与 `drift::file_hash(该元素声明文件)`
- **THEN** 两者逐字相等（同函数同前缀）；把 `archi_drift` 报告的 `modelHash` 与之比较则不等（不同粒度，MUST NOT 互比）；命令层零新增哈希实现

#### Scenario: 七命令在册且恰一个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰七条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_format`），每条各有对应包装；`archi_api_generate` / `archiApiGenerate` 零命中；源码中含写盘调用的命令恰为 `archi_api_format` 一条

#### Scenario: archi_module 返回页三段嵌套

- **WHEN** 调用 `archi_module(root, element = "Backend.Core.Archi")` 并审查响应键集
- **THEN** 顶键恰为 `detail` / `slice` / `rollup`（嵌套，不平铺）：`detail` 含既有 `ArchiModuleDetail` 全部字段；`slice.elements` 为子树 T 成员与跨界端点、`slice.relations` 为触及 T 的叶子边；`rollup.outgoing` / `rollup.incoming` 为汇总组数组（组含 `target` / `description` / `apis` / `types` / `edges`）；响应内零 `counts`、零 `truncated`

#### Scenario: archi_module 与 archi_detail 同源

- **WHEN** 对同一元素分别取 `archi_module` 的 `rollup` 与 `archi_detail` 的 `dependsOn` / `dependedBy`
- **THEN** 两侧组数、组目标与 `description` 拼接串逐组相等（`rollup.outgoing[i].target === dependsOn[i].target`、`incoming[i].target === dependedBy[i].source`）；`slice.relations` 与 `archi_graph.relations` 的对应叶子边 `apis` / `types` 逐字一致；两命令各自只调一次模型 load 的投影入口（`module_detail_from` 共用）

#### Scenario: archi_relation 命令与详情类型退役

- **WHEN** 审查命令清单、`bindings.ts` / `bindings.zod.ts` 与 `core/archi` 出口面
- **THEN** `archi_relation` 命令与 `archi_relation_inner`、`commands/mod.rs` 的注册行、`relation::relation_detail`、`dto::ArchiRelationDetail` 均零命中；`relation::edge_facts` 仍在出口面并供 `archi_trace(edge)` 与漂移对账复用（`api/naming.rs` 与 `drift/mod.rs` 的两消费面措辞改 `edge_facts`）；agent 写工具 `archi_relation`（工具名）不受影响

#### Scenario: archi_module 的 apiPath 在盘才给串

- **WHEN** 某元素 `api` 省略且 `entry` 可用，但派生地址上的 `.i.rs` 不在盘；随后创建该文件再调一次
- **THEN** 第一次 `detail.api.apiPath == null`（元素 `api` 仍为 `null`）；第二次 `apiPath` 为该 repo 相对路径；两态都可辨，不靠 `status` 枚举

### Requirement: 元素字段面的机器可读清单

`crates/core/archi/src/parse/toml.rs` SHALL 在 `RawElement` 定义旁定义 `pub const ELEMENT_FIELD_NAMES: [&str; 7]`（顺序 = 字段声明序：`kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`），并经 `parse/mod.rs` 再导出为 `archi::parse::ELEMENT_FIELD_NAMES`（沿 `TomlParser` 的既有重导出形态）。

- **单点不是第二份事实源**：常量是字段白名单的**机器可读副本**，权威仍是 `RawElement` 的字段定义。两者一致性 SHALL 由同 crate 内的源码自证测试机械对拍（`include_str!("toml.rs")` 取 `struct RawElement { … }` 块内的字段名，滤掉 `///` 与 `#[…]` 行），断言**同序同集**——新增 / 改名 / 删除字段而常量未同批更新即红（范式同 `model_test.rs` 的 `element字段数恰十一个` 与 `toml_test.rs` 的 `解析doc白名单源码自证`）。
- **消费侧零手抄（本变更换消费面）**：消费面 SHALL 为**写工具入参 schema 的字段面断言**（`archi_element` 的 `parameters` 覆盖本常量七项），MUST NOT 在测试或产品代码里另抄七个字段名字面量。原消费面「`archi_scaffold` 草稿的字段全集断言」随该工具删除而退役——`archi_scaffold` 在源码、测试与规格内零命中。
- **不是值域词表**：本清单是字段**名**的封闭白名单，MUST NOT 混入 `ElementKind::ALL` / `ApiStatus::ALL` 一族封闭**值**词表，亦 MUST NOT 进「消费面词汇集一致性对拍」（那几组词表的域是值，不是字段名）。
- **零线面**：常量 MUST NOT 派生 `Serialize` / `Deserialize` / `specta::Type`，MUST NOT 进 IPC 契约、TS bindings、`types` / `ops` 计数（生成物已无索引）与任何生成物。
- **零字段面扩张**：本常量 MUST NOT 被用来放宽字段白名单——`RawElement` 仍七项、`Element` 仍十项，`deny_unknown_fields` 语义逐字不变；`docs` 类退役键仍 `unknownField`。

#### Scenario: 常量与字段面同序同集

- **WHEN** 读取 `archi::parse::ELEMENT_FIELD_NAMES` 与 `parse/toml.rs` 的 `struct RawElement { … }` 块（字段行取 `///` 与 `#[…]` 之外以 `,` 收尾的行）
- **THEN** 常量恰七项且逐项同序相等（`kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata`）；`docs` 在两侧均零命中；测试内不出现另一份手抄的七字面量

#### Scenario: 字段增删未同批更新即红

- **WHEN** 只在 `RawElement` 增加 / 删除 / 改名一个字段，而 `ELEMENT_FIELD_NAMES` 未同批更新
- **THEN** 源码自证测试红，并按集合差指出缺失或多出的字段名——「新增字段未补词典」不再可能以全绿形态漏过

#### Scenario: 消费面换到写工具参数面

- **WHEN** 遍历 `ELEMENT_FIELD_NAMES` 检查消费面断言
- **THEN** 断言对象为 `archi_element` 的 `parameters` 属性键集（八项逐名在场）；`archi_scaffold` 与 `SCAFFOLD_TEMPLATE` 在 `archi` / `agent` 两 crate 的源码与测试内零命中

#### Scenario: 常量不进线面与生成物

- **WHEN** 执行生成（IPC `archi_api_generate`）与 `bindings:export` 并与盘上产物比对
- **THEN** `ELEMENT_FIELD_NAMES` 在生成物内零命中、不计入任何 `types` / `ops` 计数；除本变更已裁决的两处随动（`Backend.Core.Archi.schema.json` 的 8 op / 36 `$defs` 与其生成物 `crates/core/archi/src/lib.i.rs`；`bindings.ts` / `bindings.zod.ts` 的 `ArchiDriftKind` 末两位十值）之外，架构域生成物与绑定面零 diff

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

#### Scenario: I9 与容器空 path

- **WHEN** 一个 `composite` 元素 `path = []` 且未声明 `entry`
- **THEN** 零 `noPath`（容器空 `path` 是选填形态）、零 `apiEntryMissing`（判据只对 `path` 非空元素求值）；`composite` 非空 `path` 时照常受 I5 / I6 约束

#### Scenario: 不变式与判据表逐条对表

- **WHEN** 遍历 I1–I11 与 `DiagnosticKind::ALL` / `ArchiDriftKind::ALL` 的取值面
- **THEN** 每条不变式都能指出唯一机制（或显式标注「散文 / 无判据」）；`DiagnosticKind` 中承载 I4 / I7 / I8 / I9 的恰为 `outsidePath` / `duplicatePath`（三字段 / 三对象）；`EntryProblem` 中承载 I2 / 存在判据的恰为 `Malformed` / `NotOnDisk`

#### Scenario: api 省略且无 entry 不产任何判据（D24）

- **WHEN** 一个 `path` 非空元素写 `entry = "none"` 且省略 `api`
- **THEN** 零 `outsidePath`、零 `duplicatePath`、零 `apiMissing`（无入口 ⇒ 无协议）；不因「派生不出协议地址」报任何装载期诊断

### Requirement: `path` 范围判定

`path` 的范围关系 SHALL 由**字符串运算**定义（零读盘），供归属、落位、漂移判据共用同一口径（MUST NOT 出现第二份 trim / 前缀比较）：

```
normalize_root(s)   `\`→`/`、剥前缀 `./`、去尾 `/`；MUST NOT 去扩展名（扩展名是型态判据）
is_file_root(s)     normalize 后末段以 .rs/.ts/.tsx/.js/.jsx 结尾
is_dir_root(s)      非文件型
范围相等            normalize 后逐字相等
范围包含 A ⊇ B      A 是目录型 ∧ (B == A ∨ B.startsWith(A + "/"))
范围交叉            A ⊇ B ∨ B ⊇ A（I5 的「互不包含」= 两者皆假）
最近持 path 祖先     沿 FQN 段链向上取第一个 path 非空的元素
```

- **归属 = 最长前缀**：文件归属到 `path` 归一后最长前缀命中的元素（目录型按 `prefix + "/"`，文件型按全等）；同长度命中多元素是 I7 的停摆面，**装载期已拦下**，归属面因此不再需要「不任选」分支。
- **落位 = I4**：`entry` 等于某条文件型 `path`，或落在某条目录型 `path` 之下；单文件根元素声明「同目录的另一个文件」同样越界。
- **同级交叉 = I5**：同一父元素下的任意两元素，`path` 范围互不包含（含相等），**不分型态**（目录型与文件型的归一形态重合也算交叉）。
- **父子包含 = I6**：子元素的每条范围 MUST 严格落在「最近持 `path` 祖先」的某条范围之内；祖先本身无 `path` 时继续上溯。
- **`path.first()` 的残留语义（正名）**：首条 `path` = **Rust 透传命名的主根**（`module_name` 产出 `crate::<末段>` 的末段），与入口、与最长前缀归属均无关。该消费者 SHALL 恰一处（`api::paths::module_name`），MUST NOT 被读成「入口根锚」。
- **零四类隐式推导**：`path` MUST NOT 参与入口候选推导、MUST NOT 参与 `.i` 归属剥离、MUST NOT 参与生成物文件名派生——三者都只由 `entry` 给出。

#### Scenario: 四种范围关系各一例

- **WHEN** 取 `A = "./src/auth/"`、`B = "src/auth"`、`C = "./src/auth/token.rs"`、`D = "./src/billing/"`
- **THEN** A 与 B 归一后**相等**；A ⊇ C（目录型包含文件型条目）；A 与 D **不相交**；父元素持 A 时 C 是合法子范围（I6 通过）

#### Scenario: 同级交叉与父子不包含

- **WHEN** 同父下的 `X = ["./src/aa/"]` 与 `Y = ["./src/aa/bb/"]`；另一组父子 `P = ["./src/aa/"]` 与 `Q = ["./src/bb/x.rs"]`
- **THEN** 第一组两条 `siblingOverlap` warn；第二组在子元素上产一条 `ancestorContainment` warn；两组均不停摆（归属仍按最长前缀给出唯一答案）

#### Scenario: 文件型与目录型不分型态

- **WHEN** 同父下的 `X = ["./views/welcome-view"]`（目录型）与 `Y = ["./views/welcome-view.tsx"]`（文件型）
- **THEN** 判 `siblingOverlap`（归一后前缀关系，型态不豁免）；若该对只在 `.i.<ext>` 生成物上重合，归属面由 entry 索引直接命中，MUST NOT 产生歧义分支

#### Scenario: path 首条只服务透传命名

- **WHEN** 审查 `path.first()` 的消费者与 `module_name` 的产出
- **THEN** 入口候选 / 生成物落点 / `.i` 归属三处对 `path.first()` 零引用；唯一消费者是 `module_name`（产出 `crate::<末段>` 的末段），其语义为「透传命名的主根」而非入口锚

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/Cargo.toml` | crate 落位与依赖 | 依赖 `foundation` + `serde` / `serde_json` / `specta` + `toml` / `toml_edit` / `petgraph` / `ignore`（均取自锁内既有版本，零新增包）；零 Tauri、零 store、零 spawn、零 `workflow` 依赖 |
| `crates/core/archi/src/model.rs` | 格式无关 AST | `Model` / `Element`（`fqn` / `kind` / **`api`** / **`entry`** / `path` / **`doc: Option<String>`** / `summary` / `metadata` / `file` / `line`，`docs` 已删）/ `Relation` / `SourceSpan` / `Diagnostic`；`derive PartialEq`（UI diff 预留）；关系级 `Option<SourceSpan>` 占位；`Element.api: ApiStatus`（`#[serde(default)]` 语义面 = 缺省 `Declared`）与 `Element.entry: Option<String>`（缺省 `None`，语义归 `desktop-archi-api`）；其余字段名 / 顺序 / 语义零变化 |
| `crates/core/archi/src/parse/mod.rs` | 多文件聚合（语义零变化、收面判据显式化） | `trait SourceParser { fn parse(&str) -> ParseOutcome }`；`parse_dir(root) -> ParseOutcome`：收面是「`archi_graph_model_dir(root)` 一级 `is_file()` + `MODEL_FILE_SUFFIX` 后缀」（MUST NOT 递归、MUST NOT 加目录豁免，`models/` 契约资产目录对聚合面不可见）、字典序、跨文件 `duplicateElement`、位置回填；空目录 / 一级零 toml → 空模型 |
| `crates/core/archi/src/model.rs`（doc 串） | 仅 `api` 字段 doc 方位串 | 「接口定义写在架构域 `api` 目录的契约资产里」改为「架构域 `models/<分层目录…>/` 目录」——该行是本文件唯一允许的 diff；字段面（七项）、`deny_unknown_fields` 与解析实现逐字不变 |
| `crates/core/archi/src/parse/toml.rs` | TOML 实现 | `toml` + span 反序列化；`deny_unknown_fields`；`kind` 封闭枚举；`gate` 已退役（写了即 `unknownField`）；`RawElement` 含 `api` / **`entry`** / **`doc`**（均 `#[serde(default)]`；`entry` 与 `doc` 为 `Option<String>`）、不含 `docs`，落在既有 `deny_unknown_fields` 面内 ⇒ `api = "non"` 报 `invalidValue` 并列全合法值、`entry = ["a"]` / `doc = ["a"]` / `{…}` 由 serde `invalid type` 归 `invalidValue`、`docs` 与拼错的键归 `unknownField`，MUST NOT 走 `metadata` 自由键；parser 错误 → 结构化诊断（保留原文与 line/column） |
| `crates/core/archi/src/graph.rs` | 图单点 | `ModelGraph`（petgraph）唯一构建点；SCC 成环 / 依赖祖先 / 未定义引用 / 孤儿层级；`depends_on` / `depended_by` / `children` / `neighborhood`（1-hop） |
| `crates/core/archi/src/dto.rs` | 三面共用投影 + 封闭词汇单点（补全量常量） | `ArchiGraph`（含停摆态）/ `ArchiModuleDetail` / `ArchiSearchResult` / `ArchiChangeSummary`；封闭词汇枚举 `ElementKind` / **`ApiStatus`** / `DiagnosticKind` / `EdgeMark` / `NodeMark`（`specta::Type`）；`ArchiDiagnosticKind::ALL: [Self; 9]`（与 `as_str` 同源；长度与词面双向对拍；既有 `ElementKind::ALL` 语义零变）；新增 `ApiStatus`（`declared` / `none`，`ALL` + `as_str` + `specta::Type`）与 `ArchiApiRef { status, contractPath, schemaPath, generatedPath }`；`ArchiElement.api` / `ArchiElementBrief.api` / `ArchiModuleDetail.api` 出线；`ArchiElement` 增 `entry: Option<String>` 与 **`doc: Option<String>`**（线格式 `entry` / `doc`，缺省 `null`，**显式字段不省略**——与「投影不补默认值」同款；`doc` 是模型字段的授权拷贝）；`DocRef` / `DocKind` / `DocSource` / `WarningKind` / `ArchiWarning` 与 `ArchiModuleDetail.docs` / `.warnings` 删除，`ArchiSearchResult.docs: Vec<DocRef>` → `doc: Vec<String>`，`SearchScope::Docs` → `Doc`，`linked_doc_paths` 删；`ArchiApiRef` 三路径由 `api::paths` 派生后转 repo 相对形态（契约 md / schema 在 `<archi_models_dir>/<分层目录…>/`，定义归 `desktop-archi-api`；绑定面恰 2 行 doc 注释随动、`bindings.zod.ts` 零 diff）；既有 DTO 字段名 / 顺序 / 语义零变化；投影只裁剪，MUST NOT 重算（入口解析在 `api::paths`，不在投影层） |
| `crates/core/archi/src/edit/` | 写回原语族 | `apply_*` / `plan_*`：`toml_edit` 改 AST 保留注释空行、渲染后自证可解析、回读一致；零文件系统写（落盘在壳层/工具层） |
| `crates/core/archi/src/diff.rs` | 结构 diff | `model_diff(base, next) -> ModelDiff`：元素增删（FQN 键）、关系增删（`(from,to)` 键）；文件 / 行序不参与身份 |
| `crates/core/archi/src/model_test.rs` + `parse/toml_test.rs` + `dto_test.rs` | 模型语料（扩展） | `entry` 三态（省略 → `null` / 单值 / 数组被拒 `invalidValue`）与 `doc` 三态（省略 → `null` / 单值 / 数组被拒 `invalidValue`）；`docs` 写成即 `unknownField`；投影显式 `null` 不省略；既有 `api` / `path` 语料逐字保留（两态取值 / 缺省 `declared` / 拼写错报 `invalidValue` 并列全合法值 / 与 `metadata.api` 的口径差）；`ArchiElement` 字面量补 `entry: None` 与 `doc: None`（机械） |
| `src-tauri/src/commands/archi/mod.rs` | **八命令**薄包装（八命令口径见「IPC 命令面契约（八命令）」） | `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate` / `archi_relation`，各配一个 `*_inner` 领域组装纯函数（离 Tauri 可测）；`Result<T, String>` 错误面；写命令一条（`archi_api_generate` 只增只改零删除）；命令层零领域规则（文档正文经通用 `read_file`） |
| `src-tauri/src/commands/mod.rs` | 命令登记面 | `all_commands!` 的 archi 段 5 → 6 条（追加 `commands::archi::archi_file_tree`，位于 `archi_drift` 之后、`read_file` 之前；builder 与 `generate_handler!` 同源） |
| `crates/core/archi/src/tree.rs`（新增，见 `desktop-archi-file-tree`） | 文件树投影 | `file_tree(root) -> Result<ArchiFileTree, String>`：枚举 + 排除 + 归属 + 目录合成；纯读盘、零写盘、零 spawn；归属与剥离一律经 `OwnerIndex` |
| `crates/core/archi/src/dto.rs`（扩展，见 `desktop-archi-file-tree`） | 出线投影 | 新增 `ArchiFileTree` / `ArchiFileEntry` / `FileEntryKind` / `FileTreeMark`；既有九组封闭词汇与全部出线 DTO 字段名 / 顺序 / 语义零变化 |
| `src-tauri/src/bindings/mod_test.rs`（扩展，见 `desktop-ipc-type-bindings`） | 清单守卫随动 | 命令名 / 包装名清单 48 → 49、出线 DTO 清单 97 → 101、archi 族两组清单 4 → 6 与 19 → 23；尾部追加序断言把 `archi_file_tree` 插在 `archi_drift` 之后 |
| 本能力 `## Purpose` | 口径与标题同源 | Purpose SHALL 写「与八命令 IPC 契约」——标题、Purpose 与本表三处同批体现命令数（「同一事实两种自称」是本能力要清的病灶） |
| `crates/core/archi/tests/` | 语料与 golden | `corpus/dsl/<case>/*.toml` + `golden_test.rs` + `vocabulary_test.rs`；golden 沿既有 `DESKTOP_GOLDEN_REWRITE=1` 显式重写惯例 |
| `crates/core/archi/tests/vocabulary_test.rs`（扩展） | 四面词汇对拍 | 语料 → 进程内诊断集 / `archi_module` 串 / IPC DTO / 架构会话知识文本四面词汇集相等；`ALL` 与 `as_str` 逐值对拍；`ApiStatus::ALL` 二值与 `as_str` 逐值对拍；封闭词汇组新增 `api` 一面；知识文本含 `declared` / `none` |
| `crates/infra/agent/src/archi_knowledge.rs` + `archi-knowledge.md`（见 `desktop-archi-agent`） | 知识文本（改） | 契约词汇面注入 `api`（`declared` / `none`）与契约目录入口；注入矩阵与 policy 零改动 |

### API: `src-tauri/src/commands/mod.rs` + `src-tauri/src/commands/archi/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `all_commands!` archi 段 | 6 → 8 条 | 追加 `commands::archi::archi_api_check` 与 `commands::archi::archi_api_generate`（位于 `archi_file_tree` 之后、`read_file` 之前；`read_file` 仍为尾条）；builder 注册与 `generate_handler!` 同源 |
| `commands/archi/mod.rs` | 改 | 文件头命令数口径随命令表同步；新增命令 + `*_inner`；既有命令零改动 |
| `commands/archi/mod_test.rs` | 改 | root 校验用例由六命令扩到八命令并把名字里的旧口径改符实；新两条命令的 `_inner` 一致性与零写盘 / 写后差异清空用例 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| `crates/core/archi/src/dto.rs` 既有投影 | `ArchiGraph` / `ArchiModuleDetail` / `ArchiApiRef` / `ArchiFileTree` 等逐字不变（本能力只登记命令面清单与写面身份，DTO 投影不变） |
| 前端调用路径 | `archi_api_generate` 的调用面归 `desktop-archi-contract-panel` |

### 模块增量：字段面与线面换面（module-doc-field-docs-retirement）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|------|
| `crates/core/archi/src/model.rs` | 格式无关 AST | `Element` 字段面：`fqn` / `kind` / `api` / `entry` / `path` / **`doc: Option<String>`** / `summary` / `metadata` / `file` / `line`（`docs` 已删）；`Relation` / `SourceSpan` / `Diagnostic` 零变化 |
| `crates/core/archi/src/parse/toml.rs` | TOML 实现 | `RawElement` 含 `doc: Option<String>`（`#[serde(default)]`）、不含 `docs`；`deny_unknown_fields` 主体不变（`docs` 写成即 `unknownField`、`doc = [..]` 归 `invalidValue`）；parser 错误 → 结构化诊断零变化 |
| `crates/core/archi/src/dto.rs` | 投影与词汇单点（**退役面 + 一处授权进场**） | `DocRef` / `DocKind` / `DocSource` / `WarningKind` / `ArchiWarning` 删除；`ArchiModuleDetail.docs` 与 `.warnings` 删、`.doc: Option<String>` 加；`ArchiSearchResult.docs: Vec<DocRef>` → `doc: Vec<String>`；`SearchScope::Docs` → `Doc`（线格式词 `doc`，`parse` 匹配臂与非法值文案同步）；`linked_doc_paths` 删；**`ArchiElement.doc: Option<String>` 加**（授权进场字段：模型字段的拷贝，与 `entry` 同型——单值、缺省 `null`、显式字段不省略、字段序紧跟 `entry`；`to_element` 逐元素拷贝，供 `paths::carrier_path` / `api::doc_facts` / `api::gating_findings` / `check` 取 `doc` 事实）；`ArchiElementBrief` / `ArchiApiRef` 逐字不变 |
| `crates/core/archi/src/search.rs` | 检索投影 | 语料 = `path` 非空元素的在盘入口文档载体（declared → 派生 `contractPath`、none → `doc`），条目为路径串；`matches_doc` 吃路径串 + `file_stem`（`file_stem` 从 `docs.rs` 迁入，不读正文） |
| `crates/core/archi/src/lib.rs` | 出口面 | `pub mod docs` 与 `#[cfg(test)] mod docs_test` 删；`DocKind` / `DocRef` / `DocSource` / `WarningKind` 出口删；其余出口逐字不变 |
| `src-tauri/src/commands/archi/mod.rs` | 八命令薄包装 | 签名 / 语义 / 错误面逐字不变（命令层零领域规则；文档正文经通用 `read_file`）；`archi_module_inner` 的投影仍只调 `archi::dto` |
| `src-tauri/src/bindings/mod_test.rs` | 清单守卫随动 | 出线 DTO 清单删 `DocRef` / `DocKind` / `DocSource` / `WarningKind` / `ArchiWarning` 五项；归档断言（`DocRef` 四字段）删除；清单长度连带核对随动。`ArchiElement.doc` 属**字段级**进场——`ArchiElement` 本就在清单内，清单成员不增删，只有生成物内容变化 |
| `packages/desktop/src/types/generated/bindings.ts` + `.zod.ts` | 生成物 | `bindings:export` 重导：五个类型离场、`doc` 三处进场（`ArchiModuleDetail.doc` / `ArchiSearchResult.doc` / `ArchiElement.doc`）；类型 / 字段序由生成器决定，MUST NOT 手改 |

### 模块增量：关系 apis 与命令面（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/model.rs` | 格式无关 AST | `Relation` 增 `apis: Vec<String>`（缺省空；与 `from` / `to` / `description` / `file` / `line` / `span` 并列，其余零变化）；`Element` 字段面八项零变化 |
| `crates/core/archi/src/parse/toml.rs` | TOML 实现 | `RawRelation` 增 `apis: Option<Vec<String>>`（`#[serde(default)]`）；`deny_unknown_fields` 逐字保留（`api = [..]` 报 `unknownField`）；反序列化后逐项校验（非空 / 无空白 / 无 `::` / 无重复）与 `Some(vec![])` ⇒ `invalidValue` 诊断（带位置、文案点名四条值面）；`RawElement` 零改动 |
| `crates/core/archi/src/dto.rs` | 投影 | `ArchiRelation` 增 `apis: Vec<String>`（字段不省略，`to_relation` 逐条拷贝、零归一）；新增 `ArchiRelationDetail`（`specta::Type`，线格式 camelCase）：`from` / `to` / `description` / `mark` / `reason` / `model_file` / `model_line` / `declared` / `used` / `used_not_declared` / `declared_not_used` / `occurrences`；其余既有投影零改动 |
| `crates/core/archi/src/relation.rs`（新） | 按需事实取样 + 两桶投影 | `relation_detail(root, from, to) -> Result<ArchiRelationDetail, String>`：模型面取声明与声明行；事实面定向扫描（`ScanInput { files: <from 侧源文件白名单>, .. }`，目标归属走 `OwnerIndex`）；对账清单取 `drift::declared_names` 的 `apis ∪ types`，求差调 `drift::api_buckets`（MUST NOT 自写第二份）；零写盘、零缓存、零 `Report` 组装 |
| `crates/core/archi/src/lib.rs` | 出口面 | `pub mod relation`（+ `#[cfg(test)] mod relation_test`）与 `relation_detail` 出口；既有出口逐字不变 |
| `src-tauri/src/commands/archi/mod.rs` | **命令面**薄包装 | 新增 `archi_relation(root, from, to)` + `archi_relation_inner`（root 校验 → 调 `archi::relation::relation_detail` → 错误映射）；既有命令零改动 |
| `src-tauri/src/commands/mod.rs` | 命令登记面 | `all_commands!` 的 archi 段 8 → 9 条（`archi_relation` 追加在 `archi_api_generate` 之后、`read_file` 之前；builder 与 `generate_handler!` 同源） |
| `src-tauri/src/bindings/mod_test.rs` | 清单守卫随动 | 命令名 / 包装名清单 56 → 57、出线 DTO 清单 104 → 105、`ARCHI_COMMANDS` 8 → 9、`ARCHI_DTO_TYPES` 21 → 22（`ArchiRelationDetail` 按字典序插在 `ArchiRelation` 之后）；尾部追加序断言把 `archi_relation` 插在 `archi_api_generate` 之后 |
| `crates/core/archi/tests/vocabulary_test.rs` | 词汇对拍（零扩张） | 六组封闭词汇逐字不变；`apis` 与 `doc` / `entry` 同列——开放值集，不进任何 `ALL` 与词表 |
| 本能力 `## Purpose` | 口径与标题同源 | Purpose SHALL 写「与八命令 IPC 契约」——标题、Purpose 与本表三处同批体现 `archi_relation` 的追加 |

### API: `src-tauri/src/commands/mod.rs` + `src-tauri/src/commands/archi/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `all_commands!` archi 段 | 8 → 9 条 | 追加 `commands::archi::archi_relation`（位于 `archi_api_generate` 之后、`read_file` 之前；`read_file` 仍为尾条）；builder 注册与 `generate_handler!` 同源 |
| `commands/archi/mod.rs` | 改 | 新增一条命令 + 一个 `*_inner`；既有命令零改动 |
| `commands/archi/mod_test.rs` | 改 | root 校验用例覆盖全部命令；新命令的 `_inner` 一致性、零写盘与「同一 (from, to) 与 drift 同两桶」用例 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| `crates/core/archi/src/dto.rs` 既有投影 | `ArchiGraph` / `ArchiModuleDetail` / `ArchiApiRef` / `ArchiFileTree` 等逐字不变（本能力只加 `ArchiRelation.apis` 与一个新区块 DTO） |
| 前端调用路径 | `archi_api_generate` 的调用面归 `desktop-archi-contract-panel`；`archi_relation` 的呈现归 `desktop-archi-canvas` |

### 模块增量：path 基数判据与 metadata 形态口径（archi-model-path-and-silent-trap）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/parse/toml.rs` | 格式判定单点（本变更 +1 判据） | `to_model` 对每个元素校验 `kind == "package" && path.len() >= 2` ⇒ 一条 `DiagnosticKind::InvalidValue`，位置取 `path[1].span()`（第 2 条）；`Element.path` 仍 `Vec<String>`、`RawElement` 字段面八项与 `deny_unknown_fields` 逐字不变；0 / 1 条与其余 kind 零新判据；parser 错误到结构化诊断的换算（原文 / line / column 零加工）不变 |
| `crates/core/archi/src/dto.rs` | 停摆语义（零改动） | `graph_view(root)` 的「`diagnostics` 非空 ⇒ `elements` / `relations` 清空」是既有唯一收口点，本变更 MUST NOT 改成「跳过坏元素」；`ArchiDiagnosticKind::ALL` 仍九值 |
| `crates/core/archi/src/model.rs` | AST（零改动） | `Element { kind, path, … }` 字段面与派生 `PartialEq` 零改动；字段 `metadata: BTreeMap<String, String>` 的形态语义只由解析结果决定，本变更只纠正文案、不改类型 |
| `crates/core/archi/src/parse/toml_test.rs` | 判据断言面 | 四条 `path` 基数用例（package 2 条拒收带行号 / package 0 条零诊断 / module 2 条零诊断 / composite 2 条零诊断）+ 两条 metadata 形态行为用例（子表与内联表等价 / 子表唯一声明即 `missingField`）；既有用例名与注释去假因果 |
| `crates/core/archi/src/dto_test.rs` | 停摆断言面 | 新增独立用例（package 两条 path 的 `invalidValue` ⇒ `graph_view` 停摆），既有 `graph_view九类结构错一律停摆` 的表与名字逐字不变 |

### API: 对外面（零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDiagnosticKind` | 零改动 | 仍九值；`invalidValue` 的语义面（「值不在封闭值域 / 字面形态违例」）由本变更扩用一次，不加新变体 |
| `ArchiGraph` / 投影 DTO | 零改动 | 字段名 / 顺序 / 语义与停摆态形状逐字不变 |
| IPC 命令面 | 零改动 | 八命令与错误面不变；本判定经既有 `archi_graph` / `archi_module` 读面回灌 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| `archi_graph` / `archi_module` / `archi_drift` | 命令形态、错误文案语义与投影形状不变；新判据只让坏模型更早进入既有停摆分支 |
| 前端组件 | 零 UI / 零 DTO 变化（停摆面板沿用既有 `structure-error-panel`） |

### 模块增量：字段面机器可读清单（archi-scaffold-field-dictionary）

主基线既有行逐字沿用；本变更只加一条常量（字段面本身零变化：`RawElement` 仍八项、`Element` 仍十一项、`deny_unknown_fields` / 值域封闭 / `apis` 五拒 / `path` 基数逐字不动），受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/parse/toml.rs` | 字段面单点（本变更只加一条常量） | `pub const ELEMENT_FIELD_NAMES: [&str; 8]`（声明序）；`RawElement` / `to_model` / `validate_apis` / `validate_path` / `classify` 零改动 |
| `crates/core/archi/src/parse/mod.rs` | 模块出口 | `pub use toml::{TomlParser, ELEMENT_FIELD_NAMES};`（一行；括号内取 fmt 实序，`cargo fmt --all --check` 零退出；`SourceParser` / `parse_dir` 不动） |
| `crates/core/archi/src/parse/toml_test.rs` | 字段面断言面 | 新增 `字段面清单与RawElement同序同集`（`include_str!("toml.rs")` 源码自证）；既有解析 / 值域 / `apis` 五拒 / `path` 基数用例逐字保留 |
| `crates/core/archi/src/lib.rs` | crate 根出口 | 零改动——常量经 `parse` 再导出，MUST NOT 提成 crate 根 `pub use` 清单项（字段面清单不是跨 crate 通用词汇） |

### API: `archi` crate 的 `parse` 出口

| 项 | 变化 | 描述 |
|---|---|---|
| `archi::parse::ELEMENT_FIELD_NAMES` | 新增 | `[&str; 8]`，顺序 = `RawElement` 声明序；零 serde / 零 specta |
| `archi::parse::TomlParser` / `SourceParser` / `parse_dir` | 零改动 | 解析入口、诊断分类与聚合语义逐字不变 |
| `archi` crate 根出口（`lib.rs`） | 零改动 | 常量不进根 `pub use` 清单；`dto` 词汇出口不变 |
| `RawElement` / `Element` / `Relation` 字段面 | 零改动 | 七项 / 十项 / 关系五键各自逐字不变（本常量只是字段名的机器可读副本） |

### Function: 解析与校验面

| 项 | 变化 | 描述 |
|---|---|---|
| `to_model` / `validate_apis` / `validate_path` / `classify` | 零改动 | `apis` 五拒、`package` 的 `path` 基数、`invalid type → invalidValue` 分类逐字不变 |

### CLI / Component: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| IPC 命令面 / 前端组件 | 零改动 | 常量无 serde，无 DTO / bindings / UI 变化 |
| `.dev-team/architecture/**` 生成物 | 零改动 | `INDEX.toml` / `.schema.json` / `.i.*` 零 diff（两元素 `status = "absent"`） |

### 模块增量：doc 惰性化与写面五条 warnings（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/edit/**`（写面 warnings 推导） | 五条事实 → `warnings` | 条件表 5 行（`noPath` / `pathNotFound` / `docMissing`（仅 `created`，判派生 md）/ `apiUnexpected` / delete 后的 `apiUnexpected`）；`kind` 取自两个 `as_str`、`severity` 取自 `severity()`；路径经 `contract_path`（文档）+ `schema_path`（接口），`doc_path` 已退役；零 `drift::check` 调用 |
| `crates/core/archi/src/model.rs` / `parse/toml.rs` | 字段面（`doc` 语义） | 字段与值域零改动；`doc` 的「只有 `api = none` 可写」降为**约定**（无机械判据）、`doc` 零判据读者——doc 注释与字段说明同批改写；八字段顺序与 `ELEMENT_FIELD_NAMES` 零变化 |
| `crates/core/archi/src/dto.rs`（词汇面） | 消费面词汇 | `DiagnosticKind` 九值 / `EdgeMark` 四值 / `NodeMark` 两值逐字不变；契约判据词汇面的十值归 `desktop-archi-api-check`（本能力只作互不混装的对拍引用） |
| `.dev-team/architecture/models/**` | 数据面（零改动） | 11 份资产零正文改动；`doc` 使用仍为 0；`api` / `path` / `entry` 逐字不变 |

### API: 写面响应（形状零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_element` 响应的 `warnings` | 取值面收窄 | 恒在场；`kind` 只可能取 `noPath` / `pathNotFound` / `docMissing` / `apiUnexpected` 四值（`DocNotFound` 不再出现） |
| `archi_relation` 响应的 `warnings` | 零变化 | 恒为空数组 |

### 模块增量：写入序规范化与 reordered 出线（toml-sorting-and-layout）

主基线既有行逐字沿用；本变更受影响模块如下（判据面零变化：`DiagnosticKind` 九值、`EditErrorKind` 23 值、`ArchiDriftKind` 五值、`ArchiApiFindingKind` 值集与报告结构逐字不变）：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/edit/layout.rs`（新） | 写入序规范化纯函数 | 元素面按 DFS 目标序**重编号 `position`**（元素区 `1..k`、关系区 `k+1..N`）、关系面按 R1 **重排 `ArrayOfTables` 成员并同批重编号**；`Reorder { moved, blocks }` 与 `REORDER_BLOCKS_CAP = 8`（cap 在构造处施加，`moved` 保留真值）；零 IO、零 `Err` 臂、零诊断构造、零 `drift::check` |
| `crates/core/archi/src/edit/mod.rs` | 改 | 四个 `apply_*` 在改完 AST 后、`finish` 前调用规范化，产出由 `String` 扩为「文本 + `Reorder`」；`WriteOutcome` 增 `reordered`；`plan_*` 装配该字段。`finish` / 自证 / 回读 / 表头回填 / 三态 / 落点 / 级联 / `expect` 逐字不动 |
| `crates/core/archi/src/edit/messages.rs` | 零改动 | `EditErrorKind` 仍 **23** 值：规范化无 `Err` 臂，`ALL` / `criterion()` 逐字不变 |
| `crates/core/archi/src/lib.rs` | 改 | 出口补 `Reorder`（`apply_*` / `WriteOutcome` 出口面不变） |

### API: 出线面（零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| IPC 八命令 | 零改动 | 命令清单 / 签名 / `Result<T, String>` 错误面逐字不变；`WriteOutcome` 与 `Reorder` 是进程内类型，**不出线** |
| `bindings.ts` / `bindings.zod.ts` | 零 diff | 零 DTO 字段变化 ⇒ `bindings:export` 应零差异（出现 diff 即误改） |
| DTO 投影（`ArchiGraph` / `ArchiElement` / `ArchiModuleDetail` 等） | 零改动 | 字段名 / 顺序 / 语义逐字不变；`modelLine` 跟着文本走是**正确行为**（不新增投影逻辑） |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 画布 `incremental` 改档 | 仍走「一个显式写命令 + 写前校验 + 渲染自证 + 原子写回」；规范化内嵌于同一 `plan_element_upsert`，命令面与交互零感知（首次写到含历史错位的文件时可能夹带搬家，`06` 已在本变更内人工搬迁清零） |
| 契约面板 / 门禁 / 文件树 / 漂移报告 | 判据与报告结构零变化；`modelHash` 随模型字节变（`06` 搬迁）是运行期事实，不是判据变化 |
| `.dev-team/architecture/graph/INDEX.toml` / `models/**` / `.i.rs` / `.i.ts` | 零 diff（生成物按 FQN，与文件内块位置无关） |

### 模块增量：入口存在判据按消费面而异（archi-contract-in-change-flow）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `.dev-team/architecture/graph/model/*.toml`（模型解析面）

| 项 | 变化 | 描述 |
|---|---|---|
| `entry` 字段的值域与解析面（`parse` 出口） | 零改动 | 仍是「单值与 `null`」二态、`./` 归一、数组形态拒收；本变更只改**判据归属表述**（存在判据按消费面而异，归 `desktop-archi-api`），解析器一行不动 |
| 元素字段面七项 | 零改动 | `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 逐字不变；MUST NOT 为契约先行新增字段 |
| 结构化诊断九类 | 零改动 | 契约先行的入口缺盘不是模型结构错（不进九类诊断、不停摆整图） |

#### API: 对外面（零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| IPC 八命令 / 写面原语 | 零改动 | 字段面与线面逐字不变；`entry` 的新模块形态只是既有单值形态的一个取值 |

### 模块增量：元素根唯一写面提示与报告换面（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/warnings.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `upsert_warnings` | 签名 +1 参 | `(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>`；`model` 由调用方已装载的那一份传入（零额外读盘、零第二套模型） |
| 第 6 条判据 | 新增 | 本元素任一条 `path` 与另一元素的任一条 `path` 归一后同根 ⇒ 一条 `EditWarning { kind: AmbiguousOwner.as_str(), severity: "warn", message: 点名两侧 FQN 与归一 path + 处置出口 }`；归入既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）；判据体复用 `api::paths::duplicate_root`（MUST NOT 另写归一 / 前缀比较） |
| 本地 `drift_severity()` 助手 | 注释换面 | 仍返回 `warn`，但理由改为「写面只提示不阻断是设计选择」（旧注释「drift 侧两值恒落报告的 `warnings` 桶」在 `ambiguousOwner` 升档后成假话） |
| 文档头 | 换面 | 「五条 upsert 判据」→「六条」；条件表加一行，其余五条的条件 / `kind` / `severity` 逐字不变 |

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `plan_element_upsert` 的 `upsert_warnings` 调用 | 实参 +1 | 传 `model`（该函数开头已 `let graph = load_model(root)?; let model = graph.model();`，零新读盘）；`WriteOutcome` 字段面零改动 |

#### API: 写工具响应面（零形状变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_element` 响应的 `warnings[]` | 语义扩一条 | 可出现第六种 `kind`（`ambiguousOwner`）；三字段形状、`severity` 取值面（仍 `warn`）与「恒在场（空数组 = 无异常）」逐字不变；工具面 MUST NOT 裁剪或重定档（见 `desktop-archi-agent`） |
| `archi_relation` 响应的 `warnings` | 零改动 | 恒空数组（本变更不给关系面加判据） |

#### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `.../archi/src/edit/{mod,warnings}.rs` 之外的 `edit/**` | 零改动 | 文本层 `apply_element_spec` / 关系写回 / 规范化与 `reordered` 逐字不变 |
| `.../archi/src/api/paths.rs` 的对外面 | 零 public 增量 | `duplicate_root` / `RootConflict` 是 `pub(crate)`，写面消费它不构成公共 API（先例 `is_rust_keyword`） |
| `packages/desktop/src/types/generated/**` | 零改动 | 零 DTO 字段增删 ⇒ 不需要 `bindings:export` |

### 模块增量：字段语义与不变式（archi-model-path-entry）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/parse/toml.rs` | 字段面单点（本变更 +1 值面判据） | `RawElement.entry: Option<String>` 保持；新增 `entry` 值面校验：`"none"` ∨（repo 相对 ∧ 源扩展名），违反即 `invalidValue`（并列三态与四扩展名）；`ELEMENT_FIELD_NAMES` 八项不动；`kind` 封闭枚举删 `Domain` |
| `crates/core/archi/src/model.rs` | AST（零类型变化） | `Element.entry: Option<String>` / `Element.path: Vec<String>` 的 doc 改写为三态与覆盖范围语义；字段 / 类型 / 派生零变化 |
| `crates/core/archi/src/graph.rs` | 自实现诊断组（+2） | `diagnostics()` 顺序：孤儿层级 → 成环 → 依赖祖先 → 未定义引用 → `entryOutsidePath` → `duplicatePath`；复用 `api::paths` 的归一（`normalize_root` / `checked_root`），MUST NOT 自写 trim / 前缀比较 |
| `crates/core/archi/src/dto.rs` | 词汇单点 | `ElementKind::ALL` 3 值（删 `Domain`）；`DiagnosticKind::ALL` 11 值（`entryOutsidePath` / `duplicatePath` 末位追加）；`EntryAbsence`（`undeclared` / `disabled`，`ALL` + `as_str`） |
| `crates/core/archi/src/edit/warnings.rs` | 写面反馈（第 6 条换词） | 第 6 条 `kind` 取 `DiagnosticKind::DuplicatePath.as_str()`，条件扩为「本元素任一条 `path` 与另一元素归一后同根 ∨ 本元素 `entry` 与另一元素同值」；`&Model` 参数保留；降噪不变式与 `path_induced` 逐字保留 |

### API: 词汇长度（机械随动，逐值对拍）

| 项 | 变化 | 描述 |
|---|---|---|
| `ElementKind::ALL` | 4 → 3 | `package` / `module` / `composite` |
| `DiagnosticKind::ALL` | 9 → 11 | 两新值末位追加；`as_str` 与 `ALL` 双向对拍 |
| `EntryAbsence::ALL` | 新增 | `undeclared` / `disabled`，与 `as_str` 逐值对拍 |
| 知识文本 | `kind` 三值 | `archi-knowledge.md` 的「元素类型」bullet 三行；`domain` 零命中（对拍归 `desktop-archi-agent`） |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 前端画布 / 文件树呈现 | 节点标记与归属呈现零改动；`FileTreeMark` 由五值改四值归 `desktop-archi-file-tree` |
| IPC 命令面 | 八命令与错误面不变；本变更只改诊断与字段语义 |
| 生成物 | 零导出变化 ⇒ `.i.*` 逐字节不变（本相位 MUST NOT 调 `archi_generate`） |

### 模块增量：关系 types 第五键与跨清单同名（relation-types-and-line-semantics）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RawRelation` | 改 | 增 `types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）；`from` / `to` / `desc` / `apis` 逐字保留；`deny_unknown_fields` 不变 |
| `to_model` | 改 | 关系侧对 `apis` 与 `types` 各调同一份形态校验（按清单名出文案）；随后做跨清单同名比较（`types ∩ apis` 非空 ⇒ 一条 `invalidValue`，位置取 `types` 侧重复项 span）；`Relation` 装配补 `types` |
| `validate_apis` | 改 | 泛化为「按清单名与 relation 端点出文案」的共用形态校验（`apis` / `types` 同一实现），五类拒收逐条保留；MUST NOT 为 `types` 复制第二份 |
| `ELEMENT_FIELD_NAMES` | 零改动 | 元素字段面仍八项；`types` 是关系字段，不进该常量 |

#### API: `packages/desktop/src-tauri/crates/core/archi/src/model.rs` / `dto.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `Relation.types` | 新增 | `Vec<String>`（缺省空）；与 `apis` 同列的开放值集，不进任何 `ALL` |
| `ArchiRelation.types` | 新增 | `Vec<String>`（字段不省略、原文序）；`to_relation` 逐条拷贝零归一；字段序为 `from` / `to` / `description` / `mark` / `reason` / `apis` / `types` |
| `ArchiRelationDetail` | 零改动 | 字段集与字段数不变；`declared` 为 `apis ∪ types`；`types` 不进 detail |

#### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RelationSpec` | 改 | 增 `types: Option<Vec<String>>`（`None` 不动 / `Some(空)` 删键 / 设值）；`desc` / `apis` / `action` 不变 |
| `write_relation_fields` / `new_relation_table` | 改 | 写 `types`；新建条目键序 `from` / `to` / `desc` / `apis` / `types`；空集合 = 删键（MUST NOT 写 `= []`） |
| `verify_relation_upsert` | 改 | 回读逐字段比对补 `types` |
| `check_relation_batch` | 改 | `action = delete` 与字段赋值互斥扩到 `desc` / `apis` / `types`（文案同步） |
| `relation_tally` / `relation_changed` | 改 | 三态比较与 `changed` 子集扩 `types` |

#### 测试增量

| 文件 | 断言 |
|---|---|
| `.../core/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） | 模块级章节：`types` 三态原文序；五类形态拒收；跨清单同名与不越界；`apis` 五拒逐字保留；AST / 投影 / `graph_view` 三段同源（`ArchiRelation` 第七字段、详情零 `types`）；写面三态 / 五键键序 / delete 带字段即 `Err` / `changed` 子集 / 越界只由自证拒绝；解析面用例按模块级落点进本文件 ⇒ `.../parse/toml_test.rs` 零 diff（文件级 sidecar 只承接字面量随动） |
| `.../model_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（`派生相等语义` 三形态与构造器随动）；`types` 空 = 未声明、参与结构比较 |
| `.../graph_test.rs` / `diff_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（字段面随动） |
| `.../dto_test.rs` | `ArchiRelation.types` 字段不省略 + 原文序；字段序末尾为 `types`；`ArchiRelationDetail` 字段集零变化 |
| `.../edit/mod_test.rs` | `apply_relation_upsert` 夹具签名扩 `types`（既有关系用例逐条随动）+ 新增 `关系回读types不等即mismatch`；三态 / 键序 / delete / `changed` / 自证的语义用例在 `lib_test.rs` |
| `src-tauri/src/bindings/mod_test.rs` | `生成物_关系与详情字段面` 的 `ArchiRelation` 字段名向量由六改七（`types` 末位、前六字段零位移）+ `types: string[]` 出线断言、`ArchiRelationDetail` 字段序零变化；新增 `生成物_zod关系schema含types且详情零types键`（两产物同向：`ArchiRelationSchema` 含 `types` 数组项、详情 schema 零 `types`）；四份清单计数与首尾锚逐字不变 |

#### 零改动面

| 项 | 描述 |
|---|---|
| `scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` | 扫描面仍无逐名种类；`drift` 与 `relation.rs` 的两桶已改为 `apis ∪ types`（同一并集口径）；`ArchiDriftKind` 仍 8、`FixScope` 仍 9、`ArchiRelationDetail` 零新增字段 |
| `src-tauri/src/bindings/mod_test.rs` 的**清单面** | 无新增命令 / 无新增 DTO 类型 ⇒ 四份清单计数与首尾锚逐字不变；该文件唯一的非清单改动是 `ArchiRelation` 字段序断言随七字段（见「测试增量」，MUST NOT 当误改漏修） |

### 模块增量：模型声明目录缺席按 create 分叉（design-legacy-file-mode-takedown）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Core.Archi`（`packages/desktop/src-tauri/crates/core/archi/`） | 模型写回原语族的落点判据 | `check_target` 的「模型声明目录缺席」拒绝只在 `create == false` 时生效（`create = true` 放行，目录建出归写盘消费面）；`plan_*` 仍零文件系统写；零新元素、零新边（1 出 / 3 入沿用） |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `check_target` | 改判据（`edit/mod.rs` `check_target`） | `dir.is_dir()` 的拒绝仅在 `create == false` 时生效（`create = true` 放行）；`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 多段 FQN `ParentMissing` / 单段 FQN 省略 `file` 的 `TargetInvalid` 逐字不变 |
| `TargetPlan` | 可选加 `make_dir: bool`（或等价） | 告知写盘消费面「目标文件父目录缺席需建出」；plan 层仍零文件系统写 |
| doc 注释 / `EditErrorKind::TargetInvalid` 列举 | 改注释 | 「目录缺席」改「目录缺席且无 create」语义 |

### API: 受影响键（本相位不写 `.schema.json`）

| 项 | 变化 | 描述 |
|---|---|---|
| `EditErrorKind`（`$defs`） | 描述随动（下游登记相位） | `TargetInvalid` 的 description 现含「目录缺席」——语义收窄为「目录缺席且 `create = false`」；接口真值来自代码，本相位不写 `.schema.json` |
| `plan_element_upsert` | 行为变更 | 目录缺席 + `create = true` ⇒ `Ok`（`archi` 出口，未进契约 `properties` 键面） |
| `WriteOutcome` / `EditError` / `EditErrorKind` 值域 | 零变化 | 形状与 23 值面逐字不变（零新增变体） |

### 模块增量：邻域原语单点与七命令命令面（archi-detail-vs-relation-graph-data）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（归属元素） | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/graph.rs` / `mod.rs`（`Backend.Core.Archi`） | 邻域原语单点 | 新增 `subtree_slice(model, fqn)` / `subtree_rollup(model, fqn)`：子树 T、`internal` / `outgoing` / `incoming` 分桶、`RollupGroup` 组内 `apis` / `types` 并集去重字典序、`edges` 贡献叶子边（模型 `(from,to)` 序）、`description` 统一拼接（无 desc 头行仍在）；唯一实现 |
| `crates/core/archi/src/trace.rs`（`Backend.Core.Archi`） | `subtree` 换原语 | `subtree` 改走 `subtree_slice`；节点 ≤ 120 / 边 ≤ 240 上限与 `truncated` 留本层；三类边计数口径逐字不变 |
| `crates/core/archi/src/dto.rs`（`Backend.Core.Archi`） | 出线投影换面 | 新增 `ArchiModulePage` / `ArchiRollupGroup`（`specta::Type` + camelCase；`slice` / `rollup` 为嵌套内联形状）；`module_detail` 拆 `module_detail_from(loaded, …)` 两入口共用同一次 load；`topology_asset` 的 `out` / `in` 改读 `subtree_rollup` 组数；删 `ArchiRelationDetail`；`ArchiModuleDetail` 字段面零变化 |
| `crates/core/archi/src/resolve.rs`（`Backend.Core.Archi`） | 邻居走汇总组 | `ResolveNeighbors` 的 `dependsOn` / `dependedBy` 改由 `subtree_rollup` 产出；`MAX_NEIGHBORS = 20` 切组数；模块头 / `MAX_NEIGHBORS` doc / `resolve_element` doc 措辞改 rollup 语义 |
| `crates/core/archi/src/relation.rs` / `lib.rs`（`Backend.Core.Archi`） | 退役详情面 | 删 `relation_detail`；`lib.rs` 出口 `pub use relation::{edge_facts, relation_detail}` 只留 `edge_facts`；模块头 / `facts_at` doc 只余 `edge_facts`；`edge_facts` 本体零改动 |
| `crates/core/archi/src/api/naming.rs` / `drift/mod.rs`（`Backend.Core.Archi`） | 两消费面措辞 | 「两消费面：漂移对账与 relation_detail」→ 「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」 |
| `crates/core/archi/src/lib.i.rs`（`Backend.Core.Archi`） | 生成物（非手改） | `archi_contract generate` 重生：`ArchiModulePage` / `ArchiRollupGroup` 进场、`ArchiRelationDetail` 离场 |
| `src-tauri/src/commands/archi/mod.rs` / `src-tauri/src/commands/mod.rs`（`Backend.Shell`） | 命令面 | `archi_module` 出参换 `ArchiModulePage`（命令数不变）；删 `archi_relation` / `archi_relation_inner` 与 `all_commands!` 注册行；`archi_module_inner` 投影仍只调 `archi::dto` |
| `src-tauri/src/bindings/mod_test.rs`（`Backend.Shell`） | 清单守卫 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27（删 `ArchiRelationDetail`，按字典序增 `ArchiModulePage` / `ArchiRollupGroup`）；长度断言与序断言同批（以实测核对）。另见 `desktop-ipc-type-bindings` |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` + `Archi.md`（`Backend.Core.Archi` 契约资产） | 接口面 / 文档措辞 | `ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` 三处 description 与面地图「一跳邻居」措辞随实现相位同批；**本相位不写 `.schema.json`** |
| 本能力 `## Purpose` | 口径与标题同源 | 写「与七命令 IPC 契约」——标题、Purpose 同批体现命令数（`archi_relation` 退役） |

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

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

### 模块增量：每元素 TOML 模型与契约同目录伴生（archi-model-per-element-toml）

主基线既有行逐字沿用；本变更受影响模块如下：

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
