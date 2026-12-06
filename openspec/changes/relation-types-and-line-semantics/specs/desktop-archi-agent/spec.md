# desktop-archi-agent Specification（delta: relation-types-and-line-semantics）

## Purpose

把 `types` 接到 agent 写面：`archi_element.relations[]` 与 `archi_relation` 各增一个三态字段，`archi_scaffold` 草稿增一行 `# types` 纪律；错误文案与 `changed` 子集同步。工具矩阵、档位、写权、知识骨架（体量锚）全部零改动。

## MODIFIED Requirements

### Requirement: archi_scaffold 只读工具的新元素模板契约

SDK 引擎 SHALL 提供专用只读工具 `archi_scaffold`（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验），语义为**给字段词典**（要写新元素但记不住字段形态）——草稿同时是最新字段面的可抄改模板，一个工具一个形状（MUST NOT 另设 `mode = "draft" | "dict"` 双形态，亦 MUST NOT 改出纯 Markdown 词典）：

```jsonc
{ "name": "archi_scaffold",
  "parameters": { "kind": "可选。元素 kind 三值之一（值集由 ElementKind::ALL 派生）；省略取 composite" } }
```

- **值集封闭且派生**：`kind` 的合法值 SHALL 由 `ElementKind::ALL` 派生（MUST NOT 手抄三值）；词汇外值 SHALL 以 `is_error` 回灌并**点名**合法值（MUST NOT 静默退化为缺省）。
- **缺省档随 `domain` 退役换面（本变更）**：缺省值 SHALL 为 `composite`——`domain` 退役后它是唯一的纯分层容器（P6 之后 `composite` 亦可持 `path`），也是「只给字段词典、不预设这是编译单元」的最中性取值；参数 `description`、工具描述、执行体的 kind 解析缺省与草稿 `__KIND__` 替换 SHALL 同批换，MUST NOT 残留「省略取 domain」。
- **响应形状**：`{ "draft": "<TOML 片段>" }`——**一段**元素表模板，字段按模型字段面顺序列出（`kind` 实值；`gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 以注释行给出并各附一行纪律），另附一条 `[[relation]]` 模板注释。字段顺序 SHALL 与 `archi::parse::ELEMENT_FIELD_NAMES` 同序（= `RawElement` 声明序，见 `desktop-archi-model`「元素字段面的机器可读清单」）。
- **描述面不枚举字段名**：工具定义（`mount.rs` 的 `archi_scaffold_definition()`）的描述 SHALL 以词典措辞表述（「字段词典 / 逐字段一行纪律 / 值域 / 关系五键」），MUST NOT 内联枚举具体字段名（如「字段序 / 内联 `metadata` / `path` 必填提示 / 关系模板」）——枚举会随字段面扩容静默陈旧，与 `archi_module` 描述「MUST NOT 复制字段语法长表」同一条纪律。
- **字段词典语义（每个字段一行纪律）**：草稿 SHALL 对八个字段面字段逐一到场并各给一行纪律，覆盖四类事实（字段各取其一或多项）——① 值域（`kind` 三值语义 / `gate` 三值 / `api` 二值）；② 缺省档与三态（`gate` 缺省 `off` / `api` 缺省 `declared` / **`entry` 三态：省略 = 设计阶段、`"none"` = 明说无入口、有值 = repo 相对 POSIX + 源扩展名且 MUST 落在 `path` 范围内** / `doc` 选填）；③ 基数与形状（`path` 随 `kind` 的基数与**覆盖范围**语义、`./` 前缀、目录尾 `/`、文件到扩展名）；④ 单值性（`entry` / `doc` 是单值）。纪律 MUST 与模型侧判据同源：`metadata` SHALL 写明值 MUST 是字符串（数字 / 布尔等非字符串值被拒）；关系 `apis` SHALL 写明四条——只写名字（禁签名 / 类型形状 / `::` 限定路径 / 空白）、逐项非空、同名不重复、`apis = []` 与省略同义（显式空数组被拒）；关系 `types` SHALL 写明同款四条并追加第五条——**与 `apis` 同名即被拒（跨清单同名）**，且 `apis` 与 `types` 允许同时非空；「生成物面留空」与「差额看 `archi_drift`」两句在两张清单的纪律里各出现（同一句，不写第二份判据）。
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

#### Scenario: metadata 与 apis / types 的值面纪律在场

- **WHEN** 审查草稿的 `metadata`、关系 `apis` 与关系 `types` 三段注释
- **THEN** `metadata` 段含「值 MUST 是字符串」与「非字符串值被拒」，且「子表与内联表等价」仍在场；`apis` 段含「只写名字」「逐项非空」「同名不重复」「`apis = []` 与省略同义」「显式空数组被拒」「生成物面留空」「`archi_drift`」；`types` 段含同款四条 + 「与 `apis` 撞名被拒」+「生成物面留空」+「`archi_drift`」；`entry` 的注释行以 `# entry：` 起首且含「单值」（`doc` 行的「单值」MUST NOT 顶替它）；四段均不点名诊断词

