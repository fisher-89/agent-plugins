# desktop-archi-model Specification（delta: relation-types-and-line-semantics）

## Purpose

给关系增第五键 `types`（类型 / 定义依赖名），与 `apis` 同纪律：同一份值面形态判据、开放值集、不进任何 `ALL`、写面三态与回读自证同链。本期只做声明面（TOML → AST → DTO → 写面 → 命令出参），`ArchiRelationDetail` 与 drift 对账零改动；「和 apis 一样检查设计与实际条目匹配」按用户裁决延后。

- **两张清单，一条边界**：`apis` 记运行时可调用符号，`types` 记类型 / 定义符号；允许同一关系两张清单同时非空，但**跨清单同名拒收**（同一个名字既是值又是类型即不可判）。
- **值面六拒是唯一检查层**：解析期五类形态拒收 + 跨清单同名；命中即 `invalidValue` + 位置、模型整体停摆。写面不写第二份判据（写后重解析自证）。
- **出线面只加一个字段**：`ArchiRelation.types`（字段不省略、原文序）；`ArchiRelationDetail` 零新增字段，`declared` 仍只 `apis`。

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
from  = "Backend.Core.Auth.Store"
to    = "Backend.Core.Auth"
desc  = "复用错误类型"
apis  = ["ErrorCode"]       # 选填：这条依赖实际用到 `to` 元素的哪几个代码导出名
types = ["AuthError"]       # 选填：这条依赖实际用到 `to` 元素的哪几个类型 / 定义名
```

- **键形裁决**：`element` 表的键 SHALL 为**带引号的完整 FQN 单键**（`[element."Backend.Core.Auth"]`），MUST NOT 用未引号点分形式（`[element.Backend.Core.Auth]`）声明层级——两种写法并存会使同一层级存在两种拼法、歧义不可判。层级 SHALL 由 **FQN 最长前缀**推导（`Backend.Core.Auth.Store` 的父亲是 `Backend.Core.Auth`），MUST NOT 由 TOML 表嵌套推导。
- **字段面封闭**：元素字段 SHALL 为标量 / 数组 / **表**三形态；`metadata` 的内联表（`metadata = { … }`）与其子表形态（`[element."X".metadata]`，写在已声明元素之后）**语义等价**——TOML 表语义，两种形态都读出同一 `metadata` 表、零诊断。元素身份只由表头键决定：两种形态都 MUST NOT 产出名为 `X.metadata` 的元素。子表形态若成为该 FQN 的**唯一**声明（元素表只有 `metadata`、缺必填的 `kind`）即 `missingField`，整份源全或无。**MUST NOT 再表述为「子表会被读成另一个元素」**——该因果不成立（行为锚：`parse/toml_test.rs` 的 `metadata子表与内联表等价` / `metadata子表成为唯一声明即缺kind`）。
- **关系条目字段面（本变更为五键）**：每条 `[[relation]]` SHALL 为五键——`from` / `to` 必填，`desc` / **`apis`** / **`types`** 可选；`apis` 与 `types` SHALL 均为**字符串数组**（缺省空 = 不声明该种粒度）。`deny_unknown_fields` 语义不变：`api = ["X"]`（单数拼错）报 `unknownField`，与元素表的 `api` 字段互不干扰。
- **`apis` 的值面四条（只许名字）**：① **只许名字**——逐项 MUST NOT 含空白、MUST NOT 含 `::`、MUST NOT 表达签名 / 参数 / 类型形状，即不得是「`config_path() -> PathBuf`」或「`scan::ImportFact`」一类形态；② **非空**——逐项 MUST NOT 为空串；③ **不重复**——同一关系的 `apis` 内同名重复即拒收（MUST NOT 静默去重，静默去重会让「写重了」与「写对了」不可辨）；④ **空数组拒收**——`apis = []` 与省略同义，显式空数组报 `invalidValue`（同 `doc = [..]` / `entry = [..]` 的「显式错形态直接拒收」先例）。四条违反一律 `invalidValue` + 位置，模型整体停摆。
- **`types` 的值面 = `apis` 四条 + 跨清单同名（第六拒）**：`types` SHALL 走与 `apis` **同一份**形态判据（只许名字 / 逐项非空 / 同名不重复 / 显式空数组拒收），文案与位置逐项对应；另加第六拒——**同一条 relation 内 `types` 与 `apis` 的同名项即拒收**（`types ∩ apis ≠ ∅` ⇒ `invalidValue`，位置取 `types` 侧重复项的 span）。理由：同一个名字不能既是这条边借的值、又是借的类型；允许它同时出现在两张清单等于让「这条边借了什么粒度」不可判。MUST NOT 静默从任一张清单里删掉同名项。**`apis` 与 `types` 允许同时非空**（混写合法），线形优先级见 `desktop-archi-canvas`「漂移标记呈现契约」（`apis` 非空 ⇒ 实线）。
- **`apis` / `types` 的取值域 = `to` 元素的代码导出 / 定义名**：两者与扫描事实（`ImportFact.names` / `DependencyEdge.names`）同一名字空间，比对 SHALL **逐字符**（MUST NOT 大小写折叠、MUST NOT 驼峰归一——否则判定侧常驻第二处映射规则）。取值域 MUST NOT 收窄为「接口定义（`<叶段>.schema.json`）声明的 op / `$defs` 名」：接口声明面是留白面（前端元素的空 schema），收窄即不可用；也 MUST NOT 放宽为「协议正文」（见下条）。`types` 与接口资产 DTO 的 `types`（`$defs` 本地定义键）**同名不同物**，MUST NOT 互相取数。
- **`apis` / `types` 是开放值集，不进封闭词汇对拍**：与 `doc` / `entry` 同列——它们的值域是任意代码标识符（开放集），不是封闭词汇；因此四组派生 `ALL` 常量与「消费面词汇集一致性对拍」的词表 MUST NOT 因这两个字段扩张，知识文本也只给纪律句、不给词表。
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
- **关系 `apis` / `types` 不属协议正文（边界区分）**：上条禁令的对象是**元素**上的正文，理由是「存一份正文必然漂移」。`relation.apis` 与 `relation.types` 在四个维度上都与之可分——① **位置**：在关系上（**消费方**的依赖选择），不是元素上（提供方的自我描述）；② **内容**：只有名字，没有签名 / 类型形状 / 接口定义；③ **权威**：名字的权威仍在代码导出集与契约 fence，模型只回答「这条依赖选了哪几个」；④ **抗漂移**：`apis` 每次检查与扫描事实机械对差（两桶见 `desktop-archi-drift`），错名不会静默；`types` 本期只登记与呈现、不参与 drift 对账（接上对账属后续轮，届时与 `apis` 同口径逐字符比对）。因此**元素**上的正文禁令逐字保留，关系上的**名字清单**被本条显式授权；把签名 / 类型形状 / `::` 限定路径写进 `apis` 或 `types` 仍按上条拒收。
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

#### Scenario: 关系五键解析与缺省

- **WHEN** 解析四份模型：一份 `[[relation]]` 省略 `apis` 与 `types`、一份写 `apis = ["AgentInput", "SessionPanel"]`、一份写 `apis = ["SessionPanel", "AgentInput"]`、一份写 `types = ["ArchiGraph", "ArchiRelation"]`
- **THEN** 四者均解析成功；第一份该关系 `apis = []` 且 `types = []`（字段不省略、语义为「未声明该种粒度」）；第二 / 第三份 `apis` 逐字读出各自两项（**顺序不参与身份**：值与集合语义等价，比对前统一去重 + 字典序）；第四份 `types` 逐字读出两项且 `apis = []`——两张清单各自独立、互不充抵

#### Scenario: apis 与 types 形状各五类拒收

- **WHEN** 分别写 `apis = ["config_path() -> PathBuf"]`（签名）、`apis = ["scan::ImportFact"]`（含 `::`）、`apis = [""]`（空串）、`apis = ["A", "A"]`（同名重复）、`apis = []`（显式空数组）；再把同样的五类形态写到 `types` 上各一次
- **THEN** 十者各报一条 `invalidValue`（带位置；文案点名「只写名字 / 无空白 / 无 `::` / 不重复 / 空数组与省略同义」并把清单名写作 `types`），模型整体停摆；MUST NOT 静默截断、MUST NOT 静默去重、MUST NOT 把空数组当省略接受

#### Scenario: 跨清单同名拒收

- **WHEN** 同一 `[[relation]]` 写 `apis = ["ErrorCode"]` 与 `types = ["ErrorCode"]`
- **THEN** 报一条 `invalidValue`，位置命中 `types` 侧该同名项，message 点名「同一个名字不能同时出现在 apis 与 types」并指向两张清单；模型整体停摆；MUST NOT 静默从任一张清单删除该名字、MUST NOT 只保留 `apis` 一侧

#### Scenario: 元素上的协议正文仍被拒而关系上的名字清单被接受

- **WHEN** 元素表写 `exports = ["parse"]`（元素级正文类字段），对照在同一模型的某条 `[[relation]]` 上写 `apis = ["parse"]` 与 `types = ["ParseOptions"]`
- **THEN** 前者报 `unknownField`（元素字段面仍是八项白名单，协议正文禁令逐字有效）；后者解析成功——两处的口径差异即本条的存在理由（位置在关系、内容只有名字，权威仍在代码导出面）

#### Scenario: 模型不含协议正文

- **WHEN** 审查任一模型文件的元素字段面
- **THEN** 元素字段只有 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 八项（`docs` 零命中）；任何签名 / 导出符号 / 接口定义写在 `<archi_models_dir>/<分层目录…>/<叶段>.schema.json`（理由在同目录 `<叶段>.md`）而非模型内

### Requirement: 模型写回原语族（元素 / 关系 upsert 与 delete）

`archi` SHALL 提供**模型写回原语族**：纯函数层 `apply_*`（源文本进、改写后的完整源文本出），计划层 `plan_*`（读盘定位 + 纯函数 + 待落盘产物 + 反馈面）。gate 改档是其中 `ElementSpec { gate }` 的一个退化调用——MUST NOT 保留第二套 gate 专用入口（`set_gate` / `plan_set_gate` / `GateWrite` 均已出射程）：

- **八函数两面**：`apply_element_spec` / `apply_element_delete` / `apply_relation_upsert` / `apply_relation_delete` 为纯函数（零文件系统触碰）；`plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete` 为计划函数（`parse_dir` 结构诊断前置 → 存在性前置 → 读源 → `apply_*` → 填 `hash` → 装反馈面），**零写盘**。写盘单点仍是 `write_atomic`（同目录临时文件 + rename）：壳层命令面与 agent 写工具 SHALL 共用同一实现，MUST NOT 各自复制一份。**删除侧只有一个纯函数形态**：`apply_element_delete(source, &DeleteSet)`（`DeleteSet` = 待删元素 FQN 集 + 待删关系对集），单元素删除是「集合恰一个元素」的退化形态——MUST NOT 保留第二个「只删一个元素」的删除实现。四个 `apply_*` 的产出 SHALL 为「交付文本 + `Reorder`」对（`Reorder` 由规范化产出，见「写入序不变量（本变更新增）」条）——MUST NOT 让消费面自行比对前后文本重算搬迁块。
- **产出形状**：`plan_*` SHALL 返回 `WriteOutcome`——`write: ModelWrite { file, content, hash }`（P3 三元组逐字不变）+ `warnings: Vec<EditWarning>` + `changed: Vec<String>` + `created: bool` + `relations: RelationTally { created, updated, deleted, unchanged }` + `counts: { elements, relations }`（本文件重解析）+ `model: { elements, relations }`（全模型）+ **`reordered: Reorder { moved, blocks }`（本变更新增）**。`changed` SHALL 为**参数面字段名的子集**（实际变化者；空 = 字段零变化——**幂等的可断言形态 = `changed` 为空 ∧ `reordered.moved = 0` ⇔ 产出与源逐字节相等**；`moved > 0` 时产出必与源不同而 `changed` 仍可为空，见「写入序不变量」条）；`relations` 四计数之和 SHALL 恒等于本次 `relations` 入参长度（未给则四项皆 0）；`counts` SHALL 等于写后该文件的重解析计数（表头回填的同一来源）；`model` SHALL 等于前值 ± 本次增量（元素 ±1 或 −子树规模、关系 ±added/−deleted），可对拍写后 `drift` 报告的 `model.elements` / `model.relations`。**`reordered` 恒在场**（`moved = 0` 时也写 `{"moved":0,"blocks":[]}`，MUST NOT 因零值省略该字段，与「投影不补默认值 / 显式字段不省略」同款）：`moved` SHALL 为本次搬迁的**块数真值**（`usize`，永不截断）；`blocks` SHALL 为各搬迁块的**首元素 FQN**（元素面）/ **`from` FQN**（关系面），按文件序、**至多 8 项**（超出即截断——`moved` 仍为真值，MUST NOT 附加「…等 N 项」一类省略文本）。
- **渲染纪律（基线三条逐字保留）**：渲染 SHALL 经 `toml_edit`（解析 → 改 AST → 渲染），MUST NOT 字符串正则替换；改写后**每个元素块 / 关系条目块内部的字节**（键序 / decor / 注释 / 空行）SHALL 原样保留，**块在文件内的相对位置**则由「写入序不变量」决定（那是渲染前对 AST 的位置重编号与成员重排的结果，不是重写块内容）；**既有键序 MUST NOT 重排**——新键追加到元素表尾，新建元素的表按 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序整体写出（MUST NOT 为「重排既有元素的键」引入第二份字段序常量）。
- **写入序不变量（本变更新增）**：每次写回的交付文本 SHALL 满足三条不变量——**E1 父先于子**（元素的表在其祖先之后）、**E2 子树连续**（一个元素的全部后代占据紧邻它的连续区间）、**R1 同一 `from` 组连续**（同一 `from` 的关系条目聚成一段）。**规范序**为：元素面 = **DFS + 同层保持首次出现序**（顶级元素按文件出现序；某元素的子元素 = 文件中所有 `<父FQN>.` 直接子，按首次出现序递归展开）；关系面 = **组连续 + 组间保持该 `from` 在文件内首次出现的位置 + 组内序原样**（新边落组尾）；元素区恒在关系区之前（混插形态被理顺）。规范化 MUST 取**最小移动**形式：只搬迁「不在其父子树连续区间内」的元素段与「组分裂」的关系段，同层相对序、组内相对序与块的内部字节逐字保留——**对已满足三条不变量的文件，规范化是 no-op（产出与源逐字节相等）**。实现口径两条：① 元素面的顺序靠**重编号 `position`**（元素区连续分配、关系区在其后连续分配），MUST NOT 靠重排条目；关系面 MUST 真移动 `ArrayOfTables` 成员**并同批重编号**（Vec 序与 `position` 序 MUST 同源，只改一处会让渲染序与读回序打架）；② 规范化发生在 `apply_*` 内、渲染之前，产出的 `Reorder` 随写回结果回传。**射程两条**：**单文件**（元素 MUST NOT 跨模型文件搬迁——一次 plan = 一个 `ModelWrite`）；**表形态**（只对 `[element."<FQN>"]` 形态的元素表动手，内联表形态的条目原样保留、不参与重排）。**零暴露面**：序违例 MUST NOT 变成诊断或 warning（`DiagnosticKind` 十一值 / `ArchiDriftKind` 八值 / `ArchiApiFindingKind` 值集与 `EditErrorKind` 的 23 值面逐字不变，规范化**无 `Err` 臂**），MUST NOT 进入 `finish` 的运行时自证链——序由测试守，一个美观缺陷 MUST NOT 升级为写入失败；MUST NOT 提供任何手动触发入口（无 `archi_sort` 一类工具，含只读预览形态）。
- **三态语义**：可清空位（`entry` / `doc` / `summary` / `path` / `metadata` / 关系 `desc` / 关系 `apis` / 关系 `types`）SHALL 以 `Option<Option<T>>`（或「`Some` 空集合」的同构形态）表达三种意图——`None` = 不动、`Some(None)` = 删键（`path` / `metadata` / `apis` / `types` 以 `Some(空集合)` 表达同一意图）、`Some(Some(v))` = 设值。封闭枚举位（`kind` / `gate` / `api`）无清空臂：`Some(GateTier::Off)` 是**显式化缺省**（ratchet 的正当动作），不是清空。MUST NOT 用 `Option<T>` 混过三态，使「不动」与「清空」不可辨。
- **内联出边（本变更新增）**：`ElementSpec.relations: Vec<RelationSpec>`（`{ to, desc, apis, types, action }`）SHALL 在一次元素写回里批量处理出边，四条约束逐条成立——① **同一 `to` 在一批里只出现一次**（重复即 `Err`，否则「先 upsert 后 delete」取决于数组序，语义不可判定；错误定位用 **1 基下标**且与 `action` / `to` 同时出现）；② `action = delete` 项 MUST NOT 带 `desc` / `apis` / `types`（带了即 `Err`——删除动作与字段赋值互斥，静默忽略会让调用方以为赋值生效）；③ **内联边只作用于目标文件**：某条内联边已声明在**别的**模型文件 ⇒ `Err` 点名该文件（一次 plan 只写一个文件，MUST NOT 静默只改同文件那份）；④ **未列出的既有边保持不动**（全量替换会一次漏列即静默删依赖）。内联 `delete` 与独立 `apply_relation_delete` SHALL 共用同一判据与同一文案族（MUST NOT 为内联路径另写「不存在就静默跳过」的宽松版）。
- **自证对象 = 交付文本**：产出顺序 SHALL 固定为「改 AST → 规范化 → 渲染 → 表头计数回填 → 重解析自证零诊断 → 回读逐字段一致」；重解析出任何诊断、或回读值与规格不一致即 `Err` 且零文本产出——MUST NOT 把坏文本交给调用方落盘，MUST NOT 先验后改（被验的文本必须逐字等于交付的 `content`）。规范化的成败**不进**该链：它没有 `Err` 臂，MUST NOT 在自证里断言序。
- **表头计数回填**：目标文件**首部注释块**内的第一处 `（<数字> 元素 / <数字> 关系）`，括号内两个数字 SHALL 按该文件的重解析结果回填；括号外（人工标题与散文）逐字保留；源中无该括号 MUST NOT 新增，首部注释块之外的同形文本 MUST NOT 改动。计数的唯一权威是重解析结果——MUST NOT 另行统计源码行数或表头条目数。规范化 MUST 复用这一函数（重排不改计数，MUST NOT 另写一份）。
- **乐观锁 `expect`**：`plan_*` SHALL 接受可选的 `expect`（目标文件**当前**内容哈希，`sha256:…` 形态）并在读源之后、渲染之前校验：不匹配即 `Err` 且零文本产出（目标文件缺席而给了 `expect` 同判不匹配；`None` = 不校验，不存在「期望文件缺席」这一臂）。`ModelWrite.hash` SHALL 为**写后**内容哈希，与 `drift::file_hash` 同口径（`ModelWrite.hash` 逐字等于把 `content` 落盘后的 `file_hash(file)`），使调用方能把它直接作为下一次 `expect`。三条写面（画布改档 + 两个 agent 写工具）共用同一校验点，MUST NOT 出现绕过 `expect` 的写面分支；规范化落在 `expect` 校验之后、`hash` 计算之前，MUST NOT 改动这条链的顺序。
- **落点（本变更改写）**：既有元素 SHALL 落其声明所在文件（`ElementSpec.file` 给了不同值即 `Err`——迁文件属独立语义）。新建元素的落点按序：① 给了 `file` ⇒ 落该文件（repo 相对、`archi_graph_model_dir` 一级 `*.toml`），且目标文件**不存在**时 MUST 同时给 `create = true`（否则 `Err` 并提示——防拼错名字造出幽灵文件）；② 省略 `file` ⇒ 落**父元素**声明所在文件（祖先须显式声明是既有前置，故「最近已声明祖先」即父元素）；③ 单段 FQN（无父）且省略 `file` ⇒ `Err` 点名需给 `file`（新分层的落点必是人的判断）。MUST NOT 引入「按 `kind` / 首段 FQN 推落点」的约定（文件名里的语义序号工具无法推导，且本仓同文件跨分层元素的反例无法用规则表达）。新建时 `kind` 必填；父元素缺席（会造出 `orphanHierarchy`）、目标 FQN 已在案、落点逃出模型声明目录、模型声明目录缺席 ⇒ 一律 `Err`；写面 MUST NOT 代建目录。删除与关系两侧另有「元素必须存在」前置：缺席即 `Err` 并附现有 FQN 清单或模型元素总数。**新建元素的 FQN 形态**另有一道写面卫生前置：MUST NOT 含空白 / `"` / `[` / `]` / `#` / 换行（写面要把该串渲染成键，含这些字符会产出一个转义后不可读的键）——该前置只作用于**新建**，既有元素的 FQN 形态仍只由 parser 判，写面 MUST NOT 借此对既有值重做形态校验。
- **删除与级联（本变更改写）**：`plan_element_delete(root, fqn, cascade, expect)`——`cascade = false`（缺省）时「该元素仍有已声明子元素」或「仍被任一关系引用（出边或入边）」即 `Err` 并点名阻塞者（P3 行为逐字保留）；`cascade = true` 时 SHALL 先算**闭包**（子树 ∪ 出入边），再按文件分组：闭包全在目标文件 ⇒ 删净（子树按 FQN 前缀、关系按 `(from, to)` 对）；闭包**跨文件** ⇒ `Err` 点名跨向文件与阻塞项且零文本产出。**`cascade` 的承诺面就是「同一模型文件内」**——MUST NOT 被表述为跨模型文件的级联（一次 plan = 一个 `ModelWrite`、一次原子写；多文件事务无解，拒绝并点名优于半成功）。
- **关系落点**：新关系 SHALL 落 `from` 元素声明所在文件；`from` / `to` 端点元素缺席即 `Err` 并点名缺失端；既有 `(from, to)` 走更新（改 `desc` / `apis` / `types`）而非重复追加；模型面同一 `(from, to)` 多处声明即 fail-closed（既有裁定逐字保留）。新建关系条目 SHALL 按 `from` / `to` / `desc` / `apis` / `types` 的键序渲染（缺省字段不写行；空集合 = 删键，MUST NOT 写成 `= []`），并在写入后落入其 `from` 组的组尾（不是条目数组尾部）——这是 R1 的直接后果，MUST NOT 被实现成「先追加后人工排序」。
- **值域与形态判据归既有单点**：`kind` / `gate` / `api` 的非法值由封闭枚举 + IPC 反序列化拒绝（列全合法值的文案归 serde），写面 MUST NOT 重写一份值域表；`path` / `apis` / `types` / `entry` / `doc` 的形态仍由 parser 判（写面 MUST NOT 重写第二份形态判据，含跨清单同名），越界值经自证链以结构化诊断落地并令写回失败。
- **错误面**：所有失败 SHALL 为封闭枚举 `EditErrorKind`（附 `ALL`，本变更由 19 值扩为 **23** 值：新增「内联 `delete` 项带字段」「同批重复 `to`」「级联闭包跨文件」「内联边声明在他处」四条）+ 事实段组成的 `EditError`，`message()` 形态恒为「判据句：当前事实 + 下一步」；壳层与工具面经 `EditError::message()` 映射进既有 `Result<T, String>` 错误面。MUST NOT 出现裸 `String` 错误的第二路径；`ALL` 与 `criterion()` 的 `match` 分支集合 SHALL 逐值相等（新增变体未同批补 `ALL` 即测试红）。**本 change 零新增变体**：23 值面不变；`RelationDeleteHasFields` 的判据句由「desc / apis」扩为「desc / apis / types」，其余判据句逐字不变。
- 该族 MUST NOT 触碰文件系统的**写**动作（读盘归 `plan_*`，写盘归消费面）；`archi` 内 MUST NOT 出现写盘调用。判定域既有边界不变：零 spawn、零 Tauri、零 store、零 `workflow` 依赖。

