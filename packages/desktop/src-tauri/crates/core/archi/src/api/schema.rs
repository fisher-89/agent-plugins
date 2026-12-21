//! 接口定义文件的**唯一**校验单点与 `$defs` 规则校验。
//!
//! **真相方向**：`<叶段>.schema.json` 是**手写的接口真相**（人写、写闸校验），`.i.rs` /
//! `.i.ts` 是生成物。故本模块的公开入口是
//! [`validate_schema`]（写闸与装载期共用的九道闸），而不再是「由 md 装配 schema」。
//!
//! **文件级自洽、零跨元素**：[`validate_schema`] 只吃「本文件 + 本 FQN」。跨元素的一切
//! （`$ref` 目标是否在模型内 / 是否与引用方同 crate 且非祖先 / 目标是否 `api = none` /
//! 目标文件在不在盘）归 `apiRefMissing` 既有判据面——写闸做它就变成第二份判据。唯一例外
//! 是跨元素 `$ref` 的**前缀**：它只需两个 FQN 做纯计算，故留在写闸。
//!
//! **`x-class` 的骨架与两个行为面键的判据只在本模块**：[`verify_defs`] 一趟判
//! ① 骨架判据（`type: "object"` / 无 `additionalProperties` / `required` 只列数据字段）、
//! ② 两个新键（`x-constructor` / `x-static`）的形态、③ 它们的落点（只许在 `x-class` 条目
//! 顶层，全文档单趟）。`x-function.mutates` 的落点 / 值位由 [`verify_mutates`] 单趟判
//! （只许 class 实例方法；模块 op / `x-static` / `x-constructor` / 非 class 函数指针字段拒收）。
//! 名字族与预留名归 [`super::contract::verify`]，渲染期零判据——同一事实 MUST NOT 有第二份
//! 实现。
//!
//! **`$defs` 条目层与值位各持一张封闭允许集**（allowlist，不是黑名单）：允许集 = 结构键 ∪
//! 注记切片（值位另有从 `common.json` 派生的映射规则协议键），表外一律 `ApiError`；条目层
//! `type` 六值（含 `array`）、值位七值（另加 `null` 与数组形态）——nullable 只属值位；条目层
//! 开放具名容器（`type: "array"` + 必填 `items` / `type: "object"` + 对象型
//! `additionalProperties`）；`$ref` 条目的兄弟键 MUST ⊆ 注记集、本地 `$ref` 别名判死；
//! `oneOf` 与 `anyOf` MUST NOT 并存；结构键适用性两层同判（union 独占形状位 + 同层 `type`
//! 匹配，值形状判据只在条目层）。四子闸与适用性同落 ⑨（闸数仍九道；判序与遍历器形状见
//! [`verify_entry_keys`] / [`verify_key_applicability`] / [`verify_value_positions`]）。

use serde_json::{Map, Value};

use super::contract::{self, Contract};
use super::{kind_of, paths, ApiError, DEFS_FRAGMENT, SCHEMA_FILE_SUFFIX};

/// **封闭降级词表**（首期四值）：`x-common.degraded` 的取值域。
///
/// | 值 | 语义 |
/// |---|---|
/// | `foreignElement` | 跨 crate / 指向祖先的不可达引用 |
/// | `noElement` | 目标无模型元素（如 hooks / 纯工具库 / 裸类型模块） |
/// | `unrepresentable` | 目标语言类型系统表达不了（如 JSX 形态、错误通道走 `Promise` reject） |
/// | `crossLanguage` | 规则表降级（`common.json` 的换算在目标语言侧的表达损失） |
///
/// 新增第五值 MUST 改 `desktop-archi-api` 的「降级词表与真实债表」（与既有「判据词表
/// 封闭」同一条纪律）。**MUST NOT 进 `common.json`**：该资产的语义封闭为**映射规则**，
/// 且其摘要进全部生成物的头注释（改它即批量重生成）。
pub(crate) const DEGRADED_KINDS: [&str; 4] = [
    "foreignElement",
    "noElement",
    "unrepresentable",
    "crossLanguage",
];

/// 接口定义文件的**唯一**校验入口（写闸与装载期共用，只差错误映射）：九道闸一趟走完
/// 并产出 [`Contract`]。
///
/// 闸序固定（顺序即判据：先便宜后昂贵、先自洽后复用）：
///
/// ```text
/// ① 文本层重复键    serde_json 会把重复键折叠成「后者胜」，手写「同名两处定义」会静默
/// ② JSON 可解析
/// ③ identity        `$id` == `<FQN>.schema.json`、`title` == `<FQN>`（第三处是落点：
///                   分层目录段 + 文件主干由调用方经 `paths::schema_fqn` 反查出 FQN
///                   ⇒ 与 `$id` / `title` 承载的元素身份逐字相同即成立）
/// ④ 键空间          op 键集（带 `x-function` 的 `properties` 键）∩ `$defs` 键集 = ∅
/// ⑤ 形态白名单      `properties.<k>` 恰一键二选一：`{ "x-function": {…} }` 或
///                   `{ "$ref": "#/$defs/<名>" }`（且 `<名> ∈ $defs`）
/// ⑥ 导出一致        `properties.<k>.$ref` 必须指向 `$defs.<k>`（导出名与定义名同名；
///                   `$defs` 键不必全部导出——未导出的是内部定义）
/// ⑦ `$ref` 前缀     跨元素串的文件部分逐字等于 `ref_relative(本FQN, 目标FQN)`
/// ⑧ 顶层键封闭      六键封闭；`$id` / `title` / `$defs` / `properties` 四键必在场
/// ⑨ 复用三闸        [`super::contract::verify`]（七族名字 / 落点（封闭四处）/ `required ⊆ properties`
///                   / `x-class` 条目的三条预留名）
///                   + [`verify_defs`]（五条 `$defs` 规则、`x-class` 骨架判据与两键形态、
///                   两键落点单趟、封闭词表形态三判（`enum` 数组 / 裸 `const` / 不可 raw 键名）、
///                   条目层与值位的键集封闭（G1 条目层键集 / E 条目层 `type` 值域 / G2 值位键集
///                   与 `type` 值域 / G3 `$ref` 条目谓词与本地 alias 判死 / G4 `oneOf` 与 `anyOf`
///                   不并存）、结构键适用性（[`verify_key_applicability`]：union 独占形状位 /
///                   同层 `type` 匹配 / 条目层值形状）、降级词表）
///                   + [`verify_mutates`]（`x-function.mutates` 落点 / 值位：只许 class 实例
///                   方法、值 MUST boolean）
/// ```
///
/// **键集封闭四子闸同落 ⑨（闸数仍九道）**：判序排在既有五条 `$defs` 规则、`x-class` 骨架分支与
/// 封闭词表三判**之后**，[`verify_class_key_positions`] 与降级词表**之前**（外层规则与骨架规则
/// 优先，MUST NOT 被新判据遮蔽）；条目层内先判 `type` 值域（E）再判键集（G1），其后是 G4
/// 与结构键适用性，最后才是 G2 值位根（E → G1 → G4 → 适用性 → G2）。G3 是既有 ②
/// （`$ref` 形态与兄弟键）的改写，落点不变。`$defs` 条目与值位的允许集、两层 `type` 值域、
/// 值位根枚举与四个下行口归 [`verify_entry_keys`] / [`verify_key_applicability`] /
/// [`verify_value_positions`] / [`visit_value`]。
///
/// `Contract.file` 取接口文件的 repo 相对路径（`<models>/<分层目录…>/<叶段>.schema.json`，
/// 本函数无 root 入参，经 [`paths::schema_rel`] 派生）；装载期在成功后把它覆写为实际
/// 相对路径（报告的 `occurrences.file` 口径）。
pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError> {
    let file = paths::schema_rel(fqn).unwrap_or_else(|| format!("{fqn}{SCHEMA_FILE_SUFFIX}"));
    if let Some((key, offset)) = contract::duplicate_keys(text) {
        return Err(contract::duplicate_key_error(&file, &key, offset));
    }
    let value: Value = serde_json::from_str(text).map_err(|error| {
        ApiError::Syntax(format!(
            "{file}: 不是合法 JSON：{error}——按上文行列修掉该处语法错误后重新写入"
        ))
    })?;
    if !value.is_object() {
        return Err(ApiError::Contract(format!(
            "{file}: 顶层必须是 JSON 对象（实际为 {}）——接口定义以 `$defs` / `properties` \
             两表承载导出名",
            kind_of(&value)
        )));
    }
    verify_identity(fqn, &value).map_err(|error| locate(&file, error))?;
    verify_keyspace(&value).map_err(|error| locate(&file, error))?;
    verify_shape(&value).map_err(|error| locate(&file, error))?;
    verify_mirror(&value).map_err(|error| locate(&file, error))?;
    verify_ref_prefix(fqn, &value).map_err(|error| locate(&file, error))?;
    verify_top_level_keys(&value).map_err(|error| locate(&file, error))?;
    let contract = Contract::from_schema(fqn, &file, &value);
    contract::verify(&contract, &value)?;
    verify_defs(&value)?;
    verify_mutates(&file, &value)?;
    Ok(contract)
}

/// 闸 ③：`$id` / `title` 与 FQN 逐字一致。
///
/// **元素身份三处持有**（`$id` / `title` / 落点）：`$id` 与 `title` 都写 FQN，落点由
/// 分层目录段 + 叶段文件主干拼回 FQN（文件名只取叶段，故不再与 `$id` 同串）。漂移会让
/// 反查（`reexport_target` 解 `$ref` 前缀）与报告文案指向不同元素。落点一处由调用方经
/// [`super::paths::schema_fqn`] 反查出 FQN 后与本入参比较，故这里只判两处。
pub fn verify_identity(fqn: &str, value: &Value) -> Result<(), ApiError> {
    let expected_id = format!("{fqn}{SCHEMA_FILE_SUFFIX}");
    match value.get("$id").and_then(Value::as_str) {
        Some(id) if id == expected_id => {}
        Some(id) => {
            return Err(ApiError::Contract(format!(
                "`$id` 是 `{id}`，期望 `{expected_id}`——`$id` / `title` / 落点三处持有同一\
                 元素身份，必须逐字相同（改成 `{expected_id}`）"
            )))
        }
        None => {
            return Err(ApiError::Contract(format!(
                "缺 `$id`（MUST 为 `{expected_id}`）"
            )))
        }
    }
    match value.get("title").and_then(Value::as_str) {
        Some(title) if title == fqn => Ok(()),
        Some(title) => Err(ApiError::Contract(format!(
            "`title` 是 `{title}`，期望 `{fqn}`——`title` 与 FQN 逐字相同（元素身份的\
             报告口径，与 `$id` 并列）"
        ))),
        None => Err(ApiError::Contract(format!("缺 `title`（MUST 为 `{fqn}`）"))),
    }
}

