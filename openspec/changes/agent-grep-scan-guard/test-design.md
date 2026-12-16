# 测试设计: agent-grep-scan-guard

> **输入**: 本目录 `proposal.md`（九项定稿 R1–R9、`### 涉及模块` 唯一条目 `Backend.Infra.AgentRuntime`、`### 禁止修改模块` 4 项、AC-1–AC-11）、`design.md`（DD1–DD8、架构组件 1–4、变更清单「模块 Backend.Infra.AgentRuntime」+「公共函数 / API」2 行 +「类型定义」3 行 +「### 无归属」+「### 禁止修改文件」+ 红线）、delta spec `specs/desktop-agent-execution/spec.md`（3 条 ADDED requirement 与全部 `#### Scenario:` + `## Module Contract`）。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节，不做静态检查，不产出评估结论，不写覆盖率归因。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`packages/desktop/src-tauri/crates/infra/agent`，crate `agent-runtime`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`src/lib.rs` 挂 `lib_test.rs`；`src/sdk/mod.rs` 挂 `tools_test.rs`）；`#[test]` / `#[tokio::test]`，断言 `assert!` / `assert_eq!` 带中文失败消息，中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；临时盘夹具用 `tempfile::Builder`（`tools_test.rs` 既有 `tempdir(tag)` / `root_of` / `write_rel`）；`tools_test.rs` 已导入 `crate::sdk::tools::{execute, input_path}`，常量以 `crate::sdk::tools::<CONST>` 同源引用（既有 `MAX_RESULT_BYTES` 先例）；源码形态自证用既有 `source_of(relative)`（`CARGO_MANIFEST_DIR` 相对真实读盘）。
> - 测试文件扩展名 `.rs`；本批测试落点均为既有 sidecar，无需新增 `mod` 挂载。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Infra.AgentRuntime`（`kind = package`、入口 `/ 覆盖 / 修改意图` 三项读数：`entry = …/infra/agent/src/lib.rs`、`覆盖 = ./packages/desktop/src-tauri/crates/infra/agent/`、`修改意图 = 新增行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **无可用契约**：接口定义不在盘（`assets.interface.present = false`，`api.status = "none"`、`contractPath = null`、`schemaPath = null`，既有 `schemaMissing` 债；模块文档 `AgentRuntime.md` 亦不在盘，既有 `docMissing` 债）⇒ 可核验原因 = 接口定义文件不在盘，退回 `design.md`「公共函数 / API」表 2 行（`MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES`）+ 修改文件表 / 架构组件 1–4 / DD1–DD8 的模块内面（grep 目录分支执行体经 `execute(_, "grep", _)` 分发可观测） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs`（既有，回归锚）+ 模块内既有 sidecar `…/infra/agent/src/sdk/tools_test.rs`（既有，改：本批全部增测承载） |
| 其余分组（`### 无归属` / `### 禁止修改文件`） | — | 无 | **无测试单元**：`packages/desktop/package.json` 版本行（`### 无归属`）→ 见 `## 不可测试项 2`；4 个禁止修改模块覆盖面（`crates/core/archi/**`、`crates/core/agent/**`、`src-tauri/src/**`、workspace `Cargo.toml`）为不改面 → 见 `## 不可测试项 3`；`sdk/mount.rs` 属红线零改动（其 grep `ToolDefinition` 零改动由既有定义面快照 + 源码负向自证作回归锚） | — |

