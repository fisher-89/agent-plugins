# 设计: module-definition-test-unit-alignment

> **变更**: `module-definition-test-unit-alignment`（`design.md` 的变更清单加一级模块分组；`test-design.md` 的测试单元由「契约面 × 入口」两个正交判据决定）
> **输入**: 本目录 `proposal.md`（定稿，含回溯修订 R1）、`explore.md`、`specs/desktop-phase-prompts/spec.md`（delta，proposal 相位已产出）、`reports/baseline/summary.json`（0.7.40 基线：11620 pass / 0 fail）、`reports/test/summary.json`（首轮测试实测：2 项失败——`仓内graph目录一级只住model` 与 `parameters的evaluator臂enum逐值对拍八份语料`，即 R1 的两处声明缺口）
> **性质**: **纯 prompt + 判据的规则换面**——6 份角色 md 的条款 / 判据换面、**2 份静态断言文件纯登记**（`phase_table_test.rs` 的换面与新增断言、`orchestration/src/finish_test.rs` 的清单 ID 序随动；两者均由测试相位承接，本相位零 diff）、1 处版本 patch、工作树侧 `graph/INDEX.toml` 收口前清理（未跟踪字节复本，本相位实测仍在盘、8005 B / 442 行；git 面无 diff）。零代码逻辑改动、零 DTO、零生成物、零架构模型拓扑 / 登记改动、零 `openspec/specs/**` 基线改动。
> **回溯修订 R1（两处声明面补登，均为声明缺口、不换方案）**: ① `.../core/orchestration/src/finish_test.rs` 补入库存——`parameters的evaluator臂enum逐值对拍八份语料` 硬编码 test-design 清单 ID 序 `T1`…`T11`，AC-5 把语料扩到 T13 后必红（`reports/test/summary.json` 实测命中）；口径 = **`T1`…`T13` 随动、断言语义不变**，见 C3 / D-12。② `graph/INDEX.toml` 的清理口径取代首轮的「未跟踪基线保留」——它与 `foundation` 的 `仓内graph目录一级只住model` 实测断言互斥（`reports/test/summary.json` 的 `problems` 实测该用例红）；**索引生成已退役（生产代码零 INDEX 写点、`archi_generate` 只写两类生成物），残留只可能来自工作树拷贝**——本相位实测该文件仍在盘（未跟踪、8005 B / 442 行、sha256 与 `af4975034706^` 删除版逐字节一致），**收口前显式删除并按 `graph/` 一级 == `{model}` 对拍**（tasks §0 / §10），见 C6 / 「边界」。
> **模型读数（本相位实测，`archi_drift` / `archi_module`）**: `REPORT_VERSION = 4`、`status = warnings`、`passed = true`、54 元素 / 127 关系、`structuralErrors = []`、`byGate = { off: 54 }`、`scan = { scannedFiles 434, matched 48, unmatched 2, excluded 361, unresolved 0 }`、`apiFindings = { apiUndeclared 12, docMissing 35, schemaMissing 33 }`。与 proposal 的冻结读数一致。
> **架构登记面**: 本相位对已落地模块的登记定稿结论是「零改动」——`Backend.Core.Workflow` 的 `path`（`./packages/desktop/src-tauri/crates/core/workflow/`）覆盖六份 md 与 `phase_table_test.rs`，`Backend.Core.Orchestration` 的 `path`（`./packages/desktop/src-tauri/crates/core/orchestration/`）覆盖 `finish_test.rs`，本 change 全部代码文件均有归属；两元素的 `entry` 均未声明（41/48 之二，proposal「不含 ②」明示不补，MUST NOT 编造——`Orchestration` 的入口虽由约定默认命中，仍不作声明值写出，D-3）；`relation.apis` 零变化；`Workflow.md` / `Workflow.schema.json` 不在盘且 MUST NOT 新建；生成物零变化 ⇒ MUST NOT 调 `archi_generate`。详见 C6。

本设计遵守三资产分工：**TOML 答拓扑、schema 答接触面、md 答理由**。本 change 的拓扑与接触面零 delta，落笔顺序为：**设计侧产品形制（模块分组）→ 测试设计侧判据（粒度与落点）→ 断言面契约（needle 表，移交测试相位）→ 零改动面与版本收口**。delta spec 已定稿条款与判据清单；本设计只定**实现口径**：六份 md 的逐段改法、needle 契约（测试相位的同源锚）、两处 spec 未钉死的语义（`修改意图` 的单值性、T12 的「无测试变更」例外），以及 AC-8 演练的对象与落盘形态。**相位边界**：本相位只写 prompt 文本与版本 patch；两处断言文件（`phase_table_test.rs` 的换面与新增断言、`orchestration/src/finish_test.rs` 的清单 ID 序随动）属测试面，由测试相位承接（D-7 / D-12），本相位对两文件零 diff。

---

## 架构组件 (Architecture Components)

### C1 · 设计侧模块层级（四份 md：dev-design / code-analyze 的 planner + evaluator）