#### Scenario: 改档保留注释与其余内容

- **WHEN** 对含注释、空行与多个元素的源文本把 `Backend.Core.Billing` 的 `gate` 由 `off` 改为 `strict`
- **THEN** 返回文本中该元素 `gate = "strict"`，其余元素、注释、空行与键序逐字保留（例外仅两处：首部注释块的 `（N 元素 / M 关系）` 计数括号按重解析结果回填；块的相对位置按「写入序不变量」归一）；再解析该文本得到新档位且零诊断

#### Scenario: 元素缺席分两路

- **WHEN** 以不存在的 FQN 且不给 `kind` 调 `plan_element_upsert`；另以不存在的 FQN 调 `plan_element_delete`
- **THEN** 前者 `Err`（判据句点名新建缺 `kind`，事实段点名该 FQN 不在案——缺席在 upsert 里是**新建分支**，不是错误本身）；后者 `Err`（判据句点名元素不存在，事实段列出模型现有 FQN 清单或元素总数）；两者零文本产出

#### Scenario: 渲染不可解析或回读不一致即不产出

- **WHEN** 渲染路径产出的文本无法被解析器读回，或回读到的字段值与规格不一致
- **THEN** 返回 `Err` 且不产出任何待落盘文本（自证不可解析即失败、回读不一致即失败），调用方零写入

