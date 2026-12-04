# 提案: module-definition-test-unit-alignment

> **变更**: module-definition-test-unit-alignment（explore 标题「模块定义 ⇄ 测试单元：契约优先的测试设计对齐」）
> **日期**: 2026-12-04
> **状态**: draft（回溯重做修订 R1）
> **修订 R1（两处声明面补登，均为声明缺口、不换方案）**: ① **「测试文件」表补登 `.../core/orchestration/src/finish_test.rs`**——该既有守卫 `parameters的evaluator臂enum逐值对拍八份语料` 硬编码 test-design 清单 ID 序 `T1`…`T11`，AC-5 把语料扩到 T13 后必红（`reports/test/.../report.json` 的 `error_cases` 已实测命中：`left = T1…T13` / `right = T1…T11`）；口径 = **`T1`…`T13` 随动、断言语义不变**，回归用例由 test-design 补、施工由 test-gen 承接。② **「变更范围 - 边界」补入 `.dev-team/architecture/graph/INDEX.toml` 的清理口径**——工作树里那份**未跟踪**同名文件是提交 `af4975034706` 删除版的字节复本（非本 change 产物），与 foundation 的 `仓内graph目录一级只住model` 实测读数互斥（同一报告里实测 `left = ["INDEX.toml","model"]`），**已清理**；下游收口按「`graph/` 一级只住 `model/`」对拍，MUST NOT 把它当「基线保留」。
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是病与方案、§2 是三条已生效前提、§3 是映射与判据增量、§4 是裁决与待决、§5 是范围与静态断言、§6 是风险、附录 A 是事实索引、附录 B 是已否决方案）
> **性质**: **纯 prompt + 判据的规则换面**——`design.md` 加一级模块分组（FQN / 入口 / 覆盖 / 修改意图 + 无归属），`test-design.md` 的测试单元由「契约面 × 入口」两个正交判据决定，evaluator 的 D10 / CA2 / T2 / T8-U1 收紧并新增 T12 / T13。零代码逻辑改动、零 DTO / 零生成物 / 零架构模型拓扑改动。
> **不含（范围收口）**：① **test-gen 不同批**——它遵从 `test-design.md` 的设计，5 条现状冲突（用例表 5 列 vs 设计侧 4 列、测试文件与每个源文件同目录、G1「源码每个公开方法均被覆盖」、G2「与源码共存同一目录」、G3「`测试文件` 列已创建」）在本次后**仍然存在**，属已知窗口期；② **不补 41 个未声明的入口**——模型治理独立变更，本方案只把「未声明」当一等状态；③ 不设计组件的接口协议（barrel 型组件多数无 schema，属「前端契约」议题）；④ 不改归属判定（`OwnerIndex` 已成熟，本变更只消费）与判据档位（`gate` 已退出定级）；⑤ 不新增 archi 工具（evaluator 不需要冲突工具）；⑥ **不新建 / 不修改任何架构契约资产**（含 `Backend.Core.Workflow` 当前缺失的模块文档与接口定义——它们是既有 `docMissing` / `schemaMissing` 债，补写属登记与契约面，不在本相位写权内）。

---

## 问题

### 一 · 测试的粒度由源码文件决定，而不是由契约模块决定

模块早已有接口协议（`<叶段>.schema.json`），但测试设计仍按 `path` 枚举源文件，为**每个文件**配一个测试章节；契约面退化成章节内额外的 `#### 待测功能` 条目，不是测试的**结构单元**。四个环节串成一条闭环，每一环都在执行自己的规则：

| 环节 | 现状 | 后果 |
|---|---|---|
| `design.md`（dev-design / code-analyze） | 变更清单只有文件清单，**没有「模块」这一级** | 下游无从按模块分组，只能按文件推 |
| `test-design` 过程 4a | 「同一模块根可出现多次，每次配一个测试文件」 | 模块只是**标签**，章节仍是 per-file |
| `test-design` 的 T8-U1 | 「左侧为文件路径**或**模块根路径，两者同判」 | per-file 判 pass |
| `test-gen` 的 G1 | 「源码每个公开方法均被覆盖」 | 粒度被**再拉回**文件 |

于是 **per-file 产物可以全绿**——这不是 Agent 违抗契约，是它在正确执行规则。判据（T8-U1 的「两者同判」与 4a 的「可出现多次」）把模块级与 per-file 判成同一件事，任何收紧都被这条同判抹平。

### 二 · 三个词混用，`path` / `entry` / FQN 各答一问

| 词 | 回答 | 基数 | 来源 |
|---|---|---|---|
| `path` | 这个文件归谁 | 可多条 | 模型声明，**登记层事实** |
| `entry` | 实现从哪进 / 测试文件放哪 | 单值三态 | 模型声明 |
| FQN | 这是哪个模块（**对齐键**） | 唯一 | 元素身份 |