/// 闸 ④：**op 键集 ∩ `$defs` 键集 = ∅**。
///
/// 不是「`properties` 键集与 `$defs` 键集无重名」：导出的类型在 `properties` 有同名
/// `$ref` ⇒ 两键集**必须**相交。真正要拒的是「同名既是操作又是类型」——那会让「这是
/// 操作还是类型引用」在产物里不可辨。
pub fn verify_keyspace(value: &Value) -> Result<(), ApiError> {
    let defs = defs_of(value);
    for (key, property) in properties_of(value).into_iter().flatten() {
        if property.get("x-class").and_then(Value::as_bool) == Some(true)
            && defs.is_some_and(|defs| defs.contains_key(key))
        {
            return Err(ApiError::Contract(format!(
                "`properties.{key}` 声明为 class，而 `$defs.{key}` 也定义了同名类型——class 的 \
                 struct 字段已持有线面数据，同名两用会撞产物。形状相同请删除 `$defs` 里那份\
                 重复定义并直接复用 class；确需不同数据形状时，数据用角色后缀（如 \
                 `{key}Summary` / `{key}Data`，MUST NOT 用 `Protocol` / `Constructor`）另立\
                 并导出，class 保留概念名；若数据才是对外契约，让数据保名、class 改名"
            )));
        }
        if property.get(X_FUNCTION).is_none() {
            continue;
        }
        if defs.is_some_and(|defs| defs.contains_key(key)) {
            return Err(ApiError::Contract(format!(
                "键 `{key}` 同时是操作（`properties.{key}.x-function`）与类型（`$defs.{key}`）——\
                 两个键空间必须互斥：操作改名，或把类型放进 `$defs` 的另一个名字下"
            )));
        }
    }
    Ok(())
}

/// 闸 ⑤：`properties.<k>` 的形态白名单（**恰一键**）。
///
/// 合法三选一：`{ "x-function": { … } }`（值须对象）、`{ "$ref": "#/$defs/<名>" }`
/// （`<名> ∈ $defs`）或外部 op 指针 `{ "$ref": "<相对前缀><叶段>.schema.json#/properties/<op>" }`
/// （见 [`contract::op_reexport_fragment`]；别名键撞构造器名即专用 `ApiError`）。其余形态
/// （内联 `object` / 数组 / `oneOf` / 裸 `type`）一律 `ApiError`——内联 object 会经
/// `schema_type` 的 type 分派静默退化为 `Record<string, unknown>`（编译通过、类型全丢），
/// 这是本闸存在的唯一理由。`x-function` 的**内层**是自由形状（`async` / 将来可能的
/// `deprecated`）：本闸只判外层。
pub fn verify_shape(value: &Value) -> Result<(), ApiError> {
    let defs = defs_of(value);
    for (key, property) in properties_of(value).into_iter().flatten() {
        let Some(object) = property.as_object() else {
            return Err(shape_error(key));
        };
        if let Some(function) = object.get(X_FUNCTION) {
            if object.len() != 1 {
                return Err(ApiError::Contract(format!(
                    "`properties.{key}` 只允许恰一个键——`x-function` 不得与其他键并列（\
                     `description` 一类注记写进 `x-function` 内层）"
                )));
            }
            if !function.is_object() {
                return Err(ApiError::Contract(format!(
                    "`properties.{key}.x-function` 的值必须是对象（实际为 {}）——\
                     它承载 `params` / `returns` / `async` / `owner` / `description`",
                    kind_of(function)
                )));
            }
            continue;
        }
        if let Some(reference) = object.get("$ref") {
            if object.len() != 1 {
                return Err(ApiError::Contract(format!(
                    "`properties.{key}` 只允许恰一个键——`$ref` 不得与其他键并列"
                )));
            }
            let Some(reference) = reference.as_str() else {
                return Err(ApiError::Contract(format!(
                    "`properties.{key}.$ref` 必须是字符串"
                )));
            };
            // ① 本地 `$ref`：`#/$defs/<名>` 须在 `$defs` 在册（逐字不变）
            if let Some(name) = reference.strip_prefix(DEFS_FRAGMENT) {
                if name.is_empty() || name.contains('/') {
                    return Err(ref_shape_error(key, reference));
                }
                if !defs.is_some_and(|defs| defs.contains_key(name)) {
                    return Err(ApiError::Contract(format!(
                        "`properties.{key}.$ref` 指向 `{name}`，但本文件 `$defs` 里没有该条目——\
                         先声明类型，或改指向已有条目"
                    )));
                }
                continue;
            }
            // ② op 指针：`<相对前缀><叶段>.schema.json#/properties/<op>`（别名撞构造器名即拒）
            if contract::op_reexport_fragment(reference).is_some() {
                if contract::is_constructor(key) {
                    return Err(ApiError::Contract(format!(
                        "`properties.{key}` 的 op reexport 别名 `{key}` 撞构造器名——模块级 op 别名 \
                         MUST NOT 用构造器名（构造器由生成器产出）；构造入口写 \
                         `$defs.<T>.{X_CONSTRUCTOR}` / `{X_STATIC}`；别名改叫 `ask_validate` 一类\
                         （JSON pointer `properties.{key}`）"
                    )));
                }
                continue;
            }
            // ③ 其余（含本地 `#/properties/<op>` 与 `#/<op>`）：三形态出路
            return Err(ref_shape_error(key, reference));
        }
        // 顶层 class 导出：内联 `x-class` 条目。形态判据整体复用 `$defs` 的类闸
        // （骨架 / 成员 / 值位 / 落点），本处只负责把它送进同一趟校验；错误文案仍带
        // `$defs.<名>` 前缀（后续可把 pointer 根参数化）。
        if object.get("x-class").and_then(Value::as_bool) == Some(true) {
            let mut class_defs = Map::new();
            class_defs.insert(key.clone(), property.clone());
            let mut class_ref = Map::new();
            class_ref.insert(
                "$ref".to_owned(),
                Value::String(format!("{DEFS_FRAGMENT}{key}")),
            );
            let mut class_properties = Map::new();
            class_properties.insert(key.clone(), Value::Object(class_ref));
            let mut synthetic = Map::new();
            synthetic.insert("$defs".to_owned(), Value::Object(class_defs));
            synthetic.insert("properties".to_owned(), Value::Object(class_properties));
            verify_defs(&Value::Object(synthetic))?;
            continue;
        }
        return Err(shape_error(key));
    }
    Ok(())
}

/// 闸 ⑤ 的错误面：三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 op 指针）。
fn shape_error(key: &str) -> ApiError {
    ApiError::Contract(format!(
        "`properties.{key}` 的形态非法：只允许 `{{ \"x-function\": {{ … }} }}`（声明操作）、\
         `{{ \"$ref\": \"#/$defs/<名>\" }}`（引用本文件类型）或同 crate 子元素 schema 的 op 指针 \
         `{{ \"$ref\": \"<相对前缀><叶段>.schema.json#/properties/<op>\" }}`（以别名再导出子元素 op）\
         ——内联 `object` 会静默退化成 `Record<string, unknown>`；想复用类型就放进 `$defs`，\
         想声明操作就用 `x-function`，想以别名再导出子元素 op 就用 op 指针"
    ))
}

/// 闸 ⑤ 的 `$ref` 专用错误面：`properties` 的 `$ref` 只认两种形态，其余一律给三形态出路。
fn ref_shape_error(key: &str, reference: &str) -> ApiError {
    ApiError::Contract(format!(
        "`properties.{key}.$ref` 指向 `{reference}`——`properties` 的 `$ref` 只允许两种形态：\
         本文件 `{{ \"$ref\": \"#/$defs/<名>\" }}`（引用本文件类型，`<名>` 须在 `$defs` 里）或同 \
         crate 子元素 schema 的 op 指针 `{{ \"$ref\": \"<相对前缀><叶段>.schema.json#/properties/<op>\" }}`\
         （fragment 固定 `#/properties/<op>` 且 `<op>` 过 `is_identifier`：ASCII 标识符 \
         `[A-Za-z_][A-Za-z0-9_]*`；本地 `#/properties/<op>` 不是 op 指针，op 指针 MUST \
         指向外部子元素 schema 文件）；想声明操作就用 `{{ \"x-function\": {{ … }} }}`"
    ))
}

/// 闸 ⑥：导出一致——`properties.<k>` 的本地 `$ref` 必须指向 `$defs.<k>`（同名导出）。
///
/// `$defs` 是形状库：导出的条目在 `properties` 有**同名** `$ref`，未导出的条目是
/// **内部定义**（内部 class / 内部 pure type），不进公共 API、不可作关系名。导出名与
/// 定义名同名保证「公共名 = 定义名」；别名导出（`properties.<k>` 指向 `$defs.<m>`，
/// `k ≠ m`）不在词汇内。`$ref` 目标是否存在由闸 ⑤ 判，本闸只判同名。
pub fn verify_mirror(value: &Value) -> Result<(), ApiError> {
    for (key, property) in properties_of(value).into_iter().flatten() {
        let Some(reference) = property.get("$ref").and_then(Value::as_str) else {
            continue;
        };
        let Some(name) = reference.strip_prefix(DEFS_FRAGMENT) else {
            continue;
        };
        if name == key {
            continue;
        }
        return Err(ApiError::Contract(format!(
            "`properties.{key}.$ref` 指向 `$defs.{name}`——导出名必须与 `$defs` 键同名：\
             把键改为 `{name}`，或把 `$defs` 条目改名；别名导出不在词汇内"
        )));
    }
    Ok(())
}

