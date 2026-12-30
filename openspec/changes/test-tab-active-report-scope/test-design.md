# 测试设计: test-tab-active-report-scope

> **输入**：`proposal.md`（4 个涉及模块 / 4 个禁止修改模块 / AC-1…AC-7）、`design.md`（对齐说明 / `### 契约资产与接口面处置` / D-1…D-7 / C1–C5 / 变更清单 4 模块 + `### 无归属` + `### 禁止修改文件` / 数据模型 / 依赖 / Q-1…Q-3）、能力 delta `specs/desktop-test-report-view/spec.md`（RENAMED + MODIFIED 一条需求 + `## Module Contract`）、`tasks.md`。
> **范围**：只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**：2 处 Rust 源码行为改动（`report_view.rs` 报告 DTO 删 `changed` + `annotate` 单回调；`commands/changes/mod.rs` 报告回填装配面零编辑集）+ 1 处前端面板改动（`change-test-report-panel.tsx` 全量展示与空态两态）+ 生成物随 DTO 重导（`bindings.ts` / `bindings.zod.ts`）+ 1 处版本号 patch；零新文件、零新类型、零新配置键、零架构拓扑改动。
> **测试框架与测区（实测）**：
> - **后端 Rust workspace**（`cargo nextest`，rustc 内建 harness），零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；`#![cfg_attr(test, allow(non_snake_case))]` 放行中文测试函数名；crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)]` 挂载（已实测：`checks/src/lib.rs` → `#[cfg(test)] mod lib_test;`；`checks/src/report_view.rs` 尾部 → `#[cfg(test)] #[path = "report_view_test.rs"] mod report_view_test;`；`src-tauri/src/lib.rs` → `#[cfg(test)] #[path = "lib_test.rs"] mod lib_test;`；`src-tauri/src/commands/changes/mod.rs` → `#[cfg(test)] mod mod_test;`）。入口同级测试文件均在盘：`checks/src/lib_test.rs`（11 类型公开面回归）与 `src-tauri/src/lib_test.rs`（`all_commands!` 登记面 + 壳层出口面）。测试文件扩展名 `.rs`；临时目录用 `tempfile::TempDir`；真实 git 仓夹具 `Env::as_git_repo()`；`tauri::test::mock_app()` 托管真实 `WorkspaceStores`。
> - **前端 TS/TSX**（`vite-plus` 的 `vp test`；`vite-plus/test` 导入 `describe / it / expect / vi` + `@testing-library/react`；IPC 经 `vi.mock('@tauri-apps/api/core', ...)` 的 `invokeMock` 注入）；测试文件扩展名 `.test.tsx` / `.test.ts`；既有测试页签用例落 `packages/desktop/src/views/changes/change-detail-view.test.tsx`（`describe('ChangeDetailView：测试页签')`，`testReportResult` 夹具 + `renderDetail`）；生成物观察面既有 `packages/desktop/src/lib/ipc.test.ts`（`generatedSource` / `declarationBlockOf` 读 `bindings.ts` / `bindings.zod.ts` 文本）。
> **契约资产核对（`design.md` 变更清单；`archi_detail` / 实测）**：
> - 协议文件**全部在盘可解析**：`packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（0 op / 11 具名类型，**本批已同步**：`FileTestReport` 无 `changed` 字段、`file` 注释「执行根相对 POSIX 路径（归一不中时保留报告原样）。」）与 `packages/desktop/src-tauri/src/lib.i.rs`（79 op / 31 具名类型，本次**零改动**）。源码侧 `report_view.rs` / `commands/changes/mod.rs` / `change-test-report-panel.tsx` 与生成物仍为改前形态（实现相位落盘）——本设计按 `design.md` 目标态设计，协议是手写真相（契约先行）。
> - 模块文档：`.dev-team/architecture/models/Desktop/Views/Changes/Report.md` **在盘且已按 C3 文档面改写**（「模块分组」/「路径与筛选」两段）；`ChecksRuntime.md` / `Shell.md` / `GeneratedBindings.md` 在盘、零改动。
> - 模型声明 `.dev-team/architecture/models/**/*.toml` 逐字零改动（拓扑零改动：零新元素 / 零新边 / 零 `kind` 变更）。
> - 契约资产**无缺失**；无「以检查工具承接」的转交项。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**：
> - `Backend.Infra.ChecksRuntime`：`design.md`「类型定义」标记修改的 `FileTestReport`（Rust DTO / 协议声明 / TS 生成物 / zod 生成物）与协议文件 `lib.i.rs` 同批同名同型（删 `changed`、`file` 注释口径对齐）——一致；`design.md`「公共函数 / API」标记修改的 `ChangeTestReport::annotate` 为类型固有方法，协议声明面只含类型（`trait Ops {}` 为空，design D-6 明写）——两侧无口径分叉。**一致性核对通过**。
> - `Backend.Shell`：协议 `src/lib.i.rs` 在盘可解析（79 op / 31 具名类型，本批零 diff）；`design.md` 两表本组零行 ⇒ 零-vs-零，**一致性核对通过**。`design.md` 文中「75 op / 28 具名类型」为上一 change 的陈旧计数读数（不影响条目级核对，测试面按实测 79 op / 31 类型；见 `## 不可测试项` 6）。
> - `Desktop.Views.Changes.Report` / `Desktop.GeneratedBindings`：`api = "none"`（显式无接口面，前端模块 / 生成物目录无协议文件）⇒ 无有效契约（显式留白，非缺口）；测试面分别按「空章节框架」与「文件公开导出」（见粒度判定表）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**：

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.ChecksRuntime`（package，修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/crates/infra/checks/` | **有效契约**（`lib.i.rs` 在盘可解析，0 op / 11 具名类型，`FileTestReport` 修改已同批写入；与 design 一致）⇒ 测试面取协议 11 具名类型 + `design.md` 公共 API `ChangeTestReport::annotate` + C1 不变量面；行为条件取 design C1 / D-1 / D-5 + delta 场景 + AC-1 / AC-3 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（既有，回归锚）+ 既有 sidecar `packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs`（改 + 新） |
| `Backend.Shell`（module，修改意图 `修改行为`） | `packages/desktop/src-tauri/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src-tauri/src/` | **有效契约**（`src/lib.i.rs` 在盘可解析，79 op / 31 具名类型，本批零 diff；与 design 零-vs-零一致）⇒ 测试面取协议 79 op / 31 具名类型（回归口径，`get_change_test_report` 为变更面）+ 行为条件取 design C2 / D-2 / D-7 + delta 场景 + AC-1 / AC-2 / AC-4 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs`（既有，回归锚）+ 既有 sidecar `packages/desktop/src-tauri/src/commands/changes/mod_test.rs`（改 + 新） |
| `Desktop.Views.Changes.Report`（module，修改意图 `修改行为`） | `packages/desktop/src/views/changes/report/change-test-report-panel.tsx`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）；覆盖 `./packages/desktop/src/views/changes/report/` | **无有效契约**（`api = "none"`，前端模块无协议文件）且 `design.md` 公共 API 表本组零行（`ChangeTestReportPanel` / `ChangeTestReportPanelProps` 导出面不变）⇒ **空章节框架**（`#### 待测功能` 留 HTML 注释）；行为用例条件取 design C3 / 修改文件表 + delta 场景 + AC-1 / AC-4 / AC-5 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src/views/changes/report/change-test-report-panel.test.tsx`（新，按落点规则派生）+ 既有 `packages/desktop/src/views/changes/change-detail-view.test.tsx`（改，design Q-1 / 既有测试期望随基改） |
| `Desktop.GeneratedBindings`（module，修改意图 `修改行为`；**入口显式 `none`**） | `none`（模型 `entry = "none"`，`resolvedEntry.absence = disabled`）⇒ 未声明入口，**MUST NOT 编造**；覆盖 `./packages/desktop/src/types/generated/` | **无有效契约**（`api = "none"`）且 design 公共 API 表本组零行 ⇒ 文件级降级，测试面取 `design.md` 修改文件表两行（C4 重导）+ 生成物文件公开导出（`FileTestReport` / `FileTestReportSchema`）+ AC-3 | **文件级（降级；显式无入口）：2 章** | `…/types/generated/bindings.ts` → `packages/desktop/src/lib/ipc.test.ts`；`…/types/generated/bindings.zod.ts` → 同（生成物观察面既有测试文件） |
| `### 无归属`（`package.json` / `Report.md` / 模型 `.toml` / `openspec/**` / change 文稿） | — | 无公开导出可测面（版本号 / 契约资产 / 语料）；产品测试零引用 `openspec/**` 与 `.dev-team/**` | **无测试单元**（见 `## 不可测试项` 1–5） | — |

