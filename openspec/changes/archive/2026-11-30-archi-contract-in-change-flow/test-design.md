# 测试设计: archi-contract-in-change-flow

> **变更**: `archi-contract-in-change-flow`（契约面接进流程的五个接口：生成面信任声明 / 确定性生成步 / 类型继承 / 测试派生与覆盖率归因 / 一致性判据）
> **角色**: test-design-planner
> **输入**: 本目录 `proposal.md`（14 条 AC）/ `design.md`（组件 C1–C14、DD-1…DD-20、公共函数 / API 表、类型定义表、测试文件影响表）/ `specs/` 八份 delta / `tasks.md`；本目录 `test-design.md` 此前不存在（design Q-5）。
> **范围**: 只设计单元测试范围与公共 API 签名；不写测试命令细节。静态脚本（`cargo fmt` / `cargo clippy` / `bindings:export` / `archi_generate` 重跑 / `git status` / corpus golden 的机械重写）由桌面端执行，本相位不重复执行、不复制命令串。
> **模型面**: 零 delta——不写 `.dev-team/architecture/graph/**`、不改 12 份 `.schema.json`。被测文件分属 `Backend.Core.Archi` / `Backend.Core.Orchestration` / `Backend.Core.Workflow` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell` 与前端 `Desktop.Views.Changes`；跨元素用例按「链路发起方」挂靠（`render_all` / `walker` / `LocalArtifactGenerate` / `change_flow`），不新建集成测试章节。
> **被测清单来源**: `design.md`「变更清单 - 修改文件」表 23 行（新增文件 0 行）+「测试文件」影响表。其中 20 行落 per-file 章节；3 行（`infra/archi/src/lib.rs` 的单行再导出、`package.json` 的版本纪律、`Archi.md` 的措辞核对）与生成物 / corpus golden / spec delta 落 `## 不可测试项`。
> **测试框架与测区（实测）**: `packages/desktop` 为 Tauri 2 + React 19。后端是 Rust 2021 workspace，运行器 `cargo nextest run --workspace`（rustc 内建 harness），无外部断言库——断言一律 `assert!` / `assert_eq!` / `assert_ne!` 带中文失败消息，异步用例 `#[tokio::test]`；测试文件共置兄弟文件 `<源文件主干>_test.rs`，扩展名恒 `.rs`，由父模块内 `#[cfg(test)] mod <stem>_test;` 挂载（`api/mod.rs` 尾部即有 `mod paths_test;` / `mod mod_test;` / `mod check_test;` 等挂载行）。前端是 vite-plus（`vp test`，`vite-plus/test` 提供 `describe` / `expect` / `it` / `vi`），测试文件共置兄弟文件 `<源文件主干>.test.ts(x)`，组件断言用 `@testing-library/react`。
> **夹具惯例（复用、零新造）**: Rust 侧临时根用 `api/mod_test::TempDir`（`paths_test` 另有自建 `TempDir`，二者都是 std 实现，本 crate 无 dev-dependency）；接口定义手写文本经 `mod_test::{prepare, mirrored_schema_text, reexport_def}` 真实投影（`Contract::from_schema`，不过滤、不替身）；源码自证用 `include_str!("<源文件>")`；fake runner 沿 `port_test` 的捕获式替身 + `steps_test` 的 `TestDb` 种子；walker 链路沿既有 `ToolStepPort` / `WorkerAgentPort` 假实现（`walker_test` 内 `with_archi_check` 同址新增 `with_api_generate`）。前端侧沿 `run-state.test.ts` 的内联 fixture 与 `run-step-node.test.tsx` 的 `FAMILIES` 表。
> **Mock 基调**: 20 份映射对中 17 份零 mock（纯路径运算 / 临时目录真实读盘 / 真实枚举与相位表 / 真实 md 文本；`check` 的 `ApiCheckInput` 由 fixture 显式构造，属被测函数入参面而非替身协作模块）。含替身的只有 3 份的三个注入缝——`ArtifactGenerateRunner`（`port.rs` / `steps.rs` 的显式入参）与 walker 的 `ToolStepPort` / `WorkerAgentPort`（既有注入依赖）；文件系统、`archi::workspace_render`、`api_artifacts::write_artifacts`、`compose::archi_matrix`、`phase_table`、前端投影函数一律真实组合。
> **`#### 待测功能` 取值口径**: 只取 `design.md`「公共函数 / API」表中「所在文件」为该源文件的行，逐行一条（`api::check::check` 一行含其三个同源函数）；不 grep 源码导出声明、不虚构条目。无该表行的源文件按角色规范留 HTML 注释说明，其 `#### 用例` 表只锚 `design.md`「类型定义」/「测试文件」影响表与组件正文（C5 / C6 / C9 / C10）已登记的机械传导与行为，不新增未登记对象。

## 验收范围

<!-- 逐条映射 proposal.md 的 14 条 AC。「被测文件或模块」列 = 源文件与测试文件的映射对（`->` 分隔、可多值，全路径相对项目根）；
     纯静态 / 逐字节 diff / 生成物 / 文档面 AC 落「—（见不可测试项 N）」。每条映射对至少在一行出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **生成面正例（A 的唯一可执行证据）**：临时目录构造「显式声明 `entry` 而文件不在盘 + 非空接口面」⇒ `generation_entry = Resolved`、`render_all` 产出 `<入口主干>.i.rs`、`INDEX.toml` 的 `generated` 列有值，同一元素 `entry_state` 仍 `Invalid(NotOnDisk)`；另两条信任规则各一反例（目录型根 + 未声明 `entry` + 四候选全不在盘 ⇒ 两面皆 `Absent` 且零产出；文件型根 ⇒ 两面皆取根自身） | `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-2 | **检查面零漂移**：`apiFindings` 的 `kind` 构成与条数与落地时基线逐字相同（`apiEntryMissing` 仍 0；`docMissing` 数字随文档债变化，不硬编码历史值）；`archi_module` 的 `resolvedEntry` 与 `bootstrap` 逐字不变（源码锚：两处仍调 `entry_state`）；`apiMissing` / `apiSignatureMismatch` 仍 `error` 档 | `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`；全仓基线读数见不可测试项 9 |
| AC-3 | **存量生成物零 diff**：3 份 `lib.i.rs` 与 `INDEX.toml` 逐字节不变；12 份 `.schema.json` 与全部模型 TOML 逐字节不变 | —（逐字节 diff 门，见不可测试项 1） |
| AC-4 | **`NotOnDisk` 文案改准**：文案不再引导「写接口定义之前先修入口或删掉声明」，改为契约先行中间态表述；`apiEntryMissing` 的 `kind` / 档位 / 条数不变 | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-5 | **相位表**：dev-design `steps` 恰 `[Executor, ApiGenerate, Evaluator]`、`ApiGenerate.on_fail = FeedbackLoop { limit: 3 }`；步数合计 31、test-only 仍 24；三枚举均 23 值、`as_str()` 逐字 `"api_generate"`、新变体在末位（既有 22 词索引与线词逐字不变） | `packages/desktop/src-tauri/crates/core/workflow/src/state.rs -> packages/desktop/src-tauri/crates/core/workflow/src/state_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/state.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/state_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-6 | **生成步执行链**：成功 ⇒ 步 `passed`、`written` / `unchanged` 进 detail；生成失败 ⇒ 诊断注入同一 executor 会话、≤3 次后升格相位 fail；`fault = Stopped` ⇒ 节点 / run `stopped`（MUST NOT 显为失败）；`Environment` ⇒ `Terminal::failed` 且零会话、零 `phase_next` 分叉；写盘单点（源码锚：`infra/archi` 内零第二份 `fs::write`、零第二份渲染） | `packages/desktop/src-tauri/crates/core/orchestration/src/port.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs`、`packages/desktop/src-tauri/crates/infra/archi/src/runner.rs -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs`、`packages/desktop/src-tauri/src/commands/change_flow/mod.rs -> packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs` |
| AC-7 | **`archi_generate` 工具面零变化**：参数面、响应三字段、描述五句与档位逐字不变；「零产出」成因清单只剩五项（`path` 空 / 未写 `.schema.json` / 接口面留白 / 目录型根未声明 `entry` 且候选全不落盘 / 入口形态非法），已声明 `entry` 的新模块不再落此清单 | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`（成因清单的可执行面）；`mount.rs` 逐字不变见不可测试项 2 |
| AC-8 | **implement 继承纪律**：`implementation-generator.md` 含「先整读 `<入口主干>.i.*`」「类型以它为准、不重复声明（`E0428`）」「`impl` 另置」三句；其 archi 工具集合仍 `archi_module` / `archi_api` / `archi_drift`（零 `archi_generate`）；「不改契约 / `check` 自查 / 两条出路」保留 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/implementation-generator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-9 | **test-design 契约面优先**：`test-design-planner.md` 含「有契约面 ⇒ 左侧写模块根」「`#### 待测功能` 从 schema 派生（`x-function` 键 + 非纯 `$ref` 类型）」「覆盖率归因 MUST NOT 进产物」；`test-design-evaluator.md` 含 T8-U1 放宽、T2 双向一致、T10 契约面覆盖；T1–T9 既有判据逐字保留 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-10 | **覆盖率归因进决策 prompt**：`phase == "test-execution"` 的决策 prompt 含 ①②③ 归因框架与 ③ 的止损（范围外 ⇒ `stop`，reason 写清根因 / 影响面 / 建议）与「变更目录：`openspec/changes/<name>/`」；非 test-execution 相位零该段；段序（窗口 → 失败相位报告 → 失败清单 → 归因段 → 可回溯白名单 → 候选 → 报告文件）与既有段逐字兼容；`DecisionInput.change` 取 `detail.name`（UUID 形态 id 构造用例必须红） | `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/prompt_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/decision.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/decision_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs` |
| AC-11 | **code-review 契约一致性**：`code-review-evaluator.md` 的 Check List 含 C11 且判断依据只锚「契约声明的行为是否落实」；`compose.rs` 的 `("code-review","evaluator")` 行恰为 `[archi_module, archi_api]`；写权对拍集仍恰 `{archi_element, archi_relation}`；`acceptance-evaluator.md` 零 archi 工具字样、判据仍 A1 / A2 | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-review-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-12 | **前端与语料**：`STEP_LABEL` / `normalizeKind` / `stepWord` / `groupOf` 二十三值逐词对应（`apiGenerate` 归 `toolStep`）；`run-state.test.ts` 词汇表 23；`bindings.ts` / `bindings.zod.ts` 由 `bindings:export` 重生成（唯一差异 = `api_generate`）；corpus 全词汇样本含 `api_generate` 节点且 golden 差异经显式重写留痕 | `packages/desktop/src/views/changes/flow/run-state.ts -> packages/desktop/src/views/changes/flow/run-state.test.ts`、`packages/desktop/src/views/changes/flow/run-step-node.tsx -> packages/desktop/src/views/changes/flow/run-step-node.test.tsx`；bindings 与 corpus / golden 见不可测试项 4 / 5 |
| AC-13 | **改动集与版本**：`git status --porcelain` 的改动集 ⊆ 变更范围清单（另加本 change 目录全量）；`package.json` version 恰 +1 patch、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` 基线零改动（delta-only） | —（静态门，见不可测试项 6 / 10） |
| AC-14 | **spec delta 形态**：`specs/` 恰 8 个能力目录、MODIFIED 块为基线整段拷贝后改、每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:` | —（规格文本机械校验，见不可测试项 8） |