- **职责**：让 `design.md` 的变更清单在**文件清单之上多一级模块分组**——`### 模块 <FQN>` + `入口` / `覆盖` / `修改意图`，外加 `### 无归属` 段；两份 evaluator 各以四条归属判据核对。分组是登记层事实（登记磁盘上已有的分组，判定归 `path`），MUST NOT 是设计者裁量空间。
- **文件**：`packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md`、`.../dev-design-evaluator.md`、`.../code-analyze-planner.md`、`.../code-analyze-evaluator.md`。
- **依赖**：四份 md 由 `phase_table.rs` 的 `include_str!` 显式字面路径编译期内嵌（改文本即改产物字节，零运行时 IO）；上游输入是 `archi_module` 的入口读数与覆盖读数；下游消费者是 `test-design-planner`（把 `### 模块 <FQN>` 当章节对齐键、把 `入口` 当落点锚、把 `修改意图` 当「无测试变更」判定输入）。**不新增依赖边**：`archi_module` 四份 md 本就命中（两份 planner）或由 evaluator 命中（两份 evaluator）。
- **技术**：
  - **共享块逐字复制**：`dev-design-planner.md` 与 `code-analyze-planner.md` 插入同一段模块分组条款（字段名与顺序逐字一致），差异只在各自保留的文件子表语义（「新增文件 / 修改文件」vs「被测文件」）。共享块含三字段 + 无归属两类允许 / 两类禁止 + 两条禁令（「子表 MUST NOT 新增『测试单元』列」「已声明入口的模块必须写出该字段，未声明 MUST NOT 编造」）。
  - `修改意图` 单值、四值封闭：`新增行为` / `修改行为` / `纯重构` / `内部实现`；后两值表示公开面不变（见 D-2）。
  - 两份 evaluator 只在既有判据行内追加四条归属判据（D10 / CA2），措辞用「入口」「覆盖」，MUST NOT 复述模型字段名；D1–D9 与 CA1、CA3–CA9 逐字保留。
  - 零路径模板、零字段形态长表、零新增 archi 工具名。

### C2 · 测试设计粒度与落点（test-design-planner / test-design-evaluator）

- **职责**：把「测试单元」定义为独立结构单元——**契约面决定「测什么」，入口决定「测试文件放哪、能不能做模块级」**；两判据都成立才是完整模块级测试。planner 落实七行映射、落点派生、被迫降级与「无测试变更」证据三件套；evaluator 以 T2 / T8-U1 收紧、新增 T12 / T13。
- **文件**：`.../prompts/test-design-planner.md`、`.../prompts/test-design-evaluator.md`。
- **依赖**：`design.md` 的模块分组（章节对齐键）；`archi_module` 的接口面（用例派生唯一来源）与入口读数（落点锚）；planner 仍只命中 `archi_search` + `archi_module`，evaluator 仍矩阵外零 archi 工具名。**取数面只到接口定义与该模块的源公开导出**——生成物（`.i.*`）与生成物读数 MUST NOT 进入本相位取数面。
- **技术**：
  - planner 过程重排为：1 分组键 → 2 框架（逐字保留）→ 3 两判据 + 七行映射 + 有效契约定义 → 4 章节 a–f（4a / 4e 换面，4b / 4c / 4d / 4f 逐字保留）→ 5 落点派生与命名三例 + `main.rs` 例外 → 6 降级与「无测试变更」证据三件套 + 取数面 → 7 不可测试项与分段写入 → 8 自检。
  - 七行映射（planner 第 3 步照录，evaluator 的 T2 / T8-U1 按同一张表判）。表前用一句摘要句覆盖 AC-3 的语义锚：**有效契约 + 入口已声明 ⇒ 模块级；有效契约 + 入口未声明 ⇒ 文件级（被迫降级）；有公共 API 表 + 入口已声明 ⇒ 模块级；其余 ⇒ 文件级；纯重构 / 内部实现 ⇒ 无测试变更**。

    | `design.md` 分组 | 契约面 / 意图 | 测试单元 | 测试面 | 测试文件落点 |
    |---|---|---|---|---|
    | 模块（入口已声明） | 有效契约 | 模块级 | 接口定义的 op / 具名类型 | 入口同级 |
    | 模块（入口已声明） | 无契约但有公共 API 表 | 模块级 | `design.md` 的公共 API / 源公开导出 | 入口同级 |
    | 模块（入口已声明） | 无契约也无 API 表 | 文件级（降级） | 文件公开导出 | 按文件约定 |
    | 模块（入口声明为「无入口」） | 任意 | 文件级 | 文件公开导出 | 按文件约定 |
    | 模块（入口未声明） | 有效契约 | 文件级（被迫降级） | 接口定义的 op / 具名类型 | 按文件约定 |
    | 模块 | 纯重构 / 内部实现（公开面不变） | 无测试变更 | 既有测试 | — |
    | 无归属 | — | 文件级 | 文件公开导出 | 按文件约定 |

  - **入口取数句**：planner 第 3 步写「入口从入口读数取、覆盖从覆盖读数取（均经 `archi_module`）」——其中「从入口读数取」即 AC-4 的取数锚（只认模型已声明的入口，未声明不推定）。
  - **有效契约**：接口定义可解析且有 op 或具名类型；`unreadable` 或 AC 要求接口协议而接口定义缺失 ⇒ 记 `## 不可测试项`，不静默降级（T11 仍判 fail）。
  - evaluator 只动 T2 / T8-U1 两行与过程 4 的清单口径，新增 T12 / T13 两行；T1、T3–T11 与 T8 子项（U2–U5、G1）逐字保留（T5 的「per-file 章节」措辞是保留项，语义按「每个 `###` 章节」读——这是「T1–T11 逐字保留」的代价）。**口径说明**：spec 的「T1–T11 逐字保留」按「除 T2 / T8-U1 的增量换面外」读——这两行正是 delta 点名的换面对象；T11 的语义（契约资产落盘）不变。
  - **字段名纪律**：两份 md 用「入口」表述，`entry` / `resolvedEntry` 零命中；planner 的入口取数句含「从入口读数取」。
  - **标题形态唯一**：planner 中字面串 `### <左侧> -> <测试文件>` 恰出现一次（既有 `matches(...) == 1` 断言保留）。

### C3 · 静态断言面（两处守卫：`phase_table_test.rs` + `orchestration/src/finish_test.rs`；本相位零改动 · 移交测试相位）