> **测试面与落点的唯一表达**: `Backend.Infra.AgentRuntime` 入口已声明 ⇒ **恰一个**模块级章节，左侧写模块 FQN，右侧首项为入口同级 sidecar `lib_test.rs`，第二项为被修改的既有 sidecar `sdk/tools_test.rs`（章节标题即本批测试文件清单唯一表达）。模块内文件（`sdk/tools.rs` / `sdk/mount.rs` / `crates/infra/agent/Cargo.toml`）**MUST NOT** 另立文件级章节——它们的行为由模块级用例经 `execute(root, "grep", input)` 分发与源码自证覆盖，登记在 `## 间接覆盖`。
> **取数面边界**: 待测功能派生源只到 `design.md` 两表（接口定义不在盘，无契约面可取）与 `design.md` 现行设计 / delta spec 场景；**不 grep 源文件导出声明虚构条目**，生成物（`.i.*`）不进取数面（且 `lib.i.rs` 当前不在盘）。用例条件取 `design.md`（DD1–DD8、修改文件表、架构组件 1–4、数据模型、红线）与 delta spec 的 20 条 `#### Scenario:`，MUST NOT 只从 `design.md` 公共 API 两行复述。
> **契约资产核对（`design.md` 变更清单，模块模式）**: ① 模型声明 `.dev-team/architecture/graph/model/03-backend-infra.toml` 在盘、本批零 diff（`archi_detail`：`fileHash` 与 `topology` 读数在盘；`### 禁止修改文件` 明列 `.dev-team/architecture/graph/**` 零 diff）；② 接口定义 `.dev-team/architecture/models/Backend/Infra/AgentRuntime.schema.json` 与模块文档 `.dev-team/architecture/models/Backend/Infra/AgentRuntime.md` **不在盘**（既有 `schemaMissing` / `docMissing` 债；`design.md` 明写本批零契约资产写入、不补写整面接口定义 / 文档）⇒ 无有效契约，测试面退回 `design.md`「公共函数 / API」表，缺口如实登记 `## 不可测试项 1`（不以「由检查工具承接」转交）；③ 本批 `archi_contract(generate)` 零产出、生成物零写入。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 11 条 AC（AC-1…AC-11），每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | 双阈值常量与先到先停：`MAX_GREP_SCAN_FILES=10000`、`MAX_GREP_SCAN_BYTES=50*1024*1024` 落 `sdk/tools.rs`；只数文件（目录不计数）；`files > 10000` 或 `bytes > 50MB` 任一先到即停（同文件双跨 → 文件闸胜出）；被 `.gitignore` 屏蔽的条目先跳过、不计数 | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-2 | 闸门拒绝面：超闸返回 `Err`（`is_error=true` 的 ToolResult，run 不中断、模型同 turn 可自纠）；文案按先到的数分两种（文件：已枚举 10001 个文件 / 上限 10000 / 路径 / 指路；字节：累计 MB / 上限 50 MB / 路径 / 指路）；超闸前零 `read_to_string`（零内容读取，机械可查 + 行为断言） | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-3 | 走法：grep 目录分支不再用 `glob` 枚举，改 `read_dir` 递归 + `DirEntry::metadata`；不用 `ignore::WalkBuilder` 整包；`MAX_GREP_RESULTS=200` 与截断留痕「（结果超过 200 条已截断）」原样 | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-4 | `.gitignore` 屏蔽语义：`ignore` crate `Gitignore` 匹配（`!` 否定 / 目录型 / 带路径规则）；`require_git=false`（非 git 目录生效）；`hidden=false`（点文件 / 点目录照扫）；父级 `.gitignore` 链 + 逐目录嵌套 `.gitignore` 生效；`crates/infra/agent/Cargo.toml` 增 `ignore = { workspace = true }`（零新增包） | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-5 | 锚点豁免 L1：显式 `path` 自身免屏蔽；锚点内（含嵌套）`.gitignore` 仍生效；祖先 `.gitignore` 对锚点内子路径（`*.log` / 目录型 / 带路径规则）仍生效；不取 L1′（`parents=false`）；显式文件锚点走现行单文件分支（无屏蔽层、无闸、无首部） | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-6 | 锚点根 `*` 独立豁免：锚点根 `.gitignore` 任一行 trim 后为 `*` ⇒ 整份跳过；结果里不给「已豁免」提示、不列该层屏蔽；豁免后外层 `.gitignore` 与锚点内嵌套 `.gitignore` 仍生效；`*` + `!keep.txt` 全开副作用按已接受写入 spec | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-7 | 屏蔽路径回报：有屏蔽就显示首部一行（目录条目带 `/` 尾缀、文件条目无尾缀）；≤20 条；>20 条只列前 20 条 + `...`（不写总数）；无屏蔽零首部；根 `*` 全屏蔽（0 文件可扫）收敛一句不逐条列；超闸 `Err` 时若有屏蔽一并给出屏蔽行 | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-8 | 豁免 ≠ 免闸：显式 `path` 指向被 `.gitignore` 屏蔽且过阈的目录照样撞闸回 `Err`（按先到的数给文案） | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-9 | 上限与描述不变：`MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` 零改动；既有 `grep目录递归跳过二进制且命中上限截断留痕`（205 行全命中 → 201 行断言）不动且保持绿；`context` 展开行不计入命中数口径不变；`sdk/mount.rs` grep `ToolDefinition`（`description` / `parameters`）逐字不变 | `Backend.Infra.AgentRuntime`（模块级；`sdk/tools_test.rs`） |
| AC-10 | 范围与回归：产品面 diff 限于 `Backend.Infra.AgentRuntime`（`sdk/tools.rs` + `crates/infra/agent/Cargo.toml` + 测试相位随动的 `sdk/tools_test.rs`）；模型拓扑零改动（零新元素、零新边）；`Backend.Core.Archi` / `Backend.Core.Agent` / `Backend.Shell` 源码零 diff；workspace `Cargo.toml` 零 diff；`cargo test --workspace` 全绿（含 `sdk/tools_test.rs` 新测） | `Backend.Infra.AgentRuntime`（模块级既有断言复跑）；读数组（文件读数与执行门禁，见 `## 不可测试项 3`） |
| AC-11 | 版本交付（归档时执行）：`packages/desktop/package.json` `version` patch +1（当前 0.7.91 → 0.7.92）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项 2`） |

---

## 单元测试

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/tools.rs` / `sdk/mount.rs` / `crates/infra/agent/Cargo.toml` 均为模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（2 份均既有 sidecar：`lib_test.rs` 为入口同级回归锚；`sdk/tools_test.rs` 为被修改的既有 sidecar，承载本批全部增测）。

**测试面**：**无可用契约**（接口定义不在盘：`assets.interface.present = false`，`AgentRuntime.schema.json` / `AgentRuntime.md` 均不在盘，`archi_detail` 的 `api.status = "none"`；可核验原因 = 接口定义文件不在盘，既有 `schemaMissing` / `docMissing` 债）⇒ 退回 `design.md`「公共函数 / API」表 2 行（`MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES`）+ `design.md` 修改文件表 / 架构组件 1–4 / DD1–DD8 的模块内面（`grep_dir` 重写后经 `execute(root, "grep", input)` 可观测的目录分支行为、`ignore` 依赖接入、既有上限与 `mount.rs` 定义零改动锚）；`design.md`「类型定义」表三私有结构 `GrepWalk` / `GrepCandidate` / `GrepGate` 不导出、不属接口面，经行为面间接覆盖。**用例条件**取 `design.md`（DD1–DD8、修改文件表 ①–④、架构组件 1–4、数据模型、红线）与 `desktop-agent-execution` delta 的 20 条 `#### Scenario:`（含两种闸门文案、屏蔽首部行、收敛句、`*` 豁免、L1、200 截断留痕逐字模板）；缺口登记 `## 不可测试项 1`。**输出顺序不作用例判据**：`read_dir` 枚举序 OS 相关、spec 未承诺顺序，全部目录用例只用 `contains` / 行数计数 / 逐行集合断言，不按输出序断言（单文件 `context` 用例除外，既有）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（既有，改） | crate 根导出面零随动 1 行（既有根导出复跑 + 源码自证 `pub fn` / `pub struct` / `pub enum` 零新增、`pub(crate) const` 仅新增两常量） |
| `src/sdk/tools_test.rs`（既有，改） | 其余全部行（常量真值与源码自证 / 走法与目录分支 / 双闸与拒绝面 / `.gitignore` 屏蔽 / 锚点豁免 L1 / 根 `*` 豁免 / 屏蔽首部回报 / 豁免 ≠ 免闸 / 上限与定义零改动 / 既有用例零改复跑 / 入参边界） |

#### 待测功能

**`design.md`「公共函数 / API」（2 行；本模块无接口定义，测试面退回现行设计）**