#### Scenario: 三态逐位可辨

- **WHEN** 对同一元素分三次调用 `plan_element_upsert`，依次传 `summary = None`、`summary = Some(None)`、`summary = Some(Some("一句话"))`
- **THEN** 第一次该键字节不变；第二次该键从源中消失；第三次写入新值；`path` / `metadata` 以 `Some(空集合)` 表达清空（回读为空数组 / 空表、键不在源）；`gate = Some(GateTier::Off)` 写显式 `gate = "off"` 行而非删键

#### Scenario: 新建元素按父元素落点与规范字段序

- **WHEN** 对一个缺席 FQN（父元素已在案）省略 `file` 调 `plan_element_upsert`；另给 `file`（模型声明目录一级、文件已存在）与 `file`（文件不存在 + `create = true`）各调一次；再对一个单段 FQN 省略 `file` 调一次
- **THEN** 前者落父元素所在文件、新增一张 `[element."<FQN>"]` 表、字段按 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序写出（该表按 E1 / E2 落在其父的子树区间内——父的子树区间已是文件尾时 `reordered.moved = 0`，其后再有兄弟元素时 `moved ≥ 1`）；第二个改既有文件；第三个在 `file` 不存在且无 `create` 时 `Err` 并提示 `create = true`，给了 `create` 则新建文件且表头为 `# <名>（1 元素 / 0 关系）`；第四个 `Err` 点名需给 `file`。缺 `kind`、父元素缺席、FQN 已在案、落点逃出模型声明目录、模型声明目录缺席、FQN 含空白 / 引号 / 方括号 / `#` / 换行——各返回 `Err` 并点名成因

