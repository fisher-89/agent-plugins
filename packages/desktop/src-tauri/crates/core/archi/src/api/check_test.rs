//! `api::check`（十二条判据单点求值）的单元测试：`category_of` 八组、求值序（并列段 →
//! 接线段）、十二值逐条正反（`apiMissing` / `apiUnexpected` / `docMissing` /
//! `apiEntryMissing` / `apiUnfulfilled` / `apiUndeclared` / `apiRelationMismatch` /
//! `apiShadowing` / `apiNestedCrossCrate` / `protocolForeignDep` / `protocolUndeclaredDep` /
//! `protocolUnlinked`）与出路文案（原生协议口径）。
//!
//! 零 mock：判据吃 `ApiCheckInput` 的纯数据（协议声明集 / 符号集 / 文档存在性 / 接线
//! 事实 / 元素事实），夹具按判据口径直接构造；只有 `apiUnexpected` / `apiMissing` 两支
//! 需要盘上事实，用真实临时目录落空文件。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::extract::{
    ApiParam, ApiSymbol, ApiSymbolKind, ApiType, ProtocolImport, ProtocolSet, SymbolFace,
    Visibility,
};
use crate::drift::fact::ElementFacts;
use crate::drift::report::{ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind};
use crate::dto::{ArchiElement, ArchiRelation, ElementKind, NodeMark};

use super::check::{category_of, check};
use super::ApiCheckInput;

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-check-test-{}-{}-{}",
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
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 夹具
// ---------------------------------------------------------------------------

/// 元素构造器（`api` 三态与 `entry` 原文直传）。
fn element(fqn: &str, paths: &[&str], entry: Option<&str>, api: Option<&str>) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: api.map(str::to_owned),
        entry: entry.map(str::to_owned),
        path: paths.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01-test.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    }
}

/// 函数符号（`Function` 形态 / `External`）。
fn function(name: &str, owner: Option<&str>) -> ApiSymbol {
    ApiSymbol {
        name: name.to_owned(),
        owner: owner.map(str::to_owned),
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params: Vec::<ApiParam>::new(),
        returns: ApiType::Str,
        throw: None,
        is_async: false,
        line: 1,
        file: "src/lib.rs".to_owned(),
        visibility: Visibility::External,
    }
}

/// 类型符号（`Type` 形态 / `External`）。
fn type_symbol(name: &str) -> ApiSymbol {
    let mut symbol = function(name, None);
    symbol.kind = ApiSymbolKind::Type;
    symbol
}

/// 协议声明集（op 名单 + 类型名单 + 可选依赖事实 + 见证）。
fn protocol(
    ops: &[&str],
    types: &[&str],
    imports: Vec<ProtocolImport>,
    witnessed: bool,
) -> ProtocolSet {
    let mut set = ProtocolSet {
        witnessed,
        imports,
        ..ProtocolSet::default()
    };
    for op in ops {
        set.symbols.push(function(op, None));
    }
    for name in types {
        set.symbols.push(type_symbol(name));
    }
    set
}

/// 一条协议依赖事实。
fn import(path: &str, names: &[&str], is_protocol: bool, line: u32) -> ProtocolImport {
    ProtocolImport {
        path: path.to_owned(),
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        protocol: is_protocol,
        line,
    }
}

/// 判据求值的最小装配（`doc_present` 默认全在盘、`wired` 默认全接线——只有被测支
/// 按需改）。
struct Fixture {
    root: PathBuf,
    elements: Vec<ArchiElement>,
    relations: Vec<ArchiRelation>,
    protocols: BTreeMap<String, ProtocolSet>,
    protocol_rel: BTreeMap<String, String>,
    symbols: BTreeMap<String, Vec<ApiSymbol>>,
    doc_present: BTreeMap<String, bool>,
    wired: BTreeMap<String, bool>,
    facts: ElementFacts,
}

impl Fixture {
    fn new(root: &Path, elements: Vec<ArchiElement>) -> Self {
        let mut doc_present = BTreeMap::new();
        let mut wired = BTreeMap::new();
        let mut symbols = BTreeMap::new();
        for element in &elements {
            doc_present.insert(element.fqn.clone(), true);
            wired.insert(element.fqn.clone(), true);
            symbols.insert(element.fqn.clone(), Vec::new());
        }
        Fixture {
            root: root.to_path_buf(),
            elements,
            relations: Vec::new(),
            protocols: BTreeMap::new(),
            protocol_rel: BTreeMap::new(),
            symbols,
            doc_present,
            wired,
            facts: ElementFacts::default(),
        }
    }

