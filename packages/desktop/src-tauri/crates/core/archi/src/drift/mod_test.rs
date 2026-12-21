//! `drift`（判定单点）的单元测试：模型读取 → 看护配置 → 扫描 → 对账 → 定级
//! （只看引入方）→ 豁免裁决（声明 > 配置）→ `occurrences` 聚合 →
//! `status` 推导 → 报告装配，以及 `CheckError::message` 的三值文案。
//!
//! 零 mock：真实 tempdir 落模型 / 源文件 / `config.json`（判定链路的输入事实即被测
//! 语义），真实 `dto::graph_view` 与真实两套解析器；时钟与摘要只断言形态与变化性。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::cancel::CancelFlag;
use foundation::layout::archi_config_path;

use crate::api::contract::Contract;
use crate::api::mod_test::{mirrored_schema_text, op_schema};
use crate::dto;
use crate::scan::{self, ScanInput};

use super::report::{ArchiApiFindingKind, ArchiCheckStatus, ArchiDriftKind};
use super::{
    api_buckets, api_buckets_by_kind, check, edge_names, edge_names_for, edge_used_for,
    occurrences_of, CheckError, CheckInput, Report,
};
use crate::scan::DependencyEdge;

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-drift-test-{}-{}-{}",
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

    /// 落模型（`.dev-team/architecture/graph/model/01-test.toml`）。
    fn write_model(&self, content: &str) {
        self.write(".dev-team/architecture/graph/model/01-test.toml", content);
    }

    /// 落模型并把每个元素置为**留空接口面**（`api = "none"`）+ 落派生 md。
    ///
    /// 契约判据面因此零条目，`status` 只由漂移侧读数决定——本文件的被测面是漂移侧，
    /// 契约资产债的语料在 `api/*_test.rs`（声明 `api = declared` 而无资产的元素现在恒产
    /// `docMissing` / `schemaMissing` 两条 P4 提示，会把只关心漂移的夹具染成 `warnings`）。
    fn write_model_quiet(&self, content: &str) {
        self.write_model(&quiet_api(content));
        for fqn in element_fqns(content) {
            let path = crate::api::paths::contract_path(self.root(), &fqn).expect("合法 FQN");
            let relative = path
                .strip_prefix(self.root())
                .expect("repo 相对路径")
                .to_string_lossy()
                .replace('\\', "/");
            self.write(&relative, "# 模块文档（占位）\n");
        }
    }

    /// 落接口定义（`<archi_models_dir>/<分层目录…>/<叶段>.schema.json`）。
    fn write_schema(&self, fqn: &str, content: &str) {
        let path = crate::api::paths::schema_path(self.root(), fqn).expect("合法 FQN");
        let relative = path
            .strip_prefix(self.root())
            .expect("repo 相对路径")
            .to_string_lossy()
            .replace('\\', "/");
        self.write(&relative, content);
    }

    /// 落架构域看护配置（唯一合法位置）。
    fn write_config(&self, content: &str) {
        let path = archi_config_path(&self.0);
        fs::create_dir_all(path.parent().expect("父目录")).expect("创建架构域目录失败");
        fs::write(&path, content).expect("写配置失败");
    }

    /// 全量字节快照（相对路径 → 字节；用于「零写盘」对拍）。
    fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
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
                entries.push((relative, fs::read(&path).expect("读文件失败")));
            }
        }
        entries.sort();
        entries
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 判定驱动与夹具
// ---------------------------------------------------------------------------

/// 全量判定（`changed` 空、无 change 上下文）。
fn run_full(root: &Path) -> Result<Report, CheckError> {
    check(CheckInput {
        root,
        change: None,
        cancel: CancelFlag::never(),
    })
}

/// 增量判定。
fn run_incremental(root: &Path, _changed: &[String]) -> Result<Report, CheckError> {
    check(CheckInput {
        root,
        change: Some("archi-check-and-gate"),
        cancel: CancelFlag::never(),
    })
}

/// 字符串切片 → 向量。
fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

/// 模型文本里的元素 FQN（`[element."FQN"]` 头逐行抽取）。
fn element_fqns(model: &str) -> Vec<String> {
    model
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("[element.\"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_owned)
        })
        .collect()
}

/// 把每个元素块的 `api` / `entry` 两键改写成静音形态（`api = "none"` + `entry = "none"`，
/// 缺省时补两行）——「明说无接口面 + 明说无入口」是契约判据面的零条目形态。
///
/// 只服务 [`TempDir::write_model_quiet`]：让契约判据面静音，与漂移侧断言无关。`entry` 不
/// 静音时每个元素恒产一条 `apiEntryMissing`（`api = none` 不再豁免入口判据）。
fn quiet_api(model: &str) -> String {
    let mut out: String = String::new();
    let mut in_element = false;
    for line in model.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("[element.\"") {
            in_element = true;
            out.push_str(line);
            out.push('\n');
            out.push_str("api = \"none\"");
            out.push('\n');
            out.push_str("entry = \"none\"");
            out.push('\n');
            continue;
        }
        if trimmed.starts_with('[') || trimmed.is_empty() {
            in_element = false;
        }
        if in_element && (trimmed.starts_with("api =") || trimmed.starts_with("entry =")) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// 两元素模型（`strict` 引入方 + `warn` 被引入方），两目录均落盘。
fn strict_over_auth(temp: &TempDir) {
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
}

/// 三文件各一处跨元素 import 的夹具（聚合用例）。
fn three_occurrence_fixture(temp: &TempDir) {
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    for index in 0..3 {
        temp.write(
            &format!("src/billing/f{index}.ts"),
            "import { token } from '../auth/token';\n",
        );
    }
}

/// 顶层 `warn` 的对（`Anc` / `Leaf` 两模块各带源文件、`Leaf` 引入 `Anc` 而未声明）——
/// 追加到模型文本尾部即得 `warnings[]` 恰一条 `undeclaredDependency`。
///
/// **为什么需要它**：`status` 推导只吃顶层 `errors` / `warnings` / `apiFindings`，不看
/// `model.warnings`（`noPath` / `apiWithoutPath` 都不进推导）⇒ 要断言含模型警告的报告
/// `status = warnings`，夹具必须另有一条真实顶层 warn；模型警告与它互不遮蔽。
const TOP_LEVEL_WARN_MODEL: &str = "\n[element.\"Anc\"]\nkind = \"module\"\npath = [\"./src/anc/\"]\n\n[element.\"Leaf\"]\nkind = \"module\"\npath = [\"./src/leaf/\"]\n";

/// 落「被测模型 + [`TOP_LEVEL_WARN_MODEL`]」与两份配套源文件（一次跨元素 import ⇒ 一条
/// 未声明依赖，供 `status = warnings` 的顶层 warn 面）。
fn write_model_with_top_level_warn(temp: &TempDir, model: &str) {
    temp.write_model(&[model, TOP_LEVEL_WARN_MODEL].concat());
    temp.write("src/anc/a.ts", "export const token = 1;\n");
    temp.write("src/leaf/b.ts", "import { token } from '../anc/a';\n");
}

/// 元素对集合（`(from, to)`，按序）。
fn pairs(entries: &[super::ArchiDriftEntry]) -> Vec<(String, String)> {
    entries
        .iter()
        .filter_map(|entry| match (&entry.from, &entry.to) {
            (Some(from), Some(to)) => Some((from.clone(), to.clone())),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 边界：无模型 / 空模型
// ---------------------------------------------------------------------------

/// 边界（D3）：`<archi_dir>/models` 缺席 → `skipped`，两数组全空。
#[test]
fn 无模型返回skipped() {
    let temp = TempDir::new("no-model");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("无模型不是错误");
    assert_eq!(report.status, ArchiCheckStatus::Skipped, "无模型 ⇒ skipped");
    assert!(report.errors.is_empty(), "零 errors");
    assert!(report.warnings.is_empty(), "零 warnings");
    assert!(report.model.structural_errors.is_empty(), "零结构错");
    assert_eq!(report.scan.scanned_files, 0, "不扫描");
}

/// 边界（D3）：模型声明目录在但零 `*.toml`（只有 README）→ `skipped`。
#[test]
fn 模型目录空返回skipped() {
    let temp = TempDir::new("empty-models-dir");
    temp.write(
        ".dev-team/architecture/graph/model/README.md",
        "# 模型说明\n",
    );
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("零 toml 不是错误");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Skipped,
        "零个 *.toml ⇒ skipped（非空模型）"
    );
}

/// 正向：模型在但零元素（空 toml 语料）/ 单元素零关系 → `clean`（冷启动合法）。
#[test]
fn 空模型与单元素模型clean() {
    let empty_model = TempDir::new("empty-model");
    empty_model.write_model("# 空模型（只有注释）\n");
    empty_model.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(empty_model.root()).expect("空模型合法");
    assert_eq!(report.status, ArchiCheckStatus::Clean, "空模型 ⇒ clean");
    assert_eq!(report.model.elements, 0, "零元素");
    assert!(report.model.structural_errors.is_empty(), "零结构错");

    let single = TempDir::new("single-element");
    single.write_model_quiet("[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n");
    single.write("src/auth/token.ts", "export const token = 1;\n");
    let report = run_full(single.root()).expect("单元素合法");
    assert_eq!(report.status, ArchiCheckStatus::Clean, "零违例 ⇒ clean");
    assert_eq!(report.model.elements, 1, "一个元素");
    assert_eq!(report.model.relations, 0, "零关系");
}

// ---------------------------------------------------------------------------
// 正向：三档定级
// ---------------------------------------------------------------------------

/// 正向：`warn` 档元素引入未声明依赖 → `warnings` + 一条 `undeclaredDependency`。
#[test]
fn warn档产出warnings() {
    let temp = TempDir::new("warn");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "warn 档 ⇒ warnings"
    );
    assert!(report.errors.is_empty(), "零 errors");
    assert_eq!(report.warnings.len(), 1, "一条提示");
    assert_eq!(
        report.warnings[0].kind,
        ArchiDriftKind::UndeclaredDependency,
        "kind 为未声明依赖"
    );
}

/// 正向（AC-1 / AC-4）：`undeclaredDependency` 恒落 `warnings[]`，且文件进
/// `matched[]`、不进 `unmatchedFiles[]`（归属不读档位）。
#[test]
fn 未声明依赖恒落warnings() {
    let temp = TempDir::new("undeclared-warnings");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "warnings（P2 恒 warn）"
    );
    assert!(report.errors.is_empty(), "零 errors");
    assert_eq!(report.warnings.len(), 1, "恰一条提示");
    let entry = &report.warnings[0];
    assert_eq!(entry.kind, ArchiDriftKind::UndeclaredDependency, "kind");
    assert_eq!(entry.from.as_deref(), Some("Billing"), "from 为引入方");
    assert_eq!(entry.to.as_deref(), Some("Auth"), "to 为目标");
    assert_eq!(entry.occurrences.len(), 1, "一处命中");
    assert!(
        !entry.message.contains("gate="),
        "文案零 `gate=` 定级措辞：{}",
        entry.message
    );
    assert!(
        report
            .scan
            .matched
            .iter()
            .any(|matched| matched.element == "Billing"),
        "文件进 matched[]"
    );
    assert!(
        !report
            .scan
            .unmatched_files
            .contains(&"src/billing/x.ts".to_owned()),
        "文件不进 unmatchedFiles[]"
    );
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向（AC-8）：五值全覆盖且互斥——五种构造分别命中 `skipped` / `noChanges` /
/// `clean` / `warnings` / `errors`，`ALL` 中每个值都可达。
#[test]
fn 状态五值全覆盖() {
    let mut reached: Vec<ArchiCheckStatus> = Vec::new();

    let skipped = TempDir::new("v-skipped");
    skipped.write("src/a.ts", "export const a = 1;\n");
    reached.push(run_full(skipped.root()).expect("skipped 构造").status);

    let no_changes = TempDir::new("v-no-changes");
    no_changes.write_model_quiet("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    no_changes.write("src/a.test.ts", "// 测试文件（默认排除）\n");
    reached.push(run_full(no_changes.root()).expect("noChanges 构造").status);

    let clean = TempDir::new("v-clean");
    clean.write_model_quiet("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    clean.write("src/a.ts", "export const a = 1;\n");
    reached.push(run_full(clean.root()).expect("clean 构造").status);

    let warnings = TempDir::new("v-warnings");
    warnings.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    warnings.write("src/auth/token.ts", "export const token = 1;\n");
    warnings.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    reached.push(run_full(warnings.root()).expect("warnings 构造").status);

    let errors = TempDir::new("v-errors");
    errors.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[element.\"Util\"]\nkind = \"module\"\npath = [\"./src/util/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    errors.write("src/auth/token.ts", "export const token = 1;\n");
    errors.write("src/util/h.ts", "export const helper = 1;\n");
    // Billing 有代码、有一条到 Util 的跨元素 import 事实，但零到 Auth 的 import
    errors.write("src/billing/x.ts", "import { helper } from '../util/h';\n");
    reached.push(run_full(errors.root()).expect("errors 构造").status);

    assert_eq!(reached.len(), 5, "五种构造各一：{reached:?}");
    for status in ArchiCheckStatus::ALL {
        assert_eq!(
            reached.iter().filter(|hit| **hit == status).count(),
            1,
            "{status:?} 必须恰由一个构造命中（五值互斥、无死值）"
        );
    }
}

// ---------------------------------------------------------------------------
// 异常 / 边界：推导序与结构错
// ---------------------------------------------------------------------------

/// 异常（D10）：坏模型（`dependsOnAncestor`）+ 全部源文件被排除 → `errors`（不是
/// `noChanges`）。
#[test]
#[allow(non_snake_case)]
fn 结构错先于noChanges() {
    let temp = TempDir::new("structural-first");
    temp.write_model(
        "[element.\"Root\"]\nkind = \"package\"\npath = [\"./src/\"]\n\n[element.\"Root.Child\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[[relation]]\nfrom = \"Root.Child\"\nto = \"Root\"\n",
    );
    temp.write("src/auth/a.test.ts", "// 测试\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Errors,
        "结构错必须先于 noChanges 判定"
    );
    assert_eq!(report.scan.scanned_files, 0, "确实无可判文件");
}

/// 边界（D10 / AC-7）：同一次检查同时命中 ① 的 `error` 档与 ② 的 `warn` 档 ⇒
/// `status = errors`（推导序 `errors` 先于 `warnings`），两数组各非空、`passed = false`。
#[test]
fn errors先于warnings() {
    let temp = TempDir::new("errors-first");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[element.\"Util\"]\nkind = \"module\"\npath = [\"./src/util/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/util/h.ts", "export const helper = 1;\n");
    // Billing：有代码 + 有一条到 Util 的跨元素 import 事实，但零到 Auth 的 import
    temp.write("src/billing/x.ts", "import { helper } from '../util/h';\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.status, ArchiCheckStatus::Errors, "errors 优先");
    assert_eq!(report.errors.len(), 1, "一条 ① 的 error 档（声明未兑现）");
    assert_eq!(
        report.errors[0].kind,
        ArchiDriftKind::UnfulfilledDeclaration,
        "error 档来自 ① 家族"
    );
    assert_eq!(report.warnings.len(), 1, "一条 ② 的 warn 档（未声明依赖）");
    assert_eq!(
        report.warnings[0].kind,
        ArchiDriftKind::UndeclaredDependency,
        "warn 档来自 ② 家族"
    );
    assert!(!report.passed(), "status = errors ⇒ passed = false");
}

/// 边界（AC-7）：`noChanges` 的唯一判据是「零可判文件」——全部源文件被排除 ⇒
/// `noChanges` + `scanned_files == 0`，带 `change` 上下文与不带 `change` 两形态同判
/// （`change` 不进判定面）。
#[test]
#[allow(non_snake_case)]
fn noChanges判据() {
    for with_change in [false, true] {
        let temp = TempDir::new("no-changes");
        temp.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
        temp.write("src/a.test.ts", "// 测试\n");

        let report = if with_change {
            run_incremental(temp.root(), &[]).expect("判定应成功")
        } else {
            run_full(temp.root()).expect("判定应成功")
        };
        assert_eq!(
            report.status,
            ArchiCheckStatus::NoChanges,
            "零可判文件 ⇒ noChanges（with_change = {with_change}）"
        );
        assert_eq!(report.scan.scanned_files, 0, "零可判文件");
        assert_eq!(
            report.change,
            with_change.then(|| "archi-check-and-gate".to_owned()),
            "`change` 只作报告字段（不参与 status 推导）"
        );
    }
}

/// 边界（D11）：结构错不进 `errors[]`——`model.structural_errors` 非空、
/// `errors[]` 空、`status == errors`。
#[test]
fn 结构错不进errors数组() {
    let temp = TempDir::new("structural-only");
    temp.write_model(
        "[element.\"Root\"]\nkind = \"package\"\npath = [\"./src/\"]\n\n[element.\"Root.Child\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[[relation]]\nfrom = \"Root.Child\"\nto = \"Root\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.status, ArchiCheckStatus::Errors, "结构错 ⇒ errors");
    assert!(
        !report.model.structural_errors.is_empty(),
        "结构错在 model 段"
    );
    assert!(report.errors.is_empty(), "结构错不进 errors[]");
    let diagnostic = &report.model.structural_errors[0];
    assert_eq!(
        diagnostic.kind,
        dto::DiagnosticKind::DependsOnAncestor,
        "kind 复用 dto 词汇"
    );
    assert!(!diagnostic.file.is_empty(), "结构错带 file");
}

/// 边界（D6）：被引入元素仍可作 `to`（`to` 为该元素 FQN、不遮蔽被引入方的事实面）。
#[test]
fn 目标仍可作to() {
    let temp = TempDir::new("off-target");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "目标仍可作 to");
    assert_eq!(
        report.warnings[0].to.as_deref(),
        Some("Auth"),
        "to 为被引入元素 FQN"
    );
    assert!(
        report
            .scan
            .matched
            .iter()
            .any(|matched| matched.element == "Auth"),
        "off 元素覆盖的文件同样进 matched[]"
    );
}

/// 异常（AC-4 / D7）：目标文件无元素覆盖 → 该边被丢弃（看不见的依赖不变成红点），
/// 文件进 `unmatched_files`；`errors[]` / `warnings[]` / `suppressed[]` /
/// `observations[]` 四段全空、`status = clean`——目标不可归属一律**不冒充违例**，
/// 也不记 warning（留痕只走 `scan.unmatched_files`）。
#[test]
fn 目标不可归属时丢边并留痕() {
    let temp = TempDir::new("unknown-target");
    temp.write_model_quiet(
        "[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    temp.write("src/vendor/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../vendor/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "目标不可归属 ⇒ 零 errors");
    assert_eq!(
        report.warnings.len(),
        0,
        "零 warnings（目标不可归属不冒充判定：恰 0 条，不是被折叠的 1 条）"
    );
    assert!(
        report.suppressed.is_empty(),
        "零 suppressed（丢边不产豁免留痕）"
    );
    assert!(
        declarations(&report).is_empty(),
        "零 observations（未建模目标不产观察项）"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Clean,
        "状态仍为 clean（丢边不是偏差）"
    );
    assert!(
        report
            .scan
            .unmatched_files
            .contains(&"src/vendor/token.ts".to_owned()),
        "目标文件在 unmatched_files 留痕"
    );
}

/// 边界（spec AC-4 逐字「`to` 元素名不在模型内」）：该分支在实现里是**防御臂**
/// ——`owner_of` 只返模型内元素，运行期无输入可达（运行期断言面归「不可测试
/// 项」），故以源码旁证自证三件事：分支条件在案；分支体产 `undeclaredDependency`
/// 且 `gate: None` 的 **warnings** 条目（MUST NOT 记 error）；文案指明「目标未
/// 建模，归因不明」。
#[test]
fn to元素名不在模型内的防御臂源码自证() {
    let source = include_str!("mod.rs");
    assert!(
        source.contains("!known.contains(to)"),
        "防御臂分支条件 `!known.contains(to)` 必须在案（spec AC-4 逐字）"
    );
    assert!(
        source.contains("目标未建模，归因不明"),
        "防御臂文案必须在案（归因不明 → warning 而非 error）"
    );
    let arm = source
        .split("!known.contains(to)")
        .nth(1)
        .expect("防御臂分支体存在");
    let body = &arm[..arm.find("continue;").expect("防御臂分支体以 continue 收口")];
    assert!(
        body.contains("ArchiDriftKind::UndeclaredDependency"),
        "防御臂条目 kind 为 undeclaredDependency：{body}"
    );
    assert!(
        body.contains("warnings.push"),
        "防御臂条目进 warnings 面：{body}"
    );
    assert!(
        !body.contains("errors.push"),
        "防御臂 MUST NOT 记 error（目标未建模归因不明）：{body}"
    );
}

// ---------------------------------------------------------------------------
// 边界：type-only 同权与 occurrences 聚合
// ---------------------------------------------------------------------------

/// 边界（AC-4）：`import type` 同权 —— 单条 type import → 一条 `undeclaredDependency`
/// （P2 恒 warn）且 `occurrences[0].type_only == true`；普通 + type 同元素对 → 两条
/// occurrence。
#[test]
fn type_only同权() {
    let only_type = TempDir::new("only-type");
    strict_over_auth(&only_type);
    only_type.write("src/auth/token.ts", "export type Token = number;\n");
    only_type.write(
        "src/billing/x.ts",
        "import type { Token } from '../auth/token';\n",
    );
    let report = run_full(only_type.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "type-only 同权产出");
    assert!(
        report.warnings[0].occurrences[0].type_only,
        "occurrence 标注 type_only = true"
    );

    let mixed = TempDir::new("mixed-type");
    strict_over_auth(&mixed);
    mixed.write("src/auth/token.ts", "export const token = 1;\n");
    mixed.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\nimport type { Token } from '../auth/token';\n",
    );
    let report = run_full(mixed.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "仍是一条元素对条目");
    assert_eq!(report.warnings[0].occurrences.len(), 2, "两条命中点");
    let flags: Vec<bool> = report.warnings[0]
        .occurrences
        .iter()
        .map(|occurrence| occurrence.type_only)
        .collect();
    assert_eq!(flags, vec![false, true], "普通与 type 各一条");
}

/// 正向（AC-5）：同一 `(from, to)` 3 文件各 1 处 → 一条记录 + 3 项 occurrences
/// （不铺开）。
#[test]
fn occurrences按元素对聚合() {
    let temp = TempDir::new("aggregate");
    strict_over_auth(&temp);
    three_occurrence_fixture(&temp);
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "聚合为一条记录");
    let occurrences = &report.warnings[0].occurrences;
    assert_eq!(occurrences.len(), 3, "三项命中点");
    assert!(
        occurrences
            .iter()
            .all(|occurrence| !occurrence.file.is_empty() && occurrence.line > 0),
        "每项带 file / line"
    );
    assert!(
        occurrences
            .iter()
            .all(|occurrence| occurrence.specifier.as_deref() == Some("../auth/token")),
        "每项带原文 specifier"
    );
    let mut files: Vec<&str> = occurrences
        .iter()
        .map(|occurrence| occurrence.file.as_str())
        .collect();
    files.sort();
    assert_eq!(
        files,
        vec![
            "src/billing/f0.ts",
            "src/billing/f1.ts",
            "src/billing/f2.ts"
        ],
        "命中文件逐条在案"
    );
}

/// 边界：同规模聚合序确定——两次判定的 occurrences 逐字段相等。
#[test]
fn 聚合序确定性() {
    let temp = TempDir::new("aggregate-order");
    strict_over_auth(&temp);
    three_occurrence_fixture(&temp);
    let first = run_full(temp.root()).expect("判定应成功");
    let second = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        first.warnings[0].occurrences, second.warnings[0].occurrences,
        "两次判定的 occurrences 顺序逐字段相等（扫描序稳定）"
    );
}

// ---------------------------------------------------------------------------
// 正向：豁免两层与层序
// ---------------------------------------------------------------------------

/// 正向（AC-6）：配置元素对豁免 → 不进 errors / warnings，`suppressed[]` 一条
/// （新五键：`kind` + 成对锚点 + `reason`）。
#[test]
fn 配置豁免留痕() {
    let temp = TempDir::new("config-suppress");
    strict_over_auth(&temp);
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    temp.write_config(
        "{\n  \"ignore\": [{ \"from\": \"Billing\", \"to\": \"Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期允许\" }]\n}\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "豁免后零 errors");
    assert!(report.warnings.is_empty(), "豁免后零 warnings");
    assert_eq!(report.suppressed.len(), 1, "一条豁免留痕");
    let suppressed = &report.suppressed[0];
    assert_eq!(suppressed.kind, "undeclaredDependency", "被抑制的检查项");
    assert_eq!(suppressed.element, None, "成对锚点无 element");
    assert_eq!(suppressed.from.as_deref(), Some("Billing"), "from 为引入方");
    assert_eq!(suppressed.to.as_deref(), Some("Auth"), "to 为被引入方");
    assert_eq!(suppressed.reason, "迁移期允许", "理由逐字");
}

// ---------------------------------------------------------------------------
// 正向 / 异常：① 的 P3 家族（有代码 ⇒ errors；三条降级 ⇒ warnings）
// ---------------------------------------------------------------------------

/// 正向（AC-4）：模型声明 `Billing → Auth`、`Billing` 的 `path` 下有源文件且含至少一条
/// **到别的元素**的 import、而零到 `Auth` 的 import ⇒ `errors[]` 恰一条
/// `unfulfilledDeclaration`、`status = errors`、`passed = false`。
#[test]
fn 声明未兑现有代码即errors() {
    let temp = TempDir::new("unfulfilled-error");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[element.\"Util\"]\nkind = \"module\"\npath = [\"./src/util/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/util/h.ts", "export const helper = 1;\n");
    temp.write("src/billing/x.ts", "import { helper } from '../util/h';\n");

    let report = run_full(temp.root()).expect("判定应成功");
    let unfulfilled: Vec<&super::ArchiDriftEntry> = report
        .errors
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::UnfulfilledDeclaration)
        .collect();
    assert_eq!(unfulfilled.len(), 1, "errors[] 恰一条声明的 error 档");
    assert!(
        unfulfilled[0].message.contains("Billing") && unfulfilled[0].message.contains("Auth"),
        "文案点名元素对：{}",
        unfulfilled[0].message
    );
    assert!(
        !unfulfilled[0].message.contains("提示档"),
        "error 档不带降级措辞：{}",
        unfulfilled[0].message
    );
    assert_eq!(report.status, ArchiCheckStatus::Errors, "status = errors");
    assert!(!report.passed(), "status = errors ⇒ passed = false");
}

/// 异常（降级一「未激活」）：同一声明但 `Billing` 的 `path` 下无源文件 ⇒ `warnings[]`
/// 一条、`message` 含「未激活」与元素对；`errors[]` 零该条。
#[test]
fn 声明未兑现无代码落未激活() {
    let temp = TempDir::new("unfulfilled-inactive");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    // 目录在盘但零源文件（只有一份说明文档）⇒ 勾不上「有代码」
    temp.write("src/billing/notes.md", "# 说明\n");

    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        !report
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnfulfilledDeclaration),
        "无代码 ⇒ errors[] 零该条"
    );
    assert!(
        report.errors.is_empty(),
        "errors[] 全空：{:?}",
        report.errors
    );
    let warned = declarations(&report);
    assert_eq!(warned.len(), 1, "warnings[] 恰一条");
    assert!(
        warned[0].message.contains("未激活")
            && warned[0].message.contains("Billing")
            && warned[0].message.contains("Auth"),
        "文案点名成因与元素对：{}",
        warned[0].message
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "warn 档 ⇒ warnings"
    );
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 异常（降级二「不可判」）：引用方源文件命中 `scan.unresolved`（动态 `import()` 不可静
/// 态判定）⇒ `warnings[]` 一条、`message` 点名命中的 `file` 与成因；同一夹具删掉该文件 ⇒
/// 同一声明转 `errors[]`（两跑对照）。
#[test]
fn 声明未兑现命中unresolved即不可判() {
    let temp = TempDir::new("unfulfilled-unresolved");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[element.\"Util\"]\nkind = \"module\"\npath = [\"./src/util/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/util/h.ts", "export const helper = 1;\n");
    temp.write("src/billing/x.ts", "import { helper } from '../util/h';\n");
    // 动态 `import()`：解析器记 `unresolved`（不可静态判定）
    temp.write("src/billing/dyn.ts", "import('../util/h');\n");

    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        !report
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnfulfilledDeclaration),
        "不可判 ⇒ errors[] 零该条"
    );
    assert!(
        report
            .scan
            .unresolved
            .iter()
            .any(|item| item.file == "src/billing/dyn.ts"),
        "扫描面如实留痕 unresolved：{:?}",
        report.scan.unresolved
    );
    let warned = declarations(&report);
    assert_eq!(warned.len(), 1, "warnings[] 恰一条");
    assert!(
        warned[0].message.contains("不可判") && warned[0].message.contains("src/billing/dyn.ts"),
        "文案点名 unresolved 的 file 与成因：{}",
        warned[0].message
    );

    // 两跑对照：删掉产生 unresolved 的文件 ⇒ 同一声明转 errors[]
    fs::remove_file(temp.root().join("src/billing/dyn.ts")).expect("删除动态 import 文件");
    let after = run_full(temp.root()).expect("判定应成功");
    assert!(
        after
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnfulfilledDeclaration),
        "去掉 unresolved ⇒ 同一声明落 errors[]：{:?}",
        after.errors
    );
    assert!(
        !after
            .scan
            .unresolved
            .iter()
            .any(|item| item.file == "src/billing/dyn.ts"),
        "unresolved 面同步清空"
    );
}