#### Scenario: 内联出边四条约束

- **WHEN** 一次 `plan_element_upsert` 传入 `relations = [{to: A, apis: Some(["open"]), types: Some(["Handle"])}, {to: B, desc: Some(None)}, {to: C, action: delete}]`；另构造同批重复 `to`、`delete` 项带 `desc` / `apis` / `types`、内联边已声明在另一文件的三种违例
- **THEN** 前者建 A（两张清单各就位）、清 B 的 `desc`、删 C，未列出的既有边零改动，`relations` 四计数之和 = 3；三种违例分别 `Err`（重复项以 1 基下标 + `action` + `to` 定位；带字段项点名「desc / apis / types」互斥；跨文件项点名该文件），全部零文本产出

#### Scenario: 级联闭包只走同一文件

- **WHEN** 对「子树与出入边全在同一文件」与「某个子元素或某条边在另一文件」两种情形分别调 `cascade = true` 的删除
- **THEN** 前者删净闭包（子树 + 出入边 + 表头计数随动），其余内容逐字保留；后者 `Err` 点名跨向文件与阻塞项且零文本产出；`cascade = false` 的两种拒绝臂（有子 / 被引用）逐字保留

#### Scenario: 反馈面四组可对拍

- **WHEN** 对同一元素以完全相同的参数连调两次 upsert（第二次之前文件已收敛到规范序），并在第一次之后取 `counts` / `model` / `changed` / `relations` / `reordered`
- **THEN** 第一次 `created = true`、`changed` 覆盖给予的字段、`counts` 与该文件重解析计数及表头括号数字三者相等、`model` 与写后 `drift` 报告的 `model.elements` / `model.relations` 相等；第二次 `created = false`、`changed = []`、`reordered = { moved: 0, blocks: [] }`、`content` 与源逐字节相等