    fn with_protocol(mut self, fqn: &str, rel: &str, set: ProtocolSet) -> Self {
        self.protocols.insert(fqn.to_owned(), set);
        self.protocol_rel.insert(fqn.to_owned(), rel.to_owned());
        self
    }

    fn with_symbols(mut self, fqn: &str, symbols: Vec<ApiSymbol>) -> Self {
        self.symbols.insert(fqn.to_owned(), symbols);
        self
    }

    fn with_doc(mut self, fqn: &str, present: bool) -> Self {
        self.doc_present.insert(fqn.to_owned(), present);
        self
    }

    fn with_wired(mut self, fqn: &str, wired: bool) -> Self {
        self.wired.insert(fqn.to_owned(), wired);
        self
    }

    fn with_relation(mut self, relation: ArchiRelation) -> Self {
        self.relations.push(relation);
        self
    }

    fn run(&self) -> Vec<ArchiApiFinding> {
        check(ApiCheckInput {
            root: &self.root,
            elements: &self.elements,
            relations: &self.relations,
            protocols: &self.protocols,
            protocol_rel: &self.protocol_rel,
            symbols: &self.symbols,
            doc_present: &self.doc_present,
            wired: &self.wired,
            facts: &self.facts,
        })
    }
}

/// 关系夹具（`apis` / `types` 两名单）。
fn relation(from: &str, to: &str, apis: &[&str], types: &[&str]) -> ArchiRelation {
    ArchiRelation {
        from: from.to_owned(),
        to: to.to_owned(),
        description: Some("测试关系".to_owned()),
        mark: crate::dto::EdgeMark::None,
        reason: None,
        apis: apis.iter().map(|name| (*name).to_owned()).collect(),
        types: types.iter().map(|name| (*name).to_owned()).collect(),
    }
}

/// 取某一 kind 的全部 finding（取所有权：调用点可直接喂 `fixture.run()` 的返回值）。
fn of_kind(findings: Vec<ArchiApiFinding>, kind: ArchiApiFindingKind) -> Vec<ArchiApiFinding> {
    findings
        .into_iter()
        .filter(|finding| finding.kind == kind)
        .collect()
}

// ---------------------------------------------------------------------------
// 词表与分类
// ---------------------------------------------------------------------------

/// 正向（AC-4）：`category_of` 八组——`entry` / `contract` / `relation` / `reexport` /
/// `nesting` / `protocol` / `doc` / `api`；十二值逐值有类、去重后恰八组。
#[test]
fn category_of八组与十二值穷尽() {
    let kinds = ArchiApiFindingKind::ALL;
    assert_eq!(kinds.len(), 12, "`ArchiApiFindingKind` 恰 12 值");
    let mut groups: Vec<&'static str> = kinds.iter().map(|kind| category_of(*kind)).collect();
    let mut deduped = groups.clone();
    deduped.sort();
    deduped.dedup();
    assert_eq!(
        deduped,
        vec!["api", "contract", "doc", "entry", "nesting", "protocol", "reexport", "relation"],
        "八组词表（`protocol` 新增、`api` 换名、`constructor` 删）"
    );
    assert_eq!(
        category_of(ArchiApiFindingKind::ApiMissing),
        "api",
        "`schema` 改名 `api`"
    );
    assert_eq!(
        category_of(ArchiApiFindingKind::ProtocolForeignDep),
        "protocol",
        "协议两闸与接线段同组"
    );
    groups.sort_unstable();
    groups.dedup();
    assert_eq!(groups.len(), 8, "去重后恰八组");
}

// ---------------------------------------------------------------------------
// 并列段 ⓐⓑⓒ
// ---------------------------------------------------------------------------

/// 正向：协议地址可派生而 i 文件不在盘 ⇒ `apiMissing`（warn，`api` 组）；归档在盘则零条。
#[test]
fn apiMissing判据在盘与不在盘() {
    let temp = TempDir::new("api-missing");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    let fixture = Fixture::new(temp.root(), vec![probe.clone()]);
    let missing = of_kind(fixture.run(), ArchiApiFindingKind::ApiMissing);
    assert_eq!(missing.len(), 1, "协议不在盘 ⇒ 一条 `apiMissing`");
    assert_eq!(
        missing[0].tier,
        ApiFindingSeverity::Warn,
        "`apiMissing` 恒 warn"
    );
    assert!(
        missing[0].message.contains("src/alpha/index.i.ts"),
        "文案点名期望落点：{}",
        missing[0].message
    );

    temp.write(
        "src/alpha/index.i.ts",
        "export declare function go(): string;\n",
    );
    let second = Fixture::new(temp.root(), vec![probe]).with_protocol(
        fqn,
        "src/alpha/index.i.ts",
        protocol(&["go"], &[], Vec::new(), true),
    );
    assert!(
        of_kind(second.run(), ArchiApiFindingKind::ApiMissing).is_empty(),
        "协议在盘 ⇒ 零 `apiMissing`"
    );
}

