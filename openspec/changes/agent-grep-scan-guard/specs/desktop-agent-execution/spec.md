# desktop-agent-execution Delta

## ADDED Requirements

### Requirement: SDK 引擎 grep 扫描闸（双阈值有界枚举）

SDK 引擎 grep 工具的目录分支 SHALL 受扫描量闸约束；枚举走法 SHALL 为自建 `read_dir` 递归 + `DirEntry::metadata`（MUST NOT 使用 `glob` 模式枚举，MUST NOT 使用 `ignore::WalkBuilder` 整包——它不吐出被屏蔽条目，报不出屏蔽清单）：

- **双阈值常量**：`MAX_GREP_SCAN_FILES = 10000`、`MAX_GREP_SCAN_BYTES = 50 * 1024 * 1024`（50MB），常量落 `sdk/tools.rs`（与 `MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` 同址）；`MAX_GREP_RESULTS = 200` 与 `MAX_RESULT_BYTES = 50_000` 维持不变
- **计数口径**：只数文件（目录不计数）；每个被扫文件按 `metadata.len()` 累加字节；被 `.gitignore` 屏蔽的条目先跳过、不计数（见「SDK 引擎 grep 的 .gitignore 屏蔽与锚点豁免」）
- **先到先停**：`files > 10000` 或 `bytes > 50MB` 任一先到即停——文件闸拦小文件海、字节闸拦大文件目录，两闸各司其职
- **闸门命中 = `Err`**：`is_error=true` 的 ToolResult（run 不中断，模型在同一 turn 内可自纠）；拒绝面 MUST NOT 读取任何文件内容（走到闸即停，零 `read_to_string`）；文案带「计了哪个数 / 阈值 / 指路」，按先到的那个给：
  - 文件先到：`扫描范围过大：已枚举 10001 个文件（上限 10000）——路径 <path>；请缩小 path 到更具体子目录，或先用 glob 定位文件`
  - 字节先到：`扫描范围过大：累计已读 <X> MB（上限 50 MB）——路径 <path>；请缩小 path 或改用 glob 定位文件`
  - 超闸时若有被屏蔽路径，屏蔽行一并给出（见「SDK 引擎 grep 屏蔽路径回报与上限不变」）
- **豁免 ≠ 免闸**：显式指定被 `.gitignore` 屏蔽的目录照样受双阈值约束（锚点豁免只免屏蔽、不免扫描量闸）；显式文件 `path` 走现行单文件分支（`read_to_string` 直读）——无屏蔽层、无扫描闸

#### Scenario: 文件闸先到

- **WHEN** grep 一个文件数越过 10000 的目录（字节量未到 50MB）
- **THEN** 枚举到第 10001 个文件即停并返回 `Err`（`is_error=true`），文案含已枚举文件数、上限 10000、路径与缩小 path / 先用 glob 定位的指路

#### Scenario: 字节闸先到

- **WHEN** grep 一个大文件目录（文件数未到 10000、累计字节越过 50MB）
- **THEN** 累计越过 50MB 即停并返回 `Err`，文案含累计字节量（MB 形态，如 `50.0 MB`）、上限 50 MB、路径与指路

#### Scenario: 拒绝面零内容读取

- **WHEN** 目录扫描撞到任一道闸
- **THEN** 走到闸即停，未对闸后任何文件执行 `read_to_string`（机械可查 + 行为断言：大目录拒绝耗时与「只枚举不读内容」同量级）

#### Scenario: 双闸之下正常扫描

- **WHEN** grep 一个 10000 文件 / 50MB 之内的目录
- **THEN** 正常扫描完并返回命中结果（非 `Err`），走法为 `read_dir` 递归 + `DirEntry::metadata`

#### Scenario: 被屏蔽条目不计数

- **WHEN** 目录中存在被 `.gitignore` 屏蔽的大目录（如 `node_modules`）
- **THEN** 屏蔽条目先被跳过、不进入文件计数与字节累加，不把扫描预算推向闸值

#### Scenario: 显式 ignored 目录照样受闸

