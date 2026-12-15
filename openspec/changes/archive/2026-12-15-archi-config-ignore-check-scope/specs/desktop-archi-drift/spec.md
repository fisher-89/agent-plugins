# desktop-archi-drift Delta

## MODIFIED Requirements

### Requirement: 三类漂移与定级只看引入方

检查 SHALL 判定下列判据族，并 SHALL 把「模型自身不自洽的结构错」作为独立门禁判据（结构错 **11 类**归 P1，恒 `error`，定义见 `desktop-archi-model`）。**档位 SHALL 由「判据语义类别（四原则）× 元素事实」派生**：

| # | 漂移 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ① | 声明未兑现（`unfulfilledDeclaration`） | 模型声明 `A -> B`，代码中无任何 `A -> B` 的 import | **P3**：`A` 有代码 ∧ `A` 有 ≥1 条跨元素 import 事实 → `errors[]`；`A` 无代码 → `warnings[]`（「未激活」）；`A` 的引用方文件命中 `scan.unresolved` → `warnings[]`（「不可判」）；**`A` 零跨元素 import 事实 → `warnings[]`（「依赖事实取不到」）** |
| ② | 未声明依赖（`undeclaredDependency`） | 代码存在跨元素 import，模型未声明该关系 | **P2**：恒 `warnings[]`（MUST NOT 进 `errors[]`） |
| ④ | path 失效（`pathNotFound`） | 元素 `path` 指向不存在的目录 / 文件 | **P4**：恒 `warnings[]` + `model.warnings[]` |
| ⑤ | 同级范围交叉（`siblingOverlap`，本变更新增） | 同一父元素下两元素的 `path` 范围互不包含（含相等），**不分型态** | **P2**：恒 `warnings[]`；可按检查项屏蔽（成对锚点 `ignore` 条目的 `checks` 含该值，见「豁免两层与留痕」） |
| ⑥ | 父子范围不包含（`ancestorContainment`，本变更新增） | 子元素的某条 `path` 不落在「最近持 `path` 祖先」的范围内（I6） | **P2**：恒 `warnings[]`；可按检查项屏蔽（同 ⑤） |
| ⑦ | 声明不完整（`noPath`） | `package` / `module` 空 `path` | 恒 `model.warnings[]` + `warnings[]` |

- **`ambiguousOwner` 退役（本变更）**：原 ⑤ 的两条成因（重复 `path` / 目录型根与同主干文件型根共存）分别改由装载期 `duplicatePath` 与「entry-keyed 归属的恒等映射」处置——前者模型错误、后者不再产生歧义（生成物由入口直接命中）。`ArchiDriftKind` 因此 **−1 +2**，底座五值不动、三新值末位追加（`siblingOverlap` / `ancestorContainment` 在当前 8 值中的位置按 `as_str` 字典序无关的声明序排列，`ALL` 与 `as_str` 双向对拍）。
- **两条新判据是纯字符串运算**：范围关系由 `desktop-archi-model`「`path` 范围判定」的同一口径给出（`normalize_root` / 文件型 / 目录型 / 包含 / 交叉），漂移侧 MUST NOT 另写 trim / 前缀比较，MUST NOT 读盘（`pathNotFound` 才是读盘判据）。
- ① 与 ② 各有一个**名字级对偶**（粒度更细、前提是关系已声明且写了 `apis` 或 `types`）：

| # | 名字级对偶 | 定义 | 类别 / 档位 |
|---|---|---|---|
| ②ᵃ | 用了没声明（`undeclaredApi`） | 关系写了 `apis` / `types`，而代码对该元素对用了两张清单之外的名字 | **P2**：恒 `warnings[]` |
| ①ᵃ | 声明没用（`unusedDeclaration`） | 关系写的名字（`apis` 与 `types` 并集）在扫描事实里没出现 | **P3**：同 ①（有代码 → `errors[]`；无代码 / 不可判 → `warnings[]`） |

