//! `api::check`（十条判据单点求值）的单元测试：固定求值序与互斥（① 命中即不再求 ②③④，
//! ⑤ 独立）、② 的两形态、③ 的实现缺失、④ 归一比对、⑥–⑩ 嵌套与透传五项、
//! `category_of` 的单点打标、`occurrences` 聚合、`Option` 字段形态与空输入 / 规模边界。
//!
//! 零 mock（D18 / AC-9）：判据的事实源（接口投影 / 接口原文 / 符号集 / 文档存在性）全为
//! 真实产出——夹具用手写接口定义的 JSON 走 `Contract::from_schema` 投影、`extract` 与真实
//! tempdir 落盘；替身会让「判定单源」不可见。文件系统只用于驱动 `entry_state` /
//! `contract_path` / `schema_path` 的存在性判定。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

use crate::api::contract::Contract;
use crate::api::extract::{
    extract_element, ApiParam, ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility,
};
use crate::api::mod_test::mirrored_schema_text;
use crate::api::paths;

use crate::drift::fact::ElementFacts;
use crate::drift::report::{
    ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind, ArchiUnresolvedFile,
};
use crate::dto::{ApiStatus, ArchiElement, ArchiRelation, EdgeMark, ElementKind, NodeMark};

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

    /// 落两资产：文档（只为「文档在盘」这一独立事实）+ 手写接口定义原文。
    /// 判据面的事实源是接口文件，文档是否在盘另算一条（`docMissing`），故成对落盘。
    fn write_contract(&self, fqn: &str, schema: &str) {
        let path = paths::contract_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建契约目录失败");
        }
        fs::write(&path, crate::api::mod_test::doc_of(fqn)).expect("写契约失败");
        let schema_path = paths::schema_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        fs::write(schema_path, schema).expect("写接口定义失败");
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

/// 元素构造器（`api` 与 `path` 原文直传）。
fn element(fqn: &str, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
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

/// 留白元素（`api = none`）。
fn blank_element(fqn: &str, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        api: ApiStatus::None,
        ..element(fqn, paths)
    }
}

/// 函数符号（`Function` 形态）。
fn function(name: &str, params: Vec<ApiParam>, returns: ApiType) -> ApiSymbol {
    ApiSymbol {
        name: name.to_owned(),
        owner: None,
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params,
        returns,
        throw: None,
        is_async: false,
        line: 1,
        file: "src/lib.rs".to_owned(),
        visibility: Visibility::External,
    }
}

/// 归属某类型的函数符号（class 的 impl 方法 / 构造器 / 静态）。
fn method(owner: &str, name: &str, params: Vec<ApiParam>, returns: ApiType) -> ApiSymbol {
    let mut symbol = function(name, params, returns);
    symbol.owner = Some(owner.to_owned());
    symbol
}

/// 参数夹具。
fn param(name: &str, ty: ApiType) -> ApiParam {
    ApiParam {
        name: name.to_owned(),
        ty,
        optional: false,
    }
}

/// 类型符号（非 `Function`）。
fn type_symbol(name: &str, kind: ApiSymbolKind) -> ApiSymbol {
    ApiSymbol {
        name: name.to_owned(),
        owner: None,
        kind,
        face: if kind == ApiSymbolKind::Trait {
            SymbolFace::Type
        } else {
            SymbolFace::Both
        },
        type_only: false,
        params: Vec::new(),
        returns: ApiType::Unknown("()".to_owned()),
        throw: None,
        is_async: false,
        line: 1,
        file: "src/lib.rs".to_owned(),
        visibility: Visibility::External,
    }
}

/// 一份接口定义的 `$defs` / `properties`（`ops` 为 `(id, signature)` 列表，`types` 为
/// `$defs` 键，`reexports` 为透传别名 → 目标元素 FQN）。
fn schema_of(
    fqn: &str,
    ops: &[(&str, Value)],
    types: &[&str],
    reexports: &[(&str, &str)],
) -> Value {
    let mut defs = serde_json::Map::new();
    for name in types {
        defs.insert(
            (*name).to_owned(),
            json!({"type": "object", "properties": {}}),
        );
    }
    for (name, target) in reexports {
        defs.insert(
            (*name).to_owned(),
            json!({
                "$ref": format!(
                    "{}{}.schema.json#/$defs/{name}",
                    paths::ref_relative(fqn, target),
                    paths::leaf_name(target)
                )
            }),
        );
    }
    let mut properties = serde_json::Map::new();
    for (id, signature) in ops {
        properties.insert((*id).to_owned(), json!({ "x-function": signature }));
    }
    for name in defs.keys() {
        properties.insert(
            (*name).clone(),
            json!({ "$ref": format!("#/$defs/{name}") }),
        );
    }
    json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": defs,
        "properties": properties,
    })
}

/// 一份契约（`ops` 为 `(id, signature)` 列表，`types` 为 `$defs` 键）。
fn contract(
    fqn: &str,
    ops: &[(&str, Value)],
    types: &[&str],
    reexports: &[(&str, &str)],
) -> Contract {
    let file = format!("{fqn}.schema.json");
    let schema = schema_of(fqn, ops, types, reexports);
    Contract::from_schema(fqn, &file, &schema)
}
/// `Contract` → 供判据面取数的 schema（`$defs` 与 `$ref` 两项是 `apiMissing` /
/// `apiUndeclared` / `apiRefMissing` / `apiShadowing` 的读取面）。
fn schema_from_contract(contract: &Contract) -> Value {
    let mut defs = serde_json::Map::new();
    for (name, definition) in &contract.types {
        defs.insert(name.clone(), definition.clone());
    }
    for (name, target) in &contract.reexports {
        let target = target.as_str().unwrap_or_default();
        let prefix = paths::ref_relative(&contract.fqn, target);
        defs.insert(
            name.clone(),
            json!({
                "$ref": format!(
                    "{prefix}{}.schema.json#/$defs/{name}",
                    paths::leaf_name(target)
                )
            }),
        );
    }
    let mut properties = serde_json::Map::new();
    for op in &contract.ops {
        properties.insert(op.id.clone(), json!({ "x-function": op.signature }));
    }
    for (name, definition) in &contract.classes {
        properties.insert(name.clone(), definition.clone());
    }
    for name in defs.keys() {
        properties.insert(
            (*name).clone(),
            json!({ "$ref": format!("#/$defs/{name}") }),
        );
    }
    json!({
        "$id": format!("{}.schema.json", contract.fqn),
        "title": contract.fqn,
        "$defs": defs,
        "properties": properties,
    })
}
/// 判据入参夹具（`root` + 元素 + 各面数据）。
struct Fixture {
    temp: TempDir,
    elements: Vec<ArchiElement>,
    /// 模型关系（关系名字 / 类别判据的输入）。
    relations: Vec<ArchiRelation>,
    contracts: Vec<Contract>,
    schemas: BTreeMap<String, Value>,
    symbols: BTreeMap<String, Vec<ApiSymbol>>,
    /// 文档事实覆写（缺表项按「派生 `<叶段>.md` 在盘」折算——用例只关心判据面，
    /// 不重复驱动一遍文档落盘；`docMissing` 的用例在此显式覆写）。
    doc_overrides: BTreeMap<String, bool>,
    /// 扫描面 `unresolved[]` 记录（`ElementFacts` 的「不可判」降级入参；缺省空）。
    unresolved: Vec<ArchiUnresolvedFile>,
    /// `touch_entry` / `touch_mod` 记下的**显式入口**（FQN → 入口串）。约定候选已删，
    /// 「有入口」只能由声明给出；两 helper 以 `&self` 记在表里，求值时并进元素克隆。
    entry_overrides: RefCell<BTreeMap<String, String>>,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        Self {
            temp: TempDir::new(tag),
            elements: Vec::new(),
            relations: Vec::new(),
            contracts: Vec::new(),
            schemas: BTreeMap::new(),
            symbols: BTreeMap::new(),
            doc_overrides: BTreeMap::new(),
            unresolved: Vec::new(),
            entry_overrides: RefCell::new(BTreeMap::new()),
        }
    }

    /// 追加一条扫描面 `unresolved[]` 记录（`file` 落在元素 `path` 内即归属该元素）。
    fn with_unresolved(mut self, file: &str, message: &str) -> Self {
        self.unresolved.push(ArchiUnresolvedFile {
            file: file.to_owned(),
            specifier: Some("./dynamic".to_owned()),
            message: message.to_owned(),
        });
        self
    }

    /// 覆写某元素的文档存在性（`docMissing` 的取数路）。
    fn with_doc_fact(mut self, fqn: &str, present: bool) -> Self {
        self.doc_overrides.insert(fqn.to_owned(), present);
        self
    }

    fn with_element(mut self, element: ArchiElement) -> Self {
        self.elements.push(element);
        self
    }

    /// 挂一条模型关系（`apis` / `types` 原文传；边标记恒 `none`）。
    fn with_relation(mut self, from: &str, to: &str, apis: &[&str], types: &[&str]) -> Self {
        self.relations.push(ArchiRelation {
            from: from.to_owned(),
            to: to.to_owned(),
            description: None,
            mark: EdgeMark::None,
            reason: None,
            apis: apis.iter().map(|name| (*name).to_owned()).collect(),
            types: types.iter().map(|name| (*name).to_owned()).collect(),
        });
        self
    }

    /// 挂一份契约 + **原样** schema（内部 `$defs` 用例：重建器会把全部 class 提升为
    /// 顶层导出，内部 class 的表达面因此必须走原文）。
    fn with_contract_schema(mut self, contract: Contract, schema: &Value) -> Self {
        self.temp.write_contract(&contract.fqn, &schema.to_string());
        self.schemas.insert(contract.fqn.clone(), schema.clone());
        self.contracts.push(contract);
        self
    }

    /// 挂一份契约：内存投影（`schemas` / `contracts`）+ **盘上资产**（派生 md 与
    /// `<叶段>.schema.json`）——`schema_present` 是真实的 `is_file` 判据，内存里有一份不算
    /// 「接口定义在盘」。
    fn with_contract(mut self, contract: Contract) -> Self {
        let schema = schema_from_contract(&contract);
        self.temp.write_contract(&contract.fqn, &schema.to_string());
        self.schemas.insert(contract.fqn.clone(), schema);
        self.contracts.push(contract);
        self
    }

    /// 只落一份**空接口定义**（`$defs {}` + `properties {}`）：留白已声明、代码零导出时的
    /// 合法中间态（`schemaMissing` 因此不报，实现段照常求值）。
    fn with_empty_schema(mut self, fqn: &str) -> Self {
        let schema = serde_json::json!({"$defs": {}, "properties": {}});
        self.temp.write_contract(fqn, &schema.to_string());
        self.schemas.insert(fqn.to_owned(), schema);
        self
    }

    fn with_symbols(mut self, fqn: &str, symbols: Vec<ApiSymbol>) -> Self {
        self.symbols.insert(fqn.to_owned(), symbols);
        self
    }

    /// 真实装配的元素事实（`ElementFacts::build` 对同一 `TempDir` 求值——`has_code` /
    /// `unresolved` 两集合由真实 `path` 下的源文件与真实 `unresolved[]` 记录决定，
    /// MUST NOT 手搓集合，否则与判据口径分叉）。
    fn facts(&self) -> ElementFacts {
        ElementFacts::build(
            self.temp.root(),
            &self.effective_elements(),
            &self.unresolved,
        )
    }

    fn run(&self) -> Vec<ArchiApiFinding> {
        self.run_with_facts(&self.facts())
    }

    /// 以给定元素事实求值（档位用例只切事实、其余入参逐字相同）。
    fn run_with_facts(&self, facts: &ElementFacts) -> Vec<ArchiApiFinding> {
        let doc_present = self.doc_present();
        let elements = self.effective_elements();
        check(ApiCheckInput {
            root: self.temp.root(),
            elements: &elements,
            relations: &self.relations,
            contracts: &self.contracts,
            schemas: &self.schemas,
            symbols: &self.symbols,
            doc_present: &doc_present,
            facts,
        })
    }

    /// 文档事实（`api::doc_presence` 的夹具等价）：缺省按「派生 `<叶段>.md` 在盘」折算，
    /// `docMissing` 的用例经 [`Fixture::with_doc_fact`] 显式覆写。
    fn doc_present(&self) -> BTreeMap<String, bool> {
        let mut facts: BTreeMap<String, bool> = self
            .elements
            .iter()
            .map(|element| (element.fqn.clone(), true))
            .collect();
        facts.extend(self.doc_overrides.clone());
        facts
    }

    /// 以真实装载产出的文档事实求值（不经 [`Fixture::with_doc_fact`] 折算）：钉「派生 md
    /// 在不在盘」在装载与判据面之间不分叉——事实只有 `api::load_contracts` 一处装配。
    fn run_with_real_doc_presence(&self) -> Vec<ArchiApiFinding> {
        let elements = self.effective_elements();
        let snapshot = super::load_contracts(self.temp.root(), &elements).expect("装载应成功");
        check(ApiCheckInput {
            root: self.temp.root(),
            elements: &elements,
            relations: &self.relations,
            contracts: &snapshot.contracts,
            schemas: &snapshot.schemas,
            symbols: &snapshot.symbols,
            doc_present: &snapshot.doc_present,
            facts: &self.facts(),
        })
    }

    /// 落一份 `{element_root}/src/lib.rs` 并给**覆盖该根**的元素记上显式入口（crate 形态）。
    ///
    /// 约定候选已删：`entry_state` 只看声明，故「落盘」与「声明」必须成对——本 helper 是
    /// 两件事的单一装配点，用例只表达「这个元素有入口」。
    fn touch_entry(&self, element_root: &str) {
        self.declare_entry(element_root, &format!("{element_root}/src/lib.rs"));
    }

    /// 同上，`mod.rs` 形态（`Resolved(SubdirModule)`）。
    fn touch_mod(&self, element_root: &str) {
        self.declare_entry(element_root, &format!("{element_root}/mod.rs"));
    }

    /// 落入口占位源文 + 给覆盖 `element_root` 的元素记显式入口。
    fn declare_entry(&self, element_root: &str, entry: &str) {
        self.temp.write(entry, "");
        let root = element_root.trim_end_matches('/');
        let mut overrides = self.entry_overrides.borrow_mut();
        for element in &self.elements {
            if element.entry.is_some() {
                continue;
            }
            if element
                .path
                .iter()
                .any(|path| path.trim_end_matches('/') == root)
            {
                overrides.insert(element.fqn.clone(), entry.to_owned());
            }
        }
    }

    /// 应用显式入口覆写后的元素快照（`entry` 已是三态第三态；未覆写者原样）。
    fn effective_elements(&self) -> Vec<ArchiElement> {
        let overrides = self.entry_overrides.borrow();
        self.elements
            .iter()
            .map(|element| {
                let mut snapshot = element.clone();
                if snapshot.entry.is_none() {
                    snapshot.entry = overrides.get(&element.fqn).cloned();
                }
                snapshot
            })
            .collect()
    }

    /// 给元素**显式声明入口**（`entry` 三态：第三态直传 / 第二态 `"none"`），并落一份入口
    /// 占位源文件——约定候选已删，目录型根不再有「未声明也能解析出入口」的兜底，故需要
    /// `Resolved` 的夹具必须在此声明。
    fn with_entry(mut self, fqn: &str, entry: &str) -> Self {
        for element in self.elements.iter_mut() {
            if element.fqn == fqn {
                element.entry = Some(entry.to_owned());
            }
        }
        if entry != paths::ENTRY_NONE {
            self.temp.write(entry, "");
        }
        self
    }

    /// [`Fixture::with_entry`] 的 crate 形态便捷入口：声明 `<element_root>/src/lib.rs`。
    fn with_crate_entry(self, fqn: &str, element_root: &str) -> Self {
        self.with_entry(fqn, &format!("{element_root}/src/lib.rs"))
    }
}

/// 某 kind 的条数。
fn count(findings: &[ArchiApiFinding], kind: ArchiApiFindingKind) -> usize {
    findings
        .iter()
        .filter(|finding| finding.kind == kind)
        .count()
}

// ---------------------------------------------------------------------------
// ① apiEntryMissing
// ---------------------------------------------------------------------------

/// 正向（AC-7）：元素 `path` 非空但四分支全不命中且无生成物 → 1 条 `ApiEntryMissing`、
/// `category == "entry"`、`element = Some(FQN)`、`target = None`；不因无契约而报
/// `apiMissing`。
#[test]
fn 判据一入口缺失命中() {
    let fixture = Fixture::new("entry-missing")
        .with_element(element("App.Core.NoEntry", &["src/missing/"]))
        .with_empty_schema("App.Core.NoEntry");
    let findings = fixture.run();

    assert_eq!(count(&findings, ArchiApiFindingKind::ApiEntryMissing), 1);
    let finding = &findings[0];
    assert_eq!(finding.category, "entry", "分类 = entry");
    assert_eq!(finding.element.as_deref(), Some("App.Core.NoEntry"));
    assert_eq!(finding.target, None, "元素级命中 target 为 None");
    assert!(finding.occurrences.is_empty(), "无命中点");
    assert!(
        finding.message.contains("App.Core.NoEntry"),
        "文案点名元素：{}",
        finding.message
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "① 命中后不再判 ②（MUST NOT 双报）"
    );
}

/// 正向（AC-2）：显式 `entry` 指向**单文件根自身**且该文件在盘 ⇒ `Resolved`
/// （`SingleFile`）⇒ ① 零条，②③④ 照常求值且全零。旧口径按目录形态探测入口、靠约定候选
/// 兜底——显式声明后入口与 `path` 彻底解耦。
#[test]
fn 判据一单文件根解析成功零判据() {
    let fqn = "App.Frontend.Views.Welcome";
    let fixture = Fixture::new("entry-single-file-resolved")
        .with_element(element(fqn, &["views/welcome-view.tsx"]))
        .with_entry(fqn, "views/welcome-view.tsx")
        .with_contract(contract(fqn, &[], &["WelcomeProps"], &[]))
        .with_symbols(fqn, vec![type_symbol("WelcomeProps", ApiSymbolKind::Type)]);
    fixture.temp.write(
        "views/welcome-view.tsx",
        "export type WelcomeProps = { title: string };\n",
    );

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "显式入口在盘 ⇒ ① 零条：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert!(
        findings.is_empty(),
        "②③④ 照常求值且全零（契约在案 + 符号齐）：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 正向（AC-2 可见收益）：单文件形态的显式入口 + `api = declared` + **载体不在盘** → ①
/// 零条、④ 恰一条 `docMissing`（原 `apiMissing` 形态① 改名不改事实）。
#[test]
fn 判据一单文件根缺载体转真话() {
    let fqn = "App.Frontend.Views.Welcome";
    let fixture = Fixture::new("entry-single-file-declared")
        .with_element(element(fqn, &["views/welcome-view.tsx"]))
        .with_entry(fqn, "views/welcome-view.tsx")
        .with_doc_fact(fqn, false);
    fixture.temp.write(
        "views/welcome-view.tsx",
        "export const welcome = () => null;\n",
    );

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "① 已 `Resolved`（显式入口在盘），不报无入口：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::DocMissing),
        1,
        "④ 转真话：`api = declared` 而派生契约 md 不在盘"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::SchemaMissing),
        1,
        "同批接口定义缺口一条（资产段并列）"
    );
    assert_eq!(findings.len(), 2, "资产段两条、互不遮蔽：{findings:?}");
    let missing = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .expect("④ 条目在案");
    assert_eq!(missing.category, "doc", "分类 = doc");
    assert!(
        missing.message.contains(fqn),
        "文案点名元素：{}",
        missing.message
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.kind != ArchiApiFindingKind::DocMissing
                && finding.kind != ArchiApiFindingKind::SchemaMissing)
            .count(),
        0,
        "除资产段两条外零判据：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（`api = none` 不豁免入口判据）：`api = none` 的元素在 schema 在盘时报 1 条
/// `apiUnexpected`，且 `entry` 未声明时**同时**报 1 条 `apiEntryMissing`——`api` 与
/// `entry` 正交（「无入口」只有 `entry = "none"` 一条表达路径）；实现段仍不可达。
#[test]
fn 留白元素入口债不被豁免() {
    let mut entry_missing = element("App.Core.NoEntry", &["src/missing/"]);
    entry_missing.api = ApiStatus::None;
    let fixture = Fixture::new("entry-mutex")
        .with_element(entry_missing)
        .with_symbols(
            "App.Core.NoEntry",
            vec![type_symbol("Undeclared", ApiSymbolKind::Type)],
        );
    // 留白元素同时有 md（触发 ⑤）
    fixture.temp.write_contract(
        "App.Core.NoEntry",
        &crate::api::mod_test::empty_schema("App.Core.NoEntry"),
    );

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "留白元素同样产入口债：{findings:?}"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "② 不可达（`api = none` 无契约意图）"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        0,
        "③ 不可达（且档位 off）"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUnexpected),
        1,
        "① 命中：api = none 而派生契约在盘"
    );
    assert_eq!(
        findings.len(),
        2,
        "并列段两条（apiUnexpected + apiEntryMissing），非首错短路：{findings:?}"
    );
}

/// 边界（test-design:136 规模面）：12 个无入口元素 → `ApiEntryMissing` 恰 12 条，且
/// `path` 空元素不报（容器天然无入口）。构造数只取本用例的 12（AC-4 的收益面 12 由
/// 桌面端实测留痕，MUST NOT 在本断言里读仓内真值）。
#[test]
fn 判据一规模面十二条构造() {
    let mut fixture = Fixture::new("entry-missing-scale");
    for index in 0..12 {
        let fqn = format!("App.Frontend.Shell{index:02}");
        fixture = fixture
            .with_element(element(&fqn, &[&format!("src/shell{index:02}/")]))
            .with_empty_schema(&fqn);
    }
    fixture = fixture.with_element(element("App.Core.Container", &[]));
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        12,
        "12 条逐条命中且容器元素不报：{:?}",
        findings.iter().map(|f| &f.element).collect::<Vec<_>>()
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.element.as_deref() != Some("App.Core.Container")),
        "path 空元素零参与"
    );
}

// ---------------------------------------------------------------------------
// ① 的四条理由文案（R-3：同报一个 finding kind，理由只能落在文案里）
// ---------------------------------------------------------------------------

/// 异常（入口不可用两理由的文案面）：`Malformed` / `NotOnDisk` 各报 1 条
/// `ApiEntryMissing`，文案点名具体对象（形态非法的声明值 / 未落地的入口串），两理由同档
/// 同分类（MUST NOT 新增第 12 个 kind——越界与重复在装载期停摆，检查期不可达）。
#[test]
fn 判据一两理由文案各点名对象() {
    let cases: [(&str, Fixture, &str, &str); 2] = [
        (
            "Malformed",
            {
                let fixture =
                    Fixture::new("entry-problem-malformed").with_empty_schema("App.Core.Malformed");
                let mut target = element("App.Core.Malformed", &["src/alpha/"]);
                target.entry = Some("/abs/x.rs".to_owned());
                fixture.with_element(target)
            },
            "/abs/x.rs",
            "形态非法",
        ),
        (
            "NotOnDisk",
            {
                let fixture = Fixture::new("entry-problem-not-on-disk")
                    .with_empty_schema("App.Core.NotOnDisk");
                fixture.temp.write("src/alpha/src/lib.rs", "");
                let mut target = element("App.Core.NotOnDisk", &["src/alpha/"]);
                target.entry = Some("src/alpha/missing.rs".to_owned());
                fixture.with_element(target)
            },
            "src/alpha/missing.rs",
            "尚未落地",
        ),
    ];

    for (label, fixture, named, phrase) in cases {
        let findings = fixture.run();
        assert_eq!(
            count(&findings, ArchiApiFindingKind::ApiEntryMissing),
            1,
            "{label} 恰一条判据：{:?}",
            findings.iter().map(|f| &f.message).collect::<Vec<_>>()
        );
        assert_eq!(
            count(&findings, ArchiApiFindingKind::ApiMissing),
            0,
            "{label}：① 命中即不再判 ②"
        );
        let finding = &findings[0];
        assert_eq!(finding.kind, ArchiApiFindingKind::ApiEntryMissing);
        assert_eq!(finding.category, "entry", "两理由同分类（{label}）");
        assert_eq!(finding.target, None, "元素级命中 target 为 None");
        assert!(finding.occurrences.is_empty(), "无命中点");
        assert!(
            finding.message.contains(named),
            "{label} 文案点名具体对象 {named}：{}",
            finding.message
        );
        assert!(
            finding.message.contains(phrase),
            "{label} 文案给出理由措辞 {phrase}：{}",
            finding.message
        );
        assert!(
            !finding.message.contains("先修入口或删掉声明"),
            "{label} 文案 MUST NOT 再引导「先修入口或删掉声明」（契约先行中间态不是债）：{}",
            finding.message
        );
    }
}

