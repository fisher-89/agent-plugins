# desktop-mutation-testing Specification

## Purpose

定义桌面突变测试（mutation testing）契约：以 change 编辑集（`change_edit_set`）为突变范围唯一单源，js 族 Stryker / rust cargo-mutants 分框架执行与 outcome 映射、score 口径与逐 suite 阈值判定、整体执行与耗时估算、sandbox 落位与清理（失败桶临时面保留）、失败升格交决策、桶级复用门与中断回读。

## Requirements

### Requirement: 突变范围清单封装（change_edit_set 单点）

桌面突变范围 SHALL 以 change 编辑集为唯一权威：vcs 边界 SHALL 单点封装 `change_edit_set(root, base) -> Vec<String>`——跟踪改动取 `git diff <base> --name-only -z --relative`（worktree 语义下 base=HEAD，恰为本 change 编辑集；`--relative` 以 workspace 根为路径基准——workspace 为仓库子目录时 git 默认出仓库根相对前缀，与 `tests[].root` 的坐标系错位会让归桶零命中、静默走 EmptyDiff 零突变）、untracked 面经 `git ls-files --others --exclude-standard -z`（默认 cwd 相对，同 workspace 根基准）并入（新建源文件不 add 也入清单）、排序去重并 POSIX 归一后返回；`change_edit_patch(root, base)` SHALL 以同式 `git diff <base> --relative` 产出补丁（a/ b/ 路径与清单同基准，`--in-diff` 切片与贴补丁才在 workspace 根同一坐标系）。该封装是**突变范围与文件清单的唯一入口**：`MutationRunner::run(root, name, files)` 收清单入参，清单获取经 vcs 缝注入（实现落 `crates/infra/vcs`，port 归消费者），checks-runtime 依赖面 MUST NOT 扩 vcs；全仓 MUST NOT 存在第二处取 diff / 反推突变文件的触点（CLI 侧清单反推逻辑不移植、不动）。清单取数链路内 SHALL 幂等确保 mutation 调试产物忽略规则（`_stryker-tmp/`、`mutation-stryker-seg-*.conf.json` 与 `mutation-stryker-seg-*.pin.cjs` 三 pattern）写入 workspace `.git/info/exclude`（经 `git rev-parse --git-path` 解析——linked worktree 与主仓共享 common-dir 一份；行终止符跟随既有内容、目录缺失补建），并 SHALL 撤出索引面残留（`git ls-files --cached` 探测——intent-to-add 条目不出 `diff --cached` 但 `add -A` / commit 会真正收录；`git reset -q --` 只撤索引、文件留盘）。ensure 失败显式 `Err`（保证优先：排除写不进就别让 mutation 继续跑）。

#### Scenario: 清单恰为编辑集含 untracked

- **WHEN** worktree 内一 change 编辑了 3 个已跟踪文件并新建 1 个未 add 的源文件，调用 `change_edit_set(root, HEAD)`
- **THEN** 返回恰为 4 个文件路径（跟踪 3 + untracked 1），字典序去重、POSIX 分隔符归一；无 net-zero 去噪、无 change 清单反推

#### Scenario: workspace 为仓库子目录时路径以 workspace 根为基准

- **WHEN** workspace 根是 git 仓库的子目录（worktree 落位 `host/<rel>`），编辑集含已跟踪改动
- **THEN** `change_edit_set` / `change_edit_patch` 的路径均以 workspace 根为基准（无 `host/<rel>/` 前缀）；MUST NOT 因 git 默认的仓库根相对前缀使归桶零命中而静默走 EmptyDiff 零突变

#### Scenario: 唯一入口多消费者同源

- **WHEN** MutationRunner 与未来其他消费者（如 diff 摘要）各自需要变更文件清单
- **THEN** 两者均经 `change_edit_set` 取数（同源同口径）；infra/vcs 之外无 `git diff --name-only` / `ls-files --others` 清单拼装逻辑

#### Scenario: 取数链路幂等确保忽略规则

- **WHEN** `change_edit_set` 在调试产物忽略规则未在位（或仅部分在位）的 workspace 上取数
- **THEN** `.git/info/exclude` 被幂等补齐三条 pattern（已全在则零写盘）；后续 `ls-files --others --exclude-standard`、`status --porcelain`、`add -A` 三面均不再呈现调试产物

#### Scenario: 索引面残留撤出

- **WHEN** 修复前遗留的 intent-to-add / staged 调试产物在索引（`ls-files --cached` 可见）
- **THEN** ensure 后该条目被 `git reset -q --` 撤出索引、文件留盘；`add -A` 后 `diff --cached` 不含

### Requirement: 突变执行框架矩阵与映射表

突变执行 SHALL 按框架分派执行器（每 suite 桶一次执行，不拆段）：js 族（jest / vitest / vite-plus）经 Stryker（无 in-diff，`mutate` 面 = `change_edit_set` 清单经消费面过滤后的子集：`suite.excludes` 全桶消费——任何 suite 的排除 glob 命中即不入任何桶；Stryker 桶专属且 tool-scoped 的三规则——可插桩扩展名 allowlist（镜像 `@stryker-mutator/instrumenter` `getFormat` 注册表：`.js/.jsx/.mjs/.cjs/.ts/.mts/.cts/.tsx/.vue/.html/.htm/.svelte`）；`.i.*` 生成物过滤（basename 形如 `<主干>.i.<扩展名>`，如 `dbUtil.i.ts`——archi-api 纯类型产物与手写 `.i.*` 一律不过突变面）；测试文件剔除并反推模块源码（路径含 `__tests__/` 或 basename 含 `.test.` / `.spec.` 的测试文件是判定 oracle，自身不入 mutate 面；去掉 `.test` / `.spec` 标记段得到同目录源码，其归属模块与展开规则见「模块级突变范围展开（测试文件变更）」——同名源码在盘且通过同一过滤（excludes / `.i.*` / 可插桩 / 测试标记）才入面，模块展开的面同样经该过滤；删除面与无对应源码且无模块可展开的测试文件不驱动源码突变）；rust 桶不受扩展名 / 测试文件约束（cargo-mutants `--in-diff` 切片自滤））。过滤落点为归桶时刻（`bucket_suites`）：全桶滤空（含反推后仍为空）SHALL 走 `EmptyDiff` skip 面（Pass、mutation 位 null、零 spawn——「mutate 清单非空但匹配 0 文件 → dry-run 0 mutant → score 100.0 静默假 Pass」路径 MUST NOT 可达）；单桶滤空 SHALL 掉出 runnable（该 suite 不执行）。rust 经 cargo-mutants（`--in-diff` 行级精度优先，untracked 面经 `git add -N` 或 `--file` 补充，形态 design 定稿；`--json` 输出；`--baseline skip`——TestExecution 绿跑已保证基线）。突变并发 SHALL 分执行器折算并配 per-mutant timeout 护栏（防单突变体挂死，与执行超时编排正交）：rust 桶 cargo-mutants `--jobs = max(1, 可用并行度 / 4)`（16 线程 → 4），且每 worker 内测试线程数 SHALL 钉为 4（经 `--cargo-test-arg` 透传给 nextest 的 `-j`，该参数只进 Test 阶段、不污染 `--check`）——worker 数即「各持副本并冷编整包」的份数（实测单份 ~110 s），两层乘积须钉在核数附近；编译侧并发由 cargo-mutants 的 GNU jobserver 在所有子进程间全局封顶（默认 NCPUS），不随 worker 数叠乘。worker 副本（scratch）目录 SHALL 经 `TEMP` / `TMP` / `TMPDIR` 三键重定向到 `<suite 执行目录>/target/mutants-scratch`：系统盘临时区的进程启动成本是同源盘的 2~3 倍，nextest 逐用例起进程会把该差距放大成整包测试的数倍墙钟（实测同一份 archi 测试：系统临时目录 78 s、同源盘 29 s）；落在 `target/` 内是因为顶层 `target` 已被 cargo-mutants 排除复制（放别处会把 scratch 自身复制进每个 worker 副本）。目录建不成时 SHALL 静默不注入（回退系统临时目录，行为与未加重定向一致）。同时 SHALL 以 `GIT_CEILING_DIRECTORIES` 追加 `<suite 执行目录>/target` 入口（保留外部既有值、按平台分隔符拼接；建目录失败时不注入）——worker 副本落在 scratch 内无 `.git`，不设 ceiling 时测试进程的 git 会向上回溯到真 worktree 的 `.git`，普通 tempdir 夹具的 reset / status 会命中外层仓。spawn 前 SHALL 连同 `mutants.out` 一并清场 `mutants.out.old`（cargo-mutants 起跑时若发现 `mutants.out` 已在位，会把整个旧目录改名到此而非删除，逐次运行无限堆积）。worker 副本 SHALL 经 `--gitignore true` 按 `.gitignore` 剪枝（cargo-mutants 默认不看 gitignore，会把未跟踪的构建产物一并复制：本仓库 `crates/target` 不剪枝时单份副本 246 MB / 962 文件，剪枝后 9 MB / 493 文件）；剪掉的内容是未跟踪 / 已忽略文件，构建所需全部在跟踪集内。任一层放开都会让测试进程互相饿死（实测纯函数突变体撞满 per-mutant 超时 → 假 timeout）。Stryker 桶 `concurrency` SHALL 独立取半 CPU——它只有一个进程、一份 sandbox，`concurrency` 是进程内运行器槽位，不存在副本冷编的乘法放大。cargo-mutants outcome 映射 SHALL 定案为：`caught→killed / missed→survived / timeout→timeout / unviable→compileError / not-mutated→ignored`。无突变执行器的框架（node-test 等）SHALL 跳过该 suite 突变并记 evidence，MUST NOT Err、MUST NOT 静默无痕（NoExecutor 跳过面不受过滤规则约束——tool-scoped）。

