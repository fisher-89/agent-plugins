# 任务: element-root-uniqueness

> 依据 `design.md`（C1–C8 / D-1–D-11）与 `proposal.md` 的验收标准。**次序即依赖**：判据单点先落（C1），再上三个消费面（C2 / C4 / C5 / C6），处置层派生（C3）必须早于反馈取段（C7）、写面提示（C6）必须晚于档位换面（C3）；承载面与版本收口在最后。
> **测试与语料由测试相位承接，本清单不含测试编写任务**。§7 是签名变更引起的**编译随动**（既有调用点补实参、不改断言），不属测试编写。
> 本变更零模型 delta、零 schema delta、零生成物 delta ⇒ **本相位不调 `archi_generate`**，也不调 `archi_element` / `archi_relation`。
> **本轮回溯（design 裁决 ②）**：撤回上一轮给 `ArchiDriftKind::AmbiguousOwner` 补的变体 doc。该枚举派生 `specta::Type`，变体 doc 就是 `packages/desktop/src/types/generated/bindings.ts` 的 JSDoc 源，补句会让 `bindings:export` 再生该文件（实测 8+/1− 行），与「零绑定 / 零生成物」的验收面冲突。理由改落 `drift_severity` 的**函数 doc**（非导出项）。§0 / §3 / §8 / §9 的相关项因此回到未勾选，待本轮重跑复核。

## 0 · 前置核对（零落笔）

- [x] 确认起手读数（**上一轮记录**，本轮起手状态 = 该记录 + 上一轮改动 + 本节 §3 的撤回项）：`git status --porcelain` 只有本 change 目录与两份契约资产 md（`Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md`）；`archi_drift` 为 `status = clean` / `passed = true` / `errors = 0` / `warnings = 0` / `apiFindings = 35`（全 `docMissing`）；`archi_api check` 三类差异全空
- [x] 复核零存量红的实测数字：`graph/model/*.toml` 为 54 元素 / 52 条 `path` 串 / 52 个唯一归一根 / 重复根 0 处 / `Desktop.Shell` 五条 `path` / 归一前缀嵌套 60 对（`tomllib` 直接读即可；这四组数字是「不误报」与「零迁移」两条验收的前提）
- [x] 确认三处版本行现状：`packages/desktop/package.json` = `0.7.38`、`tauri.conf.json` 为 `"../package.json"`、`src-tauri/Cargo.toml` 有独立 `version` 行（后者本变更 MUST NOT 随动）
- [x] 确认绑定面回到中立：`packages/desktop/src/types/generated/bindings.ts` 与 HEAD 逐字节相同（上一轮补的 `ArchiDriftKind::AmbiguousOwner` 变体 doc 已撤回）；若有 diff，先 `git restore -- packages/desktop/src/types/generated/bindings.ts` 再继续。这是「零绑定 / 零生成物」验收面的起手锚（D-11）—— **已 `git restore`，`git status` 不再列该文件**

## 1 · 判据单点（C1 / AC-1）

- [x] `.../core/archi/src/api/paths.rs`：`checked_root` 之后新增 `pub(crate) struct RootConflict { pub path: String, pub fqns: Vec<String> }` 与 `pub(crate) fn duplicate_root<'a, I>(elements: I) -> Vec<RootConflict> where I: IntoIterator<Item = (&'a str, &'a [String])>`——逐条 `path` 过 `checked_root`（`None` 跳过）→ `BTreeMap<String, BTreeSet<String>>` 归组 → `len ≥ 2` → 按归一根字典序出线，`fqns` 字典序去重
- [x] 同文件：六条口径逐条对齐（非法形态跳过 / 同元素重复靠 `BTreeSet` 去重 / 只判全等零前缀比较 / 不读 `entry` / 只走 `checked_root` 一条归一链 / 不去扩展名），并确认未引入第二份 trim、前缀比较或元素表
- [x] 自查公开度：`RootConflict` / `duplicate_root` 均为 `pub(crate)`、`archi/src/lib.rs` 零改动、`crate` 外零命中（先例 `is_rust_keyword`）
- [x] `cargo check -p archi` 通过（本步只新增、不改既有调用点）

## 2 · 生成前置闸（C2 / AC-2 / AC-9 / AC-10）