- **①/①ᵃ 升格（逐字保留）**：「声明了必须兑现」——假阳防线四条：① 元素无代码 ⇒ `warn`「未激活」；② 引用方文件命中 `scan.unresolved[]` ⇒ `warn`「不可判」；③ 引入方元素零跨元素 import 事实 ⇒ `warn`「依赖事实取不到」；④ `apis` 与 `types` 皆省略 ⇒ ①ᵃ / ②ᵃ 两桶皆空。
- **第三条降级必须是机械判据**：判「引入方零跨元素 import 事实」SHALL 只读本次扫描的 import 事实集，MUST NOT 按语言 / 目录 / 元素 `kind` / 模型来源做启发式。
- **②/②ᵃ 永不进 `errors`（逐字保留）**：「有实现无声明」是读数而非欠债。
- **两条新判据同属 P2（读数）**：范围交叉是「半成品 / 存量」，归属仍能给出唯一答案（最长前缀）⇒ 不进 `passed`；按检查项屏蔽只关报告、不改判定（归属仍按最长前缀）。
- **处置层的派生单点**：每条判据的**处置落点层**（拓扑 / 登记）SHALL 由 `drift/report.rs` 的 `FixScope` 九值 + `layer()` 单点派生（`drift_fix_scope` / `api_fix_scope` 两张薄壳）。两条 MUST NOT：**MUST NOT 按报告的桶推断落点**；**MUST NOT 在本能力新增相位名或写权表述**。`siblingOverlap` / `ancestorContainment` 的 scope 均为 `Path`（登记层）。
- **元素事实的判据 SHALL 与契约判据同源**：`element_has_code` = 元素 `path` 下存在至少一个源文件（单点函数）。本能力 MUST NOT 另写一份（不读 `entry`、不编译、不按 `matched[]` 是否非空推断）。
- **「判不了」的降级信号 SHALL 单点取自 `scan.unresolved[]`**。
- **前置机制：归属面覆盖全部 `path` 非空元素**：命中唯一最长前缀即归属该元素；`scan.matched[]` 因此非空、`unmatchedFiles[]` 只剩真正无元素认领的文件。
- **元素 `gate` 字段已退役**：报告条目不再带 `gate`，`model` 段不再带 `byGate`；档位恒由判据类别 × 元素事实派生。
- **层级逆向并入 ②**：「声明了就合法」是唯一自洽规则；`A -> anc(A)` 由结构校验判。
- **type-only 算架构依赖**：`import type` 与普通 import 同权；`apis` / `types` 的取数同理。
- **目标未建模**：跨元素 import 的 `to` 元素名不在模型内时 SHALL 记 `warnings[]`（P2），MUST NOT 记 `errors[]`。
- **结构错**：模型 `structuralErrors` 非空时检查结论 SHALL 为不通过；三类策略分工不变——读取照常（返回结构化错误、绝不 panic）、渲染停摆（画布）、门禁判 fail。

#### Scenario: 按元素对聚合不按行铺开

- **WHEN** 同一 `(App.Billing, App.Auth)` 元素对在 3 个文件各命中 1 处
- **THEN** `warnings[]` 恰 1 条（`kind = undeclaredDependency`），其 `occurrences[]` 含 3 项（各带 `file` / `line` / `specifier` / `typeOnly`），MUST NOT 铺开成 3 条

#### Scenario: 关系缺失时不出 undeclaredApi

- **WHEN** 代码存在 `A → B` 的 import 而模型完全无该关系（因此也无 `apis`）
- **THEN** 只产元素对级结论（一条 `undeclaredDependency`），MUST NOT 产出 `undeclaredApi`

#### Scenario: 结构错即不通过

- **WHEN** 模型含一条 `dependsOnAncestor` 结构错，代码侧零违例
- **THEN** 报告 `model.structuralErrors[]` 记录该错，检查结论为不通过（`passed = false`），且检查过程零 panic

#### Scenario: ① 的一档三降

- **WHEN** 同一份模型里四条声明各自零 import：① `from` 元素有代码且有其他跨元素 import 事实、② `from` 元素 `path` 空、③ `from` 元素的引用方文件命中 `scan.unresolved`、④ `from` 元素有代码但全仓零跨元素 import 事实
- **THEN** 第一条进 `errors[]`（`status = errors`、`passed = false`）；后三条进 `warnings[]`；四条 `kind` 均为 `unfulfilledDeclaration`

#### Scenario: ② 恒 warn 不进 errors

- **WHEN** 同一 `A 引入 B` 的未声明依赖在 `A` 的 `path` 有源文件（即元素有代码）时检查
- **THEN** 产出 1 条 `warnings[]`（`kind = undeclaredDependency`）——元素有代码不影响它的档位（P2 恒 `warn`），`passed` 不因它变假

#### Scenario: 归属面覆盖全部元素（前置机制）

- **WHEN** 模型含两个元素：`A`（`path` 覆盖 `src/a/`）与 `B`（`path` 覆盖 `src/b/`），`src/a/x.ts` import 了 `src/b/y.ts` 且模型无 `A -> B`
- **THEN** `scan.matched[]` 含 `A` 与 `B` 两项；恰好产出 1 条 `undeclaredDependency`；把该关系补进模型后该条消失、① 读数零

#### Scenario: 名字级对偶的两档

- **WHEN** 模型某关系写 `apis = ["A"]`：一次代码对该元素对只用了 `A`、一次代码用了 `A` 与 `B`、一次代码对该元素对零 import 且 `from` 元素有代码
- **THEN** 第一次零读数；第二次 1 条 `warnings[]`（`kind = undeclaredApi`，`message` 点名 `B`）；第三次 `errors[]` 内 2 条（`unfulfilledDeclaration` + `unusedDeclaration`，各有 `message`，MUST NOT 合并）

#### Scenario: path 失效与档位无关

- **WHEN** 两个元素的 `path` 各指向不存在的目录（一为 `package`、一为 `module`）
- **THEN** 两者都记 `pathNotFound` 且都落 `warnings[]`（P4 恒 `warn`）+ `model.warnings[]`；`errors[]` 不因它们产生

#### Scenario: 两条范围判据各一正反例（本变更）

- **WHEN** ① 同父下 `X = ["./src/aa/"]` 与 `Y = ["./src/aa/bb/"]`（模型声明序 X 在左）；② 父 `P = ["./src/aa/"]` 与子 `Q = ["./src/bb/x.rs"]`；③ 构造与 ① 相同但 `config.json` 的 `ignore` 成对条目（`from` = `X`、`to` = `Y`、`checks: ["siblingOverlap"]`、`reason` 非空白）屏蔽了 `siblingOverlap`
- **THEN** ① 产一条 `siblingOverlap`（warn，`occurrences` 承载两条范围）；② 产一条 `ancestorContainment`（warn，点名子元素与最近持 `path` 祖先）；③ 零 `siblingOverlap`、`suppressed[]` 含一条 `{ kind: "siblingOverlap", from: "X", to: "Y", element: null, reason }`，且三条用例的归属结果与 `matched[]` 逐字相同（屏蔽只关报告）

