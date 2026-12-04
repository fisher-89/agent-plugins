# 提案: proposal-test-file-granularity

> **变更**: proposal-test-file-granularity（explore 标题「提案阶段的测试文件粒度：让上游先知道『模块接口优先』」）
> **工作流类型**: requirement
> **日期**: 2026-12-04
> **状态**: draft
> **来源**: 本 change 目录 `explore.md` 全篇（§一 现状与三处锚点 / §二 与 G9 的张力 / §三 现场证据 / §四 三条岔路 / §五 附带发现 / §六 路线定稿 A 与三处落点 / §七 未解问题）；两处与实测不符的读数已在「提案 · 六」逐条对账。
> **性质**: **一处增量** —— `proposal-planner` 的测试范围计量单位（prompt 一句约束）+ 该条款的 spec 条目与 scenario + 一条静态断言。零代码逻辑、零 DTO、零生成物、零架构模型拓扑改动。
> **不含（范围收口）**：① **不改 proposal 列文件的规则**——实现文件仍逐条列，「变更范围 - 实现文件」的契约资产清单责任逐字不变；本变更只给「测试文件」一节补计量单位与表述口。② **不加闸**——`proposal-evaluator` 的 Check List（R1–R11）零增删、`test-design-evaluator` 的 T1–T13 零增删、不加相位检查步、不改 `finish.rs` 的清单派生。③ **不碰 `test-design` 的粒度判据**（契约面 × 入口仍单点在那一相位；落点派生归 T13）。④ **不动 `code-analyze-planner.md` 的圈定面措辞**（explore §6.1 提过一次、§6.4 定稿未纳入；理由见「提案 · 五 · D4」）。⑤ **不补** `Backend.Core.Workflow` 的接口定义与模块文档（既有 `schemaMissing` 33 / `docMissing` 35 债；理由见「提案 · 五 · D3」）。⑥ 不新建能力、不改工具面、不改注入矩阵。

---

## 问题

### 一 · 病灶：测试范围有清单、没有计量单位

`proposal.md` 的「变更范围 - 测试文件」是整条 change 链上**最上游**的测试面声明，但它今天只有「逐条列文件」这一种形态，没有单位约定：

| 位置 | 事实 |
|---|---|
| `prompts/proposal-planner.md:20`（过程 4） | 变更范围只要求「实现文件 / 测试文件 / 不要修改」三节在场；同句唯一硬要求是「实现文件 MUST 列契约资产清单」——**零计量单位条款** |
| `prompts/proposal-evaluator.md:41`（R2） | 只查三节在场 +「实现文件和测试文件至少有一个非空」——不查粒度、不查形态 |
| `prompts/test-design-planner.md:18` | 粒度判据在这里才出现（契约面 × 入口的七行映射 + 模块级章节唯一） |
| `prompts/test-design-evaluator.md:47`（T6） | 「`out_of_scope` 无覆盖 / 所有 `in_scope` 项均有覆盖」——**`in_scope` 指的是什么没有定义** |
| 同上 `:53` / `:54`（T12 / T13） | 模块级章节唯一 + 落点由入口派生——判据的最下游两格 |

于是同一件事在两个相位各说一半：**清单在最上游产出（不知道单位），判据在最下游落地（已经晚了）**。上游按源文件的公开导出铺开，下游再按模块收敛，两边的粒度从第一行就分叉。

### 二 · 病灶只在 test-only 流显形，因为 requirement 链上有一道断点

| 链 | 走法 |
|---|---|
| requirement | proposal → **dev-design** → test-design → implement → test-gen → … |
| test-only | proposal → **code-analyze** → test-design → test-gen → … |

- `dev-design-planner.md:20` / `:41` 明写「变更清单必须覆盖 proposal『变更范围 - 实现文件』中的所有文件」——**测试文件不在覆盖义务里**，测试范围的粒度在 requirement 链上被这道断点掐住。
- test-only 链没有这道断点：`code-analyze-planner.md:9` / `:13` / `:17` / `:19` 四处把 proposal 的「测试覆盖范围」当作**测绘边界**，圈定面直接决定 `design.md` 列哪些模块分组 ⇒ 分组被灌成文件粒度 ⇒ 全链文件级。

这解释了为什么「面向所有文件导出」的测试范围只在 test-only 流上真出问题：它不是措辞瑕疵，而是**上游给了下游一个没有单位的集合**。

