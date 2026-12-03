//! `scan`（扫描编排单点）的单元测试：枚举 → 排除 → 归属 → 双解析器抽取 →
//! 跨元素边聚合，`scannedFiles` 计数不变量与扫描范围白名单（`files`）的分流，取消与
//! 留痕，以及 `inline_ignore` 的行号 / 理由文本边界。
//!
//! 零 mock：真实临时目录 + 真实 `ignore::WalkBuilder` + 真实 `ExcludeSet` /
//! `OwnerIndex` / `TsResolver` / `RustResolver` 组合（编排语义即被测对象）；
//! 取消用真实 `CancelFlag` 原子。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::cancel::CancelFlag;

use crate::drift::CheckError;
use crate::dto::{ApiStatus, ArchiElement, ElementKind, GateTier, NodeMark};

use super::exclude::DEFAULT_EXCLUDE_RULES;
use super::{
    inline_ignore, is_source_file, normalize_names, posix, scan, walk_source_files, DependencyEdge,
    ImportFact, ScanInput, ScanOutcome,
};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-scan-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 落一个 repo 相对文件（自动建父目录）。
    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }

    /// 全量字节快照（相对路径 → 字节；用于「零写盘」对拍）。
    fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut frontier: Vec<PathBuf> = vec![self.0.clone()];
        while let Some(dir) = frontier.pop() {
            let Ok(read) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    frontier.push(path);
                    continue;
                }
                let relative = path
                    .strip_prefix(&self.0)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                entries.insert(relative, fs::read(&path).expect("读文件失败"));
            }
        }
        entries
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 元素构造器（`path` 原文直传）。
fn element(fqn: &str, gate: GateTier, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        gate,
        api: ApiStatus::Declared,
        entry: None,
        path: paths.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01-test.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    }
}

/// 两元素模型（`App.Auth` / `App.Billing`，各持 `./src/auth/` 与 `./src/billing/`）。
fn two_element_model() -> Vec<ArchiElement> {
    vec![
        element("App.Auth", GateTier::Warn, &["./src/auth/"]),
        element("App.Billing", GateTier::Warn, &["./src/billing/"]),
    ]
}

/// 全仓扫描（`files: None`，判定的唯一口径）。
fn scan_full<'a>(
    root: &'a Path,
    elements: &'a [ArchiElement],
    exclude: &'a [String],
) -> Result<ScanOutcome, CheckError> {
    scan(ScanInput {
        root,
        files: None,
        exclude,
        elements,
        cancel: CancelFlag::never(),
    })
}

/// 白名单扫描（`files: Some(list)`，只留清单内的源文件——`relation` 的按需取样形态）。
fn scan_incremental<'a>(
    root: &'a Path,
    elements: &'a [ArchiElement],
    exclude: &'a [String],
    changed: &'a [String],
) -> Result<ScanOutcome, CheckError> {
    scan(ScanInput {
        root,
        files: Some(changed),
        exclude,
        elements,
        cancel: CancelFlag::never(),
    })
}

/// 边摘要（`(from, to, file, line, specifier, type_only, inline_ignore)`）。
fn edge_summary(
    edge: &DependencyEdge,
) -> (String, String, String, u32, String, bool, Option<String>) {
    (
        edge.from.clone(),
        edge.to.clone(),
        edge.file.clone(),
        edge.line,
        edge.specifier.clone(),
        edge.type_only,
        edge.inline_ignore.clone(),
    )
}

/// 字符串切片 → 配置 / 变更集向量。
fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

// ---------------------------------------------------------------------------
// 正向：全链路单跨元素边
// ---------------------------------------------------------------------------

/// 正向：跨元素单条 import → `edges` 恰 1 条（from / to 按归属单点、file 仓相对
/// `/` 分隔、`line > 0`、specifier 原文、`type_only = false`、`inline_ignore =
/// None`），`matched[]` 两元素且 files 字典序，`unmatched_files` 空。
#[test]
fn 全链路单跨元素边() {
    let temp = TempDir::new("single-edge");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = two_element_model();
    let outcome = scan_full(temp.root(), &elements, &[]).expect("全量扫描应成功");

    assert_eq!(outcome.edges.len(), 1, "恰一条跨元素边");
    let edge = &outcome.edges[0];
    assert_eq!(edge.from, "App.Billing", "引入方按归属单点");
    assert_eq!(edge.to, "App.Auth", "被引入方按归属单点");
    assert_eq!(edge.file, "src/billing/x.ts", "file 为仓相对 / 分隔");
    assert_eq!(edge.line, 1, "行号为 1 起始且 > 0");
    assert_eq!(edge.specifier, "../auth/token", "specifier 原文");
    assert!(!edge.type_only, "普通 import 非 type-only");
    assert_eq!(edge.inline_ignore, None, "无内联豁免标记");

    assert_eq!(
        outcome
            .report
            .matched
            .iter()
            .map(|entry| (entry.element.as_str(), entry.files.clone()))
            .collect::<Vec<(&str, Vec<String>)>>(),
        vec![
            ("App.Auth", vec!["src/auth/token.ts".to_owned()]),
            ("App.Billing", vec!["src/billing/x.ts".to_owned()]),
        ],
        "matched[] 按元素 FQN 字典序、files 字典序"
    );
    assert!(
        outcome.report.unmatched_files.is_empty(),
        "两文件均有主 ⇒ unmatched 空"
    );
}

/// 边界：同元素两文件互 import → `edges` 空且 `unresolved` 空（同元素内不报是判定
/// 对象边界，非留痕项）。
#[test]
fn 同元素内边剔除() {
    let temp = TempDir::new("same-element");
    temp.write(
        "src/auth/token.ts",
        "import { helper } from './helper';\nexport const token = 1;\n",
    );
    temp.write(
        "src/auth/helper.ts",
        "import { token } from './token';\nexport const helper = 2;\n",
    );
    let elements = vec![element("App.Auth", GateTier::Warn, &["./src/auth/"])];
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert!(outcome.edges.is_empty(), "同元素内边不进判定面");
    assert!(
        outcome.report.unresolved.is_empty(),
        "同元素内边不是留痕项：{:?}",
        outcome.report.unresolved
    );
}

/// 正向：同一 `(from, to)` 在 3 文件各 1 处 → `edges` 3 行（`scan` 只出事实，按元素
/// 对聚合归 `drift`）。
#[test]
fn 逐文件一行不聚合() {
    let temp = TempDir::new("no-aggregation");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    for index in 0..3 {
        temp.write(
            &format!("src/billing/f{index}.ts"),
            "import { token } from '../auth/token';\n",
        );
    }
    let elements = two_element_model();
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(
        outcome.edges.len(),
        3,
        "scan 逐文件逐条出事实，不按元素对聚合"
    );
    let mut files: Vec<&str> = outcome
        .edges
        .iter()
        .map(|edge| edge.file.as_str())
        .collect();
    files.sort();
    assert_eq!(
        files,
        vec![
            "src/billing/f0.ts",
            "src/billing/f1.ts",
            "src/billing/f2.ts"
        ],
        "三条边各来自一个文件"
    );
}

// ---------------------------------------------------------------------------
// 正向 / 边界：排除面
// ---------------------------------------------------------------------------

