# 设计: element-root-uniqueness

> **变更**: `element-root-uniqueness`（元素根唯一：一个判据、三个反馈时刻、一处处置层派生）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md`（§1–§14）、`specs/` 八本能力 delta（`desktop-archi-api` / `desktop-archi-drift` / `desktop-archi-gate` / `desktop-archi-model` / `desktop-archi-agent` / `desktop-change-orchestration` / `desktop-phase-prompts` / `desktop-archi-file-tree`）
> **性质**: **一条判据（元素根唯一）落进三个反馈时刻**——写面提示（`archi_element` 的 `warnings`）/ 生成前置闸（`workspace_render` 的 `Err`）/ 门禁升档（`ambiguousOwner` 进 `errors[]` 并聚合）；连带把「反馈文本按哪个对象给落点」由**按桶取段**改成**按判据类别派生的层（拓扑 / 登记）**。零 DTO / 零绑定 / 零生成物 / 零模型字节 / 零角色 md。
> **模型面**: **零 delta**——不调用 `archi_element` / `archi_relation`。落笔前实测（本 worktree 的 `graph/model/*.toml`，`tomllib` 直接读）：**54 元素 / 127 关系 / 52 条 `path` 串 / 52 个唯一归一根 / 重复根 0 处**；多 `path` 是存量常态（`Desktop.Shell` 五条）；当归一前缀计，**父子嵌套 60 对**（故「前缀嵌套不报」是必须的口径，不是可选）。`archi_drift` 当前读数：`status = clean`、`passed = true`、`errors = 0` / `warnings = 0` / `apiFindings = 35`（全 `docMissing`）；`archi_api check` 三类差异全空 ⇒ 落地前后两份读数都应是「零新增红」。
> **契约资产实况**: 两份模块文档的两处理由段已在工作树落地（`Backend/Core/Archi.md` 的面地图 / 不变量 / 契约面四处、`Backend/Infra/ArchiRuntime.md` 的处置提示段）；本设计**已追加两句**——写面事实来源（C8 / D-8）与「导出型类型的 doc 属线面文本」的绑定边界（C8 / D-11），其余逐字不动。**零 schema 改动**（`Archi.schema.json` / `ArchiRuntime.schema.json`）、**零模型 TOML 改动**、**零生成物字节改动**——本相位不调 `archi_generate`。
> **绑定面收口（本轮回溯裁决 ②）**: `ArchiDriftKind::AmbiguousOwner` 的**变体 doc 不加句**。该枚举派生 `specta::Type`，变体 doc 就是 `packages/desktop/src/types/generated/bindings.ts` 的 JSDoc 源——补句后 `bindings:export` 必然再生该文件（实测该变体 8+/1− 行），与「零绑定 / 零生成物」的验收面直接冲突。判据理由改落**非导出项**：`drift_severity` 的函数 doc（函数不参与 specta 注册，零线面）。`bindings.ts` / `bindings.zod.ts` 因此逐字节回到 HEAD，`bindings:export` 不作为改动步骤（D-11）。
> **落笔顺序**: 拓扑与接触面都是零 delta ⇒ 落笔退化为 **判据单点（C1）→ 生成闸（C2）→ 处置层派生与档位（C3）→ 聚合与分桶（C4 / C5）→ 写面提示（C6）→ 反馈取段（C7）→ 承载面与版本（C8）**；两条硬约束——C3 必须早于 C7（取段消费 `FixScope`），C6 必须晚于 C3（写面的档位注释要引用新的分叉事实）。delta spec 已钉死口径、闸位、档位与两段提示的字面量；本设计只定**实现口径**：三处投影怎么取事实、写面的事实源是哪一份模型、聚合的键是什么、两段提示的固定序从哪来。

---

## 架构组件 (Architecture Components)

### C1 · 判据单点（`core/archi/src/api/paths.rs`，改）

- **职责**：元素根的**跨元素唯一性**判据的唯一实现。输入不是一个「元素表类型」，而是「FQN + `path` 列表」的迭代器——让两个消费面（渲染侧的元素表、写面已装载的模型）各自投影一行即可复用，MUST NOT 任一方另建元素表。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`（落点：`checked_root` 之后，紧邻它消费的归一单点）。
- **依赖**：本文件既有的 `normalize_root` / `checked_root` / `is_repo_relative`（归一与形态判据，**MUST NOT 出现第二份 trim / 前缀比较 / 去扩展名**）；`std::collections::{BTreeMap, BTreeSet}`。crate 内零依赖新增：`paths` 仍是 `api` 的地基层，不反向依赖 `contract` / `scan`。
- **技术**：
  - `pub(crate) struct RootConflict { pub path: String, pub fqns: Vec<String> }`——`path` 是**归一后**的根，`fqns` 是字典序去重的 FQN 集；进程内类型，零 serde / 零 specta / 零线面（先例：`is_rust_keyword` 同款登记、不计入公共 API）。
  - `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>`：逐元素逐条 `path` → `checked_root`（`None` 即跳过：派生不出入口，既不产生成物也不产歧义）→ `BTreeMap<String, BTreeSet<String>>` 归组 → 收集 `len ≥ 2` → 按归一根字典序出线。**同元素重复声明同一条根不报**是个推论而非特判：`BTreeSet` 按 FQN 去重，集合大小仍为 1。
  - 六条口径的实现位置（全部落在这一段 30 行内，零分支森林）：非法形态 = `checked_root` 的 `None` 臂；同元素重复 = `BTreeSet`；前缀嵌套 = **不做前缀比较**（只有全等才是同一条根）；不同 `entry` 仍报 = 判据**不读** `entry`；三写法归一 = 只有 `checked_root` 一条归一链；目录型 / 文件型主干重合 = 归一**不去扩展名**（`Model.path` 的原文形态差异因此保留，两条根不相等）。

### C2 · 生成前置闸（`core/archi/src/api/render.rs`，改；`api/mod.rs`，doc 一行）

- **职责**：在渲染批入口把「模型自相矛盾」挡在读 schema 之前——同根 + 同约定入口 ⇒ 候选集相同 ⇒ 双方互相判 `EntryState::Invalid(Duplicated)` ⇒ `render_all` 对双方都跳过 ⇒ **双双零生成物**（比覆盖更隐蔽）。
- **文件**：`.../core/archi/src/api/render.rs`（闸体 + 文案装配私有函数）、`.../core/archi/src/api/mod.rs`（`ApiError::Element` 的 doc 补一句成因）。
- **依赖**：`elements_of`（模型结构诊断 fail-closed 的既有前置）、`paths::duplicate_root`（C1）、`ApiError`（封闭三值，零新变体）、`load_contracts` / `render_all`（**零改动**）。零新依赖边：本文件已经在 `api` 内。
- **技术**：
  - 装配序钉死为 `elements_of(root)?` → **`duplicate_root(elements.iter().map(|element| (element.fqn.as_str(), element.path.as_slice())))`** → 冲突非空即 `Err(ApiError::Element(root_conflict_message(&conflicts)))` → `load_contracts(root, &elements)?` → `render_all(root, &snapshot)`。**闸不进 `elements_of`**（否则 `bootstrap` 与 `api_ref` 一并 `Err`——起草不许被模型错误阻断）；**闸不进 `render_all`**（它是纯函数：输入快照、输出应生成集）；**闸不晚于 `load_contracts`**（读一遍 schema 才发现模型坏是白读）。
  - 文案三行：首行「元素根重复（共 N 处）：」、逐处「`<path>` 由 `A` / `B` 同时声明」（两侧 FQN 用 ` / ` 连接、顺序取 `RootConflict.fqns` 的字典序）、末行「两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；改模型，不要改实现」。**不截断**（重复根罕见，且口径已保证「同元素多 `path`」不误报）。
  - 四条消费路径（`archi_generate` 工具 / `ApiGenerate` 步 / `api::artifact_check` 的两个消费方 / 命令层生成）**零改动**——它们都经 `workspace_render`，闸自动生效；MUST NOT 在任一消费面另判一次。

### C3 · 处置层派生（`core/archi/src/drift/report.rs`，改）

- **职责**：把「这条判据该改哪个对象」变成**可编译检查的单点**（`match` 穷尽 ⇒ 新增 `kind` 即编译期红），并让「拓扑 / 登记」两层的分界与自己同一份对象清单、零相位名。同批把 `ambiguousOwner` 的档位从 P2 改 P1。
- **文件**：`.../core/archi/src/drift/report.rs`。
- **依赖**：`ArchiDriftKind` / `ArchiApiFindingKind` / `ApiFindingSeverity` / 私有 `Principle` / `tier`（本文件的既有词汇面）。**crate 内零依赖**：`report` 是最底层词汇面，新增项只吃枚举、零 IO、零判定上下文。
- **技术**：
  - `drift_severity` 的 `AmbiguousOwner` 一行：`ImplementationUndeclared` → `Contradiction`（P1 恒 `Error`，与 `element_has_code` 无关）。其余六条映射与 `tier` / `Principle` 逐字不动。
  - 同批在该**函数 doc** 补一句「两条成因同档、判据不识别成因」——理由落在档位的发生地，且函数不参与 specta 注册、零线面。**MUST NOT 补进 `ArchiDriftKind::AmbiguousOwner` 的变体 doc**：该枚举派生 `specta::Type`，变体 doc 是 `bindings.ts` 的 JSDoc 源，补句会让 `bindings:export` 再生绑定（D-11）。
  - `FixScope`（九值：`ElementExists` / `Kind` / `Hierarchy` / `Relation` / `RelationApis` / `Path` / `Entry` / `Schema` / `Doc`）+ `ALL: [Self; 9]` + `as_str()`（`elementExists` … `doc`）+ `layer(self) -> FixTarget`（唯一派生点：四拓扑 / 五登记）。
  - `FixTarget`（二值：`Topology` / `Registry`）+ `ALL: [Self; 2]` + `as_str()`（`topology` / `registry`）。**`ALL` 的顺序即提示段的固定序**（见 C7）。
  - `drift_fix_scope(ArchiDriftKind) -> FixScope`（七行）与 `api_fix_scope(ArchiApiFindingKind) -> FixScope`（十一行）：与 `severity` / `drift_severity` 同形（**函数**，MUST NOT 做成 `kind` 的方法——方法会让读者以为每条 `kind` 有固定档位）。
  - 两个枚举**零 `Serialize` / 零 `Deserialize` / 零 `specta::Type`**（与私有 `Principle` / `tier` 同类）⇒ 报告 JSON 键集不变、绑定与 `src/types/generated/**` 零 diff、「三组封闭词汇」仍是三组。

### C4 · 归属聚合（`core/archi/src/scan/mod.rs`，改）

- **职责**：`ambiguousOwner` 从「逐文件一条」改为「按候选集一条」——升档到 `errors[]` 之后，一次笔误不再产 N 条 `errors` 冲爆反馈文本（R-2）。
- **文件**：`.../core/archi/src/scan/mod.rs`（归属循环，`Owner::Ambiguous` 分支）。
- **依赖**：`OwnerIndex::owner_of` 的 `Owner::Ambiguous(Vec<String>)`（**已由 `BTreeMap` 产出 ⇒ 字典序去重**，本变更不重排、不另立归一）、`ArchiDriftEntry` / `ArchiDriftOccurrence`（零形状变化）。
- **技术**：
  - 循环内把 `findings.push(…)` 换成 `ambiguous: BTreeMap<Vec<String>, Vec<String>>`（键 = 候选 FQN 集，值 = 命中文件）；`unmatched_files` 仍**逐文件** push（事实投影不聚合，`unmatchedFiles[]` 的长度是验收锚）。
  - 循环结束逐组 push **一条**：`kind = AmbiguousOwner`、`from = to = gate = None`（无元素对条目）、`occurrences` 承载该组全部文件（**不截断**、`line = 0`、`specifier = None`、`type_only = false`）、`message` 点名候选集与文件计数。
  - 组间序由 `BTreeMap` 的键序（候选集字典序）决定、组内序由 `kept` 的既有字典序决定 ⇒ 报告字节确定，零额外排序。
  - **为什么落在这里而不是判定面**：候选 FQN 只在归属循环手里；判定面要聚合只能解析人读 `message`，那是「读第二套事实」（proposal 偏离一）。

### C5 · 分桶（`core/archi/src/drift/mod.rs`，改）

- **职责**：把扫描侧 findings 的落桶交给档位表单点，而不是「整体进 `warnings`」。
- **文件**：`.../core/archi/src/drift/mod.rs`（≈L177 的 `let mut warnings = outcome.findings.clone();`）。
- **依赖**：`report::drift_severity`（C3）、既有 `push_by_tier`（**零改动**：固定桶的两族由调用点直落，P3 家族经它）。
- **技术**：
  - 改为「`errors` / `warnings` 两个空 vec → 逐条 `push_by_tier(&mut errors, &mut warnings, report::drift_severity(entry.kind, false), entry)`」——**通用式**，MUST NOT 写 `match entry.kind` 的临时分支（那会成为档位表的第二份副本）。元素事实位传 `false` 是显式表达「本类判据与元素事实无关」，不是假定元素无代码。
  - `derive_status` / `passed` 三合取 / `status` 推导序 / 词汇长度**零改动**（`errors` 非空本来就抬 `status = errors`）。
  - 同批换面本文件模块头的 P1 / P2 清单（`ambiguousOwner` 从 P2 一行移入 P1 一行），否则注释成假话；`report.rs` 的 `drift_severity` **函数 doc**（非导出项）补一句「两条成因同档、判据不识别成因」——MUST NOT 补进 `ArchiDriftKind::AmbiguousOwner` 的变体 doc（导出型枚举的变体 doc 会经 `bindings:export` 再生 `bindings.ts`，见 D-11）。

### C6 · 写面提示（`core/archi/src/edit/warnings.rs` + `edit/mod.rs`，改）

- **职责**：在**能改模型的那一刻**说出跨元素根冲突；不阻断（写已落盘）。
- **文件**：`.../core/archi/src/edit/warnings.rs`（判据 + 文案）、`.../core/archi/src/edit/mod.rs`（≈L466 的调用实参，一行）。
- **依赖**：`crate::model::{Element, Model}`、`crate::api::paths::duplicate_root`（C1）、`crate::drift::report::{ArchiDriftKind, ApiFindingSeverity}`（既有）、`EditWarning`（三字段形状零改动）。**零 `drift::check`、零 scan、零第二套读盘**。
- **技术**：
  - 签名 `upsert_warnings(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>`；`element` 仍是**写后文件的重解析结果**（既有事实源）。
  - 第 6 条的事实投影（**本设计的关键实现口径，见 D-2**）：投影 = 「`model` 里除本元素外的全部元素」∪「`element`（写后的本元素）」→ `duplicate_root(投影)` → 只要 `fqns` 含本元素 FQN 即产一条（**按冲突根一条，不按对端 FQN 一条**）：`kind = AmbiguousOwner.as_str()`、`severity = "warn"`、`message` 点名两侧 FQN 与归一 `path` + 处置出口。投影是借用视图（`Vec<(&str, &[String])>`），**不复制元素表**。
  - 归入既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）⇒ 只改 `summary` / `gate` / `metadata` / `doc` / `api` 恒不产本条。`delete` 动作不加判据（删掉一侧根正是冲突的解法）。
  - 本地 `drift_severity()` 助手仍返回 `warn`，注释改为「写面只提示不阻断是设计选择」（旧注释「drift 侧两值恒落 `warnings` 桶」在升档后是假话）；文档头「五条」→「六条」。
  - `plan_element_upsert` 的实参补 `model`（该函数开头已 `let model = graph.model();`，零新读盘）。

### C7 · 反馈取段（`crates/infra/archi/src/runner.rs`，改）

- **职责**：末行处置提示的取舍从「按报告的桶」改为「按命中的判据类别派生的层」——今天只含 `pathNotFound` 的报告给的是拓扑段，把「改 `path`」指成「回 proposal 补拓扑声明」。
- **文件**：`packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`（`fix_hint` ≈L247）。
- **依赖**：`archi::drift::report::{drift_fix_scope, api_fix_scope, FixTarget}`（**既有先例**：`infra/agent/src/sdk/archi_drift_view.rs` 已 `use archi::drift::report::ApiFindingSeverity;`、`infra/archi/src/report_test.rs` 已按路径取 `report::…`）⇒ **`archi/src/lib.rs` 与两份 `.schema.json` 零改动**（D-7）。`FIX_HINT` 常量、`TRUNCATED`、`clip`、`compose_text` 的装配与有界性零改动。
- **技术**：
  - `fix_hint(report) -> String`：`FIX_HINT` 按行切段（恰两段），**按 `FixTarget::ALL` 的顺序**逐段判定是否命中（拓扑段在前、登记段在后，与常量行序绑定）→ `join("\n")`；两句皆缺（典型：仅模型结构错）即返回空串、`append_fix_hint` 不追加。
  - 命中判定（私有 `layer_hit(target, report) -> bool`）：`errors` 与 `warnings` 各条目的 `drift_fix_scope(kind).layer()`、`api_findings` 各条目的 `api_fix_scope(kind).layer()`，任一等于 `target` 即命中。**MUST NOT 按 `errors` / `warnings` / `apiFindings` 桶推断**。
  - 两句字面量各恰一处、仍**一个常量**（不拆成两个），既有单源锚断言因此继续成立；`FIX_HINT` 的文档注释把段名对齐 `FixScope` 的两层（零相位名）。

### C8 · 契约资产与承载面（`.dev-team` + `package.json`，改 / 零改）

- **职责**：把理由写到能回答「为什么这样切」的地方，并收口版本纪律与读数留痕。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.md`（**已在工作树**，本设计已追加两句：写面事实来源 + 导出型类型 doc 的线面边界）、`.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`（已在工作树，零追加）、`packages/desktop/package.json`（`version` +1 patch）、`openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md`（新增，落地后首跑读数）。
- **技术**：
  - `Archi.md` 在「同一条模型错误在三个时刻各自说话」那条不变量里补一句**写面事实来源**：写面读的是**写后视图**（重解析文本里的本元素 + 已装载模型的其余元素），用写前快照会「漏掉刚制造的冲突、留住刚消除的冲突」。文档不列导出名。
  - 两份 `.schema.json`、六个模型 TOML、全部 `.i.*` / `INDEX.toml`、`src/types/generated/**`（含 `bindings.ts` / `bindings.zod.ts`）、14 份角色 md、`infra/agent/src/archi-knowledge.md`：**零改动且零调用 `archi_generate`**（零导出 / 零类型形状变化 ⇒ 生成物逐字节不变）。`bindings.ts` 出现任何 diff 即误改（D-11）。
  - `Archi.md` 在「类型」段（处置层枚举那句旁）补一句**反向边界**：已在出线词汇里的类型（派生 specta 的那些）的字段 / 变体 doc 就是绑定文本（`bindings.ts` 的 JSDoc 源）；要零绑定 diff，判据理由写在不导出的函数 / 模块 doc 上，变体 doc 只陈述词义（D-11）。
  - `package.json` `version` 0.7.38 → 0.7.39（`tauri.conf.json` 经 `"../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）。

---

## 变更清单 (Change Inventory)

### 新增文件

| 文件 | 说明 |
|---|---|
| `openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md` | 落地后首次全量检查的读数留痕（AC-13）：重复根数、`ambiguousOwner` 条数与落桶、`errors[]` 组成、`status` / `passed`、`archi_api check` 三类差异。**MUST NOT** 断言为 0 写进 crate 语料 |

> **零新增源文件 / 零新增模块**：判据落既有 `api/paths.rs`，处置层落既有 `drift/report.rs`——两侧都已有同类先例（`is_rust_keyword` / 私有 `Principle`），新建文件会把「同一份判据两个持有者」变成事实。

### 修改文件（实现文件）

| 文件 | 修改内容 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs` | 新增 `RootConflict`（`pub(crate)`）+ `duplicate_root`（泛化入参、`checked_root` 归一、`BTreeMap` 归组、字典序出线）；`is_rust_keyword` 式登记，不计入公共 API；既有 `normalize_root` / `checked_root` / `entry_candidates` / `resolve` / `duplicate_of` 逐字不动 |
| `.../archi/src/api/render.rs` | `workspace_render` 在 `elements_of` 之后、`load_contracts` 之前插根唯一闸（冲突非空 ⇒ `Err(ApiError::Element)`，零生成物、零 schema 读盘）；新增私有 `root_conflict_message`；模块文档头把「fail-closed 来自 `elements_of`」改为两处（结构诊断 ∨ 元素根重复）并写明 `bootstrap` 不在闸内的理由 |
| `.../archi/src/api/mod.rs` | `ApiError::Element` 的 doc 补「∨ 元素根重复（见 `workspace_render`）」——**零新变体**（封闭三值不动）；`elements_of` / `bootstrap` / `api_ref` / `api_ref_of` 零改动 |
| `.../archi/src/drift/report.rs` | `drift_severity` 的 `AmbiguousOwner` 由 P2 改 P1（`Contradiction`）；新增 `FixScope`（九值 + `ALL` + `as_str` + `layer()`）、`FixTarget`（二值 + `ALL` + `as_str`）、`drift_fix_scope`（七行）、`api_fix_scope`（十一行）；`drift_severity` 的**函数 doc**（非导出项）补「两条成因同档、判据不识别成因」——`ArchiDriftKind::AmbiguousOwner` 的变体 doc **回到 HEAD 的单行**（上一轮补句撤回；导出型枚举的变体 doc 是 `bindings.ts` 的 JSDoc 源，补句会再生绑定，D-11）；全部进程内，零 `Serialize` / 零 `specta::Type` / 零报告键 |
| `.../archi/src/drift/mod.rs` | `outcome.findings` 不再整体进 `warnings`：逐条按 `report::drift_severity(entry.kind, false)` 走既有 `push_by_tier`；模块头 P1 / P2 清单换面；`derive_status` / `passed` / 词汇长度零改动 |
| `.../archi/src/scan/mod.rs` | `Owner::Ambiguous` 分支改为按候选集聚组（`BTreeMap<Vec<String>, Vec<String>>`），循环结束逐组 push 一条（`occurrences` 承载全部命中文件、不截断）；`unmatched_files` 逐文件留痕逐字不变；`scan/owner.rs` / `scan/exclude.rs` 零改动 |
| `.../archi/src/edit/warnings.rs` | `upsert_warnings` 增 `model: &Model`；新增第 6 条判据（跨元素根冲突 ⇒ `AmbiguousOwner` / `warn`，按冲突根一条），事实投影 = 「模型除本元素」∪「写后的本元素」；归入既有 `path_induced`；文档头「五条」→「六条」；本地 `drift_severity()` 的注释由「报告也 `warn`」改写为「写面只提示不阻断是设计选择」 |
| `.../archi/src/edit/mod.rs` | ≈L466 的 `upsert_warnings` 调用实参补 `model`（`plan_element_upsert` 已持全模型，零新读盘）；`WriteOutcome` 字段面与其余零改动 |
| `.../crates/infra/archi/src/runner.rs` | `fix_hint` 的取段判据由「按桶」改为「收集 `errors` ∪ `warnings` ∪ `api_findings` 的 `*_fix_scope(kind).layer()`，按 `FixTarget::ALL` 顺序取段」；新增私有 `layer_hit`；`FIX_HINT` 仍一个常量两段、两句字面量各恰一处；`compose_text` 的装配与有界性逐字保留 |
| `packages/desktop/package.json` | `version` 0.7.38 → 0.7.39（见「配置」） |

### 修改文件（测试文件，仅登记改动面；用例归测试相位）

| 文件 | 改动面 |
|---|---|
| `.../archi/src/api/paths_test.rs` | `duplicate_root` 的六条口径 + 前缀嵌套 + 同根不同 `entry` |
| `.../archi/src/api/render_test.rs` | 重复根即 `Err(ApiError::Element)` + 零写盘（字节与 `mtime` 快照）+ 单元素多 `path` 不 `Err` |
| `.../archi/src/drift/report_test.rs` | 档位换面；`FixScope::ALL` 九值 / `FixTarget::ALL` 二值 / `layer()` 分组 / 两张映射表逐行对拍；零 serde 与零报告键的反向断言 |
| `.../archi/src/drift/mod_test.rs` | findings 分桶（`ambiguousOwner` 落 `errors`、`status = errors`） |
| `.../archi/src/scan/mod_test.rs` | 同候选集 N 文件 ⇒ 1 条 + N 个 `occurrences`；`unmatchedFiles[]` 仍 N；两个不同候选集 ⇒ 两条 |
| `.../archi/src/edit/warnings_test.rs` | 第 6 条四例；**既有 36 处引用的机械补参**（35 个调用点 + 1 处单一定义断言） |
| `.../archi/src/edit/mod_test.rs` | 2 处引用的机械补参（1 个调用点 + 1 处 `fn` 类型断言） |
| `.../crates/infra/archi/src/runner_test.rs` | 取段四态 + 仅结构错两句皆无；`FIX_HINT` 单源锚与有界性断言逐字保留 |
| `.../crates/infra/agent/src/archi_knowledge_test.rs` | 骨架七字段族与 `FixScope` 的可指对应（跨 crate 文本断言），骨架字节零变化 |
| `.../crates/infra/agent/src/sdk/archi_tool_test.rs` | 重复根模型下 `archi_generate` / `archi_api(check)` 均 `is_error`、零写盘、`written` 键缺席 |
| `.../archi/tests/vocabulary_test.rs` | **零改动**（三组词汇长度与词面不变）；若受上列改动牵连编译，只做机械随动 |

### 契约资产

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 已在工作树的面地图 / 不变量 / 契约面 / 类型四处；本设计**已追加两句**：写面事实来源（C8 / D-8）与「导出型类型的 doc 属线面文本、理由落非导出项」的反向边界（C8 / D-11）。MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 已在工作树的处置提示段（取段按落点层、不按桶、清单只有两层零相位名）；**零追加** |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Backend/Infra/ArchiRuntime.schema.json` | **零改动**：`duplicate_root` / `RootConflict` 是 `pub(crate)`，`FixScope` / `FixTarget` 是进程内派生态（先例：`is_rust_keyword` 未进 schema） |
| `.dev-team/architecture/graph/model/*.toml` | **零改动**（零元素 / 零关系；52 条 `path` 逐字不动） |
| 生成物（`.i.rs` / `.i.ts` / `INDEX.toml`） | **零字节变化**；本相位 MUST NOT 调 `archi_generate` |
| `packages/desktop/src/types/generated/**`（`bindings.ts` / `bindings.zod.ts`） | **零字节变化**：零 DTO / 零类型形状改动，`ArchiDriftKind` 的变体 doc 保持单行（理由落 `drift_severity` 的函数 doc，D-11）；`bindings.ts` 出现 diff 即误改，本变更不需要 `bindings:export` 作为改动步骤 |

### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `duplicate_root` | `crates/core/archi/src/api/paths.rs` | 新增（`pub(crate)`） | `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>` | 元素根唯一判据单点；归一复用 `checked_root`；非法形态与同元素重复跳过；按归一根字典序 |
| `RootConflict` | 同上 | 新增（`pub(crate)`） | `pub(crate) struct RootConflict { pub path: String, pub fqns: Vec<String> }` | 一处冲突：归一后的根 + 字典序去重 FQN 集 |
| `workspace_render` | `.../api/render.rs` | 修改（签名不变） | `pub fn workspace_render(root: &Path) -> Result<Vec<GeneratedFile>, ApiError>` | 装配序改为 `elements_of` → 根唯一闸 → `load_contracts` → `render_all` |
| `drift_severity` | `.../drift/report.rs` | 修改（签名不变） | `pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity` | `AmbiguousOwner` 的类别由 `ImplementationUndeclared` 改 `Contradiction` |
| `FixScope::as_str` / `FixScope::ALL` / `FixScope::layer` | 同上 | 新增 | `pub fn as_str(self) -> &'static str` / `pub const ALL: [FixScope; 9]` / `pub fn layer(self) -> FixTarget` | 处置对象九值；`layer` 是唯一的层派生点 |
| `FixTarget::as_str` / `FixTarget::ALL` | 同上 | 新增 | `pub fn as_str(self) -> &'static str` / `pub const ALL: [FixTarget; 2]` | 两层；`ALL` 的顺序即提示段的固定序 |
| `drift_fix_scope` | 同上 | 新增 | `pub fn drift_fix_scope(kind: ArchiDriftKind) -> FixScope` | 七行映射（`match` 穷尽） |
| `api_fix_scope` | 同上 | 新增 | `pub fn api_fix_scope(kind: ArchiApiFindingKind) -> FixScope` | 十一行映射（`match` 穷尽） |
| `upsert_warnings` | `.../edit/warnings.rs` | 修改 | `pub fn upsert_warnings(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>` | 参数 +1（已装载的模型）；判据由五条扩为六条 |
| `fix_hint` | `crates/infra/archi/src/runner.rs` | 修改（私有） | `fn fix_hint(report: &ArchiDriftReport) -> String` | 取段判据改为 `*_fix_scope(kind).layer()` 集合，按 `FixTarget::ALL` 固定序 |

> 私有函数（`root_conflict_message` / `layer_hit` / 写面第 6 条判据体）不入上表；`api::artifact_check` / `api::diff::compare` / `api::bootstrap` / `api::api_ref` / `api::api_ref_of` / `archi_generate` 执行体 / `ApiGenerate` 步 / `walk::step_archi_check` 的签名与语义**零改动**（只经 `workspace_render` 与 `fix_hint` 间接换面）。

### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `RootConflict` | `.../api/paths.rs` | 新增 | 进程内；`path` 归一后、`fqns` 字典序去重；零 serde / 零 specta |
| `FixScope` | `.../drift/report.rs` | 新增 | 封闭九值；`Debug, Clone, Copy, PartialEq, Eq`（**无 `Serialize` / `Deserialize` / `specta::Type`**） |
| `FixTarget` | `.../drift/report.rs` | 新增 | 封闭二值；派生集与 `FixScope` 同（`Debug, Clone, Copy, PartialEq, Eq`），零线面 |
| `EditWarning` | `.../edit/warnings.rs` | 零改动 | 三字段（`kind` / `severity` / `message`）形状不变；第 6 条走同一形状 |
| `ArchiDriftKind` / `ArchiApiFindingKind` / `ApiFindingSeverity` / `ArchiDriftEntry` / `ArchiDriftReport` / `ApiError` | 既有文件 | 零改动（`ApiError::Element` 仅 doc） | 三组词汇长度（七 / 十一 / 二）与报告字段面逐字不变 |
| `Model` / `Element` | `.../model.rs` | 零改动 | 被写面第 6 条读取（`fqn` / `path`），字段面不动 |

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | `"0.7.38"` → `"0.7.39"` | 桌面源码改动 +1 patch；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动 |

<!-- 路由 / API 设计：本变更零 IPC、零 HTTP、零新增命令与参数面（`archi_generate` / `archi_api` / `archi_element` 的入参 schema 与描述逐字不变），故整段省略。 -->

---

## 数据模型 (Data Model)

### 根冲突判据（`RootConflict` 与六条口径）

| 输入形态 | 判据行为 | 实现落点 |
|---|---|---|
| 非法形态（`checked_root` 为 `None`） | 跳过 | `checked_root` 的 `None` 臂 |
| 同元素重复声明同一条 `path` | 不报 | `BTreeSet<fqn>` 按 FQN 去重 ⇒ 集合大小 1 |
| 前缀嵌套（`a/` 与 `a/b/`，本仓实测 60 对） | 不报 | 只判全等，零前缀比较 |
| 同根但两元素声明不同 `entry` | 仍报 | 判据不读 `entry` |
| 三种写法（`./x/` / `x\` / `x`） | 归一后同根即报 | 只经 `checked_root` 一条归一链 |
| 目录型根与文件型根主干重合 | 不报 | 归一去尾 `/` 但**不去扩展名** ⇒ 两条根不相等 |

出线形状：`Vec<RootConflict>`，按归一根字典序；每个 `fqns` 字典序、去重、长度 ≥ 2。

### 处置层 `FixScope` / `FixTarget`（全表，18 行）

| `ArchiDriftKind`（七值） | scope | layer | `ArchiApiFindingKind`（十一值） | scope | layer |
|---|---|---|---|---|---|
| `undeclaredDependency` | `Relation` | 拓扑 | `apiEntryMissing` | `Entry` | 登记 |
| `unfulfilledDeclaration` | `Relation` | 拓扑 | `apiMissing` | `Schema` | 登记 |
| `unusedDeclaration` | `RelationApis` | 登记 | `apiUndeclared` | `Schema` | 登记 |
| `undeclaredApi` | `RelationApis` | 登记 | `apiSignatureMismatch` | `Schema` | 登记 |
| `pathNotFound` | `Path` | 登记 | `apiUnexpected` | `Schema` | 登记 |
| `noPath` | `Path` | 登记 | `apiShadowing` | `Schema` | 登记 |
| `ambiguousOwner` | `Path` | 登记 | `apiRefMissing` | `Schema` | 登记 |
| — | — | — | `apiNestedCrossCrate` | `Hierarchy` | 拓扑 |
| — | — | — | `apiConstructorDeclared` | `Schema` | 登记 |
| — | — | — | `docMissing` | `Doc` | 登记 |
| — | — | — | `schemaMissing` | `Schema` | 登记 |

`layer()` 分组：`Topology` = `ElementExists` / `Kind` / `Hierarchy` / `Relation`（四值）；`Registry` = `RelationApis` / `Path` / `Entry` / `Schema` / `Doc`（五值）。两处按字段归属定档、不按桶：`unfulfilledDeclaration`（关系在、代码无）与 `unusedDeclaration`（`apis` 名字没出现）是 P3 对偶却分属两层；`ambiguousOwner → Path → 登记` 与登记段原文「改登记字段或补资产」逐字吻合。

**零线面**：两个枚举不派生 `Serialize` / `Deserialize` / `specta::Type` ⇒ 报告 JSON 键集、IPC DTO、`src/types/generated/**` 三处零影响；「三组封闭词汇」（`status` 五 / 漂移七 / 契约十一）仍是三组。**反向边界**：既有 `ArchiDriftKind` 派生 `specta::Type`，它的变体 doc 是线面文本（`bindings.ts` 的 JSDoc 源）——本变更的判据理由因此落 `drift_severity` 的函数 doc，变体 doc 回到 HEAD 的单行（上一轮补句撤回，D-11）。

### 报告条目与聚合口径

- `ambiguousOwner` 条目：`kind` 不变、`from` / `to` / `gate` 恒 `None`（无元素对条目）、`occurrences` 按**候选集**聚合（同组 N 文件 → 1 条 + N 项），`unmatchedFiles[]` 仍逐文件 N 项。
- 落桶：P1 恒 `errors[]`（与 `element_has_code` 无关）⇒ `status = errors`、`passed = false`。
- 报告结构、`version`（仍 `4`）、`modelHash`（零模型字节改动）、其余字段面**逐字不变**。

### 持久化

- 报告落盘仍由 `crates/infra/archi` 的 `write_report` 负责（零改动）；本变更只改**哪些条目进 `errors`**。
- 新增的留痕是 change 内的纯文档：`openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md`（首跑读数，AC-13）。MUST NOT 写进 crate 语料、MUST NOT 断言为 0。

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增 crate 依赖**。新增的三条引用都在既有依赖边之内：`api::render` / `edit::warnings` → `api::paths`（同 crate）；`drift::mod` / `drift::report` → 既有词汇面（同 crate）；`infra/archi::runner` → `archi::drift::report`（`infra → core` 既有方向，先例见 `infra/agent/src/sdk/archi_drift_view.rs`）。
- **`archi/src/lib.rs` 零改动**：消费方按已公开的模块路径取 `archi::drift::report::{drift_fix_scope, api_fix_scope, FixTarget}`，不新增逐名再导出（D-7）。

### 构建 / 测试依赖

- **零新增**：无 dev-dependency、无新夹具库（`render_test.rs` / `warnings_test.rs` 的 `TempDir` RAII 自建形态沿用）。
- 工具链命令面零变化（`packages/desktop/package.json` 的 `api:export` / `api:check` / `check` 三条命令串逐字不变）；本变更**不需要** `bindings:export` 作为改动步骤：零 DTO / 零类型形状变化 ⇒ 若被运行必须幂等（`bindings.ts` / `bindings.zod.ts` 逐字节不变）。`bindings.ts` 的任何 diff 都是误改——导出型枚举的变体 doc 是 JSDoc 源，理由只落 `drift_severity` 的函数 doc（D-11）。

---

## 决策留痕

- **D-1 · `duplicate_root` 的入参泛化到「FQN + `path` 列表」迭代器**：两个消费面（元素表 DTO / 写模型）各自投影一行即得，MUST NOT 为写面另建一份元素表（那正是「第二套模型」）。归一与形态判据全部经 `checked_root`，`scan/owner.rs` 的 `normalize` **不提权**（proposal 偏离三：多开一处可被误用的 trim 入口，收益为零）。
- **D-2 · 写面第 6 条的事实源是「写后视图」，不是单份快照**：`recount` 产出的是**单文件**模型（`counts` 与写后元素事实的来源），`load_model` 的 `model` 是**写前**全模型。只用前者 ⇒ 跨文件冲突看不见；只用后者 ⇒ 刚写进去的 `path` 看不见（漏报刚制造的冲突、留住刚消除的冲突，双向失真）。故投影 = 「`model` 除本元素」∪「`element`（写后重解析的本元素）」——零额外读盘、零元素表副本、语义与 AC-3 一致。
- **D-3 · 闸位在 `workspace_render`，不下沉也不上浮**：下沉到 `elements_of` 会误伤 `bootstrap` 与两处投影；上浮进任一消费面会给四条消费路径各留一份判据；下沉进 `render_all` 会破坏它的纯函数性。错误面复用 `ApiError::Element`（封闭三值不动）。
- **D-4 · 聚合落 `scan`、分桶落 `drift`**：候选 FQN 只在归属循环手里；判定面聚合只能解析人读 `message`，那是第二套事实。`drift` 侧因此只剩一行通用分桶，MUST NOT 出现 `match entry.kind` 的临时分支。
- **D-5 · `FixScope` / `FixTarget` 是进程内派生态，`layer()` 是唯一派生点**：与私有 `Principle` / `tier` 同类，零 `Serialize` / 零 `specta` / 零报告键；两张 `*_fix_scope` 是**函数**而非 `kind` 的方法（方法会让人以为每条 `kind` 有固定档位）。枚举**不表达相位**（只有两层、零相位名）。
- **D-6 · 固定序取段的实现口径**：`FixTarget::ALL` 的顺序 `[Topology, Registry]` 与 `FIX_HINT` 的行序绑定（拓扑行在前、登记行在后），`fix_hint` 按 `ALL` 逐段命中即取 ⇒ 「一个常量两段」与「拓扑段恒在前」同时成立，且不引入 `Ord` 派生或第二份段表。
- **D-7 · 跨 crate 取处置层不新增导出面**：`archi::drift::report` 已是公开路径且有先例消费 ⇒ `lib.rs` 与两份 `.schema.json` 零改动（schema 记的是模型声明的已声明操作，进程内派生项与既有 `pub` 辅助同列）。
- **D-8 · 写面 `warn` / 报告 `error` 的分叉写成理由而非巧合**：旧注释「drift 侧两值恒落 `warnings` 桶 ⇒ 写面恒 `warn`」在升档后是假话，必须同批改写；文档面（`Archi.md`）补一句写面事实来源（D-2），免得下一个人按「写前快照」重构回去。
- **D-9 · 写面判据的两条边界**：`delete` 动作不产第 6 条（删掉一侧根正是解法）；一个冲突根产一条（不按对端 FQN 展开，否则三方冲突会产三条同义提示）。
- **D-10 · 目录型 / 文件型主干重合（成因 2）不进写面、只升门禁**：它不是模型错误，写面提示会变成误报；门禁侧按 `kind` 整类升档、判据不识别成因（识别成因即第二份判定，且两条成因的处置出口一致）。
- **D-11 · 导出型枚举的变体 doc 是线面文本，理由落非导出项**（本轮回溯裁决 ②）：`ArchiDriftKind` 派生 `specta::Type`，变体 doc 经 `bindings:export` 成为 `bindings.ts` 的 JSDoc（实测该变体 8+/1− 行）。本变更断言「零绑定 / 零生成物」，故「两条成因同档、判据不识别成因」写在 **`drift_severity` 的函数 doc** 上——函数不参与 specta 注册、零线面，且它正是档位决策的发生地；变体 doc 保持既有单行。这条边界同时写进 `Archi.md` 的「类型」段，免得下一次「补注释」把生成物再次拖进 diff。备选是接受 `bindings.ts` 的 doc 再生——但它会让 proposal 的零绑定性质、AC-8、AC-12 与 `desktop-archi-model` delta 的「不需要 `bindings:export`」四处同时失真（且后两处不在本相位的写权内），为一句注释改四份文稿，不划算。

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| AC-1 判据单点与六条口径 | C1；`paths.rs` 内 `checked_root` 是唯一归一入口（`scan/owner.rs` 零改动即反向锚） |
| AC-2 生成前置闸 | C2（闸位三约束 + 文案三行 + 零写盘）；`bootstrap` 不受影响由「闸不进 `elements_of`」保证 |
| AC-3 写面提示 | C6 + D-2（事实源）+ D-9（两条边界）；`edit/` 仍零 `drift::check` 引用 |
| AC-4 门禁升档与聚合 | C3（档位一行）+ C4（聚合键 = 候选集）+ C5（通用分桶） |
| AC-5 `FixScope` 全表与两层 | C3 + 「数据模型 · 处置层」18 行表；零线面见类型定义表的说明列 |
| AC-6 反馈取段按层 | C7 + D-6（固定序）；两句字面量与单源锚零改动 |
| AC-7 骨架与 `FixScope` 可指对应 | C3（九值词面）+ C8（骨架字节零变化、测试面断言归测试相位） |
| AC-8 零变化面 | 零改动的词汇 / DTO / 生成物 / 模型字节 / `.schema.json` 在「变更清单 · 契约资产」与「数据模型」两处逐条列出；**绑定面按「零类型形状 / 零键面」判**：`ArchiDriftKind` 的变体 doc 保持单行，`bindings.ts` / `bindings.zod.ts` 逐字节回到 HEAD，`bindings:export` 若运行必须零 diff（D-11） |
| AC-9 工具面语义 | C2 + C6 的间接结果：工具面零裁剪、零重定档（`archi_generate` / `archi_element` 执行体零改动） |
| AC-10 步与提示的语义对齐 | C2（`ApiGenerate` 步经 `workspace_render` 自动获新 `Err` 支、`diagnostics` 折进反馈边）+ C7（`ArchiCheck` 两臂零改动） |
| AC-11 spec delta 形态 | 已由 propose 相位交付（八本、两处整段拷贝）；本设计不改 spec |
| AC-12 改动集与版本纪律 | 「变更清单」四段 + 「配置」；`src-tauri/Cargo.toml` 与 `openspec/specs/**` 零改动；`packages/desktop/src/types/generated/**` 零 diff（出现 diff 即误改，D-11） |
| AC-13 零存量红与读数留痕 | 头段实测（54 / 52 / 0 重复根 / `Desktop.Shell` 五条）+ 「持久化」的读数文件；落地后首跑写读数 |
| AC-14 声明不含项 | D-10（成因 2 同档、判据不识别成因）+「边界」段的不做面 |

---

## 待决问题 (Open Questions)

- **Q-1（(待确定)）** `scan` 聚合条目的 `message` 首句措辞：本设计的建议文本是「归属不确定：N 个文件的路径同时命中 M 个元素的同长 path 前缀（A / B）——不任选，不参与判定」，逐字断言归测试相位定稿。
- **Q-2** 只含 `apiNestedCrossCrate` 的报告在新取段判据下会出**拓扑段**（`Hierarchy` 属拓扑），而既有 `desktop-archi-gate` 的 scenario 集只有「只含 `docMissing` / `apiMissing` 一类」的登记段例子。是否需要在 spec 里补一态？建议**不补**（四态已覆盖判据，拓扑段本就该覆盖「层级」），但留待 spec 清洗轮次裁决。
- **Q-3（(待确定)）** 读数留痕文件的最终命名（设计取 `reports/archi-readings-post-landing.md`），由执行相位与报告目录并存方式确认。

---

## 边界

- **不做**：成因 2（目录型根与同主干文件型根）的成因识别与分档；前缀嵌套的判定；写权矩阵的代码化；把闸下沉到 `elements_of` / `render_all`；反馈边拉起行为的端到端演练（由 `failed(vec![…])` 分支的单测背书）。
- **MUST NOT 触碰**：`scan/owner.rs`（归一 / 三候选并集 / `Owner::Ambiguous`）、`scan/exclude.rs` 与 `drift/config.rs` 的排除与豁免规则、`api/{contract,schema,emit/**,extract/**}` 的渲染与写闸规则、`api/mod.rs` 的 `elements_of` / `bootstrap` / `api_ref`、`edit/apply*.rs` 与既有五条判据、`crates/core/orchestration/src/**`、`infra/agent` 的工具描述与注入矩阵、知识骨架、14 份角色 md、`src/types/generated/**`（导出型类型的 doc 是线面文本，D-11）、`openspec/specs/**`。
- **手改模型的旁路**（`write` / `edit` 直接改 `graph/model/*.toml`）绕开写面提示是可接受的：机械可见点是下一次生成（`ApiGenerate` / `archi_generate`）与下一次门禁（`ArchiCheck`）。