- `MAX_GREP_SCAN_FILES`: `pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;`（`sdk/tools.rs` 常量区，`MAX_GREP_RESULTS` 之后）——扫描闸文件数阈值：只数文件（目录不计数）、被 `.gitignore` 屏蔽的条目不计数；`files > 10000` 停在第 10001 个文件（越闸文件不入候选）
- `MAX_GREP_SCAN_BYTES`: `pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;`（同址）——扫描闸字节阈值：`DirEntry::metadata().len()` 累加、`bytes > 50MB` 停；Err 文案按 `{:.1} MB`（1024² 基数）格式化、上限展示 `50 MB`

**本次变更的模块内面（`design.md` 修改文件表 / 架构组件 1–4 / DD1–DD8 / delta spec 场景）**

- 模块内面 · `execute` / `grep` 分发（公开签名与实现零改动；`metadata(path).is_dir()` → `grep_dir`）→ 目录分支重写：`read_dir` 递归 + `DirEntry::metadata`（不跟随符号链接；非文件非目录条目静默跳过、不计数；`read_dir` / 条目 / `metadata` 失败静默跳过；不用 `glob` 枚举、不用 `ignore::WalkBuilder` 整包）；同步枚举 + 既有 async 内容阶段（`tokio::fs::read_to_string` / `match_line_indices` / `render_file_hits` / 截断逻辑原样）
- 模块内面 · `.gitignore` 匹配链（DD1 / DD3）：`ignore::gitignore::Gitignore` 层链浅→深（祖先层 + 锚点根层 + 逐目录嵌套层，入栈 / 退出出栈）；匹配深→浅首个非 `None`（`Ignore` → 屏蔽、`Whitelist` → 可见且停、`None` → 继续）；`require_git=false` / `hidden=false` 落为不探测 `.git`、不判 hidden；不累计单 builder；不读 git 索引 / `.git/info/exclude` / 全局 gitignore；`add` / `build` 错误静默忽略
- 模块内面 · 锚点豁免 L1 与根 `*` 独立豁免（DD2 / DD3）：锚点自身从不参与匹配；祖先层对锚点内子路径仍生效（不取 L1′）；锚点根 `.gitignore` 任一行 trim 后为 `*` ⇒ 整份跳过（零提示、不列屏蔽、不记标记）；`*` + `!keep.txt` 副作用接受；仅锚点根享有（祖先层 / 嵌套层 `*` 照建）；`canonicalize(dir)` 失败 → `Ok(hits_body(vec![], pattern))` 空扫描
- 模块内面 · 双阈值闸与拒绝面（DD4）：逐文件判定序固定 `file_count += 1` → 文件闸判 → `byte_count += metadata.len()` → 字节闸判 → 入候选（同文件双跨 → 文件闸胜出）；越闸置 `GrepGate` 逐层回退；`walk.gate` 早退 → `Err(gate_error)`（拒绝面零 `read_to_string`，由 `cap_result` 兜底）；显式 ignored 目录照样受闸；显式文件锚点走现行单文件分支（无屏蔽层、无闸、无首部）
- 模块内面 · 屏蔽路径回报与结果拼接（DD6）：`BTreeSet<String>` 屏蔽清单（锚点相对 POSIX 路径，目录带 `/` 尾缀、文件无尾缀，去重 + 字典序）；`masked_segment` 两形态（`n ∈ 1..=20` → `已按 .gitignore 屏蔽 {n} 个路径：…`；`n > 20` → `已按 .gitignore 屏蔽：{前 20 条}、...`，不写总数）；`masked_header`（根 `*` 全屏蔽收敛句逐字；常规 `（{segment}）`；无屏蔽 `None`）；拼接序「首部行（有则）→ `\n` → `hits_body`（命中行 / `无匹配行: {pattern}`）→ 截断尾注「`（结果超过 200 条已截断）`」；`gate_error` 两模板（计数句；[屏蔽段无括号以 `；` 插入；]指路句）
- 模块内面 · 私有结构与九辅助函数（`design.md`「类型定义」表：`GrepWalk` / `GrepCandidate` / `GrepGate` + `walk_grep_dir` / `walk_dir` / `ancestor_layers` / `build_gitignore_layer` / `has_star_rule` / `match_mask` / `masked_segment` / `masked_header` / `gate_error`，均不导出、不属接口面）：无直测导出面，经 `execute(root, "grep", input)` 目录分支行为间接覆盖
- 模块内面 · `crates/infra/agent/Cargo.toml` 依赖接入（架构组件 4 / AC-4）：`[dependencies]` 增 `ignore = { workspace = true }`（紧跟 `glob = { workspace = true }` 之后）；`glob` 保留（glob 工具仍用）；其余依赖零改动
- 模块内面 · 上限、定义与导出面零改动锚（红线 / AC-9 / AC-10）：`MAX_GREP_RESULTS=200` 与截断留痕逐字不变、`MAX_RESULT_BYTES=50_000` 字节墙不变、`context` 展开行不计命中数、`sdk/mount.rs` grep `ToolDefinition`（`description` / `parameters`）逐字不变、`pub async fn execute` / `pub fn input_path` / `pub(crate) fn cap_result` 签名不变、crate 根导出面零新增

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES` 常量真值与类型锚 | 边界 | `crate::sdk::tools::MAX_GREP_SCAN_FILES == 10_000`（类型 `usize`）、`MAX_GREP_SCAN_BYTES == 50 * 1024 * 1024`（类型 `u64`，即 52_428_800）；源码自证：`sdk/tools.rs` 两常量定义行各恰 1 处且为 `pub(crate) const`（位于 `MAX_GREP_RESULTS` 之后）；`MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` 定义行逐字未动 | 单点（真值 + 源码自证） |
| `execute(root,"grep",…)` 目录分支正常递归 | 正向 | 既有 `grep目录路径递归匹配跨层级文件` 零改复跑：顶层 + `sub/` + `sub/deep/` 三文件命中行以 `display_base/相对路径:行号: 内容` 输出、路径 `/` 归一（Windows 反斜杠不出现）；断言只用 `contains`（不依赖枚举序） | 沿用既有（零改动） |
| 目录分支走法（源码自证 · AC-3） | 边界 | `source_of("src/sdk/tools.rs")`：`grep_dir` + 新增私有辅助函数区域零 `glob::glob`、零 `WalkBuilder`；全文件 `glob::glob` 仅 `glob` 工具内恰 1 处（grep 目录分支零命中）；`read_dir` 与条目 `metadata()` 走法在场；`ignore::gitignore` 引用（`Gitignore` / `GitignoreBuilder` / `Match`）在场；`walk_grep_dir` / `walk_dir` / `gate_error` 区域零 `read_to_string`（零内容读取结构面）；`grep_dir` 签名仍 `async fn grep_dir(dir: &str, matcher: &Regex, context: usize) -> Result<String, String>` | 单点（源码自证） |
| 空目录 / 仅目录零文件 | 边界 | 空目录（零条目、无 `.gitignore`）与仅嵌套空目录（如 `a/b/c/` 三层零文件）→ 均 `Ok("无匹配行: {pattern}")`，非 `Err`、无首部屏蔽行；目录不计数（不触发任何闸） | 参数化（2 形态） |
| 非常规条目 / 符号链接静默跳过 | 边界 | 目录内放一个符号链接（指向文件或目录；平台不支持创建时跳过本行断言）→ 不跟随、不计数、不递归、不记屏蔽、不崩溃；其余普通文件照常命中 | 单点（平台条件） |
| 文件闸恰阈通过 / 越阈拒绝（AC-1 / AC-2） | 边界 | ① 目录含 `MAX_GREP_SCAN_FILES`（10000）个 0 字节文件 → `Ok`（非 `Err`，按 pattern 返回命中或「无匹配行」）；② 追加第 10001 个文件 → `Err` 逐字模板 `扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 {display_base}；请缩小 path 到更具体子目录，或先用 glob 定位文件`；Err 经 `cap_result` 后原样（< 50 000 字节） | 参数化（2 形态） |
| 目录不计数（AC-1） | 边界 | ① 10000 个 0 字节文件 + 100 个空子目录（总条目 10100）→ 仍 `Ok`（目录不入 `file_count`）；② 0 文件 + 若干空子目录 → `Ok`「无匹配行」（不撞闸） | 参数化（2 形态） |
| 字节闸恰阈通过 / 越阈拒绝与 MB 格式化（AC-1 / AC-2） | 边界 | ① 50 个 1 MB 文件（累计恰 `MAX_GREP_SCAN_BYTES` = 52 428 800 B，文件数 50）→ `Ok`；② 追加 1 字节（50 MB + 1 B）→ `Err` 含 `扫描范围过大：累计已读 50.0 MB（上限 50 MB）——路径 {display_base}；请缩小 path 或改用 glob 定位文件`（`{:.1}` 一位小数）；③ 越至 50.5 MB（50 个 1 MB + 1 个 512 KB + 1 B）→ Err 含 `累计已读 50.5 MB`（舍入 + 1024² 基数锚） | 参数化（3 形态） |
| 同文件双跨 → 文件闸胜出（DD4） | 边界 | 10000 个 0 字节文件 + 第 10001 个文件 51 MB（稀疏 `set_len`；该文件本身亦超字节阈，若先累加字节即双跨）→ `Err` 为文件闸模板（含「已枚举 10001 个文件（上限 10000）」，全文不含「累计已读」与「MB」） | 单点 |
| 越闸无部分结果（AC-2） | 异常 | 目录中前若干文件内容全命中 pattern、第 10001 个文件越文件闸 → 整体 `Err`：不含任何 `路径:行号:` 命中行、不含「无匹配行」、不含「已截断」 | 单点 |
| 拒绝面零内容读取（AC-2 / spec 场景） | 边界 | ① 源码自证：`walk_*` 区域零 `read_to_string`；`if let Some(cause) = walk.gate` 早退位于内容循环之前（源码位置序在前）；② 行为：51 个 1 MB 稀疏文件（`set_len`，内容全 `\0`，不发生真实大写入）越字节闸 → `Err` 且零命中行、零截断尾注；③ 带可命中内容的文件混在越闸目录树 → 仍 `Err`（内容阶段未运行、无部分命中） | 单点（源码自证 + 行为） |
| 被屏蔽条目不计数（先屏蔽后计数） | 边界 | 锚点 `.gitignore` 屏蔽 `node_modules/`（内含 10001 个 0 字节文件）与 `big.bin`（51 MB 稀疏文件）；锚点另有 `visible.txt` 命中 pattern → `Ok`（不撞两闸），命中仅来自 `visible.txt`；首部行含 `node_modules/` 与 `big.bin` 各 1 条 | 单点 |
| 既有 200 命中截断留痕零改复跑（AC-3 / AC-9） | 回归 | 既有 `grep目录递归跳过二进制且命中上限截断留痕` 逐字复跑：205 行全命中文件 + 非 UTF-8 二进制（`.bin`）→ 201 行（200 命中 + 末行「（结果超过 200 条已截断）」） | 沿用既有（零改动） |
| 非 git 目录 `.gitignore` 生效 + 点条目照扫（`require_git=false` / `hidden=false`） | 正向 | tempdir 无 `.git`；`.gitignore` 含 `secret.txt`；文件 `keep.txt`、`secret.txt`、`.hidden.txt`、`.dev-team/visible.txt`、`.tsbuildinfo/cache.txt`（含 marker）→ 命中 `keep.txt` 与点文件 / 点目录文件；`secret.txt` 不命中；首部行逐字 `（已按 .gitignore 屏蔽 1 个路径：secret.txt）` 后接命中行 | 单点 |
| `hidden=false` 与 `.git` 无特判 | 边界 | ① 无 `.gitignore` 规则时，`.git/needle.txt` 与点目录 `.claude/a.txt` 均进入扫描并命中；② `.gitignore` 写 `.git/` → 首部列 `.git/`（一条、带 `/` 尾缀）且 `.git` 内零命中；点条目（`.eslintrc.js` / `.dev-team/`）两形态下均照扫 | 参数化（2 形态） |
| `!` 否定与最深优先（Whitelist 停） | 正向 | ① 同层 `.gitignore` = `*.log` + `!important.log`：`a.log` 屏蔽、`important.log` 命中，首部仅列 `a.log`；② 锚点根 `.gitignore` = `*.log`，`sub/.gitignore` = `!keep.log`：`sub/keep.log` 命中（深层 Whitelist 停、不再问外层）、`sub/drop.log` 被外层屏蔽并列入首部 | 参数化（2 形态） |
| 目录型规则整目录一条、不下降、否定翻不了案 | 正向 | `.gitignore` = `node_modules/` + `!node_modules/keep.txt`；`node_modules/keep.txt` 含 marker → 不命中；首部只列 `node_modules/` 一条（不逐条列内部文件、不列 `keep.txt`） | 单点 |
| 带路径规则（slash） | 正向 | `.gitignore` = `/top.txt` + `sub/deep/secret.txt`；文件 `top.txt`、`other/top.txt`、`sub/deep/secret.txt`、`other/secret.txt`（均含 marker）→ 屏蔽 `sub/deep/secret.txt` 与 `top.txt`，命中 `other/top.txt` 与 `other/secret.txt`；首部列两条锚点相对路径 | 参数化（2 规则） |
| 父级链 + 嵌套 `.gitignore` 同时生效（spec 场景） | 正向 | 祖先 `.gitignore` 含路径规则 `app/openspec.txt`（锚点 = 祖先下 `app/`）；`app/sub/.gitignore` 含 `nested_secret.txt` → `app/openspec.txt` 与 `app/sub/nested_secret.txt` 均屏蔽、同列首部（`openspec.txt`、`sub/nested_secret.txt`，字典序）；其余文件命中；`.gitignore` 文件自身不被规则屏蔽（可见） | 单点 |
| 多级祖先链逐级（浅→深） | 边界 | 根 / 中间 / 父三层中两层有 `.gitignore` 各屏蔽锚点内不同文件（`a.tmp` / `c.tmp`），一层无 `.gitignore`（不建层、不报错）→ 两条规则全部生效，首部列两条（字典序）；浅→深链由 `!` 行（深优先）叠加证明 | 单点 |
| 不读 `.git/info/exclude` / git 索引 / 全局 gitignore | 异常 | 仅由 `.git/info/exclude`（内容 `secret.txt`）屏蔽的 `secret.txt`（含 marker）→ 仍命中、无屏蔽首部（屏蔽源只认 `.gitignore` 文件链）；无 `.gitignore` 的目录零首部 | 单点 |
| `.gitignore` 形态边界（空 / 注释 / CRLF / 特殊字符名） | 边界 | ① 0 字节 `.gitignore` 与仅注释 + 空行 `.gitignore` → 无屏蔽、零首部；② CRLF 行尾规则（`secret.txt\r\n`）仍屏蔽 `secret.txt`；③ 规则含中文 / 空格 / emoji 文件名（`中文 文件.txt`、`emoji 🎉.txt`）→ 精确匹配、首部逐字保留名称；④ 注释与转义行（`#` 注释、`\#` 字面）按 ignore crate 语义生效，零 panic、零 Err | 表驱动（4 形态） |
| `.gitignore` 非文件 / 读失败静默忽略 | 异常 | ① 名为 `.gitignore` 的**目录**（内含文件）→ 不建规则层、不崩溃，其余文件照常命中、无首部；② `.gitignore` 不可读（按平台权限构造；不可构造时只保 ①）→ 静默不建层，扫描不中断、不记屏蔽 | 参数化（2 形态） |
| `crates/infra/agent/Cargo.toml` 依赖接入（源码自证 · AC-4） | 正向 | `source_of("Cargo.toml")`：`ignore = { workspace = true }` 恰 1 行且紧跟 `glob = { workspace = true }` 之后；`glob = { workspace = true }` 保留；其余依赖零改动；workspace 根 `packages/desktop/src-tauri/Cargo.toml` 的 `ignore = "0.4"` 行在盘（零新增包；`Cargo.lock` 零 diff 由 git 门禁核） | 单点（源码自证） |
| 锚点自身免屏蔽（L1） | 正向 | 祖先 `.gitignore` 屏蔽 `ignored_dir/`；锚点 = `root/ignored_dir`，内含 `inside.txt`（含 marker）→ 命中正常、`Ok` 非 `Err`；首部**不含** `ignored_dir/`（锚点自身从不参与匹配）、无屏蔽零首部 | 单点 |
| 祖先 `.gitignore` 对锚点内子路径仍生效（L1，不取 L1′） | 正向 | 祖先 `.gitignore` = `ignored_dir/` + `*.log` + `logs_dir/` + `ignored_dir/notes/outer_hidden.txt`；锚点 = `ignored_dir`（含 `x.log`、`logs_dir/a.txt`、`notes/outer_hidden.txt`、`notes/visible.txt` 均含 marker）→ 前三者被祖先规则屏蔽并列入首部（`logs_dir/`、`notes/outer_hidden.txt`、`x.log`，字典序），`notes/visible.txt` 命中；证明无 `parents=false` 分支 | 单点 |
| 锚点自己的 `.gitignore` 与嵌套 `.gitignore` 仍生效 | 正向 | 锚点 `ignored_dir/.gitignore` 含 `inner_secret.txt`；`ignored_dir/sub/.gitignore` 含 `nested_secret.txt` → 两文件均不命中、首部列出两条（`inner_secret.txt`、`sub/nested_secret.txt`）；其余文件命中；两份 `.gitignore` 文件本身可见（可被扫描） | 单点 |
| 显式文件锚点：无屏蔽层 / 无闸 / 无首部（AC-5） | 边界 | ① `.gitignore` 屏蔽 `secret.txt`，`path` 直指该文件 → 命中照常返回、结果无 `已按 .gitignore 屏蔽` 首部；② 单文件 51 MB（稀疏 `set_len`，pattern 取不命中串）→ `Ok("无匹配行: …")` 非 `Err`（显式文件无扫描闸）；③ 缺失路径 → 既有 `Err("读取失败: …")`（既有 `grep目录无命中返回占位_缺失路径回落文件读取错误` 末段复跑） | 参数化（3 形态） |
| 路径形态与显示基座（DD2） | 边界 | `path` 带尾斜杠（`{root}/dir/`）与不带（`{root}/dir`）两形态：均正常扫描，输出行 `display_base/rel` 无双斜杠 `//`、无反斜杠；目录名含空格 / 中文 / emoji（`中文 目录 🎉`）→ 命中行路径逐字保留名称与 `/` 分隔；屏蔽清单条目为锚点相对路径（无 `display_base` 前缀、无 `\`） | 参数化（2 形态） |
| 锚点根 `.gitignore` 含 `*` → 整份跳过、零提示 | 正向 | 锚点根 `.gitignore` = `*`；锚点内 `a.txt`、`sub/b.txt` 均含 marker、`.gitignore` 自身 → 全部可见可扫（含 `sub/b.txt` 命中）；结果无首部屏蔽行、全文不含「屏蔽」「豁免」字样 | 单点 |
| `*` 行 trim 形态与混写规则 | 边界 | ① 行 `  *  ` / `*\t` / ` *` 三形态均触发整份跳过；② `.gitignore` = `*.log\n*\n`（`*` 与非 `*` 规则同文件）→ 整份跳过 ⇒ `.log` 文件亦可见（`lines().any(trim == "*")` 判据）；③ `*` 位于注释 / 其他行之间同样触发整份跳过 | 表驱动（3 形态） |
| `*` + `!keep.txt` 副作用接受（AC-6） | 边界 | 锚点根 `.gitignore` = `*\n!keep.txt\n`；`keep.txt`、`other.txt` 均含 marker → 两者都命中（整份跳过、不只 `keep.txt` 可见，spec 明文认账）；无首部行 | 单点 |
| 根 `*` 豁免后外层与嵌套仍生效（AC-6） | 正向 | 祖先 `.gitignore` = `*.log`；锚点根 `.gitignore` = `*`；锚点内 `x.log`、`a.txt`、`nested/.gitignore` = `*`（`nested/b.txt` 含 marker）→ `x.log` 被祖先层屏蔽、`nested/b.txt` 被嵌套 `*` 屏蔽；`a.txt` 命中；首部 `（已按 .gitignore 屏蔽 2 个路径：nested/b.txt、x.log）` | 单点 |
| 祖先层 `*` 不豁免 → 0 文件可扫收敛一句 | 边界 | 祖先 `.gitignore` = `*`，锚点 = 其下子目录（锚点自有 `.gitignore` 为非 `*` 或不存在）→ 所有条目被祖先 `*` 屏蔽：`Ok` 首行逐字 `（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）`，次行 `无匹配行: {pattern}`；全文不含 `已按 .gitignore 屏蔽`（不逐条列） | 单点 |
| 嵌套 `.gitignore` = `*` 不豁免 | 边界 | 锚点有 `a.txt`（marker）+ `nested/.gitignore` = `*` + `nested/b.txt`（marker）→ `a.txt` 命中、`nested/b.txt` 被屏蔽；首部为常规形态 `（已按 .gitignore 屏蔽 1 个路径：nested/b.txt）`（非收敛句，因 `files` 非空） | 单点 |
| 首部行 6 条样本逐字（目录 `/` 尾缀、文件无尾缀、字典序） | 正向 | 目录内建 `.tsbuildinfo/`、`_stryker-tmp/`、`dist/`、`node_modules/`、`openspec/` 五个目录与 `pnpm-lock.yaml` 文件，`.gitignore` 逐条列出 → 首部行逐字 `（已按 .gitignore 屏蔽 6 个路径：.tsbuildinfo/、_stryker-tmp/、dist/、node_modules/、openspec/、pnpm-lock.yaml）`，`\n` 后接命中行 / `无匹配行: {pattern}` | 单点 |
| 屏蔽清单条数边界 0 / 1 / 20 / 21 | 边界 | 0 条 → 无首部；1 条 → `（已按 .gitignore 屏蔽 1 个路径：a.txt）`；20 条 → `（已按 .gitignore 屏蔽 20 个路径：` + 20 条全列、无 `...`；21 条 → `（已按 .gitignore 屏蔽：` + 前 20 条（字典序）+ `、...）`（无「21 个路径」/无总数、`...` 为 ASCII 三点） | 表驱动（4 形态） |
| 无屏蔽零首部 | 边界 | 无 `.gitignore` 与 `.gitignore` 零命中两形态：输出首行即命中行（`display_base/rel:行号: 内容`）或 `无匹配行: {pattern}`；全文不含 `已按 .gitignore 屏蔽` | 参数化（2 形态） |
| 首部行拼接序（首部 → 命中 / 占位 → 截断尾注） | 边界 | ① 有屏蔽 + 无命中 → 行 1 首部、行 2 `无匹配行: {pattern}`；② 有屏蔽 + 205 行全命中 → 行 1 首部 + 200 命中行 + 末行 `（结果超过 200 条已截断）`（共 202 行）；③ 有屏蔽 + 命中 ≤200 → 行 1 首部、其后直接命中行 | 参数化（3 形态） |
| 屏蔽清单去重与目录不展开 | 边界 | `.gitignore` 同时有 `node_modules/` 与 `node_modules`（及重复行、多规则命中同一目录）→ 首部只出现 `node_modules/` 一条、计数 1；目录被屏蔽即不下降 ⇒ 内部文件不额外列出（`node_modules/` 与 `node_modules/.pnpm/a.txt` 不会同时出现） | 单点 |
| 超闸 Err 带屏蔽段（两模板） | 异常 | 目录有屏蔽条目（如 `dist/`）且越闸：① 文件闸 → `扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 {display_base}；已按 .gitignore 屏蔽 1 个路径：dist/；请缩小 path 到更具体子目录，或先用 glob 定位文件`；② 字节闸 → `扫描范围过大：累计已读 {x:.1} MB（上限 50 MB）——路径 {display_base}；已按 .gitignore 屏蔽 …；请缩小 path 或改用 glob 定位文件`（屏蔽段无全角括号、以 `；` 分隔） | 参数化（2 形态） |
| 超闸 Err 无屏蔽时段拼接 | 异常 | 无屏蔽 + 越闸 → 文案逐字为模板（`——路径 {display_base}；请缩小…` 直接相接），无空屏蔽段、无多余 `；；`、无括号残留 | 单点 |
| 显式 ignored 目录照样撞文件闸（AC-8） | 异常 | 祖先 `.gitignore` 屏蔽 `ignored_dir/`；`ignored_dir` 含 10001 个 0 字节文件；`path` 显式指 `ignored_dir` → `Err` 文件闸模板（「已枚举 10001 个文件（上限 10000）」+ 路径 + 指路）；屏蔽段不含 `ignored_dir/`（锚点豁免仅免屏蔽、不免闸） | 单点 |
| 显式 ignored 目录照样撞字节闸（AC-8） | 异常 | 同上目录改为 51 个 1 MB 文件（文件数 51 < 10000）→ `Err` 字节闸模板（`累计已读 51.0 MB（上限 50 MB）——路径 …`） | 单点 |
| 命中上限与 `context` 口径不变（AC-9） | 边界 | ① 200 命中整 → 无截断尾注（恰 200 行）；② 201 命中 → 200 命中 + 尾注（201 行）；③ 目录分支 199 个命中行 + `context=1` → 输出行数 > 200 但无截断尾注（context 展开行不计入命中数）；④ `context` 0 / 缺省 / 1 / 极大（`u64::MAX`）→ 窗口 clamp 不 panic、不越界 | 参数化（4 形态） |
| `MAX_RESULT_BYTES=50_000` 字节墙兜底不变（AC-9） | 回归 | 既有 `cap_result四形态`、`cap_result两条调用点共用同一实现` 零改复跑；grep 目录命中体 > 50_000 字节（200 行 × 300 字节）→ `Ok` 末尾逐字 `（已截断：单结果超 50000 字节上限，仅保留前 50000 字节）` | 沿用既有 + 单点 |
| `sdk/mount.rs` grep 工具定义零改动（AC-9 / 决策 C） | 回归 | 既有 `定义清单恰为七工具且名称_描述_schema齐全` 与 `七通用定义体逐字快照_描述与required面零漂移` 零改复跑（grep `required` 恰 `["path","pattern"]`、描述前缀 `行级正则匹配`、`context` 属性在场、`pattern` 描述含「正则」）；`source_of("src/sdk/mount.rs")` grep 定义字面量负向自证：不含「扫描范围」「扫描闸」「.gitignore」「屏蔽」「10000」「50MB」等新判定词（判定细节未进 schema） | 沿用既有 + 源码自证 |
| 既有 grep 用例全量零改复跑 | 回归 | `grep多行多命中逐行返回且携路径行号`、`grep无命中与空文件返回非错误占位`、`grep正则语义匹配替换子串字面_中文与emoji行内容保真`、`grep_context上下文行窗口合并去重且组间以分隔符隔离`、`grep单文件context为0时窗口退化为裸命中行`、`grep目录路径递归匹配跨层级文件`、`grep目录递归跳过二进制且命中上限截断留痕`、`grep目录无命中返回占位_缺失路径回落文件读取错误` 逐字复跑；空 pattern / 非法正则 `Err("非法正则: …")` / 缺失路径 `Err("读取失败: …")` 文案不变 | 沿用既有（零改动） |
| `grep` 入参形态与边界（不变面） | 边界 | 缺失 `path` → `Err("入参缺失或非字符串字段: path")`；缺失 `pattern` → 同型 `pattern`；`path` / `pattern` 非字符串（数字 / null / 对象）→ 同型 Err；`pattern=""` → `Err("pattern 不得为空")`；`context` 非 u64（`-1` / `"1"` / `null` / 缺失）→ 视作 0 不 panic；多余键忽略 | 表驱动（4 形态） |
| 私有结构与九辅助函数（间接行为面） | 边界 | 经 `execute(root,"grep",…)` 目录分支覆盖（无导出直测）：`GrepGate::{Files, Bytes}` 由两闸模板行证；`GrepWalk.{files, masked, star_masked, file_count, byte_count, gate}` 由首部清单 / 收敛句 / Err 计数行证；`GrepCandidate.{abs, display}` 由命中行 `display_base/rel:行号` 与 canonical 同源匹配行证；`walk_grep_dir` / `walk_dir` / `ancestor_layers` / `build_gitignore_layer` / `has_star_rule` / `match_mask` / `masked_segment` / `masked_header` / `gate_error` 由对应行为行证；源码自证九辅助均私有（定义前无 `pub`）、各恰 1 处 | 单点（源码自证 + 间接行为） |
| 跨层 Err 形态与 run 不中断（工具层契约） | 回归 | `execute(root,"grep",超闸目录)` 返回 `Err(String)`（非 `Ok`、非 panic）；Err 经 `cap_result` 后原样返回；既有 loop 错误臂用例复跑（工具 `Err` → `is_error=true` 的 ToolResult 回灌且 run 正常收口，如 `policy拒绝时permission_denied记因与is_error回灌续轮不中断` / `会话链路缺intent的bash结果is_error且正文携记因`），证明撞闸不打断 run、模型同 turn 可自纠 | 回归 |
| crate 根导出面零随动（`lib_test.rs`） | 回归 | 既有 `crate根导出面锚定_组合根与查询面与既有门面re_export可达` 复跑；源码自证 `src/sdk/tools.rs` 中 `pub fn` / `pub struct` / `pub enum` / `pub async fn` 零新增（新增仅两处 `pub(crate) const`）；`pub async fn execute` / `pub fn input_path` 与 `pub(crate) fn cap_result` 签名不变（函数指针类型锚定）；`src/lib.rs` 未新增导出、未新增 `mod` 声明（`sdk/mod.rs` 测试挂载面零改动） | 单点（回归 + 源码自证） |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock · 文件系统与 `.gitignore` 链（真实盘面） | `tempfile::Builder` 合成真实目录树 + 真实 `.gitignore` 落盘 + 真实 `ignore::gitignore::GitignoreBuilder` 匹配；不替身 fs / `read_dir` / `metadata` / `read_to_string`——被测行为（递归枚举、字节累加、父级与嵌套规则、锚点豁免、`*` 探测）全部依赖真实盘面与 `ignore` crate 语义 | 全部目录分支行为用例 |
| 无 mock · 大体积夹具 | 文件海用 0 字节空文件（`File::create`），阈值级大文件用稀疏文件（`File::set_len`，内容全 `\0`）——只为提供 `metadata.len()` 读数，不写 50 MB 字面内容；不替身 `metadata`（否则闸门计数失真） | 文件闸 / 字节闸 / 同文件双跨 / 拒绝面零读取 / 显式 ignored 目录撞闸行 |
| 无 mock · 源码自证（`source_of` 既有夹具） | `source_of("src/sdk/tools.rs")` / `source_of("src/sdk/mount.rs")` / `source_of("Cargo.toml")` 真实读盘（`CARGO_MANIFEST_DIR` 相对），不替身文本 | 走法零 glob / 零 WalkBuilder / 枚举区零 `read_to_string` / mount 定义负向零命中 / 依赖行断言行 |
| 无 mock · 进程外依赖（零） | 本变更零网络、零子进程、零时钟、零环境变量读取（不读全局 gitignore、不依赖 `HOME` / 全局配置）；测试不设 env，天然隔离 | 全部用例 |
| 阈值常量同源引用 | 阈值边界用例引用 `crate::sdk::tools::MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES` 构造恰阈 / 越阈（同源）；常量真值另由独立字面量断言（`10_000` / `50 * 1024 * 1024`）与文案硬编码阈值（「上限 10000」/「上限 50 MB」）互证——常量搬错时真值行先红 | 文件闸 / 字节闸 / 同文件双跨行 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs`（改：常量区新增 `MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES` / `MAX_GREP_MASKED_LIST`；新增私有 `GrepWalk` / `GrepCandidate` / `GrepGate` + 九私有辅助函数；重写 `grep_dir` 并删 `glob::glob` 枚举；`execute` / `grep` 分发 / 单文件分支 / `hits_body` / `match_line_indices` / `merged_windows` / `render_file_hits` / `cap_result` 零改动） | 全部模块级用例（常量真值与源码自证、走法自证、双闸与拒绝面、`.gitignore` 屏蔽、锚点豁免 L1、根 `*` 豁免、首部回报、上限与定义零改动回归） | `design.md` 修改文件表 `sdk/tools.rs` 行（①–④）+ 架构组件 1–3 + DD1–DD6；文件是模块内实现体（入口 `lib.rs` 不导出 grep），公开可观测面为既有 `execute(_, "grep", _)` 分发 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/Cargo.toml`（改：`[dependencies]` 增 `ignore = { workspace = true }`，紧跟 `glob = { workspace = true }` 之后；`glob` 保留） | `crates/infra/agent/Cargo.toml` 依赖接入源码自证行 + 全部 `.gitignore` 屏蔽行为行（真实 `ignore` crate 匹配经该依赖编译进场） | `design.md` 修改文件表 `Cargo.toml` 行 + 架构组件 4 + DD7 / AC-4 |

> **不登记**：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（决策 C 红线，零 diff——其 grep 定义由既有定义面快照复跑 + 源码负向自证作回归锚，保留既有测试即可）；`.../src/lib.rs`、`.../src/sdk/mod.rs`（零改动）；`### 无归属` 的 `packages/desktop/package.json` 是版本行文件读数（见 `## 不可测试项 2`）；`sdk/tools_test.rs` / `lib_test.rs` 是本批测试文件（章节右侧已列），不属内部产品文件；`### 禁止修改文件` 四模块覆盖面零 diff（见 `## 不可测试项 3`）。另：`canonicalize` 失败竞态、`read_dir` 条目级 IO 故障等不可稳定构造的异常不设行为用例，其静默跳过语义按 DD5 / DD8 ⑥⑦ 归实现自查，不在本相位造用例。

