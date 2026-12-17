# 提案: design-legacy-file-mode-takedown

> **变更**: design-legacy-file-mode-takedown（explore 标题「设计环节 legacy 文件模式能否下线」）
> **日期**: 2026-12-17
> **状态**: draft（requirement 轮）
> **来源**: 本 change 目录 `explore.md` 全篇（§0 结论摘要与决策表 / §2 现状 / §3 落点地图 / §4 射程 / §5 冷启动缺口 / §6 判据句打架 / §7 无归属锚点 / §8 coverage 纪律 / §9 前置准备清单）。explore 的 `crates/...` 路径均相对 `packages/desktop/src-tauri/`。架构盘点经 `archi_resolve` / `archi_detail` 取模型声明值（55 元素 / 49 带 `path`，非 legacy 模块模式），锚点落 `Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow` 三模块。
> **性质**: **规则下线 + 冷启动补口轮**——批一改 `archi` 写面与 agent 写工具的目录缺席语义（唯一运行期改动，改法 A 局部）；批二删 9 份 prompt 的 legacy 分支与 spec / 测试断言（纯文本）。两段同 change 内先后生效（批一 → 批二），同批提交。

---

## 问题

1. **legacy 文件模式是「范围双模式」的另一半，也是无模型工作区的唯一出口**。`proposal.md` 的「变更范围」二选一：有架构资产走模块模式（`### 涉及模块`）、无架构资产走 legacy 文件模式（`### 实现文件` / `### 测试文件` / `### 不要修改` + 「无架构资产，legacy 文件级范围」）。而无 `.dev-team/architecture` 的 workspace 是合法冷启动态——多个 spec 明说「空模型不是错误」「模型目录缺席是合法起点」、`archi_resolve` 空模型返回 `Ok`（`elements=0` / `withPath=0`、全部 `matches[].element = null`）、`initialize` 的 archi-check 空模型是 `Skipped`（不拦）。legacy 就是这类工作区的唯一逃生口，下线它必须先回答「空模型工作区走哪条路」。
2. **`archi_element` 写面不代建模型目录——冷启动只差「目录在场」这一寸**。空模型目录（在但为空）+ 单段 FQN + 显式 `file` + `create=true` 已 `Ok`（`edit/mod_test.rs` 的 `空白与不存在root均err` 钉住）；目录缺席 ⇒ `check_target` 的 `dir.is_dir()` 拒 `TargetInvalid`「…不存在（写面不代建目录）」；`commit` 直连 `write_atomic` 也要求父目录在场（`sdk/atomic.rs`「父目录缺失即 Err」）。冷启动的第一个元素只能是单段 FQN + 显式 `file` + `create=true`（多段 FQN 先撞 `ParentMissing`；省略 `file` 撞「单段 FQN 无父元素——新建必须给出 file」）。实测（explore §5.5）：warnings 对冷启动不是墙——空模型 + `module` + 在盘 `path` 只剩 `docMissing`（文案指向 `archi_contract(action = "bootstrap")`）；唯一的墙是目录缺席。
3. **判据句 / spec / explore 三处口径打架**。prompt `proposal-planner.md:16` 的「先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则」↔ spec `desktop-phase-prompts/spec.md:115/:218`「模式判定读 `coverage` / `gaps.unowned` 事实（**MUST NOT** 再以「元素列表里有无 `path`」推断）」↔ explore §十二三分支。一个句子捆了四件事：读数打架 / 判据自己冗余（`elements == 0 ⇒ withPath == 0`）/ 词不对物（判据点名的其实是「冷启动」，prompt 一律叫 legacy）/ `coverage` 引用纪律 spec 与测试已不一致（spec 禁用表列 `coverage`，prompt `:41` 却真写着 `coverage / gaps` 事实，测试 `:6428` 注释已明文开豁免、`repeated` 数组本就不含它）。
4. **无归属锚点的去向打架（冷启动是放大器）**。`proposal-planner.md` 16 行末句 + 43 行说无归属 → 风险；42 行却说「或显式标为新增并给出父元素与 `kind`」——同一份无归属锚点两种处置；而 0.7.73 explore 的原意是「锚点无主 → 新增元素」。冷启动时 `matches[].element` 全为 `null`、「映射到模块」的字面路径全线不通，唯一出口是「显式标为新增」却没人给它让路；「给出父元素」在顶层无父（冷启动首元素只能单段 FQN）；43 行末句「MUST NOT 新建元素」在冷启动成死循环（没有既有模块可判覆盖）。
5. **三层锚点环：一处改、多处跟**。每删一句 prompt 的 legacy 分支，至少 1 条 `phase_table_test.rs` 断言 + 1 句 `desktop-phase-prompts/spec.md` 绑定它——9 份 prompt（约 26 行 `legacy`）+ spec 约 13 行（另 115/218 模式判定句、91/144 `coverage` 禁令）+ 测试约 15 处断言。`legacy` 一词同名两套（legacy change 记录 `ChangeRecord.worktree = None` 与 legacy 文件模式），残留校验必须用三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`），泛搜 `legacy` 会误伤。
6. **legacy 分支已开始腐烂，且近期全部走模块模式**。`dev-design-planner` 的「模块分组 / 无归属」段与 `dev-design-evaluator` D10 的「**两种模式**下……模型已声明入口的模块必须写出该入口」是无条件写在两种模式上的——但 legacy 的前提是「工作区没有模型」，此时「模型已声明入口的模块」不存在。另一方面 2026-12-07 起 6 个 change 的 proposal 全部用 `### 涉及模块`、`### 实现文件` 零命中——双模式可以收。