#### Scenario: ambiguousOwner 已退役

- **WHEN** 在任一模型上跑全量检查并审查源码
- **THEN** `kind = ambiguousOwner` 零命中（报告与源码两处）；`ArchiDriftKind::ALL` 恰九值且不含它；把两元素写成同根 ⇒ 模型在装载期停摆（`duplicatePath`），MUST NOT 落成 drift 条目

### Requirement: 豁免两层与留痕

豁免 SHALL 分两层，且 MUST NOT 支持 glob 粒度：

- **第 1 层 声明即豁免（零配置）**：模型写了 `A -> B`，该边即合法——「这条依赖是对的」的正确动作是补声明，不是加豁免。
- **第 2 层 忽略规则**（仅用于「不能 / 不该声明」的临时面）：**仅**架构域配置的 `ignore` 条目（见「架构域看护配置」）。**行内注释 `// archi-ignore-next-line:` 已下线**：扫描面 MUST NOT 识别该前缀（`INLINE_IGNORE_PREFIX` / `inline_ignore()` 删除），`DependencyEdge` MUST NOT 带 `inline_ignore` 字段，`ArchiSuppressVia` 枚举随内联下线退役（`via` / `file` / `line` 三字段一并删除）；写该注释无任何抑制效果，按普通注释处理。
- **两级锚点形态并存，且 MUST NOT 支持 glob**：
  - **单元素锚点**（条目写 `element`）——适用于无 `to` 的单元素检查（**10 值**：`pathNotFound` / `noPath` / `apiWithoutPath` / `apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`）。匹配 SHALL 只认 `element`（不做任一侧模糊匹配）：元素级漂移条目的 `from == element`；契约判据的 `finding.element == element`（这 7 值的 `target` 或为 null、或为该元素内的符号名 / 名字清单——不是元素 FQN，不参与匹配）。
  - **元素对锚点**（条目写 `from` + `to`）——适用于成对检查（**11 值**：`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration` / `undeclaredApi` / `globImport` / `siblingOverlap` / `ancestorContainment` / `apiShadowing` / `apiNestedCrossCrate` / `apiRefMissing` / `apiRelationMismatch`）。匹配 SHALL 按 `(from, to)` 精确成对匹配：`from` = 引入方 / 定级依据侧、`to` = 被引入方 / 目标侧（语义保持现状）；`siblingOverlap` 的 `from` / `to` 取模型声明序的左 / 右；契约判据的映射为「条目 `from` = `finding.element`，条目 `to` = `finding.target`」（`apiShadowing` / `apiNestedCrossCrate` 的 `element` = 父、`target` = 子；`apiRefMissing` 的 `element` = 引用方、`target` = 目标 FQN；`apiRelationMismatch` 的 `element` = `relation.from`、`target` = `relation.to`）。
  - **粒度封闭**：忽略规则 SHALL 只允许上面两种元素锚点；MUST NOT 支持 `src/legacy/**` 一类 glob 豁免——glob 豁免等于永久后门，ratchet 语义失效。
  - **锚点须为模型内元素 FQN**：`element` / `from` / `to` SHALL 经 `known` 校验（见「架构域看护配置」）。`apiRefMissing` 的「模型里没有该元素」子形态其 `target` 由 `$ref` 前缀解出、不是模型内 FQN ⇒ 成对条目无法表达（配置 `Err`）——该子形态无配置豁免通道，修复动作是改 `$ref` 或把目标元素补进模型；其余 target 为模型内 FQN 的 `apiRefMissing` 形态照常可配。
- **按检查项（`checks`）屏蔽，禁止隐式全抑**：每条 `ignore` 条目 MUST 携**非空** `checks` 数组（缺 `checks` 或 `[]` 即配置非法，不是「全免」）；一条检查只有「锚点命中 ∧ `kind` ∈ 该条目的 `checks`」时才被抑制，未列出的检查项照常报出。`checks` 词表 = 报告两组封闭词汇之和（漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十一值 = **21 值**、无重名），值域由两组 `ALL` 拼出（MUST NOT 另造第二份枚举）；锚点形态与检查项 arity 必须匹配（单元素检查配单元素锚点、成对检查配元素对锚点，不匹配即配置 `Err`，见「架构域看护配置」）。结构诊断 `DiagnosticKind`（11 值，无元素锚点）**不进词表**。
- **抑制生效点（八处；被抑条目逐条进 `suppressed[]`，MUST NOT 出现在 `errors[]` / `warnings[]` / `model.warnings[]` / `apiFindings[]`）**：
  1. ④ 元素级（无 `to`）：`noPath` / `apiWithoutPath` → `model.warnings`；`pathNotFound` → `model.warnings` + `warnings`——新挂点（此前无豁免通道，单元素锚点条目）；
  2. ④ᵃ 范围判据（成对）：`siblingOverlap` / `ancestorContainment` → `warnings`——从 `pathRules` 迁到 `checks`（成对锚点条目）；
  3. ② 未声明依赖（成对）：`undeclaredDependency` → `warnings`——既有查表点改为带 `kind` 过滤；
  4. ① 声明未兑现（成对）：`unfulfilledDeclaration` → `errors` / `warnings`——既有查表点改为带 `kind` 过滤；
  5. ①ᵃ 名字两桶（成对）：`unusedDeclaration` → `errors` / `warnings`——既有查表点改为带 `kind` 过滤；`undeclaredApi` / `globImport` → `warnings`——新建通道（此前不吃旧豁免）；
  6. ⑧ 契约判据（11 值）：`api::check` 产出后过滤——`api::check` **保持零配置**；过滤在 `drift::check` 装配 `api_findings` 之后、`derive_status` 之前（单元素锚点匹配 `finding.element` 的 7 值；元素对锚点匹配 `element` + `target` 的 4 值）。
