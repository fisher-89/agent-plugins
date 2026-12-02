# 提案: archi-assets-phase-responsibility

> **变更**: archi-assets-phase-responsibility（explore 标题「变更流程里架构模型资产的相位职责与检查体系」）
> **日期**: 2026-12-01
> **状态**: draft（2026-12-02 第二轮回退重发：只修文档算术与读数计数，范围与判据面零变化）
> **本轮修订（AC-8 算术 + 读数计数）**: 步数合计改为 **32**（requirement，31 → 32：基线 31 只由 dev-design +1 步；`code-analyze` 在 test-only 表，25 → 26），原文「31 → 33 / 合计 33」是按「两相位都记在 requirement 表」误算的陈旧值，与 `phase_table.rs` 实测 32 及 spec 自列逐相位值求和（4+2+4+2+4+3+2+1+1+9=32）矛盾；同批把全量读数的工作树计数改为实测 **432 可扫 / 361 排除 / 2 真无主**（433/360 为漏记新增 `drift/fact.rs` 与 `drift/fact_test.rs`）。判据面、检查点、写权、变更范围清单**逐字不变**。
> **上一轮回退范围**: 重发「变更范围」权威清单——补 design † 表的 9 个机械随动源文件、`sdk/mount.rs` 与 `mount_test.rs`（工具描述面）、21 个测试文件；修正「不要修改 `edit/**`」与在案改动（`edit/warnings.rs`）的冲突；把知识骨架「工具面」按可用面分层为「两格例外」。AC-16 的 `git status ⊆` 判据以本清单为唯一来源。
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是基线事实盘点、§7–§14 是设计与推演、§15 是定稿快照、§16–§17 是遗留与已放弃方案）
> **性质**: **判据面与检查点的重新绑定一次交付**——判据档位不再由人写的 `gate` 决定、不再绑相位名，而由「判据语义类别 × 元素是否有代码」派生；检查点从两处扩到四处且口径统一为全仓一次幂等检查。改动面 = `archi` 判定域 + 相位表两个步序 + 三个 planner md + 知识骨架 + 报告 `version 4`。
> **不含（本提案的范围收口）**: 模型字段面收缩（`gate` / `api` 退役）与 `relation.apis` 必填——后置到 `archi-model-field-shrink`，理由见「与 explore 的六处偏离 · 偏离一」。

---

## 问题

### 一 · 真正会拦住东西的只有两类

模型有 7 项资产、26 条判据、7 个开关，但机械面实际只拦「模型 TOML 写坏」与「`apiMissing` / `apiSignatureMismatch`」两类。其余要么档位是 `off`（`apiUndeclared` 是唯一完备性判据，`severity() = off`）、要么恒 `observations`（永不参与 `status`）、要么根本不是门禁判据（生成物三类差异）。实测读数把这件事说透：`archi` 报告 `status = clean` / `passed = true`，而同时挂着 **51 条 `unfulfilledDeclaration`** 与 **35 条 `docMissing`**——两类债一条都没进结论。

### 二 · 唯一有全仓覆盖面的契约判定发生在写权关闭之后

`apiMissing` / `apiSignatureMismatch`（`error` 档、进 `passed`）只在 implement 的 ArchiCheck 上跑，而 implement 的契约资产写权由会话级相位锁关闭（`desktop-write-protection`「会话级写入禁区（相位锁）」）⇒ 判据发现即「事后判罪」，唯一出路是 backtrack。**检查点不在写权窗口内，就不是检查而是判罪**（explore P1）。

### 三 · 相位间隙查的东西与相位无关

`initialize` 查全量、`implement` 查增量、`dev-design` / `code-analyze` 只跑 `ApiGenerate`（只判「能渲染 + 能写盘」，不判内容）、`test-design` 零机械步、`test-only` 全流程除基线外零 ArchiCheck。相位机只检查「相位有没有 pass」，不检查「上游声明的东西有没有落地」——`test-design-evaluator` 的 T11 甚至要核对「proposal 列出的契约资产」，而 `proposal-planner` 从未被要求产出该清单（空转恒 pass）。

### 四 · 定级与强度各绑在一个错的东西上

- **时点**绑在**相位名**（只有 implement 才有 ArchiCheck），而真正的判据是「写权是否还开着」⇒ 硬闸永远滞后一步。
- **强度**绑在**人写的 `gate`**（缺省 `off` 不设防），而真正的判据是**资产成熟度**⇒ 冷启动产出默认裸奔，`gate` 在本仓**全部 54 个元素皆为 `off`**，漂移②（未声明依赖）的定级看引入方 `gate`，`off` 则**根本不出现**。

### 五 · 三个相位同名「契约作者」，无 handoff 边界

`proposal-planner` / `dev-design-planner` / `code-analyze-planner` 都写着「本相位是契约作者」（接口起草 + 接口面纪律 + 生成物刷新），没有任何一句说「文档由本相位写」，也没有一句说「拓扑到本相位为止」。写权最宽的 `proposal` 反而无 `ApiGenerate` 步、无 `archi_drift` 工具 ⇒ 越权与漏做都无信号。

### 六 · 一句话结论

**问题不是「判据不够多」，而是「判据的档位与检查点挂在了不成立的东西上」**：档位挂在人的判断（`gate`）而非资产事实，检查点挂在相位名而非写权窗口，判定结果里的读数（观察项）与实际结论（`errors`）分居两桶，使最该被兑现的「声明」成了唯一无人负责的东西。

---

## 提案

### 一 · 四条原则取代七个开关（判据归位）

用户已定四条原则（explore §10），本提案据此把 26 条判据/读数逐条归位：

| 原则 | 判据 | 档位 |
|---|---|---|
| **P1 结构 / 自相矛盾** | 结构诊断 9 类 · `apiShadowing` · `apiRefMissing` · `apiNestedCrossCrate` · `apiConstructorDeclared` · `apiUnexpected` | **恒 Err** |
| **P2 有实现无声明** | ② `undeclaredDependency` · ②ᵃ `undeclaredApi` · `apiUndeclared` · `ambiguousOwner` · 目标未建模 · `scan.unresolved` | **恒 Warn（永不进 Err）** |
| **P3 声明有、实现无** | `apiMissing` · `apiSignatureMismatch` · ① `unfulfilledDeclaration` · ①ᵃ `unusedDeclaration` | **元素有代码 → Err；无代码 → Warn「未激活」** |
| **P4 声明有、资产无** | `docMissing` · **`schemaMissing`（新建）** · ④ `pathNotFound` | **恒 Warn「未激活」** |
| 判不了 | `apiEntryMissing`；①/①ᵃ 的两条降级——引用方命中 `scan.unresolved`（「不可判」）与**引入方零跨元素 import 事实**（「依赖事实取不到」） | 恒 Warn |
| 声明不完整 | `noPath` | 恒 Warn |

- **两个关键提升**：① / ①ᵃ 由「恒 `observations`」升为 P3 家族 ⇒「声明了必须兑现」；`schemaMissing` 从规则真空新建（基线 spec 明写它「归后续 change」，本变更兑现）。
- **`severity` 从常量表变为函数**：档位 = `f(判据语义类别, 元素事实)`，两人配项为零。原先的七个开关里，`gate` 三档 / `severity()` 表 / `enabled` 总开关 / 纳管子集口径 / 相位表 `ArchiCheckMode` / 首错求值顺序逐个见下：前四个消灭或改面，`ArchiCheckMode` 退役，首错顺序**保留但拆段**（资产段两项并列、实现段单支——见「与 explore 的六处偏离 · 偏离五」）。
- **`apiUndeclared` 由 `off` 转 Warn**：它是 P2（不进 Err），档位由类别派生 ⇒ 不再需要 `severity()` 单点保持 `off`。本仓读数实测 **12 条**（13 份 schema 在盘、12 个元素各一条——声明集完整者零条；每元素至多一条，`occurrences` 承载多处），可接受。

### 二 · 绑定轴：元素级事实（不绑相位）

```
元素有代码（path 下存在源文件）⇒ P3 能判 ⇒ 违则 Err
元素无代码（新模块 / 预留）   ⇒ P3 判不了 ⇒ Warn「未激活」
引入方零跨元素 import 事实    ⇒ P3 判不了 ⇒ Warn「依赖事实取不到」
```

- **「有代码」的判据** = `path` 下存在至少一个源文件（与扫描面同源：`walk_source_files` + 既有归属逻辑）。两条 MUST NOT：**不能用 `entry` 可解析**（契约先行的新模块预声明 `entry` 时生成面会 `Resolved` 而文件不在盘）；**不包含「能编过」**（编译错归 `StaticCheck`，两个检查各管一段）。
- **第二条降级轴是「这条判据的证据面存在吗」**：① 的判据是「模型声明了、代码里没有」，它对**由 import 证据派生**的边（前端 77 条）成立；对**由 Cargo 清单派生**的边（后端 50 条）不成立——那批边在扫描面上零跨元素 import 事实，缺证据 ≠ 缺实现。故判据 SHALL 要求「引入方元素至少有 1 条跨元素 import 事实」，否则降 Warn「依赖事实取不到」。这条不按语言 / 目录 / 元素名做启发式，只看扫描事实。
- **由此检查点不再分「前段子集 / 后段全集」**：一份判据表通吃，不可判的自动降 Warn ⇒ 架构检查从「相位门禁」退化为「位置无关的幂等快照」，「挂在哪些相位」只剩频率问题。
- **已接受的代价**（explore §16 遗留 1）：半个模块假阳——元素已有一个源文件而代码未写完时被判「有代码」⇒ Err。缓解：检查仅在 executor 完成后跑。

### 三 · 前置机制：扫描面与归属面覆盖全部元素（explore 未点名，本提案补足）