/// 正向：`api = "none"` 而派生协议地址上 i 文件在盘 ⇒ `apiUnexpected`（error，自相矛盾）；
/// 文件不在盘 ⇒ 零条。
#[test]
fn apiUnexpected判据协议在盘() {
    let temp = TempDir::new("api-unexpected");
    let fqn = "App.Core.Alpha";
    let probe = element(
        fqn,
        &["src/alpha/"],
        Some("src/alpha/index.ts"),
        Some("none"),
    );
    let before = Fixture::new(temp.root(), vec![probe.clone()]);
    assert!(
        of_kind(before.run(), ArchiApiFindingKind::ApiUnexpected).is_empty(),
        "盘上无协议 ⇒ 零 `apiUnexpected`"
    );

    temp.write(
        "src/alpha/index.i.ts",
        "export declare function go(): string;\n",
    );
    let after = Fixture::new(temp.root(), vec![probe]);
    let unexpected = of_kind(after.run(), ArchiApiFindingKind::ApiUnexpected);
    assert_eq!(unexpected.len(), 1, "`api = \"none\"` 而 i 文件在盘 ⇒ 一条");
    assert_eq!(
        unexpected[0].tier,
        ApiFindingSeverity::Error,
        "自相矛盾恒 error"
    );
}

/// 正向：派生文档不在盘 ⇒ `docMissing`（与 `api` 三态无关）；在盘 ⇒ 零条。
#[test]
fn docMissing与api三态无关() {
    let temp = TempDir::new("doc-missing");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], None, Some("none"));
    let absent = Fixture::new(temp.root(), vec![probe.clone()]).with_doc(fqn, false);
    let missing = of_kind(absent.run(), ArchiApiFindingKind::DocMissing);
    assert_eq!(missing.len(), 1, "文档不在盘 ⇒ 一条");
    assert!(
        missing[0].message.contains("App/Core/Alpha.md"),
        "文案点名派生文档：{}",
        missing[0].message
    );

    let present = Fixture::new(temp.root(), vec![probe]).with_doc(fqn, true);
    assert!(
        of_kind(present.run(), ArchiApiFindingKind::DocMissing).is_empty(),
        "文档在盘 ⇒ 零条"
    );
}

/// 正向：未声明入口 ⇒ `apiEntryMissing`；`entry = "none"` 与有可用入口 ⇒ 零条。
#[test]
fn apiEntryMissing三态() {
    let temp = TempDir::new("entry-missing");
    let fqn = "App.Core.Alpha";
    let undeclared = Fixture::new(
        temp.root(),
        vec![element(fqn, &["src/alpha/"], None, Some("none"))],
    );
    assert_eq!(
        of_kind(undeclared.run(), ArchiApiFindingKind::ApiEntryMissing).len(),
        1,
        "未声明入口 ⇒ 一条"
    );

    let disabled = Fixture::new(
        temp.root(),
        vec![element(fqn, &["src/alpha/"], Some("none"), Some("none"))],
    );
    assert!(
        of_kind(disabled.run(), ArchiApiFindingKind::ApiEntryMissing).is_empty(),
        "`entry = \"none\"` ⇒ 零条"
    );
}

// ---------------------------------------------------------------------------
// 实现段 ①②
// ---------------------------------------------------------------------------

