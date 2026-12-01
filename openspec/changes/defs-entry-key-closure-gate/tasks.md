# 任务: defs-entry-key-closure-gate

> 顺序即依赖：前一组解锁后一组。落地口径见 `design.md`（C1–C8、数据模型的四张集 / 遍历器形状 / 首命中判序 / 错误面族、决策 `D-a`…`D-l`）与 `specs/desktop-archi-api/spec.md`（ADDED ×1 + MODIFIED ×6）、`specs/desktop-archi-api-check/spec.md`（ADDED ×1 + Module Contract 增量 ×1）。
> 纪律：拓扑（`graph/model/*.toml`）与接口面（13 份 `.schema.json`）**零 delta**，任何任务都 MUST NOT 顺手改它们；生成物（`INDEX.toml` / `.i.*` / `src/types/generated/**`）MUST NOT 手改；`cargo fmt` / `cargo clippy` / `pnpm api:export` / `pnpm api:check` / `bindings:export` 等机械步骤由桌面端执行，agent 内不重复执行。
> 测试面（既有语料按新判据改判、新增正反例与闭环用例）**归测试相位**：影响登记见 `design.md` 的「测试文件」表（`schema_test` / `check_test` / `mod_test` 三处会变红，`contract_test` / `dto_test` / `emit/*_test` 为零改判核对项）。本清单只列实现任务，MUST NOT 以「先放宽判据」换取既有语料临时变绿。

## 阶段 1 · 注记切片与两个谓词（解锁全部消费面）

- [x] `crates/core/archi/src/api/contract.rs`：新增 `pub(crate) const ANNOTATION_KEYS: [&str; 5] = ["description", "$comment", "title", "examples", "x-common"];`——**全仓唯一定义**（两张允许集的注记子集与 `$ref` 兄弟键判据 MUST 读它，MUST NOT 在别处抄字面量）；顶部 doc 补一句「注记集切片 + 两个谓词是接口面分类的唯一真值来源」。
- [x] `.../api/contract.rs`：新增 `pub(crate) fn is_annotation_key(key: &str) -> bool`——`ANNOTATION_KEYS.contains(&key)`，是切片的**唯一读者**。
- [x] `.../api/contract.rs`：新增 `pub(crate) fn is_reexport_entry(definition: &Value) -> bool`——`as_object()` 后「含 `$ref` ∧ 其余键全为注记键」；非对象 ⇒ `false`；**值类型不参与判定**（`{"$ref": null}` 仍判 `true`，名字合法性归写闸）。doc 写明：含 `$ref` ∧ 其余键 ⊆ 注记集；六消费面共用，MUST NOT 另写一份别名判据。
- [x] `.../api/contract.rs`：`Contract::from_schema` 的 `types` / `reexports` 二分改读 `is_reexport_entry`（`reexports` 的第二道门槛 `reexport_target` 反查**逐字不变**——本地 `$ref` 因此仍既不进 `types` 也不进 `reexports`）；`Contract` 的两字段注释改准（`types` = 本模块自有定义 / 非透传条目；`reexports` = 透传条目且目标可反查）。
- [x] `.../api/contract.rs`：`verify` 的四类闸（七族名字 / 落点封闭四处 / `required ⊆ properties` / 三条预留名）与 `duplicate_keys` **逐字不变**（本阶段只动分类面，不动校验面）。

## 阶段 2 · 五个消费面改读谓词（`is_pure_ref_alias` 退场）

- [x] `.../api/check.rs`：删除 `pub(crate) fn is_pure_ref_alias`（判据体 `contains_key("$ref") && len() == 1` 一并退役）；`declared_types` 的过滤条件改为 `!contract::is_reexport_entry(definition)`；`declared_types` / `is_pure_ref_alias` 相关 doc 里的「纯 `$ref` alias」措辞改准为「透传条目」。
- [x] `.../api/check.rs`：`missing_contracts` 的其余面（构造器双向排除、签名归一致性、`line = 0` 口径）、两支求值序（none 2 步 / declared 4 步）、`category_of`、`severity()`、`ArchiApiFindingKind::ALL` **逐字不变**——零新判据、零新档位。
- [x] `.../api/emit/mod.rs`：`reexport_defs` 的过滤由 `object.get("$ref")?.as_str()?` 改为先 `contract::is_reexport_entry(definition)` 再取 `$ref` 原文（返回形 `Vec<(String, String)>` 不变）；`local_defs` 的过滤由 `!object.contains_key("$ref")` 改为 `!contract::is_reexport_entry(definition)`（非对象条目仍按本地定义放行的口径不变）；两函数 doc 补一句「分类与 `Contract` / `dto` / `def_shape` 同源」。
- [x] `.../api/mod.rs`：`def_shape` 的 `$ref` 支由 `object.contains_key("$ref")` 改为 `contract::is_reexport_entry(definition)`（`reexport` 类目语义与判序 `$ref → x-class → union → 标量 → object` 逐字不变）；doc 的「纯 `$ref` → `reexport`」措辞改准。
- [x] `.../dto.rs`：`interface_asset` 内 `crate::api::check::is_pure_ref_alias` 换成 `crate::api::contract::is_reexport_entry`；`ArchiInterfaceAsset` 的 `types` / `reexports` 字段注释措辞改准（零字段 / 零语义 / 零 specta 出线变化）。
- [x] 自查（零行为漂移）：阶段 2 结束时 `validate_schema` 与两渲染器的行为**逐字节不变**（本地别名仍过写闸、仍归 `reexports` 面外）——本阶段只换判据持有处；若发现任何产物差异，先查 `reexport_target` 的第二道门槛是否被改动。

