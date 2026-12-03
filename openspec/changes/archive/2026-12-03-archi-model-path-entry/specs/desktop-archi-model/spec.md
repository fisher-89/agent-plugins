# desktop-archi-model Specification（delta: archi-model-path-entry）

## Purpose

`kind` 收为三值、`path` 收敛为**元素的覆盖范围**、`entry` 收敛为**元素的唯一出入口**（三态），并把「范围」的关系写成不变式与判据。本 delta 只改字段语义与结构诊断：`path` 不再承担入口推导，`entry` 不再由语言约定猜出，`domain` 退役。

- **两个词各归一个能指**：`path` = 覆盖范围（多值、目录或文件）；`entry` = 唯一出入口（单值 + `"none"` + 未声明）。
- **判据只归属一个机制**：I4 / I7 / I8 是装载期停摆（结构化诊断），I1 / I2 / 存在判据是检查期 warn，I5 / I6 是 drift warn（归 `desktop-archi-drift`）。停摆的判据在装载期就断了，检查期永远见不到它们。
- **一处反转**：单文件根元素不再「MUST NOT 声明 `entry`」，而是 MUST 声明 `entry = <根文件自身>`（`entry` 必填之后，约定候选已不存在）。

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
gate = "strict"
summary = "认证与令牌签发"
metadata = { owner = "platform" }

[element."Backend.Core.Auth.Store"]
kind = "module"
path = ["./src/auth/store/"]

# 目录型壳的约定入口已不存在，显式 entry 是唯一写法（本仓显式 entry 的实例，数据纪律见 repo-archi-model）
[element."Backend.Shell"]
kind = "module"
path = ["./packages/desktop/src-tauri/src/"]
entry = "./packages/desktop/src-tauri/src/lib.rs"

# 无公共 API 的元素可声明入口文档（doc 零判据读者：declared 元素写了也不报）
[element."Backend.Tools.ExportBindings"]
kind = "package"
path = ["./packages/desktop/src-tauri/crates/tools/export-bindings/"]
api = "none"
entry = "./packages/desktop/src-tauri/crates/tools/export-bindings/src/main.rs"
doc = "./packages/desktop/src-tauri/crates/tools/export-bindings/README.md"

