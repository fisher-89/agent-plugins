# 提案: agent-grep-scan-guard

> **变更**: agent-grep-scan-guard（explore 标题「Agent grep 扫描闸与 .gitignore 屏蔽（定稿整理）」）
> **日期**: 2026-12-16
> **状态**: draft（requirement 轮）
> **来源**: 本 change 目录 `explore.md` 全篇（§0 定稿速览 R1–R9 / §2 定稿规则细则 / §3 决策流 / §4 实测证据 / §5 代码与 spec 落点 / §6 已决记录 A–D / §7 迭代轨迹）。explore 的 `crates/...` 路径均相对 `packages/desktop/src-tauri/`。架构盘点经 `archi_resolve` / `archi_detail` / `archi_search` 取模型声明值（55 元素 / 49 带 `path`，非 legacy 模块模式），锚点全部落 `Backend.Infra.AgentRuntime`。
> **性质**: **运行时闸门轮**——只改 `Backend.Infra.AgentRuntime` 的 grep 目录分支执行体（`glob` → 自建 `read_dir` 递归 + `.gitignore` 匹配链）并加一个 crate 依赖；零新拓扑、零 IPC、零前端、零接口面、命中上限 200 不变。

---

## 问题

1. **grep 目录分支无扫描量闸**。现行 `sdk/tools.rs::grep_dir` 用 `glob("{base}/**/*")` 惰性全树枚举 + 每文件整文件 `read_to_string`，唯一的截断口径是命中数 200——**零命中大目录没有任何刹车**：整棵树枚举 + 每文件读一遍才回「无匹配行」。对 `wpsweb/client/app`（705,494 条目）实测 **30s 超时未跑完**；`node_modules`（35,989 文件）glob 全量 9.66s；`target` 全量 379,568 文件、`find` 27s。`tools::execute` 外无 timeout 护栏。
2. **目录枚举无 `.gitignore` 感知**。`glob` 默认 `require_literal_leading_dot: false` → `.git`（39,362 文件）照走；无 gitignore / 无任何剪枝——`node_modules`、`target`、`.tsbuildinfo`、`dist` 一律进入扫描与整文件读取。
3. **模型看不到「被屏蔽面」**。即使做了屏蔽，模型若看不到「哪些路径被屏蔽了」，「无匹配行」会被误读为「真的没有」——需要把被屏蔽路径回报到结果首部（有屏蔽就显示，≤20 条），并在超闸 `Err` 时一并给出。
4. **不能直接用既有 walker 先例**。`crates/core/archi/src/scan/mod.rs::walk_source_files` 是 `WalkBuilder` 先例，但 `WalkBuilder` **不吐 ignored 条目**——报不出「被屏蔽路径」清单；且走法选型实测 `read_dir` + `DirEntry::metadata` 在 Windows 上比 `glob` 快 3–5×（`DirEntry::metadata` 复用枚举缓存，`glob` 的 `fs::metadata` 每次开句柄）。
5. **spec 面空白**。`desktop-agent-execution/spec.md:499` 现行只有「grep 正则语义 + 上下文行 + 200 条上限维持」一句——无扫描量闸 / 无拒绝面 / 无屏蔽 / 无屏蔽回报条款。

---

## 提案

一句话：**给 SDK 引擎 grep 工具的目录分支换引擎：自建 `read_dir` 递归 + `ignore` crate 的 gitignore 匹配链，加双阈值扫描闸（10000 文件 / 50MB，先到先停，超闸回 `Err`）与 `.gitignore` 屏蔽（`require_git=false`、`hidden=false`，锚点豁免 L1 + 锚点根 `*` 独立豁免），被屏蔽路径首部回报（有屏蔽就显示，≤20 条 + `...`）；命中上限维持 200；工具描述不改。**

九项定稿（explore §0 R1–R9，均有实测证据，见 explore §2 / §4）：