**这是本变更唯一的「不做则整套判据不成立」的机制**。现状：`gate = off` 的元素覆盖的源文件被排除出扫描面、落 `scan.unmatchedFiles[]`（`desktop-archi-drift`「文件归属与两套解析器一套归属逻辑」）。本仓 **54 个元素全 `off`** ⇒ 实测 `scan.matched = 0` / `unmatchedFiles = 431` / `scan.unresolved = 0`。

**另一条实测事实（决定了 ① 能升到什么程度）**：报告里 51 条 `unfulfilledDeclaration` 恰好等于**全部后端关系数**（10 + 25 + 14 + 1 = 50，另 1 条为前端生成物引用），而后端关系取自 **Cargo 依赖声明**（`repo-archi-model`「后端关系只取 Cargo 依赖声明」）、前端关系取自 **import 证据**。也就是说：后端这 50 条边在扫描面上**一条跨元素 import 事实都没有**——「代码里没有这条 import」与「这类依赖根本取不到」在这批元素上不可分辨。

由此本变更 MUST 同批做两件事，否则 ① 升格会把 51 条**结构性假 Err** 送到 initialize 的 `Terminal` 绿门与 implement 的反馈边上：

1. **`gate = off` 不再排除归属面**（`matched[]` 由 0 变全量、`unmatchedFiles[]` 只剩真无主文件、② 对所有元素可见）——这是 P2「有实现无声明」能不能被看见的前提。
2. **①/①ᵃ 的「判不了」三条降级**：元素无代码 ⇒ Warn「未激活」；引用方文件命中 `scan.unresolved[]` ⇒ Warn「不可判」；**引入方元素在本次扫描中零跨元素 import 事实 ⇒ Warn「不可判（该元素的依赖事实取不到）」**——第三条是本提案补的（explore 未点名），判据取自扫描事实（零跨元素事实），不含任何按语言 / 目录 / 元素名的启发式。

### 四 · 检查点：一个幂等检查，四处挂载

```
initialize    [Clean → StaticCheck → ArchiCheck(Terminal) → TestExecution]
proposal      —
dev-design    [Executor → ApiGenerate → ArchiCheck(FeedbackLoop) → Evaluator]      ★新增
code-analyze  [Executor → ApiGenerate → ArchiCheck(FeedbackLoop) → Evaluator]      ★新增（test-only）
test-design   —
implement     [Executor → StaticCheck → ArchiCheck(FeedbackLoop) → Evaluator]     （逐字不变）
test-gen / test-execution / code-review / acceptance  —
archive       [Preflight → … → Seal → Finalize]
```

- **`StepNode` 零新增**：三处新挂载复用 `StepNode::ArchiCheck`（它已是「确定性门禁步 + `on_fail` 分派 + 报告落盘」，语义完全一致）。理由三条：`StepNode` 经 bincode **按索引编码**，新增变体只能尾部追加；「合规检查」与「架构-代码检查」的区分已由报告内容自述；`on_fail = FeedbackLoop { ARCHI_FEEDBACK_LIMIT }` 与 implement 同源同预算。
- **`ArchiCheckMode` 退役、`change_edit_set` 撤线**：定域改为**全仓**（元素面 + 文件面），增量模式随之消失——`ArchiCheckMode::Incremental` / 报告 `mode` / `base` / `changedFiles` 的取数接线一并退役，「变更集取数失败即步失败」这一失败面消失。性能锚：全量扫描 release p95 ≤ 3 s。
- **`passed` 判据不变形**：仍是三合取（`errors` 空 ∧ `structuralErrors` 空 ∧ `error` 档 `apiFindings` 空），只是 P3 家族现在也产 `error` 档条目。
- **archive 与 acceptance 不挂**：模型一致性在四个写权 / 实现相位已收敛；archive 只做 Preflight。

### 五 · 写权：拓扑归 proposal，登记与接触面归 dev-design / code-analyze（软挡）

```
graph/model/*.toml 一个文件，两种身份
├─ 拓扑（真值来自人的决策）         ← proposal 定稿
│    元素存在 / kind / 父子层级 / relation 存在 + 方向 + desc / summary / metadata
└─ 登记簿（真值来自代码与磁盘事实） ← 谁掌握事实谁写
     path / entry / relation.apis
判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑。
```

| | proposal | dev-design / code-analyze | 其余 |
|---|---|---|---|
| 拓扑 | **W（定稿）** | R（MUST NOT 改） | R |
| 登记（`path` / `entry` / `apis`） | W（预测） | **W（定稿）** | R |
| 模块文档 | W（初稿） | **W（定稿）** | R |
| 接口定义 + 生成物 | ✗ | **W** | R |

- **为什么 dev-design 必须能写登记**（三处耦合）：`entry` 决定生成物落点（目录型根四候选全需在盘，否则 `render_all` 静默零产出）；FQN 是 schema 路径根（漏建模模块无处放 schema）；`relation.apis` 的取值域是代码导出名。
- **软挡（用户选定）**：写工具不拒字段、evaluator 不加判据、检查步不比对 diff——唯一载体是 prompt。先例：通路 B（架构页会话）哲学即「事后 `git diff` 评审 + 手动刷新可见性」。**已知代价**：越权零信号，发现点只剩归档「🏛 架构变更」区块与人工 `git diff`。
- **回滚语义由缺陷类型决定**：缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal；`entry` / `path` / `apis` / schema / doc 错 ⇒ 回 dev-design / code-analyze。`backtrack_options` 白名单机制不改，只改决策 prompt 的分工表述。

### 六 · 报告面：观察项退役（`version 4`）

- **`observations` 字段移除**：① / ①ᵃ 迁入 P3 后该桶空置。`ArchiObservationKind` 两值并入 `ArchiDriftKind`（5 → 7 值），`unfulfilledDeclaration` / `unusedDeclaration` 成为真正的漂移条目。
- **`status` 推导收成一条**：`errors` 非空（含 P1 与 P3 的 Err）⇒ `errors`；否则 `warnings` 非空（含 P2 / P4 / 判不了 / `noPath`）⇒ `warnings`；否则 `clean`。**纳管子集（「`api = declared` ∧ schema 在盘」）退役**——判据不再分区，`docMissing` 不再需要「永不纳管」这一豁免。
- **保留为事实投影（零定级语义）**：`model.byGate` 与漂移条目的 `gate` 字段留下（模型字段仍在），其呈现不代表定级；退役随 `archi-model-field-shrink`。
- **`version` 3 → 4**：字段面有净删除（`observations`），这是本仓库第一次为「字段面有变化」递增版本号。

### 七 · 承载面收口：知识骨架的工具面按可用面分层（两格例外）

- **问题**：知识骨架是**跨相位**注入的（三处写权相位 + archi 来源臂），但「工具面」段按「读五件」平铺——`archi_api` / `archi_generate` 在 proposal 并未下发（矩阵已撤），骨架却教了它们 ⇒ 读者被指向本相位没有的工具面；`archi_scaffold` 描述里的「接口草稿用 `archi_api` 的 `bootstrap` 取」同病。
- **改法（本变更自己的承载面）**：工具行 SHALL 按**可用面**分层——全相位读四件（`archi_search` / `archi_module` / `archi_drift` / `archi_scaffold`）+ 写两件（`archi_element` / `archi_relation`）；**`archi_api` / `archi_generate` 是「两格例外」**（只在登记与接触面的写权会话——dev-design / code-analyze 的 executor——与 archi 来源臂下发）。自检纪律句同批限定（契约面 `check` 与生成物重生成只在两格例外的会话可调）。
- **MUST NOT 用相位名教学**：骨架仍守「判据档位与检查点知识不进骨架」的禁令（相位名与检查点排布会漂）；分层措辞用「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句。
- **工具描述面（`sdk/mount.rs`）同批收口**：`archi_api` 描述的冷启动句（`artifacts.enabled = false`）与 `archi_drift` 描述的「`gate` 全 `off` 时 `unmatchedFiles` 常态」句都是被判据面取代的旧口径；`archi_scaffold` 的 `bootstrap` 指路需限定到已下发 `archi_api` 的会话。三处描述与其测试断言（`mount_test.rs`）在本变更范围内（此前无归属，`git status` 会命中）。
- **两半的载体分工**：骨架（`archi-knowledge.md` / `archi_knowledge.rs`）归 `desktop-archi-agent` 的「系统知识注入」；三处工具描述归同能力的「archi_api / archi_drift 工具契约」两条 MODIFIED requirement。

### 八 · 与 explore 的六处偏离

