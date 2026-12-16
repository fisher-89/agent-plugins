# Agent grep 扫描闸与 .gitignore 屏蔽（定稿整理）

workflow_type: requirement

## 0. 定稿速览

一条需求：给 SDK 引擎 `grep` 工具加「扫描范围闸 + `.gitignore` 屏蔽 + 被屏蔽路径回报」；**命中上限维持 200 不变**。

| # | 规则 | 定稿 |
|---|---|---|
| R1 | 扫描闸阈值 | **10000 个文件 / 50MB 字节**，任一先到即停（先到先停） |
| R2 | 走法 | **自建 `read_dir` 递归 + `DirEntry::metadata`**（不用 `glob`、不用 `ignore::WalkBuilder` 整包；Windows 上快 3–5×，且能边扫边记被屏蔽路径） |
| R3 | 屏蔽 | `.gitignore` 语义（`ignore` crate 的 Gitignore 匹配）；**`require_git=false`、`hidden=false`** —— 任何目录都生效；点文件/点目录照扫 |
| R4 | 锚点豁免 L1 | 显式 `path` 自身免屏蔽；锚点内（含嵌套）`.gitignore` 仍生效；祖先 `.gitignore` 对锚点内子路径仍生效（= ignore crate / rg 默认语义） |
| R5 | 根 `*` 独立豁免 | 锚点根目录 `.gitignore` 有一行 trim 后为 `*` → 该 `.gitignore` 整份跳过；**已豁免的 `.gitignore` 结果里不再提示**（不列「被屏蔽」，也不给「已豁免」提示）；副作用（`*`+`!keep.txt` 也全开）已接受 |
| R6 | 结果首部 | **有屏蔽就显示**：首部一行「（已按 .gitignore 屏蔽 N 个路径：…）」，**≤20 条、超出以 `...` 省略后面的**；根 `*` 全屏蔽时收敛一句 |
| R7 | 命中上限 | **维持 200**（`MAX_GREP_RESULTS=200`；超 200 截断 + 「（结果超过 200 条已截断）」）；500 方案已撤回 |
| R8 | 豁免 ≠ 免闸 | 显式指定 ignored 目录照样受 R1 闸约束；显式文件 `path` 走现行单文件分支（无屏蔽层、无闸） |
| R9 | 单结果字节上限 | `MAX_RESULT_BYTES=50_000` 不变；200 命中（~16–20KB）不触字节墙 |

## 1. 现状（baseline，改动前）

### 1.1 现行 grep 链路（`crates/infra/agent/src/sdk/tools.rs`）

```
execute(root, "grep", input)                     tools.rs:70
 ├─ pattern 空 → Err("pattern 不得为空")            :181
 ├─ Regex::new 失败 → Err("非法正则: …")            :183
 ├─ metadata(path).is_dir() ?                      :190
 │    ├── false（文件 / 不存在）→ read_to_string → 单文件命中渲染
 │    └── true → grep_dir(dir, matcher, context)   :212
 │          glob::glob("{base}/**/*")              :215   ← 惰性、同步、全树、无 ignore
 │          for entry in entries.flatten() {       :219
 │              !is_file() → continue
 │              read_to_string(&entry) Ok?         整文件读；非 UTF-8/二进制 → 静默跳过
 │              hits = match_line_indices(...)
 │              hit_count + hits.len() > 200 ?     :233 → truncated=true; 收前段; break
 │          }
 │          hits_body + "\n（结果超过 200 条已截断）"
 └─ cap_result(text)   > 50_000 字节按字节腰斩 + 留痕   :96
```

常量位（`tools.rs:16-36`）：`MAX_GLOB_RESULTS 200` / `MAX_GREP_RESULTS 200` / `MAX_READ_LINES 2000` / `MAX_RESULT_BYTES 50_000` / `LARGE_FILE_BYTES 100KB` / `PREVIEW_LINES 100`。

### 1.2 现状事实

