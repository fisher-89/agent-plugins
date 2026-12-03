# 设计: archi-model-path-entry

> **变更**: `archi-model-path-entry`（`path` = 覆盖范围、`entry` = 唯一出入口三态、`INDEX.toml` 整套删除、`domain` 退役）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md`（§1–§11 + 附录 A–D）、`specs/` 十二本能力 delta（`desktop-archi-model` / `desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-drift` / `desktop-archi-file-tree` / `desktop-archi-agent` / `desktop-archi-contract-panel` / `desktop-archi-gate` / `desktop-ipc-type-bindings` / `desktop-write-protection` / `workspace-layout-resolution` / `repo-archi-model`）、结构先例 `archive/2026-12-03-element-root-uniqueness/{design,tasks}.md`
> **性质**: 一次定义重塑 + 一次判据归位。`path` 收敛为覆盖范围并退出入口推导；`entry` 收敛为单值三态（未声明 / `"none"` / 有值）；I4 / I7 / I8 搬到装载期停摆，I2 / 存在判据留在检查期 warn，I5 / I6 落漂移 warn + `pathRules` 开关；`INDEX.toml` 与 `Owner::Ambiguous` / `FileTreeMark::Ambiguous` / `ambiguousOwner` 同批退役；`domain` 由 4→3。零新增源文件、零新 crate 依赖、零新 IPC 命令、零 HTTP 端点。
> **模型面**: **零拓扑改动**（六个模型文件零元素 / 零关系，54 / 127 与关系方向逐字不变）；六行**登记适配**（`kind` 一行 + `entry` 五行）按下表由实现相位落笔——`kind` 行随词汇三值化同批（「落笔顺序」硬约束），`entry` 五行落在数据适配阶段。本相位（设计）`archi_element` / `archi_relation` **零调用**，`.schema.json` **零写入**，`archi_generate` **零调用**，生成物 **零字节变化**（proposal AC-15 / AC-16）。
> **契约资产实况**: 三份模块文档已在本工作树按本变更换面（`git status` 三个 `M`）——`Backend/Core/Archi.md`（path / entry 语义、十一诊断、归属无歧义、`pathRules`）、`Backend/Infra/ArchiRuntime.md`（判据归位、根唯一闸删除、反馈取段八值）、`Desktop/Views/Architecture.md`（kind 三值图标、归属标记两值 + 「多归属」退役）。本相位只复核，不重复改文；`Archi.schema.json` / `ArchiRuntime.schema.json` 零改动（入口链与两新诊断是进程内 / 图面事实），`Foundation.schema.json` 的三段 description 归下游契约相位。
> **回溯收口（三项）**: ① 读数口径按 proposal §十一 一 定稿——`status = warnings` / 顶层 `warnings` 92 / `model.warnings` 0 / `passed = true`（D-15，Q-1 关闭）；② AC-4 的 `Owner` 锚改为「恰两变体、无 `ALL` / `as_str`、消费侧三处匹配臂各恰两支」——进程内派生态不出线，MUST NOT 为断言新增常量（C5）；③ 三处「`INDEX.toml` 是生成物」注释（`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs`）登记进变更范围，由 C13 承接并在 AC-7 增「陈述零命中」锚（D-18）。
> **基线读数**（本 worktree `reports/archi/20261203T0417543709871Z.json`）: 元素 54 / 关系 127、`errors = 0`、`warnings = 92`、`apiFindings = 80`（`docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12）、`structuralErrors = []`、`status = warnings`、`passed = true`。落地后预期：`apiEntryMissing` **0 → 41**（全 `warn`）、`docMissing` 35 不变、`schemaMissing` 33 不变、`apiUndeclared` **12 → 4**（4 个 crate 补 `entry` 后导出集照取；8 个前端 schema 元素（`Desktop.Components.Agent` 族）进入 `Absent(Undeclared)`，导出集为空且 schema 留白 ⇒ 该判据自然归零——这是 39 条治理债的可见后果，不是判据回归，见 Q-9）、`diagnostics = []`、`status` **仍 `warnings`**（warn 档不抬状态词）、`passed = true`、`modelHash` 必变、4 份 `.i.rs` 逐字节不变。**AC-11 已按实测收口**（proposal §十一 一）：`status` = `warnings`、顶层 `warnings` = 92（`unfulfilledDeclaration` 50 + `undeclaredDependency` 42）、`model.warnings` = 0、`passed` = `true`；推导序 `warnings` 先于 `clean` ⇒ `clean` 在本仓不可达，MUST NOT 被写成目标读数（D-15；Q-1 关闭）。
> **落笔顺序**: 定义面（paths 原语 + 三态 + 词汇 + 两诊断）→ 检查期并列段 → 归属面 → 生成物 / 索引删除（含三处「索引是生成物」陈述随动，C13）→ categories 搬位 → 漂移面（两判据 + 开关 + 词汇）→ 写面第 6 条 → 工具面与知识 → 数据适配（`kind` 行随「词汇」同批、`entry` 五行）与裁定记录 → 前端绑定与三组件 → 文档与版本。硬约束：`git rm graph/INDEX.toml` 必须与索引符号删除**同批**（删掉枚举面后旧文件再无判据可发现，R16），三处注释陈述随索引删除换面（AC-7 的「陈述零命中」锚）；`ElementKind` 4→3 必须与 `06-frontend.toml` 的 `kind` 行**同批**（中间态里模型含 `domain` 会被解析期判 `invalidValue`，整图停摆——两件事并成同一任务阶段，见 `tasks.md` §1）；`cargo check` 只在两处收口——§1–§3 与 §7–§8 各为一个编译单元，闸落 §3 末与 §8 末（D-17）。

---

## 架构组件 (Architecture Components)

### C1 · `entry` 值面（`parse/toml.rs`，改；`model.rs`，doc）

- **职责**：把「`entry` 合法形态」挡在装载的最前一步：`"none"` ∨（repo 相对 POSIX ∧ 源文件扩展名）。非法形态报 `invalidValue`（列全三态与四扩展名），模型整体停摆——这是 I2 的解析期一道。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/parse/toml.rs`、同 crate `model.rs`。
- **依赖**：既有 `validate_path` 的同款形态（`SourceSpan` → 行列）；`crate::api::paths::{normalize_root, is_repo_relative}`（归一与形态单点，MUST NOT 在 parser 自写 `./` 剥离）与 `crate::scan::is_source_file`（五扩展名白名单，MUST NOT 另写清单）。
- **技术**：
  - `to_model` 循环里与 `validate_path` 并列调用新的私有 `fn validate_entry(fqn: &str, entry: Option<&str>) -> Option<String>`（返回 message，`None` = 合法）；位置取元素表头键的 span（`RawElement.entry` 保持 `Option<String>`，不为定位改成 `Spanned`——proposal 明令字段面八项不动）。
  - 判序：① 原文 `entry == "none"` → 合法（**先比字面量再归一**：`"./none"` 归一后也是 `"none"`，但它是非法路径，MUST NOT 被当成第二态）；② `normalize_root(entry)` 后为空 / `!is_repo_relative` / `!is_source_file` → `invalidValue`，message 并列三态与 `rs` / `ts` / `tsx` / `js` / `jsx`。
  - `model.rs`：`Element.entry` / `Element.path` 的 doc 改写为三态 / 覆盖范围语义；字段、类型、派生零变化。
  - **层次说明**：`parse → api::paths` 是模块级引用（`api::paths` 已反向依赖 `scan`，`dto` 同时依赖 `parse` 与 `paths`），Rust 无初始化顺序问题；它换来的是「归一 / 形态只有一份」，MUST NOT 为避开环在 parser 里复制 `./` 剥离或扩展名清单。

### C2 · 装载期停摆两判据（`graph.rs`，改；`api/paths.rs`，判据原语）

- **职责**：I4（`entry ∉ path`）与 I7 + I8（同一归一路径 / 同一入口被两元素声明）在图构建后、任何投影取数前断掉；`graph_view` 的 `elements` / `relations` 清空。I7 从生成前置闸搬来这里后，生成面 / 写面 / 报告面不再各写一份。
- **文件**：`.../archi/src/graph.rs`（两诊断组）、`.../archi/src/api/paths.rs`（归一 / 范围 / 重复原语）。
- **依赖**：`crate::model::{Element, Model}`（`ModelGraph::model()`）、`crate::dto::DiagnosticKind`（+2 值）、`api::paths` 的纯字符串原语（零 IO）。**层次说明**：`graph → api::paths` 是模块级反向引用，但 `paths` 是纯字符串地基层（本文件已反向调用 `scan::is_source_file`，`dto` 也同时依赖两者）；不引入新的判定逻辑或 IO，只复用同一份归一 / 范围判据（proposal 明令 MUST NOT 在 `graph.rs` 自写 trim / 前缀比较）。
- **技术**：
  - `diagnostics()` 的自实现组由四类扩为六类，顺序固定：孤儿层级 → 成环 → 依赖祖先 → 未定义引用 → `entry_outside_path()` → `duplicate_path()`。
  - `entry_outside_path()`：逐元素取 `entry`；跳过 `None` / 原文 `"none"` / `checked_root` 为 `None`（I2 非法形态不参与）；`!within_path(&element.path, &normalized)` ⇒ 一条 `Diagnostic { kind: EntryOutsidePath, message: "入口越界：{fqn} 的 entry `{e}` 不在其 path 覆盖范围内（{paths}）", file, line }`。
  - `duplicate_path()`：两段。① `duplicate_root(elements.map(|e| (fqn, &e.path)))` ⇒ 每条冲突一条 `DiagnosticKind::DuplicatePath`，message 以「重复的根：」起首并点名双方 FQN 与归一路径；② `duplicate_entry(elements.map(|e| (fqn, e.entry.as_deref())))` ⇒ message 以「重复的入口：」起首。`file` / `line` 取冲突组内字典序首个 FQN 的声明位置；组按归一值字典序出线（确定序）。
  - 一次列全不短路；零 panic（全部 `Option` 链）。

### C3 · 入口链塌缩与三态投影（`api/paths.rs` + `dto.rs`，改）

- **职责**：入口派生只留一条链——只读显式 `entry`，三态化；检查面（含在盘判据）与生成面（声明即信任）共用同一条 `resolve`，唯一差别是 `require_present`。`EntryVia` 退役，`ArchiResolvedEntry.via` → `.absence`。
- **文件**：`.../archi/src/api/paths.rs`、`.../archi/src/dto.rs`。
- **依赖**：`dto::{ArchiElement, EntryAbsence}`（新增枚举）、`scan::is_source_file`、既有 `EntryForm` / `GeneratedKind` / `Language`。
- **技术**：
  - `EntryState::Absent(EntryAbsence)`（`Undeclared` / `Disabled`）；`EntryProblem` 恰 `Malformed { entry }` / `NotOnDisk { entry }`。`resolve` 只余显式分支：未声明 → `Absent(Undeclared)`；原文 `"none"` → `Absent(Disabled)`；归一再判形态（非法 → `Malformed`）→ 检查面在盘判据（缺 → `NotOnDisk`）→ `Resolved { form, entry }`。落位 / 重复判据**不在本函数**（装载期已断，检查期不可达）。
  - `entry_state(root, element)` / `generation_entry(root, element)` **去掉 `elements` 形参**（跨元素唯一已搬装载期，留着会变成「看起来还在判」的死参）；`resolve(root, element, require_present)`。
  - `entry_candidates` 整函数删除；`form_of(entry: &str)` 改为**只由入口自身派生**（`.../src/lib.rs` → `Crate`；末段 `mod.rs` / `index.ts(x)` / `index.js(x)` → `SubdirModule`；其余 → `SingleFile`）——`path.first()` 退出入口派生（AC-1）；`EntryForm` 三值与 `ts_import_specifier` 保留为未接线形态。
  - `path.first()` 收敛到**唯一访问器** `pub(crate) fn main_root(paths: &[String]) -> Option<String>`（`paths.first()` + `checked_root`）；`api/mod.rs::module_refs`、`api/extract::extract`、`api/check::crate_root` 三处改经它取名（透传命名 + crate 名诊断），其余任何地方零 `path.first()`。
  - `generated_kind(language) -> Option<GeneratedKind>`（`Unknown` → `None`，删除「猜成 Rust」）；新增 `generated_rel(entry, kind) -> Option<String>`（`<entry 目录>/<entry 主干>.i.<ext>`，落点派生的唯一实现），`generated_path(root, entry, kind)` 改为 `root.join(generated_rel(...)?)`；新增 `is_generated_file_name(name: &str) -> bool`（末段 `<stem>.i.<ext>`、`ext ∈ {rs,ts,tsx,js,jsx}`、`stem` 非空）——孤儿扫描与命名判据单点。
  - `dto`：新增 `EntryAbsence`（`undeclared` / `disabled` + `ALL` + `as_str`）；`ArchiResolvedEntry` 的 `via` 换 `absence: Option<EntryAbsence>`；`resolve_entry(root, element)` 三态映射（`Resolved` → `path` 有值 / `absence = null`；`Invalid` → `path = null` / `absence = null` / `problem`；`Absent(Undeclared)` → `absence = undeclared` + `problem`；`Absent(Disabled)` → `absence = disabled` / `problem = null`）。

### C4 · 检查期并列段（`api/check.rs`，改）

- **职责**：删 `api = none` 对入口判据的静默豁免；`apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ，使 `schemaMissing` 元素的入口债不被实现段 ① 短路遮蔽。
- **文件**：`.../archi/src/api/check.rs`（同批 `api/mod.rs` 的 `entry_problem_reason` / `bootstrap` 文案）。
- **依赖**：`paths::{entry_state, EntryState}`、`dto::{ApiStatus, EntryAbsence}`、既有 `finding` / `severity` / `category_of`（零改动）。
- **技术**：
  - 每个 `path` 非空元素先跑并列段：`api = none` 且 schema 在盘 → `apiUnexpected`（不再 `continue` 掉文档判据）；`api = declared` 且 schema 缺 → `schemaMissing`；`doc_present = false` → `docMissing`；`entry_state` ∈ {`Absent(Undeclared)`, `Invalid(_)`} → `apiEntryMissing`（`Absent(Disabled)` / `Resolved` 零条）。
  - 实现段前置 = `api = declared` ∧ schema 在盘（**不读 `entry_state`**）：入口不可用时 `element_symbols` 为空集，实现段照判——`apiMissing` 会点名「声明了、导出集里没有」的全部 op，这正是 delta「入口债 MUST NOT 遮蔽实现债」的读数；`apiUndeclared` 因导出集为空而自然归零（不是特判）。前置满足后按原序 `apiMissing` → 一致性（签名 → 构造器）→ `apiUndeclared`，单支首错。并列段之间可同报（`schemaMissing` / `docMissing` / `apiEntryMissing` 是三个不同对象）。
  - `entry_missing_message` 按三态重写：`Undeclared` 去掉「约定候选 / 补约定入口」措辞，改为「未声明 `entry`（设计阶段，warn）——补显式 `entry`，或写 `entry = \"none\"` 明说无入口」；`Invalid` 复用两值理由。`entry_problem_reason` 删 `OutsidePath` / `Duplicated` 两臂。
  - `bootstrap` 的失败文案不再列候选：`Absent(Undeclared)` → 「未声明 `entry`」；`Absent(Disabled)` → 「`entry = \"none\"`（明说无入口）」；`Invalid` → `entry_problem_reason`。

