# 提案：测试环节 prompt-only 第一批（A1–A5）

## 问题

**这个测试环节不缺覆盖率，缺的是「预期从哪来」和「写错谁说」** —— 五处缺口全在文本与判据口径面（4 份 prompt md + 3 份 spec 的文本 + 1 行 Rust 常量），改完 **0 条 Rust 守卫必改**。

1. **断言真值来自实现反推**：`test-design` 的 `#### 用例` 表 4 列（`测试对象 | 路径类型 | 测试条件 | 迭代类型`）没有「预期」列，`test-gen` 是 Low 档、只能读源码自己推 ⇒ 桌面端的断言真值 100% 落在 `[infer]` 一档（ST 真值五级 `[tool] > [spec] > [golden] > [prop] > [infer]`，`[infer]` 占比 > 30% 即应告警）。
2. **边界不从协议类型形态取（黑盒反掩盖）**：`test-design-evaluator` 的 T3 只说「每个参数根据数据类型选择边界用例」并指向一张与语言无关的类型表；协议已换成原生 i 文件（`Option<bool>` / `bool` / `Option<T>` / enum / `Vec<T>` / `Result` 的形态直接可读），判据却不认这些形态；evaluator 读协议文件的授权也只到 T14。顺着源码只能测出「写了但写错」，永远测不出「需求要校验而源码漏写」。
3. **写错时没有「保持红灯」的约束**：`test-gen-generator` 的 `## Rules` 无「不得改断言迁就实现」；而 backtrack 白名单取 `table[..=idx]`、`test-gen` 恰好在内 —— Low 档被回退一次后最容易把红断言改绿。
4. **判红归因缺「测试代码自身」一格**：决策 prompt 的「覆盖率不足的归因框架」三分支全指上游（① 用例设计遗漏 → `test-design`；② 文档落后于代码 → 契约写权相位；③ 模块间依赖 / 接口设计不合理 → 同一写权相位），没有「测试代码自身写错」；而 ST 的 F1~F6 归因序里 **F5（产码违约）排在 F4（测试期望笔误）之前**。
5. **spec 数字与现行值分叉**：`e031df28c875`（2026-11-26，`refactor(desktop): lower test threshold`）把 coverage 90/85/90 → **85/75/80**、mutation 80/70 → **60/60**，spec 没随动；`crates/infra/checks` 的 `suite_thresholds` 末档兜底仍是 80/70/75，与 `core/config` 默认（70/60/65）两套；三份桌面边界表的 `int / number` 行缺 `NaN` / `±Infinity` / `-0`，`bool` 行的 `None` 未标「缺省未传」。

## 提案

1. **A1 —— 用例表加「预期」列（真值独立）**
   - `test-design-planner.md` 的 `#### 用例` 表列改五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`，并加一句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」。
   - `test-design-evaluator.md` 的 T8-U4 列名同改五列；`test-gen-generator.md` 按五列解析、断言以 `预期` 列为准；`test-gen-evaluator.md` 的逐表对照增 `预期`、G3 增「断言覆盖 `预期` 列」。
   - `desktop-phase-prompts` 内三处「四列」口径（正文 + scenario 标题 + scenario 断言）同批换五列。
2. **A2 —— T3 + T10：边界从协议类型形态取（黑盒反掩盖）**
   - T3 判断依据扩写：有协议文件时边界取**协议类型形态**（`Option<bool>` / `x?: boolean` → 三态；`bool` / `x: boolean` → 两态，MUST NOT 要求「缺省未传」；`Option<T>` → 补 null 态；enum 变体 / 字面量 union → 每枚举值 + 非法值；`Vec<T>` / `T[]` → 空 / 单 / 多；`Result<T, E>` 或抛错签名 → 至少一条异常用例），无协议时回落既有「参数类型边界映射参考」；另带两格「**每个非法条件独立成例**」与「**负向路径**显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象）」。
   - T10 判断依据增「协议文件原文的类型形态亦各自有边界行」，其形态清单与 T3 **同形同序**（同一组形态、同一次序）。
   - evaluator 读协议文件的授权从 T14 扩到 **T10 类型形态 + T14**（输入段授权句 + 过程 3 同批改）。
3. **A3 —— test-gen-generator 诚实红灯（两句 Rules + 松一条）**
   - `## Rules` 增一条：不得为了让测试通过而修改断言迁就实现 —— 按 `预期` 列写断言并保持红灯，在报告中点名冲突。
   - 「只生成 test-design `用例` 表列出的用例」松为：`design.md` 无 `## 实现结构测绘` 节时可按白盒维度（见 T3 类型形态）自行补白盒用例，describe 标题带 `[白盒]`，仍 MUST NOT 按源码公开导出另立用例。松绑同时落 generator md 与 `desktop-phase-prompts` 的 MODIFIED 段（原 requirement 的「MUST NOT 按源码公开导出枚举或新增用例」改为「MUST NOT 按源码公开导出枚举另立用例」，白盒补用例的条件许可写进同一句）。该句自足，不引用未落地批次（C1）的白盒词表。
