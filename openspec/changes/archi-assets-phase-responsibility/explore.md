# 变更流程里架构模型资产的相位职责与检查体系

workflow_type: requirement

基线：`2026-11-30-archi-contract-in-change-flow` 归档之后。

---

## TL;DR

**现状问题**：架构模型有 7 项资产、26 条判据、7 个开关，但真正会拦住东西的只有「模型 TOML 写坏」和「`apiMissing` / `apiSignatureMismatch`」两类；其余要么档位是 `off`、要么恒 `observations`（永不参与 `status`）、要么根本不是门禁判据。而唯一有全仓覆盖面的契约判定发生在 implement——**写权关闭之后**。

**最终设计**（用户四条原则 + 本轮推演）：
- 写权按「拓扑 / 登记」分层：拓扑归 proposal，登记字段 + doc + schema + 生成物归 dev-design / code-analyze
- 检查点与相位**解绑**，改由**元素级事实**（该元素有没有代码）决定档位 ⇒ 检查退化为幂等快照
- `gate` / `api` 两个模型字段退役；`apiUnexpected` / `enabled` / 纳管子集 / `ArchiCheckMode` 全部消灭
- 零「档位开关」：Warn / Err 全由「判据类别 × 元素事实」派生

**净变化**：删多于加（字段面 8→6、判据面 26→25、撤 4 个机制），新增只有一条 `schemaMissing` 判据 + 一个检查步。

---

# 第一部 · 现状事实

## 1. 资产盘点：7 项

`desktop-archi-api` 只定义「三份分工」，change 流程实际操作面是 7 项：

| # | 资产 | 落点 | 唯一写入口 | 机械闸 |
|---|---|---|---|---|
| A | 拓扑模型 | `<archi>/graph/model/NN-*.toml` | `archi_element`/`archi_relation`（canonical）/ `write`·`edit`（second path） | 结构诊断 + ArchiCheck |
| B | 模块文档 | `<archi>/models/<分层>/<叶段>.md` | `write`/`edit` | **零写闸**，只判在盘 |
| C | 接口定义 | 同目录 `<叶段>.schema.json` | `write`/`edit` + `validate_schema` 九道闸 | 契约十判据 |
| D | 生成物 | `INDEX.toml`、`.i.rs`、`.i.ts` | **只有** `archi_generate` / IPC / `ApiGenerate` 步 | 三类差异（**非门禁**） |
| E | 看护配置 | `<archi>/config.json` | 手工（`deny_unknown_fields`） | 漂移/门禁/文件树共读 |
| F | ADR | `<archi>/decisions/*.md` | 手工，**零程序化访问面** | 零 |
| G | 计数三处复述 | 模型表头（自动回填）/ `repo-archi-model` 计数表 / ADR §1·§9 | 后两处手写 | 零判据 |

## 2. 权限矩阵（资产 × 相位）

`W`=写权；裸读（`read`/`grep`）对全相位开放，不计差异。

| 相位 / 角色 | graph | doc | api | 生成物 | 结构化读工具 |
|---|---|---|---|---|---|
| initialize（无会话） | — | — | — | — | ArchiCheck 步读全量模型 |
| **proposal / executor** | W | W | W | W | module·search·api·scaffold |
| proposal / evaluator | ✗ | ✗ | ✗ | ✗ | 零 |
| **dev-design / executor** | W | W | W | W | 八件齐（+drift） |
| dev-design / evaluator | ✗ | ✗ | ✗ | ✗ | module·search |
| **code-analyze / executor** | W | W | W | W | 同 dev-design |
| code-analyze / evaluator | ✗ | ✗ | ✗ | ✗ | module·search |
| test-design / executor | ✗ | ✗ | ✗ | ✗ | module·search |
| **implement / executor** | ✗ | ✗ | ✗ | ✗ | module·api·drift |
| implement / evaluator | ✗ | ✗ | ✗ | ✗ | 零 |
| test-gen（两角色） | ✗ | ✗ | ✗ | ✗ | 零 |
| code-review / evaluator | ✗ | ✗ | ✗ | ✗ | module·api |
| acceptance / evaluator | ✗ | ✗ | ✗ | ✗ | module（prompt 不承诺） |
| archive（SpecSync） | ✗ | ✗ | ✗ | ✗ | 零 |

