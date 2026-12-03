# 提案: element-root-uniqueness

> **变更**: element-root-uniqueness（explore 标题「元素根唯一：写面提示 / 生成前置 Err / 漂移升档」）
> **日期**: 2026-12-02
> **状态**: draft
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是两条成因与实测读数、§2–§3 是判据面与落点论证、§4–§7 是 B / D / C / `FixScope` 的设计、§8–§13 是范围与验收、§14 是旧说法索引）
> **性质**: **一个判据、三个反馈时刻一次交付**——`duplicate_root`（元素根唯一）落进写面提示 / 生成前置闸 / 门禁档位表三处；连带把「反馈文本按哪个对象给落点」从按桶取段改成按判据类别派生（`FixScope`）。改动面 = `archi` 判定域四处 + `infra/archi` 反馈装配一处 + 八本 spec delta（其中两本走**整段拷贝**：`desktop-phase-prompts` 承载写权矩阵的换面、`desktop-archi-model` 承载「五条 → 六条」），零 DTO / 零绑定 / 零生成物 / 零模型数据。
> **不含（本提案的范围收口）**：① 反馈边拉起行为的端到端演练——只由 `failed(vec![…])` 分支的单测背书（explore §12 要求的声明）；② 在**根唯一判据**里判成因 2（目录型根与同主干文件型元素共存）——那是不同量纲的重合、归归属面，`Owner::Ambiguous` / `FileTreeMark::ambiguous` 逐字保留（它的**档位**随 ⑤ 整类升档，见 §四）；③ 前缀嵌套的判定；④ 写权矩阵的代码化；⑤ 把闸下沉到 `elements_of` 或 `render_all`。

---

## 问题

### 一 · 同一条 `path` 被两个元素声明，今天没有任何一个时刻说得出来

三个可观测时刻全部沉默，或者只说半句：

| 时刻 | 今天的行为 |
|---|---|
| 写模型（`archi_element` upsert） | 零提示——`upsert_warnings` 的五条判据全是单元素事实（`path` 是否为空、是否在盘、派生资产是否在盘），跨元素的根冲突读不到 |
| 生成（`workspace_render` → `.i.*`） | 静默零产出（下面第二节） |
| 门禁（`ArchiCheck`） | 只一条 `ambiguousOwner` 且是 `warn` 档——不进 `passed`，反馈文本还把它归到「拓扑类」指路 |

### 二 · 真实后果不是覆盖，是「双双失明」

曾设想的「产出两个同路径生成物、后者覆盖前者」**验证后不成立**。同 `path` + 同约定入口 ⇒ 入口候选集相同 ⇒ 双方互相判 `EntryState::Invalid(Duplicated)` ⇒ `render_all` 对双方都跳过 ⇒ **零 `.i.*`、零生成物**，报告里只多两条 `apiEntryMissing`（`warn`，不阻断）。契约面看起来在，编译期却看不到任何一个导出——比冲突更隐蔽。

### 三 · 归属面已经全量，一次笔误就是 N 条

`ambiguousOwner` 在扫描循环里**逐文件** push（不走元素对聚合）。`gate = off` 不再排除归属之后（`archi-assets-phase-responsibility` 的落地），一个重复根会把它覆盖的所有源文件都变成一条：一次模型笔误即 N 条，升档后就是 N 条 `errors`——反馈文本按条目渲染会冲破 `MAX_REPORT_CHARS`。⇒ 升档必须与条目聚合同批。

### 四 · 处置指路今天已经在指错地方

`fix_hint` 的取段判据是**按桶**：拓扑段 ⟺ `errors` 或 `warnings` 非空；登记段 ⟺ `apiFindings` 非空。于是只含 `pathNotFound`（`warn`、`path` 是登记簿字段）的报告只出拓扑段，把「改 `path`」指成「回 proposal 补拓扑声明」；`noPath` / `undeclaredApi` 同病。`ambiguousOwner` 升档只是**再添一例**：它同样落在登记段（处置就是改其中一侧的 `path`），而按桶会被指去拓扑。而 `desktop-archi-gate` 的字面要求本来就是「按报告里出现的判据类别给不同落点」——是**实现比 spec 保守**，不是 spec 允许含糊。

### 五 · 本仓零存量红，所以可以零迁移落地

实测（`graph/model/*.toml`）：54 元素 / 127 关系、48 条 `path` 数组、**52 条 `path` 串**（33 目录型 + 19 文件型）、归一后**重复根 0 处**。多 `path` 是存量常态（`Desktop.Shell` 五条），判据因此必须逐条入表且同元素内部重复不得误报。

### 六 · 一句话结论

**问题不是「缺一条判据」，而是「这条判据的三个反馈时刻各自沉默半句」**：写面缺跨元素视野、生成面把冲突折成零产出、门禁面把自相矛盾降成提示并指错落点。三者共用同一个判据，反馈强度按「此刻能不能改模型」递增。

---

## 提案

### 一 · 判据单点：`duplicate_root`

```rust
// api/paths.rs（pub(crate)，不计入公共 API——先例：is_rust_keyword）
pub(crate) struct RootConflict { pub path: String, pub fqns: Vec<String> }

pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict>
where I: IntoIterator<Item = (&'a str, &'a [String])>
```

