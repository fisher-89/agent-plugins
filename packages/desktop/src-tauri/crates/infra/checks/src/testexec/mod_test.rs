use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use tempfile::TempDir;

use checks::model::{
    CaseSummary, Conclusion, CoverageBlock, CoverageMeasured, CoverageThresholds, Problem,
    ProblemType, SubReport, SummaryReport, TestCaseResult, TestCaseStatus,
};
use foundation::layout::{change_reports, change_test_reports, ReportSlot};
use orchestration::port::{
    RunFault, TestExecutionConclusion, TestExecutionOutcome, TestExecutionRunner, ToolStepOutput,
};

use super::detect::{to_posix, ResultsFormat, TestPlan};
use super::runner::PlanExecution;
use super::{
    build_sub_report, execute, findings_brief, findings_detail, newest_input_mtime_ms, outcome,
    push_plan_head, suite_thresholds, ProcessTestExecution, TESTEXEC_TOTAL_BUDGET,
};
use checks::parser::CoverageFormat;

/// 设置 shim 环境面（预置工件源 / 目的工件路径 / marker 路径 / 退出码；
/// None 侧摘除键）。dest 用 POSIX 形态（Copy-Item / cp 双侧可读）。
/// 缺省槽位（`ReportSlot::Test`）outcome 装配包装——既有用例零改动。
fn outcome_test(
    root: &Path,
    change: &str,
    summary: &SummaryReport,
    sub_reports: &[SubReport],
    reports_dir: &Path,
    merged_output: &[u8],
) -> ToolStepOutput {
    // 形态适配：记录面可降级（`LiveExec::begin` 失败时 `live == None`），降级臂的
    // 「exec_id 空串」口径由 `outcome` 侧单点承载——断言面天然不变。
    let live = exec::LiveExec::begin(root, change, ReportSlot::Test).ok();
    outcome(
        live.as_ref(),
        summary,
        sub_reports,
        reports_dir,
        merged_output,
    )
}

fn set_shim_env(results_src: &Path, dest: &Path, marker: Option<&Path>, exit: Option<i32>) {
    std::env::set_var("SHIM_RESULTS_SRC", results_src);
    std::env::set_var("SHIM_DEST", dest.to_string_lossy().replace('\\', "/"));
    match marker {
        Some(path) => std::env::set_var("SHIM_MARKER", path),
        None => std::env::remove_var("SHIM_MARKER"),
    }
    match exit {
        Some(code) => std::env::set_var("SHIM_EXIT", code.to_string()),
        None => std::env::remove_var("SHIM_EXIT"),
    }
}

/// 第二产物目的路径注入（多 plan 面：一次执行臂同时喂两枚 plan 的工件锚；
/// 缺省不设即既有单工件事形态）。
fn set_shim_dest_2(dest: &Path) {
    std::env::set_var("SHIM_DEST_2", dest.to_string_lossy().replace('\\', "/"));
}

/// 第三产物目的路径注入（三 plan 面的第三枚工件锚；与 [`set_shim_dest_2`] 同式）。
fn set_shim_dest_3(dest: &Path) {
    std::env::set_var("SHIM_DEST_3", dest.to_string_lossy().replace('\\', "/"));
}

/// 摘除全部 shim 环境键（窗口收口——不污染并行用例）。
fn clear_shim_env() {
    std::env::remove_var("SHIM_RESULTS_SRC");
    std::env::remove_var("SHIM_DEST");
    std::env::remove_var("SHIM_DEST_2");
    std::env::remove_var("SHIM_DEST_3");
    std::env::remove_var("SHIM_MARKER");
    std::env::remove_var("SHIM_EXIT");
    std::env::remove_var("SHIM_SPIN_AFTER");
    std::env::remove_var("SHIM_PIDFILE");
    std::env::remove_var("SHIM_LOCK");
    std::env::remove_var("SHIM_LOCK_FIRST");
    std::env::remove_var("SHIM_LOCK_COUNT");
    std::env::remove_var("SHIM_SLEEP_MS");
    std::env::remove_var("SHIM_SLEEP_AFTER");
    std::env::remove_var("SHIM_SLEEP_AFTER_MS");
    std::env::remove_var("NPX_SLEEP_MS");
}

/// node-test spec 绿跑样本（五用例 4 pass 1 skipped + "All files" 覆盖汇总行；
/// node-test 档结果与覆盖工件同文件。覆盖表格行以管道起手——实测块提取按
/// `|` 切列后取第 2 列为 lines）。
const SPEC_OUTPUT: &str = "▶ math\n\
✔ adds numbers (1.2ms)\n\
✔ handles unicode 名称 (0.5ms)\n\
﹣ skips todo case (0.1ms)\n\
▶ nested\n\
✔ works nested (0.3ms)\n\
✔ math (2ms)\n\
✔ nested (1ms)\n\
✔ top level case (0.2ms)\n\
ℹ tests 5\n\
ℹ pass 4\n\
ℹ fail 0\n\
ℹ skipped 1\n\
| file | line % | branch % | funcs % |\n\
| All files | 82.5 | 74.1 | 90.3 | 12 |\n";

/// node-test 绿跑样本**无覆盖汇总行**（覆盖工件缺席形态：结果文本在位但不含
/// `All files` 覆盖表格行 → 采集面 `None`）。
const SPEC_OUTPUT_NO_COVERAGE: &str = "▶ math\n\
✔ adds numbers (1.2ms)\n\
✔ handles unicode 名称 (0.5ms)\n\
﹣ skips todo case (0.1ms)\n\
▶ nested\n\
✔ works nested (0.3ms)\n\
✔ math (2ms)\n\
✔ nested (1ms)\n\
✔ top level case (0.2ms)\n\
ℹ tests 5\n\
ℹ pass 4\n\
ℹ fail 0\n\
ℹ skipped 1\n";

const CHANGE: &str = "demo-change";

// ---------------------------------------------------------------------------
// 装置：全链 workspace fixture + 命令 shim
// ---------------------------------------------------------------------------

struct ChainWs {
    tmp: TempDir,
}

impl ChainWs {
    fn new(tag: &str) -> Self {
        let tmp = tempfile::Builder::new()
            .prefix(&format!("checks-runtime-chain-test-{tag}-"))
            .tempdir()
            .expect("创建临时 workspace 失败");
        let root = tmp.path();

        // config：node-test suite，root app，阈值 60/70/75（实测 82.5 达阈）；
        // includes 缺省吃注册表 default_glob 花括号形态
        // （`**/*.test.{mjs,js,cjs}`）——全链经 checks::globmatch 展开对齐
        // CLI picomatch 方言
        let config_dir = root.join(".dev-team");
        fs::create_dir_all(&config_dir).expect("创建 .dev-team 目录");
        fs::write(
            config_dir.join("config.json"),
            r#"{ "tests": [ { "root": "app", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } } ] }"#,
        )
        .expect("写 config 失败");

        // 输入文件（复用门扫描面；{files} 占位符展开命中面）
        fs::create_dir_all(root.join("app").join("src")).expect("创建 suite src");
        fs::write(
            root.join("app").join("src").join("add.test.mjs"),
            "test body",
        )
        .expect("写输入文件");

        // 平台 shim：node.cmd（Windows）与 node 脚本（Unix）——参数无关设计：
        // 目的路径经 SHIM_DEST 环境变量注入（Rust 经 cmd /C 转引的 \" 序列会
        // 扰动带引号的命令行参数——env 面零转义风险）；首参 `--version`（
        // detect 版本探测臂）不拷贝不记 marker 恒退出 0；执行臂拷贝预置工件、
        // 追加执行 marker、按 SHIM_EXIT 退出。
        //
        // **`--version` 臂在 .cmd 层短接**（MUST NOT 落到 PowerShell）：该臂由
        // `detect_plans` 逐 suite 各 spawn 一次，而跨 plan 总预算的起点在 detect
        // **之前**（生产口径如此），故探测耗时直接吃掉预算余量。PowerShell 单次
        // 冷启在高负载下实测 0.7–2.5 s（cmd 批处理仅数十毫秒），足以让 1 s 级
        // 预算测试在门禁并发下「首个 plan 边界即判超预算」——零 spawn 却断言
        // 首个 plan 已跑，即 flake 的根因。
        #[cfg(target_os = "windows")]
        {
            fs::write(
                root.join("app").join("node.cmd"),
                "@echo off\r\n\
                 if \"%~1\"==\"--version\" exit /b 0\r\n\
                 powershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0node-shim.ps1\" %*\r\n\
                 exit /b %errorlevel%\r\n",
            )
            .expect("写 node.cmd 失败");
            fs::write(
                root.join("app").join("node-shim.ps1"),
                "if ($args.Count -gt 0 -and $args[0] -eq '--version') { exit 0 }\n\
                 if ($env:SHIM_SLEEP_MS) { Start-Sleep -Milliseconds ([int]$env:SHIM_SLEEP_MS) }\n\
                 if ($env:SHIM_LOCK_FIRST) {\n  $locked = 0\n  if ($env:SHIM_LOCK_COUNT -and (Test-Path $env:SHIM_LOCK_COUNT)) { $locked = @(Get-Content $env:SHIM_LOCK_COUNT).Count }\n  if ($locked -lt [int]$env:SHIM_LOCK_FIRST) {\n    if ($env:SHIM_LOCK_COUNT) { Add-Content -Force -Path $env:SHIM_LOCK_COUNT -Value 'locked' }\n    Write-Output $env:SHIM_LOCK\n    exit 1\n  }\n}\n                 if ($env:SHIM_SPIN_AFTER) {\n\
                   $seen = 0\n\
                   if ($env:SHIM_MARKER -and (Test-Path $env:SHIM_MARKER)) { $seen = @(Get-Content $env:SHIM_MARKER).Count }\n\
                   if ($seen -ge [int]$env:SHIM_SPIN_AFTER) {\n\
                     if ($env:SHIM_PIDFILE) { Set-Content -Path $env:SHIM_PIDFILE -Value $PID -NoNewline -Encoding ascii }\n\
                     while ($true) { Start-Sleep -Milliseconds 100 }\n\
                   }\n\
                 }\n\
                 if ($env:SHIM_SLEEP_AFTER) {\n\
                   $after_seen = 0\n\
                   if ($env:SHIM_MARKER -and (Test-Path $env:SHIM_MARKER)) { $after_seen = @(Get-Content $env:SHIM_MARKER).Count }\n\
                   if ($after_seen -ge [int]$env:SHIM_SLEEP_AFTER) { if ($env:SHIM_SLEEP_AFTER_MS) { Start-Sleep -Milliseconds ([int]$env:SHIM_SLEEP_AFTER_MS) } }\n\
                 }\n\
                 if ($env:SHIM_RESULTS_SRC -and $env:SHIM_DEST) { Copy-Item -Force $env:SHIM_RESULTS_SRC $env:SHIM_DEST }\n\
                 if ($env:SHIM_RESULTS_SRC -and $env:SHIM_DEST_2) { Copy-Item -Force $env:SHIM_RESULTS_SRC $env:SHIM_DEST_2 }\n\
                 if ($env:SHIM_RESULTS_SRC -and $env:SHIM_DEST_3) { Copy-Item -Force $env:SHIM_RESULTS_SRC $env:SHIM_DEST_3 }\n\
                 if ($env:SHIM_DEST -and $env:SHIM_MARKER) { Add-Content -Force -Path $env:SHIM_MARKER -Value 'ran' }\n\
                 Write-Output 'shim-stdout-marker'\n\
                 if ($env:SHIM_LOCK) { Write-Output $env:SHIM_LOCK }\n\
                 if ($env:SHIM_EXIT) { exit ([int]$env:SHIM_EXIT) }\n\
                 exit 0\n",
            )
            .expect("写 node-shim.ps1 失败");
            // Windows 壳为 Git Bash：PATH 前置 suite cwd 后裸名 `node` 须命中
            // 无扩展名 shim（bash 不认 PATHEXT）；`--version` 在 sh 层短接
            // （MUST NOT 落到 PowerShell 冷启），其余委派 ps1 承接逻辑
            let ps1 = root.join("app").join("node-shim.ps1");
            fs::write(
                root.join("app").join("node"),
                format!(
                    "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then exit 0; fi\nexec powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" \"$@\"\n",
                    ps1.display()
                ),
            )
            .expect("写 node shim 失败");
        }
        #[cfg(not(target_os = "windows"))]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = root.join("app").join("node");
            fs::write(
                &script,
                "#!/bin/sh\n\
                 if [ \"$1\" = \"--version\" ]; then exit 0; fi\n\
                 if [ -n \"$SHIM_SLEEP_MS\" ]; then sleep $((SHIM_SLEEP_MS / 1000)); fi\n\
                 if [ -n \"$SHIM_LOCK_FIRST\" ]; then\n  locked=0\n  if [ -n \"$SHIM_LOCK_COUNT\" ] && [ -f \"$SHIM_LOCK_COUNT\" ]; then locked=$(wc -l < \"$SHIM_LOCK_COUNT\"); fi\n  if [ \"$locked\" -lt \"$SHIM_LOCK_FIRST\" ]; then\n    if [ -n \"$SHIM_LOCK_COUNT\" ]; then echo locked >> \"$SHIM_LOCK_COUNT\"; fi\n    echo \"$SHIM_LOCK\"\n    exit 1\n  fi\nfi\n                 if [ -n \"$SHIM_SPIN_AFTER\" ]; then\n\
                   seen=0\n\
                   if [ -n \"$SHIM_MARKER\" ] && [ -f \"$SHIM_MARKER\" ]; then seen=$(wc -l < \"$SHIM_MARKER\"); fi\n\
                   if [ \"$seen\" -ge \"$SHIM_SPIN_AFTER\" ]; then\n\
                     if [ -n \"$SHIM_PIDFILE\" ]; then printf '%s' \"$$\" > \"$SHIM_PIDFILE\"; fi\n\
                     while :; do sleep 0.1; done\n\
                   fi\n\
                 fi\n\
                 if [ -n \"$SHIM_SLEEP_AFTER\" ]; then\n\
                   after_seen=0\n\
                   if [ -n \"$SHIM_MARKER\" ] && [ -f \"$SHIM_MARKER\" ]; then after_seen=$(wc -l < \"$SHIM_MARKER\"); fi\n\
                   if [ \"$after_seen\" -ge \"$SHIM_SLEEP_AFTER\" ]; then sleep $(( ${SHIM_SLEEP_AFTER_MS:-0} / 1000 )); fi\n\
                 fi\n\
                 if [ -n \"$SHIM_RESULTS_SRC\" ] && [ -n \"$SHIM_DEST\" ]; then cp \"$SHIM_RESULTS_SRC\" \"$SHIM_DEST\"; fi\n\
                 if [ -n \"$SHIM_RESULTS_SRC\" ] && [ -n \"$SHIM_DEST_2\" ]; then cp \"$SHIM_RESULTS_SRC\" \"$SHIM_DEST_2\"; fi\n\
                 if [ -n \"$SHIM_RESULTS_SRC\" ] && [ -n \"$SHIM_DEST_3\" ]; then cp \"$SHIM_RESULTS_SRC\" \"$SHIM_DEST_3\"; fi\n\
                 if [ -n \"$SHIM_DEST\" ] && [ -n \"$SHIM_MARKER\" ]; then echo ran >> \"$SHIM_MARKER\"; fi\n\
                 echo shim-stdout-marker\n\
                 if [ -n \"$SHIM_LOCK\" ]; then echo \"$SHIM_LOCK\"; fi\n\
                 exit \"${SHIM_EXIT:-0}\"\n",
            )
            .expect("写 node shim 失败");
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("补执行位");
        }

        // change 目录（报告树推导锚）
        fs::create_dir_all(root.join("openspec").join("changes").join(CHANGE))
            .expect("创建 change 目录");

