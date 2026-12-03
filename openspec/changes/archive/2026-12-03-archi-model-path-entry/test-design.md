# 测试设计: archi-model-path-entry

> **输入**: 本目录 `proposal.md`（AC-1 … AC-16，§十一 回溯收口）、`design.md`（C1–C13 / D-1–D-18 / 变更清单五表 / 「公共函数 · API」与「类型定义」两张子表）、`tasks.md`（§13 三处陈述随动、§14 收口读数）、本 change 既有 `test-design.md` 与各模块既有 `*_test.rs`。
> **测试框架**: 后端 Rust `cargo nextest`；`*_test.rs` 由被测模块旁的 `#[cfg(test)] mod <file>_test;` 挂载——`core/archi` 的声明集中在 `src/lib.rs` / `src/api/mod.rs` / `src/api/extract/mod.rs` / `src/parse/mod.rs` / `src/scan/mod.rs`，`fn` 名即中文用例名；crate 级集成测试落 `tests/vocabulary_test.rs`。前端 `vp test`（vite-plus，vitest 兼容：`vite-plus/test` 的 `describe` / `it` / `expect`）。
> **断言风格**: Rust 标准库 `assert!` / `assert_eq!` / `assert!(matches!(…))`，本仓零断言库、零 spy 框架；前端 `expect` + Testing Library（`render` / `screen` / `within` / `waitFor`），进程边界只 mock `@tauri-apps/api/core` 的 `invoke`。
> **隔离装置**: `core/archi` 无 dev-dependency ⇒ 自建 `TempDir` RAII + `AtomicU64` 唯一命名（沿用既有）；`infra/{archi,agent}` 用 `tempfile::TempDir`；前端用 `vi.mock` + 真实组件渲染。本变更**零新增测试装置**。
> **契约面实况（`archi_module` 定位，左侧取值的唯一依据）**
> - `Backend.Core.Archi` = `declared`，模块根 `packages/desktop/src-tauri/crates/core/archi/`；接口定义 `Archi.schema.json` 在盘（1819 B），操作 `is_identifier` / `is_fqn`，`$defs` 空。**本变更零改动该文件** ⇒ 两操作作回归锚。
> - `Backend.Core.Foundation` = `declared`，模块根 `packages/desktop/src-tauri/crates/core/foundation/`；`Foundation.schema.json` 在盘（5411 B），九个操作、`$defs` 空（本变更只改 `layout/mod.rs` 的 doc）。
> - `Backend.Infra.ArchiRuntime` = `declared`，模块根 `packages/desktop/src-tauri/crates/infra/archi/`；`ArchiRuntime.schema.json` 在盘（1909 B），操作 `file_stem` + 具名类型 `LocalArchiCheck`。
> - `Desktop.Views.Architecture` = `declared`，模块根 `packages/desktop/src/views/architecture/`；`Architecture.schema.json` 在盘（436 B）但**接口面留白**（零操作、零类型、零透传）⇒ 无操作 / 类型可枚举，前端各组件的条目退回 `design.md` 变更清单并标注「契约面留白」。
> - `Backend.Infra.AgentRuntime` = `none`（`AgentRuntime.schema.json` / `.md` 均不在盘）、`Backend.Shell` = `none`（`Shell.schema.json` 不在盘）、`Desktop` / `Desktop.Views.Changes` 无接口定义、`Desktop.GeneratedBindings` = `api none` + `entry = "none"` ⇒ 这些模块的章节左侧**降级写源文件路径**。
> **读数口径（AC-11 按实测收口，MUST NOT 写成 `clean`）**: `status` = `warnings`、顶层 `warnings` = **92**（存量 `unfulfilledDeclaration` 50 + `undeclaredDependency` 42，本变更零改动）、`model.warnings` = 0、`passed` = `true`；`diagnostics` = `[]`、元素 54 / 关系 127、`apiEntryMissing` = **41**、`docMissing` = **35**、`schemaMissing` = **33**、`apiUndeclared` = **4**（12 − 8，design Q-9 记账项）、`orphaned` / `mismatched` / `missing` = 0、`modelHash` 变、4 份 `.i.rs` 逐字节不变。推导序 `warnings` 先于 `clean` ⇒ `clean` 在本仓不可达（proposal §十一 一 / design D-15）。
> **`Owner` 的判据口径（AC-4）**: `Owner` 是进程内派生态、不出线，**恰两变体**（`Element { fqn }` / `None`）、**无 `ALL` 常量、无 `as_str`**；判据是消费侧三处匹配臂（`OwnerIndex::owner_of` / `api/extract` 的 `reexport_ok` / `tree.rs` 的 `mark_of`）各恰两支、零 `_ =>` 兜底。词汇长度的机械锚只作用于五个出线 / 报告面枚举（`ElementKind` / `DiagnosticKind` / `ArchiDriftKind` / `FileTreeMark` / `EntryAbsence`）。
> **待测功能的两条派生源**: ①有接口面的模块先列接口定义里的每个操作与具名类型（标注「契约面」）；②本变更的增量逐条取自 `design.md`「公共函数 / API」与「类型定义」两张子表，MUST NOT 靠 grep 源码导出声明补齐。**契约面两操作的单一承载点**：`Backend.Core.Archi` 的 `is_fqn` 在 `api/paths_test.rs` 段、`is_identifier` 在 `api/contract_test.rs` 段（同一模块根其余 22 段不重复列，避免同一断言铺多份）；其余段仍逐条声明「本段承载的是本变更的哪一面」。
> **测试文件 ↔ 章节对应**: `## 单元测试` 下 46 段按「左侧 -> 测试文件」逐段列出；`## 验收范围` 的「被测文件或模块」列给的是承载 AC 的入口文件（前缀 `.../` = `packages/desktop/src-tauri/crates`、`.../infra/` = `packages/desktop/src-tauri/crates/infra`）。`infra/agent` 的 `sdk/{archi_tool,mount}` / `archi_knowledge` 与两个前端生成绑定是同一 AC 的**夹具随动面**，已分别落 `## 验收范围` 的 AC-6 / AC-7 / AC-9 行；元素 `kind` / `FileTreeMark` 的夹具随动面（`app.test.tsx` / `change-detail-view.test.tsx` / `model-info.test.tsx` / `use-archi-{graph,file-tree}.test.ts` 与 `parse/mod_test.rs` / `api/emit/rust_test.rs` / `edit/layout_test.rs`）一并登记在 **AC-6** 行，`edit/mod_test.rs` 因承载写面第 6 条 `duplicatePath` 的 `WriteOutcome.warnings` 断言而登记在 **AC-3** 行。**反方向闭合**：`## 单元测试` 的 46 段测试文件逐个在 `## 验收范围` 有对应行（按 AC 聚合，同一测试文件可出现在多行）；`sdk/{loop,runner}_test.rs` 的 `kind` 夹具已由实现相位机械随动到编译绿（本变更不再有行为面差异），在 `## 不可测试项` 登记。

## 验收范围

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | `path` 语义单点：`path.first()` 在入口派生面零命中（唯一字面访问器 `main_root`）；`normalize_root` 恰一处；`package` 两条 `path` 仍 `invalidValue` 且第 2 条定位 | `.../core/archi/src/api/paths.rs`（`main_root` / `normalize_root` / `within_path` / `form_of` / `entry_state`）、`.../core/archi/src/parse/toml.rs`（`validate_path`）、`.../core/archi/src/api/mod.rs`、`.../core/archi/src/api/check.rs`、`.../core/archi/src/api/extract/mod.rs` → `.../core/archi/src/api/paths_test.rs`、`.../core/archi/src/parse/toml_test.rs`、`.../core/archi/src/api/mod_test.rs`、`.../core/archi/src/api/check_test.rs`、`.../core/archi/src/api/extract/mod_test.rs` |
| AC-2 | `entry` 三态：未声明 ⇒ `Absent(Undeclared)` + 1 条 `apiEntryMissing` warn + 零 `.i`；`"none"` ⇒ `Absent(Disabled)` + 零 finding + 零 `.i`；有值 ⇒ `Resolved` + `.i` 在应生成集；`EntryProblem` 恰两值（`OutsidePath` / `Duplicated` 零命中）；值面四类非法各 `invalidValue` | `.../core/archi/src/parse/toml.rs`、`.../core/archi/src/model.rs`、`.../core/archi/src/api/paths.rs`、`.../core/archi/src/dto.rs`、`.../core/archi/src/api/check.rs` → `.../core/archi/src/parse/toml_test.rs`、`.../core/archi/src/model_test.rs`、`.../core/archi/src/api/paths_test.rs`、`.../core/archi/src/dto_test.rs`、`.../core/archi/src/api/check_test.rs` |
| AC-3 | 装载期停摆两判据：`entryOutsidePath` 与 `duplicatePath` 各一正例，`graph_view` 的 `elements` / `relations` 清空；同根与同入口 message 分指对象；`duplicatePath` 双方 FQN 点名 | `.../core/archi/src/graph.rs`、`.../core/archi/src/dto.rs`（`graph_view`）、`.../core/archi/src/edit/warnings.rs`（第 6 条复用同一诊断词）、`.../core/archi/src/edit/mod.rs`（`plan_element_upsert` 的 warnings 装配）→ `.../core/archi/src/graph_test.rs`、`.../core/archi/src/dto_test.rs`、`.../core/archi/src/edit/warnings_test.rs`、`.../core/archi/src/edit/mod_test.rs`（写面 `WriteOutcome.warnings` 的第 6 条 `duplicatePath` 断言面） |
| AC-4 | `.i` 归属 entry-keyed：`crates/infra/archi/src/lib.i.rs` 归 `Backend.Infra.ArchiRuntime`；`strip_candidates` / `OwnerEntry.stem` / `Owner::Ambiguous` 三符号零命中；`Owner` 恰两变体、无 `ALL` / `as_str`、消费侧三处匹配臂各恰两支 | `.../core/archi/src/scan/owner.rs`、`.../core/archi/src/scan/mod.rs`（`findings` 通道删除）、`.../core/archi/src/api/extract/mod.rs`（`Owner` 臂收敛）、`.../core/archi/src/tree.rs`（标记分支收敛）→ `.../core/archi/src/scan/owner_test.rs`、`.../core/archi/src/scan/mod_test.rs`、`.../core/archi/src/api/extract/mod_test.rs`、`.../core/archi/src/tree_test.rs`、`.../core/archi/tests/vocabulary_test.rs` |
| AC-5 | `api = none` 豁免删除与入口债不遮蔽：`api = none` 元素在 `entry` 未声明时产 `apiEntryMissing`；写 `entry = "none"` 后零 finding；`schemaMissing` 的 `api = declared` 元素同样产 `apiEntryMissing`（并列段 ⓒ） | `.../core/archi/src/api/check.rs`（+ `api/mod.rs` 的 `entry_problem_reason` / `bootstrap` 文案）→ `.../core/archi/src/api/check_test.rs`、`.../core/archi/src/api/mod_test.rs` |
| AC-6 | 词汇长度：`ElementKind::ALL` = 3、`DiagnosticKind::ALL` = 11、`ArchiDriftKind::ALL` = 8、`FileTreeMark::ALL` = 4、`EntryAbsence::ALL` = 2、`EntryVia` 零命中；`ALL` 与 `as_str` 双向对拍；`domain` 在产品源码与知识文本零命中 | `.../core/archi/src/dto.rs`、`.../core/archi/src/tree.rs`、`.../core/archi/src/drift/report.rs`、`.../infra/archi/src/runner.rs`（`FIX_HINT` 八值随动）、`.../infra/agent/src/archi-knowledge.md`、`.../infra/agent/src/archi_knowledge.rs`（零代码）、`packages/desktop/src/views/architecture/components/dashboard/element-tree.tsx`、`packages/desktop/src/views/architecture/components/dashboard/file-tree.tsx`、`packages/desktop/src/views/architecture/lib/marks.ts`（零 `FileTreeMark` 分支）→ `.../core/archi/tests/vocabulary_test.rs`、`.../core/archi/src/api/contract_test.rs`、`.../core/archi/src/dto_test.rs`、`.../core/archi/src/tree_test.rs`、`.../core/archi/src/drift/report_test.rs`、`.../infra/archi/src/runner_test.rs`、`.../infra/agent/src/archi_knowledge_test.rs`、`packages/desktop/src/types/generated/bindings.ts` → `packages/desktop/src/lib/ipc.test.ts`、`packages/desktop/src/views/architecture/components/dashboard/element-tree.test.tsx`、`packages/desktop/src/views/architecture/components/dashboard/file-tree.test.tsx`、`packages/desktop/src/views/architecture/lib/drift-marks.test.ts`；夹具随动面（产品源码零 diff，只随 `ElementKind` / `FileTreeMark` 收窄，断言的仍是 AC-6 的零命中 / 三值 / 四值）：`packages/desktop/src/views/architecture/hooks/use-archi-graph.test.ts`（`packages/desktop/src/views/architecture/hooks/use-archi-graph.ts` 的 `kind` 夹具）、`packages/desktop/src/views/architecture/hooks/use-archi-file-tree.test.ts`（`packages/desktop/src/views/architecture/hooks/use-archi-file-tree.ts` 的 `FileTreeMark` 四值）、`packages/desktop/src/views/architecture/components/model-info.test.tsx`（`packages/desktop/src/views/architecture/components/model-info.tsx` 的 `kind` 文案三值）、`packages/desktop/src/app.test.tsx`（`packages/desktop/src/app.tsx` 元素夹具）、`packages/desktop/src/views/changes/change-detail-view.test.tsx`（`packages/desktop/src/views/changes/change-detail-view.tsx` 元素夹具）、`.../core/archi/src/parse/mod_test.rs`（`.../core/archi/src/parse/mod.rs` 的 `kind = "domain"` 反例 ⇒ `invalidValue`）、`.../core/archi/src/api/emit/rust_test.rs`（`.../core/archi/src/api/emit/mod.rs` 的 `ElementKind` 金色片段三分支）、`.../core/archi/src/edit/layout_test.rs`（`.../core/archi/src/edit/layout.rs` 的 `HEALTHY_HIERARCHY` 夹具 `kind` 三值） |
| AC-7 | `INDEX.toml` 全删：文件不在盘；`INDEX_FILE_NAME` / `build_index` / `index_entries` / `IndexEntry` / `categories_of` 五符号零命中；`collect_assets` 三类；`assets_hash` 三类；孤儿扫描零索引根；**三处「`INDEX.toml` 是生成物」陈述零命中**（`compose.rs` / `sdk/tools.rs` / `commands/archi/mod.rs`） | `.../core/archi/src/api/schema.rs`、`.../core/archi/src/api/mod.rs`、`.../core/archi/src/api/diff.rs`、`.../core/archi/src/api/paths.rs`、`.../core/archi/src/api/render.rs`、`.../core/archi/src/drift/mod.rs`、`.../core/foundation/src/layout/mod.rs`、`.../infra/agent/src/compose.rs`、`.../infra/agent/src/sdk/tools.rs`、`.../src-tauri/src/commands/archi/mod.rs`、`packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx`（冷启动注释换面）→ `.../core/archi/src/api/schema_test.rs`、`.../core/archi/src/api/mod_test.rs`、`.../core/archi/src/api/diff_test.rs`、`.../core/archi/src/api/render_test.rs`、`.../core/archi/src/api/paths_test.rs`、`.../core/archi/src/drift/mod_test.rs`、`.../core/foundation/src/layout/mod_test.rs`、`.../infra/agent/src/compose_test.rs`、`.../infra/agent/src/sdk/tools_test.rs`、`.../src-tauri/src/commands/archi/mod_test.rs`、`packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx`（索引文件本身是删除面，见 `## 不可测试项`） |
| AC-8 | 能力搬位不净损失：`ArchiInterfaceAsset.categories` 六键分布与 `def_shape` 逐项同源（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`）；`archi_module` 响应可读；`bindings:export` 含该字段 | `.../core/archi/src/dto.rs`（`interface_asset`）、`.../core/archi/src/api/mod.rs`（`def_shape`）、`.../src-tauri/src/bindings/mod.rs` → `.../core/archi/src/dto_test.rs`、`.../core/archi/src/api/mod_test.rs`、`.../src-tauri/src/bindings/mod_test.rs` |
| AC-9 | 投影三态（`absence` 两值 + `null`）：`entry = "none"` ⇒ `{ path: null, absence: "disabled", problem: null }`；未声明 ⇒ `absence: "undeclared"` + `problem` 非空；有值 ⇒ `path` 非空 + `absence: null`；`EntryAbsence::ALL` 恰两值、`EntryVia` 在 bindings 零命中 | `.../core/archi/src/dto.rs`（`resolve_entry` / `ArchiResolvedEntry`）、`packages/desktop/src/types/generated/bindings.ts` / `.zod.ts`、`.../infra/agent/src/sdk/archi_tool.rs`、`.../infra/agent/src/sdk/mount.rs` → `.../core/archi/src/dto_test.rs`、`packages/desktop/src/lib/ipc.test.ts`、`packages/desktop/src/lib/ipc-contract.test.ts`、`.../infra/agent/src/sdk/archi_tool_test.rs`、`.../infra/agent/src/sdk/mount_test.rs`、`packages/desktop/src/views/architecture/components/architecture-panel.test.tsx`、`packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts` |
| AC-10 | 范围不变式：I5 / I6 各一 warn 用例；`pathRules.disabled` 命中 ⇒ 零 warn 且归属零变化；缺 `reason` / 非法 `rule` ⇒ `Err`；I1–I10 每条至少一个 scenario 或测试锚 | `.../core/archi/src/api/paths.rs`（范围原语）、`.../core/archi/src/drift/config.rs`、`.../core/archi/src/drift/report.rs`、`.../core/archi/src/drift/mod.rs`、`.../core/archi/src/lib.rs`（**零 diff**；`PathRule` / `PathRules` / `EntryAbsence` 经 `pub mod` 可命名）→ `.../core/archi/src/api/paths_test.rs`、`.../core/archi/src/drift/config_test.rs`、`.../core/archi/src/drift/report_test.rs`、`.../core/archi/src/drift/mod_test.rs`、`.../core/archi/tests/vocabulary_test.rs` |
| AC-11 | 六行数据适配与读数：元素 54 / 关系 127 不变；`diagnostics = []`；`apiEntryMissing` = 41、`docMissing` = 35、`schemaMissing` = 33、`apiUndeclared` = 4（记账项）、`orphaned` / `mismatched` / `missing` = 0；`status = warnings`、顶层 `warnings` = 92、`model.warnings` = 0、`passed = true`；`modelHash` 变（6 行）+ 4 份 `.i.rs` 逐字节不变 | `.dev-team/architecture/graph/model/{02,03,06}-*.toml` → 数据面，见 `## 不可测试项`；同形态的行为面由 `.../core/archi/src/api/check_test.rs`（三态读数）、`.../core/archi/src/api/diff_test.rs`（三列读数）、`.../core/archi/src/drift/mod_test.rs`（`status` / `passed` / `warnings` 推导）承接 |
| AC-12 | `entry = "none"` 单点：`Desktop.GeneratedBindings` 恰零 `apiEntryMissing`、零 `.i` | `.dev-team/architecture/graph/model/06-frontend.toml` → 数据面，见 `## 不可测试项`；同形态的行为面在 `.../core/archi/src/api/check_test.rs` 与 `.../core/archi/src/api/paths_test.rs` |
| AC-13 | spec delta 形态（十二本、MODIFIED 整段拷贝、REMOVED 附 Reason / Migration、每个 requirement 带 scenario、`## Module Contract` 机械随动登记、读数措辞 `warnings` / `true`） | `openspec/changes/archi-model-path-entry/specs/**` → 无单元测试，见 `## 不可测试项` |
| AC-14 | 版本与改动集逐行销账：五张表每行有改动或零 diff 说明；`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` zero-touch；`lib.rs` 根面再导出回退（表外零 diff）；`edit/mod.rs` / `marks.ts` / `.schema.json` / `config.json` 等零 diff 行逐条说明 | `packages/desktop/package.json`、`packages/desktop/src-tauri/Cargo.toml`、`packages/desktop/src-tauri/tauri.conf.json`、`AGENT.md`、`CLAUDE.md`、`openspec/specs/**`、`.../core/archi/src/lib.rs`、`.../core/archi/src/edit/mod.rs`、`packages/desktop/src/views/architecture/lib/marks.ts` → 静态核对，见 `## 不可测试项`；`.../core/archi/tests/vocabulary_test.rs` 的 `lib.rs` 源码锚与「经 `pub mod` 可命名」用例 |
| AC-15 | 零拓扑改动：六个模型文件的元素 / 关系条目数与方向不变；本相位 `archi_element` / `archi_relation` 零调用 | `.dev-team/architecture/graph/model/*.toml` → 静态核对与 `archi_drift` 实测，见 `## 不可测试项` |
| AC-16 | 本相位禁令：零 `.schema.json` 写入、零 `archi_generate` 调用、零生成物字节变化 | `.dev-team/architecture/models/**`、生成物 `.i.rs` / `.i.ts` → 静态核对，见 `## 不可测试项` |