- **WHEN** 显式 `path` 指向一个被 `.gitignore` 屏蔽且越过双阈值的目录（如 `jest/coverage`）
- **THEN** 锚点豁免不让它绕过扫描闸：返回 `Err`（按先到的那个数给文案）

#### Scenario: 显式文件锚点免屏蔽免闸

- **WHEN** 显式 `path` 指向单个文件（含被 `.gitignore` 屏蔽的文件、或不存在路径回落读取错误）
- **THEN** 走现行单文件分支：无屏蔽层、无扫描闸、无屏蔽清单首部；缺失路径仍 `Err`（「读取失败: …」）

### Requirement: SDK 引擎 grep 的 .gitignore 屏蔽与锚点豁免

SDK 引擎 grep 目录分支 SHALL 按 `.gitignore` 语义屏蔽（`ignore` crate 的 gitignore 匹配，`require_git = false`、`hidden = false`），并 SHALL 实现锚点豁免 L1 与锚点根 `*` 独立豁免：

- **语义开关**：`require_git = false`（非 git 目录的 `.gitignore` 也生效，不依赖 `.git` 存在）；`hidden = false`（不按点开头 / HIDDEN 属性跳过——`.dev-team` / `.claude` / `.tsbuildinfo` 等照扫，`.git` 靠项目 `.gitignore` 挡）
- **规则来源**：父级 `.gitignore` 链 + 逐目录嵌套 `.gitignore`（`!` 否定、目录型规则、父级链、嵌套均按 gitignore 语义）；屏蔽只按 `.gitignore` 文件链——MUST NOT 读 git 索引 / `.git/info/exclude` / 全局 gitignore（`git ls-files --others --ignored` 量级过慢，不采用）
- **锚点豁免 L1**：显式 `path`（锚点）**自身**免屏蔽（被忽略的目录可进、被忽略的文件经单文件分支可读）；锚点内（含嵌套）`.gitignore` **仍生效**；祖先 `.gitignore` 对锚点内子路径的规则**仍生效**（`*.log`、目录型规则、带路径规则都还拦）——等价 ignore crate 默认 `parents=true` / rg 默认语义；MUST NOT 取 L1′（`parents=false`，外层规则对锚点内子路径全放开）
- **锚点根 `*` 独立豁免**：锚点根 `.gitignore` 存在一行 trim 后为 `*`（`lines().any(|l| l.trim() == "*")`）⇒ 该 `.gitignore` **整份跳过**（不建该层匹配）；已豁免的 `.gitignore` 在结果里**不再提示**（不列屏蔽清单、也不给「已豁免」提示）；豁免后外层 `.gitignore` 与锚点内嵌套 `.gitignore` 仍生效；`*` + `!keep.txt` 也触发整份豁免（本地可见面全开）的副作用**已接受**（不改）
- **依赖**：`crates/infra/agent/Cargo.toml` SHALL 增 `ignore = { workspace = true }`（workspace 锁已有 `ignore = "0.4"`，零新增包）
- 被屏蔽条目 SHALL 记入屏蔽清单供结果首部回报（见「SDK 引擎 grep 屏蔽路径回报与上限不变」），且不计数、不读内容

#### Scenario: 非 git 目录 .gitignore 生效且点条目照扫

- **WHEN** grep 一个无 `.git` 的目录，其 `.gitignore` 屏蔽某文件，另有 `.dev-team` 一类点目录在场
- **THEN** 被 `.gitignore` 屏蔽的文件不出现（`require_git=false`）；点目录照扫（`hidden=false`）；`.git` 若有且被 `.gitignore` 规则匹配则不扫

#### Scenario: 父级与嵌套 .gitignore 链同时生效

- **WHEN** 祖先 `.gitignore` 有一条带路径规则屏蔽锚点内子路径（如 `client/app/openspec*`），锚点内某子目录另有嵌套 `.gitignore` 屏蔽其内容
- **THEN** 两处规则都生效：祖先规则拦下锚点内子路径、嵌套规则拦下该子目录内容

