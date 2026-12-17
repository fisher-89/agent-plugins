# 设计: design-legacy-file-mode-takedown

> **变更**: design-legacy-file-mode-takedown（legacy 文件模式下线 + 冷启动建模型）
> **状态**: 设计定稿（基于定稿 `proposal.md` / `explore.md` 与三份 delta spec：`specs/desktop-phase-prompts/spec.md` / `specs/desktop-archi-model/spec.md` / `specs/desktop-archi-agent/spec.md`）
> **性质**: **规则下线 + 冷启动补口轮**——批一改 `Backend.Core.Archi` 的落点判据（`check_target`）与 `Backend.Infra.AgentRuntime` 的写盘消费面（`commit`），是唯一的运行期改动（改法 A 局部，3 处小改）；批二删 `Backend.Core.Workflow` 9 份角色 prompt 的 legacy 分支 + 断言随动（纯文本）。两段同 change 内先后生效（批一 → 批二），同批提交。
> **本篇边界**: 源码面 = 三模块（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`）+ `### 无归属`（版本行、`Archi.schema.json` 契约资产）。`Backend.Shell` / `Backend.Core.Foundation` 零 diff（`### 禁止修改文件`）；`sdk/atomic.rs::write_atomic` 零 diff；模型拓扑零改动（零新元素、零新边）；零 IPC / DTO / 前端。本篇不写测试策略、不执行检查 / 回归。

---

## 提案与规格同步状态

proposal「待定（design 定稿）」五项在本篇全部收口：

| # | proposal 待定项 | 本篇定稿 | 落点 |
|---|---|---|---|
| 1 | `TargetPlan` 是否加 `make_dir: bool`，还是 `commit` 直接建 | **不加字段**：`TargetPlan` 仍 `{ file, fresh }`（私有）；`commit` 对 `outcome.write.file.parent()` **无条件** `create_dir_all`（幂等：已存在即 no-op；`WriteOutcome` 形状冻结，flag 也无处过境） | DD1 |
| 2 | 建目录失败文案的精确串 | `format!("目录创建失败（{}）：{error}", parent.display())`（对齐 `api_artifacts.rs:41` 的文案族；MUST NOT 落到 `write_atomic` 的「写入临时文件失败」） | DD2 |
| 3 | `create` 语义扩展的措辞 | **不新增参数、不改参数名**：`create = true` 时「模型声明目录不存在也自动建出（冷启动首个元素）」进 `mount.rs` 的 `file` / `create` 描述与 `ElementSpec.create` doc（逐字见 DD4）；接口定义同句（`Archi.schema.json` 的 `$defs.ElementSpec.properties.create` description，本相位已落） | DD4 |
| 4 | 冷启动句的精确措辞与体量实测值 | 骨架逐字句见 DD5（句内零目录字面量）；体量**预计算** 8429 / 8618 B（骨架 / 全文 = 现 8237 / 8426 + 192 B）；门限 9020 / 9209 与派生段 189 B 不动；两处精确 `assert_eq!` 与两处门限文案按实施实测同批重冻（以实测为准） | DD5 |
| 5 | 首个 `package` 的 `noPath` 文案（D5 候选） | **默认不动**（本变更不做）；见「待决问题」 | 待决问题 |

**归档盘点一致性**：proposal「涉及模块」三项（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Core.Workflow`）与模型归属逐条一致（`archi_resolve` 读数：55 元素 / 49 带 `path`，三模块覆盖范围经 `archi_detail` 取），**无重分组**；`### 禁止修改模块` 两项（`Backend.Shell` / `Backend.Core.Foundation`）经 `archi_detail` 覆盖范围翻译进 `### 禁止修改文件`，不进入本清单。

**接口面三态（实测）**：

| 模块 | 接口定义 | 本批处置 |
|---|---|---|
| `Backend.Core.Archi` | `Archi.schema.json` 在盘（`properties` 45 键：9 op + 36 类型导出；`$defs` 154 项） | **改 2 处 description**（`$defs.EditErrorKind` 的 `TargetInvalid` 一句收窄 + `$defs.ElementSpec.properties.create` 一句补句，均逐字同 DD4；无 `properties` / `$defs` 键增删）→ 本相位已同批改写并经 `archi_contract(action = "generate")` 重生成 `crates/core/archi/src/lib.i.rs`（2 行 doc 注释），`archi_check` 的 `artifacts` 三列（`mismatched` / `orphaned` / `missing`）全空；`plan_element_upsert` 不在 9 op 键面 ⇒「公共函数 / API」表该行处置 = **接口面留白 / 无可用契约（不在 schema op 键面）**（见下段留白句） |
| `Backend.Infra.AgentRuntime` | `AgentRuntime.schema.json` 在盘 | **零 diff**：`write_atomic` op 的描述「父目录缺失即失败且不代建目录」仍为真（改法 A 不动 `write_atomic`）；`tool_surface` 是只读投影 op，schema 不逐参数描述 |
| `Backend.Core.Workflow` | `Workflow.schema.json` 在盘 | **零 diff**：`phase_table` 返回文本内容变化、签名与键面不变，schema 描述未承诺 prompt 文本 |

**接口面留白（`plan_element_upsert`）**：`Backend.Core.Archi` 本次「公共函数 / API」的 `plan_element_upsert` 行**不在 `Archi.schema.json` 的 9 op 接口定义内**（`properties` 的 9 个 `x-function` op = `is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`；其余 36 键是类型导出 `$ref`）——该行「新增/修改」列**不标「修改」**，按「接口定义故意留白」处置：**接口面留白 / 无可用契约（不在 schema op 键面）**。原因：`plan_element_upsert` 是 `archi` 的写面计划函数（经 `lib.rs` 的 `pub use edit::{…}` 导出，供壳层命令面与 agent 写工具消费），schema 的 op 键面只收 9 个只读 op（写面计划函数族 `plan_element_*` / `plan_relation_*` / `apply_*` 从未进 `properties`）；本批红线是 `properties` 45 键与 `$defs` 154 项零增删，MUST NOT 为它新增 `properties` 键。其行为变化（目录缺席 + `create = true` ⇒ `Ok`）**明确归到协议内可查的类型面两句 description 承载（均已落盘）**：`$defs.ElementSpec.properties.create` =「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」（语义扩展）与 `$defs.EditErrorKind` 的 `TargetInvalid` =「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」（判据语义收窄）；计划层返回形状 `WriteOutcome` / `EditError` 零变化。

三份模块文档（`Archi.md` / `AgentRuntime.md` / `Workflow.md`）零 diff（既有表述如「冷启动是合法起点」「写盘只经原子写单点（……父目录缺失即失败不代建）」仍成立——建目录发生在 `commit` 里、`write_atomic` 调用之前）；模型声明零 diff。

**AC 回应索引**：