- **无扫描量闸**：截断口径只按命中数（200）——零命中大目录会把整棵树 `glob` 枚举 + 每文件整文件 `read_to_string` 才回「无匹配行」。对 `wpsweb/client/app`（705,494 条目）实测 **30s 超时未跑完**。
- `glob = "0.3"` 默认 `require_literal_leading_dot: false` → 点目录（`.git`）照走；无 gitignore / 无 `node_modules` / `target` 剪枝。
- `tools::execute` 外**无 timeout**（对照：bash 有 120s 护栏；archi 扫描有 `foundation::cancel::CancelFlag`）。
- spec 侧现行只有一句 `desktop-agent-execution/spec.md:499`「grep 工具 SHALL 按正则语义匹配……200 条结果上限维持」——无扫描量 / 拒绝扫描 / 屏蔽条款。
- `infra/agent` 的 `Cargo.toml` **尚未直接依赖 `ignore`**；workspace `Cargo.toml:97` 已有 `ignore = "0.4"` → 实现要加依赖。
- 已有 gitignore 感知 walker 先例：`crates/core/archi/src/scan/mod.rs:311 walk_source_files`（`WalkBuilder` + `hidden(true)` + `.git` 等剪枝；`pub(crate)`，只收 ts/tsx/js/jsx/rs 源文件）。

### 1.3 为什么威胁是真的（本仓尺度）

`.git` 39,362 文件；`packages/desktop/node_modules` 35,989 文件；`target/debug/.fingerprint` 14,166 文件（`target` 全量 379,568 文件，`find` 27s）。`glob` 枚举 + 整文件读 → 长尾分钟级。

## 2. 定稿规则细则

### 2.1 扫描闸：10000 文件 / 50MB，先到先停，read_dir 走法

```
walk(dir)  // read_dir 递归，不 glob
  for entry in read_dir(dir):
    if entry 是目录 → 不计数，递归
    if entry 是文件 → files += 1; bytes += metadata.len()
        if files > 10000  → 停（files）
        if bytes > 50MB   → 停（bytes）
        （被 .gitignore 屏蔽的条目先 continue，不计数）
```

- 常量：`MAX_GREP_SCAN_FILES = 10000`、`MAX_GREP_SCAN_BYTES = 50 * 1024 * 1024`
- **只数文件**（目录不计数）—— 10000 文件 ≈ 12,000–13,600 条目
- 不用 `glob`：glob 出 `PathBuf`，`fs::metadata` 每次开句柄；`read_dir` 的 `DirEntry::metadata()` 复用枚举时已带回的元数据（Windows）→ 快 3–5×
- **闸门命中 = `Err`**（`is_error=true` 的 ToolResult；模型在同一 turn 内可自纠），文案带「计了哪个数 / 阈值 / 指路」（按先到的那个）：
  - 文件先到：`扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 <path>；请缩小 path 到更具体子目录，或先用 glob 定位文件`
  - 字节先到：`扫描范围过大：累计已读 50.0 MB（上限 50 MB）——路径 <path>；请缩小 path 或改用 glob 定位文件`
  （超闸时若同时有屏蔽，首部清单一起给，见 §2.5）
- 拒绝面**零内容读取**（走到闸即停，不 read_to_string）

### 2.2 .gitignore 屏蔽（`require_git=false`、`hidden=false`）

- 语法：`.gitignore` 规则（`ignore::gitignore` 匹配；支持 `!` 否定、目录型规则、父级链、嵌套）
- **`require_git=false`**：非 git 目录也按 `.gitignore` 屏蔽（不依赖 `.git` 存在；与 ripgrep 默认 true、`archi::walk_source_files` 现状 true 不同，grep 显式设 false）
- **`hidden=false`**：不按点开头 / HIDDEN 属性跳过 —— `.dev-team`、`.claude`、`.tsbuildinfo`、`.eslintrc.js` 等照扫；`.git` 靠 `.gitignore` 挡（如 wpsweb `.gitignore` 第 4 行 `.git`）
- 父级 `.gitignore` 参与（wpsweb 父 `.gitignore` 屏蔽 `client/app/openspec*`、`client/app/pnpm-lock.yaml`）
- 嵌套 `.gitignore` 生效（client/app：`applications/{note,dbsheet,pdf,presentation,outline}/.gitignore`、`common/checker/.gitignore`、`litePreview/.gitignore`、`simulator/wpp2/.gitignore` 等）

