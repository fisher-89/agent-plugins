//! `relation`（单条关系的按需事实取样）的单元测试：模型面（声明 / 声明行）→
//! 事实面（只扫 `from` 元素 `path` 下的源文件）→ 两桶（调 `drift::api_buckets`
//! 同一纯函数）→ 命中点，以及四条纪律（零写盘 / 零缓存 / 零报告 / 单一求差）。
//!
//! 零 mock：真实 std 自建 `TempDir`（`graph/model/*.toml` + 两族元素源文件 + 架构域
//! `config.json`）+ 真实 `dto::load` / `scan::scan` / `drift::api_buckets`；`CancelFlag`
//! 用真实 `never()`。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::cancel::CancelFlag;
use foundation::layout::archi_config_path;

use crate::drift::report::ArchiDriftOccurrence;

use super::edge_facts;

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-relation-test-{}-{}-{}",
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

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }

    fn write_model(&self, content: &str) {
        for (fqn, body) in split_model_source(content) {
            write_element_model(&self.0, &fqn, &body);
        }
    }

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
// 夹具
// ---------------------------------------------------------------------------

/// 单关系模型（`Billing → Auth`，`apis` 由入参给出；两元素各持源目录）。
fn model(apis: &str) -> String {
    format!(
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
            "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n",
            "[[relation]]\nfrom = \"App.Billing\"\nto = \"App.Auth\"\n{apis}",
        ),
        apis = apis
    )
}

/// 健康盘：`apis = ["alpha", "beta"]`，from 侧引入 `alpha` / `beta` / `gamma`。
fn healthy(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(&model("apis = [\"alpha\", \"beta\"]\n"));
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;\nexport const beta = 2;\nexport const gamma = 3;\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import { alpha, beta, gamma } from '../auth/token';\n",
    );
    temp
}

/// 命中点三元组（`(file, line, specifier)`，便于逐条对拍）。
fn occurrences(entries: &[ArchiDriftOccurrence]) -> Vec<(String, u32, Option<String>)> {
    entries
        .iter()
        .map(|entry| (entry.file.clone(), entry.line, entry.specifier.clone()))
        .collect()
}

/// 事实面命中点的同形三元组（`TraceOccurrence` 的 `line` 为 `i64`，按 `u32` 归一后
/// 与 [`occurrences`] 逐条可比）。
fn fact_occurrences(entries: &[crate::TraceOccurrence]) -> Vec<(String, u32, Option<String>)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.file.clone(),
                entry.line as u32,
                entry.specifier.clone(),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 模型面
// ---------------------------------------------------------------------------

/// 正向：健康盘 → 声明清单按原文、事实名并集去重、两桶按 `api_buckets` 求差。
#[test]
fn 健康盘模型面与两桶() {
    let temp = healthy("healthy");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.clone().expect("关系已声明");
    assert_eq!(
        declared.apis,
        vec!["alpha".to_owned(), "beta".to_owned()],
        "声明清单按模型原文"
    );
    assert_eq!(
        facts.used,
        vec!["alpha".to_owned(), "beta".to_owned(), "gamma".to_owned()],
        "事实名并集去重 + 字典序"
    );
    assert_eq!(
        facts.used_not_declared,
        vec!["gamma".to_owned()],
        "用了没声明"
    );
    assert!(facts.declared_not_used.is_empty(), "无声明没用项");
}

/// 正向：`modelFile` / `modelLine` 指向该关系声明所在文件与 `from` 键行（可点开定位）。
#[test]
fn 模型行号指向关系声明() {
    let temp = healthy("model-line");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.expect("关系已声明");
    assert_eq!(
        declared.model_file, ".dev-team/architecture/models/App/Billing.toml",
        "modelFile 为仓相对声明文件（该关系的 `from` 元素文件）"
    );
    // 期望行号取自该元素自己的文件（`from` 关系的落点即 `from` 元素文件）
    let source = split_model_source(&model("apis = [\"alpha\", \"beta\"]\n"))
        .into_iter()
        .find(|(fqn, _)| fqn == "App.Billing")
        .map(|(_, body)| body)
        .expect("App.Billing 元素文件在案");
    let expected = source
        .lines()
        .position(|line| line.contains("from = \"App.Billing\""))
        .expect("源码含 from 键") as u32
        + 1;
    assert_eq!(
        declared.model_line as u32, expected,
        "modelLine = from 键行"
    );
}