写权只有三格；锁面两条（`models/**` + `graph/model/**`）；evaluator 一律零 archi 工具（除上表三处只读）。

## 3. 规则盘点：26 条，四层来源

| 层 | 词表 |
|---|---|
| 模型自身 | 结构诊断 **9**：`syntaxError` `missingField` `invalidValue` `unknownField` `duplicateElement`（parser 免费组）+ `cycle` `dependsOnAncestor` `unknownReference` `orphanHierarchy`（自实现组） |
| 模型↔代码 | 漂移 4 类（①声明未兑现 ②未声明依赖 ②ᵃ用了没声明 ④path 失效）+ 名字级对偶 ①ᵃ声明没用 + 读数面（`noPath` `ambiguousOwner` 目标未建模 `unmatchedFiles` `unresolved` `excluded` `suppressed`） |
| 契约↔代码 | 契约判据 **10**（error 2 / warn 7 / off 1） |
| 生成物↔契约 | 差异 **3**（`mismatched` / `orphaned` / `missing`） |

**七个开关**：元素 `gate`（off/warn/strict）· 判据级 `severity()` · `enabled`（契约判据总开关）· 纳管子集口径 · 相位表步声明 + `ArchiCheckMode` · 排除与豁免 · 首错求值顺序（遮蔽）。

**本仓实测**：54 个元素**全部 `gate = "off"`**；2 个 `api = "none"`；2 个 `entry`；**0 个 `doc`**。
⇒ 漂移②「未声明依赖」的定级看引入方 `gate`，`off` 则**根本不出现**（`archi-drift:119`）；① 恒 `observations`。**门禁实际只拦两类：模型写坏 + 契约签名不符。**

## 4. 六处缝隙

| # | 缝隙 | 证据 |
|---|---|---|
| S1 | 三个相位同名「契约作者」，无 handoff 边界；**dev-design 无「文档由本相位写」的句子** | `proposal-planner:38-39` · `code-analyze-planner:42,45` · `dev-design-planner:42-43` |
| S2 | proposal 写权最宽却**无 `ApiGenerate` 步、无 `archi_drift`**；`proposal-evaluator` 零 archi 工具 | `phase_table.rs:131` vs `:148`/`:167`；矩阵 `(proposal, executor)` 无 drift |
| S3 | T11 核对「proposal 列出的契约资产」，但**proposal 未被要求产出该清单** ⇒ 空转恒 pass | `test-design-evaluator:52` vs `proposal-planner:20` |
| S4 | test-only 全流程零架构门禁，而 code-analyze 是唯一写模型/契约的相位 | `TEST_ONLY_TABLE` 仅 initialize 表头带 ArchiCheck |
| S5 | 归档「🏛 架构变更」区块只呈现**拓扑** diff；契约与生成物不可见 | `archi_change_summary` 出参即模型结构 diff（`archi-model:465`） |
| S6 | 计数三处复述零判据；ADR 无相位提及 | `repo-archi-model:48`；`decisions_dir` 派生函数已删 |

## 5. 相位间隙查了什么（大白话）

| 时点 | 机械动作 | 查什么 |
|---|---|---|
| initialize | Clean → StaticCheck → **ArchiCheck(Full)** → TestExecution | 整仓模型 vs 代码 + 契约面全量 |
| proposal 内 | **无** | — |
| dev-design / code-analyze | **ApiGenerate** | 只判「能渲染 + 能写盘」，不判内容 |
| test-design 内 | **无** | — |
| implement | StaticCheck → **ArchiCheck(Incremental)** | 只扫本 change 改动文件的漂移；**契约判据仍按全量元素** |
| test-gen | StaticCheck | 测试代码能编过 |
| test-execution | TestExecution → MutationTest | 红即交决策 |
| code-review / acceptance | 无（人判） | C1–C11 / 验收标准 |
| 归档前 | Preflight | 只查 db 相位全 pass + delta spec，不查资产内容 |