### 三 · 这张表在其余相位几乎无人逐条兑现（逐条核对读数）

| 相位 | 是否逐条消费 proposal「测试文件」表 | 证据 |
|---|---|---|
| `dev-design-planner` | 否（只覆盖「实现文件」） | `:20` / `:41` |
| `test-design-planner` | 否（`design.md` 分组 + 接口面派生） | `:9` 只读「变更范围、验收标准」；`:16` 起全从 design 分组派生 |
| `test-design-evaluator` T6 | 软压力，`in_scope` 未定义 | `:47` |
| `test-gen-generator` / `test-gen-evaluator` | 零参与（grep `proposal` 零命中） | 两份 md 不读 proposal |
| `code-review-evaluator` C8 | 读三节，判断锚「新功能 / API / 组件被实现」 | `:48` |
| `acceptance-evaluator` A1 | 只读验收标准 | `:29` |

⇒ 不存在「proposal 少列一个文件 → 下游判漏」的链路；因此**措辞可以放松**，不必给上游补判据，只要给边界一个单位。

### 四 · 证据（可复算的与不复现的，分开记）

- **可复算（本仓常态）**：`openspec/changes/archive/2026-12-04-module-definition-test-unit-alignment`（上一个变更自己）的 `test-design.md` 有 **7 个** `### <左侧> -> <测试文件>` 章节，右侧只指向 **2 个**测试文件（6 × `phase_table_test.rs` + 1 × `finish_test.rs`）。即「多个源文件 → 同一个测试文件」是本仓事实常态，逐文件清单与真实形状本就脱节。
- **可复算（大表存在）**：归档提案里「测试文件」表最长 38 行（`2026-12-02-archi-assets-phase-responsibility`）；该表用路径后缀「（新）」区分新建，**没有独立列**——既有文件修改（必须精确）与预期新建（落点本就该由下游派生）同表同列，读表者无从分辨。
- **不复现（如实记账）**：explore §三 记的「上个变更 proposal 的『测试文件』表 16 行」在归档件上实测为 **2 行**（两条都是既有测试文件的修改）。该数字不复现，本提案不据它论证；上面的 7 → 2 与 38 行两条替换它。

### 五 · 一句话结论

**问题不是「proposal 列得太多」，而是「这个表没有计量单位」**。处置只需一句话：测试范围以模块为单位、以模块的接口协议为表述口——判据、落点、分组一概不动，故不与上一轮「粒度单点收口」的裁决对撞。

---

## 提案

### 一 · 一处增量：给测试范围一个计量单位

| 落点 | 文本 | 为什么在那里 |
|---|---|---|
| `prompts/proposal-planner.md` 约束节（「理由文档的落点」之后、「叙事内容用简体中文」之前）新增一条 bullet | 定稿文本见下方代码块（逐字，含反引号） | 过程 4 那行已实测 **686 字符**（再追加到 800+，且该行已有四条断言依赖）；约束节是既有「产物该长什么样」条款的容身处（拓扑 / 登记、两条禁令、自查边界、md 落点都在此） |
| `openspec/specs/desktop-phase-prompts` 的「桌面端特性适配」段内新增**第 6 条**（原第 6 条「自查」顺延第 7 条），同批 `五件事` → `七件事` | 同义但用规范词（SHALL / MUST NOT），并保留「接口面的键名归契约写权相位与测试设计」的边界 | 给 prompt 条款一条可核对的规范锚，且让既有计数漂移（`spec.md:107` 说五件事、实列 6 条）同批清零 |
| 同一 requirement 新增 scenario `测试范围按模块计量` | 六串在场（五串 needle + 边界句）；表按模块列范围、零操作 / 类型级枚举要求 | scenario 与静态断言同源，避免「spec 说了、测试没守」 |
| `.../workflow/src/write/phase_table_test.rs` 新增用例 `提案规划者测试范围按模块计量` | 断言同一组六串在场 | prompt 与断言逐字对拍是既有约定（既有三条 proposal 用例同式） |

定稿文本（proposal-planner 约束节新增 bullet，逐字）：

```text
- 「变更范围 - 测试文件」以**模块**为计量单位、以**该模块的接口协议**为表述口——一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），不按源文件的公开导出逐条铺开；模块没有接口定义时，才退回按文件计。本相位只定范围粒度，不展开到操作 / 类型级。
```