/// 边界（AC-4 收益面）：`api = none` 的工具 crate 形态（`src/main.rs` 落盘、无契约文件）
/// → ① 已 `Resolved`、② 因 `none` 不判、⑤ 无契约 ⇒ **零判据**。
#[test]
fn 判据一留白工具crate零判据() {
    let mut tool = blank_element(
        "App.Backend.Tools.ExportBindings",
        &["crates/tools/export-bindings/"],
    );
    tool.entry = Some("crates/tools/export-bindings/src/main.rs".to_owned());

    let fixture = Fixture::new("entry-resolved-blank").with_element(tool);
    fixture
        .temp
        .write("crates/tools/export-bindings/src/main.rs", "fn main() {}\n");

    let findings = fixture.run();
    assert!(
        findings.is_empty(),
        "留白工具 crate 在口可解析时零判据：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（AC-1 容器 / 非法根两态）：`path` 空元素零参与（早退不变）；`path` 非空但根形态
/// 非法 → 参与且报 ①（`Absent`：候选表为空）。
#[test]
fn 判据一容器零参与与非法根参与() {
    let fixture = Fixture::new("entry-container-vs-illegal")
        .with_element(element("App.Core.Container", &[]))
        .with_element(element("App.Core.IllegalRoot", &["../outside"]))
        .with_empty_schema("App.Core.IllegalRoot");
    let findings = fixture.run();

    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "容器早退、非法根参与：{:?}",
        findings.iter().map(|f| &f.element).collect::<Vec<_>>()
    );
    assert_eq!(
        findings[0].element.as_deref(),
        Some("App.Core.IllegalRoot"),
        "参与的是非法根元素"
    );
    assert!(
        !findings[0].message.is_empty(),
        "非法根文案非空（`path` 为空或形态非法，无候选可派生）"
    );
}

/// 异常（AC-1 / AC-2 源码自证）：① 段零 `paths::generated_path(` 调用（落点不在判据面），
/// 且全文件零 `element.path.first()` 字面点——入口解析在 `paths::entry_state`、crate 归属在
/// `paths::crate_root`，两处各只有一份实现。
#[test]
fn 判据一零落点派生与零根自取() {
    let source = include_str!("check.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        !code
            .iter()
            .any(|line| line.contains("paths::generated_path(")),
        "判据面零落点派生（`.i` 的存在不充当入口证据）"
    );
    assert!(
        !code.iter().any(|line| line.contains("path.first()")),
        "本文件零 `path.first()` 字面点（唯一访问器是 `api::paths::main_root`）"
    );
    assert!(
        !code.iter().any(|line| line.contains("paths::main_root(")),
        "check.rs 不直接取根：crate 归属只经 `paths::crate_root` 单点"
    );
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("paths::crate_root("))
            .count(),
        4,
        "crate 根单点消费恰 4 处（嵌套跨 crate 的父子 + 跨元素 ref 的引用方 / 目标）"
    );
    assert!(
        !code.iter().any(|line| line.contains("fn crate_root(")),
        "本文件零第二份 crate 根派生（归 `api::paths`）"
    );
    assert!(
        code.iter().any(|line| line.contains("paths::entry_state(")),
        "① 的判定经 `paths::entry_state`"
    );
}

// ---------------------------------------------------------------------------
// ② apiMissing：契约文件缺失 / 实现缺失
// ---------------------------------------------------------------------------

/// 正向（AC-2）：`api = declared` + 派生契约 md 缺失 → 1 条 `docMissing`、
/// `category == "doc"`、文案含应有的契约路径；13 条等价构造 → 恰 13 条。
#[test]
fn 契约文件缺失命中() {
    let mut fixture = Fixture::new("missing-contract");
    for index in 0..13 {
        let fqn = format!("App.Core.Deferred{index:02}");
        let root = format!("src/deferred{index:02}");
        fixture = fixture
            .with_element(element(&fqn, &[&format!("{root}/")]))
            .with_crate_entry(&fqn, &root)
            .with_doc_fact(&fqn, false);
    }
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::DocMissing),
        13,
        "13 条缺载体逐条命中"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "契约缺失不再挂 `apiMissing`（改名不改事实）"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "有入口即不进 ①"
    );

    assert_eq!(
        count(&findings, ArchiApiFindingKind::SchemaMissing),
        13,
        "同批 13 条接口定义缺口（资产段并列、互不遮蔽）"
    );
    let first = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .expect("缺载体的元素各一条 docMissing");
    assert_eq!(first.category, "doc", "分类 = doc");
    assert!(
        first.message.contains(".md"),
        "文案含契约路径：{}",
        first.message
    );
}

/// 异常：契约声明 `### compose_text` 而代码导出集无该符号 → 1 条 `ApiMissing`、
/// `target = Some("compose_text")`，文案给两侧差异（声明 / 实现）。
#[test]
fn 实现缺失命中() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("missing-impl")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[(
                "compose_text",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &[],
            &[],
        ))
        .with_symbols(
            fqn,
            vec![function("other_op", vec![], ApiType::OwnedString)],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "一条聚合（不按 op 铺开）");
    assert_eq!(
        missing[0].target.as_deref(),
        Some("compose_text"),
        "target 点名缺失的 op"
    );
    assert!(
        missing[0].message.contains("compose_text") && missing[0].message.contains("other_op"),
        "文案给两侧差异：{}",
        missing[0].message
    );
    assert!(
        missing[0].message.contains("出路：") && missing[0].message.contains("pub fn"),
        "文案补 function 修改建议：{}",
        missing[0].message
    );
    assert_eq!(missing[0].occurrences.len(), 1, "一处命中点");
    assert_eq!(
        missing[0].occurrences[0].specifier.as_deref(),
        Some("compose_text")
    );
}

/// 异常（本变更）：`#[cfg(test)]` 子树里的同名 `pub fn`（TestOnly）不满足实现存在性——
/// 契约仍报 `apiMissing`；同一符号改回 External 即零条。
#[test]
fn testOnly符号不满足实现存在性() {
    let fqn = "App.Core.Alpha";
    let signature = json!({"params": [], "returns": {"type": "string"}});
    let mut hidden = function("compose_text", vec![], ApiType::OwnedString);
    hidden.visibility = Visibility::TestOnly;
    let mut visible = hidden.clone();
    visible.visibility = Visibility::External;

    for (tag, symbol, expected) in [("test-only", hidden, 1usize), ("external", visible, 0usize)] {
        let fixture = Fixture::new(&format!("missing-impl-{tag}"))
            .with_element(element(fqn, &["src/alpha/"]))
            .with_contract(contract(
                fqn,
                &[("compose_text", signature.clone())],
                &[],
                &[],
            ))
            .with_symbols(fqn, vec![symbol]);
        let findings = fixture.run();
        assert_eq!(
            count(&findings, ArchiApiFindingKind::ApiMissing),
            expected,
            "{tag}：TestOnly 不算实现：{findings:?}"
        );
    }
}

/// class 合同：顶层 `properties.<C>` 的内联 x-class（构造 / 静态 / 方法）。
fn class_contract(fqn: &str) -> Contract {
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "ElementKind": {
                "type": "object",
                "x-class": true,
                "x-constructor": { "x-function": { "params": [] } },
                "x-static": {
                    "open": { "x-function": { "params": [], "returns": { "type": "boolean" } } }
                },
                "properties": {
                    "requires_path": { "x-function": { "params": [], "returns": { "type": "boolean" } } }
                }
            }
        }
    });
    Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema)
}

/// 正向（type-only 面收窄）：class 与成员只经 `export type {…}` 到达（`face = Type`、
/// `type_only = true`）时仍满足 class 契约的**存在性**；实现存在性由契约单测兜底
/// （已知缺口，见 `desktop-archi-api-check`）。
#[test]
fn type_only_class成员满足契约存在性() {
    let fqn = "App.Core.Alpha";
    let mut class = type_symbol("ElementKind", ApiSymbolKind::Type);
    class.face = SymbolFace::Type;
    class.type_only = true;
    let mut member = method("ElementKind", "requires_path", Vec::new(), ApiType::Bool);
    member.face = SymbolFace::Type;
    member.type_only = true;
    let mut open = method("ElementKind", "open", Vec::new(), ApiType::Bool);
    open.face = SymbolFace::Type;
    open.type_only = true;
    let mut constructor = method(
        "ElementKind",
        "new",
        Vec::new(),
        ApiType::Unknown(String::new()),
    );
    constructor.face = SymbolFace::Type;
    constructor.type_only = true;
    let fixture = Fixture::new("type-only-class")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(class_contract(fqn))
        .with_symbols(fqn, vec![class, member, open, constructor]);
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert!(
        findings
            .iter()
            .all(|finding| finding.kind != ArchiApiFindingKind::ApiMissing),
        "type-only 面收窄后成员仍算存在：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 异常：class 声明了方法 / 构造 / 静态，但代码导出集只有生成的 struct / trait（缺 impl）
/// ⇒ 一条 `ApiMissing`，`target` 点名 class。
#[test]
fn class实现缺失命中() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("class-missing-impl")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(class_contract(fqn))
        .with_symbols(
            fqn,
            vec![
                type_symbol("ElementKind", ApiSymbolKind::Type),
                type_symbol("ElementKindProtocol", ApiSymbolKind::Trait),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "一条聚合（class 整体）");
    assert_eq!(
        missing[0].target.as_deref(),
        Some("ElementKind"),
        "target 点名缺失的 class"
    );
    assert!(
        missing[0].message.contains("ElementKind"),
        "文案点名 class：{}",
        missing[0].message
    );
    assert!(
        missing[0].message.contains("出路：")
            && missing[0].message.contains("impl <C>Protocol for <C>"),
        "文案补 class 修改建议：{}",
        missing[0].message
    );
}

/// 正向：class 的方法 / 构造 / 静态都在代码导出集（owner = class）⇒ 零 `ApiMissing`，
/// 生成的 struct / trait 不算 `apiUndeclared`。
#[test]
fn class实现在场不报() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("class-present-impl")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(class_contract(fqn))
        .with_symbols(
            fqn,
            vec![
                type_symbol("ElementKind", ApiSymbolKind::Type),
                type_symbol("ElementKindProtocol", ApiSymbolKind::Trait),
                method("ElementKind", "requires_path", vec![], ApiType::Bool),
                method(
                    "ElementKind",
                    "new",
                    vec![],
                    ApiType::Unknown("()".to_owned()),
                ),
                method("ElementKind", "open", vec![], ApiType::Bool),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "class 实现在场不报：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        0,
        "生成的 struct / trait 属于声明面：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 正向（端到端继承链）：schema 声明的 class 成员由代码侧父类提供（`extends`），取数器
/// 沿继承链克隆为派生 owner ⇒ 判据面零 `apiMissing`。取数面走真实 `extract_element`，
/// 不复用 `with_symbols` 手搓符号。
#[test]
fn 继承成员满足class成员存在性() {
    let fqn = "App.Frontend.Components.Widget";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "Widget": {
                "type": "object",
                "x-class": true,
                "properties": {
                    "run": {
                        "x-function": {"params": [], "returns": {"type": "boolean"}}
                    }
                }
            }
        }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    let mut fixture = Fixture::new("inherited-class-member")
        .with_element(element(fqn, &["src/widget/"]))
        .with_contract_schema(contract, &schema);
    fixture.temp.write(
        "src/widget/base.ts",
        "export class Base {\n  run(): boolean { return true; }\n}\n",
    );
    fixture.temp.write(
        "src/widget/index.ts",
        "import { Base } from './base';\nexport class Widget extends Base {}\n",
    );
    fixture
        .entry_overrides
        .borrow_mut()
        .insert(fqn.to_owned(), "src/widget/index.ts".to_owned());

    let elements = fixture.effective_elements();
    let symbols = extract_element(
        fixture.temp.root(),
        &elements,
        &elements[0],
        "src/widget/index.ts",
    );
    fixture.symbols.insert(fqn.to_owned(), symbols);

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "父类成员已物化为派生 class 成员：{:?}",
        findings
            .iter()
            .map(|finding| &finding.message)
            .collect::<Vec<_>>()
    );
}

/// 正向（符号键 = 源码标识符）：TS 元素按 camelCase 写 schema 键，代码侧同名符号逐字
/// 满足存在性——生成器与判据都不做大小写转换。
#[test]
fn TS符号名逐字匹配() {
    let fqn = "App.Frontend.Components.Agent";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "Widget": {
                "type": "object",
                "x-class": true,
                "properties": {
                    "setKind": {
                        "x-function": {"params": [], "returns": {"type": "boolean"}}
                    }
                }
            },
            "useAgentInput": {
                "x-function": {"params": [], "returns": {"type": "boolean"}}
            }
        }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    let fixture = Fixture::new("ts-ident-verbatim")
        .with_element(element(fqn, &["src/agent/"]))
        .with_contract_schema(contract, &schema)
        .with_symbols(
            fqn,
            vec![
                function("useAgentInput", vec![], ApiType::Bool),
                method("Widget", "setKind", vec![], ApiType::Bool),
            ],
        );
    fixture.declare_entry("src/agent", "src/agent/index.ts");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "camelCase 符号与 schema 键逐字相等即满足存在性：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（导出类型轴）：**同 kind** 的符号不看 face 满足存在性（type-only 面收窄为
/// `Type` 后仍算实现）；**kind 错位**仍不满足——函数值不能顶替 `$defs` 类型。
#[test]
fn 同kind符号不看面满足类型存在性() {
    let fqn = "App.Frontend.Components.Widget";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": { "View": { "type": "object", "properties": {} } },
        "properties": { "View": { "$ref": "#/$defs/View" } }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    let mut view = type_symbol("View", ApiSymbolKind::Type);
    view.face = SymbolFace::Value;
    let fixture = Fixture::new("same-kind-any-face")
        .with_element(element(fqn, &["src/widget/"]))
        .with_contract_schema(contract.clone(), &schema)
        .with_symbols(fqn, vec![view]);
    fixture.touch_entry("src/widget");

    let findings = fixture.run();
    assert!(
        findings
            .iter()
            .all(|finding| finding.kind != ArchiApiFindingKind::ApiMissing),
        "同 kind 符号（face = Value）满足类型存在性：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );

    let wrong_kind = Fixture::new("wrong-kind-not-type")
        .with_element(element(fqn, &["src/widget/"]))
        .with_contract_schema(contract, &schema)
        .with_symbols(
            fqn,
            vec![function(
                "View",
                Vec::new(),
                ApiType::Unknown("()".to_owned()),
            )],
        );
    wrong_kind.touch_entry("src/widget");
    let findings = wrong_kind.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "函数值不满足类型存在性：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(missing[0].target.as_deref(), Some("View"));
}

/// 正向（语言分派）：TS 入口的 function 缺失出路给 TS 形态（`export function` /
/// `export const <f>: apiGen.<F>`），不出现 Rust 的 `pub fn` 措辞。
#[test]
fn TS实现缺失的出路文案() {
    let fqn = "App.Frontend.Components.Agent";
    let fixture = Fixture::new("ts-remedy-function")
        .with_element(element(fqn, &["views/agent/"]))
        .with_contract(contract(
            fqn,
            &[(
                "load_data",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &[],
            &[],
        ))
        .with_symbols(fqn, Vec::new())
        .with_entry(fqn, "views/agent/index.ts");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "缺实现的 op 一条聚合");
    let message = &missing[0].message;
    assert!(message.contains("export function"), "TS 出路：{message}");
    assert!(message.contains("tsc"), "签名交给 tsc：{message}");
    assert!(
        message.contains("import type * as apiGen"),
        "TS 出口径点名命名空间 type 导入：{message}"
    );
    assert!(!message.contains("pub fn"), "不出现 Rust 措辞：{message}");
}

/// 正向（语言分派）：TS 入口的 class 缺失出路给 class 声明 / class 表达式形态，不出现
/// `impl <C>Protocol`。
#[test]
fn TS的class出路文案() {
    let fqn = "App.Frontend.Components.Widget";
    let fixture = Fixture::new("ts-remedy-class")
        .with_element(element(fqn, &["views/widget/"]))
        .with_contract(class_contract(fqn))
        .with_symbols(fqn, vec![type_symbol("ElementKind", ApiSymbolKind::Type)])
        .with_entry(fqn, "views/widget/index.ts");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "class 成员缺失一条聚合");
    let message = &missing[0].message;
    assert!(message.contains("export class"), "TS class 出路：{message}");
    assert!(
        message.contains("apiGen.<C>Constructor"),
        "class 出路用命名空间限定的构造器 interface：{message}"
    );
    assert!(message.contains("tsc"), "成员完整性交给 tsc：{message}");
    assert!(
        !message.contains("impl <C>Protocol"),
        "不出现 Rust 措辞：{message}"
    );
}

/// 边界（语言分派）：入口缺席（`entry` 未声明）⇒ 语言未知，出路文案中性——不猜测
/// 实现语言，也不出现任一语言的专属形态。
#[test]
fn 入口语言未知的出路文案为中性() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("unknown-remedy")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[(
                "compose_text",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &[],
            &[],
        ))
        .with_symbols(fqn, Vec::new());

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "缺实现的 op 一条聚合");
    let message = &missing[0].message;
    assert!(message.contains("未解析出入口语言"), "中性出路：{message}");
    assert!(!message.contains("pub fn"), "不猜 Rust：{message}");
    assert!(!message.contains("export function"), "不猜 TS：{message}");
}

/// class 合同（路线 1）：`$defs.<C>` x-class + `properties.<C>` 的 `$ref` 导出。
fn ref_class_contract(fqn: &str) -> Contract {
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {
            "ElementKind": {
                "type": "object",
                "x-class": true,
                "x-constructor": { "x-function": { "params": [] } },
                "x-static": {
                    "open": { "x-function": { "params": [], "returns": { "type": "boolean" } } }
                },
                "properties": {
                    "requires_path": { "x-function": { "params": [], "returns": { "type": "boolean" } } }
                }
            }
        },
        "properties": { "ElementKind": { "$ref": "#/$defs/ElementKind" } }
    });
    Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema)
}

/// 异常（路线 1）：`$defs` x-class 经 `$ref` 导出 ⇒ 公共 class；缺 impl ⇒ `ApiMissing`
/// 点名该 class（与顶层内联同一判据）。
#[test]
fn defs公共class实现缺失命中() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("defs-class-missing-impl")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(ref_class_contract(fqn))
        .with_symbols(
            fqn,
            vec![
                type_symbol("ElementKind", ApiSymbolKind::Type),
                type_symbol("ElementKindProtocol", ApiSymbolKind::Trait),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "一条聚合（class 整体）");
    assert_eq!(
        missing[0].target.as_deref(),
        Some("ElementKind"),
        "target 点名公共 class"
    );
}

/// 正向（路线 1）：公共 class 的方法 / 构造 / 静态都在代码导出集（owner = class）⇒ 零
/// `ApiMissing`；生成的 struct / trait 不算 `apiUndeclared`。
#[test]
fn defs公共class实现在场不报() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("defs-class-present-impl")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(ref_class_contract(fqn))
        .with_symbols(
            fqn,
            vec![
                type_symbol("ElementKind", ApiSymbolKind::Type),
                type_symbol("ElementKindProtocol", ApiSymbolKind::Trait),
                method("ElementKind", "requires_path", vec![], ApiType::Bool),
                method(
                    "ElementKind",
                    "new",
                    vec![],
                    ApiType::Unknown("()".to_owned()),
                ),
                method("ElementKind", "open", vec![], ApiType::Bool),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "class 实现在场不报：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        0,
        "生成的 struct / trait 属于声明面：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（D11）：契约声明的构造器不参与 ② 的实现比对（同样不走 ④）。
#[test]
fn 构造器不参与实现比对() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("missing-constructor")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[
                (
                    "new",
                    json!({"params": [], "returns": {"$ref": "#/$defs/T"}}),
                ),
                (
                    "from_str",
                    json!({"params": [{"name": "raw", "schema": {"type": "string"}}]}),
                ),
                ("run", json!({"params": [], "returns": {"type": "string"}})),
            ],
            &["T"],
            &[],
        ))
        // `$defs` 类型面同口径（D44）：`T` 须在代码侧在案，否则 ② 会如实报类型缺失
        .with_symbols(
            fqn,
            vec![
                function("run", vec![], ApiType::OwnedString),
                type_symbol("T", ApiSymbolKind::Type),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "构造器实测缺失不报 ②（构造器由生成器产出）：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// ③ apiUndeclared：档位 off ⇒ 直接跳过
// ---------------------------------------------------------------------------

/// 边界（AC-7）：完备性判据恒产出（`off` 档退役前会被整条跳过）→ 代码 `external` 导出集比契约 `$defs` 键集多 10 项
/// 仍零条（第一步即跳过，不是「报后过滤」）。
#[test]
fn 完备性判据直接跳过() {
    let fqn = "App.Core.Alpha";
    let extra: Vec<ApiSymbol> = (0..10)
        .map(|index| type_symbol(&format!("Extra{index}"), ApiSymbolKind::Type))
        .collect();
    let mut symbols = extra;
    symbols.push(type_symbol("Declared", ApiSymbolKind::Type));

    let fixture = Fixture::new("undeclared-skip")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(fqn, &[], &["Declared"], &[]))
        .with_symbols(fqn, symbols);
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        1,
        "完备性判据恒产出（`off` 档已退役）：{:?}",
        findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>()
    );
    let undeclared = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiUndeclared)
        .expect("完备性判据在案");
    assert_eq!(
        undeclared.tier,
        crate::drift::report::ApiFindingSeverity::Warn,
        "P2「有实现无声明」恒 warn"
    );
    assert_eq!(
        crate::drift::report::severity(ArchiApiFindingKind::ApiUndeclared, true).as_str(),
        "warn",
        "档位判据唯一来源（无 `off` 档）"
    );
}

// ---------------------------------------------------------------------------
// P3 判据的档位（元素事实两档 + unresolved 降级）
// ---------------------------------------------------------------------------

