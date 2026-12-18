# 任务: rust-reexport-alias-materialization

> 依据 `design.md`（C1–C10 / DD1–DD15）与 `proposal.md` 的验收标准（AC-1–AC-10）。**次序即依赖**：Rust 取数器（`extract/rust.rs`）→ 契约 predicate 与 `Contract` 投影（`contract.rs`：OpReexport / `is_op_reexport` / `from_schema`）→ 写闸（`schema.rs`）→ `naming.rs` / `check.rs`（消费 predicate）→ `dto.rs` 新类型 `ArchiReexportAlias` → `api/mod.rs`（`module_refs` + `reexport_aliases_of`）→ 两渲染器 → `dto.rs` 接口摘要与手写层对齐（`lib.i.rs` 生成声明同批）→ `drift/report.rs` 文档句 → 既有源码锚随动 → 知识骨架与体量锚 → `bindings:export` 与 DTO 清单 → 前端展示 → 版本 patch → 收口。
> **契约资产已在设计相位落盘**：`Archi.schema.json` 与 `lib.i.rs` 已改（`archi_contract(generate)`）；本清单**不重写** `.schema.json` / `.i.rs`（生成物 MUST NOT 手改；若要重生成仍用 `archi_contract(action = "generate")`）。
> **Q1 已裁决 (A)**（`design.md` 待决问题 Q1 裁决留痕）：`packages/desktop/src-tauri/src/bindings/mod_test.rs` 立为 AC-8 的唯一窄例外——从 `Backend.Shell` 禁令排除、以模型归属入变更清单（`design.md` 模块 `Backend.Shell`，模块组 7）；Step 9 的该步为**无条件步骤**；其余 49 个 `src-tauri/src/**` 文件仍零改动。
> 测试用例的编写由测试相位承接；本清单只含生产改动与**既有断言**的必改随动。

## 0 · 前置核对（零落笔）