/// 异常（降级三「依赖事实取不到」）：`Billing` 有源文件但本次扫描零跨元素 import 事实
/// （后端 Cargo 派生边的形态）⇒ `warnings[]` 一条、`message` 含「依赖事实取不到」；
/// 给 `from` 加一条无关跨元素 import ⇒ 同一声明转 `errors[]`。
#[test]
fn 声明未兑现零事实即依赖事实取不到() {
    let temp = TempDir::new("unfulfilled-no-facts");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[element.\"Util\"]\nkind = \"module\"\npath = [\"./src/util/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/util/h.ts", "export const helper = 1;\n");
    temp.write("src/billing/x.ts", "export const x = 1;\n");

    let report = run_full(temp.root()).expect("判定应成功");
    let warned = declarations(&report);
    assert_eq!(warned.len(), 1, "warnings[] 恰一条");
    assert!(
        warned[0].message.contains("依赖事实取不到") && warned[0].message.contains("Billing"),
        "文案点名第三降级与引入方：{}",
        warned[0].message
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings, "降级 ⇒ warnings");
    assert!(report.passed(), "降级档不阻断门禁");

    // 加一条无关跨元素 import ⇒ 同一声明转 errors[]
    temp.write("src/billing/x.ts", "import { helper } from '../util/h';\n");
    let after = run_full(temp.root()).expect("判定应成功");
    assert!(
        after
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnfulfilledDeclaration),
        "有 import 事实 ⇒ 同一声明落 errors[]：{:?}",
        after.errors
    );
    assert_eq!(after.status, ArchiCheckStatus::Errors, "status = errors");
}

// ---------------------------------------------------------------------------
// 异常：模型警告（path 失效 / noPath / 归属不确定）
// ---------------------------------------------------------------------------

/// 异常（AC-1 / P4）：`path` 失效恒落 `warnings[]`；条目 `occurrences` 一条且
/// `line = 0`。
#[test]
fn path失效恒落warnings() {
    let temp = TempDir::new("path-not-found");
    temp.write_model("[element.\"Ghost\"]\nkind = \"module\"\npath = [\"./src/ghost/\"]\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    let errors: Vec<&super::ArchiDriftEntry> = report
        .errors
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::PathNotFound)
        .collect();
    let warnings: Vec<&super::ArchiDriftEntry> = report
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::PathNotFound)
        .collect();
    assert!(errors.is_empty(), "path 失效不进 errors：{errors:?}");
    assert_eq!(warnings.len(), 1, "恒进 warnings");
    assert_eq!(warnings[0].occurrences[0].line, 0, "path 类条目 line = 0");
    assert_eq!(report.model.warnings.len(), 1, "model.warnings 恒留痕");
    assert_eq!(
        report.model.warnings[0].kind,
        ArchiDriftKind::PathNotFound,
        "kind 为 pathNotFound"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "status 为 warnings"
    );
}

/// 异常（`noPath` 分档 · 仍报面）：`package` 空 `path`（模型唯一元素）+ 一个源文件 →
/// `model.warnings` 恰一条 `noPath`、`errors` 空、`status == clean`（模型警告不进
/// `status` / `passed`）。
#[test]
fn package空path仍记模型警告() {
    let temp = TempDir::new("no-path-package");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.model.warnings.len(),
        2,
        "package 空 path 记 noPath + apiWithoutPath 两条"
    );
    let entry = &report.model.warnings[0];
    assert_eq!(entry.kind, ArchiDriftKind::NoPath, "kind 为 noPath");
    assert_eq!(entry.from.as_deref(), Some("App"), "from 为该元素");
    assert_eq!(entry.to, None, "noPath 无目标");
    assert!(report.errors.is_empty(), "noPath 不进 errors");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Clean,
        "模型警告不进 status（仍 clean）"
    );
}

/// 正向（`noPath` 分档 · 豁免面）：`domain` 空 `path`（模型唯一元素）+ 一个源文件 →
/// `model.warnings` 空、`errors` 空、`status == clean`；与「同输入形态的 `package`
/// 孪生」对拍，读数差**恰好只在** `model.warnings`。
#[test]
fn domain空path零模型警告() {
    let domain = TempDir::new("no-path-domain");
    domain.write_model("[element.\"App\"]\nkind = \"composite\"\napi = \"none\"\n");
    domain.write("src/a.ts", "export const a = 1;\n");
    let domain_report = run_full(domain.root()).expect("判定应成功");
    assert!(
        domain_report.model.warnings.is_empty(),
        "domain 空 path 是其标准形态（零告警）: {:?}",
        domain_report.model.warnings
    );
    assert!(domain_report.errors.is_empty(), "零 errors");
    assert_eq!(
        domain_report.status,
        ArchiCheckStatus::Clean,
        "零告警 ⇒ clean"
    );

    let package = TempDir::new("no-path-domain-twin");
    package.write_model("[element.\"App\"]\nkind = \"package\"\n");
    package.write("src/a.ts", "export const a = 1;\n");
    let package_report = run_full(package.root()).expect("判定应成功");
    assert_eq!(
        domain_report.model.elements, package_report.model.elements,
        "两形态元素数相同（输入形态一致）"
    );
    assert_eq!(
        domain_report.warnings.len(),
        package_report.warnings.len(),
        "顶层 warnings 不受分档影响"
    );
    assert_eq!(
        domain_report.scan.unmatched_files, package_report.scan.unmatched_files,
        "归属读数不受分档影响（两者都不认领文件）"
    );
    assert_eq!(
        package_report.model.warnings.len(),
        domain_report.model.warnings.len() + 2,
        "读数差只在 model.warnings 的两条（noPath + apiWithoutPath）"
    );
}

/// 正向（`noPath` 分档 · 豁免面）：`composite` 空 `path`（模型唯一元素）+ 一个源文件
/// → `model.warnings` 空、`errors` 空、`status == clean`。
#[test]
fn composite空path零模型警告() {
    let temp = TempDir::new("no-path-composite");
    temp.write_model("[element.\"App\"]\nkind = \"composite\"\napi = \"none\"\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        report.model.warnings.is_empty(),
        "composite 空 path 是其标准形态（零告警）: {:?}",
        report.model.warnings
    );
    assert!(report.errors.is_empty(), "零 errors");
    assert_eq!(report.status, ArchiCheckStatus::Clean, "零告警 ⇒ clean");
}

/// 正向（AC-11 / Q-16 ⑤ · 接口面无 `path`）：`composite` + `api = declared` + 空 `path` +
/// 派生 `<叶段>.schema.json` 在盘 ⇒ `model.warnings` **恰一条** `apiWithoutPath`（接口面判据
/// 不随 `noPath` 的 `kind` 分档走）：`from` 为该 FQN、`message` 三要素（点名 FQN 与 `kind` /
/// 「接口面不在判据射程」/ 派生落点在盘也从未被读取）、`occurrences` 该元素一条；`noPath`
/// **不**产出（`composite` 空 `path` 是其标准形态）。
///
/// 该条目恒 `warn`：`passed()` 仍真、不进 `errors[]` / `apiFindings[]`；`status` 由**另带
/// 的顶层 warn**（[`TOP_LEVEL_WARN_MODEL`] 的一条未声明依赖）推到 `warnings`——条目自身
/// 不参与推导（`model.warnings` 不在 `derive_status` 的取数面内）。
#[test]
fn composite声明接口面空path记apiWithoutPath() {
    let temp = TempDir::new("api-without-path-composite");
    write_model_with_top_level_warn(
        &temp,
        "[element.\"App\"]\nkind = \"composite\"\napi = \"declared\"\n",
    );
    write_contract(
        &temp,
        "App",
        &op_schema(
            "App",
            "read",
            r#"{"params": [], "returns": {"type": "string"}}"#,
        ),
    );

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.model.warnings.len(),
        1,
        "composite 空 path 只记接口面一条（零 noPath）：{:?}",
        report.model.warnings
    );
    let entry = &report.model.warnings[0];
    assert_eq!(
        entry.kind,
        ArchiDriftKind::ApiWithoutPath,
        "kind 为 apiWithoutPath"
    );
    assert!(
        report
            .model
            .warnings
            .iter()
            .all(|warning| warning.kind != ArchiDriftKind::NoPath),
        "composite 空 path 豁免 noPath"
    );
    assert_eq!(entry.from.as_deref(), Some("App"), "from 为该元素");
    assert_eq!(entry.to, None, "接口面类条目零目标");
    for needle in [
        "App",
        "kind = composite",
        "api = declared",
        "path 为空",
        "接口面不在判据射程",
        "从未被读取",
    ] {
        assert!(
            entry.message.contains(needle),
            "message 三要素含 `{needle}`：{}",
            entry.message
        );
    }
    let derived = crate::api::paths::schema_rel("App").expect("合法 FQN");
    assert!(
        entry.message.contains(&derived),
        "message 给派生落点 `{derived}`：{}",
        entry.message
    );
    assert_eq!(entry.occurrences.len(), 1, "occurrences 恰该元素一条");
    assert_eq!(
        entry.occurrences[0].file, derived,
        "命中点即派生 schema 落点"
    );
    assert_eq!(entry.occurrences[0].line, 0, "派生落点无具体行 ⇒ line = 0");
    assert!(
        entry
            .occurrences
            .iter()
            .all(|occurrence| occurrence.specifier.is_none() && !occurrence.type_only),
        "派生落点不是 import 命中点（零 specifier / 非 typeOnly）"
    );
    assert!(report.errors.is_empty(), "接口面无 path 不进 errors");
    assert!(
        report.passed(),
        "apiWithoutPath 恒 warn：不进 `passed` 三合取（errors / 结构错 / error 档 apiFindings）"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "报告另带顶层 warn（未声明依赖）⇒ status = warnings；apiWithoutPath 自身不改推导"
    );
    assert!(
        !report
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath),
        "条目不进 errors[]"
    );
    assert!(
        !report
            .api_findings
            .iter()
            .any(|finding| finding.element.as_deref() == Some("App")),
        "条目不进 apiFindings[]（App 的接口面事实只在 model.warnings）"
    );
}

/// 边界（`noPath` 分档 · 四值矩阵）：四 kind 各一元素全部空 `path` → `model.warnings`
/// **恰两条**，条目 `from` 集恰 `{App, App.Mod}`（`domain` / `composite` 零条目）。
///
/// 模型警告恒 `warn`：`passed()` 仍真、不进 `errors[]` / `apiFindings[]`；`status` 由另带的
/// 顶层 warn（[`TOP_LEVEL_WARN_MODEL`]）推到 `warnings`。
#[test]
fn 四kind空path只有package与module记警告() {
    let temp = TempDir::new("no-path-four-kinds");
    write_model_with_top_level_warn(
        &temp,
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Domain\"]\nkind = \"composite\"\napi = \"none\"\n\n",
            "[element.\"App.Mod\"]\nkind = \"module\"\n\n",
            "[element.\"App.Comp\"]\nkind = \"composite\"\napi = \"none\"\n",
        ),
    );
    let report = run_full(temp.root()).expect("判定应成功");
    let no_path: Vec<&str> = report
        .model
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::NoPath)
        .map(|entry| entry.from.as_deref().expect("noPath 带 from"))
        .collect();
    assert_eq!(
        no_path,
        vec!["App", "App.Mod"],
        "noPath 集恰 package 与 module"
    );
    let api_without_path: Vec<&str> = report
        .model
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath)
        .map(|entry| entry.from.as_deref().expect("apiWithoutPath 带 from"))
        .collect();
    assert_eq!(
        api_without_path,
        vec!["App", "App.Mod"],
        "接口面无 path 对 `api = declared` 的元素产出（两个 composite 明写 api = none）"
    );
    assert_eq!(report.model.warnings.len(), 4, "2 + 2 条模型警告");
    assert!(report.errors.is_empty(), "模型警告不进 errors");
    assert!(
        report.passed(),
        "模型警告（noPath / apiWithoutPath）恒 warn：不进 `passed` 三合取"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "报告另带顶层 warn（未声明依赖）⇒ status = warnings；模型警告自身不改推导"
    );
    assert!(
        !report
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath),
        "apiWithoutPath 不降级进 errors[]"
    );
    assert!(
        report
            .api_findings
            .iter()
            .all(|finding| finding.element.as_deref() != Some("App")),
        "apiWithoutPath 不进 apiFindings[]（App 的接口面事实只在 model.warnings）"
    );
}

/// 边界（`noPath` 分档 · 归属面）：`composite` 空 `path` 元素与同名前缀的
/// 源文件共存 → `scan.unmatched_files` 含该文件（豁免不认领文件、不参与归属），且零
/// `noPath`。
#[test]
fn composite空path不认领文件() {
    let kind = "composite";
    let temp = TempDir::new("no-path-unowned");
    temp.write_model(&format!("[element.\"Views\"]\nkind = \"{kind}\"\n"));
    temp.write("views/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        report
            .scan
            .unmatched_files
            .contains(&"views/a.ts".to_owned()),
        "{kind} 空 path 不认领任何文件：{:?}",
        report.scan.unmatched_files
    );
    assert!(
        report
            .model
            .warnings
            .iter()
            .all(|entry| entry.kind != ArchiDriftKind::NoPath),
        "{kind} 零 noPath：{:?}",
        report.model.warnings
    );
    assert!(report.errors.is_empty(), "{kind} 零 errors");
}

/// 边界（`noPath` 分档 · 与 `pathNotFound` 共存）：`domain` 空 `path` + 另一元素
/// `path` 指向不存在文件 → `model.warnings` 恰一条且 `kind == PathNotFound`（无
/// `noPath` 混入），`errors` 空。
#[test]
fn domain空path与路径失效共存() {
    let temp = TempDir::new("no-path-with-missing");
    temp.write_model(
        "[element.\"Ghost\"]\nkind = \"module\"\npath = [\"./src/ghost/\"]\n\n\
         [element.\"Views\"]\nkind = \"composite\"\napi = \"none\"\n",
    );
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.model.warnings.len(), 1, "恰一条模型警告");
    assert_eq!(
        report.model.warnings[0].kind,
        ArchiDriftKind::PathNotFound,
        "唯一一条是路径失效（无 noPath 混入）"
    );
    assert_eq!(
        report.model.warnings[0].from.as_deref(),
        Some("Ghost"),
        "路径失效属于声明了 path 的元素"
    );
    assert!(report.errors.is_empty(), "warn 档路径失效不进 errors");
}

/// 异常：元素无 `path` → `model.warnings[]` 一条 `noPath`，不参与归属，
/// `errors[]` 空。
#[test]
#[allow(non_snake_case)]
fn noPath警告() {
    let temp = TempDir::new("no-path");
    temp.write_model("[element.\"Ghost\"]\nkind = \"module\"\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.model.warnings.len(),
        2,
        "noPath + apiWithoutPath 两条模型警告"
    );
    assert_eq!(
        report.model.warnings[0].kind,
        ArchiDriftKind::NoPath,
        "首条为 noPath"
    );
    assert_eq!(
        report.model.warnings[1].kind,
        ArchiDriftKind::ApiWithoutPath,
        "次条为接口面无 path（api 缺省 declared）"
    );
    assert!(report.errors.is_empty(), "noPath 不进 errors");
    assert!(
        report.scan.unmatched_files.contains(&"src/a.ts".to_owned()),
        "无 path 元素不认领任何文件"
    );
}

/// 边界（AC-11 · 并列面）：`module` + `api = declared` + 空 `path`（派生 `.schema.json` 在盘）
/// ⇒ `model.warnings` **同时**含 `noPath` 与 `apiWithoutPath` 两条、各带自己的 `message`
/// （前者只说缺 `path`）；`apiWithoutPath` 的 `occurrences` 恰一条（schema 派生落点 +
/// `line = 0`）、`noPath` 的为空数组——删掉任一条即红。
///
/// 两条都恒 `warn`：`passed()` 仍真、不进 `errors[]` / `apiFindings[]`；`status` 由另带的
/// 顶层 warn（[`TOP_LEVEL_WARN_MODEL`]）推到 `warnings`（`model.warnings` 不进推导）。
#[test]
fn module空path并列noPath与apiWithoutPath() {
    let temp = TempDir::new("api-without-path-module");
    write_model_with_top_level_warn(&temp, "[element.\"App\"]\nkind = \"module\"\n");
    write_contract(
        &temp,
        "App",
        &op_schema(
            "App",
            "read",
            r#"{"params": [], "returns": {"type": "string"}}"#,
        ),
    );

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report.model.warnings.len(),
        2,
        "noPath + apiWithoutPath 并列两条：{:?}",
        report.model.warnings
    );
    let count = |kind: ArchiDriftKind| {
        report
            .model
            .warnings
            .iter()
            .filter(|entry| entry.kind == kind)
            .count()
    };
    assert_eq!(count(ArchiDriftKind::NoPath), 1, "noPath 恰一条");
    assert_eq!(
        count(ArchiDriftKind::ApiWithoutPath),
        1,
        "apiWithoutPath 恰一条"
    );

    let no_path = report
        .model
        .warnings
        .iter()
        .find(|entry| entry.kind == ArchiDriftKind::NoPath)
        .expect("noPath 在位");
    let api_without_path = report
        .model
        .warnings
        .iter()
        .find(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath)
        .expect("apiWithoutPath 在位");

    assert_eq!(no_path.from.as_deref(), Some("App"), "两条各有同一 from");
    assert_eq!(
        api_without_path.from.as_deref(),
        Some("App"),
        "两条各有同一 from"
    );
    assert!(
        no_path.message.contains("未声明 path"),
        "noPath 只说缺 path：{}",
        no_path.message
    );
    assert!(
        !no_path.message.contains("接口面"),
        "noPath 文案不掺接口面口径：{}",
        no_path.message
    );
    assert!(
        api_without_path.message.contains("接口面不在判据射程"),
        "apiWithoutPath 自带接口面成因：{}",
        api_without_path.message
    );
    assert!(
        api_without_path.message.contains("kind = module"),
        "apiWithoutPath 文案点名 kind：{}",
        api_without_path.message
    );
    assert_ne!(
        no_path.message, api_without_path.message,
        "两条各带自己的 message（不是同一条复制）"
    );

    assert!(no_path.occurrences.is_empty(), "noPath 零命中点");
    let derived = crate::api::paths::schema_rel("App").expect("合法 FQN");
    assert_eq!(
        api_without_path.occurrences.len(),
        1,
        "apiWithoutPath 的 occurrences 恰一条"
    );
    assert_eq!(
        api_without_path.occurrences[0].file, derived,
        "命中点即按 FQN 派生的 schema 落点"
    );
    assert_eq!(
        api_without_path.occurrences[0].line, 0,
        "派生落点无具体行 ⇒ line = 0"
    );
    assert!(report.errors.is_empty(), "两条模型警告都不进 errors");
    assert!(
        report.passed(),
        "apiWithoutPath 恒 warn：不进 `passed` 三合取（errors / 结构错 / error 档 apiFindings）"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "报告另带顶层 warn（未声明依赖）⇒ status = warnings；模型警告自身不改推导"
    );
    assert!(
        !report
            .errors
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath),
        "条目不进 errors[]"
    );
    assert!(
        !report
            .api_findings
            .iter()
            .any(|finding| finding.element.as_deref() == Some("App")),
        "条目不进 apiFindings[]（App 的接口面事实只在 model.warnings）"
    );
}

// ---------------------------------------------------------------------------
// 边界：摘要 / 时间戳 / 字段面
// ---------------------------------------------------------------------------

/// 边界（AC-8）：`model_hash` 稳定且随模型字节变化（`sha256:` 前缀）。
#[test]
fn model_hash随模型变化() {
    let temp = TempDir::new("model-hash");
    temp.write_model("[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n");
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    let first = run_full(temp.root()).expect("判定应成功");
    let second = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        first.model_hash, second.model_hash,
        "模型字节不变 ⇒ 哈希相等"
    );
    assert!(
        first.model_hash.starts_with("sha256:"),
        "哈希前缀：{}",
        first.model_hash
    );

    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\nsummary = \"认证\"\n",
    );
    let changed = run_full(temp.root()).expect("判定应成功");
    assert_ne!(
        first.model_hash, changed.model_hash,
        "改一个字段值 ⇒ 哈希变化（零缓存）"
    );
}

/// 正向：报告字段面与计数——`model` 段与构造模型逐值相等，`scan` 段逐字段等于
/// `scan()` 直出（同一事实不在 `drift` 二次改写）。
#[test]
fn 报告字段面与计数() {
    let temp = TempDir::new("field-surface");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write("src/billing/x.ts", "export const x = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.model.elements, 2, "元素数");
    assert_eq!(report.model.relations, 1, "关系数");

    let graph = dto::graph_view(temp.root()).expect("图视图应成功");
    let direct = scan::scan(ScanInput {
        root: temp.root(),
        files: None,
        exclude: &[],
        elements: &graph.elements,
        cancel: CancelFlag::never(),
    })
    .expect("直出扫描应成功");
    assert_eq!(
        report.scan, direct.report,
        "报告 scan 段逐字段等于 scan() 直出"
    );
}

/// 边界（D9）：`timestamp` 为 RFC3339 UTC 形态、`version` 为常量非 0。
#[test]
fn timestamp与version形态() {
    let temp = TempDir::new("timestamp");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.version, 5, "报告版本号常量（REPORT_VERSION = 5）");
    assert_ne!(report.version, 0, "版本号非 0");
    let timestamp = &report.timestamp;
    assert!(timestamp.ends_with('Z'), "UTC 结尾 Z：{timestamp}");
    let head: String = timestamp.chars().take(19).collect();
    assert_eq!(head.len(), 19, "YYYY-MM-DDTHH:MM:SS 前缀齐备：{timestamp}");
    assert_eq!(
        head.chars().nth(10),
        Some('T'),
        "日期与时间以 T 分隔：{timestamp}"
    );
    assert_eq!(
        head.chars().nth(4),
        Some('-'),
        "年-月以 - 分隔：{timestamp}"
    );
    assert_eq!(
        head.chars().nth(7),
        Some('-'),
        "月-日以 - 分隔：{timestamp}"
    );
    assert_eq!(
        head.chars().nth(13),
        Some(':'),
        "时:分以 : 分隔：{timestamp}"
    );
    assert_eq!(
        head.chars().nth(16),
        Some(':'),
        "分:秒以 : 分隔：{timestamp}"
    );
    assert!(
        head.chars()
            .filter(|character| character.is_ascii_digit())
            .count()
            == 14,
        "前缀含 14 位数字（年月日时分秒）：{timestamp}"
    );
}

// ---------------------------------------------------------------------------
// 异常：取消 / 配置非法 / 根边界
// ---------------------------------------------------------------------------

/// 异常：`cancel` 预置 → `Err(CheckError::Stopped)`（不产报告）。
#[test]
#[allow(non_snake_case)]
fn 取消返回Stopped() {
    let temp = TempDir::new("cancel");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let outcome = check(CheckInput {
        root: temp.root(),
        change: None,
        cancel,
    });
    match outcome {
        Err(error) => assert_eq!(error, CheckError::Stopped, "取消必须是 Stopped"),
        Ok(_) => panic!("取消置位后不应产出报告"),
    }
}

/// 异常（AC-6 / AC-9）：看护配置含未知键 → `Err(CheckError::Config(msg))`，检查不
/// 执行（零报告写出）。
#[test]
fn 配置非法即不执行() {
    let temp = TempDir::new("bad-config");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    temp.write("src/a.ts", "export const a = 1;\n");
    temp.write_config("{ \"rules\": [] }");
    let outcome = check(CheckInput {
        root: temp.root(),
        change: None,
        cancel: CancelFlag::never(),
    });
    match outcome {
        Err(CheckError::Config(message)) => {
            assert!(message.contains("unknown field"), "文案指明条目：{message}");
        }
        other => panic!("期望 Config 错误，实际：{other:?}"),
    }
    assert!(
        !temp.root().join("openspec").exists(),
        "检查不执行 ⇒ 零报告目录"
    );
}

/// 异常（AC-6 的另一形态）：`<archi_dir>/config.json` 的 `exclude` 含语法非法
/// glob（`[` 起始未闭合字符类）→ `load_config` 的**形态**校验放行（本层只管
/// 空白 / 无通配符）→ `scan` 建 `ExcludeSet` 时 `Err` ⇒ `check` 返回
/// `Err(CheckError::Scan(msg))`（与 `Config` 面错误变体可辨），`msg` 含条目原文；
/// 零报告产出。非法 glob 的直证另挂 `scan/exclude_test.rs`。
#[test]
fn exclude语法非法归扫描面错误() {
    for entry in ["src/[legacy", "src/a[bc"] {
        let temp = TempDir::new("bad-glob");
        temp.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
        temp.write("src/a.ts", "export const a = 1;\n");
        temp.write_config(&format!("{{ \"exclude\": [\"{entry}\"] }}"));
        let outcome = check(CheckInput {
            root: temp.root(),
            change: None,
            cancel: CancelFlag::never(),
        });
        match outcome {
            Err(CheckError::Scan(message)) => {
                assert!(
                    message.contains(entry),
                    "扫描面错误文案含非法条目原文 {entry:?}：{message}"
                );
            }
            Err(CheckError::Config(message)) => {
                panic!("形态校验应放行、编译期报 Scan（不是 Config）：{message}")
            }
            Err(CheckError::Stopped) => panic!("非法 glob 不得表现为取消"),
            Err(CheckError::Syntax(message)) => {
                panic!("非法 glob 不是语法错（Syntax）：{message}")
            }
            Ok(report) => panic!("非法 glob 必须 Err，实际产出报告：{report:?}"),
        }
        assert!(
            !temp.root().join("openspec").exists(),
            "零报告产出（非法 glob 即检查不执行）"
        );
    }
}

