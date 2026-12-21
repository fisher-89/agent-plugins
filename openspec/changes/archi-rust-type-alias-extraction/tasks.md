# 任务: archi-rust-type-alias-extraction

> 依据 `design.md`（C1–C10 / DD1–DD16 / Q1–Q9）与 `proposal.md` 的验收标准（AC-1…AC-10）。**次序即依赖**：前置核对 → 批 1（A + B，互相独立可先落）→ 批 2（D2）→ 批 3（T，大）→ 契约 / 规格 / 版本与收口。
> **契约资产**：design 相位已落盘 `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（`ApiType` 删 `Outcome` / `ApiSymbol` 加 `throw` 并进 `required` / `ApiSymbolKind` · `SymbolFace` · `CommonRule` description 同文 / `ApiSymbol.returns` description 改口径），并经 `archi_contract(action = "generate")` 重生成 `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（written 恰 1 份）；模型声明 `.dev-team/architecture/graph/model/*.toml` 逐字不动（零 `archi_element` / `archi_relation`）；`Archi.md` 零改动。**本清单只含生产改动与生成 / 契约动作**；测试（既有断言的随动改写、语料金样重录、新增用例编写与测试执行）由独立测试相位承接，本清单不列测试任务。
> **红期（DD14 / Q1）**：批 3 起 `common.json` 置空 ⇒ 8 份含 `outcome` 的 schema 写闸红 ⇒ `load_contracts` 停摆、`archi check` 门禁 error，直到迁移批。本批 **MUST NOT** 以「`api:check` / `api:export` 零 diff」为验收，**MUST NOT** 手改生成物、**MUST NOT** 迁数据、**MUST NOT** 加 `config.json` `ignore`；25 份 `.i.rs` 头注释摘要 stale 保持到迁移批（DD14 方案 ①）。

## 0 · 前置核对（零落笔）

- [x] `archi_detail Backend.Core.Archi` 读四条：`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`api = declared`（`Archi.schema.json` 在盘非空：`properties` 45 键 / `$defs` 157 项）
- [x] 记录 `archi_check` 起点（与 design 对齐）：`status = warnings` / `passed = true` / `errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列空；聚合 warn `undeclaredDependency 28` / `apiEntryMissing 30` / `docMissing 23` / `schemaMissing 21`；`modelWarnings.apiWithoutPath 6`；`apiUndeclared` 0 条
- [x] 记录版本基线：`packages/desktop/package.json` `version = "0.8.4"`；`src-tauri/tauri.conf.json` `"version": "../package.json"`；`src-tauri/Cargo.toml` `version = "0.1.0"`（不随动）
- [x] 记录 `git status --porcelain` 起点（design 相位产物 = `openspec/changes/archi-rust-type-alias-extraction/` + `Archi.schema.json` + `crates/core/archi/src/lib.i.rs`）
- [x] 存量确认：25 份 `.i.rs` 头注释含 `common.json@sha256:` 摘要（DD14 方案 ① 下 stale 保持到迁移批）；`api/check.rs` 判据面零改动

## 1 · 批 1 · A · Rust `pub type` 抽取（C1 · api/extract/rust.rs）

- [x] `walk_items` 增 `syn::Item::Type(item_type)` 臂：`push_type(&item_type.vis, &item_type.ident, item_type.span(), ApiSymbolKind::Type, SymbolFace::Type, reachable, in_test, file, &mut collected.symbols)`；`Some(index)` 时 `mark_declared_pub(collected, index, module, &item_type.vis, in_test)`；随后 `symbols.get_mut(index)` 写 `returns = convert_type(&item_type.ty)`（R1）
- [x] `push_type` 第 4 位后插形参 `face: SymbolFace`（8 → 9 形参）；体内 `face: match kind { … }` 映射删除、`face` 直接落 `ApiSymbol`
- [x] `push_type` 四个调用点各传：Struct → `SymbolFace::Both`、Trait → `SymbolFace::Type`、Enum → `SymbolFace::Both`、Type → `SymbolFace::Type`
- [x] 文档：`api/extract/rust.rs` 模块头抽取面段补 `pub type → 类型（face = Type）`
- [x] 源码自证复核（不新增断言）：`file: file.to_owned(),` 恰 2 处；`fn walk_items(` / `fn function_symbol(` 各恰 1；`push_type` / `walk_items` / `function_symbol` / `walk_modules` 零 `pub fn` 升格；`Visibility::*` 恰 23（新臂不写 `Visibility::` 字面量）；6 退役词（含注释）零命中；`syn::parse_file` 恰 4；零 `regex` / `Regex`

## 2 · 批 1 · A · `quote_like` BareFn（C1）