- [x] `archi_detail Backend.Core.Archi` 读四条：`kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`assets.schema.present = true`；记录 `fileHash`
- [x] 确认 `git diff .dev-team/architecture/models/Backend/Core/Archi.schema.json` 与 `git diff packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` 恰为设计相位所落（`$defs.ArchiReexportAlias` / `ArchiInterfaceAsset.reexportedAs` / `$defs.OpReexport` / `Contract.op_reexports` / `ContractOp.reexport` / `ArchiApiFindingKind.apiRefMissing` 描述；`lib.i.rs` 同批再生）
- [x] 记录 `archi_check` 基线（当前工作树）：`errors = []` / `apiErrors = []` / `structuralErrors = []` / `artifacts` 三列全空；`warnings` 28 / `apiEntryMissing` 30 / `docMissing` 24 / `schemaMissing` 22 / `modelWarnings` 6 / `suppressed` 31
- [x] 记录版本基线：`packages/desktop/package.json` `version = "0.7.97"`；`src-tauri/tauri.conf.json` `"version": "../package.json"`；`src-tauri/Cargo.toml` `version = "0.1.0"`（不得随动）
- [x] 确认 `git status --porcelain` 起点：仅本 change 目录未跟踪 + 上两条契约资产改动

## 1 · Rust 取数器（C1 · `api/extract/rust.rs`）

- [x] `Collected` 增三字段：`modules: BTreeMap<String, ModuleEntry>` / `use_facts: Vec<UseFact>` / `boundary_symbols: BTreeMap<String, Vec<ApiSymbol>>`；定义 `struct ModuleEntry { direct: Vec<usize>, reachable: bool, in_test: bool, file: String }` 与 `struct UseFact { module: String, reachable: bool, in_test: bool, public: bool, segments: Vec<String>, local: String, renamed: bool }`（文件内私有，逐字段 doc）
- [x] `walk_items` 签名加 `descend_inline: bool`：内联 `item_mod.content` 分支仅当 `descend_inline` 为真时递归 `walk_items`（其余分支零改）；`extract_file` 传 `true`，`extract_crate` 的两次显式调用与 `walk_modules` 内的 `walk_items` 传 `false`（否则内联体仍由 `walk_modules` 收，避免双递归）
- [x] `walk_modules` 加 `module_path: &str`（顶层 `""`）：child 路径 = `if parent.is_empty() { name } else { format!("{parent}::{name}") }`（内联 / `mod op;` / `#[path]` 三形态同一拼法，**不取文件名**、`#[path]` 不拆路径段）；每进入一个模块就登记 `modules[path] = ModuleEntry { direct: 本模块 walk_items 新符号里 owner == None 的下标, reachable: inner_reachable, in_test: is_test, file: module_file }`（内联模块同一逻辑段也登记，`file` = 当前文件）
- [x] `collect_use_facts(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, collected: &mut Collected)`：遍历 `Item::Use`，仅 `is_pub(&item_use.vis)`；经 `flatten_use_tree` 产叶——`Rename` 叶产 `UseFact { module, reachable, in_test, public: true, segments: 原路径段含原 ident, local: rename.rename, renamed: true }`；`Name` 叶产 `UseFact { …, renamed: false }`（不物化，维持既有 `collect_reexports` → `upgrade_reexported` 的按名升格，逐字不改）
- [x] `extract_crate`：对入口 items 调一次 `collect_use_facts(…, module = "", reachable = true, …)`（既有 `collect_reexports` 保持），并登记根模块 `modules[""]`（`direct` = 根符号下标、`reachable = true`、`in_test = false`、`file = entry`）；`walk_modules` 在每个模块（内联 / 文件）内调 `collect_use_facts(…, inner_reachable, is_test, …)`
- [x] 边界命中分支（`is_boundary(&module_file, boundaries)`）：改为读 + `syn::parse_file` 边界文件（**第 4 处** `syn::parse_file`）→ 收集该模块内 `owner == None` 的自由声明符号（Struct / Trait / Enum / Fn；`file` = 边界文件）→ 登记 `boundary_symbols[child_path]`（**不进** `symbols` / `modules` / 导出集），然后仍 `continue` 跳过子树（子 `mod` 不进入）
- [x] `resolve_aliases(collected: &mut Collected)`（固定调用点：`walk_modules` 全部完成后、`expand_inherited` 之前——trait 展开要看见物化符号；`upgrade_reexported` 保持既有位置）：
  - [x] exports 表 `BTreeMap<(String, String), usize>`：初值 = 各 `modules` 的 `direct` 符号（`symbols[idx].owner == None` → `(module, name) → idx`）
  - [x] 路径归一：`segments[0] == "crate"` 截断余段（base = `[]`）；`segments[0] == "self"` base = `[fact.module]`；连续 `super` 逐级 pop（越界失败）；前导 `::` 与裸路径统一「先 `fact.module`、再 `[]`（crate 根）」；对每个 base 取**最长命中** `modules` 键（空串根也算）→ 剩 1 段为名；模块键未命中时同规则回退 `boundary_symbols`
  - [x] 只对 `renamed == true` 物化：克隆目标 `ApiSymbol`（全 kind、`params` / `returns` / `is_async` 随克隆），`name = fact.local`、`owner = None`、`file` / `line` 取目标定义处、`type_only` 随目标；visibility 三判定：`fact.in_test` → `TestOnly`；否则 `fact.public && module.reachable` → `External`；否则 `CrateOnly`
  - [x] 压入 `symbols` 并把 `(fact.module, fact.local)` 登记 exports（别名链可解）；多趟不动点 + visited 防环；解析失败（无模块前缀 / 无名字 / 越界）静默跳过（零符号、零 finding、零 panic）

## 2 · 契约 predicate 与 `Contract` 投影（C3 · `api/contract.rs`）