> **测试面与落点的唯一表达**：入口已声明的 3 个涉改模块（`Backend.Infra.ChecksRuntime` / `Backend.Shell` / `Desktop.Views.Changes.Report`）**各恰一个**模块级章节，各章右侧首项均为入口同级测试文件（`checks/src/lib_test.rs`（既有）、`src/lib_test.rs`（既有）、`report/change-test-report-panel.test.tsx`（新）），并含本次承接改基与新增断言的既有测试文件（`checks/src/report_view_test.rs`、`src/commands/changes/mod_test.rs`、`views/changes/change-detail-view.test.tsx`）。`Desktop.GeneratedBindings` 显式 `entry = "none"` ⇒ 两份生成物各立文件级章节（左侧写源文件路径），**零模块级章节**。模块内文件（`report_view.rs` / `checks/src/lib.i.rs` / `commands/changes/mod.rs`）**MUST NOT** 另立文件级章节，登记 `## 间接覆盖`。本变更**无「无测试变更」模块**（四组均有可测行为变更：DTO 退役 / 命令层零编辑集 / 前端全量展示与空态两态 / 生成物重导）。
> **降级说明（合法状态，不是终态）**：`Desktop.GeneratedBindings` 的 `entry = "none"` 是模型显式声明（`absence = disabled`）⇒ 文件级（降级）；生成物目录无入口语义，本相位 MUST NOT 自行补模型声明或按语言约定推定入口；若后续需要模块级锚点可在模型登记面补显式测试入口（建议，见 `## 不可测试项` 10）。本变更不属 test-only 补测（公开面有实际行为变化与 DTO 形状变化）。
> **范围越界面**：proposal `### 涉及模块` 4 组 = 3 个模块级章节 + 2 个文件级章节（同一模块两份生成物），无扩面；`### 禁止修改模块` 4 组零测试单元（`## 不可测试项` 7）；`## 间接覆盖` 覆盖本次修改的全部模块内源码文件（2 个）+ 协议文件（1 份），共 3 行。
> **迭代类型词汇**：`新增`（本变更引入的断言面）/ `修改`（既有断言换面）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**：`正向` / `边界` / `异常` / `回归`。
> **边界 / 异常系统化映射**：各 `#### 用例` 对参数类型逐类布边界——`str`（`""` / 超长 >1000 字符 / 特殊字符 `\n` `\0` emoji / 缺必填字段）、`bool`（true / false / 缺省未传）、`list`（`[]` / 单元素 / 多元素 / 超大 1579 行 / `None`）、`dict`（缺失必填字段 / 字段类型错）、`Optional[T]`（`None` → JSON `null`）、`f64`（`0.0` / `-0.0` / `100.0` / `NaN` / `±Infinity` / `None`）、`u64`（`0` / `u64::MAX`）、`i64`（`0` / `-1` / `i64::MAX` / `None`）。**协议类型形态边界**：`Option<T>` 全补 `None` 态（含 Shell 章 op 的 `Option` 入参与 `Option` 返回）；`Vec<T>` 空 / 单 / 多三态（`PlanTestReport.files` / `ChangeTestReport.plans` 与 Shell 章 `ActiveRunView.nodes` / `edges`、`WorkspaceConfigReport.diagnostics`、`CodeStatsReport.languages` / `tree`、`DirNode.children`、`Probe.models` / `Summary.models`、`notification_mark_read(ids)` 及各 `Vec` 返回 op）；**enum N+1 覆盖**：`checks/src/lib.i.rs` 11 具名类型全为 struct（无 enum，不适用），`src/lib.i.rs` 有 3 个 enum（`RootSource`：`Prod` / `DevDefault` / `Env`；`TreeEntry`：`Dir` / `File`；`UpdateDownloadEvent`：`Started` / `Progress` / `Finished`）——每个枚举值各一行 + 非法值反序列化 `Err` 一行（见 `Backend.Shell` 章）；`checks/src/lib.i.rs` 的 `trait Ops` 为空（0 op，无 `Result` 返回签名）；`src/lib.i.rs` 79 op 的 bool 两态 / `Option` null 态 / `Vec` 空单多 / `i64` 边界逐条落行（见 `Backend.Shell` 章）。**并列多非法条件**的用例逐条独立成例（不合并到同一行）。**负向路径零副作用**：读路径零 git 写（`.git/info/exclude` 字节不变）、零 spawn、零写盘。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 7 条 AC（AC-1…AC-7）；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **active 同样全量并集**：active change 的报告含 10 个文件、本 change 编辑集只触及其中 2 个 ⇒ 文件表呈现全部 10 行（不按编辑集过滤）；页面无「· 仅本次变更」后缀、无「无法判定本次变更范围」提示 | `Backend.Shell`（模块级：`commands/changes/mod_test.rs` 的 active 全量 10 行行 / 零编辑集行）；`Backend.Infra.ChecksRuntime`（模块级：`FileTestReport` 五字段行 / `annotate()` 只回填 `module` 行）；`Desktop.Views.Changes.Report`（模块级：全量 2 行行 / 无旧提示与旧后缀行） |
| AC-2 | **所有 change 读路径零 git 写副作用**：读取任意 change（active / archived）的测试报告 ⇒ `change_edit_set` 零调用、主仓 `.git/info/exclude` 零写入；非 git 仓 / 无基础提交同样能读报告（不再有「编辑集取数失败降级」分支） | `Backend.Shell`（模块级：active 与归档读取前后 exclude 字节逐字相同行 / 非 git 仓与无基础提交可读行 / `annotate_report()` 三参零编辑集行） |
| AC-3 | **`changed` 字段退役**：`FileTestReport` 无 `changed` 字段（Rust DTO + 协议声明 + 生成物 `bindings.ts` / `bindings.zod.ts` 同步）；`ChangeTestReport::annotate` 只收 owner 回调；`get_change_test_report` 签名与 `ChangeTestReport` 其余字段面不变；`FileTestReport.file` 注释口径为「执行根相对 POSIX 路径」 | `Backend.Infra.ChecksRuntime`（模块级：`FileTestReport` 五字段序列化行 / 协议反序列化行 / 冻结面自证行 / `annotate()` 单回调行）；`Backend.Shell`（模块级：`get_change_test_report()` 签名与返回 DTO 回归行）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` 无 `changed` 行 / `bindings.zod.ts` 无 `changed` getter 行） |
| AC-4 | **模块归属回填照常**：`module` 仍按 `anchor = exec_root.unwrap_or(root)` 读架构模型（`graph_view` + `OwnerIndex` 最长前缀）回填；模型不可读时全 `null` → 落「（未归属模块）」组，不隐藏文件；分组按 FQN 字典序 | `Backend.Shell`（模块级：归档回落主仓根行 / active 子目录执行根行 / 模型不可读全 `null` 行 / 按模块分组回填行）；`Desktop.Views.Changes.Report`（模块级：按 FQN 字典序分组行 / 未归属末组行 / 模型不可读不隐藏行） |
| AC-5 | **空态两态**：无筛选（查询串为空且未勾选「仅有突变结果」）且报告无任何文件 ⇒ 「报告中没有任何文件。」；有筛选且无命中 ⇒ 「没有符合筛选条件的文件。」；testid `test-report-no-files`；不渲染空 suite 卡 | `Desktop.Views.Changes.Report`（模块级：无筛选空态行 / 路径筛选无命中行 / 仅突变筛选无命中行 / 空白 query 判据行 / 不渲染空卡行） |
| AC-6 | **明确不动面**：`change_edit_set` 实现不动；`read_change_test_report` 路径归一（执行根相对 POSIX）与 `merge_files` 并集口径不动；报告树 JSON schema 不动；`use-change-test-report.ts` 与 `change-detail-view.tsx` 的 `testReportRevision` 不动；`desktop-mutation-testing` / `desktop-test-execution` 零改动 | `Backend.Infra.ChecksRuntime`（模块级：`read_change_test_report()` / `merge_files()` / `normalize_path()` 回归行）；`Backend.Shell`（模块级：签名与空态回归行）；其余零改动面为静态读数（`## 不可测试项` 7 / 8） |
| AC-7 | **架构与版本纪律**：架构模型零改动（零新元素 / 零新边 / 零 `kind` 变更；本相位不写 `.i.*` 与协议文件）；`packages/desktop/package.json` `version` patch +1（0.8.30 → 0.8.31），`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动 | —（版本号 / 模型零改动 / 契约资产与静态读数，见 `## 不可测试项` 1 / 3 / 5 / 9） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `Backend.Shell` 章的 `get_change_test_report()` active 全量 10 行行 / 归档组合样本行 + `annotate_report()` 行；`Backend.Infra.ChecksRuntime` 章的 `FileTestReport` 五字段行 + `ChangeTestReport.annotate()` 行；`Desktop.Views.Changes.Report` 章的全量 2 行行 / 无旧提示与旧后缀行。
> - **AC-2** → `Backend.Shell` 章的 active 与归档读取前后 exclude 字节逐字相同行 / 非 git 仓与无基础提交可读行 / `annotate_report()` 三参零编辑集行。
> - **AC-3** → `Backend.Infra.ChecksRuntime` 章的 `FileTestReport` 五字段序列化行 / 协议反序列化行 / 冻结面自证行 + `ChangeTestReport.annotate()` 单回调行；`Backend.Shell` 章的签名与返回 DTO 回归行；`Desktop.GeneratedBindings` 两文件级章节的 `FileTestReport` / `FileTestReportSchema` 行。
> - **AC-4** → `Backend.Shell` 章的归档回落主仓根行 / active 子目录执行根行 / 模型不可读行 / 按模块分组回填行；`Desktop.Views.Changes.Report` 章的按 FQN 字典序分组行 / 未归属末组行 / 模型不可读不隐藏行。
> - **AC-5** → `Desktop.Views.Changes.Report` 章的无筛选空态行 / 路径筛选无命中行 / 仅突变筛选无命中行 / 空白 query 判据行 / 不渲染空卡行。
> - **AC-6** → `Backend.Infra.ChecksRuntime` 章的 `read_change_test_report()` / `merge_files()` / `normalize_path()` 回归行 + `Backend.Shell` 章签名与空态回归行；其余零改动面 → `## 不可测试项` 7 / 8。
> - **AC-7** → `## 不可测试项` 1 / 3 / 5 / 9（无单元测试面）。

---

## 单元测试

### Backend.Infra.ChecksRuntime -> packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/checks/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`report_view.rs` 为模块内文件（本次修改），**不另立文件级章节**（登记 `## 间接覆盖`）；其行为用例落既有同 crate sidecar `report_view_test.rs`（`report_view.rs` 尾行 `#[cfg(test)] #[path = "report_view_test.rs"] mod report_view_test;` 挂载，子模块可直调私有函数，不新增任何导出）。

**测试面**：协议文件 `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 在盘可解析（0 op / 11 具名类型），本次**已同批写入** `FileTestReport` 修改（删 `pub changed: Option<bool>;`、`file` 注释「执行根相对 POSIX 路径（归一不中时保留报告原样）。」）；`design.md`「公共函数 / API」表 `ChangeTestReport::annotate`（修改，类型固有方法、协议不承载，D-6）+「类型定义」表 `FileTestReport`（修改）与协议一致 ⇒ **一致性核对通过**。测试面取协议 11 具名类型（回归 + `FileTestReport` 变更面）+ `ChangeTestReport.annotate()` + C1 不变量面（`read_change_test_report` / `merge_files` 回归）；行为条件取 `design.md` C1 / D-1 / D-5 + `desktop-test-report-view` delta 的 `#### Scenario:`（`changed` 字段退役 / 按模块分组 / 架构模型不可读不隐藏文件 / active 同样全量并集）+ AC-1 / AC-3 / AC-4。**协议文件是手写真相，未用 grep 源文件导出声明替代**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `packages/desktop/src-tauri/crates/infra/checks/src/lib_test.rs`（入口同级；既有，回归锚） | 11 具名类型公开面回归 / 边界 / 异常行（`FileTestReport` 五字段与协议反序列化改基 + 其余 10 类型原样复跑） |
| `packages/desktop/src-tauri/crates/infra/checks/src/report_view_test.rs`（既有 sidecar；改 + 新） | `ChangeTestReport.annotate()` 各行、`merge_files()` 各行、`read_change_test_report()` 各行、`normalize_path()` / `find_substring_ignore_case()` 回归、`report_view.rs 冻结面与死代码清理()` |

#### 待测功能

**契约面（`lib.i.rs`，0 op / 11 具名类型；`FileTestReport` 本批修改）**

- `ProcessStaticCheck`: 协议类型（静态检查门禁执行体：零字段、无状态；按配置起一次子进程，结论只取退出码为零）
- `ProcessTestExecution`: 协议类型（测试与覆盖率门禁执行体：零字段、无状态；逐 suite 探测执行、落分报告与汇总、带复用门）
- `ProcessMutation`: 协议类型（突变门禁执行体：零字段、无状态；按 suite 桶分派 cargo-mutants / Stryker，空面跳过）
- `CaseCountsView`: 协议类型（用例计数四项：total / passed / failed / skipped）
- `PlanCoverageView`: 协议类型（suite 覆盖率判定视图：pass + 三维实测 `Option<f64>` + 三维阈值）
- `MutationCountsView`: 协议类型（突变计数八项：killed / survived / timeout / noCoverage / compileError / runtimeError / ignored / total）
- `PlanMutationView`: 协议类型（suite 突变判定视图：pass / score / threshold / counts）
- `FileCoverageView`: 协议类型（单文件覆盖视图：三维百分点 + 三维原始计数，九字段全 `Option`）
- `FileTestReport`: 协议类型（单文件测试结果；**本次修改**：五字段 `file` / `coverage` / `mutationScore` / `mutationCounts` / `module`，`changed` 退役；`file` 注释口径改「执行根相对 POSIX 路径」）
- `PlanTestReport`: 协议类型（单 suite 报告视图：id / framework / root / timestamp / tests / coverage / mutation / mutationUpdatedAt / files / error）
- `ChangeTestReport`: 协议类型（变更最近一次 test-execution 聚合视图：generatedAt / conclusion / durationSeconds / tests / plans）

**`design.md` 公共 API（本模块）与 C1 不变量面**

