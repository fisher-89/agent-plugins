//! `api`（装配层）的单元测试：入口三态（未声明 / `"none"` / 有值）与接口面判据、
//! `load_contracts` 全链（schema 校验 → `Contract` 投影 → 三表装配）、`render_all` 两类
//! 生成物 / 幂等 / `categories` 形状分布、`check` 的三步并列段与稳定排序、`bootstrap` 的
//! 双草稿形态与零写盘、`api_ref` 的三路径独立投影、`ApiError` 三值文案。
//!
//! 零 mock：自建 `TempDir` RAII + `AtomicU64`（本 crate 无 dev-dependency）、真实
//! `foundation::layout` 派生、真实校验 / 投影 / 装配 / 判据 / 渲染 / 取数组合——编排语义即被测
//! 对象，替身会引入第二事实源。
//!
//! IO 错误面以「非法 UTF-8 字节的接口文件」注入，不改权限；「接口未写」（schema 不在盘）
//! 不进任何清单（判据面零对象）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;
use serde_json::Value;

use crate::api::contract::Contract;
use crate::api::extract;
use crate::api::paths;
use crate::drift::fact::ElementFacts;
use crate::drift::report::{ArchiApiFinding, ArchiApiFindingKind};
use crate::dto::{ApiStatus, ArchiElement, ElementKind, NodeMark};

use super::{
    api_ref, bootstrap, check, findings, load_contracts, meta, render_all, ApiCheckInput, ApiError,
    ApiSnapshot,
};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

/// 空元素事实（无代码 / 无 unresolved）：判据面的事实入参，测试侧显式给。
fn no_code_facts() -> ElementFacts {
    ElementFacts::default()
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-mod-test-{}-{}-{}",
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
        self.write_absolute(&self.0.join(relative), content);
    }

    /// 落一个绝对路径文件（应生成物 / 越根形态语料用；自动建父目录）。
    fn write_absolute(&self, path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(path, content).expect("写文件失败");
    }

    /// 落模型（`.dev-team/architecture/graph/model/01-test.toml`）。
    ///
    /// `content` 只写叶元素；祖先链由 [`declare_ancestors`] 自动补齐——`elements_of`
    /// 经 `dto::graph_view` 取数，模型缺祖先即 `orphanHierarchy` 结构错（fail-closed），
    /// 而本文件的历史夹具清一色只声明叶元素。
    fn write_model(&self, content: &str) {
        self.write(
            ".dev-team/architecture/graph/model/01-test.toml",
            &declare_ancestors(content),
        );
    }

    /// 落契约（`<archi_models_dir>/<分层目录…>/<叶段>.md`）。
    fn write_contract(&self, fqn: &str, content: &str) {
        let path = paths::contract_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建契约目录失败");
        }
        fs::write(&path, content).expect("写契约失败");
    }

    /// 落接口定义（`<archi_models_dir>/<分层目录…>/<叶段>.schema.json`）。
    fn write_schema(&self, fqn: &str, content: &str) {
        let path = paths::schema_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建接口目录");
        }
        fs::write(&path, content).expect("写接口定义失败");
    }

    /// 落**两资产**（接口 + 文档）：文档只为「在盘」这一独立事实（`docMissing` 的反面），
    /// 接口取试点形态的手写 schema 文本。
    ///
    /// 渲染 / 判据用例的输入面是接口定义，同时需要「文档在盘」这一独立事实，故两资产成对
    /// 落盘；两者互不派生（读面只认 schema，文档正文零回落）。
    fn write_pair(&self, fqn: &str) {
        self.write_contract(fqn, &doc_of(fqn));
        self.write_schema(fqn, &pilot_schema(fqn));
    }

    /// 落两资产，接口面换成给定 schema 文本（文档仍取 [`doc_of`]）。
    fn write_pair_schema(&self, fqn: &str, schema: &str) {
        self.write_contract(fqn, &doc_of(fqn));
        self.write_schema(fqn, schema);
    }

    /// 全量字节快照（零写盘对拍）。
    fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            let Ok(read) = fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                    continue;
                }
                let relative = path
                    .strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((relative, fs::read(&path).expect("读文件失败")));
            }
        }
        let mut entries = Vec::new();
        walk(&self.0, &self.0, &mut entries);
        entries.sort();
        entries
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 给模型源文补齐祖先元素声明（缺者按 `package` / `domain` 补，已有者不重声明）。
///
/// 契约面的元素表经 `dto::graph_view` 取数（单点供给），而模型纪律要求「子元素已声明 ⇒
/// 祖先须显式声明」——缺祖先即 `orphanHierarchy` 结构诊断，契约面随即 fail-closed。历史
/// 夹具清一色只写叶元素，故统一在落盘前补齐祖先链，而不是让被测函数对坏模型宽容（那会
/// 让「坏模型 ⇒ 不生成」这条判据永远测不到）。兄弟 / 后代测试模块经
/// `crate::api::mod_test::declare_ancestors` 共用同一装置。
pub(crate) fn declare_ancestors(model: &str) -> String {
    use std::collections::BTreeSet;

    let mut declared: BTreeSet<String> = BTreeSet::new();
    for line in model.lines() {
        if let Some(rest) = line.trim().strip_prefix("[element.\"") {
            if let Some(fqn) = rest.strip_suffix("\"]") {
                declared.insert(fqn.to_owned());
            }
        }
    }
    let mut missing: BTreeSet<String> = BTreeSet::new();
    for fqn in &declared {
        let segments: Vec<&str> = fqn.split('.').collect();
        for depth in 1..segments.len() {
            let ancestor = segments[..depth].join(".");
            if !declared.contains(&ancestor) {
                missing.insert(ancestor);
            }
        }
    }
    let mut output = model.to_owned();
    // 浅层在前（`App` → `App.Backend` → …），声明序与仓库模型一致。
    let mut ordered: Vec<String> = missing.into_iter().collect();
    ordered.sort_by_key(|fqn| (fqn.matches('.').count(), fqn.clone()));
    for fqn in ordered {
        // 祖先一律补成纯分组容器：`composite` 的空 `path` 是标准形态（不产 `noPath`）。
        let kind = "composite";
        output = format!("{output}\n[element.\"{fqn}\"]\nkind = \"{kind}\"\npath = []\n");
    }
    output
}

// ---------------------------------------------------------------------------
// 手写接口定义夹具（兄弟 / 后代测试模块共用）
// ---------------------------------------------------------------------------

/// 接口定义文本构造器：`$defs` / `properties` 两表**片段直传**（`{` `}` 由本函数补），
/// 身份三键（`$schema` / `$id` / `title`）按 FQN 补齐——九闸用例只替换一表，其余闸保持绿
/// （各反例因此**单点**归因）。
pub(crate) fn schema_text(fqn: &str, defs: impl AsRef<str>, properties: impl AsRef<str>) -> String {
    let (defs, properties) = (defs.as_ref(), properties.as_ref());
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": Value::Object(fragment(defs)),
        "properties": Value::Object(fragment(properties)),
    })
    .to_string()
}

/// 两表片段 → JSON 对象（空片段即空对象；片段带外层大括号时按整对象解析）。
fn fragment(text: &str) -> serde_json::Map<String, Value> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return serde_json::Map::new();
    }
    let parsed = serde_json::from_str::<Value>(&format!("{{{trimmed}}}"))
        .or_else(|_| serde_json::from_str::<Value>(trimmed))
        .expect("夹具 schema 片段必须是合法 JSON");
    parsed
        .as_object()
        .cloned()
        .expect("夹具 schema 片段必须是对象")
}

/// 同 [`schema_text`]，另为 `$defs` 每条在 `properties` 侧补 `#/$defs/<名>` 镜像 `$ref`
/// （写闸 ⑥ 的合法形态）——两资产夹具与渲染 / 判据用例的输入面。
pub(crate) fn mirrored_schema_text(
    fqn: &str,
    defs: impl AsRef<str>,
    properties: impl AsRef<str>,
) -> String {
    let (defs, properties) = (defs.as_ref(), properties.as_ref());
    let defs_value = fragment(defs);
    let mut properties_value = fragment(properties);
    for name in defs_value.keys() {
        properties_value
            .entry(name.clone())
            .or_insert_with(|| serde_json::json!({ "$ref": format!("#/$defs/{name}") }));
    }
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{fqn}.schema.json"),
        "title": fqn,
        "$defs": Value::Object(defs_value),
        "properties": Value::Object(properties_value),
    })
    .to_string()
}

/// 生成物正文：跳过头部注释块（生成标识 + 使用说明）与分隔空行。
///
/// 头注释块恒以 `//` 行起手、以首个空行收尾，故 `split_once("\n\n")` 的第一处即头/身
/// 边界；对正文的负向断言 MUST 用它，避免把使用说明里的 `pub use` / `from '` 一类示例
/// 词误判成产物。
pub(crate) fn generated_body(text: &str) -> &str {
    text.split_once("\n\n").map_or("", |(_, body)| body)
}

/// 零 op / 零类型的空接口定义（`api = none` 留白元素的合法形态）。
pub(crate) fn empty_schema(fqn: &str) -> String {
    mirrored_schema_text(fqn, "", "")
}

/// 单 op 接口定义（`x-function` 原文直传，零 `$defs`）。
pub(crate) fn op_schema(fqn: &str, op: impl AsRef<str>, signature: impl AsRef<str>) -> String {
    let (op, signature) = (op.as_ref(), signature.as_ref());
    mirrored_schema_text(
        fqn,
        "",
        format!("\"{op}\": {{ \"x-function\": {signature} }}"),
    )
}

/// 跨元素透传 alias 的 `$defs` 片段：`$ref` 前缀经 [`paths::ref_relative`] 单点求出、
/// 文件名取目标叶段（夹具 MUST NOT 手算 `../` 层数或写全 FQN 文件名）。
pub(crate) fn reexport_def(fqn: &str, name: impl AsRef<str>, target: impl AsRef<str>) -> String {
    let (name, target) = (name.as_ref(), target.as_ref());
    format!(
        "\"{name}\": {{ \"$ref\": \"{}{}.schema.json#/$defs/{name}\" }}",
        paths::ref_relative(fqn, target),
        paths::leaf_name(target)
    )
}

/// 解析 + 投影（失败即断言失败）：手写接口定义文本 → `(Contract, schema 值)`。
pub(crate) fn prepare(schema: &str, fqn: &str, file: &str) -> (Contract, Value) {
    let value: Value = serde_json::from_str(schema).expect("夹具接口定义必须是合法 JSON");
    let contract = Contract::from_schema(fqn, file, &value);
    (contract, value)
}

/// `Contract` → 供判据面取数的 schema（`$defs` / `properties` 两表重建：`apiMissing` /
/// `apiUndeclared` / `apiRefMissing` / `apiShadowing` 的读取面）。
pub(crate) fn schema_of(contract: &Contract) -> Value {
    let mut defs = serde_json::Map::new();
    for (name, definition) in &contract.types {
        defs.insert(name.clone(), definition.clone());
    }
    for (name, target) in &contract.reexports {
        let target = target.as_str().unwrap_or_default();
        defs.insert(
            name.clone(),
            serde_json::json!({
                "$ref": format!(
                    "{}{}.schema.json#/$defs/{name}",
                    paths::ref_relative(&contract.fqn, target),
                    paths::leaf_name(target)
                )
            }),
        );
    }
    let mut properties = serde_json::Map::new();
    for op in &contract.ops {
        properties.insert(
            op.id.clone(),
            serde_json::json!({ "x-function": op.signature }),
        );
    }
    for name in defs.keys() {
        properties
            .entry(name.clone())
            .or_insert_with(|| serde_json::json!({ "$ref": format!("#/$defs/{name}") }));
    }
    serde_json::json!({
        "$id": format!("{}.schema.json", contract.fqn),
        "title": contract.fqn,
        "$defs": defs,
        "properties": properties,
    })
}

/// 元素构造器（`path` 原文直传）。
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

/// 带**声明入口**的元素（入口三态由 `entry` 值表达：`"none"` = 明说无入口，其余走形态与
/// 在盘判据；`path` 原文直传）。
fn with_entry(fqn: &str, paths: &[&str], entry: &str) -> ArchiElement {
    let mut built = element(fqn, paths);
    built.entry = Some(entry.to_owned());
    built
}

/// 派生 `<叶段>.md`（理由面）：只为「文档在盘」这一独立事实，零 fence（历史 `api-*`
/// 形态已退场——读面不读文档正文）。
pub(crate) fn doc_of(fqn: &str) -> String {
    format!("# {fqn}\n\n## 职能\n\n门禁执行体。\n")
}

/// 历史形态文档（含 `api-op` fence）：只用于「零 md 回落」用例证明读面不解析正文。
fn legacy_doc_with_fences(fqn: &str) -> String {
    op_schema(fqn, "file_stem", "{}")
}

/// 试点形态接口定义（H1 = 文件名主干 = FQN，1 op `file_stem`，1 类型
/// `LocalArchiCheck`）：可直接过 `validate_schema` 的九道闸。
fn pilot_schema(fqn: &str) -> String {
    format!(
        r##"{{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "{fqn}.schema.json",
  "title": "{fqn}",
  "$defs": {{ "LocalArchiCheck": {{ "type": "object", "properties": {{}} }} }},
  "properties": {{
    "file_stem": {{
      "x-function": {{
        "description": "",
        "owner": "LocalArchiCheck",
        "params": [{{ "name": "timestamp", "schema": {{ "type": "string" }} }}],
        "returns": {{ "type": "string" }}
      }}
    }},
    "LocalArchiCheck": {{ "$ref": "#/$defs/LocalArchiCheck" }}
  }}
}}
"##
    )
}

/// 空快照（`render_all` 的空输入）。
fn empty_snapshot() -> ApiSnapshot {
    ApiSnapshot {
        contracts: Vec::new(),
        schemas: BTreeMap::new(),
        symbols: BTreeMap::new(),
        doc_present: BTreeMap::new(),
    }
}

// ---------------------------------------------------------------------------
// load_contracts：全链 / 缺 md / 跳过 / 路径空 / 异常面
// ---------------------------------------------------------------------------

/// 正向（AC-1 + AC-9）：单元素 `path` 非空 + 同目录 `<叶段>.schema.json`（1 op + 1 类型、
/// 零文档）→ `Ok`；签名即 `x-function` 解包值、`file` 覆写为 repo 相对 schema 路径、三表
/// 与文档事实各就位。
#[test]
fn load_contracts全链() {
    let temp = TempDir::new("load-chain");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_schema(fqn, &pilot_schema(fqn));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("全链应成功");

    assert_eq!(snapshot.contracts.len(), 1, "一份契约");
    assert_eq!(snapshot.contracts[0].fqn, fqn);
    assert_eq!(snapshot.contracts[0].ops.len(), 1, "一个 op");
    assert_eq!(snapshot.contracts[0].ops[0].id, "file_stem");
    assert_eq!(
        snapshot.contracts[0].ops[0].line, 0,
        "schema 无行号 ⇒ line 恒 0"
    );
    let mut expected = snapshot.schemas[fqn]["properties"]["file_stem"]["x-function"].clone();
    expected
        .as_object_mut()
        .expect("x-function 是对象")
        .remove("description");
    assert_eq!(
        snapshot.contracts[0].ops[0].signature, expected,
        "签名即 `x-function` 解包值（`description` 丢弃）"
    );
    assert_eq!(
        snapshot.contracts[0].file,
        ".dev-team/architecture/models/App/Backend/Infra/ArchiRuntime.schema.json",
        "`file` 覆写为 repo 相对 schema 路径（分层目录 + 叶段文件名）"
    );
    assert_eq!(snapshot.contracts[0].types.len(), 1, "一个自有类型");
    assert!(snapshot.schemas.contains_key(fqn), "schema 装配在案");
    assert!(snapshot.symbols.contains_key(fqn), "符号集 key = FQN");
    assert!(
        !snapshot.symbols[fqn].is_empty(),
        "取数器从入口抽到符号：{:?}",
        snapshot.symbols[fqn]
    );
    assert_eq!(
        snapshot.doc_present.get(fqn),
        Some(&false),
        "文档事实与装载同批产出（零文档 ⇒ false）"
    );
}

/// 异常（AC-1 / Q4）：**零 md 回落**——只有派生 `<叶段>.md`（含历史 `api-op` fence）而 schema
/// 缺席 ⇒ 该元素零装载且 `schemas` 无该键；两者都不在 ⇒ 同样零条目。
#[test]
fn load_contracts缺md零装载() {
    let temp = TempDir::new("load-missing-md");
    let fqn = "App.Backend.Core.Agent";
    // 历史形态文档（fence 完整）：读面只认 schema，故零装载
    temp.write_contract(fqn, &doc_of(fqn));
    temp.write_contract(
        "App.Frontend.Shell",
        &legacy_doc_with_fences("App.Frontend.Shell"),
    );
    let elements = [
        element(fqn, &["crates/core/agent/"]),
        element("App.Frontend.Shell", &["src/shell/"]),
        element("App.Frontend.Empty", &["src/empty/"]),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("接口未写不报错");
    assert!(snapshot.contracts.is_empty(), "零契约（零 md 回落）");
    assert!(snapshot.schemas.is_empty(), "零 schema");
    assert!(snapshot.symbols.is_empty(), "接口未写的元素不进取数面");
    assert_eq!(
        snapshot.doc_present.get(fqn),
        Some(&true),
        "文档事实照实报（与接口装载分立）"
    );
}

/// 边界（D36）：缺少 md 的元素**不记任何清单**——`ApiSnapshot` / `ApiCheckInput` 上没有
/// 「缺契约清单」字段（缺口由判据 ② 从模型意图与 `contracts` 的差集直接判），故源码面
/// MUST 双零残留（字段面 `absent:` + 读取面 `.absent`）。`Absent` 词面只允许出现在
/// `ApiFormStatus::Absent` 的 `as_str` 与 doc 里。
#[test]
fn 快照无缺契约清单字段() {
    let source = include_str!("mod.rs");
    assert!(
        !source.contains("absent:"),
        "`api/mod.rs` 内零 `absent:` 字段声明（D36：死数据已删）"
    );
    assert!(
        !source.contains(".absent"),
        "`api/mod.rs` 内零 `.absent` 读取面（第二事实源已删）"
    );

    // 两个类型的字段面穷尽可数（快照三分量 / 判据入参六字段）
    let snapshot = source
        .split_once("pub struct ApiSnapshot {")
        .expect("ApiSnapshot 定义在案")
        .1
        .split_once("\n}")
        .expect("结构体收口")
        .0;
    let fields = snapshot.matches("    pub ").count();
    assert_eq!(
        fields, 4,
        "ApiSnapshot 四分量（`doc_facts` 进场，仍无缺契约清单）"
    );

    let input = source
        .split_once("pub struct ApiCheckInput<'a> {")
        .expect("ApiCheckInput 定义在案")
        .1
        .split_once("\n}")
        .expect("结构体收口")
        .0;
    let input_fields = input.matches("    pub ").count();
    assert_eq!(
        input_fields, 8,
        "ApiCheckInput 八字段（`relations` 进场，仍无 `absent`）"
    );
}

/// 边界（D16 ⑤）：`api = none` 元素即便 `<叶段>.schema.json` 在盘也不装载（越界事实由
/// `apiUnexpected` 判据报，装载器不替它建契约）。
#[test]
fn load_contracts跳过api_none() {
    let temp = TempDir::new("load-none");
    let mut skipped = element("App.Backend.Core.Agent", &["crates/core/agent/"]);
    skipped.api = ApiStatus::None;

    let snapshot =
        load_contracts(temp.root(), std::slice::from_ref(&skipped)).expect("api=none 零噪声");
    assert!(snapshot.contracts.is_empty());
    assert!(snapshot.schemas.is_empty(), "api=none 不装配 schema");

    // schema 存在时本函数仍跳过（坏接口也不报错——判据面自会点出 apiUnexpected）
    temp.write_schema("App.Backend.Core.Agent", "{ 不是 JSON }");
    let snapshot = load_contracts(temp.root(), &[skipped]).expect("api=none 不读接口文件");
    assert!(snapshot.contracts.is_empty(), "api=none 不装载契约");
    assert!(snapshot.schemas.is_empty(), "api=none 不装配 schema");
}

/// 边界：容器元素（`path = []`）零参与；`elements = []` → `Ok` 空快照。
#[test]
fn load_contracts路径空元素零参与() {
    let temp = TempDir::new("load-empty-path");
    let container = element("App.Backend", &[]);
    let snapshot = load_contracts(temp.root(), &[container]).expect("容器元素零参与");
    assert!(snapshot.contracts.is_empty());

    let snapshot = load_contracts(temp.root(), &[]).expect("空元素表应成功");
    assert!(snapshot.contracts.is_empty());
    assert!(snapshot.schemas.is_empty() && snapshot.symbols.is_empty());
}

/// 异常（AC-1 / AC-5）：坏接口文件三形态（JSON 语法错归 `ApiError::Syntax`／`$id` 与
/// 文件名不符 / op 名与类型名撞名归 `ApiError::Contract`），文案含文件名与期望值；
/// **MUST NOT** 返回半真快照——`findings` 与 `artifact_check` 同源返回 `Err`。
#[test]
fn load_contracts坏契约即报错() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let cases: [(&str, String, &str, bool); 3] = [
        (
            "JSON 语法错",
            format!(
                "{{\n  \"$id\": \"{fqn}.schema.json\"\n  \"title\": \"{fqn}\",\n  \"$defs\": \
                 {{}},\n  \"properties\": {{}}\n}}\n"
            ),
            "不是合法 JSON",
            true,
        ),
        (
            "`$id` 与文件名不符",
            format!(
                "{{\"$schema\": \"https://json-schema.org/draft/2020-12/schema\", \"$id\":                  \"App.Backend.Infra.Other.schema.json\", \"title\": \"{fqn}\", \"$defs\":                  {{}}, \"properties\": {{}}}}
"
            ),
            "App.Backend.Infra.Other.schema.json",
            false,
        ),
        (
            "op 键与 `$defs` 键撞名",
            schema_text(
                fqn,
                "\"run\": { \"type\": \"object\", \"properties\": {} }",
                "\"run\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } }",
            ),
            "两个键空间必须互斥",
            false,
        ),
    ];

    for (label, source, expected, syntax) in cases {
        let temp = TempDir::new("load-broken");
        temp.write_schema(fqn, &source);
        let element = element(fqn, &["crates/infra/archi/"]);
        let error = match load_contracts(temp.root(), std::slice::from_ref(&element)) {
            Ok(snapshot) => panic!("坏接口（{label}）MUST NOT 返回 Ok：{snapshot:?}"),
            Err(error) => error,
        };
        let message = match &error {
            ApiError::Syntax(message) if syntax => message,
            ApiError::Contract(message) if !syntax => message,
            other => panic!(
                "{label} 期望 ApiError::{}，实际：{other:?}",
                if syntax { "Syntax" } else { "Contract" }
            ),
        };
        assert!(
            message.contains(&paths::schema_rel(fqn).expect("合法 FQN")),
            "{label} 的文案含文件名：{message}"
        );
        assert!(
            message.contains(expected),
            "{label} 的文案点名期望值 `{expected}`：{message}"
        );

        // 无半真报告：判据装配与生成预览同源停摆
        assert!(
            findings(
                temp.root(),
                std::slice::from_ref(&element),
                &[],
                &ElementFacts::default()
            )
            .is_err(),
            "{label}：`findings` MUST 同源停摆"
        );
        // 停摆面补齐：模型换成可读形态后 `artifact_check` 同样停摆
        temp.write_model(&format!(
            "[element.\"{fqn}\"]
kind = \"module\"
path = [\"crates/infra/archi/\"]
"
        ));
        assert!(
            super::artifact_check(temp.root()).is_err(),
            "{label}：`artifact_check` MUST 同源停摆"
        );
    }
}

/// 异常（AC-1 / D45）：名字闸违例（**七族**任一族非 ASCII 标识符）在 `validate_schema`
/// 期即中止——`load_contracts` 是本仓装载期唯一中止点，五形态各
/// `Err(ApiError::Contract(..))` 并点名各自族别，文案含接口文件名；**MUST NOT** 返回部分
/// 快照。
#[test]
fn load_contracts闸一违例即中止() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let mirror = "\"LocalArchiCheck\": { \"$ref\": \"#/$defs/LocalArchiCheck\" }";
    let cases: [(&str, &str, String); 5] = [
        (
            "op id 族",
            "op id",
            schema_text(
                fqn,
                "",
                "\"带-连字符\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } }",
            ),
        ),
        (
            "参数名族",
            "参数名",
            schema_text(
                fqn,
                "",
                "\"run\": { \"x-function\": { \"params\": [{ \"name\": \"in-put\", \"schema\": { \"type\": \"string\" } }], \"returns\": { \"type\": \"string\" } } }",
            ),
        ),
        (
            "properties 数据字段族",
            "properties 数据字段键",
            schema_text(
                fqn,
                "\"LocalArchiCheck\": { \"type\": \"object\", \"properties\": { \"a-b\": { \"type\": \"integer\" } } }",
                mirror,
            ),
        ),
        (
            "owner 族",
            "owner 键",
            schema_text(
                fqn,
                "",
                "\"file_stem\": { \"x-function\": { \"owner\": \"带-连字符\", \"params\": [], \"returns\": { \"type\": \"string\" } } }",
            ),
        ),
        (
            "$ref 末段族",
            "$ref 末段名",
            schema_text(
                fqn,
                "",
                "\"file_stem\": { \"x-function\": { \"params\": [{ \"name\": \"input\", \"schema\": { \"$ref\": \"#/$defs/带 空格\" } }], \"returns\": { \"type\": \"string\" } } }",
            ),
        ),
    ];

    for (label, family, source) in cases {
        let temp = TempDir::new("load-gate1");
        temp.write_schema(fqn, &source);
        let error = match load_contracts(temp.root(), &[element(fqn, &["crates/infra/archi/"])]) {
            Ok(snapshot) => panic!("闸一违例（{label}）MUST NOT 返回部分快照：{snapshot:?}"),
            Err(error) => error,
        };
        match &error {
            ApiError::Contract(message) => {
                assert!(
                    message.contains(family),
                    "{label} 的文案点名族别 `{family}`：{message}"
                );
                assert!(
                    message.contains("ASCII 标识符"),
                    "{label} 点明判据：{message}"
                );
                assert!(
                    message.contains(&paths::schema_rel(fqn).expect("合法 FQN")),
                    "{label} 的文案带文件名定位：{message}"
                );
            }
            other => panic!("{label} 期望 ApiError::Contract，实际：{other:?}"),
        }
    }
}

/// 异常（AC-1 / D47）：**落点闸违例在装载期即中止**——`x-function` 写在四种越界位置
/// （`$defs.T.properties.call.items` / `additionalProperties` / `oneOf` 分支 / `$defs.T`
/// 自身顶层）各 `Err(ApiError::Contract(..))` 并点名 **JSON pointer**，**MUST NOT** 走到
/// 渲染期；MUST NOT 返回部分快照。
#[test]
fn load_contracts落点闸违例即中止() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let mirror = "\"T\": { \"$ref\": \"#/$defs/T\" }";
    let function = "{ \"params\": [], \"returns\": { \"type\": \"string\" } }";
    let cases: [(&str, &str, String); 4] = [
        (
            "properties 的 items",
            "$defs.T.properties.call.items",
            schema_text(
                fqn,
                format!(
                    "\"T\": {{ \"type\": \"object\", \"properties\": {{ \"call\": {{ \"type\": \"array\", \"items\": {{ \"x-function\": {function} }} }} }} }}"
                ),
                mirror,
            ),
        ),
        (
            "additionalProperties",
            "$defs.T.additionalProperties",
            schema_text(
                fqn,
                format!(
                    "\"T\": {{ \"type\": \"object\", \"additionalProperties\": {{ \"x-function\": {function} }} }}"
                ),
                mirror,
            ),
        ),
        (
            "oneOf 分支",
            "$defs.T.oneOf[1]",
            schema_text(
                fqn,
                format!(
                    "\"T\": {{ \"oneOf\": [{{ \"type\": \"string\" }}, {{ \"x-function\": {function} }}] }}"
                ),
                mirror,
            ),
        ),
        (
            "$defs 条目自身顶层",
            "$defs.T",
            schema_text(
                fqn,
                format!("\"T\": {{ \"x-function\": {function} }}"),
                mirror,
            ),
        ),
    ];

    for (label, pointer, source) in cases {
        let temp = TempDir::new("load-position");
        temp.write_schema(fqn, &source);
        let error = match load_contracts(temp.root(), &[element(fqn, &["crates/infra/archi/"])]) {
            Ok(snapshot) => {
                panic!("落点闸违例（{label}）MUST NOT 返回部分快照：{snapshot:?}")
            }
            Err(error) => error,
        };
        match &error {
            ApiError::Contract(message) => {
                assert!(
                    message.contains("x-function 落点"),
                    "{label} 的文案含定形族别串：{message}"
                );
                assert!(
                    message.contains(pointer),
                    "{label} 的文案点名 JSON pointer `{pointer}`：{message}"
                );
                assert!(
                    message.contains(&paths::schema_rel(fqn).expect("合法 FQN")),
                    "{label} 的文案带文件名定位：{message}"
                );
            }
            other => panic!("{label} 期望 ApiError::Contract，实际：{other:?}"),
        }
    }

    // 合法二处不受影响：试点形态（`properties.x-function` + `$defs` 零字段类型）仍 `Ok`
    let temp = TempDir::new("load-position-legal");
    temp.write_schema(fqn, &pilot_schema(fqn));
    let snapshot = load_contracts(temp.root(), &[element(fqn, &["crates/infra/archi/"])])
        .expect("试点接口仍 Ok");
    assert_eq!(snapshot.contracts.len(), 1, "合法落点不被误拦");
}

/// 异常（D20）：接口文件在案但不可解码（非法 UTF-8 字节）→ `Err(ApiError::Io(..))`，
/// `message()` 非空且含路径线索。目录占位形态走「文件不在案」分支（`is_file()` 为假），
/// 故 IO 面以「文件在案但读取失败」表达。
#[test]
fn load_contracts的io错误面() {
    let temp = TempDir::new("load-io");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let path = paths::schema_path(temp.root(), fqn).expect("测试 FQN 恒为合法形态");
    fs::create_dir_all(path.parent().expect("父目录")).expect("建接口目录");
    fs::write(&path, [0xff_u8, 0xfe, 0x00, 0x01]).expect("写非法 UTF-8 字节");

    let error = match load_contracts(temp.root(), &[element(fqn, &["crates/infra/archi/"])]) {
        Ok(snapshot) => panic!("不可解码的接口文件应报 IO 错误：{snapshot:?}"),
        Err(error) => error,
    };
    assert!(
        matches!(error, ApiError::Io(_)),
        "读取失败 → ApiError::Io，实际：{error:?}"
    );
    let message = error.message();
    assert!(!message.is_empty(), "文案非空");
    assert!(
        message.contains("ArchiRuntime") || message.contains("接口定义"),
        "文案含路径线索：{message}"
    );
}