---

## 不可测试项

| 文件或模块 | 原因 |
|---|---|
| `Backend.Infra.AgentRuntime`（接口定义 / 模块文档缺口） | `AgentRuntime.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`、`api.status = "none"`、`contractPath = null`、`schemaPath = null`），`AgentRuntime.md` 不在盘（`assets.doc.present = false`）——既有 `schemaMissing` / `docMissing` 债。`design.md` 明写本变更零公开导出（改动全在 crate 私有 / `pub(crate)` 面：`grep_dir` 私有重写 + 两 `pub(crate)` 常量 + 私有辅助），零契约资产写入、不补写整面接口定义 / 文档（`archi_contract(generate)` 零产出）。契约资产核对：模型声明 `.dev-team/architecture/graph/model/03-backend-infra.toml` 在盘且零 diff；接口定义 / 文档不在盘。⇒ 无有效契约，测试面退回 `design.md`「公共函数 / API」表两行（`MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES`）+ 修改文件表 / 架构组件 1–4 / DD1–DD8 / delta spec 场景（登记于模块级章节 `#### 待测功能`）；proposal 验收标准不要求接口协议落盘（无新增公开 API 协议），该缺口不阻塞本模块用例；接口真值归后续 api / doc 相位，MUST NOT 以「由桌面端检查工具承接」转交，MUST NOT 在本相位补写。 |
| `packages/desktop/package.json`（`version` 行，`### 无归属`；AC-11 归档时执行） | 版本号是交付纪律项，非行为单元：无公共函数 / API、无输入输出面，无法解析测试路径。判据由 `git diff HEAD -- packages/desktop/package.json` 的「版本行恰 +1 patch（0.7.91 → 0.7.92）」静态复核承担（AGENT.md 版本纪律 + design DD7）；`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随（MUST NOT 手改）、`src-tauri/Cargo.toml` 的 crate 版本行不随动，同为 `git diff` 判据。 |
| AC-10 的范围与回归读数组（零 diff 边界面 + 执行门禁） | 产品面 diff 限于 `Backend.Infra.AgentRuntime`（`sdk/tools.rs` + `crates/infra/agent/Cargo.toml`，加测试相位随动的 `sdk/tools_test.rs`）；`sdk/mount.rs` 零 diff（决策 C）；`### 禁止修改文件` 四个面（`crates/core/archi/**`、`crates/core/agent/**`、`src-tauri/src/**`、`packages/desktop/src-tauri/Cargo.toml`）与 `.dev-team/**`（模型声明 / 契约资产）、`Cargo.lock`（零新增包）零 diff；模型拓扑零改动（零新元素、零新边）；`cargo test --workspace` 全绿（含 `sdk/tools_test.rs` 新测）。这些是 `git diff --name-only` / `git status --porcelain` 静态门禁与执行门禁，不是可被单测断言的运行时行为；其中**有断言面**的部分（既有断言复跑、`mount.rs` 定义面快照与源码负向自证、`Cargo.toml` 依赖行源码自证、`lib_test.rs` 根导出面锚定）已登记在模块级章节，不在此重复。 |