- [x] 新增 `pub struct OpReexport { pub target_fqn: String, pub op: String }`（`#[derive(Debug, Clone, PartialEq, Eq)]`；与 `$defs.OpReexport` 形状一致——生成副本带 serde / specta）
- [x] `Contract` 加 `pub op_reexports: BTreeMap<String, OpReexport>`（尾部；doc 同 schema 描述）；`ContractOp` 加 `pub reexport: Option<OpReexport>`（尾部）；`from_schema` 的 `x-function` 分支补 `reexport: None`
- [x] 新增 `pub(crate) fn op_reexport_fragment(reference: &str) -> Option<&str>`（`split_once("#/properties/")`；文件部分以 `SCHEMA_FILE_SUFFIX` 收尾、`op` 非空无 `/` 且过 `is_identifier`）与 `pub(crate) fn is_op_reexport(property: &Value) -> bool`（对象恰一键 `$ref` 且其串过前者）——与 `is_reexport_entry` 同址
- [x] `from_schema` 的 `properties.$ref` 分支分流：`#/$defs/` → 既有路径（逐字不变）；否则若 `is_op_reexport(property)` → `op = op_reexport_fragment(ref)`；`target_fqn = super::reexport_target(fqn, reference)`，`None` ⇒ `continue`；否则 `op_reexports.insert(id, OpReexport { target_fqn, op })`、`public_surface.insert(id, ExportKind::Function)`、`ops.push(ContractOp { id, line: 0, signature: json!({}), reexport: Some(op_reexport) })`
- [x] 确认 `Contract` / `ContractOp` 构造点仅 `from_schema` 一处（测试若有字段访问按编译报错补齐）；导出 `Contract` 的 `Debug / Clone / PartialEq / Eq` 不新增约束
- [x] `api/contract.rs` 的 `Contract` / `ContractOp` 文档注释与 schema 描述同文（`op_reexports` / `reexport` / `signature` 句）

## 3 · 写闸（C2 · `api/schema.rs`）

- [x] `verify_shape` 的 `properties.<k>.$ref` 分支（恰一键判之后）：`#/$defs/<名>` 既有判原样保留；否则 `contract::op_reexport_fragment(reference)` 有值 ⇒ 再判 `contract::is_constructor(key)` → 专用 `ApiError`（点名别名与出路：模块级 op 别名 MUST NOT 用构造器名，构造入口写 `$defs.<T>.x-constructor` / `x-static`，别名改名）；普通名 `continue`；否则（含本地 `#/properties/<op>`、`#/<op>`、前缀不逐字等）给三形态出路 `ApiError`：`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<相对前缀><叶段>.schema.json#/properties/<op>`
- [x] `shape_error(key)` 文案扩为三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 op 指针）；`verify_mirror` / `verify_defs` / `walk_refs` / `is_external_ref` / `verify_ref_prefix` **零改动**（确认 `$defs` 条目与值位 op 指针仍 `ApiError`、`verify_ref_prefix` 自动覆盖 properties 层外部 `$ref`）

## 4 · 伴生名与判据射程（C3/C4 · `api/naming.rs`、`api/check.rs`、`drift/report.rs`）

- [x] `naming.rs::verify_companions` 的 `declared` 收集：`properties` 循环改为「`property.get(X_FUNCTION).is_none() && !is_op_reexport(property)` 才 `declared.insert(name)`」；其余逐字不变
- [x] `check.rs::cross_file_refs(schema)` 扩到 `properties` 层外部 `$ref`：返回 `Vec<(String, String, bool)>`（`(name, reference, op_pointer)`）；`$defs` 层照旧（`op_pointer = false`）；`properties` 逐键：`property.get("$ref").and_then(as_str)` 含 `.schema.json#` 者收（`op_pointer = op_reexport_fragment(reference).is_some()`，`name` = 属性键）
- [x] `check.rs::ref_missing` 适配三元组；`ref_problem` 末段：op 指针（`op_pointer` 或 `op_reexport_fragment(reference).is_some()`）要求目标 `contract.public_surface.get(&referenced) == Some(&ExportKind::Function)`，否则文案点名「目标 `{target}` 的 `{referenced}` 类别不是 Function（op 指针只能指向 op 导出）」；其余五类判（模型缺失 / `api = none` / 自身或祖先 / 跨 crate / 文件不在盘 / 未导出）逐字不变
- [x] `check.rs::undeclared` 名字清单去重：`undeclared.sort_unstable(); undeclared.dedup();`（`target` 与 message 里的 `join(" / ")` 因此 `Report / Report` → `Report`）
- [x] `check.rs::remedies`：Rust 分支 `missing_functions == true` 时在既有 `"function 手写 \`pub fn\`（签名照抄见证行，不符即 E0308）"` 之后追加一项 `"父模块可用 \`pub use <mod>::<原> as <别名>;\` 把子模块函数以别名纳入导出集"`（既有分句逐字保留；join 仍「；」）；两语言 class 分句、`ApiMissing` 文案骨架逐字不变
- [x] `drift/report.rs`：`ArchiApiFindingKind::ApiRefMissing` 的文档句改为「跨模块 `$ref` 目标缺失 / 未 declared / 跨 crate / 指向祖先 / 未导出；射程含 `properties` 层外部 op 指针且目标类别须 Function」（与 schema `$defs.ArchiApiFindingKind` 描述同文）；`ALL: [Self; 11]` / `as_str` / `severity` / `category_of` / `ApiRefMissing` 枚举顺序逐字不变

