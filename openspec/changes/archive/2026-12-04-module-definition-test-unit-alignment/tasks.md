# 任务: module-definition-test-unit-alignment

> 依据 `design.md`（C1–C7 / D-1–D-12）与 `proposal.md` 的验收标准（含回溯修订 R1）。**次序即依赖**：先定共享块（两处 planner 逐字同形），再落 test-design 的粒度与落点，然后编译闭合与零改动面核对；版本与 AC-8 演练收口在后。测试编写 / 用例生成 / 断言换面由测试相位承接，本清单不含任何测试编写任务——§6 只做断言面登记（两处守卫的移交契约）与编译闭合（`cargo check --all-targets`）；**两处**断言文件（`phase_table_test.rs` 的 needle 换面与新增断言、`orchestration/src/finish_test.rs` 的清单 ID 序随动）移交测试相位，以 design 的「prompt 文本契约（needle 表）」与「清单 ID 序随动契约」为同源锚（D-7 / D-12；AC-6 在测试相位闭环后成立）。

## 0 · 前置核对（零落笔；唯一例外：`graph/` 残留清理的删除动作）

- [x] 工作树归档残留处置（`graph/` 一级**检测 → 删除 → 复核**）：当前实测 `.dev-team/architecture/graph/` 一级为 `["INDEX.toml","model"]`——`INDEX.toml` 是提交 `af4975034706` 删除版的工作树拷贝（未跟踪、8005 B / 442 行、sha256 与该删除版逐字节一致，非本 change 产出）；**显式删除该文件，然后复核一级恰为 `{model}`**（`ls` 一级 == `["model"]`、`git status --porcelain` 中 `.dev-team/architecture/graph/**` 零出现、`foundation` 的 `仓内graph目录一级只住model` 复跑转绿（本相位实测：删除前 sha256 与 `af4975034706^` 逐字节一致、8005 B / 442 行；删除后 `graph/` 一级 == `["model"]`、该路径 `git status` 零行））；索引生成已退役、`archi_generate` 只写两类生成物 ⇒ 删除后不会重建；收口按「`graph/` 一级只住 `model/`」对拍，MUST NOT 把它写成「基线保留」；本 change 目录（`openspec/changes/module-definition-test-unit-alignment/`）不计入销账，工作树其余改动均属本 change 销账面（六份 md + `package.json` + `phase_table_test.rs`），确认可回滚
- [x] `archi_drift`（summary）实测与 design 头注一致：54 元素 / 127 关系、`structuralErrors = []`、`docMissing = 35`、`schemaMissing = 33`、`apiUndeclared = 12`、`scan = { scannedFiles 434, matched 48, unmatched 2 }`、`passed = true`
- [x] `archi_module Backend.Core.Workflow` 核对：`path` 覆盖 `./packages/desktop/src-tauri/crates/core/workflow/`；`entry` 为未声明（41/48 之一）；`assets.interface` / `assets.doc` 均不在盘——确认本 change 不补、不新建（D-9）
- [x] `archi_module Backend.Core.Orchestration` 核对（R1 补登的归属方）：`path` 覆盖 `./packages/desktop/src-tauri/crates/core/orchestration/`（含 `finish_test.rs`）；`entry` 为未声明（`resolvedEntry` 走约定默认命中属工具侧解析，按 D-3 不作声明值写出）
- [x] 确认 `specs/desktop-phase-prompts/spec.md` 已在盘且形态为「1 个能力目录 + MODIFIED ×1 + ADDED ×2」；`openspec/specs/**` 基线零改动
- [x] 确认版本基线 `packages/desktop/package.json` 为 `0.7.40`，`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行现值记录在案（收口对照）
- [x] 确认 `reports/baseline/summary.json` 为 11620 pass / 0 fail（换面前基线）

## 1 · 共享块定稿（一次写、两处逐字抄）

- [x] 起草**模块分组共享块**（C1 的施工图，纯文本，不含路径模板 / 工具响应字段名）：
  - 引导句：模块分组在文件子表之上；分组是登记层事实（登记磁盘上已有的分组，判定归模型），MUST NOT 是设计者的裁量空间；`### 模块 <FQN>`——模块 FQN 是身份与对齐键
  - `` `入口` ``：模型声明的入口（单值），经 `archi_module` 的入口读数取；**已声明入口的模块必须写出该字段，未声明 MUST NOT 编造**（含按语言约定推定默认入口一类补法）
  - `` `覆盖` ``：模型声明的覆盖范围（可多条），经 `archi_module` 的覆盖读数取——归属判定与无归属核对的依据
  - `` `修改意图` ``：单值、四值封闭——`新增行为` / `修改行为` / `纯重构` / `内部实现`；后两值均表示公开面不变（D-2）
  - `### 无归属`：每条 MUST 写原因；允许两类（不在任何模块的覆盖范围内 / 落在两个元素范围重叠处——范围重叠只到 `warn`）；禁止两类（模块覆盖范围之内的实现文件 / 为图省事而拆出的文件）
  - 禁令句：`子表 MUST NOT 新增「测试单元」列`——粒度由 test-design 判，design.md 只登记归属与意图