- [x] `.../core/archi/src/api/render.rs`：`workspace_render` 装配序改为 `elements_of(root)?` → `paths::duplicate_root(elements.iter().map(|element| (element.fqn.as_str(), element.path.as_slice())))` → 冲突非空即 `Err(ApiError::Element(root_conflict_message(&conflicts)))` → `load_contracts(root, &elements)?` → `render_all(root, &snapshot)`
- [x] 同文件：新增私有 `fn root_conflict_message(conflicts: &[paths::RootConflict]) -> String`——首行「元素根重复（共 N 处）：」、逐处「`<path>` 由 `A` / `B` 同时声明」、末行「两个元素不得声明同一条 `path`——重复的根会让双方都拿不到生成物；改模型，不要改实现」；不截断
- [x] 同文件：模块文档头把「fail-closed 来自 `elements_of`」改为两处（结构诊断 ∨ 元素根重复），并写明三处刻意不进闸（`bootstrap` / `api_ref`·`api_ref_of` / `render_all` 的纯函数位）
- [x] `.../core/archi/src/api/mod.rs`：`ApiError::Element` 的 doc 补「∨ 元素根重复（见 `workspace_render`）」；确认仍是封闭三值、`elements_of` / `bootstrap` / `api_ref` / `api_ref_of` 零改动
- [x] 确认四条消费路径零改动却已生效：`infra/agent/src/sdk/archi_tool.rs` 的 `archi_generate`、`infra/archi/src/runner.rs` 的 `ArtifactGenerateRunner`、`api/mod.rs::artifact_check`（经 `api/diff.rs::compare`）、`src/commands/archi/mod.rs` 的生成命令——四处都只调 `workspace_render`，MUST NOT 新增第二份判据
- [x] `cargo check -p archi -p archi-runtime` 通过

## 3 · 处置层派生与档位（C3 / AC-4 / AC-5）

- [x] `.../core/archi/src/drift/report.rs`：`drift_severity` 的 `ArchiDriftKind::AmbiguousOwner` 从 `ImplementationUndeclared` 改 `Contradiction`（其余六条映射与 `tier` / `Principle` 逐字不动）
- [x] 同文件：新增 `pub enum FixScope`（九值）+ `ALL: [Self; 9]` + `as_str()` + `layer()`；`pub enum FixTarget`（二值：`Topology` / `Registry`）+ `ALL: [Self; 2]` + `as_str()`；两者派生只取 `Debug, Clone, Copy, PartialEq, Eq`——**MUST NOT 加 `Serialize` / `Deserialize` / `specta::Type`**
- [x] 同文件：新增 `pub fn drift_fix_scope(ArchiDriftKind) -> FixScope`（七行）与 `pub fn api_fix_scope(ArchiApiFindingKind) -> FixScope`（十一行），逐行照 design 的 18 行表；`match` 穷尽、不写 `_ =>` 兜底臂
- [x] 同文件：`drift_severity` 的**函数 doc**（非导出项）补一句「两条成因同档、判据不识别成因」；`ArchiDriftKind::AmbiguousOwner` 的变体 doc **撤掉上一轮的补句、恢复为既有单行**（该枚举派生 `specta::Type`，变体 doc 是 `bindings.ts` 的 JSDoc 源，补句会再生绑定，D-11）；`layer()` 的实现只返两值、零相位名 —— **变体 doc 已回到单行「同一最长前缀命中多个元素（归属不确定）」**，两句理由（P1 成因 + 两条成因同档 / 不识别成因 + 「理由为何落这里」）全部落在 `drift_severity` 的函数 doc
- [x] 绑定面撤回：`packages/desktop/src/types/generated/bindings.ts` 用 `git restore` 回到 HEAD（上一轮的 doc 再生作废）；确认 `bindings.zod.ts` 零 diff；确认 `bindings:export` 若被运行必须幂等（零类型形状变化）—— **`git status --porcelain -- packages/desktop/src/types/generated` 为空**
- [x] `cargo check -p archi` 通过（此时 `edit/warnings.rs` 的旧注释已成假话，§5 同批改写）

## 4 · 归属聚合与分桶（C4 / C5 / AC-4）

