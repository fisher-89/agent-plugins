# 测试设计: test-tab-mutation-score-invisible

> **输入**：`proposal.md`（2 个涉及模块 / 6 个禁止修改模块 / AC-1…AC-6）、`design.md`（对齐说明 / `### 契约资产与接口面处置（接口面留白 / 无可用契约）` / D-1…D-8 / C1–C3 / 变更清单 2 模块 + `### 无归属` + `### 禁止修改文件` / 数据模型 / 依赖 / Q-1–Q-5）、能力 delta `specs/desktop-test-report-view/spec.md`（MODIFIED 两条需求 + `## Module Contract`）、`tasks.md`（阶段 0–3）。
> **范围**：只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**：2 处 Rust 源码行为改动（`report_view.rs` 报告读面路径归一基准改执行根相对；`commands/changes/mod.rs` 报告回填装配面归档短路）+ 1 处版本号 patch；零新文件、零新类型、零 DTO 形状变化、零前端改动、零配置键变化。
> **测试框架与测区（实测）**：后端 Rust workspace（`cargo nextest`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；`#![cfg_attr(test, allow(non_snake_case))]` 放行中文测试函数名；crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)]` 挂载（已实测：`checks/src/report_view.rs` → `#[cfg(test)] #[path = "report_view_test.rs"] mod report_view_test;`；`src-tauri/src/commands/changes/mod.rs` → `#[cfg(test)] mod mod_test;`）。入口同级测试文件均在盘：`checks/src/lib_test.rs`（11 类型公开面回归）与 `src-tauri/src/lib_test.rs`（`all_commands!` 登记面 + 壳层出口面）。测试文件扩展名 `.rs`；临时目录用 `tempfile::TempDir`；真实 git 仓夹具 `Env::as_git_repo()`；`tauri::test::mock_app()` 托管真实 `WorkspaceStores`。
> **契约资产核对（`design.md` 变更清单；`archi_detail` / `archi_resolve` 实测）**：
> - 2 个涉及模块的协议文件**全部在盘可解析**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型）与 `packages/desktop/src-tauri/src/lib.i.rs`（75 op / 28 具名类型）；本次**零改动**（不写 `.i.*`）。
> - 2 份模块文档在盘、零改动：`.dev-team/architecture/models/Backend/Infra/ChecksRuntime.md` / `.../Backend/Shell.md`；模型声明 `.dev-team/architecture/graph/model/*.toml` 逐字零改动（`archi_resolve` `gaps` 全空：`unowned` / `paths` / `entries` / `docs` / `protocols` 均 `[]`）。
> - 契约资产**无缺失**；`design.md` 三处陈旧文案（协议声明注释 / specta 字段注释 / `Report.md` 模块文档）按 D-5 / D-6 / Q-1 **冻结不写**（`## 不可测试项` 4）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**：
> - `design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目**（两处改动全在私有函数与内部实现：`read_plan` 的 base 派生、`normalize_path` 的回退匹配、私有 `annotate_report` 增参 + 归档短路）；两份协议文件本次**零新增 / 修改条目**（零 diff）⇒ 两侧零-vs-零，**一致性核对通过、无缺口**。
> - `design.md`「接口面留白 / 无可用契约」的语义 = **本次零接口面新增 / 修改条目**（不是协议文件不可用）：两份协议文件在盘可解析且有 op / 具名类型（过程 3「有效契约 = 协议文件可解析且有 op 或具名类型」成立）⇒ 测试面取**协议文件的 op / 具名类型**（均按回归口径逐条覆盖），**用例条件**取 `design.md`（C1 / C2 / D-1…D-8）与 delta spec 的 `#### Scenario:`（MUST NOT 用协议文件替代行为来源）。不以「无可用契约」静默降级，也不以检查工具承接。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**：

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/infra/checks/` | **有效契约**（`lib.i.rs` 在盘可解析，0 op / 11 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议具名类型（回归口径）+ 行为条件取 design C1 / D-3 / D-4 / D-5 / D-8 + `desktop-test-report-view` delta 场景 + AC-3 / AC-4 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs` + 既有 sidecar `packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs` |
| `Backend.Shell`（module，修改意图 `修改行为`） | `packages/desktop/src-tauri/src/lib.rs`（path 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/src/` | **有效契约**（`lib.i.rs` 在盘可解析，75 op / 28 具名类型，本次零 diff；与 design 零-vs-零一致）⇒ 测试面取协议 op / 具名类型（回归口径）+ 行为条件取 design C2 / D-1 / D-2 / D-7 + `desktop-test-report-view` delta 场景 + AC-1 / AC-2 / AC-5 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs` + 既有 sidecar `packages/desktop/src-tauri/src/commands/changes/mod_test.rs` |
| `### 无归属`（`packages/desktop/package.json` / `openspec/**` / `.dev-team/architecture/**` / change 自身文稿） | — | 无公开导出可测面（版本号 / 语料 / 零改动资产）；产品测试零引用 `openspec/**` 语料 | **无测试单元**（见 `## 不可测试项` 1–4） | — |