/// 闸 ⑦：跨元素 `$ref` 的文件部分逐字等于 `ref_relative(本FQN, 目标FQN) + <目标叶段>`。
///
/// 目标 FQN 由「本元素分层目录 + 相对前缀」解出（文件部分带 `.schema.json` 即入判；
/// 解不出——越界 / 带点的段——同样是错）。少一个 `../` 会绕过 `apiRefMissing` 并在
/// `.i.ts` 里 import 一个不存在的路径、到编译期才炸；因此前缀校验留在这里（只需两个
/// FQN 做纯计算，仍是文件级自洽）。文案并列「当前串」与「期望串」。同文件引用
/// （`#/$defs/<名>`）不在射程。
pub fn verify_ref_prefix(fqn: &str, value: &Value) -> Result<(), ApiError> {
    let mut references: Vec<String> = Vec::new();
    collect_refs(value, &mut references);
    for reference in references {
        let Some(file) = reference.split_once('#').map(|(file, _)| file) else {
            continue;
        };
        if file.is_empty() || !file.ends_with(SCHEMA_FILE_SUFFIX) {
            continue;
        }
        let Some(target) = paths::ref_target(fqn, file) else {
            return Err(ApiError::Contract(format!(
                "跨元素 `$ref` 的文件部分 `{file}` 解析不出目标元素（当前引用串 `{reference}`）\
                 ——MUST 是 `<相对前缀><目标叶段>.schema.json`，前缀按 \
                 `ref_relative(本元素, 目标元素)` 的规范形直接写，MUST NOT 手算层数"
            )));
        };
        let expected_file = format!(
            "{}{}{SCHEMA_FILE_SUFFIX}",
            paths::ref_relative(fqn, &target),
            paths::leaf_name(&target)
        );
        if file == expected_file {
            continue;
        }
        return Err(ApiError::Contract(format!(
            "跨元素 `$ref` 的前缀非法：当前串 `{reference}`，期望 `{expected_file}#/$defs/<名>`\
             ——前缀按 `ref_relative(本元素, 目标元素)` 的规范形直接写，MUST NOT 手算层数"
        )));
    }
    Ok(())
}

/// 闸 ⑧：顶层键**封闭六项**（`$schema` / `$id` / `title` / `$comment` / `$defs` /
/// `properties`），其中 `$id` / `title` / `$defs` / `properties` 四键 MUST 在场。
///
/// 自造的 `x-` 前缀键在这一层就被拒：`x-` 面封闭为 `x-function` / `x-class` / `x-common` /
/// `x-constructor` / `x-static` 五项（逐名，MUST NOT 写「等」），且五项都只在条目内部
/// （不在顶层）。
pub fn verify_top_level_keys(value: &Value) -> Result<(), ApiError> {
    let Some(object) = value.as_object() else {
        return Err(ApiError::Contract(
            "顶层必须是 JSON 对象（接口定义以 `$defs` / `properties` 两表承载导出名）".to_owned(),
        ));
    };
    for key in object.keys() {
        if !TOP_LEVEL_KEYS.contains(&key.as_str()) {
            return Err(ApiError::Contract(format!(
                "顶层出现未知键 `{key}`——顶层封闭为 {}；`x-` 面封闭为 `{X_FUNCTION}` / \
                 `x-class` / `x-common` / `{X_CONSTRUCTOR}` / `{X_STATIC}` 五项，且只在条目内部",
                TOP_LEVEL_KEYS.join(" / ")
            )));
        }
    }
    for key in REQUIRED_TOP_LEVEL_KEYS {
        if !object.contains_key(key) {
            return Err(ApiError::Contract(format!(
                "缺顶层键 `{key}`——必在场键：{}",
                REQUIRED_TOP_LEVEL_KEYS.join(" / ")
            )));
        }
    }
    if !object.get("properties").is_some_and(Value::is_object) {
        return Err(ApiError::Contract(
            "顶层键 `properties` 的值必须是对象（空面写 `{}`）".to_owned(),
        ));
    }
    if let Some(defs) = object.get("$defs") {
        if !defs.is_object() {
            return Err(ApiError::Contract(
                "顶层键 `$defs` 的值必须是对象（空面写 `{}`；`$defs` 非必须）".to_owned(),
            ));
        }
    }
    Ok(())
}

/// 顶层键封闭集（[`verify_top_level_keys`] 的唯一持有者）。
const TOP_LEVEL_KEYS: [&str; 6] = ["$schema", "$id", "title", "$comment", "$defs", "properties"];

/// 顶层必在场键（identity / 形态两闸的对象；`$defs` 非必须——class / function 可只落
/// 顶层 `properties`，pure type 的形状库才需要 `$defs`）。
const REQUIRED_TOP_LEVEL_KEYS: [&str; 3] = ["$id", "title", "properties"];

/// 函数标记层关键字（单点定义在 [`super::contract`]，形态闸与键名摘要共用）。
const X_FUNCTION: &str = super::contract::X_FUNCTION;

/// 构造入口关键字（单点定义在 [`super::contract`]；形态与落点判据、两个渲染器同调）。
const X_CONSTRUCTOR: &str = super::contract::X_CONSTRUCTOR;

/// 静态方法表关键字（同上）。
const X_STATIC: &str = super::contract::X_STATIC;

/// `$defs` 表（缺省 / 非对象 → `None`）。
fn defs_of(value: &Value) -> Option<&Map<String, Value>> {
    value.get("$defs").and_then(Value::as_object)
}

/// `properties` 表（缺省 / 非对象 → `None`）。
fn properties_of(value: &Value) -> Option<&Map<String, Value>> {
    value.get("properties").and_then(Value::as_object)
}

/// 一棵 JSON 子树内所有 `$ref` 字符串（[`verify_ref_prefix`] 的收集面）。
fn collect_refs(value: &Value, references: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                if key == "$ref" {
                    if let Some(reference) = inner.as_str() {
                        references.push(reference.to_owned());
                        continue;
                    }
                }
                collect_refs(inner, references);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_refs(item, references);
            }
        }
        _ => {}
    }
}

/// 错误面统一补文件前缀（第一行自足：文件 + 期望值 + 出路）。
///
/// 带 fqn 的闸（identity / `$ref` 前缀）不必自带文件名，故这里统一补一次即可（本函数
/// 只看前缀是否已在，避免双写）。
fn locate(file: &str, error: ApiError) -> ApiError {
    let message = error.message();
    if message.starts_with(file) {
        return error;
    }
    ApiError::Contract(format!("{file}: {message}"))
}

/// **条目层允许集的结构键部分**（判定 = 本集 ∪ 注记切片 `contract::ANNOTATION_KEYS` ⇒
/// 两者的并集恰是规格里的条目层 21 键表；结构性消除注记双写）。
///
/// 逐键点名消费者（无消费者的键不进表）：`$ref` → `Contract::from_schema` / `reexport_defs`；
/// `type` → `shape_of` / `def_shape`；`properties` → `class_trait_block` / `interface_block`；
/// `required` → 可选轴（`Option<T>` / `{field}?: T`）；`oneOf` / `anyOf` → `union_choices`；
/// `default` → `enum_default_variant`；`minimum` / `maximum` / `exclusive*` → `integer_type`；
/// `x-class` / `x-constructor` / `x-static` → 类语义；
/// `items` · `additionalProperties` → `shape_of` / `def_shape` / `value_type`（具名容器：
/// array / map newtype）。
const ENTRY_STRUCTURAL_KEYS: [&str; 16] = [
    "$ref",
    "type",
    "properties",
    "required",
    "items",
    "additionalProperties",
    "oneOf",
    "anyOf",
    "default",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "x-class",
    X_CONSTRUCTOR,
    X_STATIC,
];

/// **条目层 `type` 值域**（缺省合法）：六值——标量四值 ∪ `object` ∪ **具名容器 `array`**
/// （`type: "array"` + 必填 `items`）；`null` 与数组形态一律拒（nullable 只属值位：
/// `nullable_breakdown` 在值位侧）。
const ENTRY_TYPE_VALUES: [&str; 6] = ["object", "string", "integer", "number", "boolean", "array"];

/// **值位允许集的结构键部分**（判定 = 本集 ∪ 注记切片 ∪ 映射规则协议键
/// [`protocol_value_keys`] ⇒ 静态 19 键 + 动态规则键）。含 `properties` / `required`
/// （值位内联 object 是协议内合法形态）与 `items` / `additionalProperties`。
const VALUE_STRUCTURAL_KEYS: [&str; 14] = [
    "$ref",
    "type",
    "properties",
    "required",
    "items",
    "additionalProperties",
    "oneOf",
    "anyOf",
    "const",
    "default",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
];

/// **值位 `type` 值域**：条目层六值 + `null`（数组形态另判，见 [`verify_value_type`]）。
const VALUE_TYPE_VALUES: [&str; 7] = [
    "object", "string", "integer", "number", "boolean", "array", "null",
];

/// **构图族**（断言了组合，本协议零渲染消费者）——**只喂文案，MUST NOT 参与判定**：判定是
/// allowlist，表外键即使不在这两族里也照样被拒（落未归类措辞）。新增键 MUST 改规格里的集表，
/// MUST NOT 只加进本表。
const COMPOSITION_KEYS: [&str; 16] = [
    "allOf",
    "not",
    "if",
    "then",
    "else",
    "dependentSchemas",
    "dependentRequired",
    "dependencies",
    "patternProperties",
    "propertyNames",
    "unevaluatedProperties",
    "unevaluatedItems",
    "prefixItems",
    "contains",
    "minContains",
    "maxContains",
];

/// **约束族**（断言了约束，本协议零渲染消费者）——只喂文案，纪律同 [`COMPOSITION_KEYS`]。
const CONSTRAINT_KEYS: [&str; 10] = [
    "pattern",
    "format",
    "minLength",
    "maxLength",
    "minItems",
    "maxItems",
    "uniqueItems",
    "multipleOf",
    "minProperties",
    "maxProperties",
];

/// 条目层允许集判定（结构键 ∪ 注记切片——注记子集与 `$ref` 兄弟键判据同源，不另抄字面量）。
fn is_allowed_entry_key(key: &str) -> bool {
    ENTRY_STRUCTURAL_KEYS.contains(&key) || contract::is_annotation_key(key)
}

/// 值位允许集判定（结构键 ∪ 注记切片 ∪ 映射规则协议键）。
fn is_allowed_value_key(key: &str, protocol: &[String]) -> bool {
    VALUE_STRUCTURAL_KEYS.contains(&key)
        || contract::is_annotation_key(key)
        || protocol.iter().any(|rule| rule == key)
}

/// 族别归因（**只喂文案**；[`None`] = 未归类）。判定本身是 allowlist，本函数不参与放行。
fn key_family(key: &str) -> Option<&'static str> {
    if COMPOSITION_KEYS.contains(&key) {
        return Some("构图族");
    }
    if CONSTRAINT_KEYS.contains(&key) {
        return Some("约束族");
    }
    None
}

/// 表外键的族别措辞（三族共用：构图族 / 约束族 / 未归类）。
fn key_family_note(key: &str) -> String {
    match key_family(key) {
        Some(family) => format!(
            "（{family}：断言了{}，本协议零支持——两个渲染器结构上不认这些词，放行即静默丢）",
            if family == "构图族" {
                "组合"
            } else {
                "约束"
            }
        ),
        None => "（未归类：本协议零消费者）".to_owned(),
    }
}

/// 条目层允许集的展示串（文案用；结构键 + 注记五项）。
fn entry_allowlist() -> String {
    let mut keys: Vec<&str> = ENTRY_STRUCTURAL_KEYS.to_vec();
    keys.extend(contract::ANNOTATION_KEYS);
    keys.join(" / ")
}