/// 正向：协议声明集的 op 在实现导出集里没有 ⇒ `apiUnfulfilled`（有代码 error / 无代码
/// warn）；实现补齐后零条；文案带原生协议出路（零旧 IDL 词汇）。
#[test]
fn apiUnfulfilled与出路文案() {
    let temp = TempDir::new("unfulfilled");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.rs"), None);
    temp.write(
        "src/alpha/index.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    let missing = Fixture::new(temp.root(), vec![probe.clone()])
        .with_protocol(
            fqn,
            "src/alpha/index.i.rs",
            protocol(&["load", "save"], &[], Vec::new(), true),
        )
        .with_symbols(fqn, vec![function("load", None)]);
    let findings = of_kind(missing.run(), ArchiApiFindingKind::ApiUnfulfilled);
    assert_eq!(findings.len(), 1, "协议有、实现无 ⇒ 一条");
    assert!(
        findings[0].message.contains("save"),
        "文案点名缺的实现：{}",
        findings[0].message
    );
    for forbidden in ["$defs", "x-function", "Protocol", "as <别名>"] {
        assert!(
            !findings[0].message.contains(forbidden),
            "出路句零旧 IDL 词汇 `{forbidden}`：{}",
            findings[0].message
        );
    }
    assert!(
        findings[0].message.contains("impl Ops for ()"),
        "Rust 出路句点明见证写法：{}",
        findings[0].message
    );

    let complete = Fixture::new(temp.root(), vec![probe])
        .with_protocol(
            fqn,
            "src/alpha/index.i.rs",
            protocol(&["load"], &[], Vec::new(), true),
        )
        .with_symbols(fqn, vec![function("load", None)]);
    assert!(
        of_kind(complete.run(), ArchiApiFindingKind::ApiUnfulfilled).is_empty(),
        "协议与实现齐备 ⇒ 零条"
    );
}

/// 正向：实现导出集里有 external 非 Function 类型不在协议声明集 ⇒ `apiUndeclared`；
/// 写进协议后零条。
#[test]
fn apiUndeclared只报非Function() {
    let temp = TempDir::new("undeclared");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    let fixture = Fixture::new(temp.root(), vec![probe.clone()])
        .with_protocol(
            fqn,
            "src/alpha/index.i.rs",
            protocol(&["load"], &["Declared"], Vec::new(), true),
        )
        .with_symbols(
            fqn,
            vec![
                function("load", None),
                type_symbol("Thing"),
                type_symbol("Declared"),
            ],
        );
    let findings = of_kind(fixture.run(), ArchiApiFindingKind::ApiUndeclared);
    assert_eq!(findings.len(), 1, "未声明的 external 类型 ⇒ 一条");
    assert!(
        findings[0].message.contains("Thing"),
        "文案点名未声明的类型：{}",
        findings[0].message
    );
    assert!(
        !findings[0].message.contains("Declared"),
        "已声明者不报：{}",
        findings[0].message
    );

    let declared = Fixture::new(temp.root(), vec![probe])
        .with_protocol(
            fqn,
            "src/alpha/index.i.rs",
            protocol(&["load"], &["Thing", "Declared"], Vec::new(), true),
        )
        .with_symbols(
            fqn,
            vec![
                function("load", None),
                type_symbol("Thing"),
                type_symbol("Declared"),
            ],
        );
    assert!(
        of_kind(declared.run(), ArchiApiFindingKind::ApiUndeclared).is_empty(),
        "类型写进协议 ⇒ 零条"
    );
}

// ---------------------------------------------------------------------------
// pair 锚点
// ---------------------------------------------------------------------------

/// 正向：关系 `apis` / `types` 名单里的名字不在目标元素协议声明集 ⇒
/// `apiRelationMismatch`；目标无协议（协议地址不可判）⇒ 跳过不报。
#[test]
fn apiRelationMismatch读协议声明集() {
    let temp = TempDir::new("relation-mismatch");
    let from = "App.Core.Consumer";
    let target = "App.Core.Provider";
    let fixture = Fixture::new(
        temp.root(),
        vec![
            element(
                from,
                &["src/consumer/"],
                Some("src/consumer/index.ts"),
                None,
            ),
            element(
                target,
                &["src/provider/"],
                Some("src/provider/index.ts"),
                None,
            ),
        ],
    )
    .with_protocol(
        target,
        "src/provider/index.i.rs",
        protocol(&["load"], &["Thing"], Vec::new(), true),
    )
    .with_relation(relation(from, target, &["load"], &["Thing", "Ghost"]));
    let findings = of_kind(fixture.run(), ArchiApiFindingKind::ApiRelationMismatch);
    assert_eq!(findings.len(), 1, "名单外的名字恰一条");
    assert!(
        findings[0].message.contains("Ghost"),
        "文案点名名单外的名字：{}",
        findings[0].message
    );

    let no_target_protocol = Fixture::new(
        temp.root(),
        vec![
            element(
                from,
                &["src/consumer/"],
                Some("src/consumer/index.ts"),
                None,
            ),
            element(target, &["src/provider/"], None, Some("none")),
        ],
    )
    .with_relation(relation(from, target, &["anything"], &[]));
    assert!(
        of_kind(
            no_target_protocol.run(),
            ArchiApiFindingKind::ApiRelationMismatch
        )
        .is_empty(),
        "目标无协议 ⇒ 跳过不报"
    );
}

/// 正向：父协议与直接子元素协议的类型名交集非空 ⇒ `apiShadowing`（父元素锚点）。
#[test]
fn apiShadowing父子协议类型名互斥() {
    let temp = TempDir::new("shadowing");
    let parent = "App.Core";
    let child = "App.Core.Alpha";
    let fixture = Fixture::new(
        temp.root(),
        vec![
            element(parent, &["src/"], Some("src/index.ts"), None),
            element(child, &["src/alpha/"], Some("src/alpha/index.ts"), None),
        ],
    )
    .with_protocol(
        parent,
        "src/index.i.ts",
        protocol(&[], &["Thing"], Vec::new(), true),
    )
    .with_protocol(
        child,
        "src/alpha/index.i.ts",
        protocol(&["load"], &["Thing", "Other"], Vec::new(), true),
    );
    let findings = of_kind(fixture.run(), ArchiApiFindingKind::ApiShadowing);
    assert_eq!(findings.len(), 1, "交集非空 ⇒ 一条");
    assert_eq!(findings[0].element.as_deref(), Some(parent), "父元素锚点");
    assert_eq!(
        findings[0].target.as_deref(),
        Some(child),
        "子元素作 target"
    );
    assert!(
        findings[0].message.contains("Thing"),
        "文案点名交集：{}",
        findings[0].message
    );
}

/// 正向：嵌套元素父子跨 crate 根 ⇒ `apiNestedCrossCrate`；同 crate ⇒ 零条。
#[test]
fn apiNestedCrossCrate按包根判() {
    let temp = TempDir::new("nested-cross-crate");
    let parent = "Backend.Core";
    let child = "Backend.Core.Alpha";
    let cross = Fixture::new(
        temp.root(),
        vec![
            element(parent, &["crates/core/alpha/"], None, Some("none")),
            element(child, &["crates/infra/beta/"], None, Some("none")),
        ],
    );
    assert_eq!(
        of_kind(cross.run(), ArchiApiFindingKind::ApiNestedCrossCrate).len(),
        1,
        "父子包根不同 ⇒ 一条"
    );

    let same = Fixture::new(
        temp.root(),
        vec![
            element(parent, &["crates/core/alpha/"], None, Some("none")),
            element(child, &["crates/core/alpha/sub/"], None, Some("none")),
        ],
    );
    assert!(
        of_kind(same.run(), ArchiApiFindingKind::ApiNestedCrossCrate).is_empty(),
        "同 crate ⇒ 零条"
    );
}

// ---------------------------------------------------------------------------
// 红线段两闸（射程 = 收录集）
// ---------------------------------------------------------------------------

/// 正向（R1a）：协议 `use` / `import` 指向非协议文件 ⇒ `protocolForeignDep`（error）；
/// 指向别的元素的协议文件 / std / 外部库 ⇒ 零条；不在收录集的元素零 finding（射程）。
#[test]
fn protocolForeignDep射程是收录集() {
    let temp = TempDir::new("foreign-dep");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    let fixture = Fixture::new(temp.root(), vec![probe.clone()]).with_protocol(
        fqn,
        "src/alpha/index.i.rs",
        protocol(
            &["load"],
            &[],
            vec![
                import("crate::core::beta", &["Thing"], false, 3),
                import("crate::core::gamma::api_gen", &["Other"], true, 4),
                import("serde", &["Serialize"], false, 5),
            ],
            true,
        ),
    );
    let findings = of_kind(fixture.run(), ArchiApiFindingKind::ProtocolForeignDep);
    assert_eq!(findings.len(), 1, "非协议文件的实现引用恰一条");
    assert_eq!(findings[0].tier, ApiFindingSeverity::Error, "两闸恒 error");
    assert!(
        findings[0].message.contains("crate::core::beta"),
        "文案点名违规路径：{}",
        findings[0].message
    );

    // 射程：不在收录集（`protocols` 无该元素）⇒ 零 finding
    let outside = Fixture::new(temp.root(), vec![probe]);
    assert!(
        of_kind(outside.run(), ArchiApiFindingKind::ProtocolForeignDep).is_empty(),
        "非收录集元素零 finding"
    );
}

/// 正向（R1b）：协议 `use` / `import` 到的名字未列在 relation 的 `apis ∪ types` ⇒
/// `protocolUndeclaredDep`（error）；列进名单后零条。
#[test]
fn protocolUndeclaredDep读relation名单() {
    let temp = TempDir::new("undeclared-dep");
    let from = "App.Core.Alpha";
    let target = "App.Core.Beta";
    let build = |listed: &[&str]| {
        Fixture::new(
            temp.root(),
            vec![
                element(from, &["src/alpha/"], Some("src/alpha/index.ts"), None),
                element(target, &["src/beta/"], Some("src/beta/index.ts"), None),
            ],
        )
        .with_protocol(
            from,
            "src/alpha/index.i.rs",
            protocol(
                &["load"],
                &[],
                vec![import("crate::core::beta::api_gen", &["Thing"], true, 2)],
                true,
            ),
        )
        .with_relation(relation(from, target, listed, &[]))
    };

    let missing = of_kind(build(&[]).run(), ArchiApiFindingKind::ProtocolUndeclaredDep);
    assert_eq!(missing.len(), 1, "名单未列 ⇒ 一条");
    assert!(
        missing[0].message.contains("Thing"),
        "文案点名未列的名字：{}",
        missing[0].message
    );
    assert_eq!(missing[0].tier, ApiFindingSeverity::Error, "两闸恒 error");

    let listed = of_kind(
        build(&["Thing"]).run(),
        ArchiApiFindingKind::ProtocolUndeclaredDep,
    );
    assert!(listed.is_empty(), "列进 relation 的 apis ⇒ 零条");
}

// ---------------------------------------------------------------------------
// 两闸射程（D-12）：构造恒等收录集 ∩ 在盘，源码零第二份遍历
// ---------------------------------------------------------------------------

/// 正向 / 异常（D-12 射程同源）：收录集 ∩ 在盘才进 `input.protocols`，盘上非收录集的
/// `*.i.*`（含外源 `use`）零 finding；两闸只对在册协议报 `protocolForeignDep` 一条；
/// `check.rs` 源码自证：两闸只读 `input.protocols`，零收录集遍历 / 零读盘。
#[test]
fn 两闸射程恒等收录集且盘上非收录集零finding() {
    let temp = TempDir::new("gate-range");
    let fqn = "App.Core.Alpha";
    temp.write(
        "src/alpha/index.i.rs",
        "pub trait Ops {\n    fn load(&self);\n}\nuse crate::other::Thing;\n",
    );
    temp.write(
        "src/loose/ghost.i.rs",
        "pub trait Ops {\n    fn ghost(&self);\n}\nuse crate::foreign::Ghost;\n",
    );
    let elements = vec![element(
        fqn,
        &["src/alpha/"],
        Some("src/alpha/index.rs"),
        None,
    )];

    let snapshot = crate::api::load_contracts(temp.root(), &elements).expect("装载应成功");
    assert!(
        snapshot.protocols.contains_key(fqn),
        "收录集 ∩ 在盘 ⇒ 进协议声明集"
    );
    assert!(
        !snapshot
            .protocol_rel
            .values()
            .any(|rel| rel == "src/loose/ghost.i.rs"),
        "盘上非收录集 `.i.*` 不入协议地址表"
    );

    let findings = check(ApiCheckInput {
        root: temp.root(),
        elements: &elements,
        relations: &[],
        protocols: &snapshot.protocols,
        protocol_rel: &snapshot.protocol_rel,
        symbols: &snapshot.symbols,
        doc_present: &snapshot.doc_present,
        wired: &snapshot.wired,
        facts: &ElementFacts::default(),
    });
    let foreign: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ProtocolForeignDep)
        .collect();
    assert_eq!(
        foreign.len(),
        1,
        "只有收录集内那条非协议 `use` 报一条：{findings:?}"
    );
    assert!(
        foreign[0].message.contains("crate::other")
            && foreign[0].message.contains("src/alpha/index.i.rs"),
        "文案点名违规路径与协议地址：{}",
        foreign[0].message
    );
    assert!(
        foreign
            .iter()
            .all(|finding| !finding.message.contains("ghost.i.rs")),
        "盘上非收录集 `.i.*` 零 finding"
    );

    // 源码自证（D-12）：两闸只读 `input.protocols`——零收录集遍历、零读盘
    let source = include_str!("check.rs");
    for forbidden in [
        "protocol_addresses(",
        "addresses_of(",
        "elements_of(",
        "fs::read",
        "read_to_string",
    ] {
        assert!(
            !source.contains(forbidden),
            "`check.rs` 零第二份收录集遍历 / 零读盘：`{forbidden}`"
        );
    }
    assert!(
        source.matches("input.protocols.get(").count() >= 2,
        "两闸射程来自 `input.protocols`（构造恒等收录集 ∩ 在盘）"
    );
}