> **测试面与落点的唯一表达**：2 个涉及模块入口均已声明 ⇒ **各恰一个模块级章节**，右侧首项均为入口同级测试文件（`…/infra/checks/src/lib_test.rs`（既有）、`…/src/lib_test.rs`（既有）），并含本次承接改基与新增断言的既有 sidecar（`…/infra/checks/src/report_view_test.rs`、`…/src/commands/changes/mod_test.rs`）。**模块内文件零文件级章节**（`report_view.rs` / `commands/changes/mod.rs` 登记 `## 间接覆盖`）。本变更**无文件级章节**（无入口未声明 / 无入口模块）、**无「无测试变更」模块**（两模块均有可测行为变更：路径归一基准 / 归档短路；design 两表零新增不代表无行为变化）。
> **范围越界面**：proposal `### 涉及模块` 2 组 = 2 个模块级章节，无扩面；`### 禁止修改模块` 6 组零测试单元（`## 不可测试项` 5）；`## 间接覆盖` 覆盖本次修改的全部 2 个模块内文件。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 6 条 AC（AC-1…AC-6）；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **归档短路（①）**：归档 change（`worktree` / `exec_root` 皆空的记录）读取测试报告时，回填 MUST NOT 调 `change_edit_set`（主仓 `.git/info/exclude` 零写入）；返回 `plan.files[].changed` 全为 `null`；前端 `changedKnown = false` ⇒ 文件表呈现 `plan.files` 全量并集 +「无法判定本次变更范围」提示。样本回归：文件表 1579 行（不是 2 行、不是 0 行），`perfLog.ts` 行覆盖 22% + 突变 94.83%（k304 / s17 / t329） | `Backend.Shell`（模块级：`commands/changes/mod_test.rs` 的归档短路 / 双信号 / 零 git 写副作用 / 组合样本回归行）；`Backend.Infra.ChecksRuntime`（模块级：`report_view_test.rs` 的 `annotate(None)` 整列留空与并集合并行）；前端呈现面见 `## 不可测试项` 6 |
| AC-2 | **active 不受影响**：active change 仍经 `change_edit_set(exec_root, "HEAD")` 取编辑集，`changed` 三态语义（`Some(true)` / `Some(false)` / `None`）不变；「只留变更文件」过滤与「本次变更未触及报告中的任何文件」空态不变 | `Backend.Shell`（模块级：`commands/changes/mod_test.rs` 的 active 回填复核 / 子目录执行根 / 取数失败降级 / 空编辑集边界行）；过滤与空态呈现由前端既有点位承接（`## 不可测试项` 6） |
| AC-3 | **键基准统一（②）**：suite root 为子目录时，覆盖侧绝对路径按执行根前缀剥离得执行根相对形态（如 `applications/spreadsheet/core/app/perfLog.ts`，不再剥成 `perfLog.ts`），与 Stryker 突变键逐字相等、合并为同一文件行（覆盖 + 突变同列）；root 为空 / `.` 时行为不变；绝对路径不以执行根起手时保留 `/<suite root>/` 子串回退（大小写不敏感）；均不中时保留 POSIX 化原串不丢行 | `Backend.Infra.ChecksRuntime`（模块级：`report_view_test.rs` 的 `normalize_path()` / `find_substring_ignore_case()` 全域用例 + `read_change_test_report()` 样本形态行） |
| AC-4 | **并集完整**：归档态行数 = `plan.files` 全长（`source_files` ∪ 突变文件）；突变键已在 `source_files` 内时不重复计行；无 `mutation-seg` 时并集 = 仅 `source_files`（归档态全量 + 提示） | `Backend.Infra.ChecksRuntime`（模块级：`merge_files()` 并集 / 同键不重复计行 / 无段 / 单侧缺席行）+ `Backend.Shell`（模块级：组合样本 1579 行回归行） |
| AC-5 | **DTO / 前端零变化**：`get_change_test_report` 签名、`ChangeTestReport` 系列 DTO 字段名与形状零变化；`src/types/generated/` 零 diff；前端视图组件零改动 | `Backend.Infra.ChecksRuntime`（模块级：11 具名类型 camelCase 序列化字段面回归行）；`Backend.Shell`（模块级：`get_change_test_report()` 签名 / 返回面回归行 + 既有 `all_commands!` 登记面回归行）；`src/types/generated/` 零 diff 与前端零改动为静态读数（`## 不可测试项` 6 / 7） |
| AC-6 | **架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更，本相位不写 `.i.*` 与协议文件）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动 | —（版本号 / 模型零改动 / 静态读数，见 `## 不可测试项` 1 / 4 / 7） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `Backend.Shell` 章的 `get_change_test_report()` 归档短路 / 双信号 / 零 git 写副作用 / 组合样本回归各正向与边界行 + `annotate_report()` 行；`Backend.Infra.ChecksRuntime` 章的 `ChangeTestReport.annotate()` 的 `changed = None` 行 + `merge_files()` 并集行；前端提示与 `changedKnown = false` 不过滤为既有实现（`## 不可测试项` 6）。
> - **AC-2** → `Backend.Shell` 章的 `get_change_test_report()` 的 active 回填复核 / 子目录执行根 / 变更范围不可知 / 空编辑集行 + `测试报告_空态与异常分流` 回归行。
> - **AC-3** → `Backend.Infra.ChecksRuntime` 章的 `normalize_path()` 各行（执行根前缀剥离 / 大小写不敏感 / 反斜杠 / root 空与 `.` / 子串回退大小写不敏感 / 多级 root / 均不中保留原串 / 多字节 / 超长）+ `find_substring_ignore_case()` 行 + `read_change_test_report()` 样本形态行。
> - **AC-4** → `Backend.Infra.ChecksRuntime` 章的 `merge_files()` 各行 + `Backend.Shell` 章的组合样本 1579 行回归行。
> - **AC-5** → `Backend.Infra.ChecksRuntime` 章 11 类型回归行 + `Backend.Shell` 章 `get_change_test_report()` 签名 / 返回面回归行与 `lib_test.rs` 既有登记面回归行；`src/types/generated/` 零 diff 与前端零改动 → `## 不可测试项` 6 / 7。
> - **AC-6** → `## 不可测试项` 1 / 4 / 7（无单元测试面）。

---

## 单元测试

### Backend.Infra.ChecksRuntime -> packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`report_view.rs` 为模块内文件（本次修改），**不另立文件级章节**（登记 `## 间接覆盖`）；其行为用例落既有同 crate sidecar `report_view_test.rs`（`report_view.rs` 末行 `#[cfg(test)] #[path = "report_view_test.rs"] mod report_view_test;` 挂载，子模块可直调私有函数，不新增任何导出）。

**测试面**：协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 在盘可解析（0 op / 11 具名类型），本次零 diff；`design.md`「公共函数 / API」与「类型定义」两表**零新增 / 零修改条目** ⇒ 一致性核对零-vs-零通过；测试面取协议文件 11 具名类型（回归口径）+ 行为条件取 `design.md` C1 / D-3 / D-4 / D-5 / D-8 + `desktop-test-report-view` delta 的 `#### Scenario:`（两侧同键合并 / 归档路径按 suite root 子串回退 / 单侧缺席留空 / 无可判突变体不显示满分）+ AC-3 / AC-4。**协议文件是手写真相，未用 grep 源文件导出声明替代**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（入口同级；既有，回归锚） | 11 具名类型公开面回归（8 个出线视图类型 camelCase 序列化字段面 + 三执行体零字段无状态；既有断言原样复跑） |
| `packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs`（既有 sidecar；改 + 新） | `read_change_test_report()` / `normalize_path()` / `find_substring_ignore_case()` / `merge_files()` / `ChangeTestReport.annotate()` / `report_view.rs 冻结面与死代码清理()` 全部行为与边界行（含随基改三条既有用例） |

#### 待测功能