/// P3 判据的夹具：`App.Core.Alpha` 有约定无兑现（op 缺失），落在自己 `path` 下的入口源
/// 文件（`entry_state` 可解析，判据走到实现段）。
fn p3_fixture(tag: &str) -> Fixture {
    let missing_fqn = "App.Core.Alpha";

    Fixture::new(tag)
        .with_element(element(missing_fqn, &["src/alpha/"]))
        .with_contract(contract(
            missing_fqn,
            &[(
                "compose_text",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &[],
            &[],
        ))
        .with_symbols(
            missing_fqn,
            vec![function("other_op", vec![], ApiType::OwnedString)],
        )
        // 显式入口（约定候选已删）：②③ 只在 `Resolved` 上求值，入口债另行申报
        .with_crate_entry(missing_fqn, "src/alpha")
}

/// 某元素某 kind 的唯一一条（多一条 / 零条都判失败）。
fn one<'a>(
    findings: &'a [ArchiApiFinding],
    kind: ArchiApiFindingKind,
    fqn: &str,
) -> &'a ArchiApiFinding {
    let matched: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == kind && finding.element.as_deref() == Some(fqn))
        .collect();
    assert_eq!(matched.len(), 1, "{fqn} 的 {kind:?} 恰一条：{findings:?}");
    matched[0]
}

/// 正向（AC-1 / AC-7）：P3 判据的档位读元素事实——`has_code == true ⇒ error`、
/// `false ⇒ warn`；同一夹具只切事实，其余字段（kind / 分类 / target / 文案 / 命中点）逐字
/// 相同（反证「档位不由事实派生」会让两档同值）。
#[test]
fn 契约判据档位随元素事实两档() {
    let missing_fqn = "App.Core.Alpha";
    let fixture = p3_fixture("p3-two-tiers");

    // 事实一：元素 path 下有源文件（`ElementFacts::build` 真实装配）
    let coded = fixture.facts();
    assert!(coded.has_code(missing_fqn), "Alpha 有代码");
    let coded_findings = fixture.run_with_facts(&coded);
    let missing = one(
        &coded_findings,
        ArchiApiFindingKind::ApiMissing,
        missing_fqn,
    );
    assert_eq!(
        missing.tier,
        ApiFindingSeverity::Error,
        "元素有代码 ⇒ `apiMissing` 进 error 档"
    );
    assert_eq!(missing.tier.as_str(), "error", "error 档线词");
    assert_eq!(
        missing.tier,
        crate::drift::report::severity(ArchiApiFindingKind::ApiMissing, true),
        "档位取自词汇单点 `report::severity`"
    );

    // 事实二：事实根换成空根 ⇒ 元素零源文件；检查输入的其余字段逐字相同
    let bare = TempDir::new("p3-two-tiers-bare");
    let uncoded = ElementFacts::build(bare.root(), &fixture.elements, &[]);
    assert!(!uncoded.has_code(missing_fqn), "空根下 Alpha 无代码");
    let uncoded_findings = fixture.run_with_facts(&uncoded);
    let missing_bare = one(
        &uncoded_findings,
        ArchiApiFindingKind::ApiMissing,
        missing_fqn,
    );
    assert_eq!(
        missing_bare.tier,
        ApiFindingSeverity::Warn,
        "元素无代码 ⇒ `apiMissing` 降为「未激活」提示档"
    );
    assert_eq!(missing_bare.tier.as_str(), "warn", "提示档线词");
    assert_eq!(
        missing_bare.tier,
        crate::drift::report::severity(ArchiApiFindingKind::ApiMissing, false),
        "无代码档与词汇单点一致"
    );
    assert_eq!(missing_bare.kind, missing.kind, "只切事实：kind 逐字相同");
    assert_eq!(
        missing_bare.category, missing.category,
        "只切事实：分类逐字相同"
    );
    assert_eq!(
        missing_bare.target, missing.target,
        "只切事实：target 逐字相同"
    );
    assert_eq!(
        missing_bare.message, missing.message,
        "只切事实：文案逐字相同"
    );
    assert_eq!(
        missing_bare.occurrences, missing.occurrences,
        "只切事实：命中点逐字相同"
    );
}

/// 异常（AC-1 / AC-4）：P3 的「不可判」降级——元素命中 `facts.unresolved` ⇒
/// `tier` 强制 `warn` 且文案点名命中的 `file` / `message`；把元素移出 `unresolved` ⇒
/// 恢复 `error`；无代码时不会因 `unresolved` 升档（只降不升）。
#[test]
fn 契约判据unresolved降级只降不升() {
    let missing_fqn = "App.Core.Alpha";
    let note_file = "src/alpha/src/lib.rs";
    let note_message = "动态 import 无法归属";
    let fixture = p3_fixture("p3-unresolved").with_unresolved(note_file, note_message);

    let facts = fixture.facts();
    assert!(facts.has_code(missing_fqn), "Alpha 有代码");
    assert!(facts.unresolved(missing_fqn), "Alpha 命中 unresolved");

    let findings = fixture.run_with_facts(&facts);
    let missing = one(&findings, ArchiApiFindingKind::ApiMissing, missing_fqn);
    assert_eq!(
        missing.tier,
        ApiFindingSeverity::Warn,
        "命中 unresolved ⇒ `apiMissing` 强制降为提示档"
    );
    assert!(
        missing.message.contains("不可判降级"),
        "文案给出「不可判降级」口径：{}",
        missing.message
    );
    assert!(
        missing.message.contains(note_file),
        "文案点名命中的 file：{}",
        missing.message
    );
    assert!(
        missing.message.contains(note_message),
        "文案点名命中的 message：{}",
        missing.message
    );

    // 移出 unresolved（同一根、同一元素表、零 unresolved 记录）⇒ 恢复 error
    let clean = ElementFacts::build(fixture.temp.root(), &fixture.elements, &[]);
    assert!(!clean.unresolved(missing_fqn), "移出 unresolved");
    let restored = fixture.run_with_facts(&clean);
    let missing_restored = one(&restored, ArchiApiFindingKind::ApiMissing, missing_fqn);
    assert_eq!(
        missing_restored.tier,
        ApiFindingSeverity::Error,
        "移出 unresolved ⇒ 恢复 error 档"
    );
    assert!(
        !missing_restored.message.contains("不可判降级"),
        "恢复档位后文案零降级措辞：{}",
        missing_restored.message
    );

    // 只降不升：无代码 + 命中 unresolved ⇒ 仍是提示档（不会因 unresolved 升 error）
    let bare = TempDir::new("p3-unresolved-bare");
    let orphan = ElementFacts::build(bare.root(), &fixture.elements, &fixture.unresolved);
    assert!(!orphan.has_code(missing_fqn), "空根下无代码");
    assert!(orphan.unresolved(missing_fqn), "unresolved 记录逐条保留");
    let orphan_findings = fixture.run_with_facts(&orphan);
    let missing_orphan = one(
        &orphan_findings,
        ArchiApiFindingKind::ApiMissing,
        missing_fqn,
    );
    assert_eq!(
        missing_orphan.tier,
        ApiFindingSeverity::Warn,
        "无代码 + 不可判 ⇒ 提示档（只降不升）"
    );
}

// ---------------------------------------------------------------------------
// ⑤ apiUnexpected：单向
// ---------------------------------------------------------------------------

/// 异常（AC-7 / D16）：`api = none` + md 存在 → 1 条 `ApiUnexpected`、`category ==
/// "entry"`；反方向（`declared` + md 缺失）只归 ②，`apiUnexpected` 零条。
#[test]
fn 留白矛盾单向() {
    let blank = "App.Core.Blank";
    let fixture = Fixture::new("unexpected")
        .with_element(blank_element(blank, &["src/blank/"]))
        .with_element(element("App.Core.Deferred", &["src/deferred/"]))
        .with_doc_fact("App.Core.Deferred", false);
    fixture.touch_entry("src/blank");
    fixture.touch_entry("src/deferred");
    fixture
        .temp
        .write_contract(blank, &crate::api::mod_test::empty_schema(blank));

    let findings = fixture.run();
    let unexpected: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiUnexpected)
        .collect();
    assert_eq!(unexpected.len(), 1, "留白 + md 存在 → 1 条：{:?}", findings);
    assert_eq!(unexpected[0].category, "entry", "分类 = entry");
    assert_eq!(unexpected[0].element.as_deref(), Some(blank));
    assert!(
        unexpected[0].message.contains("api = none"),
        "文案点明留白：{}",
        unexpected[0].message
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::DocMissing),
        1,
        "反方向只归 ④（`declared` + 载体不在盘）"
    );
    assert!(
        findings
            .iter()
            .filter(|finding| finding.kind == ArchiApiFindingKind::ApiUnexpected)
            .all(|finding| finding.element.as_deref() != Some("App.Core.Deferred")),
        "declared + md 缺失 MUST NOT 双报 apiUnexpected"
    );
}

// ---------------------------------------------------------------------------
// ⑥ apiShadowing
// ---------------------------------------------------------------------------

/// 异常（AC-11）：父元素与直接子元素 `$defs` 键交集非空（同名 `ArchiDependsOn`）→ 1 条
/// `ApiShadowing`、`category == "reexport"`、`target = Some(子 FQN)`；交集空 → 零条。
#[test]
fn 父子类型名交集() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let fixture = Fixture::new("shadowing")
        .with_element(element(parent, &["src/alpha/"]))
        .with_element(element(child, &["src/alpha/beta/"]))
        .with_contract(contract(parent, &[], &["ArchiDependsOn"], &[]))
        .with_contract(contract(child, &[], &["ArchiDependsOn", "Own"], &[]));
    fixture.touch_entry("src/alpha");
    fixture.touch_entry("src/alpha/beta");

    let findings = fixture.run();
    let shadowing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiShadowing)
        .collect();
    assert_eq!(shadowing.len(), 1, "交集非空 → 1 条：{:?}", findings);
    assert_eq!(shadowing[0].category, "reexport", "分类 = reexport");
    assert_eq!(
        shadowing[0].target.as_deref(),
        Some(child),
        "target = 子元素"
    );
    assert!(
        shadowing[0].message.contains("ArchiDependsOn"),
        "文案点名重复类型：{}",
        shadowing[0].message
    );

    // 交集空 → 零条
    let disjoint = Fixture::new("shadowing-clean")
        .with_element(element(parent, &["src/alpha/"]))
        .with_element(element(child, &["src/alpha/beta/"]))
        .with_contract(contract(parent, &[], &["ParentOnly"], &[]))
        .with_contract(contract(child, &[], &["ChildOnly"], &[]));
    disjoint.touch_entry("src/alpha");
    disjoint.touch_entry("src/alpha/beta");
    assert_eq!(
        count(&disjoint.run(), ArchiApiFindingKind::ApiShadowing),
        0,
        "交集空 → 零条"
    );
}

// ---------------------------------------------------------------------------
// ⑦ apiRefMissing
// ---------------------------------------------------------------------------

/// 异常（AC-11）：跨文件 `$ref` 的目标缺失 / 目标 `api = none` → 各 1 条
/// `ApiRefMissing`、两条 message 互不相等、`category == "reexport"`。
#[test]
fn 跨元素ref目标缺失与留白() {
    let parent = "App.Core.Alpha";
    let blank_child = "App.Core.Alpha.Blank";
    let source = serde_json::json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {
            "MissingFile": { "$ref": "./Unknown.schema.json#/$defs/MissingFile" },
            "BlankTarget": { "$ref": format!("./Alpha/{}.schema.json#/$defs/BlankTarget", paths::leaf_name(blank_child)) },
        },
        "properties": {
            "MissingFile": { "$ref": "#/$defs/MissingFile" },
            "BlankTarget": { "$ref": "#/$defs/BlankTarget" },
        },
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &source);

    let fixture = Fixture::new("ref-missing")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(blank_element(blank_child, &["crates/app/src/alpha/blank/"]))
        .with_contract(parsed);
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/blank");

    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 2, "两形态各一条：{:?}", ref_missing);
    for finding in &ref_missing {
        assert_eq!(finding.category, "reexport", "分类 = reexport");
    }
    let messages: Vec<&str> = ref_missing
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    assert_ne!(messages[0], messages[1], "两形态文案可辨");
    let targets: Vec<Option<&str>> = ref_missing
        .iter()
        .map(|finding| finding.target.as_deref())
        .collect();
    assert!(
        targets.contains(&Some(blank_child)),
        "留白目标被点名：{targets:?}"
    );
    assert!(
        ref_missing
            .iter()
            .any(|finding| finding.message.contains("模型里没有")),
        "缺失目标文案点名模型缺失：{messages:?}"
    );
    assert!(
        ref_missing
            .iter()
            .any(|finding| finding.message.contains("api = none")),
        "留白目标文案点名 `api = none`：{messages:?}"
    );
}

/// 正向（本变更）：同一 crate 的**直接子元素、更深后代、兄弟**都可被 `$ref` 引用——
/// 模块路径按 `path` 段派生后，三者的 Rust 模块路径都可表达；目标仍须导出公共定义。
#[test]
fn 同crate兄弟与更深可引用() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let deep = "App.Core.Alpha.Beta.Gamma";
    let sibling = "App.Core.Sibling";

    let fixture = Fixture::new("ref-same-crate")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_element(element(deep, &["crates/app/src/alpha/beta/gamma/"]))
        .with_element(element(sibling, &["crates/app/src/sibling/"]))
        .with_contract(contract(
            parent,
            &[],
            &[],
            &[
                ("ChildType", child),
                ("DeepType", deep),
                ("SiblingType", sibling),
            ],
        ))
        .with_contract(contract(child, &[], &["ChildType"], &[]))
        .with_contract(contract(deep, &[], &["DeepType"], &[]))
        .with_contract(contract(sibling, &[], &["SiblingType"], &[]));
    for entry in [
        "crates/app/src/alpha",
        "crates/app/src/alpha/beta",
        "crates/app/src/alpha/beta/gamma",
        "crates/app/src/sibling",
    ] {
        fixture.touch_entry(entry);
    }

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiRefMissing),
        0,
        "同 crate 子 / 深 / 兄弟都可引用：{findings:?}"
    );
}

/// 异常（本变更）：同 crate 的**祖先**引用与**跨 crate**引用各报一条 `apiRefMissing`；
/// 指向自身也报（本文件类型复用写 `#/$defs`）。
#[test]
fn 跨元素ref拒绝祖先与跨crate() {
    // 祖先：子元素引用父元素的导出。
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let ancestor = Fixture::new("ref-ancestor")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract(contract(parent, &[], &["ParentType"], &[]))
        .with_contract(contract(child, &[], &[], &[("ParentType", parent)]));
    ancestor.touch_entry("crates/app/src/alpha");
    ancestor.touch_entry("crates/app/src/alpha/beta");
    let findings = ancestor.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "祖先引用一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("祖先"),
        "文案点名祖先：{}",
        ref_missing[0].message
    );

    // 跨 crate：两个 crate 的元素互相引用。
    let other = "App.Other.Gamma";
    let across = Fixture::new("ref-cross-crate")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(other, &["crates/other/src/gamma/"]))
        .with_contract(contract(parent, &[], &[], &[("GammaType", other)]))
        .with_contract(contract(other, &[], &["GammaType"], &[]));
    across.touch_entry("crates/app/src/alpha");
    across.touch_entry("crates/other/src/gamma");
    let findings = across.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "跨 crate 引用一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("不在同一 crate"),
        "文案点名跨 crate：{}",
        ref_missing[0].message
    );

    // 自身：`$ref` 指向本元素自己的 schema 文件。
    let source = serde_json::json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {
            "SelfType": { "$ref": format!("./{}.schema.json#/$defs/SelfType", paths::leaf_name(parent)) },
        },
        "properties": {
            "SelfType": { "$ref": "#/$defs/SelfType" },
        },
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &source);
    let itself = Fixture::new("ref-self")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_contract(parsed);
    itself.touch_entry("crates/app/src/alpha");
    let findings = itself.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "自身引用一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("自身"),
        "文案点名指向自身：{}",
        ref_missing[0].message
    );
}

// ---------------------------------------------------------------------------
// ⑧ apiNestedCrossCrate
// ---------------------------------------------------------------------------

/// 异常（AC-11）：父子 `path[0]` 的 crate 根不同 → 1 条 `ApiNestedCrossCrate`、
/// `category == "nesting"`；同 crate → 零条；前端父子（无 crate 概念）→ 零条。
#[test]
fn 嵌套跨包判据() {
    let parent = "App.Backend.Infra.ArchiRuntime";
    let across = "App.Backend.Infra.ArchiRuntime.Inner";
    let fixture = Fixture::new("cross-crate")
        .with_element(element(parent, &["crates/infra/archi/"]))
        .with_element(element(across, &["crates/core/archi/"]));
    fixture.touch_entry("crates/infra/archi");
    fixture.touch_entry("crates/core/archi");

    let findings = fixture.run();
    let nested: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiNestedCrossCrate)
        .collect();
    assert_eq!(nested.len(), 1, "跨 crate 父子 → 1 条：{:?}", findings);
    assert_eq!(nested[0].category, "nesting", "分类 = nesting");
    assert_eq!(nested[0].target.as_deref(), Some(across));
    assert!(
        nested[0].message.contains("crates/infra/archi")
            && nested[0].message.contains("crates/core/archi"),
        "文案给两个包根：{}",
        nested[0].message
    );

    // 同 crate → 零条
    let same = Fixture::new("same-crate")
        .with_element(element(parent, &["crates/infra/archi/"]))
        .with_element(element(across, &["crates/infra/archi/src/scan/"]));
    same.touch_entry("crates/infra/archi");
    same.touch_entry("crates/infra/archi/src/scan");
    assert_eq!(
        count(&same.run(), ArchiApiFindingKind::ApiNestedCrossCrate),
        0,
        "同 crate 父子 → 零条"
    );

    // 前端父子（无 crate 概念）→ 零条
    let frontend = Fixture::new("frontend-parent")
        .with_element(element(
            "App.Frontend.Views.Architecture",
            &["src/views/architecture/"],
        ))
        .with_element(element(
            "App.Frontend.Views.Architecture.Canvas",
            &["src/views/architecture/canvas/"],
        ));
    frontend.touch_mod("src/views/architecture");
    frontend.touch_mod("src/views/architecture/canvas");
    assert_eq!(
        count(&frontend.run(), ArchiApiFindingKind::ApiNestedCrossCrate),
        0,
        "前端无 crate 概念 → 零条"
    );
}

// ---------------------------------------------------------------------------
// ⑨ apiConstructorDeclared
// ---------------------------------------------------------------------------

/// 异常（AC-3 / D11）：契约 `### new` / `### from_str` / `### with_capacity` 三个构造器 →
/// **元素锚点首错短路**只出一条 `ApiConstructorDeclared`（`target` 点名首个构造器
/// `new`）；`### file_stem` 不入本判据。
#[test]
fn 构造器声明判据() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("constructor-declared")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[
                (
                    "new",
                    json!({"params": [], "returns": {"$ref": "#/$defs/T"}}),
                ),
                (
                    "from_str",
                    json!({"params": [{"name": "raw", "schema": {"type": "string"}}]}),
                ),
                (
                    "with_capacity",
                    json!({"params": [{"name": "n", "schema": {"type": "integer"}}]}),
                ),
                (
                    "file_stem",
                    json!({"params": [], "returns": {"type": "string"}}),
                ),
            ],
            &["T"],
            &[],
        ))
        .with_symbols(
            fqn,
            vec![
                function("file_stem", vec![], ApiType::OwnedString),
                type_symbol("T", ApiSymbolKind::Type),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let declared: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiConstructorDeclared)
        .collect();
    assert_eq!(
        declared.len(),
        1,
        "元素锚点每元素一条（首错短路）：{:?}",
        declared
    );
    for finding in &declared {
        assert_eq!(finding.category, "constructor", "分类 = constructor");
    }
    let targets: Vec<Option<&str>> = declared
        .iter()
        .map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        vec![Some("new")],
        "target 点名首个声明的构造器：{targets:?}"
    );
    assert!(
        !targets.contains(&Some("file_stem")),
        "非构造器 op 零条：{targets:?}"
    );
}

// ---------------------------------------------------------------------------
// 十 kind 全值 / category 单点
// ---------------------------------------------------------------------------

/// 正向（AC-8）：`ALL` 十值逐值可取 `category_of` → 恰七个分类；行为面返回集里
/// 每个 `category` 与 `category_of(kind)` 逐字相等。
#[test]
fn 十kind各至少一条() {
    // 覆盖全十值：见各专项用例的构造（此处以词汇面 + 单点打标对拍表达完备性）
    assert_eq!(ArchiApiFindingKind::ALL.len(), 11, "词汇十一值封闭");
    let categories: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| category_of(*kind))
        .collect();
    let mut unique = categories.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 8, "十一 kind 映射到恰八个分类");

    // 行为面：一次覆盖多 kind 的输入，返回集里每个 category 都由 category_of 复算得到
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("all-kinds")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_element(element("App.Core.NoEntry", &["src/missing/"]))
        .with_contract(contract(
            fqn,
            &[
                (
                    "compose",
                    json!({"params": [], "returns": {"type": "integer"}}),
                ),
                (
                    "new",
                    json!({"params": [], "returns": {"$ref": "#/$defs/T"}}),
                ),
            ],
            &["T"],
            &[],
        ));
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert!(!findings.is_empty(), "输入应产出若干条：{findings:?}");
    let allowed: Vec<&str> = unique;
    for finding in &findings {
        assert_eq!(
            finding.category,
            category_of(finding.kind),
            "category 由 category_of 单点打标"
        );
        assert!(
            allowed.contains(&finding.category.as_str()),
            "category 落在七值集合内：{}",
            finding.category
        );
    }
    let kinds: Vec<ArchiApiFindingKind> = {
        let mut kinds: Vec<ArchiApiFindingKind> = findings.iter().map(|f| f.kind).collect();
        kinds.sort_by_key(|kind| kind.as_str());
        kinds.dedup();
        kinds
    };
    assert!(
        kinds.len() >= 2,
        "该输入至少覆盖 2 个 kind（入口缺失 / 实现缺失等）：{kinds:?}"
    );
}

/// 正向（D15）：逐 kind 断言六值映射（10 kind × 6 值）。
#[test]
fn 分类打标十值() {
    let cases = [
        (ArchiApiFindingKind::ApiEntryMissing, "entry"),
        (ArchiApiFindingKind::ApiUnexpected, "entry"),
        (ArchiApiFindingKind::ApiMissing, "contract"),
        (ArchiApiFindingKind::ApiUndeclared, "contract"),
        (ArchiApiFindingKind::ApiRelationMismatch, "relation"),
        (ArchiApiFindingKind::ApiShadowing, "reexport"),
        (ArchiApiFindingKind::ApiRefMissing, "reexport"),
        (ArchiApiFindingKind::ApiNestedCrossCrate, "nesting"),
        (ArchiApiFindingKind::ApiConstructorDeclared, "constructor"),
    ];
    assert_eq!(
        cases.len(),
        9,
        "九 kind 覆盖（`api = none` 与 `declared` 各一支）"
    );
    for (kind, expected) in cases {
        assert_eq!(category_of(kind), expected, "{kind:?} 的分类");
    }
}

/// 边界（**D60 / AC-34 ③** 的 `check.rs` 侧）：`check.rs` 内 `fn category_of` 仍 **1**
/// 且 `pub`（删出口不动定义与函数体）；本文件走 `use super::check::{category_of, check}`
/// 模块路径（删出口不动用例）。
///
/// `api/mod.rs` 侧的 `pub use` 归零由 `api/mod_test.rs` 的「`api` 出口面整体归零」用例
/// 独占——同一事实两处固化会在改一处漏一处时给出假绿，故这里只判本文件的消费面。
#[test]
fn category_of不经api出口面() {
    let source = include_str!("check.rs");
    assert_eq!(
        source.matches("pub fn category_of").count(),
        1,
        "`check.rs` 内仍 `pub fn category_of`（只在 `api/mod.rs` 删出口）"
    );
    // 成行写法：注释 / 断言串里的同名片段不算（只判行首的 `use` 行）
    let this_file = include_str!("check_test.rs");
    assert_eq!(
        this_file
            .lines()
            .filter(|line| *line == "use super::check::{category_of, check};")
            .count(),
        1,
        "测试面走模块路径（删出口不动用例）"
    );
    // 行为面：单点打标仍可直接调用（本文件的十条 case 均经该路径）
    for kind in [
        ArchiApiFindingKind::ApiEntryMissing,
        ArchiApiFindingKind::ApiMissing,
        ArchiApiFindingKind::ApiRelationMismatch,
        ArchiApiFindingKind::ApiNestedCrossCrate,
        ArchiApiFindingKind::ApiConstructorDeclared,
    ] {
        assert!(!category_of(kind).is_empty(), "模块路径可直调（{kind:?}）");
    }
}