---

## 提案

一句话：**下线「范围双模式」的 legacy 文件模式（整链 9 份 prompt + 1 份 spec + 约 15 处测试断言），并补上它下线后无模型 workspace 的唯一出口——冷启动建模型：`archi_element` 写面在 `create = true` 时自动建出模型声明目录（改法 A：`check_target` 放行 + `commit` 写盘前建目录），让空模型 workspace 的第一个元素经工具就能写出来。**

分两段同 change 落地（先批一后批二，同批提交）：

| 段 | 内容 | 性质 |
|---|---|---|
| 批一 · 冷启动建模型 | `archi` 写面 `check_target` 的「模型声明目录缺席」拒绝只在 `create == false` 时生效；`sdk/archi_tool.rs::commit` 在 `write_atomic` 前 `create_dir_all` 目标文件父目录；`archi-knowledge.md` 补冷启动句；`mount.rs` 的 `file` / `create` 参数描述补句；测试与体量锚随动 | 唯一运行期改动（小改 3 处） |
| 批二 · legacy 文件模式下线 | 9 份角色 prompt 的 legacy 分支全删（26 行 `legacy`）；`desktop-phase-prompts` spec 约 13 行 + 模式判定句 + `coverage` 禁令随动；`phase_table_test.rs` 约 15 处断言随动 | 纯文本 + 断言 |

决策（explore §0）：

| # | 决策 | 状态 | 取值 |
|---|---|---|---|
| D1 | 空模型工作区出口 | 默认假定（待裁） | **A1 冷启动建模型**（写面代建目录，改法 A） |
| D2 | 下线射程 | 默认假定（待裁） | **整链 9 份 prompt**（proposal → design 族 → test-design → code-review） |
| D3 | 「模式」概念存废 | 默认假定（待裁） | **模式概念一起删**：`### 涉及模块` 成 proposal 固定章节；R2 改为「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；`proposal-planner` 的「模块模式下，」前缀去掉 |
| D4 | 判据句 / spec 口径打架 | **已裁** | **直接删**（`withPath` 判据句 + `:5347` needle），不对齐 coverage |
| — | 本仓既有数据 | **已裁** | 不碰既有架构数据、不做数据修复、不迁移 legacy change 记录（发布后对新 workspace 生效） |
| — | 交付形态 | **已裁** | 单个变更两段（批一 → 批二，同 change 内先后生效） |