### Requirement: archi 写工具面（元素 upsert / delete 与关系 upsert / delete）

SDK 引擎 SHALL 提供两个专用**写**工具（不在七通用工具 `TOOL_NAMES` 封闭集内，经注入面的工具名字清单受控下发，且经 `mount::lookup` 成员校验）：`archi_element`（元素 upsert / delete，可内联出边）与 `archi_relation`（单条关系 upsert / delete）。执行体 SHALL 在 `sdk/archi_tool.rs` 的 `ArchiContext`（第六、七臂），与五只读工具共用同一 per-turn 上下文与同一 `cap_result` 上限单点：

```jsonc
{ "name": "archi_element",
  "action":   "必填，封闭二值：upsert / delete",
  "element":  "必填，元素完整 FQN",
  "kind":     "enum ← ElementKind::ALL；新建必填，已存在时省略（给了即 ElementAlreadyExists）",
  "gate":     "enum ← GateTier::ALL", "api": "enum ← ApiStatus::ALL",
  "path":     "string[]（不传 = 不动；空数组 = 清键）",
  "entry":    "string | null（null = 清键）", "doc": "string | null",
  "summary":  "string | null", "metadata": "object<string,string>（空对象 = 清键）",
  "relations": "[{ to（必填）, desc?, apis?, types?, action? }]（缺省 action = upsert，另一值 delete）",
  "expect":   "sha256:<hex>（可选：目标文件当前内容哈希；省略 = 不校验）",
  "file":     "模型声明目录一级 *.toml（新建落点覆盖；既有元素只允许同值）",
  "create":   "bool（新建文件需显式许可；缺省 false）",
  "cascade":  "bool（仅 action = delete；缺省 false）" }

{ "name": "archi_relation",
  "action": "必填，upsert / delete", "from": "必填", "to": "必填",
  "desc":   "string | null", "apis": "string[]", "types": "string[]", "expect": "sha256:<hex>（可选）" }
```