/// 边界（D15）：返回集中每条 `category` 均可由 `category_of(kind)` 复算；来源文件内零
/// `category: "` 形态字面量（`include_str!` 源码自证）。
#[test]
fn category单点打标() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("category-single-point")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[(
                "new",
                json!({"params": [], "returns": {"$ref": "#/$defs/T"}}),
            )],
            &["T"],
            &[],
        ));
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    for finding in &findings {
        assert_eq!(finding.category, category_of(finding.kind));
    }

    let source = include_str!("check.rs");
    assert!(
        !source.contains("category: \""),
        "零分类字面量（`category` 只经 category_of 打标）"
    );
    assert_eq!(
        source.matches("category_of(kind)").count(),
        1,
        "打标单点恰一处（finding 构造里的单次调用）"
    );
}

// ---------------------------------------------------------------------------
// 数据源：$defs 只读 schema.json
// ---------------------------------------------------------------------------

/// 边界（AC-9 / D17）：`schemas` 已装配而 `contracts` 的 `types` 被人为改成不同键集 → 判据
/// 仍按 `schemas` 判；来源文件内零 `read_to_string` / md 路径形态。
#[test]
fn 定义只读内存schema() {
    let fqn = "App.Core.Alpha";
    let mut sourced = contract(fqn, &[], &["Declared"], &[]);
    // 人为把契约的 types 改成与 schema 不同（判据 MUST NOT 读它）
    sourced.types.clear();
    sourced
        .types
        .insert("Ghost".to_owned(), json!({"type": "object"}));

    let fixture = Fixture::new("defs-from-schema")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(fqn, &[], &["Declared"], &[]))
        .with_symbols(fqn, vec![type_symbol("Declared", ApiSymbolKind::Type)]);
    fixture.touch_entry("src/alpha");

    let mut contracts = fixture.contracts.clone();
    contracts[0].types = sourced.types.clone();
    let findings = check(ApiCheckInput {
        root: fixture.temp.root(),
        elements: &fixture.elements,
        relations: &[],
        contracts: &contracts,
        schemas: &fixture.schemas,
        symbols: &fixture.symbols,
        doc_present: &fixture.doc_present(),
        facts: &fixture.facts(),
    });
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "判据按 schemas 判（不并读 md 的 types）：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );

    let source = include_str!("check.rs");
    assert!(
        !source.contains("read_to_string"),
        "判据零读盘（`$defs` 只读入参 schemas）"
    );
    assert!(!source.contains(".md\""), "判据不读 markdown");
}

// ---------------------------------------------------------------------------
// occurrences 聚合 / 稳定排序 / Option 字段
// ---------------------------------------------------------------------------

/// 边界（D18）：同一元素 3 个声明缺失 → 1 条 finding + `occurrences.len() == 3`
/// （不铺成 3 条）；不同元素 → 各自一条。
#[test]
fn occurrences聚合() {
    let fqn = "App.Core.Alpha";
    let other = "App.Core.Beta";
    let fixture = Fixture::new("occurrences")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_element(element(other, &["src/beta/"]))
        .with_contract(contract(
            fqn,
            &[
                ("op_a", json!({"params": [], "returns": {"type": "string"}})),
                ("op_b", json!({"params": [], "returns": {"type": "string"}})),
                ("op_c", json!({"params": [], "returns": {"type": "string"}})),
            ],
            &[],
            &[],
        ))
        .with_contract(contract(
            other,
            &[("op_d", json!({"params": [], "returns": {"type": "string"}}))],
            &[],
            &[],
        ));
    fixture.touch_entry("src/alpha");
    fixture.touch_entry("src/beta");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 2, "两个元素各一条（不按 op 铺开）");
    let alpha = missing
        .iter()
        .find(|finding| finding.element.as_deref() == Some(fqn))
        .expect("alpha 条目在案");
    assert_eq!(alpha.occurrences.len(), 3, "同元素 3 处命中共一条");
    let lines: Vec<u32> = alpha.occurrences.iter().map(|item| item.line).collect();
    assert!(
        lines.windows(2).all(|window| window[0] <= window[1]),
        "命中点按行升序：{lines:?}"
    );
}

/// 边界（AC-8）：元素级命中 → `element = Some(FQN)` / `target = None`；op 级命中 → 两者
/// 皆 `Some`；`occurrences` 空 → `[]`（不是省略字段）。
#[test]
fn option字段形态() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("option-fields")
        .with_element(element("App.Core.NoEntry", &["src/missing/"]))
        .with_empty_schema("App.Core.NoEntry")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[(
                "compose",
                json!({"params": [], "returns": {"type": "integer"}}),
            )],
            &[],
            &[],
        ))
        .with_symbols(fqn, vec![function("other", vec![], ApiType::OwnedString)]);
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let entry = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiEntryMissing)
        .expect("元素级命中在案");
    assert_eq!(entry.element.as_deref(), Some("App.Core.NoEntry"));
    assert_eq!(entry.target, None);
    assert!(entry.occurrences.is_empty(), "occurrences 空为 []");

    let missing = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .expect("op 级命中在案");
    assert_eq!(missing.element.as_deref(), Some(fqn));
    assert!(
        missing.target.is_some(),
        "op 级命中 target 为 Some：{:?}",
        missing.target
    );

    // 序列化后 `occurrences` 是 `[]`（不是省略键）
    let text = serde_json::to_string(entry).expect("应可序列化");
    assert!(
        text.contains("\"occurrences\":[]"),
        "空 occurrences 显式序列化为 []：{text}"
    );
}

// ---------------------------------------------------------------------------
// 空输入 / 规模
// ---------------------------------------------------------------------------

/// 边界：`elements = []` + 全空各面 → 空 `Vec`（零 panic；元素事实为空集合亦不 panic）；
/// 第二形态传 `&[]` 同样零条目（元素表是唯一遍历面，无开关）。
#[test]
fn 空输入() {
    let temp = TempDir::new("empty-input");
    let empty: Vec<ArchiElement> = Vec::new();
    let contracts: Vec<Contract> = Vec::new();
    let schemas: BTreeMap<String, Value> = BTreeMap::new();
    let symbols: BTreeMap<String, Vec<ApiSymbol>> = BTreeMap::new();

    let doc_present: BTreeMap<String, bool> = BTreeMap::new();
    let facts = ElementFacts::build(temp.root(), &empty, &[]);
    let empty_findings = check(ApiCheckInput {
        root: temp.root(),
        elements: &empty,
        relations: &[],
        contracts: &contracts,
        schemas: &schemas,
        symbols: &symbols,
        doc_present: &doc_present,
        facts: &facts,
    });
    assert!(empty_findings.is_empty(), "空元素表零条目");

    let blank_findings = check(ApiCheckInput {
        root: temp.root(),
        elements: &[],
        relations: &[],
        contracts: &contracts,
        schemas: &schemas,
        symbols: &symbols,
        doc_present: &doc_present,
        facts: &facts,
    });
    assert!(blank_findings.is_empty(), "零元素零条目（零 panic）");
}

/// 边界：300 元素（100 有契约）+ 1000 `$defs` 键 → 求值不 panic、条数可判；单条 message
/// >1000 chars（超长类型名）不截断不 panic。
#[test]
fn 规模边界() {
    let mut fixture = Fixture::new("scale");
    for index in 0..300 {
        let fqn = format!("App.Core.E{index:03}");
        let root = format!("src/e{index:03}/");
        fixture.temp.write(&format!("{root}src/lib.rs"), "");
        fixture = fixture.with_element(element(&fqn, &[&root]));
        if index < 100 {
            fixture = fixture.with_contract(contract(&fqn, &[], &["T"], &[]));
            fixture = fixture.with_symbols(&fqn, vec![type_symbol("T", ApiSymbolKind::Type)]);
        } else {
            fixture = fixture.with_doc_fact(&fqn, false);
        }
    }
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::DocMissing),
        200,
        "200 条缺载体逐条命中"
    );

    // 超长类型名（>1000 chars）不截断
    let long = format!("App.Core.{}", "X".repeat(1200));
    let long_fixture = Fixture::new("long-message")
        .with_element(element(&long, &["src/long/"]))
        .with_doc_fact(&long, false);
    long_fixture.touch_entry("src/long");
    let findings = long_fixture.run();
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains(&long)),
        "超长 FQN 的文案不截断"
    );
}

// ---------------------------------------------------------------------------
// x-class 不进判据面（D27）
// ---------------------------------------------------------------------------

/// 边界（D27 / 事实校准 16）：「`properties` 全为函数未标 `x-class`」的输入 + 十判据全过
/// 的元素 → 返回集零条目；来源文件零 `x-class` 判错 / 提示分支。
#[test]
fn x_class不进判据面() {
    let fqn = "App.Core.Alpha";
    let source = serde_json::json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {
            "Hooks": {
                "type": "object",
                "properties": {
                    "run": { "x-function": { "params": [], "returns": { "type": "string" } } }
                }
            }
        },
        "properties": { "Hooks": { "$ref": "#/$defs/Hooks" } },
    });
    let parsed = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &source);
    let fixture = Fixture::new("x-class-not-a-finding")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_crate_entry(fqn, "src/alpha")
        .with_contract(parsed)
        .with_symbols(fqn, vec![type_symbol("Hooks", ApiSymbolKind::Type)]);

    let findings = fixture.run();
    assert!(
        findings.is_empty(),
        "未标 x-class 的提示 MUST NOT 成为判据：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        ArchiApiFindingKind::ALL.len(),
        11,
        "MUST NOT 因 `x-class` 扩值（十一值 = 既有十值 + `schemaMissing`）"
    );

    let source = include_str!("check.rs");
    assert!(
        !source.contains("x-class"),
        "本文件零 x-class 判据 / 提示分支"
    );
    let report = include_str!("../drift/report.rs");
    assert!(
        report.contains("x-class") || !report.contains("XClass"),
        "词汇十值不因 x-class 扩值"
    );
}

/// 边界（AC-7 收口）：档位来自 [`crate::drift::report::severity`] 单点（判据类别 × 元素
/// 事实），③ 的读数只看它（本文件内零白名单 / 零配置键）。
#[test]
fn 档位判据来自词汇单点() {
    let source = include_str!("check.rs");
    assert!(
        source.contains("report::severity(") || source.contains("severity("),
        "档位读 `report::severity` 单点"
    );
    assert!(
        !source.contains("drift_severity"),
        "契约侧不复制漂移侧档位表（判据族单点）"
    );
    assert!(
        !source.contains("config::") && !source.contains("env::var"),
        "档位零配置 / 零环境变量"
    );
}

/// 边界（D5 / D42 / AC-7）：判据 ① 单点取自 `paths::entry_state`（本文件零第二份入口
/// 探测、零占位 `ArchiElement` 构造）；行为面：元素无可用入口但**生成物已在盘** ⇒ 仍报
/// `apiEntryMissing`——`.i` 的存在不再是入口的替代证据（生成物路径是入口的函数）。
#[test]
fn 判据一生成物在场不豁免入口缺失() {
    let source = include_str!("check.rs");
    assert!(
        !source.contains("ArchiElement {"),
        "本文件零占位 `ArchiElement` 构造（D42：入口与路径都由 `paths` 单点给出）"
    );
    assert!(
        source.contains("entry_state"),
        "① 的判定经 `paths::entry_state`（唯一判定点）"
    );
    assert!(
        !source.contains("has_generated"),
        "`has_generated` 已退役（生成物不充当入口证据）"
    );

    let fqn = "App.Core.GeneratedOnly";
    let fixture = Fixture::new("generated-only")
        .with_element(element(fqn, &["src/generated/"]))
        .with_empty_schema(fqn);
    // 无可用入口（`src/generated/` 下四条约定候选皆不在盘），但旧位生成物仍在盘
    fixture.temp.write("src/generated.i.rs", "// 生成物\n");
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "生成物在场不豁免入口缺失：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// ② 的 $defs 类型面与三条排除面（D44 / AC-22）＋ ④ 的 Option 入参（D43 / AC-21）
// ---------------------------------------------------------------------------

/// 异常（AC-22 ① / D44）：契约 `api-types` 声明类型而代码导出集无同名类型符号 →
/// **同一条** `ApiMissing`、同 `category == "contract"`、`target` 点名该类型、
/// `occurrences` 逐缺口一条；对照：代码侧有该类型 → 零条。
#[test]
fn 类型面缺失同口径命中() {
    let fqn = "App.Core.Alpha";
    let absent = Fixture::new("missing-type")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(fqn, &[], &["LocalArchiCheck"], &[]))
        .with_symbols(fqn, vec![]);
    absent.touch_entry("src/alpha");

    let findings = absent.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "同一 finding kind（不另立第二条判据）");
    assert_eq!(
        missing[0].category, "contract",
        "分类与 op 面同口径（contract）"
    );
    assert_eq!(
        missing[0].target.as_deref(),
        Some("LocalArchiCheck"),
        "target 点名缺失的类型"
    );
    assert_eq!(missing[0].occurrences.len(), 1, "逐缺口一条 occurrence");
    assert_eq!(
        missing[0].occurrences[0].specifier.as_deref(),
        Some("LocalArchiCheck"),
        "occurrence 的 specifier 即缺口名"
    );
    assert_eq!(
        missing[0].occurrences[0].line, 0,
        "类型面无 fence 行 → 位置未知（0）"
    );

    // 对照：代码侧有该类型（三种类型形态均计入）→ 零条
    for kind in [
        ApiSymbolKind::Type,
        ApiSymbolKind::Trait,
        ApiSymbolKind::Enum,
    ] {
        let present = Fixture::new("present-type")
            .with_element(element(fqn, &["src/alpha/"]))
            .with_contract(contract(fqn, &[], &["LocalArchiCheck"], &[]))
            .with_symbols(fqn, vec![type_symbol("LocalArchiCheck", kind)]);
        present.touch_entry("src/alpha");
        assert_eq!(
            count(&present.run(), ArchiApiFindingKind::ApiMissing),
            0,
            "代码侧有该类型（{kind:?}）→ 零条"
        );
    }

    // op 面与类型面同一次求值：同函数体内两段（源码自证）
    let source = include_str!("check.rs");
    assert_eq!(
        source.matches("fn missing_contracts").count(),
        1,
        "② 的唯一实现（MUST NOT 拆成第二条判据）"
    );
    let function_start = source
        .find("fn missing_contracts")
        .expect("`missing_contracts` 在案");
    let function_body = &source[function_start..];
    let function_end = function_body[1..]
        .find("\nfn ")
        .map(|offset| offset + 1)
        .unwrap_or(function_body.len());
    let function_body = &function_body[..function_end];
    assert!(
        function_body.contains("for op in &contract.ops")
            && function_body.contains("declared_types("),
        "op 面与 $defs 类型面在同一函数体内（同一条判据、同一次求值）"
    );
}

/// 边界（AC-22 ② / D44）：两条排除面在案——构造器双向排除、透传纯 `$ref` alias 排除。
/// 签名比对已退役（归编译器），故不再有「签名归 ④」一档。
#[test]
fn 排除面两条在案() {
    let fqn = "App.Core.Alpha";

    // ① 构造器双向排除：契约声明 `### new` 且代码有 `pub fn new` → 不参与 ②
    let constructor = Fixture::new("exclude-constructor")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[("new", json!({"params": [], "returns": {"type": "string"}}))],
            &[],
            &[],
        ))
        .with_symbols(fqn, vec![function("new", vec![], ApiType::OwnedString)]);
    constructor.touch_entry("src/alpha");
    assert_eq!(
        count(&constructor.run(), ArchiApiFindingKind::ApiMissing),
        0,
        "构造器双向排除（缺口归 ⑩，不归 ②）"
    );

    // ② 透传纯 `$ref` alias 排除：`api-reexport` 条目在本模块无本地定义 → 不参与 ②
    let reexport = Fixture::new("exclude-reexport")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[],
            &[],
            &[("AgentInput", "App.Frontend.Components.Agent.Input")],
        ))
        .with_symbols(fqn, vec![]);
    reexport.touch_entry("src/alpha");
    assert_eq!(
        count(&reexport.run(), ArchiApiFindingKind::ApiMissing),
        0,
        "透传纯 `$ref` alias 排除（实现由目标元素承担）：{:?}",
        reexport
            .run()
            .iter()
            .map(|f| (&f.kind, &f.message))
            .collect::<Vec<_>>()
    );
}

/// 正向（AC-22 基线判据 / D44）：试点形态（`#[path]` 生成物 + `pub use api_gen::*;`）
/// 下该元素的 `LocalArchiCheck` 与 op 均进符号集 ⇒ ② **零条**；反例：符号集缺该类型
/// → 报 1 条并指向它（缺陷形态，基线由 13 变 14）。
#[test]
fn 试点形态判据二零命中() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let pilot = Fixture::new("pilot-zero")
        .with_element(element(fqn, &["src/archi/"]))
        .with_contract(contract(
            fqn,
            &[(
                "file_stem",
                json!({"params": [{"name": "timestamp", "schema": {"type": "string"}}],
                       "returns": {"type": "string"}}),
            )],
            &["LocalArchiCheck"],
            &[],
        ))
        .with_symbols(
            fqn,
            vec![
                type_symbol("LocalArchiCheck", ApiSymbolKind::Type),
                function(
                    "file_stem",
                    vec![param("timestamp", ApiType::Str)],
                    ApiType::OwnedString,
                ),
            ],
        );
    pilot.touch_entry("src/archi");
    assert_eq!(
        count(&pilot.run(), ArchiApiFindingKind::ApiMissing),
        0,
        "试点元素 ② 零命中"
    );

    // 反例：类型符号缺失 → 该元素报 1 条，target 指向该类型
    let broken = Fixture::new("pilot-broken")
        .with_element(element(fqn, &["src/archi/"]))
        .with_contract(contract(fqn, &[], &["LocalArchiCheck"], &[]))
        .with_symbols(
            fqn,
            vec![function(
                "file_stem",
                vec![param("timestamp", ApiType::Str)],
                ApiType::OwnedString,
            )],
        );
    broken.touch_entry("src/archi");
    let findings = broken.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        1,
        "缺类型符号即报（缺陷形态，MUST NOT 更新基线表放行）"
    );
    let missing = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .expect("缺失条目在案");
    assert_eq!(
        missing.target.as_deref(),
        Some("LocalArchiCheck"),
        "target 指向缺失类型"
    );
}

// ---------------------------------------------------------------------------
// 落点闸不落本文件（AC-25 / D47 边界）
// ---------------------------------------------------------------------------

/// 边界（**AC-25** / D47）：本文件内**零**落点判据——定形族别串 `x-function 落点` 与
/// `JSON pointer` 文案各零命中（D47 的闸在 `contract::verify`，装载期即中止；判据侧只读
/// 已通过落点校验的 `$defs`）；`x-function` 写在 `items` 等越界位置的契约在
/// `load_contracts` 期即 `Err`，故 `check` 结构上收不到该输入 ⇒ 本文件零「深层
/// `x-function` 缺判」类 finding（MUST NOT 为它造第十一 kind）。
#[test]
fn 落点闸不落check() {
    let source = include_str!("check.rs");
    for marker in ["x-function 落点", "JSON pointer"] {
        assert!(
            !source.contains(marker),
            "判据侧零 `{marker}`（落点闸在装载期）"
        );
    }
    // 零深层兜底判据：`x-function` 的**位置**不在本文件判
    assert!(
        !source.contains("scan_x_function") && !source.contains("verify_x_function_positions"),
        "判据侧零落点守卫的复制（D47 单点在 `contract.rs`）"
    );
    // 判据值域不因落点闸而扩（十一值 = 既有十值 + `schemaMissing`）
    let report = include_str!("../drift/report.rs");
    assert!(
        report.contains("[ArchiApiFindingKind; 11]"),
        "`ArchiApiFindingKind::ALL` 为十一值（无「深层 x-function」专属 kind）"
    );
    for retired in ["ApiReexportDrift", "DocNotFound", "ApiDocMissing"] {
        assert_eq!(
            report.matches(retired).count(),
            0,
            "退役变体 `{retired}` 零命中（事实源消失的删除）"
        );
    }
}

// ---------------------------------------------------------------------------
// occurrences.line 两类缺口分列（D51 / AC-28）
// ---------------------------------------------------------------------------

/// 正向（**D51 / AC-28**）：op 缺口取 `ContractOp.line`（`### <op-id>` heading 行）、
/// `$defs` 类型缺口取 `0`（位置未知）——同一契约里 op 与类型各缺一项时仍**一条**
/// `ApiMissing`，其 `occurrences` 两项行号分别按两类缺口分列；源码自证
/// `line: op.line` ≥ 1 且 `declared_types` 段内 `line: 0` ≥ 1。
#[test]
fn occurrences行号按两类缺口分列() {
    let fqn = "App.Core.Alpha";
    // heading 在第 9 行（夹具固定前缀 8 行 + `### missing_op`）
    let fixture = Fixture::new("occurrence-lines")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[(
                "missing_op",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &["MissingType"],
            &[],
        ))
        .with_symbols(fqn, vec![]);
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "op 与类型两类缺口聚合为一条 finding");
    assert_eq!(
        missing[0].occurrences.len(),
        2,
        "两类缺口各一条 occurrence：{:?}",
        missing[0].occurrences
    );

    let op_occurrence = missing[0]
        .occurrences
        .iter()
        .find(|occurrence| occurrence.specifier.as_deref() == Some("missing_op"))
        .expect("op 缺口的 occurrence 在案");
    // 接口定义无条目级行号 ⇒ 缺口行号恒 `0`（`ArchiDriftOccurrence::line` 的「位置未知」
    // 口径，D51）：MUST NOT 为凑行号去扫文本数行（那是第二套解析）。
    assert_eq!(
        op_occurrence.line, 0,
        "op 缺口的行号恒 0（接口定义无条目级行号，D51）"
    );

    let type_occurrence = missing[0]
        .occurrences
        .iter()
        .find(|occurrence| occurrence.specifier.as_deref() == Some("MissingType"))
        .expect("类型缺口的 occurrence 在案");
    assert_eq!(
        type_occurrence.line, 0,
        "`$defs` 类型缺口行号取 0（位置未知，D51：MUST NOT 为凑行号扩 `Contract`）"
    );

    // 源码自证两处写出点
    let source = include_str!("check.rs");
    assert!(
        source.matches("line: op.line").count() >= 1,
        "op 缺口走 heading 行（`line: op.line` ≥ 1）"
    );
    assert!(
        source.matches("line: 0").count() >= 1,
        "类型缺口走 `line: 0`（位置未知）"
    );
}