- [x] 自检共享块：字段名与顺序为「`入口` → `覆盖` → `修改意图`」；`测试单元` 只出现在禁令句内；零 `.dev-team` / `architecture/models` / `graph/model` 字面；零字段形态长表

## 2 · 设计侧模块层级（C1：dev-design 两份）

- [x] `.../prompts/dev-design-planner.md`：在过程 3 的「变更清单」条目之后插入 §1 的共享块（逐字）；保留「新增文件 / 修改文件」子表语义与既有「变更清单必须覆盖 proposal『变更范围 - 实现文件』」句；不新增 archi 工具名
- [x] `.../prompts/dev-design-evaluator.md`：D10 判据行追加四条归属判据——`每个变更文件恰在一个模块分组或无归属`、`分组与归属读数一致`（覆盖内的文件 MUST NOT 进无归属、覆盖外的文件 MUST NOT 挂进模块）、`无归属逐条写原因`、`模型已声明入口的模块必须写出该入口`；措辞用「入口」「覆盖」，不复述模型字段名
- [x] 同文件核对：D1–D9 逐字保留（含 D10 原有的「变更清单覆盖 proposal / 与 tasks 一致」语义）；零路径模板、零字段形态长表

## 3 · 设计侧模块层级（C1：code-analyze 两份）

- [x] `.../prompts/code-analyze-planner.md`：在过程 4 的「变更清单」条目之后插入 §1 的共享块（**与 §2 逐字一致**）；保留「被测文件」子表语义；执行前提、拓扑禁令、生成物纪律、接口面纪律逐字保留
- [x] `.../prompts/code-analyze-evaluator.md`：CA2 判据行追加与 §2 同一组四条归属判据（同一组 needle）；CA1、CA3–CA9 逐字保留
- [x] 对拍两份 planner 的共享块：同一组字段名与顺序、同一组禁令句——除文件子表语义外零差异（AC-2）

## 4 · 测试设计粒度与落点（C2：planner）

- [x] `.../prompts/test-design-planner.md` 过程 1 换面：从 `design.md` 的**模块分组**取章节对齐键（`### 模块 <FQN>`、`入口` / `覆盖` / `修改意图` 与 `无归属`），文件子表只用于补充文件级测试
- [x] 过程 3 换面：删旧「有契约面时左侧写模块根（该模块的根路径，经 `archi_module` 取）」句；写入两句正交判据 `契约面决定「测什么」` / `入口决定「测试文件放哪、能不能做模块级」`，并写明「只看其一 MUST NOT 判出完整的模块级测试」；插入 design C2 的七行映射表（design 分组 / 契约面 · 意图 / 测试单元 / 测试面 / 测试文件落点）与表前的一句摘要句（**有效契约 + 入口已声明 ⇒ 模块级；有效契约 + 入口未声明 ⇒ 文件级（被迫降级）；有公共 API 表 + 入口已声明 ⇒ 模块级；其余 ⇒ 文件级；纯重构 / 内部实现 ⇒ 无测试变更**）；写入口取数句 `从入口读数取`（只认模型已声明的入口，未声明不推定）；写「有效契约 = 接口定义可解析且有 op 或具名类型」与 `unreadable` / AC 要求接口协议而缺失 ⇒ `## 不可测试项`、MUST NOT 静默降级
- [x] 过程 4a 换面：`**有契约面 ⇒ 左侧写模块 FQN**`（有效契约且入口已声明）+ `无契约面（该模块没有接口定义）或入口未声明 ⇒ 降级写源文件路径`；`有效契约且入口已声明的模块恰一个模块级章节`、`MUST NOT 按源文件拆章`（同一模块 MUST NOT 重复出章节）
- [x] 过程 4e 换面：把**每个测试单元**（模块级 / 文件级）填入 `## 验收范围` 的 `被测文件或模块` 列
- [x] 过程 4b / 4c / 4d / 4f 逐字保留（待测功能仍从接口面派生；接口定义是手写真相；契约资产核对与「检查工具承接」禁令不动）
- [x] 新增过程 5（落点派生）：`测试文件与入口同级`——`<入口目录>/<入口主干><测试后缀>`；三例 `lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx`；`main.rs` 例外（无库目标，走内联 `#[cfg(test)]` 或记 `## 不可测试项`）
- [x] 新增过程 6（降级与例外状态）：`入口未声明 ⇒ 文件级`（含显式「无入口」）、`MUST NOT 出模块级章节`、`建议上游补入口`；纯重构 / 内部实现的「无测试变更」三件套（design 意图 / 公开面未变的证据 / 保留的既有测试）；取数面只到接口定义与源公开导出（生成物与生成物读数不进本相位）
- [x] 过程 7 合并「不可测试项 + 分段写入」：原「无法解析测试路径 ⇒ `## 不可测试项`」保留；分段顺序仍「验收范围 → 单元测试 → 不可测试项」，把「per-file 章节」改「测试单元章节」
- [x] 过程 8 自检换面：保留 `契约面每个操作 / 具名类型至少有一行用例`，新增「模块级章节唯一 / 落点与入口同级 / 入口未声明时零模块级章节」
- [x] 工具行换面：`archi_module` 的用途句由「同时给出模块根路径」改为「同时给出入口读数（过程 4a 的左侧与落点）」；仍只点名 `archi_search` + `archi_module`
- [x] 纪律自检：`### <左侧> -> <测试文件>` 恰出现 1 次；`同一模块根可出现多次` / `左侧写模块根路径` / `模块根` / `entry` / `resolvedEntry` 零命中；`不得 grep 源文件导出声明或虚构条目`、`接口定义是手写真相`、`MUST NOT 用 grep 源码导出的方式替代它` 逐字仍在场

