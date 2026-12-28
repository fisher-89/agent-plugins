# 测试设计: test-phase-prompt-only-batch

> **输入**: `proposal.md`（A1–A5 / 3 个涉及模块 / 2 个禁止修改模块 / AC-1…AC-9）、`design.md`（对齐说明 / `### 契约资产与接口面处置（接口面留白 / 无可用契约）` / D-1…D-10 / C1–C5 / 变更清单 3 模块 + `### 无归属` + `### 禁止修改文件` / 数据模型 / 依赖 / Q-1–Q-2）、5 份能力 delta spec（`desktop-phase-prompts` / `desktop-change-orchestration` / `desktop-test-execution` / `desktop-mutation-testing` / `desktop-checks-domain`，各含 `#### Scenario:` 与 `## Module Contract`）、`tasks.md`（阶段 0–8）、`explore.md`（§1 / §7 / §9）。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 文本与判据口径面变更——4 份角色 prompt md + 1 段 Rust 提示词字面量（`phase_attribution_section`）+ 1 行 Rust 私有兜底字面量（`suite_thresholds`）+ 3 份 `openspec/specs` 语料 + `package.json` 版本号。**0 条 Rust 既有断言必改**（AC-8）；公开导出名 / 签名 / 类型形状逐字不变；可观察行为变化限于：`phase_table()` 返回的 `PhaseAgentSpec.prompt` 文本、`decision_prompt()` 的 `test-execution` 归因段文本、私有 `suite_thresholds` 末档兜底值（空 suites 时的缺省 70/60/65）。**契约资产本相位零改动**（不写 `.i.*` / 不更新模块文档 / 拓扑零改动）；**0 条生产文件删除**。
> **测试框架与测区（实测）**: 后端 Rust workspace（`cargo nextest`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；`#![cfg_attr(test, allow(non_snake_case))]` 放行中文测试函数名；crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（已实测：`workflow/src/lib.rs` → `mod lib_test;`；`workflow/src/write/mod.rs` → `mod phase_table_test;`；`orchestration/src/protocol/mod.rs` → `mod prompt_test;`；`checks/src/testexec/mod.rs` → `mod mod_test;`）。提示词语料守卫经既有 `prompt_text(name)`（`CARGO_MANIFEST_DIR/src/prompts` 读盘，`include_str!` 的同一份字节）与 `phase_table(workflow_type)` 公开入口取数；源码自证用 `include_str!`；临时目录用 `tempfile::TempDir`。测试文件扩展名 `.rs`。
> **契约资产核对（`design.md` 变更清单；`archi_detail` / `archi_resolve` 实测）**:
> - 3 个涉及模块的协议文件**全部在盘可解析**：`packages/desktop/src-tauri/crates/core/workflow/src/lib.i.rs`（9 op / 77 具名类型）、`packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.i.rs`（7 op / 4 具名类型）、`packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型）；本次**零改动**（不写 `.i.*`）。
> - 3 份模块文档在盘、零改动：`.dev-team/architecture/models/Backend/Core/Workflow.md` / `.../Orchestration/Protocol.md` / `.../Infra/ChecksRuntime.md`；模型声明 `.dev-team/architecture/graph/model/*.toml` 逐字零改动（`archi_resolve` `gaps` 全空：`unowned` / `paths` / `entries` / `docs` / `protocols` 均 `[]`）。
> - 契约资产**无缺失**（T11 无缺口）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**（`design.md` 注记：三处代码改动均在模块内部，`suite_thresholds` 与 `phase_attribution_section` 为私有函数，4 份 prompt md 为 `include_str!` 内嵌文本）；三份协议文件本次**零新增 / 修改条目**（零 diff）⇒ 两侧零-vs-零，**一致性核对通过、无缺口**。
> - `design.md`「接口面留白 / 无可用契约」的语义 = **本次零接口面新增 / 修改条目**（不是协议文件不可用）：三份协议文件在盘可解析且有 op / 具名类型（过程 3「有效契约 = 协议文件可解析且有 op 或具名类型」成立）⇒ 测试面取 **协议文件的 op / 具名类型**（均按回归口径逐条覆盖，T10 契约面覆盖），**用例条件**取 `design.md`（C1–C3 / D-1…D-10）与 5 份 delta spec 的 `#### Scenario:`（MUST NOT 用协议文件替代行为来源）。不以「无可用契约」静默降级，也不以检查工具承接。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Workflow`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/core/workflow/` | **有效契约**（`lib.i.rs` 在盘可解析，9 op / 77 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议 op / 具名类型（回归口径）+ 行为条件取 design C1 / D-2 / D-3 / D-4 / D-6 / D-10 + `desktop-phase-prompts` delta 场景 + AC-1 / AC-2 / AC-3 / AC-7 / AC-8 | **模块级（恰一个章节）** | 入口同级 `…/core/workflow/src/lib_test.rs` + 既有语料守卫 `…/core/workflow/src/write/phase_table_test.rs` |
| `Backend.Core.Orchestration.Protocol`（module，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.rs`（path 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/core/orchestration/src/protocol/` | **有效契约**（`protocol/mod.i.rs` 在盘可解析，7 op / 4 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议 op / 具名类型（回归口径）+ 行为条件取 design C2 / D-5 + `desktop-change-orchestration` delta 场景 + AC-4 / AC-8 | **模块级（恰一个章节）** | 入口同级 `…/protocol/mod_test.rs` + 既有守卫 `…/protocol/prompt_test.rs` |
| `Backend.Infra.ChecksRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（path 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/infra/checks/` | **有效契约**（`checks/src/lib.i.rs` 在盘可解析，0 op / 11 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议具名类型（回归口径）+ 行为条件取 design C3 / D-1 + `desktop-checks-domain` delta 场景 + AC-6 / AC-8 | **模块级（恰一个章节）** | 入口同级 `…/infra/checks/src/lib_test.rs` + 既有 sidecar `…/infra/checks/src/testexec/mod_test.rs` |
| `### 无归属`（3 份 `openspec/specs/**/spec.md` / `packages/desktop/package.json` / `.dev-team/**` / `skills/js-unit-test/references/edge-cases.md` / change 自身文稿） | — | 无公开导出可测面（spec 文本 / 版本号 / 零改动文件）；产品测试零引用 `openspec/specs/**` 语料 | **无测试单元**（见 `## 不可测试项` 1–7） | — |

> **测试面与落点的唯一表达**: 3 个涉及模块入口均已声明 ⇒ **各恰一个模块级章节**，右侧首项均为入口同级测试文件（`…/core/workflow/src/lib_test.rs`（既有）、`…/protocol/mod_test.rs`（新）、`…/infra/checks/src/lib_test.rs`（新）），并含本次承接新增断言的既有测试文件（`…/write/phase_table_test.rs`、`…/protocol/prompt_test.rs`、`…/testexec/mod_test.rs`）。**模块内文件零文件级章节**（4 份 prompt md / `protocol/prompt.rs` / `testexec/mod.rs` 登记 `## 间接覆盖`）。本变更**无文件级章节**（无入口未声明 / 无入口模块）、**无「无测试变更」模块**（三模块均有可测行为变更：提示词文本 / 决策 prompt 归因段 / 缺省阈值兜底；且 design 的 `## 公共 API` / 类型两表零新增不代表无行为变化）。proposal 未明示「为既有公开面补测」⇒ 不属 test-only 补测；本设计承接 D-9 的**可选新增 needle** 作为新增断言（归测试相位按需承接），不新增既有断言改动。
> **范围越界面**: proposal `### 涉及模块` 3 组 = 3 个模块级章节，无扩面；`### 禁止修改模块` 2 组（`Backend.Core.Config` / `Backend.Core.Checks`）零测试单元（`## 不可测试项` 8）。`## 间接覆盖` 覆盖本次修改的全部 6 个模块内文件（4 份 prompt md + `prompt.rs` + `testexec/mod.rs`）。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **`预期` 列（A1）**：`test-design-planner.md` 的 `#### 用例` 表列定义改五列 `测试对象 \| 路径类型 \| 测试条件 \| 预期 \| 迭代类型` 并含「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；`test-design-evaluator.md` 的 T8-U4 列名同五列；`test-gen-generator.md` 按五列解析且「断言以 `预期` 列为准」；`test-gen-evaluator.md` 逐表对照含 `预期`、G3 含「断言覆盖 `预期` 列」；四份 md 内「四列」零命中 | `Backend.Core.Workflow`（模块级：`lib_test.rs` 经 `phase_table()` 入口的提示词面断言 + `write/phase_table_test.rs` 语料守卫）；`openspec/specs/desktop-phase-prompts/spec.md` 语料文本见 `## 不可测试项` 1 |
| AC-2 | **边界从协议类型形态取（A2）**：`test-design-evaluator.md` T3 判断依据含六形态清单（`Option<bool>` / `x?: boolean` 三态；`bool` / `x: boolean` 两态且 MUST NOT 要求「缺省未传」；`Option<T>` null 态；enum 变体每值 + 非法值；`Vec<T>` / `T[]` 空 / 单 / 多；`Result<T, E>` 或抛错签名至少一条异常用例）+「每个非法条件独立成例」+「负向路径…零副作用（零写盘、零计数、零广播）」；T10 含「协议文件原文的类型形态」与**与 T3 同形同序**的六形态清单且四条既有字面与 `\| T10 \| 契约面覆盖 \|` 逐字在场；授权句与过程 3 写成「T10 类型形态 + T14」（T11 仍只核存在性与明示的目标声明） | `Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 的 T3 / T10 / 授权句 / 过程 3 断言 + `lib_test.rs` 经 `phase_table()` 的 T10 四条既有 needle 回归） |
| AC-3 | **诚实红灯与白盒补用例（A3）**：`test-gen-generator.md` `## Rules` 含「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」；「只生成 test-design `用例` 表列出的用例」条含 `design.md` 无 `## 实现结构测绘` 节前置条件、白盒维度（见 T3 类型形态）、`[白盒]` 标题与「仍 MUST NOT 按源码公开导出另立用例」，「`## 间接覆盖`」禁令逐字保留；过程 3 同批收紧、`用例` 表之外的用例与 `白盒词表` 零残留 | `Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 语料断言 + `lib_test.rs` 经 `phase_table()` 入口断言）；`desktop-phase-prompts` 的 MODIFIED / ADDED 段口径见 `## 不可测试项` 1 |
| AC-4 | **决策 prompt F1~F6（A4）**：`phase_attribution_section("test-execution")` 在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前含 F1~F6 归因序——**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ **产码违约**（F5）→ **测试期望笔误**（F4）→ 规范存疑（F6），字面序 F1 → F2 → F3 → **F5** → **F4** → F6；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；`MUST NOT 改断言迁就实现`；既有 9 条 needle 与 `MUST NOT 擅自动范围外的代码` 逐字仍在；`## 覆盖率不足的归因框架` 仍恰一处；其它相位零注入断言零改动（新增文本不含 leak 三串） | `Backend.Core.Orchestration.Protocol`（模块级：`protocol/prompt_test.rs` 的 A4 断言与既有守卫回归 + `protocol/mod_test.rs` 的 `decision_prompt()` 公开面回归） |
| AC-5 | **阈值数字对齐（A5-a / A5-b）**：`desktop-test-execution` 的 rust 档阈值数字 lines 85 / branches 75 / functions 80；`desktop-mutation-testing` 阈值数字 desktop 60 / src-tauri 60、逐 suite 判定 scenario 为得分 52 / 68 ⇒ fail（desktop 未达标）；两份 spec 与 `.dev-team/config.json` 逐值一致；`.dev-team/config.json` 零 diff | —（spec 文本与 config 静态读数，见 `## 不可测试项` 1 / 4；无代码模块） |
| AC-6 | **缺省档对齐（A5-c）**：`crates/infra/checks/src/testexec/mod.rs` 的 `suite_thresholds` 末档兜底为 `(70.0, 60.0, 65.0)`（与 `core/config` 默认阈值同值）；四档定位顺序与签名零改动；旧字面量 80/70/75 零残留 | `Backend.Infra.ChecksRuntime`（模块级：`testexec/mod_test.rs` 的 `suite_thresholds()` 用例 + `lib_test.rs` 类型回归） |
| AC-7 | **边界表对齐（A5-d，桌面三份）**：`test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` 的边界表 `bool` 行标三态（`None（缺省未传）`）、`int / number` 行含 `NaN` / `±Infinity` / `-0`，三表同口径（边界值集合与「最少用例数」列逐行一致；`float` 行删除、其余行逐字保留） | `Backend.Core.Workflow`（模块级：`write/phase_table_test.rs` 的三表对拍断言 + `lib_test.rs` 经 `phase_table()` 入口断言） |
| AC-8 | **守卫成本**：**0 条 Rust 既有断言必改**——`cargo test -p workflow -p orchestration` 全绿零 diff；若做 A5-c 则 `cargo test -p checks -p checks-runtime -p config` 同绿；同批新增 needle 为**可选** | `Backend.Core.Workflow` / `Backend.Core.Orchestration.Protocol` / `Backend.Infra.ChecksRuntime`（三章各自的**回归**行：既有守卫原样复跑锚，见各章 `#### 用例`） |
| AC-9 | **架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更，不写 `.i.*`）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` 版本行不随动；`pnpm run -C ./packages/desktop check` 干净 | —（版本号 / 模型零改动 / 静态分析读数，见 `## 不可测试项` 2 / 5 / 10） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `Backend.Core.Workflow` 章的 `test-design-planner.md 用例表五列与预期列()` / `test-design-evaluator.md T8-U4 五列()` / `test-gen-generator.md 五列解析与断言以预期列为准()` / `test-gen-evaluator.md 逐表对照与G3预期列()` / `旧四列与旧词零残留()` / `phase_table()` 行。
> - **AC-2** → 同章 `test-design-evaluator.md T3 协议类型形态与两格()` / `test-design-evaluator.md T10 协议类型形态同形同序()` / `test-design-evaluator.md 读协议授权 T10+T14()` / `既有守卫零必改()` 行。
> - **AC-3** → 同章 `test-gen-generator.md 诚实红灯 Rule()` / `test-gen-generator.md 白盒补用例与过程3收紧()` / `旧四列与旧词零残留()` 行。
> - **AC-4** → `Backend.Core.Orchestration.Protocol` 章的 `decision_prompt()`（F1–F6 正向 / 字面序 / 插入位置 / 既有 needle / 零泄漏）/ `prompt.rs F1–F6 归因段文本()` 行。
> - **AC-6** → `Backend.Infra.ChecksRuntime` 章的 `suite_thresholds()`（缺省档 / 四档 / 旧字面量零残留）/ `build_sub_report()` 行。
> - **AC-7** → `Backend.Core.Workflow` 章的 `边界表三表同口径()` 行。
> - **AC-8** → 三章 `#### 用例` 的 `回归` 行：`既有守卫零必改()`（Workflow）/ `decision_prompt()` 既有 9 needle 与其它相位零注入（Protocol）/ `build_sub_report()` 与 `suite_thresholds()` 回归（ChecksRuntime）。
> - **AC-5 / AC-9** → `## 不可测试项` 1 / 2 / 4 / 5 / 10（无单元测试面）。

---

## 单元测试

### Backend.Core.Workflow -> packages/desktop/src-tauri/crates/core/workflow/src/lib_test.rs / packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`prompts/{test-design-planner,test-design-evaluator,test-gen-generator,test-gen-evaluator}.md` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。

**测试面**：协议文件 `crates/core/workflow/src/lib.i.rs` 在盘可解析（9 op / 77 具名类型），本次零 diff；`design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目** ⇒ 一致性核对零-vs-零通过；测试面取协议文件 op / 具名类型（回归口径）+ 行为条件取 `design.md` C1 / D-2 / D-3 / D-4 / D-6 / D-10 + `desktop-phase-prompts` delta 的 `#### Scenario:`（A1 / A2 / A3 / A5-d）+ AC-1 / AC-2 / AC-3 / AC-7 / AC-8。**协议文件是手写真相，未用 grep 源文件导出声明替代**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `…/core/workflow/src/lib_test.rs`（入口同级；新增断言 + 既有入口回归锚） | `phase_table()` 经公开入口的五列 / T3 / T10 / 诚实红灯 / 边界表断言；`checklist_entries()` 回归；`既有守卫零必改()` 入口面回归 |
| `…/core/workflow/src/write/phase_table_test.rs`（既有语料守卫；新增断言） | 4 份 prompt md 的 needle / 零残留 / 三表对拍断言（A1 / A2 / A3 / A5-d）+ T10 四条既有 needle / `\| T10 \| 契约面覆盖 \|` / `evaluator语料逐份项数与id序列守卫` 回归锚 |

#### 待测功能

- `backtrack_window_section()`: 回溯重做窗口段的文案与渲染单点（空集返回空串；非空以说明段起首 + 逐条定界 reason 原文，不截断 / 不压平 / 不 trim）
- `checklist_entries()`: 从 prompt 文本解析静态清单 (id, 检查项) 二元组（出现序去重；test-design evaluator 仍 14 项 T1…T14、test-gen evaluator 9 项 G1…G9）
- `derive_verdict()`: verdict 推导全局单点（checklist 全 pass → pass，否则 fail；空 checklist → pass）
- `iso_from_millis()`: UTC unix 毫秒 → ISO 8601 Rfc3339 串（格式失败降级空串）
- `locate_change()`: 按名称定位 change 目录（先探 worktree 树、再探进行中树；名字非合法单分量名 → None）
- `phase_table()`: 按工作流类型取相位表（requirement 10 相位 / test-only 7 相位；空白与大小写规范化命中，其余 → None）——本次变更面：返回的 PhaseAgentSpec.prompt 承载 4 份测试相位提示词新文本（A1 五列与预期列 / A2 T3 与 T10 协议类型形态 / A3 诚实红灯与白盒补用例 / A5-d 三份边界表对齐）
- `read_artifact()`: 按 kind 定位插件、按 source 重建候选后解析单个信封（kind / source 显式格式与包含性校验，越界 → None）
- `run_finish()`: run 收口落库（change 建档在案 + status 终态三值且非 interrupted 校验后单事务落账；interrupted 显式拒绝）
- `run_start()`: run 发起落库（run_id 非空 + change 建档在案校验后落 running 行）
- `test-design-planner.md 用例表五列与预期列()`: `#### 用例` 表列改五列 `测试对象 / 路径类型 / 测试条件 / 预期 / 迭代类型`；「至少被一行覆盖。」之后增「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；用例条件句逐字保留
- `test-design-evaluator.md T8-U4 五列()`: T8-U4 列名改五列（「无 `测试文件` 列」保留）
- `test-gen-generator.md 五列解析与断言以预期列为准()`: 过程 2 列名改五列；过程 7 句尾增「，断言以 `预期` 列为准」
- `test-gen-evaluator.md 逐表对照与G3预期列()`: 过程 3 逐行检查串增 `预期`；G3 增「断言覆盖 `预期` 列」
- `test-design-evaluator.md T3 协议类型形态与两格()`: T3 判断依据扩写为协议类型形态六形态清单 + 无协议兜底句 + 「每个非法条件独立成例」+「负向路径…零副作用（零写盘、零计数、零广播、不改脏原对象）」
- `test-design-evaluator.md T10 协议类型形态同形同序()`: T10 判断依据增「协议文件原文的类型形态」与跟 T3 同形同序的六形态清单；四条既有字面与「T10 契约面覆盖」表行整串逐字保留
- `test-design-evaluator.md 读协议授权 T10+T14()`: 输入段授权句改「读取协议文件用于 T10 类型形态与 T14 一致性核对」并注明 T11 只核存在性与明示的目标声明；过程 3 改「按 T10 / T14 读取协议文件…并核 T10 的类型形态边界行」
- `test-gen-generator.md 诚实红灯 Rule()`: `## Rules` 增「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」
- `test-gen-generator.md 白盒补用例与过程3收紧()`: 「只生成 test-design `用例` 表列出的用例」条含 `design.md` 无 `## 实现结构测绘` 节前置条件、白盒维度（见 `test-design-evaluator` 的 T3 类型形态）、describe 标题带 `[白盒]`、仍 MUST NOT 按源码公开导出另立用例；过程 3 同批收紧为「MUST NOT 按源码公开导出枚举另立用例」；`## 间接覆盖` 禁令逐字保留
- `边界表三表同口径()`: 三份 md（planner / evaluator / generator）边界表 `bool` 行 `True, False, None（缺省未传）`（最少 3）；`int / number` 行 `0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined`（7 edge + 1 normal）；`float` 行删除；其余行逐字保留；三表同名行逐字一致、表名不改
- `旧四列与旧词零残留()`: 四份 md 内「四列」零命中、旧四列串零命中、「白盒词表」零命中、「`用例` 表之外的用例」零残留
- `既有守卫零必改()`: 「T10 契约面覆盖」表行整串与 T10 四条既有 needle 逐字在场；T1–T14 项数 / ID 序列与 8 份 evaluator 合计 73 项不变；既有语料守卫原样复跑全绿
- `ActivePhase`: 协议类型（运行中 phase 状态线面：phase / attempt / startAt）
- `ActivePhaseState`: 协议类型（运行中 phase 状态中性快照）
- `AgentRole`: 协议类型（agent 步角色枚举：executor / evaluator / decision / spec_sync / resolve_conflicts）
- `ArchiveGroup`: 协议类型（archive 月份分组；month 为 None 即未知时间组，排组序列尾）
- `ArtifactDescriptor`: 协议类型（产物寻址清单项：kind / source / title / phase）
- `ArtifactEnvelope`: 协议类型（中间产物信封：kind / version / title / payload / fallbackText）
- `ArtifactInput`: 协议类型（matcher / parser 入参）
- `ArtifactPlugin`: 协议类型（一类产物的自包含插件 trait：matcher 判定命中、parser 产出信封）
- `ArtifactSpec`: 协议类型（产物清单项：相对路径 → phase 归属的权威来源）
- `AttemptRecord`: 协议类型（单次尝试记录：backtrack 目标 / 原因 + 三会话槽位）
- `BacktrackCommand`: 协议类型（回跳写命令：白名单 / 双端表位 / reason 长度校验在写面前置）
- `ChangeDetail`: 协议类型（change 详情聚合；id 为身份锚、name 恒裸名）
- `ChangeList`: 协议类型（change 列表：active 全量 + archive 按月分组）
- `ChangeLocation`: 协议类型（change 目录在 workspace 中的定位结果）
- `ChangeRunEdgeRecord`: 协议类型（run 执行图边行线面：四 kind 封闭集直出）
- `ChangeRunEntry`: 协议类型（单次 run 执行图条目：全史不截）
- `ChangeRunNodeRecord`: 协议类型（run 执行图节点行线面：全词汇封闭集直出）
- `ChangeSource`: 协议类型（change 来源枚举：active / archive）
- `ChangeStateRecord`: 协议类型（change 建档中性快照）
- `ChangeStateStore`: 协议类型（落库 port 缝 trait：读半边 + 写半边）
- `ChangeStatus`: 协议类型（change 状态二值枚举：active / archived）
- `ChangeSummary`: 协议类型（列表条目摘要：id / name / title / 状态面）
- `ChecklistEntry`: 协议类型（静态清单表一行：ID + 「检查项」权威正文）
- `ChecklistItem`: 协议类型（checklist 检查项）
- `ExploreDoc`: 协议类型（单篇 explore 笔记内容 DTO）
- `ExploreScanEntry`: 协议类型（导入扫描条目：stem + 可得修改时间）
- `MarkdownDocPlugin`: 协议类型（markdown-doc 产物插件：KIND / VERSION）
- `OnFail`: 协议类型（步失败语义枚举：`FeedbackLoop` / `Terminal` / `Escalate` + 缺省 `None`）
- `PhaseEntry`: 协议类型（一站流水线：该 phase 的全部 attempt 序列）
- `PhaseLogCommand`: 协议类型（落账写命令：verdict / report 长度 / 表位 / active_phase 匹配校验在写面前置）
- `PhaseStartState`: 协议类型（开相产出：attempt 写事务内推导）
- `PhaseStateRecord`: 协议类型（相位评估条目中性快照：checklist 按 evaluator 输出序）
- `RunEdgeEntry`: 协议类型（run 边整包条目：端点恒为节点身份串）
- `RunEdgeKind`: 协议类型（run 执行图边词汇枚举：forward / feedback / retry / backtrack）
- `RunEdgeStateRecord`: 协议类型（run 执行图边史行中性快照）
- `RunFinishCommand`: 协议类型（run 收口写命令：终态三值 + 节点整包 + 边整包 + active_phase 清位单事务）
- `RunNodeEntry`: 协议类型（run 节点整包条目：全词汇零过滤）
- `RunNodeStateRecord`: 协议类型（run 执行图节点史行中性快照；稳定身份键 (run_id, phase, attempt, step, …)）
- `RunStartCommand`: 协议类型（run 发起写命令：walker 起点第一写载荷）
- `RunStateRecord`: 协议类型（run 运行史主行中性快照）
- `RunStatus`: 协议类型（run 状态枚举：running / completed / stopped / failed / interrupted）
- `RunStepKind`: 协议类型（run 步词汇封闭集枚举：线格式 snake_case 词）
- `RunStepStatus`: 协议类型（run 步状态枚举：running / passed / failed / stopped）
- `StepCommand`: 协议类型（步骤审计写命令：八臂命令包络逐条落行）
- `StepDefinition`: 协议类型（计划步定义：相位内有序序列项）
- `StepGroup`: 协议类型（计划步分组枚举：exec / agent / git / gate）
- `StepKind`: 协议类型（相位机步骤种类封闭集枚举：九臂命令包络）
- `StepNode`: 协议类型（计划步节点全词汇枚举：线格式 snake_case 词）
- `StepStateRecord`: 协议类型（步骤审计行中性快照：审计 only）
- `StoreFault`: 协议类型（port 错误面枚举：`Db` / `Conflict` / `NotFound`）
- `TasksProgressPlugin`: 协议类型（tasks-progress 产物插件：KIND / VERSION）
- `Verdict`: 协议类型（评估 verdict 枚举：pass / fail）
- `ArchiveOutcome`: 协议类型（归档产出 IPC DTO）
- `ArchiveStageOutcome`: 协议类型（归档忽略面搬运产出：copied / detail）
- `BacktrackInput`: 协议类型（回溯输入：allowed 随行走带）
- `BacktrackOption`: 协议类型（回溯白名单项：相位 id + 特性描述 + 声明产物清单）
- `BacktrackOutcome`: 协议类型（回溯产出）
- `BacktrackWindowEntry`: 协议类型（一次未闭环回溯 = 一个窗口；reason 为唯一进 prompt 字段）
- `BootstrapProject`: 协议类型（依赖引导的单个项目锚点）
- `CreateOutcome`: 协议类型（创建产出 IPC DTO：id / name / 日期 / worktree / 警告清单）
- `DecisionLogOutcome`: 协议类型（挂账产出）
- `DeleteOutcome`: 协议类型（删除产出 IPC DTO）
- `InstallRun`: 协议类型（依赖引导安装产出：退出态 + 输出尾部摘要）
- `LastResult`: 协议类型（最近一次落账结果）
- `PhaseLogInput`: 协议类型（落账输入：checklist 用领域类型 + 会话槽位）
- `PhaseLogOutcome`: 协议类型（落账产出）
- `PhaseNextError`: 协议类型（路由错误封闭集枚举：`MaxRetriesExceeded` / `VerdictFail`）
- `PhaseNextOutcome`: 协议类型（路由产出：executor / evaluator prompt 已组装 + 白名单 + 步序列 / 产物清单）
- `PhaseStartOutcome`: 协议类型（开启阶段产出）
- `PhaseAgentSpec`: 协议类型（单相位角色会话规格：prompt + 模型档位；prompt 承载 4 份测试相位新文本）
- `PhaseDefinition`: 协议类型（单相位定义：计划步序列 + 产物清单 + 角色规格 + 直接前置依赖）
- `PromoteOutcome`: 协议类型（promote 产出 IPC DTO）
- `RepoProbe`: 协议类型（git 探测产出：基线 HEAD + 脏仓判定）
- `ResolvedPhaseSpec`: 协议类型（已组装的角色会话规格：静态主体 + 失败反馈段 / 回溯窗口段）
- `SessionAnchors`: 协议类型（进程内会话锚点：(change_id, run_id) → 相位记录行数基线）
- `WorktreePlacement`: 协议类型（落位 / 执行根派生产出）
- `WorktreePort`: 协议类型（git 工作面 port trait）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `test-design-planner.md 用例表五列与预期列()` | 正向 | 含五列列串 `测试对象 \| 路径类型 \| 测试条件 \| 预期 \| 迭代类型`；含句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；「用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述。」逐字保留 | 新增 |
| `test-design-planner.md 用例表五列与预期列()` | 异常 | 旧四列串 `测试对象 \| 路径类型 \| 测试条件 \| 迭代类型` 零命中；「四列」字样零命中 | 新增 |
| `test-design-evaluator.md T8-U4 五列()` | 正向 | T8-U4 行含五列列串；「无 `测试文件` 列」逐字保留 | 新增 |
| `test-gen-generator.md 五列解析与断言以预期列为准()` | 正向 | 过程 2 的 `用例` 表列串为五列；过程 7 句尾含「，断言以 `预期` 列为准」 | 新增 |
| `test-gen-evaluator.md 逐表对照与G3预期列()` | 正向 | 过程 3 逐行检查串含 `预期`；G3 含「断言覆盖 `预期` 列」 | 新增 |
| `旧四列与旧词零残留()` | 边界 | 四份 md 逐份：五列列名逐字一致（分隔符 ` \| `、次序 `测试对象` → `路径类型` → `测试条件` → `预期` → `迭代类型`）；既有「无 `测试文件` 列」句仍逐字在案 | 新增 |
| `旧四列与旧词零残留()` | 异常 | 四份 md 内「四列」零命中；旧四列串零命中；`test-gen-generator.md` 内「白盒词表」零命中、「`用例` 表之外的用例」零残留 | 新增 |
| `test-design-evaluator.md T3 协议类型形态与两格()` | 正向 | T3 行含六形态逐串：`Option<bool>` / `x?: boolean` 三态（显式开 / 显式关 / 缺省未传）、`bool` / `x: boolean` 两态（MUST NOT 要求「缺省未传」）、`Option<T>` 补 null 态、`enum` 变体 / 字面量 union 每枚举值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、返回 `Result<T, E>` 或抛错签名至少一条异常用例 | 新增 |
| `test-design-evaluator.md T3 协议类型形态与两格()` | 正向 | 含「每个非法条件独立成例」（一条用例不得并列两个及以上独立非法条件）与负向零副作用串「零写盘、零计数、零广播、不改脏原对象」；含无协议回落「参数类型边界映射参考」兜底句 | 新增 |
| `test-design-evaluator.md T10 协议类型形态同形同序()` | 正向 | T10 行含「协议文件原文的类型形态」与六形态清单；四条既有字面（「协议的每个 trait Ops 方法 / export declare 与类型声明」/「在 #### 待测功能 里有条目」/「在 #### 用例 里有用例」/「判据取引擎的接口面读数」）逐字在场；`\| T10 \| 契约面覆盖 \|` 整串在场 | 新增 |
| `test-design-evaluator.md T10 协议类型形态同形同序()` | 边界 | T3 与 T10 两行六形态清单并排比对同形同序（`Option<bool>` / `x?: boolean` → `bool` / `x: boolean` → `Option<T>` → enum → `Vec<T>` / `T[]` → `Result<T, E>` / 抛错签名） | 新增 |
| `test-design-evaluator.md 读协议授权 T10+T14()` | 正向 | 输入段授权句含「读取协议文件用于 T10 类型形态与 T14 一致性核对」并注明「T11 只核存在性与明示的目标声明」「T10 核协议类型形态在 `#### 用例` 表有对应边界行」；过程 3 含「按 T10 / T14 读取协议文件」与「并核 T10 的类型形态边界行」 | 新增 |
| `test-design-evaluator.md 读协议授权 T10+T14()` | 边界 | T11 行仍只核存在性与明示的目标声明（零「类型形态」字样）；授权句零把 T11 扩到类型形态 | 回归 |
| `test-gen-generator.md 诚实红灯 Rule()` | 正向 | `## Rules` 含全句「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」；该 bullet 与「只生成 test-design `用例` 表列出的用例」条相邻 | 新增 |
| `test-gen-generator.md 白盒补用例与过程3收紧()` | 正向 | 「只生成 test-design `用例` 表列出的用例」条含「`design.md` 无 `## 实现结构测绘` 节时」、「按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例」、「describe 标题带 `[白盒]`」、「仍 MUST NOT 按源码公开导出另立用例」；「`## 间接覆盖` 表列出的内部文件不生成测试文件」逐字保留 | 新增 |
| `test-gen-generator.md 白盒补用例与过程3收紧()` | 异常 | 过程 3 与 `## Rules` 同为「MUST NOT 按源码公开导出枚举另立用例」；「`用例` 表之外的用例」零残留；`白盒词表` 零命中 | 新增 |
| `边界表三表同口径()` | 正向 | 三份 md 各自含 `\| bool \| True, False, None（缺省未传） \| 3 \|` 与 `\| int / number \| 0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined \| 7 edge + 1 normal \|` | 新增 |
| `边界表三表同口径()` | 边界 | 三表同名类型行（`str` / `list / array` / `dict / object` / `Optional[T]` / `Enum`）边界值集合与「最少用例数」列逐行逐字一致；三表表名各自保留不改；`0` / `-1` / `MAX_INT` / `None` 边界仍在 | 新增 |
| `边界表三表同口径()` | 异常 | 三份 md 内 `\| float \|` 行零命中（独立 float 行已删）；`str` / `list / array` / `dict / object` / `Optional[T]` / `Enum` 行逐字保留未被连带改 | 新增 |
| `phase_table()` | 正向 | 经公开入口 `phase_table("requirement")` / `phase_table("test-only")` 取 `test-design` / `test-gen` 相位 `PhaseAgentSpec.prompt`：executor / evaluator 各含五列列串、`预期` 真值句、T3 / T10 形态清单、诚实红灯句、边界表 bool / int-number 行 | 新增 |
| `phase_table()` | 边界 | `workflow_type` 首尾空白 / 大小写（`" test-only "` / `"REQUIREMENT"`）仍命中；空串 / 未知 / 超长特殊字符类型 → `None` | 回归 |
| `phase_table()` | 回归 | 两表相位计数与序不变（requirement 10 相位 / test-only 7 相位）；executor / evaluator 装配位与 `{{change}}` 槽位不变 | 回归 |
| `checklist_entries()` | 回归 | 经 `phase_table` 取 8 份 evaluator prompt 解析项数与 ID 序列：test-design 14 项 T1…T14、test-gen 9 项 G1…G9，8 份合计 73 项（既有 `evaluator语料逐份项数与id序列守卫` 原样复跑） | 回归 |
| `既有守卫零必改()` | 回归 | `\| T10 \| 契约面覆盖 \|` 与 T10 四条既有 needle 逐字在场；`T1–T14` 口径在场、`T1–T11` 零残留；既有 `测试设计规划者契约面优先与派生来源` / `测试设计规划者自检与归因禁令与旧单一形态零残留` / `测试设计评估者清单第十项在场且前九项保留` / `测试设计评估者旧强约束零残留且工具位不变` / `测试设计评估者清单口径换面与项数随动` 原样复跑全绿 | 回归 |
| `backtrack_window_section()` | 回归 | 空集 → 空串；非空逐条定界 reason 原文（不截断 / 不压平 / 不 trim）；既有断言原样复跑 | 回归 |
| `derive_verdict()` | 回归 | checklist 全 pass → pass；含 fail → fail；空 checklist → pass；既有断言原样复跑 | 回归 |
| `iso_from_millis()` | 回归 | UTC unix 毫秒 → Rfc3339 串；格式失败降级空串；既有断言原样复跑 | 回归 |
| `locate_change()` | 回归 | worktree 树优先 / 进行中树次之；非法单分量名 → `None`；既有断言原样复跑 | 回归 |
| `read_artifact()` | 回归 | `kind` / `source` 校验（相对路径分量限制 + canonical 包含性）；越界 / 缺失 → `None`；无清单上下文标题退回文件名主干；既有断言原样复跑 | 回归 |
| `run_finish()` | 回归 | 终态三值且非 interrupted 才落账；interrupted 显式拒绝；单事务落账；既有断言原样复跑 | 回归 |
| `run_start()` | 回归 | run_id 空白 / change 未建档显式拒绝；合法落 running 行；既有断言原样复跑 | 回归 |
| `ActivePhase` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ActivePhaseState` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `AgentRole` | 回归 | 枚举五值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `ArchiveGroup` | 回归 | 协议类型形状逐字不变（month 为 None 分组规则既有断言原样复跑） | 回归 |
| `ArtifactDescriptor` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ArtifactEnvelope` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ArtifactInput` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ArtifactPlugin` | 回归 | 插件 trait 面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ArtifactSpec` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `AttemptRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BacktrackCommand` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeDetail` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeList` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeLocation` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeRunEdgeRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeRunEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeRunNodeRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeSource` | 回归 | 枚举两值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `ChangeStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeStateStore` | 回归 | 落库 port trait 方法面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChangeStatus` | 回归 | 枚举两值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `ChangeSummary` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ChecklistEntry` | 回归 | 协议类型形状逐字不变；`checklist_entries()` 解析条目仍为该形状（既有断言原样复跑） | 回归 |
| `ChecklistItem` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ExploreDoc` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ExploreScanEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `MarkdownDocPlugin` | 回归 | 插件类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `OnFail` | 回归 | 枚举三值 + 缺省 None 语义逐字不变（既有断言原样复跑） | 回归 |
| `PhaseEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseLogCommand` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseStartState` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunEdgeEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunEdgeKind` | 回归 | 枚举四值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `RunEdgeStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunFinishCommand` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunNodeEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunNodeStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunStartCommand` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunStatus` | 回归 | 枚举五值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `RunStepKind` | 回归 | 枚举变体词面逐值不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RunStepStatus` | 回归 | 枚举四值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `StepCommand` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `StepDefinition` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `StepGroup` | 回归 | 枚举四值逐值与派生分组规则逐字不变（既有断言原样复跑） | 回归 |
| `StepKind` | 回归 | 枚举九值词面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `StepNode` | 回归 | 枚举变体词面逐值不变（既有断言原样复跑；本变更零改动） | 回归 |
| `StepStateRecord` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `StoreFault` | 回归 | 枚举三值逐值与 `Display` 前缀语义逐字不变（既有断言原样复跑） | 回归 |
| `TasksProgressPlugin` | 回归 | 插件类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `Verdict` | 回归 | 枚举两值逐值与 `derive_verdict` 语义逐字不变（既有断言原样复跑） | 回归 |
| `ArchiveOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ArchiveStageOutcome` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BacktrackInput` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BacktrackOption` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BacktrackOutcome` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BacktrackWindowEntry` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `BootstrapProject` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `CreateOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `DecisionLogOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `DeleteOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `InstallRun` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `LastResult` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseLogInput` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseLogOutcome` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseNextError` | 回归 | 枚举两值逐值与决策唤起语义逐字不变（既有断言原样复跑） | 回归 |
| `PhaseNextOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseStartOutcome` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `PhaseAgentSpec` | 回归 | `prompt` + 模型档位两字段形状逐字不变；`prompt` 经 `phase_table()` 承载新文本（见 `phase_table()` 正向行） | 回归 |
| `PhaseDefinition` | 回归 | 计划步序列 / 产物清单 / 角色规格 / 前置依赖字段面逐字不变（既有装配断言原样复跑） | 回归 |
| `PromoteOutcome` | 回归 | 出线 DTO 字段面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `RepoProbe` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `ResolvedPhaseSpec` | 回归 | 已组装会话规格形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `SessionAnchors` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `WorktreePlacement` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `WorktreePort` | 回归 | git 工作面 port trait 方法面逐字不变（既有断言原样复跑；本变更零改动） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：经既有 `prompt_text(name)` 用真实 `std::fs::read_to_string` 读产品 prompt md（`include_str!` 的同一份字节）+ 真实 `phase_table()` 内嵌文本；断言全为纯函数 / 静态文本判据，无 IO 替身与子进程 | 全部用例 |

### Backend.Core.Orchestration.Protocol -> packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod_test.rs / packages/desktop/src-tauri/crates/core/orchestration/src/protocol/prompt_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`protocol/prompt.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。

**测试面**：协议文件 `crates/core/orchestration/src/protocol/mod.i.rs` 在盘可解析（7 op / 4 具名类型），本次零 diff；`design.md` 两表零新增 / 零修改条目 ⇒ 一致性核对零-vs-零通过；测试面取协议文件 op / 具名类型（回归口径）+ 行为条件取 `design.md` C2 / D-5 + `desktop-change-orchestration` delta 的 `#### Scenario:`（A4）+ AC-4 / AC-8。`decision_prompt` 签名与出参零变化，仅 `test-execution` 归因段正文文本变化（`prompt.rs` 私有 `phase_attribution_section`）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `…/protocol/mod_test.rs`（入口同级；新文件） | 7 op + 4 具名类型回归锚（公开子模块 `decision` / `prompt` / `verdict` 的公开函数面） |
| `…/protocol/prompt_test.rs`（既有守卫；新增断言） | A4 的 F1–F6 正向 / 字面序 / 插入位置 / 既有 9 needle / 其它相位零泄漏 / 单点自证 + 既有段序回归锚 |

#### 待测功能

- `ensure_backtrack_allowed()`: 越权 backtrack 预校验（非 backtrack 恒通过；目标不在白名单即 Err，拒绝文案两类：自环 / 通用越权）
- `decision_prompt()`: 决策 prompt 有界输入组装（变更目录行 + 回溯重做窗口 + 失败报告 + fail checklist + 按 phase 注入的归因段 + 写权分工 + 白名单 + 候选 report + 两动作封闭集）——本次变更面：`test-execution` 归因段在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前增 F1–F6 归因序（F5 先于 F4）
- `evaluator_prompt()`: evaluator prompt：静态角色知识主体 + 输出协议附录（落账红线 + `finish_step` 收口 + 字数上限）
- `merge_conflict_prompt()`: 归档链解冲突 prompt（change name + 冲突清单内文件为唯一可编辑范围）
- `spec_sync_prompt()`: 归档链 delta specs 同步 prompt（按 ADDED / MODIFIED / REMOVED / RENAMED 增量语义，只编辑 `openspec/specs/**`）
- `validate_decision()`: `finish_step` 的 decision 形态参数校验（action tag 封闭集 → 必填字段 → reason 长度上限）
- `validate_checklist()`: `finish_step` 的 evaluator 形态参数校验（形状 → ID 三分类 → report 上限 → title 与权威正文比对 → verdict 推导）
- `CandidateReport`: 协议类型（候选相位最近一次 eval report：phase / verdict / report 三字段）
- `DecisionAction`: 协议类型（决策动作封闭集枚举：backtrack / stop）
- `DecisionInput`: 协议类型（决策有界输入：phase / attempt / change / fail_checklist / fail_report / allowed / candidates / backtrack_window 八字段，零增删）
- `EvaluatorChecklist`: 协议类型（verdict 封闭结构：verdict / report / checklist 三字段）
- `prompt.rs F1–F6 归因段文本()`: `phase_attribution_section("test-execution")` 在 ③ 的止损句之后、`MUST NOT 擅自动范围外的代码。` 之前插入两行 F1–F6 文本（`\n\` 续行、同一 `&'static str` 字面量内、不新增段题、字面序 F1 → F2 → F3 → F5 → F4 → F6）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `decision_prompt()` | 正向 | `phase = "test-execution"` ⇒ prompt 含「**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）」「再疑**产码违约**（F5）」「再疑**测试期望笔误**（F4）」「最后是规范存疑（F6）」 | 新增 |
| `decision_prompt()` | 正向 | 含「F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`」与「**MUST NOT 改断言迁就实现**」 | 新增 |
| `decision_prompt()` | 边界 | 字面序 F1 → F2 → F3 → F5 → F4 → F6：六个 token 的 `find` 索引严格递增，且 F5 索引 < F4 索引（首括号不含 F4，F4 只在「再疑**测试期望笔误**（F4）」出现） | 新增 |
| `decision_prompt()` | 边界 | 新段落在 ③ 止损句（「或先经 `ask_user_question` 征询用户。」）之后、`MUST NOT 擅自动范围外的代码。` 之前 | 新增 |
| `decision_prompt()` | 边界 | `block_count(prompt, "## 覆盖率不足的归因框架") == 1`（不新增段题）；`prompt` 内 `## ` 段题集合不新增标题 | 回归 |
| `decision_prompt()` | 回归 | 既有 9 条 needle（① **用例设计遗漏** / 回溯 `test-design` / ② **文档落后于代码** / ③ **模块间依赖 / 接口设计不合理** / 回溯 **契约写权相位** / test-only 的 `code-analyze` / `proposal` 亦可承接 / `stop`，`reason` 写清根因 / 影响面 / 建议 / `ask_user_question`）与 `MUST NOT 擅自动范围外的代码` 逐字在场；① / ② / ③ 三根因行逐字不变 | 回归 |
| `decision_prompt()` | 异常 | 其它相位（`implement` / `dev-design` / `code-review` / `test-gen` / 空串 / `"test-execution "`）⇒ 零归因段标题、零 leak 三串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`） | 回归 |
| `decision_prompt()` | 异常 | 新增段切片内 leak 三串零命中（新增文本自身不引入泄漏；三串只落在既有 ① / ② / ③ 与止损句） | 新增 |
| `decision_prompt()` | 回归 | 段序（窗口 → 报告 → 清单 → 归因 → 白名单 → 候选 → 报告文件）与既有段逐字不变（既有 `decision_prompt归因段段序与既有段零扰动` 原样复跑） | 回归 |
| `decision_prompt()` | 边界 | 空 `fail_report` / 空 checklist / 空 allowed / 空 candidates 输入下 F1–F6 段落仍在场（段内容与输入内容无关） | 新增 |
| `prompt.rs F1–F6 归因段文本()` | 边界 | `include_str!("prompt.rs")` 内 `## 覆盖率不足的归因框架` 字面量恰一处、`fn phase_attribution_section(` 在场、`tera` 零命中（既有 `decision_prompt零tera源码自证` 原样复跑） | 回归 |
| `prompt.rs F1–F6 归因段文本()` | 边界 | F1–F6 两行落在 `"test-execution" =>` 臂的同一 `&'static str` 字面量内（`\n\` 续行；不新增 `format!` / 第二份文案 / 新段题） | 新增 |
| `ensure_backtrack_allowed()` | 回归 | 非 backtrack 恒 `None`；backtrack 目标在白名单内 `None`；不在白名单 `Some`（自环 / 通用两类拒绝文案）；既有断言原样复跑 | 回归 |
| `evaluator_prompt()` | 回归 | 静态角色主体逐字节保真 + 输出协议附录（`finish_step` 收口与落账红线）；既有断言原样复跑 | 回归 |
| `merge_conflict_prompt()` | 回归 | change name 原样插值 + 逐条冲突路径；空列表 / 单元素 / 超大列表 / 特殊路径边界既有断言原样复跑 | 回归 |
| `spec_sync_prompt()` | 回归 | change name 原样插值 + 增量合并语义 + 只编辑 `openspec/specs/**` 红线；空串 / 超长 / 特殊字符边界既有断言原样复跑 | 回归 |
| `validate_decision()` | 回归 | action tag 封闭集 → 必填字段 → reason 长度上限；既有断言原样复跑 | 回归 |
| `validate_checklist()` | 回归 | 形状 → ID 三分类比对 → report 上限 → verdict 推导（模型传入 verdict 忽略）；既有断言原样复跑 | 回归 |
| `CandidateReport` | 回归 | 协议类型形状逐字不变（既有断言原样复跑；本变更零改动） | 回归 |
| `DecisionAction` | 回归 | 枚举两值逐值与线格式词逐字不变（既有断言原样复跑） | 回归 |
| `DecisionInput` | 回归 | 八字段有界输入形状逐字不变（零增删；既有断言原样复跑） | 回归 |
| `EvaluatorChecklist` | 回归 | 三字段闭合结构逐字不变（既有断言原样复跑；本变更零改动） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：被测 op 均为纯函数（零 IO / 零子进程 / 零运行时状态）；输入由既有 `DecisionInput` 夹具（`base_input()` / `allowed_phase()` 等）构造 | 全部用例 |

### Backend.Infra.ChecksRuntime -> packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`testexec/mod.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。

**测试面**：协议文件 `crates/infra/checks/src/lib.i.rs` 在盘可解析（0 op / 11 具名类型），本次零 diff；`design.md` 两表零新增 / 零修改条目 ⇒ 一致性核对零-vs-零通过；测试面取协议文件 11 具名类型（回归口径）+ 行为条件取 `design.md` C3 / D-1 + `desktop-checks-domain` delta 的 `#### Scenario:`（A5-c）+ AC-6 / AC-8。**可达性说明**：`suite_thresholds` 为 `testexec` 私有函数，末档兜底仅空 suites 可达（生产路径 `suites` 来自 config 且正常非空 ⇒ 不可达），公开入口 `ProcessTestExecution::run` 观测不到 ⇒ 新增行为用例落**既有同 crate 内部 sidecar `testexec/mod_test.rs`**（`testexec` 子模块可直接调私有函数，不新增任何导出）；入口级 `lib_test.rs` 承载 11 类型公开面回归锚。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `…/infra/checks/src/lib_test.rs`（入口同级；新文件） | 11 具名类型回归锚（`report_view` 公开视图类型 + 三个零字段 trait 执行体类型） |
| `…/infra/checks/src/testexec/mod_test.rs`（既有 sidecar；新增断言） | `suite_thresholds()` 缺省档 / 四档定位 / root 归一 / 旧字面量零残留 + 既有 `build_sub_report` 回归锚 |

#### 待测功能

- `suite_thresholds()`: 覆盖阈值四档解析（framework + root 精确 → 框架 → 首个 suite → 缺省档）——本次变更面：末档兜底 `.unwrap_or((80.0, 70.0, 75.0))` → `.unwrap_or((70.0, 60.0, 65.0))`（与 `core/config` 默认 `CoverageThresholds::default()` 同值）
- `ProcessStaticCheck`: 协议类型（静态检查门禁执行体：零字段、无状态）
- `ProcessTestExecution`: 协议类型（测试与覆盖率门禁执行体：零字段、无状态）
- `ProcessMutation`: 协议类型（突变门禁执行体：零字段、无状态）
- `CaseCountsView`: 协议类型（用例计数四项视图：total / passed / failed / skipped）
- `PlanCoverageView`: 协议类型（suite 覆盖率判定视图：pass + 实测三维 + 阈值三维）
- `MutationCountsView`: 协议类型（突变计数八项视图：killed / survived / timeout / noCoverage / compileError / runtimeError / ignored / total）
- `PlanMutationView`: 协议类型（suite 突变判定视图：pass / score / threshold / counts）
- `FileCoverageView`: 协议类型（单文件覆盖视图：三维百分点 + 三维原始计数）
- `FileTestReport`: 协议类型（单文件测试结果视图：覆盖与突变两侧并集）
- `PlanTestReport`: 协议类型（单 suite 报告视图：身份 / 计数 / 覆盖 / 突变 / 逐文件行 / error）
- `ChangeTestReport`: 协议类型（变更最近一次 test-execution 聚合视图：generatedAt / conclusion / durationSeconds / tests / plans）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `suite_thresholds()` | 边界 | `suites` 为空（四档全不命中）→ lines 70.0 / branches 60.0 / functions 65.0，与 `config::CoverageThresholds::default()`（`COVERAGE_LINES_DEFAULT` / `COVERAGE_BRANCHES_DEFAULT` / `COVERAGE_FUNCTIONS_DEFAULT`）逐值相等 | 新增 |
| `suite_thresholds()` | 正向 | 第一档（framework + root 精确命中）返回命中 suite 的 `coverage` 三值（不被框架档 / 首档抢占） | 新增 |
| `suite_thresholds()` | 边界 | root 归一：suite root `app/` 与 `app\` 均与 plan root `app` 同命中第一档（尾斜杠 / 反斜杠归一） | 新增 |
| `suite_thresholds()` | 正向 | 第二档（framework 命中、root 不同）返回该 framework 命中 suite 的阈值 | 新增 |
| `suite_thresholds()` | 边界 | 第三档（无 framework 命中）返回 `suites.first()` 的阈值；多 suite 时取首项 | 新增 |
| `suite_thresholds()` | 异常 | `include_str!("mod.rs")` 内旧兜底字面量 `(80.0, 70.0, 75.0)` 零命中；`.unwrap_or((70.0, 60.0, 65.0))` 在场 | 新增 |
| `suite_thresholds()` | 回归 | 四档定位顺序 / 函数签名 / 返回类型零改动（无第五档）；`suite_thresholds` 保持私有，`CoverageThresholds` 未新增 `Default` 实现 | 回归 |
| `build_sub_report()` | 回归 | 空 suites 下既有 `子报告findings_降级注零注入且结论仍pass` 与 `子报告findings_真红plan错误面不回退` 原样复跑全绿（measured 90 / 80 / 85 在新缺省 70 / 60 / 65 下仍达阈，结论不翻面） | 回归 |
| `ProcessTestExecution` | 回归 | 公开 trait 入口 `run()` 装配与既有执行链断言原样复跑（执行链零改动；`coverage_meets_thresholds` 判定点仍只在子报告层逐 suite） | 回归 |
| `ProcessStaticCheck` | 回归 | 协议类型形状与执行体既有断言原样复跑（本变更零改动） | 回归 |
| `ProcessMutation` | 回归 | 协议类型形状与执行体既有断言原样复跑（本变更零改动） | 回归 |
| `CaseCountsView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `PlanCoverageView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `MutationCountsView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `PlanMutationView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `FileCoverageView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `FileTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `PlanTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `ChangeTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock | 零 mock：`suite_thresholds` / `build_sub_report` 为纯函数，输入用既有 `head_plan` / `head_execution` 夹具 + 测试内构造的 `config::TestSuite` fixture（逐例覆写 `root` / `framework` / `coverage`）；零 spawn、零文件系统、零环境变量注入 | `suite_thresholds()` / `build_sub_report()` 用例 |
| 无 mock（既有执行链回归） | 既有 `ProcessTestExecution` / `ProcessStaticCheck` / `ProcessMutation` 回归锚沿用各既有 sidecar 夹具（shim 环境等属既有测试边界，本变更零新增、零改写） | 执行体类型回归用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md` | `test-design-planner.md 用例表五列与预期列()`、`边界表三表同口径()`、`旧四列与旧词零残留()`、`phase_table()` | `design.md` C1 文件表（A1-a / A5-d）+ `write/phase_table.rs` 的 `include_str!("../prompts/test-design-planner.md")` 装配（`phase_table()` op 的 `PhaseAgentSpec.prompt` 直出该文本） |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md` | `test-design-evaluator.md T8-U4 五列()`、`test-design-evaluator.md T3 协议类型形态与两格()`、`test-design-evaluator.md T10 协议类型形态同形同序()`、`test-design-evaluator.md 读协议授权 T10+T14()`、`边界表三表同口径()`、`checklist_entries()` | `design.md` C1 文件表（A1-b / A2 / A5-d）+ `include_str!` 装配（`phase_table()` 返回的 evaluator `prompt`）+ `checklist_entries()` 解析面 |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-gen-generator.md` | `test-gen-generator.md 五列解析与断言以预期列为准()`、`test-gen-generator.md 诚实红灯 Rule()`、`test-gen-generator.md 白盒补用例与过程3收紧()`、`边界表三表同口径()`、`旧四列与旧词零残留()` | `design.md` C1 文件表（A1-c / A3 / A5-d）+ `include_str!` 装配（`phase_table()` 返回的 executor `prompt`） |
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-gen-evaluator.md` | `test-gen-evaluator.md 逐表对照与G3预期列()`、`checklist_entries()` | `design.md` C1 文件表（A1-d）+ `include_str!` 装配（`phase_table()` 返回的 evaluator `prompt`） |
| `Backend.Core.Orchestration.Protocol` | `packages/desktop/src-tauri/crates/core/orchestration/src/protocol/prompt.rs` | `decision_prompt()`（正向 / 字面序 / 插入位置 / 既有 needle / 零泄漏各行）、`prompt.rs F1–F6 归因段文本()` | `design.md` C2 文件表（A4）+ 入口实现调用链：`decision_prompt()` op → `attribution_section()` → 私有 `phase_attribution_section("test-execution")` |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs` | `suite_thresholds()`（缺省档 / 四档 / root 归一 / 旧字面量零残留各行）、`build_sub_report()` | `design.md` C3 文件表（A5-c）+ 入口实现调用链：`ProcessTestExecution::run` → `execute()` → `build_sub_report()` → 私有 `suite_thresholds()` |

---

## 不可测试项

1. **无归属 · 规格语料（3 份 `openspec/specs/**/spec.md`）**：`openspec/specs/desktop-phase-prompts/spec.md`（A1-e 三处四列→五列，AC-1）、`openspec/specs/desktop-test-execution/spec.md`（A5-a 行 300 阈值数字，AC-5）、`openspec/specs/desktop-mutation-testing/spec.md`（A5-b 阈值句 + scenario 52 / 68，AC-5）。`openspec/**` 在模型 exclude 清单（无模块落点），产品测试零引用 `openspec/specs/**` 语料 ⇒ **无单元测试单元**；口径对拍（与 `.dev-team/config.json` 逐值一致、旧数字 / 旧四列零残留）为静态文本读数，归归档 `spec_sync_prompt` 全量合并（D-8，幂等）与收口人工对拍，本设计不造测试单元、不以检查工具承接。
2. **`packages/desktop/package.json`（C5 / AC-9）**：`version` `0.8.21` → `0.8.22`（patch +1）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行（`0.1.0`）不随动——JSON 静态读数，**无单元测试单元**。
3. **`skills/js-unit-test/references/edge-cases.md`（无归属，Q-1）**：`archi_resolve` 读数 `element = null`（不在任何模块覆盖范围）、desktop 包零引用；`design.md` 判**本变更零改动**（A5-d 只落桌面三表）⇒ 无测试单元，不为其新建元素 / capability。
4. **`.dev-team/config.json`（AC-5）**：零 diff（两 suite `coverage` 85/75/80、`mutation.score` 60/60 为现行值，判定读 config，MUST NOT 改）——无测试单元。
5. **`.dev-team/architecture/**`（AC-9 · 拓扑零改动 / 契约资产零改动）**：模型声明（`graph/model/*.toml`）、模块文档（`Workflow.md` / `Protocol.md` / `ChecksRuntime.md`）、3 份协议文件（`workflow/src/lib.i.rs` / `protocol/mod.i.rs` / `checks/src/lib.i.rs`）**均在盘**、本变更逐字零改动（不写 `.i.*`、不调 `archi_element` / `archi_relation` / `archi_contract`）——契约资产核对通过（无缺失项），无测试单元。
6. **`.dev-team/todo.md`**：零改动（proposal 明确不做：快照行另议）——无测试单元。
7. **`openspec/changes/test-phase-prompt-only-batch/**`**：change 自身文稿（`proposal` / `explore` / `design` / `tasks` / `specs/**` / `reports/**`），`openspec/**` exclude、非产品面——非测试对象。
8. **禁止修改模块（proposal `### 禁止修改模块`）**：`Backend.Core.Config`（5 文件：`Cargo.toml` / `config.schema.json` / `src/{lib.rs,lib.i.rs,lib_test.rs}`）/ `Backend.Core.Checks`（61 文件）——零改动，不进测试面、无测试单元。
9. **术语澄清（非缺口登记）**：`design.md` 把 3 个涉及模块记「接口面留白 / 无可用契约」，其义为本次**零接口面新增 / 修改条目**（`design.md`「公共函数 / API」与「类型定义」两表零行）；三份协议文件在盘可解析且有 op / 具名类型（`Workflow` 9 op / 77 类型、`Protocol` 7 op / 4 类型、`ChecksRuntime` 0 op / 11 类型），本次零 diff ⇒ 一致性核对两侧零-vs-零、无缺口 ⇒ 测试面按过程 3 / 4b 取协议文件 op / 具名类型（T10 契约面覆盖），**未静默降级**。契约资产在盘（T11 无缺失）。
10. **静态检查与门禁读数（AC-8 / AC-9）**：`cargo test -p workflow -p orchestration` / `cargo test -p checks -p checks-runtime -p config`（既有守卫零改动全绿）、`pnpm run -C ./packages/desktop check`、`cargo fmt --check` / `cargo clippy`、`archi_check`（起点 `status = warnings` / `passed = true`）——桌面端门禁 / 静态检查步骤，非单元测试单元；本设计不复制命令串。
11. **A5-c 兜底路径与公开入口可达性**：`suite_thresholds` 末档兜底在生产路径不可达（`suites` 与 plans 同源于 config 且正常非空）⇒ 不能经公开入口 `ProcessTestExecution::run` 观测；新增行为用例落既有同 crate 内部 sidecar `testexec/mod_test.rs`（`testexec` 子模块可直接调私有函数，不新增导出），入口级 `lib_test.rs` 承载 11 具名类型公开面回归。此为设计说明、**非测试缺口**。
