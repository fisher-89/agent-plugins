# 设计: proposal-test-file-granularity

> **变更**: `proposal-test-file-granularity`（提案阶段的测试范围补一个计量单位：模块为计量单位、模块的接口协议为表述口）
> **输入**: 本目录 `proposal.md`（定稿，含 R1–R11 风险表）、`explore.md`（§一–§七）、`specs/desktop-phase-prompts/spec.md`（delta，proposal 相位已产出）、`reports/baseline/summary.json`（0.7.42 基线：11679 pass / 0 fail）、`reports/archi/20261204T0937331769356Z.json`（proposal 相位的 ArchiCheck 报告）
> **性质**: **一处文本增量 + 一处登记定稿**——`proposal-planner.md` 的约束节 +1 条 bullet（定稿文本逐字）、`desktop-phase-prompts` 的一个 MODIFIED 整段（diff 恰三处）、`phase_table_test.rs` 一条新增用例（已由测试相位落地于 `:5253`）；外加 `Backend.Core.Workflow` 的登记定稿（`entry` 显式声明 + 接口定义留白落盘 + 模块文档落盘，见 C5）。零代码逻辑、零 DTO、零 IPC、零生成物、**零架构拓扑**（元素 / 关系 / `kind` / 层级一个不动）、零 `openspec/specs/**` 基线改动（本相位零触碰）。
> **模型读数（本相位实测，`archi_drift` / `archi_api`）**: `status = warnings`、`passed = true`、54 元素 / 142 关系、`structuralErrors = []`、`byGate = { off: 54 }`、`warnings = 27` / `suppressed = 1`、`scan = { scannedFiles 434, matched 48, unmatched 2, excluded 361, unresolved 4 }`；`archi_api check` 三类生成物差异（`mismatched` / `orphaned` / `missing`）**全空**，`archi_generate` 实测 `written = []` / `unchanged = 4` / `conflicts = []`（幂等，零冲突）。`apiFindings` 由登记前的 `{ total 113 → apiEntryMissing 41, docMissing 35, schemaMissing 33, apiUndeclared 4 }` 变为 `{ total 111 → apiEntryMissing 40, docMissing 34, schemaMissing 32, apiUndeclared 5 }`——**四个方向都随登记落盘而动，逐项成因与替代口径见 C5 与「待决问题 · Q-5」**。`modelHash = sha256:ec9ab941…8747fd`（较 proposal 相位 `a01878ab…863b` 变化，成因是 `entry` 一条声明 + 两份契约资产落盘；**拓扑零字节改动**）。
> **架构登记面**: 本 change 落在元素覆盖范围内的代码文件只有 `Backend.Core.Workflow`（`kind = package`，`path` = `./packages/desktop/src-tauri/crates/core/workflow/`）下的两份（`prompts/proposal-planner.md` + `write/phase_table_test.rs`）；本相位对该元素的登记定稿 = **一处声明 + 两份资产落盘**——`entry` 按代码事实显式声明为 `./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（crate 根在盘且是模块入口，与同层 `Backend.Core.Foundation` / `Backend.Core.Archi` 同形；非「按语言约定推定」，是文件事实）、`Backend/Core/Workflow.schema.json` 写**留白空 schema**（`$defs {}` + `properties {}`）、`Backend/Core/Workflow.md` 写模块文档（五段：职能 / 承载理由 / 不变量 / 契约面 / 不归它管）。`relation.apis` 零变化；生成物零新增（留白接口面不产生 `.i.*`，`lib.i.rs` 未生成，`archi_generate` 幂等）。`packages/desktop/package.json` 在 `Desktop` 的 `path`（`./packages/desktop/src/`）之外 ⇒ 无元素归属（见「无归属」）。
> **落笔顺序**: 拓扑零 delta、接触面有一处登记定稿 ⇒ 落笔为 **prompt 条款本体（C1）→ spec delta 对齐核对（C2，零改动）→ 断言面登记与对拍（C3，用例已落地）→ 版本（C4）→ 架构登记与两份契约资产落盘（C5，先行于收口）→ 装配面反向锚（C6）**。delta spec 已钉死条款字面量与 scenario；本设计只定**实现口径**：条款落在哪一行、与哪几条既有守卫同源、断言集为何是 AC-1 的六串、spec 侧只改三处而 `:114` 逐字不动的机械边界，以及 C5 的三项登记**为什么是这三项、不是更多**。

---

## 架构组件 (Architecture Components)

### C1 · prompt 条款本体（`prompts/proposal-planner.md` 约束节，改）

- **职责**：给「变更范围 - 测试文件」补上**计量单位与表述口**——一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），不按源文件的公开导出逐条铺开；模块没有接口定义时才退回按文件计。只加告知、不加闸：条款自足（本相位只定范围粒度，不展开到操作 / 类型级），**零跨相位指路**。
- **文件**：`packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`（约束节，落在 `:39`「理由文档的落点」与 `:40`「叙事内容用简体中文」之间，插入后文件由 40 行变 41 行）。
- **依赖**：`.../workflow/src/write/phase_table.rs` 的 `include_str!` 字面装配（**零改动**：改文本即改编译期内嵌字节）；条款的**可执行凭据**是 `archi_module` 的既有读数（入口三态 + 接口面键名摘要）——**零新增工具义务**：`proposal-planner` 的注入矩阵那一格仍 `[module, search, api=false, drift, scaffold]`，条款 MUST NOT 要求 `archi_api` 或归属反查。
- **技术**：
  - 逐字定稿（含反引号，一字不改）：

    ```text
    - 「变更范围 - 测试文件」以**模块**为计量单位、以**该模块的接口协议**为表述口——一个模块计一处测试范围（其下源文件按 `模块 -> 文件` 二级从属），不按源文件的公开导出逐条铺开；模块没有接口定义时，才退回按文件计。本相位只定范围粒度，不展开到操作 / 类型级。
    ```

  - **为什么落约束节而不是过程 4 行尾**（proposal D2 的实现口径）：过程 4 那行实测 **686 字符**且是「契约资产清单责任」的唯一承载（`phase_table_test.rs` 的 `提案规划者契约资产清单责任` 以 `lines().find(|line| line.contains("架构契约资产清单"))` 定位它）——追加到 800+ 字符压测不划算；约束节是既有「产物该长什么样」条款的容身处（工具行 / 写面 / 两条禁令 / 自查边界 / md 落点 / 语言纪律都在此）。
  - **零改动面（逐行列出，便于收口对拍）**：过程 4（`:20`，686 字符）/ 工具行（`:34`）/ 架构写面三件套（`:35`）/ 两条禁令（`:36`）/ 写面与边界（`:37`）/ 自查边界（`:38`）/ md 落点（`:39`）/ 语言纪律（`:40`，插入后为 `:41`）——逐字不变。
  - **与既有守卫的相容性（本设计的硬约束，逐条实测）**：
    - `提案规划者只写拓扑且两条禁令在场`（`:4986`）：四串 retired（`契约落盘责任` / `本相位 MUST 完成落盘` / `` `archi_api` 起草 `` / `` `archi_generate` 刷新生成物 ``）与 `dev-design` / `测试向工作流没有` 零命中 ⇒ 新 bullet 不含任一。
    - `提案planner工具行读四写两`（`:3956`，工具行）与 `读五件`（`:4290`，**全文** `!proposal.contains("archi_api")`）：`proposal-planner` 全文零 `archi_api` ⇒ 新 bullet 不提该工具名。
    - `三份写权planner零形态长表与零路径模板`（`:4246`）：三份写权 md 全文零字段形态行（`kind = "` / `api = "` / `path = [` / `entry = "` / `doc = "` …）与零路径模板（`.dev-team/architecture/` / `.dev-team`）⇒ 新 bullet 全用自然语言，零「键 = 值」行、零架构域目录字面量。
    - `起草相位工具行零死指代与路径模板`（`:4644`）：`line_with(name, "`archi_generate`")` 取**首个**命中行 ⇒ `archi_generate` 仍只在`:36`「两条禁令」行出现，新 bullet 不含它。
    - `起草相位md责任句零手拼路径`（`:4725`）：以 `split('。')` 取含「理由文档的落点」的句段 ⇒ 新 bullet 自成一句（自带 `。`）、不含该串，落点句段仍止于「（导出名归接口定义）」；新 bullet 亦零 `.dev-team` / `architecture/models` / `models/` 路径模板。
    - `角色md零跨相位落地指路`（`:5016`）：14 份 md 全文零 `相位落地` / `后续相位` / `测试向工作流没有` / `backtrack` ⇒ 新 bullet 用「本相位只定范围粒度」表述，零跨相位指路。
    - `写权相位三处含写面与自查`（`:3750`）/ `三工具名并集与矩阵一致`（`:3166`）/ `锁定侧十一份写入约束按产物分档`（`:3791`）：分别只查 `stale_stances()` 旧立场句、`archi_*` 越权名、锁定侧（`proposal-planner` 是写权侧，跳过）⇒ 零冲突。
  - **措辞取舍**（沿 proposal §二）：写「计一处测试范围」而非「一个测试文件」（落点归 `test-design` 的 T13，proposal 越权定落点会与该判据打架）；写「`模块 -> 文件` 二级从属」而非新词（复用 `design.md` 两相位 planner 既有的 `### 模块 <FQN>` + 文件子表词汇，三段同构、零新词）。

### C2 · spec delta 对齐面（零改动 · proposal 相位产物）

- **职责**：`specs/desktop-phase-prompts/spec.md` 由 proposal 相位产出；本相位只做「spec 条款 ↔ prompt 文本 ↔ 断言 needle」三处逐字对齐核对，不改 spec、不改基线。核对结论：**已对齐**（`Module Contract` 的函数表给出 prompt 的改 / 零改面，`Component` 表给出断言位置与新旧 needle，API / CLI 两张表声明零变化）。
- **文件**：`openspec/changes/proposal-test-file-granularity/specs/desktop-phase-prompts/spec.md`（**零 diff**）、`openspec/specs/**`（**零 diff**，基线 zero-touch）。
- **依赖**：基线 `openspec/specs/desktop-phase-prompts/spec.md:73`–`:240`（`### Requirement: 桌面端特性适配（迁移是改写非搬运）`，168 行、21 条 `#### Scenario:`；行号为 proposal 相位读数）。
- **现状（回溯后）**：归档提交已把 delta 并入基线（基线行号整体后移），本相位**不回滚基线、也不改 delta**；C2 的三处 diff 是 proposal 相位的核对记录，现状复核口径为「delta 与基线同文」（Q-6）。
- **技术**：
  - **形态实测（proposal 相位；AC-2 的核对锚）**：delta 恰 1 个能力目录；`## MODIFIED Requirements` 一个块；requirement 标题与基线 `:73` 逐字一致；delta 段＝`:15`–`:189`（175 行、22 条 scenario，含新增 1 条）；与基线 `:73`–`:240` 逐行对拍**恰三个 hunk**——① `:107` 计数 `五件事` → `七件事`；② 插入新第 6 条「测试范围的计量单位」、原第 6 条「自查」顺延第 7 条；③ 新增 scenario `测试范围按模块计量`（+6 行）。除这三处外逐行相同。
  - **反向锚（最易误伤）**：基线 `:114`「`dev-design-planner` / `code-analyze-planner`（登记与接触面相位）SHALL 指示五件事」**计数正确**（实列 5 条），**MUST NOT 随 `:107` 一起改**；两处形近（`:107` 错、`:114` 对）。
  - **计数只出现在 spec、不入测试**：`grep` 实测 `phase_table_test.rs` / `finish_test.rs` 等测试面零 `五件事` / `七件事` / `指示五` / `指示七` 命中 ⇒ 计数修正**不动任何代码**，这使「spec 走 MODIFIED 整段」的代价只有文本面。
  - **本相位零修改**：delta 已定稿，本设计只在「prompt 文本契约（needle 表）」里把它翻译成施工锚；MUST NOT 在此相位重写 scenario 措辞。

### C3 · 静态断言面（`write/phase_table_test.rs`，新增一条用例 · 已由测试相位落地）

- **职责**：把 prompt 条款钉成机械锚——新增用例断言 prompt 正文的六串在场。**断言属测试面**：本相位不写 / 不改该文件，交付物是「prompt 文本契约（needle 表）」与「既有三条用例零 diff」两项同源锚（D-7）。
- **文件**：`packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`（本相位零 diff，仅登记）。
- **落地状态（回溯后的实测读数）**：用例 `提案规划者测试范围按模块计量` 已由测试相位施工，现落在 `phase_table_test.rs:5253`（`write::phase_table_test` 下，六串正向 needle、零 retired）；相对本 change 实现提交的 diff 恰一处 `+19` 块，既有三条用例逐字零 diff。本相位只对拍、不重复施工。
- **依赖**：`prompt_text(name)`（读 `src/prompts/<name>.md`）、`prompt_names()`（14 份）、`ARCHI_PROMPT_MATRIX`（8 行 × 5 维，**零改动**）、`stale_stances()`（旧立场句集，零改动）。
- **技术**：
  - **落点**：新增用例 `提案规划者测试范围按模块计量`，追加在 `提案规划者自查边界只到拓扑类`（`:5229`–`:5246`）之后——与既有三条 proposal 用例（`:4986` / `:5204` / `:5229`）同区、同式，形成「拓扑 / 契约资产 / 自查边界 / 测试范围」四条相邻的 proposal 纪律锚。
  - **断言集 = AC-1 的六串**（正文 needle，**零 retired**）：见下表。spec 的 scenario 把这六串写成「五串 + 一句边界」两组，AC-1 写成六串——同一文本的两种分组，**不冲突**；断言按 AC-1 的六串全断言（口径定稿见 D-9）。
  - **零 retired 断言**（proposal D6）：新规则没有旧形态，且 `不按源文件的公开导出逐条铺开` 自身包含旧形态子串——照本仓「旧表述零命中」的惯例写反向断言会**自打**。
  - **既有三条用例逐字不动**：`:4986`（四串拓扑纪律 + 四条 retired + `!contains("dev-design")`）/ `:5204`（`lines().find("架构契约资产清单")` + 7 个 piece）/ `:5229`（`lines().find("自查边界")` + 7 个 piece）——新 bullet 不含这三处定位串。
  - **施工归属**：用例由测试相位（test-design 出用例、test-gen 施工）承接；**现状：已在盘**（`:5253`）。AC-3 的「全仓测试全绿 + 计数 +1（11679 → 11680）」由桌面端执行门禁承接，不在 agent 内复跑。

### C4 · 版本面（`packages/desktop/package.json`）

- **职责**：按版本纪律给 desktop 源改动 +1 patch。
- **文件**：`packages/desktop/package.json`。
- **依赖**：`packages/desktop/src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（**零 diff**）；`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行 **MUST NOT** 随动。
- **技术**：`0.7.42` → `0.7.43`，仅此一行（以实测基线为准；explore 记的 `0.7.43` → `0.7.44` 是过期读法，proposal「六 · 版本号」已对账，MUST NOT 机械照抄）。

### C5 · 架构登记面（一处声明 + 两份契约资产落盘 —— 本相位登记定稿的结论）

- **职责**：本相位对已落地模块的 `path` / `entry` / `relation.apis`、接口定义、模块文档、生成物逐项定稿。本 change 的定稿结论是**三项落盘**：`Backend.Core.Workflow` 的 `entry` 显式声明、`Backend/Core/Workflow.schema.json`（留白）、`Backend/Core/Workflow.md`（模块文档）；`path` / `relation.apis` / 生成物零改动。
- **文件**：`.dev-team/architecture/graph/model/02-backend-core.toml`（改：`entry` 一行）、`.dev-team/architecture/models/Backend/Core/Workflow.schema.json`（新增）、`.dev-team/architecture/models/Backend/Core/Workflow.md`（新增）；生成物 `.i.*` 零改动。
- **依赖**：读数来自 `archi_drift`（全量、零写盘）、`archi_api check`（生成物新鲜度与接口判据摘要）、`archi_module`（元素事实与入口三态）、`archi_scaffold` / `archi_api bootstrap`（字段与骨架模板）。
- **技术**：
  - **拓扑零改**：零元素 / 零关系 / 零 `kind` / 零层级——`archi_relation` 本 change 不落笔，`archi_element` 只对在案元素写 `entry` 一个字段（不含 `kind`）。54 元素 / 142 关系逐项不变即证据。
  - **`entry` 按代码事实声明为 `./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`**：该文件在盘且是 crate 的模块入口（`pub mod artifacts / model / queries / state / write` 五个子模块在此挂号，`#![cfg_attr(test, …)]` 与 `mod state_test` 同在此）；同层两个同形包 `Backend.Core.Foundation` / `Backend.Core.Archi` 已按 `.../src/lib.rs` 声明，本元素照同一判据收口。**这不是「无入口写 none」的场合**：crate 有唯一模块根，写 `none` 会与代码事实相反；也不是「按语言约定推定默认入口」——判定读的是磁盘上的这一份文件，与解析器的默认推断无关。`path`（`./packages/desktop/src-tauri/crates/core/workflow/`）已覆盖该入口，三态自洽。
  - **接口定义写留白空 schema（`$defs {}` + `properties {}`）**：`api` 状态保持 `declared`（该模块确有对外面——编排 / `infra/store` / `infra/vcs` / 壳四层消费它的词表与写面，改 `none` 即假声明）。为什么不写全量导出面：`archi_api bootstrap` 的草案实测有四处硬伤，逐条对不上代码——① `as_str` 在 `properties` 里重复出现 6 次（同名导出只能有一个键，草案的重复键直接落盘即坏文件）；② 草案 `$ref` 到 `#/$defs/Path` / `#/$defs/Layout` / `#/$defs/StepGroup` 中前两者本文件无定义（`Layout` 属 `Backend.Core.Foundation`，跨元素引用要 `archi_api link` 与本文件 `$defs` 成对成立，草案给的是裸 `$ref`）；③ `StepKind::as_str` / `StepNode::group` / `StepNode::role` / `RunStatus::is_terminal` 是 trait 方法，契约的操作签名没有接收器位，声明即产出类型对不上的见证行；④ `run_start` / `run_finish` 成功值是 `()`，草案只能落成待剪枝占位。**形状声明错了比留白更坏**（会生成一条看似成功的假承诺），故按「接口面留白写空 schema」的合规形态落盘，导出面债如实留在 `apiUndeclared` 一条里（成因与代价写进 `Workflow.md` 的「契约面」段，MUST NOT 靠放松判据补）。
  - **模块文档落盘（五段）**：职能 / 承载理由 / 不变量 / 契约面 / 不归它管。理由全部取自代码与既有 spec 的事实（四层消费者共用词表 ⇒ 词表只能待在依赖图下半截、相位表与 14 份 prompt 同批 `include_str!` 进编译期、core 零 infra 依赖 + 写面 sync 两条约束合起来只留 port 缝一种形态、产物识别是静态 `PLUGINS` 注册表 + `artifact_manifest` 白名单），不写本 change 的条款内容——本 change 只给 prompt 加一句计量条款，不改变该模块的结构性理由。
  - **生成物**：留白接口面不产生 `.i.*`（`missing` / `mismatched` / `orphaned` 三类实测**全空**）；`archi_generate` 实测 `written = []` / `unchanged = 4` / `conflicts = []`，`lib.i.rs` 未生成。本相位 MUST NOT 手改任何生成物。
  - **读数替代口径（proposal「架构契约资产 · 零产出」表与 AC-5 的读数句按本表读，其余项逐字不变）**：

    | 读数 | 登记前 | 登记后 | 成因（单因单义） |
    |---|---|---|---|
    | `schemaMissing` | 33 | **32** | `Workflow.schema.json` 已在盘（留白也是「在盘」，与「文件缺」可分） |
    | `docMissing` | 35 | **34** | `Workflow.md` 已在盘 |
    | `apiEntryMissing` | 41 | **40** | `entry` 已显式声明为 `.../src/lib.rs` |
    | `apiUndeclared` | 4 | **5** | 留白接口面首次进入实现段判定：`Backend.Core.Workflow` 的 52 个 external 导出（`ChangeStateStore` / `ChangeStatus` / `PhaseDefinition` 等）如实报一条（`warn`，非 error） |
    | `apiFindings.total` | 113 | **111** | 三减一增的净额 |
    | 元素 / 关系 / `structuralErrors` / `passed` / `warnings` / `suppressed` / `scan` | 54 / 142 / `[]` / `true` / 27 / 1 / 434·48·2·361·4 | **逐项不变** | 拓扑零改、扫描面零改 |
    | 生成物三类差异 | 全空 | **全空** | 留白不产生生成物 |

    proposal 的「架构契约资产」表与 AC-5 的读数句因此**按替代口径读**（proposal 正文不改——它是上游产物，差异由本设计与 tasks §5 记账）：

    | proposal 原文 | 替代口径（本相位落定） |
    |---|---|
    | 模型声明（拓扑 / 登记）：**零改动** | 拓扑零改动成立（元素 / 关系 / `kind` / 层级逐项不变）；登记有**一处**定稿——`Backend.Core.Workflow` 的 `entry` 从「未声明」变为 `./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（`02-backend-core.toml` +1 行） |
    | 接口定义 `.dev-team/architecture/models/Backend/Core/Workflow.schema.json`：**不在盘且零产出** | **在盘**，内容留白（`$defs {}` + `properties {}`）；零导出条目 ⇒ 零生成物 |
    | 模块文档 `.dev-team/architecture/models/Backend/Core/Workflow.md`：**不在盘且零产出** | **在盘**，五段结构性理由（职能 / 承载理由 / 不变量 / 契约面 / 不归它管）；不写本 change 的条款内容 |
    | 生成物 `.i.rs` / `.i.ts`：**零改动** | 成立。`archi_generate` 幂等复跑：`written = []` / `unchanged = 4` / `conflicts = []`；`lib.i.rs` 未生成（留白接口面不产生生成物） |
    | AC-5 读数句「`docMissing` 35 / `schemaMissing` 33 / `apiEntryMissing` 41」 | 登记后为 **34 / 32 / 40**（`apiUndeclared` 4 → 5、`apiFindings.total` 113 → 111）；其余读数（54 元素 / 142 关系 / `structuralErrors` 空、`warnings` 27 / `suppressed` 1）逐项不变 |

    **T11 的核对对象因此成立**：两份资产在盘（不是「由下游承接」的空清单），接口面的内容是留白而非编造——扩契约词汇以表达接收器位与 trait 方法属独立裁决，不在本 change。


### C6 · 装配面与注入矩阵（零改动，反向锚）

- **职责**：保证本变更只动文本内容与一个版本字段，不动装配结构、注入矩阵、清单派生与其余 13 份角色 md。
- **文件**：`.../workflow/src/write/phase_table.rs`（14 条 `include_str!` 字面路径 + 角色表，**零 diff**）、`.../infra/agent/src/compose.rs` / `compose_test.rs`（**零 diff**）、`.../infra/agent/src/archi_knowledge_test.rs`（**零 diff**）、`.../core/orchestration/src/finish.rs` / `finish_test.rs` / `prompt_test.rs`（**零 diff**）、其余 13 份角色 md（**零 diff**）。
- **依赖**：无新增。
- **技术**：以 `git diff` 零命中为验收锚。`ARCHI_PROMPT_MATRIX` 仍 8 行 × 5 维、`proposal-planner` 仍 `[true, true, false, true, true]`（零 `archi_api`）；`finish.rs` 的 `checklist_entries(prompt)` 派生零改动 ⇒ 清单 ID 序零随动（本 change 不动任何 Check List，R1–R11 与 T1–T13 零增删）。

---

## 变更清单 (Change Inventory)

### 模块 Backend.Core.Workflow

- 入口：`./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`（经 `archi_module` 取；crate 根在盘，入口三态为「可用」，与同层 `Backend.Core.Foundation` / `Backend.Core.Archi` 同形）
- 覆盖：`./packages/desktop/src-tauri/crates/core/workflow/`
- 修改意图：`修改行为`（本模块交付给 agent 的指令集发生了变化——新增一条范围计量条款；公开面（导出 / DTO / 装配式 / 注入矩阵）零变化，故不取 `新增行为`；交付内容确有变化，故不取 `内部实现`）

#### 修改文件

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md` | 约束节在 `:39`（「理由文档的落点」）与 `:40`（「叙事内容用简体中文」）之间插入**一条 bullet**，文本逐字见 C1（40 行 → 41 行）；其余 39 行逐字不变（原 `:40` 语言纪律行仅行号后移至 `:41`） | C1 / AC-1；零跨相位指路、零新工具名、零路径模板 |

#### 修改文件（测试文件 · 已由测试相位落地）

| 文件 | 改动面 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` | 新增一条用例 `提案规划者测试范围按模块计量`（现落 `:5253`，追加在 `提案规划者自查边界只到拓扑类` 之后），断言六串在场、零 retired；既有三条用例（`:4986` / `:5204` / `:5229`）逐字零 diff | C3 / AC-3；用例由测试相位施工，本相位只对拍与登记（diff 恰一处 `+19` 块） |

### 无归属

> 四条都**不在任何元素的覆盖范围内**（`path` 只覆盖源码树，`.dev-team/**` 与包清单不在其内），不是「为图省事拆出」：架构模型与契约资产的全部落点都在 `.dev-team/architecture/**`，本仓没有任何元素的 `path` 覆盖它。其中两条为**新增文件**（`Workflow.schema.json` / `Workflow.md`）：接口面留白 ⇒ 后续「公共函数 / API」「类型定义」两张子表为空集（合规空集，见文末注释）。

| 文件 | 修改 / 新增 | 原因 |
|---|---|---|
| `packages/desktop/package.json` | `version` `0.7.42` → `0.7.43` | **不在任何模块的覆盖范围内**：`Desktop` 的 `path` 是 `./packages/desktop/src/`，包清单在 `src/` 之外；版本纪律要求的机械随动，无模块归属（C4 / AC-5） |
| `.dev-team/architecture/graph/model/02-backend-core.toml` | 在案元素 `Backend.Core.Workflow` 增加 `entry = "./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs"` 一行（`path` / `summary` / `kind` / 关系零改动） | **不在任何模块的覆盖范围内**：模型声明目录 `.dev-team/architecture/graph/model/` 不被任何元素的 `path` 覆盖（C5 的「一处声明」；写面只经 `archi_element` 落 `entry` 一个字段） |
| `.dev-team/architecture/models/Backend/Core/Workflow.schema.json` | **新增**：留白空 schema（`$defs {}` + `properties {}`） | **不在任何模块的覆盖范围内**：契约资产目录不被任何元素的 `path` 覆盖（C5 的接口定义落盘；留白合规，零导出条目） |
| `.dev-team/architecture/models/Backend/Core/Workflow.md` | **新增**：五段模块文档（职能 / 承载理由 / 不变量 / 契约面 / 不归它管） | **不在任何模块的覆盖范围内**：同上（C5 的模块文档落盘） |

### prompt 文本契约（needle 表 —— 断言与正文的同源锚）

> 本 change 的「接触面」是 prompt 正文的必需字面串。实现时**先落正文、再按表逐行对拍正文**；断言面由测试相位以同一张表对拍（D-7）。表中「必含」六串即 AC-1 的六串，一字不改、不多不少。

| 断言对象 | 必含 needle（新增） | 必零命中（纪律 / 既有 retired 面） |
|---|---|---|
| `proposal-planner.md` 约束节新增 bullet | `以**模块**为计量单位` / `接口协议` / `` `模块 -> 文件` 二级从属 `` / `不按源文件的公开导出逐条铺开` / `退回按文件计` / `不展开到操作 / 类型级` | 零 archi 工具名（`archi_api` / `archi_generate` 等全禁）/ `dev-design` / `相位落地` / `后续相位` / `测试向工作流没有` / `backtrack` / `契约落盘责任` / `本相位 MUST 完成落盘` / `.dev-team` / `architecture/models` / 「键 = 值」形态行 |

> 上表六串与 spec 的 scenario 同源：scenario 把前五串与「边界句」分列两组，断言面按 AC-1 的六串全断言（D-9）。`接口协议` 取**裸形态**而非 `以该模块的**接口协议**为表述口`——AC-1 与 spec 的 scenario 都写裸串，断言集 MUST NOT 超出同源清单（代价见 Q-2）。

<!-- 新增文件：两份契约资产（`Backend/Core/Workflow.schema.json` 留白空 schema、`Backend/Core/Workflow.md` 五段模块文档），均登记在「无归属」表；本 change 零新增源码 / 资源 / 报告文件。 -->

<!-- 公共函数 / API：不适用——本 change 零导出面。`proposal-planner.md` 是 `include_str!` 编译期常量，Rust 侧零源码改动；无模块级导出函数 / CLI 子命令 / HTTP 端点新增或修改。C5 新增的接口定义**留白**（`$defs {}` + `properties {}`），故本表为空集——这是「接口面留白就写空 schema、MUST NOT 编造导出」的合规空集，不是遗漏。文本契约以「prompt 文本契约（needle 表）」承载。 -->

<!-- 类型定义：不适用——零新增 / 修改 interface / type alias / enum / 公共 API class；`PhaseAgentSpec` / `PhaseDefinition` / `StepNode` / `RunStepKind` 与出线 DTO 逐字不变（零 DTO ⇒ 零 `bindings:export`）。 -->

<!-- 配置：不适用——零配置键新增 / 修改；`KNOWN_KEYS` 与 `config.schema.json` 零改动。`packages/desktop/package.json` 的 `version` 是版本纪律字段而非配置键，已在「无归属」登记其改动与原因（C4）。 -->

---

## 数据模型 (Data Model)

本 change 不改任何持久化模型、不涉库表与 store schema。「数据模型」在此是**产物文档的形制**与**编译期静态文本的承载**：

| 模型 | 字段 | 关系 | 持久化 |
|---|---|---|---|
| 本 change 的「模块分组」形制（按既有 `design.md` 模板书写） | `### 模块 <FQN>`（身份与对齐键）；`入口`（单值；`Backend.Core.Workflow` 已声明为 `.../src/lib.rs`，按 `archi_module` 读数写出）；`覆盖`（可多条）；`修改意图`（单值四值封闭）；`### 无归属`（文件 + 原因） | 文件子表挂在所属模块分组下；无归属与模块分组互斥；测试文件不新增「测试单元」列（粒度归 `test-design`） | md 文件（change 目录），无数据库 |
| `proposal.md` 的「变更范围 - 测试文件」形制（**语义换面：本 change 施加的规则**） | 一个模块 = 一处测试范围（其下源文件按 `模块 -> 文件` 二级从属）；表述口 = 该模块的接口协议；无接口定义的模块退回按文件计；零操作 / 类型级枚举 | 与 `design.md` 的模块分组（既有）、`test-design.md` 的模块级章节（既有）同构——三格用同两个词（模块 / 文件），判据仍只在 `test-design` | md 文件（change 目录），无数据库 |
| `PhaseAgentSpec.prompt`（零改动） | `&'static str` | 14 条 `include_str!` 装配；本 change 只改其中 1 份的文本字节 | 无（编译期常量，不落库） |
| 骨架文本断言（零改动） | 跨 crate 以 `include_str!` 的文本断言承载 | `archi_knowledge_test.rs` 的骨架与 `FixScope` 可指对应——本 change 零 diff | 无（测试内联，不落库） |

**持久化零改动**：store schema / `RunNodeRecord` / `PhaseRecord` / golden wire contract 全部不触（零 DTO / 零生成物）。

---

## 路由 / API 设计 (Route / API Design)

<!-- 不适用：零命令 / 零端点 / 零工具面变化。相位步序列（`*_STEPS`）、写权矩阵、决策 prompt、archi 工具入参 / 出参全部逐字不变；`proposal-evaluator` 的 Check List（R1–R11）零增删。 -->

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增**：`include_str!` 为 std 宏；prompt 文本是编译期常量，无新 crate、无新命令、无新 IPC、无新工具面。条款的可执行凭据（`archi_module` 的入口三态与接口面键名摘要）是**既有**注入面，proposal 相位已命中。

### 构建 / 测试依赖

- **零新增**：无 dev-dependency、无新夹具；断言面沿用既有 `std::fs::read_to_string` 与 `assert!` / `assert_eq!`。测试运行器与工具链命令面（`api:export` / `api:check` / `check`）逐字不变。
- **本变更不需要 `bindings:export`**：零 DTO / 零类型形状变化 ⇒ `src/types/generated/**` 零 diff（出现 diff 即误改）。

---

## 决策留痕

| ID | 决策 | 理由 / 代价 |
|---|---|---|
| D-1 | **条款落约束节新 bullet，不追加到过程 4 行尾、不新开小节** | 过程 4 那行实测 686 字符且是「契约资产清单责任」的唯一承载（`lines().find` 定位）；追加到 800+ 压测不划算。新开 `### 测试范围` 小节会改 prompt 结构，触发面大于收益（proposal D2） |
| D-2 | **条款逐字定稿、与 spec 第 6 条同义不同词**：prompt 用可执行句（「计一处测试范围」「退回按文件计」），spec 用规范词（SHALL / MUST NOT） | spec 是验收锚、prompt 是被执行的文本；逐字相同的长句会让 prompt 冒出 spec 文体，而两处若各写一套语义又会漂移。措辞全部落在既有词汇上（`模块 -> 文件` 复用 `design.md` 分组词汇）；零新词 |
| D-3 | **只给正向 needle、零 retired** | 新规则没有旧形态，且 `不按源文件的公开导出逐条铺开` 自身含旧形态子串——照「旧表述零命中」惯例写反向断言会自打（proposal D6） |
| D-4 | **spec 走 MODIFIED 整段，diff 恰三处** | 计数漂移（`:107` 说五件事实列六条）只能在该段修；第 5 条（实现文件列法）与新第 6 条（测试文件列法）主题相邻，同段最自然。反向锚 `:114`（五件事实列五条，计数正确）**逐字不动**（proposal D5 / R9） |
| D-5 | **架构面只做登记定稿，不做拓扑、不做生成物**：`entry` 按代码事实显式声明、两份契约资产落盘、零拓扑（零元素 / 零关系 / 零 `kind`）、`archi_generate` 幂等零写入 | 本条的定稿口径由 T11 回溯收口：proposal 的资产表把 `Workflow.schema.json` / `Workflow.md` 明标为 T11 的核对对象 ⇒ 不落盘即 T11 恒红（初稿「零产出」的前提失效）。落盘形态取最小合规——接口定义**留白**（`bootstrap` 草案的四处硬伤见 C5；形状声明错了比留白更坏）、模块文档只写代码与既有 spec 的结构性理由（不写本 change 的条款内容）。代价：`schemaMissing` 33→32 / `docMissing` 35→34 / `apiEntryMissing` 41→40 / `apiUndeclared` 4→5，逐项成因与替代口径见 C5 |
| D-6 | **版本 `0.7.42` → `0.7.43`（实测基线为准）** | `AGENT.md` 版本纪律；`tauri.conf.json` 经 `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。explore 记的 `0.7.43` → `0.7.44` 已过期，照抄即 R11 |
| D-7 | **断言面归测试相位施工**，本相位零改动；交付 needle 表作同源锚 | 断言属测试面（规划相位不排测试任务）；AC-1 与 AC-3 分别守两侧，反向锚（`:114` 计数、其余 13 份 md、`phase_table.rs`）在收口以零 diff 核对。现状：用例已由测试相位落地（`:5253`，`+19` 一处块），代价项已闭环 |
| D-8 | **与 T6 的隐性张力不处置**（留痕） | proposal R5 / explore §6.7 的裁决：不加判据、不动 T6；`in_scope` 的读法留给下一轮决策。本设计只把它写进「待决问题」 |
| D-9 | **断言集 = AC-1 的六串（spec 的「五串 + 边界句」是同一文本的两种分组）** | 两处不冲突：scenario 把第 6 串另列为边界句，AC-1 记六串。断言按 AC-1 全断言，MUST NOT 因分组差异漏掉 `不展开到操作 / 类型级`；同理 MUST NOT 追加更强的形态（如 `以该模块的**接口协议**为表述口`）——断言集与同源清单必须逐字一致 |

---

## 提案风险的落点

| 风险 | 本设计的落点 |
|---|---|
| **R1 · Prompt-only，可被绕过** | C1 写成硬句（「以模块为计量单位」「不按…逐条铺开」）；C3 的 needle 表是唯一机械锚（已在 `phase_table_test.rs:5253` 落地）；无硬闸是用户裁决的取向，本设计 MUST NOT 自行加闸 |
| **R2 · 「只告知」不产生可验收的行为变化** | 全文 AC 都是静态物在场（条款 / scenario / 断言），本设计不为「proposal 真的按模块写了」造任何判据（C2 / C3 均只核文本） |
| **R3 · 与 G9 的张力**（proposal 顺手产出模块分组） | C1 条款明写「本相位只定范围粒度」；spec 的新 scenario 追加「proposal MUST NOT 因此产出模块分组或测试文件落点」；分组仍只在 `design.md` |
| **R4 · 越界定落点** | C1 措辞选「计一处测试范围」而非「一个测试文件」；落点归 `test-design` 的 T13（C2 零改动即反向锚） |
| **R5 · 与 T6 的隐性张力** | D-8 / Q-3：不处置、留痕 |
| **R6 · 零仓内样本 ⇒ 只能静态验收** | C3 只承诺静态断言；观察项由下一次真实 test-only 运行暴露，本设计不预判（Q-1） |
| **R7 · 收益面窄**（40/48 无入口） | C1 保留退路（「模块没有接口定义时，才退回按文件计」）；C5 只把落在本 change 覆盖内的 `Backend.Core.Workflow` 入口按代码事实补上，其余 40 个元素不补（属独立治理轮，MUST NOT 借本次登记顺手清账） |
| **R8 · 断言与 prompt 逐字对拍只改一边即红** | C1 与 C3 同批登记、同一张 needle 表；反向锚在 C6 列尽 |
| **R9 · 计数漂移改了错的一处** | C2 的反向锚（`:114` 逐字不动且仍列 5 条）+ D-4；AC-2 / AC-4 各守一处 |
| **R10 · `code-analyze` 的圈定面仍无粒度定义** | C6 明示 `code-analyze-planner.md` 零 diff（D-4 之外的另一处「不动」）；出现 diff 即误改 |
| **R11 · 版本号照抄过期数字** | D-6：以 `package.json` 实读 `0.7.42` 为准 |

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| **AC-1 · prompt 条款六串 + 四串零命中** | C1 的逐字定稿文本 + needle 表首行；四串零命中（`dev-design` / `相位落地` / `后续相位` / `backtrack`）已逐条对过既有守卫（C1「与既有守卫的相容性」） |
| **AC-2 · spec delta 形态（diff 恰三处）** | C2：形态实测（1 能力 / 1 MODIFIED / 标题逐字 / 22 scenario / 三类 hunk）+ 反向锚 `:114`；本相位零改 spec |
| **AC-3 · 静态断言（新增用例 + 既有三条零 diff）** | C3：落点（`:5253`）、断言集（AC-1 六串）、零 retired、既有三条零 diff；用例已由测试相位落地（D-7），diff 恰一处 `+19` 块 |
| **AC-4 · 反向锚与零 delta** | C2（`:114` 逐字且仍列 5 条）+ C6（`phase_table.rs` / `finish.rs` / `compose_test.rs` / `archi_knowledge_test.rs` / 其余 13 份 md 零 diff）；计数只在 spec ⇒ 零代码随动（C2 实测） |
| **AC-5 · 零越界与版本** | C4（`0.7.42` → `0.7.43`，`tauri.conf.json` / `Cargo.toml` 零 diff）+ C5（`.dev-team/architecture/**` **只含三项登记落盘**、其余零 diff；读数按 C5 的替代口径：54 / 142、`structuralErrors` 空、`apiEntryMissing` 40 / `docMissing` 34 / `schemaMissing` 32 / `apiUndeclared` 5——原句的 41 / 35 / 33 / 4 是**登记前**读数，按「登记前 → 登记后」两列读）+ C6（`src/types/generated/**` 零 diff）；收口以 `git status --porcelain` 逐行销账（tasks §6） |

---

## 待决问题 (Open Questions)

- **Q-1 · 条款的实际效力无法在本 change 内验收**：`openspec/changes/archive/*` 无 test-only 样本（requirement ×12 / bug-fix ×1）⇒ 不设「取既有 change 重排演练」类验收项；真实效果只能由下一次 test-only 运行观察（proposal R6）。本设计不预判观察项。
- **Q-2 · needle `接口协议` 是裸形态**：它出现在 `以该模块的**接口协议**为表述口` 之中；若未来 prompt 其他句子先出现该词、而条款句被改掉，断言仍绿但语义已漂。改更强形态会超出 AC-1 / scenario 的同源清单（D-9 已定不扩），故本 change 只记录成本，加固留待下一轮。
- **Q-3 · T6 的 `in_scope` 仍无定义**：proposal 从「逐文件」变「按模块计一处」后，T6「所有 `in_scope` 项均有覆盖」若被读成「测试文件表逐条要有章节」，模块级一章对应 N 条清单项时可能被判缺。沿 explore §6.7 的裁决**不处置**（不加判据、不动 T6），留痕供下一轮决策。
- **Q-4 · 运行期真伪与 `archi` 读数的观察口径未定**：本 change 不改判据，故 `archi_drift` 无新信号；若后续要为「proposal 是否按模块列」加机械证据，需先有判据（本 change 明示不加）。归为下一轮议题，不在本设计展开。
- **Q-5 · proposal 的「零产出」表与 AC-5 读数句已按替代口径读**（正文不改）：T11 回溯把「登记类缺口」交给本相位后，两处原文与实测出现差异。口径见 C5 的对照表——资产**在盘**（接口面留白、模块文档五段），`entry` 已按代码事实声明；读数从 41 / 35 / 33 / 4 变为 40 / 34 / 32 / 5。proposal 的正文与验收动作句保持原样，差异由本设计的 C5 与 tasks §5 记账；下游（test-design / 收口）按替代口径核对。
- **Q-6 · change 目录曾被归档、spec delta 已并入基线**：本相位开始时 change 位于 `openspec/changes/archive/2026-12-04-proposal-test-file-granularity/`，且归档提交已把 delta 并入 `openspec/specs/desktop-phase-prompts/spec.md`；因状态回到 `dev-design`（attempt 3），目录已按归档的 rename 逆操作恢复为 `openspec/changes/proposal-test-file-granularity/`。**基线 spec 不回滚**（本相位 MUST NOT 改 `openspec/specs/**`）：再次收口时 delta 与基线同文，合并应按幂等处理；若归档器报重复，由收口相位处置——本设计只留痕。

---

## 边界

- **不做**：加闸（`proposal-evaluator` 的 R1–R11 零增删、`test-design-evaluator` 的 T1–T13 零增删、不加相位检查步、不改 `finish.rs` 的清单派生）；改 proposal 列文件的规则（实现文件仍逐条列，契约资产清单责任逐字不变）；碰 `test-design` 的粒度判据；动 `code-analyze-planner.md` 的圈定面措辞；**扩契约词汇**以表达接收器位 / trait 方法（`Backend.Core.Workflow` 的导出面债如实留成一条 `apiUndeclared`）；为其余 40 个元素补入口 / 接口定义 / 文档（独立治理轮）；任何拓扑改动（零元素 / 零关系 / 零 `kind` / 零层级）。
- **MUST NOT 触碰**：`openspec/specs/**`（基线 zero-touch）；`proposal-evaluator.md`；`test-design-planner.md` / `test-design-evaluator.md`；`code-analyze-planner.md`；其余 9 份角色 md（含 `test-gen-*` 的 G1–G3 窗口期）；`.../workflow/src/write/phase_table.rs`；`.../core/orchestration/src/finish.rs` / `finish_test.rs` / `prompt_test.rs`；`.../infra/agent/src/**`（`compose_test.rs` / `archi_knowledge_test.rs`）；**除 C5 的三项登记落盘之外**的 `.dev-team/architecture/**`（拓扑 / 关系 / 生成物零改动；生成物 MUST NOT 手改）；`packages/desktop/src-tauri/Cargo.toml`；`src/types/generated/**` / `src-tauri/src/bindings/**`。
- **本 change 的模块归属自查**：`prompts/proposal-planner.md` 与 `write/phase_table_test.rs` 归 `Backend.Core.Workflow`（覆盖范围内）；`package.json` 与 C5 的三项架构落盘（`02-backend-core.toml` / `Workflow.schema.json` / `Workflow.md`）归 `无归属`（`Desktop` 的 `path` 是 `./packages/desktop/src/`，包清单与 `.dev-team/**` 都在 `path` 之外）——本清单自身即按模块分组形制书写，无「一个文件两处登记」，无覆盖范围内的实现文件被推进无归属。