### 2.3 锚点豁免 L1

- 显式 `path`（锚点）**自身**免 `.gitignore` 屏蔽（被忽略的目录可进、被忽略的文件可读）
- 锚点内 `.gitignore`（锚点自己的 + 锚点内嵌套）**仍生效**
- 祖先 `.gitignore` 对锚点内子路径的规则**仍生效**（`*.log`、`sub/`、带路径规则都还拦）
- 等价语义 = `ignore::WalkBuilder::new(显式路径)` 默认（`parents=true`）、rg CLI 实测行为
- **不选 L1′**（`parents=false`：外层规则对锚点内子路径全放开）
- 显式文件锚点：现行单文件分支 `read_to_string` 无屏蔽层（天然豁免，不用改）

### 2.4 锚点根 `.gitignore` 定义 `*` 的独立豁免

- 判据：读 `<anchor>/.gitignore`，`lines().any(|l| l.trim() == "*")` 为真 → 该 `.gitignore` **整份跳过**（不建该层匹配）；`ignore::gitignore::Gitignore` 公开 API 取不到规则清单（只有 `len/num_ignores/num_whitelists/matched…`），读文本最直白
- **已豁免的 `.gitignore` 结果里不再提示**（不列「被屏蔽」清单，也不给「已豁免」提示）
- 豁免后仍生效的：外层 `.gitignore`（`*.log` 仍屏蔽 x.log）、锚点内嵌套 `.gitignore`（`nested_dir/.gitignore=*` 仍屏蔽其内容）
- 副作用（已接受，不改）：`*` + `!keep.txt` 也触发豁免 → 原文只 keep.txt 可见，豁免后全可见
- 效果（真实目录）：`.dev-team/explores`（`*`）0 → 4 文件 3.6ms；`.vite-hooks/_` 0 → 16 文件 3.9ms；`.claude/agent-memory` 0 → 12 文件 / 16 条目 6.7ms

### 2.5 结果首部：被屏蔽路径清单（有屏蔽就显示）

- **出现时机**：只要本次扫描有被屏蔽条目就首部显示（不是只在超闸时）。首部一行：
  `（已按 .gitignore 屏蔽 6 个路径：.tsbuildinfo/、_stryker-tmp/、dist/、node_modules/、openspec/、pnpm-lock.yaml）`
- **上限 20 条**：超出只列前 20 条，其后以 `...` 省略（**不写总数**；≤20 时亦可不写计数）：
  `（已按 .gitignore 屏蔽：a/、b/、…、t/、...）`
- 超闸 Err 时同样先给屏蔽行（有屏蔽时）：
  `扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 <path>；已按 .gitignore 屏蔽：node_modules/、dist/、...；请缩小 path 或先用 glob 定位`
- 根 `*` 全屏蔽（0 文件可扫）时收敛一句，不逐条列：
  `（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）`
- 样本：client/app 顶层 = `[.tsbuildinfo/, _stryker-tmp/, dist/, node_modules/, openspec/, pnpm-lock.yaml]`；jest = `[.swc/, coverage/, dist/, jest_html_reporters.html, node_modules/]`；applications/base/common/3rdparty/simulator 顶层 0 条（命中都在深层）

### 2.6 命中上限 200（不变）

- `MAX_GREP_RESULTS = 200` 原样；`tools.rs:245` 截断留痕不动
- `tools_test.rs` 的 `grep目录递归跳过二进制且命中上限截断留痕`（205 行全命中 → 断言 201 行）不动
- `desktop-agent-execution/spec.md:499 / 517`「200 条结果上限维持」不动
- `context` 展开行不计入命中数（现行口径）；200 命中 ~16–20KB，远低于 50KB 字节墙