测试设计今天只有「模块根」一个词，三个问题挤在同一个位置上：章节标题该写 FQN（身份）还是入口路径（落点锚）？「同一模块根可出现多次」把身份与落点合并，于是落点无法派生、身份无法对齐。**FQN 是设计侧与评估侧唯一的对齐键，`entry` 是唯一的落点锚**——两者 MUST NOT 再混用。

### 三 · 方案已在 explore 收敛为两条正交判据

```text
有效契约 + entry 已声明      ⇒ 模块级：schema 派生 + entry 同级测试文件
有效契约 + entry 未声明      ⇒ 文件级（schema 仍作测试面，但无落点锚）
有公共 API 表 + entry 已声明  ⇒ 模块级：公开导出
其余                        ⇒ 文件级
```

**契约面决定「测什么」，`entry` 决定「测试文件放哪」**——两者都成立才是完整的模块级测试。只看其一 MUST NOT 判出模块级。

### 四 · 一句话结论

**问题不是「模块根这个词没写清楚」，而是「测试单元没有被定义为独立的结构单元」**。处置必须同时做三件事：`design.md` 加一级模块分组（给出身份、落点锚、归属范围、修改意图）、`test-design` 用两个正交判据显式映射到粒度与落点、evaluator 取消「两者同判」并新增章节结构与落点两条判据。只做其中一件，粒度都会被另一环节拉回文件。

---

## 提案

### 一 · `design.md` 的模块层级（dev-design / code-analyze）

在变更清单的**文件清单之上加一级模块分组**；分组是**登记层**事实——它登记磁盘上已有的分组，判定归 `path`，MUST NOT 是设计者的裁量空间。

```text
## 变更清单（dev-design 保留「新增 / 修改文件」子表；code-analyze 保留「被测文件」子表）
### 模块 Backend.Core.Notification          ← FQN：身份与对齐键
- 入口: packages/.../notification/src/lib.rs ← entry：落点锚（单值；仅当已声明时写出）
- 覆盖: packages/.../crates/core/notification/ ← path：归属范围（可多条）
- 修改意图: 新增行为                          ← 四值封闭
- 新增文件: ...
- 修改文件: ...

### 无归属
- 文件: packages/desktop/src/lib/parse.ts
- 原因: 不在任何模块的覆盖范围内
```

| 字段 | 回答 | 谁消费 |
|---|---|---|
| `### 模块 <FQN>` | 这是哪个模块 | `test-design` 的章节对齐键（T2 / T12） |
| `入口` | 实现从哪进 / 测试文件放哪 | 落点派生（T13） |
| `覆盖` | 这个文件归谁 | 归属判定、无归属核对 |
| `修改意图` | 本次对模块做什么 | 「无测试变更」判定（公开面不变的两个值） |

- `修改意图` **四值封闭**：`新增行为` / `修改行为` / `纯重构` / `内部实现`。后两值均表示公开面不变；封闭是为了让下游可机械判定「无测试变更」，开放取值等于把判断推回人。
- dev-design 与 code-analyze **同形**：同一组字段名与顺序；差异只在文件子表的语义（新增 / 修改 vs 被测）。
- **没有「测试单元」列**——粒度由 `test-design` 判，`design.md` 只登记归属与意图；提前判粒度会让两处判据各写一份。
- **入口未声明 MUST NOT 编造**（含「按语言约定推定默认入口」一类补法）；未声明的后果（测试降级为文件级）由下游映射承接。

**「无归属」的边界**（每条 MUST 写原因）：

| 允许 | 禁止 |
|---|---|
| 不在任何模块的覆盖范围内 | 模块覆盖范围之内的实现文件（应留在模块分组内做补充测试） |
| 落在两个元素范围重叠处（范围重叠是模型可存在的合法形态，`siblingOverlap` / `ancestorContainment` 只到 `warn`） | 为图省事而拆出的文件 |

### 二 · `test-design`：两个正交判据的显式映射

| design 分组 | 契约面 / 意图 | 测试单元 | 测试面 | 测试文件落点 |
|---|---|---|---|---|
| 模块（入口已声明） | 有效契约 | 模块级 | 接口定义的 op / 具名类型 | 入口同级 |
| 模块（入口已声明） | 无契约但有公共 API 表 | 模块级 | design 公共 API / 源公开导出 | 入口同级 |
| 模块（入口已声明） | 无契约也无 API 表 | 文件级（降级） | 文件公开导出 | 按文件约定 |
| 模块（显式「无入口」） | 任意 | 文件级 | 文件公开导出 | 按文件约定 |
| 模块（**入口未声明**） | 有效契约 | 文件级（被迫降级） | 接口定义的 op / 具名类型 | 按文件约定 |
| 模块 | 纯重构 / 内部实现（公开面不变） | 无测试变更 | 既有测试 | — |
| 无归属 | — | 文件级 | 文件公开导出 | 按文件约定 |