## 阶段 3 · G3 改写 + B1（`$ref` 条目：兄弟键封闭与本地别名判死）

- [x] `.../api/schema.rs`：`verify_defs` 的 `$ref` 分支改写——`$ref` 必须是字符串（既有文案逐字保留）后，**先判本地别名**：`is_top_level_ref(reference)` 命中（`#/$defs/<名>`）即 `ApiError`，文案点名 `$defs.<T>.$ref` 与原文、写明「本地别名无落点（两渲染器对含 `$ref` 的条目早返回、透传段又解不出目标：声明合法、产物零字节）」，出路「同文件复用直接在各处写 `$ref`；跨元素透传写 `<相对前缀><叶段>.schema.json#/$defs/<名>`」。
- [x] `.../api/schema.rs`：同一分支的 target 判据保留（非顶层 / 非外部形态仍报「target MUST 是顶层 `$defs` 条目或外部契约文件」——`#/properties/x` / `#/items` / `#/allOf/0` 的既有文案与 `顶层` 字样 MUST 保留）。
- [x] `.../api/schema.rs`：删除六项黑名单 `["type", "properties", "enum", "const", "items", "oneOf"]` 字面量，改为「兄弟键 MUST ⊆ 注记集」的逐键判定（经 `contract::is_annotation_key`）；命中即 `ApiError`，文案**保留「结构关键字」字样**、点名该键 + 并列注记集五项 + 「携带即沦为重复定义 / 生成物两侧零字节」+ 出路（删掉该键，或去掉 `$ref` 写成完整本地定义）。判序：本地判死 → target 合法性 → 兄弟键（与既有顺序同构）。
- [x] `.../api/schema.rs`：`verify_defs` 头注释的 ②（`$ref` 形态与兄弟键）改写为 G3 + B1 的表述；`collect_nested_refs` / `walk_refs` **逐字不变**（值位 `$ref` 目标仍由它们判）。

## 阶段 4 · E + G1 + G4（条目层键集、`type` 值域、union 并存）

