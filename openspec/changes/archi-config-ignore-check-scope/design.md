# 设计: archi-config-ignore-check-scope

> **变更**: archi-config-ignore-check-scope（架构域看护配置 `ignore` 按检查项屏蔽：单元素 / 元素对两级锚点 × 必填非空 `checks`；`pathRules` 与行内豁免下线；报告 `version` 4 → 5）
> **输入**: 本目录 `proposal.md`（定稿，决策 D1–D9 全部拍板；**v4 回溯修订**：D9 改判「不迁移」——本仓 `.dev-team/architecture/config.json` 零改动 + 4 个读本仓根 `resolve_test` 处置入 AC-7；保留 v3 的 `Backend.Shell` 窄例外 AC-9）、`explore.md`（现状速写 / 21 值 × 锚点 arity 表 / 抑制生效点 / 下线波及面）、`specs/` 下 5 份 delta（`desktop-archi-drift` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-archi-gate` / `workspace-layout-resolution`）；模型声明值经本会话 `archi_detail` / `archi_resolve` 实测（8 个涉及模块 FQN 全部在案，无重分组）。
> **性质**: 看护配置形状换面 + 判定抑制面扩展 + 遗留两通道下线。**零新增元素 / 零新增边 / 零新增命令 / 零新增依赖**；`ArchiDriftKind` 十值与 `ArchiApiFindingKind` 十一值逐字不变（`checks` 21 值词表是两组 `ALL` 之并，不是第四组词汇）。**契约面扩容（v2 回溯重做）**：`Archi.schema.json` 由 8 op / 36 `$defs` → **9 op / 39 `$defs`**（+op `load_config`、+`$defs` ×3），`properties` 20 → 24 键（9 op + 15 类型导出），`lib.i.rs` 同批重生成。
> **本相位边界（v2 · 回溯重做：契约对齐）**: `Backend.Core.Archi` 的接口定义在盘且非空（对齐前 8 op / 36 `$defs`）⇒「接口面留白 / 无可用契约」降级路径不成立。本相位把本次修改意图为 `新增行为` 的公开面**同批写进接口定义**（同名 / 同签名 / 同类型），同批改写 `Archi.md` 的旧语义段落，并调 `archi_contract(action = "generate")` 重生成 `crates/core/archi/src/lib.i.rs`（**本相位已落盘，MUST NOT 手改生成物**）。拓扑与登记零改动（无元素 / 边 / `path` / `entry` 写入，无 `archi_element` / `archi_relation` 调用）。v1 稿的「契约不覆盖」口径作废（见「契约面处置」）。
> **v3 回溯修订（保留项）**: ① 原待决问题 Q-1 由 proposal 裁决收口——`Backend.Shell` 移入 `### 涉及模块`（**窄例外**，仅 `src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs` 两份测试文件，AC-9），`### 禁止修改文件` 收缩为 `Desktop.Views.Changes` 一条，新增 `### 模块 Backend.Shell`；② AC-7 点名的测试相位欠账（`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 源码自证与夹具、余 22 份金样 `version` 5 重录）登记文件面（`tree_test.rs` / `lib_test.rs` 补入变更清单），执行归测试相位。v3 的 D9「同批迁移」已被 v4 撤回（见下）。源码实现已落盘面与契约资产（`Archi.schema.json` / `Archi.md` / `lib.i.rs`；9 op / 39 `$defs` 读数）**零变化**。

> **v4 回溯修订（本轮 · proposal 已修订回灌 · D9 定稿「不迁移」）**: 用户裁决**不可以迁移** `.dev-team/architecture/config.json`——变更内门禁（旧版桌面端解析器，尚未包含本次变更）读含 `checks` 的新形态配置会 `unknown field checks` 解析失败、门禁无法通过（**预期环境约束，非代码缺陷**）。proposal v4 已同批修订 D9 / AC-1 / AC-7 与风险表：D9 改判「不迁移」（迁移延后至桌面端含新解析器后另办，届时补 `checks: ["unfulfilledDeclaration"]` 语义等价）；AC-1 末句改「本仓 `config.json` 零改动」；AC-7 明确既有 4 个读本仓根的 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）**改读夹具根**——临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model` + `models`）并在该根写新形态 `config.json`（两键；成对条目带 `checks: ["unfulfilledDeclaration"]`），四条断言面逐条保留、不删用例、MUST NOT 改本仓配置绕过。本设计随之定稿：`config.json` 在本 change **零改动**（`### 无归属` 登记零改动）；C13 改写为「夹具根 + 零改动」（夹具形态见 C13 / DD19）；原待决问题 Q-2 关闭。新严格解析下读本仓根配置非法（`CheckError::Config`，缺 `checks`）属**预期残余**（本仓 `archi_check` 在迁移另办前暂不可用）——报错原文留档：
>
> ```
> archi-check 失败: 架构域配置解析失败（D:\Projects\_worktrees\wps-claude-plugin\archi-config-ignore-check-scope\.dev-team\architecture\config.json）：unknown field `checks`, expected one of `from`, `to`, `reason` at line 7 column 14
> ```

## 与 proposal 的对齐说明