| # | 规则 | 定稿 |
|---|---|---|
| R1 | 扫描闸阈值 | **10000 个文件 / 50MB 字节**，任一先到即停（文件闸拦小文件海、字节闸拦大文件目录） |
| R2 | 走法 | **自建 `read_dir` 递归 + `DirEntry::metadata`**（不用 `glob`、不用 `ignore::WalkBuilder` 整包——它不吐 ignored 条目，报不出被屏蔽路径） |
| R3 | 屏蔽 | `.gitignore` 语义（`ignore` crate 的 `Gitignore` 匹配）；**`require_git=false`、`hidden=false`**——任何目录都生效；点文件 / 点目录照扫 |
| R4 | 锚点豁免 L1 | 显式 `path` 自身免屏蔽；锚点内（含嵌套）`.gitignore` 仍生效；祖先 `.gitignore` 对锚点内子路径仍生效（= ignore crate / rg 默认语义，`parents=true`；**不选** L1′） |
| R5 | 根 `*` 独立豁免 | 锚点根 `.gitignore` 有一行 trim 后为 `*` ⇒ 该 `.gitignore` 整份跳过；已豁免的 `.gitignore` 结果里不再提示（不列屏蔽、不给「已豁免」提示）；`*` + `!keep.txt` 全开的副作用已接受 |
| R6 | 结果首部 | **有屏蔽就显示**：首部一行「（已按 .gitignore 屏蔽 N 个路径：…）」，**≤20 条、超出以 `...` 省略后面的**（不写总数）；根 `*` 全屏蔽（0 文件可扫）收敛一句 |
| R7 | 命中上限 | **维持 200**（`MAX_GREP_RESULTS=200`；超 200 截断留痕不动）；500 方案已撤回 |
| R8 | 豁免 ≠ 免闸 | 显式指定 ignored 目录照样受 R1 闸约束；显式文件 `path` 走现行单文件分支（无屏蔽层、无闸） |
| R9 | 单结果字节上限 | `MAX_RESULT_BYTES=50_000` 不变；200 命中（~16–20KB）不触字节墙 |

**闸门拒绝面（已决 A）**：超闸 = `Err`（`is_error=true` 的 ToolResult；模型在同一 turn 内可自纠），文案带「计了哪个数 / 阈值 / 指路」，按先到的那个给：

- 文件先到：`扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 <path>；请缩小 path 到更具体子目录，或先用 glob 定位文件`
- 字节先到：`扫描范围过大：累计已读 50.0 MB（上限 50 MB）——路径 <path>；请缩小 path 或改用 glob 定位文件`

超闸时若同时有屏蔽，屏蔽行一并给出；拒绝面**零内容读取**（走到闸即停，不 `read_to_string`）。

**枚举实现（已决 D）**：自建 `read_dir` 递归 + 逐目录 `Gitignore` 匹配链（父级 + 嵌套），不用 `ignore::WalkBuilder` 整包——`WalkBuilder` 不吐 ignored 条目，报不出「被屏蔽路径」；且自建链可边扫边记屏蔽清单。

**明确不做**：

- 不改命中上限（200 维持，500 已撤回）；不改 `MAX_RESULT_BYTES` 字节墙；
- **不改工具描述**（已决 C：`sdk/mount.rs` 的 grep `description` / `parameters` 保持原样——判定细节不进 schema，返回值已自描述，Err 文案 / 首部屏蔽行本身即渐进披露）；
- 不做 `glob` 之外的忽略源（只按 `.gitignore` 文件链；不读 git 索引 / `.git/info/exclude` / 全局 gitignore——`git ls-files --others --ignored --exclude-standard --directory` 78 行 2.3s，太慢不采用）；
- 不选锚点豁免 L1′（`parents=false`：外层规则对锚点内子路径全放开）；
- 不豁免 `*` + `!keep.txt` 副作用（整份跳过 → 全可见，已接受）；
- 不给 `tools::execute` 加 timeout（另有双阈值闸兜底，本变更不改超时面）；
- 不改 read / glob / ls / write / edit / bash 等其它工具执行体与事件面（`ToolResult` 词汇不变）；
- 不改模型拓扑（零新元素、零新边）。