## 5 · 装配与渲染（C5/C6 · `dto.rs` 新类型前置 + `api/mod.rs`、`api/emit/rust.rs`、`api/emit/ts.rs`）

- [x] `dto.rs` 先立 `pub struct ArchiReexportAlias { pub name: String, pub element: String, pub alias: String }`（`#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]` + `#[serde(rename_all = "camelCase")]`；三条 doc 与 schema 描述同文）——`reexport_aliases_of` 的返回类型，必须先于本步其余项（由原 Step 6 提前）
- [x] `api/mod.rs::module_refs`：目标来源加 `contract.op_reexports.values().map(|r| r.target_fqn.as_str())`（与既有 `contract.reexports.values()` 同一遍历 / dedupe / 形态筛 / `elements` 反查，MUST NOT 另写一套路径派生）
- [x] `api/mod.rs` 新增 `pub(crate) fn reexport_aliases_of(root: &Path, elements: &[ArchiElement], target_fqn: &str) -> Vec<ArchiReexportAlias>`：
  - [x] 按 `.` 逐级截 `target_fqn` 的祖先前缀（不含自身、不含空串）；每级须在 `elements` 存在且 `paths::schema_path(root, ancestor)` 在盘（读失败 / 非对象 JSON 跳过）
  - [x] `properties.<alias>` 是 op 指针且 `reexport_target(ancestor, ref) == Some(target_fqn)` ⇒ `ArchiReexportAlias { name: op, element: ancestor, alias }`（`op = op_reexport_fragment(ref)`）
  - [x] `$defs.<alias>` 纯透传条目（`is_reexport_entry`）且 `reexport_target(ancestor, ref) == Some(target_fqn)` ⇒ `{ name: ref_name(ref), element: ancestor, alias }`
  - [x] 结果按 `(name, element, alias)` 字典序；一跳、零全仓扫描、零 `load_contracts`、零读盘外溢
- [x] `api/emit/rust.rs::render_scope` 的「函数类型别名」段：逐 `op`（`declared_ops` 产出）——若 `op.reexport` 为 `Some(r)`：`r.target_fqn == contract.fqn` ⇒ 常规 `pub type {F} = {op_function_type(op, &meta.common)};`；否则 `modules.get(&r.target_fqn)` 且 `module.module_path` 非空 ⇒ `pub type {F} = {module_path}::{function_alias(&r.op)};`；缺席 ⇒ `// 透传自 {rust_comment_text(&r.target_fqn)}` 注释（空行分隔）；`op_function_type` / witness / 其余段逐字不变
- [x] `api/emit/ts.rs::render_scope` 的操作段：同上分流——同 element ⇒ 既有 `export type {F} = {function_type(function_of(&op.signature), &scope)};`；否则 `modules.get(&r.target_fqn)` 且有 `ts_specifier` ⇒ `// 透传自 …` + `export type {{ {function_alias(&r.op)} as {F} }} from {ts_string_literal(specifier)};`；缺席 ⇒ 只出注释；其余段逐字不变

## 6 · 接口摘要与手写层对齐（C6 · `dto.rs`）

> `ArchiReexportAlias` 已在 Step 5 首项立，本步直接引用、不重复定义。