        Self { tmp }
    }

    fn root(&self) -> &Path {
        self.tmp.path()
    }

    fn root_str(&self) -> String {
        self.tmp.path().to_string_lossy().into_owned()
    }

    fn reports_dir(&self) -> PathBuf {
        change_test_reports(self.root(), CHANGE)
    }

    /// 槽位版报告树（baseline 分树断言面——check-before-flow-start）。
    fn reports_dir_slot(&self, slot: ReportSlot) -> PathBuf {
        change_reports(self.root(), CHANGE, slot)
    }

    /// 双 plan 变体（两个 node-test suite：app / app2——多 plan 中途取消面）：
    /// 覆写 config 并补第二 suite 输入文件（同一 `node` shim 经 PATH 解析，
    /// 执行臂计数经 SHIM_MARKER 行数区分 plan 序）。
    fn two_plan(self) -> Self {
        fs::write(
            self.root().join(".dev-team").join("config.json"),
            r#"{ "tests": [
  { "root": "app", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } },
  { "root": "app2", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } }
] }"#,
        )
        .expect("覆写双 plan config");
        fs::create_dir_all(self.root().join("app2").join("src")).expect("创建第二 suite src");
        fs::write(
            self.root().join("app2").join("src").join("b.test.mjs"),
            "test body",
        )
        .expect("写第二 suite 输入文件");
        self
    }

    /// 三 plan 变体（三个 node-test suite：app / app2 / app3——「`.cmd` 段数 ==
    /// plan 数」的 1 / 3 参数化边界面；与 [`Self::two_plan`] 同装配，仅第三 suite
    /// 工件事的注入面由用例自行补齐）。
    fn three_plan(self) -> Self {
        fs::write(
            self.root().join(".dev-team").join("config.json"),
            r#"{ "tests": [
  { "root": "app", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } },
  { "root": "app2", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } },
  { "root": "app3", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } }
] }"#,
        )
        .expect("覆写三 plan config");
        for (suite, file) in [("app2", "b.test.mjs"), ("app3", "c.test.mjs")] {
            let src = self.root().join(suite).join("src");
            fs::create_dir_all(&src).expect("创建 suite src");
            fs::write(src.join(file), "test body").expect("写 suite 输入文件");
        }
        self
    }

    /// 三 suite 的结果工件目的路径（第二 / 第三 plan 的工件锚注入面）。
    fn results_dest_of(&self, plan_id: &str) -> PathBuf {
        self.reports_dir().join(plan_id).join("results.txt")
    }

    /// 三 plan 混合变体（node-test 绿 / jest 环境错误 / node-test 绿——「`Environment`
    /// 之后继续跑完余下 plan」与「`sub_reports` 内部装配不泄漏到 outcome」的观测
    /// 装置）：覆写三 suite config、补第二 / 第三 suite 输入文件（各框架
    /// default_glob 可命中），并在 PATH 前置目录内落一枚恒锁 `npx` shim（jest 档
    /// 命令专用：执行臂逐次记账 → 输出锁文本 → 非零退出，瞬态签名命中后 5 次
    /// 耗尽转 `Environment`；版本探测臂不计账直接非零）。
    ///
    /// `jest_first == true` 把 jest 档换到 plan 序首位（node-test 绿 ×2 殿后）：
    /// 跨 plan 总预算的越界判据因此只由 jest 档的注入睡眠决定，MUST NOT 依赖
    /// detect / 前序 plan 的真实耗时（后者的 PowerShell 冷启在门禁并发下可涨到
    /// 数秒，足以让预算在故障 plan 之前就触发）。
    ///
    /// 执行臂支持 `NPX_SLEEP_MS` 睡眠键：jest 档耗时是「预算是否在后续 plan 边界
    /// 才触发」的唯一可控量，靠 PowerShell 冷启的真耗时不可控（空闲与高负载可差
    /// 5 倍以上），故由消费用例显式注入。
    fn three_plan_mixed(self, jest_first: bool) -> Self {
        let (first, second, third) = if jest_first {
            ("jest", "node-test", "node-test")
        } else {
            ("node-test", "jest", "node-test")
        };
        fs::write(
            self.root().join(".dev-team").join("config.json"),
            format!(
                r#"{{ "tests": [
  {{ "root": "app", "framework": "{first}", "coverage": {{ "lines": 60, "branches": 70, "functions": 75 }} }},
  {{ "root": "app2", "framework": "{second}", "coverage": {{ "lines": 60, "branches": 70, "functions": 75 }} }},
  {{ "root": "app3", "framework": "{third}", "coverage": {{ "lines": 60, "branches": 70, "functions": 75 }} }}
] }}"#
            ),
        )
        .expect("覆写三 plan config");
        if jest_first {
            // jest default_glob 不含 `.mjs`（base fixture 的 add.test.mjs 不命中）
            fs::write(
                self.root().join("app").join("src").join("jest.test.js"),
                "test body",
            )
            .expect("写首 suite jest 输入文件");
        }
        fs::create_dir_all(self.root().join("app2").join("src")).expect("创建第二 suite src");
        fs::write(
            self.root().join("app2").join("src").join("b.test.js"),
            "test body",
        )
        .expect("写第二 suite 输入文件");
        fs::create_dir_all(self.root().join("app3").join("src")).expect("创建第三 suite src");
        fs::write(
            self.root().join("app3").join("src").join("c.test.mjs"),
            "test body",
        )
        .expect("写第三 suite 输入文件");

        let attempt_log = self.npx_attempt_log();
        #[cfg(target_os = "windows")]
        {
            fs::write(
                self.root().join("app").join("npx.cmd"),
                // `--version` 臂与 node.cmd 同理在 .cmd 层短接（MUST NOT 落到
                // PowerShell）：jest 档版本探测为 `npx jest --version`（旗不在首位，
                // 故逐参扫描；`shift` 连 `%0` 一并轮转，脚本目录须先落到变量）；
                // 探测耗时为跨 plan 总预算（起点在 detect 之前）的直接扣除项，
                // PowerShell 冷启在高负载下的数秒成本足以让预算在首个 plan 之前触发
                "@echo off\r\n\
                 set \"shim_dir=%~dp0\"\r\n\
                 :args\r\n\
                 if \"%~1\"==\"\" goto body\r\n\
                 if \"%~1\"==\"--version\" exit /b 1\r\n\
                 shift\r\n\
                 goto args\r\n\
                 :body\r\n\
                 powershell -NoProfile -ExecutionPolicy Bypass -File \"%shim_dir%npx-shim.ps1\" %*\r\n\
                 exit /b %errorlevel%\r\n",
            )
            .expect("写 npx.cmd 失败");
            fs::write(
                self.root().join("app").join("npx-shim.ps1"),
                format!(
                    "if ($args -contains '--version') {{ exit 1 }}\n\
                     if ($env:NPX_SLEEP_MS) {{ Start-Sleep -Milliseconds ([int]$env:NPX_SLEEP_MS) }}\n\
                     Add-Content -Force -Path '{}' -Value 'attempt'\n\
                     Write-Output 'error: failed to rename archive file: /t/liba.rlib: os error 32'\n\
                     exit 1\n",
                    attempt_log.display()
                ),
            )
            .expect("写 npx-shim.ps1 失败");
            // Windows 壳为 Git Bash：裸名 `npx` 走无扩展名 shim；`--version`
            // 逐参扫描短接（探测预算扣除项，MUST NOT 落到 PowerShell 冷启）
            let ps1 = self.root().join("app").join("npx-shim.ps1");
            fs::write(
                self.root().join("app").join("npx"),
                format!(
                    "#!/bin/sh\nfor a in \"$@\"; do [ \"$a\" = \"--version\" ] && exit 1; done\nexec powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" \"$@\"\n",
                    ps1.display()
                ),
            )
            .expect("写 npx shim 失败");
        }
        #[cfg(not(target_os = "windows"))]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = self.root().join("app").join("npx");
            fs::write(
                &script,
                format!(
                    "#!/bin/sh\n\
                     for a in \"$@\"; do [ \"$a\" = \"--version\" ] && exit 1; done\n\
                     if [ -n \"$NPX_SLEEP_MS\" ]; then sleep $((NPX_SLEEP_MS / 1000)); fi\n\
                     echo attempt >> '{}'\n\
                     echo 'error: failed to rename archive file: /t/liba.rlib: os error 32'\n\
                     exit 1\n",
                    attempt_log.display()
                ),
            )
            .expect("写 npx shim 失败");
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("补执行位");
        }
        self
    }

    /// jest 档执行臂记账文件（三 plan 混合面的 spawn 次数观测面）。
    fn npx_attempt_log(&self) -> PathBuf {
        self.root().join("npx-attempt.log")
    }

    /// 第三 suite（app3）的结果工件目的路径（一次执行臂双投面）。
    fn results_dest_third(&self) -> PathBuf {
        self.reports_dir()
            .join("app3_node-test")
            .join("results.txt")
    }

    /// PATH 前置 suite cwd（裸名 `node` 解析到 shim；须在 path_window 窗口内
    /// 调用——窗口收口恢复原 PATH）。多 plan / 取消面用例在 spawn 任务前置用。
    fn prepend_path(&self) {
        std::env::set_var(
            "PATH",
            std::env::join_paths(std::iter::once(self.root().join("app")).chain(
                std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
            ))
            .expect("join PATH"),
        );
    }

    /// 显式取消信号版执行（取消面用例的注入点；PATH 前置同 [`Self::run`]）。
    async fn run_with(
        &self,
        cancel: foundation::cancel::CancelFlag,
    ) -> Result<ToolStepOutput, String> {
        self.prepend_path();
        ProcessTestExecution::new()
            .run(&self.root_str(), CHANGE, ReportSlot::Test, cancel, None)
            .await
    }

    /// 槽位参数版执行（PATH 前置窗口 + 指定槽位 spawn——baseline 树断言面）。
    async fn run_slot(&self, slot: ReportSlot) -> Result<ToolStepOutput, String> {
        self.prepend_path();
        ProcessTestExecution::new()
            .run(
                &self.root_str(),
                CHANGE,
                slot,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    }

    /// 执行臂的结果工件目的路径（planId 子目录 results.txt——SHIM_DEST 注入面）。
    fn results_dest(&self) -> PathBuf {
        self.reports_dir().join("app_node-test").join("results.txt")
    }

    /// 槽位版结果工件目的路径（runner 按槽位树读工件——SHIM_DEST 须同锚）。
    fn results_dest_slot(&self, slot: ReportSlot) -> PathBuf {
        self.reports_dir_slot(slot)
            .join("app_node-test")
            .join("results.txt")
    }

    fn marker_count(&self) -> usize {
        let marker = self.root().join("shim-marker.log");
        fs::read_to_string(marker)
            .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
            .unwrap_or(0)
    }

    fn summary_timestamp(&self) -> Option<String> {
        let text = fs::read_to_string(self.reports_dir().join("summary.json")).ok()?;
        checks::parse_summary_report(&text)
            .ok()
            .map(|summary| summary.timestamp)
    }

    /// PATH 窗口前置 suite cwd（裸名 `node` 解析到 shim）。全平台经 PATH 解析
    /// ——不依赖 cmd 的 cwd 搜索（NoDefaultCurrentDirectoryInExePath 环境下
    /// cmd 不搜 cwd）。须在 path_window 窗口内调用（窗口收口恢复原 PATH）。
    async fn run(&self) -> Result<ToolStepOutput, String> {
        self.prepend_path();
        ProcessTestExecution::new()
            .run(
                &self.root_str(),
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    }
}

/// PATH / SHIM_* 环境窗口（进程全局变量边界串行化——持 crate 级
/// TEST_ENV_LOCK，与一切触 spawn / PATH 的用例互斥）。
fn path_window() -> PathWindowGuard {
    PathWindowGuard::enter()
}

struct PathWindowGuard {
    original_path: Option<std::ffi::OsString>,
    _shim_env: MutexGuard<'static, ()>,
}

impl PathWindowGuard {
    fn enter() -> Self {
        let shim_env = crate::lock_test_env();
        Self {
            original_path: std::env::var_os("PATH"),
            _shim_env: shim_env,
        }
    }
}

impl Drop for PathWindowGuard {
    fn drop(&mut self) {
        match &self.original_path {
            Some(value) => std::env::set_var("PATH", value),
            None => std::env::remove_var("PATH"),
        }
        clear_shim_env();
    }
}

// ---------------------------------------------------------------------------
// 绿跑全链（AC-5）
// ---------------------------------------------------------------------------

/// 正向：绿跑全链组合——tempdir workspace + 真实 config tests[]（node-test
/// suite）+ 真实命令 shim（拷贝预置 spec 工件到占位路径、退出 0）→
/// ToolStepOutput::TestExecution conclusion=pass、四计数正确、summary.json 与
/// planId/report.json 落 change_test_reports 推导目录；逐 suite 覆盖判定经子报告
/// `coverage.pass` 观测（summary 面无 coverage / mutation 两键，AC-2 / AC-5）。
/// 生产调用方 `ProcessTestExecution::run` 以 `TESTEXEC_TOTAL_BUDGET` 全预算执行
/// （预算内零行为变化——本用例即该档的全链锚）。
#[tokio::test]
async fn 绿跑全链_pass结论_四计数与报告落盘() {
    let ws = ChainWs::new("green-chain");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("绿跑全链应 Ok");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Pass,
        "绿跑 → pass"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (5, 4, 0, 1),
        "四计数自 spec 文本解析（node-test 档计数面）"
    );
    assert_eq!(
        outcome.findings_brief, "全部测试通过且覆盖率达阈值",
        "全绿诊断单条正向"
    );
    assert_eq!(
        outcome.report_dir,
        to_posix(&ws.reports_dir()),
        "载荷 report_dir = layout 推导目录 POSIX 形态"
    );

    // 报告落盘：summary.json + planId/report.json（plan id = derive_plan_id）
    let reports_dir = ws.reports_dir();
    assert!(
        reports_dir.join("summary.json").is_file(),
        "summary.json 落 change 报告目录"
    );
    let report_path = reports_dir.join("app_node-test").join("report.json");
    assert!(report_path.is_file(), "planId 子目录 report.json 落盘");

    let summary: SummaryReport = checks::parse_summary_report(
        &fs::read_to_string(reports_dir.join("summary.json")).expect("读回"),
    )
    .expect("summary.json 应可解析");
    assert_eq!(summary.conclusion, Conclusion::Pass);
    assert_eq!(
        (
            summary.total,
            summary.passed,
            summary.failed,
            summary.skipped
        ),
        (5, 4, 0, 1)
    );
    assert_eq!(summary.plans.len(), 1);
    assert_eq!(
        summary.plans[0].id, "app_node-test",
        "plan id 沿 derive_plan_id 命名映射"
    );

    let sub = checks::parse_sub_report(&fs::read_to_string(&report_path).expect("读回"))
        .expect("report.json 应可解析");
    assert_eq!(sub.framework, "node-test");
    assert_eq!(sub.root, "app");
    assert_eq!(
        (
            sub.summary.total,
            sub.summary.passed,
            sub.summary.failed,
            sub.summary.skipped
        ),
        (5, 4, 0, 1)
    );
    assert_eq!(sub.exit_code, 0);

    // 覆盖面真值源改指子报告（summary 面不再产覆盖块）：实测三维达标 → 逐
    // suite 判定 pass
    let coverage = sub.coverage.as_ref().expect("子报告覆盖块在场");
    assert!(
        coverage.pass,
        "82.5 ≥ 60 / 74.1 ≥ 70 / 90.3 ≥ 75 达阈（逐 suite 唯一判定点）"
    );
    assert_eq!(coverage.measured.lines, Some(82.5));
    assert!(
        summary.problems.is_empty(),
        "全绿零归因: {:?}",
        summary.problems
    );

    // summary 瘦身面（AC-2）：线格式无 coverage / mutation 两键
    let summary_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(reports_dir.join("summary.json")).expect("读回"))
            .expect("summary.json 线格式可解析");
    let summary_object = summary_value.as_object().expect("顶层对象");
    assert!(
        !summary_object.contains_key("coverage"),
        "summary 面零 coverage 键"
    );
    assert!(
        !summary_object.contains_key("mutation"),
        "summary 面零 mutation 键"
    );

    // 输出记录单点（AC-7）：record 内容 = 脚本真实输出合并流（stdout 标记在场），
    // 非 summary JSON 重序列化；单一 `.log` 落 report_dir 同锚
    assert!(!outcome.exec_id.is_empty(), "门禁产出恒回填 exec_id");
    let recorded = exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id)
        .expect("门禁引用可回查脚本输出");
    let text = String::from_utf8_lossy(&recorded);
    assert!(
        text.contains("shim-stdout-marker"),
        "record 内容为脚本真实输出（stdout 流），实际: {text:?}"
    );
    assert!(
        !text.trim_start().starts_with('{'),
        "record 内容非 summary JSON 重序列化，实际: {text:?}"
    );
    assert!(
        !reports_dir
            .join("exec-outputs")
            .join(format!("{}.err", outcome.exec_id))
            .exists(),
        ".err 分文件退役（单一 .log）"
    );
}

/// 异常（AC-5）：缺采集链级——绿跑但覆盖工件缺席（结果文本无覆盖汇总行）
/// → 退出码 0 + 零失败 + 子报告 `coverage = None` → summary / 载荷结论 fail
/// （MUST NOT error）、`problems` 恰一条 `coverage_failure`（零
/// `execution_error`）、`findings_brief` 携 4c 逐 suite 归因。
#[tokio::test]
async fn 缺采集链级_判fail不判error() {
    let ws = ChainWs::new("missing-coverage");
    let spec_src = ws.root().join("preset-no-coverage.txt");
    fs::write(&spec_src, SPEC_OUTPUT_NO_COVERAGE).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("缺采集面仍走产出（不 Err）");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "缺采集判 fail（MUST NOT error）"
    );
    assert_eq!(outcome.failed, 0, "零失败用例（fail 来自采集缺口）");
    assert!(
        outcome.findings_brief.contains("覆盖判定未通过 ["),
        "findings_brief 携 4c 逐 suite 归因，实际: {}",
        outcome.findings_brief
    );

    let reports_dir = ws.reports_dir();
    let summary: SummaryReport = checks::parse_summary_report(
        &fs::read_to_string(reports_dir.join("summary.json")).expect("summary 读回"),
    )
    .expect("summary.json 可解析");
    assert_eq!(summary.conclusion, Conclusion::Fail);
    let coverage_problems: Vec<&Problem> = summary
        .problems
        .iter()
        .filter(|problem| problem.problem_type == ProblemType::CoverageFailure)
        .collect();
    assert_eq!(
        coverage_problems.len(),
        1,
        "恰一条覆盖归因: {:?}",
        summary.problems
    );
    assert!(
        coverage_problems[0].message.contains("覆盖率采集缺失"),
        "归因点名采集缺失: {}",
        coverage_problems[0].message
    );
    assert!(
        summary
            .problems
            .iter()
            .all(|problem| problem.problem_type != ProblemType::ExecutionError),
        "缺采集零 execution_error: {:?}",
        summary.problems
    );

    let sub = checks::parse_sub_report(
        &fs::read_to_string(reports_dir.join("app_node-test").join("report.json"))
            .expect("子报告读回"),
    )
    .expect("report.json 可解析");
    assert!(sub.coverage.is_none(), "采集缺席 → 子报告无覆盖块");
    assert_eq!(sub.exit_code, 0, "退出码 0（绿跑形态）");
    assert_eq!(sub.summary.failed, 0);
}

/// 正向（AC-4）：掩盖不可达链级——双 suite 覆盖两形态（app 阈 60/70/75
/// 三维达标 + app2 functions 阈 95 而实测 90.3 未达）→ summary / 载荷结论
/// fail、`problems` 恰一条 `coverage_failure`，两子报告各自 `coverage.pass`
/// 保真（真值源仍逐 suite，达标 suite MUST NOT 稀释缺口 suite）。
#[tokio::test]
async fn 掩盖不可达链级_双suite覆盖两形态() {
    let ws = ChainWs::new("masking").two_plan();
    fs::write(
        ws.root().join(".dev-team").join("config.json"),
        r#"{ "tests": [
  { "root": "app", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } },
  { "root": "app2", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 95 } }
] }"#,
    )
    .expect("覆写双 suite 阈值档");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        set_shim_dest_2(&ws.results_dest_of("app2_node-test"));
        ws.run().await
    }
    .expect("双 suite 链应 Ok");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "一个 suite 的达标值 MUST NOT 稀释另一个的 functions 缺口"
    );
    assert_eq!(outcome.total, 10, "两 suite 五用例各计");

    let reports_dir = ws.reports_dir();
    let summary: SummaryReport = checks::parse_summary_report(
        &fs::read_to_string(reports_dir.join("summary.json")).expect("summary 读回"),
    )
    .expect("summary.json 可解析");
    assert_eq!(summary.conclusion, Conclusion::Fail);
    let coverage_problems: Vec<&Problem> = summary
        .problems
        .iter()
        .filter(|problem| problem.problem_type == ProblemType::CoverageFailure)
        .collect();
    assert_eq!(
        coverage_problems.len(),
        1,
        "恰一条覆盖归因: {:?}",
        summary.problems
    );
    assert_eq!(
        coverage_problems[0].message,
        "Coverage below threshold: functions 90.3% < 95%"
    );

    for (plan_id, expected_pass) in [("app_node-test", true), ("app2_node-test", false)] {
        let sub = checks::parse_sub_report(
            &fs::read_to_string(reports_dir.join(plan_id).join("report.json")).expect("子报告读回"),
        )
        .expect("report.json 可解析");
        let coverage = sub.coverage.as_ref().expect("子报告覆盖块在场");
        assert_eq!(
            coverage.pass, expected_pass,
            "{plan_id} 逐 suite 判定保真（真值源逐 suite）"
        );
    }
}

/// 边界（2 形态）：单 / 双 plan 汇总面——单 plan 与双 plan 各产 1 / 2 条
/// 子报告与 `plans[]` 条目；两形态 summary 面均无覆盖 / 突变块，
/// `plans[].id` 沿 `derive_plan_id` 派生。
#[tokio::test]
async fn 单双plan形态汇总面同形() {
    // 单 plan 形态
    let single = ChainWs::new("plan-single");
    let spec_src = single.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    {
        let _window = path_window();
        set_shim_env(&spec_src, &single.results_dest(), None, None);
        single.run().await.expect("单 plan 链应 Ok");
    }
    let single_summary: SummaryReport = checks::parse_summary_report(
        &fs::read_to_string(single.reports_dir().join("summary.json")).expect("summary 读回"),
    )
    .expect("summary.json 可解析");
    assert_eq!(single_summary.plans.len(), 1);
    assert_eq!(single_summary.plans[0].id, "app_node-test");

    // 双 plan 形态
    let double = ChainWs::new("plan-double").two_plan();
    let spec_src = double.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    {
        let _window = path_window();
        set_shim_env(&spec_src, &double.results_dest(), None, None);
        set_shim_dest_2(&double.results_dest_of("app2_node-test"));
        double.run().await.expect("双 plan 链应 Ok");
    }
    let reports_dir = double.reports_dir();
    let double_summary: SummaryReport = checks::parse_summary_report(
        &fs::read_to_string(reports_dir.join("summary.json")).expect("summary 读回"),
    )
    .expect("summary.json 可解析");
    assert_eq!(double_summary.plans.len(), 2);
    assert_eq!(double_summary.plans[1].id, "app2_node-test");
    for plan in &double_summary.plans {
        assert_eq!(
            plan.path,
            format!("reports/test/{}", plan.id),
            "path 前缀与 id 同源"
        );
        assert!(reports_dir.join(&plan.id).join("report.json").is_file());
    }

    for summary in [&single_summary, &double_summary] {
        let text = fs::read_to_string(if summary.plans.len() == 1 {
            single.reports_dir().join("summary.json")
        } else {
            reports_dir.join("summary.json")
        })
        .expect("summary 读回");
        let value: serde_json::Value = serde_json::from_str(&text).expect("线格式可解析");
        let object = value.as_object().expect("顶层对象");
        assert!(!object.contains_key("coverage"));
        assert!(!object.contains_key("mutation"));
    }
}

/// 异常（失败结果不缓存）：预置「覆盖缺失的 fail summary」+ 输入未变 → 不复用，
/// 第二次 run 真实 spawn 并重写 summary；第二次执行工件已转绿时结论随新结果翻绿
///（MUST NOT 以旧 fail 结论顶替重跑）。
#[tokio::test]
async fn 复用门_失败报告不缓存且重跑() {
    let ws = ChainWs::new("reuse-fail-coverage");
    let spec_src = ws.root().join("preset-no-coverage.txt");
    fs::write(&spec_src, SPEC_OUTPUT_NO_COVERAGE).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let first = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("首跑应 Ok");
    assert_eq!(ws.marker_count(), 1, "首跑恰一次执行");

    // 第二次换绿跑工件：失败结论不进入复用门 → 真实重跑，结论取新执行结果
    let green_src = ws.root().join("preset-results.txt");
    fs::write(&green_src, SPEC_OUTPUT).expect("写绿跑工件");
    let second = {
        let _window = path_window();
        set_shim_env(&green_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("失败不缓存 → 重跑应 Ok");
    assert_eq!(ws.marker_count(), 2, "fail 结论不复用（第二次真实 spawn）");

    let (ToolStepOutput::TestExecution(first_out), ToolStepOutput::TestExecution(second_out)) =
        (&first, &second)
    else {
        panic!("两跑产出均应为 TestExecution 变体");
    };
    assert_eq!(first_out.conclusion, TestExecutionConclusion::Fail);
    assert_eq!(
        second_out.conclusion,
        TestExecutionConclusion::Pass,
        "重跑结果生效（旧 fail 结论未被复用）"
    );
}

/// 正向：复用门装配（复用分支）——首跑落 summary 后输入未变二次 run 零命令
/// 执行（marker 计数不增长）→ 复用上次 summary 结论（AC-6 复用半边，与
/// reuse_test 纯判定半边互为表里）。
#[tokio::test]
async fn 复用门装配_输入未变零spawn复用() {
    let ws = ChainWs::new("reuse-hit");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let first = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("首跑应 Ok");
    let first_ts = ws.summary_timestamp().expect("首跑落 summary");
    assert_eq!(ws.marker_count(), 1, "首跑恰一次命令执行（marker 计 1）");

    // 输入未变二次 run：detect 探测臂零 marker（无 destination 参数不记账），
    // 执行臂跳过 → marker 计数不增长、summary 未重写
    let second = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("复用跑应 Ok");
    assert_eq!(ws.marker_count(), 1, "复用零命令执行（marker 计数不增长）");
    assert_eq!(
        ws.summary_timestamp(),
        Some(first_ts),
        "复用上次 summary（未重写）"
    );
    // 复用产出与首跑逐字段一致（exec_id 为每次装配的落盘引用，恒新铸——
    // 记录单点面独立于复用门，余下字段零漂移）
    let (ToolStepOutput::TestExecution(first_out), ToolStepOutput::TestExecution(second_out)) =
        (&first, &second)
    else {
        panic!("两跑产出均应为 TestExecution 变体");
    };
    assert_ne!(
        first_out.exec_id, second_out.exec_id,
        "落盘引用每次装配新铸"
    );
    assert_eq!(
        TestExecutionOutcome {
            exec_id: String::new(),
            ..first_out.clone()
        },
        TestExecutionOutcome {
            exec_id: String::new(),
            ..second_out.clone()
        },
        "除落盘引用外复用产出与首跑逐字段一致"
    );

    // 复用分支输出记录面（AC-7）：复用零 spawn → 本次合并流空，落空 `.log`（引用
    // 每次新铸）；首跑 `.log` 不被复用跑覆写（记录单点面独立于复用门）
    let first_record =
        exec::read_exec_output(ws.root(), CHANGE, &first_out.exec_id).expect("首跑记录可回查");
    assert!(
        String::from_utf8_lossy(&first_record).contains("shim-stdout-marker"),
        "首跑记录 = 脚本真实输出: {:?}",
        String::from_utf8_lossy(&first_record)
    );
    let reused_record = exec::read_exec_output(ws.root(), CHANGE, &second_out.exec_id)
        .expect("复用跑引用同样可回查（每次新铸）");
    assert!(
        reused_record.is_empty(),
        "复用分支零 spawn → 空合并流落空 .log，实际: {:?}",
        String::from_utf8_lossy(&reused_record)
    );
    assert_eq!(
        exec::read_exec_output(ws.root(), CHANGE, &first_out.exec_id).expect("重复回查"),
        first_record,
        "首跑 .log 不被复用跑覆写"
    );
}

/// 正向：复用门装配（失效分支）——touch 输入文件推进 mtime 后 run → 失效
/// 重跑（marker 计数增长、summary 刷新，AC-6 失效半边）。
#[tokio::test]
async fn 复用门装配_输入失效重跑() {
    let ws = ChainWs::new("reuse-miss");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await.expect("首跑应 Ok");
    }
    let first_ts = ws.summary_timestamp().expect("首跑落 summary");
    assert_eq!(ws.marker_count(), 1);

    // touch 输入文件：mtime 推进到未来（确定性越过首跑 summary 时间戳）
    let input = ws.root().join("app").join("src").join("add.test.mjs");
    std::fs::OpenOptions::new()
        .write(true)
        .open(&input)
        .expect("打开输入文件")
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(30))
        .expect("推进 mtime");

    let _second = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("失效重跑应 Ok");
    assert_eq!(ws.marker_count(), 2, "输入已变失效重跑（marker 计数增长）");
    assert_ne!(
        ws.summary_timestamp(),
        Some(first_ts),
        "summary 刷新（非复用）"
    );
}

// ---------------------------------------------------------------------------
// 异常：基础设施 Err 与报告级 error 两态分立
// ---------------------------------------------------------------------------