- `ChangeTestReport.annotate()`: 公共方法（**本次修改**：签名 `pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`；去 `changed` 参数与 `BTreeSet` 临时量，体内只 `file.module = owner(&file.file)`；协议不承载固有方法，见 design D-6）
- `read_change_test_report()`: 报告读面入口（签名与路径归一四步、单 suite 错误隔离、无报告 `None` / `summary.json` 非法 `Err` 逐字不变）
- `merge_files()`: 覆盖 ∪ 突变并集（`BTreeMap` 排序、同键不重复；两处 `changed: None` 初始化删除后并集口径不变）
- `report_view.rs 冻结面与死代码清理()`: 冻结面自证——`FileTestReport.file` specta 注释新口径、`changed` 字段 / 注释 / 初始化零命中（D-5 解冻改写）、`annotate` 单回调签名

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `FileTestReport` | 正向 | 五字段 camelCase 序列化字段面：`file` / `coverage` / `mutationScore` / `mutationCounts` / `module` 逐字对拍（`mutationScore = Some(52.0)`、`module = Some("Backend.Core.Workflow")`） | 出线 JSON 恰五键、值逐字一致；**`changed` 键零命中**（键集恰 5 项）——既有 `FileTestReport_camelCase序列化字段面逐字不变` 随基改（去 `changed` 键与三态断言） | 修改 |
| `FileTestReport` | 边界 | 五字段全缺席态：`file` 空串 + 其余 `Option` 全 `None` | 出线 `{"file": "", "coverage": null, "mutationScore": null, "mutationCounts": null, "module": null}`（恰五键，`changed` 零命中）——既有 `bare` 夹具随基改 | 修改 |
| `FileTestReport` | 边界 | `file` 字符串边界：空串 `""` / 超长（>1000 字符）/ 特殊字符（`\n`、`\0`、emoji） | 序列化原样出线、不 panic、不截断、字段不丢 | 边界 |
| `FileTestReport` | 边界 | `mutationScore` 数值边界：`Some(0.0)` / `Some(-0.0)` / `Some(100.0)` / `None`；非有限值（`NaN` / `±Infinity`） | 有限值逐位出线；`None` → `null`；非有限 f64 经 serde_json 出线为 `null` 不 panic | 边界 |
| `FileTestReport` | 异常 | 协议 `#[path]` 反序列化：缺 `file` 必填字段（payload 五键去 `changed`） | `serde_json::from_value::<protocol::FileTestReport>` 返回 `Err`——既有 `FileTestReport_反序列化缺失必填字段返回错误` 随基改 | 修改 |
| `FileTestReport` | 异常 | 协议反序列化：`file` 字段类型错（数字 `123`） | 返回 `Err`（不静默补空串、不 panic） | 新增 |
| `FileTestReport` | 异常 | 协议反序列化：`file` 字段类型错（`null`） | 返回 `Err`（不静默补空串、不 panic） | 新增 |
| `FileTestReport` | 修改 | 协议 ⇄ DTO 同源：`include_str!("lib.i.rs")` 的 `FileTestReport` 块零 `changed`、`file` 注释「执行根相对 POSIX 路径（归一不中时保留报告原样）。」；`report_view::FileTestReport` 序列化键集与协议字段集（五键）逐字一致 | 两侧零分叉；`changed` 在协议与 DTO 双侧零命中 | 修改 |
| `PlanTestReport` | 修改 | camelCase 十字段序列化字段面逐字不变；内嵌 `files` 的 `FileTestReport` 夹具去 `changed` 键后对拍（`files` 空 / 单 / 多三态） | 字段名与值逐字对拍；`changed` 键零命中 | 修改 |
| `PlanTestReport` | 回归 | 单 suite 读取失败态：`error = Some("原因")` / `coverage = None` / `mutation = None` / `files = []` | 序列化出线 `error` 为原因串、其余缺席 `null` / `[]`，不 panic | 回归 |
| `PlanTestReport` | 异常 | 反序列化缺 `tests` 必填字段 | `serde_json::from_value::<protocol::PlanTestReport>` 返回 `Err` | 回归 |
| `ChangeTestReport` | 回归 | camelCase 五字段序列化字段面逐字不变；`plans` 空 / 单 / 多三态；`generatedAt` / `conclusion` / `durationSeconds` 的 `None` 态 | 字段名与值逐字对拍 | 回归 |
| `ChangeTestReport` | 回归 | 无报告空态：`generatedAt = None` / `conclusion = None` / `durationSeconds = None` / `tests` 全 0 / `plans = []` | 出线全 `null` / 0 / `[]`，不 panic、不误填默认结论 | 回归 |
| `ChangeTestReport` | 异常 | 反序列化缺 `tests` 必填字段 | 返回 `Err` | 回归 |
| `CaseCountsView` | 回归 | camelCase 四字段序列化字段面逐字不变；边界全 0（空 suite）与 `u64::MAX` | 字段名与值逐字对拍；边界不 panic、字段不丢 | 回归 |
| `CaseCountsView` | 异常 | 反序列化缺必填字段（缺 `total`） | 返回 `Err`（不静默补 0、不 panic） | 回归 |
| `CaseCountsView` | 异常 | 反序列化字段类型错（`total: "x"`） | 返回 `Err`（不静默补 0、不 panic） | 回归 |
| `PlanCoverageView` | 回归 | camelCase 七字段序列化字段面逐字不变；边界 `pass` 两态、`lines` / `branches` / `functions` 的 `None` 与 `Some(0.0)` / `Some(100.0)`、阈值 `0.0` | 字段名与值逐字对拍 | 回归 |
| `PlanCoverageView` | 异常 | 反序列化缺 `pass` 必填字段 | 返回 `Err` | 回归 |
| `MutationCountsView` | 回归 | camelCase 八字段序列化字段面逐字不变；边界全 0 与 `u64::MAX` | 字段名与值逐字对拍 | 回归 |
| `MutationCountsView` | 异常 | 反序列化缺 `total` 必填字段 | 返回 `Err` | 回归 |
| `PlanMutationView` | 回归 | camelCase 四字段序列化字段面逐字不变；边界 `pass` 两态、`score` `0.0` / `100.0`、`threshold` `0.0` / `60.0`、`counts` 内嵌全 0 | 字段名与值逐字对拍 | 回归 |
| `PlanMutationView` | 异常 | 反序列化缺 `counts` 必填字段 | 返回 `Err` | 回归 |
| `FileCoverageView` | 回归 | camelCase 九字段序列化字段面逐字不变；边界全部 `Option` 为 `None`（全 null）与全部 `Some` 两态 | 字段名与值逐字对拍；`None` 出线为 `null` | 回归 |
| `FileCoverageView` | 异常 | 反序列化字段类型错（`lines: "x"`） | 返回 `Err` | 回归 |
| `ProcessStaticCheck` | 回归 | 零字段无状态（`size_of == 0`、`new()` / 默认构造可重复） | 既有 `执行体三类型零字段无状态` 原样复跑 | 回归 |
| `ProcessTestExecution` | 回归 | 同上 | 断言逐字不变（无输入面，无异常路径） | 回归 |
| `ProcessMutation` | 回归 | 零字段无状态；`MutationRunner::run` 签名与端口面锚定（既有断言） | 断言逐字不变 | 回归 |
| `ChangeTestReport.annotate()` | 正向 | 两 suite fixture（js 三文件 `app/src/a.ts` / `b.ts` / `c.ts` + rust 一文件）；`owner` 闭包按 `app/src/` 前缀给 `Some("App.Front")`、其余 `None` | 三行 `module = Some("App.Front")`、rust 行 `module = None`；行序与路径排序不变；无 `changed` 列（结构体已无该字段）——既有 `annotate_回填变更范围与模块归属` 随基改（去 `changed` 断言） | 修改 |
| `ChangeTestReport.annotate()` | 边界 | `owner` 闭包恒返回 `None`（无主文件 / 模型不可读） | 所有行 `module = None`，文件行全部保留（`files.len()` 不丢行）——既有 `annotate_无主文件module为None行保留` 去 `changed` 断言 | 修改 |
| `ChangeTestReport.annotate()` | 边界 | 回调调用面：每个文件恰被调用一次、入参为归一后 `file` 串（只做映射不重算归属） | 调用次数 == 全部文件数；入参逐字等于行键 | 新增 |
| `ChangeTestReport.annotate()` | 边界 | 空报告：`plans = []` | 不 panic、零副作用；`annotate` 空转返回 | 边界 |
| `ChangeTestReport.annotate()` | 边界 | suite 空文件：`plans[0].files = []` | 不 panic、零副作用；`annotate` 空转返回 | 边界 |
| `ChangeTestReport.annotate()` | 回归 | 签名编译锚：`pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)`（单回调参） | 调用点按单回调编译通过；旧双参形态（`changed: Option<&[String]>`）零命中（并入冻结面自证行） | 修改 |
| `read_change_test_report()` | 回归 | 执行根为工作区根、suite root 为子目录：覆盖绝对路径按执行根前缀剥离 + Stryker 同键合并（既有 `读面_覆盖与突变按归一路径合并` / `读面_suite_root为子目录时按执行根剥离并与突变键同键合并` 原样复跑） | 合并行覆盖与突变同列、三行并集按路径排序，逐字一致 | 回归 |
| `read_change_test_report()` | 回归 | 归档形态（`exec_root = None`）按 `/<suite root>/` 子串回退（既有 `读面_执行根缺席时按suite根子串回退` 原样复跑） | 归一结果与改前逐字一致 | 回归 |
| `read_change_test_report()` | 回归 | 单 suite 子报告缺失 → 该 suite `error` + `coverage = None` + 其余照常；无 `summary.json` → `Ok(None)`；`summary.json` 非法 → `Err`（既有 `读面_单suite错误隔离与空态` 原样复跑） | 逐字一致 | 回归 |
| `read_change_test_report()` | 回归 | `plans = []` / `source_files = []` 且无 mutation → `plans` 空 / `files = []` 不报错（既有 `读面_空plans与空source_files不报错`） | 逐字一致 | 回归 |
| `read_change_test_report()` | 回归 | `report.json` 非法 → 本 suite `error`；`mutation.json` 非法 → `mutation = None`（既有 `读面_子报告与归并块非法各自降级`） | 逐字一致 | 回归 |
| `normalize_path()` / `find_substring_ignore_case()` | 回归 | 既有 12 条归一用例原样复跑（相对原样 / 执行根前缀剥离 / 大小写不敏与反斜杠 / root 空与 `.` / 归档子串回退 / 多级 root / 均不中保留 POSIX 原串 / 多字节 / 超长） | 与改前逐字一致（本变更不动路径归一） | 回归 |
| `merge_files()` | 回归 | 同键合并 / 不同键各自成行 / 按路径字典序（既有 `merge_files_同键合并并按路径字典序排序` 原样复跑；初始化删 `changed` 后行字段面为五字段） | 合并行同时含 coverage 与 mutation_score / mutation_counts；无 `changed` 字段 | 回归 |
| `merge_files()` | 回归 | 同键不重复计行样本 1579 行（既有 `merge_files_同键不重复计行_样本1579行`） | `files.len() == 1579` | 回归 |
| `merge_files()` | 回归 | 单侧缺席留空 / 空与单元素与超大列表 / 无突变段 / 非法段跳过 / 无可判突变体得分为 `None` 计数仍在（既有五条原样复跑） | 与改前逐字一致 | 回归 |
| `report_view.rs 冻结面与死代码清理()` | 修改 | `include_str!("report_view.rs")`：`pub changed` / `changed: Option<bool>` / `本 change 编辑集是否含该文件` 注释零命中；`changed: None` 初始化零命中；`FileTestReport.file` 注释为「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」；`fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)` 在场；`include_str!("lib.i.rs")` 的 `FileTestReport` 块零 `changed`、`file` 注释「执行根相对 POSIX 路径（归一不中时保留报告原样）。」 | 既有 `report_view冻结面与死代码清理` 随基改（D-5 解冻：旧「工作区相对」注释断言删、改新口径；`changed` 注释断言删） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（报告树 fixture） | 零 mock：`tempfile::TempDir` 真实写盘报告树（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json`），经公开入口 `read_change_test_report` 读取；零 spawn、零 Tauri、零 env 注入 | `read_change_test_report()` 全部回归用例 |
| 无 mock（纯函数） | `normalize_path` / `find_substring_ignore_case` / `merge_files` / `ChangeTestReport::annotate` 为纯数据操作，测试内直接构造输入（路径串、`SourceFileEntry` / `FileMutationEntry` 夹具、owner 闭包），零文件系统、零 IO | 归一 / 并集 / 回填用例 |
| 无 mock（序列化 / 协议反序列化） | 纯构造 + `serde_json::to_value` / `from_value` 断言字段面；协议类型经既有 `#[path = "lib.i.rs"] mod protocol;` 单点引入，零替身 | 11 具名类型回归 / 边界 / 异常行 |
| 无 mock（源码自证） | `include_str!("report_view.rs")` / `include_str!("lib.i.rs")` 读真实文件文本；零 IO 零替身 | 冻结面自证行 |

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/changes/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`commands/changes/mod.rs` 为模块内文件（本次修改），**不另立文件级章节**（登记 `## 间接覆盖`）；其行为用例落既有 sidecar `commands/changes/mod_test.rs`（`commands/changes/mod.rs` 第 47–48 行 `#[cfg(test)] mod mod_test;` 挂载，可直调私有 `get_change_test_report_inner` / `annotate_report`）。