| AC | 设计回应 |
|---|---|
| AC-1 批一 · 模型写面落点 | DD1 / DD3 / DD4；C1；变更清单 `Backend.Core.Archi` 的 `edit/mod.rs` 行：`check_target` 的 `dir.is_dir()` 拒绝收窄为仅 `!create`；`create = true` + 单段 FQN + 显式 `file` ⇒ `Ok`（`fresh = true`、`created = true`、`changed` 覆盖给予字段）；plan 层零文件系统写；其余四条判据与文案逐字不变；接口定义两句 description（`$defs.EditErrorKind.TargetInvalid` + `$defs.ElementSpec.properties.create`）与生成物 2 行 doc 本相位已同批落地（C6） |
| AC-2 批一 · 写面落盘 | DD2；C2：`commit` 在保护闸通过之后、`write_atomic` 之前 `create_dir_all(parent)`（只到父目录一级、不越根）；失败文案 `目录创建失败（路径）：错误`；`sdk/atomic.rs` 零 diff |
| AC-3 批一 · 冷启动矩阵 | DD1 / DD3；C1 + C2：目录缺席 + `create = false` ⇒ `TargetInvalid`（含「不存在」+ 指路 `create = true`，零落盘）；空模型目录照常 `Ok`（既有，`空白与不存在root均err` 的 `Ok` 半边不动）；多段 FQN 无父 ⇒ `ParentMissing`；单段 FQN 省略 `file` ⇒ `TargetInvalid`（均逐字不变）；`Ok` 路径表头 `# <名>（1 元素 / 0 关系）` 由既有 `new_file_content` 生成（零改动） |
| AC-4 批一 · 保护闸 / 写权锁零变化 | `ProtectRules::evaluate_target`（纯字符串判定）与 `model_write_lock`（`**/graph/model/**` glob）零改动；`commit` 的建目录在保护闸**判定通过之后**（拒绝时零副作用）；`parse_dir` / `graph_view` / `new_file_content` / `recount` / `write_atomic` 零改动；壳层 `src/commands/*` 归 `### 禁止修改文件` |
| AC-5 批一 · 测试随动 | 变更清单 `Backend.Core.Archi` 的 `edit/mod_test.rs` 行（两处断言反转 + 补 `create = false` 断语）；`archi_tool_test.rs` / `mount_test.rs` 保持绿（同批随动登记，无描述文本断言）；**新增空模型 / 目录缺席冷启动用例归测试相位**（`test-design` 章节右侧定落点） |
| AC-6 批一 · 工具描述与知识骨架 | DD4 / DD5；C3；`mount.rs` 两处 description + `archi-knowledge.md` 冷启动句 + `archi_knowledge_test.rs` 四数重冻（门限不动） |
| AC-7 批二 · 9 份 prompt 去 legacy | DD6；C4 的「prompt 文本契约」逐句表；5 份零改动（`implementation-*` / `test-gen-*` / `acceptance-evaluator`） |
| AC-8 批二 · spec 文本随动 | 三份 delta spec 已定稿（change 目录 `specs/**`）；`openspec/specs/**` 本批零 diff，归档相位按 delta 合并（§「规格增量」） |
| AC-9 批二 · 测试断言随动 | DD6 的 needle 处置表（C5）：`:5346` 换 / `:5347` 删 / `:5356` 换新句定格 / `:5357` 不动 / `:6428` 注释去「模式判定与」/ 其余 legacy 断言随句删改 / `repeated` 数组不动 |
| AC-10 批二 · 残留校验零命中 | DD6 的三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`，不泛搜 `legacy`）；口径写进变更清单与 C5 |
| AC-11 范围与验证跑道 | 三模块 + 无归属的清单边界；`### 禁止修改文件`；零拓扑；验证跑道（桌面端执行）：`cargo nextest run -p archi -p agent -p workflow` 全绿、`pnpm run -C ./packages/desktop check` 绿、`crates/core/archi/tests/golden` 语料确认未受「`create = true` 放行目录缺席」触动（golden 只驱动 `parse_dir` / emit / drift，不驱动写面 plan） |
| AC-12 版本与发布纪律 | DD7；`packages/desktop/package.json` `0.7.96` → `0.7.97`（归档时执行）；`tauri.conf.json` 经 `../package.json` 跟随；`src-tauri/Cargo.toml` 不动；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单 |
| AC-13 同 change 先后顺序 | DD7；`tasks.md` 阶段一~三（批一）在阶段四~五（批二）之前；同批提交不留中间态 |

---

## 关键设计决策（DD1–DD7）

> proposal 的 D1–D4 与 delta spec 已钉语义，不重复。下表是本相位定死的形状裁决（含 proposal 的五个待定项）。

