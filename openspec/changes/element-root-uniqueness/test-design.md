# 测试设计: element-root-uniqueness

> **输入**: 本目录 `proposal.md`（AC-1 … AC-14）、`design.md`（C1–C8 / D-1–D-11 / 变更清单四段 / 公共函数 · API 子表）、`tasks.md`（§7 的编译随动面）。**D-11 是绑定面裁决**：`ArchiDriftKind` 派生 `specta::Type`，其变体 doc 即 `packages/desktop/src/types/generated/bindings.ts` 的 JSDoc 源——`AmbiguousOwner` 的变体 doc 保持既有单行，「两条成因同档、判据不识别成因」的理由只落 `drift_severity` 的**函数 doc**（非导出项）⇒ `src/types/generated/**` 零 diff。本测试设计用 `report_test.rs` 的两条源码锚钉住这条边界（变体 doc 多行即红）。
> **测试框架**: Rust 内置 `cargo test`（`#[cfg(test)] mod <file>_test;` 挂在被测模块旁，`fn` 名即中文用例名；crate 级集成测试落 `tests/`）。
> **断言风格**: 标准库 `assert!` / `assert_eq!` / `assert!(matches!(…))`；本仓零断言库、零 spy 框架。
> **隔离装置**: `core/archi` 无 dev-dependency ⇒ `std::env::temp_dir()` + `TempDir` RAII + `AtomicU64` 唯一命名的自建形态；`infra/archi` / `infra/agent` 用 `tempfile::TempDir`（两者都是既成先例，本变更新增零装置）。
> **契约面实况（`archi_module` 定位）**: `Backend.Core.Archi` = `declared`（模块根 `packages/desktop/src-tauri/crates/core/archi/`；`Archi.schema.json` 在盘，操作 `is_identifier` / `is_fqn`，`$defs` 空）；`Backend.Infra.ArchiRuntime` = `declared`（模块根 `packages/desktop/src-tauri/crates/infra/archi/`；`ArchiRuntime.schema.json` 在盘，操作 `file_stem` + 具名类型 `LocalArchiCheck`）；`Backend.Infra.AgentRuntime` = `none`（模块根 `packages/desktop/src-tauri/crates/infra/agent/`，`.schema.json` / `.md` 均不在盘 ⇒ 该模块的章节左侧降级写源文件路径）。
> **契约资产核对（AC-12 的实现文件表）**: 两份模块文档与两份接口定义均先在盘——`.dev-team/architecture/models/Backend/Core/Archi.md`（21256 B；本变更新增「写面事实来源」与「导出型类型 doc 属线面文本」两句，D-2 / D-11）、`Backend/Infra/ArchiRuntime.md`（6259 B，零追加）、两份 `.schema.json`（1819 B / 1909 B，**本变更零改动**）、六个 `graph/model/*.toml`（**零改动**）。无缺失项，故 `## 不可测试项` 无「契约资产未落盘」条目。
> **待测功能的四条派生源**: ①有契约面的模块（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime`）先列接口定义里的每个操作与具名类型（标注「契约面」，本变更零改动，作回归锚）；②本变更的**增量**逐条取自 `design.md`「公共函数 / API」子表，MUST NOT 靠 grep 源码导出声明补齐；③零变化面回归锚（AC-8 的 `tests/vocabulary_test.rs`）按 AC-8 声明的词汇面列条目，同样不取自源码导出声明；④D-11 的绑定边界由 `report_test.rs` 的「变体 doc 单行 / 理由落 `drift_severity` 函数 doc」两条源码锚承载（取自 `design.md` D-11，不取自源码导出声明）。
> **回溯补口径（本轮两条）**: ①`paths_test.rs` 的「同根不同 `entry` 仍报」源码锚口径——行为断言为主证据，MUST NOT 用 `!body.contains("entry")` 宽子串否定（`BTreeMap::entry` 归组会被判红），只放行签名锚 + `entry` 出现点的 `.entry(` 形态锚（见 `paths_test.rs` 段引用块与 AC-1 行）；②`runner_test.rs` 存量用例 `槽位不进outcome且passed派生单点` 的第三锚 `report.api_findings.is_empty()` 随取段判据退役，改写为 `layer_hit` 的逐条取层形态锚（见 `runner_test.rs` 段表末改写行与 AC-6 行）。两处均为**存量用例改写**（先例：`scan/mod_test.rs` 段的聚合口径改写、`edit/warnings_test.rs` 段的判据回归改写），不是新增用例。
>
> **测试文件 ↔ 章节对应**: 下表「被测文件或模块」列里的每个测试文件在 `## 单元测试` 下都有同名 `### … -> <测试文件>` 段（双向一一对应；无单元测试的文件归 `## 不可测试项`）。

## 验收范围

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | 判据单点与六条口径：`duplicate_root` 恰一个实现、`pub(crate)`（crate 外零命中）；六条口径各一用例可绿（同根 / 多 `path` 逐条 / 同元素重复不报 / 非法形态跳过 / 三写法归一 / 前缀嵌套不报）+「同根不同 `entry` 仍报」（**源码锚口径**：行为断言为主证据，MUST NOT 用 `!body.contains("entry")` 宽子串锚——`BTreeMap::entry` 归组会被判红；只放行签名锚 + `entry` 出现点的 `.entry(` 形态锚）；归一调用链上 `normalize_root` 恰一处（`scan/owner.rs` 零改动为反向锚） | `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`（`duplicate_root` / `RootConflict`）→ `.../core/archi/src/api/paths_test.rs` |
| AC-2 | 生成前置闸：重复根模型下 `workspace_render` 返回 `Err(ApiError::Element)`（文案含「元素根重复（共 N 处）」+ 两侧 FQN + 归一 `path`）；零写盘（前后字节与 `mtime` 快照相等）且 `load_contracts` 零调用；`bootstrap` 同模型下仍返回双草稿；单元素多 `path` 不 `Err` | `.../core/archi/src/api/render.rs`（闸位 + 文案装配）、`.../core/archi/src/api/mod.rs`（仅 `ApiError::Element` 的 doc 一行）→ `.../core/archi/src/api/render_test.rs` |
| AC-3 | 写面提示：`upsert_warnings` 收 `&Model`；命中跨元素根冲突产一条 `ambiguousOwner` / `warn`；无冲突零条；只改 `summary` / `metadata` / `doc` / `api` 零条；多 `path` 元素自身不误报；`edit/` 仍零 `drift::check` 引用；档位注释改写为「写面只提示不阻断是设计选择」 | `.../core/archi/src/edit/warnings.rs`（第 6 条判据 + 文档头）、`.../core/archi/src/edit/mod.rs`（`:466` 实参一行）→ `.../core/archi/src/edit/warnings_test.rs`、`.../core/archi/src/edit/mod_test.rs` |
| AC-4 | 门禁升档与聚合：`drift_severity(AmbiguousOwner, false)` 与 `(…, true)` 均得 `Error`；报告里 `ambiguousOwner` 落 `errors[]`、`status = errors`、`passed = false`；N 个同候选集文件聚合成 1 条 + N 个 `occurrences`，`unmatchedFiles[]` 仍为 N；`ArchiDriftKind::ALL` 仍七值 | `.../core/archi/src/drift/report.rs`（档位一行）、`.../core/archi/src/drift/mod.rs`（分桶）、`.../core/archi/src/scan/mod.rs`（聚合）→ `.../core/archi/src/drift/report_test.rs`、`.../core/archi/src/drift/mod_test.rs`、`.../core/archi/src/scan/mod_test.rs` |
| AC-5 | `FixScope` 全表与两层：`FixScope::ALL` 恰九值、`FixTarget::ALL` 恰二值、`as_str` 与 `ALL` 双向对拍；`layer()` 四拓扑 / 五登记逐值；`drift_fix_scope` 七行与 `api_fix_scope` 十一行逐行对表；零线面（`Serialize` / `specta::Type` / bindings / 报告 JSON 键四处零命中） | `.../core/archi/src/drift/report.rs`（`FixScope` / `FixTarget` / `layer` / 两张映射）→ `.../core/archi/src/drift/report_test.rs` |
| AC-6 | 反馈取段按层：四态各一断言（只含 `pathNotFound` ⇒ 只登记段 / 只含 `undeclaredDependency` ⇒ 只拓扑段 / 只有 `ambiguousOwner` ⇒ 只登记段 / 混合 ⇒ 各一次）+ 仅结构错两句皆无；`FIX_HINT` 恰一个常量、两句字面量在该 crate 内各恰一处；有界性逐字保留；**存量用例 `槽位不进outcome且passed派生单点` 的第三锚 `report.api_findings.is_empty()` 随判据退役**（改按槽位空否取段已成假话 ⇒ 改写为 `layer_hit` 的逐条取层形态锚，前两锚保留） | `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`（`fix_hint` + 私有 `layer_hit`）→ `.../infra/archi/src/runner_test.rs` |
| AC-7 | 骨架与 `FixScope` 可指对应：七个字段族逐对对应、`Schema` / `Doc` 在「三资产分工」段可指认、`desc` / `summary` / `metadata` 反向零对应；`archi-knowledge.md` 字节零变化；新增 scope 未补映射即红 | `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs`（拼装）+ `.../src/archi-knowledge.md`（骨架，**字节零变化**）→ `.../infra/agent/src/archi_knowledge_test.rs` |
| AC-8 | 零变化面：`DiagnosticKind::ALL` 九值、`ArchiDriftKind::ALL` 七值、`ArchiApiFindingKind::ALL` 十一值、`ApiFindingSeverity::ALL` 二值、`ApiError` 三值、`Owner::Ambiguous` / `FileTreeMark::ambiguous` 词面逐字保留；DTO / `src/types/generated/**` / 生成物 `.i.*` / `INDEX.toml` / 两份 `.schema.json` / 六个模型 TOML 零 diff；**绑定面按 D-11 判**：`ArchiDriftKind::AmbiguousOwner` 的变体 doc 保持既有单行（`bindings.ts` 的 JSDoc 源零变化），理由只落 `drift_severity` 的函数 doc | `.../core/archi/tests/vocabulary_test.rs`（crate 级词汇集成测试，**零改动**，回归锚）→ 下文同名 `###` 段；`.../core/archi/src/drift/report.rs`（变体 doc 单行锚 + `drift_severity` 函数 doc 锚）、`.../core/archi/src/scan/mod.rs` → 各自测试段；`.../core/archi/src/api/mod.rs`（`ApiError` 三值，零改动）与 `packages/desktop/src/types/generated/**`（含 `bindings.ts` / `bindings.zod.ts`）/ `.i.*` / `INDEX.toml` / 两份 `.schema.json` / 六个 `graph/model/*.toml` → 字节零 diff 为静态核对，见 `## 不可测试项`；`.dev-team/.../Archi.md` 的类型段反向边界一句同样归静态核对 |
| AC-9 | 工具面语义：`archi_element` 响应的 `warnings[]` 可出现第六种 `kind`（`ambiguousOwner`），工具面零裁剪零重定档；`archi_generate` 重复根下 `is_error` + 零写盘 + `written` 键缺席；`archi_api(action = "check")` 同模型下 `is_error` 且文案含「元素根重复」 | `.../infra/agent/src/sdk/archi_tool.rs`（执行体零改动）→ `.../infra/agent/src/sdk/archi_tool_test.rs` |
| AC-10 | 步与提示语义对齐：`ApiGenerate` 步在重复根下把「元素根重复」诊断注入同一 executor 会话（`diagnostics` 恰一条、零写盘、`fault` 为 `None`）；处置口径写明「改模型，不要改契约」；`ArchiCheck` 的 `Terminal` / `FeedbackLoop` 两臂分派零改动 | `.../infra/archi/src/runner.rs`（`LocalArtifactGenerate::run` 的 `failed(vec![…])` 支）、`.../core/orchestration/src/**`（零改动）→ `.../infra/archi/src/runner_test.rs` |
| AC-11 | spec delta 形态：`specs/` 恰八本；`desktop-phase-prompts` 与 `desktop-archi-model` 两处整段拷贝；REMOVED 附 Reason / Migration；每个 ADDED / MODIFIED requirement 带 SHALL / MUST 且至少一个 `#### Scenario:`；八本各含 `## Module Contract`；矩阵落在 delta 块内 | `openspec/changes/element-root-uniqueness/specs/**` → 无单元测试，见 `## 不可测试项` |
| AC-12 | 改动集与版本纪律：`git status --porcelain` ⊆「变更范围」四张表 + 本 change 目录；`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变、`openspec/specs/**` 零改动；`src/types/generated/**` 不在改动集内（`bindings.ts` 出现 diff 即误改，D-11） | `packages/desktop/package.json`（`0.7.38` → `0.7.39`）、`packages/desktop/src-tauri/Cargo.toml`（逐字不变）、`openspec/specs/**`（零改动）、`.dev-team/architecture/models/Backend/Core/Archi.md`（两句承载理由）、`.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`（零追加）→ 无单元测试，见 `## 不可测试项` |
| AC-13 | 零存量红与读数留痕：本仓一次全量检查的重复根数为 0（落地零迁移）；落地后首跑读数（`ambiguousOwner` 条数、`errors[]` 组成、`status` / `passed`）写进 `reports/`，MUST NOT 断言为 0 写进 crate 语料 | `openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md`（留痕已落，门禁首跑列待回填）→ 无单元测试，见 `## 不可测试项` |
| AC-14 | 声明不含项：反馈边拉起行为只由 `failed(vec![…])` 分支的单测背书；成因 2（目录型根与同主干文件型根共存）与重复根同档进 `errors[]`——升档按 `kind` 整类生效、判据不识别成因（反向断言：源码里没有按成因分档的第二个判据） | `.../core/archi/src/scan/mod.rs`、`.../core/archi/src/drift/report.rs`、`.../infra/archi/src/runner.rs` → `.../core/archi/src/scan/mod_test.rs`、`.../core/archi/src/drift/report_test.rs`、`.../infra/archi/src/runner_test.rs` |

## 单元测试

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs

> **源码锚口径（「判据不读 `entry`」怎么锚）**: 主证据是行为断言（三种 `entry` 形态同根仍报同一冲突）。源码锚 MUST NOT 用 `!body.contains("entry")` 这类宽子串否定——`duplicate_root` 体内 `roots.entry(root).or_default().insert(fqn)` 是 `BTreeMap::entry` 归组形态（`entry` 是方法名而非元素字段），宽子串锚会把它一并判红。可执行的锚只有两种：①**签名锚**——`where I: IntoIterator<Item = (&'a str, &'a [String])>` 逐字在案（入参项无 `entry` 分量）；②**形态化 body 锚**——`entry` 的每个出现点必须匹配 `\.\s*entry\s*\(`（前一位 `.`、后一位 `(`），出现 `element.entry` / `.entry.` / `entry:` 字段读形态即红。

#### 待测功能

- `duplicate_root(): 元素根唯一判据单点——入参泛化到 `(&str, &[String])` 迭代器，逐条 `checked_root` 归一后按根归组，出 `len ≥ 2` 的冲突（归一根字典序、`fqns` 字典序去重）`
- `RootConflict: 一处冲突的进程内载体（归一后的 `path` + 去重 `fqns`），零 serde / 零 specta / 零线面`
- `is_fqn(): 契约面操作（本变更零改动）——元素 FQN 的形态判据（非空、不含路径分隔符与盘符前缀、无空段）；FQN 充当契约资产文件名与分层目录段的取段源`
- `is_identifier(): 契约面操作（本变更零改动）——ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`），契约里的名字（`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名）共用这一条实现；`api/paths.rs` 的路径形态判据是 `is_repo_relative`，两个判据各守一侧`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `duplicate_root` | 正常 | 两元素声明同一归一根 ⇒ 返回恰 1 条，`path` 为归一根、`fqns` 为 `[A, B]` 字典序（乱序输入亦然） | 单元素对 |
| `duplicate_root` | 正常 | 多 `path` 元素逐条入表：`Desktop.Shell` 五条形元素分别与三个不同元素共根 ⇒ 恰 3 条冲突，每条 `fqns` 含该元素 | 列表迭代（5 条 `path` × 3 冲突） |
| `duplicate_root` | 正常 | 三方共根 ⇒ 恰 1 条冲突承载全部 FQN（按根一条，不按对展开） | 列表迭代（3 元素） |
| `duplicate_root` | 正常 | 输出序确定：多冲突按归一根字典序出线（乱序输入 ⇒ 有序输出，两次调用逐值相等） | 列表迭代（乱序 4 冲突） |
| `duplicate_root` | 边界 | 同元素重复声明同一条 `path` ⇒ 零条（`BTreeSet` 按 FQN 去重，集合大小仍 1） | 单用例 |
| `duplicate_root` | 边界 | 空 `path`（`path = []` 的 `composite` / `domain` 容器）⇒ 零条，且不与任何元素构成冲突 | 空容器 |
| `duplicate_root` | 边界 | 三种写法 `./x/` / `x\` / `x` 归一后同根 ⇒ 恰 1 条、`path` 为 `x` | 列表迭代（3 写法） |
| `duplicate_root` | 异常 | 非法形态逐形态跳过（`/abs`、`C:/x`、`~/x`、`a/../b`、`a//b`、空串）⇒ 零条，且不 panic | 列表迭代（6 非法形态） |
| `duplicate_root` | 边界 | 前缀嵌套 `a/` 与 `a/b/`（本仓实测 60 对形态）⇒ 零条（只判全等，零前缀比较） | 单用例 + 真实语料 |
| `duplicate_root` | 边界 | 同根但两元素 `entry` 不同 ⇒ 仍报（判据不读 `entry`）；`entry = None` 与 `Some(…)` 混搭同判：`Some(crates/shared/src/lib.rs)` / `Some(crates/shared/mod.rs)` / `None` 三形态同根 ⇒ 1 条、`fqns.len() == 3`（**行为断言是主证据**）。源码锚按上文口径：①签名锚 `where I: IntoIterator<Item = (&'a str, &'a [String])>` 逐字在案；②`duplicate_root` 体内 `entry` 的每个出现点匹配 `\.\s*entry\s*\(`（放行 `roots.entry(root)`），出现字段读形态即红；③`RootConflict` 字段恰 `path` / `fqns`（零 `entry`）——MUST NOT 用 `!body.contains("entry")` 宽子串锚 | 枚举 × 可选值组合（3 形态）+ 形态化源码锚 |
| `duplicate_root` | 边界 | 目录型根与文件型根主干重合（`a/b` 与 `a/b.rs`）⇒ 零条（归一去尾 `/` 但不去扩展名） | 单用例 |
| `duplicate_root` | 边界 | 空迭代器 / 单元素 / 单元素单 `path` ⇒ 返回空 `Vec`（零 panic） | 空列表 / 单元素 |
| `duplicate_root` | 边界 | 超长 `path`（>1000 字符）与特殊字符（`\n`、`\0`、emoji）⇒ 归一可比较、不 panic、可与之配对成冲突 | 超长串 / 特殊字符 |
| `RootConflict` | 正常 | 字段面断言：`path` 是归一后形态、`fqns` 已去重且字典序；源码锚断言两值零 `Serialize` / 零 `specta::Type` | 单用例 |
| `RootConflict` | 异常 | 反向不变式：混合输入（非法形态 / 空 `path` / 同元素重复 / 前缀嵌套）下出线的每一条 MUST 满足 `fqns.len() >= 2` 且无重复、`path` 与 `checked_root(原文)` 的归一结果逐字相等且非空——任一条带空串 / 尾 `/` / 未归一形态即红 | 列表迭代（混合 6 形态） |
| `duplicate_root` | 边界 | 归一调用链单点（反向锚）：`api/paths.rs` 内 `normalize_root` 定义恰一处；`duplicate_root` 体内零 `replace('\\', "/")` / 零 `trim_end_matches('/')`；`scan/owner.rs` 字节零改动 | 源码锚 |
| `duplicate_root` | 边界 | 可见性：`duplicate_root` / `RootConflict` 为 `pub(crate)`，在 `lib.rs` 再导出面、`lib.i.rs`、两份 `.schema.json` 中零命中（AC-1 crate 外零命中） | 源码锚 ×3 文件 |
| `duplicate_root` | 正常 | 两消费面同源：写法 A 由元素表 DTO（`ArchiElement.fqn` / `.path`）投影、写法 B 由写模型（`Element.fqn` / `.path`）投影 ⇒ 同一模型下两次调用结果逐值相等 | 组合链路（2 投影） |
| `is_fqn` | 正常 | 契约面回归锚：合法点分段形态（`App` / `App.Auth` / `Backend.Core.Archi`）逐值 `true`，本变更零改动 | 列表迭代（3 合法） |
| `is_fqn` | 异常 | 契约面的四条判据逐条打假且零 panic：`""`（非空）/ `App/Auth` 与 `App\Auth`（路径分隔符）/ `C:App`（盘符前缀）/ `App..Auth` 与 `App.`（空段）；判据之外的字形不参与判定（`App.A uth`、`App.A😀` 仍 `true`）；超长串（>1000 字符，合法形态）仍 `true` | 列表迭代（6 非法 + 3 形状对照 + 1 超长） |
| `is_identifier` | 正常 | 契约面回归锚：定义恰一处（`api/contract.rs`，由既有 `api/mod_test.rs` 的「定义恰一处」承接，本变更零改动）；`api/paths.rs` 零 `is_identifier(` 调用（仅 doc 述及） | 源码锚（2 文件） |
| `is_identifier` | 异常 | 判据串门即红：`api/paths.rs` 出现 `is_identifier`（把标识符判据复用成路径形态判据）⇒ 红；`duplicate_root` / `checked_root` 的形态闸只经 `is_repo_relative`，且 `api/contract.rs` 全文零 `is_repo_relative` 调用（两个判据各守一侧） | 源码锚（2 文件，双向） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（进程边界） | 不涉及——`duplicate_root` 纯内存、零 IO；本文件既有的 `TempDir` 装置只服务 `entry_state` / `generated_path` 等邻接用例，本批新增用例零落盘 | 全批用例 |
| 其它内部模块（`normalize_root` / `checked_root` / `is_repo_relative`） | **真实组合，不 mock**（归一与形态判据即被测语义的一部分；替身会造出第二份 trim） | 三写法归一、非法形态、扩展名口径 |
| 真实语料（60 对父子嵌套） | 不 mock——由用例内直接构造最小对（`a/` + `a/b/`）覆盖口径，真实全量语料读数归 `reports/` 留痕 | 前缀嵌套不报 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/render_test.rs

#### 待测功能

- `workspace_render(): 装配序 `elements_of` → 根唯一闸（`duplicate_root`）→ `load_contracts` → `render_all`；冲突非空即 `Err(ApiError::Element)`，零生成物、零 schema 读盘`
- `workspace_render() 模块文档头: fail-closed 两处来源（结构诊断 ∨ 元素根重复）与三处刻意不进闸（`bootstrap` / `api_ref`·`api_ref_of` / `render_all` 纯函数位）可指认；`elements_of` / `bootstrap` / `api_ref` 的签名与语义零改动`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `workspace_render` | 正常 | 两元素同根模型 ⇒ `Err(ApiError::Element)`；文案三行齐备：首行含「元素根重复（共 1 处）」、逐处行含两侧 FQN 与归一根、末行含处置句「改模型，不要改实现」 | 单冲突 |
| `workspace_render` | 正常 | 两处冲突 ⇒ 首行「共 2 处」、逐处两行、FQN 顺序取字典序（不随模型文件书写序） | 列表迭代（2 冲突） |
| `workspace_render` | 边界 | 单元素多 `path`（`Desktop.Shell` 五条形）⇒ `Ok`，零 `Err`（前沿口径不误报） | 列表迭代（5 条 `path`） |
| `workspace_render` | 边界 | 前缀嵌套父子两元素（`a/` + `a/b/`）⇒ `Ok` | 单用例 |
| `workspace_render` | 边界 | 同元素重复声明同一条 `path` ⇒ `Ok` | 单用例 |
| `workspace_render` | 边界 | 三写法（`./x/` / `x\` / `x`）落两个元素 ⇒ `Err`，且文案给归一根而非原文 | 列表迭代（3 写法） |
| `workspace_render` | 异常 | 零写盘（AC-2 硬锚）：`Err` 前后全量字节快照与 `mtime` 快照逐值相等；`Ok` 侧同样零写盘（纯读盘） | 快照对拍 |
| `workspace_render` | 异常 | 闸先于 `load_contracts`：同一模型下把某元素 `.schema.json` 写成非法 JSON（装载必 `Err`）⇒ 返回的仍是 `ApiError::Element`（而非 schema 类错误）——等价桩证明 schema 零读盘 | 单用例 |
| `workspace_render` | 边界 | 结构诊断优先：坏模型（如缺祖先声明）叠加重复根 ⇒ 仍报既有结构诊断 `Err`，根唯一闸不掩盖它 | 单用例 |
| `workspace_render` | 正常 | `bootstrap` 不受闸影响：同重复根模型下 `api::bootstrap` 仍返回双草稿（闸不进 `elements_of`） | 组合链路（render 闸 + bootstrap） |
| `workspace_render` | 边界 | 空模型 / 零契约冷启动 ⇒ `Ok`（零冲突零 `Err`），应生成集与既有基线逐值相同 | 空容器 |
| `workspace_render` | 正常 | 既有「结构诊断非空即 `Err`」「坏模型零写盘」「超大语料」「零 spawn 自证」四例逐字保留（本变更只插入闸，不改渲染） | 回归锚 |
| `workspace_render`（模块文档头） | 边界 | 源码锚：头注释同时点名两处 fail-closed 与三处不进闸；`elements_of` / `bootstrap` / `api_ref` / `api_ref_of` 的函数体与签名逐字保留（闸不下沉进 `elements_of`、不上浮进任一消费面） | 源码锚（`render.rs` + `api/mod.rs` 切片） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统 / 模型与契约文件（进程边界） | 真实 `TempDir` RAII + 真实 `std::fs`，不替身 | 全部用例 |
| `elements_of` / `load_contracts` / `render_all`（内部模块） | **真实组合，不 mock**——装配序即被测语义，替身会让「闸位早于 `load_contracts`」不可判 | 闸位与文案用例 |
| `load_contracts` 的「零调用」 | 不用替身：以**非法 schema 夹具**做等价桩（若被读即换错误变体），另加零写盘快照 | 闸序用例 |
| 系统时钟（`mtime`） | 真实读取 `std::fs::Metadata::modified()`，不 mock | 零写盘快照对拍 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs

> D-11：本节的「`ArchiDriftKind::AmbiguousOwner` 变体 doc 单行」与「`drift_severity` 函数 doc 承载理由」两条源码锚是绑定零 diff 的**前置证据**；`bindings.ts` / `bindings.zod.ts` 的字节 diff 归 `## 不可测试项` 的静态核对。

#### 待测功能

- `drift_severity(): `AmbiguousOwner` 的类别由 P2（`ImplementationUndeclared`）改 P1（`Contradiction`）⇒ 恒 `Error`，与 `element_has_code` 无关`
- `drift_severity()（函数 doc，非导出项）: 「两条成因同档、判据不识别成因」的理由只落此处；`ArchiDriftKind::AmbiguousOwner` 的变体 doc 保持既有单行（导出型枚举的变体 doc 是 `bindings.ts` 的 JSDoc 源，D-11）`
- `FixScope.ALL: 封闭九值常量，长度即红灯`
- `FixScope.as_str(): 九值线格式词（`elementExists` … `doc`）`
- `FixScope.layer(): 唯一派生点——四拓扑 / 五登记`
- `FixTarget.ALL: 封闭二值，顺序 `[Topology, Registry]` 即提示段固定序`
- `FixTarget.as_str(): 二值线格式词（`topology` / `registry`）`
- `drift_fix_scope(): 漂移七值 → `FixScope` 的七行映射（`match` 穷尽）`
- `api_fix_scope(): 契约十一值 → `FixScope` 的十一行映射（`match` 穷尽）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `drift_severity` | 正常 | `(AmbiguousOwner, false)` 与 `(AmbiguousOwner, true)` 均得 `Error`（P1 与元素事实无关） | 枚举 × 事实组合（1 值 × 2 事实） |
| `drift_severity` | 正常 | 其余六值与改前逐值相等（`undeclaredDependency` / `undeclaredApi` ⇒ `Warn`；`unfulfilledDeclaration` / `unusedDeclaration` ⇒ 随事实两档；`pathNotFound` / `noPath` ⇒ `Warn`） | 枚举迭代（6 值 × 2 事实 = 12 组合） |
| `drift_severity` | 异常 | 源码锚：`AmbiguousOwner` 不与 `ImplementationUndeclared` 同臂（防回退）；档位仍只经 `tier(principle, fact)` 一处派生 | 源码锚 |
| `ArchiDriftKind::AmbiguousOwner`（变体 doc） | 边界 | D-11 绑定锚：变体 doc 恰一行 `/// 同一最长前缀命中多个元素（归属不确定）`（与 HEAD 逐字相同，无句号）——无空 `///` 续行、无「成因」/「同档」/「P1」等理由句；`ArchiDriftKind` 的 `#[derive(… specta::Type)]` 与七个变体逐字不变 | 源码锚（`include_str!("report.rs")` 的变体 doc 切片） |
| `drift_severity`（函数 doc） | 正常 | 理由落点：函数 doc 含「两条成因同档」与「判据不识别成因」两句；同一理由在 `ArchiDriftKind::AmbiguousOwner` 的变体 doc 切片零命中（反向：补回变体 doc ⇒ 上一行红） | 源码锚（两处切片） |
| `drift_severity` | 边界 | `ArchiDriftKind::ALL` 仍七值（本变更零词表变化） | 枚举迭代（7 值） |
| `FixScope.ALL` | 正常 | 恰九值、无重复；逐值 `as_str()` 与名字一一对应且唯一 | 列表迭代（9 值） |
| `FixScope.ALL` | 异常 | 满员红灯：`ALL.len() == 9` 且与枚举声明体的变体数相等（新增 / 删除变体而未同步 `ALL` 即红）；`ALL` 逐值去重后长度不变（重复值不可绕过长度断言） | 集合断言 + 源码锚 |
| `FixScope.as_str` | 边界 | 九值线格式词恰为 `elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`（逐值等值断言） | 列表迭代（9 值） |
| `FixScope.as_str` | 异常 | 源码锚：`as_str` 的 `match` 零 `_ =>` 兜底臂、每臂返回字面量（零 `format!` / 零 `to_owned`）；九值词两两不等且全非空——出现第十值未补词面即编译期红 | 源码锚 + 集合断言 |
| `FixTarget.ALL` | 正常 | 恰二值、`as_str()` = `topology` / `registry`，顺序 `[Topology, Registry]`（固定序即 `FIX_HINT` 行序绑定） | 列表迭代（2 值） |
| `FixTarget.ALL` | 异常 | 顺序 / 长度锚：`ALL == [Topology, Registry]` 与 `FIX_HINT` 的行序绑定，调换即红；长度 ≠ 2 即红（多一层＝相位名或被退役的 `off` 档偷偷混入） | 集合断言 + 源码锚 |
| `FixTarget.as_str` | 边界 | 二值线格式词唯一且非空，且与 `FixScope::ALL` 的九值词集零重名（两层词面不混用） | 列表迭代（2 值） |
| `FixTarget.as_str` | 异常 | 源码锚：`match` 零 `_ =>` 兜底臂、二值词非空；与相位名集合（`plan` / `propose` / `apply` / `design` / `implement` / `review`）零交集（零相位名反向锚） | 源码锚 + 集合断言 |
| `FixScope.layer` | 正常 | 拓扑四值 `ElementExists` / `Kind` / `Hierarchy` / `Relation`；登记五值 `RelationApis` / `Path` / `Entry` / `Schema` / `Doc` | 列表迭代（9 值） |
| `FixScope.layer` | 边界 | 划分完备性：拓扑集 ∪ 登记集 == `ALL`（9 = 4 + 5）且交集为空 | 集合断言 |
| `drift_fix_scope` | 正常 | 七行逐行对表：`undeclaredDependency` / `unfulfilledDeclaration` → `Relation`；`unusedDeclaration` / `undeclaredApi` → `RelationApis`；`pathNotFound` / `noPath` / `ambiguousOwner` → `Path` | 枚举迭代（7 行） |
| `api_fix_scope` | 正常 | 十一行逐行对表：`apiEntryMissing` → `Entry`；`apiMissing` / `apiUndeclared` / `apiSignatureMismatch` / `apiUnexpected` / `apiShadowing` / `apiRefMissing` / `apiConstructorDeclared` / `schemaMissing` → `Schema`；`apiNestedCrossCrate` → `Hierarchy`；`docMissing` → `Doc` | 枚举迭代（11 行） |
| `drift_fix_scope` / `api_fix_scope` | 边界 | 按字段归属定档的两处对偶：`unfulfilledDeclaration`（拓扑）与 `unusedDeclaration`（登记）分属两层；`ambiguousOwner`（登记 `Path`）与 `apiEntryMissing`（登记 `Entry`）同层 | 单用例 ×2 |
| `drift_fix_scope` / `api_fix_scope` | 异常 | `match` 穷尽：源码锚断言两函数体内零 `_ =>` 兜底臂（新增 `kind` 即编译期红） | 源码锚 ×2 |
| `FixScope` / `FixTarget` | 异常 | 零线面四处：类型定义零 `Serialize` / `Deserialize` / `specta::Type`；序列化报告后 JSON 顶层键与条目键无新增；九值词面在报告 JSON 文本中零命中；`src/types/generated/**` 无对应键 | 源码锚 + 序列化往返 |
| `FixScope` / `FixTarget` | 边界 | D-7 导出面锚：`archi/src/lib.rs` 零新增逐名再导出（两枚举由 `infra/archi` 按 `archi::drift::report` 路径消费）；两枚举的 `pub` 可见性与 `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` 逐字不变 | 源码锚（`lib.rs` + `report.rs` 切片） |
| `FixScope` / `FixTarget` | 异常 | 零相位名：两枚举 `as_str` 集合与相位名集合（`plan` / `propose` / `apply` / `design` / `implement` / `review`）零交集 | 集合断言 |
| `api_fix_scope` | 正常 | `severity(…)` 的十一值映射逐值不变（本变更零契约判据增删） | 枚举迭代（11 值 × 2 事实） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 序列化器 | 真实 `serde_json`（线形即被测对象），不替身 | 零线面反向断言 |
| 判定上下文 / 元素事实 | 不构造——本文件全内存、零 IO、零判定；`element_has_code` 只作布尔入参逐值入表 | 档位用例 |
| 源码文本 | `include_str!` 取真实源文件字节（本仓既有先例），不另存副本 | `match` 穷尽与零派生反证 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs

#### 待测功能

- `check(): 扫描侧 findings 的落桶改由 `report::drift_severity(kind, false)` 走既有 `push_by_tier`（不再整体 `clone()` 进 `warnings`）⇒ `ambiguousOwner` 落 `errors[]``
- `drift::mod 模块头: 档位清单换面——`ambiguousOwner` 只在 P1（结构 / 自相矛盾）行，P2 行零命中`
- `derive_status(): 既有五值推导序（`skipped` → `errors` → `noChanges` → `warnings` → `clean`，`errors` 先于 `noChanges`）零改动`
- `passed(): 三合取（零结构错 ∧ `errors[]` 空 ∧ 无 `error` 档判据）零改动`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `check` | 正常 | 重复根模型（`Zeta` / `Alpha` 同 `path` + 一源文件）⇒ `errors[]` 恰 1 条且 `kind == AmbiguousOwner`；`warnings[]` 不含该条 | 单用例 |
| `check` | 正常 | 同模型 ⇒ `status == errors`、`passed() == false` | 单用例 |
| `check` | 正常 | 同候选集 3 文件 ⇒ `errors[]` 里仍是 **1 条**（聚合接管，逐文件不再各一条） | 列表迭代（3 文件） |
| `check` | 边界 | 零重复根模型 + 全 `docMissing`（`warn` 档）⇒ `errors[]` 空（零存量红），`ambiguousOwner` 零条 | 单用例 |
| `check` | 异常 | `ambiguousOwner`（`error`）与 `api_findings` 的 `error` 档条目共存 ⇒ `errors[]` 只含前者的条目数、判据臂仍独立（互不吞并） | 组合（2 臂） |
| `derive_status` | 正常 | 五值推导语料逐字保留（`skipped` / `errors` / `noChanges` / `warnings` / `clean` 各一例） | 枚举迭代（5 值） |
| `derive_status` | 异常 | 优先级冲突输入逐项：结构错非空 + `scanned_files == 0` ⇒ `errors`（结构错压过 `noChanges`）；`errors` 非空 + `warnings` 非空 ⇒ `errors`；`api_findings` 含 `error` 档 + `scanned_files == 0` ⇒ `errors`（不许退化成 `noChanges`） | 组合（3 冲突对） |
| `passed` | 正常 | 三合取逐项：结构错 / `errors[]` 非空 / `error` 档判据各单独打假；`warn` 档不打假 | 列表迭代（3 项） |
| `passed` | 异常 | 三合取互不掩盖：单项打假时其余两项为真（不误伤）；`warnings` 非空与 `api_findings` 的 `warn` 档条目不参与合取（全 `docMissing` 语料仍 `passed == true`）；`skipped` 报告三处皆空 ⇒ `passed() == true`（`skipped` 本身不打假，与 `status == errors ⟺ passed == false` 一致） | 列表迭代（3 打假 + 2 不打假 + 1 停摆） |
| `check` | 异常 | 源码锚：`findings` 不再整体 `clone()` 进 `warnings`；零 `match entry.kind` 临时分支（档位表只有一份副本） | 源码锚 |
| `check`（模块头） | 边界 | 源码锚：模块头的档位清单里 `ambiguousOwner` 只出现在 P1（结构 / 自相矛盾）行、P2 行零命中；「档位唯一来源 `report::drift_severity`」句逐字保留 | 源码锚（`drift/mod.rs` 切片） |
| `check` | 边界 | `ArchiDriftKind::ALL` 仍七值、`ArchiApiFindingKind::ALL` 仍十一值、`ArchiCheckStatus::ALL` 仍五值（零词表变化回归锚） | 枚举迭代（3 组） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 TOML / 源文件 / `config.json`） | 真实 `TempDir` 落盘，真实 `dto::graph_view` + 真实扫描组合，不替身 | 全部用例 |
| 系统时钟 / 文件摘要（进程边界） | 真实调用（`time` / `sha2`），仅断言形态与变化性，不 mock | 报告装配回归 |
| `scan` / `report`（内部模块） | 真实组合——分桶与档位单点的连线即被测语义 | 落桶用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs

> 聚合条目的 `message` 措辞在 `design.md` 的 Q-1 里仍为待定项 ⇒ 用例只断言「点名候选集全部 FQN + 文件计数」的可判事实，不逐字冻结整句；逐字措辞断言留给测试相位的用例定稿。

#### 待测功能

- `scan(): `Owner::Ambiguous` 分支在归属循环内按**候选集**聚组（`BTreeMap<Vec<String>, Vec<String>>`），循环结束逐组 push 一条 `ambiguousOwner`；`occurrences` 承载全部命中文件、不截断；`unmatchedFiles[]` 仍逐文件留痕`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `scan` | 正常 | 3 个文件命中同一候选集 ⇒ `findings` 里 `ambiguousOwner` 恰 **1 条**、`occurrences.len() == 3` | 列表迭代（3 文件） |
| `scan` | 正常 | 同用例 ⇒ `unmatched_files.len() == 3`（事实投影不聚合） | 列表迭代（3 文件） |
| `scan` | 正常 | 两个不同候选集各命中 2 文件 ⇒ 恰 2 条，每条 `occurrences` 长度 2 | 列表迭代（2 组） |
| `scan` | 边界 | 单文件命中一个候选集 ⇒ 1 条 + 1 occurrence（聚合不吞掉唯一一条） | 单元素 |
| `scan` | 边界 | 组内序 = 命中文件字典序、组间序 = 候选集字典序（同一输入两次扫描，`findings` 逐值相等） | 确定性对拍 |
| `scan` | 边界 | 50 文件同候选集（超大列表）⇒ 1 条 + 50 `occurrences`（不截断） | 超大列表 |
| `scan` | 异常 | 候选集含 3 个 FQN ⇒ `message` 点名全部三个；`from` / `to` / `gate` 恒 `None`；`line = 0`、`specifier = None`、`type_only = false` | 单用例 |
| `scan` | 边界 | `Owner::None`（真无主）文件 ⇒ 零 `findings`、仍进 `unmatchedFiles[]`（不进聚合） | 单用例 |
| `scan` | 边界 | 零源文件 / 全排除 ⇒ 零 `findings`、零 `unmatchedFiles` | 空容器 |
| `scan` | 正常 | 既有「同长多命中 ⇒ 一条留痕 + `unmatchedFiles` 含该文件」用例改写为聚合口径后，其余断言（`scannedFiles` / `matched` / `excluded` / 边数）逐字保留 | 回归锚 |
| `scan` | 异常 | AC-14 反向锚：源码零「按成因分档」的第二个判据（`scan/mod.rs` 对 `ambiguous` 的候选集来源不做特判；`Owner::Ambiguous` 与 `FileTreeMark::ambiguous` 词面逐字保留） | 源码锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件（源文件 / 模型） | 真实 `TempDir` + 真实 `ignore::WalkBuilder`，不替身 | 全部用例 |
| `OwnerIndex` / 两套解析器 | **真实组合**——归属判定与聚合键（候选集）同源即被测语义；替身会造出第二份归属 | 聚合用例 |
| 取消信号 | 真实 `foundation::cancel::CancelFlag` 原子，不替身 | 聚合用例（既有装置沿用） |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/warnings_test.rs

#### 待测功能

- `upsert_warnings(): 参数 +1（`model: &Model`，零额外读盘）；判据由五条扩为六条——第 6 条判跨元素根冲突（`AmbiguousOwner` / `warn`），事实投影 = 「模型除本元素」∪「写后重解析的本元素」`
- `delete_warnings(): 回归锚（本变更零改动；`delete` 动作不产第 6 条）`
- `EditWarning: 三字段形状零改动（`kind` / `severity` / `message`）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `upsert_warnings` | 正常 | 本元素 `path` 与模型里另一元素归一后同根（且 `changed` 含 `path`）⇒ 恰 1 条，`kind == "ambiguousOwner"`、`severity == "warn"`，`message` 点名两侧 FQN 与归一根 + 处置出口 | 单用例 |
| `upsert_warnings` | 正常 | 三方共根（本元素 + 两元素）⇒ 仍恰 **1 条**（按冲突根一条，不按对端 FQN 展开） | 列表迭代（3 元素） |
| `upsert_warnings` | 边界 | 零冲突模型 ⇒ 零条（其余既有判据亦不触发时） | 单用例 |
| `upsert_warnings` | 边界 | 只改 `summary` / `metadata` / `doc` / `api`（`changed` 不含 `path` / `kind`、`created = false`）⇒ 零条（归入既有 `path_induced`） | 列表迭代（4 字段） |
| `upsert_warnings` | 边界 | 本元素自身多条 `path` 且其中一条重复声明 ⇒ 零条（同元素重复不误报） | 单用例 |
| `upsert_warnings` | 边界 | `created = true`（视为全字段）⇒ 冲突仍产一条 | 布尔组合（true / false） |
| `upsert_warnings` | 异常 | 写后视图双向（D-2）：①模型旧 `path` 无冲突、写后新 `path` 有冲突 ⇒ 报；②模型旧 `path` 有冲突、写后 `path` 已改开 ⇒ 不报 | 组合链路（2 方向） |
| `upsert_warnings` | 边界 | `model` 为空模型（仅本元素）⇒ 零条；`model` 含非法形态 `path`（`/abs`、`..`）⇒ 跳过不 panic | 空容器 / 非法值 |
| `upsert_warnings` | 边界 | 超长 `path`（>1000 字符）与特殊字符（`\n` / emoji）⇒ `message` 可装配、不 panic | 超长串 / 特殊字符 |
| `delete_warnings` | 正常 | 第 6 条不覆盖 `delete` 动作：删掉一侧根即解法，`delete_warnings` 签名与判据逐字不变；只有孤儿接口一条 | 回归锚 |
| `delete_warnings` | 异常 | 边界逐形态：删除一侧根（另一元素仍声明该 `path`）⇒ 零 `ambiguousOwner`；`fqn` 无 schema 在盘 ⇒ 空 `Vec`；`fqn` 为空串 / 不存在 ⇒ 空 `Vec` 且零 panic | 列表迭代（3 形态） |
| `EditWarning` | 正常 | 三字段形状零改动：第 6 条走同一形状（`kind` / `severity` 仍 `&'static str`、`message` 仍 `String`），零新增字段 | 单用例 |
| `EditWarning` | 异常 | 反向形状锚：第 6 条不追加第四字段（仍恰 `kind` / `severity` / `message`）；`kind` / `severity` 持有枚举 `as_str` 的 `&'static str`（写面零第三份 `String` 词表）；序列化后条目键集恰三键——多一键即红 | 源码锚 + 序列化键集 |
| `upsert_warnings` | 正常 | 既有五条判据条件 / `kind` / `severity` 逐字保留：`noPath`、`pathNotFound`（逐缺席项一条）、`docMissing`（只由 `created` 诱发）、`apiUnexpected`（`api = none` + schema 在盘）、删除后孤儿接口 | 列表迭代（5 判据） |
| `upsert_warnings` | 正常 | 降噪不变式逐字保留：`kind` 集合 ⊆ `changed` 诱发集合；两类归因互不串门 | 列表迭代（既有语料） |
| `upsert_warnings` | 边界 | 本地 `drift_severity()` 仍返回 `warn`，注释改为「写面只提示不阻断是设计选择」（不再声称「因为报告也 `warn`」）；文档头由「五条」改为六条口径（现措辞「六个词」亦可） | 源码锚 |
| `upsert_warnings` | 异常 | AC-3 反向锚：`edit/` 目录零 `drift::check` 引用、零 `scan` 引用、零第二套 `load_model` 读盘（模型由入参注入） | 源码锚 |
| `upsert_warnings` | 正常 | 机械补参后语义零变化：既有 35 个调用点 + 1 处单一定义断言全部补 `model` 实参（含「不读模型恒可调用」一例改写为「读模型仍恒可调用」） | 全文件随动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 磁盘上的模型 / 契约 / 源文件（进程边界） | 真实 `TempDir` + 真实 `std::fs`；`Element` 由真实 `TomlParser::parse` 取得（不手搓残形） | 全部用例 |
| `Model` 入参 | **真实类型直接构造**（结构体字面量 / 真实解析结果），不替身——判据读的就是它的字段 | 第 6 条全部用例 |
| `crate::drift::report` 的词表单点 | 真实枚举与函数（`kind.as_str()` / `severity`），不 mock | `kind` / `severity` 断言 |
| `duplicate_root`（内部模块） | **真实调用**（不 mock）——本变更的全部意图就是让写面复用同一判据 | 第 6 条全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs

#### 待测功能

- `plan_element_upsert(): `:466` 的 `upsert_warnings` 调用实参补 `model`（该函数开头已持有 `model`，零新读盘）；`WriteOutcome` 字段面与其余零改动`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `plan_element_upsert` | 正常 | 模型含跨元素同根、写回该元素 ⇒ 返回的 `WriteOutcome.warnings` 含一条 `ambiguousOwner`（写面走通用例的 `warnings` 集合按新判据复核） | 单用例 |
| `plan_element_upsert` | 正常 | 其余 `plan_*` / `apply_*` 与自证链（渲染 → 重解析取计数 → 回填 → 重解析自证 → 回读）逐字保留 | 回归锚（既有语料） |
| `plan_element_upsert` | 边界 | 同模型下只改 `summary`（`path_induced` 假）⇒ `warnings` 零条（第 6 条不被非路径字段诱发） | 单用例 |
| `plan_element_upsert` | 异常 | 源码锚：函数体内零第二次 `load_model`（复用开头已装载的 `model`，零额外读盘） | 源码锚 |
| `plan_element_upsert` | 正常 | 2 处机械随动（1 个调用点 + 1 处 `fn` 类型断言）编译通过且断言语义零变化 | 全文件随动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区文件（模型 TOML / 源文件） | 真实 `TempDir` + 真实 `toml_edit` + 真实 `TomlParser` + 真实 `ModelGraph`（既有装置沿用） | 全部用例 |
| 文件哈希 | 真实 `drift::file_hash_of`，不替身 | 既有乐观锁用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs

> 本节承载 AC-8 的 crate 级词汇封闭性回归锚（`tests/vocabulary_test.rs`，本变更**零改动**；若受 `upsert_warnings` 签名改动牵连编译，只做机械随动、不改任何断言）。同一模块根下的契约面操作 `is_fqn` / `is_identifier` 的形态语料由本表的 `paths_test.rs` 段承载，本节不重复；下列条目取自 `proposal` 的 AC-8 与 `design.md`「零 delta 的能力」表，不取自源码导出声明。**零变化面**：本节全部断言落地后 MUST 零 diff——四组 `ALL` 的冻结长度 `9` / `7` / `11` / `2` 与逐位序逐字不变，即 AC-8「零词表变化」的证据。

#### 待测功能

- `DiagnosticKind::ALL: 结构诊断九值封闭——进程内诊断面 / DTO 投影串 / 枚举全值词表三面相等，缺一值即点名缺失（本变更零改动）`
- `ArchiDriftKind::ALL: 漂移判据七值封闭——逐位序与词面零漂移、`serde` 线形与 `as_str` 一致、crate 根再导出面同源（本变更零改动）`
- `ArchiApiFindingKind::ALL: 契约判据十一值封闭——`ALL` / `as_str` / `serde` 线形三面对拍、往返相等、退役词零残留（本变更零改动）`
- `ApiFindingSeverity::ALL: 档位二值封闭——`warn` / `error`，`severity(kind, has_code)` 的返回值恒落其上（本变更零改动）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `DiagnosticKind::ALL` | 正常 | 全词汇语料（九类结构诊断各一坏点）⇒ 三面词汇集相等，且 `ALL.len() == 9`（枚举全值数 == 词表条目数） | 集合对拍（9 值） |
| `DiagnosticKind::ALL` | 边界 | 值域封闭：`ALL` 逐值词面与 `serde` 线形一致、去重后长度不变；空模型与停摆态（`diagnostics` 非空）可区分且无布尔停摆位 | 列表迭代（9 值）+ 空容器 |
| `DiagnosticKind::ALL` | 异常 | 语料只含 8 类（抹掉 `orphanHierarchy`）⇒ 集合不等即红，错误消息点名缺失词汇；对照臂（全量语料）无缺失 | 集合差（1 缺失） |
| `ArchiDriftKind::ALL` | 正常 | 七值逐位序与词面不变、`serde` 往返逐值相等；crate 根再导出面同源（`archi::ArchiDriftKind::ALL.len() == 7`） | 列表迭代（7 值） |
| `ArchiDriftKind::ALL` | 边界 | 七词两两不等、camelCase 形态（首字符小写、零分隔符）；crate 内退役标识符（观察项一族）在定义面 / crate 根再导出面 / 判定装配面三处零命中 | 源码锚 ×3 |
| `ArchiDriftKind::ALL` | 异常 | 出现第八值或词面漂移 ⇒ 长度断言与逐位序断言同时红（「长度即红灯」）；词汇外形态反序列化即 `Err`（`Declared` / `NONE` / `none ` / `off` / `""` 逐形态） | 枚举 N+1 |
| `ArchiApiFindingKind::ALL` | 正常 | 十一值 `ALL` / `as_str` / `serde` 线形三面对拍、往返逐值相等；首项仍 `apiEntryMissing`（词序零漂移） | 列表迭代（11 值） |
| `ArchiApiFindingKind::ALL` | 边界 | 十一词两两不等；`doc` 组只剩 `docMissing`、`schema` 组单成员 `schemaMissing`；退役词（`docNotFound` / `apiDocMissing` / `apiReexportDrift`）零残留 | 集合断言 |
| `ArchiApiFindingKind::ALL` | 异常 | 出现第十二值或退役词回潮 ⇒ 长度 / 残留断言红；`entry` 不派生词表（四级词集里零 `entry` 字样——开放值域不进封闭集） | 枚举 N+1 |
| `ApiFindingSeverity::ALL` | 正常 | 二值 `warn` / `error`；`severity(kind, has_code)` 十一值 × 两事实的返回值恒落在 `ALL` 上 | 枚举迭代（11 × 2） |
| `ApiFindingSeverity::ALL` | 边界 | 零第三档残留（`off` / `info` / `fatal` / `silent` 在词面集合零命中） | 集合断言 |
| `ApiFindingSeverity::ALL` | 异常 | 出现第三档 ⇒ `len() == 2` 断言红；`severity` 返回词汇外值 ⇒ 闭合断言红（档位是「类别 × 元素事实」的函数，不得脱出二值） | 枚举 N+1 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 临时工作区（进程边界） | 真实 `std::env::temp_dir()` + `TempDir` RAII + 真实 `std::fs`（crate 无 dev-dependency，沿用本文件既有装置），不替身 | 九类诊断语料 |
| `serde_json` | 真实序列化 / 反序列化（线形即被测对象），不替身 | 词面与线形对拍、往返 |
| `parse::parse_dir` / `ModelGraph::build` / `dto::*`（内部模块） | **真实组合，不 mock**——三面同源即被测语义，任一层替身都会抹掉判据 | 三面词汇集相等 |
| 源码文本 | `include_str!` 取真实字节（`../src/drift/report.rs` / `../src/lib.rs` / `../src/drift/mod.rs` / `../src/dto.rs`），不另存副本 | 退役词零定义、零再导出 |

### packages/desktop/src-tauri/crates/infra/archi/ -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs

#### 待测功能

- `fix_hint(): 取段判据由「按桶」改为「收集 `errors` ∪ `warnings` ∪ `api_findings` 的 `*_fix_scope(kind).layer()` 集合，按 `FixTarget::ALL` 固定序取段」`
- `FIX_HINT（常量 doc 与段序）: 文档注释把段名对齐 `FixScope` 的两层（拓扑层 / 登记层）且零相位名；仍一个常量两段，行序与 `FixTarget::ALL` 绑定`
- `file_stem(): 契约面操作（本变更零改动）——时间戳 → 报告文件名主干（只保留 ASCII 数字与 `T` / `Z`，空输入退化 `report`）`
- `LocalArchiCheck: 契约面类型（本变更零改动）——门禁执行体；`fix_hint` / 处置提示的装配经它，判定与定级不在其中`
- `LocalArtifactGenerate::run(): 渲染 `Err`（含新增的元素根重复 `Err`）折叠成一条 `diagnostics`（非空即走定向反馈边），零写盘`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `fix_hint` | 正常 | 只含 `pathNotFound`（`warn`，`Path` → 登记）⇒ **只出登记段**、拓扑段零命中（AC-6 ①，改前会红即缺陷证据） | 单用例 |
| `fix_hint` | 正常 | 只含 `undeclaredDependency`（`Relation` → 拓扑）⇒ 只出拓扑段 | 单用例 |
| `fix_hint` | 正常 | 只有 `ambiguousOwner`（升档后落 `errors[]`、`Path` → 登记）⇒ 只出登记段（不因在 `errors` 桶而被判成拓扑） | 单用例 |
| `fix_hint` | 正常 | 混合（`pathNotFound` + `undeclaredDependency` + `docMissing`）⇒ 两段各恰一次 | 列表迭代（3 判据） |
| `fix_hint` | 边界 | 仅模型结构错（`errors` / `warnings` / `apiFindings` 皆空）⇒ 两句皆无，结构错仍单列 | 单用例 |
| `fix_hint` | 边界 | 只含 `apiNestedCrossCrate`（`Hierarchy` → 拓扑）⇒ 只出拓扑段（判据的自然结果，不作 spec 承诺） | 单用例 |
| `fix_hint` | 边界 | `clean` / `skipped` / `noChanges` 三态 ⇒ 两句皆无且逐字文案不变 | 枚举迭代（3 态） |
| `fix_hint` | 异常 | 取段零桶推断：`apiFindings` 空而 `errors` 只有 `ambiguousOwner` ⇒ 拓扑段缺席（若按桶判会错出拓扑段） | 单用例 |
| `fix_hint` | 异常 | 有界性逐字保留：逐条按元素对聚合成一行、至多两处 `file:line`、超长仍被 `MAX_REPORT_CHARS` 截断并留尾注 | 超大报告 |
| `fix_hint` | 异常 | 单源锚：`const FIX_HINT` 恰一处、两句字面量各恰一次、零 `FIX_HINT_TOPOLOGY` / `FIX_HINT_REGISTRY` 第二份常量 | 源码锚 |
| `fix_hint`（`FIX_HINT` 文档注释） | 边界 | 源码锚：常量声明处的 doc 含「拓扑层」「登记层」两层名且零相位名（`plan` / `propose` / `design` / `apply` / `implement` / `review` 等）；常量仍一个、行序 = `FixTarget::ALL`（拓扑段在前） | 源码锚 |
| `LocalArtifactGenerate::run` | 异常 | 重复根模型 ⇒ `ArtifactGenerateOutcome.diagnostics` 恰 1 条且含「元素根重复」、`written` / `unchanged` 空、`fault` 为 `None`（非 `Terminal`） | 单用例 |
| `LocalArtifactGenerate::run` | 正常 | 同模型下生成物目录字节快照与运行前相等（零写盘），且 `ARCHITECTURE` 生成物零新增 | 快照对拍 |
| `LocalArchiCheck` | 正常 | 端口三态分派（`passed` / `diagnostics` / `fault`）与 `failed(vec![…])` 载荷形状零改动（AC-10 两臂分派零改动） | 回归锚 |
| `LocalArchiCheck` | 异常 | 执行体的失败面：判定或报告落盘 `Err` ⇒ 端口走 `fault` 臂，MUST NOT 折成 `passed` 或 `diagnostics`；同报告下门禁布尔只读 `passed()`（执行体零第二份判据）；零状态（两次构造 / 跨线程共享下结论逐值相等） | 单用例 + 源码锚 |
| `file_stem` | 正常 | 契约面回归锚：`""` → `report`；`2026-10-20T08:31:12Z` → `20261020T083112Z`；非法字符剔除（含 `:`）逐值不变 | 列表迭代（3 边界 + 1 正常） |
| `file_stem` | 异常 | 边界逐形态：`"::::"` → `report`（过滤后为空即退化）；`"../../etc/passwd"`、`"2026-10-20\\08:31:12"` ⇒ 输出只含 ASCII 数字 / `T` / `Z`（零 `/`、零 `\`、零 `:`，不可越出报告目录）；Unicode（`"二〇二六"`）⇒ `report`；超长串（>1000 字符）不 panic | 列表迭代（6 形态） |
| `槽位不进outcome且passed派生单点`（**存量用例改写**，`runner_test.rs` 既有） | 边界 | 第三锚 `source.contains("report.api_findings.is_empty()")`（按槽位空否推断取段）**随判据退役**：改段的取舍已由 `layer_hit` 逐条取层接管，旧锚钉的是改前形态、MUST 删除并改写为可执行的形态化锚——`report.api_findings.iter()` 出现在 `layer_hit` 内、且与 `api_fix_scope(` / `drift_fix_scope(` / `FixTarget::ALL` 同处一函数（零 `is_empty()` 槽位推断）。第一锚 `!source.contains("api_findings[")` 的锚体保留、理由串由「只判槽位空否」改写为「逐条只取层（`api_fix_scope(kind).layer()`），不做第二套判定」；第二锚 `let passed = report.passed();` 逐字保留。同文件 `实现体与常量零新增分支` 的 `matches("api_findings").count() == 1` 与 `!contains("ArchiApiFinding")` 两锚零改写（实现变更后 `api_findings` 仍恰一处出现、零契约判据类型引用） | 源码锚（存量用例 1 例改写 + 2 锚保留） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 / 源文件 / 报告目录） | 真实 `tempfile::TempDir` + 真实 `archi::drift::check`（同源即被测语义，零第二套判定） | 全部取段用例 |
| `foundation::layout` 的报告槽位 | 真实派生（既有先例），不替身 | 报告路径断言 |
| 取消信号 / 执行器 | 真实 `CancelFlag` + 本 crate 既有的手写 `block_on`（零 tokio），不替身 | runner 用例 |
| 失败面注入 | 以「目录位置普通文件占位」注入 IO 失败（进程边界真实、零桩），沿用既有手法 | 写盘失败降级用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs

> `Backend.Infra.AgentRuntime` 无契约面（`api = none`，`.schema.json` 与 `.md` 均不在盘），`design.md` 的「公共函数 / API」子表亦未声明本模块变更；下列条目**不取自源码导出声明**，取自 `proposal` 的 AC-9（工具面语义）与 `design.md`「修改文件（测试文件）」表的两行。

#### 待测功能

- `archi_generate(): 重复根模型下 `workspace_render` 的 `Err` 折成 `is_error`，零写盘且 `written` 键缺席（不是空数组）`
- `archi_api(check): 同模型下 `is_error` 且文案含「元素根重复」`
- `archi_element(): `warnings[]` 可出现第六种 `kind`（`ambiguousOwner`），工具面零裁剪零重定档`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_generate` | 异常 | 模型含两元素同根 ⇒ 工具返回 `Err`（`is_error`），文案含「元素根重复」与两侧 FQN | 单用例 |
| `archi_generate` | 异常 | 同模型 ⇒ 注入的 writer 端口零回传、生成物目录字节与 `mtime` 快照前后相等（零写盘） | 快照对拍 |
| `archi_generate` | 边界 | 同模型 ⇒ 响应体无 `written` 键（缺席而非空数组） | 键缺席断言 |
| `archi_api` | 异常 | 同模型、`action = "check"` ⇒ `is_error` 且文案含「元素根重复」（与 `archi_generate` 同文案源） | 单用例 |
| `archi_element` | 正常 | upsert 造成跨元素同根（模型里已有共根元素）⇒ 响应 `warnings[]` 含一条 `kind == "ambiguousOwner"`、`severity == "warn"`（工具面零裁剪） | 单用例 |
| `archi_element` | 异常 | 对端 `path` 是非法形态（`/abs` / `..`）⇒ 零 `ambiguousOwner`（第 6 条跳过非法形态）、既有五条判据照常；写闸拒收（`kind` 非法 / 必填字段缺失）⇒ 工具 `Err` 且模型字节零变化（写没发生 ⇒ 无第 6 条可报） | 列表迭代（2 形态） |
| `archi_element` | 正常 | 既有五类 `warnings` 与 `written` / `counts` 字段面逐字保留；工具入参 schema 与描述零改动 | 回归锚 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 工作区（模型 / 契约 / 源文件） | 真实 `tempfile::TempDir` + 真实 `archi::dto` 投影（既有装置沿用） | 全部用例 |
| `ArtifactWriter` 端口（作为被测 API 显式注入依赖传入） | 用既有测试替身回传 `written` 列表（唯一允许的替身，端口即边界） | 零写盘与 `written` 缺席用例 |
| 工具结果上限 | 真实 `tools::cap_result`（30 KB 上限即被测契约），不替身 | 既有回归用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs

> `Backend.Infra.AgentRuntime` 无契约面（`api = none`）；本节的被测单元是 `archi_knowledge.rs` 的拼装与它内嵌的**知识骨架文本**（`archi-knowledge.md`），断言面是骨架与 `archi::drift::report::FixScope` 的可指对应（AC-7）；条目取自 `proposal` 的 AC-7 与 `design.md` C3 / C8，不取自源码导出声明。

#### 待测功能

- `archi-knowledge.md「拓扑与登记两层」：七个字段族与 `FixScope` 名字集逐对可指（元素 / `kind` / 层级 / 关系 / `path` / `entry` / 关系上的名字）`
- `archi-knowledge.md「三资产分工」：`Schema` / `Doc` 两份资产可指认`
- `archi-knowledge.md`：`desc` / `summary` / `metadata` 是零判据对象（留在拓扑列、不入 `FixScope`）`
- `archi-knowledge.md` 完整性：`FixScope::ALL` 每值 `as_str` 在骨架里至少一处可指认（新增 scope 未补映射即红）
- `archi-knowledge.md` 结构：六段结构与既有体量门限逐字保留（骨架字节零变化）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 骨架七字段族 | 正常 | 逐对断言：元素 ↔ `elementExists`、`kind` ↔ `kind`、层级 ↔ `hierarchy`、关系方向 ↔ `relation`、`path` ↔ `path`、`entry` ↔ `entry`、关系上选用的名字（`apis`）↔ `relationApis`——每对的骨架串与 `as_str` 词同时命中 | 列表迭代（7 对） |
| 骨架七字段族 | 异常 | 反向逐对：命中面限定为「拓扑与登记两层」段的切片（`## 拓扑与登记两层` 至下一 `## `），段内缺该族任一侧（骨架串 / `as_str` 词）即红并点名该族——别段的偶然命中不替代段内命中 | 列表迭代（7 对 × 2 侧 + 段切片） |
| 骨架三资产 | 正常 | `Schema` ↔「schema（唯一凭据）」、`Doc` ↔「md 答理由」在「三资产分工」段内可指认 | 列表迭代（2 资产） |
| 骨架三资产 | 异常 | 段定位反向锚：`Schema` / `Doc` 的可指认位置 MUST 落在「三资产分工」段内的对应句——该段切片内缺任一资产即红；拓扑四值词面在该切片内零出现（资产不进拓扑列） | 列表迭代（2 资产 + 4 拓扑词 + 段切片） |
| 零判据三字段 | 异常 | `desc` / `summary` / `metadata` 在 `FixScope::ALL` 的 `as_str` 集合中零命中（含大小写变体） | 列表迭代（3 字段） |
| 零判据三字段 | 异常 | 三字段仍留在骨架「拓扑与登记两层」段（零判据对象但不改写骨架） | 列表迭代（3 字段） |
| 骨架完整性 | 正常 | 正向闭包：`FixScope::ALL` 每值 `as_str` 在骨架里至少一处可指认 | 列表迭代（9 值） |
| 骨架完整性 | 异常 | 闭包的反向面：逐值扫描后任一 scope 值零命中即红并列出缺失清单（「新增 scope 未补映射即红」）；`ALL` 之外的层级词（`topology` / `registry`）不作为可指认命中（骨架说的是两层，不是枚举值） | 列表迭代（9 值 + 2 伪词） |
| 骨架字节 | 边界 | `include_str!` 取真实字节：体量双门限冻结值逐字不变（骨架 ≤ 2029 B / 全文 ≤ 2229 B，LF 归一后测量；实测 2022 / 2211）；零新增导出名 | 单用例 |
| 骨架结构 | 正常 | 既有六段结构与「零语法教学」「零结构诊断可执行词」等断言逐字保留 | 回归锚 |
| 骨架结构 | 异常 | 结构超限即红：`## ` 节标题集合不足六段或出现重复标题 ⇒ 红；出现导出名形态（`pub ` / `::` / `fn `）或占位形态（`<>` / `{{`）⇒ 红；结构诊断线面词（`cycle` / `orphanHierarchy` 等可执行词）在场 ⇒ 红 | 列表迭代（3 门限） |
| 骨架可指认 | 边界 | 每个 scope 词的命中位置落在「拓扑与登记两层」或「三资产分工」段内（不靠正文任意处偶然命中） | 列表迭代（9 值） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 知识骨架文本 | `include_str!("archi-knowledge.md")` 取编译期内嵌的真实字节（禁测试内复制副本），不 mock | 全部用例 |
| `archi::drift::report::FixScope` | 真实枚举（`ALL` / `as_str`），不 mock | 全部用例 |
| `knowledge()` 拼装 | 真实 `build` + 真实 `foundation::layout` 派生（既有装置），不 mock | 体量与指路回归 |

## 不可测试项

| 对象 | 原因 | 本变更的替代判据 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` | 本变更只加 `ApiError::Element` 的 doc 一行（零新变体、零行为面）；`design.md` 的「修改文件（测试文件）」表**未列** `api/mod_test.rs`，补断言会越出 AC-12 的改动集 | AC-8 的「`ApiError` 三值」由既有 `api/mod_test.rs` 的存量断言承接（零改动即证据）；doc 句子不进用例 |
| `packages/desktop/package.json`（`version` +1 patch） | 配置面改动，无运行时可断言行为；本仓无版本断言测试 | AC-12 的静态核对（`git status` 改动集 + `src-tauri/Cargo.toml` 逐字不变） |
| `openspec/changes/element-root-uniqueness/specs/**`（八本 delta，AC-11） | spec 文档形态（整段拷贝、scenario 数、`## Module Contract`、矩阵落在 delta 块内）不是代码行为，无测试运行器可断言 | AC-11 的静态核对；本条**不转交**给任何桌面端工具，如实记为无单元测试 |
| `openspec/changes/element-root-uniqueness/reports/archi-readings-post-landing.md`（AC-13 读数留痕） | 盘面读数与「门禁首跑」是运行环境事实，且按 AC-13 要求**不得**把「重复根为 0」写成 crate 语料断言——写成测试即违反该条 | 留痕文件已落「判据面实测 + 本相位读数」两段；「门禁首跑」列待回填；读数不固化进任何测试 |
| `.dev-team/architecture/models/Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md`（契约资产，AC-12） | 模块文档是 prose 承载理由，无运行时可断言行为；`design.md` 的测试文件表未列读这两份文档的测试 | 静态复核：`Archi.md` 的两句（写面事实来源 / 导出型类型 doc 属线面文本）在场、全文零导出名与零相位名；`ArchiRuntime.md` 零追加；两份 `.schema.json` 零改动 |
| `packages/desktop/src/types/generated/**`（含 `bindings.ts` / `bindings.zod.ts`）/ `.i.*` / `INDEX.toml` / 两份 `.schema.json` / 六个 `graph/model/*.toml`（AC-8 零 diff 面） | 「零 diff」是关于工作树字节的事实，不是被测函数的行为；本仓无把生成物快照当断言的用例（渲染金样测试本变更零改动、零渲染改动） | AC-8 的静态核对（`git diff --stat` 零输出；`bindings:export` 若运行必须幂等）；`bindings.ts` 的 JSDoc 源由 `report_test.rs` 的「`AmbiguousOwner` 变体 doc 单行」源码锚前置钉住（D-11）——锚绿则再生文本不变，字节 diff 仍归静态核对；渲染金样测试与 `tests/vocabulary_test.rs` **零改动**即回归证据 |
| `.../core/archi/src/api::artifact_check` 与命令层生成（AC-2 四条消费路径中的两条） | 两条路径都是 `workspace_render` 的透传（`diff::compare → workspace_render` / 命令层直接调用），本变更零改动；`design.md` 的测试文件表未列 `api/mod_test.rs` 或命令层测试，补断言会越出 AC-12 的改动集 | 由 `render_test.rs` 的闸用例（同一函数语义）+ `archi_tool_test.rs` 的 `archi_generate` / `archi_api check` 两例间接背书；命令层零 diff 归 AC-12 静态核对 |
| AC-10 的反馈边实际拉起（executor 会话内 `FeedbackLoop` 增量） | `proposal`「不含」①②明文声明：反馈边拉起行为**未做端到端演练**；`crates/core/orchestration/src/**` 本变更零改动 | 由 `failed(vec![…])` 分支的单测背书（本设计 `runner_test.rs` 的 `LocalArtifactGenerate::run` 两例：`diagnostics` 恰一条 + 零写盘），`ArchiCheck` 两臂分派由既有回归锚覆盖 |
| `.../core/archi/src/api/paths.rs` 的「crate 外零命中」与 `.../edit/warnings.rs` 的「零 `drift::check` 引用」 | Rust 无「断言某名字在本 crate 外无引用」的运行期手段，只能读源码文本 | 以 `include_str!` 源码锚断言（`paths_test.rs` / `warnings_test.rs` 各一例）+ `archi_api check` 的契约面对拍：`.schema.json` 未登记 `duplicate_root` / `FixScope` 是**接口面登记口径**，不是 Rust 可见性——`duplicate_root` / `RootConflict` 为 `pub(crate)`（crate 外零命中），`FixScope` / `FixTarget` 为 `pub` 但只被 `infra/archi` 经 `archi::drift::report` 消费（D-7），两者都不进模型接口 |
