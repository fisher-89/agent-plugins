# 提案: archi-model-path-entry

> **变更**: archi-model-path-entry（explore 标题「架构模型 path / entry 定义重塑（单一 change）」）
> **日期**: 2026-12-03
> **状态**: draft
> **来源**: 本 change 目录 `explore.md` 全篇（`workflow_type = requirement`；§1 是三处病、§2 是定义、§3 是不变式与判据、§4–§6 是词汇 / 代码 / 数据变更、§7–§9 是 spec / 验收 / 顺序、§10–§11 是风险与后续治理、附录 A–D 是删除理由 / 被否决方案 / 实测 / 附带发现）
> **性质**: **一次定义重塑，两个词各自收敛到一个能指**——`path` = 元素的覆盖范围，`entry` = 元素的唯一出入口（三态）；并把只写不读的 `INDEX.toml` 整套删除。规则面（spec）+ 机制面（代码）+ 6 行数据适配同批交付；`domain` 一并退役。
> **不含（范围收口）**：① 41 个待补 `entry` 的元素治理（`Backend` / `Desktop` 走吞并 Shell，余 39 补 `entry`）；② 容器绑 `path`；③ 目录整改；④ 测试文件位置（归 test-design 软提示）；⑤ 前端第一份契约；⑥ 把 `models/` 改名 `assets/`。

---

## 问题

### 一 · `entry` 是「猜出来的」，同一份模型在不同盘面解析出不同入口

`entry` 未声明时由「语言约定候选」推导（文件型根 / `src/lib.rs` / `mod.rs` / `index.ts(x)` 四支），`path.first()` 同时兼任「归属根」与「入口根锚」。后果是两条隐性契约：入口不是声明事实而是盘面事实（新增一个源文件就可能换默认入口）；多根元素的条目顺序成了未写明的语义。`path` 因此回答不了它唯一该回答的问题——「这个元素覆盖哪些代码」。

### 二 · `api = none` 冒充「没有入口」，一个字段回答两个问题

`check.rs` 的 `match element.api { ApiStatus::None => { … continue; } }` 把入口判据整支跳过；spec 场景也逐字写着「none 元素不再报入口缺失」。而 `EntryState` 的字段文档明禁此事（「MUST NOT 用 `api = none` 冒充」）。`api` 答的是「有无公共 API 契约」，`entry` 答的是「有无模块入口」——两者正交，四种组合都合法（库式包根 / 工具 crate / 纯生成目录 / 普通模块）。

### 三 · `entry` 一词有四个能指，其中一个是只写不读的文件

`Element.entry`（字段）/ `INDEX.toml` 的 `[[entry]]`（索引一行）/ `apiFindings[].category = "entry"`（判据分类）/ `FixScope::Entry`（修复对象）。只有第二个是「一条记录」义，且整个 `INDEX.toml` 零读者：写盘一个生产点（`schema.rs` 一行 `document["entry"] = ArrayOfTables`）、零 `Deserialize`、非测试引用只有三处路径级（枚举文件是否存在、算 hash、派生路径）。442 行 / 48 条里约 330 行只承载一个 bit「这个元素没有 schema」，而该 bit 由 `schemaMissing` / `api_ref` 免费回答。它的零 diff 门也不在 CI 上（`check` 链只有 fmt / clippy / bindings / knip）。

### 四 · `path` 没有范围判据，`domain` 已无信息量

同级交叉、父子不包含、跨元素同根、入口越界四类模型自相矛盾今天都没有判据（前两类零读数，后两类靠生成面静默零产出 / 门禁间接反推）。`domain` 与 `composite` 在「可持文件 / 可作端点」上的差别在 P6 落地后消失，只剩「是不是编译单元」这句不可机械判断的描述。

### 五 · 一句话结论

**问题不是「`entry` 缺省值不好」，而是「归属与入口共用一根锚，且一个字段兼职两个事实」**。处置必须同时做三件事：`path` 收敛为覆盖范围、`entry` 收敛为唯一出入口（三态显式）、删掉那个让 `entry` 多出一个能指的文件；只做其中一件都会留下第二种读法。

---

## 提案

### 一 · `path` = 元素的覆盖范围（不再承担入口推导）