- **职责**：把 prompt 换面钉成机械锚——旧 needle 全零命中、新 needle 全在场、清单口径 `T1–T13`，以及「双份字段名逐字一致」「零字段名纪律」「落点 / 降级 / 取数」三类新断言；**第二处守卫**守住清单 ID 序的派生一致性。**断言属测试面**：本相位不写 / 不改这两份文件，交付物是「prompt 文本契约（needle 表）」与「清单 ID 序随动契约」——测试相位以它为同源锚施工（D-7 / D-12）。
- **文件**：`packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/finish_test.rs`（两者本相位零 diff，仅登记）。
- **依赖**：`phase_table_test.rs` 侧——`prompt_text(name)`（读 `src/prompts/<name>.md`）、`prompt_names()`（14 份）、`ARCHI_PROMPT_MATRIX`（8 行 × 5 维，**零改动**）、`ARCHI_TOOLS`（五名，零改动）；`finish_test.rs` 侧——`evaluator_prompts()`（8 份语料）、`finish.rs` 的 `checklist_entries(prompt)` 派生（**零改动**）。
- **技术**：
  - **第一处（`phase_table_test.rs`）**：契约以 needle 表承载——换面 needle / retired needle / `T1–T13` 口径逐行在场；`matches("### <左侧> -> <测试文件>").count() == 1` 保留（测试相位只改注释口径）。
  - **第二处（`finish_test.rs`）**：`parameters的evaluator臂enum逐值对拍八份语料` 的 `expected_ids` 中 `test-design` 臂由 `T1`…`T11` 随动为 `T1`…`T13`。**断言语义不变**是硬口径——仍断言「逐值且有序」；用例名、`expected_ids` 的八相位结构、其余七个相位的期望序、`prompts.len() == 8`、同用例的 `id.enum` 逐值对拍段**逐字不变**；不加新断言、不扩语料、`finish.rs` 零 diff（`id.enum` 由 `checklist_entries(prompt)` 单源派生，清单加两行即自动随动——MUST NOT 把 T12 / T13 硬编码进派生逻辑，出现 `finish.rs` diff 即说明另起了第二份清单副本）。
  - **为什么是两处**：清单 ID 序被两个 crate 的测试各守一份（`workflow` 的 `evaluator语料逐份项数与id序列守卫` 与 `orchestration` 的 `parameters的evaluator臂enum逐值对拍八份语料`）；换面类改动 MUST 先追到所有硬编码它的守卫，只改一处即 `left = T1…T13` / `right = T1…T11` 红（`reports/test/summary.json` 的 `problems` 已实测命中）。
  - 移交约束：换面落地到测试相位闭环前静态断言红，属已知窗口期（与 D-8 的 test-gen 窗口期同性质）；**AC-6 在测试相位闭环后成立**。

### C4 · 装配面与注入矩阵（零改动，反向锚）

- **职责**：保证换面只动文本内容，不动装配结构——14 条 `include_str!` 字面路径、角色表、`(phase, role)` 五维白名单、工具集合断言、`test-gen-*` 全部断言逐字不变。
- **文件**：`.../workflow/src/write/phase_table.rs`（零改动）、`.../infra/agent/src/compose_test.rs`（零改动）、`.../infra/agent/src/compose.rs`（零改动）、`.../prompts/test-gen-generator.md` / `test-gen-evaluator.md`（零改动）、`.../core/orchestration/src/prompt_test.rs`（零改动——其「架构契约资产缺失的归因」段的 `T11` needle 与清单项数无关）。
- **依赖**：无新增。
- **技术**：以 `git diff` 零命中为验收锚；`ARCHI_PROMPT_MATRIX` 仍 8 行 × 5 维（`test-design-planner` 仍 `[true, true, false, false, false]`）。

### C5 · 版本面（`package.json`）