⇒ **相位机只检查「相位有没有 pass」，不检查「上游声明的东西有没有落地」**。

## 6. 未启用清单

**A 实现了但档位关掉**：`apiUndeclared`（`severity() = off`，唯一完备性判据——**冷启动主判据却无门禁**）；②/②ᵃ/④ 在本仓 `gate` 全 `off` 下不出现。

**B 有规则但无相位跑**：全部契约判据与漂移规则在三个写权相位零机械跑；test-only 除基线外零 ArchiCheck；生成物三差异不是任何门禁判据；契约先行间隙即便真跑也必假阳。

**C 根本未实现**：文档内容质量（只判在盘）· md↔schema 一致性 · ADR 与计数复述 · 孤儿生成物清理（生成只增不删）· `gate` 收紧演化 · 跨 change 巡检 · 测试文件内违规（全排除）· 越界 API 滥用。

---

# 第二部 · 分析

## 7. 两场景的判据成立性

| | 冷启动（brownfield 建域） | 长期维护 |
|---|---|---|
| 事实分布 | 只在代码，模型为空 | 两侧都全 |
| 一致性判据 | **不成立**（无声明可比） | 强 |
| `enabled` 类 | 恒 false ⇒ 契约判据全哑 | true |
| 真实风险 | **遗漏** | **腐烂** |
| 检查应是什么 | 覆盖率 + 自洽（软、给读数） | 漂移 + 一致性（硬、给结论） |

**反直觉事实**：唯一硬闸恰在两场景都失效处——冷启动时 `enabled=false` 让它哑，维护时它在写权窗口外（发现即 backtrack）。

## 8. 债务清单（变更后留下的）

| # | 债务 | 有闸吗 | 累积性 |
|---|---|---|---|
| 1 | 声明未兑现 / 声明没用 | 无（恒 `observations`） | **单调累积** |
| 2 | 孤儿生成物 | 无（生成不删、`orphaned` 只呈现） | **单调累积** |
| 3 | 文档与接口不同步 | 无 | 累积 |
| 4 | 文档里列导出名 | 无（纪律零机械闸） | 累积 |
| 5 | 粒度/层级偏离 ADR | 无 | 累积 |
| 6 | 计数三处复述漂移 | 半（表头自动） | 累积 |
| 7 | 豁免累积（`ignore` + 行内） | 无（无复查） | **单调累积** |
| 8 | `gate` 永不收紧 | 无 | 防线单调变松 |
| 9 | `apiUndeclared` 债 | 新流程**有闸** | 不累积 |
| 10 | 预声明 `entry`/`path` 不符 | **有闸**（#5 全仓） | 不累积 |
| 11 | 软挡下拓扑越权 | 无（用户选定） | 累积且不可见 |
| 12–14 | `metadata` 陈旧 / 策略债（降档）/ 归档报告累积 | 无 | 累积 |

**两场景分布差异**：冷启动核心 = 声明先行、实现滞后（#1 / #3 / #9 / #10 全爆）；维护期核心 = 删改残留（#2 / #7 / 陈旧文档）。

**元债务（流程自引入）**：全仓 + all-on ⇒ 每次检查产出大批读数 ⇒ **读数疲劳**。债务不消失，只是不再被看见——比"有闸但不修"更糟。

## 9. 四条时序原则（现状缺陷的一般化）