/// 正向（AC-1）：七类测试文件形态各被排除并逐条留痕（`rule` 为命中的具体
/// glob），且跨元素 import 不产边。
#[test]
fn 测试文件排除留痕七形态() {
    let cases = [
        ("src/billing/a.test.ts", "**/*.test.ts"),
        ("src/billing/a.spec.tsx", "**/*.spec.tsx"),
        ("src/billing/__tests__/a.ts", "**/__tests__/**"),
        ("crates/x/src/a_test.rs", "**/*_test.rs"),
        ("src/billing/tests/a.ts", "**/tests/**"),
        ("src/billing/fixtures/a.ts", "**/fixtures/**"),
        ("src/billing/__mocks__/a.ts", "**/__mocks__/**"),
    ];
    for (probe, rule) in cases {
        let temp = TempDir::new("excluded");
        temp.write("src/auth/token.ts", "export const token = 1;\n");
        temp.write(probe, "import { token } from '../auth/token';\n");
        let elements = two_element_model();
        let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
        assert!(
            outcome.edges.is_empty(),
            "{probe} 被排除后不产边：{:?}",
            outcome.edges
        );
        assert_eq!(
            outcome
                .report
                .excluded
                .iter()
                .map(|entry| (entry.file.as_str(), entry.rule.as_str()))
                .collect::<Vec<(&str, &str)>>(),
            vec![(probe, rule)],
            "{probe} 的排除留痕逐条在案"
        );
        assert_eq!(
            outcome.report.scanned_files, 1,
            "可判源文件仅 token.ts（被排除者不计入）"
        );
    }
}

/// 边界（AC-1）：配置 `exclude` 追加而非替换——`src/legacy/**` 与默认规则各命中
/// 一条，`rule` 各异。
#[test]
fn 配置追加不替换() {
    let temp = TempDir::new("append");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/legacy/old.ts",
        "import { token } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/a.test.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = two_element_model();
    let exclude = strings(&["src/legacy/**"]);
    let outcome = scan_full(temp.root(), &elements, &exclude).expect("扫描应成功");
    let mut excluded: Vec<(String, String)> = outcome
        .report
        .excluded
        .iter()
        .map(|entry| (entry.file.clone(), entry.rule.clone()))
        .collect();
    excluded.sort();
    assert_eq!(
        excluded,
        vec![
            (
                "src/billing/a.test.ts".to_owned(),
                "**/*.test.ts".to_owned()
            ),
            ("src/legacy/old.ts".to_owned(), "src/legacy/**".to_owned()),
        ],
        "配置规则与默认规则各命中一条（追加，非替换）"
    );
    assert!(outcome.edges.is_empty(), "两文件均被排除 ⇒ 零边");
}

/// 边界（AC-1）：工作区 `.dev-team/config.json` 的 `tests[].excludes` 对扫描面零
/// 影响（前后两次扫描逐值相同）。
#[test]
fn 工作区测试scope零耦合() {
    let temp = TempDir::new("workspace-config");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = two_element_model();
    let before = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");

    temp.write(
        ".dev-team/config.json",
        "{\n  \"tests\": [{ \"excludes\": [\"src/\"] }]\n}\n",
    );
    let after = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");

    assert_eq!(
        before.report.scanned_files, after.report.scanned_files,
        "工作区测试 scope 变化不得改变扫描面"
    );
    assert_eq!(
        before.report.excluded, after.report.excluded,
        "排除留痕逐值不变"
    );
    assert_eq!(
        before.edges.len(),
        after.edges.len(),
        "跨元素边逐值不变（scan 零读工作区配置）"
    );
}

// ---------------------------------------------------------------------------
// 边界：计数不变量
// ---------------------------------------------------------------------------

/// 边界（D22）：`scanned_files == 可判源文件数 − excluded.len()` 恒成立（零可判 /
/// 全部被排除 / 单文件三形态），`unresolved` 不计入计数。
#[test]
fn scanned_files不变量() {
    // 形态一：零可判源文件。
    let empty = TempDir::new("no-source");
    empty.write("README.md", "# 无源文件\n");
    let elements = two_element_model();
    let outcome = scan_full(empty.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.report.scanned_files, 0, "零源文件");
    assert_eq!(outcome.report.excluded.len(), 0, "零排除");

    // 形态二：全部被排除。
    let all_excluded = TempDir::new("all-excluded");
    all_excluded.write("src/auth/a.test.ts", "// 测试\n");
    all_excluded.write("src/auth/b.spec.ts", "// 测试\n");
    let outcome = scan_full(all_excluded.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.report.scanned_files, 0, "全部被排除 ⇒ 零可判");
    assert_eq!(outcome.report.excluded.len(), 2, "两条排除留痕");
    assert_eq!(
        outcome.report.scanned_files as usize,
        2 - outcome.report.excluded.len(),
        "不变量：可判数 = 候选数 − 排除数"
    );

    // 形态三：单文件 + 一条不可判定留痕（unresolved 不计入 scanned_files）。
    let single = TempDir::new("single-file");
    single.write(
        "src/auth/x.ts",
        "import('./dynamic');\nexport const x = 1;\n",
    );
    let outcome = scan_full(single.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.report.scanned_files, 1, "单文件可判");
    assert_eq!(outcome.report.unresolved.len(), 1, "动态导入一条留痕");
    assert_eq!(
        outcome.report.scanned_files, 1,
        "unresolved 不计入 scanned_files"
    );
}

/// 边界：扫描范围白名单分流——`None` 扫全仓；`Some([])` 零可判；清单外的源文件不扫；
/// 清单内的测试文件仍被排除矩阵收走（排除在归属之前）。
#[test]
fn 扫描范围白名单分流() {
    let temp = TempDir::new("changed-files");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/auth/a.test.ts", "// 测试\n");
    let elements = two_element_model();

    let full = scan_full(temp.root(), &elements, &[]).expect("全量扫描应成功");
    assert_eq!(
        full.report.scanned_files, 1,
        "全仓口径：只收源文件且测试文件被排除"
    );

    let empty_changed = scan_incremental(temp.root(), &elements, &[], &[]).expect("扫描应成功");
    assert_eq!(
        empty_changed.report.scanned_files, 0,
        "空白名单不扫（只留清单内的源文件）"
    );

    let doc_only = scan_incremental(
        temp.root(),
        &elements,
        &[],
        &strings(&["README.md", "package.json"]),
    )
    .expect("扫描应成功");
    assert_eq!(doc_only.report.scanned_files, 0, "非源扩展名不构成可判文件");

    let with_test = scan_incremental(
        temp.root(),
        &elements,
        &[],
        &strings(&["src/auth/a.test.ts"]),
    )
    .expect("扫描应成功");
    assert_eq!(
        with_test.report.excluded.len(),
        1,
        "清单命中后仍进 excluded[]（排除在归属之前）"
    );
    assert_eq!(with_test.report.scanned_files, 0, "被排除 ⇒ 零可判");
}

/// 正向：增量只扫变更集——未变更的跨元素文件不产边。
#[test]
fn 增量模式只扫变更集() {
    let temp = TempDir::new("incremental-only");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/changed.ts",
        "import { token } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/unchanged.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = two_element_model();
    let changed = strings(&["src/billing/changed.ts"]);
    let outcome = scan_incremental(temp.root(), &elements, &[], &changed).expect("扫描应成功");
    assert_eq!(outcome.edges.len(), 1, "只出变更集的边");
    assert_eq!(
        outcome.edges[0].file, "src/billing/changed.ts",
        "edges[].file 必须落在变更集内"
    );
    assert_eq!(outcome.report.scanned_files, 1, "只扫变更集内文件");

    let no_change = scan_incremental(temp.root(), &elements, &[], &[]).expect("扫描应成功");
    assert!(no_change.edges.is_empty(), "零变更集 ⇒ 零边");
}

/// 边界：白名单 1000 条（多数不存在）→ 不 panic 且零可判。
#[test]
fn 大列表边界() {
    let temp = TempDir::new("large-changed");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let elements = two_element_model();
    let mut changed: Vec<String> = Vec::new();
    for index in 0..1000 {
        changed.push(format!("src/missing/f{index}.ts"));
    }
    let outcome = scan_incremental(temp.root(), &elements, &[], &changed).expect("不 panic");
    assert_eq!(outcome.report.scanned_files, 0, "均不存在 ⇒ 零可判");
}