/// 值位允许集的展示串（文案用；结构键 + 注记五项 + 映射规则键现名——规则表已置空 ⇒
/// 现网零键）。
fn value_allowlist(protocol: &[String]) -> String {
    let mut keys: Vec<&str> = VALUE_STRUCTURAL_KEYS.to_vec();
    keys.extend(contract::ANNOTATION_KEYS);
    let mut shown = keys.join(" / ");
    for key in protocol {
        shown.push_str(" / ");
        shown.push_str(key);
    }
    shown
}

/// 值位允许集的**动态部分**：映射规则表的协议键（`common.json` 的规则名经
/// [`super::protocol_key`] 归一；规则表本期置空 ⇒ 派生结果为零键，`outcome` 不再合法）。
///
/// 派生的理由是「增删规则必须自动跟随」：手抄一份规则名即会在改表时与真实契约分叉。
/// `meta()` 是 `include_str!` 的纯函数（零读盘），故本函数不破 [`validate_schema`] 的
/// 纯函数面，也不改它的签名。
fn protocol_value_keys() -> Vec<String> {
    super::meta()
        .common
        .keys()
        .map(|name| super::protocol_key(name))
        .collect()
}

/// 条目层三判（**E → G1 → G4**，顺序即错误面，MUST NOT 调换：`type` 落在值域外时，键集 /
/// union 的文案就不是首要问题；`array` 已在值域内，`items` 的配套归
/// [`verify_key_applicability`]，排在本函数之后）。
fn verify_entry_keys(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError> {
    verify_entry_type(name, definition)?;
    verify_entry_key_set(name, definition)?;
    verify_union_exclusivity(&format!("$defs.{name}"), definition)
}

/// **E · 条目层 `type` 值域**：缺省合法；字符串形态 MUST ∈ [`ENTRY_TYPE_VALUES`]；其余形态
/// （数组形态）全拒。
///
/// 这是**值域谓词**，MUST NOT 被实现成第二套形状判定——`shape_of` / `def_shape` 的判序与
/// 「形态判定只做一次」的纪律逐字不变。值域内的 `type` 是否与同层结构键配套由
/// [`verify_key_applicability`] 判（本函数只判值域，两步分工不改判序 E → G1 → G4）。
fn verify_entry_type(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError> {
    let Some(declared) = definition.get("type") else {
        return Ok(());
    };
    let actual = match declared.as_str() {
        Some(kind) if ENTRY_TYPE_VALUES.contains(&kind) => return Ok(()),
        Some(kind) => format!("`{kind}`"),
        None => format!("{} `{declared}`", kind_of(declared)),
    };
    Err(ApiError::Contract(format!(
        "`$defs.{name}.type` 是 {actual}——条目层 `type` 值域封闭为 {}（或缺省）：`$defs` 条目是\
         具名类型，nullable 只属值位。出路：条目层容器写 `items`（`\"type\": \"array\"`，必填）\
         或对象型 `additionalProperties`（`\"type\": \"object\"`）；可空写进值位（\
         `\"type\": [\"string\", \"null\"]` 一类只在值位合法）",
        ENTRY_TYPE_VALUES.join(" / ")
    )))
}

/// **G1 · 条目层键集**：`$defs.<T>` 的键 MUST ⊆ 条目层允许集（结构键 ∪ 注记切片）。
///
/// 表外键按 [`key_family_note`] 的族别措辞（构图族 / 约束族 / 未归类），出路并列条目层容器
/// 的两形态（`items` / 对象型 `additionalProperties`）。
fn verify_entry_key_set(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError> {
    for key in definition.keys() {
        if is_allowed_entry_key(key) {
            continue;
        }
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.{key}` 不在条目层允许集内{}——条目层允许集 = {}。出路：成员写进 \
             `properties`；容器写 `items`（`\"type\": \"array\"`）或对象型 `additionalProperties`\
             （`\"type\": \"object\"`）。新增键 MUST 先改规格里的集表",
            key_family_note(key),
            entry_allowlist()
        )));
    }
    Ok(())
}

/// **G4 · `oneOf` 与 `anyOf` MUST NOT 并存**（条目层与值位**同一实现**、同一文案）。
///
/// 今天两层各有一套静默优先级（条目层 `oneOf.or_else(anyOf)`、值位 `anyOf.or_else(oneOf)`）
/// ——同一份 schema 在两处含义不同，且落后的那一支整段丢。
fn verify_union_exclusivity(pointer: &str, object: &Map<String, Value>) -> Result<(), ApiError> {
    if !(object.contains_key("oneOf") && object.contains_key("anyOf")) {
        return Ok(());
    }
    Err(ApiError::Contract(format!(
        "`{pointer}` 同时带 `oneOf` 与 `anyOf`——两键 MUST NOT 并存：条目层优先 `oneOf`、值位优先 \
         `anyOf`（同一份 schema 在两处含义不同），且落后的那一支整段丢（两渲染器只读一支）。\
         出路：只留一个"
    )))
}

/// **结构键适用性表**（⑨ 内统一判据）：`oneOf` / `anyOf` 独占形状位时同层 MUST NOT 出现的
/// 兄弟结构键（两层同判，[`verify_key_applicability`]）。
const UNION_EXCLUSIVE_KEYS: [&str; 5] = [
    "type",
    "properties",
    "required",
    "items",
    "additionalProperties",
];

/// 适用性谓词的**层界**：值形状判据（`items` 必填且是 schema、`additionalProperties` 值须
/// JSON 对象、`properties` ∧ `additionalProperties` 互斥）只在条目层生效——值位布尔
/// `additionalProperties`（`Store.schema.json` 的 `event`）与值位 `{properties,
/// additionalProperties}` 并存维持既有静默兜底，MUST NOT 在值位判值形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// `$defs.<T>` 条目层
    Entry,
    /// 值位（字段值 / 参数位 / 元素位 / union 分支…）
    Value,
}

/// 同层 `type` 的归一读法：`Entry` 只认字符串形态（数组形态已被 E 拒）；`Value` 另认数组
/// 形态的**唯一非 `null` 项**（[`verify_value_type`] 已判恰一个）——既有可空数组写法
/// `["array", "null"]` 归一成 `array`，不误伤。
fn normalized_type(object: &Map<String, Value>, layer: Layer) -> Option<&str> {
    match object.get("type")? {
        Value::String(kind) => Some(kind.as_str()),
        Value::Array(items) if layer == Layer::Value => items
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null"),
        _ => None,
    }
}

/// **结构键适用性**（条目层与值位同判；判序固定，文案统一带族别词「结构键适用性」）：
///
/// 1. **union 独占形状位**（两层同判）：含 `oneOf` / `anyOf` 时同层 MUST NOT 出现 `type` /
///    `properties` / `required` / `items` / `additionalProperties`（`description` / `default`
///    可与 union 并存）——三个形状判定与值位可空拆解都先判 union，兄弟结构键会被静默丢；
/// 2. **`type` 匹配**（两层同判）：`items` ⇒ 同层 `type == "array"`；`additionalProperties` /
///    `properties` / `required` ⇒ 同层 `type == "object"`；`type` 缺省或错配即拒；
/// 3. **条目层附加**（仅 [`Layer::Entry`]）：`array` 条目 `items` 必填且值须 JSON 对象；
///    `additionalProperties` 值须 JSON 对象（布尔 / 数组拒）；`properties` ∧
///    `additionalProperties` 互斥（fail-closed）。
fn verify_key_applicability(
    pointer: &str,
    object: &Map<String, Value>,
    layer: Layer,
) -> Result<(), ApiError> {
    if let Some(union) = ["oneOf", "anyOf"]
        .into_iter()
        .find(|key| object.contains_key(*key))
    {
        let conflicts: Vec<&str> = UNION_EXCLUSIVE_KEYS
            .into_iter()
            .filter(|key| object.contains_key(*key))
            .collect();
        if !conflicts.is_empty() {
            return Err(ApiError::Contract(format!(
                "`{pointer}` 的结构键适用性不成立：`{union}` 独占形状位，同层 MUST NOT 出现 {}——\
                 三个形状判定与值位可空拆解都先判 union，兄弟结构键会被静默丢。出路：只留一个\
                 形状（union 分支留 `{union}`，结构键展开成普通条目；`description` / `default` \
                 可与 union 并存）",
                conflicts
                    .iter()
                    .map(|key| format!("`{key}`"))
                    .collect::<Vec<String>>()
                    .join(" / ")
            )));
        }
    }
    let declared = normalized_type(object, layer);
    for key in ["items", "properties", "required", "additionalProperties"] {
        if !object.contains_key(key) {
            continue;
        }
        let expected = if key == "items" { "array" } else { "object" };
        if declared == Some(expected) {
            continue;
        }
        let actual = match declared {
            Some(kind) => format!("`{kind}`"),
            None => "缺省".to_owned(),
        };
        return Err(ApiError::Contract(format!(
            "`{pointer}.{key}` 的结构键适用性不成立：同层 `type` 实际为 {actual}，而 `{key}` \
             要求 `\"{expected}\"`。出路：把 `{pointer}.type` 补 / 改成 `\"{expected}\"`，或删掉 \
             `{key}`（`items` 只属 `\"array\"` 条目，`properties` / `required` / \
             `additionalProperties` 只属 `\"object\"` 条目）"
        )));
    }
    if layer == Layer::Value {
        return Ok(());
    }
    if declared == Some("array") {
        match object.get("items") {
            Some(items) if items.is_object() => {}
            Some(items) => {
                return Err(ApiError::Contract(format!(
                    "`{pointer}.items` 的结构键适用性不成立：值必须是 JSON 对象（schema），实际为 \
                     {} `{items}`。出路：元素位写成完整值位语法（如 `{{\"type\": \"string\"}}` 或 \
                     `{{\"$ref\": \"#/$defs/<名>\"}}`）",
                    kind_of(items)
                )))
            }
            None => {
                return Err(ApiError::Contract(format!(
                    "`{pointer}.items` 的结构键适用性不成立：条目层 `\"type\": \"array\"` 是具名\
                     容器（newtype `Vec<T>`），`items` 必填。出路：补 `\"items\"`（元素位接受完整\
                     值位语法：`$ref` / 可空 / 嵌套容器 / 内联 object…）"
                )))
            }
        }
    }
    if let Some(values) = object.get("additionalProperties") {
        if !values.is_object() {
            return Err(ApiError::Contract(format!(
                "`{pointer}.additionalProperties` 的结构键适用性不成立：值须是 JSON 对象（schema），\
                 实际为 {} `{values}`——布尔 / 数组不是 schema（具名 map 条目要的是值位 schema）。\
                 出路：把值写成单元格的值位 schema（如 `{{\"type\": \"string\"}}`），或删掉该键",
                kind_of(values)
            )));
        }
        if object.contains_key("properties") {
            return Err(ApiError::Contract(format!(
                "`{pointer}` 同时带 `properties` 与 `additionalProperties`——条目层结构键适用性\
                 二选一（fail-closed：`properties` 是固定成员、`additionalProperties` 是任意键字典，\
                 并存即两份形状）。出路：删掉其中一个（固定成员留 `properties`；字典留对象型 \
                 `additionalProperties`）"
            )));
        }
    }
    Ok(())
}