---

## 单元测试

> **`路径类型` 取值**：`正向` / `异常` / `边界` / `组合`（跨模块链路用例，按链路发起方 / 最上层调用方挂到入口模块章节，方向写在测试条件里；不新建独立集成测试章节）。
> **`迭代类型` 取值**：`新增`（本轮新增用例）、`修改`（既有测试文件随行为 / 签名 / 计数变化改写）、`保留`（既有用例零改动，作零漂移证据）。
> **覆盖纪律**：每个 `#### 待测功能` 条目至少被一行覆盖；每个测试对象含正向 / 异常 / 边界三类。
> **参数边界纪律**：`str`（`""` / >1000 字符 / `\n` `\0` emoji / 缺省）、`int`（0 / -1 / MAX / 无 bounds）、`bool`（true / false / 缺省）、`array`（`[]` / 单元素 / 超大 / 缺省）、`object`（`{}` / 缺必填 / 多余字段 / 缺省）、`Optional[T]`（None）、`Enum`（每个枚举值 + 非法值）逐类落行——落点见各表「边界」行。

### packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs

<!-- 挂 AC-1（生成面三条信任规则 + 双解析面同链）、AC-2（检查面零漂移）。组合链路 paths::resolve → entry_state / generation_entry 的发起方在本文件。 -->

#### 待测功能

- `entry_state()`: 检查面薄入口（`resolve(…, require_present = true)`）——三态、四条判据、判序与唯一一次 `is_file` 读盘逐字不变，`apiEntryMissing` 的唯一判定输入。
- `generation_entry()`: 生成面薄入口（`resolve(…, require_present = false)`）——同一条解析链 + 三条信任规则（显式声明即信任 / 文件型根取根自身 / 目录型根未声明 `entry` 仍 `Absent`）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `paths_test · entry_state`（检查面零漂移） | 正向 | 显式声明 `entry` 且在盘 + 合法 `path`；`Crate`（`src/lib.rs`）/ `SubdirModule`（`mod.rs`、`index.tsx`）/ `SingleFile`（入口 == 根）三形态各一，`Resolved` 的 `form` 与 `entry` 与既有断言逐字相等 | 保留 |
| `paths_test · entry_state`（检查面零漂移） | 异常 | 既有三条反例逐值不变：`Malformed`（前导 `/`、盘符、`..`、空段）/ `OutsidePath`（`path` 之外）/ `Duplicated`（跨元素同入口文本，含保守近似的「只多报不瞒报」两样本）；判序固定（基准 → 落位 → 唯一） | 保留 |
| `paths_test · entry_state`（检查面零漂移） | 边界 | 声明 `entry` 而文件不在盘 ⇒ `Invalid(NotOnDisk { entry: 声明值 })`（A **不改**这一面）；`path` 空 / 根形态非法 / 目录型根四候选全不落盘且未声明 `entry` ⇒ `Absent` | 保留 |
| `paths_test · generation_entry`（声明即信任） | 正向 | 同一元素同一次调用并置两断言：显式声明 `entry`（repo 相对、落在 `path` 内）而文件不在盘 ⇒ `generation_entry = Resolved { form: form_of(声明值), entry: 声明值逐字 }`，同夹具 `entry_state = Invalid(NotOnDisk)` | 新增 |
| `paths_test · generation_entry`（声明即信任） | 异常 | `generation_entry` 仍守基准 / 落位 / 唯一三条判据：`Malformed` / `OutsidePath` / `Duplicated` 三反例与检查面**同值**逐条相等（未被生成面顺手放宽） | 新增 |
| `paths_test · generation_entry`（声明即信任） | 边界 | 声明值边界逐值：空串 `""` / 前导 `/` / 盘符 `C:` / 含 `..` 与空段 / 超长（>1000 chars）/ 含 `\n` `\0` / emoji 与非 ASCII ⇒ 两面同 `Malformed`，`entry` 载荷原样（`normalize_root` 不去扩展名、零清洗） | 新增 |
| `paths_test · generation_entry`（文件型根取根自身） | 正向 | `path` 首条为源文件（`.rs` 与 `.tsx` 两形态）且文件在盘 ⇒ 两面同 `Resolved { form: SingleFile, entry: 根自身 }` | 新增 |
| `paths_test · generation_entry`（文件型根取根自身） | 异常 | 文件型根但文件**不在盘** ⇒ 检查面 `Absent`（约定默认全不落盘）、生成面 `Resolved { SingleFile, 根自身 }`——两面唯一差别只在存在判据 | 新增 |
| `paths_test · generation_entry`（文件型根取根自身） | 边界 | `path` 首条扩展名不在源文件白名单（`.txt` / 无扩展名 / 末尾点号）⇒ 归目录型根，四候选全不落盘 ⇒ **两面皆 `Absent`**（MUST NOT 按扩展名猜入口，DD-1） | 新增 |
| `paths_test · generation_entry`（目录型根仍 Absent） | 正向 | 目录型根 + 未声明 `entry` + 仅 `mod.rs` 落盘 ⇒ 两面同 `Resolved` 且取该候选（生成面的兜底不抢跑既有「在盘优先」） | 新增 |
| `paths_test · generation_entry`（目录型根仍 Absent） | 异常 | 目录型根 + 未声明 `entry` + 四候选全不落盘 ⇒ **两面皆 `Absent`**（信任规则第三条：不为目录型根造语言 / 位置启发式） | 新增 |
| `paths_test · generation_entry`（目录型根仍 Absent） | 边界 | 目录型根 + 四候选（`src/lib.rs` / `mod.rs` / `index.ts` / `index.tsx`）中两条同时落盘 ⇒ 两面同取序首那条且 `candidates.len() == 4` 不触发兜底；同目录 `lib.rs`（非 `src/lib.rs`）不在候选 | 新增 |
| `paths_test · resolve`（单点源码自证） | 正向 | `include_str!("paths.rs")`：`fn resolve(` 恰一处定义、`is_file(` 的存在判据恰一处；`entry_state` / `generation_entry` 各恰一行 `resolve(`，第二实参分别 `true` / `false` | 新增 |
| `paths_test · resolve`（单点源码自证） | 异常 | 两个薄入口函数体内零 `entry_candidates(` / 零 `is_file(`（零第二份候选派生、零第二份读盘判定） | 新增 |
| `paths_test · resolve`（单点源码自证） | 边界 | 生成面兜底条件串只出现一次且同含 `is_source_file` 与 `require_present`（守卫未反向）；`entry_candidates` / `normalize_root` / `form_of` / `language_of` / `within_path` / `duplicate_of` 的签名与实现逐字不变（源码锚） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 存在性探测用 `std` 自建 `TempDir` 落**真实空文件**（零内容即足以驱动分支）；`foundation::layout` 真实派生值作前缀断言基准；源码自证用 `include_str!`；`scan::is_source_file` / `entry_candidates` 真实组合，不替身 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs

<!-- 挂 AC-1（两处同批）、AC-2（投影面 / 判据面未换面）、AC-4（逐侧文案分叉）、AC-7（零产出五成因）。组合链路 render_all → index_entries → generated_path_of 的发起方在本文件。 -->

#### 待测功能

- `render_all()`: 三类生成物（`.i.rs` / `.i.ts` / `INDEX.toml`）的集合与落点零变化，入口来源换成 `generation_entry`——契约先行中间态也产出 `.i.*`，且与 `generated_path_of` **同批**换面。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `mod_test · render_all`（生成面产出） | 正向 | 临时目录：元素显式声明 `entry`（合法且落在 `path` 内）而文件不在盘、`.schema.json` 在盘且接口面非空 ⇒ 产出 `<入口主干>.i.rs`，内容与「入口真实在盘」同夹具的渲染结果逐字相等 | 新增 |
| `mod_test · render_all`（生成面产出） | 组合 | 链路 `render_all → index_entries → generated_path_of`：同一夹具的 `INDEX.toml` 该元素 `generated` 列非空串且逐字等于 `paths::generated_path(root, 声明入口, Rust)`；只换 `render_all` 或只换 `generated_path_of` 即红（R-2 的两端同批） | 新增 |
| `mod_test · render_all`（生成面产出） | 异常 | 目录型根 + 未声明 `entry` + 四候选全不落盘（`Desktop.GeneratedBindings` 形态：`api = none` / 无 `entry`）⇒ 零 `.i.*` 且 `generated` 留空串；`path` 空 / 无 `.schema.json` / 接口面留白三形态同为零产出 | 修改 |
| `mod_test · render_all`（生成面产出） | 边界 | 盘上既有 `.i.rs`（旧落点与新落点各一份）MUST NOT 充当检查面入口证据（同断言转 `entry_state` 面）；`Absent` 元素仍进 `INDEX`（缺的是落点，不是条目）；`present = true` 是 `generated` 有值的前置 | 修改 |
| `mod_test · api_ref_of`（投影面未换面） | 正向 | 同一「声明未落盘」元素的 `api_ref_of` 仍呈入口不可用（`generated_path = None`）；在盘契约 / schema 两路径各自如实（未换面的正面证据） | 保留 |
| `mod_test · api_ref_of`（投影面未换面） | 异常 | `Absent` / `Malformed` / `OutsidePath` / `Duplicated` 四形态的投影读数逐字不变（只 `Resolved` 才有生成物路径） | 保留 |
| `mod_test · api_ref_of`（投影面未换面） | 边界 | `bootstrap` 对「声明 `entry` 未落盘」的新模块仍失败且文案取 `entry_problem_reason`（「不在盘上」）；`element_symbols` 对同元素零符号（检查面）——生成面换面零波及此两处 | 新增 |
| `mod_test · entry_problem_reason`（逐侧分叉） | 正向 | `NotOnDisk` ⇒ 文案含「不在盘」与入口串；其余三变体 needle（「形态非法」/「之外」/「同一个文件」）逐字不变 | 保留 |
| `mod_test · entry_problem_reason`（逐侧分叉） | 异常 | 逐侧 needle 表：`check.rs` 侧 NotOnDisk 取「尚未落地」、`mod.rs` 侧取「不在盘」；两侧各取自己的措辞，交叉 needle 零命中（DD-20 的分叉被钉住） | 修改 |
| `mod_test · entry_problem_reason`（逐侧分叉） | 边界 | 空串 `entry: ""` 仍以反引号包裹 `` `` ``；同值两次调用逐字相等（纯函数确定性） | 保留 |
| `mod_test · 零产出五成因`（AC-7 可执行面） | 正向 | 表驱动五成因逐条断言零 `.i.*`：`path` 空 / 未写 `.schema.json` / 接口面留白（`ops` + `types` + `reexports` 全空）/ 目录型根未声明 `entry` 且候选全不落盘 / 入口形态非法（`Malformed`） | 新增 |
| `mod_test · 零产出五成因`（AC-7 可执行面） | 异常 | 「已声明 `entry` 的新模块」**不在**五成因内：同一夹具下它产出 `.i.rs`（A 的回退挡在这里） | 新增 |
| `mod_test · 零产出五成因`（AC-7 可执行面） | 边界 | 有 schema 但 `$defs` / ops 皆空的元素仍产出 `INDEX.toml`，其余跳过条件零改变；`def_shape` / `categories_of` / `index_entries` 其余列零改动 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 真实 `TempDir`（模型 TOML + `.schema.json` + 入口空文件）+ 真实 `load_contracts` / `render_all` / `emit::render_target`；`elements_of` 走真实 `dto::graph_view`；不替身渲染器、不替身 `paths` | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs

<!-- 挂 AC-2（判据 / 档位 / 条数零漂移）、AC-4（NotOnDisk 文案改准）。 -->

#### 待测功能

- `check()`（含 `findings()` / `artifact_check()` / `gating_findings()`）: 签名、行为与十判据 / 七 `category` / `error` 恰两项逐字不变；本变更只改 `entry_missing_message` 的 `NotOnDisk` 一条文案。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `check_test · NotOnDisk 文案` | 正向 | 声明 `entry` 未落盘 ⇒ `apiEntryMissing` 恰一条，message 含入口串、FQN 与「尚未落地」「契约先行中间态」表述 | 修改 |
| `check_test · NotOnDisk 文案` | 异常 | message 零「先修入口或删掉声明」反向指引（原句逐字零命中）；不诱导「删掉声明」的等价措辞 | 修改 |
| `check_test · NotOnDisk 文案` | 边界 | 同例的 `kind = apiEntryMissing`、`category = "entry"`、`severity = warn`、`target = None`、`occurrences` 空——与改文案前逐字相同（文案是唯一差异） | 保留 |
| `check_test · 四理由文案` | 正向 | `Malformed` / `OutsidePath` / `Duplicated` 三条 needle 与载荷逐字不变（各点名对象：声明值 / 入口串 / 另一元素 FQN） | 保留 |
| `check_test · 四理由文案` | 异常 | 入口不可用时 `apiMissing` / `apiSignatureMismatch` 零命中（① 命中即不再判 ②）；四理由互斥（同夹具恰一条） | 保留 |
| `check_test · 四理由文案` | 边界 | 四理由同 kind 同档同分类（`entry`）——入口面不新增第 11 个判据值；空 `entry` 声明落 `Malformed` 而非 `NotOnDisk` | 保留 |
| `check_test · 判据与档位零漂移` | 正向 | `apiMissing` / `apiSignatureMismatch` 仍 `error` 档、`apiEntryMissing` 仍 `warn` 档（既有断言逐字） | 保留 |
| `check_test · 判据与档位零漂移` | 异常 | `path` 空 ⇒ `Absent` 文案（「候选不可派生」）逐字不变；`Duplicated` 的冲突对形态不变 | 保留 |
| `check_test · 判据与档位零漂移` | 边界 | 既有全 fixture 的 findings 条数与 kind 构成逐条不变（文案改动零外溢）；`artifact_check` 三面读数不受影响 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 被测 API 显式入参（`ApiCheckInput`） | 元素 / `Contract` / `ApiSymbol` / `doc_present` 由 fixture 直接构造（既有 `Fixture` 形制）——这是被测函数的入参面而非替身协作模块；schema 与入口探测走真实临时目录 | 本节全部用例 |
| 无其它 mock | 真实 `paths::entry_state` 与真实判定分支；不替身 `entry_missing_message` 的调用点 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/port.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs

<!-- 挂 AC-6（生成步 port 四件与执行面归因）。 -->

#### 待测功能

- `ArtifactGenerateRunner.run()`: 新增**独立** runner trait（`Send + Sync`），收 `root` + `cancel` 两参、不收 `name`；`fault = Stopped` 只能由本 runner 产生。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `port_test · ArtifactGenerateRunner::run` | 正向 | 假 runner 经 `Arc<dyn ArtifactGenerateRunner>` 注入并 await ⇒ `root` 与 `cancel` 逐字透传（cancel 置位形态可观测），返回 `ToolStepOutput::ApiGenerate(outcome)` 四字段相等 | 新增 |
| `port_test · ArtifactGenerateRunner::run` | 异常 | runner 返回 `Err("…")` ⇒ 原样上抛（装配缺席 / 输出漂移路径），零 panic、零写盘、零审计行 | 新增 |
| `port_test · ArtifactGenerateRunner::run` | 边界 | `ArtifactGenerateOutcome` 四形态：全空（三 `Vec` 空 + `fault = None`）、超大列表（>1000 条路径）、`fault = Some(Stopped)`、`fault = Some(Environment("…"))`——经 trait 对象往返逐字保真（`PartialEq`） | 新增 |
| `port_test · ToolCommand::ApiGenerate` | 正向 | 命令封闭集由 11 → **12** 值（穷尽 `match` 逐变体 `describe` / `change_id` 归键）；`ApiGenerate { change_id }` 是唯一载荷 | 修改 |
| `port_test · ToolCommand::ApiGenerate` | 异常 | 其余 11 变体的载荷与归键逐字不变；`change_id` 缺失即构造面不可表达（类型层） | 保留 |
| `port_test · ToolCommand::ApiGenerate` | 边界 | `change_id` 空串 / 超长（>1000 chars）/ 含 `\n` `\0` emoji ⇒ 原样承载（不校验、不裁剪、不做 UUID 假设） | 新增 |
| `port_test · ArtifactGenerateOutcome` 类型面 | 正向 | `Debug` / `Clone` / `PartialEq` / `Eq` 派生与 `RunFault` 同口径；`ToolStepOutput::ApiGenerate` 的 `TryFrom` 往返相等 | 新增 |
| `port_test · ArtifactGenerateOutcome` 类型面 | 异常 | 零 `Serialize`：`serde::Serialize` / `serde(rename` 在结构定义处零命中（不出线、不进 `RunUpdate` / `RunNodeRecord` / bindings） | 新增 |
| `port_test · ArtifactGenerateOutcome` 类型面 | 边界 | 从其它 11 个 `ToolStepOutput` 变体做 `TryFrom` ⇒ `Err(())`（output drift 统一形态）；`fault` 三态（`None` / `Stopped` / `Environment`）各可构造且与 `diagnostics` 正交 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ArtifactGenerateRunner` 假实现 | 捕获式替身（沿 `port_test` 既有 `capturing()` / `StaticCheckRunner` 假实现形制）经 `Arc<dyn …>` 显式注入——被测 API 的注入依赖 | 委托与边界往返 |
| 无其它 mock | 真实 `ToolCommand` / `ToolStepOutput` 枚举与 `RunFault`；不替身 `CancelFlag`（`foundation::cancel` 真实值） | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs

<!-- 挂 AC-6（命令分派 / 装配缺席不静默成功 / 不落审计行）。 -->

#### 待测功能

- `LocalToolSteps::new()`: 形参 +1——`generate: Option<Arc<dyn ArtifactGenerateRunner>>`，位在 `archi` 与 `vcs` 之间；`Option` 让「装配缺席」成为可表达、可断言的事实（否决 Null Object）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `steps_test · LocalToolSteps::new` 装配面 | 正向 | 九参装配（`generate = Some(fake)`）后 `run(ApiGenerate { change_id })` 走到 fake，`root` / `cancel` 逐字透传，产出 `ToolStepOutput::ApiGenerate` 与 fake 产出相等 | 修改 |
| `steps_test · LocalToolSteps::new` 装配面 | 异常 | `generate = None` ⇒ 显式 `Err`（文案点名装配缺失），零写盘、零 panic、零 `StepRecord`、不静默返回空产出 | 新增 |
| `steps_test · LocalToolSteps::new` 装配面 | 边界 | 既有 `assemble` / `assemble_with_vcs` / `assemble_with_vcs_and_mutation` 三夹具补一位后，既有七臂行为与审计落行逐字不变（缺席 generate 不污染其它臂） | 修改 |
| `steps_test · execute 的 ApiGenerate 臂` | 正向 | 命令分派命中新臂；`Some` 时不再读 store / 不派生 name / 零报告槽位；返回载荷即 runner 产出，`change_id` 在臂内零消费（`ToolCommand::ApiGenerate { .. }` 解构） | 新增 |
| `steps_test · execute 的 ApiGenerate 臂` | 异常 | runner `Err` 原样上抛（`err_string` 形态，不经 `audit_outcome` 改写）；臂内零 panic | 新增 |
| `steps_test · execute 的 ApiGenerate 臂` | 边界 | 生成臂**不落审计行**：`StepStateRecord` 零新增行（与 `StaticCheck` / `ArchiCheck` 落行形态对比）；`StepKind` 枚举未新增第四个变体 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ArtifactGenerateRunner` 假实现 | 由 `assemble` 族夹具显式传入（注入依赖）；记录收到 `(root, cancel)` | 委托与缺席面 |
| DB（进程边界） | 既有 `TestDb` 真实临时 sqlite 种子（不替身 store 实现） | 审计行断言 |
| 无其它 mock | 真实 `LocalToolSteps` 与其余六缝；不替身 `workflow::write` 面 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs

<!-- 挂 AC-6（三分派：passed / 反馈边 / 升格）、AC-10（change 填充点与决策链路）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（「内部单点」表登记 step_api_generate / impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome，均不计入公共 API），故不列条目。 -->