**被拒备选（对照）**：

- **D1 的 A2 前置拦截**（`create` / 开相报错 + 引导先建模型）：需新增拦截点（`initialize` 的 archi-check 空模型是 `Skipped`、不拦，要在别处加），且断掉「空模型合法起点」的既有口径——不取。
- **D1 的 A3 不在支持范围**（只服务有架构模型的仓）：零代码，但产品上要接受「无模型 workspace 不能用」，与多个 spec 的「空模型不是错误」口径冲突——不取。
- **D2 的 ① 单相位 / ② 设计族**：① 不成立（proposal 仍双模式，design 的 legacy 分支删不掉）；② 半套（code-review 的 C8 / C9 还引用 proposal「实现文件」）——取 ③ 整链。
- **D3 的「只删 legacy 分支、留『模块模式』称谓」**：prompt 仍讲「模块模式」但另一模式已不存在，语义空转——取「模式概念一起删」。
- **D4 的「先对齐 coverage」**：要对齐得把顺序改成「先提锚点 → 一次 resolve → 再读 coverage / gaps.unowned」，而这套模式判定在批二整体消失，推倒重来等于白改——取「直接删」。
- **改法 B（全局改 `write_atomic` 让它代建父目录）**：会反转壳层配置写面的公共语义（`src/commands/atomic_test.rs:65–73` 的「父目录缺失 ⇒ Err」两条断言）——取改法 A（局部：`check_target` + `commit`）。
- **D5（改首建 `noPath` 文案）**：可选、独立裁决，本变更不做。

要点：

- **改法 A（局部）而非改法 B（全局改 `write_atomic`）**：`check_target` 的 `dir.is_dir()` 只在 `create == false` 时拒（`TargetPlan` 可加 `make_dir` 语义）；`commit`（`sdk/archi_tool.rs`）在 `write_atomic` 前 `create_dir_all(file.parent())`（失败文案「目录创建失败（路径）：错误」，对齐 `api_artifacts.rs`）。`sdk/atomic.rs::write_atomic` 的「父目录缺失即 Err」纪律不动——壳层配置写面（`src/commands/atomic.rs`）与 `src/commands/atomic_test.rs:65–73` 的断言不受影响。
- **谁有权建目录 = 谁有权写模型**：`model_write_lock` 锁的是 `**/graph/model/**` 文件 glob，新建目录落同一模式内，不需要新规则；`ProtectRules::evaluate_target` 是纯字符串判定、不碰盘（零改动）。
- **冷启动首元素形态（既有约束，不改）**：首个元素只能单段 FQN + 显式 `file` + `create = true`——多段 FQN 先撞 `ParentMissing`（祖先须显式声明，不引入「自动补声明祖先」语义）；单段 FQN 省略 `file` 撞 `TargetInvalid`。`archi-knowledge.md` 补冷启动句（否则骨架的「MUST NOT 手拼 TOML」在冷启动是死路）；`mount.rs` 的 `file` / `create` 描述补「模型声明目录不存在时也自动建出」。
- **warnings 对冷启动不是墙**：空模型 + `module` + 在盘 `path` 只剩 `docMissing`（文案正好指向 `archi_contract(action = "bootstrap")`）；首个 `package` 无 path 的 `noPath` 文案「纯分组容器请改 composite」是噪声（D5 候选，本变更不动）。
- **无归属锚点（`coverage.unowned` / `gaps.unowned`）是候选新模块**：显式标为新增并给 `kind` 与预期 `path`（嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；模型已有元素时，新文件 / 新目录才先判覆盖、落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；只有未定拓扑才写入「风险」。
- **判据句直接删（D4）**：`model.elements` 为 0 或 `withPath` 为 0 即 legacy 整句随批二删空（`archi_resolve` 的响应结构不动，`model.withPath` 是契约字段）；不做「对齐 coverage」的过渡改写（批二之后无模式可判）。
- **`coverage` 从引用纪律禁用表移出**：`coverage` / `gaps` 是全局视角句的指定读数，不属「复述工具响应字段」之列；测试侧 `repeated` 数组本就不含 `coverage`——spec 对齐测试（测试不动）。
- **模式概念一起删（D3）**：`### 涉及模块` 从「二选一之一」变 proposal 固定章节；`proposal-evaluator` R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」、R11 同步；`proposal-planner` 的「模块模式下，」前缀四条去掉、标题去「模块模式」。