/// **G2 · 值位根（R2–R7，枚举式，MUST NOT 纯递归）**。
///
/// 为什么不能纯递归：`x-function` 内层是自由形状（`params[]` 的 `name` / `async` / `owner`
/// 不是 schema），`default` 是标量、`examples` 是任意 JSON 数组——「碰到对象就判」会把这些
/// 全判成未知键。
///
/// ```text
/// R2 条目成员   $defs.<T>.properties.<f>  ← 带 x-function ⇒ 其 `.x-function` 下的 params[].schema /
///                                          returns / throw 是根（方法 / 函数指针字段）；否则该值本身是值位 schema
/// R3 构造入口   $defs.<T>.x-constructor.x-function.params[].schema
/// R4 静态方法   $defs.<T>.x-static.<名>.x-function.params[].schema / returns / throw
/// R5 union 分支 条目层 oneOf / anyOf 的每个分支（分支走同一 value_type）
/// R6 容器元素位 $defs.<T>.items（对象形态）← 具名 array 条目的元素位
/// R7 字典值位   $defs.<T>.additionalProperties（对象形态）← 具名 map 条目的值位
/// ```
fn verify_value_positions(
    name: &str,
    definition: &Map<String, Value>,
    protocol: &[String],
) -> Result<(), ApiError> {
    if let Some(fields) = definition.get("properties").and_then(Value::as_object) {
        for (field, property) in fields {
            let pointer = format!("$defs.{name}.properties.{field}");
            match property.get(X_FUNCTION).and_then(Value::as_object) {
                Some(function) => visit_function_value_roots(
                    &format!("{pointer}.{X_FUNCTION}"),
                    function,
                    protocol,
                )?,
                None => visit_value(&pointer, property, protocol)?,
            }
        }
    }
    let constructor = definition
        .get(X_CONSTRUCTOR)
        .and_then(Value::as_object)
        .and_then(|constructor| constructor.get(X_FUNCTION))
        .and_then(Value::as_object);
    if let Some(function) = constructor {
        visit_function_value_roots(
            &format!("$defs.{name}.{X_CONSTRUCTOR}.{X_FUNCTION}"),
            function,
            protocol,
        )?;
    }
    if let Some(statics) = definition.get(X_STATIC).and_then(Value::as_object) {
        for (member, value) in statics {
            let function = value.get(X_FUNCTION).and_then(Value::as_object);
            if let Some(function) = function {
                visit_function_value_roots(
                    &format!("$defs.{name}.{X_STATIC}.{member}.{X_FUNCTION}"),
                    function,
                    protocol,
                )?;
            }
        }
    }
    for key in ["oneOf", "anyOf"] {
        let Some(branches) = definition.get(key).and_then(Value::as_array) else {
            continue;
        };
        for (index, branch) in branches.iter().enumerate() {
            visit_value(&format!("$defs.{name}.{key}[{index}]"), branch, protocol)?;
        }
    }
    // R6 / R7 · 具名容器的元素位与字典值位（只认对象形态：布尔 / 数组不是 schema，不下降）
    for key in ["items", "additionalProperties"] {
        let Some(root) = definition.get(key).filter(|value| value.is_object()) else {
            continue;
        };
        visit_value(&format!("$defs.{name}.{key}"), root, protocol)?;
    }
    Ok(())
}

/// **R1 · 模块 op 的值位**（全文档单趟）：`properties.<k>.x-function.params[].schema` /
/// `.returns` / `.throw` 是根——`x-function` 内层其余键零判定（自由形状，裁决 C）。
fn verify_module_value_positions(schema: &Value, protocol: &[String]) -> Result<(), ApiError> {
    let Some(properties) = properties_of(schema) else {
        return Ok(());
    };
    for (op, property) in properties {
        let function = property.get(X_FUNCTION).and_then(Value::as_object);
        if let Some(function) = function {
            visit_function_value_roots(
                &format!("properties.{op}.{X_FUNCTION}"),
                function,
                protocol,
            )?;
        }
    }
    Ok(())
}

/// 签名位的值位根（R1 / R2 方法分流 / R3 / R4 的**唯一**走向）：只读 `params[].schema` 与
/// `returns` / `throw`；`params[].name` / `async` / `owner` / `description` **零判定**
/// （`x-function` 内层自由形状，裁决 C）。
fn visit_function_value_roots(
    pointer: &str,
    function: &Map<String, Value>,
    protocol: &[String],
) -> Result<(), ApiError> {
    if let Some(params) = function.get("params").and_then(Value::as_array) {
        for (index, param) in params.iter().enumerate() {
            let Some(schema) = param.get("schema") else {
                continue;
            };
            visit_value(
                &format!("{pointer}.params[{index}].schema"),
                schema,
                protocol,
            )?;
        }
    }
    if let Some(returns) = function.get("returns") {
        visit_value(&format!("{pointer}.returns"), returns, protocol)?;
    }
    if let Some(throw) = function.get("throw") {
        visit_value(&format!("{pointer}.throw"), throw, protocol)?;
    }
    Ok(())
}

/// **值位 `type` 值域**：字符串形态 MUST ∈ [`VALUE_TYPE_VALUES`]；数组形态要求「每项都是字符串
/// ∧ 每项 ∈ 值域 ∧ **非 `null` 项恰一个**」（`["null"]` 指向 `"type": "null"`；
/// `["string","integer"]` 是多类型联合——渲染器会静默丢，故拒）。
fn verify_value_type(pointer: &str, object: &Map<String, Value>) -> Result<(), ApiError> {
    let Some(declared) = object.get("type") else {
        return Ok(());
    };
    let invalid = |actual: String, hint: &str| {
        ApiError::Contract(format!(
            "`{pointer}.type` 是 {actual}——值位 `type` 值域封闭为 {}，数组形态只接受 `[X]` / \
             `[X, \"null\"]`（非 `null` 项恰一个）。{hint}",
            VALUE_TYPE_VALUES.join(" / ")
        ))
    };
    if let Some(kind) = declared.as_str() {
        if VALUE_TYPE_VALUES.contains(&kind) {
            return Ok(());
        }
        return Err(invalid(
            format!("`{kind}`"),
            "出路：`type` 只写值域内的单个值（容器 / 可空都写这一处）",
        ));
    }
    let Some(kinds) = declared.as_array() else {
        return Err(invalid(
            format!("{} `{declared}`", kind_of(declared)),
            "出路：`type` 只写字符串或上述数组形态",
        ));
    };
    let mut non_null = 0usize;
    for item in kinds {
        match item.as_str() {
            Some(kind) if VALUE_TYPE_VALUES.contains(&kind) => {
                if kind != "null" {
                    non_null += 1;
                }
            }
            _ => {
                return Err(invalid(
                    format!("数组形态 `{declared}`（含非字符串或值域外的项）"),
                    "出路：数组形态的每项都必须是值域内的字符串",
                ))
            }
        }
    }
    match non_null {
        1 => Ok(()),
        0 => Err(invalid(
            format!("`{declared}`（没有非 `null` 项）"),
            "出路：纯 null 写 `\"type\": \"null\"`，MUST NOT 用只含 `null` 的数组",
        )),
        _ => Err(invalid(
            format!("多类型联合 `{declared}`"),
            "出路：多类型联合只渲染一支、其余静默丢——拆成两处（数据字段各写自己的 `type`），\
             可空写 `[X, \"null\"]`",
        )),
    }
}

/// **G2 · 值位封闭的递归主体**（下行口四个，不是三个）。
///
/// 内部顺序固定（MUST NOT 调换）：① 值位 `type` 值域 → ② 键集（`enum` 特判：表外键，但规格
/// 要专属出路）→ ③ `$ref` 兄弟键 ⊆ 注记集 → ④ G4 → ⑤ 结构键适用性（值位同判：union 独占
/// 形状位 + 同层 `type` 匹配；值形状判据只在条目层）→ ⑥ 四个下行口
/// （`properties.<f>` / `items` / `additionalProperties` / `oneOf`·`anyOf[i]`）。
///
/// 只有对象形态才下降：`additionalProperties: false`（布尔是断言）与 tuple 形态 `items`
/// （数组）都不是 schema，下降会把标量当 schema 判。
fn visit_value(pointer: &str, schema: &Value, protocol: &[String]) -> Result<(), ApiError> {
    let Some(object) = schema.as_object() else {
        return Ok(());
    };
    verify_value_type(pointer, object)?;
    for key in object.keys() {
        if is_allowed_value_key(key, protocol) {
            continue;
        }
        if key == "enum" {
            return Err(ApiError::Contract(format!(
                "`{pointer}.enum` 是退役写法——值位闭集 MUST 写成 `\"oneOf\": [{{\"const\": \
                 \"<值>\", \"description\": \"<语义>\"}}, …]`：每个取值一个分支，`const` 承载\
                 线格式的值、`description` 承载该值的语义；`enum` 数组的逐值语义没有落点"
            )));
        }
        return Err(ApiError::Contract(format!(
            "`{pointer}.{key}` 不在值位允许集内{}——值位允许集 = {}。出路：成员写进 \
             `properties`；容器写 `items` / `additionalProperties`；新增键 MUST 先改规格里的集表",
            key_family_note(key),
            value_allowlist(protocol)
        )));
    }
    if object.contains_key("$ref") {
        for key in object.keys() {
            if key == "$ref" || contract::is_annotation_key(key) {
                continue;
            }
            return Err(ApiError::Contract(format!(
                "`{pointer}` 的 `$ref` 带兄弟键 `{key}`——值位 `$ref` 的其余键 MUST ⊆ 注记集（{}）：\
                 渲染器只读 `$ref`，其余键会被静默丢。出路：删掉该键，或去掉 `$ref` 展开成完整\
                 值位 schema",
                contract::ANNOTATION_KEYS.join(" / ")
            )));
        }
    }
    verify_union_exclusivity(pointer, object)?;
    verify_key_applicability(pointer, object, Layer::Value)?;
    if let Some(fields) = object.get("properties").and_then(Value::as_object) {
        for (field, property) in fields {
            visit_value(&format!("{pointer}.properties.{field}"), property, protocol)?;
        }
    }
    if let Some(items) = object.get("items").filter(|value| value.is_object()) {
        visit_value(&format!("{pointer}.items"), items, protocol)?;
    }
    if let Some(values) = object
        .get("additionalProperties")
        .filter(|value| value.is_object())
    {
        visit_value(&format!("{pointer}.additionalProperties"), values, protocol)?;
    }
    for key in ["oneOf", "anyOf"] {
        let Some(branches) = object.get(key).and_then(Value::as_array) else {
            continue;
        };
        for (index, branch) in branches.iter().enumerate() {
            visit_value(&format!("{pointer}.{key}[{index}]"), branch, protocol)?;
        }
    }
    Ok(())
}

