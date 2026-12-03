# 任务: archi-model-path-entry

> 依据 `design.md`（C1–C13 / D-1–D-18）与 `proposal.md` 的验收标准。**次序即依赖**：定义面（paths / dto / parse / graph）先落，检查期与归属面才能编译；生成物面必须与 `git rm graph/INDEX.toml` 同批；漂移面在 `ArchiDriftKind` 换面后写面第 6 条才能取到新词；工具面与知识最后随 DTO / 词汇收口；三处「索引是生成物」陈述随索引删除换面（C13 / AC-7，实现期补做）。
> **测试用例改写归测试相位**，本清单只含实现与**编译随动**（去参 / 夹具字面量），不含用例设计。实现相位以 `cargo check -p archi`（库面）为编译锚点（§1–§3 合并为一个编译单元），`cargo check --workspace` 在 §9 后收口；`--all-targets` 的测试面由测试相位转绿。
> **本相位（设计）不落任何架构写**：零 `archi_element` / `archi_relation` / `archi_generate`，零 `.schema.json` 写入。`kind` 行与 §10 的五行 `entry` 适配属实现相位（需模型写权，见 design Q-6）；`kind` 行按 §1 与 `ElementKind` 4→3 同批落地。

## 0 · 前置核对（零落笔）

- [x] 确认起手读数与 `design.md` 头段一致：`graph/model/*.toml` 为 54 元素 / 127 关系；`archi_drift` 报告 `errors = 0` / `warnings = 92` / `apiFindings = 80`（`docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12）/ `structuralErrors = []` / `status = warnings` / `passed = true`
- [x] 确认 `git status --porcelain` 只有三份模块文档（`.dev-team/architecture/models/Backend/Core/Archi.md`、`Backend/Infra/ArchiRuntime.md`、`Desktop/Views/Architecture.md`）与本 change 目录；若文档未在工作树，先按 design「契约资产实况」核对再继续
- [x] 确认 `.dev-team/architecture/graph/INDEX.toml` 在盘（442 行）且 `graph/` 一级只有 `model/` 与它；确认 `git ls-files .dev-team/architecture/graph/INDEX.toml` 命中（`git rm` 的前提）
- [x] 确认版本现状：`packages/desktop/package.json` = `0.7.39`；`src-tauri/tauri.conf.json` 为 `"version": "../package.json"`；`src-tauri/Cargo.toml` 有独立版本行（MUST NOT 随动）
- [x] 确认 `bindings.ts` / `bindings.zod.ts` 起手干净（`git status --porcelain -- packages/desktop/src/types/generated` 为空）
- [x] 确认 `.dev-team/architecture/graph/model/06-frontend.toml` 的 `Desktop.Components.Standard` 起手为 `kind = "domain"`（§1 同一任务阶段的手改对象；改后为 `composite`）

## 1 · 定义面 I：入口链、判据原语与 `kind` 三值化同批（C3 / C5 / C10 的底座，D-1–D-6）

- [x] `.../core/archi/src/api/paths.rs`：`EntryState::Absent(EntryAbsence)`、`EntryProblem` 收缩为 `Malformed { entry }` / `NotOnDisk { entry }`；`resolve(root, element, require_present)` 只余显式分支（未声明 / 原文 `"none"` / 形态 / 在盘），删 `within_path` / `duplicate_of` 的调用与 `entry_candidates` 整函数
- [x] 同文件：`entry_state(root: &Path, element: &ArchiElement)` / `generation_entry(root: &Path, element: &ArchiElement)` 去掉 `elements` 形参（内部转调新 `resolve`）
- [x] 同文件：新增 `pub(crate) fn main_root(paths: &[String]) -> Option<String>`（`paths.first()` 的唯一字面点）；`form_of(entry: &str) -> EntryForm` 改为入口自派生（`.../src/lib.rs` → `Crate`；末段 `mod.rs` / `index.ts(x)` / `index.js(x)` → `SubdirModule`；其余 → `SingleFile`）
- [x] 同文件：新增范围原语 `range_covers(outer: &str, inner: &str) -> bool`、`ranges_overlap(left: &[String], right: &[String]) -> bool`、`ranges_strictly_held(outer: &[String], inner: &[String]) -> bool`；`within_path(paths: &[String], entry: &str) -> bool` 改为 `pub(crate)` 并复用 `range_covers`
- [x] 同文件：新增 `pub(crate) struct EntryConflict { pub entry: String, pub fqns: Vec<String> }` 与 `duplicate_entry<'a, I>(entries: I) -> Vec<EntryConflict>`（跳过 `None` / 原文 `"none"` / 非法形态；按归一值字典序出线）；`duplicate_root` / `RootConflict` 保留
- [x] 同文件：`generated_kind(language) -> Option<GeneratedKind>`（`Unknown` → `None`）；新增 `generated_rel(entry, kind) -> Option<String>` 与 `is_generated_file_name(name: &str) -> bool`；`generated_path` 改为委托 `generated_rel`
- [x] 同文件：全文件 doc 改「入口同级 / 三态 / 覆盖范围」，删约定候选与「入口根锚」措辞（`INDEX_FILE_NAME` / `index_path` 留到 §5 与消费面同批删）
- [x] `.../core/archi/src/dto.rs`：新增 `EntryAbsence`（`undeclared` / `disabled`，`ALL` + `as_str` + serde + specta）；删 `EntryVia`；`ArchiResolvedEntry` 的 `via` 换 `absence: Option<EntryAbsence>`；`resolve_entry(root, element)` 三态映射（`Undeclared` → problem 非空；`Disabled` → problem `null`）
- [x] 同文件：`ArchiDiagnosticKind` 末位追加 `EntryOutsidePath` / `DuplicatePath`（`ALL` 11）；模块 doc「九枚举」→「十枚举」（`FileTreeMark` 5→4 **不在本段**：`tree.rs` 的 `:145` / `:150` 仍持有该变体，删变体即编译红 ⇒ 随 §4 的 `tree.rs` 同批，见 §4）
- [x] **同一任务阶段（整图停摆防线，C10 + C12 第 1 行）**：`ElementKind` 删 `Domain`（`ALL` 3）与 `.dev-team/architecture/graph/model/06-frontend.toml` 的 `Desktop.Components.Standard` `kind = "domain"` 手改 `"composite"` 落在同一阶段 / 同一提交——中间态里模型含 `domain` 会被解析期判 `invalidValue`（`archi_drift` / `archi_module` / `archi_generate` 全停）；`archi_element` 对在案元素的 `kind` 显式 `Err`，工具表达不了才手改；改完 `archi_module` 自查该元素（模型写权前置见 design Q-6）
- [x] §1–§3 是同一个编译单元：`entry_state` / `generation_entry` 去参与 `EntryState` 载荷变化会让 `api/mod.rs` / `api/check.rs` 的调用点同时红；`generated_kind` 收窄为 `Option` 的消费点、`EntryProblem` 两值的匹配臂、`EntryVia` 离场同样在 §2 / §3 收口——`cargo check -p archi` 的锚**只放在 §3 末**（§2 不设独立闸，中间态不单独求绿）