- **入参泛化到「FQN + `path` 列表」的迭代器**：生成面持 DTO 元素表、写面持 parser 的 `Model`，两处各自投影一行即得——MUST NOT 为写面另建一份元素表（那正是「第二套模型」）。归一复用 `checked_root`（其内即 `normalize_root`）：`\` → `/`、剥 `./`、去尾 `/`，**只此一份**。
- **归组**：`root → BTreeSet<fqn>`，收集 `len >= 2` 的项，按 `path` 字典序。

六条口径（每条一个反例用例）：

| 口径 | 决定 | 理据 |
|---|---|---|
| 非法形态（`checked_root` 为 `None`） | **跳过** | 派生不出入口 ⇒ 既不产生成物也不产歧义，报它超射程 |
| 同元素重复声明同一条 `path` | **不报** | `OwnerIndex` 按 FQN 去重 ⇒ 不产 `Ambiguous`；报它零收益 |
| 前缀嵌套（`a/` 与 `a/b/`） | **不报** | 合法父子形态，最长前缀本就能裁决 |
| 同 `path` 但两元素声明**不同** `entry` | **仍报** | 归属坏了 design / test-design 就判不出模块，该拦（生成面侥幸能跑不是理由） |
| 三种写法（`./x/` / `x\` / `x`） | **归一后同根即报** | 与归属面 / 文件树同源归一 |
| 目录型根与文件型根主干重合 | **不报**（成因 2） | 不同量纲，属归属面的 `Ambiguous`，不在根唯一面 |

### 二 · 写面提示（B）

`upsert_warnings` 多收一个 `&Model`（调用方 `plan_element_upsert` 已装载，**零额外读盘**），第 6 条判据：

| 条件 | kind（既有词） | severity | message 尾句 |
|---|---|---|---|
| 本元素 `path` 与另一元素归一后同根 | `ArchiDriftKind::AmbiguousOwner` | `warn` | 两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；改模型，不要改实现 |

- **零新词表**：`kind` 取 `as_str()`、`severity` 复用既有档位词；诱发面归入既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）⇒ 只改 `summary` / `metadata` / `doc` / `api` 恒不产本条。
- **写面只提示不阻断是设计选择**：同一个 `kind` 在报告面是 `error`、写面是 `warn`，两侧独立产出、互不引用。`edit/warnings.rs` 里「drift 侧两值恒落 warnings 桶 ⇒ 恒 `warn`」的本地注释因此成假话，必须同批改写为设计选择（否则下一个人会按注释把报告档位也压回 `warn`）。
- **不碰纯文本层**：`apply_element_spec` 与 `archi_tool.rs` 零改动（跨文件冲突不是文本层的事）。

### 三 · 生成前置闸（D）

```
workspace_render(root)                     ← 全仓唯一批入口
  ├─ elements_of(root)?                    ← 既有：结构诊断 fail-closed
  ├─ paths::duplicate_root(..)?            ← 新增：根唯一闸（零生成物落盘）
  ├─ load_contracts(root, &elements)?      ← 闸过之后才读 schema
  └─ render_all(root, &snapshot)           ← 仍是纯函数
```

- **覆盖四条消费路径**（都经 `workspace_render`）：`archi_generate` 工具 / ApiGenerate 步 / `api::artifact_check`（→ `archi_api check` 两处消费）/ 命令层生成。
- **故意不进闸**：`bootstrap`（起草契约不需要生成物）、`api_ref` / `api_ref_of`（投影不 `Err`）。
- **错误面零新变体**：复用 `ApiError::Element(String)`，doc 补一句「元素表不可得（模型结构性错 ∨ 元素根重复）」。文案形状对齐既有诊断清单：首行「元素根重复（共 N 处）：」、逐处「`<path>` 由 `A` / `B` 同时声明」、末行给处置出口。不截断（重复根罕见，且口径已保证「同元素多 `path`」不误报）。

### 四 · 门禁升档与条目聚合（C）

- **档位表改一行**：`drift_severity` 里 `AmbiguousOwner` 由 P2（有实现无声明）改 **P1（结构 / 自相矛盾）**。论证换措辞：重复 `path` 是**两个元素对同一条根各自声称真值**——模型自相矛盾，与代码无关；而 P2 的定义是「代码有、声明无」，重复根里两个元素都声明了。
- **整类升档，不识别成因**：`ambiguousOwner` 的两条成因（重复 `path` / 目录型根与同主干文件型根共存）**同档**。理由两条：识别成因需要在归属面或定级面加特判，那是第二份判定；而两条的处置出口本就一致（改一侧根，或给元素显式声明 `entry`）。后果如实记账——本仓 0 例，别的仓若构造出成因 2 会从 `warn` 变 `error`（见 R-16）。
- **落桶改一处**：`drift/mod.rs` 的 `outcome.findings` 从「整体 `clone()` 进 `warnings`」改为逐条按 `drift_severity(kind, false)` 走既有 `push_by_tier`（`AmbiguousOwner` 是类别定档，元素事实位不参与）。`passed` 判据、`status` 推导序、词汇表长度全部零改动。
- **聚合同批（落点在 `scan/mod.rs`，不在判定面）**：`ambiguousOwner` 按**候选集**聚合成一条，`occurrences` 承载命中文件。聚合点在事实产生处（候选 FQN 只在 `scan` 的归属循环里）；判定面只做「分类别 → 档位 → 桶」，不去解析人读 `message` 字符串——那是第二份判据。

### 五 · 处置指路：`FixScope`（本变更的连带义务）

按桶取段的旧做法无法区分 `unfulfilledDeclaration`（`relation` 是拓扑）与 `unusedDeclaration`（`apis` 是登记）这类对偶，也无法给 `ambiguousOwner` 正确的落点。改法是把「写权矩阵的那根轴」与「提示的那根轴」钉在同一份对象清单上：

```
FixScope（封闭九值，进程内，零 serde / 零 specta / 零 bindings / 零报告键）
  Topology: ElementExists · Kind · Hierarchy · Relation
  Registry: RelationApis · Path · Entry · Schema · Doc
        │
        ├─ layer() —— 唯一派生点（判据句与知识骨架同一句：值能否从代码或磁盘事实读出）
        ├─ 写权矩阵（prose，不代码化；两列的判据对象名 MUST ⊆ FixScope 名字集）
        └─ FIX_HINT（仍一个常量两段；由 kind → scope → layer 取段）
