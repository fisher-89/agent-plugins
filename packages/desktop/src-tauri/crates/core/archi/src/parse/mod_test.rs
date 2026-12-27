//! `parse`（聚合层）的单元测试：`parse_dir` 递归收面 `models/**/*.toml`（每元素一份、
//! 目录镜像 FQN）、repo 相对路径字典序聚合、`file` / `line` 回填、跨文件重复 FQN 检出、
//! 读盘失败诊断、不双扫 `graph/model`、目录缺席 / 零 toml 的冷启动合法起点，以及
//! `SourceParser::parse` 的单文件契约（`file` 留空、行号相对源文本）。
//!
//! 零 mock：真实临时目录 + 真实 `toml` 解析 + 真实 `foundation::layout` 派生（回填、
//! 字典序、读盘失败均为真实文件系统语义）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;

use crate::dto::{DiagnosticKind, ElementKind};

use super::{parse_dir, SourceParser, TomlParser};

// ---------------------------------------------------------------------------
// 真实临时目录（RAII；本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-parse-test-{}-{}-{}",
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
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 在 `<root>/.dev-team/architecture/models/<relative>` 下落一份模型声明（`relative` 取
/// `<FQN 段链去叶段>/<叶段>.toml`）。
fn write_model(root: &Path, relative: &str, content: &str) {
    let path = archi_models_dir(root).join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建模型分段目录失败");
    }
    fs::write(&path, content).expect("写模型文件失败");
}

/// 落一个非 UTF-8 文件（读盘失败面）。
fn write_broken_model(root: &Path, relative: &str) {
    let path = archi_models_dir(root).join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建模型分段目录失败");
    }
    fs::write(&path, [0xff_u8, 0xfe, 0x00, 0x80]).expect("写坏文件失败");
}

/// 子串所在行号（1 起始），用于把「行号 = 表头行」写成可读断言。
fn line_at(source: &str, needle: &str) -> u32 {
    let index = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("源文本中找不到 {needle:?}"));
    index as u32 + 1
}

/// 单元素源（正常形态）。
fn element_source(fqn: &str, kind: &str) -> String {
    format!("# {fqn}\n\n[element.\"{fqn}\"]\nkind = \"{kind}\"\n")
}

const ZETA_SOURCE: &str = concat!(
    "# App.Zeta\n",
    "\n",
    "[element.\"App.Zeta\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Zeta\"\n",
    "to = \"App.Alpha\"\n",
    "desc = \"Zeta 依赖 Alpha\"\n",
);

const ALPHA_SOURCE: &str = concat!(
    "# App.Alpha\n",
    "\n",
    "[element.\"App.Alpha\"]\n",
    "kind = \"module\"\n",
);

// ---------------------------------------------------------------------------
// 正向：递归聚合 + 回填
// ---------------------------------------------------------------------------

/// 正向：`models/App/Zeta.toml` + `models/App/Alpha.toml`（各一份元素；Zeta 引用 Alpha）
/// → 聚合含全部元素与关系、跨文件引用不误报 `unknownReference`、每条 `modelFile` 指向
/// 各自文件。
#[test]
fn 递归聚合models下每元素一份toml() {
    let temp = TempDir::new("merge-two");
    write_model(temp.root(), "App/Zeta.toml", ZETA_SOURCE);
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);

    let outcome = parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "健康源零诊断（跨文件引用不误报 unknownReference）: {:?}",
        outcome.diagnostics
    );
    let fqns: Vec<&str> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    assert_eq!(
        fqns,
        vec!["App.Alpha", "App.Zeta"],
        "聚合序 = repo 相对路径字典序（Alpha 先于 Zeta）"
    );
    assert_eq!(outcome.model.relations.len(), 1);
    let relation = &outcome.model.relations[0];
    assert_eq!(relation.from, "App.Zeta");
    assert_eq!(relation.to, "App.Alpha");
    assert_eq!(relation.description.as_deref(), Some("Zeta 依赖 Alpha"));
    assert_eq!(
        relation.file, ".dev-team/architecture/models/App/Zeta.toml",
        "关系随声明文件回填"
    );

    let alpha = outcome.model.element("App.Alpha").expect("Alpha 在模型内");
    assert_eq!(
        alpha.file, ".dev-team/architecture/models/App/Alpha.toml",
        "modelFile 指向各自文件"
    );
    let zeta = outcome.model.element("App.Zeta").expect("Zeta 在模型内");
    assert_eq!(
        zeta.file, ".dev-team/architecture/models/App/Zeta.toml",
        "modelFile 指向各自文件"
    );
}