## 2 · 定义面 II：值面、两诊断与投影（C1 / C2 / C3）

- [x] `.../core/archi/src/parse/toml.rs`：新增私有 `validate_entry(fqn, entry)`（原文 `"none"` 合法；否则 `normalize_root` 后须 `is_repo_relative` ∧ `is_source_file`，违反即 `invalidValue`，message 并列三态与五扩展名）；位置取元素表头键 span；`RawElement.entry` / `ELEMENT_FIELD_NAMES` 不动；模块 doc 三值化
- [x] `.../core/archi/src/model.rs`：`Element.entry` / `.path` 的 doc 改为三态 / 覆盖范围语义（零类型变化）
- [x] `.../core/archi/src/graph.rs`：新增私有 `entry_outside_path()`（跳过未声明 / `"none"` / 非法形态；`!paths::within_path` ⇒ `EntryOutsidePath`，message 点名入口与 path 集合）与 `duplicate_path()`（`duplicate_root` → 「重复的根」；`duplicate_entry` → 「重复的入口」；双方 FQN 点名、`file` / `line` 取组内字典序首元素）
- [x] 同文件：`diagnostics()` 顺序改为孤儿层级 → 成环 → 依赖祖先 → 未定义引用 → `entryOutsidePath` → `duplicatePath`；doc 四类→六类
- [x] `.../core/archi/src/api/mod.rs`：`def_shape` 改 `pub(crate)`（消费者在 §6 落）；`entry_problem_reason` 删 `OutsidePath` / `Duplicated` 两臂；`module_refs` / `element_symbols` 取根改 `paths::main_root`；**本文件的入口链调用点整段收口**——`entry_state` / `generation_entry` 去 `elements` 实参（`element_symbols` / `render_all` / `api_ref_of` / `generated_path_of` 四处）、`generated_kind` 收窄为 `Option` 后的解包（`render_all` 取不到即跳过该元素，`api_ref_of` / `generated_path_of` 回落 `None`）；`bootstrap` 的调用点归 §3

## 3 · 检查期并列段（C4 / D-7）