| # | explore | 本提案 | 理由 |
|---|---|---|---|
| 一 | §13 字段面 8 → 6（`gate` / `api` 退役）、`relation.apis` 必填 | **后置到 `archi-model-field-shrink`**：本变更保留两字段与 `apis` 可选；`gate` 由本变更起**零定级消费者** | 字段退役的涟漪面 explore 未分析且远大于判据面：`ArchiElement` DTO 两字段、`archi_set_gate`（九命令 → 八）、前端改档编辑器（`model-info` 的 select + submit）、`ArchiGateCount` / `ArchiObservationKind` 两处绑定、**54 个元素的字段清理 + 127 条关系的 `apis` 回填**（且 `archi_relation` 的 `apis = []` 当前语义是「清键」，必填需同批改工具语义）。本变更的验证面应是「判据读数逐 kind 对拍」，塞进数据迁移会让它变成「全仓编辑是否正确」。代价：判据面 26 → **27**（explore 说 25），`apiUnexpected` 留在 P1、`schemaMissing` 只对 `api = declared` 生效 |
| 二 | §15 扫描面口径未单列 | **新增前置机制一节**（本提案三）：`gate = off` 不再排除扫描面 | 实测 `matched = 0` ⇒ 不放开则 ① 首跑 51 条全假 Err，initialize / implement 直接红。explore §13 只把这条写成「`gate` 退役的副产物」，但它是**判据成立性的前提**，必须先于 P3 升格 |
| 三 | §12 写权矩阵给 proposal「doc 初稿」 | 保留，并新增一条硬要求：**proposal 的「变更范围 - 实现文件」MUST 列出本 change 的架构契约资产清单** | `test-design-evaluator` 的 T11 核对「proposal 列出的契约资产」而 proposal 从未被要求产出该清单（空窗恒 pass）。不补这条，T11 永远是空转 |
| 四 | §15 定稿快照只给 proposal 无机械步 | **`(proposal, executor)` 工具面调整**：撤 `archi_api` / `archi_generate`、**增 `archi_drift`** | 撤两个：schema 与生成物已不在本相位写，`bootstrap` / `link` / `freshness` 的用途归零（`assets.interface` 的键名摘要经 `archi_module` 仍可见）；增一个：proposal 声明边即在产 ①（P3 ⇒ Err），检查点必须在写权窗口内（explore P1），否则该债只能到 dev-design 才发现 |
| 五 | §10 首错顺序保留（`docMissing → apiEntryMissing → apiMissing → apiSignatureMismatch`，四项串一条链） | **拆成两段**：资产段（`schemaMissing` / `docMissing`）**并列、各报一条、不短路**；实现段（`apiEntryMissing` → `apiMissing` / 一致性）单支首错 | 实测数据否决了单链：本仓「有 schema 的元素必已有 md」，若把 `schemaMissing` 放进单链并排在前面，**33 条**接口债会遮蔽同 33 个元素的文档债（`docMissing` 只剩 2 条 `api = none` 元素的可见）——一份报告的使命是让债可见，不是让债互斥。两段的分界是「两个对象的两份缺口」（并列）vs「同一个对象的缺口进阶」（首错） |
| 六 | §15「存量债不设机制，首日即红」 | 保留，但把「首日即红」精确化成两条读数结论 | 本仓首跑实测 `status = warnings`（P2 / P4 的读数面：`docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12 = `apiFindings` 80），`passed = true` **前提是 ① 的 `error` 档清零**（不是 ① 条目清零：50 条 Cargo 派生边按第三降级落 `warn`、残余 1 条按 `config.ignore` + reason 豁免）；若 `error` 档非零则 `status = errors` 且 initialize 的 Terminal 绿门阻断本变更自身。故「存量 ① 的 `error` 档清零」是本变更的**同批交付项**，不是遗留 |

---

## 能力

### 新增能力

无。四条原则改的都是既有能力的正面对偶：判据语义归 `desktop-archi-api-check` 与 `desktop-archi-drift`，检查点归 `desktop-archi-gate` 与 `desktop-workflow-write-face`，写权归 `desktop-phase-prompts` 与 `desktop-archi-agent`。拆成新能力会把同一份判据清单 / 同一张相位表变成两份持有者。

### 修改的能力（十项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-api-check` | **MODIFIED ×4** | ① 「判据级档位与元素 gate 解耦」→ **档位由「判据类别 × 元素事实」派生**（三档常量表退役、`apiUndeclared` 转 Warn）；② 「契约判据词汇封闭十值与开放分类」→ **十一值**（`+schemaMissing`）；③ 「十判据的定义与求值互斥顺序」→ **资产段并列 + 实现段首错**（`api = none` / `declared` 两支合并：资产段 `schemaMissing` / `docMissing` 各报一条、不短路；实现段 `apiEntryMissing` → `apiMissing` / 一致性首错；pair 锚点三条不变）；④ 「报告并列槽位 apiFindings」→ **纳管子集退役**（全量判据参与 `status` / `passed`，`error` 档即 `passed = false`）+ 模块增量（基线读数重测、`enabled` / `gating_findings` 删除） |
| `desktop-archi-drift` | **MODIFIED ×3** | ① 「三类漂移与定级只看引入方」→ **判据族按四原则定级**（`gate` 退出定级、①/①ᵃ 升 P3、②/②ᵃ 恒 Warn、元素事实派生 + `scan.unresolved` 降级 + 第三降级「引入方零跨元素 import 事实」）；② 「全量与增量两模式与观察根」→ **单一全仓模式**（`mode` 退役、零 vcs 取数）；③ 「报告结构与 status 五值」→ **`version 4`、`observations` 移除、`ArchiDriftKind` 五 → 七值、`status` 推导收成一条** |
| `desktop-archi-gate` | **MODIFIED ×4** | ① 「门禁挂载点」→ **四处挂载**（+dev-design / code-analyze）；② 「ArchiCheck 步结论语义与反馈边」→ detail 去 `mode`、`passed` 三合取含义换面、末行处置提示由一句扩为**两句可选句**（按命中类别取舍，装配仍在 runner；**AC-18**，语料 `infra/archi/src/runner_test.rs`）；③ 「ArchiCheck runner port 与报告落盘」→ **`ArchiCheckMode` 退役**（port 签名 −1 参）；④ 「门禁输入口径与观察根」→ **零 vcs 触碰、全仓口径**（增量取数面整体撤线） |
| `desktop-workflow-write-face` | **MODIFIED ×1** | 「相位定义有序 step 序列与 artifact 清单」：`DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 3 → **4 步**（`+ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`），步数合计 31 → **32** / 25 → **26**（step 增量各在所属表内 +1：dev-design 在 requirement 表、code-analyze 在 test-only 表），`on_fail` 归属守卫与「两个挂载点」scenario 同步为四处；`StepNode` 二十三值**冻结不变** |
| `desktop-change-orchestration` | **MODIFIED ×1** | 「ArchiCheck 步接线与反馈边」：分派表按 `on_fail` 覆盖四处挂载（`Terminal` 一臂、`FeedbackLoop` 一臂），detail 去 `mode`、零 vcs 取数、注入文本取 `outcome.diagnostics` 逐字（两句处置提示由 `infra/archi` 装配，**AC-18**，语料 `runner_test.rs` + `walker_test.rs` 透传锚；「14 份 md 零变化」口径改为「其余 11 份 + 三份 planner 按 AC-11」）+ 模块增量登记 `decision_prompt` 的**两行对照**（缺陷类型 → 回哪个相位），白名单机制零改动（**AC-19**，语料 `prompt_test.rs`） |
| `desktop-phase-prompts` | **MODIFIED ×1** | 「桌面端特性适配（迁移是改写非搬运）」：工具引用纪律表 `proposal-planner` 行改面（撤 `archi_api` / `archi_generate`、增 `archi_drift`）；**模型写面按相位分流**改写成「拓扑 / 登记」分层 + 设计顺序跨相位 + proposal 的契约资产清单责任 + `code-analyze` 的执行前提（实现已就位，不成立则停，不扩写权） |
| `desktop-archi-agent` | **MODIFIED ×4** | ① 「archi 工具面注入与 (phase, role) 矩阵」：`(proposal, executor)` 行改面（见上），`archi_api` 的「三格扩面」论证收为两格，`archi_generate` 的恒新鲜论证保持（dev-design / code-analyze 的 `ApiGenerate` + 新增 ArchiCheck 步）；② 「架构会话的系统知识注入」：骨架改写成**跨相位表述**（拓扑 / 登记分层 + 可读出判据 + 设计顺序跨相位），**工具面按可用面分层（读四件 + 两格例外）**，体量锚按重测值同批更新；③ 「archi_api 只读工具的自检与草稿契约」：描述面第 ④ 句由「`artifacts.enabled = false` 冷启动口径」改为「无启用前置：无 schema ⇒ 每个 `api = declared` 元素各一条 `schemaMissing`，warn 不阻断」，`remedy 不进 DTO 面` scenario 的键集改为四键；④ 「archi_drift 只读工具的漂移读数契约」：`mode` / `observations` 离场（`恒全仓`）、`gate` 全 `off` 常态句改为「归属面全量 + `errors` / `warnings` / `apiFindings` 非空即逐条修」，投影形状与 `archi_scaffold` 的 `bootstrap` 指路同批限定 |
| `desktop-archi-api` | **MODIFIED ×1** | 「契约资产形态与唯一手写真相」：`api::enabled` 判据**退役**（判据面不再有「启用」这个前置，全元素参与）、`schemaMissing` 由「归后续 change」改成本期兑现、`api` 二值语义保留（退役归 follow-up） |
| `desktop-archi-canvas` | **MODIFIED ×1** | 「漂移标记呈现契约（只认标记，不认判定）」：`unfulfilled` 标记的取数源由 `observations[].kind` 改为 `errors[]` ∪ `warnings[]` 的 `kind = unfulfilledDeclaration`（P3 两档同读：元素有代码 ⇒ `errors[]`；未激活 / 不可判 / 依赖事实取不到 ⇒ `warnings[]`——只读 `errors[]` 会漏掉三条降级档的灰虚线），两挂载点同源取数（`useArchiDrift(root)` 去 `mode`、调用点随动），边四值词汇与样式零改动 |
| `desktop-archi-contract-panel` | **MODIFIED ×1** | 「检查命令契约（archi_api_check）」：出参 `enabled` 字段**退役**（冷启动态由 `schemaMissing` 读数表达），面板零第二份判据的口径保留 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-model` | 字段面与值域**逐字不变**（`gate` / `api` / `apis` 可选全保留）。唯一失效的表述是「想收紧的模块逐个改 `strict`」的 ratchet 句——它由 `desktop-archi-drift` 的定级 MODIFIED 直接反证（定级不读 `gate`），字段面收缩与 ratchet 句清理同批归 `archi-model-field-shrink`。本变更 MUST NOT 借机改模型解析、字段白名单或写回原语。**两处机械随动**：`edit/warnings.rs` 的档位取值改调 `report::severity`（词面零变化，登记在 `desktop-archi-api-check` 的 Module Contract）、`relation.rs` 的 `ScanInput` 构造改文件白名单（输出零变化，登记在 `desktop-archi-drift` 的 Module Contract） |
| `repo-archi-model` | **模型数据零变化**：不新增 / 删除元素与关系，不改任何 `path` / `entry` / `gate` / `api` / `apis`，六个 `NN-*.toml` 与表头计数逐字节不变 |
| `desktop-write-protection` | 相位锁面两条（`models/**` + `graph/model/**`）与拒串逐字不变：三处写权相位的集合没变，变的只是**写什么字段**（软挡，不落锁） |
| `desktop-change-flow-view` / `desktop-corpus-regression` | `StepNode` 词汇二十三值冻结、零新步词 ⇒ 前端步词汇与 run 运行史语料零变化 |
| `desktop-ipc-type-bindings` | 无 DTO 字段增删（`ArchiApiCheck.enabled` 与 `ArchiObservationKind` 的变化经 `bindings:export` 自动反映，属既有「生成物入库」口径；`DTO_TYPES` 清单零增删） |
| `desktop-agent-execution` / `desktop-archi-chat` / `desktop-config-agent` | 工具面注入机制、archi 臂的会话装配、看护配置读取面零改动 |
| `desktop-archi-file-tree` / `desktop-archi-chat` | 与判据面 / 检查点面零交集 |
| `desktop-change-archive` | Preflight 只查相位全 pass 与 delta spec，不查资产内容——本变更不动归档链；「🏛 架构变更」区块的可见性缺口（explore S5）留作独立变更 |