/// 异常：测试程序不可达 → run 返回 Err（基础设施失败经 run_tool 映射 run
/// 显式失败终态，不产部分结论——Err 与 error 两态分立）。suite cwd 指向空
/// 目录且 PATH 隔离：裸名 `node` cwd / PATH 双不可达 → 程序解析前置 Err。
#[tokio::test]
async fn 测试程序不可达_run_err() {
    let tmp = tempfile::Builder::new()
        .prefix("checks-runtime-unreachable-test-")
        .tempdir()
        .expect("创建临时 workspace 失败");
    let root = tmp.path();
    // suite cwd = app/empty（无 shim）；文件清单命中 app/empty 内样本
    fs::create_dir_all(root.join(".dev-team")).expect("创建 .dev-team");
    fs::write(
        root.join(".dev-team").join("config.json"),
        r#"{ "tests": [ { "root": "app", "framework": "node-test", "cwd": "empty", "includes": ["**/*.mjs"], "coverage": { "lines": 60, "branches": 70, "functions": 75 } } ] }"#,
    )
    .expect("写 config");
    fs::create_dir_all(root.join("app").join("empty")).expect("创建空 suite cwd");
    fs::write(
        root.join("app").join("empty").join("x.test.mjs"),
        "test body",
    )
    .expect("写样本");

    let root_str = root.to_string_lossy().into_owned();
    let result = {
        let _window = path_window();
        std::env::set_var("PATH", "");
        // await 须在窗口块内（窗口 guard 持有至执行收口——块尾即恢复原 PATH）
        ProcessTestExecution::new()
            .run(
                &root_str,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    };

    let err = result.expect_err("程序不可达应 Err（基础设施失败显式停给用户）");
    assert!(
        err.contains("node") && err.contains("未找到"),
        "Err 记因裸名与解析失败面（不产部分结论），实际: {err}"
    );
}

/// 异常：命令 fixture 非零退出且工件不可解析 → conclusion=error 产出 +
/// findings_brief 在场（报告级 error 走反馈边原料面，不 Err）。
#[tokio::test]
async fn 非零退出且工件不可解析_error结论产出() {
    let ws = ChainWs::new("error-chain");
    let marker = ws.root().join("shim-marker.log");
    // 零工件源（shim 不拷贝）+ 退出码 1
    let absent = ws.root().join("absent-results.txt");

    let output = {
        let _window = path_window();
        set_shim_env(&absent, &ws.results_dest(), Some(&marker), Some(1));
        ws.run().await
    }
    .expect("报告级 error 走产出（不 Err）");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Error,
        "非零退出零工件 → error"
    );
    assert_eq!(
        outcome.failed, 0,
        "零失败用例（error 来自执行错误面而非用例失败）"
    );
    assert!(
        outcome.findings_brief.contains("执行错误归因"),
        "findings_brief 在场（反馈边原料面），实际: {}",
        outcome.findings_brief
    );
    assert_eq!(ws.marker_count(), 1, "error 结论非复用（恰一次执行）");
}

// ---------------------------------------------------------------------------
// findings_brief 装配口径与 Conclusion → port 三值映射
// ---------------------------------------------------------------------------

/// 手工 summary fixture（装配口径定向输入面）。
fn hand_summary(conclusion: Conclusion, findings: Vec<String>) -> SummaryReport {
    SummaryReport {
        phase: "test-execution".to_owned(),
        command: "cmd".to_owned(),
        timestamp: "2026-10-06T08:00:00Z".to_owned(),
        duration_seconds: 1.0,
        total: 0,
        passed: 0,
        failed: 0,
        skipped: 0,
        conclusion,
        problems: Vec::new(),
        plans: Vec::new(),
        findings: Some(findings),
    }
}

/// 边界：findings_brief 装配口径——单条 200 字符截断、至多 10 条、report_dir
/// 在载荷中可定位全量 findings 报告文件（walker diagnose_brief 口径对齐）。
#[test]
fn findings_brief装配口径_截断与条数上限() {
    let long = "长".repeat(250);
    let findings: Vec<String> = (0..12).map(|index| format!("{index:02} {long}")).collect();
    let summary = hand_summary(Conclusion::Fail, findings);

    let brief = findings_brief(&summary);
    let lines: Vec<&str> = brief.lines().collect();
    assert_eq!(lines.len(), 10, "至多 10 条（第 11 条起弃）");
    for line in &lines {
        assert!(
            line.chars().count() <= 201,
            "单条 ≤ 200 字符 + 截断省略号，实际 {} 字符",
            line.chars().count()
        );
    }
    assert!(lines[0].ends_with('…'), "超长条目截断带省略号");

    // 短条目原样透传（不截断不填充）
    let short = hand_summary(Conclusion::Fail, vec!["行覆盖 62.4% < 阈值 80%".to_owned()]);
    assert_eq!(findings_brief(&short), "行覆盖 62.4% < 阈值 80%");

    // findings 缺省回落 problems 消息面（CLI 产出的复用 summary 诊断面不空转）
    let mut no_findings = hand_summary(Conclusion::Error, Vec::new());
    no_findings.findings = None;
    no_findings.problems = vec![Problem {
        framework: "node-test".to_owned(),
        problem_type: ProblemType::ExecutionError,
        message: "Exit code 1".to_owned(),
    }];
    assert_eq!(
        findings_brief(&no_findings),
        "Exit code 1",
        "回落 problems 消息面"
    );
}

/// 失败用例 fixture（名称 + 文件行号 + 类型 / 消息可编程，堆栈缺省无）。
fn failed_case(name: &str, message: &str) -> TestCaseResult {
    TestCaseResult {
        name: name.to_owned(),
        file: Some("src/export.test.mjs".to_owned()),
        duration_ms: None,
        status: TestCaseStatus::Failed,
        line: Some(23.0),
        error_type: Some("AssertionError".to_owned()),
        error_message: Some(message.to_owned()),
        stack_trace: None,
    }
}

/// 子报告 fixture（框架 / 失败计数 / 错误用例 / 覆盖块可编程）。
fn hand_sub_report(
    framework: &str,
    failed: u64,
    cases: Vec<TestCaseResult>,
    coverage: Option<CoverageBlock>,
) -> SubReport {
    SubReport {
        framework: framework.to_owned(),
        root: format!("packages/{framework}"),
        timestamp: "2026-10-06T08:00:00Z".to_owned(),
        exit_code: 1,
        duration_ms: 10.0,
        summary: CaseSummary {
            total: cases.len() as u64 + 3,
            passed: 3,
            failed,
            skipped: 0,
        },
        error_cases: cases,
        test_files: Vec::new(),
        source_files: Vec::new(),
        coverage,
        mutation: None,
        findings: None,
    }
}

/// 边界：findings_detail 装配口径——pass 恒空串；fail / error 三段齐装（诊断
/// 全量、suite 概览含覆盖对照（null 维度跳过）、失败用例明细携名称 / 文件
/// 行号 / 类型 / 消息）——反馈边修复 prompt 直嵌面。
#[test]
fn findings_detail装配口径_诊断概览与用例明细() {
    // pass 态恒空串（反馈边不消费）
    let pass = hand_summary(
        Conclusion::Pass,
        vec!["全部测试通过且覆盖率达阈值".to_owned()],
    );
    assert_eq!(findings_detail(&pass, &[]), "", "pass 态恒空串");

    let summary = hand_summary(
        Conclusion::Fail,
        vec!["「node-test」1 项测试失败——单点失败（疑似 flaky 用例或孤立回归）".to_owned()],
    );
    let sub = hand_sub_report(
        "node-test",
        1,
        vec![failed_case(
            "汇总导出_空清单回落",
            "expected '[]' to equal '[a]'",
        )],
        Some(CoverageBlock {
            pass: false,
            measured: CoverageMeasured {
                lines: Some(62.4),
                branches: None,
                functions: None,
            },
            thresholds: CoverageThresholds {
                lines: 80.0,
                branches: 70.0,
                functions: 75.0,
            },
            overrides: None,
        }),
    );

    let detail = findings_detail(&summary, &[sub]);
    assert!(detail.contains("## 诊断"), "诊断段在场: {detail}");
    assert!(
        detail.contains("单点失败"),
        "诊断 findings 全量（非 200 截断摘要）"
    );
    assert!(detail.contains("## suite 执行概览"), "概览段在场: {detail}");
    assert!(
        detail.contains(
            "- [node-test] root=packages/node-test exit=1 total=4 passed=3 failed=1 skipped=0"
        ),
        "概览行携框架 / 锚点 / 退出码 / 计数: {detail}"
    );
    assert!(
        detail.contains("行覆盖 62.4%（阈值 80%）"),
        "覆盖对照随概览行: {detail}"
    );
    assert!(!detail.contains("分支覆盖"), "null 维度跳过: {detail}");
    assert!(
        detail.contains("## 失败用例明细"),
        "用例明细段在场: {detail}"
    );
    assert!(
        detail.contains("1. 汇总导出_空清单回落（src/export.test.mjs:23）"),
        "用例定位行携名称 + 文件行号（整数值去小数尾）: {detail}"
    );
    assert!(
        detail.contains("类型: AssertionError"),
        "错误类型随行: {detail}"
    );
    assert!(
        detail.contains("消息: expected '[]' to equal '[a]'"),
        "错误消息随行: {detail}"
    );

    // findings 缺省回落 problems 消息面（摘要 / 明细双装配同回落）
    let mut no_findings = hand_summary(Conclusion::Error, Vec::new());
    no_findings.findings = None;
    no_findings.problems = vec![Problem {
        framework: "node-test".to_owned(),
        problem_type: ProblemType::ExecutionError,
        message: "Exit code 1".to_owned(),
    }];
    assert_eq!(
        findings_detail(&no_findings, &[]),
        "## 诊断\n\nExit code 1",
        "回落 problems 消息面"
    );
}

/// 边界：findings_detail 有界执法——单条消息 500 / 堆栈 800 截断、每 suite
/// 20 条上限（余量记数）、总预算 12000 截断尾注指向报告目录。
#[test]
fn findings_detail装配口径_截断与条数上限() {
    let summary = hand_summary(Conclusion::Fail, vec!["失败措辞".to_owned()]);

    // 单条消息 500 / 堆栈 800 截断（chars 口径 + 省略号）
    let mut long_case = failed_case("超长面用例", &"错".repeat(600));
    long_case.stack_trace = Some("帧".repeat(900));
    let detail = findings_detail(
        &summary,
        &[hand_sub_report("rust", 1, vec![long_case], None)],
    );
    let message_line = detail
        .lines()
        .find(|line| line.trim_start().starts_with("消息: "))
        .expect("消息行在场");
    assert!(
        message_line.chars().count() <= "   消息: ".chars().count() + 501,
        "消息截 500 字符 + 省略号: {message_line}"
    );
    assert!(message_line.ends_with('…'), "截断带省略号");
    let stack_line = detail
        .lines()
        .find(|line| line.trim_start().starts_with("堆栈: "))
        .expect("堆栈行在场");
    assert!(
        stack_line.chars().count() <= "   堆栈: ".chars().count() + 801,
        "堆栈截 800 字符 + 省略号: {stack_line}"
    );

    // 每 suite 20 条上限 + 余量记数指向报告
    let cases: Vec<TestCaseResult> = (0..25)
        .map(|index| failed_case(&format!("用例{index}"), "m"))
        .collect();
    let detail = findings_detail(&summary, &[hand_sub_report("rust", 25, cases, None)]);
    assert!(detail.contains("20. 用例19"), "至多 20 条: {detail}");
    assert!(!detail.contains("21. "), "第 21 条起弃: {detail}");
    assert!(detail.contains("另有 5 条见报告"), "余量记数: {detail}");

    // 总预算 12000 截断尾注（20 条 × 满额消息 + 堆栈远超预算）
    let heavy: Vec<TestCaseResult> = (0..25)
        .map(|index| {
            let mut case = failed_case(&format!("重用例{index}"), &"错".repeat(600));
            case.stack_trace = Some("帧".repeat(900));
            case
        })
        .collect();
    let detail = findings_detail(&summary, &[hand_sub_report("rust", 25, heavy, None)]);
    assert!(
        detail.contains("明细超预算截断，全量见报告目录"),
        "总预算超限尾注在场: 尾部 = {}",
        detail.chars().rev().take(60).collect::<String>()
    );
    assert!(
        detail.chars().count() <= 12000 + "…\n（明细超预算截断，全量见报告目录）".chars().count(),
        "总长受预算 + 尾注约束，实际 {}",
        detail.chars().count()
    );
}

/// 边界：checks Conclusion → port TestExecutionConclusion 三值映射逐字
///（pass / fail / error 小写线格式——checks-runtime 装配点唯一映射面）。
#[test]
fn conclusion三值映射逐字() {
    let reports_dir = Path::new("/tmp/reports");
    for (checks_conclusion, wire) in [
        (Conclusion::Pass, "pass"),
        (Conclusion::Fail, "fail"),
        (Conclusion::Error, "error"),
    ] {
        let dir = TempDir::new().expect("临时目录");
        let output = outcome_test(
            dir.path(),
            "demo-change",
            &hand_summary(checks_conclusion, Vec::new()),
            &[],
            reports_dir,
            &[],
        );
        match output {
            ToolStepOutput::TestExecution(mapped) => {
                assert_eq!(
                    mapped.conclusion.as_str(),
                    wire,
                    "三值映射线格式逐字 {wire}"
                );
                assert_eq!(
                    mapped.report_dir,
                    to_posix(reports_dir),
                    "report_dir 随载荷"
                );
            }
            other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
        }
    }
}

/// 正向：无状态构造可经 Arc<dyn TestExecutionRunner> 注入（组合根同式装配
/// 编译锚——Send + Sync + object safety）。
#[test]
fn 无状态构造经arc注入编译锚() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn TestExecutionRunner>>();
    let runner: Arc<dyn TestExecutionRunner> = Arc::new(ProcessTestExecution::new());
    // trait 面编译锚（run 返回 BoxToolFuture——进程内可 await）
    let _ = runner as Arc<dyn TestExecutionRunner>;
}

// ---------------------------------------------------------------------------
// newest_input_mtime_ms：输入最新 mtime 递归扫描
// ---------------------------------------------------------------------------

/// 扫描 fixture 树：命中 / dot 剪枝 / 排除目录名剪枝 / 剪枝目录树四形态。
fn scan_tree(root: &Path) {
    for rel in [
        "a.txt",
        "src/b.txt",
        "src/deep/c.txt",
        ".dot/hidden.txt",
        "node_modules/x.txt",
        "coverage/y.txt",
        "pruned/inside/z.txt",
    ] {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("有父目录")).expect("创建目录");
        fs::write(&path, rel).expect("写文件");
    }
}

fn set_mtime(path: &Path, offset_secs: u64) {
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("打开文件")
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(offset_secs))
        .expect("推进 mtime");
}

/// 正向：多层文件树最新 mtime 提取——touch 递进可观测（剪枝后仍取到输入
/// 最新值）。
#[test]
fn 多层文件树最新mtime提取() {
    let dir = TempDir::new().expect("临时目录");
    let scan_root = dir.path().to_path_buf();
    scan_tree(&scan_root);

    let pruned = vec![dir.path().join("pruned")];
    // 剪枝目录树外三层文件均在扫描面
    let newest =
        newest_input_mtime_ms(std::slice::from_ref(&scan_root), &pruned).expect("有输入文件");
    assert!(newest > 0);

    // touch 深层文件 → 最新 mtime 递进可观测
    set_mtime(&scan_root.join("src").join("deep").join("c.txt"), 30);
    let touched =
        newest_input_mtime_ms(std::slice::from_ref(&scan_root), &pruned).expect("touch 后仍有输入");
    assert!(touched > newest, "touch 递进最新值（剪枝后仍取到输入最新）");

    // 多扫描根并集取最大
    let other = dir.path().join("other-root");
    fs::create_dir_all(&other).expect("创建第二扫描根");
    fs::write(other.join("late.txt"), "x").expect("写文件");
    set_mtime(&other.join("late.txt"), 60);
    let merged = newest_input_mtime_ms(&[scan_root, other], &pruned).expect("并集非空");
    assert!(merged >= touched, "多扫描根并集取最大");
}

/// 边界：报告目录 / dot 目录 / 排除目录名 / 剪枝目录树内改动不计入（剪枝
/// 生效——复用门不被自身报告误失效）。
#[test]
fn 剪枝面目录内改动不计入() {
    let dir = TempDir::new().expect("临时目录");
    let scan_root = dir.path().to_path_buf();
    scan_tree(&scan_root);
    let pruned = vec![dir.path().join("pruned"), dir.path().join("reports-dir")];

    let baseline = newest_input_mtime_ms(std::slice::from_ref(&scan_root), &pruned).expect("基线");

    // 报告目录（剪枝目录）、dot 目录、node_modules / coverage / target 内推进
    // mtime → 不计入
    let reports_dir = dir.path().join("reports-dir");
    fs::create_dir_all(&reports_dir).expect("创建报告目录");
    fs::write(reports_dir.join("summary.json"), "{}").expect("写报告");
    set_mtime(&reports_dir.join("summary.json"), 90);
    set_mtime(&scan_root.join(".dot").join("hidden.txt"), 90);
    set_mtime(&scan_root.join("node_modules").join("x.txt"), 90);
    set_mtime(&scan_root.join("coverage").join("y.txt"), 90);
    set_mtime(&scan_root.join("pruned").join("inside").join("z.txt"), 90);

    let after = newest_input_mtime_ms(&[scan_root], &pruned).expect("扫描面非空");
    assert_eq!(
        after, baseline,
        "剪枝面目录内改动不计入（复用门不被自身报告误失效）"
    );
}

/// 边界：空扫描根（无文件）→ None（视为新鲜——复用门空输入集语义）。
#[test]
fn 空扫描根返回none() {
    let dir = TempDir::new().expect("临时目录");
    // 空目录
    assert_eq!(
        newest_input_mtime_ms(&[dir.path().to_path_buf()], &[]),
        None
    );
    // 不存在的扫描根
    assert_eq!(
        newest_input_mtime_ms(&[dir.path().join("ghost")], &[]),
        None,
        "不存在根不 panic 返回 None"
    );
    // 空扫描根集
    assert_eq!(newest_input_mtime_ms(&[], &[]), None);
}

/// 正向：一次门禁装配 → `exec_id` 与既有 `report_dir` 同口径（输出记录单点经
/// infra/exec 落单一 `.log`）；`read_exec_output` 回查内容 = 入参脚本真实输出
/// 合并流（多 suite 按 plan 序拼接保真），**非 summary JSON 重序列化**；`.err`
/// 分支退役（单一 `.log`）。
#[test]
fn 门禁exec_id落脚本输出且与report_dir同口径() {
    let dir = TempDir::new().expect("临时目录");
    let reports_dir = dir.path().join("openspec/changes/demo-change/reports/test");
    let summary = hand_summary(Conclusion::Pass, vec!["找不到问题".to_owned()]);
    // 两 suite 输出按 plan 序拼接后的合并流（聚合序在 execute 循环内，记录单点
    // 按传入序落盘保序）
    let merged = b"suite-a stdout\nsuite-a stderr\nsuite-b stdout\n".to_vec();

    let output = outcome_test(
        dir.path(),
        "demo-change",
        &summary,
        &[],
        &reports_dir,
        &merged,
    );
    let ToolStepOutput::TestExecution(mapped) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert!(!mapped.exec_id.is_empty(), "exec_id 铸造非空（记录成功）");
    assert!(
        mapped.exec_id.starts_with("exec-"),
        "exec_id 定式: {}",
        mapped.exec_id
    );
    // 与 report_dir 同锚：输出记录目录驻 report_dir 下的 exec-outputs/
    let expected_dir =
        foundation::layout::change_test_reports(dir.path(), "demo-change").join("exec-outputs");
    assert!(
        expected_dir
            .join(format!("{}.log", mapped.exec_id))
            .exists(),
        "落盘位于 report_dir 同锚的 exec-outputs/<exec_id>.log"
    );
    assert!(
        !expected_dir
            .join(format!("{}.err", mapped.exec_id))
            .exists(),
        ".err 分文件退役（单一 .log）"
    );

    let read_back =
        exec::read_exec_output(dir.path(), "demo-change", &mapped.exec_id).expect("回查应命中");
    assert_eq!(
        read_back, merged,
        "record 内容 = 脚本真实输出合并流（逐字节、保序）"
    );
    let text = String::from_utf8(read_back).expect("脚本输出为 UTF-8");
    assert!(
        text.contains("suite-a stdout") && text.contains("suite-b stdout"),
        "各 suite 输出逐段在场: {text:?}"
    );
}

/// 边界 / 正向：多 suite 空 `output` → `merged_output` 空，仍落空 `.log` 可回查
///（`Some(vec![])`）；回查内容 ≠ `serde_json::to_vec(summary)`（record 去
/// summary JSON 重序列化）。
#[test]
fn 空合并流落空log可回查且非summary序列化() {
    let dir = TempDir::new().expect("临时目录");
    let reports_dir = dir.path().join("openspec/changes/demo-change/reports/test");
    let summary = hand_summary(Conclusion::Error, vec!["执行错误归因".to_owned()]);

    let output = outcome_test(dir.path(), "demo-change", &summary, &[], &reports_dir, &[]);
    let ToolStepOutput::TestExecution(mapped) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let read_back =
        exec::read_exec_output(dir.path(), "demo-change", &mapped.exec_id).expect("空流仍应可回查");
    assert_eq!(read_back, Vec::<u8>::new(), "空合并流 → 空 .log");
    let summary_json = serde_json::to_vec(&summary).expect("summary 可序列化");
    assert_ne!(
        read_back, summary_json,
        "record 内容非 summary JSON 重序列化（去 serde summary 面）"
    );
}

/// 幂等：重复装配（重跑 / 复用分支）→ 每次新铸 `exec_id`、单一 `.log` 独立落盘
/// 互不覆写；report_dir 结构化报告不被 record 干扰（零 summary JSON 残留、零
/// `.err` 残留）。
#[test]
fn 重复装配各自log互不覆写且零summary残留() {
    let dir = TempDir::new().expect("临时目录");
    let reports_dir = dir.path().join("openspec/changes/demo-change/reports/test");
    std::fs::create_dir_all(&reports_dir).expect("建报告目录");
    let structured = reports_dir.join("summary.json");
    std::fs::write(&structured, "{\"phase\":\"test-execution\"}").expect("写结构化报告占位");
    let summary = hand_summary(Conclusion::Pass, vec!["找不到问题".to_owned()]);

    let first = outcome_test(
        dir.path(),
        "demo-change",
        &summary,
        &[],
        &reports_dir,
        b"first-run-output\n",
    );
    let second = outcome_test(
        dir.path(),
        "demo-change",
        &summary,
        &[],
        &reports_dir,
        b"second-run-output\n",
    );
    let (ToolStepOutput::TestExecution(first), ToolStepOutput::TestExecution(second)) =
        (first, second)
    else {
        panic!("两跑产出均应为 TestExecution 变体");
    };

    assert_ne!(
        first.exec_id, second.exec_id,
        "每次装配新铸 exec_id（引用唯一面）"
    );
    assert_eq!(
        exec::read_exec_output(dir.path(), "demo-change", &first.exec_id).expect("首跑回查"),
        b"first-run-output\n".to_vec(),
        "首跑 .log 不被后次覆写"
    );
    assert_eq!(
        exec::read_exec_output(dir.path(), "demo-change", &second.exec_id).expect("次跑回查"),
        b"second-run-output\n".to_vec(),
        "次跑独立 .log"
    );
    // report_dir 面与 record 面隔离：结构化报告占位零改写、exec-outputs 仅 .log
    assert_eq!(
        std::fs::read_to_string(&structured).expect("结构化报告仍在"),
        "{\"phase\":\"test-execution\"}",
        "record 不干扰 report_dir 结构化报告"
    );
    let mut names: Vec<String> = std::fs::read_dir(reports_dir.join("exec-outputs"))
        .expect("读输出记录目录")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut expected = vec![
        format!("{}.log", first.exec_id),
        format!("{}.log", second.exec_id),
    ];
    expected.sort();
    assert_eq!(names, expected, "仅 .log 落盘（零 .err / 零 summary 残留）");
}