- [x] `.../core/archi/src/api/check.rs`：重构元素循环为「并列段三步（ⓐ `schemaMissing` / `apiUnexpected` → ⓑ `docMissing` → ⓒ `apiEntryMissing`）+ 实现段（前置 = declared ∧ schema 在盘，不读 `entry_state`）单支首错」；删 `match element.api { ApiStatus::None => continue }` 对入口判据的豁免；`api = none` + schema 在盘时 `apiUnexpected` 后不再跳过 `docMissing`
- [x] 同文件：`entry_missing_message` 按 `Absent(Undeclared)` / `Invalid(Malformed)` / `Invalid(NotOnDisk)` 重写（删「约定候选 / 补约定入口」措辞；`Absent(Disabled)` / `Resolved` 零条）；函数体内的 `paths::entry_candidates(element)` 取候选段同批删除（该函数已在 §1 移除）
- [x] 同文件：顶部求值序图改为三步并列 + 实现段；`crate_root` 改 `paths::main_root`
- [x] `.../core/archi/src/api/mod.rs::bootstrap`：`entry_state(root, found)` 去 `elements` 实参；失败文案去候选（`Undeclared` / `Disabled` / `Invalid` 三分支）
- [x] `cargo check -p archi` 通过（**§1–§3 同一编译单元的唯一编译闸**：`EntryState` / `EntryProblem` 载荷、`entry_state` / `generation_entry` 去参、`generated_kind` 收窄为 `Option`、`entry_candidates` / `EntryVia` / `ElementKind::Domain` 离场、两新诊断的全部消费点在此一并收绿；测试面调用点留待测试相位机械去参）；抽查本仓读数口径：41 条 `apiEntryMissing` = 48 个 `path` 非空元素 − 6 显式 − 1 `"none"`（留给收口验证）

## 4 · 归属面（C5 / D-8）

- [x] `.../core/archi/src/scan/owner.rs`：删 `strip_candidates` / `StrippedCandidate` / `GENERATED_MARKER` / `GENERATED_EXTENSIONS` / `OwnerEntry.stem` / `Owner::Ambiguous`；`Owner` 两值；新增 `generated: BTreeMap<String, String>`（`paths::generated_rel(entry, generated_kind(language_of(entry))?)`）；`owner_of` 先 `.i` 恒等命中再最长前缀；`normalize` / `prefix_matches` / `module_roots` / `contains_count` 语义逐字保留
- [x] `.../core/archi/src/scan/mod.rs`：删 `ambiguous` 聚组、`ArchiDriftKind::AmbiguousOwner` 产出与 `ScanOutcome.findings` 字段；`unmatchedFiles[]` 逐文件留痕不动；匹配臂收敛为 `Element` / `None`
- [x] `.../core/archi/src/drift/mod.rs`：删 ⑥ 之前的 `for entry in outcome.findings` 逐条分桶循环与上方注释（`ScanOutcome.findings` 的**唯一**消费者，与上一行的字段删除**同批**——否则 §4 的编译闸必红；`push_by_tier` 仍被 P3 家族使用，保留）
- [x] `.../core/archi/src/api/extract/mod.rs`：`reexport_ok` 只余 `Owner::None => false`；`extract` 取根改 `paths::main_root`；取数规则零改动
- [x] `.../core/archi/src/dto.rs`：`FileTreeMark` 删 `Ambiguous`（`ALL` 4、`as_str` 对拍）；与下一行的 `tree.rs` 两条分支同批（删变体即编译红，故不在 §1）
- [x] `.../core/archi/src/tree.rs`：`mark_of` 删两条 `Ambiguous` 分支；模块根表 ≥2 FQN 改不可达守卫（`debug_assert_eq!` + 退化 `None`，MUST NOT 任选）；`.i` 归属随入口索引
- [x] `cargo check -p archi` 通过

## 5 · 生成物面与索引删除（C6 / D-16 / R16）

- [x] `.../core/archi/src/api/render.rs`：删 `duplicate_root` 闸、`root_conflict_message` 与 `RootConflict` 导入；`workspace_render` 装配序回到 `elements_of → load_contracts → render_all`；模块 doc 删闸段
- [x] `.../core/archi/src/api/schema.rs`：删 `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` / `degraded_marks` / `collect_degraded` 与 `toml_edit` 导入，模块 doc 去「索引装配 / 索引零语言词」两段；新增单趟 `verify_degraded_marks(pointer: &str, value: &Value) -> Result<(), ApiError>`（pointer 文案与 `DEGRADED_KINDS` 四值逐字保留）并在 `verify_defs` 原位置调用；保留 `DEGRADED_KINDS`（`is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()` 在 `api/mod.rs`，不动）
- [x] `.../core/archi/src/api/mod.rs`：删 `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` / `render_all` 末尾 INDEX 分支与顶部 `use schema::{build_index, ApiFormStatus, IndexEntry};`（`generated_kind` 的 `Option` 解包已在 §2 落，本段零重复）；`ApiError::Element` 的 doc 删「∨ 元素根重复，见 `workspace_render`」；模块 doc 两类生成物
- [x] `.../core/archi/src/api/diff.rs`：删 `api_dir_artifacts` / `collect_artifacts`；`generated_files_on_disk` = `walk_source_files` × `paths::is_generated_file_name`；`ArtifactDiff` 三列语义不变
- [x] `.../core/archi/src/drift/mod.rs::collect_assets`：删索引拼路径段（覆盖面三类）
- [x] `.../core/foundation/src/layout/mod.rs`（foundation 的路径派生面，与 `archi/src/edit/layout.rs` 无关）：零函数改动；`GRAPH_DIR_NAME` / `archi_graph_dir` / `archi_graph_rel_dir` 的 doc 去「契约索引落点」措辞（`graph/` 一级只住 `model/`；返回值与派生逐字不变）
- [x] `.../core/archi/src/api/paths.rs`：删 `INDEX_FILE_NAME` / `index_path`（消费面已在上一批消失；与 `git rm` 同一提交）
- [x] **同批** `git rm .dev-team/architecture/graph/INDEX.toml`（与上面三处代码删除同一提交；删后 `graph/` 一级只剩 `model/`）
- [x] `cargo check -p archi` 通过；`grep` 自查 `INDEX_FILE_NAME` / `build_index` / `index_entries` / `IndexEntry` / `categories_of` 在 `archi` crate 产品源码零命中（`orchestration::port::IndexEntry` / `checks::PlanIndexEntry` / `vcs` 的同名符号不属索引面，MUST NOT 判残迹），`foundation/src/layout` 零「契约索引」措辞