- `read_change_test_report()`: 报告读面入口（`summary.json` + 逐 suite 子报告装配）；本次变更面：覆盖侧绝对路径归一基准由「执行根 + suite root」改**执行根**（`read_plan` 不再 `join_plan_root` 拼 root），`/<suite root>/` 子串回退改大小写不敏感；无报告 → `None`、`summary.json` 非法 → `Err`、单 suite 子报告损坏只让本 suite 带 `error`
- `normalize_path()`: 路径归一四步（相对路径原样 → 执行根前缀大小写不敏感剥离 → `/<suite root>/` 子串回退（大小写不敏感）→ 均不中保留 POSIX 化原串）；root 空 / `.` 不触发回退
- `find_substring_ignore_case()`: 新增私有辅助：ASCII 大小写不敏感子串定位（`char_indices` 滑窗 + `str::get` 对齐 char 边界，多字节安全）；`/<suite root>/` 回退匹配点
- `merge_files()`: 覆盖与突变两侧按归一后键并入同一 `BTreeMap`（并集、按路径排序、同键合并不重复计行）
- `ChangeTestReport.annotate()`: 回填 `changed` / `module` 两列（`changed = None` 整列留空不误判 `false`；只做映射不重算归属）
- `report_view.rs 冻结面与死代码清理()`: 源码自证（`include_str!("report_view.rs")`）：私有 `join_plan_root` 已删（零命中）、`find_substring_ignore_case` 在场、D-5 冻结的两处 specta 字段注释逐字未动
- `ProcessStaticCheck`: 协议类型（静态检查门禁执行体：零字段、无状态）
- `ProcessTestExecution`: 协议类型（测试与覆盖率门禁执行体：零字段、无状态）
- `ProcessMutation`: 协议类型（突变门禁执行体：零字段、无状态）
- `CaseCountsView`: 协议类型（用例计数四项视图：total / passed / failed / skipped）
- `PlanCoverageView`: 协议类型（suite 覆盖率判定视图：pass + 三维实测 + 三维阈值）
- `MutationCountsView`: 协议类型（突变计数八项视图：killed / survived / timeout / noCoverage / compileError / runtimeError / ignored / total）
- `PlanMutationView`: 协议类型（suite 突变判定视图：pass / score / threshold / counts）
- `FileCoverageView`: 协议类型（单文件覆盖视图：三维百分点 + 三维原始计数）
- `FileTestReport`: 协议类型（单文件测试结果：覆盖与突变并集；`file` 执行根相对 POSIX、`mutationScore` / `mutationCounts` 缺席为空、`changed` 三态、`module`）
- `PlanTestReport`: 协议类型（单 suite 报告视图：身份 / 用例计数 / 覆盖 / 突变 / 逐文件行 / error）
- `ChangeTestReport`: 协议类型（变更最近一次 test-execution 聚合视图：generatedAt / conclusion / durationSeconds / tests / plans）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `read_change_test_report()` | 正向 | 执行根为工作区根、suite root 为子目录 `applications/spreadsheet/core/app`：覆盖绝对路径 `…/applications/spreadsheet/core/app/perfLog.ts` 按执行根前缀剥离得 `applications/spreadsheet/core/app/perfLog.ts`；突变键同串 ⇒ 合并为同一文件行（`lines = Some(22.0)`、`mutation_score = Some(94.83)`、`mutation_counts` killed 304 / survived 17 / timeout 8 / total 329） | 新增 |
| `read_change_test_report()` | 正向 | 既有 `读面_覆盖与突变按归一路径合并` 随基改：覆盖绝对路径 `{exec_root}/app/src/a.ts` / `…/b.ts` 按执行根剥离得 `app/src/a.ts` / `app/src/b.ts`（不再剥成 `src/a.ts`）；Stryker 键改 `app/src/a.ts` / `app/src/c.ts`；三行并集 `app/src/a.ts`（90.0 + 66.67）/ `app/src/b.ts`（100.0 + None）/ `app/src/c.ts`（None + 100.0）；rust suite 相对路径 `crates/core/src/x.rs` 与 cargo-mutants 同键合并（50.0） | 修改 |
| `read_change_test_report()` | 边界 | 归档形态（`exec_root = None`）走 `/<suite root>/` 子串回退（既有 `读面_执行根缺席时按suite根子串回退` 原样复跑：`/gone/wt/app/src/a.ts` → `app/src/a.ts`） | 回归 |
| `read_change_test_report()` | 异常 | 单 suite 子报告缺失 → 该 suite `error` 携带原因、`coverage = None`、其余 suite 照常；无 `summary.json` → `Ok(None)`；`summary.json` 非法 → `Err`（既有 `读面_单suite错误隔离与空态` 原样复跑） | 回归 |
| `read_change_test_report()` | 边界 | `plans = []`、或 `source_files = []` 且无 mutation 目录 → `plans` 空 / `files = []`，不报错 | 边界 |
| `read_change_test_report()` | 异常 | `report.json` 非法 → 本 suite `error` 带解析原因；`mutation.json` 非法 → `mutation = None`（不报错，总分缺席是合法空态） | 回归 |
| `normalize_path()` | 正向 | 相对路径原样返回（`crates/core/src/x.rs` 不拼 base、不改写） | 回归 |
| `normalize_path()` | 正向 | 绝对路径按执行根前缀剥离：base 由「执行根 + suite root」改执行根 ⇒ `<exec_root>/applications/spreadsheet/core/app/perfLog.ts` → `applications/spreadsheet/core/app/perfLog.ts`（root 为子目录时不再剥成 `perfLog.ts`） | 修改 |
| `normalize_path()` | 边界 | 前缀大小写不敏感 + 反斜杠形态：`<exec_root>\App\src\a.ts`（root=`app`）→ `App/src/a.ts`（剩余段大小写保持）——既有 `读面_路径归一大小写不敏与反斜杠` 随基改 | 修改 |
| `normalize_path()` | 边界 | root 空串 / `.`：不触发 `/<suite root>/` 子串回退；`exec_root = Some` 仍按执行根前缀剥离；`exec_root = None` 保留 POSIX 原串（行为与改前一致） | 回归 |
| `normalize_path()` | 边界 | 绝对路径不以执行根起手（归档 / 旧 worktree）且含 `/<suite root>/` 段、大小写不一致（`/gone/wt/App/src/a.ts`，root=`app`）⇒ 回退得 `App/src/a.ts`（AC-3 / delta 场景「归档路径按 suite root 子串回退」） | 新增 |
| `normalize_path()` | 边界 | 多级 suite root（`applications/spreadsheet/core/app`）子串回退命中该段 → `applications/spreadsheet/core/app/perfLog.ts`（与 Stryker 键同形） | 新增 |
| `normalize_path()` | 边界 | 均不中（`exec_root = None` 且不含 `/<suite root>/` 段，或 root 为空 / `.`）→ 保留 POSIX 化原串（反斜杠换 `/`），不静默丢行 | 回归 |
| `normalize_path()` | 边界 | 多字节路径（中文 / emoji 段，如 `…/变更/App/源😀.ts`）：按 char 边界对齐不 panic、命中结果同 ASCII 口径 | 新增 |
| `normalize_path()` | 边界 | 超长路径（>1000 chars，含 root 段）归一结果正确、不截断 | 新增 |
| `find_substring_ignore_case()` | 正向 | ASCII 大小写折叠命中（`/GONE/APP/` 中找 `/app/` 命中并给出起始索引） | 新增 |
| `find_substring_ignore_case()` | 边界 | needle 长于 haystack / 空 haystack / 多字节 haystack 边界不 panic；未命中返回 `None`；命中索引落在 char 边界 | 新增 |
| `merge_files()` | 正向 | 同键合并：覆盖侧与突变侧归一后同键 → 单行同时含 `coverage` 与 `mutation_score` / `mutation_counts`；不同键各自成行，结果按路径字典序排序 | 新增 |
| `merge_files()` | 边界 | 同键不重复计行：样本 `source_files` 1579 行 + 突变键已在 `source_files` 内（`perfLog.ts`）→ `files.len() == 1579`（不是 1580） | 新增 |
| `merge_files()` | 边界 | 单侧缺席留空：只在覆盖报告出现 → `mutation_score` / `mutation_counts` 为 `None`；只在突变报告出现 → `coverage` 为 `None`，行保留不丢（delta 场景「单侧缺席留空」） | 回归 |
| `merge_files()` | 边界 | 空 / 单元素 / 超大列表：`source_files = []` 且无突变 → `files = []`；单元素保持；1579 行超大列表顺序稳定（字典序、零重复） | 边界 |
| `merge_files()` | 边界 | 无 `mutation-seg-*.json`（无 mutation 目录 / 空目录）→ 并集 = 仅 `source_files` 全量、`mutation_score` 全 `None`（AC-4） | 回归 |
| `merge_files()` | 异常 | 某段 `mutation-seg-*.json` 非法 / 不可解析 → 跳过该段，其余段与 `source_files` 并集照常（不整 suite 报错；总分仍取 `mutation.json`） | 回归 |
| `merge_files()` | 边界 | 无可判突变体（计数全落 ignored / compileError / runtimeError）→ `mutation_score = None`（页面 `—`，不显示 100），`mutation_counts` 仍输出八项计数（delta 场景「无可判突变体不显示满分」） | 回归 |
| `ChangeTestReport.annotate()` | 正向 | 编辑集 `Some(["app/src/a.ts", "app/src/c.ts"])`：命中行 `changed = Some(true)`、未命中 `Some(false)`；`owner` 闭包按文件回填 `module`——既有 `annotate_回填变更范围与模块归属` 随基改（文件键改 `app/src/...` 形态） | 修改 |
| `ChangeTestReport.annotate()` | 边界 | `changed = None`（归档短路 / 取数失败）→ 所有行 `changed = None`（整列留空，不误判 `Some(false)`），`module` 仍由 `owner` 回填 | 修改 |
| `ChangeTestReport.annotate()` | 边界 | 编辑集 `Some(&[])`（空集 / active 干净仓）→ 所有行 `changed = Some(false)`（与 `None` 语义可辨） | 边界 |
| `ChangeTestReport.annotate()` | 边界 | 编辑集含非归一形态路径（如 `src/a.ts` 与 `app/src/a.ts` 不同键）→ 不误命中（`Some(false)`）；编辑集零交集 → 全 `Some(false)` | 边界 |
| `ChangeTestReport.annotate()` | 边界 | `owner` 闭包返回 `None`（无主文件 / 模型未覆盖）→ `module = None`，文件行保留 | 回归 |
| `report_view.rs 冻结面与死代码清理()` | 边界 | `include_str!("report_view.rs")`：`fn join_plan_root` 零命中（D-4 删除）；`fn find_substring_ignore_case` 在场；`FileTestReport.file` / `changed` 两处 specta 字段注释逐字保留（D-5 冻结，保 `src/types/generated/` 零 diff） | 新增 |
| `ProcessStaticCheck` | 回归 | 零字段无状态（既有 `执行体三类型零字段无状态` 原样复跑；本变更零改动） | 回归 |
| `ProcessTestExecution` | 回归 | 零字段无状态（既有断言原样复跑；本变更零改动） | 回归 |
| `ProcessMutation` | 回归 | 零字段无状态（既有断言原样复跑；本变更零改动） | 回归 |
| `CaseCountsView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有 `CaseCountsView_camelCase序列化字段面逐字不变` 原样复跑） | 回归 |
| `PlanCoverageView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `MutationCountsView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `PlanMutationView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `FileCoverageView` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `FileTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（六字段 `file` / `coverage` / `mutationScore` / `mutationCounts` / `changed` / `module` 零增删；既有 `FileTestReport_camelCase序列化字段面逐字不变` 原样复跑） | 回归 |
| `PlanTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |
| `ChangeTestReport` | 回归 | 协议类型形状 / camelCase 序列化字段面逐字不变（既有断言原样复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（报告树 fixture） | 零 mock：`tempfile::TempDir` 真实写盘报告树（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json`），经公开入口 `read_change_test_report` 读取；零 spawn、零 Tauri、零 env 注入 | `read_change_test_report()` 全部行为用例 |
| 无 mock（纯函数） | `normalize_path` / `find_substring_ignore_case` / `merge_files` / `ChangeTestReport::annotate` 为纯函数，测试内直接构造输入（路径串、`SourceFileEntry` / `FileMutationEntry` 夹具、owner 闭包），零文件系统、零 IO | 归一 / 并集 / 回填用例 |
| 无 mock（序列化） | 纯构造 + `serde_json::to_value` 断言字段面；零替身 | 11 具名类型回归用例 |

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/changes/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`commands/changes/mod.rs` 为模块内文件（本次修改），**不另立文件级章节**（登记 `## 间接覆盖`）；其行为用例落既有 sidecar `commands/changes/mod_test.rs`（`commands/changes/mod.rs` 第 47–48 行 `#[cfg(test)] mod mod_test;` 挂载，可直调私有 `get_change_test_report_inner`）。

