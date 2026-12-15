# 任务: archi-config-ignore-check-scope

> 输入：本目录 `design.md`（变更清单是源码文件范围的唯一权威）+ `proposal.md` + `specs/` 下 5 份 delta。
> 任务按依赖排序（前置任务解锁后续任务）。`- [x]` 描述具体可执行；**不写测试编写 / 单元测试 / 集成测试任务**——既有断言的机械随动并入所在源码任务的「同批机械随动」子句（只换形、不改语义）；新用例编写、金样重录与回归执行归测试相位。
> **契约对齐前置（v2 回溯重做）**：`Archi.schema.json`（+op `load_config`、+`$defs` `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 及 `properties` 导出、`ArchiDriftKind` 描述位）、`Archi.md` 与重生成的 `core/archi/src/lib.i.rs` **已在本设计相位落盘**——实现相位按本 tasks 让源码跟上契约（`lib.i.rs` 现在带 `const _: LoadConfig = super::load_config;` 见证行与三 struct，源码不改则编译必红，这正是本批契约先行的意图）。
> **v3 回溯修订（保留项）**：`Backend.Shell` **窄例外**（AC-9，仅 `src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs` 两份测试文件断言随动）——阶段 9.6；原待决问题 Q-1 已关闭。AC-7 点名的测试相位欠账（`resolve_test` 4 条读本仓根用例改读夹具根、`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录）归测试相位执行，design 变更清单已登记文件面。
> **v4 回溯修订（proposal 已修订回灌 · D9 定稿「不迁移」）**：本仓 `.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态）——用户裁决不迁移：变更内门禁旧版桌面端解析器读含 `checks` 新形态会 `unknown field checks` 解析失败、门禁无法通过（**预期环境约束，非代码缺陷**）；迁移延后至桌面端含新解析器后另办（届时补 `checks: ["unfulfilledDeclaration"]`，语义等价）。阶段 9.5 改「零改动确认」（不执行迁移）；既有 4 个读本仓根 `resolve_test` 的处置由 proposal AC-7 明确为**改读夹具根**（临时根承载本仓模型语料副本 `.dev-team/architecture/graph/model` + `models` 并写新形态 `config.json` 两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`，四条断言面逐条保留、不删用例、MUST NOT 改本仓配置绕过；夹具形态见 design C13 / DD19），归测试相位执行——本 tasks 不登记为测试任务。新严格解析下读本仓根配置非法（`CheckError::Config`）属预期残余。

## 阶段 0 · 前置核对（零落笔）