六个判定串（prompt 与静态断言同源）：`以**模块**为计量单位` / `接口协议` / `模块 -> 文件` 二级从属 / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级`。

### 二 · 措辞定稿与取舍（零新词）

| 措辞 | 取舍理由 |
|---|---|
| 「计一处测试范围」而非「一个测试文件」 | 落点归 `test-design` 的 T13；proposal 越权定落点会与该判据打架 |
| 「`模块 -> 文件` 二级从属」 | 直接复用 `design.md` 两相位 planner 已有的模块分组词汇（`### 模块 <FQN>` + 文件子表），三段同构、零新词 |
| 「以该模块的接口协议为表述口」 | 测试面归属的唯一在手凭据是接口面；proposal 已命中 `archi_module`（入口三态 + 接口面键名摘要），不新增工具义务 |
| 「不展开到操作 / 类型级」 | proposal 的矩阵**无 `archi_api`**（已撤），操作面只能扫摘要——铺到操作级即与 `test-design` 的 T10 撞面 |
| 「模块没有接口定义时，才退回按文件计」 | 33 条 `schemaMissing` / 41 个无入口的现状退路；不写退路就会把大多数模块写成「不可测试」 |
| 只给正向 needle、**不写 retired** | 新规则没有旧形态；且「**不**按源文件的公开导出逐条铺开」自身包含旧形态子串——照「旧表述零命中」的惯例写反向断言会自打 |

### 三 · 三级词汇同构（本变更只是补第一格）

```
proposal     测试范围 ── 按【模块】计一处（接口协议为表述口）；模块无接口定义 ⇒ 退回按文件
design.md    变更清单 ── 【模块分组】→ 文件子表（既有「design.md 的模块层级与归属对齐」）
test-design  单元测试 ── 【模块级章节】/ 文件级章节（既有「测试单元粒度与测试文件落点…」）
```

三格用同两个词（模块 / 文件），且**判据仍只在第三格**：本变更给的是计量单位与表述口，不是映射表。

### 四 · spec 走 MODIFIED 整段（代价如实记账）

| 项 | 读数 |
|---|---|
| 基线段落 | `openspec/specs/desktop-phase-prompts/spec.md:73`–`:240`，`### Requirement: 桌面端特性适配（迁移是改写非搬运）` 共 168 行 |
| 本 delta 的 diff | 恰三处：① `:107` 「SHALL 指示五件事」→「七件事」② 插入新第 6 条、原第 6 条「自查」顺延第 7 条 ③ 新增一条 scenario |
| 为什么必须整段 | 要修计数漂移（`:107` 说 5 条实列 6 条）只能改这一段；且第 5 条（实现文件列法）与新第 6 条（测试文件列法）同属「变更范围怎么列」，主题相邻 |
| 为什么不再「留给后续清洗轮」 | 历史上「不修」的前提是**那一轮不碰该段**（`2026-12-03-element-root-uniqueness/proposal.md:268`）；本变更必须碰，前提失效 |
| **反向锚（最易误伤）** | `:114` 的「`dev-design-planner` / `code-analyze-planner` SHALL 指示五件事」实际就列 5 条——**计数正确，MUST NOT 被顺手改**。两处形近（`:107` 错、`:114` 对） |

### 五 · 决策与被拒绝的备选（逐条给理由）