**测试面**：协议文件 `packages/desktop/src-tauri/src/lib.i.rs` 在盘可解析（75 op / 28 具名类型），本次零 diff；`design.md` 两表**零新增 / 零修改条目** ⇒ 一致性核对零-vs-零通过；测试面取协议文件 75 op / 28 具名类型（回归口径；`get_change_test_report` 为变更面）+ 行为条件取 `design.md` C2 / D-1 / D-2 / D-7 + `desktop-test-report-view` delta 的 `#### Scenario:`（只留变更文件 / 归档 change 不取编辑集全量并集可见 / 归档读面零 git 写副作用 / 按模块分组 / 变更范围不可知 / 全被过滤时的空态 的后端可观察面）+ AC-1 / AC-2 / AC-5。**协议文件是手写真相，未用 grep 源文件导出声明替代**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `packages/desktop/src-tauri/src/lib_test.rs`（入口同级；既有，回归锚） | `all_commands!` 登记面（75 条 / archi 段 7 条 / 末项）与壳层出口面回归 + 75 op / 28 具名类型公开面回归锚 |
| `packages/desktop/src-tauri/src/commands/changes/mod_test.rs`（既有 sidecar；改 + 新） | `get_change_test_report()` 归档短路 / 双信号 / 零 git 写副作用 / active 三态 / 子目录执行根 / 组合样本回归全部行为行 |

#### 待测功能