design.md「内部单点」登记：`step_api_generate`（私有执行体）、`impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome`（私有实现）——不计入公共 API，故不列 `待测功能` 条目；下列用例按其组件 C5 与「测试文件」影响表登记的机械传导设计。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `walker_test · run_step → step_api_generate`（成功分派） | 正向 | dev-design 三步序驱动（`Executor → ApiGenerate → Evaluator`）：ApiGenerate 节点 `passed`，detail = `生成物：写入 N 份 / 未变 M 份` 与 outcome 计数一致；随后 Evaluator 照常执行（步序不跳、attempt 不变） | 新增 |
| `walker_test · run_step → step_api_generate`（成功分派） | 异常 | `on_fail` 非 `FeedbackLoop`（`Terminal` / `Escalate` / `None` 三构造）⇒ `Terminal::failed`，文案点名计划图漂移与 `api-generate`；零节点产出、零会话 | 新增 |
| `walker_test · run_step → step_api_generate`（成功分派） | 边界 | `diagnostics` 空且两计数皆零 ⇒ `passed` 且 detail = `生成物：零产出（契约面留白或入口未解析）`（DD-19）；`written` 非空 / `unchanged` 空与反之两形态 detail 逐字 | 新增 |
| `walker_test · step_api_generate 反馈边` | 正向 | 首轮 `diagnostics` 非空 ⇒ failed 节点 + Feedback 边注回**同一 executor 会话**（`cursor.executor_session` 覆写为返回值），prompt 含 `契约生成失败（第 1/3 次反馈修复）` 与诊断原文；次轮空诊断 ⇒ passed | 新增 |
| `walker_test · step_api_generate 反馈边` | 异常 | 连续 3 次非空诊断 ⇒ 第 4 轮 `step_gate_fail_phase_log`（item = `契约生成`）+ `StepFlow::Upgraded`，相位 fail 落账且 fail 条目只携 executor 槽位 | 新增 |
| `walker_test · step_api_generate 反馈边` | 边界 | 上限取 `feedback_limit(step, "api-generate")` = `ARCHI_FEEDBACK_LIMIT`（3），与 static-check 的 5 分档不串用；多行诊断经 `diagnose_brief` 截断（>200 chars 留 `…`）、≤200 不截断 | 新增 |
| `walker_test · step_api_generate fault 分派` | 正向 | `fault = Some(Stopped)` ⇒ 节点 `stopped` + `Terminal::stopped`，run 收敛 `stopped`（MUST NOT 显为 failed），零会话、零相位升格 | 新增 |
| `walker_test · step_api_generate fault 分派` | 异常 | `fault = Some(Environment("…"))` ⇒ 节点 `failed` + `Terminal::failed`，零反馈预算消耗、零会话、零 `phase_next` 分叉 | 新增 |
| `walker_test · step_api_generate fault 分派` | 边界 | `fault` 与 `diagnostics` 同时在场 ⇒ fault 先行（诊断不注回、不烧预算、不升格） | 新增 |
| `walker_test · build_decision_input`（change 填充点） | 正向 | 决策会话由 fail 条目触发时 `DecisionInput.change == detail.name`（目录名形态），prompt 渲染 `openspec/changes/<name>/` | 新增 |
| `walker_test · build_decision_input`（change 填充点） | 异常 | `detail.id` 为 UUID 形态、`detail.name` 为目录名 ⇒ `change` 取 name，prompt 全文零 UUID 子串（用 `change_id` 构造必红，R-13） | 新增 |
| `walker_test · build_decision_input`（change 填充点） | 边界 | `name` 空串（合成 detail）⇒ `change` 空串、prompt 渲染空目录段、零 panic（生产不可达但边界可构造） | 新增 |
| `walker_test · build_decision_input`（change 填充点） | 组合 | 链路 `walk_run（test-execution 相位 fail）→ build_decision_input → prompt::decision_prompt`：决策会话请求 prompt 同时含「变更目录」行与 `## 覆盖率不足的归因框架` 段，段序为 窗口 → 失败相位报告 → 失败清单 → 归因段 → 可回溯白名单；非 test-execution 相位的决策 prompt 零归因段 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ToolStepPort`（进程内工具缝） | 既有注入式假实现（`walker_test` 的 `with_archi_check` 同址新增 `with_api_generate`，按队列吐 `ArtifactGenerateOutcome`，记录到达的 `ToolCommand`） | 新步分派与三分派 |
| `WorkerAgentPort`（会话缝） | 既有脚本化假实现（记录 role / prompt / 会话 id，返回可控 `WorkerTurnOutcome`） | 反馈边会话覆写、零会话断言 |
| 无其它 mock | 真实 `workflow::write::phase_table` 三步序、真实 `crate::state` / `verdict`、真实 `prompt::decision_prompt`；不替身 `diagnose_brief` / `settle_fault` | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/state.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/state_test.rs

<!-- 挂 AC-5（`ChangeStepKind` 二十三值 + 末位追加 + 旧库行解码）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`ChangeStepKind::ApiGenerate` 属「类型定义」表的新增枚举变体，不在公共函数 / API 表内），故不列条目。 -->

design.md「类型定义」表登记：`ChangeStepKind::ApiGenerate`（末位追加，`as_str() = "api_generate"`，`#[serde(rename_all = "camelCase")]` ⇒ 线面 `apiGenerate`）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `state_test · ChangeStepKind::ApiGenerate` | 正向 | `as_str() == "api_generate"`；serde 线词 `"apiGenerate"`；变体在**末位**（第 23 位，`ArchiCheck` 之后） | 新增 |
| `state_test · ChangeStepKind::ApiGenerate` | 异常 | 非法词逐值拒绝（`"api-generate"` / `"ApiGenerate"` / 尾随空格 / 空串）；既有 22 词的线词与身份串逐字不变 | 修改 |
| `state_test · ChangeStepKind::ApiGenerate` | 边界 | 全词汇 23 值：`all.len()` / `wires.len()` 互异、身份串（snake）互异无碰撞、四类可辨；旧库行 22 值样本解码结果逐字不变（bincode 下标纪律，R-4） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 纯枚举 + serde / bincode 真实往返；样本词表内联，零 IO | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/decision.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/decision_test.rs

<!-- 挂 AC-10（`DecisionInput.change` 字段面 + 既有构造点传导）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`DecisionInput` 属「类型定义」表的修改行，新增字段 `change`），故不列条目。 -->

design.md「类型定义」表登记：`DecisionInput` 新增 `pub change: String`（change **目录名**；MUST NOT 用 `change_id`）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `decision_test · DecisionInput.change` | 正向 | 字段在场、类型 `String`；`change = "archi-contract-in-change-flow"` 的目录名形态可构造，`spread` 构造自动随动 | 新增 |
| `decision_test · DecisionInput.change` | 异常 | 仅 `change` 不同的两个 `DecisionInput` 不相等（`PartialEq` 覆盖新字段，不能漏比较）；缺字段构造即编译失败（无「默认空」后门） | 新增 |
| `decision_test · DecisionInput.change` | 边界 | 空串 / 超长（>1000 chars）/ 含 `\n` `\0` / emoji / `../` ⇒ 原样保真（字段不校验、不清洗；「目录名非 UUID」由填充点与 prompt 用例兜） | 新增 |
| `decision_test · 既有构造点传导` | 正向 | `input_with_window` / `spread` / 字段面五处构造点补 `change` 后断言零变化 | 修改 |
| `decision_test · 既有构造点传导` | 异常 | 既有 `validate_decision` 五组用例（tag 封闭集 / 必填字段 / reason 上限 / 特殊字符 / 越权）逐字保留——本变更零涉入 | 保留 |
| `decision_test · 既有构造点传导` | 边界 | 空白名单 / 自环拒绝 / 白名单匹配边界的既有断言逐字保留（`change` 不参与路由判据） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 纯结构构造与 `PartialEq` 真实比较；`BacktrackWindowEntry` / `ChecklistItem` 内联 fixture | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/prompt_test.rs

<!-- 挂 AC-10（变更目录行 + 归因段 + 粗门控 + 段序 + 零 Tera）。 -->

#### 待测功能