| # | 议题 | 定稿 | 理由 |
|---|---|---|---|
| DD1 | 建目录的落点与载体（改法 A） | **落点判据**：`check_target` 的 `if !dir.is_dir()` 分支改为仅 `!create` 时 `Err`（`create == true` 放行继续走 `let fresh = !path.is_file()`——目录缺席 ⇒ `fresh` 天然 `true`）；**建目录**：`ArchiContext::commit` 在 `evaluate_target` 通过后、`atomic::write_atomic` 前对 `outcome.write.file.parent()` **无条件** `std::fs::create_dir_all`（幂等；已存在即 no-op ⇒ 正常路径零分支、零行为变化）；**`TargetPlan` 零变化**（不加 `make_dir`：`WriteOutcome` 形状冻结，私有 plan 的 flag 到不了 infra 侧，加字段无消费者）；plan 层仍零文件系统写。**不改 `write_atomic`**（改法 B 被拒：会反转壳层配置写面的公共语义与 `src/commands/atomic_test.rs:65–73` 两条断言） | 「谁有权建目录 = 谁有权写模型」：建目录在保护闸判定之后（被拒 → 零副作用）；`create_dir_all` 只作用于 `file.parent()`（= `archi_graph_model_dir(root)`，`file` 已被 `is_single_model_file_name` 约束为单段名 ⇒ 不越根、无路径注入面） |
| DD2 | 建目录失败文案与时机 | `commit` 内 `create_dir_all(parent).map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?`；顺序固定为 **保护闸判定 → 建目录 → `write_atomic`**；MUST NOT 退到 `write_atomic` 的「写入临时文件失败（…）：…」（那是 `fs::write` 的失败，成因不可区分） | 对齐 `api_artifacts.rs:41` 的既有文案族（`api_artifacts_test.rs:263/403` 断言 `contains("目录创建失败")` 先例）；失败成因（权限 / 只读盘）与文件写失败可分 |
| DD3 | 「目录缺席」的新判据句与注释同步 | `check_target` 判据句改为 `format!("{} 不存在——冷启动建模型需给 create = true（自动建出模型声明目录）", dir.display())`（含「不存在」+ 指路 `create = true`）；`messages.rs` 的 `EditErrorKind::TargetInvalid` doc 注释与 `Archi.schema.json` 的 `$defs.EditErrorKind.TargetInvalid` description **同句**收窄为「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」；`criterion()` 恒为「落点非法」不变 | 三层同源（代码 doc / 接口定义 / 生成物 `lib.i.rs` 的 doc 注释经 `archi_contract(generate)` 出线）；23 值面、`ALL` 与 `EditError` / `WriteOutcome` 形状零变化；旧串「（写面不代建目录）」不再成立，绝迹 |
| DD4 | `create` 语义扩展的措辞（工具描述 + 字段 doc） | `mount.rs` `archi_element_definition`：`file` 描述末尾补「；模型声明目录不存在时也自动建出（冷启动首个元素）」；`create` 描述末尾补「；模型声明目录不存在时也自动建出（冷启动首个元素）」（其余文字逐字不变：`file` = 「新建落点（模型声明目录一级 *.toml）：省略 = 落父元素所在文件；既有元素只允许同值（迁文件属独立语义）」；`create` = 「新建文件需显式许可：file 指向的文件不存在且无 create 即 Err；缺省 false」）；`edit/mod.rs` 的 `ElementSpec.create` 字段 doc 补「（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」；`edit/mod.rs` 模块 doc 的「落点四情形」段末补一句「模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）」；`check_target` 的 `///` doc 同改 | **不新增参数、不改参数名**（`create` 一名已承载「新建许可」；目录缺席时「新建」必同时成立——放行条件恰是 `create == true`）；工具描述是模型冷启动时唯一可查的形态面（`archi-knowledge.md` 句内不许有目录字面量，方位在程序追加段） |
| DD5 | 冷启动句（骨架）与体量锚 | `archi-knowledge.md` 工具面段、「全相位读四件：……；写两件：`archi_element` / `archi_relation`——参数面即字段清单，坏文本零落盘；MUST NOT 手拼 TOML。」一行之后插入一行：**`**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`）。`**（句内零目录字面量；目录方位仍只在 `archi_knowledge.rs::build` 的程序追加段）。体量：预计算 骨架 8237 → **8429** B、全文 8426 → **8618** B（+192 B = 该句 191 B + 换行 1 B；≈ 门限余量 783 B 的四分之一）；**门限 9020 / 9209 不动，派生段 189 B 不动**；两处精确 `assert_eq!`（`archi_knowledge_test.rs:188/199`）、两处门限文案（`:189/200`）、`体量门限文案随动` 的 `contains("…")` 双数（`:664`）、`体量冻结重冻实测值与门限一致` 内的两断言（`:796–797`）**四数按实施实测同批重冻**（实测 ≠ 预计算即按实测填） | 骨架已有「MUST NOT 手拼 TOML」而无冷启动出口——不补句则冷启动是死路（agent 回到手拼）。句在骨架、目录方位在程序追加段（既有纪律：骨架零目录字面量）。超限时压缩同段冗余表述，票门限不动 |
| DD6 | 批二文本契约（prompt 逐句 + 断言 needle + 残留口径 + 模式概念） | **三组锚同批动**：① 9 份 prompt 逐句改法见 C4；② `phase_table_test.rs` 的 needle 处置见 C5（`:5346` 换 `"架构盘点（"`、`:5347` **删**、`:5356` 换新句定格两 needle「无归属锚点视为候选新模块」+「未定拓扑才写入「风险」」、`:5357` 全局视角 needle **不动**、`:6428` 注释去「模式判定与」）；③ 残留校验三串精确匹配（`legacy 文件模式` / `### 实现文件` / `无架构资产`，勿泛搜 `legacy`）。**模式概念一起删**（`### 涉及模块` 是唯一形态；「模块模式下，」前缀去；标题去「模块模式」）。**判据句直接删**（不做 coverage 对齐改写）。**`coverage` 从引用纪律禁用表移出**（spec delta 已写；测试侧 `repeated` 数组本就不含 `coverage`，零改动） | 三层锚点环（prompt ↔ spec ↔ 断言）一处改三处跟，逐句对表施工；「legacy」同名两套（legacy change 记录 `ChangeRecord.worktree = None` 语义不受影响），残留口径用三串精确匹配防误伤；批二之后无模式可判，故 `withPath` 判据句整句删空 |
| DD7 | 范围、契约与版本红线 | 产品面 diff 限三模块 + `### 无归属`（`package.json` 版本行、`Archi.schema.json` 描述两处）；`Backend.Shell` / `Backend.Core.Foundation` 零 diff；`sdk/atomic.rs` 零 diff；5 份 prompt 零 diff；三份模块文档零 diff；`AgentRuntime.schema.json` / `Workflow.schema.json` 零 diff；模型拓扑零改动（零新元素零新边）；零 IPC / DTO / 前端 / `bindings:export`；`packages/desktop/package.json` `0.7.96` → `0.7.97`（一次 change 一次 bump；`tauri.conf.json` 经 `"../package.json"` 自动跟随，`src-tauri/Cargo.toml` 不动）；不改文件格式 / 数据 ⇒ 不触发发布门控两段式；不删 spec、不改 capability 清单 | proposal「明确不做」逐条（不修本仓既有数据、不迁移 legacy change 记录 / archive 的 legacy 形态 proposal、不动 `ChangeRecord.worktree = None` 语义）；AGENT.md 版本纪律；既有 `archi_check` warning（`Backend.Shell → Backend` undeclaredDependency、`Backend` 的 docMissing / schemaMissing、两 composite 的 apiWithoutPath）属既有债，本批零拓扑改动、不在此修 |

---

## 架构组件 (Architecture Components)

### C1 · 落点判据收窄（`Backend.Core.Archi`）

- **职责**：`check_target` 把「模型声明目录缺席」的拒绝收窄为只在 `create == false` 时成立；`create == true` 放行并交回 `fresh = true` 的 `TargetPlan`（目录与文件的建出归写盘消费面）。同步 `EditErrorKind::TargetInvalid` 的 doc 与接口定义描述。
- **文件位置**：`packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（`check_target`，现约 :1677–1683；`ElementSpec::create` doc，现约 :104；模块 doc「落点四情形」段，现约 :29–31）；`packages/desktop/src-tauri/crates/core/archi/src/edit/messages.rs`（`EditErrorKind::TargetInvalid` doc，现 :43）；`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`$defs.EditErrorKind` 的 `TargetInvalid` description，现 :3614，本相位已改；`$defs.ElementSpec.properties.create` description，现 :3889，本相位已改）；`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（生成物，本相位已由 `archi_contract(action = "generate")` 重生成，2 行 doc 注释）。
- **依赖**：`foundation::layout::archi_graph_model_dir`（既有，零新增）；`crate::model::Model`（既有）；零新跨 crate 依赖（1 出 / 3 入沿用）。
- **技术**：
  - `check_target` 新形态（伪码）：`let dir = archi_graph_model_dir(root); if !dir.is_dir() && !create { return Err(error(EditErrorKind::TargetInvalid, format!("{} 不存在——冷启动建模型需给 create = true（自动建出模型声明目录）", dir.display()))); } let path = dir.join(file); let fresh = !path.is_file(); if fresh && !create { …既有「新建文件需给 create = true」… } Ok(TargetPlan { file: path, fresh })`。
  - 其余四条 `TargetInvalid` 臂（单段 FQN 省略 `file` / 非一级 `file` / 目标文件缺席无 `create` / 既有元素改落点）与 `ParentMissing` **逐字不变**；`TargetPlan` 形状不变（DD1）。

### C2 · 写盘消费面建目录（`Backend.Infra.AgentRuntime`）

- **职责**：`ArchiContext::commit` 在保护闸通过之后、`write_atomic` 之前 `create_dir_all` 目标文件父目录；失败给出独立文案「目录创建失败（路径）：错误」。`write_atomic` 自岿不动。
- **文件位置**：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（`ArchiContext::commit`，现 :543–551）。
- **依赖**：`std::fs::create_dir_all`（std；零新依赖）；既有 `ProtectRules::evaluate_target`（只调不改）与 `atomic::write_atomic`（只调不改）。
- **技术**：顺序 = `protect` 装配检查 → `evaluate_target`（拒即返，零副作用）→ `if let Some(parent) = outcome.write.file.parent() { std::fs::create_dir_all(parent).map_err(|error| format!("目录创建失败（{}）：{error}", parent.display()))?; }` → `atomic::write_atomic(&outcome.write.file, &outcome.write.content)`。`file` 恒非根路径（`plan_*` 只产 `<root>/.dev-team/architecture/graph/model/<名>.toml`）⇒ `parent()` 恒 `Some`；`create_dir_all` 幂等 ⇒ 既有目录路径行为不变。

### C3 · 工具描述面与知识骨架（`Backend.Infra.AgentRuntime`）

- **职责**：把冷启动形态写进模型可见的形态面（`archi_element` 的 `file` / `create` 参数描述）与系统知识（`archi-knowledge.md` 工具面段的冷启动句）；体量锚同批重冻。
- **文件位置**：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（`archi_element_definition` 的 `file` / `create`，现 :572–580）；`packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（工具面段，现 :43–44）；`packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs`（体量锚 :188 / :189 / :199 / :200 / :664 / :796–797）。
- **依赖**：`phase_table` 无关；`mount_test.rs` 对两参数无描述文本断言（只覆盖键名 / `maxLength`）⇒ 改描述不红；`archi_knowledge.rs::build` 的程序追加段（189 B）零改动。
- **技术**：逐字文本见 DD4 / DD5；体量四数重冻按 DD5（门限 9020 / 9209 与派生段 189 B 冻结不动）。