- `get_change_test_report()`: IPC 命令（协议 op；按 change id 寻址 → 记录执行根 / 归档树的 change 目录 → `reports/test` 读面 + 编辑集与归属回填）；本次变更面：归档短路（不调 `change_edit_set`、`changed` 整列 `None`），active 路径保持 `change_edit_set(exec_root.unwrap_or(root), "HEAD").ok()`；签名与返回 DTO 零变化
- `get_change_test_report_with()`: 泛型测试缝（冷开落阻塞池、首 poll 判据；blank root 早退 `Ok(None)`）
- `get_change_test_report_inner()`: 领域组装纯函数（测试缝）：`locate_change` 命中后求 `archived = record.status == ChangeStatus::Archived || location.source == queries::ChangeSource::Archive`（D-1）并传 `annotate_report`
- `annotate_report()`: 私有回填装配面：签名增 `archived: bool`；归档短路 `changed = None`；active 原路取编辑集；`anchor = exec_root.unwrap_or(root)`、`archi::dto::graph_view(anchor)` 与 `OwnerIndex` 回填原样不动（D-2）
- `add_workspace()`（协议 op）: 文件夹选择器选定后入库（canonicalize + upsert，预开 workspace 库）
- `agent_answer()`（协议 op）: ask 应答（寻址校验 → AskRegistry 投递；miss 显式 `Err`）
- `agent_interrupt()`（协议 op）: 软停止当前步（当前步收口后 `stopped`；miss 幂等）
- `agent_queue_prompt()`（协议 op）: 排队 prompt 入队 + 软停止当前步（blank 字段显式 `Err`）
- `agent_session_transcript()`（协议 op）: 会话全史转录重放（blank root → 空结果）
- `agent_session_watch()`（协议 op）: 会话级实时流订阅（按轮收流，轮终态收尾）
- `agent_sessions()`（协议 op）: 会话清单分页 + 聚合统计
- `agent_start()`（协议 op）: 发起 agent 轮（`onEvent` 实时事件 + 终态轮行）
- `agent_steer()`（协议 op）: 补充说明注入（ask 槽判据 → SteerRegistry 投递 → ack 等待）
- `agent_stop()`（协议 op）: 停止会话在跑轮（miss 幂等）
- `archi_api_check()`（协议 op）: 协议格式与孤儿检查（零写盘）
- `archi_api_format()`（协议 op）: 协议格式整理（只增只改不删）
- `archi_change_summary()`（协议 op）: 归档确认面模型结构 diff 摘要
- `archi_drift()`（协议 op）: 架构漂移检查（恒全仓、幂等快照）
- `archi_file_tree()`（协议 op）: 左栏仓库文件树数据
- `archi_graph()`（协议 op）: 画布数据（模型停摆 / 正常两态）
- `archi_module()`（协议 op）: 单元素关系图页（detail + slice + rollup）
- `archive_change()`（协议 op）: 归档 change（目录改名 + db status 翻转，按 id 寻址）
- `change_flow_answer()`（协议 op）: 应答流程 ask 停等
- `change_flow_confirm()`（协议 op）: 确认流程停等（proceed / syncSpecs）
- `change_flow_start()`（协议 op）: 发起 change 流程 run（四步前置校验）
- `change_flow_stop()`（协议 op）: 请求停止在跑 run（miss 幂等）
- `change_flow_watch()`（协议 op）: 补订在跑 run 的实时通知
- `code_stats()`（协议 op）: 工作区代码统计（汇总 / 语言 / 树三面）
- `create_change()`（协议 op）: 新建 change（`onEvent` 流式进度）
- `create_explore_record()`（协议 op）: 新建 explore 记录（占位 / 导入绑定两态）
- `db_models()`（协议 op）: 模型清单与记录计数（scope 寻址两库）
- `db_records()`（协议 op）: 按模型主键分页扫描记录信封
- `delete_agent_instance()`（协议 op）: 删除 agent 实例（清默认选择 + 删全局记录）
- `delete_agent_provider()`（协议 op）: 删除 provider（被引用 reject，不级联）
- `delete_change()`（协议 op）: 用户删除 change（cleanWorktree 可选；运行中拒绝）
- `delete_explore_record()`（协议 op）: 删除 explore 记录（级联删会话 runs / events；miss 幂等）
- `ensure_explore_session()`（协议 op）: explore 会话归位（幂等保证 sessionId 有效）
- `exec_output_path()`（协议 op）: 布局派生的 `.log` 绝对路径
- `explore_doc_path()`（协议 op）: 布局派生笔记完整磁盘路径（零 IO）
- `export_bindings()`（协议 op）: 幂等导出 `bindings.ts` / `bindings.zod.ts`
- `get_change_detail()`（协议 op）: 单 change 详情聚合（库读史 + 在飞 run 活面）
- `get_default_agent_instance()`（协议 op）: 读当前 workspace 默认 agent id
- `list_agent_instances()`（协议 op）: agent 实例清单（主键升序）
- `list_agent_providers()`（协议 op）: provider 清单（主键升序）
- `list_archi_chat_sessions()`（协议 op）: 架构页通用会话清单
- `list_change_chat_sessions()`（协议 op）: 某 change 的 chat 会话清单
- `list_changes()`（协议 op）: change 列表（db 单源 active + archive 分组）
- `list_config_chat_sessions()`（协议 op）: 配置页常驻会话清单
- `list_explore_records()`（协议 op）: explore 记录清单
- `list_model_catalog()`（协议 op）: 模型目录静态建议表（零参数、零 IO）
- `list_workspaces()`（协议 op）: workspace 清单（canonical root 自然序）
- `notification_list()`（协议 op）: 收件箱分页读（倒序 + 页界信封）
- `notification_mark_all_read()`（协议 op）: 全部已读（返回剩余未读数）
- `notification_mark_read()`（协议 op）: 逐条置已读（返回剩余未读数）
- `notification_record()`（协议 op）: 前端动作反馈落库（不广播）
- `notification_subscribe()`（协议 op）: 订阅后端事件通知（返回未读数初值）
- `promote_explore()`（协议 op）: 启动变更（promote，move 语义）
- `read_artifact()`（协议 op）: 按信封读取单个产物
- `read_exec_command()`（协议 op）: 读回某 exec 的执行命令 sidecar
- `read_exec_output_delta()`（协议 op）: 增量读输出记录（游标唯一产出方在后端）
- `read_file()`（协议 op）: 通用文件读取（字节分页 + 同批 stat）
- `remove_workspace()`（协议 op）: 移除清单项（miss 幂等）
- `rename_explore_record()`（协议 op）: in-place 改名（保主键）
- `save_agent_instance()`（协议 op）: 保存 agent 实例（新建 / 更新合一）
- `save_agent_provider()`（协议 op）: 保存 provider（新建 / 更新合一，校验单点）
- `scan_explores()`（协议 op）: 导入扫描（未绑定 kebab-case stem）
- `session_detail()`（协议 op）: 按 id 单查会话（行 + 统计 + 轮行）
- `session_tool_surface()`（协议 op）: 某会话的现算工具面（只读无副作用）
- `set_default_agent_instance()`（协议 op）: 设置当前 workspace 默认 agent
- `update_check()`（协议 op）: 检查更新（拉取远端版本）
- `update_download()`（协议 op）: 下载更新（进度经 `onEvent` 出线）
- `update_explore_title()`（协议 op）: 回填 explore 标题（唯一写入口）
- `update_explore_workflow_type()`（协议 op）: 回填 explore 工作流类型（唯一写入口）
- `update_install()`（协议 op）: 安装更新（落阻塞池）
- `watch_subscribe()`（协议 op）: 订阅单个文件（返回 subscriptionId，重复订阅幂等）
- `watch_unsubscribe()`（协议 op）: 解除订阅（miss 幂等）
- `workspace_config()`（协议 op）: 读取并校验工作区配置（报告信封）
- `workspace_config_apply()`（协议 op）: 配置写回（唯一写命令）
- `ActiveRunView`: 协议类型（在飞 run 状态投影：runId / status / phase / attempt / ask / archive / startedAt / nodes / edges）
- `AgentProviderTuning`: 协议类型（provider 可空调参组：contextLength / maxTokens / webSearch / efforts）
- `AppEnvironment`: 协议类型（应用环境线面：mode / dataRoot / source）
- `ArchiArtifactWriter`: 协议类型（架构产物写盘端口唯一实现的零字段类型）
- `ChangeDetailUnified`: 协议类型（统一视图信封：detail + activeRun）
- `CodeStatsReport`: 协议类型（工作区代码统计报告：totals / languages / tree）
- `CodeTotals`: 协议类型（代码总量：files / code / comments / blanks）
- `CreateProgressEvent`: 协议类型（变更创建进度事件：step）
- `DataRoot`: 协议类型（数据根单值：path / source）
- `DirNode`: 协议类型（目录树节点：name / path / 计数 / children）
- `ExecOutputChunk`: 协议类型（增量读出线载荷：text / nextOffset / truncated / encoding）
- `FileNode`: 协议类型（文件叶节点：name / path / code / comments / blanks）
- `FileSlice`: 协议类型（内容切片：content / stat / offset / nextOffset / truncated / encoding）
- `FileStat`: 协议类型（文件 stat：size / modifiedMs / isFile / isDir）
- `FileWatchEvent`: 协议类型（桥接后的前端信号载荷：path）
- `LanguageStats`: 协议类型（单语言统计行：name / files / code / comments / blanks / share）
- `NotificationBridge`: 协议类型（事件轨出口适配器：零字段）
- `NotificationBus`: 协议类型（通知扇出点：零字段）
- `Probe`: 协议类型（自检探查事实：globalDbOpen / workspaceCount / models / workspacesDirExists / error）
- `RootError`: 协议类型（数据根校验失败：零字段枚举面）
- `RootSource`: 协议类型（数据根来源枚举：prod / dev-default / env）
- `Summary`: 协议类型（自检摘要渲染视图）
- `TreeEntry`: 协议类型（树条目信封枚举：dir / file）
- `UpdateDownloadEvent`: 协议类型（下载进度线面枚举：started / progress / finished）
- `UpdateInfo`: 协议类型（版本 brief：version / body）
- `UpdateSession`: 协议类型（更新会话：零字段）
- `WatchRegistry`: 协议类型（watch 订阅注册表：零字段）
- `WorkspaceConfigReport`: 协议类型（工作区配置报告：config / diagnostics）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `get_change_test_report()` | 正向 | **组合样本回归（AC-1 / AC-3 / AC-4，跨模块链路挂靠本入口）**：归档 change（`status = Archived`、`worktree` / `exec_root` 空、归档树日期前缀目录 `2026-12-11-<name>`）+ suite root `applications/spreadsheet/core/app` + `source_files` 1579 行（含 `perfLog.ts` 绝对路径 `…/applications/spreadsheet/core/app/perfLog.ts`）+ `mutation-seg-0.json` Stryker 键同串（329 mutants：Killed 304 / Survived 17 / Timeout 8）+ `mutation.json` ⇒ `plans[0].files.len() == 1579`（并集同键不重复）；`perfLog.ts` 行 `file == "applications/spreadsheet/core/app/perfLog.ts"`、`coverage.lines == Some(22.0)`、`mutation_score == Some(94.83)`、`mutation_counts` killed 304 / survived 17 / timeout 8 / total 329；全行 `changed = None` | 新增 |
| `get_change_test_report()` | 正向 | 归档 change 读报告 ⇒ 返回 `Some(report)`；`plan.files[].changed` 全 `None`（不误判 `Some(false)`）；`plan.files` 全量并集可见（不因主仓此刻未提交 diff 过滤）——既有 `测试报告_归档目录按id寻址命中` 扩充断言 | 修改 |
| `get_change_test_report()` | 边界 | D-1 双信号之一：记录 `status = Archived` 但 `worktree` 列仍携路径（存量归档行）+ worktree 树下仍有 change 目录（`locate_change` 返回 `Active`）⇒ 仍短路：`changed` 全 `None`、不取主仓编辑集 | 新增 |
| `get_change_test_report()` | 边界 | D-1 双信号之二：记录 `status = Active` 但 active 树无目录、仅归档树日期前缀目录命中（`locate_change` 返回 `Archive`）⇒ 短路：`changed` 全 `None` | 新增 |
| `get_change_test_report()` | 正向 | 归档短路反证（①）：主仓为真实 git 仓且工作区存在与报告文件同名的未提交改动（`src/a.ts`）⇒ 归档读取后该行 `changed` 仍为 `None`（不是 `Some(true)`），证明未把主仓此刻 diff 当编辑集 | 新增 |
| `get_change_test_report()` | 边界 | 读路径零 git 写副作用（AC-1）：主仓为真实 git 仓（`env.as_git_repo()`，`.git/info/exclude` 为 git init 默认内容）⇒ 归档读取前后 `.git/info/exclude` 字节逐字相同（零追加 `_stryker-tmp/` / `mutation-stryker-seg-*.conf.json` / `mutation-stryker-seg-*.pin.cjs` / `stryker-incremental.json`）；对照组：同 fixture 的 active change 读取后 exclude 被 ensure 追加同样四条（证明断言有牙） | 新增 |
| `get_change_test_report()` | 正向 | 归属回填不被短路（D-2）：归档 change + 主仓 archi 模型把 `src/` 归到 `App` ⇒ 文件行 `changed = None` 全列成立且 `module = Some("App")` 照常（归档回落主仓根 `anchor = exec_root.unwrap_or(root)`） | 新增 |
| `get_change_test_report()` | 回归 | 按模块分组回填面（delta 场景「按模块分组」的后端可观察面）：模型含两元素 + 一个无主文件 ⇒ 文件行 `module` 各归其 FQN、无主文件 `module = None`（组头与末组呈现在前端） | 回归 |
| `get_change_test_report()` | 正向 | active 回填复核（AC-2）：`测试报告_变更集与模块归属回填` 按新基准复核（root=`src-tauri`，报告内相对路径 `src/a.ts` / `src/other.ts`；真实 git 仓改动 `src/a.ts`）⇒ `src/a.ts` `changed = Some(true)`、`src/other.ts` `Some(false)`、`module = Some("App")` | 修改 |
| `get_change_test_report()` | 正向 | active + 子目录执行根（`seed_exec_root_change`，`exec_root = <host>/packages/desktop`）：exec 根内改动 `src/a.ts`（相对执行根）+ 报告覆盖绝对路径 `<exec_root>/src/a.ts`（执行根前缀剥离 = `src/a.ts`）⇒ 编辑集与报告键逐字相等 → `changed = Some(true)`；未改文件 `Some(false)` | 新增 |
| `get_change_test_report()` | 正向 | active 只留变更文件的数据面（delta 场景「只留变更文件」）：报告 10 个文件、编辑集只触及其中 2 个 ⇒ 返回 10 行中 2 行 `changed = Some(true)`、8 行 `Some(false)`（前端按 `changed === true` 过滤呈现 2 行） | 新增 |
| `get_change_test_report()` | 异常 | 变更范围不可知（delta 场景「变更范围不可知」/ AC-2）：active change 但编辑集取数失败（主仓非 git 仓 / 无基础提交）⇒ `change_edit_set(...).ok()` 降级 `None` ⇒ `changed` 全 `None`；命令仍返回 `Ok(Some(report))` 不报错 | 新增 |
| `get_change_test_report()` | 边界 | active + 空编辑集（干净仓 `Some([])`，AC-2）：所有行 `changed = Some(false)`（≠ `None`）；「本次变更未触及报告中的任何文件」空态由前端承接（`## 不可测试项` 6） | 新增 |
| `get_change_test_report()` | 回归 | 空态与异常分流（既有 `测试报告_空态与异常分流` 原样复跑）：无 `summary.json` → `Ok(None)`；未知 id → `Ok(None)`；blank root → `Ok(None)`；`summary.json` 非法 → `Err` | 回归 |
| `get_change_test_report()` | 回归 | 签名与返回 DTO 零变化（AC-5）：`(app, root, id) -> Result<Option<ChangeTestReport>, String>` 调用面与出参字段形状逐字不变（既有 `测试报告_执行根记录按id寻址命中` 原样复跑） | 回归 |
| `get_change_test_report_with()` | 回归 | 首 poll 为 `Pending`（既有 `冷开命令首次poll为pending` 原样复跑，AC-5 调用面不变） | 回归 |
| `get_change_test_report_inner()` | 边界 | `locate_change` 未命中（未知 id / 目录缺失）→ `Ok(None)`（既有断言复跑） | 回归 |
| `annotate_report()` | 回归 | 私有装配面：`archived = true` 时不产生 `change_edit_set` 副作用（与 `get_change_test_report()` 零写副作用行同一断言面）；active 分支原样 `change_edit_set(anchor, "HEAD").ok()`（`anchor = exec_root.unwrap_or(root)`）；归属回填经 `archi::dto::graph_view(anchor)` + `OwnerIndex` 逐字不变 | 回归 |
| `add_workspace()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_answer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_interrupt()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_queue_prompt()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_session_transcript()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_session_watch()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_start()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_steer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `agent_stop()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_api_check()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_api_format()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_change_summary()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_drift()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_file_tree()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_graph()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archi_module()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `archive_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `change_flow_answer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `change_flow_confirm()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `change_flow_start()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `change_flow_stop()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `change_flow_watch()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `code_stats()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `create_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `create_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `db_models()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `db_records()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `delete_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `delete_agent_provider()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `delete_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `delete_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `ensure_explore_session()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `exec_output_path()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `explore_doc_path()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `export_bindings()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `get_change_detail()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `get_default_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_agent_instances()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_agent_providers()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_archi_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_change_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_changes()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_config_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_explore_records()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_model_catalog()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `list_workspaces()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `notification_list()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `notification_mark_all_read()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `notification_mark_read()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `notification_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `notification_subscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `promote_explore()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `read_artifact()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `read_exec_command()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `read_exec_output_delta()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `read_file()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `remove_workspace()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `rename_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `save_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `save_agent_provider()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `scan_explores()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `session_detail()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `session_tool_surface()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `set_default_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `update_check()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `update_download()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `update_explore_title()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `update_explore_workflow_type()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `update_install()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `watch_subscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `watch_unsubscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `workspace_config()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `workspace_config_apply()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 |
| `ActiveRunView` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `AgentProviderTuning` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `AppEnvironment` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `ArchiArtifactWriter` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `ChangeDetailUnified` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `CodeStatsReport` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `CodeTotals` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `CreateProgressEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `DataRoot` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `DirNode` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `ExecOutputChunk` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `FileNode` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `FileSlice` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `FileStat` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `FileWatchEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `LanguageStats` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `NotificationBridge` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `NotificationBus` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `Probe` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `RootError` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `RootSource` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `Summary` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `TreeEntry` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `UpdateDownloadEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `UpdateInfo` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `UpdateSession` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `WatchRegistry` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |
| `WorkspaceConfigReport` | 回归 | 协议类型形状 / 序列化字段面逐字不变（本变更零改动；回归口径） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实组合） | 零替身：`tauri::test::mock_app()` 托管真实 `WorkspaceStores`（`WorkspaceStores::open(tempdir)`）；change 目录与报告树（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json`）真实写盘于 tempdir；`Env::as_git_repo()` 建真实 git 仓（`git init` + 提交）供 `change_edit_set` 取数；`archi::dto::graph_view` 读临时目录内真实模型文件；不 mock `vcs_runtime::ProcessArchiveVcs`（AC-1 的「不调 `change_edit_set`」以主仓 `.git/info/exclude` 字节不变 + `changed = None` 双可观察断言，而非替身计数） | `get_change_test_report()` 全部行为用例 |
| 进程边界（git 子进程，不 mock） | 真实 git 可执行文件（测试环境 PATH 可达，与产品硬依赖同口径）；归档短路用例以「读取前后 exclude 字节不变」为主断言，另设 active 对照组（读取后被 ensure 追加四条 pattern）证明断言有牙 | 零 git 写副作用 / 归档短路反证 / active 回填用例 |
| 文件系统 | 真实 `tempfile::TempDir`（`Env` RAII 自动清理）；不 mock fs | 全部用例 |
| 无 mock（源码自证 + 回归锚） | `include_str!("lib.rs")` / `all_commands!` 宏展开清单等编译锚与源码自证，零 IO 零替身；协议 op / 类型回归锚为既有公开面断言 | `lib_test.rs` 回归行与 75 op / 28 类型回归行 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs` | `read_change_test_report()`（正向 / 边界 / 异常各行）、`normalize_path()` 各行、`find_substring_ignore_case()` 行、`merge_files()` 各行、`ChangeTestReport.annotate()` 各行、`report_view.rs 冻结面与死代码清理()` | `design.md` 变更清单 `report_view.rs` 行 + C1 + 入口实现调用链：`read_change_test_report` → `read_plan` → `merge_files` → `normalize_path`（含 `find_substring_ignore_case`）；`ChangeTestReport::annotate` |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `get_change_test_report()`（归档短路 / 双信号 / 零 git 写副作用 / 组合样本回归 / active 三态各行）、`get_change_test_report_with()`、`get_change_test_report_inner()`、`annotate_report()` | `design.md` 变更清单 `commands/changes/mod.rs` 行 + C2 + 入口实现调用链：`get_change_test_report` → `get_change_test_report_with` → `get_change_test_report_inner` → `annotate_report` |