**测试面**：协议文件 `packages/desktop/src-tauri/src/lib.i.rs` 在盘可解析（**实测 79 op / 31 具名类型**），本次零 diff；`design.md`「公共函数 / API」与「类型定义」两表本组零行 ⇒ 一致性核对零-vs-零通过（`design.md` 文中「75 op / 28 具名类型」为上一 change 陈旧计数，见 `## 不可测试项` 6）；测试面取协议 79 op / 31 具名类型（回归口径；`get_change_test_report` 为变更面）+ 行为条件取 `design.md` C2 / D-2 / D-7 + `desktop-test-report-view` delta 的 `#### Scenario:`（active 同样全量并集 / 所有 change 读路径零 git 写副作用 / 归档 change 全量并集可见 / `changed` 字段退役 / 按模块分组 / 架构模型不可读不隐藏文件）+ AC-1 / AC-2 / AC-4。**协议文件是手写真相，未用 grep 源文件导出声明替代**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `packages/desktop/src-tauri/src/lib_test.rs`（入口同级；既有，回归锚） | `all_commands!` 登记面（79 条 / 末项）与壳层出口面回归 + 协议 op 回归锚 |
| `packages/desktop/src-tauri/src/commands/changes/mod_test.rs`（既有 sidecar；改 + 新） | `get_change_test_report()` 全量并集 / 零 git 写副作用 / 非 git 可读 / 归属回填 / 空态异常分流全部行为行 + `get_change_test_report_with()` / `get_change_test_report_inner()` / `annotate_report()` |

#### 待测功能

**契约面（`src/lib.i.rs`，79 op / 31 具名类型 · 回归锚）**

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
- `get_change_test_report()`（协议 op）: 变更测试报告读面（**本次变更面**：所有 change 读路径不调 `change_edit_set`、零 git 写副作用；`changed` 列退役；归属回填保留；签名与返回 DTO 类型名不变）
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
- `notification_channel_authorize()`（协议 op）: 设备码授权（async 网络 IO；`onEvent` 下发验证链接 / 用户码 / 有效期）
- `notification_channel_get()`（协议 op）: 读渠道配置记录（内置凭证状态 / 接收人）
- `notification_channel_save()`（协议 op）: 保存渠道配置（enabled / receiverId / receiverName）
- `notification_channel_test()`（协议 op）: 渠道测试发送（async 网络 IO；失败指引串不含凭证）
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
- `ChannelReceiver`: 协议类型（通知渠道接收人：receiverId / receiverName）
- `CodeStatsReport`: 协议类型（工作区代码统计报告：totals / languages / tree）
- `CodeTotals`: 协议类型（代码总量：files / code / comments / blanks）
- `CreateProgressEvent`: 协议类型（变更创建进度事件：step）
- `DataRoot`: 协议类型（数据根单值：path / source）
- `DeviceAuthEvent`: 协议类型（设备码授权事件：verificationUriComplete / userCode / expiresIn）
- `DirNode`: 协议类型（目录树节点：name / path / 计数 / children）
- `ExecOutputChunk`: 协议类型（增量读出线载荷：text / nextOffset / truncated / encoding）
- `FileNode`: 协议类型（文件叶节点：name / path / code / comments / blanks）
- `FileSlice`: 协议类型（内容切片：content / stat / offset / nextOffset / truncated / encoding）
- `FileStat`: 协议类型（文件 stat：size / modifiedMs / isFile / isDir）
- `FileWatchEvent`: 协议类型（桥接后的前端信号载荷：path）
- `LanguageStats`: 协议类型（单语言统计行：name / files / code / comments / blanks / share）
- `NotificationBridge`: 协议类型（事件轨出口适配器：零字段）
- `NotificationBus`: 协议类型（通知扇出点：零字段）
- `NotificationChannelView`: 协议类型（通知渠道视图：channel / credentialsBuiltin）
- `Probe`: 协议类型（自检探查事实：globalDbOpen / workspaceCount / models / workspacesDirExists / error）
- `RootError`: 协议类型（数据根校验失败：零字段类型；五变体为错误串语义面，非枚举）
- `RootSource`: 协议类型（数据根来源枚举：prod / dev-default / env）
- `Summary`: 协议类型（自检摘要渲染视图）
- `TreeEntry`: 协议类型（树条目信封枚举：dir / file）
- `UpdateDownloadEvent`: 协议类型（下载进度线面枚举：started / progress / finished）
- `UpdateInfo`: 协议类型（版本 brief：version / body）
- `UpdateSession`: 协议类型（更新会话：零字段）
- `WatchRegistry`: 协议类型（watch 订阅注册表：零字段）
- `WorkspaceConfigReport`: 协议类型（工作区配置报告：config / diagnostics）

**本次变更的模块内面（`design.md` C2 / D-2 / D-7 + delta spec + AC-1 / AC-2 / AC-4）**

