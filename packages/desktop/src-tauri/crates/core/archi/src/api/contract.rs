//! `Contract` 投影与复用三闸：接口真相是**手写的 `<叶段>.schema.json`**，`Contract` 只是它的进程内
//! 投影（[`Contract::from_schema`] 解包 `x-function`、`$defs` 二分；无失败面——调用它时已跑过
//! ③–⑧ 闸）。**[`verify`] 是写闸与装载期共用的复用面**（七族名字 / 落点（封闭四处）/ 自洽三闸），
//! 文本层重复键另由 [`duplicate_keys`] 判。三闸同趟收口 ⇒ 渲染期零标识符判据；错误带 `file`
//! 前缀与（可能的）行号——接口文件坏了要能直接改到那一处。
//!
//! **注记集切片 + 三个谓词是接口面分类的唯一真值来源**（[`ANNOTATION_KEYS`] / [`is_annotation_key`] /
//! [`is_reexport_entry`] / [`is_op_reexport`]）：条目与 `properties.<k>` 各只有一个分类判据，MUST NOT 另写。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::{kind_of, ApiError};

/// 函数标记层关键字（D47 落点闸判的对象；`schema` 的形态闸与 `dto` 的键名摘要同调本常量）。
pub(crate) const X_FUNCTION: &str = "x-function";

/// 构造入口关键字（`x-` 协议词汇的单点持有者，MUST NOT 散落字面量）：`x-class` 条目的
/// 规范构造入口，名字固定 `new`、只声明 `params`。
pub(crate) const X_CONSTRUCTOR: &str = "x-constructor";

/// 静态方法表关键字（同上，单点持有）：`x-class` 条目的「名字 → 签名」类型级可调用成员。
pub(crate) const X_STATIC: &str = "x-static";

/// **注记集切片**（全仓唯一定义）：`description` / `$comment` / `title` / `examples` / `x-common` 不携带断言
/// ⇒ 能进两张允许集又能与透传的 `$ref` 并存；[`is_reexport_entry`] 与 `super::schema` 都读这一份。
pub(crate) const ANNOTATION_KEYS: [&str; 5] =
    ["description", "$comment", "title", "examples", "x-common"];

/// 注记键判据（[`ANNOTATION_KEYS`] 的**唯一读者**）。
pub(crate) fn is_annotation_key(key: &str) -> bool {
    ANNOTATION_KEYS.contains(&key)
}

/// 透传条目判据（**唯一实现**）：含 `$ref` ∧ 其余键 ⊆ 注记集；非对象 ⇒ `false`（与 `emit::local_defs`
/// 「非对象按本地定义放行」相容）。**值类型不参与判定**（`{"$ref": null}` 仍是透传条目）——六面共用。
pub(crate) fn is_reexport_entry(definition: &Value) -> bool {
    definition.as_object().is_some_and(|object| {
        object.contains_key("$ref") && object.keys().all(|k| k == "$ref" || is_annotation_key(k))
    })
}

/// 构造器名的精确匹配集与前缀集（契约 MUST NOT 声明构造器——构造器由生成器自动产出）。
const CONSTRUCTOR_NAMES: [&str; 6] = ["new", "default", "build", "empty", "never", "open"];
const CONSTRUCTOR_PREFIXES: [&str; 2] = ["from_", "with_"];

/// op 指针的 fragment 前缀（`properties.<k>.$ref` 的外部 op reexport 形态固定 `<相对前缀><叶段>.schema.json#/properties/<op>`）。
const OP_FRAGMENT: &str = "#/properties/";

/// op reexport 指针判据（**唯一实现**，与 [`is_reexport_entry`] 同址）：`reference` 的文件部分以
/// `.schema.json` 收尾、fragment 恰 `#/properties/<op>`、`<op>` 过 [`is_identifier`] ⇒ `Some(<op>)`；
/// 本地 `#/properties/<op>` 与 `#/$defs/<名>` 都不成立。
pub(crate) fn op_reexport_fragment(reference: &str) -> Option<&str> {
    let (file, op) = reference.split_once(OP_FRAGMENT)?;
    (file.ends_with(super::SCHEMA_FILE_SUFFIX) && is_identifier(op)).then_some(op)
}

/// op reexport 形态判据（**唯一实现**）：含 `$ref` 且其余键零个、其串过 [`op_reexport_fragment`]。
pub(crate) fn is_op_reexport(property: &Value) -> bool {
    let Some(object) = property.as_object() else {
        return false;
    };
    let only_ref = object.contains_key("$ref") && object.keys().all(|key| key == "$ref");
    let reference = object.get("$ref").and_then(Value::as_str);
    only_ref && reference.is_some_and(|reference| op_reexport_fragment(reference).is_some())
}