/// 边界：300 元素（其中 100 有接口文件）→ `Ok`，`contracts.len() == 100`（其余 200 个
/// 「接口未写」，判据面零对象）；1000 键 `$defs` 规模零截断；同输入两次调用逐字段相等。
#[test]
fn load_contracts规模边界() {
    let temp = TempDir::new("load-scale");
    let mut elements = Vec::new();
    for index in 0..300 {
        let fqn = format!("App.Core.E{index:03}");
        elements.push(element(&fqn, &[&format!("src/e{index:03}/")]));
        if index < 100 {
            temp.write_schema(&fqn, &pilot_schema(&fqn));
        }
    }
    let snapshot = load_contracts(temp.root(), &elements).expect("规模输入应成功");
    assert_eq!(snapshot.contracts.len(), 100, "100 份接口");
    assert_eq!(snapshot.schemas.len(), 100, "100 份 schema");
    assert_eq!(snapshot.symbols.len(), 100, "100 个元素的取数面");
    assert!(
        snapshot
            .contracts
            .windows(2)
            .all(|window| window[0].fqn <= window[1].fqn),
        "契约按 FQN 字典序"
    );
    let again = load_contracts(temp.root(), &elements).expect("二次装载应成功");
    assert_eq!(snapshot, again, "同输入幂等（零随机序）");

    // 第二规模：1000 键 `$defs` 的接口 → 装配成功、键数逐项相等、零 panic
    let big = TempDir::new("load-scale-defs");
    let big_fqn = "App.Core.Big";
    let mut defs = String::new();
    let mut properties = String::new();
    for index in 0..1000 {
        if index > 0 {
            defs.push_str(", ");
            properties.push_str(", ");
        }
        defs.push_str(&format!("\"T{index:04}\": {{\"type\": \"object\"}}"));
        properties.push_str(&format!(
            "\"T{index:04}\": {{\"$ref\": \"#/$defs/T{index:04}\"}}"
        ));
    }
    big.write_schema(big_fqn, &schema_text(big_fqn, &defs, &properties));
    let snapshot = load_contracts(big.root(), &[element(big_fqn, &["src/big/"])])
        .expect("1000 键接口应装配成功");
    let schema = snapshot.schemas.get(big_fqn).expect("schema 在案");
    assert_eq!(
        schema["$defs"].as_object().map(|defs| defs.len()),
        Some(1000),
        "1000 个 `$defs` 键逐项落位（零截断、零 panic）"
    );
    assert_eq!(snapshot.contracts[0].types.len(), 1000, "投影逐项落位");
}

// ---------------------------------------------------------------------------
// render_all：两类生成物 / 幂等 / categories 形状分布
// ---------------------------------------------------------------------------

/// 正向（两类生成物）：`entry` 显式且语言可判 ⇒ 文件集恰一份 `<入口主干>.i.rs`，且
/// **不含** `INDEX.toml`（索引生成物已全删）、**不含** `<叶段>.schema.json`（手写真相不进
/// 应生成集）；落点与 `paths::generated_path` 单点产出逐字相等。
#[test]
fn render_all只出两类生成物() {
    let temp = TempDir::new("render-all");
    temp.write_model(
        "[element.\"App.Backend.Infra.ArchiRuntime\"]\n\
         kind = \"module\"\n\
         \
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n",
    );
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }
",
    );

    let mut declared = element(fqn, &["crates/infra/archi/"]);
    declared.entry = Some("crates/infra/archi/src/lib.rs".to_owned());
    let elements = [declared];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    let paths_set: Vec<&Path> = files.iter().map(|file| file.path.as_path()).collect();
    assert!(
        !paths_set.contains(
            &paths::schema_path(temp.root(), fqn)
                .expect("合法 FQN")
                .as_path()
        ),
        "`<叶段>.schema.json` 是手写真相，MUST NOT 出现在应生成集"
    );
    let generated = paths::generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    assert!(
        paths_set.contains(&generated.as_path()),
        "元素生成物落点 = paths::generated_path（Rust）"
    );
    for file in &files {
        assert!(!file.content.is_empty(), "生成物内容非空：{:?}", file.path);
        let name = file.path.to_string_lossy();
        assert!(
            !name.contains("INDEX"),
            "索引生成物已全删（零 `INDEX.toml`）：{name}"
        );
    }
    assert_eq!(files.len(), 1, "恰一份 `.i.rs`（两类生成物，零 `.i.ts`）");
}