- [x] `.../core/archi/src/scan/mod.rs`：归属循环的 `Owner::Ambiguous(candidates)` 分支改为 `ambiguous: BTreeMap<Vec<String>, Vec<String>>` 聚组（键直接用 `candidates`——`owner_of` 已由 `BTreeMap` 产出字典序去重集，MUST NOT 重排或再归一）；`unmatched_files` 仍逐文件 push
- [x] 同文件：循环结束逐组 push 一条 `ArchiDriftEntry`——`kind = AmbiguousOwner`、`from` / `to` / `gate` 恒 `None`、`occurrences` 承载该组全部文件（`line = 0`、`specifier = None`、`type_only = false`，不截断）、`message` 点名候选集与文件计数；`scan/owner.rs`、`scan/exclude.rs` 零改动
- [x] `.../core/archi/src/drift/mod.rs`：≈L177 `let mut warnings = outcome.findings.clone();` 改为「`errors` / `warnings` 两空 vec + 逐条 `push_by_tier(&mut errors, &mut warnings, report::drift_severity(entry.kind, false), entry)`」；MUST NOT 出现 `match entry.kind` 分支
- [x] 同文件：模块头的 P1 / P2 清单换面（`ambiguousOwner` 从 P2 行移入 P1 行）；`push_by_tier` / `derive_status` / `passed` 三合取 / 词汇长度逐字不动
- [x] `cargo check -p archi` 通过

## 5 · 写面提示（C6 / AC-3）

- [x] `.../core/archi/src/edit/warnings.rs`：`upsert_warnings` 签名改为 `(root: &Path, model: &Model, element: &Element, changed: &[String], created: bool) -> Vec<EditWarning>`；模块文档头「五条 upsert 判据」→「六条」
- [x] 同文件：新增第 6 条判据体（私有）——投影 = 「`model` 里除本元素外的全部元素」∪「`element`（写后重解析的本元素）」→ `duplicate_root(投影)`（借用视图 `Vec<(&str, &[String])>`，**不复制元素表**）→ `fqns` 含本元素即产一条 `EditWarning { kind: ArchiDriftKind::AmbiguousOwner.as_str(), severity: "warn", message: 两侧 FQN + 归一 path + 处置出口 }`（**每个冲突根一条，不按对端 FQN 展开**）
- [x] 同文件：归入既有 `path_induced`（`created` ∨ `changed` 含 `path` / `kind`）；`delete` 路径不加判据；既有五条判据的条件 / `kind` / `severity` 逐字不动
- [x] 同文件：本地 `drift_severity()` 的注释由「drift 侧两值恒落报告的 `warnings` 桶 ⇒ 写面恒 `warn`」改写为「写面只提示不阻断是设计选择（同一个 `kind` 在报告面是 `error`）」
- [x] `.../core/archi/src/edit/mod.rs`：≈L466 的调用改为 `upsert_warnings(root, model, element, &changed, creating)`（`plan_element_upsert` 开头的 `let model = graph.model();` 即入参来源，零新读盘）；`WriteOutcome` 字段面零改动
- [x] 自查：`edit/` 目录仍零 `drift::check` 引用（零额外读盘的来源锚）

## 6 · 反馈取段（C7 / AC-6）

> **硬约束**：本节晚于 §3（`fix_hint` 消费 `FixScope`）。

- [x] `.../crates/infra/archi/src/runner.rs`：新增引用 `use archi::drift::report::{api_fix_scope, drift_fix_scope, FixTarget};`（**按模块路径取，不改 `archi/src/lib.rs`**，先例 `infra/agent/src/sdk/archi_drift_view.rs`）
- [x] 同文件：`fix_hint` 换成「`FIX_HINT` 按行切段 → 按 `FixTarget::ALL` 的顺序逐段判命中 → `join("\n")`」；新增私有 `fn layer_hit(target: FixTarget, report: &ArchiDriftReport) -> bool`（`errors` 与 `warnings` 走 `drift_fix_scope`、`api_findings` 走 `api_fix_scope`，任一 `layer() == target` 即命中）
- [x] 同文件：`FIX_HINT` 的**两句字面量逐字不动**、仍一个常量两段（MUST NOT 拆成两个常量）；文档注释把段名对齐 `FixScope` 的两层（拓扑层 / 登记层）并保持零相位名；`compose_text` 的装配、`append_fix_hint` 的「取舍后为空即不追加」、`clip` / `TRUNCATED` / `MAX_REPORT_CHARS` 逐字保留
- [x] 自查四态：只含 `pathNotFound` ⇒ 只登记段；只含缺边（`undeclaredDependency` / `unfulfilledDeclaration`）⇒ 只拓扑段；只有 `ambiguousOwner` ⇒ 只登记段；混合 ⇒ 各一次；仅结构错 ⇒ 两句皆无
- [x] `cargo check -p archi-runtime` 通过

## 7 · 签名变更的编译随动（纯机械，不改断言）