- [x] `ArchiInterfaceAsset` 增 `pub reexported_as: Vec<ArchiReexportAlias>`（声明序在 `abstract_note` 之后、`#[serde(rename = "abstract")]` 之后；doc 与 schema 同文）；四处 `ArchiInterfaceAsset { … }` 字面量补字段（`present = false` / 读失败 / 坏 JSON 三支补 `Vec::new()`，正常支用传入的 `aliases`）
- [x] `interface_asset(root, fqn, aliases: Vec<ArchiReexportAlias>)`：`ops` 收集改 `property.get(X_FUNCTION).is_some() || is_op_reexport(property)`（其余 `classes` / `types` / `reexports` / `categories` / `abstract` 逐字不变）；`abstract_note` 文案逐字不变
- [x] `module_detail`：`let elements: Vec<ArchiElement> = model.elements.iter().map(to_element).collect();` → `let aliases = crate::api::reexport_aliases_of(root, &elements, fqn);` → 传入 `interface_asset`；签名与其余字段逐字不变
- [x] `dto.rs` 的 `ArchiInterfaceAsset` 类型 doc 与 `ops` / `reexportedAs` doc 与 schema / 生成物同文（`abstract` / `reexportedAs` 字段序与生成声明一致）
- [x] 手写 `api/contract.rs` 的 `Contract` / `ContractOp` / `OpReexport` 与 `lib.i.rs` 的生成声明对齐（字段名 / 顺序 / doc 同文；生成副本仍为 `#[allow(dead_code)]` 声明副本，不另建第二套同名类型）

## 7 · 既有源码锚随动（不可推迟）

- [x] `api/extract/rust_test.rs`：`extract_crate的modrs形态与内联mod` 的 `inner.len()` 断言 `2` → `1`（注释改为「单次递归：`walk_items(descend_inline=false)` 不双走内联体」）；`rust侧visibility值域三值且零unused` 的三值合计 `17` → 实测（预期 20；`External` / `CrateOnly` / `TestOnly` 各 +1），注释同改；`rust侧走ast不截行且零正则` 的 `syn::parse_file` 断言 `3` → `4`（注释补「边界文件解析」）；`file形参保持私有` 如实测保持 2 / 1 / 1 则不动
- [x] 全仓搜既有断言是否被本次行为改了输出：`grep` `inner.len()` / `三值产出点合计` / `syn::parse_file` 恰 / `Report / Report` / `pub fn` 出路断言 / `schema_test.rs` 的 `形态非法`，逐条按实修（不改测试意图、只随事实重冻）

（`archi_knowledge_test.rs` 的体量重冻依赖 Step 8 的知识骨架改动，已并入 Step 8。）

## 8 · 知识骨架（C7 · `archi-knowledge.md`）

- [x] 在 `crates/infra/agent/src/archi-knowledge.md` 的「三资产分工」段（第 14 行「跨元素复用类型写 `$ref`…」句末）同段续写两句（DD12 文本；合计 575 B）：
  - [x] op reexport 形态句（含 `properties.<别名>`、`$ref`、`<相对前缀><叶段>.schema.json#/properties/<op>`、子留 `validate` / 父出 `ask_validate`、`.i.rs` 的 `pub type AskValidate = crate::ask::Validate;`、手写父 `pub use ask::validate as ask_validate;`）
  - [x] 跨元素复用类型生成形态句（含 `.i.rs` 的 `pub use <模块路径>::<名>;`、父 `pub` / 目标 `module` 为 `pub(crate) use`、`.i.ts` 的 `export type { Validate as AskValidate } from '<specifier>';`、查表缺席只出 `// 透传自` 注释）
- [x] 自查七段零删改、零 `<>` 空占位 / `<FQN>` / `{{` / 代码围栏 / `[element."` / 行首 `kind = ` / 诊断词；若超限只压缩同段冗余表述（MUST NOT 删七段任一、MUST NOT 动既有断言 needle 词）
- [x] 按 `wc -c` 实测（骨架 = `archi-knowledge.md` LF 归一 `trim_end` 后字节；全文 = 骨架 + 派生段 `189` B）同批重冻 `archi_knowledge_test.rs` 的四数：`骨架与全文双门限冻结` 的两处精确 `assert_eq!`（`8429` / `8618` → 实测，预期 `9004` / `9193`；断言文案里的「实测 N B」同改）、同文件其余 `8429` / `8618` 字面（`体量冻结重冻实测值与门限一致` / `体量冻结派生段追加且行尾归一` / `体量门限文案随动` / `体量冻结超限文案如实且结构未动` 的断言与文案）按同值替换；门限 `9020` / `9209` 与 `增量全在骨架` 的 `189` B 逐字不动

## 9 · 出线绑定与 DTO 清单（C9 · AC-8）