// ---------------------------------------------------------------------------
// 接线段 protocolUnlinked（元素锚点、逐元素至多一条）
// ---------------------------------------------------------------------------

/// 正向：未接线（S1）⇒ 一条 `protocolUnlinked`（warn，文案点 S1 与期望落点文件）；
/// 接线但缺见证（S2）⇒ 一条（文案点 S2）；TS 类协议缺构造面认领（S3）⇒ 一条（文案点
/// `constructor` 与实现入口）；S1 与 S2 同时缺 ⇒ 仍只一条且两条链接都点名；
/// 齐备 ⇒ 零条。
#[test]
fn protocolUnlinked三链接分层() {
    let temp = TempDir::new("unlinked");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    let base = |wired: bool, witnessed: bool| {
        Fixture::new(temp.root(), vec![probe.clone()])
            .with_protocol(
                fqn,
                "src/alpha/index.i.rs",
                protocol(&["load"], &[], Vec::new(), witnessed),
            )
            .with_wired(fqn, wired)
    };

    let s1 = of_kind(
        base(false, true).run(),
        ArchiApiFindingKind::ProtocolUnlinked,
    );
    assert_eq!(s1.len(), 1, "未接线 ⇒ 逐元素至多一条");
    assert_eq!(s1[0].tier, ApiFindingSeverity::Warn, "接线段恒 warn");
    assert!(
        s1[0].message.contains("S1") && s1[0].message.contains("src/alpha/index.i.rs"),
        "文案点 S1 与期望落点：{}",
        s1[0].message
    );

    let s2 = of_kind(
        base(true, false).run(),
        ArchiApiFindingKind::ProtocolUnlinked,
    );
    assert_eq!(s2.len(), 1, "缺见证 ⇒ 一条");
    assert!(
        s2[0].message.contains("S2") && s2[0].message.contains("impl Ops for ()"),
        "文案点 S2 与见证写法：{}",
        s2[0].message
    );

    // S3：TS 类协议（`export declare class` = `Type` + `face = Both`）缺类值侧认领
    let mut class_set = protocol(&["load"], &[], Vec::new(), true);
    let mut widget = type_symbol("Widget");
    widget.face = SymbolFace::Both;
    class_set.symbols.push(widget);
    let s3 = of_kind(
        Fixture::new(temp.root(), vec![probe.clone()])
            .with_protocol(fqn, "src/alpha/index.i.ts", class_set)
            .with_wired(fqn, true)
            .run(),
        ArchiApiFindingKind::ProtocolUnlinked,
    );
    assert_eq!(s3.len(), 1, "TS 类协议缺构造面认领 ⇒ 一条");
    assert!(
        s3[0].message.contains("S3")
            && s3[0].message.contains("constructor")
            && s3[0].message.contains("src/alpha/index.ts"),
        "文案点 S3 / constructor 与期望落点：{}",
        s3[0].message
    );

    // 同一元素同时缺 S1 与 S2 ⇒ 仍只一条，文案点明两条缺失链接
    let both = of_kind(
        base(false, false).run(),
        ArchiApiFindingKind::ProtocolUnlinked,
    );
    assert_eq!(both.len(), 1, "同一元素至多一条 `protocolUnlinked`");
    assert!(
        both[0].message.contains("S1") && both[0].message.contains("S2"),
        "文案点明全部缺失链接：{}",
        both[0].message
    );

    let linked = base(true, true).run();
    assert!(
        of_kind(linked.clone(), ArchiApiFindingKind::ProtocolUnlinked).is_empty(),
        "接线 + 见证齐备 ⇒ 零条"
    );
    for forbidden in ["apiRefMissing", "apiConstructorDeclared", "schemaMissing"] {
        assert!(
            !linked
                .iter()
                .any(|finding| finding.kind.as_str() == forbidden),
            "退役词 `{forbidden}` 零命中"
        );
    }
}