- [x] 读 `design.md` 的「与 proposal 的对齐说明」「契约面处置」「逐元素接口面处置」「待决问题」；确认工作树起点：`git status --porcelain` = 本 change 目录 + 设计相位已落盘的三份契约面文件（`.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Archi.md`、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`）；记录 `packages/desktop/package.json` = `0.7.86`。
- [x] 核对本相位已落盘的接口面读数（`archi_detail` `Backend.Core.Archi`）：`ops` 9（含 `load_config`）、`types` 39（含 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`）、`archi_check` 的 `artifacts` 三类差异为空。
- [x] 确认 `.dev-team/architecture/config.json` 现状为旧 pair 条目（缺 `checks`）——D9 v4 定稿**不迁移、零改动**（阶段 9.5 零改动确认）；新严格解析下读本仓根配置非法（`CheckError::Config`）属预期残余，既有 4 个读本仓根 `resolve_test` 改读夹具根（AC-7，测试相位执行，夹具形态见 design C13 / DD19）。
- [x] 原待决问题 Q-1 已由 proposal 回溯修订裁决（AC-9 窄例外）：`packages/desktop/src-tauri/src/bindings/mod_test.rs` 与 `src/commands/change_flow/mod_test.rs` 两份测试文件进入 `### 模块 Backend.Shell` 变更清单（阶段 9.6）；`Backend.Shell` 其余文件（命令面 / `all_commands!` 注册表 / `lib.rs` 等）仍禁止修改。
- [x] 确认七个有文件改动模块的 `path` 覆盖与 design 分组一致（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Desktop.Views.Architecture` / `Desktop.GeneratedBindings` / `Desktop` / `Backend.Shell`（窄例外））；`Backend.Core.Foundation` 零文件改动。

## 阶段 1 · 看护配置换面（`core/archi/src/drift/config.rs` + 调用点）

- [x] `CheckConfig` / `IgnoreRule` **删手写定义**（`drift/config.rs` 的 `pub struct CheckConfig` / `pub struct IgnoreRule` 整段，含派生）：改 `pub use crate::{CheckConfig, IgnoreRule};`（契约 `$defs` 生成类型，`lib.i.rs` 在盘）；手写 `impl Default for CheckConfig { fn default() -> Self { Self { ignore: Vec::new(), exclude: Vec::new() } } }`（生成 struct 不 derive `Default`）。`lib.rs` 的 `pub use drift::config::{load_config, CheckConfig, IgnoreRule};`（并入 `load_config`——见证行 `super::load_config` 的起点）。
- [x] 删 `PathRules` / `PathRule` / `RawPathRules` / `RawPathRule` / `parse_path_rules` 与 `CheckConfig.path_rules`；`RawConfig` 去 `path_rules` 字段（`#[serde(deny_unknown_fields)]` 保留，`pathRules` 落 serde 未知字段 `Err`，外层沿用「架构域配置解析失败（{path}）：…」）。
- [x] `RawIgnoreRule` 换面：`#[serde(deny_unknown_fields)]` 保留；字段 `element: Option<String>` / `from: Option<String>` / `to: Option<String>` / `checks: Option<Vec<String>>` / `reason: Option<String>`（皆带 `#[serde(default)]`，辨「缺」与「有」；`from` 由 `String` 改 `Option<String>`）。
- [x] `load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`（契约 op 签名）：入口 `let root = Path::new(root);`，定位经 `foundation::layout::archi_config_path`；`known` 成员比对 `known.contains(&s)`；校验序固定（错误文案点名第 N 条）：
  1. 锚点形态：`element` 有值且 `from` / `to` 任一有值 ⇒ `Err`（混写）；`from` 有 `to` 无 ⇒ `Err`（缺 `to`）；`to` 有 `from` 无 ⇒ `Err`（缺 `from`）；三者皆无 ⇒ `Err`（缺锚点：写 `element` 或 `from` + `to`）。
  2. `checks`：`None` ⇒ `Err`（缺 `checks`：必填且非空，缺省不是「全免」）；`Some([])` ⇒ `Err`（`checks` 不得为空）。
  3. `reason`：`None` 或 `trim` 空白 ⇒ `Err`（沿用「豁免必须带理由」句式）。
  4. FQN 存在性：`element` / `from` / `to` 不在 `known` ⇒ `Err`（沿用「不是模型内元素 FQN」句式，并列只允许模型内元素 FQN、glob 形态被拒）。
  5. `checks` 逐项（`trim` 后按词表比对）：未命中 ⇒ `Err` 并列 21 个合法值（`" / "` 联接）；命中但 arity 与锚点形态不匹配 ⇒ `Err` 并列「本形态可用检查项」（单元素 10 / 成对 11，`" / "` 联接）；命中且匹配 ⇒ 存词表规范词（`as_str` 值），重复项不报错、保留原序。
  - 组装 `IgnoreRule { element, from, to, checks, reason }`（扁平五字段；无锚点形态字段置 `None`）。
- [x] 私有词表 / arity 单点：`enum CheckArity { Element, Pair }`；`fn drift_arity(kind: ArchiDriftKind) -> CheckArity` 与 `fn api_arity(kind: ArchiApiFindingKind) -> CheckArity`（两组枚举**穷尽 `match`**——单元素 10：`pathNotFound` / `noPath` / `apiWithoutPath` / `apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`；其余 11 为 Pair）；`fn check_entries() -> Vec<(&'static str, CheckArity)>`（`ArchiDriftKind::ALL` 序后接 `ArchiApiFindingKind::ALL` 序，21 项、不去重）；`fn allowed_checks(arity) -> Vec<&'static str>`（同序过滤）。
- [x] 调用点随动（`load_config` 新签名）：
  - `core/archi/src/drift/mod.rs:116`：`config::load_config(input.root.to_str().ok_or_else(|| CheckError::Config("工作区根路径不是合法 UTF-8".to_owned()))?, &known_list).map_err(CheckError::Config)?`（`known` 的 BTreeSet 既有用法不动，另收 `Vec<String>` 传切片）；
  - `core/archi/src/relation.rs:63`：`root.to_str().ok_or_else(|| "工作区根路径不是合法 UTF-8".to_owned())?` + `known` 切片；
  - `core/archi/src/resolve.rs:74`：传入口 `&str` 根（在 `let root = Path::new(root)` 遮蔽之前）+ `known` 切片；
  - `core/archi/src/tree.rs:37`：`root.to_str()` + `known` 切片。
  - `edge_facts` / `relation_detail` / `resolve` / `file_tree` / `drift::check` 的公开签名零变化。