/// 回归：声明位置回填——元素 `modelFile` / `modelLine`（表头行）、关系 `modelLine`
/// （`from` 键所在行）；逐文件回填非空。
#[test]
fn 声明位置回填表头行与from键行() {
    let temp = TempDir::new("backfill");
    write_model(temp.root(), "App/Zeta.toml", ZETA_SOURCE);
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);

    let outcome = parse_dir(temp.root());
    assert!(outcome.diagnostics.is_empty(), "零诊断");

    let zeta = outcome.model.element("App.Zeta").expect("Zeta 在模型内");
    assert_eq!(
        zeta.file, ".dev-team/architecture/models/App/Zeta.toml",
        "file 为 repo 相对 POSIX 串"
    );
    assert_eq!(
        zeta.line,
        line_at(ZETA_SOURCE, "[element.\"App.Zeta\"]"),
        "元素 modelLine = 表头行"
    );
    let relation = &outcome.model.relations[0];
    assert_eq!(
        relation.line,
        line_at(ZETA_SOURCE, "from = \"App.Zeta\""),
        "关系 modelLine = from 键所在行"
    );
    for element in &outcome.model.elements {
        assert!(!element.file.is_empty(), "逐元素 modelFile 非空");
        assert!(element.line >= 1, "逐元素 modelLine 非零");
    }
}

/// 边界：多文件按 **repo 相对路径字典序**（`/` 归一）聚合——字节序非数字序
/// （`10-` 先于 `2-`）；`duplicateElement` 的 `file` / `line` 指向字典序靠后的声明。
#[test]
fn 聚合序按repo相对路径字节字典序() {
    let temp = TempDir::new("order");
    write_model(
        temp.root(),
        "10-a.toml",
        &element_source("App.Ten", "module"),
    );
    write_model(
        temp.root(),
        "2-b.toml",
        &element_source("App.Two", "module"),
    );
    write_model(
        temp.root(),
        "B-t.toml",
        &element_source("App.Upper", "module"),
    );
    write_model(
        temp.root(),
        "a-z.toml",
        &element_source("App.Lower", "module"),
    );

    let outcome = parse_dir(temp.root());
    let fqns: Vec<&str> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    assert_eq!(
        fqns,
        vec!["App.Ten", "App.Two", "App.Upper", "App.Lower"],
        "字节序：10- < 2- < B- < a-（非数字序、大小写敏感）"
    );
}

/// 边界：路径分段边界——`a.toml` 与 `a/b.toml` 按 `/` 归一字节序（`.` 0x2E < `/` 0x2F
/// ⇒ `a.toml` 先于 `a/b.toml`）。
#[test]
fn 聚合同层文件与子目录文件按字节序() {
    let temp = TempDir::new("segment-order");
    write_model(temp.root(), "a.toml", &element_source("A", "module"));
    write_model(temp.root(), "a/b.toml", &element_source("A.B", "module"));

    let outcome = parse_dir(temp.root());
    let fqns: Vec<&str> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    assert_eq!(
        fqns,
        vec!["A", "A.B"],
        "repo 相对路径字节序：models/a.toml 先于 models/a/b.toml"
    );
}

// ---------------------------------------------------------------------------
// 收面判据：只收 `.toml`、不双扫 `graph/model`、缺席与零 toml
// ---------------------------------------------------------------------------

