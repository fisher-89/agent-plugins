# 设计: agent-grep-scan-guard

> **变更**: agent-grep-scan-guard（Agent grep 扫描闸与 .gitignore 屏蔽）
> **状态**: 设计定稿（基于定稿 `proposal.md` / `explore.md` 与 delta spec `specs/desktop-agent-execution/spec.md`；R1–R9 与 AC-1…AC-11 已钉语义）
> **性质**: **运行时闸门轮**——只改 `Backend.Infra.AgentRuntime` 的 grep 目录分支执行体（`glob` 枚举 → 自建 `read_dir` 递归 + `.gitignore` 匹配链 + 双阈值扫描闸 + 屏蔽路径回报）并加一条 crate 依赖 `ignore = { workspace = true }`；零新拓扑、零 IPC、零前端、零接口面、命中上限 200 不变。
>
> **本篇边界**: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs`（grep 目录分支重写 + 两个 `pub(crate)` 常量）、`packages/desktop/src-tauri/crates/infra/agent/Cargo.toml`（增 `ignore` 依赖）、`packages/desktop/package.json`（版本行，无归属）。`sdk/mount.rs` 零改动（决策 C）；`sdk/tools_test.rs` 增测随动归测试相位（不进本清单）；模型拓扑零改动；接口定义 / 模块文档 / 生成物零写入。本篇不写测试策略、不执行静态检查 / 回归。

---

## 提案与规格同步状态

proposal「待定（design 定稿）」六项在本篇全部收口：

| # | proposal 待定项 | 本篇定稿 | 落点 |
|---|---|---|---|
| 1 | 屏蔽匹配链的数据结构（每层 `Gitignore` 对象链 / 逐层 `GitignoreBuilder` 累计）与根 `*` 探测时机 | **每层 `Gitignore` 对象链**（`Vec<Gitignore>` 浅→深，不累计进单 builder）；**进锚点即读一次** `<anchor>/.gitignore` 判 `*`（`lines().any(\|l\| l.trim() == "*")`） | DD1 / DD3 |
| 2 | 屏蔽清单的收集、去重与排序口径 | `BTreeSet<String>`（天然去重 + 字典序）；条目 = 锚点相对 POSIX 路径，目录带 `/` 尾缀 | DD5 / DD6 |
| 3 | 首部行与「无匹配行」占位 / 截断留痕的拼接顺序 | **首部行（若有）→ 命中行（或「无匹配行: pattern」）→ 截断尾注**（`\n` 分隔） | DD6 |
| 4 | 字节阈值的 MB 格式化与计数边界 | `{:.1}` 保留 1 位小数（1024² 基数）；`files > MAX_GREP_SCAN_FILES` 停在第 10001 个文件、`bytes > MAX_GREP_SCAN_BYTES` 停；**同文件双跨 → 文件闸胜出** | DD4 / DD6 |
| 5 | 新常量可见性与 `grep_dir` 内子函数切分 | 两扫描闸常量 `pub(crate)`（与 `MAX_RESULT_BYTES` 同型）；`MAX_GREP_MASKED_LIST = 20` 私有；私有结构 `GrepWalk` / `GrepCandidate` / `GrepGate` + 九个私有辅助函数（`walk_grep_dir` / `walk_dir` / `ancestor_layers` / `build_gitignore_layer` / `has_star_rule` / `match_mask` / `masked_segment` / `masked_header` / `gate_error`；见「类型定义」与修改文件行） | DD4 / DD5 / 「类型定义」表 |
| 6 | `sdk/tools_test.rs` 增测清单 | **归测试相位**（本相位不改测试文件、不写测试任务） | 边界声明 |

**归档盘点一致性**：proposal「涉及模块」仅 `Backend.Infra.AgentRuntime`，与模型归属逐条一致（无重分组）：`sdk/tools.rs` / `sdk/mount.rs` / `crates/infra/agent/Cargo.toml` → `Backend.Infra.AgentRuntime`（via path）；`packages/desktop/package.json` → `archi_resolve` 映射 `element = null`（无归属，见 `### 无归属`）。`### 禁止修改模块` 四个（`Backend.Core.Archi` / `Backend.Core.Agent` / `Backend.Shell` / `Backend`）经 `archi_detail` 覆盖范围翻译进 `### 禁止修改文件`。

**接口面三态（实测）**：`Backend.Infra.AgentRuntime` 的接口定义 `.schema.json` **不在盘**（`archi_detail` 的 `assets.interface.present = false`；`api.status = "none"`、模型 `api` 未显式置 `none`——根因是既有 `schemaMissing` 债，非本变更引入）⇒ **接口面留白 / 无可用契约**。本变更零新增公开导出（改动全在 crate 私有 / `pub(crate)` 面：`grep_dir` 私有重写 + 两个 `pub(crate)` 常量 + 私有辅助结构；`execute` / `input_path` / `cap_result` 签名与契约零改动）⇒ 不补写整面接口定义、不写模块文档、模型声明零 diff、`archi_contract(generate)` 零产出；导出面登记在 delta spec 的 `## Module Contract`。`archi_check` 的 `docMissing` / `schemaMissing` 两条既有 warn 原样保留（`passed` 仍 `true`）。