/// 一份接口定义的内存投影（手写真相的读面形态）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// 元素 FQN（= `title`，与文件名同源）
    pub fqn: String,
    /// `title` 原文
    pub title: String,
    /// 接口文件（repo 相对 POSIX，错误文案与报告用）
    pub file: String,
    /// 操作清单（`properties` 声明序）
    pub ops: Vec<ContractOp>,
    /// **全部** x-class（顶层内联 + `$defs` x-class；键空间闸保证名字互斥）
    pub classes: Map<String, Value>,
    /// 公共导出面（`properties` 键 → 类别；`$ref` 已按目标是否 x-class 归类）
    pub public_surface: BTreeMap<String, ExportKind>,
    /// 公共 class 名（`public_surface` 中类别为 `Class` 的键）
    pub public_classes: BTreeSet<String>,
    /// 本模块自有 `$defs` 定义（**非透传条目**，声明序；含 `$defs` x-class）
    pub types: Map<String, Value>,
    /// 透传清单（**透传条目**且目标可反查：键 = 导出名、值 = 同 crate 目标元素 FQN）
    pub reexports: Map<String, Value>,
    /// op reexport 清单（键 = 别名键、值 = 目标元素 FQN 与目标 op；`properties.<k>` 外部 op 指针的投影）
    pub op_reexports: BTreeMap<String, OpReexport>,
}

/// 导出面的类别（统一导出模型：`properties` 的键只有三种落点）。
///
/// `$ref` 的类别由目标决定——目标 `$defs` 条目是 `x-class` ⇒ [`ExportKind::Class`]，
/// 否则 ⇒ [`ExportKind::Type`]；公共 / 内部只由导出面决定（未导出的 `$defs` 不在
/// `public_surface`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// class（顶层内联 x-class，或 `$ref` 指向 `$defs` x-class）
    Class,
    /// function（`properties.<k>` 的 `x-function`）
    Function,
    /// pure type（`$ref` 指向非 x-class 的 `$defs` 条目）
    Type,
}

/// 一个操作 + 其签名（`properties.<op>.x-function` 解包后的值）；op reexport 键无 `x-function`，`signature` 恒 `{}`、`reexport` 记目标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractOp {
    /// 操作 id（`properties` 的键）
    pub id: String,
    /// 声明行（schema 无行号 ⇒ 恒 `0`，即「位置未知」口径）
    pub line: u32,
    /// `x-function` 解包后的原文（不含 `description`）；op reexport 键恒为 `{}`
    pub signature: Value,
    /// op reexport 目标（非 reexport op 为 `null`）
    pub reexport: Option<OpReexport>,
}

/// op reexport 的目标：目标元素 FQN + 目标 op 名（`properties.<k>` 外部 op 指针 `#/properties/<op>` 的投影）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpReexport {
    /// 目标元素 FQN（op 指针文件部分经 `ref_target` 反查）
    pub target_fqn: String,
    /// 目标 op 名（fragment `#/properties/<op>` 的 `<op>`）
    pub op: String,
}