#### Scenario: 乐观锁不匹配零文本产出

- **WHEN** 以过期的 `expect`（目标文件在取哈希之后已被改动）调用任一 `plan_*`，随后以 `file_hash` 取到的当前值重试
- **THEN** 前者 `Err`（判据句点名期望与实际的摘要），零文本产出；后者 `Ok`，且 `ModelWrite.hash` 与 `content` 落盘后 `file_hash(file)` 的返回值逐字相等

#### Scenario: 表头计数由重解析回填

- **WHEN** 在表头写 `（9 元素 / 10 关系）` 而文件内实为 8 元素 10 关系的临时模型上做一次元素删除；另对计数准确的本仓模型做一次「把 `gate` 改成其当前值」的写回
- **THEN** 前者产出文本的表头变为 `（8 元素 / 10 关系）`、括号外整行逐字不变；后者产出与源**逐字节相等**（计数准确 ⇒ 回填为零差异，且文件已合规 ⇒ 规范化为 no-op）；源无该括号时不新增，首部注释块之外的同形文本零改动

#### Scenario: 删除 fail-closed

- **WHEN** 分别对「仍有已声明子元素」「仍被关系引用（出边或入边）」「无从属叶元素」三种元素调 `plan_element_delete(cascade = false)`
- **THEN** 前两者 `Err`：事实段点名阻塞的子元素 FQN / 关系对；后者成功删净该元素表，其余元素与注释逐字保留、该文件表头计数随动下降

#### Scenario: 关系 upsert 三态与落点

- **WHEN** 对既有 `(from, to)` 调 `plan_relation_upsert` 改 `desc`；对缺席 `(from, to)` 调一次新增（同时给 `apis` 与 `types`）；再以 `apis = Some(&[])` 清空该项、以 `types = Some(&[])` 清空另一项
- **THEN** 更新情形关系条数不变且 `desc` 为新值；新增情形落在 `from` 元素声明所在文件（回读 `modelFile` 命中）、条目键序为 `from` / `to` / `desc` / `apis` / `types` 且落在该 `from` 组的组尾；清空情形对应键从源中消失（MUST NOT 写成 `apis = []` / `types = []`）；端点元素缺席 ⇒ `Err` 点名缺失端

#### Scenario: 结构错模型拒绝全部写回

- **WHEN** 模型含任一结构诊断（如 `cycle`）时依次调用四个 `plan_*`
- **THEN** 四次全 `Err`，判据句为「模型存在结构诊断，拒绝写回」、事实段列出诊断种类，零文本产出

#### Scenario: 三条不变量在写回后成立

- **WHEN** 对含 1 处 E2 断裂（`Desktop.Views.Changes` 的三个子元素被追加到整个 `Views` 组之后）的 `06-frontend` 形态源做一次「`gate` 改成其当前值」的写回；另对六个合规文件各做一次同样的写回
- **THEN** 前者产出满足 E1 / E2 / R1：三个子元素段移到 `Desktop.Views.Changes` 之后、`Config` … `Welcome` 逐字后移，`reordered = { moved: 3, blocks: ["Desktop.Views.Changes.Flow", "Desktop.Views.Changes.Renderers", "Desktop.Views.Changes.Agent"] }`、`changed = []`；后者六份产出与源**逐字节相等**、`reordered.moved = 0`（规范化对健康文件是 no-op）

#### Scenario: 规范序序敏感且幂等

- **WHEN** 对同一份含多级子元素与多组关系的源连续调两次规范化路径；另把同层两个兄弟元素的表在源中对调后再排一次
- **THEN** 两次结果逐字节相等（幂等）；对调兄弟后输出保留对调后的同层序（同层序由输入决定、MUST NOT 按字典序重排）；每个块的内部字节（键序 / 注释 / 空行 / decor）与源块逐字相等

#### Scenario: 关系面组连续且两处同源

- **WHEN** 对一份「同一 `from` 分裂成两段」的源做一次关系 upsert（新增的 `to` 追加在条目数组尾部）；随后读回该文件的关系序列
- **THEN** 产出中该 `from` 的两段并成一段、新条目落该段组尾、组内其余条目相对序不变、组间序按各 `from` 首次出现位置；读回的关系序列与文本中的关系序逐项相等（`ArrayOfTables` 的 Vec 序与 `position` 序同源，未出现「渲染序 ≠ 读回序」）

#### Scenario: 搬迁块有界且真值不截断