**AC 回应索引**：

| AC | 设计回应 |
|---|---|
| AC-1 双阈值常量与先到先停 | DD4、常量表、「公共函数 / API」表（两 `pub(crate)` 常量）、阶段二 / 三任务 |
| AC-2 闸门拒绝面（两种文案 / 零内容读取） | DD4（判定序 / 零 `read_to_string`）、DD6（逐字模板）、架构组件 2 |
| AC-3 走法（`read_dir` + `DirEntry::metadata`；无 `glob` / 无 `WalkBuilder`；200 原样） | DD5、架构组件 1、修改文件行 ③ |
| AC-4 `.gitignore` 屏蔽语义（`require_git=false` / `hidden=false` / 父级 + 嵌套 / `ignore` 依赖） | DD1、DD8、依赖表、阶段一任务 |
| AC-5 锚点豁免 L1（锚点自身免屏蔽；祖先与嵌套仍生效；不取 L1′；单文件分支原样） | DD2、DD5（单文件分支零改动） |
| AC-6 锚点根 `*` 独立豁免（整份跳过 / 零提示 / 外层与嵌套仍生效 / `*`+`!keep.txt` 副作用认账） | DD3、DD8 |
| AC-7 屏蔽路径回报（首部行 / ≤20 + `...` / 收敛句 / 无屏蔽零首部 / 超闸 Err 同带） | DD3、DD6、架构组件 3 |
| AC-8 豁免 ≠ 免闸（显式 ignored 目录照样撞闸） | DD2（豁免 ≠ 免闸）、DD4（屏蔽只免计数口径、计数照走） |
| AC-9 上限与描述不变（200 / 50_000 / 截断留痕 / `mount.rs` 逐字不变） | DD6、DD7、红线 |
| AC-10 范围与回归（产品面 diff 限 `Backend.Infra.AgentRuntime`；零拓扑；禁改面零 diff） | DD7、变更清单、`### 禁止修改文件`、阶段五自查 |
| AC-11 版本交付（`package.json` 0.7.91 → 0.7.92） | DD7、`### 无归属`、阶段六任务 |

---

## 关键设计决策（DD1–DD8）

> proposal 的 R1–R9 与 delta spec 已钉语义，不重复。下表是 spec 未定死的形状裁决。