- `get_change_test_report()`: IPC 命令（协议 op）；本次变更面：所有 change（active / 归档）读路径不调 `change_edit_set`（零 git 写副作用）、`changed` 列退役；归属回填保留；签名与返回 DTO 类型名不变
- `get_change_test_report_with()`: 泛型测试缝（冷开落阻塞池、首 poll 判据；blank root 早退 `Ok(None)`）
- `get_change_test_report_inner()`: 领域组装纯函数（测试缝）：删 `archived` 判据与 `location.source` 消费，统一 `annotate_report(&mut report, root, exec_root)`
- `annotate_report()`: 私有回填装配面：三参（`report`, `root`, `exec_root`）；零 `change_edit_set` 调用；`anchor = exec_root.unwrap_or_else(|| Path::new(root))` + `archi::dto::graph_view(anchor)` + `OwnerIndex` + `report.annotate(|file| …)` 保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `get_change_test_report()` | 正向 | **AC-1 / AC-2 组合链路（跨模块，挂靠本入口）**：active change（worktree 记录）+ 报告 10 个文件（`src/f0.ts`…`src/f9.ts`）+ 真实 git 仓中本 change 编辑集只触及其中 2 个（`src/f0.ts` / `src/f1.ts` 未提交改动） | 返回 `Some(report)`；`plans[0].files.len() == 10`（全量并集，不按编辑集过滤；DTO 无 `changed` 字段——编译期成立）；行键与路径排序不变——原 `测试报告_active只留变更文件的数据面_两行命中八行未命中` 重写为全量口径 | 修改 |
| `get_change_test_report()` | 正向 | **AC-2 零 git 写副作用（active + 归档同口径）**：主仓真实 git 仓（`.git/info/exclude` 为 git init 默认内容）→ 分别读取 active change 与归档 change 的报告 | 两次读取前后 `.git/info/exclude` 字节均逐字相同（零追加 `_stryker-tmp/` / `mutation-stryker-seg-*.conf.json` / `mutation-stryker-seg-*.pin.cjs` / `stryker-incremental.json`）；原 `测试报告_归档读路径零git写副作用且active对照组被追加` 语义反转：active 对照组不再被追加（全量零写） | 修改 |
| `get_change_test_report()` | 异常 | **AC-2 非 git 仓可读**：active change、主仓为普通目录（无 `.git`） | 返回 `Ok(Some(report))`、全量文件行；不再有「编辑集取数失败降级」分支——原 `测试报告_active编辑集取数失败降级为变更缺席且不报错` 重写为「非 git 仓也能读报告」 | 修改 |
| `get_change_test_report()` | 异常 | **AC-2 无基础提交可读**：active change、git 仓无基础提交（无 commit） | 返回 `Ok(Some(report))`、全量文件行；零编辑集取数失败分支（与无 git 仓同口径） | 新增 |
| `get_change_test_report()` | 正向 | **AC-1 归档组合样本回归**：归档 change（`status = Archived`、`worktree` / `exec_root` 空、归档树日期前缀目录 `2026-12-11-<name>`）+ suite root `applications/spreadsheet/core/app` + `source_files` 1579 行 + `mutation-seg-0.json`（329 mutants：Killed 304 / Survived 17 / Timeout 8）+ `mutation.json` | `plans[0].files.len() == 1579`（并集同键不重复）；`perfLog.ts` 行 `file == "applications/spreadsheet/core/app/perfLog.ts"`、`coverage.lines == Some(22.0)`、`mutation_score == Some(94.83)`、`mutation_counts` 304 / 17 / 8 / 329；全行按模型回填 `module`（无 `changed` 断言）——原 `测试报告_归档组合样本_并集1579行且突变分可见且changed整列缺席` 去 changed 断言 | 修改 |
| `get_change_test_report()` | 修改 | 归档 change 按 id 寻址命中（既有 `测试报告_归档目录按id寻址命中` 随基改：去 `changed.is_none()` 断言，保留全量三行 `src/a.ts` / `src/b.ts` / `src/c.ts` 并集断言） | `plans[0].files` 三行并集；无 `changed` 断言 | 修改 |
| `get_change_test_report()` | 回归 | 执行根记录按 id 寻址命中（既有 `测试报告_执行根记录按id寻址命中` 原样复跑） | `report.conclusion == Some("pass")`、`plans.len() == 1`、`files[0].file` 含 `crates/core/src/x.rs`，逐字一致 | 回归 |
| `get_change_test_report()` | 边界 | 归档双信号之一：存量归档行 `status = Archived` 但 worktree 树仍在 | 命中并返回全量行；读取前后 exclude 字节不变（原 `测试报告_状态已归档但worktree树仍在时仍短路` 语义并入「所有 change 零编辑集」口径） | 修改 |
| `get_change_test_report()` | 边界 | 归档双信号之二：`status = Active` 仅归档树日期前缀目录命中 | 命中并返回全量行；读取前后 exclude 字节不变（原 `测试报告_仅归档树定位时仍短路` 语义并入「所有 change 零编辑集」口径） | 修改 |
| `get_change_test_report()` | 正向 | 归档反证：主仓存在与报告文件同名的未提交改动 `src/a.ts` | 报告行 `src/a.ts` 仍呈现（全量并集），读取零 exclude 写入——原 `测试报告_归档短路反证_主仓未提交改动不进编辑集` 改断言（去 changed） | 修改 |
| `get_change_test_report()` | 正向 | **AC-4 归属回填（归档）**：归档 change + 主仓模型把 `src/` 归到 `App` | 文件行 `module == Some("App")`（`anchor = exec_root.unwrap_or(root)` 回落主仓根）——原 `测试报告_归档短路下归属回填照常` 去 changed 断言 | 修改 |
| `get_change_test_report()` | 正向 | **AC-4 归属回填（active 子目录执行根）**：`seed_exec_root_change`（`exec_root = <host>/packages/desktop`）+ exec 根内模型把 `src/` 归到 `App.Desktop` + 报告覆盖绝对路径 `<exec_root>/src/a.ts` | 行键归一为执行根相对 `src/a.ts`；`module == Some("App.Desktop")`（按 `exec_root` 读模型，不按 `root`）；原 `测试报告_active子目录执行根_编辑集与报告键逐字相等` 重写为「执行根锚 + 路径归一 + 归属回填」 | 修改 |
| `get_change_test_report()` | 回归 | 按模块分组回填面（两元素 `App` / `Web` + 无主文件 `misc/x.txt`） | `src/a.ts → Some("App")`、`web/b.tsx → Some("Web")`、`misc/x.txt → None`；`files.len() == 3` 不丢行（既有 `测试报告_按模块分组回填面_两元素各归其FQN且无主文件为None` 原样复跑） | 回归 |
| `get_change_test_report()` | 边界 | **AC-4 模型不可读**：工作区无 `.dev-team/architecture/models/` | `module` 全 `None`，文件行全量保留（不隐藏文件） | 新增 |
| `get_change_test_report()` | 边界 | **AC-4 模型诊断非空**：模型含非法 `kind`（`diagnostics` 非空） | `module` 全 `None`，文件行全量保留（不隐藏文件） | 新增 |
| `get_change_test_report()` | 回归 | 空态：无 `summary.json`（既有 `测试报告_空态与异常分流` 原样复跑） | `Ok(None)`，不报错 | 回归 |
| `get_change_test_report()` | 回归 | 未知 id（既有 `测试报告_空态与异常分流` 原样复跑） | `Ok(None)` | 回归 |
| `get_change_test_report()` | 回归 | blank root（既有 `测试报告_空态与异常分流` 原样复跑） | `Ok(None)` | 回归 |
| `get_change_test_report()` | 异常 | `summary.json` 非法（既有 `测试报告_空态与异常分流` 原样复跑） | 返回 `Err` | 回归 |
| `get_change_test_report()` | 回归 | 签名与返回 DTO 零变化（AC-3 / AC-6）：`(app, root, id) -> Result<Option<ChangeTestReport>, String>`；`ChangeTestReport` 其余字段面（`generatedAt` / `conclusion` / `durationSeconds` / `tests` / `plans`）不变 | 调用面与出参字段形状逐字不变（既有 `测试报告_执行根记录按id寻址命中` 复跑 + 序列化字段面对拍） | 回归 |
| `get_change_test_report_with()` | 回归 | 首 poll 为 `Pending`（既有 `冷开命令首次poll为pending` 原样复跑） | 逐字一致 | 回归 |
| `get_change_test_report_inner()` | 回归 | `locate_change` 未命中：未知 id（既有断言复跑） | `Ok(None)` | 回归 |
| `get_change_test_report_inner()` | 回归 | `locate_change` 未命中：目录缺失（既有断言复跑） | `Ok(None)` | 回归 |
| `get_change_test_report_inner()` | 回归 | blank root（既有断言复跑） | `Ok(None)` | 回归 |
| `get_change_test_report_inner()` | 异常 | 开库失败（既有断言复跑） | `Ok(None)`（不 panic） | 回归 |
| `annotate_report()` | 修改 | 私有装配面：三参签名 `annotate_report(&mut report, root, exec_root)`（去 `archived`）；active 态调用 | 零 `change_edit_set` 调用（exclude 字节不变）；归属经 `archi::dto::graph_view(anchor)` + `OwnerIndex` 回填照常（`module = Some("App")`）——原 `annotate_report_归档短路零编辑集副作用且active分支原样` 语义反转（active 分支不再追加 exclude、不再有 changed 入参） | 修改 |
| `annotate_report()` | 修改 | 同一 fixture 以 archived 态调用（`exec_root = None`，回落主仓根锚） | 零 `change_edit_set` 调用（exclude 字节不变）；归属回填照常（`module = Some("App")`） | 修改 |
| `annotate_report()` | 异常 | 模型不可读（`graph_view` 返回 `Err`） | `OwnerIndex` 空 → 全 `module = None`；不 panic、不报错（`unwrap_or_default` 分支保留） | 回归 |
| `annotate_report()` | 异常 | 模型诊断非空（`diagnostics` 非空） | `OwnerIndex` 空 → 全 `module = None`；不 panic、不报错 | 回归 |
| `export_bindings()` | 回归 | 既有 `packages/desktop/src-tauri/src/bindings/mod_test.rs` 类型名清单与 `FileTestReport` 在册（名仍在，无字段断言）；重导幂等 | 既有断言原样复跑、零改动 | 回归 |
| `change_flow_start()` | 边界 | `auto_next_phase` bool 两态：`true`（自动进下一相位）与 `false`（停在停等点） | 两态各自按既有语义收口（本变更零改动）；blank root / 非法 id 显式 `Err` | 回归 |
| `change_flow_confirm()` | 边界 | `proceed` × `sync_specs` bool 两态四组合：`(true, true)` / `(true, false)` / `(false, true)` / `(false, false)` | 四组合各自按既有语义收口（`proceed = false` 中止；`syncSpecs` 仅归档前停等点参与）；blank root / id 显式 `Err` | 回归 |
| `delete_change()` | 边界 | `clean_worktree` bool 两态：`true`（清 worktree 目录 + 分支）与 `false`（仅删主仓产物 + 级联删库记录） | 两态各自按既有语义执行；运行中拒绝且零副作用 | 回归 |
| `notification_channel_save()` | 边界 | `enabled` bool 两态：`true`（须有接收人，空白 `receiver_id` 显式 `Err`）与 `false`（关闭，接收人可空）；`receiver_name: Option<&str>` 两态：`None` 与 `Some("张三")` | 两态各自落库并返回落库记录；`None` 出线 null | 回归 |
| `save_agent_provider()` | 边界 | `id: Option<i64>` 两态：`None`（新建）与 `Some(id)`（整行更新）；`tuning` 内 `context_length` / `max_tokens` 为 `None` | 新建 / 更新两态按既有语义；`None` 调参不出 0 / 缺省字面 | 回归 |
| `save_agent_instance()` | 边界 | `id: Option<i64>` 与 `provider_id: Option<i64>` 各 `None` / `Some` 两态 | 新建 / 更新与缺省 / 引用两态按既有语义；悬空引用由 store 校验 `Err` | 回归 |
| `agent_start()` | 边界 | Option 入参两态：全 `None`（`session_id` / `source` / `source_ref` / `agent` / `cwd` 全缺省）与全 `Some`（续轮 + 归属词 + agent + cwd） | 两态各自按既有语义（`None` 新会话；`Some` 续轮）；`cwd` 目录缺失显式 `Err` | 回归 |
| `agent_sessions()` | 边界 | `source` / `source_ref` 各 `None`（不过滤）与 `Some`（过滤）两态；`offset` / `limit` 边界 `0` / `-1` / `i64::MAX` | 两态过滤语义与既有行为一致；分页边界按既有语义 | 回归 |
| `create_explore_record()` | 边界 | `name: Option<&str>` 两态：`None`（占位建档 `draft-*`）与 `Some("kebab-name")`（导入绑定） | 两态各自落库；blank root → `Err` | 回归 |
| `read_file()` | 边界 | `offset: Option<i64>` / `limit: Option<i64>` 的 `None`（缺省）与 `Some(0)` / `Some(-1)` / `Some(i64::MAX)`；`Ok(None)` 路径不存在 | 缺省全量；`Ok(None)` 只表示路径不存在；其余按既有语义 | 回归 |
| `get_default_agent_instance()` | 边界 | 返回 `Option<i64>` 的 `None` 态（blank root / 未设置 / 库文件尚未创建）与 `Some(id)` 态 | `None` 不建库文件；`Some` 返回当前 workspace 默认 id | 回归 |
| `archi_change_summary()` | 边界 | 返回 `Option<Value>` 的 `None` 态（无改动 / 无可比基线）与 `Some(diff)` 态 | 两态按既有语义 | 回归 |
| `get_change_detail()` | 边界 | 返回 `Option<ChangeDetailUnified>` 的 `None` 态（未知 id / blank root / 开库失败）与 `Some` 态（`activeRun` 在飞 / 终态 `null`） | 两态按既有语义 | 回归 |
| `read_artifact()` | 边界 | 返回 `Option<Value>` 的 `None` 态（kind 未注册 / source 非法 / 未建档 / 解析失败 / blank root）与 `Some` 态 | 两态按既有语义 | 回归 |
| `exec_output_path()` | 边界 | 返回 `Option<String>` 的 `None` 态（blank root / 开库失败 / 非法或未知 `execId`）与 `Some(path)` 态 | 两态按既有语义 | 回归 |
| `read_exec_command()` | 边界 | 返回 `Option<String>` 的 `None` 态（老记录无 sidecar）与 `Some(cmd)` 态 | `None` 为降级非错误 | 回归 |
| `read_exec_output_delta()` | 边界 | 返回 `Option<ExecOutputChunk>` 的 `None` 态（miss）与 `Some { text: "", nextOffset: 0 }`（运行中零字节）；`from_offset` 边界 `0` / `-1` / `i64::MAX` | `None` 与零字节 `Some` 可分辨；`from_offset = 0` 即全量 | 回归 |
| `explore_doc_path()` | 边界 | 返回 `Option<String>` 的 `None` 态（非法 stem）与 `Some(path)` 态 | 零 IO；两态按既有语义 | 回归 |
| `session_detail()` | 边界 | 返回 `Option<Value>` 的 `None` 态（blank root）与 `Some(detail)` 态；查无此 id 显式 `Err` | 两态按既有语义 | 回归 |
| `update_check()` | 边界 | 返回 `Option<UpdateInfo>` 的 `None` 态（无更新）与 `Some(UpdateInfo)` 态 | 两态按既有语义 | 回归 |
| `notification_mark_read()` | 边界 | `ids: &[String]` 三态：`[]`（空）/ 单元素 / 多元素（含不存在 id） | 空列表不改变未读数；单 / 多元素逐条置已读并返回剩余未读数 | 回归 |
| `list_agent_providers()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（主键 id 升序） | 三态按既有语义 | 回归 |
| `list_agent_instances()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态 | 三态按既有语义 | 回归 |
| `agent_session_transcript()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（blank root → 空） | 三态按既有语义 | 回归 |
| `session_tool_surface()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（blank root → 空） | 三态按既有语义 | 回归 |
| `scan_explores()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（blank root → 空） | 三态按既有语义 | 回归 |
| `list_explore_records()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态 | 三态按既有语义 | 回归 |
| `list_workspaces()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（canonical root 自然序） | 三态按既有语义 | 回归 |
| `db_models()` | 边界 | 返回 `Vec<Value>` 空 / 单 / 多三态（计数 0 也列出） | 三态按既有语义 | 回归 |
| `db_records()` | 边界 | `offset` / `limit` 边界：`0` / `-1` / `i64::MAX` | 分页语义不变 | 回归 |
| `agent_session_watch()` | 边界 | `since_seq` 边界：`0` / `-1` / `i64::MAX` | 按既有语义 | 回归 |
| `list_change_chat_sessions()` | 边界 | `offset` / `limit` 边界：`0` / `-1` / `i64::MAX` | 按既有语义 | 回归 |
| `list_archi_chat_sessions()` | 边界 | `offset` / `limit` 边界：`0` / `-1` / `i64::MAX` | 按既有语义 | 回归 |
| `list_config_chat_sessions()` | 边界 | `offset` / `limit` 边界：`0` / `-1` / `i64::MAX` | 按既有语义 | 回归 |
| `notification_list()` | 边界 | `offset` / `limit` 边界：`0` / `-1` / `i64::MAX` | 按既有语义 | 回归 |
| `code_stats()` | 边界 | `depth` 边界：`0` / `-1` / `i64::MAX`（不影响汇总面与语言面） | 按既有语义 | 回归 |
| `watch_unsubscribe()` | 边界 | `subscription_id` 边界：`0` / `-1` / `i64::MAX`（miss 幂等 `false`） | 按既有语义 | 回归 |
| `delete_agent_provider()` | 边界 | `id` 边界：`0` / `-1` / `i64::MAX`（miss 幂等 `false`） | 按既有语义 | 回归 |
| `delete_agent_instance()` | 边界 | `id` 边界：`0` / `-1` / `i64::MAX`（miss 幂等 `false`） | 按既有语义 | 回归 |
| `set_default_agent_instance()` | 边界 | `id` 边界：`0` / `-1` / `i64::MAX`（不存在实例校验先行） | 按既有语义 | 回归 |
| `add_workspace()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_answer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_interrupt()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_queue_prompt()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_session_transcript()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_session_watch()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_start()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_steer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `agent_stop()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_api_check()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_api_format()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_change_summary()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_drift()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_file_tree()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_graph()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archi_module()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `archive_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `change_flow_answer()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `change_flow_confirm()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `change_flow_start()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `change_flow_stop()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `change_flow_watch()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `code_stats()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `create_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `create_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `db_models()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `db_records()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `delete_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `delete_agent_provider()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `delete_change()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `delete_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `ensure_explore_session()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `exec_output_path()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `explore_doc_path()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `get_change_detail()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `get_default_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_agent_instances()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_agent_providers()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_archi_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_change_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_changes()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_config_chat_sessions()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_explore_records()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_model_catalog()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `list_workspaces()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_channel_authorize()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_channel_get()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_channel_save()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_channel_test()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_list()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_mark_all_read()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_mark_read()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `notification_subscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `promote_explore()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `read_artifact()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `read_exec_command()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `read_exec_output_delta()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `read_file()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `remove_workspace()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `rename_explore_record()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `save_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `save_agent_provider()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `scan_explores()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `session_detail()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `session_tool_surface()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `set_default_agent_instance()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `update_check()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `update_download()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `update_explore_title()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `update_explore_workflow_type()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `update_install()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `watch_subscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `watch_unsubscribe()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `workspace_config()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `workspace_config_apply()` | 回归 | 既有行为不变（本变更零改动；既有断言原样复跑） | 回归 | 回归 |
| `ActiveRunView` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `AgentProviderTuning` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `AppEnvironment` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `ArchiArtifactWriter` | 回归 | 协议类型形状（零字段）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `ChangeDetailUnified` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `ChannelReceiver` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `CodeStatsReport` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `CodeTotals` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `CreateProgressEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `DataRoot` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `DeviceAuthEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `DirNode` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `ExecOutputChunk` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `FileNode` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `FileSlice` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `FileStat` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `FileWatchEvent` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `LanguageStats` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `NotificationBridge` | 回归 | 协议类型形状（零字段）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `NotificationBus` | 回归 | 协议类型形状（零字段）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `NotificationChannelView` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `Probe` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `RootError` | 回归 | 协议类型形状（零字段类型；五变体为错误串语义面，非枚举）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `RootSource` | 回归 | 协议类型形状 / 枚举值域逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `Summary` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `TreeEntry` | 回归 | 协议类型形状 / 枚举值域逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `UpdateDownloadEvent` | 回归 | 协议类型形状 / 枚举值域逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `UpdateInfo` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `UpdateSession` | 回归 | 协议类型形状（零字段）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `WatchRegistry` | 回归 | 协议类型形状（零字段）逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `WorkspaceConfigReport` | 回归 | 协议类型形状 / 序列化字段面逐字不变（既有断言原样复跑） | 回归 | 回归 |
| `RootSource` | 正向 | 枚举值 `RootSource::Prod` 序列化 | 出线 `"prod"`（线值一对一） | 回归 |
| `RootSource` | 边界 | 枚举值 `RootSource::DevDefault` 序列化 | 出线 `"dev-default"` | 回归 |
| `RootSource` | 边界 | 枚举值 `RootSource::Env` 序列化 | 出线 `"env"` | 回归 |
| `RootSource` | 异常 | 非法枚举值反序列化（`"unknown"`） | 返回 `Err`（N+1 非法值面） | 回归 |
| `TreeEntry` | 正向 | 枚举值 `TreeEntry::Dir` 序列化 | 出线 `"dir"`（`rename_all = "lowercase"`） | 回归 |
| `TreeEntry` | 边界 | 枚举值 `TreeEntry::File` 序列化 | 出线 `"file"` | 回归 |
| `TreeEntry` | 异常 | 非法枚举值反序列化（`"symlink"`） | 返回 `Err`（N+1 非法值面） | 回归 |
| `UpdateDownloadEvent` | 正向 | 枚举值 `UpdateDownloadEvent::Started` 序列化 | 出线 `"started"` | 回归 |
| `UpdateDownloadEvent` | 边界 | 枚举值 `UpdateDownloadEvent::Progress` 序列化 | 出线 `"progress"` | 回归 |
| `UpdateDownloadEvent` | 边界 | 枚举值 `UpdateDownloadEvent::Finished` 序列化 | 出线 `"finished"` | 回归 |
| `UpdateDownloadEvent` | 异常 | 非法枚举值反序列化（`"cancelled"`） | 返回 `Err`（N+1 非法值面） | 回归 |
| `CreateProgressEvent` | 边界 | `step` str 边界：空串 `""` / 超长（>1000 字符）/ 特殊字符（`\n`、`\0`、emoji）；缺 `step` 必填字段反序列化 | 序列化原样出线；缺必填返回 `Err` | 回归 |
| `AgentProviderTuning` | 边界 | `web_search` bool 两态：`true` / `false` + 缺省未传（缺 `web_search` 反序列化）；`context_length` / `max_tokens` Option 的 `None` ↔ `null` 与 `Some(0)` / `Some(-1)` / `Some(i64::MAX)`；`efforts` 任意 JSON | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `ActiveRunView` | 边界 | `nodes` / `edges` Vec 空 / 单 / 多三态；`phase` / `attempt` Option 的 `None` ↔ `null` 与 `Some` 态（`attempt` 取 `0` / `-1` / `i64::MAX`）；`status` / `ask` / `archive` 任意 JSON | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `ChangeDetailUnified` | 边界 | `active_run` Option 的 `None` ↔ `null`（终态除名）与 `Some(ActiveRunView)` 态；`detail` 任意 JSON | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `ExecOutputChunk` | 边界 | `text` str 边界（空串 / 超长 / 特殊字符）；`next_offset` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `WorkspaceConfigReport` | 边界 | `diagnostics` Vec 空（合法无诊断）/ 单 / 多三态；`config` 任意 JSON | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `AppEnvironment` | 边界 | `mode` / `data_root` / `source` str 边界（空串 / 超长 / 特殊字符） | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `FileStat` | 边界 | `is_file` / `is_dir` bool 两态（`(true, false)` / `(false, true)` / `(false, false)` 组合）+ 缺省未传（缺 `is_file` 反序列化）；`modified_ms` Option 的 `None` ↔ `null` 与 `Some(i64)`；`size` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `FileSlice` | 边界 | `truncated` bool 两态（`true` / `false`）+ 缺省未传；`content` / `encoding` str 边界（空串 / 超长 / 特殊字符）；`offset` / `next_offset` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `CodeStatsReport` | 边界 | `languages` / `tree` Vec 空（空 report）/ 单 / 多三态 | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `CodeTotals` | 边界 | `files` / `code` / `comments` / `blanks` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `LanguageStats` | 边界 | `share` f64 边界 `0.0` / `-0.0` / `100.0` / `NaN` / `±Infinity`（非 Option，非有限值经 serde_json 出线为 `null` 不 panic）；`name` str 边界；`files` / `code` / `comments` / `blanks` i64 边界 `0` / `-1` / `i64::MAX` | 有限值逐位出线；边界不 panic；缺必填返回 `Err` | 回归 |
| `DirNode` | 边界 | `children` Vec 空 / 单 / 多三态（目录先于文件）；`name` / `path` str 边界；`files` / `code` / `comments` / `blanks` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `FileNode` | 边界 | `name` / `path` str 边界；`code` / `comments` / `blanks` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `UpdateInfo` | 边界 | `version` str 边界；`body` Option 的 `None` ↔ `null` 与 `Some(String)` 态 | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `FileWatchEvent` | 边界 | `path` str 边界（空串 / 超长 / 特殊字符） | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `DataRoot` | 边界 | `path` str 边界；`source` 为 `RootSource` 三值（枚举行已覆盖） | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `Probe` | 边界 | `global_db_open` / `workspaces_dir_exists` bool 两态 + 缺省未传；`workspace_count` / `error` Option 的 `None` ↔ `null` 与 `Some` 态（`workspace_count` 取 `0` / `-1` / `i64::MAX`）；`models` Option<Vec<String>> 的 `None` ↔ `null` 与 `Some([])` / `Some(["m"])` / `Some(["m1", "m2"])` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `Summary` | 边界 | `global_db_open` / `workspaces_dir_exists` bool 两态 + 缺省未传；`workspace_count` / `error` Option 的 `None` ↔ `null` 与 `Some` 态；`models` Option<Vec<String>> 的 `None` 与 `Some([])` / 单 / 多；其余 str 字段边界（空串 / 超长 / 特殊字符） | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `ChannelReceiver` | 边界 | `receiver_id` str 边界；`receiver_name` Option 的 `None` ↔ `null` 与 `Some("张三")` 态 | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `DeviceAuthEvent` | 边界 | `verification_uri_complete` / `user_code` str 边界；`expires_in` i64 边界 `0` / `-1` / `i64::MAX` | 字段面逐字对拍；缺必填返回 `Err` | 回归 |
| `NotificationChannelView` | 边界 | `credentials_builtin` bool 两态 + 缺省未传；`channel` 任意 JSON | 字段面逐字对拍；缺必填返回 `Err` | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实组合） | 零替身：`tauri::test::mock_app()` 托管真实 `WorkspaceStores`（`WorkspaceStores::open(tempdir)`）；change 目录与报告树（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json`）真实写盘于 tempdir；`Env::as_git_repo()` 建真实 git 仓（`git init` + 提交）；`archi::dto::graph_view` 读临时目录内真实模型文件；不 mock `vcs_runtime::ProcessArchiveVcs`（AC-2 的「不调 `change_edit_set`」以主仓 `.git/info/exclude` 字节不变为可观察断言，而非替身计数） | `get_change_test_report()` 全部行为用例 |
| 进程边界（git 子进程，不 mock） | 真实 git 可执行文件（测试环境 PATH 可达，与产品硬依赖同口径）；零写副作用以「读取前后 exclude 字节逐字相同」为主断言（active 与归档两态均断言） | 零 git 写副作用 / 非 git 仓可读 / 归属回填用例 |
| 文件系统 | 真实 `tempfile::TempDir`（`Env` RAII 自动清理）；不 mock fs | 全部用例 |
| 无 mock（源码自证 + 回归锚） | `include_str!("lib.rs")` / `all_commands!` 宏展开清单等编译锚与源码自证，零 IO 零替身；协议 op / 类型回归锚为既有公开面断言 | `lib_test.rs` 回归行与 79 op / 31 类型回归行 |

### Desktop.Views.Changes.Report -> packages/desktop/src/views/changes/report/change-test-report-panel.test.tsx / packages/desktop/src/views/changes/change-detail-view.test.tsx

**粒度判定**：入口已声明（`packages/desktop/src/views/changes/report/change-test-report-panel.tsx`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`change-test-report-panel.tsx` 即模块入口（本次修改，用例直指其模块内函数与组件）；`use-change-test-report.ts` 零改动（AC-6）不登记。入口同级测试文件按落点规则派生为 `change-test-report-panel.test.tsx`（新增，承载面板行为用例）；既有 `change-detail-view.test.tsx` 的测试页签用例随基改（`design.md` Q-1 / 既有测试期望随基改；测试文件在模型 exclude 清单，物理位于禁止修改模块覆盖目录但由测试相位承接）同列本章右侧。

**测试面**：无有效契约（`api = "none"`，前端模块无协议文件）；`design.md`「公共函数 / API」表本组零行（`ChangeTestReportPanel` / `ChangeTestReportPanelProps` 导出面不变，改动全在模块内私有函数与组件）⇒ 按过程 4b **空章节框架**（`#### 待测功能` 留 HTML 注释，不虚构条目、不 grep 源文件导出声明）；行为用例条件取 `design.md` C3 / D-3 / 修改文件表 + `desktop-test-report-view` delta 的 `#### Scenario:`（active change 同样全量并集 / 报告零文件空态 / 筛选无命中空态 / 按模块分组 / 架构模型不可读不隐藏文件）+ AC-1 / AC-4 / AC-5。本模块无契约面（proposal 验收标准未要求本模块接口协议）。