/// 边界 / 异常：报告目录不可写（父路径被文件占位）→ 记录降级空串（未记录），
/// 门禁结论面不受阻断（report_dir 报告仍为全量权威）。
#[test]
fn 记录失败降级空串不阻断门禁结论() {
    let dir = TempDir::new().expect("临时目录");
    let reports_dir = dir.path().join("openspec/changes/demo-change/reports/test");
    std::fs::create_dir_all(reports_dir.parent().expect("父目录")).expect("创建父目录失败");
    std::fs::write(&reports_dir, "占位文件").expect("占位写失败");

    let output = outcome_test(
        dir.path(),
        "demo-change",
        &hand_summary(Conclusion::Fail, vec!["用例失败".to_owned()]),
        &[],
        &reports_dir,
        b"suite output bytes\n",
    );
    let ToolStepOutput::TestExecution(mapped) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(
        mapped.conclusion,
        TestExecutionConclusion::Fail,
        "记录失败不阻断门禁结论"
    );
    assert!(mapped.exec_id.is_empty(), "落盘失败降级空串（未记录口径）");
    assert_eq!(
        mapped.report_dir,
        to_posix(&reports_dir),
        "report_dir 面不受记录失败影响"
    );
}

// ---------------------------------------------------------------------------
// slot 槽位（check-before-flow-start / AC-1 / AC-3）：报告树按槽位分树隔离、
// 复用门树内 / 跨树语义、三态载荷 slot 透传（Mock策略：真件 shim + PATH 窗口
// 沿既有装置——spawn 为被测本体不 mock；mtime 经文件系统直驱）
// ---------------------------------------------------------------------------

/// slot=Baseline 正向：报告落 baseline 树——`summary.json` + 逐 suite 子报告 +
/// `exec-outputs/<exec_id>.log` 落 `reports/baseline`（与 `reports/test` 零混居
/// ——目录树逐文件断言，AC-1）。
#[tokio::test]
async fn run_slot_baseline_报告落baseline树与test树零混居() {
    let ws = ChainWs::new("baseline-tree");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest_slot(ReportSlot::Baseline),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run_slot(ReportSlot::Baseline).await
    }
    .expect("baseline run 应 Ok");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Pass,
        "同 fixture 结论与槽位无关（SHIM_DEST 同锚 baseline 树）"
    );
    assert!(
        outcome.report_dir.ends_with("reports/baseline")
            || !outcome
                .report_dir
                .ends_with(&format!("reports{}", std::path::MAIN_SEPARATOR))
                && outcome.report_dir.contains("reports/baseline"),
        "载荷 report_dir = baseline 树锚: {}",
        outcome.report_dir
    );

    // baseline 树逐文件：summary.json + 逐 suite 子报告 + exec-outputs log
    let baseline = ws.reports_dir_slot(ReportSlot::Baseline);
    assert!(
        baseline.join("summary.json").is_file(),
        "summary.json 落 baseline 树"
    );
    assert!(
        baseline.join("app_node-test").join("report.json").is_file(),
        "planId 子报告落 baseline 树"
    );
    assert!(
        !outcome.exec_id.is_empty(),
        "exec_id 回填（record 亦按槽位同锚）"
    );
    let baseline_log = baseline
        .join("exec-outputs")
        .join(format!("{}.log", outcome.exec_id));
    assert!(baseline_log.is_file(), "输出记录落 baseline exec-outputs");

    // test 树零混居：同 run 零 reports/test 文件
    let test_tree = ws.reports_dir_slot(ReportSlot::Test);
    assert!(
        !test_tree.exists()
            || fs::read_dir(&test_tree)
                .expect("读 test 树")
                .next()
                .is_none(),
        "reports/test 树零混居（分树隔离）"
    );
}

/// run slot=Test 缺省槽位回归（正向）：`reports/test` 路径与本变更前逐字节一致
///（既有 reports_dir 断言面持衡——绿跑全链用例同 fixture 双验）。
#[tokio::test]
async fn run_slot_test_缺省槽位reports_test路径持衡() {
    let ws = ChainWs::new("test-tree");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("test run 应 Ok");

    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.report_dir,
        to_posix(&change_test_reports(ws.root(), CHANGE)),
        "slot=Test 报告树与既有 change_test_reports 推导逐字节一致"
    );
    assert!(
        change_test_reports(ws.root(), CHANGE)
            .join("summary.json")
            .is_file(),
        "summary.json 落 reports/test（既有路径）"
    );
}

/// 复用门跨树隔离（异常）：`reports/test` 树存在可复用 summary 时 slot=Baseline
/// run 不复用（跨树零复用——reports_dir 槽位隔离天然成立）；反向同构：
/// baseline 树 summary 不被 slot=Test 相位步复用。
#[tokio::test]
async fn 复用门跨树零复用_test树summary不被baseline相位步复用() {
    // 正向半边：test 树预置可复用 summary → baseline run 不复用（重 spawn 留新
    // marker 记录）
    let ws = ChainWs::new("reuse-cross-tree");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    // 预置 test 树可复用 summary（本变更前形态的落点——mtime 未变）
    let test_tree = change_test_reports(ws.root(), CHANGE);
    fs::create_dir_all(&test_tree).expect("建 test 树");
    fs::write(
        test_tree.join("summary.json"),
        r#"{ "conclusion": "pass", "total": 5, "passed": 4, "failed": 0, "skipped": 1, "coverage": null, "plans": [] }"#,
    )
    .expect("预置 test 树 summary");

    let marker = ws.root().join("shim-marker.log");
    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run_slot(ReportSlot::Baseline).await
    }
    .expect("baseline run 应 Ok");
    let baseline_outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert!(
        marker.is_file(),
        "baseline run 真实 spawn（test 树 summary 未被跨树复用）"
    );
    assert!(
        baseline_outcome.report_dir.contains("reports/baseline"),
        "载荷锚 baseline 树: {}",
        baseline_outcome.report_dir
    );
    assert!(
        ws.reports_dir_slot(ReportSlot::Baseline)
            .join("summary.json")
            .is_file(),
        "baseline 树自产 summary（跨树零复用）"
    );

    // 反向半边：baseline 树已有 summary → slot=Test run 不复用（各跑各树）
    let ws2 = ChainWs::new("reuse-cross-tree-rev");
    let spec_src2 = ws2.root().join("preset-results.txt");
    fs::write(&spec_src2, SPEC_OUTPUT).expect("写预置工件");
    let baseline_tree = ws2.reports_dir_slot(ReportSlot::Baseline);
    fs::create_dir_all(&baseline_tree).expect("建 baseline 树");
    fs::write(
        baseline_tree.join("summary.json"),
        r#"{ "conclusion": "pass", "total": 5, "passed": 4, "failed": 0, "skipped": 1, "coverage": null, "plans": [] }"#,
    )
    .expect("预置 baseline 树 summary");

    let marker2 = ws2.root().join("shim-marker.log");
    let output2 = {
        let _window = path_window();
        set_shim_env(&spec_src2, &ws2.results_dest(), Some(&marker2), None);
        ws2.run().await
    }
    .expect("test run 应 Ok");
    let test_outcome = match output2 {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert!(
        marker2.is_file(),
        "slot=Test run 真实 spawn（baseline 树 summary 未被跨树复用）"
    );
    assert!(
        test_outcome.report_dir.contains("reports/test"),
        "载荷锚 test 树: {}",
        test_outcome.report_dir
    );
}

/// run 三态载荷 slot 透传（异常 / AC-3 半边）：`conclusion=Error`（shim 环境坏
/// ——SHIM_EXIT 非 0 且工件不可解析）→ outcome conclusion=Error + report_dir
/// baseline 锚；`conclusion=Fail` → 测试红 + baseline 锚（walker 分文案消费的
/// 载荷供给面——字段级断言）。
#[tokio::test]
async fn run三态载荷_slot透传_baseline锚与fail载荷() {
    // Fail 态：spec 计数行携失败 → conclusion=Fail + baseline 锚
    let ws = ChainWs::new("baseline-fail");
    let fail_spec = SPEC_OUTPUT.replacen("✔", "✖", 1);
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, fail_spec).expect("写失败 spec 工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest_slot(ReportSlot::Baseline),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run_slot(ReportSlot::Baseline).await
    }
    .expect("fail run 应 Ok");
    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "spec 失败面 → Fail 结论"
    );
    assert!(
        outcome.failed >= 1,
        "失败计数在案（walker 测试红文案的计数供给面）"
    );
    assert!(
        outcome.report_dir.contains("reports/baseline"),
        "Fail 态 report_dir = baseline 锚: {}",
        outcome.report_dir
    );
    let baseline = ws.reports_dir_slot(ReportSlot::Baseline);
    assert!(
        baseline.join("summary.json").is_file(),
        "Fail 态 summary.json 落 baseline 树"
    );

    // Error 态：工件不可解析（坏输出 + 非零退出）→ conclusion=Error + baseline 锚
    let ws_err = ChainWs::new("baseline-error");
    let bad_src = ws_err.root().join("bad-results.txt");
    fs::write(&bad_src, "完全不可解析的输出").expect("写坏工件");
    let output = {
        let _window = path_window();
        set_shim_env(&bad_src, &ws_err.results_dest(), None, Some(3));
        ws_err.run_slot(ReportSlot::Baseline).await
    }
    .expect("error run 应 Ok");
    let outcome = match output {
        ToolStepOutput::TestExecution(outcome) => outcome,
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Error,
        "不可解析 → Error 结论"
    );
    assert!(
        outcome.report_dir.contains("reports/baseline"),
        "Error 态 report_dir = baseline 锚: {}",
        outcome.report_dir
    );
}

// ---------------------------------------------------------------------------
// 取消贯通（test-design「testexec/mod.rs -> mod_test.rs」节，AC-4 / AC-6 /
// AC-7）：`ProcessTestExecution::run` 的 `cancel` 形参透传 `execute` → 逐 plan
// `execute_plan(plan, &dir, cancel.clone())`（循环内 clone 共享同一原子）→
// `exec::run_shell` 入口短路 / 轮询置位两径收敛为 `fault = Some(Stopped)` 的
// 正常产出（**不 Err**），聚合层据 fault 早停、不写 summary。
// ---------------------------------------------------------------------------

/// shim 落盘的 pid（winpid 口径——`tasklist` / `kill -0` 可探测）。
fn read_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse().ok())
}

/// 等 shim 落 pid（真实时钟握手：虚拟时钟下进程启动不受影响，等待以真实睡眠
/// + 让出表达）。
async fn wait_pid(path: &Path, budget: std::time::Duration) -> u32 {
    let deadline = std::time::Instant::now() + budget;
    loop {
        if let Some(pid) = read_pid(path) {
            return pid;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "等待自旋 shim 落 pid 超时（{budget:?}）"
        );
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// pid 存活探测（Windows `tasklist`、unix `kill -0`）。
#[cfg(windows)]
fn pid_alive(pid: u32) -> bool {
    let output = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output();
    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn pid_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// 等待 pid 消失（杀树是尽力语义 + 平台回收时延，轮询到上界即判定仍存活）。
fn wait_pid_gone(pid: u32, budget: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + budget;
    while std::time::Instant::now() < deadline {
        if !pid_alive(pid) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    !pid_alive(pid)
}

/// 多 plan 装置：双 suite workspace + 预置工件源 + 第 2 个执行臂起自旋（落
/// pid）——返回（workspace、marker 路径、pid 落位路径）。
fn two_plan_ws(tag: &str) -> (ChainWs, PathBuf, PathBuf) {
    let ws = ChainWs::new(tag).two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    let pid_file = ws.root().join("plan-pid.txt");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    // 第 1 个执行臂正常退出（marker 落 1 行）→ 第 2 个执行臂自旋挂起
    std::env::set_var("SHIM_SPIN_AFTER", "1");
    std::env::set_var("SHIM_PIDFILE", &pid_file);
    (ws, marker, pid_file)
}

/// 正向（AC-7 / AC-5）：已置位 cancel 的两形态——① 无既有 summary：首个 plan
/// 即以 `fault = Some(Stopped)` 收口（**不 Err**）、`conclusion = Fail` 占位、
/// 四项计数 0、诊断双双空串、零 spawn（marker 零增长）、不写 summary；② 既有
/// summary 新鲜且输入未变：复用门先于 spawn 判定 → 用例照旧 `Ok`（取消不影响
/// 零 spawn 复用语义）。
#[tokio::test]
async fn 已置位cancel_首个plan即stopped且复用门先于spawn判定() {
    // 形态一：无既有 summary → 首个 plan 的 execute_plan 即取消（零 spawn）
    {
        let _window = path_window();
        let ws = ChainWs::new("cancel-pre-fresh");
        let spec_src = ws.root().join("preset-results.txt");
        fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
        let marker = ws.root().join("shim-marker.log");
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        let cancel = foundation::cancel::CancelFlag::never();
        cancel.handle().set();

        let output = ws
            .run_with(cancel)
            .await
            .expect("已置位 cancel 以 fault 收口（不 Err）");
        let ToolStepOutput::TestExecution(outcome) = output else {
            panic!("产出应为 TestExecution 变体");
        };
        assert_eq!(
            outcome.fault,
            Some(RunFault::Stopped),
            "取消 → fault = Stopped（run 收敛 stopped，非 failed）"
        );
        assert_eq!(
            outcome.conclusion,
            TestExecutionConclusion::Fail,
            "fault 面结论取 Fail 占位（不取 Error / Pass）"
        );
        assert_eq!(
            (
                outcome.total,
                outcome.passed,
                outcome.failed,
                outcome.skipped
            ),
            (0, 0, 0, 0),
            "fault 面四项计数全 0（不装配半套计数）"
        );
        assert!(
            outcome.findings_brief.is_empty() && outcome.findings_detail.is_empty(),
            "fault 面诊断双双空串"
        );
        assert!(!outcome.exec_id.is_empty(), "exec_id 照旧回填");
        assert_eq!(
            ws.marker_count(),
            0,
            "首个 plan 入口短路零 spawn（marker 零增长）"
        );
        assert!(
            !ws.reports_dir().join("summary.json").exists(),
            "取消臂不落 summary（半套报告不进复用门）"
        );
    }

    // 形态二：既有新鲜 summary + 输入未变 → 复用分支在 spawn 之前返回 Ok
    {
        let _window = path_window();
        let ws = ChainWs::new("cancel-pre-reuse");
        let spec_src = ws.root().join("preset-results.txt");
        fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
        let marker = ws.root().join("shim-marker.log");
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await.expect("首跑应 Ok");
        let first_ts = ws.summary_timestamp().expect("首跑落 summary");
        assert_eq!(ws.marker_count(), 1, "首跑恰一次执行");

        let cancel = foundation::cancel::CancelFlag::never();
        cancel.handle().set();
        let output = ws
            .run_with(cancel)
            .await
            .expect("复用门先于 spawn 判定 → 已置位 cancel 仍走复用分支");
        let outcome = match output {
            ToolStepOutput::TestExecution(outcome) => outcome,
            other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
        };
        assert_eq!(
            outcome.conclusion,
            TestExecutionConclusion::Pass,
            "复用上次结论（取消未触达 spawn 面）"
        );
        assert_eq!(ws.marker_count(), 1, "零 spawn（marker 计数不增长）");
        assert_eq!(
            ws.summary_timestamp(),
            Some(first_ts),
            "summary 未重写（复用分支）"
        );
    }
}

/// 正向（AC-7 / D14）：多 plan 中途取消——第 1 个 plan 完成后置位取消，第 2 个
/// plan 观测取消 → 整体 `fault = Some(Stopped)`（**不 Err**）、`conclusion =
/// Fail` 占位、零 summary 落盘、第 2 个 plan 进程被回收。
#[tokio::test]
async fn 多plan中途取消_第二plan取消且整体stopped不落summary() {
    let _window = path_window();
    let (ws, marker, pid_file) = two_plan_ws("cancel-multi-plan");
    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    let started = std::time::Instant::now();
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(&ws_root, CHANGE, ReportSlot::Test, cancel, None)
            .await
    });

    // 第 2 个 plan 落 pid（进程已建立且自旋）后置位——此时第 1 个 plan 已完成
    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    handle.set();

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消以 fault 收口（不 Err）");
    let elapsed = started.elapsed();
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "第 2 个 plan 取消 → fault = Stopped、`break` 早停"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论占位 Fail"
    );
    assert_eq!(
        fs::read_to_string(&marker)
            .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
            .unwrap_or(0),
        1,
        "第 1 个 plan 执行完成（marker 1 行）；第 2 个 plan 停在自旋臂（未走到 marker 追加）"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "取消臂不落 summary（不吞成部分结论）"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "第 2 个 plan 进程被回收（pid {pid} 消失——run_shell 杀树生效）"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(30),
        "秒级收敛（实际 {elapsed:?}）"
    );
}

/// 边界（AC-6 逐层下传锚）：**循环内 clone 共享同一原子**——`run → execute →
/// 逐 plan execute_plan(plan, &dir, cancel.clone())` 三层形参皆同一原子；第 1
/// 个 plan 完成后置位，第 2 个 plan 的 `exec::run_shell` 观测到置位并杀树。若
/// 任一层退化为重新铸造（`never()`），第 2 个 plan 将不受置位影响（自旋进程
/// 存活、用例挂死）——故 pid 消失 + 秒级收敛即「同一原子跨 plan 可见」的行为面
/// 证据。
#[tokio::test]
async fn 循环内clone共享原子_置位在第二plan链尾可见() {
    let _window = path_window();
    let (ws, _marker, pid_file) = two_plan_ws("cancel-clone-identity");
    let cancel = foundation::cancel::CancelFlag::never();
    let probe = cancel.clone();
    let handle = cancel.handle();
    let started = std::time::Instant::now();
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(&ws_root, CHANGE, ReportSlot::Test, cancel, None)
            .await
    });

    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;
    handle.set();

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消以 fault 收口（不 Err）");
    let elapsed = started.elapsed();
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "链尾执行体观测到置位 → fault = Stopped"
    );
    assert!(probe.is_set(), "置位对外部 clone 可见（同一原子）");
    assert!(
        elapsed < std::time::Duration::from_secs(30),
        "链尾执行体观测到置位（秒级收敛，实际 {elapsed:?}）"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "第 2 个 plan 的进程被回收（pid {pid} 消失——任一层重新铸造则不会消失）"
    );
}

/// 正向（AC-5 / D14）：多 plan 的 `Environment` **继续**跑余下 plan——两 plan 均
/// 以锁文本 + 非零退出收场（`transient()` 各自 5 次耗尽）→ 两个 plan 都被拉起
/// （marker 2 行，`break` 不发生）、最终 `fault == Some(Environment(..))`（首个）、
/// `conclusion == Fail` 占位、四项计数 0、不写 summary。
#[tokio::test(start_paused = true)]
async fn 多plan环境错误继续跑余下plan() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-env-multi-plan").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    // 前 5 次 spawn（第 1 个 plan 的 5 次尝试）输出锁文本并非零退出 → 第 1 个 plan
    // 瞬态耗尽转 fault；第 6 次 spawn（第 2 个 plan）走绿跑面（拷贝工件 + 零退出）
    std::env::set_var(
        "SHIM_LOCK",
        "error: failed to rename archive file: /t/liba.rlib: os error 32",
    );
    std::env::set_var("SHIM_LOCK_FIRST", "5");
    let lock_count = ws.root().join("shim-lock-count.log");
    std::env::set_var("SHIM_LOCK_COUNT", &lock_count);
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(
                &ws_root,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    });
    advance_until(
        || runner.is_finished(),
        std::time::Duration::from_secs(1),
        std::time::Duration::from_secs(120),
    )
    .await;
    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("环境错误以 fault 收口（不 Err）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let marker_rows = fs::read_to_string(&marker)
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
        .unwrap_or(0);
    // 瞬态锁定面 spawn 记数：第 1 个 plan 5 次尝试（耗尽）；绿跑面 marker 1 行
    //（第 2 个 plan 在 Environment 之后仍被拉起 → `Environment` 不 break）
    let locked_spawns = fs::read_to_string(&lock_count)
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
        .unwrap_or(0);
    assert_eq!(locked_spawns, 5, "第 1 个 plan 恰 5 次尝试（瞬态耗尽）");
    assert_eq!(
        marker_rows, 1,
        "第 2 个 plan 在 Environment 之后仍被拉起（不 break）"
    );

    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!(
            "两个 plan 的环境错误应收口为 Environment fault: {:?}",
            outcome.fault
        );
    };
    assert!(
        text.contains("已自动重试 4 次"),
        "归因文本携重试次数: {text}"
    );
    assert!(
        text.contains("workspace 父目录") && text.contains("逐 worktree"),
        "环境侧指引在案: {text}"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论占位 Fail"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "fault 在位不装配半套计数"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "fault 面不写 summary（半套报告不进复用门）"
    );
    assert!(!outcome.exec_id.is_empty(), "exec_id 照旧回填");
}

// ---------------------------------------------------------------------------
// 单 plan 环境错误上传 / 聚合优先级 / 三 plan 混合（test-design
// 「testexec/mod.rs -> mod_test.rs」用例表：AC-5 组合锚 + D12 / D13 / D14）
// ---------------------------------------------------------------------------