**明确不做**：

- 不碰本仓既有架构数据、不做数据修复、不迁移 legacy change 记录 / `openspec/changes/archive` 里的 legacy 形态 proposal（用户已裁）；
- 不动 `ChangeRecord.worktree = None` 那套 legacy 记录语义（orchestration / store / archive 跳步）——与本问题同名不相关；
- 不对齐 Step 1 的 coverage 判据（D4 直接删）；
- 不改 `sdk/atomic.rs::write_atomic`（改法 B）与壳层配置写面；
- 不改 `archi_resolve` 响应结构（`model.withPath` 是契约字段，照旧）；
- 不引入「自动补声明祖先」；不改首建 `noPath` 文案（D5 候选）；
- 不改模型拓扑（零新元素、零新边）；不改 IPC / DTO / 前端；不改 capability 清单、不删 spec。

---

## 能力

### 新增能力

- 无（全部为既有能力的增量）

### 修改的能力

- **desktop-phase-prompts** — ADDED「范围单形态（legacy 文件模式退役）」（9 份 prompt 全链去 legacy；`proposal-evaluator` R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」；code-review C8 / C9 收成单权威；模式概念一起删；判据句直接删；无归属锚点改候选新模块；`coverage` 从禁用表移出；三串精确残留校验零命中；`phase_table_test.rs` 约 15 处断言随动）；MODIFIED 4 条既有 requirement（「14 个静态角色知识文件清单」「桌面端特性适配（迁移是改写非搬运）」「`design.md` 的模块层级与归属对齐」「测试单元粒度与测试文件落点由契约面与入口共同决定」）——删 legacy 分支与「模式判定」句、coverage 禁令对齐。既有 requirement 的其余判据逐字保留。
- **desktop-archi-model** — MODIFIED「模型写回原语族（元素 / 关系 upsert 与 delete）」：模型声明目录缺席时 `create = true` ⇒ 落点放行（目录与文件的建出归写盘消费面）、`create = false` ⇒ 仍 `Err`；新增 scenario「模型声明目录缺席按 create 分叉」。`EditErrorKind` 23 值面、`WriteOutcome` 形状零变化。
- **desktop-archi-agent** — ADDED「冷启动建模型（无模型目录的首元素写面）」（`archi_element` 在 `create = true` 且模型声明目录缺席时自动建出目录；`create = false` 仍拒；建目录失败文案点名；首元素形态约束既有；保护闸 / 写权锁零变化；`write_atomic` 不动）；MODIFIED「架构会话的系统知识注入」（工具面段补冷启动句 + 体量锚同批重冻、门限 9020 / 9209 不动）、「archi 写工具面（元素 upsert / delete 与关系 upsert / delete）」（`file` / `create` 描述补句 + 落盘单点补 commit 建目录语义）、「写工具的响应体与错误面契约」（E4 行的「目录缺席」改为仅 `create = false` 时拒）。

### 规格增量文件

- `openspec/changes/design-legacy-file-mode-takedown/specs/desktop-phase-prompts/spec.md`
- `openspec/changes/design-legacy-file-mode-takedown/specs/desktop-archi-model/spec.md`
- `openspec/changes/design-legacy-file-mode-takedown/specs/desktop-archi-agent/spec.md`