| # | 议题 | 定稿 | 理由 |
|---|---|---|---|
| DD1 | 匹配链结构与匹配次序 | `Vec<ignore::gitignore::Gitignore>` 层链（浅→深）：祖先层（锚点父目录→文件系统根，均 `GitignoreBuilder::new(该 .gitignore 所在目录)` 逐目录 `add`+`build`，浅在前）+ 锚点根层（未被 `*` 豁免时）+ 下降时逐目录嵌套层（入栈 / 退出出栈）。匹配反向遍历 `chain.iter().rev()`（**最深优先**），逐个 `matched(abs_path, is_dir)`：`Match::Ignore(glob)` → 屏蔽（`glob.original().trim() == "*"` 记 `star`）；`Match::Whitelist(_)` → **不屏蔽且停**（更深层否定胜出，不再问外层）；`Match::None` → 继续外层；层尽 → 可见。**不累计进单个 `GitignoreBuilder`**（每层 root 语义不同，累计会抹平相对基准） | `matched`（而非 `matched_path_or_any_parents`）配合逐条目下降：**目录被屏蔽即不下降** ⇒ 目录内 `.gitignore` 不读、`!` 否定翻不了案（git 语义）；祖先层对锚点内子路径仍生效（L1）。`require_git=false` / `hidden=false` 在自建链上落为两条不变量：不探测 `.git`、不判 hidden（`.git` 只能靠 `.gitignore` 规则挡） |
| DD2 | 路径基座（匹配 vs 显示分离）与锚点豁免 L1 | 匹配基座 = `std::fs::canonicalize(dir)` 一次（所有层 root 与候选路径同源，`Gitignore::strip` 前缀对齐）；显示基座 = `dir.replace('\\', "/")` 去尾 `/`（输出路径 `{display_base}/{锚点相对路径}`，与 glob 时代输出形态一致）。**锚点自身从不进入匹配**（`walk_dir` 只匹配锚点子条目）⇒ 显式 ignored 目录可进可扫；祖先层作用于锚点内子路径；锚点自己的 `.gitignore` 与嵌套 `.gitignore` 照建层（除 DD3）；不取 L1′（无 `parents=false` 分支）。显式文件锚点走 `grep` 既有单文件分支（`metadata().is_dir() == false`），**分支零改动**：无屏蔽层、无闸、无首部。**豁免 ≠ 免闸**（AC-8）：锚点豁免只免屏蔽——显式 `path` 指向被 `.gitignore` 屏蔽且过阈的目录照样逐文件计数并撞双闸回 `Err`（walk 对锚点子条目无任何「已在 ignored 目录下」的短路面） | 匹配用绝对路径避免 `../` 与相对目录语义错位；显示沿用入参形态保住既有输出断言（`path` 原样前缀 + `/` 分隔）。L1 = ignore crate / rg 默认 `parents=true` 语义（AC-5 / AC-8） |
| DD3 | 锚点根 `*` 豁免与全屏蔽收敛句 | **进锚点即读一次**：`grep_dir` 入口 canonicalize 后，`walk_dir(is_anchor=true)` 先读 `<anchor>/.gitignore` 文本，`lines().any(\|l\| l.trim() == "*")` 为真 ⇒ 该 `.gitignore` **整份跳过**（不建层、不记标记、结果不提示、不列屏蔽）；**仅锚点根享有**（祖先层 `*` 照建 → L1 下锚点被祖先 `*` 挡；嵌套 `.gitignore=*` 照建 → 屏蔽其内容）；`*` + `!keep.txt` 也整份跳过（副作用已接受，spec 明文认账）。**收敛句判据**：枚举结束 `files.is_empty() && star_masked`（`star_masked` = 任一被屏蔽条目的判定 `Glob::original().trim() == "*"`）⇒ 首部行用收敛句（逐字见 DD6）；`files.is_empty()` 但有非 `*` 屏蔽仍走常规首部行；`files.is_empty()` 且零屏蔽 ⇒ 无首部行 | `Gitignore` 公开 API 取不到规则清单（只有 `len/num_ignores/matched…`），读文本 `trim() == "*"` 最直白；`Glob::original()` 保留原行（`ignore` 0.4 源码 `original: line.to_string()`，`add_line` 已 `trim_right`），`*` 判定可机械完成；收敛句避免 `*` 场景下把成百上千条剥离项逐条列出来 |
| DD4 | 计数、先到先停、常量可见性 | `pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;`、`pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;`（与 `pub(crate) const MAX_RESULT_BYTES` 同型：crate 内测试可同源引用，非对外导出、不改接口面）；`const MAX_GREP_MASKED_LIST: usize = 20;` 私有。**只数文件**（目录不计数）；每文件判定序固定：`file_count += 1` → `if file_count > MAX_GREP_SCAN_FILES` 停（第 10001 个）→ `byte_count += metadata.len()` → `if byte_count > MAX_GREP_SCAN_BYTES` 停 → 通过才入候选。**同一文件同时跨两闸 → 文件闸胜出**（先判 files）。越闸文件不进候选、不 `read_to_string`；闸停置 `gate = Some(..)` 逐层回退。**屏蔽先于计数**：`match_mask` 命中即 `continue`（不计数、不读、目录不下降）。拒绝面 = `Err(gate_error(..))`（`tools::execute` 的 `cap_result` 兜底不变；run 不中断、模型同 turn 自纠） | 先判 files 再累 bytes 给出确定性的「先到」定义（双跨只在同一文件可能发生，规则必须唯一）；`metadata.len()` 取 `DirEntry::metadata()`（复用枚举缓存、不跟随符号链接）——闸门判据全在元数据上，「拒绝面零内容读取」结构性成立（AC-1 / AC-2 / AC-8） |
| DD5 | 枚举 / 内容两阶段切分与走法 | `grep_dir`（签名不变，仍 `async`）分两段：**枚举** = 同步递归 `walk_grep_dir` / `walk_dir`（收集 `GrepCandidate { abs, display }`，受双闸封顶 ≤10000 文件且元数据 ≤50MB）；**内容** = 既有 async 循环原样（`tokio::fs::read_to_string(&candidate.abs)` 成功才匹配；`match_line_indices` / `render_file_hits` / `hit_count` / `MAX_GREP_RESULTS` 截断 `break` / `truncated = true` 逐字保留）。走法：`std::fs::read_dir` + `DirEntry::metadata()`（**不跟随符号链接**；既非文件也非目录的条目——含符号链接——静默跳过、不计数）；`read_dir` / 条目 `Err` / `metadata` 失败静默跳过（沿「目录扫描不因个别条目中断」）；`canonicalize(dir)` 失败 → 视作空扫描（`Ok(hits_body(vec![], pattern))`）。输出序 = `read_dir` 枚举序（OS 相关，spec 未承诺顺序）；屏蔽清单用 `BTreeSet<String>` 另排序。**不用 `ignore::WalkBuilder` 整包**（不吐 ignored 条目）；`glob` 依赖保留（`glob` 工具仍用） | Rust 不允许递归 `async fn`；候选有界（≤10000 文件 / ≤50MB 元数据）⇒ 先枚举后读内存可控、行为等价；`walk_dir` 括号式入栈 / 出栈（含闸停与 read_dir 失败路径统一 `pop`）。`DirEntry::metadata()` 在 Windows 复用枚举缓存（比 `glob` 的 `fs::metadata` 每次开句柄快 3–5×）（AC-3 / AC-4） |
| DD6 | 文案模板与拼接序（逐字锚） | **屏蔽段** `masked_segment`：n ∈ 1..=20 → `已按 .gitignore 屏蔽 {n} 个路径：{a、b、c}`（`BTreeSet` 字典序、`、` 连接）；n > 20 → `已按 .gitignore 屏蔽：{前 20 条}、...`（`...` 为 ASCII 省略号，**不写总数**）。**Ok 首部行** `masked_header`：`files.is_empty() && star_masked` → 逐字 `（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）`（收敛句只替换首部行、不逐条列清单；正文仍走 `hits_body` 的空命中占位「无匹配行: {pattern}」）；否则 `masked` 非空 → `（{masked_segment}）`；否则 `None`（零噪声）。**拼接序**：`{首部行}\n` → `hits_body`（命中行 或 `无匹配行: {pattern}`）→ 若截断 `\n（结果超过 {MAX_GREP_RESULTS} 条已截断）`。**闸门 Err** `gate_error`：文件先到 `扫描范围过大：已枚举 {file_count} 个文件（上限 {MAX_GREP_SCAN_FILES}）——路径 {path}；[屏蔽段；]请缩小 path 到更具体子目录，或先用 glob 定位文件`；字节先到 `扫描范围过大：累计已读 {x:.1} MB（上限 {MAX_GREP_SCAN_BYTES / 1_048_576} MB）——路径 {path}；[屏蔽段；]请缩小 path 或改用 glob 定位文件`（`x = byte_count as f64 / 1_048_576.0`，1 位小数；有屏蔽时在指路句前以 `；` 插 `masked_segment`，无括号）。**屏蔽条目的路径形态**：锚点相对 POSIX 路径，目录带 `/` 尾缀（`node_modules/`）、文件无尾缀（`pnpm-lock.yaml`）；`{path}` = 归一显示 `display_base`。`MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` / 截断留痕 / `context` 展开行不计命中数 / `mount.rs` grep 定义逐字不变（决策 C） | 逐字锚让设计、实现与后续测试断言同源；「≤20 带计数、>20 不带总数 + `...`」按 spec 的两形态分叉；`{:.1} MB` 对齐样本 `50.0 MB`；Err 内屏蔽段去全角括号避免嵌套括号（与 Ok 首部行同一渲染单点）（AC-2 / AC-7 / AC-9） |
| DD7 | 范围、契约与模型 | 产品面 diff 限 `sdk/tools.rs` + `crates/infra/agent/Cargo.toml`（+ 测试相位随动的 `sdk/tools_test.rs`）；`sdk/mount.rs` 零 diff；模型拓扑零改动（零新元素、零新边；`ignore` 是外部 crate 不进模型）；`archi_check` 的 `docMissing` / `schemaMissing`（`Backend.Infra.AgentRuntime` 的 doc / schema / generated 缺盘）属既有缺口，原样保留；**接口面留白 / 无可用契约**（原因 = 接口定义文件不在盘，既有 `schemaMissing` 债）⇒ 不写任何契约资产（schema / doc / 模型 / 生成物零 diff，不调 `archi_contract(generate)`）。版本：`packages/desktop/package.json` `0.7.91` → `0.7.92`（AC-11，归档时执行；`tauri.conf.json` 经 `"../package.json"` 自动跟随、MUST NOT 手改；`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 不随动）；该文件 `archi_resolve` 映射 `element = null` → `### 无归属` | proposal 明文零拓扑 / 零接口面 / 零前端；`Backend.Infra.AgentRuntime` 既有 schema 缺盘不是本相位补齐面（proposal「涉及模块」api 列）；版本纪律（AGENT.md） |
| DD8 | 语义边界与已知取舍（照抄提案认账） | ① 屏蔽只按 `.gitignore` 文件链（父级 + 嵌套）；**不读** git 索引 / `.git/info/exclude` / 全局 gitignore；② 不特判 `.git`（与 `hidden=false` 同源）：靠项目 `.gitignore` 挡（本仓 `.*/`、wpsweb 第 4 行 `.git`），无规则的项目由双闸兜底；③ 输出顺序 = 枚举序（OS 相关）；④ 锚点根 `.gitignore` 至多读两次（判 `*` + 建层）；⑤ `GitignoreBuilder::add` / `build` 的 IO / 解析错误静默忽略（部分规则仍生效，沿 ignore crate 口径）；⑥ 超闸 Err 的屏蔽段是「停点前已枚举到的」屏蔽条目（不保证全树穷尽），与 Ok 首部同一渲染；⑦ 遍历遇目录级 `read_dir` 失败静默跳过该子树（不中断、不记屏蔽） | 与 proposal「语义边界（要认账）」逐条对齐；不引入任何额外机制（timeout / 全局 gitignore / `.git` 特判） |