- **被抑的 error 档不进 `passed` / `status`**：过滤 SHALL 发生在 `derive_status` 之前 ⇒ 被抑制的 `errors[]` / `error` 档 `apiFindings` 不参与 `passed` 与 `status` 推导（`status == errors ⟺ passed == false` 不变量保持）。
- **留痕**：被抑制的违例 SHALL 逐条进 `suppressed[]`，条目形状 `{ kind, element?, from?, to?, reason }`：`kind` 为被抑制检查项的线格式词（21 值，`String` 开放值集）；锚点恰有一种形态——单元素条目 `element` 有值、`from` / `to` 为 null；元素对条目 `from` / `to` 有值、`element` 为 null；`reason` 必填（缺失即配置非法，见「架构域看护配置」）。`via` / `file` / `line` 已删除。
- **未命中的配置不报**：配置了 `checks` 但该检查未产出违例（死豁免）——不产出 `suppressed` 条目、不报错（现状口径逐字不变）。

#### Scenario: 内联豁免已下线

- **WHEN** 某处 `import` 的上一行写 `// archi-ignore-next-line: 迁移期临时直连，见 ADR-0007`，而该 import 构成一条未声明依赖
- **THEN** 该依赖照常进 `warnings[]`（`kind = undeclaredDependency`）；`suppressed[]` 零条目；源码零 `INLINE_IGNORE_PREFIX` / `inline_ignore` / `ArchiSuppressVia`

#### Scenario: 配置按检查项豁免不报且留痕

- **WHEN** 模型声明 `App.Billing -> App.Legacy`、代码零该 import（本会产 `unfulfilledDeclaration`），配置含 `{ from: "App.Billing", to: "App.Legacy", checks: ["unfulfilledDeclaration"], reason: "迁移期临时直连" }`
- **THEN** 该声明不产生 `errors` / `warnings`；`suppressed[]` 含一条 `{ kind: "unfulfilledDeclaration", element: null, from: "App.Billing", to: "App.Legacy", reason: "迁移期临时直连" }`

#### Scenario: 只免列出的检查项（核心新能力）

- **WHEN** 模型关系 `App.Billing -> App.Auth` 写 `apis = ["A"]`；代码对该元素对只用了 `B`（`undeclaredApi` 会报）且 `A` 未出现（`unusedDeclaration` 会报）；配置成对条目 `checks: ["undeclaredApi"]`
- **THEN** `undeclaredApi` 不进 `warnings[]`、`suppressed[]` 含一条 `{ kind: "undeclaredApi", from: "App.Billing", to: "App.Auth", reason }`；`unusedDeclaration` 照常进 `errors[]`、`status = errors`、`passed = false`（未列出的检查项不被抑制）

#### Scenario: 元素级检查的新抑制通道

- **WHEN** 元素 `App.Ghost`（`module`、`api = declared`、`path` 为空）本会产 `noPath` 与 `apiWithoutPath` 两条 `model.warnings`，配置 `{ element: "App.Ghost", checks: ["apiWithoutPath"], reason: "存量" }`
- **THEN** `model.warnings` 只剩 `noPath`；`suppressed[]` 含一条 `{ kind: "apiWithoutPath", element: "App.Ghost", from: null, to: null, reason: "存量" }`；`passed` / `status` 不受影响

#### Scenario: 契约判据按检查项屏蔽（新通道，两种锚点）

- **WHEN** 报告本含同一元素的 `docMissing`（warn）与 `apiMissing`（error），配置单元素条目 `{ element: "X", checks: ["apiMissing"], reason }`；另一元素对 `(A, B)` 本含一条 `apiRefMissing`（element = A、target = B，error 档），配置成对条目 `{ from: "A", to: "B", checks: ["apiRefMissing"], reason }`
- **THEN** 前者的 `apiFindings` 只剩 `docMissing`（`suppressed[]` 含 `{ kind: "apiMissing", element: "X", from: null, to: null, reason }`），`passed = true`、`status = warnings`；后者零 `apiRefMissing`（`suppressed[]` 含 `{ kind: "apiRefMissing", element: null, from: "A", to: "B", reason }`）；`api::check` 源码零 config 读取

#### Scenario: 补声明即消除而非加豁免

- **WHEN** 在模型补上 `App.Billing -> App.Auth` 关系后重跑（此前该对为未声明依赖）
- **THEN** 该对不再出现在 `errors` / `suppressed`，改为正常声明关系；无豁免条目残留