#### Scenario: cargo-mutants 映射表口径

- **WHEN** cargo-mutants 报告含 caught / missed / timeout / unviable / not-mutated 五类 outcome
- **THEN** 逐类映射为 `MutationMeasured` 的 killed / survived / timeout / compileError / ignored（unviable MUST NOT 映射 ignored——分母排除口径与 Stryker compileError 同语义）

#### Scenario: 不可插桩文件不入 mutate 面

- **WHEN** change 编辑集含 js suite 根下的 `package.json` / `*.md` / `*.css` / `*.yaml` / `*.png` 等白名单外扩展名文件
- **THEN** 该文件被归桶过滤剔除，Stryker 桶 `mutate` 清单不含（插桩器 `Unable to parse … No parser registered` 崩溃路径不可达）

#### Scenario: 测试文件反推源码且自身剔除

- **WHEN** 编辑集含 `a.test.ts` / `b.spec.tsx` / `__tests__/helper.ts` 落 vitest 桶（同目录 `a.ts` / `b.tsx` 在盘，无架构模型归属），及 `tests/x.rs` 落 rust 桶
- **THEN** `a.test.ts` / `b.spec.tsx` 自身不入 mutate 面，反推出的 `a.ts` / `b.tsx` 入面（无归属 / 根兜底时不触发模块展开，见「模块级突变范围展开（测试文件变更）」）；`__tests__/helper.ts` 无同目录源码可反推，仅自身剔除；rust 桶不受约束（`--in-diff` 自滤）

#### Scenario: `.i.*` 生成物不入 mutate 面

- **WHEN** 编辑集含 `dbUtil.i.ts` / `foo.i.tsx` 等 `.i.*` 文件（无论是否由 archi-api 生成）
- **THEN** 归桶过滤剔除，Stryker 桶 `mutate` 清单不含；由 `.i.*` 测试文件反推出的同名 `.i.*` 源码同规则剔除

#### Scenario: excludes 全桶消费

- **WHEN** 任意 suite 的 `excludes` glob 命中编辑集内文件（无论该 suite 框架为何）
- **THEN** 该文件不入任何桶（CLI `isFileExcluded` 同口径）

#### Scenario: 全桶滤空假绿防线

- **WHEN** 某 js suite 的编辑集文件全被过滤（只碰了文档 / 配置 / `.i.*` 生成物 / 盘上无对应源码的测试文件）
- **THEN** EmptyDiff skip（conclusion Pass、mutation 位 null、零 spawn）；MUST NOT 进入执行（dry-run 0 mutant → score 100.0 假 Pass 路径不可达）

#### Scenario: 无执行器框架跳过留痕

- **WHEN** tests[] 声明 node-test suite 且其文件入突变范围（含测试文件）
- **THEN** 该 suite 仍产 NoExecutor 跳过（过滤规则 tool-scoped 不作用于无执行器桶）并记 evidence，runner 不 Err、不静默；其余 suite 突变照常执行

### Requirement: score 口径与逐 suite 阈值判定

突变得分 SHALL 沿既有公式：`score = (killed + timeout) / (total - ignored - compileError - runtimeError)`（分母排除 ignored + compileError + runtimeError；分母为 0 → 100.0），MUST NOT 引入百分比平均等新口径。阈值 SHALL 取 suite 配置 `mutation.score`（`.dev-team/config.json` 既有字段：desktop 60 / src-tauri 60）。门禁结论 SHALL 为逐 suite 判定、全过即 pass（任一 suite `score < threshold` 即 fail）。多 suite 计数归并 SHALL 沿 `merge_mutation_blocks` 既有计数求和公式（桶块当输入，MUST NOT 新增归并公式）。归并 MutationBlock SHALL **只服务载荷展示**（`MutationTestOutcome.score` / `threshold` / `counts`），MUST NOT 落 `summary.json`——summary 已无 `mutation` 位（原回填面 `backfill_summary` 与 `aggregate_mutation` 一并退役）。载荷 score 是**展示口径**（计数求和后按首块阈值换算），MUST NOT 作门禁判据——门禁判据恒为逐 suite `pass` 布尔（`suite_results.iter().all(|(_, block)| block.pass)`），本变更对该判据零改动。

#### Scenario: 公式与分母排除

- **WHEN** 某 suite 突变计数为 killed=80 / survived=10 / timeout=5 / ignored=3 / compileError=2 / runtimeError=0 / total=100
- **THEN** score = (80+5)/(100-3-2-0) = 89.47（两位舍入），与既有 score 公式逐字一致

#### Scenario: 逐 suite 判定全过即 pass

- **WHEN** 一次 MutationTest 覆盖 desktop（阈值 60）与 src-tauri（阈值 60）两 suite，得分 52 / 68
- **THEN** 门禁结论 fail（desktop 未达标），反馈携未达标 suite 的 score / threshold 与报告路径清单

#### Scenario: 归并块只做载荷不落盘

- **WHEN** 一次 MutationTest 覆盖两 suite 且执行完毕，随后审查 `reports/test/summary.json` 与 `MutationTestOutcome`
- **THEN** summary.json 无 `mutation` 键（`backfill_summary` 面不存在）；载荷 `score` / `threshold` / `counts` 仍在且等于归并块的值，逐 suite 明细在 `feedback_text` 与报告树可查

### Requirement: 整体执行与耗时估算

MutationTest 对每个 suite 桶 SHALL 以**单次 spawn 整体执行**该桶的全部突变面，MUST NOT 再按「段预算」拆段顺序执行。理由是可量化的：每次 spawn 有约 210 s 的固定开销（源码树复制 + 首个编译单元冷编），与突变体数无关；实测 25 段形态下该开销占总墙钟 45%，2 段形态下仍有 6%。整体执行 + 中断回读（见「执行中断与部分成果回读」）以更小的总墙钟获得同等的失败爆炸半径。

执行超时 SHALL 按估算耗时折算，MUST NOT 使用固定常数：`超时 = max(SEGMENT_SPAWN_TIMEOUT_MS, 估算耗时 × TIMEOUT_SAFETY_FACTOR)`，其中估算耗时 = 突变体数 × `SEC_PER_MUTANT`、安全倍数取 2。固定值 `SEGMENT_SPAWN_TIMEOUT_MS`（3600 s）降为**下限**并同时充当小规模执行的冷启动余量——小规模下估算低于下限，任何项目跑一小时内不超时，故估算式 MUST NOT 含按仓库校准的固定开销项。

突变体数 SHALL 优先取 `cargo mutants --list` 的精确枚举值（`--workspace --in-diff <本次补丁> --json`，实测 1.5 s、零编译）；不可用时按「文件数 × `EST_MUTANTS_PER_FILE`」兜底。分母口径 MUST 是该桶内文件数，MUST NOT 是「实际产出突变体的文件数」（后者只数有产出的文件，会把密度虚高数倍）。