### C4 · 9 份角色 prompt 去 legacy（`Backend.Core.Workflow`）

- **职责**：把「范围双模式」的 legacy 一半从整链 9 份角色 md 删净：判据句删空、无归属锚点改候选新模块、模式概念一起删、`proposal-evaluator` R2 / R11 改判、`code-review` C8 / C9 收成单权威。
- **文件位置**：`packages/desktop/src-tauri/crates/core/workflow/src/prompts/*.md`（9 份改，5 份零改动）。
- **依赖**：`prompt_text` 装配不变（`phase_table.rs` 的 14 条 `include_str!` 字面路径与角色表逐字零改动；改文本即改编译期产物字节）；下游 `phase_table_test.rs` 的 needle 面（C5）同批随动。
- **技术** — **prompt 文本契约（逐句改法，行号以当前工作树为准）**：

| 文件 | 行 | 改法 |
|---|---|---|
| `proposal-planner.md` | 16 | 标题「**架构盘点（模块模式，先于「变更范围」执行）**」→「**架构盘点（先于「变更范围」执行）**」；删「先判模式——`` `archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy ``；否则」→ 段首直接「从 explore 提代码锚点，…」；末句「无归属锚点、未定拓扑写入「风险」」→「无归属锚点视为候选新模块（显式标为新增，见下条），只有未定拓扑才写入「风险」」 |
| `proposal-planner.md` | 18–19 | L18「「变更范围」按工作区**二选一**，MUST NOT 混写：」→「「变更范围」按下述形态写：」；L19 去掉「**模块模式（有架构资产）**：」标签、保留「写 `### 涉及模块`（…）与可选的 `### 禁止修改模块`（…）。不写 `### 实现文件` / `### 测试文件` / `### 不要修改`，不展开到文件 / 操作级；架构契约资产清单不在本相位列」正文；两条子 bullet（`graph` / `doc` / `api`）逐字保留 |
| `proposal-planner.md` | 23 | 整条 legacy bullet（「**legacy 文件模式（无架构资产）**：保留 `### 实现文件` / …「无架构资产，legacy 文件级范围」…」）**删** |
| `proposal-planner.md` | 39 | 删尾句「；工作区无架构资产时记「无架构资产，模块文档待后续治理」」→ 句尾改「未声明元素记「待补登记」，MUST NOT 手拼路径。」 |
| `proposal-planner.md` | 40 | 「模块模式不在本相位列测试文件；legacy 模式的 `### 测试文件` 按文件计，不展开到操作 / 类型级。」→「不在本相位列测试文件（测试由 test-design 章节定义）。」 |
| `proposal-planner.md` | 41–44 | 四条 bullet 的「模块模式下，」前缀**逐个去掉**；L42 改「…或显式标为新增并给出 `kind`（嵌套新增另给父元素 FQN；顶层新增无父）；预期 path 对既有模块取模型声明值、对新增模块写规划值；MUST NOT 编造 FQN 或 path。」；L43 改「每个 explore 锚点 MUST 映射到既有模块、显式标为新增模块，或记入风险（模型未覆盖 / 归属不明）；模型已有元素时，新文件 / 新目录先判覆盖，落在既有模块 `path` 内即沿用、MUST NOT 为其新建元素；模型为空时全部锚点都是候选新模块。」；L41（全局视角）与 L44（关系变更）除前缀外逐字保留 |
| `proposal-evaluator.md` | 41 | R2 整行 →「\| R2 \| 变更范围单形态 \| 必须含 `### 涉及模块`（可含 `### 禁止修改模块`），不得含 `### 实现文件` / `### 测试文件` / `### 不要修改`；混写即 fail \|」 |
| `proposal-evaluator.md` | 50 | R11 判断依据尾句「模块模式的 `### 涉及模块` / legacy 的文件范围与 spec 的 scenarios 无矛盾」→「`### 涉及模块` 与 spec 的 scenarios 无矛盾」 |
| `dev-design-planner.md` | 22 / 43 / 49 | L22 legacy bullet **删**；L43 改「覆盖 proposal 的 `### 涉及模块` 与 AC。」并删「（legacy 取 proposal `### 不要修改` 的源码文件）」；L49 删尾句「；无架构资产（legacy）不登记，按文件级范围执行」→ 句号收尾 |
| `dev-design-evaluator.md` | 52 | D10 行：删「**模块模式（proposal 有 `### 涉及模块`）**：」前缀与「**legacy 文件模式**：…实现文件…」整句；「两种模式下 tasks.md 引用…」→「tasks.md 引用…」；其余逐字保留 |
| `code-analyze-planner.md` | 24 / 51 / 61 | 同 `dev-design-planner` 三处（逐字同形） |
| `code-analyze-evaluator.md` | 44 / 51 | CA2 行删「**模块模式（proposal 有 `### 涉及模块`）**：」前缀与「**legacy 文件模式**：变更清单覆盖 proposal「变更范围-实现文件」。」；CA9 行删「（legacy 为 proposal 覆盖范围）」 |
| `test-design-planner.md` | 5 / 10 / 42 | L5「范围模式（模块模式的 `### 涉及模块` / `### 禁止修改模块`，或 legacy 文件模式的实现 / 测试文件范围）」→「范围（`### 涉及模块` / `### 禁止修改模块`）」；L10 尾句「测试范围以 proposal 的范围模式为上限：模块模式限定在 `### 涉及模块`，legacy 模式限定在 proposal 文件范围 / design 文件清单。」→「测试范围以 proposal 的 `### 涉及模块` 为上限。」；L42「契约资产核对：模块模式读 `design.md` 变更清单中的架构契约资产（…），legacy 模式读 proposal「变更范围 - 实现文件」；」→「契约资产核对：读 `design.md` 变更清单中的架构契约资产（…）；」 |
| `test-design-evaluator.md` | 12 / 19 / 47 / 52 | L12「按范围模式核对…：模块模式读 `design.md` 变更清单中的契约资产，legacy 模式读 `proposal.md`「变更范围 - 实现文件」；」→「核对架构契约资产是否在盘：读 `design.md` 变更清单中的契约资产；」；L19「（模块模式读 design.md 变更清单，legacy 读 proposal 实现文件）」→「（读 design.md 变更清单）」；T6 行「模块模式：in_scope = proposal `### 涉及模块` + AC；legacy：in_scope = proposal 实现 / 测试文件范围。」→「in_scope = proposal `### 涉及模块` + AC。」；T11 行「模块模式：对…逐条核对；legacy：对 proposal「变更范围 - 实现文件」中的对应条目逐条核对。」→「对 `design.md` 变更清单中的架构契约资产（模块文档、接口定义、架构模型声明）逐条核对。」 |
| `code-review-evaluator.md` | 8 / 14 / 19 / 48 / 49 | L8「（legacy 文件模式的范围权威）」→「（目标 / 验收标准 / 风险）」；L14「读 `design.md`；legacy 模式同时读 `proposal.md` 获取范围上下文。」→「读 `design.md`；范围以它的变更清单与「禁止修改文件」为准。」；L19「逐项核对源码范围与风险：模块模式对照 `design.md` 的变更清单，legacy 对照 proposal 的实现文件 / 不要修改；」→「逐项核对源码范围与风险：对照 `design.md` 的变更清单与「禁止修改文件」；」；C8 行删「模块模式：」与「；legacy：实际源码 diff ⊆ proposal「实现文件」」；C9 行删「模块模式：」与「；legacy：proposal「不要修改」中的源码文件零改动」 |
| `implementation-generator.md` / `implementation-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` / `acceptance-evaluator.md` | — | **零改动**（原本零 legacy 字样） |

  - 纪律：改后 9 份 md 对三串（`legacy 文件模式` / `### 实现文件` / `无架构资产`）零命中；`coverage` 保留在 `proposal-planner` 的全局视角句（`coverage / gaps` 是指定读数，非复述字段）；零工具响应字段名 / 零路径模板新增。