---

## 架构组件

### 1. 有界目录枚举与 `.gitignore` 屏蔽（`packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs`）

- **职责**：把 grep 目录分支的枚举从 `glob`（惰性全树、无 ignore 感知）换成自建有界递归：`read_dir` + `DirEntry::metadata` 走法，逐条目过 `.gitignore` 匹配链（父级 + 嵌套），被屏蔽条目记入屏蔽清单并跳过（不计数、不读内容、目录不下降）。
- **文件位置**：`sdk/tools.rs`（`grep_dir` 之上新增私有结构 / 私有函数，同文件，不新增源文件）。
- **依赖**：新增 `ignore::gitignore::{Gitignore, GitignoreBuilder, Match}`（外部 crate，workspace 已锁）；`std::fs::{canonicalize, read_dir}`、`std::collections::BTreeSet`、`std::path::{Path, PathBuf}`；既有 `regex::Regex`（不改）。
- **技术**：同步递归 `walk_dir`（层链入栈 / 出栈、锚点根 `*` 豁免入锚点判一次、`match_mask` 深→浅首个非 None 判定）；`canonicalize` 只做一次；匹配用绝对路径、显示用归一 `display_base` 分离。

### 2. 双阈值扫描闸与拒绝面（同文件）

- **职责**：枚举阶段对通过屏蔽的文件计数（`file_count` / `byte_count`），`files > 10000` 或 `bytes > 50MB` 任一先到即停，超闸返回 `Err`（`is_error=true` 的 ToolResult），拒绝面零内容读取。
- **文件位置**：`sdk/tools.rs` 常量区（`MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES` 紧跟 `MAX_GREP_RESULTS` 之后）+ `walk_dir` 文件分支 + 私有 `gate_error`。
- **依赖**：零新依赖；`Err(String)` 由既有 `tools::execute` 的 `cap_result` 统一收口（50KB 字节墙不变）。
- **技术**：计数与闸判在候选入列（`files.push`）与内容读取之前；`GrepGate::{Files, Bytes}` 记先到的数；越闸即 `gate = Some(..)` 逐层回退。