Stryker 桶的突变数 SHALL 按「文件总行数 × `MUTANTS_PER_LINE`」估算（Stryker 无 `--list` 等价物）；其超时 SHALL 按「单轮测试耗时 × (1 + 突变体数 × `PER_MUTANT_TEST_RATIO`) × 2」折算，单轮测试耗时取同 plan 的 test-execution 报告 `duration_ms`，取不到时退回下限。Stryker **没有编译阶段**，故不存在「每突变体撞满 per-mutant 超时」那种可折算的最坏上界。

Stryker 段 SHALL 以本地 `@stryker-mutator/core` CLI 入口经 `node <entry> run <config>` 直启：入口按 Node 模块解析语义从**测试执行目录**（`tests[].root` / `tests[].cwd` 解析出的目录，依赖所在处）向上逐级查找 `node_modules/@stryker-mutator/core/package.json` 的 `bin` 声明；spawn cwd 与 config 相对基准另取 mutation 执行目录（sandbox 根，见「sandbox 落位与清理时点」），二者 MUST NOT 塌成一个值（对应 CLI `npx --prefix <suite cwd>` 的两层分工）；MUST NOT 经 npx / npm exec（npx 11 对 pnpm sh shim 的裸名解析会把 basedir 定位到 cwd，拼出错误的祖先路径）；缺包 → `Fatal` + 安装引导，零 spawn、零报告。spawn 环境 SHALL 注入 `NODE_PATH` 兜底面：按测试执行目录祖先链收集在盘的 `node_modules` 及其 pnpm 虚拟仓 hoist 目录 `node_modules/.pnpm/node_modules`（深者在前），拼接在既有 `NODE_PATH` 之后——Stryker 测试运行器以 `process.cwd()`（sandbox 根，非依赖安装处）为基准做裸名解析（jest-runner 的 `require.resolve(<testEnvironment>, { paths: [cwd] })` 等），pnpm 隔离布局下项目未直接声明的测试环境包只挂 hoist 目录，不注入即 `MODULE_NOT_FOUND`（`jest-environment-jsdom` 实测）；`NODE_PATH` 只参与常规解析失败后的兜底序，MUST NOT 改变 `node <entry>` 直启形态。jest runner 桶 SHALL 另经 `testRunnerNodeArgs: ["--require", <钉文件>]` 在 test-runner worker 内预载解析钩子：把裸 `jest` 的 `require.resolve` 结果钉到**测试执行目录**解析出的实例（testexec 选择测试实例的同一基准），MUST NOT 改 spawn cwd；钩子 SHALL 同时把测试环境包加载点（父模块 `import-jest-environment*.cjs|js`，Stryker 把配置的 `testEnvironment` 或按 jest 版本归一的默认短名 `jest-environment-jsdom` / `jest-environment-node` 在此以 `require.resolve(name, { paths: [cwd] })` 加载）的裸包名请求改由测试执行目录解析（优先 jest 实例依赖树、次选测试执行目录自身），配置显式写出的包名 / 短名同样经此路径；相对路径、绝对路径请求与其余模块解析 MUST NOT 被重定向。钉文件 SHALL 由桌面生成于 mutation 报告目录（`mutation-stryker-seg-<i>.pin.cjs`，与临时 config 同属过程产物），测试执行目录解析不到 `jest` 时钩子 SHALL 零操作（回退默认解析）。背景：Stryker jest-runner 以 `process.cwd()`（sandbox 根，非配置所在处）解析 jest 实例与测试环境包，而测试配置的 `testEnvironment` 相对配置文件钉定（绝对路径）或依赖测试侧商店——二者分属不同 node_modules 树时 runtime 与 environment 落在两份实体上（两份 `@jest/fake-timers` 使 `jest.setSystemTime` 的 instanceof 判定失效）。

rust 桶 SHALL 以 `--profile mutants` 构建（根 `Cargo.toml` 的 `[profile.mutants]`：`inherits = "test"` + `debug = "none"`——突变体预期「编译通过、测试失败」，符号价值远不及编译速度；cargo 不会因定义 profile 就自动采用，必须显式选中；实测全 workspace 冷编 -25%、target -36%，且测试提速后原先被 per-mutant 超时误伤的长用例回归正常判定）。

每次执行 SHALL 产出原始报告 `mutation-seg-0.json`（原始 Stryker / cargo-mutants 报告全程留存 `reports/test/<plan>/mutation/` 子树，MUST NOT 清理），归并出总块（沿 `aggregate_mutation`）。文件名保留 `seg-0` 前缀而不改为无语义名，是因为既有报告树与归档产物的读取面按该形态定位；单桶恒只有一个文件，`<i>` 恒为 0。

#### Scenario: Stryker 段不经 npx

- **WHEN** js suite 的 mutation 段执行
- **THEN** spawn 为 `node <本地 @stryker-mutator/core 入口> run <config>`；npx / npm exec / package manager shim MUST NOT 出现在执行链；spawn 环境携 `NODE_PATH` 兜底面（安装目录祖先链的 `node_modules` 与 pnpm hoist 目录）

#### Scenario: pnpm 隔离布局的测试环境包可解析

- **WHEN** 测试依赖装于 `tests[].cwd` 目录（如 `jest/`），其 pnpm 虚拟仓 hoist 目录含 `jest-environment-jsdom`，而 sandbox 根（spawn cwd）与该目录不同
- **THEN** Stryker 的测试运行器以 sandbox 根为基准解析 `jest-environment-jsdom` 时经 `NODE_PATH` 兜底命中 hoist 目录；MUST NOT 以 `MODULE_NOT_FOUND` 中断段执行

#### Scenario: jest 实例与钉定测试环境同源

- **WHEN** 测试配置以 `require.resolve` 把 `testEnvironment` 钉在测试侧商店（如 `jest/node_modules`），而 sandbox 根（spawn cwd = LCA）的 `node_modules` 树另有自己的 `jest`
- **THEN** test-runner worker 经 `--require` 钉文件把裸 `jest` 解析钉到测试执行目录那份；runtime 依赖链（`@jest/core` / `jest-runtime` 等）与配置钉定的 environment 落在同一物理商店（`@jest/fake-timers` 单实例）；MUST NOT 因双实例使 `jest.setSystemTime` 的 instanceof 判定失效

#### Scenario: 测试环境包从测试侧商店解析

- **WHEN** 测试配置显式写出 `testEnvironment`（包名或短名，如 `jsdom` / `jest-environment-jsdom-sixteen`），或未写出而由 Stryker 按 jest 版本归一出默认环境包名，sandbox 根（spawn cwd）另有同名环境包
- **THEN** worker 预载的钉文件在环境加载点（`import-jest-environment*.cjs|js`）把裸包名请求改由测试执行目录解析（jest 实例树优先、次选测试执行目录自身），相对路径 / 绝对路径请求原样；解析不到时回退原解析，MUST NOT 升格为 `Fatal`

#### Scenario: 本地 Stryker 缺包显式停给用户

- **WHEN** suite cwd 及祖先 node_modules 均无 `@stryker-mutator/core`
- **THEN** 段返回 `Fatal`（携安装引导文案），零 spawn、零报告；MUST NOT 以 shell 非零退出 / 零报告形式中断

#### Scenario: 单次 spawn 跑完整桶

- **WHEN** 某 suite 桶含 14 个源文件、估算 300 个突变体
- **THEN** 该桶只 spawn 一次 cargo-mutants；`mutation-seg-0.json` 与归并块各一份，无 seg-1 及以后

#### Scenario: 耗时估算只含线性项

- **WHEN** 审查耗时估算式
- **THEN** 估算 = 突变体数 × `SEC_PER_MUTANT`，不含任何按仓库校准的固定开销常数；小规模执行由 `SEGMENT_SPAWN_TIMEOUT_MS` 下限兜住冷启动

#### Scenario: 超时按估算折算

- **WHEN** 突变体数取精确值 739、`SEC_PER_MUTANT` = 10
- **THEN** 生效超时 = 739 × 10 × 2 = 14780 s，MUST NOT 是固定 3600 s

#### Scenario: 突变数取精确枚举