- **WHEN** 构造一个搬迁块数 > 8 的源（多个父元素各有后代被追加到文件尾）并做一次写回
- **THEN** `reordered.moved` 为真实块数（不被截断），`reordered.blocks` 恰 8 项、按文件序取前 8 个、不含任何「…等 N 项」文本；成功响应序列化长度 < `MAX_RESULT_BYTES`（典型 FQN 下 < 3 KB）

#### Scenario: 序违例不产诊断也不失败

- **WHEN** 以一份含 E2 违例的源调任一 `apply_*`；随后取该文件的结构诊断与写面 `warnings`
- **THEN** 调用返回 `Ok`（序违例不是 `Err`——规范化没有失败臂）；结构诊断零新增（`DiagnosticKind` 无序类目）、`warnings` 不因搬迁新增条目；`finish` 的自证链里零序断言（美观缺陷不得升级为写入失败）

### Requirement: IPC 命令面契约（九命令）

命令层 SHALL 提供九个命令，全部为薄包装（沿「三件事纪律」：解析入参 → 调 `archi` / store → 映射错误），MUST NOT 承载领域规则（投影、诊断、diff、API 求差全在 `archi`）：

| 命令 | 入参 | 出参 / 语义 |
|---|---|---|
| `archi_graph` | `root` | `ArchiGraph`：正常态（元素 / 关系 / 标记；元素投影 `ArchiElement` 含 `doc` 模型拷贝，`api = declared` 者恒 `null`；关系投影 `ArchiRelation` 含 `apis` 与 `types` 模型拷贝）或停摆态（诊断清单、零图数据） |
| `archi_module` | `root` + `element` | `ArchiModuleDetail`（与 agent 工具同一投影）：元素 + 邻接 + 子元素 + **`doc`（单值，仅 `api = none` 有值）** + **`api`（并列字段）** + **`fileHash`（声明文件单文件内容哈希）**；`docs` 与 `warnings` 两个位次已退役 |
| `archi_change_summary` | `root` + `change_id` | `Option<ArchiChangeSummary>`：以 change 记录解析 worktree（归档 change 回落主仓根），两侧模型结构 diff；模型目录缺席或两侧等价 → `null` |
| `archi_set_gate` | `root` + `element` + `gate` | 写前校验（结构诊断非空即拒 / 元素存在 / 渲染自证可解析 / 回读一致）通过后原子写回该模型文件，并顺带把该文件首部注释的「（N 元素 / M 关系）」计数括号按重解析结果回填；失败零写入并显式 `Err` |
| `archi_drift` | `root` + `mode` | `ArchiDriftReport`：全量 / 增量两模式同源判定（`mode` = `full` \| `incremental`）；命令层零判定规则 |
| `archi_file_tree` | `root` | `ArchiFileTree`：仓库源文件与模块根的扁平条目投影（左栏文件树，契约归 `desktop-archi-file-tree`）；结构诊断非空 → `Err` |
| `archi_api_check` | `root` | `ArchiApiCheck`：两类生成物与契约渲染结果的**三类差异**（`mismatched` / `orphaned` / `missing`）+ `meta`；零写盘（契约归 `desktop-archi-contract-panel`） |
| `archi_api_generate` | `root` | `ArchiApiWriteOutcome`：把应生成物写盘（`written` / `unchanged` 两列）；**只增只改、从不删文件**；结构诊断非空 → `Err` 且零写盘 |
| `archi_relation` | `root` + `from` + `to` | `ArchiRelationDetail`：模型面（`from` / `to` / `description` / `mark` / `reason` / `modelFile` / `modelLine` / `declared`（= 模型 `apis`））+ 事实面（`used`）+ 两桶（`usedNotDeclared` / `declaredNotUsed`）+ `occurrences`；**零写盘**、命令层零判定规则（求差调 `drift` 的同一纯函数）；**本 change 零新增字段**（`types` 不进 detail，纯 `types` 边不取事实面） |

文档正文读取 SHALL 由通用 `commands::fs::read_file`（见 `desktop-file-read`）按绝对路径承担：架构域不持有专用文档读取命令，原 `archi_read_doc`（关联集成员校验 + 读盘）与关联集路径集函数 `dto::linked_doc_paths` 均已退役。