// ---------------------------------------------------------------------------
// 出路文案按语言分派与跨元素依赖名单（本变更）
// ---------------------------------------------------------------------------

/// 正向：`apiUnfulfilled` 的出路句按入口语言分派——TS 入口给 `export function` /
/// `satisfies typeof apiGen.<名>;`，且两语言文案均零旧 IDL 词汇。
#[test]
fn remedies按语言分派母语口径() {
    let temp = TempDir::new("remedies-ts");
    let fqn = "App.Core.Alpha";
    temp.write(
        "src/alpha/index.ts",
        "export function load(): string { return ''; }\n",
    );
    let probe = element(fqn, &["src/alpha/"], Some("src/alpha/index.ts"), None);
    let fixture = Fixture::new(temp.root(), vec![probe])
        .with_protocol(
            fqn,
            "src/alpha/index.i.ts",
            protocol(&["load"], &[], Vec::new(), true),
        )
        .with_symbols(fqn, Vec::new());
    let findings = of_kind(fixture.run(), ArchiApiFindingKind::ApiUnfulfilled);
    assert_eq!(findings.len(), 1, "协议有、实现无 ⇒ 一条");
    let message = &findings[0].message;
    assert!(
        message.contains("export function") && message.contains("export const"),
        "TS 出路句点名实现形态：{message}"
    );
    assert!(
        message.contains("satisfies typeof apiGen."),
        "TS 出路句点名见证写法：{message}"
    );
    for forbidden in [
        "<C>Protocol",
        "$defs",
        "x-function",
        "as <别名>",
        "impl Ops for ()",
    ] {
        assert!(
            !message.contains(forbidden),
            "TS 出路句零旧词汇 / 零他语言写法 `{forbidden}`：{message}"
        );
    }
}