- **WHEN** `cargo mutants --list` 可用
- **THEN** 突变体数取该命令在该桶补丁上的枚举条数，MUST NOT 用密度估算；命令不可用时才回落「文件数 × `EST_MUTANTS_PER_FILE`」

### Requirement: sandbox 落位与清理时点

Stryker 桶 SHALL 为一次执行建一份 sandbox（`tempDirName`），执行结束后统一清理。Stryker 沙箱根（spawn cwd，`mutate` / `configFile` 的相对基准）SHALL 取 mutation 执行目录：`tests[].mutation.cwd` 设置时按**相对 `tests[].root`** 解析并原样覆盖；未设时取 `LCA(suite root, 测试执行目录, config 文件目录)` 并夹回 workspace root——`tests[].root` 与 `tests[].cwd` 不在一条包含链上（兄弟目录）或 jest `rootDir` 在两者之上时，沙箱只有落在共同祖先才不会把 `rootDir` 解析出沙箱。测试执行目录 MUST NOT 直接充当沙箱根；它只服务入口解析、jest 实例钉与 node 版本锚定（见「整体执行与耗时估算」）。rust 桶执行目录保持测试执行目录（`--in-diff` 以执行目录相对匹配补丁），本轮零改动。cargo-mutants 桶 SHALL 以**相对路径** `target` 注入 `CARGO_TARGET_DIR`——相对值按各子进程自己的 cwd 解析，而 `--jobs > 1` 时各 worker 各持一份独立临时副本，故天然各写各的 target；相对值同时覆盖父进程可能全局导出的绝对值。共享同一绝对 target dir 是错误的：rustc 的 `-C metadata` 不含源码路径与内容，各副本会撞同一 fingerprint / 产物名，实测表现为 `Fresh` 复用别的副本的二进制（源码已变却不重编 → 假 caught / 假 missed）与并发链接争用（`LNK1104` → 假 unviable）。

Stryker 临时 config 的 `ignorePatterns` SHALL 恒先注入桌面内置排除项 `["openspec", ".dev-team"]`（变更语料与架构域不属于被测代码树，复制进 sandbox 只增建置成本），其后**原样追加** workspace `mutation.ignore_patterns`：设置时保序追加（MUST NOT trim / 去重 / 改写），未设时仅内置项，显式空数组合法。内置项在前是因为 Stryker 规则按序匹配、后到者优先——workspace 可用否定模式覆盖内置项。Stryker **不读 `.gitignore`**、内置 `ALWAYS_IGNORE` 只含 `node_modules` / `.git` 等——需要剪枝的构建产物目录（如 `src-tauri/target` / `dist`）SHALL 由 workspace 显式配置；未配置时 sandbox 会整份复制这些目录（实测 541,743 文件 / ~119GB）。

突变执行的过程产物清理 SHALL 由各框架自持的清理函数完成，且只在两个时点执行：①**复用门未命中、本轮将真实执行**时，spawn 前清上一轮过程产物；②**完整收束**（非 Fatal / Interrupted / Cancelled，且非中断回读的部分成果）后，立即清本轮过程产物。过程产物面 = Stryker 的 `_stryker-tmp/`、`mutation-stryker-seg-*.conf.json` 与 `mutation-stryker-seg-*.pin.cjs`、cargo-mutants 的 `mutants.out/` / `mutants.out.old/` / `<suite 执行目录>/target/mutants-scratch/`。**复用命中零 spawn SHALL NOT 执行任何清理**：盘上残留原样保留，报告工件复用。清理为 best-effort——删除失败 MUST NOT 阻断执行。Stryker 常驻增量结果文件 `stryker-incremental.json` 属状态文件、**不在清理面**（成功 / 失败 / 中断 / 取消均不删除），也不进失败桶保留产物清单。

报告工件（报告树内 `mutation-seg-*.json`、`mutation.json`、`.patch` 与 live 记录）MUST NOT 被清理；`mutants.out/outcomes.json` 是工具工作目录，其权威副本已转写为 `mutation-seg-0.json`。**失败（Fatal / Interrupted / Cancelled）与中断回读的部分成果 SHALL 保留不清理**，失败面（升格 report / Err）附保留产物路径供复现，保留至该 suite 下一次真实执行开始前；rust 桶失败零保留（无临时面）；保留产物由 workspace `.git/info/exclude` 保证 MUST NOT 进归档提交（见清单封装 Requirement 的 ensure 语义）。

#### Scenario: rust 桶 scratch 落同源盘

- **WHEN** rust 桶 spawn cargo-mutants（系统临时目录可能在另一块盘）
- **THEN** 子进程看到的 `TEMP` / `TMP` / `TMPDIR` 均为 `<suite 执行目录>/target/mutants-scratch`（worker 副本与源码同盘，且该目录不在被复制的源树范围内）；目录不可建时三键不注入，行为回退到系统临时目录

#### Scenario: rust 桶不共享 target dir

- **WHEN** rust 桶以 `--jobs > 1` 执行（父进程环境可能已全局设绝对 `CARGO_TARGET_DIR`）
- **THEN** 子进程看到的是相对 `target`（绝对值被覆盖），按各自副本 cwd 解析为各 worker 各自的 target；不同副本不互相复用编译产物，不出现因产物互串产生的假 caught / 假 missed 或 `LNK1104` 假 unviable

#### Scenario: scratch 副本内 Tauri 版本可解析

- **WHEN** suite 根为 `src-tauri` 且 `tauri.conf.json` 的 `version` 为相对路径（`../package.json`），cargo-mutants 把源码复制到临时目录后构建 `dev-team` 包
- **THEN** 执行经 `TAURI_CONFIG` 注入从源树解析出的字面版本，`tauri_build` 不再因副本缺上级 `package.json` 而 panic；该包的突变体正常进入分母（不因整包 unviable 变成 score 恒 100 假绿）

#### Scenario: workspace 排除面追加在内置项之后

- **WHEN** suite 设 `mutation.ignore_patterns: ["legacy/**"]`
- **THEN** Stryker 临时 config 的 `ignorePatterns` 恰为 `["openspec", ".dev-team", "legacy/**"]`（内置项在前，workspace 值原样、保序追加）

#### Scenario: 未设排除面仅内置项

- **WHEN** suite 未设 `mutation.ignore_patterns`
- **THEN** Stryker 临时 config 的 `ignorePatterns` 恰为 `["openspec", ".dev-team"]`（工作区语料与架构域不复制进 sandbox）

#### Scenario: 沙箱根取共同祖先

- **WHEN** suite `root=app/dbsheet`、`cwd=../../jest`、config 在 `jest/projects/...` 下（root 与 cwd 为兄弟目录）
- **THEN** Stryker spawn cwd = LCA（workspace root），入口从 `jest` 目录向上解析；临时 config 的 `mutate` 相对 LCA 出线、`configFile` 为 `jest/.../jest.config.js`

#### Scenario: mutation.cwd 相对 suite root 覆盖

- **WHEN** suite 设 `mutation.cwd: "../.."`（suite root 为 `app/dbsheet`）
- **THEN** Stryker spawn cwd = suite root 的 `../..`（即 workspace root），MUST NOT 以 workspace root 为基准再解析一次

#### Scenario: 成功清理不触报告工件

- **WHEN** 一次执行完成（含 Fail 结论的完整收束）后执行清理
- **THEN** `_stryker-tmp`、临时 config 与 jest 实例钉文件被清、`mutation-seg-0.json` 与归并报告原样在位

#### Scenario: 失败临时面保留供复现

- **WHEN** 某 Stryker 桶执行中断（非零退出 / 无报告 / 超时）或 Fatal 收束
- **THEN** 该桶 `mutation-stryker-seg-0.conf.json`、`mutation-stryker-seg-0.pin.cjs`（jest 桶）与 `_stryker-tmp/` 在盘不清理，失败面（升格 report / Err）附保留产物路径清单；其余已跑 Stryker 桶照常清理

#### Scenario: 复用命中零清理

- **WHEN** 复用门命中（段报告在位且新鲜、完整、按本次阈值达标），本轮零 spawn
- **THEN** 盘上 `_stryker-tmp/`、临时 config、`mutants.out/`、`mutants.out.old/`、`target/mutants-scratch/` 原样保留，MUST NOT 被清理；段报告与归并报告照常复用