/// 边界：同目录并排 `<叶段>.md` / `<叶段>.schema.json` 不进收面——元素 / 关系计数与
/// `diagnostics` 不变，`modelFile` 为 `.toml` 路径。
#[test]
fn 同目录md与schema_json不入收面() {
    let temp = TempDir::new("siblings");
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);
    let dir = archi_models_dir(temp.root()).join("App");
    fs::write(dir.join("Alpha.md"), "# App.Alpha\n\n文档正文\n").expect("写 md 失败");
    fs::write(
        dir.join("Alpha.schema.json"),
        "{\"$schema\": \"http://json-schema.org/draft-07/schema#\"}",
    )
    .expect("写 schema 失败");

    let outcome = parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "零诊断：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.model.elements.len(), 1, "只收 1 个 .toml 元素");
    assert_eq!(outcome.model.relations.len(), 0, "零关系");
    assert_eq!(
        outcome.model.elements[0].file, ".dev-team/architecture/models/App/Alpha.toml",
        "modelFile 为 .toml 路径"
    );
}

/// 边界：后缀精确匹配——`.TOML` / `.Toml` / `x.toml.bak` / 目录名 `foo.toml/` 均不入
/// 收面（仅精确 `.toml` 后缀的普通文件）。
#[test]
fn 后缀精确匹配边界() {
    let temp = TempDir::new("suffix");
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);
    let dir = archi_models_dir(temp.root());
    for name in ["Upper.TOML", "Mixed.Toml", "Backup.toml.bak"] {
        fs::write(dir.join(name), element_source("App.Ignored", "module")).expect("写旁文件失败");
    }
    // 目录名以 `.toml` 结尾：目录不入收面，其内文件按自身后缀判定
    fs::create_dir_all(dir.join("foo.toml")).expect("建目录失败");
    fs::write(
        dir.join("foo.toml").join("Inner.toml"),
        element_source("App.Inner", "module"),
    )
    .expect("写内层文件失败");

    let outcome = parse_dir(temp.root());
    let fqns: Vec<&str> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    assert_eq!(
        fqns,
        vec!["App.Alpha", "App.Inner"],
        "只收精确 `.toml` 后缀的普通文件（大小写 / .bak / 目录名均不入）"
    );
}

/// 异常：`<archi_dir>/graph/model/` 仍有历史 `NN-<域>.toml` 而 `models/` 为空或不存在
/// → 空模型（零元素 / 零关系 / 零诊断）；`graph/model` 的 `.toml` 不入收面（零双扫）。
#[test]
fn 不双扫graph_model历史目录() {
    let temp = TempDir::new("no-double-scan");
    let legacy = temp.root().join(".dev-team/architecture/graph/model");
    fs::create_dir_all(&legacy).expect("建历史目录失败");
    fs::write(
        legacy.join("01-test.toml"),
        element_source("App.Legacy", "module"),
    )
    .expect("写历史文件失败");

    let outcome = parse_dir(temp.root());
    assert!(outcome.model.elements.is_empty(), "空模型：零元素");
    assert!(outcome.model.relations.is_empty(), "空模型：零关系");
    assert!(
        outcome.diagnostics.is_empty(),
        "空模型零诊断（历史目录不入收面、零报错）: {:?}",
        outcome.diagnostics
    );

    // 两目录并存时旧目录不入统计
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);
    let outcome = parse_dir(temp.root());
    assert_eq!(outcome.model.elements.len(), 1, "旧目录不计入");
    assert_eq!(
        outcome.model.elements[0].fqn, "App.Alpha",
        "只收 models/ 下的声明"
    );
}

