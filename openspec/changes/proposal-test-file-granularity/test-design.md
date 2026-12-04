# 测试设计: proposal-test-file-granularity

> **输入**: 本目录 `proposal.md`（5 条 AC + 「变更范围」三张表 + 「架构契约资产」零产出表 + R1–R11）、`design.md`（C1–C6 / D-1–D-9 / `### 模块 Backend.Core.Workflow` / `### 无归属` / 「prompt 文本契约（needle 表）」/ Q-1–Q-4）、`specs/desktop-phase-prompts/spec.md`（MODIFIED ×1，delta 内 22 条 scenario）、`reports/baseline/summary.json`（基线 11679 passed / 0 failed）。
> **范围**: 只设计单元测试范围与断言面；不写测试命令细节。设计期只判**契约面覆盖**这一静态事实；覆盖率归因是执行期事实、归执行期决策步，MUST NOT 写进本文。`cargo fmt` / `cargo clippy` / `git diff` / `git status --porcelain` / `archi_drift` 复读等机械步骤由桌面端执行，本文不复制命令串。
> **性质**: 纯 prompt 文本 + 静态断言的**计量单位换面**。零代码逻辑、零 DTO、零 IPC、零生成物、零架构拓扑、零登记改动。被测面是**编译期内嵌的 md 文本**（`.../workflow/src/prompts/proposal-planner.md`，经 `phase_table.rs` 的 14 条 `include_str!` 装配）与**断言文件**（`.../workflow/src/write/phase_table_test.rs`）；用例一律是「正文 needle 在场 / 纪律串零命中 / 既有守卫仍绿」三类静态断言。
> **本 change 的模块列表（取自 `design.md` 变更清单）**: ① `Backend.Core.Workflow`（`kind = package`，`path = ./packages/desktop/src-tauri/crates/core/workflow/`；**入口未声明**；修改意图 `修改行为`）——「修改文件」= `prompts/proposal-planner.md`（约束节 +1 条 bullet），「测试文件」= `write/phase_table_test.rs`（新增 1 条用例）；② `### 无归属` = `packages/desktop/package.json`（版本 patch，在 `Desktop` 的 `path` `./packages/desktop/src/` 之外）——零可执行导出、零测试路径，见 `## 不可测试项` 1。删除文件：无。本 change 零 DTO / 零装配结构 / 零注入矩阵改动、零跨模块链路新增 ⇒ **无跨模块组合用例**，不新建集成测试章节。
> **测试框架与测区（实测）**: `packages/desktop` 为 Tauri 2 + React 19；后端是 Rust workspace，测试运行器为 `cargo nextest`（配置在 `packages/desktop/src-tauri/.config/nextest.toml`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息。crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（`write/mod.rs:70` 的 `mod phase_table_test;`）。前端 `vp test` 测区与本 change 无交集（零 `.ts` / `.tsx` 改动、`src/types/generated/**` 零 diff）。基线 `reports/baseline/summary.json` 为 11679 passed / 0 failed；本变更新增 1 条用例 ⇒ 期望 11680（`design.md` C3 / proposal AC-3）。
> **左侧为什么是源文件路径（文件级降级）**: `archi_module Backend.Core.Workflow` 实测 `kind = package`、`entry = null`（`resolvedEntry.absence = "undeclared"`，`apiEntryMissing` 41/48 之一）、`assets.interface.present = false`（`Backend/Core/Workflow.schema.json` 不在盘，`schemaMissing` 33 之一）、`assets.doc.present = false`（`Backend/Core/Workflow.md` 不在盘，`docMissing` 35 之一）、`assets.topology.file = .dev-team/architecture/graph/model/02-backend-core.toml:22`。模型 `api` 读数为 `declared`，但 `api.status = none` 且接口定义不在盘 ⇒ **无有效契约**（判据：接口定义可解析且有 op / 具名类型；不在盘即不可解析），故不触发出模块级章节。按判据「入口未声明 ⇒ 文件级（被迫降级）」与「无契约面 ⇒ 降级写源文件路径」，本设计**不出模块级章节、不按源文件拆章、不编造模块 FQN 章节**。章节粒度口径：有效契约且入口已声明的模块恰一个模块级章节（MUST NOT 按源文件拆章）；其余按源文件出章节。本模块入口未声明且无有效契约 ⇒ 只出这一个文件级章节；`design.md` 的「公共函数 / API」子表亦明记「不适用——本 change 零导出面」。**建议上游补入口**：补显式 `entry`（或 `entry = "none"` 明说无入口）后，同模块后续 change 方可出模块级章节；本相位 MUST NOT 自补模型声明（proposal「不含 ②」）。
> **`#### 待测功能` 取值口径**: 该模块无接口定义 ⇒ 无契约面。接口定义是手写真相，MUST NOT 用 grep 源码导出的方式替代它；本模块既无接口面，`design.md` 的「公共函数 / API」子表亦不适用。但同一份 `design.md` 另立**「prompt 文本契约（needle 表）」**并明写它是「本 change 的『接触面』」「断言与正文的同源锚」；AC-1 / AC-3 给出同一组六串清单（proposal 与 design 的 D-9 明定断言集与同源清单逐字一致）。本设计以该表为 `#### 待测功能` 的派生源，**MUST NOT** grep 源文件导出声明、**MUST NOT** 虚构条目；断言集 MUST NOT 超出同源清单（`接口协议` 取裸形态，不追加 `以该模块的**接口协议**为表述口` 一类更强形态；新增用例只做六条正向 needle、零 retired，D-3 / D-9）。
> **契约资产核对（proposal「架构契约资产」表逐行）**: ① 模型声明 `.dev-team/architecture/graph/model/*.toml` **在盘**、本 change **零改动**（`archi_module` 读得 `modelFile = .dev-team/architecture/graph/model/02-backend-core.toml:22`、`kind = package`、`gate = off`）；② 接口定义 `.dev-team/architecture/models/Backend/Core/Workflow.schema.json` **不在盘**（`presence = false`）；③ 模块文档 `.dev-team/architecture/models/Backend/Core/Workflow.md` **不在盘**（`presence = false`）；④ 生成物 `.i.rs` / `.i.ts` 零变化。proposal 与 design（D-5）明示本 change **零产出且 MUST NOT 新建**。AC-1 的 `接口协议` 是 prompt 正文的裸串 needle（验收动作是读该 md 逐串核对），不是「该模块的接口协议落盘」要求；但 proposal 把 `Workflow.schema.json` / `Workflow.md` 列为架构契约资产且两者不在盘——按 T11 的「路径在盘」核对口径这是**缺失事实**，已在 `## 不可测试项` 5 逐条登记，评估按缺失判 fail；**不以任何检查工具承接**（检查工具不产出契约资产），也不在本相位自行补建。该缺失同时使本模块无契约面，全部测试按文件级出（零模块级章节、零 op / 具名类型条目）。
> **验收范围表形态**: 3 列 `AC ID | 验收条件 | 被测文件或模块`（模板固定，MUST NOT 加列）。第三列写「源文件 -> 测试文件」映射对（全路径相对项目根）；无单元测试面的 AC 落 `—（见不可测试项 N）`。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 5 条 AC（AC-1…AC-5）。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **prompt 条款（实现文件 1）**：`prompts/proposal-planner.md` 的约束节含六串——`以**模块**为计量单位`、`接口协议`、`模块 -> 文件` 二级从属、`不按源文件的公开导出逐条铺开`、`退回按文件计`、`不展开到操作 / 类型级`；且全篇四串零命中：`dev-design`、`相位落地`、`后续相位`、`backtrack` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-2 | **spec delta 形态**：`specs/` 恰 1 个能力目录（`desktop-phase-prompts`）；该 delta 只有一个 `## MODIFIED Requirements` 块，requirement 标题与基线 `:73` 逐字一致；与基线 `:73`–`:240` 对拍，**diff 恰三处**（计数 `五件事`→`七件事`、新第 6 条 + 自查顺延第 7 条、新 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；其余段落与 21 条既有 scenario 逐字保留（delta 内共 22 条） | —（规格文本形态核对，见不可测试项 2） |
| AC-3 | **静态断言（测试文件 1）**：`phase_table_test.rs` 新增用例 `提案规划者测试范围按模块计量` 在场且断言六串；既有三条用例（`提案规划者只写拓扑且两条禁令在场` / `提案规划者契约资产清单责任` / `提案规划者自查边界只到拓扑类`）**逐字零 diff**；全仓零新增 retired 断言 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（新用例的落点即该测试文件；断言面自身由本章用例承接） |
| AC-4 | **反向锚与零 delta**：`spec.md` 的 `:114`「`dev-design-planner` / `code-analyze-planner` SHALL 指示五件事」逐字不变且该段仍列 5 条；`proposal-evaluator.md` / `test-design-*.md` / `code-analyze-planner.md` / 其余角色 md 零 diff；`phase_table.rs` / `finish.rs` / `compose_test.rs` / `archi_knowledge_test.rs` 零 diff | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（反向锚：其余 13 份 md 与装配面零漂移由本章回归用例承接；`spec.md:114` 与逐文件零 diff 见不可测试项 2–3） |
| AC-5 | **零越界与版本**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录；`packages/desktop/package.json` 由 `0.7.42` 变 `0.7.43`、`src-tauri/tauri.conf.json` 与 `src-tauri/Cargo.toml` 零 diff；`.dev-team/architecture/**` 零 diff、`archi_drift` 读数不变（54 / 142、`structuralErrors` 空、`docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41）；`src/types/generated/**` 零 diff | —（`packages/desktop/package.json` 版本行见不可测试项 1；工作区与仓库读数见不可测试项 4；装配面与其余 13 份 md 零 diff 由本章回归用例承接） |

> **覆盖方式归处**（表下注记；实质判据一律在 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → 「六串在场」「零跨相位指路」两个条目（六串逐条在场 + 四串零命中）。
> - **AC-3** → 「六串在场」「新增用例与既有三条守卫」「零旧立场与零retired」三个条目（新用例断言六串、追加位置与既有三条零 diff、新用例体零 retired）；「全仓零新增 retired 断言」另由其余测试文件零 diff 兜底（见不可测试项 3）。
> - **AC-4** → 「零跨相位指路」「零archi工具名」「零路径模板与零字段形态行」「零旧立场与零retired」「装配面与矩阵零漂移」五个条目（反向锚回归）；`spec.md:114` 与逐文件 `git diff` 见不可测试项 2–3。
> - **AC-2 / AC-5** 的规格文本形态、版本行、工作区读数无单元测试落点，见 `## 不可测试项` 1–4。

---

## 单元测试

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件是本 change 的唯一被测文本面（`proposal-planner.md` 由 40 行变 41 行，其余 40 行逐字不变；新增的只有约束节一条 bullet）。新增用例 `提案规划者测试范围按模块计量` 追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后，形成「拓扑 / 契约资产 / 自查边界 / 测试范围」四条相邻的 proposal 纪律锚；断言集 = AC-1 的六串（同源清单），零 retired（D-3 / D-9）。既有守卫对新 bullet 构成一组**反向约束**，本章的回归用例即它们的复跑锚：

- `提案规划者只写拓扑且两条禁令在场`（`:4986`）：四串拓扑纪律 + 四条 retired（`契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 ``）+ `dev-design` / `测试向工作流没有` 零命中。
- `提案规划者契约资产清单责任`（`:5204`）：`lines().find(|line| line.contains("架构契约资产清单"))` 取首个命中，再核 7 个 piece。
- `提案规划者自查边界只到拓扑类`（`:5229`）：`lines().find(|line| line.contains("自查边界"))` 取首个命中，再核 7 个 piece。
- `提案planner工具行读四写两`（`:3956`）与 `读五件`（`:4290`，`!proposal.contains("archi_api")`）。
- `三份写权planner零形态长表与零路径模板`（`:4246`）：全文零 8 类「键 = 值」形态行、零 `.dev-team` / `.dev-team/architecture/`。
- `起草相位工具行零死指代与路径模板`（`:4644`）：`line_with("proposal-planner", "`archi_generate`")` 取**首个**命中行（当前命中 `:36` 两条禁令行）。
- `起草相位md责任句零手拼路径`（`:4725`）：以 `split('。')` 取含「理由文档的落点」的句段，新 bullet 自成一句、不含该串。

落点说明：本条为**文件级（被迫降级）**——`Backend.Core.Workflow` 入口未声明、接口定义不在盘（见头部注记），故左侧写源文件路径；测试文件沿用既有 sidecar `write/phase_table_test.rs`（`design.md`「测试文件」表指定，与既有三条 proposal 用例同区同式）。

#### 待测功能

<!-- 该模块无契约面且 design.md 未声明公共函数 / API 变更（`assets.interface.present = false`；design.md 的「公共函数 / API」子表明记不适用）。以下条目取自 design.md 的「prompt 文本契约（needle 表）」——design 明写它是「本 change 的接触面」「断言与正文的同源锚」；未 grep 源文件导出声明，未虚构条目。 -->

- 六串在场(): 约束节新增 bullet 逐字含 `以**模块**为计量单位` / `接口协议` / `` `模块 -> 文件` 二级从属 `` / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级`（AC-1 六串、`design.md` needle 表「必含」列；新增用例逐条 `contains`）
- 新增用例与既有三条守卫(): `phase_table_test.rs` 含 `fn 提案规划者测试范围按模块计量()` 恰 1 处并断言六串、追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后、体内零 retired；既有三条用例（`:4986` / `:5204` / `:5229`）逐字零 diff，定位串 `架构契约资产清单` / `自查边界` 仍各恰 1 处
- 零跨相位指路(): 全文零 `dev-design` / `相位落地` / `后续相位` / `backtrack` / `测试向工作流没有`（AC-1 后半；新 bullet 不引入）
- 零archi工具名(): 全文 `archi_api` 零命中（`读五件` / `archi工具引用与注入矩阵逐文件一致`）；`archi_generate` 全文仅 `:36` 两条禁令行一处（现行断言取首个命中，计数由 `git diff` 核对）；新 bullet 行零任何 `archi_` 字样（逐字定稿 + `git diff`）
- 零路径模板与零字段形态行(): 全文零 `.dev-team` / `.dev-team/architecture/` 与 8 类「键 = 值」形态行（`kind = "` / `api = "` / `gate = "` / `path = [` / `entry = "` / `doc = "` / `summary = "` / `metadata = {`，`三份写权planner零形态长表与零路径模板`）；`architecture/models` / `models/` 在「理由文档的落点」句段内零命中（`起草相位md责任句零手拼路径`），全文实测亦零
- 零旧立场与零retired(): 既有四条 retired 串与 `stale_stances()` 三串仍零命中；新增用例体只做六条正向 `assert!(text.contains(...))`，零 `!text.contains(` 反向断言、零 `retired` 标识（D-3 / AC-3）
- 装配面与矩阵零漂移(): `prompt_names()` 仍 14 份、`phase_table("requirement")` 12 条内嵌 prompt 与盘面 md 逐字一致、`ARCHI_PROMPT_MATRIX` 8 行 × 5 维不变且 `proposal-planner` 仍 `[true, true, false, true, true]`（AC-4 反向锚的回归面）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 六串在场 | 正向 | `prompt_text("proposal-planner")` 对 AC-1 六串逐条 `contains`；新增用例 `提案规划者测试范围按模块计量` 全绿（六串逐字取自 `design.md` needle 表） | 新增 |
| 六串在场 | 异常 | 任一串被删除 / 改写 / 拆行 ⇒ 该条 `contains` 为假，`assert!` 带串名红（如删 `退回按文件计`、把 `不展开到操作 / 类型级` 的 ` / ` 写成 `/`） | 新增 |
| 六串在场 | 边界 | 串形逐字：`以**模块**为计量单位` 的 `**` 强调符、`` `模块 -> 文件` `` 的两侧反引号与 `->` 两侧空格、`不展开到操作 / 类型级` 的 ` / ` 两侧空格；去反引号 / 去空格 / 改 `→` 的变体不满足 | 新增 |
| 六串在场 | 边界 | 六串均为非空字面量（`""` 不在断言集，空 needle 的 `contains` 恒真不构成假绿）；`contains` 在 41 行全文上执行，bullet 单行长文本不被截断 | 新增 |
| 六串在场 | 异常 | `prompt_text("proposal-planner")` 读盘失败 ⇒ `panic`；bullet 行缺失 ⇒ 六条 `contains` 逐条红（`None` 面不落成空串相等） | 新增 |
| 新增用例与既有三条守卫 | 正向 | `phase_table_test.rs` 全文 `fn 提案规划者测试范围按模块计量(` 恰 1 处；用例体（`fn …` 至下一个 `\n}` 切片）内六串逐条在场；追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后 | 新增 |
| 新增用例与既有三条守卫 | 异常 | 同名用例出现 2 处，或新用例被放到 `提案规划者契约资产清单责任` 之前 / 文件其他段 ⇒ 四条 proposal 纪律锚的相邻性被破坏（`git diff` / 代码审读核对） | 新增 |
| 新增用例与既有三条守卫 | 边界 | 新用例体只含六条正向 `assert!(text.contains(...))`，零 `!text.contains(` 反向断言、零 `retired` 标识（D-3；代码审读） | 新增 |
| 新增用例与既有三条守卫 | 正向 | 既有三条用例名逐条在场、复跑绿：`:4986` 四串拓扑纪律 + 四条 retired，`:5204` 的 7 个 piece，`:5229` 的 7 个 piece 逐字不变 | 回归 |
| 新增用例与既有三条守卫 | 异常 | 新 bullet 若含 `架构契约资产清单` / `自查边界` ⇒ 定位串命中数 > 1、违反「新 bullet 不含三处定位串」的相容性约束；既有 `lines().find` 仍取更早的首次命中，故该约束由代码审读 / `git diff` 核对，不依赖既有用例变红 | 回归 |
| 新增用例与既有三条守卫 | 边界 | 新用例插入后既有用例行号不变（`:4986` / `:5204` / `:5229`）；`git diff` 该文件只显示一处新增块（+N / -0） | 新增 |
| 零跨相位指路 | 异常 | 全文零 `dev-design` / `相位落地` / `后续相位` / `backtrack` / `测试向工作流没有`（AC-1 后半；新 bullet 不引入） | 回归 |
| 零跨相位指路 | 正向 | `角色md零跨相位落地指路` 复跑：14 份 × 四串零命中；`提案规划者只写拓扑且两条禁令在场` 的 `dev-design` / `测试向工作流没有` 零命中仍绿 | 回归 |
| 零跨相位指路 | 边界 | 新 bullet 的「本相位只定范围粒度」不构成跨相位指路；`split('。')` 中含「理由文档的落点」的句段仍止于「（导出名归接口定义）」（`起草相位md责任句零手拼路径` 复跑） | 回归 |
| 零archi工具名 | 异常 | 全文 `archi_api` 零命中（`读五件` / `archi工具引用与注入矩阵逐文件一致` 复跑）；新 bullet 若点名 `archi_api` 即红 | 回归 |
| 零archi工具名 | 边界 | `archi_generate` 全文仅 `:36` 两条禁令行一处（`line_with("proposal-planner", "`archi_generate`")` 首个命中仍是该行；计数由 `git diff` 核对）；新 bullet 行零 `archi_` 字样 | 回归 |
| 零archi工具名 | 异常 | 新 bullet 若引入 `archi_generate`，无既有断言单独捕获（全文合法出现一次）⇒ 由 design 的逐字定稿 + `git diff` 人工核对兜底（不可测试项 3） | 回归 |
| 零路径模板与零字段形态行 | 异常 | `三份写权planner零形态长表与零路径模板` 复跑：`proposal-planner` 全文零 8 类「键 = 值」行、零 `.dev-team` / `.dev-team/architecture/` | 回归 |
| 零路径模板与零字段形态行 | 边界 | `architecture/models` / `models/` 在「理由文档的落点」句段内零命中（`起草相位md责任句零手拼路径`），全文实测亦零；新 bullet 全用自然语言，零路径模板 | 回归 |
| 零路径模板与零字段形态行 | 异常 | 若新 bullet 写入 `.dev-team` 或 `- kind = "` 形态行 ⇒ 上述回归红 | 回归 |
| 零旧立场与零retired | 异常 | 四条 retired（`契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 ``）全文零命中（`提案规划者只写拓扑且两条禁令在场` 复跑） | 回归 |
| 零旧立场与零retired | 异常 | `stale_stances()` 三串（`无专用写工具` / `不设专用写工具` / `MUST NOT 存在专用写`）全文零命中（`写权相位三处含写面与自查` 复跑） | 回归 |
| 零旧立场与零retired | 边界 | 新用例体零 retired / 零反向断言（D-3；代码审读） | 新增 |
| 装配面与矩阵零漂移 | 正向 | `装配面include_str逐字不变且工具面不落prompt` 复跑：`prompt_names()` 14 份、`phase_table("requirement")` 12 条内嵌 prompt（5 执行 + 7 评估）与盘面 md 逐字一致 | 回归 |
| 装配面与矩阵零漂移 | 异常 | 改 md 未重编 / 重编未改 md ⇒ 内嵌常量与盘面文本不一致，「盘面 14 份中存在与内嵌常量逐字相等的文本」为假即红并打印该 prompt | 回归 |
| 装配面与矩阵零漂移 | 边界 | `ARCHI_PROMPT_MATRIX` 8 行 × 5 维不变，`proposal-planner` 仍 `[true, true, false, true, true]`；`archi工具引用与注入矩阵逐文件一致` / `三工具名并集与矩阵一致` 复跑 | 回归 |

> **参数类型边界映射落点**（被测面是静态 md 文本与固定六元素字符串列表，无 int / bool / dict / float 入参）：`str` 的 `""` → 六串均为非空字面量、空 needle 不在断言集；超长 → 41 行全文读取 + bullet 单行长文本不截断；特殊字符 → `**` / 反引号 / `->` / ` / ` 逐字；`None` → 串或行缺失走 `assert!` 红 / `unwrap_or_else(panic)`。`list` 的 `[]` / 单元素 / 六元素 → 断言集为固定六元素字面量，空列表（恒真）与单元素（漏 5 串）均不是设计形态。`Optional[T]` / `Enum` / `bool` / `int` / `float` / `dict` 不适用。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`prompt_text(name)` 经 `std::fs::read_to_string` 读真实产品文件（`prompts_dir()` 由 `env!("CARGO_MANIFEST_DIR")` 派生 + `src/prompts`）；断言面即被测文本本身，替换数据源会让「正文 ↔ 断言」对拍失去意义 | 全部用例 |
| `include_str!` 装配常量 | 不 mock：以真实 `phase_table("requirement")` 的内嵌文本与真实读盘文本逐字对拍（两侧都是产品字节；插桩后无法暴露「改 md 未重编 / 重编未改 md」的漂移） | 装配面与矩阵零漂移 |

---

## 不可测试项

1. **`packages/desktop/package.json` 的版本行（`0.7.42` → `0.7.43`，AC-5；`design.md` 的 `### 无归属`）**：该文件是包清单，零可执行导出、零可解析测试路径。全仓零版本值断言——`packages/desktop/src-tauri/crates/infra/checks/src/mutation/cargo_mutants_test.rs` 的 `tauri_config覆盖_相对版本路径解析为字面值` 只用临时夹具（自造 `0.6.11` / 缺文件）覆盖 `tauri.conf.json` 的 `"../package.json"` 相对路径**解析逻辑**，不锚本仓具体版本值；Rust 与前端两侧零 `0.7.42` / `0.7.43` 字面断言。核对面为 `git diff`：该行 +1 patch，`src-tauri/tauri.conf.json` 仍 `"version": "../package.json"`、`src-tauri/Cargo.toml` 的 crate 版本行逐字不变。
2. **`specs/desktop-phase-prompts/spec.md` 的 delta 形态（AC-2）与反向锚 `:114`（AC-4 后半）**：能力目录数 == 1、单 `## MODIFIED Requirements` 块、requirement 标题与基线 `:73` 逐字一致、每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`、delta requirement 段 `:15`–`:189` 内 22 条 `#### Scenario:`（基线 21 条，新增 1 条）、delta 另含 `## Module Contract`（`:191`）、`#### Scenario:` 标记恰 4 个 `#`、与基线 `:73`–`:240` 对拍 diff 恰三处（`:107` 计数 `五件事`→`七件事`；新第 6 条「测试范围的计量单位」+ 原第 6 条「自查」顺延第 7 条；新增 `#### Scenario: 测试范围按模块计量`）、`:114`「`dev-design-planner` / `code-analyze-planner` SHALL 指示五件事」逐字不变且该段仍列 5 条（与 `:107` 形近，MUST NOT 被顺手改）。本仓无 openspec 形态校验器执行门禁，核对面为人工逐行 `diff` / 计数；`openspec/specs/**` 基线零 diff（delta-only，`git status --porcelain` 该前缀零行）；计数串实测不入测试面（`phase_table_test.rs` / `finish_test.rs` 等零 `五件事` / `七件事` / `指示五` 命中）⇒ 该修正零代码随动。
3. **AC-4 的代码侧零 diff 面与 AC-1 的条款落点 / 行数**：`.../workflow/src/write/phase_table.rs`（14 条 `include_str!` 字面路径逐字不变）、`.../orchestration/src/finish.rs` / `finish_test.rs` / `prompt_test.rs`、`.../infra/agent/src/compose.rs` / `compose_test.rs` / `archi_knowledge_test.rs`，以及包括 `proposal-evaluator.md` / `test-design-planner.md` / `test-design-evaluator.md` / `code-analyze-planner.md` 在内的其余 13 份角色 md 的逐文件零 diff——属 `git diff --stat` 销账面，非单元测试面。条款落点：`proposal-planner.md` 由 40 行变 41 行，新 bullet 落在原 `:39`「理由文档的落点」与原 `:40`「叙事内容用简体中文」之间（插入后为 `:40`，语言纪律行后移至 `:41`），`:20` / `:34`–`:39` / `:41` 逐字不变（`:41` 仅行号后移）——同样只由 `git diff` 核对。单测面的代理是既有断言复跑：`装配面include_str逐字不变且工具面不落prompt`（`:3276`）、`archi工具引用与注入矩阵逐文件一致`（`:3045`）、`三工具名并集与矩阵一致`（`:3166`）、`起草相位零失效绝对表述`（`:4705`）、`锁定侧prompt零写工具名且零旧立场`（`:4025`）、`两起草相位生成三句同源`（`:4389`）、`evaluator语料逐份项数与id序列守卫`（`:3410`）、`finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料`（`:186`），以及 `compose_test.rs` 的工具集合断言 / `archi_knowledge_test.rs` 的骨架断言。注意：这些是行为回归代理，**不证明**零 diff；零 diff 本身只由 `git diff` 判定。新增 bullet 若引入 `archi_generate`，既有断言不会单独捕获（全文合法出现一次），由 design 的逐字定稿 + `git diff` 人工核对兜底（D-9 已定断言集不扩）。
4. **AC-5 的工作区与仓库读数面**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录、`.dev-team/architecture/**` 零 diff、`archi_drift` 读数不变（54 元素 / 142 关系 / `structuralErrors` 空 / `docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41 / `apiUndeclared` 4）、`src/types/generated/**` 与 `src-tauri/src/bindings/**` 零 diff——均为仓库 / 工作区读数（含架构工具现算结果），非单元测试面。
5. **`Backend.Core.Workflow` 的架构契约资产缺失与入口未声明（既有债，本 change 零产出 —— T11 的核对对象）**：① 模型声明 `.dev-team/architecture/graph/model/*.toml` **在盘**且本 change 零改动（`archi_module` 读得 `modelFile = .dev-team/architecture/graph/model/02-backend-core.toml:22`、`kind = package`、`gate = off`）；② 接口定义 `.dev-team/architecture/models/Backend/Core/Workflow.schema.json` **不在盘**（`assets.interface.present = false`，`schemaMissing` 33 之一）；③ 模块文档 `.dev-team/architecture/models/Backend/Core/Workflow.md` **不在盘**（`assets.doc.present = false`，`docMissing` 35 之一）；④ `entry = null`（`resolvedEntry.absence = "undeclared"`，`apiEntryMissing` 41/48 之一）；模型 `api` 读数虽为 `declared`，但 `api.status = none` 且接口定义不在盘，不构成有效契约。proposal「架构契约资产」表与 design D-5 明记本 change **零产出且 MUST NOT 新建**（新建会改动 `repo-archi-model` 的冻结读数，与独立治理轮的账混在一起）。按 T11 的「路径在盘」核对口径，②③ 是缺失事实，**评估按缺失判 fail**；本相位如实登记，**不以任何检查工具承接**（检查工具不产出契约资产），也不自行补建。因此该模块**无契约面**：`#### 待测功能` 无法从接口面派生（退回 `design.md` 的 needle 表），全部章节按文件级出（零模块级章节、零 op / 具名类型条目）。**建议上游补入口**（显式 `entry` 或 `entry = "none"`），本相位不自补模型声明。
6. **生成物 `.i.rs` / `.i.ts` 与其读数不进本相位取数面**：接口定义零变化 ⇒ 生成物逐字节不变（`archi_api check` 的 `mismatched` / `orphaned` / `missing` 三类差异实测全空），本相位 MUST NOT 调 `archi_generate`；核对面为 `git diff`（AC-5），无单元测试落点。
7. **本 change 的跨模块组合面：无**：`proposal-planner.md` 经 `phase_table.rs` 的 `include_str!` 装配后被 `infra::agent` 的挂载清单注入消费，但本 change 对装配式、注入矩阵、清单派生（`finish.rs` 的 `checklist_entries`）零改动 ⇒ 零新增组合链路、零跨模块组合用例；不新建集成测试章节，也不在本相位补「proposal 是否真按模块写」的行为判据（proposal R2 / R6：本 change 只做静态验收，实跑观察归下一次 test-only 运行）。