- **平铺 schema、逐字段 `description`**：两工具的 `parameters` SHALL 为平铺对象（MUST NOT 用 `oneOf`，MUST NOT 把元素面与关系面合成一个工具——两面字段完全不相交，合一只能靠大量互斥可选位）；每个字段的 `description` SHALL 写明缺省与陷阱（`path` 的基数随 `kind`、`metadata` 值须为字符串、`relations[].action` 缺省 `upsert`、`cascade` 仅 delete、`doc` 仅 `api = none` 可写、`file` 缺省落父元素文件、`apis` / `types` 均为「省略 = 不动，`[]` = 清键」且 delete 项不得携带）。
- **值集派生**：`action`（二值）/ `kind` / `gate` / `api` / `relations[].action` 的合法值 SHALL 由封闭词表派生（`ElementKind::ALL` / `GateTier::ALL` / `ApiStatus::ALL` / 两处二值词表），MUST NOT 手抄字面量。
- **下发面**：两工具 SHALL 只在 `(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` 与 `source = "archi"` 臂下发（矩阵见「archi 工具面注入与 (phase, role) 矩阵」）；其余相位与来源 MUST NOT 下发，调用由成员校验拒绝。
- **档位**：两者 SHALL 归 `ToolTier::Write`（`default` 档拒绝、`acceptEdits` / `bypassPermissions` 放行）——与 `write` / `edit` 同档；MUST NOT 为两者单开档位。
- **写面语义全在 `desktop-archi-model`**：三态（省略 = 不动 / `null` = 清空 / 值 = 设值）、内联出边的四条约束、落点四情形、`cascade` 的**单文件闭包**、`expect` 乐观锁与 `hash` 回传、**写入序不变量（子树连续 / 关系组连续 / 新边落组尾）**，SHALL 由 `archi::edit` 的写回原语族承载；本工具 MUST NOT 自拼 TOML、MUST NOT 重实现任一判据（含 `path` 形态、`kind × path` 基数、`apis` / `types` 值面与跨清单同名），MUST NOT 自行计算搬迁块。执行体 SHALL 只做「入参 → `ElementSpec` / 关系三态 → `plan_*` → 落盘 → 响应装配」。
- **落盘单点**：执行体 SHALL 以 `write_atomic` 单点落盘（临时文件 + 重命名，与壳层命令面共用同一实现），MUST NOT 复制第二份「临时文件 + rename」逻辑，MUST NOT 在 `archi` crate 内出现写盘调用。
- **写保护射程**：解析出的目标文件 SHALL 过**同一** `ProtectRules`（内置 → 会话 → 用户三段序、首命中即拒、拒串沿用既有族），判定细则归 `desktop-write-protection`「会话级写入禁区（相位锁）」；MUST NOT 另立规则集或第二份文案。
- **成员校验与上下文**：两工具 SHALL 走既有成员校验（调用名 ∉ 本轮 definitions ⇒ `tool_unavailable` + `is_error` 回灌，run 不中断）；archi 上下文铸造判据 SHALL 由「名字清单含任一 archi 工具名」表达（七名逐一在场，MUST NOT 漏掉新增两名）。
- **工具描述面（本变更由三件事扩为四件事）**：两工具的描述 SHALL 说明——① 写盘是原子的且**坏文本不可产出**（自证链，零落盘）；② `expect` 的用法与 `hash` 的闭环（「上一轮响应的 `hash` 或 `archi_module` 的 `fileHash` 可直接作 `expect`」）；③ `cascade` 只作用于**同一模型文件**内的子树与边；④ **写入会把目标文件归一到规范序**（子树连续 + 关系组连续，见 `desktop-archi-model`「写入序不变量」）——手改拆开的子树会在下一次工具写时被合回，顺带搬家的块经响应 `reordered` 报出（`moved` 真值、`blocks` 有界）。描述 MUST NOT 复述字段形态长表（形态归 `archi_scaffold` 词典与参数 `description`），MUST NOT 教学规范序算法。

#### Scenario: 两写工具在册且档位与下发面对齐