- [x] 模块 doc / `load_config` doc 改口：缺失即空配置 `{ ignore: [], exclude: [] }`；两形态锚点与 `checks` 严格性；`exclude` 校验逐字沿用。**同批机械随动**（仅换形，新用例编写归测试相位）：`src/drift/config_test.rs` 删 `PathRule` / `PathRules` import 与 pathRules 用例组（`:472-625` 含 `范围开关类型形状锚`）；夹具 helper `load(root: &Path)` 改调新签名（`root.to_str()`，`known()` 改返回 `Vec<String>`）；形状锚改两键（`ignore: Vec<IgnoreRule>` / `exclude: Vec<String>`，`pathRules` 零字面量）+ `IgnoreRule` 扁平五字段形状锚；既有豁免夹具补 `checks`。`tests/vocabulary_test.rs` 删「`范围开关类型可从config模块命名`」整测（`:1041-1058`），「`根面零再导出范围开关与入口缺席类型`」名单与反证收缩为 `EntryAbsence`（`PathRule` / `PathRules` 断言删）。
- [x] 自查（只读）：`grep -n "pathRules\|PathRules\|PathRule\|parse_path_rules\|path_rules\|IgnoreAnchor" packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs` ⇒ 零命中（`RawConfig` 去键后的注释也不得残留旧三键措辞）；`grep -n "pub struct CheckConfig\|pub struct IgnoreRule" packages/desktop/src-tauri/crates/core/archi/src` ⇒ 零命中（两型只由 `lib.i.rs` 生成）。

## 阶段 2 · 报告结构与版本（`core/archi/src/drift/report.rs`）

- [x] `pub(crate) const REPORT_VERSION: u32 = 4;` → `= 5;`，doc 写 `version = 5` 兼容说明（`suppressed` 条目重做：`+kind` / `+element` / `−via` / `−file` / `−line`；`ArchiSuppressVia` 退役）。
- [x] **删手写 `ArchiDriftSuppressedEntry` struct**（整段，含派生与字段 doc）：改 `pub use crate::ArchiDriftSuppressedEntry;`（契约 `$defs` 生成五键：`kind: String` / `element: Option<String>` / `from: Option<String>` / `to: Option<String>` / `reason: String`；`drift::report::ArchiDriftSuppressedEntry` 引用面逐字不变）。
- [x] 删 `ArchiSuppressVia` 枚举及 `impl ArchiSuppressVia { as_str }`；`drift/mod.rs` 的 `pub use report::{…}` 名单同批去 `ArchiSuppressVia`（否则编译红——与阶段 3 同一编译单元）。
- [x] 其余词汇与派生函数（`ArchiDriftKind` 十值、`ArchiApiFindingKind` 十一值、`severity` / `drift_severity` / `drift_fix_scope` / `api_fix_scope` / `passed` / `has_error_tier`）逐字零改动。**同批机械随动**（仅换形）：`src/drift/report_test.rs` 删 `ArchiSuppressVia` 往返用例（`:205-217`）与 import；`ArchiDriftSuppressedEntry` 构造 / 往返换五键；`version: 4` 夹具与 `version, 4` / `json!(4)` / 源码自证断言 4 → 5。

## 阶段 3 · 判定抑制八处与内联下线（`drift/mod.rs` + `scan/mod.rs`）