#### Scenario: 完整成功后即时清理

- **WHEN** 某桶本轮真实执行并完整收束（含 score 未达阈值的 Fail 结论），报告工件已落盘
- **THEN** 该框架的过程产物即时清理（Stryker：`_stryker-tmp/` 与临时 config；cargo-mutants：`mutants.out/`、`mutants.out.old/`、`target/mutants-scratch/`）；`mutation-seg-0.json` 与归并报告原样在位

#### Scenario: 部分回读保留证据

- **WHEN** cargo-mutants 超时 / 取消后从增量成果文件回读出部分成果（`recovered = true`）
- **THEN** `mutants.out/` 保留不清理（部分成果报告照常落盘、`partial: true` 不进复用门），保留至该 suite 下一次真实执行开始前

### Requirement: 失败升格交决策（报告指引式信息面）

MutationTest 失败 SHALL 一律升格相位 fail（零 WorkerAgent 会话，不注入修复、不续注会话），两时点同式：突变执行**中断**（执行 error / harness 崩 / 超时）与执行正常跑完但**未达标**（score < threshold）均以固定三步收场——代写一条 fail checklist（经相位收口落账入口）→ 截断本相位余下步（`StepFlow::Upgraded`）→ 回 `phase_next` 进决策分叉；达标 SHALL pass 直接收口（机械 checklist 由相位收口落账、零会话）。升格落账的 `report` SHALL 携完整反馈文本（`feedback_text`，上限 `MAX_REPORT_CHARS = 2000` 字符）：中断时为中断错误摘要 + 已产报告路径清单 + 保留的失败调试产物路径（保留面非空时），未达标时为 score / threshold 结论摘要 + 原始报告路径清单；错误摘要沿用 `ProcessOutput` 双段落口径（错误行组 + 末 50 行；见 desktop-exec-runtime）；evidence SHALL 携诊断摘要（`diagnose_brief` 口径）+ 报告目录。反馈内容 MUST NOT 内联存活突变体清单——决策 agent SHALL 依决策 prompt 的指引自行 `read` 原始 / 归并报告定位（报告指引式取向由决策信息面承继）。失败步 `on_fail` SHALL 为 `OnFail::Escalate`（与 test-execution 两步同），MUST NOT 声明 `FeedbackLoop`；失败条目三会话槽位恒 `None`。`OnFail::Escalate` 的归属守卫 SHALL 保证其只出现在 TestExecution / MutationTest 步上。

落账入口 SHALL 与相位收口共用（`settle_phase(PhaseSettle::Fail(PhaseFail { item, report, evidence, executor_session }))`，见 desktop-change-orchestration「相位入口与收口内化（计划图仅含真实步）」）：`item` = 「突变测试」、`executor_session` = `None`、report / evidence 装配逐字不变；落账产物形状（`PhaseRecord` + 一条 `ChecklistItemRecord`）与既有逐字一致，MUST NOT 依赖任何计划步节点。

#### Scenario: 中断立即升格

- **WHEN** 执行中 harness 崩溃（此前已有桶产出报告）
- **THEN** 立即升格相位 fail（不等其余桶跑完）：零 WorkerAgent 会话、一条 fail PhaseRecord（report 携中断错误摘要 + 已产报告路径清单 + 保留的失败调试产物路径清单（保留面非空时）），回 `phase_next` 进决策分叉

#### Scenario: 未达标升格

- **WHEN** 全部桶跑完且汇总 score 低于 threshold
- **THEN** 升格相位 fail：report 携 score / threshold 结论摘要与原始报告路径清单，MUST NOT 内联存活突变体明细；零会话请求

#### Scenario: 达标零会话收口

- **WHEN** 全部桶跑完且逐 suite 全部达标（或突变面为空跳过）
- **THEN** MutationTest pass，机械 checklist 由相位收口落账（`PhaseRecord` + 三条 `ChecklistItemRecord`），推进下一相位，零 WorkerAgent 会话发起；图上零 `phase_log` 节点

#### Scenario: 两口径并存红线随反馈边退役

- **WHEN** 审阅 test-execution 与 MutationTest 的失败处置表述
- **THEN** 两处均为「升格交决策」单一口径，无「有界内联自足 vs 报告指引式反向并存」红线（两反馈边均已不存在）；如未来重引相位内修复会话，须经用户重新裁决并显式提出 spec 变更

### Requirement: 整体复用与执行中断的部分成果回读

MutationTest SHALL 以**桶级**复用门保证幂等，但只复用**成功结果**：原始报告 `mutation-seg-0.json` 在位、输入（突变面源文件 + 测试文件）mtime 未变、报告为完整执行（非中断回读的部分成果）、且按本次 suite 阈值判定达标（`build_mutation_block(...).pass`）SHALL 复用该桶结果（零 spawn）；任一输入 mtime 变化、上次未达标、报告为部分成果或不可解析 SHALL 使该桶失效重跑。桶级复用门只认成功结果；成功结果的幂等复用 MUST NOT 演变为反复全量跑。整体执行没有中途断点，故复用粒度只能到桶——半成品由下一条的回读承担。

Stryker 桶在真实执行时 SHALL 启用突变体级增量（config `incremental: true`，`incrementalFile` 指向 `reports/test/<plan>/mutation/stryker-incremental.json`——常驻状态文件，非报告工件）：未改动的源码位置与未变测试的旧突变体结果由 Stryker 复用，仅重跑变化部分。上一轮未达标（`Fail`）不阻止突变体级增量复用——桶级复用门的「失败结果不缓存」只管整桶零 spawn 复用，不约束 Stryker 内部的突变体级复用。增量文件 SHALL 在每次真实执行 spawn 前按本轮 `mutate` 范围裁剪：`files` 只保留本轮 `mutate` 命中的文件（范围外旧记录会被 Stryker 收尾循环回流进新报告，污染计数），`testFiles` 原样保留（`killedBy` 映射依赖）；不可解析 / 缺 `files` 对象 → 删除该文件后走全量（Stryker 对损坏文件直接 throw，缺失反而降级全量）；删除失败 → 本轮不传增量项。增量文件 SHALL 由 workspace `.git/info/exclude`（`stryker-incremental.json`）与仓库根 `.gitignore` 排除在归档提交之外。

执行被超时 / 取消 / 崩溃终止时，已判完的突变体 MUST NOT 随结果一并丢弃：cargo-mutants 边跑边往 `mutants.out/` 下的 `caught.txt` / `missed.txt` / `timeout.txt` / `unviable.txt` 追加「一行一突变体」，而 `outcomes.json` 只在正常退出时落盘。故终止时 SHALL 回读这四个增量文件、以行数合成计数面，并把该结果标记为**部分成果**（合成载荷携 `partial: true`；进程输出留痕「中断回读」）——部分成果照常写盘留痕，但 MUST NOT 进入复用门（下一轮重跑）。**四个文件全缺或全空时 MUST NOT 合成零计数载荷**——那是「一件都没判完」，与「全被 caught」语义相反，必须走原中断面。

Stryker 的增量结果文件同样只在正常收束时由 Stryker 写出，故其终止面只有中断一条路径（被中断那轮的进度不入档，下一轮从上次正常收束的增量文件起步）。

#### Scenario: 输入未变且上次达标零 spawn 复用

- **WHEN** 重入同一 change 的 MutationTest、输入文件 mtime 未变、上次报告完整且按阈值达标
- **THEN** 该桶复用既有 `mutation-seg-0.json`（零 spawn），归并块由该报告派生

#### Scenario: 输入变化桶失效

- **WHEN** 上次突变后某源文件或测试文件 mtime 更新
- **THEN** 该桶失效重跑（MUST NOT 复用陈旧报告）

#### Scenario: 上次未达标不复用

- **WHEN** 上一轮段报告完整但 score < threshold（`conclusion = Fail`），重入且输入未变
- **THEN** 该桶不复用，真实重跑（桶级门不认失败结果）；Stryker 桶真实重跑时递增复用未变部分的旧突变体结果

#### Scenario: 未达标后的突变体级增量复用

- **WHEN** 上一轮 Stryker 桶未达标，本轮真实执行且增量文件在位
- **THEN** 源码位置与测试 key 均未变的旧突变体结果被增量复用（含旧 `Survived`），仅变化部分重跑；桶级复用门不因增量复用而跳过本轮执行