## 单元测试

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/parse/toml_test.rs

#### 待测功能

- `TomlParser::parse` / `to_model`：`entry` 值面校验（新增私有 `validate_entry`）——`"none"` ∨（`is_repo_relative` ∧ 源扩展名），违反即 `invalidValue`；位置取元素表头键的 span
- `validate_entry` 判序：**先比原文 `"none"` 再归一**（D-3）——`"./none"` 归一后是 `"none"` 但它是非法路径，MUST NOT 被当成第二态
- `RawElement.entry: Option<String>` 与 `ELEMENT_FIELD_NAMES` 八项零变化（字段面回归锚）
- `validate_path`：`package` 至多一条 `path`，越界 `invalidValue` 且位置取第 2 条的 span（AC-1 回归锚）
- 夹具机械随动：本文件 `kind = "domain"` 夹具零命中（三值化后 `domain` 即 `invalidValue`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `validate_entry` | 正常 | `entry = "none"` ⇒ 零诊断、`Element.entry == Some("none")`（三态第二态的解析期入口） | 单用例 |
| `validate_entry` | 正常 | 五扩展名各一条合法入口（`.rs` / `.ts` / `.tsx` / `.js` / `.jsx`）⇒ 零诊断 | 枚举迭代（5 扩展名） |
| `validate_entry` | 正常 | 写法归一：`./crates/x/src/lib.rs`、`crates\x\src\lib.rs`、`crates/x/src/lib.rs` 三种等价形态 ⇒ 零诊断（归一单点在 `api::paths::normalize_root`） | 列表迭代（3 写法） |
| `validate_entry` | 边界 | 未声明 `entry`（省略键）⇒ 零诊断（三态第一态合法，`Option` 保持 `None`） | 单用例 |
| `validate_entry` | 边界 | 超长入口（>1000 字符且形态合法）⇒ 零诊断且不 panic | 超长串 |
| `validate_entry` | 边界 | 特殊字符：`a🎯.rs`（合法串）⇒ 零诊断；`a\nb.rs` / `a\0b.rs`（空段 / 控制字符）⇒ `invalidValue`；三形态零 panic | 特殊字符 |
| `validate_entry` | 异常 | `entry = "a"`（无扩展名）⇒ 恰 1 条 `invalidValue`；message 并列三态与 `rs` / `ts` / `tsx` / `js` / `jsx` | 单用例 |
| `validate_entry` | 异常 | `entry = ["./x.rs"]`（数组形态）与 `entry = 1`（非字符串）⇒ 各 `invalidValue`（单值判据） | 列表迭代（2 形态） |
| `validate_entry` | 异常 | `entry = "../x.rs"` / `"/abs/x.rs"` / `"C:/x.rs"` / `"~/x.rs"`（非 repo 相对）⇒ 各一条 `invalidValue` | 列表迭代（4 形态） |
| `validate_entry` | 异常 | `entry = ""` 与 `entry = "./"`（归一后为空）⇒ `invalidValue`（空值不被读作「未声明」） | 列表迭代（2 形态） |
| `validate_entry` | 异常 | `entry = "./none"` ⇒ `invalidValue`（D-3：原文比较先于归一，MUST NOT 归一成第二态） | 单用例 |
| `validate_path`（经 `TomlParser::parse`） | 异常 | `package` 声明两条 `path` ⇒ 恰 1 条 `invalidValue` 且行号指向第 2 条（回归锚，本变更零改动） | 单用例 |
| `RawElement.entry` / `ELEMENT_FIELD_NAMES`（经 `TomlParser::parse`） | 边界 | 源码锚：`entry` 字段仍 `Option<String>`、八项字段名单逐字不变；解析期零自写 `replace('\\', "/")` / 零手写扩展名清单（单点在 `api::paths` / `scan::is_source_file`） | 源码锚 |
| `TomlParser::parse`（词汇夹具） | 边界 | `kind = "domain"` 在本文件零命中，改判 `composite` 后既有断言逐条不变 | 全文件随动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（进程边界） | 真实 `TempDir` + 真实 `std::fs`（既有装置），不替身 | 值面全部用例 |
| `api::paths::{normalize_root, is_repo_relative, checked_root}` / `scan::is_source_file` | **真实组合，不 mock**——归一与形态判据只有一份，替身会造出第二份 `./` 剥离与扩展名清单 | 写法归一、扩展名、repo 相对判据 |
| 解析器自身 | 真实 `TomlParser` 全文，不截取子函数 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/parse/mod_test.rs

#### 待测功能

- `parse_dir`：目录级装载的既有断言逐条保留（`entry` 校验不下沉到本文件，`parse/mod.rs` 零代码变化）
- 夹具机械随动：本文件 `kind = "domain"` → `composite`；`domain` 输入作为显式反例

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `parse_dir` | 正常 | 两文件模型（`App` / `App.Auth`）装载后元素数与关系数逐值不变（本变更零行为面） | 单用例 |
| `parse_dir` | 异常 | 目录内一个坏文件 + 两个健康文件 ⇒ 诊断只带坏文件位置，健康元素仍在案（不因一个坏文件丢全模型） | 单用例 |
| `parse_dir` | 边界 | 夹具 `kind = "composite"` 后零 `invalidValue`；`kind = "domain"` 反例 ⇒ `invalidValue` 并列 `package` / `module` / `composite` | 列表迭代（2 形态） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 | 真实 `TempDir`（既有），不替身 | 全部用例 |
| `parse` / 诊断归并 | 真实组合，不 mock | 坏文件用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/model_test.rs

#### 待测功能

- `Element.entry` / `Element.path` 的 doc 换面（三态 / 覆盖范围语义）：字段、类型、派生**零变化**（源码锚）
- `Element.entry` 缺省与显式逐字保留（模型层零归一，既有断言保留）；非法形态由解析期 `invalidValue` 拦下，模型层零兜底（不降级成 `None`、不纠正路径）
- 夹具机械随动：本文件 `kind = "domain"` → `composite`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `Element`（doc 面） | 边界 | 源码锚：`entry` 的 doc 含「三态」与 `"none"` 两要素、`path` 的 doc 含「覆盖范围」；字段声明行（`pub entry: Option<String>` / `pub path: Vec<String>`）逐字不变 | 源码锚 |
| `Element.entry` | 正常 | 省略 ⇒ `None`；显式 `./src/auth/token.ts` 与 `src/auth/token.ts` 逐字保留（`./` 不剥——归一归 `api::paths`） | 列表迭代（2 写法） |
| `Element.entry` | 边界 | `entry = "none"` 逐字保留为 `Some("none")`（模型层不解释三态语义） | 单用例 |
| `Element.path` | 边界 | 单元素多 `path`（5 条）顺序逐字保留（`path.first()` 的主根事实不让位） | 列表迭代（5 条） |
| `Element.path` | 边界 | 空 `path` 表逐字保留为 `[]`（`composite` 容器的标准形态，模型层不补默认） | 空容器 |
| `Element.entry`（非法形态） | 异常 | 三形态经真实 `parse_with_models` 装载：`entry = "a"`（无扩展名）/ `entry = "../x.rs"`（非 repo 相对）/ `entry = ""`（空串）⇒ `ParseOutcome` 带 `invalidValue` 且模型内零该元素（模型层零兜底归一：非法形态 MUST NOT 被静默降级成 `None`，也 MUST NOT 被纠正成合法路径） | 列表迭代（3 形态） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 模型文本 → `Model` | 真实 `parse`（既有 `parse_with_models` 装置），不手搓结构体 | 全部用例 |
| 源码文本 | `include_str!` 取真实 `model.rs` 字节（本仓既有先例） | doc 与字段锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/graph_test.rs

#### 待测功能

- `ModelGraph::diagnostics()`：自实现组由四类扩为**六类**，顺序固定（孤儿层级 → 成环 → 依赖祖先 → 未定义引用 → `entry_outside_path` → `duplicate_path`），一次列全不短路
- `entry_outside_path()`：I4——`entry` 有值且 `!within_path(path, entry)` ⇒ 一条 `DiagnosticKind::EntryOutsidePath`，`file` / `line` 取该元素声明位置，message 点元素 FQN / 入口值 / `path` 集合
- `duplicate_path()` ①：I7——`duplicate_root` 命中 ⇒ `DiagnosticKind::DuplicatePath`，message 以「重复的根：」起首并点名双方 FQN 与归一路径
- `duplicate_path()` ②：I8——`duplicate_entry` 命中 ⇒ `DiagnosticKind::DuplicatePath`，message 以「重复的入口：」起首（同一 `kind`、对象分指，R3）
- 判据复用：`paths::{within_path, duplicate_root, duplicate_entry}` 单一实现，本文件零自写 trim / 前缀比较

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `entry_outside_path` | 正常 | 元素 `path = ["crates/x/"]`、`entry = "crates/y/src/lib.rs"` ⇒ 恰 1 条 `entryOutsidePath`；message 同时含 FQN、`crates/y/src/lib.rs` 与 `crates/x/` | 单用例 |
| `entry_outside_path` | 正常 | `entry` 落在文件型 `path` 的同目录兄弟文件（`path = ["a/lib.rs"]`、`entry = "a/other.rs"`）⇒ 越界（文件型只判全等，不前缀匹配） | 单用例 |
| `entry_outside_path` | 边界 | 三态跳过：`entry` 省略、`entry = "none"`、`path` 为空 ⇒ 零条（I2 非法形态不参与，`checked_root` 为 `None` 亦跳过） | 列表迭代（3 跳过形态） |
| `entry_outside_path` | 边界 | `entry` 与某条 `path` 逐字相等（文件型根）⇒ 零条（全等合法）；`path` 带 `./` 与 `\` 写法而 `entry` 用另一种写法 ⇒ 仍零条（归一后比较） | 列表迭代（2 合法形态） |
| `entry_outside_path` | 边界 | 多 `path` 元素：`entry` 落在第 2 条之内 ⇒ 零条（任一条覆盖即合法） | 单用例 |
| `duplicate_path`（根） | 正常 | 两元素同归一 `path` ⇒ 恰 1 条 `duplicatePath`，message 含「重复的根」+ 双方 FQN + 归一路径 | 单用例 |
| `duplicate_path`（入口） | 正常 | 两元素同 `entry` 值 ⇒ 恰 1 条 `duplicatePath`，message 含「重复的入口」+ 双方 FQN + 入口值 | 单用例 |
| `duplicate_path` | 异常 | 同根 **且** 同入口（两元素 `path` 与 `entry` 都重合）⇒ 2 条：一条「重复的根」、一条「重复的入口」——message 片段区分度即 R3 反证（MUST NOT 按 `kind` 猜对象） | 组合（2 判据） |
| `duplicate_path` | 边界 | 三方共根 ⇒ 1 条承载全部 FQN（按值一条，不按对展开）；三方同入口 ⇒ 1 条 | 列表迭代（3 元素 × 2 判据） |
| `duplicate_path` | 边界 | 确定序：多冲突按归一路径 / 入口值字典序出线；`file` / `line` 取冲突组内**字典序首个 FQN** 的声明位置（不随书写序） | 确定性对拍 |
| `duplicate_path` | 边界 | 三写法 `./x/` / `x\` / `x` 落两元素 ⇒ 1 条且 message 给归一值；同元素重复声明同一条 `path` ⇒ 0 条；`entry = "none"` 与 `None` 两形态不参与入口冲突 | 列表迭代（3 写法 + 2 静默形态） |
| `ModelGraph::diagnostics` | 正常 | 六类坏点共存 ⇒ 7 条诊断（末两类共用 `duplicatePath` 词、各一条），序固定（末尾两条恒为 `entryOutsidePath` / `duplicatePath`），一次列全 | 列表迭代（6 类） |
| `ModelGraph::diagnostics` | 边界 | 健康模型（六行适配后形态）⇒ 零诊断（`diagnostics == []`） | 空容器 |
| `ModelGraph::diagnostics` | 异常 | 源码锚：本文件零 `replace('\\', "/")` / 零 `trim_end_matches('/')` / 零前缀比较字面（判据全部经 `api::paths`）；`DiagnosticKind::ALL` 长度 11 的常量在 `dto.rs`（本文件零词表副本） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 模型文件（进程边界） | 真实 `TempDir` + 真实 `parse_dir` + 真实 `ModelGraph::build`，不替身 | 全部用例 |
| `api::paths` 原语 | **真实调用**（判据单点即被测语义），不 mock | 越界 / 重复 / 归一用例 |
| 声明位置（`file:line`） | 真实解析产物（`Element.file` / `.line`），不构造假位 | 确定序用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs

> 本节是 `Backend.Core.Archi` 契约面操作 `is_identifier` 的**行为承载点**；`is_fqn` 的契约行为在 `api/paths_test.rs` 段，两操作各守一侧（名字 / 路径形态）。

#### 待测功能

- `is_identifier()`：契约面操作（本变更零改动）——ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`），契约里的名字共用这一条实现；本变更只复核其定义与调用面不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `is_identifier` | 正常 | 契约面回归锚：`App` / `_private` / `A1_b2` 逐值 `true` | 列表迭代（3 合法） |
| `is_identifier` | 异常 | 空串、以数字开头（`1abc`）、含分隔符（`a-b` / `a.b` / `a b`）、含非 ASCII（`名字` / `a🎯`）⇒ 逐值 `false`，零 panic | 列表迭代（6 非法） |
| `is_identifier` | 边界 | 超长合法串（>1000 字符，前缀合法）⇒ `true`；单字符 `_` ⇒ `true`；`""` ⇒ `false` | 超长串 / 边界 |
| `is_identifier` | 边界 | 源码锚：定义恰一处（`api/contract.rs`）；`api/paths.rs` 零 `is_identifier(` 调用（路径形态判据是 `is_repo_relative`，两判据各守一侧） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 判据输入 | 真实字符串入参（纯函数），不读盘 | 全部用例 |
| 源码文本 | `include_str!("contract.rs")` / `include_str!("paths.rs")`（既有源码锚同族） | 定义与调用面锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs

> 本节是 `Backend.Core.Archi` 契约面操作 `is_fqn` 的**行为承载点**；`is_identifier` 的行为在 `api/contract_test.rs` 段。同一模块根下其余 22 段不再重复列这两个条目。

#### 待测功能

