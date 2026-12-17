# 任务: design-legacy-file-mode-takedown

> **覆盖 design「变更清单」全部条目**：三模块（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`）+ 契约资产（`Archi.schema.json` 2 处 description 与 `lib.i.rs` 2 行 doc，**本设计相位已落**）+ 无归属（`packages/desktop/package.json` 版本行；本 change 规格增量 `specs/**` 为输入）。`### 禁止修改文件`（`Backend.Shell` / `Backend.Core.Foundation`）零改动。
>
> **阶段与依赖序（AC-13，批一 → 批二，同批提交）**：
>
> - **阶段一**（批一 · `Backend.Core.Archi` 落点判据收窄）解锁阶段二的语义闭环（`create = true` 放行 + `commit` 建出目录）。
> - **阶段二**（批一 · `Backend.Infra.AgentRuntime` 写盘消费面建目录）依赖阶段一；解锁阶段三的冷启动形态面。
> - **阶段三**（批一 · `Backend.Infra.AgentRuntime` 工具描述与知识骨架）依赖阶段一 + 二；**解锁批二**——批二删 legacy 出口之前，冷启动首元素必须已可写（不留中间态死路）。
> - **阶段四**（批二 · `Backend.Core.Workflow` 9 份 prompt 去 legacy）依赖阶段三；解锁阶段五（断言随动以改后的 prompt 文本为准）。
> - **阶段五**（批二 · 静态断言随动 + 残留校验 + 边界自查 + 版本交付）依赖阶段四；版本行归档时执行。
>
> **本相位只写实现 / 同批随动**：不写测试策略、不新增测试用例（空模型 / 目录缺席的冷启动用例归测试相位）。变更清单内的测试文件（`edit/mod_test.rs` / `archi_knowledge_test.rs` / `archi_tool_test.rs` / `phase_table_test.rs`）只做 AC-5 / AC-6 / AC-9 指定的**同批随动**（既有断言反转 / 断言随句删改 / 体量锚重冻）。不执行门禁（`cargo nextest run -p archi -p agent -p workflow` 全绿、`pnpm run -C ./packages/desktop check` 绿、`crates/core/archi/tests/golden` 语料确认归静态检查 / 测试相位）；本相位只做源码级自查（grep 零命中、读码复核、`git status --porcelain` 边界比对）。
>
> **关键约束（贯穿全部任务）**：
> ① 改法 A（局部）：`check_target` 的「模型声明目录缺席」拒绝只在 `create == false` 时生效；`commit` 在 `write_atomic` 前 `create_dir_all(file.parent())`；**`sdk/atomic.rs::write_atomic` 零 diff**（「父目录缺失即 Err」不变，壳层 `src/commands/atomic_test.rs:65–73` 两条断言保持绿）。
> ② `TargetPlan` 形状零变化（`{ file, fresh }`，不加 `make_dir`）；plan 层零文件系统写；`ProtectRules::evaluate_target` 与 `model_write_lock`（`**/graph/model/**` glob）判据与文案零改动（建目录在保护闸判定通过之后，拒绝时零副作用）。
> ③ 建目录失败文案 `format!("目录创建失败（{}）：{error}", parent.display())`，MUST NOT 落为「写入临时文件失败」。
> ④ 冷启动句句内零目录字面量（目录方位只在 `archi_knowledge.rs::build` 的程序追加段）；体量门限 9020 / 9209 与派生段 189 B 不动。
> ⑤ 批二残留口径 = 三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`），MUST NOT 泛搜 `legacy`（legacy change 记录 `ChangeRecord.worktree = None` 语义不算残留）；5 份 prompt 零 diff。
> ⑥ 契约与红线：`Archi.schema.json` 的 `properties` 45 键与 `$defs` 154 项零增删（`plan_element_upsert` 行处置 =「接口面留白 / 无可用契约（不在 schema op 键面）」，行为变化归 `$defs.ElementSpec.create` 与 `$defs.EditErrorKind.TargetInvalid` 的 description 承载，见 design「接口面三态」段的留白句）；生成物 `lib.i.rs` MUST NOT 手改；三份模块文档 / 模型声明（`.dev-team/architecture/graph/**`）/ `AgentRuntime.schema.json` / `Workflow.schema.json` 零 diff；零拓扑（零新元素、零新边）；零 IPC / DTO / 前端 / `bindings:export`。
> ⑦ D4 = 判据句直接删（不对齐 coverage，`archi_resolve` 响应结构不动）；D5 = 首个 `package` 的 `noPath` 文案默认不动（本变更不做，留待后续独立裁决）。

## 阶段一：批一 · Archi 落点判据收窄（`Backend.Core.Archi`）

- [x] 契约资产核对（**本设计相位已落**，MUST NOT 手改生成物）：`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 的 `$defs.EditErrorKind.TargetInvalid.description` =「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」与 `$defs.ElementSpec.properties.create.description` =「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」在位（`properties` 45 键：9 op + 36 类型导出；`$defs` 154 项，零增删）；生成物 `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` 的 2 行 doc 与 schema 同版（`archi_check` 的 `artifacts` 三列空）；`plan_element_upsert` 不在 9 op 接口定义内（该行处置 = 接口面留白 / 无可用契约（不在 schema op 键面）；行为变化归 `$defs.ElementSpec.create` 与 `$defs.EditErrorKind.TargetInvalid` 的 description 承载）——若发现与上面描述不一致即停下报告（本相位无 `archi_contract`，MUST NOT 手改生成物、MUST NOT 改写 schema）。
- [x] `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs` `check_target`（现 :1677–1683）：`if !dir.is_dir()` 的 `Err` 收窄为 `if !dir.is_dir() && !create`；判据句改 `format!("{} 不存在——冷启动建模型需给 create = true（自动建出模型声明目录）", dir.display())`；`create == true` 放行继续走 `let fresh = !path.is_file()`（目录缺席 ⇒ `fresh = true`）。
- [x] `edit/mod.rs` 其余判据逐字不动：`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 多段 FQN `ParentMissing` / 单段 FQN 省略 `file` 的 `TargetInvalid` / 既有元素改落点；`TargetPlan` 形状零变化（`{ file, fresh }`，不加 `make_dir`）；plan 层仍零文件系统写（`apply_*` / `new_file_content` / `recount` / `write_of` / `layout` 零改动）。
- [x] `edit/mod.rs` doc 同步（DD4）：`ElementSpec.create` 字段 doc（现 :104）改为「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」；模块 doc「落点四情形」段（现 :29–31）末补「模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）」；`check_target` 的 `///` doc 同改。
- [x] `packages/desktop/src-tauri/crates/core/archi/src/edit/messages.rs`：`EditErrorKind::TargetInvalid` 的 doc 注释（现 :43）「目录缺席」→「目录缺席且 `create = false`」（与接口定义 description 同句）；`criterion()` / `ALL` / 23 值面逐字不变。
- [x] `packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs` **同批随动**（AC-5，既有断言反转）：① `plan_element_upsert` 的「模型声明目录缺席应拒」段（约 :1833–1845）改为「`create = true` ⇒ `Ok` 且 `changed` 覆盖给予字段」；② `落点四情形文案逐条对齐` 内 `check_target` 的「目录缺席应拒」段（约 :3196–3211）改为「`create = true` ⇒ `Ok`（`fresh = true`）」+ 补「`create = false` ⇒ 仍 `Err` `TargetInvalid`（`facts` 含「不存在」与 `create = true`）」；③ 旧串「不代建目录」断言随句删。**新增空模型 / 目录缺席冷启动用例不在此写（归测试相位）**。（另同批反转 `空白与不存在root均err` 的两条 `is_err` 臂：`create = false` 的判据句下仍 `Err`，`create = true` 已按冷启动放行）；

## 阶段二：批一 · 写盘消费面建目录（`Backend.Infra.AgentRuntime`）

- [x] `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` `ArchiContext::commit`（现 :543–551）：在 `rules.evaluate_target` 返回 `None` 之后、`atomic::write_atomic` 之前加 `if let Some(parent) = outcome.write.file.parent() { std::fs::create_dir_all(parent).map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?; }`；顺序固定为 保护闸判定 → 建目录 → `write_atomic`；其余（protect 装配检查 / 拒串 / `write_atomic` 调用 / 响应装配）零改动。
- [x] 红线核对：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/atomic.rs`（`write_atomic`）零 diff；`crates/infra/agent/src/sdk/protect/**` 零改动；`crates/core/archi/src/edit/layout.rs` / `parse` / `dto` / `graph` 零改动。
- [x] `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs` **同批随动核对**（AC-5）：既有用例在 `commit` 建目录语义下保持绿（无描述文本断言、无「父目录缺失即 Err」的 archi_tool 断言）——预期零 diff；若遇依赖旧语义的断言按新语义同批随动；不新增用例。

## 阶段三：批一 · 工具描述与知识骨架（`Backend.Infra.AgentRuntime`）

- [x] `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` `archi_element_definition`：`file` description（现 :575）与 `create` description（现 :579）末尾各补「；模型声明目录不存在时也自动建出（冷启动首个元素）」（其余文字逐字不变：`file` =「新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）」；`create` =「新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false」）；两参数类型 / `maxLength` / 其余字段与工具 `description` 零改动。
- [x] `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` 工具面段（`:44` 行末 `MUST NOT 手拼 TOML。` 之后）插入一行冷启动句（DD5 逐字）：**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`）。——句内零目录字面量；其余段落零改动。
- [x] 按实施实测重冻 `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs`：两处精确 `assert_eq!`（`:188` 骨架 / `:199` 全文）、两处断言失败文案（`:189` / `:200`）、`体量门限文案随动` 的 `:664` 双数、`体量冻结重冻实测值与门限一致` 内的两断言（`:796–797`）按实测值同批重冻（预计算 8429 / 8618；以实测为准）；**门限 9020 / 9209 与派生段 189 B 不动**。
- [x] 批一收口自查（只读命令）：`git diff` 确认 `ProtectRules::evaluate_target` / `model_write_lock` / `write_atomic` 零 diff；`git status --porcelain` 批一改动集 ⊆ {`edit/mod.rs`、`edit/messages.rs`、`edit/mod_test.rs`、`sdk/archi_tool.rs`、`sdk/mount.rs`、`archi-knowledge.md`、`archi_knowledge_test.rs`、`sdk/archi_tool_test.rs`（若随动）} ∪ 已落的契约资产（`Archi.schema.json`、`lib.i.rs`）；`packages/desktop/src-tauri/src/**`、`crates/core/foundation/**`、`sdk/atomic.rs` 零 diff；体量 ≤ 门限 9020 / 9209。

## 阶段四：批二 · 9 份角色 prompt 去 legacy（`Backend.Core.Workflow`）

- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md`：L16 标题去「模块模式」+ 判据句删空（「先判模式——`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy；否则」零残留）+ 末句改「无归属锚点视为候选新模块（显式标为新增，见下条），只有未定拓扑才写入「风险」」；L18–19 去「二选一且 MUST NOT 混写」与「模块模式（有架构资产）」标签（`### 涉及模块` 为固定章节，子 bullet 逐字保留）；L23 legacy bullet 删；L39 尾句去「无架构资产…」改「待补登记，MUST NOT 手拼路径」；L40 改单形态「不在本相位列测试文件（测试由 test-design 章节定义）」；L41–44 四条 bullet 去「模块模式下，」前缀 + L42 改候选新模块（显式标为新增并给 `kind`：嵌套新增另给父元素 FQN、顶层新增无父；预期 path 对既有模块取模型声明值、对新增模块写规划值；MUST NOT 编造 FQN 或 path）+ L43 改「…或记入风险（模型未覆盖 / 归属不明）；模型已有元素时，新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；模型为空时全部锚点都是候选新模块」；L41 / L44 除前缀外逐字保留（`coverage / gaps` 保留在全局视角句）。逐句见 design C4 表。（**用户裁决 B**：L19 禁写句措辞避开 `### 实现文件` 字面量——改「不写 `### 测试文件` / `### 不要修改` 一类文件级清单（实现文件范围不在本相位列）」，使 AC-10 三串 grep 零命中；断言与残留口径按此重下）
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-evaluator.md`：L41 R2 整行改「| R2 | 变更范围单形态 | 必须含 `### 涉及模块`（可含 `### 禁止修改模块`），不得含 `### 实现文件` / `### 测试文件` / `### 不要修改`；混写即 fail |」；L50 R11 尾句改「`### 涉及模块` 与 spec 的 scenarios 无矛盾」。（**用户裁决 B**：R2 的 `### 实现文件` 禁写字面量改写为「不得含 `### 测试文件` / `### 不要修改` 一类文件级清单或实现文件清单」，使 AC-10 三串 grep 零命中）
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md`：L22 legacy bullet 删；L43 改「覆盖 proposal 的 `### 涉及模块` 与 AC。」并删「（legacy 取 proposal `### 不要修改` 的源码文件）」；L49 删尾句「；无架构资产（legacy）不登记，按文件级范围执行」→ 句号收尾。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md`：L52 D10 行删「**模块模式（proposal 有 `### 涉及模块`）**：」前缀与「**legacy 文件模式**：…」整句；「两种模式下 tasks.md 引用…」→「tasks.md 引用…」；其余逐字保留。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md`：L24 / L51 / L61 同形（与 `dev-design-planner.md` 三处逐字一致）删 legacy。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-evaluator.md`：L44 CA2 删「**模块模式（proposal 有 `### 涉及模块`）**：」前缀与「**legacy 文件模式**：变更清单覆盖 proposal「变更范围-实现文件」。」；L51 CA9 删「（legacy 为 proposal 覆盖范围）」。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md`：L5「范围模式（模块模式的 `### 涉及模块` / `### 禁止修改模块`，或 legacy 文件模式的实现 / 测试文件范围）」→「范围（`### 涉及模块` / `### 禁止修改模块`）」；L10 尾句改「测试范围以 proposal 的 `### 涉及模块` 为上限。」；L42 改「契约资产核对：读 `design.md` 变更清单中的架构契约资产（…）；」。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md`：L12 改「核对架构契约资产是否在盘：读 `design.md` 变更清单中的契约资产；」；L19 改「（读 design.md 变更清单）」；L47 T6「in_scope = proposal `### 涉及模块` + AC。」；L52 T11 改「对 `design.md` 变更清单中的架构契约资产（模块文档、接口定义、架构模型声明）逐条核对。」。
- [x] `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-review-evaluator.md`：L8 去「（legacy 文件模式的范围权威）」（改「（目标 / 验收标准 / 风险）」）；L14 改「读 `design.md`；范围以它的变更清单与「禁止修改文件」为准。」；L19 改「逐项核对源码范围与风险：对照 `design.md` 的变更清单与「禁止修改文件」；」；L48 C8 删「模块模式：」与「；legacy：实际源码 diff ⊆ proposal「实现文件」」；L49 C9 删「模块模式：」与「；legacy：proposal「不要修改」中的源码文件零改动」。
- [x] 5 份零改动核对（AC-7）：`implementation-generator.md` / `implementation-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` / `acceptance-evaluator.md` 零 diff（原本零 legacy 字样）。
- [x] 规格增量核对（输入，本批不写）：change 目录 `specs/desktop-phase-prompts/spec.md`（ADDED「范围单形态」+ MODIFIED 4 条）/ `specs/desktop-archi-model/spec.md`（MODIFIED 写回原语族 + 新 scenario）/ `specs/desktop-archi-agent/spec.md`（ADDED「冷启动建模型」+ MODIFIED 3 条）三份 delta 在盘；`openspec/specs/**` 本批**零 diff**（归档相位按 delta 合并）。

## 阶段五：批二 · 静态断言随动、残留校验与收尾

- [x] `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` needle 处置（design C5 表，行号以当前工作树为准）：`:5346` 换 `"架构盘点（"`；`:5347` **删**（判据句删空）；`:5356` 换两 needle 定格「无归属锚点视为候选新模块」+「未定拓扑才写入「风险」」；`:5357` 全局视角 needle 不动；`提案规划者契约资产清单责任`（约 :5269–5292）删 `legacy 文件模式` 定位臂与「实现文件」资产义、`模块模式（有架构资产）` → 单形态句（`### 涉及模块` / `禁止修改模块` / `不在本相位列`）；`提案规划者范围双模式与测试文件归属`（约 :5315–5333）改单形态 needle 集（`### 涉及模块` / `禁止修改模块` / `不在本相位列测试文件`，其余 legacy needle 删，用例名与断言语义按单形态重定）；其余 legacy 句断言（约 :5270 / :5275 / :5277 / :5278 / :5281–5282 / :5320 / :5329 等）随句删 / 改；「实现文件」字样断言（:5011 / :5019 / :5330 / :5561 / :5568 / :5641 / :5649 / :5832 / :5847 / :6350）按语义分半（与 legacy 相关者随删 / 改；非 legacy 语义者保留）；`:6428` 注释去「模式判定与」；`八份命中md引用纪律零字段复述` 的 `repeated` 数组零改动。
- [x] 残留校验三串全零（AC-10，勿泛搜 `legacy`）：`git grep -n "legacy 文件模式" packages/desktop openspec/specs`、`git grep -n "### 实现文件" packages/desktop/src-tauri/crates/core/workflow/src/prompts`、`git grep -n "无架构资产" packages/desktop/src-tauri/crates/core/workflow`。排除面：`.dev-team/**` 的 legacy change 记录语义与 archi ignore 例句零改动（不算残留）。（实测：三串在 `packages/desktop` 内全零命中；`openspec/specs/**` 半待归档相位合并）
- [x] D4 核对（判据句直接删）：`proposal-planner.md` 的「先判模式——…即 legacy；否则」零命中、`phase_table_test.rs` 对应 needle 已删；无「对齐 coverage」的过渡改写；`archi_resolve` 响应结构不动（`model.withPath` 契约字段照旧）。
- [x] D5 核对（默认不动，本变更不做）：首个 `package` 的 `noPath` 文案「纯分组容器请改 composite」零改动（`crates/core/archi` 内相关文案命中数不变，见 design 待决问题）。
- [x] 批二边界自查：产品面 diff ⊆ 9 份 prompt + `phase_table_test.rs`；5 份 prompt 零 diff；`prompts/**` 的 `include_str!` 装配式与角色表（`phase_table.rs`）零改动；`Workflow.schema.json` / `Workflow.md` 零 diff；`AgentRuntime.schema.json` 零 diff；三份模块文档 / 模型声明（`.dev-team/architecture/graph/**`）零 diff（零新元素、零新边）；`Backend.Shell`（`packages/desktop/src-tauri/src/**`）与 `Backend.Core.Foundation`（`packages/desktop/src-tauri/crates/core/foundation/**`）零 diff；零 IPC / DTO / 前端 / `bindings:export`。
- [x] 版本行（无归属，归档时执行）`packages/desktop/package.json`：`version` `0.7.96` → `0.7.97`（一次 change 一次 patch bump）；`packages/desktop/src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 自动跟随（MUST NOT 手改）；`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行不动；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单。（**本相位零触点**：按 design C7「归档时执行」与既有 change 同款，`packages/desktop/package.json` 实现期零 diff，bump 走归档轨道）；
