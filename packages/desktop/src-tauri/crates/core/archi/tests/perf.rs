//! 运行期预算装置（AC-18 / design §6「运行期预算」）：**1000 源文件 + 300 元素**的夹具上
//! 逐次跑全量判定 `check`，取 p95 判定「单次检查 ≤ 3 s（硬线）/ 1.5 s（软线）」。
//!
//! 口径（与 `tests/README.md`「三、实测表 · 运行期预算」同名行逐字对应）：
//! - **release 构建**：`cargo test -p archi --release --test perf -- --nocapture`
//!   （`--nocapture` 才看得到逐样本耗时与 p50 / p95；test-execution 相位据此回填
//!   `tests/README.md` 的「实测 p95」格与 `design.md` §6 同格）；
//! - 计时只用 `std::time::Instant`，零统计框架（一次性门禁用不上 criterion），也零
//!   第三方断言库（与既有 Rust 用例同风格）；
//! - 样本口径：夹具装载后的那一次判定兼作**预热**（排除首轮冷页缓存 / 目录项缓存），
//!   随后**计时 10 次**（design「10 次取 p95」）；p95 用最近秩法（`n = 10` ⇒ 落在最慢
//!   一次，从紧）；
//! - debug 构建（`cargo test -p archi --test perf`）只取 1 个样本做装置连通性与夹具
//!   完整性验证，**硬线判据只在 release 口径下生效**——design 明定 p95 由 test-execution
//!   相位在 release 口径执行后回填，MUST NOT 以 debug 跑值充数。
//!
//! 越硬线的处置（design「二、回退序」，代价递增、逐步重测）：① `oxc_parser` 只开 parse
//! （已在钉版时执行：`default-features = false`）→ ② 自算路径替代 `oxc_resolver` →
//! ③ 正则 import（须回到设计讨论）。回退后重测，并把两轮数据一并留在
//! `tests/README.md`「三、实测表」——本装置只出数字与判据，零写盘、不改文档。
//!
//! 夹具形状（与 proposal「运行期预算」行一致，且刻意避开排除矩阵的七条默认约定，否则
//! 命中的文件不计入 `scannedFiles`）：300 个平级元素 `E000`…`E299`（FQN 无点 ⇒ 零孤儿
//! 层级诊断），**每元素一份 toml**、路径镜像 FQN（单段 FQN 的派生落点就是
//! `<archi_models_dir>/<FQN>.toml`，故 300 元素 = 300 个模型文件；落点经
//! `archi::element_path` 单点派生，本文件不拼 `models` 段）；每个元素独占目录
//! `src/eNNN/`（互不为前缀 ⇒ 归属唯一），前 100 个元素各 4 个文件、其余各 3 个 ⇒ 恰
//! 1000 个源文件；每文件恰好一处跨元素 import（value 与 type-only 交替，两形态同权）。
//!
//! 规模边界（同一夹具生成器按元素数参数化）：**0 / 1 / 300** 三档各建一份夹具并全量
//! 判定——0 元素（`models/` 在而零 toml）出 `skipped`，1 元素出零违例，300 元素出全量
//! 违例；三档 p95 均须不越硬线。

#![allow(non_snake_case)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use archi::{check, element_path, ArchiCheckStatus, ArchiDriftReport, CheckInput};
use foundation::cancel::CancelFlag;
use foundation::layout;

/// 模型元素数（proposal「300 元素」）。
const ELEMENT_COUNT: usize = 300;

/// 源文件数（proposal「1000 源文件」）。
const FILE_COUNT: usize = 1000;

/// 带 4 个文件的元素个数（其余 3 个）：`100 × 4 + 200 × 3 = 1000`。
const WIDE_ELEMENTS: usize = 100;

/// 规模边界的另两档（0 元素 / 1 元素）；第三档是全量 `ELEMENT_COUNT`。
const BOUNDARY_SCALES: [usize; 2] = [0, 1];

/// 软线（`tests/README.md`「一、阈值」：单次检查 1.5 s）。
const SOFT_LINE: Duration = Duration::from_millis(1500);