- `is_fqn()`：契约面操作（本变更零改动）——元素 FQN 形态判据（非空、无路径分隔符、无盘符前缀、无空段）；契约资产文件名与分层目录段的取段源
- `EntryState`：`Resolved { form, entry }` / `Invalid(EntryProblem)` / `Absent(EntryAbsence)`（第三态由单元变体带载荷）
- `EntryProblem`：恰 `Malformed { entry }` / `NotOnDisk { entry }` 两值；`OutsidePath` / `Duplicated` 零命中（I4 / I8 已搬装载期）
- `entry_state()`：检查面（含在盘判据），签名去 `elements` 形参
- `generation_entry()`：生成面（声明即信任），签名去 `elements` 形参
- `resolve()`：只余显式分支（未声明 → `Absent(Undeclared)`；原文 `"none"` → `Absent(Disabled)`；归一再判形态 → 在盘 → `Resolved`）
- `entry_candidates()`：整函数删除（零命中）
- `form_of()`：只由入口自身派生（`.../src/lib.rs` → `Crate`；末段 `mod.rs` / `index.ts(x)` / `index.js(x)` → `SubdirModule`；其余 → `SingleFile`）
- `main_root()`：`path.first()` 的唯一字面访问器（`paths.first()` + `checked_root`）
- `within_path()` / `range_covers()` / `ranges_overlap()` / `ranges_strictly_held()`：范围原语单一实现（I4 / I5 / I6 同源）
- `duplicate_root()`：保留（签名不变，装载期诊断与写面共用）
- `duplicate_entry()`：新增（跳过 `None` / `"none"` / 非法形态，`fqns` 去重字典序）
- `generated_kind()`：`Language::Unknown` → `None`（删除「猜成 Rust」）
- `generated_rel()` / `generated_path()`：落点派生单点（`<entry 目录>/<entry 主干>.i.<ext>`）
- `is_generated_file_name()`：孤儿扫描命名判据（`<stem>.i.<ext>`、五扩展名、`stem` 非空）
- `index_path()` / `INDEX_FILE_NAME`：删除（零命中）
- `normalize_root()` / `module_name()` / `is_repo_relative()`：逐字保留（含「MUST NOT 去扩展名」）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `is_fqn` | 正常 | 契约面回归锚：`App` / `App.Auth` / `Backend.Core.Archi` 逐值 `true` | 列表迭代（3 合法） |
| `is_fqn` | 异常 | 四条判据逐条打假且零 panic：`""`、`App/Auth` 与 `App\Auth`（分隔符）、`C:App`（盘符）、`App..Auth` 与 `App.`（空段）；超长合法串（>1000）仍 `true` | 列表迭代（6 非法 + 1 超长） |
| 判据分工（`is_identifier` / `is_repo_relative`） | 正常 | 定义各恰一处（`api/contract.rs` / `api/paths.rs`）；本文件零 `is_identifier(` 调用；`is_repo_relative` 在 `api/contract.rs` 全文零调用（两判据各守一侧，双向锚） | 源码锚（2 文件） |
| `entry_state` | 正常 | 三态逐态：未声明 ⇒ `Absent(EntryAbsence::Undeclared)`；`entry = "none"` ⇒ `Absent(Disabled)`；显式在盘入口 ⇒ `Resolved`（`path` + `form`） | 枚举迭代（3 态） |
| `EntryState` | 边界 | 形状锚：`Absent` 带 `EntryAbsence` 载荷（不是单元变体）、`Invalid` 带 `EntryProblem`、`Resolved` 带 `form` + `entry` 两字段；三态互斥且穷尽（写侧零第四态） | 源码锚 |
| `entry_state` | 正常 | 显式声明但文件不在盘 ⇒ `Invalid(NotOnDisk { entry })`（契约先行合法：`entry` 值原样入载荷） | 单用例 |
| `entry_state` | 异常 | 形态非法（`entry = "../x.rs"` / `""` / `"a"`）⇒ `Invalid(Malformed { entry })`，不进在盘判据 | 列表迭代（3 形态） |
| `EntryProblem` | 边界 | 恰两值：`Malformed { entry }` / `NotOnDisk { entry }` 各有载荷且文案可装配；`OutsidePath` / `Duplicated` 两值在本文件零命中（I4 / I8 已搬装载期），出现即编译期红 | 枚举迭代（2 值） |
| `generation_entry` | 正常 | 声明即信任：显式 `entry` 不在盘 ⇒ 仍 `Resolved`（与 `entry_state` 的唯一差别） | 单用例 |
| `generation_entry` | 边界 | 未声明 ⇒ 恒 `Absent(Undeclared)`（三候选已删，目录型根不再有兜底）；`"none"` ⇒ `Absent(Disabled)` | 列表迭代（2 态） |
| `resolve`（两面共用判序） | 正常 | 判序固定：原文 `"none"` → 归一 → 形态 → （检查面）在盘 → `Resolved`；两面唯一差别是 `require_present`（同一入口：生成面 `Resolved` / 检查面 `NotOnDisk` 逐值对拍） | 组合链路（2 面） |
| `entry_state` / `generation_entry` | 边界 | 签名锚：两函数入参恰 `(root, element)`（`elements` 形参零命中）；全仓调用点零 `entry_state(root, &elements,` 形态 | 源码锚 |
| `entry_candidates` | 异常 | 整函数删除：本文件与全 crate 零定义、零调用；「约定默认候选」句只在历史文档面 | 源码锚 |
| `form_of` | 正常 | 入口自派生：`a/src/lib.rs` → `Crate`；`a/index.ts` / `a/index.tsx` / `a/mod.rs` → `SubdirModule`；`a/token.rs` / `a/src/main.rs` → `SingleFile` | 列表迭代（6 形态） |
| `form_of` | 边界 | 反向锚：`form_of` 体内零 `path.first()` / 零 `element` 入参依赖（判据只看入口串，D-2） | 源码锚 |
| `main_root` | 正常 | `["a/", "b/"]` ⇒ `Some("a")`；单条 ⇒ 该条；空表 / 非法首条 ⇒ `None` | 列表迭代（4 输入） |
| `main_root` | 异常 | 全仓 `path.first()` 字面点恰一处（本函数体内）；`module_refs` / `extract` / `crate_root` 三处经 `main_root` 取根 | 源码锚（4 文件） |
| `within_path` | 正常 | 目录型：`entry` 等于根 ⇒ `true`、在根之下 ⇒ `true`、兄弟目录 ⇒ `false`；文件型：只全等 ⇒ `true`，同目录他文件 ⇒ `false` | 列表迭代（5 形态） |
| `range_covers` | 正常 | 目录型 `a` covers `a` / `a/b` 但**不** covers `ab`；文件型 `a/lib.rs` 只 covers 自身 | 列表迭代（4 对） |
| `range_covers` | 边界 | 两写法归一后同根（`./a/` 与 `a\`）⇒ 互相 cover；尾 `/` 与不带尾 `/` 等价 | 列表迭代（2 对） |
| `ranges_overlap` | 正常 | I5 判据：`[a]` 与 `[a/b]` ⇒ 任一方向 cover ⇒ `true`；`[a]` 与 `[b]` ⇒ `false`；多条目任一对相交 ⇒ `true`；空表参与 ⇒ `false` | 列表迭代（4 组） |
| `ranges_strictly_held` | 正常 | I6 判据：`[a]` 严格持有 `[a/b]` ⇒ `true`；**相等不算**（`[a]` 对 `[a]`）⇒ `false`；子集每条都被某条严格 cover ⇒ `true`；一条脱出 ⇒ `false` | 列表迭代（4 组） |
| `duplicate_root` | 正常 | 签名与语义保留：两元素同根 ⇒ 1 条、三方共根 ⇒ 1 条、乱序输入按归一根字典序出线（写面与本判据共用同一实现） | 列表迭代（3 输入） |
| `duplicate_root` | 边界 | 同元素重复同一条 `path` ⇒ 0 条；非法形态（`/abs`、`C:/x`、`a//b`、空串）逐形态跳过且不 panic；空 `path` 容器 ⇒ 0 条 | 列表迭代（混合 6 形态） |
| `duplicate_entry` | 正常 | 两元素同 `entry` 值 ⇒ 恰 1 条 `EntryConflict { entry, fqns }`，`fqns` 字典序去重；三方同入口 ⇒ 1 条 | 列表迭代（2 输入） |
| `duplicate_entry` | 边界 | 静默形态：两侧皆 `None`、两侧皆 `"none"`、`None` vs `"none"`、一侧非法形态（`"a"` / `"../x.rs"`）⇒ 0 条 | 列表迭代（4 静默形态） |
| `duplicate_entry` | 边界 | 多条目输出按入口值字典序；空迭代器 / 单元素 ⇒ 空 `Vec` | 空列表 / 单元素 |
| `generated_kind` | 正常 | `Language::{Rust, TypeScript}` ⇒ `Some(Rust)` / `Some(TypeScript)`；`Language::Unknown` ⇒ `None`（零猜测） | 枚举迭代（3 值） |
| `generated_rel` | 正常 | `crates/x/src/lib.rs` → `crates/x/src/lib.i.rs`；`a/index.ts` → `a/index.i.ts`；单段 `main.rs` → `main.i.rs` | 列表迭代（3 形态） |
| `generated_rel` | 异常 | 非法入口（`""` / `"../x.rs"` / `"C:/x.rs"` / `"~/.x.rs"`）⇒ `None`（`checked_root` 把关）；无点段入口（`lib`）⇒ 落点仍可派生（`generated_rel` 零形态拒绝，`entry` 形态闸在解析期） | 列表迭代（4 非法 + 1 边界） |
| `generated_path` | 正常 | 委托等价：`generated_path(root, entry, kind) == Some(root.join(generated_rel(entry, kind)))` 逐值相等；`root` 带尾分隔符不产生双分隔符 | 快照对拍 |
| `is_generated_file_name` | 正常 | 五扩展名各一（`a.i.rs` / `a.i.ts` / `a.i.tsx` / `a.i.js` / `a.i.jsx`）⇒ `true` | 枚举迭代（5 扩展名） |
| `is_generated_file_name` | 异常 | 非生成物形态逐条 `false`：`a.rs`、`a.i`（无扩展名段）、`.i.rs`（stem 空）、`ai.rs`、`a.i.b.rs`（末段标记非 `i`）、`a.i.txt`（扩展名不在白名单）、`""`；对照组 `a.b.i.rs` ⇒ `true`（末尾标记段是 `i`，前置点段归 stem） | 列表迭代（7 非法 + 1 对照） |
| `index_path` / `INDEX_FILE_NAME` | 异常 | 两符号在本文件与全 crate 零定义、零调用；`graph/INDEX.toml` 字面量只在历史文档面（源码零命中） | 源码锚 |
| `normalize_root` / `module_name` / `is_repo_relative` | 边界 | 逐字保留：`normalize_root` 定义恰一处、MUST NOT 去扩展名（`a/lib.rs` 归一后仍带 `.rs`）；`module_name` 仍取末段；`is_repo_relative` 拒 `/abs` / `C:/x` / `~/x` / `a/../b` / `a//b` / 空串 | 列表迭代（6 非法 + 3 合法） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（进程边界） | 真实 `TempDir` + 真实 `std::fs`；在盘 / 不在盘两态用落盘与不落盘构造，不替身 | 三态与生成面用例 |
| `scan::is_source_file` / `language_of` | **真实调用**（扩展名白名单单点，替身会造出第二份清单） | 形态与落点用例 |
| `duplicate_root` / `duplicate_entry` | **真实调用**（装载期与写面共用同一实现即被测语义） | 重复判据用例 |
| 源码文本 | `include_str!` 取真实 `api/paths.rs` / `api/contract.rs` / `api/mod.rs` / `api/check.rs` 字节 | 字面点与可见性锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs

#### 待测功能

- `EntryAbsence`：新增二值出线枚举（`undeclared` / `disabled`）+ `ALL`（长 2）+ `as_str`
- `EntryVia`：整枚举退役（零命中）
- `ArchiResolvedEntry`：`{ path, absence, problem }` 三字段皆不省略（字段序即线序）
- `resolve_entry()`：三态 → 四映射（`Resolved` ⇒ `path` 有值 / `absence = null`；`Invalid` ⇒ `path = null` / `absence = null` / `problem`；`Absent(Undeclared)` ⇒ `absence = undeclared` + `problem` 非空；`Absent(Disabled)` ⇒ `absence = disabled` / `problem = null`）
- `ElementKind`：4 → 3（删 `Domain`）+ `ALL` 长度 3 + `as_str` 三值
- `FileTreeMark`：5 → 4（删 `Ambiguous`）+ `ALL` 长度 4 + 优先级注释 `elementRoot > member > containsElements > none`
- `DiagnosticKind`（`ArchiDiagnosticKind`）：9 → 11（`EntryOutsidePath` / `DuplicatePath` 末位追加）+ `as_str` 十一值
- `ArchiInterfaceAsset.categories`：新增字段（插在 `reexports` 与 `abstract` 之间）
- `interface_asset()`：同趟 `$defs` 遍历算 `categories`（与 `types` / `reexports` 同一份 `def_shape`），六键分布
- `graph_view()`：结构诊断非空 ⇒ `Ok` 且 `elements` / `relations` 清空、`diagnostics` 原样带出（两新诊断进停摆面）
- 模块 doc：「九枚举」→「十枚举」

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `EntryAbsence` | 正常 | `ALL` 恰 2 值、顺序 `[Undeclared, Disabled]`；`as_str` = `undeclared` / `disabled`，双向对拍（`ALL` 逐值 `as_str` 与线形 serde 一致） | 枚举迭代（2 值） |
| `EntryAbsence` | 异常 | 值域封闭：第三值 / 词外形态（`"none"` / `"NONE"` / `"absent"` / `""`）反序列化即 `Err`；`ALL.len() == 2` 且去重后长度不变 | 枚举 N+1 |
| `EntryVia` | 异常 | 零命中：类型定义、`ALL`、`as_str`、`ArchiResolvedEntry` 字段三处零残留；产物断言面（`bindings.ts` / `.zod.ts`）零该类型名 | 源码锚 |
| `ArchiResolvedEntry` | 正常 | 三字段不省略：序列化后键集恰 `path` / `absence` / `problem`（顺序即定义序），三字段恒在场（`null` 不省） | 序列化键集 |
| `resolve_entry` | 正常 | `entry = "none"` 元素 ⇒ `{ path: None, absence: Some(Disabled), problem: None }` | 单用例 |
| `resolve_entry` | 正常 | 未声明 ⇒ `absence = Some(Undeclared)` 且 `problem` 非空（文案含「未声明 `entry`」与 `entry = "none"` 出口） | 单用例 |
| `resolve_entry` | 正常 | 显式在盘入口 ⇒ `path` 有值、`absence = None`、`problem = None`（三字段共呈投影三态） | 单用例 |
| `resolve_entry` | 边界 | 有值但不在盘 / 形态非法 ⇒ `path = None`、`absence = None`、`problem` 非空（`Invalid` 不入 `absence`，三态不混） | 列表迭代（2 形态） |
| `ElementKind` | 正常 | `ALL` 恰 3 值 `[Package, Module, Composite]`、`as_str` 逐值小写；`ALL` 与串联常量同序 | 枚举迭代（3 值） |
| `ElementKind` | 异常 | `Domain` 零命中：变体、`as_str` 臂、`ALL` 条目三处；词外输入 `"domain"` 反序列化即 `Err`，错误里列全部合法值（三值） | 枚举 N+1 |
| `FileTreeMark` | 正常 | `ALL` 恰 4 值 `[ElementRoot, Member, ContainsElements, None]`、`as_str` 逐值；优先级注释 `elementRoot > member > containsElements > none` 在案 | 枚举迭代（4 值） |
| `FileTreeMark` | 异常 | `Ambiguous` 零命中（变体 / `as_str` 臂 / `ALL`）；词外输入 `"ambiguous"` 反序列化即 `Err` | 枚举 N+1 |
| `DiagnosticKind` | 正常 | `ALL` 恰 11 值、前九值序不变、末两位恰 `EntryOutsidePath` / `DuplicatePath`；`as_str` = `entryOutsidePath` / `duplicatePath` | 枚举迭代（11 值） |
| `DiagnosticKind` | 异常 | 三面对拍：`ALL` 长度 == `as_str` 词集长度 == serde 线形词集长度；出现第十二值未补 `ALL` 即红 | 集合断言 |
| `ArchiInterfaceAsset.categories` | 正常 | 六键分布与 `def_shape` 同源：构造含 `reexport` / `class` / `enum` / `variant` / `scalar` / `object` 各一的 `$defs` ⇒ `categories` 逐键计 1、键序字典序；零值键可省 | 列表迭代（6 形态） |
| `ArchiInterfaceAsset.categories` | 边界 | `present = false` / 读失败 / JSON 坏 / 无 `$defs` ⇒ `categories` 为空表；`types` + `reexports` 的既有断言逐条不变（同趟遍历不改旧列） | 列表迭代（4 缺省形态） |
| `interface_asset` | 异常 | 反向锚：计数只经 `def_shape` 一次（本函数零第二份形状判定）；`reexports` / `types` / `categories` 三列对同一 `$defs` 条目各自记账、互不吞并 | 源码锚 |
| `graph_view` | 正常 | 模型含一条 `duplicatePath`（同根）⇒ `Ok` 且 `elements` / `relations` 清空、`diagnostics` 含「重复的根」与双方 FQN；`entryOutsidePath` 同判 | 列表迭代（2 诊断） |
| `graph_view` | 边界 | 健康模型 ⇒ `elements` / `relations` 非空、`diagnostics == []`（空态与停摆态可区分） | 单用例 |
| `dto.rs`（模块 doc） | 边界 | 源码锚：模块 doc 的「九枚举」零命中、换面为「十枚举」；`EntryAbsence` 计入十枚举清单 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（模型 / schema） | 真实 `TempDir` + 真实 `std::fs`（`$defs` 夹具落盘为真 JSON 文件） | 全部用例 |
| `api::def_shape` / `contract::is_reexport_entry` | **真实调用**（同源即被测语义） | `categories` 用例 |
| `serde_json` / specta 产物 | 真实序列化（线形即被测对象），不替身 | 字段序与键集断言 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/scan/owner_test.rs

#### 待测功能