- **有效契约** = 接口定义可解析且有 op 或具名类型；`unreadable`（不可解析）或 AC 要求接口协议而接口定义缺失 ⇒ `## 不可测试项`，**不静默降级**（T11 仍判 fail）。
- **落点**：模块级测试文件由入口派生——`<入口目录>/<入口主干><测试后缀>`；`lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx`；`main.rs` 例外（无库目标，走内联 `#[cfg(test)]` 或记 `## 不可测试项`）。
- **入口未声明（含显式「无入口」）⇒ MUST NOT 出模块级章节**；有效契约时接口定义仍作测试面（`#### 待测功能` 仍从接口面派生），落点按文件约定。planner 记「建议上游补入口」——降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明。
- **「无测试变更」不能是空白产物**：写清 design 的意图、公开面未变的证据、保留的既有测试；判据是**公开面是否变化**，不是意图字段的字面或 commit 措辞——公开面变化时仍 MUST 更新测试。
- **取数面只到接口定义**：生成物（`.i.*`）与任何生成物读数 MUST NOT 进入 `test-design` 的取数面（生成物归 `test-gen` 相位，那时入口已落盘）。
- **字段名纪律**：两份 `test-design` md 用「入口」表述，MUST NOT 出现 `entry` / `resolvedEntry` 等字段名（不复述工具响应字段；字段身份只在登记相位持有）。

### 三 · evaluator 判据增量

| 判据 | 增量 |
|---|---|
| dev-design **D10** | 加四条归属判据：每个变更文件恰在一个模块分组或无归属；分组与归属读数一致；无归属逐条写原因；模型已声明入口的模块必须写出该字段 |
| code-analyze **CA2** | 同上（「被测文件」语义） |
| test-design **T2** | 「被测文件或模块」列与 `###` 左侧双向一致，**左侧按粒度判** |
| test-design **T8-U1** | 有效契约 + 入口已声明 ⇒ 模块 FQN；其余 ⇒ 文件路径。**取消「两者同判」** |
| test-design **T12**（新增） | 章节结构：有效契约且入口已声明的模块恰一个章节，不得按源文件拆章 |
| test-design **T13**（新增） | 落点：测试文件路径由入口派生（主干 + 测试后缀）；入口未声明时 MUST NOT 出模块级章节 |
| test-design **T11** | **逐字不变**：AC 要求接口协议时契约资产仍须在盘 |

### 四 · 工具面：不新增

`archi_module` 已出线「入口读数」与「覆盖范围」，`design` 与 `test-design` 的 executor 可逐个查。新增工具要改五处（挂载清单 / 铸造判据 / 沙箱 / 注入矩阵 / 静态断言），而 evaluator 并不需要冲突工具——模型自相矛盾（同根 / 同入口 / 入口越界）在装载期就停摆，那样的图构造不出来。**顺带的三条已生效前提**（本变更只消费、不改写）：

1. 归属 `owner_of` 恰两结果（元素 / 无主），`.i.*` 由入口派生恒等命中——没有第三态可供 evaluator 判。
2. 档位由判据语义类别 × 是否有代码派生，不读元素的 `gate`；`apiEntryMissing` 恒 `warn`，所以「入口未声明」不阻断流程（41/48 长期存在的原因）。
3. 两个契约写权相位本就有 `ArchiCheck` 且与 `ApiGenerate` 相邻 ⇒ **给 design 加前置检查步是重复劳动**（附录 B.2 已否决）。

### 五 · 41 个未声明入口的处置：C（软提示 + 逐步补），不前置治理

48 个 `path` 非空元素里只有 6 个声明了 `entry`、1 个写 `"none"`、其余 41 个未声明（本相位登记读数：39 个可机械推导 + 1 个多解 `Desktop.Shell` + 1 个无解 `Desktop`）。三选项比较：

| 选项 | 后果 | 裁决 |
|---|---|---|
| A · 接受降级、不提示 | 方案对 85% 模块静默失效，只有 6 个模块受益 | 否 |
| B · 前置治理（先补 41 个入口） | 阻塞本变更，且补入口属独立治理轮 | 否 |
| **C · 软提示 + 逐步补** | 未声明即记「建议上游补入口」，仍降级；渐进生效、不卡死 | **采纳** |

**这不阻塞启动**：无论 B 还是 C，prompt 条款与 evaluator 判据都是同一套。**启动前只需人工核对一次**：目标 change 涉及的模块里未声明入口的占多少——少则 C 够；若整片改动落在未声明的模块上（例如集中改 `Desktop.Views.*`），提请在独立的模型治理轮里先补。本 change 自身涉及的 `Backend.Core.Workflow` 就是 41 个之一，**同样不补**（口径一致，见「不含 ②」）。

### 六 · 与 explore 的收口（裁决落地，不再留待决）