impl Contract {
    /// schema → `Contract` 投影（零失败面：调用方已跑过 ③–⑧ 闸）：`types` = **非透传条目**；
    /// `reexports` = 透传条目（[`is_reexport_entry`]）且主干可经 [`super::reexport_target`] 反查出
    /// 目标 FQN 的那些（**本地 `$ref` 不入 `reexports`**——它不是透传）。`description` 不进投影。
    ///
    /// `classes` 收**全部** x-class（顶层内联 + `$defs`）；`public_surface` 以 `properties` 键
    /// 为导出名，`$ref` 按目标是否 x-class 归类——公共 / 内部只由导出面决定。
    pub fn from_schema(fqn: &str, file: &str, schema: &Value) -> Contract {
        let title_text = schema.get("title").and_then(Value::as_str);
        let title = title_text.unwrap_or(fqn).to_owned();
        let mut ops: Vec<ContractOp> = Vec::new();
        let mut classes: Map<String, Value> = Map::new();
        let mut public_surface: BTreeMap<String, ExportKind> = BTreeMap::new();
        let mut op_reexports: BTreeMap<String, OpReexport> = BTreeMap::new();
        let defs_table = schema.get("$defs").and_then(Value::as_object);
        let declared = schema.get("properties").and_then(Value::as_object);
        for (id, property) in declared.into_iter().flatten() {
            if let Some(function) = property.get(X_FUNCTION) {
                let mut signature = function.clone();
                if let Some(object) = signature.as_object_mut() {
                    object.remove("description");
                }
                ops.push(ContractOp {
                    id: id.clone(),
                    line: 0,
                    signature,
                    reexport: None,
                });
                public_surface.insert(id.clone(), ExportKind::Function);
                continue;
            }
            if is_class_definition(property) {
                classes.insert(id.clone(), property.clone());
                public_surface.insert(id.clone(), ExportKind::Class);
                continue;
            }
            let Some(reference) = property.get("$ref").and_then(Value::as_str) else {
                continue;
            };
            // 本地 `$ref` 导出：类别由 `$defs` 目标决定（形态闸 ⑤ 已保证目标存在）
            if let Some(name) = reference.strip_prefix(super::DEFS_FRAGMENT) {
                let Some(target) = defs_table.and_then(|defs| defs.get(name)) else {
                    continue;
                };
                let kind = if is_class_definition(target) {
                    ExportKind::Class
                } else {
                    ExportKind::Type
                };
                public_surface.insert(id.clone(), kind);
                continue;
            }
            // op reexport：外部 op 指针 → 目标元素 FQN + 目标 op（反查不出 → 同透传跳过）
            let op = op_reexport_fragment(reference).filter(|_| is_op_reexport(property));
            if let (Some(op), Some(target_fqn)) = (op, super::reexport_target(fqn, reference)) {
                let reexport = OpReexport {
                    target_fqn,
                    op: op.to_owned(),
                };
                op_reexports.insert(id.clone(), reexport.clone());
                public_surface.insert(id.clone(), ExportKind::Function);
                ops.push(ContractOp {
                    id: id.clone(),
                    line: 0,
                    signature: Value::Object(Map::new()),
                    reexport: Some(reexport),
                });
            }
        }
        let mut types: Map<String, Value> = Map::new();
        let mut reexports: Map<String, Value> = Map::new();
        for (name, definition) in defs(schema) {
            if is_reexport_entry(definition) {
                let target = definition
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|reference| super::reexport_target(fqn, reference));
                if let Some(target) = target {
                    reexports.insert(name.clone(), Value::String(target));
                }
                continue;
            }
            if is_class_definition(definition) {
                classes.insert(name.clone(), definition.clone());
            }
            types.insert(name.clone(), definition.clone());
        }
        let public_classes: BTreeSet<String> = public_surface
            .iter()
            .filter(|(_, kind)| **kind == ExportKind::Class)
            .map(|(name, _)| name.clone())
            .collect();
        Contract {
            fqn: fqn.to_owned(),
            title,
            file: file.to_owned(),
            ops,
            classes,
            public_surface,
            public_classes,
            types,
            reexports,
            op_reexports,
        }
    }
}

/// `x-class: true` 条目判据（`classes` 投影的唯一入口）。
pub(crate) fn is_class_definition(definition: &Value) -> bool {
    definition.get("x-class").and_then(Value::as_bool) == Some(true)
}

/// `schema` 的 `$defs` 表（缺省 / 非对象 ⇒ 空迭代）。
fn defs(schema: &Value) -> impl Iterator<Item = (&String, &Value)> {
    let defs = schema.get("$defs").and_then(Value::as_object);
    defs.into_iter().flatten()
}

/// 顶层 class 导出（`properties.<k>` 的内联 `x-class` 条目，声明序）。
pub(crate) fn top_classes(schema: &Value) -> impl Iterator<Item = (&String, &Value)> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, property)| is_class_definition(property))
}