/// 正向（本变更）：深层嵌套元素的透传模块路径按路径段派生——目标根
/// `.../src/mod/sub` 生成 `crate::mod::sub`（不是旧口径的 `crate::sub`），端到端经
/// `render_all` 装配 `ModuleRef`。
#[test]
fn render_all深层透传模块路径() {
    let temp = TempDir::new("render-all-depth2");
    temp.write_model(
        "[element.\"App.Mod\"]\nkind = \"module\"\n\
         entry = \"crates/app/src/api/mod.rs\"\npath = [\"crates/app/src/api/\"]\n\n\
         [element.\"App.Mod.Sub\"]\nkind = \"module\"\n\
         entry = \"crates/app/src/api/drift/mod.rs\"\npath = [\"crates/app/src/api/drift/\"]\n",
    );
    temp.write_pair_schema(
        "App.Mod",
        &mirrored_schema_text(
            "App.Mod",
            reexport_def("App.Mod", "Type", "App.Mod.Sub"),
            "",
        ),
    );
    temp.write_pair_schema(
        "App.Mod.Sub",
        &mirrored_schema_text(
            "App.Mod.Sub",
            r#""Type": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    let elements = [
        with_entry(
            "App.Mod",
            &["crates/app/src/api/"],
            "crates/app/src/api/mod.rs",
        ),
        with_entry(
            "App.Mod.Sub",
            &["crates/app/src/api/drift/"],
            "crates/app/src/api/drift/mod.rs",
        ),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    let find = |suffix: &str| -> String {
        files
            .iter()
            .find(|file| {
                file.path
                    .to_string_lossy()
                    .replace('\\', "/")
                    .ends_with(suffix)
            })
            .unwrap_or_else(|| {
                panic!(
                    "缺生成物 {suffix}：{:?}",
                    files.iter().map(|file| &file.path).collect::<Vec<_>>()
                )
            })
            .content
            .clone()
    };

    let parent = find("crates/app/src/api/mod.i.rs");
    assert!(
        generated_body(&parent).contains("pub(crate) use crate::api::drift::Type;"),
        "深度 2 模块路径逐段派生：\n{parent}"
    );
    assert!(
        !generated_body(&parent).contains("crate::drift::Type"),
        "MUST NOT 只取末段（旧口径 `crate::drift`）：\n{parent}"
    );
    let child = find("crates/app/src/api/drift/mod.i.rs");
    assert!(
        generated_body(&child).contains("pub struct Type"),
        "目标元素自身照常生成类型：\n{child}"
    );
}

/// 边界（两类空产出形态）：`entry = "none"` / 未声明 `entry` ⇒ 该元素零产出且不报错
/// （入口缺席是合法终态，`generated_kind` 拿不到入口即零产物）。
#[test]
fn render_all空产出两形态() {
    for (tag, entry_line) in [
        ("entry-none", "entry = \"none\"\n"),
        ("entry-undeclared", ""),
    ] {
        let temp = TempDir::new(&format!("render-all-empty-{tag}"));
        temp.write_model(&format!(
            "[element.\"App.Core.Probe\"]\nkind = \"module\"\n{entry_line}path = [\"crates/probe/\"]\n"
        ));
        temp.write_pair("App.Core.Probe");
        let declared = element("App.Core.Probe", &["crates/probe/"]);
        let elements = [declared];
        let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
        let files = render_all(temp.root(), &snapshot).expect("空产出不是错误");
        assert!(files.is_empty(), "{tag}：该元素零产出，实际 {files:?}");
    }
}

/// 正向（D40 / D41）：`render_all` 建 `EmitTarget` 的两次求值——A（crate 形态入口
/// `crates/infra/archi/src/lib.rs`）与 B（前端文件型入口 `views/welcome-view.tsx`）。B 的
/// specifier 经 `paths::ts_import_specifier(来源入口, 目标入口)` 产出；**跨语言目标**
/// （B 引用 Rust 入口 A）派生不出 TS specifier ⇒ 只留注释、不产 import。未声明 `entry`
/// 的元素**不产 `.i.*`**（无入口即无落点）。
///
/// **A 的透传目标形态是反例面（路径安全边界）**：A 的 `api-reexport` 指向的 B 的元素根是
/// `views/welcome-view.tsx`，末段 `welcome-view.tsx` 不是合法模块段 ⇒ 该目标不进 A 的透传
/// 查表，产物只留 `// 透传自 <FQN>` 注释、**不产 `pub use`**（`crate::welcome-view.tsx` 是
/// 不可编译文本）。这是「路径派生的模块名进目标语言源码前必须过形态闸」的端到端见证；合法
/// 形态一侧的 `pub use` 断言见 `emit::rust` 的 `render的透传pub_use`。
#[test]
fn render_all建emit_target的两次求值() {
    let temp = TempDir::new("render-all-emit-target");
    let backend = "App.Backend.Infra.ArchiRuntime";
    let frontend = "App.Frontend.Views.Welcome";
    let no_entry = "App.Core.NoEntry";
    temp.write_model(&format!(
        "[element.\"{backend}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n\n\
         [element.\"{frontend}\"]\nkind = \"module\"\n\
         entry = \"views/welcome-view.tsx\"\n\
         path = [\"views/welcome-view.tsx\"]\n\n\
         [element.\"{no_entry}\"]\nkind = \"module\"\n\
         path = [\"crates/core/no-entry/\"]\n"
    ));

    // A：crate 形态入口（`<dir>/src/lib.rs`），透传目标为 B
    temp.write_pair_schema(
        backend,
        &mirrored_schema_text(backend, reexport_def(backend, "AgentView", frontend), ""),
    );
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    // B：文件型根（根文件自身即入口 ⇒ SingleFile），透传目标为 A
    temp.write_pair_schema(
        frontend,
        &mirrored_schema_text(
            frontend,
            format!(
                "{}, {}",
                reexport_def(frontend, "Accept", backend),
                r#""Item": {"type": "object", "properties": {}}"#
            ),
            "",
        ),
    );
    temp.write(
        "views/welcome-view.tsx",
        "export function view(): string { return ''; }\n",
    );

    // 无入口元素：`entry` 未声明 ⇒ 生成面拿不到落点（D41：无入口即无 `.i.*`）
    temp.write_pair_schema(
        no_entry,
        &mirrored_schema_text(
            no_entry,
            r#""Ghost": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    let elements = [
        with_entry(
            backend,
            &["crates/infra/archi/"],
            "crates/infra/archi/src/lib.rs",
        ),
        with_entry(
            frontend,
            &["views/welcome-view.tsx"],
            "views/welcome-view.tsx",
        ),
        element(no_entry, &["crates/core/no-entry/"]),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    // A 的 `.i.rs`：B 的末段（`welcome-view.tsx`）不是合法模块段 ⇒ 不入 A 的透传查表 ⇒ 只留
    // 透传注释、不产 `pub use`（路径安全边界的行为面；`crate::welcome-view.tsx` 不可编译）。
    let backend_generated = paths::generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    let backend_file = files
        .iter()
        .find(|file| file.path == backend_generated)
        .expect("A 的 .i.rs 在案");
    assert_eq!(
        match paths::entry_state(temp.root(), &elements[0]) {
            paths::EntryState::Resolved { form, .. } => Some(form),
            _ => None,
        },
        Some(paths::EntryForm::Crate),
        "A 的形态由 paths::entry_state 的 Resolved 给出（非渲染器推导）"
    );
    let target_name = paths::module_name("views/welcome-view.tsx");
    assert!(
        !paths::is_module_segment(&target_name),
        "目标末段不是合法模块段（本形态的前提断言，末段 = {target_name}）"
    );
    assert!(
        backend_file
            .content
            .contains(&format!("// 透传自 {frontend}")),
        "非法末段的目标只留透传注释（FQN 原文，非派生路径）：\n{}",
        backend_file.content
    );
    assert!(
        !generated_body(&backend_file.content).contains("pub use "),
        "MUST NOT 产出不可编译的 `pub use crate::welcome-view.tsx::…`：\n{}",
        backend_file.content
    );

    // B 的 `.i.ts`：跨语言目标（Rust 入口 A）派生不出 TS specifier ⇒ 只留注释
    let frontend_generated = paths::generated_path(
        temp.root(),
        "views/welcome-view.tsx",
        paths::GeneratedKind::TypeScript,
    )
    .expect("TS 生成物路径");
    let frontend_file = files
        .iter()
        .find(|file| file.path == frontend_generated)
        .expect("B 的 .i.ts 在案");
    let expected_specifier =
        paths::ts_import_specifier("views/welcome-view.tsx", "crates/infra/archi/src/lib.rs");
    assert_eq!(
        expected_specifier, None,
        "跨语言目标（Rust 入口）无 TS specifier"
    );
    assert!(
        frontend_file
            .content
            .contains(&format!("// 透传自 {backend}")),
        "跨语言目标只留注释：\n{}",
        frontend_file.content
    );
    assert!(
        !generated_body(&frontend_file.content).contains(" from '"),
        "跨语言目标不产 import：\n{}",
        frontend_file.content
    );
    assert!(
        frontend_file.content.contains("export interface Item"),
        "B 的类型段在案：\n{}",
        frontend_file.content
    );

    assert!(
        !files.iter().any(|file| file
            .path
            .strip_prefix(temp.root())
            .is_ok_and(|rel| rel.starts_with("crates/core/no-entry"))),
        "无入口元素不产 `.i.*`（无入口即无生成物路径）"
    );
}

/// 边界（D42 源码自证 + 行为）：`api/mod.rs` 内零 `ArchiElement` 构造
/// （元素表经 `dto::graph_view` 单点取数，本文件不再自行投影；`generated_path` 只收
/// `<root>` 字符串，容器元素由 `element.path.first()?` 判，`paths` 层不判容器）；
/// 容器元素（`path = []`）→ `generated_rel` 为 `None`、**不产** `.i.*`、零 panic。
#[test]
fn render_all零dummy元素构造() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("ArchiElement {").count(),
        0,
        "零 `ArchiElement {{` 构造：元素表经 `dto::graph_view` 单点取数，MUST NOT 自抄投影"
    );
    assert!(
        !source.contains("fqn: String::new()"),
        "零占位元素的 fqn 构造（D42）"
    );

    let temp = TempDir::new("render-all-container");
    temp.write_model(
        "[element.\"App.Core.Container\"]
kind = \"module\"
path = []
",
    );
    let container = "App.Core.Container";
    temp.write_pair_schema(
        container,
        &mirrored_schema_text(
            container,
            r#""Boxed": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    let elements = [element(container, &[])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("容器元素不 panic");

    assert!(
        !files.iter().any(|file| file
            .path
            .extension()
            .is_some_and(|ext| ext == "rs" || ext == "ts")),
        "容器元素不产 `.i.*`：{:?}",
        files.iter().map(|file| &file.path).collect::<Vec<_>>()
    );
}

/// 边界（事实校准 6）：契约零 op 零类型 → 无 `.i.rs` / `.i.ts` 条目（零生成物）。
#[test]
fn render_all零内容不生成i() {
    let temp = TempDir::new("render-all-empty");
    temp.write_model(
        "[element.\"App.Backend.Core.Agent\"]
kind = \"module\"
path = [\"crates/core/agent/\"]
",
    );
    let fqn = "App.Backend.Core.Agent";
    temp.write_pair_schema(fqn, &empty_schema(fqn));
    temp.write("crates/core/agent/src/lib.rs", "pub fn run() {}\n");

    let elements = [element(fqn, &["crates/core/agent/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    assert!(
        !files.iter().any(|file| {
            file.path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".i.rs") || name.ends_with(".i.ts"))
        }),
        "零内容不生成 .i.*：{:?}",
        files.iter().map(|file| &file.path).collect::<Vec<_>>()
    );
}

/// 异常（AC-3 双消费面的两态）：**生成面无可用入口**（`Absent`）→ 零 `.i.*`；而**显式
/// 声明 `entry` 但文件未落盘**的元素由生成面信任声明 ⇒ 产出入口同级 `.i.rs`（检查面同元素
/// 仍 `Invalid(NotOnDisk)`——盘上既有 `.i` 不构成入口证据）。
#[test]
fn render_all无可用入口不产生成物() {
    let temp = TempDir::new("render-all-no-entry");
    let absent = "App.Core.NoEntry";
    let not_on_disk = "App.Core.Gone";
    temp.write_model(&format!(
        "[element.\"{absent}\"]
kind = \"module\"
path = [\"crates/core/no-entry/\"]

         [element.\"{not_on_disk}\"]
kind = \"module\"
entry = \"crates/core/gone/src/lib.rs\"
path = [\"crates/core/gone/\"]
"
    ));
    temp.write_pair(absent);
    temp.write_pair(not_on_disk);
    // 盘上既有生成物（旧落点与新落点各一份）都 MUST NOT 充当入口证据
    temp.write("crates/core/gone.i.rs", "// 旧落点生成物\n");
    temp.write("crates/core/gone/src/lib.i.rs", "// 既有生成物\n");

    let elements = [
        element(absent, &["crates/core/no-entry/"]),
        element(not_on_disk, &["crates/core/gone/"]),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    // ① `Absent` 元素：生成面同样无入口 ⇒ 零 `.i.*`；② 声明 `entry` 而文件未落盘的
    // 元素：生成面信任声明 ⇒ 恰一份 `.i.rs` 落在入口同级
    let generated: Vec<&PathBuf> = files
        .iter()
        .filter(|file| {
            file.path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".i.rs") || name.ends_with(".i.ts"))
        })
        .map(|file| &file.path)
        .collect();
    assert_eq!(
        generated,
        vec![&temp.root().join("crates/core/gone/src/lib.i.rs")],
        "生成面：`Absent` 零产出、声明即信任产出入口同级 `.i.rs`"
    );

    // 检查面零漂移：盘上既有 `.i` 文件不构成入口证据，同一元素仍判 `Invalid`
    let mut declared = element(not_on_disk, &["crates/core/gone/"]);
    declared.entry = Some("crates/core/gone/src/lib.rs".to_owned());
    match paths::entry_state(temp.root(), &declared) {
        paths::EntryState::Invalid(paths::EntryProblem::NotOnDisk { entry }) => {
            assert_eq!(entry, "crates/core/gone/src/lib.rs", "检查面点名缺失入口")
        }
        other => panic!("检查面应判 NotOnDisk，实际 {other:?}"),
    }
}

/// 正向（AC-1 ② / AC-3）：入口声明为目录型根的模块文件（`src/mod/mod.rs`）⇒
/// `form = SubdirModule`、落点 `<入口目录>/<入口主干>.i.rs`（入口同级）。落点入参是
/// **入口全串**——元素根 `src/mod/` 既拼不出 `mod.i.rs`，也拼不出同级层数。
#[test]
fn render_all的目录型根落点() {
    let temp = TempDir::new("render-all-subdir-module");
    let fqn = "App.Backend.Core.Agent";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"src/mod/mod.rs\"\npath = [\"src/mod/\"]\n"
    ));
    temp.write_pair(fqn);
    temp.write(
        "src/mod/mod.rs",
        "pub fn run() -> String { String::new() }\n",
    );

    let elements = [with_entry(fqn, &["src/mod/"], "src/mod/mod.rs")];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    assert_eq!(
        paths::entry_state(temp.root(), &elements[0]),
        paths::EntryState::Resolved {
            form: paths::EntryForm::SubdirModule,
            entry: "src/mod/mod.rs".to_owned(),
        },
        "声明 `mod.rs` ⇒ 形态位 SubdirModule"
    );
    let expected = paths::generated_path(temp.root(), "src/mod/mod.rs", paths::GeneratedKind::Rust)
        .expect("入口形态合法");
    assert_eq!(
        super::display(temp.root(), &expected),
        "src/mod/mod.i.rs",
        "落点 = `<入口目录>/<入口主干>.i.rs`（入口同级）"
    );
    let generated = files
        .iter()
        .find(|file| file.path == expected)
        .expect("目录型根的 `.i.rs` 在案");
    assert!(
        generated.content.contains("LocalArchiCheck"),
        "生成物内容非空（类型段在案）：\n{}",
        generated.content
    );
}

/// 正向（AC-2）：多根元素的落点只由声明的 `entry` 派生——元素根的其余条目
/// （`app.css` / `main.ts`）MUST NOT 参与落点。
#[test]
fn render_all多根元素由声明入口派生落点() {
    let temp = TempDir::new("render-all-multi-root");
    let fqn = "App.Frontend.App";
    let paths_declared = ["app.tsx", "app.css", "main.ts"];
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"app.tsx\"\npath = [\"app.tsx\", \"app.css\", \"main.ts\"]\n"
    ));
    temp.write_pair(fqn);
    temp.write("app.tsx", "export function view(): string { return ''; }\n");

    let elements = [with_entry(fqn, &paths_declared, "app.tsx")];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    assert_eq!(
        paths::entry_state(temp.root(), &elements[0]),
        paths::EntryState::Resolved {
            form: paths::EntryForm::SingleFile,
            entry: "app.tsx".to_owned(),
        },
        "文件型入口 ⇒ SingleFile（形态不取 `path` 条目）"
    );
    let expected = paths::generated_path(temp.root(), "app.tsx", paths::GeneratedKind::TypeScript)
        .expect("入口形态合法");
    assert_eq!(
        super::display(temp.root(), &expected),
        "app.i.ts",
        "落点是入口同级的仓根文件（无目录段不丢文件名）"
    );
    let generated = files
        .iter()
        .find(|file| file.path == expected)
        .expect("多根元素的 `.i.ts` 在案");
    assert!(
        generated
            .content
            .contains("export interface LocalArchiCheck"),
        "生成物内容非空（类型段在案）：\n{}",
        generated.content
    );
    assert_eq!(
        files.len(),
        1,
        "其余 `path` 条目不参与落点派生（恰一份生成物）：{:?}",
        files.iter().map(|file| &file.path).collect::<Vec<_>>()
    );
}

/// 异常（AC-5 源码自证）：`render_all` 体内零 `let scope = element.path.first()`；
/// 落点入参唯一来源是**生成面** `generation_entry` 的 `Resolved.entry`（声明即信任；
/// 检查面 `entry_state` 不参与落点）；`EmitTarget {` 字面量仍恰 1 处。
#[test]
fn render_all落点入参唯一来源为入口() {
    let source = include_str!("mod.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        !code
            .iter()
            .any(|line| line.contains("let scope = element.path.first()")),
        "落点面零 `let scope = element.path.first()`"
    );
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("EmitTarget {"))
            .count(),
        1,
        "`EmitTarget {{` 字面量恰 1 处"
    );
    assert!(
        code.iter()
            .any(|line| line.contains("paths::generation_entry(root, element)")),
        "入口经 `paths::generation_entry` 单点（形参无元素表：签名 `(root, element)`）"
    );
    assert!(
        !code
            .iter()
            .any(|line| line.contains("generation_entry(root, &elements")),
        "旧三参形态（带元素表）零命中"
    );
    assert!(
        code.iter()
            .any(|line| line.contains("paths::generated_path(root, &entry, kind)")),
        "落点入参是 `Resolved.entry`（不是元素根）"
    );
}

/// 边界（AC-2 / AC-12）：同输入两次调用 → 两次 `Vec<GeneratedFile>` 逐字段相等。
#[test]
fn render_all幂等() {
    let temp = TempDir::new("render-all-idempotent");
    temp.write_model(
        "[element.\"App.Backend.Infra.ArchiRuntime\"]\n\
         kind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n",
    );
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let first = render_all(temp.root(), &snapshot).expect("首次渲染");
    let second = render_all(temp.root(), &snapshot).expect("二次渲染");
    assert_eq!(first.len(), 1, "一份 `.i.rs`：{first:?}");
    assert_eq!(first, second, "两次渲染逐字段相等（含载元头注释）");
}

/// 边界：空快照 → 零生成物；`root` 指向不存在路径 → 纯推导不 panic。
#[test]
fn render_all空快照() {
    let temp = TempDir::new("render-all-empty-snapshot");
    let files = render_all(temp.root(), &empty_snapshot()).expect("空快照应成功");
    assert!(files.is_empty(), "空快照零生成物：{files:?}");

    let missing = Path::new("/definitely/not/exists");
    let files = render_all(missing, &empty_snapshot()).expect("纯推导不 panic");
    assert!(files.is_empty(), "不存在 root 仍零生成物");
}

/// 异常（单点取数 / fail-closed）：模型含结构诊断（祖先未声明）⇒ `render_all` /
/// `bootstrap` 报 `ApiError::Element`，**零生成物**。
///
/// 这是「坏模型不得被固化成入库生成物」的端到端判据：元素表取自 `dto::graph_view`
/// （与画布 / 漂移门禁同一入口），该入口在结构错时给空表 + 诊断——若契约面自行
/// `parse_dir` 抄一份投影，就会在停摆模型上照出元素，把应生成集静默拼成半真。
/// 夹具故意绕过 `declare_ancestors` 直接落盘坏模型。
#[test]
fn 结构诊断下render_all与bootstrap拒绝生成() {
    let temp = TempDir::new("render-all-broken-model");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        &format!(
            "[element.\"{fqn}\"]\nkind = \"module\"\n\
             path = [\"crates/infra/archi/\"]\n"
        ),
    );
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [element(fqn, &["crates/infra/archi/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载不看模型结构");
    let error = render_all(temp.root(), &snapshot).expect_err("结构错 ⇒ 拒绝生成");
    assert!(
        matches!(error, ApiError::Element(_)),
        "错误面为 Element（元素表来源不可用），实际：{error:?}"
    );
    assert!(
        error.message().contains("orphanHierarchy"),
        "文案点名结构诊断：{}",
        error.message()
    );

    let bootstrap_error = bootstrap(temp.root(), fqn).expect_err("结构错 ⇒ 不起草");
    assert!(
        matches!(bootstrap_error, ApiError::Element(_)),
        "bootstrap 同口径，实际：{bootstrap_error:?}"
    );
}

// ---------------------------------------------------------------------------
// check：短路 / 稳定排序 / 委托单点
// ---------------------------------------------------------------------------

/// 正向（D18）：构造多元素多 kind 命中（`docMissing` ×3 + `schemaMissing` ×3 +
/// `apiEntryMissing` ×1 + `apiMissing` ×2 + `apiConstructorDeclared` ×1）→ 返回序按
/// `(kind, element, target)` 升序；**两次运行逐字段相等**（可逐字 diff 的报告）。元素输入序
/// 故意与期望序相反（乱序注入）。入口债与实现债并列——入口不可用的元素导出集为空，
/// 实现段照判（互不遮蔽）。
#[test]
fn check稳定排序() {
    let temp = TempDir::new("check-sorted");
    // ① 契约声明构造器（入口可解析 ⇒ 走到一致性面）
    let constructor_fqn = "App.Core.Constructor";
    temp.write_pair_schema(
        constructor_fqn,
        &op_schema(
            constructor_fqn,
            "new",
            r#"{"params": [], "returns":              {"type": "object"}}"#,
        ),
    );
    temp.write(
        "src/constructor/src/lib.rs",
        "pub fn new() -> Self { Self }\n",
    );
    // ② 有约定无兑现：契约声明 `ghost`，代码里没有
    let missing_fqn = "App.Core.Missing";
    temp.write_pair_schema(
        missing_fqn,
        &op_schema(
            missing_fqn,
            "ghost",
            r#"{"params": [], "returns":              {"type": "string"}}"#,
        ),
    );
    temp.write("src/missing/src/lib.rs", "pub fn present() {}\n");
    // ③ 载体在盘但 `entry` 未声明（唯一的 `apiEntryMissing`）
    let entry_fqn = "App.Core.NoEntry";
    temp.write_pair(entry_fqn);
    // ④ 留白之外的三份无载体元素（`docMissing` + `schemaMissing`），入口在盘
    temp.write("src/plain/src/lib.rs", "pub fn plain() {}\n");
    temp.write("src/missing-a/src/lib.rs", "pub fn missing_a() {}\n");
    temp.write("src/missing-b/src/lib.rs", "pub fn missing_b() {}\n");

    let elements = [
        with_entry("App.Core.Plain", &["src/plain/"], "src/plain/src/lib.rs"),
        with_entry(
            "App.Core.NoEntryB",
            &["src/missing-b/"],
            "src/missing-b/src/lib.rs",
        ),
        with_entry(
            constructor_fqn,
            &["src/constructor/"],
            "src/constructor/src/lib.rs",
        ),
        with_entry(missing_fqn, &["src/missing/"], "src/missing/src/lib.rs"),
        element(entry_fqn, &["src/no-entry/"]),
        with_entry(
            "App.Core.NoEntryA",
            &["src/missing-a/"],
            "src/missing-a/src/lib.rs",
        ),
    ];

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert_eq!(
        snapshot.contracts.len(),
        3,
        "六元素里三份契约在案：{:?}",
        snapshot
            .contracts
            .iter()
            .map(|c| &c.fqn)
            .collect::<Vec<_>>()
    );

    let facts = no_code_facts();
    let input = || ApiCheckInput {
        root: temp.root(),
        elements: &elements,
        relations: &[],
        contracts: &snapshot.contracts,
        schemas: &snapshot.schemas,
        symbols: &snapshot.symbols,
        doc_present: &snapshot.doc_present,
        facts: &facts,
    };

    let first = check(input());
    let second = check(input());
    assert_eq!(first, second, "两次运行逐字段相等");

    let kinds: Vec<&str> = first.iter().map(|finding| finding.kind.as_str()).collect();
    let count = |kind: &str| kinds.iter().filter(|value| **value == kind).count();
    assert_eq!(
        count("apiEntryMissing"),
        1,
        "一个未声明入口的元素：{kinds:?}"
    );
    assert_eq!(
        count("apiMissing"),
        2,
        "两条实现债：一个「有约定无兑现」+ 一个入口不可用（导出集空、实现段照判）：{kinds:?}"
    );
    assert_eq!(
        count("apiConstructorDeclared"),
        1,
        "契约声明构造器恰一条：{kinds:?}"
    );
    assert_eq!(
        count("docMissing"),
        3,
        "三份无载体元素各一条（`Plain` / `NoEntryA` / `NoEntryB`）：{kinds:?}"
    );
    assert_eq!(
        count("schemaMissing"),
        3,
        "三份缺接口定义的元素各一条：{kinds:?}"
    );
    assert_eq!(
        first.len(),
        10,
        "共十条命中（三 schema 缺口 + 三文档缺口 + 一条入口债 + 两条实现债 + 一条构造器）：{kinds:?}"
    );

    let keys: Vec<(String, Option<String>, Option<String>)> = first
        .iter()
        .map(|finding| {
            (
                finding.kind.as_str().to_owned(),
                finding.element.clone(),
                finding.target.clone(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(
        keys, sorted,
        "返回序按 (kind, element, target) 升序：{keys:?}"
    );

    // 同 kind 内按 element 升序（乱序输入不影响输出）
    let doc_missing_elements: Vec<Option<String>> = first
        .iter()
        .filter(|finding| finding.kind.as_str() == "docMissing")
        .map(|finding| finding.element.clone())
        .collect();
    assert_eq!(
        doc_missing_elements,
        vec![
            Some("App.Core.NoEntryA".to_owned()),
            Some("App.Core.NoEntryB".to_owned()),
            Some("App.Core.Plain".to_owned())
        ],
        "同 kind 内按 element 字典序"
    );
}

/// 边界（AC-9）：`api::check(input)` 与 `api::check::check(input)` 的结果逐字段相等且条数
/// 相等（对外入口只做短路 + 排序）。
#[test]
fn check委托单点() {
    let temp = TempDir::new("check-delegates");
    let elements = [element("App.Core.NoEntry", &["src/missing/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");

    let facts = no_code_facts();
    let build = || ApiCheckInput {
        root: temp.root(),
        elements: &elements,
        relations: &[],
        contracts: &snapshot.contracts,
        schemas: &snapshot.schemas,
        symbols: &snapshot.symbols,
        doc_present: &snapshot.doc_present,
        facts: &facts,
    };
    let outer = check(build());
    let mut inner = super::check::check(build());
    inner.sort_by(|left, right| {
        left.kind
            .as_str()
            .cmp(right.kind.as_str())
            .then_with(|| left.element.cmp(&right.element))
            .then_with(|| left.target.cmp(&right.target))
    });
    assert_eq!(outer.len(), inner.len(), "条数相等");
    assert_eq!(outer, inner, "逐字段相等（对外入口零第二套判据）");
}

// ---------------------------------------------------------------------------
// bootstrap：草稿形态 / 零写盘 / 异常面
// ---------------------------------------------------------------------------

/// 边界（AC-12）：调用前后 tempdir 全量字节快照相等（零写盘）；入口不可用 →
/// `Err(ApiError::Element(..))` 且文案含 FQN。
#[test]
fn bootstrap只出字符串() {
    let temp = TempDir::new("bootstrap-no-write");
    let fqn = "App.Core.Alpha";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"src/alpha/src/lib.rs\"\npath = [\"src/alpha/\"]\n"
    ));
    temp.write(
        "src/alpha/src/lib.rs",
        "pub fn a() -> String { String::new() }\n",
    );

    let before = temp.snapshot();
    let _ = bootstrap(temp.root(), fqn).expect("起草应成功");
    assert_eq!(temp.snapshot(), before, "调用前后字节快照相等（零写盘）");

    let no_entry = "App.Core.NoEntry";
    temp.write_model(&format!(
        "[element.\"{no_entry}\"]\nkind = \"module\"\npath = [\"src/missing/\"]\n"
    ));
    let error = bootstrap(temp.root(), no_entry).expect_err("无入口应报错");
    assert!(
        matches!(error, ApiError::Element(_)),
        "无入口 → ApiError::Element，实际：{error:?}"
    );
    assert!(
        error.message().contains(no_entry),
        "文案含 FQN：{}",
        error.message()
    );
}

/// 正向（AC-7 / D-14）：`bootstrap` 返回 `BootstrapDrafts { schema, doc }` 双草稿——schema
/// 可直接过写闸（每 op 一项 `x-function`、`description` 为空串、`$comment` 为写者纪律注、
/// `$id` 与文件名同形）；doc 只有 H1 + 一句，零 `##` 段名、零 fence。
#[test]
fn 双草稿可直接落盘() {
    let temp = TempDir::new("bootstrap-drafts");
    let fqn = "App.Core.Alpha";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"src/alpha/src/lib.rs\"\npath = [\"src/alpha/\"]\n"
    ));
    temp.write(
        "src/alpha/src/lib.rs",
        "pub fn run(input: &str) -> String { String::new() }\npub struct Config;\n",
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");

    // schema：与写闸同一入口校验即可通过（草稿即过闸）
    let contract =
        crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿 MUST 直接过写闸");
    assert_eq!(contract.fqn, fqn, "草稿的 FQN = 入参");
    assert!(
        contract.ops.iter().any(|op| op.id == "run"),
        "函数符号落 properties：{:?}",
        contract
            .ops
            .iter()
            .map(|op| op.id.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        contract.types.contains_key("Config"),
        "类型符号落 `$defs`：{:?}",
        contract.types.keys().collect::<Vec<_>>()
    );

    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");
    for key in ["$schema", "$id", "title", "$comment", "$defs", "properties"] {
        assert!(value.get(key).is_some(), "骨架六顶层键齐备（缺 {key}）");
    }
    assert_eq!(
        value["$comment"].as_str(),
        Some(super::SCHEMA_WRITER_NOTICE),
        "`$comment` 取写者纪律注（不进生成物）"
    );
    assert_eq!(
        value["properties"]["run"]["x-function"]["description"].as_str(),
        Some(""),
        "`description` 落空串（零「待补」提示语）"
    );

    // doc：H1 + 一句，零段名零 fence
    assert!(
        drafts.doc.starts_with(&format!("# {fqn}\n")),
        "doc 骨架以 H1 起头：{:?}",
        drafts.doc
    );
    assert_eq!(
        drafts
            .doc
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        2,
        "doc 骨架只有 H1 与一句指引：{:?}",
        drafts.doc
    );
    assert!(!drafts.doc.contains("## "), "零段名：{:?}", drafts.doc);
    assert!(!drafts.doc.contains("```"), "零 fence：{:?}", drafts.doc);
}

/// 边界（step 5）：owner 非空的成员（TS class 成员 / Rust impl 方法）不进模块级骨架——
/// 否则草稿会把成员误写成顶层 op / `$defs` 类型；class 类型符号（owner 为空）仍照常起草。
#[test]
fn bootstrap不把成员起草成模块op() {
    let temp = TempDir::new("bootstrap-member-owner");
    let ts_fqn = "App.Frontend.Widget";
    temp.write_model(&format!(
        "[element.\"{ts_fqn}\"]\nkind = \"module\"\n\
         entry = \"views/widget/index.ts\"\npath = [\"views/widget/\"]\n"
    ));
    temp.write(
        "views/widget/index.ts",
        "export class Widget {\n  constructor(x: string) {}\n  run(): boolean { return true; }\n  static refresh(): void {}\n}\n",
    );
    let drafts = bootstrap(temp.root(), ts_fqn).expect("起草应成功");
    let contract = crate::api::schema::validate_schema(ts_fqn, &drafts.schema).expect("草稿过写闸");
    assert!(
        contract.types.contains_key("Widget"),
        "class 类型符号仍进 `$defs`：{:?}",
        contract.types.keys().collect::<Vec<_>>()
    );
    for member in ["new", "run", "refresh"] {
        assert!(
            !contract.ops.iter().any(|op| op.id == member),
            "成员 `{member}` MUST NOT 冒充模块 op：{:?}",
            contract
                .ops
                .iter()
                .map(|op| op.id.as_str())
                .collect::<Vec<_>>()
        );
    }

    let rust_fqn = "App.Core.Gadget";
    temp.write_model(&format!(
        "[element.\"{rust_fqn}\"]\nkind = \"module\"\n\
         entry = \"src/gadget/src/lib.rs\"\npath = [\"src/gadget/\"]\n"
    ));
    temp.write(
        "src/gadget/src/lib.rs",
        "pub struct Gadget;\nimpl Gadget { pub fn run(&self) -> bool { true } }\n",
    );
    let drafts = bootstrap(temp.root(), rust_fqn).expect("起草应成功");
    let contract =
        crate::api::schema::validate_schema(rust_fqn, &drafts.schema).expect("草稿过写闸");
    assert!(
        !contract.ops.iter().any(|op| op.id == "run"),
        "impl 方法 MUST NOT 冒充模块 op：{:?}",
        contract
            .ops
            .iter()
            .map(|op| op.id.as_str())
            .collect::<Vec<_>>()
    );
}

/// 边界（AC-7）：元素无可抽取符号 ⇒ `$defs {}` + `properties {}` 两空对象且仍过写闸；
/// doc 仍两行形态（零段名）。
#[test]
fn 留白写空schema() {
    let temp = TempDir::new("bootstrap-empty");
    let fqn = "App.Core.Empty";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"src/empty/src/lib.rs\"\npath = [\"src/empty/\"]\n"
    ));
    temp.write("src/empty/src/lib.rs", "fn private() {}\n");

    let drafts = bootstrap(temp.root(), fqn).expect("零符号仍可起草");
    let contract =
        crate::api::schema::validate_schema(fqn, &drafts.schema).expect("空骨架仍过写闸");
    assert!(contract.ops.is_empty(), "零 op");
    assert!(contract.types.is_empty(), "零类型");
    assert!(contract.reexports.is_empty(), "零透传");

    let value: Value = serde_json::from_str(&drafts.schema).expect("合法 JSON");
    assert_eq!(value["$defs"], serde_json::json!({}), "`$defs` 空对象");
    assert_eq!(
        value["properties"],
        serde_json::json!({}),
        "`properties` 空对象"
    );
    assert_eq!(
        drafts
            .doc
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        2,
        "留白形态的 doc 仍只两行"
    );
}

/// 边界（AC-6 类型面）：`BootstrapDrafts` 两字段声明序 `schema` → `doc`；`ApiSnapshot` 的
/// 文档事实收成单布尔 `doc_present: BTreeMap<String, bool>`，`DocFact` / `doc_facts` 零残留。
#[test]
fn 载体事实收成单布尔() {
    let source = include_str!("mod.rs");
    let drafts = source
        .split_once("pub struct BootstrapDrafts {")
        .expect("`BootstrapDrafts` 在案")
        .1
        .split_once("\n}\n")
        .expect("结构体收口")
        .0;
    let schema_pos = drafts.find("pub schema: String").expect("`schema` 字段");
    let doc_pos = drafts.find("pub doc: String").expect("`doc` 字段");
    assert!(
        schema_pos < doc_pos,
        "字段声明序 `schema` → `doc`：{drafts}"
    );

    assert!(
        source.contains("pub doc_present: BTreeMap<String, bool>"),
        "`ApiSnapshot` 的文档事实是单布尔表"
    );
    for retired in ["DocFact", "doc_facts"] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`{retired}` 已随载体事实收面退役"
        );
    }
}

/// 异常：元素 FQN 不存在 / 空串 / 含 emoji → `Err(ApiError::Element(..))`，零 panic。
#[test]
fn bootstrap元素面异常() {
    let temp = TempDir::new("bootstrap-element-errors");
    let fqn = "App.Core.Alpha";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\npath = [\"src/alpha/\"]\n"
    ));
    temp.write("src/alpha/src/lib.rs", "pub fn a() {}\n");

    for candidate in ["App.Nope", "", "App.Nope.🎯"] {
        match bootstrap(temp.root(), candidate) {
            Err(ApiError::Element(message)) => {
                assert!(!message.is_empty(), "错误文案非空（{candidate:?}）");
            }
            other => panic!("{candidate:?} 应报 Element 错误，实际：{other:?}"),
        }
    }
}

/// 异常（AC-5 / AC-2）：模型可表达的两态失败文案各一句且互不混同——未声明 ⇒
/// 「未声明 `entry`」+ `entry = "none"` 出口；`"none"` ⇒ 「明说无入口」。零「约定候选」
/// 措辞（候选派生整批退役）。形态非法一态在**解析期**即被 `invalidValue` 拦下，故模型面
/// 不可达（见 `entry_state` 的元素面用例）。
#[test]
fn bootstrap两态失败文案() {
    let temp = TempDir::new("bootstrap-entry-states");
    let absent = "App.Core.AbsentDir";
    let disabled = "App.Core.DisabledDir";
    temp.write_model(&format!(
        "[element.\"{absent}\"]
kind = \"module\"
         path = [\"crates/core/absent/\"]

         [element.\"{disabled}\"]
kind = \"module\"
         entry = \"none\"
path = [\"crates/core/disabled/\"]
"
    ));

    let cases = [(absent, "未声明 `entry`"), (disabled, "明说无入口")];
    for (fqn, needle) in cases {
        match bootstrap(temp.root(), fqn) {
            Err(ApiError::Element(message)) => {
                assert!(
                    message.contains(needle),
                    "{fqn} 的文案含三态理由 {needle}：{message}"
                );
                assert!(
                    message.contains("无可用入口") && message.contains("无法起草接口定义"),
                    "{fqn}：文案点名「无可用入口」并收口到起草面：{message}"
                );
                assert!(
                    !message.contains("约定候选") && !message.contains("补约定入口"),
                    "{fqn}：MUST NOT 再列约定候选：{message}"
                );
            }
            other => panic!("{fqn} 应报 Element 错误，实际：{other:?}"),
        }
    }
}

/// 异常（AC-2）：`EntryProblem` 恰两值——模型面只能表达 `NotOnDisk`（形态非法在解析期即
/// 被拦下），故这里两侧分工：模型面校验「不在盘上」措辞；元素面（`entry_state`）校验
/// `Malformed` 措辞。越界 / 重复两成因已搬装载期停摆，本面零分支。
#[test]
fn bootstrap入口不在盘与元素面形态非法文案可判() {
    let temp = TempDir::new("bootstrap-entry-problems");
    temp.write_model(
        "[element.\"App.Core.NotOnDisk\"]
kind = \"module\"
         entry = \"src/alpha/missing.rs\"
path = [\"src/alpha/\"]
",
    );
    temp.write(
        "src/alpha/src/lib.rs",
        "pub fn a() {}
",
    );

    match bootstrap(temp.root(), "App.Core.NotOnDisk") {
        Err(ApiError::Element(message)) => {
            assert!(
                message.contains("不在盘上"),
                "文案带 NotOnDisk 理由措辞：{message}"
            );
            assert!(
                message.contains("无可用入口"),
                "文案点名「无可用入口」：{message}"
            );
        }
        other => panic!("App.Core.NotOnDisk 应报 Element 错误，实际：{other:?}"),
    }

    // 元素面：形态非法（解析期拦下的那一态）由 `entry_state` 判 `Malformed`
    let malformed = with_entry("App.Core.Malformed", &["src/alpha/"], "/abs/x.rs");
    match paths::entry_state(temp.root(), &malformed) {
        paths::EntryState::Invalid(paths::EntryProblem::Malformed { entry }) => {
            assert_eq!(entry, "/abs/x.rs", "原样入载荷（契约先行合法）");
        }
        other => panic!("形态非法应判 Malformed，实际：{other:?}"),
    }
    assert!(
        super::entry_problem_reason(&paths::EntryProblem::Malformed {
            entry: "/abs/x.rs".to_owned()
        })
        .contains("形态非法"),
        "`entry_problem_reason` 对 Malformed 给形态理由"
    );
}

// ---------------------------------------------------------------------------
// api_ref：双层投影口径
// ---------------------------------------------------------------------------

/// 正向（D-11）：三路径**各自按自身在盘事实**出线——文档与接口都在盘 ⇒ 两条路径都出，
/// 生成物路径是入口的函数（即便 `.i.rs` 尚未生成也给路径串）；`status` 只认接口文件。
#[test]
fn api_ref_declared三路径() {
    let temp = TempDir::new("api-ref-declared");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    // 生成物路径是**入口**的函数：入口落盘后投影才给 `generatedPath`
    temp.write("crates/infra/archi/src/lib.rs", "pub fn f() {}\n");

    let reference = api_ref(temp.root(), fqn);
    assert_eq!(
        reference.status,
        ApiStatus::Declared,
        "schema 在盘 → declared"
    );

    let contract_path = reference.contract_path.expect("文档路径应有");
    assert!(
        contract_path.ends_with(".md"),
        "文档路径以 .md 结尾：{contract_path}"
    );
    assert!(
        !contract_path.starts_with("./"),
        "零前导 ./：{contract_path}"
    );
    assert!(!contract_path.contains('\\'), "POSIX 分隔：{contract_path}");

    let schema_path = reference.schema_path.expect("接口路径应有");
    assert!(
        schema_path.ends_with(".schema.json"),
        "接口路径形态：{schema_path}"
    );

    let generated_path = reference.generated_path.expect("生成物路径应有");
    assert!(
        generated_path.ends_with(".i.rs"),
        "Rust 元素的生成物以 .i.rs 结尾：{generated_path}"
    );

    assert!(
        temp.root().join(&schema_path).is_file(),
        "接口路径对应盘上文件（在盘才出线）"
    );
    assert!(
        !temp.root().join(&generated_path).exists(),
        "生成物尚未生成但路径已给（记录应生成物）"
    );
}

/// 边界（AC-10 / D22）：同一 root + fqn 下「按模型自取元素」与「调用方直接给元素」两分支
/// 逐字段相等；`path` 空且 md 在案 → `generated_path = None` 而契约 / schema 路径仍 `Some`。
#[test]
fn api_ref两形态同源() {
    let temp = TempDir::new("api-ref-two-forms");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    temp.write("crates/infra/archi/src/lib.rs", "pub fn f() {}\n");

    let from_model = api_ref(temp.root(), fqn);
    let caller = with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    );
    let direct = super::api_ref_of(temp.root(), &caller);
    assert_eq!(from_model, direct, "两形态同源（投影语义不得变形）");

    // 容器元素（`path` 空）但 md 在案
    let container_fqn = "App.Backend.Infra";
    temp.write_pair(container_fqn);
    let container_element = element(container_fqn, &[]);
    let container = super::api_ref_of(temp.root(), &container_element);
    assert_eq!(container.status, ApiStatus::Declared);
    assert!(container.generated_path.is_none(), "容器元素无生成物路径");
    assert!(container.contract_path.is_some(), "md 存在即可枚举契约");
    assert!(container.schema_path.is_some(), "schema 路径同源给出");
}

/// 边界（`ref_projection` 的两态合一）：元素缺席（模型里没有该 FQN）与模型结构错
/// （元素表退化为空）⇒ 契约 / schema 事实**仍报**（`status = declared`、两路径 `Some`），
/// 生成物路径退 `None`——投影层只报文件事实，MUST NOT 为凑生成物路径构造占位元素。
#[test]
fn api_ref元素缺席仍报契约事实() {
    let absent_fqn = "App.Core.Ghost";
    let declared_fqn = "App.Core.Alpha";

    // ① 元素缺席：模型只声明另一元素（其入口落盘 ⇒ 模型可读、正常面不受影响）
    let temp = TempDir::new("api-ref-element-absent");
    temp.write_model(&format!(
        "[element.\"{declared_fqn}\"]\nkind = \"module\"\n\
         entry = \"src/alpha/src/lib.rs\"\npath = [\"src/alpha/\"]\n"
    ));
    temp.write(
        "src/alpha/src/lib.rs",
        "pub fn a() -> String { String::new() }\n",
    );
    temp.write_pair(absent_fqn);
    temp.write_pair(declared_fqn);

    let absent = api_ref(temp.root(), absent_fqn);
    assert_eq!(
        absent.status,
        ApiStatus::Declared,
        "契约 md 在案 ⇒ declared（判定只看文件事实）"
    );
    assert!(absent.contract_path.is_some(), "契约路径仍报文件事实");
    assert!(absent.schema_path.is_some(), "schema 路径同源给出");
    assert!(
        absent.generated_path.is_none(),
        "元素缺席 ⇒ 无入口 ⇒ 生成物路径 None（不构造占位元素）"
    );

    let declared = api_ref(temp.root(), declared_fqn);
    assert_eq!(
        declared.generated_path.as_deref(),
        Some("src/alpha/src/lib.i.rs"),
        "模型可读面照常（缺席判定不是「模型整体不可读」的副作用）"
    );

    // ② 模型结构错（叶子缺祖先链 ⇒ orphanHierarchy）：元素表为空，文件事实仍报
    let broken = TempDir::new("api-ref-broken-model");
    broken.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        &format!(
            "[element.\"{absent_fqn}\"]\nkind = \"module\"\n\
             entry = \"src/ghost/src/lib.rs\"\npath = [\"src/ghost/\"]\n"
        ),
    );
    broken.write(
        "src/ghost/src/lib.rs",
        "pub fn ghost() -> String { String::new() }\n",
    );
    broken.write_pair(absent_fqn);

    let stopped = api_ref(broken.root(), absent_fqn);
    assert_eq!(
        stopped.status,
        ApiStatus::Declared,
        "结构错时元素表为空 ⇒ 走「元素缺席」同一分支（零 panic、零错误面）"
    );
    assert!(stopped.contract_path.is_some(), "契约路径仍报");
    assert!(stopped.schema_path.is_some(), "schema 路径仍报");
    assert!(
        stopped.generated_path.is_none(),
        "结构错 ⇒ 无元素 ⇒ 无入口 ⇒ 生成物路径 None"
    );
}

/// 边界：md 缺席 → `status == None` 且三路径全 `None`；单段 FQN（`App`）→ 落契约目录根，
/// 路径可判。
#[test]
fn api_ref为none时三路径全空() {
    let temp = TempDir::new("api-ref-none");
    temp.write_model("[element.\"App.Core.Agent\"]\nkind = \"module\"\npath = [\"src/agent/\"]\n");

    let reference = api_ref(temp.root(), "App.Core.Agent");
    assert_eq!(reference.status, ApiStatus::None, "md 缺席 → none");
    assert!(reference.contract_path.is_none(), "契约路径 None");
    assert!(reference.schema_path.is_none(), "schema 路径 None");
    assert!(reference.generated_path.is_none(), "生成物路径 None");

    // 单段 FQN：落契约目录根（无分层段）
    let single = paths::contract_path(temp.root(), "App").expect("单段 FQN 仍合法");
    assert_eq!(
        single.parent(),
        Some(paths::directory(temp.root()).as_path()),
        "单段 FQN 落契约目录根：{single:?}"
    );
    let app = element("App", &[]);
    let reference = super::api_ref_of(temp.root(), &app);
    assert_eq!(reference.status, ApiStatus::None);
}

/// 边界（AC-10 / D22）：`api_ref_of` 的元素形态边界——生成物路径只由 **`entry`** 派生，
/// 与 `path` 条目数无关：多段 `path` 与单段结果逐字相等；`path` 与 `entry` 指向不同目录时，
/// 契约 / schema 仍按 FQN 派生、生成物仍跟入口走（各自单点，不互相污染）。
#[test]
fn api_ref_of元素形态边界() {
    let temp = TempDir::new("api-ref-of-edges");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write("crates/infra/archi/src/lib.rs", "pub fn f() {}\n");

    let single_element = with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    );
    let single = super::api_ref_of(temp.root(), &single_element);
    let multi_element = with_entry(
        fqn,
        &["crates/infra/archi/", "crates/infra/archi/src/"],
        "crates/infra/archi/src/lib.rs",
    );
    let multi = super::api_ref_of(temp.root(), &multi_element);
    assert_eq!(single, multi, "多段 `path` 不改变投影，结果逐字相等");

    // `path` 与 `entry` 不重合：文档 / 接口按 FQN，生成物按入口
    let conflicting_element = with_entry(
        fqn,
        &["crates/core/other/"],
        "crates/infra/archi/src/lib.rs",
    );
    let conflicting = super::api_ref_of(temp.root(), &conflicting_element);
    assert_eq!(
        conflicting.status, single.status,
        "文档在案判定只看 FQN 派生的契约路径"
    );
    assert_eq!(
        conflicting.contract_path, single.contract_path,
        "契约路径按 FQN 派生（不受 path 影响）"
    );
    assert_eq!(
        conflicting.schema_path, single.schema_path,
        "schema 路径按 FQN 派生"
    );
    assert_eq!(
        conflicting.generated_path, single.generated_path,
        "生成物路径按入口派生（`path` 不参与）"
    );
    assert_eq!(
        single.generated_path.as_deref(),
        Some("crates/infra/archi/src/lib.i.rs"),
        "生成物路径是入口的单值函数"
    );
}

/// 边界（test-design:182 逐值）：`api_ref_of` 的入口两态退化——`Absent`（目录型根四候选
/// 全不落盘）与 `Invalid`（形态非法 / 声明值不在盘）都退 `generated_path = None`，契约与
/// schema 仍按文件事实报（`status = declared`）；盘上既有的 `src/lib.rs` 不把 `Invalid`
/// 复位成「有入口」（零占位元素、零回写模型字段）。
#[test]
fn api_ref_of入口缺席与非法均无生成物路径() {
    let temp = TempDir::new("api-ref-of-entry-states");
    let absent_fqn = "App.Core.Absent";
    let malformed_fqn = "App.Core.Malformed";
    let not_on_disk_fqn = "App.Core.Missing";
    for fqn in [absent_fqn, malformed_fqn, not_on_disk_fqn] {
        temp.write_pair(fqn);
    }
    // `Absent` 侧：未声明 `entry` ⇒ 无落点；`Invalid` 侧：同目录 `src/lib.rs` 在盘，
    // 但两条 `Invalid`（形态非法 / 声明值不在盘）都不受它影响
    temp.write(
        "src/missing/src/lib.rs",
        "pub fn m() -> String { String::new() }\n",
    );

    let absent = element(absent_fqn, &["src/absent/"]);
    let reference = super::api_ref_of(temp.root(), &absent);
    assert_eq!(
        reference.generated_path, None,
        "入口 Absent ⇒ 生成物路径 None（不构造占位元素）"
    );
    assert_eq!(
        reference.status,
        ApiStatus::Declared,
        "生成物缺席不改契约事实（md 在案 ⇒ declared）"
    );
    assert!(reference.contract_path.is_some(), "契约路径仍报文件事实");
    assert!(reference.schema_path.is_some(), "schema 路径同源给出");

    let mut malformed = element(malformed_fqn, &["src/malformed/"]);
    malformed.entry = Some("/abs/x.rs".to_owned());
    let reference = super::api_ref_of(temp.root(), &malformed);
    assert_eq!(
        reference.generated_path, None,
        "入口形态非法（Malformed）⇒ 生成物路径 None"
    );
    assert_eq!(
        reference.status,
        ApiStatus::Declared,
        "契约事实不受判据理由影响"
    );

    let mut not_on_disk = element(not_on_disk_fqn, &["src/missing/"]);
    not_on_disk.entry = Some("src/missing/ghost.rs".to_owned());
    let reference = super::api_ref_of(temp.root(), &not_on_disk);
    assert_eq!(
        reference.generated_path, None,
        "声明值不在盘（NotOnDisk）⇒ 生成物路径 None（同目录 src/lib.rs 在盘也不回落）"
    );
    assert_eq!(
        reference.status,
        ApiStatus::Declared,
        "契约事实仍按文件事实报"
    );
}

/// 异常（AC-10）：投影只读**传入元素自身**——传入元素的 `entry` 是落点的唯一来源，别的
/// 元素的入口不参与；元素不在模型里时契约 / schema 仍按该元素 FQN 派生。
#[test]
fn api_ref_of元素与表不同源互不污染() {
    let temp = TempDir::new("api-ref-of-foreign-element");
    let ghost_fqn = "App.Core.Ghost";
    let shared_fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(ghost_fqn);
    temp.write_pair(shared_fqn);
    temp.write(
        "src/ghost/src/lib.rs",
        "pub fn g() -> String { String::new() }\n",
    );
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    temp.write(
        "crates/core/other/src/lib.rs",
        "pub fn o() -> String { String::new() }\n",
    );

    // ① 传入元素不在模型里：契约与 schema 按 `element.fqn` 派生、生成物按它自己的入口
    let ghost = with_entry(ghost_fqn, &["src/ghost/"], "src/ghost/src/lib.rs");
    let reference = super::api_ref_of(temp.root(), &ghost);
    assert_eq!(
        reference.generated_path.as_deref(),
        Some("src/ghost/src/lib.i.rs"),
        "生成物按传入元素的入口派生"
    );
    assert_ne!(
        reference.generated_path.as_deref(),
        Some("crates/core/other/src/lib.i.rs"),
        "别的元素的入口 MUST NOT 泄漏到传入元素的投影"
    );
    assert_eq!(
        reference.status,
        ApiStatus::Declared,
        "契约按 element.fqn 派生"
    );
    assert!(
        reference
            .contract_path
            .as_deref()
            .is_some_and(|path| path.contains("App/Core/Ghost")),
        "契约路径按传入元素 FQN 派生：{:?}",
        reference.contract_path
    );

    // ② 落点只由本元素入口派生（零跨元素裁决）
    let passed = with_entry(
        shared_fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    );
    let reference = super::api_ref_of(temp.root(), &passed);
    assert_eq!(
        reference.generated_path.as_deref(),
        Some("crates/infra/archi/src/lib.i.rs"),
        "生成物按传入元素入口派生"
    );
    assert_ne!(
        reference.generated_path.as_deref(),
        Some("crates/core/other/src/lib.i.rs"),
        "别的入口不参与本元素的落点派生"
    );
    let by_fqn = api_ref(temp.root(), shared_fqn);
    assert_eq!(
        reference.contract_path, by_fqn.contract_path,
        "契约路径按 FQN 派生（与元素形态同源）"
    );
    assert_eq!(
        reference.schema_path, by_fqn.schema_path,
        "schema 路径按 FQN 派生（与元素形态同源）"
    );
}

// ---------------------------------------------------------------------------
// 装配层辅助口径
// ---------------------------------------------------------------------------

/// 边界（D29）：`render_all` 输出的 `.i.rs` 是 `rustfmt` 正常形、`.i.ts` 一律单引号（判据
/// 以「零尾随空白 + 无 tab + 单引号数组」表达，不 spawn 格式化器）。
#[test]
fn render_all生成物为格式化器形态() {
    let temp = TempDir::new("render-all-format");
    temp.write_model(
        "[element.\"App.Backend.Infra.ArchiRuntime\"]\n\
         kind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n",
    );
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert_eq!(files.len(), 1, "夹具恰一份 `.i.rs`：{files:?}");

    for file in &files {
        for line in file.content.lines() {
            assert_eq!(
                line,
                line.trim_end(),
                "零尾随空白（{:?}）：{line:?}",
                file.path
            );
            assert!(
                !line.contains('\t'),
                "零 tab 缩进（{:?}）：{line:?}",
                file.path
            );
        }
        assert!(
            file.content.ends_with('\n'),
            "末尾以换行收束：{:?}",
            file.path
        );
    }
}

/// 边界：`meta()` 三常量稳定（`tool_version` = 编译期常量、摘要 `sha256:<64 hex>` 且与
/// **独立重算** `common.json` 的 `sha256` 逐字相等、短形恰 12 位十六进制、方言常量 =
/// draft 2020-12）。
#[test]
fn meta三常量形态() {
    use sha2::{Digest, Sha256};

    let meta = meta();
    assert_eq!(meta.tool_version, env!("CARGO_PKG_VERSION"));
    assert!(meta.common_digest.starts_with("sha256:"), "摘要带算法前缀");

    // 独立对 common.json 原文重算 sha256（期望值不从被测函数取）
    let mut hasher = Sha256::new();
    hasher.update(super::COMMON_JSON.as_bytes());
    let expected: String = format!(
        "sha256:{}",
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    assert_eq!(
        meta.common_digest, expected,
        "摘要与独立重算的 common.json sha256 逐字相等"
    );
    assert_eq!(
        meta.common_digest.len(),
        "sha256:".len() + 64,
        "sha256 十六进制 64 位"
    );

    let short = super::short_digest(&meta.common_digest);
    let hex = short
        .split_once(':')
        .map(|(_, hex)| hex)
        .expect("短形保留算法前缀");
    assert_eq!(hex.len(), 12, "短形恰 12 位：{short}");
    assert!(
        hex.chars().all(|character| character.is_ascii_hexdigit()),
        "短形为十六进制串：{short}"
    );

    assert_eq!(
        meta.schema_uri,
        "https://json-schema.org/draft/2020-12/schema"
    );
}

#[test]
fn meta幂等且三处产出物载元一致() {
    let first = meta();
    let second = meta();
    assert_eq!(first, second, "同载元即同生成物（幂等）");
    assert_eq!(first.tool_version, second.tool_version);
    assert_eq!(first.common_digest, second.common_digest);
    assert_eq!(first.schema_uri, second.schema_uri);

    let temp = TempDir::new("meta-shares");
    temp.write_model(
        "[element.\"App.Backend.Infra.ArchiRuntime\"]\n\
         kind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n",
    );
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    let version_line = format!("archi-api {}", env!("CARGO_PKG_VERSION"));
    let digest = meta().common_digest;
    let (algorithm, hex) = digest.split_once(':').expect("摘要含算法前缀");
    let short = format!("{algorithm}:{}", &hex[..12]);

    // 接口文件是**手写真相**，不在应生成集（让它进来等于每次 generate 覆写手写内容）
    assert!(
        !files
            .iter()
            .any(|file| file.path == paths::schema_path(temp.root(), fqn).expect("合法 FQN")),
        "`.schema.json` 零生成（两类生成物之外）"
    );

    let generated = paths::generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    let module_file = files
        .iter()
        .find(|file| file.path == generated)
        .expect(".i.rs 在案");

    {
        let (label, text) = (".i.rs", &module_file.content);
        assert!(
            text.contains(&version_line),
            "{label} 含同一工具版本行：\n{text}"
        );
        assert!(
            text.contains(&short),
            "{label} 含同一摘要短串 `{short}`：\n{text}"
        );
    }
}

/// 异常（AC-12）：`meta()` 纯计算零 IO 零 spawn——调用前后 tempdir 全量字节快照相等；
/// 源码自证 `meta` 体内零 `fs::` / `read_to_string` / `std::process`（`common.json` 经
/// `include_str!` 编译期内嵌，不是运行期读盘）。
#[test]
fn meta零io零spawn() {
    let temp = TempDir::new("meta-no-io");
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        "# 模型占位\n",
    );
    temp.write(".dev-team/architecture/graph/02-extra.toml", "# 模型占位\n");
    temp.write_pair("App.Core.Alpha");

    let before = temp.snapshot();
    let meta = meta();
    assert!(!meta.tool_version.is_empty());
    assert_eq!(
        temp.snapshot(),
        before,
        "meta() 调用前后字节快照相等（零 IO）"
    );

    let source = include_str!("mod.rs");
    // 函数体取「`pub fn meta` 起、到下一个 `pub fn` 之前」的窗口（不依赖行尾形态）
    let body = source
        .split_once("pub fn meta() -> ApiMeta {")
        .expect("meta 函数在案")
        .1
        .split_once("pub fn check(")
        .expect("紧随其后的下一个函数")
        .0;
    for forbidden in ["fs::", "read_to_string", "std::process", "Command::new"] {
        assert!(
            !body.contains(forbidden),
            "meta 体内零 `{forbidden}`（纯计算、零 spawn）：\n{body}"
        );
    }
    assert!(
        source.contains("include_str!(\"common.json\")"),
        "映射规则资产经 include_str! 编译期内嵌（不是运行期读盘）"
    );
    assert!(
        body.contains("Sha256") && body.contains("env!(\"CARGO_PKG_VERSION\")"),
        "载元由编译期常量 + sha2 摘要算出：\n{body}"
    );
}

/// 边界（D36 ⑤ 单点抽取）：`ref_name` 把任何 `$ref` 形态归一成**类型名**——同文件
/// `#/$defs/<名>` 与外部文件 `<相对前缀><叶段>.schema.json#/$defs/<名>` 都取 `$defs`
/// 之后那一段；无 `$defs` 片段时退化为路径末段；空串原样返回（不 panic）。
///
/// 该函数是 `check`（签名归一）与 `emit::{rust, ts}`（类型映射）的**唯一**切分点，
/// 故三处消费面在此两侧对拍：同一 `$ref` 在判据面与渲染面得到同一名字。
#[test]
fn ref_name归一类型名单点() {
    let same_file = "#/$defs/AgentInput";
    let external = "../Core/Agent.schema.json#/$defs/AgentInput";
    assert_eq!(super::ref_name(same_file), "AgentInput");
    assert_eq!(super::ref_name(external), "AgentInput", "外部形态取末段");
    assert_eq!(
        super::ref_name(same_file),
        super::ref_name(external),
        "两种形态归一为同一名字（同一单点）"
    );

    // 无 `$defs` 片段 → 路径末段；单段串原样；空串不 panic
    assert_eq!(super::ref_name("a/b/c"), "c");
    assert_eq!(super::ref_name("Plain"), "Plain");
    assert_eq!(super::ref_name(""), "");

    // 源码自证：`rsplit_once(DEFS_FRAGMENT)` 恰一处（禁第二份切分）
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("rsplit_once(DEFS_FRAGMENT)").count(),
        1,
        "`$ref` → 名字的切分点单点"
    );
    assert_eq!(
        source.matches("pub(crate) fn ref_name").count(),
        1,
        "定义恰一处"
    );
    for (file, text) in [
        ("check.rs", include_str!("check.rs")),
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
        assert_eq!(
            text.matches("fn ref_name").count(),
            0,
            "{file} 零本地 `ref_name` 定义（只引用单点）"
        );
        assert!(
            !text.contains("rsplit_once(DEFS_FRAGMENT)") && !text.contains("\"#/$defs/\""),
            "{file} 零第二份 `$defs` 切分"
        );
    }
}

/// 边界（D36 ⑤ 单点抽取）：`reexport_target` 只对**外部文件引用**返回目标元素 FQN；
/// 目标由「本元素分层目录 + 相对前缀」解出（文件名只剩叶段）。同文件引用
/// （`#/$defs/<名>`）、无 `.schema.json` 后缀、无 `#` 片段、越界 / 带点的段、空串 →
/// `None`（同文件条目不是透传，零猜测）。
#[test]
fn reexport_target只认外部文件引用() {
    const FROM: &str = "App.Backend.Core.Foundation";
    assert_eq!(
        super::reexport_target(FROM, "../Core/Agent.schema.json#/$defs/AgentInput"),
        Some("App.Backend.Core.Agent".to_owned()),
        "同层跨子树：相对前缀解出目标 FQN"
    );
    assert_eq!(
        super::reexport_target(FROM, "../Infra/ArchiRuntime.schema.json#/$defs/X"),
        Some("App.Backend.Infra.ArchiRuntime".to_owned()),
        "兄弟层目标同式"
    );
    for reference in [
        "#/$defs/AgentInput",
        "../Core/Agent#/$defs/AgentInput",
        "../Core/Agent.schema.json",
        "../../../../Agent.schema.json#/$defs/AgentInput",
        "../Core/Agent.Input.schema.json#/$defs/AgentInput",
        "",
    ] {
        assert_eq!(
            super::reexport_target(FROM, reference),
            None,
            "非外部文件引用 → None：{reference:?}"
        );
    }

    // 源码自证：后缀剥法单点在 `paths::schema_stem`（`schema_fqn` / `ref_target` 共用）
    let paths_source = include_str!("paths.rs");
    assert_eq!(
        paths_source
            .matches("strip_suffix(SCHEMA_FILE_SUFFIX)")
            .count(),
        1,
        "后缀剥法单点（`paths::schema_stem`）"
    );
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("paths::ref_target(").count(),
        1,
        "`mod.rs` 经 `paths::ref_target` 反查（零自写后缀切分）"
    );
    assert!(!source.contains("strip_suffix("), "`mod.rs` 内零后缀切分");
    for (file, text) in [
        ("check.rs", include_str!("check.rs")),
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
        assert!(
            !text.contains("strip_suffix(\".schema.json\")"),
            "{file} 零第二份后缀切分"
        );
    }
}

