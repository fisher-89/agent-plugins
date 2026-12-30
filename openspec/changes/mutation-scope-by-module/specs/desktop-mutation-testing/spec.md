## MODIFIED Requirements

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

## ADDED Requirements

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