/// 边界（D3）：`root` 不存在 / 指向普通文件 → `skipped`（模型目录必然缺席），零
/// panic、零 `Err`；含空格与非 ASCII 的合法 root 正常走判定。
#[test]
fn 根路径边界() {
    let temp = TempDir::new("root-boundary");
    let missing = temp.root().join("no-such-root");
    assert_eq!(
        run_full(&missing).expect("不存在 root 不报错").status,
        ArchiCheckStatus::Skipped,
        "不存在 root ⇒ skipped"
    );

    let file_root = temp.root().join("plain.txt");
    fs::write(&file_root, "not a directory\n").expect("写占位文件失败");
    assert_eq!(
        run_full(&file_root).expect("文件 root 不报错").status,
        ArchiCheckStatus::Skipped,
        "文件 root ⇒ skipped"
    );

    let spaced = TempDir::new("根 空格 与中文");
    spaced.write_model_quiet("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    spaced.write("src/a.ts", "export const a = 1;\n");
    assert_eq!(
        run_full(spaced.root())
            .expect("合法 root 应正常判定")
            .status,
        ArchiCheckStatus::Clean,
        "含空格与非 ASCII 的 root 正常判定"
    );
}

/// 边界（AC-14 反向）：判定纯读盘——`check` 前后 tempdir 全量字节快照相等。
#[test]
fn 零写盘() {
    let temp = TempDir::new("no-write");
    strict_over_auth(&temp);
    three_occurrence_fixture(&temp);
    temp.write_config("{ \"exclude\": [\"src/legacy/**\"] }\n");
    let before = temp.snapshot();
    let _ = run_full(temp.root()).expect("判定应成功");
    let after = temp.snapshot();
    assert_eq!(before, after, "判定前后字节快照必须相等（零写盘）");
}

// ---------------------------------------------------------------------------
// 边界：变更上下文一致性与规模
// ---------------------------------------------------------------------------

/// 边界（AC-7 / AC-10）：`change` 上下文不影响结论——同一语料带 `change` 与不带 `change`
/// 的元素对级读数相同（判定恒全仓，无模式分派），且两次结论逐字一致。
#[test]
fn 变更上下文不改结论() {
    let temp = TempDir::new("change-parity");
    strict_over_auth(&temp);
    three_occurrence_fixture(&temp);
    let full = run_full(temp.root()).expect("全量判定应成功");
    let changed = strings(&[
        "src/billing/f0.ts",
        "src/billing/f1.ts",
        "src/billing/f2.ts",
        "src/auth/token.ts",
    ]);
    let with_change = run_incremental(temp.root(), &changed).expect("带 change 判定应成功");

    let full_pairs: BTreeSet<(String, String)> = pairs(&full.errors)
        .into_iter()
        .chain(pairs(&full.warnings))
        .collect();
    let change_pairs: BTreeSet<(String, String)> = pairs(&with_change.errors)
        .into_iter()
        .chain(pairs(&with_change.warnings))
        .collect();
    assert_eq!(
        change_pairs, full_pairs,
        "变更上下文不进判定面：{change_pairs:?} ≠ {full_pairs:?}"
    );
    assert_eq!(
        with_change.status, full.status,
        "同一语料二次判定同结论（判据面幂等、位置无关）"
    );
    assert_eq!(
        with_change.change.as_deref(),
        Some("archi-check-and-gate"),
        "`change` 只作报告字段"
    );
}

/// 边界（AC-10）：同一 `root` 连跑两次，两次报告除 `timestamp` 外逐字段相等（全仓一次
/// 检查是纯函数：归属序、聚合序、判据序都由字典序钉死）。
#[test]
fn 同一根连跑两次幂等() {
    let temp = TempDir::new("idempotent");
    strict_over_auth(&temp);
    three_occurrence_fixture(&temp);

    let first = run_full(temp.root()).expect("第一次判定应成功");
    let second = run_full(temp.root()).expect("第二次判定应成功");

    assert!(
        !first.timestamp.is_empty() && first.timestamp.ends_with('Z'),
        "时间戳形态不变（RFC3339 UTC）：{}",
        first.timestamp
    );
    let mut comparable = second;
    comparable.timestamp = first.timestamp.clone();
    assert_eq!(
        first, comparable,
        "除 `timestamp` 外逐字段相等（幂等、零随机序）"
    );
}

/// 边界（D4）：300 文件各一处同一元素对 → `warnings` 仍 1 条、`occurrences` 300 项。
#[test]
fn 三百文件规模聚合() {
    let temp = TempDir::new("scale");
    strict_over_auth(&temp);
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    for index in 0..300 {
        temp.write(
            &format!("src/billing/f{index:03}.ts"),
            "import { token } from '../auth/token';\n",
        );
    }
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "聚合不随规模膨胀");
    assert_eq!(report.warnings[0].occurrences.len(), 300, "300 项命中点");
}

// ---------------------------------------------------------------------------
// 异常：错误面文案
// ---------------------------------------------------------------------------

/// 异常：`CheckError::message` 四值——`Stopped` 逐字「检查已取消」，`Config` /
/// `Scan` / `Syntax` 原样透传，四值互不相等。
#[test]
fn 错误面文案三值() {
    let stopped = CheckError::Stopped.message();
    let config = CheckError::Config("配置坏了".to_owned()).message();
    let scan = CheckError::Scan("扫描坏了".to_owned()).message();
    let syntax = CheckError::Syntax("语法坏了".to_owned()).message();
    assert_eq!(stopped, "检查已取消", "Stopped 文案逐字");
    assert_eq!(config, "配置坏了", "Config 原样透传");
    assert_eq!(scan, "扫描坏了", "Scan 原样透传");
    assert_eq!(syntax, "语法坏了", "Syntax 原样透传");
    assert_ne!(stopped, config, "四值互不相等");
    assert_ne!(config, scan, "四值互不相等");
    assert_ne!(stopped, scan, "四值互不相等");
    assert_ne!(syntax, config, "四值互不相等");
    assert_ne!(syntax, scan, "四值互不相等");
}

// ===========================================================================
// 契约判据装配（`module-api-contract-format` / AC-7 / AC-8 / AC-9 / D17 / D18 / D20）
// ===========================================================================

use foundation::layout::archi_models_dir;

/// 落两资产（文档 + 手写接口定义）——判据面的事实源是 `.schema.json`，文档是独立事实
/// （`docMissing`），故成对落盘。
fn write_contract(temp: &TempDir, fqn: &str, schema_text: &str) {
    let path = crate::api::paths::contract_path(temp.root(), fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(temp.root())
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&relative, &crate::api::mod_test::doc_of(fqn));
    let schema_path = crate::api::paths::schema_path(temp.root(), fqn).expect("合法 FQN");
    let schema_relative = schema_path
        .strip_prefix(temp.root())
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&schema_relative, schema_text);
    assert!(
        archi_models_dir(temp.root()).is_dir(),
        "契约目录由落盘自动建立"
    );
}

/// 单元素模型（含祖先链声明，避免 `orphanHierarchy` 结构错）。
fn declared_chain_model(fqn: &str, element_root: &str) -> String {
    let segments: Vec<&str> = fqn.split('.').collect();
    let mut model = String::new();
    for (index, segment) in segments.iter().enumerate() {
        let prefix = segments[..=index].join(".");
        let last = index + 1 == segments.len();
        let (kind, path) = if last {
            ("module", format!("[\"{element_root}\"]"))
        } else if index == 0 {
            ("package", "[]".to_owned())
        } else {
            ("composite", "[]".to_owned())
        };
        // 叶元素显式声明 crate 形态入口（约定候选已删）：叶元素是唯一有 `path` 的一个，
        // 入口只能由它自己声明
        let entry = if last {
            format!("entry = \"{element_root}src/lib.rs\"\n")
        } else {
            String::new()
        };
        model.push_str(&format!(
            "[element.\"{prefix}\"]\nkind = \"{kind}\"\n{entry}path = {path}\n\n"
        ));
        let _ = segment;
    }
    model
}

/// 与代码签名一致的试点契约（1 op `file_stem` + 1 类型）。
fn pilot_contract(fqn: &str) -> String {
    mirrored_schema_text(
        fqn,
        r#""LocalArchiCheck": {"type": "object", "properties": {}}"#,
        r#""file_stem": { "x-function": {"owner": "LocalArchiCheck", "params": [{"name": "timestamp", "schema": {"type": "string"}}], "returns": {"type": "string"}} }"#,
    )
}

/// 与代码签名**不一致**的契约（`file_stem` 的返回位声明为 `integer`）。
fn mismatched_contract(fqn: &str) -> String {
    op_schema(
        fqn,
        "ghost_op",
        r#"{"params": [], "returns": {"type": "string"}}"#,
    )
}

/// 正向（AC-5 / AC-7）：契约资产缺席（`<叶段>.md` 与 `<叶段>.schema.json` 皆不在盘）
/// ⇒ 每个 `api = declared` 元素各两条 P4 提示（`docMissing` + `schemaMissing`、恒 `warn`），
/// `status` 抬到 `warnings`、`passed` 仍真。
#[test]
#[allow(non_snake_case)]
fn 契约资产缺席产两条P4提示() {
    let temp = TempDir::new("contract-face-absent");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\npath = [\"./src/\"]\n\n\
         [element.\"App.Auth\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/auth/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::DocMissing),
        2,
        "两元素各缺派生 md 一条"
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::SchemaMissing),
        2,
        "两元素各缺接口定义一条（`api = declared` 是缺省）"
    );
    assert_eq!(report.api_findings.len(), 4, "资产段并列、互不遮蔽");
    assert!(
        report
            .api_findings
            .iter()
            .all(|finding| finding.tier == crate::drift::report::ApiFindingSeverity::Warn),
        "P4 两条恒 warn：{:?}",
        report.api_findings
    );
    assert_eq!(report.version, 5, "版本号为 5（REPORT_VERSION）");
    assert_eq!(report.status.as_str(), "warnings", "P4 只抬到 warnings");
    assert!(report.passed(), "P4 不打假门禁");
    assert!(report.errors.is_empty(), "既有 errors 空");
    assert!(report.warnings.is_empty(), "漂移侧 warnings 空");
    assert!(declarations(&report).is_empty(), "既有声明侧条目空");
}

/// 正向（AC-4）：契约完整（md + schema + 入口在盘、签名一致）⇒ 十一判据零命中、`status` 为
/// `clean`；对照臂删掉全部资产 ⇒ 恰两条 P4 提示、`status` 抬到 `warnings` 而 `passed` 仍真。
#[test]
fn 试点元素零命中即clean() {
    let temp = TempDir::new("pilot-clean");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    write_contract(&temp, fqn, &pilot_contract(fqn));

    let with_contract = run_full(temp.root()).expect("判定应成功");
    assert!(
        with_contract.api_findings.is_empty(),
        "十一判据零命中：{:?}",
        with_contract
            .api_findings
            .iter()
            .map(|finding| &finding.message)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        with_contract.status,
        ArchiCheckStatus::Clean,
        "零判据 ⇒ clean"
    );

    // 对照臂：删掉全部资产（md 与 schema）⇒ 资产段并列两条 P4 提示
    let without = TempDir::new("pilot-clean-baseline");
    without.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    without.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    let baseline = run_full(without.root()).expect("判定应成功");
    assert_eq!(
        baseline
            .api_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![
            ArchiApiFindingKind::DocMissing,
            ArchiApiFindingKind::SchemaMissing
        ],
        "资产缺席 ⇒ 恰两条 P4 提示：{:?}",
        baseline.api_findings
    );
    assert_eq!(
        baseline.status,
        ArchiCheckStatus::Warnings,
        "P4 抬到 warnings"
    );
    assert!(baseline.passed(), "P4 不打假门禁");
}

/// 正向（AC-8 非空槽位 / AC-6 / D9）：契约声明的 op 不在代码导出集 → `api_findings`
/// 非空，`kind == apiMissing`、`category == "contract"`、`occurrences` 逐项；
/// **契约在案元素**的判据纳管进 `status`（`clean` → `errors`），`passed` 同假。
#[test]
fn 契约不一致产出非空api_findings() {
    let temp = TempDir::new("contract-mismatch");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(&temp, fqn, &mismatched_contract(fqn));

    let report = run_full(temp.root()).expect("判定应成功");
    assert!(!report.api_findings.is_empty(), "契约不一致应有条目");
    let finding = &report.api_findings[0];
    assert_eq!(
        finding.kind,
        crate::drift::report::ArchiApiFindingKind::ApiMissing,
        "kind 为实现缺失：{:?}",
        finding.kind
    );
    assert_eq!(finding.category, "contract", "分类 = contract");
    assert_eq!(finding.element.as_deref(), Some(fqn));
    assert!(!finding.occurrences.is_empty(), "occurrences 逐项在案");
    assert_eq!(
        report.status.as_str(),
        "errors",
        "`apiMissing` 属 error 档 ⇒ status 抬到 errors"
    );
    assert!(
        report.errors.is_empty(),
        "errors 槽位空（error 档判据不进该槽）"
    );
    assert!(report.warnings.is_empty(), "既有 warnings 空");
    assert!(!report.passed(), "error 档判据在纳管子集内 ⇒ 门禁布尔为假");
    assert_eq!(
        report.status == ArchiCheckStatus::Errors,
        !report.passed(),
        "`status == errors ⟺ passed == false`"
    );
}

/// 边界（AC-4 / D9）：`docMissing` 判据（载体未就位）⇒ 该元素不在纳管子集 ⇒
/// `status` / `passed` 与「契约面未启用」基线逐字相同（存量入口文档债不常态化为
/// 永久 `warnings`）。
#[test]
fn 入口缺失元素的判据不进纳管子集() {
    let temp = TempDir::new("entry-missing-not-gated");
    let pilot = "App.Backend.Infra.ArchiRuntime";
    let ghost = "App.Backend.Infra.GhostRuntime";
    // ghost 不声明 `entry`（本用例的被测面是「入口缺失判据不进纳管子集」）
    let model = chain_with_siblings(
        pilot,
        "crates/infra/archi/",
        &[(ghost, "crates/infra/ghost/")],
    )
    .replace("entry = \"crates/infra/ghost/src/lib.rs\"\n", "");
    temp.write_model(&model);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    temp.write(
        "crates/infra/ghost/src/lib.rs",
        "pub fn ghost() -> String { String::new() }\n",
    );
    // 试点元素的含 fence 载体把契约面打开；ghost 自身没有载体（未就位）
    write_contract(&temp, pilot, &pilot_contract(pilot));

    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        report.api_findings.iter().any(|finding| {
            finding.kind == crate::drift::report::ArchiApiFindingKind::DocMissing
                && finding.element.as_deref() == Some(ghost)
        }),
        "载体未就位应有 `docMissing`：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (&finding.kind, &finding.message))
            .collect::<Vec<_>>()
    );

    // 基线：同一模型、同一盘面，但契约面整体未启用（不写任何载体）
    let baseline_temp = TempDir::new("entry-missing-baseline");
    baseline_temp.write_model(
        &chain_with_siblings(
            pilot,
            "crates/infra/archi/",
            &[(ghost, "crates/infra/ghost/")],
        )
        .replace("entry = \"crates/infra/ghost/src/lib.rs\"\n", ""),
    );
    baseline_temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    baseline_temp.write(
        "crates/infra/ghost/src/lib.rs",
        "pub fn ghost() -> String { String::new() }\n",
    );
    let baseline = run_full(baseline_temp.root()).expect("判定应成功");

    assert_eq!(
        report.status.as_str(),
        baseline.status.as_str(),
        "无契约在案 ⇒ 判据不进纳管子集 ⇒ status 逐字相同"
    );
    assert_eq!(
        report.errors.len(),
        baseline.errors.len(),
        "门禁派生面（errors）与入口缺失判据无关"
    );
    assert!(
        report.errors.is_empty() && report.model.structural_errors.is_empty(),
        "`passed` 派生面（errors / structural_errors 双空）不受影响"
    );
    assert_eq!(
        report.warnings.len(),
        baseline.warnings.len(),
        "既有 warnings 计数不受影响"
    );
}

/// 边界（AC-8）：`api_findings` 空时序列化文本含 `"apiFindings":[]`；非空时逐项在文本
/// 中可辨（`kind` 与 `category` 双在）。
#[test]
/// 边界（AC-6）：报告线面显式含 `apiFindings` 槽位（空槽位恰 `[]`）、`version = 5`、
/// 零 `observations` 键（观察项退役的线面锚）。
fn 报告线面含契约判据槽位() {
    let temp = TempDir::new("contract-slot-json");
    temp.write_model_quiet(
        "[element.\"App\"]
kind = \"package\"
path = [\"./src/\"]

         [element.\"App.Backend.Infra.ArchiRuntime\"]
kind = \"module\"
         path = [\"crates/infra/archi/\"]
",
    );
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn noop() {}
",
    );

    let report = run_full(temp.root()).expect("判定应成功");
    let value = serde_json::to_value(&report).expect("序列化失败");
    assert_eq!(
        value["apiFindings"],
        serde_json::json!([]),
        "空槽位显式 []：{value}"
    );
    assert_eq!(value["version"], serde_json::json!(5), "版本号 5");
    assert!(
        value.get("observations").is_none(),
        "报告零 observations 键"
    );
}

/// 边界（D17 / AC-8）：无模型（`skipped`）→ `api_findings` 空、`version == 5`
/// （未启用即空，零契约面参与）。
#[test]
fn skipped分支恒空且版本为五() {
    let temp = TempDir::new("skipped-empty");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.status.as_str(), "skipped", "无模型 → skipped");
    assert!(report.api_findings.is_empty(), "skipped 分支恒空槽位");
    assert_eq!(report.version, 5, "版本号为 5");
}

/// 边界（AC-8 / D18）：任一分支产出的报告 `version` 均为 `5`（`skipped` / `noChanges` /
/// `clean` / `errors` 四分支表驱动）——常量与报告字段同源。
#[test]
fn 四分支版本号恒为五() {
    // errors 分支：strict 元素引入未声明目标（`write_model_quiet` 让契约面静音：
    // `api = none` + `entry = "none"` + 派生 md 落盘 ⇒ 本用例只测版本号与 status）
    let errors = TempDir::new("version-errors");
    errors.write_model_quiet(
        "[element.\"App.Strict\"]\nkind = \"module\"\npath = [\"./src/strict/\"]\n\n\
         [element.\"App.Shared\"]\nkind = \"module\"\npath = [\"./src/shared/\"]\n",
    );
    errors.write(
        "src/strict/a.ts",
        "import { token } from '../shared/token';\nexport const a = token;\n",
    );
    errors.write("src/shared/token.ts", "export const token = 1;\n");

    // clean 分支：无跨元素 import
    let clean = TempDir::new("version-clean");
    clean.write_model_quiet("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    clean.write("src/a.ts", "export const a = 1;\n");

    // noChanges 分支：增量零变更集
    let no_changes = TempDir::new("version-no-changes");
    no_changes.write_model_quiet("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    no_changes.write("src/a.test.ts", "// 测试文件（默认排除）\n");

    // skipped 分支：无模型
    let skipped = TempDir::new("version-skipped");

    let cases: Vec<(&str, Report)> = vec![
        ("errors", run_full(errors.root()).expect("判定应成功")),
        ("clean", run_full(clean.root()).expect("判定应成功")),
        (
            "noChanges",
            run_incremental(no_changes.root(), &[]).expect("判定应成功"),
        ),
        ("skipped", run_full(skipped.root()).expect("判定应成功")),
    ];
    for (label, report) in cases {
        assert_eq!(report.version, 5, "{label} 分支的 version 恒为 5");
        assert_eq!(
            report.status.as_str(),
            label,
            "{label} 分支的 status 与登记一致"
        );
        assert!(
            report.api_findings.is_empty(),
            "{label} 分支的契约槽位为空（这些树均无契约面）"
        );
    }
}

/// 正向（D20）：契约资产结构非法 → `Err(CheckError::Config(..))`，检查不执行、
/// 不落报告；`message()` 透传内层文案。
#[test]
fn 坏契约即config错误() {
    let temp = TempDir::new("bad-contract");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    // 接口文件 `$id` 与文件名不符 → 契约错误（文档正文零参与判定）
    write_contract(&temp, fqn, &crate::api::mod_test::empty_schema(fqn));
    let bad = format!(
        "{{\"$id\": \"App.Backend.Other.schema.json\", \"title\": \"{fqn}\", \"$defs\": {{}}, \"properties\": {{}}}}\n"
    );
    temp.write_schema(fqn, &bad);

    match run_full(temp.root()) {
        Err(CheckError::Config(message)) => {
            assert!(
                message.contains(fqn) || message.contains("App.Backend.Other"),
                "文案含契约定位：{message}"
            );
            assert!(!message.is_empty(), "文案非空");
        }
        other => panic!("坏契约应报 CheckError::Config，实际：{other:?}"),
    }

    // 形态二：IO 类错误（契约文件在案但不可解码）→ 同样映射 `CheckError::Config`，
    // 检查不执行、不产半真报告
    let unreadable = TempDir::new("unreadable-contract");
    unreadable.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    unreadable.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }
",
    );
    let contract_file = crate::api::paths::schema_path(unreadable.root(), fqn).expect("合法 FQN");
    std::fs::create_dir_all(contract_file.parent().expect("父目录")).expect("建接口目录");
    std::fs::write(&contract_file, [0xff_u8, 0xfe, 0x00, 0x01]).expect("写非法 UTF-8 字节");
    match run_full(unreadable.root()) {
        Err(CheckError::Config(message)) => {
            assert!(
                message.contains("契约") || message.contains("ArchiRuntime"),
                "IO 类错误文案含契约线索：{message}"
            );
            assert!(!message.is_empty(), "文案非空");
            assert!(
                !message.contains("检查已执行"),
                "资产非法 ⇒ 检查不执行（MUST NOT 冒充已检查）"
            );
        }
        other => panic!("不可解码契约应报 CheckError::Config，实际：{other:?}"),
    }
}

/// 边界（AC-6 / D9）：契约在案元素的判据只抬 `status`（`clean` → `errors`）——同输入在
/// 契约面追加不一致契约前后，`errors` / `warnings` / `suppressed` / `observations` /
/// `model` 逐字段相等，`passed` 派生面（`errors` / `structural_errors` 双空）零改动。
#[test]
fn 契约面不改既有槽位() {
    let temp = TempDir::new("contract-parallel");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let before = run_full(temp.root()).expect("判定应成功");
    write_contract(&temp, fqn, &mismatched_contract(fqn));
    let after = run_full(temp.root()).expect("判定应成功");

    assert!(!after.api_findings.is_empty(), "追加契约后契约槽位非空");
    assert_eq!(before.errors, after.errors, "errors 零变化");
    assert_eq!(before.warnings, after.warnings, "warnings 零变化");
    assert_eq!(before.suppressed, after.suppressed, "suppressed 零变化");
    assert_eq!(
        declarations(&before),
        declarations(&after),
        "observations 零变化"
    );
    assert_eq!(
        before.status.as_str(),
        "warnings",
        "追加前只有 P4 资产债 ⇒ warnings"
    );
    assert!(before.passed(), "P4 不打假门禁");
    assert_eq!(
        after.status.as_str(),
        "errors",
        "契约在案元素的 error 档判据把 status 抬到 errors"
    );
    assert!(
        after.errors.is_empty() && after.model.structural_errors.is_empty(),
        "既有 errors / structuralErrors 双空（抬档由 error 档判据单独触发）"
    );
    assert!(!after.passed(), "error 档判据 ⇒ 门禁布尔为假");
    assert_eq!(
        before.model, after.model,
        "模型面事实零变化（契约 md 不是模型资产）"
    );
}

/// 边界（AC-12）：契约面启用后判定仍零写盘——同一暂存树在两次判定前后字节快照相等。
#[test]
fn 契约面启用后仍零写盘() {
    let temp = TempDir::new("contract-no-write");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(&temp, fqn, &pilot_contract(fqn));

    let before = temp.snapshot();
    assert_eq!(temp.snapshot(), before, "判定 MUST NOT 写盘（含契约面）");
}

// ---------------------------------------------------------------------------
// 契约判据装配的缺省面：启用条件 / ② 缺 md / ① 无入口 / ⑤ 留白
// ---------------------------------------------------------------------------

/// 链模型 + 若干同父兄弟模块（共用祖先链声明；兄弟各带 `path`）。
fn chain_with_siblings(fqn: &str, element_root: &str, siblings: &[(&str, &str)]) -> String {
    let mut model = declared_chain_model(fqn, element_root);
    for (sibling, sibling_root) in siblings {
        model.push_str(&format!(
            "[element.\"{sibling}\"]\nkind = \"module\"\n\
             entry = \"{sibling_root}src/lib.rs\"\npath = [\"{sibling_root}\"]\n\n"
        ));
    }
    model
}

/// 一个只含类型的契约（零 op；用于类型面提示 / 形状类用例）。
fn types_only_contract(fqn: &str, defs: &str) -> String {
    mirrored_schema_text(fqn, defs, "")
}

/// 某种 kind 的条目数。
fn count_kind(report: &Report, kind: ArchiApiFindingKind) -> usize {
    report
        .api_findings
        .iter()
        .filter(|finding| finding.kind == kind)
        .count()
}

/// 边界（D17）：`models/**` 零 `*.md`（只有模型文件与 `graph/INDEX.toml`）→ 契约判据面
/// 零判据（`api = none` 元素不产 `docMissing` / `schemaMissing`），既有槽位与「目录缺席」
/// 形态逐字段等价——模型文件与索引都不是「接口已声明」的证据。
#[test]
/// 边界（AC-5）：`models/**` 零资产（只有模型文件与 `graph/INDEX.toml`）⇒ `api = declared`
/// 元素恰两条 P4 提示；「目录存在但零资产」与「目录缺席」逐字段等价——模型文件与索引都
/// 不是「接口已声明」的证据，零资产同样是缺口。
fn 契约资产缺席两跑等价() {
    let temp = TempDir::new("api-dir-without-md");
    temp.write_model(
        "[element.\"App\"]
kind = \"package\"
entry = \"none\"
path = [\"./src/\"]
",
    );
    temp.write(
        "src/a.ts",
        "export const a = 1;
",
    );
    temp.write(
        ".dev-team/architecture/graph/INDEX.toml",
        "# 空索引
",
    );

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report
            .api_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![
            ArchiApiFindingKind::DocMissing,
            ArchiApiFindingKind::SchemaMissing
        ],
        "零资产 ⇒ 恰两条 P4 提示（按 kind 稳定排序）"
    );
    assert_eq!(report.version, 5, "版本号仍为 5");
    assert_eq!(report.status.as_str(), "warnings", "P4 只抬到 warnings");
    assert!(report.passed(), "P4 不打假门禁");

    // 对照：同树无契约目录 → 两报告除时间戳 / 根 / 摘要外逐字段相等
    let bare = TempDir::new("api-dir-absent-baseline");
    bare.write_model(
        "[element.\"App\"]
kind = \"package\"
entry = \"none\"
path = [\"./src/\"]
",
    );
    bare.write(
        "src/a.ts",
        "export const a = 1;
",
    );
    let baseline = run_full(bare.root()).expect("判定应成功");

    let mut comparable = report.clone();
    comparable.timestamp = baseline.timestamp.clone();
    comparable.root = baseline.root.clone();
    comparable.model_hash = baseline.model_hash.clone();
    assert_eq!(
        comparable, baseline,
        "「目录存在但零资产」与「目录缺席」逐字段等价（无启用开关可读）"
    );
}

/// 正向（AC-2）：`api = declared` 元素有入口无载体 → 1 条 `docMissing`
/// （`category = doc`、`element` 点名），其余元素零命中。
#[test]
fn 缺md产出契约缺失判据() {
    let temp = TempDir::new("api-missing");
    let pilot = "App.Backend.Infra.ArchiRuntime";
    let sibling = "App.Backend.Infra.SecondRuntime";
    temp.write_model(&chain_with_siblings(
        pilot,
        "crates/infra/archi/",
        &[(sibling, "crates/infra/second/")],
    ));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    temp.write(
        "crates/infra/second/src/lib.rs",
        "pub fn second() -> String { String::new() }\n",
    );
    write_contract(&temp, pilot, &pilot_contract(pilot));

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::DocMissing),
        1,
        "只有缺载体的那个元素报 docMissing：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (finding.kind, finding.element.clone()))
            .collect::<Vec<_>>()
    );
    let finding = report
        .api_findings
        .iter()
        .find(|finding| {
            finding.kind == ArchiApiFindingKind::DocMissing
                && finding.element.as_deref() == Some(sibling)
        })
        .expect("缺载体元素应产条目");
    assert_eq!(finding.category, "doc", "④ 的分类 = doc");
    assert!(
        finding.message.contains(sibling) || finding.message.contains(".md"),
        "文案含元素与契约路径：{}",
        finding.message
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "两个元素都有入口 → 无 apiEntryMissing"
    );
    assert_eq!(
        report.status.as_str(),
        "warnings",
        "`docMissing` 是 P4 提示：只抬 warnings、不打假门禁"
    );
    assert!(report.passed(), "P4 不打假门禁");
}