---

## 变更范围

**架构盘点（模块模式）**：`archi_resolve` 读数 = 模型 55 元素 / 49 带 `path`（非 legacy）；explore 锚点逐个映射（`archi_resolve(files = 锚点)`）：

| explore 锚点（`packages/desktop/src-tauri/`） | 元素 | 备注 |
|---|---|---|
| `crates/core/archi/src/edit/mod.rs` / `edit/mod_test.rs` | `Backend.Core.Archi` | via path；`mod_test.rs` excluded `**/*_test.rs` |
| `crates/infra/agent/src/sdk/archi_tool.rs` / `sdk/archi_tool_test.rs` / `sdk/mount.rs` / `sdk/mount_test.rs` / `src/archi-knowledge.md` / `src/archi_knowledge_test.rs` | `Backend.Infra.AgentRuntime` | via path |
| `crates/core/workflow/src/prompts/*.md`（9 份） / `write/phase_table_test.rs` | `Backend.Core.Workflow` | via path |

零无主锚点。

### 涉及模块

| 模块 FQN | 处理 | 预期 path（模型声明值） | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 改（批一）：`edit/mod.rs` 的 `check_target` 把「模型声明目录缺席」拒绝收窄为仅 `create == false`（`create = true` 放行；`TargetPlan` 可加 `make_dir` 语义，plan 层仍零文件系统写）；`edit/mod_test.rs` 两处「目录缺席应拒 + 不代建目录」断言反转 + 新增冷启动用例；`edit/mod.rs` 注释随动 | `./packages/desktop/src-tauri/crates/core/archi/` | 沿用：零新元素、零新边（1 出 / 3 入全沿用；不新增跨 crate 依赖） | 无（既有文档在盘，本相位不更新；无新建元素） | 受影响键：`EditErrorKind`（`TargetInvalid` 的「目录缺席」判据语义收窄）+ `plan_element_upsert`（行为：目录缺席 + `create = true` ⇒ `Ok`）；`WriteOutcome` / `EditError` 形状与 23 值面零变化；本相位不写 `.schema.json` |
| `Backend.Infra.AgentRuntime` | 改（批一）：`sdk/archi_tool.rs::commit` 在 `write_atomic` 前 `create_dir_all(parent)`（失败文案「目录创建失败（路径）：错误」）；`sdk/mount.rs` 的 `archi_element` `file` / `create` 描述补句；`archi-knowledge.md` 工具面段补冷启动句；`archi_knowledge_test.rs` 体量锚重冻（两处精确 `assert_eq!` + 两处门限文案；门限 9020 / 9209 与派生段 189 B 不动）；`archi_tool_test.rs` 随动；`sdk/atomic.rs` / `sdk/protect` 零改动 | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用：零新元素、零新边（8 出 / 1 入全沿用；建目录不新增跨 crate 依赖） | 无 | 受影响键：`tool_surface`（`archi_element` 参数 `file` / `create` 的 `description` 文本）；`write_atomic` 语义零变化；零 DTO / IPC 变化 |
| `Backend.Core.Workflow` | 改（批二）：9 份 prompt 的 legacy 分支全删（26 行 `legacy`）+ `proposal-planner` 判据句删 / 无归属锚点改候选新模块 / 「模块模式下，」前缀去 / 标题去「模块模式」+ `proposal-evaluator` R2 / R11 改判 + `code-review-evaluator` C8 / C9 收单权威；`phase_table_test.rs` 约 15 处断言随动（:5346 / :5347 / :5356 / :5357 / :6428） | `./packages/desktop/src-tauri/crates/core/workflow/` | 沿用：零新元素、零新边（2 出 / 4 入全沿用） | 无 | 受影响键：`phase_table`（`PhaseAgentSpec.prompt` 文本内容）；`checklist_entries` / `derive_verdict` 等零变化；装配式（`include_str!` 字面路径与角色表）不变 |