- [x] `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`：
  - [x] imports / 再导出：删 `ArchiSuppressVia`；引 `super::config::{CheckConfig, IgnoreRule}`（契约生成型）；`suppressed` 向量声明前移到 ④ 段之前。
  - [x] 新增私有 helper（全文件唯一查表 / 留痕点；作用在扁平 `IgnoreRule` 字段）：`pair_ignored(config, kind, from, to)` = `rule.from.as_deref() == Some(from) && rule.to.as_deref() == Some(to) && rule.checks.iter().any(|c| c == kind)`；`element_ignored(config, kind, element)` = `rule.element.as_deref() == Some(element) && rule.checks.iter().any(|c| c == kind)`；`pair_suppressed(kind, from, to, rule)` / `element_suppressed(kind, element, rule)`（另一种形态字段置 `None`）；`push_suppressed(suppressed, entry)`（按 `(kind, element, from, to)` 去重）；删 `ignore_rule` / `config_suppressed`。
  - [x] **④ 元素级三值新挂点**：`noPath` / `apiWithoutPath`（空 `path` 块内）与 `pathNotFound`（查表提到元素级一次判定；命中即该元素全部缺 `path` 条目不再产出）按 `element_ignored(config, ArchiDriftKind::<Kind>.as_str(), &element.fqn)` 判定，命中 ⇒ `push_suppressed(element_suppressed(...))`，不进 `model.warnings` / `path_entries`（`warnings` 副本同批消失）。
  - [x] **④ᵃ 范围判据**：`fn path_range_entries(elements: &[dto::ArchiElement]) -> Vec<ArchiDriftEntry>`——去 `rules: &config::PathRules` 形参、删 `closed` 闭包、恒算两判据（`siblingOverlap` 与 `ancestorContainment` 的 from/to 构造逐字不变）；调用点遍历结果：`pair_ignored(config, entry.kind.as_str(), from, to)` 命中 ⇒ `push_suppressed` + 跳过，否则 `warnings.push(entry)`。
  - [x] **② `undeclaredDependency`**：既有查表点换 `pair_ignored(config, ArchiDriftKind::UndeclaredDependency.as_str(), from, to)`；**第 3 层内联分支整段删**（含 `edges.iter().all(|edge| edge.inline_ignore.is_some())` 块）；第 1 层「声明即豁免」不动。
  - [x] **① `unfulfilledDeclaration`**：既有查表点换 `pair_ignored(..., UnfulfilledDeclaration.as_str(), from, to)`。
  - [x] **①ᵃ 名字两桶**：`unusedDeclaration` 查表换 `pair_ignored(..., UnusedDeclaration.as_str(), …)`；`undeclaredApi` 在按 `apis` / `types` 两清单产出前先查表（命中 ⇒ 一条留痕、两清单条目一并跳过）；`globImport` 产出前查表（命中 ⇒ 一条留痕并跳过）；两值均为新通道（不再绕过豁免）。
  - [x] **⑧ 契约判据过滤**：`let api_findings = crate::api::check(...)` 改为「产出后逐条过滤」——先 `element_ignored(config, kind, e)`（`finding.element == Some(e)`），再 `pair_ignored(config, kind, finding.element, finding.target)`（两者皆 `Some` 才成立）；命中 ⇒ `push_suppressed`（元素锚点走 `element_suppressed` / 成对锚点走 `pair_suppressed`）并丢弃该条；未命中 ⇒ 保留且保持原序；过滤结果再交 `derive_status`（**在 `derive_status` 之前**）；`crate::api::check` 调用与 `api/` 源码零改动。
  - [x] 模块 doc / `CheckError::Config` doc 改口（豁免两层 声明 > 配置；八处生效点；version 5）。**同批机械随动**（仅换形，新用例编写归测试相位）：`src/drift/mod_test.rs` 删 `open_rules` / `closed` helper 与 pathRules 三组用例（`:5154` / `:5361` / `:5424`）、内联豁免用例组（`:778-953`）、`ArchiSuppressVia` import 与 `suppressed.via` 断言；`suppressed` 断言换五键；配置豁免夹具补 `checks` 且 `IgnoreRule` 字面量换扁平五字段（`element` / `from` / `to`）；`version, 4` 断言 9 处 → 5；边夹具删 `inline_ignore: None`。`src/drift/fact_test.rs` 边夹具删 `inline_ignore: None`（`:114`）。
- [x] `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`：删 `INLINE_IGNORE_PREFIX` 常量、`inline_ignore()` 函数、`DependencyEdge.inline_ignore` 字段与 `edges.push` 处的抽取调用点；模块 doc 首段去「内联豁免标记」。**同批机械随动**（仅换形）：`src/scan/mod_test.rs` 删内联豁免 8 个用例（`:722-820`）与 `inline_ignore` import；边摘要元组去 `inline_ignore` 字段（`:149-160` / `:195` / `:1544-1556`）；模块 doc 改口。
- [x] 自查（只读）：`grep -rn "INLINE_IGNORE_PREFIX\|inline_ignore\|ArchiSuppressVia\|ignore_rule\|config_suppressed" packages/desktop/src-tauri/crates/core/archi/src packages/desktop/src-tauri/crates/core/archi/tests` 的生产面与语料面零命中（`mod_test.rs` / `report_test.rs` 随动后亦零）。