#### 待测功能

<!-- 该模块无有效契约（api = "none"，前端模块无协议文件）且 design.md 未声明公共 API 变更（ChangeTestReportPanel / ChangeTestReportPanelProps 导出面不变，改动全在模块内私有函数与组件）；按过程 4b 仅留章节框架。行为用例条件取 design.md C3 / 修改文件表与 desktop-test-report-view delta 的 Scenario（见下表）。 -->

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `ChangeTestReportPanel` | 正向 | **AC-1 全量并集**：fixture 一 rust suite 两文件（`crates/core/src/x.rs` 覆盖 96.8 / 突变 50；`crates/core/src/y.rs` 覆盖 null / 突变 100）——DTO 无 `changed` 字段；切换测试页签取数一次 | 渲染 2 行 `test-report-file-row`（全量，不过滤）；`x.rs` 行含 `96.80%` / `50.00%`；suite 卡 `data-plan-id="rust"`、`覆盖 达标` / `突变 达标` 徽章在位；`get_change_test_report` 调用恰 1 次——原 `应在切换页签时取数一次并渲染 suite 汇总与逐文件行` 改断言（原断言 1 行） | 修改 |
| `ChangeTestReportPanel` | 正向 | **AC-1 无旧提示 / 旧后缀**：任意有文件行报告（全量展示态） | 零 `test-report-unknown-change` 提示块；toolbar 文案不含「· 仅本次变更」；原 `变更范围不可知时显示全量文件并给出提示` 改「恒全量零提示」（2 行全量、无提示） | 修改 |
| `ChangeTestReportPanel` | 正向 | **AC-4 模块分组**：文件分属 `Backend.Core.Checks` 与 `Desktop.Views.Changes.Report` + 一个 `module: null` 无主文件 | 模块组头 `test-report-module-row` 按 FQN 字典序（`Backend.Core.Checks` → `Desktop.Views.Changes.Report`）+ 末组「（未归属模块）」（`data-module=""`）；文件行各自归组、无丢行 | 新增 |
| `ChangeTestReportPanel` | 边界 | **AC-4 模型不可读**：所有文件 `module: null` | 全部文件行落「（未归属模块）」组照常呈现，文件不隐藏 | 新增 |
| `ChangeTestReportPanel` | 正向 | 路径子串过滤：输入 `x.rs` → 1 行；输入 `X.RS`（大小写不敏感）与 ` x.rs `（前后空白 trim）同命中（`query.trim().toLowerCase()`） | 过滤后行数与命中行正确——既有 `应按路径过滤并在无命中时隐藏 suite` 保留并扩边界 | 回归 |
| `ChangeTestReportPanel` | 正向 | 「仅有突变结果」勾选：滤掉 `mutationCounts === null` 的行；与路径子串叠加（AND，两项均满足才留） | 行集正确——既有 `「仅有突变结果」应滤掉无突变计数的文件` 原样复跑并扩叠加边界 | 回归 |
| `ChangeTestReportPanel` | 边界 | **AC-5 空态（无筛选）**：报告读取成功但所有 suite 无文件行且无 suite 错误；query 为空且未勾选「仅有突变结果」 | 呈「报告中没有任何文件。」（`data-testid="test-report-no-files"`）；不渲染 `test-report-plan`（零空 suite 卡）；旧 testid `test-report-no-changed` 与旧文案「本次变更未触及报告中的任何文件。」零命中——原 `本次变更未触及报告文件时应呈空态而非空卡` 改「报告零文件 → 空态」 | 修改 |
| `ChangeTestReportPanel` | 边界 | **AC-5 空态（有筛选 · 路径）**：报告有文件但路径过滤 `nothing-matches` 无命中 | 呈「没有符合筛选条件的文件。」（`test-report-no-files`）；`test-report-plan` 零在场 | 新增 |
| `ChangeTestReportPanel` | 边界 | **AC-5 空态（有筛选 · 仅突变）**：所有行 `mutationCounts === null` 且勾选「仅有突变结果」 | 呈「没有符合筛选条件的文件。」（`test-report-no-files`）；`test-report-plan` 零在场 | 新增 |
| `ChangeTestReportPanel` | 边界 | **AC-5 判据空白 query**：报告零文件 + query 为纯空白 `'   '` + 未勾选「仅有突变结果」 | 判据 `query.trim() !== '' \|\| mutationOnly` 为假 ⇒ 「报告中没有任何文件。」（不是「没有符合筛选条件的文件。」） | 新增 |
| `ChangeTestReportPanel` | 边界 | 有筛选且某 suite 带 `error` 无文件行：路径过滤不命中任何文件但该 suite `error !== null` | 该 suite 卡仍渲染（`files.length > 0 \|\| plan.error !== null`），`test-report-plan-error` 在场，不落整片空态 | 新增 |
| `ChangeTestReportPanel` | 边界 | 大列表：构造 500 行文件（跨两模块组） | 全量渲染 500 行不截断（`getAllByTestId('test-report-file-row')` 长度 500） | 边界 |
| `ChangeTestReportPanel` | 回归 | 按需挂载 / 重取键：三页签（流程 / 架构 / 测试）；测试页签缺省不取数（`get_change_test_report` 零调用）；切换页签取数一次（既有 `应呈现三页签（流程 / 架构 / 测试），测试页签缺省不取数` 原样复跑） | 逐字一致 | 回归 |
| `ChangeTestReportPanel` | 回归 | 无报告空态 / 命令 reject 错误态 / 切回流程页签清错误（既有 `无报告时呈空态文案；命令 reject 时呈错误态且可切回流程` 原样复跑） | 逐字一致 | 回归 |
| `ChangeTestReportPanel` | 回归 | 无突变报告 suite 提示（既有 `无突变报告的 suite 应显式提示而非静默` 原样复跑） | 逐字一致 | 回归 |
| `ChangeTestReportPanel` | 回归 | 行内容渲染：覆盖率三维（`null` → `—`）、突变得分两位、突变计数 `k / s / t` 格式（`mutationCounts === null` → `—`）、`coverage` 缺席行 | 既有行渲染断言原样成立 | 回归 |
| `ChangeTestReportPanel` | 修改 | **DTO 形状随动（编译期）**：`change-detail-view.test.tsx` 的 `testReportFixture` 删 `changed: true` / `changed: false` 两行与 `file.changed = null/false` 赋值（`FileTestReport` 已无 `changed` 键） | `tsc` 编译通过（生成物重导后类型无 `changed`）；fixture 与断言均为新口径 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 进程边界（IPC 取数命令） | `vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock, Channel: ChannelMock }))`（沿用既有 `change-detail-view.test.tsx` 装置）；按命令名 `get_change_test_report` 返回 fixture / `null` / reject 串 | 全部面板行为用例（取数 / 空态 / 错误态 / 重取键） |
| 无 mock（组件内部真实组合） | `ChangeTestReportPanel` / `ReportBody` / `ReportToolbar` / `PlanCard` / `ModuleTable` / `useChangeTestReport` 真实组合；`Desktop.Components.Ui` 原语真实渲染（`@testing-library/react`）；不 mock 内部模块 | 全部分组 / 筛选 / 空态用例 |
| 无 mock（视图挂载边界） | `change-detail-view.test.tsx` 沿用既有 `renderDetail`（MemoryRouter + mock IPC）；`ChangeDetailView` 真实渲染 | 页签挂载 / 按需取数 / 重取键回归行 |

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 的 `entry = "none"`（显式无入口，`resolvedEntry.absence = disabled`）⇒ **文件级降级、零模块级章节**；`api = "none"`（显式无接口面）⇒ 无有效契约；测试面取 `design.md` 修改文件表本行（C4 重导 `bindings.ts`）+ 文件公开导出（`FileTestReport` 类型）+ AC-3。`packages/desktop/src/lib/ipc.test.ts` 归属 `Desktop`（不在 `### 涉及模块` 内，`ipc.ts` 零改动）——它是本生成物的既有观察面测试文件（`generatedSource` / `declarationBlockOf` 读真实生成物文本），列于本两章右侧，不另立 `Desktop` 源文件章节（见 `## 不可测试项` 10）。