#### Scenario: 增量文件按本轮范围裁剪

- **WHEN** 常驻增量文件的 `files` 含本轮 `mutate` 清单之外的文件（上轮编辑集残留）
- **THEN** spawn 前裁剪写回，`files` 只保留本轮 `mutate` 命中的文件（键归一 `./` 与反斜杠）；`testFiles` 原样保留；范围外旧突变体 MUST NOT 出现在本轮报告计数中

#### Scenario: 增量文件损坏自愈

- **WHEN** 常驻增量文件不可解析或缺 `files` 对象
- **THEN** 删除该文件后本轮走全量（Stryker 缺失即降级全量并重建）；删除失败 → 本轮临时 config MUST NOT 含增量项（Stryker 对损坏文件直接 throw）

#### Scenario: 增量文件不在清理面

- **WHEN** Stryker 桶完整收束（含成功 / 未达标）后执行清理
- **THEN** `stryker-incremental.json` 在盘保留，不进失败桶保留产物清单，且由 git 忽略规则排除在归档提交之外

#### Scenario: 部分成果不复用

- **WHEN** 上一轮为中断回读合成的部分成果（`partial: true`），重入且输入未变
- **THEN** 该桶不复用，真实重跑；部分成果只作留痕 / 观查面，MUST NOT 进入复用门

#### Scenario: 超时后回读部分成果

- **WHEN** cargo-mutants 执行撞硬超时被强杀，此时 `caught.txt` 有 2 行、`missed.txt` 有 1 行
- **THEN** 回读合成计数面 `{caught: 2, missed: 1, total_mutants: 3, partial: true}`，本次执行按部分结果照常做归并块与阈值判定（不丢已判成果）；该报告留痕可查，但下一轮复用门拒绝复用（重跑）

#### Scenario: 零成果不伪装为跑完

- **WHEN** 执行在第一个突变体判定前就被终止（四个增量文件全缺或全空）
- **THEN** MUST NOT 合成零计数载荷（那会被 score 公式算成 100 分假绿），一律走原中断面（`Interrupted` / `Cancelled`）

### Requirement: 突变常量参数与 config schema 不扩展

突变执行参数（jobs / per-mutant timeout / 单突变体墙钟速率 / 单文件突变密度 / 超时安全倍数 / 执行超时下限）SHALL 以代码常量观察落地，MUST NOT 进 `suite.mutation` 字段、MUST NOT 扩展 config schema；`suite.mutation` SHALL 维持既有 `{ cwd?, score }` 形态。参数调整需求经常量变更走代码评审，观察期后若需用户可配再另立 schema 变更。

#### Scenario: schema 零扩展

- **WHEN** 审查 `.dev-team/config.json` schema 与 `MutationConfig` 结构
- **THEN** `suite.mutation` 仍为 `{ cwd?, score }`，无 jobs / timeout / 估算速率字段；对应常量在 mutation 执行模块内可考

#### Scenario: 可迁移常数与需校准常数分列

- **WHEN** 审查 mutation 执行模块的估算常数
- **THEN** 需按仓库校准的只有 `SEC_PER_MUTANT`（注释给出重标方法：真实 run 后取 `outcomes.json` 的 `Σ(build + test) / 突变体数`）与兜底用的 `EST_MUTANTS_PER_FILE`；`MUTANTS_PER_LINE` / `PER_MUTANT_TEST_RATIO` 标注为业界通用值，MUST NOT 要求按仓库重标；耗时估算式 MUST NOT 含按仓库校准的固定开销秒数

### Requirement: 执行取消与进程树击杀

突变执行 SHALL 经 `exec::run_shell`（见 desktop-exec-runtime），并在既有 `SegmentFailure` 二分（`Fatal` = 工具不可达 / 配置不支持 / 写盘失败 → runner `Err` 停给用户；`Interrupted` = 执行中断 → `conclusion = Error` 即时反馈）之上保留第三变体 `Cancelled`：

- `SegmentFailure::Cancelled` SHALL 由 `RunOutcome::Cancelled` 映射产生，并沿 `execute → run_suite → execute_suite` 三层贯穿；`Display` 形态与另两变体同型（单串）。
- 取消 SHALL NOT 走 `Fatal`（那会把用户停止呈现为「环境坏了停给用户」）；取消的收敛口径 SHALL 为**执行面归因**（本变更改判，取代既有「中断 + `conclusion = Error`」过渡形态）：runner SHALL 返回 `MutationTestOutcome { fault: Some(RunFault::Stopped), … }`，MUST NOT 以 `conclusion = Error` + 取消文案的升格面收场，MUST NOT 代写 fail checklist——由 walker 以 `Terminal::stopped` 收敛 run `stopped`（见 desktop-change-orchestration「执行面归因 RunFault 与门禁步分派」）。
- **突变面不接 retry**：每次 spawn SHALL 以 `RetryPolicy::none()` 语义执行（突变长跑是产品语义，重试会放大墙钟；幂等已由桶级复用门承担）。瞬态签名命中 MAY 记入诊断文本，MUST NOT 触发重试。
- **执行超时不进 fault**：超时预算 SHALL 按「整体执行与耗时估算」折算（`SEGMENT_SPAWN_TIMEOUT_MS` 为下限），超时臂 SHALL 为 `RunOutcome::TimedOut` + `exec::kill_tree` 整树回收（此前只杀壳，`cargo mutants` 的 rustc 子孙继续写各自的 target 目录——与两检查域同一棵树）；回读不到部分成果时 `TimedOut` 映射 `SegmentFailure::Interrupted`、`conclusion = Error`、`fault = None`；超时文案 SHALL 携**实际生效预算值**（MUST NOT 写死某个秒数）——突变超时属配置问题而非外部环境占用，MUST NOT 与两检查域共用环境错误口径。
- **超时 / 取消时先试回读**：超时或取消臂 SHALL 先按「整体复用与执行中断的部分成果回读」合成部分成果；回读成功则以部分成果正常收束（不产 `Interrupted` / `Cancelled`），回读不到才走原变体。
- 失败桶临时面保留纪律（失败 / 中断的 Stryker 桶临时 config 与 `_stryker-tmp` 不清理、成功照清）SHALL 对取消面同样适用。

#### Scenario: 取消映射为 fault=Stopped

- **WHEN** 对正在执行的 mutation 置位 cancel（用户停止 run），且无部分成果可回读
- **THEN** 执行体返回 `Cancelled`，runner 以 `fault = Some(Stopped)` 正常返回（MUST NOT 返回 `Err`、MUST NOT 产 `conclusion = Error` 的升格面）；walker 把该步节点收敛 `stopped`、run 收敛 `stopped`

#### Scenario: 执行超时进程树消失

- **WHEN** 某桶超过生效预算未退出（rustc 子孙仍在写 target），且无部分成果可回读
- **THEN** 执行体 `kill_tree` 整树回收（Windows 上壳进程与 rustc 子孙的 pid 均不可再观测），以 `Interrupted` 收场、`fault == None`、文案携实际生效预算值

#### Scenario: 突变面零重试

- **WHEN** 执行命令输出中含瞬态签名文本（如 `os error 32`）并退出非零
- **THEN** 该次执行 `attempts == 1`（零重试），`SegmentFailure` 分流按既有面（`Interrupted`）收场；MUST NOT 因签名命中而追加尝试

#### Scenario: 既有分流不变

- **WHEN** 工具不可达 / 临时 config 写盘失败 / 报告缺失等既有失败面被触发
- **THEN** 仍分别映射 `Fatal` / `Interrupted`（文案骨架与呈现口径零变），`Cancelled` 变体不参与既有面

#### Scenario: 取消后临时面保留

- **WHEN** Stryker 桶因取消（`Cancelled`）中断
- **THEN** 该桶临时 config 与 `_stryker-tmp` 按失败面保留（反馈面附路径供复现），成功桶照常清理

#### Scenario: 复用门不受影响

- **WHEN** 取消后重入同一 change 的 MutationTest（输入未变）
- **THEN** 已完成且达标的桶仍走桶级复用门（零 spawn）；未达标 / 部分成果 / 未完成的桶重跑；报告与归并块口径零变

### Requirement: 模块级突变范围展开（测试文件变更）