| 决策 | 采纳 | 被拒备选与理由 |
|---|---|---|
| **D1 · 路线** | **A：只告知**（给 proposal 一句计量单位条款，判定权仍写「归 `test-design`」） | **B 清单语义换面**（拆「既有文件 / 新建文件」两种语义，新建一律不提名）：proposal 表更短，但要同步改 R2 与 acceptance / code-review 两处口径，且让 proposal 有权「整节不写」——放弃。**C 下游收窄 T6**（把 `in_scope` 定义成「实现面 + 验收标准」）：零上游改动，但 proposal 继续写噪音，且「5 个新增测试文件 vs 实际生成 1 个」的验收口径洞没堵——放弃 |
| **D2 · 措辞落点** | 约束节新增一条 bullet | **追加到过程 4 行尾**：686 → 800+ 字符，且那一行是「契约资产清单责任」的唯一承载（`phase_table_test.rs:5204` 以 `lines().find` 定位它），压测风险不划算——放弃。**新开 `### 测试范围` 小节**：改 prompt 结构，触发面大于收益——放弃 |
| **D3 · 架构契约资产** | **本相位零产出**（不新建 `Backend/Core/Workflow.md`、不新建 `Workflow.schema.json`），逐项写明成因 | ① **顺手补 `Workflow.md` 初稿**：本 change 不改变该模块的结构性理由（只加一句计量条款），无新理由可写；且会把 `docMissing` 35 → 34，与独立治理轮的账混在一起——放弃。② **写「由下游承接」的空清单**：T11 明写它不构成落地证据——放弃，改为逐项写零产出的事实与成因 |
| **D4 · `code-analyze` 圈定面** | **不动**：它消费的是 proposal 列出的范围，proposal 改成按模块列之后圈定面自然是模块集 | **同批把「文件集」写死成「模块集」**：会在两个相位各持一份粒度定义（正是要避免的双写），且 explore §6.4 的定稿未纳入——放弃 |
| **D5 · spec 形态** | **MODIFIED 整段**（拷贝后改三处） | **另起 ADDED 只写新条款**：计数漂移留在基线（`:107` 永远说五件事实列七条），且同一段规则被切成两份持有者——放弃 |
| **D6 · 断言形态** | 只加正向 needle | **加 retired（旧表述零命中）**：新规则无旧形态，且草案自身含旧形态子串——放弃 |

### 六 · 与 explore 的收口（含两处对账）

| 项 | explore 状态 | 本提案 |
|---|---|---|
| 路线 | §六 定稿 A | 沿定稿（D1）；不加闸、不改判据 |
| 三处落点 | §6.4 四点（prompt / spec / 测试 / 版本） | 四点照办；版本号按实测基线修正（见下行） |
| 版本号 | 记 `0.7.43` → `0.7.44` | **已过期**：基线实测 `packages/desktop/package.json` = `0.7.42`（`455504446d1d` 已推进到该值）⇒ 本变更为 `0.7.42` → `0.7.43`。落地时以实际基线 +1 patch 为准，MUST NOT 机械照抄 explore 的数字 |
| 现场证据「16 行」 | §三 记 16 行 | **不复现**：归档件实测 2 行（见「问题 · 四」）；已换用可复算的两条证据 |
| T6 的 `in_scope` | §6.7 记录、不处置 | 沿定稿不处置；写入风险（R5）留痕 |
| 无 test-only 归档样本 | §6.6 | 写入风险（R6）；不设「取既有 change 重排演练」类 AC |
| 41/48 无入口、收益面窄 | §七 末条 | 写入风险（R7）；本变更不治理入口，属独立治理轮 |

---

## 能力

### 新增能力

**无。** 载体是既有的 14 份角色 prompt 与既有能力 `desktop-phase-prompts` 的「桌面端特性适配」段——拆出新能力会把同一份 prompt 清单、同一张注入矩阵、同一批静态断言变成两份持有者。