- [x] `.../api/schema.rs`：新增常量——`ENTRY_STRUCTURAL_KEYS: [&str; 14]`（`$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static`）、`ENTRY_TYPE_VALUES: [&str; 5]`、`VALUE_ONLY_KEYS: [&str; 2]`（`items` / `additionalProperties`）、`COMPOSITION_KEYS` / `CONSTRAINT_KEYS`（**只喂文案**的族别表，逐字取 spec 的两族清单）。每个常量上方一行注释写清「结构键 ∪ 注记切片 = spec 的 19 键表」与「族别常量 MUST NOT 参与判定」。
- [x] `.../api/schema.rs`：新增私有 `is_allowed_entry_key(key: &str) -> bool`（`ENTRY_STRUCTURAL_KEYS.contains(&key) || contract::is_annotation_key(key)`）与 `key_family(key: &str) -> Option<&'static str>`（构图族 / 约束族 / `None`）与 `entry_allowlist() -> String`（结构键 + 注记五项的展示串，供文案）。
- [x] `.../api/schema.rs`：新增私有 `verify_entry_type(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError>`（E）——`type` 缺省合法；字符串形态必须 ∈ `ENTRY_TYPE_VALUES`，其余形态（`array` / `null` / 数组）全拒；文案点名 `$defs.<T>.type`、给实际值、列五值值域、指出「数组与 map 无具名落点、nullable 只属值位」，出路「容器写进字段值 / 参数位；可空写进值位」。
- [x] `.../api/schema.rs`：新增私有 `verify_entry_key_set(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError>`（G1）——逐键判：命中 `VALUE_ONLY_KEYS` ⇒ **专属文案**「条目层没有落点」（`$defs` 条目是具名类型，`array` / map 形态只出现在值位；出路「把容器写进字段 `properties.<f>` 的值或参数位」）；否则 `is_allowed_entry_key` 为假 ⇒ 族别文案（构图族 / 约束族各一族，未归类落通用族），文案点名 `$defs.<T>.<key>` + 条目层允许集全量 + 出路。
- [x] `.../api/schema.rs`：新增私有 `verify_union_exclusivity(pointer: &str, object: &Map<String, Value>) -> Result<(), ApiError>`（G4，**两层共用**）——同带 `oneOf` 与 `anyOf` 即 `ApiError`，文案点名并存两键 + 「条目层优先 `oneOf`、值位优先 `anyOf`（同一份 schema 在两处含义不同）+ 落后的那一支整段丢」+ 出路「只留一个」。
- [x] `.../api/schema.rs`：新增私有 `verify_entry_keys(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError>` 按 **E → G1 → G4** 顺序调上面三个（顺序即错误面，MUST NOT 调换：`array` 一旦被判死，`items` 的错位文案就不是首要问题）。
- [x] `.../api/schema.rs`：`verify_defs` 的逐条目循环在 `verify_closed_vocabulary` **之后**调 `verify_entry_keys(name, definition)?`——既有五条 `$defs` 规则、`x-class` 骨架分支、封闭词表三判必须先命中（MUST NOT 遮蔽）。
- [x] `.../api/schema.rs`：`validate_schema` 九闸 doc 块的 ⑨ 与 `verify_defs` 头注释同批补 E / G1 / G4 一句；**保留** `骨架判据` / `两键形态` / `落点` 三个 needle（`schema_test::schema闸九别名与doc随动` 据此断言），闸条数仍九道。

## 阶段 5 · G2（值位：枚举式根 + 四个下行口 + 值位 `type` 值域）

- [x] `.../api/schema.rs`：新增常量 `VALUE_STRUCTURAL_KEYS: [&str; 14]`、`VALUE_TYPE_VALUES: [&str; 7]`（五标量 + `array` + `null`）与私有 `is_allowed_value_key(key: &str, protocol: &[String]) -> bool`（结构键 ∪ 注记切片 ∪ 映射规则键）、`value_allowlist(protocol: &[String]) -> String`（文案用，含映射规则键现名）。
- [x] `.../api/schema.rs`：新增私有 `protocol_value_keys() -> Vec<String>`——`super::meta()` 的 `common` 规则名逐个经 `super::protocol_key` 归一（现网恰 `["outcome"]`）；MUST NOT 手抄规则名、MUST NOT 为此改 `validate_schema` 签名（`meta()` 是 `include_str!` 纯函数，零读盘）。`verify_defs` 每趟调一次并往下传。
- [x] `.../api/schema.rs`：新增私有 `visit_function_value_roots(pointer: &str, function: &Map<String, Value>, protocol: &[String]) -> Result<(), ApiError>`——只读 `params`（数组时逐项取 `schema`）与 `returns`，pointer 段形如 `{pointer}.params[{i}].schema` / `{pointer}.returns`；`name` / `async` / `owner` / `description` **零判定**（`x-function` 内层自由形状，裁决 C）。
- [x] `.../api/schema.rs`：新增私有 `verify_value_positions(name: &str, definition: &Map<String, Value>, protocol: &[String]) -> Result<(), ApiError>`（R2–R5 枚举式根）——R2 `properties.<f>`：带 `x-function` ⇒ 走 `visit_function_value_roots`（方法 / 函数指针字段），否则该值本身交 `visit_value`；R3 `x-constructor.x-function` 的 params；R4 `x-static.<名>.x-function` 的 params / returns；R5 条目层 `oneOf` / `anyOf` 每个分支交 `visit_value`。**MUST NOT 纯递归**（`examples` / `default` 不是 schema、`x-function` 内层不是 schema）。
- [x] `.../api/schema.rs`：新增私有 `verify_module_value_positions(schema: &Value, protocol: &[String]) -> Result<(), ApiError>`（R1）——遍历顶层 `properties` 里带 `x-function` 的项，pointer 段形如 `properties.<op>.x-function…`。
- [x] `.../api/schema.rs`：新增私有 `verify_value_type(pointer: &str, object: &Map<String, Value>) -> Result<(), ApiError>`——字符串形态 ∈ `VALUE_TYPE_VALUES`；数组形态要求「每项都是字符串 ∧ 每项 ∈ 值域 ∧ 非 `null` 项恰一个」（`["null"]` 指向 `"type": "null"`，`["string","integer"]` 指出「多类型联合会被静默丢，拆成两处」）；其它形态全拒。
- [x] `.../api/schema.rs`：新增私有 `visit_value(pointer: &str, schema: &Value, protocol: &[String]) -> Result<(), ApiError>`，内部顺序固定：① `verify_value_type`（值位 `type` 值域）→ ② 键集判定（逐键：`enum` 命中 ⇒ **专属文案**「退役写法，值位闭集 MUST 写 `oneOf` + `const` 分支」；否则 `is_allowed_value_key` 为假 ⇒ 族别 / 未归类文案，含值位允许集与映射规则键）→ ③ `$ref` 兄弟键 ⊆ 注记集（与阶段 3 同一措辞族，pointer 为值位）→ ④ `verify_union_exclusivity`（G4 值位面）→ ⑤ 四个下行口 `properties.<f>` / `items`（对象时）/ `additionalProperties`（对象时）/ `oneOf`·`anyOf[i]`。
- [x] `.../api/schema.rs`：`verify_defs` 逐条目循环在 `verify_entry_keys` 之后调 `verify_value_positions(...)?`（G2 紧随 G1）；循环之后、`verify_class_key_positions` **之前**调 `verify_module_value_positions(&value, &protocol)?`（R1）——降级词表仍留在最后。
- [x] `.../api/schema.rs`：`validate_schema` 九闸 doc 的 ⑨ 与 `verify_defs` 头注释补 G2 一句（值位根枚举 + 四个下行口 + 值位 `enum` 退役 + 映射规则键派生）；保留三个 needle；闸条数仍九道。
- [x] 自查（零回归硬闸）：把在盘 13 份 `.dev-team/architecture/models/**/*.schema.json` 与 `archi/tests/corpus/**` 的那份 schema 逐份过 `validate_schema` ⇒ 全 `Ok`（读数见 `design.md`「存量实测」）；任何一份变红即说明判据写宽或写窄，MUST 先修判据、MUST NOT 改 schema。

