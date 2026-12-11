//! `drift::fact` 的单元测试：元素事实单点（`element_has_code` 单元素形态 /
//! `ElementFacts::build` 批量形态 / `has_import_facts` 第三降级判据）。
//!
//! 判据是「`path` 下存在至少一个源文件」，两条 MUST NOT 是本节的反例锚：**不读 `entry`**
//! （声明的入口可在生成面 `Resolved` 而文件不在盘）、**不含「能编过」**（零 cargo / 零进程）；
//! 另有一条：**排除约定不参与**（排除矩阵是判据面的排除，不是「代码在不在」的权威）。
//!
//! 零 mock：`TempDir` 真实落源文件（空文件即足以驱动分支），`scan::walk_source_files` /
//! `scan::owner::OwnerIndex` 真实组合；`unresolved` 记录由结构体字面量构造（被测函数的
//! 显式入参）。临时根由 std 自建（本 crate 零 dev-dependency），沿 `drift/mod_test.rs`
//! 的 RAII + 计数器先例。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::drift::report::ArchiUnresolvedFile;
use crate::dto::{ApiStatus, ArchiElement, ElementKind, GateTier, NodeMark};
use crate::scan::DependencyEdge;

use super::fact::{element_has_code, has_import_facts, ElementFacts};

// ---------------------------------------------------------------------------
// 真实临时目录与夹具
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-fact-test-{}-{}-{}",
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

    /// 建一个空目录。
    fn dir(&self, relative: &str) {
        fs::create_dir_all(self.0.join(relative)).expect("创建目录失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 元素构造器（`path` 原文直传，不经归一——归一是 `scan::owner` 的既有语料）。
fn element(fqn: &str, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        gate: GateTier::Warn,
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

/// 声明了 `entry` 的元素（入口路径落在 `path` 内）。
fn element_with_entry(fqn: &str, paths: &[&str], entry: &str) -> ArchiElement {
    ArchiElement {
        entry: Some(entry.to_owned()),
        ..element(fqn, paths)
    }
}

/// `unresolved` 记录（`specifier` 在位 / 缺席两形态共用）。
fn unresolved(file: &str, specifier: Option<&str>, message: &str) -> ArchiUnresolvedFile {
    ArchiUnresolvedFile {
        file: file.to_owned(),
        specifier: specifier.map(str::to_owned),
        message: message.to_owned(),
    }
}

/// 跨元素依赖事实（只填 `has_import_facts` 读到的两个字段，其余给稳定字面量）。
fn edge(from: &str, to: &str) -> DependencyEdge {
    DependencyEdge {
        from: from.to_owned(),
        to: to.to_owned(),
        file: "src/a/x.ts".to_owned(),
        line: 1,
        specifier: "b".to_owned(),
        type_only: false,
        inline_ignore: None,
        names: Vec::new(),
        type_names: Vec::new(),
        name_blind: false,
        reexport: false,
    }
}

/// 去掉注释行后的源码文本（源码锚只看代码面：本模块的文档注释里正写着「零 `entry_state`
/// 调用」这句自律）。
fn code_only(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// 正向：`path` 下确有源文件
// ---------------------------------------------------------------------------

/// 正向：目录型根下有一条 `.rs` ⇒ `true`；仅有 `.tsx` 的目录同样 `true`（五扩展名白名单
/// 由 `scan::is_source_file` 单点共享，本判据不另立清单）。
#[test]
fn 目录型根有文件即有代码() {
    let temp = TempDir::new("dir-root");
    temp.write("src/mod/lib.rs", "");
    temp.write("src/view/page.tsx", "export const page = 1;\n");

    let rust = element("App.Mod", &["src/mod/"]);
    let tsx = element("App.View", &["src/view/"]);
    assert!(
        element_has_code(temp.root(), &rust),
        "目录下有一条 .rs ⇒ 有代码"
    );
    assert!(
        element_has_code(temp.root(), &tsx),
        "目录下只有 .tsx 也算有代码（白名单共享 scan::is_source_file）"
    );

    // `path` 原文形态不影响判据（前导 `./` 与尾 `/` 由归属单点归一）
    let dotted = element("App.Mod", &["./src/mod/"]);
    assert!(
        element_has_code(temp.root(), &dotted),
        "`./src/mod/` 与 `src/mod/` 同值"
    );
}

/// 正向：`path` 首条是源文件且在盘 ⇒ `true`（文件型根取根自身）。
#[test]
fn 单文件根即有代码() {
    let temp = TempDir::new("file-root");
    temp.write("src/one.rs", "");
    temp.write("src/two.tsx", "export const two = 1;\n");

    assert!(
        element_has_code(temp.root(), &element("App.One", &["src/one.rs"])),
        "文件型根 .rs 在盘 ⇒ 有代码"
    );
    assert!(
        element_has_code(temp.root(), &element("App.Two", &["src/two.tsx"])),
        "文件型根 .tsx 在盘 ⇒ 有代码"
    );
}

// ---------------------------------------------------------------------------
// 边界：空目录、`path` 空、位置启发式（四候选全不落盘）
// ---------------------------------------------------------------------------

/// 边界：目录存在但零源文件（只有 `.md` / `.json`）⇒ `false`；`path = []` ⇒ `false`
/// （零遍历、零 panic）。
#[test]
fn 空目录与path空皆无代码() {
    let temp = TempDir::new("empty-dir");
    temp.dir("src/mod");
    temp.write("src/mod/notes.md", "# 说明\n");
    temp.write("src/mod/meta.json", "{}\n");

    assert!(
        !element_has_code(temp.root(), &element("App.Mod", &["src/mod/"])),
        "零源文件的目录 ⇒ 无代码"
    );
    assert!(
        !element_has_code(temp.root(), &element("App.Empty", &[])),
        "`path = []` ⇒ 无代码（零遍历、零 panic）"
    );
    assert!(
        !element_has_code(temp.root(), &element("App.Absent", &["src/absent/"])),
        "目录不在盘 ⇒ 无代码"
    );
}

/// 边界：目录型根 + 未声明 `entry` + `src/lib.rs` / `mod.rs` / `index.ts` / `index.tsx`
/// 全不在盘 ⇒ `false`——不为目录型根造语言 / 位置启发式（四个候选名虽在盘、却不在该元素
/// 的 `path` 之内，判据不得拿它们充数）。
#[test]
fn 目录型根四候选全不落盘即无代码() {
    let temp = TempDir::new("no-heuristic");
    temp.dir("src/mod");
    temp.write("src/mod/notes.md", "# 说明\n");
    // 四个「位置启发式候选名」放在**别的**目录：若判据偷看它们就会误判为有代码
    temp.write("src/other/lib.rs", "");
    temp.write("src/other/mod.rs", "");
    temp.write("src/other/index.ts", "export const index = 1;\n");
    temp.write("src/other/index.tsx", "export const index = 1;\n");

    assert!(
        !element_has_code(temp.root(), &element("App.Mod", &["src/mod/"])),
        "目录型根零源文件 ⇒ 无代码（零语言 / 位置启发式）"
    );
}

// ---------------------------------------------------------------------------
// 异常：预声明 `entry` 未落盘（MUST NOT 读 entry）
// ---------------------------------------------------------------------------

/// 异常（本判据的关键反例）：元素声明了合法 `entry`（落在 `path` 内）而文件不在盘 ⇒
/// `false`——生成面 `entry_state` 的 `Resolved` 与检查面「无代码」可以并存。
#[test]
fn 声明entry未落盘仍无代码() {
    let temp = TempDir::new("entry-absent");
    temp.dir("src/mod");
    temp.write("src/mod/notes.md", "# 说明\n");

    let declared = element_with_entry("App.Mod", &["src/mod/"], "src/mod/lib.rs");
    assert!(
        !element_has_code(temp.root(), &declared),
        "`entry` 声明不落在盘上 ⇒ 无代码（判据不读 `entry`）"
    );

    // 同一元素把入口文件真正落盘 ⇒ 有代码（差异只来自盘上事实，与 `entry` 声明无关）
    temp.write("src/mod/lib.rs", "");
    assert!(
        element_has_code(temp.root(), &declared),
        "入口文件落盘后 ⇒ 有代码"
    );
}

// ---------------------------------------------------------------------------
// 正向 / 边界：批量形态的两集合口径与排除约定
// ---------------------------------------------------------------------------

/// 正向：三元素（有代码 / 无代码 / `path` 空）+ 一条 `unresolved` 记录 ⇒ `has_code` 只
/// 命中第一个、`unresolved` 命中 `unresolved.file` 归属的元素；未归属的 `unresolved.file`
/// 不进集合。
#[test]
fn 批量构建的两集合口径() {
    let temp = TempDir::new("two-sets");
    temp.write("src/a/x.ts", "export const x = 1;\n");
    temp.dir("src/b");

    let elements = [
        element("App.A", &["src/a/"]),
        element("App.B", &["src/b/"]),
        element("App.Empty", &[]),
    ];
    let unresolved_files = [
        unresolved("src/a/x.ts", Some("b"), "无法解析 specifier"),
        unresolved("src/zzz/orphan.ts", None, "不在任何元素 path 下"),
    ];
    let facts = ElementFacts::build(temp.root(), &elements, &unresolved_files);

    assert!(facts.has_code("App.A"), "有源文件的元素命中");
    assert!(!facts.has_code("App.B"), "空目录的元素不命中");
    assert!(!facts.has_code("App.Empty"), "`path` 空元素不命中");

    assert!(
        facts.unresolved("App.A"),
        "`unresolved.file` 归属的元素进 unresolved 集合"
    );
    assert!(
        !facts.unresolved("App.B"),
        "未命中 unresolved 的元素不在集合"
    );
    assert!(
        !facts.unresolved("src/zzz/orphan.ts") && facts.unresolved_notes("App.B").is_empty(),
        "未归属的 `unresolved.file` 不进集合（零新增 key）"
    );

    let notes = facts.unresolved_notes("App.A");
    assert_eq!(notes.len(), 1, "一条成因：{notes:?}");
    assert!(
        notes[0].contains("src/a/x.ts") && notes[0].contains("无法解析 specifier"),
        "成因点名 file 与 message：{}",
        notes[0]
    );
    assert!(
        facts.unresolved_notes("App.B").is_empty(),
        "未命中元素的成因清单为空切片"
    );
}

/// 正向（成因清单）：同一元素命中两条 `unresolved`（不同 `file`）⇒ 切片长度 2、逐条为
/// 「`file：message`」形态且按字典序；同一 `file` + 同一 `message` 重复两次 ⇒ 去重后
/// 一条；未归属任何元素的 `unresolved.file` 不进任何切片。
#[test]
fn 成因清单的两条成因与去重() {
    let temp = TempDir::new("notes");
    temp.write("src/a/x.ts", "export const x = 1;\n");
    let elements = [element("App.A", &["src/a/"])];
    let unresolved_files = [
        unresolved("src/a/x.ts", Some("b"), "无法解析 specifier"),
        unresolved("src/a/y.ts", None, "目标不在模型内"),
        // 同 file + 同 message 再来一次：去重后仍只有一条
        unresolved("src/a/x.ts", Some("b"), "无法解析 specifier"),
        // 未归属任何元素：不落进任何元素的成因清单
        unresolved("src/zzz/orphan.ts", None, "不在任何元素 path 下"),
    ];
    let facts = ElementFacts::build(temp.root(), &elements, &unresolved_files);

    let notes = facts.unresolved_notes("App.A");
    assert_eq!(
        notes.len(),
        2,
        "两条成因（同 file + message 去重后）：{notes:?}"
    );
    assert_eq!(
        notes[0], "src/a/x.ts：无法解析 specifier",
        "逐条为「file：message」形态（全角冒号分隔）"
    );
    assert_eq!(
        notes[1], "src/a/y.ts：目标不在模型内",
        "第二条同样点名 file 与 message"
    );
    let mut sorted = notes.to_vec();
    sorted.sort();
    assert_eq!(notes, sorted.as_slice(), "成因清单按字典序：{notes:?}");
    for note in notes {
        assert!(
            !note.contains("orphan"),
            "未归属的 `unresolved.file` 不进成因清单：{note}"
        );
    }

    assert!(
        facts.unresolved_notes("src/zzz/orphan.ts").is_empty(),
        "未归属的 file 不构成任何元素的成因键"
    );
    assert!(
        facts.unresolved_notes("App.Absent").is_empty(),
        "未在册 FQN ⇒ 空切片"
    );
    assert!(facts.unresolved_notes("").is_empty(), "空 FQN ⇒ 空切片");
}

/// 边界：被默认排除规则命中的源文件仍使元素 `has_code == true`——`matched[]` / 排除矩阵
/// 是归属与判据面的产物，不是「代码在不在」的权威；`build` 的签名里没有 `exclude` 参数，
/// 即「排除约定不参与」的编译期证据。
#[test]
fn 排除约定不参与代码存在性() {
    let temp = TempDir::new("exclude-free");
    // `**/*_test.rs` 与 `**/*.test.ts` 都在默认 13 条排除规则里
    temp.write("src/mod/thing_test.rs", "");
    temp.write("src/mod/thing.test.ts", "export const t = 1;\n");

    let facts = ElementFacts::build(temp.root(), &[element("App.Mod", &["src/mod/"])], &[]);
    assert!(
        facts.has_code("App.Mod"),
        "被排除规则命中的源文件仍让元素有代码（排除矩阵不参与本判据）"
    );
}

/// 组合：同一夹具下 `ElementFacts::build(..).has_code(fqn)` 与 `element_has_code(..)` 逐
/// 元素同值（批量只是单点的批量形态，两条 MUST NOT 分叉）。
#[test]
fn 批量与单元素形态逐元素同值() {
    let temp = TempDir::new("batch-equals-single");
    temp.write("src/a/x.ts", "export const x = 1;\n");
    temp.write("src/c/one.rs", "");
    temp.dir("src/b");

    let elements = [
        element("App.A", &["src/a/"]),
        element("App.B", &["src/b/"]),
        element("App.C", &["src/c/one.rs"]),
        element("App.Empty", &[]),
        element("App.Absent", &["src/absent/"]),
    ];
    let facts = ElementFacts::build(temp.root(), &elements, &[]);
    for entry in &elements {
        assert_eq!(
            facts.has_code(&entry.fqn),
            element_has_code(temp.root(), entry),
            "{} 的批量值与单点值必须相同",
            entry.fqn
        );
    }
}

// ---------------------------------------------------------------------------
// 边界：一次遍历的源码锚
// ---------------------------------------------------------------------------

/// 边界（源码锚）：`fact.rs` 的代码面恰一处 `walk_source_files(`、恰一处
/// `OwnerIndex::build(`，零 `entry_state` / 零 `Command::new` / 零 `std::process` / 零
/// `matched` 读取（一次遍历 + 一次归属索引，且不借排除结果反推）。
#[test]
fn 一次遍历与零进程的源码锚() {
    let own = include_str!("fact.rs");
    let source = code_only(own);

    assert_eq!(
        source.matches("walk_source_files(").count(),
        1,
        "目录遍历恰一处"
    );
    assert_eq!(
        source.matches("OwnerIndex::build(").count(),
        1,
        "归属索引恰一处"
    );
    for forbidden in [
        "entry_state",
        "Command::new",
        "std::process",
        ".matched",
        "matched_files",
    ] {
        assert!(
            !source.contains(forbidden),
            "fact.rs 代码面零 `{forbidden}`"
        );
    }
    assert_eq!(
        source.matches("pub fn element_has_code(").count(),
        1,
        "单元素形态恰一处（批量是它的底，不是第二份判据）"
    );
    assert_eq!(
        source.matches("pub fn has_import_facts(").count(),
        1,
        "第三降级判据恰一处"
    );
}

// ---------------------------------------------------------------------------
// 边界：查询面
// ---------------------------------------------------------------------------

/// 边界：`has_code("")` / `unresolved("")` ⇒ `false`；未在册 FQN ⇒ `false`；大小写敏感
/// （`app.a` ≠ `App.A`）；只读语义（两次查询同值）。
#[test]
fn 查询面边界() {
    let temp = TempDir::new("query-edges");
    temp.write("src/a/x.ts", "export const x = 1;\n");
    let facts = ElementFacts::build(temp.root(), &[element("App.A", &["src/a/"])], &[]);

    assert!(!facts.has_code(""), "空 FQN 不命中");
    assert!(!facts.unresolved(""), "空 FQN 不在 unresolved 集合");
    assert!(!facts.has_code("app.a"), "FQN 大小写敏感");
    assert!(!facts.has_code("App.Auth"), "未在册 FQN 不命中");
    assert!(facts.has_code("App.A"), "在册 FQN 命中");

    assert_eq!(
        facts.has_code("App.A"),
        facts.has_code("App.A"),
        "同一查询两次同值（只读语义）"
    );
    let default = ElementFacts::default();
    assert!(
        !default.has_code("App.A") && !default.unresolved("App.A"),
        "`Default` 是两空集合（零元素时零 panic）"
    );
}

// ---------------------------------------------------------------------------
// 正向 / 异常：第三降级判据（引入方视角）
// ---------------------------------------------------------------------------

/// 正向：`edges` 含 `App.A → App.B` ⇒ `has_import_facts(edges, "App.A") == true`，而
/// `"App.B"` 为 `false`（只作为 `to` 出现不算「引入方有事实」）。
#[test]
fn 引入方视角的事实判据() {
    let edges = vec![edge("App.A", "App.B")];
    assert!(
        has_import_facts(&edges, "App.A"),
        "作为 `from` 出现即有跨元素事实"
    );
    assert!(
        !has_import_facts(&edges, "App.B"),
        "只作为 `to` 出现不算事实（判据只看引入方）"
    );
    assert!(!has_import_facts(&edges, "App.C"), "未出现的元素零事实");
}

/// 异常：退化输入——空 `edges` ⇒ `false`；`fqn = ""` ⇒ `false`；同 `from` 多条边 ⇒
/// `true`（首条即返回）；超长 FQN 与含 `\n` / emoji 的 FQN ⇒ `false` 且零 panic。
#[test]
fn 事实判据的退化输入() {
    let empty: Vec<DependencyEdge> = Vec::new();
    assert!(!has_import_facts(&empty, "App.A"), "空边集 ⇒ 零事实");
    assert!(!has_import_facts(&empty, ""), "空 FQN 在空边集上 ⇒ false");

    let edges = vec![edge("App.A", "App.B"), edge("App.A", "App.C")];
    assert!(
        has_import_facts(&edges, "App.A"),
        "同 `from` 多条边 ⇒ true（首条即返回）"
    );
    assert!(
        !has_import_facts(&edges, ""),
        "空 FQN 不是任何边的 `from` ⇒ false"
    );

    let long = "A".repeat(1000);
    assert!(
        !has_import_facts(&edges, &long),
        "超长 FQN ⇒ false 且零 panic"
    );
    let weird = "App.A\n\u{0}🧪";
    assert!(
        !has_import_facts(&edges, weird),
        "含换行 / NUL / emoji 的 FQN ⇒ false 且零 panic"
    );
    assert!(
        has_import_facts(&[edge("", "App.B")], ""),
        "空串恰为某条边的 `from` 时如实为 true（零校验、零裁剪）"
    );
}

// ---------------------------------------------------------------------------
// 边界：规模
// ---------------------------------------------------------------------------

/// 边界：1000 元素 × 1000 边——`build` 与 `has_import_facts` 正确且不爆时。
#[test]
fn 规模边界() {
    let temp = TempDir::new("scale");
    const COUNT: usize = 1000;
    let mut elements: Vec<ArchiElement> = Vec::with_capacity(COUNT);
    for index in 0..COUNT {
        let path = format!("src/e{index}/");
        elements.push(element(&format!("App.E{index}"), &[path.as_str()]));
        // 偶数元素落盘、奇数留空：两集合各有一半，可被断言（不是恒真夹具）
        if index.is_multiple_of(2) {
            let file = format!("src/e{index}/mod.rs");
            temp.write(&file, "");
        }
    }
    let facts = ElementFacts::build(temp.root(), &elements, &[]);

    assert!(facts.has_code("App.E0"), "落盘的偶数元素命中");
    assert!(!facts.has_code("App.E1"), "未落盘的奇数元素不命中");
    assert!(facts.has_code("App.E998"), "末尾偶数元素命中");
    assert!(
        !facts.has_code("App.E999"),
        "末尾奇数元素不命中（规模不改变判据）"
    );

    let mut edges: Vec<DependencyEdge> = Vec::with_capacity(COUNT);
    for index in 0..COUNT {
        edges.push(edge(&format!("App.E{index}"), "App.E0"));
    }
    assert!(
        has_import_facts(&edges, "App.E999"),
        "末尾元素有事实（线性扫描覆盖全表）"
    );
    assert!(
        !has_import_facts(&edges, "App.Absent"),
        "规模边界上未出现元素仍零事实"
    );
}