| 维度 | 定义 |
|---|---|
| 类型 / 基数 | `Vec<String>`；`package` ≤ 1 条（一个包一个根，0 条 = 纯容器）；`module` 必填；`composite` 选填；`module` / `composite` 不设上界 |
| 形态 | repo 相对 POSIX；条目以源扩展名结尾 ⇒ **文件型**，否则 **目录型** |
| 归一层 | `normalize_root`：`\`→`/`、剥 `./`、去尾 `/`，**MUST NOT 去扩展名**（扩展名是型态判据） |
| 作用 | 归属（最长前缀）/ 落位边界 / 存在性（`pathNotFound` / `noPath`）/ 根唯一（装载期停摆）/ 观察面 / 写面回读 |

- **`path.first()` 退出入口派生**。唯一残留消费者是 `paths::module_name(path.first())`，服务 Rust 透传模块路径（`crate::<末段>`）与 crate 名诊断；spec 正名：「`path` 首条 = Rust 透传命名的主根，与入口无关」。
- **`module ≥ 1` 仍是 warn**（`noPath`），不在解析期收紧：`path` / `entry` 是外部工作区也写的开放字段，解析期收紧等于对外不兼容。

### 二 · `entry` = 元素的唯一出入口（三态）

| 态 | 写法 | 语义 | 判据 | 实体产出 |
|---|---|---|---|---|
| 未声明 | 省略 | 设计阶段 | `apiEntryMissing` **warn** | 零（`.i` / 入口级测试 / 架构-代码检查全不做） |
| 明说无入口 | `entry = "none"` | 合法终态 | 零 finding | 零 |
| 有入口 | `entry = "<repo 相对路径>"` | 正常 | 四条判据（下） | 正常 |

值形态：单值、repo 相对 POSIX、**必须以源文件扩展名结尾**（`rs` / `ts` / `tsx` / `js` / `jsx`）；`"none"` 是唯一非路径字面量。值面校验落在解析期（`invalidValue`），因为「值不在值域」是形态问题、不是装载规则。

四条判据与归属机制：

```
① 基准   repo 相对 + 源扩展名（"none" 除外）            → warn  : EntryProblem::Malformed
② 落位   entry ∈ path（等于文件型 / 落在目录型之下）     → 停摆  : DiagnosticKind::entryOutsidePath
③ 存在   文件在盘                                        → warn  : EntryProblem::NotOnDisk（契约先行合法）
④ 唯一   不与任何其他元素的 entry 同值                   → 停摆  : DiagnosticKind::duplicatePath
```

`EntryState` 三态与 `EntryProblem` 两值（`Malformed` / `NotOnDisk`）——`OutsidePath` / `Duplicated` 搬装载期后从枚举移除，**每条判据只归属一个机制**：停摆的判据在装载期就断了，检查期永远见不到它们。

### 三 · 不变式表（I1–I10）与分级尺子

| # | 不变式 | 级别 | 判据 |
|---|---|---|---|
| I1 | `entry` 三态之一显式给出 | warn | `apiEntryMissing` |
| I2 | `entry` 单值 + repo 相对 + 源扩展名 | warn | `EntryProblem::Malformed` |
| I3 | `path` ≥ 1 条（`package` / `module`） | warn | `noPath` |
| I4 | `entry ∈ path` | **停摆** | `entryOutsidePath` |
| I5 | 同级 `path` 范围互不包含（含相等），不分型态 | warn + 开关 | `siblingOverlap` |
| I6 | 子范围 ⊂ 最近持 `path` 祖先的范围（严格） | warn + 开关 | `ancestorContainment` |
| I7 | 同一归一路径被两元素声明 | **停摆** | `duplicatePath` |
| I8 | 跨元素 `entry` 唯一 | **停摆** | `duplicatePath`（同一值，message 分指「根」/「入口」） |
| I9 | `composite` 可空 `path`；非空时受 I5/I6 | — | 同一判据面 |
| I9′ | 容器持 `path` 的反向纪律 | spec 散文 | 非机械判据 |
| I10 | `.i` 归属由 `entry` 派生，不经 `path` | — | entry 索引直接命中 |

**分级尺子只有一条**：「此刻能否算出唯一答案」。归属函数无定义（I4 / I7 / I8）必须停摆；其余是半成品 / 存量，一律 warn。**P2–P5 在现有 6 个模型文件上已 0 违例**（含最强形式「任意两元素范围相交 ⇒ 必存在 FQN 祖先关系」）⇒ 它们不是改数据，而是把既成事实升格为不变式。

### 四 · 判据机制归位（与 explore §3.4 一致的一处细化）

- I4 / I7 / I8 走**结构化诊断**（`DiagnosticKind` +2：`entryOutsidePath` / `duplicatePath`，进 `graph.rs` 的自实现组，与 `dependsOnAncestor` 同族）。
- I1 / I2 / 存在判据走**契约判据**（`apiEntryMissing` 的既有权重，warn）。
- I5 / I6 走**drift warn + 开关**（`ArchiDriftKind` −1 +2 = 8；`config.json` 第三键 `pathRules`）。
- **I8 并入 `duplicatePath` 而不是新开一个值**：两者是同一类模型自相矛盾（两个元素对同一登记值各自声称真值），message 分指「重复的 `path`」与「重复的 `entry`」。词汇成本 +2 而不是 +3，且 §3.3 的「每条判据一个机制」不被破坏。
- **`apiEntryMissing` 落并列段 ⓒ（不由实现段短路遮蔽）**：实现段 ① 在 schema 不在盘时短路，若入口判据留在 ②，本仓 `schemaMissing` 的 33 个元素（绝大多数未声明 `entry`）入口债会被结构性遮蔽——「参与面扩大、命中面反而缩小」的假读数正是 §6.3 的 41 条所不能接受的。故并列段由两步扩为三步，实现段仍是单支首错（见 §十偏离五）。

### 五 · `api = none` 的静默豁免删除

入口判据对**所有 `path` 非空元素**一律执行；想表达「无入口」只能写 `entry = "none"`。spec 场景「none 元素不再报入口缺失」整条重写为「`entry = "none"` 的元素不再报入口缺失」。

### 六 · `domain` 退役（`ElementKind` 4 → 3）

零信息损失：P6 之后 `composite` 也能持 `path`，两者的原差别消失；剩下的「是不是编译单元」不可机械判断。迁移点四处：本仓唯一实例 `Desktop.Components.Standard` → `composite`；agent 模板 / 知识文本 3 值；drift `noPath` 只对 `package` / `module`；前端元素树与测试夹具的 `domain` 分支。

### 七 · `INDEX.toml` 整套删除，`categories` 搬到接口资产

- 删代码 16 个符号（§explore 5.6）+ `git rm graph/INDEX.toml` **同批**。孤儿枚举面收窄为「`.i.rs` / `.i.ts` 命名判据 + 全仓源文件遍历」——旧文件既不在应生成集也不在枚举集，不同批删掉就再没有判据能揪出它。
- 唯一无内存等价物的列是 `categories`（`$defs` 形状分布）——搬到 `ArchiInterfaceAsset.categories: BTreeMap<String, usize>`，在 `interface_asset` 既有 `$defs` 遍历内多算一次 `def_shape`，零额外读盘；`def_shape` 可见性 `fn` → `pub(crate)`。
- 生成物三类 → **两类**（`.i.rs` / `.i.ts`），生成三出口 → 两出口，孤儿扫描零根。
- **诚实记账**：`x-common.degraded` 的计数列随索引退役（`degraded_marks` 的唯一消费者是 `index_entries`）。词表与取值校验保留；计数若将来需要，按 `categories` 的同一路径补进接口资产。前端当前不渲染 `categories`（契约面板的形状分布段属迭代项），但绑定与 `archi_module` 已出线。

### 八 · DTO 与配置面

| 面 | 变更 | 消费者 |
|---|---|---|
| `ArchiResolvedEntry` | `via: Option<EntryVia>` → `absence: Option<EntryAbsence>`（`undeclared` / `disabled`） | `ArchiModuleDetail.resolved_entry` → `archi_module`（前端当前不读） |
| `EntryVia` | 整枚举退役（`Convention` 无产出者、`Explicit` 退化为 `path.is_some()`） | — |
| `ArchiInterfaceAsset` | + `categories: BTreeMap<String, usize>` | `archi_module` / 契约面板（暂不渲染） |
| `architecture/config.json` | 两键 → 三键 `pathRules.disabled[] { rule, reason }`（`rule` ∈ `siblingOverlap` / `ancestorContainment`，`reason` 必填非空白；缺省全开） | `drift/config.rs` |

### 九 · 六行机械适配（让现有生成物继续合法，不是治理）

| # | 元素 | 改动 |
|---|---|---|
| 1 | `Desktop.Components.Standard` | `kind = "domain"` → `"composite"`（三值化后 `domain` 非法 ⇒ 整图停摆） |
| 2–5 | `Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` | 各补 `entry = ".../src/lib.rs"`（否则盘上 4 份 `.i.rs` 立刻落 `orphaned`） |
| 6 | `Desktop.GeneratedBindings` | 补 `entry = "none"`（三态第二态的首个实例） |

### 十 · 与 explore 的五处偏离（全部有代码事实背书）

| # | explore | 本提案 | 理由 |
|---|---|---|---|
| 一 | §3.2 I8「新增 `DiagnosticKind`（或并入 I7 的同一值）」未定 | **并入 `duplicatePath`** | 同一类自相矛盾（两元素对同一登记值各自声称真值）；词汇 +2 而非 +3；message 分指对象 |
| 二 | §3.4 只写「I4 / I7 走 A」 | **I7 落装载期后，`workspace_render` 的根唯一闸删除** | `elements_of` 已在 `graph.diagnostics` 非空时 fail-closed，闸成为不可达的第二道；「每条判据一个机制」是本次的立身原则。判据本体 `duplicate_root` 保留（写面第 6 条 warning 仍消费它） |
| 三 | §5.5 删 `ambiguousOwner` 产出点，未提写面第 6 条 | **写面第 6 条保留，`kind` 由 `AmbiguousOwner` 改为 `DiagnosticKind::duplicatePath`，并扩到「同入口」** | 写面 `load_model` 的结构诊断前置只查 `parse_dir`，不查 `graph.diagnostics` ⇒ 一次写回仍可能造出装载期停摆的模型。写面必须给同一判据词的即时提示；`&Model` 参数与 38 处测试引用因此不回收 |
| 四 | §6.3 预期读数 `apiEntryMissing 41` | **同值，但构成不同**：41 = 48 − 2 显式 − 4 本 change 补 − 1 `"none"`；`ExportBindings`（`api = none`）此前被豁免、现在是显式 `entry` 命中 | `api = none` 豁免删除后，判据参与面与命中面必须分开记账，否则 41 的推导不成立 |
| 五 | §3.5 / §5.4 只写「删 `api = none` 豁免」，`apiEntryMissing` 仍在实现段 ② | **提升为并列段 ⓒ**（并列段由两步扩为三步） | 实现段 ① 在 schema 不在盘时短路：本仓 `schemaMissing` 的 33 个元素里绝大多数未声明 `entry`，若入口判据留在 ②，这批入口债被结构性遮蔽（参与面扩大、命中面反而缩小），§6.3 的 41 条读数不成立。这与「每条判据一个机制」同源——入口判据属并列面（与两份资产 / 实现债互不遮蔽），实现面仍是单支首错 |

另有两处**记账口径**（不算偏离）：`pathRules` 的 `off` 只关报告、不改判定（归属仍按最长前缀）；`domain` 退役后 `frontend-module-entry` 的历史 before/after 块保留原文（记录的是过去某次决策，不是活规则）。

### 十一 · 回溯收口（四处，均为声明面修正）

| # | 上一轮的声明缺陷 | 本稿 | 依据 |
|---|---|---|---|
| 一 | AC-11 与 `repo-archi-model` 的「图自洽」写 `status = clean` 且要求顶层 `warnings` 为空；同一 requirement 又写「后端 50 条仍全部未兑现」，还附「若这些 `warn` 条目把状态词抬成 `warnings` 即判据缺陷」。两个断言互斥 ⇒ 场景在推导序下**永不可达** | **按实测收口**：`status = warnings`、顶层 `warnings` = **92**（`unfulfilledDeclaration` 50 + `undeclaredDependency` 42，本变更零改动）、`model.warnings` = 0、`passed = true`；「抬成 `warnings` 即判据缺陷」整句删除 | 基线报告实测（`reports/archi/20261203T0417543709871Z.json`：`status = warnings`、`warnings` 92、`errors` 0、`apiFindings` 80、`structuralErrors` []）+ `desktop-archi-drift` 的 `status` 推导序 `skipped → errors → noChanges → warnings → clean`（`warnings` 分支先于 `clean`，故有 92 条存量 `warn` 时 `clean` 不可达）。旧稿把实测读成缺陷，是**判据写错**而非读数出错。design 的 D-15 / Q-1 由此关闭 |
| 二 | AC-4 以「`Owner::ALL` 两值」作词汇锚 | 改为「`Owner` 恰两变体（`Element { fqn }` / `None`）、无 `ALL` 常量与 `as_str`、消费侧三处匹配臂各恰两支」 | `scan/owner.rs` 是进程内派生态、不出线，枚举未派生 `ALL` / `as_str`（`Owner::ALL` 全仓零命中）；机械锚若指向不存在的常量，实现期只能「为断言新增常量」或「判定 AC 不可满足」，两种都错 |
| 三 | 三处注释残留仍把 `INDEX.toml` 当生成物，其中 `commands/archi/mod.rs:257` 是**假陈述**（应生成集已不含索引） | 三处登记进「变更范围 - 实现文件」交下游修正（`compose.rs:314` / `sdk/tools.rs:448` / `commands/archi/mod.rs:257`），并在 AC-7 增「陈述零命中」锚；三处各按归属能力落 Module Contract 行 | 删 `build_index` / `render_all` 的 INDEX 分支后应生成集只剩 `.i.rs` / `.i.ts`；注释不改即留下「生成物三类」的错读。同批澄清：`commands/archi` 的「三类差异」措辞**保留**——它指 `mismatched` / `orphaned` / `missing` 三列（差异列仍三列），与本变更「三类生成物 → 两类」不是同一件事 |
| 四 | 第二次回溯：spec 面漏随本稿收口——`specs/desktop-archi-api-check/spec.md` 的 Module Contract 两行仍写「`status` 仍 `clean`」与「`warn` 档不抬状态词」（`:128` / `:134`），与本稿 AC-11 / R18、`desktop-archi-drift` 的推导序（`warnings` 先于 `clean`）及 `desktop-archi-gate` 的状态词语义互斥 | 两行**只改读数措辞**：`:128` → `status` = `warnings`（41 条 `warn` 叠加存量 92 条 `warn`）、`passed` = `true`；`:134` → 「五值推导不变，`warn` 不抬 `passed`，非空 `apiFindings` 按推导序必抬 `warnings`，MUST NOT 写成 `clean`」。requirement / scenario 与其余十一本零改动 | 与 `一` 同一条实测基准（92 条存量 `warn` ⇒ 推导序先命中 `warnings`，`clean` 在本仓不可达）；Module Contract 属本稿声明面的一部分，读数漏随同一口径即复现 R18。修面仅两格文本，能力表不变（`desktop-archi-api-check` 仍 MODIFIED ×1） |

---

## 能力

### 新增能力

无。规则面分别归既有能力：字段与不变式归 `desktop-archi-model`、生成物与入口链归 `desktop-archi-api`、判据求值归 `desktop-archi-api-check`、漂移与开关归 `desktop-archi-drift`、本仓数据纪律归 `repo-archi-model`。拆出新能力会把同一份 `path` / `entry` 清单变成两份持有者。

### 修改的能力（十二项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-model` | MODIFIED ×4 + ADDED ×2 + REMOVED/ADDED ×1 | ①「架构模型文件格式与字段封闭」：`kind` 3 值、`entry` 三态与值域、`path` 基数与语义、单文件根的元素 MUST 声明 `entry = 根文件自身`（反转）；②「多文件聚合与声明定位」：删「索引 MUST NOT 落 `graph/model/`」整条；③「结构诊断九类」→「结构诊断十一类」（REMOVED + ADDED，标题计数）；④「消费面词汇集一致性对拍」：kind 3 值 / 诊断 11 值；⑤ 新增「`path` 与 `entry` 的范围不变式」（I1–I10 + 分级理由）；⑥ 新增「`path` 范围判定」（文件型 / 目录型、包含、交叉、同根）；⑦「写面反馈判据（六条）」：第 6 条 `kind` 换词并扩到同入口 |
| `desktop-archi-api` | MODIFIED ×4 + REMOVED ×1 + REMOVED/ADDED ×1 | ①「契约资产形态」：删 INDEX form-status 一条；②「生成物落点与入口查找」：解析链塌缩为「只读显式 `entry`」、三态、`.i` 归属 entry-keyed、删三候选并集；③「生成物入仓与零 diff」：三类 → 两类、孤儿扫描换面、**「`INDEX.toml` 是生成物」的陈述零命中（三处注释登记）**；④「生成器 / verify / bootstrap」：三出口 → 两出口；⑤「元素根唯一（生成前置闸）」REMOVED（判据迁装载期）；⑥「降级词表与真实债表」→「降级词表与取值校验」（REMOVED + ADDED） |
| `desktop-archi-api-check` | MODIFIED ×1 | 「十判据的定义与求值互斥顺序」：删 `api = none` 豁免；**`apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ**（见 §十偏离五；三条相干 scenario 随之换面——`entry 优先互斥` → 「入口不可用不遮蔽实现段」、`资产段并列` → 「并列段并列」（读数由两条变三条）、`实现段首错` 前提改为入口可用；另新增「`entry` 三态三读数」「`api = none` 不再豁免」「越界与重复在检查期不可达」三条）；`entry` 三态；`EntryProblem` 两值；I4 / I8 已由装载期拦下（检查期不可达）；基线内部编号错指（`⑤` / `④` → `②`）随本 delta 修正 |
| `desktop-archi-drift` | MODIFIED ×5 + ADDED ×1 | ①「文件归属」：`Owner` 两态、`.i` entry-keyed、删歧义分支与三候选段；②「三类漂移与定级」：删 `ambiguousOwner`、加 I5 / I6 两条 warn、`noPath` 只对 `package` / `module`；③「报告结构」：错误段注释、漂移词汇 7 → 8、`FixScope` 七行 → 八行、`occurrences` 口径；④「看护配置」：第三键 `pathRules`；⑤「资产哈希」：四类 → 三类；⑥ 新增「`path` 范围治理开关」 |
| `repo-archi-model` | MODIFIED ×4 | ①「基线落位与模型文件划分」：六个容器全 `composite`、`entry` 纪律反转（每个持 `path` 的 `package` / `module` 恰一行）、删索引、六行适配与读数、**裁定记录 `0001` 的 §2 / §3 / §7 / §9 同批换面**（新增 scenario「裁定记录同批换面」）；②「后端下钻」：4 个 crate 补 `entry`、`Backend` 无入口显式表态；③「前端下钻」：`Standard` → `composite`、`GeneratedBindings` `entry = "none"`；④「图自洽与停摆禁令」：新读数（`apiEntryMissing` 41 / `docMissing` 35 / `schemaMissing` 33 / 诊断 0 / `modelHash` 变 / **`status = warnings` + 顶层 `warnings` 92（存量 50 + 42）**，按实测收口见 §十一） |
| `desktop-archi-file-tree` | REMOVED/ADDED ×1 + MODIFIED ×2 | ①「归属标记五值」→「四值」（`ambiguous` 退役）；②「归属判定与判定单源」：`Owner` 两态、`.i` entry-keyed、容器示例 `composite`；③「枚举面与漂移判定面逐条一致」：删索引不在树的句 |
| `desktop-archi-agent` | MODIFIED ×5 + 机械随动登记 | ①「archi_module 定位契约」：`resolvedEntry` 的 `absence` **两值**（`undeclared` / `disabled`，有入口态为 `null` ⇒ 三字段共呈投影三态）、`interface.categories`、`generatedPath` 三态、描述面六句；②「archi_api 自检与草稿」：描述面「三类生成物」→ **两类**（`INDEX.toml` 零命中）、冷启动三列全空；③「archi_scaffold 新元素模板」：`kind` 三值 + 缺省 `domain` → `composite`、`entry` 三态与 `path` 覆盖范围纪律；④「架构会话的系统知识注入」：`kind` 三值、`path` / `entry` 纪律句、`config.json` 三键、`INDEX.toml` / `domain` 零命中；⑤「写工具的响应体与错误面」：第 6 条 `kind` 换 `duplicatePath`、`warnings[].kind` 横跨三套封闭词汇、写面 `warn` 与装载期停摆的档位分叉。纯成员删除（`archi_generate` / 「模型 = 源码」/ 注入矩阵的「三类 → 两类」、`domain` 行）与 `sdk/tools.rs` 射程句去 `INDEX.toml` 登记在 Module Contract 的机械随动表 |
| `desktop-archi-contract-panel` | MODIFIED ×2 | ①「检查命令契约」：应生成集两类、冷启动 `missing` 空集、命令面注释换面（删「应生成集只含 `INDEX.toml`」假陈述）；②「两轴并列」：删除 `enabled = false` 态、冷启动呈现改空集 |
| `workspace-layout-resolution` | MODIFIED ×2 | ①「架构域路径派生」：`archi_graph_dir` 不再是索引定位函数（住 `model/` 一份）；②「repo 相对路径派生」：消费者 3 → 2、删索引串 |
| `desktop-archi-gate` | MODIFIED ×1 | 「ArchiCheck 步结论语义」：`error` 档成员删 `ambiguousOwner`、取段 scenario ③ 换判据 |
| `desktop-ipc-type-bindings` | MODIFIED ×1 | 「archi 模块三资产的出线 DTO 面」：`ArchiInterfaceAsset.categories`、`EntryAbsence` 进场 / `EntryVia` 离场、清单守卫随动 |
| `desktop-write-protection` | MODIFIED ×1 | 「会话级写入禁区」：锁面表删 `graph/INDEX.toml` 行、`compose.rs` 的 `model_write_lock` doc 随生成物两类换面、切分 scenario 随动 |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-canvas` | 画布呈现 / 节点标记零改动；元素树图标分支属前端实现随动（`element-tree.tsx` 的 `domain` 分支），不进 spec |
| `desktop-change-orchestration` | 步序 / 端口零变化；`ApiGenerate` 的 `Err` 成因由 `elements_of` 的既有诊断前置覆盖 |
| `desktop-phase-prompts` / `desktop-workflow-write-face` | 相位表与写权矩阵零变化：`entry` 仍属登记层，`pathRules` 不引入新步 |
| `desktop-frontend-module-entry` | 该能力的活规则（`Components.Agent` 为目录型 `module`）逐字不变；`domain` 只出现在历史 before 块 |
| `desktop-workspace-config` / `desktop-notification-hub` | 零配置键、零通知面；两处 `INDEX.toml` 提及在 Module Contract 历史行，按机械随动在实现期清理 |
| `desktop-agent-execution` | 写闸射程与判据零变化；`sdk/tools.rs` 射程说明里的 `INDEX.toml` 一词按机械随动删除（登记在变更范围与 `desktop-archi-agent` 的 Module Contract，属措辞而非规则 delta） |