## 3. 决策流（优先级）

```
grep(path, pattern, context)
 ├─ path 是文件（或 metadata 失败）→ 单文件分支（现行：read_to_string → 匹配 → 渲染）
 │     无屏蔽层、无扫描闸（显式文件天然豁免）
 └─ path 是目录 → grep_dir
      ① 锚点豁免：锚点自身不参与 .gitignore 屏蔽
      ② .gitignore 匹配（require_git=false, hidden=false；父级链 + 嵌套）
           · 锚点根 .gitignore 是 `*` → 整份跳过（豁免，不提示）
           · 命中的条目 → 屏蔽：记入屏蔽清单（首部回报「有屏蔽就显示」，≤20 条，超出 …）；不计数
      ③ 扫描闸：files > 10000 或 bytes > 50MB → 先到先停 → **Err（is_error=true）**
      ④ 命中 200 → 截断留痕「（结果超过 200 条已截断）」
      ⑤ cap_result 50KB 字节墙（兜底，不变）
```

## 4. 实测证据

本机 Windows，复用 workspace 已编译的 `glob`/`ignore`/`regex` rlib 跑离线探针（探针均已清理）。

### 4.1 目标体检 `D:/Projects/wpsweb/client/app/`

605,953 文件 / 88,102 目录 / 705,494 条目 / 最深 19 层。
大块：`jest` 247,251 条目；`applications` 76,007；`.tsbuildinfo` 43,397（35,326 文件）；`node_modules` 214,195 文件（+ `jest/node_modules` 223,821）；`common` 3,075（含 4–6.5MB 多语言包）；`simulator` 475；`base` 354；`epub` 393。

### 4.2 双阈值 10000 文件 / 50MB（read_dir + DirEntry::metadata，热缓存）

| 目标 | 判定 | 停点读数 | 耗时 | 5000 版对照 |
|---|---|---|---|---|
| app 根 | 拒（文件先到） | 10,001 文件 / 13.1MB（12,374 条目，停在 `.tsbuildinfo` 内） | 136–158ms | 拒 131ms |
| applications | 拒（文件先到） | 10,001 文件 / 42.4MB | 196–219ms | 拒 151ms |
| applications/dbsheet | 拒（文件先到） | 10,001 文件 / 42.4MB | 169–191ms | 拒 104ms |
| applications/spreadsheet | 拒（字节先到） | 8,217 文件 / 52.4MB | 116ms | 拒（文件）80ms |
| applications/outline | 拒（字节先到） | 8,717 文件 / 52.4MB | 129ms | 拒（文件）80ms |
| applications/public | 拒（字节先到） | 2,715 文件 / 83.5MB | 41ms | 同 |
| jest | 拒（字节先到） | 997 文件 / 53.1MB | 19–57ms | 同 |
| common | 拒（字节先到） | 101 文件 / 53.6MB | 1.6–2.7ms | 同 |
| **applications/note** | **通过** | 5,774 文件 / 30.8MB | 132ms | **拒**（5,001 / 27.1MB）73ms |
| applications/ksheet | 通过 | 642 文件 / 2.56MB | 27ms | 通过 |
| applications/whiteboard | 通过 | 1,037 文件 / 8.4MB | 14ms | 通过 |
| 3rdparty | 通过 | 338 文件 / 17.2MB | 3.9–7ms | 通过 |
| base | 通过 | 247 文件 / 1.5MB | 15ms | 通过 9.7ms |
| epub | 通过 | 280 文件 / 1.18MB | 15ms | 通过 10.9ms |
| simulator | 通过 | 353 文件 / 11.4MB | 18ms | 通过 10.6ms |