**关系变更**：无（`from` → `to` 集合逐条沿用；三模块零新元素零新边；不引入跨 crate 新依赖）。

**未归属锚点 / 待定拓扑**：

- `packages/desktop/package.json`（版本 patch +1，AGENT.md 版本纪律）——`archi_resolve` 映射 `element = null`（非源码文件），不属任何模块面，记入风险；不为此新建元素。
- `openspec/specs/desktop-phase-prompts/spec.md` / `desktop-archi-model/spec.md` / `desktop-archi-agent/spec.md` —— 规格面（openspec 语料），非源码锚点。
- `.dev-team/architecture/models/Backend/Core/Archi.schema.json` —— `EditErrorKind` 的 description 现含「目录缺席」；接口真值来自代码，本相位不写 `.schema.json`，下游登记相位同批更新。
- `crates/infra/agent/src/sdk/atomic.rs`（`write_atomic`）与 `src/commands/atomic.rs` / `atomic_test.rs`（壳层）——明确不动（改法 A）。

**待定（design 定稿）**：

- `TargetPlan` 是否加 `make_dir: bool` 字段，还是 `commit` 直接看父目录缺席即建（两形态语义等价）；
- 建目录失败文案的精确串（对齐 `api_artifacts` 的「目录创建失败（路径）：错误」族）；
- `create` 语义扩展的措辞（「文件不存在就新建（含建目录）」vs「目录缺席隐式建」）——explore §5.8 小口子 1；
- 冷启动句在骨架里的精确措辞与体量实测值（四数重冻，门限不动）；
- 首个 `package` 的 `noPath` 文案（D5 候选，默认不动）。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Shell` | 壳层命令面 / IPC / 绑定零改动；`src/commands/atomic.rs` 的 `write_atomic` 委托语义（父目录缺失 ⇒ Err）不得反转——改法 A 只在 agent 写工具 `commit` 侧建目录（`sdk/atomic.rs` 原样），`src/commands/atomic_test.rs:65–73` 两条断言保持绿 |
| `Backend.Core.Foundation` | 模型目录派生单点（`archi_graph_model_dir`）与工作区路径 / 运行环境布局派生零改动——建目录复用既有派生路径，不新增布局函数 |

---

## 验收标准

| ID | 变更实现 | 验收条件 |
|----|---------|----------|
| AC-1 | 批一 · 模型写面落点 | `check_target` 的「模型声明目录缺席」拒绝只在 `create == false` 时生效；目录缺席 + `create = true` + 单段 FQN + 显式 `file` ⇒ `plan_element_upsert` `Ok`（`created = true`、`changed` 覆盖给予字段）；plan 层零文件系统写；`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 多段 FQN `ParentMissing` / 单段 FQN 省略 `file` 的 `TargetInvalid` 逐字不变 |
| AC-2 | 批一 · 写面落盘 | `sdk/archi_tool.rs::commit` 在 `write_atomic` 前对目标文件父目录 `create_dir_all`（只到父目录一级、不越根）；失败文案「目录创建失败（路径）：错误」，MUST NOT 落为「写入临时文件失败」；`sdk/atomic.rs::write_atomic` 零 diff、「父目录缺失即 Err」语义不变（壳层 `src/commands/atomic_test.rs` 保持绿） |
| AC-3 | 批一 · 冷启动矩阵 | 目录缺席 + 单段 FQN + `file` + `create=true` ⇒ `Ok` 且目录建出（表头 `# <名>（1 元素 / 0 关系）`）；目录缺席 + `create=false` ⇒ `Err` `TargetInvalid`（含「不存在」+ 指路 `create = true`）零落盘；空模型目录（在但为空）⇒ 照常 `Ok`（既有）；多段 FQN 无父 ⇒ `ParentMissing`；单段 FQN 省略 `file` ⇒ `TargetInvalid` |
| AC-4 | 批一 · 保护闸 / 写权锁零变化 | `ProtectRules::evaluate_target` 与 `model_write_lock`（`**/graph/model/**` glob）判据与文案零改动；`parse_dir` / `graph_view` / `new_file_content` / `recount` / `write_atomic` 零改动；壳层 `src/commands/*` 零 diff |
| AC-5 | 批一 · 测试随动 | `edit/mod_test.rs` 两处「目录缺席应拒 + 不代建目录」断言反转（`create=true ⇒ Ok`）并补「目录缺席 + `create=false` ⇒ 仍 Err」；新增空模型 / 目录缺席冷启动用例（explore §5.5 的 A/B 场景转正）；`archi_tool_test.rs` / `mount_test.rs` 保持绿 |
| AC-6 | 批一 · 工具描述与知识骨架 | `mount.rs` 的 `archi_element` `file` / `create` 描述补「模型声明目录不存在时也自动建出（冷启动首个元素）」；`archi-knowledge.md` 工具面段补冷启动句（`archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素；句内零目录字面量，方位在程序追加段）；`archi_knowledge_test.rs` 两处精确 `assert_eq!` + 两处门限文案按重测值同批重冻（门限 9020 / 9209 与派生段 189 B 不动） |
| AC-7 | 批二 · 9 份 prompt 去 legacy | 9 份角色 md 零 `legacy 文件模式` / `### 实现文件` / `无架构资产`；`proposal-planner` 判据句（`model.elements` 为 0 或 `withPath` 为 0 即 legacy）删、无归属锚点改候选新模块（显式标为新增并给 `kind` 与预期 `path`；嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）、「模型已有元素时…MUST NOT 为其新建元素」限定、规则 bullet「模块模式下，」前缀去掉、标题去「模块模式」；`proposal-evaluator` R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」、R11 去 legacy；其余 7 份 legacy 分支逐句删；`implementation-*` / `test-gen-*` / `acceptance-evaluator` 5 份零 diff |
| AC-8 | 批二 · spec 文本随动 | `desktop-phase-prompts/spec.md` 按本方 delta 落地：约 13 行 legacy + `:115/:218` 模式判定句 + `:91/:144` `coverage` 禁令；4 条 requirement MODIFIED + 1 条 ADDED；`desktop-archi-model` / `desktop-archi-agent` delta 同步落地 |
| AC-9 | 批二 · 测试断言随动 | `phase_table_test.rs` 约 15 处 legacy 断言随句删 / 改；`:5347` needle 删；`:5346` 去「模块模式」；`:5356` 换新句定格；`:5357` 全局视角 needle 不动；`:6428` 注释去「模式判定与」；`repeated` 数组不动 |
| AC-10 | 批二 · 残留校验零命中 | 三串精确匹配全零：`git grep -n "legacy 文件模式" packages/desktop openspec/specs`、`git grep -n "### 实现文件" packages/desktop/src-tauri/crates/core/workflow/src/prompts`、`git grep -n "无架构资产" packages/desktop/src-tauri/crates/core/workflow`；不泛搜 `legacy`（legacy change 记录语义不算残留） |
| AC-11 | 范围与验证跑道 | 产品面 diff 限 `Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow` 三模块；模型拓扑零改动（零新元素、零新边）；`Backend.Shell` / `Backend.Core.Foundation` 零 diff；`cargo nextest run -p archi -p agent -p workflow` 全绿；`pnpm run -C ./packages/desktop check` 绿；`crates/core/archi/tests/golden` 若有语料确认未受「`create = true` 放行目录缺席」触动 |
| AC-12 | 版本与发布纪律 | `packages/desktop/package.json` `version` patch +1（一次 change 一次 bump）；`tauri.conf.json` 经 `../package.json` 跟随；`src-tauri/Cargo.toml` 不动；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单 |
| AC-13 | 同 change 先后顺序 | 批一（冷启动建模型）先于批二（legacy 下线）生效；同批提交不留中间态（-legacy 出口已删而第一个元素还建不出来 = 死路） |