## 5 · 测试设计评估者（C2：evaluator）

- [x] `.../prompts/test-design-evaluator.md` 过程 4 的清单口径 `T1–T11` → `T1–T13`
- [x] T2 判据换面：`验收范围` 的 `被测文件或模块` 列与 `## 单元测试` 的 `###` 左侧双向一致，**左侧按粒度判**：模块级章节左侧为模块 FQN、文件级章节左侧为文件路径（`**左侧按粒度判**` 为断言 needle，MUST NOT 加反引号包裹）
- [x] T8-U1 判据换面：`**左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）**`；删除 `有契约面的模块写模块根，两者同判`
- [x] T11 之后新增两行：`| T12 |`（模块级章节唯一：本次有测试变更、有效契约且入口已声明的模块恰一个模块级章节，不得按源文件拆章；纯重构 / 内部实现的「无测试变更」模块不归本条——D-5）与 `| T13 |`（落点由入口派生：`测试文件与入口同级` + `lib.rs → lib_test.rs` 等三例；入口未声明时 MUST NOT 出模块级章节；`main.rs` 例外）
- [x] 逐字保留核对：T1、T3–T11 与 T8-U2–U5 / T8-G1 不动（T5 的「per-file 章节」是保留措辞，语义按「每个 `###` 章节」读）；T11 语义不变
- [x] 纪律自检：`左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径`、`T1–T11`、`模块根`、`entry`、`resolvedEntry` 零命中；整篇零 archi 工具名

## 6 · 静态断言面（两处守卫，移交测试相位 / test-gen）与编译闭合

> 两处断言文件均**属测试面，移交测试相位**（D-7 / D-12；AC-6 在测试相位闭环后成立）：测试相位以 design 的「prompt 文本契约（needle 表）」与「清单 ID 序随动契约」为同源锚。换面落地到测试相位闭环前静态断言红，属已知窗口期（与 D-8 的 test-gen 窗口期同性质）。
>
> **实测状态**：第一处守卫的 needle 换面与新增断言已由测试相位落地；第二处守卫的期望 ID 序随动在本相位按 AC-6 的机械随动补落（`test-design` 臂 `T1`…`T11` → `T1`…`T13`，断言语义不变、零新增断言），回归用例面仍由 test-design / test-gen 承接。

- [x] **第一处守卫** `.../workflow/src/write/phase_table_test.rs`：needle 换面 + 新增断言（已由测试相位承接落地）——旧 needle 零命中 / 新 needle 在场 / `T1–T13` 口径 / `matches("### <左侧> -> <测试文件>").count() == 1` 保留（只改注释口径）
- [x] **第二处守卫** `.../core/orchestration/src/finish_test.rs`：`parameters的evaluator臂enum逐值对拍八份语料` 的 `expected_ids` 中 `test-design` 臂期望 ID 序 `T1`…`T11` → `T1`…`T13`（**随动、断言语义不变**）；用例名、`expected_ids` 的八相位结构、其余七个相位的期望序、`prompts.len() == 8`、同用例的 `id.enum` 逐值对拍段**逐字不变**；不加新断言、不扩语料、`finish.rs` 零 diff。回归用例由 test-design 补、施工由 test-gen 承接（`reports/test/summary.json` 已实测该用例红：`left = T1…T13` / `right = T1…T11`）
- [ ] 六份 md 换面落地后，在 `packages/desktop/src-tauri` 运行 `cargo check --all-targets`：通过——`include_str!` 的 14 条字面路径未变、测试目标可编译（本相位不执行测试）。（静态检查由桌面端执行——agent 内不重复执行，故本项留待桌面端）
- [x] 归属确认：第一处守卫的 needle 换面与新增断言由测试相位承接落地；第二处守卫的期望 ID 序随动按 AC-6 在本相位机械落地——只改期望数据（`test-design` 臂 11 项 → 13 项），零新增断言、零扩语料；`.../core/orchestration/src/finish.rs` 的 `git diff` 恒零命中（ID 序派生单源，D-12）