### C5 · 静态断言面随动（`Backend.Core.Workflow`）

- **职责**：把 prompt 换面钉成机械锚——既有断言的随句删 / 改（约 15 处），与 C4 同批；**新增用例归测试相位**。
- **文件位置**：`packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`。
- **依赖**：`prompt_text(name)`（读 `src/prompts/<name>.md`）、`ARCHI_PROMPT_MATRIX` / `ARCHI_TOOLS`（零改动）。
- **技术** — **needle 处置表（行号以当前工作树为准）**：

| 位置 | 现断言 / 注释 | 处置 |
|---|---|---|
| `:5346` | `"架构盘点（模块模式"` | 换 `"架构盘点（"` |
| `:5347` | `` "`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 legacy" `` | **删**（DD6 判据句删空） |
| `:5356` | `"无归属锚点、未定拓扑写入「风险」"` | 换两 needle 定格：`"无归属锚点视为候选新模块"` 与 `"未定拓扑才写入「风险」"` |
| `:5357` | 全局视角 needle（含 `coverage` / `gaps`） | **不动** |
| `提案规划者契约资产清单责任`（约 :5269–5292） | `.find(\|line\| line.contains("legacy 文件模式"))` 臂 + `"模块模式（有架构资产）"` needle | 删 `legacy` 定位臂与 `实现文件` 资产义；`模块模式（有架构资产）` → 单形态句（`### 涉及模块` / `禁止修改模块` / `不在本相位列`） |
| `提案规划者范围双模式与测试文件归属`（约 :5315–5333） | needle 集含 `模块模式（有架构资产）` / `legacy 文件模式（无架构资产）` / `实现文件` / `测试文件` / `不要修改` / `MUST NOT 混写` / `模块模式不在本相位列测试文件` | 改单形态 needle 集：`### 涉及模块` / `禁止修改模块` / `不在本相位列测试文件`（其余 legacy needle 删；用例名与断言语义按单形态重定） |
| 其余 legacy 句断言（约 :5270 / :5275 / :5277 / :5278 / :5281–5282 / :5320 / :5329 等） | legacy 句 / `无架构资产` / `实现文件` 字样 | 随句删 / 改（句不在了 needle 不留） |
| 「实现文件」字样断言（:5011 / :5019 / :5330 / :5561 / :5568 / :5641 / :5649 / :5832 / :5847 / :6350） | 逐条按语义分半 | 与 legacy 相关者随删 / 改；非 legacy 语义的「实现文件」字样（与范围模式无关的用法）**保留** |
| `:6428` 注释 | 「它是 `proposal-planner` 模式判定与全局视角的**设计指定读数**」 | 去「模式判定与」→「它是 `proposal-planner` 全局视角的**设计指定读数**」 |
| `八份命中md引用纪律零字段复述` 的 `repeated` 数组 | `["modelFile", "modelLine", "contractPath", "schemaPath", "generatedPath", "fileHash", "region", "frontier"]` | **零改动**（本就不含 `coverage`） |

  - **残留校验三串（改完应全零命中，勿泛搜 `legacy`）**：
    - `git grep -n "legacy 文件模式" packages/desktop openspec/specs`
    - `git grep -n "### 实现文件" packages/desktop/src-tauri/crates/core/workflow/src/prompts`
    - `git grep -n "无架构资产" packages/desktop/src-tauri/crates/core/workflow`
  - 排除面：`.dev-team/**` 的 `ChangeRecord.worktree = None` 等 legacy 记录语义（`Workflow.schema.json` 的 legacy 记录描述、`store` / `orchestration` 的 legacy 跳步）与 archi ignore 例句——**不算残留、零改动**。

### C6 · 契约资产与生成物（本相位已落）

- **职责**：把 `EditErrorKind::TargetInvalid` 的判据语义收窄与 `ElementSpec.create` 的语义扩展同步进接口定义，并重生成生成物。
- **文件位置**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`$defs.EditErrorKind` 的 `TargetInvalid` description + `$defs.ElementSpec.properties.create` description）；`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（生成物）。
- **依赖**：`archi_contract(action = "generate")`（统一写生成物，MUST NOT 手改）。
- **技术**：本相位已改写 schema 2 处 description（`$defs.EditErrorKind.TargetInvalid` 一句收窄 + `$defs.ElementSpec.properties.create` 一句补句），调 `archi_contract(action = "generate")` 刷新 `lib.i.rs`（diff 恰 2 行 doc 注释）；`archi_check` 的 `artifacts` 三列随后实测全空。`plan_element_upsert` 不在 schema 的 9 op 接口定义内 ⇒「公共函数 / API」表该行处置 = **接口面留白 / 无可用契约（不在 schema op 键面）**（见「接口面三态」段的留白句）；其行为变化归 `$defs.ElementSpec.create` 与 `$defs.EditErrorKind.TargetInvalid` 的 description 承载（均本相位已落盘）。

### C7 · 版本面（`### 无归属`）

- **职责**：按版本纪律给 desktop 源码改动 +1 patch。
- **文件位置**：`packages/desktop/package.json`（`version`）。
- **依赖**：`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（MUST NOT 手改）；`src-tauri/Cargo.toml` 的 crate 版本行不动。
- **技术**：`0.7.96` → `0.7.97`（归档时执行）。

---

## 变更清单

> **覆盖口径**：按模型归属展开 proposal「涉及模块」三模块的覆盖范围（`archi_detail` 读数）+ `### 无归属`（版本行、`Archi.schema.json`）；`### 禁止修改模块` 两项经 `archi_detail` 覆盖范围翻译为 `### 禁止修改文件`，不进入本清单。**测试文件**（`edit/mod_test.rs` / `archi_knowledge_test.rs` / `archi_tool_test.rs` / `phase_table_test.rs`）在所属模块分组内登记为**同批随动**（proposal AC-5 / AC-6 / AC-9 指定：断言反转 / 断言随句删改 / 体量锚重冻）；**新增冷启动用例归测试相位**（`test-design` 章节右侧定落点）。**无新增源文件**（三模块内零新建文件）。
>
> **契约资产**：`Backend.Core.Archi` 的接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` 本相位已同批改写（`$defs.EditErrorKind.TargetInvalid` 一句 + `$defs.ElementSpec.properties.create` 一句，共 2 句；该文件不在任何元素 `path` 覆盖内 ⇒ 文件行挂 `### 无归属`），生成物 `crates/core/archi/src/lib.i.rs` 已经 `archi_contract(action = "generate")` 重生成（2 行 doc）；`AgentRuntime.schema.json` / `Workflow.schema.json` 零 diff；三份模块文档零 diff；模型声明（`.dev-team/architecture/graph/**`）零 diff（零新元素、零新边）。