| 项 | 处置 |
|---|---|
| `### 涉及模块`（8） | 与模型归属逐条一致（`archi_detail` 实测 kind / path / entry），**零重分组**。`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Desktop.Views.Architecture` / `Desktop.GeneratedBindings` / `Desktop` / `Backend.Shell`（**窄例外**，AC-9）七组有文件改动；`Backend.Core.Foundation` 仅规范措辞（`workspace-layout-resolution` delta 的 `archi_config_path` 括注），**零文件改动**（见「模块 Backend.Core.Foundation」）。 |
| 关系变更 | 无（`from → to` 集合沿用；本变更不改任何元素依赖关系）。 |
| 两处实况补充（同批必改、落在已有模块覆盖内） | ① `Backend.Infra.ArchiRuntime`：proposal 只点 `runner_test.rs` 夹具，实测 `src/report_test.rs` 亦断言 `version == 4` 与源码自证 `pub(crate) const REPORT_VERSION: u32 = 4;`——`REPORT_VERSION` 4 → 5 的机械随动，登记在同一模块分组（非范围扩张）。② `Desktop`：proposal 行写「测试面：绑定面词汇 / 结构断言随动」——实际文件为 `src/lib/ipc.test.ts`（suppressed 形状断言与事件面旧字段 `via` / `file` / `line` 断言，必改；`ARCHI_DRIFT_KINDS` 十值断言实测零变化、不动）。 |
| **`Backend.Shell` 窄例外（AC-9 · 原 Q-1 已由 proposal 回溯修订裁决）** | 裁决开窄例外：仅两份测试文件的断言随动——`packages/desktop/src-tauri/src/bindings/mod_test.rs`（`:368` `DTO_TYPES` 名单删 `"ArchiSuppressVia"` 并计数 121 → 120；`:2706` `ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]` 并删 `:2715` 的 `"ArchiSuppressVia"`、上方注释旧数同批校正）与 `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`（`:2785` / `:6173` 两处 `report["version"] == 4` → 5）。两份文件已登记进 `### 模块 Backend.Shell`；`Backend.Shell` 其余文件（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs`、`all_commands!` 注册表等）仍零 diff（AC-9 收口）。待决问题 Q-1 关闭。 |
| 测试相位欠账（AC-7 点名，非实现面） | proposal AC-7 把四组「既有测试夹具 / 源码自证与金样随动」归测试相位执行：`resolve_test` 的 4 个读本仓根用例改读夹具根（夹具形态见 C13 / DD19）、`tree_test` 旧夹具（`豁免键不参与文件树` 的 `ignore` 夹具缺 `checks`）、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录（`DESKTOP_GOLDEN_REWRITE=1`）。design 在变更清单登记文件面（`resolve_test.rs` 新增进 `Backend.Core.Archi` 修改文件表；`tree_test.rs` / `lib_test.rs` 已在表；`config_test.rs` / `mod_test.rs` / `report_test.rs` 已在表），执行归测试相位。 |
| 模块资产实况（既有缺口，本批不补） | `Backend.Infra.AgentRuntime`：`AgentRuntime.schema.json` / `AgentRuntime.md` 不在盘（既有 `schemaMissing` / doc 缺口）⇒ **接口面留白 / 无可用契约**；`Desktop.Views.Architecture`：`entry` 未声明（`resolvedEntry.absence = undeclared`，不补、不推定）、`Architecture.schema.json` 在盘留白；`Desktop`：`Desktop.schema.json` 不在盘（无可用契约）；`Backend.Shell`：`Shell.schema.json` / `Shell.md` 不在盘（既有 `schemaMissing` / doc 缺口；`api = declared`）⇒ **接口面留白 / 无可用契约**（本批只动两份测试文件，不补写）。 |
| **契约资产（`.dev-team/**` 无元素覆盖 ⇒ 归 `### 无归属`）** | **本相位已落盘 2 份 + 1 生成物**（契约对齐，见「契约面处置」）：`Archi.schema.json`（+op `load_config`、+`$defs` `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 及其 `properties` 导出、`ArchiDriftKind` 描述位去 `pathRules`、`$comment` 口径）、`Archi.md`（契约面段 / 不变量段 / `status` 版本号段改写）、`lib.i.rs`（经 `archi_contract(generate)` 重生成）。**实现相位同批**改写余 2 份文档：`ArchiRuntime.md:52`、`Views/Architecture.md:128 / :152`；随后 `bindings:export` 让 `bindings.ts` 的 `ArchiDriftKind` JSDoc 随描述重生成。 |
| 明确不做（N1–N8） | 逐条沿用 proposal，不重开：N1 `api::check` 保持零配置；N2 `DiagnosticKind` 不进 `checks`；N3 不支持 glob 豁免；N4 不做死豁免检测；N5 不为单元素 suppressed 新建画布呈现通道（节点标记不呈现仍成立）；N6 不留「全局关一条范围判据」等价物；N7 不新增元素 / 边 / IPC 命令 / DTO 类型；N8 不为 `apiRefMissing` 的「模型里没有该元素」子形态放宽 `to` 的 FQN 校验。 |
| D9 存量配置迁移（**v4 定稿 · 不迁移**） | **不迁移**：`.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态）——用户裁决「不可以迁移 config.json，变更内门禁无法通过」：门禁内旧版桌面端解析器读含 `checks` 的新形态会 `unknown field checks` 解析失败（**环境约束**，非代码缺陷）。proposal v4 已同批修订：D9 改判「不迁移」（迁移延后至桌面端含新解析器后另办）、AC-1 末句改「本仓 `config.json` 零改动」、AC-7 明确既有 4 个读本仓根 `resolve_test` 改读夹具根（四条断言面逐条保留、不删用例、MUST NOT 改本仓配置绕过）。本设计落点：`config.json` 登记 `### 无归属` 零改动、C13 夹具根形态定稿（DD19）、tasks 阶段 9.5 改零改动确认；新严格解析下读本仓根配置非法（`CheckError::Config`）属预期残余。 |

## 契约面处置（非空契约面 · 本相位对齐）

**对齐结论**：`Backend.Core.Archi` 的接口定义 `Archi.schema.json` 在盘且非空 ⇒ 不适用「接口为空 / 缺失」降级 ⇒ 本次 `新增行为` 模块的「公共函数 / API」与「类型定义」中**标记为新增 / 修改** 的条目同批写进接口定义（同名 / 同签名 / 同类型），并同批重生成 `lib.i.rs`、改写 `Archi.md`。每条改动按契约词汇能表达的形态落地（`archi.md` 契约面四条能力边界）：

| 设计两表条目（改后） | 接口定义登记 | 形态对齐（契约词汇边界内的落地） |
|---|---|---|
| `load_config`（修改） | op `load_config`（`params: [root: string, known: array<string>]`；`returns.outcome → $ref CheckConfig`） | 签名改 `pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`——「值位没有「路径」这个标量」⇒ 收 `&str` 根（入口一次 `Path::new`，`resolve` 先例）；集合收 `&[String]` 切片（DD13） |
| `CheckConfig`（修改） | `$defs.CheckConfig` + `properties.CheckConfig` | 两键 `ignore: Vec<IgnoreRule>` / `exclude: Vec<String>` 零变化；改由生成器产 struct（带 wire 面 `Serialize` / `Deserialize` / `specta::Type`），`Default` 改手写 `impl Default for CheckConfig` |
| `IgnoreRule`（修改） | `$defs.IgnoreRule` + `properties.IgnoreRule` | **DD1 改判 v2**：扁平五字段（`element` / `from` / `to` 均 `Option<String>`，`checks: Vec<String>`，`reason: String`）——带载荷的联合（v1 的 `IgnoreAnchor` 枚举）在契约词汇里没有线面（`Shape::PayloadUnion` 不 derive `Serialize`、渲染退化 `VariantN`），故撤回该类型；两形态互斥由 `load_config` 校验保证（DD1v2 / DD14） |
| `ArchiDriftSuppressedEntry`（修改） | `$defs.ArchiDriftSuppressedEntry` + `properties.ArchiDriftSuppressedEntry` | 五键 `kind` / `element` / `from` / `to` / `reason` 照 D6；改由生成器产 struct，`drift/report.rs` 只 `pub use crate::ArchiDriftSuppressedEntry;` |
| `check`（行为变化，签名 / 返回类型零变化） | **不入契约 op** | 入参 `CheckInput<'_>`（借用根 + `CancelFlag`）与 `CheckError` 三值语义落在契约词汇边界之外（值位没有路径标量 / 结构位没有生命周期 / `outcome` 恒 `Result<_, String>`）⇒ 公开签名与返回类型逐字不变，**不标「新增 / 修改」**；抑制行为变化由契约拥有的三类型 + C3 八处生效点 + 数据模型「抑制生效点」承载（DD15） |
| `IgnoreAnchor`（v1 的「新增」） | **撤回**：不新增该类型 | 随 DD1 改判消解（无载荷联合、无该类型）；两形态的互斥判据留在 `load_config` 的校验序第 1 步 |
| `PathRule` / `PathRules` / `ArchiSuppressVia`（删除） | 删除项本就未在接口定义（`$defs` 无条目） | 无需契约变更；全仓零命中由 AC-3 兜底 |

**接口面读数（本相位落盘后，`archi_detail` 实测）**：`ops` **9** = 既有 8 + `load_config`；`$defs` **39** = 既有 36 + `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`（17 enum/object 分类：enum 2、object 37）；`properties` **24 键** = 9 op + 15 类型导出（既有 12 + 3）；`archi_check` 的 `artifacts` 三类差异（mismatched / orphaned / missing）全空（`lib.i.rs` 与 schema 同版）。

**非空契约面的测试面处置（回应 T10 / T14 同源缺口）**：

- `Archi.schema.json` 在盘且可解析、非空 = **有效契约**，是 `Backend.Core.Archi` 的唯一测试面取数源（接口面读数：**9 op / 39 具名类型**）。
- `test-design` 的 `#### 待测功能` 必须**逐条覆盖 schema 的每个 `x-function` 键与每个非纯 `$ref` 的 `$defs` 类型**（9 + 39 = 48 条），每条在 `#### 用例` 至少有一行——**既有的 8 op / 36 类型（本批零改动）同样是待测功能条目**（回归口径：其接口面描述所述行为），MUST NOT 只当「回归锚」略过。
- 本次新增 / 修改的 4 条（op `load_config`；类型 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`）的用例条件取 design C1–C3、数据模型「看护配置」「抑制生效点」「匹配与留痕口径」与 delta spec 的 `#### Scenario:`；`check` 的八处抑制点行为经上述三类型条目（`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`）与 `load_config` 行覆盖，不另立待测功能条目（`check` 不入 op）。
- 其余模块的降级路径照旧：`Backend.Infra.AgentRuntime` 无可用契约（schema 不在盘）；`Desktop.Views.Architecture` 接口面留白（空 schema）⇒ 测试面退回 `design.md` 公共 API 表；`Backend.Shell` 无可用契约（schema 不在盘，本批仅 AC-9 两份测试文件断言随动、零 API 变化）。

### 验收标准落点

| AC | 落点 | 判据锚 |
|---|---|---|
| AC-1（看护配置两键 + 双形态） | C1 `drift/config.rs`；数据模型「看护配置」；配置表；C13（本仓 `config.json` 零改动） | `CheckConfig` 两键；`RawIgnoreRule` 形态互斥校验（混写 / 缺 `to` / 缺 `from` / 缺锚点均 `Err`）；`checks` 必填非空；未知值 `Err` 并列 21 合法值；arity 不匹配 `Err` 并列本形态可用列表（单元素 10 / 成对 11）；FQN 存在性；`reason` 非空白；`deny_unknown_fields` 保留（`pathRules` 未知键 `Err`）；文件缺失 → 空配置；op `load_config` 与契约 `$defs` 两型同形（`archi_check` 的 `artifacts` 三类差异为空）；本仓 `.dev-team/architecture/config.json` **零改动**（保持无 `checks` 旧 pair 形态，D9 不迁移；新严格解析下读本仓根配置非法属预期残余，见风险表 / C13） |
| AC-2（按检查项屏蔽语义） | C3 `drift/mod.rs` 八处抑制点；C2 报告；数据模型「抑制生效点」 | 「锚点命中 ∧ `kind` ∈ `checks`」才抑制；被抑条目不进 `errors` / `warnings` / `model.warnings` / `apiFindings`，逐条（按「锚点 + kind」）入 `suppressed`；`api::check` 源码零 config 读取；过滤在 `derive_status` 之前（被抑 error 档不进 `passed` / `status`）；`check` 签名 / 返回类型零变化（`CheckInput<'_>` / `CheckError`） |
| AC-3（内联与 `pathRules` 下线） | C1 / C2 / C3 / C4 的删除面 + 零命中自查（tasks 阶段 1–3） | `INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` / `ArchiSuppressVia` / `RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 全仓零命中；`// archi-ignore-next-line:` 按普通注释处理；`tests/vocabulary_test.rs` 的 `PathRule` / `PathRules` 断言删除；`IgnoreAnchor` 零命中（v1 稿撤回） |
| AC-4（报告形状与版本） | C2 `drift/report.rs`；C5 语料与金样；数据模型「报告线格式」 | `REPORT_VERSION = 5`；`ArchiDriftSuppressedEntry` 恰五键 `kind` / `element` / `from` / `to` / `reason`（锚点恰一种形态）；零 `via` / `file` / `line`；`config-suppressed` 改新形态；`inline-suppressed` 从 `DRIFT_CASES` 摘除并删目录与金样；余 22 份金样 `version` 4 → 5 全量重录（`DESKTOP_GOLDEN_REWRITE=1`；**重录执行归测试相位**，C5 只登记文件面） |
| AC-5（绑定与前端呈现） | C7 绑定生成；C6 前端；C8 `ipc.test.ts` | `bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`（`ArchiSuppressVia` 消失、新五键出线）；`driftMarks` 只看成对锚点条目置 `exempt`（不按 `kind` 过滤）、单元素条目跳过不崩；`relation-info` 空态③「已豁免（kind 清单）：reason」；`'config' \| 'inline'` 联合类型退役 |
| AC-6（Agent 面与知识体量） | C9 `archi_drift_view.rs`；C10 知识面 | `archi_check` 响应 `suppressed` 每条新五键、零 `via` / `file` / `line`；范围过滤改 `[from, to, element]`；`archi-knowledge.md` 工具面 `config.json` 句含两键 + `checks` 必填 + 两形态 + `reason` 必填，`pathRules` 知识全文零残留；`archi_knowledge_test.rs` 两键 + `checks` 必填断言在场、`pathRules` 逐键断言删；体量四数按新实测同批重冻 |
| AC-7（语料与门禁回归） | C11 门禁夹具；C5 语料；C13 夹具根（4 个 `resolve_test` 改读夹具根） | `runner_test.rs` 夹具改新形态 `ignore` 成对条目（`checks: ["ancestorContainment"]`）；**本仓 `.dev-team/architecture/config.json` 不迁移、零改动**——既有 4 个读本仓根配置的 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根（临时根承载本仓模型语料副本 `.dev-team/architecture/graph/model` + `models`，写新形态 `config.json` 两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`；四条断言面逐条保留、换根不换断言、不删用例，MUST NOT 改本仓配置绕过——夹具形态见 C13 / DD19）；既有测试夹具 / 源码自证与金样随动（`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录）归测试相位执行；`cargo test --workspace` 全绿；前端 `vp test` 全绿；`bindings:export` 后 diff 仅预期变化 |
| AC-8（版本交付） | C12（`### 无归属` 的 `packages/desktop/package.json`） | 归档时 `version` patch +1（0.7.86 → 0.7.87）；`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随；`src-tauri/Cargo.toml` 版本行不随动 |
| AC-9（`Backend.Shell` 窄例外） | C14 两份测试文件断言随动；`### 模块 Backend.Shell` | 仅 `src/bindings/mod_test.rs`（`DTO_TYPES` 删 `"ArchiSuppressVia"` 并 121 → 120、`ARCHI_DRIFT_DTO_TYPES` 删 `"ArchiSuppressVia"` 并 `[&str; 12]` → `[&str; 11]`、上方注释旧数同批）与 `src/commands/change_flow/mod_test.rs`（两处 `report["version"] == 4` → 5）两处改动；`Backend.Shell` 其余文件（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs`、`all_commands!` 注册表）零 diff |

## 架构组件 (Architecture Components)

### C1 · 看护配置换面（`packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs`）

- **职责**：`<archi_dir>/config.json` 的两键封闭解析与校验——`ignore` 双形态锚点、`checks` 必填非空 + 21 值封闭词表 + 形态 arity 匹配、`reason` 非空白、FQN 存在性；删除 `pathRules` 三件套（`RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules`）；`CheckConfig` / `IgnoreRule` 改由契约 `$defs` 生成（本文件只再导出 + 手写 `impl Default`）。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs`（改）。
- **依赖**：`serde::Deserialize`（`deny_unknown_fields` 沿用）、`super::report::{ArchiDriftKind, ArchiApiFindingKind}`（`ALL` / `as_str` 是 21 值词表的唯一来源）、`foundation::layout::archi_config_path`（路径单点，零文件名字面量）、契约生成类型 `crate::{CheckConfig, IgnoreRule}`（`$defs` 生成，`lib.i.rs`）。零新依赖。
- **技术**：
  - **契约拥有两型（`$defs` 生成，手写侧零同名定义）**：
    - `CheckConfig { ignore: Vec<IgnoreRule>, exclude: Vec<String> }`（两键；`path_rules` 删除）——`drift/config.rs` 只 `pub use crate::{CheckConfig, IgnoreRule};`（`drift::config` 与 crate 根的既有引用面逐字不变），并手写 `impl Default for CheckConfig { fn default() -> Self { Self { ignore: Vec::new(), exclude: Vec::new() } } }`（生成 struct 不 derive `Default`）；
    - `IgnoreRule { element: Option<String>, from: Option<String>, to: Option<String>, checks: Vec<String>, reason: String }`（**DD1 改判 v2**：扁平五字段、与线面同形；两形态互斥由 `load_config` 校验保证，内存态不再有第二套枚举；`checks` 存词表规范线格式词，见 DD2 / DD3）；
    - **`IgnoreAnchor` 撤回**（v1 稿的载荷联合枚举没有契约线面）。
  - **线面（`RawIgnoreRule`）**：`#[serde(deny_unknown_fields)]`，字段 `element` / `from` / `to` / `checks` / `reason` 皆 `Option`（辨「缺」与「有」；`from` 由 `String` 改 `Option<String>` 以辨「缺 `from`」）。`RawConfig` 两键（`ignore` / `exclude`，`#[serde(default)]`），`pathRules` 在 `deny_unknown_fields` 下走 serde 未知字段 `Err`（外层沿用「架构域配置解析失败（{path}）：…」包装）。`exclude` 校验逐字沿用。
  - **`load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`**（op `load_config` 的契约签名）：入口 `let root = Path::new(root);`（值位没有「路径」标量——`resolve` 先例）；`known` 成员比对用 `known.contains(&s)`（切片）。
  - **校验顺序（固定，错误文案点名第 N 条）**：
    1. 锚点形态：`element` 与 `from` / `to` 混写（`element` 有值且 `from` 或 `to` 有值）→ `Err`（混写）；`element` 无值而 `from` 有 `to` 无 → `Err`（缺 `to`）；`to` 有 `from` 无 → `Err`（缺 `from`）；三者皆无 → `Err`（缺锚点，提示写 `element` 或 `from` + `to`）。
    2. `checks`：`None` → `Err`（缺 `checks`：必填且非空，缺省不是「全免」）；`Some([])` → `Err`（`checks` 不得为空，至少列出一项）。
    3. `reason`：`None` 或 `trim` 空 → `Err`（沿用「豁免必须带理由」句式）。
    4. FQN 存在性：`element` 或 `from` / `to` 不在 `known` → `Err`（沿用「不是模型内元素 FQN」句式，并列「只允许模型内元素 FQN，`src/legacy/**` 一类 glob 形态被拒」）。
    5. `checks` 逐项：`trim` 后按词表比对——未命中 → `Err`（`未知检查项 "{v}"（合法值：{21 值按词表序 " / " 拼接}）`）；命中但 arity 与锚点形态不匹配 → `Err`（`"{v}" 须配{单元素 / 元素对}锚点（本形态可用检查项：{本形态可用列表 " / " 拼接}）`）；命中且匹配 → 存词表规范词（`trim` 后的 `as_str` 值）。重复项不报错（成员判定按存在性、语义幂等），保留原序。
  - **21 值词表与 arity 单点（本文件私有）**：
    - `enum CheckArity { Element, Pair }`（私有辅助，非词汇枚举）；
    - `fn drift_arity(kind: ArchiDriftKind) -> CheckArity` 与 `fn api_arity(kind: ArchiApiFindingKind) -> CheckArity`：对两组枚举的**穷尽 `match`**（新增变体编译期红），不另列第二份字符串清单；
    - `fn check_entries() -> Vec<(&'static str, CheckArity)>`：`ArchiDriftKind::ALL`（10，`ALL` 序）后接 `ArchiApiFindingKind::ALL`（11，`ALL` 序），**顺序固定、不去重**（两组 camelCase 词无重名；`tests/vocabulary_test.rs` 保证两组不相交）；
    - `fn allowed_checks(arity: CheckArity) -> Vec<&'static str>`：从 `check_entries()` 过滤，序 = 词表序（单元素 10：`pathNotFound` / `noPath` / `apiWithoutPath` → `apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`；成对 11：其余，含 `apiShadowing` / `apiRefMissing` / `apiNestedCrossCrate` / `apiRelationMismatch`）。
  - 模块 doc 改「缺失即空配置 `{ ignore: [], exclude: [] }`」；`load_config` doc 改两形态与严格性。

### C2 · 报告结构与版本（`packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`）

- **职责**：`suppressed[]` 条目换面与报告版本递增；`ArchiSuppressVia` 退役；`ArchiDriftSuppressedEntry` 改由契约 `$defs` 生成（本文件只再导出）。其余词汇与派生函数逐字不变。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`（改）。
- **依赖**：`serde` / `specta::Type`（沿用）；`ArchiDriftKind` / `ArchiApiFindingKind` 零改动；契约生成类型 `crate::ArchiDriftSuppressedEntry`（`$defs` 生成，`lib.i.rs`）。
- **技术**：
  - `pub(crate) const REPORT_VERSION: u32 = 5;` + doc 改「**`version = 5`**：`suppressed` 条目重做——`+kind` / `+element` / `−via` / `−file` / `−line`；`ArchiSuppressVia` 退役」。
  - `ArchiDriftSuppressedEntry` 五键（`#[serde(rename_all = "camelCase")]`、`specta::Type` 由生成物承接）——**手写 struct 删除**，改 `pub use crate::ArchiDriftSuppressedEntry;`（`ArchiDriftKind` 先例；`crate::drift::report::ArchiDriftSuppressedEntry` 与 `crate::ArchiDriftSuppressedEntry` 同型）：
    ```rust
    // lib.i.rs（契约 $defs 生成，勿手改）
    pub struct ArchiDriftSuppressedEntry {
        pub kind: String,              // 21 值词表线格式词（开放值集文档化，同 ResolveElement.kind 先例）
        pub element: Option<String>,   // 单元素锚点（与 from / to 互斥）
        pub from: Option<String>,      // 成对锚点：引入方 / 左侧
        pub to: Option<String>,        // 成对锚点：被引入方 / 右侧
        pub reason: String,            // 必填非空白
    }
    ```
    字段全部恒在场（`Option` 不经 `skip_serializing_if`，null 照出）；「锚点恰一种形态」由构造点保证（struct 字段松，与 `ArchiDriftEntry` 同风格）。
  - 删除 `ArchiSuppressVia` 枚举与 `impl ArchiSuppressVia { as_str }`；`drift/mod.rs` 的 `pub use report::{… ArchiSuppressVia}` 同批删除。
  - 其余：`ArchiDriftReport` 字段面（12 键）不变；`passed()` / `has_error_tier` / `derive_status` 语义零改动。

### C3 · 判定抑制八处（`packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`）

- **职责**：把「元素级三值 / 范围判据 / 未声明依赖 / 声明未兑现 / 名字两桶 / 契约 11 值」统一接到「锚点命中 ∧ `kind` ∈ `checks`」的抑制查表上；删第 3 层内联分支；过滤全部发生在 `derive_status` 之前。`check(input: CheckInput<'_>) -> Result<Report, CheckError>` **签名与返回类型零变化**（非契约 op，DD15）。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`（改）。
- **依赖**：`super::config::{CheckConfig, IgnoreRule}`（C1）；`super::report::{ArchiDriftSuppressedEntry, ArchiDriftKind, …}`（C2）；`crate::api::check` 保持**零配置**（签名与源码零改动）；`crate::scan::{DependencyEdge, …}`（C4 删 `inline_ignore` 后的形状）。零新依赖。
- **技术**：
  - **查表与留痕单点（私有 helper，全文件唯一；作用在扁平 `IgnoreRule` 字段上）**：
    - `fn pair_ignored<'a>(config: &'a CheckConfig, kind: &str, from: &str, to: &str) -> Option<&'a IgnoreRule>`：`rule.from.as_deref() == Some(from) && rule.to.as_deref() == Some(to) && rule.checks.iter().any(|c| c == kind)`；
    - `fn element_ignored<'a>(config: &'a CheckConfig, kind: &str, element: &str) -> Option<&'a IgnoreRule>`：`rule.element.as_deref() == Some(element) && rule.checks.iter().any(|c| c == kind)`；
    - `fn pair_suppressed(kind: &str, from: &str, to: &str, rule: &IgnoreRule) -> ArchiDriftSuppressedEntry`（`element: None`）；
    - `fn element_suppressed(kind: &str, element: &str, rule: &IgnoreRule) -> ArchiDriftSuppressedEntry`（`from: None`、`to: None`）；
    - `fn push_suppressed(suppressed: &mut Vec<ArchiDriftSuppressedEntry>, entry: ArchiDriftSuppressedEntry)`：按 `(kind, element, from, to)` 去重（同锚点同 `kind` 只留一条，见 DD5）。
    - 删除 `ignore_rule` 与 `config_suppressed`；`suppressed` 向量声明从 ⑥ 前移到 ④ 之前（元素级挂点要用）。
  - **八处生效点（产出前查表、命中即留痕并跳过该 kind 的条目产出）**：
    1. **④ 元素级（新挂点）**：`noPath` / `apiWithoutPath`（空 `path` 块内）与 `pathNotFound`（按 `element_ignored(config, kind, &element.fqn)`，`pathNotFound` 的查表提到元素级一次判定、命中后该元素全部缺 `path` 条目不再产出）——命中即 `push_suppressed(element_suppressed(...))`，不进 `model.warnings` / `path_entries`（`path_entries` 的 `warnings` 副本同批消失）。
    2. **④ᵃ 范围判据**：`path_range_entries(elements: &[dto::ArchiElement]) -> Vec<ArchiDriftEntry>` 去 `rules` 形参、删 `closed` 闭包、恒算两判据；调用点遍历结果，按 `pair_ignored(config, entry.kind.as_str(), from, to)` 命中即 `push_suppressed` 并跳过 `warnings.push`（`siblingOverlap` 的 `from` / `to` 保持模型声明序左 / 右；`ancestorContainment` 的 `from` = 子、`to` = 最近持 `path` 祖先）。
    3. **② `undeclaredDependency`**：既有查表点换 `pair_ignored(config, ArchiDriftKind::UndeclaredDependency.as_str(), from, to)`（零字符串字面量）；**第 3 层内联分支整段删**（`edge.inline_ignore` 不再存在）；第 1 层「声明即豁免」不动。
    4. **① `unfulfilledDeclaration`**：既有查表点换 `pair_ignored(..., UnfulfilledDeclaration.as_str(), from, to)`。
    5. **①ᵃ 名字两桶**：`unusedDeclaration` 既有查表点换 `pair_ignored(..., UnusedDeclaration.as_str(), …)`；**`undeclaredApi` 新通道**——在按 `apis` / `types` 两清单产出 `undeclaredApi` 条目之前先查表（命中即一条留痕，两清单的条目一并跳过）；**`globImport` 新通道**——产出前查表（命中即一条留痕并跳过）。两者均不再绕过豁免。
    6. **⑧ 契约判据（11 值）**：`crate::api::check(...)` 产出后、`derive_status` 之前逐条过滤（见下）。
  - **⑧ 过滤算法（`api::check` 零配置）**：对每条 `ArchiApiFinding`，取 `kind = finding.kind.as_str()`：
    - 先试元素锚点：`element_ignored(config, kind, e)` 当 `finding.element == Some(e)`（覆盖单元素 7 值：`apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`，锚点只认 `finding.element`，`target` 不参与）；
    - 再试成对锚点：`pair_ignored(config, kind, finding.element, finding.target)`（`finding.element` 与 `finding.target` 均 `Some` 才成立；覆盖成对 4 值映射：`apiShadowing` / `apiNestedCrossCrate` 的 `element` = 父、`target` = 子；`apiRefMissing` 的 `element` = 引用方、`target` = 目标 FQN；`apiRelationMismatch` 的 `element` = `relation.from`、`target` = `relation.to`）；
    - 命中 → `push_suppressed`（元素锚点 → `element_suppressed`；成对锚点 → `pair_suppressed`）并丢弃该 finding；未命中 → 保留。`kept` 保持原序，交给 `derive_status`（`apiFindings` 含 `tier`，`has_error_tier` 只读保留后的集合 ⇒ 被抑 error 档不进 `passed` / `status`）。
    - **无歧义依据**：配置校验已拒绝「形态 × checks 不匹配」⇒ 同一 `kind` 只能被一种锚点形态的规则列入，先元素后成对两次查表至多命中其一（不在运行期再写 arity 表）。
  - `CheckError::Config` doc 与模块 doc 改口径（豁免两层 `声明 > 配置`；报告版本 5；元素级三值可豁免；八处生效点）。

### C4 · 扫描面去内联（`packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`）

- **职责**：删内联豁免的扫描期通道——`INLINE_IGNORE_PREFIX` 常量、`pub(crate) fn inline_ignore(source: &str, line: u32) -> Option<String>`、`DependencyEdge.inline_ignore: Option<String>` 字段与 `edges.push` 处的抽取调用点；`// archi-ignore-next-line:` 文本成为普通注释，不再有任何抑制效果。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（改）。
- **依赖**：无新依赖（`source` 仍供 `extract` 使用；`fact.line` 仍落 `edge.line`）。
- **技术**：删常量 / 函数 / 字段 / 调用点；模块 doc 首段「与内联豁免标记都在这里」改口；其余扫描逻辑逐字不变。

### C5 · 语料与既有断言随动（`packages/desktop/src-tauri/crates/core/archi/tests/**` + `src/drift/*_test.rs` + `src/scan/mod_test.rs` + `src/tree_test.rs` / `src/lib_test.rs` / `src/resolve_test.rs`）

- **职责**：既有断言与新形状对齐的机械随动（测试**用例编写**与**金样重录**归测试相位，本清单只登记文件与随动面）。
- **文件**：
  - `src/drift/config_test.rs`：删 `PathRule` / `PathRules` import 与 pathRules 用例（`:472-625` 六组 + `范围开关类型形状锚`）；夹具 helper `load(root: &Path)` 改按新签名调 `load_config(root.to_str().expect("UTF-8"), &known())`（`known()` 改返回 `Vec<String>`）；形状锚改两键（`ignore: Vec<IgnoreRule>` / `exclude: Vec<String>`、`pathRules` 零字面量）+ `IgnoreRule` 扁平五字段形状锚（新严格性用例编写归测试相位）。
  - `src/drift/mod_test.rs`：删 `open_rules` / `closed` helper 与 pathRules 三组用例（`:5154` / `:5361` / `:5424`）；内联豁免用例组（`:778-953`）删（代码路径不存在）；`ArchiSuppressVia` import 与 `suppressed.via` 断言换五键；配置豁免夹具补 `checks` 且 `IgnoreRule` 字面量换扁平五字段（`element` / `from` / `to`）；`version, 4` 断言 9 处 → 5；边夹具删 `inline_ignore: None`。
  - `src/drift/report_test.rs`：删 `ArchiSuppressVia` 往返用例（`:205-217`）与 import；`ArchiDriftSuppressedEntry` 构造 / 往返换五键（`:104-107` / `:324-335`）；`version` 4 → 5（含 `version: 4` 夹具与 `:449` / `:516` / `:532-539`）。
  - `src/drift/fact_test.rs`：边夹具删 `inline_ignore: None`（`:114`）。
  - `src/tree_test.rs`：旧夹具 `豁免键不参与文件树`（`:1063-1065`）的 `ignore` 条目缺 `checks` ⇒ 补 `"checks": ["undeclaredDependency"]`（pair 合法形态；用例只验 ignore 键不参与文件树）；**测试相位机械随动**（AC-7 点名）。
  - `src/lib_test.rs`：源码自证 `api_check零配置读取` 的调用点断言随 `drift::check` 过滤后的源码形态（`for finding in crate::api::check(crate::api::ApiCheckInput {`）随动；**测试相位机械随动**（AC-7 点名）。
  - `src/resolve_test.rs`：4 个读本仓根用例（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根（临时根语料副本 + 新形态 `config.json`，夹具形态见 C13 / DD19；四条断言面逐条保留、换根不换断言、不删用例）；**测试相位执行**（AC-7 点名）。
  - `src/scan/mod_test.rs`：删内联豁免 8 个用例（`:722-820`）与 `inline_ignore` import；边摘要元组去 `inline_ignore` 字段（`:149-160`、`:195`、`:1544-1556`）；模块 doc 改口。
  - `tests/vocabulary_test.rs`：删「`范围开关类型可从config模块命名`」整测（`:1041-1058`）；「`根面零再导出范围开关与入口缺席类型`」收缩——名字名单与反证构造只留 `EntryAbsence`（`PathRule` / `PathRules` 断言删）。
  - `tests/golden_test.rs`：`DRIFT_CASES` 摘除 `inline-suppressed` 行（登记 case 21 → 20、`:1238` 计数断言与 `:496` 注释随动）；`config-suppressed` 行按新金样对拍；两处 `version` 4 → 5 断言（`:1339-1353` / `:1475`）。
  - `tests/corpus/drift/config-suppressed/config.json`：`ignore` 条目补 `"checks": ["undeclaredDependency"]`（新形态；其余字段不变）。
  - `tests/corpus/drift/expected/*.json`（余 22 份）：金样面随 `version` 4 → 5 与 `config-suppressed.full.json` 的 `suppressed[]` 五键（`{ kind: "undeclaredDependency", element: null, from: "App.Billing", to: "App.Auth", reason: … }`）更新；重录（`DESKTOP_GOLDEN_REWRITE=1`）归测试相位执行，本清单只登记文件面。
  - **删除**：`tests/corpus/drift/inline-suppressed/`（`models/01-app.toml`、`repo/src/auth/token.ts`、`repo/src/billing/x.ts`）与 `tests/corpus/drift/expected/inline-suppressed.full.json`。
- **依赖**：C1 / C2 / C3 / C4。
- **技术**：`config-suppressed` 的违例类型为 `undeclaredDependency`（原报告 `warnings = []`、`suppressed` 一条）→ 新增 `checks: ["undeclaredDependency"]` 后语义逐字等价；金样重录（`DESKTOP_GOLDEN_REWRITE=1`）与 diff 复核归测试相位（预期 diff 只含 `version` 与 `config-suppressed` 的 `suppressed` 形状，零其它字段漂移）。

### C6 · 前端标记派生与面板（`packages/desktop/src/views/architecture/`）

- **职责**：`suppressed[]` 新五键的取数换面——`driftMarks` 跳过单元素锚点条目、成对锚点按 `(from, to)` 置 `exempt`（不按 `kind` 过滤）；`exemptVia`（`'config' | 'inline'`）联合类型退役，改为 `kind` 清单逐层传递；`relation-info` 空态③ 文案改「已豁免（{kind 清单}）：{reason}」。
- **文件**：`lib/drift-marks.ts`、`components/architecture-panel.tsx`、`components/dashboard/architecture-dashboard.tsx`、`components/dashboard/architecture-node.tsx`、`components/dashboard/relation-info.tsx`，及三个测试文件（`lib/drift-marks.test.ts`、`components/architecture-panel.test.tsx`、`components/dashboard/relation-info.test.tsx`）。
- **依赖**：`types/generated/bindings` 的 `ArchiDriftSuppressedEntry` 新形状（C7）；**执行序：C7（`bindings:export`）必须先于 C6 执行**——前端引用的 `kind` / `element` / `from` / `to` 与 zod strict 形状只能来自再生成后的生成物；零新 invoke、零新组件、零新依赖。
- **技术**：
  - **`drift-marks.ts`**：`for (const entry of report.suppressed)` 内 `entry.from === null || entry.to === null` ⇒ `continue`（单元素锚点条目无对应边）；其余 `exempt.set(\`${entry.from}->${entry.to}\`, entry.reason)`（同元素对多条仍「后条覆盖」）；`errors ∪ warnings` 的 `unfulfilledDeclaration` 派生与冲突优先级（`unfulfilled` 胜过 `exempt`）逐字不变；零判定、零 IO。
  - **`architecture-panel.tsx`**：`exemptVias: Map<string, 'config' | 'inline'>` → `exemptKinds: Map<string, string[]>`（`useMemo`：迭代 `report?.suppressed ?? []`，`from` / `to` 任一为 `null` 跳过；按报告出现序去重追加 `entry.kind`；见 DD8）；`<ArchitectureDashboard … exemptKinds={exemptKinds} />`。
  - **`architecture-dashboard.tsx`**：`RelationSelection.exemptVia: 'config' | 'inline' | null` → `exemptKinds: string[] | null`；`selectionOf(…, exemptKinds: Map<string, string[]>)` 取 `${edge.from}->${edge.to}`；props `exemptVias` → `exemptKinds: Map<string, string[]>`。
  - **`architecture-node.tsx`**：`RelationSelection.exemptKinds: string[] | null`（内部 interface，不导出）；向 `RelationInfo` 传 `exemptKinds={selection.exemptKinds}`。
  - **`relation-info.tsx`**：`RelationInfoProps.exemptKinds: string[] | null`（导出 interface 字段换名换型）；`RelationFacts` 解构同字段；空态③ 文案 `已豁免（{exemptKinds !== null && exemptKinds.length > 0 ? exemptKinds.join(' / ') : '未知'}）：{relation.reason ?? '无理由'}`（`(relation.mark === 'exempt')` 判据与 `失败 > 豁免 > 未声明粒度 > 取数中 > 事实段` 优先级逐字不变；`exempt` 徽标与 `mark === 'exempt'` 判定沿用 `drift-marks` 的 `relation.mark` / `relation.reason`）。
  - **测试面机械随动**（仅换形，新用例编写归测试相位）：`drift-marks.test.ts`（`suppressed()` helper 五键、`via` 参数化用例改 `kind` 换形、畸形夹具换形）、`relation-info.test.tsx`（`exemptVia` 夹具 → `exemptKinds`，「`['config','inline']`」参数化改 kind 清单断言、「未知来源」用例改 kinds 缺席退化为 `未知`）、`architecture-panel.test.tsx`（两处 `suppressed` 夹具换五键、`toContain('config')` → kind 断言、空 suppressed 用例随动）。

### C7 · 生成绑定（`packages/desktop/src/types/generated/`）

- **职责**：`ArchiDriftSuppressedEntry` 新五键与 `ArchiSuppressVia` 消失经 `specta::Type` 出线到 TS / zod 生成物。
- **文件**：`bindings.ts`、`bindings.zod.ts`（改，生成物；`bindings.zod.check.ts` 零 diff）。
- **依赖**：`pnpm run bindings:export`（既有 `export-bindings` 工具）；**前置 = C2 的 DTO 换面 + C12 的 schema 描述位改写**（`ArchiDriftKind` JSDoc 随 `Archi.schema.json` 重生成；`Archi.schema.json` 的 `ArchiDriftKind` 描述位与 `lib.i.rs` 已于本相位落盘）；**执行序先于 C6（前端视图）**——C6 引用的五键类型与 zod strict 形状来自本次再生成。
- **技术**：`ArchiDriftSuppressedEntry` 生成为 `{ kind: string; element: string | null; from: string | null; to: string | null; reason: string }`（zod `z.strictObject` 五键）；`ArchiSuppressVia` / `ArchiSuppressViaSchema` 消失；`ArchiDriftKind` 十值 union / zod literal 逐字不变（仅 JSDoc 随 `Archi.schema.json` 描述重生成）；`CheckConfig` / `IgnoreRule` 不触达任何命令签名 ⇒ 不进绑定。**MUST NOT 手改生成物**。

### C8 · 前端绑定断言（`packages/desktop/src/lib/ipc.test.ts`）

- **职责**：绑定面结构断言随动——`suppressed` 夹具与可空位 / 错型 / 词外值表换新五键。
- **文件**：`packages/desktop/src/lib/ipc.test.ts`（改）。
- **依赖**：C7（`bindings.zod.ts` 新 strict schema —— 旧字段 `via` / `file` / `line` 成多余键，含它们的夹具会 parse 失败）。
- **技术**：`suppressed` 夹具改 `{ kind: 'undeclaredDependency', element: null, from: 'App.Auth', to: 'App.Billing', reason: '迁移期' }`；`ARCHI_NESTED_WRONG_TYPES` 的 `suppressed[0].line` 换为新字段错型（`suppressed[0].kind` = `42`）；`ARCHI_NULLABLE_PATHS` 的 `suppressed[0].file` / `suppressed[0].line` 换 `suppressed[0].element` / `suppressed[0].from` / `suppressed[0].to`；`ARCHI_OUT_OF_VOCAB` 删 `suppressVia 词外值` 行；删 `it.each(['config', 'inline'])('suppressed[0].via …')` 用例；`ARCHI_DRIFT_KINDS` 十值断言不变。

### C9 · agent 判定投影（`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs`）

- **职责**：`check_problems` 的 `suppressed` 范围过滤改按 `[from, to, element]` 三锚点（`file` 字段已删、三锚点皆 `Option`）；出线形状由 `ArchiDriftSuppressedEntry` 单点决定（core 换面即随动）；`budgeted` / 分槽逻辑零改动。
- **文件**：`sdk/archi_drift_view.rs`、`sdk/archi_drift_view_test.rs`（改）。
- **依赖**：`archi::drift::{Report, report::{ApiFindingSeverity, FixTarget}}`；`serde_json`；零新依赖。
- **技术**：`scope.keeps(&[entry.from.as_deref(), entry.to.as_deref(), entry.element.as_deref()], &[])`（files 入参传空数组）；其余槽位、`CHECK_BUDGET_BYTES`、裁剪语义逐字不变。测试面机械随动（仅换形，新用例编写归测试相位）：`逐条给原因且抑制面带六字段` 改新五键断言（`kind` / `element` / `from` / `to` / `reason` 在场，`via` / `file` / `line` 零命中），suppressed 夹具换五键，import 去 `ArchiSuppressVia`。

### C10 · 架构知识面（`packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge_test.rs`）

- **职责**：工具面段的 `config.json` 句改写（两键 + `checks` 必填 + 两形态 + `reason` 必填；`pathRules` 整句删）；体量四数按新实测同批重冻。
- **文件**：`archi-knowledge.md`、`archi_knowledge_test.rs`（改）；`mount.rs` **不改**（见 DD9）。
- **依赖**：零代码依赖（文本资产 + 体量断言）。
- **技术**：
  - `archi-knowledge.md:53` 的 `config.json` 句替换为：
    > `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填。
    句内无 `<>` 占位符；全文零 `pathRules` / `archi-ignore-next-line`。
  - `archi_knowledge_test.rs`：`知识config三键且索引与入口三态链零命中` 改两键（`` `ignore` / `exclude` `` 同句）+ `checks` 必填断言（`checks` 必填 / 缺 `checks` 即非法等 needle），`pathRules` 逐键断言删；体量四数（骨架 / 全文两处精确 `assert_eq!` 现 8164 / 8353、两门限 8970 / 9159）按改写后新实测同批重冻，模块头 / 测试 doc / 失败文案 / `体量门限文案随动` 旧数字同步。

### C11 · 门禁夹具（`packages/desktop/src-tauri/crates/infra/archi/src/`）

- **职责**：跨 crate 嵌套夹具的看护配置换新形态；报告版本断言随动。runner 本体**零逻辑改动**（`Err(CheckError::Config)` 透传、`passed` 口径经 `drift::check` 单点传导）。
- **文件**：`runner_test.rs`、`report_test.rs`（改）。
- **依赖**：C1（新配置形态）；C2（`REPORT_VERSION` 5）。
- **技术**：
  - `runner_test.rs:3116` 的 `{"pathRules": {"disabled": [{"rule": "ancestorContainment", "reason": "跨 crate 嵌套语料"}]}}` 改为 `{"ignore": [{"from": "App.Inner", "to": "App", "checks": ["ancestorContainment"], "reason": "跨 crate 嵌套语料"}]}`——`ancestorContainment` 的 `from` = 子元素 `App.Inner`、`to` = 最近持 `path` 祖先 `App`（按 `(from, to)` 精确匹配，写反不命中）；注释去 `pathRules`；`:1616` 的 `report.version, 4` → 5。
  - `report_test.rs`：`version: 4` 夹具 → 5；`back.version, 4` / `report.version, 4` / `json!(4)` / 落盘文本 `"version": 4` 断言 → 5；源码自证 `pub(crate) const REPORT_VERSION: u32 = 4;` → `= 5;`（`:670`）。

### C12 · 契约资产与版本（设计相位已落盘 + 实现相位同批）

- **职责**：接口定义与模块文档同批定稿（本相位）；描述旧语义的其余契约资产段落与版本交付（实现相位）。
- **文件**（均归 `### 无归属`）：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`.dev-team/architecture/models/Backend/Core/Archi.md`（**本相位已落盘**）；`.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md`、`.dev-team/architecture/models/Desktop/Views/Architecture.md`、`packages/desktop/package.json`（实现相位 / 归档）；`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（`Backend.Core.Archi` 覆盖内生成物，**本相位已落盘**）。
- **依赖**：`archi_contract(action = "generate")`（已执行）；`pnpm run bindings:export`（C7）。
- **技术**：
  - **本相位已落盘**：
    - `Archi.schema.json`：+op `load_config`（`params: [root: string, known: array<string>]`、`returns.outcome → $ref CheckConfig`）；+`$defs` `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 及其 `properties` 三条 `$ref` 导出（`$defs` 39、`properties` 24 键）；`$defs.ArchiDriftKind.description` 去「`pathRules.disabled[]` 可按规则名关闭报告」，换「可按 `ignore` 成对条目的 `checks` 按元素对屏蔽报告」；`$comment` 口径补「看护配置 / 抑制留痕的形状」；既有 8 op / 36 `$defs` 结构与导出零改动。
    - `lib.i.rs`：经 `archi_contract(action = "generate")` 重生成——+`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 三 struct（wire 面 `Serialize` / `Deserialize` / `specta::Type`）、+`pub type LoadConfig = fn(&str, &[String]) -> Result<CheckConfig, String>;` + 见证行 `const _: LoadConfig = super::load_config;`、`ArchiDriftKind` doc 随描述位更新；**MUST NOT 手改**。
    - `Archi.md`：「契约面」段（契约拥有的类型补看护配置 / 抑制留痕 + `check` 不入 op 的理由）；「不变量」段（豁免两层 + 两级锚点 + `checks` 必填 + 范围判据改按 `checks` 屏蔽；`status` 段「本版 `4`」→「本版 `5`」）；尾部过时的「本元素 `$defs` 为空」段改写为「`$defs` 收跨元素边界真正接触的形态」。
  - **实现相位同批**（其余 2 份文档 + 版本行）：
    - `ArchiRuntime.md:52`：`pathRules` 描述改 `ignore` 成对条目 `checks` 按检查项屏蔽。
    - `Views/Architecture.md:128 / :152`：`suppressed[]` 派生与空态③ 描述——`config` / `inline` 来源 → `kind` 清单；单元素锚点条目跳过（不标边）；单元素条目留痕只在报告与 agent 视图可查。
    - `package.json`：`version` `0.7.86` → `0.7.87`（`tauri.conf.json` 跟随 `"../package.json"` 不手改；`src-tauri/Cargo.toml` 的 crate 版本行不随动）。

### C13 · 夹具根改写 + 本仓配置零改动（D9 v4 · AC-1 / AC-7）

- **职责**：① 把既有 4 个读本仓根配置的 `resolve_test` 改读夹具根，使其在新严格解析下不因本仓旧 pair 条目 `Err`——临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model` + `models`）并在该根写新形态 `config.json`（两键；成对条目带 `checks: ["unfulfilledDeclaration"]`），四条断言面逐条保留（换根不换断言、不删用例、MUST NOT 改本仓配置绕过）；② 确认 `.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态）。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs`（改，**测试相位执行**）；`.dev-team/architecture/config.json`（**不修改**；不在任何元素 `path` 覆盖范围，归 `### 无归属`；不为它新建元素）。
- **依赖**：C1（`load_config(root, known)` 的新严格校验：旧 pair 条目缺 `checks` 即 `Err`）；`foundation::layout::{archi_config_path, archi_graph_model_dir, archi_models_dir}`（路径单点）；既有 `TempDir` / `repo_root()` / `write_config` 夹具（`resolve_test.rs`）。零新依赖。
- **技术**：
  - **夹具根形态（DD19 定稿）**：私有 helper（如 `corpus_root(tag) -> TempDir`）建立临时根——
    1. 递归复制 `<repo_root()>/.dev-team/architecture/graph/model/**` → `archi_graph_model_dir(temp.root())`（本仓模型语料副本：55 元素 / 49 带 `path` / 145 关系）；
    2. 递归复制 `<repo_root()>/.dev-team/architecture/models/**` → `archi_models_dir(temp.root())`（三资产语料副本，保持 `resolve` 的资产在盘事实与读本仓根时同形）；
    3. 经既有 `TempDir::write_config` 写新形态 `config.json`（**两键**）：`exclude: ["openspec/**"]` + `ignore: [{ from: "Desktop.Views.Changes.Agent", to: "Desktop.Components.Ui", checks: ["unfulfilledDeclaration"], reason: "该元素对仅测试文件引用（本仓测试文件跨元素引用不产生违例），非架构依赖" }]`（与本仓旧条目同锚点 / 同理由，补 `checks` 后合法且语义等价）。
  - **4 个用例换根**（用例名 / 断言面逐条保留，零删除）：`resolve单文件归属一步到位`（夹具根另建 `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` 使 `exists = true`；无主候选 `packages/desktop/scripts/new-feature.ts` 不建、`exists = false`；`contains_elements = 2` 等断言逐字不变）、`resolve目录区域crates_core八元素一祖先`（`inside` 8 个 `Backend.Core.*` / `containing = Backend`）、`resolve目录区域components部分跨界`（`inside` 15 / `partial = Desktop.Shell`（2 内 3 外）/ `containing = Desktop`）、`resolve模型规模三计数对拍语料`（55 / 49 / 145 + 合成 `gaps_dir` 的 5 / 4 / 2）——`assert_repo_corpus(&root)` 对夹具根照常成立（副本已在盘）。
  - **对账断言（可选，AC-7 括注）**：不设为必需——本设计不要求新增「本仓根在新解析下 `Err` 点名缺 `checks`」独立断言（避免把「本仓配置未迁移」的过渡态固化成恒真条件，后续迁移 change 还要拆它）；是否附由测试相位取舍，不影响四条既有断言面。
  - **本仓配置零改动**：`git diff -- .dev-team/architecture/config.json` 为空；新严格解析下读本仓根配置非法（`CheckError::Config` 缺 `checks`）属**预期残余**（环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败、门禁无法通过）；迁移延后至桌面端含新解析器后另办（届时补 `checks: ["unfulfilledDeclaration"]`，语义等价：`suppressed` 一条、`status = warnings` 不翻 `errors`）。

### C14 · `Backend.Shell` 窄例外断言随动（AC-9 · Q-1 裁决）

- **职责**：把 `Backend.Shell` 内因 `ArchiSuppressVia` 退役与 `REPORT_VERSION` 4 → 5 必红的两份测试文件断言改到新面——**仅此两文件**，`Backend.Shell` 其余文件零 diff。
- **文件**：`packages/desktop/src-tauri/src/bindings/mod_test.rs`、`packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`（改）。
- **依赖**：C2（`ArchiSuppressVia` 删除、`REPORT_VERSION` 5）；C7（`bindings:export` 产物不再含 `ArchiSuppressVia`）。
- **技术**：
  - `bindings/mod_test.rs`：`DTO_TYPES` 名单（`:368`）删 `"ArchiSuppressVia"`，长度断言（`:1371-1372`）`121` → `120`（失败文案旧数字同批校正）；`ARCHI_DRIFT_DTO_TYPES`（`:2706`）`[&str; 12]` → `[&str; 11]` 并删 `:2715` 的 `"ArchiSuppressVia"`，上方注释（`:2704` 「14 结构 / 词汇段 = 16 条」）旧数同批校正。
  - `commands/change_flow/mod_test.rs`：两处 `assert_eq!(report["version"], 4, "报告版本 4")`（`:2785` / `:6173`）→ `5`（文案同批）。
  - 收口：`packages/desktop/src-tauri/src/**` 除上述两文件外零 diff；`all_commands!` 注册表与命令面零变化（AC-9）。

## 变更清单 (Change Inventory)

> **覆盖口径**：按模型归属展开 proposal「涉及模块」7 个有文件改动的模块的 `path` 覆盖范围（含 `Backend.Shell` 窄例外两份测试文件，AC-9）+ `### 无归属`（版本行、4 份 `.dev-team` 契约资产；`.dev-team/architecture/config.json` **零改动**——不迁移，D9 v4）。`### 涉及模块` 与模型归属逐条一致（零重分组）；`Backend.Core.Foundation` 零文件改动。`### 禁止修改模块`（1 个：`Desktop.Views.Changes`）经 `archi_detail` 覆盖范围翻译为 `### 禁止修改文件`（不进入本清单）。
>
> **零新增源文件**：本变更不新建任何源文件（全落在既有文件内）；新测试文件 / 新用例归测试相位，不在本清单预登记。
>
> **契约对齐（v2 回溯重做）**：`Backend.Core.Archi` 的接口定义与模块文档已在本相位落盘（`Archi.schema.json` / `Archi.md`）+ `lib.i.rs` 重生成；下方「逐元素接口面处置」表即 T14 的一致性读面（对齐后 `load_config` / `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 逐条在接口定义找到对应 op / 具名类型）。
>
> **逐元素接口面处置（本批两表 ↔ 接口定义一致性读面；实测来自 `archi_detail` / `archi_resolve`）**：
>
> | 元素 | 接口面事实（实测） | 本相位写入 | 两表条目的契约处置 |
> |---|---|---|---|
> | `Backend.Core.Archi` | `Archi.schema.json` 在盘：**对齐后 9 op / 39 `$defs` / 24 `properties` 键（9 op + 15 类型导出）**；`lib.i.rs` 同版（`artifacts` 三类差异空） | **改（本相位已落盘）**：+op `load_config`、+`$defs` `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` + 3 条 `properties` 导出、`ArchiDriftKind` 描述位、`$comment`；`Archi.md` 同批 | 两表标记新增 / 修改的 4 条**逐条进契约**（`load_config` → op；`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` → `$defs` + 导出）；`check` 标「—（签名 / 返回类型零变化，非契约 op——见 DD15）」；删除项（`PathRule` / `PathRules` / `ArchiSuppressVia`）本就未声明；`IgnoreAnchor` 撤回（不新增） |
> | `Backend.Infra.ArchiRuntime` | schema 在盘（`LocalArchiCheck` / `file_stem`），不承载本批面 | 零 | 本批只改测试夹具与版本断言（内部实现）⇒ 两表零条目 |
> | `Backend.Infra.AgentRuntime` | **`AgentRuntime.schema.json` 不在盘**（既有 `schemaMissing` 缺口）⇒ **接口面留白 / 无可用契约** | 零 | `check_problems` 一行标「**无可用契约**（原因 = 接口定义文件不在盘，既有缺口，本批不补写）」 |
> | `Desktop.Views.Architecture` | `Architecture.schema.json` 在盘且**留白**（`$defs {}` + `properties {}`）；`entry` 未声明（不补） | 零（组件内部 props 非导出接口面；模块对外导出 `ArchitectureView` 签名不变） | `driftMarks` / `RelationInfo` / `ArchitectureDashboard` / `ArchitectureNode` / `ArchitecturePanel` 为模块内导出、接口面留白 ⇒ 标「**接口面留白**（schema 在盘为空；内部 props 不是导出契约）」 |
> | `Desktop.GeneratedBindings` | `api = none`（生成物目录，无接口定义） | 生成物重生成（bindings:export） | 两表零条目（生成物是命令面投影） |
> | `Desktop` | `Desktop.schema.json` 不在盘 ⇒ 接口面留白 / 无可用契约 | 零产品代码；只改 `src/lib/ipc.test.ts` | 两表零条目（无产品接口变化） |
> | `Backend.Shell` | **`Shell.schema.json` 不在盘**（既有 `schemaMissing` 缺口；`api = declared`）⇒ **接口面留白 / 无可用契约** | 零产品代码；**窄例外**（AC-9）只改两份测试文件（`src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs`） | 两表零条目（无产品接口变化；测试断言随动不改接口面） |
> | `Backend.Core.Foundation` | `Foundation.schema.json` 在盘（9 op），不承载本批面 | 零 | 两表零条目 |
>
> **一致性注**：`Backend.Core.Archi` 行——本批「公共函数 / API」与「类型定义」两表中标记新增 / 修改的条目（`load_config` / `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`）逐条对应接口定义的同名 op / 具名类型（同名、同签名、同类型）；`check` 行标「—」（公共签名面不变，非契约 op）。`Backend.Infra.AgentRuntime` 的 `check_problems` 一行对应「**无可用契约**」（接口定义不在盘）。`Desktop.Views.Architecture` 的模块导出对应「**接口面留白**」（schema 在盘为空）。非空契约面（9 op / 39 类型）的测试面处置见「契约面处置」段。

### 模块 Backend.Core.Archi

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs` | ① `CheckConfig` / `IgnoreRule` **删手写定义**、改 `pub use crate::{CheckConfig, IgnoreRule};`（契约 `$defs` 生成）+ 手写 `impl Default for CheckConfig`；② 删 `PathRules` / `PathRule` / `RawPathRules` / `RawPathRule` / `parse_path_rules` / `CheckConfig.path_rules`；③ `RawConfig` 去 `path_rules` 字段（`deny_unknown_fields` 保留）；`RawIgnoreRule` 换面（`element` / `from` / `to` / `checks` / `reason` 皆 `Option`）；④ `load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`（入口 `Path::new(root)`；按固定序校验：锚点形态 → `checks` 缺失 / 空 → `reason` → FQN 存在性 → checks 逐项未知值 / arity 不匹配，错误文案点名第 N 条并列合法值列表）；⑤ 私有 `CheckArity` + `drift_arity` / `api_arity`（穷尽 match）+ `check_entries()`（两 `ALL` 拼 21 值，漂移 ALL 序 + 契约 ALL 序，不去重）+ `allowed_checks(arity)`（词表序过滤）；⑥ 模块 doc / `load_config` doc 改「缺失即空配置 `{ ignore: [], exclude: [] }`」 | C1；AC-1 / AC-2 / AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs` | ① `REPORT_VERSION` 4 → 5（doc 写 `version = 5` 兼容说明）；② **删手写 `ArchiDriftSuppressedEntry` struct**，改 `pub use crate::ArchiDriftSuppressedEntry;`（契约 `$defs` 生成五键）；③ 删 `ArchiSuppressVia` 及其 `impl`（`as_str`） | C2；AC-4 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs` | ① `pub use report::{…}` 去 `ArchiSuppressVia`；`suppressed` 向量在 ④ 之前声明；② 新增私有 `pair_ignored` / `element_ignored` / `pair_suppressed` / `element_suppressed` / `push_suppressed`（作用在扁平 `IgnoreRule` 字段；按 `(kind, element, from, to)` 去重），删 `ignore_rule` / `config_suppressed`；③ ④ 元素级三值新挂点（`noPath` / `apiWithoutPath` / `pathNotFound`，命中即留痕、不进 `model.warnings` / `warnings`）；④ `path_range_entries` 去 `rules` 形参、删 `closed` 闭包、恒算两判据，调用点按 `pair_ignored` 过滤（命中入 `suppressed`）；⑤ ② 查表带 `undeclaredDependency`、删第 3 层内联分支；⑥ ① 查表带 `unfulfilledDeclaration`；⑦ ①ᵃ `unusedDeclaration` 带 `kind` 过滤，`undeclaredApi`（两清单条目一并过滤）与 `globImport` 在产出前查表（新通道）；⑧ ⑧ 段 `api::check` 产出后、`derive_status` 前逐条过滤 apiFindings（先元素锚点后成对锚点的通用查表；命中即留痕并丢弃；`api::check` 调用与源码零改动）；⑨ 调用 `config::load_config` 的入参改 `(input.root.to_str().ok_or_else(|| CheckError::Config("工作区根路径不是合法 UTF-8".to_owned()))?, &known_list)`（`known` 集合的既有用法不动，另收 `Vec<String>` 传切片）；⑩ 模块 doc / `CheckError::Config` doc 改「豁免两层 声明 > 配置」等口径 | C3；AC-2 / AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs` | 删 `PathRule` / `PathRules` import 与 pathRules 用例组（`:472-625`）；夹具 helper `load(root: &Path)` 改按新签名（`root.to_str()` + `known()` 返回 `Vec<String>`）；形状锚改两键 + 新公开类型形状（`IgnoreRule` 扁平五字段；新严格性用例编写归测试相位） | C5；测试面机械随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs` | 删 `open_rules` / `closed` helper 与 pathRules 三组用例（`:5154` / `:5361` / `:5424`）、内联豁免用例组（`:778-953`）、`ArchiSuppressVia` import；`suppressed` 断言换五键；配置豁免夹具补 `checks` 且 `IgnoreRule` 字面量换扁平五字段；`version, 4` 断言 9 处 → 5；边夹具删 `inline_ignore: None` | C5；测试面机械随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs` | 删 `ArchiSuppressVia` 往返用例与 import；`ArchiDriftSuppressedEntry` 构造 / 往返换五键；`version: 4` 夹具与全部版本断言 4 → 5 | C5；测试面机械随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs` | 边夹具删 `inline_ignore: None`（`:114`） | C5；测试面机械随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/tree_test.rs` | 旧夹具 `豁免键不参与文件树`（`:1063-1065`）的 `ignore` 条目缺 `checks`（新校验下 `Err`）⇒ 补 `"checks": ["undeclaredDependency"]`（pair 合法形态；用例只验 ignore 键不参与文件树）；**测试相位机械随动**（AC-7 点名） | C5；AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs` | 源码自证 `api_check零配置读取` 的调用点断言随 `drift::check` 过滤后的源码形态（`for finding in crate::api::check(crate::api::ApiCheckInput {`）随动；**测试相位机械随动**（AC-7 点名） | C5；AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs` | 4 个读本仓根用例（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根：临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model` + `models`）并写新形态 `config.json`（两键；成对条目带 `checks: ["unfulfilledDeclaration"]`；`resolve单文件归属一步到位` 另建 `archi_tool.rs` 源文件保 `exists = true`）；四条断言面逐条保留、换根不换断言、不删用例、MUST NOT 改本仓配置绕过；**测试相位执行**（AC-7 点名；夹具形态见 C13 / DD19） | C13；AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs` | 删 `INLINE_IGNORE_PREFIX` 常量、`inline_ignore()` 函数、`DependencyEdge.inline_ignore` 字段与 `edges.push` 处的 `inline_ignore(&source, fact.line)` 调用点；模块 doc 首段去「内联豁免标记」 | C4；AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs` | 删内联豁免 8 个用例（`:722-820`）与 `inline_ignore` import；边摘要元组去 `inline_ignore` 字段；模块 doc 改口 | C5；测试面机械随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib.rs` | `pub use drift::config::{CheckConfig, IgnoreRule};` → `pub use drift::config::{load_config, CheckConfig, IgnoreRule};`（`load_config` 的 crate 根出口——契约见证行 `const _: LoadConfig = super::load_config;` 的 `super::` 起点） | C1；契约见证（op `load_config`） |
| `packages/desktop/src-tauri/crates/core/archi/src/relation.rs` | `facts_at` 的 `load_config` 调用改传 `root.to_str().ok_or_else(|| "工作区根路径不是合法 UTF-8".to_owned())?` 与 `known` 切片（`Vec<String>` 收集一次） | C1；`load_config` 签名契约化的调用点随动（`edge_facts` 签名不变） |
| `packages/desktop/src-tauri/crates/core/archi/src/resolve.rs` | `resolve(root: &str, …)` 的 `load_config` 调用改传入口 `&str` 根（在 `Path::new` 遮蔽之前）与 `known` 切片 | C1；`load_config` 签名契约化的调用点随动 |
| `packages/desktop/src-tauri/crates/core/archi/src/tree.rs` | `file_tree` 的 `load_config` 调用改传 `root.to_str()` 与 `known` 切片 | C1；`load_config` 签名契约化的调用点随动（`file_tree` 签名不变） |
| `packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs` | 删「`范围开关类型可从config模块命名`」整测（`:1041-1058`）；「`根面零再导出范围开关与入口缺席类型`」名单与反证收缩为 `EntryAbsence`（`PathRule` / `PathRules` 断言删） | C5；AC-3 |
| `packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs` | `DRIFT_CASES` 摘除 `inline-suppressed` 行（登记 case 21 → 20；`:1238` 计数与 `:496` 注释随动）；两处 `version` 4 → 5 断言（`:1339-1353` / `:1475`）；`config-suppressed` 行随新金样 | C5；AC-4 |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/config-suppressed/config.json` | `ignore[0]` 补 `"checks": ["undeclaredDependency"]`（新形态） | C5；AC-4 |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/expected/*.json`（余 22 份） | 金样面随 `version` 4 → 5 与 `config-suppressed.full.json` 的 `suppressed[]` 五键（`{ kind: "undeclaredDependency", element: null, from: "App.Billing", to: "App.Auth", reason }`）更新；重录（`DESKTOP_GOLDEN_REWRITE=1`）归测试相位执行 | C5；AC-4 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **生成物（本相位已落盘）**：经 `archi_contract(action = "generate")` 重生成——+`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 三 struct、+`pub type LoadConfig` 与见证行 `const _: LoadConfig = super::load_config;`、`ArchiDriftKind` doc 随描述位更新；**MUST NOT 手改** | C12；涉及模块 api 列「本相位不写」的 v2 改口落实 |

#### 删除文件

| 文件 | 说明 |
|---|---|
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/inline-suppressed/models/01-app.toml` | `inline-suppressed` 语料整目录摘除（内联豁免下线） |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/inline-suppressed/repo/src/auth/token.ts` | 同上 |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/inline-suppressed/repo/src/billing/x.ts` | 同上 |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/expected/inline-suppressed.full.json` | 同上（金样同步删） |

<!-- 新增文件：本模块零新增源文件。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `load_config` | `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs` | 修改 | `pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>` | 两键封闭；`ignore` 双形态锚点互斥校验、`checks` 必填非空 + 21 值 + arity 匹配、`reason` 非空白、锚点 FQN 存在性；`pathRules` 成未知键 `Err`；文件缺失 → 空配置（冷启动零豁免、零报错）；根收 `&str`（入口 `Path::new`）、`known` 收切片 | 进契约（op `load_config`，同名同签名同类型） |
| `check` | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs` | —（公共面不变：签名与返回类型零变化） | `pub fn check(input: CheckInput<'_>) -> Result<Report, CheckError>` | 八处抑制点改按「锚点命中 ∧ `kind` ∈ `checks`」过滤并逐条留痕（`suppressed[]` 五键）；过滤在 `derive_status` 之前；第 3 层内联分支删除；`api::check` 保持零配置。**行为变化见 C3 / 数据模型「抑制生效点」** | —（非契约 op：`CheckInput<'_>` 借用根 + `CancelFlag` + `CheckError` 三值语义在契约词汇边界之外，DD15） |

> 其余 `pub` 面（`api::check` / `drift_severity` / `severity` / `drift_fix_scope` / `api_fix_scope` / `resolve` / `trace_*` / `edge_facts` 等）**零签名零行为改动**；`drift/config.rs` 的 `CheckArity` / `drift_arity` / `api_arity` / `check_entries` / `allowed_checks` 与 `drift/mod.rs` 的五个查表 / 留痕 helper 均为私有，不列本表。`check` 的「—」不是漏登记：其公开签名 / 返回类型逐字不变，行为变化由契约拥有的三类型承载（见「契约面处置」）。

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `CheckConfig` | `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs`（`drift::config` 与 `lib.rs` 根再导出保留） | 修改 | 两键 `{ ignore: Vec<IgnoreRule>, exclude: Vec<String> }`；删 `path_rules`；`Default` 手写 impl（空配置）。**契约 `$defs.CheckConfig` 生成**（手写定义删除） | 进契约（`$defs` + `properties` 导出） |
| `IgnoreRule` | 同上 | 修改 | 扁平五字段 `{ element: Option<String>, from: Option<String>, to: Option<String>, checks: Vec<String>, reason: String }`（DD1 改判 v2；两形态互斥由 `load_config` 校验保证）。**契约 `$defs.IgnoreRule` 生成** | 进契约（`$defs` + `properties` 导出） |
| `IgnoreAnchor` | — | **不新增（撤回）** | v1 稿的载荷联合枚举（`Element(String)` / `Pair { from, to }`）没有契约线面；随 DD1 改判消解 | 不适用（无该类型） |
| `PathRule` | `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs` | 删除 | `pathRules.disabled[]` 条目类型，随第三键下线 | 删除·本就未声明 |
| `PathRules` | 同上 | 删除 | `pathRules` 形状，随第三键下线 | 删除·本就未声明 |
| `ArchiDriftSuppressedEntry` | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`（`pub use crate::ArchiDriftSuppressedEntry;`） | 修改 | 五键 `{ kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }`；锚点恰一种形态（`element` 有值或 `from` + `to` 有值，另一形态为 `null`）；`via` / `file` / `line` 删除。**契约 `$defs.ArchiDriftSuppressedEntry` 生成**（手写 struct 删除） | 进契约（`$defs` + `properties` 导出） |
| `ArchiSuppressVia` | 同上 | 删除 | 豁免来源二值枚举（`config` / `inline`）随内联下线退役 | 删除·本就未声明 |

#### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `ignore` | `.dev-team/architecture/config.json`（解析于 `core/archi/src/drift/config.rs`） | 修改 | 数组（两形态条目） | `[]` | 第 2 层忽略规则；每条必须命中 `checks` 才抑制 |
| `ignore[].element` | 同上 | 新增（线面字段） | `string`（模型内元素 FQN） | 无（与 `from` / `to` 互斥，必填其一形态） | 单元素锚点：只认该元素（无 `to` 的检查） |
| `ignore[].from` | 同上 | 修改 | `string`（模型内元素 FQN） | 无（元素对形态必填两项） | 成对锚点：引入方 / 定级依据侧 |
| `ignore[].to` | 同上 | 修改 | `string`（模型内元素 FQN） | 无（元素对形态必填两项） | 成对锚点：被引入方 / 目标侧 |
| `ignore[].checks` | 同上 | 新增 | `string[]`（21 值封闭、非空） | 无（**必填**，缺或 `[]` 即 `Err`） | 要免的检查项；形态 × 值 arity 必须匹配 |
| `ignore[].reason` | 同上 | 沿用 | `string`（非空白） | 无（必填） | 豁免理由（可审计） |
| `exclude` | 同上 | 沿用 | `string[]`（文件级 glob，目录以 `/**` 收尾） | `[]` | 扫描排除（逐字沿用） |
| `pathRules` | 同上 | 删除 | — | — | 旧第三键；`deny_unknown_fields` 下成未知键 `Err` |

> **本仓存量配置（C13 · D9 v4 不迁移）**：`.dev-team/architecture/config.json` **不修改**（保持无 `checks` 旧 pair 形态；用户裁决：迁移令变更内门禁无法通过——旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败，属预期环境约束）；该文件不在任何模块 `path` 内 ⇒ 归 `### 无归属`（本批零改动）；新严格解析下读本仓根配置非法属预期残余，既有 4 个读本仓根 `resolve_test` 改读夹具根（AC-7）。

#### 契约资产

接口定义 `Archi.schema.json` 与模块文档 `Archi.md` 位于 `.dev-team/architecture/models/Backend/Core/`（`archi_resolve` 映射 `element = null`，无元素覆盖）⇒ 归 **`### 无归属`**（**本相位已落盘**）；本模块的 `lib.i.rs` 生成物见上表（**本相位已重生成**）。

### 模块 Backend.Infra.ArchiRuntime

- **入口**：`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/archi/`
- **修改意图**：内部实现（公开面不变：runner 本体零逻辑改动，配置非法与 `passed` 口径经既有单点传导）

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs` | `:3116` 夹具 `{"pathRules": {"disabled": [{"rule": "ancestorContainment", "reason": "跨 crate 嵌套语料"}]}}` → `{"ignore": [{"from": "App.Inner", "to": "App", "checks": ["ancestorContainment"], "reason": "跨 crate 嵌套语料"}]}`（`ancestorContainment` 的 `from` = 子元素、`to` = 最近持 `path` 祖先，按 `(from, to)` 精确匹配）；注释去 `pathRules`；`:1616` 的 `report.version, 4` → 5 | C11；AC-7 |
| `packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs` | `version: 4` 夹具 → 5；`back.version, 4` / `report.version, 4` / `json!(4)` / 落盘文本 `"version": 4` 断言 → 5；源码自证 `pub(crate) const REPORT_VERSION: u32 = 4;` → `= 5;` | C11；AC-4（proposal 未点名、`REPORT_VERSION` 4 → 5 的机械随动） |

<!-- 新增文件：无。 -->
<!-- 公共函数 / API：零公开面改动（runner 本体零逻辑改动，`CheckError::Config` 透传路径逐字不变）。 -->
<!-- 类型定义：零。 -->
<!-- 配置：零配置键改动（`runner_test.rs` 的夹具是测试数据，不是产品配置）。 -->

#### 契约资产

`LocalArchiCheck`（schema 在盘）与 `ArchiRuntime.md`（在盘）**不受本批面影响**——schema 零改动；`ArchiRuntime.md` 的 `:52` 旧语义段落属 `### 无归属` 的契约资产改写（实现相位）。

### 模块 Backend.Infra.AgentRuntime

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：修改行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs` | `check_problems` 的 `suppressed` 范围过滤改 `scope.keeps(&[entry.from.as_deref(), entry.to.as_deref(), entry.element.as_deref()], &[])`（`file` 字段已删；files 入参传空；三锚点皆 `Option`）；其余槽位 / `budgeted` / 预算逻辑零改动；模块 doc 相应改口 | C9；AC-6 |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs` | `逐条给原因且抑制面带六字段` 改新五键断言（`kind` / `element` / `from` / `to` / `reason`；`via` / `file` / `line` 零命中）；suppressed 夹具换五键；import 去 `ArchiSuppressVia`（仅换形，新用例编写归测试相位） | C9；AC-6（测试面机械随动） |
| `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` | `:53` 的 `config.json` 句替换为「两键 + `checks` 必填 + 两形态 + `reason` 必填」新句（见 C10）；`pathRules` 整句删（全文零 `pathRules` / `archi-ignore-next-line`） | C10；AC-6 |
| `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs` | `知识config三键且索引与入口三态链零命中` 改两键 + `checks` 必填断言（`pathRules` 逐键断言删）；体量四数（两处精确 `assert_eq!` 现 8164 / 8353；两门限 8970 / 9159）按新实测同批重冻，模块头 / 测试 doc / 失败文案 / `体量门限文案随动` 旧数字同步 | C10；AC-6 |

<!-- 新增文件：无。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `check_problems` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs` | 修改 | `pub(crate) fn check_problems(report: &Report, artifacts: &archi::ArchiApiCheck, scope: Option<&CheckScope>) -> Value` | `archi_check` 响应与收口 notice 的唯一投影点（crate 内面，非跨 crate 导出）；`suppressed` 范围过滤改 `[from, to, element]` 三锚点、files 传空；出线形状随 `ArchiDriftSuppressedEntry` 换面（core 单点）；`budgeted` / 分槽 / `truncated` / `artifacts` 零改动 | 无可用契约（接口定义不在盘） |

#### 类型定义

<!-- 无新增 / 修改的导出类型；`CheckScope` 形状逐字不变，`ArchiDriftSuppressedEntry` 换面归 Backend.Core.Archi。 -->

#### 契约资产

**接口面留白 / 无可用契约**：`AgentRuntime.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` 缺口），本批不补写；`AgentRuntime.md` 亦不在盘（既有缺口）。导出面上表条目按「无可用契约」登记，导出面语义登记在 `desktop-archi-agent` delta spec 的 `## Module Contract`。

### 模块 Desktop.Views.Architecture

- **入口**：未声明（`archi_detail` 的 `resolvedEntry.absence = undeclared`——不补、不推定）
- **覆盖**：`./packages/desktop/src/views/architecture/`
- **修改意图**：修改行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/views/architecture/lib/drift-marks.ts` | `report.suppressed` 读取段换五键：迭代全部条目（**不按 `kind` 过滤**）；`entry.from === null \|\| entry.to === null` ⇒ `continue`（单元素锚点条目无对应边）；成对锚点按 `` `${entry.from}->${entry.to}` `` 置 `exempt`（`reason` 沿用「后条覆盖」）；`unfulfilled` 派生与冲突优先级零改动；注释更新 | C6；AC-5 |
| `packages/desktop/src/views/architecture/lib/drift-marks.test.ts` | `suppressed()` helper 换五键；`via` 参数化用例改 `kind` 换形；畸形夹具换形；零 `via` 断言（新用例编写归测试相位） | C6；测试面机械随动 |
| `packages/desktop/src/views/architecture/components/architecture-panel.tsx` | `exemptVias: Map<string, 'config' \| 'inline'>` → `exemptKinds: Map<string, string[]>`（迭代 `report?.suppressed ?? []`，`from` / `to` 缺失的条目跳过，按报告序去重追加 `entry.kind`）；`<ArchitectureDashboard … exemptKinds={exemptKinds} />`；注释更新 | C6；AC-5 |
| `packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` | 两处 `suppressed` 夹具换五键；`toContain('config')` → kind 断言；空 suppressed 用例随动 | C6；测试面机械随动 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 内部 `RelationSelection` 字段 `exemptVia` → `exemptKinds: string[] \| null`；`selectionOf` / props `exemptVias: Map<string, 'config' \| 'inline'>` → `exemptKinds: Map<string, string[]>`；注释更新 | C6；AC-5 |
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | 内部 `RelationSelection` 字段 `exemptKinds: string[] \| null`；向 `RelationInfo` 传 `exemptKinds={selection.exemptKinds}` | C6；AC-5 |
| `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx` | `RelationInfoProps.exemptVia: 'config' \| 'inline' \| null` → `exemptKinds: string[] \| null`；`RelationFacts` 解构换名；空态③ 文案 `已豁免（{kinds.join(' / ')}）：{relation.reason ?? '无理由'}`（kinds 缺席 / 空退化为 `未知`）；优先级与其余段零改动 | C6；AC-5 |
| `packages/desktop/src/views/architecture/components/dashboard/relation-info.test.tsx` | 夹具 `exemptVia` → `exemptKinds`；`['config', 'inline']` 参数化改 kind 清单断言；「未知来源」用例改 kinds 缺席退化 `未知`；其余空态优先级用例字段名随动 | C6；测试面机械随动 |

<!-- 新增文件：无。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `driftMarks` | `packages/desktop/src/views/architecture/lib/drift-marks.ts` | 修改 | `export function driftMarks(report: ArchiDriftReport \| null, graph: ArchiGraph): ArchiGraph` | 只读报告三段（`errors` ∪ `warnings` ∪ `suppressed`）；`suppressed[]` 迭代全部条目、单元素锚点条目跳过；成对锚点 `(from, to)` 置 `exempt`（不按 `kind` 过滤）；零判定、零 IO |
| `ArchitecturePanel` | `packages/desktop/src/views/architecture/components/architecture-panel.tsx` | 修改 | `export function ArchitecturePanel({ root, mode }: ArchitectureCanvasProps): React.JSX.Element` | props 不变；内部 `exemptVias` → `exemptKinds`（`Map<string, string[]>`，`from` / `to` 缺失条目跳过）；零新 invoke |
| `ArchitectureDashboard` | `packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 修改 | `export function ArchitectureDashboard({ graph, root, mode, driftError, apiFindings, exemptKinds }: { graph: ArchiGraph; root: string \| null; mode: CanvasMode; driftError: string \| null; apiFindings: ArchiApiFinding[]; exemptKinds: Map<string, string[]> }): React.JSX.Element` | prop `exemptVias` → `exemptKinds`；`selectionOf` 按 `from->to` 取 kind 清单 |
| `ArchitectureNode` | `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | 修改 | `export function ArchitectureNode(props: { graph: ArchiGraph; focus: string \| null; setFocusOverride: (focus: string) => void; driftError: string \| null; selectedEdge: RelationEdge \| null; onSelectEdge: (edge: RelationEdge \| null) => void; inspector: InspectorInputs }): React.JSX.Element` | 内部 `RelationSelection` 字段 `exemptVia` → `exemptKinds: string[] \| null`；向关系态面板透传 |
| `RelationInfo` | `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx` | 修改 | `export function RelationInfo({ root, edge, relation, state, exemptKinds, onRetry }: RelationInfoProps): React.JSX.Element` | 空态③ 文案「已豁免（{kind 清单}）：{reason}」替代 `exemptVia`；`kind` 清单为该元素对全部成对抑制条目的 `kind`（去重、报告序、` / ` 联接）；四态优先级与面板八段零改动 |

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `RelationInfoProps` | `packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx` | 修改 | `exemptVia: 'config' \| 'inline' \| null` → `exemptKinds: string[] \| null`（其余字段不变；导出 interface） |

> `RelationSelection` / `InspectorInputs`（`architecture-dashboard.tsx` / `architecture-node.tsx` 内部 interface，未导出）字段随动见上表；`ArchitectureCanvasProps` 零变化。

<!-- 配置：零配置键改动。 -->

#### 契约资产

`Architecture.schema.json` 在盘且**接口面留白**（`$defs {}` + `properties {}`）；本批零新增模块导出（组件内部 props 非导出接口面；`index.ts` 仍只导出 `ArchitectureView`，签名不变）⇒ 两侧一致。模块文档 `Views/Architecture.md` 的旧语义段落改写属 `### 无归属`（实现相位）。

### 模块 Desktop.GeneratedBindings

- **入口**：`none`（`resolvedEntry.absence = disabled`）
- **覆盖**：`./packages/desktop/src/types/generated/`
- **修改意图**：修改行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | `bindings:export` 再生成：`ArchiDriftSuppressedEntry` 五键（`kind: string` / `element: string \| null` / `from: string \| null` / `to: string \| null` / `reason: string`）、`ArchiSuppressVia` union 删除、`ArchiDriftKind` JSDoc 随 `Archi.schema.json` 描述位重生成；**MUST NOT 手改** | C7；AC-5 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | `ArchiDriftSuppressedEntrySchema` 五键（strict）、`ArchiSuppressViaSchema` 删除；**MUST NOT 手改** | C7；AC-5 |

<!-- 新增文件：无（`bindings.zod.check.ts` 零 diff）。 -->
<!-- 公共函数 / API：生成物是命令面投影，不是手写导出面；零新增命令 / 零新增 DTO 类型。 -->
<!-- 类型定义：生成类型随 core DTO 出线（见上表），不另列。 -->
<!-- 配置：零。 -->
<!-- 契约资产：`api = none`（无接口定义）；生成物不是接口定义。 -->

### 模块 Desktop

- **入口**：未声明（`resolvedEntry.absence = undeclared`）
- **覆盖**：`./packages/desktop/src/`
- **修改意图**：内部实现（无产品代码变更，只测试面断言随动）

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/lib/ipc.test.ts` | `suppressed` 夹具换五键（`{ kind: 'undeclaredDependency', element: null, from: 'App.Auth', to: 'App.Billing', reason: '迁移期' }`）；`ARCHI_NESTED_WRONG_TYPES` 的 `suppressed[0].line` 换 `suppressed[0].kind` = `42`；`ARCHI_NULLABLE_PATHS` 的 `suppressed[0].file` / `line` 换 `suppressed[0].element` / `from` / `to`；`ARCHI_OUT_OF_VOCAB` 删 `suppressVia 词外值` 行；删 `it.each(['config', 'inline'])('suppressed[0].via …')` 用例；注释同步 | C8；AC-5 |

<!-- 新增文件、公共函数 / API、类型定义、配置：无（产品代码零改动；`ARCHI_DRIFT_KINDS` 十值断言不变）。 -->

#### 契约资产

`Desktop.schema.json` 不在盘 ⇒ 无可用契约（本批无产品接口变化，不补写）。

### 模块 Backend.Shell（proposal 涉及模块 · 窄例外 AC-9）

- **入口**：`packages/desktop/src-tauri/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/src/`
- **修改意图**：内部实现（无产品代码变更，仅 AC-9 授权窄例外的两份测试文件断言随动）

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | `DTO_TYPES` 名单（`:368`）删 `"ArchiSuppressVia"`；长度断言（`:1371-1372`）`121` → `120`（失败文案旧数同批校正）；`ARCHI_DRIFT_DTO_TYPES`（`:2706`）`[&str; 12]` → `[&str; 11]` 并删 `:2715` 的 `"ArchiSuppressVia"`，上方注释（`:2704` 「14 结构 / 词汇段 = 16 条」）旧数同批校正 | C14；AC-9（窄例外） |
| `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs` | 两处 `assert_eq!(report["version"], 4, "报告版本 4")`（`:2785` / `:6173`）→ `5`（文案同批） | C14；AC-9（窄例外） |

<!-- 新增文件：无。 -->
<!-- 公共函数 / API：无（两份测试文件零公开 API；命令面 / all_commands! 注册表 / lib.rs 等其余文件零 diff）。 -->
<!-- 类型定义：无。 -->
<!-- 配置：无（测试断言随动，非产品配置）。 -->

#### 契约资产

`Shell.schema.json` / `Shell.md` 不在盘（`archi_detail` 的 `assets.interface.present = false`；既有 `schemaMissing` / doc 缺口，`api = declared`）⇒ **接口面留白 / 无可用契约**；本批不补写、接口面不受影响（AC-9 限定两份测试文件，其余 `Backend.Shell` 文件零 diff）。

### 模块 Backend.Core.Foundation（proposal 涉及模块 · 无文件改动）

- **入口**：`packages/desktop/src-tauri/crates/core/foundation/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/foundation/`
- **修改意图**：内部实现（公开面不变；**零文件改动**）

proposal 的 `Backend.Core.Foundation` 行是「零代码改动（仅规范措辞）」：`workspace-layout-resolution` delta 的 `archi_config_path` 括注由「豁免元素对 / 扫描排除 glob / `pathRules` 开关」改为「`ignore` 按检查项屏蔽 / 扫描排除 glob」——这是 **spec 文本** 的措辞修订（已在本 change 的 delta spec 内），`crates/core/foundation/` 零文件改动（`archi_config_path(root)` 签名与行为逐字不变，消费者零变化）。本清单不为该模块登记任何文件。

<!-- 修改文件 / 新增文件 / 公共函数 / API / 类型定义 / 配置 / 契约资产：全部零（本模块零文件改动；`Foundation.schema.json` 不承载本批面）。 -->

### 无归属

| 文件 | 原因 | 修改内容 |
|---|---|---|
| `packages/desktop/package.json` | 不在任何模块的 `path` 覆盖范围内（`archi_resolve` 映射 `element = null`，非源码文件；proposal「未归属锚点」已登记） | 归档时 `version` `0.7.86` → `0.7.87`（AC-8）；`src-tauri/tauri.conf.json` 经 `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行不动 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 不在任何模块的 `path` 覆盖范围内（`archi_resolve` 映射 `element = null`——元素 `path` 只覆盖源码目录，`.dev-team/**` 全模型零覆盖；同先例 `2026-12-11-archi-graph-agent-tools` 的 Q-21）。**契约资产（接口定义）** | **本相位已落盘（契约对齐）**：+op `load_config`；+`$defs` `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` + `properties` 三条 `$ref` 导出（`$defs` 39、`properties` 24 键）；`$defs.ArchiDriftKind.description` 去 `pathRules` 措辞改按 `ignore` 成对条目 `checks` 屏蔽；`$comment` 补看护配置 / 抑制留痕口径；既有 8 op / 36 `$defs` 结构与导出零改动 |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 同上（**契约资产（模块文档）**） | **本相位已落盘（同批）**：「契约面」段补契约拥有的看护配置 / 抑制留痕三型 + `load_config` op + `check` 不入 op 的理由；「不变量」段改豁免两层 + 两级锚点 + `checks` 必填非空 + 范围判据改按 `checks` 屏蔽；「本版 `4`」→「本版 `5`」；尾部过时的「本元素 `$defs` 为空」段改写为「`$defs` 收跨元素边界真正接触的形态」 |
| `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.md` | 同上（**契约资产（模块文档）**） | 实现相位：`:52` 「`path` 的范围判据…可按规则名关闭（`pathRules`…）」改写为按 `ignore` 成对条目 `checks` 按检查项屏蔽（恒提示，只关报告） |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 同上（**契约资产（模块文档）**） | 实现相位：`:128` 「`suppressed[]` → `exempt` 边（理由与来源 `config` / `inline` 随面板呈现）」改 `kind` 清单 / 单元素锚点条目跳过；`:152` 空态③「已豁免（来源 + 理由，来源未知显「未知来源」）」改「已豁免（`kind` 清单）+ 理由」 |
| `.dev-team/architecture/config.json` | 不在任何模块的 `path` 覆盖范围内（`archi_resolve` 映射 `element = null`，非源码文件；proposal「未归属锚点」已登记）。**本仓看护配置**（非契约资产，不为它新建元素） | **零改动**（D9 v4：不迁移）——保持无 `checks` 旧 pair 形态；用户裁决不迁移（变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败，门禁无法通过，属预期环境约束）；新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 暂 `CheckError::Config`）；既有 4 个读本仓根 `resolve_test` 改读夹具根（C13 / AC-7） |

> 未列入本清单的相邻未归属文件：`packages/desktop/src-tauri/tauri.conf.json` 与 `packages/desktop/src-tauri/Cargo.toml` 零改动（版本纪律见 AC-8）。

### 禁止修改文件

以下为 proposal「禁止修改模块」（1 个：`Desktop.Views.Changes`）经 `archi_detail` 覆盖范围翻译的文件面（**MUST NOT 进入变更清单**）：

| 模块 FQN | 覆盖范围（模型声明） | 翻译出的文件 |
|---|---|---|
| `Desktop.Views.Changes` | `./packages/desktop/src/views/changes/` | `packages/desktop/src/views/changes/**`（含详情页与 `agent/` / `flow/` 等子目录）——复用 `Desktop.Views.Architecture` 的共享画布组件，suppressed 形状变化在共享组件内消化，复用方源码零改动 |

> `Backend.Shell` 已按 proposal 回溯修订（Q-1 裁决）移出禁止修改模块：AC-9 窄例外授权的两份测试文件（`src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs`）登记在 `### 模块 Backend.Shell` 变更清单内；其**其余文件**（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs`、`all_commands!` 注册表等）仍属禁止修改面，零 diff。
>
> 若实现期发现必须改动其中任一文件，写入「待决问题」并回 proposal 裁决，本设计**不静默纳入**。

## 数据模型 (Data Model)

**持久化面三处**：`<archi_dir>/config.json`（手写看护配置，经 `foundation::layout::archi_config_path` 定位）· 报告 JSON（`reports/archi/<ts>.json`，`infra/archi` 落盘，`version = 5`）· 无数据库 / 无本地库表 / 无迁移。**零新模型声明**（`graph/model/*.toml` 零字节改动）。

### 看护配置 `<archi_dir>/config.json`（两键）

- 字段面封闭：`ignore` / `exclude`（`deny_unknown_fields` 保留）；文件缺失 ⇒ `{ ignore: [], exclude: [] }`（冷启动合法起点，零豁免、零报错）。
- `ignore[]` 每条恰是两形态之一（`element` 与 `from` / `to` 互斥；**线面与内存同形**——`IgnoreRule` 由契约 `$defs` 生成，扁平五字段）：

| 形态 | 线面字段 | 内存形态（Rust：`$defs.IgnoreRule` 生成） | 适用检查项 |
|---|---|---|---|
| 单元素锚点 | `element` + `checks` + `reason` | `IgnoreRule { element: Some(..), from: None, to: None, checks, reason }` | 单元素 10 值 |
| 元素对锚点 | `from` + `to` + `checks` + `reason` | `IgnoreRule { element: None, from: Some(..), to: Some(..), checks, reason }` | 成对 11 值 |

- 形态不完整 / 混写：`{ element, from }` / `{ element, to }` 混写、`{ from }` 缺 `to`、`{ to }` 缺 `from`、三者皆无（缺锚点）⇒ 一律 `Err`（文案点名第 N 条与成因）。
- `checks` **必填、非空**：缺 `checks` 或 `[]` ⇒ `Err`（**不是「全免」**）；`checks` 值域 = 封闭 21 值（`ArchiDriftKind::ALL` 十值 + `ArchiApiFindingKind::ALL` 十一值，无重名）；由两组 `ALL` 拼出（漂移 ALL 序 + 契约 ALL 序，不去重）；未知值 `Err` 并列全 21 合法值。
- 形态 × `checks` arity 不匹配 ⇒ `Err` 并列「本形态可用检查项」（单元素 10 值 / 成对 11 值，词表序过滤）。
- `element` / `from` / `to` 须模型内元素 FQN（`known` 校验；非 FQN / glob 形态 `Err`）；`reason` 必填非空白；`exclude[]` 逐字沿用。
- **持久化口径**：手写文件（`<archi_dir>/config.json`）；读面唯一 = op `load_config(root, known) -> CheckConfig`（契约）。
- **本仓存量配置（v4 · 不迁移）**：本仓 `.dev-team/architecture/config.json` 保持无 `checks` 旧 pair 形态（`Desktop.Views.Changes.Agent` → `Desktop.Components.Ui`）——用户裁决不迁移（变更内门禁的旧版解析器读新形态会 `unknown field checks` 解析失败，门禁无法通过；预期环境约束）；新严格解析下读本仓根配置非法（`CheckError::Config`）属预期残余（本仓 `archi_check` 在迁移另办前暂不可用）；既有 4 个读本仓根的 `resolve_test` 改读夹具根（C13 / AC-7）；迁移延后至桌面端含新解析器后另办（届时补 `checks: ["unfulfilledDeclaration"]`，语义等价）。

#### 21 值 × 锚点 arity 表

```
单元素锚点（10 值）—— 条目写 element
  漂移 3：pathNotFound / noPath / apiWithoutPath
  契约 7：apiEntryMissing / apiMissing / apiUndeclared / apiUnexpected /
          apiConstructorDeclared / docMissing / schemaMissing
          （锚点只认 finding.element；target 或 null、或为本元素内符号名 / 名字清单，不参与匹配）

元素对锚点（11 值）—— 条目写 from / to
  漂移 7：undeclaredDependency / unfulfilledDeclaration / unusedDeclaration /
          undeclaredApi / globImport / siblingOverlap / ancestorContainment
  契约 4：apiShadowing / apiNestedCrossCrate / apiRefMissing / apiRelationMismatch
          （映射：条目 from = finding.element，条目 to = finding.target）
```

### 报告线格式（`ArchiDriftSuppressedEntry` · `REPORT_VERSION = 5`）

```jsonc
"suppressed": [
  { "kind": "unfulfilledDeclaration", "element": null,
    "from": "App.Billing", "to": "App.Auth", "reason": "迁移期临时直连，见 ADR-0007" },
  { "kind": "apiWithoutPath", "element": "App.Ghost",
    "from": null, "to": null, "reason": "存量：path 待补" }
]
```

- 五键恒在场（null 照出）：`kind: String`（21 值词表线格式词，开放值集文档化）；锚点恰一种形态——单元素条目 `element` 有值、`from` / `to` 为 `null`；元素对条目 `from` / `to` 有值、`element` 为 `null`（由构造点保证，struct 字段松）。**形状持有者 = 契约 `$defs.ArchiDriftSuppressedEntry`**（生成 struct；`drift::report` 只再导出）。
- 零 `via` / `file` / `line`；`ArchiSuppressVia` 枚举删除；`REPORT_VERSION` 5（`version` 列兼容说明：`5` `suppressed` 条目重做——`+kind` / `+element` / `−via` / `−file` / `−line`，`ArchiSuppressVia` 退役）。
- 其余字段（`errors` / `warnings` / `apiFindings` / `model` / `scan` / `status`）形状与语义逐字不变；`status` 推导序不变（`skipped → errors → noChanges → warnings → clean`）；`passed` 三合取不变（被抑条目已在 `derive_status` 之前移出桶）。
- **持久化口径**：报告 JSON（`reports/archi/<ts>.json`，`infra/archi` 落盘）；无库表。

### 抑制生效点（8 处，统一规则：锚点命中 ∧ `kind` ∈ `checks`）

| # | 判据（`kind`） | 产出桶 | 锚点形态 | 匹配键 |
|---|---|---|---|---|
| 1 | `noPath` / `apiWithoutPath` | `model.warnings` | 单元素 | `element == 元素 FQN` |
| 1 | `pathNotFound` | `model.warnings` + `warnings` | 单元素 | `element == 元素 FQN`（一次判定覆盖该元素全部缺 path 条目） |
| 2 | `siblingOverlap` / `ancestorContainment` | `warnings` | 元素对 | `(from, to)` 精确（`siblingOverlap` 取模型声明序左 / 右；`ancestorContainment` `from` = 子、`to` = 最近持 path 祖先） |
| 3 | `undeclaredDependency` | `warnings` | 元素对 | `(from, to)`（`from` = 引入方） |
| 4 | `unfulfilledDeclaration` | `errors` / `warnings` | 元素对 | `(from, to)`（`from` = 引入方 / 定级依据侧） |
| 5 | `unusedDeclaration` | `errors` / `warnings` | 元素对 | `(from, to)` |
| 5 | `undeclaredApi` / `globImport` | `warnings` | 元素对 | `(from, to)`（新通道；此前不吃旧豁免） |
| 6 | 契约 11 值 | `apiFindings`（`api::check` 产出后过滤） | 7 值单元素 / 4 值元素对 | 单元素：`finding.element == element`；元素对：`(finding.element, finding.target) == (from, to)` |

- 被抑条目 MUST NOT 出现在 `errors[]` / `warnings[]` / `model.warnings[]` / `apiFindings[]`，逐条进 `suppressed[]`。
- `api::check` 保持**零配置**（签名与源码零改动）；过滤发生在 `drift::check` 装配 `api_findings` 之后、`derive_status` 之前。
- 「配置了但无违例」的死豁免不报（现状口径逐字不变）。

### 匹配与留痕口径

- **单元素条目只认 `element`**（不做任一侧模糊匹配）；**元素对条目按 `(from, to)` 精确成对匹配**（`siblingOverlap` 写反不命中）。
- **留痕去重（DD5）**：每个 `(kind, 锚点)` 命中在 `suppressed[]` 恰留一条（`push_suppressed` 按 `(kind, element, from, to)` 去重）；同一 `kind` 同锚点下的多条产出（`pathNotFound` 多 `path`、`undeclaredApi` 的 `apis` / `types` 两清单、同锚点多条契约判据）共用一条留痕；`reason` 取首个命中规则的理由（同锚点同 kind 的重复规则命中取首条）。
- **豁免层序**：声明（第 1 层）> 配置 `ignore`（第 2 层）；内联注释第 3 层已删。
- 契约判据过滤「先元素锚点后成对锚点」的两次查表至多命中其一——依据是配置校验已拒绝形态 × `checks` 不匹配（同 `kind` 只可能被一种锚点形态的规则列入）。

## 依赖 (Dependencies)

### 运行时依赖

- **零新增**：`crates/core/archi` 仍只用既有 `serde` / `specta` / `foundation` / `sha2` 等；`crates/infra/agent` / `crates/infra/archi` 零新 crate；`packages/desktop` 前端零新 npm 包；`packages/desktop/src-tauri/Cargo.toml` 零版本改动。
- 消费关系零变化：`Backend.Core.Archi` → `Backend.Core.Foundation`（`archi_config_path`）；`Backend.Infra.AgentRuntime` / `Backend.Infra.ArchiRuntime` → `Backend.Core.Archi`（报告 / 判定）；`Desktop.Views.Architecture` → `Desktop.GeneratedBindings`（绑定）。**零新增边**。

### 构建 / 测试依赖

| 依赖 | 用途 |
|---|---|
| `archi_contract(action = "generate")` | 契约生成物重生成（`lib.i.rs`：+三 struct + `LoadConfig` 别名与见证行 + `ArchiDriftKind` doc）——**本相位已执行**；实现相位 schema 若再改须重跑（当前 `archi_check` 的 `artifacts` 三类差异为空） |
| `pnpm run bindings:export`（`export-bindings` 工具） | 再生成 `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts`（生成物，MUST NOT 手改）；须在 `Archi.schema.json` 描述位改写（已落盘）与 `lib.i.rs` 重生成（已落盘）之后执行，并先于 `Desktop.Views.Architecture` 的前端视图改动（C6）执行 |
| `DESKTOP_GOLDEN_REWRITE=1` | 语料金样显式重写开关（余 22 份 `expected/*.json` 重录 `version` 5 与 `config-suppressed` 新 `suppressed` 形状）；**重录执行归测试相位**（本文件的 tasks 不执行金样重录） |
| 既有回归命令（测试相位执行） | Rust 工作区测试与 `vp test`（AC-7 由测试相位执行，不在本文件的 tasks 内） |

## 决策留痕

| # | 议题 | 结论 | 被拒备选 / 理由 |
|---|---|---|---|
| DD1 | `IgnoreRule` 的 Rust 形状（proposal 待定 · 由 design 定稿）——**v2 改判** | **扁平五字段、与线面同形**：`IgnoreRule { element: Option<String>, from: Option<String>, to: Option<String>, checks: Vec<String>, reason: String }`（契约 `$defs.IgnoreRule` 生成）；两形态互斥由 `load_config` 校验保证（线面 `RawIgnoreRule` 的 `Option` 字段 + 互斥校验） | v1 曾选「枚举锚点 `IgnoreAnchor { Element(String) / Pair { from, to } }`」——**v2 撤回**：带载荷的联合在契约词汇里没有线面（`Shape::PayloadUnion` 不 derive `Serialize`、渲染退化成 `VariantN`，`Archi.md` 已登记「带判别键的载荷联合没有线面」），接口定义非空 ⇒ 不走留白降级，故取契约可表达的扁平形；代价是「恰一种形态」从类型不变量退回校验不变量（由 `load_config` 的第 1 步 + 数据模型「看护配置」表钉死） |
| DD2 | 21 值词表与 arity 单点（proposal 待定） | 私有 `CheckArity` + 两组枚举的穷尽 `match`（`drift_arity` / `api_arity`）+ `check_entries()` 由两组 `ALL` 按「漂移 ALL 序 + 契约 ALL 序」拼出（不去重；两组词无重名）+ `allowed_checks(arity)` 词表序过滤；错误文案按同一序 `" / "` 拼接 | 拒「字面量 21 值数组 / 第二份枚举」：与 D3 的「不另造枚举」冲突且会随枚举演进静默漂移；拒「排序 / 去重另设规则」：拼接序确定即可（顺序只服务错误文案可读性，无契约语义） |
| DD3 | `checks` 的存储与规范化 | `Vec<String>` 存词表规范词（输入逐项 `trim` 后按词表命中即存 `as_str` 词）；重复项不报错、保留原序；成员判定按存在性 | 拒「存 `Vec<ArchiDriftKind / ArchiApiFindingKind>` 混合枚举」：要另造包装枚举（违 D3）；拒「检查项重复即 `Err`」：无 spec 要求、徒增噪音 |
| DD4 | `suppressed.kind` 的 Rust 形态 | 保持 `String`（D6 已裁）；**不设类型别名 / 新常量表**；构造点一律传 `ArchiDriftKind::as_str()` / `ArchiApiFindingKind::as_str()`（零字符串字面量） | 拒「`pub type CheckKind = String`」：无类型安全增益、徒增一个公共名；21 值单点已在 DD2 的验证侧 |
| DD5 | 留痕粒度：同 `(kind, 锚点)` 多条产出如何留痕 | **一条**（`push_suppressed` 按 `(kind, element, from, to)` 去重）：`pathNotFound` 多 `path`、`undeclaredApi` 两清单、同锚点多条契约判据共用一条留痕 | 拒「逐条 1:1 复写」：`suppressed` 五键不含 occurrences / 目标名，复写产出完全相同的重复记录，审计无增益；`reason` 取首条命中规则 |
| DD6 | 契约 11 值过滤的匹配方式 | 通用两查：先 `element_ignored(config, kind, finding.element)`、再 `pair_ignored(config, kind, finding.element, finding.target)`；依赖配置校验的「形态 × checks 不匹配即 Err」保证至多命中其一，运行期不复制 arity 表；过滤在 `derive_status` 之前 | 拒「`drift::check` 再写一份 7/4 分表」：第二份 arity 表（DD2 单点纪律）；拒「下沉到 `api::check`」：N1 已裁零配置 |
| DD7 | 前端 `kind` 清单聚合顺序与 `reason` 取舍（proposal 待定） | kind 清单按**报告出现序去重**（首次出现序）、文案 `已豁免（{kinds.join(' / ')}）：{reason}`；同元素对多条 suppressed 的 `reason` 维持 `driftMarks` 现行为「后条覆盖」；kinds 缺席 / 空退化为 `未知` | 拒「字典序」：与报告读序无关联且改变同一数据的呈现稳定性；拒「reason 改用首条 / 拼接」：改现状语义、无 spec 依据。分隔符 ` / ` 与词表列举口径一致 |
| DD8 | 单元素锚点条目在前端两处的处置 | `driftMarks` 与 `architecture-panel` 的 kind 索引都跳过 `from` / `to` 为 `null` 的单元素条目（无对应边）；不新建节点标记通道（N5） | 拒「把 element 条目塞进边键」：无对应边可标；拒「复活节点标记」：与 `desktop-archi-canvas`「节点标记不呈现」定案冲突 |
| DD9 | `mount.rs` 的 `archi_check` 描述是否顺带补句（proposal 标「可顺带 / 非必需」） | **不改**：现有句「suppressed 给被压制的问题与理由（豁免不等于存在）」不点名字段面，换形后仍成立；避免非必需 diff 牵动 `mount_test.rs` | 拒「补『每条带 kind』」：无 AC 要求，且描述不承载字段形状（形状归响应与 spec） |
| DD10 | 契约资产的相位处置（**v2 改判**） | **接口定义与模块文档同批在本相位落盘**：`Archi.schema.json`（+op / +`$defs`×3 / 描述位）+ `Archi.md`（契约面 / 不变量 / 版本段）+ `lib.i.rs` 经 `archi_contract(generate)` 重生成；`ArchiRuntime.md` / `Views/Architecture.md` 的旧语义段落 + `package.json` 版本行留实现相位 | 拒 v1 的「本相位零写入、实现相位同批」：接口定义非空 ⇒ T14 一致性核对要求 design.md 两表的修改 / 新增条目在接口定义有同名 op / 具名类型，「契约不覆盖」不属「接口为空 / 缺失」降级路径。拒「为对齐去改无关契约资产」：其余 18 份 schema 与既有 8 op / 36 `$defs` 结构零改动 |
| DD11 | 错误文案的最终措辞（proposal 待定） | 句式固定、逐条点名第 N 条：缺 `checks`（必填且非空，缺省不是「全免」）/ `checks` 不得为空 / 未知检查项 + 21 合法值 / arity 不匹配 +「本形态可用检查项」/ 混写 / 缺 `to` / 缺 `from` / 缺锚点 / 未知元素 FQN / 缺 `reason`。`exclude` 与既有 `Err` 包装文案逐字沿用 | 沿用 `parse_path_rules` 的封闭词表错误形态先例（`Err` 并列合法值）；`pathRules` 走 serde 未知字段既有包装 |
| DD12 | 范围判据两项的 always-on 与归属不变 | `path_range_entries` 恒算两判据（去 `closed` 闭包），只经成对 `ignore` 的 `checks` 屏蔽报告；归属与 `matched[]` / `unmatchedFiles[]` 零变化 | 与 spec「按检查项屏蔽只关报告、不改判定」同口径；删掉 `rules` 形参避免第二份开关 |
| DD13 | `load_config` 契约化的签名（**v2 新增**） | `pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`（op `load_config`）：根收 `&str`（入口 `Path::new(root)`）、`known` 收切片；调用点（`drift/mod.rs` / `relation.rs` / `resolve.rs` / `tree.rs`）传 `root.to_str().ok_or_else(...)`（文案沿用「工作区根路径不是合法 UTF-8」先例）与 `Vec<String>` 切片 | 拒「保留 `&Path` / `&BTreeSet<String>` 不入契约」：两者都在契约词汇之外（值位没有路径标量 / 集合无落点），接口定义非空 ⇒ 要么入契约要么失败；`resolve(root: &str, …)` 是最贴身先例（路径自证能力在入口换成一次 `Path::new`） |
| DD14 | `IgnoreAnchor` 的撤回（**v2 新增**） | 不新增该类型；两形态互斥判据留在 `load_config` 第 1 步 + 数据模型「看护配置」表（内存形态 = 线面形态） | 拒「为保留枚举另造 wrapper 类型 / 载荷联合进契约」：生成器对载荷联合的渲染退化（`VariantN` / 无 `Serialize`），进契约即坏生成物；拒「两形态拆两类型（`ElementRule` / `PairRule`）」：`CheckConfig.ignore` 需异构数组，契约数组只收同型元素 |
| DD15 | `check` 是否入契约 op（**v2 新增**） | **不入**：`pub fn check(input: CheckInput<'_>) -> Result<Report, CheckError>` 的签名与返回类型零变化，设计表「公共函数 / API」标「—（公共面不变）」；抑制行为变化由契约拥有的 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` + C3 八处生效点承载 | 拒「把 `check` 改成契约可表达签名」：`CheckInput<'_>` 借用根 + `CancelFlag`（取消信号，runner 的 `Stopped` 语义）与 `CheckError` 三值（`Stopped` / `Config` / `Scan`）都在契约词汇之外（`outcome` 恒 `Result<_, String>`），改写会拆掉取消与错误面且牵动 4 个驱动面与全部测试；拒「把 `CheckInput`/`CheckError` 搬进契约」：`Arc<AtomicBool>` 状态与借用生命周期无契约落点 |
| DD16 | D9 存量配置迁移（**v3 回溯修订** · 原 D9「同批不动」驳回 · **v4 撤回，被 DD18 取代**） | **同批迁移**：`.dev-team/architecture/config.json` 的旧 pair 条目补 `checks: ["unfulfilledDeclaration"]`（`from` / `to` / `reason` 逐字不动）——该关系已声明、扫描面无该 import，旧条目所抑正是 `unfulfilledDeclaration` ⇒ 补后新形态合法且语义等价（`suppressed` 恰一条、`status = warnings` 不翻 `errors`）；归 `### 无归属`（C13） | 拒「同批不动（原 D9）」：`resolve` / `tree` / `relation` 都经 `load_config` 读本仓配置，缺 `checks` 令 4 个既有 `resolve_test` 直接 `Err`、本仓 `archi_check` 与门禁 runner 完全不可用（与 AC-7 全绿硬冲突）；拒「补 `checks: ["undeclaredDependency"]`」：该条目抑制的是 `unfulfilledDeclaration`，补 `undeclaredDependency` 会让该边立刻产出 error 档 `unfulfilledDeclaration`、`status` 翻 `errors`，不是旧语义等价；拒「同批删旧条目」/「同批删模型边」：抹掉真实豁免意图与审计痕迹（且删边越出「零模型 delta」）；拒「兼容旧条目按旧语义反译」：隐式默认复辟（同 D2 拒案 ③） |
| DD17 | `Backend.Shell` 窄例外（**v3 回溯修订** · Q-1 裁决） | **仅两份测试文件入清单**（`### 模块 Backend.Shell`，修改意图 `内部实现`）：`src/bindings/mod_test.rs` 删 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`、注释旧数同批）；`src/commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` → 5（C14 / AC-9）。`Backend.Shell` 其余文件（命令面 / `all_commands!` 注册表 / `lib.rs` 等）零 diff | 拒「不开例外、留红等裁决」：AC-7 要求 `cargo test --workspace` 全绿，`ArchiSuppressVia` 退役 + `REPORT_VERSION` 5 令 7 测必红（同根因）；拒「把整块 `Backend.Shell` 移出禁止修改面」：越出窄例外授权（命令面 / 注册表 / `lib.rs` 本批无需动），AC-9 逐文件收口（零 diff 自查） |
| DD18 | D9 存量配置迁移的**用户裁决**（**v4 回溯 · 取代 DD16**） | **不迁移**：`.dev-team/architecture/config.json` 在本 change **零改动**（保持无 `checks` 旧 pair 形态）；迁移延后至桌面端含新解析器后另办；proposal v4 已同批修订 D9 / AC-1 / AC-7 与风险表；C13 改写为「夹具根 + 零改动」；tasks 阶段 9.5 改零改动确认 | 用户裁决「不可以迁移 config.json，变更内门禁无法通过」：门禁内旧版桌面端解析器读含 `checks` 的新形态会 `unknown field checks` 解析失败（**预期环境约束，非代码缺陷**）——DD16「同批迁移」的收益（读本仓根测试照常）让位于硬约束；连带处置：AC-7 钉住既有 4 个读本仓根 `resolve_test` 改读夹具根（断言面逐条保留、不删用例、MUST NOT 改本仓配置绕过）；新严格解析下读本仓根配置非法属预期残余（本仓 `archi_check` 暂不可用）。拒「静默保留 D9 v3 迁移计划」：实现相位照做会令变更内门禁无法通过；拒「设计相位直接改 proposal 决策」：决策表改判归 proposal 相位（已由 proposal v4 修订收口） |
| DD19 | 4 个读本仓根 `resolve_test` 的夹具根形态（AC-7 括注 · design 定稿） | **临时根 = 本仓模型语料副本 + 新形态配置**：私有 helper 建 `TempDir`，递归复制本仓 `.dev-team/architecture/graph/model/**` → `archi_graph_model_dir(temp)`、`.dev-team/architecture/models/**` → `archi_models_dir(temp)`；经既有 `TempDir::write_config` 写两键新形态 `config.json`（`exclude: ["openspec/**"]` + `ignore` 成对条目 `{from: "Desktop.Views.Changes.Agent", to: "Desktop.Components.Ui", checks: ["unfulfilledDeclaration"], reason: "该元素对仅测试文件引用（本仓测试文件跨元素引用不产生违例），非架构依赖"}`）；`resolve单文件归属一步到位` 在夹具根另建 `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（`exists = true`）、无主候选 `packages/desktop/scripts/new-feature.ts` 不建（`exists = false`）；四条断言面逐条保留、换根不换断言、不删用例；**不设**「本仓根在新解析下 `Err`」独立对账断言（AC-7 括注可选，由测试相位取舍） | 拒「在临时根只写模型不复制 `models`」：`resolve` 会计算三资产在盘事实，副本缺位让 `elements[].assets` 与读本仓根时不同形（违反「换根不换事实」）；拒「改本仓配置加 `checks`」：用户裁决 + 门禁环境约束（AC-1 / AC-7 明文 MUST NOT）；拒「删掉 4 条用例或改断言面」：AC-7 明令逐条保留；拒「把对账断言设为必需」：把「本仓配置未迁移」的过渡态固化成恒真条件，后续迁移 change 反成噪音 |

## 待决问题 (Open Questions)

- 无未决问题。原 Q-1 已由 proposal 回溯修订裁决（`Backend.Shell` 窄例外，AC-9）；原 Q-2 已由 proposal v4 修订收口（D9 改判「不迁移」、AC-1 末句改本仓 `config.json` 零改动、AC-7 明确 4 个读本仓根 `resolve_test` 改读夹具根、风险表同步）。