Stryker 桶（js 族）的测试文件变更 SHALL 按架构模型元素（模块）展开突变面：测试文件先经 `derive_source_file` 反推同目录同名源码，归属 FQN SHALL 优先取**同名源码的归属**（源码在盘且可归属时），无同名源码（或源码不在盘）时取测试文件自身的归属；归属口径为架构模型元素 `path` 的最长前缀归属（`OwnerIndex`；模型元素清单读模型图投影，模型不可读或诊断非空时元素集为空 ⇒ 全部无主）。FQN 存在且不是**根兜底**（顶层元素，FQN 无点，如 `Desktop` / `Backend`）时，SHALL 把该 FQN 拥有的全部源文件（`owner_of == fqn`，最长前缀归属天然不含子元素 `path` 内文件）经与变更文件同一过滤链（excludes 全桶消费 / 可插桩扩展名 allowlist / `.i.*` 过滤 / 测试文件剔除）后并入该测试文件所在桶（各模块文件按各自 `best_bucket_index` 入桶）。阈值 SHALL 为：该 FQN 拥有的源文件总行数 × `MUTANTS_PER_LINE`（复用 Stryker 现有估算口径）> 3000 时 MUST NOT 展开，保持现状（仅同目录同名源码反推入面）；阈值是代码常量，MUST NOT 进 `suite.mutation` / config schema。根兜底 / 无主 / 阈值超限时 SHALL 保持现状：js 仍走同目录同名源码反推（在盘且通过同一过滤才入面），无同名源码则不驱动突变。**源文件变更 MUST NOT 触发模块展开**（只入变更文件本身）；**rust 桶 MUST NOT 受影响**（`--in-diff` 行级保持现状）。模块展开为只读模型 + 读盘（零 spawn、零写盘），落点为归桶时刻（`bucket_suites`）。

#### Scenario: 测试文件变更展开所属模块

- **WHEN** 编辑集含 `src/components/standard/combobox.test.tsx`（同目录 `combobox.tsx` 在盘，`combobox.tsx` 归属 `Desktop.Components.Standard.Combobox`，该元素 `path` 只含 `combobox.tsx`）
- **THEN** 归属取同名源码的 FQN（不取测试文件自身归属 `Desktop`），该模块拥有的全部源文件入 Stryker 桶 mutate 面；测试文件自身不入面

#### Scenario: 无同名源码取测试文件自身归属

- **WHEN** 编辑集含 `use-agent-session.throttle.test.tsx`（同名源码不存在），测试文件自身归属某非根兜底模块且估突变体 ≤ 3000
- **THEN** 按测试文件自身的归属 FQN 展开该模块拥有的源文件入 mutate 面

#### Scenario: 根兜底不展开

- **WHEN** 测试文件归属为顶层元素 `Desktop`（FQN 无点）或模型不可读 / 无模型（全部无主）
- **THEN** 不展开，走现状：同目录同名源码在盘且过同一过滤才入面；无同名源码则不驱动突变（全桶滤空走 `EmptyDiff` skip）

#### Scenario: 阈值超限保持文件级

- **WHEN** 所属模块源文件总行数 × `MUTANTS_PER_LINE`（0.6）> 3000（如 5001 行 → 3000.6）
- **THEN** 不展开，仅同目录同名源码入面（现状文件级）

#### Scenario: 源文件变更不展开

- **WHEN** 编辑集含源文件 `a.ts`（归属某非根兜底模块）
- **THEN** 只入 `a.ts` 本身，该模块其它源文件不入 mutate 面

#### Scenario: 子元素范围不并入

- **WHEN** 某模块拥有的目录下存在子元素 `path` 内的源文件（最长前缀归属为子元素 FQN）
- **THEN** 展开该模块时该文件不入面（只取 `owner_of == fqn` 的源文件）

#### Scenario: 模块文件经同一过滤链

- **WHEN** 模块源文件含 `.i.ts` / 不可插桩扩展名 / 测试文件 / 被 suite excludes 命中的文件
- **THEN** 这些文件不入 mutate 面；其余模块源文件按各自 `best_bucket_index` 入桶

#### Scenario: rust 桶不受影响

- **WHEN** 编辑集含 `crates/core/checks/src/reuse_test.rs` 落 rust 桶
- **THEN** rust 桶仍走 `--in-diff` 行级（测试文件 hunk 自滤 → 0 突变体的现状不变），模块展开不适用

## Module Contract