```

18 行映射（每行有 `kind` 自身 doc 作客观依据，全表见 delta）：

| `ArchiDriftKind`（七值） | scope | `ArchiApiFindingKind`（十一值） | scope |
|---|---|---|---|
| `undeclaredDependency` / `unfulfilledDeclaration` | `Relation` | `apiEntryMissing` | `Entry` |
| `unusedDeclaration` / `undeclaredApi` | `RelationApis` | `apiMissing` / `apiUndeclared` / `apiSignatureMismatch` / `apiUnexpected` / `apiShadowing` / `apiRefMissing` / `apiConstructorDeclared` / `schemaMissing` | `Schema` |
| `pathNotFound` / `noPath` / **`ambiguousOwner`** | `Path` | `apiNestedCrossCrate` | `Hierarchy` |
| — | — | `docMissing` | `Doc` |

- **两处按字段归属定档、不按桶**：`unfulfilledDeclaration`（关系存在、代码没有 ⇒ 拓扑）与 `unusedDeclaration`（`apis` 名字没出现 ⇒ 登记）是 P3 对偶却分属两段；`ambiguousOwner → Path → Registry` 与登记段原文「改登记字段或补资产（本相位可写）」逐字吻合。
- **刻意不收进九值**：`desc` / `summary` / `metadata` 是自由文本、当前**零判据**（无任何 `kind` 因它们产出）。为「凑齐矩阵」塞进枚举会让读者以为它们能诱发报告条目；故它们是「计入矩阵、不计入判据对象名」的一类，矩阵里 MUST 带零判据括注。
- **矩阵与枚举的对拍是机械的，且矩阵文本 MUST 由 delta 携带**：矩阵两列的**判据对象名** MUST ⊆ 九值且并集**恰**九值。矩阵本体是 prose（不代码化），但它的更正文本 MUST 落在 `desktop-phase-prompts` 的 **MODIFIED 块**内——旧矩阵只有七项判据对象（拓扑列错收 `desc` / `summary` / `metadata`、登记列缺 `schema` / `doc`），只加约束而不携带矩阵会让 SpecSync 后旧矩阵与新约束并存、当场自相矛盾（见 §六 末条）。
- **形态**：`FixScope { as_str, ALL }` / `FixTarget { Topology, Registry } { as_str, ALL }` / `layer()` / `drift_fix_scope(kind)` / `api_fix_scope(kind)`——与 `severity` / `drift_severity` 同形，落 `drift/report.rs`。`FIX_HINT` 仍一个常量两行，由 `fix_hint` 收集 `errors` ∪ `warnings` ∪ `api_findings` 的 `layer()` 集合取段；结构错单列时两句皆不出现（既有形态保留）。

### 六 · 与 explore 的四处偏离

| # | explore | 本提案 | 理由 |
|---|---|---|---|
| 一 | §6.3 / §8.1：`ambiguousOwner` 聚合落 `drift/mod.rs` | **落 `scan/mod.rs`**（归属循环内按候选集聚组，循环结束逐组 push）；`drift/mod.rs` 只做 `push_by_tier` | 候选 FQN 只在 `scan` 手里。判定面要聚合只能解析人读 `message` 串，那是「读第二套事实」，与本仓「判定不重算事实」的纪律相悖。代价：`scan/mod.rs` 进改动集（explore 清单里没有它） |
| 二 | §7.5：骨架 `:7` 的字段清单与 `FixScope` 名字集「一致」 | **可指对应，不是集合相等**：七个字段族一一对应 + 两个资产族（`Schema` / `Doc`）在骨架「三资产分工」段可指认；骨架多出的 `desc` / `summary` / `metadata` 三个自由文本字段 MUST 被明写为「零判据对象、不入枚举」 | 集合相等做不到——骨架列的是**字段**，而 `schema` / `doc` 是**资产**，`desc` / `summary` / `metadata` 是无判据字段。硬写相等会让测试断言一个假事实 |
| 三 | §4.1：`scan/owner.rs` 的 `normalize` 提 `pub(crate)` 供判据复用 | **不采纳**：判据在 `api/paths.rs` 内经 `checked_root`（其内即 `normalize_root`）归一并直接消费 | 提 `pub(crate)` 只是多开第二处可被误用的 trim 入口，判据侧并不需要它。零改动即零误用面 |
| 四 | §7.2 的枚举排布把 `RelationApis` 放进 `Topology` | **`RelationApis` 归 `Registry`**：`Topology` 四项（`ElementExists` / `Kind` / `Hierarchy` / `Relation`）、`Registry` 五项（`RelationApis` / `Path` / `Entry` / `Schema` / `Doc`） | §7.2 的排布与 §7.3 的映射表自相矛盾（§7.3 明写 `RelationApis → Registry`），也与基线写权矩阵矛盾——`relation.apis` 是**登记簿字段**（`desktop-phase-prompts:95`）。`apis` 的处置是改名字（登记面）；并进 `Relation` 会让 `undeclaredApi` 误判成拓扑 |

另有两处落点收窄（同属偏离，但只影响 spec 编辑成本）：

- **`desktop-archi-api` 用 ADDED 而非 MODIFIED**：把「元素根唯一」作为独立 requirement 登记（与「生成物落点与入口查找」并列，并在正文点名它是入口跨元素唯一的**存储层前提**）。理由：那条 requirement 一百二十余行，为两句话整段拷贝会把 diff 的噪声盖过信号。
- **`desktop-phase-prompts` 用 MODIFIED 而非 ADDED**（与上一处收窄相反，理由也相反）：写权矩阵的原文**就在基线该 requirement 的正文里**（`:95` 的「判据一句话」），且旧矩阵与本文档要求它满足的「九值并集 + 三项零判据括注」直接冲突（旧矩阵的判据对象只有七项：拓扑列把 `desc` / `summary` / `metadata` 当判据对象、登记列缺 `schema` / `doc`）。若只 ADDED 一条约束、不在 delta 里携带矩阵本身，SpecSync 后基线旧矩阵会与新约束并存、当场自相矛盾 ⇒ MUST 整段拷贝（含 16 条既有 scenario 与 4 条新增 scenario），只换矩阵与其紧邻约束。旧矩阵同时与角色 md 自身矛盾：`proposal-planner.md:38` 已把「接口定义缺失、文档缺失」归**下游登记面**，而旧矩阵的登记列没有这两份资产。（另记：该 requirement 内「SHALL 指示五件事」实列六条，属 baseline 计数错配，整段拷贝时逐字保留、本变更不修。）

### 七 · 实施顺序（两条硬约束）

```text
1  api/paths.rs        duplicate_root + 六例单测                 （纯函数，零依赖）
2  api/render.rs       前置闸 + render_test                      （D 到位）
3  drift/report.rs     AmbiguousOwner P2→P1；FixScope / FixTarget / 两个 *_fix_scope
4  scan/mod.rs         ambiguousOwner 按候选集聚合
5  drift/mod.rs        findings 走 push_by_tier                  （C 到位）
6  edit/warnings.rs    + model 参数 + 第 6 条 + 档位分叉注释      （B 到位）
7  edit/mod.rs         :466 实参 + 38 处测试引用补 model（36 个调用点 + 2 处签名锚）
8  infra/archi/runner  fix_hint 换判据 + FIX_HINT 括注对齐        （§五 到位）
9  api/mod.rs          ApiError::Element 的 doc 补一句
10 spec delta 八本 + 两份模块文档初稿
11 package.json patch；bindings / 生成物 / 模型零变化
```

约束：③ 必须早于 ⑧（`fix_hint` 消费 `FixScope`）；⑥ 必须晚于 ③（写面的档位注释要引用新的分叉事实）。

---

## 能力

### 新增能力

无。三个反馈时刻分别归既有能力：判据定义归 `desktop-archi-api`（根唯一与入口解析同域）、写面与档位归 `desktop-archi-drift` / `desktop-archi-model`、门禁与提示取段归 `desktop-archi-gate`、工具与步归 `desktop-archi-agent` / `desktop-change-orchestration`。拆出新能力会把同一份判据清单变成两份持有者。

### 修改的能力（八项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-api` | **ADDED ×1** | 新增「元素根唯一（生成前置闸）」：`duplicate_root` 的六条口径、`workspace_render` 的闸位（`elements_of` 之后、`load_contracts` 之前）、`ApiError::Element` 零新变体、四条消费路径、故意不进闸的三处、`bootstrap` 不受影响；`paths.rs` 增量按 `is_rust_keyword` 先例登记为 `pub(crate)`、不计入公共 API |
| `desktop-archi-drift` | **MODIFIED ×3** | ①「文件归属与两套解析器一套归属逻辑」：归属不确定的出口从「记 `ambiguousOwner` warning」改为「记 `ambiguousOwner`（P1，进 `errors`）+ 按候选集聚合」，反向 scenario 反转并补聚合用例；顺手修一处已被「前置机制」条取代的 `gate = off` 归属句（同 requirement 内自相矛盾）；②「三类漂移与定级只看引入方」：`ambiguousOwner` 由 P2 改 P1（自相矛盾，与代码无关；**两条成因同档、判据不识别成因**），并在判据表旁补「处置层派生单点」一句；③「报告结构与 status 五值」：`errors` 段成员换面（`ambiguousOwner` 入 `errors`）、`occurrences` 聚合口径补「无元素对条目」、`FixScope` / `FixTarget` 登记为**进程内派生态**（与私有 `Principle` / `tier` 同类，不进线面、不进三组封闭词汇） |
| `desktop-archi-gate` | **MODIFIED ×1** | 「ArchiCheck 步结论语义与反馈边」：`error` 档成员补「P1 的 `ambiguousOwner`」；处置提示的取舍由**按桶**改为**按 `fix_scope(kind).layer()`**（两句字面量、单常量、装配点、有界性逐字保留）；scenario 补「只含 `pathNotFound` ⇒ 只出登记段」与「只有 `ambiguousOwner` ⇒ 只出登记段」两例，以及既有「仅结构错 ⇒ 两句皆无」 |
| `desktop-archi-model` | **REMOVED ×1 + ADDED ×1** | 写面反馈判据「五条」→「六条」（标题含计数，按既有先例用 REMOVED 附 Reason / Migration + ADDED 新标题整段）：新增跨元素根冲突一条（`ambiguousOwner` / `warn` / 由 `path` 诱发）；`upsert_warnings` 收 `&Model`（零额外读盘，MUST NOT 读 parser 之外的第二套模型）；降噪不变式与「两侧独立产出」纪律逐字保留并补一句档位分叉（写面 `warn`、报告 `error` 是设计选择） |
| `desktop-archi-agent` | **MODIFIED ×2** | ①「archi_generate 生成物工具」：`is_error` 的坏模型一支点名「元素根重复」，scenario 补一例（含「双双失明」症状，值得留一例戒）；②「写工具的响应体与错误面契约」：`warnings` 的判据集由五种扩为六种，并明写写面 `warn` 与报告 `error` 的分叉（`kind` / `severity` 仍不在工具面裁剪或重定档） |
| `desktop-change-orchestration` | **MODIFIED ×1** | 「ApiGenerate 步接线与确定性生成」：`diagnostics` 非空的成因由「写闸拒收 / IO 失败」扩为「∨ 元素根重复（渲染前置闸 `Err`）」，并明写它的处置是「改模型」而非「改契约」 |
| `desktop-phase-prompts` | **MODIFIED ×1** | 「桌面端特性适配（迁移是改写非搬运）」**整段拷贝**（16 条既有 scenario 逐字保留 + 4 条新增），只换其「模型写面按相位分流」段内的**写权矩阵**：两列表（拓扑四项 `elementExists` / `kind` / `hierarchy` / `relation`；登记五项 `path` / `entry` / `relationApis` / `schema` / `doc`），两列**判据对象名的并集恰九值**；`desc` / `summary` / `metadata` 留在拓扑列但标为**零判据对象、不入 `FixScope`**；两份契约资产（接口定义 / 模块文档）补进登记列。同批加三条约束：判据对象名 MUST ⊆ `FixScope` 名字集、矩阵 MUST NOT 表达相位、三层锚点环闭合（矩阵 → planner md 与骨架 → `FixScope` → `FIX_HINT`）。**角色 md 14 份字节零变化** |
| `desktop-archi-file-tree` | **MODIFIED ×2** | ①「归属标记封闭五值词表」：`ambiguous` 的两条来源校正为「同一归一路径被多元素声明」+「跨候选不同量纲等长（目录型根与文件型根的去扩展名形态重合，只在 `.i.<ext>` 生成物上可达）」；②「归属判定与判定单源」：同一句校正的连带表述，并把不存在的「同长不同前缀」scenario 改写为生成物候选并集上的「跨候选不同量纲等长」。**零行为变化**（词表、优先级、判据顺序逐字保留） |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-api-check` | 四原则表只列**契约**判据；`ambiguousOwner` 是漂移条目，其档位语料单点归 `desktop-archi-drift`。本变更零契约判据增删 |
| `desktop-workflow-write-face` | 相位表**零步数变化**：无新步、无 `on_fail` 变化，`StepNode` 词汇冻结 |
| `desktop-archi-contract-panel` | `artifact_check` 的 `Err` 面已由 `api` 能力管；面板零第二份判据，MUST NOT 在此重复登记 |
| `desktop-write-protection` / `desktop-ipc-type-bindings` / `repo-archi-model` | 零 DTO 字段增删 ⇒ 绑定零变化；零模型字节改动（54 / 127 与 52 条 `path` 逐字不动） |
| `desktop-archi-canvas` / `desktop-archi-chat` | 边标记 / 会话零改动；文件树的**呈现面**同样零改动（徽章文案与交互不动）——`desktop-archi-file-tree` 的 spec delta 只校归属来源的措辞与一条 scenario 的构造，五值词表、优先级与呈现面逐字不变（见上表 MODIFIED 行） |

---

## 变更范围

> **权威清单（AC-12 的唯一判据）**：下列四张表构成本变更的完整改动集。`git status --porcelain` 超出本清单 + 本 change 目录即为误改；清单内的每一行都 MUST 有对应改动（零 diff 行需在实现期说明）。

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs` | 新增 `pub(crate) struct RootConflict` 与 `pub(crate) fn duplicate_root`（入参泛化到 `(&str, &[String])` 迭代器；归一复用 `checked_root`，禁止第二份 trim）；`is_rust_keyword` 式登记，不计入公共 API |
| `.../archi/src/api/render.rs` | `workspace_render` 在 `elements_of` 之后、`load_contracts` 之前插根唯一闸：冲突非空 ⇒ `Err(ApiError::Element(文案))`，零生成物、零 schema 读盘；模块文档头「fail-closed 来自 `elements_of`」改为两处 |
| `.../archi/src/api/mod.rs` | `ApiError::Element` 的 doc 补「∨ 元素根重复」——**零新变体**（`:63` 的「不新增第四变体」不动） |
| `.../archi/src/drift/report.rs` | `drift_severity` 的 `AmbiguousOwner` 由 `ImplementationUndeclared` 改 `Contradiction`（P2 → P1）；新增 `FixScope`（九值 + `ALL` + `as_str`）、`FixTarget`（二值 + `ALL` + `as_str`）、`FixScope::layer()`、`drift_fix_scope(ArchiDriftKind)`、`api_fix_scope(ArchiApiFindingKind)`——全部进程内，零 `Serialize` / 零 `specta::Type` / 零报告键 |
| `.../archi/src/drift/mod.rs` | `outcome.findings` 不再整体入 `warnings`：逐条按 `report::drift_severity(entry.kind, false)` 走既有 `push_by_tier`；`derive_status` / `passed` / 词汇长度零改动 |
| `.../archi/src/scan/mod.rs` | `ambiguousOwner` 在归属循环内按**候选集**聚组，循环结束逐组 push 一条（`occurrences` 承载命中文件，不截断）；`unmatchedFiles[]` 逐文件留痕逐字不变 |
| `.../archi/src/edit/warnings.rs` | `upsert_warnings` 增 `model: &Model` 参数（调用方已装载，零额外读盘）；新增第 6 条判据（跨元素根冲突 ⇒ `AmbiguousOwner` / `warn`），归入既有 `path_induced`；文档头「五条」→「六条」；本地 `drift_severity()` 的注释由「drift 侧恒 warn」改写为「写面只提示不阻断是设计选择」 |
| `.../archi/src/edit/mod.rs` | `:466` 的调用实参加 `model`（`plan_element_upsert` 已持 `model`，零新读盘）；其余零改动 |
| `.../crates/infra/archi/src/runner.rs` | `fix_hint` 的取段判据由「按桶」改为「收集 `errors` ∪ `warnings` ∪ `api_findings` 的 `fix_scope(kind).layer()` 集合，固定序取段」；`FIX_HINT` 仍**一个常量两段**、两句字面量各恰一处；`compose_text` 的有界装配逐字保留 |
| `packages/desktop/package.json` | `version` +1 patch（`tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |

### 测试文件

| 文件 | 用例 |
|---|---|
| `.../archi/src/api/paths_test.rs` | `duplicate_root` 六例逐条：两元素同根（FQN 字典序）/ 多 `path` 元素逐条入表 / 同元素重复声明同根不报 / 空 `path`（容器）跳过 / 三写法归一后同根 / 非法形态跳过；外加「前缀嵌套不报」与「同根不同 `entry` 仍报」 |
| `.../archi/src/api/render_test.rs` | `workspace_render` 重复根即 `Err(ApiError::Element)`：文案含「元素根重复（共」+ 两侧 FQN + `path`；**零生成物落盘 + 前后字节与 `mtime` 快照相等**；边界：单元素多 `path`（`Desktop.Shell` 五条形）不 `Err`；既有「结构诊断非空即 `Err`」与「坏模型零写盘」逐字保留 |
| `.../archi/src/drift/report_test.rs` | `ambiguousOwner` 进 `errors`、`passed = false`（反向：`drift_severity(AmbiguousOwner, _)` 恒 `Error`，与元素事实无关）；`FixScope::ALL` 恰九值、`FixTarget::ALL` 恰二值、`layer()` 四 / 五分组逐值；`drift_fix_scope` ×7 与 `api_fix_scope` ×11 逐行对表；`FixScope` / `FixTarget` 零 serde / 零报告键（反向断言） |
| `.../archi/src/drift/mod_test.rs` | findings 分桶：`AmbiguousOwner` 落 `errors`、`status = errors`；`derive_status` / `passed` 三合取 / 既有五值推导语料逐字保留 |
| `.../archi/src/scan/mod_test.rs` | 聚合：N 个文件同时命中同一候选集 ⇒ 条目数 **1**、`occurrences` 长度 N、`unmatchedFiles[]` 长度 N（事实面不聚合）；两个不同候选集 ⇒ 两条 |
| `.../archi/src/edit/warnings_test.rs` | 第 6 条四例：命中产一条 `ambiguousOwner` / 无冲突零条 / 只改 `summary` 不诱发 / 多 `path` 元素自身不误报；**36 处引用各补 `model` 实参**（35 个调用点 + 1 处单一定义断言）；既有五条判据与降噪不变式逐字保留 |
| `.../archi/src/edit/mod_test.rs` | 2 处调用点补 `model` 实参（写面走通用例的 `warnings` 集合按新判据复核） |
| `.../crates/infra/archi/src/runner_test.rs` | 取段四态：① 只 `pathNotFound` ⇒ **只登记段**（今天会红，缺陷证据）② 只 `undeclaredDependency` ⇒ 只拓扑段 ③ 只有 `ambiguousOwner` ⇒ 只登记段 ④ 混合 ⇒ 各一次；仅结构错 ⇒ 两句皆无；`FIX_HINT` 单源锚（一个常量、两句各恰一处）与有界性逐字保留 |
| `.../crates/infra/agent/src/archi_knowledge_test.rs` | 骨架字段清单与 `FixScope` 的**可指对应**：七个字段族逐对断言 + `Schema` / `Doc` 在「三资产分工」段可指认 + `desc` / `summary` / `metadata` 反向零对应；骨架字节零变化 |
| `.../crates/infra/agent/src/sdk/archi_tool_test.rs` | `archi_generate` 在重复根模型下 `is_error`、零写盘、`written` 键缺席（不是空数组）；`archi_api(action = "check")` 同模型下 `is_error` 且文案含「元素根重复」 |

### 契约资产（本相位落初稿，登记定稿归 dev-design / code-analyze）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | ①「不变量 · 扫描与判定」补两条：归属不确定是**自相矛盾**（两个元素对同一条根各自声称真值）、且**判据不识别成因**（两条成因同档）；同段补「同一模型错误在三个时刻各自说话、档位按『此刻能不能改』递增」；②「不变量 · 投影与确定性 · 归属单源」补歧义的两条来源不同量纲但处置同向；③「契约面」补：元素根唯一是生成面的**存储层前提**——闸开在元素表之后、契约装载之前，起草 / 投影 / 纯渲染函数三处刻意不在闸内；④「类型」段补一句：处置层枚举是**进程内**派生态，不算进三组报告词汇。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 「不变量 · 失败态的处置提示是常量」一句补：取段按**判据的落点层**（拓扑 / 登记），不是按报告的桶；分界与写权矩阵共用同一份对象清单，该清单只有两层、零相位名。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Backend/Infra/ArchiRuntime.schema.json` | **零改动**：`duplicate_root` 是 `pub(crate)`、`FixScope` / `FixTarget` 是进程内派生态，两者都不跨元素边界（先例：`is_rust_keyword` 未进 schema） |
| `.dev-team/architecture/graph/model/*.toml` | **零改动**（零元素 / 零关系；52 条 `path` 逐字不动） |
| 生成物（`.i.rs` / `.i.ts` / `INDEX.toml`） | 零导出变化 ⇒ **逐字节不变**；本相位 MUST NOT 调 `archi_generate` |