## 7 · 版本（C5）

- [x] `packages/desktop/package.json`：`version` `0.7.40` → `0.7.41`
- [x] 确认 `packages/desktop/src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（跟随，不手改数值）、`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行逐字不变

## 8 · spec delta 对齐核对（C7）

- [x] 逐条核对 `specs/desktop-phase-prompts/spec.md` 的 `Module Contract` 四张表与 §1–§6 的 prompt 文本 / needle 表：函数表（六份 md 的改 / 零改）、组件表（断言位置与新旧 needle）、API / CLI 零变化
- [x] 核对 AC-7 形态：恰 1 个能力目录 `desktop-phase-prompts`；MODIFIED ×1（「桌面端特性适配」整段拷贝后改）+ ADDED ×2（「`design.md` 的模块层级与归属对齐」「测试单元粒度与测试文件落点由契约面与入口共同决定」）；`### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`；`openspec/specs/**` 零 diff

## 9 · AC-8 演练与记账

- [x] 取既有 change `openspec/changes/archive/2026-12-02-archi-assets-phase-responsibility/`：用 `archi_module` 的读数把其 `design.md` 的变更清单按本 delta 的模块层级重排（`### 模块 <FQN>` + 入口 / 覆盖 / 修改意图 + 无归属），逐文件判归属；重排结果只写进报告，MUST NOT 修改 archive 内任何文件
- [x] 按其 `test-design.md` 的结构按新映射重判粒度与落点：至少覆盖一个「有效契约 + 入口已声明 ⇒ 模块级」（如 `Backend.Core.Archi`）与一个「入口未声明 ⇒ 被迫降级」（如 `Backend.Core.Workflow`），记录派生出的测试文件路径
- [x] 与 test-gen 的现状解析面逐条比对：5 列用例表 vs 设计侧 4 列、测试文件与每个源文件同目录（不看入口）、G1 / G2 / G3——写明命中哪些冲突、产物能否被解析
- [x] 结论落盘 `reports/ac8-drill.md`（命中冲突 / 可解析性 / 窗口期清单），MUST NOT 以口头声明或「由下游承接」代替；演练不改任何 prompt

## 10 · 收口（AC-9）

- [x] `git status --porcelain` 逐行销账：⊆ 六份 md + `package.json` + 两处断言文件（`.../workflow/src/write/phase_table_test.rs`、`.../core/orchestration/src/finish_test.rs`）+ 本 change 目录（销账面外，含 AC-8 报告）；**`.dev-team/architecture/graph/**` 零出现**——先执行 §0 的删除动作（显式删除残留 `INDEX.toml`）→ 复核 `graph/` 一级 == `{model}`（`foundation` 的 `仓内graph目录一级只住model` 复跑转绿）；`INDEX.toml` MUST NOT 以「基线保留」回到销账面（见 §0 与 design「边界」）；表外文件按 spec delta 逐条对照，delta 未要求的判误改
- [x] 零 diff 核对：`openspec/specs/**`、`test-gen-*`、其余 6 份 md、`phase_table.rs`、`compose.rs` / `compose_test.rs`、`.../core/orchestration/src/finish.rs`、`.../core/orchestration/src/prompt_test.rs`、`.dev-team/architecture/**`（已跟踪面零 diff；未跟踪残留 `INDEX.toml` 的删除见上一项）、`src/types/generated/**`、`src-tauri/Cargo.toml`
- [x] 复跑 `archi_drift`（summary）：54 / 127、`structuralErrors = []`、`docMissing = 35`、`schemaMissing = 33` 与基线一致；确认未调用 `archi_element` / `archi_relation` / `archi_generate`
- [ ] 编译闭合：`cargo check --all-targets` 通过（不执行测试）；`include_str!` 的 14 条字面路径未变（已在盘核对：`.../workflow/src/write/phase_table.rs` 零 diff，14 条 `include_str!` 字面路径逐字未变）。（静态检查由桌面端执行——agent 内不重复执行，故本项留待桌面端）