/// 校验的复用面（写闸与装载期同趟调用，见 [`super::schema::validate_schema`]）。
///
/// **七族名字闸**（D45，语言无关）：名字 MUST 是 ASCII 标识符 `[A-Za-z_][A-Za-z0-9_]*` ——
/// ① `properties` 的 op 键；② `$defs` 键名；③ `x-function` 的 `params[].name`（模块操作与
/// `$defs` 的方法同判，含 `x-class` 条目的构造器与静态方法）；④ `$defs` 条目的 `properties` 键；
/// ⑤ `owner` 键；⑥ 所有 `$ref` 的末段名；⑦ 透传导出名的键（由 ② 覆盖）。名字类的错是
/// **接口文件的错**，须在写盘前 / 装载期中止——渲染期 MUST NOT 重复校验同一事实（「缺名落
/// `arg`」的兜底属渲染期）。
///
/// 同趟续判**落点闸**（D47）与**自洽闸**（`required` ⊆ `properties`），二者判集合关系与键位置、
/// 不占族别编号；`x-class` 条目的**三条预留名**（`x-static` 名非 `new` / `properties` 键非 `new`
/// / 两表不重名）同属自洽面——它们拦的是「写闸放行 ⇒ 必然 `E0428`」的两条路径。
/// **各族分趟扫、MUST NOT 合并成单趟**——族别与遍历序即错误面。
pub fn verify(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    for op in &contract.ops {
        if !is_identifier(&op.id) {
            return Err(identifier_error(contract, "op id", &op.id, None));
        }
        for name in function_param_names(&op.signature) {
            if !is_identifier(&name) {
                return Err(identifier_error(contract, "参数名", &name, None));
            }
        }
        if let Some(owner) = op.signature.get("owner").and_then(Value::as_str) {
            if !is_identifier(owner) {
                return Err(identifier_error(contract, "owner 键", owner, None));
            }
        }
        for name in reference_names(&op.signature) {
            if !is_identifier(&name) {
                return Err(identifier_error(contract, "$ref 末段名", &name, None));
            }
        }
    }
    for (name, definition) in defs(schema) {
        if !is_identifier(name) {
            return Err(identifier_error(contract, "$defs 键名", name, None));
        }
        let declared = definition.get("properties").and_then(Value::as_object);
        let fields: Vec<(&String, &Value)> = declared.into_iter().flatten().collect();
        // ④ 族：数据字段键（带 `x-function` 的项是方法名，归 ③ 族，下一趟判）
        for (field, property) in &fields {
            if property.get(X_FUNCTION).is_none() && !is_identifier(field) {
                let pointer = format!("$defs.{name}.properties.{field}");
                return Err(identifier_error(
                    contract,
                    "properties 数据字段键",
                    field,
                    Some(&pointer),
                ));
            }
        }
        // 自洽闸：`required` 元素 MUST 在同条目 `properties` 里（非字符串元素也点名形态）
        let required = definition.get("required").and_then(Value::as_array);
        for (index, element) in required.into_iter().flatten().enumerate() {
            let present = element
                .as_str()
                .is_some_and(|key| fields.iter().any(|(field, _)| field.as_str() == key));
            if !present {
                return Err(required_dangling_error(contract, name, index, element));
            }
        }
        // ③ 族：方法名（`x-class` 的 trait 方法与函数指针字段同形）+ 其 `params` / `owner`
        for (method, function) in methods_of(definition) {
            if !is_identifier(&method) {
                return Err(identifier_error(contract, "方法名", &method, None));
            }
            for name in function_param_names(function) {
                if !is_identifier(&name) {
                    return Err(identifier_error(contract, "参数名", &name, None));
                }
            }
            if let Some(owner) = function.get("owner").and_then(Value::as_str) {
                if !is_identifier(owner) {
                    return Err(identifier_error(contract, "owner 键", owner, None));
                }
            }
        }
        for name in reference_names(definition) {
            if !is_identifier(&name) {
                return Err(identifier_error(contract, "$ref 末段名", &name, None));
            }
        }
        if let Some(object) = definition.as_object() {
            verify_class_reserved_names(contract, name, object)?;
        }
    }
    for name in contract.reexports.keys() {
        if !is_identifier(name) {
            return Err(identifier_error(contract, "透传导出名", name, None));
        }
    }
    // 顶层 class 导出（`properties.<k>` 的 x-class 条目）：名字族与 `$defs` 条目同判；
    // 错误文案暂沿用 `$defs.<名>` 的 pointer 前缀（同一套类闸的产物）。
    for (name, definition) in top_classes(schema) {
        if !is_identifier(name) {
            return Err(identifier_error(contract, "class 导出名", name, None));
        }
        let Some(object) = definition.as_object() else {
            continue;
        };
        let properties = definition.get("properties").and_then(Value::as_object);
        let fields: Vec<(&String, &Value)> = properties.into_iter().flatten().collect();
        for (field, property) in &fields {
            if property.get(X_FUNCTION).is_none() && !is_identifier(field) {
                let pointer = format!("properties.{name}.properties.{field}");
                return Err(identifier_error(
                    contract,
                    "properties 数据字段键",
                    field,
                    Some(&pointer),
                ));
            }
        }
        let required = definition.get("required").and_then(Value::as_array);
        for (index, element) in required.into_iter().flatten().enumerate() {
            let present = element
                .as_str()
                .is_some_and(|key| fields.iter().any(|(field, _)| field.as_str() == key));
            if !present {
                return Err(required_dangling_error(contract, name, index, element));
            }
        }
        for (method, function) in methods_of(definition) {
            if !is_identifier(&method) {
                return Err(identifier_error(contract, "方法名", &method, None));
            }
            for name in function_param_names(function) {
                if !is_identifier(&name) {
                    return Err(identifier_error(contract, "参数名", &name, None));
                }
            }
            if let Some(owner) = function.get("owner").and_then(Value::as_str) {
                if !is_identifier(owner) {
                    return Err(identifier_error(contract, "owner 键", owner, None));
                }
            }
        }
        for name in reference_names(definition) {
            if !is_identifier(&name) {
                return Err(identifier_error(contract, "$ref 末段名", &name, None));
            }
        }
        verify_class_reserved_names(contract, name, object)?;
    }
    verify_x_function_positions(contract, schema)?;
    super::naming::verify_companions(contract, schema)
}