### 不要修改

| 对象 | 理由 |
|---|---|
| `.../archi/src/scan/owner.rs`（`normalize` / `OwnerIndex` / `strip_candidates`） | 归一与三候选并集判据逐字不动（偏离三）；`Owner::Ambiguous` 分支保留 |
| `.../archi/src/scan/exclude.rs` 与 `.../drift/config.rs` 的**排除与豁免规则** | 默认排除 + `config.exclude` + 豁免两层零改动——本变更不动扫描范围 |
| `.../archi/src/api/{contract,schema,emit/**,extract/**}` 的渲染与写闸规则 | 渲染规则与写闸九道零改动；改它们会污染「生成物零 diff」这条验收锚 |
| `.../archi/src/api/mod.rs` 的 `elements_of` / `bootstrap` / `api_ref` | 闸位刻意不进 `elements_of`（`bootstrap` 会被误伤）；三处签名与语义零改动（只改 `ApiError::Element` 的 doc 一行） |
| `.../archi/src/edit/apply*.rs` 与 `warnings.rs` 的既有五条判据 | 文本层 `apply_element_spec` 零改动；既有五条判据的条件、kind、severity 逐字保留（本变更只**追加**第 6 条） |
| `.../crates/core/orchestration/src/**` | `ArchiCheckRunner` / `ArtifactGenerateRunner` 的 port 与步序零改动（本变更不动步、不动相位） |
| `.../crates/infra/agent/src/archi-knowledge.md` | 骨架字节零改动（只加测试断言，不改文本——偏离二） |
| `.../crates/infra/agent/src/sdk/mount.rs` | 三处工具描述零改动（本变更不动工具参数面与描述面） |
| `packages/desktop/src/types/generated/**` | 零 DTO 变化 ⇒ **不需要 `bindings:export`** |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