- [x] `.../core/archi/src/edit/warnings_test.rs` 与 `.../core/archi/src/edit/mod_test.rs`：既有 `upsert_warnings` 引用补 `model` 实参（预期 36 + 2 处：35 个调用点 + 1 处单一定义断言、1 个调用点 + 1 处 `fn` 类型断言）；**只补实参，不改任何断言文本**——若有断言因新判据变红，属测试相位的用例重算，MUST NOT 在此处改判据迁就
- [x] `cargo check -p archi --all-targets` 通过（错误逐个点名，零判断）

## 8 · 契约资产与零变化面核对（C8 / AC-7 / AC-8）

- [x] `.dev-team/architecture/models/Backend/Core/Archi.md`：「同一条模型错误在三个时刻各自说话」那条不变量追加**写面事实来源**一句（写面读写后视图：重解析的本元素 + 已装载模型的其余元素；用写前快照会漏报刚制造的冲突、留住刚消除的冲突）；「类型」段追加**导出型类型 doc 的线面边界**一句（派生 specta 的类型的变体 doc 即 `bindings.ts` 的 JSDoc 源，判据理由落非导出项，D-11）——**本相位已落两句**，执行相位只复核全文零导出名、零相位名
- [x] 复核 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` 的处置提示段（取段按落点层、不按桶、清单只有两层）与本设计一致，零追加
- [x] 确认零变化面（逐项 `git diff --stat` / 字节比对）：两份 `.schema.json`、六个 `graph/model/*.toml`、全部 `.i.rs` / `.i.ts` / `INDEX.toml`、`packages/desktop/src/types/generated/**`（含 `bindings.ts` / `bindings.zod.ts`——`ArchiDriftKind` 变体 doc 保持单行，理由只落 `drift_severity` 的 doc）、`crates/infra/agent/src/archi-knowledge.md`、`crates/core/workflow/src/prompts/**` 的 14 份角色 md —— **`git status` 对这些路径全空**；`archi_api check` 三类差异（`mismatched` / `orphaned` / `missing`）全空、`artifacts.enabled = true`
- [x] 确认未误改：`scan/owner.rs`、`scan/exclude.rs`、`drift/config.rs`、`api/{contract,schema,emit/**,extract/**}`、`edit/apply*.rs`、`crates/core/orchestration/src/**`、`infra/agent` 的工具描述与注入矩阵、`openspec/specs/**`

## 9 · 版本与收口（AC-12 / AC-13）

- [x] `packages/desktop/package.json` 的 `version` 由 `0.7.38` 改 `0.7.39`；确认 `src-tauri/tauri.conf.json` 未手改（经 `"../package.json"` 跟随）、`src-tauri/Cargo.toml` 的 crate 版本行逐字不变
- [x] 落地后跑一次全量检查与一次 `archi_api check`，把读数写进 `openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md`（重复根数、`ambiguousOwner` 条数与落桶、`errors[]` 组成、`status` / `passed`、三类差异）；MUST NOT 断言为 0 写进 crate 语料 —— **留痕已落**（判据面实测：54 元素 / 127 关系 / 52 条 `path` / 52 个唯一根 / 重复根 0）；「门禁首跑」列待首跑回填，故本项以「留痕 + 待回填」形态收口
- [x] 改动集核对：`git status --porcelain` ⊆ proposal「变更范围」四张表 + 本 change 目录；清单内的每一行都有对应改动，零 diff 行在此处说明原因（`src-tauri/Cargo.toml`、两份 `.schema.json`、模型 TOML、生成物、`packages/desktop/src/types/generated/**`）。**`bindings.ts` 不在改动集内**：上一轮因 `ArchiDriftKind` 变体 doc 产生的再生已撤回；它若仍出现在 `git status` 里即误改（D-11）
- [x] 收口自查：`cargo clippy -p archi -p archi-runtime --all-targets` **零告警**；`archi_drift` 复查 `errors = 0` / `passed = true` / `ambiguousOwner` 0 条（重复根 0 处）；`archi_api check` 三类差异全空；`packages/desktop/src/types/generated/**` 零 diff（`bindings:export` 若运行过必须幂等）——读数记在 `reports/archi-readings-post-landing.md` 的「本相位读数」列（含「工具构建可能落后于 HEAD」的口径注）。本轮复查读数：`status = clean` / `passed = true` / `errors = 0` / `warnings = 0` / `apiFindings = 35`（全 `docMissing`，`error` 档 0）/ `modelHash` 与留痕同值；改动集实测 14 个 M 全在 proposal 清单内 + 本 change 目录未跟踪，`bindings.ts` 零 diff