// ---------------------------------------------------------------------------
// 异常：取消与留痕
// ---------------------------------------------------------------------------

/// 异常：`cancel` 预置位 → `Err(CheckError::Stopped)`（零部分结果）。
#[test]
#[allow(non_snake_case)]
fn 取消返回Stopped() {
    let temp = TempDir::new("cancel");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let elements = two_element_model();
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let outcome = scan(ScanInput {
        root: temp.root(),
        files: None,
        exclude: &[],
        elements: &elements,
        cancel,
    });
    match outcome {
        Err(error) => assert_eq!(error, CheckError::Stopped, "取消必须是 Stopped"),
        Ok(_) => panic!("取消置位后不应返回部分结果"),
    }
}

/// 边界（D6）：「源文件归 `off` 元素 → 计 `unmatched_files[]`、零违例，但依赖
/// 照常抽取」——抽取是事实面、定级才是结论面；`off` MUST NOT 让事实面消失（否则
/// gate 全 `off` 的工程会把全部声明边误判成「声明未兑现」）。
#[test]
fn off元素覆盖源文件仍抽取依赖() {
    let temp = TempDir::new("off-source");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/legacy/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = vec![
        element("App.Auth", GateTier::Strict, &["./src/auth/"]),
        element("App.Legacy", GateTier::Off, &["./src/legacy/"]),
    ];
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert!(
        !outcome
            .report
            .unmatched_files
            .contains(&"src/legacy/x.ts".to_owned()),
        "`off` 覆盖的文件不进 unmatched（归属不读档位）：{:?}",
        outcome.report.unmatched_files
    );
    assert!(
        outcome
            .report
            .matched
            .iter()
            .any(|entry| entry.element == "App.Legacy"),
        "`off` 元素同样进 matched[]（归属是事实面、零定级语义）"
    );
    assert_eq!(outcome.edges.len(), 1, "依赖照常抽取成边");
    assert_eq!(
        edge_summary(&outcome.edges[0]),
        (
            "App.Legacy".to_owned(),
            "App.Auth".to_owned(),
            "src/legacy/x.ts".to_owned(),
            1,
            "../auth/token".to_owned(),
            false,
            None,
        ),
        "off 源文件的边事实完整（定级由 drift 只看引入方决定）"
    );
}

/// 异常（AC-2 交汇）：同长多命中的文件 → 进 `unmatched_files`、不进 `matched[]`、
/// 零边，并产一条 `ambiguousOwner` 事实留痕（不任选）。
#[test]
fn 归属不确定留痕() {
    let temp = TempDir::new("ambiguous");
    temp.write("src/aa/x.ts", "import { token } from '../auth/token';\n");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let elements = vec![
        element("App.Zeta", GateTier::Warn, &["src/aa/"]),
        element("App.Alpha", GateTier::Warn, &["src/aa/"]),
        element("App.Auth", GateTier::Warn, &["src/auth/"]),
    ];
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert!(
        outcome
            .report
            .unmatched_files
            .contains(&"src/aa/x.ts".to_owned()),
        "归属不确定的文件计入 unmatched：{:?}",
        outcome.report.unmatched_files
    );
    assert!(
        !outcome
            .report
            .matched
            .iter()
            .any(|entry| entry.files.contains(&"src/aa/x.ts".to_owned())),
        "不任选 ⇒ 不进 matched[]"
    );
    assert!(outcome.edges.is_empty(), "归属不确定不产边");
    assert_eq!(outcome.findings.len(), 1, "一条 ambiguousOwner 事实留痕");
    assert_eq!(
        outcome.findings[0].kind,
        crate::drift::ArchiDriftKind::AmbiguousOwner,
        "留痕 kind 为 ambiguousOwner"
    );
}

/// 异常（AC-2 交汇）：模型含无 `path` 元素 → 该元素不进 `matched[]`，零归属副作用
/// （`noPath` 条目由 `drift` 装配）。
#[test]
fn path缺失元素不进matched() {
    let temp = TempDir::new("no-path");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let elements = vec![
        element("App.Auth", GateTier::Warn, &["./src/auth/"]),
        element("App.NoPath", GateTier::Warn, &[]),
    ];
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(
        outcome.report.matched.len(),
        1,
        "只有声明 path 的元素可归属"
    );
    assert_eq!(
        outcome.report.matched[0].element, "App.Auth",
        "归属到持 path 者"
    );
    assert!(
        !outcome
            .report
            .matched
            .iter()
            .any(|entry| entry.element == "App.NoPath"),
        "无 path 元素不进 matched[]"
    );
    assert!(
        !outcome
            .report
            .unmatched_files
            .contains(&"src/auth/token.ts".to_owned()),
        "无 path 元素不产生归属副作用"
    );
}

/// 异常（AC-3）：动态 `import()` / `require()` 逐条进 `unresolved`；不可落盘的
/// specifier 静默丢边（不冒充留痕、不产边）。
#[test]
fn 未解析留痕三形态() {
    let temp = TempDir::new("unresolved");
    temp.write(
        "src/auth/dynamic.ts",
        "import('../billing/lazy');\nexport const dynamic = 1;\n",
    );
    temp.write(
        "src/auth/common.ts",
        "require('../billing/lazy');\nexport const common = 1;\n",
    );
    temp.write(
        "src/auth/missing.ts",
        "import { lazy } from '../billing/nowhere';\nexport const missing = 1;\n",
    );
    temp.write("src/billing/lazy.ts", "export const lazy = 1;\n");
    let elements = two_element_model();
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");

    let files: Vec<&str> = outcome
        .report
        .unresolved
        .iter()
        .map(|entry| entry.file.as_str())
        .collect();
    assert_eq!(
        files,
        vec!["src/auth/common.ts", "src/auth/dynamic.ts"],
        "动态导入与 require 两形态逐条留痕（按文件字典序）"
    );
    assert!(
        outcome
            .report
            .unresolved
            .iter()
            .all(|entry| !entry.message.is_empty()),
        "留痕文案非空"
    );
    assert!(
        outcome.edges.is_empty(),
        "不可落盘 specifier 静默丢边（不冒充违例、不留痕）：{:?}",
        outcome.edges
    );
}

/// 异常：`changed` 指向不存在的文件 → 不 panic，不留痕（既不进 `unresolved` 也不进
/// `excluded`），计数不变量仍成立。
#[test]
fn 源文件读盘失败不panic() {
    let temp = TempDir::new("missing-source");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let elements = two_element_model();
    let changed = strings(&["src/auth/token.ts", "src/auth/deleted.ts"]);
    let outcome = scan_incremental(temp.root(), &elements, &[], &changed).expect("不 panic");
    assert!(
        outcome.report.unresolved.is_empty(),
        "不存在的变更项不留痕：{:?}",
        outcome.report.unresolved
    );
    assert!(
        outcome.report.excluded.is_empty(),
        "不存在的变更项不进 excluded"
    );
    assert_eq!(
        outcome.report.scanned_files, 1,
        "白名单内存在的那份源文件照实计入（不存在的项被过滤）"
    );
}

/// 边界：扫描前后 tempdir 全量字节快照相等（`archi` 只读盘纪律的装置化断言）。
#[test]
fn 零写盘() {
    let temp = TempDir::new("no-write");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    temp.write("src/auth/broken.ts", "const x = ((((\n");
    let elements = two_element_model();
    let before = temp.snapshot();
    let _ = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    let after = temp.snapshot();
    assert_eq!(before, after, "扫描前后字节快照必须相等（零写盘）");
}

// ---------------------------------------------------------------------------
// inline_ignore：行位置与理由文本
// ---------------------------------------------------------------------------