/// 边界：`models/` 目录不存在、存在但零 `*.toml`、仅有 `.md` 三态 → 空模型零诊断
/// 零 panic（冷启动合法起点）。
#[test]
fn 目录缺席与零toml均为空模型零诊断() {
    let absent = TempDir::new("absent");
    let outcome = parse_dir(absent.root());
    assert!(outcome.model.elements.is_empty(), "目录缺席 → 零元素");
    assert!(outcome.diagnostics.is_empty(), "目录缺席 → 零诊断");

    let empty = TempDir::new("empty-dir");
    fs::create_dir_all(archi_models_dir(empty.root())).expect("建 models 目录失败");
    let outcome = parse_dir(empty.root());
    assert!(outcome.model.elements.is_empty(), "零 toml → 零元素");
    assert!(outcome.diagnostics.is_empty(), "零 toml → 零诊断");

    let md_only = TempDir::new("md-only");
    let dir = archi_models_dir(md_only.root());
    fs::create_dir_all(&dir).expect("建 models 目录失败");
    fs::write(dir.join("App.md"), "# App\n").expect("写 md 失败");
    let outcome = parse_dir(md_only.root());
    assert!(outcome.model.elements.is_empty(), "仅 .md → 零元素");
    assert!(outcome.diagnostics.is_empty(), "仅 .md → 零诊断");
}

/// 边界：root = `""` / 不存在根 → 空模型零诊断不 panic。
#[test]
fn 空根与不存在根均空模型零诊断() {
    for root in [Path::new(""), std::env::temp_dir().as_path()] {
        let outcome = parse_dir(root);
        assert!(
            outcome.diagnostics.is_empty(),
            "root = {:?} → 零诊断（不 panic）",
            root
        );
    }
    let ghost = std::env::temp_dir().join("archi-parse-test-不存在的根-π");
    let _ = fs::remove_dir_all(&ghost);
    let outcome = parse_dir(&ghost);
    assert!(outcome.model.elements.is_empty(), "不存在根 → 零元素");
    assert!(outcome.diagnostics.is_empty(), "不存在根 → 零诊断");
}

// ---------------------------------------------------------------------------
// 异常：读盘失败、语法错、跨文件重复
// ---------------------------------------------------------------------------

/// 异常：单文件读盘失败（非 UTF-8 内容）→ 一条 `syntaxError`，`message` 前缀「模型
/// 文件读取失败」，`file` 回填；其余文件照常聚合（不短路）。
#[test]
fn 读盘失败落syntax_error且其余文件照常解析() {
    let temp = TempDir::new("read-fail");
    write_broken_model(temp.root(), "App/Broken.toml");
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);

    let outcome = parse_dir(temp.root());
    assert_eq!(
        outcome.diagnostics.len(),
        1,
        "恰一条诊断：{:?}",
        outcome.diagnostics
    );
    let diagnostic = &outcome.diagnostics[0];
    assert_eq!(
        diagnostic.kind,
        DiagnosticKind::SyntaxError,
        "读盘失败归 syntaxError"
    );
    assert!(
        diagnostic.message.starts_with("模型文件读取失败"),
        "message 前缀点名读盘失败：{}",
        diagnostic.message
    );
    assert_eq!(
        diagnostic.file, ".dev-team/architecture/models/App/Broken.toml",
        "file 回填为 repo 相对路径"
    );
    assert_eq!(outcome.model.elements.len(), 1, "其余文件仍聚合（不短路）");
    assert_eq!(outcome.model.elements[0].fqn, "App.Alpha", "聚合到 Alpha");
}