### 模块 Backend.Core.Archi

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`
- **修改意图**：`修改行为`（既有写面判据收窄：目录缺席 + `create = true` 从 `Err` 变 `Ok`；无新公开导出、无新字段，不取 `新增行为`）

<!-- 新增文件：本模块零新增源文件（重写落既有 edit/mod.rs 与 messages.rs）。 -->

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs` | ① `check_target`（现 :1677–1683）：`if !dir.is_dir()` 的 `Err` 收窄为 `if !dir.is_dir() && !create`，判据句改 `format!("{} 不存在——冷启动建模型需给 create = true（自动建出模型声明目录）", dir.display())`；`create == true` 时放行继续走 `let fresh = !path.is_file()`（目录缺席 ⇒ `fresh = true`）。② `ElementSpec.create` doc（现 :104）补句与模块 doc「落点四情形」段（现 :29–31）补句（逐字见 DD4）；`check_target` 的 `///` doc 落点四情形补「模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）」。③ `TargetPlan` 形状**零变化**（`{ file, fresh }`，不加 `make_dir`，DD1）。其余判据与文案（`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 多段 FQN `ParentMissing` / 单段 FQN 省略 `file` / 既有元素改落点）**逐字不变**；`apply_*` / `new_file_content` / `recount` / `write_of` / `layout` 零改动 | DD1 / DD3 / DD4 / AC-1 / AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/src/edit/messages.rs` | `EditErrorKind::TargetInvalid` 的 doc 注释（现 :43）：「目录缺席」→「目录缺席且 `create = false`」（与接口定义 description 同句）；`criterion()` / `ALL` / 23 值面与 `Top` 形态逐字不变 | DD3 / AC-1 |
| `packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs` | **同批随动**（AC-5 指定，既有断言反转）：① `plan_element_upsert` 的「模型声明目录缺席应拒」段（约 :1833–1845）改为「`create = true` ⇒ `Ok` 且 `changed` 覆盖给予字段」；② `落点四情形文案逐条对齐` 内 `check_target` 的「目录缺席应拒」段（约 :3196–3211）改为「`create = true` ⇒ `Ok`（`fresh = true`）」+ 补「`create = false` ⇒ 仍 `Err` `TargetInvalid`（`facts` 含「不存在」与 `create = true`）」；③ 旧串 `不代建目录` 断言随句删。**新增空模型 / 目录缺席冷启动用例归测试相位** | AC-3 / AC-5 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **生成物**：2 行 doc 注释（`EditErrorKind::TargetInvalid` 的 `/// 落点非法（缺 \`file\` / 逃出模型声明目录一级 / 目录缺席且 \`create = false\` / 改既有元素落点）` 与 `ElementSpec.create` 的 `/// 新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 \`file\` 时必须为 \`true\`；目录缺席时写盘消费面建出目录）`）——本相位已由 `archi_contract(action = "generate")` 刷新（diff 恰 2 行）；MUST NOT 手改 | DD3 / DD4 / C6 / AC-1 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `plan_element_upsert` | `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（经 `lib.rs` 的 `pub use edit::{…}` 导出） | 接口面留白 / 无可用契约（不在 schema op 键面） | `pub fn plan_element_upsert(root: &Path, spec: &ElementSpec) -> Result<WriteOutcome, EditError>` | 签名与返回形状不变；本行不落在 `Archi.schema.json` 的 op / 具名类型键面——9 个 `x-function` op（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）无此名、`$defs` 154 项亦无，`properties` 45 键 / `$defs` 154 项零增删、MUST NOT 为它开 `properties` 键（原因见「接口面三态」段的接口面留白句）。行为变化（协议内可查的承载）：模型声明目录缺席 + `create = true` + 单段 FQN + 显式 `file` ⇒ `Ok`（`created = true`、`changed` 覆盖给予字段、`fresh = true`）；`create = false` ⇒ 仍 `Err`（`TargetInvalid`）；plan 层仍零文件系统写；其余入参分支逐字不变。**明确归到 `$defs.ElementSpec.properties.create` 与 `$defs.EditErrorKind.TargetInvalid` 两句 description 承载**（均本相位已落盘，逐字见「接口面留白」段与类型定义表） |

<!-- 其余导出 op（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / 四个 `trace_*` / `load_config`）与 `apply_*` / `plan_element_delete` / `plan_relation_*` 零改动。 -->

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `EditErrorKind` | `packages/desktop/src-tauri/crates/core/archi/src/edit/messages.rs`（`lib.rs` 导出；schema 侧为具名类型 `$defs.EditErrorKind`） | 修改（仅 `TargetInvalid` 的 doc / 描述语义收窄；23 值面、`ALL`、`criterion()` 与 `EditError` 形状零变化） | `TargetInvalid` = 落点非法（缺 `file` / 逃出模型声明目录一级 / **目录缺席且 `create = false`** / 改既有元素落点）——与 `Archi.schema.json` 的 `$defs.EditErrorKind.TargetInvalid.description` 同句（本相位同批改写） |
| `ElementSpec` | `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（`lib.rs` 导出；schema 侧为具名类型 `$defs.ElementSpec`，`properties.ElementSpec` 以 `$ref` 导出） | 修改（仅 `create` 字段 doc 补句；字段面 / 类型 / 三态形状零变化） | `create` doc：「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」——与 `Archi.schema.json` 的 `$defs.ElementSpec.properties.create` description 同句（本相位同批改写） |

> `WriteOutcome` / `EditError` / `ModelWrite` / `TargetPlan`（私有）形状零变化；`TargetPlan` 不加 `make_dir`（DD1）。

#### 契约资产