### 修改的能力（一项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-phase-prompts` | MODIFIED ×1 | 「桌面端特性适配（迁移是改写非搬运）」：`proposal-planner` 段的计数 `五件事` → `七件事`；插入新第 6 条「测试范围的计量单位」（模块为计量单位、接口协议为表述口、`模块 -> 文件` 二级从属、模块无接口定义才退回按文件计、不展开到操作 / 类型级）；原第 6 条「自查」顺延第 7 条；新增 scenario `测试范围按模块计量`。其余段落与 **21 条既有 scenario 逐字保留**（delta 内共 22 条，含新增 1 条；工具引用纪律表、拓扑 / 登记两段 handoff、矩阵判据对象名、T11 语义、`dev-design-planner` / `code-analyze-planner` 段的「五件事」全部不动） |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-agent` | 工具面零改动：`archi_module` 的既有读数（入口三态 + 接口面键名摘要）够用；注入矩阵 `(phase, role)` 白名单五维不变，`proposal-planner` 仍零 `archi_api` / 零 `archi_generate` |
| `desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-model` / `repo-archi-model` | 契约资产与判据面零改动；模型零拓扑零登记（54 元素 / 142 关系 / `structuralErrors` 空）；`docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41 三读数不变 |
| `desktop-change-orchestration` / `desktop-workflow-write-face` | 相位序、步序列、写权矩阵、`include_str!` 装配面零改动；本变更只改被装配的文本内容；`finish.rs` 的清单派生零 diff |
| `desktop-test-execution` | 执行门禁零改动 |
| `desktop-archi-gate` / `desktop-archi-drift` | `ArchiCheck` 结论语义与判据词表零增删 |
| `desktop-archi-canvas` / `desktop-archi-contract-panel` 等读面 | 不读 prompt 文本，零影响 |

---

## 变更范围

> **权威清单（逐行销账，不按表外反推）**：① 下表每行 MUST 有对应改动，零 diff 行须在实现期说明并给核实依据；② `git status --porcelain` 出现**表外文件**时先按本 change 的 spec delta 逐条对照——delta 要求改的 MUST 补登进表，delta 未要求的才判误改；③ **换面类改动须先追到所有硬编码它的断言**（prompt 文本的 needle 面在 `phase_table_test.rs` 一处；本变更不动任何被多处守卫的计数——「五件事 / 七件事」只出现在 spec，不入测试）；④ 本 change 目录与 `openspec/specs/**`（基线 zero-touch）不在销账面。

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md` | 约束节新增一条 bullet（+1 行，落在 `:39`「理由文档的落点」与 `:40`「叙事内容用简体中文」之间；定稿文本逐字见「提案 · 一」代码块，含 `模块 -> 文件` 两侧反引号）。**零改动面**：过程 4（`:20`）/ 工具行（`:34`）/ 拓扑与登记三件套（`:35`）/ 两条禁令（`:36`）/ 写面与边界（`:37`）/ 自查边界（`:38`）/ md 落点（`:39`）/ 语言纪律（`:40`）逐字不变 |
| `packages/desktop/package.json` | `version` `0.7.42` → `0.7.43`（`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随，零 diff；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |

#### 架构契约资产（本 change **零产出**，逐项说明 —— T11 的核对对象）

| 资产 | 落点（经 `archi_module` 取，不手拼） | 状态 | 说明 |
|---|---|---|---|
| 模型声明（拓扑 / 登记） | `.dev-team/architecture/graph/model/*.toml` | **零改动** | 本 change 落在元素覆盖范围内的改动只有 `Backend.Core.Workflow`（`kind = package`，`path` = `./packages/desktop/src-tauri/crates/core/workflow/`）下的两个文件；`packages/desktop/package.json` 在 `Desktop` 的 `path`（`./packages/desktop/src/`）之外，是仓库基建文件、无元素归属。零拓扑（零元素 / 零关系 / 零 `kind` / 零层级）、零登记定稿（`path` / `entry` / `apis` 一个不动）。本相位 `archi_drift` 实测：54 元素 / 142 关系 / `structuralErrors` 空 |
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Workflow.schema.json` | **不在盘且零产出** | 角色 prompt 是静态文本，不进任何模块的 op / 类型面；该文件是既有 `schemaMissing` 33 债之一，补写属下游契约相位（D3） |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Workflow.md` | **不在盘且零产出** | 本 change 不改变该模块的结构性理由（只加一句计量条款）——无「初稿」内容可写；该文件是既有 `docMissing` 35 债之一，定稿权在登记相位（D3） |
| 生成物 | `.i.rs` / `.i.ts` | **零改动** | 接口定义零变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate` |

### 测试文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` | 新增一条用例 `提案规划者测试范围按模块计量`，追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后。断言六串在场：`以**模块**为计量单位` / `接口协议` / `模块 -> 文件` 二级从属 / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级`。**零 retired 断言**（D6）。**既有三条用例逐字不动**：`提案规划者只写拓扑且两条禁令在场`（`:4986`）/ `提案规划者契约资产清单责任`（`:5204`）/ `提案规划者自查边界只到拓扑类`（`:5229`） |

### 不要修改

| 对象 | 理由 |
|---|---|
| `openspec/specs/**` | 基线 zero-touch（delta-only） |
| `.../prompts/proposal-evaluator.md` | R1–R11 零增删（本变更不加闸）；出现 diff 即误改 |
| `.../prompts/test-design-planner.md` / `test-design-evaluator.md` | 粒度判据单点在那一相位，本变更不碰；T6 的 `in_scope` 歧义按「不处置」留痕（R5） |
| `.../prompts/code-analyze-planner.md` | 圈定面措辞不动（D4） |
| 其余 9 份角色 md（`dev-design-planner` / `dev-design-evaluator` / `code-analyze-evaluator` / `implementation-generator` / `implementation-evaluator` / `test-gen-generator` / `test-gen-evaluator` / `code-review-evaluator` / `acceptance-evaluator`） | 与本条款无关；`test-gen-*` 的 G1–G3 与 5 列用例表逐字保留（既有窗口期） |
| `.../workflow/src/write/phase_table.rs` | 装配面零改动：14 条 `include_str!` 字面路径与角色表逐字不变 |
| `.../core/orchestration/src/finish.rs` 与 `finish_test.rs` / `prompt_test.rs` | 清单 ID 序与派生规则零改动（本变更不动任何 Check List） |
| `packages/desktop/src-tauri/crates/infra/agent/src/**`（`compose_test.rs` / `archi_knowledge_test.rs`） | 工具集合断言与骨架断言零改动（骨架相位名零命中是不变量） |
| `.dev-team/architecture/**` | 模型 / 接口定义 / 模块文档 / 生成物全零改动（见上表）；`graph/` 一级仍只住 `model/`（MUST NOT 出现 `INDEX.toml`） |
| `packages/desktop/src-tauri/Cargo.toml` | 版本纪律：crate 版本行 MUST NOT 跟随 |
| `src/types/generated/**` / `src-tauri/src/bindings/**` | 零 DTO 变化 ⇒ 不需要 `bindings:export` |

### 已知存量 spec 漂移（本变更的口径，点名以免被当成新引入）

| 位置 | 现状 | 口径 |
|---|---|---|
| `desktop-phase-prompts` · `:107` 「指示五件事」 | 实列 6 条 | **本 delta 修**（同批清零为「七件事」实列 7 条） |
| `desktop-phase-prompts` · `:114` 「指示五件事」 | 实列 5 条 | **计数正确，MUST NOT 改**（反向锚） |
| 同一 requirement 的 scenario「与骨架措辞的三层锚点」末句「三份 planner md 与骨架**字节零变化**」 | 那是上一变更（`2026-12-02-archi-assets-phase-responsibility`）的快照锚 | 本变更必须改 `proposal-planner.md` ⇒ 该句按「**判据句**逐字不变」读（本变更不碰拓扑 / 登记判据句）。delta 内逐字保留，不在本变更改它 |
| `desktop-archi-api-check` 的基线表（`docMissing` 38 / 分母 49） | 与当前模型读数（35 / 33 / 41 / 54 元素）不一致 | 该能力明写「读数归工具现算」，属既有漂移，本变更不修（改动它会牵动独立治理轮） |

---

## 验收标准

1. **AC-1 · prompt 条款（实现文件 1）**：`prompts/proposal-planner.md` 的约束节含六串——`以**模块**为计量单位`、`接口协议`、`模块 -> 文件` 二级从属、`不按源文件的公开导出逐条铺开`、`退回按文件计`、`不展开到操作 / 类型级`；且全篇四串零命中：`dev-design`、`相位落地`、`后续相位`、`backtrack`（零跨相位指路不变）。**验收动作**：读该 md 的约束节，逐串核对。
2. **AC-2 · spec delta 形态**：`specs/` 恰 **1 个**能力目录（`desktop-phase-prompts`）；该 delta 只有一个 `## MODIFIED Requirements` 块，requirement 标题与基线 `:73` 逐字一致；与基线 `:73`–`:240` 对拍，**diff 恰三处**（计数 `五件事`→`七件事`、新第 6 条 + 自查顺延第 7 条、新 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；其余段落与 21 条既有 scenario 逐字保留（delta 内共 22 条）；新增 scenario 的 `#### ` 标记恰 4 个 `#`。**验收动作**：`diff` 基线整段与 delta 整段，逐行确认。
3. **AC-3 · 静态断言（测试文件 1）**：`phase_table_test.rs` 新增用例 `提案规划者测试范围按模块计量` 在场且断言六串；既有三条用例（`:4986` / `:5204` / `:5229`）**逐字零 diff**；全仓零新增 retired 断言。**验收动作**：`git diff` 该文件只显示一处新增块；全仓测试全绿（基线 `reports/baseline/summary.json`：11679 passed / 0 failed；本变更新增 1 条用例 ⇒ 计数 +1）。
4. **AC-4 · 反向锚与零 delta**：`spec.md` 的 `:114`「`dev-design-planner` / `code-analyze-planner` SHALL 指示五件事」逐字不变且该段仍列 5 条；`proposal-evaluator.md` / `test-design-*.md` / `code-analyze-planner.md` / 其余角色 md 零 diff；`phase_table.rs` / `finish.rs` / `compose_test.rs` / `archi_knowledge_test.rs` 零 diff。**验收动作**：`git diff --stat` 逐文件核对。
5. **AC-5 · 零越界与版本**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录；`packages/desktop/package.json` 由 `0.7.42` 变 `0.7.43`、`src-tauri/tauri.conf.json` 与 `src-tauri/Cargo.toml` 零 diff；`.dev-team/architecture/**` 零 diff，`archi_drift` 读数不变（54 / 142、`structuralErrors` 空、`docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41）；`src/types/generated/**` 零 diff。**验收动作**：`git status --porcelain` + `archi_drift` 复读。

---

## 风险

| 风险 | 处置 |
|---|---|
| **R1 · Prompt-only，可被绕过**（模型仍按文件铺开） | 这是用户裁决的取向（只告知、不加闸）：判据不动 ⇒ 无硬闸可加。缓解：条款写成硬句（「以模块为计量单位」「不按…逐条铺开」）+ 静态断言在场；真伪由下一次真实 test-only 运行观察（R6） |
| **R2 · 「只告知」不产生可验收的行为变化** | 本变更的 AC 全是静态物在场（条款 / scenario / 断言），MUST NOT 把「proposal 真的按模块写了」当 AC ——没有判据就没有验收口径，如实记账 |
| **R3 · 与上一轮 G9 的张力**（proposal 若顺手产出模块分组，即复发双写） | 条款只给「计量单位 + 表述口」，明写「本相位只定范围粒度」；新 scenario 追加一句「proposal MUST NOT 因此产出模块分组或测试文件落点」；分组仍只在 `design.md` |
| **R4 · 越界定落点**（把「计一处」读成「一个测试文件」） | 措辞刻意选「计一处测试范围」而非「一个测试文件」；落点归 `test-design` 的 T13 逐字保留 |
| **R5 · 与 T6 的隐性张力**：proposal 从「逐文件」变「按模块计一处」后，T6「所有 `in_scope` 项均有覆盖」若被读成「测试文件表逐条要有章节」，模块级一章对应 N 条清单项时可能被判缺 | 沿 explore §6.7 的裁决**不处置**（用户取向是不加判据、不动 T6）；在 `test-design` 侧仍按既有 T2 / T8-U1 / T12 / T13 判粒度。留痕于此，供下一轮决策 |
| **R6 · 零仓内样本 ⇒ 只能静态验收** | `openspec/changes/archive/*` 无 test-only 样本（requirement ×12 / bug-fix ×1）⇒ 不设「取既有 change 重排演练」类 AC；验收只有静态断言 + **下一次真实 test-only 运行**的观察。观察项由该次运行自行暴露，本变更不预判 |
| **R7 · 收益面窄**（`apiEntryMissing` 41 / 48 个 `path` 非空元素未声明入口 ⇒ 多数仍退回按文件计） | 沿既有「未声明即一等状态」口径；本变更不治理入口（属独立治理轮）。条款保留退路（「模块没有接口定义时，才退回按文件计」），不把现状写成「不可测试」 |
| **R8 · 断言与 prompt 逐字对拍只改一边即红** | 断言与 prompt 条款**同批**落地；AC-1 与 AC-3 分别守两侧；反向锚（`:114` 计数、其余 13 份 md、`phase_table.rs`）作为零改动证据 |
| **R9 · 计数漂移改了错的一处**（`:107` 错、`:114` 对，两处形近） | AC-2 要求 diff 恰三处 + AC-4 单独断言 `:114` 逐字不变且仍列 5 条；spec 文本内保留「反向锚」备注 |
| **R10 · `code-analyze` 的「测试覆盖范围」仍无粒度定义** | 这是 D4 的已知代价：它消费 proposal 列出的范围，proposal 改成模块后圈定面自然成为模块集；若实跑仍出现文件粒度分组，按 R6 的观察项记，另起变更处理，MUST NOT 在本变更顺手改它 |
| **R11 · 版本号照抄 explore 已过期的数字** | 以实测基线为准：`0.7.42` → `0.7.43`（explore 记的 `0.7.43` → `0.7.44` 是过期的读法）；AC-5 以 `package.json` 实读对拍 |