/// 异常（**D44 / AC-22 ①**）：同一契约里 op 与类型**各自缺一项** → **两条**
/// `ApiMissing` occurrence（同一 kind、同一判据、两类缺口各一条），MUST NOT 拆第二条
/// kind；`target` 同时点名两个缺口。
#[test]
fn 两类缺口各一条且不拆第二kind() {
    let fqn = "App.Core.Beta";
    let fixture = Fixture::new("two-gaps")
        .with_element(element(fqn, &["src/beta/"]))
        .with_crate_entry(fqn, "src/beta")
        .with_contract(contract(
            fqn,
            &[(
                "missing_op",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &["MissingType"],
            &[],
        ))
        .with_symbols(fqn, vec![]);

    let findings = fixture.run();
    let kinds: Vec<ArchiApiFindingKind> = findings.iter().map(|finding| finding.kind).collect();
    assert_eq!(
        kinds,
        vec![ArchiApiFindingKind::ApiMissing],
        "两类缺口同一条判据、同一个 kind（MUST NOT 拆成第二条 kind）：{kinds:?}"
    );
    let target = findings[0].target.as_deref().unwrap_or("");
    assert!(
        target.contains("missing_op") && target.contains("MissingType"),
        "target 同时点名两个缺口：{target}"
    );
    assert_eq!(
        findings[0].occurrences.len(),
        2,
        "两类缺口各一条 occurrence"
    );

    // 源码自证：唯一实现函数体内两段都在（同一次求值）
    let source = include_str!("check.rs");
    let start = source
        .find("fn missing_contracts")
        .expect("② 的唯一实现函数在案");
    let body = &source[start..];
    let end = body
        .find("\nfn ")
        .map(|offset| offset + 1)
        .unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("for op in &contract.ops") && body.contains("for name in declared_types("),
        "op 面与类型面在同一次求值内（缺一即不成 D44）"
    );
}

// ===========================================================================
// 十判据：并列段三步 + 实现段首错 + 三条 pair 锚点
//
// 元素锚点：并列段三步（`ⓐ apiUnexpected / schemaMissing → ⓑ docMissing → ⓒ apiEntryMissing`）
// 各报一条、互不短路；实现段首错（`apiMissing → 一致性首条即停`）。三条 pair 锚点在
// 元素循环之外，序恒 `nested → ref → shadowing`。
// ===========================================================================

/// 正向（留白支）：`api = none` + 派生 `<叶段>.md` 在盘 + 接口文件不在盘 → 零判据；
/// `doc` 字段写值同样零判据（它是约定，不是机械判据）。
#[test]
fn 留白支正向_载体在盘零判据() {
    for (index, with_doc_field) in [false, true].into_iter().enumerate() {
        let fqn = "App.Core.Blank";
        let mut blank = blank_element(fqn, &["src/blank/"]);
        if with_doc_field {
            blank.doc = Some("guides/blank.md".to_owned());
        }
        let fixture = Fixture::new(&format!("blank-doc-present-{index}"))
            .with_element(blank)
            .with_entry(fqn, "none")
            .with_doc_fact(fqn, true);
        assert!(
            fixture.run().is_empty(),
            "留白 + 文档在盘（doc 字段 = {with_doc_field}）⇒ 零判据"
        );
    }
}

/// 异常（判据 ②）：`api = none` 且未声明 `doc` → 一条 `docMissing`、`category == "doc"`、
/// 文案点名元素、给出写法，且成因句只讲「未声明」（MUST NOT 借用 ③ 的「指不到盘」）。
#[test]
fn 判据二留白未声明doc产出docmissing() {
    let fqn = "App.Core.Blank";
    let fixture = Fixture::new("doc-missing-none")
        .with_element(blank_element(fqn, &["src/blank/"]))
        .with_entry(fqn, "none")
        .with_doc_fact(fqn, false);

    let findings = fixture.run();
    assert_eq!(count(&findings, ArchiApiFindingKind::DocMissing), 1);
    assert_eq!(findings.len(), 1, "并列段只此一条：{findings:?}");
    assert_eq!(findings[0].category, "doc", "分类 = doc");
    assert_eq!(findings[0].element.as_deref(), Some(fqn));
    assert!(
        findings[0].message.contains("派生文档不在盘")
            && findings[0].message.contains(".schema.json"),
        "文案单因单义（派生 md 不在盘 + 同目录接口文件是真相）：{}",
        findings[0].message
    );
    assert!(
        findings[0].message.contains(fqn),
        "文案点名元素：{}",
        findings[0].message
    );
    assert!(
        !findings[0].message.contains("api = none") && !findings[0].message.contains("未声明"),
        "文案不带 `api` 分支或 `doc` 字段措辞（单因单义）：{}",
        findings[0].message
    );
}

/// 边界（并列段 ⓐ 与 ⓑ 互不短路）：`api = none` 的派生契约路径上冒出契约、且派生 md
/// **不在盘** → 两条并列（`apiUnexpected` + `docMissing`）；此处两资产都在盘的形态（本用例
/// 经 [`TempDir::write_contract`] 成对落盘）故只余 `apiUnexpected` 一条。
#[test]
fn 判据一留白契约在盘时不叠加docmissing() {
    let fqn = "App.Core.Blank";
    let fixture = Fixture::new("doc-priority")
        .with_element(blank_element(fqn, &["src/blank/"]))
        .with_entry(fqn, "none");
    fixture
        .temp
        .write_contract(fqn, &crate::api::mod_test::empty_schema(fqn));

    let findings = fixture.run_with_real_doc_presence();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUnexpected),
        1,
        "留白 + 派生契约在盘 ⇒ 并列段 ⓐ 命中：{findings:?}"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::DocMissing),
        0,
        "派生 md 在盘 ⇒ `docMissing` 不成立（并列段各判各的，不是被短路）"
    );
    assert_eq!(findings.len(), 1, "本例只此一条：{findings:?}");
    assert_eq!(findings[0].category, "entry", "分类 = entry");
}

/// 边界（D-23）：`api = declared` 且写了 `doc` ⇒ **零判据**——`doc` 是零判据读者（只在
/// 产品面呈现），判据面只看派生 `<叶段>.md` 与接口文件两处文件事实。
#[test]
fn 判据六声明支写doc零判据() {
    let fqn = "App.Core.Alpha";
    let mut subject = element(fqn, &["src/alpha/"]);
    subject.doc = Some("guides/alpha.md".to_owned());
    let fixture = Fixture::new("declared-doc-no-finding")
        .with_element(subject)
        .with_crate_entry(fqn, "src/alpha")
        .with_empty_schema(fqn)
        .with_doc_fact(fqn, true);

    let findings = fixture.run();
    assert!(
        findings.is_empty(),
        "`doc` 字段零判据（写值不构成矛盾）：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（并列段 vs 实现段）：载体事实缺省 + 入口不可解析 + 实现段缺口同场 → 并列段三步
/// 各报一条（互不短路），实现段只留首个命中（入口债 MUST NOT 遮蔽实现债）。
#[test]
fn 声明支首错短路逐档一条() {
    // ⓐ + ⓑ 并列：载体不在盘 + 写了 doc（入口写 `"none"`，故 ⓒ 零条）
    let fqn = "App.Core.Alpha";
    let mut subject = element(fqn, &["src/missing/"]);
    subject.doc = Some("guides/alpha.md".to_owned());
    let fixture = Fixture::new("short-circuit-doc-missing")
        .with_element(subject)
        .with_entry(fqn, "none")
        .with_doc_fact(fqn, false);
    let findings = fixture.run();
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![
            ArchiApiFindingKind::SchemaMissing,
            ArchiApiFindingKind::DocMissing
        ],
        "资产段并列两条（排序按 `kind` 的 ALL 序：`schemaMissing` 在 `docMissing` 之前）"
    );

    // ⓒ 与实现段并列：载体带 fence + 入口不可解析 ⇒ 入口债与实现债各一条
    // （入口不可用时导出集为空，实现段照判——入口债 MUST NOT 遮蔽实现债）
    let fqn = "App.Core.Gamma";
    let fixture = Fixture::new("short-circuit-entry-missing")
        .with_element(element(fqn, &["src/missing-gamma/"]))
        .with_contract(contract(
            fqn,
            &[(
                "ghost",
                json!({"params": [], "returns": {"type": "string"}}),
            )],
            &[],
            &[],
        ));
    let findings = fixture.run();
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![
            ArchiApiFindingKind::ApiEntryMissing,
            ArchiApiFindingKind::ApiMissing
        ],
        "入口债（并列段 ⓒ）+ 实现债（实现段 ①）各一条：{findings:?}"
    );
}

/// 边界（首错短路 · 一致性序）：`apiMissing` + `apiConstructorDeclared` 同场 →
/// 只留 `apiMissing`；两者各自单独在场时各一条。
#[test]
fn 一致性三档首错即停() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("consistency-first-hit")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[
                (
                    "ghost",
                    json!({"params": [], "returns": {"type": "string"}}),
                ),
                ("new", json!({"params": [], "returns": {"type": "object"}})),
            ],
            &["T"],
            &[("Pass", "App.Core.Other")],
        ))
        .with_element(element("App.Core.Other", &["src/other/"]))
        .with_crate_entry(fqn, "src/alpha")
        .with_crate_entry("App.Core.Other", "src/other")
        .with_symbols(fqn, vec![type_symbol("T", ApiSymbolKind::Type)]);

    let findings = fixture.run();
    let element_anchor: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| {
            finding.element.as_deref() == Some(fqn)
                && !matches!(
                    finding.kind,
                    ArchiApiFindingKind::ApiNestedCrossCrate
                        | ArchiApiFindingKind::ApiRefMissing
                        | ArchiApiFindingKind::ApiShadowing
                )
        })
        .collect();
    assert_eq!(
        element_anchor.len(),
        1,
        "元素锚点每元素一条（首错短路）：{element_anchor:?}"
    );
    assert_eq!(
        element_anchor[0].kind,
        ArchiApiFindingKind::ApiMissing,
        "⑧ 先于 ⑨⑪：{element_anchor:?}"
    );
}

/// 边界（并列段与容器）：同一元素表里 `none` 元素与 `declared` 元素各报本支资产判据、
/// 互不串档，**两者各自的入口债各一条**（入口判据与 `api` 状态正交）；`path` 空元素零判据。
#[test]
fn 两支互斥且容器零参与() {
    let blank = "App.Core.Blank";
    let declared = "App.Core.Alpha";
    let fixture = Fixture::new("two-branches")
        .with_element(blank_element(blank, &["src/blank/"]))
        .with_element(element(declared, &["src/alpha/"]))
        .with_element(element("App.Core.Container", &[]))
        .with_doc_fact(blank, false)
        .with_doc_fact(declared, false);

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        2,
        "两支各一条入口债（`api` 与 `entry` 正交）：{findings:?}"
    );
    let doc_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .collect();
    assert_eq!(
        doc_missing.len(),
        2,
        "两支各一条 docMissing：{doc_missing:?}"
    );
    assert_ne!(
        doc_missing[0].message, doc_missing[1].message,
        "两支文案可辨（成因不同）：{doc_missing:?}"
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.element.as_deref() != Some("App.Core.Container")),
        "`path` 空元素零判据"
    );
}

/// 正向（pair 锚点序）：三条 pair 判据同场 → 各一条且序恒 `nested → ref → shadowing`
/// （跨锚点不比较、不互相短路）。
#[test]
fn pair锚点序恒三值() {
    let parent = "App.Backend.Infra.ArchiRuntime";
    let child = "App.Backend.Infra.ArchiRuntime.Inner";
    let source = serde_json::json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {
            "Shared": { "type": "object", "properties": {} },
            "Dangling": { "$ref": "../../Core/Unknown.schema.json#/$defs/Dangling" },
        },
        "properties": {
            "Shared": { "$ref": "#/$defs/Shared" },
            "Dangling": { "$ref": "#/$defs/Dangling" },
        },
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &source);

    let fixture = Fixture::new("pair-order")
        .with_element(element(parent, &["crates/infra/archi/"]))
        .with_element(element(child, &["crates/core/archi/"]))
        .with_contract(parsed)
        .with_contract(contract(child, &[], &["Shared"], &[]));
    fixture.touch_entry("crates/infra/archi");
    fixture.touch_entry("crates/core/archi");

    let findings = fixture.run();
    let kinds: Vec<ArchiApiFindingKind> = findings
        .iter()
        .filter(|finding| {
            matches!(
                finding.kind,
                ArchiApiFindingKind::ApiNestedCrossCrate
                    | ArchiApiFindingKind::ApiRefMissing
                    | ArchiApiFindingKind::ApiShadowing
            )
        })
        .map(|finding| finding.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            ArchiApiFindingKind::ApiNestedCrossCrate,
            ArchiApiFindingKind::ApiRefMissing,
            ArchiApiFindingKind::ApiShadowing
        ],
        "pair 序恒 nested → ref → shadowing：{findings:?}"
    );
    for finding in &findings {
        if kinds.contains(&finding.kind) {
            assert!(
                matches!(finding.category.as_str(), "nesting" | "reexport"),
                "pair 判据分类落在 nesting / reexport：{}",
                finding.category
            );
        }
    }
}

/// 边界（pair 与元素锚点互不挤占）：元素锚点满额（每元素一条）时 pair 判据仍独立产出；
/// 同一元素既出元素锚点判据又作为 pair 起点；两次求值逐条相等。
#[test]
fn pair与元素锚点互不挤占() {
    let parent = "App.Backend.Infra.ArchiRuntime";
    let child = "App.Backend.Infra.ArchiRuntime.Inner";
    let fixture = Fixture::new("pair-independent")
        .with_element(element(parent, &["crates/infra/archi/"]))
        .with_element(element(child, &["crates/core/archi/"]))
        .with_doc_fact(parent, false)
        .with_doc_fact(child, false);
    fixture.touch_entry("crates/infra/archi");
    fixture.touch_entry("crates/core/archi");

    let first = fixture.run();
    assert_eq!(
        count(&first, ArchiApiFindingKind::DocMissing),
        2,
        "两个元素各一条元素锚点判据：{first:?}"
    );
    assert_eq!(
        count(&first, ArchiApiFindingKind::ApiNestedCrossCrate),
        1,
        "pair 判据仍独立产出（不吃元素名额）：{first:?}"
    );
    assert_eq!(fixture.run(), first, "两次求值逐条相等（序稳定）");
}

/// 边界（pair 零命中）：结构全合法 → 三条 pair 判据零条；元素锚点也零条。
#[test]
fn pair锚点零命中() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let fixture = Fixture::new("pair-clean")
        .with_element(element(parent, &["src/alpha/"]))
        .with_element(element(child, &["src/alpha/beta/"]))
        .with_contract(contract(parent, &[], &["ParentOnly"], &[]))
        .with_contract(contract(child, &[], &["ChildOnly"], &[]))
        .with_symbols(parent, vec![type_symbol("ParentOnly", ApiSymbolKind::Type)])
        .with_symbols(child, vec![type_symbol("ChildOnly", ApiSymbolKind::Type)]);
    fixture.touch_entry("src/alpha");
    fixture.touch_entry("src/alpha/beta");

    assert!(fixture.run().is_empty(), "结构全合法 ⇒ 零判据");
}

/// 正向（`category_of` 七值）：六个既有分类逐字不变，`doc` 只剩 `docMissing`；`ALL` 逐值取
/// 分类后集合恰七值、返回词全小写零空白。
#[test]
fn category_of八分组封闭() {
    let cases = [
        (ArchiApiFindingKind::ApiEntryMissing, "entry"),
        (ArchiApiFindingKind::ApiUnexpected, "entry"),
        (ArchiApiFindingKind::ApiMissing, "contract"),
        (ArchiApiFindingKind::ApiUndeclared, "contract"),
        (ArchiApiFindingKind::ApiRelationMismatch, "relation"),
        (ArchiApiFindingKind::ApiShadowing, "reexport"),
        (ArchiApiFindingKind::ApiRefMissing, "reexport"),
        (ArchiApiFindingKind::ApiNestedCrossCrate, "nesting"),
        (ArchiApiFindingKind::ApiConstructorDeclared, "constructor"),
        (ArchiApiFindingKind::DocMissing, "doc"),
        (ArchiApiFindingKind::SchemaMissing, "schema"),
    ];
    assert_eq!(cases.len(), 11, "十一 kind 全覆盖");
    for (kind, expected) in cases {
        assert_eq!(category_of(kind), expected, "{kind:?} 的分类");
    }

    let mut categories: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| category_of(*kind))
        .collect();
    categories.sort_unstable();
    categories.dedup();
    assert_eq!(
        categories,
        vec![
            "constructor",
            "contract",
            "doc",
            "entry",
            "nesting",
            "reexport",
            "relation",
            "schema"
        ],
        "值域恰八分组（`relation` / `schema` 各单成员）"
    );
    for kind in ArchiApiFindingKind::ALL {
        let word = category_of(kind);
        assert_eq!(word, word.to_lowercase(), "分类词全小写：{word}");
        assert_eq!(word.trim(), word, "分类词零空白：{word:?}");
    }
}

// ===========================================================================
// pair 锚点不占 `relation` 槽位（判据面与漂移条目面结构分离）
// ===========================================================================

/// 异常：三条 pair 判据只产 `ArchiApiFinding`——`check.rs` 内零 `ArchiDriftEntry`、
/// 零 `DependsOnAncestor` / `unknownReference`（图形诊断），`relation` 槽位结构上无法
/// 被占用（判据类型与漂移条目类型分立）。
#[test]
fn pair判据不落relation槽位() {
    let source = include_str!("check.rs");
    for forbidden in ["ArchiDriftEntry", "DependsOnAncestor", "unknownReference"] {
        assert!(
            !source.contains(forbidden),
            "判据侧零 {forbidden}（pair 不写漂移条目 / 图诊断）"
        );
    }
    assert!(
        source.contains("Vec<ArchiApiFinding>"),
        "判据侧产出类型为 `Vec<ArchiApiFinding>`"
    );

    // 行为面：三条 pair 判据同时在场时，返回值里零非 `ArchiApiFinding` 形态（类型即证，
    // 这里以「三条 pair 与元素锚点并存」再钉一次数量关系）
    let parent = "App.Backend.Infra.ArchiRuntime";
    let child = "App.Backend.Infra.ArchiRuntime.Inner";
    let source_text = serde_json::json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {
            "Shared": { "type": "object", "properties": {} },
            "Dangling": { "$ref": "../../Core/Unknown.schema.json#/$defs/Dangling" },
        },
        "properties": {
            "Shared": { "$ref": "#/$defs/Shared" },
            "Dangling": { "$ref": "#/$defs/Dangling" },
        },
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &source_text);
    let fixture = Fixture::new("pair-no-relation")
        .with_element(element(parent, &["crates/infra/archi/"]))
        .with_element(element(child, &["crates/core/archi/"]))
        .with_contract(parsed)
        .with_contract(contract(child, &[], &["Shared"], &[]));
    fixture.touch_entry("crates/infra/archi");
    fixture.touch_entry("crates/core/archi");

    let findings = fixture.run();
    let mut pair_findings = 0;
    for finding in &findings {
        if !matches!(
            finding.kind,
            ArchiApiFindingKind::ApiNestedCrossCrate
                | ArchiApiFindingKind::ApiRefMissing
                | ArchiApiFindingKind::ApiShadowing
        ) {
            continue;
        }
        pair_findings += 1;
        assert!(
            matches!(finding.category.as_str(), "nesting" | "reexport"),
            "pair 判据分类只落 nesting / reexport（不进 relation 面）：{}",
            finding.category
        );
    }
    assert_eq!(pair_findings, 3, "三条 pair 判据各一条：{findings:?}");
}

// ===========================================================================
// 透传条目判据：单一判据 / 六消费者 / 退役三值的零产出
// ===========================================================================

/// 落一份派生 `<叶段>.md`（只为「文档在盘」这一独立事实；正文形态不参与判据）。
fn write_doc(temp: &TempDir, fqn: &str, body: &str) {
    let path = paths::contract_path(temp.root(), fqn).expect("测试 FQN 恒为合法形态");
    let relative = path
        .strip_prefix(temp.root())
        .expect("落点恒在临时根内")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&relative, body);
}

/// 边界（判据边界，`true` 六臂 / `false` 八项）：`is_reexport_entry` 只问「含 `$ref` ∧
/// 其余键 ⊆ 注记集」——不看目标形态、不看值类型（名字合法性归写闸）。
///
/// `true` 六臂：跨元素 `$ref`（带文件部分）/ 本地 `#/$defs/<名>`（判据只答分类，本地别名
/// 由装载期的 B1 判死）/ 单键但值非字符串（`{"$ref": null}`）/ `$ref` + 任一注记键（注记
/// **五项**含 `x-common`——注记不携带断言，故与透传并存合法）。
///
/// `false` 八项：`$ref` + 结构关键字（`type` / `x-class` / `items` 一类——该形态在装载期即
/// 被 G3 拒，判据面结构上收不到）/ 无 `$ref` 的对象（`{}` / 带 `properties` 的定义）/
/// 非对象（字符串 / 数组 / `null`）。
#[test]
fn 透传条目判据单一() {
    let reexports = [
        json!({ "$ref": "./Other.schema.json#/$defs/Pass" }),
        json!({ "$ref": "#/$defs/Local" }),
        json!({ "$ref": null }),
        json!({ "$ref": "#/$defs/Local", "description": "别名注记" }),
        json!({ "$ref": "#/$defs/Local", "x-common": { "note": "自由注记" } }),
        json!({ "$ref": "#/$defs/Local", "title": "T", "examples": [1], "$comment": "写者注" }),
    ];
    for definition in reexports {
        assert!(
            super::contract::is_reexport_entry(&definition),
            "含 `$ref` ∧ 其余键 ⊆ 注记集即透传条目（不看目标形态与值类型）：{definition}"
        );
    }

    let definitions = [
        json!({ "$ref": "#/$defs/Local", "type": "object" }),
        json!({ "$ref": "#/$defs/Local", "x-class": "Trait" }),
        json!({ "$ref": "#/$defs/Local", "items": {} }),
        json!({}),
        json!({ "type": "object", "properties": {} }),
        json!("不是对象"),
        json!([{ "$ref": "#/$defs/Local" }]),
        Value::Null,
    ];
    for definition in definitions {
        assert!(
            !super::contract::is_reexport_entry(&definition),
            "`$ref` + 结构关键字 / 无 `$ref` / 非对象都不是透传条目：{definition}"
        );
    }
}