## 阶段 4 · 语料面（`core/archi/tests/corpus/drift/**` + `golden_test.rs`）

- [x] 删除 `tests/corpus/drift/inline-suppressed/`（`models/01-app.toml`、`repo/src/auth/token.ts`、`repo/src/billing/x.ts`）与 `tests/corpus/drift/expected/inline-suppressed.full.json`（内联豁免下线的语料摘除）。**同批机械随动**（仅换形）：`tests/golden_test.rs` 的 `DRIFT_CASES` 摘除 `inline-suppressed` 行（登记 case 21 → 20；`:1238` 计数断言与 `:496` 注释随动）；两处 `version` 4 → 5 断言（`:1339-1353` / `:1475`）。
- [x] `tests/corpus/drift/config-suppressed/config.json`：`ignore` 条目补 `"checks": ["undeclaredDependency"]`（语义与旧条目等价；旧夹具在新严格性下缺 `checks` 即 `Err`）。
- [x] 自查（只读）：`tests/corpus/drift/inline-suppressed` 与 `tests/corpus/drift/expected/inline-suppressed.full.json` 零存在；`grep -n "inline-suppressed" packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs` ⇒ 零命中。

> 余 22 份 `tests/corpus/drift/expected/*.json` 的 `version` 4 → 5 全量重录与 `config-suppressed.full.json` 的 `suppressed[]` 五键更新（`DESKTOP_GOLDEN_REWRITE=1`）**归测试相位执行**——本相位不改写金样文件（预期 diff 只含 `version` 与 `config-suppressed` 的 `suppressed` 形状，零其它字段漂移）。

## 阶段 5 · Agent 面（`Backend.Infra.AgentRuntime`）

> 前置：阶段 2（`ArchiDriftSuppressedEntry` 五键换面、`ArchiSuppressVia` 删除）——`archi_drift_view.rs` 现引用 `entry.file` / `entry.from` / `entry.to`，不换面则 `dev-team`（app crate）编译不过。**本阶段必须早于阶段 7（`bindings:export`）**——`bindings:export` 编译 `dev-team`（依赖 `infra/agent`），`archi_drift_view.rs` 须先与 core DTO 同形。