/// 边界（D36 ⑤ 单点抽取）：`kind_of` 的六值词表与 JSON 值的六个变体一一对应——
/// 契约解析与 schema 装配共用同一份词表（错误文案里的「实际为 X」由此而来）；
/// 非 JSON 值不可表达，故词表封闭即完备。
#[test]
fn kind_of六值词表() {
    use serde_json::json;

    let cases = [
        (json!(null), "null"),
        (json!(true), "布尔"),
        (json!(1), "数字"),
        (json!("s"), "字符串"),
        (json!([]), "数组"),
        (json!({}), "对象"),
    ];
    assert_eq!(cases.len(), 6, "JSON 六变体全覆盖");
    for (value, expected) in cases {
        assert_eq!(super::kind_of(&value), expected, "值 {value} 的类型名");
    }

    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub(crate) fn kind_of").count(),
        1,
        "定义恰一处"
    );
    for (file, text) in [
        ("contract.rs", include_str!("contract.rs")),
        ("schema.rs", include_str!("schema.rs")),
    ] {
        assert!(
            !text.contains("fn kind_of"),
            "{file} 内零本地 `kind_of` 副本（只经 `use super::…` 引用单点）"
        );
        assert!(
            text.contains("kind_of("),
            "{file} 确有引用（词表不在此处复制）"
        );
        assert!(
            !text.contains("Value::Null => \"null\""),
            "{file} 零第二份词表"
        );
    }
}

/// 边界：`short_digest` 短形单点（`sha256:<hex>` → 前 12 位；无前缀形态取前 12 字符）。
#[test]
fn short_digest短形() {
    let digest = "sha256:0123456789abcdef0123456789abcdef";
    assert_eq!(super::short_digest(digest), "sha256:0123456789ab");
    assert_eq!(super::short_digest("0123456789abcdef"), "0123456789ab");
}

/// 正向（**D55 / AC-33 ①**）：`display` 剥 `root` 前缀、`\` 归一为 `/`、剥前导 `./`；
/// `strip_prefix` 失败即 `unwrap_or(path)`（不 panic、不造相对化）。
#[test]
fn display路径归一语义() {
    let root = Path::new("/ws");
    assert_eq!(
        super::display(root, &root.join("a/b")),
        "a/b",
        "剥 root 前缀（repo 相对 POSIX 串）"
    );
    assert_eq!(
        super::display(root, Path::new(r"/ws/a\b")),
        "a/b",
        "Windows 分隔符归一为 `/`"
    );
    assert_eq!(
        super::display(root, Path::new("/ws/./a/b.md")),
        "a/b.md",
        "前导 `./` 剥净"
    );
    assert_eq!(
        super::display(root, Path::new("/other/a.md")),
        "/other/a.md",
        "root 外路径原样（不造相对化、不 panic）"
    );
}

/// 边界（str 边界）：`path == root` → 空串；`root` 为 `/` 或 `""` → 结果可判、不越界
/// 切片；非 ASCII / emoji / 尾斜杠 → 原样保留（零归一化）；超长路径不 panic。
#[test]
fn display边界值() {
    let root = Path::new("/ws");
    assert_eq!(super::display(root, root), "", "path == root → 空串");
    assert_eq!(
        super::display(Path::new("/"), Path::new("/a/b")),
        "a/b",
        "root = `/` 可判"
    );
    assert_eq!(
        super::display(Path::new(""), Path::new("/a/b")),
        "/a/b",
        "root = 空串可判（不越界切片）"
    );
    assert_eq!(
        super::display(Path::new("/other"), Path::new("x/🎯/中文/")),
        "x/🎯/中文/",
        "非 ASCII / emoji / 尾斜杠原样保留（零归一化）"
    );
    let long = format!("/other/{}", "a".repeat(1200));
    assert_eq!(
        super::display(Path::new("/ws"), Path::new(&long)),
        long.replace('\\', "/"),
        "超长路径不 panic"
    );
}

/// 源码自证（**D2 / D11** 路径归一单点）：`api/mod.rs` 内 `pub fn display` 恰 1
/// （不再是 `pub(crate)`）；`lib.rs` 的 `pub use api::display` 成行恰 1（分组块会令判据
/// 恒 0）；跨 crate 消费方（`archi-runtime`）经本单点取 repo 相对串，本 crate 零第二份
/// 归一实现；`short_digest` 仍 `pub(crate)`（不扩大出口面）。
#[test]
fn display单点面() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub fn display").count(),
        1,
        "`display` 是 `pub`（D55 的跨 crate 单点）"
    );
    assert_eq!(
        source.matches("pub(crate) fn display").count(),
        0,
        "不再是 `pub(crate)`"
    );
    let lib = include_str!("../lib.rs");
    assert_eq!(
        lib.matches("pub use api::display").count(),
        1,
        "crate 根出口 `pub use api::display` 成行恰 1（分组块会让判据恒 0）"
    );
    assert_eq!(
        source.matches("pub(crate) fn short_digest").count(),
        1,
        "`short_digest` 仍 `pub(crate)`（不随 D55 扩大出口面）"
    );
}

/// 边界：`validate_schema` 的整链（九道闸 + 投影）在试点形态上通过（跨模块组合用例挂靠
/// 本节）；同一份文本经 `validate_schema` 后 `Contract` 的四段与 `$id` 逐字可读。
#[test]
fn 整链路装配通过() {
    let contract =
        super::schema::validate_schema(FQN_PILOT, &pilot_schema(FQN_PILOT)).expect("校验应成功");
    assert_eq!(contract.fqn, FQN_PILOT);
    assert_eq!(contract.title, FQN_PILOT);
    assert_eq!(
        contract.file,
        paths::schema_rel(FQN_PILOT).expect("试点 FQN 合法"),
        "`Contract.file` 取接口文件的 repo 相对路径（装载期再覆写为实际路径）"
    );
    assert_eq!(contract.ops.len(), 1, "一个操作（`file_stem`）");
    assert_eq!(contract.ops[0].id, "file_stem");
    assert_eq!(
        contract.ops[0].line, 0,
        "接口定义无条目级行号（位置未知口径）"
    );
    assert!(
        contract.ops[0].signature.get("description").is_none(),
        "投影丢弃 `description`"
    );
    assert_eq!(contract.types.len(), 1, "一个本地类型（`LocalArchiCheck`）");
    assert!(contract.reexports.is_empty(), "零透传");
}

/// 试点 FQN（整链用例）。
const FQN_PILOT: &str = "App.Backend.Infra.ArchiRuntime";

// ---------------------------------------------------------------------------
// 装配面的五参单形（D46 / AC-24 ③）与关键字目标的拒绝（D48 / D50 / AC-27）
// ---------------------------------------------------------------------------

/// 边界（**D46 / AC-24 ③** 源码自证）：`render_all` 只经 `emit::render_target` 分派——
/// 本文件内 `emit::{rust,ts}::render` **零直连**；`render_target(` 的实参形态为五元且
/// `target` 在首位、解析表在末位（与 `emit/mod.rs` 的签名一致，MUST NOT 主张与渲染器同序）。
#[test]
fn render_all按五参单形调render_target() {
    let source = include_str!("mod.rs");
    for direct in ["rust::render(", "ts::render("] {
        assert!(
            !source.contains(direct),
            "本文件零 `{direct}` 直连（批量入口只经 `render_target`）"
        );
    }
    assert_eq!(
        source.matches("emit::render_target(").count(),
        1,
        "`emit::render_target(` 恰 1 处调用（唯一分派入口）"
    );

    // 实参形态：`&target, contract, schema_value, &meta, &snapshot.schemas`
    // （`target` 首位、FQN → 接口原文的只读解析表末位，五元）
    let start = source.find("emit::render_target(").expect("分派调用在案");
    let call = &source[start..];
    let end = call.find(')').expect("调用收尾");
    let call = &call[..end];
    let arguments = [
        "&target",
        "contract",
        "schema_value",
        "&meta",
        "&snapshot.schemas",
    ];
    for (index, argument) in arguments.iter().enumerate() {
        assert!(
            call.contains(argument),
            "第 {} 个实参 `{argument}` 在案：{call}",
            index + 1
        );
    }
    let order: Vec<usize> = arguments
        .iter()
        .map(|argument| call.find(argument).expect("实参在案"))
        .collect();
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "实参序为 `(target, contract, schema, meta, schemas)`（`target` 首位、解析表末位）：{call}"
    );
}

/// 异常（**D48 / D50 / AC-27**）：透传目标的元素根末段是 Rust 关键字（`loop`）⇒ 该目标
/// **不入** `EmitTarget.modules`，`.i.rs` 产物只含 `// 透传自 <FQN>` 注释而**不含**
/// `pub use`（`crate::loop` 是不可编译文本）；对照合法末段（`foundation`）⇒ 入表且
/// `name` / `module_path` 与 `paths::{module_name, rust_module_path}` 逐字相等。
#[test]
fn render_all拒绝关键字末段的rust透传目标() {
    let temp = TempDir::new("render-all-keyword-target");
    let consumer = "App.Backend.Infra.ArchiRuntime";
    let keyword_target = "App.Backend.Core.Loop";
    let valid_target = "App.Backend.Core.Foundation";
    temp.write_model(&format!(
        "[element.\"{consumer}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n\n\
         [element.\"{keyword_target}\"]\nkind = \"module\"\n\
         path = [\"crates/core/loop/\"]\n\n\
         [element.\"{valid_target}\"]\nkind = \"module\"\n\
         path = [\"crates/core/foundation/\"]\n"
    ));
    temp.write_pair_schema(
        consumer,
        &mirrored_schema_text(
            consumer,
            format!(
                "{}, {}, {}",
                reexport_def(consumer, "Loop", keyword_target),
                reexport_def(consumer, "Base", valid_target),
                r#""Thing": {"type": "object", "properties": {}}"#
            ),
            "",
        ),
    );
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [
        with_entry(
            consumer,
            &["crates/infra/archi/"],
            "crates/infra/archi/src/lib.rs",
        ),
        element(keyword_target, &["crates/core/loop/"]),
        element(valid_target, &["crates/core/foundation/"]),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    let generated = paths::generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    let file = files
        .iter()
        .find(|file| file.path == generated)
        .expect("消费方的 .i.rs 在案");

    // 前提：`loop` 是 Rust 关键字 ⇒ 不是合法模块段
    assert!(
        !paths::is_module_segment("loop"),
        "`loop` 是 Rust 关键字 ⇒ 不是合法模块段（本用例的前提）"
    );
    assert!(
        file.content
            .contains(&format!("// 透传自 {keyword_target}")),
        "关键字末段的目标只留透传注释（FQN 原文）：\n{}",
        file.content
    );
    assert!(
        !file.content.contains("pub use crate::loop"),
        "MUST NOT 产出 `pub use crate::loop::…`（不可编译文本）：\n{}",
        file.content
    );

    // 对照：合法末段入表且两值与 `paths` 单点逐字相等
    let expected_name = paths::module_name("crates/core/foundation/");
    let expected_path = paths::rust_module_path("crates/core/foundation/").expect("合法模块路径");
    assert_eq!(expected_name, "foundation");
    assert_eq!(expected_path, "crate::foundation");
    assert!(
        file.content.contains("pub(crate) use crate::foundation::Base;"),
        "合法末段仍走 `pub(crate) use <module_path>::<name>`（目标为内部 module；闸只拒关键字，不误伤）：\n{}",
        file.content
    );
}

/// 正向（**D58 / AC-34 ①**）：`render_all` 内 `EmitTarget {` 字面量恰 1 处且实参为**四值**
/// `kind` / `form` / `is_public` / `modules`（`path` / `element_root` 零命中）；`path` 与
/// `entry` 保留为**局部变量**并直接进 `GeneratedFile`；行为面：同一快照两次调用逐字段相等。
#[test]
fn render_all的emit_target四值构造() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("EmitTarget {").count(),
        1,
        "`EmitTarget {{` 字面量恰 1 处（`render_all` 的三值构造）"
    );
    let body = source
        .split_once("pub fn render_all(")
        .expect("render_all 在案")
        .1
        .split_once("\n}\n")
        .expect("函数体收口")
        .0;
    for field in [
        "kind,",
        "form,",
        "is_public: element.kind == ElementKind::Package,",
        "modules: module_refs(",
    ] {
        assert!(body.contains(field), "四值构造的 `{field}` 在案：\n{body}");
    }
    // `EmitTarget` 字面量本身只三值（落点 `path` 属 `GeneratedFile`，不在此列）
    let literal = body
        .split_once("let target = EmitTarget {")
        .expect("三值构造字面量在案")
        .1
        .split_once("};")
        .expect("字面量收口")
        .0;
    for removed in ["path:", "element_root"] {
        assert!(
            !literal.contains(removed),
            "`EmitTarget` 的 `{removed}` 已删（D58）：\n{literal}"
        );
    }
    // `entry` / `path` 仍是局部变量（入口解析结果与落点，不成为渲染器入参）
    assert!(
        body.contains("paths::generation_entry(root, element)"),
        "入口由局部变量承接（生成面 `Resolved` 的 `form` / `entry`）：\n{body}"
    );
    assert!(
        body.contains("let Some(path) = paths::generated_path(root, &entry, kind)"),
        "`path` 是局部变量且 `entry` 只作派生入参：\n{body}"
    );
    assert!(
        body.contains("GeneratedFile { path, content }"),
        "`path` 直接进 `GeneratedFile`（不经渲染目标）：\n{body}"
    );

    // 行为面：两次调用逐字段相等（两字段若被产品面读取，删后行为不可能不变）
    let temp = TempDir::new("render-all-three-fields");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let first = render_all(temp.root(), &snapshot).expect("首次渲染");
    let second = render_all(temp.root(), &snapshot).expect("二次渲染");
    assert_eq!(first.len(), 1, "一份 `.i.rs`：{first:?}");
    assert_eq!(first, second, "同一快照两次渲染逐字段相等");
}

/// 边界（**D58** 行为面）：产物文本只随 `kind` / `modules` 变化——`modules` 非空令透传行
/// 出现，specifier 由来源 / 目标入口经 `paths::ts_import_specifier` 派生；`path` /
/// `element_root` / `form` 已不在渲染读取面。
#[test]
fn render_all与emit_target的modules协同() {
    let temp = TempDir::new("render-all-three-fields-coop");
    let consumer = "App.Frontend.Views.Consumer";
    let target = "App.Frontend.Components.Agent.Input";
    let model = format!(
        "[element.\"{consumer}\"]\nkind = \"module\"\n\
         entry = \"views/consumer.tsx\"\n\
         path = [\"views/consumer.tsx\"]\n\n\
         [element.\"{target}\"]\nkind = \"module\"\n\
         entry = \"views/agent/input.ts\"\n\
         path = [\"views/agent/input.ts\"]\n"
    );
    temp.write_model(&model);
    temp.write_pair_schema(
        consumer,
        &mirrored_schema_text(
            consumer,
            format!(
                "{}, {}",
                reexport_def(consumer, "AgentInput", target),
                r#""Thing": {"type": "object", "properties": {}}"#
            ),
            "",
        ),
    );
    temp.write(
        "views/consumer.tsx",
        "export function view(): string { return ''; }\n",
    );

    // 变量一：`modules`（目标元素在模型里且有入口 ⇒ 查表非空 ⇒ 透传行出现）
    let with_target = [
        with_entry(consumer, &["views/consumer.tsx"], "views/consumer.tsx"),
        with_entry(target, &["views/agent/input.ts"], "views/agent/input.ts"),
    ];
    let expected = paths::ts_import_specifier("views/consumer.tsx", "views/agent/input.ts")
        .expect("两端 TS 入口应派生 specifier");
    assert_eq!(expected, "./agent/input.i");
    let snapshot = load_contracts(temp.root(), &with_target).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    let generated = files
        .iter()
        .find(|file| file.path.extension().is_some_and(|ext| ext == "ts"))
        .expect("TS 生成物在案");
    assert!(
        generated.content.contains(&format!("from '{expected}'")),
        "specifier 由来源 / 目标入口单点派生：\n{}",
        generated.content
    );
    assert!(
        generated
            .content
            .contains("export type { AgentInput } from"),
        "`modules` 非空 ⇒ 透传行出现：\n{}",
        generated.content
    );

    // 变量二：`modules`（目标元素不在模型里 ⇒ 查表空 ⇒ 只出注释、不产 specifier）
    //
    // 元素表由 `render_all` 经 `dto::graph_view` 从模型单点取数（入参数组不作数），故换一
    // 棵只声明消费方的树——同一契约、零目标元素。
    let bare_temp = TempDir::new("render-all-three-fields-coop-bare");
    bare_temp.write_model(&format!(
        "[element.\"{consumer}\"]\nkind = \"module\"\n\
         entry = \"views/consumer.tsx\"\n\
         path = [\"views/consumer.tsx\"]\n"
    ));
    bare_temp.write_pair_schema(
        consumer,
        &mirrored_schema_text(
            consumer,
            format!(
                "{}, {}",
                reexport_def(consumer, "AgentInput", target),
                r#""Thing": {"type": "object", "properties": {}}"#
            ),
            "",
        ),
    );
    bare_temp.write(
        "views/consumer.tsx",
        "export function view(): string { return ''; }\n",
    );
    let bare_elements = [with_entry(
        consumer,
        &["views/consumer.tsx"],
        "views/consumer.tsx",
    )];
    let bare = load_contracts(bare_temp.root(), &bare_elements).expect("装载应成功");
    let bare_files = render_all(bare_temp.root(), &bare).expect("渲染应成功");
    let bare_generated = bare_files
        .iter()
        .find(|file| file.path.extension().is_some_and(|ext| ext == "ts"))
        .expect("TS 生成物在案");
    assert!(
        bare_generated
            .content
            .contains(&format!("// 透传自 {target}")),
        "查表为空 ⇒ 只出注释（不退化到 FQN 末段）：\n{}",
        bare_generated.content
    );
    assert!(
        !generated_body(&bare_generated.content).contains(" from '"),
        "查表为空 ⇒ 零 specifier：\n{}",
        bare_generated.content
    );
}

/// 边界（**D60 同口径的出口面射程**，design「修改文件」表 `api/mod.rs` 行）：`api/mod.rs`
/// 的 `pub use` 面**整体归零**——出口面的唯一落点是 crate 根的 `lib.rs` 逐名出口。
///
/// 判据串锚**全串**行首 `pub use `，不是单名复合串：`category_of` 一行删掉之后，单名判据
/// 对「兄弟名被加回」与「分组块形态加回」两类回归均不可见（前者是单一子串、后者连子串都
/// 对不上）⇒ 空转。判据力由本用例的两条注入自证承担（与 `runner_test` 的全串 `pub use`
/// 先例同型）。
#[test]
fn api出口面归零且判据可判红() {
    /// 行首 `pub use ` 计数（`grep -cE '^pub use '` 的等价求值）。
    fn line_start_pub_use(text: &str) -> usize {
        text.lines()
            .filter(|line| line.starts_with("pub use "))
            .count()
    }

    let source = include_str!("mod.rs");
    assert_eq!(
        line_start_pub_use(source),
        0,
        "`api/mod.rs` 零 `pub use`（出口面唯一落点是 crate 根的逐名出口）"
    );

    // 判据力自证 ①：单名形态被加回 ⇒ 本判据必红（旧形态的单名判据只在这一点上重合）
    let reexported = format!("{source}pub use check::category_of;\n");
    assert_eq!(
        line_start_pub_use(&reexported),
        1,
        "单名出口加回即命中（判据非空转）"
    );

    // 判据力自证 ②：分组块形态同样命中（单名复合串锚不上这一形态 ⇒ 全串锚是唯一有效形态）
    let grouped = format!("{source}pub use contract::{{ContractOp, ContractSection}};\n");
    assert_eq!(
        line_start_pub_use(&grouped),
        1,
        "分组块形态同样命中（全串锚的唯一性）"
    );

    // 九名零消费者不在**行首 `use` 声明面**（逐名与分组块两形态皆覆盖；限定路径调用点如
    // `schema::build_schema(` 不是 import 面，正是「走模块路径」的形态本身）
    for removed in [
        "ContractOp",
        "ContractSection",
        "schema_type",
        "signature_of",
        "ApiParam",
        "Position",
        "Visibility",
        "build_schema",
        "verify_defs",
    ] {
        assert!(
            !source
                .lines()
                .any(|line| line.starts_with("use ") && line.contains(removed)),
            "`{removed}` 不在行首 `use` 声明面（零消费者，D60 同口径）"
        );
    }

    // 反面锚：出口面本身没丢，只是搬到了 crate 根——收窄不是缩小可用面
    let lib = include_str!("../lib.rs");
    assert!(
        lib.contains("pub use api::{"),
        "出口面唯一落点在 crate 根（逐名成组的 `pub use api::{{…}}`）"
    );
    assert!(
        lib.contains("pub use api::display"),
        "跨 crate 单点仍由 crate 根出口（D55）"
    );
}

// ---------------------------------------------------------------------------
// 跨语言映射规则资产（D54 / D57）：唯一解析点 + 协议键换算
// ---------------------------------------------------------------------------

#[test]
fn parse_common解析资产为协议名到语言槽位() {
    let rules = super::parse_common(super::COMMON_JSON).expect("真实资产应解析成功");
    assert!(
        rules.is_empty(),
        "规则表本期置空（`{{}}`；机制保留）⇒ 零规则：{:?}",
        rules.keys().collect::<Vec<_>>()
    );
    assert!(
        meta().common.is_empty(),
        "`meta().common` 与唯一解析点同源（同为空表）"
    );

    // 资产仍编译期内嵌 + 内容为空对象
    let source = include_str!("mod.rs");
    assert!(
        source.contains("include_str!(\"common.json\")"),
        "`COMMON_JSON` 仍经 `include_str!` 编译期内嵌"
    );
    let raw: Value = serde_json::from_str(super::COMMON_JSON).expect("common.json 是合法 JSON");
    assert_eq!(
        raw,
        serde_json::json!({}),
        "common.json 内容置空为 `{{}}`（规则表本期无规则）"
    );

    // 派生机制仍在：值位允许集的动态部分读规则表（空表 ⇒ 归零，`outcome` 成表外键）
    let schema_source = include_str!("schema.rs");
    assert!(
        schema_source.contains("fn protocol_value_keys(")
            && schema_source.contains("super::meta()"),
        "`protocol_value_keys` 派生自 `meta().common`（机制保留，零手抄清单）"
    );
}

/// `parse_common` 的四种坏形态各自错误且文案点名键与语言。
#[test]
fn parse_common四类坏形态各自错误并点名() {
    let cases: [(&str, &str, &str); 4] = [
        ("非法 JSON", "{", "不是合法 JSON"),
        ("顶层非对象", "[]", "顶层必须是对象"),
        (
            "缺语言槽位",
            r#"{"Outcome": {"rust": "Result<{}, String>"}}"#,
            "typescript",
        ),
        (
            "槽内零占位符",
            r#"{"Outcome": {"rust": "Result", "typescript": "{}"}}"#,
            "占位符",
        ),
    ];
    for (label, source, expected) in cases {
        let error = super::parse_common(source).expect_err(label);
        assert!(
            matches!(error, ApiError::Contract(_)),
            "{label} 期望 Contract：{error:?}"
        );
        let message = error.message();
        assert!(
            message.contains(expected),
            "{label}：文案应含 `{expected}`，实得：{message}"
        );
        assert!(message.contains("common.json"), "{label}：文案点名资产");
    }
}

/// 缺语言的文案 MUST 点名**具体**那门语言（不写「缺槽位」了事）。
#[test]
fn parse_common缺槽位文案点名该语言() {
    let missing_rust =
        super::parse_common(r#"{"Outcome": {"typescript": "{}"}}"#).expect_err("缺 rust");
    assert!(
        missing_rust.message().contains("rust"),
        "文案点名缺的语言：{}",
        missing_rust.message()
    );
}

/// `protocol_key` 换算单点：资产键（协议名）→ 承载键（小写）。
#[test]
fn protocol_key协议名换承载键() {
    assert_eq!(super::protocol_key("Outcome"), "outcome");
    assert_eq!(super::protocol_key("outcome"), "outcome");
}

#[test]
fn 资产键为协议名字而非小写承载键() {
    let rules = super::parse_common(super::COMMON_JSON).expect("资产应解析成功");
    assert!(
        !rules.contains_key("Outcome"),
        "空表下零规则键（`Outcome` 已随变体退役）"
    );
    assert!(
        !rules.contains_key("outcome"),
        "资产键 MUST NOT 是小写承载键（零规则键）"
    );
    assert!(rules.is_empty(), "规则表零规则");
    assert_eq!(
        super::protocol_key("Outcome"),
        "outcome",
        "协议名 → 承载键的换算单点保留"
    );
    assert_eq!(
        super::protocol_key("outcome"),
        "outcome",
        "小写入参同一换算结果"
    );
}

#[test]
fn meta携带映射表且与解析点同源() {
    use sha2::{Digest, Sha256};

    let meta = meta();
    let parsed = super::parse_common(super::COMMON_JSON).expect("资产应解析成功");
    assert_eq!(
        meta.common, parsed,
        "载元里的规则表与唯一解析点逐项相等（零第二份来源）"
    );
    assert!(meta.common.is_empty(), "规则表本期置空");

    // `common_digest` 随新内容独立重算（`{}` 的 sha256）
    let mut hasher = Sha256::new();
    hasher.update([b'{', b'}', 0x0A]);
    let hex: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        meta.common_digest,
        format!("sha256:{hex}"),
        "摘要与 `{{}}` 的独立重算逐字相等"
    );
}

/// `load_contracts` 复核同一份资产（D54 ②）：形态坏即 `ApiError::Contract`。
#[test]
fn load_contracts的资产复核与解析点共用一函数() {
    let source = include_str!("mod.rs");
    let body = source
        .split_once("pub fn load_contracts(")
        .expect("load_contracts 在案")
        .1
        .split_once("\n}\n")
        .expect("函数体收口")
        .0;
    assert!(
        body.contains("parse_common(COMMON_JSON)?"),
        "装载期以同一 `parse_common` 复核资产形态（静默跳过不允许）：\n{body}"
    );
}

// ---------------------------------------------------------------------------
// artifact_check / findings / gating_findings（本变更新增三出口）
// ---------------------------------------------------------------------------

/// 纳管语料契约源文：1 op `ghost_op`（代码导出集里没有）+ 1 类型。用于驱动一条
/// `apiMissing`（纳管子集的语料前提）。
fn missing_op_schema(fqn: &str) -> String {
    mirrored_schema_text(
        fqn,
        r#""LocalCheck": {"type": "object", "properties": {}}"#,
        r#""ghost_op": { "x-function": {"owner": "LocalCheck", "params": [], "returns": {"type": "string"}} }"#,
    )
}

/// 代码侧源文（`ghost_op` 不在代码导出集 ⇒ 命中 `apiMissing`；`LocalCheck` 类型在案）。
const MISSING_OP_SOURCE: &str = "pub struct LocalCheck;\n";

