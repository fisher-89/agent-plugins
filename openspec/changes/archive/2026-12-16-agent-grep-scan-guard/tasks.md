# 任务: agent-grep-scan-guard

> 覆盖 design「变更清单」全部条目：`Backend.Infra.AgentRuntime`（`sdk/tools.rs` + `crates/infra/agent/Cargo.toml`）+ 无归属（`packages/desktop/package.json` 版本行）。禁止修改面（`Backend.Core.Archi` / `Backend.Core.Agent` / `Backend.Shell` / `Backend` 覆盖）零改动；`sdk/mount.rs` 零改动（决策 C）；模型拓扑 / 契约资产零改动。
>
> **本相位只写实现**：不改测试文件（`sdk/tools_test.rs` 随动归测试相位）、不写测试任务、不执行门禁（`cargo test --workspace` / 静态检查 / 回归归后续相位）。本相位只做源码级自查。
>
> **依赖序（六阶段）**：
>
> - **阶段一**（依赖接入 `ignore`）解锁阶段三的 `.gitignore` 匹配链。
> - **阶段二**（常量与私有结构）解锁阶段三 / 阶段四。
> - **阶段三**（`.gitignore` 链 + 有界枚举 + 闸门 + 文案渲染）依赖阶段一 + 二；解锁阶段四。
> - **阶段四**（`grep_dir` 重写：两阶段接通 + 首部行 / 截断拼接）依赖阶段三。
> - **阶段五**（边界自查，只读命令）依赖阶段四。
> - **阶段六**（版本交付，AC-11，归档时执行）依赖全部。
>
> **关键约束（贯穿全部任务）**：
> ① 走法：`read_dir` 递归 + `DirEntry::metadata`；**MUST NOT** 用 `glob` 枚举 grep 目录分支、**MUST NOT** 用 `ignore::WalkBuilder` 整包。
> ② 语义开关：`require_git=false` / `hidden=false` 落为「不探测 `.git`、不判 hidden」；不读 git 索引 / `.git/info/exclude` / 全局 gitignore。
> ③ 先屏蔽后计数：被 `.gitignore` 屏蔽的条目记入清单后 `continue`（不计数、不读、目录不下降）；目录被屏蔽即不下降（否定翻不了案）。
> ④ 闸门：`MAX_GREP_SCAN_FILES=10000` / `MAX_GREP_SCAN_BYTES=50*1024*1024` 先到先停（同文件双跨 → 文件闸胜出）；拒绝面**零 `read_to_string`**；`Err` 走 `gate_error` 模板（计数句；屏蔽段；指路句）。
> ⑤ 不变面：`MAX_GREP_RESULTS=200` / `MAX_RESULT_BYTES=50_000` / 截断留痕「（结果超过 200 条已截断）」/ `context` 展开口径 / 单文件分支 / `mount.rs` grep 定义逐字零改动。
> ⑥ 锚点豁免 L1：锚点自身不参与匹配；祖先层作用于锚点内子路径；锚点根 `.gitignore` 含 `*`（trim 后）⇒ 整份跳过、零提示；嵌套 `.gitignore=*` 照建层。
> ⑦ 契约资产零写入：不写 `.schema.json` / `.md` / 模型 TOML、不调 `archi_contract(generate)`（接口面留白 / 无可用契约，原因 = 接口定义不在盘）；`sdk/tools_test.rs` 零改动（测试相位）。
> ⑧ 边界：改动集 ⊆ `sdk/tools.rs` + `crates/infra/agent/Cargo.toml` +（阶段六）`packages/desktop/package.json`；`Backend.Core.Archi` / `Backend.Core.Agent` / `Backend.Shell` / `packages/desktop/src-tauri/Cargo.toml` / `Cargo.lock` / `.dev-team/**` 零 diff。

## 阶段一：依赖接入（`crates/infra/agent/Cargo.toml`）