- **P1 检查点 ⊂ 写权窗口**：窗口外的检查不是检查，是事后判罪
- **P2 检查点位于下游读取点之前**：生成物/漂移在 evaluator 前，契约一致性在 code-review 前
- **P3 冷启动只判自洽与覆盖**：判据面匹配「事实分布」，不匹配「引擎能力」
- **P4 跨 change 的检查只在两端**：initialize（基线）+ archive（可见性）；内容相位不做巡检

**两个设计张力**：
1. 现状把「时点」绑在**相位名**（implement 才有 ArchiCheck），真正判据却是**写权是否还开着** ⇒ 硬闸永远滞后一步
2. 现状把「强度」绑在**人写的 `gate`**（缺省不设防），真正判据却是**资产成熟度** ⇒ 冷启动产出默认裸奔

---

# 第三部 · 设计

## 10. 四条原则 → 26 条规则归位

用户原则：
1. 图结构 / 语法问题**不豁免，无需开关**
2. **有实现无拓扑不进 Err**，无需开关
3. **文档与实现不一致**（设计先行、漂移）设开关，降 Err→Warn
4. **有拓扑无文档**（设计先行、预留架构）设开关，报「节点未激活」Warn

其中「文档」= doc + api 资产；「有拓扑无实现」拆成两支（无资产 / 有资产无实现）。

| 原则 | 判据 | 档位 |
|---|---|---|
| **1** 结构 / 自相矛盾 | 结构诊断 9 · `apiShadowing` · `apiRefMissing` · `apiNestedCrossCrate` · `apiConstructorDeclared` · 生成物 `mismatched` | **恒 Err** |
| **2** 有实现无声明 | ② `undeclaredDependency` · ②ᵃ `undeclaredApi` · `apiUndeclared` · `ambiguousOwner` · 目标未建模 · `unresolved` · 生成物 `orphaned` | **不进 Err** |
| **3** 声明有、实现无 | `apiMissing` · `apiSignatureMismatch` · **① `unfulfilledDeclaration`** · **①ᵃ `unusedDeclaration`** | **元素有代码 → Err；无代码 → Warn「未激活」** |
| **4** 声明有、资产无 | `docMissing` · **`schemaMissing`（新建）** · ④ `pathNotFound` · 生成物 `missing` | **恒 Warn「未激活」** |
| 判不了 | `apiEntryMissing` | 恒 Warn（不进 status） |
| 声明不完整 | `noPath` | 恒 Warn |
| ~~消灭~~ | ~~`apiUnexpected`~~ | 随 `api` 字段退役 |

**两个关键提升**：
- ①/①ᵃ 由「恒 `observations`」升为原则 3 家族 ⇒ **声明了必须兑现**（填掉债务黑洞 #1）
- `schemaMissing` 从**规则真空**新建（`desktop-archi-api` 明写 schema 缺失「零判据」，`schemaInvalid`/`schemaMissing` 不在本期）

**①/①ᵃ 的假阳防线**：取数面是 under-approx，「代码里没有」是缺席证据非反证（宏 / 动态 / glob / 内联限定路径 / 泛型 bound / 间接装配）。**用已有的 `scan.unresolved[]` 作"判不了"信号**——引入方文件命中 ⇒ 降 Warn「不可判」。与 `apiEntryMissing` 报「判不了」同构。

**首错顺序**（保留，理由结构性）：

```
docMissing        原则 4（资产未落盘）
  → apiEntryMissing   判不了
  → apiMissing        原则 3（实现未跟上）
  → apiSignatureMismatch
```

⇒ 优先级由「原则 4 先于原则 3」决定：资产未落盘时不该再报"实现不符"。**保留且非降噪。**

## 11. 绑定轴：元素级事实（不绑相位）

原则 3 的真问题不是"现在哪个相位"，而是「这个元素的代码存在吗」：

```
元素有代码（path 下有源文件）⇒ 能判 ⇒ 违则 Err
元素无代码（新模块 / 预留）  ⇒ 判不了 ⇒ Warn「未激活」
```

**比相位切分更精确**：