/// 正向：`description` 透传——有 `desc` → 原文；无 `desc` → `null`。
#[test]
fn 说明透传两态() {
    for (tail, expected) in [
        ("desc = \"计费调用认证\"\n", Some("计费调用认证")),
        ("", None),
    ] {
        let temp = TempDir::new("description");
        temp.write_model(&format!(
            concat!(
                "[element.\"App\"]\nkind = \"package\"\n\n",
                "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
                "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n",
                "[[relation]]\nfrom = \"App.Billing\"\nto = \"App.Auth\"\n{}",
            ),
            tail
        ));
        temp.write("src/billing/x.ts", "export const local = 1;\n");
        let root = temp.root().to_string_lossy().into_owned();
        let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
        let declared = facts.declared.expect("关系已声明");
        assert_eq!(
            declared.description.as_deref(),
            expected,
            "{tail:?} 透传两态"
        );
    }
}

/// 边界：`apis` 省略 → `declared = []`、`declaredNotUsed = []`，事实面照出 `used`。
#[test]
fn 省略apis仍出事实() {
    let temp = TempDir::new("apis-absent");
    temp.write_model(&model(""));
    temp.write("src/auth/token.ts", "export const alpha = 1;\n");
    temp.write(
        "src/billing/x.ts",
        "import { alpha } from '../auth/token';\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.clone().expect("关系已声明");
    assert!(
        declared.apis.is_empty() && declared.types.is_empty(),
        "未声明 API / 类型粒度"
    );
    assert_eq!(facts.used, vec!["alpha".to_owned()], "事实面照出 used");
    assert_eq!(
        facts.used_not_declared,
        vec!["alpha".to_owned()],
        "两桶仍走同一纯函数（声明面为空 ⇒ 全部事实名落在 used ∖ declared）"
    );
    assert!(
        facts.declared_not_used.is_empty(),
        "声明面为空 ⇒ 声明没用桶恒空"
    );
}

/// 边界：`occurrences` 逐条含 `file` / `line` / `specifier` / `typeOnly`，按 file / line
/// 排序，同文件多行不聚合。
#[test]
fn 命中点逐条排序() {
    let temp = TempDir::new("occurrences");
    temp.write_model(&model("apis = [\"alpha\"]\n"));
    temp.write("src/auth/token.ts", "export const alpha = 1;\n");
    temp.write(
        "src/billing/b.ts",
        "import { alpha } from '../auth/token';\n",
    );
    temp.write(
        "src/billing/a.ts",
        "export const local = 1;\nimport { alpha } from '../auth/token';\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert_eq!(
        fact_occurrences(&facts.occurrences),
        vec![
            (
                "src/billing/a.ts".to_owned(),
                2,
                Some("../auth/token".to_owned())
            ),
            (
                "src/billing/b.ts".to_owned(),
                1,
                Some("../auth/token".to_owned())
            ),
        ],
        "按 file 再 line 排序、同文件多行不聚合"
    );
}

/// 边界：`apis` 含乱序多名 → `declared` 按模型原文序出线（求差在纯函数内做归一）。
#[test]
fn 声明清单原文序() {
    let temp = TempDir::new("declared-order");
    temp.write_model(&model("apis = [\"Session\", \"AgentInput\"]\n"));
    temp.write(
        "src/auth/token.ts",
        "export const AgentInput = 1;\nexport const Session = 2;\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import { AgentInput, Session } from '../auth/token';\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.clone().expect("关系已声明");
    assert_eq!(
        declared.apis,
        vec!["Session".to_owned(), "AgentInput".to_owned()],
        "apis 保模型原文序"
    );
    assert_eq!(
        facts.used,
        vec!["AgentInput".to_owned(), "Session".to_owned()],
        "used 恒字典序"
    );
    assert!(facts.used_not_declared.is_empty(), "同一集合 ⇒ 空桶");
    assert!(facts.declared_not_used.is_empty(), "同一集合 ⇒ 空桶");
}

/// 正向：名字不可枚举（`import * as`）⇒ `nameBlind = true` 且 `declaredNotUsed` 留空——
/// glob 可能满足任一导出名，该桶在事实上不可判；消费方据 `nameBlind` 读到「看不见」，
/// MUST NOT 把它读成「声明没用」。
#[test]
fn 名字不可枚举时声明未用不可判() {
    let temp = TempDir::new("name-blind");
    temp.write_model(&model(
        "apis = [\"alpha\"]
",
    ));
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;
export const beta = 2;
",
    );
    temp.write(
        "src/billing/x.ts",
        "import * as auth from '../auth/token';
",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert!(facts.name_blind, "namespace import ⇒ 名字不可枚举");
    assert!(facts.used.is_empty(), "namespace import 不产可枚举名字");
    assert!(
        facts.declared_not_used.is_empty(),
        "glob 可能用到任一导出名 ⇒ `declared ∖ used` 不可判，留空而非点名「没用」：{:?}",
        facts.declared_not_used
    );
    let Some(declared) = facts.declared else {
        panic!("关系已声明 ⇒ declared 非空");
    };
    assert_eq!(declared.apis, vec!["alpha".to_owned()], "声明面照读原文");
}

/// 正向：对账按消费侧种类严格匹配——`import type` 的类型名落 `types` 桶；值 import
/// 的名字必须由 `apis` 兑现。两桶是严格种类桶的并集。
#[test]
fn types并入对账清单() {
    let temp = TempDir::new("types-union");
    temp.write_model(&model("apis = [\"alpha\"]\ntypes = [\"Token\"]\n"));
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;\nexport const Token = 2;\nexport const gamma = 3;\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import { alpha, gamma } from '../auth/token';\nimport type { Token } from '../auth/token';\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.clone().expect("关系已声明");
    assert_eq!(declared.apis, vec!["alpha".to_owned()], "apis 原文序");
    assert_eq!(declared.types, vec!["Token".to_owned()], "types 原文序");
    assert_eq!(
        facts.used,
        vec!["Token".to_owned(), "alpha".to_owned(), "gamma".to_owned()],
        "used 恒字典序"
    );
    assert_eq!(
        facts.used_not_declared,
        vec!["gamma".to_owned()],
        "types 中的名字不再被误报为用了没声明"
    );
    assert!(facts.declared_not_used.is_empty(), "声明全部出现");
}

/// 正向：纯 `types` 边按 `import type` 照出事实面（面板的取数前置不再是 `apis` 非空）。
#[test]
fn 纯types边照出事实面() {
    let temp = TempDir::new("types-only");
    temp.write_model(&model("types = [\"Token\"]\n"));
    temp.write(
        "src/auth/token.ts",
        "export const Token = 1;\nexport const gamma = 2;\n",
    );
    temp.write(
        "src/billing/x.ts",
        "import type { Token } from '../auth/token';\nimport { gamma } from '../auth/token';\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let declared = facts.declared.clone().expect("关系已声明");
    assert_eq!(
        declared.types,
        vec!["Token".to_owned()],
        "纯 types 的声明清单"
    );
    assert!(declared.apis.is_empty(), "apis 为空");
    assert_eq!(
        facts.used,
        vec!["Token".to_owned(), "gamma".to_owned()],
        "事实面照出"
    );
    assert_eq!(
        facts.used_not_declared,
        vec!["gamma".to_owned()],
        "清单外名字仍进桶"
    );
    assert!(facts.declared_not_used.is_empty(), "同一集合 ⇒ 空桶");
}

/// 边界：纯 `types` 边零源文件 → `declaredNotUsed` = 全部类型名（与 `apis` 同权）。
#[test]
fn 纯types声明没用照出() {
    let temp = TempDir::new("types-unused");
    temp.write_model(&model("types = [\"Token\", \"Session\"]\n"));
    temp.write("src/billing/.keep", "占位\n");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert!(facts.used.is_empty(), "零源文件 ⇒ 零事实名");
    assert_eq!(
        facts.declared_not_used,
        vec!["Session".to_owned(), "Token".to_owned()],
        "类型声明未出现（字典序）"
    );
}

/// 边界：模型值面违例（`apis = [""]` / 重复名）→ `Err`（`invalidValue` 文案，模型整体
/// 停摆）。
#[test]
fn 模型值面违例即err() {
    for apis in ["apis = [\"\"]\n", "apis = [\"A\", \"A\"]\n"] {
        let temp = TempDir::new("invalid-apis");
        temp.write_model(&model(apis));
        temp.write("src/billing/x.ts", "export const local = 1;\n");
        let root = temp.root().to_string_lossy().into_owned();
        let error = edge_facts(&root, "App.Billing", "App.Auth").expect_err("值面违例必须 Err");
        assert!(error.contains("模型结构错"), "{apis:?} 走诊断文案：{error}");
        assert!(error.contains("invalidValue"), "诊断种类在文案内：{error}");
    }
}

/// 异常：结构诊断非空（坏模型）→ `Err` 走 `diagnostics_error` 同一文案（零部分详情）。
#[test]
fn 坏模型走诊断文案() {
    let temp = TempDir::new("broken-model");
    temp.write_model(concat!(
        "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
        "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Legacy\"\napis = [\"A\"]\n",
    ));
    let root = temp.root().to_string_lossy().into_owned();
    let error = edge_facts(&root, "App.Auth", "App.Legacy").expect_err("坏模型必须 Err");
    assert_eq!(
        error,
        crate::dto::diagnostics_error(&crate::dto::load(temp.root()).diagnostics),
        "与诊断文案单点逐字相同"
    );
}

/// 异常：模型目录缺席（零元素零关系）→ `Err`（计数 0 的文案）。
#[test]
fn 模型目录缺席即err() {
    let temp = TempDir::new("no-model");
    temp.write("src/a.ts", "export const a = 1;\n");
    let root = temp.root().to_string_lossy().into_owned();
    let error = edge_facts(&root, "App.Auth", "App.Billing").expect_err("无模型必须 Err");
    assert!(error.contains("0 个元素"), "文案含元素计数：{error}");
}

// ---------------------------------------------------------------------------
// 事实面
// ---------------------------------------------------------------------------

/// 正向：定向扫描只覆盖 `from` 元素 `path` 下文件——`to` 侧文件的反向 import 不计入
/// `used`。
#[test]
fn 只扫from侧文件() {
    let temp = healthy("from-side-only");
    temp.write(
        "src/auth/token.ts",
        "export const alpha = 1;\nexport const beta = 2;\nexport const gamma = 3;\n",
    );
    temp.write(
        "src/auth/reverse.ts",
        "import { zeta } from '../billing/x';\nexport const zeta = 4;\n",
    );
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert!(
        !facts.used.iter().any(|name| name == "zeta"),
        "to 侧的反向 import 不计入 used：{:?}",
        facts.used
    );
    assert!(
        facts
            .occurrences
            .iter()
            .all(|entry| entry.file.starts_with("src/billing/")),
        "命中点只在 from 侧文件：{:?}",
        fact_occurrences(&facts.occurrences)
    );
}

/// 边界：`from` 侧零源文件（`path` 指向空目录）→ `used = []`、`occurrences = []`、
/// `declaredNotUsed` = 全部声明名。
#[test]
fn from侧零源文件() {
    let temp = TempDir::new("from-side-empty");
    temp.write_model(&model("apis = [\"alpha\", \"beta\"]\n"));
    temp.write("src/billing/.keep", "占位\n");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert!(facts.used.is_empty(), "零源文件 ⇒ 零事实名");
    assert!(facts.occurrences.is_empty(), "零命中点");
    assert_eq!(
        facts.declared_not_used,
        vec!["alpha".to_owned(), "beta".to_owned()],
        "声明全未出现（字典序）"
    );
}

/// 异常：`from` 元素 `path` 指向**不存在**的目录 → 空白名单（零 panic）、`used = []`、
/// `occurrences = []`、`declaredNotUsed` = 全部声明名（`path` 缺席不是错误）。
#[test]
fn from侧path指向不存在目录() {
    let temp = TempDir::new("from-side-missing-path");
    temp.write_model(concat!(
        "[element.\"App\"]\nkind = \"package\"\n\n",
        "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
        "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/absent/\"]\n\n",
        "[[relation]]\nfrom = \"App.Billing\"\nto = \"App.Auth\"\napis = [\"alpha\", \"beta\"]\n",
    ));
    temp.write("src/auth/token.ts", "export const alpha = 1;\n");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("路径不存在不构成错误");
    assert!(facts.used.is_empty(), "空白名单 ⇒ 零事实名");
    assert!(facts.occurrences.is_empty(), "零命中点");
    assert_eq!(
        facts.declared_not_used,
        vec!["alpha".to_owned(), "beta".to_owned()],
        "声明全未出现（字典序）"
    );
}

/// 边界：名字取不出的形态（`export *` / `import default`）→ 不产假名（`used` 少该名，
/// `declaredNotUsed` 侧如实呈现）。
#[test]
fn 名字取不出不产假名() {
    let temp = TempDir::new("nameless");
    temp.write_model(&model("apis = [\"alpha\"]\n"));
    temp.write("src/auth/token.ts", "export const alpha = 1;\n");
    temp.write("src/billing/x.ts", "export * from '../auth/token';\n");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert!(facts.used.is_empty(), "glob 形态取不到名字");
    assert_eq!(facts.occurrences.len(), 1, "命中点仍在案");
    assert!(
        facts.declared_not_used.is_empty(),
        "名字不可枚举 ⇒ `declared ∖ used` 不可判，留空（原因由 `nameBlind` 出线）"
    );
    assert!(facts.name_blind, "`export *` 与 glob 同为名字不可枚举");
}

/// 异常：扫描失败（非法 `exclude` 规则）→ `Err` 经 `CheckError::message()` 透传（含
/// 成因）。
#[test]
fn 扫描失败透传成因() {
    let temp = healthy("scan-failure");
    temp.write_config("{ \"exclude\": [\"src/[legacy\"] }");
    let root = temp.root().to_string_lossy().into_owned();
    let error = edge_facts(&root, "App.Billing", "App.Auth").expect_err("非法 glob 必须 Err");
    assert!(error.contains("src/[legacy"), "文案含非法条目原文：{error}");
}

/// 异常：架构域配置非法（未知键 / 缺 `reason`）→ `Err`（`load_config` 文案直传），零
/// panic。
#[test]
fn 配置非法透传文案() {
    for config in [
        "{ \"rules\": [] }",
        "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\" }] }",
    ] {
        let temp = healthy("bad-config");
        temp.write_config(config);
        let root = temp.root().to_string_lossy().into_owned();
        let error = edge_facts(&root, "App.Billing", "App.Auth").expect_err("配置非法必须 Err");
        assert!(!error.is_empty(), "零 panic 且文案非空");
    }
}

/// 边界：零取消语义——`CancelFlag::never()` 下单次调用恒 `Ok`。
#[test]
fn 零取消语义() {
    let temp = healthy("no-cancel");
    assert!(!CancelFlag::never().is_set(), "真实 never 标志不置位");
    let outcome = edge_facts(&temp.root().to_string_lossy(), "App.Billing", "App.Auth");
    assert!(outcome.is_ok(), "单次调用恒 Ok：{:?}", outcome.err());
}

/// 正常路径的扫描入参形态自证：`from_side_sources` 只把归属 `from` 的源文件放进白名单
/// （兄弟元素文件与非源文件排除；被 `exclude` 覆盖的源文件仍入——排除在扫描层判）。
#[test]
fn from侧白名单只含归属from的源文件() {
    let temp = healthy("whitelist");
    temp.write("src/auth/sibling.ts", "export const sibling = 1;\n");
    temp.write("src/billing/README.md", "# 说明\n");
    temp.write("src/billing/data.json", "{}\n");
    let root = temp.root().to_string_lossy().into_owned();
    let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let files: Vec<&str> = facts
        .occurrences
        .iter()
        .map(|entry| entry.file.as_str())
        .collect();
    assert_eq!(
        files,
        vec!["src/billing/x.ts"],
        "兄弟元素文件与非源文件不入扫描面"
    );
}

// ---------------------------------------------------------------------------
// 单点纪律
// ---------------------------------------------------------------------------

/// 组合（源码复核）：`api_buckets(` 只在 `drift/mod.rs` 定义并装配（两种类各调一次），
/// `relation.rs` 只转调 `api_buckets_by_kind`（`edge_facts` 的严格种类两桶）。两边零
/// 第二套集合差。
#[test]
fn 求差单点源码复核() {
    let drift_source = include_str!("drift/mod.rs");
    assert_eq!(
        drift_source.matches("declared_names(").count(),
        1,
        "drift 侧只保留并集定义（`archi_relation` 退役后无生产消费者）"
    );
    assert_eq!(
        drift_source.matches("api_buckets(").count(),
        3,
        "drift 侧定义 + `api_buckets_by_kind` 内两种类各一处"
    );
    assert_eq!(
        drift_source.matches("fn api_buckets_by_kind(").count(),
        1,
        "种类装配单点"
    );
    let relation_source = include_str!("relation.rs");
    // `archi_relation` 退役后 `declared_names` 在 `relation.rs` 零消费者（`edge_facts`
    // 直接把 `apis` / `types` 两张清单交给种类装配，不经并集）
    assert_eq!(
        relation_source.matches("declared_names(").count(),
        0,
        "并集不再由本文件消费（`edge_facts` 走严格种类两桶）"
    );
    assert_eq!(
        relation_source.matches("api_buckets_by_kind(").count(),
        1,
        "relation 只转调同一装配函数"
    );
    assert_eq!(
        relation_source.matches("api_buckets(").count(),
        0,
        "relation 不直调单种类求差（避免第二套装配）"
    );
    assert!(
        !relation_source.contains("difference(") && !relation_source.contains("BTreeSet(&"),
        "relation 零第二套集合差"
    );
}

/// 组合：零写盘（调用前后盘面字节快照逐一相同）+ 零缓存（两次调用之间改盘面 → 第二次
/// 读到新状态）。
#[test]
fn 零写盘与零缓存() {
    let temp = healthy("no-write");
    let before = temp.snapshot();
    let root = temp.root().to_string_lossy().into_owned();
    let first = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    let after = temp.snapshot();
    assert_eq!(before, after, "按需取数零写盘");

    temp.write(
        "src/billing/y.ts",
        "import { beta } from '../auth/token';\n",
    );
    let second = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert_eq!(
        first.occurrences.len(),
        1,
        "首轮命中点一条：{:?}",
        fact_occurrences(&first.occurrences)
    );
    assert_eq!(
        second.occurrences.len(),
        2,
        "改盘面后第二轮读到新状态（零缓存）：{:?}",
        fact_occurrences(&second.occurrences)
    );
}

/// 组合：与 `drift::check` 对同一 `(from, to)`（至少一张清单非空）→ `usedNotDeclared` /
/// `declaredNotUsed` 逐字相等（同一并集口径 + 同一 `api_buckets`；AC-5）。
#[test]
fn 与drift判定逐字相等() {
    // 四形态：全匹配 / 漏项（声明多一个） / 多项（事实多一个） / 类型并集
    for (declared, import) in [
        ("apis = [\"alpha\", \"beta\"]\n", "alpha, beta"),
        ("apis = [\"alpha\", \"beta\"]\n", "alpha"),
        ("apis = [\"alpha\"]\n", "alpha, gamma"),
        (
            "apis = [\"alpha\"]\ntypes = [\"Token\"]\n",
            "alpha, Token, gamma",
        ),
    ] {
        let temp = healthy("cross-check");
        temp.write_model(&model(declared));
        temp.write(
            "src/billing/x.ts",
            &format!("import {{ {import} }} from '../auth/token';\n"),
        );
        let root = temp.root().to_string_lossy().into_owned();
        let facts = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
        let report = crate::drift::check(crate::drift::CheckInput {
            root: temp.root(),
            change: None,
            cancel: CancelFlag::never(),
        })
        .expect("判定应成功");

        let drift_used_not_declared = report
            .errors
            .iter()
            .chain(report.warnings.iter())
            .find(|entry| {
                entry.kind == crate::drift::ArchiDriftKind::UndeclaredApi
                    && entry.from.as_deref() == Some("App.Billing")
                    && entry.to.as_deref() == Some("App.Auth")
            })
            .map(|entry| entry.kind);
        if facts.used_not_declared.is_empty() {
            assert_eq!(
                drift_used_not_declared, None,
                "{import:?} 两桶空时 drift 侧零条目"
            );
        } else {
            assert_eq!(
                drift_used_not_declared,
                Some(crate::drift::ArchiDriftKind::UndeclaredApi),
                "{import:?} 两面对同一对给出同一结论"
            );
        }

        let drift_declared_not_used =
            report
                .errors
                .iter()
                .chain(report.warnings.iter())
                .any(|entry| {
                    entry.kind == crate::drift::ArchiDriftKind::UnusedDeclaration
                        && entry.from.as_deref() == Some("App.Billing")
                        && entry.to.as_deref() == Some("App.Auth")
                });
        assert_eq!(
            drift_declared_not_used,
            !facts.declared_not_used.is_empty(),
            "{import:?} 声明没用两侧口径一致"
        );

        // 事实面同源：drift 侧的 `undeclaredApi` 条目与其命中点与边事实逐条同形
        // （声明侧条目 `unusedDeclaration` 与事实面无关，`occurrences` 恒空）
        if let Some(entry) = report.errors.iter().find(|entry| {
            entry.kind == crate::drift::ArchiDriftKind::UndeclaredApi
                && entry.from.as_deref() == Some("App.Billing")
                && entry.to.as_deref() == Some("App.Auth")
        }) {
            assert_eq!(
                occurrences(&entry.occurrences),
                fact_occurrences(&facts.occurrences),
                "{import:?} 命中点逐条同形（同一聚合口径）"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// `edge_facts`（事实面单点）：声明可空 / 起点缺席才 Err / 零扫描面 / 单点自证
// ---------------------------------------------------------------------------

/// 异常：起点元素缺席才 `Err`（文案与 `archi_detail` 同口径）；关系缺席不 `Err`
/// （`declared = null`）；目标归属不解析（目标缺席零 `Err`）。
#[test]
fn edge_facts声明可空而起点缺席才拒() {
    let temp = healthy("edge-facts-absent");
    let root = temp.root().to_string_lossy().into_owned();

    let error = edge_facts(&root, "App.Nope", "App.Auth").expect_err("起点缺席应 Err");
    assert!(
        error.contains("元素不存在：App.Nope"),
        "文案与 `archi_detail` 同口径：{error}"
    );

    let undeclared = edge_facts(&root, "App.Auth", "App.Billing").expect("关系缺席不是错误");
    assert!(undeclared.declared.is_none(), "关系缺席 ⇒ declared = null");
    assert!(
        undeclared.used.is_empty(),
        "从侧无 import ⇒ 事实名空（声明缺席不影响事实面）"
    );
    assert_eq!(undeclared.scanned_files, 1, "取样面 = 从侧源文件数");

    let missing_target = edge_facts(&root, "App.Billing", "App.Nope").expect("目标缺席不阻断");
    assert!(missing_target.declared.is_none(), "目标缺席零 Err");
    assert!(
        missing_target.used.is_empty(),
        "目标不存在 ⇒ 没有边指向它，事实名随之为空（目标归属不解析）：{:?}",
        missing_target.used
    );
    assert_eq!(
        missing_target.scanned_files, 1,
        "取样面仍只看从侧源文件数（目标在不在与它无关）"
    );
}

/// 边界：`scannedFiles` 是取样面真值（从侧无源文件时为 0，零 `Err`）；两桶求差与命中点
/// 判定各只一处（**代码面**自证零第二份实现）。
#[test]
fn edge_facts两桶与扫描面单点() {
    let temp = healthy("edge-facts-single");
    let root = temp.root().to_string_lossy().into_owned();

    let declared = edge_facts(&root, "App.Billing", "App.Auth").expect("应成功");
    assert_eq!(declared.scanned_files, 1, "从侧一个源文件");
    assert_eq!(
        declared.used_not_declared,
        vec!["gamma".to_owned()],
        "用了没声明"
    );
    assert!(declared.declared_not_used.is_empty(), "无「声明没用」项");

    let no_sources = edge_facts(&root, "App", "App.Auth").expect("无源文件不是错误");
    assert_eq!(no_sources.scanned_files, 0, "scannedFiles = 0 是有效信号");
    assert!(no_sources.used.is_empty(), "零取样面 ⇒ 零事实名");

    let source = include_str!("relation.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let count = |needle: &str| code.iter().filter(|line| line.contains(needle)).count();
    assert_eq!(count("api_buckets"), 1, "两桶求差只调一处单点");
    assert_eq!(
        count("declared_names"),
        0,
        "并集不再由本文件消费（`edge_facts` 把两张清单直接交给种类装配）"
    );
    assert_eq!(count("occurrences_of"), 1, "命中点判定只调一处单点");
}

// ---------------------------------------------------------------------------
// 本变更（AC-1）：`load_config` 调用点随动（`&str` 根 + `known` 切片）
// ---------------------------------------------------------------------------

/// 回归（AC-1）：`edge_facts` 的 `facts_at` 把 `root.to_str()` 与模型内 `known` 全集
/// 传给 `load_config`——合法成对条目照常解析、事实面与无配置逐字相同；锚点不在模型内
/// 即配置 `Err`（`known` 切片确实按模型全集传了）；非 UTF-8 根路径回既有文案（源码自证）。
#[test]
fn load_config调用点传str根与known切片() {
    let temp = healthy("relation-config-known");
    temp.write_config(
        "{ \"ignore\": [{ \"from\": \"App.Billing\", \"to\": \"App.Auth\", \"checks\": [\"undeclaredDependency\"], \"reason\": \"迁移期\" }] }",
    );
    let facts =
        edge_facts(&temp.root().to_string_lossy(), "App.Billing", "App.Auth").expect("配置合法");
    assert_eq!(
        facts.used,
        vec!["alpha".to_owned(), "beta".to_owned(), "gamma".to_owned()],
        "事实面不读 `ignore`（豁免只关判据报告）"
    );

    let ghost = healthy("relation-config-ghost");
    ghost.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Ghost\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }] }",
    );
    let error = edge_facts(&ghost.root().to_string_lossy(), "App.Billing", "App.Auth")
        .expect_err("锚点不在模型内 ⇒ known 比对失败即 Err");
    assert!(
        error.contains("App.Ghost") && error.contains("不是模型内元素 FQN"),
        "文案点名该 FQN：{error}"
    );

    let source = include_str!("relation.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        code.iter()
            .any(|line| line.contains("drift::config::load_config(root_str, &known)")),
        "调用点传 `root.to_str()` 与 `known` 切片（`edge_facts` 签名零改动）"
    );
    assert!(
        code.iter()
            .any(|line| line.contains("工作区根路径不是合法 UTF-8")),
        "非 UTF-8 根路径回既有文案"
    );
    assert!(
        code.iter().any(|line| line.contains("pub fn edge_facts(")),
        "`edge_facts` 公开签名与本批前逐字相同"
    );
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单
/// ——「每元素一份 toml」形态（关系归其 `from` 元素的文件）。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.") {
            let Some(fqn) = rest
                .trim_start_matches('"')
                .split('"')
                .next()
                .map(str::to_owned)
            else {
                continue;
            };
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let body = format!("[element.\"{fqn}\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((String::new(), String::from("[[relation]]\n")));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = ") {
                from.push_str(rest.trim_matches('"'));
            }
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push('\n');
            element_body.push_str(&body);
        }
    }
    elements
}

/// 按 FQN 落一份元素模型文件（`<archi_models_dir>/<段链去叶段>/<叶段>.toml`）。
fn write_element_model(root: &Path, fqn: &str, body: &str) {
    let segments: Vec<&str> = fqn.split('.').collect();
    let leaf = segments.last().copied().unwrap_or(fqn);
    let mut dir = foundation::layout::archi_models_dir(root);
    for segment in &segments[..segments.len().saturating_sub(1)] {
        dir = dir.join(segment);
    }
    std::fs::create_dir_all(&dir).expect("创建模型分段目录失败");
    std::fs::write(dir.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
}