| 资产 | 文件 | 变化 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（覆盖外 ⇒ 文件行在 `### 无归属`） | 改（本相位已落）：`$defs.EditErrorKind` 的 `TargetInvalid` description 一句收窄 + `$defs.ElementSpec.properties.create` description 一句补句；`properties` 45 键与 `$defs` 154 项零增删 | DD3 / DD4 / C6 |
| 生成物 | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | 改（本相位已落）：经 `archi_contract(action = "generate")` 重生成（2 行 doc） | C6 / AC-1 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi.md` | 零 diff | 既有表述仍成立 |
| 模型声明 | `.dev-team/architecture/graph/model/02-backend-core.toml` | 零 diff | 零新元素、零新边（1 出 / 3 入沿用） |

### 模块 Backend.Infra.AgentRuntime

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：`新增行为`（新增「`create = true` 且模型声明目录缺席时自动建出目录」的冷启动能力 + 工具描述 / 知识骨架冷启动指引；公开函数签名与 DTO 零变化）

<!-- 新增文件：本模块零新增源文件。 -->

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` | `ArchiContext::commit`（现 :543–551）：在 `rules.evaluate_target` 返回 `None` 之后、`atomic::write_atomic` 之前加 `if let Some(parent) = outcome.write.file.parent() { std::fs::create_dir_all(parent).map_err(\|error\| format!("目录创建失败（{}）：{error}", parent.display()))?; }`；其余（protect 装配检查 / 拒串 / `write_atomic` 调用 / 响应装配）零改动 | DD1 / DD2 / AC-2 |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` | `archi_element_definition` 的 `file` description（现 :575）与 `create` description（现 :579）末尾各补「；模型声明目录不存在时也自动建出（冷启动首个元素）」（逐字见 DD4）；两参数类型 / `maxLength` / 其余字段与工具 `description`（四件事）零改动 | DD4 / AC-6 |
| `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` | 工具面段（`:44` 行末 `MUST NOT 手拼 TOML。` 之后）插入一行冷启动句（逐字见 DD5；句内零目录字面量）；其余段落零改动 | DD5 / AC-6 |
| `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs` | **同批随动**（体量锚重冻）：两处精确 `assert_eq!`（`:188` 骨架 / `:199` 全文）、两处断言失败文案（`:189` / `:200`）、`体量门限文案随动` 的 `:664` 双数与 `:796–797` 两断言按重测值同批重冻（预计算 8429 / 8618；以实测为准）；门限 9020 / 9209 与派生段 189 B 不动 | DD5 / AC-6 |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs` | **同批随动**：既有用例在 `commit` 建目录语义下保持绿（无描述文本断言、无「父目录缺失即 Err」的 archi_tool 断言） | AC-5 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `tool_surface` | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs`（经 `lib.rs` 导出） | 修改（返回文本：`archi_element` 两参数 description 随 `mount.rs` 变化） | `pub fn tool_surface(provenance: &SessionProvenance, prompt: &str) -> Result<Vec<SessionToolInfo>, String>` | 签名 / 返回形状零变化：投影的 `archi_element` `parameters.properties.file.description` / `.create.description` 文本补句 |

> `write_atomic`（`sdk/atomic.rs`，经 `lib.rs` 导出）**零改动**：「父目录缺失即 `Err` 且不代建目录」逐字不变；建目录只在 `commit` 内、`write_atomic` 调用之前。

#### 类型定义

<!-- 零新增 / 零修改：`SessionToolInfo` / `ToolDefinition` 等类型形状与 `parameters` 键面零变化（仅 description 文本改写）。 -->

#### 契约资产

<!-- 零 diff：`AgentRuntime.schema.json`（`write_atomic` op 描述仍为真；`tool_surface` 不逐参数描述）、`AgentRuntime.md`、模型声明均零改动。 -->

### 模块 Backend.Core.Workflow

- **入口**：`packages/desktop/src-tauri/crates/core/workflow/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/workflow/`
- **修改意图**：`修改行为`（对外产出的决策 prompt 文本变化；函数签名与 `include_str!` 装配式零变化）

<!-- 新增文件：本模块零新增源文件。 -->

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md` | 判据句删空（D4）；标题去「模块模式」；`### 涉及模块` 升为固定章节（去「二选一」句与「模块模式」标签）；legacy bullet 删；无归属锚点改候选新模块（显式标为新增并给 `kind`：嵌套新增另给父元素 FQN、顶层新增无父；模型为空时全部锚点皆如此）；「模型已有元素时…MUST NOT 为其新建元素」限定；`模块模式下，` 前缀四条去掉；doc 落点句去「无架构资产」尾句；测试文件句改单形态 | C4 / AC-7；逐句见 C4 表 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-evaluator.md` | R2 改「必须含 `### 涉及模块` 且不得含 `### 实现文件`」（单形态）；R11 去 legacy 形态 | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md` | L22 legacy bullet 删；L43 去 legacy 覆盖句与「（legacy 取 proposal `### 不要修改` 的源码文件）」；L49 去「无架构资产（legacy）不登记…」尾句 | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-evaluator.md` | D10 删「**模块模式（…）**：」前缀与「**legacy 文件模式**：…」整句，去「两种模式下」限定；其余逐字保留 | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md` | L24 / L51 / L61 同形（与 dev-design-planner 逐字一致的三处） | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-evaluator.md` | CA2 删「**模块模式（…）**：」前缀与「**legacy 文件模式**：…」句；CA9 删「（legacy 为 proposal 覆盖范围）」 | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-planner.md` | L5 / L10 / L42 范围模式措辞收单形态（`### 涉及模块` 上限；契约资产核对去 legacy 读法） | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/test-design-evaluator.md` | L12 / L19 契约资产核对去 legacy 读法；T6 / T11 去 legacy | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-review-evaluator.md` | L8 / L14 / L19 去「legacy 文件模式的范围权威」；C8 / C9 收成单权威（`design.md` 变更清单 / 「禁止修改文件」） | C4 / AC-7 |
| `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` | **同批随动**（AC-9 指定）：needle 换 / 删 / 定格与注释随动约 15 处（逐条见 C5 表）；`repeated` 数组与 `:5357` 全局视角 needle 不动 | C5 / AC-9 |

> **零改动 5 份 prompt**（AC-7）：`implementation-generator.md` / `implementation-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` / `acceptance-evaluator.md`。

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `phase_table` | `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs`（经 `lib.rs` 导出） | 修改（返回文本内容：9 份 prompt 文本变化的透出；签名与返回形状零变化） | `pub fn phase_table(workflow_type: &str) -> Option<&'static [PhaseDefinition]>` | 签名 / `include_str!` 装配式 / 14 条字面路径与角色表逐字不变；`PhaseAgentSpec.prompt` 的文本随 prompts 改 |

> 其余 op（`checklist_entries` / `derive_verdict` / `locate_change` / `read_artifact` / `run_finish` / `run_start` / `backtrack_window_section` / `iso_from_millis`）零变化。

#### 类型定义

<!-- 零新增 / 零修改：`PhaseDefinition` / `PhaseAgentSpec` 等形状与 `$defs` 零变化（只改被 `include_str!` 装配的文本内容）。 -->

#### 契约资产

<!-- 零 diff：`Workflow.schema.json`（`phase_table` op 描述未承诺 prompt 文本）、`Workflow.md`、模型声明均零改动。 -->

### 无归属

| 文件 | 具体修改内容 | 原因 |
|---|---|---|
| `packages/desktop/package.json` | `version` `0.7.96` → `0.7.97`（一次 change 一次 patch bump，**归档时执行**）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 自动跟随（MUST NOT 手改）；`packages/desktop/src-tauri/Cargo.toml` 的 crate 版本行不随动 | `archi_resolve` 映射 `element = null`——非源码文件，不在任何元素的 `path` 覆盖范围内；沿 AGENT.md 版本纪律，不为此新建元素 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | **契约资产（接口定义）**：`$defs.EditErrorKind` 的 `TargetInvalid` description 一句收窄为「落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）」+ `$defs.ElementSpec.properties.create` description 补句为「新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）」（无 `properties` / `$defs` 键增删）；**本相位已落** | **不在任何元素的覆盖范围内**（元素 `path` 只覆盖源码目录，`.dev-team/**` 全模型零覆盖，`archi_resolve` 归属读数 unowned）⇒ 按覆盖读数归本段（覆盖外的文件 MUST NOT 挂进模块） |
| `openspec/changes/design-legacy-file-mode-takedown/specs/**`（3 份 delta）与 `proposal.md` / `design.md` / `tasks.md` | 本 change 自己的规格 / 提案 / 设计增量（proposal / design 相位落盘）；`openspec/specs/**` 本批**零 diff**——delta 于归档相位合并（AC-8 的落地面） | 不在模型覆盖范围（`openspec/**` 亦是扫描排除面，`archi_resolve` 的 `excluded` 读数） |