/// `$defs` 条目里带 `x-function` 的成员（③ 族的收集面唯一入口）：`properties` 的方法 / 函数
/// 指针字段，加 `x-class` 条目的构造器（名字固定 `new`）与 `x-static` 成员（返回
/// （名字，该 `x-function` 值））。
///
/// 两个新键**仅当该条目 `x-class: true`** 才入族：非类条目上的新键由
/// [`super::schema::verify_defs`] 的落点闸报（文案点名位置与出路），MUST NOT 被名字错抢先。
fn methods_of(definition: &Value) -> Vec<(String, &Value)> {
    let fields = definition.get("properties").and_then(Value::as_object);
    let mut methods: Vec<(String, &Value)> = fields
        .into_iter()
        .flatten()
        .filter_map(|(method, property)| Some((method.clone(), property.get(X_FUNCTION)?)))
        .collect();
    if !is_class_definition(definition) {
        return methods;
    }
    let constructor = definition.get(X_CONSTRUCTOR).and_then(Value::as_object);
    if let Some(function) = constructor.and_then(|constructor| constructor.get(X_FUNCTION)) {
        methods.push(("new".to_owned(), function));
    }
    let statics = definition.get(X_STATIC).and_then(Value::as_object);
    for (member, value) in statics.into_iter().flatten() {
        if let Some(function) = value.get(X_FUNCTION) {
            methods.push((member.clone(), function));
        }
    }
    methods
}

/// `x-class` 条目的三条**预留名**判据（文件级自洽、零跨元素；写在 `$ref` 末段名检查之后）：
/// ① `x-static` 的名字 MUST NOT 为 `new`（保留给构造器）；② `properties` 的键 MUST NOT 为
/// `new`（与构造器在同一 trait body 产两处 `fn new` ⇒ `E0428`）；③ `x-static` 的名字 MUST NOT
/// 与该条目 `properties` 的键重名（两表在目标语言的 trait body 合成同一命名空间 ⇒ `E0428`）。
///
/// 三条都是「写闸放行 ⇒ 必然不可编译」的路径，故在装载期即死；非 `x-class` 条目不判
/// （其新键由落点闸报）。
fn verify_class_reserved_names(
    contract: &Contract,
    name: &str,
    definition: &Map<String, Value>,
) -> Result<(), ApiError> {
    if definition.get("x-class").and_then(Value::as_bool) != Some(true) {
        return Ok(());
    }
    let statics = definition.get(X_STATIC).and_then(Value::as_object);
    if statics.is_some_and(|statics| statics.contains_key("new")) {
        return Err(ApiError::Contract(format!(
            "{}: `$defs.{name}.{X_STATIC}.new` 用了保留名 `new`——构造入口的名字固定为 `new`，\
             MUST NOT 再作静态方法名；构造入口用 `{X_CONSTRUCTOR}` 声明（同名的别名工厂请改名）",
            contract.file
        )));
    }
    let fields = definition.get("properties").and_then(Value::as_object);
    if fields.is_some_and(|fields| fields.contains_key("new")) {
        return Err(ApiError::Contract(format!(
            "{}: `$defs.{name}.properties.new` 用了保留名 `new`（JSON pointer \
             `$defs.{name}.properties.new`）——构造入口的名字固定为 `new`，与它同名的 trait 成员\
             （方法）会在同一 body 产两处 `fn new`；构造入口用 `{X_CONSTRUCTOR}` \
             声明，该成员改名",
            contract.file
        )));
    }
    let shared = statics
        .into_iter()
        .flatten()
        .map(|(member, _)| member)
        .find(|member| {
            fields
                .into_iter()
                .flatten()
                .any(|(field, _)| field == *member)
        });
    if let Some(member) = shared {
        return Err(ApiError::Contract(format!(
            "{}: `$defs.{name}` 的 `{X_STATIC}.{member}` 与 `properties.{member}` 重名——两张表在\
             目标语言的 trait body 合成同一命名空间（重名即两处同名方法）；请改名或把两者合并\
             成一处（JSON pointer `$defs.{name}.{X_STATIC}.{member}`）",
            contract.file
        )));
    }
    Ok(())
}