#### 待测功能

- `FileTestReport`（TS 类型）：五字段 `file` / `coverage` / `mutationScore` / `mutationCounts` / `module`；`changed: boolean | null` 行与 JSDoc 注释消失；`file` 字段 JSDoc 注释更新为「执行根相对 POSIX 路径（归一失败时保留工具报告原样）」
- `getChangeTestReport` 包装签名（`(root: string, id: string) => __TAURI_INVOKE<ChangeTestReport | null>`）与其余类型零 diff（不手改，`bindings:export` 重导）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `FileTestReport` 类型块 | 正向 | 读 `bindings.ts` 的 `declarationBlockOf('export type FileTestReport = {', '\n};')` | 顶层字段恰五（`file` / `coverage` / `mutationScore` / `mutationCounts` / `module`，按声明序，`file` 首字段）；`changed` 行零命中；`file` 注释含「执行根相对 POSIX 路径」与「归一失败时保留工具报告原样」 | 修改 |
| `FileTestReport` 类型块 | 异常 | 旧口径零命中：`changed:` 键行 | 零命中（词边界判据，不误伤同前缀其他类型） | 修改 |
| `FileTestReport` 类型块 | 异常 | 旧口径零命中：旧注释「工作区相对 POSIX 路径」 | 零命中（词边界判据） | 修改 |
| `FileTestReport` 类型块 | 异常 | 旧口径零命中：旧 JSDoc「本 change 编辑集是否含该文件」 | 零命中（词边界判据） | 修改 |
| `FileTestReport` 类型块 | 边界 | 字段类型面：`file: string`、`coverage: FileCoverageView \| null`、`mutationScore: number \| null`、`mutationCounts: MutationCountsView \| null`、`module: string \| null` | 五字段类型逐字对位；`strictObject` 语义由 zod 面（下一章）承接 | 新增 |
| `getChangeTestReport` 包装 | 回归 | 签名与返回类型逐字不变（`root: string, id: string` → `ChangeTestReport \| null`）；`ChangeTestReport` / `PlanTestReport` 等其余类型零 diff（既有生成物对拍断言原样复跑） | 逐字一致 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯文本观察面） | `generatedSource('src/types/generated/bindings.ts')` + `declarationBlockOf` 读真实文件文本；零 mock、零手改生成物 | 全部 describe |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc.test.ts

**粒度判定**：同一 `Desktop.GeneratedBindings` 文件级降级（`entry = "none"`、`api = "none"`）；左侧写源文件路径；右侧 `packages/desktop/src/lib/ipc.test.ts`（既有生成物观察面）。`bindings.zod.check.ts` 零改动（手写桩，判据是能编译，见 `## 不可测试项` 9）。

#### 待测功能

- `FileTestReportSchema`（zod `strictObject`）：五 getter（`file` / `coverage` / `mutationScore` / `mutationCounts` / `module`），`get changed() { return z.boolean().nullable(); }` 行消失
- 生成物双面同源：`bindings.ts` 类型字段集 == `bindings.zod.ts` getter 集（五键同序）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 预期 | 迭代类型 |
|---|---|---|---|---|
| `FileTestReportSchema` | 正向 | 读 `bindings.zod.ts` 的 `FileTestReportSchema` 块（`z.strictObject({` 起） | getter 恰五（`file` / `coverage` / `mutationScore` / `mutationCounts` / `module`，与 `bindings.ts` 字段同序）；`changed` getter 零命中 | 修改 |
| `FileTestReportSchema` | 异常 | 旧线载荷（含 `changed: true` 多余键）`safeParse` | 失败（`strictObject` 拒绝多余键——`changed` 退役后旧载荷不得复活） | 新增 |
| `FileTestReportSchema` | 正向 | 五键合法载荷（`changed` 缺席）`safeParse` | 成功（五键合法载荷通过校验） | 新增 |
| `FileTestReportSchema` | 边界 | 五键边界：`file` 空串 / 超长（>1000 字符）/ 特殊字符通过；`coverage` / `mutationScore` / `mutationCounts` / `module` 全 `null` 通过；缺 `file` 失败 | 与 schema 语义一致、不 panic | 边界 |
| 生成物双面同源 | 回归 | `FileTestReport` 类型块字段集 == `FileTestReportSchema` getter 集（五键同序）；其余 schema（`ChangeTestReportSchema` / `PlanTestReportSchema` 等）零 diff（既有对拍断言原样复跑）；`bindings.zod.check.ts` 零改动 | 逐字一致 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯文本 / schema 观察面） | `generatedSource('src/types/generated/bindings.zod.ts')` + `declarationBlockOf` 读真实生成物文本；zod schema 直接 import 真实生成物；零 mock、零手改 | 全部 describe |