| 项 | explore 状态 | 本提案 |
|---|---|---|
| G4 工具形态 | 倾向不新增 | 定稿：不新增（§四）；本变更零工具面改动 |
| G6「无测试变更」判据强度 | 倾向弱 | 定稿：弱判据——prompt 条款 + 逐条列证据（意图 / 公开面未变 / 保留的既有测试三件套）；强判据需要「基线」概念或判定器，两者当前都没有 |
| G7 无归属边界 | 已定，待条款化 | 定稿：条款化（§一 允许 / 禁止两列表） |
| G9 分组起点 | 倾向 proposal 只列文件 | 定稿：`proposal.md` 只列文件，分组在 `design.md`（少一处漂移源；本提案自身不写模块分组） |
| G11 spec delta 范围 | 留给 proposal | 定稿：**恰 1 个能力** `desktop-phase-prompts`（MODIFIED ×1 + ADDED ×2）——载体是 14 份 md 中的 6 份与两处测试面守卫（`phase_table_test.rs` 的断言面 + `orchestration/src/finish_test.rs` 的清单 ID 序守卫，后者随动不改语义），工具面与模型面零 delta |
| G17 验收方式 | 静态断言 + 一次真实 change 演练 | 定稿：AC-6 / AC-8（演练结论须落盘，MUST NOT 口头声明） |

### 七 · 阶段与「不含」（test-gen 的窗口期必须写明）

阶段一（`design.md` 模块层级）+ 阶段二（`test-design` 粒度）**同批交付**；~~阶段三 test-gen 对齐~~ **不做**。

代价必须记账：test-gen 遵从 `test-design.md` 产出，其现状有 5 条与模块级设计冲突——「用例」表按 5 列解析 vs 设计侧 4 列、测试文件与每个源文件同目录（不看入口）、G1 / G2 / G3 三条判据。**⇒ 模块级测试在 test-gen 侧可能被判 fail 或生成到错误目录。这是已知窗口期，不是缺陷。** 处置：阶段二落地后跑一次真实 change（AC-8），把命中情况逐条记账。

---

## 能力

### 新增能力

**无。** 载体是既有的 14 份角色 prompt 与静态断言面，规则面归 `desktop-phase-prompts`。拆出新能力会把同一份 prompt 清单与同一张注入矩阵变成两份持有者——该能力已持有「14 个静态角色知识文件清单」「archi 工具引用纪律」「evaluator 知识不含落账 / 路由指令」与断言登记，模块分组与粒度映射只是它的新关注点。

### 修改的能力（一项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-phase-prompts` | MODIFIED ×1 + ADDED ×2 | ①「桌面端特性适配（迁移是改写非搬运）」：`test-design-planner` 的章节条款——「左侧写**模块根**」→「模块 **FQN**」、③「同一模块根可出现多次」→「有效契约且入口已声明的模块恰一个模块级章节（MUST NOT 按源文件拆章）」；两处 scenario 随动（三级标题写 FQN、evaluator 清单列到 T13）；另增一条「清单 ID 序的消费面」bullet 与一条 scenario（`T1`…`T13` 的两处守卫——`phase_table_test.rs` 与 `orchestration/src/finish_test.rs`——同批随动、断言语义不变、`id.enum` 仍由 `checklist_entries` 单源派生）。其余段落与 scenario **逐字保留**（工具引用纪律表、拓扑 / 登记两段 handoff、矩阵判据对象名、T11 语义全部不动）②新增「`design.md` 的模块层级与归属对齐」：分组三字段 + 修改意图四值 + 无归属的允许 / 禁止 + D10 / CA2 四条归属判据 ③新增「测试单元粒度与测试文件落点由契约面与入口共同决定」：七行映射 + 落点派生与命名 + 被迫降级 + 「无测试变更」证据三件套 + 取数面只到接口定义 + T2 / T8-U1 / T12 / T13 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-agent` | 工具面零改动：`archi_module` / `archi_search` 的既有读数够用（§四）；注入矩阵 `(phase, role)` 白名单五维不变，`test-design-planner` 仍 `[module, search]`、`test-design-evaluator` 仍矩阵外零工具名 |
| `desktop-archi-model` / `repo-archi-model` | 模型拓扑与字段面零改动（54 元素 / 127 关系）；`entry` 三态与 `path` 语义逐字沿用；41 条入口债按「不补」口径继续成立 |
| `desktop-change-orchestration` | 相位序与端口零改动；本变更**不加前置检查步**（§四 · 3）；`orchestration/src/finish_test.rs` 的清单 ID 序守卫随动属**测试面机械随动**（`id.enum` 仍由 `checklist_entries` 单源派生、`finish.rs` 零 diff），不构成本能力的 delta |
| `desktop-test-execution` | 执行门禁零改动；产物形态的变化归 `test-gen`，而它不同批（§七） |
| `desktop-archi-gate` | `ArchiCheck` 结论语义零改动；判据词表零增删 |
| `desktop-workflow-write-face` | 相位表装配（`include_str!` 14 条字面路径）与写权矩阵零改动；本变更只改被装配的文本内容 |

---

## 变更范围