- [x] `packages/desktop/src-tauri/crates/infra/agent/Cargo.toml` `[dependencies]` 增一行 `ignore = { workspace = true }`（紧跟 `glob = { workspace = true }` 之后）；`glob = { workspace = true }` 保留（glob 工具仍用）；其余依赖零改动。workspace 根 `packages/desktop/src-tauri/Cargo.toml:97` 已有 `ignore = "0.4"`（锁内 `ignore 0.4.33`）⇒ 零新增包，`Cargo.lock` 应零 diff。

## 阶段二：常量与私有类型（`sdk/tools.rs`）

- [x] 在 `MAX_GREP_RESULTS` 之后新增两个 `pub(crate)` 常量（与 `MAX_RESULT_BYTES` 同址同型，doc 写清只数文件 / 字节累加口径 / 闸门语义）：
  - `pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;`
  - `pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;`
- [x] 新增私有 `const MAX_GREP_MASKED_LIST: usize = 20;`（首部屏蔽清单条数上限）。`MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` / `MAX_READ_LINES` / `LARGE_FILE_BYTES` / `PREVIEW_LINES` 逐字零改动。
- [x] 新增三个**私有**结构（不加 `pub`，不导出）：
  - `struct GrepWalk { files: Vec<GrepCandidate>, masked: std::collections::BTreeSet<String>, star_masked: bool, file_count: usize, byte_count: u64, gate: Option<GrepGate> }`（`#[derive(Default)]`）；
  - `struct GrepCandidate { abs: std::path::PathBuf, display: String }`；
  - `enum GrepGate { Files, Bytes }`。

## 阶段三：`.gitignore` 匹配链、有界枚举与文案渲染（`sdk/tools.rs` 私有函数）

- [x] `.gitignore` 层构建（私有）：
  - `fn has_star_rule(gitignore: &Path) -> bool`：`std::fs::read_to_string(gitignore).map(|text| text.lines().any(|l| l.trim() == "*")).unwrap_or(false)`。
  - `fn build_gitignore_layer(dir: &Path, is_anchor: bool) -> Option<ignore::gitignore::Gitignore>`：`<dir>/.gitignore` 不是文件 → `None`；`is_anchor` 且 `has_star_rule(<dir>/.gitignore)` → `None`（**整份跳过、零提示、不记标记**）；否则 `GitignoreBuilder::new(dir)` + `add(<dir>/.gitignore)` + `build().ok()`（add / build 的 IO / 解析错误静默忽略）。
  - `fn match_mask(chain: &[ignore::gitignore::Gitignore], abs: &Path, is_dir: bool) -> Option<bool>`：`chain.iter().rev()`（最深优先）逐个 `matched(abs, is_dir)`；`Match::Ignore(glob)` → `Some(glob.original().trim() == "*")`；`Match::Whitelist(_)` → `None`（不屏蔽且停，不再问外层）；`Match::None` → 继续；层尽 → `None`。