/// 正向：`protocolUndeclaredDep` 把 `relation.types` 也当合法名单——列进 types 后零条；
/// 两名单皆空 ⇒ 一条（error 档）。
#[test]
fn protocolUndeclaredDep接受types名单() {
    let temp = TempDir::new("undeclared-dep-types");
    let from = "App.Core.Alpha";
    let target = "App.Core.Beta";
    let build = |apis: &[&str], types: &[&str]| {
        Fixture::new(
            temp.root(),
            vec![
                element(from, &["src/alpha/"], Some("src/alpha/index.ts"), None),
                element(target, &["src/beta/"], Some("src/beta/index.ts"), None),
            ],
        )
        .with_protocol(
            from,
            "src/alpha/index.i.rs",
            protocol(
                &["load"],
                &[],
                vec![import("crate::core::beta::api_gen", &["Thing"], true, 2)],
                true,
            ),
        )
        .with_relation(relation(from, target, apis, types))
    };

    let missing = of_kind(
        build(&[], &[]).run(),
        ArchiApiFindingKind::ProtocolUndeclaredDep,
    );
    assert_eq!(missing.len(), 1, "两名单皆空 ⇒ 一条");
    assert_eq!(missing[0].tier, ApiFindingSeverity::Error, "两闸恒 error");
    let in_types = of_kind(
        build(&[], &["Thing"]).run(),
        ArchiApiFindingKind::ProtocolUndeclaredDep,
    );
    assert!(in_types.is_empty(), "列进 relation 的 types ⇒ 零条");
}