## 阶段 6 · 契约资产 / 零改动面 / 版本与生成物

- [x] `.dev-team/architecture/models/Backend/Core/Archi.md`：核对「不变量 · 契约面」的键集封闭条目**只增一条**、零导出名、零判据长表（条目已在工作树，**本任务只核对**）；若阶段 4 / 5 裁剪了任一条子闸，同批回退对应句子（MUST NOT 先写「已封闭」再留例外）。
- [x] 零改动面自查：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（仍两 op / 零 `$defs`）、`graph/model/*.toml`、`api/common.json`、`crates/infra/agent/src/archi-knowledge.md`、`.../drift/report.rs`、`.../api/extract/**`、`.../api/paths.rs`、`.../api/emit/{rust,ts}.rs` 的渲染逻辑——逐项 `git diff` 应为空（`emit/{rust,ts}.rs` 只允许注释行变化）。
- [x] `packages/desktop/package.json`：`version` 0.7.36 → `0.7.37`；`src-tauri/tauri.conf.json` 与 `src-tauri/Cargo.toml` **零改动**（crate 版本行动了会让全部生成物头注释 diff）。
- [x] 生成物零 diff 核对（`api:export` / `bindings:export` 由桌面端执行后核对）：`git status --porcelain` 只应出现本变更预期文件；`INDEX.toml` 与全部 `.i.*` 逐字节不变（含头注释）；`src/types/generated/**` 零 diff。任何非预期 diff 先查 `meta.tool_version` / `common.json` 摘要是否被动过。
- [x] `archi_drift` 自查：`status = clean`、`passed = true`、`errors` / `warnings` 空、`apiFindings` 仍 35 条全 `docMissing`、`modelHash` 与落笔前一致（拓扑零 delta）。
- [x] `archi_api check` 自查：`mismatched` / `orphaned` / `missing` 三列仍空（`artifacts.enabled` 为真），`ArchiApiFindingKind::ALL` 长度 10、`severity()` 三档、`category` 七值、`REPORT_VERSION = 3` 逐字不变。
- [x] 逐条对照 `design.md`「验收标准回应」表：AC1–AC10 各自落点可指认（哪条判据 / 哪个常量 / 哪处 doc）；`design.md` 的待决问题 Q1–Q4 逐条确认「本变更不治」而非「漏治」。