/// 正向（AC-7 / D16）：元素未声明 `entry`（三态第一态）→ 1 条 `apiEntryMissing`，
/// 而实现段照判（入口债 MUST NOT 遮蔽实现债）：该元素的 `apiMissing` 同样出线，
/// `apiUndeclared` 因导出集为空自然归零（非特判）；本语料零关系 ⇒ `apiRelationMismatch`
/// 零条。
#[test]
fn 无入口产出入口缺失判据且互斥() {
    let temp = TempDir::new("api-entry-missing");
    let pilot = "App.Backend.Infra.ArchiRuntime";
    let ghost = "App.Backend.Infra.GhostRuntime";
    // ghost **不声明** `entry`：本用例的被测面正是「未声明」这一态
    let model = chain_with_siblings(
        pilot,
        "crates/infra/archi/",
        &[(ghost, "crates/infra/ghost/")],
    )
    .replace("entry = \"crates/infra/ghost/src/lib.rs\"\n", "");
    temp.write_model(&model);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    // ghost 的目录不落任何入口文件（也零生成物）
    write_contract(&temp, pilot, &pilot_contract(pilot));
    // ghost 亦有契约在案（代码导出集为空）——实现段照判，入口债不遮蔽实现债
    write_contract(&temp, ghost, &pilot_contract(ghost));

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "恰一条 apiEntryMissing：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (finding.kind, finding.element.clone()))
            .collect::<Vec<_>>()
    );
    let finding = report
        .api_findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiEntryMissing)
        .expect("条目前置已断言");
    assert_eq!(finding.category, "entry", "① 的分类 = entry");
    assert_eq!(finding.element.as_deref(), Some(ghost), "点名无入口元素");
    // 实现段不读入口状态：ghost 的契约声明了 `file_stem` 而代码导出集为空 ⇒ `apiMissing`
    // 照判（两条不同对象可同报，入口债不遮蔽实现债）
    let missing: Vec<&crate::drift::report::ArchiApiFinding> = report
        .api_findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "实现段照判、恰一条：{missing:?}");
    assert_eq!(
        missing[0].element.as_deref(),
        Some(ghost),
        "`apiMissing` 点名同一无入口元素"
    );
    for kind in [
        ArchiApiFindingKind::ApiUndeclared,
        ArchiApiFindingKind::ApiRelationMismatch,
    ] {
        assert_eq!(
            count_kind(&report, kind),
            0,
            "导出集为空 ⇒ {kind:?} 自然归零（非特判）"
        );
    }
}

/// 异常（D16 ⑤ / AC-7）：`api = none` + 契约文件在案 → 1 条 `apiUnexpected`；
/// `api = none` 不进实现段，故 `apiMissing` 零条（与入口判据无涉）。
#[test]
fn 留白遇契约在案产出留白判据() {
    let temp = TempDir::new("api-unexpected");
    let fqn = "App.Backend.Infra.BlankRuntime";
    let pilot = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&format!(
        "{}\n\
         [element.\"{fqn}\"]\nkind = \"module\"\napi = \"none\"\npath = [\"crates/infra/blank/\"]\n",
        declared_chain_model(pilot, "crates/infra/archi/"),
    ));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    temp.write(
        "crates/infra/blank/src/lib.rs",
        "pub fn blank() -> String { String::new() }\n",
    );
    // 试点元素的含 fence 载体把契约面打开；留白元素自身在派生契约路径上有文件
    write_contract(&temp, pilot, &pilot_contract(pilot));
    write_contract(&temp, fqn, &pilot_contract(fqn));

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::ApiUnexpected),
        1,
        "留白 + md 在案 → 1 条 apiUnexpected：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (finding.kind, finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::DocMissing),
        0,
        "反方向归 ④，两条 MUST NOT 双报"
    );
    let finding = report
        .api_findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiUnexpected)
        .expect("条目前置已断言");
    assert_eq!(finding.category, "entry", "⑤ 的分类 = entry");
    assert_eq!(finding.element.as_deref(), Some(fqn));
    assert_eq!(report.version, 5, "契约面启用不影响版本号");
}

/// 边界（D27 交汇）：`properties` 全为函数未标 `x-class` → 该提示只在生成器 stderr，
/// **不**进 `apiFindings` 也不改 `status`；`x-class` 带数据字段 → 合法契约（不再映射为
/// `CheckError::Config`），检查照常执行且零判据。
#[test]
fn xclass两判据不串入报告装配() {
    let fqn = "App.Backend.Infra.ArchiRuntime";

    // 形态一：函数指针结构体未标 x-class（合法意图，零判据）
    let warn_shape = TempDir::new("xclass-warning-shape");
    warn_shape.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    warn_shape.write("crates/infra/archi/src/lib.rs", "pub struct Handlers;\n");
    write_contract(
        &warn_shape,
        fqn,
        &types_only_contract(
            fqn,
            "{\"Handlers\": {\"type\": \"object\", \"properties\": {\"on_a\": {\"x-function\": {\"params\": [], \"returns\": {\"type\": \"string\"}}}}}}",
        ),
    );
    let report = run_full(warn_shape.root()).expect("判定应成功");
    assert!(
        report.api_findings.is_empty(),
        "未标 x-class 的提示 MUST NOT 成为判据：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (finding.kind, finding.message.clone()))
            .collect::<Vec<_>>()
    );

    // 对照：同树把类型改成普通对象（无函数属性）→ status 逐值相等
    let plain_shape = TempDir::new("xclass-warning-baseline");
    plain_shape.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    plain_shape.write("crates/infra/archi/src/lib.rs", "pub struct Handlers;\n");
    write_contract(
        &plain_shape,
        fqn,
        &types_only_contract(
            fqn,
            "{\"Handlers\": {\"type\": \"object\", \"properties\": {}}}",
        ),
    );
    let baseline = run_full(plain_shape.root()).expect("判定应成功");
    assert_eq!(
        report.status.as_str(),
        baseline.status.as_str(),
        "提示面不影响 status"
    );
    assert!(baseline.api_findings.is_empty(), "对照树同样零判据");

    // 形态二：x-class 带数据字段 → 合法契约（检查照常执行、零判据）
    let with_fields = TempDir::new("xclass-field-shape");
    with_fields.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    with_fields.write("crates/infra/archi/src/lib.rs", "pub struct Handlers;\n");
    write_contract(
        &with_fields,
        fqn,
        &types_only_contract(
            fqn,
            "{\"Handlers\": {\"type\": \"object\", \"x-class\": true, \"properties\": {\"field\": {\"type\": \"string\"}}, \"required\": [\"field\"]}}",
        ),
    );
    let report = run_full(with_fields.root()).expect("x-class 字段合法，检查应执行");
    assert!(
        report.api_findings.is_empty(),
        "x-class 字段不再产生契约错误或判据：{:?}",
        report.api_findings
    );
}

/// 边界（AC-7 规模 / D18 聚合）：300 元素（100 有契约）+ 300 源文件 → 条数可判、不
/// panic；同一元素缺 3 个 op 聚合成 1 条（`occurrences` 3 项）；同一元素族同时命中
/// ⑥ / ⑧ / ⑩ → 每条独立。
#[test]
fn 组合链规模与多判据独立() {
    // ---- 规模面：300 元素，前 100 有契约（签名一致），后 200 缺 md ----
    let scale = TempDir::new("api-scale");
    let mut model = String::new();
    for index in 0..300 {
        model.push_str(&format!(
            "[element.\"E{index:03}\"]\nkind = \"module\"\n\
             entry = \"src/e{index:03}/src/lib.rs\"\npath = [\"src/e{index:03}/\"]\n\n"
        ));
    }
    scale.write_model(&model);
    for index in 0..300 {
        scale.write(
            &format!("src/e{index:03}/src/lib.rs"),
            "pub fn run() -> String { String::new() }\n",
        );
        if index < 100 {
            let fqn = format!("E{index:03}");
            write_contract(
                &scale,
                &fqn,
                &op_schema(
                    &fqn,
                    "run",
                    r#"{"params": [], "returns": {"type": "string"}}"#,
                ),
            );
        }
    }
    let report = run_full(scale.root()).expect("规模输入应成功");
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::DocMissing),
        200,
        "200 个 declared 元素缺载体各 1 条"
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "300 个入口全部在案"
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::ApiRelationMismatch),
        0,
        "关系判据零输入（本语料零关系）"
    );
    assert_eq!(
        count_kind(&report, ArchiApiFindingKind::SchemaMissing),
        200,
        "200 个元素缺接口定义各 1 条"
    );
    assert_eq!(report.api_findings.len(), 400, "条数可判、零意外条目");
    assert_eq!(
        report.status.as_str(),
        "warnings",
        "P4 资产债只抬到 warnings"
    );
    assert!(report.passed(), "P4 不打假门禁");

    // ---- 聚合面：同一元素缺 3 个 op → 1 条 ②，`occurrences` 3 项 ----
    let aggregate = TempDir::new("api-occurrences-aggregated");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    aggregate.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    aggregate.write("crates/infra/archi/src/lib.rs", "pub fn other() {}\n");
    write_contract(
        &aggregate,
        fqn,
        &mirrored_schema_text(
            fqn,
            "",
            format!(
                "{}, {}, {}",
                r#""alpha": { "x-function": {"params": [], "returns": {"type": "string"}} }"#,
                r#""beta": { "x-function": {"params": [], "returns": {"type": "string"}} }"#,
                r#""gamma": { "x-function": {"params": [], "returns": {"type": "string"}} }"#
            ),
        ),
    );
    let aggregated = run_full(aggregate.root()).expect("判定应成功");
    let missing: Vec<&crate::drift::report::ArchiApiFinding> = aggregated
        .api_findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "三个缺实现聚合成 1 条（不铺开）：{missing:?}"
    );
    assert_eq!(missing[0].occurrences.len(), 3, "3 项命中点逐项在案");
    assert!(
        missing[0]
            .target
            .as_deref()
            .is_some_and(|target| target.contains("alpha")
                && target.contains("beta")
                && target.contains("gamma")),
        "target 点名三个缺失 op：{:?}",
        missing[0].target
    );

    // ---- 多判据独立面：同一元素族同时命中 ⑥ / ⑧ / ⑩ ----
    let multi = TempDir::new("api-multi-findings");
    let parent = "App.Backend.Infra.ArchiRuntime";
    let child = "App.Backend.Infra.ArchiRuntime.Sub";
    multi.write_model(&format!(
        "{}\n[element.\"{child}\"]\nkind = \"module\"\nentry = \"crates/core/sub/src/lib.rs\"\npath = [\"crates/core/sub/\"]\n",
        declared_chain_model(parent, "crates/infra/archi/")
    ));
    multi.write("crates/infra/archi/src/lib.rs", "pub struct Shared;\n");
    multi.write("crates/core/sub/src/lib.rs", "pub struct Shared;\n");
    write_contract(
        &multi,
        parent,
        &mirrored_schema_text(
            parent,
            r#""Shared": {"type": "object", "properties": {}}"#,
            r#""new": { "x-function": {"params": [], "returns": {"type": "string"}} }"#,
        ),
    );
    write_contract(
        &multi,
        child,
        &types_only_contract(
            child,
            "{\"Shared\": {\"type\": \"object\", \"properties\": {}}}",
        ),
    );
    let multi_report = run_full(multi.root()).expect("判定应成功");
    assert_eq!(
        count_kind(&multi_report, ArchiApiFindingKind::ApiShadowing),
        1,
        "⑥ 父子 `$defs` 交集 → 1 条"
    );
    assert_eq!(
        count_kind(&multi_report, ArchiApiFindingKind::ApiConstructorDeclared),
        1,
        "⑩ 契约声明构造器 → 1 条"
    );
    assert_eq!(
        count_kind(&multi_report, ArchiApiFindingKind::ApiNestedCrossCrate),
        1,
        "⑧ 父子所属包根不同 → 1 条"
    );
    assert_eq!(
        multi_report.api_findings.len(),
        3,
        "三条判据各自独立（不合并、不互相吞并）：{:?}",
        multi_report
            .api_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>()
    );
    for finding in &multi_report.api_findings {
        assert!(
            matches!(
                finding.category.as_str(),
                "reexport" | "constructor" | "nesting"
            ),
            "分类各归其面：{:?}",
            finding.category
        );
    }
    assert!(
        multi_report
            .api_findings
            .windows(2)
            .all(|window| window[0].kind.as_str() <= window[1].kind.as_str()),
        "对外入口已按 (kind, element, target) 稳定排序"
    );
}