---

## 风险

| 风险 | 影响 | 概率 | 缓解措施 |
|---|---|---|---|
| **D1 / D2 / D3 仍是默认假定（待裁）** | 若 D1 不取 A1（A2 前置拦截 / A3 不在支持范围），批一的代码改动与 AC-1..6 须重排；D4「直接删」的可删性也依赖 D1=A1（不是 A1 就得给无模型 workspace 留一句出口） | 中 | 提案按默认假定编排（D1=A1 / D2=整链 / D3 模式概念一起删）；用户裁定若改选，按「变更范围」重排——A2 另需新增拦截点、A3 零代码 |
| **中间态死路（批二先于批一）** | 无模型 workspace 的 legacy 出口已删而第一个元素还建不出来 | 中 | 同 change 同批提交 + 落地顺序批一 → 批二（AC-13） |
| **`legacy` 同名误伤** | 泛搜 / 误改 legacy change 记录语义（`ChangeRecord.worktree = None` 的 orchestration / store / archive 跳步、`workflow.json` 等） | 中 | 残留校验用三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`），不泛搜 `legacy`；「legacy change 记录」与「legacy 文件模式」在问题章正名 |
| **三层锚点环漏改** | 删一句 prompt 至少牵 1 条 `phase_table_test.rs` 断言 + 1 句 spec；漏改一处即测试红或 spec 双真相 | 中 | AC-7..10 成对清单 + 验证跑道（`phase_table_test` 全绿）；explore §3.3 行号表逐条对表 |
| **体量锚余量（783 B）** | 冷启动句若超余量 ⇒ `archi_knowledge_test` 红 | 低 | 门限 9020 / 9209 不动；超限压缩同段冗余表述（AC-6） |
| **首建 `noPath` 文案噪声（D5 候选）** | 首个 `package` 无 path 必然命中「纯分组容器请改 composite」——对真的首个包根是误导性文案 | 低 | 本变更不动文案；冷启动推荐 `module` + 在盘 `path`（只剩 `docMissing`，指向 `archi_contract(bootstrap)`）；D5 留后续独立裁决 |
| **建目录失败文案** | `create_dir_all` 失败若走 `write_atomic` 的「写入临时文件失败」不区分成因 | 低 | AC-2 要求独立文案「目录创建失败（路径）：错误」（对齐 `api_artifacts.rs`） |
| **冷启动首元素形态约束未写进工具描述** | agent 可能反复撞 `ParentMissing` / 「单段 FQN 必须给 file」 | 低 | AC-6 的两处随动同批：`file` / `create` 描述补句 + 知识骨架冷启动句 |
| **既有数据不动（用户已裁）** | 本仓既有 legacy change 记录 / archive 里的 legacy 形态 proposal 不迁移、不修；发布后只对新 workspace 生效 | 已接受 | 按裁定执行；`ChangeRecord.worktree = None` 语义不动；不做数据修复 |
| **未归属锚点：`packages/desktop/package.json`** | 版本 patch +1 不属任何模块面 | 低 | 按 AGENT.md 版本纪律；`archi_resolve` 映射 `element = null`，不为此新建元素 |
| **既有契约描述与本变更语义不一致** | `Backend.Core.Archi` 的 `EditErrorKind` description 含「目录缺席」 | 低 | 本相位不写 `.schema.json`（禁写）；已记入「未归属锚点 / 待定拓扑」，下游登记相位同批更新 |
| **`archi_check` 既有 warning（`Backend.Shell → Backend` 未声明依赖等）** | 与本变更零关联的既有债 | 低 | 不在此修；本变更零拓扑改动（`archi_check` 三元素无新增问题） |