```
相位切分：dev-design 一律不跑代码判据 → 既有模块改契约要到 implement 才发现
元素级：  既有模块改契约 → 真 Err（提前发现）；新模块 → 自动 Warn（不假阳）
```

**由此检查点不再分「前段子集 / 后段全集」**：一份判据表通吃，不可判的自动降 Warn ⇒ **架构检查从「相位门禁」退化为「位置无关的幂等快照」**，「挂在哪些相位」只是频率问题。

**两个边界（必须留痕）**：
1. **半个模块假阳**：元素已有一个源文件而代码未写完 ⇒ 被判"有代码"⇒ Err。缓解：检查仅在 executor 完成后跑。
2. **「有代码」的判据** = `path` 下存在至少一个源文件（与扫描面同源，`walk_source_files` + 归属已有）。两条 MUST NOT：
   - **不能用 `entry` 可解析**——契约先行的新模块预声明 `entry` 时生成面会 `Resolved` 而文件不在盘
   - **不包含「能编过」**——编译错由 `StaticCheck` 单独报，两个检查各管一段；把编译状态并入「有代码」会让同一缺陷在两处各报一次，且让 `ArchiCheck` 隐式依赖静态检查的结论

## 12. 写权：拓扑 vs 登记 + 软挡

**结构性洞见：graph 一个文件，两种身份**

```
graph/model/*.toml
├─ 拓扑（真值来自人的决策）        ← proposal
│    element 存在 / kind / 父子层级 / relation 存在+方向+desc / summary / metadata
└─ 登记簿（真值来自代码与契约事实）  ← 谁掌握事实谁写
     path / entry / relation.apis
```

**判据一句话：该字段的值能不能从代码或磁盘事实里读出来？** 能 ⇒ 登记簿，事实确定时写；不能 ⇒ 拓扑，proposal 定稿。

**为什么 dev-design 必须能写 graph（三处耦合）**：

| # | 耦合 | 硬度 | 证据 |
|---|---|---|---|
| ① | `entry` 决定生成物落点 | **真硬，仅目录型根** | `paths::resolve` 生成面：文件型根有兜底；**目录型根四候选全需在盘** ⇒ 新模块 `Absent` ⇒ `render_all` `continue` ⇒ **静默零产出**。而 `ApiGenerate` 步在 dev-design |
| ② | FQN 是 schema 路径根 | **真硬，只能 backtrack** | `models/<FQN 祖先链>/<叶段>.schema.json`；漏建模模块无 FQN ⇒ 无处放 schema |
| ③ | `relation.apis` 取值域 = 代码导出名 | 精度问题 | 与 `ImportFact.names` 同名字空间、逐字符比对 |

① 的深层意义：`2026-11-30` 那次变更（生成面信任 `entry` 声明）**默认「起草相位能写 `entry`」**——当时 proposal 也有写权，矛盾未暴露。

**写权矩阵（最终）**

| | proposal | dev-design / code-analyze | 其余 |
|---|---|---|---|
| 拓扑 | **W** | R | R |
| 登记（`path`/`entry`/`apis`） | W（预测） | **W** | R |
| doc | W（初稿） | **W**（定稿） | R |
| schema + 生成物 | ✗ | **W** | R |
| 代码 | ✗ | W（code-analyze 仅可见性） | — |

doc 也随登记放开：理由真值依赖接触面定稿，否则「先接触面、后理由」被违反。

**软挡（用户选定）**：写工具不拒字段、evaluator 不加判据、检查步不比对 diff，唯一载体是 prompt。
- 先例支撑：通路 B（架构页会话）哲学即「事后 `git diff` 评审 + 手动刷新可见性」，spec 明写「MUST NOT 承诺写盘前拦截」
- 载体不能是共享 preamble（`archi_knowledge` 无相位位、体量锚紧 1831 B / 2031 B）⇒ 分工写进三个 planner md
- **已知代价**：越权零信号。发现点只剩归档「🏛 架构变更」区块（只显示计数、不显示归因）与人工 `git diff`
- 曾考虑、已放弃：写前校验硬挡（复用 schema 写闸插口，可同时盖 `write`/`edit`）· protect allow 通道（需改 deny-only 语义）· D11/CA10 evaluator 判据

