# 测试设计: proposal-test-file-granularity

> **输入**: 本目录 `proposal.md`（5 条 AC + 「变更范围」三张表 + 「架构契约资产」表 + R1–R11）、`design.md`（C1–C6 / D-1–D-9 / `### 模块 Backend.Core.Workflow` / `### 无归属` 四条 / 「prompt 文本契约（needle 表）」/ Q-1–Q-6）、`specs/desktop-phase-prompts/spec.md`（MODIFIED ×1，delta 内 22 条 scenario）、`reports/baseline/summary.json`（基线 11679 passed / 0 failed）。
> **范围**: 只设计单元测试范围与断言面；不写测试命令细节。设计期只判**契约面覆盖**这一静态事实；覆盖率归因是执行期事实、归执行期决策步，MUST NOT 写进本文。`cargo fmt` / `cargo clippy` / `cargo nextest` / `git diff` / `git status --porcelain` / `archi_drift` 复读等机械步骤由桌面端执行，本文不复制命令串。
> **性质**: 纯 prompt 文本 + 静态断言的**计量单位换面**。零代码逻辑、零 DTO、零 IPC、零跨模块链路；被测面是**编译期内嵌的 md 文本**（`.../workflow/src/prompts/proposal-planner.md`，经 `.../workflow/src/write/phase_table.rs` 的 14 条 `include_str!`（`:79`–`:92`）装配）与**断言文件**（`.../workflow/src/write/phase_table_test.rs`）；用例一律是「正文 needle 在场 / 纪律串零命中 / 既有守卫仍绿」三类静态断言。
> **本 change 的分组（取自 `design.md` 变更清单）**: ① `Backend.Core.Workflow`（`kind = package`、`path = ./packages/desktop/src-tauri/crates/core/workflow/`、**入口已声明**为 `.../src/lib.rs`、修改意图 `修改行为`）——「修改文件」= `prompts/proposal-planner.md`（约束节 +1 条 bullet）、「测试文件」= `write/phase_table_test.rs`（新增 1 条用例）；② `### 无归属` 四条 = `packages/desktop/package.json`（版本 patch）、`.dev-team/architecture/graph/model/02-backend-core.toml`（`entry` +1 行）、`.dev-team/architecture/models/Backend/Core/Workflow.schema.json`（新增）、`.dev-team/architecture/models/Backend/Core/Workflow.md`（新增）。删除文件：无。
> **测试框架与测区（实测）**: `packages/desktop` 为 Tauri 2 + React 19；后端是 Rust workspace，测试运行器为 `cargo nextest`（配置在 `packages/desktop/src-tauri/.config/nextest.toml`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息，读盘走 `std::fs::read_to_string`。crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（`.../write/mod.rs:70` 的 `mod phase_table_test;`）。前端 `vp test` 测区与本 change 无交集（零 `.ts` / `.tsx` 改动、`src/types/generated/**` 零 diff）。基线 `reports/baseline/summary.json` = 11679 passed / 0 failed。
> **粒度判定（两个正交判据，取数为本相位实测）**: ① **契约面**——`archi_module Backend.Core.Workflow` 读数 `api = declared`、`assets.interface.present = true`（`Backend/Core/Workflow.schema.json` 426 B），但 `ops = []` / `types = []` / `reexports = []`（`$defs {}` + `properties {}`），摘要自述「接口面留白（schema 在盘且无 op / 无类型）」⇒ **无有效契约**（有效契约 = 接口定义可解析且有 op 或具名类型）；`design.md` 的「公共函数 / API」子表明记「不适用——本 change 零导出面」⇒ 无公共 API 表。② **入口**——`entry = ./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`，`resolvedEntry` 为「可用」（`.dev-team/architecture/graph/model/02-backend-core.toml:27` 在案）。按映射表取「**模块（入口已声明）/ 无契约也无 API 表 ⇒ 文件级（降级）**」：测试面 = 文件公开面，落点按文件约定 ⇒ 本章**只有一个文件级章节、零模块级章节**，且 `待测功能` 不含任何 op / 具名类型条目（ops 0 / types 0，契约面覆盖判据是本相位空集成立，不存在漏项）。
> **左侧为什么是源文件路径**: 本模块入口虽已声明，但无有效契约（接口面留白）⇒ 不满足「模块级章节」的两行判据；按「无契约也无 API 表」行降级为文件级，左侧写源文件路径。**不是**「入口未声明」的被迫降级（该状态已由 design C5 的登记定稿消除），也 MUST NOT 因此补出模块级章节。源文件只取「修改文件」子表中的 `prompts/proposal-planner.md`——`write/phase_table_test.rs` 是测试文件本体，不作被测试单元拆分。
> **`#### 待测功能` 取值口径**: 该模块无契约面 ⇒ 无 op / 具名类型可派生；`design.md` 的「公共函数 / API」子表为空集（合规空集）。但同一份 `design.md` 另立**「prompt 文本契约（needle 表 —— 断言与正文的同源锚）」**，明写它是「本 change 的『接触面』」「断言与正文的同源锚」，AC-1 给出同一组六串清单，D-9 明定断言集与该表逐字一致。被测文件是被 `include_str!` 内嵌的静态文本，其公开面即交给 agent 的正文 ⇒ 本设计以该表 + 相邻守卫约束为派生源，**MUST NOT** grep 源文件导出声明、**MUST NOT** 虚构条目；断言集 MUST NOT 超出同源清单（`接口协议` 取裸形态，不追加 `以该模块的**接口协议**为表述口` 一类更强形态；新增用例只做六条正向 needle、零 retired，D-3）。
> **契约资产核对（proposal「架构契约资产」表逐行，按现状实读）**: ① 模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml` **在盘**，本 change 的登记定稿是 `Backend.Core.Workflow` 增加 `entry` 一行（`:27`），`path` / `kind` / `status` / 关系零改动；② 接口定义 `.dev-team/architecture/models/Backend/Core/Workflow.schema.json` **在盘**（426 B，留白空 schema：`$defs {}` + `properties {}`）；③ 模块文档 `.dev-team/architecture/models/Backend/Core/Workflow.md` **在盘**（6391 B / 76 行，五段标题「职能 / 承载理由 / 不变量 / 契约面 / 不归它管」）；④ 生成物 `.i.rs` / `.i.ts` 零变化。②③ 与 ① 的 `entry` 属 design C5 的落定内容，proposal 原文的「不在盘且零产出 / 零改动」按 design Q-5 的替代口径读（差异由 design C5 与 tasks §5 记账）。AC-1 的 `接口协议` 是 prompt 正文的裸串 needle（验收动作是读该 md 逐串核对），**不是**「该模块的接口协议必须落到 schema」的要求；接口面留白导致的导出面债（52 个 external 导出，`apiUndeclared` 一条 warn）与生成物（`lib.i.rs` 未生成）按 design「边界」留给独立治理轮，不进本相位取数面。
> **验收范围表形态**: 3 列 `AC ID | 验收条件 | 被测文件或模块`（模板固定，MUST NOT 加列）。第三列写「源文件 -> 测试文件」映射对（全路径相对项目根）；无单元测试面的 AC 落 `—（见不可测试项 N）`。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 5 条 AC（AC-1…AC-5）。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **prompt 条款（实现文件 1）**：`prompts/proposal-planner.md` 的约束节含六串——`以**模块**为计量单位`、`接口协议`、`模块 -> 文件` 二级从属、`不按源文件的公开导出逐条铺开`、`退回按文件计`、`不展开到操作 / 类型级`；且全篇四串零命中：`dev-design`、`相位落地`、`后续相位`、`backtrack` | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-2 | **spec delta 形态**：`specs/` 恰 1 个能力目录（`desktop-phase-prompts`）；该 delta 只有一个 `## MODIFIED Requirements` 块，requirement 标题与基线 `:73` 逐字一致；与基线 `:73`–`:240` 对拍，**diff 恰三处**（计数 `五件事`→`七件事`、新第 6 条 + 自查顺延第 7 条、新 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；其余段落与 21 条既有 scenario 逐字保留（delta 内共 22 条） | —（规格文本形态核对，见不可测试项 2） |
| AC-3 | **静态断言（测试文件 1）**：`phase_table_test.rs` 新增用例 `提案规划者测试范围按模块计量` 在场且断言六串；既有三条用例（`提案规划者只写拓扑且两条禁令在场` / `提案规划者契约资产清单责任` / `提案规划者自查边界只到拓扑类`）**逐字零 diff**；全仓零新增 retired 断言 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（新用例落点即该测试文件；断言面自身由本章用例承接） |
| AC-4 | **反向锚与零 delta**：`spec.md` 的 `:114`「`dev-design-planner` / `code-analyze-planner` SHALL 指示五件事」逐字不变且该段仍列 5 条；`proposal-evaluator.md` / `test-design-*.md` / `code-analyze-planner.md` / 其余角色 md 零 diff；`phase_table.rs` / `finish.rs` / `compose_test.rs` / `archi_knowledge_test.rs` 零 diff | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（反向锚：其余 13 份 md 与装配面零漂移由本章回归用例承接；`spec.md` 反向锚与逐文件零 diff 见不可测试项 2–3） |
| AC-5 | **零越界与版本**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录；`packages/desktop/package.json` 由 `0.7.42` 变 `0.7.43`、`src-tauri/tauri.conf.json` 与 `src-tauri/Cargo.toml` 零 diff；`.dev-team/architecture/**` 零 diff、`archi_drift` 读数不变（54 / 142、`structuralErrors` 空、`docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41）；`src/types/generated/**` 零 diff | —（版本行见不可测试项 1；工作区与读数见不可测试项 4；登记与契约面见不可测试项 5） |

> **覆盖方式归处**（表下注记；实质判据一律在 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → 「六串在场」「零跨相位指路」两个条目（六串逐条在场 + 四串零命中）。
> - **AC-3** → 「六串在场」「新增用例与既有三条守卫」「零旧立场与零retired」三个条目（新用例断言六串、追加位置与既有三条零 diff、新用例体零 retired）；「全仓零新增 retired 断言」另由其余测试文件零 diff 兜底（见不可测试项 3）。
> - **AC-4** → 「零跨相位指路」「零archi工具名」「零路径模板与零字段形态行」「零旧立场与零retired」「装配面与矩阵零漂移」五个条目（反向锚回归）；`spec.md` 反向锚与逐文件 `git diff` 见不可测试项 2–3。
> - **AC-2 / AC-5** 的规格文本形态、版本行、工作区与读数无单元测试落点，见 `## 不可测试项` 1–5。

---

## 单元测试

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件是本 change 的唯一被测文本面（`proposal-planner.md` 由 40 行变 41 行，其余 40 行逐字不变；新增的只有约束节一条 bullet，现落 `:40`）。新增用例 `提案规划者测试范围按模块计量` 追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后，形成「拓扑 / 契约资产 / 自查边界 / 测试范围」四条相邻的 proposal 纪律锚；断言集 = AC-1 的六串（同源清单），零 retired（D-3 / D-9）。既有守卫对新 bullet 构成一组**反向约束**，本章的回归用例即它们的复跑锚：

- `提案规划者只写拓扑且两条禁令在场`（`:4986`）：四串拓扑纪律 + 四条 retired（`契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 ``）+ `dev-design` / 测试向工作流的零命中。
- `提案规划者契约资产清单责任`（`:5204`）：`lines().find(|line| line.contains("架构契约资产清单"))` 取首个命中（现落 `:20`），再核 7 个 piece。
- `提案规划者自查边界只到拓扑类`（`:5229`）：`lines().find(|line| line.contains("自查边界"))` 取首个命中（现落 `:38`），再核 7 个 piece。
- `提案planner工具行读四写两`（`:3956`）：工具行四读两写，且该行零 `archi_api`；`proposal-planner` 全文亦零 `archi_api`。
- `三份写权planner零形态长表与零路径模板`（`:4246`）：全文零 8 类「键 = 值」形态行、零 `.dev-team/architecture/` / `.dev-team`。
- `起草相位工具行零死指代与路径模板`（`:4644`）：`line_with("proposal-planner", "`archi_generate`")` 取**首个**命中行（现命中 `:36` 两条禁令行）。
- `起草相位md责任句零手拼路径`（`:4725`）：以 `split('。')` 取含「理由文档的落点」的句段，新 bullet 自成一句、不含该串。
- `角色md零跨相位落地指路`（`:5016`）：14 份 md × `相位落地` / `后续相位` / `测试向工作流没有` / `backtrack` 零命中。
- `写权相位三处含写面与自查`（`:3750`）：三块写权 planner 的 `stale_stances()` 三串零命中 + 写面句在场。
- `装配面include_str逐字不变且工具面不落prompt`（`:3276`）/ `archi工具引用与注入矩阵逐文件一致`（`:3045`）/ `三工具名并集与矩阵一致`（`:3166`）：装配常量与盘面 md 逐字对拍、矩阵 8 行 × 5 维。

落点说明：本条为**文件级（降级）**——模块入口已声明但接口面留白（ops 0 / types 0）⇒ 无有效契约（见头部粒度判定），故左侧写源文件路径；测试文件沿用既有 sidecar `write/phase_table_test.rs`（`design.md`「测试文件」表指定，与既有三条 proposal 用例同区同式）。

#### 待测功能

<!-- 该模块无契约面（接口定义在盘但留白：ops 0 / types 0），design.md 的「公共函数 / API」子表为空集。以下条目取自 design.md 的「prompt 文本契约（needle 表）」——design 明写它是「本 change 的接触面」「断言与正文的同源锚」，D-9 定断言集与该表逐字一致；未 grep 源文件导出声明，未虚构条目。 -->

- 六串在场(): 约束节新增 bullet（`:40`）逐字含 `以**模块**为计量单位` / `接口协议` / `` `模块 -> 文件` 二级从属 `` / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级`（AC-1 六串、`design.md` needle 表「必含」列；新增用例逐条 `contains`）
- 新增用例与既有三条守卫(): `phase_table_test.rs` 含 `fn 提案规划者测试范围按模块计量()` 恰 1 处并断言六串、追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后、体内零 retired；既有三条用例（`:4986` / `:5204` / `:5229`）逐字零 diff，定位串 `架构契约资产清单`（`:20`）/ `自查边界`（`:38`）仍各恰 1 处
- 零跨相位指路(): 全文零 `dev-design` / `相位落地` / `后续相位` / `backtrack` / `测试向工作流没有`（AC-1 后半；新 bullet 不引入）
- 零archi工具名(): 全文 `archi_api` 零命中（`提案planner工具行读四写两` / 矩阵逐文件对拍）；`archi_generate` 全文仅 `:36` 两条禁令行一处（`line_with` 取首个命中）；新 bullet 行零任何 `archi_` 字样（逐字定稿 + `git diff`）
- 零路径模板与零字段形态行(): 全文零 `.dev-team` / `.dev-team/architecture/` 与 8 类「键 = 值」形态行（`kind = "` / `api = "` / `gate = "` / `path = [` / `entry = "` / `doc = "` / `summary = "` / `metadata = {`，`三份写权planner零形态长表与零路径模板`）；`architecture/models` / `models/` 在「理由文档的落点」句段内零命中（`起草相位md责任句零手拼路径`），全文实测亦零
- 零旧立场与零retired(): 既有四条 retired 串与 `stale_stances()` 三串仍零命中；新增用例体只做六条正向 `assert!(text.contains(..))`，零 `!text.contains(` 反向断言、零 `retired` 标识（D-3 / AC-3）
- 装配面与矩阵零漂移(): `prompt_names()` 仍 14 份、`phase_table("requirement")` 的 12 条内嵌 prompt（5 执行 + 7 评估）与盘面 md 逐字相等且去重后无重复引用、`ARCHI_PROMPT_MATRIX` 8 行 × 5 维不变且 `proposal-planner` 仍 `[true, true, false, true, true]`（AC-4 反向锚的回归面）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 六串在场 | 正向 | `prompt_text("proposal-planner")` 对 AC-1 六串逐条 `contains`；新增用例 `提案规划者测试范围按模块计量`（`:5253`）在盘且全绿（六串逐字取自 `design.md` needle 表） | 新增 |
| 六串在场 | 异常 | 任一串被删除 / 改写 / 拆行 ⇒ 该条 `contains` 为假，`assert!(text.contains(needle), "测试范围计量条款缺「{needle}」")` 红并打印串名（如删 `退回按文件计`、把 `不展开到操作 / 类型级` 的 ` / ` 写成 `/`） | 新增 |
| 六串在场 | 边界 | 串形逐字：`以**模块**为计量单位` 的 `**` 强调符、`` `模块 -> 文件` `` 的两侧反引号与 `->` 两侧空格、`不展开到操作 / 类型级` 的 ` / ` 两侧空格；去反引号 / 去空格 / 改 `→` 的变体不满足 | 新增 |
| 六串在场 | 边界 | 六串均为非空字面量（`""` 不在断言集——空 needle 的 `contains` 恒真不构成假绿）；`contains` 在 41 行全文上执行（`read_to_string` 全量读），bullet 单行长文本不被截断 | 新增 |
| 六串在场 | 异常 | `prompt_text("proposal-planner")` 读盘失败 ⇒ `unwrap_or_else(panic!)` 红；bullet 行整体缺失 ⇒ 六条 `contains` 逐条红（`None` 面不落成空串相等） | 新增 |
| 新增用例与既有三条守卫 | 正向 | `phase_table_test.rs` 全文 `fn 提案规划者测试范围按模块计量(` 恰 1 处；用例体（`fn …` 至下一个 `\n}` 切片）内六串逐条在场；追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后 | 新增 |
| 新增用例与既有三条守卫 | 异常 | 同名用例出现 2 处，或新用例被放到 `提案规划者契约资产清单责任` 之前 / 文件其他段 ⇒ 四条 proposal 纪律锚的相邻性被破坏（`git diff` / 代码审读核对） | 新增 |
| 新增用例与既有三条守卫 | 边界 | 新用例体只含六条正向 `assert!(text.contains(...))`，零 `!text.contains(` 反向断言、零 `retired` 标识（D-3；代码审读） | 新增 |
| 新增用例与既有三条守卫 | 正向 | 既有三条用例名逐条在场、复跑绿：`:4986` 四串拓扑纪律 + 四条 retired，`:5204` 的 7 个 piece，`:5229` 的 7 个 piece 逐字不变 | 回归 |
| 新增用例与既有三条守卫 | 异常 | 新 bullet 若含 `架构契约资产清单` / `自查边界` ⇒ 定位串命中数 > 1、违反「新 bullet 不含三处定位串」的相容性约束；既有 `lines().find` 仍取更早的首次命中，故该约束由代码审读 / `git diff` 核对，不依赖既有用例变红 | 回归 |
| 新增用例与既有三条守卫 | 边界 | 新用例插入后既有用例行号不变（`:4986` / `:5204` / `:5229`）；`git diff` 该文件只显示一处新增块（+19 / -0） | 新增 |
| 零跨相位指路 | 异常 | 全文零 `dev-design` / `相位落地` / `后续相位` / `backtrack` / `测试向工作流没有`（AC-1 后半；新 bullet 不引入） | 回归 |
| 零跨相位指路 | 正向 | `角色md零跨相位落地指路`（`:5016`）复跑：14 份 × 四串零命中；`提案规划者只写拓扑且两条禁令在场` 的 `dev-design` / 测试向工作流的零命中仍绿 | 回归 |
| 零跨相位指路 | 边界 | 新 bullet 的「本相位只定范围粒度」不构成跨相位指路；`split('。')` 中含「理由文档的落点」的句段仍止于「（导出名归接口定义）」（`起草相位md责任句零手拼路径`（`:4725`）复跑） | 回归 |
| 零archi工具名 | 异常 | 全文 `archi_api` 零命中（`提案planner工具行读四写两`（`:3956`）工具行零 `archi_api`；全文实测零）；新 bullet 若点名 `archi_api` 即红 | 回归 |
| 零archi工具名 | 边界 | `archi_generate` 全文仅 `:36` 两条禁令行一处（`line_with("proposal-planner", "`archi_generate`")` 首个命中仍是该行）；新 bullet 行零 `archi_` 字样 | 回归 |
| 零archi工具名 | 异常 | 新 bullet 若引入 `archi_generate`，无既有断言单独捕获（全文合法出现一次）⇒ 由 design 的逐字定稿 + `git diff` 人工核对兜底（不可测试项 3） | 回归 |
| 零路径模板与零字段形态行 | 异常 | `三份写权planner零形态长表与零路径模板`（`:4246`）复跑：`proposal-planner` 全文零 8 类「键 = 值」行、零 `.dev-team/architecture/` / `.dev-team` | 回归 |
| 零路径模板与零字段形态行 | 边界 | `architecture/models` / `models/` 在「理由文档的落点」句段内零命中（`起草相位md责任句零手拼路径`（`:4725`）），全文实测亦零；新 bullet 全用自然语言，零路径模板 | 回归 |
| 零路径模板与零字段形态行 | 异常 | 若新 bullet 写入 `.dev-team` 或 `- kind = "` 形态行 ⇒ 上述回归红 | 回归 |
| 零旧立场与零retired | 异常 | 四条 retired（`契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 ``）全文零命中（`提案规划者只写拓扑且两条禁令在场`（`:4986`）复跑） | 回归 |
| 零旧立场与零retired | 异常 | `stale_stances()` 三串（`无专用写工具` / `不设专用写工具` / `MUST NOT 存在专用写`）全文零命中（`写权相位三处含写面与自查`（`:3750`）复跑） | 回归 |
| 零旧立场与零retired | 边界 | 新用例体零 retired / 零反向断言（D-3；代码审读） | 新增 |
| 装配面与矩阵零漂移 | 正向 | `装配面include_str逐字不变且工具面不落prompt`（`:3276`）复跑：`prompt_names()` 14 份、`phase_table("requirement")` 12 条内嵌 prompt 非空且与盘面 md 逐字相等、去重后无重复 `include_str!` 引用 | 回归 |
| 装配面与矩阵零漂移 | 异常 | 改 md 未重编 / 重编未改 md ⇒ 内嵌常量与盘面文本不一致，「盘面 14 份中存在与内嵌常量逐字相等的文本」为假即红并打印该 prompt | 回归 |
| 装配面与矩阵零漂移 | 边界 | `ARCHI_PROMPT_MATRIX` 8 行 × 5 维不变，`proposal-planner` 仍 `[true, true, false, true, true]`；`archi工具引用与注入矩阵逐文件一致`（`:3045`）/ `三工具名并集与矩阵一致`（`:3166`）复跑 | 回归 |

> **参数类型边界映射落点**（被测面是静态 md 文本与固定六元素字符串列表，无 int / bool / dict / float 入参）：`str` 的 `""` → 六串均为非空字面量、空 needle 不在断言集；超长 → 41 行全文读取 + bullet 单行长文本不截断；特殊字符 → `**` / 反引号 / `->` / ` / ` / 全角标点逐字；`None` → 串或行缺失走 `assert!` 红 / `unwrap_or_else(panic)`。`list` 的 `[]` / 单元素 / 六元素 → 断言集为固定六元素字面量，空列表（恒真）与单元素（漏 5 串）均不是设计形态。`Optional[T]` / `Enum` / `bool` / `int` / `float` / `dict` 不适用。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`prompt_text(name)` 经 `std::fs::read_to_string` 读真实产品文件（`prompts_dir()` 由 `env!("CARGO_MANIFEST_DIR")` 派生 + `src/prompts`）；断言面即被测文本本身，替换数据源会让「正文 ↔ 断言」对拍失去意义 | 全部用例 |
| `include_str!` 装配常量 | 不 mock：以真实 `phase_table("requirement")` 的内嵌文本与真实读盘文本逐字对拍（两侧都是产品字节；插桩后无法暴露「改 md 未重编 / 重编未改 md」的漂移） | 装配面与矩阵零漂移 |

---

## 不可测试项

1. **`packages/desktop/package.json` 的版本行（`0.7.42` → `0.7.43`，AC-5；`design.md` 的 `### 无归属` 第 1 行）**：该文件是包清单，零可执行导出、零可解析测试路径（实测 `version` 已为 `0.7.43`）。全仓零版本值断言——`packages/desktop/src-tauri/crates/infra/checks/src/mutation/cargo_mutants_test.rs` 的 `tauri_config覆盖_相对版本路径解析为字面值` 只用临时夹具（自造 `0.6.11` / 缺文件）覆盖 `tauri.conf.json` 的 `"../package.json"` 相对路径**解析逻辑**，不锚本仓具体版本值；Rust 与前端两侧零 `0.7.42` / `0.7.43` 字面断言。核对面为 `git diff`：该行 +1 patch，`src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（实测 `:4`）、`src-tauri/Cargo.toml` 的 crate 版本行逐字不变。
2. **`specs/desktop-phase-prompts/spec.md` 的 delta 形态（AC-2）与反向锚（AC-4 后半）**：本仓无 openspec 形态校验器执行门禁，核对面为人工逐行 `diff` / 计数。本相位实测读数：`specs/` 恰 1 个能力目录；`## MODIFIED Requirements` 一个块（`:13`）；requirement 标题 `:15` 与基线 `:73` 逐字一致；delta 内 22 条 `#### Scenario:`（含新增 `:154` `测试范围按模块计量`）；delta 另含 `## Module Contract`（`:191`）与断言落点登记（`:211`）；delta 的 `:49` 为「七件事」实列 7 条、`:57` 为「五件事」实列 5 条（反向锚）。**基线已并入同一 delta**（design Q-6）：基线 `openspec/specs/desktop-phase-prompts/spec.md:107` 已是「七件事」，反向锚现落基线 `:115`（proposal 相位读数 `:114`，并入后行号后移 1），新增 scenario 现落基线 `:212` ⇒ AC-2 的「与基线 `:73`–`:240` 对拍 diff 恰三处」不再复现，按 design Q-6 / tasks §2 的口径读作「delta 与基线同文」。计数串实测不入测试面（全仓 Rust `grep` 零 `五件事` / `七件事` / `指示五` / `指示七` 命中）⇒ 该修正零代码随动。`openspec/specs/**` 在本次工作树零 diff（delta-only：并入由前置归档提交完成，本 change 不回滚、不改写基线）。
3. **AC-4 的代码侧零 diff 面与 AC-1 的条款落点**：`.../workflow/src/write/phase_table.rs`（14 条 `include_str!` 字面路径 `:79`–`:92` 逐字不变）、`.../core/orchestration/src/finish.rs` / `finish_test.rs` / `prompt_test.rs`、`.../infra/agent/src/compose.rs` / `compose_test.rs` / `archi_knowledge_test.rs`，以及含 `proposal-evaluator.md` / `test-design-planner.md` / `test-design-evaluator.md` / `code-analyze-planner.md` 在内的其余 13 份角色 md 的逐文件零 diff——属 `git diff --stat` 销账面，非单元测试面。条款落点实测：`proposal-planner.md` 41 行，新 bullet 落 `:40`（原 `:39`「理由文档的落点」与原 `:41`「叙事内容用简体中文」之间；语言纪律行由 `:40` 后移至 `:41`），`:20` / `:34`–`:39` 逐字不变——同样只由 `git diff` 核对。单测面的代理是既有断言复跑：`装配面include_str逐字不变且工具面不落prompt`（`:3276`）、`archi工具引用与注入矩阵逐文件一致`（`:3045`）、`三工具名并集与矩阵一致`（`:3166`）、`写权相位三处含写面与自查`（`:3750`）、`角色md零跨相位落地指路`（`:5016`），以及 `finish_test.rs` / `compose_test.rs` / `archi_knowledge_test.rs` 的既有断言。注意：这些是行为回归代理，**不证明**零 diff；零 diff 本身只由 `git diff` 判定。新增 bullet 若引入 `archi_generate`，既有断言不会单独捕获（全文合法出现一次），由 design 的逐字定稿 + `git diff` 人工核对兜底（D-9 已定断言集不扩）。
4. **AC-5 的工作区与仓库读数面**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录、`src/types/generated/**` 与 `src-tauri/src/bindings/**` 零 diff、`archi_drift` 现算读数——均为仓库 / 工作区读数（含架构工具现算结果），非单元测试面。`.dev-team/architecture/**` 的改动面按 design C5 = 三项落盘（`02-backend-core.toml` 的 `entry` 一行 `:27`、`Workflow.schema.json` 426 B、`Workflow.md` 6391 B / 76 行），不是「零 diff」；`archi_drift` 读数按 design C5 的替代口径读：54 元素 / 142 关系 / `structuralErrors` 空 / `apiEntryMissing` 40 / `docMissing` 34 / `schemaMissing` 32 / `apiUndeclared` 5 / `apiFindings.total` 111（proposal AC-5 原句的 41 / 35 / 33 / 4 是**登记前**读数，按 design Q-5 的「登记前 → 登记后」两列读）。
5. **`Backend.Core.Workflow` 的登记面上界与留白接口面（`design.md` 的 `### 无归属` 第 2–4 行）**：实测（`archi_module`）`entry` = `./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（`resolvedEntry` 为「可用」，模型条目 `02-backend-core.toml:27` 一行）；`assets.interface.present = true`（`Backend/Core/Workflow.schema.json` 426 B，`$defs {}` + `properties {}` ⇒ ops 0 / 具名类型 0，摘要自述「接口面留白」）；`assets.doc.present = true`（`Backend/Core/Workflow.md` 6391 B / 76 行、五段「职能 / 承载理由 / 不变量 / 契约面 / 不归它管」）；`api.status = declared`、`relation.apis` 零改动。三项均为 design C5 的落定内容（proposal「架构契约资产」表原记「零产出 / 不在盘」，按 design Q-5 的替代口径读）。因此该模块**无有效契约**（接口定义可解析但无 op、无具名类型），且 design 的「公共函数 / API」子表为空集 ⇒ 粒度为文件级（见头部判定），不是资产缺失；这些登记的**内容**（模型 `entry` 一行、留白 schema、五段文档）零单元测试落点——全仓 `grep` 实测无测试读取真实 `.dev-team/architecture/**` 文件：`crates/core/archi/**/*_test.rs` 里的 `.dev-team/...` 只是纯值夹具（构造器里的路径字符串 / 临时目录内的自造模型），`crates/core/agent/src/runner_test.rs:1147` 的 `**/.dev-team/architecture/graph/model/**` 是 glob 夹具；核对面为 `git diff` 与架构工具现算读数（不可测试项 4）。留白接口面留下的导出面债（52 个 external 导出，`apiUndeclared` 一条 `warn`）与「扩契约词汇表达接收器位 / trait 方法」属独立裁决，不在本 change 范围（design「边界」）。
6. **生成物 `.i.rs` / `.i.ts` 与其读数不进本相位取数面**：接口定义零变化（留白）⇒ 生成物逐字节不变（`archi_api check` 的 `mismatched` / `orphaned` / `missing` 三类差异实测全空；design C5 记 `archi_generate` 幂等零写入、`lib.i.rs` 未生成），本相位 MUST NOT 调 `archi_generate`；核对面为 `git diff`（AC-5），无单元测试落点。生成物读数归测试生成相位，那时入口已落盘。
7. **本 change 的跨模块组合面：无**：`proposal-planner.md` 经 `phase_table.rs` 的 `include_str!` 装配后被 `infra::agent` 的挂载清单注入消费，但本 change 对装配式、注入矩阵、清单派生（`finish.rs` 的 `checklist_entries`）零改动 ⇒ 零新增组合链路、零跨模块组合用例；不新建集成测试章节，也不在本相位补「proposal 是否真按模块写」的行为判据（proposal R2 / R6：本 change 只做静态验收，实跑观察归下一次 test-only 运行）。