### C5 · 归属 entry-keyed 与 `Owner` 两态（`scan/owner.rs` / `scan/mod.rs` / `api/extract/mod.rs` / `tree.rs`，改）

- **职责**：`.i.<ext>` 归属 = 入口派生路径的**恒等命中**，不经 `path`、不做三候选并集；同根 / 同入口已在装载期停摆，归属面因此只剩「有主 / 无主」。
- **文件**：`.../archi/src/scan/owner.rs`（entry 索引 + 删三候选）、`.../archi/src/scan/mod.rs`（删 `ambiguousOwner` 产出）、`.../archi/src/api/extract/mod.rs`（匹配臂收敛）、`.../archi/src/tree.rs`（标记分支收敛）。
- **依赖**：`api::paths::{generated_rel, generated_kind, language_of}`、`dto::ArchiElement`、`scan::is_source_file`（`OwnerEntry.stem` / `strip_candidates` / `GENERATED_*` 常量删除）。
- **技术**：
  - `Owner` 两值（`Element { fqn }` / `None`）；`OwnerEntry { fqn, prefix }`；`OwnerIndex { entries, generated: BTreeMap<String, String> }`。`build` 时对每个 `entry` 非空元素：跳过 `"none"` / 非法形态（`generated_rel` 内部 `checked_root` 把关），`generated_rel(entry, generated_kind(language_of(entry))?)` → 插入 `rel → fqn`（同值后写覆盖不可达：I8 已在装载期停摆）。
  - **`Owner` 是进程内派生态、不出线**：不派生 `ALL` / `as_str`，MUST NOT 为满足断言新增该常量（AC-4）；词汇长度的机械锚只适用于出线 / 报告面枚举（`ElementKind` / `DiagnosticKind` / `ArchiDriftKind` / `FileTreeMark` / `EntryAbsence`），`Owner` 的判据是**消费侧三处匹配臂各恰两支、零 `_ =>` 兜底**。
  - `owner_of(rel)`：先 `generated.get(&normalize(rel))` 恒等命中，否则原最长前缀路径；`normalize` / `prefix_matches` / `module_roots` / `contains_count` 语义逐字不动。非 `.i` 路径归属与改造前逐字相同。
  - `scan/mod.rs`：删 `ambiguous` 聚组与 `ArchiDriftKind::AmbiguousOwner` 产出；`ScanOutcome.findings` 字段删除（唯一生产者消失后它是恒空死通道，MUST NOT 留空壳），`drift::check` 的逐条 `push_by_tier` 循环同批删除（`push_by_tier` 仍被 P3 家族使用，保留）。
  - `api/extract`：`Owner::None => false`（`Owner::Ambiguous` 臂删）；取数规则零改动。
  - `tree.rs::mark_of`：模块根表命中 ≥ 2 FQN 的分支改为**不可达守卫**（`debug_assert_eq!(owned.len(), 1)`，退化为 `None` / 空 owners，MUST NOT 任选其一）；`owner_of` 只余 `Element` / `None` 两臂；`.i` 归属随索引自动命中。

### C6 · 生成物两类与索引删除（`api/render.rs` / `api/schema.rs` / `api/mod.rs` / `api/diff.rs` / `drift/mod.rs`，改）

- **职责**：应生成集由三类收为两类（`.i.rs` / `.i.ts`）；`INDEX.toml` 的生产、装配、枚举、资产哈希四面的引用同批删除。
- **文件**：`.../archi/src/api/render.rs`、`.../archi/src/api/schema.rs`、`.../archi/src/api/mod.rs`、`.../archi/src/api/diff.rs`、`.../archi/src/drift/mod.rs`、`.dev-team/architecture/graph/INDEX.toml`。
- **依赖**：`paths::{generation_entry, generated_kind, generated_path, is_generated_file_name}`、`crate::scan::walk_source_files`（既有 gitignore 感知遍历）、`ApiError`（封闭三值不动）。
- **技术**：
  - `render_all`：删末尾 `GeneratedFile { path: index_path(root), content: build_index(...) }`；`generation_entry(root, element)`；`generated_kind(...)?` 取出（`None` 即跳过该元素）。
  - `workspace_render`：删 `duplicate_root` 闸与 `root_conflict_message`（`elements_of` 的 `graph.diagnostics` 前置已 fail-closed；闸是不可达的第二道，R13）。
  - `api/schema.rs`：删 `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` 与 `toml_edit` 导入（`toml_edit` 依赖仍被 `edit/**` 使用，Cargo.toml 零改动）。`degraded_marks` / `collect_degraded` 删除——**取值校验不丢**：把「收集后校验」收成单趟递归 `fn verify_degraded_marks(pointer: &str, value: &Value) -> Result<(), ApiError>`，pointer 文案与四值词表逐字保留（区间仍是 `$defs` 条目到任意深度、`x-common.degraded` 锚点），`verify_defs` 调它一次。保留 `DEGRADED_KINDS`（`is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()` 本就在 `api/mod.rs`，不在本文件）。
  - `api/mod.rs`：删 `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH`；`render_all` 的 INDEX 分支删除；`def_shape` 改 `pub(crate)`（消费者移到 `dto::interface_asset`）；模块文档「三类生成物 / 索引装配」换面。`short_digest` 仍被 `emit` 使用，保留。
  - `api/diff.rs`：删 `api_dir_artifacts` / `collect_artifacts`；`generated_files_on_disk` = `walk_source_files` 逐项按 `paths::is_generated_file_name(file_name)` 过滤（任意深度、gitignore 感知、零索引根）；`ArtifactDiff` 三列语义不变。
  - `drift/mod.rs::collect_assets`：删 `INDEX_FILE_NAME` 拼路径一段；覆盖面四类 → 三类（模型 / 文档 / schema），**同时**改 `INDEX_FILE_NAME` / `index_path` 的删除（`api/paths.rs`）与 `git rm .dev-team/architecture/graph/INDEX.toml`——三者同批，否则旧索引既不在应生成集也不在枚举集，再没有判据能发现它（R16）。同批换面三处仍把 `INDEX.toml` 写作生成物的注释（C13；本轮回溯时该批已落地而三处未随动，故按补做执行）——符号删净后它们是唯一残留的错读。

### C7 · `categories` 搬位（`api/mod.rs` + `dto.rs`，改）

- **职责**：索引唯一无内存等价物的列（`$defs` 形状分布）搬进接口资产：`ArchiInterfaceAsset.categories`。零额外读盘。
- **文件**：`.../archi/src/api/mod.rs`（`def_shape` 可见性）、`.../archi/src/dto.rs::interface_asset`。
- **依赖**：`crate::api::{def_shape, contract::is_reexport_entry}`（同一 `$defs` 遍历内的复用）。
- **技术**：`interface_asset` 的 `$defs` 循环里，对每个 definition 同时决定 `reexports` / `types` 与 `*categories.entry(def_shape(definition)).or_default() += 1`。`present = false` / 读失败 / JSON 坏 / 无 `$defs` ⇒ 空表；`abstract` 六形态零变化。`categories` 键集合 = `reexport` / `class` / `enum` / `variant` / `scalar` / `object`（零值键可省）。

### C8 · 范围判据与开关（`api/paths.rs` + `drift/{config,report,mod}.rs`，改）