## 13. 字段面收缩

```
element  8 → 6    kind / entry / path / doc / summary / metadata     （去 gate、api）
relation 4 → 4    from / to / desc / apis                            （apis 必填、可空数组）
```

**`gate` 退役的理由**：三档定级功能被四条原则完全取代——②/②ᵃ 归原则 2（不进 Err，不需档位）、④ 归原则 4（用开关不用档位）。只剩「`off` 元素文件不进扫描面」一项，那只需二值，且可并入 `config.exclude`。

**`api` 退役的理由**：它承载「这个模块该不该有契约」。退役后规则统一为 **所有元素都期望 doc + schema**：

```
有 schema 且为空 → 明确无接口面（正规形态）
schema 缺        → 原则 4「节点未激活」Warn
schema 在盘违规   → 原则 1 / 原则 3
```

⇒ `apiUnexpected` **消灭**（无 `none` 状态 ⇒ 不可能"声明无接口却有 schema"）；`schemaMissing` 意义统一；「留白 vs 缺失」可分性保住（空 schema vs 没文件）。

**`relation.apis` 必填 + `apis = []` 合法**（反转既有「显式空数组报 `invalidValue`」）：

```
apis = []  语义 = 「本边已声明，尚未有具体使用」← 边级的「未激活」，与原则 4 对称
```

理由：关系已声明但代码零使用时**没有名字可写**，必须允许空。优于「省略」处：键必须在（满足必填）、语义显式（不是忘了写）。既有「显式错形态拒收」先例（`doc = [..]`）针对的是**类型错误**，`apis = []` 是语义正确的空清单。

**必填的代价**：新增 use 未跟上 ⇒ ②ᵃ（原则 2，不进 Err，只是读数）；删/改名未跟上 ⇒ ①ᵃ（原则 3，有代码 ⇒ Err）。⇒ 模型必须紧跟代码名字变化；"多了不拦、少了才拦"使噪音落在软档。

## 14. 开关表：零档位开关

| 维度 | 取值来源 | 人配？ |
|---|---|---|
| 判据语义类别（原则 1–4） | 判据定义 | 否 |
| 元素是否有代码 | `path` 下存在源文件 | 否（机械派生） |
| 定域 | **全仓**（元素面 + 文件面） | 否 |
| 名字级粒度（relation） | `apis` 非空 / `apis = []` | **是**（per-relation，写模型里） |
| 元素对豁免 | `config.ignore` + reason 必填 | **是** |
| 行级豁免 | 行内注释 | **是** |
| 检查挂载位置 / 频率 | 相位表步声明 | **是**（属"跑几次"） |
| 排除面 | 未定 | 是 |

**「一个开关」实为检查点的属性，不是配置项**：`severity` 从常量表变为 `(判据类别, 元素事实)` 的函数。

**全仓定域的连带简化**：`ArchiCheckMode::Incremental` 失效可退役 · `change_edit_set` / vcs 取数接线可撤 · 「变更集取数失败即步失败」失败面消失 · 报告 `mode`/`base`/`changedFiles` 退化常量。性能锚：全量扫描 release p95 ≤ 3 s。

**排除面（暂定保留）**：测试文件默认排除（`**/*.test.*` 等）· 架构域 `config.exclude`（追加非替换）· 豁免两层（`config.ignore` 元素对 + 行内注释，reason 必填）。

---

# 第四部 · 落地

## 15. 定稿快照

**检查排布**（一个幂等检查，全仓、全判据、不可判自动降 Warn；`StepNode` **零新增**）