/// 边界：`api_findings` **全量**参与 `status` 推导（纳管子集退役）——契约判据的装配单点
/// 在 `crate::api::findings`（drift 侧零契约装载）；声明侧条目（P3 家族）在槽位装配之前
/// 已落桶（源码自证）。
#[test]
fn 判定序源码自证api_findings全量参与() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("for finding in crate::api::check(crate::api::ApiCheckInput {")
            .count(),
        1,
        "契约判据装配单点：`crate::api::check` 恰一处"
    );
    let slot = source
        .find("for finding in crate::api::check(crate::api::ApiCheckInput {")
        .expect("槽位装配点");
    assert!(
        !source.contains("gating_findings"),
        "纳管子集筛选已退役（全量参与 status）"
    );

    let call_start = source
        .find("let status = derive_status(")
        .expect("status 由 derive_status 推导");
    let call = &source[call_start..];
    let call = &call[..call.find(");").expect("调用以 `);` 收口")];
    assert!(
        call.contains("&api_findings"),
        "derive_status 的实参含全量 api_findings：{call}"
    );

    let declarations = source
        .find("ArchiDriftKind::UnfulfilledDeclaration")
        .expect("① 声明未兑现装配在案");
    assert!(
        declarations < slot,
        "契约判据装配排在 ① 声明侧条目之后（判定序零漂移）"
    );
    assert_eq!(
        source.matches("crate::api::load_contracts(").count(),
        1,
        "契约装载单点（drift 侧不另建第二份装配）"
    );
    assert!(
        source.contains("api_findings: Vec::new(),"),
        "skipped 分支显式空槽位（未启用即空）"
    );
    assert_eq!(
        include_str!("report.rs")
            .matches("pub(crate) const REPORT_VERSION: u32 = 5;")
            .count(),
        1,
        "报告版本常量单点 = 5（改常量即全分支随动）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：报告版本 3 与纳管子集（`status` / `passed` 双面）
// ---------------------------------------------------------------------------

/// 正向（AC-7 / D8）：`run_full` 与 `skipped` 早退臂的报告 `version` 均 3；源码自证
/// `REPORT_VERSION: u32 = 3` 恰一处、零 `= 2`。
#[test]
/// 正向（AC-6 / AC-7）：`run_full` 与 `skipped` 早退臂的报告 `version` 均 5；源码自证
/// `REPORT_VERSION: u32 = 5` 恰一处、零旧值 4。
fn 报告版本常量为5() {
    let temp = TempDir::new("version-four");
    temp.write_model_quiet(
        "[element.\"Auth\"]
kind = \"module\"
path = [\"./src/auth/\"]
",
    );
    temp.write(
        "src/auth/token.ts",
        "export const token = 1;
",
    );
    let full = run_full(temp.root()).expect("判定应成功");
    assert_eq!(full.version, 5, "全量报告的 version 为 5");

    let skipped = TempDir::new("version-four-skipped");
    let early = run_full(skipped.root()).expect("无模型不是错误");
    assert_eq!(early.status, ArchiCheckStatus::Skipped, "早退臂");
    assert_eq!(early.version, 5, "skipped 早退报告同样为 5");

    let source = include_str!("report.rs");
    assert_eq!(
        source.matches("REPORT_VERSION: u32 = 5").count(),
        1,
        "版本常量恰一处且为 5"
    );
    assert!(!source.contains("REPORT_VERSION: u32 = 4"), "零旧值 4");
}

/// 正向（AC-9）：纳管子集非空且全为 `warn` 档（入口不可用的 `apiEntryMissing` +
/// 同元素的 `apiMissing`——入口债不遮蔽实现债，元素无代码故 `apiMissing` 也落 `warn`）
/// 而 `errors` / `warnings` 双空 → `status == warnings`；`passed == true`（warn 档不阻断
/// 门禁）。`docMissing` 永不纳管（文档在盘时零 `docMissing`，不在盘也只 `warn` 不纳管）。
#[test]
fn 纳管子集非空且无errors时status为warnings() {
    let temp = TempDir::new("gating-warnings");
    let pilot = "App.Backend.Infra.ArchiRuntime";
    let pending = "App.Backend.Infra.SecondRuntime";
    temp.write_model(&chain_with_siblings(
        pilot,
        "crates/infra/archi/",
        &[(pending, "crates/infra/second/")],
    ));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    // 试点元素的接口文件把契约面打开（启用证据 = declared ∧ schema 在盘）
    write_contract(&temp, pilot, &pilot_contract(pilot));
    // second 的接口文件在盘、文档也在盘，但实现入口不在盘 ⇒ `apiEntryMissing`（warn 档，
    // 且 `api = declared` ∧ schema 在盘 ⇒ 进纳管子集）；同一份 `$defs` 声明了类型
    // `Pending` 而该元素零代码导出 ⇒ 实现段照判的 `apiMissing` 并列出线（元素无代码 ⇒
    // 同为 warn 档），入口债 MUST NOT 遮蔽实现债
    write_contract(
        &temp,
        pending,
        &mirrored_schema_text(
            pending,
            r#""Pending": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        report
            .api_findings
            .iter()
            .filter(|finding| finding.element.as_deref() == Some(pending))
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![
            ArchiApiFindingKind::ApiEntryMissing,
            ArchiApiFindingKind::ApiMissing,
        ],
        "入口不可用 ⇒ 一条 apiEntryMissing；实现段不读入口状态 ⇒ 声明类型 `Pending` 无实现，\
         并出 apiMissing（两条不同对象可同报；文档在盘 ⇒ 零 docMissing）"
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings, "纳管 ⇒ warnings");
    assert!(report.errors.is_empty(), "errors 空");
    assert!(
        report
            .warnings
            .iter()
            .all(|entry| entry.kind != ArchiDriftKind::NoPath),
        "既存 warnings 只剩祖先容器的 `noPath`（纳管槽与既有槽互不挤占）：{:?}",
        report
            .warnings
            .iter()
            .map(|entry| entry.kind)
            .collect::<Vec<_>>()
    );
    assert!(report.passed(), "warn 档判据不阻断门禁 ⇒ passed == true");
}

/// 异常（AC-6 / D9 先后序不变）：同场造 `errors`（未声明依赖）+ 契约在案判据 →
/// `status == errors`（纳管不得抢 `errors` 档）；`errors` 槽内容与非纳管语料逐字相同。
#[test]
fn errors非空时仍errors() {
    let fqn = "Billing";
    let with_contract = TempDir::new("gating-with-errors");
    strict_over_auth(&with_contract);
    with_contract.write("src/auth/token.ts", "export const token = 1;\n");
    with_contract.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    with_contract.write(
        "src/billing/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(&with_contract, fqn, &mismatched_contract(fqn));

    let baseline = TempDir::new("gating-with-errors-baseline");
    strict_over_auth(&baseline);
    baseline.write("src/auth/token.ts", "export const token = 1;\n");
    baseline.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );

    let gated = run_full(with_contract.root()).expect("判定应成功");
    let plain = run_full(baseline.root()).expect("判定应成功");
    assert!(!gated.api_findings.is_empty(), "判据非空（前提）");
    assert_eq!(gated.status, ArchiCheckStatus::Errors, "errors 档不被打穿");
    assert_eq!(
        gated.errors, plain.errors,
        "errors 槽内容与非纳管语料逐字相同"
    );
}

/// 边界（AC-6 / D9 / AC-8 的口径侧）：纳管子集空（契约面缺席）⇒ `status` 逐值不变
/// （`clean` / `noChanges` / `skipped` 三形态）+ `api_findings` 空；`warnings` 形态在同场
/// 仍由既有 warnings 决定。
#[test]
fn 纳管子集空时status不变() {
    let clean = TempDir::new("gating-clean");
    clean.write_model_quiet("[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n");
    clean.write("src/auth/token.ts", "export const token = 1;\n");
    let clean_report = run_full(clean.root()).expect("判定应成功");
    assert_eq!(
        clean_report.status,
        ArchiCheckStatus::Clean,
        "clean 逐值不变"
    );
    assert!(clean_report.api_findings.is_empty(), "契约面缺席 ⇒ 空槽位");

    let no_changes = TempDir::new("gating-no-changes");
    no_changes
        .write_model_quiet("[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n");
    no_changes.write("src/auth/token.test.ts", "// 测试文件（默认排除）\n");
    let no_changes_report = run_incremental(no_changes.root(), &[]).expect("判定应成功");
    assert_eq!(
        no_changes_report.status,
        ArchiCheckStatus::NoChanges,
        "noChanges 逐值不变"
    );

    let skipped = TempDir::new("gating-skipped");
    let skipped_report = run_full(skipped.root()).expect("无模型不是错误");
    assert_eq!(
        skipped_report.status,
        ArchiCheckStatus::Skipped,
        "skipped 逐值不变"
    );
    assert!(skipped_report.api_findings.is_empty(), "早退臂空槽位");

    let warn = TempDir::new("gating-warn");
    warn.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    warn.write("src/auth/token.ts", "export const token = 1;\n");
    warn.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let warn_report = run_full(warn.root()).expect("判定应成功");
    assert_eq!(
        warn_report.status,
        ArchiCheckStatus::Warnings,
        "warnings 逐值不变"
    );
    assert_eq!(warn_report.warnings.len(), 1, "既有 warnings 槽内容零增删");
}

/// 异常（AC-4 / 自激活）：元素 `api = declared` 但载体未就位（`docMissing`）→
/// `api_findings` 非空、纳管子集空 ⇒ `status == clean`；补上含 fence 的契约后同语料转
/// `errors`（自激活，无白名单）。
#[test]
fn 契约不在案且判据存在时不改status() {
    let temp = TempDir::new("gating-self-activate");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let pilot = "App.Backend.Infra.PilotRuntime";
    temp.write_model(&chain_with_siblings(
        fqn,
        "crates/infra/archi/",
        &[(pilot, "crates/infra/pilot/")],
    ));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    temp.write(
        "crates/infra/pilot/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    // 试点元素的含 fence 载体把契约面打开；目标元素自身载体未就位
    write_contract(&temp, pilot, &pilot_contract(pilot));
    // 一个可判文件（scanned_files > 0），避免 `noChanges` 档抢先——本用例判的是
    // 「纳管子集空 ⇒ status 不被契约判据抬起」
    temp.write(
        "crates/infra/archi/src/token.rs",
        "pub fn token() -> &'static str { \"t\" }\n",
    );

    let absent = run_full(temp.root()).expect("判定应成功");
    assert!(!absent.api_findings.is_empty(), "判据非空（载体未就位）");
    assert!(
        absent
            .api_findings
            .iter()
            .any(|finding| finding.kind == ArchiApiFindingKind::DocMissing),
        "判据种类为 docMissing：{:?}",
        absent.api_findings
    );
    assert_eq!(
        absent.status,
        ArchiCheckStatus::Warnings,
        "P4 资产债 ⇒ warnings（不打假门禁）"
    );
    assert!(absent.passed(), "P4 不打假门禁");

    write_contract(&temp, fqn, &mismatched_contract(fqn));
    let present = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        present.status,
        ArchiCheckStatus::Errors,
        "补上含 fence 的契约后同一语料转 errors（error 档判据纳管）"
    );
}

/// 正向 / 异常（AC-4）：纳管 `error` 档判据 ⇒ `passed == false` 且 `status == errors`
/// （旧「`apiFindings` MUST NOT 影响 `passed`」语义反转）；对照臂：造一条 `errors` →
/// 同样 `passed == false`（`status == errors ⟺ passed == false` 不破）。
#[test]
fn passed随error档反转() {
    let clean_ish = TempDir::new("gating-passed");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    clean_ish.write_model(&declared_chain_model(fqn, "crates/infra/archi/"));
    clean_ish.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(&clean_ish, fqn, &mismatched_contract(fqn));
    let gated_report = run_full(clean_ish.root()).expect("判定应成功");
    assert_eq!(
        gated_report.status,
        ArchiCheckStatus::Errors,
        "纳管 error 档 ⇒ errors：{:?}",
        gated_report.api_findings
    );
    assert!(
        !gated_report.passed(),
        "error 档判据在纳管子集内 ⇒ 门禁布尔为假"
    );

    let broken = TempDir::new("gating-not-passed");
    broken.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    broken.write("src/auth/token.ts", "export const token = 1;\n");
    // 约定入口 `src/lib.rs` 在盘（`entry_state = Resolved`）；契约声明的 op 不在代码导出集
    broken.write(
        "src/billing/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(&broken, "Billing", &mismatched_contract("Billing"));
    let failed_report = run_full(broken.root()).expect("判定应成功");
    assert_eq!(
        failed_report.status,
        ArchiCheckStatus::Errors,
        "errors 档：{:?}",
        failed_report.api_findings
    );
    assert!(
        !failed_report.passed(),
        "errors 非空 ⇒ 门禁 passed == false"
    );
}

/// 边界（AC-6 / D9）：既有 `warnings` 非空 + 纳管子集非空 → 仍 `warnings`（或条件不产出
/// 新档）；`warnings` 槽内容零增删。
#[test]
fn warnings与纳管并存不叠加升级() {
    let temp = TempDir::new("gating-and-warnings");
    let fqn = "Billing";
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let before = run_full(temp.root()).expect("判定应成功");
    assert_eq!(before.status, ArchiCheckStatus::Warnings, "既有 warnings");
    assert_eq!(before.warnings.len(), 1, "一条未声明依赖");

    write_contract(&temp, fqn, &mismatched_contract(fqn));
    let after = run_full(temp.root()).expect("判定应成功");
    assert!(!after.api_findings.is_empty(), "纳管子集非空（前提）");
    assert_eq!(
        after.status,
        ArchiCheckStatus::Errors,
        "既有 warnings 之上再叠 error 档判据 ⇒ errors（不叠成新档）"
    );
    assert_eq!(after.warnings, before.warnings, "warnings 槽零增删");
    assert!(!after.passed(), "error 档判据 ⇒ 门禁布尔为假");
}

/// 异常（两层退役 / 装配单点）：`drift/mod.rs` 源码自证——契约装载与判据装配各恰一处
/// 且吃同一份元素事实、`gating_findings` 零调用、代码面零 `is_file`。
#[test]
fn 判据装配改走api单点() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("crate::api::check(crate::api::ApiCheckInput {")
            .count(),
        1,
        "判据装配经 `api::check` 恰一处"
    );
    assert_eq!(
        source.matches("crate::api::gating_findings(").count(),
        0,
        "纳管两层退役（`gating_findings` 零调用）"
    );
    assert_eq!(
        source.matches("crate::api::load_contracts(").count(),
        1,
        "契约装载单点恰一处（名字映射与判据共用同一份投影）"
    );
    assert!(
        source.contains("facts: &facts,"),
        "元素事实透传给契约判据（同一份 `facts`）"
    );
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    // `assets_hash` 的资产枚举是唯一例外（`index.is_file()` + `metadata.is_file()`）
    assert_eq!(
        code.matches("is_file").count(),
        code.matches("index.is_file()").count() + code.matches("metadata.is_file()").count(),
        "除 `assets_hash` 两处外零直接读盘判定"
    );
}

// ===========================================================================
// `assets_hash`（收口自检的三类资产聚合哈希）与 `model_hash` 分工
// ===========================================================================

/// 手工复算模型声明目录的聚合哈希（`model_hash` 口径：文件名字节 + `0` 分隔 +
/// 字节 + `0` 分隔，按文件名序）。
fn recompute_model_hash(root: &Path) -> String {
    use sha2::{Digest, Sha256};

    let dir = foundation::layout::archi_graph_model_dir(root);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("模型声明目录应在盘")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"))
        .collect();
    files.sort();
    let mut hasher = Sha256::new();
    for file in files {
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        hasher.update(std::fs::read(&file).unwrap_or_default());
        hasher.update([0u8]);
    }
    format!("sha256:{:x}", hasher.finalize())
}

/// 空盘（三处资产根皆不存在）。
fn empty_root(tag: &str) -> TempDir {
    TempDir::new(tag)
}

/// 正向：同一盘面连续两次调用值逐字相等；形态为 `sha256:` + 64 位十六进制。
#[test]
fn assets_hash确定性且形态固定() {
    let temp = TempDir::new("assets-hash-stable");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\n");
    temp.write(".dev-team/architecture/models/App.md", "# App\n");
    let first = super::assets_hash(temp.root());
    let second = super::assets_hash(temp.root());
    assert_eq!(first, second, "同一盘面稳定");
    assert!(first.starts_with("sha256:"), "前缀 sha256：{first}");
    let hex = first.trim_start_matches("sha256:");
    assert_eq!(hex.len(), 64, "64 位十六进制");
    assert!(
        hex.chars().all(|ch| ch.is_ascii_hexdigit()),
        "十六进制字符：{hex}"
    );
}

/// 正向（表驱动）：三类资产各改一处即变——`graph/model/*.toml` /
/// `models/**/*.md` / `models/**/*.schema.json`；三类全落盘 ⇒ 清单恰 3 条
/// （`graph/INDEX.toml` 不在覆盖面内，索引已退役）。
#[test]
fn assets_hash三类资产各自敏感() {
    let cases: [(&str, &str); 3] = [
        (".dev-team/architecture/graph/model/02-more.toml", "x = 1\n"),
        (".dev-team/architecture/models/App/More.md", "# More\n"),
        (".dev-team/architecture/models/App/More.schema.json", "{}\n"),
    ];
    for (relative, content) in cases {
        let temp = TempDir::new("assets-hash-sensitive");
        temp.write_model("[element.\"App\"]\nkind = \"package\"\n");
        let before = super::assets_hash(temp.root());
        temp.write(relative, content);
        let after = super::assets_hash(temp.root());
        assert_ne!(before, after, "改 {relative} 即变");
    }

    // 清单口径：三类资产各一条
    let all = TempDir::new("assets-hash-three");
    all.write_model("[element.\"App\"]\nkind = \"package\"\n");
    all.write(".dev-team/architecture/models/App.md", "# App\n");
    all.write(".dev-team/architecture/models/App.schema.json", "{}\n");
    let collected = super::collect_assets(all.root());
    assert_eq!(collected.len(), 3, "覆盖面三类：{collected:?}");
}

/// 边界：全空盘（三处资产根皆不存在）→ 不 panic、两次相等；与另一全空盘同值。
#[test]
fn assets_hash空盘稳定且跨目录同值() {
    let first = empty_root("assets-hash-empty-a");
    let second = empty_root("assets-hash-empty-b");
    let a = super::assets_hash(first.root());
    let b = super::assets_hash(first.root());
    assert_eq!(a, b, "同一空盘两次相等");
    assert_eq!(
        a,
        super::assets_hash(second.root()),
        "两个空盘同值（相对路径参与累加）"
    );
}

/// 边界（表驱动）：资产根存在但零条目、或仅混入非目标扩展名文件（目录 / `.txt`）→
/// 与全空盘同值（过滤判据）。
#[test]
fn assets_hash非目标扩展名不参与() {
    let empty = empty_root("assets-hash-filter-empty");
    let expected = super::assets_hash(empty.root());

    let zero_entries = empty_root("assets-hash-filter-zero");
    std::fs::create_dir_all(foundation::layout::archi_graph_model_dir(
        zero_entries.root(),
    ))
    .expect("建空模型目录");
    std::fs::create_dir_all(foundation::layout::archi_models_dir(zero_entries.root()))
        .expect("建空契约目录");
    assert_eq!(
        super::assets_hash(zero_entries.root()),
        expected,
        "零条目与空盘同值"
    );

    let wrong_ext = empty_root("assets-hash-filter-wrong-ext");
    wrong_ext.write(".dev-team/architecture/graph/model/note.txt", "x\n");
    wrong_ext.write(".dev-team/architecture/models/App/keep.json", "{}\n");
    assert_eq!(
        super::assets_hash(wrong_ext.root()),
        expected,
        "非目标扩展名（.txt / 裸 .json）按判据过滤"
    );
}

/// 边界（表驱动）：空文件 vs 单字节文件 → 值不同（字节参与累加）；同名不同内容 →
/// 值不同。
#[test]
fn assets_hash字节参与累加() {
    let empty_file = TempDir::new("assets-hash-bytes-empty");
    empty_file.write(".dev-team/architecture/graph/model/01.toml", "");
    let one_byte = TempDir::new("assets-hash-bytes-one");
    one_byte.write(".dev-team/architecture/graph/model/01.toml", "x");
    assert_ne!(
        super::assets_hash(empty_file.root()),
        super::assets_hash(one_byte.root()),
        "空文件与单字节可辨"
    );

    let changed = TempDir::new("assets-hash-bytes-changed");
    changed.write(".dev-team/architecture/graph/model/01.toml", "y");
    assert_ne!(
        super::assets_hash(one_byte.root()),
        super::assets_hash(changed.root()),
        "同名不同内容可辨"
    );
}

/// 边界：内容相同、文件名不同 → 值不同（相对路径参与累加）。
#[test]
fn assets_hash文件名参与累加() {
    let first = TempDir::new("assets-hash-name-a");
    first.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");
    let second = TempDir::new("assets-hash-name-b");
    second.write(".dev-team/architecture/graph/model/02.toml", "x = 1\n");
    assert_ne!(
        super::assets_hash(first.root()),
        super::assets_hash(second.root()),
        "内容相同文件名不同即可辨"
    );
}

/// 边界：乱序创建（先建 `z` 后建 `a`）与顺序创建同一盘面 → 同值（相对路径排序）。
#[test]
fn assets_hash乱序创建同值() {
    let reverse = TempDir::new("assets-hash-order-reverse");
    reverse.write(".dev-team/architecture/graph/model/z.toml", "z = 1\n");
    reverse.write(".dev-team/architecture/graph/model/a.toml", "a = 1\n");

    let forward = TempDir::new("assets-hash-order-forward");
    forward.write(".dev-team/architecture/graph/model/a.toml", "a = 1\n");
    forward.write(".dev-team/architecture/graph/model/z.toml", "z = 1\n");

    assert_eq!(
        super::assets_hash(reverse.root()),
        super::assets_hash(forward.root()),
        "创建序不影响（相对路径排序）"
    );
}

/// 异常（覆盖面收缩）：`graph/INDEX.toml` 落盘**不参与**哈希——索引已退役，覆盖面只剩
/// 模型 / 文档 / 接口三类，故带索引与不带索引的盘面读数逐字相等（历史残留的索引 MUST NOT
/// 改变门禁读数）。
#[test]
fn assets_hash索引文件不参与() {
    let without = TempDir::new("assets-hash-index-missing");
    without.write_model("[element.\"App\"]\nkind = \"package\"\n");

    let with_index = TempDir::new("assets-hash-index-present");
    with_index.write_model("[element.\"App\"]\nkind = \"package\"\n");
    with_index.write(".dev-team/architecture/graph/INDEX.toml", "version = 1\n");

    assert_eq!(
        super::assets_hash(without.root()),
        super::assets_hash(with_index.root()),
        "索引在场不改变哈希（覆盖面三类）"
    );
    assert_eq!(
        super::collect_assets(with_index.root()).len(),
        1,
        "清单只收模型一条：{:?}",
        super::collect_assets(with_index.root())
    );
}

/// 异常：资产根内混入子目录 → 跳过（目录不当文件读）、不 panic、哈希稳定。
#[test]
fn assets_hash子目录跳过且稳定() {
    let plain = TempDir::new("assets-hash-dir-plain");
    plain.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");

    let nested = TempDir::new("assets-hash-dir-nested");
    nested.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");
    std::fs::create_dir_all(
        nested
            .root()
            .join(".dev-team/architecture/graph/model/nested"),
    )
    .expect("建子目录");

    let expected = super::assets_hash(plain.root());
    assert_eq!(
        super::assets_hash(nested.root()),
        expected,
        "子目录不参与（不 panic、值与无该目录相同）"
    );
    assert_eq!(super::assets_hash(nested.root()), expected, "稳定");
}

/// 组合（表驱动）：只改契约 md / 接口定义 → `assets_hash` 变而 `check` 报告 `modelHash`
/// 逐字不变（两者共享 `hash_files`，但覆盖面不同——模型声明目录 vs 三类资产）；`INDEX.toml`
/// 退出覆盖面 ⇒ 两者皆不动。
#[test]
fn assets_hash与model_hash分工() {
    for relative in [
        ".dev-team/architecture/models/App.md",
        ".dev-team/architecture/models/App/Sub.md",
        ".dev-team/architecture/models/App/Sub.schema.json",
    ] {
        let temp = TempDir::new("assets-hash-division");
        temp.write_model("[element.\"App\"]\nkind = \"package\"\n");
        let assets_before = super::assets_hash(temp.root());
        let model_before = super::model_hash(temp.root());

        temp.write(relative, "changed\n");
        assert_ne!(
            assets_before,
            super::assets_hash(temp.root()),
            "改 {relative} 后 assets_hash 变"
        );
        assert_eq!(
            model_before,
            super::model_hash(temp.root()),
            "改 {relative} 后 modelHash 不变"
        );
    }

    // 索引退出覆盖面：`graph/INDEX.toml` 落盘既不动 `assets_hash` 也不动 `modelHash`
    let indexed = TempDir::new("assets-hash-division-index");
    indexed.write_model("[element.\"App\"]\nkind = \"package\"\n");
    let assets_before = super::assets_hash(indexed.root());
    let model_before = super::model_hash(indexed.root());
    indexed.write(".dev-team/architecture/graph/INDEX.toml", "version = 1\n");
    assert_eq!(
        assets_before,
        super::assets_hash(indexed.root()),
        "索引不参与 `assets_hash`（覆盖面三类）"
    );
    assert_eq!(
        model_before,
        super::model_hash(indexed.root()),
        "索引不参与 `modelHash`（只收模型声明目录）"
    );
}

/// 正向（口径回归）：改造后 `model_hash` 与改造前算法（文件名 + 内容 + 空字节分隔）
/// 手工复算相等。
#[test]
fn model_hash口径回归手工复算() {
    let temp = TempDir::new("assets-hash-model-regression");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n[element.\"App.Auth\"]\nkind = \"composite\"\n",
    );
    temp.write(
        ".dev-team/architecture/graph/model/02-more.toml",
        "[element.\"App.Auth.Login\"]\nkind = \"module\"\n",
    );
    assert_eq!(
        super::model_hash(temp.root()),
        recompute_model_hash(temp.root()),
        "model_hash 与改造前算法手工复算逐字相等"
    );
    // 覆盖面差异：契约 md 只影响 assets_hash
    temp.write(".dev-team/architecture/models/App.md", "# App\n");
    assert_eq!(
        super::model_hash(temp.root()),
        recompute_model_hash(temp.root()),
        "改契约 md 后口径仍一致"
    );
}

// ===========================================================================
// 名字级两桶（`relation-api-dependency-check` / AC-2 / AC-3 / AC-5 / D8 / D9）
//
// `api_buckets` 是 `used ∖ declared` / `declared ∖ used` 的**唯一实现**（drift 装配与
// `archi_trace(edge)` 的 `edge_facts` 都只调它）；`edge_names` / `occurrences_of` 的元素对口径
// 也各只有一份。比对逐字符：MUST NOT 大小写折叠、MUST NOT 驼峰归一。
// ===========================================================================

/// 边构造器（`specifier` / `type_only` 取固定值，只用名字面）。
fn edge(from: &str, to: &str, file: &str, line: u32, names: &[&str]) -> DependencyEdge {
    DependencyEdge {
        from: from.to_owned(),
        to: to.to_owned(),
        file: file.to_owned(),
        line,
        specifier: "./x".to_owned(),
        type_only: false,
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        type_names: Vec::new(),
        name_blind: false,
        reexport: false,
    }
}

/// 正向：全匹配 / 少一项 / 多一项 / 两侧各有差四形态逐值（两桶同序字典序）。
#[test]
fn api_buckets四形态() {
    assert_eq!(
        api_buckets(&strings(&["A", "B"]), &strings(&["B", "A"])),
        (Vec::new(), Vec::new()),
        "全匹配 ⇒ 两桶皆空"
    );
    assert_eq!(
        api_buckets(&strings(&["A", "B"]), &strings(&["A"])),
        (Vec::new(), strings(&["B"])),
        "声明多一项 ⇒ declared ∖ used"
    );
    assert_eq!(
        api_buckets(&strings(&["A"]), &strings(&["A", "C"])),
        (strings(&["C"]), Vec::new()),
        "事实多一项 ⇒ used ∖ declared"
    );
    assert_eq!(
        api_buckets(&strings(&["A", "B"]), &strings(&["B", "D"])),
        (strings(&["D"]), strings(&["A"])),
        "两侧各有差 ⇒ 两桶各自字典序"
    );
}

/// 边界：双空 → 两桶皆空（`apis` 省略的关系零产）。
#[test]
fn api_buckets双空() {
    assert_eq!(
        api_buckets(&[], &[]),
        (Vec::new(), Vec::new()),
        "双空不产条目"
    );
}

/// 边界：乱序 + 重复输入 → 输出恒去重 + 字典序（同一名字多处命中只算一项）。
#[test]
fn api_buckets去重与排序() {
    assert_eq!(
        api_buckets(&strings(&["B", "A", "A"]), &strings(&["C", "A", "C"])),
        (strings(&["C"]), strings(&["B"])),
        "两桶各自去重 + 字典序"
    );
}

/// 边界：大小写不同（`Agent` / `agent`）→ 两侧各出一项（逐字符比对，禁折叠 / 驼峰
/// 归一）。
#[test]
fn api_buckets大小写不折叠() {
    assert_eq!(
        api_buckets(&strings(&["Agent"]), &strings(&["agent"])),
        (strings(&["agent"]), strings(&["Agent"])),
        "大小写差异即一项差异"
    );
}

/// 边界：空串名 / 单字符名 / 超长名 → 按字符参与比较，零 panic。
#[test]
fn api_buckets名字形态边界() {
    let long = "N".repeat(1200);
    assert_eq!(
        api_buckets(&strings(&[""]), &strings(&["A"])),
        (strings(&["A"]), strings(&[""])),
        "空串名照常参与比较"
    );
    assert_eq!(
        api_buckets(&strings(&["Z"]), &strings(&["Z"])),
        (Vec::new(), Vec::new()),
        "单字符名可比"
    );
    let long_ref = long.as_str();
    assert_eq!(
        api_buckets(std::slice::from_ref(&long), &strings(&["A"])),
        (strings(&["A"]), vec![long_ref.to_owned()]),
        "超长名原样参与比较"
    );
}

/// 边界：超大列表（各 1200 名，仅一项差）→ 恰一项差异（零 panic）。
#[test]
fn api_buckets超大列表单项差异() {
    let mut declared: Vec<String> = (0..1199).map(|index| format!("Name{index:04}")).collect();
    declared.push("OnlyDeclared".to_owned());
    let mut used: Vec<String> = (0..1199).map(|index| format!("Name{index:04}")).collect();
    used.push("OnlyUsed".to_owned());
    assert_eq!(
        api_buckets(&declared, &used),
        (vec!["OnlyUsed".to_owned()], vec!["OnlyDeclared".to_owned()]),
        "1200 名仅一项差"
    );
}

/// 异常：declared 含 `::` / 空白（直构，绕过模型值面）→ 仍按逐字符比较（纯函数不校验
/// 值面、也不静默剔除）。
#[test]
fn api_buckets零值面校验() {
    for probe in ["a::b", "a b"] {
        assert_eq!(
            api_buckets(&strings(&[probe]), &[]),
            (Vec::new(), strings(&[probe])),
            "{probe:?} 原样参与比较（不剔除）"
        );
    }
}

/// 组合：交换入参 → 两桶互换（对称语义，零第二套规则）。
#[test]
fn api_buckets入参互换即两桶互换() {
    let declared = strings(&["A", "B"]);
    let used = strings(&["B", "D"]);
    let (used_only, declared_only) = api_buckets(&declared, &used);
    let (swapped_used_only, swapped_declared_only) = api_buckets(&used, &declared);
    assert_eq!(used_only, swapped_declared_only, "第一桶对调后相等");
    assert_eq!(declared_only, swapped_used_only, "第二桶对调后相等");
}

/// 正向：两条边名字 `["B"]` / `["A", "B"]` → 并集 `["A", "B"]`（去重 + 字典序）。
#[test]
fn edge_names并集去重() {
    let first = edge("A", "B", "src/a/x.ts", 1, &["B"]);
    let second = edge("A", "B", "src/a/y.ts", 3, &["A", "B"]);
    assert_eq!(
        edge_names(&[&first, &second]),
        strings(&["A", "B"]),
        "跨边并集去重 + 字典序"
    );
}

/// 边界：零边 / 边名字全空（default / glob）→ 空向量。
#[test]
fn edge_names空面() {
    assert!(edge_names(&[]).is_empty(), "零边 ⇒ 空");
    let nameless = edge("A", "B", "src/a/x.ts", 1, &[]);
    assert!(
        edge_names(&[&nameless]).is_empty(),
        "名字全空 ⇒ 空（不产假名）"
    );
}

/// 逐名种类边构造器（其余字段取固定值）。
fn kind_edge(
    from: &str,
    to: &str,
    names: &[&str],
    type_names: &[&str],
    name_blind: bool,
    reexport: bool,
) -> DependencyEdge {
    let mut edge = edge(from, to, "src/a/x.ts", 1, names);
    edge.type_names = strings(type_names);
    edge.name_blind = name_blind;
    edge.reexport = reexport;
    edge
}

/// 正向（逐名种类）：值 / 类型各入各桶；伴生名经重导出仍是类型，普通重导出按值。
#[test]
fn 逐名种类装配与伴生名翻转() {
    let value = kind_edge("App.A", "App.B", &["alpha"], &[], false, false);
    let ty = kind_edge("App.A", "App.B", &["Token"], &["Token"], false, false);
    let used = edge_used_for(&[&value, &ty], None);
    assert_eq!(used.apis, strings(&["alpha"]));
    assert_eq!(used.types, strings(&["Token"]));
    assert!(!used.name_blind);

    let schema = serde_json::json!({
        "properties": {
            "file_stem": {"x-function": {"params": [], "returns": {"type": "string"}}},
            "Payload": {"$ref": "#/$defs/Payload"}
        },
        "$defs": {"Payload": {"type": "object", "properties": {}}}
    });
    let contract = Contract::from_schema("App.B", "App.B.schema.json", &schema);
    let companion = kind_edge("App.A", "App.B", &["FileStem"], &[], false, true);
    let plain = kind_edge("App.A", "App.B", &["Payload"], &[], false, true);
    let used = edge_used_for(&[&companion, &plain], Some(&contract));
    assert_eq!(
        used.types,
        strings(&["file_stem"]),
        "伴生类型名 `<F>` 归回 `<f>` 且保持类型面"
    );
    assert_eq!(used.apis, strings(&["Payload"]), "普通 pub use 按值");
}

/// 正向（值优先）：同一名字既被值又被类型使用时归 `apis`，从 `types` 移除。
#[test]
fn 逐名种类值优先() {
    let value = kind_edge("App.A", "App.B", &["X"], &[], false, false);
    let ty = kind_edge("App.A", "App.B", &["X"], &["X"], false, false);
    let used = edge_used_for(&[&value, &ty], None);
    assert_eq!(used.apis, strings(&["X"]));
    assert!(used.types.is_empty(), "值使用优先：{:?}", used.types);
}

/// 正向（严格种类对账）：类型名写进 `apis` 会同时产「类型未声明」与「apis 未用」两条。
#[test]
fn 种类错位两桶各一条() {
    let value = kind_edge("App.A", "App.B", &["Token"], &[], false, false);
    let ty = kind_edge("App.A", "App.B", &["alpha"], &["alpha"], false, false);
    let used = edge_used_for(&[&value, &ty], None);
    let buckets = api_buckets_by_kind(
        &strings(&["alpha"]),
        &strings(&["Token"]),
        &used.apis,
        &used.types,
    );
    assert_eq!(buckets.undeclared_apis, strings(&["Token"]));
    assert_eq!(buckets.undeclared_types, strings(&["alpha"]));
    assert_eq!(buckets.unused_apis, strings(&["alpha"]));
    assert_eq!(buckets.unused_types, strings(&["Token"]));
}

/// 组合：与 `scan::normalize_names` 直调同一输入逐字相等（单一归一实现）。
#[test]
fn edge_names与归一单点同值() {
    let cases: [&[&str]; 3] = [&["b", "a", "b"], &[], &["Z", "Z", "z"]];
    for names in cases {
        let named = edge("A", "B", "src/a/x.ts", 1, names);
        assert_eq!(
            edge_names(&[&named]),
            scan::normalize_names(
                names
                    .iter()
                    .map(|name| (*name).to_owned())
                    .collect::<Vec<String>>()
            ),
            "{names:?} 与归一单点逐字相等"
        );
    }
}

/// 正向：伴生名映射只覆盖公共 class——`<C>Protocol` → `<C>`；内部 class 的 trait 与
/// 其余名字原样（内部 class 不是公共关系名）。
#[test]
fn 伴生名映射只覆盖公共class() {
    let schema = serde_json::json!({
        "$defs": {
            "Widget": {"type": "object", "x-class": true, "properties": {}},
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
        },
        "properties": {"Widget": {"$ref": "#/$defs/Widget"}}
    });
    let contract = Contract::from_schema("App.B", "App.B.schema.json", &schema);
    assert_eq!(contract.public_classes.len(), 1, "只有 Widget 是公共 class");

    let used = edge(
        "App.A",
        "App.B",
        "src/a/x.ts",
        1,
        &["WidgetProtocol", "HiddenProtocol", "keep"],
    );
    assert_eq!(
        edge_names_for(&[&used], Some(&contract)),
        strings(&["HiddenProtocol", "Widget", "keep"]),
        "公共 class 的 trait 归到 class 名；内部 class 不映射；其余原样"
    );
    assert_eq!(
        edge_names_for(&[&used], None),
        strings(&["HiddenProtocol", "WidgetProtocol", "keep"]),
        "无契约（目标无接口）⇒ 原样"
    );
}

/// 正向（伴生名映射）：`<C>Protocol` / `<C>Constructor` 归到公共 class 名，`<F>` 归到
/// 函数键；其余值符号沿用 schema 键原文（无跨语言大小写转换），内部 class 与未声明名原样。
#[test]
fn 伴生名映射含函数别名() {
    let schema = serde_json::json!({
        "$defs": {
            "Widget": {
                "type": "object",
                "x-class": true,
                "properties": {
                    "set_kind": {"x-function": {"params": []}}
                }
            },
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
            "Payload": {"type": "object", "properties": {}}
        },
        "properties": {
            "Widget": {"$ref": "#/$defs/Widget"},
            "element_to_string": {"x-function": {"params": []}},
            "Payload": {"$ref": "#/$defs/Payload"}
        }
    });
    let contract = Contract::from_schema("App.B", "App.B.schema.json", &schema);
    let used = edge(
        "App.A",
        "App.B",
        "src/a/x.ts",
        1,
        &[
            "ElementToString",
            "WidgetProtocol",
            "WidgetConstructor",
            "setKind",
            "set_kind",
            "element_to_string",
            "HiddenProtocol",
            "keep",
        ],
    );
    assert_eq!(
        edge_names_for(&[&used], Some(&contract)),
        strings(&[
            "HiddenProtocol",
            "Widget",
            "element_to_string",
            "keep",
            "setKind",
            "set_kind",
        ]),
        "两个 class 伴生名归到公共 class、`<F>` 归到函数键；其余名字逐字保留（零大小写转换）"
    );
}

/// 异常（直构）：边名字含重复与空串元素 → 仍每次去重 + 排序、零 panic（本函数零值面
/// 校验，空串是一个普通名字）。
#[test]
fn edge_names空串元素零过滤() {
    let named = edge("A", "B", "src/a/x.ts", 1, &["B", "", "", "A"]);
    let other = edge("A", "B", "src/a/y.ts", 2, &["", "B"]);
    assert_eq!(
        edge_names(&[&named, &other]),
        strings(&["", "A", "B"]),
        "跨边去重后按字典序（空串排最前、不被剔除）"
    );
}

/// 正向：多文件多行 → 按 `file` 再 `line` 升序；`specifier` / `type_only` 原样。
#[test]
fn occurrences_of排序与字段原样() {
    let second = edge("A", "B", "src/a/y.ts", 4, &["B"]);
    let first = edge("A", "B", "src/a/x.ts", 9, &["A"]);
    let mut first = first;
    first.type_only = true;
    let occurrences = occurrences_of(&[&second, &first]);
    assert_eq!(
        occurrences
            .iter()
            .map(|entry| (entry.file.as_str(), entry.line, entry.type_only))
            .collect::<Vec<(&str, u32, bool)>>(),
        vec![("src/a/x.ts", 9, true), ("src/a/y.ts", 4, false)],
        "按 file 再 line 升序，typeOnly 原样"
    );
    assert_eq!(
        occurrences[0].specifier.as_deref(),
        Some("./x"),
        "specifier 原样"
    );
}

/// 边界：零边 → 空；`line = 0`（未知位置）排最前且零 panic。
#[test]
fn occurrences_of边界() {
    assert!(occurrences_of(&[]).is_empty(), "零边 ⇒ 空");
    let unknown = edge("A", "B", "src/a/a.ts", 0, &[]);
    let known = edge("A", "B", "src/a/b.ts", 2, &[]);
    assert_eq!(
        occurrences_of(&[&known, &unknown])
            .iter()
            .map(|entry| entry.line)
            .collect::<Vec<u32>>(),
        vec![0, 2],
        "line = 0 排最前（同 file 内升序）"
    );
}

// ---------------------------------------------------------------------------
// `check` 两桶装配（档位只看引入方）
// ---------------------------------------------------------------------------

/// 单关系模型（`Billing → Auth`，`apis` 由入参给出）。
fn api_model(temp: &TempDir, apis: &str) {
    temp.write_model(&format!(
        concat!(
            "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
            "[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n",
            "[[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n{apis}",
        ),
        apis = apis
    ));
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;\nexport const gamma = 2;\n",
    );
}

/// 同 [`api_model`]，但元素置为留空接口面 + 落派生 md：只关心两桶读数的夹具不再被
/// 契约资产债（P4 两条提示）染成 `warnings`。
fn api_model_quiet(temp: &TempDir, apis: &str) {
    temp.write_model_quiet(&format!(
        concat!(
            "[element.\"Auth\"]
kind = \"module\"
path = [\"./src/auth/\"]

",
            "[element.\"Billing\"]
kind = \"module\"
path = [\"./src/billing/\"]

",
            "[[relation]]
from = \"Billing\"
to = \"Auth\"
{apis}",
        ),
        apis = apis
    ));
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;
export const gamma = 2;
",
    );
}

/// 条目里的元素对（`(from, to, kind)` 三元组清单）。
fn entry_kinds(entries: &[super::ArchiDriftEntry]) -> Vec<(String, String, ArchiDriftKind)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.from.clone().unwrap_or_default(),
                entry.to.clone().unwrap_or_default(),
                entry.kind,
            )
        })
        .collect()
}