#### Scenario: apiRefMissing 的非模型目标无法写条目

- **WHEN** 跨模块 `$ref` 指向模型内不存在的元素（产 `apiRefMissing`，`finding.element = "A"`、`finding.target = "Ghost"`），配置试图以 `{ from: "A", to: "Ghost", checks: ["apiRefMissing"], reason: "x" }` 屏蔽
- **THEN** 配置解析显式 `Err`（`to` 不是模型内元素 FQN），检查不执行且不产出报告；该子形态无配置豁免通道——`target` 为模型内 FQN 的 `apiRefMissing` 形态仍可写成对条目

#### Scenario: glob 粒度豁免被拒

- **WHEN** 架构域配置试图以 `{ element: "src/legacy/**" }` 或 `{ from: "src/legacy/**", to: "A.B", checks: ["undeclaredDependency"], reason: "x" }` 一类非元素 FQN 表达豁免
- **THEN** 配置解析显式 `Err`（文案指明该字段须为模型内元素 FQN），检查不执行且不产出报告

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 5,                        // suppressed 条目字段面增删 ⇒ 版本递增
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-model-path-entry",   // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "structuralErrors": [ … ],        // 读存量模型遇错也照录（含 entryOutsidePath / duplicatePath）
    "warnings": [ … ]                 // pathNotFound / noPath / apiWithoutPath
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "occurrences": [ … ] } ],   // P1（结构诊断）与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath / 两条范围判据
  "suppressed": [ { "kind": "undeclaredDependency", "element": null,
                    "from": …, "to": …, "reason": … } ],     // 被抑制的检查项（锚点恰一种形态）
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变）。`warn` 档的任何条目 MUST NOT 影响 `passed`；两条范围判据（`siblingOverlap` / `ancestorContainment`）恒 `warn`、永不进 `passed`。被配置按检查项抑制的条目在 `derive_status` 之前已移出桶 ⇒ 不进 `passed` / `status`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。**无元素对的条目**，其聚合粒度按判据自身的事实单位：`noPath` 按元素、`pathNotFound` 按单条 `path`、`siblingOverlap` / `ancestorContainment` 按**元素对**（每条带双方 FQN 与两条范围）——MUST NOT 退化成按文件铺开。原 `ambiguousOwner` 的「按候选集聚合」口径随该 kind 退役，MUST NOT 保留空壳。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目（`kind` + 锚点 + 理由），豁免了哪种检查才可审计。`suppressed[]` 条目字段面 = `kind` / `element` / `from` / `to` / `reason`（五键恒在场）：锚点恰一种形态——单元素条目 `element` 有值、`from` / `to` 为 null；元素对条目 `from` / `to` 有值、`element` 为 null；`via` / `file` / `line` 与 `ArchiSuppressVia` 枚举已随内联豁免下线退役。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录），取数面与用途**沿用基线**；本批**零模型字节改动**（零元素、零边、零 `kind` / `entry` / `path` 改动）⇒ 未改模型时两次运行的 `modelHash` 相同，MUST NOT 把「随本批必变」写成验收口径。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**十值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `noPath` / `unfulfilledDeclaration` / `unusedDeclaration` / `siblingOverlap` / `ancestorContainment` / **`apiWithoutPath`** / **`globImport`**；`ALL` 十值，四类新值与既有值序逐位不变、`ambiguousOwner` 净删除）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断十一类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。`checks` 的 21 值词表 = 上述两组之并（由两组 `ALL` 拼出），本身不是第四组词汇。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组；**`5` `suppressed` 条目重做：+`kind` / +`element`（可选锚点）/ −`via` / −`file` / −`line`，`ArchiSuppressVia` 退役**）。消费方只读本次调用返回的报告；历史版本报告按目录自然淘汰，MUST NOT 回放、MUST NOT 补默认值。**绑定面后果**：`ArchiDriftSuppressedEntry` 派生 `specta::Type` 且经报告出线 ⇒ `bindings.ts` / `bindings.zod.ts` 的该结构与 `ArchiSuppressVia` 随动（生成物经 `bindings:export`、MUST NOT 手编）；`ArchiDriftKind` 十值与 `ArchiApiFindingKind` 十一值逐字不变，零新增 DTO 类型、零新增命令。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`——枚举本身零增删，删的是映射行）与 `FixTarget`（二值）SHALL 落在 `drift/report.rs`——**零 `Serialize`、零 `specta::Type`、零绑定、零报告 JSON 键**。派生 SHALL 走两张薄壳 `drift_fix_scope(ArchiDriftKind)`（**十行**：`siblingOverlap` / `ancestorContainment` / `apiWithoutPath` 归 `Path`，`globImport` 归 `Relation`）与 `api_fix_scope(ArchiApiFindingKind)`（十一行）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**（逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；归属面（含 `.i` 生成物的 entry-keyed 归属）**沿用基线口径**、本批零改动 ⇒ 本批若断「判定面零变化」，仍 SHALL 按**条目级账目**（三面逐条对拍）给出，MUST NOT 用计数相等充当证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与契约判据各持一份 `ALL` 常量；`ambiguousOwner` 在漂移组零命中（**十值**）

#### Scenario: suppressed 新形状与 version 5

- **WHEN** 审阅一份含配置抑制条目的报告 JSON 与 `REPORT_VERSION`
- **THEN** `version = 5`；`suppressed[]` 条目键集恰为 `kind` / `element` / `from` / `to` / `reason`（五键恒在场，另一种锚点形态字段为 null）；零 `via` / `file` / `line` 键；`ArchiSuppressVia` 在 crate / bindings / 前端三处零命中

#### Scenario: 处置层零线面

- **WHEN** 审查 `drift/report.rs` 的 `FixScope` / `FixTarget` 与报告 JSON
- **THEN** 两者无 `Serialize` / `specta::Type` 派生、在 `src/types/generated/**` 与绑定注册表零命中、在任何报告 JSON 里零键；`FixTarget::ALL` 恰二值并与 `as_str` 双向对拍；`drift_fix_scope` 的十行与 `ArchiDriftKind::ALL` 十值逐值相等（新增 kind 未补映射即编译期红；`globImport` → `Relation`）

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `graph/model/*.toml` 字节后重跑（本批零模型字节改动，故以临时改动构造这一例）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同（本批的常态即此分句：模型未改，两跑逐字相同）

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`，且这些元素均无派生文档）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: 依赖 API 面不新增报告字段

- **WHEN** 审查含 `undeclaredApi` 与 `unusedDeclaration` 的报告 JSON
- **THEN** `errors[]` / `warnings[]` 的条目键集与不含二者时逐字相同（`kind` / `from` / `to` / `message` / `occurrences`）；多出的名字只出现在 `message` 内；`version` 为 5

#### Scenario: schema 在案的判据按档位抬 status

- **WHEN** 报告 `errors` 为空、`warnings` 为空，`apiFindings` 含一条属于「schema 在案、元素有代码」元素的 `apiMissing`（`error` 档）
- **THEN** `status = errors`、`passed = false`；而同元素只含一条 `apiEntryMissing`（`warn` 档）时 `status = warnings`、`passed = true`

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 5` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 **10**

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`

#### Scenario: 词汇面扩一值带动绑定恰一值

- **WHEN** 执行 `bindings:export` 并比对 `bindings.ts` / `bindings.zod.ts` 与前端断言
- **THEN** `ArchiDriftKind` 的 union 与 `ArchiDriftKindSchema` 恰为十值：`"apiWithoutPath"` 与 `"globImport"` 追加在两条范围判据之后（前八值序逐字不变）；`ArchiDriftSuppressedEntry` 的绑定形态为 `kind` / `element?` / `from?` / `to?` / `reason` 且 `ArchiSuppressVia` 消失；`src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 与「十值」断言同批随动；`bindings.zod.check.ts` 与命令清单零 diff、零新增 DTO 类型、`PairFacts` / `EdgeReport` 零绑定键（工具线面不进 IPC）；生成物 MUST NOT 手编

### Requirement: 架构域看护配置（豁免与扫描排除）

架构域配置 SHALL 落 `<archi_dir>/config.json`（路径经 `foundation::layout` 派生，MUST NOT 行内字面量），字段面封闭为**两项**：

```jsonc
{
  "ignore": [
    // 元素对条目（成对检查）
    { "from": "App.Billing", "to": "App.Auth",
      "checks": ["unfulfilledDeclaration", "unusedDeclaration"],
      "reason": "迁移期临时直连，见 ADR-0007" },
    // 单元素条目（无 to 的检查）
    { "element": "App.Billing",
      "checks": ["pathNotFound", "noPath"],
      "reason": "存量：path 待补" }
  ],
  "exclude": [ "src/legacy/**" ]
}
```

- **归属面写死**：工作区 `.dev-team/config.json` 管**执行**（命令 / scope / 阈值 / 保护），本文件管**看护策略**（豁免 / 扫描排除）；MUST NOT 出现第三个配置文件，MUST NOT 把 `architecture` 键塞进工作区 `config.json`（其 `KNOWN_KEYS` 七项零变化）。
- **缺失即空配置**：文件不存在 SHALL 视为 `{ ignore: [], exclude: [] }`（冷启动合法起点），MUST NOT 报错。
- **`pathRules` 第三键已删除**：`deny_unknown_fields` 保留 ⇒ 旧配置写 `pathRules` 即显式 `Err`（未知字段）；范围判据的开关改由 `ignore` 成对条目的 `checks` 按元素对承担（见「豁免两层与留痕」）。
- **`ignore` 条目形态（两级锚点互斥）**：每条恰是「单元素条目」（`element`）或「元素对条目」（`from` + `to`）之一；`{ element, from }` / `{ element, to }` 混写、`{ from }` 缺 `to`、`{ to }` 缺 `from` SHALL 显式 `Err`（形态不完整 / 混写）。
- **严格性**：未知键 SHALL 被拒绝（`deny_unknown_fields`，防拼错静默失效）；`ignore[].reason` 必填且非空白；`ignore[].element` / `from` / `to` SHALL 为模型内存在的元素 FQN（不存在即显式 `Err`）；`ignore[].checks` SHALL 必填、非空（缺 `checks` 或 `[]` 即 `Err`），取值 SHALL 为封闭 21 值（漂移 `ArchiDriftKind` 十值 + 契约 `ArchiApiFindingKind` 十一值）之一，未知值 `Err` 并列全合法值；`checks` 与锚点形态 arity 不匹配 SHALL `Err` 并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；`exclude[]` SHALL 为文件级 glob（目录以 `/**` 收尾）。
- **粒度封闭**：`ignore` MUST NOT 接受 glob 或元素 FQN 以外的形态；MUST NOT 接受空 `checks` / 空 `reason`。
- **零读取面扩张**：本文件 MUST NOT 被工作区配置 crate 读取；`desktop-workspace-config` 的 `KNOWN_KEYS` / schema 镜像 / 前端 config 页零变化。

#### Scenario: 配置文件缺失零豁免

- **WHEN** `<archi_dir>/config.json` 不存在而代码存在未声明依赖
- **THEN** 检查照常执行并按档位报出（零豁免生效），零报错、零 warning 关于配置文件缺失

#### Scenario: checks 必填与非空

- **WHEN** 配置某条 `ignore` 缺 `checks`（如旧 pair 条目 `{ from, to, reason }`），或 `checks = []`
- **THEN** 两次均显式 `Err`（文案分别指明缺 `checks` / `checks` 不得为空），检查不执行、不落报告（**不是「全免」**）

#### Scenario: 未知检查项与 arity 不匹配

- **WHEN** 配置 `checks = ["siblingOverlapp"]`（未知值），或单元素条目写 `checks = ["undeclaredDependency"]`（成对检查），或成对条目写 `checks = ["noPath"]`（单元素检查）
- **THEN** 三者均显式 `Err`：未知值并列 21 个合法值；后两者并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；检查不执行、不落报告

#### Scenario: 锚点形态互斥与补全

- **WHEN** 配置 `{ element: "App.Billing", from: "App.Billing", to: "App.Auth", checks: ["noPath"], reason: "x" }`（混写）、`{ from: "App.Billing", checks: ["undeclaredDependency"], reason: "x" }`（缺 `to`）、或 `{ to: "App.Auth", checks: ["undeclaredDependency"], reason: "x" }`（缺 `from`）
- **THEN** 三次均显式 `Err`（文案指明形态混写 / 缺 `to` / 缺 `from`），检查不执行、不落报告

#### Scenario: reason 必填与元素存在性

- **WHEN** 配置写 `{ element: "App.Billing", checks: ["noPath"] }`（缺 reason），或 `element = "App.Ghost"`（模型内不存在）
- **THEN** 两次均显式 `Err`（文案分别指明缺 reason / 未知元素），检查不执行、不落报告

#### Scenario: 未知键被拒

- **WHEN** 配置文件写 `{ ignores: [ … ] }`（拼错键），或写旧第三键 `pathRules`
- **THEN** 解析显式 `Err`（指明未知字段），MUST NOT 静默忽略而让用户以为豁免生效

#### Scenario: 工作区配置零影响

- **WHEN** 审查工作区 `config.json` 的 `KNOWN_KEYS`、`config.schema.json` 镜像与前端 config 页
- **THEN** 三者零变化（本文件不在其读取面内）

### Requirement: 运行期预算与语料

检查的运行期成本 SHALL 有明确预算与语料守护：

- **预算**：单次检查（300 元素模型 + 1000 源文件语料）SHALL 在 release 构建下 p95 ≤ 3 s（软线 1.5 s）；计时 SHALL 用 `std::time::Instant`，MUST NOT 引入统计框架依赖。
- **语料**：`crates/core/archi/tests/corpus/` SHALL 覆盖判定面用例（归属 / 定级 / 豁免 / 未解析 / 模式一致性 / 结构错 / 空模型 / 无变更），逐 case 以 `expected/<case>.json` 断言；Rust 模块树 SHALL 另有独立语料集（`#[path]` / `cfg` 两臂 / 内联模块 / 孤儿文件 / 外部 crate / 宏生成）。
- **基准规模**：1000 文件是设计基准（本仓约 250 非测试源文件，1000 约为其 4 倍，覆盖中型单体 / 小型 monorepo）；超出该量级时先看模式选择（改用增量），MUST NOT 直接放宽硬线。
- **回退序**：依赖成本（安装包 / 主二进制 / 锁内包数 / 编译用时）超标时 SHALL 按「减 oxc 特性 → 自算路径替代 resolver → 正则 import 替代 parser」的代价递增序回退并重测；走到第三步（放弃 `oxc_parser`）属设计裁决变更，MUST NOT 在实现层自行决定。

#### Scenario: 基准语料 p95 在预算内

- **WHEN** 以 release 构建跑 `crates/core/archi/tests/perf.rs`（1000 源文件 + 300 元素，10 次取 p95）
- **THEN** p95 ≤ 3 s；结果与基线一并记入 `crates/core/archi/tests/README.md` 的实测表

#### Scenario: 判定面语料逐 case 对拍

- **WHEN** 运行语料回归（含未声明依赖三档 / 聚合 occurrences / type-only / 配置按检查项豁免（元素级与成对锚点） / 解析失败 / 结构错 / 空模型 / 无变更 / 全量与增量一致性）
- **THEN** 每 case 的报告结构（`status` / 计数 / 关键条目）与其 `expected/<case>.json` 一致；golden 变更经显式重写留痕

## REMOVED Requirements

### Requirement: `path` 范围治理开关

**Reason**: `pathRules` 第三键随本变更下线（`config.json` 字段面收为两键：`ignore` / `exclude`）；范围判据开关不再按规则名全局关闭，改由 `ignore` 成对条目的 `checks` 按元素对精确屏蔽（见 MODIFIED「豁免两层与留痕」与「架构域看护配置（豁免与扫描排除）」）。两条范围判据本体（`siblingOverlap` / `ancestorContainment`，恒 `warn`、只关报告不改归属）逐字保留在「三类漂移与定级只看引入方」。

**Migration**: 旧配置 `pathRules.disabled[{ rule, reason }]` 不再被接受（未知键 `Err`）。要抑制范围判据，写 `ignore` 成对条目 `{ from, to, checks: ["siblingOverlap" | "ancestorContainment"], reason }`；原「全局关一条规则」的语义消失——每条成对条目只覆盖一个元素对，需逐对声明（`siblingOverlap` 的 `from` / `to` 取模型声明序的左 / 右）。`pathRules` 形状锚（三键字面量）与 pathRules 相关测试随动为两键。

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|------|------|----------|
| `Backend.Core.Archi`（`packages/desktop/src-tauri/crates/core/archi/`） | 看护配置两键 + 双形态 `ignore`；抑制八处生效点；报告形状与版本；内联豁免与 `pathRules` 下线 | `drift/config.rs`：`CheckConfig { ignore, exclude }`（`path_rules` 删除）、`IgnoreRule` 两形态锚点 + `checks` + `reason`（互斥校验）、`RawIgnoreRule` 形态补全 / 混写 `Err`、`checks` 必填非空 + 21 值由两组 `ALL` 拼出 + 未知值 / arity 不匹配 `Err` 并列合法值、`RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` 全删、`deny_unknown_fields` 保留；`drift/mod.rs`：查表带 `kind`（单点）、元素级三值新挂点、`path_range_entries` 去 `rules` 参数接 checks 过滤、`undeclaredApi` / `globImport` 新建通道、`api::check` 产出后按锚点过滤（`api::check` 零配置）、过滤在 `derive_status` 前、第 3 层内联分支删除；`drift/report.rs`：`REPORT_VERSION` 4 → **5**、`ArchiDriftSuppressedEntry { kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }`、`ArchiSuppressVia` 删除；`scan/mod.rs`：`INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` 删除；语料：`drift/{config,mod,report,fact}_test.rs` + `scan/mod_test.rs` + `tests/vocabulary_test.rs` + `tests/corpus/drift/**`（`inline-suppressed` 摘除、`config-suppressed` 改新形、余 22 份金样 `version` 4 → 5 重录，`DESKTOP_GOLDEN_REWRITE=1`） |
| `Backend.Infra.ArchiRuntime`（`packages/desktop/src-tauri/crates/infra/archi/`） | 门禁夹具随动 | `runner_test.rs` 的跨 crate 嵌套夹具由 `pathRules.disabled` 改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`）；runner 本体零逻辑改动 |
| `Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/`） | 生成物投影 | `bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`：`ArchiDriftSuppressedEntry` 新五键、`ArchiSuppressVia` 消失；零新增 DTO 类型、零新增命令；MUST NOT 手改 |
| `Desktop`（`packages/desktop/src/`） | 测试面绑定断言随动 | 绑定面词汇 / 结构断言随动（`ARCHI_DRIFT_KINDS` 与 suppressed 形状）；产品代码零改动 |
| `Backend.Shell`（`packages/desktop/src-tauri/src/`） | 绑定面 DTO 清单与变更流报告版本断言的窄例外随动（Q-1 裁决） | 仅两份测试文件：`bindings/mod_test.rs` 删 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`）；`commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` 断言 → 5；命令面、`all_commands!` 注册表与其余文件零改动 |

### Function: `crates/core/archi/src/drift/config.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `load_config` | 改 | 两键封闭；`ignore` 双形态校验（互斥 / 补全 / 模型内 FQN / `checks` 必填非空 / 21 值 / arity 匹配 / `reason` 非空白）；`pathRules` 走未知键废弃 |
| `IgnoreRule` | 形状换面 | 两形态锚点（`element` 或 `from` + `to`）+ `checks` + `reason` |
| `PathRules` / `PathRule` / `parse_path_rules` | 删除 | `pathRules` 第三键下线 |

### API: 报告线格式（`crates/core/archi/src/drift/report.rs`）

| 项 | 变化 | 描述 |
|---|---|---|
| `REPORT_VERSION` | 4 → 5 | `suppressed` 条目字段面增删 |
| `ArchiDriftSuppressedEntry` | 换面 | `{ kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }` |
| `ArchiSuppressVia` | 删除 | 内联下线后无二值来源 |
| `ArchiDriftKind` / `ArchiApiFindingKind` | 零改动 | 十值 / 十一值逐字不变（21 值 `checks` 词表是二者之并，不新增枚举） |

### CLI: `archi_drift` / 门禁

| 项 | 变化 | 描述 |
|---|---|---|
| 报告 `version` | 读数变化 | 5；`suppressed[]` 新形状；本仓 `.dev-team/architecture/config.json` 不迁移、零改动（D9 环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败）⇒ 新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 出 `CheckError::Config`，待迁移延后另办后恢复）；既有 4 个读本仓根配置的 `resolve_test` 改读夹具根（临时根语料副本 + 新形态 `config.json`，断言面逐条保留） |