```
initialize    [Clean → StaticCheck → ArchiCheck → TestExecution]
proposal      —
dev-design    [Executor → ApiGenerate → ArchiCheck → Evaluator]
code-analyze  [Executor → ApiGenerate → ArchiCheck → Evaluator]   （test-only；执行前提见下）
test-design   —
implement     [Executor → StaticCheck → ArchiCheck → Evaluator]
test-gen / test-execution / code-review / acceptance  —
archive       [Preflight → … → Seal → Finalize]
```

**三处新检查步复用 `StepNode::ArchiCheck`** 而非新增变体——它已是「确定性门禁步 + `on_fail` 分派 + 报告落盘」，语义完全一致：
- `StepNode` 经 bincode **按索引编码**，新增变体只能尾部追加（有静默错位风险），复用则归零
- 「合规检查」与「架构-代码检查」的区分**已由报告内容自述**（条目不同），不需要枚举区分
- `on_fail = FeedbackLoop { ARCHI_FEEDBACK_LIMIT }`，与 implement 同源同预算
- 不融入 `ApiGenerate` 的理由：① 生成步不判 `passed`、门禁步判 `passed`（既有纪律刻意分开）；② 两者失败语义不同、反馈边各自独立计数；③ 架构检查要落 `reports/archi/<timestamp>.json`，生成步不落报告

**其余裁决**

| 项 | 定 |
|---|---|
| 存量债 | **不设机制**，桌面端更新后人工清理（不做基线快照、不做 ratchet 开关）⇒ 首日即红，需知情 |
| 排除面 | **零改动**（测试文件默认排除 + `config.exclude` + 豁免两层） |
| `schemaInvalid` | **停摆**（`ApiError`，非 finding）⇒ 检查步直接 `Err`，与写闸「坏文本零落盘」同源 |
| `observations` | **移除字段**（①/①ᵃ 迁入原则 3 后空置）⇒ 删报告字段、删词汇对拍中的观察项组 |
| 建域型 change | **不加 `workflow_type` 第三值**，由架构会话承担 |

**建域型的连带关系（须写进 spec）**：架构会话是 `source = "archi"`、不受 change 流程约束，但它调的是**同一个** `drift::check` ⇒ ①/①ᵃ 在那里同样按「元素有代码 ⇒ Err」报。差别只在架构会话的 `archi_preclose` 自检是 **fail-open 三面**（出 `archi_preclose_skipped` notice、不改 `TurnDone` subtype、不可阻断收敛）。⇒ 「由架构 agent 处理」= **不阻断流程**，**不**= 那些声明不算债。这层关系必须明写，否则将来会有人问「为什么架构会话能过而 implement 会拦」。

**`code-analyze` 的执行前提（本轮回合定稿）**

```
前提：待分析模块的实现已就位（path 下有源文件、能通过既有测试）
前提不成立 ⇒ 不进入分析，按缺陷类型 backtrack 或 stop
相位内   ⇒ 只逆测绘 + 维护契约，代码改动仍限「可见性例外」
```

⇒ 原则 3 在既有代码上真 Err 时，Err 指向的是「**实现还没到位**」而非相位内缺陷 ⇒ 该相位**不需要改实现权**，只需在前提不成立时停下来。与 `implementation-generator` 的「两条出路」同形，方向相反。

**概念变化**

| 旧概念 | 新状态 |
|---|---|
| `gate` 三档 | 退役 |
| `api` 二值 | 退役 |
| `enabled` 总开关 | 消灭 |
| 纳管子集（`declared ∧ schema 在盘`） | 消灭 |
| `ArchiCheckMode` | 退役（全仓定域） |
| `change_edit_set` 取数 | 撤 |
| `apis` 省略语义 | 消失；`apis = []` 由拒收改为合法 |
| `observations` 桶 | 移除（迁移后空置） |

**删除清单**