| 模块 | 定位 | 关键契约（Function / API） |
|------|------|------|
| `crates/core/workflow/src/write/phase_table.rs` | 步声明 | `TEST_EXECUTION_STEPS` 的 MutationTest 步 `on_fail = Some(OnFail::Escalate)` |
| `crates/core/orchestration/src/walker.rs`（`step_mutation_test`） | 门禁步执行体 | 删反馈循环与 `fix_session`；`Escalate` 前置分支（fail / error 均升格）；保留 runner `Err → Terminal` |
| `crates/core/orchestration/src/walker.rs`（`step_mutation_test_upgraded_phase_log`） | 升格落账 | report = `feedback_text`（≤2000）、evidence = `diagnose_brief` + 报告目录、三会话槽位 None |
| `crates/core/orchestration/src/port.rs` | 载荷语义（字段面不变） | `MutationTestOutcome.feedback_text` 消费者由「反馈边修复 prompt」改为「升格 report」 |
| `crates/core/workflow/src/write/phase_table_test.rs` | 声明守卫 | `Escalate` 仅允许出现在 TestExecution / MutationTest 步的断言 |
| `crates/infra/vcs/src/git.rs` | 清单取数与合入排除面 | `ensure_mutation_artifact_exclude(root)`（四 pattern 幂等写 `.git/info/exclude`：`_stryker-tmp/` / `*.conf.json` / `*.pin.cjs` / `stryker-incremental.json`）+ `reset_staged_mutation_artifacts`（索引残留撤出）、`MUTATION_EXCLUDE_PATTERNS` |
| `crates/infra/checks/src/mutation/mod.rs` | 整体执行与失败面 | `enum SegmentFailure { Fatal(String), Interrupted(String), Cancelled(String) }`（`Display` 同型）；`execute(root, change, files, patch, cancel)` / `run_suite(..., cancel)` / `execute_suite(..., cancel)` 贯穿 cancel；`execute_suite` 返回 `(MutationSegReport, bool)`，布尔位标记「中断回读的部分成果」；`Cancelled` → `fault = Some(Stopped)`（不产 `conclusion = Error` 升格面）、`Interrupted` → `conclusion = Error` + `fault = None`、`Fatal` → `Err` |
| `crates/infra/checks/src/mutation/segments.rs` | 耗时估算单点 | `SEC_PER_MUTANT`（需按仓库校准）/ `TIMEOUT_SAFETY_FACTOR`（2.0）/ `EST_MUTANTS_PER_FILE`（兜底密度）；`estimate_duration_sec(mutants) = mutants × SEC_PER_MUTANT`（**不含固定开销项**）、`estimate_mutants(file_count)`、`run_spawn_timeout_ms(mutants)` |
| `crates/infra/checks/src/mutation/mod.rs`（归桶） | mutate 面过滤与路径派生 | `bucket_suites`：`is_file_excluded` 全桶 + `is_stryker_instrumentable` / `is_interface_file`（`.i.*`）/ `is_test_file`（tool-scoped）；测试文件经 `derive_source_file` 反推同目录源码（在盘 + 同一过滤后入面）；`suite_test_cwd` / `suite_mutation_cwd`（LCA 或 `mutation.cwd` 相对 suite root）+ `normalize_lexical` / `common_ancestor`；全桶滤空 → `skip_outcome(MutationSkipReason::EmptyDiff)` |
| `crates/infra/checks/src/mutation/mod.rs`（保留面） | 失败桶临时面保留 | `retain` 只对 `MutationTool::Stryker` 失败桶置位；`retained_artifacts_section(&retained)` 拼入 `feedback_text` / `Err` |
| `crates/infra/checks/src/mutation/cargo_mutants.rs` | 整体执行（rust） | `run_suite(patch_path, exec_dir, mutant_count, cancel) -> (String, bool)` 经 `run_shell`（`CARGO_TARGET_DIR=target` 相对注入 + `TEMP`/`TMP`/`TMPDIR` 重定向到 `target/mutants-scratch` + `--profile mutants` + `--gitignore true` + `TAURI_CONFIG` 版本覆盖、超时按 `segments::run_spawn_timeout_ms`、`RetryPolicy::none()`）；`recover_partial(exec_dir)` 从 `caught.txt`/`missed.txt`/`timeout.txt`/`unviable.txt` 行数合成计数面（全空 → `None`）；`TimedOut` / `Cancelled` / 崩溃臂先试回读，回读不到才映射 `Interrupted` / `Cancelled` |
| `crates/infra/checks/src/mutation/stryker.rs` | 整体执行（js 族） | `run_suite(segment, round_duration_ms, cancel) -> (String, bool)`：`resolve_stryker_entry(entry_cwd)` 从**测试执行目录**向上解析本地 `@stryker-mutator/core` 入口；jest runner 桶另写 `mutation-stryker-seg-<i>.pin.cjs`（`jest_pin_hook_source`：worker `--require` 预载，把裸 `jest` 钉到测试执行目录实例）；命令串 `node "<entry>" run "<config>"` 经 `SystemCommand::script` + `run_shell`（`cwd = suite_cwd`（mutation 沙箱根）、`with_node_version(entry_cwd)`、`env = NODE_PATH`（`node_path_env(entry_cwd)`：安装目录祖先链的 `node_modules` 与 pnpm hoist 目录，拼接既有值）、超时按 `estimate_timeout_ms(突变数, 单轮测试耗时)`、`RetryPolicy::none()`）；`build_config` 的 `ignorePatterns` = 内置 `["openspec", ".dev-team"]` + workspace `mutation.ignore_patterns` 原样追加（未设仅内置项）、jest runner 另携 `testRunnerNodeArgs: ["--require", <钉文件>]`；`build_config` 的 `incremental` 项由 `prepare_incremental_file(segment)` 决定：`stryker-incremental.json` 不存在 / 合法 → `incremental: true` + `incrementalFile`（先按本轮 `mutate` 裁剪 `files` 写回，`trim_incremental_scope`）；损坏 → 删除后启用；删除失败 → 两键俱缺；突变数 = 文件总行数 × `MUTANTS_PER_LINE`（业界通用值）；`PER_MUTANT_TEST_RATIO` = 0.1（业界通用值）；无中断回读路径（布尔位恒 `false`，增量文件只在正常收束时由 Stryker 写出） |
| `crates/core/orchestration/src/port.rs` | 载荷 | `MutationTestOutcome { conclusion, skip, score, threshold, counts, report_paths, feedback_text, fault: Option<RunFault> }`（仍零 Serialize，不出线） |
| `crates/core/orchestration/src/walker.rs`（`step_mutation_test_escalate`） | 升格落账入口改调用 | 改调 `settle_phase(PhaseSettle::Fail(PhaseFail { item: "突变测试", report, evidence, executor_session: None }))`（原 `step_mutation_test_upgraded_phase_log` 退役）；`feedback_text` / 报告路径清单装配逐字不变；三会话槽位 None；随后 `StepFlow::Upgraded` |
| `crates/core/orchestration/src/port.rs` | port 契约 | `MutationRunner::run(&self, root: &str, name: &str, files: &[String], patch: &str, cancel: CancelFlag, on_output_ref: Option<OutputRefSink>) -> BoxToolFuture`（末位与 `StaticCheckRunner` / `TestExecutionRunner` 同形） |
| `crates/infra/checks/src/mutation/mod.rs`（port 实现） | runner 实现 | `impl MutationRunner for ProcessMutation`：透传 `cancel` 与 `on_output_ref` 给 `execute`；`execute` 自持 live 记录生命周期（`begin` → 逐桶 `write_command` → 上抛 → `commit`） |
| `crates/core/orchestration/src/port.rs`（载荷） | 载荷扩字段 | `MutationTestOutcome.exec_id: String`（空串 = 未记录；与 `TestExecutionOutcome.exec_id` 同口径，仍零 `Serialize` 不出线） |
| `crates/core/checks` | 纯层 | 逻辑零改动（`parse_*_seg` / score / 归并 / 阈值判定不变） |
| `crates/core/checks/src/aggregate.rs` | excludes 口径单点 | `is_file_excluded(path, suites)` 由消费面复用（excludes 全桶口径单点） |
| `crates/core/orchestration/src/walker.rs`（`settle_phase`） | 机械 checklist 落账 | mutation 双槽（`test_outcome` + `mutation_outcome`）与 evidence 三态语义逐字保留 |
| `crates/core/checks` / `crates/infra/checks`（**零改动**） | 突变面 | 四桶执行、报告落盘、sandbox 清理、`MutationRunner` 签名逐字不变 |

### Function: `packages/desktop/src-tauri/crates/core/checks/src/aggregate.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `aggregate_mutation` | **删除** | 消费面（子报告携块 → 汇总块）随 `SummaryReport.mutation` 位退役 |
| `build_mutation_block` / `merge_mutation_blocks` | **零改动** | 逐 suite 段块判定与载荷展示归并的唯一实现；score 公式单点不动 |

### Function: `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `backfill_summary` + 其调用点 | **删除** | 二次写盘 summary.json 塞 mutation 块的面退役；summary 无 `mutation` 位 |
| `merge_mutation_blocks(&blocks)` 调用 | 保留 | 仍为 `MutationTestOutcome.score` / `threshold` / `counts` 与 `fail_feedback` 提供归并块（内存态，不落盘） |
| `all_pass`（逐 suite 全过判定） | **零改动** | 门禁判据仍为 `suite_results.iter().all(\|(_, block)\| block.pass)`——归并 score 不参与 |

### 模块增量：测试环节 prompt-only 第一批（test-phase-prompt-only-batch）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| （无代码模块；仅 spec 文本） | `openspec/specs/desktop-mutation-testing/spec.md` | 阈值数字改现行值 desktop 60 / src-tauri 60（与 `.dev-team/config.json` 一致）；逐 suite 判定场景改「一过一不过」的一组数（52 / 68 → desktop 未达标）；`.dev-team/config.json` 零改动 |

### 模块增量：突变范围按模块划分（mutation-scope-by-module）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Infra.ChecksRuntime` | `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs`（`bucket_suites`） | 测试文件分支：`derive_source_file` 反推同名源码 → 同名源码归属优先、测试文件自身归属次之 → 根兜底（顶层 FQN 无点）/ 无主 / 阈值（源文件总行数 × `MUTANTS_PER_LINE` > 3000）判定 → 模块源文件（`owner_of == fqn`）经同一过滤链入桶（各按 `best_bucket_index`）；模型读取经 `archi::dto::graph_view` + `archi::scan::owner::OwnerIndex`（模型不可读 / 诊断非空 ⇒ 元素空 ⇒ 无主 ⇒ 现状）；`Cargo.toml` 加 `archi = { workspace = true }`；`MutationRunner` 端口面与 `lib.i.rs` 契约声明零变化 |
| `Backend.Core.Archi.Dto` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | 无代码改动：`graph_view` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费（新关系 `Backend.Infra.ChecksRuntime → Backend.Core.Archi.Dto`） |
| `Backend.Core.Archi.Scan` | `packages/desktop/src-tauri/crates/core/archi/src/scan/` | 无代码改动：`OwnerIndex` / `Owner` 既有公开面被 `Backend.Infra.ChecksRuntime` 消费（新关系 `Backend.Infra.ChecksRuntime → Backend.Core.Archi.Scan`） |

### Function: `packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `bucket_suites` | **修改** | Stryker 桶测试文件分支：反推同名源码 → 归属 FQN（同名源码优先）→ 根兜底 / 阈值判定 → 模块源文件入桶；模块枚举 = 源文件遍历 + `owner_of == fqn` + 同一过滤链 |
| `derive_source_file` / `is_test_file` / `is_interface_file` / `is_stryker_instrumentable` / `push_inferred_source` | **零改动（复用）** | 反推口径与过滤链原样复用；`push_inferred_source` 仍承担「根兜底 / 无主 / 阈值超限」时的现状路径 |
| `ProcessMutation`（`MutationRunner` 实现） | **零改动** | 端口签名与 `execute` 流程不变（模块展开在 `bucket_suites` 内） |