/// `$defs` 五条规则 + 透传条目的形态（G3 / B1）+ `x-class` 的骨架 / 形态 / 落点判据 +
/// 条目层与值位的键集封闭（E / G1 / G2 / G4）：
///
/// 1. 身份 = 键名（JSON 对象天然键唯一）；
/// 2. 嵌套 `$defs` MUST 为空——名字提升后原名保留，MUST NOT 构成作用域；
/// 3. 所有 `$ref` target MUST 是顶层条目（`#/$defs/<名>`）或外部文件形式
///    （`<相对前缀><叶段>.schema.json#/$defs/<名>`）；**`$defs` 条目的 `$ref` 只许外部形式**
///    ——本地别名（`#/$defs/<名>`）判死（[`is_top_level_ref`] 命中即错，B1）；
/// 4. 同名只定义一次；
/// 5. **MUST NOT 按结构去重**（本函数不做任何合并动作即满足；相等形状不合并）；
/// 6. 任意对象位的 `x-common.degraded` 取值 MUST ∈ 封闭四值词表 [`DEGRADED_KINDS`]
///    （**非字符串亦拒收**），错误点名该标记的 JSON pointer 并列四值；`x-common.note`
///    不受校验、不进债表（自由注记）；
/// 7. **封闭词表形态三判**（[`verify_closed_vocabulary`]，排在每条目末尾 ⇒ 既有五条规则与
///    `x-class` 骨架规则先命中）：条目顶层 `enum` 拒收 / 条目顶层裸 `const` 拒收 / 条目第一层
///    `properties` 的键 ∈ 四不可 raw 词拒收；
/// 8. **条目层键集封闭**（[`verify_entry_keys`]，E → G1 → G4；紧随封闭词表三判之后）：
///    `type` 值域（[`ENTRY_TYPE_VALUES`]）→ 允许集（[`ENTRY_STRUCTURAL_KEYS`] ∪ 注记切片）→
///    `oneOf` 与 `anyOf` 不并存；
/// 9. **结构键适用性**（[`verify_key_applicability`]，条目层调用；值位调用在 [`visit_value`]
///    内）：union 独占形状位 → 同层 `type` 匹配 → 条目层值形状（`array` 条目 `items` 必填、
///    `additionalProperties` 值须 JSON 对象、`properties` ∧ `additionalProperties` 互斥）；
/// 10. **值位键集封闭**（[`verify_value_positions`]，G2）：R2–R7 枚举式根（R6 `$defs.<T>.items`
///     / R7 `$defs.<T>.additionalProperties`）→ [`visit_value`]（值位 `type` 值域 → 键集
///     （`enum` 退役）→ `$ref` 兄弟键 → G4 → 结构键适用性 → 四个下行口）；循环之后另有 R1
///     模块 op 值位（[`verify_module_value_positions`]）单趟。**MUST NOT 纯递归**：
///     `x-function` 内层是自由形状、`default` / `examples` 不是 schema。
///
/// 逐条目判序固定：E → G1 → G4 → 适用性 → G2 值位根（闸数仍九道）。
///
/// `x-class: true` 的类型是类：骨架（`type` / 无 `additionalProperties`）与成员（方法 /
/// 数据字段）分两处声明。判序固定（判序即错误面）：
///
/// ① 条目缺 `type: "object"`（骨架不在场：标准校验器视作任意值，且 `type: "string"` 一类会被
/// 静默吞成 trait）→ 错误；
/// ② 条目带 `additionalProperties`（对象 / 布尔形态同拒：字典断言与「类」语义互斥，
/// 放行即静默丢）→ 错误；
/// ③ `required` 列了方法（`x-function` 成员恒为必选，列了不会生效）→ 错误；
/// ④ `x-constructor` / `x-static` 的形态（[`verify_class_members`]）。
///
/// `properties` 成员按形状二分：带 `x-function` 即方法，其余即数据字段；字段值形态沿用
/// 对象字段的 `value_type` 空间。两类成员都合法，不再要求「全为方法」。
///
/// 逐条目循环之后另有**两个新键的落点单趟**（[`verify_class_key_positions`]），最后是降级
/// 词表扫描。全部拦在装载期（[`super::load_contracts`] 随即中止、不产出半真报告）；
/// 反方向的「`properties` 全为函数却未标 `x-class`」只是意图提示（警告），落
/// [`super::emit::render_target`] 的语言分派处。
pub fn verify_defs(schema: &Value) -> Result<(), ApiError> {
    let Some(defs) = schema.get("$defs").map(|value| {
        value
            .as_object()
            .ok_or_else(|| ApiError::Contract("`$defs` 的值必须是对象（空面写 `{}`）".to_owned()))
    }) else {
        // `$defs` 非必须（统一导出模型）：class / function 只在顶层 `properties` 时，
        // 不需要形状库；pure type 的导出才落 `$defs` + `properties.$ref` 镜像。
        return Ok(());
    };
    let defs = defs?;
    // 值位允许集的**动态部分**：映射规则表的协议键（`common.json` 的规则名经
    // `protocol_key` 归一；规则表本期置空 ⇒ 零键）。MUST NOT 手抄规则名——增删规则必须
    // 自动跟随，否则下一次改表时契约与写闸会分叉。
    let protocol = protocol_value_keys();
    for (name, definition) in defs {
        let Some(definition) = definition.as_object() else {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}` 的值必须是 JSON 对象（实际为 {}）",
                kind_of(definition)
            )));
        };
        if let Some(nested) = definition.get("$defs") {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}` 内出现嵌套 `$defs`——嵌套定义 MUST 提升到顶层且原名保留（{}）",
                kind_of(nested)
            )));
        }
        if let Some(reference) = definition.get("$ref") {
            let Some(reference) = reference.as_str() else {
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}.$ref` 必须是字符串"
                )));
            };
            // B1 · 本地别名判死（`#/$defs/<名>`）：两渲染器对含 `$ref` 的条目早返回、透传段
            // 又解不出本地目标 ⇒ 声明合法、产物零字节的幽灵；同文件复用直接在各处写 `$ref`。
            if is_top_level_ref(reference) {
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}.$ref` 指向本文件的 `{reference}`——本地别名无落点（两渲染器对含 \
                     `$ref` 的条目早返回、透传段又解不出本地目标：声明合法、产物零字节）。出路：\
                     同文件复用直接在各处写 `$ref`；跨元素透传写 \
                     `<相对前缀><叶段>.schema.json#/$defs/<名>`"
                )));
            }
            if !is_external_ref(reference) {
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}.$ref` 指向 `{reference}`——target MUST 是顶层 `$defs` 条目\
                     或外部契约文件，MUST NOT 指向 `properties` / `items` / `allOf/0` 一类无名位置"
                )));
            }
            // G3 · 兄弟键 MUST ⊆ 注记集（allowlist，不是六项黑名单）：任何结构关键字与 `$ref`
            // 并存都令该条目「既是透传又是本地定义」，而产物两侧只读其一 ⇒ 静默丢一半。
            for key in definition.keys() {
                if key == "$ref" || contract::is_annotation_key(key) {
                    continue;
                }
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}` 同时带 `$ref` 与结构关键字 `{key}`——透传条目的兄弟键 MUST ⊆ \
                     注记集（{}）：注记不携带断言，故与透传并存合法；结构关键字携带即沦为重复\
                     定义，生成物两侧零字节（渲染器对含 `$ref` 的条目早返回、透传段只认 `$ref`）。\
                     出路：删掉该键，或去掉 `$ref` 写成完整本地定义",
                    contract::ANNOTATION_KEYS.join(" / ")
                )));
            }
        }
        // `x-class: true` 的类型是类：骨架（`type` / 无 `additionalProperties`）与成员
        // （方法 / 数据字段）分两处声明。判序固定（判序即错误面）：`type: "object"` →
        // 无 `additionalProperties` → `required` 只列数据字段 → 两键形态。①② 两条排在
        // 既有两条**之前**——「你不是 object」与「你是字典」都比「required 列了方法」更根本；
        // 排在嵌套 `$defs` 与 `$ref` 两条之后（外层规则优先，MUST NOT 遮蔽既有五条 `$defs`
        // 规则）。
        if definition.get("x-class").and_then(Value::as_bool) == Some(true) {
            if definition.get("type").and_then(Value::as_str) != Some("object") {
                let actual = match definition.get("type") {
                    Some(Value::String(text)) => format!("`{text}`"),
                    Some(other) => format!("{} `{other}`", kind_of(other)),
                    None => "缺省".to_owned(),
                };
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}.type` 必须是 `\"object\"`（实际为 {actual}）——`x-class` 声明\
                     类语义，骨架（标准 JSON Schema 能看见的形状）MUST 同时在场：补 \
                     `\"type\": \"object\"` 即通过（不写 `type` 的条目在标准校验器里是「任意值」，\
                     而 `type: \"string\"` 一类会被静默吞成 trait）"
                )));
            }
            if definition.contains_key("additionalProperties") {
                return Err(ApiError::Contract(format!(
                    "`$defs.{name}` 标了 `x-class` 却带 `additionalProperties`——它断言「键任意、\
                     值同型、无行为」，与「类」语义互斥，放行即静默丢。两条出路：\
                     ① 去掉 `x-class` 变具名 map 类型（`\"type\": \"object\"` + 对象型 \
                     `additionalProperties` ⇒ newtype `BTreeMap<String, T>`）；\
                     ② 若本意是「类成员」，去掉 `additionalProperties`——类成员写在 `properties`\
                     （方法 / 数据字段），没有实例字典面"
                )));
            }
            // `required` 只列数据字段：方法（`x-function` 成员）恒为必选，列进 `required`
            // 不会生效（TS 侧静默忽略、Rust 侧无意义），故在这里 fail-closed。
            if let Some(required) = definition.get("required").and_then(Value::as_array) {
                let properties = definition.get("properties").and_then(Value::as_object);
                for (index, element) in required.iter().enumerate() {
                    let Some(key) = element.as_str() else {
                        continue;
                    };
                    if properties
                        .and_then(|properties| properties.get(key))
                        .is_some_and(|property| property.get("x-function").is_some())
                    {
                        return Err(ApiError::Contract(format!(
                            "`$defs.{name}.required[{index}]` 指向方法 `{key}`——`x-class` 的 \
                             `required` 只允许列数据字段（方法恒为必选，列了也不会生效）；\
                             从 `required` 移除 `{key}`"
                        )));
                    }
                }
            }
            verify_class_members(name, definition)?;
        }
        collect_nested_refs(name, definition)?;
        // 封闭词表形态三判：排在每条目末尾 ⇒ 既有五条 `$defs` 规则与 `x-class` 骨架规则
        // 先命中（外层规则与骨架规则优先，MUST NOT 被新判据遮蔽）
        verify_closed_vocabulary(name, definition)?;
        // 条目层键集封闭三判（E → G1 → G4），紧随封闭词表三判之后
        verify_entry_keys(name, definition)?;
        // 结构键适用性（条目层：union 独占形状位 + 同层 `type` 匹配 + 值形状）
        verify_key_applicability(&format!("$defs.{name}"), definition, Layer::Entry)?;
        // 值位键集封闭（G2）：R2–R7 枚举式根 → `visit_value` 递归
        verify_value_positions(name, definition, &protocol)?;
    }
    // R1 · 模块 op 的值位（全文档单趟，与 `verify_class_key_positions` 相邻：两者都是全文档面）
    verify_module_value_positions(schema, &protocol)?;
    // 两个新键的落点（全文档单趟；排在逐条目循环之后 ⇒ 外层规则先命中，`degraded` 词表仍在最后）
    verify_class_key_positions(schema)?;
    // 降级词表：取值 MUST ∈ 四值词表，非字符串亦拒收——`true` 不携带任何原因信息，债表
    // 不可读。错误面沿用本函数既有形态（`$defs.<名>…` 的 pointer 文案，签名只有 schema）。
    verify_degraded_marks("$", schema)
}