/// 虚拟时钟闸门：以常驻 `spawn_blocking` 任务抑制 tokio 的「空闲即自动推进」
/// （沿 `runner_test` / `static_check_test` 同型装置）。暂停时钟下等待真实子进程
/// 会让虚拟时间成百倍空转；闸门在位时虚拟时间**只**随 [`advance_until`] 前进
/// ——重试慢档（5 / 10 / 20 / 40 s，两轮 150 s）因此不真等。
struct ClockGate {
    release: Option<std::sync::mpsc::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl ClockGate {
    fn new() -> Self {
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let task = tokio::task::spawn_blocking(move || {
            let _ = wait.recv();
        });
        Self {
            release: Some(release),
            task: Some(task),
        }
    }
}

impl Drop for ClockGate {
    fn drop(&mut self) {
        self.release.take();
        self.task.take();
    }
}

/// 推进虚拟时钟直到 `until` 为真（真实时间上界 `real_budget`）：每步推进 `step`
/// 虚拟时间后真实让出 10 ms（子进程排水 / 收尸在真实时间上进行）。
///
/// **`step` 与被等的虚拟时长须同量级**：每轮的真实开销（一次 `spawn_blocking` +
/// 10 ms 睡眠；门禁并发下被放大数倍）是固定的，故轮数（≈ 被等虚拟时长 / `step`）
/// 直接决定真实耗时。小步长等长虚拟段（100 ms 步长等 plan1 的 5 次退避 75 s =
/// 750 轮）会让驱动器自身开销吃穿真实预算，`start_paused` 下表现为「虚拟时钟推进
/// 不动」的假失败——本文件统一取 1 s 步长（75 轮），与 `SUITE_COMMAND_TIMEOUT`
/// 等测量面仍在同量级。
async fn advance_until<F: Fn() -> bool>(
    until: F,
    step: std::time::Duration,
    real_budget: std::time::Duration,
) {
    let deadline = std::time::Instant::now() + real_budget;
    while !until() && std::time::Instant::now() < deadline {
        tokio::time::advance(step).await;
        let _ = tokio::task::spawn_blocking(|| {
            std::thread::sleep(std::time::Duration::from_millis(10))
        })
        .await;
    }
    assert!(
        until(),
        "推进真实预算 {real_budget:?} 后仍未收敛（暂停时钟下虚拟时间不会自行前进）"
    );
}

/// 记账文件行数（shim 逐次追加——spawn 次数观测面）。
fn line_count(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
        .unwrap_or(0)
}

/// 正向（AC-5 组合锚）：**单 plan 的 `Environment` → fault 上传**——单 suite 恒
/// 锁文本（`transient()` 真 5 次耗尽，全链 `execute_plan`）→
/// `TestExecutionOutcome.fault == Some(Environment(text))`（文本含「已自动重试
/// 4 次」与被锁文件原料）、`conclusion == Fail` 占位、四项计数全 0、`findings_*`
/// 空串、`exec_id` 非空、`report_dir` 为本槽位锚点、不写 summary。
#[tokio::test(start_paused = true)]
async fn 单plan环境错误_fault上传与占位装配() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-env-single-plan");
    let unused_src = ws.root().join("unused-results.txt");
    let lock_count = ws.root().join("shim-lock-count.log");
    set_shim_env(&unused_src, &ws.results_dest(), None, None);
    std::env::set_var(
        "SHIM_LOCK",
        "error: failed to rename archive file: /t/liba.rlib: os error 32",
    );
    std::env::set_var("SHIM_LOCK_FIRST", "9");
    std::env::set_var("SHIM_LOCK_COUNT", &lock_count);
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(
                &ws_root,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    });
    advance_until(
        || runner.is_finished(),
        std::time::Duration::from_secs(1),
        std::time::Duration::from_secs(120),
    )
    .await;
    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("环境错误以 fault 收口（不 Err）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!(
            "单 plan 环境错误应收口为 Environment fault: {:?}",
            outcome.fault
        );
    };
    assert!(
        text.contains("已自动重试 4 次"),
        "归因文本携重试次数（attempts - 1 = 4）: {text}"
    );
    assert!(
        text.contains("liba.rlib"),
        "被锁文件原料在案（lockprobe 解析命中）: {text}"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论取 Fail 占位（不取 Error / Pass）"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "fault 面四项计数全 0（不装配半套计数）"
    );
    assert!(
        outcome.findings_brief.is_empty() && outcome.findings_detail.is_empty(),
        "fault 面诊断双双空串"
    );
    assert!(!outcome.exec_id.is_empty(), "exec_id 照旧回填");
    assert_eq!(
        outcome.report_dir,
        to_posix(&ws.reports_dir()),
        "report_dir 为本槽位锚点（不因 fault 面漂移）"
    );
    assert_eq!(
        line_count(&lock_count),
        5,
        "单 plan 恰 5 次尝试（瞬态策略上限，不再增长）"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "fault 面不写 summary（半套报告不进复用门）"
    );
}

/// 正向（AC-5 / D13）：**不写 summary → 复用门未命中而重跑**——同输入连续两次
/// `run`（每跑 5 次瞬态耗尽）：两次均 `fault = Some(Environment(..))`、
/// `<report_dir>/summary.json` 恒不存在（坏 plan 不被当权威永久复用）、第二次
/// 仍真 spawn（记账 5 → 10）。
#[tokio::test(start_paused = true)]
async fn 单plan环境错误_不写summary且重跑不复用() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-env-no-summary");
    let unused_src = ws.root().join("unused-results.txt");
    let lock_count = ws.root().join("shim-lock-count.log");
    set_shim_env(&unused_src, &ws.results_dest(), None, None);
    std::env::set_var(
        "SHIM_LOCK",
        "error: failed to rename archive file: /t/liba.rlib: os error 32",
    );
    std::env::set_var("SHIM_LOCK_FIRST", "99");
    std::env::set_var("SHIM_LOCK_COUNT", &lock_count);
    ws.prepend_path();

    for round in 1..=2usize {
        let ws_root = ws.root_str();
        let runner = tokio::spawn(async move {
            ProcessTestExecution::new()
                .run(
                    &ws_root,
                    CHANGE,
                    ReportSlot::Test,
                    foundation::cancel::CancelFlag::never(),
                    None,
                )
                .await
        });
        advance_until(
            || runner.is_finished(),
            std::time::Duration::from_secs(1),
            std::time::Duration::from_secs(120),
        )
        .await;
        let output = runner
            .await
            .expect("run 任务应正常结束")
            .expect("环境错误以 fault 收口（不 Err）");

        let ToolStepOutput::TestExecution(outcome) = output else {
            panic!("产出应为 TestExecution 变体");
        };
        assert!(
            matches!(outcome.fault, Some(RunFault::Environment(_))),
            "第 {round} 跑仍收口为 Environment fault: {:?}",
            outcome.fault
        );
        assert!(
            !ws.reports_dir().join("summary.json").exists(),
            "第 {round} 跑不写 summary（无 summary 可复用）"
        );
        assert_eq!(
            line_count(&lock_count),
            round * 5,
            "第 {round} 跑真 spawn（复用门未命中 → 重跑坏 plan，不永久复用）"
        );
    }
}

/// 边界（D14）：**`Stopped` 优先于 `Environment`**——两 plan：plan1 恒锁耗尽收
/// `Environment`、plan2 自旋后置位取消收 `Stopped` → 最终 `fault == Some(Stopped)`
/// （优先级规则可观测，非「首个胜出」）、`conclusion` 占位 `Fail`、不写 summary、
/// plan2 进程被回收。
#[tokio::test(start_paused = true)]
async fn stopped优先于environment_环境错误后取消收口stopped() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-stopped-priority").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    let pid_file = ws.root().join("plan-pid.txt");
    let lock_count = ws.root().join("shim-lock-count.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    // plan1（app）：前 5 次 spawn 恒锁文本（瞬态耗尽 → Environment）；
    // plan2（app2）：锁计数已满 → 走自旋臂（落 pid 后挂起，等取消）
    std::env::set_var(
        "SHIM_LOCK",
        "error: failed to rename archive file: /t/liba.rlib: os error 32",
    );
    std::env::set_var("SHIM_LOCK_FIRST", "5");
    std::env::set_var("SHIM_LOCK_COUNT", &lock_count);
    std::env::set_var("SHIM_SPIN_AFTER", "0");
    std::env::set_var("SHIM_PIDFILE", &pid_file);

    let cancel = foundation::cancel::CancelFlag::never();
    let handle = cancel.handle();
    let started = std::time::Instant::now();
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(&ws_root, CHANGE, ReportSlot::Test, cancel, None)
            .await
    });

    // 就绪条件取「pid 可读」而非「文件存在」：shim 的 `Set-Content` 先建文件后写
    // 内容，`exists()` 会赢这个竞态，随即 `read_pid` 拿到空内容即 panic。
    advance_until(
        || read_pid(&pid_file).is_some(),
        std::time::Duration::from_secs(1),
        std::time::Duration::from_secs(120),
    )
    .await;
    let pid = read_pid(&pid_file).expect("自旋 shim 应落 pid");
    assert_eq!(line_count(&lock_count), 5, "plan1 已瞬态耗尽（5 次尝试）");
    handle.set();
    // 取消观测是 200 ms 轮询（虚拟时钟）：置位后继续推进，使轮询就绪
    advance_until(
        || runner.is_finished(),
        std::time::Duration::from_secs(1),
        std::time::Duration::from_secs(120),
    )
    .await;

    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("取消以 fault 收口（不 Err）");
    let elapsed = started.elapsed();
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "`Stopped` 优先于首个 `Environment`（聚合规则非「首个胜出」）"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论占位 Fail"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "fault 面四项计数全 0"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "取消臂不写 summary"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "第 2 个 plan 进程被回收（pid {pid} 消失）"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(120),
        "秒级收敛（plan1 的 5 次重试按真实时钟，实际 {elapsed:?}）"
    );
}

/// 边界（D14）：**三 plan 混合面**——plan1（node-test）绿（`sub_report` 入列）、
/// plan2（jest）恒锁耗尽收 `Environment`、plan3（node-test）绿 → `Environment`
/// 不 break（两枚绿 plan 的执行臂记账均在案）、最终 `fault == Some(Environment)`
/// （首个）、`conclusion == Fail` 占位、四项计数 0（`sub_reports` 内部装配不泄漏
/// 到 outcome）、不写 summary / 不落 plan 报告文件。
#[tokio::test(start_paused = true)]
async fn 三plan混合_环境错误在中间继续跑完且计数不泄漏() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-env-three-plan").three_plan_mixed(false);
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    // 一次执行臂双投：plan1（app）与 plan3（app3）各得一枚同源工件
    set_shim_dest_2(&ws.results_dest_third());
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(
                &ws_root,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    });
    advance_until(
        || runner.is_finished(),
        std::time::Duration::from_secs(1),
        std::time::Duration::from_secs(120),
    )
    .await;
    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("环境错误以 fault 收口（不 Err）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        ws.marker_count(),
        2,
        "plan1 与 plan3 均被拉起（Environment 之后仍继续跑完余下 plan）"
    );
    assert_eq!(
        line_count(&ws.npx_attempt_log()),
        5,
        "plan2 恰 5 次尝试（jest 档瞬态耗尽；版本探测臂不计账）"
    );

    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!("混合面应收口为 Environment fault: {:?}", outcome.fault);
    };
    assert!(
        text.contains("已自动重试 4 次"),
        "首个 Environment 的归因文本上传: {text}"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论占位 Fail"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "sub_reports 内部装配不泄漏到 outcome（计数仍 0）"
    );
    assert!(
        outcome.findings_brief.is_empty() && outcome.findings_detail.is_empty(),
        "fault 面诊断双双空串"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "fault 面不写 summary"
    );
    assert!(
        !ws.reports_dir()
            .join("app_node-test")
            .join("report.json")
            .exists(),
        "fault 面不落 plan 报告文件（半套报告不进复用门）"
    );
}

/// 边界（D12）：**`conclusion` 占位不参与门禁**——fault 面直构
/// `TestExecutionOutcome { conclusion: Pass, fault: Some(Environment(..)) }` →
/// 载荷原样携带（本层不做「fault + Pass」纠偏，判定归 `walker.rs` 的 fault 前置
/// 分派）；`conclusion` 三值面零扩展（`as_str` 仍只 `pass` / `fail` / `error`）。
#[test]
fn conclusion占位不参与门禁_直构fault不纠偏() {
    let fault = RunFault::Environment("占用进程：HipsDaemon.exe (pid 1234)".to_owned());
    let outcome = TestExecutionOutcome {
        conclusion: TestExecutionConclusion::Pass,
        total: 3,
        passed: 3,
        failed: 0,
        skipped: 0,
        findings_brief: "全部测试通过且覆盖率达阈值".to_owned(),
        findings_detail: String::new(),
        report_dir: "C:/ws/reports/test".to_owned(),
        exec_id: "exec-direct".to_owned(),
        fault: Some(fault.clone()),
    };
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Pass,
        "本层不纠偏「fault + Pass」（原样携带）"
    );
    assert_eq!(outcome.fault, Some(fault), "fault 载荷逐字携带");
    assert_eq!(
        (
            TestExecutionConclusion::Pass.as_str(),
            TestExecutionConclusion::Fail.as_str(),
            TestExecutionConclusion::Error.as_str()
        ),
        ("pass", "fail", "error"),
        "conclusion 三值面零扩展（无新变体 / 无 fault 专属值）"
    );
}

// ---------------------------------------------------------------------------
// 跨 plan 总预算（AC-6 / D9–D10：`execute(.., total_budget)` 第五参注入）
// ---------------------------------------------------------------------------

/// 正向（AC-6）：`TESTEXEC_TOTAL_BUDGET` 常量锚定——`2400 s`（改值即被击杀），
/// 且大于单 plan 单次尝试预算（1200 s）两倍（留余量）。生产唯一调用方
/// `ProcessTestExecution::run` 传该常量（由 `绿跑全链` 等全链用例表达）。
#[test]
fn 测试执行总预算常量锚定() {
    let budget = TESTEXEC_TOTAL_BUDGET;
    assert_eq!(
        budget,
        std::time::Duration::from_secs(2400),
        "跨 plan 总预算 2400 s"
    );
    assert!(
        budget >= std::time::Duration::from_secs(1200) * 2,
        "预算不小于单 plan 单次尝试预算的两倍（实际 {budget:?}）"
    );
}

/// 跨 plan 总预算档位标定：生产口径预算起点在 `detect` **之前**，逐 suite 版本
/// 探测的 shell spawn 真实耗时直接扣预算余量——门禁全量并发下 detect 实测
/// 2.5–4.6 s，固定 3 / 4 s 档位会被探测吃穿，首个 plan 边界即判超预算（零
/// spawn）。本函数以同 fixture / 同壳 / 同 shim 先实测一次 `detect_plans` 的
/// 耗时，再抬固定余量作预算——预算相对探测耗时留足余量，不随门禁负载翻转。
///
/// 标定经版本探测臂（`--version` 在 shim 层短接）完成：不写 marker / attempt
/// 记账，不扰用例断言面。
fn calibrated_budget(ws: &ChainWs) -> std::time::Duration {
    const DETECT_HEADROOM: std::time::Duration = std::time::Duration::from_secs(5);
    let report = config::load(ws.root());
    let started = std::time::Instant::now();
    super::detect::detect_plans(ws.root(), &report.config.tests).expect("标定 detect 应 Ok");
    started.elapsed() + DETECT_HEADROOM
}

/// shim 睡眠档位（毫秒串）：向整秒取上界 ≥ 标定预算——首个 plan 的真实 sleep
/// 恒越过预算，第二个 plan 边界必越（「余下 plan 零 spawn」不依赖墙钟抖动）。
fn sleep_ms_at_least(budget: std::time::Duration) -> String {
    let secs = budget.as_secs() + u64::from(budget.subsec_nanos() > 0);
    (secs * 1000).to_string()
}

/// 正向（AC-6 组合锚）：超预算余下 plan 零 spawn——两 plan 装置 + 标定档位
/// 预算（[`calibrated_budget`]：detect 实测耗时 + 固定余量），首个 plan 的睡眠
/// 取 [`sleep_ms_at_least`]（≥ 预算）→ 首边界不触发 / 第二边界必越，确定成立 →
/// marker 仅 1 行（余下 plan **零 spawn**）、`fault =
/// Some(Environment(text))` 且 `text` 含「测试执行总时长超预算」与「余下 1 个
/// suite 未执行」、`conclusion == Fail` 占位、四计数 0、诊断双双空串、
/// `report_dir` / `exec_id` 回填、`reports/test` 无 `summary.json`。
#[tokio::test]
async fn 超预算余下plan零spawn() {
    let _window = path_window();
    let ws = ChainWs::new("budget-overrun").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    set_shim_dest_2(&ws.reports_dir().join("app2_node-test").join("results.txt"));
    ws.prepend_path();
    let budget = calibrated_budget(&ws);
    // 首个 plan 的真实 spawn 耗时 ≥ 预算——不依赖时序抖动
    std::env::set_var("SHIM_SLEEP_MS", sleep_ms_at_least(budget));

    let output = execute(
        &ws.root_str(),
        CHANGE,
        ReportSlot::Test,
        foundation::cancel::CancelFlag::never(),
        budget,
        None,
    )
    .await
    .expect("超预算仍 Ok（沿既有 fault 路径收口）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        ws.marker_count(),
        1,
        "余下 1 个 plan 零 spawn（marker 仅 1 行）"
    );
    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!("超预算应产 Environment fault，实际: {:?}", outcome.fault);
    };
    assert!(
        text.contains("测试执行总时长超预算"),
        "fault 文案点名预算: {text}"
    );
    assert!(
        text.contains("余下 1 个 suite 未执行"),
        "fault 文案点名未执行数量: {text}"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论取 Fail 占位"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "fault 面四项计数全 0"
    );
    assert!(
        outcome.findings_brief.is_empty() && outcome.findings_detail.is_empty(),
        "fault 面诊断双双空串"
    );
    assert_eq!(
        outcome.report_dir,
        to_posix(&ws.reports_dir()),
        "report_dir 为本槽位锚点"
    );
    assert!(!outcome.exec_id.is_empty(), "exec_id 照旧回填");
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "预算收口不写 summary（半套报告不进复用门）"
    );

    // 已完成 plan 的工件可回查（工件不删，仅 summary 缺失）
    let first_results = ws.results_dest();
    assert!(
        first_results.exists(),
        "首个 plan 的 results.txt 仍在报告树"
    );
    assert_eq!(
        fs::read_to_string(&first_results).unwrap_or_default(),
        artifact_normalized(),
        "首个 plan 工件内容完整"
    );
    assert!(
        !ws.reports_dir()
            .join("app_node-test")
            .join("report.json")
            .exists(),
        "预算收口不落 plan 子报告"
    );
}

/// 工件文本归一（CRLF / 去尾随空白——shim 拷贝可能引入平台行尾差异）。
fn artifact_normalized() -> String {
    SPEC_OUTPUT
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// 边界：零预算边界——`execute(.., Duration::ZERO)` → 首个 plan 边界即触发
/// （生产常量下 `elapsed ≈ 0 ≪ 2400 s` 恒不触发）：全部 plan 零 spawn（marker
/// 0 行）、`text` 含「余下 N 个 suite 未执行」且 `N == plans.len()`、无 summary、
/// `exec_id` 仍回填（空合并流落空 `.log` 可回查）。
#[tokio::test]
async fn 零预算边界全部plan零spawn() {
    let _window = path_window();
    let ws = ChainWs::new("budget-zero").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    ws.prepend_path();

    let output = execute(
        &ws.root_str(),
        CHANGE,
        ReportSlot::Test,
        foundation::cancel::CancelFlag::never(),
        std::time::Duration::ZERO,
        None,
    )
    .await
    .expect("零预算仍 Ok（fault 收口）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(ws.marker_count(), 0, "全部 plan 零 spawn");
    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!("零预算应产 Environment fault，实际: {:?}", outcome.fault);
    };
    assert!(
        text.contains("余下 2 个 suite 未执行"),
        "N == plans.len()（2）: {text}"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "零预算不写 summary"
    );
    assert!(!outcome.exec_id.is_empty(), "exec_id 仍回填");
    let empty_log = exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id)
        .expect("空合并流落空 .log 可回查");
    assert!(empty_log.is_empty(), "零 spawn → 合并流为空");
}

/// 异常（AC-6）：预算不覆盖既有 `Stopped`——预置 cancel + 标定档位预算
/// （[`calibrated_budget`]，不触发首边界）→ `fault == Some(Stopped)`（不是超预算
/// 文案）；入口短路零 spawn（`Stopped` 面既有 break 先于后续 plan 的预算判定）。
#[tokio::test]
async fn 预算不覆盖既有stopped() {
    let _window = path_window();
    let ws = ChainWs::new("budget-stopped");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    ws.prepend_path();
    let budget = calibrated_budget(&ws);

    let cancel = foundation::cancel::CancelFlag::never();
    cancel.handle().set();
    let output = execute(
        &ws.root_str(),
        CHANGE,
        ReportSlot::Test,
        cancel,
        budget,
        None,
    )
    .await
    .expect("取消以 fault 收口（不 Err）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "`Stopped` 优先于预算文案（既有 fault 不被覆盖）"
    );
    assert_eq!(ws.marker_count(), 0, "入口短路零 spawn");
}

/// jest 档逐次尝试的注入睡眠档位（毫秒串）：整秒向取上界，5 次尝试累计睡眠
/// 恒 ≥ 1.25 × 标定预算（`预算不覆盖既有environment` 的第二 plan 边界必越）。
fn per_attempt_sleep_ms(budget: std::time::Duration) -> String {
    let secs = budget.as_secs() / 4 + 1;
    (secs * 1000).to_string()
}

/// 异常（AC-6 异常臂）：预算不覆盖既有 `Environment`——三 plan 混合装置中 **jest
/// 档打头**（首个 plan 即瞬态耗尽 → `Environment(锁文案)`，`fault.is_none()` 守卫
/// 使其不被随后的预算文案覆盖）+ 标定档位预算（[`calibrated_budget`]，首边界不
/// 越）< jest 档 5 次尝试的注入睡眠（[`per_attempt_sleep_ms`] 累计 ≥ 1.25 倍预算）
/// → 第二 plan 边界必越，余下两个 node-test plan 零 spawn；最终 `fault` 仍为首个
/// `Environment`（文案含锁文本、**不含**「超预算」）。
///
/// **虚拟时钟步长取 250 ms**：`start_paused` 下 `advance_until` 每轮推进 `step`
/// 虚拟时间只真实让出 10 ms，且 `run_shell` 的重试总预算（1500 s，tokio 虚拟
/// 时钟）会被真实睡眠期间的虚拟累积吃穿——1 s 步长时 5 × 2 s 注入睡眠 ≈ 10 s
/// 真实 ≈ 1000 s 虚拟，加上退避与子进程建立开销偶发在第 5 次尝试前早停（实测
/// 4 次即停）。250 ms 步长把累积率降到 1/4，退避 75 s 也仍在 120 s 真实上界内。
#[tokio::test(start_paused = true)]
async fn 预算不覆盖既有environment() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("budget-env").three_plan_mixed(true);
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    let second_results = ws.results_dest_of("app2_node-test");
    set_shim_env(&spec_src, &second_results, Some(&marker), None);
    set_shim_dest_2(&ws.results_dest_third());
    ws.prepend_path();
    let budget = calibrated_budget(&ws);
    std::env::set_var("NPX_SLEEP_MS", per_attempt_sleep_ms(budget));

    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        execute(
            &ws_root,
            CHANGE,
            ReportSlot::Test,
            foundation::cancel::CancelFlag::never(),
            budget,
            None,
        )
        .await
    });
    advance_until(
        || runner.is_finished(),
        std::time::Duration::from_millis(250),
        std::time::Duration::from_secs(120),
    )
    .await;
    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("环境错误以 fault 收口（不 Err）");

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    let Some(RunFault::Environment(text)) = outcome.fault.clone() else {
        panic!("应保持 Environment fault，实际: {:?}", outcome.fault);
    };
    assert!(
        text.contains("os error 32"),
        "既有环境文案（锁文本）在案: {text}"
    );
    assert!(
        !text.contains("超预算"),
        "既有 Environment 不被预算文案覆盖: {text}"
    );
    assert_eq!(line_count(&ws.npx_attempt_log()), 5, "jest 档 5 次尝试");
    assert_eq!(ws.marker_count(), 0, "余下两个 plan 零 spawn（预算收口）");
    assert!(
        !second_results.exists(),
        "第二 plan（app2）工件未产（零 spawn）"
    );
    assert!(
        !ws.results_dest_third().exists(),
        "第三 plan（app3）工件未产（零 spawn）"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "fault 面不写 summary"
    );
}

