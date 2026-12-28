# 任务: test-phase-prompt-only-batch

> 依据 `design.md`（对齐说明 / D-1…D-10 / C1–C5 / Q-1 / Q-2）与 `proposal.md` 的验收标准（AC-1…AC-9）。**次序即依赖**：提示词文本面 A1（五列 + `预期`）→ A2（T3 / T10 协议类型形态 + 授权）→ A3（诚实红灯 + 白盒补用例）→ A5-d（三份边界表）→ 决策 prompt A4（F1–F6）→ 阈值兜底 A5-c → spec 语料 → 版本与收口。
> **本变更零契约资产落盘**：不写 `.i.*`、不改模块文档（`Workflow.md` / `Protocol.md` / `ChecksRuntime.md` 零改动）；**拓扑零改动**：不调 `archi_element` / `archi_relation`、不调 `archi_contract`。**0 条 Rust 既有断言必改**（AC-8）；explore §7 的**可选新增 needle** 是新增断言、归测试相位（D-9），本清单不列。测试用例的编写由测试相位承接；本清单只含生产改动（文本 / 字面量 / 版本号）与收口自证，不写测试编写任务。

## 0 · 前置核对（零落笔）

- [x] `archi_detail` 读齐 3 个涉及模块与 2 个禁止修改模块的 `entry` / `path` 覆盖读数（`design.md` 对齐说明逐项对拍）；记录 `archi_check` 起点读数（`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；存量 `undeclaredDependency` 27 / `protocolUnlinked` 22 与 `artifacts.unformatted` 24 / `orphaned` 4 只记录、不处置）
- [x] 记录版本基线：`packages/desktop/package.json` `version` = `0.8.21`（master 同步后基线）；`tauri.conf.json` 仍 `"version": "../package.json"`；`packages/desktop/src-tauri/Cargo.toml` crate 版本行 `0.1.0`（不随动）
- [x] 记录数据面现状（本变更零改动）：`.dev-team/config.json` 两 suite `coverage` = 85/75/80、`mutation.score` = 60/60；`git status --porcelain` 起点（只有本 change 目录的 `design.md` / `tasks.md` + 既有 `proposal.md` / `explore.md` / `specs/**` / `reports/**`）
- [x] 记录语料守卫基线（收口零 diff 的锚）：`phase_table_test.rs` 的 T10 四条既有 needle（`协议的每个 \`trait Ops\` 方法 / \`export declare\` 与类型声明`、`在 \`#### 待测功能\` 里有条目`、`在 \`#### 用例\` 里有用例`、`判据取引擎的接口面读数`）与 `prompt_test.rs` 的 9 条归因 needle 逐字在场；`grep` 复核 `.rs` 对 `测试对象` / `路径类型` / `测试条件` / `迭代类型` 四串零命中

## 1 · 提示词文本面 A1（五列 + `预期` 列）（C1 · AC-1）

- [x] `crates/core/workflow/src/prompts/test-design-planner.md` 行 39：`#### 用例` 表列改五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`；「至少被一行覆盖。」之后增句「`预期` 取自 spec / 契约 / 协议文件，MUST NOT 由实现代码反推。」；「用例条件取 `design.md` 与 spec 的现行设计，MUST NOT 只从协议文件复述。」逐字保留
- [x] `crates/core/workflow/src/prompts/test-design-evaluator.md` 行 66（T8-U4）：列名改五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`（其余不动，「无 `测试文件` 列」保留）
- [x] `crates/core/workflow/src/prompts/test-gen-generator.md` 行 13：过程 2 的 `用例` 表列名改五列；行 25：过程 7 句尾增「，断言以 `预期` 列为准」
- [x] `crates/core/workflow/src/prompts/test-gen-evaluator.md` 行 22：逐行检查串改为 `测试对象` / `路径类型` / `测试条件` / `预期`；行 49（G3）：验证项增「、断言覆盖 `预期` 列」
- [x] 自检：四份 md 内旧四列串「`测试对象 | 路径类型 | 测试条件 | 迭代类型`」零命中、「四列」字样零命中

## 2 · 提示词文本面 A2（T3 / T10 协议类型形态 + 读协议授权）（C1 · AC-2 · D-4）

- [x] `test-design-evaluator.md` 行 44（T3 整行替换）：每个测试对象至少有一个异常用例；每个参数按数据类型选择边界用例——有协议文件时边界取**协议类型形态**：`Option<bool>` / `x?: boolean` → 三态（显式开 / 显式关 / 缺省未传），`bool` / `x: boolean` → 两态（MUST NOT 要求「缺省未传」），`Option<T>` → 补 null 态，`enum` 变体 / 字面量 union → 每枚举值 + 非法值，`Vec<T>` / `T[]` → 空 / 单 / 多，返回 `Result<T, E>` 或抛错签名 → 至少一条异常用例；无协议或无该形态按下方「参数类型边界映射参考」兜底。另带两格：**每个非法条件独立成例**（一条用例不得并列两个及以上独立非法条件）、**负向路径**（拒绝 / 无变更 / 空输入）显式断言**零副作用**（零写盘、零计数、零广播、不改脏原对象）
- [x] `test-design-evaluator.md` 行 51（T10 整行替换）：在四条既有字面（`协议的每个 \`trait Ops\` 方法 / \`export declare\` 与类型声明`、`在 \`#### 待测功能\` 里有条目`、`在 \`#### 用例\` 里有用例`、`判据取引擎的接口面读数`）与 `| T10 | 契约面覆盖 |` 整串保留的前提下，增「协议文件原文的类型形态亦各自有边界行」与同形同序六形态清单（`Option<bool>` / `x?: boolean` 三态（显式开 / 显式关 / 缺省未传）、`bool` / `x: boolean` 两态、`Option<T>` 可空 null 态、枚举变体每值 + 非法值、`Vec<T>` / `T[]` 空 / 单 / 多、`Result<T, E>` 或抛错签名至少一条异常用例）；判据串改为「判据取引擎的接口面读数 + 协议文件原文的类型形态，证据给条目与用例行」
- [x] `test-design-evaluator.md` 行 12（输入段授权句）：改为「…并读取协议文件用于 T10 类型形态与 T14 一致性核对（read / glob，只读；T11 只核存在性与明示的目标声明，T10 核协议类型形态在 `#### 用例` 表有对应边界行，T14 核 `design.md` 公共 API / 类型变更与协议文件是否一致）。」
- [x] `test-design-evaluator.md` 行 19（过程 3）：改为「按 T11 核对契约资产落盘情况与模型声明目标状态（读 design.md 变更清单）；按 T10 / T14 读取协议文件，核对 `design.md` 的公共 API / 类型变更是否与之一致，并核 T10 的类型形态边界行。」
- [x] 自检（D-4）：T3 与 T10 的六形态清单并排比对同形同序（`Option<bool>` / `x?: boolean` → `bool` / `x: boolean` → `Option<T>` → 枚举 → `Vec<T>` / `T[]` → `Result<T, E>` / 抛错签名）；T10 既有四条 needle 与整串仍在；`T1–T14` 口径未动

## 3 · 提示词文本面 A3（诚实红灯 + 白盒补用例）（C1 · AC-3 · D-6）

- [x] `crates/core/workflow/src/prompts/test-gen-generator.md` `## Rules`：在「只生成 test-design …」条相邻处增 bullet「不得为了让测试通过而修改断言迁就实现——预期与实现不符时，按 `用例` 表的 `预期` 列写断言并保持红灯，在报告中点名冲突。」
- [x] `test-gen-generator.md` 行 38：该条改为「只生成 test-design `用例` 表列出的用例；`design.md` 无 `## 实现结构测绘` 节时，可读源码按白盒维度（见 `test-design-evaluator` 的 T3 类型形态）自行补白盒用例，describe 标题带 `[白盒]`，仍 MUST NOT 按源码公开导出另立用例。`## 间接覆盖` 表列出的内部文件不生成测试文件。」
- [x] `test-gen-generator.md` 行 14：过程 3 的「MUST NOT 按源码公开导出枚举或新增 `用例` 表之外的用例」改为「MUST NOT 按源码公开导出枚举另立用例」
- [x] 自检：`白盒词表` 字样零命中；「`用例` 表之外的用例」零残留；`## 间接覆盖` 表列出的内部文件不生成测试文件逐字仍在；`design.md` 无 `## 实现结构测绘` 节的前置条件句在场

## 4 · 提示词文本面 A5-d（三份边界表对齐）（C1 · AC-7 · D-2 / D-3 / D-10）

- [x] 三份边界表（`test-design-planner.md` 行 62-75 / `test-design-evaluator.md` 行 76-87 / `test-gen-generator.md` 行 47-59）逐字同改：`bool` 行 → `| bool | True, False, None（缺省未传） | 3 |`；`int / number` 行 → `| int / number | 0, -1, MAX_INT, -0, NaN, ±Infinity, None/undefined | 7 edge + 1 normal |`；删除 `| float | 0.0, -0.0, NaN, Inf, None | 5 edge + 1 normal |` 行（D-2）
- [x] 自检：三表同名类型行的边界值集合与「最少用例数」列逐字一致；`str` / `list / array` / `dict / object` / `Optional[T]` / `Enum` 行逐字保留；三份表名不改（D-10）

## 5 · 决策 prompt 归因段 A4（F1–F6）（C2 · AC-4 · D-5）

- [x] `crates/core/orchestration/src/protocol/prompt.rs` 的 `phase_attribution_section("test-execution")`：在 ③ 的止损句 `…或先经 \`ask_user_question\` 征询用户。` 之后、`MUST NOT 擅自动范围外的代码。` 之前插入 F1–F6 归因段（`\n\` 续行、同一字符串字面量内）：`**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）。` + `F5 只允许「按正确契约修产码」或 \`stop\` / \`ask_user_question\`；**MUST NOT 改断言迁就实现**。`
- [x] 自检：字面序 F1 → F2 → F3 → F5 → F4 → F6（首括号不含 F4，D-5）；既有 ① ② ③ 三根因、9 条 needle 与 `MUST NOT 擅自动范围外的代码` 逐字仍在；段题 `## 覆盖率不足的归因框架` 仍恰一处（不新增标题）；新增段不含其它相位零注入断言的 leak 三串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码` —— 三串只落在既有 ① ② ③ 段与既有止损句，新增段零命中）

## 6 · 阈值兜底 A5-c（C3 · AC-6 · D-1）

- [x] `crates/infra/checks/src/testexec/mod.rs` 行 632：`.unwrap_or((80.0, 70.0, 75.0));` → `.unwrap_or((70.0, 60.0, 65.0));`
- [x] 自检：`suite_thresholds` 四档定位顺序（framework + root 精确 → 框架 → 首个 suite → 缺省档）、签名、返回类型与 `coverage_meets_thresholds` 判定点零改动；`mod.rs` 内旧兜底字面量 80/70/75 零残留（`detect_test.rs` / `mutation/mod_test.rs` 的夹具阈值不随动）；未给 `CoverageThresholds` 新增 `Default`

## 7 · spec 语料对齐（C4 · AC-1 / AC-5 · D-8）

- [x] `openspec/specs/desktop-phase-prompts/spec.md`：行 392「四列解析」→「五列解析」且列串换 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`；行 408 scenario 标题「用例表四列与章节右值」→「用例表五列与章节右值」；行 411「按四列 `测试对象 | 路径类型 | 测试条件 | 迭代类型`」→「按五列 `测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型`」
- [x] `openspec/specs/desktop-test-execution/spec.md` 行 300：「阈值保持 lines 90 / branches 85 / functions 90」→「阈值保持 lines 85 / branches 75 / functions 80」
- [x] `openspec/specs/desktop-mutation-testing/spec.md`：行 79「desktop 80 / src-tauri 70」→「desktop 60 / src-tauri 60」；行 88-89 scenario 改「desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68」「门禁结论 fail（desktop 未达标）」
- [x] 自检：三份 spec 的阈值数字与 `.dev-team/config.json` 逐值一致；`desktop-phase-prompts/spec.md` 内「四列」零命中；delta spec（`openspec/changes/test-phase-prompt-only-batch/specs/**`）零改动（全量合并归归档，D-8）

## 8 · 版本与收口（C5 · AC-8 / AC-9）

- [x] `packages/desktop/package.json` `version` `0.8.21` → `0.8.22`（patch +1）；`tauri.conf.json` 零改动（`"version": "../package.json"` 跟随）；`packages/desktop/src-tauri/Cargo.toml` 版本行零改动
- [x] 静态自证：`pnpm run -C ./packages/desktop check` 干净；`cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets` 干净（测试执行 / 语料守卫复跑由测试相位与桌面端门禁承接，本清单不写 `cargo test`）
- [x] 收口对账：`git diff --stat` 只含清单内文件（4 份 prompt md / `prompt.rs` / `testexec/mod.rs` / 3 份 `openspec/specs/**/spec.md` / `package.json` + 本 change 的 `design.md` / `tasks.md`）；`.dev-team/config.json`、`.dev-team/architecture/**`（模型声明 / 模块文档 / `.i.*`）、`.dev-team/todo.md`、`skills/**`、`Backend.Core.Config` / `Backend.Core.Checks` 覆盖内文件逐字不动；`archi_check` 维持起点读数（不新增 finding）