- 全部命令 SHALL 带显式 `root`（MUST NOT 依赖「当前选中 change」一类隐式上下文）；错误面 SHALL 为 `Result<T, String>`（沿既有命令面口径）。`archi_relation` 的两个 FQN 入参 SHALL 显式给定（MUST NOT 由「当前聚焦元素」一类隐式上下文推导），元素或关系缺席即 `Err` 并点名。
- `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_relation` MUST NOT 写盘；写命令 SHALL 恰为两条——`archi_set_gate`（只改 `gate` 单字段 + 该文件表头注释的计数括号回填，零其它字段改写）与 `archi_api_generate`（只写四类生成物，零删除），其余七条 MUST NOT 触碰磁盘。
- **`archi_module` 的 `fileHash` 并列字段（本变更新增）**：`ArchiModuleDetail.fileHash: String`（`sha256:<hex>`）SHALL 为「该元素声明文件的当前内容哈希」，与 `drift::file_hash` **同一函数产出**（命令层零新增计算逻辑，投影在 `dto::module_detail` 内完成）。它是 agent 写工具 `expect` 的**读侧闭环**——同一字段名、同一函数、同一前缀；MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合，非同粒度），MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。薄概览条目 MUST NOT 携带该字段。
- **`archi_set_gate` 与写工具同实现（本变更明确）**：该命令 SHALL 走与 agent 写工具**同一** `plan_element_upsert`（取 `WriteOutcome.write` 落盘），产出的文本 SHALL 与 `archi_element(gate = …)` 逐字节相同；命令面 MUST NOT 暴露 `expect`（前端单会话、无并发写场景，暴露只增 IPC 面）——该省略 MUST NOT 被读作「命令面绕过乐观锁校验」（校验点在同一 `plan_*` 入参，`None` 即不校验）。
- `archi_relation` 是一次按需事实取样，不是一次检查：它 MUST NOT 组装 / 落盘 `ArchiDriftReport`，MUST NOT 产出 `status` / `passed`，MUST NOT 缓存跨调用结果；扫描面 SHALL 限于 `from` 元素 `path` 下的源文件（机制借 `ScanInput.mode = Incremental` 的 `changed` 白名单，字面语义即「只扫其中的源文件」），看护配置经既有 `drift::config::load_config` 单点读取（MUST NOT 第二份配置解析），目标归属仍走既有 `OwnerIndex`（不解析目标）。`used` SHALL 取该次扫描 `edges` 中 **`(from, to)` 命中**的那些边的 `names` 并集（去重 + 字典序），`occurrences` 取同一批边（复用既有聚合形状）；扫描顺带产出的 `findings` / `unmatchedFiles` / `unresolved` MUST NOT 进入响应。两桶求差 MUST NOT 另写一份：与 drift 对账共用 `drift` 的同一纯函数（零第二套判定）。
- `archi_set_gate` MUST NOT 出现在 `mode = full` 的前端调用路径（只读视图约束由前端承载、由命令可用性背书——命令本身不区分模式）；`archi_api_generate` 同理只在 `mode = incremental` 的前端调用路径出现（生成权限归 `desktop-archi-contract-panel`）；`archi_relation` 属只读取数，两处挂载点均可用（呈现归 `desktop-archi-canvas`）。
- 九个命令 SHALL 登记进命令清单并随 `bindings:export` 生成到 `bindings.ts`（再生成后入库，过期由提交前 `git status` / `git diff` 人工核对——零 diff 守卫已退役，`check` 链只前置重导出、不做生成物比对）。命令清单与出线类型清单的机械守卫（`bindings/mod_test.rs`）SHALL 在同一 change 内随动（条数断言只作清单长度连带核对，MUST NOT 作为语义判据）。**命令清单仍九条、零新增命令**：字段级 diff 只有 `ArchiRelation.types`（本 change）与既有的 `ArchiModuleDetail.fileHash`（前一轮）；`ArchiRelationDetail` 字段面本 change 零变化。
- **`ArchiElement.doc` 的授权进场口径**：判据 / 纳管 / 检索的入参是 `ArchiElement` 而非模型 AST，故 `paths::carrier_path`、`api::doc_facts`、`api::gating_findings` 的 `none` 支与 `check` 的两支求值都只能从该字段取 `doc` 事实——它是**同一事实的投影拷贝**，不是第二个事实源：与 `ArchiModuleDetail.doc` 同值同源（均拷自模型 `doc` 原文），`api = declared` 元素恒 `null`；`ArchiElementBrief` MUST NOT 带 `doc`（薄条目仍只有 `fqn` / `kind` / `gate` / `api` / `summary` 五项），`ArchiApiRef` 逐字不变。
- **`ArchiRelation.apis` / `ArchiRelation.types` 的授权进场口径**：画布侧需要「这条边声明了哪几个名字」才能在点开前先呈现声明清单（两张清单并列），故 `ArchiRelation` SHALL 带 `apis: Vec<String>` 与 `types: Vec<String>`（模型字段的拷贝、缺省空数组、**字段不省略**）；两者都是**同一事实的投影拷贝**，不是第二个事实源，投影 MUST NOT 归一 / 排序以外的改写（顺序由模型原文保留，比对在 `archi` 判定侧做）。`modelFile` / `modelLine` MUST NOT 随这两个字段一起进 `ArchiRelation`（142 条边的图载荷不为「点开才用的两个字段」付账）——它们只在 `ArchiRelationDetail` 出线。**`ArchiRelationDetail` 本 change 零新增字段**：`declared` 仍只取 `apis`（事实面的两桶只对 `apis`），`types` 不进 detail——面板从图载荷的 `ArchiRelation.types` 读声明清单，纯 `types` 边不发起 `archi_relation`。
- **`archi_module` 的 `api` 并列字段**：`ArchiModuleDetail` 的并列字段 `api`（`ArchiElement` 与薄概览条目同步带 `api` 状态），语义为「该元素的契约是否在案」——按 `<archi_models_dir>/<分层目录…>/<叶段>.md` 约定定位（模型声明迁入 `graph/model/` 后，`models/` 即契约资产目录，契约落其 `<分层目录…>/` 子目录内），文件不存在即 `status = none`（零配置，且「有契约 / 无契约」成为可枚举事实）。字段结构与定位规则定义归 `desktop-archi-api`，本能力只登记「`archi_module` 出参形状扩展、命令层仍零领域规则」。该字段 MUST NOT 承载协议正文（契约正文与模块文档正文同一通路：由调用方经 `read_file` 自取）。
- **`archi_module` 的 `doc` 并列字段**：`ArchiModuleDetail.doc: Option<String>` 为 repo 相对 POSIX 路径单值（无 `title` / `kind` / `source`），**只有 `api = none` 元素会填**；`api = declared` 元素的入口文档走既有 `api.contractPath`，MUST NOT 在 `doc` 里重复出线（否则元素信息面板会出现两条入口文档）。

#### Scenario: 读命令零写盘

- **WHEN** 依次调用 `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_relation`
- **THEN** 磁盘字节零变化（模型、源码、文档与四类生成物均只读）；取数结果与 `archi` 投影逐字段一致（命令层零改写）

#### Scenario: doc 单值与 docs 退役在出参可辨

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、以及 `api = declared` 的元素调用 `archi_module`
- **THEN** 前者 `doc` 为该路径串；中者 `doc = null`（字段不省略）；后者 `doc = null` 且入口文档只经 `api.contractPath` 出线；三者响应内 MUST NOT 出现 `docs` 数组、MUST NOT 出现 `warnings` 数组

#### Scenario: 元素投影携带 doc 模型拷贝

- **WHEN** 分别取 `archi_graph` 的 `elements[]`、`archi_module` 的 `element`，以及 `archi_module` 省略 `element` 时的薄概览条目（三处都含 `api = none` 且写了 `doc` 的元素与 `api = declared` 的元素）
- **THEN** 前两者的元素对象均含 `doc` 字段：`api = none` 者为模型原文、`api = declared` 者为 `null`（字段不省略），且 `archi_graph` 与 `archi_module` 对同一元素给出同一个值；薄概览条目（`ArchiElementBrief`）零 `doc` 字段（五项不变）

#### Scenario: 关系投影携带 apis 与 types 模型拷贝且不带声明行号

- **WHEN** 分别取 `archi_graph` 的 `relations[]` 与 `archi_relation(root, from, to)` 的响应（同一元素对，模型写了 `apis = ["AgentInput", "SessionPanel"]` 与 `types = ["ArchiGraph", "ArchiRelation"]`）
- **THEN** 前者的 `ArchiRelation.apis` 与 `ArchiRelation.types` 逐字等于模型原文（字段不省略，空则 `[]`），且 MUST NOT 含 `modelFile` / `modelLine`；后者的 `declared` 只等于 `apis`、且另带 `modelFile` / `modelLine`（指向该 `[[relation]]` 的 `from` 键行）；后者 MUST NOT 含 `types` 字段（detail 字段面本 change 零变化）

#### Scenario: gate 写回原子与零残留

- **WHEN** 调用 `archi_set_gate` 改合法元素的 `gate`，以及以非法值 / 不存在元素调用
- **THEN** 前者目标行变为新档位且其余内容与注释逐字保留（唯一例外：首部注释块的「（N 元素 / M 关系）」计数括号按重解析结果回填，计数本就准确时零差异）；后者显式 `Err` 且该文件字节零变化（校验先于任何写动作）