- **职责**：I5（同级互不包含）/ I6（子范围严格落在最近持 `path` 祖先内）落漂移 warn；`config.json` 第三键 `pathRules.disabled[]` 按规则名关闭，`off` 只关报告不改归属。
- **文件**：`.../archi/src/api/paths.rs`（范围原语）、`.../archi/src/drift/config.rs`（三键）、`.../archi/src/drift/report.rs`（8 值词汇 + 档位 + 处置映射）、`.../archi/src/drift/mod.rs`（两判据产出 + `noPath` doc + 资产哈希）。
- **依赖**：纯字符串（`normalize_root` / `is_source_file`），零读盘；`ArchiDriftKind` 两新值；`pathRules` 关闭集。
- **技术**：
  - 范围原语（`pub(crate)`，单一实现）：`range_covers(outer, inner)`（目录型：`inner == outer ∨ inner.starts_with(outer + "/")`；文件型：`inner == outer`）、`ranges_overlap(left, right)`（任一对任一方向 cover ⇒ I5 违例）、`ranges_strictly_held(outer, inner)`（`inner` 每条都被 `outer` 某条**严格** cover；相等不算）。`within_path` 改为 `pub(crate) fn within_path(paths: &[String], entry: &str) -> bool`，复用 `range_covers`（I4 与 I6 共用一份口径）。
  - `drift/config.rs`：`CheckConfig { ignore, exclude, path_rules: PathRules }`；`PathRules { disabled: Vec<PathRule> }`；`PathRule { rule: ArchiDriftKind, reason: String }`（`rule` 只收 `SiblingOverlap` / `AncestorContainment` 两值，复用 `ArchiDriftKind` 的 `as_str` 作合法值清单——不造第三套封闭词汇）。线面 `RawConfig` 增 `pathRules`，`deny_unknown_fields` 保留；非法 `rule` / 缺或空白 `reason` / 未知键 ⇒ `Err` 并列合法值；缺省 `disabled = []`（全开）。`lib.rs` **零改动**：`PathRules` 经 `pub mod drift::config` 可命名，根面再导出属 AC-14 的表外扩面（D-14）。
  - `drift/report.rs`：`ArchiDriftKind` 删 `AmbiguousOwner`，末位追加 `SiblingOverlap` / `AncestorContainment`（`ALL` 8 值）；`drift_severity` 两新值落 `ImplementationUndeclared`（P2 恒 warn）；`drift_fix_scope` 8 行、两新值 → `Path`；模块 doc 七值 → 八值。
  - `drift/mod.rs`：新增私有 `fn path_range_entries(elements: &[ArchiElement], rules: &PathRules) -> Vec<ArchiDriftEntry>`（纯字符串、零读盘）：按 FQN 父段分组，同组两两 `ranges_overlap` ⇒ `siblingOverlap`（`from` / `to` 双方、`occurrences` 两条范围串、`line = 0`）；逐元素沿 FQN 段链上溯第一个 `path` 非空祖先，`!ranges_strictly_held(ancestor.path, element.path)` ⇒ `ancestorContainment`（`from` 子、`to` 祖先）。结果按 FQN / 元素对字典序并入 `warnings`；`pathRules` 命中即不产出（归属与 `matched[]` 零变化）。`noPath` 判据代码已只含 `package` / `module`（`domain` 退役零行为变化，仅注释措辞）；`collect_assets` 三类（C6）。

### C9 · 写面第 6 条换词（`edit/warnings.rs`，改）

- **职责**：写回是「能改模型的那一刻」，给同一诊断词（`duplicatePath`）的即时提示；条件由「同根」扩到「同根 ∨ 同入口」。写面 `warn`、装载期停摆的分叉保留（R4 / R12）。
- **文件**：`.../archi/src/edit/warnings.rs`（`edit/mod.rs` 复核，预期零代码）。
- **依赖**：`api::paths::{duplicate_root, duplicate_entry}`、`dto::DiagnosticKind`、既有 `Model` / `Element` / `EditWarning`。
- **技术**：`root_warnings` 复用同一「写后视图」投影（`model` 除本元素 ∪ 写后的 `element`）：`duplicate_root` → 「重复的根」一条；`duplicate_entry`（投影 `(fqn, entry)`）→ 「重复的入口」一条；`kind = DiagnosticKind::DuplicatePath.as_str()`，`severity = "warn"`，message 第二人称 + 点名双方 FQN + 处置出口。归入既有 `path_induced`（`changed` 含 `path` / `kind` / **新增 `entry`**）；`upsert` 的其他降噪不变式逐字保留；`delete` 零判据。`upsert_warnings` 签名不变（`model: &Model` 已在上一变更引入）。

### C10 · 词汇与出线（`dto.rs`，改；前端，改）

- **职责**：三面词汇同步收口——`ElementKind` 4→3、`DiagnosticKind` 9→11、`FileTreeMark` 5→4、`EntryAbsence` 新增 / `EntryVia` 删除；绑定经 `bindings:export` 再生。
- **文件**：`.../archi/src/dto.rs`、`packages/desktop/src/types/generated/{bindings.ts,bindings.zod.ts}`、`packages/desktop/src/views/architecture/components/dashboard/{element-tree,file-tree,contract-panel}.tsx`。
- **依赖**：`.../archi/src/api/paths.rs`（C3 的 `EntryState` / `EntryAbsence` 产出面）、`.../archi/src/api/mod.rs::def_shape`（C7，`categories` 与形状分布同源）、`dto.rs` 既有 serde / `specta::Type` 派生；生成链 `cargo run -p export-bindings` + `tsc -p tsconfig.zod.json`（`pnpm run bindings:export`）；前端三组件经 `@/types/generated/{bindings,bindings.zod}` 消费，零第二份判据。
- **技术**：`ElementKind` 删 `Domain`，`ALL` 3；`ArchiDiagnosticKind` 末位追加 `EntryOutsidePath` / `DuplicatePath`，`as_str` `entryOutsidePath` / `duplicatePath`，`ALL` 11；`FileTreeMark` 删 `Ambiguous`，`ALL` 4，优先级注释 `elementRoot > member > containsElements > none`；`dto` 模块 doc「九枚举」→「十枚举」；`ArchiInterfaceAsset` 增 `categories`（C7）。前端：`element-tree.tsx` 删 `kind === 'domain'` 的 `NetworkIcon` 分支与导入；`file-tree.tsx` 删 `ambiguous` 的徽章与行名两分支、注释「五值」→「四值」；`contract-panel.tsx` 只改冷启动注释（`INDEX.toml` → 「应生成集为空 ⇒ 三列全空是正确读数」），`enabled` 分支本就不存在（已核实，零代码 diff）。`lib/marks.ts` 已核实零 `FileTreeMark` 分支 ⇒ 零 diff（实现期须说明）。

### C11 · 工具面与知识（`infra/agent`，改）

- **职责**：agent 看到的口径同步：`archi_module` 的 `absence` / `categories` / `generatedPath` 三态；`archi_api` / `archi_generate` 的「两类生成物」与冷启动空集；`archi_scaffold` 三值 + 缺省 `composite` + `entry` 三态 / `path` 覆盖范围纪律；知识文本三值 + 两纪律句 + `config.json` 三键。
- **文件**：`crates/infra/agent/src/archi-knowledge.md`、`.../sdk/archi_tool.rs`、`.../sdk/mount.rs`（`archi_knowledge.rs` 零代码：词表注入取 `ElementKind::ALL` / `DiagnosticKind::ALL`，自动随 3 / 11）。
- **依赖**：`archi::dto::{ElementKind, DiagnosticKind, EntryAbsence}` 的 `ALL` / `as_str`（C3 / C10 的三 / 十一 / 二值）、`archi::drift::{ArchiDriftKind, FixScope}` 八值 / 八行（C8）、`sdk/mount.rs` 既有 `vocabulary(...)` 描述装配与 `archi_tool.rs::SCAFFOLD_TEMPLATE`；只读 `archi` 公开面，零反向依赖、零新 crate。
- **技术**：
  - `mount.rs`：`archi_module` 描述第 ④ 句改 `resolvedEntry` 三态（未声明 / `disabled` / 有值）与 `fileHash`；补第 ⑥ 句 `assets.interface.categories`；删 `约定默认命中` / `via` / `INDEX.toml`。`archi_api`：只把「应生成集只有三类」与「生成物三类」改两类，**「三类差异」（三列）与「判据摘要」措辞保留**；补冷启动「应生成集为空 ⇒ 三列全空是正确读数」。`archi_scaffold`：「kind 省略取 domain / 四值」→「省略取 composite / 三值」。`archi_generate`：「三类生成物（含 INDEX.toml）」→「两类生成物」。`archi_element` 参数：`kind` 四值→三值、`entry` 三态、`path` 覆盖范围与 `composite` 选填。
  - `archi_tool.rs`：`scaffold_payload` 缺省 `ElementKind::Composite`；`SCAFFOLD_TEMPLATE` 的 `kind` 行三值（`domain` 零命中）、`entry` 行三态与「MUST 在 `path` 范围内」、`path` 行覆盖范围；`remedy` 文案「只写三类生成物」→「只写两类生成物」；文档注释随动。
  - `archi-knowledge.md`：「拓扑与登记两层」段补 `path` = 覆盖范围 / `entry` = 唯一出入口三态两句；「留给判断」段补 `package` / `module` / `composite` 三条语义 bullet（三值、与 `ElementKind::ALL` 同序），保留「纯分组容器用 `composite`」；工具面段 `config.json` 句补 `pathRules`；`domain` / `INDEX.toml` / 「入口三态解析链」零命中。体量净增，门限由测试相位按重测值重冻。

### C12 · 数据适配与承载面（`.dev-team` + 根文档 + 版本，改）

- **职责**：六行机械适配让 4 份 `.i.rs` 继续合法、`domain` 三值化后整图不停摆；裁定记录与模型同批换面；版本纪律。
- **文件**：`.dev-team/architecture/graph/model/{02,03,06}-*.toml`、`.dev-team/architecture/graph/INDEX.toml`（删）、`.dev-team/architecture/decisions/0001-model-granularity.md`、`AGENT.md` / `CLAUDE.md`、`packages/desktop/package.json`。
- **依赖**：`dto::ElementKind` 三值（C10——`domain` 退役与 `kind` 行 MUST 同批，见「落笔顺序」）、`entry` 值面（C1）与装载期两停摆判据（C2）、`archi_element` / `archi_module` 工具面（C11）与模型写权（Q-6）、`graph/model/*.toml` 的六行基线现状。
- **技术**：
  - `06-frontend.toml`：`Desktop.Components.Standard` 的 `kind = "domain"` → `"composite"`（**手改**：`archi_element` 对在案元素的 `kind` 显式 `Err`；改完 `archi_module` 自查）；`Desktop.GeneratedBindings` 补 `entry = "none"`（写工具 `archi_element` 的 `entry` 参数）。
  - `02` / `03`：`Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` 各补 `entry = "./.../src/lib.rs"`（`archi_element` upsert，`kind` / `gate` / `api` 省略 = 不动）。
  - 写入面需模型写权（`dev-design` / `code-analyze` 的 executor 或 `archi` 会话）；若实现相位无写权，这六行必须先交回有写权的会话，否则代码删除落地后 4 份 `.i.rs` 立刻 `orphaned`（外部前置，见待决 Q-6）。**分工**：`kind` 行与 `ElementKind` 4→3 同一任务阶段（`tasks.md` §1），`entry` 五行在数据适配阶段（`tasks.md` §10）——前者是防整图停摆的同批硬约束，后者只补登记、可整段落地。
  - `decisions/0001-model-granularity.md`：§2 / §3 的「六个容器分两组」改「六个容器全 `composite`」；§3 删「入口由入口解析链的 ③ 命中目录内 `index.tsx`」候选句；§7 的 `GeneratedBindings`「零 `entry`」改 `entry = "none"`；§1 / §9 补入口面账本 `41 = 48 − 6 − 1`；§4–§6 / §8 与 §9「留痕」段 MUST NOT 改写。
  - `AGENT.md` / `CLAUDE.md`：各删 1 行 `INDEX.toml` 提及（`openspec/specs/**` 按 AC-14 zero-touch，不在此批——见 Q-5）。
  - `package.json`：`0.7.39` → `0.7.40`（`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` 版本行不动）。