## 6 · `categories` 搬位（C7）

- [x] `.../core/archi/src/api/mod.rs::def_shape` 的 doc 删「`INDEX.toml` 的 categories」措辞（可见性已在 §2 改）
- [x] `.../core/archi/src/dto.rs::interface_asset`：`categories` 与 `ops` / `types` / `reexports` 同一次 `$defs` 遍历产出；`present = false` / 读失败 / JSON 坏 / 无 `$defs` ⇒ 空表；`abstract` 六形态不变
- [x] `cargo check -p archi` 通过

## 7 · 漂移面（C8 / D-11）

- [x] `.../core/archi/src/drift/report.rs`：`ArchiDriftKind` 删 `AmbiguousOwner`、末位追加 `SiblingOverlap` / `AncestorContainment`（`ALL` 8、`as_str` 对拍）；`drift_severity` 两新值落 P2、删旧臂；`drift_fix_scope` 8 行（两新值 → `Path`）；模块 doc 七值→八值
- [x] `.../core/archi/src/drift/config.rs`：`CheckConfig` 增 `path_rules: PathRules`；新增 `PathRules { disabled }` / `PathRule { rule: ArchiDriftKind, reason }`；`RawConfig` 增 `pathRules`（`deny_unknown_fields` 保留）；非法 rule / 缺或空白 reason / 未知键 → `Err` 并列合法值；缺省 `disabled = []`
- [x] `.../core/archi/src/drift/mod.rs`：新增私有 `path_range_entries(elements, rules)`（I5 同父两两 `ranges_overlap`；I6 最近持 `path` 祖先 + `!ranges_strictly_held`；`occurrences` 两条范围串、`line = 0`）；按 `pathRules.disabled` 过滤；并入 `warnings`，归属与 `matched[]` 零变化；`noPath` 注释措辞；模块 doc P1 / P4 换面（`outcome.findings` 循环已在 §4 删除，本段零残留引用）
- [x] `.../core/archi/src/lib.rs`：再导出补 `PathRule` / `PathRules` —— **后被 §13 判为表外扩面并回退**（`pub mod drift::config` 已可命名，delta 未要求根面变化）

> **本段不设独立闸**：`ArchiDriftKind::AmbiguousOwner` 的删除会让 `edit/warnings.rs:150`（写面第 6 条的 `kind`）立刻编译红 ⇒ §7–§8 是同一个编译单元，`cargo check -p archi` 的锚放在 §8 末，「`AmbiguousOwner` 零命中」自查同批前移。

## 8 · 写面第 6 条（C9）

- [x] `.../core/archi/src/edit/warnings.rs`：第 6 条 `kind` 改 `DiagnosticKind::DuplicatePath.as_str()`；条件扩为「同根 ∨ 同入口」；投影复用「`model` 除本元素 ∪ 写后 `element`」；`duplicate_entry` 产「重复的入口」一条；`path_induced` 纳 `entry`；模块 doc「六条」与降噪句随动
- [x] 同文件：`delete_warnings` / 前五条判据 / `EditWarning` 三字段零改动
- [x] `.../core/archi/src/edit/mod.rs`：复核零 `ambiguousOwner` 残留（预期零 diff，收口说明）
- [x] `cargo check -p archi` 通过（**§7–§8 同一编译单元的唯一编译闸**：`ArchiDriftKind` 八值、`pathRules` 三键、两新判据与第 6 条在此一并收绿）；自查 `ambiguousOwner` / `AmbiguousOwner` 在产品源码零命中；`grep` 确认 `edit/` 零 `drift::check` 引用

## 9 · 工具面与知识（C11 / D-12）