/// 正向：注释行自身作为 `line` 传入 → `Some(reason)`。
#[test]
fn inline_ignore同行命中() {
    let source = "const a = 1;\nconst b = 2;\nconst c = 3;\nconst d = 4;\n// archi-ignore-next-line: 迁移期\nimport { token } from './token';\n";
    assert_eq!(
        inline_ignore(source, 5),
        Some("迁移期".to_owned()),
        "注释行自身即命中（取该行与上一行）"
    );
}

/// 正向：注释写在 import 的上一行 → 同样 `Some(reason)`（与「同行」同权）。
#[test]
fn inline_ignore上一行命中() {
    let source = "const a = 1;\nconst b = 2;\nconst c = 3;\n// archi-ignore-next-line: 迁移期\nimport { token } from './token';\n";
    assert_eq!(
        inline_ignore(source, 5),
        Some("迁移期".to_owned()),
        "第 5 行 import 的上一行（第 4 行）注释生效"
    );
}

/// 边界：理由文本形态——空理由 / 纯空白 / 无冒号 / 大小写变体 → 全 `None`；
/// 含 `\0` / emoji / >1000 chars 的理由原样返回；`\r\n` 行尾仍命中。
#[test]
fn inline_ignore理由文本边界() {
    let empty_reason = "// archi-ignore-next-line:\nimport a from './a';\n";
    assert_eq!(inline_ignore(empty_reason, 2), None, "空理由视为未标记");

    let blank_reason = "// archi-ignore-next-line:    \nimport a from './a';\n";
    assert_eq!(inline_ignore(blank_reason, 2), None, "纯空白理由视为未标记");

    let no_colon = "// archi-ignore-next-line\nimport a from './a';\n";
    assert_eq!(inline_ignore(no_colon, 2), None, "缺冒号不命中");

    let case_variant = "// Archi-Ignore-Next-Line: x\nimport a from './a';\n";
    assert_eq!(
        inline_ignore(case_variant, 2),
        None,
        "词面精确（大小写敏感）"
    );

    let nul_reason = "// archi-ignore-next-line: 含\u{0}空字符\nimport a from './a';\n";
    assert_eq!(
        inline_ignore(nul_reason, 2),
        Some("含\u{0}空字符".to_owned()),
        "理由含 NUL 原样返回"
    );

    let emoji_reason = "// archi-ignore-next-line: 迁移期🎯\nimport a from './a';\n";
    assert_eq!(
        inline_ignore(emoji_reason, 2),
        Some("迁移期🎯".to_owned()),
        "理由含 emoji 原样返回"
    );

    let long_reason = format!(
        "// archi-ignore-next-line: {}\nimport a from './a';\n",
        "长".repeat(1200)
    );
    assert_eq!(
        inline_ignore(&long_reason, 2),
        Some("长".repeat(1200)),
        ">1000 chars 的理由原样返回（不截断）"
    );

    let crlf = "// archi-ignore-next-line: 迁移期\r\nimport a from './a';\r\n";
    assert_eq!(
        inline_ignore(crlf, 2),
        Some("迁移期".to_owned()),
        "\\r\\n 行尾仍命中（trim 掉 CR）"
    );
}

/// 边界：行号边界——`line = 1` 只看该行；`line = 0` 位置未知 → `None`；越界 →
/// `None`；空源 → `None`。
#[test]
fn inline_ignore行号边界() {
    let source = "import a from './a';\nconst b = 1;\n";
    assert_eq!(
        inline_ignore(source, 1),
        None,
        "首行无注释 ⇒ None（只看该行）"
    );
    assert_eq!(inline_ignore(source, 0), None, "line = 0 = 位置未知");
    assert_eq!(
        inline_ignore(source, 99),
        None,
        "行号超总行数 ⇒ 越界即 None"
    );
    assert_eq!(inline_ignore("", 1), None, "空源 ⇒ None");

    let first_line_comment = "// archi-ignore-next-line: 首行\nimport a from './a';\n";
    assert_eq!(
        inline_ignore(first_line_comment, 1),
        Some("首行".to_owned()),
        "line = 1 时该行自身可命中"
    );
}

// ---------------------------------------------------------------------------
// 装配面回归：边摘要形状与默认排除常量同源
// ---------------------------------------------------------------------------

/// 边界：`edge_summary` 逐字段取到实值（防字段语义漂移），默认排除常量非空。
#[test]
fn 边字段面与默认排除常量() {
    let temp = TempDir::new("edge-shape");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import type { Token } from '../auth/token';\n",
    );
    let elements = two_element_model();
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.edges.len(), 1, "type-only import 同为一条事实");
    assert_eq!(
        edge_summary(&outcome.edges[0]),
        (
            "App.Billing".to_owned(),
            "App.Auth".to_owned(),
            "src/billing/x.ts".to_owned(),
            1,
            "../auth/token".to_owned(),
            true,
            None,
        ),
        "type-only 只标注 `type_only`，specifier / 行号 / 豁免面逐字段在案"
    );
    assert_eq!(DEFAULT_EXCLUDE_RULES.len(), 13, "默认排除常量单点");
}

// ===========================================================================
// 提权三 helper 的行为回归（`walk_source_files` / `is_source_file` / `posix`
// 由私有提升为 `pub(crate)`，供文件树复用；语义零变化）
// ===========================================================================

/// 枚举面相对根（`walk_source_files` 返回绝对路径，此处转 repo 相对 POSIX）。
fn relative_sources(root: &Path) -> Vec<String> {
    let mut paths: Vec<String> = walk_source_files(root)
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .map(|relative| posix(&relative.to_string_lossy()))
        .collect();
    paths.sort();
    paths
}

/// 正向（AC-8 / 提权后行为回归）：五扩展名收、六类剪枝项一律不收。
#[test]
fn 遍历枚举面与六类剪枝() {
    let temp = TempDir::new("walk-face");
    for path in [
        "src/a.rs",
        "src/b.ts",
        "src/c.tsx",
        "src/d.js",
        "src/e.jsx",
        "src/f.md",
        "target/x.rs",
        "node_modules/y.js",
        "dist/z.ts",
        "build/w.ts",
        ".git/v.ts",
        ".hidden/u.ts",
    ] {
        temp.write(path, "x\n");
    }

    let walked = relative_sources(temp.root());
    assert_eq!(
        walked,
        vec![
            "src/a.rs",
            "src/b.ts",
            "src/c.tsx",
            "src/d.js",
            "src/e.jsx",
            "src/f.md"
        ],
        "六类剪枝项零命中；扩展名收面不在本函数（`src/f.md` 在场，由 is_source_file 过滤）"
    );
    // 绝对路径形态：每条均以 root 起头
    for path in walk_source_files(temp.root()) {
        assert!(
            path.starts_with(temp.root()),
            "{path:?} 应以观察根起头（不做 canonicalize）"
        );
    }
}

/// 异常（AC-8 / 提权后行为回归）：`.gitignore` 命中项由遍历器跳过，MUST NOT 由
/// 本函数二次过滤。
#[test]
fn 遍历感知版本控制忽略文件() {
    let temp = TempDir::new("walk-gitignore");
    // `git_ignore` 语义要求观察根是仓库边界（`.git` 在场），否则整条不生效
    fs::create_dir_all(temp.root().join(".git")).expect("建 .git 目录");
    temp.write(".gitignore", "ignored/**\n");
    temp.write("ignored/a.ts", "export const a = 1;\n");
    temp.write("src/b.ts", "export const b = 1;\n");

    assert_eq!(
        relative_sources(temp.root()),
        vec!["src/b.ts"],
        "忽略项由遍历器跳过"
    );
}