### 3. 屏蔽路径回报与结果拼接（同文件）

- **职责**：把枚举阶段收集的屏蔽清单渲染成结果首部一行（有屏蔽就显示、≤20 条、>20 以 `...` 省略；根 `*` 全屏蔽收敛一句），与既有命中体 / 「无匹配行」占位 / 「（结果超过 200 条已截断）」尾注按固定序拼接；超闸 `Err` 同带屏蔽段。
- **文件位置**：`sdk/tools.rs` 私有 `masked_segment` / `masked_header` + `grep_dir` 尾部拼接。
- **依赖**：`BTreeSet<String>`（字典序 + 去重）；零新依赖。
- **技术**：纯字符串模板（DD6 逐字锚）；命中体 / 截断留痕 / `render_file_hits` / `hits_body` / `match_line_indices` / `merged_windows` 逐字零改动。

### 4. `ignore` 依赖接入（`packages/desktop/src-tauri/crates/infra/agent/Cargo.toml`）

- **职责**：让 `agent-runtime` crate 可直接消费 `ignore::gitignore` 匹配（不引入 `WalkBuilder` 整包用法）。
- **文件位置**：`packages/desktop/src-tauri/crates/infra/agent/Cargo.toml` `[dependencies]`（紧跟 `glob = { workspace = true }` 之后加一行）。
- **依赖**：workspace 根 `packages/desktop/src-tauri/Cargo.toml:97` 已有 `ignore = "0.4"`（锁内已 resolve `ignore 0.4.33`，`archi` 已在用）⇒ **零新增包、`Cargo.lock` 零 diff**；`glob` 保留（`glob` 工具仍用）。
- **技术**：一行 `ignore = { workspace = true }`。

---

## 变更清单

> **覆盖口径**：按模型归属展开 proposal「涉及模块」`Backend.Infra.AgentRuntime` 的覆盖范围（`./packages/desktop/src-tauri/crates/infra/agent/`）+ 无归属（版本行）；`### 禁止修改模块`（4 个）经 `archi_detail` 覆盖范围翻译为 `### 禁止修改文件`（不进入本清单）。**测试文件 `sdk/tools_test.rs` 不在本清单（归测试相位）**；`sdk/mount.rs` 明文零改动（决策 C，见红线）。
>
> **契约资产**：本变更**零写入**——`Backend.Infra.AgentRuntime` 的接口定义 `AgentRuntime.schema.json` 不在盘（既有缺口）⇒ 接口面留白 / 无可用契约；模块文档 `AgentRuntime.md` 不在盘；模型声明（`.dev-team/architecture/graph/**`）零 diff；无生成物刷新（`archi_contract(generate)` 零产出）。