> **权威清单（逐行销账，不按表外反推）**：① 下表每行 MUST 有对应改动，零 diff 行须在实现期说明并给核实依据；② `git status --porcelain` 出现**表外文件**时先按本 change 的 spec delta 逐条对照——delta 要求改的 MUST 补登进表，delta 未要求的才判误改；**换面类改动须先追到所有硬编码它的守卫**（同一处清单口径可能被多个 crate 的测试各守一份——本 change 的清单 ID 序就有 `workflow` 与 `orchestration` 两处，漏登即红）；③ 本 change 目录、`openspec/specs/**`（基线 zero-touch）与工作树侧的 `graph/INDEX.toml` 清理（见「边界」，git 面无 diff）不在销账面。

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md` | 变更清单过程条加**模块分组**：`### 模块 <FQN>` + `入口` / `覆盖` / `修改意图`（四值封闭）+ 「无归属」段（每条写原因、允许 / 禁止两类）+ 「子表 MUST NOT 新增『测试单元』列」禁令 + 「模型已声明入口的模块必须写出该字段，未声明 MUST NOT 编造」；`入口` / `覆盖` 取模型声明（`archi_module`），零路径模板、零字段形态长表 |
| `.../prompts/dev-design-evaluator.md` | D10 加四条归属判据（每文件恰一模块或无归属 / 分组与归属读数一致 / 无归属写原因 / 已声明入口必须写出）；D1–D9 逐字保留；措辞用「入口」不复述字段名 |
| `.../prompts/code-analyze-planner.md` | 同上（「被测文件」语义；与 dev-design **同形**：同一组字段名与顺序） |
| `.../prompts/code-analyze-evaluator.md` | CA2 加同一组四条归属判据；CA1 / CA3–CA9 逐字保留 |
| `.../prompts/test-design-planner.md` | 过程 1（从 design 的模块分组取分组键）/ 3（映射对左侧按粒度）/ 4a（模块级写 FQN、`entry` 未声明或显式「无入口」⇒ 文件级、同一模块 MUST NOT 重复出章节）/ 4b（`#### 待测功能` 仍从接口面派生，**逐字保留**）/ 4e（把每个测试单元填入 `被测文件或模块` 列）/ 5（不可测试项不静默降级）/ 7（自检）换面；新增落点派生与命名三例 + `main.rs` 例外 + 「无测试变更」证据三件套 + 「建议上游补入口」；工具行 `archi_search` / `archi_module` 逐字不变，零 `entry` / `resolvedEntry` 字样 |
| `.../prompts/test-design-evaluator.md` | T2 改为「左侧按粒度判」；T8-U1 **取消「两者同判」**（模块级 = 模块 FQN / 文件级 = 文件路径）；新 T12（有效契约模块恰一章节，不得按源文件拆章）与 T13（落点由入口派生；入口未声明 ⇒ MUST NOT 出模块级章节）；过程 4 的清单项数口径 `T1–T11` → `T1–T13`；T1–T11 逐字保留；零 archi 工具名（矩阵外） |
| `packages/desktop/package.json` | `version` `0.7.40` → `0.7.41`（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |

### 测试文件

| 文件 | 改动 |
|---|---|
| `.../workflow/src/write/phase_table_test.rs` | 静态断言换面 + 新增（逐条见 `Module Contract` 的断言表）：`测试设计规划者契约面优先与派生来源` 的 needle `有契约面 ⇒ 左侧写模块根路径` → `有契约面 ⇒ 左侧写模块 FQN`，`无契约面（该模块没有接口定义）⇒ 降级写源文件路径` 扩为「或入口未声明 ⇒ 降级写源文件路径」两段 needle；`测试设计规划者自检与归因禁令与旧单一形态零残留` 的 retired 清单增 `左侧写模块根路径` / `同一模块根可出现多次`；`测试设计评估者模块根放宽与双向一致` 的 `左侧为文件路径或模块根路径` / `有契约面的模块写模块根，两者同判` 换为「左侧按粒度判」+「模块级 = 模块 FQN」/「文件级 = 文件路径」，`T1–T11` → `T1–T13`；`测试设计评估者清单第十项在场且前九项保留` 增 T12 / T13 两行断言；`测试设计评估者旧强约束零残留且工具位不变` 的正向 needle 换面；新增 dev-design / code-analyze 四份 md 的模块层级断言（`模块 FQN` / `入口` / `覆盖` / `修改意图` / `无归属` / 无「测试单元」列 / 四条归属判据）；`matches("### <左侧> -> <测试文件>").count() == 1` **保留**（只改注释口径） |
| `.../core/orchestration/src/finish_test.rs` | **同一换面在 orchestration 侧的第二处守卫**：`parameters的evaluator臂enum逐值对拍八份语料` 的 `test-design` 期望 ID 序 `T1`…`T11` → `T1`…`T13`（**随动**）。口径：**断言语义不变**——仍断言「逐值且有序」，用例名、`expected_ids` 的八相位结构、其余七个相位的期望序、`prompts.len() == 8` 与同用例内 `id.enum` 逐值对拍段**逐字不变**；不加新断言、不扩语料、不碰 `finish.rs` 的派生规则（`id.enum` 仍由 `checklist_entries(prompt)` 派生，清单加两行即自动随动） |