/// 边界（AC-8 / 提权后行为回归）：不存在路径 / 空目录 → 空 `Vec`；相对根照旧
/// 以该相对根起头（无 canonicalize）。
#[test]
fn 遍历对不存在与空目录返回空() {
    assert!(
        walk_source_files(Path::new("archi-no-such-root-for-test")).is_empty(),
        "不存在路径 → 空 Vec 不 panic"
    );

    let empty = TempDir::new("walk-empty");
    assert!(
        walk_source_files(empty.root()).is_empty(),
        "空目录 → 空 Vec"
    );

    // 相对根照原样交给遍历器（不 canonicalize）：cwd 下无该路径 ⇒ 空 Vec
    assert!(
        walk_source_files(Path::new("archi-no-such-relative-root")).is_empty(),
        "相对根不存在 ⇒ 空 Vec（不解析为绝对路径）"
    );
}

/// 正向（AC-8 / 提权后行为回归）：五扩展名逐值收、五类非法值拒、深路径照收。
#[test]
fn 源文件判据五扩展名与非法值() {
    for accepted in ["a.rs", "a.ts", "a.tsx", "a.js", "a.jsx", "src/deep/a.rs"] {
        assert!(is_source_file(accepted), "{accepted} 应判为源文件");
    }
    for rejected in ["a.py", "a.md", "a.json", "a", "a.RS"] {
        assert!(!is_source_file(rejected), "{rejected} 应判为非源文件");
    }
}

/// 边界（AC-8 / 提权后行为回归）：空串 / 点 / 空扩展名 / 末段非源 / 超长 /
/// emoji 一律按末段扩展名判且不 panic。
#[test]
fn 源文件判据字符串边界不panic() {
    let cases: [(&str, bool); 6] = [
        ("", false),
        (".", false),
        ("a.", false),
        ("a.rs.bak", false),
        ("a🚀.rs", true),
        ("a\n.rs", true),
    ];
    for (probe, expected) in cases {
        assert_eq!(
            is_source_file(probe),
            expected,
            "{probe:?} 按末段扩展名判（不 panic）"
        );
    }
    let long = format!("{}.rs", "a".repeat(1200));
    assert!(is_source_file(&long), "超长路径照常按末段判");
}

/// 异常（AC-8）：判据只看末段扩展名——裸词 / 尾 `/` / 空 stem 逐值钉死语义。
#[test]
fn 源文件判据只看末段扩展名() {
    // 裸词无点 ⇒ 非源
    assert!(!is_source_file("rs"), "裸词 `rs` 不是源文件");
    // 尾 `/`：末段为空串 ⇒ 无点 ⇒ 非源
    assert!(!is_source_file("src/a.rs/"), "尾 `/` 令末段为空 ⇒ 非源");
    // 空 stem：扩展名仍是 `rs` ⇒ 与 `rsplit_once('.')` 语义一致（判为源）
    assert_eq!(
        is_source_file(".rs"),
        ".rs".rsplit_once('.').is_some_and(|(_, extension)| {
            ["ts", "tsx", "js", "jsx", "rs"].contains(&extension)
        }),
        "`.rs` 的结果与 rsplit_once 语义一致"
    );
    // NUL 尾部属末段扩展名的一部分 ⇒ 不在白名单内（不 panic）
    assert!(!is_source_file("a.rs\0"), "NUL 尾部使扩展名不匹配");
}

/// 正向（AC-8 / 事实校准 1 / 提权后行为回归）：`\` → `/`、循环剥前导 `./`、
/// 幂等。
#[test]
fn 路径归一三形态与幂等() {
    assert_eq!(posix(r"a\b\c"), "a/b/c", "反斜杠归一为正斜杠");
    assert_eq!(posix("./a/b"), "a/b", "剥前导 ./");
    assert_eq!(posix("././a/b"), "a/b", "循环剥前导 ./");
    assert_eq!(posix("a/b"), "a/b", "已归一形态幂等");
}

/// 异常（AC-8）：本函数只做两件事——不做过量归一（中间段 / 重复分隔符 / 前导
/// `/` / 隐藏目录点名一律不动）。
#[test]
fn 路径归一只处理前导与分隔符() {
    assert_eq!(posix(".hidden/a"), ".hidden/a", "`.hidden` 不是 `./`，原样");
    assert_eq!(posix("a/./b"), "a/./b", "中间段不归一");
    assert_eq!(posix("//a/b"), "//a/b", "不折叠重复分隔符");
    assert_eq!(posix("/abs/path"), "/abs/path", "不剥前导 `/`");
}

/// 边界（AC-8）：空串 / 点 / 尾 `/` / 超长 / emoji 形态不 panic 且语义可判。
#[test]
fn 路径归一字符串边界与尾斜杠() {
    assert_eq!(posix(""), "", "空串归一为空串");
    assert_eq!(posix("."), ".", "`.` 非 `./` 形态，不剥");
    assert_eq!(
        posix("a/b/"),
        "a/b/",
        "尾 `/` 不被去除（尾剥离归 OwnerIndex::normalize，两函数职责不同）"
    );
    let long = format!("{}/x.ts", "a".repeat(1200));
    assert_eq!(posix(&long), long, "超长路径原样");
    assert_eq!(posix("./🚀/x.ts"), "🚀/x.ts", "emoji 段照常归一");
}

/// 异常（AC-6 / 事实校准 1）：三 helper 提权后仍是单源——`mod.rs` 内零第二份
/// 遍历实现、`is_source_file` 恰一处定义、三处签名均为 `pub(crate) fn`。
#[test]
fn 三helper提权保持单源() {
    let source = include_str!("mod.rs");
    for signature in [
        "pub(crate) fn walk_source_files(root: &Path)",
        "pub(crate) fn is_source_file(rel: &str) -> bool",
        "pub(crate) fn posix(path: &str) -> String",
    ] {
        assert_eq!(
            source.matches(signature).count(),
            1,
            "{signature} 恰一处定义"
        );
    }
    assert_eq!(
        source.matches("fn is_source_file").count(),
        1,
        "扩展名判据单点（零复制）"
    );
    // `read_dir` 只在注释里出现（遍历唯一实现是 WalkBuilder）
    let code_lines = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains("read_dir"))
        .count();
    assert_eq!(code_lines, 0, "遍历面零 `read_dir` 自建实现");
}

/// 边界（报告面，AC-9）：`ArchiScanReport` 的字段面恰五键——穷举式结构体字面量本身
/// 即编译期判据（多一个 `mode` / `changed_files` 字段即编译失败），序列化键集与
/// `mod.rs` 源码双面无增量轴残留。
#[test]
fn 报告面无模式轴字段() {
    use crate::drift::report::ArchiScanReport;

    let report = ArchiScanReport {
        scanned_files: 0,
        excluded: Vec::new(),
        unmatched_files: Vec::new(),
        matched: Vec::new(),
        unresolved: Vec::new(),
    };
    let value = serde_json::to_value(&report).expect("报告面可序列化");
    let object = value.as_object().expect("报告面为 JSON 对象");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();

    assert_eq!(
        keys,
        vec![
            "excluded",
            "matched",
            "scannedFiles",
            "unmatchedFiles",
            "unresolved",
        ],
        "报告面恰五键（零 mode / 零 changedFiles）：{value}"
    );
    assert!(
        object.get("mode").is_none() && object.get("changedFiles").is_none(),
        "模式轴两键已离场：{value}"
    );

    let source = include_str!("mod.rs");
    for forbidden in ["mode", "changed", "changed_files", "changedFiles", "增量"] {
        assert!(
            !source.contains(forbidden),
            "扫描面零增量轴残留：{forbidden}"
        );
    }
}