---

## 变更范围

> **权威清单（逐行销账，不按表外反推）**：下列五张表构成本变更的登记基数。① **表内每行 MUST 有对应改动**——零 diff 行须在实现期说明（「该分支已不存在」「该字段已退役」「该文件零字节变化」并给核实依据）；② `git status --porcelain` 出现**表外文件**时 MUST NOT 直接判误改——先按本 change 的 spec delta 逐条对照：delta 要求改的 MUST 补登进表（漏登是清单缺陷，见 R17），delta 未要求的才判误改；③ 本 change 目录与 `openspec/specs/**`（基线 zero-touch）不在销账面。

### 实现文件

| 文件 | 改动 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs` | `entry` 值面校验：`"none"` ∨ (`is_repo_relative` ∧ 源扩展名)，违反即 `invalidValue`；`RawElement.entry: Option<String>` 与 `ELEMENT_FIELD_NAMES` 八项不动 |
| `.../archi/src/model.rs` | `Element.entry` / `.path` 的 doc 改三态与覆盖范围语义（字段面与类型零变化） |
| `.../archi/src/dto.rs` | `ElementKind` 删 `Domain`（4→3）；`FileTreeMark` 删 `Ambiguous`（5→4，`ALL` 与 `as_str` 对拍）；`EntryAbsence`（`undeclared` / `disabled` + `ALL` + `as_str`）；`EntryVia` 删；`ArchiResolvedEntry.via` → `.absence`；`ArchiInterfaceAsset.categories`；`resolve_entry` 三态映射重写 |
| `.../archi/src/graph.rs` | 自实现诊断组 +2：`entryOutsidePath`（I4）/ `duplicatePath`（I7 + I8，message 分指根 / 入口） |
| `.../archi/src/api/paths.rs` | 删 `entry_candidates` 四支（只余显式）；`resolve` 只余显式分支；`EntryState::Absent(EntryAbsence)`；`EntryProblem` 四值 → 两值；删 `generated_kind(Language::Unknown) → Rust` 猜测分支；`duplicate_of` 改直接比对 `entry` 值；`duplicate_root` 保留（写面 / 诊断共用）；`module_name(path.first())` 与 `normalize_root` 保留 |
| `.../archi/src/scan/owner.rs` | 删 `strip_candidates` / `OwnerEntry.stem` / `Owner::Ambiguous`；新增 entry 索引（`BTreeMap<生成物路径, FQN>`，约 20 行）；`.i` 归属 = entry 派生路径恒等命中 |
| `.../archi/src/scan/mod.rs` | 删 `ambiguousOwner` 产出点（I7 停摆后不可达；`Owner::Ambiguous` 两处消费臂随之收敛） |
| `.../archi/src/api/extract/mod.rs` | `reexport_ok` 的 `Owner::Ambiguous(_)` 臂随 `Owner` 两值删除（`Owner::None` 仍拒绝，同元素约束判据不变；取数规则零改动） |
| `.../archi/src/tree.rs` | `mark_of` 删 `FileTreeMark::Ambiguous` 两条分支（模块根表命中 ≥ 2 FQN 的行 + `Owner::Ambiguous(fqns)` 行——前者由 `file_tree` 的 `graph.diagnostics` 前置拦下、后者随 `Owner` 两值不可达；`:145` / `:150` 删变体即编译红）；生成物归属走入口索引；`contains` 去重口径逐字保留 |
| `.../archi/src/api/check.rs` | 删 `ApiStatus::None` 对入口判据的豁免；`entry_missing_message` 按三态重写；`Disabled` 不产 finding |
| `.../archi/src/api/render.rs` | 删根唯一闸（`elements_of` 的诊断前置已覆盖；`duplicate_root` 调用点移除） |
| `.../archi/src/api/schema.rs` | 删 `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` / `degraded_marks`（债表计数随索引退役）；保留 `is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()` |
| `.../archi/src/api/mod.rs` | 删 `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` 与 `render_all` 的 INDEX 分支；`def_shape` → `pub(crate)`（消费者改为 `dto::interface_asset`）；`entry_problem_reason` 随 `EntryProblem` 两值删 `OutsidePath` / `Duplicated` 两臂（保留两值文案，O1 的检查期文案单点）；`ApiError::Element` 的 doc 去掉「∨ 元素根重复」 |
| `.../archi/src/api/paths.rs`（INDEX 面） | 删 `INDEX_FILE_NAME` / `index_path` |
| `.../archi/src/api/diff.rs` | 删 `api_dir_artifacts` / `collect_artifacts`；`generated_files_on_disk` 改为「`.i.rs` / `.i.ts` 命名判据 + 全仓源文件遍历」 |
| `.../archi/src/drift/mod.rs` | `collect_assets` 四类 → 三类；删 `AmbiguousOwner` 引用；新增 `siblingOverlap` / `ancestorContainment`（纯字符串运算，零读盘） |
| `.../archi/src/drift/report.rs` | `ArchiDriftKind` 删 `AmbiguousOwner` + 增 `siblingOverlap` / `ancestorContainment`（7 → 8，两新值末位追加、`ALL` 同序）；`drift_fix_scope` 七行 → 八行（两新 kind → `Path`）；`drift_severity` 删 `AmbiguousOwner` 臂；`FixScope` / `FixTarget` 仍零 serde、零报告键 |
| `.../archi/src/drift/config.rs` | `CheckConfig` 两键 → 三键 `pathRules`（`disabled[] { rule, reason }`，`rule` 封闭二值，`reason` 必填非空白，`deny_unknown_fields` 保留） |
| `.../archi/src/edit/warnings.rs` | 第 6 条 `kind` 改 `DiagnosticKind::duplicatePath.as_str()` 并扩到同入口；`&Model` 参数保留；文档头与降噪句子随动 |
| `.../archi/src/edit/mod.rs` | 仅注释 / 文案随动（`load_model` 前置语义不变；结构图诊断仍不进写面前置——第 6 条 warning 是这条路的事实来源） |
| `.../crates/core/foundation/src/layout/mod.rs` | 零函数改动；`archi_graph_dir` / `*_rel_dir` 的 doc 去掉「契约索引落点」措辞 |
| `.../crates/infra/archi/src/runner.rs` | `ApiError::Element` 文案随动（不再出现「元素根重复」成因）；`FIX_HINT` 映射表随 `ArchiDriftKind` 八值、`FixScope` 八行对表 |
| `.../crates/infra/agent/src/archi-knowledge.md` | `kind` 三值 bullet；`path` / `entry` 纪律句（`entry` 三态、`entry = "none"`、生成物两类）；`INDEX.toml` 零命中 |
| `.../crates/infra/agent/src/archi_knowledge.rs` | **零代码变化**（词表注入取 `ElementKind::ALL` / `DiagnosticKind::ALL`，自动随 3 / 11 值；`entry` / `doc` 不进派生词表）⇒ **零 diff，实现期须说明** |
| `.../crates/infra/agent/src/sdk/archi_tool.rs` | `SCAFFOLD_TEMPLATE`：`kind` 三值（`domain` 零命中）、`entry` 三态注释行、`path` 覆盖范围注释；缺省 kind `domain` → `composite`（执行体的 kind 解析缺省、`scaffold_draft` 与两处参数 `description` 同批） |
| `.../crates/infra/agent/src/sdk/mount.rs` | `archi_api` / `archi_module` / `archi_scaffold` / `archi_generate` 四处描述：生成物两类、`INDEX.toml` 零命中、`resolvedEntry.absence` 措辞、`archi_scaffold` 的「省略取 `composite`」 |
| `.../crates/infra/agent/src/compose.rs` | **仅模块 doc 随动**（本轮回溯补登）：`model_write_lock` 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）与架构域看护配置不在锁面」改为「两类生成物（`.i.rs` / `.i.ts`）」；锁面两条 glob、规则序与 fail-closed 判定**零改动** |
| `.../crates/infra/agent/src/sdk/tools.rs` | **仅射程说明随动**（本轮回溯补登）：`validate_interface` 的「其余一切路径（源码 / 文档 / 模型 TOML / `INDEX.toml` / `.i.rs` / `.i.ts`）写前零校验的既有承诺逐字不变」删 `INDEX.toml` 一词；射程封闭与「校验单点 = `archi::validate_schema`」**零改动** |
| `.../src-tauri/src/commands/archi/mod.rs` | **仅注释随动且修正假陈述**（本轮回溯补登）：`archi_api_check_inner` 的「冷启动态（应生成集只含 `INDEX.toml`）仍 `Ok` 且 `missing` 照实报」改为「冷启动态应生成集为空 ⇒ 三列全空是正确读数」；命令行为、出参四键与 `Err` 面**零改动**；同文件「三类差异」一词保留（差异列仍 `mismatched` / `orphaned` / `missing` 三列） |
| `.dev-team/architecture/graph/model/01-app.toml` … `06-frontend.toml` | 六行机械适配（§九）；元素 / 关系计数不变（54 / 127） |
| `.dev-team/architecture/graph/INDEX.toml` | **删除**（`git rm`，必须与代码删除同批） |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Backend/Infra/ArchiRuntime.schema.json` | **零 op 增删**（`Archi.schema.json` 零改动；`Foundation.schema.json` 仅**三段** description 重写，属下游契约相位） |
| `.dev-team/architecture/config.json` | 零改动（`pathRules` 缺省即全开，本仓存量 0 违例） |
| `AGENT.md` / `CLAUDE.md` | 各删 1 行 `INDEX.toml` 提及（与 `openspec/specs/**` 的机械替换同批） |
| `packages/desktop/package.json` | `version` +1 patch（`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动） |
| `packages/desktop/src/types/generated/bindings.ts` / `.zod.ts` | `bindings:export` 重导：`ElementKind` 4→3、`EntryVia` 离场、`EntryAbsence` 进场、`ArchiInterfaceAsset.categories` 进场 |
| `packages/desktop/src/views/architecture/components/dashboard/element-tree.tsx` | 删 `domain` 的 `NetworkIcon` 分支（改判 `composite`） |
| `packages/desktop/src/views/architecture/components/dashboard/file-tree.tsx` | 删 `ambiguous` 的行名与徽章两分支及「词表五值」注释（`FileTreeMark` 五值 → 四值；本仓该值预期恒 0，零用户可见行为变化）；`lib/marks.ts` 已核实零 `FileTreeMark` 分支（该文件只承载 `EdgeMark` 视觉映射）⇒ **零 diff，实现期须说明** |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 上区「两类差异」；删 `enabled = false` 分支（**已核实当前文件零 `enabled` ⇒ 该半句零 diff，实现期须说明**）与 `contract-panel.tsx:268` 的 `INDEX.toml` 冷启动注释（改为「应生成集为空 ⇒ 三列全空是正确读数」）；零第二份判据 |

### 测试文件

| 文件 | 用例 |
|---|---|
| `.../archi/src/parse/toml_test.rs` | `entry = "none"` 合法；`entry = "a"` / `entry = [..]` / `entry = "../x.rs"` / `entry = ""` 各 `invalidValue` |
| `.../archi/src/graph_test.rs` | `entryOutsidePath`：entry 落在 `path` 之外 ⇒ 诊断 + message 点名越界目标；`duplicatePath`：同根 / 同入口各一条 + message 分指对象 + 双方 FQN；`diagnostics` 计数 11 |
| `.../archi/src/api/paths_test.rs` | 三态（未声明 / `"none"` / 有值）；`EntryProblem` 恰两值（`OutsidePath` / `Duplicated` 零命中）；`entry_candidates` 零命中；`generated_path` 恒 `<entry 目录>/<entry 主干>.i.<ext>` |
| `.../archi/src/scan/owner_test.rs` | `crates/infra/archi/src/lib.i.rs` ⇒ `Backend.Infra.ArchiRuntime`（entry-keyed，不经 `path`）；`strip_candidates` 零命中；`Owner::Ambiguous` 零命中 |
| `.../archi/src/scan/mod_test.rs` | 9 处 `Owner::Ambiguous` / `ArchiDriftKind::AmbiguousOwner` / `FileTreeMark::ambiguous` 断言面收敛：`归属不确定零成因特判` 改写为 `Owner` 两态 + `FileTreeMark` 四值；同根扫描场景改判「同根在装载期停摆、扫描面不构造该形态」；`ambiguousOwner` 零命中 |
| `.../archi/src/api/extract/mod_test.rs` | `extract_element闭包同元素约束四值` 的第四臂（`Owner::Ambiguous`）删除——四值收三值（本子树 / 他元素 / 无主），注释面去 `Owner::Ambiguous` |
| `.../archi/src/tree_test.rs` | `ambiguous` 语料三处（`:424` / `:451` / `:1209`）改判：同根 / 同入口 ⇒ `file_tree` 返回结构诊断（`duplicatePath`）而非标记值；`FileTreeMark::ALL` 四值、`Owner` 两态；删变体而不改该文件即编译红 |
| `.../archi/src/api/check_test.rs` | 未声明 ⇒ 1 条 `apiEntryMissing` warn + 零 `.i`；`"none"` ⇒ 零 finding + 零 `.i`；`api = none` 元素不再豁免（`entry` 未声明时同样报）；原四判据文案用例（`Malformed` / `OutsidePath` / `NotOnDisk` / `Duplicated`）收为两值——`OutsidePath` / `Duplicated` 由装载期停摆拦下、检查期零命中 |
| `.../archi/src/drift/mod_test.rs` | `siblingOverlap` / `ancestorContainment` 各一正例一反例；`pathRules.disabled` 命中 ⇒ 零 warn；`ambiguousOwner` 零命中；`noPath` 只对 `package` / `module`；`assets_hash` 三类 |
| `.../archi/src/drift/config_test.rs` | 第三键解析；非法 `rule` ⇒ `Err` 并列全合法值；缺 `reason` / 空白 `reason` ⇒ `Err`；未知键 ⇒ `Err` |
| `.../archi/src/drift/report_test.rs` | `ArchiDriftKind::ALL` 7 → 8、`DiagnosticKind::ALL` 9 → 11；`drift_severity` 逐值表随 `ArchiDriftKind::ALL`（删 `AmbiguousOwner` 行、补两新值）；`drift_fix_scope` 八行对表（长度即红灯） |
| `.../archi/src/dto_test.rs` | `entry = "none"` ⇒ `absence = "disabled"` + `problem = null` + `path = null`；未声明 ⇒ `absence = "undeclared"` + `problem` 非空；`ElementKind::ALL` 长度 3；`FileTreeMark::ALL` 长度 4；`DiagnosticKind::ALL` 长度 11；`EntryAbsence::ALL` 长度 2；`EntryVia` 零命中 |
| `.../archi/src/edit/warnings_test.rs` | 第 6 条：同根 / 同入口各产一条 `duplicatePath` warning；只改 `summary` 零条；多 `path` 元素自身不误报 |
| `.../archi/src/api/mod_test.rs` / `schema_test.rs` / `diff_test.rs` | `INDEX` 符号零命中；应生成集两类；孤儿扫描不再枚举 `graph/INDEX.toml`；`categories` 六键分布与 `def_shape` 同源；`EntryProblem` 两值逐值对拍 `check` 与 `entry_problem_reason` 两处文案（`OutsidePath` / `Duplicated` 零命中） |
| `.../archi/tests/vocabulary_test.rs` | `ElementKind::ALL` 3 / `DiagnosticKind::ALL` 11 / `ArchiDriftKind::ALL` 8 / `FileTreeMark::ALL` 4 / `EntryAbsence::ALL` 2；三面词汇对拍 |
| `.../crates/core/foundation/src/layout/mod_test.rs` | 既有派生断言逐字保留；新增「`graph/` 一级只住 `model/`」的目录树读数（仓内实测）——`archi_graph_dir` 的返回值不因 doc 换面而变化 |
| `.../crates/infra/archi/src/runner_test.rs` | 取段四态中 `ambiguousOwner` 一臂换成 `siblingOverlap`（`errors` / 登记层）；`FIX_HINT` 单源锚保留 |
| `.../crates/infra/agent/src/archi_knowledge_test.rs` | 知识文本 `kind` 三值与 `ALL` 同序；`INDEX` 零命中；`entry` 三态句在场 |
| `.../crates/infra/agent/src/sdk/archi_tool_test.rs` | scaffold 三值与 `entry` 三态注释、缺省 kind `composite`；`archi_module` 的 `absence` 两值（`undeclared` / `disabled`）与 `null` 投影三态；`archi_generate` 不写 `INDEX.toml` |
| `.../crates/infra/agent/src/sdk/mount_test.rs` | `archi_api` 描述的「两类生成物」与冷启动空集 needle；`archi_scaffold` 的「省略取 `composite`」；`archi_module` 的 `absence` / `categories` 措辞；`INDEX.toml` / `via` / `domain` 零命中 |
| `.../src-tauri/src/bindings/mod_test.rs` | DTO 清单：`EntryAbsence` 进场 / `EntryVia` 离场；`ArchiInterfaceAsset` 字段随动（清单成员数不变） |
| `packages/desktop/src/views/architecture/**/element-tree.test.tsx` 等 | `domain` 夹具 → `composite`；`resolvedEntry` 字面量补 `absence`；`file-tree.test.tsx` / `use-archi-file-tree.test.ts` / `architecture-panel.test.tsx` 的 `mark: 'ambiguous'` 夹具删除（`FileTreeMark` 四值） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx` | 冷启动用例由「`missing = ['INDEX.toml']` 列一条」改为「三列全空 + 下区 `schemaMissing` 计数」；`enabled` / 「接口面未启用」零命中断言保留 |