#### Scenario: 锚点豁免 L1

- **WHEN** 显式 `path` 指向一个被祖先 `.gitignore` 屏蔽的目录（`ignored_dir`）
- **THEN** 锚点自身可进并扫描；祖先 `.gitignore` 对其内子路径的规则仍生效（`*.log` / `sub/` 仍拦）；锚点自己的 `.gitignore` 与其内嵌套 `.gitignore` 仍生效（`inner_secret.txt` / `nested_secret.txt` 仍被屏蔽）——与 rg 默认行为一致

#### Scenario: 锚点根 `.gitignore` 为 `*` 整份跳过

- **WHEN** 锚点根 `.gitignore` 含一行 trim 后为 `*`（如 `.dev-team/explores` / `.vite-hooks/_`）
- **THEN** 该 `.gitignore` 整份跳过，锚点内文件照扫；外层 `.gitignore`（如 `*.log`）仍屏蔽锚点内子路径；锚点内嵌套 `.gitignore=*` 仍屏蔽其内容；结果里不给「已豁免」提示、不列被屏蔽条目

#### Scenario: `*` + `!keep.txt` 副作用接受

- **WHEN** 锚点根 `.gitignore` 为 `*` 加 `!keep.txt`
- **THEN** 整份跳过 ⇒ 锚点内全部文件可见（不只 `keep.txt`）——已接受的副作用，spec 明文认账

#### Scenario: 显式文件锚点无屏蔽层

- **WHEN** 显式 `path` 指向一个被 `.gitignore` 屏蔽的单个文件
- **THEN** 走现行单文件分支直接读取匹配，无屏蔽层、无屏蔽清单首部

### Requirement: SDK 引擎 grep 屏蔽路径回报与上限不变

SDK 引擎 grep 目录分支 SHALL 在结果首部回报被屏蔽路径，并有界清单与命中上限如下：

- **有屏蔽就显示**：只要本次扫描有被屏蔽条目（不论是否超闸），结果首部 SHALL 显示一行 `（已按 .gitignore 屏蔽 N 个路径：<清单>）` 形态；无屏蔽时 MUST NOT 出现该行（零噪声）；目录条目带 `/` 尾缀（如 `node_modules/`），文件条目无尾缀（如 `pnpm-lock.yaml`）
- **上限 20 条**：屏蔽清单超过 20 条时 SHALL 只列前 20 条，其后以 `...` 省略（MUST NOT 写总数）；≤20 条时可省略计数
- **根 `*` 全屏蔽收敛一句**：锚点扫描因 `*` 规则 0 文件可扫时 SHALL 收敛为一句（不逐条列屏蔽清单）：`（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）`
- **超闸 `Err` 同带屏蔽行**：闸门 `Err` 时若有屏蔽，屏蔽行一并给出（文案含计数 + 阈值 + 路径 + 屏蔽清单 + 指路）
- **命中上限 200 不变**：`MAX_GREP_RESULTS = 200` 原样、超 200 截断留痕「（结果超过 200 条已截断）」原样；`context` 展开行不计入命中数（现行口径）；`MAX_RESULT_BYTES = 50_000` 字节墙兜底不变
- **工具定义零改动**：`sdk/mount.rs` 的 grep 工具 `description` / `parameters` SHALL 逐字不变（判定细节不进 schema，返回值已自描述）

#### Scenario: 有屏蔽就显示首部行

- **WHEN** grep `client/app` 顶层（其 `.gitignore` 屏蔽 `.tsbuildinfo` / `_stryker-tmp` / `dist` / `node_modules` / `openspec` / `pnpm-lock.yaml` 六条）
- **THEN** 结果首部一行按 `（已按 .gitignore 屏蔽 6 个路径：.tsbuildinfo/、_stryker-tmp/、dist/、node_modules/、openspec/、pnpm-lock.yaml）` 形态显示；目录条目带 `/`、文件条目无尾缀

#### Scenario: 无屏蔽零首部