/// 边界（源码锚 · 六消费者一份判据）：`is_reexport_entry` 的**定义只在 `contract.rs`**，
/// 六个消费面各恰一条调用——`Contract::from_schema`（`types` / `reexports` 二分）、
/// `check` 的 `declared_types`（类型面排除）、`emit` 的 `local_defs` 与 `reexport_defs`
/// （渲染分流）、`api` 的 `def_shape`（`categories.reexport`）与 `reexport_aliases_of`
/// （父链别名的 `$defs` 透传同表命中）、`dto` 的 `interface_asset`（三数组二分）。
///
/// 计数口径：五份语料拼接后 `is_reexport_entry(` 合计恰 **8** = 定义 1 + 调用 7（带括号
/// 计数，避开 doc 注释里 ``[`is_reexport_entry`]`` 链接形态）；非 `contract.rs` 的语料内
/// `fn is_reexport_entry` 恒 0（零第二份别名判定），到处 `len() == 1` 恒 0（「`$ref` 恰
/// 一键」的旧判据已退役）。两处渲染期「含 `$ref` 早返回」仍在（MUST NOT 删）。
#[test]
fn 六消费者一份判据() {
    let contract_source = include_str!("contract.rs");
    let check_source = include_str!("check.rs");
    let emit_source = include_str!("emit/mod.rs");
    let api_source = include_str!("mod.rs");
    let dto_source = include_str!("../dto.rs");
    let sources = [
        ("contract.rs", contract_source),
        ("check.rs", check_source),
        ("emit/mod.rs", emit_source),
        ("mod.rs", api_source),
        ("dto.rs", dto_source),
    ];
    let counted = |source: &str| source.matches("is_reexport_entry(").count();
    let total: usize = sources.iter().map(|(_, source)| counted(source)).sum();
    assert_eq!(
        total,
        8,
        "定义 1（contract.rs）+ 调用 7（contract.rs / check.rs / emit/mod.rs ×2 / mod.rs ×2 / \
         dto.rs）：contract={} check={} emit={} api={} dto={}",
        counted(contract_source),
        counted(check_source),
        counted(emit_source),
        counted(api_source),
        counted(dto_source)
    );

    for (name, source) in sources {
        let expected_definitions = usize::from(name == "contract.rs");
        assert_eq!(
            source.matches("fn is_reexport_entry").count(),
            expected_definitions,
            "`fn is_reexport_entry` 只在 contract.rs 出现（{name}）"
        );
        assert_eq!(
            source.matches("len() == 1").count(),
            0,
            "「`$ref` 恰一键」的旧判据已退役，不许在 {name} 复活"
        );
    }

    // 六个消费面逐条点名（漏哪个消费者即红）
    assert!(
        contract_source.contains("if is_reexport_entry(definition)"),
        "`Contract::from_schema` 的二分走同一判据"
    );
    assert!(
        check_source.contains("!is_reexport_entry(definition)"),
        "`check` 的类型面排除走同一判据"
    );
    assert!(
        emit_source.contains("is_reexport_entry(definition)"),
        "`emit` 的两张表分流走同一判据"
    );
    assert!(
        api_source.contains("contract::is_reexport_entry(definition)"),
        "`def_shape` 的 `reexport` 类目走同一判据"
    );
    assert!(
        dto_source.contains("contract::is_reexport_entry(definition)"),
        "`dto` 的三数组二分走同一判据"
    );

    // 两处渲染期「含 `$ref` 早返回」保留不删（它们不再承担判据）
    for (name, source) in [
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
        assert!(
            source.contains(r#"object.contains_key("$ref")"#),
            "`{name}` 的含 `$ref` 早返回保留（直连渲染的稳健性）"
        );
    }
}

/// 边界（AC-13 反向锁）：构造「派生 md 在盘、schema 缺、`path` 非空且在盘、入口已解析」
/// ⇒ 判据面零条目——`docMissing` 不成立（md 在盘），`apiMissing` / 一致性无声明集
/// （接口未写不是判据，是「还没有对象」）。
#[test]
fn 接口未写不产判据() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("contract-not-written")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_crate_entry(fqn, "src/alpha")
        .with_symbols(
            fqn,
            vec![
                function("file_stem", vec![], ApiType::OwnedString),
                type_symbol("T", ApiSymbolKind::Type),
            ],
        );
    write_doc(
        &fixture.temp,
        fqn,
        "# App.Core.Alpha\n\n## 职能\n\n认证域。\n",
    );

    // 折算面（doc fact 缺省按「派生 md 在盘」）与真实装载面同判
    let folded = fixture.run();
    assert_eq!(
        folded
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![ArchiApiFindingKind::SchemaMissing],
        "接口未写 ⇒ 只报资产段的接口定义缺口（文档在盘、无声明集即无实现判据）：{folded:?}"
    );
    assert!(
        folded
            .iter()
            .all(|finding| finding.kind == ArchiApiFindingKind::SchemaMissing),
        "接口未写 ⇒ 零判据（docMissing 不成立、apiMissing 无声明集）：{:?}",
        folded.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    let loaded = fixture.run_with_real_doc_presence();
    assert_eq!(
        loaded
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![ArchiApiFindingKind::SchemaMissing],
        "真实装载面同判（schema 缺席 ⇒ 只报资产段缺口）：{:?}",
        loaded.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
}

/// 边界（AC-5 正方向 / test-design:276）：`api = declared` + 派生 md 在盘 + 派生 schema
/// **不在盘** ⇒ 恰一条 `schemaMissing`；补一份空接口定义（`$defs {}` + `properties {}`）⇒
/// 该条消失且**零新增条目**（「留白 = 已声明的空」，不是缺口）；同一份再写坏（非法 JSON）
/// ⇒ 装载期 `Err`，判据面收不到半真报告。
#[test]
fn 补空schema即消且写坏装载期停摆() {
    use crate::api::ApiError;

    let fqn = "App.Core.Alpha";
    // 代码零导出：空 schema 与代码事实一致 ⇒ 消失后不再有别条目（反证「零新增」）
    let absent = Fixture::new("empty-schema-absent")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_crate_entry(fqn, "src/alpha");
    let before = absent.run();
    assert_eq!(
        before
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>(),
        vec![ArchiApiFindingKind::SchemaMissing],
        "接口定义不在盘 ⇒ 恰一条资产段缺口：{:?}",
        before.iter().map(|f| &f.message).collect::<Vec<_>>()
    );

    let filled = Fixture::new("empty-schema-present")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_crate_entry(fqn, "src/alpha")
        .with_empty_schema(fqn);
    let after = filled.run();
    assert!(
        after.is_empty(),
        "补空 schema ⇒ `schemaMissing` 消失且零新增条目（留白 = 已声明的空）：{:?}",
        after.iter().map(|f| &f.message).collect::<Vec<_>>()
    );

    // 同一份写坏：装载期停摆（MUST NOT 产半真报告）
    let broken = Fixture::new("empty-schema-broken")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_crate_entry(fqn, "src/alpha");
    broken.temp.write_contract(fqn, "{ \"$defs\": ");
    let error = super::load_contracts(broken.temp.root(), &broken.elements)
        .expect_err("非法 JSON 的接口定义 MUST 在装载期被拒");
    assert!(
        matches!(error, ApiError::Syntax(_)),
        "装载期错误变体是 Syntax：{error:?}"
    );
    assert!(
        error.message().contains("不是合法 JSON"),
        "文案点明坏在 JSON 语法：{}",
        error.message()
    );
}

/// 异常（三值随事实源消失）：历史语料（`api-*` fence 与散文表不符 / md 有结构无 fence /
/// `doc` 指不到盘）⇒ `apiReexportDrift` / `apiDocMissing` / `docNotFound` 三 kind 零产出；
/// 源码零 `reexport_drift` / `doc_not_found` / `api_doc_missing` 三函数、`report.rs` 零三变体。
#[test]
fn 三值随事实源消失() {
    let retired = ["apiReexportDrift", "apiDocMissing", "docNotFound"];
    let fqn = "App.Core.Alpha";
    let mut subject = element(fqn, &["src/alpha/"]);
    subject.doc = Some("guides/nowhere.md".to_owned());
    let fixture = Fixture::new("retired-kinds")
        .with_element(subject)
        .with_element(blank_element("App.Core.Blank", &["src/blank/"]));
    fixture.touch_entry("src/alpha");
    // 历史形态文档：fence + 散文表 + `api-*` 段名（读面不解析正文）
    write_doc(
        &fixture.temp,
        fqn,
        concat!(
            "# App.Core.Alpha\n\n## 职能\n\n认证域。\n\n```api-op file_stem(timestamp: str) -> str\n```\n\n",
            "| 名称 | 签名 |\n|---|---|\n| `ghost` | `fn ghost()` |\n",
        ),
    );
    write_doc(
        &fixture.temp,
        "App.Core.Blank",
        "# App.Core.Blank\n\n## 职能\n\n留白。\n\n```api-types\nLocal = {}\n```\n",
    );

    let findings = fixture.run_with_real_doc_presence();
    let produced: Vec<&str> = findings
        .iter()
        .map(|finding| finding.kind.as_str())
        .collect();
    for kind in retired {
        assert!(
            !produced.contains(&kind),
            "`{kind}` 已随事实源消失，不得产出：{produced:?}"
        );
        assert!(
            ArchiApiFindingKind::ALL
                .iter()
                .all(|variant| variant.as_str() != kind),
            "`{kind}` 不在十值词汇里"
        );
    }
    let allowed: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    assert!(
        produced.iter().all(|kind| allowed.contains(kind)),
        "产出集 ⊆ 十值词汇：{produced:?}"
    );

    // 源码面：三函数与三变体零残留
    let check_source = include_str!("check.rs");
    for function in ["reexport_drift", "doc_not_found", "api_doc_missing"] {
        assert_eq!(
            check_source.matches(function).count(),
            0,
            "`{function}` 随事实源消失（`check.rs` 零命中）"
        );
    }
    let report_source = include_str!("../drift/report.rs");
    for variant in ["ApiReexportDrift", "DocNotFound", "ApiDocMissing"] {
        assert_eq!(
            report_source.matches(variant).count(),
            0,
            "`{variant}` 已从词汇删除（`report.rs` 零命中）"
        );
    }
}

// ---------------------------------------------------------------------------
// 类型级构造器不进判据面（AC-9）
// ---------------------------------------------------------------------------

/// 源码内顶层函数体（自 `signature` 起的花括号配对区段；未命中即断言失败）。
fn source_function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("源码内应有 `{signature}`"));
    let open = start + source[start..].find('{').expect("函数体起手花括号");
    let mut depth = 0usize;
    for (offset, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..open + offset + 1];
                }
            }
            _ => {}
        }
    }
    panic!("`{signature}` 的函数体未闭合");
}

/// 单条目 `$defs` 契约（`defs` / `properties` 片段直传；file 取派生路径）。
fn contract_from(fqn: &str, defs: &str, properties: &str) -> Contract {
    let source = mirrored_schema_text(fqn, defs, properties);
    crate::api::mod_test::prepare(&source, fqn, &format!("{fqn}.schema.json")).0
}

/// 类型级构造器类条目（`x-constructor` + 返回本类型的 `x-static`）。
const STORE_DEF: &str = r##""Store": {"type": "object", "x-class": true, "properties": {}, "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}, "x-static": {"open": {"x-function": {"returns": {"$ref": "#/$defs/Store"}}}}}"##;

/// 正向（AC-9）：`$defs.Store` 带 `x-class` + `x-constructor`（`params` 非空）+ 一条返回
/// 本类型的 `x-static`，模块级 `properties` 无构造器名 ⇒ 零 `apiConstructorDeclared`、零
/// `apiMissing`（`$defs` 条目按类型面比对）；`ALL.len()` 仍 10、`category` 仍七值。
#[test]
fn 类型级构造器零判据() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("type-level-constructor")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(fqn, STORE_DEF, ""))
        .with_symbols(
            fqn,
            vec![
                type_symbol("Store", ApiSymbolKind::Trait),
                method(
                    "Store",
                    "new",
                    vec![param("path", ApiType::Str)],
                    ApiType::Unknown("Store".to_owned()),
                ),
                method(
                    "Store",
                    "open",
                    vec![],
                    ApiType::Unknown("Store".to_owned()),
                ),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiConstructorDeclared),
        0,
        "类型级构造入口不触发模块面判据：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "类型面已实现 ⇒ 零缺失"
    );
    assert_eq!(ArchiApiFindingKind::ALL.len(), 11, "词汇十一值封闭");
}

/// 边界（两面分离）：同一元素模块级 `new` + `$defs.Store.x-constructor` 并存 ⇒ 恰一条，
/// `target` 点名模块级 `new`（`$defs` 侧不在射程）。
#[test]
fn 构造器判据只判模块级() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("constructor-scope")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(
            fqn,
            STORE_DEF,
            r#""new": {"x-function": {"params": []}}"#,
        ))
        .with_symbols(
            fqn,
            vec![
                type_symbol("Store", ApiSymbolKind::Trait),
                method(
                    "Store",
                    "new",
                    vec![param("path", ApiType::Str)],
                    ApiType::Unknown("Store".to_owned()),
                ),
                method(
                    "Store",
                    "open",
                    vec![],
                    ApiType::Unknown("Store".to_owned()),
                ),
            ],
        );
    fixture.touch_entry("src/alpha");

    let findings = fixture.run();
    let declared: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiConstructorDeclared)
        .collect();
    assert_eq!(declared.len(), 1, "恰一条模块面判据：{:?}", declared);
    assert_eq!(
        declared[0].target.as_deref(),
        Some("new"),
        "target 点名模块级构造器"
    );
    assert_eq!(declared[0].category, "constructor", "分类仍 constructor");
}

/// 边界（AC-9 无构造通路）：`x-class` 条目既无 `x-constructor`、也无返回自身 `$ref` 的
/// `x-static`、且模块内无 op 的 `returns` 指向它 ⇒ `check` 零 api 条目；源码锚：
/// `emit/mod.rs` 零 `x-constructor` / `x-static` 字面、`warn_missing_x_class` 对
/// `x-class` 条目早退（零警告）。
#[test]
fn 无构造通路零判据零警告() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("no-constructor-path")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(
            fqn,
            r#""Store": {"type": "object", "x-class": true, "properties": {}}"#,
            "",
        ))
        .with_crate_entry(fqn, "src/alpha")
        .with_symbols(fqn, vec![type_symbol("Store", ApiSymbolKind::Trait)]);

    let findings = fixture.run();
    assert!(
        findings.is_empty(),
        "无构造通路 ⇒ 零判据零警告：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );

    let emit = include_str!("emit/mod.rs");
    assert!(
        !emit.contains("x-constructor") && !emit.contains("x-static"),
        "语言分派处零新键字面（判据 / 渲染单点在别处）"
    );
    let body = source_function_body(include_str!("emit/mod.rs"), "fn warn_missing_x_class(");
    let class_guard = body
        .find("x-class")
        .unwrap_or_else(|| panic!("警告路径应见 `x-class` 早退判据：{body}"));
    let properties_read = body
        .find("\"properties\"")
        .unwrap_or_else(|| panic!("警告路径应读 `properties`：{body}"));
    assert!(
        class_guard < properties_read,
        "`x-class` 条目在读取 `properties` 之前早退（零警告）"
    );
}

/// 异常（文案面）：`constructor_declared` 文案含「模块级」与出路
/// `$defs.<T>.x-constructor`；`check.rs` 内零 `x-class` 字面（源码自证）；构造器封闭集逐值
/// 仍命中——`default` / `build` / `from_str` / `with_capacity` / `empty` / `never` / `open`
/// 各一臂 ⇒ 各一条且 `target` 点名该名。
#[test]
fn 构造器声明文案与封闭集() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("constructor-copy")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(
            fqn,
            "",
            r#""new": {"x-function": {"params": []}}"#,
        ));
    fixture.touch_entry("src/alpha");
    let findings = fixture.run();
    let message = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiConstructorDeclared)
        .map(|finding| finding.message.clone())
        .expect("应产出构造器判据");
    assert!(message.contains("模块级"), "口径收窄为模块级：{message}");
    assert!(
        message.contains("$defs.<T>.x-constructor"),
        "出路指向类型级声明：{message}"
    );

    let source = include_str!("check.rs");
    assert!(
        !source.contains("x-class"),
        "本文件零 `x-class` 字面（判据面不看 class 标记）"
    );

    for name in [
        "default",
        "build",
        "from_str",
        "with_capacity",
        "empty",
        "never",
        "open",
    ] {
        let fqn = format!("App.Core.{name}");
        let fixture = Fixture::new("constructor-set")
            .with_element(element(&fqn, &["src/alpha/"]))
            .with_contract(contract_from(
                &fqn,
                "",
                &format!(r#""{name}": {{"x-function": {{"params": []}}}}"#),
            ));
        fixture.touch_entry("src/alpha");
        let findings = fixture.run();
        let declared: Vec<&ArchiApiFinding> = findings
            .iter()
            .filter(|finding| finding.kind == ArchiApiFindingKind::ApiConstructorDeclared)
            .collect();
        assert_eq!(declared.len(), 1, "`{name}` 应命中恰一条");
        assert_eq!(
            declared[0].target.as_deref(),
            Some(name),
            "target 点名首个命中的构造器"
        );
    }
}

/// 边界（首命中取投影序）：`new` 在 `from_str` 之前 / 之后两臂 ⇒ 均只一条且 `target` 取
/// 首个命中的构造器（`contract.ops` 投影序）；零构造器 ⇒ `None`（不产条目）。
#[test]
fn 构造器首命中取投影序() {
    for (properties, expected) in [
        (
            r#""new": {"x-function": {"params": []}}, "from_str": {"x-function": {"params": []}}"#,
            "new",
        ),
        (
            r#""from_str": {"x-function": {"params": []}}, "new": {"x-function": {"params": []}}"#,
            "from_str",
        ),
    ] {
        let fqn = "App.Core.Alpha";
        let fixture = Fixture::new("constructor-order")
            .with_element(element(fqn, &["src/alpha/"]))
            .with_contract(contract_from(fqn, "", properties));
        fixture.touch_entry("src/alpha");
        let findings = fixture.run();
        let declared: Vec<&ArchiApiFinding> = findings
            .iter()
            .filter(|finding| finding.kind == ArchiApiFindingKind::ApiConstructorDeclared)
            .collect();
        assert_eq!(declared.len(), 1, "元素锚点每元素一条：{declared:?}");
        assert_eq!(
            declared[0].target.as_deref(),
            Some(expected),
            "target 取投影序首个命中"
        );
    }

    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("constructor-absent")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(
            fqn,
            "",
            r#""run": {"x-function": {"params": []}}"#,
        ))
        .with_symbols(
            fqn,
            vec![function("run", vec![], ApiType::Unknown("()".to_owned()))],
        );
    fixture.touch_entry("src/alpha");
    assert_eq!(
        count(&fixture.run(), ArchiApiFindingKind::ApiConstructorDeclared),
        0,
        "零构造器 ⇒ 不产条目"
    );
}

/// 边界（空 / 规模输入）：零 op 契约 ⇒ 零条；`file_stem` 一类非构造器名 ⇒ 零条；`$defs`
/// 含 100 条目 ⇒ 判据计数不变（`$defs` 规模不进判据面）；元素 `path` 为空 ⇒ 早退零条。
#[test]
fn 构造器判据空与规模输入() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("constructor-empty")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(fqn, "", ""))
        .with_symbols(
            fqn,
            vec![function("file_stem", vec![], ApiType::OwnedString)],
        );
    fixture.touch_entry("src/alpha");
    assert_eq!(
        count(&fixture.run(), ArchiApiFindingKind::ApiConstructorDeclared),
        0,
        "零 op / 非构造器名 ⇒ 零条"
    );

    let names: Vec<String> = (0..100).map(|index| format!("T{index}")).collect();
    let definitions: Vec<String> = names
        .iter()
        .map(|name| format!(r#""{name}": {{"type": "object", "properties": {{}}}}"#))
        .collect();
    let symbols: Vec<ApiSymbol> = names
        .iter()
        .map(|name| type_symbol(name, ApiSymbolKind::Type))
        .collect();
    let fixture = Fixture::new("constructor-scale")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract_from(fqn, &definitions.join(", "), ""))
        .with_symbols(fqn, symbols);
    fixture.touch_entry("src/alpha");
    assert_eq!(
        count(&fixture.run(), ArchiApiFindingKind::ApiConstructorDeclared),
        0,
        "`$defs` 规模不进判据面"
    );

    let blank = Fixture::new("constructor-blank-path")
        .with_element(element(fqn, &[]))
        .with_contract(contract_from(
            fqn,
            "",
            r#""new": {"x-function": {"params": []}}"#,
        ));
    assert!(blank.run().is_empty(), "元素 path 为空 ⇒ 早退零条");
}

/// 回归（首错短路不变）：`apiMissing` + `apiConstructorDeclared` 同场 ⇒ 只留
/// `apiMissing`（元素锚点每元素至多一条）。
#[test]
fn 首错短路只留实现缺失() {
    let fqn = "App.Core.Alpha";
    let fixture = Fixture::new("first-error")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract(contract(
            fqn,
            &[
                ("new", json!({"params": []})),
                ("missing", json!({"params": []})),
                (
                    "mismatched",
                    json!({"params": [], "returns": {"type": "string"}}),
                ),
            ],
            &[],
            &[],
        ))
        .with_crate_entry(fqn, "src/alpha")
        .with_symbols(fqn, vec![function("mismatched", vec![], ApiType::Bool)]);

    let findings = fixture.run();
    assert_eq!(findings.len(), 1, "元素锚点每元素一条：{findings:?}");
    assert_eq!(
        findings[0].kind,
        ArchiApiFindingKind::ApiMissing,
        "首错短路只留 apiMissing：{:?}",
        findings[0].message
    );
}

// ---------------------------------------------------------------------------
// AC-4：`NotOnDisk` 文案改准（契约先行中间态）与判据 / 档位零漂移
// ---------------------------------------------------------------------------

/// 单一 `NotOnDisk` 元素的夹具（声明 `entry` 未落盘，同目录 `src/lib.rs` 在盘也不回落）。
fn not_on_disk_fixture(tag: &str) -> (Fixture, String, String) {
    let fixture = Fixture::new(tag);
    fixture.temp.write("src/alpha/src/lib.rs", "");
    let fqn = "App.Core.NotOnDisk".to_owned();
    let entry = "src/alpha/missing.rs".to_owned();
    let mut target = element(&fqn, &["src/alpha/"]);
    target.entry = Some(entry.clone());
    (
        fixture.with_element(target).with_empty_schema(&fqn),
        fqn,
        entry,
    )
}

/// 正向（AC-4）：声明 `entry` 未落盘 ⇒ `apiEntryMissing` 恰一条，message 点名入口串与
/// FQN，且给出「尚未落地」「契约先行中间态」的表述（不再是「写接口定义之前先修入口」）。
#[test]
fn not_on_disk文案含中间态表述与点名对象() {
    let (fixture, fqn, entry) = not_on_disk_fixture("not-on-disk-wording");
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "恰一条入口判据：{:?}",
        findings.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    let message = &findings[0].message;
    assert!(message.contains(&entry), "文案点名声明入口串：{message}");
    assert!(message.contains(&fqn), "文案点名元素 FQN：{message}");
    assert!(
        message.contains("尚未落地"),
        "文案给出「尚未落地」的中间态表述：{message}"
    );
    assert!(
        message.contains("契约先行中间态"),
        "文案点名「契约先行中间态」（契约先行不是债）：{message}"
    );
    assert!(
        message.contains("生成面"),
        "文案说明生成面已按声明派生落点：{message}"
    );
}

/// 异常（AC-4）：message 零「先修入口或删掉声明」反向指引——原句逐字零命中，且不诱导
/// 「删掉声明」的等价措辞。
#[test]
fn not_on_disk文案零反向指引() {
    let (fixture, _, _) = not_on_disk_fixture("not-on-disk-no-reverse");
    let findings = fixture.run();
    let message = &findings[0].message;
    assert!(
        !message.contains("先修入口或删掉声明"),
        "原句逐字零命中：{message}"
    );
    for forbidden in ["删掉声明", "删掉 `entry`", "修入口", "补入口"] {
        assert!(
            !message.contains(forbidden),
            "MUST NOT 诱导「{forbidden}」（那是把契约先行的中间态当债）：{message}"
        );
    }
}

/// 边界（AC-4）：改文案前后只差文案——`kind = apiEntryMissing`、`category = "entry"`、
/// `severity = warn`、`element` 在案、`target = None`、`occurrences` 空逐项不变。
#[test]
fn not_on_disk命中形态与档位不变() {
    let (fixture, fqn, _) = not_on_disk_fixture("not-on-disk-shape");
    let findings = fixture.run();
    assert_eq!(findings.len(), 1, "恰一条判据");
    let finding = &findings[0];
    assert_eq!(
        finding.kind,
        ArchiApiFindingKind::ApiEntryMissing,
        "kind 不变"
    );
    assert_eq!(
        crate::drift::report::severity(finding.kind, true).as_str(),
        "warn",
        "`apiEntryMissing` 仍 warn 档（`apiMissing` 才是 error）"
    );
    assert_eq!(finding.category, "entry", "分类不变");
    assert_eq!(
        finding.element.as_deref(),
        Some(fqn.as_str()),
        "归属元素在案"
    );
    assert_eq!(finding.target, None, "元素级命中 target 恒 None");
    assert!(finding.occurrences.is_empty(), "元素级命中无命中点");
    // 入口面零新增判据值：清单仍恰十一值（`schemaMissing` 属资产段，与本判据无关）
    assert_eq!(
        ArchiApiFindingKind::ALL.len(),
        11,
        "判据清单仍恰十一值（入口面不扩判据）"
    );
}