[[relation]]
from = "Backend.Core.Auth.Store"
to   = "Backend.Core.Auth"
desc = "复用错误类型"
apis = ["ErrorCode"]        # 选填：这条依赖实际用到 `to` 元素的哪几个代码导出名
```

- **键形裁决**：`element` 表的键 SHALL 为**带引号的完整 FQN 单键**（`[element."Backend.Core.Auth"]`），MUST NOT 用未引号点分形式（`[element.Backend.Core.Auth]`）声明层级——两种写法并存会使同一层级存在两种拼法、歧义不可判。层级 SHALL 由 **FQN 最长前缀**推导（`Backend.Core.Auth.Store` 的父亲是 `Backend.Core.Auth`），MUST NOT 由 TOML 表嵌套推导。
- **字段面封闭**：元素字段 SHALL 为标量 / 数组 / **表**三形态；`metadata` 的内联表（`metadata = { … }`）与其子表形态（`[element."X".metadata]`，写在已声明元素之后）**语义等价**——TOML 表语义，两种形态都读出同一 `metadata` 表、零诊断。元素身份只由表头键决定：两种形态都 MUST NOT 产出名为 `X.metadata` 的元素。子表形态若成为该 FQN 的**唯一**声明（元素表只有 `metadata`、缺必填的 `kind`）即 `missingField`，整份源全或无。**MUST NOT 再表述为「子表会被读成另一个元素」**——该因果不成立（行为锚：`parse/toml_test.rs` 的 `metadata子表与内联表等价` / `metadata子表成为唯一声明即缺kind`）。
- **关系条目字段面**：每条 `[[relation]]` SHALL 为四键——`from` / `to` 必填，`desc` / **`apis`** 可选；`apis` SHALL 为**字符串数组**（缺省空 = 不声明 API 粒度）。`deny_unknown_fields` 语义不变：`api = ["X"]`（单数拼错）报 `unknownField`，与元素表的 `api` 字段互不干扰。
- **`apis` 的值面四条（只许名字）**：① **只许名字**——逐项 MUST NOT 含空白、MUST NOT 含 `::`、MUST NOT 表达签名 / 参数 / 类型形状，即不得是「`config_path() -> PathBuf`」或「`scan::ImportFact`」一类形态；② **非空**——逐项 MUST NOT 为空串；③ **不重复**——同一关系的 `apis` 内同名重复即拒收（MUST NOT 静默去重，静默去重会让「写重了」与「写对了」不可辨）；④ **空数组拒收**——`apis = []` 与省略同义，显式空数组报 `invalidValue`（同 `doc = [..]` / `entry = [..]` 的「显式错形态直接拒收」先例）。四条违反一律 `invalidValue` + 位置，模型整体停摆。
- **`apis` 的取值域 = `to` 元素的代码导出名**：与扫描事实（`ImportFact.names` / `DependencyEdge.names`）同一名字空间，比对 SHALL **逐字符**（MUST NOT 大小写折叠、MUST NOT 驼峰归一——否则判定侧常驻第二处映射规则）。取值域 MUST NOT 收窄为「接口定义（`<叶段>.schema.json`）声明的 op / `$defs` 名」：接口声明面是留白面（前端元素的空 schema），收窄即不可用；也 MUST NOT 放宽为「协议正文」（见下条）。
- **`apis` 是开放值集，不进封闭词汇对拍**：与 `doc` / `entry` 同列——它的值域是任意代码标识符（开放集），不是封闭词汇；因此四组派生 `ALL` 常量与「消费面词汇集一致性对拍」的词表 MUST NOT 因本字段扩张，知识文本也只给纪律句、不给词表。
- **值域封闭**：`kind` 必填且 SHALL 为 `package` / `module` / `composite` **三值**之一（`package` = 一个包 / 最小编译单元；`module` = 模块；`composite` = 纯分层容器，可嵌套在任意类型之上）；`gate` 可选且 SHALL 为 `off` / `warn` / `strict` 三值之一（缺省 `off`）；**`api`** 可选且 SHALL 为 `declared` / `none` 二值之一（缺省 `declared`）；**`entry`** 可选且 SHALL 为**三态之一**（省略 = 未声明；`"none"` = 明说无入口；单个 repo 相对路径 = 有入口；MUST NOT 为数组——数组会让「一个入口只属于一个模块」这条约束不可表达）；`path` SHALL 为字符串数组（缺省空；基数随 `kind`，见下条）；**`doc`** 可选且 SHALL 为**单个**字符串（缺省 `null`，MUST NOT 为数组——数组会让「入口文档唯一」不可表达）；`summary` 可选字符串；`metadata` SHALL 为字符串→字符串的自由表（未知键忽略，非字符串值即 `invalidValue`）。**`docs` 已退役**：字段面 MUST NOT 含 `docs`，写了即 `unknownField`。**`domain` 已退役**：写了即 `invalidValue`（并列三合法值）。
- **`path` = 元素的覆盖范围**：语义为「这个元素持有 / 覆盖哪些代码」，MUST NOT 承担入口推导（入口只由 `entry` 给出）。条目形态为 repo 相对 POSIX；**以源扩展名结尾 ⇒ 文件型，否则目录型**（扩展名是型态判据，归一时 MUST NOT 去扩展名）。**本变更不新增任何解析期形态校验**（目录尾 `/` / `..` / 空段一类仍由消费面判）：`path` 是外部工作区也能写的开放字段，解析期收紧等于对外不兼容。
- **`path` 的基数是 `kind` 的属性**：`package` 是**一个包**（最小编译单元 / 独立依赖），`path` SHALL **至多 1 条**——0 条合法（纯容器，不对应任何目录），写 1 条即该包的**包根**目录；≥2 条 SHALL 报 `invalidValue`，诊断位置指向**第 2 条** `path` 的源码位置（比元素表头更准），message 点名「一个包至多一条包根目录（纯容器可留空）——多条 path 属 `module`」，模型经 `graph_view` **整图停摆**（既有全或无语义，MUST NOT 改成「跳过该元素」）。`module` 的 `path` 是**若干根的清单**，不设上界（目录型 / 单文件 / 多文件装配同形）；`composite` 的 `path` 选填且不设上界。本条只守 `package` 的上界，MUST NOT 顺手扩张出 `module ≥ 1` 的解析期校验——`module` / `package` 的「`path` ≥ 1 条」是漂移期 `noPath` 的 warn 判据（见 `desktop-archi-drift`），不是解析期停摆。
- **`entry` = 元素的唯一出入口（三态，本变更核心）**：语义为「本模块的实现入口文件」——**单值**、repo 相对 POSIX 路径（与 `path` 同口径，`./` 前缀由归一剥除、不参与身份）。三态与值面：

  | 态 | 写法 | 语义 | 判据 | 实体产出 |
  |---|---|---|---|---|
  | 未声明 | 省略 | 设计阶段 | `apiEntryMissing`（warn） | 零（`.i` / 入口级测试 / 架构-代码检查全不做） |
  | 明说无入口 | `entry = "none"` | 合法终态 | 零 finding | 零 |
  | 有入口 | `entry = "<repo 相对路径>"` | 正常 | 四条判据（见下） | 正常 |

  **值面（解析期，`invalidValue`）**：`entry` 为 `"none"` ∨（repo 相对 POSIX ∧ **以源文件扩展名结尾**：`rs` / `ts` / `tsx` / `js` / `jsx`）。`"none"` 是唯一非路径字面量；空串 / 无扩展名 / `..` 段 / 盘符 / 数组形态一律 `invalidValue`（并列三态与四扩展名）。**四条判据**：① **基准**（形态合法，warn：`EntryProblem::Malformed`）；② **落位** `entry ∈ path`（等于某条文件型，或落在某条目录型之下；违反 ⇒ **装载期停摆** `entryOutsidePath`）；③ **存在**（文件在盘，warn：`EntryProblem::NotOnDisk`——契约先行合法）；④ **唯一**（不与任何其他元素的 `entry` 同值；违反 ⇒ **装载期停摆** `duplicatePath`）。②④ 不再进 `EntryState`（停摆发生在装载期，检查期根本看不到那样的图），`EntryProblem` 因此恰两值。走显式字段而非 `metadata` 自由键的理由同 `api`：`entry = ["a"]`（数组）与 `entery`（拼错）必须能机械拒收。
- **存在判据按消费面而异**：检查面（判据、投影、`bootstrap`）要求文件在盘；**生成面（生成物渲染）信任声明、跳过在盘判据**——契约先行的新模块因此可获得生成物。两面共用同一条解析链（只读显式 `entry`），唯一差别是存在判据（见 `desktop-archi-api`）。
- **`doc` 是入口文档指针（显式字段，读者面为零）**：语义为「本模块的入口文档路径」——**单值**、repo 相对 POSIX 路径（`./` 前缀由归一剥除、不参与身份；无绝对前缀 / 无盘符 / 无 `..` / 无空段）。形态与纪律各一条：① **只有 `api = none` 的元素会写**（`declared` 的文档在派生落点）——该条是**约定而非机械判据**（写了不报、指不到不报）；② **值 MUST NOT 指向** `<archi_dir>/models/<分层目录…>/**` 与 `openspec/specs/**`（机械拒收：`invalidValue`）。**`doc` 零判据读者**：判据面 / 纳管面 / 路径派生面都不读它（指不到盘也不报），其值仅供 `archi_module` 投影与画布「入口文档」段呈现；本能力只定义字段与值域。走显式字段而非 `metadata` 的理由同 `api`：数组形态与拼错键必须能机械拒收。
- **三个指针都 MUST NOT 承载协议正文**：`entry` 是**位置**指针（文件在哪），`api` 是**状态**指针（有无公共 API），`doc` 是**入口文档**指针（读哪一份就懂这个模块）；三者都 MUST NOT 让模型开始携带签名 / 导出符号 / 接口定义。**单文件根元素（`views/welcome-view.tsx` 一类）MUST 声明 `entry = <根文件自身>`**（本变更反转：约定候选删除后，「根文件自身」不再能自动推出；`entry` 三态里「未声明」是设计阶段而非风格选择）。**目录型根同样 MUST 显式声明入口**（`<root>/index.ts(x)` / `<root>/src/lib.rs` 一类约定默认已不存在）；**契约先行时新模块可预声明尚未落盘的入口**，这是「存在判据按消费面而异」的**显式例外**（见 `desktop-archi-api`）。
- **协议正文不经模型**（知情边界，防误加字段）：元素上 MUST NOT 出现接口 / 导出符号 / 签名一类协议**正文**字段——唯一允许的协议相关字段是上述三个指针（`api` / `entry` / `doc`）。原边界要求的两个问题：**契约权威在哪**——接口在 `<archi_models_dir>/<分层目录…>/<叶段>.schema.json`（理由在同目录 `<叶段>.md`，见 `desktop-archi-api`），模型只存状态指针；**两套提取器怎么对齐**——不提两套：单一 schema + 单一生成器，`scan/rust.rs` / `scan/ts.rs` 是既有取数器（非权威），只供一次性 bootstrap。模型内再存一份协议正文必然漂移，该做法仍被否决；重提须独立变更。
- **关系 `apis` 不属协议正文（边界区分）**：上条禁令的对象是**元素**上的正文，理由是「存一份正文必然漂移」。`relation.apis` 在四个维度上都与之可分——① **位置**：在关系上（**消费方**的依赖选择），不是元素上（提供方的自我描述）；② **内容**：只有名字，没有签名 / 类型形状 / 接口定义；③ **权威**：名字的权威仍在代码导出集与契约 fence，模型只回答「这条依赖选了哪几个」；④ **抗漂移**：每次检查与扫描事实机械对差（两桶见 `desktop-archi-drift`），错名不会静默。因此**元素**上的正文禁令逐字保留，关系上的**名字清单**被本条显式授权；把签名 / 类型形状 / `::` 限定路径写进 `apis` 仍按上条拒收。
- 新元素缺省 `gate = "off"`（ratchet：存量全 `off`，想收紧的模块逐个改 `strict`，一个 change 收紧一块）。

#### Scenario: 三值 kind 与三值 gate 解析成功

- **WHEN** 以合法模型（含 `package` / `module` / `composite` 三类元素与 `off` / `warn` / `strict` 三档 `gate`，其中至少一个元素省略 `gate`）
- **THEN** 解析成功；省略 `gate` 的元素取 `off`；每个元素的 `path` 缺省为空数组、`metadata` 缺省为空表、`entry` 与 `doc` 缺省为 `null`

#### Scenario: 非法 kind 与非法 gate 被拒并列全合法值

- **WHEN** 模型写 `kind = "pakage"`、`kind = "domain"` 或 `gate = "stirct"`
- **THEN** 解析返回 `invalidValue` 诊断，`message` 含 parser 原文（`line` / `column` / 源码片段 / `^^^^` 指示）并**列出全部合法值**（`package` / `module` / `composite` 或 `off` / `warn` / `strict`），模型整体判定为停摆态

#### Scenario: metadata 子表与内联表等价

- **WHEN** 两份模型只在 metadata 形态上不同：一份写内联表 `metadata = { owner = "platform", tier = "core" }`，另一份在带 `kind` 的 `[element."Backend.Core.Auth"]` 之后写子表 `[element."Backend.Core.Auth".metadata]` + 同两项
- **THEN** 两份都解析成功、零诊断；`Backend.Core.Auth` 的 `metadata` 键值逐项相同；元素集里 MUST NOT 出现名为 `Backend.Core.Auth.metadata` 的元素

#### Scenario: metadata 子表成为唯一声明即缺 kind

- **WHEN** 某 FQN 只以子表形态出现（`[element."Backend.Core.Auth".metadata]`，没有带 `kind` 的 `[element."Backend.Core.Auth"]`）
- **THEN** 报 `missingField`（该 FQN 缺 `kind`），整份源全或无——MUST NOT 静默产出半个模型，MUST NOT 把该表读成另一个元素

#### Scenario: 未引号点分形式被拒

- **WHEN** 模型以 `[element.Backend.Core.Auth]`（未引号点分）声明层级
- **THEN** 报 `unknownField`：文案点名非法子键 `Auth`（不在 `RawElement` 字段面内），整份源解析失败、不产出任何元素；MUST NOT 与 `[element."Backend.Core.Auth"]` 合并为同一元素

#### Scenario: package 两条 path 被拒且整图停摆

- **WHEN** 某 `kind = "package"` 元素写两条 `path`（`path = ["./a/", "./b/"]`）
- **THEN** 解析返回一条 `invalidValue`，位置命中**第 2 条** `path` 所在行，message 含「至多一条包根」与合法形态提示；此后 `graph_view` 返回 `elements = []` / `relations = []`（整图停摆），MUST NOT 只丢该元素、MUST NOT 保留其余元素

#### Scenario: package 零条 path 与其余 kind 的多条 path 合法

- **WHEN** 解析一份模型：`package` 元素省略 `path`（纯容器），`module` 元素写 5 条 `path`（多根清单），`composite` 元素写 2 条 `path`
- **THEN** 三者全部解析成功、零诊断；`package` 的 `path` 为空数组——判据只在 `package` 的**上界**上成立，`module` / `composite` 的基数 MUST NOT 被解析期校验

#### Scenario: 未知字段与元数据未知键的两侧口径

- **WHEN** 元素表写 `gatte = "strict"`，同时 `metadata` 内写 `{ unknownKey = "x" }`
- **THEN** `gatte` 被拒（`unknownField` + 位置）；`metadata.unknownKey` 被接受（元数据可自由演进）——两侧严格性不同且各自可辨

#### Scenario: docs 退役与 doc 单值三态

- **WHEN** 分别解析四份模型：一份写 `docs = ["./README.md"]`、一份省略 `doc`、一份写 `doc = "./README.md"`、一份写 `doc = ["./a.md", "./b.md"]`
- **THEN** 第一份报 `unknownField`（`docs` 已出白名单，模型停摆）；第二份 `doc = null`（字段不省略）；第三份原样读出该字符串（`doc` 零判据读者：写了不报、指不到不报）；第四份报 `invalidValue`（`doc` 是单值，数组形态直接拒收，MUST NOT 静默取首条）

#### Scenario: api 状态二值与缺省

- **WHEN** 解析三份模型：一份省略 `api`、一份显式 `api = "declared"`、一份 `api = "none"`
- **THEN** 三者均解析成功；省略者取缺省 `declared`；`api = "none"` 原样读出 `none`；三者 `kind` / `gate` / `path` 语义零变化

#### Scenario: api 拼写错被拒且列全合法值

- **WHEN** 元素表写 `api = "non"`，对照写 `metadata = { api = "non" }`
- **THEN** 前者报 `invalidValue`（位置 + 列出 `declared` / `none` 两值）；后者被接受且该元素的 `api` 仍为缺省 `declared`（元数据可自由演进）——两侧口径不同且各自可辨

#### Scenario: entry 三态可解析且值面四类拒收

- **WHEN** 解析六份模型：① 省略 `entry`；② 写 `entry = "none"`；③ 对目录型壳 `Backend.Shell` 写 `entry = "./packages/desktop/src-tauri/src/lib.rs"`；④ 一个新模块预声明 `entry` 而其文件尚未落盘；⑤ 写 `entry = "a"`（无扩展名）；⑥ 分别写 `entry = ["./a.rs"]` / `entry = "../x.rs"` / `entry = ""`
- **THEN** ①②③④ 解析成功：① 投影 `null`（未声明态）、② 逐字读出 `"none"`、③ 逐字读出该路径、④ 逐字保留；⑤ 与 ⑥ 各报 `invalidValue`（文案并列三态与四扩展名，MUST NOT 静默取首条、MUST NOT 把 `"none"` 当路径）

#### Scenario: 单文件根元素声明入口（本变更反转）

- **WHEN** 解析一个 `kind = "module"`、`path = ["./packages/desktop/src/views/welcome-view.tsx"]` 的元素，其 `entry = "./packages/desktop/src/views/welcome-view.tsx"`
- **THEN** 解析成功、零诊断；`entry` 与文件型 `path` 逐字相等即满足落位判据（②）；MUST NOT 再按「单文件根元素声明 `entry` 即冗余」拒收

#### Scenario: 关系四键解析与缺省

- **WHEN** 解析三份模型：一份 `[[relation]]` 省略 `apis`、一份写 `apis = ["AgentInput", "SessionPanel"]`、一份写 `apis = ["SessionPanel", "AgentInput"]`
- **THEN** 三者均解析成功；第一份该关系 `apis = []`（字段不省略、语义为「未声明 API 粒度」）；第二 / 第三份逐字读出各自两项（**顺序不参与身份**：值与集合语义等价，比对前统一去重 + 字典序）

#### Scenario: apis 形状五类拒收

- **WHEN** 分别写 `apis = ["config_path() -> PathBuf"]`（签名）、`apis = ["scan::ImportFact"]`（含 `::`）、`apis = [""]`（空串）、`apis = ["A", "A"]`（同名重复）、`apis = []`（显式空数组）
- **THEN** 五者各报一条 `invalidValue`（带位置；文案点名「只写名字 / 无空白 / 无 `::` / 不重复 / 空数组与省略同义」），模型整体停摆；MUST NOT 静默截断、MUST NOT 静默去重、MUST NOT 把空数组当省略接受

#### Scenario: 元素上的协议正文仍被拒而关系上的名字清单被接受

- **WHEN** 元素表写 `exports = ["parse"]`（元素级正文类字段），对照在同一模型的某条 `[[relation]]` 上写 `apis = ["parse"]`
- **THEN** 前者报 `unknownField`（元素字段面仍是八项白名单，协议正文禁令逐字有效）；后者解析成功——两处的口径差异即本条的存在理由（位置在关系、内容只有名字，权威仍在代码导出面）

#### Scenario: 模型不含协议正文

- **WHEN** 审查任一模型文件的元素字段面
- **THEN** 元素字段只有 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 八项（`docs` 零命中）；任何签名 / 导出符号 / 接口定义写在 `<archi_models_dir>/<分层目录…>/<叶段>.schema.json`（理由在同目录 `<叶段>.md`）而非模型内

### Requirement: 多文件聚合与声明定位

解析层 SHALL 聚合 `<archi_dir>/graph/model/` 下的**一级** `*.toml`（不递归），按文件名**字典序**读取并合并为一个 `Model`。每个元素与每条关系 SHALL 携带声明位置：

- `modelFile` = 声明所在文件的 **repo 相对路径**（`/` 分隔）；
- `modelLine` = 元素表头键所在行（1 起始）或关系条目 `from` 键所在行。

位置 SHALL 取自 `toml` + serde 反序列化同时产出的 span（`span` → 行列换算），MUST NOT 以再扫文本、模糊匹配或二次 grep 反推。关系级 span SHALL 保留可选位（`Option<SourceSpan>`），当前只消费行号、不消费列区间。

- **收面判据 SHALL 恰为「一级文件 + `.toml` 后缀」两条**（`read_dir` 逐条 `is_file()` + 后缀匹配，MUST NOT 递归、MUST NOT 按目录名或文件名前缀（`NN-`）白名单筛）：模型声明目录 `graph/model/` 只住模型文件，契约资产在另一目录 `models/<分层目录…>/`（`*.md` / `*.schema.json`），两者按目录分家，互不进对方收面。收面 MUST NOT 因同目录多出住户而扩张或收窄；`models/` 一级出现 `.toml` MUST NOT 被当模型解析（反向判据在案）。
- **`graph/` 目录里只剩 `model/` 一份解**：`graph/model/` 的 `.toml` 收面与 `graph/` 一级的任何文件无关；`graph/` 一级出现非 `model/` 的文件（例如历史残留的 `INDEX.toml`）MUST NOT 影响模型聚合、MUST NOT 被本节赋予语义——模型面不读它。**本变更 MUST NOT 为任何「`graph/` 一级文件」开字段白名单或兼容分支**。

**跨文件重复 FQN**：同一 FQN 在一个文件内重复声明由 TOML map 语义天然拒绝；**跨文件**重复 SHALL 由聚合层自实现检出，诊断 `kind = duplicateElement`，`file` / `line` SHALL 指向**后出现**的那条声明（字典序靠后的文件内位置）。聚合层 MUST NOT 静默取其一。

`graph/model/` 目录缺席或为空 SHALL 解析为**空模型**（零元素零关系零诊断），MUST NOT 报错——空模型是冷启动的合法起点。目录存在而其一级零 `*.toml` SHALL 按同一口径解析为空模型：零诊断、零元素，MUST NOT 因「目录非空」判为异常；`models/`（契约资产目录）下的 `.toml` MUST NOT 进入收面。

#### Scenario: 多文件字典序聚合

- **WHEN** `graph/model/` 内含 `02-auth.toml` 与 `01-core.toml`（各声明不同元素，`02` 引用 `01` 的元素）
- **THEN** 聚合结果含两文件的全部元素与关系，字典序决定聚合次序（`01` 先于 `02`），跨文件 `unknownReference` 不误报；每条元素 / 关系的 `modelFile` 指向各自文件

#### Scenario: 声明行号可点击

- **WHEN** 查询任一元素的 `modelFile` + `modelLine`
- **THEN** 该文件该行为 `[element."<fqn>"]` 表头；查询任一关系的 `modelLine` 为该 `[[relation]]` 条目 `from` 键所在行

#### Scenario: 跨文件重复 FQN 被拒

- **WHEN** `01-core.toml` 与 `03-billing.toml` 都声明 `[element."Backend.Core.Auth"]`
- **THEN** 聚合返回 `duplicateElement` 诊断，`file` 为字典序靠后的那个文件、`line` 为其中的声明行；模型判定为停摆态，MUST NOT 静默保留任一份

#### Scenario: 同文件重复 key 由 parser 拒绝

- **WHEN** 单文件内重复声明 `[element."Backend.Core.Auth"]`
- **THEN** TOML 层直接拒绝（`duplicate key` + 位置 + 指向冲突 key 的 `^^^`），诊断映射为 `duplicateElement`，无需聚合层介入

#### Scenario: 空模型合法

- **WHEN** `<archi_dir>/graph/model/` 不存在或为空目录
- **THEN** 返回空模型（零元素 / 零关系 / 零诊断），画布呈现空态而非停摆态，冷启动可继续

#### Scenario: 模型声明目录与契约资产目录分家零干扰

- **WHEN** `<archi_dir>/graph/model/` 一级为六个 `NN-<域>.toml`，`<archi_dir>/models/` 另有分层目录 `Backend/Core/<叶段>.md`、`Backend/Core/<叶段>.schema.json` 与 `Frontend/Components/Agent/<叶段>.md` 三级子目录，跑一次解析
- **THEN** 元素 / 关系计数与只放六个 toml 时逐字相同、`diagnostics` 空、`modelFile` 仍指向 `graph/model/` 的六个文件；删掉全部六个 toml 后（契约目录保留）解析为空模型且零诊断；反向在 `models/` 一级放一份合法 `.toml` 亦 MUST NOT 进模型收面——两例 MUST NOT 出现「把契约目录里的文件当模型」或「因另一目录存在而报错」

#### Scenario: graph 一级残留文件不进模型面

- **WHEN** `<archi_dir>/graph/` 一级除 `model/` 外还存在一个历史 `INDEX.toml`
- **THEN** 模型聚合的元素 / 关系 / 诊断与「该文件不存在」时逐字相同；`modelFile` 不指向它；MUST NOT 因它存在而报错或停摆

### Requirement: 消费面词汇集一致性对拍

三个消费面（进程内诊断集、`archi_module` 工具响应、IPC DTO）SHALL 对同一份模型语料覆盖**相同的词汇集**。需全覆盖的封闭词汇：

```
element kind   package / module / composite
gate 档        off / warn / strict
api 状态       declared / none
结构诊断       syntaxError / missingField / invalidValue / unknownField /
               duplicateElement / cycle / dependsOnAncestor /
               unknownReference / orphanHierarchy / entryOutsidePath / duplicatePath
边标记         none / unfulfilled / crossKind / exempt
节点标记       none / unfulfilled
```

对拍 SHALL 以一份**含全部词汇**的模型语料驱动三面投影，断言三面的词汇集相等；新增或删除任一词汇而语料 / 投影未同步时对拍 MUST 变红（防「新增一个诊断类型、UI 静默不显示」）。对拍 SHALL 为机械测试（形态沿用 `src/views/changes/flow/run-state.test.ts` 的全词汇出图先例）。

- **词汇组数与历史删除**：「文档诊断 `docNotFound`」一行已随 `docs` 三源退役删除——词汇组数由七组减为六组。谓词不同源：契约判据面另有 `ArchiApiFindingKind`（**十一值**）与 `ArchiApiFinding.category`（开放值集），其词汇对拍归 `desktop-archi-api-check`，MUST NOT 与模型面五组混装进本对拍。
- **`ALL` 全量常量为唯一派生源**：`element kind` / `gate` 档 / **`api` 状态** / 结构诊断四类封闭词汇 SHALL 各自提供全量常量（`ElementKind::ALL`（**三值**，本变更删 `Domain`）/ `GateTier::ALL` / **`ApiStatus::ALL`** / `DiagnosticKind::ALL`（**十一值**，本变更 +`entryOutsidePath` / `duplicatePath`）），且 SHALL 与各自的线格式词函数（`as_str`）逐值对拍。上述常量是**对拍源**：架构会话知识文本（见 `desktop-archi-agent`「架构会话的系统知识注入」）的呈现源是 `archi-knowledge.md`——`kind` 由「元素类型」语义 bullet 承载（**三值**），`gate` / `api` 由「字段纪律」各一行承载，测试遍历 `ALL` / `default()` 与 md **同序相等**对拍；结构诊断全量词表不进知识文本。产品源码 MUST NOT 另手抄词表。
- **知识文本的收窄射程**：架构会话知识文本只对 `kind` / `gate` / `api` 承担呈现（值 + 语义 + 缺省档），**不是**结构诊断词的词汇消费面；新增 `gate` / `api` 值而 md 未同步、或 md 多出 `ALL` 之外的值 / 改序时，md ↔ `ALL` 对拍 MUST 变红。
- **`doc` / `entry` 不进词汇对拍**：两者的值域是任意 repo 相对路径（开放集），不是封闭词汇；知识文本只给纪律句，不给词表。`entry` 的三态是**语义**（未声明 / `"none"` / 有值），不是三个封闭词——MUST NOT 把它做成第四个 `ALL` 常量。

可选字段的**线形态**（缺字段 vs `null`）不在本对拍射程内；本对拍只锚定词汇集。

#### Scenario: 语料含全词汇

- **WHEN** 检查对拍语料
- **THEN** 上述每一词汇至少各一条在场（`kind` 三类元素、`gate` 三档、`api` 状态两值、**十一类**结构诊断各一坏点、边标记四值、节点标记两值）；语料 MUST NOT 再含「文档诊断」条目；`domain` 零命中

#### Scenario: 三面（诊断 / 工具 / IPC）词汇集相等

- **WHEN** 同一语料分别经进程内诊断集、`archi_module` 响应与 IPC DTO 投影
- **THEN** 三面枚举出的词汇集完全相等；任一面的缺失项使测试失败并点名缺失词汇

#### Scenario: 新增词汇未同步即红

- **WHEN** 代码新增一个诊断类型或标记值而语料 / 对拍未同步
- **THEN** 对拍失败（词汇集不等），MUST NOT 静默通过

#### Scenario: 知识文本只承载字段值域与可执行词

- **WHEN** 取架构会话知识文本（`source = "archi"` 的 `preamble` 内容）并检查其中的封闭词汇
- **THEN** 含 `kind` **三值**语义（bullet 逐值）、`gate` 三值与缺省档、`api` 两值与缺省档；结构诊断全量词表**不得出现**（`syntaxError` / `missingField` / `invalidValue` / `unknownField` / `duplicateElement` / `cycle` / `unknownReference` 零命中），只允许 `orphanHierarchy` / `dependsOnAncestor` 两个可执行词在散文里；`domain` / `INDEX.toml` 零命中

#### Scenario: ALL 与线格式词逐值对拍

- **WHEN** 遍历 `ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` / `DiagnosticKind::ALL`
- **THEN** 每一项的 `as_str` 产出唯一且与语料词一致；`ElementKind::ALL` 恰 3、`DiagnosticKind::ALL` 恰 11；新增变体未补入对应 `ALL`（长度断言）时测试红

#### Scenario: api 状态词汇三面在场

- **WHEN** 检查对拍语料与三面投影（进程内诊断集 / `archi_module` 响应 / IPC DTO）
- **THEN** 三面均含 `declared` 与 `none` 两词；删掉 `ApiStatus::ALL` 的一项而 md 仍写该词时，md ↔ `ALL` 对拍红

#### Scenario: 五组词汇与契约判据词汇互不混装

- **WHEN** 审查模型面五组词汇与契约判据面词汇（`ArchiApiFindingKind` 十一值 / `category` 七值）的对拍落点
- **THEN** 前者在 `desktop-archi-model` 的三面词汇对拍内（`vocabulary_test.rs`），后者在 `desktop-archi-api-check` 的词汇对拍内；两处 MUST NOT 互相引用对方的 `ALL`，`WarningKind` 在两处都不出现

### Requirement: 写面反馈判据（六条 warnings 与降噪不变式）

`archi::edit` SHALL 在写回成功后给出一组**已落盘、未阻断**的事实（下称 warnings），供写工具转述。这组事实 MUST NOT 引入新判据、新词汇或新档位——它只是把既有判据面的词在写面重述一次：

| # | 条件（零成本事实：写工具已持有的字段值 + `Path::exists`） | kind（既有词，取自 `as_str`） | severity | message 尾句 |
|---|---|---|---|---|
| 1 | `package` / `module` 且 `path` 空 | `ArchiDriftKind::NoPath` | warn | 纯分组容器请改 `composite` |
| 2 | 某条 `path` 不在盘 | `ArchiDriftKind::PathNotFound` | warn | 先行声明可忽略 |
| 3 | `created = true` 且派生 `<叶段>.md` 不在盘（与 `api` 无关） | `ArchiApiFindingKind::DocMissing` | warn | 新建元素待补文档：理由写 `.md`、接口写 `.schema.json`（`bootstrap` 取双草稿） |
| 4 | `api = none` 但 `<叶段>.schema.json` 已在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 删该 schema 或改 `declared` |
| 5 | `action = delete` 成功且 `<叶段>.schema.json` 仍在盘 | `ArchiApiFindingKind::ApiUnexpected` | warn | 一并清理（否则无人看管） |
| 6 | 本元素的某条 `path` 与**另一元素**的某条 `path` 归一后同根，**或**本元素的 `entry` 与另一元素的 `entry` 同值（归一与分组归 `api::paths::duplicate_root` 单点） | **`DiagnosticKind::DuplicatePath`**（本变更换词） | warn | 两个元素不得声明同一条 `path` / 同一个入口——重复会让双方都拿不到生成物或入口；改模型，不要改实现 |

- **第 6 条的 `kind` 换词（本变更）**：`ArchiDriftKind::AmbiguousOwner` 已退役（同根 / 同入口搬装载期 `duplicatePath`），写面 MUST 取 `DiagnosticKind::DuplicatePath.as_str()`——**同一条判据在写面与装载期共用一个诊断词**，不得另造字符串。条件是「同根 ∨ 同入口」两条：一次写回既可能制造重复的根，也可能制造重复的入口，两处都要提示。
- **三条 `doc` 事实已删除**（逐字保留）：写面 MUST NOT 读 `doc`（它的任何取值都不产 warning）。
- **判据单源**：`kind` 字面量 SHALL 取自 `ArchiDriftKind::as_str` / `ArchiApiFindingKind::as_str` / **`DiagnosticKind::as_str`**（MUST NOT 在写面新写字面量）；`severity` SHALL 取自 `crate::drift::report::severity(kind, element_has_code)` 单点（drift 侧两值恒 `warn`）；路径 SHALL 经单点函数派生——文档走 `api::paths::contract_path`、接口走 `api::paths::schema_path`（MUST NOT 在写面拼路径）。
- **第 6 条的事实来源：`&Model`**：`upsert_warnings` SHALL 收一个 `model: &Model` 参数，取值来自调用方**已装载**的那一份（`plan_element_upsert` 早已持 `&Model`）——MUST NOT 因此在写面新增一次读盘，MUST NOT 构造元素表副本，MUST NOT 引入 `drift::check`。判据本体 SHALL 复用 `api::paths::duplicate_root`（`pub(crate)`、入参泛化到「FQN + `path` 列表」，归一复用 `checked_root`）——**MUST NOT 在写面另写一份归一或前缀比较**。
- **写面只提示不阻断是设计选择**：写面 `load_model` 的结构诊断前置只查 **parser 诊断**（`parse_dir`），不查图诊断（`graph.diagnostics` 需要建图）——因此一次写回仍可能造出「装载期会停摆」的模型。第 6 条正是这条路的事实来源：写面给同一诊断词的即时提示，下一次装载 / 生成 / 门禁会停摆。**MUST NOT 把写面档位读成报告档位的投影**（`duplicatePath` 在报告面是 `model.structuralErrors`，不是漂移条目）。
- **零 drift 调用**：warnings 的推导 MUST NOT 调 `drift::check`（含 scan），MUST NOT 读 parser 之外的第二套模型；事实面只有三类：已持有的字段值、`Path::exists`、该模型内其他元素的 `path` / `entry`。
- **降噪不变式**：`action = upsert` 时，warnings 的 kind 集合 SHALL ⊆ 由 `changed` 诱发的 kind 集合（`created = true` 视为全字段变化）——`noPath` / `pathNotFound` / `duplicatePath` 只由 `path`（或 `kind` / `entry`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由 `created` 诱发；**只改 `summary` / `gate` / `metadata` / `doc` ⇒ warnings 恒空**。`action = delete` 时仅允许第 5 条。第 6 条的诱发面 MUST NOT 另立开关：与其他两条路径类判据同族，共用 `path_induced`（`entry` 变动并入该族）。
- **不改判据面**：这六条 MUST NOT 进入 `ArchiDriftReport`（不进 `errors` / `warnings` / `apiFindings`、不影响 `status` / `passed`），MUST NOT 让 `ArchiApiFindingKind` / `ArchiDriftKind` 扩张（词汇组仍是十一值 / **八值**）；`DiagnosticKind` 的两新值是**装载期**词汇，写面只是借用同一个词。

#### Scenario: 六条逐条可绿

- **WHEN** 分别构造 ① `package` 空 `path` ② `path` 指向不存在目录 ③ `created = true` 且派生 md 不在盘 ④ `api = none` 但 schema 在盘 ⑤ 删除元素后 schema 仍在盘 ⑥ 本元素 `path` 与另一元素归一后同根（`./src/aa/` 与 `src/aa`）
- **THEN** 六种情形各产一条对应 kind 的 warning，severity 均为 `warn`；`kind` 字面量与 `ArchiDriftKind` / `ArchiApiFindingKind` / `DiagnosticKind` 的 `as_str` 逐字相等；`DocNotFound` 零出现

#### Scenario: 第 6 条的同根与同入口

- **WHEN** ① 把 `A` 的 `path` 写成与 `B` 同根；② 把子元素的 `entry` 写成与父元素相同的文件；③ 写一个 `path` 与他人均不相同的元素；④ 只改 `A` 的 `summary`
- **THEN** ① 与 ② 各产一条 `duplicatePath`（`warn`，message 分指「重复的根」/「重复的入口」并点名两侧 FQN）；③ 零条；④ 零条（非 `path` / `entry` 变动不诱发）

#### Scenario: 写面 warn 与装载期停摆的分叉

- **WHEN** 同一模型（含一处重复根）分别取 `archi_element` 响应的 `warnings[]` 与 `archi_graph` / `archi_drift` 的读数
- **THEN** 前者含一条 `duplicatePath` / `severity = "warn"`；后者 `diagnostics` 含同 kind、`elements` / `relations` 清空；两侧独立产出、互不引用；写面不因装载期停摆而改变档位

#### Scenario: doc 零诱发

- **WHEN** 对同一元素只改 `doc`（写值 / 清键 / 指向不存在文件三种）
- **THEN** 三次 upsert 的 `warnings` 均为 `[]`（`doc` 零判据读者）；`changed = ["doc"]`

#### Scenario: 降噪不变式可断言

- **WHEN** 对同一元素分别只改 `summary`、只改 `gate`、只改 `metadata`，再改 `path`
- **THEN** 前三次 warnings 均为空；第四次含 `path` 诱发的条目；任意一次 upsert 的 warnings kind 集合都不超出 `changed` 诱发集合（`created` 情形除外）

#### Scenario: 判据面零变化

- **WHEN** 对同一模型分别取写工具响应的 warnings 与 `archi_drift` 报告
- **THEN** 报告的 `status` / `passed` / `apiFindings` / `warnings` 不因写面 warnings 变化；`ArchiApiFindingKind::ALL` 为**十一值**、`ArchiDriftKind::ALL` 为**八值**、`DiagnosticKind::ALL` 为**十一值**；源码中 `edit/` 目录零 `drift::check` 引用

## REMOVED Requirements

### Requirement: 结构诊断九类分工与不 panic 纪律

**Reason**: 结构诊断由九类扩为**十一类**——新增 `entryOutsidePath`（I4：`entry` 落在 `path` 之外）与 `duplicatePath`（I7 + I8：两个元素对同一归一路径 / 同一入口各自声称真值）。两者是「归属无可用真值」的模型自相矛盾，必须停摆；原九类清单与「四类自实现」的计数已不成立，标题含计数，故整条换面。

**Migration**: `graph.rs::diagnostics()` 的自实现组由四类扩为六类（顺序：孤儿层级 → 成环 → 依赖祖先 → 未定义引用 → `entryOutsidePath` → `duplicatePath`），各带 `file` + `line`；`DiagnosticKind::ALL` 九值 → 十一值（两新值末位追加）；`dto` 的 IPC 联合与三面词汇对拍随动。装载期停摆后，检查期不再需要 `EntryProblem::OutsidePath` / `Duplicated` 两值（见 `desktop-archi-api`）。

## ADDED Requirements

### Requirement: 结构诊断十一类分工与不 panic 纪律

模型诊断 SHALL 为结构化值（`kind` + `message` + `file` + `line` + 可选 `column`），按来源分两组：

```
parser / serde 免费（文案与 caret 不由本项目撰写）
├── syntaxError       漏引号 / 漏闭合 ] / 非法 TOML
├── missingField      缺 kind
├── invalidValue      kind / gate / entry 非法值（列出全部合法值）
├── unknownField      gatte 之类拼错的键
└── duplicateElement  同文件内重复 key（+ 跨文件重复由聚合层补上）

archi 自实现（图规则）
├── cycle             成环（SCC 输出环路径）
├── dependsOnAncestor 元素依赖自己的祖先
├── unknownReference  关系引用不存在的元素
├── orphanHierarchy   子元素声明了而祖先未声明（层级取自 FQN 前缀的必然后果）
├── entryOutsidePath  entry 不在该元素 path 的覆盖范围内（I4）
└── duplicatePath     同一归一路径 / 同一入口被两个元素声明（I7 + I8）
```

- **免费组 MUST NOT 自研**：五类诊断的文案、`line` / `column`、源码片段与 caret 指示 SHALL 原样沿用 parser 输出（自写只会更差且是纯工量浪费）。`invalidValue` 的射程在本变更扩用一次（`entry` 值面），**零新变体**。
- **自实现组 MUST 带可定位信息**：六类 SHALL 各给出 `file` + `line`（`cycle` 另 SHALL 在 `message` 内列出环上的 FQN 路径；`unknownReference` 另 SHALL 指明引用方与被引用的缺失 FQN；`entryOutsidePath` 另 SHALL 点名越界目标；`duplicatePath` 另 SHALL 点名双方 FQN 与重复的登记值）。
- **`duplicatePath` 承载两类对象、message MUST 分指**：重复的 `path`（归一后同根）与重复的 `entry`（同值入口）共用同一 `kind`（同一类自相矛盾，词汇 +2 而非 +3）；message SHALL 以「重复的根」/「重复的入口」分指对象，MUST NOT 只写通用「重复」。判据本体 SHALL 复用 `api::paths::normalize_root` / `checked_root` 的同一归一（MUST NOT 在 `graph.rs` 另写一份 trim / 前缀比较）。
- **判定完整覆盖**：`orphanHierarchy` SHALL 在祖先 FQN 无对应元素声明时触发（隐式祖先 MUST NOT 被自动创建——「声明必须显式存在」是本能力的立身前提）。
- **绝不 panic**：解析 / 校验全过程 MUST NOT `panic` / `unwrap` 于输入数据（生产路径）；坏模型的表现恒为「返回诊断 + 停摆态」。
- **单次加载单次诊断**：一次读取 SHALL 返回全部诊断（不做首个错误短路），使错误面板一次列全。

#### Scenario: 环被检出并给出路径

- **WHEN** 模型声明 `App.A -> App.B` 与 `App.B -> App.A`
- **THEN** 返回 `cycle` 诊断，`message` 含环上 FQN 路径（`App.A -> App.B -> App.A` 形态）与声明位置

#### Scenario: 依赖祖先被检出

- **WHEN** `Backend.Core.Auth.Store` 依赖自己的祖先 `Backend.Core.Auth`（`from = "Backend.Core.Auth.Store"`、`to = "Backend.Core.Auth"`）
- **THEN** 返回 `dependsOnAncestor` 诊断并指明元素与祖先

#### Scenario: 未定义引用被检出

- **WHEN** 模型声明 `from = "Backend.Core.Auth.Store"`、`to = "Backend.Core.Auth.Shared"` 而无 `[element."Backend.Core.Auth.Shared"]`
- **THEN** 返回 `unknownReference` 诊断，指明引用方 `Backend.Core.Auth.Store` 与缺失目标 `Backend.Core.Auth.Shared`

#### Scenario: 孤儿层级被检出

- **WHEN** 模型只声明 `[element."Backend.Core.Auth.Store"]` 而无 `Backend` / `Backend.Core` / `Backend.Core.Auth` 声明
- **THEN** 返回 `orphanHierarchy` 诊断（`file` / `line` 指向该声明），MUST NOT 自动补建隐式祖先节点

#### Scenario: entry 越界被停摆且点名越界目标

- **WHEN** 元素 `path = ["./src/auth/"]` 而 `entry = "./src/billing/lib.rs"`
- **THEN** 返回 `entryOutsidePath` 诊断（`file` / `line` 指向该元素），`message` 点名越界入口与它未落入的 `path` 集合；`graph_view` 的 `elements` / `relations` 清空（整图停摆）

#### Scenario: 重复根与重复入口各一条且 message 分指对象

- **WHEN** ① 两个元素都声明 `path = ["./src/shared/"]`；② 父元素 `path = ["./a/"]` 与子元素 `path = ["./a/x.rs"]` 都声明 `entry = "./a/x.rs"`
- **THEN** ① 返回 `duplicatePath`，`message` 含「重复的根」并点名双方 FQN 与归一路径；② 返回 `duplicatePath`，`message` 含「重复的入口」并点名双方 FQN 与入口值；两例均使模型停摆，MUST NOT 任选其一

#### Scenario: 一次列全不短路

- **WHEN** 模型同时含环、未定义引用、孤儿层级与一条 `entryOutsidePath` 四种错
- **THEN** 诊断列表同时含四类（不做首个错误短路），错误面板可一次列全

#### Scenario: 坏模型不 panic

- **WHEN** 以语法错、非法枚举值、缺必填字段、越界入口等各类坏模型调用读取面
- **THEN** 均返回结构化诊断且进程不 panic、不中断调用方；诊断数量与坏点数一一对应

### Requirement: `path` 与 `entry` 的范围不变式

模型元素的范围字段 SHALL 满足下表不变式（I1–I10）。分级尺子只有一条：**「此刻能否算出唯一答案」**——归属函数无定义（I4 / I7 / I8）必须**装载期停摆**；能算出唯一答案但声明未完成 / 存量不合理（I1 / I2 / I3 / I5 / I6）一律 **warn**。

| # | 不变式 | 违反时能否算出唯一答案 | 级别 | 判据机制 |
|---|---|---|---|---|
| **I1** | `entry` 三态之一必须显式给出（值 / `"none"` / 未声明） | 能（零实体） | warn | `apiEntryMissing`（未声明）；`"none"` 零判据 |
| **I2** | `entry` 单值、repo 相对、以源扩展名结尾（`"none"` 除外） | 能（零实体） | warn | `EntryProblem::Malformed` |
| **I3** | `path` ≥ 1 条（`module` / `package`） | 能（不归属） | warn | `noPath` |
| **I4** | `entry ∈ path`（等于文件型 / 落在目录型之下） | **不能**（落位无定义） | **停摆** | `DiagnosticKind::entryOutsidePath` |
| **I5** | 同级 `path` 范围互不包含（含相等），**不分型态** | 能（最长前缀） | warn + 开关 | `ArchiDriftKind::siblingOverlap` |
| **I6** | 子范围 ⊂ 最近持 `path` 祖先的范围（严格） | 能 | warn + 开关 | `ArchiDriftKind::ancestorContainment` |
| **I7** | 同一归一路径被两元素声明 | **不能**（同长同前缀，无最长） | **停摆** | `DiagnosticKind::duplicatePath`（重复的根） |
| **I8** | 跨元素 `entry` 唯一 | **不能**（两元素要写同一个 `.i`） | **停摆** | `DiagnosticKind::duplicatePath`（重复的入口） |
| **I9** | `composite` 可空 `path`；非空时受 I5 / I6 | — | 同一判据面 | — |
| **I10** | `.i` 归属由 `entry` 派生，不经 `path` | — | — | entry 索引直接命中（见 `desktop-archi-api`） |

- **P2–P5 是把既成事实升格为不变式**：本仓现有 6 个模型文件上「兄弟交叉 / 父子不包含 / 任意两元素范围相交而无 FQN 祖先关系 / 父子相等」全部 0 违例 ⇒ 落地零迁移；收益是禁止「挖洞」，让三个 `Ambiguous` 值结构不可达，并把 `noPath` 的语义收紧。
- **I8 不能被 I4 / I7 覆盖**：父元素持目录 `a/`、子元素持文件 `a/x.rs`，两者都声明 `entry = a/x.rs` ⇒ `entry ∈ path` 双方成立、根不同 ⇒ I4 / I7 全过，但生成物落点撞车（同一个 `a/x.i.rs`）。「父把子元素的入口当自己的入口」只能由 I8 抓。
- **I9′（反向纪律，散文）**：容器持 `path` 只在「该范围内没有任何应被单独建模的东西」时成立——否则 `unmatchedFiles` 失去发现缺口的能力。该条是非机械判据，MUST NOT 被实现为第五个诊断。
- **两条判据只归属一个机制**：I4 / I7 / I8 是装载期停摆且**不进** `EntryState` / `EntryProblem`；I2 与存在判据是检查期 warn。MUST NOT 让同一判据在装载期与检查期两处出线（文案会分叉）。

#### Scenario: I1–I3 三级 warn 可辨

- **WHEN** 分别构造：① 一个 `path` 非空、未声明 `entry` 的元素；② 一个 `entry = "a"`（无扩展名）的元素；③ 一个 `module` 且 `path = []` 的元素
- **THEN** ① 产一条 `apiEntryMissing`（warn）；② 产一条 `apiEntryMissing`（经 `EntryProblem::Malformed`）；③ 产一条 `noPath`（warn），三者均不使模型停摆

#### Scenario: I4 / I7 / I8 停摆三例

- **WHEN** 分别构造越界入口（I4）、同根两元素（I7）、同入口两元素（I8）
- **THEN** 三例各产一条结构化诊断（`entryOutsidePath` / `duplicatePath` / `duplicatePath`），模型整体停摆（`elements` / `relations` 清空）；MUST NOT 落成 `apiEntryMissing` 或任何 warn

#### Scenario: I9 与容器空 path

- **WHEN** 一个 `composite` 元素 `path = []` 且未声明 `entry`
- **THEN** 零 `noPath`（容器空 `path` 是选填形态）、零 `apiEntryMissing`（判据只对 `path` 非空元素求值）；`composite` 非空 `path` 时照常受 I5 / I6 约束

#### Scenario: 不变式与判据表逐条对表

- **WHEN** 遍历 I1–I10 与 `DiagnosticKind::ALL` / `ArchiDriftKind::ALL` / `ApiStatus` 的取值面
- **THEN** 每条不变式都能指出唯一机制（或显式标注「散文 / 无判据」）；`DiagnosticKind` 中承载 I4 / I7 / I8 的恰为 `entryOutsidePath` / `duplicatePath`；`EntryProblem` 中承载 I2 / 存在判据的恰为 `Malformed` / `NotOnDisk`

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
| IPC 命令面 | 九命令与错误面不变；本变更只改诊断与字段语义 |
| 生成物 | 零导出变化 ⇒ `.i.*` 逐字节不变（本相位 MUST NOT 调 `archi_generate`） |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-archi-model:539` | `INDEX.toml` 的 `types` / `ops` 计数 | `types` / `ops` 计数（生成物已无索引） |
| `desktop-archi-model:555` | `INDEX.toml` / `.schema.json` / `.i.rs` / `.i.ts` / `bindings.ts` 零 diff | `.schema.json` / `.i.rs` / `.i.ts` / `bindings.ts` 零 diff |
| `desktop-archi-model` Module Contract 历史行（750 / 793 等） | `INDEX.toml` 参与零 diff 断言 | 历史增量留档，MUST NOT 按本变更追改 |