- [x] `pnpm run bindings:export`（或 `cargo run -p export-bindings`，按仓库既有脚本）再生：确认 `packages/desktop/src/types/generated/bindings.ts` 含 `export type ArchiReexportAlias` 与 `ArchiInterfaceAsset.reexportedAs: ArchiReexportAlias[]`（字段序在 `abstract` 之后）；`bindings.zod.ts` 含 `ArchiReexportAliasSchema` 与 `reexportedAs` 字段 schema；`bindings.zod.check.ts` 零 diff
- [x] 复核 `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化（`bindings:export` 不新增命令）
- [x] `packages/desktop/src-tauri/src/bindings/mod_test.rs`（**Q1 裁决 (A)：AC-8 唯一窄例外，唯一可改的 `Backend.Shell` 文件**）：`DTO_TYPES` 按字典序在 `"ArchiModuleDetail"` 之后、`"ArchiRelation"` 之前插入 `"ArchiReexportAlias"`（非尾部追加，首尾锚 `ActivePhase` / `FileCoverageView` 不动）；`ARCHI_DTO_TYPES: [&str; 25]` → `[&str; 26]` 同位置插入；`DTO_TYPES.len()` 断言 `120` → `121` 与文案注释同改；`ARCHI_DTO_TYPES` 既有条目零位移；`archi三资产四类型逐名出线` 的 `field_names(&interface)` 九键断言（`:2291`）补 `"reexportedAs"` 为第 10 键（序在 `"abstract"` 之后）并同改「接口面九键」文案（`archi接口资产categories字段出线` 的相对位次断言不动）

## 10 · 前端夹具与展示（C8/C9 · Desktop.Views.Architecture / Desktop.Views.Changes / Desktop）

- [x] 同批修既有夹具（必填字段 `reexportedAs`）：`packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx` 的 `asset()`、`packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` 的 `interfaceOf`、`packages/desktop/src/views/architecture/architecture-view.test.tsx` 的 `interfaceAsset`、`packages/desktop/src/views/architecture/lib/surface-items.test.ts` 的 `asset()`、`packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts` 的 `detailOf()` 内 `interface` 字面量、`packages/desktop/src/views/changes/change-detail-view.test.tsx` 的 `interfaceAsset()`、`packages/desktop/src/app.test.tsx` 的 `interfaceAsset()` 各补 `reexportedAs: []`；`packages/desktop/src/lib/ipc-contract.test.ts` 的 `interfaceAsset()` 助手补 `reexportedAs: []` 且 `ArchiInterfaceAssetSchema.shape` 键序断言追加 `'reexportedAs'`（第 10 键）
- [x] `lib/interface-detail.ts`：`InterfaceItemDetail` 联合加 `{ kind: 'function-ref'; name: string; target: string }`；`interfaceItemDetail` 的 `kind === 'function'` 支改三态（`'x-function' in property` → 既有；`typeof property.$ref === 'string'` → `function-ref`；其余 `null`）；新增 `export function resolveRefTarget(schemaPath: string, reference: string): { path: string; op: string } | null`（拆 `filePart | '#/properties/<op>'`、`dirname(schemaPath) + filePart` 的 `.` / `..` 归一，非外部 op 指针 ⇒ `null`）；`functionView` / 其余投影零改
- [x] `components/dashboard/api-item-drawer.tsx`：`ApiItemDrawerProps` 加 `reexportedAs: ArchiReexportAlias[]`；「属性 / 签名」页签加 `function-ref` 子组件（`resolveRefTarget` → `useFileText(root, target.path)` → JSON 解析 → `interfaceItemDetail(targetSchema, 'function', detail.op)` 取 `FunctionView` → 复用 `FunctionBlock` + 一行 `透传自 <target>`；读不到 / 解析不出 / 条目缺失 ⇒ `透传引用 <target>`）；「被引用」页签在 `callers.length === 0` 且有同名别名时显示 `无直接引用；经 <element>.<alias> 再导出` + 可点 `Button`（`onClick={() => onFocus(alias.element)}`）；其余逐字不变
- [x] `components/dashboard/api-panel.tsx`：行「被引用」列在 `callers.length === 0` 且 `asset.reexportedAs.find((a) => a.name === item.name)` 命中时改渲 `Badge`（`再导出 → <element>.<alias>`，`data-testid="archi-api-reexport-badge"`，不裸显「引用 0」）；`<ApiItemDrawer … reexportedAs={asset.reexportedAs} />`；分组 / 排序 / 四态 / 其余 testid 逐字不变；仍零 effect、零 invoke
- [x] 确认零改动：`surface-usage.ts`、`surface-items.ts`、`interface-snippet.ts`、`architecture-node.tsx`、`hooks/use-archi-module.ts`、`use-file-text.ts`

## 11 · 版本（C10）

- [x] `packages/desktop/package.json` `version`：`0.7.97` → `0.7.98`（唯一改动键）；确认 `src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变