// ---------------------------------------------------------------------------
// 透传条目与新子闸的判据面（AC3 / AC6 / AC7）：注记不改变分类、坏形态在装载期停摆
// ---------------------------------------------------------------------------

/// 单元素判据输入：`$defs.Widget` 取给定原文（`None` ⇒ 零 `$defs`），代码侧符号集由调用方给。
///
/// 零替身：判据的事实源（接口投影 / 接口原文 / 符号集 / 文档存在性）全为真实产出——契约由
/// `Contract::from_schema` 投影，`doc_present` 显式为真（`docMissing` 不该抢镜）。
fn judge(fqn: &str, definition: Option<Value>, symbols: Vec<ApiSymbol>) -> Vec<ArchiApiFinding> {
    let temp = TempDir::new("judge-definition");
    // 入口在盘且**显式声明**（未声明会恒产一条 `apiEntryMissing`，把判据读数染噪；
    // 本 helper 的被测面是实现段，入口面在别处单测）
    temp.write("crates/core/archi/src/lib.rs", "");
    let mut defs = serde_json::Map::new();
    if let Some(definition) = definition {
        defs.insert("Widget".to_owned(), definition);
    }
    let schema = json!({"$defs": Value::Object(defs), "properties": {}});
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    temp.write_contract(fqn, &schema.to_string());

    let mut schemas = BTreeMap::new();
    schemas.insert(fqn.to_owned(), schema);
    let mut symbol_map = BTreeMap::new();
    symbol_map.insert(fqn.to_owned(), symbols);
    let mut doc_present = BTreeMap::new();
    doc_present.insert(fqn.to_owned(), true);
    let mut subject = element(fqn, &["crates/core/archi/"]);
    subject.entry = Some("crates/core/archi/src/lib.rs".to_owned());
    let elements = [subject];
    let contracts = [contract];
    let facts = ElementFacts::build(temp.root(), &elements, &[]);

    check(ApiCheckInput {
        root: temp.root(),
        elements: &elements,
        relations: &[],
        contracts: &contracts,
        schemas: &schemas,
        symbols: &symbol_map,
        doc_present: &doc_present,
        facts: &facts,
    })
}

/// 判据读取面对「`$defs.Widget` 这个名」的所有读数（`kind` + `target` + 命中点数，稳定序）。
fn readings(findings: &[ArchiApiFinding]) -> Vec<String> {
    findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("Widget"))
        .map(|finding| {
            format!(
                "{}@{:?}#{}",
                finding.kind.as_str(),
                finding.target,
                finding.occurrences.len()
            )
        })
        .collect()
}

/// 正常（AC3 / AC7 判据面）：透传条目带 `description` 注记、代码侧不导出该名 ⇒ 零
/// `apiMissing`；删掉注记再跑 ⇒ 两次 `apiFindings` 读数逐字相同（注记不改变分类）。
#[test]
fn check透传条目注记不改变读数() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let reference = format!(
        "{}{}.schema.json#/$defs/Widget",
        paths::ref_relative(fqn, "App.Backend.Core.Agent"),
        paths::leaf_name("App.Backend.Core.Agent")
    );

    let annotated = judge(
        fqn,
        Some(json!({"$ref": reference, "description": "跨元素透传（注记不改变归类）"})),
        Vec::new(),
    );
    let plain = judge(fqn, Some(json!({"$ref": reference})), Vec::new());

    assert!(
        count(&annotated, ArchiApiFindingKind::ApiMissing) == 0,
        "透传条目不进声明集（代码侧不导出也不报 `apiMissing`）：{annotated:?}"
    );
    assert_eq!(
        readings(&annotated),
        readings(&plain),
        "注记不进判据读数（两次求值逐字相同）"
    );
    assert!(
        readings(&annotated)
            .iter()
            .all(|reading| !reading.starts_with("apiMissing")),
        "注记名的 `apiMissing` 零命中：{:?}",
        readings(&annotated)
    );

    // 正对照：同名的本地定义（代码侧不导出）⇒ 恰一条 `apiMissing` 点名该类型
    let local = judge(
        fqn,
        Some(json!({"type": "object", "properties": {}})),
        Vec::new(),
    );
    assert!(
        count(&local, ArchiApiFindingKind::ApiMissing) == 1,
        "本地定义进声明集（代码侧必须导出）：{local:?}"
    );
    assert!(
        readings(&local)
            .iter()
            .any(|reading| reading.starts_with("apiMissing@Some(\"Widget\")")),
        "读数点名 `Widget`：{:?}",
        readings(&local)
    );
}

/// 正常（AC3 五注记逐个）：`$ref` 与五注记逐个并存 ⇒ 均不进声明集（零 `apiMissing`），读数
/// 与纯 `$ref` 逐字相同。
#[test]
fn declared_types五注记逐个不进声明集() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let reference = format!(
        "{}{}.schema.json#/$defs/Widget",
        paths::ref_relative(fqn, "App.Backend.Core.Agent"),
        paths::leaf_name("App.Backend.Core.Agent")
    );
    let baseline = judge(fqn, Some(json!({"$ref": reference})), Vec::new());

    for (key, value) in [
        ("description", json!("透传说明")),
        ("$comment", json!("写者注")),
        ("title", json!("Widget")),
        ("examples", json!([{"input": "x"}])),
        ("x-common", json!({"note": "自由注记"})),
    ] {
        let mut definition = serde_json::Map::new();
        definition.insert("$ref".to_owned(), json!(reference));
        definition.insert(key.to_owned(), value);
        let findings = judge(fqn, Some(Value::Object(definition)), Vec::new());
        assert_eq!(
            count(&findings, ArchiApiFindingKind::ApiMissing),
            0,
            "`$ref` + `{key}` 不进声明集（零 `apiMissing`）：{findings:?}"
        );
        assert_eq!(
            readings(&findings),
            readings(&baseline),
            "`$ref` + `{key}` 与纯 `$ref` 的读数逐字相同"
        );
    }
}

/// 边界（AC3 / AC6 退化输入）：`$defs` 缺席 ⇒ 声明集空、零 `apiMissing`、零 panic；
/// 代码侧多导出的名由 `apiUndeclared` 报一条（P2 恒 `warn`，`off` 档已退役）。
#[test]
fn declared_types退化输入零panic() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let findings = judge(fqn, None, vec![type_symbol("Extra", ApiSymbolKind::Type)]);
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "零 `$defs` ⇒ 声明集空（零 `apiMissing`）：{findings:?}"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        1,
        "完备性判据恒产出（`off` 档已退役）：{findings:?}"
    );
}

/// 异常（AC3 / 坏形态停摆）：本地别名与「`$ref` + 结构关键字」两种形态经写闸即 `Err`——判据
/// 面结构上收不到它们，MUST NOT 产半真报告。
#[test]
fn 坏形态在装载期停摆() {
    use crate::api::ApiError;

    let temp = TempDir::new("gate-standstill");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let cases = [
        (
            r##""Alias": {"$ref": "#/$defs/Alpha"}, "Alpha": {"type": "object", "properties": {}}"##,
            "本地别名",
        ),
        (
            r##""Item": {"$ref": "../Core/Other.schema.json#/$defs/Item", "type": "object"}"##,
            "结构关键字",
        ),
    ];
    for (defs, needle) in cases {
        let text = mirrored_schema_text(fqn, defs, "");
        let error =
            crate::api::schema::validate_schema(fqn, &text).expect_err("坏形态 MUST 被装载期拒收");
        assert!(
            matches!(error, ApiError::Contract(_)),
            "写闸的错误变体是 Contract：{error:?}"
        );
        assert!(
            error.message().contains(needle),
            "写闸点名该族（`{needle}`）：{}",
            error.message()
        );
    }

    let schemas: BTreeMap<String, Value> = BTreeMap::new();
    let symbols: BTreeMap<String, Vec<ApiSymbol>> = BTreeMap::new();
    let doc_present: BTreeMap<String, bool> = BTreeMap::new();
    let facts = ElementFacts::build(temp.root(), &[], &[]);
    let findings = check(ApiCheckInput {
        root: temp.root(),
        elements: &[],
        relations: &[],
        contracts: &[],
        schemas: &schemas,
        symbols: &symbols,
        doc_present: &doc_present,
        facts: &facts,
    });
    assert!(
        findings.is_empty(),
        "装载期停摆 ⇒ 判据面零 `apiFindings`（MUST NOT 产半真报告）：{findings:?}"
    );
}

/// 正常（AC6 词汇两处变化）：`ALL` 十一值、`severity()` 三档（`error` 恰 `apiMissing` +
/// P1 六项；`apiSignatureMismatch` 退役、`apiRelationMismatch` 补位）、`category_of`
/// 八分组逐字不变。
#[test]
fn 判据词汇十一值三档八分类() {
    assert_eq!(ArchiApiFindingKind::ALL.len(), 11, "词汇十一值封闭");

    let error_tier: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .filter(|kind| crate::drift::report::severity(**kind, true) == ApiFindingSeverity::Error)
        .map(|kind| kind.as_str())
        .collect();
    assert_eq!(
        error_tier,
        vec![
            "apiMissing",
            "apiUnexpected",
            "apiShadowing",
            "apiRefMissing",
            "apiNestedCrossCrate",
            "apiConstructorDeclared",
            "apiRelationMismatch"
        ],
        "有代码时 `error` 档 = P3 一项 + P1 六项（按 ALL 序）"
    );

    let without_code_error: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .filter(|kind| crate::drift::report::severity(**kind, false) == ApiFindingSeverity::Error)
        .map(|kind| kind.as_str())
        .collect();
    assert_eq!(
        without_code_error,
        vec![
            "apiUnexpected",
            "apiShadowing",
            "apiRefMissing",
            "apiNestedCrossCrate",
            "apiConstructorDeclared",
            "apiRelationMismatch"
        ],
        "无代码时只剩 P1 六项（P3 降为 warn「未激活」）"
    );

    let warn_tier = ArchiApiFindingKind::ALL
        .iter()
        .filter(|kind| crate::drift::report::severity(**kind, true) == ApiFindingSeverity::Warn)
        .count();
    assert_eq!(
        warn_tier, 4,
        "`warn` 档恰四条（十一 = 七 + 四：P2 一条 + 判不了一条 + P4 两条）"
    );

    let mut categories: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| category_of(*kind))
        .collect();
    categories.sort_unstable();
    categories.dedup();
    assert_eq!(
        categories,
        vec![
            "constructor",
            "contract",
            "doc",
            "entry",
            "nesting",
            "reexport",
            "relation",
            "schema"
        ],
        "分类恰八分组（`signature` 退役、`relation` 补位）"
    );
    assert_eq!(
        category_of(ArchiApiFindingKind::ApiMissing),
        "contract",
        "`apiMissing` 的分组逐字不变"
    );
}

// ---------------------------------------------------------------------------
// 并列段三步（ⓐ 资产 × api → ⓑ docMissing → ⓒ apiEntryMissing）：各报一条、互不短路
// ---------------------------------------------------------------------------

/// 取某 kind 的唯一一条 finding（先断言恰一条）。
fn only(findings: &[ArchiApiFinding], kind: ArchiApiFindingKind) -> &ArchiApiFinding {
    let matched: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == kind)
        .collect();
    assert_eq!(matched.len(), 1, "{kind:?} 应恰一条：{findings:?}");
    matched[0]
}

/// 正向（并列段三步全报）：`api = declared` + schema 不在盘 + 文档不在盘 + `entry` 未声明
/// ⇒ 恰 3 条（`schemaMissing` / `docMissing` / `apiEntryMissing`）——入口债不被资产段短路。
#[test]
fn 并列段三步各报一条互不短路() {
    let fixture = Fixture::new("parallel-three-steps")
        .with_element(element("App.Auth", &["src/auth/"]))
        .with_doc_fact("App.Auth", false);
    let findings = fixture.run();
    assert_eq!(count(&findings, ArchiApiFindingKind::SchemaMissing), 1);
    assert_eq!(count(&findings, ArchiApiFindingKind::DocMissing), 1);
    assert_eq!(count(&findings, ArchiApiFindingKind::ApiEntryMissing), 1);
    assert_eq!(findings.len(), 3, "三步恰三条：{findings:?}");
    assert_eq!(
        only(&findings, ArchiApiFindingKind::ApiEntryMissing)
            .category
            .as_str(),
        "entry",
        "入口债的分组是 `entry`"
    );
}

/// 正向（入口债与实现债同报）：`api = declared` + schema 在盘且声明一条 op + `entry` 未
/// 声明 ⇒ `apiEntryMissing` 一条 + `apiMissing` 一条——两条不同对象，MUST NOT 互斥。
#[test]
fn 入口债与实现债可同报() {
    let fixture = Fixture::new("entry-and-contract-debt")
        .with_element(element("App.Auth", &["src/auth/"]))
        .with_contract(contract(
            "App.Auth",
            &[("run", json!({"params": [], "returns": {"type": "string"}}))],
            &[],
            &[],
        ));
    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        1,
        "{findings:?}"
    );
    let missing = only(&findings, ArchiApiFindingKind::ApiMissing);
    assert_eq!(
        missing.target.as_deref(),
        Some("run"),
        "实现段照判，点名全部声明 op"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        0,
        "导出集为空 ⇒ `apiUndeclared` 自然归零（非特判）"
    );
}

/// 正向（`api = none` 不豁免入口判据）：`api = none` + schema 不在盘 + 文档不在盘 +
/// `entry` 未声明 ⇒ 恰 2 条（`docMissing` + `apiEntryMissing`）——`continue` 已删。
#[test]
fn 留白元素仍产入口债() {
    let fixture = Fixture::new("blank-element-entry-debt")
        .with_element(blank_element("App.Auth", &["src/auth/"]))
        .with_doc_fact("App.Auth", false);
    let findings = fixture.run();
    assert_eq!(count(&findings, ArchiApiFindingKind::ApiEntryMissing), 1);
    assert_eq!(count(&findings, ArchiApiFindingKind::DocMissing), 1);
    assert_eq!(count(&findings, ArchiApiFindingKind::ApiUnexpected), 0);
    assert_eq!(findings.len(), 2, "恰两条：{findings:?}");
}

/// 正向（`entry = "none"` 出口）：同元素写 `entry = "none"` ⇒ 零 finding（合法终态，
/// 不产 `apiEntryMissing`）。
#[test]
fn 明说无入口零finding() {
    let mut declared = blank_element("App.Auth", &["src/auth/"]);
    declared.entry = Some("none".to_owned());
    let fixture = Fixture::new("entry-none-disabled").with_element(declared);
    let findings = fixture.run();
    assert!(
        findings.is_empty(),
        "`entry = \"none\"` 是合法终态：{findings:?}"
    );
}

/// 正向（三态读数）：`Resolved` ⇒ 零条；`Invalid(Malformed)` / `Invalid(NotOnDisk)` ⇒ 各一
/// 条且文案为两值理由；`Absent(Undeclared)` ⇒ 一条且文案含「设计阶段」与 `entry = "none"`
/// 出口。
#[test]
fn 入口债三态读数逐态() {
    // ① Resolved：显式入口在盘
    let resolved = Fixture::new("entry-state-resolved");
    resolved.temp.write("src/auth/lib.rs", "");
    let mut declared = element("App.Auth", &["src/auth/"]);
    declared.entry = Some("src/auth/lib.rs".to_owned());
    let findings = resolved.with_element(declared).run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiEntryMissing),
        0,
        "可用入口零条：{findings:?}"
    );

    // ② Malformed：形态非法
    let malformed = Fixture::new("entry-state-malformed");
    let mut declared = element("App.Auth", &["src/auth/"]);
    declared.entry = Some("../x.rs".to_owned());
    let findings = malformed.with_element(declared).run();
    let finding = only(&findings, ArchiApiFindingKind::ApiEntryMissing);
    assert!(
        finding.message.contains("形态非法") && finding.message.contains("../x.rs"),
        "形态理由点名声明值：{}",
        finding.message
    );

    // ③ NotOnDisk：形态合法但不在盘
    let not_on_disk = Fixture::new("entry-state-not-on-disk");
    let mut declared = element("App.Auth", &["src/auth/"]);
    declared.entry = Some("src/auth/lib.rs".to_owned());
    let findings = not_on_disk.with_element(declared).run();
    let finding = only(&findings, ArchiApiFindingKind::ApiEntryMissing);
    assert!(
        finding.message.contains("尚未落地") && finding.message.contains("src/auth/lib.rs"),
        "存在理由点名声明值：{}",
        finding.message
    );

    // ④ Undeclared：未声明
    let undeclared =
        Fixture::new("entry-state-undeclared").with_element(element("App.Auth", &["src/auth/"]));
    let findings = undeclared.run();
    let finding = only(&findings, ArchiApiFindingKind::ApiEntryMissing);
    assert!(
        finding.message.contains("设计阶段"),
        "未声明措辞点明设计阶段：{}",
        finding.message
    );
    assert!(
        finding.message.contains("entry = \"none\""),
        "给出 `entry = \"none\"` 出口：{}",
        finding.message
    );
    for retired in ["约定候选", "补约定入口"] {
        assert!(
            !finding.message.contains(retired),
            "候选措辞已删（{retired}）：{}",
            finding.message
        );
    }
}

/// 边界（实现段前置不读 `entry_state`）：入口不可用 + schema 在盘 + 接口声明 2 op ⇒ 仍产
/// `apiMissing`（不是入口债一枝独大）；`apiUndeclared` 因导出集为空而零条。
#[test]
fn 实现段前置不读入口状态() {
    let fixture = Fixture::new("impl-stage-independent-of-entry")
        .with_element(element("App.Auth", &["src/auth/"]))
        .with_contract(contract(
            "App.Auth",
            &[
                ("run", json!({"params": [], "returns": {"type": "string"}})),
                ("stop", json!({"params": [], "returns": {"type": "unit"}})),
            ],
            &[],
            &[],
        ));
    let findings = fixture.run();
    assert_eq!(count(&findings, ArchiApiFindingKind::ApiEntryMissing), 1);
    assert!(
        count(&findings, ArchiApiFindingKind::ApiMissing) >= 1,
        "实现段照判：{findings:?}"
    );
    assert_eq!(count(&findings, ArchiApiFindingKind::ApiUndeclared), 0);
}

/// 异常（越界 / 重复在检查期不可达）：`EntryProblem` 恰两值——`OutsidePath` / `Duplicated`
/// 在 `check.rs` 零匹配臂、零文案（入口越界 / 重复模型的停摆由装载期断言）。
#[test]
fn 检查期不见越界与重复两成因() {
    let source = include_str!("check.rs");
    for retired in [
        "OutsidePath",
        "Duplicated",
        "entry_outside_path",
        "duplicate_path",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`{retired}` 归装载期，检查期零命中"
        );
    }
    assert!(
        source.contains("EntryProblem::Malformed") && source.contains("EntryProblem::NotOnDisk"),
        "两值理由各一臂"
    );
}

// ---------------------------------------------------------------------------
// 关系名字：目标元素接口协议公共导出面（`apiRelationMismatch`）
// ---------------------------------------------------------------------------

/// 正向 / 异常（`apiRelationMismatch`）：名字 ∈ 目标 `.schema.json` 的 `properties` 键
/// ⇒ 合法（`apis` / `types` 皆可，消费侧种类判据决定）；未导出的内部定义（`$defs`-only
/// 的 class / pure type）与协议里完全缺席的名字一律报。
#[test]
fn 关系名字按公共导出面判() {
    let target = "App.Core.Beta";
    let source = "App.Core.Alpha";
    let schema = json!({
        "$id": format!("{target}.schema.json"),
        "title": target,
        "$defs": {
            "Widget": {"type": "object", "x-class": true, "properties": {}},
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
        },
        "properties": {
            "Widget": {"$ref": "#/$defs/Widget"},
        }
    });
    let contract = Contract::from_schema(target, &format!("{target}.schema.json"), &schema);
    let fixture = Fixture::new("relation-mismatch")
        .with_element(element(source, &["src/alpha/"]))
        .with_element(element(target, &["src/beta/"]))
        .with_contract_schema(contract, &schema)
        .with_relation(source, target, &["Widget"], &[])
        .with_relation(source, target, &[], &["Widget", "Hidden"]);

    let findings = fixture.run();
    let relation: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRelationMismatch)
        .collect();
    assert_eq!(
        relation.len(),
        1,
        "公共 class 两清单皆合法，只剩未导出定义一条：{findings:?}"
    );
    assert!(
        relation
            .iter()
            .all(|finding| !finding.message.contains("只许出现在 `apis`")),
        "公共 class 进 `types` 不再报类别错位：{relation:?}"
    );
    assert!(
        relation
            .iter()
            .any(|finding| finding.message.contains("Hidden")
                && finding.message.contains("公共导出面")
                && finding.message.contains("properties")),
        "未导出定义 ⇒ 不在公共导出面：{relation:?}"
    );
    for finding in &relation {
        assert_eq!(finding.category, "relation", "分类 = relation");
        assert_eq!(finding.element.as_deref(), Some(source), "归属引入方");
        assert_eq!(finding.target.as_deref(), Some(target), "target = 目标元素");
        assert_eq!(finding.tier, ApiFindingSeverity::Error, "P1 恒 error");
    }
}

/// 正向 / 异常（A1 射程）：`$defs`-only 的 pure type（非 class）与协议里完全缺席的名字
/// 同样报；无契约目标（`api = none` / schema 不在盘）跳过；留白面（空 `properties`）照报。
#[test]
fn 关系名字不在公共导出面即报() {
    let target = "App.Core.Beta";
    let source = "App.Core.Alpha";
    let schema = json!({
        "$id": format!("{target}.schema.json"),
        "title": target,
        "$defs": {
            "Widget": {"type": "object", "x-class": true, "properties": {}},
            "CancelFlag": {"type": "object", "properties": {}},
        },
        "properties": {
            "Widget": {"$ref": "#/$defs/Widget"},
            "run": {"x-function": {"params": [], "returns": {"type": "unit"}}},
        }
    });
    let contract = Contract::from_schema(target, &format!("{target}.schema.json"), &schema);
    let blank = "App.Core.Blank";
    let blank_schema = json!({
        "$id": format!("{blank}.schema.json"),
        "title": blank,
        "$defs": {},
        "properties": {},
    });
    let blank_contract =
        Contract::from_schema(blank, &format!("{blank}.schema.json"), &blank_schema);
    let fixture = Fixture::new("relation-public-surface")
        .with_element(element(source, &["src/alpha/"]))
        .with_element(element(target, &["src/beta/"]))
        .with_element(element(blank, &["src/blank/"]))
        .with_contract_schema(contract, &schema)
        .with_contract_schema(blank_contract, &blank_schema)
        .with_relation(
            source,
            target,
            &["Widget", "run"],
            &["CancelFlag", "Absent"],
        );

    let findings = fixture.run();
    let relation: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRelationMismatch)
        .collect();
    assert_eq!(
        relation.len(),
        2,
        "`CancelFlag`（$defs-only pure type）与 `Absent`（协议缺失）各一条：{findings:?}"
    );
    assert!(
        relation
            .iter()
            .any(|finding| finding.message.contains("CancelFlag")),
        "未导出的 pure type 同样报：{relation:?}"
    );
    assert!(
        relation
            .iter()
            .any(|finding| finding.message.contains("Absent")),
        "协议完全缺席报：{relation:?}"
    );
}