### C13 · 三处「索引是生成物」陈述随动（`infra/agent` / `src-tauri`，改；零行为）

- **职责**：索引删除后，产品源码里仍有三处注释把 `INDEX.toml` 当作生成物；其中 `commands/archi/mod.rs` 在改动前已是**假陈述**（应生成集不再含索引）。三处按 proposal §十一 三 交下游修正（本轮回溯时索引文件与符号已删、三处仍在，属**补做**），换面后 AC-7 的「陈述零命中」锚可机械核对。
- **文件**：`.../infra/agent/src/compose.rs:314`、`.../infra/agent/src/sdk/tools.rs:448`、`packages/desktop/src-tauri/src/commands/archi/mod.rs:257`。
- **依赖**：C6（应生成集两类 / 生成物两类是唯一事实来源）；零代码依赖、零新增符号、零行为变化。
- **技术**：
  - `compose.rs`：`model_write_lock` 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）」改为「两类生成物（`.i.rs` / `.i.ts`）」；锁面两条 glob、规则序与 fail-closed 判定**逐字不变**（`desktop-write-protection` 的 Module Contract 行）。
  - `sdk/tools.rs`：`validate_interface` 射程说明的路径清单删 `INDEX.toml` 一词；射程封闭、`INTERFACE_VERIFIED_NOTE` 回执与「校验单点 = `archi::validate_schema`」**逐字不变**。
  - `commands/archi/mod.rs`：`archi_api_check_inner` 的「冷启动态（应生成集只含 `INDEX.toml`）仍 `Ok` 且 `missing` 照实报」改为「冷启动态应生成集为空 ⇒ 三列全空是正确读数」；同文件「三类差异」一词**保留**（指 `mismatched` / `orphaned` / `missing` 三列，与「生成物三类 → 两类」不是同一件事）；命令行为、出参四键与 `Err` 面**零改动**。
  - 判据：三处「`INDEX.toml` 是生成物」措辞在产品源码零命中（改前三处即全仓仅存的 `INDEX` 字面量，改后为零）；测试面随测试相位；三处所在模块的 glob / 射程 / 命令契约断言面由既有测试背书，本组件不新增断言。

---

## 变更清单 (Change Inventory)

### 新增文件

**无新增源文件 / 无新增模块**：两新诊断落既有 `graph.rs`，`EntryAbsence` 落既有 `dto.rs`，范围 / 重复原语落既有 `api/paths.rs`——新建文件只会把同一份判据变成两个持有者。

### 修改文件（实现文件）