## 12 · 收口与交接（AC-5 / AC-10）

- [x] `archi_check` 全仓复读：`errors` / `apiErrors` / `structuralErrors` 空；`artifacts` 三列全空（若 `lib.i.rs` 出现 mismatched 即用 `archi_contract(action = "generate")` 刷新，MUST NOT 手改）；`suppressed` 31 条与基线逐字相同；核对 `apiEntryMissing` / `docMissing` / `schemaMissing` / `undeclaredDependency` 无新增（D3 接受的三条新 `apiUndeclared` warn 在实现后按实测留档：`Backend.Core.Archi` 的 `DiagnosticKind` / `Report`、`Backend.Core.Workflow` 的 `BootstrapProject`——P2 恒 `warn`，不改模型、不改导出代码）
- [x] `apiMissing` / `apiRelationMismatch` 读数不因本变更新增（对拍基线）
- [x] 零 diff 核对（`design.md` 的「零改动面」逐行）：`src-tauri/Cargo.toml`、`tauri.conf.json`、`crates/core/archi/src/api/{paths.rs,emit/mod.rs,render.rs}`、`api/extract/{ts.rs,mod.rs}`、`drift/{fact.rs,mod.rs,config.rs}`、`lib.rs`、`crates/infra/agent/src/sdk/{archi_tool.rs,mount.rs}`、`crates/infra/archi/**`、`src-tauri/src/**`（除 `bindings/mod_test.rs`——Q1 裁决 (A) 窄例外，见 `design.md` 模块 `Backend.Shell`）、`.dev-team/architecture/graph/model/*.toml`、`.dev-team/architecture/config.json`、三份模块 `.md`、`AgentRuntime.schema.json`、`Views/Architecture.schema.json`、`bindings.zod.check.ts`、`crates/core/archi/tests/corpus/**`
- [x] `git status --porcelain` 逐行销账：应恰为设计相位两文件（`Archi.schema.json` / `lib.i.rs`）+ 本清单改动文件（模块组 1–7）+ 版本 `package.json` + 测试相位新增 / 修改的测试文件 + 本 change 目录；表外文件按 spec delta 逐条对照
- [x] 交接测试相位（只列面，不写用例）：`extract/rust_test.rs`（别名五形态 / 边界表 / 别名链 / 不可解静默 / `descend_inline`）、`schema_test.rs`（op 指针过闸 / 六类拒收 / 构造器名拒收 / 三形态文案 / `verify_ref_prefix`）、`contract_test.rs`（`op_reexports` 投影 / `public_surface: Function` / `is_op_reexport` 边界）、`check_test.rs`（`apiMissing` 正反两例真实抽取 fixture / `apiRefMissing` op 指针类别判 / `apiUndeclared` 去重 / Rust 出路句）、`api/mod_test.rs`（`module_refs` 含 op reexport 目标 / `reexport_aliases_of` 一跳与确定性）、`emit/{rust,ts}_test.rs`（透传形态 / 同 element 退化 / 查表缺席降级）、`dto_test.rs`（`ops` 扩面 / `reexportedAs` 三种父链命中 / `present=false` 空数组 / 字段序）、`drift/report_test.rs`（词汇与档位零改动）、`archi_knowledge_test.rs`（两句关键串）、`Backend.Shell` 章节：`bindings/mod_test.rs`（清单 +1 与 `:2291` 十键断言，Q1 裁决 (A) 后的无条件面）、前端 `interface-detail.test.ts` / `api-panel.test.tsx` / `api-item-drawer` 相关用例（`function-ref` 读不到降级 / 徽章 / 被引用别名可点 / 零新 invoke）
- [x] 静态条件交接：`pnpm check`（`vp check` + `knip`）与 `cargo check` / `cargo clippy` 由后续相位承接；若 `knip` 报 `resolveRefTarget` 仅测试引用，说明抽屉没接上，回 Step 10 修