- [x] 祖先链（私有 `fn ancestor_layers(anchor_abs: &Path) -> Vec<Gitignore>`）：`anchor_abs.parent()` 逐级上溯到文件系统根，先收集目录再按「浅 → 深」逐个 `build_gitignore_layer(dir, false)` 入链（祖先 `*` **不豁免**）；用 `canonicalize` 同源路径。
- [x] 同步递归枚举（私有）：
  - `fn walk_grep_dir(anchor_abs: &Path, display_base: &str) -> GrepWalk`：`ancestor_layers` + `walk_dir(anchor_abs, "", display_base, true, &mut chain, &mut state)`。
  - `fn walk_dir(dir_abs: &Path, rel: &str, display_base: &str, is_anchor: bool, chain: &mut Vec<Gitignore>, state: &mut GrepWalk)`：
    1. 入口：`build_gitignore_layer(dir_abs, is_anchor)` 为 `Some` → `chain.push`（记 `pushed`）；**函数尾统一 `pop`**（含闸停 / `read_dir` 失败的所有路径，不 early-return 跳过出栈）。
    2. `std::fs::read_dir(dir_abs)` 失败 → 静默返回（不中断整体扫描）；条目 `Err` / `entry.metadata()` 失败 → 跳过。
    3. 每条目：`name = entry.file_name().to_string_lossy()`；`rel_child` = `rel.is_empty() ? name : "{rel}/{name}"`；`abs_child = dir_abs.join(&name)`；`display_child = format!("{display_base}/{rel_child}")`；用 `entry.metadata()` 判 `is_dir()` / `is_file()`（**不跟随符号链接**；两者皆非 → 跳过，不计数、不递归、不记屏蔽）。
    4. **先屏蔽**：`match_mask(chain, &abs_child, is_dir)` 为 `Some(is_star)` → `state.masked.insert(目录 ? "{rel_child}/" : rel_child)`、`state.star_masked |= is_star`、`continue`。
    5. 目录 → 递归 `walk_dir(&abs_child, &rel_child, display_base, false, chain, state)`；循环每轮开头查 `state.gate.is_some()` 早退（逐层回退）。
    6. 文件 → `state.file_count += 1`；`if state.file_count > MAX_GREP_SCAN_FILES { state.gate = Some(GrepGate::Files); stop }`；`state.byte_count += meta.len()`；`if state.byte_count > MAX_GREP_SCAN_BYTES { state.gate = Some(GrepGate::Bytes); stop }`；通过才 `state.files.push(GrepCandidate { abs: abs_child, display: display_child })`。**同文件双跨 → 文件闸胜出**（先判 files 再累 bytes）；越闸文件不进 `files`。
- [x] 文案渲染（私有，逐字按 design DD6）：
  - `fn masked_segment(masked: &BTreeSet<String>) -> Option<String>`：n == 0 → `None`；1..=20 → `已按 .gitignore 屏蔽 {n} 个路径：{字典序「、」连接}`；> 20 → `已按 .gitignore 屏蔽：{前 MAX_GREP_MASKED_LIST 条「、」连接}、...`（不写总数）。
  - `fn masked_header(state: &GrepWalk) -> Option<String>`：`state.files.is_empty() && state.star_masked` → 逐字 `（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）`；否则 `masked_segment(&state.masked)` 为 `Some(seg)` → `（{seg}）`；否则 `None`。
  - `fn gate_error(cause: GrepGate, path: &str, state: &GrepWalk) -> String`：文件先到 `扫描范围过大：已枚举 {state.file_count} 个文件（上限 {MAX_GREP_SCAN_FILES}）——路径 {path}；[屏蔽段；]请缩小 path 到更具体子目录，或先用 glob 定位文件`；字节先到 `扫描范围过大：累计已读 {x:.1} MB（上限 {max_mb} MB）——路径 {path}；[屏蔽段；]请缩小 path 或改用 glob 定位文件`（`x = state.byte_count as f64 / 1_048_576.0`；`max_mb = MAX_GREP_SCAN_BYTES / 1_048_576` = 50）；有屏蔽时在指路句前以 `；` 插 `masked_segment`（无括号）。

## 阶段四：`grep_dir` 重写（`sdk/tools.rs`）

- [x] 重写 `async fn grep_dir(dir: &str, matcher: &Regex, context: usize) -> Result<String, String>`（**签名不变**，`grep` 的分发与单文件分支零改动）：
  - `let display_base = dir.replace('\\', "/"); let display_base = display_base.trim_end_matches('/');`
  - `let anchor_abs = match std::fs::canonicalize(dir) { Ok(path) => path, Err(_) => return Ok(hits_body(Vec::new(), matcher.as_str())) };`（canonicalize 失败视作空扫描）。
  - `let walk = walk_grep_dir(&anchor_abs, display_base);`
  - `if let Some(cause) = walk.gate { return Err(gate_error(cause, display_base, &walk)); }`（**拒绝面零内容读取**）。
  - 内容阶段：遍历 `walk.files`（`tokio::fs::read_to_string(&candidate.abs).await` 成功才匹配；`match_line_indices` / `render_file_hits` / `hit_count` / `MAX_GREP_RESULTS` 截断 `break` / `truncated = true` 逻辑与文案「`（结果超过 {MAX_GREP_RESULTS} 条已截断）`」**原样保留**；输出用 `candidate.display`）。
  - 拼接：`let mut body = String::new(); if let Some(header) = masked_header(&walk) { body.push_str(&header); body.push('\n'); } body.push_str(&hits_body(output, matcher.as_str())); if truncated { body.push_str(&format!("\n（结果超过 {MAX_GREP_RESULTS} 条已截断）")); } Ok(body)`。