---

## 间接覆盖

<!-- 本次修改 / 新增的内部文件（入口已声明模块内、导出不在测试面内、或未设直接用例的文件）逐条登记；未修改 / 未新增的既有内部文件不登记（`use-change-test-report.ts` / `change-detail-view.tsx` 零改动，不登记）。`Desktop.GeneratedBindings` 两份生成物为文件级测试单元（各立章），不登记本表。`### 无归属` 契约资产（`Report.md` / 模型 `.toml` / `package.json`）不属模块内文件，见 `## 不可测试项` 1–5。 -->

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/report_view.rs`（改：`FileTestReport` 删 `changed` + `file` 注释新口径；`annotate` 单回调；`merge_files` 删两处 `changed: None`） | `ChangeTestReport.annotate()` 全部行、`merge_files()` 全部行、`read_change_test_report()` 全部行、`normalize_path()` / `find_substring_ignore_case()` 回归行、`report_view.rs 冻结面与死代码清理()` | `design.md` C1 / D-1 / D-5 / 修改文件表 `report_view.rs` 行 + 入口实现调用链：`read_change_test_report` → `read_plan` → `merge_files` → `normalize_path`；`ChangeTestReport::annotate` |
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs`（**契约资产，本批已落盘**：`FileTestReport` 删 `changed`、`file` 注释新口径） | `FileTestReport` 正向 / 边界 / 异常 / 同源行（协议 `#[path]` 反序列化与文本自证）+ `report_view.rs 冻结面与死代码清理()` | `design.md` 契约资产处置 / 类型定义 `FileTestReport`（协议声明）行 / 修改文件表 `lib.i.rs` 行 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/changes/mod.rs`（改：`get_change_test_report_inner` 删 `archived` 判据；`annotate_report` 三参去 `changed` 计算） | `get_change_test_report()` 全部行（全量并集 / 零 git 写副作用 / 非 git 可读 / 归属回填 / 空态异常分流）、`get_change_test_report_with()`、`get_change_test_report_inner()`、`annotate_report()` | `design.md` C2 / D-2 / D-7 / 修改文件表 `commands/changes/mod.rs` 行 + 入口实现调用链：`get_change_test_report` → `get_change_test_report_with` → `get_change_test_report_inner` → `annotate_report` |

---

## 不可测试项

1. **无归属 · `packages/desktop/package.json`（C5 / AC-7）**：`version` `0.8.30` → `0.8.31`（patch +1）；`packages/desktop/src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（零改动）；`packages/desktop/src-tauri/Cargo.toml` crate 版本行不随动——JSON 静态读数，无单元测试单元（全仓无版本号断言约定）。
2. **无归属 · `.dev-team/architecture/models/Desktop/Views/Changes/Report.md`（C3 文档面 / 契约资产，已落盘）**：两段改写（「变更范围与模块分组」→「模块分组」；「路径与筛选」段改执行根相对 POSIX / 两项筛选 / 空态两态文案与 testid `test-report-no-files`）；产品测试零引用 `.dev-team/**`，无单元测试落点。
3. **无归属 · `.dev-team/architecture/models/**/*.toml`（AC-7 · 拓扑零改动）**：模型声明逐字零改动（不调 `archi_element` / `archi_relation`）；`archi_check` 读数（起点 `status = warnings` / `passed = true`；存量 `undeclaredDependency` / `protocolUnlinked` / `suppressed` / `artifacts.orphaned` 只记录不处置）属仓库静态读数，无单元测试单元。
4. **无归属 · `openspec/specs/desktop-test-report-view/spec.md` 与 `openspec/changes/test-tab-active-report-scope/**`**：`openspec/**` 在模型 exclude 清单；基线 `spec.md` 本变更零改动（由 change 目录 delta 覆盖，全量合并归归档 `spec_sync_prompt`，实现相位 MUST NOT 手抄 delta 正文）；change 自身文稿非产品面——无测试单元。
5. **契约资产核对与一致性核对（过程 3 / 4f，无缺失项）**：
   - ① `packages/desktop/src-tauri/crates/infra/checks/src/lib.i.rs` 在盘可解析（0 op / 11 具名类型），`FileTestReport` 修改**已同批落盘**（删 `pub changed: Option<bool>;`、`file` 注释「执行根相对 POSIX 路径（归一不中时保留报告原样）。」），与 `design.md` 类型定义表一致；`ChangeTestReport::annotate` 为类型固有方法、协议只承载类型（`trait Ops {}` 空，design D-6 明写）⇒ 无分叉，**一致性核对通过**。源码侧 `report_view.rs` 仍为改前形态（`pub changed` 在场），属实现相位落盘面，非契约缺口。
   - ② `packages/desktop/src-tauri/src/lib.i.rs` 在盘可解析（实测 79 op / 31 具名类型），本批零 diff；`design.md` 两表本组零行 ⇒ 零-vs-零，**一致性核对通过**。
   - ③ `Desktop.Views.Changes.Report` / `Desktop.GeneratedBindings`：`api = "none"`（显式无接口面）⇒ 无有效契约（显式留白，非缺口）；不补写 `.i.*`。
6. **术语澄清（非缺口登记）**：`design.md` 把 `Backend.Shell` 记「接口面留白 / 无可用契约（本变更零条目）」、把 `Desktop.Views.Changes.Report` / `Desktop.GeneratedBindings` 记「接口面留白 / 无可用契约」——前者语义为本次**零接口面新增 / 修改条目**（协议文件在盘可解析且 79 op / 31 具名类型，本批零 diff ⇒ 测试面按过程 3 / 4b 取协议 op / 具名类型，未静默降级）；`design.md` 文中「75 op / 28 具名类型」为上一 change 的陈旧计数读数，实测 `archi_detail` 与 `lib.i.rs` 为 79 op / 31 具名类型（多出通知渠道四 op 与 `ChannelReceiver` / `DeviceAuthEvent` / `NotificationChannelView` 三类型），不影响条目级一致性核对。后两者 `api = "none"` 为显式留白，测试面分别取空章节框架与文件公开导出。
7. **禁止修改模块（proposal 4 组）零测试单元**：`Backend.Infra.VcsRuntime`（8 文件，`change_edit_set` 实现不动）/ `Backend.Core.Orchestration.Steps`（2 文件，突变门禁编辑集取数不动）/ `Desktop.Views.Changes`（68 文件，`change-detail-view.tsx` 的第三页签挂载与 `testReportRevision` 零改动；其测试文件 `change-detail-view.test.tsx` 的随基改由本设计 `Desktop.Views.Changes.Report` 章右侧承接——测试文件在模型 exclude 清单，`design.md` Q-1 明示归 test-design / test-gen 相位）/ `Backend.Core.Workflow`（77 文件，`locate_change` 不动）——零改动，不进测试面、无独立测试单元。AC-2 的「不调 `change_edit_set`」由 `Backend.Shell` 章以可观察断言（主仓 `.git/info/exclude` 字节不变）承接，不在 `Backend.Infra.VcsRuntime` 增设测试。
8. **明确不动面（AC-6）静态读数**：`change_edit_set` 实现（`crates/infra/vcs/src/git.rs`）零 diff；报告树 JSON schema 零改动（`summary.json` / `report.json` / `mutation.json` / `mutation-seg-*.json` 格式不变）；`use-change-test-report.ts` / `change-detail-view.tsx` 零 diff；`desktop-mutation-testing` / `desktop-test-execution` 零改动；`read_change_test_report` 路径归一与 `merge_files` 并集口径不变（由 `Backend.Infra.ChecksRuntime` 章回归行承接）——静态核对，无独立单元测试单元。
9. **静态读数与门禁（AC-3 / AC-7）**：`src/types/generated/` 重导由 `bindings:export`（含 `bindings:zod-check`）产生、生成物不手改；`bindings.zod.check.ts` 零改动（手写桩，「能编译」是判据）；`cargo fmt --check` / `cargo clippy` / `pnpm run -C ./packages/desktop check`（静态分析 + `bindings:export` 复跑对拍）——桌面端门禁 / 静态检查步骤，非单元测试单元；本设计不复制命令串。`packages/desktop/src-tauri/src/bindings/mod_test.rs` 的 `FileTestReport` 在册名断言（类型名仍在）零改动，作为 `export_bindings()` 回归行锚。
10. **`Desktop.GeneratedBindings` 显式 `entry = "none"`（`absence = disabled`）⇒ 文件级降级（合法状态）** —— 该模块 `api = none`、无入口，测试单元为两份生成物的文件级章节（左侧写源文件路径）；不因目录内容推定入口、本相位 MUST NOT 补模型声明。两章右侧均为 `packages/desktop/src/lib/ipc.test.ts`（生成物观察面既有测试文件；归属元素 `Desktop` 不在 `### 涉及模块` 内，`ipc.ts` 零改动 ⇒ 不另立 `Desktop` 源文件章节）。**建议补入口**：若后续需要模块级锚点，可在模型登记面补显式测试入口（下一轮登记相位落；本轮只记不改）。
11. **既有测试期望随基改（非缺口，设计说明）**：
    - `report_view_test.rs`：`annotate_回填变更范围与模块归属`（→ 只测 `module`）/ `annotate_变更集缺席整列留空且模块仍回填` / `annotate_空编辑集全判未变更` / `annotate_非归一形态路径不误命中` / `annotate_无主文件module为None行保留` 去 `changed` 断言（前四条中的后三条语义随 `changed` 退役消失，删 / 并入只测 `module` 的行）；`report_view冻结面与死代码清理`（`changed` 注释断言删、`file` 注释断言改新口径）。
    - `lib_test.rs`：`FileTestReport_camelCase序列化字段面逐字不变`（去 `changed` 键与三态断言、改五字段对拍）、`FileTestReport_反序列化缺失必填字段返回错误`（payload 去 `changed` 键）、`PlanTestReport_camelCase序列化字段面逐字不变`（内嵌 `file_report()` 夹具与期望 JSON 去 `changed` 键）。
    - `commands/changes/mod_test.rs`：以 `changed` / 编辑集为断言的用例重写为全量口径（`测试报告_变更集与模块归属回填` / `测试报告_active子目录执行根_编辑集与报告键逐字相等` / `测试报告_active只留变更文件的数据面_两行命中八行未命中` / `测试报告_active空编辑集全判未变更` / `测试报告_归档短路反证_主仓未提交改动不进编辑集` 等）；`annotate_report_归档短路零编辑集副作用且active分支原样` 语义反转（active 也不再追加 exclude）；`测试报告_active编辑集取数失败降级为变更缺席且不报错` → 非 git 仓也能读报告；保留：`测试报告_执行根记录按id寻址命中` / `测试报告_归档目录按id寻址命中` / `测试报告_空态与异常分流` / `测试报告_归档短路下归属回填照常` / `测试报告_按模块分组回填面_两元素各归其FQN且无主文件为None`。
    - `change-detail-view.test.tsx`：fixture 删 `changed` 两行与 `file.changed` 赋值；「切换页签…渲染 suite 汇总与逐文件行」改断言全量 2 行；「变更范围不可知…提示」删 / 改「恒全量零提示」；「本次变更未触及报告文件…空态」改「报告零文件 → 空态」；路径过滤 / 仅有突变两条保留并断言新文案与 `test-report-no-files`。
12. **观察项与明确不做（proposal 风险 / Q-2 / Q-3，非本变更加盖）**：大列表渲染（1579 行样本，`ModuleTable` 无虚拟滚动——接受，与归档态现状一致）；active 态「只看本次变更」能力消失（D1/D3 既定取舍，用户只能靠路径子串过滤）；`Report.md` 部件地图存量错名（Q-2，`FileTable` / `hooks/use-change-test-report.ts`）不在处置面；`change_edit_set` 的其它调用方（Q-3，突变门禁 `Backend.Core.Orchestration.Steps`）另开 change——均无独立单元测试单元。