- `Owner`：三值 → **两值**（`Element { fqn }` / `None`）；**无 `ALL` 常量、无 `as_str`**（进程内派生态、不出线，MUST NOT 为断言新增）
- `OwnerIndex::build()`：同批建入口索引（`BTreeMap<生成物相对路径, FQN>`）——`entry` 非空元素经 `generated_rel` × `generated_kind(language_of(entry))` 入表，`"none"` / 非法形态跳过
- `OwnerIndex::owner_of()`：先入口索引**恒等命中**（`normalize(rel)`），再走原最长前缀；两臂各恰两支、零 `_ =>`
- `strip_candidates()` / `StrippedCandidate` / `OwnerEntry.stem` / `GENERATED_*`：删除（零命中）
- `normalize()` / `prefix_matches()` / `module_roots()` / `contains_count()`：语义逐字不动（回归锚）
- `OwnerEntry`：形状收敛为 `{ fqn, prefix }`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `OwnerIndex::owner_of` | 正常 | entry-keyed 恒等命中：`Backend.Infra.ArchiRuntime`（`entry = ".../crates/infra/archi/src/lib.rs"`）⇒ `crates/infra/archi/src/lib.i.rs` 归该 FQN，**不经** `path` 前缀 | 单用例 |
| `OwnerIndex::owner_of` | 正常 | 同一入口的 `.i.ts` ⇒ 归同一元素（`generated_kind(TypeScript)` 同表命中）；`generatedPath` 与本判据同源 | 列表迭代（2 扩展名） |
| `OwnerIndex::owner_of` | 边界 | 非 `.i` 路径归属与改造前逐值相同：目录型前缀 3 例（根 / 根之下 / 前缀相似 `ab` 不命中）、文件型全等 1 例 | 列表迭代（4 形态） |
| `OwnerIndex::owner_of` | 边界 | 无主形态：既非 `.i` 命中也不在前缀内 ⇒ `Owner::None`；空 `path` 元素不产条目 | 列表迭代（2 形态） |
| `OwnerIndex::build` | 边界 | 静默形态：`entry = "none"`、`entry` 缺省、非法 `entry`、`path` 空条目 ⇒ 入口索引零条目且不 panic | 列表迭代（4 形态） |
| `Owner` | 正常 | 恰两变体、两变体词面可辨；`ALL` / `as_str` 在本文件与 `owner.rs` 零命中；`Owner::Ambiguous` 在变体 / 匹配臂 / 断言面三处零命中 | 枚举迭代（2 值）+ 源码锚 |
| `Owner` 消费侧 | 异常 | 三处匹配臂各恰两支、零 `_ =>` 兜底：`OwnerIndex::owner_of`（`Element` / `None`）、`api/extract` 的 `reexport_ok`（`Element` 同元素 / `None` 拒绝）、`tree.rs` 的 `mark_of`（`Element` / `None`） | 源码锚（3 文件） |
| `strip_candidates` / `OwnerEntry` | 异常 | 三符号零命中：`strip_candidates`、`StrippedCandidate`、`OwnerEntry.stem`（以及 `GENERATED_MARKER` / `GENERATED_EXTENSIONS` 两常量）；`OwnerEntry` 字段恰 `fqn` / `prefix` | 源码锚 |
| `normalize` / `prefix_matches` / `module_roots` / `contains_count` | 边界 | 逐字保留回归锚：`normalize` 的 `\` → `/` 与剥 `./` / 去尾 `/` 三形态；`prefix_matches` 的「`prefix + "/"` 边界」；`module_roots` 的字典序去重；`contains_count` 计数口径 | 列表迭代（既有语料） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 元素表 | 真实 `ArchiElement` 字面量（结构体构造即判据输入），不替身 | 全部用例 |
| `api::paths::{generated_rel, generated_kind, language_of}` | **真实调用**（落点派生单点，替身会造出第二份命名规则） | 入口索引用例 |
| 文件系统 | 不涉及——`owner_of` 纯内存、零 IO | 全批用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs

#### 待测功能

- `scan()`：不再产出 `findings`——`ScanOutcome.findings` 字段删除，`drift::check` 的逐条分桶循环同批删除（D-8）
- `ambiguousOwner` 零成因特判：同根 / 同入口由装载期停摆拦下，扫描面不构造该形态
- `ScanOutcome`：`report` / `edges` 不变，`unmatchedFiles[]` 逐文件留痕保留（事实投影不聚合）
- 归属匹配收敛：`Owner` 两态 + `FileTreeMark` 四值夹具随动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `scan` | 正常 | 零命中模型 + 3 个无主文件 ⇒ `outcome.findings` 字段零命中（编译期红即证）；`unmatched_files` 仍 3 条逐文件 | 列表迭代（3 文件） |
| `ScanOutcome` | 边界 | 形状锚：字段恰 `report` / `edges` / `unmatched_files`（`findings` 已删）；`report` 五列与 `edges` 三列语义不变 | 源码锚 |
| `scan` | 正常 | 归属正常语料（`matched[]` / `edges` / `scanned_files` / `excluded`）逐值不变（本变更只删通道，不改事实面） | 回归锚 |
| `scan` | 边界 | 空仓 / 全排除 ⇒ `report` 空、`unmatched_files` 空、零 panic | 空容器 |
| `scan`（`ambiguousOwner` 零成因特判） | 异常 | 源码锚：本文件 `ambiguous` / `AmbiguousOwner` / `FileTreeMark::Ambiguous` 零命中；`Owner` 匹配只剩 `Element` / `None` 两臂 | 源码锚 |
| `scan` | 边界 | 同根形态改判：模型含两元素同根 ⇒ 扫描不构造该形态（用例改判「装载期停摆」为前置，扫描面对健康模型取数） | 单用例 |
| `scan` | 正常 | 取消信号：既有 `CancelFlag` 置位用例逐字保留（本变更零改动） | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件（源文件 / 模型） | 真实 `TempDir` + 真实 gitignore 感知遍历，不替身 | 全部用例 |
| `OwnerIndex` / 两套解析器 | **真实组合**（归属判定即被测语义） | 匹配用例 |
| 取消信号 | 真实 `foundation::cancel::CancelFlag` 原子，不替身 | 取消用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs

#### 待测功能

- `extract()`：取根改经 `paths::main_root`（命名 / 取数规则零改动）
- `reexport_ok()`：`Owner::Ambiguous(_)` 臂随 `Owner` 两值删除（`Owner::None` 仍拒绝，同元素约束判据不变）
- 闭包同元素约束四值 → **三值**（本子树 / 他元素 / 无主），注释面去 `Owner::Ambiguous`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `extract` | 正常 | 取数规则零改动：同一源文件在改造前后的符号集逐值相等（`pub fn` / `pub struct` / 重导出三类各一） | 列表迭代（3 形态） |
| `extract` | 边界 | 取根经 `main_root`：多 `path` 元素的 `crate::<末段>` 透传命名与单 `path` 元素逐值相同 | 单用例 |
| `reexport_ok` | 正常 | 三值逐臂：本子树（`Element{fqn}` 且同元素）⇒ 接受；他元素 ⇒ 拒绝；`Owner::None` ⇒ 拒绝（同元素约束不变） | 枚举迭代（3 值） |
| `reexport_ok` | 异常 | `Owner::Ambiguous` 零命中（匹配臂 / 注释 / 断言面三处）；出现该臂即编译期红 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 源文件文本 | 真实字符串入参（`extract(element, file, source)` 纯函数），不读盘 | 全部用例 |
| `api::paths::main_root` / `OwnerIndex` | **真实调用**，不 mock | 取根与归属用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/tree_test.rs

#### 待测功能

- `mark_of()`：删 `FileTreeMark::Ambiguous` 两条分支——模块根表命中 ≥ 2 FQN 的行改**不可达守卫**（`debug_assert_eq!(owned.len(), 1)`，退化 `None`，MUST NOT 任选其一）；`owner_of` 只余 `Element` / `None` 两臂
- `file_tree()`：同根 / 同入口模型 ⇒ 返回结构诊断（`duplicatePath`）而非标记值（`graph.diagnostics` 前置拦下）
- `.i` 归属随入口索引自动命中（生成物节点不再走候选剥离）
- `FileTreeMark::ALL` 四值；`contains` 去重口径逐字保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `mark_of` | 正常 | 四值逐值：模块根恰 1 FQN ⇒ `ElementRoot`；根之下 ⇒ `Member`；后代含根 ⇒ `ContainsElements`；其余 ⇒ `None` | 枚举迭代（4 值） |
| `mark_of` | 正常 | `.i.rs` 节点归属 ⇒ `Member` + 入口元素的 FQN（`owners` 恰 1） | 单用例 |
| `mark_of` | 边界 | 不可达守卫：模块根表命中 ≥ 2 FQN 的构造被 `file_tree` 前置拦下；守卫退化 `None` 而非任选（本用例以源码锚 + 退化路径断言两路钉住） | 源码锚 + 单用例 |
| `file_tree` | 异常 | 同根模型（两元素同 `path`）⇒ 返回结构诊断停摆（文案含「重复的根」），零标记值输出 | 单用例 |
| `file_tree` | 异常 | 同入口模型（两元素同 `entry`）⇒ 返回结构诊断停摆（文案含「重复的入口」） | 单用例 |
| `file_tree` | 边界 | 既有 `ambiguous` 语料三处改判后其余断言（`contains` 去重、`exists` 判据、节点集）逐条保留 | 回归锚 |
| `file_tree` | 边界 | `FileTreeMark::ALL` 四值；源码零 `Ambiguous` 分支、零「词表五值」注释 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 模型 / 源文件 | 真实 `TempDir` + 真实 `parse` + 真实 `OwnerIndex`（既有装置） | 全部用例 |
| `mark_of` 的入参 | 真实 `module_roots()` / `OwnerIndex`（表即判据来源），不替身 | 四值用例 |
| 源码文本 | `include_str!`（守卫锚） | 不可达守卫 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs

#### 待测功能

- `check()`：并列段由两步扩为三步 `ⓐ schemaMissing / apiUnexpected` → `ⓑ docMissing` → `ⓒ apiEntryMissing`，三步各报一条、互不短路（D-7）
- `api = none` 豁免删除：`apiUnexpected` 之后不再 `continue` 掉并列段——`api = none` 元素在 `entry` 未声明时同样产 `apiEntryMissing`
- `apiEntryMissing` 三态读数：`Absent(Undeclared)` / `Invalid(_)` ⇒ 恰一条；`Absent(Disabled)` / `Resolved` ⇒ 零条
- 实现段前置 = `api = declared` ∧ schema 在盘（**不读 `entry_state`**）：入口不可用时 `element_symbols` 为空集，`apiMissing` 照判、`apiUndeclared` 自然归零（不特判）
- `entry_missing_message()`：按三态重写（`Undeclared` 去掉候选措辞、补 `entry = "none"` 出口；`Invalid` 复用两值理由）
- `entry_problem_reason()`：恰两臂（`Malformed` / `NotOnDisk`），`OutsidePath` / `Duplicated` 零臂
- `crate_root()`：改经 `paths::main_root`
- 越界 / 重复：检查期不可达（零文案分叉，本文件零对应变体）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `check`（并列段 ⓒ） | 正常 | `api = declared` + schema 不在盘 + `doc` 不在盘 + `entry` 未声明 ⇒ 恰 3 条：`schemaMissing` / `docMissing` / `apiEntryMissing`（入口债不被实现段 ① 短路遮蔽） | 单用例 |
| `check`（并列段 ⓒ） | 正常 | `api = declared` + schema 在盘 + `entry` 未声明 ⇒ 1 条 `apiEntryMissing` + `apiMissing` 点名全部声明 op（实现段照判，两条不同对象可同报） | 单用例 |
| `check`（`api = none`） | 正常 | `api = none` + schema 不在盘 + `entry` 未声明 ⇒ 恰 2 条：`docMissing` + `apiEntryMissing`（`continue` 已删） | 单用例 |
| `check`（`api = none`） | 正常 | 同元素改 `entry = "none"` ⇒ 零 finding（`Absent(Disabled)` 不产条，AC-12 的行为面） | 单用例 |
| `check`（三态读数） | 正常 | 三态逐态：`Resolved` ⇒ 零 `apiEntryMissing`；`Invalid(Malformed)` / `Invalid(NotOnDisk)` ⇒ 各一条且文案为两值理由；`Absent(Undeclared)` ⇒ 一条且文案含「设计阶段」与 `entry = "none"` 出口 | 枚举迭代（4 形态） |
| `check`（实现段） | 边界 | 前置不读 `entry_state`：`entry` 不可用 + schema 在盘 + 接口声明 2 op ⇒ 仍产 `apiMissing`（不是 `apiEntryMissing` 一枝独大）；`apiUndeclared` 因导出集为空而零条（非特判） | 组合（2 判据） |
| `check`（实现段） | 边界 | 单支首错保留：`apiMissing` / `apiSignatureMismatch` / `apiConstructorDeclared` / `apiUndeclared` 四臂各一夹具 ⇒ 每元素至多一条实现段 finding | 列表迭代（4 臂） |
| `check`（越界 / 重复） | 异常 | 检查期不可达：`EntryProblem` 恰两值，`OutsidePath` / `Duplicated` 在本文件零匹配臂、零文案；入口越界 / 重复模型的停摆由装载期断言（本文件不构造该夹具） | 源码锚 + 枚举断言 |
| `entry_missing_message` | 边界 | 文案三态：`Undeclared` 零「约定候选 / 补约定入口」措辞、含「未声明 `entry`」与 `entry = "none"`；`Invalid(Malformed)` 文案含形态理由 | 列表迭代（2 形态） |
| `entry_problem_reason` | 边界 | 恰两臂：`Malformed` / `NotOnDisk` 各产一条非空文案且两文案不等；`OutsidePath` / `Duplicated` 零臂（源码锚 + 枚举断言） | 枚举迭代（2 值） |
| `crate_root` | 边界 | 跨 crate 诊断（`apiNestedCrossCrate`）结果与改造前逐值相同（取根改经 `main_root`，判据不动）；多 `path` 元素取首条 | 列表迭代（2 形态） |
| `check` | 正常 | 既有十一判据语料逐条保留（除本变更声明的换面）：`apiUnexpected` / `apiShadowing` / `apiRefMissing` 等断言零改动 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 / schema / 源文件） | 真实 `TempDir` + 真实 `parse` + 真实取数（既有装置），不替身 | 全部用例 |
| `paths::entry_state` | **真实调用**（三态映射即被测语义）；「未声明 / `"none"` / 有值」由落盘与 `entry` 值构造，不用替身 | 三态读数用例 |
| `drift::fact::ElementFacts` | 真实构造（既有 helper），不替身——档位判定读它 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/render_test.rs

#### 待测功能

- `workspace_render()`：删根唯一闸与 `root_conflict_message`——装配序回到 `elements_of → load_contracts → render_all`
- `ApiError::Element` 的唯一来源 = `elements_of` 的结构诊断（同根 / 同入口模型在 `graph.diagnostics` 非空时已 fail-closed，R13）
- 既有「`Err(ApiError::Element)` + 文案含元素根重复」用例改写（该成因已不可达）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `workspace_render` | 正常 | 健康模型 + 在盘 `src/lib.rs` ⇒ `Ok`，生成物清单与改造前逐值相同（4 份 `.i.rs` 落点不变） | 单用例 |
| `workspace_render` | 异常 | 同根模型 ⇒ `Err(ApiError::Element)`，文案由**结构诊断**装配（含 `duplicatePath` 词与双方 FQN），零写盘（前后字节与 `mtime` 快照相等） | 快照对拍 |
| `workspace_render` | 异常 | 同入口模型 ⇒ 同判（停摆在装载期，闸已删但错误面不减） | 单用例 |
| `workspace_render` | 边界 | 源码锚：`duplicate_root` 在本文件零调用、`root_conflict_message` 零定义；装配序三函数调用依次出现且 `load_contracts` 早于 `render_all` | 源码锚 |
| `workspace_render` | 边界 | 单元素多 `path`（5 条）⇒ `Ok`（既有前沿口径用例逐字保留） | 列表迭代（5 条） |
| `workspace_render` | 边界 | 既有「坏 schema 零写盘」「超大语料」「零 spawn 自证」三例逐字保留（闸删除不改渲染） | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 | 真实 `TempDir` + 真实 `std::fs`，不替身 | 全部用例 |
| `elements_of` / `load_contracts` / `render_all` | **真实组合**——装配序即被测语义 | 全部用例 |
| 系统时钟（`mtime`） | 真实读取，不 mock | 零写盘快照 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs

#### 待测功能

- `render_all()`：只产两类生成物（`.i.rs` / `.i.ts`），`INDEX` 分支删除；`generated_kind(...)?` 为 `None` 的元素跳过
- 索引面符号删除：`index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` 零命中
- `def_shape()`：可见性 `private` → `pub(crate)`（消费者移到 `dto::interface_asset`），内容不动
- `entry_problem_reason()`：恰两臂
- `bootstrap()`：失败文案去候选（`Absent(Undeclared)` / `Absent(Disabled)` / `Invalid` 三态各一句）
- `module_refs()` / `element_symbols()`：入口调用去 `elements` 形参，取根经 `main_root`
- 模块 doc：「三类生成物 / 索引装配」换面

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `render_all` | 正常 | 两元素（Rust + TS 入口）⇒ 恰 2 个 `GeneratedFile`，路径为 `<entry 目录>/<entry 主干>.i.<ext>`；清单里 `INDEX.toml` 零命中 | 列表迭代（2 形态） |
| `render_all` | 边界 | `Language::Unknown` 入口 ⇒ 该元素零产出（`generated_kind` 返回 `None`，不猜 Rust）；`entry = "none"` / 未声明 ⇒ 零产出且不报错 | 列表迭代（3 空产出形态） |
| `render_all` | 边界 | 既有 `bootstrap` 双草稿用例逐字保留（`link` / `check` 两动作入口不变） | 回归锚 |
| `index_entries` / `categories_of` / `generated_path_of` / `MAX_API_WALK_DEPTH` | 异常 | 四符号零命中（定义 / 调用 / 注释三处）；`api/paths.rs` 的 `index_path` / `INDEX_FILE_NAME` 同批零命中 | 源码锚（2 文件） |
| `def_shape` | 正常 | 可见性 `pub(crate)`、六形态逐值（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`）与改造前逐字相同 | 枚举迭代（6 形态） |
| `entry_problem_reason` | 边界 | 恰两臂（`Malformed` / `NotOnDisk`）；两文案非空且互不相等；`OutsidePath` / `Duplicated` 零臂 | 枚举迭代（2 值） |
| `bootstrap` | 异常 | 三态失败文案：`Undeclared` ⇒ 「未声明 `entry`」；`Disabled` ⇒ 「`entry = "none"`（明说无入口）」；`Invalid` ⇒ 两值理由；三句均零「约定候选」措辞 | 列表迭代（3 态） |
| `module_refs` / `element_symbols` | 边界 | 去参机械随动：两函数调用点零 `&elements` 实参；透传命名（`crate::<末段>`）结果与改造前逐值相同 | 源码锚 + 单用例 |
| `api/mod.rs`（模块 doc） | 边界 | 源码锚：模块 doc 只述两类生成物，「索引装配」段落零命中 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 / 契约 | 真实 `TempDir` + 真实 schema 文件 | 全部用例 |
| `api::paths::{generated_path, generated_kind}` | **真实调用**（落点单点） | 生成物用例 |
| 源码文本 | `include_str!`（`api/mod.rs` 切片） | 可见性与模块 doc 锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs

#### 待测功能

- `verify_defs()` / `verify_degraded_marks()`：「收集 + 校验」折成单趟递归，`pointer` 文案与四值词表（`DEGRADED_KINDS`）逐字保留，`x-common.degraded` 锚点与区间不变（D-9）
- `ApiFormStatus` / `IndexEntry` / `build_index` / `comment_block` / `degraded_marks` / `collect_degraded`：删除（零命中）
- `toml_edit` 导入删除（crate 依赖零改动，`edit/**` 仍用它）
- 保留项回归：`is_closed_enum` / `union_choices` / `short_digest` / `ApiMeta` / `meta()` 语义不动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `verify_degraded_marks` | 正常 | 四值词表逐值合法（含深嵌套 `$defs` 内一层）⇒ `Ok`，零 panic | 枚举迭代（4 值） |
| `verify_degraded_marks` | 异常 | 词外值（`"partial"` / `""` / 大小写变体）⇒ `Err`，文案 pointer 逐字含条目路径与四值清单（与改造前同句） | 列表迭代（3 非法值） |
| `verify_degraded_marks` | 边界 | 区间锚：非 `$defs` 区段的 `x-common.degraded` 不参与校验；`$defs` 内任意深度参与；缺失 `x-common` 合法 | 列表迭代（3 区间形态） |
| `verify_defs` | 正常 | 既有 `$defs` 结构校验语料逐条保留（名称 / `$ref` / 形状三类断言零改动） | 回归锚 |
| `build_index` / `IndexEntry` / `ApiFormStatus` / `comment_block` / `degraded_marks` / `collect_degraded` | 异常 | 六符号零命中（定义 / 调用 / 测试三处）；`toml_edit` 在本文件零 `use`，`core/archi/Cargo.toml` 逐字不变 | 源码锚（2 文件） |
| `meta()` / `ApiMeta` / `is_closed_enum` / `union_choices` / `short_digest` | 正常 | 保留项逐条回归：签名与返回值形状不变，`short_digest` 仍被 `emit` 消费 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 接口 JSON | 真实 `serde_json::Value` 夹具（既有），不替身 | 全部用例 |
| 文件系统 | 真实 `TempDir`（既有），不替身 | 读失败分支 |
| 源码文本 | `include_str!`（schema.rs / `Cargo.toml` 切片） | 零命中锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/diff_test.rs

#### 待测功能

- `generated_files_on_disk()`：`walk_source_files` 逐项按 `paths::is_generated_file_name(file_name)` 过滤（任意深度、gitignore 感知、零索引根）
- `compare()`：三列（`mismatched` / `orphaned` / `missing`）语义不变，孤儿面换根
- `api_dir_artifacts()` / `collect_artifacts()`：删除（零命中）
- 应生成集口径：两类生成物（冷启动 `missing` 空集）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `generated_files_on_disk` | 正常 | 三类落盘各一（`a.i.rs`、`b.i.ts`、深目录 `x/y/c.i.rs`）⇒ 全部入集且路径为 repo 相对 `/` 分隔 | 列表迭代（3 形态） |
| `generated_files_on_disk` | 边界 | 遗留扩展名（`d.i.tsx` / `e.i.js` / `f.i.jsx`）仍被枚举（命名判据五扩展名，与落点派生刻意不对称） | 枚举迭代（3 遗留） |
| `generated_files_on_disk` | 异常 | 非生成物零入集（`a.rs` / `a.i` / `.i.rs` / `graph/INDEX.toml` / `INDEX.toml`）；`gitignore` 命中的 `.i.rs` 不入集 | 列表迭代（5 形态） |
| `compare` | 正常 | 三列各一：盘上多一份（`orphaned`）、应生成缺一份（`missing`）、内容不同（`mismatched`）⇒ 三列各 1 条，三列语义与改造前逐值相同 | 列表迭代（3 列） |
| `compare` | 边界 | 冷启动（零模型 / 零 schema / 零生成物）⇒ 三列全空（应生成集为空 ⇒ `missing` 空集是正确读数） | 空容器 |
| `compare` | 异常 | `graph/INDEX.toml` 落盘（旧索引残留）⇒ 三列零命中（候选出命名判据射程；旧索引不再有枚举根） | 单用例 |
| `api_dir_artifacts` / `collect_artifacts` | 异常 | 两符号零命中；`INDEX_FILE_NAME` 在本文件零引用 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 | 真实 `TempDir` + 真实 gitignore 感知遍历，不替身 | 全部用例 |
| `api::render_all` | 真实调用（应生成集来源单点） | 三列用例 |
| `is_generated_file_name` | **真实调用**（命名判据单点） | 命名用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs

> `api/emit/**` 的**产品代码**零改动（proposal「不要修改」列）；本段只承载 `ElementKind` 金色片段随词汇三值化的必然改写（AC-6 的执行面）。

#### 待测功能

- `render_types()` 的 `ElementKind` 金色语料：`oneOf` 四分支 → **三分支**（`package` / `module` / `composite`），与 `dto.rs::ElementKind` 段落逐字相同

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `render_types`（`ElementKind`） | 正常 | 三 `const` 分支 ⇒ 生成段与 `dto.rs::ElementKind` 段逐字相同（含 `#[serde(rename_all = "lowercase")]` 与三变体 doc） | 单用例 |
| `render_types`（`ElementKind`） | 异常 | 语料仍留 `domain` 分支 ⇒ 与 dto 段落不等即红（防「改了 dto 忘改金色」） | 单用例 |
| `render_types`（零 `default`） | 边界 | 三分支均无 `default`（`default` 缺席即不推，既有 D-2 口径逐字保留） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 接口 JSON 语料 | 用例内内联字符串（既有形态），不读盘 | 全部用例 |
| `dto.rs` 源码 | `include_str!` 切片（既有 `DTO_SOURCE` 装置） | 逐字对拍 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs

#### 待测功能

- `check()`：新增 `path_range_entries`（I5 / I6）产出，结果按 FQN / 元素对字典序并入 `warnings`；`pathRules.disabled` 命中即不产出（归属与 `matched[]` 零变化）
- `path_range_entries()`（私有，纯字符串、零读盘）：同级两两 `ranges_overlap` ⇒ `siblingOverlap`（`from` / `to` 双方、`occurrences` 两条范围串、`line = 0`）；沿 FQN 段链上溯第一个 `path` 非空祖先，`!ranges_strictly_held` ⇒ `ancestorContainment`（`from` 子、`to` 祖先）
- `noPath`：只对 `package` / `module`（`composite` 空 `path` 是其标准形态）
- `collect_assets()`：四类 → 三类（模型 / 文档 / schema），删索引拼路径一段（含 `outcome.findings` 分桶循环同批删除）
- `assets_hash()`：覆盖面三类（索引退出）
- `ambiguousOwner` 零命中；`derive_status()` / `passed()` 五值三合取零改动（回归锚）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `path_range_entries`（I5） | 正常 | 同级两元素 `path` 互相包含（`a/` 与 `a/b/`）⇒ 恰 1 条 `siblingOverlap`；`from` / `to` 为双方 FQN、`occurrences` 两条范围串、`line = 0`、`specifier = None`、`type_only = false` | 单用例 |
| `path_range_entries`（I5） | 正常 | 反例：同级两元素 `path` 互不相交（`a/` 与 `b/`）⇒ 零条；文件型根与同目录文件（`a/lib.rs` 与 `a/token.rs`）⇒ 零条 | 列表迭代（2 反例） |
| `path_range_entries`（I6） | 正常 | 子元素 `path` 脱出最近持 `path` 祖先（祖先 `a/`、子 `b/`）⇒ 恰 1 条 `ancestorContainment`（`from` 子、`to` 祖先） | 单用例 |
| `path_range_entries`（I6） | 正常 | 反例：子严格落在祖先内（`a/b/` ⊂ `a/`）；子与祖先范围相等 ⇒ 零条（相等不算严格持有） | 列表迭代（2 反例） |
| `path_range_entries`（I6） | 边界 | 最近持 `path` 祖先的选取：三段链 `A`（无 `path`）→ `A.B`（有 `path`）→ `A.B.C` ⇒ 与 `A.B` 比对（跳过无 `path` 的 `A`）；无任何持 `path` 祖先 ⇒ 零条 | 列表迭代（2 链） |
| `path_range_entries` | 边界 | 静默形态：`path` 为空元素、非法 `path` 条目、`composite` 空 `path` ⇒ 零条且不 panic；输出按 FQN 字典序确定（同一模型两次调用逐值相等） | 列表迭代（3 形态 + 确定性对拍） |
| `path_range_entries` | 边界 | 超长 `path`（>1000 字符）与特殊字符（`\n` / emoji）⇒ 可比较、零 panic、`occurrences` 原样承载 | 超长串 / 特殊字符 |
| `check`（`pathRules`） | 正常 | 配置 `pathRules.disabled = [{ rule: "siblingOverlap", reason: "迁移期" }]` ⇒ 该判据零 warn；`matched[]` / `unmatchedFiles[]` / 归属逐字段与未配置时相等（`off` 只关报告、不改判定） | 单用例 |
| `check`（`pathRules`） | 边界 | 两规则同时 disabled ⇒ 两判据皆零条；只关 `ancestorContainment` ⇒ `siblingOverlap` 仍出线 | 列表迭代（2 组合） |
| `check`（`noPath`） | 边界 | 三 kind 逐值：`package` / `module` 空 `path` ⇒ 各一条 `noPath`；`composite` 空 `path` ⇒ 零条（`domain` 退役零行为变化） | 枚举迭代（3 值） |
| `check`（`ambiguousOwner`） | 异常 | 零命中：`ArchiDriftKind::AmbiguousOwner` 在本文件零引用；`outcome.findings` 字段与逐条分桶循环零命中（D-8） | 源码锚 |
| `collect_assets` / `assets_hash` | 正常 | 三类资产全落盘 ⇒ 清单 3 条；增删任一类 ⇒ 哈希变；`graph/INDEX.toml` 落盘 ⇒ 不参与哈希（覆盖面三类） | 列表迭代（3 类 + 1 反向） |
| `derive_status` / `passed` | 正常 | 五值推导序与三合取逐条保留：`warnings` 非空 + `errors` 空 ⇒ `status = warnings` / `passed == true`（新增 warn 不抬 `passed`，`clean` 在本仓不可达） | 枚举迭代（5 值） |
| `check`（模块 doc） | 边界 | 源码锚：P1 / P2 两段的判据清单换面——`siblingOverlap` / `ancestorContainment` 在 P2（`ImplementationUndeclared`）行、`ambiguousOwner` 零命中 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 / 源文件 / 配置） | 真实 `TempDir` + 真实 `dto::graph_view` + 真实扫描（既有装置），不替身 | 全部用例 |
| `config::load_config` | **真实调用**（`pathRules` 解析与被测开关语义同源） | 开关用例 |
| 系统时钟 / 摘要 | 真实调用（`time` / `sha2`），只断言形态与变化性 | 报告与哈希用例 |
| `paths::ranges_*` 原语 | **真实调用**（范围判据单点） | I5 / I6 用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs

#### 待测功能

- `load_config()`：`CheckConfig` 两键 → 三键（`ignore` / `exclude` / `path_rules`）
- `PathRules` / `PathRule`：新增公开类型（`{ disabled: Vec<PathRule> }`；`{ rule: ArchiDriftKind, reason: String }`，`rule` 只收 `SiblingOverlap` / `AncestorContainment`）
- `RawConfig` 增 `pathRules`，`deny_unknown_fields` 保留；非法 `rule` / 缺或空白 `reason` / 未知键 ⇒ `Err` 并列合法值
- 缺省 `disabled = []`（全开）；命名经 `archi::drift::config`（**不是** crate 根再导出）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `load_config` | 正常 | 第三键解析：`pathRules.disabled` 一条合法（`siblingOverlap` + 非空 reason）⇒ `Ok`，`path_rules.disabled` 逐值相等（reason 已 trim） | 单用例 |
| `load_config` | 正常 | 两规则同时配置 ⇒ 顺序保留、两条皆可读；`ignore` / `exclude` 既有断言逐条不变（两键共存） | 列表迭代（2 条） |
| `load_config` | 边界 | 缺省全开：文件缺失 / `pathRules` 键省略 / `disabled = []` 三形态 ⇒ `disabled` 空表、`Ok` | 列表迭代（3 形态） |
| `load_config` | 异常 | 非法 `rule`（`"noPath"` / `"ambiguousOwner"` / `""` / `"SiblingOverlap"` 大小写变体）⇒ `Err`，文案并列合法二值（`siblingOverlap` / `ancestorContainment`） | 列表迭代（4 非法值） |
| `load_config` | 异常 | 缺 `reason` / `reason` 空白（`""` / `"   "` / `"\n\t"`）⇒ `Err`，文案指明第 N 条 | 列表迭代（3 形态） |
| `load_config` | 异常 | 未知键（`pathRule` 拼错 / `rules` / 第三键内多余字段）⇒ `Err`（`deny_unknown_fields` 保留） | 列表迭代（3 形态） |
| `RawConfig` | 边界 | 形状锚：三键（`ignore` / `exclude` / `path_rules`）且 `deny_unknown_fields` 在案；`pathRules` 缺省即空 `disabled`（减项语义：缺省全开） | 源码锚 |
| `PathRules` / `PathRule` | 正常 | 形状锚：`PathRules` 派生 `Debug / Clone / Default / PartialEq / Eq`，`Default` 为空 `disabled`；`PathRule` 两字段 `rule` / `reason`，零 serde 之外新增键 | 源码锚 |
| `PathRule`（命名面） | 边界 | `archi::drift::config::PathRule` / `PathRules` 两路径可命名（`CheckConfig` 公开字段类型可命名）；`archi::PathRule` / `archi::PathRules` 在 `lib.rs` 零再导出（AC-14 表外零 diff） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 配置文件（进程边界） | 真实 `TempDir` + 真实 `std::fs`（经 `foundation::layout` 定位，本文件零文件名字面量），不替身 | 全部用例 |
| `ArchiDriftKind::as_str` | **真实调用**（合法值清单单点，不造第三套词表） | 非法 rule 用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs

#### 待测功能