- **职责**：按版本纪律给 desktop 源改动 +1 patch。
- **文件**：`packages/desktop/package.json`。
- **依赖**：`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。
- **技术**：`0.7.40` → `0.7.41`，仅此一行。

### C6 · 架构登记面（零 delta，本相位登记定稿的结论）

- **职责**：本相位对已落地模块的 `path` / `entry` / `relation.apis`、接口定义、模块文档、生成物逐项定稿；本 change 的结论是**全部零改动**。
- **文件**：`.dev-team/architecture/graph/model/*.toml`、`.dev-team/architecture/models/**/*.schema.json`、`.dev-team/architecture/models/**/*.md`、`.i.*`（`INDEX.toml` 是已退役的旧索引生成物，不在本相位的生成物面）。
- **依赖**：读数来自 `archi_drift`（全量、零写盘）与 `archi_module`（元素事实）。
- **技术**：
  - **拓扑 / 登记**：本 change 涉两个元素，`kind` 均 `package`，`path` 各自覆盖本 change 的代码文件——`Backend.Core.Workflow`（`./packages/desktop/src-tauri/crates/core/workflow/`：六份 md + `phase_table_test.rs`）、`Backend.Core.Orchestration`（`./packages/desktop/src-tauri/crates/core/orchestration/`：`finish_test.rs`）。两者 `entry` 均未声明（41/48 之二），proposal「不含 ②」明示不补，**MUST NOT 编造**（含按语言约定推定——`Orchestration` 的 `resolvedEntry` 走约定默认命中属实，但那是工具侧解析结果，不是声明值，按 D-3 不写出）；`relation.apis` 零变化。
  - **接口定义 / 模块文档**：`Backend/Core/Workflow.schema.json` 不在盘（`schemaMissing` 33 条之一）、`Backend/Core/Workflow.md` 不在盘（`docMissing` 35 条之一）——属既有债，proposal「变更范围 - 架构契约资产」逐项写明**本 change 零产出**，本相位 MUST NOT 新建（新建会把 `repo-archi-model` 的冻结读数改掉）。
  - **生成物**：接口定义零变化 ⇒ `.i.rs` / `.i.ts` 逐字节不变，**MUST NOT 调 `archi_generate`**。
  - **生成物基线（清理口径）**：`.dev-team/architecture/graph/INDEX.toml` 是**已退役的旧索引生成物**——提交 `af4975034706` 已删除并移出跟踪，生成器本身也已退役：生产代码零 INDEX 写点（`packages/desktop/src-tauri/crates/core/archi/src/api/render.rs` 只装配两类生成物 `.i.rs` / `.i.ts`；`.../archi/src/api/mod_test.rs:908` 断言「索引生成物已全删」；`.../archi/src/api/emit/mod_test.rs:2` 明写「不产 `INDEX.toml`」；`packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` 的 `archi_generate` 写权只覆盖两类生成物）。**本相位实测**：工作树仍残留一份**未跟踪**的 `INDEX.toml`（8005 B / 442 行，sha256 与 `af4975034706^` 的删除版逐字节一致）——它是该删除版的工作树拷贝，**不是本 change 产物**，也不是任何相位的输入或输出；**残留只可能来自工作树拷贝 / 手工复制**，MUST NOT 归因于生成步。收口动作（tasks §0 / §10）：**显式删除该文件** → 复核 `graph/` 一级 == `{model}`（`ls` 一级恰为 `["model"]`、`git status --porcelain` 零痕）→ 由 `foundation` 的 `仓内graph目录一级只住model`（`crates/core/foundation/src/layout/mod_test.rs`）复跑转绿对拍。删除后它 MUST NOT 重新出现（生成器不产它）；再次出现即判工作树拷贝 / 外部操作。（proposal「变更范围 - 边界」把该清理写作完成态；本设计按本相位实测修正为**收口前待执行**，其余口径不变。）MUST NOT 把它写成「基线保留」，它既不进「变更范围」两张表，也不进 AC-9 的 diff 面。
  - **零拓扑**：零元素 / 零关系 / 零 `kind`；`archi_element` / `archi_relation` 本 change 不落笔。
  - **既有读数**：92 条 warnings（`undeclaredDependency` / `unfulfilledDeclaration`）与 80 条 `apiFindings`（`apiUndeclared` 12 / `docMissing` 35 / `schemaMissing` 33 的计数）是换面前既有事实，本 change 零代码改动 ⇒ 逐项读数不变；收口时以 `archi_drift` 复核（AC-9）。

### C7 · spec delta 与 prompt 的逐字对齐面

- **职责**：`specs/desktop-phase-prompts/spec.md` 由 proposal 相位产出；本相位只做「spec 条款 ↔ prompt 文本 ↔ 断言 needle」三处逐字对齐核对，不改 spec、不改基线。
- **文件**：`openspec/changes/module-definition-test-unit-alignment/specs/desktop-phase-prompts/spec.md`（零改动）、`openspec/specs/**`（零改动）。
- **依赖**：spec 的 `Module Contract` 函数 / 组件 / API / CLI 四张表（本 change 的断言与文本契约同源）。
- **技术**：AC-7 的核对锚是「恰 1 个能力目录 + MODIFIED ×1 + ADDED ×2 + 其余能力零 diff」；本设计把 spec 的 Module Contract 逐条翻译成本文的「prompt 文本契约（needle 表）」，实现期以 needle 表为施工图、以 spec 为验收文本。

---

## 变更清单 (Change Inventory)

### 模块 Backend.Core.Workflow

- 入口：未声明（41/48 之一；按 proposal「不含 ②」不补，MUST NOT 编造）
- 覆盖：`./packages/desktop/src-tauri/crates/core/workflow/`
- 修改意图：`修改行为`

#### 修改文件

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.../core/workflow/src/prompts/dev-design-planner.md` | 过程 3 的「变更清单」条目后插入**模块分组共享块**（见「prompt 文本契约」）：`### 模块 <FQN>` + `入口` / `覆盖` / `修改意图` + `### 无归属` + 两条禁令；保留「新增文件 / 修改文件」子表语义与既有逐层展开句 | C1 / AC-1；不新增 archi 工具名、零路径模板 |
| `.../prompts/dev-design-evaluator.md` | D10 判据行追加四条归属判据（每文件恰一模块或无归属 / 分组与归属读数一致 / 无归属逐条写原因 / 已声明入口的模块必须写出该入口）；D1–D9 逐字保留 | C1 / AC-1；措辞用「入口」「覆盖」，不复述模型字段名 |
| `.../prompts/code-analyze-planner.md` | 过程 4 的「变更清单」条目后插入**同一共享块**（逐字一致）；保留「被测文件」子表语义；执行前提 / 拓扑禁令 / 生成物纪律逐字保留 | C1 / AC-2；与 dev-design 同形 |
| `.../prompts/code-analyze-evaluator.md` | CA2 判据行追加同一组四条归属判据；CA1、CA3–CA9 逐字保留 | C1 / AC-2 |
| `.../prompts/test-design-planner.md` | 过程重排与换面（1 分组键 / 3 两判据 + 七行映射 / 4a 按粒度 / 4e 测试单元入验收范围 / 5 落点派生 / 6 降级与「无测试变更」/ 7 不可测试项与分段写入 / 8 自检）；工具行改「入口读数」；新增命名三例、`main.rs` 例外、「建议上游补入口」、取数面只到接口定义 | C2 / AC-3 / AC-4；4b / 4c / 4d / 4f 逐字保留；零 `entry` / `resolvedEntry` |
| `.../prompts/test-design-evaluator.md` | T2 改「左侧按粒度判」；T8-U1 取消「两者同判」；新增 T12 / T13 两行；过程 4 清单口径 `T1–T11` → `T1–T13`；T1、T3–T11 与 T8-U2–U5 / T8-G1 逐字保留 | C2 / AC-5；整篇零 archi 工具名 |

#### 测试文件（纯登记：本相位零改动）

> 断言属测试面：`phase_table_test.rs` 的 needle 换面与新增断言**移交测试相位**，本相位对该文件零 diff（D-7）。本相位只交付「prompt 文本契约（needle 表）」作同源锚——旧 needle 零命中 / 新 needle 在场 / `T1–T13` 口径 / `matches("### <左侧> -> <测试文件>").count() == 1` 保留（只改注释口径）。**AC-6 在测试相位闭环后成立**。

| 文件 | 本相位状态 | 移交内容（断言对象 = prompt 正文的 needle） |
|---|---|---|
| `.../workflow/src/write/phase_table_test.rs` | 零改动（纯登记；施工状态：已由测试相位承接落地） | 按 proposal「变更范围 - 测试文件」列明的换面与新增断言，由测试相位以 needle 表对拍落地；反向锚 `ARCHI_PROMPT_MATRIX` / `compose_test.rs` / `test-gen-*` 的零改动在本相位以 `git diff` 核对 |

### 模块 Backend.Core.Orchestration

- 入口：未声明（41/48 之一；按 proposal「不含 ②」不补，MUST NOT 编造——`resolvedEntry` 走约定默认命中属实，但按 D-3 不作声明值写出）
- 覆盖：`./packages/desktop/src-tauri/crates/core/orchestration/`
- 修改意图：`内部实现`（公开面不变：只改既有守卫的期望数据，不新增 / 修改公开面；`finish.rs` 的 `id.enum` 派生规则零 diff）。按七行映射第 6 行，该模块不出模块级测试章节——`finish_test.rs` 的改动由**文件级（断言面）**测试单元承接，与该判定不冲突（改的是既有守卫的期望数据，不是行为面）

#### 测试文件（纯登记：本相位零改动 · 清单 ID 序的第二处守卫）

> **同一换面在两处守卫**（D-12）：清单 ID 序由 `checklist_entries(prompt)` 单源派生，`workflow` 与 `orchestration` 两个 crate 的测试各守一份。只改 `phase_table_test.rs` 一处即红——`reports/test/summary.json` 的 `problems` 已实测命中该用例（`left = T1…T13` / `right = T1…T11`）。回归用例由 test-design 补、施工由 test-gen 承接。

| 文件 | 本相位状态 | 移交内容（断言对象 = `expected_ids` 的 `test-design` 臂） |
|---|---|---|
| `.../core/orchestration/src/finish_test.rs` | 零改动（纯登记；施工状态：待随动） | `parameters的evaluator臂enum逐值对拍八份语料` 的 `test-design` 期望 ID 序 `T1`…`T11` → `T1`…`T13`（**随动、断言语义不变**）：仍断言「逐值且有序」；用例名、`expected_ids` 的八相位结构、其余七个相位的期望序、`prompts.len() == 8`、同用例的 `id.enum` 逐值对拍段**逐字不变**；不加新断言、不扩语料、`finish.rs` 零 diff。MUST NOT 被读成「可以顺带加断言」 |

### 无归属

| 文件 | 修改 | 原因 |
|---|---|---|
| `packages/desktop/package.json` | `version` `0.7.40` → `0.7.41` | 不在任何模块的覆盖范围内（`Desktop` 的 `path` 是 `./packages/desktop/src/`，包清单在 `src/` 之外）；版本纪律要求的机械随动，无模块归属（C5 / AC-9） |
| `openspec/changes/module-definition-test-unit-alignment/reports/ac8-drill.md` | AC-8 演练结论落盘 | 本 change 目录属销账面外，不在任何模块覆盖范围内；验收产物，不是实现文件 |

### prompt 文本契约（needle 表 —— 断言与正文的同源锚）

> 本 change 的「接触面」是 prompt 文本的必需字面串；下表即施工图。实现时**先落正文、再按表逐行对拍正文**；断言面由测试相位以同一张表对拍（D-7）。

| 文件 | 必含 needle（新增 / 换面） | 必零命中（retired / 纪律） |
|---|---|---|
| `dev-design-planner.md` / `code-analyze-planner.md`（共享块） | `### 模块 <FQN>`、`模块 FQN`、`` `入口` ``、`` `覆盖` ``、`` `修改意图` ``、`新增行为`、`修改行为`、`纯重构`、`内部实现`、`公开面不变`、`### 无归属`、`子表 MUST NOT 新增「测试单元」列`、`已声明入口的模块必须写出该字段，未声明 MUST NOT 编造`、`范围重叠` | `.dev-team`、`architecture/models`、`graph/model`（零路径模板）；`测试单元` 只许出现在禁令句内 |
| `dev-design-evaluator.md` / `code-analyze-evaluator.md` | `每个变更文件恰在一个模块分组或无归属`、`分组与归属读数一致`、`无归属逐条写原因`、`模型已声明入口的模块必须写出该入口` | 不复述 `entry` / `resolvedEntry` / `path` 字段名（用「入口」「覆盖」） |
| `test-design-planner.md` | `契约面决定「测什么」`、`入口决定「测试文件放哪、能不能做模块级」`、`有效契约`、`模块级`、`文件级`、`无测试变更`、`公开面不变`、`测试文件与入口同级`、`lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx`、`main.rs`、`#[cfg(test)]`、`入口未声明 ⇒ 文件级`、`MUST NOT 出模块级章节`、`建议上游补入口`、`从入口读数取`、`有契约面 ⇒ 左侧写模块 FQN`、`无契约面（该模块没有接口定义）`、`或入口未声明 ⇒ 降级写源文件路径`、`有效契约且入口已声明的模块恰一个模块级章节`、`MUST NOT 按源文件拆章`、`## 不可测试项` | `同一模块根可出现多次`、`左侧写模块根路径`、`模块根`、`entry`、`resolvedEntry`、`.dev-team`、`architecture/models`、`graph/model`；`### <左侧> -> <测试文件>` 恰 1 次 |
| `test-design-evaluator.md` | `左侧按粒度判`、`**左侧按粒度判**`、`模块级 = 模块 FQN`、`文件级 = 文件路径`、`\| T12 \|`、`\| T13 \|`、`T1–T13`、`测试文件与入口同级`、`lib.rs → lib_test.rs`、`入口未声明`、`MUST NOT 出模块级章节`、`main.rs` | `左侧为文件路径或模块根路径`、`有契约面的模块写模块根，两者同判`、`左右两侧为文件路径`、`T1–T11`、`模块根`、`entry`、`resolvedEntry`、全部 archi 工具名 |

### 清单 ID 序随动契约（`orchestration/src/finish_test.rs` —— 第二处守卫的同源锚）

> 本 change 的第二处「接触面」是清单 ID 序的消费面。该守卫按 `expected_ids` 的相位臂逐份对拍 prompt 静态清单的 ID 序，故它的「needle」是**一段有序 ID 列表**，用结构断言表达而非字面串：

| 断言对象（同一用例 `parameters的evaluator臂enum逐值对拍八份语料` 内） | 换面 / 随动 | 逐字不变（MUST NOT 改） |
|---|---|---|
| `expected_ids` 的 `test-design` 臂 | `T1`…`T11` → `T1`…`T13`（追加 `T12` / `T13`，顺序即清单顺序） | 「逐值且有序」的断言语义 |
| 同臂以外的七份相位臂（`proposal` / `dev-design` / `implement` / `test-gen` / `code-review` / `code-analyze` / `acceptance`） | — | 期望序逐字不变 |
| 用例名、`expected_ids` 的八相位结构、`prompts.len() == 8` | — | 逐字不变 |
| 同用例的 `id.enum` 逐值对拍段 | — | 逐字不变（`id.enum` 仍由 `checklist_entries(prompt)` 派生） |
| `.../core/orchestration/src/finish.rs` | — | 零 diff（MUST NOT 把 T12 / T13 硬编码进派生逻辑） |

### 报告产物（摘要；归属见 `### 无归属`）

| 文件 | 说明 |
|---|---|
| `reports/ac8-drill.md` | AC-8 演练结论：取既有 change 的 `design.md` 按本 delta 的模块层级重排、`test-design.md` 按新映射重判粒度与落点，逐条比对 test-gen 现状解析面（5 列用例表 / 与源文件同目录 / G1–G3），写明命中冲突与产物可解析性。验收手段，不改任何 prompt（已在 `### 无归属` 登记路径与原因） |

<!-- 新增文件：无——本 change 零新增源码 / 资源文件；AC-8 的演练报告 `reports/ac8-drill.md` 是验收产物，已在「无归属」登记。 -->

<!-- 公共函数 / API：不适用——本 change 零导出面。六份角色 md 是编译期静态文本（`include_str!`），Rust 侧零源码改动（两处断言文件 `phase_table_test.rs` / `orchestration/src/finish_test.rs` 的断言面由测试相位承接，本相位零 diff），无模块级导出函数 / CLI 子命令 / HTTP 端点；文本契约以「prompt 文本契约（needle 表）」与「清单 ID 序随动契约」承载。 -->

<!-- 类型定义：不适用——零新增 / 修改类型；`PhaseAgentSpec` / `PhaseDefinition` / `StepNode` / `RunStepKind` 逐字不变。 -->

<!-- 配置：不适用——零配置键新增 / 修改；`packages/desktop/package.json` 的 `version` 是版本纪律字段，已在「无归属」登记。 -->

---

## 数据模型 (Data Model)

本 change 不改任何持久化模型；「数据模型」是**产物文档的形制**与**编译期静态文本的承载**：

| 模型 | 字段 | 关系 | 持久化 |
|---|---|---|---|
| `design.md` 的模块分组（新增形制） | `### 模块 <FQN>`（身份与对齐键）；`入口`（单值；仅模型已声明时写出）；`覆盖`（可多条）；`修改意图`（单值四值封闭）；`### 无归属`（文件 + 原因） | 模块分组下挂文件子表（新增 / 修改，或被测文件）；无归属与模块分组互斥 | md 文件（change 目录），无数据库 |
| `test-design.md` 的章节形制（语义换面） | `## 验收范围` 的 `被测文件或模块` 列；`### <左侧> -> <测试文件>`（左侧按粒度：模块 FQN / 文件路径）；`#### 待测功能` / `#### 用例` / `#### Mock策略`；`## 不可测试项` | 每个测试单元一个 `###` 章节；模块级章节的右侧由入口派生 | md 文件（change 目录），无数据库 |
| `PhaseAgentSpec.prompt`（零改动） | `&'static str` | 14 条 `include_str!` 装配；本 change 改其中 6 份的文本字节 | 无（编译期常量，不落库） |
| 清单 ID 序（`expected_ids` 的八相位臂，零结构改动） | `[(&str, &[&str]); 8]` 中 `test-design` 臂 `&[&str]` | 由 `finish.rs` 的 `checklist_entries(prompt)` 单源派生出的 `id.enum` 与本表逐值对拍；本 change 只让 `test-design` 臂由 11 项变 13 项 | 无（测试内联常量，不落库） |

**持久化零改动**：store schema / `RunNodeRecord` / `PhaseRecord` / golden wire contract 全部不触（proposal「零 DTO / 零生成物」）。

---

## 路由 / API 设计 (Route / API Design)

<!-- 不适用：零命令 / 零端点 / 零工具面变化。相位步序列、写权矩阵、决策 prompt、archi 工具入参出参全部逐字不变（proposal「工具面：不新增」与 `desktop-change-orchestration` 零 delta）。 -->

---

## 依赖 (Dependencies)

### 运行时依赖

- 零新增——`include_str!` 为 std 宏；prompt 文本是编译期常量，无新 crate、无新命令、无新 IPC。

### 构建 / 测试依赖

- 零新增——断言面移交测试相位，沿用既有 `std::fs::read_to_string` 与 `assert!` / `assert_eq!`；测试运行器不变。

---

## 决策留痕

| ID | 决策 | 理由 / 代价 |
|---|---|---|
| D-1 | **分组与粒度分属两级**：`design.md` 只登记模块（FQN / 入口 / 覆盖 / 意图 + 无归属），`test-design.md` 判测试单元与落点 | 两处判据各写一份会漂移；design 提前判粒度等于把 test-design 的判据复制进上游 |
| D-2 | **`修改意图` 单值、四值封闭**；同一模块出现多种意图时取公开面变化更强的值（`新增行为` > `修改行为` > `纯重构` / `内部实现`） | 下游只需机械判「公开面是否变化」；开放取值或集合值会把判断推回人。spec 只钉四值封闭，单值性由本设计定 |
| D-3 | **入口只用模型声明值**：未声明即省略该字段，不推定（含「按语言约定补默认入口」）；未声明的后果由 test-design 的降级承接 | 入口是唯一落点锚；推定会让 design 与模型读数不一致（D10 判据②），也让落点不可机械审计 |
| D-4 | **落点派生命名三例 + `main.rs` 例外**：`lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx`；`main.rs` 走内联 `#[cfg(test)]` 或记 `## 不可测试项` | 三例覆盖本仓 Rust / TS / TSX 入口；`main.rs` 无库目标，不为凑落点新建库目标 |
| D-5 | **T12 的唯一性只约束「本次有测试变更的有效契约模块」**：纯重构 / 内部实现的「无测试变更」模块不出章节、不归 T12；有效契约模块按源文件拆章即 fail。T12 按 spec 只锚有效契约；「有公共 API 表」模块的唯一性由 T2 / T8-U1 的粒度一致性承接 | 映射第 6 行（无测试变更）与 T12 的「恰一个章节」直接冲突；T12 是新增判据，把例外写进判据行即可消解，不动 T1–T11 |
| D-6 | **取数面只到接口定义**：测试面取接口定义与该模块的源公开导出；生成物与生成物读数不进 test-design；两份 md 用「入口」表述，`entry` / `resolvedEntry` 零命中 | 生成物归 test-gen 相位（那时入口已落盘）；字段名是工具响应面，prompt 只承诺语义 |
| D-7 | **断言面移交测试相位**：本相位只改 prompt 正文（+ 版本 patch），两处断言文件（`phase_table_test.rs` / `orchestration/src/finish_test.rs`）零 diff；断言换面、新增断言与清单 ID 序随动由测试相位（test-design 出用例、test-gen 施工）承接，以 needle 表 + 「清单 ID 序随动契约」为同源锚（旧 needle 零命中 / 新 needle 在场 / `T1–T13` 口径；`matches(...) == 1` 只改注释） | 断言属测试面，规划相位不排测试任务（相位职责分工）；代价是换面落地到测试相位闭环前静态断言红——已知窗口期，本相位以 `cargo check --all-targets` 作编译闭合（断言为运行期 `assert!`，不影响编译） |
| D-8 | **test-gen 不同批**：`test-gen-*` 的 5 列用例表 / 与源文件同目录 / G1–G3 逐字保留 | 窗口期是已知代价；本 change 只把 test-design 侧的设计对齐，产物形态的解析面由后续变更承接（AC-8 记账） |
| D-9 | **架构面零产出**：模型 54/127 零改动；`Backend.Core.Workflow` 与 `Backend.Core.Orchestration` 的 `entry` 均不补、`Workflow.md` / `Workflow.schema.json` 不新建；不调 `archi_generate` | 入口债与契约债属独立治理轮；本 change 只把「未声明」当一等状态，补资产会把冻结读数与另一轮治理混在一起 |
| D-10 | **版本 patch +1**：`package.json` `0.7.40` → `0.7.41`；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 不随动 | `AGENT.md` 版本纪律；crate 版本行独立 |
| D-11 | **spec delta 零改动**：`specs/desktop-phase-prompts/spec.md` 是 proposal 相位产物，本相位只做逐字对齐核对；`openspec/specs/**` 基线 zero-touch | delta-only 纪律；spec 的 Module Contract 已给出断言表，design 不复制第二份判据 |
| D-12 | **清单 ID 序的两处守卫同批随动**：`phase_table_test.rs`（`evaluator语料逐份项数与id序列守卫`）与 `orchestration/src/finish_test.rs`（`parameters的evaluator臂enum逐值对拍八份语料`）都硬编码 test-design 的 ID 序，换面 MUST 两处同批改为 `T1`…`T13`；**断言语义不变**（仍逐值且有序），不加新断言、不扩语料、`finish.rs` 零 diff | `id.enum` 由 `checklist_entries(prompt)` 单源派生，清单加两行即自动随动；只改一处即红（`reports/test/summary.json` 实测命中）。「语义不变」写进决策是为了挡住「顺手加断言」的扩权——本 change 只换期望数据 |

---

## 提案风险的落点

| 风险 | 本设计的落点 |
|---|---|
| Prompt-only 可被绕过 | C1 / C2 给条款，C3 给 needle 表（机械锚，移交测试相位）；D10 / CA2 / T2 / T8-U1 / T12 / T13 是硬判据 |
| 无归属滥用 | 共享块写死允许 / 禁止两类 + 「每条写原因」；evaluator 判据②以归属读数对拍 |
| 「无测试变更」滥用 | planner 第 6 步三件套（意图 / 公开面未变的证据 / 保留的既有测试）；判据是公开面是否变化 |
| 空白 schema / `unreadable` 静默降级 | planner 第 3 步「有效契约」定义 + 第 7 步 `## 不可测试项`；T11 逐字不变 |
| Rust 二进制入口 | D-4 的 `main.rs` 例外 |
| 41/48 无入口 | D-3 + 降级路径 + 「建议上游补入口」；本 change 不补模型 |
| test-gen 窗口期 | D-8 + AC-8 演练报告 |
| 断言与正文逐字对拍 | D-7 断言面移交测试相位，needle 表作同源锚；本相位以 `cargo check --all-targets` 作编译闭合，静态断言红属已知窗口期 |
| 清单 ID 序有第二处守卫，漏登即红 | D-12 + C3 两处登记：`phase_table_test.rs` 与 `orchestration/src/finish_test.rs` **同批**随动为 `T1`…`T13`，只改一处即红（首轮已实测）；「断言语义不变」MUST NOT 被读成「可以顺带加断言」 |
| 分组与模型读数不一致 | 共享块写「分组是登记层事实」；D10 / CA2 判据② |
| 本 change 自身元素缺资产 | C6 逐项写明零产出；MUST NOT 新建 `Workflow.md` / `Workflow.schema.json` |
| `entry` / `resolvedEntry` 漏入 test-design | C2 字段名纪律 + C3 断言零命中（当前基线即零，属防回退） |

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| AC-1 · design.md 模块层级（dev-design 侧） | C1 共享块 + D10 四条判据；needle 表首行 |
| AC-2 · code-analyze 同形 | C1 共享块逐字复制；CA2 四条判据 |
| AC-3 · 粒度映射（test-design 侧） | C2 第 3 步两判据句 + 七行映射 + 降级三句 |
| AC-4 · 落点派生 | C2 第 5 步落点名 + 三例 + `main.rs` 例外；第 3 步「从入口读数取」；字段名纪律 |
| AC-5 · evaluator 清单换面 | C2 T2 / T8-U1 / T12 / T13 + 过程 4 口径；needle 表末行 |
| AC-6 · 静态断言换面 | C3 的 needle 表 + 「清单 ID 序随动契约」即移交契约；`phase_table_test.rs` 的换面 / 新增断言与 `orchestration/src/finish_test.rs` 的 ID 序随动均由测试相位承接——**AC-6 在测试相位闭环后成立**；C4 反向锚（`ARCHI_PROMPT_MATRIX` / `compose_test` / `test-gen-*` / `prompt_test.rs` 的 `T11` needle）在本相位以零 diff 核对；`finish.rs` 零 diff 由 D-12 钉住 |
| AC-7 · spec delta 形态 | C7：spec 已产出、零改动；三处逐字对齐核对；基线 zero-touch |
| AC-8 · 一次真实 change 演练 | 「报告产物」表 + tasks §9：对象 `archi-assets-phase-responsibility`，结论落 `reports/ac8-drill.md` |
| AC-9 · 零越界面 | C5 版本；C6 零架构 + 收口前**显式删除**残留 `INDEX.toml` 并按 `graph/` 一级 == `{model}` 对拍（见 C6 / 「边界」）；C4 零工具面 / DTO；任务收口节以 `git status --porcelain` 逐行销账 |

---

## 待决问题 (Open Questions)

- **Q-1 · code-analyze 的 `修改意图` 在 test-only 流没有对应值**：四值都是「代码侧意图」；test-only 的被测模块代码不变，若照填 `纯重构` / `内部实现`，映射第 6 行会把该模块判成「无测试变更」，与「补测试」的流程目的相悖。本设计按 spec 字面实现（四值封闭、七行映射照录），**不擅自增第五值**；建议后续 proposal 修订二选一：① 为 test-only 增一个值（如 `补测试`）；② 把映射第 6 行限定为 dev-design 流。该问题不影响本 change 的 prompt 换面与断言（AC-2 只要求同形）。
- 其余无遗留：`修改意图` 的单值性由 D-2 定稿（混合意图取公开面变化更强的值）；AC-8 的演练对象、落盘路径、`main.rs` 例外、T12 的「无测试变更」例外均已在 D-4 / D-5 与任务节定稿。

---

## 边界

- `openspec/specs/**` 基线 zero-touch；本 change 目录与 `specs/` delta 不在销账面。
- `test-gen-generator.md` / `test-gen-evaluator.md` 零 diff（D-8）。
- `proposal-*` / `implementation-*` / `code-review-evaluator` / `acceptance-evaluator`（其余 6 份 md）零 diff；`phase_table.rs`、`compose.rs`、`compose_test.rs` 零 diff。
- 架构模型 / 接口定义 / 模块文档 / 生成物零 diff；不调 `archi_element` / `archi_relation` / `archi_generate`。
- 不新增 archi 工具、不改 DTO、不改 `src/types/generated/**`、不需要 `bindings:export`。
- `phase_table_test.rs` 与 `orchestration/src/finish_test.rs` 本相位零 diff（断言面移交测试相位，D-7 / D-12）；AC-6 在测试相位闭环后成立；`finish.rs` 零 diff（ID 序派生单源）。
- `.dev-team/architecture/graph/**` 零出现：`graph/` 一级只住 `model/`——`INDEX.toml`（提交 `af4975034706` 的删除版工作树拷贝，非本 change 产物）**本相位实测仍在盘**（未跟踪、8005 B / 442 行）；索引生成已退役、`archi_generate` 只写两类生成物 ⇒ **收口前显式删除**并复核 `graph/` 一级 == `{model}`；删除后不会重建，再次出现只能来自工作树拷贝 / 外部操作，MUST NOT 归因于生成步；**MUST NOT 以「基线保留」身份回到工作树或销账面**。
- 本 change 的模块归属自查（D10 判据②）：六份 md + `phase_table_test.rs` 归 `Backend.Core.Workflow`、`finish_test.rs` 归 `Backend.Core.Orchestration`、`package.json` 与 `reports/ac8-drill.md` 归 `无归属`——本清单自身即按新形制书写，无「一个文件两处登记」。