### 模块 Backend.Infra.AgentRuntime

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`
- **修改意图**：新增行为

#### 修改文件

| 文件 | 具体修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | ① 常量区（`MAX_GREP_RESULTS` 之后）新增 `pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;`、`pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;` 与私有 `const MAX_GREP_MASKED_LIST: usize = 20;`（见「公共函数 / API」表）；`MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` / `MAX_READ_LINES` / `LARGE_FILE_BYTES` / `PREVIEW_LINES` 逐字零改动。② 新增私有结构与私有辅助函数（见「类型定义」表与 DD1/DD3/DD4/DD5/DD6）：`GrepWalk` / `GrepCandidate` / `GrepGate`、`walk_grep_dir` / `walk_dir` / `ancestor_layers` / `build_gitignore_layer` / `has_star_rule` / `match_mask` / `masked_segment` / `masked_header` / `gate_error`。③ 重写 `async fn grep_dir(dir: &str, matcher: &Regex, context: usize) -> Result<String, String>`（签名不变）：入口 `display_base = dir.replace('\\', "/")` 去尾 `/` + `std::fs::canonicalize(dir)`（失败 → `Ok(hits_body(Vec::new(), matcher.as_str()))`）；`walk = walk_grep_dir(&anchor_abs, display_base)`；`if let Some(cause) = walk.gate { return Err(gate_error(cause, display_base, &walk)); }`（**拒绝面零内容读取**）；内容阶段遍历 `walk.files`（`tokio::fs::read_to_string(&candidate.abs).await`、`match_line_indices`、`render_file_hits`、`hit_count`、`MAX_GREP_RESULTS` 截断 `break`、`truncated = true` 逻辑原样）；尾部拼接 `masked_header` 首部行（`{header}\n` 前缀）+ `hits_body(output, matcher.as_str())` + 截断尾注 `\n（结果超过 {MAX_GREP_RESULTS} 条已截断）`；删除原 `glob::glob("{base}/**/*")` 枚举与「glob 字典序」注释。④ 更新 `grep` / `grep_dir` 的 `///` doc：read_dir 递归 + `.gitignore` 链（`require_git=false` / `hidden=false`、锚点豁免 L1 + 根 `*` 整份跳过）、双阈值先到先停 → `Err`（零内容读取）、首部屏蔽行与收敛句、200 截断不变、输出序 = 枚举序。**`execute` / `input_path` / `cap_result` / `string_field` / `grep` 分发与单文件分支 / `hits_body` / `match_line_indices` / `merged_windows` / `render_file_hits` / `glob` 工具本体（含 `normalize_trailing_recursive`）逐字零改动** | DD1–DD6 / AC-1–AC-9；`glob::glob` 仍保留在 `glob` 工具（`tools.rs:326`），仅 grep 目录分支不再使用；`grep_dir` 与新增辅助均为私有，不进「公共函数 / API」表 |
| `packages/desktop/src-tauri/crates/infra/agent/Cargo.toml` | `[dependencies]` 增一行 `ignore = { workspace = true }`（紧跟 `glob = { workspace = true }` 之后）；`glob = { workspace = true }` 保留；其余依赖零改动 | DD7 / AC-4；workspace 根 `Cargo.toml:97` 已有 `ignore = "0.4"`（锁内 `ignore 0.4.33`）⇒ 零新增包、`Cargo.lock` 零 diff |

<!-- 新增文件：本模块零新增源文件（重写落既有 sdk/tools.rs，不拆新文件）。 -->

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `MAX_GREP_SCAN_FILES` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | 新增（crate 内常量，**非对外导出**） | `pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;` | 扫描闸文件数阈值（只数文件、目录不计数；`files > 10000` 停在第 10001 个文件） |
| `MAX_GREP_SCAN_BYTES` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | 新增（crate 内常量，**非对外导出**） | `pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;` | 扫描闸字节阈值（`DirEntry::metadata().len()` 累加；`bytes > 50MB` 停） |