| 文件 | 修改内容 |
|---|---|
| `.../core/archi/src/parse/toml.rs` | 新增私有 `validate_entry`（`"none"` ∨ repo 相对 ∧ 源扩展名，违反即 `invalidValue`，位置取元素表头 span）；模块 doc 三值化；`RawElement.entry: Option<String>` / `ELEMENT_FIELD_NAMES` 八项不动 |
| `.../core/archi/src/model.rs` | `Element.entry` / `.path` 的 doc 改三态与覆盖范围语义；字段 / 类型 / 派生零变化 |
| `.../core/archi/src/dto.rs` | `ElementKind` 删 `Domain`（ALL 3）；`FileTreeMark` 删 `Ambiguous`（ALL 4）；`ArchiDiagnosticKind` +2（ALL 11）；新增 `EntryAbsence`（ALL 2 + `as_str`）；删 `EntryVia`；`ArchiResolvedEntry.via` → `.absence`；`ArchiInterfaceAsset` + `categories`；`resolve_entry(root, element)` 三态映射；`interface_asset` 同趟算 `categories`；模块 doc「九枚举」→「十枚举」 |
| `.../core/archi/src/graph.rs` | 自实现诊断组 +2（`entry_outside_path` / `duplicate_path`，顺序在未定义引用之后）；`diagnostics()` doc 六类；复用 `paths::{within_path, duplicate_root, duplicate_entry}` |
| `.../core/archi/src/api/paths.rs` | 删 `entry_candidates` / `INDEX_FILE_NAME` / `index_path` / `generated_kind(Unknown→Rust)` / `duplicate_of`（由 `duplicate_entry` 取代，跨元素唯一搬装载期）；`EntryState::Absent(EntryAbsence)`；`EntryProblem` 两值；`entry_state` / `generation_entry` 去 `elements` 形参；`resolve` 只余显式分支；`form_of(entry)` 入口自派生；新增 `main_root` / `within_path(paths, entry)` / `range_covers` / `ranges_overlap` / `ranges_strictly_held` / `duplicate_entry` / `generated_rel` / `is_generated_file_name`；`generated_kind -> Option`；`generated_path` 委托 `generated_rel`；`normalize_root` / `module_name` / `is_repo_relative` / `duplicate_root` 保留 |
| `.../core/archi/src/scan/owner.rs` | 删 `strip_candidates` / `StrippedCandidate` / `OwnerEntry.stem` / `GENERATED_*` / `Owner::Ambiguous`；`Owner` 两值；`OwnerEntry { fqn, prefix }`；新增 `generated: BTreeMap<String,String>` 入口索引；`owner_of` 先恒等命中；`normalize` / `prefix_matches` / `module_roots` / `contains_count` 语义不动 |
| `.../core/archi/src/scan/mod.rs` | 删 `ambiguousOwner` 聚组与产出；`ScanOutcome.findings` 字段删除；`unmatchedFiles[]` 逐文件留痕与 `Owner` 匹配收敛 |
| `.../core/archi/src/api/extract/mod.rs` | `reexport_ok` 的 `Owner::Ambiguous` 臂删（`Owner::None` 仍拒绝）；`extract` 取根改 `paths::main_root`；取数规则零改动 |
| `.../core/archi/src/tree.rs` | `mark_of` 删两条 `Ambiguous` 分支；模块根表 ≥2 FQN 改不可达守卫（`debug_assert_eq!` + 退化 `None`，不任选）；生成物归属随入口索引；`contains` 去重口径逐字保留 |
| `.../core/archi/src/api/check.rs` | 删 `api = none` 对入口判据的豁免；并列段 ⓐ / ⓑ / ⓒ 三步；实现段单支首错；`entry_missing_message` 三态重写；`entry_problem_reason` 两臂；`crate_root` 改 `paths::main_root`；模块 doc 求值序图更新 |
| `.../core/archi/src/api/render.rs` | 删根唯一闸与 `root_conflict_message`；`workspace_render` 装配序回到 `elements_of → load_contracts → render_all`；模块 doc 删闸段 |
| `.../core/archi/src/api/schema.rs` | 删 `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` / `degraded_marks` / `collect_degraded` 与 `toml_edit` 导入；`verify_defs` 改调单趟递归 `verify_degraded_marks`（pointer 文案与四值词表逐字保留）；保留 `DEGRADED_KINDS`（`is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()` 在 `api/mod.rs`，不动） |
| `.../core/archi/src/api/mod.rs` | 删 `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` / `render_all` 的 INDEX 分支；`def_shape` → `pub(crate)`；`entry_problem_reason` 两臂（`OutsidePath` / `Duplicated` 零臂）；`ApiError::Element` 的 doc 删「∨ 元素根重复，见 `workspace_render`」；`bootstrap` 失败文案去候选；`module_refs` / `element_symbols` 的入口调用去参、取根改 `main_root`；模块 doc 两类生成物 |
| `.../core/archi/src/api/diff.rs` | 删 `api_dir_artifacts` / `collect_artifacts`；`generated_files_on_disk` = `walk_source_files` × `is_generated_file_name`；`ArtifactDiff` 三列语义不变 |
| `.../core/archi/src/drift/mod.rs` | `collect_assets` 四类→三类；`ArchiDriftKind::AmbiguousOwner` 引用零命中；新增 `path_range_entries`（I5 / I6，纯字符串、受 `pathRules` 开关）；`noPath` 注释措辞；模块 doc P1 / P4 换面；删除 `outcome.findings` 逐条分桶循环 |
| `.../core/archi/src/drift/report.rs` | `ArchiDriftKind` −1 +2（ALL 8）；`drift_severity` 删 `AmbiguousOwner` 臂、两新值落 P2；`drift_fix_scope` 8 行（两新值 → `Path`）；模块 doc 七值→八值；`FixScope` / `FixTarget` 仍零 serde、零报告键 |
| `.../core/archi/src/drift/config.rs` | `CheckConfig` 两键→三键（`path_rules: PathRules`）；新增 `PathRules` / `PathRule { rule: ArchiDriftKind, reason }`；`RawConfig` 增 `pathRules`（`deny_unknown_fields` 保留）；非法 rule / 缺或空白 reason / 未知键 → `Err` 并列合法值；缺省全开 |
| `.../core/archi/src/lib.rs` | **零改动**：`PathRule` / `PathRules` 经 `pub mod drift::config` 可命名、`EntryAbsence` 经 `pub mod dto` 可命名，delta 未要求根面再导出（AC-14 的「表外零 diff」）——实现期须说明；若已落再导出，按 `tasks.md` §13 撤回 |
| `.../core/archi/src/edit/warnings.rs` | 第 6 条 `kind` → `DiagnosticKind::DuplicatePath.as_str()`，条件扩「同根 ∨ 同入口」；`path_induced` 纳 `entry`；模块 doc 与降噪句随动；`&Model` 参数保留 |
| `.../core/archi/src/edit/mod.rs` | 仅复核注释 / 文案（`ambiguousOwner` 零命中已核实）⇒ **预期零 diff**，实现期须说明 |
| `.../core/foundation/src/layout/mod.rs` | 零函数改动；`GRAPH_DIR_NAME` / `archi_graph_dir` / `archi_graph_rel_dir` 的 doc 去「契约索引落点」措辞（只住 `model/`） |
| `.../infra/archi/src/runner.rs` | **预期零 diff**（已核实：`ambiguousOwner` / `INDEX` / `domain` 零字面量；`FIX_HINT` 与取段经 `drift_fix_scope` 自动随动）——实现期须说明 |
| `.../infra/agent/src/archi-knowledge.md` | `kind` 三值 bullet；`path` / `entry` 纪律句；`config.json` 三键；`domain` / `INDEX.toml` 零命中 |
| `.../infra/agent/src/archi_knowledge.rs` | **零代码变化**（词表取 `ALL`，自动随 3 / 11；`entry` / `doc` 不进派生词表）⇒ 零 diff，实现期须说明 |
| `.../infra/agent/src/sdk/archi_tool.rs` | `SCAFFOLD_TEMPLATE` 三值 / `entry` 三态 / `path` 覆盖范围；缺省 kind `domain` → `composite`；`remedy` 两类生成物；文档注释随动 |
| `.../infra/agent/src/sdk/mount.rs` | 四处描述：两类生成物、`INDEX.toml` 零命中、`resolvedEntry.absence` 措辞、`categories` 句、`archi_scaffold` 省略取 `composite`、`archi_element` 参数三值 / 三态 / 覆盖范围 |
| `.../infra/agent/src/compose.rs` | **仅模块 doc 随动**（C13）：`model_write_lock` 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）」改「两类生成物（`.i.rs` / `.i.ts`）」；锁面两条 glob、规则序与 fail-closed 判定零改动 |
| `.../infra/agent/src/sdk/tools.rs` | **仅射程说明随动**（C13）：`validate_interface` 的路径清单删 `INDEX.toml` 一词；射程封闭、回执与「校验单点 = `archi::validate_schema`」零改动 |
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | **仅注释随动且修正假陈述**（C13）：`archi_api_check_inner` 的「冷启动态（应生成集只含 `INDEX.toml`）仍 `Ok` 且 `missing` 照实报」改「冷启动态应生成集为空 ⇒ 三列全空是正确读数」；「三类差异」一词保留；命令行为、出参四键与 `Err` 面零改动 |
| `.dev-team/architecture/graph/model/06-frontend.toml` | `Desktop.Components.Standard` 的 `kind` 手改 `composite`；`Desktop.GeneratedBindings` 补 `entry = "none"` |
| `.dev-team/architecture/graph/model/02-backend-core.toml` | `Backend.Core.Archi` / `Foundation` / `Notification` 各补 `entry = "./.../src/lib.rs"` |
| `.dev-team/architecture/graph/model/03-backend-infra.toml` | `Backend.Infra.ArchiRuntime` 补 `entry = "./.../src/lib.rs"` |
| `.dev-team/architecture/graph/model/01-app.toml` / `04-backend-shell.toml` / `05-backend-tools.toml` | **零 diff**：01 无 `path` / `entry` 候选；04 的 `Desktop.Shell` 与 05 的 `ExportBindings` 已有显式 `entry`（本轮不动）——实现期须说明 |
| `.dev-team/architecture/graph/INDEX.toml` | **删除**（`git rm`，与 C6 的代码删除同批） |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Backend/Infra/ArchiRuntime.schema.json` | **零改动**（入口链与两新诊断不进 op 面） |
| `.dev-team/architecture/models/Backend/Core/Foundation.schema.json` | **零改动**（本相位）；三段 description 重写归下游契约相位 |
| `.dev-team/architecture/config.json` | **零改动**（`pathRules` 缺省全开，本仓存量 0 违例） |
| `AGENT.md` / `CLAUDE.md` | 各删 1 行 `INDEX.toml` 提及（`openspec/specs/**` zero-touch，见 Q-5） |
| `packages/desktop/package.json` | `version` +1 patch（`0.7.39` → `0.7.40`）；`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 不随动 |
| `packages/desktop/src/types/generated/bindings.ts` / `.zod.ts` | `bindings:export` 重导：`ElementKind` 4→3、`EntryVia` 离场、`EntryAbsence` 进场、`ArchiInterfaceAsset.categories` 进场、`FileTreeMark` 4、诊断 11 |
| `packages/desktop/src/views/architecture/components/dashboard/element-tree.tsx` | 删 `domain` 的 `NetworkIcon` 分支与导入 |
| `packages/desktop/src/views/architecture/components/dashboard/file-tree.tsx` | 删 `ambiguous` 的行名与徽章两分支、注释「五值」→「四值」 |
| `packages/desktop/src/views/architecture/lib/marks.ts` | **零 diff**（已核实：只承载 `EdgeMark` 视觉映射、零 `FileTreeMark` 分支，`FileTreeMark` 五→四不触达）——实现期须说明 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 只改 `:268` 冷启动注释（`INDEX.toml` → 应生成集为空）；`:175` 的「三类分组」指**差异三列**（不符 / 孤儿 / 缺失）而非生成物种类 ⇒ 保留；`enabled = false` 分支已核实不存在 ⇒ 该半句零 diff（实现期须说明） |

### 测试面（仅登记改动面；用例改写归测试相位）

| 文件 | 改动面 |
|---|---|
| `.../core/archi/src/**/*_test.rs`（主要改动面：`parse/toml_test` / `graph_test` / `api/paths_test` / `scan/owner_test` / `scan/mod_test` / `api/extract/mod_test` / `tree_test` / `api/check_test` / `drift/{mod,config,report}_test` / `dto_test` / `edit/warnings_test` / `api/{mod,schema,diff,render}_test`；机械随动：`model_test` / `parse/mod_test` / `edit/layout_test` / `api/emit/rust_test` / `api/extract/ts_test`） | 三态 / 两值 / 两诊断 / entry 索引 / Owner 两态 / FileTreeMark 四值 / 第 6 条换词 / `categories` / INDEX 符号零命中 / `pathRules` 解析 / `ALL` 长度；`entry_state` / `generation_entry` 去参的调用点机械随动 |
| `.../core/archi/tests/vocabulary_test.rs` | 三面词汇长度 3 / 11 / 8 / 4 / 2；`EntryVia` 零命中 |
| `.../core/archi/tests/corpus/**`（`drift/*/models/*.toml` 与 `expected/*.json`） | `kind = "domain"` → `composite` 的夹具与期望值随动；`entry` 夹具补齐（生成物零导出变化 ⇒ 期望值只随模型夹具变化） |
| `.../core/foundation/src/layout/mod_test.rs` | 既有派生断言逐字保留；新增「`graph/` 一级只住 `model/`」实测读数 |
| `.../infra/archi/src/runner_test.rs` | 取段四态中 `ambiguousOwner` 一臂换 `siblingOverlap`；`INDEX.toml` 委托断言面随两类生成物收敛 |
| `.../infra/agent/src/{archi_knowledge_test,sdk/archi_tool_test,sdk/mount_test,sdk/loop_test,sdk/runner_test}.rs` | 知识三值 / `entry` 三态句 / `absence` 两值 / `categories` / 两类生成物 / 冷启动空集 / `INDEX` 零命中；体量门限按重测值重冻（`loop_test` 的 `remedy` 与 `runner_test` 的冷启动夹具随 delta 机械随动） |
| `.../src-tauri/src/bindings/mod_test.rs` | `DTO_TYPES` / `ARCHI_DTO_TYPES` 补 `EntryAbsence`（`EntryVia` 本不在册，见 Q-2）；`resolvedEntry` 字段序；`EntryAbsence` 产物在场 |
| `.../src-tauri/src/commands/archi/mod_test.rs` | `kind = "domain"` 夹具 → `composite`；`entry` 夹具补显式值（如 `App.Shop` / `App.Backend.Core.Archi` 的 `src/lib.rs`） |
| `packages/desktop/src/**/*.test.{ts,tsx}`（含 `views/architecture/**`、`app.test.tsx` / `lib/ipc-contract.test.ts` / `lib/ipc.test.ts` / `views/changes/change-detail-view.test.tsx`） | `kind: 'domain'` 夹具 → `composite`（共 7 个测试文件、11 处）；`mark: 'ambiguous'` 夹具删除；`resolvedEntry` 字面量补 `absence`；`contract-panel.test.tsx` 冷启动用例改三列全空 |

### 契约资产

| 文件 | 改动 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 已在工作树按本变更换面（path / entry、十一诊断、归属无歧义、`pathRules`）；本相位只复核，MUST NOT 列导出名 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 已在工作树换面（判据归位、根唯一闸删除、反馈取段八值）；零追加 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 已在工作树换面（kind 三值图标、归属标记两值）；零追加 |
| `.dev-team/architecture/decisions/0001-model-granularity.md` | 实现相位同批校正 §2 / §3 / §7 / §1 / §9（见 C12）；§4–§6 / §8 / §9 留痕段 MUST NOT 改 |
| `.dev-team/architecture/graph/model/*.toml` | 零拓扑（54 / 127 与方向不变）；六行登记适配见上 |
| 生成物（`.i.rs` / `.i.ts`） | 零导出变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate`，实现相位也不得手改生成物 |

### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 签名 | 说明 |
|---|---|---|---|---|
| `main_root` | `api/paths.rs` | 新增 `pub(crate)` | `fn main_root(paths: &[String]) -> Option<String>` | `path.first()` 的唯一字面点；透传命名与 crate 名诊断的主根 |
| `within_path` | 同上 | 修改 `pub(crate)` | `fn within_path(paths: &[String], entry: &str) -> bool` | I4 判据；形参由 `&ArchiElement` 改为路径列表，供 `graph.rs` 复用 |
| `range_covers` | 同上 | 新增 `pub(crate)` | `fn range_covers(outer: &str, inner: &str) -> bool` | 范围包含（文件型全等 / 目录型前缀），I4 / I6 同源 |
| `ranges_overlap` | 同上 | 新增 `pub(crate)` | `fn ranges_overlap(left: &[String], right: &[String]) -> bool` | I5 违例判据（任一方向包含） |
| `ranges_strictly_held` | 同上 | 新增 `pub(crate)` | `fn ranges_strictly_held(outer: &[String], inner: &[String]) -> bool` | I6 判据（每条严格落在某条祖先范围之内） |
| `duplicate_root` | 同上 | 保留（签名不变） | `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>` | I7 与写面第 6 条共用 |
| `duplicate_entry` | 同上 | 新增 `pub(crate)` | `pub(crate) fn duplicate_entry<'a, I>(entries: I) -> Vec<EntryConflict> where I: IntoIterator<Item = (&'a str, Option<&'a str>)>` | I8 与写面第 6 条共用；跳过 `None` / `"none"` / 非法形态 |
| `entry_state` | 同上 | 修改 | `pub fn entry_state(root: &Path, element: &ArchiElement) -> EntryState` | 去 `elements` 形参；检查面（含在盘判据） |
| `generation_entry` | 同上 | 修改 | `pub fn generation_entry(root: &Path, element: &ArchiElement) -> EntryState` | 去 `elements` 形参；生成面（声明即信任） |
| `entry_candidates` | 同上 | 删除 | — | 四支约定候选整支删除 |
| `generated_kind` | 同上 | 修改 | `pub fn generated_kind(language: Language) -> Option<GeneratedKind>` | `Unknown` → `None`（删除猜成 Rust） |
| `generated_rel` | 同上 | 新增 `pub(crate)` | `fn generated_rel(entry: &str, kind: GeneratedKind) -> Option<String>` | `<entry 目录>/<entry 主干>.i.<ext>` 的唯一派生 |
| `generated_path` | 同上 | 修改（签名不变） | `pub fn generated_path(root: &Path, entry: &str, kind: GeneratedKind) -> Option<PathBuf>` | 委托 `generated_rel` 后 `root.join` |
| `is_generated_file_name` | 同上 | 新增 `pub(crate)` | `fn is_generated_file_name(name: &str) -> bool` | 孤儿扫描的命名判据 |
| `index_path` / `INDEX_FILE_NAME` | 同上 | 删除 | — | 索引面整支删除 |
| `ModelGraph::diagnostics` | `graph.rs` | 修改（签名不变） | `pub fn diagnostics(&self) -> Vec<Diagnostic>` | 自实现组四类 → 六类（末尾两新诊断） |
| `OwnerIndex::build` | `scan/owner.rs` | 修改（签名不变） | `pub fn build(elements: &[ArchiElement]) -> OwnerIndex` | 同批建入口索引 |
| `OwnerIndex::owner_of` | 同上 | 修改（签名不变） | `pub fn owner_of(&self, rel_path: &str) -> Owner` | 先 `.i` 恒等命中，再最长前缀 |
| `scan` | `scan/mod.rs` | 修改（签名不变） | `pub fn scan(input: ScanInput<'_>) -> Result<ScanOutcome, CheckError>` | 不再产出 `findings` |
| `extract` | `api/extract/mod.rs` | 修改（签名不变） | `pub fn extract(element: &ArchiElement, file: &str, source: &str) -> Vec<ApiSymbol>` | 取根改 `main_root` |
| `check` | `api/check.rs` | 修改（签名不变） | `pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding>` | 并列段三步 + 实现段单支首错 |
| `render_all` | `api/mod.rs` | 修改（签名不变） | `pub fn render_all(root: &Path, snapshot: &ApiSnapshot) -> Result<Vec<GeneratedFile>, ApiError>` | 只产两类生成物 |
| `workspace_render` | `api/render.rs` | 修改（签名不变） | `pub fn workspace_render(root: &Path) -> Result<Vec<GeneratedFile>, ApiError>` | 删根唯一闸 |
| `def_shape` | `api/mod.rs` | 可见性 `private` → `pub(crate)` | `fn def_shape(definition: &Value) -> &'static str` | `categories` 与 `INDEX` 原口径同源 |
| `entry_problem_reason` | `api/mod.rs` | 修改（签名不变） | `pub(crate) fn entry_problem_reason(problem: &paths::EntryProblem) -> String` | 恰两臂（`Malformed` / `NotOnDisk`） |
| `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` | `api/mod.rs` | 删除 | — | 索引面整支删除 |
| `api_dir_artifacts` / `collect_artifacts` | `api/diff.rs` | 删除 | — | 孤儿扫描换「命名判据 + 全仓遍历」 |
| `compare` | `api/diff.rs` | 修改（签名不变） | `pub fn compare(root: &Path) -> Result<ArtifactDiff, ApiError>` | 孤儿面换根，三列语义不变 |
| `load_config` | `drift/config.rs` | 修改（签名不变） | `pub fn load_config(root: &Path, known: &BTreeSet<String>) -> Result<CheckConfig, String>` | 第三键解析与校验 |
| `drift_severity` / `drift_fix_scope` | `drift/report.rs` | 修改（签名不变） | `pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity` / `pub fn drift_fix_scope(kind: ArchiDriftKind) -> FixScope` | 两新值 P2 / `Path`；`AmbiguousOwner` 零臂 |
| `upsert_warnings` | `edit/warnings.rs` | 修改（签名不变） | `pub fn upsert_warnings(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>` | 第 6 条换词并扩到同入口 |
| `assets_hash` | `drift/mod.rs` | 修改（签名不变） | `pub fn assets_hash(root: &Path) -> String` | 覆盖面三类 |
| `EntryAbsence::as_str` / `EntryAbsence::ALL` | `dto.rs` | 新增 | `pub fn as_str(self) -> &'static str` / `pub const ALL: [EntryAbsence; 2]` | `undeclared` / `disabled`，逐值对拍 |

### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `EntryAbsence` | `dto.rs` | 新增 | 二值出线枚举（`undeclared` / `disabled`），`Serialize` / `Deserialize` / `specta::Type` + `ALL` + `as_str` |
| `EntryState` | `api/paths.rs` | 修改 | `Absent(EntryAbsence)`（原单元变体带载荷）；`Resolved` / `Invalid` 形状不变 |
| `EntryProblem` | 同上 | 修改 | 恰 `Malformed { entry }` / `NotOnDisk { entry }` |
| `EntryConflict` | 同上 | 新增 `pub(crate)` | `{ entry: String, fqns: Vec<String> }`，进程内、零线面 |
| `RootConflict` | 同上 | 零改动 | `{ path, fqns }`，`duplicate_root` / 写面共用 |
| `ArchiResolvedEntry` | `dto.rs` | 修改 | `{ path: Option<String>, absence: Option<EntryAbsence>, problem: Option<String> }`；三字段不省略 |
| `ArchiInterfaceAsset` | 同上 | 修改 | + `categories: BTreeMap<String, usize>`（插在 `reexports` 与 `abstract` 之间——字段序即线序） |
| `ElementKind` | 同上 | 修改 | 4 → 3（删 `Domain`）；线格式不变 |
| `FileTreeMark` | 同上 | 修改 | 5 → 4（删 `Ambiguous`） |
| `DiagnosticKind`（`ArchiDiagnosticKind`） | 同上 | 修改 | 9 → 11（`EntryOutsidePath` / `DuplicatePath` 末位追加） |
| `Owner` | `scan/owner.rs` | 修改 | 3 → 2（`Element` / `None`） |
| `ScanOutcome` | `scan/mod.rs` | 修改 | 删 `findings` 字段（`report` / `edges` 不变） |
| `CheckConfig` | `drift/config.rs` | 修改 | + `path_rules: PathRules` |
| `PathRules` / `PathRule` | 同上 | 新增 | `{ disabled: Vec<PathRule> }`（`Debug/Clone/Default/PartialEq/Eq`）/ `{ rule: ArchiDriftKind, reason: String }`（rule 只收两新值） |
| `ArchiDriftKind` | `drift/report.rs` | 修改 | 7 → 8（删 `AmbiguousOwner`，末位追加两范围判据） |
| `EntryVia` | `dto.rs` | 删除 | 约定候选删除后 `convention` 无产出者、`explicit` 退化为 `path.is_some()` |
| `EntryForm` / `GeneratedKind` / `Language` / `ApiError` / `EditWarning` / `ArchiDriftReport` | 既有 | 零形状变化 | `EntryForm` 的派生改为入口自派生（doc 随动） |

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `pathRules.disabled[]` | `.dev-team/architecture/config.json`（读取面 `drift/config.rs`） | 新增键（仓库实例零改动） | `[{ rule: "siblingOverlap" \| "ancestorContainment", reason: string }]` | `[]`（全开） | 减项；`rule` 封闭二值、`reason` 必填非空白；`off` 只关报告、不改归属；未知键 / 非法 rule → `Err` |
| `version` | `packages/desktop/package.json` | 修改 | `string` | `0.7.39` → `0.7.40` | `tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 版本行 MUST NOT 随动 |

<!-- 路由 / API 设计：本变更零新增 IPC 命令、零 HTTP 端点、零参数面变化；`archi_module` / `archi_api_check` / `archi_api_generate` 的出参形状只随 DTO 字段（`absence` / `categories`）与生成物两类变化，故整段省略。 -->

---

## 数据模型 (Data Model)

### `entry` 三态与判据归属

| 模型声明 | `EntryState` | 检查期 `apiEntryMissing` | 实体产出 |
|---|---|---|---|
| 省略 | `Absent(Undeclared)` | 恰一条（warn） | 零 `.i`、零入口级测试、跳过架构-代码检查 |
| `entry = "none"` | `Absent(Disabled)` | 零 | 零 |
| 有值，形态非法 | `Invalid(Malformed)` | 一条（warn；解析期已被 `invalidValue` 先拦，留给进程内构造面） | 零 |
| 有值，不在盘 | `Invalid(NotOnDisk)` | 一条（warn；契约先行合法） | 生成面仍可产出 |
| 有值，越界 / 重复 | **不进 `EntryState`** | 不可达 | 装载期停摆 |
| 有值，全通过 | `Resolved { form, entry }` | 零 | `<entry 主干>.i.<ext>` |

`api` 与 `entry` 正交：`api = none` 不再豁免入口判据；「无入口」只有 `entry = "none"` 一条表达路径。

### 不变式 ↔ 机制对表（I1–I10）

| # | 不变式 | 级别 | 唯一机制 |
|---|---|---|---|
| I1 | `entry` 三态显式 | warn | `apiEntryMissing`（`Absent(Undeclared)` / `Invalid`） |
| I2 | 单值 + repo 相对 + 源扩展名 | warn（解析期 `invalidValue` 先拦） | `EntryProblem::Malformed` |
| I3 | `path` ≥ 1（`package` / `module`） | warn | `noPath`（`composite` 零条目） |
| I4 | `entry ∈ path` | **停摆** | `DiagnosticKind::EntryOutsidePath` |
| I5 | 同级范围互不包含 | warn + 开关 | `ArchiDriftKind::SiblingOverlap` |
| I6 | 子范围严格落在最近持 `path` 祖先内 | warn + 开关 | `ArchiDriftKind::AncestorContainment` |
| I7 | 同一归一路径被两元素声明 | **停摆** | `DiagnosticKind::DuplicatePath`（message「重复的根」） |
| I8 | 跨元素 `entry` 唯一 | **停摆** | `DiagnosticKind::DuplicatePath`（message「重复的入口」） |
| I9 | `composite` 可空 `path`；非空受 I5 / I6 | — | 与 I5 / I6 同一判据面 |
| I9′ | 容器持 `path` 的反向纪律 | 散文 | 零机械判据 |
| I10 | `.i` 归属由 `entry` 派生 | — | `OwnerIndex` 入口索引恒等命中 |

分级尺子只有一条：归属无唯一答案（I4 / I7 / I8）停摆；能算出答案但声明未完成 / 存量不合理（I1 / I2 / I3 / I5 / I6）warn。`EntryState` 与 `EntryProblem` 只承载 warn 面两值，停摆判据不在检查期出线（MUST NOT 文案分叉）。

### 范围判定与两条漂移判据

| 运算 | 定义 | 消费面 |
|---|---|---|
| `normalize_root` | `\`→`/`、剥 `./`、去尾 `/`；不去扩展名 | 全部 |
| 文件型 | 归一后末段 ∈ `rs/ts/tsx/js/jsx`（`is_source_file` 同源） | I4 / I5 / I6 |
| `range_covers(A, B)` | A 目录型 ∧（B == A ∨ B 以 `A/` 起首）∨ B == A | I4 / I6 |
| `ranges_overlap(X, Y)` | ∃x∈X,y∈Y：cover(x,y) ∨ cover(y,x) | I5 |
| `ranges_strictly_held(P, C)` | ∀c∈C ∃p∈P：c ≠ p ∧ cover(p,c) | I6 |
| 最近持 `path` 祖先 | 沿 FQN 段链向上第一个 `path` 非空元素 | I6 |

两条漂移条目：`from` / `to` 为元素对（I5 左/右、I6 子/祖先），`occurrences` 两条（双方范围串，`line = 0`、`specifier = None`、`type_only = false`），`gate` 取子 / 左元素的事实投影；`pathRules.disabled` 命中即不产出，`matched[]` / `unmatchedFiles[]` / 归属逐字段不变。

### 归属索引与生成物命名

| 输入 | 判据 | 结果 |
|---|---|---|
| `<entry 目录>/<entry 主干>.i.rs` / `.i.ts` | `BTreeMap<rel, fqn>` 恒等命中 | `Owner::Element { fqn }` |
| 其他源文件 | `normalize` 后最长前缀（目录型 `prefix + "/"`、文件型全等） | `Owner::Element` / `None` |
| 盘上遗留 `.i.{rs,ts,tsx,js,jsx}` | `is_generated_file_name`（stem 非空、标记段 `i`） | 进孤儿扫描候选；不在应生成集即 `orphaned` |

`generated_rel` 只产 `.rs` / `.ts` 两种（`GeneratedKind` 二值）；五扩展名的命名判据用于**发现**遗留生成物（含历史 `.i.tsx` / `.i.js`），两者刻意不对称（proposal §七「孤儿枚举面收窄」）。

### 两新诊断与报告口径

| 诊断 | 触发 | `file` / `line` | message 必含 |
|---|---|---|---|
| `entryOutsidePath` | `entry` 有值且未落在 `path` 范围 | 该元素声明位置 | 元素 FQN、入口值、`path` 集合 |
| `duplicatePath`（根） | 同一归一 `path` 被 ≥2 元素声明 | 冲突组字典序首元素 | 「重复的根」+ 双方 FQN + 归一路径 |
| `duplicatePath`（入口） | 同一 `entry` 值被 ≥2 元素声明 | 同上 | 「重复的入口」+ 双方 FQN + 入口值 |

报告面：`version` 仍 `4`（字段面零变化）；`ArchiDriftKind::ALL` 8；`ArchiApiFindingKind::ALL` 11；`status` 五值推导与 `passed` 三合取逐字不变；`warnings[]` / `apiFindings[]` 全量参与但不抬 `passed`；`modelHash` 覆盖 `graph/model/*.toml`（六行字节改动 ⇒ 必变）；`assets_hash` 覆盖三类资产（索引退出）。`categories` 从 `INDEX.toml` 迁到 `ArchiInterfaceAsset`（同一次 `$defs` 遍历，`def_shape` 单点）；`x-common.degraded` 计数列随索引退役，四值词表与取值校验保留。

### 持久化

- 报告落盘仍由 `crates/infra/archi` 的 `write_report` 负责（零改动），本变更只改 **哪些条目进 `warnings` / `apiFindings`** 与两份资产哈希覆盖面。
- `INDEX.toml` 删除后**不再有任何生成物落在 `<archi_dir>/graph/`**；`graph/` 一级只住 `model/`。
- 4 份 `.i.rs` 落点不变（入口补的是既存 `src/lib.rs`），逐字节不变；`.i.ts` 仍零实例。

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增 crate 依赖**：全部新增引用都在既有模块 / 依赖边内（`graph → api::paths`、`scan::owner → api::paths`、`drift::{config,mod} → api::paths`、`dto → api::def_shape`、`edit → dto::DiagnosticKind`）。
- `toml_edit` 仍被 `edit/**` 使用，`crates/core/archi/Cargo.toml` **零改动**（只删 `api/schema.rs` 的导入）。
- `archi/src/lib.rs` **零改动**：`PathRule` / `PathRules` 经 `pub mod drift::config` 可命名、`EntryAbsence` 经 `pub mod dto` 可命名，delta 未要求根面再导出；根面再导出属 AC-14 的「表外」面，MUST NOT 为便利扩面。

### 构建 / 测试依赖

- **零新增**：无 dev-dependency、无新夹具库（`TempDir` RAII 形态沿用）。
- 工具链命令面零变化；`bindings:export`（`cargo run -p export-bindings` + `tsc -p tsconfig.zod.json`）是本变更的**生成物刷新步骤**（前端绑定必须重导）。
- 测试门限（`archi_knowledge_test` 的双字节锚、`vocabulary_test` 的词汇长度）由测试相位按重测值重冻——实现相位 MUST NOT 为凑旧锚删掉 `path` / `entry` 纪律句。

---

## 决策留痕

- **D-1 · `path.first()` 收敛到一个字面访问器 `main_root`**：AC-1 要的是「入口派生面零命中」，而 `crate_root`（跨 crate 诊断）、`module_refs`（透传命名）、`extract`（crate 名诊断）仍需「首条 `path`」这一事实。三处各自 `.first()` 会让「唯一残留」不可机械断言，故新增 `paths::main_root`（`paths.first()` + `checked_root`）作为唯一字面点，三处**只改取根一行**（命名 / 取数规则零改动）；`form_of` 与 `entry_candidates` 的 `path.first()` 随入口链一起删除。`module_name` 语义（末段）不变，仍是透传命名/诊断的取名入口；语义消费者是 module_name 家族，`main_root` 只是它的取根访问器（spec 的「唯一消费者 module_name」按语义读，见 Q-8）。
- **D-2 · `EntryForm` 改由入口自身派生**：原派生用 `entry == path.first()` 判 `SingleFile`，而 `path.first()` 必须退出入口派生。新判据只看入口串：`.../src/lib.rs` → `Crate`；末段 `mod.rs` / `index.ts(x)` / `index.js(x)` → `SubdirModule`；其余 → `SingleFile`。`EntryForm` 只服务 `EmitTarget.form` 与未接线的 `ts_import_specifier`（本仓零 `.i.ts`），语义变化零现网影响；`main.rs` 形态从 `SubdirModule` 变 `SingleFile` 属预期（待 TS 侧接线时重新定档，Q-4）。
- **D-3 · `"none"` 先比原文再归一**：`"./none"` 归一后也是 `"none"`，若先归一会被当成第二态，等于给「明说无入口」开第二种写法。解析期与 `resolve` 两处都按「原文 == `"none"` → 第二态；否则归一后按路径判」。
- **D-4 · `generated_rel` + `is_generated_file_name` 两个单点**：orphan 扫描（`diff`）与归属（`owner`）都需要「生成物落点」知识。`owner` 用 `generated_rel` 建恒等索引；`diff` 只需命名判据（含 `.i.tsx` / `.i.js` 等遗留形态），用 `is_generated_file_name`。`generated_path` 委托 `generated_rel`，落点规则不出现第二份。
- **D-5 · 停摆判据落 `graph.rs`，原语留 `paths`**：`graph` 是「结构诊断」的唯一归口，新诊断必须在 `diagnostics()` 的固定序里；但它 MUST NOT 自写 trim / 前缀比较，故 `within_path` 改吃 `&[String]`、`duplicate_root` 泛化入参、新增 `duplicate_entry`，全部由 `graph` 消费。`EntryProblem` 因此只余两值（`Malformed` / `NotOnDisk`），检查期不可能看到越界/重复。
- **D-6 · `entry_state` / `generation_entry` 去掉 `elements` 形参**：跨元素唯一搬到装载期后，这个形参只剩「看起来还在判」的误导；保留一个恒被忽略的参数比删掉更坏。150 处测试调用点是机械去参（不改断言），归测试相位的编译随动。
- **D-7 · `apiEntryMissing` 提升为并列段 ⓒ**：实现段 ① 在 schema 缺时短路；本仓 33 个 `schemaMissing` 元素里绝大多数未声明 `entry`，若入口判据留在实现段 ②，豁免一删就会出现「参与面扩大、命中面反而缩小」的假读数。故并列段为 `ⓐ schemaMissing / apiUnexpected` → `ⓑ docMissing` → `ⓒ apiEntryMissing`，三步各报一条；实现段仍单支首错。
- **D-8 · 删 `ScanOutcome.findings` 死通道**：`ambiguousOwner` 是唯一生产者，删除后字段恒空。保留它会让「扫描侧留痕」变成一句假话，也让测试断言恒真；故字段与 `drift::check` 的逐条分桶循环同批删除（`push_by_tier` 仍被 P3 家族使用）。
- **D-9 · `degraded_marks` 删除而取值校验内联**：该函数同时承担「计数」与「取值校验」两个消费者；索引删除后计数面消失，但校验不能丢。把「收集 + 校验」折成单趟递归 `verify_degraded_marks`，pointer 文案与四值词表逐字保留——这样 `degraded_marks` 符号可按 delta 零命中，校验行为不变（ADDED requirement 的 scenario）。
- **D-10 · `categories` 与 `def_shape` 同源同趟**：`interface_asset` 的 `$defs` 循环内同时决定 `types` / `reexports` 与 `categories`，零额外读盘；`def_shape` 只改可见性、内容不动（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`）。
- **D-11 · `PathRule.rule` 复用 `ArchiDriftKind`，不造第二个封闭枚举**：配置值域与漂移词表逐字同名；`load_config` 只接受 `SiblingOverlap` / `AncestorContainment` 两值并以 `as_str` 拼合法值清单。`PathRules` / `PathRule` 公开（`CheckConfig` 的字段类型必须可命名），`pathRules.disabled` 为空 = 全开。
- **D-12 · 知识文本只加 `kind` 三值与两纪律句，不加 gate / api 值域行**：`desktop-archi-agent` 的「值域由工具面承载、骨架 MUST NOT 再写值域行」是本轮更具体的约束；`desktop-archi-model` 的「知识文本对 kind / gate / api 承担呈现」按前者收窄解释（`kind` 三值语义 bullet 是新要求，gate / api 保持既有「工具面承载」）。`domain` / `INDEX.toml` / 「入口三态解析链」零命中。
- **D-13 · DTO 清单按实况登记**：`EntryVia` 当前**不在** `DTO_TYPES` / `ARCHI_DTO_TYPES`（它只经产物断言在场），所以「`EntryAbsence` 替换 `EntryVia`」在清单上不可能一换一；实现按「`EntryAbsence` 补入两清单」处理，长度断言 112 → 113、26 → 27。delta 的「成员数不变」应读作**线面类型注册表**一换一（`EntryVia` 离场 / `EntryAbsence` 进场），不是测试清单长度（Q-2）。
- **D-14 · 零 diff 面必须解释而不是硬造改动**：`infra/archi/runner.rs`（无字面量，映射自动随动）、`edit/mod.rs`（无 `ambiguousOwner` 残留）、`infra/agent/archi_knowledge.rs`（词表取 `ALL`）、`lib/marks.ts`（零 `FileTreeMark` 分支）、`architecture/config.json`（缺省全开）、两份 `.schema.json`、`src-tauri/Cargo.toml` / `tauri.conf.json`、`lib.rs`（根面再导出非 delta 要求，`pub mod drift::config` / `pub mod dto` 已可命名）——均按 AC-14「表内零 diff 须说明」处理。
- **D-15 · 读数口径按实测定稿（`status = warnings`）**：`status` = `warnings`，顶层 `warnings` = **92**（存量 `unfulfilledDeclaration` 50 + `undeclaredDependency` 42，本变更零改动），`model.warnings` = 0，`passed` = `true`；新增 41 条 `apiEntryMissing` 全 `warn`，不抬 `passed`、也不改 `status`（推导序 `skipped → errors → noChanges → warnings → clean`，`warnings` 分支先于 `clean` ⇒ `clean` 在本仓不可达）。proposal §十一 一 / AC-11、`repo-archi-model` 与 `desktop-archi-api-check` 的 Module Contract 两行已同口径收口；MUST NOT 再写「`status = clean`」「顶层 `warnings` 为空」「抬成 `warnings` 即判据缺陷」（R18）。
- **D-16 · 索引删除的三处同批**：`INDEX_FILE_NAME` / `index_path` / `build_index` 等符号删除、`collect_assets` 去索引根、`git rm graph/INDEX.toml` 必须在同一批落地——任何一处提前 / 滞后都会让旧文件既不在应生成集也不在枚举集（R16）。
- **D-17 · 编译闸只落在「调用点已收口」的段末**：本变更的符号删除几乎都是跨文件的（载荷 / 形参 / 变体 / 字段），`cargo check` 是唯一能一次判红的面。任务面因此只有两组「同一编译单元」的多段合并——§1–§3（`EntryState` / `EntryProblem` 载荷、`entry_state` / `generation_entry` 去参、`generated_kind` 收窄为 `Option`、`entry_candidates` 离场，调用点横跨 `api/{mod,check}.rs` 与 `dto.rs`）与 §7–§8（`ArchiDriftKind::AmbiguousOwner` 离场会让 `edit/warnings.rs` 第 6 条的同名引用立刻红）；其余每段自带闸，且**删字段 MUST 与唯一消费者同批**（`ScanOutcome.findings` ↔ `drift/mod.rs` 的落桶循环，即 D-8 的执行面）。MUST NOT 把闸放在某段末而把该段的消费点排到后段——那会让「闸」变成一句假话。
- **D-18 · 三处注释陈述随索引删除换面（C13）**：索引文件与符号删净后，`compose.rs:314` / `sdk/tools.rs:448` / `commands/archi/mod.rs:257` 会成为产品源码里仅存的三处「`INDEX.toml` 是生成物」措辞，其中末者在改动前即**假陈述**（应生成集已不含索引）。它们登记在 proposal「变更范围 - 实现文件」并经 AC-7 的「陈述零命中」锚兜底；本轮回溯时索引删除已落地、三处未随动，故按「下游补做」执行——三处**只改措辞**：锁面 glob / 规则序 / fail-closed、写闸射程与校验单点、命令行为与出参四键逐字不变；「三类差异」一词在任何一处 MUST NOT 被一并改写（它指 `mismatched` / `orphaned` / `missing` 三列）。

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| AC-1 `path` 语义单点 | C3（`main_root` 唯一字面点；`entry_candidates` / `form_of` 去 `path.first()`）；`normalize_root` 仍 `paths` 单点；`package` 两条 `path` 的解析期校验零改动 |
| AC-2 `entry` 三态 | C1（值面四类拒收）+ C3（三态 + 两值 `EntryProblem` + 生成面）；「数据模型 · entry 三态」表逐态对表 |
| AC-3 装载期停摆两判据 | C2（`entryOutsidePath` / `duplicatePath`，message 分指、双方 FQN、`file:line`）；`graph_view` 清空由既有停摆语义保证 |
| AC-4 `.i` 归属 entry-keyed | C5（入口索引恒等命中；三符号删除；`Owner` 两值、**无 `ALL` / `as_str`**——进程内派生态不出线，MUST NOT 为断言新增该常量；机械词汇锚只作用于五个出线 / 报告面枚举；三处消费锚的第一处实为 `OwnerIndex::owner_of`，proposal 写作 `resolve`，见 Q-10） |
| AC-5 豁免删除与入口债不遮蔽 | C4（并列段 ⓒ；`api = none` 同支；`absent(D)` 零条） |
| AC-6 词汇长度 | C10 +「类型定义」表（3 / 11 / 8 / 4 / 2；`ALL` 与 `as_str` 双向对拍由测试相位锚定）。**零命中口径**：`domain` 的判据面是 **kind 值**（`"domain"` 字面量 / `ElementKind::Domain`）在产品源码与知识文本零命中——无关同名词（`foundation::layout::domain_dir_name` / `workflow::model::domain` / `archi_tool::{domain_value, optional_domain}`）不在判据面，MUST NOT 被当成残迹 |
| AC-7 `INDEX.toml` 全删 | C6 + C13 + D-16 / D-18（五符号零命中、`collect_assets` 三类、`assets_hash` 三类、孤儿扫描零索引根；**三处「索引是生成物」陈述零命中**，锁面 / 写闸射程 / 命令出参逐字不变）。**口径**：五符号的零命中限 `archi` crate 的产品源码——`orchestration::port::IndexEntry` / `checks::PlanIndexEntry` / `vcs` 的 `IndexEntry` 是同名无关符号，MUST NOT 判为索引残迹 |
| AC-8 搬位不净损失 | C7（同趟 `$defs` 遍历、`def_shape` 单点、绑定含该字段） |
| AC-9 投影三态 | C3（`absence` 两值 + `null` 三字段投影）；`EntryVia` 绑定零命中 |
| AC-10 范围不变式 | C8 +「不变式 ↔ 机制对表」；`pathRules` 命中 / 非法配置 / `off` 不改归属 |
| AC-11 六行适配与读数 | C12 + 头段读数（54 / 127、`apiEntryMissing` 41、`docMissing` 35、`schemaMissing` 33、`apiUndeclared` 4（12 − 8，见 Q-9）、诊断 0、`modelHash` 变、4 份 `.i.rs` 不变、`status = warnings` / 顶层 `warnings` 92 / `model.warnings` 0 / `passed = true`；口径按 proposal §十一 一 定稿，见 D-15） |
| AC-12 `entry = "none"` 单点 | C12（`Desktop.GeneratedBindings`）+ C4（零 finding） |
| AC-13 spec delta 形态 | 由 propose 相位交付（十二本）；本设计不改 spec；`desktop-archi-api-check` 的 Module Contract 两行读数与 AC-11 同口径（`warnings` / `true`，proposal §十一 四） |
| AC-14 版本与改动集 | C12 + C13 +「变更清单」逐行；零 diff 行按 D-14 说明；`src-tauri/Cargo.toml` 与 `openspec/specs/**` 零改动 |
| AC-15 零拓扑改动 | 头段 + C12（54 / 127 与方向不变；本相位 `archi_element` / `archi_relation` 零调用） |
| AC-16 本相位禁令 | 头段（零 `.schema.json` 写入、零 `archi_generate`、零生成物字节变化） |

---

## 待决问题 (Open Questions)

**已关闭（按 proposal 定稿或落地实测收口，保留判据出处）**

- **Q-1（关闭）· 读数口径**：proposal §十一 一 已将 AC-11 收口为 `status = warnings` / 顶层 `warnings` = 92（50 + 42）/ `model.warnings` = 0 / `passed = true`，并删除「抬成 `warnings` 即判据缺陷」一句；`repo-archi-model:212/:235`、`desktop-archi-api-check:128/:134` 同批换面（proposal §十一 四）。本设计的 D-15 即定稿口径，spec 清洗轮不再承担这处改词。
- **Q-5（关闭）· spec 机械替换面**：proposal AC-14 与「不要修改」已一致为 `openspec/specs/**` zero-touch；`AGENT.md` / `CLAUDE.md` 只各删 1 行 `INDEX.toml` 提及（本设计的 C12）。
- **Q-6（关闭）· 六行适配的写权**：六行已落盘（`02` / `03` / `06` 三个 `M`），模型写权在实现期满足；4 份 `.i.rs` 未落 `orphaned` 即证。
- **Q-9（关闭）· `apiUndeclared` 读数**：proposal AC-11 已把「12 → 4」登记为**记账项（不作为失败判据）**并引本问题；落地读数与推导逐位吻合（见 `tasks.md` 收口读数）。

**仍待决**

- **Q-2（DTO 清单长度，待 propose 复核）**：`EntryVia` 当前不在 `DTO_TYPES`（它只经产物断言在场），所以「`EntryAbsence` 替换 `EntryVia`」在测试清单上不可能一换一；实现按 D-13 落到 112 → 113。proposal 的 `bindings/mod_test.rs` 行与 `desktop-ipc-type-bindings` 仍写「成员数不变」——两口径需在 propose 复核或 spec 清洗轮对齐（不影响行为，只影响清单长度断言与措辞）。
- **Q-3（知识体量）**：`archi-knowledge.md` 净增三值 bullet 与两纪律句后，`archi_knowledge_test` 的 2022 B / 2211 B 双锚必然失效；按 delta 要求「按重测值同批冻结」，精确值由测试相位测后回填（本设计不写测试）。
- **Q-4（`EntryForm` 语义）**：`SingleFile` 的判据从「入口 == 根」变为「入口不是 crate / 目录入口形态」，`main.rs` 一类入口由 `SubdirModule` 变 `SingleFile`。当前只影响未接线的 `ts_import_specifier`；TS 侧接线时需重新确认（`EntryForm` 是否该按扩展名 / 文件名二元判定）。
- **Q-7（`api/emit/**` 的陈述句）**：`emit/mod.rs` / `emit/ts.rs` 的 doc 仍写「形态由入口与根的关系派生」。本变更按「不要修改 `api/emit/**`」保持零 diff，该陈述句留待文档清理轮；不影响行为（`EntryForm` 的新派生在 `paths::form_of`）。
- **Q-8（`path.first()` 的唯一性口径，待 propose 复核）**：AC-1 写「唯一残留是 `module_name(path.first())`」，但实现把「首条 `path`」收进 `paths::main_root`（`paths.first()?` 的唯一字面点），`module_name` 只吃根串、不再取 `.first()`；`crate_root`（跨 crate 诊断）与 `extract` / `module_refs`（透传命名）三处改经 `main_root` 取名（命名 / 取数规则零改动）。语义上「入口派生面零 `path.first()`、取根单点」成立，机械锚应按 `main_root` 读；建议 propose 复核该句（与 Q-10 同类：机械锚的符号名应在提案面可直接 grep）。
- **Q-10（AC-4 的第三处匹配臂名，待 propose 复核）**：AC-4 写「`scan/owner.rs` 的 `resolve`」，但该文件（含基线 `HEAD`）只有 `OwnerIndex::owner_of`，无 `resolve`；`scan/mod.rs` 的 `resolve` 是 specifier → 路径的解析器、不触 `Owner`。本设计按语义把第一处匹配臂锚为 `OwnerIndex::owner_of`，另两处（`api/extract` 的 `reexport_ok` / `tree.rs` 的 `mark_of`）逐字成立。这与已修正的 `Owner::ALL` 同属「机械锚指向不存在的符号」：MUST NOT 为满足断言新增 `resolve` 函数；措辞由 propose 复核（若按本设计读法，AC 文字可改为 `scan/owner.rs` 的 `owner_of`）。

---

## 边界

- **不做**：41 个待补 `entry` 的元素治理（`Backend` / `Desktop` 吞并 Shell、余 39 补 `entry`）；容器绑 `path`；目录整改；测试文件位置（归 test-design 软提示）；前端第一份契约；把 `models/` 改名 `assets/`；`0002` 裁定记录（历史留痕）。
- **MUST NOT 触碰**：`scan/exclude.rs` 与 `OwnerIndex::normalize` / `prefix_matches`；`edit/{apply,layout,messages}.rs`（文本层与 23 值错误面）；`api/{contract,emit/**}`（渲染 / 写闸规则；`emit` 的 doc 陈述句见 Q-7）；`crates/core/orchestration/**`；`openspec/specs/**`；`decisions/0002-contract-dir-mirrors-fqn-layers.md`；`.dev-team/architecture/config.json`（本仓实例）；`src-tauri/Cargo.toml` / `tauri.conf.json`；两份 `.schema.json` 与 `Foundation.schema.json` 的 op 面。
- **本相位禁令**：零 `archi_element` / `archi_relation` / `archi_generate` 调用；零 `.schema.json` 写入；零生成物字节变化；零拓扑改动。
- **范围内的纯措辞面**：C13 的三处注释（`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs`）只改陈述、零行为；除这三处外，其余注释 / 文档的措辞清理按 Q-7 / Q-8 留给文档清理轮。