/// 边界（AC-6 连带 + AC-8）：复用门不进——预算收口后 `reports/test` 无 summary
/// → 同一输入再跑（全预算常量）→ 不复用（marker 增长，重新 spawn）并写 summary。
///
/// 预算档位与睡眠档位同 [`超预算余下plan零spawn`]（标定预算 / 首个 plan 睡眠 ≥
/// 预算）：首边界不越由标定余量保证，第二边界必越由注入睡眠保证。
#[tokio::test]
async fn 预算收口后复用门不进() {
    let _window = path_window();
    let ws = ChainWs::new("budget-reuse").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    set_shim_dest_2(&ws.reports_dir().join("app2_node-test").join("results.txt"));
    ws.prepend_path();
    let budget = calibrated_budget(&ws);
    std::env::set_var("SHIM_SLEEP_MS", sleep_ms_at_least(budget));

    let first = execute(
        &ws.root_str(),
        CHANGE,
        ReportSlot::Test,
        foundation::cancel::CancelFlag::never(),
        budget,
        None,
    )
    .await
    .expect("超预算仍 Ok");
    let ToolStepOutput::TestExecution(first_outcome) = first else {
        panic!("产出应为 TestExecution 变体");
    };
    assert!(
        matches!(first_outcome.fault, Some(RunFault::Environment(_))),
        "第一跑超预算收口为 Environment fault: {:?}",
        first_outcome.fault
    );
    assert_eq!(ws.marker_count(), 1, "第一跑只跑首个 plan");
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "第一跑无 summary（复用门无可复用面）"
    );

    // 第二跑：全预算（生产常量）→ 不复用，重新 spawn 两个 plan 并写 summary
    std::env::remove_var("SHIM_SLEEP_MS");
    let second = execute(
        &ws.root_str(),
        CHANGE,
        ReportSlot::Test,
        foundation::cancel::CancelFlag::never(),
        TESTEXEC_TOTAL_BUDGET,
        None,
    )
    .await
    .expect("全预算应 Ok");
    let ToolStepOutput::TestExecution(second_outcome) = second else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(
        ws.marker_count(),
        3,
        "第二跑真 spawn 两个 plan（1 + 2 行，未复用半套报告）"
    );
    assert_eq!(second_outcome.fault, None, "全预算面无 fault");
    assert_eq!(
        second_outcome.conclusion,
        TestExecutionConclusion::Pass,
        "全预算绿跑结论 Pass"
    );
    assert!(
        ws.reports_dir().join("summary.json").exists(),
        "全预算写 summary（此后可进复用门）"
    );
}

/// 异常（AC-6 端到端 / AC-2 fault 收口）：**单 plan 的执行超时臂**——自旋 shim +
/// 虚拟时钟推进越过 `SUITE_COMMAND_TIMEOUT`（1200 秒）→ `Ok`（**不 Err**）、
/// `fault == Some(Environment("测试命令超时（1200 秒）强制终止"))`、结论取 `Fail`
/// 占位、四项计数 0、`report_dir` / `exec_id` 照旧回填（`fault_outcome` 以**同一
/// id** `commit` 已收字节：`.log` 含该 plan 的分隔头且可回查）、不写 summary、
/// 目标 pid 消失且墙钟不挂死。
#[tokio::test(start_paused = true)]
async fn 单plan执行超时_fault收口且同id记录可回查() {
    let _gate = ClockGate::new();
    let _window = path_window();
    let ws = ChainWs::new("fault-timeout-single-plan");
    let spec_src = ws.root().join("unused-results.txt");
    let marker = ws.root().join("shim-marker.log");
    let pid_file = ws.root().join("plan-pid.txt");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    std::env::set_var("SHIM_SPIN_AFTER", "0");
    std::env::set_var("SHIM_PIDFILE", &pid_file);
    ws.prepend_path();

    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(
                &ws_root,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                None,
            )
            .await
    });
    let pid = wait_pid(&pid_file, std::time::Duration::from_secs(60)).await;

    let started = std::time::Instant::now();
    tokio::time::advance(super::runner::SUITE_COMMAND_TIMEOUT + std::time::Duration::from_secs(60))
        .await;
    let output = runner
        .await
        .expect("run 任务应正常结束")
        .expect("超时以 fault 收口（不 Err）");
    let elapsed = started.elapsed();

    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(
        outcome.fault,
        Some(RunFault::Environment(
            "测试命令超时（1200 秒）强制终止".to_owned()
        )),
        "超时文案逐字由常量拼装且由 fault 承载"
    );
    assert_eq!(
        outcome.conclusion,
        TestExecutionConclusion::Fail,
        "fault 面结论取 Fail 占位"
    );
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (0, 0, 0, 0),
        "fault 面四项计数全 0"
    );
    assert!(!outcome.exec_id.is_empty(), "fault 面仍回填 exec_id");
    assert_eq!(
        outcome.report_dir,
        to_posix(&ws.reports_dir()),
        "report_dir 为本槽位锚点（不因超时漂移）"
    );

    // 同 id 记录可回查：`.log` 保留该 plan 的分隔头（已执行 plan 的元数据面）
    let recorded = exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id)
        .expect("超时臂记录可回查（同 id commit）");
    let text = String::from_utf8_lossy(&recorded).into_owned();
    assert!(
        text.contains("=== plan app_node-test (node-test)"),
        "超时臂 `.log` 仍留 plan 分隔头: {text:?}"
    );
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "超时臂不写 summary（半套报告不进复用门）"
    );
    assert!(
        wait_pid_gone(pid, std::time::Duration::from_secs(15)),
        "超时强杀后目标 pid {pid} 应消失（kill_tree 生效）"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(120),
        "有界收尾不挂死（墙钟 {elapsed:?}）"
    );
}

// ---------------------------------------------------------------------------
// plan 分隔头装配（`push_plan_head`——记录元数据面单点，D10 / D11 / AC-7；
// Mock策略：非 mock——`TestPlan` / `runner::PlanExecution` 结构体字面量直构，
// `argv_len` / `argv_note` 由用例显式给值）
// ---------------------------------------------------------------------------

/// `push_plan_head` 装置：plan 字面量（纯数据；`id` / `framework` / `files` 由
/// 用例给值——头行三字段同源于此）。
fn head_plan(id: &str, framework: &str, files: &[&str]) -> TestPlan {
    TestPlan {
        id: id.to_owned(),
        framework: framework.to_owned(),
        root: "app".to_owned(),
        cwd: PathBuf::from("app"),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        config_args: None,
        shell_template: "run {files}".to_owned(),
        cmd_template: "run {files}".to_owned(),
        coverage_format: CoverageFormat::NodeTest,
        coverage_output: "results.txt",
        results_output: "results.txt",
        results_format: ResultsFormat::NodeSpec,
        omit_files_safe: true,
    }
}

/// `push_plan_head` 装置：执行结果字面量（纯数据；`output` / `argv_len` /
/// `argv_note` 由用例给值）。
fn head_execution(output: &[u8], argv_len: usize, argv_note: Option<&str>) -> PlanExecution {
    PlanExecution {
        exit_code: 0,
        duration_ms: 1.0,
        cases: Vec::new(),
        source_files: Vec::new(),
        measured: None,
        error: None,
        output: output.to_vec(),
        fault: None,
        argv_len,
        argv_note: argv_note.map(str::to_owned),
        notes: Vec::new(),
    }
}

/// 正向：单 plan——写入 `\n=== plan {id} ({framework}) · files={n} · argv={m}
/// 字符 ===\n`，`output` 逐字节紧随其后；头行以换行起手与收尾、恰一行。
#[test]
fn 计划头装配_单plan头行逐字节与正文紧随() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let execution = head_execution(b"shim-stdout-marker\n", 123, None);

    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &execution);
    merged.extend_from_slice(&execution.output);

    assert_eq!(
        String::from_utf8(merged.clone()).expect("UTF-8 记录"),
        "\n=== plan app_node-test (node-test) · files=1 · argv=123 字符 ===\nshim-stdout-marker\n",
        "头行 + 正文逐字节（换行起手、换行收尾）"
    );
    assert_eq!(
        String::from_utf8_lossy(&merged)
            .matches("=== plan ")
            .count(),
        1,
        "单 plan 恰一行头"
    );
    assert!(
        String::from_utf8_lossy(&merged).starts_with('\n'),
        "头以换行起手（与前置正文分段）"
    );
}

/// 正向：多 plan（3 个）——头按推入序（`plans` 迭代序，`BTreeSet` 字典序稳定）
/// 排列、每 plan 恰一行头、各段正文随自身头。
#[test]
fn 计划头装配_多plan按序且各一行头() {
    let cases = [
        ("a_jest", "jest", vec!["src/a.test.ts"]),
        ("b_rust", "rust", Vec::new()),
        ("c_node-test", "node-test", vec!["src/add.test.mjs"]),
    ];
    let mut merged = Vec::new();
    for (index, (id, framework, files)) in cases.iter().enumerate() {
        let plan = head_plan(id, framework, files);
        let execution = head_execution(format!("body-{index}\n").as_bytes(), 100 + index, None);
        push_plan_head(&mut merged, &plan, &execution);
        merged.extend_from_slice(&execution.output);
    }
    let text = String::from_utf8(merged).expect("UTF-8 记录");

    for (index, (id, framework, files)) in cases.iter().enumerate() {
        let head = format!(
            "\n=== plan {id} ({framework}) · files={} · argv={} 字符 ===\nbody-{index}\n",
            files.len(),
            100 + index
        );
        assert!(
            text.contains(&head),
            "第 {index} 段头与自身正文紧邻: {head:?} | {text}"
        );
        assert_eq!(
            text.matches(&format!("=== plan {id} ")).count(),
            1,
            "plan {id} 恰一行头"
        );
    }
    assert_eq!(text.matches("=== plan ").count(), 3, "三 plan 三行头");

    // 头序 = 推入序（第一头在第二头之前、第二在第三之前）
    let order: Vec<usize> = cases
        .iter()
        .map(|(id, _, _)| {
            text.find(&format!("=== plan {id} "))
                .unwrap_or_else(|| panic!("plan {id} 头缺失"))
        })
        .collect();
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "头序严格递增（{order:?}）"
    );
}

/// 正向（表驱动两态）：降级 plan（`argv_note == Some(note)`）→ 头后紧跟
/// `[argv] {note}\n`；非降级 plan（`None`）无 `[argv]` 行（记录零噪声）。
#[test]
fn 计划头装配_降级注行两态() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let note = "展开 8230 字符超平台预算 7000 字符，已降级为框架自发现（1 个测试文件）";

    // 形态一：降级面
    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &head_execution(b"", 8230, Some(note)));
    let text = String::from_utf8(merged).expect("UTF-8 记录");
    assert_eq!(
        text,
        format!(
            "\n=== plan app_node-test (node-test) · files=1 · argv=8230 字符 ===\n[argv] {note}\n"
        ),
        "降级注行紧随风头（头 + [argv] 两行）"
    );
    assert_eq!(text.matches("[argv] ").count(), 1, "[argv] 行恰一行");
    assert!(
        text.find("[argv] ").expect("[argv] 行在案") > text.find("=== plan ").expect("头在案"),
        "[argv] 行在头之后（先头后注）"
    );

    // 形态二：未降级面
    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &head_execution(b"", 4527, None));
    let text = String::from_utf8(merged).expect("UTF-8 记录");
    assert_eq!(
        text, "\n=== plan app_node-test (node-test) · files=1 · argv=4527 字符 ===\n",
        "未降级 → 记录仅头行"
    );
    assert!(!text.contains("[argv] "), "未降级零 [argv] 行: {text}");
}

/// 边界（表驱动两形态）：`output` 空（fault 拒绝臂 / 零输出的已执行 plan）→
/// 记录**仅头**（含可选 `[argv]` 行）、非空且可回查；多 plan 全空 → 记录 = 头
/// 序列（非空、序稳定）。
#[test]
fn 计划头装配_空输出仅头非空可回查() {
    // 形态一：单 plan 空输出（拒绝臂口径）
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &head_execution(b"", 8000, None));
    assert!(!merged.is_empty(), "空输出仍留头（被拒绝的展开长度可回查）");
    assert!(
        String::from_utf8_lossy(&merged).contains("argv=8000 字符"),
        "拒绝臂长度在案: {:?}",
        String::from_utf8_lossy(&merged)
    );

    // 形态二：三 plan 全空输出（fault 面的「仅头序列」形态）
    let mut merged = Vec::new();
    for (index, id) in ["a_jest", "b_rust", "c_node-test"].iter().enumerate() {
        let plan = head_plan(id, "node-test", &["src/x.test.mjs"]);
        push_plan_head(&mut merged, &plan, &head_execution(b"", index, None));
    }
    let text = String::from_utf8(merged).expect("UTF-8 记录");
    assert_eq!(text.matches("=== plan ").count(), 3, "头序列三行");
    assert_eq!(text.matches('\n').count(), 6, "每头一行 + 起手换行各一");
    assert!(
        !text.contains("shim-stdout-marker"),
        "空输出面无脚本正文: {text}"
    );
}

/// 边界：`plan.files == []`（rust 档）与 `argv_len == 0` → 头格式仍逐字
/// （`files=0 · argv=0 字符`），零字段省略。
#[test]
fn 计划头装配_零文件零长度仍逐字() {
    let plan = head_plan("crates_rust", "rust", &[]);
    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &head_execution(b"", 0, None));

    assert_eq!(
        String::from_utf8(merged).expect("UTF-8 记录"),
        "\n=== plan crates_rust (rust) · files=0 · argv=0 字符 ===\n",
        "零文件 / 零长度逐字（零值不省略字段）"
    );
}

/// 边界（表驱动）：非 ASCII `id` / `framework`（中文 root 推导 id）与超长
/// `note`（>1000 字符）→ 逐字节 UTF-8 写入、记录面不截断、不 panic。
#[test]
fn 计划头装配_非ascii与超长注不截断() {
    let note_body = "降级".repeat(600); // 1200 字符（> 1000）
    let plan = head_plan("根目录_node-test", "中文框架", &["src/名称.test.mjs"]);
    let mut merged = Vec::new();
    let execution = head_execution("正文".as_bytes(), 8230, Some(&note_body));
    push_plan_head(&mut merged, &plan, &execution);
    merged.extend_from_slice(&execution.output);

    let text = String::from_utf8(merged.clone()).expect("逐字节 UTF-8（不切碎多字节）");
    assert!(
        text.contains("=== plan 根目录_node-test (中文框架) · files=1 · argv=8230 字符 ==="),
        "非 ASCII id / framework 逐字: {text}"
    );
    assert!(
        text.contains(&format!("[argv] {note_body}")),
        "超长注全量在案（不截断）"
    );
    assert_eq!(
        merged.len(),
        "\n=== plan 根目录_node-test (中文框架) · files=1 · argv=8230 字符 ===\n".len()
            + "[argv] ".len()
            + note_body.len()
            + "\n".len()
            + "正文".len(),
        "字节长度 == 头 + [argv] 行 + 正文（多字节按 UTF-8 字节计）"
    );
}

/// 边界：头行分隔符字面口径——分隔符为 ` · `（U+00B7 MIDDLE DOT，非 ASCII
/// `|` / 连字符）；`files=` / `argv=` 为十进制整数。
#[test]
fn 计划头装配_分隔符为中间点且数值十进制() {
    let plan = head_plan("app_node-test", "node-test", &["a", "b"]);
    let mut merged = Vec::new();
    push_plan_head(&mut merged, &plan, &head_execution(b"", 7001, None));
    let text = String::from_utf8(merged).expect("UTF-8 记录");

    assert!(
        text.contains(" · "),
        "分隔符为 ` · `（U+00B7 两侧空格）: {text}"
    );
    assert!(text.contains('\u{00B7}'), "分隔符码点为 U+00B7: {text:?}");
    for wrong in [" | ", " - ", " – ", " — ", "•", "*"] {
        assert!(!text.contains(wrong), "不得用 {wrong:?} 作分隔符: {text}");
    }
    assert!(
        text.contains("files=2") && text.contains("argv=7001 字符"),
        "两数值十进制逐字（无 0x / 无千分位）: {text}"
    );
    assert!(
        !text.contains("files=0x") && !text.contains("7_001") && !text.contains("7,001"),
        "十进制整数面无其他进制 / 分隔: {text}"
    );
}

/// 正向（留痕三数一致）：头中 `files=` 来自 `plan.files.len()`、`argv=` 来自
/// `execution.argv_len`——两值互不推导（各自单源，表驱动两形态），与
/// `expand_template` / `decide_argv` 同口径。
#[test]
fn 计划头装配_三数各自单源() {
    let cases: [(&str, &str, Vec<&str>, usize); 2] = [
        ("it_node-test", "node-test", vec!["src/a.test.mjs"], 4527),
        ("it_rust", "rust", Vec::new(), 7000),
    ];
    for (id, framework, files, argv_len) in cases {
        let plan = head_plan(id, framework, &files);
        let mut merged = Vec::new();
        push_plan_head(&mut merged, &plan, &head_execution(b"", argv_len, None));
        let text = String::from_utf8(merged).expect("UTF-8 记录");

        assert!(
            text.contains(&format!(
                "files={} · argv={argv_len} 字符 ===",
                plan.files.len()
            )),
            "files 取 plan.files.len()、argv 取 execution.argv_len（{id}），实际: {text}"
        );
        assert_eq!(
            plan.files.len(),
            files.len(),
            "files= 与清单长度同源（{id}）"
        );
    }
}

/// 异常（结构性断言，AC-3 / AC-7）：降级 plan（`argv_note == Some(…)`、
/// `error == None`）→ `SubReport.findings == None`；`summary.findings` 不含降级
/// 注文本、`conclusion` 仍 `Pass`（降级说明只走记录通路，MUST NOT 进 findings
/// ——findings 非空 + failed 0 会被判成 execution_error，绿跑翻红）。
#[test]
fn 子报告findings_降级注零注入且结论仍pass() {
    let note = "展开 8230 字符超平台预算 7000 字符，已降级为框架自发现（1 个测试文件）";
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let mut execution = head_execution(b"", 8230, Some(note));
    // 覆盖面按绿跑形态给值（逐 suite 判定 pass）：本用例判据是降级注不入
    // findings、结论仍 Pass——采集面缺失另由缺采集链级用例承载
    execution.measured = Some(CoverageMeasured {
        lines: Some(90.0),
        branches: Some(80.0),
        functions: Some(85.0),
    });
    execution.cases = vec![TestCaseResult {
        name: "adds numbers".to_owned(),
        file: Some("src/add.test.mjs".to_owned()),
        duration_ms: None,
        status: TestCaseStatus::Passed,
        line: None,
        error_type: None,
        error_message: None,
        stack_trace: None,
    }];

    let sub = build_sub_report(&plan, execution, &[]);
    assert_eq!(
        sub.findings, None,
        "降级面零 findings 注入（note 不走 findings 通路）"
    );
    assert_eq!(sub.error_cases.len(), 0, "绿跑零失败用例");
    assert_eq!(
        (sub.summary.total, sub.summary.failed),
        (1, 0),
        "一用例零失败"
    );

    let summary = checks::build_summary_report(
        std::slice::from_ref(&sub),
        "desktop change run: test-execution gate",
        time::OffsetDateTime::now_utc(),
    );
    assert_eq!(
        summary.conclusion,
        Conclusion::Pass,
        "降级不改变结论（绿跑仍 Pass）"
    );
    let findings_text = summary
        .findings
        .as_ref()
        .map(|items| items.join("\n"))
        .unwrap_or_default();
    assert!(
        !findings_text.contains("已降级为框架自发现") && !findings_text.contains("展开 8230 字符"),
        "summary.findings 不含降级注文本（降级说明只进记录头），实际: {findings_text:?}"
    );
    let diagnoses = checks::diagnose_findings(&summary);
    assert!(
        !diagnoses
            .iter()
            .any(|item| item.contains("降级为框架自发现") || item.contains("[argv]")),
        "诊断面不含降级注（结构性不可达，非纪律），实际: {diagnoses:?}"
    );
}

/// 回归（边界）：真红 plan（`error == Some(…)`）+ `argv_note == None` →
/// `findings` 仍为该错误（零改注入面，既有语义不回退）。
#[test]
fn 子报告findings_真红plan错误面不回退() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let mut execution = head_execution(b"", 4527, None);
    execution.exit_code = 1;
    execution.error = Some("结果工件缺失: results.txt".to_owned());
    execution.cases = vec![failed_case("adds numbers", "expected 1 to be 2")];

    let sub = build_sub_report(&plan, execution, &[]);
    assert_eq!(
        sub.findings,
        Some(vec!["结果工件缺失: results.txt".to_owned()]),
        "真红 error 面逐字进 findings（未被 argv_note 面替换）"
    );
    assert_eq!(sub.summary.failed, 1, "失败用例计数在案");

    let summary = checks::build_summary_report(
        std::slice::from_ref(&sub),
        "desktop change run: test-execution gate",
        time::OffsetDateTime::now_utc(),
    );
    assert_ne!(
        summary.conclusion,
        Conclusion::Pass,
        "真红结论不取 Pass（findings 注入面零改）"
    );
    assert!(
        !summary
            .findings
            .as_ref()
            .map(|items| items.join("\n"))
            .unwrap_or_default()
            .contains("[argv]"),
        "findings 不含记录头元数据行"
    );
}

// ---------------------------------------------------------------------------
// 记录聚合面（`execute` 全链：先写头再拼 output、每已执行 plan 恰一行头、
// fault 在位亦写头——Mock策略：文件系统 / 记录单点不 mock，子进程走既有 node
// shim，`exec_id` 回查即被测语义）
// ---------------------------------------------------------------------------

/// node-test 注册表模板（与 detect `REGISTRY` 逐字同串——`argv=` 口径的独立
/// 构造面：头中数字须等于该模板按 `expand_template` 规则展开后的字符数）。
const NODE_TEST_TEMPLATE: &str = "node --test --experimental-test-coverage --test-reporter=spec --test-reporter-destination=\"{results_file}\" {files}";

/// 正向（AC-7）：全链两 plan——记录以第一 plan 头起手、两 plan 头按 plan 序
/// 排列、**去掉头与 `[argv]` 行后正文与脚本输出逐字节一致**（plan 序保序）。
#[tokio::test]
async fn 记录聚合面_两头起手且去头后正文逐字节一致() {
    let ws = ChainWs::new("head-two-plan").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    // 第 2 个 plan 的报告目录预建：`SHIM_DEST_2` 在第 1 个 plan 执行期即被拷贝
    // （此刻第 2 个 plan 的目录尚未由 `execute_plan` 创建）——预建使该次拷贝
    // 不产 stderr 噪声（正文逐字节断言面不被壳侧噪音污染）
    fs::create_dir_all(ws.reports_dir().join("app2_node-test")).expect("预建第二 plan 报告目录");
    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        set_shim_dest_2(&ws.reports_dir().join("app2_node-test").join("results.txt"));
        ws.run().await
    }
    .expect("双 plan 全链应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(ws.marker_count(), 2, "两 plan 各一次执行");

    let recorded = exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("记录可回查");
    let text = String::from_utf8_lossy(&recorded).into_owned();

    assert!(
        text.starts_with("\n=== plan app_node-test (node-test) · files=1 · argv="),
        "记录以第一 plan 头起手: {text:?}"
    );
    assert_eq!(
        text.matches("=== plan ").count(),
        2,
        "两已执行 plan 恰两行头"
    );
    let first = text.find("=== plan app_node-test ").expect("第一头在案");
    let second = text.find("=== plan app2_node-test ").expect("第二头在案");
    assert!(
        first < second,
        "头按 plan 迭代序（字典序稳定）排列（{first} < {second}）"
    );

    // 去头（含可选 `[argv]` 行）→ 正文 = 各 plan 脚本输出按序拼接
    let body: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("=== plan ") && !line.starts_with("[argv] "))
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(
        body,
        vec!["shim-stdout-marker", "shim-stdout-marker"],
        "去头后正文与脚本真实输出逐字节一致、plan 序保序（实际: {text:?}）"
    );
    assert!(!text.contains("[argv] "), "未降级面零 [argv] 行: {text:?}");
}