/// 异常：单文件坏 TOML → 该文件 `syntaxError` 带 `file` + 位置（行 / 列）；其余文件
/// 仍聚合。
#[test]
fn 坏toml落syntax_error带文件与位置() {
    let temp = TempDir::new("bad-toml");
    write_model(
        temp.root(),
        "App/Bad.toml",
        "[element.\"App.Bad\"]\nkind = \n",
    );
    write_model(temp.root(), "App/Alpha.toml", ALPHA_SOURCE);

    let outcome = parse_dir(temp.root());
    assert!(
        outcome
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.kind == DiagnosticKind::SyntaxError),
        "诊断均为 syntaxError：{:?}",
        outcome.diagnostics
    );
    let diagnostic = outcome.diagnostics.first().expect("至少一条语法错诊断");
    assert_eq!(
        diagnostic.file, ".dev-team/architecture/models/App/Bad.toml",
        "file 回填"
    );
    assert!(diagnostic.line >= 1, "带行位置：{}", diagnostic.line);
    assert_eq!(outcome.model.elements.len(), 1, "其余文件仍聚合");

    // 多文件同时坏 → 全部诊断同批（不首错短路）
    write_model(
        temp.root(),
        "App/Bad2.toml",
        "[element.\"App]\nkind = \"x\"\n",
    );
    let outcome = parse_dir(temp.root());
    let files: Vec<&str> = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.file.as_str())
        .collect();
    assert!(
        files.iter().any(|file| file.ends_with("Bad.toml"))
            && files.iter().any(|file| file.ends_with("Bad2.toml")),
        "多文件同时坏 → 诊断同批：{files:?}"
    );
    assert_eq!(outcome.model.elements.len(), 1, "健康文件不受坏文件影响");
}

/// 异常：`App/Dup.toml` 与 `App/Dup2.toml` 同声明 `[element."App.Dup"]` → 一条
/// `duplicateElement`，`file` 为字典序靠后文件、`line` 为该声明行；不静默保留任一份。
#[test]
fn 跨文件重复元素指向字典序靠后者() {
    let temp = TempDir::new("dup");
    let first = element_source("App.Dup", "module");
    let second = element_source("App.Dup", "composite");
    write_model(temp.root(), "App/Dup.toml", &first);
    write_model(temp.root(), "App/Dup2.toml", &second);

    let outcome = parse_dir(temp.root());
    let duplicates: Vec<_> = outcome
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::DuplicateElement)
        .collect();
    assert_eq!(
        duplicates.len(),
        1,
        "恰一条 duplicateElement：{:?}",
        outcome.diagnostics
    );
    assert_eq!(
        duplicates[0].file, ".dev-team/architecture/models/App/Dup2.toml",
        "file 指向字典序靠后的文件"
    );
    assert_eq!(
        duplicates[0].line,
        line_at(&second, "[element.\"App.Dup\"]"),
        "line 为该声明行"
    );
    assert_eq!(outcome.model.elements.len(), 1, "元素数不因重复而增");
    assert_eq!(
        outcome.model.elements[0].kind,
        ElementKind::Module,
        "保留字典序靠前的一份（不静默择一，另出诊断）"
    );
}

// ---------------------------------------------------------------------------
// 边界：规模、深目录、特殊字符
// ---------------------------------------------------------------------------

/// 边界：100 文件规模聚合序稳定确定；深目录 10 段 / 1200 字符超长 FQN → 正常聚合、
/// `modelFile` 为 repo 相对 POSIX 串。
#[test]
fn 百文件与深目录与超长fqn聚合稳定() {
    let temp = TempDir::new("scale");
    for index in (0..100).rev() {
        write_model(
            temp.root(),
            &format!("App/Mod{index:03}.toml"),
            &element_source(&format!("App.Mod{index:03}"), "module"),
        );
    }
    let outcome = parse_dir(temp.root());
    assert_eq!(outcome.model.elements.len(), 100, "100 文件 → 100 元素");
    assert!(outcome.diagnostics.is_empty(), "零诊断");
    let fqns: Vec<&str> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    let mut sorted = fqns.clone();
    sorted.sort_unstable();
    assert_eq!(fqns, sorted, "聚合序稳定（字典序）");
    let second = parse_dir(temp.root());
    assert_eq!(
        second
            .model
            .elements
            .iter()
            .map(|element| element.fqn.clone())
            .collect::<Vec<_>>(),
        fqns.iter().map(|fqn| (*fqn).to_owned()).collect::<Vec<_>>(),
        "两次调用聚合序逐字相同"
    );

    // 10 段深目录
    let deep_fqn = "A.B.C.D.E.F.G.H.I.J";
    let deep_relative = "A/B/C/D/E/F/G/H/I/J.toml";
    write_model(
        temp.root(),
        deep_relative,
        &element_source(deep_fqn, "module"),
    );
    // 1200 字符超长 FQN（10 段 × 120 字符：单段不越 Windows 的 255 字符上限，全 FQN 超 1200）
    let segments: Vec<String> = (0..10).map(|_| "L".repeat(120)).collect();
    let long_fqn = segments.join(".");
    let long_relative = format!("{}.toml", segments.join("/"));
    write_model(
        temp.root(),
        &long_relative,
        &element_source(&long_fqn, "module"),
    );
    let outcome = parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "深段与超长段零诊断：{:?}",
        outcome.diagnostics
    );
    let deep = outcome.model.element(deep_fqn).expect("深段元素在模型内");
    assert_eq!(
        deep.file,
        format!(".dev-team/architecture/models/{deep_relative}"),
        "深段 modelFile 为 repo 相对 POSIX 串且逐段映射"
    );
    let long = outcome
        .model
        .element(&long_fqn)
        .expect("超长段元素在模型内");
    assert_eq!(
        long.file,
        format!(".dev-team/architecture/models/{long_relative}"),
        "超长段不截断（1200+ 字符逐段映射）"
    );
}