#### Scenario: archi_module 出参带 api 并列字段

- **WHEN** 调用 `archi_module(root, element = "Backend.Infra.ArchiRuntime")`（该元素契约在案）与另一无契约元素
- **THEN** 前者 `api.status = "declared"` 且 `contractPath` / `schemaPath` 指向 `<archi_models_dir>/Infra/` 下的实际文件；后者 `api.status = "none"` 且三个路径字段为 `null`；两者其余字段（元素 / 邻接 / 子元素 / `doc` / `fileHash`）语义按本条要求，命令总数仍为九个

#### Scenario: fileHash 与写工具一致

- **WHEN** 对同一元素分别取 `archi_module` 的 `fileHash` 与 `drift::file_hash(该元素声明文件)`
- **THEN** 两者逐字相等（同函数同前缀）；把 `archi_drift` 报告的 `modelHash` 与之比较则不等（不同粒度，MUST NOT 互比）；命令层零新增哈希实现

#### Scenario: 九命令在册且恰两个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰九条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_set_gate` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate` / `archi_relation`），每条各有对应包装；源码中含写盘调用的命令恰为 `archi_set_gate` 与 `archi_api_generate` 两条；`bindings.ts` 的 diff 只来自字段级扩充（既有 `ArchiModuleDetail.fileHash`；本 change 为 `ArchiRelation.types`），零新增命令、零新增 DTO 类型

#### Scenario: archi_relation 与 archi_drift 同一两桶

- **WHEN** 对同一 `(from, to)` 分别取 `archi_relation` 的两桶与 `archi_drift` 报告中该元素对的条目（模型写了三项目、代码只用其中两项且多用了一项，`from.gate = warn`）
- **THEN** `archi_relation` 的 `declaredNotUsed` 恰为该一项、`usedNotDeclared` 恰为多出的那一项，与 `archi_drift` 的 `observations[].kind = unusedDeclaration` + `warnings[].kind = undeclaredApi` 逐名一致；`archi_relation` 的响应内零 `status` / `passed` 字段

## Module Contract

### Function: `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RawRelation` | 改 | 增 `types: Option<Vec<Spanned<String>>>`（`#[serde(default)]`）；`from` / `to` / `desc` / `apis` 逐字保留；`deny_unknown_fields` 不变 |
| `to_model` | 改 | 关系侧对 `apis` 与 `types` 各调同一份形态校验（按清单名出文案）；随后做跨清单同名比较（`types ∩ apis` 非空 ⇒ 一条 `invalidValue`，位置取 `types` 侧重复项 span）；`Relation` 装配补 `types` |
| `validate_apis` | 改 | 泛化为「按清单名与 relation 端点出文案」的共用形态校验（`apis` / `types` 同一实现），五类拒收逐条保留；MUST NOT 为 `types` 复制第二份 |
| `ELEMENT_FIELD_NAMES` | 零改动 | 元素字段面仍八项；`types` 是关系字段，不进该常量 |

### API: `packages/desktop/src-tauri/crates/core/archi/src/model.rs` / `dto.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `Relation.types` | 新增 | `Vec<String>`（缺省空）；与 `apis` 同列的开放值集，不进任何 `ALL` |
| `ArchiRelation.types` | 新增 | `Vec<String>`（字段不省略、原文序）；`to_relation` 逐条拷贝零归一；字段序为 `from` / `to` / `description` / `mark` / `reason` / `apis` / `types` |
| `ArchiRelationDetail` | 零改动 | 字段集与字段数不变；`declared` 仍只 `apis`；`types` 不进 detail |

### Function: `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RelationSpec` | 改 | 增 `types: Option<Vec<String>>`（`None` 不动 / `Some(空)` 删键 / 设值）；`desc` / `apis` / `action` 不变 |
| `write_relation_fields` / `new_relation_table` | 改 | 写 `types`；新建条目键序 `from` / `to` / `desc` / `apis` / `types`；空集合 = 删键（MUST NOT 写 `= []`） |
| `verify_relation_upsert` | 改 | 回读逐字段比对补 `types` |
| `check_relation_batch` | 改 | `action = delete` 与字段赋值互斥扩到 `desc` / `apis` / `types`（文案同步） |
| `relation_tally` / `relation_changed` | 改 | 三态比较与 `changed` 子集扩 `types` |

### 测试增量

| 文件 | 断言 |
|---|---|
| `.../core/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） | 模块级章节：`types` 三态原文序；五类形态拒收；跨清单同名与不越界；`apis` 五拒逐字保留；AST / 投影 / `graph_view` 三段同源（`ArchiRelation` 第七字段、详情零 `types`）；写面三态 / 五键键序 / delete 带字段即 `Err` / `changed` 子集 / 越界只由自证拒绝；解析面用例按模块级落点进本文件 ⇒ `.../parse/toml_test.rs` 零 diff（文件级 sidecar 只承接字面量随动） |
| `.../model_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（`派生相等语义` 三形态与构造器随动）；`types` 空 = 未声明、参与结构比较 |
| `.../graph_test.rs` / `diff_test.rs` | `Relation` 字面量夹具补 `types: Vec::new()`（字段面随动） |
| `.../dto_test.rs` | `ArchiRelation.types` 字段不省略 + 原文序；字段序末尾为 `types`；`ArchiRelationDetail` 字段集零变化 |
| `.../edit/mod_test.rs` | `apply_relation_upsert` 夹具签名扩 `types`（既有关系用例逐条随动）+ 新增 `关系回读types不等即mismatch`；三态 / 键序 / delete / `changed` / 自证的语义用例在 `lib_test.rs` |
| `src-tauri/src/bindings/mod_test.rs` | `生成物_关系与详情字段面` 的 `ArchiRelation` 字段名向量由六改七（`types` 末位、前六字段零位移）+ `types: string[]` 出线断言、`ArchiRelationDetail` 字段序零变化；新增 `生成物_zod关系schema含types且详情零types键`（两产物同向：`ArchiRelationSchema` 含 `types` 数组项、详情 schema 零 `types`）；四份清单计数与首尾锚逐字不变 |

### 零改动面

| 项 | 描述 |
|---|---|
| `scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` | 本期不做 drift 对账与 per-name 种类；`ArchiDriftKind` 仍 8、`FixScope` 仍 9、`ArchiRelationDetail` 零新增字段 |
| `src-tauri/src/bindings/mod_test.rs` 的**清单面** | 无新增命令 / 无新增 DTO 类型 ⇒ 四份清单计数与首尾锚逐字不变；该文件唯一的非清单改动是 `ArchiRelation` 字段序断言随七字段（见「测试增量」，MUST NOT 当误改漏修） |