/// 硬线（`tests/README.md`「一、阈值」：单次检查 3 s，p95，release）。
const HARD_LINE: Duration = Duration::from_secs(3);

/// debug 口径的连通性上限（**不是**性能判据：只兜住「装置本身跑爆」这类异常）。
const DEBUG_SANITY_LINE: Duration = Duration::from_secs(60);

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 夹具根目录（RAII：`Drop` 整棵删；与 `dto_test` / `parse/mod_test` 同式）。
struct Fixture {
    root: PathBuf,
    /// 落盘的元素数（= 模型 toml 份数：每元素一份）
    elements: usize,
    /// 落盘的源文件数
    files: usize,
    /// `strict` 档引入方期望报出的违例条数（元素对去重后）
    strict_pairs: usize,
    /// `warn` 档引入方期望报出的提示条数（元素对去重后）
    warn_pairs: usize,
}

impl Fixture {
    /// 按元素数落模型（每元素一份 toml、路径镜像 FQN）+ 逐元素源文件，并同时算出期望的
    /// 元素对计数。`elements == 0` 落一个零 toml 的 `<archi_models_dir>`（冷启动空模型）。
    fn build(elements: usize) -> Fixture {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("archi-perf-test-{}-{}", std::process::id(), unique));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("建夹具根失败");

        // ① 模型：每元素一份 toml，落点经 `archi::element_path` 单点派生（目录镜像 FQN）
        let models = layout::archi_models_dir(&root);
        fs::create_dir_all(&models).expect("建模型目录失败");
        for element in 0..elements {
            let fqn = element_fqn(element);
            let path =
                element_path(&root, &fqn).unwrap_or_else(|| panic!("FQN {fqn} 应可派生模型落点"));
            assert_eq!(
                path.parent(),
                Some(models.as_path()),
                "单段 FQN 的模型落点即 `<archi_models_dir>/<FQN>.toml`：{}",
                path.display()
            );
            fs::write(&path, model_of(element)).expect("写模型失败");
        }

        // ② 源文件：逐元素目录，文件数 `files_of`，每文件一处跨元素 import
        let mut strict_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut warn_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut files = 0usize;
        for element in 0..elements {
            let directory = root.join(format!("src/e{element:03}"));
            fs::create_dir_all(&directory).expect("建元素目录失败");
            for index in 0..files_of(element) {
                let target = target_of(element, index, elements);
                fs::write(
                    directory.join(format!("f{index}.ts")),
                    source_of(element, index, target),
                )
                .expect("写源文件失败");
                files += 1;
                if target == element {
                    // 单元素夹具：跨元素边不存在（同元素内边在判定面本来也被剔除）
                    continue;
                }
                if element.is_multiple_of(2) {
                    strict_pairs.insert((element, target));
                } else {
                    warn_pairs.insert((element, target));
                }
            }
        }