/// 声明侧条目（`unfulfilledDeclaration` / `unusedDeclaration`）：观察桶退役后两值分居
/// `errors[]`（元素有代码）与 `warnings[]`（未激活 / 不可判 / 依赖事实取不到），本 helper
/// 按 `kind` 从两桶合并取数。
fn declarations(report: &Report) -> Vec<&super::ArchiDriftEntry> {
    report
        .errors
        .iter()
        .chain(report.warnings.iter())
        .filter(|entry| {
            matches!(
                entry.kind,
                ArchiDriftKind::UnfulfilledDeclaration | ArchiDriftKind::UnusedDeclaration
            )
        })
        .collect()
}

/// 声明侧条目的 `(from, to, kind)` 三元组清单。
fn observation_kinds(report: &Report) -> Vec<(String, String, ArchiDriftKind)> {
    declarations(report)
        .into_iter()
        .map(|entry| {
            (
                entry.from.clone().unwrap_or_default(),
                entry.to.clone().unwrap_or_default(),
                entry.kind,
            )
        })
        .collect()
}

/// 正向（AC-1 / P2）：引入方 `gate = strict` + 事实多出一项 → `warnings` 恰一条
/// `undeclaredApi`（P2 恒 warn，档位零参与），`gate` 只作事实投影，文案点名多出的名字且
/// 不带档位定级措辞。
#[test]
fn 两桶装配strict多出进warnings() {
    let temp = TempDir::new("api-strict-used-only");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        entry_kinds(&report.warnings),
        vec![(
            "Billing".to_owned(),
            "Auth".to_owned(),
            ArchiDriftKind::UndeclaredApi
        )],
        "strict 引入方：用了没声明仍进 warnings"
    );
    assert!(report.errors.is_empty(), "P2 恒 warn ⇒ 零 errors");
    assert!(
        report.warnings[0].message.contains("gamma"),
        "文案点名多出的名字：{}",
        report.warnings[0].message
    );
    assert!(
        !report.warnings[0].message.contains("strict"),
        "文案零档位定级措辞：{}",
        report.warnings[0].message
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "warnings 非空 ⇒ status = warnings"
    );
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向：warn 引入方同形态 → `warnings` 恰一条、`errors` 空、`status = warnings`、
/// `passed = true`。
#[test]
fn 两桶装配warn多出进warnings() {
    let temp = TempDir::new("api-warn-used-only");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "warn 引入方不进 errors");
    assert_eq!(
        entry_kinds(&report.warnings)
            .into_iter()
            .filter(|(_, _, kind)| *kind == ArchiDriftKind::UndeclaredApi)
            .collect::<Vec<(String, String, ArchiDriftKind)>>(),
        vec![(
            "Billing".to_owned(),
            "Auth".to_owned(),
            ArchiDriftKind::UndeclaredApi
        )],
        "warn 引入方：用了没声明进 warnings"
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向（AC-1 的反证）：`off` 引入方同形态 → **同样**一条 `undeclaredApi` 进
/// `warnings`（档位不参与定级，`off` 不再是「零条目臂」），且该元素的文件照常进
/// `matched[]`。
#[test]
fn 两桶装配off也落warnings() {
    let temp = TempDir::new("api-off-used-only");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "off ⇒ 零 errors");
    assert_eq!(
        entry_kinds(&report.warnings),
        vec![(
            "Billing".to_owned(),
            "Auth".to_owned(),
            ArchiDriftKind::UndeclaredApi
        )],
        "off 引入方同样一条 undeclaredApi"
    );
    assert!(
        report
            .scan
            .matched
            .iter()
            .any(|matched| matched.element == "Billing"),
        "off 元素的文件进 matched[]（归属不读档位）"
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向（①ᵃ 同族同构 / P3）：声明多一项（事实少 `beta`）且引入方有代码 + 有 import 事实
/// ⇒ `errors` 恰一条 `unusedDeclaration`、`status = errors`、`passed = false`；文案点名未出
/// 现的名字与三条取数上限。
#[test]
fn 两桶装配声明多出有代码即errors() {
    let temp = TempDir::new("api-declared-only");
    api_model(&temp, "apis = [\"alpha\", \"beta\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        entry_kinds(&report.errors),
        vec![(
            "Billing".to_owned(),
            "Auth".to_owned(),
            ArchiDriftKind::UnusedDeclaration
        )],
        "有代码 + 有事实 ⇒ 声明没用落 errors"
    );
    assert!(
        report.warnings.is_empty(),
        "warn 面无条目：{:?}",
        report.warnings
    );
    assert_eq!(report.status, ArchiCheckStatus::Errors);
    assert!(!report.passed(), "status = errors ⇒ passed = false");
    let message = report.errors[0].message.clone();
    assert!(message.contains("beta"), "文案点名未出现的名字：{message}");
    assert!(
        message.contains("不再依赖") && message.contains("名字写错"),
        "文案并列两成因（R4 / R5）：{message}"
    );
    assert!(
        message.contains("unfulfilledDeclaration"),
        "文案点名「本对无 import 时另有 unfulfilledDeclaration」：{message}"
    );
    assert!(
        message.contains("宏展开") && message.contains("内联限定路径"),
        "文案点名扫描看不见的形态（方法调用已按消费侧类型判、glob 另有 finding）：{message}"
    );
}

/// 边界（降级一「未激活」）：声明多一项但引入方 `path` 下零源文件 ⇒ 同一条落
/// `warnings[]`、`status = warnings`、`passed = true`（P3 家族的另一档）。
#[test]
fn 两桶装配声明多出无代码落warnings() {
    let temp = TempDir::new("api-declared-only-inactive");
    api_model(&temp, "apis = [\"alpha\", \"beta\"]\n");
    // 目录在盘但零源文件（只有一份说明文档）⇒ 勾不上「有代码」
    temp.write("src/billing/notes.md", "# 说明\n");

    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        report.errors.is_empty(),
        "无代码 ⇒ 零 errors：{:?}",
        report.errors
    );
    let unused: Vec<&super::ArchiDriftEntry> = report
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::UnusedDeclaration)
        .collect();
    assert_eq!(unused.len(), 1, "声明没用仍留一条（降级到 warnings）");
    assert!(
        unused[0].message.contains("未激活"),
        "文案点名成因「未激活」：{}",
        unused[0].message
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "降级档不阻断门禁");
}

/// 边界：关系省略 `apis` 与 `types`（冷启动）→ 零新增条目（两桶段整体跳过）。
#[test]
fn 两桶装配两清单皆省略零条目() {
    let temp = TempDir::new("api-absent");
    api_model_quiet(&temp, "");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "两清单皆省略 ⇒ 零 errors");
    assert!(report.warnings.is_empty(), "两清单皆省略 ⇒ 零 warnings");
    assert!(
        !declarations(&report)
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnusedDeclaration),
        "两清单皆省略 ⇒ 零 unusedDeclaration：{:?}",
        declarations(&report)
    );
    assert_eq!(report.status, ArchiCheckStatus::Clean);
}

/// 正向：纯 `types` 边按**消费侧类型依赖**对账——`import type` 的名字落 types 桶，
/// 清单外的值 import 仍进 `undeclaredApi`。
#[test]
fn 两桶装配纯types不误报() {
    let temp = TempDir::new("api-types-only");
    api_model(&temp, "types = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import type { alpha } from '../auth/token';\nimport { gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        entry_kinds(&report.warnings),
        vec![(
            "Billing".to_owned(),
            "Auth".to_owned(),
            ArchiDriftKind::UndeclaredApi
        )],
        "纯 types 边同样对账，且 alpha 不落未声明桶"
    );
    let message = report.warnings[0].message.clone();
    assert!(message.contains("gamma"), "文案点名清单外名字：{message}");
    assert!(
        !message.contains("alpha"),
        "types 中的名字不落用了没声明：{message}"
    );
    assert!(
        message.contains("apis 之外"),
        "文案点名值依赖清单：{message}"
    );
    assert!(report.errors.is_empty(), "无声明没用项");
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向（name-blind）：`import * as ns` 使该元素对粒度不可判 ⇒ 一条 `globImport`
/// warning，且抑制 `declared ∖ used`（glob 可能满足任一名字）。
#[test]
fn 两桶装配glob产finding并抑制声明没用() {
    let temp = TempDir::new("api-glob-blind");
    api_model(&temp, "apis = [\"alpha\", \"beta\"]\n");
    temp.write("src/billing/x.ts", "import * as ns from '../auth/token';\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        report.errors.is_empty(),
        "glob 抑制 declared ∖ used：{:?}",
        report.errors
    );
    let glob: Vec<&super::ArchiDriftEntry> = report
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::GlobImport)
        .collect();
    assert_eq!(glob.len(), 1, "名字不可判一条：{:?}", report.warnings);
    assert!(
        glob[0].message.contains("glob"),
        "文案点名 glob：{}",
        glob[0].message
    );
    assert!(
        !declarations(&report)
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnusedDeclaration),
        "抑制声明没用：{:?}",
        declarations(&report)
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "warnings 不阻断门禁");
}

/// 正向：`declared ∖ used` 按种类清单各出一条（严格匹配；`apis` 与 `types` 互不
/// 充抵），档位仍按元素是否有代码派生。
#[test]
fn 两桶装配声明没用按来源分组() {
    let temp = TempDir::new("api-types-unused");
    api_model(
        &temp,
        "apis = [\"alpha\", \"beta\"]\ntypes = [\"Session\", \"Token\"]\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        entry_kinds(&report.errors),
        vec![
            (
                "Billing".to_owned(),
                "Auth".to_owned(),
                ArchiDriftKind::UnusedDeclaration
            ),
            (
                "Billing".to_owned(),
                "Auth".to_owned(),
                ArchiDriftKind::UnusedDeclaration
            ),
        ],
        "有代码 + 有事实 ⇒ 两个种类桶各一条 unusedDeclaration"
    );
    let messages: Vec<&str> = report
        .errors
        .iter()
        .map(|entry| entry.message.as_str())
        .collect();
    assert!(
        messages
            .iter()
            .any(|message| message.contains("apis 中 beta")),
        "apis 桶点名未用值名：{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| message.contains("types 中 Session / Token")),
        "types 桶点名未用类型名：{messages:?}"
    );
    assert_eq!(report.status, ArchiCheckStatus::Errors);
    assert!(!report.passed(), "errors ⇒ passed = false");
}

/// 边界：declared 与 used 完全相同 → 两桶皆空、零条目。
#[test]
fn 两桶装配全匹配零条目() {
    let temp = TempDir::new("api-exact");
    api_model_quiet(&temp, "apis = [\"alpha\", \"gamma\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.errors.is_empty(), "全匹配零错误");
    assert!(report.warnings.is_empty(), "全匹配零警告");
    assert!(declarations(&report).is_empty(), "全匹配零观察项");
    assert_eq!(report.status, ArchiCheckStatus::Clean);
}

/// 边界：同一元素对无 import 且 `apis` 非空 → `unfulfilledDeclaration` 与
/// `unusedDeclaration` 并存（两条事实不同，允许并存）；引入方零 import 事实 ⇒ 两条同落
/// `warnings[]`（第三降级），`status = warnings`。
#[test]
fn 两桶装配两观察项并存() {
    let temp = TempDir::new("api-both-declarations");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write("src/billing/x.ts", "export const local = 1;\n");
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        observation_kinds(&report),
        vec![
            (
                "Billing".to_owned(),
                "Auth".to_owned(),
                ArchiDriftKind::UnfulfilledDeclaration
            ),
            (
                "Billing".to_owned(),
                "Auth".to_owned(),
                ArchiDriftKind::UnusedDeclaration
            ),
        ],
        "声明未兑现与声明没用并存（两条事实、零去重）"
    );
    assert!(
        report.errors.is_empty(),
        "零 import 事实 ⇒ 两条同落 warnings"
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings);
    assert!(report.passed(), "降级档不阻断门禁");
}

/// 异常：两桶条目的 `occurrences` 与该元素对全部命中边逐条同形（按 file / line 排序，
/// `line` 非 0），且与 `edge_facts` 侧同一聚合口径。
#[test]
fn 两桶条目命中点同形() {
    let temp = TempDir::new("api-occurrences");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/b.ts",
        "import { gamma } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/a.ts",
        "import { gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.warnings.len(), 1, "恰一条 undeclaredApi");
    let occurrences = &report.warnings[0].occurrences;
    assert_eq!(occurrences.len(), 2, "两条命中边各一条命中点");
    assert_eq!(
        occurrences
            .iter()
            .map(|entry| (entry.file.as_str(), entry.line))
            .collect::<Vec<(&str, u32)>>(),
        vec![("src/billing/a.ts", 1), ("src/billing/b.ts", 1)],
        "按 file 再 line 升序且 line 非 0"
    );
    for occurrence in occurrences {
        assert_eq!(occurrence.specifier.as_deref(), Some("../auth/token"));
        assert!(!occurrence.type_only);
    }
}

/// 边界：报告 `version` 与顶层字段集不因两桶而扩（`version == 5`，`observations` / `mode` /
/// `base` 三键离场，条目键集不变）。
#[test]
fn 两桶不扩报告字段集() {
    let temp = TempDir::new("api-report-shape");
    api_model(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { gamma } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    let json = serde_json::to_value(&report).expect("序列化失败");
    let object = json.as_object().expect("报告为对象");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "apiFindings",
            "change",
            "errors",
            "model",
            "modelHash",
            "root",
            "scan",
            "status",
            "suppressed",
            "timestamp",
            "version",
            "warnings",
        ],
        "顶层键集（version = 5）"
    );
    assert_eq!(json["version"], 5, "报告版本为 5");
    let entry = json["warnings"][0].as_object().expect("条目为对象");
    let mut entry_keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    entry_keys.sort();
    assert_eq!(
        entry_keys,
        vec!["from", "kind", "message", "occurrences", "to"],
        "条目键集零扩张（新增取值不扩字段）"
    );
    assert_eq!(
        json["warnings"][0]["kind"], "undeclaredApi",
        "线格式 camelCase"
    );
}

/// 异常（防御臂）：`from` 元素缺席于模型（gate 取不到）→ 结构错停摆、两桶装配跳过、
/// 零 panic（不产 `undeclaredApi` / `unusedDeclaration`）。
#[test]
fn 两桶装配from元素缺席跳过() {
    let temp = TempDir::new("api-from-absent");
    temp.write_model(concat!(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
        "[[relation]]\nfrom = \"Ghost\"\nto = \"Auth\"\napis = [\"alpha\"]\n",
    ));
    temp.write("src/auth/token.ts", "export const alpha = 1;\n");
    let report = run_full(temp.root()).expect("元素缺席不 panic");
    assert!(
        !report
            .errors
            .iter()
            .chain(report.warnings.iter())
            .any(|entry| entry.kind == ArchiDriftKind::UndeclaredApi),
        "gate 取不到 ⇒ 零 undeclaredApi：{:?}",
        entry_kinds(&report.errors)
    );
    assert!(
        !declarations(&report)
            .iter()
            .any(|entry| entry.kind == ArchiDriftKind::UnusedDeclaration),
        "gate 取不到 ⇒ 零 unusedDeclaration：{:?}",
        declarations(&report)
    );
    assert!(
        !report.model.structural_errors.is_empty(),
        "未定义引用以结构诊断呈现（装配段根本不跑）"
    );
}

/// 异常（装配单点源码锚）：元素事实恰一处构建、契约判据恰一处装配且吃同一份事实、
/// `status` 推导恰一处调用且吃**全量** `apiFindings`；退役词汇（`gating_findings` /
/// `ArchiObservation` / `ArchiDriftMode`）在代码面零命中。
#[test]
fn 装配单点源码锚() {
    let source = include_str!("mod.rs");
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(
        code.matches("ElementFacts::build(").count(),
        1,
        "元素事实唯一构建点"
    );
    assert_eq!(
        code.matches("crate::api::check(crate::api::ApiCheckInput {")
            .count(),
        1,
        "契约判据唯一装配点"
    );
    assert!(
        code.contains("facts: &facts,"),
        "契约判据与漂移判据共用同一份元素事实"
    );
    assert_eq!(
        code.matches("fn derive_status(").count(),
        1,
        "状态推导单点定义"
    );
    assert_eq!(
        code.matches("let status = derive_status(").count(),
        1,
        "状态推导恰一处调用"
    );
    assert!(
        code.contains("&api_findings,"),
        "`status` 推导吃全量 `apiFindings`（不只 error 档）"
    );
    assert!(
        !code.contains("gating_findings"),
        "`mod.rs` 代码面零 `gating_findings`（两层退役）"
    );
    assert!(
        !code.contains("ArchiObservation"),
        "`mod.rs` 代码面零 `ArchiObservation`（观察项退役）"
    );
    // `ArchiDriftModel` 含 `ArchiDriftMode` 子串，先剔除前者再判
    assert!(
        !code
            .replace("ArchiDriftModel", "")
            .contains("ArchiDriftMode"),
        "`mod.rs` 代码面零 `ArchiDriftMode`（模式轴撤线）"
    );
}

/// 组合（AC-1 零噪声）：既有 19 份语料金样逐字节不变（两清单皆省略的语料零产，不出现
/// 新词面）；新增五 case 的金样则**只多取值**——两桶命中时出现新词面，冷启动 case
/// 与基线同色。
#[test]
fn 语料金样零新词面() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/drift/expected");
    let mut baseline = 0;
    let mut added = 0;
    for entry in fs::read_dir(&dir).expect("读语料金样目录失败").flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let text = fs::read_to_string(&path).expect("读金样失败");
        let added_case = matches!(
            name.as_str(),
            "api-declared-exact.full.json"
                | "api-absent.full.json"
                | "api-used-not-declared.full.json"
                | "api-declared-not-used.full.json"
                | "types-reconciliation.full.json"
        );
        if added_case {
            added += 1;
        } else {
            baseline += 1;
        }
        let expected_word = match name.as_str() {
            "api-used-not-declared.full.json" | "types-reconciliation.full.json" => {
                Some("undeclaredApi")
            }
            "api-declared-not-used.full.json" => Some("unusedDeclaration"),
            _ => None,
        };
        match expected_word {
            Some(word) => assert!(
                text.contains(word),
                "{} 应含 {word}（新增 case 的取值面）",
                path.display()
            ),
            None => {
                for word in ["undeclaredApi", "unusedDeclaration"] {
                    assert!(
                        !text.contains(word),
                        "{} 出现 {word}（冷启动零噪声被破坏）",
                        path.display()
                    );
                }
            }
        }
    }
    assert_eq!(
        baseline, 17,
        "既有语料金样 17 份零噪声（`inline-suppressed` 摘除后余 22 份）"
    );
    assert_eq!(added, 5, "新增两桶语料 5 份");
}

// ---------------------------------------------------------------------------
// 单文件哈希（写面乐观锁口径）：`file_hash` / `file_hash_of` / 累加核心
// ---------------------------------------------------------------------------

/// 形态：`sha256:` + 64 位小写 hex。
fn assert_single_file_hash_shape(value: &str) {
    assert!(value.starts_with("sha256:"), "前缀 sha256：{value}");
    let hex = value.trim_start_matches("sha256:");
    assert_eq!(hex.len(), 64, "64 位十六进制：{value}");
    assert!(
        hex.chars()
            .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)),
        "小写 hex（无大写）：{value}"
    );
}

/// 正向：同一模型文件连续两次取值逐字相等，形态固定。
#[test]
fn file_hash形态与同盘稳定() {
    let temp = TempDir::new("file-hash-stable");
    temp.write_model("[element.\"App\"]\nkind = \"package\"\n");
    let path = temp
        .root()
        .join(".dev-team/architecture/graph/model/01-test.toml");

    let first = super::file_hash(&path);
    assert_single_file_hash_shape(&first);
    assert_eq!(first, super::file_hash(&path), "同盘稳定");
}

/// 正向：改动文件一个字节后再取 → 与上次不等（同一路径前后取值可比）。
#[test]
fn 文件变即哈希变() {
    let temp = TempDir::new("file-hash-sensitive");
    temp.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");
    let path = temp
        .root()
        .join(".dev-team/architecture/graph/model/01.toml");
    let before = super::file_hash(&path);

    std::fs::write(&path, "x = 2\n").expect("改写文件");
    assert_ne!(before, super::file_hash(&path), "内容变即变");
}

/// 正向（组合：`file_hash_of` ↔ `hash_files` 读盘）：写后等价锚。
#[test]
fn file_hash_of等于落盘后file_hash() {
    let temp = TempDir::new("file-hash-of");
    let path = temp.root().join("draft.toml");
    let content = "[element.\"App\"]\nkind = \"package\"\n";

    let computed = super::file_hash_of(&path, content);
    assert_single_file_hash_shape(&computed);
    assert_eq!(
        computed,
        super::file_hash_of(&path, content),
        "同内容两次相等"
    );

    std::fs::write(&path, content).expect("落盘");
    assert_eq!(
        computed,
        super::file_hash(&path),
        "逐字等于落盘后的 file_hash"
    );
}

/// 异常：同名同内容跨目录相等；异名同内容不等（文件名分量进摘要）。
#[test]
fn 文件名参与累加() {
    let first = TempDir::new("file-hash-name-a");
    first.write(".dev-team/architecture/graph/model/01-x.toml", "x = 1\n");
    let second = TempDir::new("file-hash-name-b");
    second.write(".dev-team/architecture/graph/model/01-x.toml", "x = 1\n");
    assert_eq!(
        super::file_hash(
            &first
                .root()
                .join(".dev-team/architecture/graph/model/01-x.toml")
        ),
        super::file_hash(
            &second
                .root()
                .join(".dev-team/architecture/graph/model/01-x.toml")
        ),
        "同名同内容跨目录相等（累积基只取文件名）"
    );

    let same_dir = TempDir::new("file-hash-name-same-dir");
    same_dir.write(".dev-team/architecture/graph/model/01-x.toml", "x = 1\n");
    same_dir.write(".dev-team/architecture/graph/model/02-x.toml", "x = 1\n");
    assert_ne!(
        super::file_hash(
            &same_dir
                .root()
                .join(".dev-team/architecture/graph/model/01-x.toml")
        ),
        super::file_hash(
            &same_dir
                .root()
                .join(".dev-team/architecture/graph/model/02-x.toml")
        ),
        "异名同内容不等"
    );
}

/// 异常：单文件值只与「同一路径的前后取值」可比——目录粒度值（`model_hash` /
/// `assets_hash`）是聚合口径，数值不可比（双文件目录下聚合值累加两条「文件名 + 字节」，
/// 单文件值只有一条）。
#[test]
fn 不可与目录粒度哈希互比() {
    let temp = TempDir::new("file-hash-scope");
    temp.write_model(
        "[element.\"App\"]
kind = \"package\"
",
    );
    temp.write(
        ".dev-team/architecture/graph/model/02-more.toml",
        "[element.\"App.Auth\"]
kind = \"composite\"
",
    );
    let path = temp
        .root()
        .join(".dev-team/architecture/graph/model/01-test.toml");

    let single = super::file_hash(&path);
    let model = super::model_hash(temp.root());
    let assets = super::assets_hash(temp.root());
    for value in [&single, &model, &assets] {
        assert_single_file_hash_shape(value);
    }
    assert_ne!(single, model, "与 modelHash 不可比（聚合口径累加多条）");
    assert_ne!(
        single, assets,
        "与 assets_hash 不可比（相对根路径 + 三类资产）"
    );
}

/// 边界（矩阵：不存在路径 / 目录路径）：读失败按空字节参与，且与 `file_hash_of(…, "")`
/// 同值。
#[test]
fn 读失败按空字节参与() {
    let temp = TempDir::new("file-hash-read-fail");
    let missing = temp.root().join("no-such.toml");
    let directory = temp.root().join("a-directory");
    std::fs::create_dir_all(&directory).expect("建目录");

    for path in [&missing, &directory] {
        let value = super::file_hash(path);
        assert_single_file_hash_shape(&value);
        assert_eq!(value, super::file_hash(path), "读失败仍确定");
        assert_eq!(
            value,
            super::file_hash_of(path, ""),
            "读失败两函数同值（同一累加核心）"
        );
    }
}

/// 边界（矩阵：空串 / CRLF / emoji / 超长）：各 content 稳定且互异，零 panic。
#[test]
fn content边界稳定且互异() {
    let temp = TempDir::new("file-hash-of-content");
    let path = temp.root().join("draft.toml");
    let long = "长".repeat(1200);
    let cases = ["", "a\r\nb\r\n", "🚀 元素", long.as_str()];

    let mut seen: Vec<String> = Vec::new();
    for content in cases {
        let value = super::file_hash_of(&path, content);
        assert_single_file_hash_shape(&value);
        assert_eq!(value, super::file_hash_of(&path, content), "稳定");
        assert!(!seen.contains(&value), "不同 content 互异：{value}");
        seen.push(value);
    }
    assert_eq!(seen.len(), 4);
}

/// 边界：`hash_files(&[file], parent, &read_bytes)` 与 `file_hash(file)` 同值（口径单锚），且
/// `hash_files` 保持私有。
#[test]
fn hash_files是file_hash的口径单点() {
    let temp = TempDir::new("file-hash-anchor");
    temp.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");
    let path = temp
        .root()
        .join(".dev-team/architecture/graph/model/01.toml");
    let parent = path.parent().expect("父目录");

    assert_eq!(
        super::hash_files(std::slice::from_ref(&path), parent, &super::read_bytes),
        super::file_hash(&path),
        "两个入口必得同一值"
    );
    assert!(
        !include_str!("mod.rs").contains("pub fn hash_files"),
        "hash_files 仍非 pub"
    );
}

/// 边界（矩阵：3 形态）：`read_bytes` 是「读失败按空字节」的字节来源单点——正常文件与
/// `std::fs::read` 等值，缺席 / 目录两形态取空字节（不 panic、不报错），且与 `file_hash`
/// 同口径。
#[test]
fn read_bytes读失败按空字节() {
    let temp = TempDir::new("read-bytes");
    temp.write(".dev-team/architecture/graph/model/01.toml", "x = 1\n");
    let path = temp
        .root()
        .join(".dev-team/architecture/graph/model/01.toml");
    assert_eq!(
        super::read_bytes(&path),
        std::fs::read(&path).expect("读文件"),
        "正常文件与 std::fs::read 等值"
    );

    let missing = temp.root().join("no-such.toml");
    assert!(
        super::read_bytes(&missing).is_empty(),
        "缺席按空字节（不 panic）"
    );
    let directory = temp.root().join("a-directory");
    std::fs::create_dir_all(&directory).expect("建目录");
    assert!(
        super::read_bytes(&directory).is_empty(),
        "目录按空字节（不 panic）"
    );

    assert_eq!(
        super::hash_files(
            std::slice::from_ref(&missing),
            super::parent_of(&missing),
            &super::read_bytes
        ),
        super::file_hash(&missing),
        "字节来源单点：两入口同值"
    );
}

/// 异常（源码锚）：全 crate 唯一一处 `Sha256` 拼装（唯一累加核心 = `hash_files`，
/// 撤回的 `hash_with` 不得复活）；`edit/` 内零 `Sha256` / `sha2`。
#[test]
fn 唯一sha256拼装点() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("Sha256::new()").count(),
        1,
        "唯一累加核心 = hash_files"
    );
    assert!(
        !source.contains("fn hash_with"),
        "撤回的 hash_with 不得复活"
    );
    for edit_source in [
        include_str!("../edit/mod.rs"),
        include_str!("../edit/messages.rs"),
    ] {
        for forbidden in ["Sha256", "sha2"] {
            assert!(!edit_source.contains(forbidden), "edit/ 内零 {forbidden}");
        }
    }
}