/// `x-common.degraded` 的取值校验（**单趟递归**，全深度）。
///
/// 扫描面是 `$defs` 条目自身、条目第一层 `properties` 的值、`properties` 里的
/// `x-function.params[].schema` 以及更深的对象 / 数组。锚点是**对象自身的
/// `x-common.degraded`**，而非任意名为 `degraded` 的键——数据字段名合法可为 `degraded`，
/// 松锚点会把它计成债。pointer 指到标记本身（`$defs.<名>.properties.<字段>.x-common.degraded`，
/// 数组段 `[i]`，根节点段 `$`），文案与取值域逐字沿用。
fn verify_degraded_marks(pointer: &str, value: &Value) -> Result<(), ApiError> {
    match value {
        Value::Object(object) => {
            if let Some(mark) = object
                .get("x-common")
                .and_then(Value::as_object)
                .and_then(|common| common.get("degraded"))
            {
                if !mark
                    .as_str()
                    .is_some_and(|kind| DEGRADED_KINDS.contains(&kind))
                {
                    let shown = match mark.as_str() {
                        Some(kind) => format!("`{kind}`"),
                        None => format!("{} `{mark}`", kind_of(mark)),
                    };
                    return Err(ApiError::Contract(format!(
                        "`{pointer}.x-common.degraded` 的取值必须是降级词表内的字符串（实际为 {shown}）——词表封闭为 {}；非字符串与词表外值都让债表不可读（`true` 不携带任何原因信息），新增第五值 MUST 改「降级词表与真实债表」",
                        DEGRADED_KINDS.join(" / ")
                    )));
                }
            }
            for (key, inner) in object {
                verify_degraded_marks(&format!("{pointer}.{key}"), inner)?;
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                verify_degraded_marks(&format!("{pointer}[{index}]"), item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// 封闭词表形态三判（同落 ⑨、**闸数不变**）：① 条目顶层 `enum` 数组 → 退役；② 条目顶层
/// 裸 `const` → 只许在 union 分支内；③ 条目第一层 `properties` 的键命中四不可 raw 词 → 改名。
///
/// 判序 ①②③ 固定，且三条都排在既有五条 `$defs` 规则与 `x-class` 骨架规则**之后**（调用点见
/// [`verify_defs`]）——外层规则与骨架规则优先，MUST NOT 被新判据遮蔽。错误文案的第一行自足
/// （文件前缀由 [`locate`] 补；这里点名 JSON pointer 并给可执行出路）。
///
/// `enum` 数组退役的理由是「同一语义两种写法就是第二份真相」，且两条路此前各缺一半：`enum`
/// 数组没有逐值语义落点、`oneOf` + `const` 在 Rust 侧落 `Variant0` 兜底。收敛后语义与形状
/// 同处一处（`description` 在分支上、值在 `const` 上）。
///
/// 四词拒收的理由是**机械派生不成立**：`r#self` / `r#Self` / `r#super` / `r#crate` 是非法
/// raw identifier，而「加后缀改名」不可从契约机械派生（手写侧 `in_degree` / `abstract_note`
/// 就是人为加后缀）。故 fail-closed 并给出路「改名」，不在渲染期兜底。
fn verify_closed_vocabulary(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError> {
    if definition.contains_key("enum") {
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.enum` 是退役写法——封闭词表 MUST 写成 \
             `\"oneOf\": [{{\"const\": \"<值>\", \"description\": \"<语义>\"}}, …]`：每个取值一个\
             分支，`const` 承载线格式的值、`description` 承载该值的语义（Rust 出 unit variant + \
             `///`，TS 出字面量联合）；`enum` 数组没有逐值语义的落点，故整条退役"
        )));
    }
    if definition.contains_key("const") {
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.const` 不允许裸写——`const` 只允许出现在 `oneOf` / `anyOf` 的分支内，\
             且 MUST 是标量（字符串 / 数字 / 布尔）；单值类型直接写标量 `type`（如 \
             `\"type\": \"string\"`），封闭词表写给 `oneOf` 的多个 `const` 分支"
        )));
    }
    let Some(properties) = definition.get("properties").and_then(Value::as_object) else {
        return Ok(());
    };
    for field in properties.keys() {
        if !RAW_KEYWORD_DENIED.contains(&field.as_str()) {
            continue;
        }
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.properties.{field}` 的名字不可表达——`{field}` 无法作 raw identifier\
             （`r#{field}` 是非法 Rust），而「加后缀」不可从契约机械派生；出路是改名（例如 \
             `own`）：契约没有第二套命名的声明位，故改名即改线格式，改名后按需同步调用方"
        )));
    }
    Ok(())
}

/// 目标语言无法 raw 转义的关键字（见 [`verify_closed_vocabulary`] 的第三判）。
const RAW_KEYWORD_DENIED: [&str; 4] = ["self", "Self", "super", "crate"];

/// `x-class` 条目的两个行为面键的**形态**判点（单个对象 + 对象型 `x-function` + 禁项）。
///
/// | 键 | 外层 | 允许的内层 | 禁项 |
/// |---|---|---|---|
/// | `x-constructor` | **单个对象**（不是「名字 → 签名」表） | `x-function: { params?, … }` | `returns` MUST NOT 出现（返回面由语义固定为本类型）；`async` MUST NOT 为 `true`；`throw` MUST NOT 出现（构造没有错误通道） |
/// | `x-static` | 「名字 → `{ "x-function": { … } }`」对象 | `params` / `returns` / `throw` / `async` / `description`（自由形状） | 成员缺对象型 `x-function`（缺包裹即静默丢） |
///
/// `params` 可省（= 零参）；**外层另加键不判**（沿用「`x-function` 内层自由形状、不设未知键闸」
/// 的既有纪律）。名字合法性 / 保留名不在这里——那是 [`super::contract::verify`] 的名字族与
/// 预留名判据（名字错与形态错分属两个函数，文案互不吞并）。
fn verify_class_members(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError> {
    if let Some(constructor) = definition.get(X_CONSTRUCTOR) {
        let Some(constructor) = constructor.as_object() else {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_CONSTRUCTOR}` 的值必须是对象（实际为 {}）——构造入口是**单个** \
                 `{{ \"x-function\": {{ \"params\": [ … ] }} }}`（不是「名字 → 签名」表；名字固定 \
                 `new`，别名构造写给 `{X_STATIC}` 并返回本类型）",
                kind_of(constructor)
            )));
        };
        let Some(function) = constructor.get(X_FUNCTION).and_then(Value::as_object) else {
            let actual = match constructor.get(X_FUNCTION) {
                Some(value) => format!("{} `{value}`", kind_of(value)),
                None => "缺省".to_owned(),
            };
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_CONSTRUCTOR}` 缺对象型 `{X_FUNCTION}`（实际为 {actual}）——\
                 构造入口的入参表写在 `{{ \"x-function\": {{ \"params\": [ … ] }} }}` 内\
                 （`params` 可省 = 零参）；直接写 `params` 会被静默丢"
            )));
        };
        if function.contains_key("returns") {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_CONSTRUCTOR}.{X_FUNCTION}` 带 `returns`——构造器的返回面由语义\
                 固定为本类型（MUST NOT 声明 `returns`）；要别名构造（`open` / `from_path`）就写给 \
                 `{X_STATIC}` 并返回本类型"
            )));
        }
        if function.get("async").and_then(Value::as_bool) == Some(true) {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_CONSTRUCTOR}.{X_FUNCTION}` 带 `\"async\": true`——构造器是个值\
                 而非 future（两语言都没有异步构造，放行只能静默丢该标志）；去掉该键，\
                 异步初始化写给 `{X_STATIC}` 并返回本类型"
            )));
        }
        if function.contains_key("throw") {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_CONSTRUCTOR}.{X_FUNCTION}` 带 `throw`——构造没有错误通道\
                 （失败面只能就地处理或走 `{X_STATIC}` 的工厂）；去掉该键"
            )));
        }
    }
    let Some(statics) = definition.get(X_STATIC) else {
        return Ok(());
    };
    let Some(statics) = statics.as_object() else {
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.{X_STATIC}` 的值必须是对象（实际为 {}）——它是「名字 → \
             `{{ \"x-function\": {{ … }} }}`」的类型级静态方法表",
            kind_of(statics)
        )));
    };
    for (member, value) in statics {
        let Some(item) = value.as_object() else {
            return Err(ApiError::Contract(format!(
                "`$defs.{name}.{X_STATIC}.{member}` 的值必须是对象（实际为 {}）——每个静态成员 \
                 MUST 用 `{{ \"x-function\": {{ … }} }}` 包裹",
                kind_of(value)
            )));
        };
        if item.get(X_FUNCTION).is_some_and(Value::is_object) {
            continue;
        }
        let actual = match item.get(X_FUNCTION) {
            Some(value) => format!("{} `{value}`", kind_of(value)),
            None => "缺省".to_owned(),
        };
        return Err(ApiError::Contract(format!(
            "`$defs.{name}.{X_STATIC}.{member}` 缺对象型 `{X_FUNCTION}`（实际为 {actual}）——\
             每个静态成员的签名 MUST 用 `{{ \"x-function\": {{ … }} }}` 包裹（缺包裹即静默丢）"
        )));
    }
    Ok(())
}