/// 边界（`entry` 的零敏感面）：元素带显式 `entry`（合法 / 非法各一）→ 扫描结果与
/// `entry = None` 逐字段相同（扫描只吃 `path` / 配置）。
#[test]
fn 扫描面对entry零敏感() {
    let temp = TempDir::new("scan-entry-blind");
    temp.write(
        "src/auth/token.ts",
        "export const token = 1;
",
    );
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';
",
    );

    let baseline = scan_full(temp.root(), &two_element_model(), &[]).expect("全量扫描应成功");
    let mut with_entry = two_element_model();
    with_entry[0].entry = Some("src/auth/token.ts".to_owned());
    with_entry[1].entry = Some("/abs/illegal.ts".to_owned());
    let decorated = scan_full(temp.root(), &with_entry, &[]).expect("全量扫描应成功");

    assert_eq!(
        baseline.report.scanned_files, decorated.report.scanned_files,
        "扫描文件数与 `entry` 无关"
    );
    assert_eq!(
        baseline.report.matched, decorated.report.matched,
        "按元素聚合的归属结果逐字段相同"
    );
    assert_eq!(
        baseline.report.unmatched_files, decorated.report.unmatched_files,
        "未归属清单零差异"
    );
    assert_eq!(
        baseline.report.excluded, decorated.report.excluded,
        "排除清单零差异"
    );
    assert_eq!(
        baseline.edges.len(),
        decorated.edges.len(),
        "跨元素边数与 `entry` 无关"
    );
}

// ===========================================================================
// 名字面（`relation-api-dependency-check` / AC-2 / AC-3 / D7）
//
// `normalize_names` 是「去重 + 字典序」的唯一实现（两套抽取器与 `drift::edge_names`
// 都只转调它）；`ImportFact::new` 是唯一构造点（归一化在内，抽取器零二次归一）。
// 本文件同时承担归一单点的源码自证（无第二份实现 / 无绕过构造点的字面量）。
// ===========================================================================

/// 正向：`["b", "a", "b"]` → `["a", "b"]`（去重 + 字典序）。
#[test]
fn 名字归一去重并按字典序() {
    assert_eq!(
        normalize_names(strings(&["b", "a", "b"])),
        strings(&["a", "b"]),
        "去重且升序"
    );
}

/// 边界：空迭代器 → 空向量；单元素 → 原样一名。
#[test]
fn 名字归一空与单元素() {
    assert!(normalize_names(Vec::new()).is_empty(), "空迭代器 ⇒ 空向量");
    assert_eq!(normalize_names(strings(&["A"])), strings(&["A"]), "单元素");
}

/// 边界：超大列表（1200 名，乱序 + 大量重复）→ 长度 = 唯一名数、严格升序、零 panic。
#[test]
fn 名字归一超大列表严格升序() {
    let mut raw: Vec<String> = Vec::new();
    for index in (0..600).rev() {
        raw.push(format!("Name{index:04}"));
        raw.push(format!("Name{index:04}"));
    }
    let normalized = normalize_names(raw);
    assert_eq!(normalized.len(), 600, "唯一名数 600");
    let mut expected = normalized.clone();
    expected.sort();
    expected.dedup();
    assert_eq!(normalized, expected, "输出严格字典序且零重复");
}

/// 边界：大小写不同（`Agent` / `agent`）→ 两个名（逐字符，禁大小写折叠）。
#[test]
fn 名字归一大小写不折叠() {
    assert_eq!(
        normalize_names(strings(&["Agent", "agent"])),
        strings(&["Agent", "agent"]),
        "大小写是两个名字"
    );
}

/// 边界：已排序输入 → 输出逐字相同（幂等）。
#[test]
fn 名字归一幂等() {
    let sorted = strings(&["A", "B", "C"]);
    assert_eq!(normalize_names(sorted.clone()), sorted, "幂等");
}

/// 异常：特殊字符（emoji / `a::b` / 空串元素）→ 原样保留、零过滤零 panic（值面校验
/// 不在此处）。
#[test]
fn 名字归一特殊字符零过滤() {
    for probe in ["Agent🙂", "a::b", ""] {
        assert_eq!(
            normalize_names(strings(&[probe])),
            strings(&[probe]),
            "{probe:?} 原样保留"
        );
    }
}

/// 正向：`ImportFact::new("@/x", 12, false, ["B", "A"])` → 名字归一到 `["A", "B"]`，
/// `specifier` / `line` / `type_only` 原样。
#[test]
fn import_fact_new归一化在内() {
    let fact = ImportFact::new("@/x".to_owned(), 12, false, strings(&["B", "A"]));
    assert_eq!(fact.names, strings(&["A", "B"]), "构造点内归一");
    assert_eq!(fact.specifier, "@/x", "specifier 原样");
    assert_eq!(fact.line, 12, "line 原样");
    assert!(!fact.type_only, "type_only 原样");
}

/// 边界：空 names → 空向量（glob / `self` / default / namespace / `export *` 的合法
/// 形态）。
#[test]
fn import_fact_new空名字合法() {
    let fact = ImportFact::new("./x".to_owned(), 1, false, Vec::new());
    assert!(fact.names.is_empty(), "取不到名字是合法形态");
}

/// 边界：重复 names `["A", "A"]` → `["A"]`。
#[test]
fn import_fact_new重复归一去重() {
    let fact = ImportFact::new("./x".to_owned(), 1, false, strings(&["A", "A"]));
    assert_eq!(fact.names, strings(&["A"]), "去重在内");
}

/// 边界：`type_only = true` 与 names 共存 → 名字照产（type-only 只标注、不豁免）。
#[test]
fn import_fact_new_type_only照产名() {
    let fact = ImportFact::new("./x".to_owned(), 1, true, strings(&["T"]));
    assert!(fact.type_only, "type-only 标注在案");
    assert_eq!(fact.names, strings(&["T"]), "名字照产");
}

/// 异常：名字含空白 / `::`（抽取器理论不产）→ 仍按字符归一（本构造器零值面校验，
/// 零 panic）。
#[test]
fn import_fact_new零值面校验() {
    for probe in ["a b", "a::b"] {
        let fact = ImportFact::new("./x".to_owned(), 1, false, strings(&[probe]));
        assert_eq!(fact.names, strings(&[probe]), "{probe:?} 原样归一");
    }
}

/// 正向：端到端（盘面：A 元素文件引入 B 元素的符号）→ `edge.names` 与抽取器
/// `fact.names` 逐字相等（成边处原样透传，零二次归一）。
#[test]
fn 边名字原样透传() {
    let temp = TempDir::new("names-passthrough");
    temp.write(
        "src/auth/token.ts",
        "export const token = 1;\nexport const guard = 2;\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import { guard, token } from '../auth/token';\n",
    );
    let outcome = scan_full(temp.root(), &two_element_model(), &[]).expect("扫描应成功");
    assert_eq!(outcome.edges.len(), 1, "恰一条跨元素边");
    assert_eq!(
        outcome.edges[0].names,
        strings(&["guard", "token"]),
        "边名字 = 抽取器归一后的名字（零二次归一）"
    );
}

/// 边界：同一元素对两条边（两文件各一命中）→ 每条边各带自己的 names（聚合留给
/// `drift::edge_names`）。
#[test]
fn 边名字逐边各带() {
    let temp = TempDir::new("names-per-edge");
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;\nexport const beta = 2;\n",
    );
    temp.write(
        "src/billing/a.ts",
        "import { alpha } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/b.ts",
        "import { beta } from '../auth/token';\n",
    );
    let outcome = scan_full(temp.root(), &two_element_model(), &[]).expect("扫描应成功");
    assert_eq!(outcome.edges.len(), 2, "两文件两条边");
    let mut names: Vec<Vec<String>> = outcome
        .edges
        .iter()
        .map(|edge| edge.names.clone())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![strings(&["alpha"]), strings(&["beta"])],
        "每条边各带自己的名字（不并集）"
    );
}