- **WHEN** 审查挂载清单与三个写权装配面的 definitions
- **THEN** `archi_element` / `archi_relation` 均在册且 `ToolTier::Write` / `ToolExec::Archi`；`(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `source = "archi"` 四处 definitions 含两者，`RunStarted.tools` 逐名一致；`(implement, executor)` / `(dev-design, evaluator)` / `(code-analyze, evaluator)` / `explore` / `debug` 零下发且调用被成员校验拒绝（`default` 档下写权相位调用亦被档位拒绝——与 `write` 同款）
- **AND** 五只读工具的档位与下发面逐字不变

#### Scenario: 元素 upsert 走通工具面

- **WHEN** 调 `archi_element { action: "upsert", element: "Backend.Core.Billing", kind: "module", path: ["./src-tauri/crates/core/billing/src/"], summary: "计费域" }`
- **THEN** 模型文件新增该元素表（字段按 `kind` / `gate` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序），响应含 `created = true`、`changed` 覆盖给予的字段、`file` 落父元素所在文件、`hash` 为新值、`reordered.moved ≥ 1`（该元素的父已有后续兄弟，故新表被规范到父的子树区间内）；再以同值调一次 ⇒ `created = false`、`changed = []`、`reordered.moved = 0`、盘上字节零变化

#### Scenario: 内联出边与独立关系工具等价

- **WHEN** 对同一 `(from, to)` 分别用 `archi_element { relations: [{ to: X, desc: "…", apis: ["A"], types: ["T"] }] }` 与 `archi_relation { action: "upsert", from, to, desc: "…", apis: ["A"], types: ["T"] }`
- **THEN** 两者产出的模型文本**逐字节相同**（同一 `apply_*`），两响应的 `reordered` 也逐字段相同（元素面首元素 FQN 与关系面 `from` FQN 各自口径）；`relations` 四计数与入参数组长度守恒；内联边已声明在**别的**模型文件时前者 `Err` 点名该文件并指向 `archi_relation`，后者照常改写

#### Scenario: 级联只作用于同一模型文件

- **WHEN** 对含子元素与出入边、且整棵子树全在同一文件内的元素调 `archi_element { action: "delete", cascade: true }`；另对一个子元素或某条边声明在**另一**模型文件的元素作同样调用
- **THEN** 前者删净子树与相关边、该文件表头计数随动、其余内容逐字保留；后者 `Err` 点名跨向的文件与阻塞项、**零落盘**（盘上字节零变化）

#### Scenario: 值域与上限在入参面即拒

- **WHEN** 分别以 `action: "patch"` / `kind: "service"` / `gate: "high"` / `relations: [{ to: X, action: "keep" }]` / `cascade: true` 配 `action: "upsert"` / 超过八行上限的任一字段（含 `relations[].types` 33 项、单名 129 字符）调用两工具
- **THEN** 一律 `Err` 且**零落盘**；值域错误点名该参数的合法值（由 `ALL` 派生），上限错误点名字段与上限值；`default` 档下更早由档位拒绝

#### Scenario: 描述面四件事齐备且不教算法

- **WHEN** 取两工具的 `description`
- **THEN** 各含「坏文本不可产出」「`expect` / `hash` 闭环」「`cascade` 同一模型文件内」「写入归一到规范序 + `reordered`」四组要点；零字段形态示例（`kind = ` / `[[relation]]` / `path = [` / `metadata = {`）、零规范序算法描述（不含「DFS」「`position`」「`ArrayOfTables`」一类实现词）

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
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` / `types` 的子集。**`changed` 空而盘上字节变化是正当形态**（首次把含历史错位的文件规范化），判据取 `changed` 空 **且** `reordered.moved = 0`。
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
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` ≤32 × ≤128 / `relations[].types` ≤32 × ≤128（两处参数面的 `types` 共用同一上限）/ `summary`·`desc` ≤512 / `entry`·`doc` ≤1024 / `file` ≤256）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。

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

### Function: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `RelationWriteInput` | 改 | 增 `types: Option<Vec<String>>`；`parse` 用 `optional_text_list` 走与 `apis` 同一套 E1 上限 |
| 内联 `relations` 解析 | 改 | 每条内联边增 `types`（三态）；`action = delete` 项带 `types` 即 `Err`，文案「不得带 desc / apis / types」 |
| `SCAFFOLD_TEMPLATE` | 改 | 在 `# apis` 后增 `# types = ["TypeName"]` 与两行纪律；关系模板文案「关系四键」→「关系五键」 |
| 工具描述与知识骨架 | 零改动 | `archi-knowledge.md` 的「关系上选用的名字」已概括两清单；体量锚（骨架 2874 B / 全文 3063 B）与五段结构逐字保留 |

### API: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `WRITE_LIMITS` | 改 | 新增 `relation_types`（32 项）；单项长度复用 `relation_api`（128） |
| `archi_element` 的 `relations` schema | 改 | 增 `types` 属性（`maxItems` 取 `relation_types`、`maxLength` 复用 `relation_api`）；`relations` 描述「不得带 desc / apis」→「desc / apis / types」 |
| `archi_relation` 的 parameters | 改 | 增 `types` 属性（三态描述：省略 = 不动，`[]` = 清键） |

### 测试增量

| 文件 | 断言 |
|---|---|
| `.../sdk/archi_tool_test.rs` | 两处参数面 `types` 的 E1 上限；delete 带 `types` 即 `Err`；`changed` ⊆ `{desc, apis, types}`；`SCAFFOLD_TEMPLATE` 的 `# types` 行首载体与纪律块（块取法扩张免疫、不与 `# apis` / `# api` 互顶替） |
| `.../sdk/mount_test.rs` | `WRITE_LIMITS` 13 项（`relation_types`；`限额数字单点` 与「schema 限位键零裸数字」同批）；两处参数面 `types` 的上限派生（`maxItems` 取 `relation_types`、`items.maxLength` 复用 `relation_api`）与描述（「只写名字」/「省略 = 不动，[] = 清键」）；`relations` 描述「desc / apis / types」三句纪律逐字保留；`archi_scaffold` 描述「关系四键」→「关系五键」正反两向 |

### 零改动面

| 项 | 描述 |
|---|---|
| `archi` 工具注入与 `(phase, role)` 矩阵 | 工具名集合与下发格逐字不变（`types` 是既有写工具的参数扩充，不新增工具） |
| `archi` 工具档位归属与成员校验 | `ToolTier::Write` / 成员校验 / 上下文铸造判据零改动 |
| `架构会话的系统知识注入` | 骨架五段、`entry` / `doc` / `apis` 的开放集纪律、体量锚逐字不变 |