/// 两个新键的**落点**单趟（全文档、含递归）：合法 pointer 集合恰为「`$defs.<T>` 且该条目
/// `x-class: true` 的顶层」。
///
/// 覆盖四种非法位：非类 `$defs` 条目（object / enum / 标量 / 纯 `$ref` alias）的顶层、条目内
/// 更深层、模块 `properties` 子树、`x-function` 内层——后者是 `x-function` 内层**自由形状**里
/// 唯一被禁的两个**协议词汇**（禁的是词，不是未知键闸）。顶层与 `properties.<k>` 两处仍由既有
/// 闸 ⑧ / ⑤ 先拒（本函数结构上排在它们之后）。
///
/// 排在逐条目循环之后、`degraded` 词表扫描之前：外层 `$defs` 规则先命中，降级词表仍最后。
fn verify_class_key_positions(schema: &Value) -> Result<(), ApiError> {
    scan_class_key_positions(schema, "$", false)
}

/// [`verify_class_key_positions`] 的递归体：`class_top` 只在该 `$defs.<T>` 条目顶层为真。
fn scan_class_key_positions(value: &Value, pointer: &str, class_top: bool) -> Result<(), ApiError> {
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                if !class_top && (key == X_CONSTRUCTOR || key == X_STATIC) {
                    return Err(ApiError::Contract(format!(
                        "`{pointer}.{key}` 的落点非法——只有 `x-class` 条目可声明构造入口与静态\
                         方法（`{X_CONSTRUCTOR}` / `{X_STATIC}` 只许出现在 `$defs.<T>` 且该条目 \
                         `x-class: true` 的顶层；`object` / `enum` / 标量 / 纯 `$ref` alias 都是\
                         纯数据或非类形态，实例由 `properties` + `required` 的字面量构造）。\
                         出路：把该键移到该类条目的顶层；若本意是给纯数据类型声明行为，先补 \
                         `\"type\": \"object\"` 与 `\"x-class\": true`（类与数据的分界 = 有没有方法）"
                    )));
                }
                if pointer == "$" && key == "$defs" {
                    if let Some(defs) = inner.as_object() {
                        for (name, definition) in defs {
                            let nested_pointer = format!("$defs.{name}");
                            // 类条目判据的严格布尔形态（字符串 `"true"` 不算——那种写法走
                            // 「未标 class」的既有警告面，不是错误面）
                            let class_top =
                                definition.get("x-class").and_then(Value::as_bool) == Some(true);
                            scan_class_key_positions(definition, &nested_pointer, class_top)?;
                        }
                        continue;
                    }
                }
                if pointer == "$" && key == "properties" {
                    if let Some(properties) = inner.as_object() {
                        for (name, property) in properties {
                            let class_top =
                                property.get("x-class").and_then(Value::as_bool) == Some(true);
                            scan_class_key_positions(
                                property,
                                &format!("properties.{name}"),
                                class_top,
                            )?;
                        }
                        continue;
                    }
                }
                scan_class_key_positions(inner, &format!("{pointer}.{key}"), false)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                scan_class_key_positions(item, &format!("{pointer}[{index}]"), false)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// 顶层 `$defs` 引用的形态判据（`#/$defs/<名>`）。
fn is_top_level_ref(reference: &str) -> bool {
    reference
        .strip_prefix(DEFS_FRAGMENT)
        .is_some_and(|name| !name.is_empty() && !name.contains('/'))
}

/// 外部契约文件引用（`<相对前缀><叶段>.schema.json#/$defs/<名>`）。
fn is_external_ref(reference: &str) -> bool {
    match reference.split_once(DEFS_FRAGMENT) {
        Some((file, name)) => {
            file.ends_with(SCHEMA_FILE_SUFFIX) && !name.is_empty() && !name.contains('/')
        }
        None => false,
    }
}

/// 递归检查 `$ref` 只出现在合法位置（嵌套 `$defs` 之外，`items` / `allOf` 内的
/// `$ref` 允许但 target 仍须顶层或外部；本函数不合并、不改名）。
fn collect_nested_refs(name: &str, value: &Map<String, Value>) -> Result<(), ApiError> {
    for (key, nested) in value {
        if key == "$ref" {
            continue;
        }
        walk_refs(name, nested)?;
    }
    Ok(())
}

/// 递归走值：任何 `$ref` 都必须是顶层或外部引用。
fn walk_refs(name: &str, value: &Value) -> Result<(), ApiError> {
    match value {
        Value::Object(map) => {
            for (key, nested) in map {
                if key == "$ref" {
                    let Some(reference) = nested.as_str() else {
                        return Err(ApiError::Contract(format!(
                            "`$defs.{name}` 内出现非字符串 `$ref`"
                        )));
                    };
                    if !is_top_level_ref(reference) && !is_external_ref(reference) {
                        return Err(ApiError::Contract(format!(
                            "`$defs.{name}` 内的 `$ref` 指向 `{reference}`——target MUST 是顶层 \
                             `$defs` 条目或外部契约文件"
                        )));
                    }
                    continue;
                }
                walk_refs(name, nested)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            for item in items {
                walk_refs(name, item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `x-function.mutates` 的落点与值位闸（接收者变异标记）。
///
/// `mutates` 只对**有接收者**的 class 实例方法有意义：`true` 生成 `&mut self`，缺省 /
/// `false` 生成 `&self`。模块 op / `x-static` / `x-constructor` / 非 class `$defs` 的函数
/// 指针字段都没有接收器，出现即 `ApiError`（放行会被渲染器静默忽略，等于第二套语义）。
/// 值 MUST 是 boolean；本函数只做**已知键的值位校验**，不引入 `x-function` 内层未知键闸。
fn verify_mutates(file: &str, schema: &Value) -> Result<(), ApiError> {
    let properties = schema.get("properties").and_then(Value::as_object);
    for (name, property) in properties.into_iter().flatten() {
        if property.get(contract::X_FUNCTION).is_some() {
            if property
                .get(contract::X_FUNCTION)
                .and_then(|function| function.get("mutates"))
                .is_some()
            {
                return Err(mutates_location_error(
                    file,
                    &format!("properties.{name}.{}", contract::X_FUNCTION),
                    "模块 op（没有接收器）",
                ));
            }
            continue;
        }
        if contract::is_class_definition(property) {
            verify_class_mutates(file, property, &format!("properties.{name}"))?;
        }
    }
    let defs = schema.get("$defs").and_then(Value::as_object);
    for (name, definition) in defs.into_iter().flatten() {
        if contract::is_class_definition(definition) {
            verify_class_mutates(file, definition, &format!("$defs.{name}"))?;
            continue;
        }
        // 非 class `$defs` 条目的函数指针字段：没有接收器。
        let Some(fields) = definition.get("properties").and_then(Value::as_object) else {
            continue;
        };
        for (field, property) in fields {
            if property
                .get(contract::X_FUNCTION)
                .and_then(|function| function.get("mutates"))
                .is_some()
            {
                return Err(mutates_location_error(
                    file,
                    &format!("$defs.{name}.properties.{field}.{}", contract::X_FUNCTION),
                    "非 class 条目的函数指针字段（没有接收器）",
                ));
            }
        }
    }
    Ok(())
}

/// 单个 class 条目的 `mutates` 校验：`properties` 的实例方法允许（值 MUST boolean）；
/// `x-constructor` / `x-static` 没有接收器，出现即错。
fn verify_class_mutates(file: &str, definition: &Value, pointer: &str) -> Result<(), ApiError> {
    if let Some(fields) = definition.get("properties").and_then(Value::as_object) {
        for (member, property) in fields {
            let Some(mutates) = property
                .get(contract::X_FUNCTION)
                .and_then(|function| function.get("mutates"))
            else {
                continue;
            };
            if !mutates.is_boolean() {
                return Err(mutates_value_error(
                    file,
                    &format!(
                        "{pointer}.properties.{member}.{}.mutates",
                        contract::X_FUNCTION
                    ),
                    mutates,
                ));
            }
        }
    }
    if definition
        .get(contract::X_CONSTRUCTOR)
        .and_then(|constructor| constructor.get(contract::X_FUNCTION))
        .and_then(|function| function.get("mutates"))
        .is_some()
    {
        return Err(mutates_location_error(
            file,
            &format!(
                "{pointer}.{}.{}",
                contract::X_CONSTRUCTOR,
                contract::X_FUNCTION
            ),
            "`x-constructor`（构造入口没有接收器）",
        ));
    }
    if let Some(statics) = definition
        .get(contract::X_STATIC)
        .and_then(Value::as_object)
    {
        for (member, value) in statics {
            if value
                .get(contract::X_FUNCTION)
                .and_then(|function| function.get("mutates"))
                .is_some()
            {
                return Err(mutates_location_error(
                    file,
                    &format!(
                        "{pointer}.{}.{member}.{}",
                        contract::X_STATIC,
                        contract::X_FUNCTION
                    ),
                    "`x-static`（静态方法没有接收器）",
                ));
            }
        }
    }
    Ok(())
}

/// `mutates` 放错位置的错误面：点名 JSON pointer、落点类别与两条出路。
fn mutates_location_error(file: &str, pointer: &str, location: &str) -> ApiError {
    ApiError::Contract(format!(
        "{file}: `{pointer}.mutates` 出现在{location}——`mutates` 只允许 class 实例方法\
         （`properties.<k>.x-function`）：`true` 生成 `&mut self`，缺省 / `false` 生成 \
         `&self`；没有接收器的位置放它会被渲染器静默忽略。删掉该键，或把操作写进 class 的 \
         `properties`"
    ))
}

/// `mutates` 值位错误面：只接受 boolean。
fn mutates_value_error(file: &str, pointer: &str, value: &Value) -> ApiError {
    ApiError::Contract(format!(
        "{file}: `{pointer}` 必须是布尔（实际为 {}）——`mutates` 只接受 true / false；缺省 / \
         false 等价于 `&self`，true 生成 `&mut self`",
        kind_of(value)
    ))
}