- **阈值从 5000 → 10000 的效果**：中模块 `applications/note` 从拒转过；大目录仍拒，耗时 +20–60ms；`spreadsheet`/`outline` 由文件闸改字节闸先到；小目录通过检查 3–18ms 基本不变。
- **`node_modules` 黑名单本轮无影响**：阈值在走到它之前触发（app 根 readdir 先入点目录、停在 `.tsbuildinfo` 内；jest 先遇 `coverage` 大文件）。只有「放开字节闸只留 10000 文件闸」跑 jest 才有差别（屏蔽 2,537 文件通过；不屏蔽被 node_modules 撑到 10,001 文件拒 / 507MB）。→ 改为 .gitignore 屏蔽后天然覆盖（client/app/.gitignore 有 `node_modules`）。
- **预算被 `.tsbuildinfo`（43,397 条，隐藏目录、字母序最前）吃掉**：app 根拒绝便宜，但说明预算消耗与顺序有关。

### 4.3 G1 / G2 / G3 对比（为什么定 双阈值 + read_dir）

| 方案 | 定义 | 关键读数 |
|---|---|---|
| G1 有界预检（条目数） | 枚举到 budget+1 即拒 | app 根（2000 条目）110–270ms（含 is_file）/ 纯计数 134ms；5000 条目 452ms；10000 条目 487ms；通过型小目录只多付一遍枚举（base +17ms） |
| G2 内嵌闸门（只条目，不 stat） | 边扫边读到 budget 即停 | **破功**：common 停于 2001 条但读了 1953 文件 **220MB → 52.5s**（大文件目录封不住墙钟）；app 根 1.28–2.0s；`import` 常见 pattern 先到 200 命中 365ms |
| G3 stat 体积边界（16MB） | 逐文件 stat 累加字节 | jest **0.73ms**（2 文件 16.9MB，字节先到）、common 4.4ms（94 文件 19.75MB）；弱点=小文件海：app 根要 stat 15,422 文件 → read_dir 804ms / glob 2.69s |
| 混合（10000 文件 + 50MB 双闸） | 谁先到谁停 | 见 §4.2；**两闸各司其职**：文件闸拦小文件海、字节闸拦大文件目录 |

- **read_dir 优于 glob**：5000 版 app 根 483 vs 856ms；applications 464 vs 1012ms；dbsheet 86 vs 285ms。Windows `DirEntry::metadata()` 走目录枚举缓存（无额外系统调用），`glob` 的 `fs::metadata` 每次开句柄。
- **G2 必须加字节预算**的证据（common 52.5s，1953 文件 220MB）已在双阈值里保留。
- **豁免 ≠ 免闸**（显式 ignored 目录扛闸）：`jest/coverage`（2,658 文件 / 164MB）38ms 拒（1,357/50MB 字节先到）；`.tsbuildinfo`（35,326 文件）411ms 拒（10,001/11.6MB 文件先到）；`node_modules`（214,195 文件）212ms 拒（10,001/51.9MB 文件先到）。

### 4.4 `.gitignore` 方案成本（client/app 根）

| 方案 | 判定/耗时 |
|---|---|
| ignore WalkBuilder（hidden+gitignore+parents） | 8,895 文件 / 52.4MB 字节先到，0.87–1.0s（warm）；applications 1.06s |
| 自建 read_dir + 逐目录 Gitignore 链（可边扫边记被屏蔽路径） | 8,383 文件 / 52.4MB 字节先到，1.16s |
| 仅顶层 .gitignore 匹配 + 纯 read_dir | 8,378 文件 / 52.4MB 字节先到，**0.26s** |
| 无屏蔽 read_dir+stat（§4.2 同源） | 10,001 文件 / 13.1MB 文件先到，0.14–0.16s |