/// 正向：留痕三数一致——头中 `files=` 等于 detect 出的清单长度、`argv=` 等于
/// `WithFiles` 展开字符数（与 `expand_template` / `decide_argv` 同口径的独立
/// 构造）；未超预算面零 `[argv]` 行。
#[tokio::test]
async fn 记录聚合面_头中files与argv与展开同口径() {
    let ws = ChainWs::new("head-numbers");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("单 plan 全链应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    let recorded = exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("记录可回查");
    let text = String::from_utf8_lossy(&recorded).into_owned();
    let head = text
        .lines()
        .find(|line| line.starts_with("=== plan app_node-test "))
        .unwrap_or_else(|| panic!("plan 头缺失: {text:?}"));

    // files= 与 fixture 树命中清单同源（app/src/add.test.mjs 一枚）
    assert!(
        head.contains("(node-test) · files=1 · argv="),
        "files= 等于 plan.files.len()（fixture 树单文件）: {head}"
    );

    // argv= 与展开字符数同口径（独立构造：注册表模板 + 同展开规则）
    let results_file = to_posix(&ws.reports_dir().join("app_node-test").join("results.txt"));
    let expanded_len = NODE_TEST_TEMPLATE
        .replace("{results_file}", &results_file)
        .replace("{files}", "src/add.test.mjs")
        .chars()
        .count();
    assert!(
        head.contains(&format!("argv={expanded_len} 字符 ===")),
        "argv= 等于 WithFiles 展开字符数（期望 {expanded_len}），实际头: {head}"
    );
    assert!(
        expanded_len < 7000,
        "fixture 展开远低于预算（Keep 臂——零降级前提）"
    );
    assert!(!text.contains("[argv] "), "Keep 臂零降级注行: {text:?}");
}

/// 异常：fault 收口路径（`fault_outcome`）——该 plan 的头仍在记录中（展开长度
/// 可回查）、记录正文除头外为空（进程未拉起）、summary / 子报告零落盘。
#[tokio::test]
async fn 记录聚合面_fault收口仍留头且零报告落盘() {
    let _window = path_window();
    let ws = ChainWs::new("head-fault-cancel");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);

    let cancel = foundation::cancel::CancelFlag::never();
    cancel.handle().set();
    let output = ws.run_with(cancel).await.expect("fault 收口（不 Err）");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(outcome.fault, Some(RunFault::Stopped), "取消 → fault");

    let recorded =
        exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("fault 面记录可回查");
    let text = String::from_utf8_lossy(&recorded).into_owned();
    assert!(
        text.starts_with("\n=== plan app_node-test (node-test) · files=1 · argv="),
        "fault 面仍写头（该 plan 的展开长度可回查）: {text:?}"
    );
    assert_eq!(text.matches("=== plan ").count(), 1, "单 plan 单头");
    let body: Vec<&str> = text
        .lines()
        .filter(|line| !line.starts_with("=== plan ") && !line.starts_with("[argv] "))
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert!(
        body.is_empty(),
        "进程未拉起 → 记录除头外无正文（实际: {text:?}）"
    );
    assert_eq!(ws.marker_count(), 0, "入口短路零 spawn");
    assert!(
        !ws.reports_dir().join("summary.json").exists(),
        "fault 面不写 summary（半套报告不进复用门）"
    );
    assert!(
        !ws.reports_dir()
            .join("app_node-test")
            .join("report.json")
            .exists(),
        "fault 面零子报告落盘"
    );
}

// ---------------------------------------------------------------------------
// archi 槽位守卫（D19 / AC-14）：test-execution runner 同式拒收
// ---------------------------------------------------------------------------

/// 异常（D19）：`ReportSlot::Archi` → `Err`，文案含槽位词与归属方；守卫先于
/// detect（空 tempdir 无任何项目清单，仍返槽位 `Err` 而非 detect 错）。
#[tokio::test]
#[allow(non_snake_case)]
async fn archi槽位显式Err先于detect() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path().to_string_lossy().into_owned();
    let error = ProcessTestExecution::new()
        .run(
            &root,
            "demo",
            ReportSlot::Archi,
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
        .expect_err("checks 域 MUST NOT 接受 archi 槽位");
    assert!(
        error.contains("archi") && error.contains("架构门禁"),
        "文案含槽位词与归属方：{error}"
    );
}

/// 边界：幂等 + 零写盘 + 槽位隔离（`reports/archi` 零创建，`reports/test` /
/// `reports/baseline` 零变化）。
#[tokio::test]
#[allow(non_snake_case)]
async fn archi槽位守卫幂等且零写盘() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path().to_string_lossy().into_owned();
    let before = fs::read_dir(temp.path())
        .expect("读目录失败")
        .flatten()
        .count();
    let first = ProcessTestExecution::new()
        .run(
            &root,
            "demo",
            ReportSlot::Archi,
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
        .expect_err("拒收");
    let second = ProcessTestExecution::new()
        .run(
            &root,
            "demo",
            ReportSlot::Archi,
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await
        .expect_err("拒收");
    assert_eq!(first, second, "幂等：两次文案逐字相等");
    assert_eq!(
        fs::read_dir(temp.path())
            .expect("读目录失败")
            .flatten()
            .count(),
        before,
        "零写盘：根目录条目数不变"
    );
    assert!(!temp.path().join("openspec").exists(), "零报告目录创建");
}

/// 边界：零 spawn——`PATH` 隔离窗口（清空，任何外部程序不可达）下 `Archi` 槽位
/// 仍返回槽位 `Err`（守卫先于执行链，不进入计划执行，也不短路成 detect /
/// spawn 类错误）。
#[tokio::test]
#[allow(non_snake_case)]
async fn archi槽位零spawn_PATH隔离仍返槽位err() {
    let window = PathWindowGuard::enter();
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path().to_string_lossy().into_owned();
    std::env::set_var("PATH", "");

    let result = ProcessTestExecution::new()
        .run(
            &root,
            "demo",
            ReportSlot::Archi,
            foundation::cancel::CancelFlag::never(),
            None,
        )
        .await;
    drop(window);

    let error = result.expect_err("PATH 隔离下仍应返回槽位 Err");
    assert!(
        error.contains("archi") && error.contains("架构门禁"),
        "文案仍为槽位归属（守卫先于执行链）：{error}"
    );
    assert!(
        !error.contains("未识别项目") && !error.contains("拉起失败") && !error.contains("不可达"),
        "不因 PATH 隔离短路成 detect / spawn 类错误：{error}"
    );
    assert!(
        !temp.path().join("openspec").exists(),
        "零 spawn ⇒ 零报告目录创建"
    );
}

// ---------------------------------------------------------------------------
// 运行中记录链与命令 sidecar（change-detail-live-stdout，AC-1 / AC-2 / AC-3）
//
// 被测面：`ProcessTestExecution::execute` 的记录链——`detect` 成功之后、复用门
// 判定之前 `begin`（detect `Err` 零孤儿空记录）；逐 plan spawn 前写一段
// `\n=== plan <id> · <framework> ===\n<command>\n` 到 `.cmd`（命令文本**不进**
// `.log`）；三分支（复用门 / fault / 正常）各以同 id `commit(&merged_output)`。
//
// Mock 策略（见 test-design 本节 Mock策略表）：真实 tempdir + 真实
// `.dev-team/config.json`（`tests` 清单）+ 真实平台 shim（`set_shim_env` 既有
// 装配）+ 既有 `PathWindowGuard`；`exec` 三件真实组合（不替身化）。
// ---------------------------------------------------------------------------

/// change 目录（`read_exec_command_in` / `exec_output_log_path_in` 的入参锚）。
fn change_dir_of(w: &ChainWs) -> PathBuf {
    foundation::layout::resolve(w.root())
        .changes_root
        .join(CHANGE)
}

/// 输出记录目录（`reports/test/exec-outputs`）。
fn exec_output_dir(w: &ChainWs) -> PathBuf {
    w.reports_dir().join("exec-outputs")
}

/// 目录条目名集合（升序）。
fn dir_entry_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|reader| {
            reader
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// 正向：`.cmd` 含两段、各以 `=== plan <id> · <framework> ===` 起手并紧随展开后
/// 的命令（段序 == plan 序，AC-3）。
#[tokio::test]
async fn 命令sidecar_两plan各一段且段序等于plan序() {
    let ws = ChainWs::new("sidecar-two-plan").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let dest_second = ws.reports_dir().join("app2_node-test").join("results.txt");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        set_shim_dest_2(&dest_second);
        ws.run().await
    }
    .expect("双 plan 应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let command = exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id)
        .expect("两 plan 各 spawn ⇒ sidecar 在案");
    let heads: Vec<&str> = command
        .lines()
        .filter(|line| line.starts_with("=== plan "))
        .collect();
    assert_eq!(heads.len(), 2, "两段 plan 头: {command:?}");
    assert_eq!(heads[0], "=== plan app_node-test · node-test ===");
    assert_eq!(heads[1], "=== plan app2_node-test · node-test ===");
    assert!(
        heads[0].len() < command.len(),
        "段头之后紧随展开后的命令: {command:?}"
    );
    // 段格式：段头以单个换行起手（`\n=== plan`），段间无多余空行
    assert!(
        command.starts_with("\n=== plan "),
        "首段以换行起手（生产侧格式单点）: {command:?}"
    );
    assert!(!command.contains("\n\n\n"), "段间无多余空行: {command:?}");
}

/// 正向：`.cmd` 含两 plan 段而 `.log` **不含**命令文本——内容仍是脚本真实输出
/// （含 plan 分隔头与 `[argv]` 行，去掉后与脚本输出一致）。
#[tokio::test]
async fn 命令sidecar_命令文本不进log内容面() {
    let ws = ChainWs::new("sidecar-log-split");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let command =
        exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id).expect("sidecar 在案");
    let log = String::from_utf8_lossy(
        &exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("记录可读"),
    )
    .into_owned();

    assert!(
        log.contains("shim-stdout-marker"),
        "记录内容仍是脚本真实输出: {log:?}"
    );
    // 命令串里的 node 调用行不得出现在 .log（命令只进 sidecar）
    let spawn_line = command
        .lines()
        .find(|line| line.contains("node") && line.contains("test"))
        .unwrap_or_else(|| panic!("sidecar 应含展开后的命令行: {command:?}"));
    assert!(
        !log.contains(spawn_line.trim()),
        "命令文本不进 .log（内容口径零变）:\ncmd={spawn_line:?}\nlog={log:?}"
    );
    // plan 分隔头属元数据面（非命令文本）：`.log` 面的分隔头形态为
    // `=== plan <id> (<framework>) · files=N · argv=N 字符 ===`
    assert!(
        log.contains("=== plan app_node-test (node-test)"),
        "plan 分隔头在 .log: {log:?}"
    );
    assert!(log.contains("argv="), "argv 长度留痕在 .log: {log:?}");
    // `.log` 的分隔头形态与 `.cmd` 的段头形态可辨（命令段头带 `·` 分隔）
    assert!(
        !log.contains("· node-test ==="),
        "命令段头形态不进 .log: {log:?}"
    );
}

/// 正向：运行中读取——进程未结束时 `.log` 已存在，执行结束后同 id 覆盖为
/// `merged_output`（同 id 收口，AC-1 / AC-2）。
#[tokio::test]
async fn 运行中记录_同id收口且执行后内容生长() {
    let ws = ChainWs::new("sidecar-live");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let dest = ws.results_dest();

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &dest,
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    // 收口后落点与引用同名同目录（同 id 收口的物理载体）
    assert_eq!(
        exec::exec_output_log_path_in(&change_dir_of(&ws), &outcome.exec_id).expect("派生路径命中"),
        exec_output_dir(&ws).join(format!("{}.log", outcome.exec_id)),
        "引用指向的 .log 与布局派生同值"
    );
    let files = dir_entry_names(&exec_output_dir(&ws));
    assert!(
        files.contains(&format!("{}.log", outcome.exec_id)),
        "记录 .log 在场: {files:?}"
    );
    assert!(
        files.contains(&format!("{}.cmd", outcome.exec_id)),
        "命令 sidecar 在场: {files:?}"
    );
    let log = fs::read(exec_output_dir(&ws).join(format!("{}.log", outcome.exec_id)))
        .expect("读收口内容");
    assert!(
        !log.is_empty(),
        "执行面有输出 ⇒ 权威内容非空（覆盖 live 交错流）"
    );
}

/// 正向（AC-1 / AC-2）：**运行中读取**——两 plan 面，第一个 plan 输出后、第二个
/// plan 未开始时读 `.log` → 已含第一段输出（含 plan 分隔头）；执行结束后再读 →
/// 内容生长且 `exec_id` 不变（同 id 收口覆盖为 `merged_output`）。
///
/// 时序构造：`SHIM_SLEEP_AFTER=1` 使第二个执行臂（plan2）在 sleep 窗口内保持存活，
/// 而 plan1 已把 marker 落 1 行 ⇒ plan1 的输出已进 `.log`、plan2 尚未产出；用例在
/// 该窗口内取 `exec_id`（经 `OutputRefSink` 上抛，进程未结束时即已可见）并读盘。
#[tokio::test]
async fn 运行中读取_第二plan未开始时已含第一段输出() {
    let _window = path_window();
    let ws = ChainWs::new("sidecar-live-read").two_plan();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");
    // 第二 plan 的报告目录预建（plan1 执行期即被 `SHIM_DEST_2` 拷贝）
    fs::create_dir_all(ws.reports_dir().join("app2_node-test")).expect("预建第二 plan 报告目录");
    set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
    set_shim_dest_2(&ws.reports_dir().join("app2_node-test").join("results.txt"));
    // plan2 的执行臂在 2 s 睡眠窗口内保持存活（plan1 已落 marker 行）
    std::env::set_var("SHIM_SLEEP_AFTER", "1");
    std::env::set_var("SHIM_SLEEP_AFTER_MS", "2000");

    let (sink, trace) = exec_ref_sink(change_dir_of(&ws));
    let change_dir = change_dir_of(&ws);
    ws.prepend_path();
    let ws_root = ws.root_str();
    let runner = tokio::spawn(async move {
        ProcessTestExecution::new()
            .run(
                &ws_root,
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                Some(sink),
            )
            .await
    });

    // 上抛在 `detect` 之后、逐 plan spawn 之前（进程未结束时即已可见）——取回
    // `exec_id` 后进入「运行中窗口」：plan1 的字节已 tee 落盘、plan2 仍在睡眠窗口内
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let exec_id = loop {
        if let Some(probe) = trace.probes().first() {
            break probe.exec_id.clone();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "等待上抛 exec_id 超时（{deadline:?} 前未见回调）"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    let log_path =
        exec::exec_output_log_path_in(&change_dir, &exec_id).expect("运行中记录路径可派生");
    // 运行中窗口的第一半：plan1 的脚本输出已落盘（`shim-stdout-marker`）
    while !fs::read_to_string(&log_path)
        .map(|text| text.contains("shim-stdout-marker"))
        .unwrap_or(false)
        && std::time::Instant::now() < deadline
    {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(
        trace.probes().len(),
        1,
        "上抛恰 1 次（运行中窗口内已被观测）"
    );
    assert!(
        !runner.is_finished(),
        "读取发生在执行结束之前（plan2 仍在睡眠窗口内）"
    );

    let live_len_before = fs::metadata(&log_path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let live_delta = exec::read_exec_output_delta_in(&change_dir, &exec_id, 0)
        .expect("运行中记录可增量读（文件已建）");
    assert!(
        live_delta.text.contains("shim-stdout-marker"),
        "运行中读取已含第一个 plan 的输出: {:?}",
        live_delta.text
    );
    assert!(
        !live_delta.text.contains("=== plan app2_node-test "),
        "第二个 plan 尚未产出（其分隔头未出现）: {:?}",
        live_delta.text
    );

    let output = runner.await.expect("run 任务应正常结束").expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(
        outcome.exec_id, exec_id,
        "收口沿用同一 exec_id（同 id 收口，AC-2）"
    );
    let after = fs::read(&log_path).expect("收口后记录可读");
    assert!(
        after.len() as u64 >= live_len_before,
        "内容生长（收口覆盖 ⊇ 运行中已落字节，{} → {}）",
        live_len_before,
        after.len()
    );
    let text = String::from_utf8_lossy(&after).into_owned();
    assert!(
        text.contains("=== plan app_node-test ") && text.contains("=== plan app2_node-test "),
        "收口后含两 plan 分隔头（终态权威内容）: {text:?}"
    );
    // 终态增量读与整读同源（同 id、同文件）
    let final_delta = exec::read_exec_output_delta_in(&change_dir, &exec_id, 0).expect("可增量读");
    assert_eq!(
        final_delta.text, text,
        "增量读 fromOffset 0 与整读同值（同 id 收口）"
    );
    assert_eq!(
        ws.marker_count(),
        2,
        "两 plan 均已执行（运行中读取面不改变执行序）"
    );
}

/// 异常：复用门命中 → 零 spawn 仍产出一条 `.log`（空内容）并回填 `exec_id`；
/// `.cmd` 缺省（无命令可记）⇒ `read_exec_command` 为 `None`。
#[tokio::test]
async fn 复用门命中_空log与无sidecar() {
    let ws = ChainWs::new("sidecar-reuse");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let first = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("首跑应 Ok");
    let second = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("复用跑应 Ok");
    let ToolStepOutput::TestExecution(first_out) = first else {
        panic!("首跑应为 TestExecution 变体");
    };
    let ToolStepOutput::TestExecution(second_out) = second else {
        panic!("复用跑应为 TestExecution 变体");
    };

    assert_ne!(first_out.exec_id, second_out.exec_id, "记录引用每次新铸");
    assert!(
        exec::read_exec_output(ws.root(), CHANGE, &second_out.exec_id)
            .expect("复用跑记录可回查")
            .is_empty(),
        "复用分支零 spawn → 空记录"
    );
    assert_eq!(
        exec::read_exec_command_in(&change_dir_of(&ws), &second_out.exec_id),
        None,
        "复用分支无命令可记 ⇒ sidecar 缺省（面板降级「命令未记录」）"
    );
    assert!(
        exec::read_exec_command_in(&change_dir_of(&ws), &first_out.exec_id).is_some(),
        "首跑 sidecar 不被复用跑覆写"
    );
}

/// 异常：`detect` 显式 `Err`（不支持的框架）→ **零** `LiveExec::begin`：
/// `reports/<slot>/exec-outputs/` 无新增文件（D5 相对 proposal 字面的细化判据）。
#[tokio::test]
async fn detect失败_零记录目录() {
    let ws = ChainWs::new("sidecar-detect-err");
    fs::write(
        ws.root().join(".dev-team").join("config.json"),
        r#"{ "tests": [ { "root": "app", "framework": "go" } ] }"#,
    )
    .expect("覆写非法框架 config");

    let result = {
        let _window = path_window();
        ws.run().await
    };
    assert!(result.is_err(), "不支持的框架（go）应显式 Err");
    assert!(
        !exec_output_dir(&ws).exists(),
        "detect 失败 ⇒ 零孤儿空记录（exec-outputs 零新增）"
    );
}

/// 异常：零 plan（配置 `tests` 为空）→ `detect` 返回空清单的成功路径：
/// `begin` 建 0 字节记录并回填 `exec_id`、`.cmd` 缺省。
#[tokio::test]
async fn 零plan_空记录且无sidecar() {
    let ws = ChainWs::new("sidecar-zero-plan");
    fs::write(
        ws.root().join(".dev-team").join("config.json"),
        r#"{ "tests": [] }"#,
    )
    .expect("覆写空 tests config");

    let output = {
        let _window = path_window();
        ws.run().await
    }
    .expect("零 plan 应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert!(!outcome.exec_id.is_empty(), "仍回填 exec_id");
    assert_eq!(
        exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id)
            .expect("记录可回查")
            .len(),
        0,
        "零 plan → 0 字节记录"
    );
    assert_eq!(
        exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id),
        None,
        "零 plan ⇒ sidecar 缺省"
    );
    // 空文件 ≠ miss：增量读返回 Some { text: "", nextOffset: 0 }
    let delta = exec::read_exec_output_delta_in(&change_dir_of(&ws), &outcome.exec_id, 0)
        .expect("空记录命中");
    assert_eq!(delta.text, "");
    assert_eq!(delta.next_offset, 0);
}

/// 边界（D2 / D4 格式单点）：**单 plan / 三 plan 两形态** → `.cmd` 段数 == plan 数、
/// 段间以单个换行分隔且段首无多余空行、段序 == plan 序（格式单点在 `mod.rs` 的
/// `on_command` 闭包，runner 只回吐命令文本）。
#[tokio::test]
async fn 命令sidecar_段数等于plan数() {
    // 单 plan
    let single = ChainWs::new("sidecar-count-one");
    let spec_src = single.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &single.results_dest(),
            Some(&single.root().join("shim-marker.log")),
            None,
        );
        single.run().await
    }
    .expect("单 plan 应 Ok");
    let ToolStepOutput::TestExecution(single_out) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    let command = exec::read_exec_command_in(&change_dir_of(&single), &single_out.exec_id)
        .expect("单 plan sidecar 在案");
    assert_eq!(
        command.matches("=== plan ").count(),
        1,
        "单 plan 恰一段: {command:?}"
    );

    // 三 plan 变体 → 三段（段数 == plan 数，段序 == plan 序）
    let triple = ChainWs::new("sidecar-count-three").three_plan();
    let spec_src = triple.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    // 第二 / 第三 plan 的报告目录预建（`SHIM_DEST_2` / `SHIM_DEST_3` 在 plan1 执行
    // 期即被拷贝，此刻后两 plan 的目录尚未由 `execute_plan` 创建）
    for plan_id in ["app2_node-test", "app3_node-test"] {
        fs::create_dir_all(triple.reports_dir().join(plan_id)).expect("预建后续 plan 报告目录");
    }
    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &triple.results_dest(),
            Some(&triple.root().join("shim-marker.log")),
            None,
        );
        set_shim_dest_2(&triple.results_dest_of("app2_node-test"));
        set_shim_dest_3(&triple.results_dest_of("app3_node-test"));
        triple.run().await
    }
    .expect("三 plan 应 Ok");
    let ToolStepOutput::TestExecution(triple_out) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    let command = exec::read_exec_command_in(&change_dir_of(&triple), &triple_out.exec_id)
        .expect("三 plan sidecar 在案");
    assert_eq!(
        command.matches("=== plan ").count(),
        3,
        "三 plan 恰三段（段数 == plan 数）: {command:?}"
    );
    let heads: Vec<&str> = command
        .lines()
        .filter(|line| line.starts_with("=== plan "))
        .collect();
    assert_eq!(
        heads,
        vec![
            "=== plan app_node-test · node-test ===",
            "=== plan app2_node-test · node-test ===",
            "=== plan app3_node-test · node-test ===",
        ],
        "段序 == plan 序、段头形态逐字: {command:?}"
    );
    // 段间以单个换行分隔：每个段头都恰前接一个换行（首段起手即以换行开头），
    // 且全文无三连换行（无多余空行）
    assert!(
        command.starts_with("\n=== plan app_node-test · node-test ==="),
        "首段以换行起手（生产侧格式单点）: {command:?}"
    );
    assert_eq!(
        command.matches("\n=== plan ").count(),
        3,
        "三段各以单个换行起手（段间无多余空行）: {command:?}"
    );
    assert!(!command.contains("\n\n\n"), "无多余空行: {command:?}");
}