#[test]
fn artifact_check三列与compare逐列相等() {
    let temp = TempDir::new("artifact-check-eq");
    let touched = "App.Backend.Infra.ArchiRuntime";
    let vanished_fqn = "App.Frontend.Welcome";
    temp.write_model(&format!(
        "[element.\"{touched}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n\n\
         [element.\"{vanished_fqn}\"]\nkind = \"module\"\n\
         entry = \"views/welcome-view.tsx\"\n\
         path = [\"views/welcome-view.tsx\"]\n"
    ));
    temp.write_pair(touched);
    temp.write_pair(vanished_fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    temp.write(
        "views/welcome-view.tsx",
        "export function view(): string { return ''; }\n",
    );
    let expected = super::render::workspace_render(temp.root()).expect("渲染应成功");
    assert_eq!(expected.len(), 2, "两个入口各一份生成物：{expected:?}");
    for file in &expected {
        temp.write_absolute(&file.path, &file.content);
    }
    // 制造三列：改一份 `.i.rs`（不符）/ 删另一份应生成物（缺失）/ 散落一份孤儿 `.i.rs`
    let generated = paths::generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    temp.write_absolute(&generated, "// 被手改的生成物\n");
    let vanished = paths::generated_path(
        temp.root(),
        "views/welcome-view.tsx",
        paths::GeneratedKind::TypeScript,
    )
    .expect("TS 生成物路径");
    std::fs::remove_file(&vanished).expect("删应生成物制造缺失");
    temp.write("src/loose.i.rs", "// 孤儿\n");

    let dto = super::artifact_check(temp.root()).expect("检查即生成预览应成功");
    let diff = super::diff::compare(temp.root()).expect("比对应成功");
    assert_eq!(dto.mismatched, diff.mismatched, "mismatched 逐列相等");
    assert_eq!(dto.orphaned, diff.orphaned, "orphaned 逐列相等");
    assert_eq!(dto.missing, diff.missing, "missing 逐列相等");
    assert_eq!(dto.orphaned, vec!["src/loose.i.rs".to_owned()], "孤儿一条");
    // 手写接口文件不在孤儿枚举面（进枚举即「全红」）
    let schema_rel = super::display(
        temp.root(),
        &paths::schema_path(temp.root(), touched).expect("合法 FQN"),
    );
    assert!(
        !dto.orphaned.contains(&schema_rel) && !dto.mismatched.contains(&schema_rel),
        "`<叶段>.schema.json` 不进三列：{dto:?}"
    );
    assert_eq!(
        dto.mismatched,
        vec![super::display(temp.root(), &generated)],
        "mismatched 恰是被手改的生成物"
    );
    assert_eq!(
        dto.missing,
        vec![super::display(temp.root(), &vanished)],
        "missing 恰是被删的应生成物"
    );
}

/// 正向（AC-3 / D5 / spec「DTO 形状」）：`meta` 投影——`toolVersion` 取 crate 版本、
/// `commonDigest` 为全量 `sha256:` + 64 位小写 hex；内部载元不出线（键集恰五 / 二）。
#[test]
fn artifact_check的meta投影() {
    let temp = TempDir::new("artifact-check-meta");
    let dto = super::artifact_check(temp.root()).expect("空仓库也 Ok");
    assert_eq!(dto.meta.tool_version, env!("CARGO_PKG_VERSION"), "版本同源");
    let meta = meta();
    assert_eq!(dto.meta.common_digest, meta.common_digest, "摘要逐字相等");
    let (algorithm, hex) = dto
        .meta
        .common_digest
        .split_once(':')
        .expect("摘要形如 sha256:<hex>");
    assert_eq!(algorithm, "sha256", "算法段");
    assert_eq!(hex.len(), 64, "全量 64 位不截断：{hex}");
    assert!(
        hex.chars()
            .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase()),
        "小写 hex：{hex}"
    );

    let value = serde_json::to_value(&dto).expect("序列化应成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象形态")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["meta", "mismatched", "orphaned", "missing"],
        "五字段声明序"
    );
    let meta_keys: Vec<&str> = value["meta"]
        .as_object()
        .expect("meta 对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        meta_keys,
        vec!["toolVersion", "commonDigest"],
        "meta 二字段"
    );
    for absent in ["schemaUri", "schema_uri", "common"] {
        assert!(
            !value.as_object().expect("对象").contains_key(absent)
                && !value["meta"]
                    .as_object()
                    .expect("meta")
                    .contains_key(absent),
            "内部载元不出线：{absent}"
        );
    }
}

/// 边界（AC-7）：冷启动态（① 契约目录缺席 ② 目录存在但零资产）→ `Ok`、三列**全空**
/// ——应生成集为空（零模型 ⇒ 零入口 ⇒ 零生成物），`missing` 空集是正确读数而非缺口；
/// MUST NOT `Err`、MUST NOT 报索引类缺口（索引已整批退役）。
#[test]
fn artifact_check冷启动仍ok() {
    let absent = TempDir::new("artifact-check-absent");
    let empty_dir = TempDir::new("artifact-check-empty-dir");
    fs::create_dir_all(archi_models_dir(empty_dir.root())).expect("建空契约目录");

    for (tag, temp) in [("目录缺席", &absent), ("零 md", &empty_dir)] {
        let dto = super::artifact_check(temp.root()).expect("冷启动仍 Ok");
        assert!(dto.missing.is_empty(), "{tag}：应生成集为空 ⇒ 零缺失");
        assert!(dto.mismatched.is_empty(), "{tag}：零不符");
        assert!(dto.orphaned.is_empty(), "{tag}：零孤儿");
    }
}

/// 异常（AC-3 / D5）：结构错模型 → `Err`（无 DTO 产出）；前后零写盘。
#[test]
fn artifact_check结构错模型即err() {
    let temp = TempDir::new("artifact-check-broken");
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.A\"]\nkind = \"module\"\n\n\
         [element.\"App.B\"]\nkind = \"module\"\n\n\
         [[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n\
         [[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n",
    );
    let before = temp.snapshot();
    let error = super::artifact_check(temp.root()).expect_err("结构错 ⇒ Err");
    assert!(matches!(error, ApiError::Element(_)), "错误面为 Element");
    assert!(error.message().contains("模型结构错"), "文案点名结构诊断");
    assert_eq!(before, temp.snapshot(), "Err 前后零写盘");
}

/// 边界（AC-10）：应生成集逐份落盘且一致 → 三列全空。
#[test]
fn artifact_check零差异的成功态() {
    let temp = TempDir::new("artifact-check-clean");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    let expected = super::render::workspace_render(temp.root()).expect("渲染应成功");
    assert_eq!(expected.len(), 1, "一份 `.i.rs`：{expected:?}");
    for file in expected {
        temp.write_absolute(&file.path, &file.content);
    }

    let dto = super::artifact_check(temp.root()).expect("应成功");
    assert!(dto.mismatched.is_empty(), "零不符");
    assert!(dto.orphaned.is_empty(), "零孤儿");
    assert!(dto.missing.is_empty(), "零缺失");
}

/// 正向（AC-6 / D7）：契约声明的 op 不在代码导出集 → `findings` 返回该条，且与
/// `check(ApiCheckInput)` 直出逐字段相等（同一函数、零第二份装配）。
#[test]
fn findings正常装配产出判据() {
    let temp = TempDir::new("findings-assembly");
    let fqn = "App.Core.Alpha";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"src/alpha/src/lib.rs\"\npath = [\"src/alpha/\"]\n"
    ));
    temp.write_pair_schema(fqn, &missing_op_schema(fqn));
    // 入口形态取 `<element_root>/src/lib.rs`（`entry_form` 的 crate 分支）：缺入口会被
    // ① 结构前提抢先判成 `apiEntryMissing`，实现段判据就无从产出
    temp.write("src/alpha/src/lib.rs", MISSING_OP_SOURCE);

    let elements = [with_entry(fqn, &["src/alpha/"], "src/alpha/src/lib.rs")];
    let findings =
        super::findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("装配应成功");
    assert!(!findings.is_empty(), "非空判据：{findings:?}");
    let missing: Vec<&ArchiApiFinding> = findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
        .collect();
    assert_eq!(missing.len(), 1, "一条实现缺失：{findings:?}");
    assert_eq!(missing[0].category, "contract", "分类由单点打标");
    assert_eq!(missing[0].element.as_deref(), Some(fqn), "归属元素");

    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let direct = check(ApiCheckInput {
        root: temp.root(),
        elements: &elements,
        relations: &[],
        contracts: &snapshot.contracts,
        schemas: &snapshot.schemas,
        symbols: &snapshot.symbols,
        doc_present: &snapshot.doc_present,
        facts: &ElementFacts::default(),
    });
    assert_eq!(findings, direct, "与判据单点逐字段相等");
}

/// 边界（AC-6 / D7）：契约面未启用（① 缺席 ② 零载体）→ `Ok` 且恒两条资产段 P4 提示；
/// 源码面自证 `findings` 体内零独立启用判定（启用由快照的载体事实派生，同一
/// `load_contracts` 装配）。
#[test]
#[allow(non_snake_case)]
fn findings资产缺席恒两条P4() {
    let absent = TempDir::new("findings-absent");
    let empty_dir = TempDir::new("findings-empty-dir");
    fs::create_dir_all(archi_models_dir(empty_dir.root())).expect("建空契约目录");
    let elements = [with_entry(
        "App.Core.Alpha",
        &["src/alpha/"],
        "src/alpha/src/lib.rs",
    )];

    for (tag, temp) in [("目录缺席", &absent), ("零 md", &empty_dir)] {
        temp.write("src/alpha/src/lib.rs", "pub fn alpha() {}\n");
        let produced = super::findings(temp.root(), &elements, &[], &ElementFacts::default())
            .expect("零资产不报错");
        assert_eq!(
            produced
                .iter()
                .map(|finding| finding.kind)
                .collect::<Vec<_>>(),
            vec![
                ArchiApiFindingKind::DocMissing,
                ArchiApiFindingKind::SchemaMissing
            ],
            "{tag}：资产段并列两条 P4 提示（入口在盘 ⇒ 零入口债）"
        );
        assert!(
            produced
                .iter()
                .all(|finding| finding.tier == crate::drift::report::ApiFindingSeverity::Warn),
            "{tag}：P4 恒 warn"
        );
    }

    let source = include_str!("mod.rs");
    let body = source
        .split_once("pub fn findings(")
        .expect("findings 在案")
        .1
        .split_once("\n}\n")
        .expect("函数体收口")
        .0;
    assert_eq!(
        body.matches("enabled(").count(),
        0,
        "判据装配零启用位（全元素参与）：\n{body}"
    );
    assert_eq!(
        body.matches("load_contracts(root, elements)?").count(),
        1,
        "装载单点恰一处：\n{body}"
    );
}

#[test]
fn findings契约非法即err() {
    let temp = TempDir::new("findings-bad-json");
    let fqn = "App.Core.Alpha";
    temp.write_schema(fqn, "{\n  \"$id\": \"App.Core.Alpha.schema.json\"\n}\n");
    temp.write(
        "src/alpha/src/lib.rs",
        "pub fn a() -> String { String::new() }\n",
    );
    let error = findings(
        temp.root(),
        &[element(fqn, &["src/alpha/"])],
        &[],
        &ElementFacts::default(),
    )
    .expect_err("非法接口文件：应 Err");
    assert!(
        matches!(error, ApiError::Contract(_)),
        "非法接口归 Contract：{error:?}"
    );
    assert!(
        error
            .message()
            .contains(&paths::schema_rel(fqn).expect("合法 FQN")),
        "文案点名文件：{}",
        error.message()
    );
}

/// 异常（D7）：`mod.rs` 自证装配单点——两出口各恰一处、`pub mod` 声明按字母序插入。
#[test]
fn findings装配单点与子模块声明序() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub fn findings(").count(),
        1,
        "装配单点恰一处"
    );
    assert_eq!(
        source.matches("pub fn artifact_check(").count(),
        1,
        "投影单点恰一处"
    );

    let contract = source.find("pub mod contract;").expect("contract 声明");
    let diff = source.find("pub mod diff;").expect("diff 声明");
    let emit = source.find("pub mod emit;").expect("emit 声明");
    assert!(
        contract < diff && diff < emit,
        "`pub mod diff;` 置 contract 与 emit 之间（字母序）"
    );
    let paths_pos = source.find("pub mod paths;").expect("paths 声明");
    let render = source.find("pub mod render;").expect("render 声明");
    let schema = source.find("pub mod schema;").expect("schema 声明");
    assert!(
        paths_pos < render && render < schema,
        "`pub mod render;` 置 paths 与 schema 之间（字母序）"
    );
}
/// 落一个 Rust 元素（模型 + 实现入口 + 可选契约），返回其元素投影。
fn write_element(temp: &TempDir, fqn: &str, root: &str, contract: Option<&str>) -> ArchiElement {
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\npath = [\"{root}\"]\n"
    ));
    if let Some(content) = contract {
        temp.write_pair_schema(fqn, content);
    }
    temp.write(&format!("{root}src/lib.rs"), "pub fn f() {}\n");
    element(fqn, &[root])
}

/// 异常（表驱动，AC-5）：词表外值（`"typo"`）与非字符串值（`true`）→ `load_contracts`
/// 直接 `Err(ApiError::Contract)`（零半真报告、零生成物）。
#[test]
fn load_contracts拒收非法degraded取值() {
    for (label, value) in [("词表外值", "\"typo\""), ("非字符串值", "true")] {
        let temp = TempDir::new("load-illegal-degraded");
        let fqn = "App.Core.Marked";
        let contract = mirrored_schema_text(
            fqn,
            format!(r#""W": {{"type": "object", "x-common": {{"degraded": {value}}}}}"#),
            "",
        );
        let elements = [write_element(&temp, fqn, "src/marked/", Some(&contract))];

        match load_contracts(temp.root(), &elements) {
            Err(ApiError::Contract(message)) => {
                assert!(
                    message.contains("$.$defs.W.x-common.degraded"),
                    "{label}：文案点名该标记 pointer：{message}"
                );
                assert!(
                    message.contains("crossLanguage"),
                    "{label}：文案并列四值：{message}"
                );
            }
            other => panic!("{label}：期望 ApiError::Contract，实际：{other:?}"),
        }
        assert!(
            super::render_all(temp.root(), &empty_snapshot())
                .map(|files| files.is_empty())
                .unwrap_or(true),
            "{label}：装载失败即零生成物（本 crate 零写盘）"
        );
    }
}

// ---------------------------------------------------------------------------
// 注记真值源：注记行取 `ApiSymbol.file`（入口退出注记面）
// ---------------------------------------------------------------------------

/// 合成 barrel 语料：父元素 + 4 子元素 + 1 跨元素兄弟（源码与模型同落盘）。
///
/// barrel 6 条语句含「同一目标两条具名语句」形态与 1 条跨元素被拒形态；子元素目录里
/// 的 `*ExtraProps` 不在名单里，用于钉「具名名单不虚增」。
fn write_closure_barrel(temp: &TempDir) {
    temp.write(
        "views/agent/index.ts",
        "export { useAgentInput, AgentInputProps, AgentInputExtraProps } from './input/agent-input';\n\
         export { useSession } from './session/session-panel';\n\
         export type { SessionPanelState, SessionPanelActions } from './session/session-panel';\n\
         export { AgentMessages } from './messages/agent-messages';\n\
         export type { MessageList } from './messages/agent-messages';\n\
         export { Other } from '../other/other';\n",
    );
    temp.write(
        "views/agent/input/agent-input.ts",
        "export function useAgentInput(): boolean { return true; }\n\
         export interface AgentInputProps { value: string }\n\
         export interface AgentInputExtraProps { extra: string }\n",
    );
    temp.write(
        "views/agent/session/session-panel.ts",
        "export function useSession(): boolean { return true; }\n\
         export interface SessionPanelState { open: boolean }\n\
         export interface SessionPanelActions { close(): void }\n",
    );
    temp.write(
        "views/agent/messages/agent-messages.ts",
        "export function AgentMessages(): boolean { return true; }\n\
         export type MessageList = string[];\n",
    );
    temp.write(
        "views/agent/panel/panel.ts",
        "export function Panel(): boolean { return true; }\n",
    );
    temp.write(
        "views/other/other.ts",
        "export function Other(): string { return ''; }\n",
    );
    temp.write_model(&format!(
        "[element.\"{agent}\"]\nkind = \"module\"\npath = [\"views/agent/\"]\n\n\
         [element.\"{input}\"]\nkind = \"module\"\npath = [\"views/agent/input/\"]\n\n\
         [element.\"{session}\"]\nkind = \"module\"\npath = [\"views/agent/session/\"]\n\n\
         [element.\"{messages}\"]\nkind = \"module\"\npath = [\"views/agent/messages/\"]\n\n\
         [element.\"{panel}\"]\nkind = \"module\"\npath = [\"views/agent/panel/\"]\n\n\
         [element.\"{other}\"]\nkind = \"module\"\npath = [\"views/other/\"]\n",
        agent = CLOSURE_AGENT,
        input = "App.Frontend.Components.Agent.Input",
        session = "App.Frontend.Components.Agent.Session",
        messages = "App.Frontend.Components.Agent.Messages",
        panel = "App.Frontend.Components.Agent.Panel",
        other = "App.Frontend.Components.Other",
    ));
}

/// 合成 barrel 的父元素 FQN。
const CLOSURE_AGENT: &str = "App.Frontend.Components.Agent";

/// 合成 barrel 的元素表（与 [`write_closure_barrel`] 同源，供 `load_contracts` /
/// `findings` / `extract_element` 直接入参）。
fn closure_elements() -> Vec<ArchiElement> {
    vec![
        with_entry(CLOSURE_AGENT, &["views/agent/"], "views/agent/index.ts"),
        with_entry(
            "App.Frontend.Components.Agent.Input",
            &["views/agent/input/"],
            "views/agent/input/agent-input.ts",
        ),
        with_entry(
            "App.Frontend.Components.Agent.Session",
            &["views/agent/session/"],
            "views/agent/session/session-panel.ts",
        ),
        with_entry(
            "App.Frontend.Components.Agent.Messages",
            &["views/agent/messages/"],
            "views/agent/messages/agent-messages.ts",
        ),
        with_entry(
            "App.Frontend.Components.Agent.Panel",
            &["views/agent/panel/"],
            "views/agent/panel/panel.ts",
        ),
        with_entry(
            "App.Frontend.Components.Other",
            &["views/other/"],
            "views/other/other.ts",
        ),
    ]
}

/// 合成 barrel 的契约源文：2 个 op + 2 个 `$defs` 类型（均在闭包符号集内）。
///
/// 类型形状统一为 `type: "object"`：条目层 `type` 值域封闭为六个具名落点（含 `array`，
/// 配 `items`），本夹具不需要表达列表，故一律用 `object`。
fn closure_contract(fqn: &str) -> String {
    mirrored_schema_text(
        fqn,
        r#""AgentInputProps": {"type": "object", "properties": {}},"MessageList": {"type": "object", "properties": {}}"#,
        format!(
            "{}, {}",
            r#""useAgentInput": { "x-function": {"params": [], "returns": {"type": "boolean"}} }"#,
            r#""useSession": { "x-function": {"params": [], "returns": {"type": "boolean"}} }"#
        ),
    )
}

/// 正向（AC-5 / AC-8 组合链路）：对有契约文件的 TS barrel 元素跑 `load_contracts` ⇒
/// `snapshot.symbols[fqn]` == `extract_element` 的闭包产出（逐字段相等，含 `file`）——
/// `element_symbols` 补参生效、零第二套取数。
#[test]
fn load_contracts组合闭包取数面() {
    let temp = TempDir::new("load-closure-symbols");
    write_closure_barrel(&temp);
    temp.write_pair_schema(CLOSURE_AGENT, &closure_contract(CLOSURE_AGENT));

    let elements = closure_elements();
    let snapshot = load_contracts(temp.root(), &elements).expect("全链应成功");
    assert_eq!(snapshot.contracts.len(), 1, "只有父元素有契约文件");
    assert_eq!(snapshot.contracts[0].fqn, CLOSURE_AGENT);

    let expected =
        extract::extract_element(temp.root(), &elements, &elements[0], "views/agent/index.ts");
    assert_eq!(
        snapshot.symbols[CLOSURE_AGENT], expected,
        "`snapshot.symbols` == 闭包产出（逐字段相等，含 file）"
    );
    assert_eq!(
        snapshot.symbols[CLOSURE_AGENT].len(),
        9,
        "闭包 9 名在案（type-only 成员随类型面入集 + 值路径未声明类型）"
    );
}

/// 正向（AC-8 组合链路）：契约声明闭包内 2 个 op + 2 个 `$defs` 类型 ⇒ 该 4 项零
/// `apiMissing`；`apiUndeclared` 仍 `off`（零条目）、闭包只减不增。
#[test]
fn findings组合闭包只减不增() {
    let temp = TempDir::new("findings-closure");
    write_closure_barrel(&temp);
    temp.write_pair_schema(CLOSURE_AGENT, &closure_contract(CLOSURE_AGENT));

    let elements = closure_elements();
    let found =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("判据装配应成功");
    let kinds: Vec<ArchiApiFindingKind> = found.iter().map(|finding| finding.kind).collect();
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == ArchiApiFindingKind::ApiMissing)
            .count(),
        0,
        "闭包覆盖了契约声明的 op 与 `$defs` 类型（零 apiMissing）：{:?}",
        found.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == ArchiApiFindingKind::ApiUndeclared)
            .count(),
        1,
        "完备性判据恒产出（`off` 档已退役）：{:?}",
        found.iter().map(|f| &f.message).collect::<Vec<_>>()
    );
    assert_eq!(
        crate::drift::report::severity(ArchiApiFindingKind::ApiUndeclared, true),
        crate::drift::report::ApiFindingSeverity::Warn,
        "P2「有实现无声明」恒 warn"
    );
    for finding in &found {
        assert!(
            matches!(
                finding.kind,
                ArchiApiFindingKind::DocMissing
                    | ArchiApiFindingKind::SchemaMissing
                    | ArchiApiFindingKind::ApiUndeclared
            ),
            "父元素之外只剩资产段两条与完备性一条：{}",
            finding.message
        );
    }
}

/// 正向（隐式构造器 × `x-constructor`）：契约声明无参构造器、代码 class 未写构造器 ⇒
/// 语言的隐式默认构造器满足实现存在性，零 `apiMissing`（回归：隐式构造器曾恒报缺失）。
#[test]
fn findings隐式构造器满足x_constructor() {
    let temp = TempDir::new("findings-implicit-constructor");
    let fqn = "App.Frontend.Components.Widget";
    temp.write(
        "views/widget/index.ts",
        "export { Widget } from './widget';\n",
    );
    temp.write(
        "views/widget/widget.ts",
        "export class Widget {\n  run(): boolean { return true; }\n}\n",
    );
    let schema = mirrored_schema_text(
        fqn,
        r#""Widget": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "x-constructor": {"x-function": {"params": []}}}"#,
        "",
    );
    temp.write_pair_schema(fqn, &schema);

    let elements = [with_entry(fqn, &["views/widget/"], "views/widget/index.ts")];
    let found =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("判据装配应成功");
    assert_eq!(
        found
            .iter()
            .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
            .count(),
        0,
        "隐式构造器满足 `x-constructor`：{:?}",
        found
            .iter()
            .map(|finding| &finding.message)
            .collect::<Vec<_>>()
    );
}

/// 正向（抽象类声明成员）：契约声明的方法 / 函数类型属性由 `abstract` / 可选声明兑现
/// ⇒ 零 `apiMissing`（回归：无初始化式的函数类型属性与无 body 的抽象方法曾被漏抽）。
#[test]
fn findings抽象类声明成员满足契约() {
    let temp = TempDir::new("findings-abstract-members");
    let fqn = "App.Frontend.Base";
    temp.write("views/base/index.ts", "export { Base } from './base';\n");
    temp.write(
        "views/base/base.ts",
        "export abstract class Base {\n  constructor(value: string) {}\n  abstract run(param: string): boolean;\n  abstract handler: (value: string) => boolean;\n  hook?: () => boolean;\n}\n",
    );
    let schema = mirrored_schema_text(
        fqn,
        r#""Base": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": [{"name": "param", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}, "handler": {"x-function": {"params": [{"name": "value", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}, "hook": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "x-constructor": {"x-function": {"params": [{"name": "value", "schema": {"type": "string"}}]}}}"#,
        "",
    );
    temp.write_pair_schema(fqn, &schema);

    let elements = [with_entry(fqn, &["views/base/"], "views/base/index.ts")];
    let found =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("判据装配应成功");
    assert_eq!(
        found
            .iter()
            .filter(|finding| finding.kind == ArchiApiFindingKind::ApiMissing)
            .count(),
        0,
        "抽象成员声明满足契约：{:?}",
        found
            .iter()
            .map(|finding| &finding.message)
            .collect::<Vec<_>>()
    );
}

/// 边界（AC-5 注记面）：`api/mod.rs` 内 `@ {entry}` 与 `@ 入口` 零命中；骨架由
/// `schema_draft(fqn, symbols)` 与 `doc_draft(fqn)` 两段拼装（`bootstrap_text` / 段模板常量
/// 已随双草稿退役）；`bootstrap` 公开签名改返回 [`BootstrapDrafts`]。
#[test]
fn 注记面entry退出源码自证() {
    let source = include_str!("mod.rs");
    for forbidden in ["@ {entry}", "@ 入口"] {
        assert!(
            !source.contains(forbidden),
            "注记面 MUST NOT 用入口串拼接：`{forbidden}`"
        );
    }
    // 骨架由 `schema_draft` / `doc_draft` 两段拼装（`bootstrap_text` 已随双草稿退役）
    assert_eq!(
        source
            .matches("fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String")
            .count(),
        1,
        "`schema_draft` 形参为 `(fqn, symbols)`（`entry` 退出）"
    );
    assert_eq!(
        source.matches("fn doc_draft(fqn: &str) -> String").count(),
        1,
        "`doc_draft` 只吃 FQN（文档无结构、零符号依赖）"
    );
    assert_eq!(
        source
            .matches(
                "pub fn bootstrap(root: &Path, element: &str) -> Result<BootstrapDrafts, ApiError>"
            )
            .count(),
        1,
        "`bootstrap` 返回双草稿"
    );
    assert!(
        !source.contains("BootstrapNote") && !source.contains("BOOTSTRAP_NOTE"),
        "段模板常量已退役"
    );
}

/// 边界（AC-7）：两处产品调用点各恰 1 次 `extract_element(` 且实参含元素表 / 元素——
/// 取数面单点，零第三处。
#[test]
fn bootstrap与element_symbols调用点机械锚() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("extract::extract_element(").count(),
        2,
        "`api/` 内产品侧恰 2 处调用点（`element_symbols` 与 `bootstrap`）"
    );
    assert!(
        source.contains("extract::extract_element(root, elements, element, &entry)"),
        "`element_symbols` 传元素表与元素（逐字）"
    );
    assert!(
        source.contains("extract::extract_element(root, &elements, found, &entry)"),
        "`bootstrap` 传元素表与元素（逐字）"
    );
}

/// 正向（AC-4 读数守恒）：契约 md 与模型 toml 同住 `models/`（md 在 `<分层目录…>/` 子目录）
/// 时启用，`load_contracts` 正常出三表——模型文件混居零结构诊断。
#[test]
fn load_contracts双身份混居仍出三表() {
    let temp = TempDir::new("mixed-dual-identity");
    let fqn = "App.Backend.Infra.ArchiRuntime";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    temp.write_pair(fqn);

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("混居不产出结构诊断");
    assert_eq!(snapshot.contracts.len(), 1, "contracts 就位");
    assert_eq!(snapshot.schemas.len(), 1, "schemas 就位");
    assert!(
        snapshot.symbols.contains_key(fqn) && !snapshot.symbols[fqn].is_empty(),
        "symbols 就位（模型 toml 混居不影响取数面）"
    );
}