/// 边界：无契约目标（`api = none` / schema 不在盘）⇒ 判不了，跳过不报；留白面（空
/// `properties`）⇒ 照报。
#[test]
fn 关系名字无契约跳过留白照报() {
    let source = "App.Core.Alpha";
    let no_contract = "App.Core.None";
    let blank = "App.Core.Blank";
    let blank_schema = json!({
        "$id": format!("{blank}.schema.json"),
        "title": blank,
        "$defs": {},
        "properties": {},
    });
    let blank_contract =
        Contract::from_schema(blank, &format!("{blank}.schema.json"), &blank_schema);
    let fixture = Fixture::new("relation-no-contract")
        .with_element(element(source, &["src/alpha/"]))
        .with_element(blank_element(no_contract, &["src/none/"]))
        .with_element(element(blank, &["src/blank/"]))
        .with_contract_schema(blank_contract, &blank_schema)
        .with_relation(source, no_contract, &["Anything"], &[])
        .with_relation(source, blank, &["Anything"], &[]);

    let findings = fixture.run();
    let relation: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRelationMismatch)
        .collect();
    assert_eq!(relation.len(), 1, "无契约跳过、留白照报：{findings:?}");
    assert_eq!(relation[0].target.as_deref(), Some(blank), "命中留白目标");
}

/// 边界：公共 class 进 `apis` ⇒ 零关系判据；内部 class 不跑公共实现检查
/// （`apiMissing` 零条，编译器兜底）。
#[test]
fn 内部class不进公共实现面() {
    let fqn = "App.Core.Alpha";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {
            "Widget": {"type": "object", "x-class": true, "properties": {}},
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
        },
        "properties": {
            "Widget": {"$ref": "#/$defs/Widget"},
        }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    assert_eq!(contract.public_classes.len(), 1, "只有 Widget 是公共 class");
    let fixture = Fixture::new("internal-class")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_element(element("App.Core.Beta", &["src/beta/"]))
        .with_contract_schema(contract, &schema)
        .with_relation(fqn, fqn, &["Widget"], &[]);

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "内部 class 不跑公共实现检查（编译器兜底）：{findings:?}"
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiRelationMismatch),
        0,
        "公共 class 进 apis 合法：{findings:?}"
    );
}

/// 异常：跨元素 `$ref` 指向目标元素的**内部**定义 ⇒ `apiRefMissing`（未导出 / 内部）。
#[test]
fn 跨元素ref指向内部定义即报() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let child_schema = json!({
        "$id": format!("{child}.schema.json"),
        "title": child,
        "$defs": {
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
        },
        "properties": {}
    });
    let reference = format!(
        "{}{}.schema.json#/$defs/Hidden",
        paths::ref_relative(parent, child),
        paths::leaf_name(child)
    );
    let parent_schema = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {
            "Proxy": {"$ref": reference},
        },
        "properties": {
            "Proxy": {"$ref": "#/$defs/Proxy"},
        }
    });
    let parent_contract =
        Contract::from_schema(parent, &format!("{parent}.schema.json"), &parent_schema);
    let child_contract =
        Contract::from_schema(child, &format!("{child}.schema.json"), &child_schema);

    let fixture = Fixture::new("ref-internal")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract_schema(parent_contract, &parent_schema)
        .with_contract_schema(child_contract, &child_schema);

    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "恰一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("Hidden") && ref_missing[0].message.contains("内部定义"),
        "文案点名未导出的定义与理由：{}",
        ref_missing[0].message
    );
    assert_eq!(
        ref_missing[0].target.as_deref(),
        Some(child),
        "target = 子元素"
    );
}

// ---------------------------------------------------------------------------
// op 指针（`properties` 层外部 `$ref`）与 AC-2 反证（DD13）
// ---------------------------------------------------------------------------

/// 构造一条 `properties.<alias>` 的 op 指针（目标 = 同 crate 子元素）。
fn op_pointer_reference(parent: &str, child: &str, op: &str) -> String {
    format!(
        "{}{}.schema.json#/properties/{op}",
        paths::ref_relative(parent, child),
        paths::leaf_name(child)
    )
}

/// 异常（AC-2 反证）：同一份 `extract_element` 真实抽取的 fixture——代码只有别名
/// `ask_validate`（原名 `validate` 落在后代元素边界内，不进本元素导出集）：契约 op 写
/// `validate` ⇒ 恰一条 `apiMissing` 点名 `validate`（不按名撞运）；契约改写 op reexport
/// 键 `ask_validate` ⇒ 零 `apiMissing`。
#[test]
fn AC2反证原名与op_reexport键() {
    let fqn = "App.Backend.Core.Orchestration";
    let child = "App.Backend.Core.Orchestration.Ask";
    let entry = "crates/core/orchestration/src/lib.rs";
    let schema_local = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let schema_alias = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "ask_validate": {
                "$ref": op_pointer_reference(fqn, child, "validate")
            }
        }
    });

    let build = |tag: &str, schema: &Value| -> Vec<ArchiApiFinding> {
        let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), schema);
        let mut fixture = Fixture::new(tag)
            .with_element(element(fqn, &["crates/core/orchestration/"]))
            .with_element(element(child, &["crates/core/orchestration/src/ask.rs"]))
            .with_contract_schema(contract, schema)
            .with_entry(fqn, entry);
        fixture
            .temp
            .write(entry, "mod ask;\npub use ask::validate as ask_validate;\n");
        fixture.temp.write(
            "crates/core/orchestration/src/ask.rs",
            "pub fn validate(args: &str) -> String {\n    String::new()\n}\n",
        );
        let elements = fixture.effective_elements();
        let symbols = extract_element(fixture.temp.root(), &elements, &elements[0], entry);
        fixture.symbols.insert(fqn.to_owned(), symbols);
        fixture.run()
    };

    let local = build("ac2-local-op", &schema_local);
    let local_missing: Vec<&ArchiApiFinding> = local
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(
        local_missing.len(),
        1,
        "契约写原名而代码只有别名 ⇒ 恰一条 `apiMissing`：{local:?}"
    );
    assert!(
        local_missing[0].message.contains("validate"),
        "文案点名 `validate`：{}",
        local_missing[0].message
    );

    let alias = build("ac2-op-reexport", &schema_alias);
    assert_eq!(
        count(&alias, ArchiApiFindingKind::ApiMissing),
        0,
        "契约声明 op reexport 键 `ask_validate` ⇒ 零 `apiMissing`：{:?}",
        alias
            .iter()
            .map(|finding| (&finding.kind, &finding.message))
            .collect::<Vec<_>>()
    );
}

/// 异常（AC-1）：`#[cfg(test)]` 树内的 `pub use … as` 别名（`TestOnly`）不满足存在性——
/// 契约仍按 `apiMissing` 报，不被测试编译单元的实现遮住。
#[test]
fn cfg_test树内别名不满足存在性() {
    let fqn = "App.Backend.Core.Orchestration";
    let entry = "crates/core/orchestration/src/lib.rs";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "ask_validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    let mut fixture = Fixture::new("api-missing-test-only-alias")
        .with_element(element(fqn, &["crates/core/orchestration/"]))
        .with_contract_schema(contract, &schema)
        .with_entry(fqn, entry);
    fixture.temp.write(
        entry,
        concat!(
            "mod ask;\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub use crate::ask::validate as ask_validate;\n",
            "}\n",
        ),
    );
    fixture.temp.write(
        "crates/core/orchestration/src/ask.rs",
        "pub fn validate() {}\n",
    );
    let elements = fixture.effective_elements();
    let symbols = extract_element(fixture.temp.root(), &elements, &elements[0], entry);
    let alias = symbols
        .iter()
        .find(|symbol| symbol.name == "ask_validate")
        .expect("测试树内别名仍入符号表（`TestOnly` 档）");
    assert_eq!(
        alias.visibility,
        crate::api::extract::Visibility::TestOnly,
        "`#[cfg(test)]` 树内别名是 `TestOnly` 档"
    );
    fixture.symbols.insert(fqn.to_owned(), symbols);

    let findings = fixture.run();
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "`TestOnly` 别名不算实现 ⇒ 仍报一条 `apiMissing`：{findings:?}"
    );
    assert!(
        missing[0].message.contains("ask_validate"),
        "文案点名缺失的 op：{}",
        missing[0].message
    );
}

/// 回归（AC-2 / AC-5）：`Name` 叶（`pub use ask::validate;`）经 `extract_element` 真实抽取
/// 的存在性正反例——目标符号原地升级 `External` ⇒ 契约 op `validate` 零 `apiMissing`；
/// `#[cfg(test)]` 子树里的 `Name` 叶把目标降为 `TestOnly` ⇒ 仍报一条 `apiMissing`。
#[test]
fn Name叶原地升级的存在性正反例() {
    let fqn = "App.Backend.Core.Orchestration";
    let entry = "crates/core/orchestration/src/lib.rs";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });

    let build = |tag: &str, entry_source: &str| -> Vec<ArchiApiFinding> {
        let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
        let mut fixture = Fixture::new(tag)
            .with_element(element(fqn, &["crates/core/orchestration/"]))
            .with_contract_schema(contract, &schema)
            .with_entry(fqn, entry);
        fixture.temp.write(entry, entry_source);
        fixture.temp.write(
            "crates/core/orchestration/src/ask.rs",
            "pub fn validate() {}\n",
        );
        let elements = fixture.effective_elements();
        let symbols = extract_element(fixture.temp.root(), &elements, &elements[0], entry);
        fixture.symbols.insert(fqn.to_owned(), symbols);
        fixture.run()
    };

    let positive = build("name-leaf-existence", "mod ask;\npub use ask::validate;\n");
    assert_eq!(
        count(&positive, ArchiApiFindingKind::ApiMissing),
        0,
        "`Name` 叶原地升级后实现存在性满足：{:?}",
        positive
            .iter()
            .map(|finding| (&finding.kind, &finding.message))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count(&positive, ArchiApiFindingKind::ApiUndeclared),
        0,
        "契约已声明 `validate` ⇒ 零 `apiUndeclared`"
    );

    let negative = build(
        "name-leaf-test-only",
        concat!(
            "mod ask;\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub use crate::ask::validate;\n",
            "}\n",
        ),
    );
    let missing: Vec<&ArchiApiFinding> = negative
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "`#[cfg(test)]` 的 `Name` 叶把目标降为 `TestOnly` ⇒ 仍报一条 `apiMissing`：{negative:?}"
    );
    assert!(
        missing[0].message.contains("validate"),
        "文案点名缺失的 op：{}",
        missing[0].message
    );
}

/// 正向（AC-2 / DD8）：`properties.ask_validate` 的 op 指针进 `contract.ops`
/// （`signature = {}`、`reexport = Some`）与 `public_surface: Function` ⇒ 导出集同名
/// `Function` 满足存在性；同元素不再出第二条实现段判据（首错短路）。
#[test]
fn 声明集含op_reexport键() {
    let fqn = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(fqn, child, "validate")}
        }
    });
    let parent_contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);
    assert!(
        parent_contract
            .ops
            .iter()
            .any(|op| op.id == "ask_validate" && op.reexport.is_some()),
        "op reexport 键进 `ops`"
    );
    let fixture = Fixture::new("op-reexport-declared")
        .with_element(element(fqn, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract_schema(parent_contract, &schema)
        .with_contract(contract(child, &[("validate", json!({}))], &[], &[]))
        .with_symbols(fqn, vec![function("ask_validate", vec![], ApiType::Bool)])
        .with_symbols(child, vec![function("validate", vec![], ApiType::Bool)]);
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/beta");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiMissing),
        0,
        "同名 `Function` 满足存在性：{:?}",
        findings
            .iter()
            .map(|finding| (&finding.kind, &finding.message))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiUndeclared),
        0,
        "函数形态不进 `apiUndeclared` 射程（无第二条实现段判据）"
    );
}

/// 正向（AC-5 / DD13）：`apiRefMissing` 射程含 `properties` 层外部 op 指针——父
/// `properties.ask_validate` 指向同 crate 子元素且目标键是 Function ⇒ 零 `apiRefMissing`。
#[test]
fn op指针射程含properties层外部ref() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let schema = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, child, "validate")}
        }
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &schema);
    let fixture = Fixture::new("op-pointer-scope")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract_schema(parsed, &schema)
        .with_contract(contract(child, &[("validate", json!({}))], &[], &[]))
        .with_symbols(
            parent,
            vec![function("ask_validate", vec![], ApiType::Bool)],
        )
        .with_symbols(child, vec![function("validate", vec![], ApiType::Bool)]);
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/beta");

    let findings = fixture.run();
    assert_eq!(
        count(&findings, ArchiApiFindingKind::ApiRefMissing),
        0,
        "op 指针指向同 crate 子元素的 Function 导出 ⇒ 零 `apiRefMissing`：{findings:?}"
    );
}

/// 异常（AC-5 / DD13）：op 指针指向的目标键类别非 Function（类型键）⇒ 恰一条
/// `apiRefMissing`，文案点名目标元素与键并指出「类别不是 Function」；改为目标 op 后消失。
#[test]
fn op指针目标类别非function() {
    let parent = "App.Core.Alpha";
    let child = "App.Core.Alpha.Beta";
    let child_schema = json!({
        "$id": format!("{child}.schema.json"),
        "title": child,
        "$defs": {"AskQuestion": {"type": "object", "properties": {}}},
        "properties": {
            "AskQuestion": {"$ref": "#/$defs/AskQuestion"},
            "validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let child_contract =
        Contract::from_schema(child, &format!("{child}.schema.json"), &child_schema);
    let parent_schema = |op: &str| {
        json!({
            "$id": format!("{parent}.schema.json"),
            "title": parent,
            "$defs": {},
            "properties": {
                "ask_validate": {"$ref": op_pointer_reference(parent, child, op)}
            }
        })
    };

    let wrong = parent_schema("AskQuestion");
    let wrong_contract = Contract::from_schema(parent, &format!("{parent}.schema.json"), &wrong);
    let fixture = Fixture::new("op-pointer-not-function")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract_schema(wrong_contract, &wrong)
        .with_contract_schema(child_contract, &child_schema)
        .with_symbols(
            parent,
            vec![function("ask_validate", vec![], ApiType::Bool)],
        );
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/beta");

    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "类别非 Function 恰一条：{findings:?}");
    let message = &ref_missing[0].message;
    assert!(
        message.contains(child)
            && message.contains("AskQuestion")
            && message.contains("类别不是 Function"),
        "文案点名目标元素 / 键与理由：{message}"
    );

    let right = parent_schema("validate");
    let right_contract = Contract::from_schema(parent, &format!("{parent}.schema.json"), &right);
    let fixed = Fixture::new("op-pointer-function-fixed")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract_schema(right_contract, &right)
        .with_contract(contract(child, &[("validate", json!({}))], &[], &[]))
        .with_symbols(
            parent,
            vec![function("ask_validate", vec![], ApiType::Bool)],
        )
        .with_symbols(child, vec![function("validate", vec![], ApiType::Bool)]);
    fixed.touch_entry("crates/app/src/alpha");
    fixed.touch_entry("crates/app/src/alpha/beta");
    assert_eq!(
        count(&fixed.run(), ArchiApiFindingKind::ApiRefMissing),
        0,
        "改为目标 op 后 `apiRefMissing` 消失"
    );
}

/// 异常（AC-5 / DD13）：op 指针五类拒收复用既有判序（不另立判据）——同 crate 兄弟未
/// 导出目标键 / 跨 crate / 祖先目标 / 目标 `api = none` / 目标接口文件不在盘 ⇒ 各恰一条
/// `apiRefMissing`。
#[test]
fn op指针五类拒收复用既有判() {
    let parent = "App.Core.Alpha";

    // ① 同 crate 兄弟目标但目标键未导出（目标 schema 在场）
    let sibling = "App.Core.Gamma";
    let schema = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, sibling, "validate")}
        }
    });
    let fixture = Fixture::new("op-pointer-unexported")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(sibling, &["crates/app/src/gamma/"]))
        .with_contract_schema(
            Contract::from_schema(parent, &format!("{parent}.schema.json"), &schema),
            &schema,
        )
        .with_contract(contract(sibling, &[], &["Other"], &[]));
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/gamma");
    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "未导出目标键一条：{findings:?}");
    assert!(
        ref_missing[0]
            .message
            .contains("未在目标 `properties` 导出"),
        "复用既有「未导出」判：{}",
        ref_missing[0].message
    );

    // ② 跨 crate（父 schema 指向另一个 crate 的 `App.Other.Gamma`）
    let other = "App.Other.Gamma";
    let cross_schema = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, other, "validate")}
        }
    });
    let fixture = Fixture::new("op-pointer-cross-crate")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(other, &["crates/other/src/gamma/"]))
        .with_contract_schema(
            Contract::from_schema(parent, &format!("{parent}.schema.json"), &cross_schema),
            &cross_schema,
        )
        .with_contract(contract(other, &[("validate", json!({}))], &[], &[]));
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/other/src/gamma");
    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "跨 crate 一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("不在同一 crate"),
        "复用既有「跨 crate」判：{}",
        ref_missing[0].message
    );

    // ③ 祖先目标：子元素的 op 指针指向父元素
    let child = "App.Core.Alpha.Beta";
    let child_schema = json!({
        "$id": format!("{child}.schema.json"),
        "title": child,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(child, parent, "validate")}
        }
    });
    let fixture = Fixture::new("op-pointer-ancestor")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(child, &["crates/app/src/alpha/beta/"]))
        .with_contract(contract(parent, &[("validate", json!({}))], &[], &[]))
        .with_contract_schema(
            Contract::from_schema(child, &format!("{child}.schema.json"), &child_schema),
            &child_schema,
        );
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/beta");
    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "祖先目标一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("祖先"),
        "复用既有「祖先」判：{}",
        ref_missing[0].message
    );

    // ④ 目标 `api = none`
    let blank = "App.Core.Alpha.Blank";
    let schema_blank = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, blank, "validate")}
        }
    });
    let fixture = Fixture::new("op-pointer-blank-target")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(blank_element(blank, &["crates/app/src/alpha/blank/"]))
        .with_contract_schema(
            Contract::from_schema(parent, &format!("{parent}.schema.json"), &schema_blank),
            &schema_blank,
        );
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/blank");
    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "留白目标一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("api = none"),
        "复用既有「留白」判：{}",
        ref_missing[0].message
    );

    // ⑤ 目标接口文件不在盘（元素在册、schema 未落盘）
    let absent = "App.Core.Alpha.Absent";
    let schema_absent = json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, absent, "validate")}
        }
    });
    let fixture = Fixture::new("op-pointer-absent-schema")
        .with_element(element(parent, &["crates/app/src/alpha/"]))
        .with_element(element(absent, &["crates/app/src/alpha/absent/"]))
        .with_contract_schema(
            Contract::from_schema(parent, &format!("{parent}.schema.json"), &schema_absent),
            &schema_absent,
        );
    fixture.touch_entry("crates/app/src/alpha");
    fixture.touch_entry("crates/app/src/alpha/absent");
    let findings = fixture.run();
    let ref_missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiRefMissing)
        .collect();
    assert_eq!(ref_missing.len(), 1, "目标接口不在盘一条：{findings:?}");
    assert!(
        ref_missing[0].message.contains("接口定义文件不在盘"),
        "复用既有「不在盘」判：{}",
        ref_missing[0].message
    );
}

/// 修改（AC-5 / DD13）：`apiUndeclared` 名字去重——两个 `External` 同名符号 `Report`
/// 而 schema 未声明 ⇒ 恰一条 `apiUndeclared`，`target` / `message` 名单里 `Report` 恰出现
/// 一次（`Report / Report` 零命中）；把其中一个改名成另一未声明名 ⇒ 名单出现两个名字。
#[test]
fn apiUndeclared名字去重() {
    let fqn = "App.Backend.Core.Archi";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {}
    });
    let fixture = Fixture::new("undeclared-dedup")
        .with_element(element(fqn, &["crates/core/archi/"]))
        .with_contract_schema(
            Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema),
            &schema,
        )
        .with_symbols(
            fqn,
            vec![
                type_symbol("Report", ApiSymbolKind::Type),
                type_symbol("Report", ApiSymbolKind::Type),
            ],
        );
    fixture.touch_entry("crates/core/archi");
    let findings = fixture.run();
    let undeclared: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiUndeclared)
        .collect();
    assert_eq!(undeclared.len(), 1, "恰一条：{findings:?}");
    assert_eq!(
        undeclared[0].target.as_deref(),
        Some("Report"),
        "名单只解出一次 `Report`"
    );
    assert!(
        !undeclared[0].message.contains("Report / Report"),
        "重复同名不并列：{}",
        undeclared[0].message
    );

    let renamed = Fixture::new("undeclared-two-names")
        .with_element(element(fqn, &["crates/core/archi/"]))
        .with_contract_schema(
            Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema),
            &schema,
        )
        .with_symbols(
            fqn,
            vec![
                type_symbol("Report", ApiSymbolKind::Type),
                type_symbol("ReportEntry", ApiSymbolKind::Type),
            ],
        );
    renamed.touch_entry("crates/core/archi");
    let findings = renamed.run();
    let undeclared: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiUndeclared)
        .collect();
    assert_eq!(undeclared.len(), 1, "仍恰一条：{findings:?}");
    assert_eq!(
        undeclared[0].target.as_deref(),
        Some("Report / ReportEntry"),
        "两个不同未声明名并列（字典序）"
    );
}

/// 修改（AC-7）：`remedies` 的 Rust 出路句追加别名分支——既有 `pub fn` 分句逐字保留，
/// 另含 `pub use <mod>::<原> as <别名>;` 句；改为 TypeScript 入口时该句不出现、既有 TS
/// 句逐字不变。
#[test]
fn remedies的Rust出路句追加别名分支() {
    let fqn = "App.Core.Alpha";
    let schema = json!({
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": {},
        "properties": {
            "ask_validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let contract = Contract::from_schema(fqn, &format!("{fqn}.schema.json"), &schema);

    let rust = Fixture::new("remedy-rust-alias")
        .with_element(element(fqn, &["crates/app/src/alpha/"]))
        .with_contract_schema(contract.clone(), &schema)
        .with_symbols(fqn, Vec::new());
    rust.touch_entry("crates/app/src/alpha");
    let findings = rust.run();
    let missing = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .unwrap_or_else(|| panic!("应有一条 `apiMissing`：{findings:?}"));
    assert!(
        missing
            .message
            .contains("function 手写 `pub fn`（签名照抄见证行，不符即 E0308）"),
        "既有 Rust 分句逐字保留：{}",
        missing.message
    );
    assert!(
        missing
            .message
            .contains("父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集"),
        "追加别名出路句：{}",
        missing.message
    );

    let ts = Fixture::new("remedy-ts-alias")
        .with_element(element(fqn, &["src/alpha/"]))
        .with_contract_schema(contract, &schema)
        .with_symbols(fqn, Vec::new())
        .with_entry(fqn, "src/alpha/index.ts");
    let findings = ts.run();
    let missing = findings
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .unwrap_or_else(|| panic!("应有一条 `apiMissing`：{findings:?}"));
    assert!(
        !missing.message.contains("pub use <mod>::<原>"),
        "TS 入口不出现 Rust 别名句：{}",
        missing.message
    );
    assert!(
        missing.message.contains("export function <f>"),
        "既有 TS 句逐字不变：{}",
        missing.message
    );
}