- `ArchiDriftKind`：7 → 8（删 `AmbiguousOwner`，末位追加 `SiblingOverlap` / `AncestorContainment`；`ALL` 同序）
- `ArchiDriftKind::as_str()`：八值线格式词（`siblingOverlap` / `ancestorContainment`）
- `drift_severity()`：删 `AmbiguousOwner` 臂、两新值落 P2（`ImplementationUndeclared`）恒 `warn`
- `drift_fix_scope()`：七行 → 八行（两新值 → `Path`）
- `FixScope` / `FixTarget`：仍零 serde、零报告键（回归锚）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiDriftKind::ALL` | 正常 | 恰 8 值、无重复；前六值序与改造前逐位相同（`undeclaredDependency` / `pathNotFound` / `noPath` / `undeclaredApi` / `unfulfilledDeclaration` / `unusedDeclaration`），末两位 `siblingOverlap` / `ancestorContainment` | 列表迭代（8 值） |
| `ArchiDriftKind::ALL` | 异常 | 满员红灯：`ALL.len() == 8` 且与变体数相等；`AmbiguousOwner` 在变体 / `ALL` / `as_str` 三处零命中；词外输入 `"ambiguousOwner"` 反序列化即 `Err` | 枚举 N+1 |
| `drift_severity` | 正常 | 八值 × 两事实逐值对表：两新值恒 `Warn`（与 `element_has_code` 无关）；其余六值与改造前逐值相同 | 枚举迭代（8 × 2） |
| `drift_severity` | 异常 | 源码锚：两新值不与 `Contradiction` 同臂（P2 恒 warn）；档位仍只经 `tier(principle, fact)` 一处派生 | 源码锚 |
| `drift_fix_scope` | 正常 | 八行逐行对表：`pathNotFound` / `noPath` / `siblingOverlap` / `ancestorContainment` → `Path`；其余四行与改造前相同（长度即红灯） | 枚举迭代（8 行） |
| `drift_fix_scope` | 异常 | `match` 穷尽：函数体零 `_ =>` 兜底臂（新增 kind 即编译期红） | 源码锚 |
| `FixScope` / `FixTarget` | 边界 | 零线面四处：类型零 `Serialize` / `Deserialize` / `specta::Type`；词不入报告 JSON；`src/types/generated/**` 无对应键 | 源码锚 + 序列化往返 |
| `as_str`（`ArchiDriftKind`） | 边界 | 八词两两不等、camelCase 形态（首字符小写、零分隔符）、与 serde 线形逐值一致 | 列表迭代（8 值） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 序列化器 | 真实 `serde_json`，不替身 | 零线面与线形对拍 |
| `element_has_code` 事实 | 布尔入参逐值入表，不构造上下文 | 档位用例 |
| 源码文本 | `include_str!`（`drift/report.rs` / `lib.rs` 切片） | 穷尽性与零线面锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/warnings_test.rs

#### 待测功能

- `upsert_warnings()`：第 6 条 `kind` 由 `ambiguousOwner` 改为 `DiagnosticKind::DuplicatePath.as_str()`，条件由「同根」扩到「同根 ∨ 同入口」（R4 / R12：写面 `warn` 与装载期停摆的档位分叉保留）
- `path_induced`：`changed` 集合纳 `entry`（写 `entry` 也触发路径类判据）
- 降噪不变式：非路径字段（`summary` / `metadata` / `doc` / `api`）零条；多 `path` 元素自身不误报；`created` 视为全字段
- `delete_warnings()`：零判据（回归锚）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `upsert_warnings`（第 6 条·同根） | 正常 | 写后视图两元素同归一 `path`（`changed` 含 `path`）⇒ 恰 1 条，`kind == "duplicatePath"`、`severity == "warn"`，message 点名双方 FQN + 归一根 + 处置出口 | 单用例 |
| `upsert_warnings`（第 6 条·同入口） | 正常 | 写后视图两元素同 `entry` 值（`changed` 含 `entry`）⇒ 恰 1 条 `duplicatePath`，message 为「重复的入口」口径（与同根句可分） | 单用例 |
| `upsert_warnings`（第 6 条） | 正常 | 三方同根 ⇒ 仍恰 1 条（按冲突值一条，不按对端展开）；同根且同入口 ⇒ 两条（两对象各一） | 列表迭代（3 元素 × 2 判据） |
| `upsert_warnings` | 边界 | 零冲突模型 ⇒ 零条；只改 `summary` / `metadata` / `doc` / `api`（`changed` 不含 `path` / `entry` / `kind`）⇒ 零条 | 列表迭代（4 字段） |
| `upsert_warnings` | 边界 | `entry = "none"` 与未声明两形态不触发入口冲突（投影跳过）；本元素自身多条 `path` 重复 ⇒ 零条 | 列表迭代（3 形态） |
| `upsert_warnings` | 边界 | 写后视图双向：旧 `path` 无冲突 / 新 `path` 有冲突 ⇒ 报；旧有冲突 / 新已改开 ⇒ 不报 | 组合链路（2 方向） |
| `upsert_warnings` | 边界 | `created = true`（视为全字段）⇒ 两判据仍各产一条（不被 `created` 降噪吞掉） | 布尔组合（2 值） |
| `upsert_warnings` | 异常 | 超长 `path` / `entry`（>1000 字符）与特殊字符（`\n` / emoji）⇒ message 可装配、零 panic | 超长串 / 特殊字符 |
| `upsert_warnings` | 异常 | 源码锚：`kind` 取 `DiagnosticKind::DuplicatePath.as_str()`（零第三份字面量）；message 零 `entry_problem_reason` 复用（R12：写面第二人称 / 装载期第三人称各自单点） | 源码锚 |
| `delete_warnings` | 正常 | `delete` 动作零第 6 条判据（删掉一侧即解法）；既有孤儿接口一条的断言逐字保留 | 回归锚 |
| `path_induced` | 边界 | 归因集合锚：`created` 为真或 `changed` 含 `path` / `kind` / **`entry`** 时进入路径类判据；`summary` / `metadata` / `doc` / `api` 四字段不进入（第 6 条不被非路径字段诱发） | 列表迭代（7 字段） |
| `upsert_warnings`（既有五条） | 正常 | 前五条判据的 `kind` / `severity` 与触发条件逐字保留：`noPath`、`pathNotFound`（逐缺席项一条）、`docMissing`、`apiUnexpected`、删除后孤儿接口 | 列表迭代（5 判据） |
| `EditWarning` | 边界 | 三字段形状零改动（`kind` / `severity` 为 `&'static str`、`message` 为 `String`）；序列化后条目键集恰三键 | 序列化键集 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 磁盘上的模型 / 契约 / 源文件 | 真实 `TempDir` + 真实 `std::fs`；`Element` 由真实 `TomlParser::parse` 取得，不手搓残形 | 全部用例 |
| `Model` 入参 | 真实类型直接构造 / 真实解析结果，不替身 | 第 6 条全部用例 |
| `paths::{duplicate_root, duplicate_entry}` | **真实调用**（写面复用同一判据即被测语义） | 两判据用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs

#### 待测功能

- `plan_element_upsert()` 的 `WriteOutcome.warnings`：第 6 条按 `duplicatePath` 复核（原 `ambiguousOwner` 断言面换词），同根与同入口两形态
- `edit/mod.rs` 产品代码**零 diff**（`load_model` 前置语义不变，结构图诊断仍不进写面前置）
- 夹具机械随动：`kind = "domain"` → `composite`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `plan_element_upsert` | 正常 | 模型含跨元素同根、写回该元素 ⇒ `warnings` 含一条 `kind == "duplicatePath"`；同入口模型 ⇒ 同判 | 列表迭代（2 判据） |
| `plan_element_upsert` | 边界 | 只改 `summary`（`path_induced` 假）⇒ `warnings` 零条（第 6 条不被非路径字段诱发） | 单用例 |
| `plan_element_upsert` | 正常 | 其余 `plan_*` / `apply_*` 与自证链（渲染 → 重解析取计数 → 回填 → 重解析自证 → 回读）逐字保留 | 回归锚 |
| `edit/mod.rs`（零 diff） | 异常 | 源码锚：`edit/mod.rs` 零 `ambiguousOwner` / 零 `DuplicatePath` 字面量、零第二次 `load_model`；结构图诊断不进写面前置 | 源码锚 |
| `edit/mod_test.rs`（夹具） | 边界 | `kind = "domain"` 零命中（改判 `composite`）后既有断言逐条不变 | 全文件随动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件 | 真实 `TempDir` + 真实 `toml_edit` + 真实 `TomlParser` + 真实 `ModelGraph`（既有装置） | 全部用例 |
| 文件哈希 | 真实 `drift::file_hash_of`，不替身 | 既有乐观锁用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/layout_test.rs

#### 待测功能

- 夹具机械随动：`kind = "domain"`（`HEALTHY_HIERARCHY`）→ `composite`；`edit/layout.rs` 产品代码属「不要修改」列，本变更零代码 diff

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `HEALTHY_HIERARCHY` 夹具 | 边界 | 改判 `composite` 后父先于子的分层序断言、一条关系断言逐条不变（写序规范化口径零变化） | 单用例 |
| `edit/layout.rs` | 异常 | 源码锚：产品源码零 diff（`kind` 词表引用只在测试夹具）；`EditErrorKind` 23 值零改动 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 模型文本 | 真实常量夹具 + 真实 `toml_edit` 解析 | 全部用例 |
| 源码文本 | `include_str!` | 零 diff 锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs

> 本节承载 AC-6 的 crate 级词汇封闭性（集成测试，`archi::` 外部路径）与 AC-10 / AC-14 的命名面锚。同一模块根的契约面两操作（`is_fqn` / `is_identifier`）由 `api/paths_test.rs` 段承载，本节不重复。

#### 待测功能

- `ElementKind::ALL`（3）/ `DiagnosticKind::ALL`（11）/ `ArchiDriftKind::ALL`（8）/ `FileTreeMark::ALL`（4）/ `EntryAbsence::ALL`（2）：五组封闭词表的长度与逐位序
- 三面词汇对拍：进程内诊断集 / DTO 投影串 / 枚举全值词表三面相等（`ALL` 与 `as_str` 双向）
- `EntryVia` 零命中；`domain` 在产品源码与知识文本零命中；`Owner` 无 `ALL` / `as_str`（进程内派生态）
- `PathRule` / `PathRules` / `EntryAbsence` 经 `archi::drift::config` / `archi::dto` **可命名**；`lib.rs` 根面零再导出（AC-14 表外零 diff）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ElementKind::ALL` | 正常 | 恰 3 值、`as_str` 三词、serde 线形三面相等；`ALL` 与串联常量同序 | 枚举迭代（3 值） |
| `DiagnosticKind::ALL` | 正常 | 恰 11 值、末两位 `entryOutsidePath` / `duplicatePath`；三面相等且去重后长度不变 | 枚举迭代（11 值） |
| `ArchiDriftKind::ALL` | 正常 | 恰 8 值、`archi::ArchiDriftKind::ALL.len() == 8`、crate 根再导出面同源 | 枚举迭代（8 值） |
| `FileTreeMark::ALL` | 正常 | 恰 4 值、`ambiguous` 零命中（变体 / 词 / 语料三处） | 枚举迭代（4 值） |
| `EntryAbsence::ALL` | 正常 | 恰 2 值、`undeclared` / `disabled` 双向对拍；`EntryVia` 零命中 | 枚举迭代（2 值） |
| 五组词表 | 异常 | 长度即红灯：任一 `ALL` 长度与枚举变体数不等、或出现退役词（`domain` / `ambiguousOwner` / `ambiguous` / `convention` / `explicit`）⇒ 集合断言红 | 集合断言 ×5 |
| `Owner`（进程内派生态） | 异常 | `Owner::ALL` / `Owner::as_str` / `Owner::Ambiguous` 在全仓零命中；`strip_candidates` / `StrippedCandidate` / `OwnerEntry.stem` 三符号零命中（MUST NOT 为断言新增常量） | 源码锚 |
| `domain` 零命中 | 异常 | 产品源码扫描（`core/archi/src/**` 非测试文件 + `infra/agent/src/archi-knowledge.md`）逐文件零 `"domain"` 词形；`kind = "domain"` 在测试夹具同样零命中（机械随动完成的自证） | 源码锚（全量扫描） |
| `PathRule` / `PathRules` / `EntryAbsence` 命名面 | 边界 | 经 `archi::drift::config::{PathRule, PathRules}` 与 `archi::dto::EntryAbsence` 可命名且与定义同型（`CheckConfig` 公开字段可命名） | 单用例 |
| `lib.rs`（零 diff） | 边界 | 源码锚：`archi::PathRule` / `archi::PathRules` / `archi::EntryAbsence` 三个根面再导出零命中；`lib.rs` 与基线逐字节相等（表外回退完成的证据） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 临时工作区 | 真实 `std::env::temp_dir()` + `TempDir` RAII + 真实 `std::fs`（crate 无 dev-dependency，沿用既有），不替身 | 三面对拍语料 |
| `serde_json` | 真实序列化 / 反序列化 | 线形与往返 |
| `parse` / `ModelGraph` / `dto::*` | **真实组合**（三面同源即被测语义） | 词汇对拍 |
| 源码文本 | `include_str!` 取真实字节（`dto.rs` / `drift/report.rs` / `lib.rs` / `archi-knowledge.md`），不另存副本 | 零命中与命名面锚 |

### packages/desktop/src-tauri/crates/core/foundation/ -> packages/desktop/src-tauri/crates/core/foundation/src/layout/mod_test.rs

#### 待测功能

- `is_archi_rel_path()`：契约面操作——相对路径形态判据
- `archi_rel_dir()`：契约面操作——架构域相对目录派生（本变更零函数改动，doc 去「契约索引落点」措辞）
- `archi_models_rel_dir()`：契约面操作——契约资产相对目录
- `archi_graph_rel_dir()`：契约面操作——图目录相对路径（doc 换面：只住 `model/`）
- `archi_graph_model_rel_dir()`：契约面操作——模型声明相对路径
- `workspace_identity_segment()`：契约面操作——工作区身份段派生
- `is_pruned_dir_name()`：契约面操作——剪枝目录名判据
- `is_reserved_path()`：契约面操作——保留路径判据
- `is_set()`：契约面操作——配置项「已设」判据
- 新读数组装：`graph/` 一级只住 `model/`（仓内实测：`archi_graph_dir` 的返回值不因 doc 换面而变化）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_rel_dir` | 正常 | 契约面回归锚：`root` 存在 / 不存在两态返回同一相对串；零尾分隔符、`/` 分隔 | 列表迭代（2 态） |
| `archi_models_rel_dir` | 正常 | 契约面回归锚：与 `archi_rel_dir` 拼接后指向 `models/`；「三处在用」措辞改动后返回值逐字不变 | 单用例 |
| `archi_graph_rel_dir` | 正常 | 契约面回归锚：返回 `graph/`（不再是索引定位函数）；两个 `root` 形态逐值相同 | 列表迭代（2 形态） |
| `archi_graph_model_rel_dir` | 正常 | 契约面回归锚：`graph/` + `model/` 两段拼接，零重复分隔符 | 单用例 |
| `is_archi_rel_path` | 正常 | 契约面回归锚：合法相对串 `true`、`/abs` / `C:/x` / `../x` / 空串 `false` | 列表迭代（5 形态） |
| `workspace_identity_segment` | 正常 | 契约面回归锚：两不同 root 段不同、同一 root 稳定；空路径形态零 panic | 列表迭代（3 形态） |
| `is_pruned_dir_name` | 正常 | 契约面回归锚：`target` / `node_modules` 类为 `true`、普通目录名 `false` | 列表迭代（4 形态） |
| `is_reserved_path` | 正常 | 契约面回归锚：保留路径命中 `true`、普通路径 `false`（前缀判据边界） | 列表迭代（4 形态） |
| `is_set` | 正常 | 契约面回归锚：空串 / 纯空白 / 非空三形态逐值 | 列表迭代（3 形态） |
| `archi_graph_dir`（目录树读数） | 边界 | 仓内实测：`.dev-team/architecture/graph/` 一级只住 `model/`（子项集合恰 `{model}`，`INDEX.toml` 零命中） | 仓内实测 |
| `archi_graph_dir` | 异常 | 既有派生断言逐字保留（`changes_root` / `archive_root` / `explores_root` 三棵子树与相对锚定），本变更零函数改动 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 | 真实 `TempDir`（既有 `TempDir` 装置）+ 仓内真实目录读取，不替身 | 全部用例 |
| 布局派生 | 真实函数调用，不 mock（返回值即被测对象） | 九操作回归 |

### packages/desktop/src-tauri/crates/infra/archi/ -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs

#### 待测功能

- `file_stem()`：契约面操作（回归锚）——报告文件名主干派生
- `LocalArchiCheck`：契约面具名类型（回归锚）——门禁执行体载荷形状
- `fix_hint()` / `layer_hit()`：`FIX_HINT` 两段按 `FixTarget::ALL` 固定序切段、按判据落点层取段；`ArchiDriftKind` 八值 / `FixScope` 八行对表自动随动
- 零代码 diff：`infra/archi/src/runner.rs` 无 `ambiguousOwner` / `INDEX` / `domain` 字面量（实现期须说明）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `file_stem` | 正常 | 契约面回归锚：`2026-12-03T04:17:54Z` 形态 ⇒ 主干字符串逐字（`:` / `.` 归一形态不变） | 单用例 |
| `LocalArchiCheck` | 正常 | 契约面回归锚：执行体载荷字段形状与既有断言一致（本变更零形状变化） | 单用例 |
| `fix_hint`（取段） | 正常 | 四态换面：只有 `siblingOverlap`（`warnings[]`、`Path` → 登记层）⇒ 只出登记段；只有 `pathNotFound` ⇒ 只出登记段；只有 `undeclaredDependency` ⇒ 只出拓扑段；混合 ⇒ 两段各一次 | 列表迭代（4 态） |
| `fix_hint`（取段） | 异常 | 取段只按落点层、不按桶：`errors[]` 只含 `apiUnexpected`（`Schema` → 登记层）⇒ 只出登记段；与「`errors` 桶即拓扑段」互斥即红 | 单用例 |
| `layer_hit` | 边界 | 形态化锚：`api_fix_scope(finding.kind).layer()` 与 `drift_fix_scope(entry.kind).layer()` 两处逐条取层；两函数体内零 `is_empty()` 槽位推断 | 源码锚 |
| `runner.rs`（零 diff） | 边界 | 源码锚：`ambiguousOwner` / `INDEX` / `domain` 三词在 `runner.rs` 零命中；`FIX_HINT` 仍是单源常量、两句字面量各恰一处 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 报告载荷 | 真实 `ArchiDriftReport` / `ArchiApiCheck` 构造（既有 helper），不替身 | 取段用例 |
| `drift::report::{drift_fix_scope, api_fix_scope}` | **真实调用**（映射单点） | 取段用例 |
| 源码文本 | `include_str!`（`runner.rs` 切片） | 零 diff 锚 |

### packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs

#### 待测功能

- `knowledge()`：骨架 + 派生段（派生段取 `ElementKind::ALL` / `DiagnosticKind::ALL`，自动随 3 / 11 值）
- 知识文本 `kind` 三值 bullet（与 `ElementKind::ALL` 同序）：`package` / `module` / `composite`
- `path` / `entry` 纪律句在场（`entry` 三态、`entry = "none"`、生成物两类）；`config.json` 三键句
- `INDEX.toml` / `domain` / 「入口三态解析链」零命中
- `archi_knowledge.rs` **零代码变化**（词表注入取 `ALL`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `knowledge`（`kind` 三值） | 正常 | 三值 bullet 逐条在场且顺序与 `ElementKind::ALL` 相同（`package` / `module` / `composite`）；`domain` 零命中 | 枚举迭代（3 值） |
| `knowledge`（纪律句） | 正常 | `path` 覆盖范围句、`entry` 三态句（含 `entry = "none"`）、生成物两类句三处在场 | 列表迭代（3 句） |
| `knowledge`（`config.json`） | 边界 | 三键句在场（`ignore` / `exclude` / `pathRules`）；`INDEX.toml` 与「入口三态解析链」零命中 | 单用例 |
| `knowledge` | 异常 | 旧立场零命中：`stale_stances()` 清单逐条（含「无专用写工具」类）与本次新增的反例（`kind` 四值 / `domain` / 索引） | 列表迭代（既有 4 + 新 3） |
| `knowledge`（体量） | 边界 | 双门限按重测值重冻：骨架 / 全文两锚与新实测逐字节相等，且 ≤ 新门限（MUST NOT 为凑旧锚删纪律句，Q-3） | 快照对拍 |
| `archi_knowledge.rs`（零代码） | 异常 | 源码锚：词表注入取 `ALL`（零手抄值域行）；`entry` / `doc` 不进派生词表 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 知识文本 | `include_str!` 取真实 `archi-knowledge.md` 字节，不另存副本 | 全部用例 |
| `knowledge()` 派生段 | 真实调用（派生逻辑即被测语义） | 体量与段标题用例 |
| 文件系统 | 不涉及（纯文本装配） | 全批用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs

#### 待测功能

- `SCAFFOLD_TEMPLATE`：`kind` 三值（`domain` 零命中）、`entry` 三态注释行、`path` 覆盖范围注释行
- `scaffold_payload()`（执行体 kind 解析缺省）：缺省 `ElementKind::Composite`（原 `Domain`）；值集外 `kind` ⇒ `Err` 并逐值点名 `ElementKind::ALL` 三值，空串 / `null` / 非字符串按省略处置（零静默退化）
- `archi_module` 描述：`resolvedEntry.absence` 两值 + `null` 投影三态、`interface.categories`
- `archi_api` / `archi_generate` 描述与 `remedy`：生成物两类（`INDEX.toml` 零命中）、冷启动三列全空
- `archi_element` 参数面：`kind` 三值、`entry` 三态、`path` 覆盖范围（`composite` 选填）
- 夹具机械随动：`kind = "domain"` → `composite`（含 `element["kind"]` 的投影断言）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `SCAFFOLD_TEMPLATE` | 正常 | 三值 bullet 在场且 `domain` 零命中；`entry` 行含三态与「MUST 在 `path` 范围内」；`path` 行含覆盖范围语义 | 列表迭代（3 句） |
| `scaffold_payload` | 正常 | 省略 `kind` ⇒ 生成的草稿 `kind = "composite"`；显式三值逐值保留 | 枚举迭代（4 输入） |
| `archi_module` | 正常 | `resolvedEntry` 三态：未声明 ⇒ `absence: "undeclared"` + `problem` 非空；`"none"` ⇒ `absence: "disabled"`；有值 ⇒ `path` 非空 + `absence: null` | 枚举迭代（3 态） |
| `archi_module` | 边界 | `interface.categories` 六键在响应中可读（与 `def_shape` 同源）；`present = false` ⇒ 空表 | 列表迭代（2 形态） |
| `archi_api`（`check`） | 正常 | 两类生成物：`artifacts` 四键零 `enabled`，「三类差异」三列措辞保留；冷启动（零模型 / 零 schema）⇒ 三列全空且 `is_error == false`（`INDEX.toml` needle 改写） | 单用例 |
| `archi_api`（`link` / `bootstrap`） | 正常 | 既有双草稿与 `link` 断言逐条保留（生成物两类不改入口契约） | 回归锚 |
| `archi_generate` | 边界 | 产出清单零 `INDEX.toml`；`written` 键形态不变 | 单用例 |
| `archi_element` 参数面 | 边界 | `kind` 枚举三值、`entry` 三态描述、`path` 覆盖范围描述三处在场；`domain` 零命中 | 列表迭代（3 处） |
| 夹具随动 | 边界 | `kind = "composite"` 后既有相关断言（含 `element["kind"]` 投影）逐条改判且语义不变 | 全文件随动 |
| `scaffold_payload`（`kind` 非法） | 异常 | 值集外串逐条 `Err`：`packagex` / 大小写变体 `Domain` ⇒ 错误文案逐值点名 `ElementKind::ALL` 三值（`package` / `module` / `composite`）；`""` / `null` / `42` 按「省略」处置取 `composite`、零静默退化（`domain` 不再被读作合法缺省） | 列表迭代（2 非法 + 3 省略形态） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 / schema / 源文件） | 真实 `tempfile::TempDir`（既有），不替身 | 全部用例 |
| `archi::dto` / `archi::api` | **真实调用**（工具面只装配与转述，零第二份判据） | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs

#### 待测功能

- `mounts()` / `prompt_of()` 的 `archi_api` 描述：「两类生成物」+ 冷启动空集 needle（原「三类」与索引句删除）
- `archi_scaffold` 描述：「kind 省略取 `composite` / 三值」
- `archi_module` 描述：`resolvedEntry.absence` 措辞 + `categories` 句
- `archi_element` 参数描述：三值 / 三态 / 覆盖范围
- `INDEX.toml` / `via` / `domain` 零命中（`stale_stances()` 清单扩充）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_api` 描述 | 正常 | 含「两类生成物」与冷启动「应生成集为空 ⇒ 三列全空是正确读数」两句；`INDEX.toml` 零命中 | 单用例 |
| `archi_scaffold` 描述 | 正常 | 含「省略取 `composite`」与三值；`四值` / `domain` 零命中 | 单用例 |
| `archi_module` 描述 | 正常 | 含 `resolvedEntry` 三态句与 `assets.interface.categories` 句；`via` / `约定默认命中` 零命中 | 列表迭代（2 句） |
| `archi_element` 描述 | 边界 | 三值 / 三态 / 覆盖范围三处措辞在场 | 列表迭代（3 处） |
| `mounts` | 正常 | 十九项 mounts 逐项描述非空、名字唯一且有序（既有断言保留）；四处 archi 工具描述为本次换面点，其余十五项逐字不变 | 列表迭代（19 项） |
| `prompt_of` | 异常 | 词面集合封闭：`INDEX.toml` / `via` / `domain` 三词在整个 prompt 文本零命中（`stale_stances()` 扩充后可批量断言） | 集合断言 |
| registry 既有断言 | 正常 | 十九项名字唯一且有序、tier / exec 归属等既有断言逐条保留（本变更只改描述串） | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 静态常量表 | 真实 `mounts()` 调用（零 IO），不替身 | 全部用例 |
| 源码文本 | `include_str!("mount.rs")`（`stale_stances` 锚） | 零命中锚 |

### packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs

#### 待测功能

- `model_write_lock()` 的模块 doc（C13 / AC-7）：生成物陈述由「索引 `INDEX.toml` / `.i.rs` / `.i.ts`」改为「两类生成物（`.i.rs` / `.i.ts`）」；`INDEX.toml` 在本文件零命中
- 锁面两条 glob、规则序与 fail-closed 判定**逐字不变**（行为零 diff）
- 既有锁面用例的「生成物放行」样本改为 `.i.rs` / `.i.ts`（`graph/INDEX.toml` 从生成物样本移除，不再被当作生成物）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `model_write_lock`（doc 陈述） | 正常 | 源码锚：模块 doc 含「两类生成物（`.i.rs` / `.i.ts`）」；`INDEX.toml` 在整个 `compose.rs` 零命中 | 源码锚 |
| `model_write_lock`（行为） | 正常 | 模型声明目录与契约资产目录（`.schema.json` / `.md`）仍被拒；`.i.rs` / `.i.ts` / `<archi_dir>/config.json` 仍放行（两条 glob、规则序、fail-closed 逐字不变） | 列表迭代（3 拒 + 3 放行） |
| `phase_lock`（分离面） | 边界 | 同轮写 `.i.rs` / `.i.ts` / `config.json` ⇒ 全部放行；同轮写模型目录 ⇒ 拒且取模型串（两串不互换、不拼接） | 组合链路（2 方向） |
| `phase_lock`（样本换面） | 异常 | 既有「生成物放行」样本零 `graph/INDEX.toml`（旧索引不再是生成物样本）；改判后其余断言逐条不变 | 全文件随动 |
| `compose.rs`（零行为） | 边界 | 源码锚：`protect` 规则数仍 2、`SessionProtectRule` 构造点与 `archi_graph_model_rel_dir` / `archi_models_rel_dir` 取路径处逐字不变 | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 保护规则 / 路径匹配 | 真实 `ProtectRules::load` + 真实 glob 匹配（既有装置），不替身 | 行为用例 |
| 源码文本 | `include_str!("compose.rs")`（既有 `OWN` 常量同族） | doc 陈述锚 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools_test.rs

#### 待测功能

- `validate_interface()` 的射程说明（C13 / AC-7）：路径清单删 `INDEX.toml` 一词；射程封闭、`INTERFACE_VERIFIED_NOTE` 回执与「校验单点 = `archi::validate_schema`」**逐字不变**
- 写闸行为零 diff：`.schema.json` 在射程内校验、其余路径（源码 / 文档 / 模型 TOML / `.i.rs` / `.i.ts`）写前零校验；射程内正文坏 ⇒ `Err` 且零落盘，射程外同形态坏正文 ⇒ 零校验零 `Err`（不误拦）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `validate_interface`（射程说明） | 正常 | 源码锚：`INDEX.toml` 在 `tools.rs` 零命中；射程句仍含「源码 / 文档 / 模型 TOML / `.i.rs` / `.i.ts`」五类 | 源码锚 |
| `validate_interface`（射程封闭） | 正常 | `<models>/**/<叶段>.schema.json` 命中即校验候选正文、失败零落盘；同目录 `.md`、`<models>` 外 `.schema.json`、`.i.rs` / `.i.ts` 不校验（既有表驱动断言逐条保留） | 列表迭代（4 命中 / 4 不命中） |
| `validate_interface`（回执与单点） | 边界 | `INTERFACE_VERIFIED_NOTE` 回执恰在命中时出现；`archi::validate_schema(` 与 `archi::schema_fqn(` 各恰一处；射程外零回执 | 源码锚 + 单用例 |
| 写闸接线 | 正常 | `write` / `edit` 调用点各恰一处且传 `root`；对外签名逐字不变（本变更零行为面） | 回归锚 |
| `validate_interface`（命中但正文坏） | 异常 | 射程内三形态逐条 `Err` 且零落盘（文件保持原字节、回执不含 `INTERFACE_VERIFIED_NOTE`）：坏 JSON / 缺 `$defs` 的 schema / `$id` 与叶段不符；射程外同形态坏 JSON ⇒ 零校验、零 `Err`、原样落盘（写闸不误拦） | 列表迭代（3 命中坏 + 3 射程外） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件 | 真实 `tempfile::TempDir` + 真实写盘（既有装置），不替身 | 射程与回执用例 |
| `archi::validate_schema` / `archi::schema_fqn` | **真实调用**（校验单点即被测语义） | 全部用例 |
| 源码文本 | `source_of("src/sdk/tools.rs")`（既有装置） | 陈述零命中锚 |

### packages/desktop/src-tauri/src/bindings/mod.rs -> packages/desktop/src-tauri/src/bindings/mod_test.rs

#### 待测功能

- `DTO_TYPES`：`EntryAbsence` 进场（清单长度 112 → 113）
- `ARCHI_DTO_TYPES`：`EntryAbsence` 进场（26 → 27）
- `ArchiInterfaceAsset.categories` 字段出线（`type_section` 断言）
- `ArchiResolvedEntry` 字段序：`path` / `absence` / `problem`（`via` 零命中）
- `EntryVia` 零命中（类型名在产物与清单两处）；清单 ↔ 产物 types 段双向守卫（幽灵条目 / 遗漏条目各一方向）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `DTO_TYPES` | 正常 | 清单含 `EntryAbsence` 且长度 113；`bindings.ts` 出现 `export type EntryAbsence =` 且逐值 `undeclared` / `disabled` | 单用例 |
| `ARCHI_DTO_TYPES` | 正常 | 清单长度 27、含 `EntryAbsence`；`EntryVia` 在清单与产物两处零命中 | 单用例 |
| `ArchiInterfaceAsset.categories` | 正常 | `type_section("ArchiInterfaceAsset")` 含 `categories: { [key in string]: number }`（或等价线形），字段位在 `reexports` 与 `abstract` 之间 | 单用例 |
| `ArchiResolvedEntry` | 边界 | 字段序 `path` → `absence` → `problem` 逐行在场；`absence: EntryAbsence \| null` 形态；`via` 零命中 | 单用例 |
| 全量产物回归 | 正常 | 既有全部 DTO / 命令面断言逐条保留（本次只增删四处词汇，零新命令） | 回归锚 |
| `DTO_TYPES` / `ARCHI_DTO_TYPES`（反向守卫） | 异常 | 退役幽灵与遗漏双向打假：`EntryVia` 在清单与产物集两处零命中（残留即「退役幽灵条目」守卫红）；`EntryAbsence` 缺任一侧、或清单长度偏 1（112 / 114）⇒ 长度锚与「清单 ↔ 产物 types 段全集一致」守卫双红（`EntryVia` 本不在册 ⇒ MUST NOT 用「一换一」解释长度） | 源码锚（2 守卫） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 生成产物 | 读真实 `src/types/generated/bindings.ts`（既有 `authoritative_snapshot()` 装置），不替身 | 全部用例 |
| 锁 | 既有 `lock()` 串行化（多测试并发读产物），不替身 | 全部用例 |

### packages/desktop/src-tauri/src/commands/archi/mod.rs -> packages/desktop/src-tauri/src/commands/archi/mod_test.rs

> `commands/archi/**` 产品代码零行为改动；本段承载两件事：① `archi_api_check_inner` 的冷启动注释换面（C13 / AC-7 的「陈述零命中」锚）；② IPC 命令面夹具的词汇随动（`kind = "domain"` → `composite`）与命令面行为回归。

#### 待测功能

- `archi_api_check_inner()`：模块 doc 的「冷启动态（应生成集只含 `INDEX.toml`）」改为「冷启动态应生成集为空 ⇒ 三列全空是正确读数」；`INDEX.toml` 在本文件零命中
- 命令行为、出参四键（`artifacts` / `meta` / `is_error` / 三列）与 `Err` 面零改动；「三类差异」一词保留（指 `mismatched` / `orphaned` / `missing` 三列）
- 命令面（`archi_graph` / `archi_module` / `archi_drift` / `archi_file_tree` 等）回归：本变更不改命令面形状，只改词表与模型夹具
- 夹具机械随动：`kind = "domain"` → `composite`；`FileTreeMark` 四值、`Owner` 两态预期不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_api_check_inner`（doc 陈述） | 正常 | 源码锚：`INDEX.toml` 在整个 `mod.rs` 零命中；「三类差异」一词仍在（差异列三列）；冷启动注释含「应生成集为空」 | 源码锚 |
| `archi_api_check_inner`（冷启动） | 边界 | 零模型 / 零 schema ⇒ `Ok`，`artifacts` 三列全空、`is_error == false`（应生成集为空是正确读数，不是漏报） | 单用例 |
| 命令面夹具 | 边界 | 改判 `composite` 后既有命令面断言逐条不变（`archi_graph` / `archi_module` / `archi_file_tree` 三命令至少各一例） | 列表迭代（3 命令） |
| 停摆面 | 异常 | 结构诊断模型（含重复根 / 入口越界）⇒ 命令返回错误面沿用既有形态（文案换面由 `dto` 单点决定，本文件零第二份文案） | 列表迭代（2 诊断） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件 | 真实 `TempDir`（既有），不替身 | 全部用例 |
| Tauri 状态 | 既有测试装置（真实构造服务态），不替身 | 全部用例 |
| 源码文本 | `include_str!("mod.rs")`（既有源码锚同族） | 陈述零命中锚 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/dashboard/element-tree.test.tsx

> `Desktop.Views.Architecture` 的接口定义在盘但**接口面留白**（零 op 零类型）⇒ 无操作 / 具名类型可枚举；本模块九段的条目取自 `design.md` 变更清单（前端三组件 + 夹具），并标注「契约面留白」以免被读作遗漏。

#### 待测功能

- `ElementTree`：`kind` 图标分支由四值收为三值——`domain` 的 `NetworkIcon` 分支与导入删除，`composite` 走默认（不渲染 `NetworkIcon`）
- 层级派生 / 短名 / 交互既有断言逐条保留（本变更零行为面变化）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ElementTree`（图标分支） | 正常 | 三 kind 各一元素 ⇒ `package` / `module` / `composite` 均渲染且 `NetworkIcon` 零出现 | 枚举迭代（3 值） |
| `ElementTree`（图标分支） | 异常 | 夹具 `kind: 'domain'` 零命中（类型层拒绝，`ElementKind` union 4→3 后编译期红） | 单用例 |
| `ElementTree`（层级派生） | 正常 | 既有三层派生 / 幽灵父级 / 兄弟边界 / 无顶层退化四例逐条保留 | 回归锚 |
| `ElementTree`（规模） | 边界 | 500 节点与深链、超长 / emoji FQN 逐字呈现（既有用例保留） | 超长串 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 元素集入参 | 真实 `ArchiElement` 字面量（组件 props），不替身 | 全部用例 |
| 渲染环境 | 真实 Testing Library 渲染（零 IPC 依赖） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/dashboard/file-tree.test.tsx

#### 待测功能

- `FileTree`：`FileTreeMark` 五值 → 四值——`ambiguous` 的行名与徽章两分支删除；注释「五值」→「四值」
- 其余四值的行名样式（`elementRoot` 加粗 / `member` 弱化 / `containsElements` / `none` 常规）逐条保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `FileTree`（行名 / 徽章） | 正常 | 四值各一节点（`elementRoot` 加粗 / `member` 弱化 / `containsElements` / `none`）⇒ 行名样式与徽章逐值正确；`multi` 归属徽章零渲染 | 枚举迭代（4 值） |
| `FileTree`（`ambiguous` 退役） | 异常 | 夹具 `mark: 'ambiguous'` 零命中（类型层拒绝）；「多归属：A、B」文案与徽章分支零命中 | 单用例 |
| `FileTree`（既有语义） | 边界 | 折叠 / 懒加载 / `exists = false` 三态与既有用例逐条保留 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件树入参 | 真实 `ArchiFileTree` 字面量，不替身 | 全部用例 |
| IPC | 不涉及（文件树由 props 注入，取数在 hook 层） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/hooks/use-archi-file-tree.test.ts

> 反向映射：本节锚 **AC-6**（`FileTreeMark::ALL` 四值 / `Ambiguous` 退役）——hook 只透传四值 `mark`，夹具 `mark: 'ambiguous'` 随词表收窄删除。

#### 待测功能

- `useArchiFileTree`：夹具 `mark: 'ambiguous'` 删除（四值词表），取数与错误面逻辑零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiFileTree` | 正常 | 四值任一 `mark` 的响应 ⇒ 数据透传且零改写（hook 只搬运，不做词表判定） | 枚举迭代（4 值） |
| `useArchiFileTree` | 异常 | `invoke` 拒绝 / 返回结构诊断 ⇒ 既有错误态断言逐条保留 | 回归锚 |
| `useArchiFileTree` | 边界 | 夹具零 `'ambiguous'`（类型层拒绝）；空树 / 单节点两态不变 | 列表迭代（2 形态） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke`（进程边界） | `vi.mock` 按命令名分发（既有装置），不触真实 IPC | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx

> 反向映射：本节锚 **AC-7**（`INDEX.toml` 全删）——冷启动用例改判「应生成集为空 ⇒ 三列全空是正确读数」，`INDEX.toml` 零命中。

#### 待测功能

- 冷启动用例换面：由「`missing = ['INDEX.toml']` 列一条」改为「三列全空 + 下区 `schemaMissing` 计数」
- `enabled` / 「接口面未启用」零命中断言保留（该分支当前不存在）
- 上区「差异三列」分组与下区判据列表既有断言保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ContractPanel`（冷启动） | 正常 | `artifacts` 三列全空（`mismatched` / `orphaned` / `missing` 皆 `[]`）+ 下区 `schemaMissing` 计数 3 ⇒ 上区零条目、空态文案为「应生成集为空」；旧夹具 `missing = ['INDEX.toml']` 零命中 | 单用例 |
| `ContractPanel`（差异三列） | 正常 | 三列各一条 ⇒ 三组各渲染一条（既有用例改判后保留） | 列表迭代（3 列） |
| `ContractPanel`（`enabled`） | 异常 | `enabled` 键与「接口面未启用」文案在组件与用例两处零命中（该态已不存在，零第二份判据） | 源码锚 |
| `ContractPanel`（判据列表） | 边界 | 十一判据读数（含新增 `entryOutsidePath` / `duplicatePath` 面）按 `kind` 分组的既有断言逐条保留 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke`（进程边界） | `vi.mock` 按命令名分发（既有 `serve(...)` 装置） | 全部用例 |
| 判据载荷 | 真实 `ArchiApiCheck` 字面量，不替身 | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

> 反向映射：本节锚 **AC-9**（投影三态 + `EntryVia` 零命中）——`resolvedEntry` 夹具字面量换成 `{ path, absence, problem }` 三字段，`via` 键在类型与用例两处零命中。

#### 待测功能

- `ArchitecturePanel`：`resolvedEntry` 夹具字面量换为 `{ path, absence, problem }` 三字段形态（`via` 零命中）
- 全或无停摆、两栏布局、聚焦切换零取数等既有断言逐条保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchitecturePanel`（`resolvedEntry` 夹具） | 正常 | 三态字面量各一：`{ path: null, absence: 'undeclared', problem: '…' }` / `{ path: null, absence: 'disabled', problem: null }` / `{ path: 'a/src/lib.rs', absence: null, problem: null }` ⇒ 面板渲染不报错 | 枚举迭代（3 态） |
| `ArchitecturePanel`（字面量形态） | 异常 | `via` 键零命中（类型层拒绝）；`state` / `entry` 旧形态键零命中 | 单用例 |
| `ArchitecturePanel`（停摆与布局） | 正常 | 结构诊断停摆、缺省 1-hop 聚焦、分段切换懒挂载、失败行四类既有用例逐条保留 | 回归锚 |
| `ArchitecturePanel`（图面） | 边界 | 节点 / 边集合与坐标断言、`ReactFlow` 入参垫片断言逐条保留 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke`（进程边界） | `vi.mock` 按命令名分发（既有装置） | 全部用例 |
| xyflow 度量 API（环境缺口） | 既有垫片（`ResizeObserver` / `offsetWidth` / `getBBox` 等），非业务 mock | 图面用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts

#### 待测功能

- `useArchiModule`：`resolvedEntry` 夹具由 `{ path, via, problem }` 改为 `{ path, absence, problem }`；三态透传零改写

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiModule` | 正常 | 三态各一响应 ⇒ 数据原样透传（`absence` 两值 + `null` 三态投影），hook 零词表判定 | 枚举迭代（3 态） |
| `useArchiModule` | 边界 | `interface.categories` 六键随响应透传（hook 不裁剪字段） | 单用例 |
| `useArchiModule` | 异常 | 错误面（`invoke` 拒绝 / 结构诊断）既有断言逐条保留；`via` 零命中 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke` | `vi.mock` 按命令名分发（既有） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/hooks/use-archi-graph.test.ts

#### 待测功能

- `useArchiGraph`：`kind: 'domain'` 夹具 → `composite`；取数与错误面逻辑零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiGraph` | 正常 | 三 kind 夹具 ⇒ 图数据透传；`composite` 与 `module` 在图上不区分呈现（切分归组件） | 枚举迭代（3 值） |
| `useArchiGraph` | 异常 | 停摆（结构诊断）/ 取数失败两态既有断言逐条保留；夹具零 `'domain'` | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke` | `vi.mock`（既有） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/model-info.test.tsx

#### 待测功能

- `ModelInfo`：`kind` 文案夹具由 `domain` → `composite`（文本断言 `kind composite · gate strict`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ModelInfo` | 正常 | 三 kind 逐值 ⇒ 文案为 `kind <word> · gate <tier>`，词面取 `ElementKind::as_str` 同源 | 枚举迭代（3 值） |
| `ModelInfo` | 异常 | `domain` 夹具零命中；`composite` 与「纯分组容器」语义句无绑定（文案不解释语义） | 单用例 |
| `ModelInfo` | 边界 | 抽屉两态（打开 / 关闭）与既有断言保留 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 元素入参 | 真实 `ArchiElement` 字面量 | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts

#### 待测功能

- `drift-marks`：`kind: 'domain'` 元素夹具改 `composite`（映射逻辑零改动，`EdgeMark` / `NodeMark` 视觉映射不变）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `drift-marks`（元素夹具） | 正常 | 夹具改判后既有映射断言（`unfulfilled` / `none` 两标记与节点状态）逐条不变 | 枚举迭代（既有语料） |
| `drift-marks`（零 `FileTreeMark` 分支） | 异常 | `lib/marks.ts` 与 `lib/drift-marks.ts` 对 `FileTreeMark` 零分支（`ambiguous` 零命中，五→四不触达） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 报告载荷 | 真实 `ArchiDriftReport` 字面量 | 全部用例 |

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop.GeneratedBindings` = `api none` + `entry = "none"` ⇒ 无契约面，左侧降级写源文件路径。本节承载生成绑定的**词汇面**（`vite-plus/test` 直读 `bindings.zod.ts` 文本）。

#### 待测功能

- `ArchiDriftKind` 的 zod 字面量：7 → 8（`ambiguousOwner` 离场，`siblingOverlap` / `ancestorContainment` 末位追加、前六位序不变）
- `ElementKind` 字面量：4 → 3（`domain` 零命中）
- `FileTreeMark` 字面量：5 → 4（`ambiguous` 零命中）
- `EntryAbsence` 进场 / `EntryVia` 离场（`ArchiResolvedEntry` 字段面）
- 词外枚举值拒绝用例（`status` / driftKind / `via` 三处）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiDriftKind` 字面量 | 正常 | 八值逐值相等、前六位序不变、末两位为新值；`driftEntry('siblingOverlap')` 夹具可用于警告段渲染 | 列表迭代（8 值） |
| `ArchiDriftKind` / `status` / `via` 字面量 | 异常 | `'ambiguousOwner'` 零命中（类型层拒绝，夹具改判）；词外值（`'pathNotFoundd'` / 非法 `status`）解析失败；`via` 在 `resolvedEntry` 夹具零命中 | 单用例 |
| `ElementKind` / `FileTreeMark` 字面量 | 正常 | 三值 / 四值逐值相等；`'domain'` / `'ambiguous'` 零命中 | 枚举迭代（2 组） |
| `EntryAbsence` / `EntryVia` | 边界 | 产物含 `EntryAbsence`（两值）且 `ArchiResolvedEntry` 字段为 `path` / `absence` / `problem`；`EntryVia` 零命中 | 单用例 |
| 既有 `missing` 夹具 | 边界 | `ArchiArtifactDiff.missing` 夹具不再用 `INDEX.toml` 示例（改 `x.schema.json`），空集用例保留 | 单用例 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 生成产物 | 真实 `readFileSync` 读 `src/types/generated/bindings.zod.ts`（既有 `generatedSource` 装置），不替身 | 全部用例 |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc-contract.test.ts

#### 待测功能

- `archiElement()` 夹具：`kind` 由 `domain` 改 `composite`（类型与 schema 两端同源）
- `ArchiElement.entry` 出线形态回归：`string | null`、schema 与类型同源、`strictObject` 严格性不变（缺键 / 多余 `via` 键均被拒）
- `ArchiResolvedEntry` / `ArchiInterfaceAsset` 的 zod schema 字段随动（`absence` 两值 + `null` 投影、词外值被拒；`categories` 为自然数计数列）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archiElement()` 夹具 | 正常 | 改判 `composite` 后类型面与 schema 面逐条断言不变（`expectTypeOf` + `safeParse` 两路） | 单用例 |
| `ElementKind` schema | 正常 | schema 接受三值、拒绝 `"domain"`（错误含合法值清单）；与 `bindings.ts` 的 union 同源 | 枚举 N+1 |
| `ArchiElement.entry` | 正常 | `string \| null` 两端同源；两态均可解析；`strictObject` 严格性不因字段变更放宽 | 单用例 |
| `ArchiResolvedEntry` schema | 边界 | `absence` 接受两值与 `null`、拒绝词外值；三字段恒在场（值可为 `null`，键 MUST NOT 省略 ⇒ 与下条「缺键即失败」互不矛盾） | 枚举 N+1 |
| `ArchiInterfaceAsset` schema | 边界 | `categories` 为 `Record<string, number>`、空对象合法、负数 / 非数被拒 | 列表迭代（3 形态） |
| `ArchiResolvedEntrySchema` / `EntryAbsenceSchema` | 异常 | 严格性与值域双向打假：缺 `path` / `absence` / `problem` 任一键、或带退役 `via` 键 ⇒ `safeParse` 失败（`z.strictObject` 不容多余键，`null` 不省键）；`absence` 词外值逐值失败（`"convention"` / `"explicit"` 两退役值 + `""`）；`categories` 负数 / 字符串值被拒（计数列 MUST NOT 接受非自然数） | 列表迭代（2 键形态 + 3 词外 + 2 类型） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 生成产物 | 真实 `import`（`../types/generated/bindings`）与真实 zod schema，不替身 | 全部用例 |
| Tauri Channel | 既有 `vi.mock`（仅类型面用例），不触真实 IPC | 与本次无关的既有用例 |

### packages/desktop/src/app.tsx -> packages/desktop/src/app.test.tsx

> `Desktop` = `api none` ⇒ 无契约面，左侧降级写源文件路径。本段只承载元素夹具的词汇随动。

#### 待测功能

- `App`：元素夹具 `kind: 'domain'` → `composite`，零行为面变化

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `App`（元素夹具） | 边界 | 夹具改判后既有路由 / 首屏断言逐条不变 | 单用例 |
| `App`（词汇面） | 异常 | `'domain'` 零命中（`ElementKind` union 4→3 的编译期证据） | 单用例 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke`（进程边界） | 既有 `vi.mock` 装置，不替身 | 全部用例 |

### packages/desktop/src/views/changes/change-detail-view.tsx -> packages/desktop/src/views/changes/change-detail-view.test.tsx

> `Desktop.Views.Changes` = `api none` ⇒ 无契约面，左侧降级写源文件路径。本段只承载元素夹具的词汇随动。

#### 待测功能

- `ChangeDetailView`：元素夹具 `kind: 'domain'` → `composite`，零行为面变化

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ChangeDetailView`（元素夹具） | 边界 | 夹具改判后既有详情页断言（架构画布 / 右栏面板）逐条不变 | 单用例 |
| `ChangeDetailView`（词汇面） | 异常 | `'domain'` 零命中；`kind` 三值由生成绑定单点提供（本文件零第二份词表） | 单用例 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `invoke` | 既有 `vi.mock` 装置 | 全部用例 |

## 不可测试项

| 对象 | 原因 | 处置口径 |
|---|---|---|
| `.dev-team/architecture/graph/model/{02,03,06}-*.toml`（六行机械适配：`kind` 一行 + `entry` 五行） | 仓内数据面，非代码单元；读数（`apiEntryMissing` 41 / `docMissing` 35 / `schemaMissing` 33 / `apiUndeclared` 4 / 元素 54 / 关系 127 / `diagnostics = []` / `status = warnings` / 顶层 `warnings` 92 / `model.warnings` 0 / `passed = true` / `modelHash` 变 / 4 份 `.i.rs` 逐字节不变）是执行期事实 | 由 `archi_drift` / `archi_api` 实测留痕到本 change 的 `reports/`，MUST NOT 写死进 crate 语料（AC-11 / AC-12 / Q-9） |
| `.dev-team/architecture/graph/model/{01,04,05}-*.toml`（零 diff）与 `.dev-team/architecture/graph/model/*.toml` 的拓扑（元素 54 / 关系 127 与方向） | 零拓扑改动、表内零 diff；无单元测试可判（AC-15 / AC-14） | `git diff` 为空说明 + `archi_drift` 的 entries 零增删读数 + 本相位 `archi_element` / `archi_relation` 零调用记录 |
| `openspec/changes/archi-model-path-entry/specs/**`（十二本 delta） | 文档形态面，无单元测试可承载（AC-13） | 由 propose 相位交付 + 逐条人工对拍（MODIFIED 整段拷贝 / REMOVED 附 Reason / Migration / 每 requirement 带 scenario / `## Module Contract`；读数措辞 `status = warnings` / `passed = true`，`clean` 只允许出现在推导序与词汇列举里） |
| `packages/desktop/package.json`（`0.7.39` → `0.7.40`）、`packages/desktop/src-tauri/tauri.conf.json`（跟随）、`packages/desktop/src-tauri/Cargo.toml`（逐字不变）、`openspec/specs/**`（zero-touch） | 版本与改动集纪律，静态核对项（AC-14） | `git status --porcelain` 与五张表逐行对账；零 diff 行按「分支已不存在 / 字段已退役 / 零字节变化」说明 |
| `AGENT.md` / `CLAUDE.md`（各删 1 行 `INDEX.toml` 提及） | 根文档，无测试面（AC-7 / AC-14） | 静态核对：`INDEX.toml` 在两文件零命中 |
| `.dev-team/architecture/graph/INDEX.toml`（`git rm`） | 删除文件不纳入被测范围；其「不在盘」是静态核对项（AC-7），无单元测试可承载 | 静态核对：文件不在盘；`graph/` 一级只住 `model/`（`foundation/layout/mod_test.rs` 的仓内实测用例承载目录树读数） |
| `.dev-team/architecture/models/Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md` / `Desktop/Views/Architecture.md`（模块文档） | 契约资产是散文文档，无单元测试可承载（AC-7 / AC-8 / AC-9 的叙述面） | 静态核对：三份在盘且已按本变更换面（`path` / `entry` 语义、判据归位、`kind` 三值 / 归属两值）；MUST NOT 列导出名 |
| `.dev-team/architecture/decisions/0001-model-granularity.md`（§1 / §2 / §3 / §7 / §9 同批校正） | 理由文档，无单元测试可承载（AC-14） | 静态核对：§4–§6 / §8 与 §9「留痕」段零 diff（MUST NOT 改写），入口面账本 `41 = 48 − 6 − 1` 逐字在场 |
| `.dev-team/architecture/config.json`（`pathRules` 缺省全开）、`Backend/Core/{Archi,Foundation,ArchiRuntime}.schema.json`、`Foundation.schema.json` 的三段 description | 零改动面 / 下游契约相位（AC-16 / AC-14） | 静态核对：本仓 `config.json` 字节零变化；`Archi.schema.json` / `ArchiRuntime.schema.json` 字节零变化；`Foundation.schema.json` 的 op 名集 9 项不变（description 归下游相位） |
| `packages/desktop/src/views/architecture/lib/marks.ts` | 零 diff（只承载 `EdgeMark` 视觉映射，零 `FileTreeMark` 分支） | 静态核对：字节零变化（实现期须说明） |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx`（仅 `:268` 冷启动注释换面） | 纯注释改动，无行为面；`enabled = false` 分支已核实不存在（该半句零 diff） | 静态核对：组件代码零第二份判据；冷启动读数由 `contract-panel.test.tsx` 段承载 |
| `.../core/archi/src/edit/mod.rs` | 仅复核注释 / 文案，**预期零 diff**；`load_model` 前置语义不变（结构图诊断仍不进写面前置） | 静态核对：字节零变化（实现期须说明）；写面第 6 条的行为由 `edit/warnings_test.rs` 段承载 |
| `.../core/archi/src/edit/layout.rs` | 属「不要修改」列（文本层与 `EditErrorKind` 23 值零改动）；仅测试夹具的 `kind` 词随动 | 静态核对：产品源码字节零变化；夹具随动由 `edit/layout_test.rs` 段承载 |
| `.../core/archi/src/lib.rs`（根面再导出回退） | AC-14 表外零 diff：`PathRule` / `PathRules` / `EntryAbsence` 经 `pub mod drift::config` / `pub mod dto` 可命名，delta 未要求根面再导出；若已落再导出，按 `tasks.md` §13 撤回 | 静态核对：`git diff --stat src/lib.rs` 为空；命名面由 `tests/vocabulary_test.rs` 的「经 `pub mod` 可命名」用例承载 |
| `.../infra/archi/src/runner.rs` | **预期零 diff**（`ambiguousOwner` / `INDEX` / `domain` 零字面量；`FIX_HINT` 与取段经 `drift_fix_scope` 自动随动） | 静态核对：字节零变化（实现期须说明）；取段行为由 `runner_test.rs` 段承载 |
| `.../infra/agent/src/archi_knowledge.rs` | **零代码变化**（词表注入取 `ElementKind::ALL` / `DiagnosticKind::ALL`，自动随 3 / 11 值；`entry` / `doc` 不进派生词表） | 静态核对：字节零变化（实现期须说明）；文本行为由 `archi_knowledge_test.rs` 段承载 |
| `.../infra/agent/src/sdk/{loop,runner}_test.rs` 的夹具随动 | 测试夹具的 `kind` 词已由实现相位机械随动到编译绿；本变更无剩余行为面（design 测试面登记） | `kind = "domain"` 在两文件零命中；`domain_dir_name` / `allowed_domains` 等无关同名词不在判据面 |
| `.dev-team/architecture/models/**`、生成物 `.i.rs` / `.i.ts` | 本相位禁令：零 `.schema.json` 写入、零 `archi_generate` 调用、零生成物字节变化（AC-16） | 静态核对：两份 `.schema.json` 与 4 份 `.i.rs` 的字节 diff 为空；`archi_generate` 调用记录为空 |
| 报告读数 `status = warnings` / 顶层 `warnings` 92 / `model.warnings` 0 / `passed = true` | 执行期事实，不是单元断言（AC-11） | 设计期只锁口径；执行期由 `archi_drift` 实测留痕（`clean` 在本仓不可达，MUST NOT 写成目标值） |