/// 边界：无名字形态（`export * from` / `import a from`）→ `edge.names` 为空（不产
/// 假名）。
#[test]
fn 边名字无名字形态为空() {
    for probe in [
        "export * from '../auth/token';\n",
        "import anything from '../auth/token';\n",
    ] {
        let temp = TempDir::new("names-absent");
        temp.write("src/auth/token.ts", "export const token = 1;\n");
        temp.write("src/billing/x.ts", probe);
        let outcome = scan_full(temp.root(), &two_element_model(), &[]).expect("扫描应成功");
        assert_eq!(outcome.edges.len(), 1, "{probe:?} 仍成边");
        assert!(
            outcome.edges[0].names.is_empty(),
            "{probe:?} 无可枚举名字 ⇒ 空（不产假名）"
        );
    }
}

/// 异常：目标不可归属的边（`Owner::None` / `Owner::Ambiguous`）→ 仍丢弃、零边产出
/// （names 不改变丢弃语义）。
#[test]
fn 边名字不改不可归属丢弃() {
    // Owner::None：目标文件无元素覆盖
    let none_case = TempDir::new("names-owner-none");
    none_case.write("src/shared/util.ts", "export const util = 1;\n");
    none_case.write(
        "src/billing/x.ts",
        "import { util } from '../shared/util';\n",
    );
    let outcome = scan_full(none_case.root(), &two_element_model(), &[]).expect("扫描应成功");
    assert!(outcome.edges.is_empty(), "目标无主 ⇒ 零边");

    // Owner::Ambiguous：两个同长 path 前缀元素同时覆盖目标
    let ambiguous_case = TempDir::new("names-owner-ambiguous");
    ambiguous_case.write("src/shared/util.ts", "export const util = 1;\n");
    ambiguous_case.write(
        "src/billing/x.ts",
        "import { util } from '../shared/util';\n",
    );
    let mut elements = two_element_model();
    elements.push(element("App.X", GateTier::Warn, &["./src/shared/"]));
    elements.push(element("App.Y", GateTier::Warn, &["./src/shared/"]));
    let outcome = scan_full(ambiguous_case.root(), &elements, &[]).expect("扫描应成功");
    assert!(
        outcome.edges.is_empty(),
        "目标归属不确定 ⇒ 零边（names 不改变丢弃语义）"
    );
}

/// 边界：`gate = off` 引入方的边 → 照常带 names（定级不在扫描面）。
#[test]
fn 边名字对off引入方照常产出() {
    let temp = TempDir::new("names-off-importer");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let mut elements = two_element_model();
    elements[1].gate = GateTier::Off;
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.edges.len(), 1, "off 只表不参与定级，边照产");
    assert_eq!(
        outcome.edges[0].names,
        strings(&["token"]),
        "names 与档位无关"
    );
}

/// 组合（源码自证）：两套抽取器内零 `ImportFact {` 结构体字面量（构造点收敛到
/// `ImportFact::new`），且 `normalize_names` 全 crate 仅一处实现、只两处转调。
#[test]
fn 归一单点源码自证() {
    for (label, source) in [
        ("scan/rust.rs", include_str!("rust.rs")),
        ("scan/ts.rs", include_str!("ts.rs")),
    ] {
        assert!(
            !source.contains("ImportFact {"),
            "{label} 内不得有绕过 `ImportFact::new` 的字面量"
        );
        assert!(
            source.contains("ImportFact::new("),
            "{label} 的构造点收敛到 `ImportFact::new`"
        );
    }
    let scan_source = include_str!("mod.rs");
    assert_eq!(
        scan_source.matches("fn normalize_names").count(),
        1,
        "`normalize_names` 在 scan/mod.rs 恰一处实现"
    );
    let drift_source = include_str!("../drift/mod.rs");
    assert_eq!(
        drift_source.matches("normalize_names").count(),
        1,
        "`drift::edge_names` 只转调不复制"
    );
}

/// 边界（AC-3）：白名单含重复项——同一路径写两次、`./` 前缀 / `\` 分隔的同一形态
/// 各写一次 ⇒ 归一后去重，`scannedFiles` / `matched[]` / `edges` 与单次列举逐值相同
/// （不重复计数、不重复抽取）；`files` 不是第二个模式轴，故报告面零膨胀。
#[test]
fn 白名单重复项去重() {
    let temp = TempDir::new("dup-changed-files");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/one.ts",
        "import { token } from '../auth/token';\n",
    );
    let elements = two_element_model();

    let single = strings(&["src/billing/one.ts"]);
    let baseline = scan_incremental(temp.root(), &elements, &[], &single).expect("扫描应成功");
    assert_eq!(
        baseline.report.scanned_files, 1,
        "单次列举 ⇒ 一份可判源文件"
    );
    assert_eq!(baseline.edges.len(), 1, "单次列举 ⇒ 一条跨元素边");

    let duplicated = strings(&[
        "src/billing/one.ts",
        "src/billing/one.ts",
        "./src/billing/one.ts",
        "src\\billing\\one.ts",
    ]);
    let outcome =
        scan_incremental(temp.root(), &elements, &[], &duplicated).expect("重复项不应报错");
    assert_eq!(
        outcome.report.scanned_files, 1,
        "重复项归一后去重（不重复计数）"
    );
    assert_eq!(outcome.edges.len(), 1, "去重后边数不变（不重复抽取）");
    assert_eq!(
        outcome.report.matched, baseline.report.matched,
        "`matched[]` 聚合逐值相同（同一元素一份文件，不因重复项膨胀）"
    );
    assert!(
        outcome.report.unmatched_files.is_empty(),
        "无主清单不因重复项伪造条目：{:?}",
        outcome.report.unmatched_files
    );
    assert!(
        outcome.report.excluded.is_empty(),
        "重复项不制造排除账目：{:?}",
        outcome.report.excluded
    );
}

// ---------------------------------------------------------------------------
// `ambiguousOwner` 按候选集聚合成一条（AC-4 聚合 + AC-14 反向锚）
// ---------------------------------------------------------------------------

/// 同候选集夹具：`pairs`（每个候选集两个 FQN）各认领同一组 `path`，`files` 全部落在首个
/// 候选集的目录下。
fn ambiguous_elements(pairs: &[(&str, &str, &str)]) -> Vec<ArchiElement> {
    let mut elements: Vec<ArchiElement> = Vec::new();
    for &(left, right, path) in pairs {
        elements.push(element(left, GateTier::Warn, &[path]));
        elements.push(element(right, GateTier::Warn, &[path]));
    }
    elements
}

/// 正向（AC-4）：同一候选集命中 3 个文件 ⇒ `findings` 里 `ambiguousOwner` 恰 **1 条**、
/// `occurrences.len() == 3`；`unmatched_files[]` 仍逐文件 3 条。
#[test]
#[allow(non_snake_case)]
fn 归属不确定按候选集聚合成一条() {
    let temp = TempDir::new("ambiguous-aggregate");
    for name in ["x", "y", "z"] {
        temp.write(&format!("src/aa/{name}.ts"), "export const a = 1;\n");
    }
    let elements = ambiguous_elements(&[("App.Zeta", "App.Alpha", "src/aa/")]);
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");

    assert_eq!(
        outcome.findings.len(),
        1,
        "按候选集聚合成一条（不按文件铺开）：{:?}",
        outcome.findings
    );
    assert_eq!(
        outcome.findings[0].kind,
        crate::drift::ArchiDriftKind::AmbiguousOwner,
        "留痕 kind 为 ambiguousOwner"
    );
    assert_eq!(
        outcome.findings[0].occurrences.len(),
        3,
        "`occurrences` 承载全部命中文件（不截断）"
    );
    assert_eq!(
        outcome.report.unmatched_files.len(),
        3,
        "事实投影不聚合（逐文件留痕）：{:?}",
        outcome.report.unmatched_files
    );
    assert!(
        outcome.edges.is_empty(),
        "归属不确定的文件一律不参与抽取（零边）"
    );
}