---

## 变更范围

> **权威清单（AC-16 的唯一判据）**：下列四张表（实现文件 / 测试文件 / 契约资产 / 并注明「不要修改」的例外格）构成本变更的完整改动集。`git status --porcelain` 超出本清单 + 本 change 目录即为误改；清单内的每一行都 MUST 有对应改动（零 diff 行需在实现期说明）。
>
> **本轮回退补入的三类行**：① design † 表的 9 个机械随动源文件（`git status` 必被命中，此前无归属）；② `sdk/mount.rs` + `mount_test.rs`（★；工具描述面：`enabled` 冷启动句与「`gate` 全 off」常态句，此前无归属）；③ 21 个测试文件（测试相位在案改动，此前只登记了其中一部分）。另修正「不要修改 `edit/**`」与在案 `edit/warnings.rs` 的冲突（见「不要修改」表的两格例外）。

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs` | `REPORT_VERSION` 3 → 4；`ArchiDriftReport.observations` 删除；`ArchiObservationKind` 删除、两值并入 `ArchiDriftKind`（5 → 7，`ALL` 长度同步）；`ApiFindingSeverity` 由常量表改为派生函数（入参：判据类别 + 元素事实）；`model.byGate` 与条目 `gate` 字段**保留**（零定级语义，注释标明随 follow-up 退役） |
| `.../archi/src/drift/mod.rs` | **①/①ᵃ 由 `observations` 迁入 `errors` / `warnings`**：档位取 `fact.rs` 的两个元素事实 + `scan.unresolved` 三条降级——本判据族的唯一实现点（`api/check.rs` MUST NOT 另写一份）；`derive_status` 收成一条（P1/P3 → `errors`、P2/P4/判不了/`noPath` → `warnings`）；`passed` 三合取保持、含义换面；`check()` 装配序不变，删纳管子集传参 |
| `.../archi/src/drift/fact.rs`（新，落点名由 dev-design 定稿） | 两个元素级事实的单点：`element_has_code(root, element) -> bool`（`walk_source_files` + 既有归属逻辑，判「`path` 下存在至少一个源文件」；MUST NOT 读 `entry`、MUST NOT 编译）与 `has_import_facts(element)`（本次扫描里该元素的跨元素 import 事实数 > 0，用于 ①/①ᵃ 的第三降级）。两者同源供 `drift/mod.rs` 与 `api/check.rs` 共用 |
| `.../archi/src/scan/**`（归属面） | `gate = off` 不再排除匹配：命中最长前缀即归属该元素（`Owner::Element` 无档位分支）；`scan.matched` 由 0 转全量，`unmatchedFiles` 只剩真无主文件；`Owner` 枚举的档位分量删除。**排除规则零改动**（默认 13 条 + `config.exclude` 追加） |
| `.../archi/src/api/check.rs` | 求值序改「资产段并列 + 实现段首错」；`schemaMissing` 新建（`api = declared` ∧ schema 不在盘 ⇒ P4 Warn）；`apiUndeclared` 档位由 `severity()` 常量转 P2 派生（`off → warn`）；**P3 契约家族**（`apiMissing` / `apiSignatureMismatch`）的「不可判」降级（引用方文件命中 `scan.unresolved[]` ⇒ Warn）；`enabled` 前置删除（全元素参与）。漂移侧 ①/①ᵃ 的档位与降级 MUST NOT 在本文件出现（归 `drift/mod.rs` 单点） |
| `.../archi/src/api/mod.rs` | `enabled` / `gating_findings` 删除；`findings` 输入不再分纳管 / 非纳管两桶 |
| `.../archi/src/api/paths.rs` | 零行为变化（`entry_state` 四判据逐字不变；`apiEntryMissing` 仍在 P3 降级族内但恒 Warn） |
| `.../archi/src/dto.rs` † | `ArchiApiCheck` 删 `enabled` 字段（五键 → 四键），`missing` 字段注释去 `enabled = false` 措辞；其余 DTO 零改动 |
| `.../archi/src/lib.rs` † | 再导出面删 `enabled as api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind`；零新增导出 |
| `.../archi/src/edit/warnings.rs` † | `contract_severity(kind)` 由 `kind.severity()` 改调 `report::severity(kind, true)`（写面只报 `docMissing` P4 / `apiUnexpected` P1 两条与元素事实无关的判据）；`EditWarning` 的 `kind` / `severity` 词面不变 |
| `.../archi/src/relation.rs` † | `ScanInput` 构造改 `files: Some(&from_side_sources(..))`（`from_side_sources` 保留）；删 `ArchiDriftMode::Incremental` 引用；`relation_detail` 输出零变化 |
| `.../crates/core/orchestration/src/port.rs` | `ArchiCheckMode` 枚举删除；`ToolCommand::ArchiCheck { change_id }`（−1 字段）；`ArchiCheckRunner::run(root, name, cancel)`（−2 参）；`ArchiCheckOutcome` 字段面不变 |
| `.../orchestration/src/steps.rs` | `ArchiCheck` 臂删 `change_edit_set` 取数（零 vcs 触碰）、name 解析与审计行保留 |
| `.../orchestration/src/walker.rs` | `step_archi_check` 两执行体按 `on_fail` 分派扩到四处挂载（语义不变，仅「谁调用」变多）；detail 去 `mode`；注入文本 = `outcome.diagnostics` 逐字（**本层零文案、零类别判断**——两句处置提示的装配与取舍归 `infra/archi` 的 runner，见下方 `runner.rs` 行） |
| `.../orchestration/src/decision.rs` + `prompt.rs` | 决策 prompt 的回退指路补分工（缺元素 / 缺边 / `kind` 错 ⇒ proposal；`entry` / `path` / `apis` / schema / doc 错 ⇒ dev-design / code-analyze）：两行对照静态拼接、`DecisionInput` 字段面零增删、`allowed_backtrack_phases` 集合零变化（语料落 `prompt_test.rs`，见 AC-19） |
| `.../crates/core/workflow/src/write/phase_table.rs` | `DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各 +1 步（`ArchiCheck(FeedbackLoop{ARCHI_FEEDBACK_LIMIT})`，位于 `ApiGenerate` 之后、`Evaluator` 之前）；其余表项逐字不变 |
| `.../crates/infra/archi/src/runner.rs`（+ `lib.rs`） | 实现 `run(root, name, cancel)`：零 `mode` 映射、恒全仓；报告落盘与降级语义逐字不变；`compose_text` 的末行处置提示由**单个常量** `FIX_HINT` 扩为**两段可选句**（拓扑类：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；登记类：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」），按报告命中类别各出现一次、缺一类即不出现（语料 `runner_test.rs`，见 AC-18） |
| `.../crates/infra/agent/src/compose.rs` | `archi_matrix` 的 `("proposal", "executor")` 行 = `[archi_module, archi_search, archi_drift, archi_scaffold, archi_element, archi_relation]`（撤 `archi_api` / `archi_generate`，增 `archi_drift`）；写工具与锁的同集对拍逐字保留 |
| `.../crates/infra/agent/src/sdk/mount.rs` ★ | 三处工具描述收口：① `archi_api_definition` 的冷启动句由 `artifacts.enabled = false` 改为「无启用前置：无 schema ⇒ 每个 `api = declared` 元素各一条 `schemaMissing`，warn 不阻断」（doc 注释同步）；② `archi_drift_definition` 的「`gate` 全 `off` 时 `unmatchedFiles` 常态」句改为「归属面覆盖全部 `path` 非空元素（`gate` 不参与匹配）、`unmatchedFiles` 只剩真无主；`errors` / `warnings` / `apiFindings` 非空即逐条修，warn 档不阻断」；③ `archi_scaffold_definition` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话（两格例外）。参数面、工具名常量、档位与 `build_registry` 项数零变化 |
| `.../crates/infra/agent/src/archi_knowledge.rs` + `archi-knowledge.md` | 骨架改写：三资产分工保留；新增「拓扑 / 登记」分层与可读出判据；设计顺序改跨相位（拓扑 → 接触面 → 理由）；**工具面按可用面分层**（全相位读四件 + 两写；`archi_api` / `archi_generate` 为「两格例外」）；体量锚按重测值更新（`MUST NOT 靠抬锚恢复语法教学`） |
| `.../crates/infra/agent/src/sdk/archi_tool.rs` † | `archi_drift` 工具调用改 `CheckInput { root, change: None, cancel }`；`archi_api` 的 `check` 动作构造 `ElementFacts::build(&self.root, &graph.elements, &[])` 传给 `api::findings`；工具名 / 参数面 / 档位零变化 |
| `.../crates/infra/agent/src/sdk/preclose.rs` † | 收口自检的 `CheckInput` 去 `mode` / `changed`；fail-open 三面（notice / 不改 `TurnDone` subtype / 不可阻断收敛）逐字不变 |
| `.../crates/infra/agent/src/sdk/archi_drift_view.rs` † | `drift_summary` 删 `mode` 键、`counts.observations`、`scan.changedFiles`；`bySeverity` 改读 `finding.tier.as_str()`；`drift_entries` 删 `observations` 注入；三 scope 的层级（summary ⊂ entries ⊂ files）不变 |
| `.../crates/core/workflow/src/prompts/proposal-planner.md` | 写面收口：**拓扑 + 登记预测 + 文档初稿**；MUST NOT 写 schema、MUST NOT 调 `archi_generate`；「变更范围 - 实现文件」MUST 列出契约资产清单（模块文档 / 接口定义 / 模型声明） |
| `.../prompts/dev-design-planner.md` / `code-analyze-planner.md` | 写面收口：**登记定稿 + 接口定义 + 模块文档 + 生成物**；MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal）；`code-analyze` 另加执行前提（待分析模块实现已就位，不成立即停） |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | `archi_drift(root)` / `archi_drift_inner(root)` 去 `mode` 与 vcs 依赖（`ProcessArchiveVcs` / `ArchiveVcsPort` / `CheckInput.mode` 引用撤除）；`archi_api_check` / `archi_api_check_inner` 出参去 `enabled`（`ArchiApiCheck` 字段 −1） |
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | `unfulfilled` 边标记改读 `report.errors[]` 与 `report.warnings[]` 两段的 `kind === 'unfulfilledDeclaration'`（P3 两档同读：只读 `errors[]` 会漏掉「未激活 / 不可判 / 依赖事实取不到」三条降级档；零判定、零 IO 纪律不变） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx`（及 `enabled` 消费点） | 去 `enabled` 分支：冷启动态由 `findings` 的 `schemaMissing` / `docMissing` 读数表达 |
| `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts` † | `useArchiDrift(root)`（−1 参：`mode` 退役）、`loadedKey` 改 `${root}`、`commands.archiDrift(root)`；三触发纪律与失败即清空逐字不变 |
| `packages/desktop/src/views/architecture/components/architecture-panel.tsx` † | 调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（只承载能力差异的写入口门控，与报告取数无关） |
| `packages/desktop/src/types/generated/**` | 随 `bindings:export` 重生成（差异 = `ArchiObservationKind` 离场、`ArchiDriftKind` +2 值、`ArchiApiCheck.enabled` 离场、`ArchiDriftReport.observations` 离场、报告 `mode` / `base` / `changedFiles` 三键离场），MUST NOT 手改；提交前 review diff |
| `packages/desktop/package.json` | `version` +1 patch（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |
| `.dev-team/architecture/config.json`（仅当存量 ① 清理需要豁免） | `ignore` 追加 `(from, to)` 元素对 + **reason 必填**；MUST NOT 用 glob、MUST NOT 用 `exclude` 掩盖判定面 |

### 测试文件

| 文件 | 改动 |
|---|---|
| `.../archi/src/drift/report_test.rs` | `version = 4`；`observations` 零命中（反向断言）；`ArchiDriftKind::ALL` 长度 **7** 与五值旧序逐字保留（两新值在末位）；`ArchiObservationKind` 零定义；`severity(kind, element_has_code)` 的**契约侧**逐值对拍（P1 五值恒 `error`、P2 恒 `warn`、P3 两值随元素事实 `error` / `warn`、P4 两值恒 `warn`、`apiEntryMissing` 恒 `warn`）与 `ApiFindingSeverity` 二值（`Off` 零命中）。本行只持**词汇与档位表**语料：①/①ᵃ 的档位语料归 `drift/mod_test.rs`（单点，不在此重复） |
| `.../archi/src/drift/mod_test.rs` | **①/①ᵃ 的档位语料单点归属**：`errors[]`（元素有代码 ⇒ `unfulfilledDeclaration` / `unusedDeclaration`）与 `warnings[]`（无代码 / 不可判 / 依赖事实取不到）两档 + 三条降级各一夹具（`path` 下无源文件 ⇒「未激活」；引用方文件命中 `scan.unresolved` ⇒「不可判」；引入方零跨元素 import 事实 ⇒「依赖事实取不到」）；`derive_status` 单条推导：P1 → `errors`、P3-Element-has-code → `errors`、P3-no-code → `warnings`、P2/P4 → `warnings`、全空 → `clean`；`passed` 三合取；`status == errors ⟺ passed == false` 不变量。**同语料 MUST NOT 在 `api/check_test.rs` 重复**（判据族单点） |
| `.../archi/src/drift/fact_test.rs`（新） | `element_has_code` 正反例：目录型 `path` 有源文件 ⇒ true / 空目录 ⇒ false / `path` 空 ⇒ false / **预声明 `entry` 而未落盘 ⇒ false**（证明不读 `entry`）／单文件根 ⇒ true |
| `.../archi/src/drift/mod_test.rs`（归属） | `gate = off` 元素的文件进 `scan.matched[]`（不再进 `unmatchedFiles[]`）；`matched` 非空后 ② 与 ① 的读数按 import 事实产出；既有「gate 全 off 时归属判据改动不移动报告字段」用例**按本变更重写**（它锚的是被本变更取代的行为） |
| `.../archi/src/api/check_test.rs` | 资产段并列（`schemaMissing` 与 `docMissing` 各报一条）+ 实现段首错序（`apiEntryMissing` → `apiMissing` / 一致性）；`schemaMissing` 正反例（`api = none` 元素零该条）；**P3 契约家族**（`apiMissing` / `apiSignatureMismatch`）的 Err / Warn 两档（元素事实 + `scan.unresolved` 降级）；`apiUndeclared` 转 Warn 的读数；`enabled` 相关用例删除。**漂移侧 ①/①ᵃ 的档位语料 MUST NOT 在此重复**（单点归属 `drift/mod_test.rs`） |
| `.../archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 金样按 `version 4` / 七值词汇 / 单支首错重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认 diff 范围）；`DRIFT_CASES` 登记面零改动 |
| `.../workflow/src/write/phase_table_test.rs` | 步数合计 31 → 32 / 25 → 26 与逐相位断言；`ArchiCheck` 四处挂载的序断言；`on_fail` 归属守卫把两处新 `ArchiCheck` 并入 `FeedbackLoop` 允许集；`StepNode` 二十三值冻结断言**逐字不变**（本变更零新步词） |
| `.../orchestration/src/{port,steps}_test.rs` | `ArchiCheck` 零 `change_edit_set` 调用（vcs 缝零调用断言）；port 签名 −1 参 |
| `.../orchestration/src/walker_test.rs` | 四处挂载的分派（`Terminal` 一臂 / `FeedbackLoop` 一臂）；detail 零 `mode`；**注入文本的透传锚**（`fix_prompt` 逐字含 `outcome.diagnostics`，本层零新增文案、零类别判断——两句处置提示的取舍归 `infra/archi` 的 `runner_test.rs`） |
| `.../orchestration/src/prompt_test.rs` | **决策 prompt 的回退分工两行对照**：拓扑类 ⇒ `proposal`、登记类 ⇒ `dev-design` / `code-analyze` 两行恒在场（与 phase 无关）；`DecisionInput` 字段面零增删；`allowed_backtrack_phases` 逐相位集合与改前逐字相同（对照行不扩白名单）——AC-19 的语料面 |
| `.../infra/archi/src/runner_test.rs` | 全仓口径断言（零 `mode` 入参、零 vcs 依赖）；报告落盘与写盘失败降级逐字不变；**反馈文本的两句可选句取舍**（AC-18 的语料面）：`status = errors` 且 errors 同时含「缺边」与 `apiMissing` ⇒ 两句各一次；只含一类 ⇒ 只出对应一句（另一句零命中）；仅结构错 ⇒ 两句皆无（结构错单列保留）+ 单源锚（`FIX_HINT` 一个常量、两句字面量各恰一处，沿用既有常量字面量断言式）+ 有界性（按元素对聚合、`MAX_REPORT_CHARS` 截断） |
| `.../infra/agent/src/compose_test.rs` | 矩阵 `(proposal, executor)` 行 = 六名（新集合）；写工具与 `model_write_lock` 同集对拍逐字不变；`archi_generate` 不在 proposal 行 |
| `.../infra/agent/src/archi_knowledge_test.rs` | 五段结构（含「拓扑 / 登记」分层与可读出判据）；**工具面的可用面分层（读四件 + 两格例外；零「读五件」并列）**；体量锚重测值；零值域行 / 零诊断词表 / 零示例 TOML 三条既有断言保留 |
| prompt 断言面（`phase_table_test.rs` 内 md 断言） | 三份 planner md 的写面集合与禁令（proposal 零 `archi_generate`、零 schema 写作）；`code-analyze` 的执行前提句；其余 11 份 md 零 archi 工具字样逐字不变 |
| `packages/desktop/src-tauri/src/commands/archi/mod_test.rs` | `archi_api_check_inner` 出参无 `enabled` |
| `packages/desktop/src/views/architecture/lib/drift-marks.test.ts` | `errors[]` 与 `warnings[]` 两段各驱动一条 `unfulfilled` 边（`warnings[]` 命中即灰虚线，取数层 MUST NOT 区分「未激活 / 不可判 / 依赖事实取不到」三条降级档——那是判定面的事）；`suppressed` 既有夹具保留；`observations` 字段离场后既有夹具更新 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | `ArchiObservationKind` 离场、`ArchiDriftKind` 七值、`ArchiApiCheck.enabled` 离场、报告 `mode` / `base` / `changedFiles` 三键离场的生成物断言；`DTO_TYPES` 清单零增删 |
| `.../archi/src/api/emit/mod_test.rs` † | 渲染断言随 `ApiFindingSeverity` 二值与 `ArchiApiFindingKind` 十一值更新（`emit` 渲染规则本身零改动） |
| `.../archi/src/api/mod_test.rs` † | `enabled` / `gating_findings` / 纳管子集用例删除；`findings(+facts)` 与 `artifact_check` 四键出参的新用例；`api::findings` / `check` 的入口形状断言 |
| `.../archi/src/api/paths_test.rs` † | 入口解析四判据逐字保留的回归锚（`apiEntryMissing` 仍恒 Warn；`entry_state` 零行为变化） |
| `.../archi/src/dto_test.rs` † | `ArchiApiCheck` 四键（`enabled` 零命中）；其余 DTO 字段面零变化 |
| `.../archi/src/edit/warnings_test.rs` † | 写面 warning 的 `kind` / `severity` 词面不变；档位取自 `severity(kind, true)` 的同源断言 |
| `.../archi/src/relation_test.rs` † | `ScanInput { files: Some(..) }` 定向取样形态；`relation_detail` 输出零变化 |
| `.../archi/src/scan/mod_test.rs` † | `gate = off` 不再排除归属（命中即 `matched`）、`unmatchedFiles` 只剩真无主；`ScanInput.files` 白名单分支 |
| `.../archi/src/scan/owner_test.rs` † | `Owner::Element` 去档位分量后的归属判据（最长前缀 / 同长不任选）逐字不变 |
| `.../archi/tests/perf.rs` † | `CheckInput` 去 `mode` / `changed` 的构造随动；全仓扫描 p95 ≤ 3 s 的性能锚（本仓 432 可扫文件；装置夹具 1000 文件 / 300 元素） |
| `.../archi/tests/vocabulary_test.rs` † | 三组词汇对拍更新：`ArchiDriftKind` 七值、`ArchiApiFindingKind` 十一值、`ApiFindingSeverity` 二值；`ArchiObservationKind` 零命中 |
| `.../infra/agent/src/sdk/archi_tool_test.rs` † | `archi_drift` 三 scope 投影去 `mode` / `observations` / `scan.changedFiles`；`archi_api check` 的 `findings` 恒产出（无 enabled 前置） |
| `.../infra/agent/src/sdk/preclose_test.rs` † | `CheckInput` 去参随动；fail-open 三面断言逐字不变 |
| `.../infra/agent/src/sdk/archi_drift_view_test.rs` † | `drift_summary` / `drift_entries` 的键集收缩与 `bySeverity` 读 `tier`；三 scope 层级不变 |
| `.../infra/agent/src/sdk/mount_test.rs` ★ | 三处描述断言换面：`archi_api` 冷启动句（`schemaMissing`，零 `enabled` / 零「不等于零问题」）、`archi_drift` 归属与读数句（零「`gate` 全 off」）、`archi_scaffold` 的 `bootstrap` 指路限定；参数面、单源与单行散文断言逐字不变 |
| `.../infra/archi/src/report_test.rs` † | 报告落盘与写盘失败降级零变化；`version = 4` 报告体的落盘断言 |
| `.../infra/checks/src/mutation/mod_test.rs` † | `ArchiCheckRunner::run` 三参、`ArchiCheckMode` 离场后的组合根不触缝断言（mutation 臂本行为不变） |
| `.../src-tauri/src/commands/change_flow/mod_test.rs` † | 真件全链：报告体零 `mode` / `base` / `scan.changedFiles`、`version = 4`、`change` = change 名 |
| `packages/desktop/src/lib/ipc.test.ts` † | 绑定 DTO 类型面：`ArchiObservationKind` / `ArchiDriftMode` 离场、`ArchiDriftKind` 七值、`ArchiApiCheck` 四键 |
| `.../views/architecture/components/architecture-panel.test.tsx` † | `useArchiDrift(root)` 调用形态；两挂载点同源取数 |
| `.../views/architecture/components/dashboard/contract-panel.test.tsx` † | 零 `enabled` 分支；冷启动态由判据轴读数呈现 |
| `.../views/architecture/hooks/use-archi-api-check.test.ts` † | 出参无 `enabled` 的取数断言 |
| `.../views/architecture/hooks/use-archi-drift.test.ts` † | `useArchiDrift(root)`（−1 参）、`loadedKey` 形态、失败即清空 |

### 契约资产（本相位落地）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「判据面」段改写：四原则与元素事实（判据档位不是配置项、不是相位名）、观察项退役、报告 `version 4`、`schemaMissing` 与「留白 = 空 schema」的分辨。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 门禁执行体段改写：四处挂载、全仓口径、零 vcs 取数、`passed` 三合取换面。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 漂移标记取数面改口：`unfulfilled` 由 `errors[]` ∪ `warnings[]` 的 `kind = unfulfilledDeclaration` 派生（P3 两档同读）；`enabled` 退役后冷启动态的呈现来源 |
| 13 份 `<叶段>.schema.json` + `graph/model/*.toml` | **零改动**（导出面与拓扑都不变；`api::enabled` / `gating_findings` 未进任何 schema 的声明面） |
| 生成物（`.i.rs` / `.i.ts` / `INDEX.toml`） | `archi_generate` 重跑后**逐字节不变**（零导出变化），`archi_api check` 三轴为零 |

### 不要修改

| 对象 | 理由 |
|---|---|
| `.../archi/src/model.rs`、`parse/**`、`edit/**`（**例外一格**：`edit/warnings.rs` 的档位派生一行在范围内，见实现文件表 †） | 模型解析、字段白名单、写回原语零改动（字段面收缩是 follow-up）；写面 warning 的**词面**（`kind` / `severity`）也不动，只把档位取值改为调 `report::severity(kind, true)` |
| `.../archi/src/api/{emit/**,schema.rs,common.json}` 的**渲染与写闸规则**（**例外一格**：`api/emit/mod_test.rs` 属测试面，随词汇断言更新） | 渲染规则与写闸九道零改动；改它们会污染「存量生成物零 diff」这条验收锚 |
| `.../archi/src/api/paths.rs` | 入口解析四判据逐字不变（本变更不碰「入口在盘」语义；`paths_test.rs` 的回归断言属测试面） |
| `.../archi/src/scan/exclude.rs` 与 `.../archi/src/drift/config.rs` 的**排除规则** | 默认排除 13 条 + `config.exclude` 追加 + 豁免两层（`ignore` + 行内）零改动——本变更只改**归属**（`scan/mod.rs` / `scan/owner.rs` 的 `gate` 不再排除匹配），不改**排除**；测试面（`scan/mod_test.rs` / `scan/owner_test.rs`）随归属面更新 |
| `.../crates/core/workflow/src/prompts/` 其余 11 份 md | 工具引用纪律与锁定表述逐字不变（矩阵未命中的 md 仍零 archi 工具字样） |
| `.../orchestration/src/state.rs`、`workflow/src/state.rs` | `StepNode` / `RunStepKind` / `ChangeStepKind` 二十三值**零变化**（复用既有 `ArchiCheck` 变体，MUST NOT 新增变体） |
| `.../crates/infra/archi/src/report.rs` | 报告文件名与目录派生零改动（`ReportSlot::Archi` 单点） |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

### 与 design.md 的对齐（下游重跑要求）

本提案是本变更范围的**唯一权威**。design.md 的「变更清单」已含 † 表 9 项，但缺 `sdk/mount.rs` / `mount_test.rs` 两行与「工具面两格例外」的措辞；其「零改动面」把 `edit/**` 整树列为禁改，与本提案的例外格冲突。design 重跑时 SHALL：① 补 `mount.rs` / `mount_test.rs` 两行（含三处描述与 `mount_test.rs` 断言）；② 把「零改动面」的 `edit/**` 改为「除 `warnings.rs`」、把 `drift/{scan/**,config.rs}` 的错误路径改为 `scan/exclude.rs` + `drift/config.rs` 的排除规则；③ 在 C8 的知识骨架段补「工具行按可用面分层（两格例外）」与 `archi_scaffold` 的 `bootstrap` 指路限定。实现相位收口时按 AC-20 复核承载面（工具描述 + 骨架），测试文件增量按本提案「测试文件」表对齐。

---

## 验收标准

1. **AC-1 · 四原则派生（判据面唯一的语义锚）**：同一判据在「元素有代码」与「元素无代码」两种模型上分别得 Err / Warn，**且语料按判据族单点归属**——契约侧两条（`apiMissing` / `apiSignatureMismatch`）在 `api/check_test.rs`，漂移侧两条（`unfulfilledDeclaration` / `unusedDeclaration`）在 `drift/mod_test.rs`，档位表 `severity(kind, element_has_code)` 的逐值对拍在 `drift/report_test.rs`（三处互不重复，同一判据的档位用例只有一个家）；P1 五项恒 Err、P2 六项恒 Warn、P4 三项恒 Warn——**任一条的档位在两次运行间不随 `gate` 值变化**（把某元素 `gate` 从 `off` 改 `strict` 后读数逐字相同，反证「零档位开关」）。
2. **AC-2 · 元素事实的判据面**：`element_has_code` 四正两反（目录型根有文件 / 单文件根 / 空目录 / `path` 空 / 预声明 `entry` 未落盘 / 目录型根四候选全不落盘）；源码锚：该函数零 `entry_state` 调用、零 `cargo` / 进程调用。
3. **AC-3 · 归属面放开（前置机制）**：全量检查后 `scan.matched` 非空（本仓 432 可扫文件中约 430 份进入归属面，残余 2 份真无主）、`unmatchedFiles` 只剩真无主文件；`gate = off` 元素的文件不再落 `unmatchedFiles`；`scan.excluded` 与既有条目级账目逐条不变（排除面零改动）；`matched` 放开后 ②（`undeclaredDependency`）的读数非零或为零都必须可解释（写进 AC-14 的留痕表）。
4. **AC-4 · ①/①ᵃ 的三档与三种降级**：模型声明一条代码中零 import 的边、`from` 元素有代码且有其他跨元素 import 事实 ⇒ 报告 `errors[]` 一条 `unfulfilledDeclaration`、`status = errors`、`passed = false`；三个降级各一夹具：`from` 元素 `path` 下无源文件 ⇒ Warn「未激活」；引用方文件命中 `scan.unresolved` ⇒ Warn「不可判」；**`from` 元素在本次扫描中零跨元素 import 事实 ⇒ Warn「依赖事实取不到」**（本仓后端 50 条边即此档，MUST NOT 报 `errors`）。**语料单点落 `archi/src/drift/mod_test.rs`**（`api/check_test.rs` MUST NOT 重复该族的档位用例）。
5. **AC-5 · `schemaMissing` 进场**：`api = declared` 而派生 `<叶段>.schema.json` 不在盘 ⇒ 一条 `schemaMissing`（`warn`、`category = schema`）——**与 md 是否在盘无关**（资产段并列：本仓 33 条即落在 md 同样缺的元素上，「md 在盘、schema 缺」只是隔离该判据的夹具形态）；补一份空 schema（`$defs {}` + `properties {}`）⇒ 该条消失且零新增（「留白 = 已声明的空」，不是缺口）；`api = none` 元素零 `schemaMissing`。
6. **AC-6 · 观察项退役**：报告 JSON 零 `observations` 键（反向断言）、`version = 4`；`ArchiDriftKind::ALL` 长度 7 且前五值逐字与序不变（两新值末位追加）；`ArchiObservationKind` 在 crate、bindings、前端三处零命中。
7. **AC-7 · `status` 与 `passed` 单条推导**：`status == errors ⟺ passed == false` 恒成立（四类夹具各一）；`docMissing` / `schemaMissing` 这类 P4 读数**只**抬到 `warnings`，MUST NOT 把 `passed` 打假（存量 `docMissing` 35 + `schemaMissing` 33 共 68 条资产缺口不阻断流程）；`skipped` / `noChanges` 语义逐字不变。
8. **AC-8 · 四处挂载与零新步词**：`ArchiCheck` 步恰在四处出现（requirement 表 initialize / dev-design / implement + test-only 表 initialize / code-analyze，共五处表项，四处相位不同）；步数合计 **32**（requirement，31 → 32：基线 31 仅 dev-design +1 步）/ 26（test-only，25 → 26：code-analyze +1 步）；`StepNode` / `RunStepKind` / `ChangeStepKind` 仍 **23 值**且 `as_str` 逐字不变（`desktop-change-flow-view` 与 corpus 语料零 diff）。
9. **AC-9 · 零 vcs 取数**：`ArchiCheck` 步的 `change_edit_set` 调用数 = 0（四处挂载全数）、`ArchiCheckMode` 在 crate / port / report / bindings 四层零命中；报告 `mode` / `base` / `changedFiles` 三键离场后前端零引用。
10. **AC-10 · 全仓一次检查的成本与幂等**：同一 root 连跑两次，报告除 `timestamp` 外逐字段相同；release 构建下全量扫描 p95 ≤ 3 s（本仓 432 可扫文件；`tests/perf.rs` 的夹具口径为 1000 文件 / 300 元素）。
11. **AC-11 · 写权分工（软挡）**：`proposal-planner.md` 含「拓扑 + 登记预测 + 文档初稿」句与两条禁令（MUST NOT 写 schema / MUST NOT 调 `archi_generate`）；另含「变更范围 MUST 列出架构契约资产清单」；`dev-design-planner.md` / `code-analyze-planner.md` 含「登记定稿 + 接口定义 + 模块文档 + 生成物」句与「MUST NOT 改拓扑（回 proposal）」句；`code-analyze-planner.md` 另含执行前提句。三份 md 零字段形态长表、零路径模板。**其余 11 份角色 md（含 `test-design-planner` / `test-design-evaluator`）字节零变化**——`desktop-archi-gate` 与 `desktop-change-orchestration` 的「其余 11 份 / 三份 planner」口径逐字以本条为准。
12. **AC-12 · 矩阵与知识骨架**：`(proposal, executor)` = `[archi_module, archi_search, archi_drift, archi_scaffold, archi_element, archi_relation]`（六名，零 `archi_api` / 零 `archi_generate`）；写工具 ⇔ 无锁对拍集仍恰 `{archi_element, archi_relation}`；知识骨架含「拓扑 / 登记」分层与「该值能否从代码或磁盘事实读出」判据、设计顺序三段跨相位表述，**工具面按可用面分层**（全相位读四件 `archi_search` / `archi_module` / `archi_drift` / `archi_scaffold` + 写两件；`archi_api` / `archi_generate` 只作「两格例外」出现——限定在登记与接触面的写权会话，MUST NOT 与四件并列成「读五件」，骨架零相位名 / 零步名 / 零 `enabled` / 零 `observations`），体量锚按重测值冻结（门限只随内容重测，MUST NOT 靠抬锚恢复语法教学）。
13. **AC-13 · 前端与绑定**：`drift-marks.ts` 的 `unfulfilled` 读 `errors[]` ∪ `warnings[]` 两段（`kind = unfulfilledDeclaration`）与 `suppressed[]` 三段取数（`observations` 零命中；取数层 MUST NOT 区分三条降级档、MUST NOT 重算判定）；两段各命中一条 ⇒ 两条边皆灰虚线，仅 `warnings[]` 命中（三条降级档之一）⇒ 该边仍灰虚线（反证「只读 `errors[]`」会漏降级档）；契约面板零 `enabled` 分支（冷启动态由 `schemaMissing` / `docMissing` 读数呈现）；`bindings:export` 幂等、差异恰为五类（`ArchiObservationKind` 离场 / `ArchiDriftKind` +2 / `ArchiApiCheck.enabled` 离场 / `ArchiDriftReport.observations` 离场 / 报告 `mode` / `base` / `changedFiles` 三键离场）。
14. **AC-14 · 存量债留痕与门禁可绿**：一次全量检查的逐 `kind` 读数写进 change `reports/`（MUST NOT 写进 crate 语料、MUST NOT 断言为 0）；**① 的 `error` 档必须为 0**——50 条后端 Cargo 派生边按第三降级落 Warn（`message` 逐条点名「依赖事实取不到」），残余的前端生成物引用那 1 条按「补声明 / 删边 / `config.ignore` 带 reason」处置且逐条可指；`status` 首日后为 `warnings`（P2 / P4 读数面 + ① 的 Warn 档），`passed = true`，四处挂载的 `FeedbackLoop` 可收敛。
15. **AC-15 · 零数据与零契约漂移**：六个 `NN-*.toml` 与 13 份 `.schema.json` 逐字节不变；`archi_generate` 重跑后 `.i.*` / `INDEX.toml` 逐字节不变；`archi_api` 的 `check` 三轴为零。
16. **AC-16 · 改动集与版本（权威清单 + 两格例外）**：`git status --porcelain` ⊆ 本提案「变更范围」四张表所列文件（另加本 change 目录 `openspec/changes/archi-assets-phase-responsibility/**`）。判据三条：① **补遗必在列**——9 个 † 源文件（`core/archi/src/{dto,lib,relation}.rs` / `edit/warnings.rs` / `infra/agent/src/sdk/{archi_tool,preclose,archi_drift_view}.rs` / `views/architecture/hooks/use-archi-drift.ts` / `views/architecture/components/architecture-panel.tsx`）、`infra/agent/src/sdk/mount.rs` 与 `mount_test.rs`、21 个测试文件各自出现在实现文件表或测试文件表；② **两格例外**——`edit/**` 只允许 `edit/warnings.rs`（+ `warnings_test.rs`）、`scan/**` 只允许归属面（`scan/{mod,owner}.rs` + 两个测试）而 `scan/exclude.rs` / `drift/config.rs` 的排除规则零 diff，`api/emit/**` 只允许 `mod_test.rs`；③ **版本纪律**——`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变、`openspec/specs/**` 基线零改动（delta-only）。清单外的任何源文件 / 测试文件出现 diff（含 `mount.rs` 的兄弟描述函数、`api/schema.rs`、`api/emit` 渲染规则）即误改。
17. **AC-17 · spec delta 形态**：`specs/` 恰 10 个能力目录；每个 MODIFIED 块为基线整段拷贝后改（diff 只含本提案声明的差异，未丢任何未冲突 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（恰 4 个 `#`）；纯机械随动（计数 / 常量长度 / 属性行 / 基线读数）注册在 `## Module Contract` 的模块增量表，不重抄 requirement。
18. **AC-18 · 反馈文案两类处置提示的取舍（`compose_text` 的末行提示）**：反馈文本 SHALL 由**同一常量 `FIX_HINT` 的两段可选句**构成（装配在 `crates/infra/archi/src/runner.rs`，walker 只透传 `outcome.diagnostics` 逐字）——拓扑类（缺元素 / 缺边 / `kind` 错）⇒「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；登记类（`entry` / `path` / `apis` / schema / doc）⇒「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。三种取样各一断言：① `status = errors` 且 `errors[]` 同时含「缺边」与 `apiMissing` ⇒ 两句各出现一次；② 只含其中一类 ⇒ 只出对应一句（另一句零命中）；③ 仅 P1 结构错 ⇒ 两句皆不出现（结构错按既有「单列」形态呈现）。单源锚：`FIX_HINT` 仍**恰一个常量**，两句字面量在 `infra/archi` crate 内各**恰出现一次**（MUST NOT 第二份副本、MUST NOT 拆成两个常量）。既有有界性逐字保留（按元素对聚合、每条至多两处 `file:line`、`MAX_REPORT_CHARS` 截断）。语料落 `infra/archi/src/runner_test.rs`；`walker_test.rs` 只断言透传（`fix_prompt` 逐字含 `diagnostics`、本层零新增文案）。
19. **AC-19 · 决策 prompt 的回退分工两行对照**：`decision_prompt` 输出 SHALL 含两行静态对照——拓扑类（缺元素 / 缺边 / `kind` 错）⇒ 回 `proposal`；登记类（`entry` / `path` / `apis` / schema / doc）⇒ 回 `dev-design` / `code-analyze`（测试向工作流没有 `dev-design`，由 `code-analyze` 承接）。可测三条：① 两行在任一 `DecisionInput`（dev-design / code-analyze / implement 三个 phase 各取一次）下恒在场——MUST NOT 依赖候选 eval report 或 fail checklist 的内容；② `DecisionInput` 字段面**零增删**（字段数与名与改前逐字相同，不新增模板引擎）；③ `allowed_backtrack_phases` 逐相位的集合与改前**逐字相同**（对照行是措辞，MUST NOT 成为白名单来源、MUST NOT 扩集）。语料落 `orchestration/src/prompt_test.rs`。
20. **AC-20 · 承载面收口（工具描述 + 知识骨架的「两格例外」）**：① `mount.rs` 三处描述 SHALL 与判据面同向——`archi_api` 描述零 `enabled` / 零「不等于零问题」，冷启动语义由 `schemaMissing` 表达（warn 不阻断）；`archi_drift` 描述零「`gate` 全 off 时 `unmatchedFiles`」句，改为「归属面覆盖全部 `path` 非空元素 + `errors` / `warnings` / `apiFindings` 非空即逐条修、warn 不阻断」；`archi_scaffold` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话（两格例外）——三处 `mount_test.rs` 断言同批换面。② 知识骨架的工具行 SHALL 按可用面分层（AC-12 的形态），且全仓承载面 grep：`artifacts.enabled` / 「gate 全 off」在 `archi-knowledge.md`、三份 planner md、`prompts/**` 其余 11 份里零命中（仅 `mount.rs` 的旧句离场，`archi_api` / `archi_generate` 只以「两格例外」措辞出现）。③ `git status` 的承载面 diff 只出现在 `mount.rs` / `mount_test.rs` / `archi_knowledge.rs` / `archi-knowledge.md` / 三份 planner md 五处。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R-1 | **自噬：本变更自己的门禁会拦本变更**。落地后 initialize 的 `Terminal` 绿门与 implement 的 `FeedbackLoop` 都跑新判据；存量 ① 若落 `errors`，implement 连跑 3 次仍红 ⇒ 升格决策、本变更无法自行收口 | **实测**：本仓 51 条 ① 中 50 条属「引入方零跨元素 import 事实」（后端 Cargo 派生边）⇒ 按第三降级落 Warn，不阻断；剩下 1 条（前端生成物引用）须在实现期按「补声明 / 删边 / `config.ignore` 带 reason」逐条处置。AC-14 把「① 的 `error` 档为 0」写成同批交付项 + 落地次序建议：先落「归属面放开」并跑一次全量留痕 ⇒ 按读数处置残余 ⇒ 再落 P3 升格（两个 commit 级次序，同一 change） |
| R-2 | **归属面放开会放出 ② Warn**：`gate = off` 的定级曾让 ② 恒不出现（`matched = 0`），一旦放开，未声明的跨元素 import 全部浮出 | ② 属 P2（恒 Warn、不进 `passed`），不阻断流程；读数写进 change `reports/` 留痕，存量差额按「补声明优先、豁免兜底」在后续轮次清理。MUST NOT 为降噪把 ② 改回 `observations`（那正是本变更要消灭的桶） |
| R-2′ | **① 对后端边实质失效**：50 条 Cargo 派生边恒落「依赖事实取不到」，等于本变更对后端零约束——「声明了必须兑现」只在 import 派生面上成立 | 已接受为**过渡态**：根因是「后端关系只取 Cargo 依赖声明」这条数据纪律与 ① 的判据面不匹配。两条后续路径（择一，独立裁决）：① 后端边改由 import 证据派生（与前端同式，Cargo 清单只作交叉校验）；② 保留 Cargo 口径但把「声明」的定义改成「代码实际使用的依赖」（删 50 条未用边）。两者都要动 `repo-archi-model` 的数据纪律与模型数据，故本变更不擅自选边，MUST NOT 用「把 ① 降成观察项」掩盖 |
| R-3 | **半个模块假阳**：元素已有源文件而实现未写完 ⇒ 判「有代码」⇒ P3 升 Err | 已接受（explore §16 遗留 1）。缓解：检查只在 executor 完成后跑（相位表步序天然保证）；反馈文案不提供放宽阀位——AC-18 的两句只给「回 proposal 补拓扑声明」与「在本相位改登记 / 补资产」两条落点，「实现未到位」的正解是完成实现或按缺陷类型 backtrack（文案面只此两句，MUST NOT 借「未到位」另开第三句） |
| R-4 | **「判不了」被读成「没问题」**：`scan.unresolved` 降级把 ①/①ᵃ 压成 Warn，若取数面本身大面积失败（宏 / 动态 import），P3 会静默失效 | 降级条目文案 MUST 点名 `scan.unresolved` 的具体 file / message（可审计、可 grep）；`unresolved` 非空本身进 `warnings`（P2 读数），使「取数面坏了」可见 |
| R-5 | **全仓检查的性能与噪声**：每次挂载都扫全仓（本仓 432 可扫文件 ×4 处挂载） | 判定纯函数 + 进程内（毫秒级），性能锚 p95 ≤ 3 s 写进 AC-10；`FeedbackLoop` 的反馈文本按元素对聚合 + `MAX_REPORT_CHARS` 截断（既有语义，不改） |
| R-6 | **`gate` 变成零语义字段的过渡态**（本提案主动接受的偏离）：模型仍可写 `gate = "strict"` 而它对定级毫无影响，读者可能误以为它还在起作用 | 三条同批动作：① 报告条目 `gate` 字段与 `model.byGate` 注释标明「事实投影、零定级语义」；② `desktop-archi-drift` 的 delta 明写「定级 MUST NOT 读 `gate`」；③ `archi-model-field-shrink` 列为紧随的后续变更（范围已在「偏离一」逐条列出），MUST NOT 无限期悬置 |
| R-7 | **`apiUndeclared` 转 Warn 的首日读数可能很大**：13 份 schema 在盘的元素里，代码导出面远大于声明面（本仓 schema 多为留白形态） | 它按元素聚合成一条（`occurrences` 承载多处），不按名字铺开；实测 12 条已写进 AC-14 的留痕表，若超过 13 条（schema 在盘的元素数）即视为实现缺陷（每元素至多一条） |
| R-8 | **决策 prompt 的分工表述失效**：agent 不读 `proposal.md`，「缺拓扑 vs 缺登记」的判断仍靠上下文 | 接受（软挡的已知代价）。分工句只给「缺陷类型 → 回哪个相位」的两行对照，不解析产物内容；`backtrack_options` 的白名单机制零改动 |
| R-9 | **知识骨架改写把体量撑破**：新增「拓扑 / 登记」分层与跨相位设计顺序，字节必增 | 门限随重测值同批更新（体量锚是「实测值冻结」而非「不许变」）；三条禁令逐字保留：MUST NOT 恢复值域行 / 字段形态 / 诊断词表；超限时压缩同段冗余而非删段（三资产 / 设计顺序 / 手改出口 / 留给判断四段各有在场断言） |
| R-10 | **`version 4` 的消费方分叉**：历史报告 `version 3` 仍在 `reports/archi/` 目录里（同树共居、文件名即时间戳） | 消费面（前端 / 门禁）只读「本次调用返回的报告」，不做跨版本回放；`reports/archi/` 不入库、不作判红面（既有口径逐字保留），历史文件按目录自然淘汰 |
| R-11 | **硬编码断言散落**：`phase_table_test.rs` 的步数 / `on_fail` 守卫、`report_test.rs` 的词汇长度、`ipc.test.ts` 的 DTO 键面 | 变更范围逐处列锚点；AC-8 / AC-13 把「步数 + 词汇 + 绑定差异」一次断言；实现期以 `cargo test -p workflow -p orchestration -p archi -p archi-runtime` 一轮收敛 |
| R-12 | **`api` 字段保留导致的两义**：`api = none` 元素仍不期望 schema，`schemaMissing` 只对 `declared` 生效；读者可能以为「所有元素都期望两份资产」 | `desktop-archi-api` 的 delta 与 `schemaMissing` 的文案都写明这一分层；explore §13 的「统一期望两份资产」留到 follow-up（随 `api` 退役一起改），MUST NOT 在本期用「对所有元素报 `schemaMissing`」提前兑现 |
| R-13 | **承载面的三处旧句会「看起来正确」**：`mount.rs` 的 `archi_api` 冷启动句与 `archi_drift` 的「`gate` 全 off」句、`archi_scaffold` 的 `bootstrap` 指路、以及知识骨架的「读五件」——它们不参与编译与判定，删漏了测试也不会红 | 三处各配描述断言（`mount_test.rs`）与骨架断言（`archi_knowledge_test.rs`），AC-20 另加全仓 grep 门；`mount.rs` 的参数面 / 工具名 / 档位零变化，只换描述文本与 doc 注释 |
| R-14 | **范围判据（AC-16）对「零 diff 行」的误伤**：清单里列了某文件而实现期确实无需改动（如 `api/paths.rs` 的零行为变化） | AC-16 已写明「零 diff 行需在实现期说明」；这类行保留的唯一目的是口径登记（排除误改），不是要求产生 diff |
