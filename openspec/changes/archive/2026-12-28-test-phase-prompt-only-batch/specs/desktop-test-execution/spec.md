## MODIFIED Requirements

### Requirement: rust suite 单构建（一条命令同产结果与覆盖率）

Test-execution 的 rust 档 SHALL 以**单条命令**执行测试并采集覆盖率：注册表 shell 臂与 cmd 臂模板 SHALL 逐字同串，形如 `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`。结果工件 SHALL 为 nextest 的 **JUnit XML**（`profile.<name>.junit` 产物，`--no-fail-fast` 使红跑产出全量用例集）：runner SHALL 在 spawn 前把运行期配置写进 `{report_dir}/nextest.toml`——专属 profile `wps-desktop-gate`（`inherits = "default"`）、`junit.path` 为报告树内绝对路径、`report-skipped = "ignored"`（缺省 `none` 会把 `#[ignore]` 用例整条丢弃，使 skipped 计数失真）；配置 MUST NOT 落在仓库树，MUST NOT 复用 `profile.default`（避免与仓库自带 `.config/nextest.toml` 互相覆盖）。命令 SHALL 用 `-P`（nextest profile 短旗）而非 `--profile`（后者归 `cargo-llvm-cov` 的构建 profile）；JUnit 无命令行参数（`--junit-path` 不存在），故 MUST 经 `--tool-config-file` 注入。MUST NOT 使用 `--message-format libtest-json`——该格式受 `NEXTEST_EXPERIMENTAL_LIBTEST_JSON=1` 实验开关门禁，本档 MUST NOT 依赖任何 nextest 实验特性。runner MUST NOT 对展开后的命令串做任何拼装改写——rust 档 MUST NOT 残留 `; _X=$?; … ; exit $_X` 形态的退出码搬运、MUST NOT 残留 `&`（cmd 无条件顺序分隔符）链式分隔、MUST NOT 由 runner 侧插入结果重定向（JUnit 由 nextest 直接写文件，stdout 无承载）。suite 退出码 SHALL 直继承该单条命令的退出码（MUST NOT 被链中后段命令洗 0）：`cargo llvm-cov` 失败（测试红 / 覆盖率工件未产出 / 环境文件锁）即 suite 非零退出，经 `execution_error` 定型为 `conclusion=Error`——「覆盖率工件缺失而结论 pass」的假绿路径 MUST NOT 可达。结果工件 SHALL 由 `parse_junit` 单一读取（逐 `<testcase>` 产用例行：`<skipped>` → skipped、`<failure>` 或 `<error>` → failed、两者皆无 → passed；`time` 属性为秒，换算毫秒，skipped 用例不记耗时；名称按 `classname$name` 合成；失败面取 `<failure>` 正文并沿用 libtest 的 panic 定位行跳过口径，无正文形态（进程退出码类）退化为 `type` / `message` 属性），覆盖率工件 SHALL 由同一命令的 `--output-path` 落位，采集范围 SHALL 为 cargo workspace 全成员（`--workspace`）——结果工件与覆盖率工件 SHALL 由同一批用例产出，MUST NOT 出现「门禁判定的覆盖率数字来自与门禁测试集不同的一批用例」。test-execution 的 rust 档 MUST NOT 写 / 清 `target/debug`（llvm-cov 走 `target/llvm-cov-target`），跨相位（static-check 的 `cargo clippy` / `cargo run`）的 target 清理冲突 MUST NOT 由本相位引入。覆盖率口径与阈值 SHALL 与现行工作区配置一致：沿现网形态（不排除 `*_test.rs`）、阈值取 lines 85 / branches 75 / functions 80（`.dev-team/config.json` 两 suite 的现行 `coverage` 值），`--workspace` 带来的分母扩大由真件回归证据承接；口径收紧（排除 `*_test.rs`）MUST NOT 在本变更内发生；本 spec 的阈值数字与 `.dev-team/config.json` MUST NOT 分叉。

#### Scenario: 单条命令两臂同串

- **WHEN** 审查 rust 档注册表条目与 runner 展开结果
- **THEN** shell / cmd 模板逐字同串且为单条 `cargo llvm-cov nextest --workspace --json --output-path "{coverage_file}" --no-fail-fast -P wps-desktop-gate --tool-config-file "wps-desktop:{report_dir}/nextest.toml"`；命令串不含 `cargo test`、不含 ` & `、不含 `; _X=$?`、不含 `--message-format`、不含 `{results_file}`；runner 展开后的命令与模板展开逐字一致（零追加改写）；写出的 `nextest.toml` 含专属 profile、绝对 `junit.path` 与 `report-skipped = "ignored"`

#### Scenario: 退出码直继承不假绿

- **WHEN** `cargo llvm-cov` 因环境文件锁 / 覆盖率工件未产出以非零退出收场，而同批测试用例本身全绿
- **THEN** suite `exit_code` 非零 → summary `problems` 记 `execution_error`（携命令输出尾段）、`conclusion=Error`；MUST NOT 判 `pass`、MUST NOT 静默降级为「覆盖面无数据但通过」

#### Scenario: 覆盖率与结果同批用例产出

- **WHEN** rust 档真件执行完毕（工作区含 `crates/**` 多成员加根包）
- **THEN** `junit.xml` 的用例覆盖全 workspace 成员（子报告 `summary.total` 与 nextest 汇总的 `tests run` 同量级）、`coverage-summary.json` 覆盖文件数 ≥ 200（含 `crates/core` / `crates/infra` / `crates/tools` / `src-tauri/src`），二者由同一次命令产出；子报告 `source_files` 不再局限于根包 25 个文件

#### Scenario: 不触碰 target/debug

- **WHEN** 同一 run 内 static-check 相位与本相位先后执行（前者 `cargo clippy` / `cargo run` 写 `target/debug`）
- **THEN** 本相位对 `target/debug` 零写入零清理（覆盖率构建落 `target/llvm-cov-target`），跨相位 `failed to remove …\target\debug\deps\*.rcgu.o (os error 32)` 冲突形态不可达

#### Scenario: 阈值零调整达标与红跑覆盖缺失

- **WHEN** 真件回归聚合 summary，及测试红跑时 llvm-cov 不产覆盖率工件两种情形
- **THEN** 前者 lines / functions 均达阈值（实测 96.64 % / 90.22 %）、conclusion=pass；后者子报告 `coverage=null`，该 suite 覆盖判定按「采集缺席」判非通过（工件缺席即不可测，见 desktop-checks-domain「覆盖率采集完整性（缺测不假通过）」），结论仍由 `failed>0` / `execution_error` 定型为 fail / error——两情形均不产生假绿

#### Scenario: 阈值数字与工作区配置现行值一致

- **WHEN** 对照本 spec 的 rust 档阈值数字与 `.dev-team/config.json` 的 `tests[].coverage`
- **THEN** 前者为 lines 85 / branches 75 / functions 80，与后者的两 suite 值逐值相等；本 spec 的 rust 档阈值数字只有这一组（无第二组并存）；`.dev-team/config.json` 零 diff


## Module Contract

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| （无代码模块；仅 spec 文本） | `openspec/specs/desktop-test-execution/spec.md` | rust 档阈值数字改现行值 lines 85 / branches 75 / functions 80（与 `.dev-team/config.json` 一致）；判定链、命令模板与 `.dev-team/config.json` 零改动 |