/// 边界 / 正向（C6 · 求值顺序）：并列段 ⓐ `apiMissing` → ⓑ `docMissing` → ⓒ
/// `apiEntryMissing` 三条同报（互不遮蔽）；协议未在盘 ⇒ 实现段短路（不产 `apiUndeclared`）。
#[test]
fn 求值顺序与协议缺席短路() {
    let temp = TempDir::new("eval-order");
    let fqn = "App.Core.Alpha";
    let probe = element(fqn, &["src/alpha/"], None, Some("./src/alpha/index.i.ts"));
    let fixture = Fixture::new(temp.root(), vec![probe])
        .with_doc(fqn, false)
        .with_symbols(fqn, vec![type_symbol("Leaked")]);
    let findings = fixture.run();
    let kinds: Vec<ArchiApiFindingKind> = findings.iter().map(|finding| finding.kind).collect();
    assert_eq!(
        kinds,
        vec![
            ArchiApiFindingKind::ApiMissing,
            ArchiApiFindingKind::DocMissing,
            ArchiApiFindingKind::ApiEntryMissing,
        ],
        "并列段三支按 ⓐ→ⓑ→ⓒ 顺序同报（互不遮蔽）"
    );
    assert!(
        !kinds.contains(&ArchiApiFindingKind::ApiUndeclared),
        "协议未在盘 ⇒ 实现段短路（不产 apiUndeclared）"
    );
}