/// 落点闸（D47）：`x-function` 的合法落点**封闭四处**——① `properties.<k>` 的值（模块操作）；
/// ② `$defs` 条目**第一层** `properties` 的**值**（方法 / 函数指针字段）；
/// ③ `$defs.<T>.x-constructor`（构造入口）；④ `$defs.<T>.x-static.<名>`（静态方法）——
/// 后两处只在 `x-class: true` 的条目内可达。判「键在哪儿」而非「名字长什么样」，故不是名字闸
/// 的第八族；只有本函数同时持有 `Contract` 与 schema 的整体视角，
/// **MUST NOT** 落 [`super::schema::verify_defs`]。
///
/// 非 `x-class` 条目的两个新键整条跳过：其落点由 [`super::schema::verify_defs`] 的全文档落点
/// 单趟判，MUST NOT 让 `x-function` 落点错抢先（同一种「新键放错条目」的文法，两条文案
/// 不能打架）。
fn verify_x_function_positions(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    for op in &contract.ops {
        // 投影已解包 ⇒ 这里从 `x-function` 的**内层**起扫：本节点上的 `x-function`
        // 已不合法（函数值内部不得再有函数作为值）。
        let pointer = format!("properties.{}", op.id);
        scan_x_function(&op.signature, &pointer, false, contract)?;
    }
    // 顶层 class 导出：其 `properties` 方法、`x-constructor`、`x-static` 是合法的
    // `x-function` 落点，与 `$defs` 类条目同判。
    for (name, definition) in top_classes(schema) {
        let pointer = format!("properties.{name}");
        let Some(object) = definition.as_object() else {
            continue;
        };
        scan_entry(contract, &pointer, object)?;
    }
    for (name, definition) in defs(schema) {
        let pointer = format!("$defs.{name}");
        let Some(object) = definition.as_object() else {
            continue;
        };
        // `$defs` 条目**自身顶层**的 `x-function` 非法：函数签名无从「按名见证」，且会让类型面
        // 凭空多出一个无名字的条目。
        if object.contains_key(X_FUNCTION) {
            return Err(x_function_position_error(contract, &pointer));
        }
        scan_entry(contract, &pointer, object)?;
    }
    Ok(())
}

/// 一个条目（`properties.<K>` 顶层 class / `$defs.<名>`）的落点闸主体：`properties` 的字段值与
/// `x-class` 条目的 `x-constructor` / `x-static` 是合法落点，其余键按非法位全树扫。
fn scan_entry(
    contract: &Contract,
    pointer: &str,
    object: &Map<String, Value>,
) -> Result<(), ApiError> {
    let class = object.get("x-class").and_then(Value::as_bool) == Some(true);
    for (key, value) in object {
        if key == "properties" {
            if let Some(fields) = value.as_object() {
                for (field, property) in fields {
                    let pointer = format!("{pointer}.properties.{field}");
                    scan_x_function(property, &pointer, true, contract)?;
                }
                continue;
            }
        }
        if !class && (key == X_CONSTRUCTOR || key == X_STATIC) {
            // 非类条目的新键落点归 `verify_defs` 的全文档单趟判：此处整条跳过，
            // 否则 `x-function` 落点错会抢先于「只有 `x-class` 条目可声明」的文案
            continue;
        }
        if class && key == X_CONSTRUCTOR {
            // 形态（非对象 / 缺 `x-function`）由 `verify_defs` 判，本函数只判位置
            if value.is_object() {
                let pointer = format!("{pointer}.{X_CONSTRUCTOR}");
                scan_x_function(value, &pointer, true, contract)?;
            }
            continue;
        }
        if class && key == X_STATIC {
            if let Some(members) = value.as_object() {
                for (member, member_value) in members {
                    let pointer = format!("{pointer}.{X_STATIC}.{member}");
                    scan_x_function(member_value, &pointer, true, contract)?;
                }
            }
            continue;
        }
        scan_x_function(value, &format!("{pointer}.{key}"), false, contract)?;
    }
    Ok(())
}