        Fixture {
            root,
            elements,
            files,
            strict_pairs: strict_pairs.len(),
            warn_pairs: warn_pairs.len(),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// 元素 FQN（平级单段：`E000`…；FQN 无点 ⇒ 零孤儿层级诊断）。
fn element_fqn(element: usize) -> String {
    format!("E{element:03}")
}

/// 单元素一份的模型文本（表头 `# <FQN>` + 元素表；路径镜像 FQN 由调用方派生）。
fn model_of(element: usize) -> String {
    let fqn = element_fqn(element);
    format!(
        "# 运行期预算夹具（AC-18）：每元素一份 toml，由 tests/perf.rs 生成\n\
         [element.\"{fqn}\"]\nkind = \"module\"\npath = [\"./src/e{element:03}/\"]\n"
    )
}

/// 元素 `element` 名下的源文件数（前 `WIDE_ELEMENTS` 个 4 个、其余 3 个）。
fn files_of(element: usize) -> usize {
    if element < WIDE_ELEMENTS {
        4
    } else {
        3
    }
}

/// 元素 `element` 的第 `index` 个文件所 import 的目标元素（恒 ≠ 自身：同元素内边被
/// 剔除，构造不出依赖事实）。`elements <= 1` 时无跨元素目标，回自身（调用方据此不出边）。
fn target_of(element: usize, index: usize, elements: usize) -> usize {
    let candidate = (element * 7 + index * 13 + 5) % elements;
    if candidate == element {
        (element + 1) % elements
    } else {
        candidate
    }
}

/// 单文件源码：偶数下标写 value import、奇数下标写 `import type`（两形态同权）。
/// `target == element`（无跨元素目标）时写一份无 import 的普通模块。
fn source_of(element: usize, index: usize, target: usize) -> String {
    if target == element {
        return format!("export const value = {element} * 100 + {index};\n");
    }
    if index.is_multiple_of(2) {
        format!(
            "import {{ value as imported }} from '../e{target:03}/f0';\n\nexport const value = {element} * 100 + {index};\n"
        )
    } else {
        format!(
            "// type-only 与 value 两形态同权（AC-4 交汇）\nimport type {{ Value as ImportedType }} from '../e{target:03}/f0';\n\nexport type Alias = ImportedType;\n"
        )
    }
}

// ---------------------------------------------------------------------------
// 判定驱动与计时口径
// ---------------------------------------------------------------------------

/// 全量判定一次（`changed` 空、无 change 上下文、零取消）。
fn run_full(root: &Path) -> ArchiDriftReport {
    check(CheckInput {
        root,
        change: None,
        cancel: CancelFlag::never(),
    })
    .expect("夹具合法（模型 / 源文件齐备、零配置、零结构错），全量判定不得失败")
}

/// 计时样本数：release 取 design 口径的 10 次；debug 只取 1 次（见模块 doc）。
const fn sample_budget() -> usize {
    if cfg!(debug_assertions) {
        1
    } else {
        10
    }
}

/// 最近秩法百分位：`sorted[ceil(percent × n / 100) − 1]`（`percent ∈ (0, 100]`）。
///
/// `n = 10` 时 p95 落在最慢一次（从紧读法：单次离群值不被稀释）；`n = 1` 时 p50 / p95
/// 都等于该次。
fn percentile(samples: &[Duration], percent: u32) -> Duration {
    assert!(!samples.is_empty(), "计时样本不得为空");
    assert!(
        (1..=100).contains(&percent),
        "百分位须落在 1..=100，实际 {percent}"
    );
    let mut sorted: Vec<Duration> = samples.to_vec();
    sorted.sort_unstable();
    let rank = (percent as usize * sorted.len()).div_ceil(100).max(1);
    sorted[rank - 1]
}

/// 毫秒读数（打印用；`Duration` 无 `as_millis_f64`）。
fn millis(sample: Duration) -> f64 {
    sample.as_secs_f64() * 1000.0
}

// ---------------------------------------------------------------------------
// 装置自检（算术面：本文件的判据由 `percentile` 出，先锁它）
// ---------------------------------------------------------------------------

/// 最近秩法：`n = 10` 的 p95 取最慢一次、p50 取第 5 个；`n = 1` 两值同解；`n = 20` 的
/// p95 落在第 19 个。
#[test]
fn 最近秩p95取最慢样本而p50取中位() {
    let samples: Vec<Duration> = (1..=10).map(Duration::from_millis).collect();
    assert_eq!(
        percentile(&samples, 95),
        Duration::from_millis(10),
        "n = 10 的 p95 = 最慢一次（最近秩 ceil(9.5) = 10）"
    );
    assert_eq!(
        percentile(&samples, 50),
        Duration::from_millis(5),
        "n = 10 的 p50 = 第 5 个样本"
    );

    let single = [Duration::from_millis(7)];
    assert_eq!(
        percentile(&single, 50),
        Duration::from_millis(7),
        "单样本 p50 = 该样本"
    );
    assert_eq!(
        percentile(&single, 95),
        Duration::from_millis(7),
        "单样本 p95 = 该样本（debug 口径不因样本少而爆）"
    );

    let twenty: Vec<Duration> = (1..=20).map(Duration::from_millis).collect();
    assert_eq!(
        percentile(&twenty, 95),
        Duration::from_millis(19),
        "n = 20 的 p95 = 第 19 个（ceil(19) = 19）"
    );
    assert_eq!(
        percentile(&twenty, 100),
        Duration::from_millis(20),
        "p100 = 最慢一次"
    );
}

// ---------------------------------------------------------------------------
// 夹具形态（每元素一份 toml + 目录镜像 FQN）
// ---------------------------------------------------------------------------

/// 边界（AC-1 / AC-7）：夹具的模型落点走 `<archi_models_dir>`（退役的 `graph/model/`
/// 零残留），元素表落单 `status` 便落的是「可被 `parse_dir` 读到」的目录。
///
/// 模型文件数恰等于元素数（300 元素 = 300 份 toml、路径镜像 FQN）；`models/` 之外零
/// `*.toml`；本文件源码零旧落点族名引用（判据在测试体内按两段拼接取名，本行不复述）。
#[test]
fn 夹具模型每元素一份且目录镜像FQN() {
    let fixture = Fixture::build(ELEMENT_COUNT);
    let models = layout::archi_models_dir(&fixture.root);
    let model_files = tom_models(&models);
    assert_eq!(
        model_files.len(),
        ELEMENT_COUNT,
        "300 元素 = 300 份模型 toml（每元素一份）"
    );
    for (fqn, relative) in &model_files {
        assert_eq!(
            relative,
            &format!("{}.toml", fqn.replace('.', "/")),
            "模型文件路径镜像 FQN（{fqn}）"
        );
    }
    assert!(
        !layout::archi_dir(&fixture.root).join("graph").exists(),
        "退役的 `graph/` 目录零残留（模型与契约同住 `models/`）"
    );
    assert_eq!(
        tom_models(&fixture.root).len(),
        ELEMENT_COUNT,
        "全树只此 300 份模型 toml（不双扫、无第二套落点）"
    );
    let retired = ["archi_graph", "model_dir"].concat();
    assert!(
        !include_str!("perf.rs").contains(&retired),
        "本文件源码零 `{retired}` 引用（落点只经 `archi_models_dir` / `element_path`）"
    );
}

/// `<dir>` 下全部 `*.toml` 的「(文件里声明的元素 FQN, 相对路径)」（递归、字典序）。
fn tom_models(dir: &Path) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "toml") {
                continue;
            }
            let text = fs::read_to_string(&path).expect("读模型失败");
            let fqn = text
                .lines()
                .find_map(|line| {
                    let rest = line.trim().strip_prefix("[element.\"")?;
                    Some(rest.strip_suffix("\"]")?.to_owned())
                })
                .unwrap_or_default();
            let relative = path
                .strip_prefix(base)
                .expect("相对路径")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((fqn, relative));
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// 主装置：p95 ≤ 硬线（AC-18 运行期预算）
// ---------------------------------------------------------------------------

/// 正向 + 边界（AC-18）：1000 源文件 / 300 元素（**300 份模型 toml**）夹具上的全量判定
/// p95 不越硬线（release 口径）。同时锁夹具完整性——判据若跑在「文件没落盘 / 归属失配」
/// 的空转面上，计时再低也是假证据。
#[test]
fn 千文件三百元素夹具上的全量判定p95不越硬线() {
    let fixture = Fixture::build(ELEMENT_COUNT);
    assert_eq!(
        fixture.files, FILE_COUNT,
        "夹具源文件数必须是 1000（100 × 4 + 200 × 3）"
    );

    // ① 预热兼夹具自证：这一次判定不计时，但必须真的走了 1000 文件 / 300 元素的面
    let baseline = run_full(&fixture.root);
    assert_eq!(
        baseline.model.elements, ELEMENT_COUNT as u32,
        "模型元素数须为 300（夹具落盘即被测面）"
    );
    assert_eq!(
        baseline.scan.scanned_files, FILE_COUNT as u32,
        "可判源文件数须为 1000（无文件被排除矩阵吃掉）"
    );
    assert!(
        baseline.scan.excluded.is_empty(),
        "夹具刻意避开七条默认排除约定，不得有被排除文件：{:?}",
        baseline.scan.excluded.first()
    );
    assert!(
        baseline.scan.unmatched_files.is_empty(),
        "每个元素独占目录 ⇒ 零无主文件：{:?}",
        baseline.scan.unmatched_files.first()
    );
    assert!(
        baseline.model.structural_errors.is_empty(),
        "平级 FQN + 每元素一份镜像落点 + 零关系 ⇒ 零结构诊断：{:?}",
        baseline.model.structural_errors.first()
    );
    assert_eq!(
        baseline.scan.matched.len(),
        ELEMENT_COUNT,
        "300 个元素各自认领到源文件（归属索引真的被逐文件走了一遍）"
    );
    assert!(
        baseline.scan.unresolved.is_empty(),
        "夹具零语法错 / 零动态 import ⇒ 不可判定留痕为空：{:?}",
        baseline.scan.unresolved.first()
    );
    assert_eq!(
        baseline.errors.len(),
        0,
        "`undeclaredDependency` 是 P2（有实现无声明）⇒ 不进行 `errors[]`（档位零定级语义）"
    );
    assert_eq!(
        baseline.warnings.len(),
        fixture.strict_pairs + fixture.warn_pairs,
        "两档引入方的未声明依赖同进 `warnings[]`（按元素对聚合后条数一致）"
    );
    assert_eq!(
        baseline.status,
        ArchiCheckStatus::Warnings,
        "P2 违例 ⇒ status = warnings（夹具确实压到判定链路末端）"
    );

    // ② 计时（release 10 次、debug 1 次；逐次判定必须做同样的工作量）
    let budget = sample_budget();
    let mut samples: Vec<Duration> = Vec::with_capacity(budget);
    let mut violations = 0usize;
    for _ in 0..budget {
        let started = Instant::now();
        let report = run_full(&fixture.root);
        let elapsed = started.elapsed();
        violations += report.warnings.len();
        samples.push(elapsed);
    }
    assert_eq!(samples.len(), budget, "样本数与口径一致");
    assert_eq!(
        violations,
        (fixture.strict_pairs + fixture.warn_pairs) * budget,
        "每次计时判定都报出同一批违例（工作量未因缓存 / 短路而塌陷）"
    );

    // ③ 判读：p50 / p95 与阈值对照（打印面即 test-execution 回填 `tests/README.md` 的
    //    数据源：`cargo test -p archi --release --test perf -- --nocapture`）
    let p50 = percentile(&samples, 50);
    let p95 = percentile(&samples, 95);
    let rendered: Vec<String> = samples
        .iter()
        .map(|s| format!("{:.1}", millis(*s)))
        .collect();
    println!("—— 运行期预算（AC-18）：1000 源文件 / 300 元素 / 300 份模型 toml / 全量判定 ——");
    println!(
        "  构建口径：{}",
        if cfg!(debug_assertions) {
            "debug（连通性验证，非回填口径）"
        } else {
            "release（回填口径）"
        }
    );
    println!(
        "  样本（ms，n = {}）：[{}]",
        samples.len(),
        rendered.join(", ")
    );
    println!(
        "  p50 = {:.1} ms / p95 = {:.1} ms（最近秩法）",
        millis(p50),
        millis(p95)
    );
    println!(
        "  阈值：软线 {:.1} s / 硬线 {:.1} s",
        SOFT_LINE.as_secs_f64(),
        HARD_LINE.as_secs_f64()
    );
    println!(
        "  tests/README.md「运行期预算」实测 p95 格：{:.2} s",
        p95.as_secs_f64()
    );

    if cfg!(debug_assertions) {
        println!(
            "  判读：debug 口径只验装置连通性（1 个样本）——硬线判据只在 release 口径生效，\
             回填请跑 `cargo test -p archi --release --test perf -- --nocapture`"
        );
        assert!(
            p95 < DEBUG_SANITY_LINE,
            "debug 口径连通性上限 {:.0} s 被突破（装置异常，非性能判据）：p95 = {:.1} ms",
            DEBUG_SANITY_LINE.as_secs_f64(),
            millis(p95)
        );
        return;
    }

    if p95 > SOFT_LINE && p95 <= HARD_LINE {
        println!(
            "  判读：越软线（{:.1} s）未越硬线 ⇒ 通过但留痕：进 spec「已知成本」清单并在 \
             proposal 记录",
            SOFT_LINE.as_secs_f64()
        );
    }
    assert!(
        p95 <= HARD_LINE,
        "单次检查 p95 越硬线 {:.1} s：实际 {:.1} ms（软线 {:.1} s）。按 design「二、回退序」\
         执行留痕：① `oxc_parser` 只开 parse（`default-features = false`，钉版时已执行）→ \
         ② 自算路径替代 `oxc_resolver` → ③ 正则 import（须回设计讨论）；回退后重测，并把\
         两轮数据一并留在 tests/README.md「三、实测表」",
        HARD_LINE.as_secs_f64(),
        millis(p95),
        SOFT_LINE.as_secs_f64()
    );
}

/// 边界（AC-1 / AC-18）：**0 元素 / 1 元素 / 300 元素（300 份 toml）**三规模夹具——模型
/// 读数与夹具规模逐档一致（0 元素出 `skipped`、1 元素零违例、300 元素出全量违例；三档
/// 结构诊断恒零），三档 p95 均不越硬线（debug 口径走连通性上限，同主装置）。
#[test]
fn 三规模夹具判定均不越硬线() {
    for scale in BOUNDARY_SCALES.into_iter().chain([ELEMENT_COUNT]) {
        let fixture = Fixture::build(scale);
        assert_eq!(
            fixture.elements, scale,
            "夹具落盘的元素数须等于请求规模（每元素一份 toml）"
        );
        let models = tom_models(&layout::archi_models_dir(&fixture.root));
        assert_eq!(
            models.len(),
            scale,
            "{scale} 元素规模：模型 toml 份数须等于元素数（每元素一份）"
        );

        let baseline = run_full(&fixture.root);
        assert_eq!(
            baseline.model.elements, scale as u32,
            "{scale} 元素规模：模型读数与夹具规模一致"
        );
        assert_eq!(
            baseline.model.relations, 0,
            "{scale} 元素规模：夹具零关系声明"
        );
        assert!(
            baseline.model.structural_errors.is_empty(),
            "{scale} 元素规模：零结构诊断（落点镜像 FQN / 平级 FQN 无孤儿）：{:?}",
            baseline.model.structural_errors.first()
        );
        assert_eq!(
            baseline.scan.scanned_files, fixture.files as u32,
            "{scale} 元素规模：可判源文件数须等于夹具落盘数"
        );
        if scale == 0 {
            assert_eq!(
                baseline.status,
                ArchiCheckStatus::Skipped,
                "零个 `*.toml` ⇒ skipped（冷启动空模型不检查）"
            );
            assert_eq!(fixture.files, 0, "0 元素规模零源文件");
        } else {
            assert_eq!(
                baseline.warnings.len(),
                fixture.strict_pairs + fixture.warn_pairs,
                "{scale} 元素规模：两档未声明依赖同进 `warnings[]`"
            );
            assert!(
                !baseline.scan.matched.is_empty(),
                "{scale} 元素规模：元素认领到源文件（归属索引真的走了一遍）"
            );
        }

        let budget = sample_budget();
        let mut samples: Vec<Duration> = Vec::with_capacity(budget);
        for _ in 0..budget {
            let started = Instant::now();
            let report = run_full(&fixture.root);
            samples.push(started.elapsed());
            assert_eq!(
                report.model.elements, scale as u32,
                "{scale} 元素规模：计时样本的模型读数稳定"
            );
        }
        let p95 = percentile(&samples, 95);
        println!(
            "—— 规模边界：{scale} 元素 / {} 源文件 / {} 份模型 toml —— p95 = {:.1} ms",
            fixture.files,
            models.len(),
            millis(p95)
        );
        if cfg!(debug_assertions) {
            assert!(
                p95 < DEBUG_SANITY_LINE,
                "{scale} 元素规模 debug 连通性上限被突破：p95 = {:.1} ms",
                millis(p95)
            );
            continue;
        }
        assert!(
            p95 <= HARD_LINE,
            "{scale} 元素规模的单次检查 p95 越硬线 {:.1} s：实际 {:.1} ms",
            HARD_LINE.as_secs_f64(),
            millis(p95)
        );
    }
}