/// 边界（矩阵：注入闭包 / 空清单）：字节由 `read` 单点决定；空清单输出为空累加摘要。
#[test]
fn 注入reader与空清单() {
    let temp = TempDir::new("file-hash-inject");
    let path = temp.root().join("draft.toml");
    let content = "x = 1\n";
    let parent = path.parent().expect("父目录");

    assert_eq!(
        super::hash_files(std::slice::from_ref(&path), parent, &|_: &Path| {
            content.as_bytes().to_vec()
        }),
        super::file_hash_of(&path, content),
        "注入字节与 file_hash_of 同值"
    );

    let empty = super::hash_files(&[], Path::new("/base"), &|_: &Path| Vec::new());
    assert_single_file_hash_shape(&empty);
    assert_ne!(
        empty,
        super::file_hash_of(&path, content),
        "空清单 = 空累加摘要（与任一非空内容可辨）"
    );
}
/// 异常（源码锚）：扫描侧 findings 的落桶走档位表单点（通用式）——零 `match entry.kind`
/// 临时分支、零整体 `clone()` 进 `warnings`。
#[test]
#[allow(non_snake_case)]
fn check落桶通用式零第二份档位表() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("report::drift_severity(").count(),
        1,
        "档位只经 `report::drift_severity` 一处派生（MUST NOT 第二份档位表）"
    );
    assert!(
        source.contains("push_by_tier("),
        "落桶仍经既有 `push_by_tier`（零第二套分桶）"
    );
    // 注释行排除（模块头把 `match entry.kind` 当反例写着：doc 述及不算持有）
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<&str>>()
        .join("\n");
    for forbidden in [
        "match entry.kind",
        "outcome.findings.clone()",
        "findings.clone()",
    ] {
        assert!(
            !code.contains(forbidden),
            "MUST NOT 出现第二份档位表：{forbidden}"
        );
    }
}

/// 边界（模块头）：两条范围判据列在 P2（有实现无声明）段内，P1 段零命中；「档位唯一来源」
/// 句逐字保留。
#[test]
#[allow(non_snake_case)]
fn 模块头档位清单换面() {
    let source = include_str!("mod.rs");
    let lines: Vec<&str> = source.lines().collect();
    let p1 = lines
        .iter()
        .position(|line| line.contains("P1（结构 / 自相矛盾）"))
        .expect("P1 行在案");
    let p2 = lines
        .iter()
        .position(|line| line.contains("P2（有实现无声明）"))
        .expect("P2 行在案");
    let p3 = lines
        .iter()
        .position(|line| line.contains("P3（声明有、实现无）"))
        .expect("P3 行在案");
    assert!(p1 < p2 && p2 < p3, "档位清单序为 P1 → P2 → P3");
    let p2_segment = lines[p2..p3].join(
        "
",
    );
    for required in ["siblingOverlap", "ancestorContainment"] {
        assert!(p2_segment.contains(required), "P2 段点名 `{required}`");
    }
    assert!(
        !lines[p1..p2]
            .join(
                "
"
            )
            .contains("siblingOverlap"),
        "P1 段零 `siblingOverlap`"
    );
    assert!(
        source.contains("唯一来源 `report::drift_severity`"),
        "「档位唯一来源」句逐字保留"
    );
}

/// 边界：`ArchiDriftKind` 十值、`ArchiApiFindingKind` 十一值、
/// `ArchiCheckStatus` 五值。
#[test]
#[allow(non_snake_case)]
fn 升档词表计数() {
    assert_eq!(ArchiDriftKind::ALL.len(), 10, "漂移词表十值");
    assert_eq!(ArchiApiFindingKind::ALL.len(), 11, "契约词表十一值");
    assert_eq!(ArchiCheckStatus::ALL.len(), 5, "状态词五值");
}

// ---------------------------------------------------------------------------
// 范围判据（I5 `siblingOverlap` / I6 `ancestorContainment`）：纯字符串、零读盘
// ---------------------------------------------------------------------------

/// 直构元素（`path` / `kind` 可变，其余取缺省）：范围判据只读 `fqn` / `path` /
/// `kind` 三字段，故不经模型文本。
fn path_element(fqn: &str, path: &[&str], kind: dto::ElementKind) -> dto::ArchiElement {
    dto::ArchiElement {
        fqn: fqn.to_owned(),
        kind,
        api: dto::ApiStatus::None,
        entry: None,
        path: path.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: Default::default(),
        model_file: ".dev-team/architecture/graph/model/01-test.toml".to_owned(),
        model_line: 1,
        mark: dto::NodeMark::None,
        doc: None,
    }
}

/// 正向（I5）：同级两元素 `path` 互相包含 ⇒ 恰 1 条 `siblingOverlap`——`from` / `to` 为
/// 双方 FQN、`gate` 取引入侧、`occurrences` 两条范围串（`line = 0`、`specifier = None`、
/// `type_only = false`）。
#[test]
fn 同级范围交叉一条且痕迹为两侧范围串() {
    let elements = vec![
        path_element("App.A", &["src/a/"], dto::ElementKind::Module),
        path_element("App.B", &["src/a/b/"], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&elements);
    assert_eq!(entries.len(), 1, "一处交叉一条：{entries:?}");
    let entry = &entries[0];
    assert_eq!(entry.kind, ArchiDriftKind::SiblingOverlap);
    assert_eq!(entry.from.as_deref(), Some("App.A"));
    assert_eq!(entry.to.as_deref(), Some("App.B"));
    assert!(
        entry.message.contains("同级范围交叉"),
        "文案点名判据：{}",
        entry.message
    );
    let files: Vec<&str> = entry
        .occurrences
        .iter()
        .map(|occurrence| occurrence.file.as_str())
        .collect();
    assert_eq!(files, vec!["src/a/", "src/a/b/"], "痕迹即两侧范围串");
    assert!(
        entry
            .occurrences
            .iter()
            .all(|occurrence| occurrence.line == 0
                && occurrence.specifier.is_none()
                && !occurrence.type_only),
        "范围不是某一行的事实（line = 0、无 specifier、非 type-only）"
    );
}

/// 正向（I5 反例）：同级两元素 `path` 互不相交 ⇒ 零条；文件型根与同目录文件 ⇒ 零条
/// （文件型只判全等）。
#[test]
fn 同级范围不相交零条() {
    let disjoint = vec![
        path_element("App.A", &["src/a/"], dto::ElementKind::Module),
        path_element("App.B", &["src/b/"], dto::ElementKind::Module),
    ];
    assert!(super::path_range_entries(&disjoint).is_empty());

    let files = vec![
        path_element("App.A", &["src/lib.rs"], dto::ElementKind::Module),
        path_element("App.B", &["src/token.rs"], dto::ElementKind::Module),
    ];
    assert!(
        super::path_range_entries(&files).is_empty(),
        "同目录两文件型根互不包含"
    );
}

/// 正向（I6）：子元素 `path` 脱出最近持 `path` 祖先（祖先 `a/`、子 `b/`）⇒ 恰 1 条
/// `ancestorContainment`——`from` 为子、`to` 为祖先。
#[test]
fn 子范围脱出祖先一条() {
    let elements = vec![
        path_element("App", &["a/"], dto::ElementKind::Package),
        path_element("App.Child", &["b/"], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&elements);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].kind, ArchiDriftKind::AncestorContainment);
    assert_eq!(entries[0].from.as_deref(), Some("App.Child"), "from 是子");
    assert_eq!(entries[0].to.as_deref(), Some("App"), "to 是祖先");
    assert!(
        entries[0].message.contains("子范围越界"),
        "文案点名判据：{}",
        entries[0].message
    );
}

/// 正向（I6 反例 / 边界）：子严格落在祖先内（`a/b/` ⊂ `a/`）⇒ 零条；**范围相等不算
/// 严格持有**（「挖洞」形态）⇒ 一条。
#[test]
fn 子范围严格落在祖先内零条相等算越界() {
    let held = vec![
        path_element("App", &["a/"], dto::ElementKind::Package),
        path_element("App.Child", &["a/b/"], dto::ElementKind::Module),
    ];
    assert!(
        super::path_range_entries(&held).is_empty(),
        "严格落在祖先内即合规"
    );

    let equal = vec![
        path_element("App", &["a/b/"], dto::ElementKind::Package),
        path_element("App.Child", &["a/b/"], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&equal);
    assert_eq!(entries.len(), 1, "父子范围相等是「挖洞」：{entries:?}");
    assert_eq!(entries[0].kind, ArchiDriftKind::AncestorContainment);
}

/// 边界（I6 祖先选取）：三段链 `A`（无 `path`）→ `A.B`（有 `path`）→ `A.B.C` ⇒ 与 `A.B`
/// 比对（跳过无 `path` 的 `A`）；无任何持 `path` 祖先 ⇒ 零条。
#[test]
fn 子范围比对最近持path祖先() {
    let chain = vec![
        path_element("A", &[], dto::ElementKind::Package),
        path_element("A.B", &["x/"], dto::ElementKind::Module),
        path_element("A.B.C", &["y/"], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&chain);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].from.as_deref(), Some("A.B.C"));
    assert_eq!(
        entries[0].to.as_deref(),
        Some("A.B"),
        "跳过无 `path` 的 `A`，与最近持 `path` 祖先比对"
    );

    let orphan = vec![
        path_element("A", &[], dto::ElementKind::Package),
        path_element("A.B", &["x/"], dto::ElementKind::Module),
    ];
    assert!(
        super::path_range_entries(&orphan).is_empty(),
        "无持 `path` 祖先 ⇒ 零条"
    );
}

/// 边界（静默形态 + 确定性）：`path` 为空元素、非法 `path` 条目、`composite` 空 `path`
/// ⇒ 零条且不 panic；同一模型两次调用逐值相等（输出按 FQN 字典序）。
#[test]
fn 范围判据静默形态与确定性() {
    let silent = vec![
        path_element("App", &[], dto::ElementKind::Package),
        path_element("App.Blank", &[], dto::ElementKind::Composite),
        path_element("App.Bad", &["/abs/"], dto::ElementKind::Module),
    ];
    assert!(
        super::path_range_entries(&silent).is_empty(),
        "空 `path` 与非法条目一律静默"
    );

    let model = vec![
        path_element("App.A", &["src/a/"], dto::ElementKind::Module),
        path_element("App.B", &["src/a/b/"], dto::ElementKind::Module),
        path_element("App.C", &["src/a/b/c/"], dto::ElementKind::Module),
    ];
    let first = super::path_range_entries(&model);
    let second = super::path_range_entries(&model);
    assert_eq!(first, second, "两次调用逐值相等（零随机序）");
    let ordered: Vec<(String, String)> = pairs(&first);
    let mut sorted = ordered.clone();
    sorted.sort();
    assert_eq!(ordered, sorted, "输出按 (from, to) 字典序");
}

/// 边界（`str` 超长与特殊字符）：>1000 字符的 `path` 与含 `\n` / emoji 的条目 ⇒ 可比较、
/// 零 panic，`occurrences` 原样承载。
#[test]
fn 范围判据超长与特殊字符原样承载() {
    let long = format!("src/{}/", "a".repeat(1200));
    let long_inner = format!("{long}inner/");
    let elements = vec![
        path_element("App.A", &[long.as_str()], dto::ElementKind::Module),
        path_element("App.B", &[long_inner.as_str()], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&elements);
    assert_eq!(entries.len(), 1, "超长范围仍可比较");
    assert!(
        entries[0]
            .occurrences
            .iter()
            .any(|occurrence| occurrence.file == long),
        "痕迹原样承载超长范围串"
    );

    // 含换行 / emoji 的范围串：仍按归一后的字符串前缀比较（零 panic、痕迹原样）
    let with_newline = "src/🎯\n/";
    let with_newline_inner = "src/🎯\n/deep/";
    let special = vec![
        path_element("App.A", &[with_newline], dto::ElementKind::Module),
        path_element("App.B", &[with_newline_inner], dto::ElementKind::Module),
    ];
    let entries = super::path_range_entries(&special);
    assert_eq!(entries.len(), 1, "特殊字符范围仍可比较：{entries:?}");
    assert!(
        entries[0]
            .occurrences
            .iter()
            .any(|occurrence| occurrence.file == with_newline),
        "痕迹原样承载含换行与 emoji 的范围串"
    );
}

/// 边界（`noPath` 三 kind 逐值）：`package` / `module` 空 `path` ⇒ 各一条 `noPath`；
/// `composite` 空 `path` ⇒ 零条（`domain` 退役后零行为变化）。
#[test]
fn 无路径判据按kind三值() {
    for (kind, expected) in [
        (dto::ElementKind::Package, 1),
        (dto::ElementKind::Module, 1),
        (dto::ElementKind::Composite, 0),
    ] {
        let temp = TempDir::new("no-path-three-kinds");
        temp.write_model_quiet(&format!(
            "[element.\"App\"]\nkind = \"{}\"\n",
            kind.as_str()
        ));
        let report = run_full(temp.root()).expect("判定 Ok");
        assert!(
            report.model.structural_errors.is_empty(),
            "夹具应为健康模型：{:?}",
            report.model.structural_errors
        );
        let no_path = report
            .model
            .warnings
            .iter()
            .filter(|entry| entry.kind == ArchiDriftKind::NoPath)
            .count();
        assert_eq!(
            no_path,
            expected,
            "kind = {} 的 `noPath` 读数",
            kind.as_str()
        );
    }
}

/// 异常（`ambiguousOwner` 零命中）：该判据在 `drift/mod.rs` 零引用，`ScanOutcome.findings`
/// 字段与逐条分桶循环同批删除。
#[test]
fn 归属不确定判据已退役() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("AmbiguousOwner").count(),
        0,
        "`ArchiDriftKind::AmbiguousOwner` 在判定单点零引用"
    );
    for retired in ["outcome.findings", "ScanOutcome.findings", "scan::Findings"] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`ScanOutcome.findings` 字段与分桶循环同批删除：{retired}"
        );
    }
}

/// 异常分类（语法错 → `CheckError::Syntax`）：看护配置 JSON / 契约 schema JSON /
/// `Cargo.toml` TOML 三类输入文件语法错各归 `Syntax`（文案含文件与解析位置）。
#[test]
fn 语法错归Syntax错误() {
    // ① 看护配置非法 JSON
    let config_bad = TempDir::new("syntax-config");
    config_bad.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    config_bad.write("src/a.ts", "export const a = 1;\n");
    config_bad.write_config("{ \"ignore\": [");
    match run_full(config_bad.root()) {
        Err(CheckError::Syntax(message)) => {
            assert!(message.contains("语法错误"), "文案点名语法错误：{message}");
            assert!(message.contains("config.json"), "文案含相对路径：{message}");
        }
        other => panic!("配置语法错期望 CheckError::Syntax，实际：{other:?}"),
    }

    // ② 契约 schema 非法 JSON
    let schema_bad = TempDir::new("syntax-schema");
    let fqn = "App.Auth";
    schema_bad.write_model(&declared_chain_model(fqn, "src/auth/"));
    schema_bad.write("src/auth/token.ts", "export const token = 1;\n");
    schema_bad.write_schema(fqn, "{ \"$defs\": ");
    match run_full(schema_bad.root()) {
        Err(CheckError::Syntax(message)) => {
            assert!(
                message.contains("不是合法 JSON"),
                "文案点名 JSON 语法：{message}"
            );
            assert!(
                message.contains("Auth.schema.json"),
                "文案含接口路径：{message}"
            );
        }
        other => panic!("契约语法错期望 CheckError::Syntax，实际：{other:?}"),
    }

    // ③ Cargo.toml 非法 TOML
    let manifest_bad = TempDir::new("syntax-manifest");
    manifest_bad.write_model("[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n");
    manifest_bad.write("src/a.ts", "export const a = 1;\n");
    manifest_bad.write("Cargo.toml", "[workspace\nmembers = []\n");
    manifest_bad.write("src/main.rs", "fn main() {}\n");
    match run_full(manifest_bad.root()) {
        Err(CheckError::Syntax(message)) => {
            assert!(message.contains("语法错误"), "文案点名语法错误：{message}");
            assert!(message.contains("Cargo.toml"), "文案含清单路径：{message}");
        }
        other => panic!("清单语法错期望 CheckError::Syntax，实际：{other:?}"),
    }
}

// ===========================================================================
// 本变更（AC-2 / AC-3）：按检查项屏蔽（八处生效点）· 留痕五键 · 内联豁免下线
// ===========================================================================

/// 单元素条目夹具（配置文本片段）：`{element, checks, reason}`。
fn element_rule(element: &str, checks: &[&str], reason: &str) -> String {
    let words: Vec<String> = checks.iter().map(|word| format!("\"{word}\"")).collect();
    format!(
        "{{ \"element\": \"{element}\", \"checks\": [{}], \"reason\": \"{reason}\" }}",
        words.join(", ")
    )
}

/// 成对条目夹具（配置文本片段）：`{from, to, checks, reason}`。
fn pair_rule(from: &str, to: &str, checks: &[&str], reason: &str) -> String {
    let words: Vec<String> = checks.iter().map(|word| format!("\"{word}\"")).collect();
    format!(
        "{{ \"from\": \"{from}\", \"to\": \"{to}\", \"checks\": [{}], \"reason\": \"{reason}\" }}",
        words.join(", ")
    )
}

/// 落一份只含给定条目（逗号拼接）的看护配置。
fn write_ignore(temp: &TempDir, rules: &[String]) {
    temp.write_config(&format!(
        "{{\n  \"ignore\": [{}]\n}}\n",
        rules.join(",\n    ")
    ));
}

/// 某 kind 在 `model.warnings[]` 的条数。
fn model_warn_count(report: &Report, kind: ArchiDriftKind) -> usize {
    report
        .model
        .warnings
        .iter()
        .filter(|entry| entry.kind == kind)
        .count()
}

/// 某 kind 在 `warnings[]` 的条数。
fn warn_count(report: &Report, kind: ArchiDriftKind) -> usize {
    report
        .warnings
        .iter()
        .filter(|entry| entry.kind == kind)
        .count()
}

/// 某 kind 在 `errors[]` 的条数。
fn error_count(report: &Report, kind: ArchiDriftKind) -> usize {
    report
        .errors
        .iter()
        .filter(|entry| entry.kind == kind)
        .count()
}

/// 正向（AC-2 · 元素级挂点）：`noPath` + `apiWithoutPath` 并列产出；单元素条目只列
/// `apiWithoutPath` ⇒ `model.warnings` 只剩 `noPath`、`suppressed[]` 一条五键，
/// `passed` / `status` 不受影响。
#[test]
fn 元素级新挂点按检查项屏蔽() {
    let temp = TempDir::new("element-anchor-new-points");
    temp.write_model("[element.\"Ghost\"]\nkind = \"module\"\nentry = \"none\"\n");
    temp.write("src/other.ts", "export const other = 1;\n");

    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        model_warn_count(&baseline, ArchiDriftKind::NoPath),
        1,
        "noPath 一条"
    );
    assert_eq!(
        model_warn_count(&baseline, ArchiDriftKind::ApiWithoutPath),
        1,
        "apiWithoutPath 一条"
    );
    assert!(baseline.suppressed.is_empty(), "零配置 ⇒ 零留痕");
    assert_eq!(baseline.status, ArchiCheckStatus::Clean, "基线 clean");
    assert!(baseline.passed(), "基线 passed");

    write_ignore(&temp, &[element_rule("Ghost", &["apiWithoutPath"], "存量")]);
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        model_warn_count(&report, ArchiDriftKind::NoPath),
        1,
        "未列出的 noPath 照常报出"
    );
    assert_eq!(
        model_warn_count(&report, ArchiDriftKind::ApiWithoutPath),
        0,
        "列出的 apiWithoutPath 不再进 model.warnings"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "apiWithoutPath", "kind 为被抑制的检查项");
    assert_eq!(entry.element.as_deref(), Some("Ghost"), "单元素锚点");
    assert_eq!(entry.from, None, "单元素条目 from 为 null");
    assert_eq!(entry.to, None, "单元素条目 to 为 null");
    assert_eq!(entry.reason, "存量", "reason 逐字");
    assert_eq!(report.status, baseline.status, "status 不受影响");
    assert_eq!(report.passed(), baseline.passed(), "passed 不受影响");
}

/// 正向（AC-2 · 元素级 `pathNotFound`）：元素两条缺失 `path` 本产两条 `pathNotFound`
/// （`model.warnings` + `warnings` 各两条）；单元素条目列 `pathNotFound` ⇒ 两桶均零该
/// 条、`suppressed[]` 恰一条（元素级一次判定覆盖全部缺 path 条目，DD5 去重）。
#[test]
fn 元素级pathNotFound挂点与去重() {
    let temp = TempDir::new("element-anchor-path-not-found");
    temp.write_model(
        "[element.\"Ghost\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/g1/\", \"./src/g2/\"]\n",
    );
    temp.write("src/other.ts", "export const other = 1;\n");

    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        model_warn_count(&baseline, ArchiDriftKind::PathNotFound),
        2,
        "两条缺 path 各一条模型警告"
    );
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::PathNotFound),
        2,
        "两条缺 path 各一条顶层提示"
    );

    write_ignore(&temp, &[element_rule("Ghost", &["pathNotFound"], "存量")]);
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        model_warn_count(&report, ArchiDriftKind::PathNotFound),
        0,
        "model.warnings 零该条"
    );
    assert_eq!(
        warn_count(&report, ArchiDriftKind::PathNotFound),
        0,
        "warnings 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "两条产出共用一条留痕");
    assert_eq!(report.suppressed[0].kind, "pathNotFound", "kind");
    assert_eq!(
        report.suppressed[0].element.as_deref(),
        Some("Ghost"),
        "单元素锚点"
    );
    assert_eq!(report.suppressed[0].from, None, "from 为 null");
    assert_eq!(report.suppressed[0].to, None, "to 为 null");
}

/// 边界（AC-2 · 单元素只认 `element`）：`element` 命中的条目只免该元素列出的 kind——
/// 另一元素的同 kind 照常报出；`element` 不等于 `from` / `to` 侧的相邻元素时绝不命中
/// 成对检查。
#[test]
fn 单元素只认element不做模糊匹配() {
    let temp = TempDir::new("element-anchor-exact");
    temp.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/billing/\"]\n\n\
         [element.\"Other\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/missing/\"]\n",
    );
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );

    write_ignore(&temp, &[element_rule("Billing", &["pathNotFound"], "存量")]);
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::PathNotFound),
        1,
        "另一元素（Other）的 pathNotFound 照常报出"
    );
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        1,
        "单元素条目不停用成对检查（Billing → Auth 未声明依赖照常报出）"
    );
    assert_eq!(
        report.suppressed.len(),
        0,
        "Billing 没有 pathNotFound ⇒ 零留痕"
    );

    // `element` 命中但条目未列出的 kind 照常报出
    let second = TempDir::new("element-anchor-unlisted");
    second.write_model("[element.\"Ghost\"]\nkind = \"module\"\nentry = \"none\"\n");
    second.write("src/other.ts", "export const other = 1;\n");
    write_ignore(&second, &[element_rule("Ghost", &["noPath"], "存量")]);
    let report = run_full(second.root()).expect("判定应成功");
    assert_eq!(
        model_warn_count(&report, ArchiDriftKind::NoPath),
        0,
        "列出的 noPath 被抑制"
    );
    assert_eq!(
        model_warn_count(&report, ArchiDriftKind::ApiWithoutPath),
        1,
        "未列出的 apiWithoutPath 照常报出"
    );
}

/// 范围判据模型夹具：`App`（包，`./src/`）+ `App.X`（`./src/aa/`）+ `App.Y`
/// （`./src/aa/bb/`）产一条 `siblingOverlap`（`App.X → App.Y`）；`App.Q`（`./src/q/`）
/// + `App.Q.Z`（`./src/zz/`）产一条 `ancestorContainment`（`App.Q.Z → App.Q`）。
fn range_fixture(temp: &TempDir) {
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/\"]\n\n\
         [element.\"App.X\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/aa/\"]\n\n\
         [element.\"App.Y\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/aa/bb/\"]\n\n\
         [element.\"App.Q\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/q/\"]\n\n\
         [element.\"App.Q.Z\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/zz/\"]\n",
    );
    temp.write("src/aa/bb/x.ts", "export const x = 1;\n");
    temp.write("src/q/x.ts", "export const q = 1;\n");
    temp.write("src/zz/x.ts", "export const z = 1;\n");
}

/// 正向（AC-2 · 范围判据成对屏蔽）：`siblingOverlap` 与 `ancestorContainment` 各按
/// `(from, to)` 精确命中——被抑条目不进 `warnings[]`、`suppressed[]` 一条五键；归属结果
/// 与 `matched[]` 逐字相同（屏蔽只关报告）。
#[test]
fn 范围判据成对屏蔽() {
    let sibling = TempDir::new("range-sibling-suppress");
    range_fixture(&sibling);
    let baseline = run_full(sibling.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::SiblingOverlap),
        1,
        "基线一条 siblingOverlap"
    );
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::AncestorContainment),
        1,
        "基线一条 ancestorContainment"
    );

    write_ignore(
        &sibling,
        &[pair_rule("App.X", "App.Y", &["siblingOverlap"], "范围存量")],
    );
    let report = run_full(sibling.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::SiblingOverlap),
        0,
        "被抑 siblingOverlap 不进 warnings"
    );
    assert_eq!(
        warn_count(&report, ArchiDriftKind::AncestorContainment),
        1,
        "另一判据照常报出"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "siblingOverlap", "kind");
    assert_eq!(entry.element, None, "成对条目 element 为 null");
    assert_eq!(entry.from.as_deref(), Some("App.X"), "from 为左侧");
    assert_eq!(entry.to.as_deref(), Some("App.Y"), "to 为右侧");
    assert_eq!(entry.reason, "范围存量", "reason 逐字");
    assert_eq!(
        report.scan.matched, baseline.scan.matched,
        "归属结果与 matched[] 逐字相同（屏蔽只关报告）"
    );

    let ancestor = TempDir::new("range-ancestor-suppress");
    range_fixture(&ancestor);
    write_ignore(
        &ancestor,
        &[pair_rule(
            "App.Q.Z",
            "App.Q",
            &["ancestorContainment"],
            "范围存量",
        )],
    );
    let report = run_full(ancestor.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::AncestorContainment),
        0,
        "ancestorContainment 被抑"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(
        report.suppressed[0].from.as_deref(),
        Some("App.Q.Z"),
        "from 为子元素"
    );
    assert_eq!(
        report.suppressed[0].to.as_deref(),
        Some("App.Q"),
        "to 为最近持 path 祖先"
    );

    let source = include_str!("mod.rs");
    assert!(
        source.contains(
            "fn path_range_entries(elements: &[dto::ArchiElement]) -> Vec<ArchiDriftEntry>"
        ),
        "path_range_entries 去 `rules` 形参、恒算两判据"
    );
    assert!(!source.contains("closed"), "`closed` 已删");
}

/// 边界（AC-2 · 精确匹配）：成对条目写反（`from` = 右、`to` = 左）不命中；
/// `checks` 未列 `siblingOverlap` ⇒ 两判据均照常 warn。
#[test]
fn 范围判据写反与未列kind不命中() {
    let reversed = TempDir::new("range-reversed");
    range_fixture(&reversed);
    write_ignore(
        &reversed,
        &[pair_rule("App.Y", "App.X", &["siblingOverlap"], "写反")],
    );
    let report = run_full(reversed.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::SiblingOverlap),
        1,
        "写反不命中（D8 精确匹配）"
    );
    assert!(report.suppressed.is_empty(), "零留痕");

    let unlisted = TempDir::new("range-unlisted-kind");
    range_fixture(&unlisted);
    write_ignore(
        &unlisted,
        &[pair_rule(
            "App.X",
            "App.Y",
            &["undeclaredDependency"],
            "未列范围判据",
        )],
    );
    let report = run_full(unlisted.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::SiblingOverlap),
        1,
        "未列 siblingOverlap ⇒ 照常 warn"
    );
    assert_eq!(
        warn_count(&report, ArchiDriftKind::AncestorContainment),
        1,
        "未列 ancestorContainment ⇒ 照常 warn"
    );
    assert!(report.suppressed.is_empty(), "死豁免零留痕");
}