/// 边界：合法字符串值（`summary` 含 emoji / 超长 >1000 字符 / 含 `\t`）逐字保留；
/// 含换行 / 引号 / 方括号的 FQN 表头 → 结构化诊断带位置不 panic。
#[test]
fn 字符串值与非法表头边界() {
    let temp = TempDir::new("strings");
    let long_summary = "摘".repeat(1200);
    let source = concat!(
        "# App.Alpha\n",
        "\n",
        "[element.\"App.Alpha\"]\n",
        "kind = \"module\"\n",
        "summary = \"🚀 摘要\\t带制表符\"\n",
    )
    .to_string();
    write_model(temp.root(), "App/Alpha.toml", &source);
    let outcome = parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "合法字符串零诊断：{:?}",
        outcome.diagnostics
    );
    let alpha = outcome.model.element("App.Alpha").expect("Alpha 在模型内");
    assert_eq!(
        alpha.summary.as_deref(),
        Some("🚀 摘要\t带制表符"),
        "emoji / \\t 逐字保留"
    );

    // 超长 summary
    let long_source =
        format!("[element.\"App.Long\"]\nkind = \"module\"\nsummary = \"{long_summary}\"\n");
    write_model(temp.root(), "App/Long.toml", &long_source);
    let outcome = parse_dir(temp.root());
    let long = outcome.model.element("App.Long").expect("Long 在模型内");
    assert_eq!(
        long.summary.as_deref(),
        Some(long_summary.as_str()),
        ">1000 字符 summary 逐字保留不截断"
    );

    // 非法表头（含引号 / 方括号 / 换行）：结构化诊断带位置，不 panic
    write_model(
        temp.root(),
        "App/Weird.toml",
        "[element.\"App.Weird]\nkind = \"module\"\n",
    );
    let outcome = parse_dir(temp.root());
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind == DiagnosticKind::SyntaxError
                && diagnostic.file.ends_with("Weird.toml")),
        "非法表头落 syntaxError 带 file：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.file.is_empty()),
        "诊断均回填 file"
    );
}

/// 边界：0 字节 / 仅空白的 `.toml` → 零元素零诊断（冷启动合法起点，不 panic）；且不
/// 误报 `multipleElementsInFile`（零元素表不是「多于一个元素」）。
#[test]
fn 空文件与仅空白文件落诊断不panic() {
    let temp = TempDir::new("empty-files");
    write_model(temp.root(), "App/Zero.toml", "");
    write_model(temp.root(), "App/Blank.toml", "   \n\n\t\n");

    let outcome = parse_dir(temp.root());
    assert!(outcome.model.elements.is_empty(), "无元素");
    assert!(outcome.model.relations.is_empty(), "无关系");
    assert!(
        outcome.diagnostics.is_empty(),
        "0 字节 / 仅空白文件零诊断（冷启动合法起点，不误报）：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.kind != DiagnosticKind::MultipleElementsInFile),
        "零元素表不误报 multipleElementsInFile：{:?}",
        outcome.diagnostics
    );
}