/// 边界（AC-4 读数守恒）：`apiFindings` 的计数只由契约判据决定——有契约元素零判据
/// （`apiEntryMissing 0`）、有入口无契约者各一条资产段缺口，模型 toml 与契约子树混居同一
/// 目录不产生附加判据（fixture 级等价于真实仓库的 `0 + N` 分桶）。
#[test]
fn findings计数与模型文件混居无关() {
    let temp = TempDir::new("findings-counts-stable");
    let with_contract = "App.Core.Alpha";
    let without = "App.Core.Beta";
    temp.write_model(&format!(
        "[element.\"{with_contract}\"]\nkind = \"module\"\n\
         entry = \"src/alpha/src/lib.rs\"\npath = [\"src/alpha/\"]\n\n\
         [element.\"{without}\"]\nkind = \"module\"\n\
         entry = \"src/beta/src/lib.rs\"\npath = [\"src/beta/\"]\n"
    ));
    temp.write("src/alpha/src/lib.rs", "pub fn alpha() {}\n");
    temp.write("src/beta/src/lib.rs", "pub fn beta() {}\n");
    // 含 `api-types` fence 且类型在代码在案：声明集已兑现 ⇒ 该元素零判据
    temp.write("src/alpha/src/lib.rs", "pub struct LocalCheck;\n");
    temp.write_pair_schema(
        with_contract,
        &mirrored_schema_text(
            with_contract,
            r#""LocalCheck": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    let elements = [
        with_entry(with_contract, &["src/alpha/"], "src/alpha/src/lib.rs"),
        with_entry(without, &["src/beta/"], "src/beta/src/lib.rs"),
    ];
    let found =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("判据应成功");
    let count = |kind: &str| -> usize {
        found
            .iter()
            .filter(|finding| finding.kind.as_str() == kind)
            .count()
    };
    assert_eq!(count("apiEntryMissing"), 0, "两元素入口均可解析");
    assert_eq!(
        count("apiMissing"),
        0,
        "改判后不再有「契约缺失」形态的 apiMissing：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("apiDocMissing"),
        0,
        "契约 md 带 fence ⇒ 零 apiDocMissing：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("docMissing"),
        1,
        "无契约 md 的元素 ⇒ 一条 docMissing（warn 档）：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("schemaMissing"),
        1,
        "同批缺接口定义一条：{:?}",
        found
            .iter()
            .map(|finding| finding.kind.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        found.len(),
        2,
        "模型 toml 与契约子树混居零附加判据（只有资产段两条）：{:?}",
        found
            .iter()
            .map(|finding| finding.kind.as_str())
            .collect::<Vec<_>>()
    );
}

/// 边界（AC-5 · 离线可推读数）：真实仓库的 `path` 非空元素 44 个，其中 `api = none`
/// 2 个（留白未声明 `doc`）、契约在案且已兑现 1 个（零判据），其余 41 个入口文档未就位
/// ⇒ `docMissing 43`（`41` 份改名 + `2` 个留白未声明 doc）、`schemaMissing 41`、
/// `apiEntryMissing 0`（44 个入口全在盘）、分母 44。换根只改契约落点，该算术不变，故把它
/// 写成 fixture 级机械事实：判据计数只由「元素声明 + 载体事实」决定，与契约目录叫什么名字
/// 无关。
#[test]
fn findings离线可推读数四十四减二减一() {
    let temp = TempDir::new("findings-offline-counts");
    let mut elements: Vec<ArchiElement> = Vec::new();
    for index in 0..44 {
        let fqn = format!("App.Core.E{index:02}");
        let path = format!("src/e{index:02}/");
        let entry = format!("{path}src/lib.rs");
        temp.write(&entry, "pub fn body() {}\n");
        let mut declared = with_entry(&fqn, &[path.as_str()], &entry);
        if index >= 42 {
            declared.api = ApiStatus::None;
        }
        elements.push(declared);
    }
    let in_place = "App.Core.E00";
    temp.write("src/e00/src/lib.rs", "pub struct LocalCheck;\n");
    temp.write_pair_schema(
        in_place,
        &mirrored_schema_text(
            in_place,
            r#""LocalCheck": {"type": "object", "properties": {}}"#,
            "",
        ),
    );

    // 夹具自证：44 个 `path` 非空元素、`api = none` 恰 2 个、契约在案恰 1 份。
    assert_eq!(
        elements
            .iter()
            .filter(|element| !element.path.is_empty())
            .count(),
        44,
        "`path` 非空元素恰 44 个"
    );
    assert_eq!(
        elements
            .iter()
            .filter(|element| element.api == ApiStatus::None)
            .count(),
        2,
        "`api = none` 的元素恰 2 个（留白不入判据面）"
    );
    assert_eq!(
        elements
            .iter()
            .filter(|element| paths::contract_path(temp.root(), &element.fqn)
                .is_some_and(|path| path.is_file()))
            .count(),
        1,
        "契约文件在案恰 1 份（落在 `models/Core/` 下）"
    );

    let found =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("判据应成功");
    let count = |kind: &str| -> usize {
        found
            .iter()
            .filter(|finding| finding.kind.as_str() == kind)
            .count()
    };
    assert_eq!(
        count("apiEntryMissing"),
        0,
        "44 个入口全部可解析 ⇒ apiEntryMissing 0"
    );
    assert_eq!(
        count("apiMissing"),
        0,
        "改判后零 apiMissing（契约缺失不再是本判据）：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("apiDocMissing"),
        0,
        "契约在案且带 fence ⇒ 零 apiDocMissing：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("docMissing"),
        43,
        "44 − 1 = 43 条 docMissing（41 份改名 + 2 个留白未声明 doc）：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count("schemaMissing"),
        41,
        "41 份接口定义缺失各一条（资产段并列、与文档缺口互不遮蔽）：{:?}",
        found
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.element.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        found.len(),
        84,
        "判据总数 84 = docMissing 43 + schemaMissing 41（分母 44 减已兑现 1 份、减 2 个留白）"
    );
}

/// 边界：缺派生 `<叶段>.md` 的 declared 元素 ⇒ 恰一条 `docMissing`（warn 档，不是
/// `Err`；单因单义，与接口文件在盘与否无关）；空元素表 → 空 `Vec`；两次调用逐条相等。
#[test]
fn findings边界_单条docmissing与去重稳定() {
    let temp = TempDir::new("findings-docmissing");
    // live 的入口、代码面与两资产齐备 ⇒ 零判据
    let live = "App.Core.Live";
    temp.write_pair(live);
    temp.write(
        "src/live/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    // 未写文档的 declared 元素：派生 `<叶段>.md` 不在盘 ⇒ 恰一条 `docMissing`
    let no_doc = "App.Core.NoDoc";
    let elements = [
        with_entry(live, &["src/live/"], "src/live/src/lib.rs"),
        with_entry(no_doc, &["src/nodoc/"], "src/nodoc/src/lib.rs"),
    ];
    temp.write("src/nodoc/src/lib.rs", "pub fn f() {}\n");

    let first =
        findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("缺文档不是错误");
    assert_eq!(
        first.len(),
        2,
        "资产段两条（缺 md + 缺接口定义）：{first:?}"
    );
    let missing = first
        .iter()
        .find(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .expect("docMissing 在案");
    assert_eq!(missing.category, "doc", "分类 doc");
    assert_eq!(
        missing.element.as_deref(),
        Some(no_doc),
        "判据归属缺文档的元素"
    );
    assert!(
        first
            .iter()
            .all(|finding| finding.element.as_deref() == Some(no_doc)),
        "已齐备的元素零判据"
    );
    let second = findings(temp.root(), &elements, &[], &ElementFacts::default()).expect("第二次");
    assert_eq!(first, second, "两次调用逐条相等（报告面可重复）");

    assert!(
        findings(temp.root(), &[], &[], &ElementFacts::default())
            .expect("空元素表")
            .is_empty(),
        "空元素表 ⇒ 空 Vec"
    );
}

/// 异常（两层退役）：`findings` 体内零启用位、零 `gating_findings`——装载单点恰一处、
/// 文档事实经快照读取，零直接 `is_file(` 判定；`api::enabled` / `api::gating_findings`
/// 在文件内零定义（零调用面见「判据装配零启用位」一例）。
#[test]
fn findings两层退役且装载单点() {
    let source = include_str!("mod.rs");
    let start = source.find("pub fn findings(").expect("`findings` 在案");
    let rest = &source[start..];
    let end = rest.find("\n}\n").expect("函数体收尾");
    let body = &rest[..end];
    assert_eq!(
        body.matches("load_contracts(").count(),
        1,
        "装载单点恰一处：{body}"
    );
    assert_eq!(body.matches("enabled(").count(), 0, "启用位已退役：{body}");
    assert_eq!(
        body.matches("gating_findings").count(),
        0,
        "两层退役（零调用）：{body}"
    );
    assert!(
        body.contains("doc_present: &snapshot.doc_present"),
        "文档事实经快照读取（零第二份装配）：{body}"
    );
    assert!(
        !body.contains("is_file("),
        "`findings` 体内零直接读盘判定（存在性判定只在 `doc_presence`）：{body}"
    );
    assert_eq!(
        source.matches("fn enabled(").count(),
        0,
        "`api::enabled` 零定义"
    );
    assert_eq!(
        source.matches("fn gating_findings(").count(),
        0,
        "`api::gating_findings` 零定义"
    );
}

/// 异常：`api = none` 元素的 `doc` 载体存在但不可读 ⇒ 按「无 fence」处置、`enabled`
/// 为假、不触发 `ApiError::Io`（探针与契约解析两条错误面分工）。
#[test]
fn findings不可读载体走未启用而非io错误() {
    let temp = TempDir::new("findings-unreadable");
    let fqn = "App.Core.Bin";
    let carrier = temp.root().join("guides/binary.md");
    fs::create_dir_all(carrier.parent().expect("指南目录")).expect("建指南目录");
    fs::write(&carrier, [0xff_u8, 0x00, 0x1f]).expect("写非法 UTF-8");

    // 入口在盘（`entry` 三态的第三态）⇒ 入口债不参与，只剩资产缺口判据
    temp.write(
        "src/bin/src/lib.rs",
        "pub fn b() {}
",
    );
    let mut blank = with_entry(fqn, &["src/bin/"], "src/bin/src/lib.rs");
    blank.api = ApiStatus::None;
    blank.doc = Some("guides/binary.md".to_owned());

    let produced = match findings(
        temp.root(),
        std::slice::from_ref(&blank),
        &[],
        &ElementFacts::default(),
    ) {
        Ok(produced) => produced,
        Err(error) => panic!("不可读载体不得打成 Io 错误：{error:?}"),
    };
    assert!(
        produced
            .iter()
            .all(|finding| finding.kind == ArchiApiFindingKind::DocMissing),
        "无接口面时只可能是资产缺口判据：{produced:?}"
    );
}

/// 异常（AC-7）：无模型（`.dev-team` 缺席）→ `artifact_check` 仍 `Ok`（冷启动态），不产出
/// 半真结果；应生成集为空 ⇒ `missing` 空集（索引已退役，零「恒含一份」的口径）。
#[test]
fn artifact_check冷启动ok() {
    let temp = TempDir::new("artifact-cold-start");
    let dto = super::artifact_check(temp.root()).expect("无模型不是错误");
    assert!(dto.mismatched.is_empty(), "零不符");
    assert!(dto.orphaned.is_empty(), "零孤儿");
    assert!(
        dto.missing.is_empty(),
        "应生成集为空 ⇒ missing 空集是正确读数：{:?}",
        dto.missing
    );
}

/// 边界：`artifact_check` 的元素表只取一次（源码自证 `elements_of(root)?` 恰 1 处），
/// 且 `enabled` 由元素表派生、字段形状零变化。
#[test]
fn artifact_check元素表取数单点() {
    let source = include_str!("mod.rs");
    let start = source
        .find("pub fn artifact_check(")
        .expect("`artifact_check` 在案");
    let rest = &source[start..];
    let end = rest.find("\n}\n").expect("函数体收尾");
    let body = &rest[..end];
    assert!(
        !body.contains("enabled"),
        "`artifact_check` 零开关位（冷启动态由判据读数表达）：{body}"
    );
    assert!(
        body.contains("diff::compare(root)?"),
        "比对照经 `diff::compare` 单点：{body}"
    );
}

/// 边界：同值两次调用文案逐字相等（纯函数确定性）。
#[test]
fn entry_problem_reason确定性() {
    use crate::api::paths::EntryProblem;

    let problem = EntryProblem::NotOnDisk {
        entry: "src/auth/lib.rs".to_owned(),
    };
    assert_eq!(
        super::entry_problem_reason(&problem),
        super::entry_problem_reason(&problem),
        "同值两次调用逐字相等"
    );
}

/// 边界（表驱动）：入口串含特殊字符（`\n` / emoji / `：`）→ 原样插入、不转义不 panic。
#[test]
fn entry_problem_reason特殊字符原样插入() {
    use crate::api::paths::EntryProblem;

    for entry in ["src/a\nb/lib.rs", "src/认证🎉/lib.rs", "src/a：b/lib.rs"] {
        let reason = super::entry_problem_reason(&EntryProblem::NotOnDisk {
            entry: entry.to_owned(),
        });
        assert!(reason.contains(entry), "原样插入：{reason}");
        assert!(
            !reason.contains("\\n") && !reason.contains("\\\\"),
            "不转义特殊字符：{reason}"
        );
    }
}

/// 组合：两值措辞的两侧覆盖——`NotOnDisk` 的两处文案**有意分叉**（finding 侧是给读到
/// 判据的人 / agent 的中间态引导，`resolvedEntry` / `bootstrap` 侧是事实陈述），故 needle
/// 逐侧取各自的措辞；`Malformed` 两侧同词（零措辞漂移）。`EntryProblem` 恰两值：越界 /
/// 重复两成因已搬装载期，本断言面因此只有两条。
#[test]
fn entry_problem_reason与check文案关键片段一致() {
    let check_source = include_str!("check.rs");
    let reason_source = include_str!("mod.rs");
    for (variant, check_needle, reason_needle) in [
        ("Malformed", "形态非法", "形态非法"),
        ("NotOnDisk", "尚未落地", "不在盘"),
    ] {
        assert!(
            check_source.contains(&format!("EntryProblem::{variant}")),
            "check 侧覆盖 {variant}"
        );
        assert!(
            reason_source.contains(&format!("EntryProblem::{variant}")),
            "reason 侧覆盖 {variant}"
        );
        assert!(
            check_source.contains(check_needle),
            "check 侧文案含「{check_needle}」"
        );
        assert!(
            reason_source.contains(reason_needle),
            "reason 侧文案含「{reason_needle}」"
        );
    }
    for retired in ["EntryProblem::OutsidePath", "EntryProblem::Duplicated"] {
        assert!(
            !check_source.contains(retired) && !reason_source.contains(retired),
            "`{retired}` 已搬装载期停摆：两侧零匹配臂"
        );
    }
    assert!(
        !check_source.contains("先修入口或删掉声明"),
        "check 侧 MUST NOT 再引导「先修入口或删掉声明」"
    );
}

// ===========================================================================
// 出口面（crate 根）：五名在册 / 退役名零出线 / 可达性（`lib.rs` 文件级被测面）
// ===========================================================================

/// 正向（AC-7 / AC-15 出口纪律）：`lib.rs` 的出口面按**既有形态**扩面——五名
/// （`BootstrapDrafts` / `validate_schema` / `schema_fqn` / `is_fqn` / `is_identifier`）
/// 在 crate 根 `pub use` 面各恰一次（分组块成员或 `pub use api::<模块>::…` 的既有逐名形态，
/// 零通配、零重复）；`pub use api::display` 单行与 `pub use api::{…}` 分组块形态零改。
#[test]
fn 出口面按分组块扩面() {
    /// 摘出文件内全部 `pub use …;` 声明（跨行，逐条一行）。
    fn reexport_face(source: &str) -> String {
        let mut face = String::new();
        let mut rest = source;
        while let Some(start) = rest.find("pub use ") {
            let tail = &rest[start..];
            let end = tail.find(';').expect("`pub use` 声明以 `;` 收口");
            face.push_str(&tail[..end]);
            face.push('\n');
            rest = &tail[end..];
        }
        face
    }

    /// 标识符逐词匹配（避开 `is_fqn` 命中 `IsFqnHelper` 一类子串）。
    fn token_count(face: &str, name: &str) -> usize {
        face.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|token| *token == name)
            .count()
    }

    let source = include_str!("../lib.rs");
    let face = reexport_face(source);
    for name in [
        "BootstrapDrafts",
        "validate_schema",
        "schema_fqn",
        "is_fqn",
        "is_identifier",
    ] {
        assert_eq!(
            token_count(&face, name),
            1,
            "`{name}` 在 crate 根 `pub use` 面恰一次：{face}"
        );
    }
    assert_eq!(
        source
            .lines()
            .filter(|line| *line == "pub use api::display;")
            .count(),
        1,
        "跨 crate 单点 `pub use api::display` 单行恰一次"
    );
    assert!(
        face.contains("pub use api::{"),
        "`pub use api::{{…}}` 分组块形态保留"
    );
    assert!(!face.contains("pub use api::*"), "逐名出口纪律（零通配）");
}

/// 异常（退役名零出线）：`DocFact` / `carrier_path` / `doc_path` / `build_schema` /
/// `ContractSection` 在 `lib.rs` 零命中（零 `pub use`、零分组块成员）。
#[test]
fn 退役名不出线() {
    let source = include_str!("../lib.rs");
    for retired in [
        "DocFact",
        "carrier_path",
        "doc_path",
        "build_schema",
        "ContractSection",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "退役名 `{retired}` 不出线（`lib.rs` 零命中）"
        );
    }
}

/// 正向（可达性，编译期即判）：五名可经 crate 根直接调用——零测试专用导出。
#[test]
fn 五名可经crate根调用() {
    let drafts = crate::BootstrapDrafts {
        schema: String::new(),
        doc: String::new(),
    };
    assert!(drafts.schema.is_empty() && drafts.doc.is_empty());
    let text = mirrored_schema_text("App.Core.Export", "", "");
    crate::validate_schema("App.Core.Export", &text).expect("空壳应过九闸");
    assert_eq!(
        crate::schema_fqn(std::path::Path::new("App/Core/Export.schema.json")),
        Some("App.Core.Export".to_owned())
    );
    assert!(crate::is_fqn("App.Core.Export"));
    assert!(crate::is_identifier("file_stem"));
}

/// 边界（源码锚 · 三路径派生单点）：`ref_projection` 体内三条路径各取一次派生单点
/// （`paths::contract_path(` / `schema_path(` / `generated_path(`），零手拼
/// `format!("<叶段>.md")`；`api_ref` 与 `api_ref_of` 同源（两入口都委托
/// `ref_projection`，装配面恰一处）。
#[test]
fn 三路径派生单点() {
    /// 取某函数体（从签名所在行到首个 `\n}\n`）。
    fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"));
        let rest = &source[start..];
        let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
        &rest[..end]
    }

    let source = include_str!("mod.rs");
    let projection = body_of(source, "fn ref_projection(");
    for derive in [
        "paths::contract_path(",
        "paths::schema_path(",
        "paths::generated_path(",
    ] {
        assert_eq!(
            projection.matches(derive).count(),
            1,
            "`{derive}` 在 `ref_projection` 内恰一处"
        );
    }
    assert!(
        !projection.contains(".md\"") && !projection.contains(".schema.json\""),
        "零手拼落点名（落点派生单点在 `paths`）"
    );

    // 两入口同源：`api_ref` 委托 `api_ref_of`，后者与前者共用 `ref_projection`
    assert!(
        body_of(source, "pub fn api_ref(").contains("api_ref_of("),
        "`api_ref` 委托 `api_ref_of`"
    );
    assert_eq!(
        source.matches("ref_projection(").count(),
        3,
        "装配面单点：定义 1 + 调用 2（`api_ref` 的缺席臂 + `api_ref_of`）"
    );
}

/// 异常（生成器让位）：即使 `snapshot.schemas` 有值（含坏形态的键），`render_all` 的输出集
/// 零 `.schema.json`——手写真相永不进应生成集；源码锚：`render_all` 体内零
/// `SCHEMA_FILE_SUFFIX` / `.schema.json` 字面。
#[test]
fn schema不再由生成器产出() {
    fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"));
        let rest = &source[start..];
        let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
        &rest[..end]
    }

    let fqn = "App.Backend.Infra.ArchiRuntime";
    let temp = TempDir::new("render-no-schema");
    temp.write_model(&format!(
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"{fqn}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n"
    ));
    temp.write_pair(fqn);
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    let elements = [with_entry(
        fqn,
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    )];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    assert!(
        !snapshot.schemas.is_empty(),
        "夹具的 schema 已装配在案（生成器仍不读它）"
    );
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(!files.is_empty(), "两类生成物仍产出");
    for file in &files {
        let path = file.path.to_string_lossy().replace('\\', "/");
        assert!(
            !path.ends_with(".schema.json"),
            "应生成集零 `.schema.json`：{path}"
        );
    }

    let source = include_str!("mod.rs");
    let render = body_of(source, "pub fn render_all(");
    assert!(
        !render.contains("SCHEMA_FILE_SUFFIX"),
        "`render_all` 不读 `SCHEMA_FILE_SUFFIX`（手写真相不在生成面）"
    );
    assert!(
        !render.contains(".schema.json"),
        "`render_all` 内零 `.schema.json` 字面"
    );
}

// ---------------------------------------------------------------------------
// 写盘端口 `ArtifactWriter`（AC-4）：纯类型声明 + 壳层注入实现
//
// 端口是**类型**（`&Path` + `&[GeneratedFile]` → `ArchiApiWriteOutcome`），本 crate 仍
// 零写盘零 spawn：唯一实现由壳层给出、经 `ArchiContext::with_writer` 注入执行体。故本节
// 的替身**只记录入参并回传构造值**，不复制渲染 / 比对 / 写盘任一步。
// ---------------------------------------------------------------------------

use std::sync::{Arc, Mutex};

use crate::dto::ArchiApiWriteOutcome;

use super::{ArtifactWriter, GeneratedFile};

/// 桩的应答形态（`Ok` 回传构造好的两列 / `Err` 回传原文）。
enum StubResponse {
    Ok(ArchiApiWriteOutcome),
    Err(String),
}

/// test-local 端口桩：`Mutex` 记录每次 `(root, files)`，按预置应答回传。
struct StubWriter {
    calls: Mutex<Vec<(PathBuf, Vec<GeneratedFile>)>>,
    response: Mutex<StubResponse>,
}

impl StubWriter {
    fn returning(outcome: ArchiApiWriteOutcome) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            response: Mutex::new(StubResponse::Ok(outcome)),
        }
    }

    fn failing(message: &str) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            response: Mutex::new(StubResponse::Err(message.to_owned())),
        }
    }

    fn calls(&self) -> Vec<(PathBuf, Vec<GeneratedFile>)> {
        self.calls.lock().expect("桩锁未中毒").clone()
    }
}

impl ArtifactWriter for StubWriter {
    fn write(&self, root: &Path, files: &[GeneratedFile]) -> Result<ArchiApiWriteOutcome, String> {
        self.calls
            .lock()
            .expect("桩锁未中毒")
            .push((root.to_path_buf(), files.to_vec()));
        match &*self.response.lock().expect("桩锁未中毒") {
            StubResponse::Ok(outcome) => Ok(outcome.clone()),
            StubResponse::Err(message) => Err(message.clone()),
        }
    }
}

/// 一对应生成物（`path` + `content` 两字段即端口的全部入参形状）。
fn generated(path: &str, content: &str) -> GeneratedFile {
    GeneratedFile {
        path: PathBuf::from(path),
        content: content.to_owned(),
    }
}

/// 构造好的两列回传值（`written` / `unchanged` 各一项，断言「原样转出」不被改写）。
fn outcome_fixture() -> ArchiApiWriteOutcome {
    ArchiApiWriteOutcome {
        written: vec!["crates/api/src/lib.i.rs".to_owned()],
        unchanged: vec!["crates/api/src/widget.i.rs".to_owned()],
    }
}

/// 正向：经 `Arc<dyn ArtifactWriter>` 调用后桩收到 `root` 原值、`files` 逐项（`path` /
/// `content`）相等，回传的两列原样透出——一方法的签名形态与 trait object 均可调用。
#[test]
fn 端口桩实现收到root原值与files逐项且回传值原样() {
    let stub = Arc::new(StubWriter::returning(outcome_fixture()));
    let writer: Arc<dyn ArtifactWriter> = stub.clone();
    let root = Path::new("/repo/fixture");
    let files = [
        generated("crates/api/src/lib.i.rs", "// 生成物\n"),
        generated("crates/api/lib.i.rs", "// 批量产物\n"),
    ];

    let outcome = writer.write(root, &files).expect("桩恒 Ok");

    assert_eq!(outcome, outcome_fixture(), "两列原样透出（零改写、零补值）");
    let calls = stub.calls();
    assert_eq!(calls.len(), 1, "trait object 调用恰一次");
    let (received_root, received_files) = &calls[0];
    assert_eq!(received_root, root, "`root` 原值透传（端口不自造锚点）");
    assert_eq!(received_files.len(), files.len(), "逐份透传");
    for (received, expected) in received_files.iter().zip(files.iter()) {
        assert_eq!(received, expected, "`path` / `content` 逐字段相等");
    }
}

/// 边界：`files = &[]`（空批）与不存在的 `root`——桩被调用恰一次、收到零元素；端口不做
/// 空集裁量（零产出合法性归 `render_all`）、不做 root 有效性判定（判定归壳层实现）。
#[test]
fn 端口空批与不存在root零前置校验() {
    let stub = Arc::new(StubWriter::returning(ArchiApiWriteOutcome {
        written: Vec::new(),
        unchanged: Vec::new(),
    }));
    let missing = Path::new("/repo/does-not-exist/at/all");

    let outcome = stub.write(missing, &[]).expect("空批 + 不存在 root 仍 Ok");

    assert!(
        outcome.written.is_empty() && outcome.unchanged.is_empty(),
        "两列空"
    );
    let calls = stub.calls();
    assert_eq!(calls.len(), 1, "端口不替调用方裁量空集（仍被调用一次）");
    assert_eq!(calls[0].0, missing, "root 原值透传（零前置校验）");
    assert!(calls[0].1.is_empty(), "收到零元素");
}

/// 异常：桩返回 `Err("写入失败（…）")` ⇒ 调用方拿到 `Err` 原文（错误面是 `String`，非
/// `ApiError`），零 panic、无部分结果泄漏。
#[test]
fn 端口err原文透传零panic() {
    let message =
        "写入失败（crates/api/src/lib.i.rs）：父路径被同名文件占位，此前已写入 1 份，不回滚";
    let stub = StubWriter::failing(message);

    let error = stub
        .write(
            Path::new("/repo"),
            &[generated("crates/api/lib.i.rs", "x\n")],
        )
        .expect_err("桩的 Err 必须透出");

    assert_eq!(error, message, "错误串原文（零包装、零默认值）");
    assert!(
        !error.contains("ApiError"),
        "错误面是 `String` 而非 `ApiError`（端口不持判定域类型）：{error}"
    );
    assert_eq!(
        stub.calls().len(),
        1,
        "Err 路径亦记录了入参（无部分结果泄漏）"
    );
}

/// 正向（源码锚，AC-4）：`mod.rs` 全文零 `fs::write` / 零 `create_dir_all` / 零
/// `std::process` / 零 `Command::new`——端口是纯类型，crate 的「契约面纯读」纪律不因新增
/// trait 破口。
#[test]
fn 端口零写盘纪律源码锚() {
    let source = include_str!("mod.rs");
    for forbidden in [
        "fs::write",
        "create_dir_all",
        "std::process",
        "Command::new",
    ] {
        assert!(
            !source.contains(forbidden),
            "`api/mod.rs` 零写盘 / 零 spawn 字面 `{forbidden}`（端口是类型，不是实现）"
        );
    }
}

/// 边界（源码锚）：现存 `fs::` 用法仍**只有读面**（唯一一处 `fs::read_to_string`）；端口
/// 段落内零 `fs::` 命中；`ArtifactWriter` 定义紧随 `GeneratedFile`（同文件内
/// `struct GeneratedFile` 之后首个 `pub trait` 即它）。
#[test]
fn 端口段落零fs命中且紧随generated_file() {
    let source = include_str!("mod.rs");
    let read_only = [
        "fs::read_to_string",
        "fs::read(",
        "fs::metadata",
        "fs::read_dir",
    ];
    for (index, line) in source.lines().enumerate() {
        if !line.contains("fs::") {
            continue;
        }
        assert!(
            read_only.iter().any(|allowed| line.contains(allowed)),
            "第 {} 行的 `fs::` 只允许读面用法：{line}",
            index + 1
        );
    }

    let generated_at = source
        .find("pub struct GeneratedFile")
        .expect("GeneratedFile 在案");
    let writer_at = source
        .find("pub trait ArtifactWriter")
        .expect("端口 trait 在案");
    assert!(writer_at > generated_at, "端口定义在 `GeneratedFile` 之后");
    let between = &source[generated_at..writer_at];
    assert!(
        !between.contains("pub trait"),
        "`GeneratedFile` 之后的首个 `pub trait` 即 `ArtifactWriter`（相邻落位）"
    );
    assert!(
        !between.contains("fn write("),
        "端口段落之外无第二份 `write` 签名"
    );
}

/// 异常（源码锚，反向禁字面）：文件内零 `write_all` / 零 `OpenOptions` / 零 `remove_file`
/// （防「换一种写盘 API 绕过字面锚」）；`ArchiApiWriteOutcome` 只经 `use crate::dto::…`
/// 引入（不自造第二份结果类型）。
#[test]
fn 端口反向禁字面与结果类型单一() {
    let source = include_str!("mod.rs");
    for forbidden in ["write_all", "OpenOptions", "remove_file", "File::create"] {
        assert!(
            !source.contains(forbidden),
            "防绕过：`api/mod.rs` 零 `{forbidden}`"
        );
    }
    assert_eq!(
        source.matches("ArchiApiWriteOutcome").count(),
        2,
        "结果类型只有两处：`use crate::dto::{{…}}` 名单 + 端口签名的返回位（零第二份定义）"
    );
    assert!(
        !source.contains("struct ArchiApiWriteOutcome")
            && !source.contains("type ArchiApiWriteOutcome"),
        "不自造第二份结果类型"
    );
}

// ---------------------------------------------------------------------------
// 出口面单点（`lib.rs` 的 `pub use api::{…}`）：`ArtifactWriter` 经 crate 根可达
// ---------------------------------------------------------------------------

/// 正向：`crate::ArtifactWriter` 可作 `dyn` 使用且可调用——再导出不是第二处定义。
#[test]
fn 出口面_crate根端口可作dyn使用() {
    let stub = StubWriter::returning(outcome_fixture());
    let writer: Arc<dyn crate::ArtifactWriter> = Arc::new(stub);
    let outcome = writer
        .write(
            Path::new("/repo"),
            &[generated("crates/api/lib.i.rs", "x\n")],
        )
        .expect("经 crate 根的同一 trait 可调用");
    assert_eq!(
        outcome,
        outcome_fixture(),
        "与 `api::ArtifactWriter` 同实现"
    );
}

/// 边界：类型同一性——`Arc<dyn crate::ArtifactWriter>` 与
/// `Arc<dyn crate::api::ArtifactWriter>` 可互赋值（同一 trait 的两种路径），证明根导出来自
/// `pub use api::{…}` 而非别名新建。
#[test]
fn 出口面两路径互赋值证同一性() {
    let stub = Arc::new(StubWriter::returning(outcome_fixture()));
    let from_root: Arc<dyn crate::ArtifactWriter> = stub.clone();
    let via_api: Arc<dyn crate::api::ArtifactWriter> = from_root;
    let back_to_root: Arc<dyn crate::ArtifactWriter> = via_api;
    back_to_root
        .write(Path::new("/repo"), &[])
        .expect("两路径互赋值后仍可调用");
    let calls = stub.calls();
    assert_eq!(calls.len(), 1, "两条路径指向同一实例（调用落到同一桩）");
    assert!(
        calls[0].1.is_empty(),
        "空批原样透传（同一 trait 的两种路径，零复制、零包装）"
    );
}

