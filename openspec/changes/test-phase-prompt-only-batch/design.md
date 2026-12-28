# 设计: test-phase-prompt-only-batch

> **输入**：`proposal.md`（A1–A5 / 3 个涉及模块 / 2 个禁止修改模块 / AC-1…AC-9）、5 份能力 delta spec（`desktop-phase-prompts` / `desktop-change-orchestration` / `desktop-test-execution` / `desktop-mutation-testing` / `desktop-checks-domain`）与 `explore.md`（§1 改动总表 / §7 可选守卫 / §9 决策记录）。
> **本相位落盘范围**：只产出本 `design.md` 与 `tasks.md`。**拓扑零改动**：不调 `archi_element` / `archi_relation`，模型声明（`.dev-team/architecture/graph/model/*.toml`）逐字不动（零新元素 / 零新边 / 零 `kind` 变更）；**契约资产零改动**：不写 `.i.*`、不更新模块文档（既有 `Workflow.md` / `Protocol.md` / `ChecksRuntime.md` 在案且不描述提示词的列定义 / 归因段——已核零命中）；**接口面处置**：三个涉及模块均记 **接口面留白 / 无可用契约**（见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。
> **改动性质**：全批为文本与判据口径面——4 份 prompt md + 3 份 `openspec/specs` 语料 + 1 段 Rust 提示词字面量 + 1 行 Rust 兜底字面量 + `package.json` 版本号；**0 条 Rust 既有断言必改**（AC-8）。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 3 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 读数，**无重分组**）：`Backend.Core.Workflow`（`./packages/desktop/src-tauri/crates/core/workflow/`，入口 `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`）/ `Backend.Core.Orchestration.Protocol`（`./packages/desktop/src-tauri/crates/core/orchestration/src/protocol/`，入口 `packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.rs`）/ `Backend.Infra.ChecksRuntime`（`./packages/desktop/src-tauri/crates/infra/checks/`，入口 `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`）。proposal 的 `预期 path` 与模型声明值逐字一致。 |
| `### 禁止修改模块` 2 组 | 按 `archi_detail` 覆盖翻成文件（见 `### 禁止修改文件`）：`Backend.Core.Config`（5 文件）/ `Backend.Core.Checks`（61 文件）。均不进变更清单，本变更对两者零改动。 |
| 模型声明（`.dev-team/architecture/graph/model/*.toml`） | **零改动**（零新元素 / 零新边 / 零 `kind` 变更 / 零 `api` 补写）；起点 `archi_check`：`status = warnings` / `passed = true`（`errors` / `apiErrors` / `structuralErrors` 空；存量 `undeclaredDependency` 27 / `protocolUnlinked` 22 / `artifacts.unformatted` 24 / `orphaned` 4 属存量读数，MUST NOT 顺手补）；落位后预期同读数（本变更不新增 / 不删除任何判据输入）。 |
| 契约资产（本次 change） | **零改动**：3 份既有协议文件（`crates/core/workflow/src/lib.i.rs` / `crates/core/orchestration/src/protocol/mod.i.rs` / `crates/infra/checks/src/lib.i.rs`）在盘、零改动；3 份既有模块文档在盘、零改动；不写新 `.i.*`。逐模块见 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`。 |
| 接口面状态（留白 / 无可用契约） | 3 个涉及模块**均记接口面留白 / 无可用契约**：「公共函数 / API」与「类型定义」两表零新增 / 零修改条目（改动全在模块内部：`suite_thresholds` 与 `phase_attribution_section` 均为私有函数；4 份 prompt md 是 `include_str!` 内嵌文本），既有协议文件无条目需要对齐。 |
| 规格文本面 | 实现相位改 `openspec/specs/` 三份语料（`desktop-phase-prompts` 三处四列→五列；`desktop-test-execution` 一处旧阈值数字；`desktop-mutation-testing` 阈值句 + scenario 一组数）；5 份能力 delta spec 已在 change 目录定稿，全量合并归归档 `spec_sync_prompt`（幂等，D-8）。`openspec/**` 不属任何模块（`archi_resolve` excluded = `openspec/**`），入 `### 无归属`。 |
| 数据面 / 配置 | 零配置键 / 默认值变化：`crates/core/config/config.schema.json` 镜像与 `.dev-team/config.json` 逐字不动（`Backend.Core.Config` 禁止修改；AC-5）；`.dev-team/todo.md` 零改动（proposal 明确不做）。 |
| 版本纪律 | `packages/desktop/package.json` `version` `0.8.21` → `0.8.22`（master 同步后基线 `0.8.21`；patch +1，实现相位）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行（`0.1.0`）不随动。 |
| 术语 / 文案影响面普查 | 在 3 个涉及模块覆盖范围内 grep 旧术语 / 旧口径（`四列`、旧四列列串、`lines 90` / `branches 85` / `functions 90`、`desktop 80` / `src-tauri 70`、`公开导出补用例`、`用例` 表之外的用例）：命中面恰为本次入清单的 4 份 prompt md（`四份 md 内「四列」零命中`——现已是事实）与 3 份 `openspec/specs` 语料。**零假阳性核销**：`phase_table_test.rs:5239` 的「五列七行」指 `design.md` 分组映射表（另一张表，不随动）；`infra/checks/src/mutation/mod_test.rs:1255` 的「多 suite 多阈值（80 / 70）」是夹具 `TWO_RUST_CONFIG` 的自持阈值（非 config 默认，不随动）；`infra/checks/src/testexec/mod_test.rs:859` 的 `functions 90.3% < 95%` 是反馈文案夹具（不随动）；`desktop-change-state-store` spec 的「四列」是 `RunNodeRecord` 四列（无关，MUST NOT 连带改）。`skills/js-unit-test/references/edge-cases.md` 无归属（见 Q-1），不入清单。 |
| 守卫成本 | **0 条 Rust 既有断言必改**（AC-8）：`.rs` 对 `测试对象` / `路径类型` / `测试条件` / `迭代类型` 四串零命中；T10 四条既有 needle 在新 T10 行内仍全是子串且 `\| T10 \| 契约面覆盖 \|` 整串在；`prompt_test.rs` 的 9 条归因 needle 与 `MUST NOT 擅自动范围外的代码` 逐字保留（新增段插在其前）；新增文本不含其它相位零注入断言的 leak 三串。可选新增 needle（explore §7）是**新增**断言，归测试相位（D-9）。 |
| 生成物与写盘 | 无生成物（提示词 md 是 `include_str!` 内嵌的编译期静态装配源，非生成物）；零写盘面改动。 |

### 契约资产与接口面处置（接口面留白 / 无可用契约）

**结论**：3 个涉及模块的「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**——本变更三处代码改动全在模块内部（`suite_thresholds` 私有函数的一行字面量、`phase_attribution_section` 私有函数的一段 `&'static str` 字面量、4 份 `include_str!` 内嵌 md 文本），对外导出名 / 签名 / 类型形状逐字不变 ⇒ 3 组均记 **接口面留白 / 无可用契约**，本变更**不写 `.i.*`**、不改既有协议文件与模块文档。

**原因**：

1. 无新增 / 修改的对外条目：无 op 增删、无类型形状 / 字段变化、无 relation 变化；`decision_prompt` 签名与出参零变化，`suite_thresholds` 签名 / 返回类型 / 四档定位顺序零变化。
2. 既有模块文档（`Workflow.md` / `Protocol.md` / `ChecksRuntime.md`）不描述提示词列定义、归因段或兜底字面量（已核 `用例` / `四列` 零命中），无陈旧口径需随动 ⇒ 零改动。
3. 协议文件是手写真相；本变更无对外面变化 ⇒ 协议文件零改动、`archi_contract(action = "format")` 无新增面可刷（`unformatted` / `orphaned` 存量读数归下游契约相位，本 change 不处理）。
4. T14 一致性核对对本变更**无新增 / 修改条目可对**（两表零条目，降级路径成立）。

| 模块 FQN | 协议文件（在盘） | 接口面处置 | 原因 |
|---|---|---|---|
| `Backend.Core.Workflow` | `packages/desktop/src-tauri/crates/core/workflow/src/lib.i.rs`（9 op / 77 具名类型） | **接口面留白 / 无可用契约** | 提示词文本面随动，非出线 DTO / op；协议文件零改动 |
| `Backend.Core.Orchestration.Protocol` | `packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.i.rs`（7 op / 4 具名类型） | **接口面留白 / 无可用契约** | `decision_prompt` 签名与出参零变化，仅正文文本随动；协议文件零改动 |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型） | **接口面留白 / 无可用契约** | 内部兜底字面量，不出线；协议文件零改动 |

### 决策留痕（本相位裁定）

| # | 议题 | 裁定 |
|---|---|---|
| **D-1** | A5-c（proposal 标「可选」）：`suite_thresholds` 末档兜底是否值得付一处代码改动 | **保留 AC-6（不裁）**：`suite_thresholds` 是私有函数的一行字面量，零导出 / 零签名 / 零四档顺序变化，无单测依赖兜底（兜底在生产路径不可达：`suites` 来自 config 且正常非空），改后与 `core/config` 的 `COVERAGE_LINES_DEFAULT` 70 / `COVERAGE_BRANCHES_DEFAULT` 60 / `COVERAGE_FUNCTIONS_DEFAULT` 65 同值，消除「两套缺省」；`checks::CoverageThresholds` 无 `Default` 实现 ⇒ 写字面量、不新增 `Default`。若用户要最小化代码改动，可裁 AC-6，同步撤 `desktop-checks-domain` delta 与 `Backend.Infra.ChecksRuntime` 的涉及模块行（见 Q-2）。 |
| **D-2** | A5-d 数值行：desktop 三表现有 `int / number` 与 `float` 两行并存，`NaN` / `±Infinity` / `-0` 补进哪行 | **并两行为一行**：把 `NaN` / `±Infinity` / `-0` 补进既有 `int / number` 行（边界值 `0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined`，最少用例数 `7 edge + 1 normal`），**删除独立 `float` 行**。理由：补全后 `float` 行（`0.0, -0.0, NaN, Inf, None`，`5 edge + 1 normal`）成为新行的子集重复，同表保留两行会口径分叉；delta 的「逐字保留」行仅点名 `str` / `list` / `dict` / `Optional[T]` / `Enum`（`float` 不在其列）；既有 `0` / `-1` / `MAX_INT` / `None` 边界保留（delta 明示）。 |
| **D-3** | A5-d `bool` 行三态逐字 | 三份 md 逐字同改 `\| bool \| True, False, None（缺省未传） \| 3 \|`（最少用例数 3 不变）。 |
| **D-4** | A2 的 T3 / T10 六形态清单同形同序（proposal 风险的成对约束） | 两行按同一形状与同一次序排布：`Option<bool>` / `x?: boolean` → `bool` / `x: boolean` → `Option<T>` → enum / 枚举变体 → `Vec<T>` / `T[]` → `Result<T, E>` / 抛错签名；T3 用「形态 → 边界」句式 + 两格（每个非法条件独立成例 / 负向零副作用），T10 用顿号列举的同一组形态与次序（措辞按 delta 定稿逐字落）；**任何一侧改动 MUST 同批随动另一侧**。是否加同源字面守卫（先例 `OWNERSHIP_CRITERIA`）归测试相位。 |
| **D-5** | A4 归因段的落定文本（explore §5 的 snippet 首括号误带「F4 测试期望笔误」） | 按 AC-4 / delta 的归因序落定：首括号只写「（F1 编译 → F2 夹具 / 前置 → F3 时序）」，F4 只在「再疑**测试期望笔误**（F4）」出现——保证字面序 F1 → F2 → F3 → **F5** → **F4** → F6（F5 先于 F4）；插入点在 ③ 的止损句 `…或先经 \`ask_user_question\` 征询用户。` 之后、`MUST NOT 擅自动范围外的代码。` 之前，沿既有 `\n\` 续行风格写在同一字符串字面量内；不新增段题（`## 覆盖率不足的归因框架` 仍恰一处）；新增文本不含 leak 三串。 |
| **D-6** | A3 与未落地批次 C1 的解耦；过程 3 与 `## Rules` 同口径 | 白盒补用例句以「`design.md` 无 `## 实现结构测绘` 节」为前置条件（C1 未落地 ⇒ 条件当前恒真，C1 落地后自动收紧），**不引用 C1 的白盒词表**（`白盒词表` 字样零命中）；同文件过程 3 的「MUST NOT 按源码公开导出枚举或新增 `用例` 表之外的用例」同批收紧为「MUST NOT 按源码公开导出枚举另立用例」（该绝对禁令零残留）；`## 间接覆盖` 表的内部文件禁令逐字保留；诚实红灯 bullet 置于「只生成 test-design …」条相邻。 |
| **D-7** | A1 改列名后的判据面后果；不拆 T15 | `test-design-evaluator` 的 T8-U4 改五列后，**旧四列格式**的 `test-design.md` 会被拒收——只在重跑测试设计时发生（历史 change 的归档产物不在射程，MUST NOT 回头改）。「四列」字样另住在 `desktop-change-state-store`（`RunNodeRecord` 四列，无关），MUST NOT 连带改；本能力内只在 `desktop-phase-prompts` 语料三处。**不拆 T15**：T 项数 `T1–T14`、total 73 等守卫逐字不动（A2 的扩写全部并入既有 T3 / T10 行）。 |
| **D-8** | `openspec/specs/` 的改法：delta 已定稿，语料还要改多少 | 实现相位只改三份语料的**陈旧数字 / 列数行**（`desktop-phase-prompts` 三处四列→五列；`desktop-test-execution` 行 300 阈值；`desktop-mutation-testing` 行 79 + 行 88-89）；5 份能力的 delta（ADDED / MODIFIED / REMOVED）已在 `openspec/changes/test-phase-prompt-only-batch/specs/**` 定稿，全量合并进主基线归归档 `spec_sync_prompt`（幂等），实现相位 MUST NOT 手抄 delta 正文。 |
| **D-9** | explore §7 的「可选新增 needle」是否列入本清单 | **不列入**：它们是**新增断言**（`协议文件原文的类型形态`、T3 扩写三串、`测试代码自身`、五列列名、诚实红灯句），非既有断言的机械随动；AC-8 明标可选。归 test-design / test-gen 相位按需承接；本清单 0 条既有断言必改、不列新增用例。 |
| **D-10** | A5-d「三表同口径」的边界 | 三份 md 的表名各异（`Parameter Type → Edge Case Systematic Mapping` / `参数类型边界映射参考` / `参数类型 → 边界用例映射`）**不改**；「同口径」= 同名类型行的边界值集合与「最少用例数」列逐字一致（三表现状逐行 md5 相同）；三表表末的嵌套泛型附注（`> 对嵌套泛型…`）逐字保留。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 `预期` 列（A1） | C1（4 份 md 的行级改动：planner / evaluator T8-U4 / generator / evaluator 逐表对照 + G3）+ C4（`desktop-phase-prompts` 语料三处四列→五列）；「四份 md 内四列零命中」基线已核过 |
| AC-2 边界取协议类型形态（A2） | C1（T3 / T10 整行替换 + 输入段授权句 + 过程 3）；同形同序见 D-4；T10 四条既有 needle 与 `\| T10 \| 契约面覆盖 \|` 保留（`phase_table_test.rs` 零改动） |
| AC-3 诚实红灯与白盒补用例（A3） | C1（generator `## Rules` 增 1 条 + 松 1 条 + 过程 3 收紧）；delta 的 MODIFIED 段与 ADDED 段同口径（`desktop-phase-prompts/spec.md` delta 已定稿，D-8） |
| AC-4 决策 prompt F1–F6（A4） | C2（`prompt.rs` 插入段，D-5）；`prompt_test.rs` 9 条 needle 与其它相位零注入断言零改动 |
| AC-5 阈值数字对齐（A5-a / A5-b） | C4（`desktop-test-execution` 行 300；`desktop-mutation-testing` 行 79 / 88-89）；`.dev-team/config.json` 零 diff（`### 无归属`） |
| AC-6 缺省档对齐（A5-c） | C3（`crates/infra/checks/src/testexec/mod.rs` 行 632，D-1） |
| AC-7 边界表对齐（A5-d，桌面三份） | C1（三份 md 边界表，D-2 / D-3 / D-10）；skill 表见 Q-1 |
| AC-8 守卫成本 | 既有断言零改动（各模块「既有守卫」说明）；`### 依赖` 登记既有守卫命令（执行归测试相位 / 桌面端门禁）；`tasks.md` 阶段 0 基线 + 阶段 8 收口对账 |
| AC-9 架构与版本纪律 | C5（`package.json` patch +1）；拓扑 / 契约资产零改动（对齐说明）；`pnpm run -C ./packages/desktop check` 干净 |

## 架构组件 (Architecture Components)

### C1 · 测试设计与测试生成提示词（`crates/core/workflow/src/prompts/{test-design-planner,test-design-evaluator,test-gen-generator,test-gen-evaluator}.md`）

- **职责**：A1（`#### 用例` 表五列 + `预期` 真值来源句 + 判据面随列名随动）、A2（T3 / T10 边界取协议类型形态，同形同序 + evaluator 读协议授权扩到 T10 类型形态 + T14）、A3（`test-gen-generator` 诚实红灯 + 白盒补用例 + 过程 3 收紧）、A5-d（三份边界表 `bool` 三态 / `number` 行补 `NaN` · `±Infinity` · `-0`，三表同口径）。
- **文件**：`test-design-planner.md`（行 39；边界表行 62-75）、`test-design-evaluator.md`（行 12 / 19 / 44 T3 / 51 T10 / 66 T8-U4；边界表行 76-87）、`test-gen-generator.md`（行 13 / 14 / 25 / 38 `## Rules`；边界表行 47-59）、`test-gen-evaluator.md`（行 22 / 49 G3）。
- **改后文本（A2 两行，逐字落）**：
  - T3：`| T3 | \`单元测试\`充分覆盖\`异常\`和\`边界\` | 每个测试对象至少有一个异常用例；每个参数按数据类型选择边界用例——有协议文件时，边界取**协议类型形态**：\`Option<bool>\` / \`x?: boolean\` → 三态（显式开 / 显式关 / 缺省未传），\`bool\` / \`x: boolean\` → 两态（MUST NOT 要求「缺省未传」），\`Option<T>\` → 补 null 态，\`enum\` 变体 / 字面量 union → 每枚举值 + 非法值，\`Vec<T>\` / \`T[]\` → 空 / 单 / 多，返回 \`Result<T, E>\` 或抛错签名 → 至少一条异常用例；无协议或无该形态，按下方「参数类型边界映射参考」兜底。**每个非法条件独立成例**（一条用例不得并列两个及以上独立非法条件）；**负向路径**（拒绝 / 无变更 / 空输入）显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象） |`
  - T10：`| T10 | 契约面覆盖 | 有契约面时，协议的每个 \`trait Ops\` 方法 / \`export declare\` 与类型声明都在 \`#### 待测功能\` 里有条目、在 \`#### 用例\` 里有用例；协议文件原文的类型形态亦各自有边界行——\`Option<bool>\` / \`x?: boolean\` 三态（显式开 / 显式关 / 缺省未传）、\`bool\` / \`x: boolean\` 两态、\`Option<T>\` 可空 null 态、枚举变体每值 + 非法值、\`Vec<T>\` / \`T[]\` 空 / 单 / 多、\`Result<T, E>\` 或抛错签名至少一条异常用例（判据取引擎的接口面读数 + 协议文件原文的类型形态，证据给条目与用例行） |`
  - 输入段授权句（行 12）：`…并读取协议文件用于 T10 类型形态与 T14 一致性核对（read / glob，只读；T11 只核存在性与明示的目标声明，T10 核协议类型形态在 \`#### 用例\` 表有对应边界行，T14 核 \`design.md\` 公共 API / 类型变更与协议文件是否一致）。`
  - 过程 3（行 19）：`3. 按 T11 核对契约资产落盘情况与模型声明目标状态（读 design.md 变更清单）；按 T10 / T14 读取协议文件，核对 \`design.md\` 的公共 API / 类型变更是否与之一致，并核 T10 的类型形态边界行。`
- **改后文本（A1 / A3 关键句，逐字落）**：
  - planner 行 39：列串换 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`；「至少被一行覆盖。」之后增「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推。」；「用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述。」逐字保留。
  - generator 行 13 列串同换五列；行 25 句尾增「，断言以 `预期` 列为准」。
  - evaluator 行 22 逐行检查串改 `测试对象` / `路径类型` / `测试条件` / `预期`；行 49 G3 增「、断言覆盖 `预期` 列」。
  - generator `## Rules` 新增 bullet：`- 不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 \`用例\` 表的 \`预期\` 列写断言并保持红灯，在报告中点名冲突。`
  - generator 行 38 松一档：`- 只生成 test-design \`用例\` 表列出的用例；\`design.md\` 无 \`## 实现结构测绘\` 节时，可读源码按白盒维度（见 \`test-design-evaluator\` 的 T3 类型形态）自行补白盒用例，describe 标题带 \`[白盒]\`，仍 MUST NOT 按源码公开导出另立用例。\`## 间接覆盖\` 表列出的内部文件不生成测试文件。`
  - generator 行 14：`MUST NOT 按源码公开导出枚举或新增 \`用例\` 表之外的用例` → `MUST NOT 按源码公开导出枚举另立用例`。
- **边界表行（三份 md 逐字同改，D-2 / D-3）**：
  - `| bool | True, False, None（缺省未传） | 3 |`
  - `| int / number | 0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined | 7 edge + 1 normal |`
  - 删 `| float | 0.0, -0.0, NaN, Inf, None | 5 edge + 1 normal |`；其余行（`str` / `list` / `dict` / `Optional[T]` / `Enum`）逐字保留。
- **既有守卫（0 必改）**：`crates/core/workflow/src/write/phase_table_test.rs`（T10 四条 needle + `| T10 | 契约面覆盖 |` 仍在；`T1–T14` 口径不动；边界表 / 列名字串在 `.rs` 零命中）；无新增断言（D-9）。
- **依赖**：无代码依赖——4 份 md 经 `write/phase_table.rs` 的 `include_str!` 编译期内嵌（装配式零变化）；读取面是 `phase_table_test.rs` 的语料守卫。
- **技术**：Markdown 文本；Rust 零改动。

### C2 · 决策 prompt 归因段（`crates/core/orchestration/src/protocol/prompt.rs`）

- **职责**：A4 —— `phase_attribution_section("test-execution")` 在 ③ 的止损句之后、`MUST NOT 擅自动范围外的代码。` 之前增 F1–F6 归因段（`\n\` 续行风格，同一字符串字面量内；字面序 F1 → F2 → F3 → **F5** → **F4** → F6）。
- **改后文本（D-5，逐字落）**：
  - `**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）。`（`\n\` 换行）
  - `F5 只允许「按正确契约修产码」或 \`stop\` / \`ask_user_question\`；**MUST NOT 改断言迁就实现**。`（插在既有 `MUST NOT 擅自动范围外的代码。` 之前）
- **既有守卫（0 必改）**：`prompt_test.rs` 的 `decision_prompt归因段仅test_execution且三行俱在` 的 9 条 needle 与 `MUST NOT 擅自动范围外的代码` 逐字保留；`decision_prompt归因段其它相位零注入` 的 leak 三串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`）新增文本不含；`## 覆盖率不足的归因框架` 仍恰一处。
- **依赖**：无（`&'static str` 字面量；`decision_prompt` 签名与出参零变化）。
- **技术**：Rust 字符串字面量 + `\n\` 续行；零逻辑改动。

### C3 · 测试执行缺省阈值兜底（`crates/infra/checks/src/testexec/mod.rs`）

- **职责**：A5-c —— `suite_thresholds` 末档 `unwrap_or((80.0, 70.0, 75.0))` → `unwrap_or((70.0, 60.0, 65.0))`（行 632），与 `core/config` 的 `CoverageThresholds::default()`（70 / 60 / 65）同值。
- **不变量**：四档定位顺序（framework + root 精确 → 框架 → 首个 suite → 缺省档）、`suite_thresholds` 签名与返回类型、`coverage_meets_thresholds` 判定点（逐 suite）逐字不变；`checks::CoverageThresholds` 无 `Default` ⇒ 写字面量、不新增 `Default`（D-1）。
- **既有守卫（0 必改）**：`testexec/mod_test.rs` 无对末档兜底的断言（兜底在 `suites` 正常非空时不可达）；`detect_test.rs:84` 的 80/70/75 是 suite 夹具取值（不清）；`mutation/mod_test.rs:1255` 的 80/70 是 `TWO_RUST_CONFIG` 夹具阈值（不清）。
- **依赖**：`CoverageThresholds` 类型（`core/checks`）；语义对齐源是 `core/config` 的 `COVERAGE_LINES_DEFAULT` / `COVERAGE_BRANCHES_DEFAULT` / `COVERAGE_FUNCTIONS_DEFAULT`（只读，不 import）。
- **技术**：一行字面量；零新依赖。

### C4 · 能力语料对齐（`openspec/specs/{desktop-phase-prompts,desktop-test-execution,desktop-mutation-testing}/spec.md`）

- **职责**：A1-e / A5-a / A5-b —— 三份语料的陈旧口径改现行值（不改判定链、不改命令模板、不改 config）。
- **具体改动**：
  - `desktop-phase-prompts/spec.md`：行 392「四列解析」→「五列解析」且列串换 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`；行 408 scenario 标题「用例表四列与章节右值」→「用例表五列与章节右值」；行 411「按四列 `测试对象 | 路径类型 | 测试条件 | 迭代类型`」→「按五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`」。
  - `desktop-test-execution/spec.md`：行 300「阈值保持 lines 90 / branches 85 / functions 90」→「阈值保持 lines 85 / branches 75 / functions 80」。
  - `desktop-mutation-testing/spec.md`：行 79「desktop 80 / src-tauri 70」→「desktop 60 / src-tauri 60」；行 88-89 scenario 改「desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68」「fail（desktop 未达标）」。
- **依赖**：`.dev-team/config.json` 是数值比对权威（85/75/80 与 60/60；零改动）。
- **技术**：spec 文本编辑；delta 全量合并归归档（D-8）。

### C5 · 版本与收口（`packages/desktop/package.json`）

- **职责**：AC-9 版本纪律 —— `version` `0.8.21` → `0.8.22`（patch +1）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动。
- **依赖**：AGENT.md 版本纪律。
- **技术**：JSON 一行改动；收口 `git diff --stat` 对账。

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**；路径均为 repo 相对。`### 模块 <FQN>` 的 `入口` / `覆盖` 取 `archi_detail` 读数、`修改意图` 取单值四态；**子表不含「测试单元」列**。**契约资产**：本变更零改动（接口面留白 / 无可用契约），不入文件表。**测试文件**：0 条既有断言必改（AC-8），无测试文件进入清单（新增 needle 归测试相位，D-9）。`### 禁止修改文件` 不进清单。

### 模块 `Backend.Core.Workflow`

- **入口**：`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/workflow/`（单条）
- **修改意图**：`修改行为`（4 份提示词文本面：用例表五列与 `预期` 列、T3 / T10 协议类型形态与读协议授权、诚实红灯与白盒补用例、三份边界表对齐；公开导出 / 签名 / `include_str!` 装配式零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：提示词文本面随动，非出线 DTO / op；`lib.i.rs` 与 `Workflow.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件（4 份 md 为既有文件，随实现改）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md` | A1-a（行 39）：`#### 用例` 表列改五列 `测试对象 \| 路径类型 \| 测试条件 \| 预期 \| 迭代类型`，并在「至少被一行覆盖。」之后增句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推。」（用例条件句逐字保留）；A5-d（行 62-75 边界表）：`bool` 行 → `True, False, None（缺省未传）`；`int / number` 行 → `0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined`（`7 edge + 1 normal`）；删 `float` 行（D-2）；其余行逐字保留、表名不改 | A1 / A5-d（AC-1 / AC-7） |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md` | A1-b（行 66 T8-U4）：列名改五列（「无 `测试文件` 列」保留）；A2（行 44 T3 整行替换：六形态清单 + 兜底句 + 「每个非法条件独立成例」+ 负向零副作用；行 51 T10 整行替换：增「协议文件原文的类型形态」与同形同序清单，四条既有 needle 与 `\| T10 \| 契约面覆盖 \|` 保留；行 12 输入段授权句改「T10 类型形态与 T14 一致性核对」；行 19 过程 3 改「按 T10 / T14 读取协议文件…并核 T10 的类型形态边界行」）；A5-d（行 76-87 边界表）：同行文对齐 | A1 / A2 / A5-d（AC-1 / AC-2 / AC-7） |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-gen-generator.md` | A1-c（行 13 过程 2 列名改五列；行 25 过程 7 增「，断言以 `预期` 列为准」）；A3（`## Rules` 增诚实红灯 bullet + 行 38 松「只生成 test-design …」条为「白盒补用例 / describe 标题带 `[白盒]` / 仍 MUST NOT 按源码公开导出另立用例」+ 行 14 过程 3 的「`用例` 表之外的用例」改「另立用例」）；A5-d（行 47-59 边界表）：同行文对齐 | A1 / A3 / A5-d（AC-1 / AC-3 / AC-7） |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-gen-evaluator.md` | A1-d（行 22 过程 3 逐行检查串增 `预期`；行 49 G3 增「断言覆盖 `预期` 列」） | A1（AC-1） |

**既有守卫（0 必改，不入修改文件表）**：`crates/core/workflow/src/write/phase_table_test.rs`（T10 四条既有 needle + `| T10 | 契约面覆盖 |` 在场；`T1–T14` / `G1–G9` 口径不动）；新增 needle 归测试相位（D-9）。

### 模块 `Backend.Core.Orchestration.Protocol`

- **入口**：`packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/orchestration/src/protocol/`（单条）
- **修改意图**：`修改行为`（对外产出的决策 prompt 文本变化：`phase_attribution_section("test-execution")` 增 F1–F6 归因段；`decision_prompt` 签名与出参零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：`decision_prompt` 签名与出参零变化，仅正文文本随动；`mod.i.rs` 与 `Protocol.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/orchestration/src/protocol/prompt.rs` | A4：`phase_attribution_section("test-execution")` 在 ③ 的止损句之后、`MUST NOT 擅自动范围外的代码。` 之前（行 93-94 之间）插入 F1–F6 归因段（`\n\` 续行风格；字面序 F1 → F2 → F3 → F5 → F4 → F6，D-5）：**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**；既有三根因 / 9 条 needle / `MUST NOT 擅自动范围外的代码` 逐字不动，不新增段题 | A4（AC-4） |

**既有守卫（0 必改，不入修改文件表）**：`crates/core/orchestration/src/protocol/prompt_test.rs`（9 条归因 needle 与其它相位零注入断言零改动；新增 needle 归测试相位，D-9）。

### 模块 `Backend.Infra.ChecksRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/checks/`（单条）
- **修改意图**：`修改行为`（`suite_thresholds` 末档兜底缺省档 80/70/75 → 70/60/65，对齐 `core/config` 默认；公开签名 / 返回类型 / 四档定位 / 判定点零变化）
- **接口面**：**接口面留白 / 无可用契约**（原因：内部兜底字面量，不出线；`lib.i.rs` 与 `ChecksRuntime.md` 零改动）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/testexec/mod.rs` | A5-c：`suite_thresholds` 末档 `.unwrap_or((80.0, 70.0, 75.0))` → `.unwrap_or((70.0, 60.0, 65.0))`（行 632）；四档定位顺序、函数签名、`coverage_meets_thresholds` 判定点逐字不变；`CoverageThresholds` 不新增 `Default`（D-1） | A5-c（AC-6） |

**既有守卫（0 必改，不入修改文件表）**：`testexec/mod_test.rs` 无末档兜底断言；`detect_test.rs` / `mutation/mod_test.rs` 的 80/70/75 属夹具自持阈值（不随动）。

### 无归属

不属于任何模块分组的文件：

| 路径 | 原因 | 具体修改 / 零动作 |
|---|---|---|
| `openspec/specs/desktop-phase-prompts/spec.md` | `openspec/**` 在模型 exclude 清单（`archi_resolve` excluded = `openspec/**`，无模块落点） | A1-e：行 392「四列解析」→「五列解析」且列串换 `测试对象 \| 路径类型 \| 测试条件 \| 预期 \| 迭代类型`；行 408 scenario 标题「用例表四列与章节右值」→「用例表五列与章节右值」；行 411「按四列 `测试对象 \| 路径类型 \| 测试条件 \| 迭代类型`」→「按五列 `测试对象 \| 路径类型 \| 测试条件 \| 预期 \| 迭代类型`」（AC-1） |
| `openspec/specs/desktop-test-execution/spec.md` | 同上 | A5-a：行 300「阈值保持 lines 90 / branches 85 / functions 90」→「阈值保持 lines 85 / branches 75 / functions 80」（与 `.dev-team/config.json` 现行值逐值一致；AC-5） |
| `openspec/specs/desktop-mutation-testing/spec.md` | 同上 | A5-b：行 79「desktop 80 / src-tauri 70」→「desktop 60 / src-tauri 60」；行 88-89 scenario 改「desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68」「门禁结论 fail（desktop 未达标），反馈携未达标 suite 的 score / threshold 与报告路径清单」（AC-5） |
| `packages/desktop/package.json` | 无元素覆盖（`Desktop` 只覆盖 `packages/desktop/src/`） | 实现相位 `version` patch +1：`0.8.21` → `0.8.22`；`tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` 版本行不随动（AC-9） |
| `openspec/changes/test-phase-prompt-only-batch/**` | change 自己的文稿（`openspec/**` exclude） | 只读 / 本相位产物（`design.md` / `tasks.md`）；`specs/**` 已由 proposal 相位定稿，全量合并归归档 `spec_sync_prompt`（D-8）——实现相位零改动 |
| `skills/js-unit-test/references/edge-cases.md` | `archi_resolve` 读数 `element = null`（不在任何模块覆盖范围；desktop 包零引用） | **本变更零改动**（A5-d 只落桌面三表；Q-1 待用户裁定是否单开） |
| `.dev-team/config.json` | `.dev-team/**` 无元素覆盖 | **零改动**（AC-5：85/75/80 与 60/60 是 `e031df28c875` 有意降阈后的现行值，判定读 config，MUST NOT 改） |
| `.dev-team/architecture/**`（`graph/model/*.toml` / `models/**/<叶段>.md` / 协议文件） | `.dev-team/**` 无元素覆盖 | **零改动**（拓扑零改动、契约资产零改动；本相位与实现相位均不写 `archi_element` / `archi_relation` / `.i.*` / `<叶段>.md`） |
| `.dev-team/todo.md` | `.dev-team/**` 无元素覆盖 | **零改动**（proposal 明确不做：快照行另议） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（均**零改动**；确需改动须回 proposal 裁决，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Core.Config` | `./packages/desktop/src-tauri/crates/core/config/` | 该目录下全部 5 个文件（`Cargo.toml` / `config.schema.json` / `src/{lib.rs,lib.i.rs,lib_test.rs}`）——默认阈值（coverage 70/60/65、mutation 60）与 `KNOWN_KEYS` 是 A5 对齐的权威源；本变更不得改实现、默认值、schema 镜像，也不得改 `.dev-team/config.json` 的现行阈值 |
| `Backend.Core.Checks` | `./packages/desktop/src-tauri/crates/core/checks/` | 该目录下全部 61 个文件（`Cargo.toml` / `src/**` 24 份 `.rs`（含 `lib.i.rs`）/ `tests/**` 语料与夹具）——纯层判定（`coverage_meets_thresholds` / 汇总布尔归并 / 报告语义）零改动；A5 只改 spec 文本与 infra 侧兜底字面量 |

<!-- 公共函数 / API：本变更零新增 / 零修改的模块级导出（三处代码改动均在模块内部：`suite_thresholds` 与 `phase_attribution_section` 均为私有函数，4 份 prompt md 是 `include_str!` 内嵌文本；`decision_prompt` / `suite_thresholds` 签名与出参逐字不变），子表整段省略；接口面留白 / 无可用契约（见上文 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）。 -->
<!-- 类型定义：本变更零新增 / 零修改类型（`CoverageThresholds` 等既有类型形状逐字不变），子表整段省略。 -->
<!-- 配置：本变更零配置键 / 零默认值变化（`Backend.Core.Config` 与 `.dev-team/config.json` 均禁止修改；`crates/core/config/config.schema.json` 镜像不动），子表整段省略。 -->
<!-- 契约资产：本变更零改动（不写 `.i.*` / 模块文档 / 模型声明），不入文件表；见 `### 无归属` 与 `### 契约资产与接口面处置（接口面留白 / 无可用契约）`。 -->

## 数据模型 (Data Model)

**零持久化结构改动**（无库表、无 wire / 文件格式变化）。本变更的「数据面」是三类静态文本契约与一行运行期缺省值：

| 载体 | 形态 | 本次语义 | 落点 |
|---|---|---|---|
| 4 份角色提示词（`include_str!` 编译期内嵌） | Markdown 文本 | 用例表五列 + `预期` 真值来源句；T3 / T10 六形态清单（同形同序）；诚实红灯 + 白盒补用例；三份边界表同口径 | C1 · `crates/core/workflow/src/prompts/*.md` |
| 决策 prompt 归因段（`&'static str`） | Rust 字符串字面量 | `test-execution` 段增 F1–F6 归因序（F5 先于 F4） | C2 · `prompt.rs` |
| `suite_thresholds` 末档兜底 | `(f64, f64, f64)` 字面量 | 80/70/75 → **70/60/65**（与 `core/config` 默认 `CoverageThresholds::default()` 同值） | C3 · `testexec/mod.rs` |
| 3 份能力语料（`openspec/specs/**`） | Markdown 文本 | 阈值数字改现行值（85/75/80、60/60；scenario 52 / 68）；四列→五列 | C4 · `### 无归属` 表 |

**状态 / 枚举 / 配置**：零取值全集变化、零默认值变化（`.dev-team/config.json` 与 `config.schema.json` 零 diff；`CoverageThresholds` 三字段 `lines` / `branches` / `functions` 类型与语义不变）。

## 依赖 (Dependencies)

### 运行时依赖

零新增：提示词是 `include_str!` 内嵌文本；归因段是 `&'static str`；兜底字面量是 `(f64, f64, f64)`。无新 crate / 无新 npm 包。

### 构建 / 测试依赖

零新增。既有守卫命令（仅作 AC-8「0 条既有断言必改」的落点，执行归测试相位 / 桌面端门禁）：

- `cargo test -p workflow -p orchestration` —— A1–A4 的 prompt 语料面 + `phase_table_test` + `prompt_test`
- `cargo test -p checks -p checks-runtime -p config` —— A5-c
- `pnpm run -C ./packages/desktop check` —— 静态分析（AC-9）

## 待决问题 (Open Questions)

- **Q-1 · `skills/js-unit-test/references/edge-cases.md` 是否同批对齐**：该文件 `archi_resolve` 读数 `element = null`（不在任何模块覆盖范围）、`openspec/specs/` 无对应 capability、desktop 包零引用；proposal 判「A5-d 只落桌面三表」，AC-7 射程亦恰桌面三份 ⇒ **本设计不纳入本 change**（不改无归属文件、不为其新建元素 / capability）。其 `number` 缺 `-0`、`boolean` 缺「缺省未传」的缺口仍在，与桌面三表分叉。是否同批做文本对齐 / 是否单开 capability / 是否为其补拓扑，交用户裁定（回 `proposal` 补范围与拓扑声明）。
- **Q-2 · A5-c 的可裁性（proposal 标「可选」）**：本稿按 D-1 **保留**（AC-6 不裁）。若用户要零代码改动，可裁 AC-6，同步撤 `desktop-checks-domain` delta 与 `Backend.Infra.ChecksRuntime` 的涉及模块行与 `tasks.md` 阶段 6。

<!-- 路由 / API 设计：本变更零端点 / 零 IPC 命令 / 零出线形状变化，整段省略。 -->