- [x] `.../infra/agent/src/sdk/archi_tool.rs`：`scaffold_payload` 缺省 `ElementKind::Composite`；`SCAFFOLD_TEMPLATE` 的 `kind` 三值、`entry` 三态 + 「MUST 在 `path` 范围内」、`path` 覆盖范围（`domain` 零命中）；`remedy` 「只写三类生成物」→「只写两类生成物」；文档注释随动
- [x] `.../infra/agent/src/sdk/mount.rs`：`archi_module` 描述改 `resolvedEntry` 三态 / `categories` / `generatedPath` 三态（删 `via` / 「约定默认」）；`archi_api` 只把「应生成集三类」「生成物三类」改两类（「三类差异」三列保留），补「应生成集为空 ⇒ 三列全空是正确读数」；`archi_scaffold` 「省略取 composite / 三值」；`archi_generate` 「两类」；`archi_element` 参数 `kind` 三值 / `entry` 三态 / `path` 覆盖范围
- [x] `.../infra/agent/src/archi-knowledge.md`：「拓扑与登记两层」补 `path` 覆盖范围与 `entry` 三态两句；「留给判断」补 `package` / `module` / `composite` 三条语义 bullet；工具面 `config.json` 句补 `pathRules`；`domain` / `INDEX.toml` / 「入口三态解析链」零命中
- [x] `.../infra/agent/src/archi_knowledge.rs`：复核零代码变化（词表取 `ALL`）⇒ 零 diff 说明
- [x] `cargo check --workspace` 通过（`archi` + `archi-runtime` + `agent` 三 crate 收口）

## 10 · 数据适配（`entry` 五行）与裁定记录（C12 / D-16 / Q-6）

> **`kind` 行已在 §1**：`Desktop.Components.Standard` 的 `kind = "domain"` → `"composite"` 与 `ElementKind` 4→3 同批落地（§1「同一任务阶段」），本节只余 `entry` 五行（§九 第 2–6 行），中间态不含 `domain`。
> **前置**：确认本会话 / 执行会话有模型写权（`dev-design` / `code-analyze` 的 executor 或 `archi` 会话）；无写权则先交回有写权会话，否则 4 份 `.i.rs` 会在 §5 之后立刻 `orphaned`。

- [x] `.dev-team/architecture/graph/model/06-frontend.toml`：`Desktop.GeneratedBindings` 用 `archi_element { action: "upsert", element: "Desktop.GeneratedBindings", entry: "none" }` 补 `entry = "none"`（`kind` / `gate` / `api` 省略 = 不动；`expect` 取 `archi_module` 的 `fileHash`）
- [x] `.dev-team/architecture/graph/model/02-backend-core.toml`：`Backend.Core.Archi` / `Backend.Core.Foundation` / `Backend.Core.Notification` 各 `archi_element { action: "upsert", element, entry: "./packages/desktop/src-tauri/crates/core/<dir>/src/lib.rs" }`
- [x] `.dev-team/architecture/graph/model/03-backend-infra.toml`：`Backend.Infra.ArchiRuntime` 同款补 `entry = "./packages/desktop/src-tauri/crates/infra/archi/src/lib.rs"`
- [x] 核对 `01-app.toml` / `04-backend-shell.toml` / `05-backend-tools.toml` 零 diff（01 无候选；04 `Desktop.Shell` / 05 `ExportBindings` 已有显式 `entry` 本轮不动）
- [x] 逐元素 `archi_module` 复核：`entry ∈ path`、`diagnostics = []`、元素 54 / 关系 127 不变
- [x] `.dev-team/architecture/decisions/0001-model-granularity.md`：§2 / §3 的「六个容器分两组 / `domain` 业务聚合组」改「六个容器全 `composite`」；§3 删「入口由入口解析链的 ③ 命中目录内 `index.tsx`」候选句（`Desktop.Components.Agent` 本批未声明 `entry`，计入 41 条账）；§7 的 `Desktop.GeneratedBindings`「零 `entry`」改 `entry = "none"`；§1 / §9 计数复述保持 54 / 127 并补入口面账本 `41 = 48 − 6 − 1`；§4–§6 / §8 / §9「留痕」段 MUST NOT 改

## 11 · 前端绑定与三组件（C10）

- [x] `packages/desktop`：跑 `pnpm run bindings:export`，核对 `git diff` 只含 `ElementKind` 4→3、`EntryVia` 离场、`EntryAbsence` 进场、`ArchiResolvedEntry.absence`、`ArchiInterfaceAsset.categories`、`FileTreeMark` 4、诊断 11；`EntryVia` 在两份产物零命中
- [x] `.../dashboard/element-tree.tsx`：删 `kind === 'domain'` 分支与 `NetworkIcon` 导入
- [x] `.../dashboard/file-tree.tsx`：删徽章与行名的 `ambiguous` 两分支、注释「五值」→「四值」
- [x] `.../dashboard/contract-panel.tsx`：只改 `:268` 冷启动注释（`INDEX.toml` → 应生成集为空 ⇒ 三列全空）；确认 `enabled` 分支不存在（零代码 diff 说明）
- [x] `.../lib/marks.ts`：核实零 `FileTreeMark` 分支（零 diff 说明）
- [x] `pnpm run bindings:zod-check` 通过；`grep` 确认前端产品源码零 `'domain'` / `'ambiguous'` / `via`

## 12 · 文档与版本（C12 / D-14）