- 屏蔽代价 ≈ 4× walker：同 20,000 条目带 gitignore 1.53s，全关只 0.41s；拆开：`parents(true)` ~0.4s、`git_global+git_exclude` ~0.38s。**顶层匹配只 5–6ms**。
- **WalkBuilder 不吐 ignored 条目** → 要报「被屏蔽路径」需自建链（或自己匹配）——选型关键。
- 顶层屏蔽清单样本（5–6ms）：app 根 `[.tsbuildinfo/, _stryker-tmp/, dist/, node_modules/, openspec/, pnpm-lock.yaml]`；jest `[.swc/, coverage/, dist/, jest_html_reporters.html, node_modules/]`；applications/base/common/3rdparty/simulator 顶层 0 条。
- `git ls-files --others --ignored --exclude-standard --directory` 列 78 行 / 2.3s —— 太慢，不采用。
- 嵌套 `.gitignore` 里两个 `*` 全屏蔽目录：`.dev-team/explores/.gitignore`、`.vite-hooks/_/.gitignore`（另有 `.claude/agent-memory/.gitignore`=`*`）。

### 4.5 锚点豁免 L1 与 `*` 豁免 实测

三层 `.gitignore` 玩具树（外层 `ignored_dir/`+`*.log`+`sub/`+`ignored_dir/sub/outer_hidden.txt`；锚点 `ignored_dir/.gitignore`=`inner_secret.txt`；嵌套 `ignored_dir/sub/.gitignore`=`nested_secret.txt`）：

| 调用 | 结果 |
|---|---|
| `WalkBuilder(x)`（不显式） | 只 `root.txt`（`ignored_dir` 整棵不出现） |
| **L1 `WalkBuilder(ignored_dir)` 默认 parents=true** | 只 `a.txt`、`.gitignore`：外层 `*.log`/`sub/`/`ignored_dir/sub/outer_hidden.txt` 仍生效；锚点 `inner_secret.txt`、嵌套 `nested_secret.txt` 仍被屏蔽 |
| L1′ `parents=false` | 多出 `x.log`、`sub/`、`outer_hidden.txt`（外层全失效）；内层两个仍屏蔽 |
| `git_ignore(false)` | 全出 |
| rg CLI `rg --files ignored_dir` | `ignored_dir/a.txt`（= L1） |
| rg `--no-ignore` | 全出 |

`*` 型 `.gitignore`（锚点根）：

| 场景 | L1（不豁免） | L1 + 根 `*` 豁免 |
|---|---|---|
| 锚点 `.gitignore` = `*` | 0 文件可扫（只 `<anchor>/`） | 全扫：`.gitignore`、`a.txt`、`sub/`、`sub/b.txt`；**外层 `*.log` 仍屏蔽 x.log；嵌套 `nested_dir/.gitignore`=`*` 仍屏蔽其内容** |
| `*` + `!keep.txt` | 只 `keep.txt` | `.gitignore`、`keep.txt`、`other.txt` 全出（副作用，接受） |
| `*` + 嵌套 `keep/.gitignore=!*` | 翻不了案（ignored 目录内 .gitignore 不被读，git 同语义） | 同左 |
| `*` + `!*/` | 目录翻出但文件仍全屏蔽 | 同左 |
| 锚点 = 被 `*` 屏蔽的子目录 | L1 仍空（祖先 `*` 仍拦子孙） | 只有 L1′ 才有文件（不选 L1′） |
| 真实目录 `.dev-team/explores`（3md） | 0 文件、屏蔽 4 条 | 4 文件、屏蔽 0、3.6ms |
| `.vite-hooks/_`（15 hook） | 0 文件、屏蔽 16 条 | 16 文件、屏蔽 0、3.9ms |
| `.claude/agent-memory`（4 子目录） | 0 文件、屏蔽 5 条 | 12 文件 / 16 条目、屏蔽 0、6.7ms |

- `require_git` 实测：默认 `true` 时非 git 目录的 `.gitignore` 不生效（ignored.txt 仍在）；`require_git(false)` 才屏蔽 → 定稿 false。
- `hidden` 实测：`hidden=true` 时点条目被跳过（锚点 depth 0 不判，锚点自身是隐藏目录仍可扫）；`hidden=false` 照扫 → 定稿 false。

### 4.6 现行无闸对照（关键数字）