1. `gate` / `api` 两字段及 `GateTier::ALL` / `ApiStatus::ALL` 与词汇对拍
2. `apiUnexpected` 判据与 `category = entry` 分支的一半
3. `enabled` 判据 + `api::gating_findings` 纳管子集
4. `ArchiCheckMode` / 增量报告字段 / `change_edit_set` 接线
5. 「前段子集 / 后段全集」判据切分概念
6. `observations` 报告字段及其词汇组
7. dev-design 的拓扑写权 + proposal 的 schema/生成物写权
8. 「先拓扑→后接触面→最后理由」单相位顺序（改跨相位：拓扑@proposal → 接触面@dev-design → 理由@dev-design）

**回滚语义：由缺陷类型决定**

- 缺元素 / 缺边 / `kind` 错 ⇒ 回 **proposal**（拓扑）
- `entry` / `path` / `apis` / schema / doc 错 ⇒ 回 **dev-design / code-analyze**（登记）

现有 `backtrack_options` 白名单已带相位描述与产物清单 ⇒ **机制不改**，只需在决策 prompt 写清该分工。

## 16. 遗留

| # | 项 | 状态 |
|---|---|---|
| 1 | 「半个模块」假阳 | **已接受**（已知代价，写 change 时留痕即可） |
| 2 | 知识骨架改写成跨相位表述 | **已同意**，体量锚 1831 / 2031 B 随改写同批重测调整（门限可变，MUST NOT 靠抬锚恢复语法教学） |
| 3 | `code-analyze` 与「禁止改实现」的潜在打架 | **已消解**：改为执行前提（实现已就位），前提不成立即停，不扩写权 |
| 4 | 存量债清理节奏 | 用户自行处理，不在本期设计面 |

## 17. 已放弃方案（一行一条 + 理由）

| 方案 | 为何放弃 |
|---|---|
| 路线 A / B / C（对齐 / 收口契约作者 / 补可观测） | 逐个打补丁，未解决「判据成立性」根因 |
| 检查点分「前段子集（无代码事实）/ 后段全集」 | 元素级事实绑定更精确；相位切分只是它的一个相位实例 |
| M1 事实面声明 / M2 `mode` 第三值 / M3 拆判据两值 | 元素级绑定取代三者的共同目标（表达"判不了"） |
| 写前校验硬挡（复用 schema 写闸插口） | 用户选定软挡；硬挡成本中等但引入「工具拒、`edit` 绕过」怪状态 |
| protect allow 通道（写权开关硬挡） | 需改 `ProtectRules` 的 deny-only 语义，架构级改动 |
| evaluator 判据 D11 / CA10（拓扑未被本相位改动） | 用户改选「仅软提示」，不加检查 |
| 检查步输出拓扑变更清单（读数不判定） | 用户：本方案先不考虑 diff |
| `gate` 降为二值 / 改语义为「设计先行窗口」 | 四原则后无定级需求，整体退役更彻底 |
| relation 加 `gate` 字段 | `apis` 非空 / `apis = []` 已是 per-relation 粒度开关 |
| `observations` 恒留 ①/①ᵃ | 「声明了必须兑现」使其升为原则 3 |

---

## 18. 关键证据索引

| 主题 | 位置 |
|---|---|
| 三份资产分工 | `desktop-archi-api` 首页表 |
| 生成入口解析两面 | `crates/core/archi/src/api/paths.rs::generation_entry` / `resolve` |
| 契约十判据与档位 | `desktop-archi-api-check`「判据级档位与元素 gate 解耦」 |
| 漂移三类与定级 | `desktop-archi-drift:102-135` |
| 结构诊断九类 | `desktop-archi-model:196-215` |
| 相位锁与锁面 | `desktop-write-protection`「会话级写入禁区」 |
| 注入矩阵 | `desktop-archi-agent`「archi 工具面注入与 (phase, role) 矩阵」 |
| 步序列单源 | `crates/core/workflow/src/write/phase_table.rs` |
| 写权判定 | `crates/infra/agent/src/compose.rs::model_write_lock` |
| 接口写闸先例 | `desktop-agent-execution`「`write`/`edit` 的接口定义写闸」 |