/// 异常（源码锚）：`lib.rs` 内零 `as ArtifactWriter` / 零二次 `pub trait ArtifactWriter` /
/// 零 `type ArtifactWriter =`（禁别名与影子定义）；既有 `pub use api::{…}` 名单的其余名字
/// 逐字不变（出口面只增一名）。
#[test]
fn 出口面零别名与既有名单逐字不变() {
    let source = include_str!("../lib.rs");
    for forbidden in [
        "as ArtifactWriter",
        "pub trait ArtifactWriter",
        "type ArtifactWriter =",
    ] {
        assert!(
            !source.contains(forbidden),
            "`lib.rs` 零别名 / 零影子定义 `{forbidden}`"
        );
    }

    let block_start = source
        .find("pub use api::{")
        .expect("`pub use api::{…}` 在案");
    let block_end = block_start + source[block_start..].find("};").expect("再导出块收口");
    let block = &source[block_start..block_end];
    assert_eq!(
        block.matches("ArtifactWriter").count(),
        1,
        "再导出块内该名恰一处（只增一名）"
    );
    for name in [
        "api_ref",
        "api_ref_of",
        "artifact_check",
        "bootstrap",
        "check as api_check",
        "findings",
        "load_contracts",
        "meta",
        "render_all",
        "ApiCheckInput",
        "ApiError",
        "ApiMeta",
        "ApiSnapshot",
        "BootstrapDrafts",
        "GeneratedFile",
    ] {
        assert!(
            block.contains(name),
            "既有出口名 `{name}` 逐字不变：{block}"
        );
    }
}
/// 异常（AC-11）：`enum` 数组条目在装载期已被写闸拒收（`render_all` 结构上收不到）⇒
/// `def_shape` 内 `"enum"` 数组触发支源码自证零命中；索引类目键已随索引退役（零新增键）。
#[test]
fn render_all的def_shape零enum数组支() {
    let source = include_str!("mod.rs");
    let def_shape_body = source
        .split("fn def_shape(")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("`def_shape` 函数体在案");
    assert!(
        !def_shape_body.contains("contains_key(\"enum\")")
            && !def_shape_body.contains("[\"enum\"]"),
        "`def_shape` 内零 `enum` 数组触发支（条目在装载期即被拒）：\n{def_shape_body}"
    );
    assert!(
        def_shape_body.contains("is_closed_enum("),
        "`enum` 类目的唯一触发点是 `oneOf` / `anyOf` 全 `const`：\n{def_shape_body}"
    );

    // 写闸拒收：`enum` 数组条目进不了 `render_all`
    let temp = TempDir::new("render-all-legacy-enum");
    temp.write_model(
        "[element.\"App.Core.Legacy\"]
kind = \"module\"
path = [\"src/legacy/\"]
",
    );
    temp.write_pair_schema(
        "App.Core.Legacy",
        &mirrored_schema_text("App.Core.Legacy", r##""Plain": {"enum": ["a", "b"]}"##, ""),
    );
    temp.write("src/legacy/lib.rs", "pub fn f() {}\n");
    let elements = [element("App.Core.Legacy", &["src/legacy/"])];
    let error = match load_contracts(temp.root(), &elements) {
        Ok(_) => panic!("`enum` 数组条目应在装载期被写闸拒收"),
        Err(error) => error,
    };
    match error {
        ApiError::Contract(message) => {
            assert!(message.contains("enum"), "文案点名退役写法：{message}")
        }
        other => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 生成面换面（AC-1 / AC-7）：`render_all` 取 `paths::generation_entry`——声明即信任，
// 但只有一条解析链
// ---------------------------------------------------------------------------

/// 单元素模型 + 两资产 + 声明式入口的夹具（生成面用例的公共形态）。
fn trust_model(temp: &TempDir, fqn: &str, entry: &str) {
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
api = \"declared\"
entry = \"{entry}\"
path = [\"crates/core/widget/\"]
"
    ));
    temp.write_pair(fqn);
}

/// 生成物清单（repo 相对串；`.i.rs` / `.i.ts` 两份形态）。
fn generated_rel(root: &Path, files: &[crate::api::GeneratedFile]) -> Vec<String> {
    files
        .iter()
        .filter(|file| {
            file.path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".i.rs") || name.ends_with(".i.ts"))
        })
        .map(|file| super::display(root, &file.path))
        .collect()
}

/// 正向（AC-1）：声明 `entry` 而入口**未落盘**与入口**真实在盘**两态渲染结果逐字相等
/// ——生成物的输入面是契约，不是入口源文；声明即信任只决定「产不产」。
#[test]
fn render_all声明未落盘与在盘同内容() {
    let temp = TempDir::new("render-all-trust-content");
    let fqn = "App.Core.Widget";
    let entry = "crates/core/widget/src/lib.rs";
    trust_model(&temp, fqn, entry);

    let render_once = || {
        let elements = [element(fqn, &["crates/core/widget/"])];
        let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
        render_all(temp.root(), &snapshot).expect("渲染应成功")
    };
    let pick_generated = |files: Vec<crate::api::GeneratedFile>| {
        files
            .into_iter()
            .find(|file| {
                file.path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name == "lib.i.rs")
            })
            .expect("声明即信任应产出入口同级 `.i.rs`")
    };

    let absent = pick_generated(render_once());
    assert_eq!(
        super::display(temp.root(), &absent.path),
        "crates/core/widget/src/lib.i.rs",
        "落点 = `<入口主干>.i.rs`（入口同级）"
    );
    assert!(!absent.content.is_empty(), "生成物内容非空");

    temp.write(
        entry,
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    let present = pick_generated(render_once());
    assert_eq!(present.path, absent.path, "入口落盘不改变落点");
    assert_eq!(
        present.content, absent.content,
        "「入口未落盘」与「入口在盘」两态渲染结果逐字相等（生成物只取决于契约）"
    );
}

/// 正向（AC-1 检查面零波及）：`bootstrap` 对「声明 `entry` 未落盘」的元素仍失败，文案取
/// `entry_problem_reason` 的「不在盘上」；`element_symbols` 对同元素零符号——生成面换面
/// 零波及这两处（两处仍调 `entry_state`）。
#[test]
fn 声明未落盘零波及bootstrap与符号集() {
    let temp = TempDir::new("declared-not-on-disk-check-face");
    let fqn = "App.Core.Widget";
    let entry = "crates/core/widget/src/lib.rs";
    trust_model(&temp, fqn, entry);

    let elements = [element(fqn, &["crates/core/widget/"])];
    match bootstrap(temp.root(), fqn) {
        Err(ApiError::Element(message)) => {
            assert!(
                message.contains("不在盘上"),
                "文案取 `entry_problem_reason` 的 NotOnDisk 措辞：{message}"
            );
            assert!(message.contains(entry), "文案点名声明入口串：{message}");
            assert!(
                message.contains("无可用入口"),
                "文案点名「无可用入口」：{message}"
            );
        }
        other => panic!("{fqn} 应报 Element 错误，实际：{other:?}"),
    }
    let mut declared = element(fqn, &["crates/core/widget/"]);
    declared.entry = Some(entry.to_owned());
    assert!(
        super::element_symbols(temp.root(), &elements, &declared).is_empty(),
        "检查面无可用入口 ⇒ 符号集为空（缺口由 `apiEntryMissing` 报）"
    );
}

/// 正向 / 异常（AC-7 可执行面）：零产出**五成因**逐条零 `.i.*`——五项之外「已声明
/// `entry` 的新模块」不在清单内（A 的回退挡在这里）。
#[test]
fn 零产出五成因逐条且声明即信任不在其中() {
    // ① `path` 空（容器元素零参与）
    let temp = TempDir::new("zero-output-empty-path");
    let fqn = "App.Core.Empty";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"declared\"\n"
    ));
    let elements = [element(fqn, &[])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(
        generated_rel(temp.root(), &files).is_empty(),
        "成因① `path` 空 ⇒ 零 `.i.*`"
    );
    assert!(
        files.is_empty(),
        "索引已退役 ⇒ 零生成物（成因① 只剩空清单）"
    );

    // ② 未写 `.schema.json`（接口面不存在）
    let temp = TempDir::new("zero-output-no-schema");
    let fqn = "App.Core.NoSchema";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"declared\"\npath = [\"crates/core/widget/\"]\n"
    ));
    temp.write_contract(fqn, &doc_of(fqn));
    let elements = [element(fqn, &["crates/core/widget/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(
        generated_rel(temp.root(), &files).is_empty(),
        "成因② 无 `.schema.json` ⇒ 零 `.i.*`"
    );

    // ③ 接口面留白（`$defs` / ops / reexports 全空）
    let temp = TempDir::new("zero-output-blank-api");
    let fqn = "App.Core.Blank";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"declared\"\npath = [\"crates/core/widget/\"]\n"
    ));
    temp.write_pair_schema(fqn, &empty_schema(fqn));
    temp.write("crates/core/widget/src/lib.rs", "pub fn run() {}\n");
    let elements = [element(fqn, &["crates/core/widget/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(
        generated_rel(temp.root(), &files).is_empty(),
        "成因③ 接口面留白 ⇒ 零 `.i.*`（零 pub 项的生成物会触发 `unused_imports`）"
    );
    assert!(
        files.is_empty(),
        "成因③ 零 `.i.*` 即零生成物（缺的是实现，不是归属）"
    );

    // ④ 目录型根未声明 `entry`（旧「约定候选」派生已整批退役 ⇒ 零落点）
    let temp = TempDir::new("zero-output-dir-root");
    let fqn = "App.Backend.GeneratedBindings";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"none\"\npath = [\"crates/core/generated/\"]\n"
    ));
    let elements = [element(fqn, &["crates/core/generated/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(
        generated_rel(temp.root(), &files).is_empty(),
        "成因④ 目录型根零落盘 ⇒ 零 `.i.*`（不造语言 / 位置启发式）"
    );

    // ⑤ `entry = "none"`（明说无入口）
    let temp = TempDir::new("zero-output-disabled");
    let fqn = "App.Core.Malformed";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"declared\"\nentry = \"none\"\npath = [\"crates/core/widget/\"]\n"
    ));
    temp.write_pair(fqn);
    let elements = [element(fqn, &["crates/core/widget/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert!(
        generated_rel(temp.root(), &files).is_empty(),
        "成因⑤ `entry = \"none\"` ⇒ 零 `.i.*`"
    );

    // 非成因（异常面）：已声明 `entry` 的新模块产出 `.i.rs`
    let temp = TempDir::new("zero-output-declared-trusted");
    let fqn = "App.Core.Widget";
    trust_model(&temp, fqn, "crates/core/widget/src/lib.rs");
    let elements = [element(fqn, &["crates/core/widget/"])];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");
    assert_eq!(
        generated_rel(temp.root(), &files),
        vec!["crates/core/widget/src/lib.i.rs".to_owned()],
        "声明即信任不在五成因内（A 的回退挡在这里）"
    );
}

// ---------------------------------------------------------------------------
// 键集封闭四子闸与装配面（AC2 / AC7 / AC9）：bootstrap 闭环、本地别名停摆、契约面两 op
// ---------------------------------------------------------------------------

#[test]
fn bootstrap的outcome草稿原样过写闸() {
    let temp = TempDir::new("bootstrap-throw-two-slots");
    let fqn = "App.Core.Outcomes";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/outcomes/src/lib.rs\"
path = [\"src/outcomes/\"]
"
    ));
    temp.write(
        "src/outcomes/src/lib.rs",
        concat!(
            "pub fn fetch() -> Result<String, String> { Ok(String::new()) }\n",
            "pub struct Config;\n",
            "pub fn load_config() -> Result<Config, String> { Ok(Config) }\n"
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    let fetch = &value["properties"]["fetch"]["x-function"];
    assert_eq!(
        fetch["returns"],
        serde_json::json!({"type": "string"}),
        "正常返回走粗投影：{fetch}"
    );
    assert_eq!(
        fetch["throw"],
        serde_json::json!({"type": "string"}),
        "错误通道写到 `throw`（两槽）：{fetch}"
    );
    let load_config = &value["properties"]["load_config"]["x-function"];
    assert_eq!(
        load_config["returns"],
        serde_json::json!({"$ref": "#/$defs/Config"}),
        "具名正常返回落本文件 `$ref`：{load_config}"
    );
    assert_eq!(
        load_config["throw"],
        serde_json::json!({"type": "string"}),
        "错误通道仍是 `throw`：{load_config}"
    );
    assert!(
        !drafts.schema.contains("outcome"),
        "草稿全文零 `outcome`（错误面已拆到 `throw`）：\n{}",
        drafts.schema
    );

    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿 MUST 原样过写闸");

    // 反例：把 `returns` 改回旧的 `outcome` 信封 ⇒ 表外键 Err（规则表已空）
    let broken = drafts.schema.replace(
        "\"returns\": {\"type\": \"string\"}",
        "\"returns\": {\"x-common\": {\"note\": \"错误面\"}, \"outcome\": {\"type\": \"string\"}}",
    );
    assert_ne!(broken, drafts.schema, "反例夹具须真的改到了字面");
    let error = crate::api::schema::validate_schema(fqn, &broken)
        .expect_err("值位写 `outcome` 表外键 MUST 被拒");
    assert!(
        matches!(error, ApiError::Contract(_)),
        "写闸的错误变体仍是 Contract：{error:?}"
    );
    assert!(
        error.message().contains("outcome") && error.message().contains("不在值位允许集内"),
        "文案点名 `outcome` 与值位允许集：{}",
        error.message()
    );
}

#[test]
fn bootstrap草稿值位三种形态() {
    let temp = TempDir::new("bootstrap-shapes");
    let fqn = "App.Core.Drafts";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/drafts/src/lib.rs\"
path = [\"src/drafts/\"]
"
    ));
    temp.write(
        "src/drafts/src/lib.rs",
        concat!(
            "pub struct Config;\n",
            "pub fn bytes() -> Result<Vec<u8>, String> { Ok(Vec::new()) }\n",
            "pub fn load_config() -> Result<Config, String> { Ok(Config) }\n",
            "pub fn names() -> Option<Vec<String>> { None }\n"
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("三种返回值形态的草稿全过写闸");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    let bytes = &value["properties"]["bytes"]["x-function"];
    assert_eq!(
        bytes["returns"],
        serde_json::json!({"type": "array", "items": {"type": "integer"}}),
        "`Result<Vec<u8>, String>` 的正常返回是 `array` + `items`：{bytes}"
    );
    assert_eq!(
        bytes["throw"],
        serde_json::json!({"type": "string"}),
        "错误通道是 `string`：{bytes}"
    );

    let config = &value["properties"]["load_config"]["x-function"];
    assert_eq!(
        config["returns"],
        serde_json::json!({"$ref": "#/$defs/Config"}),
        "`Result<Config, String>` 的正常返回是本文件 `$ref`：{config}"
    );
    assert_eq!(
        config["throw"],
        serde_json::json!({"type": "string"}),
        "错误通道是 `string`：{config}"
    );

    let names = &value["properties"]["names"]["x-function"];
    assert_eq!(
        names["returns"],
        serde_json::json!({"type": "array", "items": {"type": "string"}}),
        "`Option<Vec<String>>` 是粗投影（不落可空轴）：{names}"
    );
    assert!(
        names.get("throw").is_none(),
        "无错误通道的函数不写 `throw` 键：{names}"
    );
}

/// 异常（AC3 / B1 停摆）：`$defs` 含本地别名 `{\"$ref\": \"#/$defs/Alpha\"}` ⇒
/// `load_contracts` 直接 `Err(ApiError::Contract(..))` 并点名本地别名——零半真报告、零生成物
/// （快照结构上不存在，判据面收不到）。
#[test]
fn load_contracts本地别名停摆() {
    let temp = TempDir::new("load-local-alias");
    let fqn = "App.Core.Alias";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]\nkind = \"module\"\npath = [\"src/alias/\"]\n"
    ));
    temp.write_pair_schema(
        fqn,
        &mirrored_schema_text(
            fqn,
            r##""Alpha": {"type": "object", "properties": {}}, "Alias": {"$ref": "#/$defs/Alpha"}"##,
            "",
        ),
    );
    temp.write("src/alias/lib.rs", "pub struct Alpha;\n");

    let elements = [element(fqn, &["src/alias/"])];
    let error = load_contracts(temp.root(), &elements).expect_err("本地别名 MUST 中止装载");
    assert!(
        matches!(error, ApiError::Contract(_)),
        "装载期错误变体是 Contract：{error:?}"
    );
    assert!(
        error.message().contains("本地别名"),
        "文案点名本地别名族：{}",
        error.message()
    );
    assert!(
        error.message().contains("#/$defs/Alpha"),
        "文案点名原文（改到那一行）：{}",
        error.message()
    );
}

/// 正常（AC9 契约面零 delta）：`Backend.Core.Archi` 的两个纯标量 op 经 crate 根可达且行为
/// 零回归；crate 根的五个再导出名逐条在册（接口面无新增导出 / 零具名类型）。
#[test]
fn 契约面两op经crate根零回归() {
    assert!(crate::is_fqn("App.Core.Export"), "`is_fqn` 经 crate 根可用");
    assert!(!crate::is_fqn(""), "空串不是 FQN（边界零回归）");
    assert!(
        crate::is_identifier("file_stem"),
        "`is_identifier` 经 crate 根可用"
    );
    assert!(
        !crate::is_identifier("1bad"),
        "数字开头不是标识符（边界零回归）"
    );

    let source = include_str!("../lib.rs");
    for name in [
        "pub use api::contract::is_identifier;",
        "pub use api::paths::{is_fqn, schema_fqn};",
        "pub use api::schema::validate_schema;",
        "BootstrapDrafts",
    ] {
        assert!(
            source.contains(name),
            "crate 根再导出在册（零新增导出）：缺 `{name}`"
        );
    }
    let contract = include_str!("contract.rs");
    assert_eq!(
        contract.matches("pub fn is_identifier").count(),
        1,
        "`is_identifier` 定义恰一处（契约面 op，本变更零 delta）"
    );
}

/// 异常（AC-6 / AC-15）：crate 根再导出面——退役名零命中（`api_enabled` /
/// `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind` / `ArchiDriftObservation`）；
/// 档位表与元素事实的单点出口在册且经**模块路径**可达；契约面两 op 经 crate 根零回归。
#[test]
fn crate根再导出面退役名零命中() {
    let source = include_str!("../lib.rs");
    for retired in [
        "api_enabled",
        "gating_findings",
        "ArchiDriftMode",
        "ArchiObservationKind",
        "ArchiDriftObservation",
    ] {
        assert!(
            !source.contains(retired),
            "退役再导出名零命中：`{retired}`（本变更只删不加）"
        );
    }
    for kept in [
        "pub use drift::fact::{element_has_code, has_import_facts, ElementFacts};",
        "drift_severity, severity,",
        "pub use api::contract::is_identifier;",
        "pub use api::paths::{is_fqn, schema_fqn};",
    ] {
        assert!(source.contains(kept), "单点出口在册：缺 `{kept}`");
    }

    // 模块路径可达（`pub mod` + `pub fn`）：档位表两函数按元素事实分档
    assert_eq!(
        crate::drift::report::severity(ArchiApiFindingKind::ApiMissing, true).as_str(),
        "error",
        "P3 有代码 ⇒ error（档位表单点经模块路径可用）"
    );
    assert_eq!(
        crate::drift::report::severity(ArchiApiFindingKind::ApiMissing, false).as_str(),
        "warn",
        "P3 无代码 ⇒ warn（同一档位表单点）"
    );
    assert_eq!(
        crate::drift::report::drift_severity(
            crate::drift::report::ArchiDriftKind::UnusedDeclaration,
            false,
        )
        .as_str(),
        "warn",
        "漂移侧档位表单点经模块路径可用（无代码 ⇒ warn）"
    );

    // 元素事实三件经模块路径可取（零新增根级再导出、零第二份判据）
    let _element_has_code: fn(&Path, &ArchiElement) -> bool = crate::drift::fact::element_has_code;
    let _has_import_facts: fn(&[crate::scan::DependencyEdge], &str) -> bool =
        crate::drift::fact::has_import_facts;
    let facts = crate::drift::fact::ElementFacts::default();
    assert!(
        !facts.has_code("App.Core.Absent"),
        "空事实集合 ⇒ 零元素有代码（零 panic）"
    );
    assert!(
        !facts.unresolved("App.Core.Absent"),
        "空事实集合 ⇒ 零不可判元素（零 panic）"
    );
}

// ---------------------------------------------------------------------------
// 索引面退役（AC-7 / D-9）：四符号零命中 + 模块 doc 换面 + `def_shape` 可见性
// ---------------------------------------------------------------------------

/// 异常（AC-7 / D-9）：索引装配面整段删除——`index_entries` / `categories_of` /
/// `generated_path_of` / `MAX_API_WALK_DEPTH` 四符号在 `api/mod.rs` 零命中（定义 / 调用 /
/// 注释三处），`api/paths.rs` 的索引落点两符号（`index_path` / `INDEX_FILE_NAME`）同批
/// 零命中，`INDEX.toml` 字面量在两文件均零命中。
#[test]
fn 索引装配四符号零命中() {
    let source = include_str!("mod.rs");
    for retired in [
        "index_entries",
        "categories_of",
        "generated_path_of",
        "MAX_API_WALK_DEPTH",
        "INDEX.toml",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "索引面符号 `{retired}` 在 `api/mod.rs` 零命中（含注释）"
        );
    }

    let paths_source = include_str!("paths.rs");
    for retired in ["index_path", "INDEX_FILE_NAME", "INDEX.toml"] {
        assert_eq!(
            paths_source.matches(retired).count(),
            0,
            "索引落点符号 `{retired}` 在 `api/paths.rs` 零命中（含注释）"
        );
    }
}

/// 边界（AC-8 / D-9 / AC-7）：`def_shape` 可见性由 `private` 收为 `pub(crate)`（消费者移到
/// `dto::interface_asset`，同一遍历内产出 `ArchiInterfaceAsset.categories`），判序固定
/// `reexport → class → union → array / map → scalar → object`——**八形态**逐值可辨（开放
/// 字符串集，新增形状只改本函数）。
#[test]
fn def_shape可见性与八形态() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub(crate) fn def_shape(").count(),
        1,
        "`def_shape` 定义恰一处且可见性 `pub(crate)`（消费者在同 crate 的 `dto`）"
    );
    assert_eq!(
        source.matches("fn def_shape(").count(),
        1,
        "全文件仅此一处定义（零第二份形状判据）"
    );
    assert!(
        !source.contains("pub fn def_shape("),
        "`def_shape` MUST NOT 升为 crate 外出口（接口面零 delta）"
    );

    let cases = [
        (
            "透传",
            serde_json::json!({"$ref": "../App.Core.Other/App.Core.Other.schema.json#/$defs/Alpha"}),
            "reexport",
        ),
        (
            "类",
            serde_json::json!({"x-class": true, "type": "object", "properties": {}}),
            "class",
        ),
        (
            "封闭枚举",
            serde_json::json!({"oneOf": [{"const": "a"}, {"const": "b"}]}),
            "enum",
        ),
        (
            "带负载 union",
            serde_json::json!({"oneOf": [{"$ref": "#/$defs/Alpha"}, {"type": "string"}]}),
            "variant",
        ),
        ("标量", serde_json::json!({"type": "string"}), "scalar"),
        (
            "具名数组",
            serde_json::json!({"type": "array", "items": {"type": "string"}}),
            "array",
        ),
        (
            "具名字典",
            serde_json::json!({"type": "object", "additionalProperties": {"type": "string"}}),
            "map",
        ),
        (
            "对象",
            serde_json::json!({"type": "object", "properties": {}}),
            "object",
        ),
    ];
    for (label, definition, expected) in cases {
        assert_eq!(
            super::def_shape(&definition),
            expected,
            "{label}形态逐值不变：{definition}"
        );
    }

    // 判序细节：空 union 没有词 ⇒ 与带负载分支同归 `variant`，不是封闭枚举
    assert_eq!(
        super::def_shape(&serde_json::json!({"oneOf": []})),
        "variant",
        "空 union 不是封闭词表"
    );
    assert_eq!(
        super::def_shape(&serde_json::json!({"anyOf": [{"const": 1}, {"const": 2}]})),
        "enum",
        "`anyOf` 与 `oneOf` 同一判据（标量 `const` 分支）"
    );
}

/// 边界（AC-7 模块 doc 换面）：`api/mod.rs` 的模块 doc 只述两类生成物（`.i.rs` / `.i.ts`），
/// 索引装配与三类生成物的口径零命中。
///
/// 只切 `//!` 段：`///` 是函数 doc（`kind_of` 的词表共用句仍可提索引），不属模块口径。
#[test]
fn 模块doc只述两类生成物() {
    let source = include_str!("mod.rs");
    let module_doc: String = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .collect::<Vec<&str>>()
        .join("\n");
    assert!(!module_doc.is_empty(), "`api/mod.rs` 的模块 doc 在案");
    assert!(
        module_doc.contains("两类生成物"),
        "模块 doc 只述两类生成物（`.i.rs` / `.i.ts`）：{module_doc}"
    );
    for retired in ["索引装配", "三类生成物", "INDEX.toml"] {
        assert!(
            !module_doc.contains(retired),
            "模块 doc 零 `{retired}`（索引面已退役）：{module_doc}"
        );
    }
}

// ---------------------------------------------------------------------------
// 父链一跳再导出别名 `reexport_aliases_of`（DD10）与 `module_refs` 目标来源（DD8）
// ---------------------------------------------------------------------------

/// op 指针的引用串（目标 = 祖先的子孙元素）。
fn op_pointer_reference(ancestor: &str, target: &str, op: &str) -> String {
    format!(
        "{}{}.schema.json#/properties/{op}",
        paths::ref_relative(ancestor, target),
        paths::leaf_name(target)
    )
}

/// 正向（AC-6 / DD10）：祖先 schema 的 `properties.<alias>` 是 op 指针且目标解回
/// `target_fqn` ⇒ 一跳别名 `{ name: <op>, element: 祖先, alias }`。
#[test]
fn reexport_aliases_of的op指针父链命中() {
    let ancestor = "App.Backend.Core.Orchestration";
    let target = "App.Backend.Core.Orchestration.Ask";
    let temp = TempDir::new("aliases-op-pointer");
    let reference = op_pointer_reference(ancestor, target, "validate");
    temp.write_schema(
        ancestor,
        &serde_json::json!({
            "$defs": {},
            "properties": {"ask_validate": {"$ref": reference}}
        })
        .to_string(),
    );
    let elements = vec![
        element(ancestor, &["crates/core/orchestration/"]),
        element(target, &["crates/core/orchestration/ask/"]),
    ];
    let aliases = super::reexport_aliases_of(temp.root(), &elements, target);
    assert_eq!(
        aliases,
        vec![crate::dto::ArchiReexportAlias {
            name: "validate".to_owned(),
            element: ancestor.to_owned(),
            alias: "ask_validate".to_owned(),
        }],
        "op 指针父链命中 → 一跳别名"
    );
}

/// 正向（AC-6 / DD10）：祖先 `$defs.<Y>` 是纯透传条目且目标同元素 ⇒ 与 op 指针同表命中的
/// `{ name: Y, element: 祖先, alias: Y }`。
#[test]
fn reexport_aliases_of的defs透传同表命中() {
    let ancestor = "App.Backend.Core.Orchestration";
    let target = "App.Backend.Core.Orchestration.Ask";
    let temp = TempDir::new("aliases-defs-passthrough");
    let reference = format!(
        "{}{}.schema.json#/$defs/Y",
        paths::ref_relative(ancestor, target),
        paths::leaf_name(target)
    );
    temp.write_schema(
        ancestor,
        &serde_json::json!({
            "$defs": {"Y": {"$ref": reference}},
            "properties": {"Y": {"$ref": "#/$defs/Y"}}
        })
        .to_string(),
    );
    let elements = vec![
        element(ancestor, &["crates/core/orchestration/"]),
        element(target, &["crates/core/orchestration/ask/"]),
    ];
    let aliases = super::reexport_aliases_of(temp.root(), &elements, target);
    assert_eq!(
        aliases,
        vec![crate::dto::ArchiReexportAlias {
            name: "Y".to_owned(),
            element: ancestor.to_owned(),
            alias: "Y".to_owned(),
        }],
        "`$defs` 透传条目与 op 指针同表命中"
    );
}

/// 边界（AC-6 / DD10）：非父链（兄弟元素）零命中；目标无祖先 ⇒ 空数组；祖先 schema 不在盘
/// / 坏 JSON / 非对象 ⇒ 跳过零报错；多级父链逐级查；同一 alias 多祖先按字典序。
#[test]
fn reexport_aliases_of的非父链与边界() {
    let root_fqn = "App.Backend.Core";
    let ancestor = "App.Backend.Core.Orchestration";
    let target = "App.Backend.Core.Orchestration.Ask";
    let sibling = "App.Backend.Core.Sibling";

    // 兄弟元素（同 crate 非祖先）再导出 ⇒ 零命中
    let sibling_export = TempDir::new("aliases-sibling");
    let reference = op_pointer_reference(sibling, target, "validate");
    sibling_export.write_schema(
        sibling,
        &serde_json::json!({
            "$defs": {},
            "properties": {"ask_validate": {"$ref": reference}}
        })
        .to_string(),
    );
    let elements = vec![
        element(sibling, &["crates/core/sibling/"]),
        element(target, &["crates/core/orchestration/ask/"]),
    ];
    assert!(
        super::reexport_aliases_of(sibling_export.root(), &elements, target).is_empty(),
        "兄弟元素不在父链上 ⇒ 零命中"
    );

    // 目标无祖先 ⇒ 空数组（无元素 / schema 不在盘）
    let empty = TempDir::new("aliases-empty");
    assert!(
        super::reexport_aliases_of(empty.root(), &[], target).is_empty(),
        "模型里无祖先元素 ⇒ 空数组"
    );
    let missing_schema = vec![element(ancestor, &["crates/core/orchestration/"])];
    assert!(
        super::reexport_aliases_of(empty.root(), &missing_schema, target).is_empty(),
        "祖先 schema 不在盘 ⇒ 跳过零报错"
    );

    // 祖先 schema 坏 JSON / 非对象 ⇒ 跳过零报错
    let broken = TempDir::new("aliases-broken");
    broken.write_schema(ancestor, "{ not json");
    assert!(
        super::reexport_aliases_of(broken.root(), &missing_schema, target).is_empty(),
        "祖先 schema 坏 JSON ⇒ 跳过"
    );
    let non_object = TempDir::new("aliases-non-object");
    non_object.write_schema(ancestor, "[1, 2, 3]");
    assert!(
        super::reexport_aliases_of(non_object.root(), &missing_schema, target).is_empty(),
        "祖先 schema 非对象 ⇒ 跳过"
    );

    // 多级父链 + 同一 alias 多祖先 ⇒ 按 `(name, element, alias)` 字典序
    let chain = TempDir::new("aliases-chain");
    let reference = op_pointer_reference(ancestor, target, "validate");
    chain.write_schema(
        ancestor,
        &serde_json::json!({
            "$defs": {},
            "properties": {"ask_validate": {"$ref": reference}}
        })
        .to_string(),
    );
    let reference_root = op_pointer_reference(root_fqn, target, "validate");
    chain.write_schema(
        root_fqn,
        &serde_json::json!({
            "$defs": {},
            "properties": {"ask_validate": {"$ref": reference_root}}
        })
        .to_string(),
    );
    let elements = vec![
        element(root_fqn, &["crates/core/"]),
        element(ancestor, &["crates/core/orchestration/"]),
        element(target, &["crates/core/orchestration/ask/"]),
    ];
    let aliases = super::reexport_aliases_of(chain.root(), &elements, target);
    assert_eq!(aliases.len(), 2, "两级父链各命中一条：{aliases:?}");
    assert_eq!(
        aliases[0].element, root_fqn,
        "字典序在前的是较短的祖先 FQN（`App.Backend.Core` < `App.Backend.Core.Orchestration`）"
    );
    assert_eq!(aliases[1].element, ancestor, "字典序在后的是较深祖先");
}

/// 正向（AC-4 / DD8）：`module_refs` 的目标来源含 `op_reexports.target_fqn` ⇒ 渲染查表
/// 含该目标元素（`module_path` 可得）。
#[test]
fn module_refs的目标来源含op_reexports() {
    let parent = "App.Backend.Core.Orchestration";
    let child = "App.Backend.Core.Orchestration.Ask";
    let schema = serde_json::json!({
        "$id": format!("{parent}.schema.json"),
        "title": parent,
        "$defs": {},
        "properties": {
            "ask_validate": {"$ref": op_pointer_reference(parent, child, "validate")}
        }
    });
    let parsed = Contract::from_schema(parent, &format!("{parent}.schema.json"), &schema);
    assert!(
        parsed.op_reexports.contains_key("ask_validate"),
        "夹具契约含一条 op reexport"
    );
    let elements = vec![element(child, &["crates/core/orchestration/ask/"])];
    let modules = super::module_refs(
        Path::new(""),
        &parsed,
        &elements,
        paths::GeneratedKind::Rust,
        "crates/core/orchestration/src/lib.rs",
    );
    let entry = modules.get(child).unwrap_or_else(|| {
        panic!(
            "op reexport 目标进查表：{:?}",
            modules.keys().collect::<Vec<_>>()
        )
    });
    assert!(
        !entry.module_path.is_empty(),
        "Rust 查表的 `module_path` 可得（否则渲染器只能退化注释）"
    );
}

// ---------------------------------------------------------------------------
// 具名容器判据单点 `container_shape` 与 `def_shape` 八形态（AC-2 / AC-7）
// ---------------------------------------------------------------------------

/// 正向（AC-2 / AC-7）：`type: "array"`（带对象型 `items`）⇒ `Some("array")`；
/// `type: "object"` ∧ 对象型 `additionalProperties` ⇒ `Some("map")`；空对象值同判，注记
/// 叠加不改变判据。
#[test]
fn container_shape的array与map两形态() {
    for (label, definition, expected) in [
        (
            "array + 对象型 items",
            serde_json::json!({"type": "array", "items": {"type": "string"}}),
            "array",
        ),
        (
            "array + 空 items 对象",
            serde_json::json!({"type": "array", "items": {}}),
            "array",
        ),
        (
            "object + 对象型 additionalProperties",
            serde_json::json!({"type": "object", "additionalProperties": {"type": "string"}}),
            "map",
        ),
        (
            "object + 空 additionalProperties 对象",
            serde_json::json!({"type": "object", "additionalProperties": {}}),
            "map",
        ),
        (
            "array + 注记叠加",
            serde_json::json!({"type": "array", "items": {"type": "string"}, "description": "说明"}),
            "array",
        ),
    ] {
        assert_eq!(
            super::container_shape(&definition),
            Some(expected),
            "{label} ⇒ `{expected}`"
        );
    }
}

/// 边界（AC-7）：非容器形态 ⇒ `None`——`object` 无 `additionalProperties` / `object` +
/// `properties` / 标量四值 / union / 透传 `$ref` / 布尔 `additionalProperties` / 非对象值。
#[test]
fn container_shape非容器形态为None() {
    let cases: [(&str, serde_json::Value); 15] = [
        (
            "object 无 additionalProperties",
            serde_json::json!({"type": "object"}),
        ),
        (
            "object + properties",
            serde_json::json!({"type": "object", "properties": {"a": {"type": "string"}}}),
        ),
        ("string", serde_json::json!({"type": "string"})),
        ("integer", serde_json::json!({"type": "integer"})),
        ("number", serde_json::json!({"type": "number"})),
        ("boolean", serde_json::json!({"type": "boolean"})),
        (
            "oneOf union",
            serde_json::json!({"oneOf": [{"const": "a"}]}),
        ),
        (
            "anyOf union",
            serde_json::json!({"anyOf": [{"type": "string"}]}),
        ),
        (
            "透传 $ref",
            serde_json::json!({"$ref": "../App/App.Other.schema.json#/$defs/Up"}),
        ),
        (
            "布尔 false additionalProperties",
            serde_json::json!({"type": "object", "additionalProperties": false}),
        ),
        (
            "布尔 true additionalProperties",
            serde_json::json!({"type": "object", "additionalProperties": true}),
        ),
        ("非对象 null", serde_json::json!(null)),
        ("非对象数组", serde_json::json!([1, 2])),
        ("非对象字符串", serde_json::json!("array")),
        ("非对象数字", serde_json::json!(1)),
    ];
    for (label, definition) in cases {
        assert_eq!(
            super::container_shape(&definition),
            None,
            "{label} ⇒ 非容器形态返回 None：{definition}"
        );
    }
}