**规格增量（输入，本批零改动）**：`specs/desktop-phase-prompts/spec.md`（ADDED「范围单形态（legacy 文件模式退役）」+ MODIFIED 4 条）、`specs/desktop-archi-model/spec.md`（MODIFIED「模型写回原语族」+ 新 scenario「模型声明目录缺席按 create 分叉」）、`specs/desktop-archi-agent/spec.md`（ADDED「冷启动建模型」+ MODIFIED 3 条）。三份 delta 在 `openspec/specs/**` 的合并归归档相位。

### 禁止修改文件

> proposal「禁止修改模块」经 `archi_detail` 覆盖范围翻译（以下文件 / 目录 MUST NOT 进入变更清单；确需改动须回 proposal 裁决，本篇无此类事项）。

| 模块 FQN | 模型覆盖范围（archi_detail） | 翻译结果 | 原因 |
|---|---|---|---|
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | `packages/desktop/src-tauri/src/**`（含 `commands/atomic.rs` / `commands/atomic_test.rs`） | 壳层命令面 / IPC / 绑定零改动；`src/commands/atomic.rs` 的 `write_atomic` 委托语义（父目录缺失 ⇒ Err）不得反转——改法 A 只在 agent 写工具 `commit` 侧建目录（`sdk/atomic.rs` 原样），`src/commands/atomic_test.rs:65–73` 两条断言保持绿 |
| `Backend.Core.Foundation` | `./packages/desktop/src-tauri/crates/core/foundation/` | `packages/desktop/src-tauri/crates/core/foundation/**` | 模型目录派生单点（`archi_graph_model_dir`）与工作区路径 / 运行环境布局派生零改动——建目录复用既有派生路径，不新增布局函数 |

**红线（模块内零改动声明，不属禁止修改模块）**：

- `packages/desktop/src-tauri/crates/infra/agent/src/sdk/atomic.rs`：`write_atomic` 零 diff，「父目录缺失即 `Err`」逐字不变（改法 A）。
- 5 份 prompt（`implementation-generator.md` / `implementation-evaluator.md` / `test-gen-generator.md` / `test-gen-evaluator.md` / `acceptance-evaluator.md`）：零 diff。
- `.dev-team/architecture/graph/**`（模型声明，零拓扑）、三份模块文档（`Archi.md` / `AgentRuntime.md` / `Workflow.md`）、`AgentRuntime.schema.json` / `Workflow.schema.json`：零 diff。
- `sdk/protect/**`（`evaluate_target` 判据与文案）、`crates/core/archi/src/edit/layout.rs` / `parse` / `dto` / `graph`、`sdk/mount_test.rs`：零改动。
- `packages/desktop/src-tauri/tauri.conf.json`：经 `"../package.json"` 自动跟随，MUST NOT 手改。

---

## 数据模型

**持久化**：无新数据模型（无库表 / 无事件 / 无 DTO 变化）。唯一磁盘副作用变化 = `archi` 写面在 `create = true` 且模型声明目录缺席时，由写盘消费面建出模型声明目录（`.dev-team/architecture/graph/model/`，经 `foundation::layout::archi_graph_model_dir` 派生）并在其中新建首个 `*.toml`（表头 `# <名>（1 元素 / 0 关系）`）；落盘文本格式与写入序不变量零变化。

| 对象 | 字段 | 关系 | 持久化 |
|---|---|---|---|
| `TargetPlan`（`edit/mod.rs`，私有） | `file: PathBuf`、`fresh: bool`（**零变化**，不加 `make_dir`，DD1） | `check_target` 产出 → `plan_element_upsert` 消费（表头 / `fresh`） | 无（进程内） |
| `ElementSpec.create`（`edit/mod.rs`，公共） | `bool`（缺省 `false`；语义扩展：目标文件缺席**或**模型声明目录缺席而给了 `file` 时必须为 `true`） | `plan_element_upsert` 的落点分支 → `check_target` | 无（内存入参） |
| `EditErrorKind::TargetInvalid`（`messages.rs` / schema `$defs`） | 23 值面**零变化**；`TargetInvalid` 判据语义收窄（目录缺席且 `create = false`） | 经 `EditError::message()` 映射进 `Result<T, String>` | 无（内存错误面） |
| 模型声明目录（磁盘） | `<root>/.dev-team/architecture/graph/model/` + `<名>.toml`（模型 TOML 形态零变化） | `archi_element` 冷启动首元素（单段 FQN + 显式 `file` + `create = true`） | 模型 TOML 文件（由 `commit` 建出目录后经 `write_atomic` 落盘） |
| 知识骨架 / 全文（体量锚，字面量冻结） | 骨架 8237 → **8429** B、全文 8426 → **8618** B（预计算，实测为准）；门限 9020 / 9209；派生段 189 B（冻结不动） | `archi-knowledge.md`（`include_str!`）→ `archi_knowledge.rs::build` → `knowledge()` | `archi-knowledge.md` 静态资源 |

**封闭词表**：`EditErrorKind` 23 值、`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind` 值集、`ElementKind` 三值、`ApiStatus` 两值——全部零变化（本变更不新增任何枚举值）。

<!-- 路由 / API 设计：不涉及（无 IPC 命令 / HTTP 端点 / CLI 子命令 / 新 DTO 字段；`archi_element` 的工具面只改两处参数 description 文本，非路由）。 -->

## 依赖

**运行时依赖**：无新增。

| 依赖 | 位置 | 变化 | 版本 / 来源 | 用途 |
|---|---|---|---|---|
| `std::fs::create_dir_all` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` | 新调用（std） | 标准库 | `commit` 在 `write_atomic` 前建出目标文件父目录（幂等） |
| `foundation::layout::archi_graph_model_dir` | `packages/desktop/src-tauri/crates/core/archi/src/edit/mod.rs`（既有） | 零改动 | 同仓（`Backend.Core.Foundation`） | 目录缺席判据与目标路径派生（既有单点，复用不新增） |
| `std::fs::read_to_string` / `write_atomic` 等 | 既有 | 零改动 | 标准库 / 同仓 | 写盘单点与读源 |

**构建 / 测试依赖**：无新增（`tempfile` 等既有；`archi_contract(action = "generate")` 已在本相位刷新生成物）。

## 待决问题

- **`noPath` 文案（D5 候选）**：首个 `package` 无 `path` 时冷启动必然命中 `noPath`「纯分组容器请改 composite」——对首个包根是误导性文案。proposal 默认**本变更不动**（可后续独立裁决改文案）。冷启动推荐路径是 `module` + 在盘 `path`（只剩 `docMissing`，文案指向 `archi_contract(action = "bootstrap")`），此建议已入 DD5 的冷启动句语境（句内不加额外提示，保持体量）。
- 其余无遗留：proposal 的五项「待定（design 定稿）」全部收口（见「提案与规格同步状态」表）；三份 delta spec 与三模块归属一致，零重分组；既有 `archi_check` warning（`Backend.Shell → Backend` undeclaredDependency、`Backend` 的 docMissing / schemaMissing、两 composite 的 apiWithoutPath）属既有债、零拓扑改动，不在本批处置。