/// 落点闸的递归主体（逐层携带 pointer 前缀）：`allowed` 为真表示本节点上的 `x-function` 键合法，
/// 其子树一律转假。
fn scan_x_function(
    value: &Value,
    pointer: &str,
    allowed: bool,
    contract: &Contract,
) -> Result<(), ApiError> {
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                if key == X_FUNCTION {
                    if !allowed {
                        return Err(x_function_position_error(contract, pointer));
                    }
                    let nested = format!("{pointer}.{X_FUNCTION}");
                    scan_x_function(inner, &nested, false, contract)?;
                    continue;
                }
                scan_x_function(inner, &format!("{pointer}.{key}"), false, contract)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                scan_x_function(item, &format!("{pointer}[{index}]"), false, contract)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// 落点闸的错误面：**定形族别串** `x-function 落点`（判据锚它，MUST NOT 靠散文近似措辞）+ **JSON pointer**。
fn x_function_position_error(contract: &Contract, pointer: &str) -> ApiError {
    ApiError::Contract(format!(
        "{}: x-function 落点非法（JSON pointer `{pointer}`）——`{X_FUNCTION}` 只许出现在 \
         四处：`properties.<k>` 的值、`$defs.<T>.properties.<k>` 的值、`$defs.<T>.{X_CONSTRUCTOR}`、\
         `$defs.<T>.{X_STATIC}.<名>`（后两处只在 `x-class` 条目内）；\
         其余位置（`items` / `additionalProperties` / `oneOf` / `anyOf` 的元素内、\
         `properties` 的第二层及更深、`$defs` 条目自身顶层、`x-function` 自身的子树）\
         都表达不了「函数作为具名值」：请去掉标记层，或把该形状提升为具名 `$defs` 条目",
        contract.file
    ))
}

/// 名字闸的错误面（族别 + 名字 + 可执行出路）。`pointer` 只在「properties 数据字段键」族传入
/// （唯一深处的族），其余族 MUST NOT 传 `Some`。
fn identifier_error(
    contract: &Contract,
    family: &str,
    name: &str,
    pointer: Option<&str>,
) -> ApiError {
    let detail = match pointer {
        Some(pointer) => format!(
            "JSON pointer `{pointer}`——属性键必须是标识符；`data-testid` 一类键不进接口定义\
             （前端契约需避开 DOM 测试属性）；人类可读的措辞请写在 `description`"
        ),
        None => "接口定义里的名字会直接成为目标语言源码的标识符：MUST NOT 含空格 / 连字符 / \
                 点 / 首字符数字；需要人类可读的措辞请写在 `description`"
            .to_owned(),
    };
    ApiError::Contract(format!(
        "{}: {family} `{name}` 不是 ASCII 标识符（`[A-Za-z_][A-Za-z0-9_]*`）；{detail}",
        contract.file
    ))
}

/// 一段 `x-function` 形态值里的 `params[].name`（包裹形态与解包形态同判；缺名不产出条目）。
fn function_param_names(signature: &Value) -> Vec<String> {
    let function = signature.get(X_FUNCTION).unwrap_or(signature);
    let params = function.get("params").and_then(Value::as_array);
    params
        .into_iter()
        .flatten()
        .filter_map(|param| param.get("name").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// 自洽闸的错误面：点名 JSON pointer、该元素（非字符串经 [`kind_of`] 报形态）与可执行出路。
fn required_dangling_error(
    contract: &Contract,
    definition: &str,
    index: usize,
    element: &Value,
) -> ApiError {
    let element = match element.as_str() {
        Some(key) => format!("`{key}`"),
        None => format!("（{}）", kind_of(element)),
    };
    ApiError::Contract(format!(
        "{}: required 元素在同条目 `properties` 里没有对应键——该元素 = {element}\
         （JSON pointer `$defs.{definition}.required[{index}]`）；`required` 与 `properties` \
         必须闭合：改成 `properties` 里已有的键，或补上该字段的定义\
         （悬垂会让两侧产物把该字段静默渲染成可选）",
        contract.file
    ))
}

/// 一棵 JSON 子树内所有 `$ref` 的**末段名**（⑥ 族；切分走 [`super::ref_name`]，MUST NOT 自写第二份）。
fn reference_names(value: &Value) -> Vec<String> {
    fn walk(value: &Value, names: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                for (key, inner) in object {
                    if key == "$ref" {
                        if let Some(reference) = inner.as_str() {
                            names.push(super::ref_name(reference));
                            continue;
                        }
                    }
                    walk(inner, names);
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, names);
                }
            }
            _ => {}
        }
    }
    let mut names: Vec<String> = Vec::new();
    walk(value, &mut names);
    names
}