/// 正向：两个不同候选集各命中 2 文件 ⇒ 恰 2 条，每条 `occurrences` 长度 2；组间序 = 候选集
/// 字典序（两次扫描逐值相等）。
#[test]
#[allow(non_snake_case)]
fn 归属不确定两组各聚一条() {
    let temp = TempDir::new("ambiguous-two-groups");
    for name in ["x", "y"] {
        temp.write(&format!("src/aa/{name}.ts"), "export const a = 1;\n");
        temp.write(&format!("src/bb/{name}.ts"), "export const b = 1;\n");
    }
    let elements = ambiguous_elements(&[
        ("App.Zeta", "App.Alpha", "src/aa/"),
        ("App.Delta", "App.Charlie", "src/bb/"),
    ]);
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(
        outcome.findings.len(),
        2,
        "两组各一条：{:?}",
        outcome.findings
    );
    for finding in &outcome.findings {
        assert_eq!(
            finding.kind,
            crate::drift::ArchiDriftKind::AmbiguousOwner,
            "两条同 kind"
        );
        assert_eq!(finding.occurrences.len(), 2, "每组两个文件");
    }
    let first_group: Vec<String> = outcome.findings[0]
        .occurrences
        .iter()
        .map(|occurrence| occurrence.file.clone())
        .collect();
    assert_eq!(
        first_group,
        vec!["src/aa/x.ts".to_owned(), "src/aa/y.ts".to_owned()],
        "组内序 = 命中文件字典序"
    );

    let again = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.findings, again.findings, "同一输入两次扫描逐值相等");
}

/// 边界（超大列表）：50 个文件命中同一候选集 ⇒ 1 条 + 50 个 `occurrences`（不截断）。
#[test]
#[allow(non_snake_case)]
fn 归属不确定五十文件不截断() {
    let temp = TempDir::new("ambiguous-fifty");
    for index in 0..50 {
        temp.write(&format!("src/aa/f{index:02}.ts"), "export const a = 1;\n");
    }
    let elements = ambiguous_elements(&[("App.Zeta", "App.Alpha", "src/aa/")]);
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.findings.len(), 1, "仍是一条");
    assert_eq!(outcome.findings[0].occurrences.len(), 50, "零截断");
    assert_eq!(outcome.report.unmatched_files.len(), 50, "事实面同样 50 条");
}

/// 异常（字段面）：候选集 3 个 FQN ⇒ `message` 点名全部三个；`from` / `to` / `gate` 恒
/// `None`；`line = 0`、`specifier = None`、`type_only = false`。
#[test]
#[allow(non_snake_case)]
fn 归属不确定message点名全部候选() {
    let temp = TempDir::new("ambiguous-message");
    temp.write("src/aa/x.ts", "export const a = 1;\n");
    let mut elements = ambiguous_elements(&[("App.Zeta", "App.Alpha", "src/aa/")]);
    elements.push(element("App.Middle", GateTier::Warn, &["src/aa"]));
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.findings.len(), 1, "三方同长仍是同一条冲突");
    let finding = &outcome.findings[0];
    for fqn in ["App.Alpha", "App.Middle", "App.Zeta"] {
        assert!(
            finding.message.contains(fqn),
            "message 点名候选元素 {fqn}：{}",
            finding.message
        );
    }
    assert!(
        finding.message.contains("1 个文件") && finding.message.contains("3 个元素"),
        "message 给出文件计数与候选计数：{}",
        finding.message
    );
    assert!(finding.from.is_none(), "无 `from`（不是关系条目）");
    assert!(finding.to.is_none(), "无 `to`");
    assert!(finding.gate.is_none(), "无 `gate`（归属不读档位）");
    for occurrence in &finding.occurrences {
        assert_eq!(occurrence.line, 0, "`line = 0`（文件级事实）");
        assert!(occurrence.specifier.is_none(), "无 specifier");
        assert!(!occurrence.type_only, "`type_only = false`");
    }
}

/// 边界（真无主 vs 归属不确定）：`Owner::None` 的文件 ⇒ 零 `findings`、仍进
/// `unmatchedFiles[]`（不进聚合）。
#[test]
#[allow(non_snake_case)]
fn 真无主文件零findings() {
    let temp = TempDir::new("unowned-no-findings");
    temp.write("src/orphan/x.ts", "export const a = 1;\n");
    temp.write("src/aa/x.ts", "export const b = 1;\n");
    let elements = ambiguous_elements(&[("App.Zeta", "App.Alpha", "src/aa/")]);
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");

    assert_eq!(outcome.findings.len(), 1, "只有归属不确定那一条");
    assert!(
        outcome
            .report
            .unmatched_files
            .contains(&"src/orphan/x.ts".to_owned()),
        "真无主文件仍逐文件留痕：{:?}",
        outcome.report.unmatched_files
    );
    assert!(
        !outcome.findings.iter().any(|finding| finding
            .occurrences
            .iter()
            .any(|occurrence| occurrence.file == "src/orphan/x.ts")),
        "真无主不进聚合条目"
    );
}

/// 边界（空容器）：零源文件 / 全排除 ⇒ 零 `findings`、零 `unmatchedFiles`。
#[test]
#[allow(non_snake_case)]
fn 零源文件零findings() {
    let temp = TempDir::new("ambiguous-empty");
    let elements = ambiguous_elements(&[("App.Zeta", "App.Alpha", "src/aa/")]);
    let outcome = scan_full(temp.root(), &elements, &[]).expect("扫描应成功");
    assert_eq!(outcome.report.scanned_files, 0, "零源文件");
    assert!(outcome.findings.is_empty(), "零 findings");
    assert!(outcome.report.unmatched_files.is_empty(), "零 unmatched");

    temp.write("src/aa/x.ts", "export const a = 1;\n");
    let excluded = scan_full(temp.root(), &elements, &["**/*.ts".to_owned()]).expect("扫描应成功");
    assert_eq!(excluded.report.scanned_files, 0, "全排除 ⇒ 零可判文件");
    assert!(excluded.findings.is_empty(), "全排除 ⇒ 零 findings");
    assert!(
        excluded.report.unmatched_files.is_empty(),
        "全排除 ⇒ 零 unmatched"
    );
    assert_eq!(
        excluded.report.excluded.len(),
        1,
        "被排除文件逐条留痕（与聚合无关）"
    );
}

/// 异常（AC-14 反向锚）：`scan/mod.rs` 零「按成因分档」的第二份判据——`ambiguous` 的候选集
/// 来源不做特判，`Owner::Ambiguous` 只在一处被消费；`FileTreeMark::ambiguous` 词面逐字保留。
#[test]
#[allow(non_snake_case)]
fn 归属不确定零成因特判() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("kind: ArchiDriftKind::AmbiguousOwner")
            .count(),
        1,
        "`ambiguousOwner` 条目只有一处生产点"
    );
    assert_eq!(
        source.matches("ambiguous.entry(candidates)").count(),
        1,
        "聚合键直接取 `owner_of` 给出的候选集（零二次归一 / 零成因特判）"
    );
    for forbidden in ["disambiguate", "cause_of", "resolve_ambiguous"] {
        assert!(
            !source.contains(forbidden),
            "零「按成因分档」的第二份判据：{forbidden}"
        );
    }
    let dto = include_str!("../dto.rs");
    assert!(
        dto.contains("FileTreeMark::Ambiguous => \"ambiguous\""),
        "`FileTreeMark::ambiguous` 词面逐字保留"
    );
    assert!(
        include_str!("owner.rs").contains("Ambiguous(Vec<String>)"),
        "`Owner::Ambiguous` 载荷形态逐字保留"
    );
}