---

## 不可测试项

1. **无归属 · `packages/desktop/package.json`（C3 / AC-6）**：`version` `0.8.22` → `0.8.23`（patch +1）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`src-tauri/Cargo.toml` crate 版本行（`0.1.0`）不随动——JSON 静态读数，**无单元测试单元**。
2. **无归属 · `openspec/specs/desktop-test-report-view/spec.md`**：`openspec/**` 在模型 exclude 清单（无模块落点）；本变更**零改动**（基线仍为旧口径，由 change 目录 delta 覆盖，全量合并进基线归归档 `spec_sync_prompt`）——产品测试零引用 `openspec/specs/**` 语料，无单元测试单元。
3. **无归属 · `openspec/changes/test-tab-mutation-score-invisible/**`**：change 自身文稿（`proposal` / `explore` / `design` / `tasks` / `specs/**` / 本 `test-design.md` / `reports/**`），`openspec/**` exclude、非产品面——非测试对象。
4. **无归属 · `.dev-team/architecture/**`（AC-6 · 拓扑零改动 / 契约资产零改动）**：模型声明（`graph/model/*.toml`）、模块文档（`ChecksRuntime.md` / `Shell.md`）、2 份协议文件（`crates/infra/checks/src/lib.i.rs` / `src/lib.i.rs`）**均在盘**、本变更逐字零改动（不写 `.i.*`、不调 `archi_element` / `archi_relation` / `archi_contract`）——契约资产核对通过（无缺失项），无测试单元。三处**冻结不动**的陈旧文案（Q-1）：协议声明注释 `checks/src/lib.i.rs:101 / 109`、specta 字段注释 `report_view.rs:109 / 115-116`（随 `bindings:export` 进 `bindings.ts:2195 / 2202`）、模块文档 `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`——按 D-5 / D-6 零改动，不设断言、非缺口。
5. **禁止修改模块（proposal `### 禁止修改模块`）**：`Backend.Infra.VcsRuntime`（8 文件）/ `Backend.Infra.Store`（18 文件）/ `Backend.Core.Orchestration.Steps`（2 文件）/ `Backend.Core.Workflow`（77 文件）/ `Desktop.Views.Changes.Report`（2 文件）/ `Desktop.Views.Changes`（68 文件）——零改动，不进测试面、无测试单元。AC-1 的「不调 `change_edit_set`」由 `Backend.Shell` 章以可观察断言（主仓 `.git/info/exclude` 字节不变 + `changed = None`）承接，不在 `Backend.Infra.VcsRuntime` 增设测试；AC-2 的 active 取数走该模块既有实现、行为不变。
6. **前端零改动（AC-1 的 UI 呈现面 / AC-2 空态 / AC-5）**：`changedKnown = false` ⇒ 不过滤 + `test-report-unknown-change` 提示已由既有实现支持（`change-test-report-panel.tsx:186 / 246`），「本次变更未触及报告中的任何文件」空态与「只留变更文件」过滤均由同一组件承接——属禁止修改模块 `Desktop.Views.Changes.Report` / `Desktop.Views.Changes`，前端零改动 ⇒ **无新增测试单元**；既有前端用例（`views/changes/change-detail-view.test.tsx:4012` 断言 `test-report-unknown-change` 在场）作为既有回归锚保留。
7. **静态读数与门禁（AC-5 / AC-6）**：`src/types/generated/` 零 diff（`pnpm run check` 内含 `bindings:export` 复跑对拍）、`cargo fmt --check` / `cargo clippy`、`archi_check`（起点 `status = warnings` / `passed = true`；存量 `undeclaredDependency` 1 / `protocolUnlinked` 2 / `suppressed` 2 与 `artifacts.unformatted` 23 / `orphaned` 4 只记录不处置）——桌面端门禁 / 静态检查步骤，非单元测试单元；本设计不复制命令串。
8. **术语澄清（非缺口登记）**：`design.md` 把 2 个涉及模块记「接口面留白 / 无可用契约」，其义为本次**零接口面新增 / 修改条目**（`design.md`「公共函数 / API」与「类型定义」两表零行）；两份协议文件在盘可解析且有 op / 具名类型（`ChecksRuntime` 0 op / 11 类型、`Shell` 75 op / 28 类型），本次零 diff ⇒ 一致性核对两侧零-vs-零、无缺口 ⇒ 测试面按过程 3 / 4b 取协议文件 op / 具名类型（契约面覆盖），**未静默降级**。契约资产在盘（无缺失）。
9. **观察项与明确不做（proposal 风险 + Q-2…Q-5，非本变更加盖）**：
   - **Q-2**：`mutation.cwd` 显式配置致 exec_dir ≠ exec_root 时 Stryker 键与覆盖键不齐——本变更不处理；兜底「两侧各行保留（不静默丢行），只是不合并」，无测试单元；
   - **Q-3**：active 态 ③ 残留（编辑集 ∩ `plan.files` = ∅ 时仍 0 行、整卡被滤）——本变更不解决；active 空编辑集 `Some(false)` 行为由 `Backend.Shell` 章边界行锚定，整卡空态呈现在前端；
   - **Q-4**：`strip_prefix_ignore_case` 无路径边界守卫（`…/wt` 与 `…/wt-old` 相邻前缀可被误剥）——既有行为保留、不改写，不新增断言；
   - **Q-5**：llvm-cov 输出绝对路径时 cargo-mutants 键不齐（本仓既有工件样本与 fixtures 为相对形态，不触发）——留待后续，无测试单元。
10. **既有测试期望随基改的落点（非缺口，设计说明）**：`report_view_test.rs` 的 `读面_覆盖与突变按归一路径合并` / `读面_路径归一大小写不敏与反斜杠` / `annotate_回填变更范围与模块归属` 与 `commands/changes/mod_test.rs` 的 `测试报告_变更集与模块归属回填` 已在两章 `#### 用例` 表以「修改」行承接；`Backend.Core.Workflow` 的 corpus golden 不动（禁止修改模块，零改动）。