**语义边界（要认账）**：

1. 屏蔽只覆盖 `.gitignore` 文件链（父级 + 嵌套）；`.git/info/exclude` / 全局 gitignore / git 索引不在射程；
2. `hidden=false` 且不特判 `.git`——`.git` 靠项目 `.gitignore` 挡（如 wpsweb `.gitignore` 第 4 行 `.git`、本仓 `.gitignore` 的 `.*/`），无该规则的项目由双阈值闸兜底；
3. 输出顺序从 glob 字典序变为 `read_dir` 枚举序（OS 相关）；spec 未承诺 grep 输出顺序；
4. 显式文件锚点无屏蔽层、无扫描闸（现行单文件分支原样）；
5. 锚点根 `*` 豁免是「整份跳过」，不做规则级求值（`ignore::gitignore::Gitignore` 公开 API 取不到规则清单，读文本 `lines().any(|l| l.trim() == "*")` 最直白）。

---

## 能力

### 新增能力

- 无（全部为既有能力的增量）

### 修改的能力

- **desktop-agent-execution** — ADDED「SDK 引擎 grep 扫描闸（双阈值有界枚举）」（`read_dir` 递归 + `DirEntry::metadata` 走法；`MAX_GREP_SCAN_FILES=10000` / `MAX_GREP_SCAN_BYTES=50MB` 双阈值先到先停、只数文件；超闸 `Err` 形态与两种文案；拒绝面零内容读取；豁免 ≠ 免闸；显式文件锚点免屏蔽免闸）；ADDED「SDK 引擎 grep 的 .gitignore 屏蔽与锚点豁免」（`require_git=false` / `hidden=false`；父级链 + 嵌套；锚点豁免 L1；锚点根 `*` 独立豁免与已豁免不提示；`ignore` 依赖接入）；ADDED「SDK 引擎 grep 屏蔽路径回报与上限不变」（首部屏蔽行、≤20 条 + `...`、根 `*` 全屏蔽收敛一句、超闸 Err 同带屏蔽行、200 命中上限与字节墙不变、工具定义零改动）。既有 requirement「SDK 引擎工具质量与单结果上限（L1）」的「grep 正则与上下文行」句与「200 条上限」句逐字不动。

### 规格增量文件

- `openspec/changes/agent-grep-scan-guard/specs/desktop-agent-execution/spec.md`

---

## 变更范围

**架构盘点（模块模式）**：`archi_resolve` 读数 = 模型 55 元素 / 49 带 `path`（非 legacy）；explore 锚点逐个映射：`packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` → `Backend.Infra.AgentRuntime`（via path，`exists=true`）、`sdk/tools_test.rs` → 同元素（`excluded=**/*_test.rs`）、`sdk/mount.rs` → 同元素、`crates/infra/agent/Cargo.toml` → 同元素；零无主锚点。`Backend.Infra.AgentRuntime` 无子元素（`children=[]`），既有 8 条出边 / 1 条入边全部沿用。

### 涉及模块