4. **A4 —— decision prompt 加 F1~F6 归因格（判红归因）**
   - `phase_attribution_section("test-execution")` 在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前增一段：**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）——字面序 F1 → F2 → F3 → F5 → F4 → F6（**F5 排在 F4 之前**）；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。
   - 既有三根因与 9 条 needle 逐字不动；新增文本不含其它相位零注入断言的 leak 三串。
5. **A5 —— spec 陈旧数字 + 缺省对齐 + 边界表对齐（契约修订）**
   - `desktop-test-execution`：rust 档阈值数字 90/85/90 → **85/75/80**；`desktop-mutation-testing`：阈值数字 80/70 → **60/60**，逐 suite 判定 scenario 换成一组「一过一不过」的数（52 / 68 ⇒ desktop 未达标）。**改 spec，不改 `.dev-team/config.json`**（降阈值有意图，且 3 天后 `3350dea7f10f` 才把覆盖采集面收窄）。
   - `crates/infra/checks/src/testexec/mod.rs` 的 `suite_thresholds` 末档兜底 80/70/75 → **70/60/65**（对齐 `core/config` 默认）。
   - 三份桌面边界表对齐：`bool` 行标三态（`None（缺省未传）`）、`number` 行补 `NaN` / `±Infinity` / `-0`，三表同口径。

**明确不做**：不改 `.dev-team/config.json` 的阈值；不动 `.dev-team/todo.md` 的快照行；不拆 T15、不做 C1（实现结构测绘）与 B1 / B2 / D 档；不写协议文件（`.i.*`）；不新增元素 / 边。

## 能力