- `decision_prompt()`: 增「变更目录：`openspec/changes/<change>/`」一行与「`## 覆盖率不足的归因框架`」段（`input.phase == "test-execution"` 粗门控）；其余段与另三个 prompt（`decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt`）逐字不变。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `prompt_test · decision_prompt 变更目录行` | 正向 | `change = "archi-contract-in-change-flow"` ⇒ prompt 含 `openspec/changes/archi-contract-in-change-flow/` 与 `proposal.md` 指路；位置在开头句之后、窗口段之前（窗口仍是最前的段） | 新增 |
| `prompt_test · decision_prompt 变更目录行` | 异常 | `change` 空串 ⇒ 渲染 `openspec/changes//`（原值插入、零兜底推断、零 panic）；UUID 形态值不被特判（不做「像 id 就换名」的猜测） | 新增 |
| `prompt_test · decision_prompt 变更目录行` | 边界 | `change` 含 `\n` / emoji / `../` / 空格 / 超长 ⇒ 原样插值零清洗；窗口段仍紧随开头句（既有位置断言零改动，DD-11） | 新增 |
| `prompt_test · 归因框架段` | 正向 | `phase == "test-execution"` ⇒ 段题 `## 覆盖率不足的归因框架` 恰一处，含 ①`test-design` / ②`dev-design` / ③`dev-design` 三行与 ③ 的止损（范围外 ⇒ `stop` 且 reason 写清根因 / 影响面 / 建议；或先 `ask_user_question`） | 新增 |
| `prompt_test · 归因框架段` | 异常 | `phase` 取 `"implement"` / `"dev-design"` / `"code-review"` / `"test-gen"` / 空串 ⇒ 零该段、零残留标题；归因段关键词零泄漏 | 新增 |
| `prompt_test · 归因框架段` | 边界 | 段序：失败相位报告 < 失败清单 < 归因段 < 可回溯白名单；段块数恰 1；既有段（失败清单 / 失败相位报告 / 窗口 / 候选 / 报告文件）内容逐字不变 | 新增 |
| `prompt_test · 其余 prompt 零扰动` | 正向 | `decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 三段逐字不变（既有断言） | 保留 |
| `prompt_test · 其余 prompt 零扰动` | 异常 | 零 Tera / 零外部模板：`format!` 插值位即全部动态面（源码锚 `tera` 零命中） | 保留 |
| `prompt_test · 其余 prompt 零扰动` | 边界 | 同输入两次组装逐字节一致；空 checklist / 空白名单 / 空窗口三空形态不 panic（既有） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | `DecisionInput` 内联构造（`base_input` / `decision_input` 既有夹具补 `change`）；`backtrack_window_section` 真实写面渲染；不替身 `format!` 面 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/state.rs -> packages/desktop/src-tauri/crates/core/workflow/src/state_test.rs

<!-- 挂 AC-5（`StepNode` / `RunStepKind` 二十三值 + 末位 + 22 值解码回归）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`StepNode::ApiGenerate` / `RunStepKind::ApiGenerate` 属「类型定义」表的新增枚举变体），故不列条目。 -->

design.md「类型定义」表登记：`StepNode::ApiGenerate`（末位、`group() → Exec`、`role() → None`）与 `RunStepKind::ApiGenerate`（与 `StepNode` 1:1 同词面，落库线词 `api_generate`）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `state_test · StepNode::ApiGenerate` | 正向 | `as_str() == "api_generate"`、`group() == StepGroup::Exec`、`role() == None`；变体在 `ArchiCheck` 之后（第 23 位） | 新增 |
| `state_test · StepNode::ApiGenerate` | 异常 | 越集词形（camel / kebab / 尾随空格 / 空串）在 `StepNode` 反序列化面被拒；`StepGroup::Gate` 与 `group()` 的三词分支仍在（辅助步冻结面，MUST NOT 删） | 保留 |
| `state_test · StepNode::ApiGenerate` | 边界 | `ORDER` / `NODES` 由 22 → 23 位，前 22 位词面与相对序逐字不变；`groups.len()` 计数 23 且四类无重叠 | 修改 |
| `state_test · RunStepKind::ApiGenerate` | 正向 | 22 → 23 值全词汇 snake_case 逐字出线，`api_generate` 在末位 | 修改 |
| `state_test · RunStepKind::ApiGenerate` | 异常 | 非法词反序列化拒绝（既有三形态 + 邻近似形态 `"api-generate"` / `"ApiGenerate"`） | 修改 |
| `state_test · RunStepKind::ApiGenerate` | 边界 | 与 `StepNode` 1:1 同词面（23 值逐位比对）；旧库行 22 值样本解码结果逐字不变 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 纯枚举 + serde 真实往返；`ORDER` / `NODES` 常量表内联 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 挂 AC-5（三步序 + FeedbackLoop{3} + 步数 31 / 24 + 归属守卫 + 23 值冻结）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`DEV_DESIGN_STEPS` 是私有 static，本变更只改其内容），故不列条目。 -->

design.md 组件 C6 与「测试文件」影响表登记：`DEV_DESIGN_STEPS` 改 `[Executor, ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}), Evaluator]`；4 处 `steps.len()` 硬断言与步数合计 30 → 31 同批。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `phase_table_test · DEV_DESIGN_STEPS` | 正向 | dev-design `steps` 恰 `[Executor, ApiGenerate, Evaluator]`；`ApiGenerate.on_fail == Some(FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT })`（= 3） | 新增 |
| `phase_table_test · DEV_DESIGN_STEPS` | 异常 | `on_fail` 归属守卫：`ApiGenerate` 并入 `FeedbackLoop` 允许集，同相位其余两步 `None`；`ApiGenerate` 携 `Terminal` / `Escalate` / `None` 即红 | 修改 |
| `phase_table_test · DEV_DESIGN_STEPS` | 边界 | 步数逐表 `[4,2,3,2,4,3,2,1,1,9]`、合计 **31**；test-only 仍 `[4,2,2,2,3,2,9]` 合计 24 且零 `ApiGenerate` 步；四处步数硬断言同批改判（泛化 `steps.len()` 与 `expected_steps` 对照 / test-execution 两步断言 / 逐相位计数表 / 步数合计） | 修改 |
| `phase_table_test · 步词汇冻结` | 正向 | requirement 表出现的 `StepNode` 23 值冻结断言（新变体末位，既有 22 词次序不动） | 修改 |
| `phase_table_test · 步词汇冻结` | 异常 | 其余 static（`INITIALIZE_STEPS` / `PROPOSAL_STEPS` / `TEST_DESIGN_STEPS` / `IMPLEMENT_STEPS` / `TEST_GEN_STEPS` / `TEST_EXECUTION_STEPS` / `CODE_REVIEW_STEPS` / `ARCHIVE_STEPS` / `CODE_ANALYZE_STEPS`）逐字不变；`ACCEPTANCE_STEPS` 仍 `[Evaluator]` | 保留 |
| `phase_table_test · 步词汇冻结` | 边界 | 既有 30 步的相对序与 `on_fail` 声明除 dev-design 插入一位外零漂移；initialize 两表共用同一 static（指针等值） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 真实 `phase_table("requirement")` / `phase_table("test-only")` 与真实 `StepDefinition` 表；`include_str!` 装配面真实 `static` | 本节全部用例 |

### packages/desktop/src-tauri/crates/infra/archi/src/runner.rs -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs

<!-- 挂 AC-6（写盘单点 / 幂等 / 取消落 Stopped / 零第二份渲染与写盘）。组合链路 LocalArtifactGenerate.run → archi::workspace_render → api_artifacts::write_artifacts 的发起方在本文件。 -->

#### 待测功能

- `LocalArtifactGenerate::new()`: 零字段名义类型（同 `LocalArchiCheck` 形制），`Default::default()` 同批；可装箱为 `Arc<dyn ArtifactGenerateRunner>`。
- `LocalArtifactGenerate.run()`: `ArtifactGenerateRunner` 的 infra 实现——委托 `archi::workspace_render` + `crate::api_artifacts::write_artifacts`；两处 `Err` 各折叠成一条 `diagnostics`；取消（渲染前与写盘前各判一次）⇒ `fault = Some(Stopped)`。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `runner_test · LocalArtifactGenerate::new` | 正向 | `new()` 与 `default()` 等价、零字段、可装箱为 `Arc<dyn ArtifactGenerateRunner>` | 新增 |
| `runner_test · LocalArtifactGenerate::new` | 异常 | 构造零副作用（零 IO / 零 panic / 零 store 读写） | 新增 |
| `runner_test · LocalArtifactGenerate::new` | 边界 | `Send + Sync` 约束成立（跨线程 `Arc` 共享的编译见证）；零字段 ⇒ 不进 `.schema.json`（`apiUndeclared` 档位 `off`） | 新增 |
| `runner_test · LocalArtifactGenerate.run`（委托） | 正向 | 单元素 + 入口在盘 + `.schema.json` 在盘 ⇒ `written` 含该 `.i.rs` 与 `INDEX.toml`、`unchanged` 空、`diagnostics` 空、`fault = None`；路径集合与 `workspace_render` 直调产物逐字相等 | 新增 |
| `runner_test · LocalArtifactGenerate.run`（委托） | 组合 | 链路 `run → archi::workspace_render → api_artifacts::write_artifacts`：合法模型 + 在盘契约 + 预声明未落盘入口（生成面正例）⇒ `written` 非空、`unchanged` 空、`diagnostics` 空、`fault = None`；落盘内容与 `workspace_render` 直调产物的 `GeneratedFile.content` 逐字相等 | 新增 |
| `runner_test · LocalArtifactGenerate.run`（委托） | 异常 | 坏模型（结构诊断）⇒ `diagnostics` 恰一条（`workspace_render` 的 `Err` 折叠），`written` / `unchanged` 空、`fault = None`、零写盘；写盘失败（目标越出 root / 不可写）⇒ 同形一条诊断，不 panic、不返回 `Err` | 新增 |
| `runner_test · LocalArtifactGenerate.run`（委托） | 边界 | 零产出（空接口面）⇒ 三空 + `fault = None`；两跑幂等：第二次全 `unchanged`、`written` 空、目标文件字节不变；`conflicts` 整批零写盘的既有语义不变（沿 `write_artifacts`） | 新增 |
| `runner_test · 取消分派` | 正向 | 渲染前 cancel 置位 ⇒ `fault = Some(Stopped)`，零写盘、零生成物 | 新增 |
| `runner_test · 取消分派` | 异常 | 渲染后、写盘前置位 ⇒ `fault = Some(Stopped)` 且零写盘（不写出半批文件） | 新增 |
| `runner_test · 取消分派` | 边界 | cancel 未置位 ⇒ `fault = None`（不得凭空造 Stopped）；`fault` 与 `diagnostics` 的联动面：stopped 时诊断不入反馈边 | 新增 |
| `runner_test · 单点源码锚` | 正向 | `include_str!("runner.rs")`：`workspace_render(` 与 `write_artifacts(` 各恰一处调用 | 新增 |
| `runner_test · 单点源码锚` | 异常 | `fs::write` / `fs::create_dir` / `render_all(` 零命中（零第二份写盘、零第二份渲染） | 新增 |
| `runner_test · 单点源码锚` | 边界 | 新类型零 `Serialize`（不出线）；`lib.rs` 的 `mod runner` 仍私有、`pub use` 面只增一名 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 真实 `TempDir` + 真实 `archi::workspace_render` / `api_artifacts::write_artifacts`；取消用 `foundation::cancel::CancelFlag` 真实值（渲染前 / 写盘前两次置位），不替身渲染与写盘 | 本节全部用例 |

### packages/desktop/src-tauri/src/commands/change_flow/mod.rs -> packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs

<!-- 挂 AC-6（壳层装配：新 runner 在位、单点装配、不静默成功）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（只增一处 `LocalToolSteps::new(…)` 实参），故不列条目。 -->

design.md 组件 C7 与「测试文件」影响表登记：壳层 `LocalToolSteps::new(…)` 增一位 `Some(Arc::new(LocalArtifactGenerate::new()))`（`archi` 与 `vcs` 之间），`use archi_runtime::LocalArtifactGenerate` 同批。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `mod_test · 装配链路` | 正向 | `include_str!("mod.rs")`：`LocalToolSteps::new(` 恰一处调用，实参序 `[anchors, static_check, test_execution, mutation, archi, generate, vcs, store, run_id]`，generate 位为 `Some(Arc::new(LocalArtifactGenerate::new()))`；`use archi_runtime::LocalArtifactGenerate` 在位 | 新增 |
| `mod_test · 装配链路` | 异常 | 壳层 `LocalArtifactGenerate` 恰一处构造、`LocalToolSteps::new` 恰一处装配（零第二条装配路径）；generate 位为 `None` 时的失败面由 `steps` 臂断言（显式 `Err`，不静默成功） | 新增 |
| `mod_test · 装配链路` | 边界 | 既有五缝（static / test / mutation / archi / vcs）类型与相对序不变（仅插入一位）；既有 start / stop / watch / answer / confirm 命令面用例逐字保留 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 真实 Tauri `MockRuntime` + 既有 `Env` 临时根与 store 种子；源码锚用 `include_str!("mod.rs")`；不替身 `LocalToolSteps` 装配 | 本节全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs

<!-- 挂 AC-11（code-review/evaluator 行两工具 + 写权对拍集不变）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`archi_matrix` 是私有单源，只改一行向量），故不列条目。 -->

design.md 组件 C9 与「测试文件」影响表登记：`("code-review","evaluator")` 行由 `[ARCHI_MODULE_TOOL]` 改 `[ARCHI_MODULE_TOOL, ARCHI_API_TOOL]`；其余七行与 archi 来源臂逐格不变。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `compose_test · code-review/evaluator 行` | 正向 | `assemble_injections("change", "x/code-review/evaluator/1")` 的工具面含 `archi_module` 与 `archi_api`（顺序即 spec 所列），`archi_bits` / `api_bit` 两断言同批 | 修改 |
| `compose_test · code-review/evaluator 行` | 异常 | 写权对拍集仍恰 `{archi_element, archi_relation}`（`archi_api` 只读，不入对拍）；`model_write_lock` 的挂锁格逐格不变 | 保留 |
| `compose_test · code-review/evaluator 行` | 边界 | 矩阵外 `(phase, role)` ⇒ `SessionInjections::default()`（零 archi 工具）；`acceptance/evaluator` 仍只 `archi_module`；其余七行逐格不变 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | `assemble_injections` 为模块私有单源，本子模块直读（矩阵单源即被测语义）；零 DB / 零网络 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 挂 AC-9（planner 侧：模块根章节形态 + 从 schema 派生 + 覆盖率归因不落产物）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（prompt md 是 `include_str!` 编译期装配的静态角色知识），故不列条目。 -->

design.md 组件 C9 与「测试文件」影响表登记：`test-design-planner.md` 的 4a / 4b / 4c / 自检 / 归因禁令五处改写，其余纪律句逐字保留。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `phase_table_test · test-design-planner.md` | 正向 | 4a 含「有契约面 ⇒ 模块根路径」与「无契约面 ⇒ 源文件（降级路径）」两句；4b 含 `properties` 的 `x-function` 键与非纯 `$ref` 的 `$defs` 类型派生句；4c 含「契约声明场景 + 场景异常 + 边界」 | 新增 |
| `phase_table_test · test-design-planner.md` | 异常 | 新增自检「契约面每个 op / type 至少一行用例」在位；「覆盖率归因 MUST NOT 写进 `test-design.md`」在位；旧「三级标题左侧只许源文件」的单一形态句零命中 | 新增 |
| `phase_table_test · test-design-planner.md` | 边界 | 「不得 grep 源文件导出声明或虚构条目」与「接口定义是手写真相」两句逐字保留；`ARCHI_PROMPT_MATRIX` 的 `test-design-planner` 行仍 `[module, search]`（零新增 archi 工具名） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 盘面 md 经 `prompt_text("test-design-planner")` 真实读取（`include_str!` 的编译期守卫之外的人工锚）；不替身文本 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 挂 AC-9（evaluator 侧：T8-U1 放宽 + T2 双向一致 + T10）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（prompt md 是静态角色知识），故不列条目。 -->

design.md 组件 C9 与「测试文件」影响表登记：T8-U1 左侧放宽为「文件路径**或模块根路径**」；T2 的「被测文件或模块」列与 heading 左侧双向一致（模块根同判）；新增 T10；T1–T9 逐字保留。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `phase_table_test · test-design-evaluator.md` | 正向 | T8-U1 含「模块根路径」放宽句；T2 含「被测文件或模块」列与 heading 左侧双向一致（模块根同判） | 新增 |
| `phase_table_test · test-design-evaluator.md` | 异常 | T10 在场且判据只锚「每个 `x-function` 键与每个非纯 `$ref` 的 `$defs` 类型都有 `#### 待测功能` 条目」；T1–T9 各行逐字保留（判据数 T1–T9 → 含 T10） | 新增 |
| `phase_table_test · test-design-evaluator.md` | 边界 | 旧 T8-U1「左右两侧为文件路径」的强约束措辞零残留；`ARCHI_PROMPT_MATRIX` 行不变（evaluator 零 archi 工具） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 盘面 md 经 `prompt_text("test-design-evaluator")` 真实读取 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/implementation-generator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 挂 AC-8（继承生成物类型 + 工具三名不变）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（prompt md 是静态角色知识），故不列条目。 -->

design.md 组件 C9 与「测试文件」影响表登记：契约纪律补第 ④ 条「继承生成物类型」（三条子句）；①②③ 与 archi 工具三名逐字保留。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `phase_table_test · implementation-generator.md` | 正向 | 第 ④ 条三句俱在：「先整读 `<入口主干>.i.rs` / `.i.ts`」「类型以它为准、MUST NOT 重复声明同名类型（`E0428`）」「`impl` 写在本模块手写文件」 | 新增 |
| `phase_table_test · implementation-generator.md` | 异常 | archi 工具集合仍三名 `archi_module` / `archi_api` / `archi_drift` 且零 `archi_generate`（`ARCHI_PROMPT_MATRIX` 行不动） | 保留 |
| `phase_table_test · implementation-generator.md` | 边界 | ①②③（不改契约 / `check` 自查 / 两条出路）逐字保留；`{{change}}` 槽位渲染与「静态非空」既有断言不变 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 盘面 md 经 `prompt_text("implementation-generator")` 真实读取 | 本节全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-review-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 挂 AC-11（C11 语义一致性 + archi_api + 三条边界 + C1–C10 保留）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（prompt md 是静态角色知识），故不列条目。 -->

design.md 组件 C9 与「测试文件」影响表登记：工具行补 `archi_api`；Check List 追加 C11（三条边界写死）；C1–C10 逐字保留，零「与 C3 的分工」类元规则。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `phase_table_test · code-review-evaluator.md` | 正向 | 工具行含 `archi_api`（`ARCHI_PROMPT_MATRIX` 行由 `[true,false,false,false,false]` 改 `[true,false,true,false,false]`）；Check List 含 C11，判据只锚「契约声明的行为在代码中是否落实」 | 修改 |
| `phase_table_test · code-review-evaluator.md` | 异常 | C11 三条边界写死：名字存在性归 `apiMissing` / 无契约面按 `assets.interface.abstract` 记 pass 并注明 / 覆盖面只到本次变更涉及的模块；零「与 C3 的分工」类元规则句（needle 零命中） | 新增 |
| `phase_table_test · code-review-evaluator.md` | 边界 | C1–C10 逐行保留（逐条 needle）；`acceptance-evaluator.md` 仍零 archi 工具字样、判据仍 A1 / A2（跨文件零外溢） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 盘面 md 经 `prompt_text("code-review-evaluator")` / `prompt_text("acceptance-evaluator")` 真实读取 | 本节全部用例 |

### packages/desktop/src/views/changes/flow/run-state.ts -> packages/desktop/src/views/changes/flow/run-state.test.ts

<!-- 挂 AC-12（前端步词汇 22 → 23 + apiGenerate 归 toolStep + 身份键）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`normalizeKind` / `stepWord` / `groupOf` 均模块私有，经 `runStepNodes` / `nodeIdentityKey` 公开面观察），故不列条目。 -->

design.md 组件 C10 与「测试文件」影响表登记：`normalizeKind` 补 `'api_generate' → 'apiGenerate'`、`stepWord` 补反向、`groupOf` 走既有 `default` 归 `toolStep`（零新分支）；词汇表 / 逐词对拍 / 身份键三处锚 22 → 23。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `run-state.test.ts · 步词汇归一` | 正向 | `normalizeKind('api_generate') → 'apiGenerate'` 与反向 `stepWord('apiGenerate') → 'api_generate'`（经 `runStepNodes` 投影与 `nodeIdentityKey` 的公开面观察）；`groupOf('apiGenerate') → 'toolStep'`、`role` 恒 `null` | 新增 |
| `run-state.test.ts · 步词汇归一` | 异常 | 枚举外字符串（未知词 cast）⇒ `default` 落 `toolStep`、身份键原样、不崩不抛（既有稳健面） | 保留 |
| `run-state.test.ts · 步词汇归一` | 边界 | 三处锚 22 → 23：全词汇出图 23（零过滤丢步）、逐词 round-trip 23 对逐字对应、身份键 23 值互异；`api_generate` 在末位且既有 22 词映射逐字不变 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 真实 `runStepNodes` / `nodeIdentityKey` / `unifiedRunNodes` 投影 + 内联 fixture（沿既有 `REQUIREMENT_PHASES` 常量）；不 `vi.mock` 仓库内模块 | 本节全部用例 |

### packages/desktop/src/views/changes/flow/run-step-node.tsx -> packages/desktop/src/views/changes/flow/run-step-node.test.tsx

<!-- 挂 AC-12（STEP_LABEL 穷尽 Record + 人读文案 + 徽章面）。 -->

#### 待测功能

<!-- design.md 未声明该文件的公共 API 变更（`STEP_LABEL` 是模块私有常量，组件 `RunStepNode` 的 props 零变化），故不列条目。 -->

design.md 组件 C10 与「测试文件」影响表登记：`STEP_LABEL` 补 `apiGenerate: '契约生成'`（穷尽 `Record<ChangeStepKind, string>`，缺键即编译失败）。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `run-step-node.test.tsx · apiGenerate 渲染` | 正向 | `runStepKind: 'apiGenerate'`（group `toolStep`、role `null`）⇒ 步文案渲染 `契约生成`、徽章为工具步、`data-testid="run-step-kind"` 非空 | 新增 |
| `run-step-node.test.tsx · apiGenerate 渲染` | 异常 | `FAMILIES` 全词汇覆盖 23（漏词即红）；类型层缺键即编译失败（`Record<ChangeStepKind, string>` 的穷尽性） | 修改 |
| `run-step-node.test.tsx · apiGenerate 渲染` | 边界 | 非 workerAgent 组不渲染 token 段（既有度量行判据）；未知词渲染零 panic（既有） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | `@testing-library/react` 真实渲染（`ReactFlowProvider` 包装）+ 真实 `runtimeNode` fixture；不 `vi.mock` 仓库内模块、不替身 `STEP_LABEL` | 本节全部用例 |

## 不可测试项

| # | 对象 | 成因 / 承接方式 |
|---|---|---|
| 1 | 存量生成物与契约资产的逐字节零 diff（AC-3）：3 份 `lib.i.rs`（`core/archi` / `core/foundation` / `infra/archi`）+ `.dev-team/architecture/graph/INDEX.toml`；12 份 `.schema.json` 与全部 `graph/model/*.toml` | 逐字节 diff 门：重跑 `archi_generate`（工具或等价 IPC）后与 HEAD 比对，属桌面端机械步骤；单测无法在不落盘的前提下证明「零字节变化」。改动的可见证据 = `archi_api check` 三类差异（`mismatched` / `missing` / `orphaned`）仍空。 |
| 2 | `archi_generate` 工具面逐字不变（AC-7 工具面半边）：`infra/agent/src/sdk/mount.rs` 的定义 / 描述五句 / 响应三字段 / 档位 | design DD-18 已裁定 `mount.rs` **零改动**（改一个字即违 AC-7）⇒ 由 `git diff` 空直证，无可执行单测落点。其「零产出成因清单五项」的可执行半边已落 `mod.rs` 章节（`render_all` 跳过条件）。 |
| 3 | `packages/desktop/src-tauri/crates/infra/archi/src/lib.rs` | 本变更只加一行 `pub use runner::LocalArtifactGenerate;`（`mod runner` 仍私有）；该 crate 无 `lib_test.rs`，再导出无可执行判定——编译通过即见证，`runner_test.rs` 以 crate 根路径使用该类型构成间接见证。 |
| 4 | corpus 语料与 golden（AC-12 语料半边）：`core/workflow/tests/fixtures/` 种子构造器、`tests/corpus_golden_test.rs` 的全词汇计数、`tests/golden/*.json` | corpus 测试文件与 golden 本身是**测试数据 / 测试代码**，不是被测模块（无「源文件 → 测试文件」映射）。其正确性由 `corpus_golden_test` 自身与 `DESKTOP_GOLDEN_REWRITE=1` 的显式重写 + 人工确认 diff 范围（预期差异 = 仅 `api_generate` 节点 + 词汇计数 22 → 23）承担；静默重写或手改 golden 属流程违规而非测试缺口。 |
| 5 | `packages/desktop/src/types/generated/**`（`bindings.ts` / `bindings.zod.ts` 等） | 生成物，MUST NOT 手改；唯一预期差异 = `changeStepKind` union 多一个 `'apiGenerate'`。由 `bindings:export` 重生成后 review diff（桌面端机械步骤），前端消费侧已由 `run-state.test.ts` / `run-step-node.test.tsx` 覆盖。 |
| 6 | `packages/desktop/package.json` 的 `version`（AC-13 版本半边） | 静态纪律：相对落地时 HEAD +1 patch、`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动、`check` 的三段命令串逐字不变。无可执行单测落点。 |
| 7 | `.dev-team/architecture/models/Backend/Core/Archi.md`（C12） | 理由文档的措辞面（「同一条解析链、两个消费面」六行），无机器断言；DD-15 的「只核对不重写」由人工比对（两面命名与实现一致、`bootstrap` 归检查面、零导出名、零判据清单）与 `docMissing` 类读数承接。 |
| 8 | `openspec/specs/**` 的 delta 形态（AC-14）：8 个能力目录、MODIFIED 块为基线整段拷贝后改、`### Requirement` 带 SHALL / MUST、每 requirement 至少一个 `#### Scenario:` | 规格文本的层级与词面机械校验（静态检查承接）；单测无被测源文件。 |
| 9 | AC-2 的全仓读数（`apiFindings` 的 `kind` 构成与条数与落地时基线逐条相等；`archi_api check` 三类差异空） | 跨全仓集成读数，落地时基线比对（桌面端机械步骤）。单测只覆盖分片：`paths_test`（检查面三态与四判据）、`mod_test`（投影面 / `bootstrap` / `symbols` 未换面）、`check_test`（kind / 档位 / 条数）。`docMissing` 的数字随文档债推进变化，MUST NOT 在断言里硬编码历史值。 |
| 10 | AC-13 的改动集边界：`git status --porcelain` ⊆ 变更范围清单（另加本 change 目录全量） | 静态门，单测无对应被测源文件；本相位只保证每条改动行有映射对或不可测试项登记。 |