| 模块 FQN | 处理 | 预期 path（模型声明值） | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Infra.AgentRuntime` | 改：`sdk/tools.rs` 的 grep 目录分支重写（`glob` 枚举 → `read_dir` 递归 + `ignore::gitignore` 匹配链：父级 + 逐目录嵌套、`require_git=false`、`hidden=false`；锚点豁免 L1 + 根 `*` 整份跳过；双阈值先到先停 → `Err`；首部屏蔽清单 ≤20 条 + `...` / 根 `*` 全屏蔽收敛一句）；新增常量 `MAX_GREP_SCAN_FILES=10000`、`MAX_GREP_SCAN_BYTES=50*1024*1024`；`MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` 零改动；`sdk/mount.rs` grep 工具定义零改动（决策 C）；`crates/infra/agent/Cargo.toml` 增 `ignore = { workspace = true }`（workspace 锁已有 `ignore = "0.4"`，零新增包）；`sdk/tools_test.rs` 增测随动（测试相位） | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用：零新元素、零新边（`ignore` 是外部 crate，不进模型；`Backend.Infra.AgentRuntime` 既有 8 条出边 / 1 条入边零变化） | 无初稿（既有文档缺盘——`archi_detail` doc.present=false，既有缺口不属本相位补齐面；本变更零拓扑改动，不产生新文档面） | 无：接口定义不在盘（既有缺盘，无可用契约）；改动是 crate 内工具执行体，不出 IPC、不出 `SessionInjections`、不改事件词汇 |

**关系变更**：无（`from` → `to` 集合逐条沿用；新增依赖 `ignore` 是外部 crate 不进模型图；`Backend.Shell` → `Backend.Infra.AgentRuntime` 既有入边与 8 条出边零变化）。

**未归属锚点 / 待定拓扑**：

- `packages/desktop/package.json`（版本号 patch +1，沿 AGENT.md 版本纪律）——`archi_resolve` 映射为 `element = null`（非源码文件），不属任何模块面，记入风险表「未归属锚点」行；不为此新建元素。
- `packages/desktop/src-tauri/Cargo.toml`（workspace 依赖清单，`ignore = "0.4"` 已在 line 97）——归 `Backend`（package，`path = ./packages/desktop/src-tauri/`），本变更**零改动**。
- `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（既有 `walk_source_files` 先例，只供参考）——归 `Backend.Core.Archi`，零改动（见「禁止修改模块」）。
- `openspec/specs/desktop-agent-execution/spec.md` 属规格面，非源码锚点。

**待定（design 定稿）**：