- [x] `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs`：`check_problems` 的 `suppressed` 范围过滤改 `scope.keeps(&[entry.from.as_deref(), entry.to.as_deref(), entry.element.as_deref()], &[])`（files 传空）；其余槽位 / `budgeted` / 预算逻辑零改动；模块 doc 改口。**同批机械随动**（仅换形，新用例编写归测试相位）：`sdk/archi_drift_view_test.rs` 的 `逐条给原因且抑制面带六字段` 改新五键断言（`kind` / `element` / `from` / `to` / `reason` 在场，`via` / `file` / `line` 零命中）；suppressed 夹具换五键；import 去 `ArchiSuppressVia`。
- [x] `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`：`:53` 的 `config.json` 句替换为「`config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填。」；`pathRules` 整句删；全文零 `pathRules` / `archi-ignore-next-line`。**同批机械随动**：`archi_knowledge_test.rs` 的 `知识config三键且索引与入口三态链零命中` 改两键（`` `ignore` / `exclude` `` 同句）+ `checks` 必填断言（`pathRules` 逐键断言删）；体量四数按改写后新实测同批重冻（两处精确 `assert_eq!` 现 8164 / 8353；两门限现 8970 / 9159；模块头 / 测试 doc / 失败文案 / `体量门限文案随动` 旧数字同步）。
- [x] 自查（只读）：`grep -rn "pathRules\|archi-ignore-next-line" packages/desktop/src-tauri/crates/infra/agent` ⇒ 零命中（含 `archi_knowledge_test.rs` 的负向断言可保留 `!contains` 形态——按 design / delta spec 的口径核对）。

## 阶段 6 · 契约资产收尾与生成物核对（`.dev-team/**` 归无归属）

> 前置：设计相位已落盘 `Archi.schema.json` / `Archi.md` 并重生成 `lib.i.rs`——本阶段只做余下两份模块文档的旧语义段落 + 核对（**MUST NOT 手改生成物**）。

- [x] `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md:52`：「可按规则名关闭（`pathRules`…）」改为按 `ignore` 成对条目 `checks` 按检查项屏蔽（恒提示，只关报告）。
- [x] `.dev-team/architecture/models/Desktop/Views/Architecture.md`：`:128` 的 `suppressed[]` → `exempt` 边描述改 `kind` 清单 / 单元素锚点条目跳过；`:152` 空态③「已豁免（来源 + 理由，来源未知显「未知来源」）」改为「已豁免（`kind` 清单）+ 理由」同义句。
- [x] 核对（只读）：`archi_detail` `Backend.Core.Archi` 的接口键名摘要 = 9 op / 39 类型；`archi_check` 的 `artifacts` 三类差异为空（`lib.i.rs` 与 `Archi.schema.json` 同版）；若不空（如 schema 未变但生成物缺）调 `archi_contract(action = "generate")` 刷新，**MUST NOT 手改**。

## 阶段 7 · 绑定再生成（`Desktop.GeneratedBindings`）

> 前置：阶段 2（`ArchiDriftSuppressedEntry` 五键换面、`ArchiSuppressVia` 删除）、阶段 5（`archi_drift_view.rs` 编译面换形）已完；阶段 1–3 已让 `core/archi` 编译通过（含 `lib.i.rs` 的 `LoadConfig` 见证）。**本阶段必须先于阶段 8（前端视图）执行**——前端要引用的 `entry.kind` / `entry.element` / `entry.from` / `entry.to` 与 zod strict 五键只能来自本次再生成。

- [x] 在 `packages/desktop` 下执行 `pnpm run bindings:export` 再生成 `src/types/generated/bindings.ts` 与 `bindings.zod.ts`；核对 diff **只含**：`ArchiDriftSuppressedEntry` 五键（`kind: string` / `element: string | null` / `from: string | null` / `to: string | null` / `reason: string`）；`ArchiSuppressVia` union 与 `ArchiSuppressViaSchema` 删除；`ArchiDriftKind` 的 JSDoc 随 `Archi.schema.json` 描述位更新（union / zod literal 十值逐字不变）；`bindings.zod.check.ts` 零 diff。**MUST NOT 手改两份生成物**。**同批机械随动**（`Desktop` 模块，仅换形）：`packages/desktop/src/lib/ipc.test.ts`：`suppressed` 夹具换五键；`ARCHI_NESTED_WRONG_TYPES` 的 `suppressed[0].line` 换 `suppressed[0].kind` = `42`；`ARCHI_NULLABLE_PATHS` 的 `suppressed[0].file` / `line` 换 `suppressed[0].element` / `from` / `to`；`ARCHI_OUT_OF_VOCAB` 删 `suppressVia 词外值` 行；删 `it.each(['config', 'inline'])('suppressed[0].via …')` 用例；注释同步。
- [x] 自查（只读）：`grep -rn "SuppressVia\|suppressVia" packages/desktop/src` ⇒ 零命中（`bindings.ts` / `bindings.zod.ts` / `ipc.test.ts` 均零）。

## 阶段 8 · 前端视图（`Desktop.Views.Architecture`）

> 前置：阶段 7 的 `bindings:export` 已产出 `ArchiDriftSuppressedEntry` 新五键（`bindings.ts` / `bindings.zod.ts`）——本阶段引用的 `entry.kind` / `entry.from` / `entry.to` / `entry.element` 以该生成物为准。

- [x] `packages/desktop/src/views/architecture/lib/drift-marks.ts`：`suppressed` 读取段换五键——迭代全部条目（**不按 `kind` 过滤**）；`entry.from === null || entry.to === null` ⇒ `continue`；成对锚点按 `` `${entry.from}->${entry.to}` `` 置 `exempt`（`reason` 沿用「后条覆盖」）；`unfulfilled` 派生与冲突优先级零改动；注释更新。
- [x] `components/architecture-panel.tsx`：`exemptVias: Map<string, 'config' | 'inline'>` → `exemptKinds: Map<string, string[]>`（`useMemo`：迭代 `report?.suppressed ?? []`，`from` / `to` 任一 `null` 跳过，按报告出现序去重追加 `entry.kind`）；`<ArchitectureDashboard … exemptKinds={exemptKinds} />`；注释更新。
- [x] `components/dashboard/architecture-dashboard.tsx`：内部 `RelationSelection` 字段 `exemptVia: 'config' | 'inline' | null` → `exemptKinds: string[] | null`；`selectionOf(…, exemptKinds: Map<string, string[]>)` 取 `${edge.from}->${edge.to}`；props `exemptVias` → `exemptKinds: Map<string, string[]>`。
- [x] `components/dashboard/architecture-node.tsx`：内部 `RelationSelection` 字段 `exemptKinds: string[] | null`；向 `RelationInfo` 传 `exemptKinds={selection.exemptKinds}`。
- [x] `components/dashboard/relation-info.tsx`：`RelationInfoProps.exemptVia: 'config' | 'inline' | null` → `exemptKinds: string[] | null`；`RelationFacts` 解构换名；空态③ 文案 `已豁免（{exemptKinds !== null && exemptKinds.length > 0 ? exemptKinds.join(' / ') : '未知'}）：{relation.reason ?? '无理由'}`；四态优先级与面板八段零改动。**同批机械随动**（仅换形，新用例编写归测试相位）：`lib/drift-marks.test.ts`（`suppressed()` helper 五键、`via` 参数化用例改 `kind` 换形、畸形夹具换形、零 `via` 断言）；`relation-info.test.tsx`（`exemptVia` 夹具 → `exemptKinds`、`['config', 'inline']` 参数化改 kind 清单断言、`未知来源` 用例改 kinds 缺席退化 `未知`）；`architecture-panel.test.tsx`（两处 `suppressed` 夹具换五键、`toContain('config')` → kind 断言、空 suppressed 用例随动）。
- [x] 自查（只读）：`grep -rn "'config' | 'inline'\|exemptVia" packages/desktop/src/views/architecture` ⇒ 零命中（`exemptKinds` 在场）；`grep -n "entry.via" packages/desktop/src/views/architecture` ⇒ 零命中。

## 阶段 9 · 门禁夹具（`Backend.Infra.ArchiRuntime`）

- [x] `packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs`：`:3116` 夹具由 `{"pathRules": {"disabled": [{"rule": "ancestorContainment", "reason": "跨 crate 嵌套语料"}]}}` 改为 `{"ignore": [{"from": "App.Inner", "to": "App", "checks": ["ancestorContainment"], "reason": "跨 crate 嵌套语料"}]}`（`from` = 子元素 `App.Inner`、`to` = 最近持 path 祖先 `App`）；注释去 `pathRules`；`:1616` 的 `report.version, 4` → 5。
- [x] `packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs`：`version: 4` 夹具 → 5；`back.version, 4` / `report.version, 4` / `json!(4)` / 落盘文本 `"version": 4` 断言 → 5；源码自证 `pub(crate) const REPORT_VERSION: u32 = 4;` → `= 5;`。
- [x] 自查（只读）：`grep -rn "pathRules\|ArchiSuppressVia\|version, 4\|json!(4)" packages/desktop/src-tauri/crates/infra/archi/src` ⇒ 零命中。

## 阶段 9.5 · 本仓看护配置零改动确认（D9 v4 · 不迁移 · `### 无归属`）

> **状态：零改动**——`.dev-team/architecture/config.json` 在本 change 保持无 `checks` 旧 pair 形态：用户裁决不迁移（变更内门禁旧版桌面端解析器读含 `checks` 新形态会 `unknown field checks` 解析失败、门禁无法通过，属预期环境约束，非代码缺陷）；迁移延后至桌面端含新解析器后另办（届时补 `checks: ["unfulfilledDeclaration"]`，语义等价：`suppressed` 一条、`status = warnings` 不翻 `errors`）。新严格解析下读本仓根配置非法（`CheckError::Config`）属预期残余；既有 4 个读本仓根 `resolve_test` 改读夹具根（AC-7，测试相位执行；夹具形态见 design C13 / DD19）。

- [x] 确认（只读）：`git diff -- .dev-team/architecture/config.json` 为空——本仓配置零改动（保持旧 pair 形态，未补 `checks`）；`git status --porcelain` 中无该文件。

## 阶段 9.6 · `Backend.Shell` 窄例外断言随动（AC-9 · 原 Q-1 裁决）

- [x] `packages/desktop/src-tauri/src/bindings/mod_test.rs`：`DTO_TYPES` 名单（`:368`）删 `"ArchiSuppressVia"`；长度断言（`:1371-1372`）`121` → `120`（失败文案旧数同批校正）；`ARCHI_DRIFT_DTO_TYPES`（`:2706`）`[&str; 12]` → `[&str; 11]` 并删 `:2715` 的 `"ArchiSuppressVia"`，上方注释（`:2704` 「14 结构 / 词汇段 = 16 条」）旧数同批校正。
- [x] `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`：两处 `assert_eq!(report["version"], 4, "报告版本 4")`（`:2785` / `:6173`）→ `5`（文案同批）。
- [x] 收口自查（只读）：`packages/desktop/src-tauri/src/**` 仅上述两文件有 diff；`commands/**` 其余、`bindings/**` 其余、`lib.rs`、`all_commands!` 注册表零 diff（AC-9，逐文件核对）。

## 阶段 10 · 版本交付与收口自查

- [x] 归档时 `packages/desktop/package.json` `version` `0.7.86` → `0.7.87`（`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随、**MUST NOT** 手改；`src-tauri/Cargo.toml` 的 crate 版本行不动）。
- [x] 边界自查（只读，不跑门禁）：
  - [x] `grep -rn "INLINE_IGNORE_PREFIX\|inline_ignore\|ArchiSuppressVia\|RawPathRules\|RawPathRule\|PathRules\|PathRule\|parse_path_rules\|path_rules\|IgnoreAnchor" packages/desktop/src-tauri/crates packages/desktop/src-tauri/src` ⇒ 仅负向断言（`!contains` 形态 / 退役名单）处命中；其余零命中（阶段 9.6 随动后 `bindings/mod_test.rs` 的 `"ArchiSuppressVia"` 名单项已删）。
  - [x] `grep -rn "pathRules" packages/desktop/src-tauri/crates/core/archi packages/desktop/src-tauri/crates/infra` ⇒ 零命中（测试相位新增的负向夹具——如 `pathRules` 未知键 `Err` 断言——按 spec 场景允许命中）。
  - [x] `grep -rn "exemptVias\|exemptVia\|'config' | 'inline'" packages/desktop/src` ⇒ 零命中。
  - [x] `grep -rn "pathRules" packages/desktop/src-tauri/crates/infra/agent` 与 `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` ⇒ 零命中。
  - [x] `git status --porcelain` 改动集 ⊆ design「变更清单」+「无归属」（含 `packages/desktop/package.json` 版本行；`.dev-team/architecture/config.json` 零改动——D9 v4 不迁移，见阶段 9.5）+ 设计相位已落盘的三份契约面文件（`Archi.schema.json` / `Archi.md` / `lib.i.rs`）；`.dev-team/architecture/graph/**` 零 diff；`.dev-team/architecture/models/**` 只含 design 列出的 4 份契约资产 diff（2 份设计相位 + 2 份实现相位）；`packages/desktop/src-tauri/src/**` diff 仅 `bindings/mod_test.rs` 与 `commands/change_flow/mod_test.rs` 两份（AC-9 窄例外，阶段 9.6），其余零 diff；`packages/desktop/src/views/changes/**` 零 diff；`packages/desktop/src-tauri/crates/core/foundation/**` 零 diff。
  - [x] `archi_check` 的 `artifacts` 三类差异为空（`lib.i.rs` 与 `Archi.schema.json` 同版）；`archi_detail` 复核 `Backend.Core.Archi` 的接口键名摘要仍为 9 op / 39 类型（结构不因实现相位改动）。
- [x] 交接登记（不执行）：把 design.md 的「契约面处置」「决策留痕」（DD18 / DD19）「验收标准落点」与 AC-9 窄例外交测试相位（`.dev-team/architecture/config.json` 零改动——D9 v4 不迁移；新严格解析下读本仓根配置非法属预期残余）；AC-7 点名的测试相位欠账（`resolve_test` 4 条读本仓根用例改读夹具根——夹具形态见 design C13 / DD19、`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录）按 proposal 归测试相位执行。本相位不新建 `test-design.md`、不改任何 `*_test.rs` / `*.test.ts(x)` 的新用例（仅登记机械随动面）。