### 已知存量 spec 漂移与 baseline 缺陷（本变更不修，点名以免被当成新引入）

| 位置 | 现状 | 与 HEAD 代码的矛盾 | 处置 |
|---|---|---|---|
| `desktop-archi-model:571` | `severity` 取自 `ArchiApiFindingKind::severity()` | 方法已删（现 `drift::report::severity(kind, has_code)`） | **本变更顺手修**（该句在「写面反馈判据」内，随 REMOVED + ADDED 一并换面） |
| `desktop-archi-drift` 的 Purpose 段 | 「两模式观察根 … `observations` 与 `warnings` 分界 … 纳管子集」 | 三项全退役（`archi-assets-phase-responsibility` 落地） | 不修（Purpose 段不在 requirement 面，本 delta 的 Purpose 已给更正文本，SpecSync 时整体替换） |
| `desktop-archi-drift:202` | Requirement 标题「全量与增量**两模式**与观察根」 | `ArchiDriftMode` 已删 | 不修（同批遗留，改动面纯措辞） |
| `desktop-archi-drift:38` / `:544` | 「只被 `off` 元素覆盖的文件计入 unmatched」/「`off` 元素覆盖 → unmatched」 | 归属面已不看 `gate` | **requirement 内的那一句本变更顺手修**（它已被同 requirement 的「前置机制」条显式取代，留在块内会自相矛盾）；Module Contract 的 `:544` 历史行留档不修 |
| `desktop-archi-gate` 的 Purpose 段 | 「**两个**挂载点」 | 实为四处 | **本 delta 的 Purpose 给更正文本**（四处） |
| `desktop-archi-api:1163` | 「`enabled(root, elements)` … `gating_findings`」 | 两者均删 | 不修 |
| `desktop-archi-contract-panel:338` | 「`artifact_check` 经 `elements_of` 调 `enabled`」 | 现经 `diff::compare → workspace_render → elements_of` | 不修（该能力的 Err 面已由 `desktop-archi-api` 管，本变更零 delta） |
| `desktop-phase-prompts:96` | 「`proposal-planner`（拓扑相位）SHALL 指示**五件事**」，正文实列六条 | 计数错配（与本变更无关，早于 `archi-assets-phase-responsibility`） | 不修。该段随本 delta 的 MODIFIED 块**整段拷贝逐字保留**——顺手改成「六件」会让「矩阵换面」这条信号混入无关措辞 diff；归属后续 spec 清洗轮次 |