- [x] 删除 `grep_dir` 内 `glob::glob("{base}/**/*")` 枚举与相关注释（`glob` 工具本体、`normalize_trailing_recursive`、`glob(root, input)` 不动）。
- [x] 更新 `grep` / `grep_dir` 的 `///` doc：目录分支 = `read_dir` 递归 + `.gitignore` 链（`require_git=false` / `hidden=false` 语义、锚点豁免 L1、锚点根 `*` 整份跳过）、双阈值先到先停 → `Err`（零内容读取）、有屏蔽就有首部行（≤20 + `...` / 根 `*` 全屏蔽收敛一句）、200 截断留痕不变、输出序为枚举序（不再写「glob 字典序」）。
- [x] 核对不可动面：`grep` / `hits_body` / `match_line_indices` / `merged_windows` / `render_file_hits` / `execute` / `input_path` / `cap_result` / `string_field` 逐字零改动；单文件分支（`read_to_string` → 匹配 → 渲染）零改动。

## 阶段五：边界自查（只读命令，不跑门禁）

- [x] 走法自查：`grep -n "glob::glob\|WalkBuilder" packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs` ⇒ `glob::glob` 仅在 `glob` 工具内一处（grep 目录分支零命中）、`WalkBuilder` 零命中。
- [x] 常量与文案逐字锚：`MAX_GREP_SCAN_FILES = 10000`、`MAX_GREP_SCAN_BYTES = 50 * 1024 * 1024`、`MAX_GREP_MASKED_LIST = 20` 在位；`MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` 零 diff；两条闸门文案 / 首部行 / 收敛句 / 截断留痕与 design DD6 逐字对齐（含 `——路径`、`{:.1} MB`、`（…）` 全角括号、`...` ASCII 省略号）。
- [x] 零内容读取自查：`grep -n "read_to_string" …/sdk/tools.rs` 在 grep 目录路径上仅内容阶段出现（`walk_*` 段零命中）；闸门判断（`file_count` / `byte_count` 越限）先于 `files.push` 与内容读取。
- [x] 红线与边界自查：`git diff -- packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` 零 diff（grep `description` / `parameters` 逐字不变）；`git status --porcelain` 改动集 ⊆ {`sdk/tools.rs`、`crates/infra/agent/Cargo.toml`、阶段六版本行}；`sdk/tools_test.rs` 未动；禁止修改面（`crates/core/archi/**`、`crates/core/agent/**`、`src-tauri/src/**`、`src-tauri/Cargo.toml`、`Cargo.lock`）与 `.dev-team/**` 零 diff。
- [x] 契约自查：未新建 / 未修改任何 `.schema.json` / `.md` / 模型 TOML；`grep -n "pub fn\|pub struct\|pub enum" …/sdk/tools.rs` 零新增；`pub(crate) const` 仅新增 `MAX_GREP_SCAN_FILES` / `MAX_GREP_SCAN_BYTES` 两处（既有 `MAX_RESULT_BYTES` 不动）。

## 阶段六：版本交付（AC-11，归档时执行）

- [x] `packages/desktop/package.json`：`version` `0.7.91` → `0.7.92`；`packages/desktop/src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 自动跟随（MUST NOT 手改）；`packages/desktop/src-tauri/Cargo.toml` 的 `version = "0.1.0"` 不随动。