/// 回归（AC-7 判据单点）：`api/mod.rs` 内 `pub(crate) fn container_shape(` 恰一处定义；
/// `def_shape` / `rust::shape_of` / `ts::type_block` 三处消费同一 predicate（零第二份判据）。
#[test]
fn container_shape判据单点与三处消费() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub(crate) fn container_shape(").count(),
        1,
        "`container_shape` 定义恰一处"
    );
    assert_eq!(
        source.matches("fn container_shape(").count(),
        1,
        "全文件零第二份容器判据"
    );
    assert!(
        source.contains("container_shape(definition)"),
        "`def_shape` 消费同一 predicate"
    );

    for (label, body) in [
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
        assert_eq!(
            body.matches("crate::api::container_shape(").count(),
            1,
            "{label} 消费同一 predicate 恰一处"
        );
        assert!(
            !body.contains("fn container_shape("),
            "{label} 零第二份容器判据"
        );
    }
}

/// 边界（AC-7 判序优先与计数）：`type: "array"` + `x-class: true` 与
/// `type: "object"` + `x-class: true` + 对象型 `additionalProperties` 都归 `class`（class 先于
/// array / map）；空对象与非对象值归 `object`；`$defs` 夹具增 array / map 两条后 `types`
/// 计数 5 → 7。
#[test]
fn def_shape判序优先与types计数() {
    for (label, definition, expected) in [
        (
            "array + x-class",
            serde_json::json!({"type": "array", "x-class": true, "items": {"type": "string"}}),
            "class",
        ),
        (
            "map + x-class",
            serde_json::json!({"type": "object", "x-class": true, "additionalProperties": {"type": "string"}}),
            "class",
        ),
        ("空对象", serde_json::json!({}), "object"),
        ("非对象 null", serde_json::json!(null), "object"),
        ("非对象数组", serde_json::json!([1, 2]), "object"),
        (
            "anyOf 全 const",
            serde_json::json!({"anyOf": [{"const": 1}, {"const": 2}]}),
            "enum",
        ),
    ] {
        assert_eq!(
            super::def_shape(&definition),
            expected,
            "{label} ⇒ `{expected}`：{definition}"
        );
    }

    let five = concat!(
        r#""Gate": {"type": "object", "x-class": true, "properties": {}}, "#,
        r#""Color": {"oneOf": [{"const": "red"}, {"const": "blue"}]}, "#,
        r#""Either": {"oneOf": [{"type": "object", "properties": {}}, {"type": "string"}]}, "#,
        r#""Count": {"type": "integer"}, "#,
        r#""Plain": {"type": "object", "properties": {}}"#
    );
    let (contract, _) = prepare(
        &mirrored_schema_text("App.Core.Shapes", five, ""),
        "App.Core.Shapes",
        "Backend/Core/Shapes.md",
    );
    assert_eq!(contract.types.len(), 5, "五条既有形状 ⇒ `types` 5");

    let seven = format!(
        "{five}, \"Tags\": {{\"type\": \"array\", \"items\": {{\"type\": \"string\"}}}}, \
         \"Labels\": {{\"type\": \"object\", \"additionalProperties\": {{\"type\": \"string\"}}}}"
    );
    let (contract, _) = prepare(
        &mirrored_schema_text("App.Core.Shapes", seven, ""),
        "App.Core.Shapes",
        "Backend/Core/Shapes.md",
    );
    assert_eq!(
        contract.types.len(),
        7,
        "增 array / map 两条 ⇒ `types` 计数 5 → 7（容器条目无 `$ref` 自动落 `types` 面）"
    );
}

/// 回归（AC-7 文档面）：`api/mod.rs` 的 `def_shape` doc 判序改八形态
/// （`reexport → class → union → array / map → scalar → object`），容器两形态在 doc 在案。
#[test]
fn def_shape的doc判序改八形态() {
    let source = include_str!("mod.rs");
    let anchor = source
        .find("pub(crate) fn def_shape(")
        .expect("`def_shape` 定义在案");
    let start = source[..anchor]
        .rfind("\n\n")
        .map(|index| index + 1)
        .unwrap_or(0);
    let doc = &source[start..anchor];
    assert!(
        doc.contains("`array` / `map`"),
        "doc 判序含容器两形态：{doc}"
    );
    assert!(doc.contains("八形态"), "doc 判序改八形态：{doc}");
    for needle in ["`reexport`", "`class`", "`variant`", "`scalar`", "`object`"] {
        assert!(
            doc.contains(needle),
            "doc 判序既有臂仍在案 `{needle}`：{doc}"
        );
    }
}

/// 正向（AC-5 / AC-6 契约面 `GeneratedFile`）：容器产物的 `path` + `content` 两字段——同一
/// 契约的 Rust 侧落 `pub struct Tags(pub Vec<String>);`、TS 侧落
/// `export type Tags = string[];` 于 `content`；`EmitTarget` 不因容器新增字段。
#[test]
fn render_all与render_target容器产物落content() {
    let temp = TempDir::new("render-all-container");
    temp.write_model(
        "[element.\"App.Mod\"]\nkind = \"module\"\n\
         entry = \"src/mod/mod.rs\"\npath = [\"src/mod/\"]\n",
    );
    let fqn = "App.Mod";
    let schema = mirrored_schema_text(
        fqn,
        r#""Tags": {"type": "array", "items": {"type": "string"}}, "Labels": {"type": "object", "additionalProperties": {"type": "string"}}"#,
        "",
    );
    temp.write_pair_schema(fqn, &schema);
    temp.write("src/mod/mod.rs", "pub fn f() {}\n");

    let mut declared = element(fqn, &["src/mod/"]);
    declared.entry = Some("src/mod/mod.rs".to_owned());
    let elements = [declared];
    let snapshot = load_contracts(temp.root(), &elements).expect("容器契约应装载成功");
    let files = render_all(temp.root(), &snapshot).expect("容器契约应渲染成功");

    assert_eq!(files.len(), 1, "`.rs` 入口只出 `.i.rs` 一份");
    let generated = &files[0];
    assert!(
        generated
            .path
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with("src/mod/mod.i.rs"),
        "生成物 `path` 落在入口同级的 `.i.rs`：{}",
        generated.path.display()
    );
    for needle in [
        "pub struct Tags(pub Vec<String>);",
        "pub struct Labels(pub BTreeMap<String, String>);",
        "use std::collections::BTreeMap;",
    ] {
        assert!(
            generated.content.contains(needle),
            "Rust 容器产物落于 `GeneratedFile.content`：{needle}\n{}",
            generated.content
        );
    }

    let contract = snapshot
        .contracts
        .iter()
        .find(|contract| contract.fqn == fqn)
        .expect("装载快照含 `App.Mod` 契约");
    let value = snapshot.schemas.get(fqn).expect("装载快照含接口原文");
    let target = super::emit::EmitTarget {
        kind: paths::GeneratedKind::TypeScript,
        form: paths::EntryForm::SubdirModule,
        is_public: false,
        modules: BTreeMap::new(),
    };
    let ts_content =
        super::emit::render_target(&target, contract, value, &meta(), &snapshot.schemas)
            .expect("TS 侧容器渲染应成功");
    for needle in [
        "export type Tags = string[];",
        "export type Labels = Record<string, string>;",
    ] {
        assert!(
            ts_content.contains(needle),
            "TS 容器产物落于 `content`：{needle}\n{ts_content}"
        );
    }
}

// ---------------------------------------------------------------------------
// bootstrap 草稿：伴生名过滤（B）与类型别名 RHS 投影（D2）：C3 / C7
// ---------------------------------------------------------------------------

/// 新增（AC-3）：入口引 `lib.i.rs` 内的 `pub type IsIdentifier = fn() -> bool;`，同时入口
/// 有 `pub fn is_identifier() -> bool` ⇒ 草稿 `$defs` 与 `properties` 均无 `IsIdentifier`
/// （伴生名被滤），op 本体在案，整份草稿过写闸。
#[test]
fn bootstrap伴生名过滤_IsIdentifier() {
    let temp = TempDir::new("bootstrap-companion");
    let fqn = "App.Core.Companion";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"crates/core/companion/src/lib.rs\"
path = [\"crates/core/companion/\"]
"
    ));
    temp.write(
        "crates/core/companion/src/lib.rs",
        "#[path = \"../../companion.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n\
         pub fn is_identifier() -> bool {\n    true\n}\n",
    );
    temp.write(
        "crates/core/companion.i.rs",
        "pub type IsIdentifier = fn() -> bool;\n",
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");
    assert!(
        value["$defs"].get("IsIdentifier").is_none(),
        "伴生名 MUST NOT 进 `$defs`（否则与 `<F>` 重名）：{}",
        value["$defs"]
    );
    assert!(
        value["properties"].get("IsIdentifier").is_none(),
        "伴生名 MUST NOT 进 `properties` 镜像：{}",
        value["properties"]
    );
    assert!(
        value["properties"]["is_identifier"]["x-function"].is_object(),
        "op 本体在案：{}",
        value["properties"]
    );
    assert!(
        !drafts.schema.contains("IsIdentifier"),
        "整份草稿零 `IsIdentifier`：\n{}",
        drafts.schema
    );

    crate::api::schema::validate_schema(fqn, &drafts.schema)
        .expect("过滤后的草稿 MUST 过写闸（若仍出 IsIdentifier，`verify_companions` 会报重名）");
}

/// 新增（AC-3）：同元素真类型 `pub struct Config;` 不被误伤（`$defs.Config` 为原模板 +
/// `properties` 零冲突）；冲突夹具 `pub fn walk_run` + `pub struct WalkRun`（以及
/// `pub type` / `pub enum` 两形态）⇒ 丢类型保 op，两份草稿均过写闸。
#[test]
fn bootstrap真类型不误伤与冲突丢类型保op() {
    // ① 真类型不误伤
    let temp = TempDir::new("bootstrap-real-type");
    let fqn = "App.Core.RealType";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"crates/core/reality/src/lib.rs\"
path = [\"crates/core/reality/\"]
"
    ));
    temp.write(
        "crates/core/reality/src/lib.rs",
        "#[path = \"../../reality.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n\
         pub fn is_identifier() -> bool {\n    true\n}\npub struct Config;\n",
    );
    temp.write(
        "crates/core/reality.i.rs",
        "pub type IsIdentifier = fn() -> bool;\n",
    );
    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");
    assert_eq!(
        value["$defs"]["Config"],
        serde_json::json!({"type": "object", "description": ""}),
        "真类型仍落原模板：{}",
        value["$defs"]["Config"]
    );
    assert_eq!(
        value["properties"]["Config"],
        serde_json::json!({"$ref": "#/$defs/Config"}),
        "真类型的 `properties` 镜像同形：{}",
        value["properties"]["Config"]
    );
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿过写闸");

    // ② 冲突夹具：op 与类型同名（三形态）⇒ 丢类型保 op
    let bodies = [
        ("struct", "pub struct WalkRun;\n"),
        ("type", "pub type WalkRun = u8;\n"),
        ("enum", "pub enum WalkRun {\n    A,\n}\n"),
    ];
    for (label, type_decl) in bodies {
        let conflict = TempDir::new(&format!("bootstrap-conflict-{label}"));
        let fqn = "App.Core.Conflict";
        conflict.write_model(&format!(
            "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/conflict/src/lib.rs\"
path = [\"src/conflict/\"]
"
        ));
        conflict.write(
            "src/conflict/src/lib.rs",
            &format!("pub fn walk_run() -> bool {{\n    true\n}}\n{type_decl}"),
        );

        let drafts = bootstrap(conflict.root(), fqn).expect("起草应成功");
        let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");
        assert!(
            value["properties"]["walk_run"]["x-function"].is_object(),
            "{label}：op `walk_run` 保留在 `properties`：{}",
            value["properties"]
        );
        assert!(
            value["$defs"].get("WalkRun").is_none(),
            "{label}：`WalkRun` 静默丢弃（丢类型保 op）：{}",
            value["$defs"]
        );
        assert!(
            value["properties"].get("WalkRun").is_none(),
            "{label}：`properties` 侧零镜像：{}",
            value["properties"]
        );
        crate::api::schema::validate_schema(fqn, &drafts.schema)
            .unwrap_or_else(|error| panic!("{label}：冲突丢类型后的草稿过关：{}", error.message()));
    }
}

/// 边界（AC-3）：名单用 `naming::function_alias`（与写闸同源），不按 `.i.rs` / `Protocol`
/// 后缀猜；构造器不进名单（`pub struct New` 保留）；`schema_draft` 体内现算名单且签名逐字
/// 不变（恰 1 处）。
#[test]
fn bootstrap伴生名过滤名单同源与不按后缀猜() {
    let temp = TempDir::new("bootstrap-companion-source");
    let fqn = "App.Core.Companions";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"crates/core/companions/src/lib.rs\"
path = [\"crates/core/companions/\"]
"
    ));
    temp.write(
        "crates/core/companions/src/lib.rs",
        "#[path = \"../../companions.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n\
         pub fn is_identifier() -> bool {\n    true\n}\npub fn new() -> bool {\n    true\n}\n",
    );
    temp.write(
        "crates/core/companions.i.rs",
        concat!(
            "pub struct LocalArchiCheck;\n",
            "pub enum Mode {\n    A,\n}\n",
            "pub struct CatalogProtocol;\n",
            "pub struct AgentProviderProtocol;\n",
            "pub struct WidgetProtocol;\n",
            "pub struct WidgetConstructor;\n",
            "pub struct New;\n",
            "pub type IsIdentifier = fn() -> bool;\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");
    for kept in [
        "LocalArchiCheck",
        "Mode",
        "CatalogProtocol",
        "AgentProviderProtocol",
        "WidgetProtocol",
        "WidgetConstructor",
        "New",
    ] {
        assert!(
            value["$defs"].get(kept).is_some(),
            "`{kept}` 保留在 `$defs`（不按 `.i.rs` / `Protocol` / `Constructor` 后缀猜）：{}",
            value["$defs"]
        );
    }
    assert!(
        value["$defs"].get("IsIdentifier").is_none(),
        "`.i.rs` 内的 `IsIdentifier` 被滤只因它是 `is_identifier` 的伴生名"
    );
    assert!(
        value["properties"].get("new").is_none(),
        "构造器 `new` 不起草成模块 op：{}",
        value["properties"]
    );

    // 源码自证：名单在体内现算、与写闸同源、签名逐字不变（恰 1 处）
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String")
            .count(),
        1,
        "`schema_draft` 签名逐字不变且恰 1 处"
    );
    let body = source
        .split_once("fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String {")
        .expect("`schema_draft` 在案")
        .1
        .split_once("\n}\n")
        .expect("`schema_draft` 体收口")
        .0;
    assert!(
        body.contains("naming::function_alias(") && body.contains("contract::is_constructor("),
        "名单与写闸同源（`naming::function_alias` + `contract::is_constructor`），零手写 pascal：\n{body}"
    );
    assert!(
        !body.contains("to_uppercase") && !body.contains("to_ascii_uppercase"),
        "`schema_draft` 体内零手写 pascal：\n{body}"
    );
}

/// 新增（AC-4）：类型别名 RHS 的标量 / 容器投影——`u32` → `integer`、`Vec<String>` →
/// `array` + `items`、`BTreeMap<String, u8>` → `object` + `additionalProperties`、
/// `bool` / `f64` / `&str` 逐项；每个类型 `properties` 带同名 `$ref` 镜像；整份草稿过写闸。
#[test]
fn bootstrap草稿类型别名RHS投影_标量容器() {
    let temp = TempDir::new("bootstrap-alias-scalar");
    let fqn = "App.Core.AliasScalar";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/alias/src/lib.rs\"
path = [\"src/alias/\"]
"
    ));
    temp.write(
        "src/alias/src/lib.rs",
        concat!(
            "pub type Count = u32;\n",
            "pub type Names = Vec<String>;\n",
            "pub type Labels = BTreeMap<String, u8>;\n",
            "pub type Flag = bool;\n",
            "pub type Ratio = f64;\n",
            "pub type Text = &str;\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿过写闸");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    let expected = [
        ("Count", serde_json::json!({"type": "integer"})),
        (
            "Names",
            serde_json::json!({"type": "array", "items": {"type": "string"}}),
        ),
        (
            "Labels",
            serde_json::json!({"type": "object", "additionalProperties": {"type": "integer"}}),
        ),
        ("Flag", serde_json::json!({"type": "boolean"})),
        ("Ratio", serde_json::json!({"type": "number"})),
        ("Text", serde_json::json!({"type": "string"})),
    ];
    for (name, entry) in expected {
        assert_eq!(
            value["$defs"][name], entry,
            "`{name}` 的条目层投影：{}",
            value["$defs"][name]
        );
        assert_eq!(
            value["properties"][name],
            serde_json::json!({"$ref": format!("#/$defs/{name}")}),
            "`{name}` 的 `properties` 镜像在场：{}",
            value["properties"][name]
        );
    }
}

/// 新增（AC-4）：具名 / 元组 / 泛型壳三形态——`Vec<Mode>` 的 `items` 走值位 `$ref`；
/// 元组落 `x-common` 的「待剪枝：<Tuple 原文>」；`Pin<Box<…>>` / `Arc<…>` 落
/// 「待剪枝：类型别名 → <末段名>」（`Named` 条目不写 `type` 键）；整份草稿过写闸。
#[test]
fn bootstrap草稿类型别名RHS投影_具名元组泛型壳() {
    let temp = TempDir::new("bootstrap-alias-named");
    let fqn = "App.Core.AliasNamed";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/aliasnamed/src/lib.rs\"
path = [\"src/aliasnamed/\"]
"
    ));
    temp.write(
        "src/aliasnamed/src/lib.rs",
        concat!(
            "pub enum Mode {\n    A,\n}\n",
            "pub type Wrap = Vec<Mode>;\n",
            "pub type NodeKey = (String, u32, ChangeStepKind, u32);\n",
            "pub type Pinned = Pin<Box<Mode>>;\n",
            "pub type Shared = Arc<Mode>;\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿过写闸");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    assert_eq!(
        value["$defs"]["Wrap"],
        serde_json::json!({"type": "array", "items": {"$ref": "#/$defs/Mode"}}),
        "`items` 是值位，`$ref` 在那里合法：{}",
        value["$defs"]["Wrap"]
    );
    assert_eq!(
        value["$defs"]["NodeKey"],
        serde_json::json!({
            "x-common": {"note": "待剪枝：(String, u32, ChangeStepKind, u32)"}
        }),
        "元组落 `x-common` 注记（原文来自 `quote_like` 的 Tuple 臂）：{}",
        value["$defs"]["NodeKey"]
    );
    assert_eq!(
        value["$defs"]["Pinned"],
        serde_json::json!({"x-common": {"note": "待剪枝：类型别名 → Pin"}}),
        "泛型壳落 `Named` 注记：{}",
        value["$defs"]["Pinned"]
    );
    assert_eq!(
        value["$defs"]["Shared"],
        serde_json::json!({"x-common": {"note": "待剪枝：类型别名 → Arc"}}),
        "`Arc` 同一形态：{}",
        value["$defs"]["Shared"]
    );
    for name in ["NodeKey", "Pinned", "Shared"] {
        assert!(
            value["$defs"][name].get("type").is_none(),
            "`Named` / `Unknown` 条目不写 `type` 键：{}",
            value["$defs"][name]
        );
    }
}

/// 边界（AC-4）：识别条件 `kind == Type ∧ face == Type ∧ returns 非缺省` 的正反两面——
/// `type Unit = ()`（`Unknown("()")` 算缺省）与 `struct`（face `Both`）/ `enum`（kind
/// `Enum`）/ `trait`（kind `Trait`）全落原模板；TS 的 `interface` / `type` 同样不入投影；
/// `Option` 三形态折平。
#[test]
fn bootstrap草稿类型条目缺省回落与TS不入投影() {
    // ① Rust：缺省与三条轴不满足的一律落原模板
    let temp = TempDir::new("bootstrap-alias-default");
    let fqn = "App.Core.AliasDefault";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/aliasdefault/src/lib.rs\"
path = [\"src/aliasdefault/\"]
"
    ));
    temp.write(
        "src/aliasdefault/src/lib.rs",
        concat!(
            "pub type Unit = ();\n",
            "pub struct S;\n",
            "pub enum E {\n    A,\n}\n",
            "pub trait Tr {}\n",
            "pub enum Mode {\n    A,\n}\n",
            "pub type Maybe = Option<u32>;\n",
            "pub type MaybeList = Option<Vec<String>>;\n",
            "pub type MaybeNamed = Option<Mode>;\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿过写闸");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    for name in ["Unit", "S", "E", "Tr", "Mode"] {
        assert_eq!(
            value["$defs"][name],
            serde_json::json!({"type": "object", "description": ""}),
            "`{name}` 落原模板（非「`kind = Type ∧ face = Type` ∧ RHS 非缺省」）：{}",
            value["$defs"][name]
        );
    }
    assert_eq!(
        value["$defs"]["Maybe"],
        serde_json::json!({"type": "integer"}),
        "`Option<u32>` 在条目层折平：{}",
        value["$defs"]["Maybe"]
    );
    assert_eq!(
        value["$defs"]["MaybeList"],
        serde_json::json!({"type": "array", "items": {"type": "string"}}),
        "`Option<Vec<String>>` 折平后仍是 array：{}",
        value["$defs"]["MaybeList"]
    );
    assert_eq!(
        value["$defs"]["MaybeNamed"],
        serde_json::json!({"x-common": {"note": "待剪枝：类型别名 → Mode"}}),
        "`Option<Named>` 折平后仍落 Named 注记：{}",
        value["$defs"]["MaybeNamed"]
    );

    // ② TS：interface / type 别名不入投影（`returns` 恒 `Unknown("")` 算缺省）
    let ts_temp = TempDir::new("bootstrap-alias-ts");
    let ts_fqn = "App.Frontend.AliasTs";
    ts_temp.write_model(&format!(
        "[element.\"{ts_fqn}\"]
kind = \"module\"
entry = \"views/aliasts/index.ts\"
path = [\"views/aliasts/\"]
"
    ));
    ts_temp.write(
        "views/aliasts/index.ts",
        "export interface Foo {\n  a: string;\n}\nexport type Bar = string;\n",
    );
    let ts_drafts = bootstrap(ts_temp.root(), ts_fqn).expect("起草应成功");
    crate::api::schema::validate_schema(ts_fqn, &ts_drafts.schema).expect("TS 草稿过写闸");
    let ts_value: Value = serde_json::from_str(&ts_drafts.schema).expect("草稿是合法 JSON");
    for name in ["Foo", "Bar"] {
        assert_eq!(
            ts_value["$defs"][name],
            serde_json::json!({"type": "object", "description": ""}),
            "TS 的 `{name}` 不入投影（原模板）：{}",
            ts_value["$defs"][name]
        );
    }
}

/// 新增（AC-6）：`draft_function` 见 `throw` 在 `returns` 之后写 `"throw": <json_type>`
/// （与 `"async": true` 同款可选键）；三键并存可判；无 `throw` 的函数不写该键；草稿过写闸。
#[test]
fn bootstrap草稿throw写出() {
    let temp = TempDir::new("bootstrap-throw-write");
    let fqn = "App.Core.Throws";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/throws/src/lib.rs\"
path = [\"src/throws/\"]
"
    ));
    temp.write(
        "src/throws/src/lib.rs",
        concat!(
            "pub fn run() -> Result<u32, String> {\n    Ok(0)\n}\n",
            "pub async fn fetch() -> Result<Vec<u8>, String> {\n    Ok(Vec::new())\n}\n",
            "pub fn plain() -> u32 {\n    0\n}\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    crate::api::schema::validate_schema(fqn, &drafts.schema).expect("草稿过写闸");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    let run = &value["properties"]["run"]["x-function"];
    assert_eq!(
        run["returns"],
        serde_json::json!({"type": "integer"}),
        "正常返回粗投影：{run}"
    );
    assert_eq!(
        run["throw"],
        serde_json::json!({"type": "string"}),
        "错误通道写出 `throw`：{run}"
    );

    let fetch = &value["properties"]["fetch"]["x-function"];
    assert_eq!(
        fetch["returns"],
        serde_json::json!({"type": "array", "items": {"type": "integer"}}),
        "`Vec<u8>` → array + items：{fetch}"
    );
    assert_eq!(
        fetch["throw"],
        serde_json::json!({"type": "string"}),
        "`throw` 与 `async` 并存：{fetch}"
    );
    assert_eq!(
        fetch["async"],
        serde_json::json!(true),
        "`async: true` 仍在"
    );

    assert!(
        value["properties"]["plain"]["x-function"]
            .get("throw")
            .is_none(),
        "无 `throw` 的函数不写该键：{}",
        value["properties"]["plain"]["x-function"]
    );

    // 键序：`fetch` 的 `returns` → `throw` → `async`（同一拼装段）
    let text = &drafts.schema;
    let fetch_at = text.find("\"fetch\": {").expect("`fetch` 条目在案");
    let block = &text[fetch_at..];
    let returns_at = block.find("\"returns\"").expect("returns 在案");
    let throw_at = block.find("\"throw\"").expect("throw 在案");
    let async_at = block.find("\"async\": true").expect("async 在案");
    assert!(
        returns_at < throw_at && throw_at < async_at,
        "`throw` 追加在 `returns` 之后、`async` 之前（returns {returns_at} / throw {throw_at} / async {async_at}）"
    );
}

/// 修改（AC-6 / AC-7）：`draft_function` 的 `throw` 写出与 `json_type` 删 `Outcome` 臂；
/// `BootstrapDrafts` 两键形状不变；`mod.rs` 代码面零 `ApiType::Outcome`。
#[test]
fn draft_function的throw与json_type无Outcome() {
    let source = include_str!("mod.rs");
    for line in source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        assert!(
            !line.contains("ApiType::Outcome") && !line.contains("Outcome("),
            "`api/mod.rs` 代码面零 `Outcome` 残留：{line}"
        );
    }

    let draft_function = source
        .split_once("fn draft_function(symbol: &ApiSymbol) -> String {")
        .expect("`draft_function` 在案")
        .1
        .split_once("\n}\n")
        .expect("`draft_function` 体收口")
        .0;
    // 源码内嵌的是格式化串的转义形态：`\"throw\": {}` / `\"async\": true`
    assert!(
        draft_function.contains("if let Some(throw) = &symbol.throw")
            && draft_function.contains("\\\"throw\\\": "),
        "`draft_function` 见 `throw` 写 `\\\"throw\\\": <json_type(throw)>`：\n{draft_function}"
    );
    assert!(
        draft_function.find("\\\"throw\\\": ").unwrap()
            < draft_function.find("\\\"async\\\": true").unwrap(),
        "`throw` 与 `async` 同在可选键段（`throw` 在前）"
    );

    let json_type = source
        .split_once("fn json_type(ty: &ApiType) -> String {")
        .expect("`json_type` 在案")
        .1
        .split_once("\n}\n")
        .expect("`json_type` 体收口")
        .0;
    assert!(
        !json_type.contains("Outcome"),
        "`json_type` 已删 `Outcome` 臂：\n{json_type}"
    );

    // `BootstrapDrafts` 仍是 `schema` / `doc` 两键（响应形状零变化）
    let drafts = source
        .split_once("pub struct BootstrapDrafts {")
        .expect("`BootstrapDrafts` 在案")
        .1
        .split_once("\n}\n")
        .expect("`BootstrapDrafts` 体收口")
        .0;
    let fields: Vec<&str> = drafts
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub "))
        .collect();
    assert_eq!(fields.len(), 2, "`BootstrapDrafts` 两键不变：{fields:?}");
}

/// 边界（AC-4）：产出条目 ⊆ 条目层允许集（`validate_schema` Ok）；`List` / `Map` 内层走
/// 值位 `json_type`（`$ref` 合法）；`properties` 镜像逐条在场；`entry_type` 单点与「可空
/// 折平」源码锚在案。
#[test]
fn schema_draft类型条目分派识别条件() {
    let temp = TempDir::new("bootstrap-entry-allowlist");
    let fqn = "App.Core.EntryTypes";
    temp.write_model(&format!(
        "[element.\"{fqn}\"]
kind = \"module\"
entry = \"src/entrytypes/src/lib.rs\"
path = [\"src/entrytypes/\"]
"
    ));
    temp.write(
        "src/entrytypes/src/lib.rs",
        concat!(
            "pub enum Mode {\n    A,\n}\n",
            "pub type Scalar = u32;\n",
            "pub type Listy = Vec<Mode>;\n",
            "pub type Mappy = BTreeMap<String, Mode>;\n",
            "pub type OptionalScalar = Option<u32>;\n",
            "pub type Tupled = (String, u32);\n",
            "pub type Named_ = Pin<Box<Mode>>;\n",
        ),
    );

    let drafts = bootstrap(temp.root(), fqn).expect("起草应成功");
    let contract =
        crate::api::schema::validate_schema(fqn, &drafts.schema).expect("产出条目 ⊆ 条目层允许集");
    let value: Value = serde_json::from_str(&drafts.schema).expect("草稿是合法 JSON");

    // `Map` 内层走值位（`$ref` 在 `additionalProperties` 合法）
    assert_eq!(
        value["$defs"]["Mappy"],
        serde_json::json!({
            "type": "object",
            "additionalProperties": {"$ref": "#/$defs/Mode"}
        }),
        "`additionalProperties` 是值位：{}",
        value["$defs"]["Mappy"]
    );
    assert_eq!(
        value["$defs"]["OptionalScalar"],
        serde_json::json!({"type": "integer"}),
        "`Optional` 折平：{}",
        value["$defs"]["OptionalScalar"]
    );
    assert_eq!(
        value["$defs"]["Tupled"],
        serde_json::json!({"x-common": {"note": "待剪枝：(String, u32)"}}),
        "`Unknown(raw)` 条目落注记：{}",
        value["$defs"]["Tupled"]
    );
    assert_eq!(
        value["$defs"]["Named_"],
        serde_json::json!({"x-common": {"note": "待剪枝：类型别名 → Pin"}}),
        "`Named` 条目落注记：{}",
        value["$defs"]["Named_"]
    );

    // `properties` 镜像逐条在场（`$defs` 每个键一条）
    let defs = value["$defs"].as_object().expect("`$defs` 是对象");
    let properties = value["properties"]
        .as_object()
        .expect("`properties` 是对象");
    for name in defs.keys() {
        assert_eq!(
            properties.get(name),
            Some(&serde_json::json!({"$ref": format!("#/$defs/{name}")})),
            "`{name}` 的 `properties` 镜像在场"
        );
    }
    assert!(
        contract.types.len() >= 7,
        "投影后的条目仍被装载为类型（{:?}）",
        contract.types.keys().collect::<Vec<_>>()
    );

    // 源码锚：`entry_type` 单点与可空折平
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("fn entry_type(ty: &ApiType) -> String {")
            .count(),
        1,
        "`entry_type` 单点在案"
    );
    let entry_type = source
        .split_once("fn entry_type(ty: &ApiType) -> String {")
        .expect("`entry_type` 在案")
        .1
        .split_once("\n}\n")
        .expect("`entry_type` 体收口")
        .0;
    assert!(
        entry_type.contains("ApiType::Optional(inner) => entry_type(inner)"),
        "`Optional` 在条目层折平（递归剥壳）：\n{entry_type}"
    );
}