判据：上表的「不修」行都指向**已退役的旧机制**或**与本变更无关的 baseline 计数 / 措辞遗留**，而非本变更触碰的面；把它们塞进本变更会让 diff 的噪声盖过「一个判据三个时刻」的信号。`archi-model-field-shrink` 与后续的 spec 清洗轮次是它们的归属。

---

## 验收标准

1. **AC-1 · 判据单点与六条口径**：`duplicate_root` 恰一个实现、`pub(crate)`（crate 外零命中）；六个口径各一用例可绿（同根 / 多 `path` 逐条 / 同元素重复不报 / 非法形态跳过 / 三写法归一 / 前缀嵌套不报），外加「同根不同 `entry` 仍报」；归一调用链上 `normalize_root` 恰一处（`scan/owner.rs` 零改动，反向断言）。
2. **AC-2 · 生成前置闸**：重复根模型下 `workspace_render` 返回 `Err(ApiError::Element)`，文案含「元素根重复（共 N 处）」+ 两侧 FQN + 归一后 `path`；**零写盘**（前后字节与 `mtime` 快照相等）且 `load_contracts` 零调用（schema 读盘次数为 0 的夹具断言或等价桩）；`bootstrap` 在同一模型下仍返回双草稿（不受闸影响）；单元素多 `path` 不 `Err`。
3. **AC-3 · 写面提示**：`upsert_warnings` 收 `&Model`；命中跨元素根冲突产一条 `ambiguousOwner` / `warn`；无冲突零条；只改 `summary` / `metadata` / `doc` / `api` 零条；多 `path` 元素自身不误报；`edit/` 目录仍零 `drift::check` 引用（零额外读盘的反向锚）；注释不再声称「因为报告也 `warn`」。
4. **AC-4 · 门禁升档与聚合**：`drift_severity(AmbiguousOwner, false)` 与 `(…, true)` 均得 `Error`；报告里 `ambiguousOwner` 落 `errors[]`、`status = errors`、`passed = false`；N 个同候选集文件聚合成 **1 条** + N 个 `occurrences`，`unmatchedFiles[]` 仍为 N（事实面不聚合）；`ArchiDriftKind::ALL` 仍七值（零词表变化）。
5. **AC-5 · `FixScope` 全表与两层**：`FixScope::ALL` 恰九值、`FixTarget::ALL` 恰二值，`as_str` 与 `ALL` 双向对拍；`layer()` 分组逐值（四拓扑 / 五登记）；`drift_fix_scope` 七行与 `api_fix_scope` 十一行逐行对表（本提案 §五 的表即用例）；**零线面**：`FixScope` / `FixTarget` 在 `Serialize` / `specta::Type` / bindings / 报告 JSON 键四处零命中。
6. **AC-6 · 反馈取段按层**：`fix_hint` 的输入是 `layer()` 集合而非桶。四态各一断言：只含 `pathNotFound` ⇒ 只登记段；只含 `undeclaredDependency` ⇒ 只拓扑段；只有 `ambiguousOwner` ⇒ 只登记段；混合 ⇒ 各一次；仅结构错 ⇒ 两句皆无。单源锚保留：`FIX_HINT` 恰一个常量、两句字面量在该 crate 内各恰一处；有界性（按元素对聚合、至多两处 `file:line`、`MAX_REPORT_CHARS` 截断）逐字保留。
7. **AC-7 · 骨架与 `FixScope` 可指对应**：`archi_knowledge_test.rs` 断言七个字段族逐对对应、`Schema` / `Doc` 在「三资产分工」段可指认、`desc` / `summary` / `metadata` 反向零对应；`archi-knowledge.md` **字节零变化**；新增 scope 未补映射即红。
8. **AC-8 · 零变化面（同批断言，不是省略）**：`DiagnosticKind::ALL` 九值、`ArchiDriftKind::ALL` 七值、`ArchiApiFindingKind::ALL` 十一值、`ApiError` 三值、`Owner::Ambiguous` / `FileTreeMark::ambiguous` 逐字保留；DTO 与 `src/types/generated/**` 零 diff（`bindings:export` 幂等，零新增键）；生成物 `.i.*` / `INDEX.toml` 逐字节不变；两个 `.schema.json` 与六个模型 TOML 逐字节不变。
9. **AC-9 · 工具面语义**：`archi_element` 响应的 `warnings[]` 可出现第六种 `kind`（`ambiguousOwner`），工具面 MUST NOT 裁剪或重定档；`archi_generate` 在重复根模型下 `is_error` + 零写盘 + `written` 键缺席；`archi_api(action = "check")` 同模型下 `is_error` 且文案含「元素根重复」。
10. **AC-10 · 步与提示的语义对齐**：`ApiGenerate` 步在重复根模型下把「元素根重复」的诊断注入同一 executor 会话（反馈计数 +1），处置口径写明「改模型，不要改契约」；`ArchiCheck` 步的 `Terminal` / `FeedbackLoop` 两臂分派零改动。
11. **AC-11 · spec delta 形态**：`specs/` 恰八本（api / drift / gate / model / agent / change-orchestration / phase-prompts / file-tree）；**两处必须整段拷贝**——`desktop-phase-prompts` 的「桌面端特性适配（迁移是改写非搬运）」（它持有写权矩阵的原文，含 16 条既有 scenario + 4 条新增，`diff` 只应落在「判据一句话 / 矩阵」一处的换面与文末四条新 scenario）与 `desktop-archi-model` 的「写面反馈判据」（五条 → 六条，按 REMOVED + ADDED 换面）；其余 MODIFIED 块同样为基线整段拷贝后改（diff 只含本提案声明的差异，未丢任何未冲突 scenario）；REMOVED（model 的「五条」标题）附 Reason 与 Migration（该块按惯例不要求 scenario）；每个 ADDED / MODIFIED `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（恰 4 个 `#`）；八本各含 `## Module Contract`（按受影响模块列 Function / API / CLI / Component）；**矩阵必须落在 delta 块内**——`desktop-phase-prompts` 的 delta 里没有任何「只写约束、矩阵文本仍在基线」的形态（否则 SpecSync 后旧矩阵与新约束并存即自相矛盾）。
12. **AC-12 · 改动集与版本纪律**：`git status --porcelain` ⊆「变更范围」四张表 + 本 change 目录；`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变、`openspec/specs/**` 零改动（delta-only）；清单外的源文件 / 测试文件出现 diff 即误改。
13. **AC-13 · 零存量红与读数留痕**：本仓一次全量检查的重复根数为 **0**（落地零迁移）；落地后首跑读数（`ambiguousOwner` 条数 = 0、`errors[]` 组成、`status` / `passed`）写进本 change 的 `reports/` 留痕，MUST NOT 断言为 0 写进 crate 语料。
14. **AC-14 · 声明不含项**：反馈边拉起行为**未做端到端演练**，只由 `failed(vec![…])` 分支的单测背书（本提案「不含」项②）；成因 2（目录型根与文件型根主干重合）在本变更后与重复根**同档**进 `errors`——以一条「升档按 `kind` 整类生效、判据不识别成因」的用例承载（反向断言：源码里没有按成因分档的第二个判据）。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R-1 | **`archi_api check` 在重复根模型下整体 `Err`**，`implement` / `code-review` 相位无写权，只能停 | 接受。spec 写清「`Err` 的处置是转告用户 / `backtrack` 到契约写权相位」；且 D 在 dev-design / code-analyze 已先拦一次（`ApiGenerate` 步在 `ArchiCheck` 之前），走到 implement 时重复根应已消失 |
| R-2 | **升档后 N 条 `errors` 冲爆反馈文本** | 聚合同批（AC-4）：同候选集一条 + `occurrences`；`clip` 兜底；`MAX_REPORT_CHARS` 语义零改动 |
| R-3 | **`FixScope` 被当成写权矩阵的第二副本** | `layer()` 只有两值、**零相位名**；spec 明文「本枚举 MUST NOT 表达相位」；矩阵仍为 prose，代码化被显式列为「不做」 |
| R-4 | **`ambiguousOwner → Registry` 与「`apiMissing` 归 `Schema`」反直觉** | 按字段归属定档（事实在代码里，处置却可能只是补资产）；登记段原文已含「或补资产」，不开第三段 |
| R-5 | **写面提示在「同元素重复声明同一条 `path`」上不报** | 有意。`OwnerIndex` 按 FQN 去重 ⇒ 不产歧义，报它零收益（口径表第 2 行） |
| R-6 | **D 拦「同 `path` 但两元素声明不同 `entry`」是否过严** | 不过严。归属坏了 design / test-design 就判不出模块；生成面侥幸能跑不是理由 |
| R-7 | **手改模型（`write` / `edit` 直接改 `graph/model/*.toml`）绕开 B** | 接受。手改后的机械可见点是 D（下一次 `ApiGenerate` / `archi_generate`）与 C（下一次门禁） |
| R-8 | **架构页会话（`source = "archi"`）不跑相位步** | 靠 `archi_generate` 与 `archi_api check` 工具侧的 D 捕获 |
| R-9 | **`upsert_warnings` 的 38 处测试面引用机械改动量大**（实测：`warnings_test.rs` 36 = 35 个调用点 + 1 处单一定义断言；`mod_test.rs` 2 = 1 个调用点 + 1 处 `fn` 类型断言；真实调用点合计 36） | 纯机械补 `model` 实参 / 补参类型；一个真调用点（`edit/mod.rs:466`）——编译器逐个点名，零判断 |
| R-10 | **`scan/mod.rs` 聚合让「事实面」与「判定面」的边界看起来移动了** | 聚合只动 `findings`（结论面），`unmatchedFiles[]` 逐文件留痕逐字不变；spec 明写「`unmatchedFiles` 是事实投影、不聚合」 |
| R-11 | **取段改判据后反馈文本变化面可能超出预期**（今天 `pathNotFound`-only 的报告给的是拓扑段） | 这正是缺陷证据：AC-6 的第 ① 态**今天会红**。变化方向唯一——把登记类判旨在反馈里指回登记段；两句字面量与单源锚零改动 |
| R-12 | **`FixScope` 与骨架的对应只在测试里持有映射表**，可能随骨架改写漂移 | `archi_knowledge_test.rs` 的三向断言（七族对应 + 两资产可指认 + 三字段反向零对应）+ 骨架字节零变化（AC-7）；骨架要改时测试先红 |
| R-13 | **本变更自身的门禁自噬**：落地后 initialize 的 `Terminal` 与四处 `FeedbackLoop` 都跑新档位 | 本仓重复根 **0 处**（AC-13）⇒ 新档位零存量；`ambiguousOwner` 升档只影响「有人写坏」的情形，且 D 先于 C 拦。落地顺序：先 ①②（判据 + 闸）再 ③④⑤（升档 + 聚合），每一次提交都可单测收敛 |
| R-14 | **「不含端到端演练」被读成「没验」** | AC-14 明文声明覆盖面与背书来源；反馈边拉起行为由 `failed(vec![…])` 分支的单测背书，其余全为可 `cargo test` 机械验证 |
| R-15 | **`desktop-archi-file-tree` 的措辞校正被误读为行为变化** | 该 delta 只改 `ambiguous` 的两条来源表述与一条 scenario 的构造（词表、优先级、判据顺序、`owners` 语义逐字保留）；`desktop-archi-canvas` / 文件树呈现面零 delta |
| R-16 | **成因 2 由 `warn` 变 `error`**：目录型根与同主干文件型根共存的仓（模型合法，本仓 0 例）会因此从 `warnings` 转 `errors`，门禁转红 | 有意接受：① 判据不识别成因（识别成因即第二份判定，且 `Ambiguous` 的语义本就是「归属无可用真值」）；② 两条成因的**处置出口一致**——改一侧根或给元素显式声明 `entry`，都有出路；③ D 只拦成因 1（根唯一），故「生成面被拦」与「门禁被拦」由不同判据承担，成因 2 的持有者不会被写成「模型错误」；④ 文档面（`Archi.md` 的定级段）同批点明两条成因同档，避免读者以为 `warn` 还在 |