> 导出函数零新增 / 零修改：`pub async fn execute`、`pub fn input_path`、`pub(crate) fn cap_result` 签名与契约逐字不变（`execute` 的 `grep` 分发零改动）；被重写的 `grep_dir` 与新增辅助函数全部为私有，按口径不列本表（见「类型定义」表与修改文件行）。接口面留白 / 无可用契约（原因：接口定义不在盘，既有 `schemaMissing` 债）；本批零新增公开导出，不写接口定义。

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `GrepWalk` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | 新增（**私有，不导出**，不属接口面） | 枚举阶段产物：`files: Vec<GrepCandidate>`（通过屏蔽且未越闸的候选，行序 = 枚举序）、`masked: std::collections::BTreeSet<String>`（屏蔽清单：锚点相对 POSIX 路径，目录带 `/` 尾缀；字典序 + 去重）、`star_masked: bool`（任一屏蔽由 `Glob::original().trim() == "*"` 判出）、`file_count: usize`、`byte_count: u64`（闸门计数，含越闸那一个文件）、`gate: Option<GrepGate>`（`Some` ⇒ 拒绝面）；`#[derive(Default)]` |
| `GrepCandidate` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | 新增（**私有，不导出**） | 待扫描文件：`abs: PathBuf`（canonical 同源绝对路径，供 `read_to_string`）、`display: String`（`{display_base}/{锚点相对路径}`，供输出行 `路径:行号: 内容`） |
| `GrepGate` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` | 新增（**私有，不导出**） | `enum GrepGate { Files, Bytes }`：先到的闸（同文件双跨 → `Files`，判定序固定） |

> 公共类型零新增 / 零修改；三个私有结构不进接口面、不写 `.schema.json`。

#### 契约资产

<!-- 本变更零契约资产写入：接口定义不在盘（接口面留白 / 无可用契约，原因 = 既有 schemaMissing 债）；模块文档不在盘；模型声明零 diff；无生成物。 -->

<!-- 配置：零配置键改动（本变更不涉及 config.json / KNOWN_KEYS / config.schema.json）。 -->

### 无归属

| 文件 | 具体修改内容 | 原因 |
|---|---|---|
| `packages/desktop/package.json` | `version` `0.7.91` → `0.7.92`（AC-11，**归档时执行**）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 自动跟随（MUST NOT 手改）；`packages/desktop/src-tauri/Cargo.toml` 的 `version = "0.1.0"` 不随动 | `archi_resolve` 映射 `element = null`——不在任何元素 `path` 覆盖范围内（非源码文件）；沿 AGENT.md 版本纪律（每次桌面源码改动 patch +1），不为此新建元素 |

### 禁止修改文件

> proposal「禁止修改模块」经 `archi_detail` 覆盖范围翻译（以下文件 / 目录 MUST NOT 进入变更清单；确需改动须回 proposal 裁决，本篇无此类事项）。

| 模块 FQN | 模型覆盖范围（archi_detail） | 翻译结果 | 原因 |
|---|---|---|---|
| `Backend.Core.Archi` | `./packages/desktop/src-tauri/crates/core/archi/` | `packages/desktop/src-tauri/crates/core/archi/**`（含 `src/scan/mod.rs` 的 `walk_source_files` 先例） | 先例只作参考、源码零改动——`WalkBuilder` 不吐 ignored 条目、不被 grep 复用；core 不得反向依赖 infra 侧实现 |
| `Backend.Core.Agent` | `./packages/desktop/src-tauri/crates/core/agent/` | `packages/desktop/src-tauri/crates/core/agent/**` | 会话词汇 / `SessionInjections` / `AgentEvent` 事件面零改动（grep 返回文本与 `Err` 走既有 `ToolResult` 形态） |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | `packages/desktop/src-tauri/src/**` | 无 IPC 命令面 / 无绑定随动（grep 执行体是进程内工具，不出线） |
| `Backend` | `./packages/desktop/src-tauri/` | `packages/desktop/src-tauri/Cargo.toml`（workspace 依赖清单，`ignore = "0.4"` 已在 line 97）、`packages/desktop/src-tauri/Cargo.lock` | workspace 依赖清单零改动（只需 agent crate 以 `workspace = true` 引用）。`Backend` 为 package 根、覆盖范围与子元素 `Backend.Infra.AgentRuntime` 嵌套重叠（模型合法形态）——其禁止面按 proposal 语义锚定在 workspace 清单与锁文件，不覆盖子元素内的本变更修改面 |

**红线（模块内零改动声明，不属禁止修改模块）**：

- `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`：grep `ToolDefinition`（`description` / `parameters`）逐字不变（决策 C：判定细节不进 schema，返回值已自描述）。
- `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools_test.rs`：测试相位随动，本相位不改。
- `.dev-team/architecture/graph/**`（模型声明）、`.dev-team/architecture/models/**`（接口定义 / 模块文档）：零 diff。
- `packages/desktop/src-tauri/tauri.conf.json`：经 `"../package.json"` 自动跟随，MUST NOT 手改。

---

## 数据模型

**持久化**：无（纯内存、无写盘、无库表、无事件 / 落库 schema 变化；`ToolResult` 词汇不变）。

**常量**：

| 常量 | 值 | 可见性 | 说明 |
|---|---|---|---|
| `MAX_GREP_SCAN_FILES` | `10000`（`usize`） | `pub(crate)` | 文件数闸阈值；只数文件 |
| `MAX_GREP_SCAN_BYTES` | `50 * 1024 * 1024`（`u64`） | `pub(crate)` | 字节闸阈值；`DirEntry::metadata().len()` 累加 |
| `MAX_GREP_MASKED_LIST` | `20` | 私有 | 首部屏蔽清单条数上限（>20 以 `...` 省略、不写总数） |
| `MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` | `200` / `50_000` | 原样 | 零改动（AC-9） |

**内存结构（枚举阶段）**：

- **匹配链**：`Vec<ignore::gitignore::Gitignore>`，浅 → 深 = 祖先层（锚点父目录 → 文件系统根，逐目录 `GitignoreBuilder::new(dir)`）→ 锚点根层（未豁免时）→ 下降中的逐目录嵌套层（入栈 / 退出出栈）。匹配反向（深 → 浅）取首个非 `Match::None`：`Ignore(glob)` → 屏蔽（`glob.original().trim() == "*"` 记 star）；`Whitelist` → 可见且停；层尽 → 可见。
- **逐条目判定序**：`entry.metadata()` 判类型（`is_dir` / `is_file`，不跟随符号链接；两者皆非 → 跳过）→ **先屏蔽**（黑名单命中即记 `masked` + 不计数不读、目录不下降）→ 目录递归 → 文件：`file_count += 1` → 文件闸判 → `byte_count += metadata.len()` → 字节闸判 → 入 `files` 候选。
- **位置与路径**：`abs`（canonicalize 同源绝对路径）供匹配 / 读取；`display`（`{display_base}/{锚点相对路径}`，`/` 分隔）供输出；屏蔽清单条目 = 锚点相对 POSIX 路径（目录带 `/`）。
- **锚点豁免**：锚点自身从不参与匹配；祖先层只作用于锚点内子路径；锚点根 `.gitignore` 在 `*` 命中时整份跳过（零提示）；嵌套 `.gitignore=*` 照常建层（屏蔽其内容）。
- **闸门**：`files > 10000` 或 `bytes > 50MB` 任一先到停（同文件双跨 → 文件闸胜出）；越闸文件不进候选、不读内容；`gate = Some(GrepGate)` 逐层回退；`Err` 由 `tools::execute` 的 `cap_result` 收口。
- **内容阶段（原样）**：遍历 `files` 异步 `read_to_string`（失败 / 非 UTF-8 / 二进制静默跳过）→ `match_line_indices` → `render_file_hits` → `hit_count` 超 `MAX_GREP_RESULTS` 截断 `break` + `truncated`。
- **结果拼接**：`首部行（有则）→ \n → hits_body（命中行 / 无匹配行占位）→ \n（结果超过 200 条已截断）（若截断）`；错误路径（闸门）文案按 DD6 两种模板（计数句；屏蔽段；指路句）。

---

<!-- 路由 / API 设计：不涉及（无 IPC 命令 / HTTP 端点 / CLI 子命令；grep 是进程内工具执行体，`sdk/mount.rs` 工具定义零改动，事件面零改动）。 -->

## 依赖

**运行时依赖**：

| 依赖 | 位置 | 变化 | 版本 / 来源 | 用途 |
|---|---|---|---|---|
| `ignore` | `packages/desktop/src-tauri/crates/infra/agent/Cargo.toml` `[dependencies]` | 新增 `ignore = { workspace = true }` | workspace 根 `ignore = "0.4"`（锁内已 resolve `ignore 0.4.33`，`archi` 已在用）——**零新增包、`Cargo.lock` 零 diff** | `ignore::gitignore::{Gitignore, GitignoreBuilder, Match}` 的 `.gitignore` 匹配（`matched` / `Glob::original`）；**不用** `WalkBuilder` 整包 |
| `glob` | 同上（既有） | 保留零改动 | `glob = { workspace = true }` | `glob` 工具仍用（`grep` 目录分支不再用） |
| `regex` / `tokio` / `serde_json` 等 | 同上（既有） | 零改动 | workspace | 现有 grep 匹配 / 异步读 / 入参解析 |

**构建 / 测试依赖**：无新增（`tempfile` 等既有）。

## 待决问题

无。proposal 的 6 条「待定（design 定稿）」已在本篇全部收口（见上表与 DD1–DD6）。

- 既有模型缺口（`Backend.Infra.AgentRuntime` 的 `docMissing` / `schemaMissing` / generated 缺盘）按 `archi_detail` 的 `gaps` 原样保留，属其他相位；本变更零拓扑改动、不补缺口。
- proposal 风险表已认账的语义边界（`.git` 无特判、输出序变化、`*`+`!keep.txt` 副作用、屏蔽代价约 4× walker、预算与枚举顺序相关、工具描述不改）均在 DD8 落定，无新增待决事项。