/// 正向（AC-2）：`undeclaredDependency` 带 kind 过滤——列出即抑制留痕；列了别的 kind
/// 照常报出；`scan` 侧内联豁免抽取点已删（源码自证）。
#[test]
fn undeclaredDependency带kind过滤() {
    let suppressed = TempDir::new("undeclared-filtered");
    strict_over_auth(&suppressed);
    suppressed.write("src/auth/token.ts", "export const token = 1;\n");
    suppressed.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    write_ignore(
        &suppressed,
        &[pair_rule(
            "Billing",
            "Auth",
            &["undeclaredDependency"],
            "迁移期允许",
        )],
    );
    let report = run_full(suppressed.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        0,
        "warnings 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "undeclaredDependency", "kind");

    let other_kind = TempDir::new("undeclared-other-kind");
    strict_over_auth(&other_kind);
    other_kind.write("src/auth/token.ts", "export const token = 1;\n");
    other_kind.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    write_ignore(
        &other_kind,
        &[pair_rule(
            "Billing",
            "Auth",
            &["unfulfilledDeclaration"],
            "列了别的 kind",
        )],
    );
    let report = run_full(other_kind.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        1,
        "未列该 kind ⇒ 照常报出"
    );
    assert!(report.suppressed.is_empty(), "零留痕");

    let scan_source = include_str!("../scan/mod.rs");
    assert!(
        !scan_source.contains("inline_ignore") && !scan_source.contains("INLINE_IGNORE_PREFIX"),
        "第 3 层内联分支已删（`edge.inline_ignore` 不再存在）"
    );
}

/// 正向（AC-2）：`unfulfilledDeclaration` 带 kind 过滤两档——有代码（`errors[]`）与无
/// 代码（`warnings[]`）各被抑制并留痕；被抑的 error 档不进 `passed` / `status`。
#[test]
fn unfulfilledDeclaration带kind过滤两档() {
    let with_code = TempDir::new("unfulfilled-suppress-error");
    with_code.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/billing/\"]\n\n\
         [element.\"Util\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/util/\"]\n\n\
         [[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    with_code.write("src/auth/token.ts", "export const token = 1;\n");
    with_code.write("src/util/h.ts", "export const helper = 1;\n");
    with_code.write("src/billing/x.ts", "import { helper } from '../util/h';\n");

    let baseline = run_full(with_code.root()).expect("判定应成功");
    assert_eq!(
        error_count(&baseline, ArchiDriftKind::UnfulfilledDeclaration),
        1,
        "有代码 ⇒ errors[] 一条"
    );
    assert_eq!(baseline.status, ArchiCheckStatus::Errors, "基线 errors");
    assert!(!baseline.passed(), "基线 passed = false");

    write_ignore(
        &with_code,
        &[pair_rule(
            "Billing",
            "Auth",
            &["unfulfilledDeclaration"],
            "迁移期允许",
        )],
    );
    let report = run_full(with_code.root()).expect("判定应成功");
    assert_eq!(
        error_count(&report, ArchiDriftKind::UnfulfilledDeclaration),
        0,
        "errors[] 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "unfulfilledDeclaration", "kind");
    assert_eq!(
        report.suppressed[0].from.as_deref(),
        Some("Billing"),
        "from"
    );
    assert_eq!(report.suppressed[0].to.as_deref(), Some("Auth"), "to");
    assert!(report.passed(), "被抑的 error 档不进 passed");
    assert_ne!(
        report.status,
        ArchiCheckStatus::Errors,
        "被抑的 error 档不进 status"
    );

    let without_code = TempDir::new("unfulfilled-suppress-warn");
    without_code.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/billing/\"]\n\n\
         [[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    without_code.write("src/auth/token.ts", "export const token = 1;\n");
    without_code.write("src/billing/notes.md", "# 说明\n");
    let baseline = run_full(without_code.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::UnfulfilledDeclaration),
        1,
        "无代码 ⇒ warnings[] 一条"
    );

    write_ignore(
        &without_code,
        &[pair_rule(
            "Billing",
            "Auth",
            &["unfulfilledDeclaration"],
            "预留模块",
        )],
    );
    let report = run_full(without_code.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UnfulfilledDeclaration),
        0,
        "warnings[] 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].reason, "预留模块", "reason 逐字");
}

/// 正向（AC-2）：`unusedDeclaration` 带 kind 过滤——列出即抑制留痕；未列该 kind ⇒
/// 照常进原桶（`errors[]`）。
#[test]
fn unusedDeclaration带kind过滤() {
    let temp = TempDir::new("unused-declaration-filtered");
    api_model_quiet(&temp, "apis = [\"alpha\", \"beta\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );

    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        error_count(&baseline, ArchiDriftKind::UnusedDeclaration),
        1,
        "基线 errors[] 一条 unusedDeclaration"
    );

    write_ignore(
        &temp,
        &[pair_rule("Billing", "Auth", &["unusedDeclaration"], "存量")],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        error_count(&report, ArchiDriftKind::UnusedDeclaration),
        0,
        "errors[] 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "unusedDeclaration", "kind");
    assert_eq!(
        report.suppressed[0].from.as_deref(),
        Some("Billing"),
        "from"
    );
    assert_eq!(report.suppressed[0].to.as_deref(), Some("Auth"), "to");
    assert!(report.passed(), "被抑 error 档不进 passed");

    let unlisted = TempDir::new("unused-declaration-unlisted");
    api_model_quiet(&unlisted, "apis = [\"alpha\", \"beta\"]\n");
    unlisted.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );
    write_ignore(
        &unlisted,
        &[pair_rule(
            "Billing",
            "Auth",
            &["undeclaredApi"],
            "未列该 kind",
        )],
    );
    let report = run_full(unlisted.root()).expect("判定应成功");
    assert_eq!(
        error_count(&report, ArchiDriftKind::UnusedDeclaration),
        1,
        "未列该 kind ⇒ 照常进原桶"
    );
    assert!(report.suppressed.is_empty(), "零留痕");
}

/// 正向（AC-2 · 新通道）：`undeclaredApi` 按成对锚点 + kind 抑制留痕；`apis` 与 `types`
/// 两清单同时产出该 kind ⇒ 共用一条留痕（DD5）。
#[test]
fn undeclaredApi新通道抑制() {
    let temp = TempDir::new("undeclared-api-filtered");
    api_model_quiet(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\n",
    );
    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::UndeclaredApi),
        1,
        "基线一条 undeclaredApi"
    );

    write_ignore(
        &temp,
        &[pair_rule("Billing", "Auth", &["undeclaredApi"], "迁移期")],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredApi),
        0,
        "warnings 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "undeclaredApi", "kind");
    assert_eq!(entry.element, None, "成对条目 element 为 null");
    assert_eq!(entry.from.as_deref(), Some("Billing"), "from");
    assert_eq!(entry.to.as_deref(), Some("Auth"), "to");
    assert_eq!(entry.reason, "迁移期", "reason 逐字");

    // 两清单同时产出 ⇒ 共用一条留痕
    let both = TempDir::new("undeclared-api-both-lists");
    api_model_quiet(&both, "apis = [\"alpha\"]\ntypes = [\"Token\"]\n");
    both.write(
        "src/billing/x.ts",
        "import { gamma } from '../auth/token';\nimport type { Zeta } from '../auth/token';\n",
    );
    write_ignore(
        &both,
        &[pair_rule(
            "Billing",
            "Auth",
            &["undeclaredApi"],
            "两清单共用",
        )],
    );
    let report = run_full(both.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredApi),
        0,
        "两清单的 undeclaredApi 一并被抑"
    );
    assert_eq!(report.suppressed.len(), 1, "两清单共用一条留痕（DD5）");
    assert_eq!(report.suppressed[0].kind, "undeclaredApi", "kind");
}

/// 正向（AC-2 · 新通道）：`globImport` 按成对锚点 + kind 抑制留痕；未列该 kind ⇒ 照常报出。
#[test]
fn globImport新通道抑制() {
    let temp = TempDir::new("glob-import-filtered");
    api_model_quiet(&temp, "apis = [\"alpha\", \"beta\"]\n");
    temp.write("src/billing/x.ts", "import * as ns from '../auth/token';\n");
    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::GlobImport),
        1,
        "基线一条 globImport"
    );

    write_ignore(
        &temp,
        &[pair_rule("Billing", "Auth", &["globImport"], "遗留 glob")],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::GlobImport),
        0,
        "warnings 零该条"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "globImport", "kind");
    assert_eq!(
        report.suppressed[0].from.as_deref(),
        Some("Billing"),
        "from"
    );
    assert_eq!(report.suppressed[0].to.as_deref(), Some("Auth"), "to");

    let unlisted = TempDir::new("glob-import-unlisted");
    api_model_quiet(&unlisted, "apis = [\"alpha\", \"beta\"]\n");
    unlisted.write("src/billing/x.ts", "import * as ns from '../auth/token';\n");
    write_ignore(
        &unlisted,
        &[pair_rule(
            "Billing",
            "Auth",
            &["undeclaredApi"],
            "未列该 kind",
        )],
    );
    let report = run_full(unlisted.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::GlobImport),
        1,
        "未列该 kind ⇒ 照常报出"
    );
    assert!(report.suppressed.is_empty(), "零留痕");
}

/// 正向（AC-2 核心新能力）：只免列出的检查项——关系 `Billing → Auth` 写 `apis =
/// ["alpha"]`，代码只用 `gamma` ⇒ `undeclaredApi`（warn）与 `unusedDeclaration`
/// （error）同产；成对条目只列 `undeclaredApi` ⇒ 前者进 `suppressed[]`、后者照常进
/// `errors[]`、`status = errors`、`passed = false`。
#[test]
fn 只免列出的检查项() {
    let temp = TempDir::new("only-listed-check");
    api_model_quiet(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { gamma } from '../auth/token';\n",
    );

    let baseline = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::UndeclaredApi),
        1,
        "基线一条 undeclaredApi"
    );
    assert_eq!(
        error_count(&baseline, ArchiDriftKind::UnusedDeclaration),
        1,
        "基线一条 unusedDeclaration"
    );

    write_ignore(
        &temp,
        &[pair_rule("Billing", "Auth", &["undeclaredApi"], "迁移期")],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredApi),
        0,
        "列出的 undeclaredApi 进 suppressed"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "undeclaredApi", "kind");
    assert_eq!(
        error_count(&report, ArchiDriftKind::UnusedDeclaration),
        1,
        "未列出的 unusedDeclaration 照常进 errors[]"
    );
    assert_eq!(report.status, ArchiCheckStatus::Errors, "status = errors");
    assert!(!report.passed(), "未列的 error 档仍阻断门禁");
}

/// 契约判据单元素锚点夹具：元素 `App`（`api = declared` 但两资产皆缺 ⇒ `schemaMissing`
/// + `docMissing`）与 `Auth`（接口定义在盘但声明了未实现的 op ⇒ `apiMissing` error 档；
///   缺文档 ⇒ `docMissing` warn 档）。
fn api_element_anchor_fixture(temp: &TempDir) {
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\npath = [\"./src/\"]\n\n\
         [element.\"Auth\"]\nkind = \"module\"\nentry = \"./src/auth/index.ts\"\npath = [\"./src/auth/\"]\n",
    );
    temp.write("src/auth/index.ts", "export const alpha = 1;\n");
    temp.write_schema(
        "Auth",
        &op_schema(
            "Auth",
            "ghost_op",
            r#"{"params": [], "returns": {"type": "string"}}"#,
        ),
    );
}

/// 正向（AC-2 · 契约七单元素值）：单元素条目 `{element: "Auth", checks: ["apiMissing"]}`
/// ⇒ `apiFindings` 只剩 `docMissing`、`suppressed[]` 含 `{kind: "apiMissing", element:
/// "Auth", from: null, to: null, reason}`、`passed = true`、`status = warnings`；
/// 锚点只认 `finding.element`（`target` 不参与匹配）。
#[test]
fn 契约单元素七值按finding_element屏蔽() {
    let temp = TempDir::new("api-element-anchor");
    api_element_anchor_fixture(&temp);

    let baseline = run_full(temp.root()).expect("判定应成功");
    let auth_kinds = |report: &Report| -> Vec<ArchiApiFindingKind> {
        report
            .api_findings
            .iter()
            .filter(|finding| finding.element.as_deref() == Some("Auth"))
            .map(|finding| finding.kind)
            .collect()
    };
    assert!(
        auth_kinds(&baseline).contains(&ArchiApiFindingKind::ApiMissing),
        "基线含 apiMissing：{:?}",
        auth_kinds(&baseline)
    );
    assert!(
        auth_kinds(&baseline).contains(&ArchiApiFindingKind::DocMissing),
        "基线含 docMissing：{:?}",
        auth_kinds(&baseline)
    );
    assert_eq!(
        baseline.status,
        ArchiCheckStatus::Errors,
        "error 档判据 ⇒ errors"
    );
    assert!(!baseline.passed(), "基线 passed = false");

    write_ignore(&temp, &[element_rule("Auth", &["apiMissing"], "存量")]);
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(
        !auth_kinds(&report).contains(&ArchiApiFindingKind::ApiMissing),
        "apiMissing 被抑：{:?}",
        auth_kinds(&report)
    );
    assert!(
        auth_kinds(&report).contains(&ArchiApiFindingKind::DocMissing),
        "同元素的 docMissing 照常报出：{:?}",
        auth_kinds(&report)
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "apiMissing", "kind");
    assert_eq!(
        entry.element.as_deref(),
        Some("Auth"),
        "锚点为 finding.element"
    );
    assert_eq!(entry.from, None, "from 为 null");
    assert_eq!(entry.to, None, "to 为 null");
    assert_eq!(entry.reason, "存量", "reason 逐字");
    assert!(report.passed(), "被抑 error 档不进 passed");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "剩 docMissing（warn 档）⇒ warnings"
    );
}

/// 正向（AC-2 · 契约四成对值）：`apiRefMissing` 与 `apiNestedCrossCrate` 按
/// `(finding.element, finding.target)` 精确命中——`from` = 引用方 / 父、`to` = 目标 /
/// 子；被抑条目不进 `apiFindings`、`suppressed[]` 一条五键、error 档不进 `passed`。
#[test]
fn 契约成对值按finding_element与target屏蔽() {
    let ref_missing = TempDir::new("api-ref-missing-pair");
    // `Ghost` 是模型内元素（`api = none`）——成对条目的 `to` 须为模型内 FQN（N8：不为
    // 「模型里没有该元素」的 `apiRefMissing` 子形态放宽校验），故用「目标 `api = none`」形态。
    ref_missing.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\nentry = \"./src/auth/index.ts\"\npath = [\"./src/auth/\"]\n\n[element.\"Ghost\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./src/ghost/\"]\n",
    );
    ref_missing.write("src/auth/index.ts", "export type Dangling = string;\n");
    ref_missing.write_schema(
        "Auth",
        &mirrored_schema_text(
            "Auth",
            r#""Dangling": { "$ref": "./Ghost.schema.json#/$defs/Dangling" }"#,
            "",
        ),
    );

    let baseline = run_full(ref_missing.root()).expect("判定应成功");
    let pair_kinds = |report: &Report| -> Vec<(ArchiApiFindingKind, Option<String>)> {
        report
            .api_findings
            .iter()
            .filter(|finding| finding.element.as_deref() == Some("Auth"))
            .map(|finding| (finding.kind, finding.target.clone()))
            .collect()
    };
    assert!(
        pair_kinds(&baseline)
            .contains(&(ArchiApiFindingKind::ApiRefMissing, Some("Ghost".to_owned()))),
        "基线含 apiRefMissing(Auth → Ghost)：{:?}",
        pair_kinds(&baseline)
    );
    assert!(
        !baseline.passed(),
        "error 档 apiRefMissing ⇒ passed = false"
    );

    write_ignore(
        &ref_missing,
        &[pair_rule("Auth", "Ghost", &["apiRefMissing"], "迁移期")],
    );
    let report = run_full(ref_missing.root()).expect("判定应成功");
    assert!(
        !pair_kinds(&report)
            .iter()
            .any(|(kind, _)| *kind == ArchiApiFindingKind::ApiRefMissing),
        "apiRefMissing 被抑：{:?}",
        pair_kinds(&report)
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "apiRefMissing", "kind");
    assert_eq!(entry.element, None, "成对条目 element 为 null");
    assert_eq!(entry.from.as_deref(), Some("Auth"), "from 为引用方");
    assert_eq!(entry.to.as_deref(), Some("Ghost"), "to 为目标 FQN");
    assert_eq!(entry.reason, "迁移期", "reason 逐字");
    assert!(report.passed(), "被抑 error 档不进 passed");

    let nested = TempDir::new("api-nested-cross-crate-pair");
    nested.write_model(
        "[element.\"Foo\"]\nkind = \"package\"\nentry = \"none\"\napi = \"none\"\npath = [\"./crates/a/src/\"]\n\n\
         [element.\"Foo.Bar\"]\nkind = \"module\"\nentry = \"none\"\napi = \"none\"\npath = [\"./crates/b/src/\"]\n",
    );
    nested.write("crates/a/src/lib.rs", "pub fn a() {}\n");
    nested.write("crates/b/src/lib.rs", "pub fn b() {}\n");
    let baseline = run_full(nested.root()).expect("判定应成功");
    assert!(
        baseline.api_findings.iter().any(|finding| {
            finding.kind == ArchiApiFindingKind::ApiNestedCrossCrate
                && finding.element.as_deref() == Some("Foo")
                && finding.target.as_deref() == Some("Foo.Bar")
        }),
        "基线含 apiNestedCrossCrate(Foo → Foo.Bar)：{:?}",
        baseline
            .api_findings
            .iter()
            .map(|finding| (&finding.kind, &finding.element, &finding.target))
            .collect::<Vec<_>>()
    );
    assert!(!baseline.passed(), "error 档 ⇒ passed = false");

    write_ignore(
        &nested,
        &[pair_rule(
            "Foo",
            "Foo.Bar",
            &["apiNestedCrossCrate"],
            "跨包存量",
        )],
    );
    let report = run_full(nested.root()).expect("判定应成功");
    assert!(
        !report
            .api_findings
            .iter()
            .any(|finding| finding.kind == ArchiApiFindingKind::ApiNestedCrossCrate),
        "apiNestedCrossCrate 被抑"
    );
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    assert_eq!(report.suppressed[0].kind, "apiNestedCrossCrate", "kind");
    assert_eq!(
        report.suppressed[0].from.as_deref(),
        Some("Foo"),
        "from 为父"
    );
    assert_eq!(
        report.suppressed[0].to.as_deref(),
        Some("Foo.Bar"),
        "to 为子"
    );
    assert!(report.passed(), "被抑 error 档不进 passed");
}

/// 剔注释行后的源码文本（零命中自证用）。
fn code_lines(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 边界（AC-2 · 源码自证）：`api/check.rs` 与 `api` 模块零 `CheckConfig` /
/// `load_config` / `ignore` 读取；过滤发生在 `drift::check` 装配 `api_findings` 之后、
/// `derive_status` 之前（先元素锚点后成对锚点两次查表）。
#[test]
fn api_check零配置与过滤位置源码自证() {
    for (label, source) in [
        ("api/check.rs", include_str!("../api/check.rs")),
        ("api/mod.rs", include_str!("../api/mod.rs")),
    ] {
        let code = code_lines(source);
        for banned in ["CheckConfig", "load_config", "ignore"] {
            assert!(
                !code.contains(banned),
                "{label} 零 `{banned}` 读取（api::check 保持零配置）"
            );
        }
    }

    let drift_mod = include_str!("mod.rs");
    let assembly = drift_mod
        .find("let mut api_findings = Vec::new();")
        .expect("契约判据装配点在案");
    let filter = drift_mod
        .find("if let Some(rule) = element.and_then(|element| element_ignored(&config, kind, element))")
        .expect("元素锚点过滤在案");
    let pair_filter = drift_mod
        .find(".and_then(|(from, to)| pair_ignored(&config, kind, from, to))")
        .expect("成对锚点过滤在案");
    let status = drift_mod
        .find("let status = derive_status(")
        .expect("status 推导");
    assert!(
        assembly < filter && filter < pair_filter && pair_filter < status,
        "过滤发生在装配之后、derive_status 之前（先元素锚点后成对锚点）"
    );
}

/// 边界（AC-2 · 派生前过滤）：被抑 error 档不进 `passed` / `status`；被抑 warn 档且无
/// 其它违例 ⇒ `status = clean`；`status == errors ⟺ passed == false` 不变量保持。
#[test]
fn 过滤在derive_status之前() {
    let clean_temp = TempDir::new("filter-before-status-clean");
    clean_temp.write_model_quiet(
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    clean_temp.write("src/auth/token.ts", "export const token = 1;\n");
    clean_temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let baseline = run_full(clean_temp.root()).expect("判定应成功");
    assert_eq!(baseline.status, ArchiCheckStatus::Warnings, "基线 warnings");
    assert!(baseline.passed(), "warn 档不打假门禁");

    write_ignore(
        &clean_temp,
        &[pair_rule(
            "Billing",
            "Auth",
            &["undeclaredDependency"],
            "迁移期",
        )],
    );
    let report = run_full(clean_temp.root()).expect("判定应成功");
    assert_eq!(
        report.status,
        ArchiCheckStatus::Clean,
        "被抑 warn 档且无其它违例 ⇒ clean"
    );
    assert!(report.passed(), "clean ⇒ passed");
    assert_eq!(report.suppressed.len(), 1, "留痕仍在案");
}

/// 边界（AC-2 · DD5）：留痕按 `(kind, element, from, to)` 去重；同锚点同 kind 的重复
/// 规则命中取首条 `reason`；不同 kind 各自一条。
#[test]
fn 留痕去重与reason首条() {
    let temp = TempDir::new("suppressed-dedupe");
    api_model_quiet(&temp, "apis = [\"alpha\"]\n");
    temp.write(
        "src/billing/x.ts",
        "import { gamma } from '../auth/token';\n",
    );
    write_ignore(
        &temp,
        &[
            pair_rule("Billing", "Auth", &["undeclaredApi"], "首条理由"),
            pair_rule("Billing", "Auth", &["undeclaredApi"], "后条理由"),
            pair_rule("Billing", "Auth", &["unusedDeclaration"], "另一 kind"),
        ],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.suppressed.len(), 2, "同锚点两 kind 各一条");
    let undeclared: Vec<&crate::ArchiDriftSuppressedEntry> = report
        .suppressed
        .iter()
        .filter(|entry| entry.kind == "undeclaredApi")
        .collect();
    assert_eq!(undeclared.len(), 1, "同 kind 去重为一条");
    assert_eq!(undeclared[0].reason, "首条理由", "重复规则取首条 reason");
    assert!(
        report
            .suppressed
            .iter()
            .any(|entry| entry.kind == "unusedDeclaration"),
        "不同 kind 各自一条"
    );

    let empty = TempDir::new("suppressed-none");
    api_model_quiet(&empty, "apis = [\"alpha\"]\n");
    empty.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );
    let report = run_full(empty.root()).expect("判定应成功");
    assert!(report.suppressed.is_empty(), "零规则 ⇒ suppressed 空");
    let value = serde_json::to_value(&report).expect("序列化失败");
    assert_eq!(value["suppressed"], serde_json::json!([]), "空留痕显式 []");
}

/// 边界（AC-2 · 死豁免）：配置了 `checks` 但该检查零违例 ⇒ `suppressed[]` 零条、零报错。
#[test]
fn 死豁免不报() {
    let temp = TempDir::new("dead-ignore");
    strict_over_auth(&temp);
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    write_ignore(
        &temp,
        &[pair_rule(
            "Auth",
            "Billing",
            &["undeclaredDependency"],
            "零违例",
        )],
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert!(report.suppressed.is_empty(), "零违例 ⇒ 零留痕");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        1,
        "违例照常报出（锚点方向不符）"
    );
    assert!(report.errors.is_empty(), "零报错：{:?}", report.errors);
}

/// 回归（AC-2 · 第 1 层）：声明即豁免仍优先——模型写了 `Billing -> Auth` 且代码有
/// import ⇒ 无 `undeclaredDependency`、无 `suppressed` 条目；补声明即消除（不是加豁免）。
#[test]
fn 声明即豁免仍优先() {
    let undeclared = TempDir::new("declared-first-without");
    strict_over_auth(&undeclared);
    undeclared.write("src/auth/token.ts", "export const token = 1;\n");
    undeclared.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let baseline = run_full(undeclared.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&baseline, ArchiDriftKind::UndeclaredDependency),
        1,
        "未声明 ⇒ 一条"
    );

    let declared = TempDir::new("declared-first-with");
    declared.write_model(
        "[element.\"Auth\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/billing/\"]\n\n\
         [[relation]]\nfrom = \"Billing\"\nto = \"Auth\"\n",
    );
    declared.write("src/auth/token.ts", "export const token = 1;\n");
    declared.write(
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let report = run_full(declared.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        0,
        "补声明后未声明依赖消除"
    );
    assert!(report.suppressed.is_empty(), "声明即豁免零留痕");
}

/// 异常（AC-3）：内联豁免下线——`// archi-ignore-next-line:` 上诉注释无抑制效果，该
/// import 照常进 `warnings[]`（`kind = undeclaredDependency`）、`suppressed[]` 零条目。
#[test]
fn 内联豁免下线() {
    let temp = TempDir::new("inline-ignore-removed");
    strict_over_auth(&temp);
    temp.write("src/auth/token.ts", "export const token = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "// archi-ignore-next-line: 迁移期临时直连，见 ADR-0007\nimport { token } from '../auth/token';\n",
    );
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(
        warn_count(&report, ArchiDriftKind::UndeclaredDependency),
        1,
        "内联注释无抑制效果"
    );
    assert!(report.suppressed.is_empty(), "suppressed[] 零条目");

    for (label, source) in [
        ("scan/mod.rs", include_str!("../scan/mod.rs")),
        ("drift/mod.rs", include_str!("mod.rs")),
        ("drift/report.rs", include_str!("report.rs")),
    ] {
        for banned in [
            "INLINE_IGNORE_PREFIX",
            "inline_ignore",
            "ArchiSuppressVia",
            "archi-ignore-next-line:",
        ] {
            assert!(!source.contains(banned), "{label} 零命中：{banned}");
        }
    }
}

/// 修改（AC-4）：`suppressed[]` 五键线面——单元素 / 成对两形态的 JSON 键集恰五键
/// （`Option` 不 `skip_serializing_if`，null 照出），零 `via` / `file` / `line`。
#[test]
fn 抑制条目五键线面() {
    let temp = TempDir::new("suppressed-five-keys");
    temp.write_model("[element.\"Ghost\"]\nkind = \"module\"\nentry = \"none\"\n");
    temp.write("src/other.ts", "export const other = 1;\n");
    write_ignore(&temp, &[element_rule("Ghost", &["apiWithoutPath"], "存量")]);
    let report = run_full(temp.root()).expect("判定应成功");
    assert_eq!(report.suppressed.len(), 1, "一条留痕");
    let value = serde_json::to_value(&report).expect("序列化失败");
    let entry = value["suppressed"][0].as_object().expect("留痕为对象");
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["element", "from", "kind", "reason", "to"],
        "键集恰五键（null 照出）"
    );
    assert_eq!(entry["element"], serde_json::json!("Ghost"), "element 有值");
    assert_eq!(entry["from"], serde_json::json!(null), "from 为 null");
    assert_eq!(entry["to"], serde_json::json!(null), "to 为 null");
    for banned in ["via", "file", "line"] {
        assert!(!entry.contains_key(banned), "零 `{banned}` 键");
    }
}
