# 测试设计: relation-types-and-line-semantics

> **输入**: 本目录 `proposal.md`（11 条 AC + 「变更范围」实现文件 / 测试文件 / 架构契约资产三张表 + 「不含」七条收口）、`design.md`（C1–C10、D-1–D-14、六个 `### 模块` 分组 + `### 无归属` 段 + 「零改动面」、Q-1–Q-4 已关闭（Q-2 空态 testid / Q-3 块取法 / Q-4 坐标口径均按本稿建议裁决落定）+ Q-5 为登记在案的存量事实、不构成待决）、`specs/` 四本能力 delta（`desktop-archi-model` / `desktop-archi-canvas` / `desktop-archi-agent` / `desktop-change-orchestration`）。
> **范围**: 只设计单元测试范围、测试面与断言口径；不写测试命令细节。`cargo nextest` / `vp test` / `bindings:export` / `cargo clippy` / `git status` / `archi_drift` 复跑等机械步骤由桌面端执行，本文不复制命令串。
> **性质**: 字段轮 + 呈现轮。`types` 从 TOML 一路走到画布与面板：解析期值面六拒（含跨清单同名）、AST / DTO 各加一个开放值集字段、写面三态与键序、agent 两处参数面与草稿纪律、线形与颜色拆成两条正交通道、关系面板第八段与两种新空态、力导权重半额并接线。**零 drift 对账**、**零扫描面改动**、**零接口定义改动**、**零拓扑改动**、**零新增源文件**（唯一新增路径是测试文件）。
> **测试框架与测区（实测）**: 后端 Rust 2021 workspace，运行器 `cargo nextest run --workspace`，零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息；crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（`crates/core/archi/src/lib.rs` 尾部八行、`crates/infra/archi/src/lib.rs` 四行——各含本变更追加的 `mod lib_test;`，追加前分别是七行 / 三行）；crate 根另有模块级 `lib_test.rs` 先例（`crates/infra/agent/src/lib_test.rs`，1799 行，测 crate 根导出面与组合根）——本变更的两处模块级章节即按该先例落 `lib_test.rs` 并追加同名挂载行。前端 `packages/desktop` 为 Tauri 2 + React 19，运行器 `vp test`（`vite-plus/test`，断言 `expect` / `toEqual` / `toBeTruthy`）+ `@testing-library/react`，测试文件 `*.test.ts(x)` 与被测文件同目录；进程边界替身走 `vi.mock('@tauri-apps/api/core')`。
> **契约资产核对（proposal「变更范围 - 实现文件」的架构契约资产段，六类全部在盘、零缺失）**: 模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md`（237 行，本工作树 `M`）与 `.../Desktop/Views/Architecture.md`（204 行，`M`）；接口定义 `.../Backend/Core/Archi.schema.json`（2 op `is_identifier` / `is_fqn`、零具名类型）、`.../Backend/Infra/ArchiRuntime.schema.json`（1 op `file_stem` + 1 具名类型 `LocalArchiCheck`）与 `.../Desktop/Views/Architecture.schema.json`（留白：`$defs {}` + `properties {}`）；模型声明 `.dev-team/architecture/graph/model/*.toml`（六份）；archi 生成物 `crates/{core/archi,infra/archi}/src/lib.i.rs`。资产缺失面为零 ⇒ `## 不可测试项` 无「契约资产未落盘」项；三份 `.schema.json` / `.i.*` 与模型拓扑的**零写入**是 `git diff` 读数（不可测试项 6 / 5），不是资产缺位。
> **粒度判定（`archi_module` 实测六分组）**:

| `design.md` 分组 | 入口读数 | 契约面（接口定义） | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi` | `crates/core/archi/src/lib.rs`（`resolvedEntry.problem = null`） | `Backend/Core/Archi.schema.json` 在盘：op `is_identifier` / `is_fqn`，`$defs {}` ⇒ **有效契约** | **模块级**（恰一个章节） | `crates/core/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） |
| `Backend.Infra.AgentRuntime` | 未声明（`absence = undeclared`） | `Backend/Infra/AgentRuntime.schema.json` 不在盘 ⇒ 无契约面 | 文件级（被迫降级） | 三个既有 sidecar：`sdk/archi_tool_test.rs` / `sdk/mount_test.rs` / `compose_test.rs` |
| `Backend.Core.Orchestration` | 未声明（`absence = undeclared`） | `Backend/Core/Orchestration.schema.json` 不在盘 ⇒ 无契约面 | 文件级（被迫降级） | `crates/core/orchestration/src/prompt_test.rs` |
| `Backend.Infra.ArchiRuntime` | `crates/infra/archi/src/lib.rs`（`resolvedEntry.problem = null`） | `Backend/Infra/ArchiRuntime.schema.json` 在盘：op `file_stem` + 具名类型 `LocalArchiCheck` ⇒ **有效契约** | **模块级**（恰一个章节） | `crates/infra/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） |
| `Desktop.Views.Architecture` | 未声明（`absence = undeclared`） | `Desktop/Views/Architecture.schema.json` 在盘但**留白**（零 op / 零类型）⇒ 无契约面 | 文件级（被迫降级） | 四个既有前端 sidecar（`lib/marks.test.ts` / `lib/drift-marks.test.ts` / `components/architecture-panel.test.tsx` / `components/dashboard/relation-info.test.tsx`）+ 一个新增（`components/graph/use-relation-graph.test.ts`）；另两处纯夹具随动见不可测试项 4 |
| `Desktop.GeneratedBindings` | `entry = "none"`（`absence = disabled`，明说无入口） | 无接口定义 | 文件级 | 生成物零手改、同目录无测试约定 ⇒ 断言落在唯一读它的既有守卫 `src-tauri/src/bindings/mod_test.rs` |

> **待测功能的两个来源，且只认这两处**: ① 接口定义（`.schema.json` 的 op 与 `$defs` 具名类型，手写真相）；② `design.md` 的「公共函数 / API」与「类型定义」子表（本变更的公开面）。**MUST NOT** grep 源文件导出声明或虚构条目；接口定义是手写真相，也 MUST NOT 用 grep 源码导出的方式替代它。两个有契约面的模块（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime`）其 op 与本变更**零交集**（AC-11 明写两份 `.schema.json` 零写入），故两章 `#### 待测功能` 由「契约 op（零改动回归锚）」+「design 的公共函数 / API 与类型定义（本变更真实公开面）」共同派生，两份都要有条目、都要有用例。
> **取数面边界**: 只到接口定义与该模块的源公开导出 / `design.md` 的公开 API 表。生成物（`.i.rs` / `.i.ts`）与任何生成物读数 **MUST NOT** 进入本相位取数面——生成物归测试生成相位；`bindings.ts` / `bindings.zod.ts` 是 DTO 驱动的另一类生成物，其断言面落在既有守卫 `bindings/mod_test.rs`（见该章；该文件已由 proposal「变更范围 - 测试文件」表、AC-2 与 AC-10 逐条登记，`design.md` D-14 固化处置）。
> **建议上游补入口**: `Backend.Infra.AgentRuntime` / `Backend.Core.Orchestration` / `Desktop.Views.Architecture` 三模块的 `entry` 未声明（`archi_module` 读数为 `undeclared`）⇒ 本相位按文件级降级出章、零模块级章节。降级是合法状态、不是终态，**建议上游补 `entry` 声明**；本相位 MUST NOT 自行补模型声明。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面）/ `回归`（断言语义不变的对照与零改动反向锚）。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 11 条 AC（AC-1…AC-11）。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **解析面（值面六拒）**：`RawRelation` 含 `types`（`Option` 形态，省略与 `[]` 可辨）；`core/archi/src/lib_test.rs`（新增）覆盖三态、五类形态拒收与跨清单同名第六条，全部 `invalidValue` 带位置；`apis` 既有五拒与 `api = [..]` 的 `unknownField` 逐字保留；`types` 不在 `ELEMENT_FIELD_NAMES`；`parse/toml_test.rs` **零 diff**（用例全部落 `lib_test.rs`，与 proposal「落点偏离说明」同口径） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs` |
| AC-2 | **AST / 投影**：`Relation.types` 与 `ArchiRelation.types` 缺省空、原文序、零归一；`ArchiRelation` 字段面七项（`types` 末位）、字段不省略；`ArchiRelationDetail` 字段集与字段数零变化；字段序断言**两处各随一份**：`dto_test.rs`（模型投影）与 `bindings/mod_test.rs` 的 `生成物_关系与详情字段面`（六 → 七），同文件另有 zod 侧同向用例（`ArchiRelationSchema` 含 `types` / 详情 schema 零 `types`） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs`、`packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src-tauri/src/bindings/mod_test.rs` |
| AC-3 | **写面**：`RelationSpec.types` 三态逐位可辨；新建关系键序 `from`/`to`/`desc`/`apis`/`types`；`action = delete` 带 `types` 即 `Err`（文案含三字段）；`changed` ⊆ `{desc, apis, types}`；越界 `types` 只由重解析自证 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs` |
| AC-4 | **agent 工具面**：两处参数面均含 `types`；`maxItems` 取 `WRITE_LIMITS.relation_types`、`maxLength` 复用 `relation_api`；`relations` 的 delete 描述三字段；`SCAFFOLD_TEMPLATE` 含 `# types` 行首载体与六条纪律、不与 `# api` / `# apis` 行首匹配互顶替 | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> .../sdk/archi_tool_test.rs`、`.../sdk/mount.rs -> .../sdk/mount_test.rs` |
| AC-5 | **画布线形与颜色**：`edgeVisual(mark)` 只返回 `{ stroke }`（四值颜色逐值，词汇外中性）；`granularityDash(relation)` 在「`apis` 空且 `types` 非空」返回 `'6 4'`、其余三态 `null`；`toEdges` 两处同时应用两通道；`unfulfilled` 无虚线断言、`exempt` 仍灰实线；中点标记仍只列 `apis` | `packages/desktop/src/views/architecture/lib/marks.ts -> .../lib/marks.test.ts`、`.../components/graph/node-relation-graph.tsx -> .../components/architecture-panel.test.tsx` |
| AC-6 | **关系面板**：两组声明清单（零取数）；两清单皆空与仅 `types` 两种空态各有独立 testid 与文案；纯 `types` 边不渲染事实四段且 `archi_relation` 零 invoke；`apis` 非空时五–八段逐字保留；`architecture-dashboard.tsx` 取数前置零 diff | `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx -> .../dashboard/relation-info.test.tsx`（取数前置零 diff 见不可测试项 5） |
| AC-7 | **力导权重**：权重 `apis.length + types.length * 0.5 + 1`，归一化后接 `forceLink.strength`（最高权重 = 0.9），`distance` 不动；确定性用例覆盖「纯 `types` 半权与纯 `apis` 全权可复现」与「零权重 / 单边不抛错」 | `packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts -> .../graph/use-relation-graph.test.ts`（新增） |
| AC-8 | **编排文案**：`prompt.rs` 与 `runner.rs` 的登记类清单均为 `entry / path / apis / types / schema / doc`；两处测试的硬编码字面量同批；`FIX_HINT` 仍「一个常量两段可选句」、取段四态逐字保留；`compose.rs` doc 注释随动（零行为） | `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> .../prompt_test.rs`、`Backend.Infra.ArchiRuntime -> packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs`（+ 文件级随动 `.../infra/archi/src/runner_test.rs`）、`.../infra/agent/src/compose.rs -> .../compose_test.rs` |
| AC-9 | **spec delta 形态**：`specs/` 恰 4 个能力目录；MODIFIED 块为基线整段拷贝后改；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；每目录含 `## Module Contract` | —（规格文本形态核对，见不可测试项 3） |
| AC-10 | **零改动面（逐条核）**：`scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` / `architecture-dashboard.tsx` / `relation-edge.tsx` / 14 份角色 prompt 全部零 diff；`ArchiDriftKind::ALL` 仍 8、`FixScope::ALL` 仍 9；`bindings/mod_test.rs` **不是**零 diff 文件（字段序断言随 AC-2 改七字段 + zod 新用例），但四份清单计数与首尾锚逐字不变；`structuralErrors` 仍空、模型仍 54 / 142 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs`（封闭词汇与 drift 闸门的回归行）、`packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src-tauri/src/bindings/mod_test.rs`（四份清单计数）、`.../drift-marks.ts -> .../drift-marks.test.ts`（`unfulfilled` / `exempt` 派生行为零改动）；仓库与工作区读数见不可测试项 5 |
| AC-11 | **架构契约资产与版本**：两份模块文档落初稿且不列导出名；`.schema.json` 零写入；`.i.*` 零字节变化（零 `archi_generate`）；`package.json` patch +1、`src-tauri/Cargo.toml` 逐字不变；`git status --porcelain` ⊆「实现文件」/「测试文件」/「架构契约资产」三张表 + 本 change 目录（**测试文件清册已补齐**：core / infra 的 `lib.rs` + `lib_test.rs` 四行、`mount_test.rs`、`compose_test.rs` 均在「测试文件」表内；`parse/toml_test.rs` 零 diff 且不在表内） | —（版本行见不可测试项 1、模块文档见 2、`.schema.json` 与 `.i.*` 零写入见 6、清册与落点核对见 10） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1 / AC-2 / AC-3** → `Backend.Core.Archi` 模块级章节：解析三态与六拒（`TomlParser::parse` 条目）、AST 与投影字段面（`Relation` / `ArchiRelation` / `ArchiRelationDetail` 条目）、写面三态与键序（`RelationSpec` / `apply_relation_upsert` / `plan_relation_upsert` 条目）、同值重放幂等（写面与工具面各一行，形态对齐基线 `changed空即幂等` / `元素写同值重放零搬迁`）、端到端同源（`graph_view` 条目）。
> - **AC-4** → 两章分工：`archi_tool.rs` 章承接入参三态、E1 上限、内联出边、`changed` 子集、`types` 连写两次的幂等重放与 `SCAFFOLD_TEMPLATE`；`mount.rs` 章承接两处 JSON schema 的上限单点与两处描述面。
> - **AC-5** → `marks.ts` 章（颜色与线形两个唯一生产者）+ `node-relation-graph.tsx` 章（`toEdges` 两处组合、常量换面、中点标记零改动）。
> - **AC-6** → `relation-info.tsx` 章：八段序、两组清单、两种新空态、零 invoke。
> - **AC-7** → `use-relation-graph.ts` 章：半权等价、半权弱于全权、自归一化上界、零清单与超大清单边界。
> - **AC-8** → 三章同批：`prompt.rs` 章（决策 prompt 文本）、`Backend.Infra.ArchiRuntime` 章（`FIX_HINT` 取段与单源锚）、`compose.rs` 章（doc 注释随动、零行为）。
> - **AC-10** → 三处回归锚 + 不可测试项 5：`ArchiDriftKind::ALL` 8 / `FixScope::ALL` 9 / 六组封闭词汇由 `Backend.Core.Archi` 章的回归行承接；`drift-marks.ts` 派生全等由该章承接；四份清单计数由 `bindings/mod_test.rs` 章承接；其余为 `git diff` 与 `archi_drift` 读数。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs

**粒度判定**：入口已声明（`crates/core/archi/src/lib.rs`，`resolvedEntry.problem = null`）+ 有效契约（`Archi.schema.json` 在盘，op `is_identifier` / `is_fqn`，`$defs {}`）⇒ **模块级**，本模块恰一个章节，**MUST NOT** 按源文件拆章。

**落点**：模块级文件 `lib_test.rs` 为**新增**——在 `lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`，与既有 `mod diff_test;` … `mod search_test;` 七行同址同形（crate 根模块级测试的既有先例见 `crates/infra/agent/src/lib_test.rs`）。既有同目录 sidecar 中，`model_test.rs` / `dto_test.rs` / `edit/mod_test.rs` / `graph_test.rs` / `diff_test.rs` 承接**文件级机械随动**（`Relation` / `RelationSpec` / `ArchiRelation` 字面量与 `apply_relation_upsert` 夹具签名补字段），其断言语义逐条不变——这些随动在本章以「回归」行承接，不另拆章节。`parse/toml_test.rs` 与 `relation_test.rs` / `search_test.rs` / `tree_test.rs` **零 diff**：解析面用例全部落本章的 `lib_test.rs`（proposal「落点偏离说明」即校正底账），`relation.rs` 本期零改动。

AC-11 明写两份 `.schema.json` 零写入，`types` 不进 `is_identifier` / `is_fqn` 的签名 ⇒ 本章 14 条待测功能 = 2 条契约 op（零改动回归锚）+ 12 条 `design.md`「公共函数 / API」与「类型定义」两表所列的本变更公开面。

#### 待测功能

- `is_identifier(): 契约 op —— ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`），本变更零改动`
- `is_fqn(): 契约 op —— 元素 FQN 形态判据（非空 / 无路径分隔符与盘符 / 无空段），本变更零改动`
- `TomlParser::parse(): types 三态入模型（省略 / 单名 / 多名；原文序；缺省空）`
- `TomlParser::parse(): types 值面六拒逐条 invalidValue + 位置（空串 / 含空白 / 含 :: / 同名重复 / 显式空数组 / 跨清单同名）`
- `TomlParser::parse(): apis 既有五拒与 api = ["X"] 的 unknownField 逐字保留（回归锚）`
- `RawRelation: types: Option<Vec<Spanned<String>>> —— 省略与 [] 可辨（私有类型，经 TomlParser::parse 观察）`
- `Relation: types: Vec<String> 缺省空、原文序、参与结构比较、不进任何 ALL`
- `ArchiRelation: types 为末位第七字段、字段不省略（空数组仍出线）、原文序零归一`
- `ArchiRelationDetail: 字段集 / 字段数零变化，declared 仍只 apis（types 不入 detail）`
- `RelationSpec: types 三态（None 不动 / Some(空) 删键 / 设值写值）`
- `apply_relation_upsert(): types 形参三态渲染与新建关系键序`
- `plan_relation_upsert(): changed 子集扩 types、delete 互斥三字段、回读逐字段比对、越界值由写后重解析自证、同值重放即幂等（changed 空 + 盘上字节不变 + 键序不重排）`
- `graph_view(): 解析 → AST → DTO 三段同源（ArchiRelation.types 的端到端出线）`
- `ELEMENT_FIELD_NAMES: 仍八项，types 不进元素字段面`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `TomlParser::parse` 的 `types` 三态 | 正向 | 三段源：省略 / `types = ["A"]` / `types = ["B","A"]`；分别断言 `Relation.types == []` / `["A"]` / `["B","A"]`（原文序，不去重不排序），三者 `diagnostics` 空 | 新增 |
| 省略 vs `[]` 可辨（`Option` 边界：None 与空集合） | 边界 | `types = []` ⇒ 恰一条 `invalidValue`，位置取该关系 `from` 键 span（行 + 列）；同源删掉该行 ⇒ 零诊断 | 新增 |
| 单元素清单 | 边界 | `types = ["ArchiGraph"]` ⇒ `["ArchiGraph"]` 一项，投影侧同样一项（无折叠、无默认补值） | 新增 |
| 超大清单（远超工具面上限） | 边界 | `types` 400 项 ⇒ 解析零诊断、`Relation.types.len() == 400`（解析期不设项数上限；32 项上限只在 `WRITE_LIMITS.relation_types`） | 新增 |
| 空串项 | 异常 | `types = [""]` ⇒ 一条 `invalidValue`，位置取该项 span | 新增 |
| 含空白项 | 异常 | `types = ["Fn(x)"]` / `["a b"]` / `["a\tb"]` ⇒ `invalidValue`（空白 = 签名 / 类型形状混入） | 新增 |
| 字符串边界：换行与 NUL | 异常 | `types = ["A\nB"]` ⇒ `invalidValue`（`\n` 属空白）；`types = ["A\0B"]` 与 `["类型A"]` / `["🎉"]` ⇒ 零诊断（判据只禁空白与 `::`，MUST NOT 收窄为白名单） | 新增 |
| 含 `::` 的限定路径 | 异常 | `types = ["std::fmt::Debug"]` / `["crate::model::Relation"]` ⇒ `invalidValue`（取值域是导出名空间，不是路径空间；Rust 侧只写裸名） | 新增 |
| 同名重复项 | 异常 | `types = ["A","A"]` ⇒ 一条 `invalidValue`，位置取重复项 span；不静默去重（模型整体停摆） | 新增 |
| 跨清单同名（第六拒） | 异常 | `apis = ["A"]` + `types = ["A"]` ⇒ 一条 `invalidValue`，位置取 `types` 侧该项 span；message 含「同名只能留在其中一张清单」与「同一个名字不能同时出现在 apis 与 types」 | 新增 |
| 跨清单不越界（两者允许同时非空） | 边界 | `apis = ["A"]` + `types = ["B"]` ⇒ 零诊断，两清单各自入模型且原文序 | 新增 |
| 一次报全不短路 | 异常 | `apis = ["A"]` + `types = ["", "A", "x::y"]` ⇒ 三条 `invalidValue` 同批出（空串 + 跨清单 + `::`），无短路 | 新增 |
| 超长字符串项（>1000 chars） | 边界 | 1001 字符的裸名 ⇒ 解析零诊断（128 字符上限只属工具面 E1，解析期不收） | 新增 |
| `apis` 五拒回归 | 回归 | `apis = [""]` / 含空白 / 含 `::` / 同名重复 / `apis = []` 各一条 `invalidValue`；文案的清单名与粒度词由同一份判据按 `field` 形参给出（`apis` 侧说「API」，`types` 侧说「类型」） | 回归 |
| `api = ["X"]` 单数拼错 | 回归 | 元素表内 `api = ["X"]` 仍 `unknownField`（`deny_unknown_fields` 逐字保留） | 回归 |
| `ELEMENT_FIELD_NAMES` 八项 | 回归 | 常量长度 8 且 `types` 不在其中；元素表内写 `types` 仍 `unknownField`（`types` 只属 `[[relation]]`） | 回归 |
| `Relation` 缺省值与结构比较 | 正向 | 构造器补 `types`；缺省 `Vec::new()`；仅 `types` 不同的两条 `Relation` 不相等（参与结构比较），两清单皆空即「未声明任何粒度」 | 新增 |
| `ArchiRelation` 七字段序 | 正向 | `to_relation` 投影出线后键序 == `["from","to","description","mark","reason","apis","types"]`（既有 `dto_test.rs` 的六字段向量随动改七项，`types` 末位、其余六字段零位移） | 修改 |
| `ArchiRelation.types` 不省略 + 原文序 | 正向 | `types = ["Z","A"]` ⇒ 出线 `["Z","A"]`（零归一）；模型侧省略 `types` ⇒ 仍出线 `[]`（字段不省略，线格式出现 `"types": []`） | 新增 |
| `ArchiRelationDetail` 零变化 | 回归 | 字段集与字段数不变、`declared` 仍逐字等于 `apis`；detail 的 JSON 零 `types` 键（`relation.rs` 零 diff 的可判形态） | 回归 |
| `graph_view` 端到端同源 | 正向 | `TempDir` 落一份带两条关系（纯 `types` / 混合 `apis`+`types`）的模型 ⇒ `graph_view(root)` 的 `relations[].types` 与源原文序一致；`graph_diagnostics_error` 零命中 | 新增 |
| `RelationSpec.types = None` | 正向 | 既有条目带 `types = ["A"]`，spec 为 `None` ⇒ 写后该键与值原地不动（重解析 `types == ["A"]`） | 新增 |
| `RelationSpec.types = Some(vec![])` | 边界 | 既有条目删键（写后文本零 `types =` 行、重解析 `types == []`）；MUST NOT 渲染 `types = []`（那是 `invalidValue` 形态） | 新增 |
| `RelationSpec.types = Some([...])` | 正向 | 既有条目写入 / 覆盖 `types` 键，回读逐项相等；既有键序不重排 | 新增 |
| 新建关系键序 | 正向 | 新落盘条目键序 == `from` / `to` / `desc` / `apis` / `types`（缺省字段不写行、空集合不写行） | 新增 |
| `action = delete` 带 `types` | 异常 | `RelationSpec { action: Delete, types: Some(["A"]) }` ⇒ `EditErrorKind::RelationDeleteHasFields`，文案含「不得带 desc / apis / types」；`desc` / `apis` 两路同样拒收（互斥扩到三字段） | 新增 |
| `changed ⊆ {desc, apis, types}` | 边界 | 仅 `types` 变化 ⇒ `changed == ["types"]`；三字段同时变化 ⇒ 恰三项、零越界项；零变化 ⇒ `changed` 空 | 新增 |
| 同值重放即幂等（`types` 连写两次） | 边界 | 既有边以 `types = Some(["A"])` 连写两次（第二次在首轮落盘后重放同形参）⇒ 第二轮 `changed == []`、`relations.unchanged == 1`、`reordered == Reorder::default()`、盘上文本与首轮 `write.content` 逐字节相等、`types` 仍在原键位（键序不重排）；纯函数面同判：`apply_relation_upsert` 对首轮产出再喂同参 ⇒ 文本逐字节相等——形态对齐基线 `edit::mod_test::changed空即幂等` / `edit::mod_test::plan_element_upsert幂等重放零搬迁零字节变化` | 新增 |
| 越界值只由重解析自证 | 异常 | `types = Some(["a b"])` / `Some(["A"])` 配 `apis = Some(["A"])` ⇒ 写面不判形态，写后重解析出 `invalidValue`（工具面与写面零第二份判据） | 新增 |
| 回读不一致 | 异常 | `verify_relation_upsert` 在磁盘 `types` 与请求不等时 `ReadBackMismatch`（事实段列出两侧清单，零静默通过） | 新增 |
| 契约 op 回归 | 回归 | `is_identifier` / `is_fqn` 既有语料逐条复跑（`types` 不进这两个 op 的签名，判据逐字不变） | 回归 |
| 封闭词汇与零改动面 | 回归 | `vocabulary_test.rs` 六组封闭词汇逐字不变；`ArchiDriftKind::ALL` == 8、`FixScope::ALL` == 9；`drift` ⑦ᵃ 闸门仍 `apis.is_empty()`（`types` 不进任何漂移判据）；`relation.rs` 的 `declared` 仍只 `apis` | 回归 |
| 既有 sidecar 机械随动 | 回归 | `graph_test.rs` / `diff_test.rs` / `model_test.rs` / `dto_test.rs` / `edit/mod_test.rs` 的 `Relation` / `RelationSpec` / `ArchiRelation` 字面量与 `apply_relation_upsert` 夹具签名补 `types`，断言语义逐条不变；`parse/toml_test.rs` / `relation_test.rs` / `search_test.rs` / `tree_test.rs` **零 diff**（不在随动清单内——多改即偏离 proposal 清册，漏改由编译当场红） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock。`TomlParser::parse` 与 `apply_relation_upsert` 只吃 `&str` / 纯函数；`plan_relation_upsert` 与 `graph_view` 走既有 `TempDir` RAII 夹具落真实临时工作区（真实 fs 是判据的一半：写后重解析与磁盘零残留断言都依赖它） | 全部用例 |
| 无 mock（拒绝替身） | `types` 的形态判据不注入替身——替身会抹掉 `toml::Spanned` 的逐项 span，而「报到列」正是六拒的判据 | 六拒全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs

**粒度判定**：模块 `Backend.Infra.AgentRuntime` 的入口未声明（`resolvedEntry.absence = undeclared`）+ 无接口定义（`AgentRuntime.schema.json` 不在盘）⇒ **文件级（被迫降级）**，零模块级章节；**建议上游补 `entry`**。`design.md` 该模块的「公共函数 / API」子表被明写「整段省略——`compose_turn` 签名逐字不变，改动落在私有参数结构与常量上」，故本章待测功能取自其「修改文件」表与「类型定义」表，**不虚构公共函数条目**。

#### 待测功能

- `RelationWriteInput: + types: Option<Vec<String>>（私有；None = 不动、Some([]) = 清键）`
- `parse_relations(): 内联出边每条补 types（同一 optional_text_list、同一组上限）`
- `archi_relation 工具的 types 入参：三态解析 + E1 上限（32 项 × 128 字符）`
- `archi_element.relations[].types 入参：三态解析 + 同上限（两处参数面共用常量）`
- `changed 子集与同值重放幂等：desc / apis / types（连写两次 ⇒ changed 空 + 盘上字节不变 + 键序不重排）`
- `SCAFFOLD_TEMPLATE: # types 行首载体 + 六条纪律（只写名字 / 逐项非空 / 同名不重复 / 显式空数组被拒 / 与 apis 撞名被拒 / 生成物面留空 + archi_drift）`
- `SCAFFOLD_TEMPLATE: 块序与块取法（# types 置 # apis 之后成末块；# types 不与 # api / # apis 行首匹配互顶替）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `archi_relation` 省略 `types` | 正向 | 既有边 `types = ["A"]`，入参不带 `types` ⇒ 磁盘 `types` 不变、响应 `changed` 不含 `types` | 新增 |
| `types = []` 清键 | 边界 | 入参 `[]` ⇒ 磁盘零 `types` 行（不渲染 `= []`）、`changed` 含 `types` | 新增 |
| `types = null` 清键 | 边界 | `null` ⇒ 与 `[]` 同义（`Some(Vec::new())`），响应与磁盘面逐字一致 | 新增 |
| `types` 设值 | 正向 | `["ArchiGraph","Relation"]` ⇒ 落盘原文序、回读逐项相等 | 新增 |
| `types` 项数超上限 | 异常 | 33 项 ⇒ E1 拒绝（文案含 `types` 与「项 > 32」），磁盘零改动 | 新增 |
| `types` 单项超长 | 异常 | 单项 129 字符 ⇒ E1 拒绝（复用 `relation_api`，与 `apis` 同阈值） | 新增 |
| `types` 元素类型非法 | 异常 | `types = [1]` / `[{}]` / `[null]` ⇒ 解析 problem 进错误面，磁盘零改动 | 新增 |
| `relations[].types` 内联接受 | 正向 | `archi_element` 的 `relations: [{ to, apis: ["A"], types: ["B"] }]` ⇒ 两键并存落盘、`changed` 含 `apis` 与 `types` | 新增 |
| `relations[].types` delete 互斥 | 异常 | `relations: [{ to, action: "delete", types: ["A"] }]` ⇒ `Err`，文案含「desc / apis / types」（互斥判据仍在 `archi::edit`，工具面不复写） | 新增 |
| 两处参数面同限 | 边界 | 33 项 / 129 字符经 `archi_element.relations[].types` ⇒ 与 `archi_relation` 同文案同阈值（上限单点，零第二份数字） | 新增 |
| 形态越界只由 parser 自证 | 异常 | `types: ["a b"]`、`types: ["A"]` 配 `apis: ["A"]`（跨清单同名）⇒ 写后重解析出 `invalidValue`，工具面零形态判据 | 新增 |
| `changed` 子集 | 边界 | 只改 `types` ⇒ `["types"]`；只改 `apis` ⇒ `["apis"]`；零变化 ⇒ `[]`；三字段同改 ⇒ 恰三项 | 新增 |
| `types` 连写两次即幂等 | 边界 | 同一 `(from, to)` 以 `types: ["A"]` 连调 `archi_relation` 两次（第二次在首轮落盘后重放）⇒ 第二轮 `changed == []`、`created == false`、`reordered == {"moved": 0, "blocks": []}`、盘上模型文本与首轮落盘后逐字节相等、`types` 仍在原键位（键序不重排）——形态对齐基线 `元素写同值重放零搬迁` / `warnings恒在场且幂等零字节变化` | 新增 |
| `# types` 行首载体 | 正向 | 草稿含 `# types = [` 起首行；`# api = ` / `# apis = ` / `# types = ` 三条行首匹配各自唯一命中（互不顶替） | 新增 |
| `# types` 六条纪律 | 正向 | `# types` 块含：只写名字（禁签名 / 类型形状 / `::` / 空白）、逐项非空、同名不重复、`types = []` 与省略同义（显式空数组被拒）、与 `apis` 撞名被拒（两者允许同时非空）、生成物面留空 + 差额看 `archi_drift` | 新增 |
| 块序与块取法 | 边界 | `# apis` 块由空行自然收边（不再「取到文末」）；`# types` 块成末块取到文末（既有 `archi_tool_test.rs` 的 `apis` 末块锚随动，见 design Q-3） | 修改 |
| 草稿零结构诊断保留 | 回归 | `archi_scaffold` 草稿（关系块全注释）解析零结构诊断；`关系块全注释` 断言扩到 `# types` 块（既有 `# from = ` / `# to = ` / `# desc = ` / `# apis = ` 四键锚加 `# types = `） | 回归 |
| 工具面其余纪律不变 | 回归 | 工具矩阵、档位、成员校验、上下文铸造判据、知识骨架体量锚零改动（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock。既有 `healthy(dir)` 夹具落真实临时工作区，工具 handler 真实调用 `plan_relation_upsert` 与真实 parser；上限断言对真实 JSON schema 常量与真实错误面 | 全部用例 |
| 无 mock（拒绝替身） | 不替身 `optional_text_list` / `bounded`——E1 上限与错误文案本身就是被测契约，替身会让「两处参数面同限」失去可判形态 | 上限与错误面用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs

同属 `Backend.Infra.AgentRuntime` 的文件级单元（入口未声明 ⇒ 降级，零模块级章节）。本章只承接**参数面与词典**：schema 形状、上限数字单点与两处描述面；入参三态与草稿纪律在 `archi_tool.rs` 章。

#### 待测功能

- `WriteLimits.relation_types: 新增第 13 项，WRITE_LIMITS.relation_types = 32，其余 12 项数字逐字不变`
- `WRITE_LIMITS: 常量 doc 的上限清单 12 → 13 项`
- `archi_element 的 JSON schema relations[].types: maxItems 取 relation_types、maxLength 取 relation_api、描述「省略 = 不动，[] = 清键」`
- `archi_relation 的 JSON schema types: 同上限同描述，位置在 apis 之后`
- `relations 描述: action = delete 项「不得带 desc / apis / types」`
- `archi_scaffold 描述: 「关系四键模板」→「关系五键模板」`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 两处 schema 的 `types` 形状 | 正向 | 两处参数面属性序为 … `apis` → `types`；`types.type == "array"`、`items.maxLength == WRITE_LIMITS.relation_api`、`maxItems == WRITE_LIMITS.relation_types`、描述含「省略 = 不动，[] = 清键」 | 新增 |
| 上限单点 | 边界 | 两处参数面的两个数字分别等于 `WRITE_LIMITS.relation_types`（32）与 `relation_api`（128）（改常量一处即两面同变；schema 的限位键零裸数字，`限额数字单点` 的逐项断言与「schema 限位键零裸数字」同批） | 新增 |
| 既有 12 项不变 + doc 清单 13 项 | 回归 | `WriteLimits` 既有 12 字段值逐字不变；新字段 append 为第 13 项（构造位与 doc 清单同向）；常量 doc 的上限清单由 12 项改 13 项（`relation_types` = 32 入列，其余 12 个数字逐字不变） | 回归 |
| `relations` 描述三字段 | 正向 | 描述含「desc / apis / types」；「省略 / [] = 出边不动」「同批 to 唯一」「只作用于目标文件」三句逐字保留 | 新增 |
| `archi_scaffold` 描述 | 正向 | 描述由「关系四键模板」改「关系五键模板」；只读零写盘、档位与下发面语义逐字不变 | 新增 |
| 工具集合与注入面零改动 | 回归 | 既有工具集合、档位、`model_write_lock` 对拍集逐字不变（`compose_test.rs` 的工具集合断言仍绿） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：直接断言 `definitions()` 出参的 JSON 形状与 `WRITE_LIMITS` 常量值，零环境依赖 | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs

**文件级（公开面零变化 + 一条源码文本锚随动）**——产品面变更只有 `archi_matrix` 的 **doc 注释**补 `types`（`design.md` C5：零行为），但 proposal「变更范围 - 测试文件」表为该注释显式登记了一条新增用例（`archi_matrix登记字段doc注释补types`，`include_str!("compose.rs")` 源码文本锚）⇒ 本章两条腿并用：一条新增文本锚 + 既有断言复跑；「公开面零变化」与「注释随动有用例」两句同时成立。三件写清：① **修改意图** = `design.md` 明写「登记字段 doc 注释补 `types`（零行为改动）」；② **公开面未变的证据** = `compose_turn` 签名、矩阵、档位、`model_write_lock` 对拍集逐字不变，doc 注释不进任何运行时值；③ **保留的既有测试** = `compose_test.rs` 的工具集合、注入矩阵与写锁对拍断言全部原样复跑。判据是公开面是否变化：此处不变 ⇒ **不产生新增行为用例**（只有源码文本锚这一行），下表两行即全部；若实现期发现注释之外还有值面改动，即按变更处理、必须补用例。

#### 待测功能

- `compose_turn(): 公开面未变（签名 / 矩阵 / 档位 / 写锁对拍集逐字不变）`
- `archi_matrix 的登记字段 doc 注释: entry / path / apis / types`
- `compose_test.rs 的既有断言: 工具集合与注入矩阵`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| doc 注释随动（源码自证） | 正向 | 既有 `source_of('src/compose.rs')` 自证：`登记字段` 所在行含 `entry` / `path` / `apis` / `types` 四项（旧三项形态零残留） | 修改 |
| 零行为（公开面不变） | 回归 | `compose_turn` 签名锚与工具集合断言全绿；`archi_matrix` 的档位与 `model_write_lock` 对拍集逐字不变 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`source_of` 只读真实源文件；其余沿用既有夹具 | 全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/prompt_test.rs

**粒度判定**：模块 `Backend.Core.Orchestration` 入口未声明 + 无接口定义（`Orchestration.schema.json` 不在盘）⇒ **文件级（被迫降级）**，零模块级章节；**建议上游补 `entry`**。待测功能取 `design.md`「公共函数 / API」表的 `decision_prompt`（修改，签名不变）。

#### 待测功能

- `decision_prompt(): 写权分工对照的登记类清单补 types（entry / path / apis / types / schema / doc）`
- `decision_prompt(): 拓扑类行逐字不变`
- `decision_prompt(): 组装顺序、有界输入（超长截断）、两动作封闭集说明逐字不变`
- `decision_prompt(): allowed_backtrack_phases 与恒注入语义不变`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 登记类清单新字面量 | 正向 | 输出含 `登记类（entry / path / apis / types / schema / doc）` 全串；旧串 `登记类（entry / path / apis / schema / doc）` 零命中 | 修改 |
| 拓扑类行不变 | 回归 | 拓扑类行逐字保留（既有 needle 复跑仍绿） | 回归 |
| 组装顺序与有界输入 | 回归 | 段落顺序、`DecisionInput` 超长截断、两动作封闭集说明逐字不变（既有断言复跑） | 回归 |
| `allowed_backtrack_phases` 恒注入 | 回归 | 回溯白名单与其恒注入语义逐字不变（本期零改动） | 回归 |
| 三处硬编码同批 | 边界 | `prompt_test.rs` 内三处常量 / 断言字面量同批更新为六项清单（漏一处即红——R9 的同族风险） | 修改 |
| 零 `types` 判据措辞 | 异常 | 输出不含「types finding」类判据语义（该清单只是登记字段全集，MUST NOT 被读成已有判据） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`decision_prompt` 是纯函数，`DecisionInput` 直接构造；文本断言对真实返回值 | 全部用例 |

### Backend.Infra.ArchiRuntime -> packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs

**粒度判定**：入口已声明（`crates/infra/archi/src/lib.rs`，`resolvedEntry.problem = null`）+ 有效契约（`ArchiRuntime.schema.json` 在盘：op `file_stem`（owner `LocalArchiCheck`）+ `$defs` 具名类型 `LocalArchiCheck`）⇒ **模块级**，恰一个章节，**MUST NOT** 按源文件拆章。

**落点**：`lib_test.rs` 为**新增**——`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`，与既有 `mod runner_test;` / `mod report_test;` / `mod api_artifacts_test;` 同址同形。既有 `runner_test.rs` 的 `FIX_HINT` 字面量锚（`REGISTRY_SEGMENT` 常量与全部硬编码字符串）作为**文件级机械随动**在本章以「回归 / 修改」行承接，断言语义不变。

**契约面与本变更的交集为零**（AC-11：`.schema.json` 零写入）⇒ 待测功能 = 契约 op `file_stem` 与具名类型 `LocalArchiCheck`（零改动回归锚）+ `design.md`「公共函数 / API」表的 `LocalArchiCheck::run`（修改，签名不变，唯一变化是反馈文本里的登记类清单）。

#### 待测功能

- `LocalArchiCheck: 零字段 object 类型 —— 零字段构造、可装箱为端口（契约 type，零改动）`
- `LocalArchiCheck.file_stem(): 时间戳 → 报告文件名主干（契约 op：只留 ASCII 数字与 T / Z；空输入退化 report；冒号在 Windows 文件名非法）`
- `LocalArchiCheck::run(): 反馈文本的登记类清单补 types（entry / path / apis / types / schema / doc）`
- `LocalArchiCheck::run(): 拓扑段逐字不变、取段四态（两段皆中 / 仅拓扑 / 仅登记 / 皆不中）不变`
- `LocalArchiCheck::run(): TRUNCATED 尾注、报告落盘与结论语义（passed / status）零改动`
- `FIX_HINT: 仍「一个常量、两段以 \n 分隔的可选句」（单源锚：常量恰一处、段恰两段）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `file_stem` 时间戳 | 正向 | `2026-10-20T08:31:12Z` ⇒ `20261020T083112Z`（冒号被剔，`T` / `Z` 保留） | 回归 |
| `file_stem` 空输入 | 边界 | `""` ⇒ `report`（调用方 MUST NOT 为「空时间戳」另设分支） | 回归 |
| `file_stem` 特殊字符 | 边界 | 含 `:` / `-` / `/` / 中文 / emoji 的输入 ⇒ 输出字符集 ⊆ `[0-9TZ]`（本期零改动，形态不变） | 回归 |
| `LocalArchiCheck` 类型 | 正向 | 零字段构造可用、`Default` 与装箱为端口实现可编译（契约零字段 type 的形态锚） | 回归 |
| `run` 反馈文本登记段 | 正向 | 构造只命中登记层的报告（如 `pathNotFound`）⇒ 反馈文本含 `登记类（entry / path / apis / types / schema / doc）` 全串 | 修改 |
| `run` 取段四态 | 边界 | 两段皆中 ⇒ 两段按固定序（拓扑在前）出现；只中拓扑 ⇒ 只拓扑段；只中登记 ⇒ 只登记段；仅模型结构错 ⇒ 零 fix hint、结构错单列呈现 | 回归 |
| `run` 结论语义与尾注 | 回归 | `passed` / `status` 与报告结构零改动；`TRUNCATED` 尾注、报告落盘路径与 `compose_text` 的类别取舍逐字不变 | 回归 |
| `FIX_HINT` 单源锚 | 边界 | 源码自证：`const FIX_HINT` 恰一处、按 `\n` 取段恰两段、拓扑段逐字不变、登记段为六项清单；`runner_test.rs` 的 `REGISTRY_SEGMENT` 常量与全部硬编码字面量同批更新（漏一处即红） | 修改 |
| 零 drift 判据新增 | 回归 | `ArchiDriftKind::ALL` 仍 8、`FixScope::ALL` 仍 9；`drift_severity` / `drift_fix_scope` 两张 `match` 零改动（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`run` 走真实 `TempDir` 工作区（模型 + 报告槽位），取消信号用真实 `CancelFlag`，报告落盘真实 fs；取段判据走真实 `archi::drift` 报告装配 | 全部 `run` 用例 |
| 无 mock（源码自证） | 单源锚经既有 `source_of()`（`CARGO_MANIFEST_DIR` 相对读盘）与 `code_lines()`（剔注释行）读真实源文件 | `FIX_HINT` 单源锚 |

### packages/desktop/src/views/architecture/lib/marks.ts -> packages/desktop/src/views/architecture/lib/marks.test.ts

**粒度判定**：模块 `Desktop.Views.Architecture` 入口未声明 + 接口定义留白（`Architecture.schema.json` 零 op / 零类型 ⇒ 无契约面）⇒ **文件级（被迫降级）**，零模块级章节；**建议上游补 `entry`**。本章是**线形与颜色两个唯一生产者**的落点：`edgeVisual` 只出颜色、`granularityDash` 只出虚线，两条通道任一处互相读取即正交性破（D-5 / D-6）。

#### 待测功能

- `edgeVisual(): 只返回 { stroke }（EdgeVisual 收面），四值颜色逐值：none → var(--chart-2) / unfulfilled → var(--fail) / crossKind → var(--warn) / exempt → var(--muted-foreground)`
- `edgeVisual(): 词汇外退化中性且不抛错（与 none 同款）`
- `granularityDash(): 线形唯一生产者 —— apis 空 ∧ types 非空 ⇒ '6 4'，其余三态 ⇒ null`
- `granularityDash(): 不读 mark（入参 Pick<ArchiRelation, 'apis' | 'types'>）`
- `EdgeVisual: { stroke: string }（删 dasharray）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 四值颜色 | 正向 | 四值逐条 `expect(edgeVisual(mark)).toEqual({ stroke })`：`none` / `unfulfilled` / `crossKind` / `exempt` 分别为 `var(--chart-2)` / `var(--fail)` / `var(--warn)` / `var(--muted-foreground)` | 修改 |
| `unfulfilled` 调色 | 正向 | `unfulfilled.stroke === 'var(--fail)'`（不再是灰）；与 `exempt` 的灰可分 | 修改 |
| 词汇外中性 | 边界 | `''` / `'unknown'` / `'None'` / `'crosskind'` / `'UNFULFILLED '` ⇒ 与 `none` 同款且不抛错 | 回归 |
| 返回值面收窄 | 边界 | `Object.keys(visual)` == `['stroke']`（`dasharray` 零残留；既有两字段断言随动） | 修改 |
| `granularityDash` 三态 | 正向 | `{ apis: [], types: ['A'] }` ⇒ `'6 4'`；`{ apis: ['X'], types: [] }` ⇒ `null`；`{ apis: ['X'], types: ['A'] }` ⇒ `null`；`{ apis: [], types: [] }` ⇒ `null` | 新增 |
| `granularityDash` 不读 `mark` | 边界 | 只喂 `apis` / `types` 两字段（`Pick` 子集，无 `mark` 也可编译可跑）；同一对清单一律同一输出 | 新增 |
| 纯函数等值 | 回归 | 同入参两次调用等值、不抛错（四值 × 四态全组合）；零渲染零 IPC | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：两个都是纯函数，零渲染、零 IPC、零环境垫片 | 全部用例 |

### packages/desktop/src/views/architecture/lib/drift-marks.ts -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts

同属 `Desktop.Views.Architecture` 的文件级单元（入口未声明 ⇒ 降级）。本章的核心是**零行为**：`driftMarks` 的派生逻辑与报告三段取数逐字不变，唯一变更是注释里「`unfulfilled` 是灰虚线」改「状态色」；图夹具随 `ArchiRelation` 字段面补 `types: []`。

#### 待测功能

- `driftMarks(): 派生行为零改动（errors ∪ warnings 的 unfulfilledDeclaration 与 suppressed[] → 边标记）`
- `drift-marks.ts 的注释换面: unfulfilled 不再描述为「灰虚线」，改「状态色」（源码自证）`
- `图夹具 relations[] 补 types: []（ArchiRelation 字段面随动，零断言语义变化）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 派生行为全等 | 回归 | 同一份报告 + 同一张图，`driftMarks` 出参与既有期望逐字段相等（`mark` / `reason` 逐条） | 回归 |
| 两条标记来源 | 回归 | `unfulfilledDeclaration` → `unfulfilled`、`suppressed[]` → `exempt`（既有断言复跑）；零报告 ⇒ 图原样返回 | 回归 |
| 注释换面 | 边界 | 经 `readFileSync` 读真实源文件自证：旧串「灰虚线」零命中、含「状态色」措辞（doc 与行为同批换面） | 修改 |
| 夹具补键 | 边界 | 图夹具 `relations[]` 补 `types: []` 后既有断言逐条不变（`tsc` 强制字段面，漏补即红） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：纯函数 + 内存夹具；注释自证只读真实源文件 | 全部用例 |

### packages/desktop/src/views/architecture/components/graph/node-relation-graph.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

同属 `Desktop.Views.Architecture` 的文件级单元（入口未声明 ⇒ 降级）。`node-relation-graph.tsx` 的 `toEdges` 是两条通道的**唯一组合点**，其断言面落在既有的画布集成测试 `architecture-panel.test.tsx`（该文件已持 `NEUTRAL` / `UNFULFILLED` / `CROSS_KIND` 三个边样式常量与 `archi-edge-label` 断言）。两处组合（`curve` / `straight`）**同批**改，只改一处会留下「颜色已换、虚线仍由标记给」的半态。

#### 待测功能

- `toEdges() 曲线分支: stroke: edgeVisual(mark).stroke + strokeDasharray: granularityDash(relation) ?? undefined`
- `toEdges() 直线分支: 同两通道`
- `线形三态: 纯 types ⇒ 虚线 '6 4'；apis 非空 ⇒ 实线；两者皆空 ⇒ 实线`
- `颜色四态与状态色: unfulfilled ⇒ var(--fail)、exempt ⇒ 灰实线（无 strokeDasharray）`
- `选中加粗与 data.apis: 中点标记仍只列 apis（纯 types 边零标记）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 纯 `types` 边虚线 | 正向 | 图里一条 `apis: []` / `types: ['A']` 的边 ⇒ `style.strokeDasharray === '6 4'`、`style.stroke === 'var(--chart-2)'` | 新增 |
| `apis` 边实线 | 正向 | `apis: ['X']`（`types` 空 / 非空两种）⇒ `strokeDasharray` 缺省 `undefined` | 新增 |
| 两清单皆空实线 | 边界 | `apis: []` / `types: []` ⇒ 实线 + 状态色（不是隐形、不是删除，只是不再用形状表达未声明粒度） | 新增 |
| 两通道正交 | 边界 | 同一 `mark = 'unfulfilled'`：`apis` 非空 ⇒ `{ stroke: 'var(--fail)', strokeDasharray: undefined }`；纯 `types` ⇒ `{ stroke: 'var(--fail)', strokeDasharray: '6 4' }`（线形不随状态、颜色不随线形） | 新增 |
| `toEdges` 两处组合（curve / straight） | 正向 | 跨区边（`incoming` / `outgoing` ⇒ `type: 'curve'`）与分区内部边（`relations.inside` ⇒ `type: 'straight'`）各取一条纯 `types` 关系 ⇒ 两条边都同时带 `stroke` 与 `strokeDasharray: '6 4'`（只改一处即留下「颜色已换、虚线仍由标记给」的半态） | 新增 |
| 四常量拆两维 | 修改 | 既有 `NEUTRAL` / `UNFULFILLED` / `CROSS_KIND` / `EXEMPT` 拆成 stroke 与 dash 两维；`UNFULFILLED.stroke` 改 `var(--fail)` 且不再带 `dasharray: '6 4'` | 修改 |
| `exempt` 仍灰实线 | 回归 | `exempt` ⇒ `stroke: var(--muted-foreground)` + 无 `strokeDasharray`（既有「灰实线（无 dasharray）」断言随调色换面，语义保留） | 修改 |
| 中点标记仍只列 `apis` | 回归 | `archi-edge-label` 的数量 == `apis` 非空边数；纯 `types` 边的 `data.apis` 为空且零标记点 | 回归 |
| 选中加粗两分支一致 | 回归 | 选中边 `strokeWidth === 2`，`curve` / `straight` 两分支同判 | 回归 |
| 点击与分区渲染不变 | 回归 | `onEdgeClick` / `onNodeClick` 载荷、`toNodes`、分区渲染逐字不变 | 回归 |
| `relation()` 夹具补 `types` | 边界 | 画布夹具的 `relation()` 补 `types`（空数组的七字段形态）后既有边样式 / 标记断言逐条不变（`ArchiRelation` 字段面的编译随动，漏补即 `tsc` 红） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿本文件既有的 `vi.mock` 替身（进程边界 IPC） | 止住取数、断言零 invoke |
| 无（渲染面） | 真实 `@xyflow/react` 渲染与真实 `edgeVisual` / `granularityDash` 组合，边样式经真实 DOM 的 `style` 断言 | 全部边样式用例 |

### packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts -> packages/desktop/src/views/architecture/components/graph/use-relation-graph.test.ts

同属 `Desktop.Views.Architecture` 的文件级单元（入口未声明 ⇒ 降级）。**本文件是新增测试文件**（`design.md` 变更清单明写唯一新增路径归测试相位）。现状 `weight` 是死字段（`apis.length + 1`，零读取）且 `strength(0.9)` 是常量 ⇒「给 `types` 半权」必须**同时接线并归一化**（D-7）。断言口径按 design Q-4：坐标可复现（固定 tick 数 + 确定性初值），但断言收在「相对距离 / 逐值相等」而非绝对像素基线。

#### 待测功能

- `useRelationGraph(): weight = apis.length + types.length * TYPES_WEIGHT + 1（TYPES_WEIGHT = 0.5）`
- `useRelationGraph(): 归一化后接 forceLink.strength（0.9 * weight / maxWeight，最高权重才 0.9）`
- `useRelationGraph(): distance 不动（CHILD_NODE_GAP * 2）、其余力（charge / collide / x / y）不变`
- `ChildLink: 私有 SimulationLinkDatum & { weight }（strength accessor 的形参承载）`
- `useRelationGraph(): 零清单 / 单边 / 空图不抛错（Math.max(1, …) 兜底）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 半权等价（确定性相等） | 正向 | 同一焦点两条出边：A→B `apis: ['X']`（权重 2）与 A→C `types: ['Y','Z']`（权重 2）⇒ B / C 到 A 的距离逐值相等（2 个类型名 == 1 个 API 名的权重） | 新增 |
| 半权弱于全权 | 正向 | 同图把 C 改成 `types: ['Y']`（权重 1.5 / 最大 2 ⇒ 强度 0.675）⇒ C 到 A 的距离 > B 到 A 的距离 | 新增 |
| 逐链接强度（非恒定） | 边界 | 同一图内两条权重不同的边 ⇒ 两子节点到源节点的距离不相等（若 `strength` 仍是常量 0.9，两距离必须相等）——即 `ChildLink` 的 `weight` 确实进了 accessor；同时链接对象仍带 `source` / `target`，力导连线零丢边 | 新增 |
| 自归一化上界 | 边界 | 图里唯一一条边，`apis` 从 1 项加到 3 项 ⇒ 权重与 `maxWeight` 同倍变化、强度恒 0.9 ⇒ 子节点坐标逐值不变 | 新增 |
| 零清单权重 | 边界 | `apis: []` / `types: []` 的边 ⇒ `weight == 1`、不抛错、坐标 `Number.isFinite` | 新增 |
| 空关系 / 单元素 / 单边 | 边界 | `relations == []`、`elements.length == 1` ⇒ 返回单节点零边、不抛错（`Math.max(1, …)` 兜底） | 新增 |
| 超大清单 | 边界 | `apis` 100 项 ⇒ 不抛错、坐标有限（归一化把强度压在 `(0, 0.9]`，长边不把子元素拽散） | 新增 |
| `distance` 与其余力不变 | 回归 | `distance` 仍 `CHILD_NODE_GAP * 2`；`charge` / `collide` / `x` / `y` 的 strength 逐字不变（源码自证 + 既有坐标基线） | 回归 |
| 作用域仅聚焦卡片内部 | 回归 | 入 / 出边列（`GraphZone` 之外的竖直排布）坐标不受权重影响；`RelationGraphContext` / `GraphZone` / `NeighborhoodRelations` 形状逐字不变 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：真实 `d3-force` 跑固定 tick（既有 `runForceSimulation` 的确定性口径）⇒ 坐标可复现；不替身 `forceLink`（替身会让「半权接线」不可判——权重断在 accessor 上就无法证明它进了力导） | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx -> packages/desktop/src/views/architecture/components/dashboard/relation-info.test.tsx

同属 `Desktop.Views.Architecture` 的文件级单元（入口未声明 ⇒ 降级）。本章承接 AC-6 的全部可判面：段序、两组清单、两种新空态、零 invoke。取数前置**不在本文件**（`architecture-dashboard.tsx` 仍按 `apis.length > 0` 决定是否传边给 `useArchiRelation`，零 diff）⇒ 两个新空态天然零 invoke。

#### 待测功能

- `RelationInfo(): 八段固定序（① 关系 + 徽标 → ② 说明 → ③ 声明 API → ④ 声明类型 → ⑤ 实际使用 → ⑥ 两桶 → ⑦ 命中点 → ⑧ 模型）`
- `RelationInfo(): ③ 声明 API 沿用 archi-relation-declared；④ 声明类型新增 archi-relation-declared-types；两段独立、空显「—」、互不充抵`
- `RelationInfo(): 空态① 未声明依赖粒度（选填）——apis 与 types 皆空，testid 沿用 archi-relation-undeclared`
- `RelationInfo(): 空态② 仅声明类型依赖（本期不取事实面）——apis 空 ∧ types 非空，新 testid archi-relation-types-only`
- `RelationInfo(): 纯 types 边零 invoke、不渲染事实四段`
- `RelationInfo(): apis 非空时五–八段逐字保留（实际使用 / 两桶 / 命中点 / 模型）`
- `RelationInfo(): state.detail === null 时声明两段仍按图载荷渲染`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 八段固定序 | 正向 | 健康详情下按 DOM 先后逐段在场（关系 / 标记 / 说明 / 声明 API / 声明类型 / 实际使用 / 两桶 / 命中点 / 模型）；既有「七段固定序」用例标题与段数随动 | 修改 |
| 两组声明清单并列 | 正向 | `relation.apis = ['A','B']` / `relation.types = ['T']` ⇒ `archi-relation-declared` 显 `A, B`、`archi-relation-declared-types` 显 `T`（各自只读自己那张清单，零取数） | 新增 |
| 空清单显「—」且不塌段 | 边界 | `apis = []` / `types = []` 两种 ⇒ 对应段仍渲染、内容「—」；一非一空时两段都在（MUST NOT 因另一张非空而隐藏本段） | 新增 |
| 两清单皆空 ⇒ 空态① | 边界 | `apis = []` ∧ `types = []` ⇒ `archi-relation-undeclared` 在场、文案「未声明依赖粒度（选填）」；事实四段零渲染 | 修改 |
| 仅 `types` ⇒ 空态② | 边界 | `apis = []` ∧ `types = ['T']` ⇒ `archi-relation-types-only` 在场、文案含「本期不取事实面」；`archi-relation-undeclared` 零命中（两态互斥可判） | 新增 |
| 纯 `types` 边零 invoke | 异常 | 事实段未渲染 ⇒ IPC 替身 `invoke` 零调用（零 `archi_relation`），声明两段仍渲染图载荷 | 新增 |
| `apis` 非空时事实四段 | 回归 | 实际使用 / 两桶 / 命中点 / 模型四段逐字不变（含两桶占位「—」、命中点原文序、模型段路径 + 行号） | 回归 |
| 空态优先级不变 | 回归 | 失败 > 豁免 > 两清单皆空 > 仅 types > 取数中 > 四段事实；`error` / `exempt` / `loading` 三个分支的 testid 与文案逐字保留 | 修改 |
| `state.detail === null` | 边界 | 详情未取回时声明两段仍按图载荷渲染、`archi-relation-used` 显「—」（既有「声明零取数」用例随动） | 回归 |
| 超长名字与特殊字符 | 边界 | 1001 字符 / emoji / `<b>` 类型名在「声明类型」段原样渲染且不解析为 HTML（既有用例扩到 types 段） | 修改 |
| `relation()` 夹具补 `types` | 边界 | 夹具补 `types` 后既有断言逐条不变（`tsc` 强制字段面，漏补即红） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿本文件既有 `vi.mock('@tauri-apps/api/core')`（进程边界 IPC，`vi.hoisted` 计数替身） | 零 invoke 判据、模型段查看 |
| 无（渲染面） | 真实 `render` / `within` / `getByTestId`，真实 `NameSection` 与 `FileViewerDrawer` 组合 | 段序、空态、清单内容全部用例 |

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src-tauri/src/bindings/mod_test.rs

**粒度判定**：模块 `Desktop.GeneratedBindings` 的入口读数为 `entry = "none"`（`absence = disabled`，明说无入口）+ 无接口定义 ⇒ **文件级**。生成物 MUST NOT 手改、同目录无测试约定 ⇒ 测试面取「生成物的公开导出」（`ArchiRelation` 类型投影与 `commands` 包装），断言落在**唯一读它的既有守卫** `src-tauri/src/bindings/mod_test.rs`（`生成物_关系与详情字段面` 与新增的 zod 侧同向用例）。**登记在案**：该文件属 `Backend.Shell` 的测试面、不在 `design.md` 的六个模块分组与 `### 无归属` 段，但已由 proposal「变更范围 - 测试文件」表逐条登记（字段序断言六 → 七 + `types: string[]` 出线 + zod 侧新用例），AC-2 / AC-10 双钉「它不是零 diff 文件、四份清单计数与首尾锚不变」，`design.md` D-14 固化处置、Q-1 已关闭 ⇒ 实现期 MUST NOT 把它当误改而漏修。

#### 待测功能

- `ArchiRelation（出线投影类型，生成）: 字段面七项、types: string[] 末位、与 Rust DTO 同向`
- `commands（生成的命令包装）: 零变化（九命令、零新增 DTO 类型）`
- `bindings.zod.ts: zod 侧 ArchiRelation 含 types（tsc -p tsconfig.zod.json 过，零手改）`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 字段序断言随动 | 正向 | `生成物_关系与详情字段面` 的字段向量由六项改 `["from","to","description","mark","reason","apis","types"]`；`types: string[]` 出线为非可选数组（既有注释「六字段、apis 末位」随动改七字段、types 末位） | 修改 |
| `ArchiRelationDetail` 字段面不变 | 回归 | 同用例的 detail 断言（字段集 / 字段数 / `declared` 仍只 `apis`）逐字不变 | 回归 |
| 四份清单计数与首尾锚 | 回归 | 命令清单 / DTO 类型清单的计数与首尾锚逐字不变（零新增命令、零新增 DTO 类型；重导只扩既有类型字段面） | 回归 |
| zod 侧同步（`生成物_zod关系schema含types且详情零types键`） | 正向 | `ArchiRelationSchema` 含 `types` 字符串数组项、`ArchiRelationDetailSchema` 零 `types` 键；生成后 `tsc -p tsconfig.zod.json` 零错（生成物零手改，提交前人工核对 diff） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：读真实生成物文本（`include_str!` / 相对 `CARGO_MANIFEST_DIR` 读盘）+ 真实清单派生；不替身生成物（替身会让「生成物与 DTO 同向」不可判） | 全部用例 |

---

## 不可测试项

1. **`packages/desktop/package.json` 的版本行（`0.7.42` → `0.7.43`，AC-11）**：全仓无版本号断言（版本纪律的核对面是 `git diff`：`package.json` patch +1、`src-tauri/Cargo.toml` crate 版本行逐字不变、`tauri.conf.json` 经 `"version": "../package.json"` 跟随）。该行属版本纪律字段，无单元测试落点（`design.md` 的 `### 无归属` 段首行即此文件）。
2. **两份模块文档（`.dev-team/architecture/models/Backend/Core/Archi.md`、`.../Desktop/Views/Architecture.md`，AC-11）**：纯散文、零判据读者，核对口径是人工复核五处换面（承载理由 / 不变量 / 部件地图 / 画布两通道 / 面板八段与取数纪律 / 力导权重）与「MUST NOT 列导出名 / 接口名」两条纪律；无单元测试落点（`### 无归属` 段后两行即此两文件）。
3. **`specs/` 四本 delta 的形态（AC-9）**：能力目录恰 4 个、MODIFIED 块为基线整段拷贝后改、`### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`；本工作树实测 9 条 requirement——model 3 / canvas 2 / agent 3 / orchestration 1，场景数 45 / 15 / 21 / 8）、每能力目录含 `## Module Contract`、`<!-- SLOT-* -->` 占位**零残留**（回溯项已闭关：`specs/**` 全文 `grep 'SLOT-'` 零命中）—— 规格文本形态核对，本仓无对应测试目标，核对面为人工逐条对拍。
4. **两处纯夹具随动（`hooks/use-archi-graph.test.ts` 与 `components/model-info.test.tsx`）**：其被测源码（`hooks/use-archi-graph.ts` / `components/model-info.tsx`）本变更零 diff，唯一变更是 `relations[]` / `relation()` 夹具补 `types: []`（`ArchiRelation` 字段面的编译随动，`tsc` 强制）。不产生设计用例；若实现期漏补，`tsc` 当场红。
5. **AC-10 的仓库与工作区读数面**：`git diff --name-only` 逐目录核对（`scan/**` / `drift/**` / `relation.rs` / `api/**` / `tests/corpus/drift/**` / `vocabulary_test.rs` / `architecture-dashboard.tsx` / `relation-edge.tsx` / `use-archi-relation.ts` / `types/dto.ts` / `commands/archi/**` / 14 份角色 prompt）、`archi_drift` 复跑读数（54 元素 / 142 关系 / `structuralErrors` 空 / `status = warnings` / `passed = true` / `modelHash` 不变）、`openspec/specs/**` 基线零 diff —— 均为仓库读数，非单元测试面。其中 `ArchiDriftKind::ALL` == 8 / `FixScope::ALL` == 9 / 六组封闭词汇与 `drift` 闸门由 `Backend.Core.Archi` 章的「封闭词汇与零改动面」回归行承接，四份清单计数由 `bindings/mod_test.rs` 章承接。
6. **接口定义与 archi 生成物的零写入（AC-11）**：`models/**/*.schema.json` 零 diff（`Archi` / `ArchiRuntime` / `Architecture` 三份全在盘、`types` 不进任何 op 签名）、`.i.rs` / `.i.ts` 零字节变化、零 `archi_generate` 调用 —— 生成物与生成物读数**不进本相位取数面**（归测试生成相位），核对面为 `git status` / `git diff`，无单元测试落点。
7. **入口未声明的三个模块（`Backend.Infra.AgentRuntime` / `Backend.Core.Orchestration` / `Desktop.Views.Architecture`）**：`archi_module` 实测 `resolvedEntry.absence = undeclared`（另有三条 `apiEntryMissing` warn）。故模块级测试单元不可判、已按**文件级（被迫降级）**出章、零模块级章节；**建议上游补 `entry` 声明**（降级是合法状态、不是终态；本相位 MUST NOT 自行补模型声明）。
8. **两个文件级模块的接口定义缺失/留白**：`Backend/Infra/AgentRuntime.schema.json` 不在盘；`Desktop/Views/Architecture.schema.json` 在盘但留白（零 op / 零具名类型）。两模块因此无契约面，`#### 待测功能` 退回 `design.md` 的「公共函数 / API」与「类型定义」子表（`Backend.Infra.AgentRuntime` 的公共函数子表被 design 明写整段省略，故只取「修改文件」与「类型定义」两表）。AC-5 / AC-6 未要求接口协议 ⇒ 该缺失不构成 fail 面；`types` 不进任何 op 签名（AC-11 的 `.schema.json` 零写入），不在检查工具一侧转交。
9. **`gen` 侧销账（已关闭，记录在案）**：`packages/desktop/src-tauri/src/bindings/mod_test.rs` 的 `生成物_关系与详情字段面` 断言 `ArchiRelation` 恰六字段，`types` 入场后必红。该随动现由 proposal「变更范围 - 测试文件」表逐条登记、AC-2 / AC-10 双钉（「不是零 diff 文件」+「四份清单计数与首尾锚逐字不变」）、`design.md` D-14 固化处置（Q-1 关闭），本设计在「`bindings.ts -> mod_test.rs`」章承接全部三行（字段序六 → 七 / zod 侧新用例 / 清单计数回归）⇒ **原「销账缺口」不成立、无待回填项**。该文件属 `Backend.Shell` 的测试面、不进本 change 的六个模块分组，故挂在该章而非独立章节。
10. **AC-11 的测试文件清册与落点（回溯项已闭关，记录在案）**：proposal「变更范围 - 测试文件」表已补齐六行（`.../core/archi/src/lib.rs` + `lib_test.rs`、`.../infra/archi/src/lib.rs` + `lib_test.rs`、`.../infra/agent/src/sdk/mount_test.rs`、`.../infra/agent/src/compose_test.rs`），并在表下「落点偏离说明」校正 `parse/toml_test.rs` 为**零 diff**（解析面用例落新增 `core/archi/src/lib_test.rs`）——与本设计「`Backend.Core.Archi` 章落点」「`archi_tool.rs` / `mount.rs` / `compose.rs` 三章同在『测试文件』表内」逐条对齐。核对面为 proposal 文本 + `git status --porcelain`（表外文件先按 delta 逐条对照，delta 未要求才判误改），无单元测试落点。