既有能力**全部为修改**，无新增能力（五个能力在 `openspec/specs/` 均有同名既有能力）：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-phase-prompts` | 修改 | A1 `预期` 列（planner / evaluator T8-U4 / generator / evaluator G3 + 四列→五列）；A2 T3 / T10 协议类型形态 + 同形同序 + 读协议授权扩到 T10；A3 诚实红灯 + 白盒补用例；A5-d 三份桌面边界表对齐 |
| `desktop-change-orchestration` | 修改 | A4 decision prompt 的 `test-execution` 归因段增 F1~F6 一格（F5 先于 F4），既有三根因与 9 条 needle 逐字保留 |
| `desktop-test-execution` | 修改 | A5-a rust 档阈值数字改现行值 lines 85 / branches 75 / functions 80（与 `.dev-team/config.json` 一致） |
| `desktop-mutation-testing` | 修改 | A5-b 阈值数字改 desktop 60 / src-tauri 60；逐 suite 判定 scenario 换成 52 / 68 一组数 |
| `desktop-checks-domain` | 修改 | A5-c `suite_thresholds` 末档兜底与 `core/config` 默认阈值同值（70 / 60 / 65） |

不受影响（零改动，不列 delta）：`desktop-workspace-config`（默认阈值 70/60/65 与 `config.schema.json` 镜像不动，`.dev-team/config.json` 零 diff）、`desktop-archi-*`（协议面零改动）、`desktop-agent-execution`。

## 变更范围

**架构盘点（先于本段执行）**：explore 的代码锚点经 `archi_resolve` 一次取归属与一跳 —— 目录锚点 5 个（`crates/core/workflow/src/prompts`、`crates/core/orchestration/src/protocol`、`crates/infra/checks/src/testexec`、`crates/core/config/src`、`skills/js-unit-test`）、文件锚点 6 个（`protocol/prompt.rs`、`testexec/mod.rs`、三份 spec、`skills/js-unit-test/references/edge-cases.md`）。归属读数：`prompts` 目录在 `Backend.Core.Workflow`（package）内、`protocol/` 恰为 `Backend.Core.Orchestration.Protocol`（module）、`testexec/` 在 `Backend.Infra.ChecksRuntime`（package）内、`core/config/src` 在 `Backend.Core.Config`（package）内；三份 `openspec/specs/**.md` 属 `exclude`（`openspec/**`，无模块落点）；**唯一无归属锚点 `skills/js-unit-test/references/edge-cases.md`（`coverage.unowned = 1`、`element = null`）记入风险，本相位不为其新建元素**。三个命中模块各取一跳邻域后**无新增 / 改动边的需要**。

**拓扑零改动**：本变更不新建元素、不新增 / 改动边、不改 `kind`；写面不落 `archi_element` / `archi_relation`（模型声明文件逐字不动）。`archi_check` 当前 `status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 全空；存量 `undeclaredDependency` 27（聚合）/ `protocolUnlinked` 22 与 suppressed 清单在案，不顺手补；`artifacts` 的 `unformatted` 24 / `orphaned` 4 是协议面存量读数，归下游契约相位，本相位不处理）。**文档初稿：无（无新建元素）**。

**规格文本面**：A5-a / A5-b 只改 `openspec/specs/` 的 spec 文本（`openspec/**` 不属任何模块，无 graph / doc / api 落点）。

### 涉及模块

（下表三个 FQN 是本提案涉及的模块全集；各能力 `spec.md` 的 `## Module Contract` 表列出的落点均归属这三个模块之一 —— `desktop-phase-prompts` 的 `crates/core/workflow/src/**` 归 `Backend.Core.Workflow`，`desktop-change-orchestration` 的 `crates/core/orchestration/src/protocol/**` 归 `Backend.Core.Orchestration.Protocol`，`desktop-checks-domain` 的 `crates/infra/checks/src/testexec/**` 归 `Backend.Infra.ChecksRuntime`；`desktop-test-execution` / `desktop-mutation-testing` 的 delta 是纯 spec 文本，无代码模块。模块集合与本节一致。）

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Workflow` | 修改：四份测试相位角色 md（`test-design-planner` / `test-design-evaluator` / `test-gen-generator` / `test-gen-evaluator`）的用例表列名、T3 / T10 判据与授权句、generator 的 `## Rules`、三份边界表；语料守卫随动 | `./packages/desktop/src-tauri/crates/core/workflow/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Workflow.md` 在案，本相位不更新） | 无接口面键变化（提示词文本面随动，非出线 DTO）；接口面留白 / 无可用契约，本相位不写 `.i.*` |
| `Backend.Core.Orchestration.Protocol` | 修改：`prompt.rs` 的 `phase_attribution_section("test-execution")` 归因段增 F1~F6；`prompt_test.rs` 语料 needle 随动 | `./packages/desktop/src-tauri/crates/core/orchestration/src/protocol/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边 | 无（既有 `Protocol.md` 在案） | 无接口面键变化（`decision_prompt` 签名与出参零变化，仅正文文本随动）；接口面留白 / 无可用契约，本相位不写 `.i.*` |
| `Backend.Infra.ChecksRuntime` | 修改：`testexec/mod.rs` 的 `suite_thresholds` 末档兜底字面量 80/70/75 → 70/60/65（A5-c，explore 标「可选」） | `./packages/desktop/src-tauri/crates/infra/checks/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边 | 无（既有 `ChecksRuntime.md` 在案） | 无接口面键变化（内部兜底字面量，不出线）；接口面留白 / 无可用契约，本相位不写 `.i.*` |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Config` | 默认阈值（coverage 70/60/65、mutation 60）与 `KNOWN_KEYS` 是 A5 对齐的权威源；本变更 MUST NOT 改 config 实现、默认值、`config.schema.json` 镜像，也 MUST NOT 改 `.dev-team/config.json` 的现行阈值（85/75/80、60/60 —— 降阈值有意图） |
| `Backend.Core.Checks` | 纯层判定（`coverage_meets_thresholds` / 汇总布尔归并 / 报告语义）零改动 —— A5 只改 spec 文本与 infra 侧兜底字面量 |

## 验收标准

- **AC-1 `预期` 列（A1）**：`test-design-planner.md` 的 `#### 用例` 表列定义为五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`，并含「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推」；`test-design-evaluator.md` 的 T8-U4 判据列名同为五列；`test-gen-generator.md` 按五列解析且「断言以 `预期` 列为准」；`test-gen-evaluator.md` 的逐表对照含 `预期`、G3 含「断言覆盖 `预期` 列」；四份 md 内「四列」字样零命中。
- **AC-2 边界从协议类型形态取（A2）**：`test-design-evaluator.md` 的 T3 判断依据含六形态清单（`Option<bool>` / `x?: boolean` 三态；`bool` / `x: boolean` 两态且 MUST NOT 要求「缺省未传」；`Option<T>` null 态；enum 变体每值 + 非法值；`Vec<T>` / `T[]` 空 / 单 / 多；`Result<T, E>` 或抛错签名至少一条异常用例）+「每个非法条件独立成例」+「负向路径…零副作用（零写盘、零计数、零广播）」；T10 判断依据含「协议文件原文的类型形态」与**与 T3 同形同序**的六形态清单，且四条既有字面（「协议的每个 `trait Ops` 方法 / `export declare` 与类型声明」「在 `#### 待测功能` 里有条目」「在 `#### 用例` 里有用例」「判据取引擎的接口面读数」）与 `| T10 | 契约面覆盖 |` 整串逐字在场；evaluator 的输入段授权句与过程 3 把读协议文件的授权写成「T10 类型形态 + T14」（T11 仍只核存在性与明示的目标声明）。
- **AC-3 诚实红灯与白盒补用例（A3）**：`test-gen-generator.md` 的 `## Rules` 含「不得为了让测试通过而修改断言迁就实现 —— 预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突」；「只生成 test-design `用例` 表列出的用例」一条含 `design.md` 无 `## 实现结构测绘` 节时可读源码补白盒用例（按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）、describe 标题带 `[白盒]`、仍 MUST NOT 按源码公开导出另立用例），`白盒词表` 零命中、`## 间接覆盖` 禁令逐字保留（同文件过程 3 的「`用例` 表之外的用例」绝对禁令同批收紧为「MUST NOT 按源码公开导出枚举另立用例」，零残留）；`desktop-phase-prompts` 的 MODIFIED 段与 ADDED 段同一口径——白盒补用例的条件许可写在 MODIFIED 段（原「MUST NOT 按源码公开导出枚举或新增用例」改为「MUST NOT 按源码公开导出枚举另立用例」），ADDED 段只承载诚实红灯，无「MUST NOT 新增用例」的绝对禁令与白盒补用例相抵。
- **AC-4 决策 prompt F1~F6（A4）**：`phase_attribution_section("test-execution")` 在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前含 F1~F6 归因序——**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6），字面序 F1 → F2 → F3 → F5 → F4 → F6（**F5 排在 F4 之前**）；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；`MUST NOT 改断言迁就实现`；既有 9 条 needle 与 `MUST NOT 擅自动范围外的代码` 逐字仍在；`## 覆盖率不足的归因框架` 仍恰一处；其它相位的零注入断言零改动（新增文本不含 `用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`）。
- **AC-5 阈值数字对齐（A5-a / A5-b）**：`desktop-test-execution` 的 rust 档阈值数字为 lines 85 / branches 75 / functions 80；`desktop-mutation-testing` 的阈值数字为 desktop 60 / src-tauri 60，逐 suite 判定 scenario 为得分 52 / 68 ⇒ fail（desktop 未达标）；两份 spec 的阈值数字与 `.dev-team/config.json` 逐值一致；`.dev-team/config.json` 零 diff。
- **AC-6 缺省档对齐（A5-c）**：`crates/infra/checks/src/testexec/mod.rs` 的 `suite_thresholds` 末档兜底为 `(70.0, 60.0, 65.0)`（与 `core/config` 默认阈值同值）；四档定位顺序与签名零改动；旧字面量 80/70/75 零残留。
- **AC-7 边界表对齐（A5-d，桌面三份）**：`test-design-planner.md` / `test-design-evaluator.md` / `test-gen-generator.md` 的边界表 `bool` 行标三态（`None（缺省未传）`）、`number` 行含 `NaN` / `±Infinity` / `-0`，三表同口径（边界值集合与「最少用例数」列逐行一致）。
- **AC-8 守卫成本**：**0 条 Rust 既有断言必改** —— `cargo test -p workflow -p orchestration`（A1–A4 的 prompt 面 + `phase_table_test` + `prompt_test`）全绿零 diff；若做 A5-c 则 `cargo test -p checks -p checks-runtime -p config` 同绿。同批建议新增的 needle（explore §7：`协议文件原文的类型形态`、T3 扩写三串、`测试代码自身`、五列列名、诚实红灯句）为**可选**。
- **AC-9 架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更，本相位不写 `.i.*`）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动；静态分析 `pnpm run -C ./packages/desktop check` 干净。

## 风险

- **`skills/js-unit-test/references/edge-cases.md` 无归属（explore §A5-d 的第 4 份表）**：`archi_resolve` 该文件 `element = null`、`coverage.unowned = 1`；`openspec/specs/` 无对应 capability（该 skill 是独立 skill 资产，desktop 包零引用）。架构模型是六文件 / 两包根（`repo-archi-model` 的「恰六个 `NN-<域>.toml`」不变量），本相位不为它新建元素 / 新 capability ⇒ **A5-d 只落桌面三表**；skill 表（`number` 缺 `-0`、`boolean` 缺「缺省未传」）是否同批做文本对齐、是否单开 capability，交 design 相位 / 用户裁定。
- **A3 的「白盒补用例」句以缺 `## 实现结构测绘` 节为前置条件**（C1 未落地 ⇒ 条件当前恒真，C1 落地后该条件自动收紧）：该句自足、不引用 C1 的白盒词表（`白盒词表` 零命中），`## 间接覆盖` 的内部文件禁令不因此松动；本变更不实现 C1（实现结构测绘）。
- **A2 的成对约束**：T3 / T10 的类型形态清单必须同形同序，只改一处会让设计面与核对面分叉（evaluator 会按另一组形态核）。建议同批加同源字面守卫（先例 `OWNERSHIP_CRITERIA`，`phase_table_test.rs:4696`）。
- **A4 的零泄漏约束**：`prompt_test.rs` 其它相位零注入断言的 leak 串是 `用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`，新增文本 MUST NOT 含这三串（explore 已核）；同时既有 9 条 needle 与 `MUST NOT 擅自动范围外的代码` 必须逐字保在（新增段插在其前）。
- **A1 改列名后的判据面后果**：`test-design-evaluator` 的 T8-U4 会拒收旧四列格式的 `test-design.md`（历史 change 的归档产物不在射程，归档不改；重跑测试设计才会 fail）。「四列」字样另住在 `desktop-change-state-store`（`RunNodeRecord` 四列，无关，MUST NOT 连带改）；本能力内只在三处。
- **A5 的阈值面**：`.dev-team/config.json` 的 85/75/80 与 60/60 是有意降阈值后的现行值；本变更改 spec 与兜底字面量、**不改 config**，故门禁读数零变化（判定读 config）。
- **A5-c 的兜底不可达**：`suites` 来自 config、正常非空 ⇒ `suite_thresholds` 末档兜底在生产路径不可达，也无单测依赖；explore 标其为「可选」。若 design 相位判定不值得付一处代码改动，可裁掉 AC-6 —— 裁掉则 `desktop-checks-domain` 的 delta 与 `Backend.Infra.ChecksRuntime` 的涉及模块行同步撤。
- **A5-d 的「同口径」边界**：三份 md 的表名各不相同（`Parameter Type → Edge Case Systematic Mapping` / `参数类型边界映射参考` / `参数类型 → 边界用例映射`），同口径指**行文一致**、表名不改；desktop 侧现有 `int / number` 与 `float` 两行并存，`NaN` / `±Infinity` / `-0` 是补进 `number` 行还是并两行，待 design 相位定。
- **本相位架构写面**：拓扑零改动（无新元素 / 无新边 / 无 `kind` 变更）⇒ 不落 `archi_element` / `archi_relation`、无文档初稿；三个模块的存量欠账（`undeclaredDependency` 27 / `protocolUnlinked` 22 与 suppressed 清单）属存量债，MUST NOT 在此补写；`Backend.Infra.ChecksRuntime` 的 `api` 面只有类型（`ops` 为空）等存量形态不在本相位处置。
- **版本与守卫**：`packages/desktop/package.json` patch +1（AGENT.md 版本纪律）；同批新增 needle 属可选 —— 不写则回退面只靠人工评审。