/// 边界：`slot = Baseline` → `.log` / `.cmd` 均落 `reports/baseline/exec-outputs/`，
/// `reports/test/` 零混居。
#[tokio::test]
async fn baseline槽位_log与cmd同锚落baseline树() {
    let ws = ChainWs::new("sidecar-baseline");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest_slot(ReportSlot::Baseline),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run_slot(ReportSlot::Baseline).await
    }
    .expect("baseline 应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let baseline_dir = ws
        .reports_dir_slot(ReportSlot::Baseline)
        .join("exec-outputs");
    assert!(
        baseline_dir
            .join(format!("{}.log", outcome.exec_id))
            .is_file(),
        "baseline .log 在场"
    );
    assert!(
        baseline_dir
            .join(format!("{}.cmd", outcome.exec_id))
            .is_file(),
        "baseline .cmd 在场"
    );
    assert!(!exec_output_dir(&ws).exists(), "test 树零混居");
}

/// 正向（既有站点回归）：`outcome` / `fault_outcome` 吃 `&LiveExec` 后——既有
/// `outcome_test` 包装的 `exec_id` 非空与内容断言零改（本行即既有站点全集在
/// 新签名下的行为锚）。
#[tokio::test]
async fn outcome包装_live在案时引用非空且内容落盘() {
    let tmp = tempfile::Builder::new()
        .prefix("testexec-outcome-live-")
        .tempdir()
        .expect("建临时目录");
    let root = tmp.path();
    let reports_dir = change_test_reports(root, CHANGE);
    fs::create_dir_all(&reports_dir).expect("建报告目录");

    let live = exec::LiveExec::begin(root, CHANGE, ReportSlot::Test).expect("建 live 记录");
    let merged = b"plan-a-output\n".to_vec();
    let output = outcome(
        Some(&live),
        &hand_summary(Conclusion::Pass, Vec::new()),
        &[],
        &reports_dir,
        &merged,
    );
    let ToolStepOutput::TestExecution(out) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(
        out.exec_id,
        live.exec_id(),
        "同 id 收口（commit 返回同一引用）"
    );
    assert_eq!(
        exec::read_exec_output(root, CHANGE, &out.exec_id).expect("记录可回查"),
        merged,
        "内容为传入的合并流"
    );
}

/// 异常：`commit` 失败（`.log` 路径被目录占位）→ `exec_id` 降级为空串
/// （`unwrap_or_default` 口径零变）、不 panic。
#[tokio::test]
async fn commit失败_exec_id降级空串不panic() {
    let tmp = tempfile::Builder::new()
        .prefix("testexec-outcome-fail-")
        .tempdir()
        .expect("建临时目录");
    let root = tmp.path();
    let reports_dir = change_test_reports(root, CHANGE);
    let exec_outputs = reports_dir.join("exec-outputs");
    fs::create_dir_all(&exec_outputs).expect("建记录目录");
    let live = exec::LiveExec::begin(root, CHANGE, ReportSlot::Test).expect("建 live 记录");
    // 让收口目标变成目录：先删掉 live 建的空文件，再在其位置建同名目录
    fs::remove_file(live.log_path()).expect("删空 .log");
    fs::create_dir_all(live.log_path()).expect("同路径建目录");

    let output = outcome(
        Some(&live),
        &hand_summary(Conclusion::Fail, Vec::new()),
        &[],
        &reports_dir,
        b"partial\n",
    );
    let ToolStepOutput::TestExecution(out) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert_eq!(out.exec_id, "", "commit 失败 ⇒ 空串（口径零变）");
}

/// 边界：`commit(&[])`（复用门空记录）→ `.log` 0 字节、`exec_id` 非空。
#[tokio::test]
async fn 空合并流_零字节log且引用非空() {
    let tmp = tempfile::Builder::new()
        .prefix("testexec-outcome-empty-")
        .tempdir()
        .expect("建临时目录");
    let root = tmp.path();
    let reports_dir = change_test_reports(root, CHANGE);
    fs::create_dir_all(&reports_dir).expect("建报告目录");
    let live = exec::LiveExec::begin(root, CHANGE, ReportSlot::Test).expect("建 live 记录");

    let output = outcome(
        Some(&live),
        &hand_summary(Conclusion::Pass, Vec::new()),
        &[],
        &reports_dir,
        &[],
    );
    let ToolStepOutput::TestExecution(out) = output else {
        panic!("产出应为 TestExecution 变体");
    };
    assert!(!out.exec_id.is_empty(), "空记录仍回填引用");
    assert_eq!(
        exec::read_exec_output(root, CHANGE, &out.exec_id)
            .expect("记录可回查")
            .len(),
        0,
        "空记录 0 字节"
    );
}

// ---------------------------------------------------------------------------
// 上抛面与 sidecar 边界（change-detail-live-stdout，AC-11 / AC-3）
//
// 被测面：`ProcessTestExecution::run(.., Some(on_output_ref))` 的上抛时机与次数——
// 上抛在 `detect` 成功之后、复用门与逐 plan spawn **之前**（回调内可证 `.log` 与
// 父目录已在、`.cmd` 尚未写、`.log` 仍 0 字节）；终态 `exec_id` 与回调收到值同值
// （同 id 收口）。另覆盖 `.cmd` 两边界：含 emoji 的 plan id 与超长展开命令均逐字
// 原样；Windows 上的 `Reject` 臂（命令行超预算不可降级）零新段、零 spawn。
//
// Mock 策略（见 test-design 本节 Mock策略表）：`OutputRefSink` 用真实
// `OutputRefSink::new(..)`（design D16 的 `pub` 构造面），回调体做三件事：计数
// +1、断言 `.log` 与父目录已在、记录 `exec_id`；`on_command` 经公共入口 `run`
// 间接驱动（`mod.rs` 侧闭包即被测代码，不替身化）。零替身：真实 tempdir + 真实
// config + 真实平台 shim。
// ---------------------------------------------------------------------------

use orchestration::port::OutputRefSink;

/// 上抛回调内的单次探测快照（上抛时机的顺序判据）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ExecRefProbe {
    /// 回调收到的 `exec_id`（原样）
    exec_id: String,
    /// 回调时刻 `exec_output_log_path_in(..)` 命中且 `is_file()`
    log_present: bool,
    /// 回调时刻 `.log` 父目录已存在（watch 订阅可生效的前提）
    parent_present: bool,
    /// 回调时刻 `.log` 字节数（`0` ⇒ spawn 尚未发生）
    log_len: u64,
    /// 回调时刻命令 sidecar 不在（上抛先于逐 plan 的 `write_command`）
    cmd_present: bool,
}

/// 上抛录制器（计数 + 逐次探测快照）。
#[derive(Clone, Default)]
struct ExecRefTrace {
    probes: Arc<Mutex<Vec<ExecRefProbe>>>,
}

impl ExecRefTrace {
    fn probes(&self) -> Vec<ExecRefProbe> {
        self.probes.lock().expect("上抛记录锁不可中毒").clone()
    }
}

/// 真实 `OutputRefSink::new(..)`：回调体在回调内部完成全部探测（顺序判据须同刻取得）。
fn exec_ref_sink(change_dir: PathBuf) -> (OutputRefSink, ExecRefTrace) {
    let trace = ExecRefTrace::default();
    let probes = Arc::clone(&trace.probes);
    let sink = OutputRefSink::new(move |exec_id: &str| {
        let log_path = exec::exec_output_log_path_in(&change_dir, exec_id);
        let log_present = log_path.as_deref().is_some_and(Path::is_file);
        let parent_present = log_path
            .as_deref()
            .and_then(Path::parent)
            .is_some_and(Path::is_dir);
        let log_len = log_path
            .as_deref()
            .and_then(|path| fs::metadata(path).ok())
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let cmd_present = log_path
            .as_deref()
            .and_then(Path::parent)
            .map(|dir| dir.join(format!("{exec_id}.cmd")).is_file())
            .unwrap_or(false);
        probes
            .lock()
            .expect("上抛记录锁不可中毒")
            .push(ExecRefProbe {
                exec_id: exec_id.to_owned(),
                log_present,
                parent_present,
                log_len,
                cmd_present,
            });
    });
    (sink, trace)
}

/// 带上抛回调的执行（`Some(sink)` 交 `ProcessTestExecution::run` 的末位形参）。
impl ChainWs {
    async fn run_with_ref(&self, sink: OutputRefSink) -> Result<ToolStepOutput, String> {
        self.prepend_path();
        ProcessTestExecution::new()
            .run(
                &self.root_str(),
                CHANGE,
                ReportSlot::Test,
                foundation::cancel::CancelFlag::never(),
                Some(sink),
            )
            .await
    }

    /// emoji plan id + 超长展开命令变体（`.cmd` 原样面的构造面）：
    /// `derive_plan_id` 只把 `\` / `/` 换成 `_`，故 suite root 里的 emoji 原样进入
    /// `plan.id`；同时铺足够多的输入文件使 `{files}` 展开长度 > 1000 字符。
    fn emoji_root_long_command(self) -> Self {
        fs::write(
            self.root().join(".dev-team").join("config.json"),
            r#"{ "tests": [ { "root": "app🚀", "framework": "node-test", "coverage": { "lines": 60, "branches": 70, "functions": 75 } } ] }"#,
        )
        .expect("覆写 emoji suite config");
        let src = self.root().join("app🚀").join("src");
        fs::create_dir_all(&src).expect("创建 emoji suite src");
        for index in 0..60 {
            fs::write(src.join(format!("case{index:02}.test.mjs")), "test body")
                .expect("写 emoji suite 输入文件");
        }
        self
    }

    /// 不可安全降级的超预算变体（`Reject` 臂构造面）：铺足够多的输入文件使
    /// `{files}` 展开长度越过 Windows 命令行预算，并以 `excludes` **实际剔除**一个
    /// 文件——降级对照面（不施加 excludes）与发现面集合不等 ⇒ `omit_files_safe`
    /// 为 false ⇒ 不可降级。
    #[cfg(windows)]
    fn non_degradable_over_budget(self) -> Self {
        fs::write(
            self.root().join(".dev-team").join("config.json"),
            r#"{ "tests": [ { "root": "app", "framework": "node-test", "excludes": ["src/case000.test.mjs"], "coverage": { "lines": 60, "branches": 70, "functions": 75 } } ] }"#,
        )
        .expect("覆写不可降级 suite config");
        let src = self.root().join("app").join("src");
        fs::create_dir_all(&src).expect("创建 suite src");
        for index in 0..420 {
            fs::write(src.join(format!("case{index:03}.test.mjs")), "test body")
                .expect("写 suite 输入文件");
        }
        self
    }
}

/// 正向：上抛**恰 1 次**，回调内部同刻可证「`.log` 与父目录已在、`.cmd` 尚未写、
/// `.log` 仍 0 字节（spawn 尚未发生）」；终态 `exec_id` 与回调收到值同值（AC-11 /
/// AC-2）。
#[tokio::test]
async fn 上抛回调_恰一次且回调内log已在与终态引用同值() {
    let ws = ChainWs::new("ref-order");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let (sink, trace) = exec_ref_sink(change_dir_of(&ws));

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run_with_ref(sink).await
    }
    .expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let probes = trace.probes();
    assert_eq!(probes.len(), 1, "上抛恰 1 次: {probes:?}");
    let probe = &probes[0];
    assert!(probe.log_present, "回调时刻 `.log` 已在（AC-11）");
    assert!(probe.parent_present, "回调时刻父目录已在（订阅前提）");
    assert_eq!(
        probe.log_len, 0,
        "回调时刻 .log 为 0 字节（spawn 尚未发生）"
    );
    assert!(
        !probe.cmd_present,
        "回调时刻 sidecar 未写（上抛先于逐 plan 的 write_command）"
    );
    assert_eq!(
        probe.exec_id, outcome.exec_id,
        "回调收到值与终态 exec_id 同 id（AC-2）"
    );
    assert!(
        !outcome.exec_id.is_empty(),
        "上抛臂的记录面零降级（引用非空）"
    );
}

/// 边界（参数化 emoji plan id × 超长展开命令）：`.cmd` 段头含 emoji plan id、
/// 展开命令 > 1000 字符——两者均逐字原样（零改写、零截断）。
#[tokio::test]
async fn 命令sidecar_emoji_plan_id与超长命令原样() {
    let ws = ChainWs::new("sidecar-emoji").emoji_root_long_command();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    // emoji suite 的执行臂工件目的路径（planId 子目录同锚）
    let dest = ws.reports_dir().join("app🚀_node-test").join("results.txt");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &dest,
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let command = exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id)
        .expect("spawn 发生 ⇒ sidecar 在案");
    assert!(
        command.contains("=== plan app🚀_node-test · node-test ==="),
        "emoji plan id 原样进段头: {command:?}"
    );
    let spawn_line = command
        .lines()
        .find(|line| line.starts_with("node "))
        .unwrap_or_else(|| panic!("段头之后应有展开命令: {command:?}"));
    assert!(
        spawn_line.chars().count() > 1000,
        "展开命令超长（{} 字符）: {spawn_line:?}",
        spawn_line.chars().count()
    );
    assert!(
        spawn_line.contains("case59.test.mjs"),
        "超长命令末项未被截断: {spawn_line:?}"
    );
    assert!(
        !spawn_line.contains("{files}"),
        "占位符已展开（无残留）: {spawn_line:?}"
    );
}

/// 异常（Windows 端到端）：`Reject` 臂（命令行超预算且不可安全降级）→ 该 plan
/// **零新段**（`.cmd` 缺省）且零 spawn；环境面归因 `fault == Environment(..)`、
/// 记录面仍以同 id 收口（`.log` 含 plan 头，`argv=` 可回查）。
#[cfg(windows)]
#[tokio::test]
async fn 命令sidecar_reject臂零新段零spawn() {
    let ws = ChainWs::new("sidecar-reject").non_degradable_over_budget();
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");
    let marker = ws.root().join("shim-marker.log");

    let output = {
        let _window = path_window();
        set_shim_env(&spec_src, &ws.results_dest(), Some(&marker), None);
        ws.run().await
    }
    .expect("Reject 臂不返回 Err（环境面归因）");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    assert_eq!(ws.marker_count(), 0, "Reject 臂零 spawn");
    assert!(
        matches!(outcome.fault, Some(RunFault::Environment(_))),
        "Reject 臂落 Environment 归因，实际: {:?}",
        outcome.fault
    );
    assert_eq!(
        exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id),
        None,
        "未 spawn 的 plan 不写 sidecar（零新段）"
    );
    let log = String::from_utf8_lossy(
        &exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("记录可回查"),
    )
    .into_owned();
    assert!(
        log.contains("=== plan app_node-test (node-test)") && log.contains("argv="),
        "记录面仍留 plan 头与展开长度（可回查）: {log:?}"
    );
}

/// 异常（`on_command` 回调面 × 无上抛回调）：`on_output_ref: None` 时 `.log` /
/// `.cmd` 形态与 `Some` 臂逐项一致——sidecar 段格式与 `.log` 内容口径不依赖上抛
/// 通道（记录链与上抛链解耦）。
#[tokio::test]
async fn 无回调臂记录与sidecar形态与上抛臂一致() {
    let ws = ChainWs::new("no-ref-shape");
    let spec_src = ws.root().join("preset-results.txt");
    fs::write(&spec_src, SPEC_OUTPUT).expect("写预置工件");

    let output = {
        let _window = path_window();
        set_shim_env(
            &spec_src,
            &ws.results_dest(),
            Some(&ws.root().join("shim-marker.log")),
            None,
        );
        ws.run().await
    }
    .expect("应 Ok");
    let ToolStepOutput::TestExecution(outcome) = output else {
        panic!("产出应为 TestExecution 变体");
    };

    let command = exec::read_exec_command_in(&change_dir_of(&ws), &outcome.exec_id)
        .expect("无回调袖仍写 sidecar（记录链独立于上抛链）");
    assert!(
        command.starts_with(
            "
=== plan app_node-test · node-test ==="
        ),
        "段格式与上抛臂同式: {command:?}"
    );
    assert_eq!(
        command.matches("=== plan ").count(),
        1,
        "段数 == plan 数: {command:?}"
    );
    let log = String::from_utf8_lossy(
        &exec::read_exec_output(ws.root(), CHANGE, &outcome.exec_id).expect("记录可回查"),
    )
    .into_owned();
    assert!(
        log.contains("shim-stdout-marker"),
        "内容仍为脚本真实输出: {log:?}"
    );
    assert!(
        !log.contains("=== plan app_node-test · node-test ==="),
        "命令段头不进 .log（与上抛臂同口径）: {log:?}"
    );
}

// ---------------------------------------------------------------------------
// 本变更：suite 阈值末档兜底对齐 core/config 默认（A5-c）
// 零 mock：纯函数 + 结构体字面量 fixture（逐例覆写 root / framework / coverage）
// ---------------------------------------------------------------------------

/// suite fixture（`config::TestSuite`）：覆盖率三阈值与 root / framework 由用例给值，
/// 其余字段取中性与默认值。
fn threshold_suite(
    root: &str,
    framework: config::TestFramework,
    lines: f64,
    branches: f64,
    functions: f64,
) -> config::TestSuite {
    config::TestSuite {
        root: root.to_owned(),
        framework,
        cwd: ".".to_owned(),
        config: None,
        includes: None,
        excludes: None,
        coverage: config::CoverageThresholds {
            lines,
            branches,
            functions,
        },
        mutation: config::MutationConfig::default(),
    }
}

/// 边界（AC-6）：`suites` 为空（四档全不命中）→ lines 70.0 / branches 60.0 / functions 65.0，
/// 与 `config::CoverageThresholds::default()`（`COVERAGE_LINES_DEFAULT` /
/// `COVERAGE_BRANCHES_DEFAULT` / `COVERAGE_FUNCTIONS_DEFAULT`）逐值相等。
#[test]
fn suite_thresholds_空suites回落缺省档与config默认逐值相等() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let thresholds = suite_thresholds(&plan, &[]);
    assert_eq!(
        (thresholds.lines, thresholds.branches, thresholds.functions),
        (70.0, 60.0, 65.0),
        "空 suites 回落缺省档 70 / 60 / 65"
    );
    let defaults = config::CoverageThresholds::default();
    assert_eq!(
        (thresholds.lines, thresholds.branches, thresholds.functions),
        (defaults.lines, defaults.branches, defaults.functions),
        "缺省档与 core/config 默认阈值逐值相等"
    );
}

/// 正向：第一档（framework + root 精确命中）返回命中 suite 的 `coverage` 三值（不被
/// 框架档 / 首档抢占）。
#[test]
fn suite_thresholds_第一档精确命中不被前档抢占() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let suites = vec![
        threshold_suite(
            "elsewhere",
            config::TestFramework::NodeTest,
            50.0,
            55.0,
            52.0,
        ),
        threshold_suite("app", config::TestFramework::NodeTest, 85.0, 75.0, 80.0),
    ];
    let thresholds = suite_thresholds(&plan, &suites);
    assert_eq!(
        (thresholds.lines, thresholds.branches, thresholds.functions),
        (85.0, 75.0, 80.0),
        "第一档返回命中 suite 的 coverage 三值"
    );
}

/// 边界：root 归一——suite root `app/` 与 `app\` 均与 plan root `app` 同命中第一档
/// （尾斜杠 / 反斜杠归一）。
#[test]
fn suite_thresholds_root尾斜杠与反斜杠归一命中第一档() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    for suite_root in ["app/", "app\\"] {
        let suites = vec![
            threshold_suite("other", config::TestFramework::NodeTest, 50.0, 55.0, 52.0),
            threshold_suite(
                suite_root,
                config::TestFramework::NodeTest,
                85.0,
                75.0,
                80.0,
            ),
        ];
        let thresholds = suite_thresholds(&plan, &suites);
        assert_eq!(
            (thresholds.lines, thresholds.branches, thresholds.functions),
            (85.0, 75.0, 80.0),
            "suite root {suite_root:?} 归一后与 plan root 同命中第一档"
        );
    }
}

/// 正向：第二档（framework 命中、root 不同）返回该 framework 命中 suite 的阈值。
#[test]
fn suite_thresholds_第二档framework命中返回该suite阈值() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let suites = vec![
        threshold_suite("web", config::TestFramework::Jest, 10.0, 11.0, 12.0),
        threshold_suite("pkg", config::TestFramework::NodeTest, 81.0, 72.0, 66.0),
    ];
    let thresholds = suite_thresholds(&plan, &suites);
    assert_eq!(
        (thresholds.lines, thresholds.branches, thresholds.functions),
        (81.0, 72.0, 66.0),
        "第二档返回 framework 命中 suite 的阈值"
    );
}

/// 边界：第三档（无 framework 命中）返回 `suites.first()` 的阈值；多 suite 时取首项。
#[test]
fn suite_thresholds_第三档无framework命中返回首suite阈值() {
    let plan = head_plan("app_node-test", "node-test", &["src/add.test.mjs"]);
    let suites = vec![
        threshold_suite("web", config::TestFramework::Jest, 55.0, 45.0, 40.0),
        threshold_suite("lib", config::TestFramework::Vitest, 60.0, 50.0, 45.0),
    ];
    let thresholds = suite_thresholds(&plan, &suites);
    assert_eq!(
        (thresholds.lines, thresholds.branches, thresholds.functions),
        (55.0, 45.0, 40.0),
        "第三档返回 suites.first() 的阈值（多 suite 取首项）"
    );
}

/// 异常：`include_str!("mod.rs")` 内旧兜底字面量 `(80.0, 70.0, 75.0)` 零命中；
/// `.unwrap_or((70.0, 60.0, 65.0))` 在场。
#[test]
fn suite_thresholds_旧兜底字面量零残留且新兜底在位() {
    let source = include_str!("mod.rs");
    assert!(
        !source.contains("(80.0, 70.0, 75.0)"),
        "旧兜底字面量 (80.0, 70.0, 75.0) 零命中"
    );
    assert!(
        source.contains(".unwrap_or((70.0, 60.0, 65.0))"),
        "新兜底 .unwrap_or((70.0, 60.0, 65.0)) 在场"
    );
}

/// 回归：四档定位顺序 / 函数签名 / 返回类型零改动（无第五档）；`suite_thresholds` 保持
/// 私有。
#[test]
fn suite_thresholds_四档定位顺序与签名零改动() {
    let source = include_str!("mod.rs");
    assert!(
        source.contains(
            "fn suite_thresholds(plan: &TestPlan, suites: &[TestSuite]) -> CoverageThresholds"
        ),
        "函数签名与返回类型零改动"
    );
    assert!(
        !source.contains("pub fn suite_thresholds"),
        "suite_thresholds 保持私有"
    );

    let start = source
        .find("fn suite_thresholds(")
        .expect("suite_thresholds 在场");
    let end = source[start..]
        .find("/// 用例状态计数")
        .map(|offset| start + offset)
        .expect("函数体下界在案");
    let body = &source[start..end];
    assert_eq!(
        body.matches(".or_else(").count(),
        2,
        "第二档 / 第三档两处回落（无第五档）"
    );
    assert_eq!(body.matches(".unwrap_or(").count(), 1, "末档兜底仅一处");
}
