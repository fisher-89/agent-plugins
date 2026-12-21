# desktop-archi-model Specification

## Purpose

定义架构模型的格式与解析契约：`<archi_dir>/graph/model/*.toml` 的「一元素一表头」格式与字段封闭（含 `doc` 单值入口文档指针，零判据读者）、多文件聚合与声明位置回填、结构诊断十一类分工（parser 免费组 / archi 自实现组）、`ModelGraph` 单点构建与三消费面裁剪型投影、消费面词汇集对拍（三面：进程内诊断 / 工具响应 / IPC DTO）、模型写回原语族、模型结构 diff 与七命令（含契约面命令）IPC 契约。

## Requirements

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
apis  = ["ErrorCode"]       # 选填：值依赖名（消费侧值使用：TS 无 `type` 标记 / Rust 值引用）
types = ["AuthError"]       # 选填：类型依赖名（消费侧类型使用：TS `import type` / Rust 无值引用）
```

- **键形裁决**：`element` 表的键 SHALL 为**带引号的完整 FQN 单键**（`[element."Backend.Core.Auth"]`），MUST NOT 用未引号点分形式（`[element.Backend.Core.Auth]`）声明层级——两种写法并存会使同一层级存在两种拼法、歧义不可判。层级 SHALL 由 **FQN 最长前缀**推导（`Backend.Core.Auth.Store` 的父亲是 `Backend.Core.Auth`），MUST NOT 由 TOML 表嵌套推导。
- **字段面封闭**：元素字段 SHALL 为标量 / 数组 / **表**三形态；`metadata` 的内联表（`metadata = { … }`）与其子表形态（`[element."X".metadata]`，写在已声明元素之后）**语义等价**——TOML 表语义，两种形态都读出同一 `metadata` 表、零诊断。元素身份只由表头键决定：两种形态都 MUST NOT 产出名为 `X.metadata` 的元素。子表形态若成为该 FQN 的**唯一**声明（元素表只有 `metadata`、缺必填的 `kind`）即 `missingField`，整份源全或无。**MUST NOT 再表述为「子表会被读成另一个元素」**——该因果不成立（行为锚：`parse/toml_test.rs` 的 `metadata子表与内联表等价` / `metadata子表成为唯一声明即缺kind`）。
- **关系条目字段面（本变更为五键）**：每条 `[[relation]]` SHALL 为五键——`from` / `to` 必填，`desc` / **`apis`** / **`types`** 可选；`apis` 与 `types` SHALL 均为**字符串数组**（缺省空 = 不声明该种粒度）。`deny_unknown_fields` 语义不变：`api = ["X"]`（单数拼错）报 `unknownField`，与元素表的 `api` 字段互不干扰。
- **`apis` 的值面四条（只许名字）**：① **只许名字**——逐项 MUST NOT 含空白、MUST NOT 含 `::`、MUST NOT 表达签名 / 参数 / 类型形状，即不得是「`config_path() -> PathBuf`」或「`scan::ImportFact`」一类形态；② **非空**——逐项 MUST NOT 为空串；③ **不重复**——同一关系的 `apis` 内同名重复即拒收（MUST NOT 静默去重，静默去重会让「写重了」与「写对了」不可辨）；④ **空数组拒收**——`apis = []` 与省略同义，显式空数组报 `invalidValue`（同 `doc = [..]` / `entry = [..]` 的「显式错形态直接拒收」先例）。四条违反一律 `invalidValue` + 位置，模型整体停摆。
- **`types` 的值面 = `apis` 四条 + 跨清单同名（第六拒）**：`types` SHALL 走与 `apis` **同一份**形态判据（只许名字 / 逐项非空 / 同名不重复 / 显式空数组拒收），文案与位置逐项对应；另加第六拒——**同一条 relation 内 `types` 与 `apis` 的同名项即拒收**（`types ∩ apis ≠ ∅` ⇒ `invalidValue`，位置取 `types` 侧重复项的 span）。理由：同一个名字不能既是这条边借的值、又是借的类型；允许它同时出现在两张清单等于让「这条边借了什么粒度」不可判。MUST NOT 静默从任一张清单里删掉同名项。**`apis` 与 `types` 允许同时非空**（混写合法），线形优先级见 `desktop-archi-canvas`「漂移标记呈现契约」（`apis` 非空 ⇒ 实线）。
- **`apis` / `types` 的取值域 = `to` 元素接口协议的公共导出面**：名字 MUST 出现在目标元素 `<叶段>.schema.json` 的 `properties` 键（三类落点：`x-function` / 内联 `x-class` / `$ref` 导出），由 `apiRelationMismatch`（P1 恒 `error`，见 `desktop-archi-api-check`）机械判；目标无 `Contract`（`api = none` / `path` 空 / schema 不在盘）时判不了、不报；留白面（空 `properties` 但有 `Contract`）照报。比对 SHALL **逐字符**（MUST NOT 大小写折叠、MUST NOT 驼峰归一——否则判定侧常驻第二处映射规则）；也 MUST NOT 放宽为「协议正文」（见下条）。**两张清单是消费侧依赖种类**：`apis` = 值依赖（TS 具名 import/export 无 `type` 标记；Rust 导入名出现在值命名空间——表达式路径首段 / 关联项调用 / unit 构造器），`types` = 类型依赖（TS 逐名 `type` 标记；Rust 未出现值引用）。**公共导出名可进任一清单**，值 / 类型由同一消费侧判据决定，MUST NOT 在提供方 `x-class` 类别上做单侧限制；未导出的内部定义（含内部 class）与协议里完全缺席的名字一律报 `apiRelationMismatch`。**名字不可枚举的 import**（Rust `use …::*`、TS `import * as` / `export *`）不逐名对账：该元素对抑制 `declared ∖ used`，由漂移面产一条 `globImport` warning，导引改写具名 import。`types` 与接口资产 DTO 的 `types`（`$defs` 本地定义键）**同名不同物**，MUST NOT 互相取数。
- **`apis` / `types` 是开放值集，不进封闭词汇对拍**：与 `doc` / `entry` 同列——它们的值域是任意代码标识符（开放集），不是封闭词汇；因此四组派生 `ALL` 常量与「消费面词汇集一致性对拍」的词表 MUST NOT 因这两个字段扩张，知识文本也只给纪律句、不给词表。
- **值域封闭**：`kind` 必填且 SHALL 为 `package` / `module` / `composite` **三值**之一（`package` = 一个包 / 最小编译单元；`module` = 模块；`composite` = 纯分层容器，可嵌套在任意类型之上）；`gate` 已退役，写了即 `unknownField`；**`api`** 可选且 SHALL 为 `declared` / `none` 二值之一（缺省 `declared`）；**`entry`** 可选且 SHALL 为**三态之一**（省略 = 未声明；`"none"` = 明说无入口；单个 repo 相对路径 = 有入口；MUST NOT 为数组——数组会让「一个入口只属于一个模块」这条约束不可表达）；`path` SHALL 为字符串数组（缺省空；基数随 `kind`，见下条）；**`doc`** 可选且 SHALL 为**单个**字符串（缺省 `null`，MUST NOT 为数组——数组会让「入口文档唯一」不可表达）；`summary` 可选字符串；`metadata` SHALL 为字符串→字符串的自由表（未知键忽略，非字符串值即 `invalidValue`）。**`docs` 已退役**：字段面 MUST NOT 含 `docs`，写了即 `unknownField`。**`domain` 已退役**：写了即 `invalidValue`（并列三合法值）。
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
- **`doc` 是入口文档指针（显式字段，读者面为零）**：语义为「本模块的入口文档路径」——**单值**、repo 相对 POSIX 路径（`./` 前缀由归一剥除、不参与身份；无绝对前缀 / 无盘符 / 无 `..` / 无空段）。形态与纪律各一条：① **只有 `api = none` 的元素会写**（`declared` 的文档在派生落点）——该条是**约定而非机械判据**（写了不报、指不到不报）；② **值 MUST NOT 指向** `<archi_dir>/models/<分层目录…>/**` 与 `openspec/specs/**`（机械拒收：`invalidValue`）。**`doc` 零判据读者**：判据面 / 纳管面 / 路径派生面都不读它（指不到盘也不报），其值仅供 `archi_module` 投影（画布已不再呈现入口文档行）；本能力只定义字段与值域。走显式字段而非 `metadata` 的理由同 `api`：数组形态与拼错键必须能机械拒收。
- **三个指针都 MUST NOT 承载协议正文**：`entry` 是**位置**指针（文件在哪），`api` 是**状态**指针（有无公共 API），`doc` 是**入口文档**指针（读哪一份就懂这个模块）；三者都 MUST NOT 让模型开始携带签名 / 导出符号 / 接口定义。**单文件根元素（`views/welcome-view.tsx` 一类）MUST 声明 `entry = <根文件自身>`**（本变更反转：约定候选删除后，「根文件自身」不再能自动推出；`entry` 三态里「未声明」是设计阶段而非风格选择）。**目录型根同样 MUST 显式声明入口**（`<root>/index.ts(x)` / `<root>/src/lib.rs` 一类约定默认已不存在）；**契约先行时新模块可预声明尚未落盘的入口**，这是「存在判据按消费面而异」的**显式例外**（见 `desktop-archi-api`）。
- **协议正文不经模型**（知情边界，防误加字段）：元素上 MUST NOT 出现接口 / 导出符号 / 签名一类协议**正文**字段——唯一允许的协议相关字段是上述三个指针（`api` / `entry` / `doc`）。原边界要求的两个问题：**契约权威在哪**——接口在 `<archi_models_dir>/<分层目录…>/<叶段>.schema.json`（理由在同目录 `<叶段>.md`，见 `desktop-archi-api`），模型只存状态指针；**两套提取器怎么对齐**——不提两套：单一 schema + 单一生成器，`scan/rust.rs` / `scan/ts.rs` 是既有取数器（非权威），只供一次性 bootstrap。模型内再存一份协议正文必然漂移，该做法仍被否决；重提须独立变更。
- **关系 `apis` / `types` 不属协议正文（边界区分）**：上条禁令的对象是**元素**上的正文，理由是「存一份正文必然漂移」。`relation.apis` 与 `relation.types` 在四个维度上都与之可分——① **位置**：在关系上（**消费方**的依赖选择），不是元素上（提供方的自我描述）；② **内容**：只有名字，没有签名 / 类型形状 / 接口定义；③ **权威**：名字的权威仍在代码导出集与契约 fence，模型只回答「这条依赖选了哪几个」；④ **抗漂移**：`apis` 与 `types` 每次检查与扫描事实**按消费侧种类严格对差**（两桶见 `desktop-archi-drift`「消费侧依赖种类与严格对账」），错名与错位都不会静默。因此**元素**上的正文禁令逐字保留，关系上的**名字清单**被本条显式授权；把签名 / 类型形状 / `::` 限定路径写进 `apis` 或 `types` 仍按上条拒收。
- 新元素不再有 `gate` 字段（已退役）：模型写了即 `unknownField`。

#### Scenario: 三值 kind 解析成功

- **WHEN** 以合法模型（含 `package` / `module` / `composite` 三类元素）
- **THEN** 解析成功；每个元素的 `path` 缺省为空数组、`metadata` 缺省为空表、`entry` 与 `doc` 缺省为 `null`

#### Scenario: 非法 kind 被拒并列全合法值

- **WHEN** 模型写 `kind = "pakage"` 或 `kind = "domain"`
- **THEN** 解析返回 `invalidValue` 诊断，`message` 含 parser 原文（`line` / `column` / 源码片段 / `^^^^` 指示）并**列出全部合法值**（`package` / `module` / `composite`），模型整体判定为停摆态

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
- **THEN** 三者均解析成功；省略者取缺省 `declared`；`api = "none"` 原样读出 `none`；三者 `kind` / `path` 语义零变化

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
- **THEN** 元素字段只有 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 七项（`docs` 零命中）；任何签名 / 导出符号 / 接口定义写在 `<archi_models_dir>/<分层目录…>/<叶段>.schema.json`（理由在同目录 `<叶段>.md`）而非模型内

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

### Requirement: 结构诊断十一类分工与不 panic 纪律

模型诊断 SHALL 为结构化值（`kind` + `message` + `file` + `line` + 可选 `column`），按来源分两组：

```
parser / serde 免费（文案与 caret 不由本项目撰写）
├── syntaxError       漏引号 / 漏闭合 ] / 非法 TOML
├── missingField      缺 kind
├── invalidValue      kind / entry 非法值（列出全部合法值）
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
               duplicateElement / cycle / dependsOnAncestor /
               unknownReference / orphanHierarchy / entryOutsidePath / duplicatePath
边标记         none / unfulfilled / crossKind / exempt
节点标记       none / unfulfilled
```

对拍 SHALL 以一份**含全部词汇**的模型语料驱动三面投影，断言三面的词汇集相等；新增或删除任一词汇而语料 / 投影未同步时对拍 MUST 变红（防「新增一个诊断类型、UI 静默不显示」）。对拍 SHALL 为机械测试（形态沿用 `src/views/changes/flow/run-state.test.ts` 的全词汇出图先例）。

- **词汇组数与历史删除**：「文档诊断 `docNotFound`」一行已随 `docs` 三源退役删除——词汇组数由七组减为六组。谓词不同源：契约判据面另有 `ArchiApiFindingKind`（**十一值**）与 `ArchiApiFinding.category`（开放值集），其词汇对拍归 `desktop-archi-api-check`，MUST NOT 与模型面五组混装进本对拍。
- **`ALL` 全量常量为唯一派生源**：`element kind` / **`api` 状态** / 结构诊断三类封闭词汇 SHALL 各自提供全量常量（`ElementKind::ALL`（**三值**）/ **`ApiStatus::ALL`** / `DiagnosticKind::ALL`（**十一值**）），且 SHALL 与各自的线格式词函数（`as_str`）逐值对拍。上述常量是**对拍源**：架构会话知识文本（见 `desktop-archi-agent`「架构会话的系统知识注入」）的呈现源是 `archi-knowledge.md`——`kind` 由 `留给判断` 的 bullet 承载（**三值**），`api` 两态语义由散文句承载（`declared` / `none`）；结构诊断全量词表不进知识文本。产品源码 MUST NOT 另手抄词表。
- **知识文本的收窄射程**：架构会话知识文本只对 `kind` 与 `api` 承担语义呈现（`kind` 三值 / `api` 两态）；它**不是**结构诊断词的词汇消费面；新增 `kind` 值而 md 未同步、或 md 多出 `ALL` 之外的值 / 改序时，`kind` 的 md ↔ `ALL` 对拍 MUST 变红；`api` 两态句随知识语料同批维护，三面词汇对拍（`ApiStatus::ALL` ↔ DTO）不读 md。
- **`doc` / `entry` 不进词汇对拍**：两者的值域是任意 repo 相对路径（开放集），不是封闭词汇；知识文本只给纪律句，不给词表。`entry` 的三态是**语义**（未声明 / `"none"` / 有值），不是三个封闭词——MUST NOT 把它做成第四个 `ALL` 常量。

可选字段的**线形态**（缺字段 vs `null`）不在本对拍射程内；本对拍只锚定词汇集。

#### Scenario: 语料含全词汇

- **WHEN** 检查对拍语料
- **THEN** 上述每一词汇至少各一条在场（`kind` 三类元素、`api` 状态两值、**十一类**结构诊断各一坏点、边标记四值、节点标记两值）；语料 MUST NOT 再含「文档诊断」条目；`domain` 零命中

#### Scenario: 三面（诊断 / 工具 / IPC）词汇集相等

- **WHEN** 同一语料分别经进程内诊断集、`archi_detail` 响应与 IPC DTO 投影
- **THEN** 三面枚举出的词汇集完全相等；任一面的缺失项使测试失败并点名缺失词汇

#### Scenario: 新增词汇未同步即红

- **WHEN** 代码新增一个诊断类型或标记值而语料 / 对拍未同步
- **THEN** 对拍失败（词汇集不等），MUST NOT 静默通过

#### Scenario: 知识文本只承载 kind 与 api 语义

- **WHEN** 取架构会话知识文本（`source = "archi"` 的 `preamble` 内容）并检查其中的封闭词汇
- **THEN** 含 `kind` **三值**语义（bullet 逐值）与 `api` 两态语义（`declared` / `none`）；结构诊断全量词表**不得出现**（`syntaxError` / `missingField` / `invalidValue` / `unknownField` / `duplicateElement` / `cycle` / `unknownReference` / `orphanHierarchy` / `dependsOnAncestor` / `entryOutsidePath` / `duplicatePath` 零命中）；`domain` / `INDEX.toml` 零命中

#### Scenario: ALL 与线格式词逐值对拍

- **WHEN** 遍历 `ElementKind::ALL` / `ApiStatus::ALL` / `DiagnosticKind::ALL`
- **THEN** 每一项的 `as_str` 产出唯一且与语料词一致；`ElementKind::ALL` 恰 3、`DiagnosticKind::ALL` 恰 11；新增变体未补入对应 `ALL`（长度断言）时测试红

#### Scenario: api 状态词汇三面在场

- **WHEN** 检查对拍语料与三面投影（进程内诊断集 / `archi_detail` 响应 / IPC DTO）
- **THEN** 三面均含 `declared` 与 `none` 两词；知识文本含 `api` 两态语义句（`declared` / `none`）；删掉 `ApiStatus::ALL` 的一项时三面对拍变红

#### Scenario: 五组词汇与契约判据词汇互不混装

- **WHEN** 审查模型面五组词汇与契约判据面词汇（`ArchiApiFindingKind` 十一值 / `category` 七值）的对拍落点
- **THEN** 前者在 `desktop-archi-model` 的三面词汇对拍内（`vocabulary_test.rs`），后者在 `desktop-archi-api-check` 的词汇对拍内；两处 MUST NOT 互相引用对方的 `ALL`，`WarningKind` 在两处都不出现

### Requirement: 模型写回原语族（元素 / 关系 upsert 与 delete）

`archi` SHALL 提供**模型写回原语族**：纯函数层 `apply_*`（源文本进、改写后的完整源文本出），计划层 `plan_*`（读盘定位 + 纯函数 + 待落盘产物 + 反馈面）。`gate` 改档命令已随字段退役，写回统一经 `ElementSpec` 字段三态：

- **八函数两面**：`apply_element_spec` / `apply_element_delete` / `apply_relation_upsert` / `apply_relation_delete` 为纯函数（零文件系统触碰）；`plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete` 为计划函数（`parse_dir` 结构诊断前置 → 存在性前置 → 读源 → `apply_*` → 填 `hash` → 装反馈面），**零写盘**。写盘单点仍是 `write_atomic`（同目录临时文件 + rename）：壳层命令面与 agent 写工具 SHALL 共用同一实现，MUST NOT 各自复制一份。**删除侧只有一个纯函数形态**：`apply_element_delete(source, &DeleteSet)`（`DeleteSet` = 待删元素 FQN 集 + 待删关系对集），单元素删除是「集合恰一个元素」的退化形态——MUST NOT 保留第二个「只删一个元素」的删除实现。四个 `apply_*` 的产出 SHALL 为「交付文本 + `Reorder`」对（`Reorder` 由规范化产出，见「写入序不变量（本变更新增）」条）——MUST NOT 让消费面自行比对前后文本重算搬迁块。
- **产出形状**：`plan_*` SHALL 返回 `WriteOutcome`——`write: ModelWrite { file, content, hash }`（P3 三元组逐字不变）+ `warnings: Vec<EditWarning>` + `changed: Vec<String>` + `created: bool` + `relations: RelationTally { created, updated, deleted, unchanged }` + `counts: { elements, relations }`（本文件重解析）+ `model: { elements, relations }`（全模型）+ **`reordered: Reorder { moved, blocks }`（本变更新增）**。`changed` SHALL 为**参数面字段名的子集**（实际变化者；空 = 字段零变化——**幂等的可断言形态 = `changed` 为空 ∧ `reordered.moved = 0` ⇔ 产出与源逐字节相等**；`moved > 0` 时产出必与源不同而 `changed` 仍可为空，见「写入序不变量」条）；`relations` 四计数之和 SHALL 恒等于本次 `relations` 入参长度（未给则四项皆 0）；`counts` SHALL 等于写后该文件的重解析计数（表头回填的同一来源）；`model` SHALL 等于前值 ± 本次增量（元素 ±1 或 −子树规模、关系 ±added/−deleted），可对拍写后 `drift` 报告的 `model.elements` / `model.relations`。**`reordered` 恒在场**（`moved = 0` 时也写 `{"moved":0,"blocks":[]}`，MUST NOT 因零值省略该字段，与「投影不补默认值 / 显式字段不省略」同款）：`moved` SHALL 为本次搬迁的**块数真值**（`usize`，永不截断）；`blocks` SHALL 为各搬迁块的**首元素 FQN**（元素面）/ **`from` FQN**（关系面），按文件序、**至多 8 项**（超出即截断——`moved` 仍为真值，MUST NOT 附加「…等 N 项」一类省略文本）。
- **渲染纪律（基线三条逐字保留）**：渲染 SHALL 经 `toml_edit`（解析 → 改 AST → 渲染），MUST NOT 字符串正则替换；改写后**每个元素块 / 关系条目块内部的字节**（键序 / decor / 注释 / 空行）SHALL 原样保留，**块在文件内的相对位置**则由「写入序不变量」决定（那是渲染前对 AST 的位置重编号与成员重排的结果，不是重写块内容）；**既有键序 MUST NOT 重排**——新键追加到元素表尾，新建元素的表按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序整体写出（MUST NOT 为「重排既有元素的键」引入第二份字段序常量）。
- **写入序不变量（本变更新增）**：每次写回的交付文本 SHALL 满足三条不变量——**E1 父先于子**（元素的表在其祖先之后）、**E2 子树连续**（一个元素的全部后代占据紧邻它的连续区间）、**R1 同一 `from` 组连续**（同一 `from` 的关系条目聚成一段）。**规范序**为：元素面 = **DFS + 同层保持首次出现序**（顶级元素按文件出现序；某元素的子元素 = 文件中所有 `<父FQN>.` 直接子，按首次出现序递归展开）；关系面 = **组连续 + 组间保持该 `from` 在文件内首次出现的位置 + 组内序原样**（新边落组尾）；元素区恒在关系区之前（混插形态被理顺）。规范化 MUST 取**最小移动**形式：只搬迁「不在其父子树连续区间内」的元素段与「组分裂」的关系段，同层相对序、组内相对序与块的内部字节逐字保留——**对已满足三条不变量的文件，规范化是 no-op（产出与源逐字节相等）**。实现口径两条：① 元素面的顺序靠**重编号 `position`**（元素区连续分配、关系区在其后连续分配），MUST NOT 靠重排条目；关系面 MUST 真移动 `ArrayOfTables` 成员**并同批重编号**（Vec 序与 `position` 序 MUST 同源，只改一处会让渲染序与读回序打架）；② 规范化发生在 `apply_*` 内、渲染之前，产出的 `Reorder` 随写回结果回传。**射程两条**：**单文件**（元素 MUST NOT 跨模型文件搬迁——一次 plan = 一个 `ModelWrite`）；**表形态**（只对 `[element."<FQN>"]` 形态的元素表动手，内联表形态的条目原样保留、不参与重排）。**零暴露面**：序违例 MUST NOT 变成诊断或 warning（`DiagnosticKind` 十一值 / `ArchiDriftKind` 九值 / `ArchiApiFindingKind` 值集与 `EditErrorKind` 的 23 值面逐字不变，规范化**无 `Err` 臂**），MUST NOT 进入 `finish` 的运行时自证链——序由测试守，一个美观缺陷 MUST NOT 升级为写入失败；MUST NOT 提供任何手动触发入口（无 `archi_sort` 一类工具，含只读预览形态）。
- **三态语义**：可清空位（`entry` / `doc` / `summary` / `path` / `metadata` / 关系 `desc` / 关系 `apis` / 关系 `types`）SHALL 以 `Option<Option<T>>`（或「`Some` 空集合」的同构形态）表达三种意图——`None` = 不动、`Some(None)` = 删键（`path` / `metadata` / `apis` / `types` 以 `Some(空集合)` 表达同一意图）、`Some(Some(v))` = 设值。封闭枚举位（`kind` / `api`）无清空臂：`Some(ApiStatus::Declared)` 是**显式化缺省**，不是清空。MUST NOT 用 `Option<T>` 混过三态，使「不动」与「清空」不可辨。
- **内联出边（本变更新增）**：`ElementSpec.relations: Vec<RelationSpec>`（`{ to, desc, apis, types, action }`）SHALL 在一次元素写回里批量处理出边，四条约束逐条成立——① **同一 `to` 在一批里只出现一次**（重复即 `Err`，否则「先 upsert 后 delete」取决于数组序，语义不可判定；错误定位用 **1 基下标**且与 `action` / `to` 同时出现）；② `action = delete` 项 MUST NOT 带 `desc` / `apis` / `types`（带了即 `Err`——删除动作与字段赋值互斥，静默忽略会让调用方以为赋值生效）；③ **内联边只作用于目标文件**：某条内联边已声明在**别的**模型文件 ⇒ `Err` 点名该文件（一次 plan 只写一个文件，MUST NOT 静默只改同文件那份）；④ **未列出的既有边保持不动**（全量替换会一次漏列即静默删依赖）。内联 `delete` 与独立 `apply_relation_delete` SHALL 共用同一判据与同一文案族（MUST NOT 为内联路径另写「不存在就静默跳过」的宽松版）。
- **自证对象 = 交付文本**：产出顺序 SHALL 固定为「改 AST → 规范化 → 渲染 → 表头计数回填 → 重解析自证零诊断 → 回读逐字段一致」；重解析出任何诊断、或回读值与规格不一致即 `Err` 且零文本产出——MUST NOT 把坏文本交给调用方落盘，MUST NOT 先验后改（被验的文本必须逐字等于交付的 `content`）。规范化的成败**不进**该链：它没有 `Err` 臂，MUST NOT 在自证里断言序。
- **表头计数回填**：目标文件**首部注释块**内的第一处 `（<数字> 元素 / <数字> 关系）`，括号内两个数字 SHALL 按该文件的重解析结果回填；括号外（人工标题与散文）逐字保留；源中无该括号 MUST NOT 新增，首部注释块之外的同形文本 MUST NOT 改动。计数的唯一权威是重解析结果——MUST NOT 另行统计源码行数或表头条目数。规范化 MUST 复用这一函数（重排不改计数，MUST NOT 另写一份）。
- **乐观锁 `expect`**：`plan_*` SHALL 接受可选的 `expect`（目标文件**当前**内容哈希，`sha256:…` 形态）并在读源之后、渲染之前校验：不匹配即 `Err` 且零文本产出（目标文件缺席而给了 `expect` 同判不匹配；`None` = 不校验，不存在「期望文件缺席」这一臂）。`ModelWrite.hash` SHALL 为**写后**内容哈希，与 `drift::file_hash` 同口径（`ModelWrite.hash` 逐字等于把 `content` 落盘后的 `file_hash(file)`），使调用方能把它直接作为下一次 `expect`。三条写面（画布改档 + 两个 agent 写工具）共用同一校验点，MUST NOT 出现绕过 `expect` 的写面分支；规范化落在 `expect` 校验之后、`hash` 计算之前，MUST NOT 改动这条链的顺序。
- **落点（本变更改写）**：既有元素 SHALL 落其声明所在文件（`ElementSpec.file` 给了不同值即 `Err`——迁文件属独立语义）。新建元素的落点按序：① 给了 `file` ⇒ 落该文件（repo 相对、`archi_graph_model_dir` 一级 `*.toml`），且目标文件**不存在**时 MUST 同时给 `create = true`（否则 `Err` 并提示——防拼错名字造出幽灵文件）；② 省略 `file` ⇒ 落**父元素**声明所在文件（祖先须显式声明是既有前置，故「最近已声明祖先」即父元素）；③ 单段 FQN（无父）且省略 `file` ⇒ `Err` 点名需给 `file`（新分层的落点必是人的判断）。MUST NOT 引入「按 `kind` / 首段 FQN 推落点」的约定（文件名里的语义序号工具无法推导，且本仓同文件跨分层元素的反例无法用规则表达）。新建时 `kind` 必填；父元素缺席（会造出 `orphanHierarchy`）、目标 FQN 已在案、落点逃出模型声明目录 ⇒ 一律 `Err`；**模型声明目录缺席**时：`create = true` ⇒ 落点放行（目录与文件的建出归写盘消费面，见 `desktop-archi-agent`「冷启动建模型（无模型目录的首元素写面）」）、`create = false`（缺省）⇒ 仍 `Err`（判据句含「不存在」并指路 `create = true`）——写面不为无 `create` 的路径代建目录。删除与关系两侧另有「元素必须存在」前置：缺席即 `Err` 并附现有 FQN 清单或模型元素总数。**新建元素的 FQN 形态**另有一道写面卫生前置：MUST NOT 含空白 / `"` / `[` / `]` / `#` / 换行（写面要把该串渲染成键，含这些字符会产出一个转义后不可读的键）——该前置只作用于**新建**，既有元素的 FQN 形态仍只由 parser 判，写面 MUST NOT 借此对既有值重做形态校验。
- **删除与级联（本变更改写）**：`plan_element_delete(root, fqn, cascade, expect)`——`cascade = false`（缺省）时「该元素仍有已声明子元素」或「仍被任一关系引用（出边或入边）」即 `Err` 并点名阻塞者（P3 行为逐字保留）；`cascade = true` 时 SHALL 先算**闭包**（子树 ∪ 出入边），再按文件分组：闭包全在目标文件 ⇒ 删净（子树按 FQN 前缀、关系按 `(from, to)` 对）；闭包**跨文件** ⇒ `Err` 点名跨向文件与阻塞项且零文本产出。**`cascade` 的承诺面就是「同一模型文件内」**——MUST NOT 被表述为跨模型文件的级联（一次 plan = 一个 `ModelWrite`、一次原子写；多文件事务无解，拒绝并点名优于半成功）。
- **关系落点**：新关系 SHALL 落 `from` 元素声明所在文件；`from` / `to` 端点元素缺席即 `Err` 并点名缺失端；既有 `(from, to)` 走更新（改 `desc` / `apis` / `types`）而非重复追加；模型面同一 `(from, to)` 多处声明即 fail-closed（既有裁定逐字保留）。新建关系条目 SHALL 按 `from` / `to` / `desc` / `apis` / `types` 的键序渲染（缺省字段不写行；空集合 = 删键，MUST NOT 写成 `= []`），并在写入后落入其 `from` 组的组尾（不是条目数组尾部）——这是 R1 的直接后果，MUST NOT 被实现成「先追加后人工排序」。
- **值域与形态判据归既有单点**：`kind` / `api` 的非法值由封闭枚举 + IPC 反序列化拒绝（列全合法值的文案归 serde），写面 MUST NOT 重写一份值域表；`path` / `apis` / `types` / `entry` / `doc` 的形态仍由 parser 判（写面 MUST NOT 重写第二份形态判据，含跨清单同名），越界值经自证链以结构化诊断落地并令写回失败。
- **错误面**：所有失败 SHALL 为封闭枚举 `EditErrorKind`（附 `ALL`，本变更由 19 值扩为 **23** 值：新增「内联 `delete` 项带字段」「同批重复 `to`」「级联闭包跨文件」「内联边声明在他处」四条）+ 事实段组成的 `EditError`，`message()` 形态恒为「判据句：当前事实 + 下一步」；壳层与工具面经 `EditError::message()` 映射进既有 `Result<T, String>` 错误面。MUST NOT 出现裸 `String` 错误的第二路径；`ALL` 与 `criterion()` 的 `match` 分支集合 SHALL 逐值相等（新增变体未同批补 `ALL` 即测试红）。**本 change 零新增变体**：23 值面不变；`RelationDeleteHasFields` 的判据句由「desc / apis」扩为「desc / apis / types」，其余判据句逐字不变。
- 该族 MUST NOT 触碰文件系统的**写**动作（读盘归 `plan_*`，写盘归消费面）；`archi` 内 MUST NOT 出现写盘调用。判定域既有边界不变：零 spawn、零 Tauri、零 store、零 `workflow` 依赖。

#### Scenario: 写回保留注释与其余内容

- **WHEN** 对含注释、空行与多个元素的源文本把 `Backend.Core.Billing` 的 `summary` 由旧值改为新值
- **THEN** 返回文本中该元素 `summary = "<新值>"`，其余元素、注释、空行与键序逐字保留（例外仅两处：首部注释块的 `（N 元素 / M 关系）` 计数括号按重解析结果回填；块的相对位置按「写入序不变量」归一）；再解析该文本得到新值且零诊断

#### Scenario: 元素缺席分两路

- **WHEN** 以不存在的 FQN 且不给 `kind` 调 `plan_element_upsert`；另以不存在的 FQN 调 `plan_element_delete`
- **THEN** 前者 `Err`（判据句点名新建缺 `kind`，事实段点名该 FQN 不在案——缺席在 upsert 里是**新建分支**，不是错误本身）；后者 `Err`（判据句点名元素不存在，事实段列出模型现有 FQN 清单或元素总数）；两者零文本产出

#### Scenario: 渲染不可解析或回读不一致即不产出

- **WHEN** 渲染路径产出的文本无法被解析器读回，或回读到的字段值与规格不一致
- **THEN** 返回 `Err` 且不产出任何待落盘文本（自证不可解析即失败、回读不一致即失败），调用方零写入

#### Scenario: 三态逐位可辨

- **WHEN** 对同一元素分三次调用 `plan_element_upsert`，依次传 `summary = None`、`summary = Some(None)`、`summary = Some(Some("一句话"))`
- **THEN** 第一次该键字节不变；第二次该键从源中消失；第三次写入新值；`path` / `metadata` 以 `Some(空集合)` 表达清空（回读为空数组 / 空表、键不在源）；`api = Some(ApiStatus::Declared)` 写显式 `api = "declared"` 行而非删键

#### Scenario: 新建元素按父元素落点与规范字段序

- **WHEN** 对一个缺席 FQN（父元素已在案）省略 `file` 调 `plan_element_upsert`；另给 `file`（模型声明目录一级、文件已存在）与 `file`（文件不存在 + `create = true`）各调一次；再对一个单段 FQN 省略 `file` 调一次
- **THEN** 前者落父元素所在文件、新增一张 `[element."<FQN>"]` 表、字段按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序写出（该表按 E1 / E2 落在其父的子树区间内——父的子树区间已是文件尾时 `reordered.moved = 0`，其后再有兄弟元素时 `moved ≥ 1`）；第二个改既有文件；第三个在 `file` 不存在且无 `create` 时 `Err` 并提示 `create = true`，给了 `create` 则新建文件且表头为 `# <名>（1 元素 / 0 关系）`；第四个 `Err` 点名需给 `file`。缺 `kind`、父元素缺席、FQN 已在案、落点逃出模型声明目录、模型声明目录缺席且 `create = false`、FQN 含空白 / 引号 / 方括号 / `#` / 换行——各返回 `Err` 并点名成因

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

- **WHEN** 在表头写 `（9 元素 / 10 关系）` 而文件内实为 8 元素 10 关系的临时模型上做一次元素删除；另对计数准确的本仓模型做一次「把 `summary` 改成其当前值」的写回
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

- **WHEN** 对含 1 处 E2 断裂（`Desktop.Views.Changes` 的三个子元素被追加到整个 `Views` 组之后）的 `06-frontend` 形态源做一次「`summary` 改成其当前值」的写回；另对六个合规文件各做一次同样的写回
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

#### Scenario: 模型声明目录缺席按 create 分叉

- **WHEN** 在模型声明目录不存在的根上，分别以 `create = true` 与省略 `create`（`false`）对单段 FQN + 显式 `file` 调 `plan_element_upsert`
- **THEN** 前者 `Ok`（`created = true`，`changed` 覆盖给予的字段；plan 层零文件系统写——目录与文件的建出归写盘消费面）；后者 `Err`（`TargetInvalid`，判据句含「不存在」并指路 `create = true`），零文本产出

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

命令层 SHALL 提供七个命令，全部为薄包装（沿「三件事纪律」：解析入参 → 调 `archi` / store → 映射错误），MUST NOT 承载领域规则（投影、诊断、diff、API 求差全在 `archi`）：

| 命令 | 入参 | 出参 / 语义 |
|---|---|---|
| `archi_graph` | `root` | `ArchiGraph`：正常态（元素 / 关系 / 标记；元素投影 `ArchiElement` 含 `doc` 模型拷贝，`api = declared` 者恒 `null`；关系投影 `ArchiRelation` 含 `apis` 与 `types` 模型拷贝）或停摆态（诊断清单、零图数据） |
| `archi_module` | `root` + `element` | `ArchiModulePage`：`{ detail, slice, rollup }` 三段嵌套——`detail` 为 `ArchiModuleDetail`（与 agent 工具同一投影）：元素 + 邻接 + 子元素 + **`doc`（单值，仅 `api = none` 有值）** + **`api`（并列字段）** + **`fileHash`（声明文件单文件内容哈希）**；`slice` 为子树切片 `{ elements: ArchiElement[], relations: ArchiRelation[] }`；`rollup` 为汇总组 `{ outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] }`（`ArchiRollupGroup = { target, description, apis: String[], types: String[], edges: { from, to }[] }`）；无 `counts`、无 `truncated`（IPC 不截断，长度直接可得）；`docs` 与 `warnings` 两个位次已退役 |
| `archi_change_summary` | `root` + `change_id` | `Option<ArchiChangeSummary>`：以 change 记录解析 worktree（归档 change 回落主仓根），两侧模型结构 diff；模型目录缺席或两侧等价 → `null` |
| `archi_drift` | `root` + `mode` | `ArchiDriftReport`：全量 / 增量两模式同源判定（`mode` = `full` \| `incremental`）；命令层零判定规则 |
| `archi_file_tree` | `root` | `ArchiFileTree`：仓库源文件与模块根的扁平条目投影（左栏文件树，契约归 `desktop-archi-file-tree`）；结构诊断非空 → `Err` |
| `archi_api_check` | `root` | `ArchiApiCheck`：两类生成物与契约渲染结果的**三类差异**（`mismatched` / `orphaned` / `missing`）+ `meta`；零写盘（契约归 `desktop-archi-contract-panel`） |
| `archi_api_generate` | `root` | `ArchiApiWriteOutcome`：把应生成物写盘（`written` / `unchanged` 两列）；**只增只改、从不删文件**；结构诊断非空 → `Err` 且零写盘 |

原 `archi_relation` 命令（`root` + `from` + `to` → `ArchiRelationDetail`）与其出线类型 `ArchiRelationDetail` 已随点边面板退役（理由与迁移见 `desktop-archi-canvas`「关系信息面板（RelationInfo）与边点击」的 REMOVED 条）：IPC 面不再有边事实取样命令，边事实的消费者为漂移对账与 agent 面 `archi_trace(edge)`（共用 `edge_facts` 单点）；模型写工具 `archi_relation`（agent 面工具名）不受影响。

文档正文读取 SHALL 由通用 `commands::fs::read_file`（见 `desktop-file-read`）按绝对路径承担：架构域不持有专用文档读取命令，原 `archi_read_doc`（关联集成员校验 + 读盘）与关联集路径集函数 `dto::linked_doc_paths` 均已退役。

- 全部命令 SHALL 带显式 `root`（MUST NOT 依赖「当前选中 change」一类隐式上下文）；错误面 SHALL 为 `Result<T, String>`（沿既有命令面口径）。
- `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` MUST NOT 写盘；写命令 SHALL 恰为一条——`archi_api_generate`（只写四类生成物，零删除），其余六条 MUST NOT 触碰磁盘。
- **`archi_module` 的 `fileHash` 并列字段**：`ArchiModuleDetail.fileHash: String`（`sha256:<hex>`）SHALL 为「该元素声明文件的当前内容哈希」，与 `drift::file_hash` **同一函数产出**（命令层零新增计算逻辑，投影在 `dto::module_detail` 内完成）。它是 agent 写工具 `expect` 的**读侧闭环**——同一字段名、同一函数、同一前缀；MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合，非同粒度），MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。薄概览条目 MUST NOT 携带该字段。
- **`archi_module` 的 `slice` 与 `rollup` 嵌套段（本变更）**：`slice` SHALL 为 `subtree_slice` 的投影（`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边），`rollup` SHALL 为 `subtree_rollup` 的投影（`outgoing` / `incoming` 两组汇总组，与 agent 工具 `archi_detail` 的 `dependsOn` / `dependedBy` 同源同序）；两段 MUST NOT 带 `counts` / `truncated`（IPC 不截断），MUST NOT 含画布桶（inside / outgoing / incoming 三分桶是视图派生，IPC 只投影领域概念）；`rollup` 的 `description` / `apis` / `types` / `edges` 计算在 `core/archi` 单点完成（见「子树邻域原语单点（subtree_slice / subtree_rollup）」），命令层与 `dto` 零重组；投影复用 `dto::module_detail` 的**同一次 load**（拆 `module_detail_from(loaded, …)` 两入口共用）。
- `archi_api_generate` 只在 `mode = incremental` 的前端调用路径出现（生成权限归 `desktop-archi-contract-panel`）。
- 七个命令 SHALL 登记进命令清单并随 `bindings:export` 生成到 `bindings.ts`（再生成后入库，过期由提交前 `git status` / `git diff` 人工核对——零 diff 守卫已退役，`check` 链只前置重导出、不做生成物比对）。命令清单与出线类型清单的机械守卫（`bindings/mod_test.rs`）SHALL 在同一 change 内随动（条数断言只作清单长度连带核对，MUST NOT 作为语义判据）。**本变更命令面 8 → 7**（`archi_relation` 退役、零新增命令）；出线 DTO 面按 `desktop-ipc-type-bindings` 同批：新增 `ArchiModulePage` / `ArchiRollupGroup`、删 `ArchiRelationDetail`；`ArchiDriftKind` 仍十值、其余封闭词汇零变化。
- **`ArchiElement.doc` 的授权进场口径**：判据 / 纳管 / 检索的入参是 `ArchiElement` 而非模型 AST，故 `paths::carrier_path`、`api::doc_facts`、`api::gating_findings` 的 `none` 支与 `check` 的两支求值都只能从该字段取 `doc` 事实——它是**同一事实的投影拷贝**，不是第二个事实源：与 `ArchiModuleDetail.doc` 同值同源（均拷自模型 `doc` 原文），`api = declared` 元素恒 `null`；`ArchiElementBrief` MUST NOT 带 `doc`（薄条目仍只有 `fqn` / `kind` / `api` / `summary` / `hasPath` 五项），`ArchiApiRef` 逐字不变。
- **`ArchiRelation.apis` / `ArchiRelation.types` 的授权进场口径**：画布侧需要「这条边声明了哪几个名字」才能在点开前先呈现声明清单（两张清单并列），故 `ArchiRelation` SHALL 带 `apis: Vec<String>` 与 `types: Vec<String>`（模型字段的拷贝、缺省空数组、**字段不省略**）；两者都是**同一事实的投影拷贝**，不是第二个事实源，投影 MUST NOT 归一 / 排序以外的改写（顺序由模型原文保留，比对在 `archi` 判定侧做）。`modelFile` / `modelLine` MUST NOT 随这两个字段一起进 `ArchiRelation`（`ArchiRelationDetail` 已退役、无出线位）；组级并集（去重 + 字典序）只在 `subtree_rollup` 的 `RollupGroup.apis` / `.types` 里计算，不改变 `ArchiRelation` 的原文拷贝。
- **`archi_module` 的 `api` 并列字段**：`ArchiModuleDetail` 的并列字段 `api`（`ArchiElement` 与薄概览条目同步带 `api` 状态），语义为「该元素的契约是否在案」——按 `<archi_models_dir>/<分层目录…>/<叶段>.md` 约定定位（模型声明迁入 `graph/model/` 后，`models/` 即契约资产目录，契约落其 `<分层目录…>/` 子目录内），文件不存在即 `status = none`（零配置，且「有契约 / 无契约」成为可枚举事实）。字段结构与定位规则定义归 `desktop-archi-api`，本能力只登记「`archi_module` 出参形状扩展、命令层仍零领域规则」。该字段 MUST NOT 承载协议正文（契约正文与模块文档正文同一通路：由调用方经 `read_file` 自取）。
- **`archi_module` 的 `doc` 并列字段**：`ArchiModuleDetail.doc: Option<String>` 为 repo 相对 POSIX 路径单值（无 `title` / `kind` / `source`），**只有 `api = none` 元素会填**；`api = declared` 元素的入口文档走既有 `api.contractPath`，MUST NOT 在 `doc` 里重复出线（否则元素信息面板会出现两条入口文档）。

#### Scenario: 读命令零写盘

- **WHEN** 依次调用 `archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check`
- **THEN** 磁盘字节零变化（模型、源码、文档与四类生成物均只读）；取数结果与 `archi` 投影逐字段一致（命令层零改写）

#### Scenario: doc 单值与 docs 退役在出参可辨

- **WHEN** 分别对 `api = none` 且声明了 `doc` 的元素、`api = none` 未声明 `doc` 的元素、以及 `api = declared` 的元素调用 `archi_module`
- **THEN** 前者 `detail.doc` 为该路径串；中者 `detail.doc = null`（字段不省略）；后者 `detail.doc = null` 且入口文档只经 `detail.api.contractPath` 出线；三者响应内 MUST NOT 出现 `docs` 数组、MUST NOT 出现 `warnings` 数组

#### Scenario: 元素投影携带 doc 模型拷贝

- **WHEN** 分别取 `archi_graph` 的 `elements[]`、`archi_module` 的 `detail.element`，以及**薄概览条目**（`ArchiElementBrief`，本仓由 `archi_search` 出线；agent 侧 `archi_detail` 已不出薄概览）
- **THEN** 前两者的元素对象均含 `doc` 字段：`api = none` 者为模型原文、`api = declared` 者为 `null`（字段不省略），且 `archi_graph` 与 `archi_module` 对同一元素给出同一个值；薄概览条目零 `doc` 字段（五项不变）

#### Scenario: 关系投影携带 apis 与 types 模型拷贝且不带声明行号

- **WHEN** 取 `archi_graph` 的 `relations[]`（某元素对模型写了 `apis = ["AgentInput", "SessionPanel"]` 与 `types = ["ArchiGraph", "ArchiRelation"]`），并审查命令清单与 `bindings.ts` / `bindings.zod.ts`
- **THEN** `ArchiRelation.apis` 与 `ArchiRelation.types` 逐字等于模型原文（字段不省略，空则 `[]`），且 MUST NOT 含 `modelFile` / `modelLine`；`archi_relation` 命令与 `ArchiRelationDetail` 在命令清单与两份绑定产物零命中；模型未写 `apis` / `types` 的边两数组为 `[]`（不省略）

#### Scenario: 模型写回原子与零残留

- **WHEN** 通过 `archi_api_generate` 与 agent 写工具写模型 / 生成物，失败路径分别注入
- **THEN** 前者目标行变为新档位且其余内容与注释逐字保留（唯一例外：首部注释块的「（N 元素 / M 关系）」计数括号按重解析结果回填，计数本就准确时零差异）；后者显式 `Err` 且该文件字节零变化（校验先于任何写动作）

#### Scenario: archi_module 出参带 api 并列字段

- **WHEN** 调用 `archi_module(root, element = "Backend.Infra.ArchiRuntime")`（该元素契约在案）与另一无契约元素
- **THEN** 前者 `detail.api.status = "declared"` 且 `contractPath` / `schemaPath` 指向 `<archi_models_dir>/Infra/` 下的实际文件；后者 `detail.api.status = "none"` 且三个路径字段为 `null`；两者其余字段（元素 / 邻接 / 子元素 / `doc` / `fileHash`）语义按本条要求，命令总数恰为七条

#### Scenario: fileHash 与写工具一致

- **WHEN** 对同一元素分别取 `archi_module` 的 `detail.fileHash` 与 `drift::file_hash(该元素声明文件)`
- **THEN** 两者逐字相等（同函数同前缀）；把 `archi_drift` 报告的 `modelHash` 与之比较则不等（不同粒度，MUST NOT 互比）；命令层零新增哈希实现

#### Scenario: 七命令在册且恰一个写面

- **WHEN** 审查 `all_commands!` 的 archi 段与 `bindings.ts` 的 typed 包装
- **THEN** archi 段恰七条（`archi_graph` / `archi_module` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate`），每条各有对应包装；`archi_relation` / `archiRelation` 零命中；源码中含写盘调用的命令恰为 `archi_api_generate` 一条；`bindings.ts` 经 `bindings:export` 生成

#### Scenario: archi_module 返回页三段嵌套

- **WHEN** 调用 `archi_module(root, element = "Backend.Core.Archi")` 并审查响应键集
- **THEN** 顶键恰为 `detail` / `slice` / `rollup`（嵌套，不平铺）：`detail` 含既有 `ArchiModuleDetail` 全部字段；`slice.elements` 为子树 T 成员与跨界端点、`slice.relations` 为触及 T 的叶子边；`rollup.outgoing` / `rollup.incoming` 为汇总组数组（组含 `target` / `description` / `apis` / `types` / `edges`）；响应内零 `counts`、零 `truncated`

#### Scenario: archi_module 与 archi_detail 同源

- **WHEN** 对同一元素分别取 `archi_module` 的 `rollup` 与 `archi_detail` 的 `dependsOn` / `dependedBy`
- **THEN** 两侧组数、组目标与 `description` 拼接串逐组相等（`rollup.outgoing[i].target === dependsOn[i].target`、`incoming[i].target === dependedBy[i].source`）；`slice.relations` 与 `archi_graph.relations` 的对应叶子边 `apis` / `types` 逐字一致；两命令各自只调一次模型 load 的投影入口（`module_detail_from` 共用）

#### Scenario: archi_relation 命令与详情类型退役

- **WHEN** 审查命令清单、`bindings.ts` / `bindings.zod.ts` 与 `core/archi` 出口面
- **THEN** `archi_relation` 命令与 `archi_relation_inner`、`commands/mod.rs` 的注册行、`relation::relation_detail`、`dto::ArchiRelationDetail` 均零命中；`relation::edge_facts` 仍在出口面并供 `archi_trace(edge)` 与漂移对账复用（`api/naming.rs` 与 `drift/mod.rs` 的两消费面措辞改 `edge_facts`）；agent 写工具 `archi_relation`（工具名）不受影响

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
- **降噪不变式**：`action = upsert` 时，warnings 的 kind 集合 SHALL ⊆ 由 `changed` 诱发的 kind 集合（`created = true` 视为全字段变化）——`noPath` / `pathNotFound` / `duplicatePath` 只由 `path`（或 `kind` / `entry`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由 `created` 诱发；**只改 `summary` / `metadata` / `doc` ⇒ warnings 恒空**。`action = delete` 时仅允许第 5 条。第 6 条的诱发面 MUST NOT 另立开关：与其他两条路径类判据同族，共用 `path_induced`（`entry` 变动并入该族）。
- **不改判据面**：这六条 MUST NOT 进入 `ArchiDriftReport`（不进 `errors` / `warnings` / `apiFindings`、不影响 `status` / `passed`），MUST NOT 让 `ArchiApiFindingKind` / `ArchiDriftKind` 扩张（词汇组仍是十一值 / **九值**）；`DiagnosticKind` 的两新值是**装载期**词汇，写面只是借用同一个词。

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

- **WHEN** 对同一元素分别只改 `summary`、只改 `metadata`，再改 `path`
- **THEN** 前三次 warnings 均为空；第四次含 `path` 诱发的条目；任意一次 upsert 的 warnings kind 集合都不超出 `changed` 诱发集合（`created` 情形除外）

#### Scenario: 判据面零变化

- **WHEN** 对同一模型分别取写工具响应的 warnings 与 `archi_drift` 报告
- **THEN** 报告的 `status` / `passed` / `apiFindings` / `warnings` 不因写面 warnings 变化；`ArchiApiFindingKind::ALL` 为**十一值**、`ArchiDriftKind::ALL` 为**九值**、`DiagnosticKind::ALL` 为**十一值**；源码中 `edit/` 目录零 `drift::check` 引用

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