- 屏蔽匹配链的数据结构（每层 `Gitignore` 对象链 / 逐层 `GitignoreBuilder` 累计）与根 `*` 探测时机（进锚点即读一次）；
- 屏蔽清单的收集、去重与排序口径（样本按字母序；是否随扫描序）；
- 首部行与「无匹配行」占位 / 截断留痕同时在场时的拼接顺序（首部行 → 命中 → 尾注）；
- 字节阈值的 MB 格式化（样本 `50.0 MB`，保留 1 位小数）与计数边界（`files > 10000` 停在第 10001 个文件）；
- 新常量可见性（`pub(crate)` / private）与 `grep_dir` 内子函数切分；
- `sdk/tools_test.rs` 增测清单（explore §5 已列：双阈值停、屏蔽、锚点豁免、根 `*` 豁免、屏蔽清单首部、200 命中截断）——归测试相位。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Core.Archi` | 既有 `walk_source_files`（`WalkBuilder` 先例）只作参考，源码零改动——`WalkBuilder` 不吐 ignored 条目，不被 grep 复用；`crates/core/archi` 属 core，不得反向依赖 infra 侧实现 |
| `Backend.Core.Agent` | 会话词汇 / `SessionInjections` / `AgentEvent` 事件面零改动（grep 返回文本与 `Err` 走既有 `ToolResult` 形态，不新增事件 / 字段） |
| `Backend.Shell` | 无 IPC 命令面 / 无绑定随动（grep 执行体是进程内工具，不出线）；工具定义 `mount.rs` 归 `Backend.Infra.AgentRuntime` 且明文零改动（决策 C） |
| `Backend` | `packages/desktop/src-tauri/Cargo.toml` 的 workspace 依赖清单零改动（`ignore = "0.4"` 已在 line 97，只需 agent crate 以 `workspace = true` 引用） |

---

## 验收标准

| ID | 变更实现 | 验收条件 |
|----|---------|----------|
| AC-1 | 双阈值常量与先到先停 | `MAX_GREP_SCAN_FILES=10000`、`MAX_GREP_SCAN_BYTES=50*1024*1024` 落 `sdk/tools.rs`；只数文件（目录不计数）；`files > 10000` 或 `bytes > 50MB` 任一先到即停；被 `.gitignore` 屏蔽的条目先跳过、不计数 |
| AC-2 | 闸门拒绝面 | 超闸返回 `Err`（`is_error=true` 的 ToolResult，run 不中断、模型同 turn 可自纠）；文案按先到的数分两种（文件：已枚举 10001 个文件 / 上限 10000 / 路径 / 指路；字节：累计 MB / 上限 50 MB / 路径 / 指路）；超闸前零 `read_to_string`（零内容读取，机械可查 + 耗时行为断言） |
| AC-3 | 走法 | grep 目录分支不再用 `glob` 枚举，改 `read_dir` 递归 + `DirEntry::metadata`；不用 `ignore::WalkBuilder` 整包；`MAX_GREP_RESULTS=200` 与截断留痕「（结果超过 200 条已截断）」原样 |
| AC-4 | `.gitignore` 屏蔽语义 | `ignore` crate `Gitignore` 匹配（`!` 否定 / 目录型 / 带路径规则）；`require_git=false`（非 git 目录生效）；`hidden=false`（点文件 / 点目录照扫）；父级 `.gitignore` 链 + 逐目录嵌套 `.gitignore` 生效；`crates/infra/agent/Cargo.toml` 增 `ignore = { workspace = true }`（零新增包） |
| AC-5 | 锚点豁免 L1 | 显式 `path` 自身免屏蔽；锚点内（含嵌套）`.gitignore` 仍生效；祖先 `.gitignore` 对锚点内子路径（`*.log` / 目录型 / 带路径规则）仍生效；不取 L1′（`parents=false`）；显式文件锚点走现行单文件分支（无屏蔽层、无闸、无首部） |
| AC-6 | 锚点根 `*` 独立豁免 | 锚点根 `.gitignore` 任一行 trim 后为 `*` ⇒ 整份跳过；结果里不给「已豁免」提示、不列该层屏蔽；豁免后外层 `.gitignore` 与锚点内嵌套 `.gitignore` 仍生效；`*` + `!keep.txt` 全开副作用按已接受写入 spec |
| AC-7 | 屏蔽路径回报 | 有屏蔽就显示首部一行（目录条目带 `/` 尾缀、文件条目无尾缀）；≤20 条；>20 条只列前 20 条 + `...`（不写总数）；无屏蔽零首部；根 `*` 全屏蔽（0 文件可扫）收敛一句不逐条列；超闸 `Err` 时若有屏蔽一并给出屏蔽行 |
| AC-8 | 豁免 ≠ 免闸 | 显式 `path` 指向被 `.gitignore` 屏蔽且过阈的目录照样撞闸回 `Err`（按先到的数给文案） |
| AC-9 | 上限与描述不变 | `MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` 零改动；既有 `grep目录递归跳过二进制且命中上限截断留痕`（205 行全命中 → 201 行断言）不动且保持绿；`context` 展开行不计入命中数口径不变；`sdk/mount.rs` grep `ToolDefinition`（`description` / `parameters`）逐字不变 |
| AC-10 | 范围与回归 | 产品面 diff 限于 `Backend.Infra.AgentRuntime`（`sdk/tools.rs` + `crates/infra/agent/Cargo.toml` + 测试相位随动的 `sdk/tools_test.rs`）；模型拓扑零改动（零新元素、零新边）；`Backend.Core.Archi` / `Backend.Core.Agent` / `Backend.Shell` 源码零 diff；workspace `Cargo.toml` 零 diff；`cargo test --workspace` 全绿（含 `sdk/tools_test.rs` 新测） |
| AC-11 | 版本交付（归档时执行） | `packages/desktop/package.json` `version` patch +1（当前 0.7.91 → 0.7.92）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动 |

---

## 风险

| 风险 | 影响 | 概率 | 缓解措施 |
|---|---|---|---|
| **屏蔽代价 ≈ 4× 无屏蔽 walker**：20,000 条目带 `.gitignore` 链 1.53s vs 无 0.41s（父级链 ~0.4s；顶层匹配只 5–6ms）；`client/app` 根自建链 1.16s（WalkBuilder 0.87–1.0s） | 大目录扫描变慢 | 中 | 有界枚举到闸即停（大目录仍毫秒–百毫秒级拒）；通过型小目录 3–18ms；拒绝面零内容读取；不改 WalkBuilder 整包（省 `git_global+git_exclude` ~0.38s，换来自建链可报屏蔽清单） |
| **`.git` 无特判**：`hidden=false` + 不特判 `.git`（git 的「永不忽略 .git」行为在自建匹配链里不存在），`.git` 靠项目 `.gitignore` 挡（本仓 `.*/`、wpsweb 第 4 行 `.git`） | 无 `.git` 规则的仓库 / 临时目录 grep 根会把 `.git` 算进扫描 | 低 | 双阈值闸兜底（10,001 文件即停回 `Err`）；不特判 `.git` 是定稿（与 `hidden=false` 同源）；若要为 `.git` 特判属独立裁决 |
| **输出顺序变化**：glob 字典序 → `read_dir` 枚举序（OS 相关） | 依赖输出顺序的断言 / 使用习惯变化 | 低 | spec 未承诺 grep 输出顺序；既有断言用 `contains` / 行数计数不受影响；无按序断言需改 |
| **锚点根 `*` 豁免的副作用**：`*` + `!keep.txt` 也整份跳过 ⇒ 锚点内全部文件可见（比 git 语义更宽） | 本该被屏蔽的条目露出 | 已接受（explore §2.4） | spec 明文认账；真实目录实测受益（`.dev-team/explores` 0 → 4 文件 3.6ms、`.vite-hooks/_` 0 → 16 文件 3.9ms、`.claude/agent-memory` 0 → 12 文件 6.7ms） |
| **语义边界**：屏蔽只按 `.gitignore` 文件链，不含 `.git/info/exclude` / 全局 gitignore / git 索引（`git ls-files --others --ignored` 2.3s 不采用） | 与 `git status --ignored` 的实际忽略集可能有差 | 低 | 提案与 spec 明示边界；`.gitignore` 是唯一约定面；`require_git=false` 让非仓库目录同样生效 |
| **预算与枚举顺序相关**：`.tsbuildinfo`（43,397 条、隐藏目录、字母序最前）吃掉预算，app 根拒绝便宜但可能掩盖后面可扫子目录 | 模型需缩 `path` 才能扫到 | 低 | Err 文案带计数 + 阈值 + 指路（缩小 path / 先用 glob）；实测大目录 116–219ms 拒；中模块 `applications/note`（5,774 文件 / 30.8MB）双阈值下通过 |
| **工具描述不改（决策 C）**：模型看不到闸 / 屏蔽规则，只从返回值感知 | 模型不知道有闸，可能反复撞闸 | 低 | 渐进披露：Err 文案自带计数 / 阈值 / 指路，首部屏蔽行自带说明；撞闸同 turn 可自纠；后续若要写进描述属独立变更 |
| **未归属锚点**：`packages/desktop/package.json` 不在任何元素 `path` 内（版本 patch +1） | 版本随动不属模块面，可能被误判为范围外改动 | 低 | 版本纪律（AGENT.md）明写随每次桌面源码改动 patch +1；`archi_resolve` 记 `element = null`，不为此新建元素 |
| **既有模型资产缺口**：`Backend.Infra.AgentRuntime` 的 doc / schema / generated 三件缺盘（`api.status = none`、`schemaPath` 无） | 本相位只处理拓扑类欠账，不补这些 | 低 | 本变更零新增拓扑，缺口按 `archi_detail` 的 `gaps` 原样保留，属 doc / api 相位；接口面留白 / 无可用契约（接口真值来自代码） |
| **新增 crate 依赖 `ignore`**：`crates/infra/agent/Cargo.toml` 首次直接依赖 | 依赖面变化被误判为越界（core → infra） | 低 | workspace 锁已有 `ignore = "0.4"`（零新增包）；依赖方向是 infra 内部消费外部 crate，不引入 core ↔ infra 反向边；`glob` 依赖保留（glob 工具仍用） |