- [x] `quote_like` 增 `syn::Type::BareFn(bare)` 臂：inputs 逐个 `quote_like(&arg.ty)` 以 `, ` 连接；output `syn::ReturnType::Default` → 空串、`Type` → `format!(" -> {}", quote_like(ty))`；拼 `fn({inputs}){output}`
- [x] `convert_type` 不动：`Type::BareFn` 仍落 `_ => ApiType::Unknown(quote_like(ty))`
- [x] `quote_like` doc 增 BareFn 一句

## 3 · 批 1 · A · 源码 doc 同文（C1 / C2 · DD16）

- [x] `api/extract/mod.rs` 的 `ApiSymbolKind::Type` doc → `类型（`struct` / `interface` / `class` / `type`）`（逐字文本见 design DD16 附 ①）
- [x] `api/extract/mod.rs` 的 `SymbolFace` doc 末行 `struct / enum Both、trait Type` → `struct / enum Both、trait / type 别名 Type`（反引号照现文保留；其余行逐字不动；join 后与 `Archi.schema.json` 的 `$defs.SymbolFace.description` 逐字相等，见 DD16 附 ②）

## 4 · 批 1 · B · bootstrap 草稿伴生名过滤（C3 · api/mod.rs）

- [x] `schema_draft` 函数体内（两个 loop 之前）现算 `companions: BTreeSet<String>`：`symbols.iter().filter(|s| s.owner.is_none() && s.kind == ApiSymbolKind::Function && !contract::is_constructor(&s.name)).map(|s| naming::function_alias(&s.name)).collect()`
- [x] 非 Function 的第二个 loop 加 `.filter(|symbol| !companions.contains(&symbol.name))`（丢类型保 op；静默丢弃）
- [x] 确认不按 `.i.rs` / `Protocol` 后缀猜、不滤 `<C>Protocol` / `<C>Constructor`；`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处且签名不变

## 5 · 批 2 · D2 · 草稿类型条目按 RHS 投影（C3 · api/mod.rs）

- [x] 新增私有 `fn entry_type(ty: &ApiType) -> String`：`Str | OwnedString` → `{"type": "string"}`；`Int` → `{"type": "integer"}`；`Float` → `{"type": "number"}`；`Bool` → `{"type": "boolean"}`；`List(inner)` → `{"type":"array","items": json_type(inner)}`；`Map(inner)` → `{"type":"object","additionalProperties": json_type(inner)}`；`Optional(inner)` → `entry_type(inner)`（折平）；`Named(name)` → `{"x-common":{"note":"待剪枝：类型别名 → <name>"}}`；`Unknown(raw)` → `json_type(ty)`
- [x] 非 Function 循环的 `$defs` 条目按识别条件分派：`symbol.kind == ApiSymbolKind::Type && symbol.face == SymbolFace::Type && !matches!(&symbol.returns, ApiType::Unknown(raw) if raw.is_empty() || raw == "()")` ⇒ 用 `entry_type(&symbol.returns)` 产条目；否则原模板 `{"type": "object", "description": ""}`
- [x] `properties` 同名 `$ref` 镜像不动；`schema_draft` doc 补「类型条目走条目层小投影」一句
- [x] 确认 `extract::extract_element(` 调用点恰 2 处不动；TS interface / type alias（`returns = Unknown("")`）不入投影

## 6 · 批 3 · T · 取数器模型（C2 · api/extract/mod.rs / api/extract/ts.rs）

- [x] `ApiType` 删 `Outcome(Box<ApiType>)` 变体（11 → 10）；`render` 删 `ApiType::Outcome(inner) => format!("result<{}>", …)` 臂；`schema_type` 删 `if let Some(outcome) = schema.get("outcome") { … }` 分支 + doc 判序句去 outcome
- [x] `ApiSymbol` 增 `pub throw: Option<ApiType>`（`returns` 之后，doc 取 DD16 附 ⑤）；`returns` doc 改口径（DD16 附 ④）
- [x] `normalize_signature` 与 `signature_of` 读 `throw` → `fn(params) -> result<T, E>`（`T = render(returns)`、`E = render(throw)`；无 `throw` 原形）
- [x] `api/extract/ts.rs` `convert_type`：`"Promise" => ApiType::Outcome(Box::new(generic_argument(reference, 0)))` → `"Promise" => generic_argument(reference, 0)`（`Promise<T>` → 内层 `T`）
- [x] 补产品 `ApiSymbol { … }` 字面量的 `throw` 字段（编译器指路）：`rust.rs` 2 处（Step 7 计算值）+ `ts.rs` 3 处（写 `None`）

## 7 · 批 3 · T · Rust 抽取面返回位拆分与 `Result` 分支删除（C1 · api/extract/rust.rs）

- [x] `convert_type` 删 `"Result" => ApiType::Outcome(Box::new(first_argument(segment)))` 分支（自然落 `_ => ApiType::Named(name)`）；doc 去 Result 一行
- [x] `function_symbol_with` 的 `sig.output` 处：外层路径末段 `Result` ∧ 类型实参 ≥2 → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；单参 `Result<T>` 不拆（整型落 `Named("Result")`、`throw = None`，DD8 / Q2）；其余 `throw = None`；`ReturnType::Default` → `returns = Unknown("()")`、`throw = None`
- [x] `push_type` / `function_symbol_with` 的 `ApiSymbol` 字面量 `throw` 字段到位

## 8 · 批 3 · T · 写闸（C4 · api/schema.rs）

- [x] `visit_function_value_roots` 加第三根：`if let Some(throw) = function.get("throw") { visit_value(&format!("{pointer}.throw"), throw, protocol)?; }`；doc 改「只读 `params[].schema` 与 `returns` / `throw`」
- [x] `verify_class_members` 的 `x-constructor.x-function` 加 `throw` 禁项（与 `returns` / `async: true` 同款文案：「构造没有错误通道」）
- [x] doc：「值位根」表述补 `.throw`；`protocol_value_keys` / `value_allowlist` doc 改（规则表置空后零键，`outcome` 不再合法）
- [x] 零改动确认：`validate_schema` 签名 / 闸数九道 / `visit_value` 四处下行口 / `verify_entry_*` / 适用性表 / `verify_degraded_marks` / `verify_class_key_positions`

## 9 · 批 3 · T · `common.json` 置空与草稿 throw（C7 / C3 · api/common.json / api/mod.rs）

- [x] `api/common.json` 内容置 `{}`（文件保留；`parse_common` / `meta.common` / `common_digest` 机制不动）
- [x] `api/mod.rs` `json_type` 删 `ApiType::Outcome` 臂；`draft_function` 见 `symbol.throw` 追加 `,\n        "throw": <json_type(throw)>`（与 `"async": true` 同款）
- [x] `api/mod.rs` doc：`CommonRule` 全文（DD16 附 ③）、`protocol_key`（`Outcome` 例改泛指）、`COMMON_JSON`（映射规则资产描述改口）

## 10 · 批 3 · T · 渲染两槽模板（C5 / C6 · api/emit/rust.rs / api/emit/ts.rs）

- [x] `emit/rust.rs` `op_function_type`：`op.signature.get("throw")` 有值 → `Result<T, E>`（`T` 缺省 `()`、`E` 经 `value_type(schema, Position::Return, common)`）；无 → 原形
- [x] `emit/rust.rs` `method_signature`：`throw` 存在时不出 `returns == "()"` 早退分支 → `({params}) -> Result<(), E>`；`function_pointer` 经其自动获得
- [x] `emit/rust.rs` doc：`common_type`（空表恒 `None`、两槽原生硬编码）、`value_type` / `eq_able` 去 `Outcome` 指称
- [x] `emit/ts.rs` `return_text` 读 `throw` → `{ ok: T } | { err: E }`（`T` 缺省 `void`；`async` 外层 `Promise<…>` 既有规则保持）；`function_type` 经 `return_text` 出线（`common_type(function, …)` 空转保留）
- [x] `emit/ts.rs` doc：`common_type`（空表恒 `None`）

## 11 · 契约 / 规格 / 版本与收口（C8 / C10 · AC-8 / AC-9 / AC-10）

- [x] `packages/desktop/package.json` `version`: `"0.8.4"` → `"0.8.5"`（唯一改动键）；确认 `tauri.conf.json` 仍 `"../package.json"`、`src-tauri/Cargo.toml` `version = "0.1.0"` 逐字不变
- [x] 契约资产复核：`Archi.schema.json` 的 `ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule` 与 design 一致（design 相位已落盘）；`Archi.md` 零改动；`.dev-team/architecture/graph/model/*.toml` 逐字不动
- [x] `lib.i.rs`：design 相位已重生成；实现批**不再**跑 `archi_contract(generate)`（红期：`common.json` 置空后 `load_contracts` 停摆；25 份 `.i.rs` 摘要 stale 到迁移批，DD14 方案 ①）
- [x] 确认零改动面：`api/check.rs` / `api/naming.rs` / `api/contract.rs` / `dto.rs` / `views/architecture/**` / `Backend.Infra.ArchiRuntime` / `Backend.Core.Foundation` / `Backend.Core.Orchestration`（根）/ `bindings.ts` / `bindings.zod.ts`
- [x] AC-10 读数实测落 `openspec/changes/archi-rust-type-alias-extraction/reports/`：3 条 `apiUndeclared`（`Port` 一名三词 `BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`；`State` 的 `NodeKey`；`AgentRuntime` 的 `ResumeTranscript`），均 warn、不进 `passed`；**不补 `$defs`、不加 `config.json` `ignore`**（Q5 / DD15）
- [x] `git status --porcelain` 逐行销账：本清单 `Backend.Core.Archi` 的文件 + `package.json` + design 相位已落的 `Archi.schema.json` / `lib.i.rs` + change 目录；表外文件零出现