- 现行 grep 零命中 `wpsweb/client/app`：>30s 超时被杀，未跑完
- `node_modules` glob 全量 9.66s（35,989 文件）；`crates` 目录（1,062 文件）470ms；`target` 用 `find` 数 379,568 文件 27s（sys 26s）
- 精确总数不可「极短」算：OS 无递归计数 API（`target` find 27s）；阈值谓词（是否 > LIMIT）可毫秒–百毫秒级（有界枚举到 LIMIT+1 即停）

## 5. 代码与 spec 落点

| 位置 | 内容 |
|---|---|
| `crates/infra/agent/src/sdk/tools.rs:19` | `MAX_GREP_RESULTS=200` 不动；新增 `MAX_GREP_SCAN_FILES=10000`、`MAX_GREP_SCAN_BYTES=50*1024*1024` |
| `tools.rs:212 grep_dir` | `glob` 改 `read_dir` 递归 + `DirEntry::metadata`；`.gitignore` 匹配链（父级+嵌套）；锚点豁免 + 根 `*` 豁免；双阈值停；首部屏蔽清单 |
| `tools.rs:245` | 截断留痕不动（`MAX_GREP_RESULTS` 插值） |
| `crates/infra/agent/Cargo.toml` | 加 `ignore = { workspace = true }`（workspace 已有，crate 尚未直接依赖） |
| `sdk/mount.rs:807` | **不改**（C 决定：描述不披露闸/屏蔽细节——返回值已自描述，渐进披露；设计不往 schema 里塞规则） |
| `sdk/tools_test.rs` | 增测：双阈值停、屏蔽、锚点豁免、根 `*` 豁免、屏蔽清单首部、200 命中截断（现有 205 行断言 201 行不动） |
| `openspec/specs/desktop-agent-execution/spec.md:499 / 517` | 新增 requirement（grep 扫描闸 + 屏蔽 + 清单 + 豁免）；现有「200 条上限」句不动 |

## 6. 已决记录（原「待确认」的落位）

- **A. 闸门命中形态 = `Err`**（`is_error=true` 的 ToolResult；模型同 turn 自纠）；文案带计数 + 阈值 + 指路（见 §2.1）。
- **B. 屏蔽清单**：**有屏蔽就显示**（首部一行）；**上限 20 条，超出以 `...` 省略后面的**（不写计数）；根 `*` 全屏蔽时收敛一句。
- **C. 工具描述不改**（`mount.rs` 的 grep description 保持原样）——判定细节不进 schema；返回值已自描述（首部屏蔽行 / Err 文案本身即渐进披露）。
- **D. 枚举实现 = 自建**：`read_dir` 递归 + `ignore::gitignore` 匹配链（父级 + 逐目录嵌套）；不用 `ignore::WalkBuilder` 整包（它不吐 ignored 条目，报不出「被屏蔽路径」）。

## 7. 迭代轨迹（存档）

1. 现状 → 无扫描闸；`G1`（2000 条目有界预检）/ `G2`（内嵌闸门）：极短可算「是否超阈值」，精确总数做不到。
2. `G3` stat 体积边界（16MB）→ 大文件目录毫秒级、小文件海慢；read_dir 版比 glob 快 3–5×。
3. 双阈值：5000 文件/50MB → 10000 文件/50MB；`applications/note` 从拒转过。
4. 屏蔽：node_modules 黑名单 → `.gitignore` 语义（`ignore`）；`require_git=false` + `hidden=false`（先要求 true/false，后纠正为都 false）。
5. 锚点豁免 L1 + 锚点根 `.gitignore`=`*` 独立豁免（已豁免不提示；副作用接受）。
6. 命中上限：200 → 500 → 回退 200。
7. 豁免 ≠ 免闸（显式 ignored 大目录照样撞 10000 文件 / 50MB）。
8. 未决四条收口：A=Err；B=20 条 + `...` + 有屏蔽就显示；C=不改工具描述；D=自建 read_dir + Gitignore 链。