// ---------------------------------------------------------------------------
// `SourceParser` 关联函数契约（单文件面）
// ---------------------------------------------------------------------------

/// 回归：`TomlParser::parse(source)` 只吃 `&str` 零 fs；产出诊断 `file` 留空（由聚合层
/// 回填）；零诊断源产出模型与 `file` 空串。
#[test]
fn 单文件解析契约file留空且行号相对源文本() {
    let outcome = TomlParser::parse(ZETA_SOURCE);
    assert!(outcome.diagnostics.is_empty(), "健康源零诊断");
    let zeta = outcome.model.element("App.Zeta").expect("Zeta 在场");
    assert_eq!(zeta.file, "", "单文件面 file 留空（聚合层回填）");
    assert_eq!(
        zeta.line,
        line_at(ZETA_SOURCE, "[element.\"App.Zeta\"]"),
        "line 相对该源文本"
    );
    for relation in &outcome.model.relations {
        assert_eq!(relation.file, "", "关系 file 同样留空");
    }

    // 诊断面 file 亦留空
    let broken = TomlParser::parse("[element.\"App.Zeta\"]\nkind = \"module\"\nextra = \"x\"\n");
    assert_eq!(broken.diagnostics.len(), 1, "未知字段恰一条");
    assert_eq!(broken.diagnostics[0].file, "", "诊断 file 留空");
    assert_eq!(
        broken.diagnostics[0].kind,
        DiagnosticKind::UnknownField,
        "未知字段归 unknownField"
    );
    assert_eq!(
        broken.diagnostics[0].line,
        line_at(
            "[element.\"App.Zeta\"]\nkind = \"module\"\nextra = \"x\"\n",
            "extra"
        ),
        "诊断行号相对源文本"
    );
}

/// 边界：空源 / 仅空白 → 零 panic、诊断 `file` 为空串；>1000 行源 → 解析成功且行号
/// 逐行正确；非法枚举字面值 → `invalidValue` 列全合法值。
#[test]
fn 空源超长源与非法枚举值边界() {
    for source in ["", "   \n\n\t"] {
        let outcome = TomlParser::parse(source);
        assert!(
            outcome
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.file.is_empty()),
            "空源诊断 file 为空串"
        );
        assert!(outcome.model.elements.is_empty(), "空源零元素");
    }

    // >1000 行源：注释占前 1000 行，元素表在末两行
    let mut long_source = String::new();
    for index in 0..1000 {
        long_source.push_str(&format!("# 注释行 {index}\n"));
    }
    long_source.push_str("[element.\"App.Long\"]\nkind = \"module\"\n");
    let outcome = TomlParser::parse(&long_source);
    assert!(outcome.diagnostics.is_empty(), "超长源零诊断");
    let element = outcome.model.element("App.Long").expect("元素在场");
    assert_eq!(
        element.line,
        line_at(&long_source, "[element.\"App.Long\"]"),
        "第 1001 行的表头行号正确"
    );

    // 非法枚举值：文案并列三合法值
    let outcome = TomlParser::parse("[element.\"App.X\"]\nkind = \"domain\"\n");
    assert_eq!(outcome.diagnostics.len(), 1, "恰一条 invalidValue");
    let diagnostic = &outcome.diagnostics[0];
    assert_eq!(
        diagnostic.kind,
        DiagnosticKind::InvalidValue,
        "归 invalidValue"
    );
    for legal in ["package", "module", "composite"] {
        assert!(
            diagnostic.message.contains(legal),
            "文案列出合法值 `{legal}`：{}",
            diagnostic.message
        );
    }
    assert_eq!(
        outcome.diagnostics[0].line, 2,
        "位置取 `kind` 值所在行（serde 值域错误的 span）"
    );
}