### 架构契约资产（模块文档本相位落初稿；接口定义归下游契约相位；裁定记录随模型同批）

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 初稿：①「不变量」补 `path` = 覆盖范围、`entry` = 唯一出入口（三态）、I4 / I7 / I8 停摆、`.i` 归属 entry-keyed；②「契约面」补生成物两类、`INDEX.toml` 退役与 `categories` 落点；③「类型」补 `EntryAbsence` 两值（`undeclared` / `disabled`，`null` 属投影三态而非枚举值；不下线面细节）；④ 记 `degraded` 计数随索引退役。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 初稿：「不变量」补判据归位（停摆只出装载期、warn 只出检查期）、根唯一闸删除（`elements_of` 已 fail-closed）、反馈取段随 `ArchiDriftKind` 八值。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 初稿（前端呈现面的两处事实随本变更失效，同批改）：①「左栏三视图 · 元素视图」的「四种 kind 各有图标（package / domain / module / composite）」→ **三种**（`package` / `module` / `composite`）；②「文件视图的三个归属标记」→ **两个**（`elementRoot` / `containsElements`），并写明「多归属」徽章随同根 / 同入口改判装载期停摆而退役（`FileTreeMark` 五值 → 四值，归属面只剩有主 / 无主）。其余段落逐字保留 |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | **实现相位同批校正**（理由文档；与六行模型适配同一批落地——`repo-archi-model` 的「计数复述单源」要求同一次模型改动内同步；本相位只登记不改文）：§2「业务聚合容器 `kind = "domain"`」与 §3「六个容器按语义分两组（`composite` 纯分组组 / `domain` 业务聚合组）」改为**六个容器全 `composite`**；§3「`Desktop.Components.Agent` 入口由入口解析链的 ③ 命中目录内 `index.tsx`」删候选句（候选派生已删，该元素本批不声明 `entry` ⇒ 计入 41 条账）；§7「`Desktop.GeneratedBindings` …零 `entry`」改 `entry = "none"`；**§1 / §9 同批同步**：元素 54 / 关系 127 逐字不变（本变更零计数变化），§9 补入口面账本（`apiEntryMissing` 41 = 48 个 `path` 非空元素 − 6 显式 − 1 `"none"`）。MUST NOT 改 §4–§6 / §8 的判据散文与 §9 的「留痕」历史段 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **零改动**（入口解析链与两新诊断是进程内 / 图面事实，不进 op 面） |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.schema.json` | **零改动**（`LocalArchiCheck` / `file_stem` 见证行不变） |
| `.dev-team/architecture/models/Backend/Core/Foundation.schema.json` | **下游契约相位**重写**三段** description（`archi_rel_dir` / `archi_models_rel_dir` / `archi_graph_rel_dir` 删「契约索引」措辞与随索引而去的消费者句——`archi_models_rel_dir` 的「三处在用」相应改为两处）；本相位零 op 增删（9 op 名集不变） |
| `.dev-team/architecture/graph/model/*.toml` | **零拓扑改动**（零元素 / 零关系）；六行登记适配（`kind` / `entry`）按下表由登记相位定稿 |
| 生成物 `.i.rs` / `.i.ts` | **零导出变化 ⇒ 逐字节不变**；本相位 MUST NOT 调 `archi_generate` |

### 不要修改

| 对象 | 理由 |
|---|---|
| `.../archi/src/scan/exclude.rs` 与 `OwnerIndex::normalize` / `prefix_matches` | 归一与排除矩阵逐字不动；归属语义只换「剥离候选」一处 |
| `.../archi/src/edit/{apply,layout,messages}.rs` | 文本层、写入序规范化与 `EditErrorKind` 23 值零改动 |
| `.../archi/src/api/{contract,emit/**}` | 渲染 / 写闸规则零改动；改它们会污染「4 份 `.i.rs` 逐字节不变」（`api/extract/mod.rs` 只改 `Owner` 匹配臂，见实现文件表，不属此列） |
| `.../crates/core/orchestration/**` | 步序 / 端口零改动 |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |
| `.dev-team/architecture/graph/model/*.toml` 的**拓扑** | 本 change 零元素 / 零关系 |
| `.dev-team/architecture/decisions/0002-contract-dir-mirrors-fqn-layers.md` | 历史决策记录（两处 `INDEX.toml` 句记的是该次变更的索引动作）；与 `0001` 不同——`0001` 是模型判据的活文本，必须同批换面，`0002` 是过去某次变更的留痕，MUST NOT 改写 |

### 已知存量 spec 漂移（本变更不修，点名以免被当成新引入）

| 位置 | 现状 | 处置 |
|---|---|---|
| `repo-archi-model:32`「计数复述单源」 | 写着 55 / 129 与 `05` 3/3，与同文件 54 / 127 与 `05` 2/1 自相矛盾 | 本 delta 只把「本变更零计数变化」的括注改为 54 / 127；历史残句按 spec 清洗轮处理 |
| `repo-archi-model`「图自洽」读数 | 36 / 38 条 `docMissing` 并存 | 本 delta 统一为本相位 `archi_drift` 实测 35（同批读数：`schemaMissing` 33 / `apiUndeclared` 12 / 元素 54 / 关系 127）；不追改其它 cap 的历史读数 |
| `desktop-archi-contract-panel`「两轴并列」 | 仍写 `enabled = false` 态（`enabled` 已退役） | 本 delta 顺手删除该态（它同时受本变更「冷启动空集」影响） |
| `desktop-frontend-module-entry:129` | before 块含 `kind = "domain"` | 保留（历史决策记录，不是活规则） |
| `desktop-archi-api` Module Contract 历史行 | 多处 `INDEX.toml` 列 | 保留（历史增量留档）；活规则由本 delta 换面 |
| `desktop-archi-api-check`「十判据的定义与求值互斥顺序」 | 基线内部编号错指两处（`⑤ 的判定… entry_state` 应为 `②`；scenario「entry 优先互斥」的 `（④）` 应为 `②`） | 本 delta 随求值顺序换面同批修正（`⑤` → `ⓒ`，scenario 改写为「入口不可用不遮蔽实现段」） |

---

## 验收标准

1. **AC-1 · `path` 语义单点**：`path.first()` 在入口派生面零命中（源码反向断言）；唯一残留是 `module_name(path.first())`；`normalize_root` 恰一处；`package` 两条 `path` 仍 `invalidValue` 且第 2 条定位。
2. **AC-2 · `entry` 三态**：未声明 ⇒ `Absent(Undeclared)` + 1 条 `apiEntryMissing` warn + 零 `.i`；`"none"` ⇒ `Absent(Disabled)` + 零 finding + 零 `.i`；有值 ⇒ `Resolved` + `.i` 在应生成集；`EntryProblem` 恰两值（`OutsidePath` / `Duplicated` 零命中）；`entry` 值面四类非法各 `invalidValue`。
3. **AC-3 · 装载期停摆两判据**：`entryOutsidePath` 与 `duplicatePath` 各一正例，`graph_view` 的 `elements` / `relations` 清空；同根与同入口 message 分指对象；`duplicatePath` 双方 FQN 点名。
4. **AC-4 · `.i` 归属 entry-keyed**：`crates/infra/archi/src/lib.i.rs` 归 `Backend.Infra.ArchiRuntime`；`strip_candidates` / `OwnerEntry.stem` / `Owner::Ambiguous` 三符号零命中；`Owner` 恰两变体（`Element { fqn }` / `None`）且**无 `ALL` 常量、无 `as_str`**——它是进程内派生态、不出线，故 `Owner::ALL` 在全仓零命中且 MUST NOT 为断言而新增该常量；消费侧三处匹配臂（`scan/owner.rs` 的 `resolve`、`api/extract/mod.rs` 的 `reexport_ok`、`tree.rs` 的 `mark_of`）各恰两支、零 `_ =>` 兜底掩盖。词汇长度的机械锚只适用于出线 / 报告面枚举（`ElementKind` / `DiagnosticKind` / `ArchiDriftKind` / `FileTreeMark` / `EntryAbsence`）。
5. **AC-5 · `api = none` 豁免删除与入口债不遮蔽**：同一 `api = none` 元素在 `entry` 未声明时产 `apiEntryMissing`；写 `entry = "none"` 后零 finding；`schemaMissing` 的 `api = declared` 元素同样产 `apiEntryMissing`（并列段 ⓒ，不被实现段 ① 短路遮蔽）；`EntryState` 的 doc 不再出现「用 `api = none` 冒充」的禁令被违反。
6. **AC-6 · 词汇长度**：`ElementKind::ALL` = 3、`DiagnosticKind::ALL` = 11、`ArchiDriftKind::ALL` = 8、`FileTreeMark::ALL` = 4、`EntryAbsence::ALL` = 2、`EntryVia` 零命中；`ALL` 与 `as_str` 双向对拍；`domain` 在产品源码与知识文本零命中。
7. **AC-7 · `INDEX.toml` 全删**：文件不在盘、`INDEX_FILE_NAME` / `build_index` / `index_entries` / `IndexEntry` / `categories_of` 五符号零命中；`collect_assets` 三类；`assets_hash` 改三类资产；孤儿扫描不再有索引根；**三处「`INDEX.toml` 是生成物」的陈述零命中**——`crates/infra/agent/src/compose.rs:314`、`crates/infra/agent/src/sdk/tools.rs:448`、`src-tauri/src/commands/archi/mod.rs:257`（末者在改动前是**假陈述**：应生成集已不含索引，改后为「应生成集为空 ⇒ 三列全空是正确读数」）。三处只改措辞，锁面 glob / 写闸射程 / 命令行为与出参四键逐字不变。
8. **AC-8 · 能力搬位不净损失**：`ArchiInterfaceAsset.categories` 六键分布与 `def_shape` 逐项同源（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`）；`archi_module` 响应可读；`bindings:export` 含该字段。
9. **AC-9 · 投影三态（`absence` 两值 + `null`）**：`entry = "none"` ⇒ `resolvedEntry = { path: null, absence: "disabled", problem: null }`；未声明 ⇒ `absence: "undeclared"` + `problem` 非空；有值 ⇒ `path` 非空 + `absence: null`；`EntryAbsence::ALL` 恰两值、MUST NOT 出现第三值；`EntryVia` 在 bindings 零命中。
10. **AC-10 · 范围不变式**：I5 / I6 各一 warn 用例；`pathRules.disabled` 命中 ⇒ 零 warn 且归属零变化；缺 `reason` / 非法 `rule` ⇒ `Err`；I1–I10 每条至少一个 scenario 或测试锚。
11. **AC-11 · 六行数据适配与读数（按实测收口，理由见 §十一）**：元素 54 / 关系 127 不变；`diagnostics = []`；`apiEntryMissing` = **41**（warn）、`docMissing` = **35**、`orphaned` / `mismatched` / `missing` = 0；顶层 `warnings` = **92**（存量、本变更零改动：`unfulfilledDeclaration` 50 + `undeclaredDependency` 42）、`model.warnings` = 0；**`status = warnings`**、`passed = true`（`warn` 档不抬 `passed`；但 `warnings[]` 非空 ⇒ `desktop-archi-drift` 的推导序先命中 `warnings`，`clean` 在本仓不可达，MUST NOT 写成目标值）；`modelHash` 变（6 行）+ 4 份 `.i.rs` 逐字节不变。基线读数（`reports/archi/20261203T0417543709871Z.json` 实测：`errors` 0 / `warnings` 92 / `apiFindings` 80 = `docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12 / `structuralErrors` [] / `status = warnings`；元素 54 / 关系 127）。**记账项（不作为失败判据）**：`apiUndeclared` 预期 12 → 4——4 个 crate 补 `entry` 后导出集照取；8 个前端 schema 元素进入 `Absent(Undeclared)` ⇒ 导出集为空且 schema 留白 ⇒ 该判据自然归零（口径见 design Q-9，属 39 条治理债的可见后果，不是判据回归）。
12. **AC-12 · `entry = "none"` 单点**：`Desktop.GeneratedBindings` 恰零 `apiEntryMissing`、零 `.i`。
13. **AC-13 · spec delta 形态**：`specs/` 恰十二本；每个 MODIFIED 块为基线整段拷贝后改（diff 只含本提案声明的差异，未丢未冲突 scenario）；REMOVED 附 Reason 与 Migration；每个 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（恰 4 个 `#`）；每本含 `## Module Contract`；机械随动（`INDEX.toml` 的 98 处 / 11 本 spec、`graph/model` 88 处）逐条登记在对应 Module Contract，MUST NOT 留成「只删约束不携文本」；各本 Module Contract 的 `status` / `passed` 读数与 AC-11 同口径（`warnings` / `true`）——`clean` 只允许出现在推导序与词汇列举里，MUST NOT 被写成目标读数（第二次回溯的落点即 `desktop-archi-api-check` 的两行）。
14. **AC-14 · 版本与改动集（逐行销账，不按表外反推）**：「变更范围」五张表每行 MUST 有对应改动或实现期说明（**表内零 diff 须说明**：该分支已不存在 / 该字段已退役 / 该文件零字节变化，并给出核实依据——如 `contract-panel.tsx` 行的 `enabled` 半句、`file-tree.tsx` 行内的 `lib/marks.ts`、`archi_knowledge.rs` 行；「架构契约资产」表的 `0001-model-granularity.md` 同批校正行 §2 / §3 / §7 / §9 亦按此判）；`git status` 出现表外文件时 MUST NOT 直接判误改——先按本 change 的 spec delta 逐条对照：delta 要求改的 MUST 补登进表（漏登是清单缺陷，见 R17），delta 未要求的才判误改。同批：`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` zero-touch。
15. **AC-15 · 零拓扑改动**：六个模型文件的元素 / 关系条目数与方向不变（`archi_drift` 的 entries 零新增零删除）；本相位 `archi_element` / `archi_relation` 零调用。
16. **AC-16 · 本相位禁令**：零 `.schema.json` 写入、零 `archi_generate` 调用、零生成物字节变化。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R1 | **41 条 `apiEntryMissing` 叠加存量 92 条 `warnings` 让报告更吵**，可能掩盖新出现的真问题 | 全 warn、不进 `passed`；状态词本就 `warnings`（存量 `unfulfilledDeclaration` 50 + `undeclaredDependency` 42），本变更**不改状态词** ⇒ MUST NOT 拿状态词当「本变更引入噪音」的证据，也 MUST NOT 在本 change 加一次性基线豁免清单（那是另一件事）；报告侧可按 `kind` 折叠 |
| R2 | **`entry = "none"` 与 `api = none` 再次被混用** | spec 写明两者正交（四种组合都合法）；`api = none` 不再豁免入口判据，混用的代价立刻可见 |
| R3 | **I8 并入 `duplicatePath` 让一个词承载两类对象** | message 必须分指「重复的 `path`」/「重复的 `entry`」并点名双方 FQN；测试断言两个 message 片段的区分度；禁止按 `kind` 猜对象 |
| R4 | **I7 从生成闸搬到装载期，写面第 6 条 warning 成为唯一即时提示** | 写面 `load_model` 只查 parser 诊断，不查图诊断 ⇒ 写回仍可能造出停摆模型；第 6 条用同一诊断词即时提示（`duplicatePath`），下一次装载 / 生成 / 门禁都会停摆 |
| R5 | **`path.first()` 的 `module_name` 残留被误删** | spec 明写「`path` 首条 = Rust 透传命名的主根，与入口无关」；删除它会让 `crate::<末段>` 与 crate 名诊断失效 |
| R6 | **`degraded` 计数面消失** | 词表与校验保留；计数若需要，按 `categories` 的同一路径补进接口资产（一条 DTO 字段比恢复整个索引便宜） |
| R7 | **`domain` 退役后前端 / 夹具仍有分支** | `element-tree.tsx` 的 `NetworkIcon` 分支与 8 处测试 fixture 同批改；`ElementKind` union 4→3 由 `bindings:export` 强制暴露 |
| R8 | **`pathRules` 开关被当永久豁免** | `reason` 必填非空白 + 形状与 `ignore` 同族；`off` 只关报告不改判定；`disabled` 是减项（空 = 全开） |
| R9 | **spec 机械替换量巨大**（98 / 11 本 + 88 / 16 本） | 按 spec 文件分批提交，每批跑一次测试；机械随动逐条登记在 Module Contract，规则换面走 MODIFIED 整段拷贝 |
| R10 | **本仓存量 spec 读数自相矛盾（55/129、36/38）** | 只修受本变更影响的读数（54/127、35）；其余归 spec 清洗轮，避免把无关 diff 混进本 change 的信号 |
| R11 | **`ArchiResolvedEntry.via` 移除影响前端** | 前端当前不读该字段（已核实）；3 处测试 fixture 随动；`EntryAbsence` 才是真正需要出线的信息 |
| R12 | **写面第 6 条与装载期诊断同词不同面** | 两处都取 `DiagnosticKind::duplicatePath.as_str()`，message 各自单点（写面第二人称 / 装载期第三人称），MUST NOT 复用 `entry_problem_reason` |
| R13 | **`workspace_render` 闸删除被误读为「防护变弱」** | `elements_of` 在 `graph.diagnostics` 非空时已 fail-closed；闸是不可达的第二道；删除是「每条判据一个机制」，不是撤防 |
| R14 | **4 份 `.i.rs` 依赖「落点规则未变」** | 入口补的是既存 `src/lib.rs`，生成物路径 `<entry 目录>/<entry 主干>.i.rs` 与原落点逐字相同；AC-11 以逐字节不变背书 |
| R15 | **`entry` 值面校验拒绝外部工作区的旧模型** | 只拒「非法形态」（无扩展名 / `..` / 数组），不要求 `entry` 必填；旧模型缺 `entry` 仍可装载（warn 面） |
| R16 | **本 change 自身触碰 `INDEX.toml` 删除的时序** | 代码删除与 `git rm` 必须同批：删掉 `api_dir_artifacts` 后，遗留索引既不在应生成集也不在枚举集，没有判据能再发现它 |
| R17 | **契约资产清单与 delta 不同步**（本轮回溯的根因，连续两轮）：上一轮漏登 `0001` 裁定记录 / `Desktop/Views/Architecture.md` / `Foundation.schema.json` 三段 / `file-tree.tsx`；本轮复核再补四处 delta 已要求、清单却漏登的落点——`tree.rs`（`:145` / `:150` 持有 `FileTreeMark::Ambiguous` / `Owner::Ambiguous`，删变体即编译失败）、`tree_test.rs`（`:424` / `:451` / `:1209` 断言该值）、`layout/mod_test.rs`（spec 要求新增 `graph/` 一级读数）、`contract-panel.tsx`（spec 要求删 `enabled = false` 与 `INDEX.toml` 冷启动说明）；同一类漏登另补 `drift/report.rs` / `drift/report_test.rs` / `contract-panel.test.tsx`（随 `ArchiDriftKind` 八值与「冷启动空集」）与 `api/extract/mod.rs` / `api/extract/mod_test.rs` / `scan/mod_test.rs`（`Owner` 两态后残留的匹配臂与断言面——前者原被「不要修改」误圈，已收窄该行） | 判据统一为**逐行销账**：**delta 要求改的文件 MUST 在五表有行**；**AC-14 的判据是「表内零 diff 须说明」，不是「表外有新文件即误改」**——表外文件按 delta 对照，要求改的补登（漏登是清单缺陷），未要求的才判误改；实现期按 delta 原文逐条对照清单再动手 |
| R18 | **读数口径再次被写回 `clean`**（本轮回溯的根因，与 R17 同类但落在判据面） | 判据统一为实测：`status = warnings` / 顶层 `warnings` = 92（50 + 42）/ `model.warnings` = 0 / `passed = true`。`repo-archi-model` 的「图自洽与停摆禁令」与本文件 AC-11 同批按此口径书写，MUST NOT 再出现「顶层 `warnings` 为空」「`status = clean`」或「抬成 `warnings` 即判据缺陷」——存量 `warn` 不是缺陷，改状态词口径也不是本变更的授权面。同口径覆盖**每一本 delta 的读数措辞**（不止 `repo-archi-model` 与本文件）：第二次回溯的点名落点是 `specs/desktop-archi-api-check/spec.md` 的 Module Contract 两行（`:128` / `:134`），本轮已改为 `warnings` 口径；新增或修改 spec 读数时 MUST 逐处对照本节 |
