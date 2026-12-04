# 测试设计: module-definition-test-unit-alignment

> **输入**: 本目录 `proposal.md`（9 条 AC + 「变更范围」三张表 + 「边界」的 `graph/INDEX.toml` 清理口径 + 「架构契约资产」零产出表）、`design.md`（C1–C7、D-1–D-12、`### 模块 Backend.Core.Workflow` / `### 模块 Backend.Core.Orchestration` 两组、`### 无归属` 段、「prompt 文本契约（needle 表）」、「清单 ID 序随动契约」）、`specs/desktop-phase-prompts/spec.md`（MODIFIED ×1 + ADDED ×2，含 `## Module Contract` 的函数 / 组件 / API / CLI 四张表，其中两张组件表分别钉 `phase_table_test.rs` 与 `finish_test.rs`）。
> **范围**: 只设计单元测试范围与断言面；不写测试命令细节。`cargo fmt` / `cargo clippy` / `git status` / `archi_drift` 复跑等机械步骤由桌面端执行，本文不复制命令串。
> **修订 R2（补登第二处守卫的回归面）**: 回溯 R1 指出 proposal「测试文件」表漏登 `.../core/orchestration/src/finish_test.rs`——该既有守卫 `parameters的evaluator臂enum逐值对拍八份语料` 硬编码 test-design 清单 ID 序 `T1`…`T11`，AC-5 把语料扩到 `T13` 后必红（`reports/test/summary.json` 的 `error_cases` 实测 `left = T1…T13` / `right = T1…T11`）。本版按「`T1`…`T13` 随动、断言语义不变」的口径补入**文件级（断言面）**章节与回归用例；并把 `.dev-team/architecture/graph/INDEX.toml` 的清理口径写为「**非基线保留**」（见不可测试项 7），MUST NOT 以「基线保留」身份进销账面。
> **性质**: 纯 prompt 文本 + 静态断言的**规则换面**。零代码逻辑改动 ⇒ 被测面全部是**编译期内嵌的 md 文本**（`include_str!` 装配，见 `phase_table.rs` 的 14 条字面路径）与**断言文件自身的解析面**（`checklist_entries` 的行数 / ID 序列、`finish::parameters` 的 `id.enum` 派生）。测试一律是「正文 needle 在场 / 旧 needle 零命中 / 行数与 ID 序列对拍」三类静态断言。
> **本 change 的模块列表（取自 `design.md` 变更清单）**: ① `Backend.Core.Workflow`（入口未声明；覆盖 `./packages/desktop/src-tauri/crates/core/workflow/`；修改意图 `修改行为`）——「修改文件」= 6 份角色 md，其「测试文件」= `.../workflow/src/write/phase_table_test.rs`；② `Backend.Core.Orchestration`（入口未声明；覆盖 `./packages/desktop/src-tauri/crates/core/orchestration/`；修改意图 `内部实现`，公开面不变）——本轮零源码改动，唯一变更面是既有守卫的期望数据，其「测试文件」= `.../orchestration/src/finish_test.rs`，被测源文件取 `.../orchestration/src/finish.rs`。删除文件：无。`packages/desktop/package.json`（版本 patch）与 `reports/ac8-drill.md` 在 `design.md` 的 `### 无归属`，不进被测范围。
> **测试框架与测区（实测）**: `packages/desktop` 为 Tauri 2 + React 19；后端 Rust 2021 workspace，运行器 `cargo nextest run --workspace`（rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息。crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（`write/mod.rs` 的 `mod phase_table_test;`、`orchestration/src/lib.rs:49` 的 `mod finish_test;`）。本 change 的断言落点为**两份既有测试文件**：`.../workflow/src/write/phase_table_test.rs`（既有 `prompt_text()` / `prompt_names()` / `ARCHI_PROMPT_MATRIX` / `evaluator_prompt_of()` / `line_with()` / `module_group_block()` 装置）与 `.../orchestration/src/finish_test.rs`（既有 `evaluator_prompts()` / `evaluator_prompt_of()` / `source_of()` / `code_lines()` 装置）。
> **左侧为什么是源文件路径（文件级降级）**: `archi_module` 实测两元素均 `api = none`（`Backend/Core/Workflow.schema.json` 与 `Backend/Core/Orchestration.schema.json` 均不在盘）、`entry = null`（41/48 未声明之二）。按 `design.md` C2 的七行映射，两者均命中「入口未声明」与「无契约面」的降级判据 ⇒ 测试单元为**文件级**，左侧写源文件路径；`design.md` 的「公共函数 / API」子表亦明记「不适用——本 change 零导出面」。因此本设计**不出模块级章节、不编造模块 FQN 章节**（T12 / T13 的模块级分支无适用对象；`Backend.Core.Orchestration` 的 `修改意图 = 内部实现` 按映射第 6 行不出模块级章节，design 明写其断言面由**文件级**测试单元承接）。
> **`#### 待测功能` 取值口径**: 两模块均无接口定义 ⇒ 退回 `design.md` 的**「prompt 文本契约（needle 表）」**（Workflow 六份 md）与**「清单 ID 序随动契约」**（Orchestration 的第二处守卫），二者由 design 明写为「本 change 的『接触面』是…必需字面串 / 一段有序 ID 列表…下表即施工图」；条目按**条款语义单元**列，MUST NOT grep 源文件导出声明、MUST NOT 虚构条目。
> **契约资产核对（proposal「架构契约资产」表）**: 本 change **零产出**——模型声明 `.toml` 零改动、`Backend/Core/Workflow.schema.json` 与 `Backend/Core/Workflow.md` **均不在盘**（既有 `schemaMissing 33` / `docMissing 35` 债，proposal 明示 MUST NOT 新建）、`Backend/Core/Orchestration.schema.json` 与 `.md` 同样不在盘、生成物 `.i.*` 零变化。故 `## 不可测试项` 如实登记该缺失事实，**不以「由桌面端检查工具承接」转交**；AC 未要求接口协议 ⇒ 该缺失不构成 T11 的 fail 面（与「AC 要求接口协议而接口定义缺失」的形态互斥）。
> **验收范围表形态**: 3 列 `AC ID | 验收条件 | 被测文件或模块`（模板固定，MUST NOT 加列）。第三列写「源文件 -> 测试文件」映射对（全路径相对项目根）；无单元测试面的 AC 落「—（见不可测试项 N）」。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **`design.md` 模块层级（dev-design 侧）**：`dev-design-planner.md` 含模块分组四要素（`模块 FQN` / `入口` / `覆盖` / `修改意图`）、`无归属` 段及允许 / 禁止两类原因、「子表 MUST NOT 新增『测试单元』列」、「已声明入口必须写出、未声明 MUST NOT 编造」四组条款；`dev-design-evaluator.md` 的 D10 含四条归属判据且 D1–D9 逐字保留 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-2 | **code-analyze 同形**：`code-analyze-planner.md` 与 `dev-design-planner.md` 的模块分组**字段名与顺序逐字一致**（差异只在文件子表语义：被测文件 vs 新增 / 修改文件）；`code-analyze-evaluator.md` 的 CA2 含同一组四条归属判据，CA1 / CA3–CA9 逐字保留 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-3 | **粒度映射（test-design 侧）**：`test-design-planner.md` 含两句正交判据、七行映射的五条语义锚（有效契约 + 入口已声明 ⇒ 模块级 / 有效契约 + 入口未声明 ⇒ 文件级 / 有公共 API 表 + 入口已声明 ⇒ 模块级 / 其余 ⇒ 文件级 / 纯重构·内部实现 ⇒ 无测试变更）、「入口未声明（含显式『无入口』）⇒ 文件级」、「MUST NOT 出模块级章节」、「建议上游补入口」 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-4 | **落点派生**：planner 含落点名 `测试文件与入口同级` 与三例 `lib.rs → lib_test.rs` / `index.ts → index.test.ts` / `app.tsx → app.test.tsx` + `main.rs` 例外（内联 `#[cfg(test)]` 或 `## 不可测试项`）；evaluator 的 T13 含同一落点句；planner 取数句含「从入口读数取」且 `entry` / `resolvedEntry` 在两份 test-design prompt 中零命中 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-5 | **evaluator 清单换面**：含 `T1–T13` 口径、`\| T12 \|` 与 `\| T13 \|` 两行、T8-U1 的「左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）」；`左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径` 三串零命中；T1–T11 逐行保留；整篇零 archi 工具名 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-6 | **静态断言换面（两处守卫同批）**：① `phase_table_test.rs` 按 `## Module Contract` 组件表逐行换面——旧 needle 全零命中、新 needle 全在场、`matches("### <左侧> -> <测试文件>").count() == 1` 保留；② `.../core/orchestration/src/finish_test.rs` 的 `parameters的evaluator臂enum逐值对拍八份语料` 期望 ID 序随动为 `T1`…`T13`（用例名 / 断言形态 / 其余七个相位的期望序 / `prompts.len() == 8` / `id.enum` 对拍段逐字不变，`finish.rs` 零 diff）；**零改动面**：`ARCHI_PROMPT_MATRIX`（5 维）、`compose_test.rs` 的工具集合断言、`test-gen-*` 的全部断言、`prompt_test.rs` 的 `T11` needle | 六份 prompt md（AC-1…AC-5 四行所列）-> `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（断言面自身，换面与新增断言由本节各章节用例承接）、`packages/desktop/src-tauri/crates/core/orchestration/src/finish.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/finish_test.rs` |
| AC-7 | **spec delta 形态**：`specs/` 恰 1 个能力目录（`desktop-phase-prompts`）；MODIFIED ×1 + ADDED ×2；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；其余能力在 `openspec/specs/**` 零 diff | —（规格文本形态核对，见不可测试项 2） |
| AC-8 | **一次真实 change 演练**：取既有 change 重排 `design.md` 模块层级、按新映射重判粒度与落点，与 test-gen 现状解析面逐条比对；结论落盘本 change 报告目录，MUST NOT 口头声明 | —（验收手段与落盘产物核对，见不可测试项 3） |
| AC-9 | **零越界面**：`git status --porcelain` ⊆「变更范围」两张表 + 本 change 目录；**`.dev-team/architecture/graph/**` 零出现**（`INDEX.toml` 按「边界」的清理口径对拍——它 MUST NOT 以「基线保留」身份回到销账面）；`package.json` patch +1（`0.7.40` → `0.7.41`）、`src-tauri/Cargo.toml` 逐字不变；架构模型零改动（54 / 127 / `structuralErrors` 空 / `docMissing` 35 / `schemaMissing` 33）；工具面 / DTO / `src/types/generated/**` 零 diff；`openspec/specs/**` 基线零改动 | —（`packages/desktop/package.json` 的版本行见不可测试项 1；`src-tauri/Cargo.toml` / `git status` 销账 / `archi_drift` 读数 / 生成物 / 基线零 diff 见不可测试项 4 / 6；`graph/` 一级 == `{model}` 的工作区读数见不可测试项 7） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `dev-design-planner.md` 节的模块分组三要素 / 四值封闭 / 无归属两类 / 两条禁令五个条目 + `dev-design-evaluator.md` 节的 D10 四条归属判据与 D1–D9 逐行。
> - **AC-2** → `code-analyze-planner.md` 节的**共享块逐字一致**（配对比较）与子表语义差异面 + `code-analyze-evaluator.md` 节的 CA2 四判据与 CA1 / CA3–CA9 逐行。
> - **AC-3 / AC-4** → `test-design-planner.md` 节的两判据句、七行映射五锚、被迫降级三句、落点三例与 `main.rs` 例外、取数句与字段名纪律。
> - **AC-5** → `test-design-evaluator.md` 节的 T2 / T8-U1 换面、T12 / T13 两行、T1–T11 逐行、旧三串零残留、零 archi 工具名，**以及 `evaluator语料逐份项数与id序列守卫` 的 13 项 / 71 项随动**。
> - **AC-6** → 七节共同承接：每节的「旧 needle 零残留」用例即 AC-6 的零改动反向锚（`ARCHI_PROMPT_MATRIX` / `compose_test.rs` / `test-gen-*` 由**回归**用例覆盖）；**第二处守卫**（`finish.rs -> finish_test.rs` 节）承接 `T1`…`T13` 随动与「断言语义不变」的回归面，`prompt_test.rs` 的 `T11` needle 与 `finish.rs` 的零 diff 由该节反向锚承接。

---

## 单元测试

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件是模块分组共享块的**首个落笔点**：`code-analyze-planner.md` 以它为逐字抄写源（AC-2 的配对比较以本节 needle 为基准）。既有断言中 `留白不用编` / `三份写权planner零形态长表与零路径模板` / `读五件` / `设计规划者拓扑禁令与三回退对象` / `起草相位工具行名字集合逐份一致` 对新增条款构成反向约束：共享块 MUST NOT 引入路径模板、`键 = 值` 形态行、archi 工具名（含 `archi_generate`，否则 `line_with` 的首行定位会漂到共享块）。

#### 待测功能

- 模块分组标题与三字段顺序(): `### 模块 <FQN>` + `模块 FQN` 在场；`` `入口` `` → `` `覆盖` `` → `` `修改意图` `` 三字段按序出现（`index_of` 单调）
- 修改意图四值封闭(): `新增行为` / `修改行为` / `纯重构` / `内部实现` 各恰一次，且含「公开面不变」（后两值的语义）
- 无归属段两类允许(): `### 无归属` + 「不在任何模块的覆盖范围内」+ `范围重叠`（重叠形态合法、只到 `warn`）
- 无归属段两类禁止(): 「模块覆盖范围之内的实现文件应留在模块分组内」+「为图省事而拆出」的禁止清单
- 无归属逐条写原因(): 「每条 MUST 写原因」的语义锚
- 子表禁测试单元列(): `子表 MUST NOT 新增「测试单元」列`；`测试单元` 全文出现次数恰 1（只许在禁令句内）
- 入口不编造(): `已声明入口的模块必须写出该字段，未声明 MUST NOT 编造` + 「按语言约定推定默认入口」一类补法的否定句
- 既有文件子表语义保留(): `新增文件` / `修改文件` 子表与「变更清单必须覆盖 proposal『变更范围 - 实现文件』」句逐字保留
- 共享块零路径模板与零字段形态长表(): 零 `.dev-team` / `architecture/models` / `graph/model`；零 `- ` 起首的 `键 = 值` 行；零 archi 工具名

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 模块分组标题与三字段 | 正向 | `prompt_text("dev-design-planner")` 含 `### 模块 <FQN>`、`模块 FQN`、`` `入口` ``、`` `覆盖` ``、`` `修改意图` `` 五个 needle | 新增 |
| 字段顺序 | 边界 | `入口` < `覆盖` < `修改意图` 的 `find` 索引严格单调（顺序被换即红） | 新增 |
| 修改意图四值 | 正向 | 四个取值 needle 逐字在场且各自出现次数 == 1；同段含「公开面不变」 | 新增 |
| 五值越界（非法枚举值） | 异常 | 四值之外零第五值：断言 `修改意图` 所在行不含「待确定」「补测试」等开放取值样例，且四值计数各恰 1（重复 / 追加即红） | 新增 |
| 无归属允许两类 | 正向 | 含 `### 无归属`、「不在任何模块的覆盖范围内」、`范围重叠` 三 needle | 新增 |
| 无归属禁止两类 | 异常 | 含「模块覆盖范围之内」与「为图省事」两处禁止措辞；断言禁止段内不出现「可以省略原因」类放行句 | 新增 |
| 无归属逐条写原因 | 边界 | 含「每条 MUST 写原因」语义锚（`无归属` 段内定位断言） | 新增 |
| 子表禁测试单元列 | 正向 | 含 `子表 MUST NOT 新增「测试单元」列` 全串 | 新增 |
| `测试单元` 越界出现 | 异常 | 全文 `matches("测试单元").count() == 1`（只许在禁令句内；把粒度判据写进 design 条款即红） | 新增 |
| 入口不编造 | 异常 | 含全串 `已声明入口的模块必须写出该字段，未声明 MUST NOT 编造`；含「按语言约定」的否定句；零 `entry = ` 形态行 | 新增 |
| 零路径模板 | 边界 | 零 `.dev-team` / `architecture/models` / `graph/model`（既有 `命中md零路径模板` / `三份写权planner零形态长表与零路径模板` 仍绿） | 回归 |
| 零字段形态长表 | 边界 | 零 `- ` 起首的 `kind = ` / `api = ` / `path = ` / `entry = ` / `doc = ` / `summary = ` 行（`留白不用编` 仍绿） | 回归 |
| 共享块零 archi 工具名 | 边界 | 共享块子串内零 archi 工具名（否则 `line_with("dev-design-planner", "`archi_generate`")` 与 `读五件` 的首行定位漂到共享块） | 新增 |
| 既有子表语义保留 | 回归 | `新增文件` 与 `修改文件` 子表标题在场、覆盖 proposal 实现文件的句子在场；`设计规划者拓扑禁令与三回退对象` 仍绿 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：经既有 `prompt_text(name)` 用 `std::fs::read_to_string` 读真实产品文件（`prompts_dir()` 由 `CARGO_MANIFEST_DIR` 派生）；文本是编译期 `include_str!` 的同一份字节 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

只改 D10 一行：追加四条归属判据。既有断言 `evaluator语料逐份项数与id序列守卫`（dev-design 10 项）与 `archi工具引用与注入矩阵逐文件一致`（`dev-design-evaluator` = `[true,true,false,false,false]`）构成两条反向约束：四条判据 MUST 写在 D10 行内（不新增表行）、措辞 MUST 用「入口」「覆盖」而非模型字段名。

#### 待测功能

- D10归属判据一(): 「每个变更文件恰在一个模块分组或无归属」
- D10归属判据二(): 「分组与归属读数一致」——覆盖内的文件 MUST NOT 进无归属、覆盖外的文件 MUST NOT 挂进模块（双向）
- D10归属判据三(): 「无归属逐条写原因」
- D10归属判据四(): 「模型已声明入口的模块必须写出该入口」
- D10既有语义保留(): 变更清单文件表覆盖 proposal「变更范围 - 实现文件」+ 与 `tasks.md` 一致
- D1_D9逐行保留(): `| D1 |` … `| D9 |` 九行逐字在位
- 零字段名复述与零路径模板(): 零 `entry` / `resolvedEntry` / `path`（`path` 的语义由中文「覆盖」承载）；零 `.dev-team` / `architecture/models` / `graph/model`
- 清单项数不变(): `checklist_entries` 对 dev-design 仍取 10 项（D1–D10），四条判据不产生新行

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 四条归属判据 | 正向 | 四条 needle 逐条 `contains`：`每个变更文件恰在一个模块分组或无归属`、`分组与归属读数一致`、`无归属逐条写原因`、`模型已声明入口的模块必须写出该入口` | 新增 |
| 判据二的读写双向 | 异常 | 同段含「覆盖内 MUST NOT 进无归属」与「覆盖外 MUST NOT 挂进模块」两句（只写单向即红） | 新增 |
| 四条判据落在 D10 行内 | 边界 | 定位含 `\| D10 \|` 的行，四条 needle 全部 `line.contains`（写到段外另起表行即红，`evaluator语料逐份项数与id序列守卫` 的 10 项随之失守） | 新增 |
| D10 既有语义 | 回归 | 该行仍含「变更范围-实现文件」与 `tasks.md` 一致性表述 | 回归 |
| D1–D9 逐行保留 | 回归 | 九个 ID 行 `\| D1 \|` … `\| D9 \|` 逐一在场（既有 `evaluator语料逐份项数与id序列守卫` 的 ID 序列同源） | 回归 |
| 字段名复述 | 异常 | 零 `entry` / `resolvedEntry` / `path`（ASCII 字段名复述即红；中文「入口」「覆盖」不受限） | 新增 |
| 零路径模板 | 边界 | 零 `.dev-team` / `architecture/models` / `graph/model` | 回归 |
| 清单项数不变 | 边界 | `checklist_entries(evaluator_prompt_of("dev-design"))` 长度 == 10 且 ID 序列 `D1…D10` | 回归 |
| 清单表结构 | 边界 | `## Check List` 恰 1 行、三列表头 `\| ID \| 检查项 \| 判断依据 \|` 在场（既有 `evaluator语料静态清单表结构三断言` 仍绿） | 回归 |
| 零 archi 工具越权 | 边界 | 仍只点名 `archi_module` + `archi_search`，零 `archi_api` / `archi_drift` / 写工具（`archi工具引用与注入矩阵逐文件一致` 仍绿） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`prompt_text()` 读真实产品文件；清单解析走真实 `crate::model::checklist_entries` 与真实 `phase_table()` 内嵌文本 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件与 `dev-design-planner.md` 共享**同一段逐字文本**，差异只在文件子表语义（「被测文件」vs「新增 / 修改文件」）。AC-2 的实质判据是「同形」，因此本节的核心用例是**配对比较**而不是逐文件重复断言。既有 `代码分析规划者执行前提句` / `代码分析规划者P3边界与写面同口径` / `读五件` 对保留面构成回归锚。

#### 待测功能

- 共享块与dev_design逐字一致(): 两份 md 自 `### 模块 <FQN>` 起至 `### 无归属` 段末的子串逐字相等（字段名、顺序、两条禁令、四值、两类允许 / 禁止全部同源）
- 共享块不含文件子表语义(): 共享块内零 `新增文件` / `修改文件` / `被测文件`（子表语义留在各自文件，MUST NOT 抄进共享块）
- 被测文件子表语义(): 本文件保留「被测文件」子表，且 `新增文件` / `修改文件` 零命中（与 dev-design 的差异面）
- 模块分组三字段与四值(): 与 dev-design 同形（由配对比较承接，附独立 needle 兜底）
- 入口不编造与子表禁令(): 两条禁令逐字在场
- 执行前提与拓扑禁令与生成物纪律保留(): 「实现已就位」「MUST NOT 改拓扑」「生成物」相关句逐字保留
- 共享块零路径模板与零 archi 工具名(): 零 `.dev-team` / `architecture/models` / `graph/model`；零 `archi_` 工具名（`line_with(..., "archi_generate")` 的首行定位 MUST 仍是工具行）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 共享块逐字一致 | 正向 | 从两份 md 各切出 `### 模块 <FQN>` 起至共享块末行的子串，`assert_eq!` 逐字相等；失败消息给出首个差异位置 | 新增 |
| 共享块边界（缺共享块） | 异常 | 两份均含起点 marker 与终点 marker；缺任一端 `panic`（切不出子串即红，避免「两空串相等」的假绿） | 新增 |
| 共享块内零子表语义 | 异常 | 共享块子串内零 `新增文件` / `修改文件` / `被测文件`（把子表语义抄进共享块即破坏「同形」的可审计性） | 新增 |
| 被测文件子表语义 | 正向 | 本文件含 `被测文件`；`新增文件` 与 `修改文件` 零命中（差异面单向成立） | 新增 |
| 三字段与四值兜底 | 正向 | 五个 needle（`### 模块 <FQN>` / `模块 FQN` / 三字段名）与四个取值 needle 逐条在场 | 新增 |
| 两条禁令同源 | 正向 | `子表 MUST NOT 新增「测试单元」列` 与 `已声明入口的模块必须写出该字段，未声明 MUST NOT 编造` 全串在场 | 新增 |
| 执行前提 / 拓扑禁令 / 生成物纪律 | 回归 | `代码分析规划者执行前提句` 与 `代码分析规划者P3边界与写面同口径` 全绿；「登记定稿 + 接口定义 + 模块文档 + 生成物」仍在场 | 回归 |
| 工具行首行定位 | 边界 | 含 `额外可用 archi 工具` 的行仍独立于共享块（`读五件` 的 `lines().find(...)` 仍命中工具行，不被共享块抢先）；共享块零 `archi_` 字样 | 新增 |
| 零路径模板与零形态长表 | 边界 | 零 `.dev-team` / `architecture/models` / `graph/model`；零 `- ` 起首 `键 = 值` 行（`三份写权planner零形态长表与零路径模板` 仍绿） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：两次真实读盘（`prompt_text`），配对比较在内存中完成 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

只改 CA2 一行：追加与 `dev-design-evaluator` 同一组四条归属判据。反向约束与 dev-design 侧同式（行内不新增行；`CA1`、`CA3–CA9` 逐字保留；`evaluator语料逐份项数与id序列守卫` 的 code-analyze 9 项不变）。

#### 待测功能

- CA2归属判据四件(): 与 dev-design 的 D10 **同一组** needle（四串逐字一致）
- CA2既有语义保留(): 「被测文件有路径和说明」「公共函数有完整签名」「类型 / 配置变更具体可验证」
- CA1与CA3到CA9逐行保留(): `| CA1 |` … `| CA9 |` 九行逐字在位
- 零字段名复述与零路径模板(): 零 `entry` / `resolvedEntry` / `path`；零架构域路径字面量
- 清单项数不变(): `checklist_entries` 对 code-analyze 仍取 9 项（CA1–CA9）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| CA2 四条判据 | 正向 | 四条 needle 逐条在场，且与 `dev-design-evaluator` 的四串**逐字相同**（同一组判据的同源断言） | 新增 |
| 四条判据落在 CA2 行内 | 边界 | 定位含 `\| CA2 \|` 的行，四条 needle 全部 `line.contains`（新增表行会让 9 项失守） | 新增 |
| CA2 既有语义 | 回归 | 该行仍含「被测文件」「签名」「类型 / 配置」三类要素 | 回归 |
| CA1 / CA3–CA9 逐行 | 回归 | 九个 ID 行逐一在场（`evaluator语料逐份项数与id序列守卫` 的 ID 序列同源） | 回归 |
| 字段名复述 | 异常 | 零 `entry` / `resolvedEntry` / `path` | 新增 |
| 零路径模板 | 边界 | 零 `.dev-team` / `architecture/models` / `graph/model` | 回归 |
| 清单项数不变 | 边界 | `checklist_entries(evaluator_prompt_of("code-analyze"))` 长度 == 9 且 ID 序列 `CA1…CA9` | 回归 |
| 工具面零越权 | 边界 | 仍只点名 `archi_module` + `archi_search`；`\| CA9 \|` 判据行逐字不变（接口协议已落盘的既有语义） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`prompt_text()` 真实读盘 + 真实 `checklist_entries` / `phase_table()` | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件是 AC-3 / AC-4 的唯一承载面，也是既有断言改动最密的一处：`测试设计规划者契约面优先与派生来源`（换 needle + 保留 `count == 1`）、`测试设计规划者自检与归因禁令与旧单一形态零残留`（retired 清单增两项）、`测试设计规划者纪律句保留且工具位不变`（逐字保留 + 矩阵位不变）、`测试设计相位取接口面而非字段名` / `测试设计相位两禁令不冲突显式化` / `测试设计相位零写工具承诺` / `测试设计相位archi名集合恰两名` / `测试设计相位零路径模板与字段长表`（五条反向回归锚）。

#### 待测功能

- 两正交判据句(): `契约面决定「测什么」` + `入口决定「测试文件放哪、能不能做模块级」` + 「只看其一 MUST NOT 判出完整模块级测试」的否定句
- 七行映射五语义锚(): 有效契约 + 入口已声明 ⇒ 模块级；有效契约 + 入口未声明 ⇒ 文件级（被迫降级）；有公共 API 表 + 入口已声明 ⇒ 模块级；其余 ⇒ 文件级；纯重构 / 内部实现 ⇒ 无测试变更
- 有效契约定义与不可测试项(): 「接口定义可解析且有 op 或具名类型」；`unreadable` 或 AC 要求接口协议而缺失 ⇒ `## 不可测试项`、`MUST NOT 静默降级`
- 入口取数句(): `从入口读数取`（只认模型已声明的入口，未声明不推定）
- 章节左侧按粒度(): `有契约面 ⇒ 左侧写模块 FQN`；`无契约面（该模块没有接口定义）` 与 `或入口未声明 ⇒ 降级写源文件路径` 两段
- 模块级章节唯一(): `有效契约且入口已声明的模块恰一个模块级章节` + `MUST NOT 按源文件拆章`
- 落点派生三例与main例外(): `测试文件与入口同级`；`lib.rs → lib_test.rs` / `index.ts → index.test.ts` / `app.tsx → app.test.tsx`；`main.rs` 例外（`#[cfg(test)]` 或 `## 不可测试项`）
- 被迫降级与建议补入口(): `入口未声明 ⇒ 文件级`、`MUST NOT 出模块级章节`、`建议上游补入口`
- 无测试变更三件套(): `无测试变更` + `公开面不变` + 三件套（design 意图 / 公开面未变证据 / 保留的既有测试）
- 取数面只到接口定义(): 生成物与生成物读数 MUST NOT 进入本相位取数面
- 旧形态零残留(): `同一模块根可出现多次` / `左侧写模块根路径` / `模块根` 零命中
- 标题形态唯一(): `### <左侧> -> <测试文件>` 恰出现 1 次
- 纪律句与工具位保留(): `不得 grep 源文件导出声明或虚构条目` / `接口定义是手写真相` / `MUST NOT 用 grep 源码导出的方式替代它` / `每个操作与每个具名类型` / `纯引用除外` / `契约声明的场景` / `场景异常` / `边界`；`ARCHI_PROMPT_MATRIX` 行仍 `[true, true, false, false, false]`
- 自检与归因禁令(): `契约面每个操作 / 具名类型至少有一行用例` + 「覆盖率归因 MUST NOT 写进 `test-design.md`」的整句（含反引号包裹的文件名）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 两正交判据句 | 正向 | 两句 needle 逐字在场；含「只看其一」否定句 | 修改 |
| 七行映射五语义锚 | 正向 | 五个语义锚逐一在场：`有效契约`、`模块级`、`文件级`、`无测试变更`、`入口已声明` / `入口未声明` 两分支措辞 | 修改 |
| 映射表结构 | 边界 | 映射表 5 列（`design.md` 分组 / 契约面 · 意图 / 测试单元 / 测试面 / 测试文件落点）与 7 行数据：断言 `测试文件落点` 与 `入口同级` 两格在场，且表行数 ≥ 7（`\| 模块` 起首行计数） | 新增 |
| 有效契约定义 | 异常 | 含「接口定义可解析且有 op 或具名类型」与 `unreadable`；含 `## 不可测试项` 与 `MUST NOT 静默降级` | 新增 |
| 入口取数句 | 正向 | 含 `从入口读数取`；同句含「只认模型已声明的入口」语义（不推定） | 新增 |
| 左侧按粒度 | 正向 | 含 `有契约面 ⇒ 左侧写模块 FQN`、`无契约面（该模块没有接口定义）`、`或入口未声明 ⇒ 降级写源文件路径` 三串（旧串 `有契约面 ⇒ 左侧写模块根路径` 由下方零残留用例承接） | 修改 |
| 模块级章节唯一 | 正向 | 含 `有效契约且入口已声明的模块恰一个模块级章节` 与 `MUST NOT 按源文件拆章` | 新增 |
| 落点派生三例 | 正向 | 含 `测试文件与入口同级` 与三例全串 `lib.rs → lib_test.rs` / `index.ts → index.test.ts` / `app.tsx → app.test.tsx` | 新增 |
| `main.rs` 例外 | 边界 | 含 `main.rs` 且同段含 `#[cfg(test)]` 或 `## 不可测试项` 二选一（无库目标不新建库目标） | 新增 |
| 被迫降级与建议补入口 | 异常 | 含 `入口未声明 ⇒ 文件级`、`MUST NOT 出模块级章节`、`建议上游补入口` 三串；同段含「显式『无入口』」同判表述 | 新增 |
| 无测试变更三件套 | 边界 | 含 `无测试变更`、`公开面不变` 与三件套要素（意图 / 公开面未变的证据 / 保留的既有测试）；含「公开面变化时仍 MUST 更新测试」 | 新增 |
| 取数面只到接口定义 | 边界 | 含「生成物」与 `MUST NOT` 的禁令句；零 `archi_generate` 字样（`测试设计相位零写工具承诺` 仍绿） | 新增 |
| 旧形态零残留 | 异常 | `同一模块根可出现多次`、`左侧写模块根路径`、`模块根` 三串零命中（retired 清单扩容） | 修改 |
| 标题形态唯一 | 边界 | `matches("### <左侧> -> <测试文件>").count() == 1`（判定口径注释改为「FQN / 源文件两形态」，只改注释） | 修改 |
| 纪律句逐字保留 | 回归 | `测试设计规划者纪律句保留且工具位不变` 全绿：三串纪律句 + `每个操作与每个具名类型` + `纯引用除外` + `契约声明的场景` + `场景异常` + `边界` 均在位 | 回归 |
| 自检与归因禁令 | 回归 | 含 `契约面每个操作 / 具名类型至少有一行用例` 与「覆盖率归因 MUST NOT 写进 `test-design.md`」整句（反引号包裹的文件名按整串断言） | 回归 |
| 工具行与字段名纪律 | 边界 | 「额外可用只读工具 `archi_search`（发现）」与「`archi_module`（定位）」两句原样在位（按词断言，含反引号包裹的工具名）；`ARCHI_PROMPT_MATRIX` 行仍 `[true, true, false, false, false]`；零 `entry` / `resolvedEntry` | 修改 |
| 零路径模板与零字段长表 | 边界 | 零 `.dev-team` / `architecture/models` / `graph/model`；零 `\| ops \|` / `maxLength` / `INTEGER`（`测试设计相位零路径模板与字段长表` 仍绿） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`prompt_text()` 真实读盘；矩阵位对拍走既有 `prompt_matrix_bits()`（`ARCHI_PROMPT_MATRIX` 单源） | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

本文件是 AC-5 的唯一承载面。除五条既有断言的换面外，本节承担一处**跨文件解析面随动**：T12 / T13 两行进入 `## Check List` 后，`checklist_entries` 对 test-design 的取数从 11 项变 13 项、8 份合计从 69 变 71——`evaluator语料逐份项数与id序列守卫` 的期望值与总数、ID 序列必须同批更新，否则换面落地即红。

#### 待测功能

- T2左侧按粒度判(): `验收范围` 的 `被测文件或模块` 列与 `###` 左侧双向一致，且左侧按粒度判（`**左侧按粒度判**` 逐字）
- T8U1按粒度(): `左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）`；取消「两者同判」
- T12模块级章节唯一(): `| T12 |` 行在位；判据含「有效契约且入口已声明的模块恰一个模块级章节」「不得按源文件拆章」；纯重构 / 内部实现的「无测试变更」模块不归本条（D-5 例外）
- T13落点派生(): `| T13 |` 行在位；判据含 `测试文件与入口同级`、`lib.rs → lib_test.rs`、`入口未声明` 时 `MUST NOT 出模块级章节`、`main.rs` 例外
- 清单口径T1到T13(): 过程 4 与全文口径为 `T1–T13`；`T1–T11` 零命中
- T1与T3到T11逐行保留(): `| T1 |`、`| T3 |` … `| T11 |` 逐行在位；T11 判据语义（契约资产落盘 / 「由桌面端检查工具承接」不构成证据）逐字不变
- 旧强约束零残留(): `左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径`、`模块根` 四串零命中
- 字段名与工具面纪律(): `entry` / `resolvedEntry` 零命中；整篇零 archi 工具名且不在 `ARCHI_PROMPT_MATRIX` 内
- 清单解析面随动(): `checklist_entries` 对 test-design 取 13 项（`T1…T13`）、8 份合计 71；`T12` / `T13` 各只在 `## Check List` 段落内出现一次

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| T2 左侧按粒度判 | 正向 | 含 `` `被测文件或模块` ``、`双向没有缺失`、`**左侧按粒度判**` 三串；T2 行内同时含「模块级」与「文件级」两分支措辞 | 修改 |
| T8-U1 按粒度 | 正向 | 含 `左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）`（`**` 括注形态与 T2 同源）；含 `模块级 = 模块 FQN` 与 `文件级 = 文件路径` 两串独立在场 | 修改 |
| T12 行与判据 | 正向 | 含 `\| T12 \|`；行内含「模块级章节唯一」「不得按源文件拆章」；含「无测试变更」例外括注（D-5：纯重构 / 内部实现不归本条） | 新增 |
| T13 行与判据 | 正向 | 含 `\| T13 \|`；行内含 `测试文件与入口同级`、`lib.rs → lib_test.rs`、`入口未声明`、`MUST NOT 出模块级章节`、`main.rs` 五个 needle | 新增 |
| 清单口径 T1–T13 | 正向 | 含 `T1–T13`（过程 4 的清单项数口径与 Check List 标题句各一处，`matches` 计数 ≥ 1） | 修改 |
| 旧口径零残留 | 异常 | `T1–T11` 零命中 | 修改 |
| T1 / T3–T11 逐行保留 | 回归 | 九个 ID 行 `\| T1 \|`、`\| T3 \|` … `\| T11 \|` 逐一在场；T10 / T11 的既有判据 needle 全串仍在（`测试设计评估者清单第十项在场且前九项保留` / `...第十一项契约资产落盘判据` 仍绿） | 回归 |
| 旧强约束零残留 | 异常 | 四串零命中：`左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径`、`模块根`（含前两串的子串覆盖，逐条独立断言） | 修改 |
| 字段名复述 | 异常 | 零 `entry` / `resolvedEntry` | 新增 |
| 工具面整篇零 archi | 边界 | 不在 `ARCHI_PROMPT_MATRIX` 内；`ARCHI_TOOLS` 五名逐一零命中（`测试设计评估者旧强约束零残留且工具位不变` 仍绿） | 回归 |
| 语料项数与 ID 序列随动 | 边界 | `checklist_entries(evaluator_prompt_of("test-design"))` 长度 == 13、ID 序列逐值 `T1…T13`；`evaluator语料逐份项数与id序列守卫` 的 `total` 期望由 69 改 71（未同批更新即红） | 修改 |
| T12 / T13 只落 Check List | 异常 | 全文以 `\| T12 \|` / `\| T13 \|` 起首的行各恰 1 行，且落在 `## Check List` 段内；写在 `### T8 格式检查详细项` 等子表会让 `evaluator语料段落集合等于全文边界集合` 的集合相等失守 | 新增 |
| 清单表结构不变 | 回归 | `## Check List` 恰 1 行、三列表头在位、每行第二列非空（`evaluator语料静态清单表结构三断言` 仍绿） | 回归 |
| 收口与只读纪律 | 边界 | 仍含 `finish_step` 收口指引恰一处；零 `最终消息输出一个 checklist JSON`（`evaluator语料输出面经finish_step且旧串零命中` 仍绿） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：文本经 `prompt_text()` 真实读盘；项数与 ID 序列经真实 `crate::model::checklist_entries` 与真实 `phase_table()`（`include_str!` 内嵌文本，零 `fs::read`） | 全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/finish.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/finish_test.rs

**清单 ID 序的第二处守卫（回溯 R1 补登）**。本 change 在 `Backend.Core.Orchestration` 零源码改动：`finish.rs` 的 `parameters()` 只把 `workflow::model::checklist_entries(prompt)` 派生的 ID 装进 `id.enum`（单源派生，零 md 读取依赖），追加清单两行即自动随动。因此本节的被测单元是**既有守卫的期望数据与其派生面**，改动只在 `finish_test.rs` 的 `expected_ids` 中 `test-design` 一臂（`T1`…`T11` → `T1`…`T13`）。

> **口径（design D-12 / C3）**：**断言语义不变**——仍断言「逐值且有序」；用例名、`expected_ids` 的八相位结构、其余七个相位的期望序、`prompts.len() == 8`、同用例的 `id.enum` 逐值对拍段**逐字不变**；不加新断言、不扩语料、`finish.rs` 零 diff。列表顺序即清单顺序，`T12` / `T13` 追加在末尾。
> **粒度判定**：`Backend.Core.Orchestration` 的 `入口` 未声明、`api = none` ⇒ 映射第 5 行与第 6 行的组合；`修改意图 = 内部实现`（公开面不变）按设计不出模块级章节，design 明写该模块的测试单元为**文件级（断言面）**，故本节出文件级章节承接随动与回归用例——这不构成「无测试变更」：既有守卫的期望数据 MUST 随清单扩两行同批更新，否则 `left = T1…T13` / `right = T1…T11` 即红（`reports/test/summary.json` 的 `error_cases` 已实测该红）。
> **跨模块链路挂靠**：`id.enum` 的派生链是 `orchestration::finish::parameters -> workflow::model::checklist_entries`（调用方是 Orchestration，被调方是 Workflow 的清单解析）。按「入口模块取链路发起方 / 最上层调用方」，组合用例挂在**本节**（`finish.rs -> finish_test.rs`），`describe` 标题可写链路方向；不另建集成测试章节。

#### 待测功能

- test-design臂ID序随动(): `expected_ids` 的 `test-design` 臂由 `T1`…`T11` 随动为 `T1`…`T13`（13 项、逐值且有序，`T12` / `T13` 追加在末尾）
- 其余七相位期望序不变(): `proposal` 11 / `dev-design` 10 / `implement` 7 / `test-gen` 8 / `code-review` 11 / `code-analyze` 9 / `acceptance` 2 逐字不变
- 语料份数不变(): `prompts.len() == 8`（两表 evaluator 语料按文本去重后恰 8 份，不随清单项数变化）
- id.enum逐值对拍段不变(): 八份语料的 `parameters(FinishSpec::EvaluatorChecklist, prompt)` 的 `id.enum` 逐值有序等于 `checklist_entries(prompt)` 的 ID 序
- 派生单源(): `finish.rs` 代码行零 `"T12"` / `"T13"` 字面量（`id.enum` 仍由 `checklist_entries` 派生，零第二份清单副本）
- 用例名与结构不变(): 用例名 `parameters的evaluator臂enum逐值对拍八份语料`、`expected_ids: [(&str, &[&str]); 8]` 八相位结构、逐臂 `assert_eq!` 形态逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| test-design 臂 ID 序 | 正向 | `checklist_entries(evaluator_prompt_of("test-design"))` 的 ID 序列逐值等于 `["T1"…"T13"]`（13 项、有序）；同用例 `expected_ids` 的该臂与派生值 `assert_eq!` 相等 | 修改 |
| T12 / T13 追加位置 | 边界 | 该臂长度为 13 且以 `"T11", "T12", "T13"` 结尾（写成 11 项 / 12 项、或把 `T12` / `T13` 插在中间即红——顺序即清单顺序） | 修改 |
| 项数越界（13 之外） | 异常 | 派生值长度 ≠ 13 时 `assert_eq!` 失败并打印 `left` / `right` 全序（首轮实测红形态 `left = T1…T13` / `right = T1…T11` 即本用例的异常面） | 修改 |
| 其余七相位期望序 | 回归 | `proposal` / `dev-design` / `implement` / `test-gen` / `code-review` / `code-analyze` / `acceptance` 七臂逐值对拍（11 / 10 / 7 / 8 / 11 / 9 / 2 项）不变 | 回归 |
| 语料份数 | 回归 | `prompts.len() == 8`（去重后恰 8 份；加两行清单不改变份数） | 回归 |
| `id.enum` 逐值对拍 | 回归 | 八份语料的 `properties.items.items.properties.id.enum` 逐值有序等于 `checklist_entries(prompt)`；`enum` 数组在场（清单非空时不省略该键） | 回归 |
| 派生单源（零第二份清单副本） | 边界 | 源码自证：`code_lines(&source_of("src/finish.rs"))` 零 `"T12"` / `"T13"` 字面量，且仍含 `checklist_entries` 调用（把 ID 硬编码进派生逻辑即红） | 新增 |
| 用例名与断言形态不变 | 边界 | 源码自证：`code_lines(&source_of("src/finish_test.rs"))` 中 `fn parameters的evaluator臂enum逐值对拍八份语料` 恰 1 处、`expected_ids: [(&str, &[&str]); 8]` 声明仍在（改用例名或改八相位结构即红） | 新增 |
| 邻近守卫零改动（T11 needle） | 回归 | `prompt_test.rs` 的 `T11` needle 段（`回溯白名单内的契约写权相位` / `` 重做 `test-design` 不能补落盘 `` 等整串）原样复跑仍绿（不新增断言、零 diff）——T11 逐字保留、语义不变，与清单项数无关 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`evaluator_prompts()` / `evaluator_prompt_of()` 经真实 `phase_table()` 取编译期内嵌 prompt（`include_str!`，零 `fs::read`）；`checklist_entries` 真实解析；`parameters` 真实调用；源码自证经既有 `source_of()`（`CARGO_MANIFEST_DIR` 相对读盘）与 `code_lines()`（剔注释行） | 全部用例 |

---

## 不可测试项

1. **`packages/desktop/package.json` 的版本行（`0.7.40` → `0.7.41`，AC-9）**：全仓无版本号断言——`crates/infra/checks/src/mutation/cargo_mutants_test.rs` 只测 `tauri.conf.json` 相对 `version` 路径的**解析逻辑**（不锚具体版本值），前端与 Rust 侧无 `0.7.*` 断言。该行属版本纪律字段，核对面为 `git diff`（`package.json` +1 patch、`src-tauri/Cargo.toml` crate 版本行逐字不变），无单元测试落点。
2. **`specs/desktop-phase-prompts/spec.md` 的 delta 形态（AC-7）**：能力目录数、MODIFIED ×1 + ADDED ×2、`### Requirement` 带 SHALL / MUST、`#### Scenario:` 标记恰 4 个 `#`、其余能力零 diff 属规格文本形态核对，本仓无对应测试目标，也无 `openspec` 校验器的执行门禁；核对面为人工逐条对拍。
3. **AC-8 的演练结论（`reports/ac8-drill.md`）**：验收手段的产物核对（取既有 change 重排模块层级、按新映射重判粒度与落点、与 test-gen 的 5 列用例表 / 与源文件同目录 / G1–G3 逐条比对），不改任何 prompt、不产生可执行断言；产物是否落盘属验收核对，无单元测试落点。
4. **AC-9 的工作区与仓库读数面**：`git status --porcelain` 逐行销账、`archi_drift` 复跑读数（54 元素 / 127 关系 / `structuralErrors` 空 / `docMissing` 35 / `schemaMissing` 33）、`openspec/specs/**` 基线零 diff、`src/types/generated/**` 零 diff、工具面 / DTO 零变化——均为仓库 / 工作区读数，非单元测试面；零改动反向锚（`ARCHI_PROMPT_MATRIX` 五维、`compose_test.rs` 的工具集合断言、`test-gen-*` 全部断言、`prompt_test.rs` 的 `T11` needle）已由 AC-1…AC-6 各节的**回归**用例承接。
5. **`Backend.Core.Workflow` 与 `Backend.Core.Orchestration` 的架构契约资产缺失（既有债，本 change 零产出）**：`Backend/Core/Workflow.schema.json`、`Backend/Core/Orchestration.schema.json` 均不在盘（`schemaMissing` 33 条之二）、两份模块 `.md` 均不在盘（`docMissing` 35 条之二），`archi_module` 读数两元素均 `api = none` / `entry = null`。proposal「架构契约资产」表明记本 change **零产出**且 MUST NOT 新建（新建会改动 `repo-archi-model` 的冻结读数）。因此两模块**无契约面**：`#### 待测功能` 无法从接口面派生（不适用），全部章节按文件级出（无模块级章节、无 op / 具名类型条目）；该缺失如实登记于此，**不转交任何检查工具**。AC 未要求接口协议 ⇒ 不构成 T11 的 fail 面。
6. **生成物 `.i.rs` / `.i.ts` 零变化**：接口定义零改动 ⇒ 生成物逐字节不变；生成物与生成物读数**不进本相位取数面**（归 `test-gen` 相位），核对面为 `git diff`（AC-9），无单元测试落点。
7. **`.dev-team/architecture/graph/INDEX.toml` 的清理口径（AC-9 的工作树边界，**非基线保留**）**：该文件是**已退役的旧索引生成物**——提交 `af4975034706` 已删除并移出跟踪，生产代码零 INDEX 写点、`archi_generate` 只写 `.i.rs` / `.i.ts` 两类生成物。本相位实测工作树仍残留一份**未跟踪**同名文件（8005 B / 442 行，sha256 与删除版逐字节一致），它是删除版的工作树拷贝、**不是本 change 的产物**。收口口径：**显式删除** → 复核 `graph/` 一级 == `{model}`（`ls` 一级恰为 `["model"]`、`git status --porcelain` 零痕）→ 由既有守卫 `仓内graph目录一级只住model`（`packages/desktop/src-tauri/crates/core/foundation/src/layout/mod_test.rs`）复跑转绿对拍。**该守卫是既有用例、本 change 零改动**（无源码改动 ⇒ 不进 `## 单元测试` 的被测面），它读的是工作区状态而非本 change 的代码，故登记于此。MUST NOT 把该文件写成「基线保留」：它既不进「变更范围」两张表，也不进 AC-9 的 diff 面；删除后 MUST NOT 重新出现（再次出现即工作树拷贝 / 外部操作，MUST NOT 归因于生成步）。