- **WHEN** grep 一个无 `.gitignore` 命中条目的目录
- **THEN** 结果无屏蔽首部行（首行即命中或「无匹配行」占位）

#### Scenario: 超过 20 条只列前 20 条加省略

- **WHEN** 被屏蔽条目超过 20 条
- **THEN** 只列前 20 条，其后以 `...` 省略，不写总数

#### Scenario: 根 `*` 全屏蔽收敛一句

- **WHEN** 锚点扫描因 `*` 规则 0 文件可扫（如锚点位于被 `*` 屏蔽的祖先目录之下，L1 仍空）
- **THEN** 结果收敛为一句「（锚点内 .gitignore 全屏蔽：规则 *，0 文件可扫——可显式指定文件路径，或用 ls / read 查看 .gitignore）」，不逐条列屏蔽清单

#### Scenario: 超闸 `Err` 带屏蔽行

- **WHEN** 目录既有被屏蔽条目、又越过扫描闸
- **THEN** 返回 `Err`，文案含计数 + 阈值 + 路径 + 屏蔽行 + 指路

#### Scenario: 200 命中截断留痕不变

- **WHEN** grep 一个 205 行全命中的文件（经目录分支）
- **THEN** 返回 200 命中 + 1 行「（结果超过 200 条已截断）」（共 201 行）——既有断言不动

#### Scenario: grep 工具定义零改动

- **WHEN** 对比变更前后 `sdk/mount.rs` 的 grep `ToolDefinition`（`description` / `parameters`）
- **THEN** 逐字相同；正则语义与 `context` 参数声明照旧

## Module Contract

| 模块 FQN | 职责 | 关键契约 |
|---|---|---|
| `Backend.Infra.AgentRuntime`（`packages/desktop/src-tauri/crates/infra/agent/`） | grep 目录分支的扫描闸 + `.gitignore` 屏蔽 + 屏蔽回报 | `sdk/tools.rs::grep_dir` 重写为 `read_dir` 递归 + `ignore::gitignore` 匹配链；新增常量 `MAX_GREP_SCAN_FILES = 10000` / `MAX_GREP_SCAN_BYTES = 50 * 1024 * 1024`；`MAX_GREP_RESULTS = 200` / `MAX_RESULT_BYTES = 50_000` 不变；`sdk/mount.rs` grep 定义零改动 |

### Function: `packages/desktop/src-tauri/crates/infra/agent/src/sdk/tools.rs`（改）

| 项 | 签名 / 变化 | 描述 |
|---|---|---|
| `grep` | 零改动（分发不变：`path` 是目录 → `grep_dir`；否则单文件分支） | `pattern` 空 / 非法正则 `Err` 照旧；显式文件锚点无屏蔽层、无闸 |
| `grep_dir` | 重写：`glob` 枚举 → `read_dir` 递归 + `DirEntry::metadata`；`.gitignore` 匹配链（父级 + 逐目录嵌套，`require_git=false`、`hidden=false`）；锚点豁免 L1 + 根 `*` 整份跳过；双阈值先到先停（`Err`）；首部屏蔽清单（≤20 条 + `...`；根 `*` 全屏蔽收敛一句）；命中 200 截断留痕不动 | 目录递归分支；被屏蔽条目不计数、不读内容；拒绝面零内容读取 |
| `MAX_GREP_SCAN_FILES` | 新增常量 `10000` | 扫描闸文件数阈值（只数文件） |
| `MAX_GREP_SCAN_BYTES` | 新增常量 `50 * 1024 * 1024` | 扫描闸字节阈值（`metadata.len()` 累加） |
| `MAX_GREP_RESULTS` / `MAX_RESULT_BYTES` | 零改动 | 200 命中上限 / 50KB 单结果字节墙 |

### Dependency: `packages/desktop/src-tauri/crates/infra/agent/Cargo.toml`（改）

| 项 | 变化 | 描述 |
|---|---|---|
| `ignore` | 新增 `ignore = { workspace = true }` | workspace 锁已有 `ignore = "0.4"`，零新增包；`glob` 依赖保留（glob 工具仍用） |