- [x] `.dev-team/architecture/models/Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md` / `Desktop/Views/Architecture.md`：复核已在工作树的换面与 `design.md` C11 / C12 一致（kind 三值、entry 三态、归属两值、`pathRules` 三键）；MUST NOT 列导出名
- [x] `AGENT.md` / `CLAUDE.md`：各删 1 行 `INDEX.toml` 提及（`openspec/specs/**` zero-touch，design Q-5）
- [x] `packages/desktop/package.json`：`version` `0.7.39` → `0.7.40`；确认 `tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 版本行逐字不变
- [x] 复核零 diff 面（逐项 `git diff --stat` / 字节比对）：两份 `.schema.json`、`Foundation.schema.json` op 面、`.dev-team/architecture/config.json`、`infra/archi/src/runner.rs`、`edit/mod.rs`、`archi_knowledge.rs`、`api/{contract,emit/**}`、`scan/exclude.rs`、`edit/{apply,layout,messages}.rs`、`crates/core/orchestration/**`、`openspec/specs/**`、`src-tauri/Cargo.toml` / `tauri.conf.json`（`lib.rs` 的根面回退与零 diff 判据见 §13）

## 13 · 三处陈述随动与 `lib.rs` 根面回退（C13 / D-18 / AC-7 / AC-14）

> **登记来源**：proposal §十一 三 把三处注释登记进「变更范围 - 实现文件」，AC-7 增「陈述零命中」锚；三处只改措辞，锁面 / 写闸射程 / 命令行为逐字不变。前序实现已删索引文件与符号，但三处注释仍为改动前原文（本轮复核实测：`compose.rs:314` / `sdk/tools.rs:448` / `commands/archi/mod.rs:257` 是全仓仅存的三处 `INDEX` 字面量），故本组任务在实现相位补做。同组承接一处**表外回退**：`archi/src/lib.rs` 的根面再导出非 delta 要求（`pub mod drift::config` / `pub mod dto` 已可命名 `PathRules` / `EntryAbsence`），AC-14 要求表外零 diff。

- [x] `.../crates/infra/agent/src/compose.rs`：`model_write_lock` 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）」改「两类生成物（`.i.rs` / `.i.ts`）」；锁面两条 glob、规则序与 fail-closed 判定逐字不变
- [x] `.../crates/infra/agent/src/sdk/tools.rs`：`validate_interface` 射程说明的路径清单删 `INDEX.toml` 一词；射程封闭、`INTERFACE_VERIFIED_NOTE` 回执与「校验单点 = `archi::validate_schema`」逐字不变
- [x] `packages/desktop/src-tauri/src/commands/archi/mod.rs`：`archi_api_check_inner` 的「冷启动态（应生成集只含 `INDEX.toml`）仍 `Ok` 且 `missing` 照实报」改「冷启动态应生成集为空 ⇒ 三列全空是正确读数」；「三类差异」一词保留（指三列）；命令行为、出参四键与 `Err` 面零改动
- [x] `.../core/archi/src/lib.rs`：撤回 `EntryAbsence` / `PathRule` / `PathRules` 三个根面再导出（调用方改经 `archi::dto::EntryAbsence` / `archi::drift::config::{PathRule, PathRules}`；本仓无跨 crate 消费者），恢复为逐字零 diff
- [x] `cargo check -p agent-runtime -p dev-team -p archi` 通过；`grep "INDEX"` 在产品源码（`crates/**` / `src/**`，排除测试与 `tests/`）零命中，与 AC-7 的「陈述零命中」锚逐字符对齐；`git diff --stat packages/desktop/src-tauri/crates/core/archi/src/lib.rs` 为空 —— **两处机械锚实测**：产品源码（含 `archi-knowledge.md`）`INDEX` 零命中；`lib.rs` 的 `git diff` 与 `--stat` 双空（根面逐字回到基线）。编译门禁由桌面端静态步骤执行

## 14 · 收口自查（AC-7 / AC-11 / AC-14 / AC-15 / AC-16）

- [x] 跑 `archi_drift` 全量：`diagnostics = []`、元素 54 / 关系 127、`apiEntryMissing` = **41**、`docMissing` = **35**、`schemaMissing` = 33、`apiUndeclared` = **4**（12 − 8：Agent 族 `Absent(Undeclared)` ⇒ 导出集为空 + schema 留白 ⇒ 该判据归零，design Q-9）、`siblingOverlap` / `ancestorContainment` / `pathNotFound` / `noPath` / `ambiguousOwner` = 0、`orphaned` / `mismatched` / `missing` = 0、`status = warnings` / `passed = true`、`modelHash` 与基线不同 —— **实测逐项对齐**（见下方收口读数）
- [x] 跑 `archi_api(check)`：应生成集两类、三类差异全空；`archi_module` 抽查 `resolvedEntry` 三态与 `assets.interface.categories` 六键分布 —— **实测**：应生成集 = 4 份 `.i.rs` + 0 份 `.i.ts`，三列全空；三态与 `categories` 分布见下方收口读数
- [x] 核对 4 份 `.i.rs`（`crates/{core/archi,core/foundation,core/notification,infra/archi}/src/lib.i.rs`）逐字节不变；`INDEX.toml` 不在盘且 `git status` 记录删除
- [x] 三处陈述零命中（C13 / AC-7）：`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs` 零「`INDEX.toml` 是生成物」措辞、`grep "INDEX"` 在产品源码零命中，`git diff` 只含注释行 —— **实测**：三处各恰一行注释 diff（`git diff` 逐行核对，`三类差异` 一词在 `commands/archi/mod.rs` 保留）；产品源码 `INDEX` 零命中；盘上误留的 `graph/INDEX.toml`（生成工具回写）已删，`graph/` 一级只剩 `model/`
- [x] 词汇零命中口径：**kind 值** `"domain"` / `ElementKind::Domain` 在产品源码与知识文本零命中（无关同名词 `foundation::layout::domain_dir_name` / `workflow::model::domain` / `archi_tool::{domain_value, optional_domain}` 不属判据面）；**标记值** `FileTreeMark::Ambiguous` / `'ambiguous'` 零命中（`vcs::git` 的 `"ambiguous argument"` 是 git 报错文本，不属判据面）；`EntryVia` 符号零命中
- [x] 改动集核对（**§13 落地后重跑**）：`git status --porcelain` ⊆ `proposal.md` 五张表 + 按 delta 补登的设计清单项 + 本 change 目录；表内零 diff 行逐条给出依据（`runner.rs` / `edit/mod.rs` / `archi_knowledge.rs` / `lib/marks.ts` / `contract-panel.tsx` 的 `enabled` 半句 / `.schema.json` / `config.json` / `Cargo.toml` / `lib.rs` 根面回退）；表外文件按 delta 逐条对照——delta 要求改的补登清单（`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs` 已补登，见 §13），delta 未要求的判误改 —— **实测**：产品 `.rs` / `.md` 改动集 = 设计清单的产品行逐条命中（25 个文件，含 `compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs` 三处补登），零表外；三行零 diff 依据 —— `lib.rs`（§13 撤回后空 diff）、`runner.rs` / `archi_knowledge.rs` / `edit/mod.rs` / `lib/marks.ts` 均不在 `git status` 内。**本相位新增的一行测试面机械随动**：`crates/core/archi/tests/vocabulary_test.rs` 的「根面再导出可命名」用例改 `drift::config` 模块路径（`lib.rs` 撤回后编译必需，`PathRule` / `PathRules` 的公开路径断言仍在）
- [x] 跑 `cargo clippy -p archi -p archi-runtime -p agent --all-targets` 与 `cargo fmt --all --check`（测试面若因删除符号未随动而红，按测试相位移交说明记录，不在此改判据迁就）——**测试面已随动到编译绿**：`cargo clippy --workspace --all-targets` 通过（`pnpm run server:check` 退出 0），`cargo fmt --all --check` 绿
- [x] 把「变更清单 · 测试面」表移交测试相位（用例改写与词汇长度 / 知识体量重冻不在本清单）；确认测试相位需要知道的四处读数口径：`status = warnings`（design D-15 / proposal §十一 一 的定稿口径，非 `clean`）、`apiUndeclared` 12 → 4（design Q-9）、`DTO_TYPES` 112 → 113 / `ARCHI_DTO_TYPES` 26 → 27（design Q-2，spec 侧「成员数不变」措辞待 propose 复核）、知识体量重测（design Q-3）

> **测试面编译随动（静态门禁强制，已落盘）**：`cargo clippy --all-targets` 会编译测试，故本相位已把测试文件改到**编译绿**：① 机械去参（`entry_state` / `generation_entry` / `api_ref_of` 去 `elements` 实参）；② `EntryState::Absent` 补载荷、`generated_kind` 断言包 `Some(..)`；③ `kind = "domain"` → `"composite"`（测试夹具与 `tests/corpus/**/*.toml` 同批）；④ 退役符号的行为用例整条删除（`entry_candidates*` / `index_path` / `build_index` / `degraded_marks` / `IndexEntry` / `ApiFormStatus` / `MAX_API_WALK_DEPTH` / `Owner::Ambiguous` / `ambiguousOwner` / `FileTreeMark::Ambiguous` / `EntryVia` / `ScanOutcome.findings` / `EntryProblem::{OutsidePath,Duplicated}`）；⑤ 仍活着的用例就地换面（`via` → `absence`、`ambiguousOwner` → `duplicatePath` / `siblingOverlap`、索引断言 → 两类生成物断言、四类 `EntryProblem` → 检查期两值 + 装载期停摆）。**用例设计与词汇长度断言仍归测试相位**（`dto_test` 的词表长度、`check_test` 的并列段读数、`paths_test` / `drift` 的新判据正反例等运行期红项刻意未改）

> **收口读数（§14 两条实测，2026-12-03 本 worktree）**：`archi_drift` / `archi_api` / `archi_module` 三个进程内工具当前由**改动前的应用二进制**承载，故读数不以工具面为据，改由**当前源码直算** `drift::check` 与 `api::compare`（一次性探针置于 `crates/core/archi/tests/`——`**/tests/**` 被扫描面排除，`scannedFiles` 保持 432；读数落盘后探针即删，工作树零残留）。两组读数并列留痕：
> - **工具面（旧二进制，仅供对照，不可作复核依据）**：`archi_module` 仍返回 `resolvedEntry.via`（无 `absence`、`assets.interface` 无 `categories`）；`archi_api(check)` 报 `missing = [".dev-team/architecture/graph/INDEX.toml"]`、`findings.total = 80`；`archi_drift` 报 `apiFindings.byKind = {apiUndeclared: 12, docMissing: 35, schemaMissing: 33}`（`apiEntryMissing = 0`）。
> - **源码直算（本相位生效读数）**——**全量判定**：`errors = 0` / `structuralErrors = []`（合起来即 `diagnostics = []`）、元素 **54** / 关系 **127**、`warnings = 92`（`undeclaredDependency` 42 + `unfulfilledDeclaration` 50）、`suppressed = 1`、`scan = {scannedFiles: 432, matched: 48, unmatched: 2}`。
> - **`apiFindings` 113 条**：`apiEntryMissing` **41** + `apiUndeclared` **4** + `docMissing` **35** + `schemaMissing` **33**（基线 80 条 → 113 条，增量恰是 41 条入口债；`apiUndeclared` 12 → 4 与 design Q-9 逐位吻合）。`siblingOverlap` / `ancestorContainment` / `pathNotFound` / `noPath` / `ambiguousOwner` **零条**（`warnings[]` 的 kind 全集只有上列两值）。
> - **`status = warnings` / `passed = true`**（`passed` = `errors` 空 ∧ `structuralErrors` 空 ∧ 无 `error` 档判据，三合取全真；`status` 不因新增 41 条 warn 抬档，design D-15 口径成立）。
> - **`modelHash` 已变**：基线 `sha256:16b697f6…` → 现 `sha256:b3bab544…`（六行登记适配的字节后果）。
> - **生成物面（= 两类）**：应生成集 = 4 份 `.i.rs` + 0 份 `.i.ts`；`mismatched = 0` / `orphaned = 0` / `missing = 0`（三列全空），4 份 `.i.rs` 逐字节不变。
> - **`resolvedEntry` 三态**：`Backend.Core.Archi` / `Backend.Core.Notification` / `Backend.Infra.ArchiRuntime` → `path` 有值、`absence = null`、`problem = null`、`generatedPath` = 对应 `src/lib.i.rs`；`Desktop.Components.Agent` → `path = null` / `absence = "undeclared"` / `problem` 为「未声明 `entry`（设计阶段）…」、`generatedPath = null`；`Desktop.GeneratedBindings` → `path = null` / `absence = "disabled"` / `problem = null`。
> - **`categories` 六键分布**：`Backend.Core.Notification` → `{enum: 2, object: 3}`；`Backend.Infra.ArchiRuntime` → `{object: 1}`；零 `$defs` 元素 → `{}`（零值键省略，键集合 `reexport` / `class` / `enum` / `variant` / `scalar` / `object` 与 `def_shape` 同源）。
>
> **同批修净的文案滞后**（源码注释，非契约）：`dto.rs` 的 `ArchiFileEntry.mark` doc「五值」→「四值」、`owners` doc 删 `ambiguous ≥ 2` 分支（改「`elementRoot` / `member` 恰 1，其余空数组」）、`ArchiModuleDetail.resolved_entry` doc 去「约定默认命中」（改三态措辞）；随一起跑 `pnpm run bindings:export` 使 `bindings.ts` / `bindings.zod.ts` 同步（本次重导同时落全 `ElementKind` 三值、`EntryAbsence` 进场 / `EntryVia` 离场、`ArchiInterfaceAsset.categories`、`FileTreeMark` 四值、诊断十一值、`ArchiDriftKind` 八值）。
>
> **移交提示**：应用重新构建后三工具面（`archi_drift` / `archi_api` / `archi_module`）的读数会与上表对齐——旧二进制的读数不可用作复核依据。
>
> **本轮回溯补登（声明面）**：proposal §十一 三 把三处注释（`compose.rs:314` / `sdk/tools.rs:448` / `commands/archi/mod.rs:257`）登记进变更范围、AC-7 增「陈述零命中」锚——本清单 §13 承接（实现相位补做）；三处均为注释措辞，不改变上表任何读数。AC-11 的读数口径已按 proposal §十一 一 定稿（`status = warnings` / 顶层 `warnings` 92 / `model.warnings` 0 / `passed = true`），上表与该口径逐位一致；AC-4 的词汇锚只作用于出线 / 报告面枚举，`Owner` 不派生 `ALL` / `as_str`。**另有两处机械锚待 propose 复核**（design Q-8 / Q-10，与已修 `Owner::ALL` 同类）：AC-1 的 `module_name(path.first())` 实际落为 `paths::main_root`（`paths.first()?` 单点），AC-4 的 `scan/owner.rs` 的 `resolve` 实际为 `OwnerIndex::owner_of`——MUST NOT 为凑锚新增符号。