/// 构造器名封闭集判据（接口校验与 `apiConstructorDeclared` 判据共用同一函数，MUST NOT 各写一份）。
pub fn is_constructor(op_id: &str) -> bool {
    CONSTRUCTOR_NAMES.contains(&op_id)
        || CONSTRUCTOR_PREFIXES
            .iter()
            .any(|prefix| op_id.starts_with(prefix))
}

/// 对象层级键唯一性判据（D37）：返回首个重复键与其在文本内的行偏移（0 起始）。
/// **这是「同名两处定义即接口错误」的唯一可判处**：`serde_json::from_str` 把重复键**折叠**
/// （后者胜），故 `&Value` 面不可达该形态——判据须落在文本层且与解析用**同一份文本**；扫描只认
/// **对象**的键，键按 JSON 字符串语义解码后比较。
pub(crate) fn duplicate_keys(text: &str) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut frames: Vec<Frame> = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => {
                frames.push(Frame {
                    keys: Some(Vec::new()),
                    expect_key: true,
                });
                index += 1;
            }
            b'[' => {
                frames.push(Frame {
                    keys: None,
                    expect_key: false,
                });
                index += 1;
            }
            b'}' | b']' => {
                frames.pop();
                index += 1;
            }
            b',' => {
                if let Some(frame) = frames.last_mut().filter(|frame| frame.keys.is_some()) {
                    frame.expect_key = true;
                }
                index += 1;
            }
            b'"' => {
                let start = index;
                // 未闭合的字符串在本层不判（结构错误由后续 `serde_json` 报），直接收工
                let end = string_end(bytes, start)?;
                if let Some(frame) = frames.last_mut().filter(|frame| frame.expect_key) {
                    frame.expect_key = false;
                    let key = decode_key(&text[start + 1..end - 1]);
                    if let Some(keys) = frame.keys.as_mut() {
                        if keys.iter().any(|seen| seen == &key) {
                            return Some((key, text[..start].matches('\n').count()));
                        }
                        keys.push(key);
                    }
                }
                index = end;
            }
            _ => index += 1,
        }
    }
    None
}

/// 键唯一性扫描的层级帧（`keys` 为 `None` 即数组帧——数组元素无身份）。
struct Frame {
    /// 对象帧携带已见键；数组帧为 `None`
    keys: Option<Vec<String>>,
    /// 下一个字符串 token 是否是键（`{` / `,` 之后为真）
    expect_key: bool,
}

/// 字符串 token 的结束位置（`start` 处是开引号；未闭合 → `None`——那属结构错误、由 `serde_json` 报）。
fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}

/// JSON 字符串字面量（已去引号）→ 解码后的键（只处理键比较所需的转义面）。
fn decode_key(raw: &str) -> String {
    let mut decoded = String::new();
    let mut characters = raw.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => decoded.push('\n'),
            Some('t') => decoded.push('\t'),
            Some('r') => decoded.push('\r'),
            Some('u') => {
                let hex: String = characters.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(unit) => decoded.push(unit),
                    None => decoded.push_str(&format!("\\u{hex}")),
                }
            }
            Some(other) => decoded.push(other),
            None => decoded.push('\\'),
        }
    }
    decoded
}

/// 重复键 → 接口错误（`file:line` 与既有错误同款前缀；`offset` 是键在文本内的行偏移）。
pub(crate) fn duplicate_key_error(file: &str, key: &str, offset: usize) -> ApiError {
    ApiError::Contract(format!(
        "{file}:{}: 键 `{key}` 重复声明（`$defs` 的键名即身份，同名即定义两次；\
         MUST NOT 依赖 serde_json 的后者胜折叠）——删掉其中一处",
        offset + 1
    ))
}

/// ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）：**七族名字闸的唯一判据**，也是 `$ref` 末段的
/// 动作对导出名的校验单点（MUST NOT 各写一份）。
pub fn is_identifier(token: &str) -> bool {
    let mut characters = token.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}