### 架构契约资产（本 change **零产出**，逐项说明 —— T11 的核对对象）

| 资产 | 状态 | 说明 |
|---|---|---|
| 模型声明 `.dev-team/architecture/graph/model/*.toml` | **零改动** | 本 change 零拓扑（零元素 / 零关系 / 零 `kind`）、零登记定稿（`path` / `entry` / `apis` 一个不动）。本相位 `archi_drift` 实测：54 元素 / 127 关系 / `structuralErrors` 空。`Backend.Core.Workflow`（本 change 唯一涉及元素）的入口与覆盖按「不含 ②」不补 |
| 接口定义 `.../models/**/*.schema.json` | **零改动** | 角色 prompt 是静态文本，不进任何模块的 op / 类型面。`Backend.Core.Workflow.schema.json` 不在盘（既有 `schemaMissing` 33 条之一），本 change MUST NOT 创建 |
| 模块文档 `.../models/**/*.md` | **零改动** | 本 change 改的是角色 prompt 的条款文本与判据，不改任何模块的结构性理由。`Backend.Core.Workflow.md` 不在盘（既有 `docMissing` 35 条之一）——文档缺失属登记面，本相位写权边界明写「MUST NOT 在此处补写」；新建它还会把 `repo-archi-model` 的冻结读数（`docMissing` 35）改成 34，属独立治理轮的账 |
| 生成物 `.i.rs` / `.i.ts` | **零改动** | 接口定义零变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate` |

### 边界 · 工作树基线（`graph/` 一级只住 `model/`）

`.dev-team/architecture/graph/INDEX.toml` 是**生成物**（架构索引），在提交 `af4975034706` 已被删除并移出跟踪。本 change 首轮时工作树里还残留一份**未跟踪**的同名文件——它是该删除版的字节复本，**不是本 change 的产物**，也不是任何相位的输入或输出。清理口径：

| 项 | 口径 |
|---|---|
| 现状 | **已从工作树删除**（未跟踪文件，删除后 `git status` 零痕、不进销账面） |
| 为什么必须清理 | `foundation` 的 `仓内graph目录一级只住model`（`packages/desktop/src-tauri/crates/core/foundation/src/layout/mod_test.rs`）实测 `.dev-team/architecture/graph/` 一级子项恰为 `{model}`——残留即该用例必红（`reports/test/packages_desktop_src-tauri_rust/report.json` 的 `error_cases` 实测：`left = ["INDEX.toml","model"]` / `right = ["model"]`） |
| 为什么会重新出现 | 只有 `archi_generate` 会重建它；本 change 零接口变化 ⇒ MUST NOT 调 `archi_generate`，故它 MUST NOT 重新出现（`git status` 一旦出现即判误改或误跑生成步） |
| 下游对拍口径 | 收口按「`graph/` 一级只住 `model/`」对拍，**MUST NOT 把该文件写成「基线保留」**（dev-design 的 C6 与 tasks 收口据此修正）；它既不进 `变更范围` 两张表，也不进 AC-9 的 diff 面 |

### 不要修改

| 对象 | 理由 |
|---|---|
| `openspec/specs/**` | 基线 zero-touch（delta-only） |
| `.../prompts/test-gen-generator.md` / `test-gen-evaluator.md` | 不同批（§七）；其 G1 / G2 / G3 与列数断言逐字保留，出现 diff 即误改 |
| `.../prompts/proposal-planner.md` / `proposal-evaluator.md` / `implementation-*` / `code-review-evaluator.md` / `acceptance-evaluator.md` | 本 change 不触碰其条款；工具行与零路由纪律逐字不变（`proposal-planner` 的契约资产清单责任已在案，本 change 复用它而不改它） |
| `.../workflow/src/prompts/` 的其它 6 份 md | 同上（14 − 6 被改 − 2 test-gen = 6） |
| `.../workflow/src/write/phase_table.rs` | 装配面零改动：14 条 `include_str!` 字面路径与角色表逐字不变 |
| `.../core/orchestration/src/finish.rs` | `id.enum` 的派生规则零改动：该 enum 由 `checklist_entries(prompt)` 派生，清单加两行即自动随动——MUST NOT 为 T12 / T13 硬编码进 `finish.rs`（出现 diff 即说明另起了第二份清单副本） |
| `.../core/orchestration/src/prompt_test.rs` | 决策 prompt「架构契约资产缺失的归因」段的 `T11` needle 与清单项数无关（T11 逐字保留、语义不变）；出现 diff 即误改 |
| `.../core/archi/**` 与 `.../infra/agent/**` | 工具面、判据词表、装载期停摆、归属判定零改动（本变更只消费它们的读数） |
| `src/types/generated/**` / `src-tauri/src/bindings/**` | 零 DTO 变化 ⇒ 不需要 `bindings:export` |
| `.dev-team/architecture/**` | 模型 / 接口定义 / 模块文档 / 生成物全零改动（见上表）；工作树侧的 `graph/INDEX.toml` 清理口径见「边界」（未跟踪文件，git 面无 diff，MUST NOT 重现） |
| `packages/desktop/src-tauri/Cargo.toml` | 版本纪律：crate 版本行 MUST NOT 跟随 |

### 已知存量 spec 漂移（本变更不修，点名以免被当成新引入）

| 位置 | 现状 | 处置 |
|---|---|---|
| `desktop-phase-prompts` 「桌面端特性适配」的 `test-design-planner` 条款 | 「同一模块根可出现多次」与本变更的模块级唯一章节互斥 | **本 delta 修**（MODIFIED 块内换面）——它不是存量漂移，是本变更的更换对象 |
| `desktop-phase-prompts` 关于 `test-design` 的「模块根」一词 | 三处（条款 ③、scenario 标题、scenario 正文） | 条款与正文换为「模块 FQN」；**scenario 标题逐字保留**（标题里的「按模块根分章」仍成立——分组键是模块，正文写明左侧是 FQN） |
| `desktop-test-execution` / `desktop-agent-execution` 中的 test-design 提及 | 均为相位编排 / 门禁语义，不描述章节结构 | 零改动 |

---

## 验收标准

1. **AC-1 · `design.md` 模块层级（dev-design 侧）**：`dev-design-planner.md` 含模块分组四要素（`模块 FQN` / `入口` / `覆盖` / `修改意图`）、`无归属` 段及其允许 / 禁止两类原因、「子表 MUST NOT 新增『测试单元』列」、「模型已声明入口的模块必须写出该字段，未声明 MUST NOT 编造」四组条款；`dev-design-evaluator.md` 的 D10 含四条归属判据且 D1–D9 逐字保留。
2. **AC-2 · code-analyze 同形**：`code-analyze-planner.md` 的模块分组与 `dev-design-planner.md` **字段名与顺序逐字一致**（差异只在文件子表语义）；`code-analyze-evaluator.md` 的 CA2 含同一组四条归属判据，CA1 / CA3–CA9 逐字保留。
3. **AC-3 · 粒度映射（test-design 侧）**：`test-design-planner.md` 含两个正交判据句（「契约面决定测什么」「入口决定测试文件放哪」）、七行映射的语义（至少覆盖：有效契约 + 入口已声明 ⇒ 模块级 / 有效契约 + 入口未声明 ⇒ 文件级 / 有公共 API 表 + 入口已声明 ⇒ 模块级 / 其余 ⇒ 文件级 / 纯重构·内部实现 ⇒ 无测试变更），并含「入口未声明（含显式『无入口』）⇒ 文件级」、「MUST NOT 出模块级章节」与「建议上游补入口」三句。
4. **AC-4 · 落点派生**：planner 含落点名 `测试文件与入口同级` 与三例 `lib.rs → lib_test.rs` / `index.ts → index.test.ts` / `app.tsx → app.test.tsx`，并含 `main.rs` 例外（内联 `#[cfg(test)]` 或 `## 不可测试项`）；evaluator 的 T13 含同一落点句；planner 的取数句含「从入口读数取」且 `entry` / `resolvedEntry` 两词在**两份 test-design md 中零命中**（不复述工具响应字段）。
5. **AC-5 · evaluator 清单换面**：`test-design-evaluator.md` 含 `T1–T13` 口径、`| T12 |` 与 `| T13 |` 两行、T8-U1 的「左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）」；`左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径` 三串**零命中**；T1–T11 逐行保留；整篇零 archi 工具名（仍矩阵外）。
6. **AC-6 · 静态断言换面**：`phase_table_test.rs` 的断言按 `Module Contract` 断言表逐行换面——旧 needle 全零命中、新 needle 全在场、`matches("### <左侧> -> <测试文件>").count() == 1` 保留；**同一换面的第二处守卫**：`.../core/orchestration/src/finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料` 期望 ID 序随动为 `T1`…`T13`（用例名 / 断言形态 / 其余七个相位的期望序 / `prompts.len() == 8` / 同用例的 `id.enum` 对拍段逐字不变，`finish.rs` 零 diff）；**零改动面**：`ARCHI_PROMPT_MATRIX`（5 维）、`compose_test.rs` 的工具集合断言、`test-gen-*` 的全部断言、`prompt_test.rs` 的 `T11` needle（`git diff` 零命中）。
7. **AC-7 · spec delta 形态**：`specs/` 恰 **1 个**能力目录（`desktop-phase-prompts`）；MODIFIED 块为基线整段拷贝后改（diff 只含本提案声明的差异，未丢任何未冲突 scenario；requirement 标题逐字一致）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；其余零 delta 能力（7 项，按能力计）在 `openspec/specs/**` 零 diff。
8. **AC-8 · 一次真实 change 演练（test-gen 窗口期记账）**：取一个既有 change，把其 `design.md` 的变更清单按本 delta 的模块层级重排、`test-design.md` 按新映射重判粒度与落点，逐条与 test-gen 的现状解析面（5 列用例表 / 与源文件同目录 / G1–G3）比对；结论（命中哪些冲突、产物能否被解析）**落盘到本 change 报告目录**，MUST NOT 以口头声明或「由下游承接」代替。演练属验收手段，不改任何 prompt。
9. **AC-9 · 零越界面**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录；**`.dev-team/architecture/graph/**` 零出现**（`INDEX.toml` 的清理口径见「变更范围 - 边界」——它 MUST NOT 以「基线保留」的身份回到销账面）；`package.json` patch +1（`0.7.40` → `0.7.41`）、`src-tauri/Cargo.toml` 逐字不变；架构模型零改动（54 / 127）、`archi_drift` 读数的 `structuralErrors` 仍空、`docMissing` 仍 35、`schemaMissing` 仍 33；工具面 / DTO / `src/types/generated/**` 零 diff；`openspec/specs/**` 基线零改动。

---

## 风险

| 风险 | 处置 |
|---|---|
| **Prompt-only 可被绕过** | 判据（D10 / CA2 / T2 / T8-U1 / T12 / T13）才是硬闸，prompt 只给方法与理由；AC-1…AC-6 三面（条款 / 判据 / 断言）各给机械锚 |
| **无归属滥用**（把模块内的实现文件塞进无归属以逃避模块级测试） | 条款明确禁止（模块覆盖内的实现文件应留在模块分组）+ D10 / CA2 判据②（分组与归属读数一致）+ 每条必须写原因 |
| **「无测试变更」滥用** | 需三件套证据（意图 / 公开面未变的证据 / 保留的既有测试）；判据是公开面是否变化，不是意图字段或 commit 措辞；公开面变了仍 MUST 更新测试 |
| **空白 schema / `unreadable` 被静默降级** | 走 `## 不可测试项`；AC 要求接口协议时 T11 仍 fail（T11 逐字不变） |
| **Rust 二进制入口** | `main.rs` 无库目标 ⇒ 内联 `#[cfg(test)]` 或记 `## 不可测试项`；MUST NOT 为凑落点在 `main.rs` 旁新建库目标 |
| **test-only 前提** | 没有实现就没有可执行测试；不为产物完整而生成不可编译测试（「不可测试项」是合法读数） |
| **85% 模块无入口（41/48）** | 不越界补（不含 ②）；把「未声明」当一等状态写进映射表；planner 记「建议上游补入口」；启动前人工核对目标 change 的模块分布（§五） |
| **test-gen 不同批 ⇒ 模块级产物可能被判 fail 或落错目录** | 已知窗口期（§七）；AC-8 演练记账；不修改 test-gen 的任何条款或断言 |
| **barrel 型入口产出低价值测试** | 已裁决接受：测试以接口协议为准、落点仍在 `index.test.ts`（T13 机械可判）；无接口协议的 barrel 按映射降级为文件级 |
| **断言面与 prompt 文本逐字对拍**（needle 换面只改一边即红） | 断言换面与 prompt 换面**同批**完成；AC-6 同时断言旧 needle 零命中与新 needle 在场；`ARCHI_PROMPT_MATRIX` / `compose_test` / `test-gen-*` 三处零改动作为反向锚 |
| **清单 ID 序有第二处守卫，漏登即红**（首轮已发生） | 同一换面落在**两处**：`.../workflow/src/write/phase_table_test.rs`（`evaluator语料逐份项数与id序列守卫`，13 项）与 `.../core/orchestration/src/finish_test.rs`（`parameters的evaluator臂enum逐值对拍八份语料`，期望 ID 序）。两处 MUST **同批**随动为 `T1`…`T13`，只改一处即红（首轮只登了前者，后者实测 `left = T1…T13` / `right = T1…T11`）；已补进「测试文件」表，回归用例由 test-design 补、施工由 test-gen 承接；断言语义不变这一口径 MUST NOT 被读成「可以顺带加断言」 |
| **`design.md` 分组与模型读数不一致**（人工分组写错） | D10 / CA2 判据②以 `archi_module` 的读数对拍分组——分组不是裁量空间；`design.md` 不写 `path` / `entry` 之外的新事实 |
| **本 change 涉及元素自身缺资产**（`Backend.Core.Workflow` 的接口定义与模块文档都不在盘） | 登记为既有债（`schemaMissing` 33 / `docMissing` 35）并在「变更范围 - 架构契约资产」逐项写明零产出；MUST NOT 在本相位补写（不新建 `Workflow.md` / `Workflow.schema.json`），否则会把 `repo-archi-model` 的冻结读数与另一轮治理混在一起 |
| **`entry` / `resolvedEntry` 字样漏入 test-design prompt** | 两份 md 用「入口」表述；AC-4 断言两词零命中（当前基线即零，属防回退护栏） |
